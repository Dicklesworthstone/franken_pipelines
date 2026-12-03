//! Local Unix domain socket server for `fplined` (zero TCP listeners, zero outbound sockets).
//!
//! Wire framing (one NDJSON line per request, one NDJSON line per reply):
//! Request: `{"credential_id":"...","token":"...","peer_uid":501,"audience":"fplined","verb":"doctor.run","args":{...},"idempotency_key":null}`
//! Reply:   `{"exit":0,"human":"...","envelope":{...FMT-ENV-1...}}`

use std::collections::BTreeMap;
use std::io::{BufRead, BufReader, Read, Write};
use std::os::unix::fs::PermissionsExt;
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::Path;

use fpline_envelope::{Envelope, ExitCode, JsonValue, Mode, Refusal, json};

use crate::daemon::{ServiceNode, ServiceRequest};
use crate::session::SessionCredential;

/// Handle a single request stream (one bounded NDJSON line in -> one NDJSON line out).
pub fn handle_connection(node: &mut ServiceNode, mut stream: UnixStream) -> Result<(), String> {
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
    } else {
        match decode_wire_request(line.as_bytes()) {
            Ok(req) => {
                let reply = node.dispatch(req);
                let ev = reply
                    .envelope
                    .to_value()
                    .map_err(|e| format!("encode reply envelope: {e}"))?;
                (reply.exit, reply.human, ev)
            }
            Err(_parse_err) => {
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

/// Bind a local Unix domain socket (owner-only 0600) and serve up to `max_requests`.
pub fn serve_unix_socket(
    node: &mut ServiceNode,
    socket_path: &Path,
    max_requests: Option<usize>,
) -> Result<usize, String> {
    if let Some(parent) = socket_path.parent()
        && !parent.as_os_str().is_empty()
    {
        std::fs::create_dir_all(parent).map_err(|e| format!("create socket parent dir: {e}"))?;
    }
    let listener = UnixListener::bind(socket_path)
        .map_err(|e| format!("bind unix socket {}: {e}", socket_path.display()))?;
    std::fs::set_permissions(socket_path, std::fs::Permissions::from_mode(0o600))
        .map_err(|e| format!("chmod 0600 unix socket {}: {e}", socket_path.display()))?;
    if max_requests == Some(0) {
        return Ok(0);
    }
    let mut served = 0usize;
    for incoming in listener.incoming() {
        let stream = incoming.map_err(|e| format!("accept unix socket: {e}"))?;
        let _ = handle_connection(node, stream);
        served += 1;
        if let Some(limit) = max_requests
            && served >= limit
        {
            break;
        }
    }
    Ok(served)
}

fn decode_wire_request(bytes: &[u8]) -> Result<ServiceRequest, String> {
    let val = json::parse(bytes).map_err(|e| format!("invalid request JSON: {e}"))?;
    let JsonValue::Object(mut map) = val else {
        return Err("request must be a JSON object".into());
    };
    let credential_id = map
        .remove("credential_id")
        .and_then(|v| v.as_str().map(ToOwned::to_owned))
        .unwrap_or_default();
    let token = map
        .remove("token")
        .and_then(|v| v.as_str().map(ToOwned::to_owned))
        .unwrap_or_default();
    let peer_uid = match map.remove("peer_uid") {
        Some(JsonValue::Number(s)) => s
            .parse::<u32>()
            .map_err(|_| "request 'peer_uid' must be a u32")?,
        None | Some(JsonValue::Null) => 0,
        _ => return Err("request 'peer_uid' must be a u32".into()),
    };
    let audience = map
        .remove("audience")
        .and_then(|v| v.as_str().map(ToOwned::to_owned))
        .unwrap_or_else(|| "fplined".to_owned());
    let verb = map
        .remove("verb")
        .and_then(|v| v.as_str().map(ToOwned::to_owned))
        .ok_or("request missing 'verb'")?;
    let args = match map.remove("args") {
        Some(JsonValue::Object(m)) => m,
        None | Some(JsonValue::Null) => BTreeMap::new(),
        _ => return Err("request 'args' must be an object".into()),
    };
    let idempotency_key = match map.remove("idempotency_key") {
        None | Some(JsonValue::Null) => None,
        Some(JsonValue::String(s)) if !s.is_empty() => Some(s),
        Some(JsonValue::String(_)) => return Err("request 'idempotency_key' must not be empty".into()),
        _ => return Err("request 'idempotency_key' must be a string or null".into()),
    };
    Ok(ServiceRequest {
        credential: SessionCredential {
            credential_id,
            token,
        },
        peer_uid,
        audience,
        verb,
        args,
        idempotency_key,
    })
}
