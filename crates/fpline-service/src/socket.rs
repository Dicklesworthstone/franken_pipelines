//! Local Unix domain socket server for `fplined` (zero TCP listeners, zero outbound sockets).
//!
//! Wire framing (one NDJSON line per request, one NDJSON line per reply):
//! Request: `{"credential_id":"...","token":"...","peer_uid":501,"audience":"fplined","verb":"doctor.run","args":{...},"idempotency_key":null}`
//! Reply:   `{"exit":0,"human":"...","envelope":{...FMT-ENV-1...}}`
//!
//! `peer_uid` is optional legacy metadata, never an authentication input. The
//! connected socket supplies the UID and this service fixes the audience.

use std::collections::BTreeMap;
use std::io::{self, BufRead, BufReader, ErrorKind, Read, Write};
use std::os::unix::fs::{FileTypeExt, PermissionsExt};
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use fpline_envelope::{Envelope, ExitCode, JsonValue, Mode, Refusal, json};
use fpline_runtime::unix_peer::blocking_peer_uid;

use crate::daemon::{ProcessRole, ServiceNode, ServiceRequest};
use crate::session::SessionCredential;

/// Default per-peer read/write deadline so a stalled peer cannot wedge the daemon.
pub const DEFAULT_PEER_IO_TIMEOUT: Duration = Duration::from_secs(5);
const SERVICE_AUDIENCE: &str = "fplined";

// SO_RCVTIMEO and SO_SNDTIMEO limit individual operations. A peer that
// trickles bytes or drains a reply slowly must not reset the budget for
// read_line/write_all (including their retries after an interrupt).
struct FrameIo<'a> {
    stream: &'a UnixStream,
    deadline: Instant,
}

fn frame_deadline(timeout: Duration) -> Result<Instant, String> {
    Instant::now()
        .checked_add(timeout)
        .filter(|_| !timeout.is_zero())
        .ok_or_else(|| "invalid unix socket frame timeout".into())
}

impl FrameIo<'_> {
    fn remaining(&self) -> io::Result<Duration> {
        self.deadline
            .checked_duration_since(Instant::now())
            .filter(|duration| !duration.is_zero())
            .ok_or_else(|| ErrorKind::TimedOut.into())
    }
}

impl Read for FrameIo<'_> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        self.stream.set_read_timeout(Some(self.remaining()?))?;
        let n = self.stream.read(buf)?;
        // Kernel timers may round up. Never dispatch a late final LF.
        self.remaining()?;
        Ok(n)
    }
}

impl Write for FrameIo<'_> {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        self.stream.set_write_timeout(Some(self.remaining()?))?;
        self.stream.write(buf)
    }

    fn flush(&mut self) -> io::Result<()> {
        self.stream.flush()
    }
}

struct SocketCleanupGuard {
    path: PathBuf,
}

impl Drop for SocketCleanupGuard {
    fn drop(&mut self) {
        if let Ok(meta) = std::fs::symlink_metadata(&self.path)
            && meta.file_type().is_socket()
        {
            let _ = std::fs::remove_file(&self.path);
        }
    }
}

/// Handle a single request stream (one bounded, LF-terminated NDJSON line in -> one NDJSON line out)
/// using the default per-peer I/O timeout.
pub fn handle_connection(node: &mut ServiceNode, stream: UnixStream) -> Result<(), String> {
    handle_connection_with_timeout(node, stream, DEFAULT_PEER_IO_TIMEOUT)
}

fn wire_refusal(
    code: u16,
    name: &str,
    msg: &str,
    exit: ExitCode,
    human: &str,
) -> Result<(ExitCode, String, JsonValue), String> {
    let r = Refusal::new(code, name, msg, vec![], vec![]).map_err(|e| format!("build refusal: {e}"))?;
    let env = Envelope::from_outcome("service.wire", None, Mode::Shadow, Err(r))
        .map_err(|e| format!("build envelope: {e}"))?;
    let ev = env.to_value().map_err(|e| format!("encode envelope: {e}"))?;
    Ok((exit, format!("{human}\nDisposition terminal (FPLINE-REF-{code:03})"), ev))
}

