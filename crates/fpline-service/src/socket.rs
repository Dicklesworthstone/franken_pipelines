//! Local Unix domain socket server for `fplined` (zero TCP listeners, zero outbound sockets).
//!
//! Wire framing (one NDJSON line per request, one NDJSON line per reply):
//! Request: `{"credential_id":"...","token":"...","peer_uid":501,"audience":"fplined","verb":"doctor.run","args":{...},"idempotency_key":null}`
//! Reply:   `{"exit":0,"human":"...","envelope":{...FMT-ENV-1...}}`
//!
//! `peer_uid` is optional legacy metadata, never an authentication input. The
//! connected socket supplies the UID and this service fixes the audience.

use std::collections::BTreeMap;
use std::io::{BufRead, BufReader, ErrorKind, Read, Write};
use std::os::unix::fs::{FileTypeExt, PermissionsExt};
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::{Path, PathBuf};
use std::time::Duration;

use fpline_envelope::{Envelope, ExitCode, JsonValue, Mode, Refusal, json};
use fpline_runtime::unix_peer::blocking_peer_uid;

use crate::daemon::{ServiceNode, ServiceRequest};
use crate::session::SessionCredential;

/// Default per-peer read/write deadline so a stalled peer cannot wedge the daemon.
pub const DEFAULT_PEER_IO_TIMEOUT: Duration = Duration::from_secs(5);
const SERVICE_AUDIENCE: &str = "fplined";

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

/// Handle a single request stream with an explicit per-peer read/write timeout.
pub fn handle_connection_with_timeout(
    node: &mut ServiceNode,
    mut stream: UnixStream,
    io_timeout: Duration,
) -> Result<(), String> {
    let _ = stream.set_read_timeout(Some(io_timeout));
    let _ = stream.set_write_timeout(Some(io_timeout));
    let peer_uid = match blocking_peer_uid(&mut stream) {
        Ok(uid) => uid,
        Err(_) => {
            let (exit, human, envelope) = wire_authentication_refusal(
                "The service could not verify the connected process's kernel credentials.",
            )?;
            return write_wire_reply(&mut stream, exit, human, envelope);
        }
    };
    let reader_stream = stream
        .try_clone()
        .map_err(|e| format!("clone unix stream: {e}"))?;
    let mut reader = BufReader::new(reader_stream.take((json::MAX_BYTES as u64) + 1));
    let mut line = String::new();
    let n = reader
        .read_line(&mut line)
        .map_err(|e| format!("read unix socket request: {e}"))?;
    if n == 0 {
        return Ok(());
    }
    let (exit, human, env_val) = if line.len() > json::MAX_BYTES {
        let refusal = Refusal::new(
            201,
            "RequestTooLarge",
            "Unix socket request exceeded FMT-ENV-1 byte cap.",
            vec![],
            vec![],
        )
        .map_err(|e| format!("build size refusal: {e}"))?;
        let env = Envelope::from_outcome("service.wire", None, Mode::Shadow, Err(refusal))
            .map_err(|e| format!("build size envelope: {e}"))?;
        let ev = env.to_value().map_err(|e| format!("encode size envelope: {e}"))?;
        (ExitCode::Usage, "Request exceeded maximum wire frame size.".to_owned(), ev)
    } else if !line.ends_with('\n') {
        // Strict NDJSON framing: an unterminated half-closed request MUST NOT dispatch or mutate state!
        let refusal = Refusal::new(
            201,
            "UnterminatedNdjsonFrame",
            "Unix socket NDJSON request ended at EOF without trailing newline.",
            vec![],
            vec![],
        )
        .map_err(|e| format!("build frame refusal: {e}"))?;
        let env = Envelope::from_outcome("service.wire", None, Mode::Shadow, Err(refusal))
            .map_err(|e| format!("build frame envelope: {e}"))?;
        let ev = env.to_value().map_err(|e| format!("encode frame envelope: {e}"))?;
        (
            ExitCode::Usage,
            "Unterminated NDJSON request frame (missing trailing newline).".to_owned(),
            ev,
        )
    } else {
        match decode_wire_request(line.as_bytes(), peer_uid) {
            Ok(req) => {
                let reply = node.dispatch(req);
                let ev = reply
                    .envelope
                    .to_value()
                    .map_err(|e| format!("encode reply envelope: {e}"))?;
                (reply.exit, reply.human, ev)
            }
            Err(WireRequestError::AudienceMismatch) => wire_authentication_refusal(
                "The requested audience is not this fplined service.",
            )?,
            Err(WireRequestError::Malformed) => {
                let refusal = Refusal::new(
                    201,
                    "MalformedWireRequest",
                    "Unix socket request JSON is malformed or missing required typed fields.",
                    vec![],
                    vec![],
                )
                .map_err(|e| format!("build parse refusal: {e}"))?;
                let env = Envelope::from_outcome("service.wire", None, Mode::Shadow, Err(refusal))
                    .map_err(|e| format!("build parse envelope: {e}"))?;
                let ev = env.to_value().map_err(|e| format!("encode parse envelope: {e}"))?;
                (
                    ExitCode::Usage,
                    "Malformed Unix socket request JSON.".to_owned(),
                    ev,
                )
            }
        }
    };
    write_wire_reply(&mut stream, exit, human, env_val)
}

fn wire_authentication_refusal(why: &str) -> Result<(ExitCode, String, JsonValue), String> {
    let refusal = Refusal::new(305, "WorldMismatch", why, vec![], vec![])
        .map_err(|error| format!("build authentication refusal: {error}"))?;
    let envelope = Envelope::from_outcome("service.wire", None, Mode::Shadow, Err(refusal))
        .and_then(|envelope| envelope.to_value())
        .map_err(|error| format!("encode authentication refusal: {error}"))?;
    Ok((ExitCode::Authorization, why.to_owned(), envelope))
}

fn write_wire_reply(
    stream: &mut UnixStream,
    exit: ExitCode,
    human: String,
    env_val: JsonValue,
) -> Result<(), String> {
    let wire = JsonValue::Object(BTreeMap::from([
        ("exit".into(), JsonValue::unsigned(exit as u64)),
        ("human".into(), JsonValue::string(&human)),
        ("envelope".into(), env_val),
    ]));
    let mut bytes = json::encode(&wire).map_err(|e| format!("encode wire reply: {e}"))?;
    bytes.push(b'\n');
    stream
        .write_all(&bytes)
        .and_then(|()| stream.flush())
        .map_err(|e| format!("write unix socket reply: {e}"))?;
    Ok(())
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
    if let Some(parent) = socket_path.parent()
        && !parent.as_os_str().is_empty()
    {
        std::fs::create_dir_all(parent).map_err(|e| format!("create socket parent dir: {e}"))?;
        let _ = std::fs::set_permissions(parent, std::fs::Permissions::from_mode(0o700));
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
    let mut served = 0usize;
    for incoming in listener.incoming() {
        let stream = incoming.map_err(|e| format!("accept unix socket: {e}"))?;
        let _ = handle_connection_with_timeout(node, stream, io_timeout);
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
    // Accept the old field's shape for wire compatibility, but discard its value.
    // Only the kernel identity obtained before decoding reaches authentication.
    match map.remove("peer_uid") {
        Some(JsonValue::Number(s)) => {
            s.parse::<u32>().map_err(|_| WireRequestError::Malformed)?;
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
