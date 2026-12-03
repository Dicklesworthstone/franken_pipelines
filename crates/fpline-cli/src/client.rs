//! Local Unix-socket RPC client for `fplined` and §39.11 F1 stopped-daemon handling.
//!
//! `fpline-cli` (`Layer::U`) never links `fpline-service` (`Layer::H`); all daemon
//! requests cross the local Unix domain socket with one NDJSON line per call.

use std::collections::BTreeMap;
use std::fs;
use std::io::{BufRead, BufReader, Read, Write};
use std::os::unix::net::UnixStream;
use std::path::Path;

use fpline_verbs::Refusal;
use fpline_verbs::wire::{Envelope, ExitCode, JsonValue, Mode, json};

/// Parsed daemon-backed CLI invocation ready for Unix-socket dispatch.
#[derive(Clone, Debug)]
pub struct DaemonInvocation {
    pub verb: &'static str,
    pub args: BTreeMap<String, JsonValue>,
    pub idempotency_key: Option<String>,
    pub socket_path: Option<String>,
    pub credential_id: String,
    pub token: String,
    pub peer_uid: u32,
    pub public_snapshot_path: Option<String>,
}

/// Terminal CLI outcome ready for stdout framing (always 1 valid `FMT-ENV-1` line + designed exit).
pub struct DaemonOutcome {
    pub envelope_line: Vec<u8>,
    pub exit: ExitCode,
    pub human: String,
}