/// Bound the entire request and the entire reply separately. Time spent
/// executing an admitted operation is independent of peer I/O.
pub fn handle_connection_with_timeout(
    node: &mut ServiceNode,
    stream: UnixStream,
    io_timeout: Duration,
) -> Result<(), String> {
    handle_frame(stream, io_timeout, |req| {
        // The ordinary daemon must never forward gym commands. Preserve
        // its authentication and protected-flag refusals ahead of 305.
        if matches!(req.verb.as_str(), "gym.agent.register" | "gym.agent.check" | "gym.budget.check" | "gym.receipt.show")
            && let Ok(session) = node.sessions().authenticate(&req.credential, req.peer_uid, &req.audience)
            && !fpline_envelope::wire_args::args_contain_protected_flag_key(&req.args)
        {
            return Ok(node.reply_refusal_for(Some(session), None, &req.verb, 305, "WorldMismatch",
                "Gym custody requires a dedicated gateway.", ExitCode::Authorization, vec![]));
        }
        Ok(node.dispatch(req))
    })
}

/// The actor-only gateway and the daemon share one bounded framing
/// protocol and kernel peer authentication. Only the daemon owns a ledger.
pub(crate) fn handle_frame(
    mut stream: UnixStream,
    io_timeout: Duration,
    dispatch: impl FnOnce(ServiceRequest) -> Result<crate::ServiceReply, String>,
) -> Result<(), String> {
    let deadline = frame_deadline(io_timeout)?;
    let peer_uid = match blocking_peer_uid(&mut stream) {
        Ok(uid) => uid,
        Err(_) => {
            let (exit, human, envelope) = wire_authentication_refusal(
                "The service could not verify the connected process's kernel credentials.",
            )?;
            return write_wire_reply(&stream, io_timeout, exit, human, envelope);
        }
    };
    let request = FrameIo {
        stream: &stream,
        deadline,
    };
    let mut reader = BufReader::new(request.take((json::MAX_BYTES as u64) + 1));
    let mut line = String::new();
    let n = reader.read_line(&mut line).map_err(|e| format!("read unix socket request: {e}"))?;
    if n == 0 {
        return Ok(());
    }
    let (exit, human, env_val) = if line.len() > json::MAX_BYTES {
        wire_refusal(201, "RequestTooLarge", "Unix socket request exceeded FMT-ENV-1 byte cap.", ExitCode::Usage, "Request exceeded maximum wire frame size.")?
    } else if !line.ends_with('\n') || line.contains('\r') {
        // Strict LF-only NDJSON framing: unterminated or CR-bearing requests MUST NOT dispatch or mutate state!
        wire_refusal(201, "UnterminatedNdjsonFrame", "Unix socket NDJSON request must end with a bare LF and contain no CR.", ExitCode::Usage, "Malformed NDJSON request frame (must be LF-terminated without CR).")?
    } else {
        match decode_wire_request(line.as_bytes(), peer_uid) {
            Ok(req) => {
                let reply = dispatch(req)?;
                let ev = reply.envelope.to_value().map_err(|e| format!("encode reply envelope: {e}"))?;
                (reply.exit, reply.human, ev)
            }
            Err(WireRequestError::PeerUidMismatch { claimed, kernel }) => wire_authentication_refusal(
                &format!("Wire peer_uid {claimed} does not match kernel socket peer credential {kernel}."),
            )?,
            Err(WireRequestError::AudienceMismatch) => wire_authentication_refusal(
                "The requested audience is not this fplined service.",
            )?,
            Err(WireRequestError::Malformed) => wire_refusal(
                201,
                "MalformedWireRequest",
                "Unix socket request JSON is malformed or missing required typed fields.",
                ExitCode::Usage,
                "Malformed Unix socket request JSON.",
            )?,
        }
    };
    write_wire_reply(&stream, io_timeout, exit, human, env_val)
}

fn wire_authentication_refusal(why: &str) -> Result<(ExitCode, String, JsonValue), String> {
    let refusal = Refusal::new(305, "WorldMismatch", why, vec![], vec![])
        .map_err(|error| format!("build authentication refusal: {error}"))?;
    let envelope = Envelope::from_outcome("service.wire", None, Mode::Shadow, Err(refusal))
        .and_then(|envelope| envelope.to_value())
        .map_err(|error| format!("encode authentication refusal: {error}"))?;
    Ok((ExitCode::Authorization, format!("{why}\nDisposition await_outcome (FPLINE-REF-305)"), envelope))
}

