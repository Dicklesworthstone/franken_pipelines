//! Local Unix-socket RPC client for `fplined` and §39.11 F1 stopped-daemon handling.
//!
//! `fpline-cli` (`Layer::U`) never links `fpline-service` (`Layer::H`); all daemon
//! requests cross the local Unix domain socket with one NDJSON line per call.

use std::collections::BTreeMap;
use std::fs::{self, File};
use std::io::{BufRead, BufReader, Read, Write};
use std::os::unix::net::UnixStream;
use std::path::Path;
use std::time::Duration;

use fpline_verbs::Refusal;
use fpline_verbs::wire::{Envelope, ExitCode, JsonValue, Mode, json, validate_ndjson};

const CLIENT_WRITE_TIMEOUT: Duration = Duration::from_secs(5);
const CLIENT_READ_TIMEOUT: Duration = Duration::from_secs(10);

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
pub fn parse_daemon_command(
    words: &[&str], catalog: &fpline_verbs::SurfaceCatalog<crate::catalog::Handler>,
) -> Result<Option<DaemonInvocation>, &'static str> {
    let (verb, rest): (&'static str, &[&str]) = match words {
        ["replay", "verify", rest @ ..] => ("replay.verify", rest),
        ["doctor", rest @ ..] => ("doctor.run", rest),
        ["log", "show", rest @ ..] => ("log.show", rest),
        ["log", "verify", rest @ ..] => ("log.verify", rest),
        ["anchor", "show", rest @ ..] => ("anchor.show", rest),
        ["anchor", "diff", rest @ ..] => ("anchor.diff", rest),
        ["repair", "prepare", rest @ ..] => ("repair.prepare", rest),
        ["repair", "run", rest @ ..] => ("repair.run", rest),
        ["filing", "ingest", rest @ ..] => ("filing.ingest", rest),
        ["filing", "query", rest @ ..] => ("filing.query", rest),
        ["filing", "get", rest @ ..] => ("filing.get", rest),
        ["tariff", "search", rest @ ..] => ("tariff.search", rest),
        ["tariff", "cos", "run", rest @ ..] => ("tariff.cos", rest),
        ["tariff", "ceiling", "run", rest @ ..] => ("tariff.ceiling", rest),
        ["tariff", "ceiling", rest @ ..] => ("tariff.ceiling", rest),
        ["ratebase", "pct", rest @ ..] => ("ratebase.pct", rest),
        ["ratebase", "kahn", rest @ ..] => ("ratebase.kahn", rest),
        ["ratebase", "screen", "run", rest @ ..] => ("ratebase.screen", rest),
        ["ratebase", "screen", "register" | "record", rest @ ..] => ("ratebase.screen.register", rest),
        ["ratebase", "screen", rest @ ..] => ("ratebase.screen", rest),
        ["ratebase", "known-answer", "run", rest @ ..] => ("ratebase.known_answer", rest),
        ["ratebase", "known-answer", rest @ ..] => ("ratebase.known_answer", rest),
        ["forecast", "register", rest @ ..] => ("forecast.register", rest),
        ["forecast", "receipt", "record", rest @ ..] => ("forecast.receipt.record", rest),
        ["forecast", "show", rest @ ..] => ("forecast.show", rest),
        ["forecast", "resolve", rest @ ..] => ("forecast.resolve", rest),
        ["crosswalk", "normalize", rest @ ..] => ("crosswalk.normalize", rest),
        ["packet", "prepare", rest @ ..] => ("packet.prepare", rest),
        ["open", "list", rest @ ..] => ("open.list", rest),
        ["open", "show", rest @ ..] => ("open.show", rest),
        ["open", "resolve", rest @ ..] => ("open.resolve", rest),
        ["explain", rest @ ..] => ("explain.id", rest),
        ["cert", "show", rest @ ..] => ("cert.show", rest),
        ["snapshot", "export-public", rest @ ..] => ("snapshot.export_public", rest),
        _ => return Ok(None),
    };

    // Keep the daemon parser and generated anchor.diff surface in agreement,
    // including the --flag=value form emitted by typed read actions.
    let mut args = BTreeMap::new();
    let normalized = if matches!(verb, "filing.query" | "ratebase.known_answer" | "forecast.show" | "tariff.ceiling") {
        let (domain, transport) = catalog_read_arguments(verb, rest, catalog)?;
        args = domain;
        Some(transport)
    } else if verb == "anchor.diff" {
        Some(normalize_anchor_diff_options(rest)?)
    } else if verb == "explain.id" {
        Some(normalize_explain_options(rest)?)
    } else if matches!(verb, "ratebase.screen" | "ratebase.screen.register" | "forecast.register" | "forecast.resolve" | "forecast.receipt.record") {
        Some(normalize_domain_options(verb, rest)?)
    } else {
        None
    };
    let normalized_refs = normalized
        .as_ref()
        .map(|words| words.iter().map(String::as_str).collect::<Vec<_>>());
    let rest = normalized_refs.as_deref().unwrap_or(rest);

    let mut idempotency_key = None;
    let mut socket_path = std::env::var("FPLINE_SOCKET").ok();
    let mut credential_id = std::env::var("FPLINE_CREDENTIAL_ID").unwrap_or_default();
    let mut token = std::env::var("FPLINE_TOKEN").unwrap_or_default();
    let env_peer_uid = std::env::var("FPLINE_PEER_UID")
        .ok()
        .and_then(|s| s.parse::<u32>().ok());
    let mut peer_uid_explicit = env_peer_uid.is_some();
    let mut peer_uid: u32 = env_peer_uid.unwrap_or(0);
    let mut public_snapshot_path = std::env::var("FPLINE_PUBLIC_SNAPSHOT").ok();
    let mut credential_file = std::env::var("FPLINE_CREDENTIAL_FILE").ok();

    let mut i = 0;
    while i < rest.len() {
        match rest[i] {
            "--socket" if i + 1 < rest.len() => {
                socket_path = Some(rest[i + 1].to_owned());
                i += 2;
            }
            "--credential-file" if i + 1 < rest.len() => {
                credential_file = Some(rest[i + 1].to_owned());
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
                peer_uid_explicit = true;
                i += 2;
            }
            "--public-snapshot" if i + 1 < rest.len() => {
                public_snapshot_path = Some(rest[i + 1].to_owned());
                i += 2;
            }
            "--idempotency-key" | "--key" if i + 1 < rest.len() => {
                idempotency_key = Some(rest[i + 1].to_owned());
                i += 2;
            }
            option if verb == "replay.verify" && (option == "--anchor" || option.starts_with("--anchor=")) => {
                let value = if let Some(id) = option.strip_prefix("--anchor=") { id } else {
                    i += 1;
                    *rest.get(i).ok_or("missing --anchor")?
                };
                if !canonical_anchor_id(value) || args.insert("anchor".into(), JsonValue::string(value)).is_some() {
                    return Err("replay verify requires one canonical --anchor");
                }
                i += 1;
            }
            "--context" if i + 1 < rest.len() => {
                args.insert("context".into(), JsonValue::string(rest[i + 1]));
                i += 2;
            }
            "--row-offset" if verb == "ratebase.screen" && i + 1 < rest.len() => {
                let offset: u64 = rest[i + 1].parse().map_err(|_| "invalid --row-offset")?;
                if args.insert("row_offset".into(), JsonValue::unsigned(offset)).is_some() {
                    return Err("row offset must be supplied once");
                }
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
            "--company-id" | "--cid" if i + 1 < rest.len() => {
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
            "--report-year-min" if i + 1 < rest.len() => {
                let y: u64 = rest[i + 1].parse().map_err(|_| "invalid --report-year-min")?;
                args.insert("report_year_min".into(), JsonValue::unsigned(y));
                i += 2;
            }
            "--report-year-max" if i + 1 < rest.len() => {
                let y: u64 = rest[i + 1].parse().map_err(|_| "invalid --report-year-max")?;
                args.insert("report_year_max".into(), JsonValue::unsigned(y));
                i += 2;
            }
            "--min-amount-mantissa" if i + 1 < rest.len() => {
                args.insert("min_amount_mantissa".into(), JsonValue::string(rest[i + 1]));
                i += 2;
            }
            "--min-amount-scale" if i + 1 < rest.len() => {
                let s: u64 = rest[i + 1].parse().map_err(|_| "invalid --min-amount-scale")?;
                args.insert("min_amount_scale".into(), JsonValue::unsigned(s));
                i += 2;
            }
            "--max-amount-mantissa" if i + 1 < rest.len() => {
                args.insert("max_amount_mantissa".into(), JsonValue::string(rest[i + 1]));
                i += 2;
            }
            "--max-amount-scale" if i + 1 < rest.len() => {
                let s: u64 = rest[i + 1].parse().map_err(|_| "invalid --max-amount-scale")?;
                args.insert("max_amount_scale".into(), JsonValue::unsigned(s));
                i += 2;
            }
            "--aggregate" => {
                args.insert("aggregate".into(), JsonValue::Bool(true));
                i += 1;
            }
            "--schedule" if i + 1 < rest.len() => {
                args.insert("schedule".into(), JsonValue::string(rest[i + 1]));
                i += 2;
            }
            "--movement" if i + 1 < rest.len() => {
                args.insert("movement".into(), JsonValue::string(rest[i + 1]));
                i += 2;
            }
            "--line-code" if i + 1 < rest.len() => {
                args.insert("line_code".into(), JsonValue::string(rest[i + 1]));
                i += 2;
            }
            "--account" if i + 1 < rest.len() => {
                args.insert("account".into(), JsonValue::string(rest[i + 1]));
                i += 2;
            }
            "--amount-unit" if i + 1 < rest.len() => {
                args.insert("amount_unit".into(), JsonValue::string(rest[i + 1]));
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
            option if option == "--allow-older-cut" || option.starts_with("--allow-older-cut=") => {
                args.insert("allow_older_cut".into(), JsonValue::Bool(screen_boolean(option)?));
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
            "--id" if i + 1 < rest.len() => {
                args.insert("id".into(), JsonValue::string(rest[i + 1]));
                i += 2;
            }
            "--summary-note" if i + 1 < rest.len() => {
                args.insert("summary_note".into(), JsonValue::string(rest[i + 1]));
                i += 2;
            }
            "--prior-rate-units" if i + 1 < rest.len() => {
                args.insert("prior_rate_units".into(), JsonValue::string(rest[i + 1]));
                i += 2;
            }
            "--proposed-rate-units" if i + 1 < rest.len() => {
                args.insert("proposed_rate_units".into(), JsonValue::string(rest[i + 1]));
                i += 2;
            }
            "--earlier-cos-cents" if i + 1 < rest.len() => {
                args.insert("earlier_cos_cents".into(), JsonValue::string(rest[i + 1]));
                i += 2;
            }
            "--later-cos-cents" if i + 1 < rest.len() => {
                args.insert("later_cos_cents".into(), JsonValue::string(rest[i + 1]));
                i += 2;
            }
            "--ppi-base" if i + 1 < rest.len() => {
                args.insert("ppi_base".into(), JsonValue::string(rest[i + 1]));
                i += 2;
            }
            "--ppi-end" if i + 1 < rest.len() => {
                args.insert("ppi_end".into(), JsonValue::string(rest[i + 1]));
                i += 2;
            }
            "--rows-json" if i + 1 < rest.len() => {
                let parsed = json::parse(rest[i + 1].as_bytes())
                    .map_err(|_| "invalid JSON for --rows-json")?;
                if !matches!(parsed, JsonValue::Array(_)) {
                    return Err("--rows-json must be a JSON array");
                }
                args.insert("rows".into(), parsed);
                i += 2;
            }
            "--rows-file" if i + 1 < rest.len() => {
                let bytes = read_bounded_regular_file(Path::new(rest[i + 1]), json::MAX_BYTES)
                    .map_err(|_| "cannot safely read regular bounded --rows-file")?;
                let parsed = json::parse(&bytes).map_err(|_| "invalid JSON in --rows-file")?;
                if !matches!(parsed, JsonValue::Array(_)) {
                    return Err("--rows-file must contain a JSON array");
                }
                args.insert("rows".into(), parsed);
                i += 2;
            }
            "--basis-rows-file" if i + 1 < rest.len() => {
                let bytes = read_bounded_regular_file(Path::new(rest[i + 1]), json::MAX_BYTES)
                    .map_err(|_| "cannot safely read regular bounded --basis-rows-file")?;
                let parsed = json::parse(&bytes).map_err(|_| "invalid JSON in --basis-rows-file")?;
                if !matches!(parsed, JsonValue::Array(_)) {
                    return Err("--basis-rows-file must contain a JSON array");
                }
                args.insert("basis_rows".into(), parsed);
                i += 2;
            }
            "--question-id" if i + 1 < rest.len() => {
                args.insert("question_id".into(), JsonValue::string(rest[i + 1]));
                i += 2;
            }
            "--respondent-id" if i + 1 < rest.len() => {
                args.insert("respondent_id".into(), JsonValue::string(rest[i + 1]));
                i += 2;
            }
            "--target-start-unix-secs" if i + 1 < rest.len() => {
                let ts: u64 = rest[i + 1].parse().map_err(|_| "invalid --target-start-unix-secs")?;
                args.insert("target_start_unix_secs".into(), JsonValue::unsigned(ts));
                i += 2;
            }
            "--trust-anchor-digest" if i + 1 < rest.len() => {
                args.insert("trust_anchor_digest".into(), JsonValue::string(rest[i + 1]));
                i += 2;
            }
            "--log-proof-hex" if verb == "forecast.receipt.record" && i + 1 < rest.len() => {
                if args.insert("log_proof_hex".into(), JsonValue::string(rest[i + 1])).is_some() {
                    return Err("duplicate log proof");
                }
                i += 2;
            }
            "--proof-hex" if i + 1 < rest.len() => {
                args.insert("proof_hex".into(), JsonValue::string(rest[i + 1]));
                i += 2;
            }
            "--registration-id" if i + 1 < rest.len() => {
                if args.contains_key("registration_id") {
                    return Err("forecast registration ID must be supplied once");
                }
                args.insert("registration_id".into(), JsonValue::string(rest[i + 1]));
                i += 2;
            }
            "--correction" if verb == "forecast.resolve" && i + 1 < rest.len() => {
                if !matches!(rest[i + 1], "withheld" | "uncounted") {
                    return Err("invalid --correction (expected withheld|uncounted)");
                }
                args.insert("correction".into(), JsonValue::string(rest[i + 1]));
                i += 2;
            }
            "--reason" if verb == "forecast.resolve" && i + 1 < rest.len() => {
                args.insert("reason".into(), JsonValue::string(rest[i + 1]));
                i += 2;
            }
            "--evidence-locator" if verb == "forecast.resolve" && i + 1 < rest.len() => {
                args.insert("evidence_locator".into(), JsonValue::string(rest[i + 1]));
                i += 2;
            }
            "--evidence-hex" if verb == "forecast.resolve" && i + 1 < rest.len() => {
                args.insert("evidence_hex".into(), JsonValue::string(rest[i + 1]));
                i += 2;
            }
            "--expect-predecessor" if verb == "forecast.resolve" && i + 1 < rest.len() => {
                args.insert("expect_predecessor".into(), JsonValue::string(rest[i + 1]));
                i += 2;
            }
            "--law-kind" if i + 1 < rest.len() => {
                args.insert("law_kind".into(), JsonValue::string(rest[i + 1]));
                i += 2;
            }
            option @ ("--law-points" | "--measure-atoms")
                if verb == "forecast.register" && i + 1 < rest.len() =>
            {
                let name = if option == "--law-points" { "law_points" } else { "measure_atoms" };
                if args.contains_key(name) {
                    return Err("forecast arrays must each be supplied once");
                }
                let array = json::parse(rest[i + 1].as_bytes()).map_err(|_| "invalid forecast array JSON")?;
                if !matches!(&array, JsonValue::Array(_)) {
                    return Err("forecast law points and measure atoms require JSON arrays");
                }
                args.insert(name.into(), array);
                i += 2;
            }
            "--estimand" if i + 1 < rest.len() => {
                args.insert("estimand".into(), JsonValue::string(rest[i + 1]));
                i += 2;
            }
            "--filing-facts" if verb == "forecast.register" && i + 1 < rest.len() => {
                if args.contains_key("filing_facts") {
                    return Err("filing facts must be supplied once");
                }
                let ids = json::parse(rest[i + 1].as_bytes()).map_err(|_| "invalid --filing-facts")?;
                if !matches!(&ids, JsonValue::Array(values) if !values.is_empty()
                    && values.len() <= 128 && values.iter().all(|v| v.as_str().is_some_and(|s| !s.trim().is_empty())))
                {
                    return Err("--filing-facts requires an array of 1 to 128 filing fact IDs");
                }
                args.insert("filing_facts".into(), ids);
                i += 2;
            }
            "--resolution-policy" if verb == "forecast.register" && i + 1 < rest.len() => {
                if args.contains_key("resolution_policy") || args.contains_key("disclosure_search_rule") {
                    return Err("supply one resolution policy or disclosure search rule");
                }
                let policy = json::parse(rest[i + 1].as_bytes())
                    .map_err(|_| "invalid JSON for --resolution-policy")?;
                if !matches!(&policy, JsonValue::Object(_)) {
                    return Err("--resolution-policy requires a JSON object");
                }
                args.insert("resolution_policy".into(), policy);
                i += 2;
            }
            "--disclosure-rule" | "--disclosure-search-rule" if i + 1 < rest.len() => {
                if args.contains_key("resolution_policy") {
                    return Err("supply one resolution policy or disclosure search rule");
                }
                args.insert("disclosure_search_rule".into(), JsonValue::string(rest[i + 1]));
                i += 2;
            }
            "--quantity" if i + 1 < rest.len() => {
                args.insert("quantity".into(), JsonValue::string(rest[i + 1]));
                i += 2;
            }
            "--unit" if i + 1 < rest.len() => {
                args.insert("unit".into(), JsonValue::string(rest[i + 1]));
                i += 2;
            }
            "--mean" if i + 1 < rest.len() => {
                args.insert("mean".into(), JsonValue::string(rest[i + 1]));
                i += 2;
            }
            "--std-dev" if i + 1 < rest.len() => {
                args.insert("std_dev".into(), JsonValue::string(rest[i + 1]));
                i += 2;
            }
            "--lower" if i + 1 < rest.len() => {
                args.insert("lower".into(), JsonValue::string(rest[i + 1]));
                i += 2;
            }
            "--upper" if i + 1 < rest.len() => {
                args.insert("upper".into(), JsonValue::string(rest[i + 1]));
                i += 2;
            }
            "--alpha" if i + 1 < rest.len() => {
                args.insert("alpha".into(), JsonValue::string(rest[i + 1]));
                i += 2;
            }
            "--event" if i + 1 < rest.len() => {
                args.insert("event".into(), JsonValue::string(rest[i + 1]));
                i += 2;
            }
            "--probability" if i + 1 < rest.len() => {
                args.insert("probability".into(), JsonValue::string(rest[i + 1]));
                i += 2;
            }
            option if verb == "forecast.register" && (option == "--nowcast" || option.starts_with("--nowcast=")) => {
                let value = match option.split_once('=').map(|(_, value)| value) {
                    None | Some("true") => true,
                    Some("false") => false,
                    _ => return Err("nowcast must be true or false"),
                };
                if args.insert("nowcast".into(), JsonValue::Bool(value)).is_some() {
                    return Err("nowcast must be supplied once");
                }
                i += 1;
            }
            "--receipt-unix-secs" if i + 1 < rest.len() => {
                let ts: u64 = rest[i + 1].parse().map_err(|_| "invalid --receipt-unix-secs")?;
                args.insert("receipt_unix_secs".into(), JsonValue::unsigned(ts));
                i += 2;
            }
            "--disclosure-unix-secs" if i + 1 < rest.len() => {
                let ts: u64 = rest[i + 1].parse().map_err(|_| "invalid --disclosure-unix-secs")?;
                args.insert("disclosure_unix_secs".into(), JsonValue::unsigned(ts));
                i += 2;
            }
            "--receipt-kind" if i + 1 < rest.len() => {
                args.insert("receipt_kind".into(), JsonValue::string(rest[i + 1]));
                i += 2;
            }
            "--tsa-authority" if i + 1 < rest.len() => {
                args.insert("tsa_authority".into(), JsonValue::string(rest[i + 1]));
                i += 2;
            }
            "--log-id" if i + 1 < rest.len() => {
                args.insert("log_id".into(), JsonValue::string(rest[i + 1]));
                i += 2;
            }
            "--checkpoint-index" if i + 1 < rest.len() => {
                let idx: u64 = rest[i + 1].parse().map_err(|_| "invalid --checkpoint-index")?;
                args.insert("checkpoint_index".into(), JsonValue::unsigned(idx));
                i += 2;
            }
            "--receipt-token-digest" if i + 1 < rest.len() => {
                args.insert("receipt_token_digest".into(), JsonValue::string(rest[i + 1]));
                i += 2;
            }
            "--disclosure-locator" if i + 1 < rest.len() => {
                args.insert("disclosure_locator".into(), JsonValue::string(rest[i + 1]));
                i += 2;
            }
            "--observation-source-digest" if i + 1 < rest.len() => {
                args.insert("observation_source_digest".into(), JsonValue::string(rest[i + 1]));
                i += 2;
            }
            "--outcome-value" if i + 1 < rest.len() => {
                args.insert("outcome_value".into(), JsonValue::string(rest[i + 1]));
                i += 2;
            }
            "--outcome-occurred" if i + 1 < rest.len() => {
                let b = match rest[i + 1] {
                    "true" => true,
                    "false" => false,
                    _ => return Err("invalid --outcome-occurred (expected true|false)"),
                };
                args.insert("outcome_occurred".into(), JsonValue::Bool(b));
                i += 2;
            }
            "--void-reason" if i + 1 < rest.len() => {
                args.insert("void_reason".into(), JsonValue::string(rest[i + 1]));
                i += 2;
            }
            "--name" if i + 1 < rest.len() => {
                args.insert("name".into(), JsonValue::string(rest[i + 1]));
                i += 2;
            }
            "--scheme" if i + 1 < rest.len() => {
                args.insert("scheme".into(), JsonValue::string(rest[i + 1]));
                i += 2;
            }
            "--identifier" if i + 1 < rest.len() => {
                args.insert("identifier".into(), JsonValue::string(rest[i + 1]));
                i += 2;
            }
            "--owner" => {
                args.insert("owner".into(), JsonValue::Bool(true));
                i += 1;
            }
            "--blocking" if i + 1 < rest.len() => {
                args.insert("blocking".into(), JsonValue::string(rest[i + 1]));
                i += 2;
            }
            "--status" if i + 1 < rest.len() => {
                args.insert("status".into(), JsonValue::string(rest[i + 1]));
                i += 2;
            }
            "--decision" if i + 1 < rest.len() => {
                args.insert("decision".into(), JsonValue::string(rest[i + 1]));
                i += 2;
            }
            "--evidence" if i + 1 < rest.len() => {
                args.insert("evidence".into(), JsonValue::string(rest[i + 1]));
                i += 2;
            }
            "--gates-rerun" if i + 1 < rest.len() => {
                args.insert("gates_rerun".into(), JsonValue::string(rest[i + 1]));
                i += 2;
            }
            "--affected-sections" if i + 1 < rest.len() => {
                args.insert("affected_sections".into(), JsonValue::string(rest[i + 1]));
                i += 2;
            }
            "--decided-at" if i + 1 < rest.len() => {
                args.insert("decided_at".into(), JsonValue::string(rest[i + 1]));
                i += 2;
            }
            "--supersedes" if i + 1 < rest.len() => {
                args.insert("supersedes".into(), JsonValue::string(rest[i + 1]));
                i += 2;
            }
            "--adr" if i + 1 < rest.len() => {
                args.insert("adr".into(), JsonValue::string(rest[i + 1]));
                i += 2;
            }
            "--scope" if i + 1 < rest.len() => {
                args.insert("scope".into(), JsonValue::string(rest[i + 1]));
                i += 2;
            }
            "--expires-at" if i + 1 < rest.len() => {
                args.insert("expires_at".into(), JsonValue::string(rest[i + 1]));
                i += 2;
            }
            "--as-of" if i + 1 < rest.len() => {
                args.insert("as_of".into(), JsonValue::string(rest[i + 1]));
                i += 2;
            }
            "--expect-anchor" if i + 1 < rest.len() => {
                args.insert("expect_anchor".into(), JsonValue::string(rest[i + 1]));
                i += 2;
            }
            option if option == "--rank" || option.starts_with("--rank=") => {
                args.insert("rank".into(), JsonValue::Bool(screen_boolean(option)?));
                i += 1;
            }
            "--comparison-median" if i + 1 < rest.len() => {
                args.insert("comparison_median".into(), JsonValue::string(rest[i + 1]));
                i += 2;
            }
            "--as-of-date" if i + 1 < rest.len() => {
                args.insert("as_of_date".into(), JsonValue::string(rest[i + 1]));
                i += 2;
            }
            "--vintage" if i + 1 < rest.len() => {
                let vintage = rest[i + 1];
                let value = if vintage == "latest-at-cut" {
                    JsonValue::string(vintage)
                } else {
                    JsonValue::unsigned(vintage.parse().map_err(|_| "invalid --vintage")?)
                };
                args.insert("vintage".into(), value);
                i += 2;
            }
            "--rules" if i + 1 < rest.len() => {
                args.insert("rules".into(), JsonValue::string(rest[i + 1]));
                i += 2;
            }
            "--oracle" if i + 1 < rest.len() => {
                args.insert("oracle".into(), JsonValue::string(rest[i + 1]));
                i += 2;
            }
            "--index-year" if i + 1 < rest.len() => {
                let y: u64 = rest[i + 1].parse().map_err(|_| "invalid --index-year")?;
                args.insert("index_year".into(), JsonValue::unsigned(y));
                i += 2;
            }
            "--record-screen" => {
                args.insert("record_screen".into(), JsonValue::Bool(true));
                i += 1;
            }
            "--metric" if i + 1 < rest.len() => {
                args.insert("metric".into(), JsonValue::string(rest[i + 1]));
                i += 2;
            }
            "--source-sha256" if i + 1 < rest.len() => {
                args.insert("source_sha256".into(), JsonValue::string(rest[i + 1]));
                i += 2;
            }
            "--receipt-digest" if i + 1 < rest.len() => {
                args.insert("receipt_digest".into(), JsonValue::string(rest[i + 1]));
                i += 2;
            }
            "--snapshot-sha256" if i + 1 < rest.len() => {
                args.insert("snapshot_sha256".into(), JsonValue::string(rest[i + 1]));
                i += 2;
            }
            "--linkbase-sha256" if i + 1 < rest.len() => {
                args.insert("linkbase_sha256".into(), JsonValue::string(rest[i + 1]));
                i += 2;
            }
            "--tolerance-sha256" if i + 1 < rest.len() => {
                args.insert("tolerance_sha256".into(), JsonValue::string(rest[i + 1]));
                i += 2;
            }
            "--revenue-cents" if i + 1 < rest.len() => {
                args.insert("revenue_cents".into(), JsonValue::string(rest[i + 1]));
                i += 2;
            }
            "--filed-cos-cents" if i + 1 < rest.len() => {
                args.insert("filed_cos_cents".into(), JsonValue::string(rest[i + 1]));
                i += 2;
            }
            "--operating-income-cents" if i + 1 < rest.len() => {
                args.insert("operating_income_cents".into(), JsonValue::string(rest[i + 1]));
                i += 2;
            }
            "--net-utility-plant-cents" if i + 1 < rest.len() => {
                args.insert("net_utility_plant_cents".into(), JsonValue::string(rest[i + 1]));
                i += 2;
            }
            "--adit-cents" if i + 1 < rest.len() => {
                args.insert("adit_cents".into(), JsonValue::string(rest[i + 1]));
                i += 2;
            }
            "--recipe" if i + 1 < rest.len() => {
                args.insert("recipe".into(), JsonValue::string(rest[i + 1]));
                i += 2;
            }
            "--purpose" if matches!(verb, "ratebase.screen" | "ratebase.screen.register") && i + 1 < rest.len() => {
                if args.contains_key("purpose") { return Err("duplicate --purpose"); }
                args.insert("purpose".into(), JsonValue::string(rest[i + 1]));
                i += 2;
            }
            option if option == "--require-complete" || option.starts_with("--require-complete=") => {
                args.insert("require_complete".into(), JsonValue::Bool(screen_boolean(option)?));
                i += 1;
            }
            option if option == "--require-rules" || option.starts_with("--require-rules=") => {
                args.insert("require_rules".into(), JsonValue::Bool(screen_boolean(option)?));
                i += 1;
            }
            "--title" if i + 1 < rest.len() => {
                args.insert("title".into(), JsonValue::string(rest[i + 1]));
                i += 2;
            }
            "--screen-ref" | "--screen" if i + 1 < rest.len() => {
                args.insert("screen_ref".into(), JsonValue::string(rest[i + 1]));
                i += 2;
            }
            "--year" if i + 1 < rest.len() => {
                let y: u64 = rest[i + 1].parse().map_err(|_| "invalid --year")?;
                args.insert("year".into(), JsonValue::unsigned(y));
                i += 2;
            }
            "--company" if i + 1 < rest.len() => {
                args.insert("company".into(), JsonValue::string(rest[i + 1]));
                i += 2;
            }
            "--filed-barrels" if i + 1 < rest.len() => {
                args.insert("filed_barrels".into(), JsonValue::string(rest[i + 1]));
                i += 2;
            }
            "--expected-adder-pp" if i + 1 < rest.len() => {
                args.insert("expected_adder_pp".into(), JsonValue::string(rest[i + 1]));
                i += 2;
            }
            "--tolerance-pp" if i + 1 < rest.len() => {
                args.insert("tolerance_pp".into(), JsonValue::string(rest[i + 1]));
                i += 2;
            }
            "--cer-flows-file" if i + 1 < rest.len() => {
                let bytes = read_bounded_regular_file(Path::new(rest[i + 1]), json::MAX_BYTES)
                    .map_err(|_| "cannot safely read regular bounded --cer-flows-file")?;
                let parsed = json::parse(&bytes).map_err(|_| "invalid JSON in --cer-flows-file")?;
                if !matches!(parsed, JsonValue::Array(_)) {
                    return Err("--cer-flows-file must contain a JSON array");
                }
                args.insert("cer_flows".into(), parsed);
                i += 2;
            }
            "--filings-file" if i + 1 < rest.len() => {
                let bytes = read_bounded_regular_file(Path::new(rest[i + 1]), json::MAX_BYTES)
                    .map_err(|_| "cannot safely read regular bounded --filings-file")?;
                let parsed = json::parse(&bytes).map_err(|_| "invalid JSON in --filings-file")?;
                if !matches!(parsed, JsonValue::Array(_)) {
                    return Err("--filings-file must contain a JSON array");
                }
                args.insert("filings".into(), parsed);
                i += 2;
            }
            tok if verb == "explain.id" && !tok.starts_with('-') && !args.contains_key("id") => {
                args.insert("id".into(), JsonValue::string(tok));
                i += 1;
            }
            tok if matches!(verb, "open.show" | "open.resolve")
                && !tok.starts_with('-')
                && !args.contains_key("open_id") =>
            {
                args.insert("open_id".into(), JsonValue::string(tok));
                i += 1;
            }
            tok if verb == "filing.get" && !tok.starts_with('-') && !args.contains_key("fact_id") => {
                args.insert("fact_id".into(), JsonValue::string(tok));
                i += 1;
            }
            tok if matches!(verb, "forecast.resolve" | "forecast.receipt.record")
                && !tok.starts_with('-')
                && !args.contains_key("registration_id") =>
            {
                args.insert("registration_id".into(), JsonValue::string(tok));
                i += 1;
            }
            _ => return Err("unknown or incomplete daemon option"),
        }
    }

    if let Some(ref cred_path) = credential_file {
        let bytes = read_bounded_regular_file(Path::new(cred_path), 64 * 1024)
            .map_err(|_| "cannot safely read regular bounded --credential-file")?;
        let val = json::parse(&bytes).map_err(|_| "invalid JSON in --credential-file")?;
        if credential_id.is_empty()
            && let Some(cid) = val.get("credential_id").and_then(JsonValue::as_str)
        {
            credential_id = cid.to_owned();
        }
        if token.is_empty()
            && let Some(tok) = val.get("token").and_then(JsonValue::as_str)
        {
            token = tok.to_owned();
        }
        if !peer_uid_explicit
            && let Some(JsonValue::Number(u)) = val.get("peer_uid")
            && let Ok(parsed) = u.parse::<u32>()
        {
            peer_uid = parsed;
        }
        if socket_path.is_none()
            && let Some(s) = val.get("socket").and_then(JsonValue::as_str)
        {
            socket_path = Some(s.to_owned());
        }
    }

    if verb == "replay.verify" && (args.len() != 1 || !args.contains_key("anchor") || idempotency_key.is_some()) {
        return Err("replay verify requires exactly --anchor and takes no idempotency key");
    }
    let verb = if verb == "ratebase.screen" && args.remove("record_screen").is_some() {
        "ratebase.screen.register"
    } else {
        verb
    };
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

/// Preserve existing screen options while accepting the catalog's lossless
/// equals form. A spaced option's value is copied untouched, even when it looks
/// like another option. Explicit false booleans stay distinct from absence.
fn normalize_domain_options(verb: &str, words: &[&str]) -> Result<Vec<String>, &'static str> {
    let mut output = Vec::new();
    let mut words = words.iter().copied().peekable();
    while let Some(word) = words.next() {
        if verb == "forecast.resolve" && word == "--outcome-occurred" {
            output.push(word.to_owned());
            let value = words.next_if(|value| matches!(*value, "true" | "false")).unwrap_or("true");
            output.push(value.to_owned());
            continue;
        }
        if word == "--" && matches!(verb, "forecast.resolve" | "forecast.receipt.record") {
            let id = words.next().ok_or("missing forecast ID after --")?;
            if words.next().is_some() { return Err("forecast resolve accepts one ID after --"); }
            output.extend(["--registration-id".to_owned(), id.to_owned()]);
            break;
        }
        if let Some((name, value)) = word.split_once('=')
            && name.starts_with("--")
        {
            if matches!(name, "--allow-older-cut" | "--rank" | "--require-complete" | "--require-rules" | "--nowcast") {
                output.push(word.to_owned());
            } else {
                output.push(name.to_owned()); output.push(value.to_owned());
            }
        } else {
            output.push(word.to_owned());
            if word.starts_with("--") && !matches!(word, "--quarantine-torn-tail" | "--aggregate"
                | "--allow-older-cut" | "--nowcast" | "--owner" | "--rank" | "--record-screen"
                | "--require-complete" | "--require-rules")
                && let Some(value) = words.next()
            { output.push(value.to_owned()); }
        }
    }
    Ok(output)
}

fn screen_boolean(option: &str) -> Result<bool, &'static str> {
    match option.split_once('=').map(|(_, value)| value) {
        None | Some("true") => Ok(true), Some("false") => Ok(false),
        _ => Err("screen boolean must be true or false"),
    }
}

/// Parse domain selectors with the installed catalog, which owns their names,
/// types, duplicates and the reversible `--name=value` wire spelling. Only
/// local transport options continue through the shared daemon client parser.
fn catalog_read_arguments(
    verb: &str, words: &[&str], catalog: &fpline_verbs::SurfaceCatalog<crate::catalog::Handler>,
) -> Result<(BTreeMap<String, JsonValue>, Vec<String>), &'static str> {
    let route: &[&str] = match verb {
        "filing.query" => &["fpline", "filing", "query"],
        "ratebase.known_answer" => &["fpline", "ratebase", "known-answer", "run"],
        "forecast.show" => &["fpline", "forecast", "show"],
        "tariff.ceiling" => &["fpline", "tariff", "ceiling", "run"],
        _ => return Err("unsupported catalog read"),
    };
    let mut domain = route.iter().map(|word| (*word).to_owned()).collect::<Vec<_>>();
    let mut positions = Vec::new();
    let mut transport = Vec::new();
    let mut seen = std::collections::BTreeSet::new();
    let mut tokens = words.iter().copied();
    while let Some(word) = tokens.next() {
        if word == "--" {
            positions.extend(tokens);
            break;
        }
        if !word.starts_with("--") {
            positions.push(word);
            continue;
        }
        let (name, inline) = word.split_once('=').map_or((word, None), |(key, value)| (key, Some(value)));
        let name = match name { "--cid" => "--company-id", "--key" => "--idempotency-key", name => name };
        if matches!(name, "--aggregate" | "--allow-older-cut" | "--verify" | "--verify-receipt" | "--require-rules") && inline.is_none() {
            domain.push(name.into());
            continue;
        }
        let value = inline.or_else(|| tokens.next().filter(|next| !next.starts_with("--")))
            .ok_or("missing read option value")?;
        if (verb == "ratebase.known_answer" && matches!(name, "--id" | "--ka-id"))
            || (verb == "forecast.show" && name == "--registration-id")
        {
            positions.push(value);
        } else if matches!(name, "--socket" | "--credential-file" | "--credential-id" | "--token"
            | "--peer-uid" | "--public-snapshot" | "--idempotency-key") {
            if value.is_empty() || !seen.insert(name) { return Err("empty or duplicate transport option"); }
            transport.push(name.to_owned()); transport.push(value.to_owned());
        } else {
            domain.push(format!("{name}={value}"));
        }
    }
    if !positions.is_empty() {
        domain.push("--".into());
        domain.extend(positions.into_iter().map(str::to_owned));
    }
    let args = catalog.parse_cli(&domain).map_err(|_| "invalid catalog read arguments")?.into_arguments();
    for (name, value) in &args {
        match value {
            JsonValue::Number(token) if name == "decided_at_unix_secs" => {
                if token.parse::<i64>().ok().is_none_or(|at| at.to_string() != *token) {
                    return Err("decision cutoff must be a canonical signed Unix timestamp");
                }
            }
            JsonValue::Number(token) if token.parse::<u64>().is_err() => {
                return Err("numeric read option must be a nonnegative integer");
            }
            JsonValue::String(text) if text.is_empty() => return Err("empty read selector"),
            _ => {}
        }
    }
    Ok((args, transport))
}

/// Accept the catalog's named options and positional delimiter as well as the
/// older named-ID spelling used by previously issued refusal actions.
fn normalize_explain_options(mut words: &[&str]) -> Result<Vec<String>, &'static str> {
    if let ["id", "--id", ..] = words {
        words = &words[1..];
    }
    let mut out = Vec::new();
    let mut seen = std::collections::BTreeSet::new();
    while let Some((&word, rest)) = words.split_first() {
        let (name, value, remaining) = if word == "--" {
            let [id] = rest else { return Err("explain requires exactly one ID after --"); };
            ("--id", *id, &rest[1..])
        } else if !word.starts_with('-') {
            ("--id", word, rest)
        } else if let Some((name, value)) = word.split_once('=') {
            (name, value, rest)
        } else {
            let Some((&value, tail)) = rest.split_first() else { return Err("missing explain option value"); };
            if value.starts_with("--") { return Err("missing explain option value"); }
            (word, value, tail)
        };
        if !matches!(name, "--id" | "--as-of" | "--as-of-date" | "--socket" | "--credential-file"
            | "--credential-id" | "--token" | "--peer-uid" | "--public-snapshot")
            || !seen.insert(name) || value.is_empty() || value.chars().any(char::is_control)
        {
            return Err("invalid or duplicate explain argument");
        }
        out.push(name.to_owned());
        out.push(value.to_owned());
        words = remaining;
    }
    if !seen.contains("--id") { return Err("explain requires a record ID"); }
    Ok(out)
}

