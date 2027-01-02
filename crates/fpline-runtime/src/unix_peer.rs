//! Kernel identity for the service's blocking Unix sockets (BD-046, §44.5).
//!
//! The pinned runtime already supplies the safe platform wrapper for `SO_PEERCRED`
//! (Linux) and `getpeereid` (macOS/BSD). Keep that dependency here instead of adding
//! first-party `unsafe`, an unstable standard-library feature, or another native
//! dependency to a service or client.

use std::io;
use std::os::unix::net::UnixStream;
use std::time::Duration;

/// Return the connected peer's kernel-reported effective UID.
///
/// This adapter is for an exclusively held, **blocking** socket, before the
/// service creates any reader clones. `asupersync::UnixStream::from_std` sets
/// nonblocking mode on the shared file description, so restore blocking mode
/// immediately, before querying credentials or returning on a query error.
/// No runtime or reactor registration is created: only the credential wrapper
/// is used, and the temporary descriptor is closed on return.
pub fn blocking_peer_uid(stream: &mut UnixStream) -> io::Result<u32> {
    #[cfg(any(
        target_os = "linux",
        target_os = "macos",
        target_os = "freebsd",
        target_os = "openbsd",
        target_os = "netbsd"
    ))]
    {
        let peer = asupersync::net::unix::UnixStream::from_std(stream.try_clone()?)?;
        peer.as_std().set_nonblocking(false)?;
        peer.peer_cred().map(|credential| credential.uid)
    }
    #[cfg(not(any(
        target_os = "linux",
        target_os = "macos",
        target_os = "freebsd",
        target_os = "openbsd",
        target_os = "netbsd"
    )))]
    {
        let _ = stream;
        Err(io::Error::new(
            io::ErrorKind::Unsupported,
            "kernel Unix peer credentials are unavailable on this platform",
        ))
    }
}

/// Obtain this process's effective UID through a newly created socket pair.
///
/// Both endpoints are created by this process. This avoids deriving the daemon's
/// identity from a data directory's owner, environment variables, or a fallback
/// UID when identity lookup fails.
pub fn current_process_uid() -> io::Result<u32> {
    let (mut local, _peer) = UnixStream::pair()?;
    blocking_peer_uid(&mut local)
}

/// Limit the next read of a reply to what is left of a deadline.
///
/// macOS refuses `SO_RCVTIMEO` with `EINVAL` once both directions are shut, which
/// they are after a peer has replied and closed, while the reply is still in the
/// buffer. No read can block in that state: it returns what is left, then the end
/// of the stream. A zero duration is refused without an OS error and stays one.
pub fn renew_read_timeout(stream: &UnixStream, remaining: Duration) -> io::Result<()> {
    const EINVAL: i32 = 22;
    match stream.set_read_timeout(Some(remaining)) {
        Err(error) if cfg!(target_os = "macos") && error.raw_os_error() == Some(EINVAL) => Ok(()),
        result => result,
    }
}

#[cfg(all(
    test,
    any(
        target_os = "linux",
        target_os = "macos",
        target_os = "freebsd",
        target_os = "openbsd",
        target_os = "netbsd"
    )
))]
mod tests {
    use super::*;
    use std::io::{Read, Write};
    use std::sync::mpsc;
    use std::thread;

    #[test]
    fn a_reply_outlives_the_peer_that_sent_it() {
        let (mut reader, mut peer) = UnixStream::pair().unwrap();
        peer.write_all(b"reply").unwrap();
        drop(peer);
        let mut bytes = [0u8; 3];
        for expected in [&b"rep"[..], b"ly", b""] {
            renew_read_timeout(&reader, Duration::from_secs(2)).unwrap();
            let n = reader.read(&mut bytes).unwrap();
            assert_eq!(&bytes[..n], expected);
        }
        assert!(renew_read_timeout(&reader, Duration::ZERO).is_err());
    }

    #[test]
    fn credential_lookup_preserves_blocking_socket_reads() {
        let (mut server, mut client) = UnixStream::pair().unwrap();
        server.set_read_timeout(Some(Duration::from_secs(2))).unwrap();
        blocking_peer_uid(&mut server).unwrap();
        let (start, ready) = mpsc::channel();
        let writer = thread::spawn(move || {
            ready.recv().unwrap();
            thread::sleep(Duration::from_millis(25));
            client.write_all(b"peer").unwrap();
        });
        start.send(()).unwrap();
        let mut bytes = [0u8; 4];
        let result = server.read_exact(&mut bytes);
        writer.join().unwrap();
        result.expect("peer lookup must not leave the shared socket nonblocking");
        assert_eq!(&bytes, b"peer");
    }
}