/// Try to parse a daemon-backed M0 command. Returns `Ok(None)` if the command is not
/// a daemon verb (so offline discovery / `stack show` / usage handling runs unchanged).
pub fn parse_daemon_command(words: &[&str]) -> Result<Option<DaemonInvocation>, &'static str> {
    let (verb, rest): (&'static str, &[&str]) = match words {
        ["doctor", rest @ ..] => ("doctor.run", rest),
        ["log", "show", rest @ ..] => ("log.show", rest),
        ["log", "verify", rest @ ..] => ("log.verify", rest),
        ["anchor", "show", rest @ ..] => ("anchor.show", rest),
        ["anchor", "diff", rest @ ..] => ("anchor.diff", rest),
        ["repair", "prepare", rest @ ..] => ("repair.prepare", rest),
        ["repair", "run", rest @ ..] => ("repair.run", rest),
        ["filing", "ingest", rest @ ..] => ("filing.ingest", rest),
        ["filing", "query", rest @ ..] => ("filing.query", rest),
        ["tariff", "search", rest @ ..] => ("tariff.search", rest),
        ["tariff", "ceiling", rest @ ..] => ("tariff.ceiling", rest),
        ["cert", "show", rest @ ..] => ("cert.show", rest),
        ["snapshot", "export-public", rest @ ..] => ("snapshot.export_public", rest),
        _ => return Ok(None),
    };

    let mut args = BTreeMap::new();
    let mut idempotency_key = None;
    let mut socket_path = std::env::var("FPLINE_SOCKET").ok();
    let mut credential_id = std::env::var("FPLINE_CREDENTIAL_ID").unwrap_or_default();
    let mut token = std::env::var("FPLINE_TOKEN").unwrap_or_default();
    let mut peer_uid: u32 = std::env::var("FPLINE_PEER_UID")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(0);
    let mut public_snapshot_path = std::env::var("FPLINE_PUBLIC_SNAPSHOT").ok();

    let mut i = 0;
    while i < rest.len() {
        match rest[i] {
            "--socket" if i + 1 < rest.len() => {
                socket_path = Some(rest[i + 1].to_owned());
                i += 2;
            }
            "--credential-id" if i + 1 < rest.len() => {
                credential_id = rest[i + 1].to_owned();
                i += 2;
            }
            "--token" if i + 1 < rest.len() => {
                token = rest[i + 1].to_owned();
                i += 2;
            }
            "--peer-uid" if i + 1 < rest.len() => {
                peer_uid = rest[i + 1].parse().map_err(|_| "invalid --peer-uid")?;
                i += 2;
            }
            "--public-snapshot" if i + 1 < rest.len() => {
                public_snapshot_path = Some(rest[i + 1].to_owned());
                i += 2;
            }
            "--idempotency-key" if i + 1 < rest.len() => {
                idempotency_key = Some(rest[i + 1].to_owned());
                i += 2;
            }
            "--context" if i + 1 < rest.len() => {
                args.insert("context".into(), JsonValue::string(rest[i + 1]));
                i += 2;
            }
            "--limit" if i + 1 < rest.len() => {
                let n: u64 = rest[i + 1].parse().map_err(|_| "invalid --limit")?;
                args.insert("limit".into(), JsonValue::unsigned(n));
                i += 2;
            }
            "--cursor" if i + 1 < rest.len() => {
                args.insert("cursor".into(), JsonValue::string(rest[i + 1]));
                i += 2;
            }
            "--quarantine-torn-tail" => {
                args.insert("quarantine_torn_tail".into(), JsonValue::Bool(true));
                i += 1;
            }
            "--from" if i + 1 < rest.len() => {
                args.insert("from".into(), JsonValue::string(rest[i + 1]));
                i += 2;
            }
            "--to" if i + 1 < rest.len() => {
                args.insert("to".into(), JsonValue::string(rest[i + 1]));
                i += 2;
            }
            "--subject" if i + 1 < rest.len() => {
                args.insert("subject".into(), JsonValue::string(rest[i + 1]));
                i += 2;
            }
            "--kind" if i + 1 < rest.len() => {
                args.insert("kind".into(), JsonValue::string(rest[i + 1]));
                i += 2;
            }
            "--digest" if i + 1 < rest.len() => {
                args.insert("digest".into(), JsonValue::string(rest[i + 1]));
                i += 2;
            }
            "--fact-id" if i + 1 < rest.len() => {
                args.insert("fact_id".into(), JsonValue::string(rest[i + 1]));
                i += 2;
            }
            "--company-id" if i + 1 < rest.len() => {
                args.insert("company_id".into(), JsonValue::string(rest[i + 1]));
                i += 2;
            }
            "--form-kind" if i + 1 < rest.len() => {
                args.insert("form_kind".into(), JsonValue::string(rest[i + 1]));
                i += 2;
            }
            "--report-year" if i + 1 < rest.len() => {
                let y: u64 = rest[i + 1].parse().map_err(|_| "invalid --report-year")?;
                args.insert("report_year".into(), JsonValue::unsigned(y));
                i += 2;
            }
            "--amount-mantissa" if i + 1 < rest.len() => {
                args.insert("amount_mantissa".into(), JsonValue::string(rest[i + 1]));
                i += 2;
            }
            "--amount-scale" if i + 1 < rest.len() => {
                let s: u64 = rest[i + 1].parse().map_err(|_| "invalid --amount-scale")?;
                args.insert("amount_scale".into(), JsonValue::unsigned(s));
                i += 2;
            }
            "--allow-older-cut" => {
                args.insert("allow_older_cut".into(), JsonValue::Bool(true));
                i += 1;
            }
            "--query" if i + 1 < rest.len() => {
                args.insert("query".into(), JsonValue::string(rest[i + 1]));
                i += 2;
            }
            "--draft-note" if i + 1 < rest.len() => {
                args.insert("draft_note".into(), JsonValue::string(rest[i + 1]));
                i += 2;
            }
            "--prior-units" if i + 1 < rest.len() => {
                args.insert("prior_units".into(), JsonValue::string(rest[i + 1]));
                i += 2;
            }
            "--multiplier-millionths" if i + 1 < rest.len() => {
                args.insert("multiplier_millionths".into(), JsonValue::string(rest[i + 1]));
                i += 2;
            }
            "--source-ref" if i + 1 < rest.len() => {
                args.insert("source_ref".into(), JsonValue::string(rest[i + 1]));
                i += 2;
            }
            "--cert-id" if i + 1 < rest.len() => {
                args.insert("cert_id".into(), JsonValue::string(rest[i + 1]));
                i += 2;
            }
            _ => return Err("unknown or incomplete daemon option"),
        }
    }

    Ok(Some(DaemonInvocation {
        verb,
        args,
        idempotency_key,
        socket_path,
        credential_id,
        token,
        peer_uid,
        public_snapshot_path,
    }))
}