/// A diff is a bounded read. Reject ambiguous or unrelated arguments before
/// opening a credential file or attempting socket I/O.
fn normalize_anchor_diff_options(words: &[&str]) -> Result<Vec<String>, &'static str> {
    let mut normalized = Vec::new();
    let mut seen = std::collections::BTreeSet::new();
    let mut index = 0;
    while index < words.len() {
        let (option, value, consumed) = if let Some((option, value)) = words[index].split_once('=') {
            (option, value, 1)
        } else {
            let value = words.get(index + 1).ok_or("missing anchor diff option value")?;
            if value.starts_with("--") {
                return Err("missing anchor diff option value");
            }
            (words[index], *value, 2)
        };
        if !matches!(option,
            "--from" | "--to" | "--subject" | "--kind" | "--limit" | "--cursor" |
            "--socket" | "--credential-file" | "--credential-id" | "--token" |
            "--peer-uid" | "--public-snapshot") {
            return Err("unknown anchor diff option; this read accepts no idempotency key");
        }
        if !seen.insert(option.to_owned()) {
            return Err("duplicate anchor diff option");
        }
        if value.is_empty() || value.chars().any(char::is_control) {
            return Err("anchor diff options require nonempty values without control characters");
        }
        match option {
            "--from" if !canonical_anchor_id(value) => return Err("--from requires a canonical anchor ID"),
            "--to" if value != "latest" && !canonical_anchor_id(value) => return Err("--to requires a canonical anchor ID or latest"),
            "--limit" if !value.bytes().all(|byte| byte.is_ascii_digit()) || !matches!(value.parse::<u64>(), Ok(1..=100)) => {
                return Err("anchor diff --limit must be an integer between 1 and 100");
            }
            "--cursor" if value.len() > 16 * 1024 => return Err("anchor diff cursor exceeds its size limit"),
            "--subject" | "--kind" if value.len() > 4096 => return Err("anchor diff filter exceeds its size limit"),
            _ => {}
        }
        normalized.push(option.to_owned());
        normalized.push(value.to_owned());
        index += consumed;
    }
    if !seen.contains("--from") {
        return Err("anchor diff requires --from <anc_...>");
    }
    Ok(normalized)
}

