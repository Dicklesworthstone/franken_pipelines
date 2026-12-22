//! fpline-scored host. A service-owned socket accepts a bounded single
//! operation per connection. The kernel, never the request body, selects
//! the controller or a single registered gateway principal.
use fpline_core::{Digest, hash::Hasher};
use fpline_formats::json::{MAX_BYTES, Value as V, encode_sorted, parse};
use fpline_gym_scored::custody::{Custody, Entropy, Error, Journal, Plan, Result};
use fpline_runtime::unix_peer;
use std::{
    collections::BTreeMap,
    ffi::OsString,
    fs::{self, File},
    io::{Read, Write},
    os::unix::{
        fs::PermissionsExt,
        net::{UnixListener, UnixStream},
    },
    path::{Path, PathBuf},
    time::{Duration, Instant},
};

mod approval;
mod journal;
pub use journal::{DurableEntropy, PrivateJournal};

fn io_error(_: std::io::Error) -> Error {
    Error::Storage
}

pub struct OsEntropy(File);
impl OsEntropy {
    pub fn open() -> Result<Self> {
        Ok(Self(
            File::open("/dev/urandom").map_err(|_| Error::Entropy)?,
        ))
    }
}
impl Entropy for OsEntropy {
    fn next(&mut self) -> Result<[u8; 32]> {
        let mut out = [0; 32];
        self.0.read_exact(&mut out).map_err(|_| Error::Entropy)?;
        if out == [0; 32] {
            return Err(Error::Entropy);
        }
        Ok(out)
    }
}

fn measured_build() -> Result<Digest> {
    let mut file = File::open(std::env::current_exe().map_err(io_error)?).map_err(io_error)?;
    let mut h = Hasher::new();
    let mut block = [0; 65536];
    loop {
        let count = file.read(&mut block).map_err(io_error)?;
        if count == 0 {
            return Ok(h.finalize());
        }
        h.update(&block[..count]);
    }
}

struct Options {
    owner: u32,
    gateways: BTreeMap<u32, String>,
    dir: PathBuf,
    socket: PathBuf,
}
impl Options {
    fn parse(mut args: impl Iterator<Item = OsString>) -> Result<Self> {
        let owner = unix_peer::current_process_uid().map_err(io_error)?;
        if owner == 0 {
            return Err(Error::Storage);
        }
        let mut gateways = BTreeMap::new();
        let mut dir = None;
        let mut socket = None;
        while let Some(flag) = args.next() {
            let value = args.next().ok_or(Error::Invalid)?;
            match flag.to_str() {
                Some("--state-dir") if dir.is_none() => dir = Some(PathBuf::from(value)),
                Some("--socket") if socket.is_none() => socket = Some(PathBuf::from(value)),
                Some("--gateway") => {
                    let (uid, principal) = value
                        .to_str()
                        .and_then(|s| s.split_once('='))
                        .ok_or(Error::Invalid)?;
                    let uid = uid.parse().map_err(|_| Error::Invalid)?;
                    if uid == owner
                        || uid == 0
                        || principal.is_empty()
                        || gateways.insert(uid, principal.to_owned()).is_some()
                    {
                        return Err(Error::Invalid);
                    }
                }
                _ => return Err(Error::Invalid),
            }
        }
        if gateways.is_empty() {
            return Err(Error::Invalid);
        }
        Ok(Self {
            owner,
            gateways,
            dir: dir.ok_or(Error::Invalid)?,
            socket: socket.ok_or(Error::Invalid)?,
        })
    }
}