/// Dispatch `inv` to `fplined` over Unix socket, or enforce §39.11 F1 stopped-daemon rules.
pub fn execute_daemon_invocation(inv: &DaemonInvocation) -> DaemonOutcome {
    if let Some(ref sock) = inv.socket_path
        && let Ok(mut stream) = UnixStream::connect(Path::new(sock))
    {
        let wire_req = JsonValue::Object(BTreeMap::from([
            ("credential_id".into(), JsonValue::string(&inv.credential_id)),
            ("token".into(), JsonValue::string(&inv.token)),
            ("peer_uid".into(), JsonValue::unsigned(u64::from(inv.peer_uid))),
            ("audience".into(), JsonValue::string("fplined")),
            ("verb".into(), JsonValue::string(inv.verb)),
            ("args".into(), JsonValue::Object(inv.args.clone())),
            (
                "idempotency_key".into(),
                inv.idempotency_key
                    .as_deref()
                    .map_or(JsonValue::Null, JsonValue::string),
            ),
        ]));
        if let Ok(mut bytes) = json::encode(&wire_req) {
            bytes.push(b'\n');
            if stream.write_all(&bytes).and_then(|()| stream.flush()).is_ok() {
                let mut line = String::new();
                if BufReader::new(stream.take((json::MAX_BYTES as u64) + 1))
                    .read_line(&mut line)
                    .is_ok()
                    && line.len() <= json::MAX_BYTES
                    && let Ok(val) = json::parse(line.as_bytes())
                {
                    let exit_u8 = match val.get("exit") {
                        Some(JsonValue::Number(s)) => s.parse::<u8>().unwrap_or(5),
                        _ => 5,
                    };
                    let exit = ExitCode::try_from(exit_u8).unwrap_or(ExitCode::FoundationIo);
                    let human = val
                        .get("human")
                        .and_then(JsonValue::as_str)
                        .unwrap_or("")
                        .to_owned();
                    if let Some(env_val) = val.get("envelope")
                        && let Ok(mut env_bytes) = json::encode(env_val)
                    {
                        env_bytes.push(b'\n');
                        return DaemonOutcome {
                            envelope_line: env_bytes,
                            exit,
                            human,
                        };
                    }
                }
            }
        }
        return daemon_io_refusal(inv.verb, "fplined connection dropped before terminal envelope (status indeterminate; replay or query status before retrying).", ExitCode::Indeterminate, 505, "Indeterminate");
    }

    // §39.11 F1: When fplined is down, ONLY a pre-exported stale Public-lane snapshot may be served
    // for public read-only metadata (`anchor.show`); every other read and every write MUST exit 4!
    if inv.verb == "anchor.show"
        && let Some(ref snap_path) = inv.public_snapshot_path
        && let Ok(meta) = fs::metadata(snap_path)
        && meta.len() <= json::MAX_BYTES as u64
        && let Ok(bytes) = fs::read(snap_path)
        && let Ok(JsonValue::Object(mut snap_map)) = json::parse(&bytes)
        && snap_map.get("lane").and_then(JsonValue::as_str) == Some("public")
    {
        let anchor = snap_map
            .get("anchor")
            .and_then(JsonValue::as_str)
            .map(ToOwned::to_owned);
        snap_map.insert("stale".into(), JsonValue::Bool(true));
        snap_map.insert("served_offline_f1".into(), JsonValue::Bool(true));
        if let Ok(env) = Envelope::result(inv.verb, anchor, Mode::Shadow, snap_map)
            && let Ok(line) = env.encode_line()
        {
            return DaemonOutcome {
                envelope_line: line,
                exit: ExitCode::Ok,
                human: "Served pre-exported stale Public-lane F1 snapshot (fplined stopped).".into(),
            };
        }
    }

    daemon_io_refusal(
        inv.verb,
        "fplined is unavailable; only a pre-exported Public snapshot can be served offline (§39.11 F1). Fix: fplined --role daemon --socket <path>",
        ExitCode::Degraded,
        542,
        "WriterDegraded",
    )
}

fn daemon_io_refusal(
    verb: &str,
    why: &str,
    exit: ExitCode,
    code: u16,
    title: &str,
) -> DaemonOutcome {
    let refusal = Refusal::new(code, title, why, vec![], vec![]).expect("valid refusal");
    let env = Envelope::from_outcome(verb, None, Mode::Shadow, Err(refusal))
        .expect("valid refusal envelope");
    let envelope_line = env.encode_line().expect("encode refusal envelope");
    DaemonOutcome {
        envelope_line,
        exit,
        human: format!("FPLINE-REF-{code:03} {title}: {why}"),
    }
}