fn canonical_anchor_id(value: &str) -> bool {
    value.strip_prefix("anc_").and_then(|counter| counter.parse::<u64>().ok())
        .is_some_and(|counter| value == format!("anc_{counter:016}"))
}


/// Dispatch `inv` to `fplined` over Unix socket, or enforce §39.11 F1 stopped-daemon rules.
pub fn execute_daemon_invocation(inv: &DaemonInvocation) -> DaemonOutcome {
    if let Some(ref sock) = inv.socket_path
        && let Ok(mut stream) = UnixStream::connect(Path::new(sock))
    {
        let _ = stream.set_write_timeout(Some(CLIENT_WRITE_TIMEOUT));
        let _ = stream.set_read_timeout(Some(CLIENT_READ_TIMEOUT));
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
                    && line.ends_with('\n')
                    && line.len() <= json::MAX_BYTES
                    && let Ok(val) = json::parse(line.as_bytes())
                {
                    let exit_opt = match val.get("exit") {
                        Some(JsonValue::Number(s)) => {
                            s.parse::<u8>().ok().and_then(|u| ExitCode::try_from(u).ok())
                        }
                        _ => None,
                    };
                    let human = val
                        .get("human")
                        .and_then(JsonValue::as_str)
                        .unwrap_or("")
                        .to_owned();
                    if let (Some(exit), Some(env_val)) = (exit_opt, val.get("envelope"))
                        && let Ok(mut env_bytes) = json::encode(env_val)
                    {
                        env_bytes.push(b'\n');
                        if validate_ndjson(&env_bytes).is_ok() {
                            return DaemonOutcome {
                                envelope_line: env_bytes,
                                exit,
                                human,
                            };
                        }
                    }
                }
            }
        }
        return daemon_io_refusal(
            inv.verb,
            "fplined connection timed out, closed without trailing newline, or returned an invalid FMT-ENV-1 envelope (status indeterminate; query status before retrying).",
            ExitCode::Indeterminate,
            505,
            "Indeterminate",
        );
    }

    // §39.11 F1: When fplined is down, ONLY a pre-exported stale Public-lane regular-file snapshot
    // may be served for public read-only metadata (`anchor.show`); every other read and every write MUST exit 4!
    if inv.verb == "anchor.show"
        && let Some(ref snap_path) = inv.public_snapshot_path
        && let Ok(bytes) = read_bounded_regular_file(Path::new(snap_path), json::MAX_BYTES)
        && let Ok(JsonValue::Object(mut snap_map)) = json::parse(&bytes)
        && snap_map.get("lane").and_then(JsonValue::as_str) == Some("public")
        && snap_map
            .get("anchor")
            .and_then(JsonValue::as_str)
            .is_some_and(|a| a.starts_with("anc_"))
        && snap_map
            .get("projection_backend")
            .and_then(JsonValue::as_str)
            .is_some_and(|b| !b.is_empty())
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