fn read_request(stream: &mut UnixStream) -> Result<V> {
    let mut bytes = Vec::new();
    let mut chunk = [0; 8192];
    let until = Instant::now() + Duration::from_secs(5);
    loop {
        let remaining = until
            .checked_duration_since(Instant::now())
            .ok_or(Error::Invalid)?;
        stream.set_read_timeout(Some(remaining)).map_err(io_error)?;
        let size = stream.read(&mut chunk).map_err(|_| Error::Invalid)?;
        if size == 0 {
            break;
        }
        if bytes.len() + size > MAX_BYTES {
            return Err(Error::Invalid);
        }
        bytes.extend_from_slice(&chunk[..size]);
    }
    if bytes.pop() != Some(b'\n') || bytes.contains(&b'\n') {
        return Err(Error::Invalid);
    }
    let request = parse(&bytes).map_err(|_| Error::Invalid)?;
    if !matches!(&request,V::Object(items) if items.len()==2)
        || !matches!(request.get("args"), Some(V::Object(_)))
        || request.get("verb").and_then(V::as_str).is_none()
    {
        return Err(Error::Invalid);
    }
    Ok(request)
}
fn write_reply(
    stream: &mut UnixStream,
    reply: std::result::Result<V, approval::Fault>,
) -> Result<()> {
    let body = match reply {
        Ok(v) => V::Object(vec![("result".into(), v)]),
        Err(e) => V::Object(vec![(
            "refusal".into(),
            e.code().map_or(V::Null, |n| V::unsigned(n.into())),
        )]),
    };
    let mut bytes = encode_sorted(&body).map_err(|_| Error::Invalid)?;
    bytes.push(b'\n');
    let until = Instant::now() + Duration::from_secs(5);
    let mut rest = bytes.as_slice();
    while !rest.is_empty() {
        let remaining = until
            .checked_duration_since(Instant::now())
            .ok_or(Error::Invalid)?;
        stream
            .set_write_timeout(Some(remaining))
            .map_err(io_error)?;
        let n = stream.write(rest).map_err(|_| Error::Invalid)?;
        if n == 0 {
            return Err(Error::Invalid);
        }
        rest = &rest[n..];
    }
    Ok(())
}

/// Run on a private directory containing plan.json, signing.key and
/// journal/ and draws/. The fresh socket belongs in a separate 0750 directory with
/// the gateway group. Never replace an existing listener on restart.
pub fn serve(args: impl Iterator<Item = OsString>) -> Result<()> {
    let opts = Options::parse(args)?;
    journal::owner_dir(&opts.dir, opts.owner, true)?;
    let parent = opts.socket.parent().ok_or(Error::Storage)?;
    journal::owner_dir(parent, opts.owner, false)?;
    let bytes = journal::private_file(&opts.dir.join("plan.json"), opts.owner, MAX_BYTES)?;
    let plan = Plan::parse(&bytes)?;
    plan.verify_gateways(&opts.gateways)?;
    if plan.scorer_build() != measured_build()? {
        return Err(Error::Replay);
    }
    let signing = journal::private_file(&opts.dir.join("signing.key"), opts.owner, 32)?
        .try_into()
        .map_err(|_| Error::Storage)?;
    let journal = PrivateJournal::open(&opts.dir.join("journal"))?;
    let mut state = Custody::open(plan, signing, journal)?;
    let mut approvals = approval::Host::open(&opts.dir, opts.owner)?;
    let mut random = DurableEntropy::open(&opts.dir.join("draws"), &signing)?;
    let listener = UnixListener::bind(&opts.socket).map_err(io_error)?;
    fs::set_permissions(&opts.socket, fs::Permissions::from_mode(0o660)).map_err(io_error)?;
    for incoming in listener.incoming() {
        let mut stream = incoming.map_err(io_error)?;
        let Ok(uid) = unix_peer::blocking_peer_uid(&mut stream) else {
            continue;
        };
        let principal = opts.gateways.get(&uid);
        if uid != opts.owner && principal.is_none() {
            continue;
        }
        let Ok(request) = read_request(&mut stream) else {
            let _ = write_reply(&mut stream, Err(Error::Invalid.into()));
            continue;
        };
        let Some(verb) = request.get("verb").and_then(V::as_str) else {
            continue;
        };
        let Some(args) = request.get("args") else {
            continue;
        };
        let reply = if approval::handles(verb) {
            match approvals.as_mut() {
                Some(host) => host.request(&state, principal.map(String::as_str), verb, args),
                None => Err(Error::Visibility.into()),
            }
        } else if let Some(principal) = principal {
            state
                .actor(principal, verb, args, &mut random)
                .map_err(Into::into)
        } else if verb == "stop" && matches!(args,V::Object(entries) if entries.is_empty()) {
            let _ = write_reply(&mut stream, Ok(V::Bool(true)));
            break;
        } else {
            let bound = match (verb, approvals.as_ref()) {
                ("close", Some(host)) => host.require_head(&state, args),
                _ => Ok(()),
            };
            bound.and_then(|()| state.control(verb, args, &mut random).map_err(Into::into))
        };
        let uncertain = reply.as_ref().err().is_some_and(|e| e.uncertain());
        // A dropped response must not undo an acknowledged durable page.
        let _ = write_reply(&mut stream, reply);
        if uncertain {
            return Err(Error::Storage);
        }
    }
    Ok(())
}