fn write_wire_reply(
    stream: &UnixStream,
    io_timeout: Duration,
    exit: ExitCode,
    human: String,
    env_val: JsonValue,
) -> Result<(), String> {
    let bytes = encode_wire_reply(exit, &human, env_val)?;
    let mut reply = FrameIo {
        stream,
        deadline: frame_deadline(io_timeout)?,
    };
    reply
        .write_all(&bytes)
        .and_then(|()| reply.flush())
        .map_err(|e| format!("write unix socket reply: {e}"))?;
    Ok(())
}

pub(crate) fn encode_wire_reply(exit: ExitCode, human: &str, env_val: JsonValue) -> Result<Vec<u8>, String> {
    let wire = JsonValue::Object(BTreeMap::from([
        ("exit".into(), JsonValue::unsigned(exit as u64)),
        ("human".into(), JsonValue::string(human)),
        ("envelope".into(), env_val),
    ]));
    let mut bytes = json::encode(&wire).map_err(|e| format!("encode wire reply: {e}"))?;
    bytes.push(b'\n');
    Ok(bytes)
}

/// Bind a local Unix domain socket (owner-only 0600 inside 0700 dir, removing only verified
/// dead stale sockets and cleaning up on exit) and serve up to `max_requests`.
pub fn serve_unix_socket(
    node: &mut ServiceNode,
    socket_path: &Path,
    max_requests: Option<usize>,
) -> Result<usize, String> {
    serve_unix_socket_with_timeout(node, socket_path, max_requests, DEFAULT_PEER_IO_TIMEOUT)
}

/// Bind a local Unix domain socket with an explicit per-peer I/O deadline.
pub fn serve_unix_socket_with_timeout(
    node: &mut ServiceNode,
    socket_path: &Path,
    max_requests: Option<usize>,
    io_timeout: Duration,
) -> Result<usize, String> {
    // Reject an unusable configuration before publishing a dead listener.
    frame_deadline(io_timeout)?;
    if let Some(parent) = socket_path.parent()
        && !parent.as_os_str().is_empty()
    {
        std::fs::create_dir_all(parent).map_err(|e| format!("create socket parent dir: {e}"))?;
        std::fs::set_permissions(parent, std::fs::Permissions::from_mode(0o700))
            .map_err(|e| format!("chmod 0700 socket parent dir {}: {e}", parent.display()))?;
    }
    if let Ok(meta) = std::fs::symlink_metadata(socket_path) {
        if !meta.file_type().is_socket() {
            return Err(format!(
                "refusing to replace non-socket path at {}",
                socket_path.display()
            ));
        }
        match UnixStream::connect(socket_path) {
            Ok(_) => {
                return Err(format!(
                    "active daemon already listening on {}",
                    socket_path.display()
                ));
            }
            Err(e) if e.kind() == ErrorKind::ConnectionRefused => {
                std::fs::remove_file(socket_path)
                    .map_err(|re| format!("remove stale dead socket {}: {re}", socket_path.display()))?;
            }
            Err(e) => {
                return Err(format!(
                    "cannot verify existing socket {}: {e}",
                    socket_path.display()
                ));
            }
        }
    }
    let listener = UnixListener::bind(socket_path)
        .map_err(|e| format!("bind unix socket {}: {e}", socket_path.display()))?;
    let _cleanup = SocketCleanupGuard {
        path: socket_path.to_path_buf(),
    };
    std::fs::set_permissions(socket_path, std::fs::Permissions::from_mode(0o600))
        .map_err(|e| format!("chmod 0600 unix socket {}: {e}", socket_path.display()))?;
    if max_requests == Some(0) {
        return Ok(0);
    }
    let mut last_cut = None;
    let mut reported_failure = false;
    let mut refresh = |node: &ServiceNode| {
        if node.role() != ProcessRole::Daemon || node.latest_anchor_id == last_cut {
            return;
        }
        last_cut.clone_from(&node.latest_anchor_id);
        match node.publish_public_snapshot() {
            Ok(_) => reported_failure = false,
            Err(why) if !reported_failure => {
                // A full or closed diagnostics pipe must not turn a cache
                // failure into a stream of errors on every subsequent write.
                let _ = writeln!(std::io::stderr(), "fplined: F1 public snapshot refresh failed. {why}");
                reported_failure = true;
            }
            Err(_) => {}
        }
    };
    refresh(node);
    let mut served = 0usize;
    for incoming in listener.incoming() {
        let stream = incoming.map_err(|e| format!("accept unix socket: {e}"))?;
        let _ = handle_connection_with_timeout(node, stream, io_timeout);
        // Refresh after the stream closes, even if the acknowledgement was
        // lost. Reads and replays at the same cut require no checkpoint I/O.
        refresh(node);
        served += 1;
        if let Some(limit) = max_requests
            && served >= limit
        {
            break;
        }
    }
    Ok(served)
}