fn read_bounded_regular_file(path: &Path, max_bytes: usize) -> Result<Vec<u8>, ()> {
    let meta = fs::symlink_metadata(path).map_err(|_| ())?;
    if !meta.file_type().is_file() {
        return Err(());
    }
    let file = File::open(path).map_err(|_| ())?;
    let mut buf = Vec::new();
    file.take((max_bytes as u64) + 1)
        .read_to_end(&mut buf)
        .map_err(|_| ())?;
    if buf.len() > max_bytes {
        return Err(());
    }
    Ok(buf)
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

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn parse_daemon_command(words: &[&str]) -> Result<Option<DaemonInvocation>, &'static str> {
        let catalog = crate::catalog::build(&fpline_verbs::StackSnapshot::embedded().unwrap()).unwrap();
        super::parse_daemon_command(words, &catalog)
    }

    #[test]
    fn census_page_selectors_round_trip_for_screen_and_known_answer() {
        let catalog = crate::catalog::build(&fpline_verbs::StackSnapshot::embedded().unwrap()).unwrap();
        let oracle = "ab".repeat(32);
        for mut words in [
            vec!["fpline","ratebase","screen","run","--recipe","census"],
            vec!["fpline","ratebase","known-answer","run","KA-RB-04"],
        ] {
            words.extend(["--row-offset","128","--limit","64","--as-of","anc_0000000000000042",
                "--oracle",oracle.as_str(),"--allow-older-cut"]);
            let argv = words.into_iter().map(str::to_owned).collect::<Vec<_>>();
            let parsed = catalog.parse_cli(&argv).unwrap();
            let rendered = catalog.render_argv(&parsed).unwrap();
            let native = super::parse_daemon_command(&rendered.iter().skip(1).map(String::as_str)
                .collect::<Vec<_>>(), &catalog).unwrap().unwrap();
            assert_eq!(native.args, parsed.into_arguments());
            assert_eq!(native.args["row_offset"], JsonValue::unsigned(128));
            assert_eq!(native.args["limit"], JsonValue::unsigned(64));
        }
    }

    #[test]
    fn rm26_review_and_cut_selectors_round_trip_to_the_daemon() {
        let catalog = crate::catalog::build(&fpline_verbs::StackSnapshot::embedded().unwrap()).unwrap();
        for review in ["nopr", "final"] {
            let argv = ["fpline", "ratebase", "known-answer", "run", "KA-RB-01",
                "--oracle", review, "--as-of", "anc_0000000000000042", "--allow-older-cut"]
                .map(str::to_owned);
            let parsed = catalog.parse_cli(&argv).unwrap();
            let rendered = catalog.render_argv(&parsed).unwrap();
            let call = super::parse_daemon_command(
                &rendered.iter().skip(1).map(String::as_str).collect::<Vec<_>>(), &catalog,
            ).unwrap().unwrap();
            assert_eq!(call.verb, "ratebase.known_answer");
            assert_eq!(call.args, parsed.into_arguments());
            assert_eq!(call.args["oracle"].as_str(), Some(review));
            assert_eq!(call.args["as_of"].as_str(), Some("anc_0000000000000042"));
            assert_eq!(call.args["allow_older_cut"], JsonValue::Bool(true));
            assert!(!call.args.contains_key("index_year"));
            assert!(!call.args.contains_key("limit"));
        }
    }

    #[test]
    fn rm26_aliases_preserve_source_selectors_and_reject_caller_operands() {
        for selector in ["nopr", "final"] {
            let canonical = parse_daemon_command(&["ratebase", "known-answer", "run", "KA-RB-01",
                "--oracle", selector, "--as-of", "anc_0000000000000042", "--allow-older-cut"])
                .unwrap().unwrap();
            let inline_oracle = format!("--oracle={selector}");
            for id in ["--id=KA-RB-01", "--ka-id=KA-RB-01"] {
                let alias = parse_daemon_command(&["ratebase", "known-answer", id,
                    &inline_oracle, "--as-of=anc_0000000000000042", "--allow-older-cut=true"])
                    .unwrap().unwrap();
                assert_eq!(alias.verb, canonical.verb);
                assert_eq!(alias.args, canonical.args);
            }
        }
        for invalid in [
            vec!["--oracle=nopr", "--oracle=final"],
            vec!["--oracle=nopr", "--rows=[]"],
            vec!["--oracle=final", "--ppi-base=100"],
            vec!["--oracle=final", "--workbook=caller.xlsx"],
        ] {
            let mut words = vec!["ratebase", "known-answer", "run", "KA-RB-01"];
            words.extend(invalid);
            assert!(parse_daemon_command(&words).is_err());
        }
    }

    #[test]
    fn annual_notice_known_answer_selectors_round_trip_to_the_daemon() {
        let catalog = crate::catalog::build(&fpline_verbs::StackSnapshot::embedded().unwrap()).unwrap();
        for selector in [None, Some("july-2026-reviewed-notice")] {
            let mut argv = vec!["fpline", "ratebase", "known-answer", "run", "KA-RB-02",
                "--index-year", "2026", "--as-of", "anc_0000000000000042", "--allow-older-cut"];
            if let Some(id) = selector { argv.extend(["--oracle", id]); }
            let parsed = catalog.parse_cli(&argv.into_iter().map(str::to_owned).collect::<Vec<_>>()).unwrap();
            let rendered = catalog.render_argv(&parsed).unwrap();
            let call = super::parse_daemon_command(
                &rendered.iter().skip(1).map(String::as_str).collect::<Vec<_>>(), &catalog,
            ).unwrap().unwrap();
            assert_eq!(call.verb, "ratebase.known_answer");
            assert_eq!(call.args, parsed.into_arguments());
            assert_eq!(call.args["index_year"], JsonValue::unsigned(2026));
            assert_eq!(call.args.get("oracle").and_then(JsonValue::as_str), selector);
            assert_eq!(call.args["allow_older_cut"], JsonValue::Bool(true));
            assert!(!call.args.contains_key("limit"));
            assert!(!call.args.contains_key("row_offset"));
        }
    }

    #[test]
    fn annual_index_cohort_selectors_round_trip_with_an_independent_oracle_pin() {
        let catalog = crate::catalog::build(&fpline_verbs::StackSnapshot::embedded().unwrap()).unwrap();
        let oracle = "bc".repeat(32);
        for year in [2025, 2026] {
            let argv = ["fpline", "ratebase", "known-answer", "run", "KA-RB-02"]
                .map(str::to_owned).into_iter().chain([
                    "--stage=movements".into(), format!("--index-year={year}"), format!("--oracle={oracle}"),
                    "--as-of=anc_0000000000000042".into(), "--allow-older-cut=true".into(),
                ]).collect::<Vec<_>>();
            let parsed = catalog.parse_cli(&argv).unwrap();
            let rendered = catalog.render_argv(&parsed).unwrap();
            let call = super::parse_daemon_command(
                &rendered.iter().skip(1).map(String::as_str).collect::<Vec<_>>(), &catalog,
            ).unwrap().unwrap();
            assert_eq!(call.verb, "ratebase.known_answer");
            assert_eq!(call.args, parsed.into_arguments());
            assert_eq!(call.args["ka_id"].as_str(), Some("KA-RB-02"));
            assert_eq!(call.args["stage"].as_str(), Some("movements"));
            assert_eq!(call.args["index_year"], JsonValue::unsigned(year));
            assert_eq!(call.args["oracle"].as_str(), Some(oracle.as_str()));
            assert_eq!(call.args["as_of"].as_str(), Some("anc_0000000000000042"));
            assert_eq!(call.args["allow_older_cut"], JsonValue::Bool(true));
        }
        for operand in ["--ceilings=[]", "--pcts=[]", "--expected-multiplier=1.014290", "--stage=ceilings"] {
            assert!(super::parse_daemon_command(&["ratebase", "known-answer", "run", "KA-RB-02",
                "--index-year=2026", operand], &catalog).is_err());
        }
    }

    #[test]
    fn known_answer_run_uses_the_catalog_on_the_way_to_the_daemon() {
        let catalog = crate::catalog::build(&fpline_verbs::StackSnapshot::embedded().unwrap()).unwrap();
        let oracle = "ee".repeat(32);
        let argv = ["fpline", "ratebase", "known-answer", "run", "KA-RB-04", "--oracle", &oracle,
            "--as-of", "anc_0000000000000001", "--allow-older-cut"].map(str::to_owned);
        let command = catalog.parse_cli(&argv).unwrap();
        let rendered = catalog.render_argv(&command).unwrap();
        let call = super::parse_daemon_command(
            &rendered.iter().skip(1).map(String::as_str).collect::<Vec<_>>(), &catalog,
        ).unwrap().unwrap();
        assert_eq!(call.verb, "ratebase.known_answer");
        assert_eq!(call.args, command.into_arguments());
        assert_eq!(call.args["ka_id"].as_str(), Some("KA-RB-04"));
        assert_eq!(call.args["oracle"].as_str(), Some(oracle.as_str()));
        assert_eq!(call.args["allow_older_cut"], JsonValue::Bool(true));

        for alias in ["--id", "--ka-id"] {
            let via_alias = parse_daemon_command(&["ratebase", "known-answer", alias, "KA-RB-02",
                "--index-year=2026"]).unwrap().unwrap();
            assert_eq!(via_alias.args["ka_id"].as_str(), Some("KA-RB-02"));
            assert_eq!(via_alias.args["index_year"], JsonValue::unsigned(2026));
        }
        for invalid in [
            vec!["KA-RB-04", "--id", "KA-RB-01"],
            vec!["KA-RB-04", "--filings", "[]"],
            vec!["KA-RB-04", "--as-of=a", "--as-of=b"],
            vec!["KA-RB-02", "--index-year=2026.5"],
        ] {
            let mut words = vec!["ratebase", "known-answer", "run"];
            words.extend(invalid);
            assert!(super::parse_daemon_command(&words, &catalog).is_err());
        }
    }

    #[test]
    fn catalog_rendered_filing_queries_round_trip_through_the_daemon_cli() {
        let catalog = crate::catalog::build(&fpline_verbs::StackSnapshot::embedded().unwrap()).unwrap();
        for options in [
            vec!["--source=extracted", "--read-mode=historical-public", "--decided-at-unix-secs=-5",
                "--parser=--looks-like-a-flag", "--parser-version=v1", "--vintage-policy=latest-as-known-at",
                "--cursor=signed=continuation", "--allow-older-cut=false"],
            vec!["--company-id=C000118", "--report-year-min=2025", "--aggregate=false",
                "--min-amount-mantissa=-10", "--limit=4"],
        ] {
            let argv = ["fpline", "filing", "query"].into_iter().chain(options).map(str::to_owned).collect::<Vec<_>>();
            let parsed = catalog.parse_cli(&argv).unwrap();
            let rendered = catalog.render_argv(&parsed).unwrap();
            let mut words = rendered.iter().skip(1).map(String::as_str).collect::<Vec<_>>();
            words.extend(["--socket=/tmp/example", "--peer-uid", "501", "--"]);
            let call = super::parse_daemon_command(&words, &catalog).unwrap().unwrap();
            assert_eq!(call.args, parsed.into_arguments());
            assert_eq!(call.socket_path.as_deref(), Some("/tmp/example"));
            assert_eq!(call.peer_uid, 501);
        }
        for rest in [vec!["--cid=a","--company-id", "b"], vec!["--aggregate", "--aggregate=false"],
            vec!["--socket=a", "--socket", "b"], vec!["--", "--source=extracted"], vec!["--rows-file", "/dev/null"]] {
            let words = ["filing", "query"].into_iter().chain(rest).collect::<Vec<_>>();
            assert!(super::parse_daemon_command(&words, &catalog).is_err());
        }
    }

    #[test]
    fn replay_verify_accepts_the_generated_anchor_and_rejects_ambiguous_inputs() {
        let snapshot = fpline_verbs::StackSnapshot::embedded().unwrap();
        let catalog = crate::catalog::build(&snapshot).unwrap();
        let id = "anc_0000000000000003";
        let args = BTreeMap::from([("anchor".into(), JsonValue::string(id))]);
        let parsed = catalog.validate_input("replay.verify", args.clone()).unwrap();
        let argv = catalog.render_argv(&parsed).unwrap();
        let words: Vec<_> = argv[1..].iter().map(String::as_str).collect();
        assert_eq!(parse_daemon_command(&words).unwrap().unwrap().args, args);
        assert_eq!(parse_daemon_command(&["replay", "verify", "--anchor", id]).unwrap().unwrap().args, args);
        for tail in [vec![], vec!["--anchor", "latest"], vec!["--anchor", id, "--anchor", id],
            vec!["--anchor", id, "--context", "CELL-FIL"], vec!["--anchor", id, "--key", "extra"]] {
            let mut argv = vec!["replay", "verify"];
            argv.extend(tail);
            assert!(parse_daemon_command(&argv).is_err());
        }
    }

    #[test]
    fn explain_actions_round_trip_through_the_executable_parser() {
        let snapshot = fpline_verbs::StackSnapshot::embedded().unwrap();
        let catalog = crate::catalog::build(&snapshot).unwrap();
        let args = BTreeMap::from([
            ("id".into(), JsonValue::string("ff_source")),
            ("as_of".into(), JsonValue::string("anc_0000000000000001")),
        ]);
        let parsed = catalog.validate_input("explain.id", args.clone()).unwrap();
        let argv = catalog.render_argv(&parsed).unwrap();
        let rendered: Vec<_> = argv[1..].iter().map(String::as_str).collect();
        assert_eq!(parse_daemon_command(&rendered).unwrap().unwrap().args, args);
        let legacy = parse_daemon_command(&["explain", "id", "--id", "ff_source"]).unwrap().unwrap();
        assert_eq!(legacy.args["id"], args["id"]);
        assert!(parse_daemon_command(&["explain", "ff_first", "--id", "ff_other"]).is_err());
    }

    #[test]
    fn extracted_filing_query_preserves_selection_policy_and_parser_pins() {
        let words = ["filing", "query", "--source", "extracted", "--parser", "ferc-xbrl",
            "--parser-version", "v1", "--vintage-policy", "latest-as-known-at",
            "--decided-at-unix-secs", "1767225600", "--company-id", "C000118",
            "--schedule", "520", "--concept", "{urn:ferc}Fuel", "--report-year-min", "2025",
            "--report-year-max", "2025", "--as-of", "anc_0000000000000001", "--limit", "7"];
        let invocation = parse_daemon_command(&words).unwrap().unwrap();
        let snapshot = fpline_verbs::StackSnapshot::embedded().unwrap();
        let catalog = crate::catalog::build(&snapshot).unwrap();
        let argv: Vec<_> = std::iter::once("fpline").chain(words).map(str::to_owned).collect();
        assert_eq!(catalog.parse_cli(&argv).unwrap().into_arguments(), invocation.args);
        assert_eq!(invocation.verb, "filing.query");
        assert_eq!(invocation.args["source"], JsonValue::string("extracted"));
        assert_eq!(invocation.args["parser_version"], JsonValue::string("v1"));
        assert_eq!(invocation.args["decided_at_unix_secs"], JsonValue::unsigned(1767225600));
        assert_eq!(invocation.args["concept"], JsonValue::string("{urn:ferc}Fuel"));
        assert!(invocation.idempotency_key.is_none());
    }

    #[test]
    fn extracted_query_rejects_ambiguous_or_invalid_selection_options() {
        for options in [
            vec!["--source", "extracted", "--source", "projection"],
            vec!["--parser", "a", "--parser", "b"], vec!["--parser-version", ""],
            vec!["--decided-at-unix-secs", "1.5"], vec!["--decided-at-unix-secs", "+1"],
            vec!["--decided-at-unix-secs", "1", "--decided-at-unix-secs", "2"],
        ] {
            let mut words = vec!["filing", "query"];
            words.extend(options);
            assert!(parse_daemon_command(&words).is_err());
        }
        assert!(parse_daemon_command(&["filing", "get", "ff_example", "--source", "extracted"]).is_err());
    }

    #[test]
    fn fuel_screen_compute_and_registration_share_the_typed_cli_route() {
        let snapshot = fpline_verbs::StackSnapshot::embedded().unwrap();
        let catalog = crate::catalog::build(&snapshot).unwrap();
        for action in ["run", "register"] {
            let mut words = vec!["ratebase", "screen", action, "--recipe", "cross-schedule-fuel",
                "--company-id", "C000118", "--year", "2025", "--vintage", "latest-at-cut",
                "--purpose", "reported-arithmetic", "--as-of", "anc_0000000000000001"];
            if action == "register" {
                words.extend(["--key", "fpline1:sho.local.1:rsc:C000118:cross_schedule_fuel:FY2025:g0"]);
            }
            let invocation = parse_daemon_command(&words).unwrap().unwrap();
            let argv: Vec<_> = std::iter::once("fpline").chain(words).map(str::to_owned).collect();
            let parsed = catalog.parse_cli(&argv).unwrap();
            let mut parsed_args = parsed.into_arguments();
            let key = parsed_args.remove("key");
            assert_eq!(key.as_ref().and_then(JsonValue::as_str), invocation.idempotency_key.as_deref());
            assert_eq!(parsed_args, invocation.args);
            assert_eq!(invocation.args["recipe"], JsonValue::string("cross-schedule-fuel"));
            assert_eq!(invocation.args["purpose"], JsonValue::string("reported-arithmetic"));
            assert_eq!(invocation.verb, if action == "run" { "ratebase.screen" } else { "ratebase.screen.register" });
            assert_eq!(invocation.idempotency_key.is_some(), action == "register");
        }
    }

    #[test]
    fn pct_source_selectors_agree_between_daemon_and_generated_cli() {
        let snapshot = fpline_verbs::StackSnapshot::embedded().unwrap();
        let catalog = crate::catalog::build(&snapshot).unwrap();
        for action in ["run", "register"] {
            let mut words = vec!["ratebase", "screen", action, "--recipe", "pct", "--company-id", "C001060",
                "--year", "2026", "--movement", "pct-movement-2026", "--vintage", "latest-at-cut",
                "--require-complete", "--as-of", "anc_0000000000000001"];
            if action == "register" {
                words.extend(["--key", "fpline1:sho.local.1:rsc:C001060:pct:FY2026:g0"]);
            }
            let invocation = parse_daemon_command(&words).unwrap().unwrap();
            let argv: Vec<_> = std::iter::once("fpline").chain(words).map(str::to_owned).collect();
            let parsed_command = catalog.parse_cli(&argv).unwrap();
            let rendered = catalog.render_argv(&parsed_command).unwrap();
            let rendered_words = rendered.iter().skip(1).map(String::as_str).collect::<Vec<_>>();
            let generated = super::parse_daemon_command(&rendered_words, &catalog).unwrap().unwrap();
            assert_eq!(generated.args, invocation.args);
            assert_eq!(generated.verb, invocation.verb);
            assert_eq!(generated.idempotency_key, invocation.idempotency_key);
            let explicit_false = rendered.iter().map(|word| if word == "--require-complete=true" {
                "--require-complete=false".to_owned()
            } else { word.clone() }).collect::<Vec<_>>();
            let false_words = explicit_false.iter().skip(1).map(String::as_str).collect::<Vec<_>>();
            let optional = super::parse_daemon_command(&false_words, &catalog).unwrap().unwrap();
            assert_eq!(optional.args["require_complete"], JsonValue::Bool(false));
            let mut parsed = parsed_command.into_arguments();
            let key = parsed.remove("key");
            assert_eq!(key.as_ref().and_then(JsonValue::as_str), invocation.idempotency_key.as_deref());
            assert_eq!(parsed, invocation.args);
            assert_eq!(invocation.args["movement"], JsonValue::string("pct-movement-2026"));
            assert_eq!(invocation.args["require_complete"], JsonValue::Bool(true));
            assert_eq!(invocation.verb, if action == "run" { "ratebase.screen" } else { "ratebase.screen.register" });
        }
    }

    #[test]
    fn revenue_cos_source_selectors_round_trip_through_generated_cli() {
        let snapshot = fpline_verbs::StackSnapshot::embedded().unwrap();
        let catalog = crate::catalog::build(&snapshot).unwrap();
        for recipe in ["rev_cos", "rev-cos"] {
            for (action, complete) in [("run", true), ("run", false), ("register", true), ("register", false)] {
                let mut words = vec!["ratebase", "screen", action, "--recipe", recipe,
                    "--company-id", "C001060", "--year", "2025", "--vintage", "latest-at-cut",
                    if complete { "--require-complete" } else { "--require-complete=false" },
                    "--as-of", "anc_0000000000000001"];
                if action == "register" {
                    words.extend(["--key", "fpline1:sho.local.1:rsc:C001060:rev_cos:FY2025:g0"]);
                }
                let invocation = parse_daemon_command(&words).unwrap().unwrap();
                let argv = std::iter::once("fpline").chain(words).map(str::to_owned).collect::<Vec<_>>();
                let parsed = catalog.parse_cli(&argv).unwrap();
                let rendered = catalog.render_argv(&parsed).unwrap();
                let words = rendered.iter().skip(1).map(String::as_str).collect::<Vec<_>>();
                let generated = super::parse_daemon_command(&words, &catalog).unwrap().unwrap();
                assert_eq!(generated.args, invocation.args);
                assert_eq!(generated.verb, invocation.verb);
                assert_eq!(generated.idempotency_key, invocation.idempotency_key);
                assert_eq!(generated.args["require_complete"], JsonValue::Bool(complete));
                assert!(!generated.args.contains_key("movement"));
            }
        }
    }

    #[test]
    fn movement_ceiling_source_selectors_and_rule_checks_round_trip() {
        let snapshot = fpline_verbs::StackSnapshot::embedded().unwrap();
        let catalog = crate::catalog::build(&snapshot).unwrap();
        for required in [true, false] {
            let rule_flag = if required { "--require-rules" } else { "--require-rules=false" };
            for words in [
                vec!["tariff", "ceiling", "run", "--movement", "epping-2025", "--index-year", "2025",
                    rule_flag, "--as-of", "anc_0000000000000001"],
                vec!["ratebase", "screen", "run", "--recipe", "ceiling", "--movement", "epping-2025",
                    "--index-year", "2025", rule_flag, "--as-of", "anc_0000000000000001"],
                vec!["ratebase", "screen", "register", "--recipe", "ceiling", "--movement", "epping-2025",
                    "--company-id", "C000412", "--year", "2025", "--index-year", "2025", rule_flag,
                    "--as-of", "anc_0000000000000001", "--key", "fpline1:sho.local.1:rsc:C000412:ceiling:FY2025:g0"],
            ] {
                let invocation = parse_daemon_command(&words).unwrap().unwrap();
                let argv = std::iter::once("fpline").chain(words).map(str::to_owned).collect::<Vec<_>>();
                let parsed = catalog.parse_cli(&argv).unwrap();
                let rendered = catalog.render_argv(&parsed).unwrap();
                let words = rendered.iter().skip(1).map(String::as_str).collect::<Vec<_>>();
                let generated = super::parse_daemon_command(&words, &catalog).unwrap().unwrap();
                assert_eq!(generated.args, invocation.args);
                assert_eq!(generated.verb, invocation.verb);
                assert_eq!(generated.idempotency_key, invocation.idempotency_key);
                assert_eq!(generated.args["require_rules"], JsonValue::Bool(required));
                assert_eq!(generated.args["index_year"], JsonValue::unsigned(2025));
                assert!(!generated.args.contains_key("prior_units"));
                assert!(!generated.args.contains_key("multiplier_millionths"));
            }
        }
    }

    #[test]
    fn tariff_ceiling_requires_source_selectors_and_rejects_operand_injection() {
        for words in [
            vec!["tariff", "ceiling", "run", "--prior-units", "13906", "--multiplier-millionths", "1019976"],
            vec!["tariff", "ceiling", "run", "--movement", "epping-2025"],
            vec!["tariff", "ceiling", "run", "--index-year", "2025"],
            vec!["tariff", "ceiling", "run", "--movement", "epping-2025", "--index-year", "2025.5"],
            vec!["tariff", "ceiling", "run", "--movement", "epping-2025", "--index-year", "2025", "--source-ref", "copied-notice"],
            vec!["tariff", "ceiling", "run", "--movement", "epping-2025", "--movement", "substituted", "--index-year", "2025"],
        ] {
            assert!(parse_daemon_command(&words).is_err());
        }
    }

    #[test]
    fn anchor_diff_daemon_and_generated_parsers_agree_on_both_option_forms() {
        let snapshot = fpline_verbs::StackSnapshot::embedded().unwrap();
        let catalog = crate::catalog::build(&snapshot).unwrap();
        for words in [
            vec!["anchor", "diff", "--from", "anc_0000000000000001", "--to", "latest",
                "--subject", "fact-a", "--kind", "filing_fact", "--limit", "7",
                "--cursor", "fpline-page1.opaque.mac"],
            vec!["anchor", "diff", "--from=anc_0000000000000001", "--to=latest",
                "--subject=fact-a", "--kind=filing_fact", "--limit=7",
                "--cursor=fpline-page1.opaque.mac"],
        ] {
            let invocation = parse_daemon_command(&words).unwrap().unwrap();
            let argv: Vec<_> = std::iter::once("fpline").chain(words).map(str::to_owned).collect();
            let parsed = catalog.parse_cli(&argv).unwrap();
            assert_eq!(parsed.verb_id(), "anchor.diff");
            assert_eq!(parsed.into_arguments(), invocation.args);
            assert_eq!(invocation.args["limit"], JsonValue::unsigned(7));
            assert_eq!(invocation.idempotency_key, None);
        }
        let no_target = parse_daemon_command(&[
            "anchor", "diff", "--from", "anc_0000000000000001",
        ]).unwrap().unwrap();
        assert!(!no_target.args.contains_key("to"));
        assert!(!no_target.args.contains_key("limit"));
    }

    #[test]
    fn anchor_diff_rejects_ambiguous_invalid_and_unrelated_options_before_io() {
        for options in [
            vec!["--limit", "0"], vec!["--limit", "101"], vec!["--limit", "1.5"],
            vec!["--limit", "+1"], vec!["--limit", "2", "--limit=3"],
            vec!["--cursor"], vec!["--cursor", ""], vec!["--subject", "line\nbreak"],
            vec!["--to", "anc_bad"], vec!["--from=anc_0000000000000002"],
            vec!["--kind", "a", "--kind=b"], vec!["--context", "CELL-FIL"],
            vec!["--key", "unused"], vec!["--idempotency-key", "unused"],
        ] {
            let mut words = vec!["anchor", "diff", "--from", "anc_0000000000000001"];
            words.extend(options);
            assert!(parse_daemon_command(&words).is_err(), "accepted ambiguous diff options");
        }
        assert!(parse_daemon_command(&["anchor", "diff"]).is_err());
        assert!(parse_daemon_command(&["anchor", "diff", "--from", "anc_1"]).is_err());
        let oversized = "x".repeat(16 * 1024 + 1);
        assert!(parse_daemon_command(&[
            "anchor", "diff", "--from", "anc_0000000000000001", "--cursor", &oversized,
        ]).is_err());
        let oversized = "x".repeat(4097);
        assert!(parse_daemon_command(&[
            "anchor", "diff", "--from", "anc_0000000000000001", "--subject", &oversized,
        ]).is_err());
    }

    #[test]
    fn tariff_cos_preserves_the_source_selection_request() {
        let invocation = parse_daemon_command(&[
            "tariff", "cos", "run", "--cid", "C001060", "--year", "2025",
            "--rules", "p700-v1", "--as-of", "anc_0000000000000001",
            "--vintage", "latest-at-cut", "--allow-older-cut",
        ]).unwrap().unwrap();
        assert_eq!(invocation.verb, "tariff.cos");
        assert_eq!(invocation.args, BTreeMap::from([
            ("company_id".into(), JsonValue::string("C001060")),
            ("year".into(), JsonValue::unsigned(2025)),
            ("rules".into(), JsonValue::string("p700-v1")),
            ("as_of".into(), JsonValue::string("anc_0000000000000001")),
            ("vintage".into(), JsonValue::string("latest-at-cut")),
            ("allow_older_cut".into(), JsonValue::Bool(true)),
        ]));
        assert_eq!(invocation.idempotency_key, None);
    }

    #[test]
    fn forecast_register_preserves_tabulated_points_and_resolution_policy_in_both_parsers() {
        let snapshot = fpline_verbs::StackSnapshot::embedded().unwrap();
        let catalog = crate::catalog::build(&snapshot).unwrap();
        let rows = r#"[["0.25","-1","1"],["0.75","3","2"]]"#;
        let policy = r#"{"source_locator":"fixture:filing","target_end_unix_secs":2000000100,"vintage":{"named":"first-filing"},"first_disclosure_search":"issuer and regulator archives","information_cutoff_unix_secs":1900000000,"source_policy":"aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa","time_policy":"bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb"}"#;
        let words = ["forecast", "register", "--question-id", "q", "--respondent-id", "C999001",
            "--target-start-unix-secs", "2000000000", "--law-kind", "quantiles", "--law-points", rows,
            "--resolution-policy", policy, "--key", "fpline1:sho.local.1:fc:C999001:q:FY2033:g0"];
        let invocation = parse_daemon_command(&words).unwrap().unwrap();
        assert_eq!(invocation.args["law_points"], json::parse(rows.as_bytes()).unwrap());
        assert_eq!(invocation.args["resolution_policy"], json::parse(policy.as_bytes()).unwrap());
        let argv: Vec<_> = std::iter::once("fpline").chain(words).map(str::to_owned).collect();
        let mut args = catalog.parse_cli(&argv).unwrap().into_arguments();
        assert_eq!(args.remove("key").unwrap().as_str(), invocation.idempotency_key.as_deref());
        assert_eq!(args, invocation.args);

        for options in [
            vec!["--resolution-policy", "[]"],
            vec!["--resolution-policy", "{"],
            vec!["--resolution-policy", policy, "--resolution-policy", policy],
            vec!["--disclosure-rule", "legacy", "--resolution-policy", policy],
            vec!["--resolution-policy", policy, "--disclosure-search-rule", "legacy"],
        ] {
            let mut request = vec!["forecast", "register"];
            request.extend(options);
            assert!(parse_daemon_command(&request).is_err());
        }
    }

    #[test]
    fn forecast_register_preserves_mixture_components_and_common_measure_in_both_parsers() {
        let points = r#"[["atom","0","1"],["gaussian","2","0.5","3"]]"#;
        let atoms = r#"["0","4"]"#;
        let words = ["forecast", "register", "--question-id", "q", "--respondent-id", "C999001",
            "--target-start-unix-secs", "2000000000", "--law-kind", "mixture", "--law-points", points,
            "--measure-atoms", atoms, "--key", "fpline1:sho.local.1:fc:C999001:q:FY2033:g0"];
        let invocation = parse_daemon_command(&words).unwrap().unwrap();
        assert_eq!(invocation.args["law_points"], json::parse(points.as_bytes()).unwrap());
        assert_eq!(invocation.args["measure_atoms"], json::parse(atoms.as_bytes()).unwrap());
        let snapshot = fpline_verbs::StackSnapshot::embedded().unwrap();
        let catalog = crate::catalog::build(&snapshot).unwrap();
        let argv: Vec<_> = std::iter::once("fpline").chain(words).map(str::to_owned).collect();
        let mut args = catalog.parse_cli(&argv).unwrap().into_arguments();
        assert_eq!(args.remove("key").unwrap().as_str(), invocation.idempotency_key.as_deref());
        assert_eq!(args, invocation.args);
        let mut named = words.to_vec();
        named.push("--nowcast=false");
        let argv: Vec<_> = std::iter::once("fpline").chain(named).map(str::to_owned).collect();
        let rendered = catalog.render_argv(&catalog.parse_cli(&argv).unwrap()).unwrap();
        let actual = super::parse_daemon_command(
            &rendered.iter().skip(1).map(String::as_str).collect::<Vec<_>>(), &catalog,
        ).unwrap().unwrap();
        assert_eq!(actual.idempotency_key, invocation.idempotency_key);
        let mut expected = invocation.args.clone();
        expected.insert("nowcast".into(), JsonValue::Bool(false));
        assert_eq!(actual.args, expected);
        assert!(parse_daemon_command(&["forecast", "register", "--measure-atoms", "{}"]).is_err());
        assert!(parse_daemon_command(&["forecast", "register", "--measure-atoms", "[]", "--measure-atoms", atoms]).is_err());
    }

    #[test]
    fn rendered_forecast_resolution_preserves_binary_false_and_the_committed_id() {
        let catalog = crate::catalog::build(&fpline_verbs::StackSnapshot::embedded().unwrap()).unwrap();
        let words = ["fpline", "forecast", "resolve", "fc_0123456789abcdef",
            "--outcome-occurred=false", "--receipt-unix-secs", "1900000000",
            "--disclosure-unix-secs", "2000000000", "--key", "fpline1:sho.local.1:fc:C999001:q:FY2033:g0"];
        let argv = words.map(str::to_owned);
        let parsed = catalog.parse_cli(&argv).unwrap();
        let rendered = catalog.render_argv(&parsed).unwrap();
        let actual = super::parse_daemon_command(
            &rendered.iter().skip(1).map(String::as_str).collect::<Vec<_>>(), &catalog,
        ).unwrap().unwrap();
        let mut fields = parsed.into_arguments();
        assert_eq!(fields.remove("key").unwrap().as_str(), actual.idempotency_key.as_deref());
        assert_eq!(fields, actual.args);
        assert_eq!(fields["outcome_occurred"], JsonValue::Bool(false));
        let yes = parse_daemon_command(&["forecast", "resolve", "--outcome-occurred", "--", "fc_first"]).unwrap().unwrap();
        assert_eq!(yes.args["outcome_occurred"], JsonValue::Bool(true));
        assert_eq!(fields["registration_id"].as_str(), Some("fc_0123456789abcdef"));
    }

    #[test]
    fn receipt_record_round_trips_its_key_and_write_witness_through_the_catalog() {
        let catalog = crate::catalog::build(&fpline_verbs::StackSnapshot::embedded().unwrap()).unwrap();
        let key = "fpline1:sho.local.1:fc:C000118:receipt:FY2027:g0";
        let argv = ["fpline","forecast","receipt","record","fc_0123456789abcdef","--log-proof-hex","01ab",
            "--expect-anchor","anc_0000000000000001","--key",key].map(str::to_owned);
        let parsed = catalog.parse_cli(&argv).unwrap();
        let generated = catalog.render_argv(&parsed).unwrap();
        let actual = super::parse_daemon_command(
            &generated.iter().skip(1).map(String::as_str).collect::<Vec<_>>(), &catalog,
        ).unwrap().unwrap();
        let mut args = parsed.into_arguments();
        assert_eq!(args.remove("key").unwrap().as_str(), actual.idempotency_key.as_deref());
        assert_eq!(actual.verb, "forecast.receipt.record");
        assert_eq!(actual.args, args);
    }

    #[test]
    fn forecast_show_verification_reaches_both_command_surfaces() {
        let words = ["forecast", "show", "fc_0123456789abcdef", "--verify", "--as-of", "anc_0000000000000001"];
        let invocation = parse_daemon_command(&words).unwrap().unwrap();
        assert_eq!(invocation.args["verify"], JsonValue::Bool(true));
        let snapshot = fpline_verbs::StackSnapshot::embedded().unwrap();
        let catalog = crate::catalog::build(&snapshot).unwrap();
        let argv: Vec<_> = std::iter::once("fpline").chain(words).map(str::to_owned).collect();
        let command = catalog.parse_cli(&argv).unwrap();
        let rendered = catalog.render_argv(&command).unwrap();
        let forwarded = super::parse_daemon_command(
            &rendered.iter().skip(1).map(String::as_str).collect::<Vec<_>>(), &catalog,
        ).unwrap().unwrap();
        assert_eq!(forwarded.args, invocation.args);
        assert_eq!(command.into_arguments(), invocation.args);
        for args in [vec!["forecast", "show", "--verify-receipt", "--log-proof-hex", "01ab", "fc_first"],
            vec!["forecast", "show", "--verify-receipt=true", "--log-proof-hex=01ab", "--", "fc_first"]] {
            let parsed = parse_daemon_command(&args).unwrap().unwrap();
            assert_eq!(parsed.args["verify_receipt"], JsonValue::Bool(true));
            assert_eq!(parsed.args["log_proof_hex"].as_str(), Some("01ab"));
        }
        let ordinary = parse_daemon_command(&["forecast", "show", "--verify=false", "--", "fc_first"]).unwrap().unwrap();
        assert_eq!(ordinary.args["verify"], JsonValue::Bool(false));
        assert!(parse_daemon_command(&["forecast", "show", "fc_first", "--verify", "--verify"]).is_err());
        assert!(parse_daemon_command(&["forecast", "register", "--verify"]).is_err());
    }

    #[test]
    fn forecast_show_preserves_registration_and_requested_cut_for_both_cli_forms() {
        for words in [
            vec!["forecast", "show", "fc_0123456789abcdef", "--as-of", "anc_0000000000000001"],
            vec!["forecast", "show", "--registration-id", "fc_0123456789abcdef", "--as-of", "anc_0000000000000001"],
        ] {
            let invocation = parse_daemon_command(&words).unwrap().unwrap();
            assert_eq!(invocation.verb, "forecast.show");
            assert_eq!(invocation.args, BTreeMap::from([
                ("registration_id".into(), JsonValue::string("fc_0123456789abcdef")),
                ("as_of".into(), JsonValue::string("anc_0000000000000001")),
            ]));
            assert_eq!(invocation.idempotency_key, None);
        }
    }

    #[test]
    fn forecast_corrections_preserve_evidence_witness_and_explicit_request_key() {
        let predecessor = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";
        let key = "fpline1:sho.local.1:fc:fc_0123456789abcdef:correction:proof1:g0";
        for disposition in ["withheld", "uncounted"] {
            let invocation = parse_daemon_command(&[
                "forecast", "resolve", "fc_0123456789abcdef", "--correction", disposition,
                "--reason", "Earlier matching disclosure", "--evidence-locator", "cas:source-disclosure",
                "--evidence-hex", "0001ff", "--expect-predecessor", predecessor,
                "--expect-anchor", "anc_0000000000000002", "--key", key,
            ]).unwrap().unwrap();
            assert_eq!(invocation.verb, "forecast.resolve");
            assert_eq!(invocation.idempotency_key.as_deref(), Some(key));
            assert_eq!(invocation.args, BTreeMap::from([
                ("registration_id".into(), JsonValue::string("fc_0123456789abcdef")),
                ("correction".into(), JsonValue::string(disposition)),
                ("reason".into(), JsonValue::string("Earlier matching disclosure")),
                ("evidence_locator".into(), JsonValue::string("cas:source-disclosure")),
                ("evidence_hex".into(), JsonValue::string("0001ff")),
                ("expect_predecessor".into(), JsonValue::string(predecessor)),
                ("expect_anchor".into(), JsonValue::string("anc_0000000000000002")),
            ]));
        }
    }

    #[test]
    fn original_forecast_resolution_and_void_arguments_remain_available() {
        let key = "fpline1:sho.local.1:fc:fc_0123456789abcdef:resolve:initial:g0";
        let ordinary = parse_daemon_command(&[
            "forecast", "resolve", "--registration-id", "fc_0123456789abcdef",
            "--receipt-kind", "rfc3161_tsa", "--receipt-unix-secs", "10",
            "--disclosure-unix-secs", "30", "--outcome-value", "1.5",
            "--proof-hex", "0001ff", "--idempotency-key", key,
        ]).unwrap().unwrap();
        assert_eq!(ordinary.verb, "forecast.resolve");
        assert_eq!(ordinary.idempotency_key.as_deref(), Some(key));
        assert_eq!(ordinary.args.get("receipt_unix_secs"), Some(&JsonValue::unsigned(10)));
        assert_eq!(ordinary.args.get("disclosure_unix_secs"), Some(&JsonValue::unsigned(30)));
        assert_eq!(ordinary.args.get("outcome_value"), Some(&JsonValue::string("1.5")));
        assert_eq!(ordinary.args.get("proof_hex"), Some(&JsonValue::string("0001ff")));
        assert!(!ordinary.args.contains_key("correction"));

        let voided = parse_daemon_command(&[
            "forecast", "resolve", "--registration-id", "fc_0123456789abcdef",
            "--void-reason", "Resolution source unavailable",
        ]).unwrap().unwrap();
        assert_eq!(voided.args.get("void_reason"), Some(&JsonValue::string("Resolution source unavailable")));
        assert!(!voided.args.contains_key("correction"));
    }

    #[test]
    fn forecast_cli_rejects_ambiguous_targets_and_invalid_correction_options() {
        for words in [
            vec!["forecast", "show", "fc_first", "--registration-id", "fc_second"],
            vec!["forecast", "show", "--registration-id", "fc_first", "fc_second"],
            vec!["forecast", "resolve", "--registration-id", "fc_first", "--registration-id", "fc_second"],
            vec!["forecast", "resolve", "fc_first", "--correction", "counted"],
            vec!["forecast", "show", "fc_first", "--correction", "uncounted"],
            vec!["forecast", "resolve", "fc_first", "--expect-predecessor"],
        ] {
            assert!(parse_daemon_command(&words).is_err(), "accepted invalid forecast options");
        }
    }

    #[test]
    fn forecast_registration_forwards_the_selected_anchor_and_filing_facts() {
        let words = ["forecast", "register", "--question-id", "Q-COS", "--respondent-id",
            "C000118", "--target-start-unix-secs", "1798761600", "--mean", "1000",
            "--std-dev", "100", "--as-of", "anc_0000000000000001", "--filing-facts",
            r#"["ff_010","ff_012"]"#, "--disclosure-search-rule", "ferc:earliest",
            "--key", "fpline1:sho.local.1:fc:C000118:p700.line9:FY2027:g0"];
        let invocation = parse_daemon_command(&words).unwrap().unwrap();
        let snapshot = fpline_verbs::StackSnapshot::embedded().unwrap();
        let catalog = crate::catalog::build(&snapshot).unwrap();
        let argv: Vec<_> = std::iter::once("fpline").chain(words).map(str::to_owned).collect();
        let parsed = catalog.parse_cli(&argv).unwrap();
        assert_eq!(parsed.verb_id(), invocation.verb);
        let mut args = parsed.into_arguments();
        assert_eq!(args.remove("key").unwrap().as_str(), invocation.idempotency_key.as_deref());
        assert_eq!(args, invocation.args);
        assert_eq!(args["filing_facts"], json::parse(br#"["ff_010","ff_012"]"#).unwrap());
        for invalid in ["[]", "{}", r#"[1]"#, r#"[" "]"#] {
            assert!(parse_daemon_command(&["forecast", "register", "--filing-facts", invalid]).is_err());
        }
    }

    #[test]
    fn ratebase_routes_keep_compute_and_keyed_record_separate() {
        let timestamp = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos();
        let rows_file = std::env::temp_dir().join(format!("fpline-basis-{}-{timestamp}.json", std::process::id()));
        let rows = br#"[{"cid":"C000118","period":"FY2025"}]"#;
        fs::write(&rows_file, rows).unwrap();
        let compute = parse_daemon_command(&[
            "ratebase", "screen", "run", "--recipe", "rev_cos", "--basis-rows-file",
            rows_file.to_str().unwrap(),
        ]).unwrap().unwrap();
        assert_eq!(compute.verb, "ratebase.screen");
        assert_eq!(compute.args.get("basis_rows"), Some(&json::parse(rows).unwrap()));
        assert_eq!(compute.idempotency_key, None);

        let key = "fpline1:sho.local.1:rsc:C000118:ror_interval:FY2025:g0";
        let record = parse_daemon_command(&[
            "ratebase", "screen", "run", "--record-screen", "--key", key,
        ]).unwrap().unwrap();
        assert_eq!(record.verb, "ratebase.screen.register");
        assert_eq!(record.idempotency_key.as_deref(), Some(key));
        assert!(!record.args.contains_key("record_screen"));
    }

    #[test]
    fn return_screen_routes_preserve_source_selectors_and_independent_write_witness() {
        let selectors = [
            "--recipe", "ror_interval", "--company-id", "C000118", "--year", "2025",
            "--as-of", "anc_0000000000000001", "--vintage", "latest-at-cut",
            "--allow-older-cut", "--rank", "--metric", "return_on_rate_base",
        ];
        let expected = BTreeMap::from([
            ("recipe".into(), JsonValue::string("ror_interval")),
            ("company_id".into(), JsonValue::string("C000118")),
            ("year".into(), JsonValue::unsigned(2025)),
            ("as_of".into(), JsonValue::string("anc_0000000000000001")),
            ("vintage".into(), JsonValue::string("latest-at-cut")),
            ("allow_older_cut".into(), JsonValue::Bool(true)),
            ("rank".into(), JsonValue::Bool(true)),
            ("metric".into(), JsonValue::string("return_on_rate_base")),
        ]);
        let mut compute = vec!["ratebase", "screen", "run"];
        compute.extend(selectors);
        let invocation = parse_daemon_command(&compute).unwrap().unwrap();
        assert_eq!(invocation.verb, "ratebase.screen");
        assert_eq!(invocation.args, expected);
        assert_eq!(invocation.idempotency_key, None);

        let key = "fpline1:sho.local.1:rsc:C000118:ror_interval:FY2025:g0";
        let mut record = vec!["ratebase", "screen", "register"];
        record.extend(selectors);
        record.extend(["--expect-anchor", "anc_0000000000000002", "--key", key]);
        let invocation = parse_daemon_command(&record).unwrap().unwrap();
        let mut expected_record = expected;
        expected_record.insert("expect_anchor".into(), JsonValue::string("anc_0000000000000002"));
        assert_eq!(invocation.verb, "ratebase.screen.register");
        assert_eq!(invocation.args, expected_record);
        assert_eq!(invocation.idempotency_key.as_deref(), Some(key));
    }

}