#[derive(Debug)]
enum WireRequestError {
    Malformed,
    PeerUidMismatch { claimed: u32, kernel: u32 },
    AudienceMismatch,
}

fn decode_wire_request(bytes: &[u8], peer_uid: u32) -> Result<ServiceRequest, WireRequestError> {
    let val = json::parse(bytes).map_err(|_| WireRequestError::Malformed)?;
    let JsonValue::Object(mut map) = val else {
        return Err(WireRequestError::Malformed);
    };
    let credential_id = map
        .remove("credential_id")
        .and_then(|v| v.as_str().map(ToOwned::to_owned))
        .unwrap_or_default();
    let token = map
        .remove("token")
        .and_then(|v| v.as_str().map(ToOwned::to_owned))
        .unwrap_or_default();
    // Kernel peer credentials are authoritative. Omitted/null legacy peer_uid
    // defaults to the kernel UID; an explicitly conflicting wire peer_uid fails closed.
    match map.remove("peer_uid") {
        Some(JsonValue::Number(s)) => {
            let claimed = s.parse::<u32>().map_err(|_| WireRequestError::Malformed)?;
            if claimed != peer_uid {
                return Err(WireRequestError::PeerUidMismatch {
                    claimed,
                    kernel: peer_uid,
                });
            }
        }
        None | Some(JsonValue::Null) => {}
        _ => return Err(WireRequestError::Malformed),
    }
    match map.remove("audience") {
        None | Some(JsonValue::Null) => {}
        Some(JsonValue::String(audience)) if audience == SERVICE_AUDIENCE => {}
        Some(JsonValue::String(_)) => return Err(WireRequestError::AudienceMismatch),
        _ => return Err(WireRequestError::Malformed),
    }
    let verb = map
        .remove("verb")
        .and_then(|v| v.as_str().map(ToOwned::to_owned))
        .ok_or(WireRequestError::Malformed)?;
    let args = match map.remove("args") {
        Some(JsonValue::Object(m)) => m,
        None | Some(JsonValue::Null) => BTreeMap::new(),
        _ => return Err(WireRequestError::Malformed),
    };
    let idempotency_key = match map.remove("idempotency_key") {
        None | Some(JsonValue::Null) => None,
        Some(JsonValue::String(s)) if !s.is_empty() => Some(s),
        Some(JsonValue::String(_)) => return Err(WireRequestError::Malformed),
        _ => return Err(WireRequestError::Malformed),
    };
    Ok(ServiceRequest {
        credential: SessionCredential {
            credential_id,
            token,
        },
        peer_uid,
        audience: SERVICE_AUDIENCE.to_owned(),
        verb,
        args,
        idempotency_key,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn expired_frame_rejects_ready_bytes_in_both_directions() {
        let (stream, mut peer) = UnixStream::pair().unwrap();
        let mut frame = FrameIo {
            stream: &stream,
            deadline: frame_deadline(Duration::from_secs(3)).unwrap(),
        };
        peer.write_all(b"ab").unwrap();
        let mut byte = [0];
        frame.read_exact(&mut byte).unwrap();
        assert_eq!(&byte, b"a");
        frame.write_all(b"x").unwrap();
        // Both descriptors are ready, but prior progress may not buy a new
        // deadline. Verify neither the buffered byte nor the reply changes.
        frame.deadline = Instant::now();
        assert_eq!(frame.read_exact(&mut byte).unwrap_err().kind(), ErrorKind::TimedOut);
        assert_eq!(frame.write_all(b"y").unwrap_err().kind(), ErrorKind::TimedOut);
        stream.shutdown(std::net::Shutdown::Write).unwrap();
        let mut received = Vec::new();
        peer.read_to_end(&mut received).unwrap();
        assert_eq!(received, b"x");
        (&stream).read_exact(&mut byte).unwrap();
        assert_eq!(&byte, b"b");
    }
}
