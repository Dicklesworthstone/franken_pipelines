//! Local Unix-socket RPC client for `fplined` and §39.11 F1 stopped-daemon handling.
//!
//! `fpline-cli` (`Layer::U`) never links `fpline-service` (`Layer::H`); all daemon
//! requests cross the local Unix domain socket with one NDJSON line per call.

use std::collections::BTreeMap;
use std::io::{Read, Write};
use std::os::unix::net::UnixStream;
use std::path::Path;
use std::time::Duration;

use fpline_verbs::Refusal;
use fpline_verbs::wire::{Envelope, ExitCode, JsonValue, Mode, json};

mod books;
mod freight_csv;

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
    words: &[&str],
    catalog: &fpline_verbs::SurfaceCatalog<crate::catalog::Handler>,
) -> Result<Option<DaemonInvocation>, &'static str> {
    parse_daemon_command_opt(words, Some(catalog))
}

/// Fast-path daemon parser that avoids offline catalog construction on SLO-SUB-06 hot paths.
/// Returns `Ok(None)` for verbs that require installed catalog selector validation.
pub fn parse_daemon_command_fast(
    words: &[&str],
) -> Result<Option<DaemonInvocation>, &'static str> {
    parse_daemon_command_opt(words, None)
}

/// Returns true for verbs that require installed `SurfaceCatalog` selector validation.
pub fn needs_catalog_for_parse(words: &[&str]) -> bool {
    match words {
        ["survey", "vintage", "get", rest @ ..] => retained_vintage_options(rest),
        ["survey", "source", "show", rest @ ..] => retention_options(rest),
        ["filing", "query", ..]
        | ["legal", "show", ..]
        | ["firm", "right", "show", ..]
        | ["firm", "event", "list", ..]
        | ["firm", "ladder", "show", ..]
        | ["books", ..]
        | ["prover", "fuel", "show", ..]
        | ["prover", "ppa", "prepare" | "check", ..]
        | ["tariff", "bill" | "true-up", "prepare" | "check", ..]
        | ["effect", "list" | "status" | "withdraw" | "prepare" | "reconcile", ..]
        | ["gym", "agent", "register" | "check", ..]
        | ["gym", "budget", "check", ..]
        | ["gym", "receipt", "show", ..]
        | ["prover", "lauf-posterior", "run", ..]
        | ["batch", "apportionment" | "position" | "qbank" | "linefill", "show", ..]
        | ["batch", "apportionment" | "cycle", "prepare" | "check", ..]
        | ["linepack", "solve" | "whatif" | "capacity", "run", ..]
        | ["linepack", "inventory", "get", ..]
        | ["linepack", "surge", "check", ..]
        | ["linepack", "contract", "explain", ..]
        | ["tariff", "capture", "show", ..]
        | ["survey", "coverage", "show", ..]
        | ["oracle", "verify", ..]
        | ["question", "list" | "show" | "run", ..]
        | ["ratebase", "known-answer", ..]
        | ["forecast", "show", ..] => true,
        ["tariff", "ceiling", rest @ ..] => {
            let rest = rest.strip_prefix(&["run"]).unwrap_or(rest);
            !is_tariff_witness_mode(rest)
        }
        _ => false,
    }
}

fn retained_vintage_options(rest: &[&str]) -> bool {
    rest.iter().any(|word| matches!(word.split('=').next(), Some("--fact-id" | "--cut-unix-secs")))
}

fn is_tariff_witness_mode(rest: &[&str]) -> bool {
    rest.iter().any(|w| {
        let flag = w.split_once('=').map_or(*w, |(k, _)| k);
        matches!(
            flag,
            "--movement-id"
                | "--rollover-id"
                | "--policy-id"
                | "--cut-unix-secs"
                | "--evaluated-at-unix-secs"
                | "--reconcile-movement-ids-json"
                | "--reconcile-movement-ids-file"
                | "--disclosure-use-json"
                | "--disclosure-use-file"
        )
    })
}

fn retention_options(words: &[&str]) -> bool {
    words.iter().any(|s| matches!(s.split('=').next(), Some("--dataset" | "--retention-view" | "--as-of")))
}

fn parse_daemon_command_opt(
    words: &[&str],
    catalog: Option<&fpline_verbs::SurfaceCatalog<crate::catalog::Handler>>,
) -> Result<Option<DaemonInvocation>, &'static str> {
    let (verb, rest): (&'static str, &[&str]) = match words {
        ["gym", "agent", "register", rest @ ..] => ("gym.agent.register", rest),
        ["gym", "agent", "check", rest @ ..] => ("gym.agent.check", rest),
        ["gym", "budget", "check", rest @ ..] => ("gym.budget.check", rest),
        ["gym", "receipt", "show", rest @ ..] => ("gym.receipt.show", rest),
        ["doctor", "run", rest @ ..] | ["doctor", rest @ ..] => ("doctor.run", rest),
        ["log", "show", rest @ ..] => ("log.show", rest),
        ["log", "verify", rest @ ..] => ("log.verify", rest),
        ["anchor", "show", rest @ ..] => ("anchor.show", rest),
        ["anchor", "diff", rest @ ..] => ("anchor.diff", rest),
        ["repair", "prepare", rest @ ..] => ("repair.prepare", rest),
        ["repair", "check", rest @ ..] => ("repair.check", rest),
        ["repair", "run", rest @ ..] => ("repair.run", rest),
        ["filing", "ingest", rest @ ..] => ("filing.ingest", rest),
        ["filing", "query", rest @ ..] => ("filing.query", rest),
        ["filing", "get", rest @ ..] => ("filing.get", rest),
        ["tariff", "search", rest @ ..] => ("tariff.search", rest),
        ["tariff", "cos", "run", rest @ ..] => ("tariff.cos", rest),
        ["tariff", "hazard", "run", rest @ ..] => ("tariff.hazard.run", rest),
        ["legal", "show", rest @ ..] => ("legal.show", rest),
        ["firm", "right", "show", rest @ ..] => ("firm.right.show", rest),
        ["firm", "event", "list", rest @ ..] => ("firm.event.list", rest),
        ["firm", "ladder", "show", rest @ ..] => ("firm.ladder.show", rest),
        ["legal", "exposure", "show", rest @ ..] => ("legal.exposure.show", rest),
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
        ["forecast", "real-lane", "evaluate", rest @ ..]
        | ["forecast", "real_lane", "evaluate", rest @ ..] => ("forecast.real_lane.evaluate", rest),
        ["position", "event", "register", rest @ ..] => ("position.event.register", rest),
        ["position", "event", "list", rest @ ..] => ("position.event.list", rest),
        ["crosswalk", "normalize", rest @ ..] => ("crosswalk.normalize", rest),
        ["stamp", "draft", "prepare", rest @ ..] => ("stamp.draft.prepare", rest),
        ["stamp", "draft", "check", rest @ ..] => ("stamp.draft.check", rest),
        ["alignment", "xwalk", "get", rest @ ..] => ("alignment.xwalk.get", rest),
        ["alignment", "xwalk", "explain", rest @ ..] => ("alignment.xwalk.explain", rest),
        ["principal", "show", rest @ ..] => ("principal.show", rest),
        ["packet", "prepare", rest @ ..] => ("packet.prepare", rest),
        ["packet", "check", rest @ ..] => ("packet.check", rest),
        ["effect", "check", rest @ ..] => ("effect.check", rest),
        ["effect", "prepare", rest @ ..] => ("effect.prepare", rest),
        ["effect", "reconcile", rest @ ..] => ("effect.reconcile", rest),
        ["effect", "list", rest @ ..] => ("effect.list", rest),
        ["effect", "status", rest @ ..] => ("effect.status", rest),
        ["effect", "withdraw", rest @ ..] => ("effect.withdraw", rest),
        ["open", "list", rest @ ..] => ("open.list", rest),
        ["open", "show", rest @ ..] => ("open.show", rest),
        ["open", "resolve", rest @ ..] => ("open.resolve", rest),
        ["explain", rest @ ..] => ("explain.id", rest),
        ["cert", "show", rest @ ..] => ("cert.show", rest),
        ["snapshot", "export-public", rest @ ..] => ("snapshot.export_public", rest),
        ["gate", "list", rest @ ..] => ("gate.list", rest),
        ["gate", "show", rest @ ..] => ("gate.show", rest),
        ["oracle", "verify", rest @ ..] => ("oracle.verify", rest),
        ["gate", "check", rest @ ..] => ("gate.check", rest),
        ["prover", "fuel", "show", rest @ ..] => ("prover.fuel.show", rest),
        ["tariff", "bill", "prepare", rest @ ..] => ("tariff.bill.prepare", rest),
        ["tariff", "bill", "check", rest @ ..] => ("tariff.bill.check", rest),
        ["tariff", "true-up", "prepare", rest @ ..] => ("tariff.true_up.prepare", rest),
        ["tariff", "true-up", "check", rest @ ..] => ("tariff.true_up.check", rest),
        ["prover", "ppa", "prepare", rest @ ..] => ("prover.ppa.prepare", rest),
        ["prover", "ppa", "check", rest @ ..] => ("prover.ppa.check", rest),
        ["prover", "lauf-posterior", "run", rest @ ..] => ("prover.lauf_posterior.run", rest),
        ["tariff", "capture", "show", rest @ ..] => ("tariff.capture.show", rest),
        ["batch", "apportionment", "show", rest @ ..] => ("batch.apportionment.show", rest),
        ["batch", "apportionment", "prepare", rest @ ..] => ("batch.apportionment.prepare", rest),
        ["batch", "apportionment", "check", rest @ ..] => ("batch.apportionment.check", rest),
        ["batch", "cycle", "prepare", rest @ ..] => ("batch.cycle.prepare", rest),
        ["batch", "cycle", "check", rest @ ..] => ("batch.cycle.check", rest),
        ["batch", "position", "show", rest @ ..] => ("batch.position.show", rest),
        ["batch", "qbank", "show", rest @ ..] => ("batch.qbank.show", rest),
        ["batch", "linefill", "show", rest @ ..] => ("batch.linefill.show", rest),
        ["linepack", "solve", "run", rest @ ..] => ("linepack.solve.run", rest),
        ["linepack", "whatif", "run", rest @ ..] => ("linepack.whatif.run", rest),
        ["linepack", "inventory", "get", rest @ ..] => ("linepack.inventory.get", rest),
        ["linepack", "capacity", "run", rest @ ..] => ("linepack.capacity.run", rest),
        ["linepack", "surge", "check", rest @ ..] => ("linepack.surge.check", rest),
        ["linepack", "contract", "explain", rest @ ..] => ("linepack.contract.explain", rest),
        ["books", "book", "list", rest @ ..] => ("books.book.list", rest),
        ["books", "slot", "show", rest @ ..] => ("books.slot.show", rest),
        ["books", "slot", "check", rest @ ..] => ("books.slot.check", rest),
        ["books", "trial-balance", "show", rest @ ..] => ("books.trial_balance.show", rest),
        ["books", "trial-balance", "explain", rest @ ..] => ("books.trial_balance.explain", rest),
        ["books", "close", "status", rest @ ..] => ("books.close.status", rest),
        ["books", "metric", "run", rest @ ..] => ("books.metric.run", rest),
        ["books", "metric-bridge", "run", rest @ ..] => ("books.metric_bridge.run", rest),
        ["gate", "run", rest @ ..] => ("gate.run", rest),
        ["gate", "register", rest @ ..] => ("gate.register", rest),
        ["gate", "decision", "register", rest @ ..] => ("gate.decision.register", rest),
        ["obligation", "list", rest @ ..] => ("obligation.list", rest),
        ["obligation", "register", rest @ ..] => ("obligation.register", rest),
        ["question", "list", rest @ ..] => ("question.list", rest),
        ["question", "show", rest @ ..] => ("question.show", rest),
        ["question", "run", rest @ ..] => ("question.run", rest),
        ["world", "show", rest @ ..] | ["orient", "show", rest @ ..] => ("world.show", rest),
        ["world", "explain", rest @ ..] => ("explain.id", rest),
        ["stack", "verify", rest @ ..] => ("stack.verify", rest),
        ["survey", "raw", "register", rest @ ..] => ("survey.raw.register", rest),
        ["survey", "raw", "get", rest @ ..] => ("survey.raw.get", rest),
        ["survey", "slot", "register", rest @ ..] => ("survey.slot.register", rest),
        ["survey", "source", "check", rest @ ..] => ("survey.source.check", rest),
        ["survey", "source", "harvest", rest @ ..] => ("survey.source.harvest", rest),
        ["survey", "source", "list", rest @ ..] => ("survey.source.list", rest),
        ["survey", "coverage", "show", rest @ ..] => ("survey.coverage.show", rest),
        ["survey", "source", "show", rest @ ..] => ("survey.source.show", rest),
        ["survey", "terms", "show", rest @ ..] => ("survey.terms.show", rest),
        ["survey", "provenance", "show", rest @ ..] => ("survey.provenance.show", rest),
        ["survey", "vintage", "list", rest @ ..] => ("survey.vintage.list", rest),
        ["survey", "vintage", "diff", rest @ ..] => ("survey.vintage.diff", rest),
        ["survey", "vintage", "get", rest @ ..] => ("survey.vintage.get", rest),
        ["reg", "show", rest @ ..] => ("reg.show", rest),
        ["reg", "diff", rest @ ..] => ("reg.diff", rest),
        ["reg", "list", rest @ ..] => ("reg.list", rest),
        ["replay", "verify", rest @ ..] => ("replay.verify", rest),
        ["replay", "bundle", "prepare", rest @ ..] => ("replay.bundle.prepare", rest),
        ["replay", "bundle", "check", rest @ ..] => ("replay.bundle.check", rest),
        ["replay", "bundle", "show", rest @ ..] => ("replay.bundle.show", rest),
        ["replay", "bundle", "verify", rest @ ..] => ("replay.bundle.verify", rest),
        ["replay", "restore", "run", rest @ ..] => ("replay.restore.run", rest),
        ["time", "gasday", "show", rest @ ..] => ("time.gasday.show", rest),
        ["units", "basis", "list", rest @ ..] => ("units.basis.list", rest),
        ["units", "conversion", "run", rest @ ..] => ("units.conversion.run", rest),
        ["lane", "show", rest @ ..] => ("lane.show", rest),
        _ => return Ok(None),
    };

    // Keep the daemon parser and generated anchor.diff surface in agreement,
    // including the --flag=value form emitted by typed read actions.
    let mut args = BTreeMap::new();
    let mut closure_forbidden_from_json = false;
    let recovery = verb.starts_with("replay.bundle.") || verb == "replay.restore.run";
    let tariff_source_mode = verb == "tariff.ceiling" && !is_tariff_witness_mode(rest);
    let normalized = if matches!(verb, "oracle.verify" | "filing.query" | "legal.show" | "ratebase.known_answer" | "forecast.show"
        | "question.list" | "question.show" | "question.run" | "survey.coverage.show")
        || (verb == "survey.vintage.get" && retained_vintage_options(rest))
        || (verb == "survey.source.show" && retention_options(rest))
        || verb.starts_with("gym.")
        || verb.starts_with("books.")
        || verb.starts_with("batch.")
        || verb.starts_with("linepack.")
        || verb.starts_with("firm.")
        || verb.starts_with("prover.ppa.")
        || verb.starts_with("tariff.bill.") || verb.starts_with("tariff.true_up.")
        || matches!(verb, "effect.list" | "effect.status" | "effect.withdraw" | "effect.prepare" | "effect.reconcile")
        || matches!(verb, "prover.fuel.show" | "prover.lauf_posterior.run" | "tariff.capture.show")
        || tariff_source_mode
    {
        let Some(cat) = catalog else {
            return Ok(None);
        };
        let (domain, transport) = catalog_read_arguments(verb, rest, cat)?;
        if verb == "oracle.verify" {
            if !domain.get("oracle_id").and_then(JsonValue::as_str)
                .is_some_and(|s| !s.is_empty() && s.trim() == s && !s.chars().any(char::is_control))
            {
                return Err("oracle verify requires one capture identifier");
            }
            if domain.get("oracle_version").is_some_and(|v| oracle_version(v).is_none()) {
                return Err("--oracle-version must be a positive 32-bit integer");
            }
            if domain.get("expected_digest").is_some_and(|v| !v.as_str().is_some_and(oracle_digest)) {
                return Err("--expected-digest requires 64 lowercase hexadecimal digits");
            }
        }
        if tariff_source_mode {
            if !domain.contains_key("movement") || !matches!(domain.get("index_year"),
                Some(JsonValue::Number(year)) if year.parse::<u16>().is_ok_and(|y| (3..=9998).contains(&y)))
            {
                return Err("tariff ceiling requires --movement and an integer --index-year from 3 to 9998");
            }
            if domain.keys().any(|k| {
                !matches!(
                    k.as_str(),
                    "movement" | "index_year" | "as_of" | "allow_older_cut" | "require_rules" | "invoice_batch"
                )
            }) {
                return Err("tariff ceiling source mode rejects unrelated or witness arguments");
            }
            if domain.contains_key("invoice_batch") && (!domain.get("as_of").and_then(JsonValue::as_str)
                .is_some_and(canonical_anchor_id) || domain.get("require_rules") == Some(&JsonValue::Bool(false))) {
                return Err("invoice screening requires a retained --as-of anchor and strict ceiling rules");
            }
        }
        args = domain;
        Some(transport)
    } else if verb == "anchor.diff" {
        Some(normalize_anchor_diff_options(rest)?)
    } else if verb == "explain.id" {
        Some(normalize_explain_options(rest)?)
    } else if recovery || matches!(
        verb,
        "ratebase.screen"
            | "ratebase.screen.register"
            | "legal.exposure.show"
            | "forecast.register"
            | "forecast.resolve"
            | "forecast.receipt.record"
    ) {
        Some(normalize_domain_options(verb, rest, recovery)?)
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
    let mut peer_uid: Option<u32> = None;
    let mut public_snapshot_path = std::env::var("FPLINE_PUBLIC_SNAPSHOT").ok();
    let mut explicit_snapshot = false;
    let mut credential_file = std::env::var("FPLINE_CREDENTIAL_FILE").ok();
    let parse_uid = |raw: &str, msg: &'static str| -> Result<u32, &'static str> {
        let t = raw.trim();
        if t.is_empty() || !t.bytes().all(|b| b.is_ascii_digit()) {
            return Err(msg);
        }
        let u = t.parse::<u32>().map_err(|_| msg)?;
        if u == u32::MAX { return Err(msg); }
        Ok(u)
    };

    let mut i = 0;
    let xwalk = matches!(verb, "alignment.xwalk.get" | "alignment.xwalk.explain");
    if xwalk && let Some(first) = rest.first().filter(|word| !word.starts_with("--")) {
        if verb == "alignment.xwalk.get" {
            let (scheme, value) = first.split_once(':')
                .filter(|(scheme, value)| !scheme.is_empty() && !value.is_empty())
                .ok_or("expected a scheme:value identifier")?;
            args.insert("scheme".into(), JsonValue::string(scheme));
            args.insert("identifier".into(), JsonValue::string(value));
        } else {
            args.insert("link_id".into(), JsonValue::string(*first));
        }
        i = 1;
    }
    while i < rest.len() {
        if verb == "legal.exposure.show" {
            let field = match rest[i] {
                "--cid" | "--company-id" => "company_id",
                "--calendar-file" | "--calendar-json" => "calendar_json",
                "--legal-fact" | "--legal-fact-id" | "--id" => "legal_fact_id",
                token if !token.starts_with('-') => "legal_fact_id",
                "--reserve-usd" => "reserve_usd",
                "--accrual" | "--accrual-file" => "accrual",
                "--as-of" => "as_of",
                _ => "",
            };
            if args.contains_key(field) || (field == "legal_fact_id" && args.contains_key("id")) {
                return Err("supply each exposure selector, calendar, accrual and reserve only once");
            }
        }
        if matches!(verb, "packet.check" | "packet.prepare")
            && let Some(flag) = rest[i].strip_prefix("--")
        {
            let field = match flag {
                "screen" => "screen_ref".to_owned(),
                "cid" => "company_id".to_owned(),
                _ => flag.replace('-', "_"),
            };
            if args.contains_key(&field) {
                return Err("supply each packet argument once, including aliases");
            }
        }
        if xwalk && let Some(flag) = rest[i].strip_prefix("--")
            && args.contains_key(&flag.replace('-', "_"))
        {
            return Err("duplicate crosswalk selector");
        }
        if verb == "survey.vintage.get" && let Some(flag) = rest[i].strip_prefix("--") {
            let name = flag.split_once('=').map_or(flag, |(name, _)| name);
            let name = if name == "cut" { "anchor" } else { name };
            if args.contains_key(&name.replace('-', "_")) {
                return Err("supply each vintage option once, including aliases");
            }
            if name == "anchor" && !rest.get(i + 1).is_some_and(|s| canonical_anchor_id(s)) {
                return Err("vintage --anchor requires a canonical anchor ID");
            }
        }
        // A positional ID and a later flag write the same key. Do not let
        // the latter silently redirect a verified restore or backup.
        if recovery && let Some(flag) = rest[i].strip_prefix("--") {
            let name = flag.split_once('=').map_or(flag, |(name, _)| name);
            let name = if name == "cut" { "anchor" } else { name };
            if args.contains_key(&name.replace('-', "_")) {
                return Err("recovery options must be supplied exactly once");
            }
        }
        if verb.starts_with("gate.")
            && let Some(flag) = rest[i].strip_prefix("--")
            && !matches!(flag, "input-digest" | "admitted-m0-input" | "closure-forbidden" | "source-digest" | "required-right")
        {
            // Check the wire key so a flag cannot replace a positional gate or
            // its alias. The list parsers below handle their own conflicts.
            let name = if flag == "cut" { "anchor" } else { flag };
            if args.contains_key(&name.replace('-', "_")) {
                return Err("gate evidence pins must be supplied exactly once");
            }
        }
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
                peer_uid = Some(parse_uid(rest[i + 1], "invalid --peer-uid")?);
                i += 2;
            }
            "--public-snapshot" if i + 1 < rest.len() => {
                if explicit_snapshot {
                    return Err("duplicate --public-snapshot");
                }
                explicit_snapshot = true;
                public_snapshot_path = Some(rest[i + 1].to_owned());
                i += 2;
            }
            "--latest" if verb == "anchor.show" && args.is_empty() => {
                args.insert("latest".into(), JsonValue::Bool(true));
                i += 1;
            }
            option if verb == "anchor.show" => {
                let (flag, inline) = option.split_once('=').map_or((option, None), |(k, v)| (k, Some(v)));
                if !matches!(flag, "--anchor" | "--cut") || !args.is_empty() {
                    return Err("anchor show accepts only one of --latest or --anchor <id>");
                }
                let value = if let Some(id) = inline { id } else {
                    i += 1;
                    *rest.get(i).ok_or("missing --anchor")?
                };
                if value.trim().is_empty() || value.starts_with('-') {
                    return Err("missing --anchor");
                }
                args.insert("anchor".into(), JsonValue::string(value));
                i += 1;
            }
            "--idempotency-key" | "--key" if i + 1 < rest.len() => {
                if idempotency_key.is_some() {
                    return Err("duplicate --idempotency-key / --key");
                }
                if rest[i + 1].trim().is_empty() {
                    return Err("empty --idempotency-key / --key");
                }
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
            flag if verb == "log.show" && matches!(flag.split_once('=').map_or(flag, |p| p.0),
                "--context" | "--batch" | "--cursor" | "--limit" | "--as-of") => {
                let (name, value) = match flag.split_once('=') {
                    Some(pair) => pair,
                    None => {
                        i += 1;
                        let value = *rest.get(i).ok_or("missing log show option value")?;
                        if value.starts_with("--") { return Err("missing log show option value"); }
                        (flag, value)
                    }
                };
                let key = name[2..].replace('-', "_");
                if value.trim().is_empty() || value.chars().any(char::is_control) || args.contains_key(&key) {
                    return Err("log show requires a single nonempty value per option");
                }
                let parsed = match name {
                    "--limit" => JsonValue::unsigned(value.parse().map_err(|_| "invalid --limit")?),
                    "--cursor" if value.len() > 16 * 1024 => return Err("log show cursor exceeds its size limit"),
                    "--as-of" if !canonical_anchor_id(value) => return Err("--as-of requires a canonical anchor ID"),
                    _ => JsonValue::string(value),
                };
                args.insert(key, parsed);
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
            "--byte-offset" if verb == "survey.raw.get" && i + 1 < rest.len() => {
                let offset: u64 = rest[i + 1].parse().map_err(|_| "invalid --byte-offset")?;
                if args.insert("byte_offset".into(), JsonValue::unsigned(offset)).is_some() {
                    return Err("supply --byte-offset once");
                }
                i += 2;
            }
            "--limit" if i + 1 < rest.len() => {
                let n: u64 = rest[i + 1].parse().map_err(|_| "invalid --limit")?;
                if verb == "ratebase.screen" && args.contains_key("limit") {
                    return Err("supply --limit once");
                }
                if verb == "survey.raw.get" && (!(1..=262144).contains(&n) || args.contains_key("limit")) {
                    return Err("supply one --limit between 1 and 262144 bytes");
                }
                args.insert("limit".into(), JsonValue::unsigned(n));
                i += 2;
            }
            "--cursor" if i + 1 < rest.len() => {
                if verb == "ratebase.screen" && (args.contains_key("cursor") || rest[i + 1].is_empty()) {
                    return Err("supply one nonempty --cursor");
                }
                args.insert("cursor".into(), JsonValue::string(rest[i + 1]));
                i += 2;
            }
            "--quarantine-torn-tail" => {
                args.insert("quarantine_torn_tail".into(), JsonValue::Bool(true));
                i += 1;
            }
            "--rebuild-projections" => {
                args.insert("rebuild_projections".into(), JsonValue::Bool(true));
                i += 1;
            }
            flag if recovery && (flag.starts_with("--verify-rebuild=") || flag.starts_with("--include-blinding-vault=")) => {
                let (name, value) = flag.split_once('=').ok_or("missing recovery flag value")?;
                let enabled = value.parse::<bool>().map_err(|_| "recovery flag must be true or false")?;
                args.insert(name[2..].replace('-', "_"), JsonValue::Bool(enabled));
                i += 1;
            }
            "--verify-rebuild" => {
                args.insert("verify_rebuild".into(), JsonValue::Bool(true));
                i += 1;
            }
            flag @ ("--from-unit" | "--from" | "--to-unit" | "--to" | "--value" | "--from-basis" | "--to-basis")
                if verb == "units.conversion.run" =>
            {
                let value = rest.get(i + 1).filter(|s| !s.trim().is_empty() && !s.starts_with("--"))
                    .ok_or("missing unit conversion argument")?;
                let key = flag[2..].trim_end_matches("-unit").replace('-', "_");
                if args.insert(key, JsonValue::string(*value)).is_some() {
                    return Err("supply each conversion argument once, including aliases");
                }
                i += 2;
            }
            flag @ ("--same-base" | "--ideal") if verb == "units.conversion.run" => {
                if args.insert(flag[2..].replace('-', "_"), JsonValue::Bool(true)).is_some() {
                    return Err("supply each conversion flag once");
                }
                i += 1;
            }
            flag @ ("--kind" | "--basis" | "--tariff") if verb == "units.basis.list" => {
                let value = rest.get(i + 1).filter(|s| !s.trim().is_empty() && !s.starts_with("--"))
                    .ok_or("missing basis filter")?;
                if args.insert(flag[2..].into(), JsonValue::string(*value)).is_some() {
                    return Err("supply each basis filter once");
                }
                i += 2;
            }
            "--registered" if verb == "units.basis.list" => {
                if args.insert("registered".into(), JsonValue::Bool(true)).is_some() {
                    return Err("supply --registered once");
                }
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
                if verb == "ratebase.screen" && args.contains_key("company_id") {
                    return Err("supply --cid or --company-id once");
                }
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
                insert_json_arg(&mut args, "rows", rest[i + 1], false, true, "duplicate or conflicting --rows-json / --rows-file", "invalid JSON for --rows-json", "--rows-json must be a JSON array")?;
                i += 2;
            }
            "--rows-file" if i + 1 < rest.len() => {
                insert_json_arg(&mut args, "rows", rest[i + 1], true, true, "duplicate or conflicting --rows-json / --rows-file", "invalid JSON in --rows-file", "--rows-file must contain a JSON array")?;
                i += 2;
            }
            "--basis-rows-file" if i + 1 < rest.len() => {
                insert_json_arg(&mut args, "basis_rows", rest[i + 1], true, true, "duplicate --basis-rows-file", "invalid JSON in --basis-rows-file", "--basis-rows-file must contain a JSON array")?;
                i += 2;
            }
            "--policies-json" if i + 1 < rest.len() => {
                insert_json_arg(&mut args, "policies", rest[i + 1], false, true, "duplicate or conflicting --policies-json / --policies-file", "invalid JSON for --policies-json", "--policies-json must be a JSON array")?;
                i += 2;
            }
            "--policies-file" if i + 1 < rest.len() => {
                insert_json_arg(&mut args, "policies", rest[i + 1], true, true, "duplicate or conflicting --policies-json / --policies-file", "invalid JSON in --policies-file", "--policies-file must contain a JSON array")?;
                i += 2;
            }
            "--items-json" if i + 1 < rest.len() => {
                insert_json_arg(&mut args, "items", rest[i + 1], false, true, "duplicate or conflicting --items-json / --items-file", "invalid JSON for --items-json", "--items-json must be a JSON array")?;
                i += 2;
            }
            "--items-file" if i + 1 < rest.len() => {
                insert_json_arg(&mut args, "items", rest[i + 1], true, true, "duplicate or conflicting --items-json / --items-file", "invalid JSON in --items-file", "--items-file must contain a JSON array")?;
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
            option if verb == "forecast.resolve" && (option == "--from-source" || option.starts_with("--from-source=")) => {
                let value = match option.split_once('=').map(|(_, value)| value) {
                    None | Some("true") => true,
                    Some("false") => false,
                    _ => return Err("from-source must be true or false"),
                };
                if args.insert("from_source".into(), JsonValue::Bool(value)).is_some() {
                    return Err("from-source must be supplied once");
                }
                i += 1;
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
            "--strict-receipt" => {
                args.insert("strict_receipt".into(), JsonValue::Bool(true));
                i += 1;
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
            "--compare-to" if verb == "alignment.xwalk.get" && i + 1 < rest.len() => {
                if !rest[i + 1].split_once(':').is_some_and(|(a, b)| !a.is_empty() && !b.is_empty()) {
                    return Err("--compare-to expects scheme:value");
                }
                args.insert("compare_to".into(), JsonValue::string(rest[i + 1]));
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
            "--left-name" if i + 1 < rest.len() => {
                args.insert("left_name".into(), JsonValue::string(rest[i + 1]));
                i += 2;
            }
            "--right-name" if i + 1 < rest.len() => {
                args.insert("right_name".into(), JsonValue::string(rest[i + 1]));
                i += 2;
            }
            "--left-scheme" if i + 1 < rest.len() => {
                args.insert("left_scheme".into(), JsonValue::string(rest[i + 1]));
                i += 2;
            }
            "--left-id" if i + 1 < rest.len() => {
                args.insert("left_id".into(), JsonValue::string(rest[i + 1]));
                i += 2;
            }
            "--right-scheme" if i + 1 < rest.len() => {
                args.insert("right_scheme".into(), JsonValue::string(rest[i + 1]));
                i += 2;
            }
            "--require-admitted" => {
                args.insert("require_admitted".into(), JsonValue::Bool(true));
                i += 1;
            }
            "--utc-offset-seconds" if i + 1 < rest.len() => {
                let off: i32 = rest[i + 1].parse().map_err(|_| "invalid --utc-offset-seconds")?;
                args.insert("utc_offset_seconds".into(), JsonValue::Number(off.to_string()));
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
                if verb == "ratebase.screen" && args.contains_key("as_of") {
                    return Err("supply --as-of once");
                }
                if verb == "forecast.real_lane.evaluate" &&
                    (args.contains_key("as_of") || !canonical_anchor_id(rest[i + 1])) {
                    return Err("real-lane evaluation requires a single canonical --as-of anchor");
                }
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
                if verb == "ratebase.screen" && args.contains_key("vintage") {
                    return Err("supply one vintage");
                }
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
            "--cwip-cents" if i + 1 < rest.len() => {
                args.insert("cwip_cents".into(), JsonValue::string(rest[i + 1]));
                i += 2;
            }
            "--recipe" if i + 1 < rest.len() => {
                if verb == "ratebase.screen" && args.contains_key("recipe") {
                    return Err("supply --recipe once");
                }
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
                if verb == "ratebase.screen" && args.contains_key("year") {
                    return Err("supply --year once");
                }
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
            "--milestone" if i + 1 < rest.len() => {
                args.insert("milestone".into(), JsonValue::string(rest[i + 1]));
                i += 2;
            }
            "--gate-id" if i + 1 < rest.len() => {
                args.insert("gate_id".into(), JsonValue::string(rest[i + 1]));
                i += 2;
            }
            "--stage"
                if verb == "survey.source.harvest"
                    && (i + 1 >= rest.len() || rest[i + 1].starts_with('-')) =>
            {
                args.insert("stage_plan".into(), JsonValue::Bool(true));
                i += 1;
            }
            "--stage" if i + 1 < rest.len() => {
                args.insert("stage".into(), JsonValue::string(rest[i + 1]));
                i += 2;
            }
            "--outcome" if i + 1 < rest.len() => {
                args.insert("outcome".into(), JsonValue::string(rest[i + 1]));
                i += 2;
            }
            "--claim-kind" if i + 1 < rest.len() => {
                args.insert("claim_kind".into(), JsonValue::string(rest[i + 1]));
                i += 2;
            }
            "--commit" if i + 1 < rest.len() => {
                args.insert("commit".into(), JsonValue::string(rest[i + 1]));
                i += 2;
            }
            "--profile" if i + 1 < rest.len() => {
                args.insert("profile".into(), JsonValue::string(rest[i + 1]));
                i += 2;
            }
            "--reason" if i + 1 < rest.len() => {
                args.insert("reason".into(), JsonValue::string(rest[i + 1]));
                i += 2;
            }
            "--cite" if i + 1 < rest.len() => {
                args.insert("cite".into(), JsonValue::string(rest[i + 1]));
                i += 2;
            }
            "--lift-stop" => {
                args.insert("lift_stop".into(), JsonValue::Bool(true));
                i += 1;
            }
            "--testlog-file" if verb == "gate.register" && i + 1 < rest.len() => {
                if args.contains_key("testlog") {
                    return Err("gate register accepts only one --testlog-file");
                }
                // Only the caller opens the path. The keyed request pins the
                // exact bytes even if the file is replaced before a retry.
                let bytes = read_bounded_regular_file(Path::new(rest[i + 1]), 64 * 1024)
                    .map_err(|_| "cannot read gate review log (maximum 64 KiB)")?;
                let log = String::from_utf8(bytes).map_err(|_| "expected UTF-8 FMT-TESTLOG-1")?;
                args.insert("testlog".into(), JsonValue::string(log));
                i += 2;
            }
            "--log-digest" if i + 1 < rest.len() => {
                args.insert("log_digest".into(), JsonValue::string(rest[i + 1]));
                i += 2;
            }
            "--trace-digest" if i + 1 < rest.len() => {
                args.insert("trace_digest".into(), JsonValue::string(rest[i + 1]));
                i += 2;
            }
            "--catalogue-plan-digest" if i + 1 < rest.len() => {
                args.insert("catalogue_plan_digest".into(), JsonValue::string(rest[i + 1]));
                i += 2;
            }
            "--cited-prerequisites" if i + 1 < rest.len() => {
                args.insert("cited_prerequisites".into(), JsonValue::string(rest[i + 1]));
                i += 2;
            }
            "--measured-denominators" if i + 1 < rest.len() => {
                let n: u64 = rest[i + 1].parse().map_err(|_| "invalid --measured-denominators")?;
                args.insert("measured_denominators".into(), JsonValue::unsigned(n));
                i += 2;
            }
            "--latest" => return Err("--latest is only valid for anchor show"),
            "--anchor" | "--cut" if i + 1 < rest.len() => {
                args.insert("anchor".into(), JsonValue::string(rest[i + 1]));
                i += 2;
            }
            "--from-record" if i + 1 < rest.len() => {
                args.insert("from_record".into(), JsonValue::string(rest[i + 1]));
                i += 2;
            }
            "--expected-digest" if i + 1 < rest.len() => {
                args.insert("expected_digest".into(), JsonValue::string(rest[i + 1]));
                i += 2;
            }
            "--live" => {
                args.insert("live".into(), JsonValue::Bool(true));
                i += 1;
            }
            "--reader" if i + 1 < rest.len() => {
                args.insert("reader".into(), JsonValue::string(rest[i + 1]));
                i += 2;
            }
            "--match" if i + 1 < rest.len() => {
                args.insert("match".into(), JsonValue::string(rest[i + 1]));
                i += 2;
            }
            "--source-key" if i + 1 < rest.len() => {
                args.insert("source_key".into(), JsonValue::string(rest[i + 1]));
                i += 2;
            }
            flag @ ("--tag" | "--family" | "--feeds" | "--licence" | "--access") if verb == "survey.source.list" => {
                let key = &flag[2..];
                let value = rest.get(i + 1).copied().filter(|s| {
                    !s.is_empty() && !s.starts_with("--") && s.trim() == *s && !s.chars().any(char::is_control)
                }).ok_or("survey source list requires a value after each filter")?;
                if args.insert(key.into(), JsonValue::string(value)).is_some() {
                    return Err("supply each source filter only once");
                }
                i += 2;
            }
            "--tag" if i + 1 < rest.len() => {
                args.insert("tag".into(), JsonValue::string(rest[i + 1]));
                i += 2;
            }
            "--param" if i + 1 < rest.len() => {
                let Some((k, v)) = rest[i + 1].split_once('=') else {
                    return Err("--param must have form key=value");
                };
                if k.trim().is_empty() {
                    return Err("--param key must not be empty");
                }
                let map = match args.entry("params".into()).or_insert_with(|| JsonValue::Object(BTreeMap::new())) {
                    JsonValue::Object(m) => m,
                    _ => return Err("conflicting --param argument"),
                };
                map.insert(k.trim().to_owned(), JsonValue::string(v));
                i += 2;
            }
            "--endpoint" if i + 1 < rest.len() => {
                args.insert("endpoint".into(), JsonValue::string(rest[i + 1]));
                i += 2;
            }
            "--feed" if i + 1 < rest.len() => {
                args.insert("feed".into(), JsonValue::string(rest[i + 1]));
                i += 2;
            }
            "--host-class" if i + 1 < rest.len() => {
                args.insert("host_class".into(), JsonValue::string(rest[i + 1]));
                i += 2;
            }
            "--terms-resolved" => {
                args.insert("terms_resolved".into(), JsonValue::Bool(true));
                i += 1;
            }
            "--stage-plan" => {
                args.insert("stage_plan".into(), JsonValue::Bool(true));
                i += 1;
            }
            "--requires-api-key" => {
                args.insert("requires_api_key".into(), JsonValue::Bool(true));
                i += 1;
            }
            "--pending" => {
                args.insert("pending".into(), JsonValue::Bool(true));
                i += 1;
            }
            "--ka-id" if i + 1 < rest.len() => {
                args.insert("ka_id".into(), JsonValue::string(rest[i + 1]));
                i += 2;
            }
            "--open-id" if i + 1 < rest.len() => {
                args.insert("open_id".into(), JsonValue::string(rest[i + 1]));
                i += 2;
            }
            "--world" if i + 1 < rest.len() => {
                args.insert("world".into(), JsonValue::string(rest[i + 1]));
                i += 2;
            }
            "--due-label" if i + 1 < rest.len() => {
                args.insert("due_label".into(), JsonValue::string(rest[i + 1]));
                i += 2;
            }
            "--request-id" if i + 1 < rest.len() => {
                args.insert("request_id".into(), JsonValue::string(rest[i + 1]));
                i += 2;
            }
            "--release" if i + 1 < rest.len() => {
                args.insert("release".into(), JsonValue::string(rest[i + 1]));
                i += 2;
            }
            "--class" if i + 1 < rest.len() => {
                args.insert("class".into(), JsonValue::string(rest[i + 1]));
                i += 2;
            }
            "--destination" if i + 1 < rest.len() => {
                args.insert("destination".into(), JsonValue::string(rest[i + 1]));
                i += 2;
            }
            "--destination-domain" if i + 1 < rest.len() => {
                args.insert("destination_domain".into(), JsonValue::string(rest[i + 1]));
                i += 2;
            }
            "--source-dir" if i + 1 < rest.len() => {
                args.insert("source_dir".into(), JsonValue::string(rest[i + 1]));
                i += 2;
            }
            "--target" if i + 1 < rest.len() => {
                args.insert("target".into(), JsonValue::string(rest[i + 1]));
                i += 2;
            }
            "--erb-id" if i + 1 < rest.len() => {
                args.insert("erb_id".into(), JsonValue::string(rest[i + 1]));
                i += 2;
            }
            "--include-blinding-vault" => {
                args.insert("include_blinding_vault".into(), JsonValue::Bool(true));
                i += 1;
            }
            "--locator" if i + 1 < rest.len() => {
                args.insert("locator".into(), JsonValue::string(rest[i + 1]));
                i += 2;
            }
            "--raw-hex" if i + 1 < rest.len() => {
                args.insert("raw_hex".into(), JsonValue::string(rest[i + 1]));
                i += 2;
            }
            "--raw-text" if i + 1 < rest.len() => {
                args.insert("raw_text".into(), JsonValue::string(rest[i + 1]));
                i += 2;
            }
            "--robots-disallowed" => {
                args.insert("robots_disallowed".into(), JsonValue::Bool(true));
                i += 1;
            }
            "--slot-key" if i + 1 < rest.len() => {
                args.insert("slot_key".into(), JsonValue::string(rest[i + 1]));
                i += 2;
            }
            "--slot" if i + 1 < rest.len() => {
                args.insert("slot".into(), JsonValue::string(rest[i + 1]));
                i += 2;
            }
            "--slot-state" if i + 1 < rest.len() => {
                args.insert("slot_state".into(), JsonValue::string(rest[i + 1]));
                i += 2;
            }
            "--internal-name" if i + 1 < rest.len() => {
                args.insert("internal_name".into(), JsonValue::string(rest[i + 1]));
                i += 2;
            }
            "--internal-cid" if i + 1 < rest.len() => {
                let entry = args.entry("internal_cids".into()).or_insert_with(|| JsonValue::Array(Vec::new()));
                if let JsonValue::Array(arr) = entry { arr.push(JsonValue::string(rest[i + 1])); }
                i += 2;
            }
            "--decision-class" if i + 1 < rest.len() => {
                args.insert("decision_class".into(), JsonValue::string(rest[i + 1]));
                i += 2;
            }
            "--attached-open" if i + 1 < rest.len() => {
                let entry = args.entry("attached_opens".into()).or_insert_with(|| JsonValue::Array(Vec::new()));
                if let JsonValue::Array(arr) = entry { arr.push(JsonValue::string(rest[i + 1])); }
                i += 2;
            }
            "--evidence-json" if i + 1 < rest.len() => {
                args.insert("evidence_json".into(), JsonValue::string(rest[i + 1]));
                i += 2;
            }
            "--version" if i + 1 < rest.len() => {
                args.insert("version".into(), JsonValue::string(rest[i + 1]));
                i += 2;
            }
            "--notes" if i + 1 < rest.len() => {
                if matches!(args.get("notes"), Some(JsonValue::Array(_))) {
                    return Err("duplicate or conflicting --notes / --notes-json");
                }
                args.insert("notes".into(), JsonValue::string(rest[i + 1]));
                i += 2;
            }
            "--bcv-id" | "--bd059-bcv-id" if i + 1 < rest.len() => {
                args.insert("bd059_bcv_id".into(), JsonValue::string(rest[i + 1]));
                i += 2;
            }
            "--witness-digest" if i + 1 < rest.len() => {
                args.insert("witness_digest".into(), JsonValue::string(rest[i + 1]));
                i += 2;
            }
            "--includes-bd059-witness" => {
                args.insert("includes_bd059_witness".into(), JsonValue::Bool(true));
                i += 1;
            }
            "--observed-min-quarter-bps" if i + 1 < rest.len() => {
                args.insert("observed_min_quarter_bps".into(), JsonValue::string(rest[i + 1]));
                i += 2;
            }
            "--b7-reference-min-bps" if i + 1 < rest.len() => {
                args.insert("b7_reference_min_bps".into(), JsonValue::string(rest[i + 1]));
                i += 2;
            }
            "--bound-slot-record-id" if i + 1 < rest.len() => {
                args.insert("bound_slot_record_id".into(), JsonValue::string(rest[i + 1]));
                i += 2;
            }
            "--bound-slot-version" if i + 1 < rest.len() => {
                args.insert("bound_slot_version".into(), JsonValue::string(rest[i + 1]));
                i += 2;
            }
            "--cut-anchor-id" if i + 1 < rest.len() => {
                args.insert("cut_anchor_id".into(), JsonValue::string(rest[i + 1]));
                i += 2;
            }
            "--candidate-commit" if i + 1 < rest.len() => {
                args.insert("candidate_commit".into(), JsonValue::string(rest[i + 1]));
                i += 2;
            }
            flag @ ("--date" | "--zone" | "--calendar" | "--cycle") if verb == "time.gasday.show" => {
                let value = rest.get(i + 1).filter(|w| !w.trim().is_empty() && !w.starts_with("--"))
                    .ok_or("missing gas-day selector")?;
                if args.insert(flag.trim_start_matches("--").into(), JsonValue::string(*value)).is_some() {
                    return Err("supply each gas-day selector once");
                }
                i += 2;
            }
            "--date" if i + 1 < rest.len() => {
                args.insert("date".into(), JsonValue::string(rest[i + 1]));
                i += 2;
            }
            "--zone" if i + 1 < rest.len() => {
                args.insert("zone".into(), JsonValue::string(rest[i + 1]));
                i += 2;
            }
            "--value" if i + 1 < rest.len() => {
                args.insert("value".into(), JsonValue::string(rest[i + 1]));
                i += 2;
            }
            "--venue" if i + 1 < rest.len() => {
                args.insert("venue".into(), JsonValue::string(rest[i + 1]));
                i += 2;
            }
            "--horizon" if i + 1 < rest.len() => {
                args.insert("horizon".into(), JsonValue::string(rest[i + 1]));
                i += 2;
            }
            "--as-effective" if i + 1 < rest.len() => {
                args.insert("as_effective".into(), JsonValue::string(rest[i + 1]));
                i += 2;
            }
            "--as-known" if i + 1 < rest.len() => {
                args.insert("as_known".into(), JsonValue::string(rest[i + 1]));
                i += 2;
            }
            "--party" if i + 1 < rest.len() => {
                args.insert("party".into(), JsonValue::string(rest[i + 1]));
                i += 2;
            }
            "--vintage-policy" if i + 1 < rest.len() => {
                args.insert("vintage_policy".into(), JsonValue::string(rest[i + 1]));
                i += 2;
            }
            "--vintages" if i + 1 < rest.len() => {
                args.insert("vintages".into(), JsonValue::string(rest[i + 1]));
                i += 2;
            }
            "--legal-fact" if i + 1 < rest.len() => {
                args.insert("legal_fact_id".into(), JsonValue::string(rest[i + 1]));
                i += 2;
            }
            "--gym" => {
                args.insert("gym".into(), JsonValue::Bool(true));
                i += 1;
            }
            "--sealed-law" => {
                args.insert("sealed_law".into(), JsonValue::Bool(true));
                i += 1;
            }
            "--accrual" | "--accrual-file" if verb == "legal.exposure.show" && i + 1 < rest.len() => {
                insert_json_arg(&mut args, "accrual", rest[i + 1], rest[i] == "--accrual-file", false,
                    "supply one accrual schedule", "invalid accrual JSON", "expected an accrual object")?;
                i += 2;
            }
            "--reserve-usd" if verb == "legal.exposure.show" && i + 1 < rest.len() => {
                args.insert("reserve_usd".into(), JsonValue::string(rest[i + 1]));
                i += 2;
            }
            "--calendar-json" if i + 1 < rest.len() => {
                args.insert("calendar_json".into(), JsonValue::string(rest[i + 1]));
                i += 2;
            }
            "--calendar-file" if i + 1 < rest.len() => {
                let bytes = read_bounded_regular_file(Path::new(rest[i + 1]), json::MAX_BYTES)
                    .map_err(|_| "cannot safely read regular bounded --calendar-file")?;
                let txt = String::from_utf8(bytes)
                    .map_err(|_| "--calendar-file must be valid UTF-8")?;
                args.insert("calendar_json".into(), JsonValue::string(txt));
                i += 2;
            }
            // Wave-13: complete daemon parity flags (clocks, decoded filing ingest, screens, GATE-RB-05,
            // real_lane, position_event, replay.verify, business calendar, decision header, forecast correction).
            "--cards-json" if i + 1 < rest.len() => {
                insert_json_arg(&mut args, "cards", rest[i + 1], false, true, "duplicate or conflicting --cards-json / --cards-file", "invalid JSON for --cards-json", "--cards-json must be a JSON array")?;
                i += 2;
            }
            "--cards-file" if i + 1 < rest.len() => {
                insert_json_arg(&mut args, "cards", rest[i + 1], true, true, "duplicate or conflicting --cards-json / --cards-file", "invalid JSON in --cards-file", "--cards-file must contain a JSON array")?;
                i += 2;
            }
            "--exclusions-json" if i + 1 < rest.len() => {
                insert_json_arg(&mut args, "exclusions", rest[i + 1], false, true, "duplicate or conflicting --exclusions-json / --exclusions-file", "invalid JSON for --exclusions-json", "--exclusions-json must be a JSON array")?;
                i += 2;
            }
            "--exclusions-file" if i + 1 < rest.len() => {
                insert_json_arg(&mut args, "exclusions", rest[i + 1], true, true, "duplicate or conflicting --exclusions-json / --exclusions-file", "invalid JSON in --exclusions-file", "--exclusions-file must contain a JSON array")?;
                i += 2;
            }
            "--baseline-json" if i + 1 < rest.len() => {
                insert_json_arg(&mut args, "baseline", rest[i + 1], false, false, "duplicate or conflicting --baseline-json / --baseline-file", "invalid JSON for --baseline-json", "--baseline-json must be a JSON object")?;
                i += 2;
            }
            "--baseline-file" if i + 1 < rest.len() => {
                insert_json_arg(&mut args, "baseline", rest[i + 1], true, false, "duplicate or conflicting --baseline-json / --baseline-file", "invalid JSON in --baseline-file", "--baseline-file must contain a JSON object")?;
                i += 2;
            }
            "--registration-ids-json" if verb == "forecast.real_lane.evaluate" && i + 1 < rest.len() => {
                insert_json_arg(&mut args, "registration_ids", rest[i + 1], false, true,
                    "duplicate --registration-ids-json", "invalid JSON for --registration-ids-json",
                    "--registration-ids-json must be a JSON array")?;
                i += 2;
            }
            "--schedules-json" if i + 1 < rest.len() => {
                insert_json_arg(&mut args, "schedules", rest[i + 1], false, true, "duplicate or conflicting --schedules-json / --schedules-file", "invalid JSON for --schedules-json", "--schedules-json must be a JSON array")?;
                i += 2;
            }
            "--schedules-file" if i + 1 < rest.len() => {
                insert_json_arg(&mut args, "schedules", rest[i + 1], true, true, "duplicate or conflicting --schedules-json / --schedules-file", "invalid JSON in --schedules-file", "--schedules-file must contain a JSON array")?;
                i += 2;
            }
            "--business-calendar-json" if i + 1 < rest.len() => {
                insert_json_arg(&mut args, "business_calendar", rest[i + 1], false, false, "duplicate or conflicting --business-calendar-json / --business-calendar-file", "invalid JSON for --business-calendar-json", "--business-calendar-json must be a JSON object")?;
                i += 2;
            }
            "--business-calendar-file" if i + 1 < rest.len() => {
                insert_json_arg(&mut args, "business_calendar", rest[i + 1], true, false, "duplicate or conflicting --business-calendar-json / --business-calendar-file", "invalid JSON in --business-calendar-file", "--business-calendar-file must contain a JSON object")?;
                i += 2;
            }
            "--decision-header-json" if i + 1 < rest.len() => {
                insert_json_arg(&mut args, "decision_header", rest[i + 1], false, false, "duplicate or conflicting --decision-header-json / --decision-header-file", "invalid JSON for --decision-header-json", "--decision-header-json must be a JSON object")?;
                i += 2;
            }
            "--decision-header-file" if i + 1 < rest.len() => {
                insert_json_arg(&mut args, "decision_header", rest[i + 1], true, false, "duplicate or conflicting --decision-header-json / --decision-header-file", "invalid JSON in --decision-header-file", "--decision-header-file must contain a JSON object")?;
                i += 2;
            }
            "--raw-xml-file" if i + 1 < rest.len() => {
                if args.contains_key("raw_xml") { return Err("duplicate or conflicting --raw-xml / --raw-xml-file"); }
                let bytes = read_bounded_regular_file(Path::new(rest[i + 1]), json::MAX_BYTES).map_err(|_| "cannot safely read regular bounded --raw-xml-file")?;
                let txt = String::from_utf8(bytes).map_err(|_| "--raw-xml-file must be valid UTF-8")?;
                args.insert("raw_xml".into(), JsonValue::string(txt));
                i += 2;
            }
            "--raw-json-file" if i + 1 < rest.len() => {
                if args.contains_key("raw_json") { return Err("duplicate or conflicting --raw-json / --raw-json-file"); }
                let bytes = read_bounded_regular_file(Path::new(rest[i + 1]), json::MAX_BYTES).map_err(|_| "cannot safely read regular bounded --raw-json-file")?;
                let txt = String::from_utf8(bytes).map_err(|_| "--raw-json-file must be valid UTF-8")?;
                args.insert("raw_json".into(), JsonValue::string(txt));
                i += 2;
            }
            "--source-digest" if i + 1 < rest.len() => {
                push_string_array_arg(&mut args, "source_digests", rest[i + 1]);
                i += 2;
            }
            "--required-right" if i + 1 < rest.len() => {
                push_string_array_arg(&mut args, "required_rights", rest[i + 1]);
                i += 2;
            }
            "--closure-forbidden" if i + 1 < rest.len() => {
                if closure_forbidden_from_json {
                    return Err("duplicate or conflicting --closure-forbidden option");
                }
                push_string_array_arg(&mut args, "closure_forbidden", rest[i + 1]);
                i += 2;
            }
            "--closure-forbidden-json" if i + 1 < rest.len() => {
                insert_json_arg(
                    &mut args,
                    "closure_forbidden",
                    rest[i + 1],
                    false,
                    true,
                    "duplicate or conflicting --closure-forbidden option",
                    "invalid JSON in --closure-forbidden-json",
                    "--closure-forbidden-json must be a JSON array",
                )?;
                closure_forbidden_from_json = true;
                i += 2;
            }
            "--admitted-m0-input" if i + 1 < rest.len() => {
                push_string_array_arg(&mut args, "admitted_m0_inputs", rest[i + 1]);
                i += 2;
            }
            "--input-digest" if i + 1 < rest.len() => {
                push_string_array_arg(&mut args, "input_digests", rest[i + 1]);
                i += 2;
            }
            flag @ ("--closure-count" | "--revenue-year" | "--cos-year" | "--revision" | "--compare-revision" | "--feed-month") if i + 1 < rest.len() => {
                if flag == "--feed-month" && args.contains_key("feed_month") {
                    return Err("duplicate --feed-month");
                }
                let n: u64 = rest[i + 1].parse().map_err(|_| "invalid unsigned integer flag")?;
                let key = flag.trim_start_matches("--").replace('-', "_");
                args.insert(key, JsonValue::unsigned(n));
                i += 2;
            }
            flag @ ("--publication-unix-secs" | "--retrieved-at-unix-secs" | "--last-complete-year" | "--feed-year") if i + 1 < rest.len() => {
                let n: i64 = rest[i + 1].parse().map_err(|_| "invalid signed integer flag")?;
                let key = flag.trim_start_matches("--").replace('-', "_");
                if matches!(flag, "--retrieved-at-unix-secs" | "--feed-year") && args.contains_key(&key) {
                    return Err("duplicate capture time or feed year");
                }
                args.insert(key, JsonValue::Number(n.to_string()));
                i += 2;
            }
            flag @ ("--freshness-required" | "--attach-d-plus-3" | "--include-nonotice" | "--require-measured" | "--require-resolved" | "--decision-facing" | "--require-basis-join" | "--closure-passed" | "--enforce-m0-ingested-inputs" | "--only-eligible-downloads" | "--reject-quarantined" | "--link-check" | "--tainted") => {
                let key = flag.trim_start_matches("--").replace('-', "_");
                if i + 1 < rest.len() && matches!(rest[i + 1], "true" | "false") {
                    args.insert(key, JsonValue::Bool(rest[i + 1] == "true"));
                    i += 2;
                } else {
                    args.insert(key, JsonValue::Bool(true));
                    i += 1;
                }
            }
            flag @ (
                "--record-kind" | "--tariff-id" | "--pipeline-id" | "--section-id" | "--body" | "--family"
                | "--effective-utc-ns" | "--raw-xbrl" | "--raw-xml" | "--raw-json" | "--dbf-hex"
                | "--fpt-hex" | "--series-id" | "--part" | "--edition" | "--expected-sha256"
                | "--last-verified-date" | "--cadence-days" | "--row-id" | "--cycle" | "--gas-day"
                | "--nonotice-published-unix" | "--nonotice-available-unix" | "--published-at-unix"
                | "--quantity-class" | "--evidence-digest" | "--prev-ceiling-hundredths-cent"
                | "--ppi-prev-scaled" | "--ppi-prev2-scaled"
                | "--line1-cents" | "--line2-cents" | "--line3-cents" | "--line4-cents"
                | "--line7c-cents" | "--line8-cents" | "--line9-cents"
                | "--working-capital-cents" | "--reg-assets-cents" | "--reg-liabilities-cents"
                | "--revenue-currency" | "--cos-currency"
                | "--snapshot-locator" | "--snapshot-vintage" | "--cohort-digest"
                | "--filing-cohort-digest" | "--registry-digest"
                | "--event-id" | "--as-of-unix" | "--coverage-system" | "--event-key" | "--right-id"
                | "--system-key" | "--index-year-start" | "--route-kind" | "--route-ref"
                | "--elibrary-accession" | "--source-selection-rule" | "--event-date"
                | "--legal-fact-id" | "--legal-fact-digest" | "--legal-status"
                | "--available-at-unix-secs" | "--search-record-digest"
                | "--expected-projection-digest" | "--correct-disposition" | "--correction-reason"
                | "--payload" | "--mapping-id" | "--policy-id" | "--cut-unix-secs"
                | "--evaluated-at-unix-secs" | "--purpose" | "--movement-id" | "--rollover-id"
                | "--rules-id" | "--audience" | "--pipeline-label" | "--line10-revenue-cents"
                | "--line11-barrels" | "--line12-barrel-miles" | "--pages-600-barrels"
                | "--pages-601-barrel-miles" | "--cer-annual-barrels" | "--concept-map-toml"
                | "--expected-concept-map-sha256" | "--raw-csv" | "--raw-rss" | "--terms-digest"
                | "--cohort-id" | "--feed-scope" | "--form-filter" | "--staged-rss-sha256" | "--staged-xbrl-sha256"
                | "--pipeline" | "--point" | "--direction" | "--trade-type"
                | "--commodity" | "--product" | "--start-date" | "--end-date"
                | "--fixed-heat-gj-per-1000m3"
                | "--screen-purpose" | "--history-id" | "--link-id"
                | "--valid-at-unix-secs" | "--join-floor"
                | "--workpaper-id" | "--oracle-id"
                | "--census-id" | "--panel-id" | "--manifest-id" | "--workbook-hex"
                | "--rm26-report-json" | "--crosswalk-json"
                | "--before-cas" | "--after-cas" | "--before-xml" | "--after-xml"
                | "--legal-fact-ref"
                | "--concept-or-line" | "--period-key" | "--from-vintage" | "--to-vintage"
                | "--read-mode" | "--policy" | "--force-vintage" | "--explicit-historical-vintage"
                | "--expected-reparse-digest" | "--raw-id"
            ) if i + 1 < rest.len() => {
                let key = flag.trim_start_matches("--").replace('-', "_");
                if matches!(key.as_str(), "staged_rss_sha256" | "staged_xbrl_sha256" | "feed_scope" | "form_filter" | "expected_sha256" | "record_kind") && args.contains_key(&key) {
                    return Err("duplicate source or feed option");
                }
                if matches!(key.as_str(), "raw_xml" | "raw_json" | "raw_xbrl" | "raw_csv" | "raw_rss" | "dbf_hex" | "payload" | "concept_map_toml" | "before_xml" | "after_xml") && args.contains_key(&key) {
                    return Err("duplicate or conflicting raw payload option");
                }
                args.insert(key, JsonValue::string(rest[i + 1]));
                i += 2;
            }
            "--raw-dbf-file" if i + 1 < rest.len() => {
                if args.contains_key("dbf_hex") { return Err("duplicate or conflicting --dbf-hex / --raw-dbf-file"); }
                let bytes = read_bounded_regular_file(Path::new(rest[i + 1]), json::MAX_BYTES / 2).map_err(|_| "cannot safely read regular bounded --raw-dbf-file")?;
                let hex: String = bytes.iter().map(|b| format!("{b:02x}")).collect();
                args.insert("dbf_hex".into(), JsonValue::string(hex));
                i += 2;
            }
            "--schedule-map-file" if i + 1 < rest.len() => {
                insert_json_arg(&mut args, "schedule_map", rest[i + 1], true, false, "duplicate or conflicting --schedule-map-json / --schedule-map-file", "invalid JSON in --schedule-map-file", "--schedule-map-file must contain a JSON object")?;
                i += 2;
            }
            "--schedule-map-json" if i + 1 < rest.len() => {
                insert_json_arg(&mut args, "schedule_map", rest[i + 1], false, false, "duplicate or conflicting --schedule-map-json / --schedule-map-file", "invalid JSON in --schedule-map-json", "--schedule-map-json must be a JSON object")?;
                i += 2;
            }
            "--schema-headers-json" if i + 1 < rest.len() => {
                insert_json_arg(&mut args, "schema_headers", rest[i + 1], false, true, "duplicate --schema-headers-json", "invalid JSON in --schema-headers-json", "--schema-headers-json must be a JSON array")?;
                i += 2;
            }
            "--required-quantities-json" if i + 1 < rest.len() => {
                insert_json_arg(&mut args, "required_quantities", rest[i + 1], false, true, "duplicate --required-quantities-json", "invalid JSON in --required-quantities-json", "--required-quantities-json must be a JSON array")?;
                i += 2;
            }
            "--payload-file" if i + 1 < rest.len() => {
                insert_json_arg(&mut args, "payload", rest[i + 1], true, false, "duplicate or conflicting --payload / --payload-file", "invalid JSON in --payload-file", "--payload-file must contain a JSON object")?;
                i += 2;
            }
            "--disclosure-use-file" if i + 1 < rest.len() => {
                insert_json_arg(&mut args, "disclosure_use", rest[i + 1], true, false, "duplicate or conflicting --disclosure-use-json / --disclosure-use-file", "invalid JSON in --disclosure-use-file", "--disclosure-use-file must contain a JSON object")?;
                i += 2;
            }
            "--taxonomy-package-file" if i + 1 < rest.len() => {
                insert_json_arg(&mut args, "taxonomy_package", rest[i + 1], true, false, "duplicate or conflicting --taxonomy-package-json / --taxonomy-package-file", "invalid JSON in --taxonomy-package-file", "--taxonomy-package-file must contain a JSON object")?;
                i += 2;
            }
            "--cut-seq" if i + 1 < rest.len() => {
                let n: u64 = rest[i + 1].parse().map_err(|_| "invalid --cut-seq")?;
                args.insert("cut_seq".into(), JsonValue::unsigned(n));
                i += 2;
            }
            "--bundle-file" if i + 1 < rest.len() => {
                insert_json_arg(&mut args, "bundle", rest[i + 1], true, false, "duplicate or conflicting --bundle-json / --bundle-file", "invalid JSON in --bundle-file", "--bundle-file must contain a JSON object")?;
                i += 2;
            }
            "--facts-file" if i + 1 < rest.len() => {
                insert_json_arg(&mut args, "facts", rest[i + 1], true, true, "duplicate or conflicting --facts-json / --facts-file", "invalid JSON in --facts-file", "--facts-file must contain a JSON array")?;
                i += 2;
            }
            "--amendments-file" if i + 1 < rest.len() => {
                insert_json_arg(&mut args, "amendments", rest[i + 1], true, true, "duplicate or conflicting --amendments-json / --amendments-file", "invalid JSON in --amendments-file", "--amendments-file must contain a JSON array")?;
                i += 2;
            }
            "--request-file" if i + 1 < rest.len() => {
                insert_json_arg(&mut args, "request", rest[i + 1], true, false, "duplicate or conflicting --request-json / --request-file", "invalid JSON in --request-file", "--request-file must contain a JSON object")?;
                i += 2;
            }
            flag @ ("--raw-xbrl-file" | "--raw-csv-file" | "--raw-rss-file" | "--concept-map-toml-file" | "--before-xml-file" | "--after-xml-file") if i + 1 < rest.len() => {
                let key = flag.trim_start_matches("--").trim_end_matches("-file").replace('-', "_");
                if args.contains_key(&key) { return Err("duplicate or conflicting file/inline text option"); }
                let bytes = read_bounded_regular_file(Path::new(rest[i + 1]), json::MAX_BYTES).map_err(|_| "cannot safely read regular bounded input file")?;
                let txt = String::from_utf8(bytes).map_err(|_| "input file must be valid UTF-8")?;
                args.insert(key, JsonValue::string(txt));
                i += 2;
            }
            "--admission-context-file" if i + 1 < rest.len() => {
                insert_json_arg(&mut args, "admission_context", rest[i + 1], true, false, "duplicate or conflicting --admission-context-json / --admission-context-file", "invalid JSON in --admission-context-file", "--admission-context-file must contain a JSON object")?;
                i += 2;
            }
            "--bases-file" if i + 1 < rest.len() => {
                insert_json_arg(&mut args, "bases", rest[i + 1], true, true, "duplicate or conflicting --bases-json / --bases-file", "invalid JSON in --bases-file", "--bases-file must contain a JSON array")?;
                i += 2;
            }
            "--rm26-report-file" if i + 1 < rest.len() => {
                if args.contains_key("rm26_report_json") { return Err("duplicate or conflicting --rm26-report-json / --rm26-report-file"); }
                let bytes = read_bounded_regular_file(Path::new(rest[i + 1]), json::MAX_BYTES).map_err(|_| "cannot safely read regular bounded --rm26-report-file")?;
                let txt = String::from_utf8(bytes).map_err(|_| "--rm26-report-file must be valid UTF-8")?;
                args.insert("rm26_report_json".into(), JsonValue::string(txt));
                i += 2;
            }
            "--crosswalk-file" if i + 1 < rest.len() => {
                if args.contains_key("crosswalk_json") { return Err("duplicate or conflicting --crosswalk-json / --crosswalk-file"); }
                let bytes = read_bounded_regular_file(Path::new(rest[i + 1]), json::MAX_BYTES).map_err(|_| "cannot safely read regular bounded --crosswalk-file")?;
                let txt = String::from_utf8(bytes).map_err(|_| "--crosswalk-file must be valid UTF-8")?;
                args.insert("crosswalk_json".into(), JsonValue::string(txt));
                i += 2;
            }
            "--panel" => {
                args.insert("panel".into(), JsonValue::Bool(true));
                i += 1;
            }
            "--components-file" if i + 1 < rest.len() => {
                insert_json_arg(&mut args, "components", rest[i + 1], true, true, "duplicate or conflicting --components-json / --components-file", "invalid JSON in --components-file", "--components-file must contain a JSON array")?;
                i += 2;
            }
            "--record-identity-mismatch-as-edit-failure" => {
                args.insert("record_identity_mismatch_as_edit_failure".into(), JsonValue::Bool(true));
                i += 1;
            }
            flag @ (
                "--reconcile-movement-ids-json" | "--non-gaap-labels-json"
                | "--requested-flag-assertions-json" | "--notes-json" | "--disclosure-use-json"
                | "--plug-overrides-json" | "--expected-concepts-json" | "--expected-amounts-json"
                | "--pct-json" | "--ceiling-json" | "--taxonomy-package-json" | "--request-json"
                | "--components-json" | "--declared-atoms-json"
                | "--admission-context-json" | "--bases-json"
                | "--bundle-json" | "--facts-json" | "--amendments-json"
            ) if i + 1 < rest.len() => {
                let parsed = json::parse(rest[i + 1].as_bytes())
                    .map_err(|_| "invalid JSON in witness/stamp structured option")?;
                let key = flag.trim_start_matches("--").trim_end_matches("-json").replace('-', "_");
                let expect_obj = matches!(key.as_str(), "disclosure_use" | "plug_overrides" | "expected_concepts" | "expected_amounts" | "pct" | "ceiling" | "taxonomy_package" | "request" | "admission_context" | "bundle");
                let ok_shape = if expect_obj { matches!(parsed, JsonValue::Object(_)) } else { matches!(parsed, JsonValue::Array(_)) };
                if !ok_shape { return Err("unexpected JSON type for witness/stamp structured option"); }
                if args.insert(key, parsed).is_some() { return Err("duplicate witness/stamp structured option"); }
                i += 2;
            }
            tok if verb == "effect.check" && !tok.starts_with('-') && !args.contains_key("family") => {
                args.insert("family".into(), JsonValue::string(tok));
                i += 1;
            }
            tok if verb == "replay.verify" && !tok.starts_with('-') && !args.contains_key("anchor") => {
                args.insert("anchor".into(), JsonValue::string(tok));
                i += 1;
            }
            tok if verb == "time.gasday.show" && !tok.starts_with('-') && !args.contains_key("date") => {
                args.insert("date".into(), JsonValue::string(tok));
                i += 1;
            }
            tok if verb == "legal.exposure.show"
                && !tok.starts_with('-')
                && !args.contains_key("legal_fact_id") =>
            {
                args.insert("legal_fact_id".into(), JsonValue::string(tok));
                i += 1;
            }
            tok if matches!(verb, "explain.id" | "lane.show") && !tok.starts_with('-') && !args.contains_key("id") => {
                args.insert("id".into(), JsonValue::string(tok));
                i += 1;
            }
            tok if matches!(verb, "gate.show" | "gate.run")
                && !tok.starts_with('-')
                && !args.contains_key("gate_id") =>
            {
                args.insert("gate_id".into(), JsonValue::string(tok));
                i += 1;
            }
            tok if matches!(verb, "open.show" | "open.resolve")
                && !tok.starts_with('-')
                && !args.contains_key("open_id") =>
            {
                args.insert("open_id".into(), JsonValue::string(tok));
                i += 1;
            }
            tok if matches!(verb, "filing.get" | "survey.provenance.show") && !tok.starts_with('-') && !args.contains_key("fact_id") => {
                args.insert("fact_id".into(), JsonValue::string(tok));
                i += 1;
            }
            tok if verb == "survey.raw.get" && !tok.starts_with('-') && !args.contains_key("raw_id") => {
                args.insert("raw_id".into(), JsonValue::string(tok));
                i += 1;
            }
            tok if matches!(verb, "forecast.resolve" | "forecast.receipt.record")
                && !tok.starts_with('-')
                && !args.contains_key("registration_id") =>
            {
                args.insert("registration_id".into(), JsonValue::string(tok));
                i += 1;
            }
            tok if matches!(verb, "reg.show" | "reg.diff")
                && !tok.starts_with('-')
                && !args.contains_key("cite") =>
            {
                args.insert("cite".into(), JsonValue::string(tok));
                i += 1;
            }
            tok if matches!(verb, "survey.source.check" | "survey.source.show" | "survey.terms.show")
                && !tok.starts_with('-')
                && !args.contains_key("source_key") =>
            {
                args.insert("source_key".into(), JsonValue::string(tok));
                i += 1;
            }
            tok if matches!(verb, "replay.bundle.show" | "replay.bundle.verify")
                && !tok.starts_with('-')
                && !args.contains_key("erb_id") =>
            {
                args.insert("erb_id".into(), JsonValue::string(tok));
                i += 1;
            }
            tok if verb == "replay.restore.run"
                && !tok.starts_with('-')
                && !args.contains_key("digest") =>
            {
                args.insert("digest".into(), JsonValue::string(tok));
                i += 1;
            }
            _ => return Err("unknown or incomplete daemon option"),
        }
    }

    if verb == "log.show" && args.contains_key("batch")
        && (args.len() != 2 || !args.contains_key("context"))
    {
        return Err("log show --batch requires --context and excludes pagination");
    }

    // Validate FPLINE_PEER_UID lazily so explicit `--peer-uid` and strictly offline `anchor.show --public-snapshot` are not blocked.
    let offline_public_snapshot = verb == "anchor.show"
        && public_snapshot_path.as_deref().is_some_and(|p| !p.trim().is_empty())
        && socket_path.is_none()
        && credential_file.is_none();
    if xwalk && args.contains_key("compare_to")
        && (!args.contains_key("history_id") || !args.contains_key("scheme") || !args.contains_key("identifier")
            || args.contains_key("name") || args.contains_key("link_id"))
    {
        return Err("--compare-to requires two identifiers in one admitted history");
    }
    if xwalk && args.contains_key("link_id") && !args.contains_key("history_id") {
        return Err("--link-id requires --history-id");
    }
    if peer_uid.is_none() && !offline_public_snapshot {
        match std::env::var("FPLINE_PEER_UID") {
            Ok(s) => peer_uid = Some(parse_uid(&s, "invalid FPLINE_PEER_UID")?),
            Err(std::env::VarError::NotPresent) => {}
            Err(std::env::VarError::NotUnicode(_)) => return Err("invalid FPLINE_PEER_UID"),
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
        if peer_uid.is_none()
            && let Some(uid_val) = val.get("peer_uid")
            && !matches!(uid_val, JsonValue::Null)
        {
            match uid_val {
                JsonValue::Number(u) => {
                    peer_uid = Some(parse_uid(u, "invalid peer_uid in --credential-file")?);
                }
                _ => return Err("invalid peer_uid in --credential-file"),
            }
        }
        if socket_path.is_none()
            && let Some(s) = val.get("socket").and_then(JsonValue::as_str)
        {
            socket_path = Some(s.to_owned());
        }
    }

    if verb == "stack.verify" && !args.contains_key("expected_digest") {
        let snap = fpline_verbs::StackSnapshot::embedded()
            .map_err(|_| "invalid embedded stack lock")?;
        args.insert("expected_digest".into(), JsonValue::string(snap.digest()));
    }

    if verb == "replay.verify"
        && (!args
            .get("anchor")
            .and_then(JsonValue::as_str)
            .is_some_and(canonical_anchor_id)
            || args
                .keys()
                .any(|k| !matches!(k.as_str(), "anchor" | "expected_projection_digest"))
            || idempotency_key.is_some())
    {
        return Err(
            "replay verify requires canonical --anchor and takes no idempotency key",
        );
    }

    if verb == "units.conversion.run" {
        let named = args.contains_key("from_basis");
        if named != args.contains_key("to_basis") || (!named && args.contains_key("ideal"))
            || (named && args.contains_key("same_base"))
        {
            return Err("pair --from-basis and --to-basis for registered conversions, including --ideal. Omit --same-base with named bases");
        }
    }
    let ingests = |kind: &str| verb == "filing.ingest" && args.get("record_kind").and_then(JsonValue::as_str) == Some(kind);
    if args.contains_key("staged_rss_sha256")
        && (!ingests("ecollection_rss") || args.contains_key("raw_rss") || idempotency_key.is_none()
            || !args.contains_key("retrieved_at_unix_secs"))
    {
        return Err("--staged-rss-sha256 requires filing ingest --record-kind ecollection_rss --key and --retrieved-at-unix-secs without inline RSS");
    }
    if args.contains_key("staged_xbrl_sha256")
        && (!ingests("xbrl_instance") || args.contains_key("raw_xbrl") || idempotency_key.is_none())
    {
        return Err("--staged-xbrl-sha256 requires filing ingest --record-kind xbrl_instance and --key without an inline filing");
    }
    for staged in ["staged_rss_sha256", "staged_xbrl_sha256"].iter().filter_map(|key| args.get(*key)) {
        if !staged.as_str().is_some_and(|h| h.len() == 64 && h.bytes().any(|b| b != b'0')
            && h.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))) {
            return Err("expected a nonzero lowercase 64-digit SHA-256");
        }
    }
    let feed = verb == "ratebase.screen" && matches!(args.get("recipe").and_then(JsonValue::as_str),
        Some("ecollection_feed" | "ecollection-feed"));
    let discovery = verb == "ratebase.screen" && args.get("recipe").and_then(JsonValue::as_str) == Some("pct_discovery");
    if matches!(verb, "ratebase.screen" | "ratebase.screen.register")
        && args.get("recipe").and_then(JsonValue::as_str) == Some("rev_cos_persistence")
        && (verb != "ratebase.screen" || idempotency_key.is_some()
            || args.keys().any(|k| !matches!(k.as_str(), "recipe" | "year" | "as_of" | "vintage" | "allow_older_cut")))
    {
        return Err("rev_cos_persistence is a read of the visible roster. Supply --year, --vintage latest-at-cut and optionally --as-of and --allow-older-cut");
    }
    if verb == "ratebase.screen" && args.contains_key("cursor") && !feed && !discovery {
        return Err("--cursor on ratebase screen requires --recipe ecollection_feed or pct_discovery");
    }
    if discovery && (args.contains_key("record_screen") || args.contains_key("row_offset")
        || args.get("limit").is_some_and(|v| !matches!(v, JsonValue::Number(n) if matches!(n.parse::<u64>(), Ok(1..=16))))) {
        return Err("PCT discovery is read-only and uses --cursor with --limit 1 through 16");
    }
    if feed && (args.contains_key("row_offset") || args.get("limit")
        .is_some_and(|v| !matches!(v, JsonValue::Number(n) if matches!(n.parse::<u64>(), Ok(1..=100))))) {
        return Err("eCollection uses --cursor and --limit 1 through 100");
    }
    let peer_uid = match peer_uid {
        Some(uid) => uid,
        None => fpline_runtime::current_euid()
            .map_err(|_| "failed to resolve kernel effective UID; pass --peer-uid")?,
    };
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
fn normalize_domain_options(verb: &str, words: &[&str], recovery: bool) -> Result<Vec<String>, &'static str> {
    let mut output = Vec::new();
    let mut words = words.iter().copied().peekable();
    while let Some(word) = words.next() {
        if recovery && matches!(word.split_once('=').map_or(word, |(name, _)| name),
            "--verify-rebuild" | "--include-blinding-vault")
        {
            output.push(word.to_owned());
            continue;
        }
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
            if matches!(name, "--allow-older-cut" | "--rank" | "--require-complete" | "--require-rules" | "--nowcast" | "--from-source") {
                output.push(word.to_owned());
            } else {
                output.push(name.to_owned()); output.push(value.to_owned());
            }
        } else {
            output.push(word.to_owned());
            if word.starts_with("--") && !matches!(word, "--quarantine-torn-tail" | "--aggregate"
                | "--allow-older-cut" | "--nowcast" | "--from-source" | "--owner" | "--rank" | "--record-screen"
                | "--require-complete" | "--require-rules" | "--strict-receipt" | "--panel"
                | "--require-basis-join" | "--only-eligible-downloads")
                && let Some(value) = words.next()
            {
                if recovery && value.starts_with("--") {
                    return Err("missing recovery option value");
                }
                output.push(value.to_owned());
            }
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
        "gym.agent.register" => &["fpline", "gym", "agent", "register"],
        "gym.agent.check" => &["fpline", "gym", "agent", "check"],
        "gym.budget.check" => &["fpline", "gym", "budget", "check"],
        "gym.receipt.show" => &["fpline", "gym", "receipt", "show"],
        "prover.fuel.show" => &["fpline", "prover", "fuel", "show"],
        "tariff.bill.prepare" => &["fpline", "tariff", "bill", "prepare"],
        "effect.list" => &["fpline", "effect", "list"],
        "effect.prepare" => &["fpline", "effect", "prepare"],
        "effect.reconcile" => &["fpline", "effect", "reconcile"],
        "effect.status" => &["fpline", "effect", "status"],
        "effect.withdraw" => &["fpline", "effect", "withdraw"],
        "tariff.bill.check" => &["fpline", "tariff", "bill", "check"],
        "tariff.true_up.prepare" => &["fpline", "tariff", "true-up", "prepare"],
        "tariff.true_up.check" => &["fpline", "tariff", "true-up", "check"],
        "prover.ppa.prepare" => &["fpline", "prover", "ppa", "prepare"],
        "prover.ppa.check" => &["fpline", "prover", "ppa", "check"],
        "prover.lauf_posterior.run" => &["fpline", "prover", "lauf-posterior", "run"],
        "tariff.capture.show" => &["fpline", "tariff", "capture", "show"],
        "batch.apportionment.show" => &["fpline", "batch", "apportionment", "show"],
        "batch.apportionment.prepare" => &["fpline", "batch", "apportionment", "prepare"],
        "batch.apportionment.check" => &["fpline", "batch", "apportionment", "check"],
        "batch.cycle.prepare" => &["fpline", "batch", "cycle", "prepare"],
        "batch.cycle.check" => &["fpline", "batch", "cycle", "check"],
        "batch.position.show" => &["fpline", "batch", "position", "show"],
        "batch.qbank.show" => &["fpline", "batch", "qbank", "show"],
        "batch.linefill.show" => &["fpline", "batch", "linefill", "show"],
        "linepack.solve.run" => &["fpline", "linepack", "solve", "run"],
        "linepack.whatif.run" => &["fpline", "linepack", "whatif", "run"],
        "linepack.inventory.get" => &["fpline", "linepack", "inventory", "get"],
        "linepack.capacity.run" => &["fpline", "linepack", "capacity", "run"],
        "linepack.surge.check" => &["fpline", "linepack", "surge", "check"],
        "linepack.contract.explain" => &["fpline", "linepack", "contract", "explain"],
        "books.book.list" => &["fpline", "books", "book", "list"],
        "books.slot.show" => &["fpline", "books", "slot", "show"],
        "books.slot.check" => &["fpline", "books", "slot", "check"],
        "books.trial_balance.show" => &["fpline", "books", "trial-balance", "show"],
        "books.trial_balance.explain" => &["fpline", "books", "trial-balance", "explain"],
        "books.close.status" => &["fpline", "books", "close", "status"],
        "books.metric.run" => &["fpline", "books", "metric", "run"],
        "books.metric_bridge.run" => &["fpline", "books", "metric-bridge", "run"],
        "filing.query" => &["fpline", "filing", "query"],
        "legal.show" => &["fpline", "legal", "show"],
        "firm.right.show" => &["fpline", "firm", "right", "show"],
        "firm.event.list" => &["fpline", "firm", "event", "list"],
        "firm.ladder.show" => &["fpline", "firm", "ladder", "show"],
        "oracle.verify" => &["fpline", "oracle", "verify"],
        "question.list" => &["fpline", "question", "list"],
        "question.show" => &["fpline", "question", "show"],
        "question.run" => &["fpline", "question", "run"],
        "survey.coverage.show" => &["fpline", "survey", "coverage", "show"],
        "survey.source.show" => &["fpline", "survey", "source", "show"],
        "survey.vintage.get" => &["fpline", "survey", "vintage", "get"],
        "ratebase.known_answer" => &["fpline", "ratebase", "known-answer", "run"],
        "forecast.show" => &["fpline", "forecast", "show"],
        "tariff.ceiling" => &["fpline", "tariff", "ceiling", "run"],
        _ => return Err("unsupported catalog read"),
    };
    let mut domain = route.iter().map(|word| (*word).to_owned()).collect::<Vec<_>>();
    let mut exports = BTreeMap::new();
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
        let name = match name {
            "--cid" if !matches!(verb, "firm.event.list" | "firm.ladder.show") => "--company-id",
            "--key" => "--idempotency-key",
            "--screen" if verb == "question.run" => "--screen-ref",
            "--cut" if verb == "survey.vintage.get" => "--anchor",
            name => name,
        };
        if matches!(name, "--aggregate" | "--allow-older-cut" | "--verify" | "--verify-receipt" | "--require-rules" | "--coverage" | "--awaiting-release" | "--station-detail" | "--history") && inline.is_none() {
            domain.push(name.into());
            continue;
        }
        let value = inline.or_else(|| tokens.next().filter(|next| !next.starts_with("--")))
            .ok_or("missing read option value")?;
        if matches!(verb, "gym.budget.check" | "gym.agent.check" | "gym.receipt.show") && name == "--idempotency-key" {
            return Err("gym checks and receipt reads take no idempotency key");
        }
        if matches!(verb, "effect.status" | "effect.list") && name == "--idempotency-key" {
            return Err("effect reads take no idempotency key");
        }
        if verb.starts_with("firm.") && name == "--idempotency-key" {
            return Err("firm reads take no idempotency key");
        }
        if (verb.ends_with(".prepare") || matches!(verb, "effect.withdraw" | "effect.reconcile" | "gym.agent.register")) && name == "--idempotency-key" {
            domain.push(format!("--key={value}"));
            transport.push(name.to_owned());
            transport.push(value.to_owned());
            continue;
        }
        if matches!(verb, "survey.coverage.show" | "survey.source.show") && name == "--idempotency-key" {
            return Err("this survey read takes no idempotency key");
        }
        let accepts_use = matches!(verb, "ratebase.known_answer" | "question.run");
        if accepts_use && matches!(name, "--disclosure-use" | "--disclosure-use-file")
            && !seen.insert("--disclosure-use")
        {
            return Err("duplicate disclosure use");
        }
        if verb == "tariff.ceiling" && freight_csv::OPTIONS.contains(&name) {
            if value.is_empty() || exports.insert(name, value).is_some() {
                return Err("empty or duplicate freight export option");
            }
        } else if verb == "tariff.ceiling" && matches!(name, "--invoice-batch" | "--invoice-batch-file") {
            if !seen.insert("--invoice-batch") { return Err("supply one invoice batch"); }
            let raw = if name == "--invoice-batch-file" {
                let bytes = read_bounded_regular_file(Path::new(value), json::MAX_BYTES)
                    .map_err(|_| "cannot safely read bounded regular invoice batch")?;
                String::from_utf8(bytes).map_err(|_| "expected UTF-8 invoice batch JSON")?
            } else { value.to_owned() };
            domain.push(format!("--invoice-batch={raw}"));
        } else if accepts_use && name == "--disclosure-use-file" {
            let bytes = read_bounded_regular_file(Path::new(value), json::MAX_BYTES)
                .map_err(|_| "cannot safely read regular bounded disclosure use file")?;
            let raw = String::from_utf8(bytes).map_err(|_| "expected UTF-8 disclosure use JSON")?;
            // Pass the bounded buffer directly to the same object parser as the inline form.
            domain.push("--disclosure-use".into());
            domain.push(raw);
        } else if (verb == "ratebase.known_answer" && matches!(name, "--id" | "--ka-id"))
            || (matches!(verb, "question.show" | "question.run") && name == "--question-id")
            || (verb == "survey.source.show" && name == "--source-key")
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
    if !exports.is_empty() {
        if seen.contains("--invoice-batch") {
            return Err("cannot mix freight CSVs with a JSON invoice batch");
        }
        let raw = freight_csv::load(&exports)?;
        domain.push(format!("--invoice-batch={raw}"));
    }
    if !positions.is_empty() {
        domain.push("--".into());
        domain.extend(positions.into_iter().map(str::to_owned));
    }
    let mut args = catalog.parse_cli(&domain).map_err(|_| "invalid catalog arguments")?.into_arguments();
    if verb == "books.slot.show" && args.contains_key("station_detail")
        && !(args.contains_key("outbox_at") && args.contains_key("approved_digest"))
    {
        return Err("--station-detail requires --outbox-at and --approved-digest");
    }
    if verb == "books.slot.show" && let Some(pin) = args.get("outbox_digest") {
        if !args.contains_key("outbox_at") || !args.contains_key("approved_digest") {
            return Err("--outbox-digest requires --outbox-at and --approved-digest");
        }
        if !pin.as_str().is_some_and(books_pin) {
            return Err("--outbox-digest requires a nonzero 64-digit lowercase hex digest");
        }
    }
    if verb.ends_with(".prepare") || matches!(verb, "effect.withdraw" | "effect.reconcile" | "gym.agent.register") { args.remove("key"); }
    if verb == "survey.coverage.show" {
        if args.get("as_of").and_then(JsonValue::as_str).is_some_and(|s| !canonical_anchor_id(s)) {
            return Err("coverage requires a canonical --as-of anchor");
        }
        if args.get("company_id").and_then(JsonValue::as_str).is_some_and(|cid|
            !cid.strip_prefix('C').is_some_and(|s| s.len() == 6 && s.bytes().all(|b| b.is_ascii_digit()))) {
            return Err("coverage requires a six-digit FERC CID prefixed by C");
        }
        if let Some(JsonValue::Number(n)) = args.get("year")
            && !n.parse::<u16>().is_ok_and(|n| (1900..=9998).contains(&n)) {
            return Err("coverage case year must be in 1900 through 9998");
        }
    }
    if verb == "survey.vintage.get"
        && (!args.get("anchor").and_then(JsonValue::as_str).is_some_and(canonical_anchor_id)
            || !args.get("fact_id").and_then(JsonValue::as_str).and_then(|id| id.strip_prefix("ff_")).is_some_and(oracle_digest))
    {
        return Err("retained vintage requires a canonical --fact-id and --anchor");
    }
    if verb == "question.run" && args.contains_key("disclosure_use")
        && args.get("question_id").and_then(JsonValue::as_str) != Some("Q-DATA-06")
    {
        return Err("question disclosure options require Q-DATA-06");
    }
    if verb == "ratebase.known_answer" {
        let lineage = args.get("ka_id").and_then(JsonValue::as_str) == Some("KA-RB-01R");
        if !lineage && ["workpaper_id", "comparison_digest", "disclosure_use", "history_id"].iter().any(|k| args.contains_key(*k)) {
            return Err("lineage comparison options require KA-RB-01R");
        }
        if let Some(pin) = args.get("comparison_digest")
            && (!pin.as_str().is_some_and(oracle_digest) || !args.contains_key("as_of"))
        {
            return Err("use --comparison-digest with 64 lowercase hex digits and --as-of");
        }
    }
    for (name, value) in &args {
        match value {
            JsonValue::Number(token) if name == "decided_at_unix_secs"
                || (verb == "legal.show" && matches!(name.as_str(), "as_effective" | "as_known"))
                || (matches!(verb, "question.run" | "survey.vintage.get") && matches!(name.as_str(), "cut_unix_secs" | "valid_at_unix_secs")) => {
                if token.parse::<i64>().ok().is_none_or(|at| at.to_string() != *token) {
                    return Err("time selector must be a canonical signed Unix timestamp");
                }
            }
            JsonValue::Number(token) if token.parse::<u64>().is_err() => {
                return Err("numeric read option must be a nonnegative integer");
            }
            JsonValue::String(text) if text.is_empty() => return Err("empty read selector"),
            _ => {}
        }
    }
    if verb.starts_with("firm.") {
        if verb == "firm.ladder.show" {
            if !args.get("as_of").and_then(JsonValue::as_str).is_some_and(|q| {
                q.len() == 6 && q.is_ascii() && q[..4].bytes().all(|b| b.is_ascii_digit())
                    && &q[..4] != "0000" && matches!(&q[4..], "Q1" | "Q2" | "Q3" | "Q4")
            }) {
                return Err("firm ladder show requires --as-of YYYYQn, such as 2026Q4");
            }
            if args.get("anchor").and_then(JsonValue::as_str).is_some_and(|s| !canonical_anchor_id(s)) {
                return Err("firm ladder show requires a canonical --anchor when supplied");
            }
        } else if args.get("as_of").and_then(JsonValue::as_str).is_some_and(|a| !canonical_anchor_id(a)) {
            return Err("firm reads require a canonical --as-of anchor");
        }
        if verb == "firm.right.show" {
            if !args.get("right_id").and_then(JsonValue::as_str)
                .and_then(|s| s.strip_prefix("cr_")).is_some_and(oracle_digest) {
                return Err("firm right show requires a cr_ ID with 64 lowercase hexadecimal digits");
            }
        } else {
            if !args.get("cid").and_then(JsonValue::as_str).and_then(|s| s.strip_prefix('C'))
                .is_some_and(|n| n.len() == 6 && n.bytes().all(|b| b.is_ascii_digit())) {
                return Err("use --cid C followed by six digits for this firm read");
            }
            if verb == "firm.event.list" && !args.get("horizon").and_then(JsonValue::as_str).and_then(|s| s.strip_suffix('m'))
                .is_some_and(|s| s.parse::<u16>().is_ok_and(|n| n > 0 && n.to_string() == s)) {
                return Err("firm event list requires a positive month horizon such as 36m");
            }
            if let Some(policy) = args.get("vintage_policy").and_then(JsonValue::as_str)
                && !matches!(policy, "latest-at-cut" | "originally-filed")
                && !(verb == "firm.event.list" && policy.len() == 10 && policy.is_ascii() && policy[..4].bytes().all(|b| b.is_ascii_digit())
                    && &policy[..4] != "0000" && matches!(&policy[4..], "-01-01" | "-04-01" | "-07-01" | "-10-01")) {
                if verb == "firm.ladder.show" {
                    return Err("use latest-at-cut or originally-filed for --vintage-policy");
                }
                return Err("use latest-at-cut, originally-filed or a quarter start for --vintage-policy");
            }
            if let Some(JsonValue::Number(s)) = args.get("limit")
                && !s.parse::<u16>().is_ok_and(|n| (1..=256).contains(&n)) {
                return Err("firm event list --limit must be an integer from 1 through 256");
            }
            if matches!(args.get("row_offset"), Some(JsonValue::Number(s)) if s != "0") && !args.contains_key("as_of") {
                return Err("firm event list continuation requires --as-of");
            }
        }
    }
    if verb == "legal.show" {
        let valid_id = args.get("legal_fact_id").and_then(JsonValue::as_str)
            .and_then(|id| id.strip_prefix("lf_"))
            .is_some_and(|digest| digest.len() == 64 && digest.bytes().all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase()));
        if !valid_id { return Err("legal show requires an lf_ ID with 64 lowercase hexadecimal digits"); }
        if (args.contains_key("limit") || args.contains_key("row_offset"))
            && args.get("history") != Some(&JsonValue::Bool(true))
        {
            return Err("legal show page options require --history");
        }
        if let Some(JsonValue::Number(token)) = args.get("limit")
            && !matches!(token.parse::<u64>(), Ok(1..=128))
        {
            return Err("legal show --limit must be an integer from 1 through 128");
        }
        if let Some(JsonValue::Number(token)) = args.get("row_offset") {
            let offset = token.parse::<i64>().map_err(|_| "legal show --row-offset is too large")?;
            if offset != 0 && !args.contains_key("as_of") {
                return Err("legal show continuation requires --as-of");
            }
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

/// A missing quarter cannot be replaced by a second copy of a good one.
fn complete_coverage_panel(coverage: &JsonValue) -> Option<()> {
    let JsonValue::Number(last) = coverage.get("last_complete_year")? else { return None };
    let last = last.parse::<u64>().ok().filter(|n| (1902..=9998).contains(n))?;
    let JsonValue::Array(rows) = coverage.get("windows")? else { return None };
    if rows.len() != 15 { return None; }
    let mut seen = std::collections::BTreeSet::new();
    for row in rows {
        let key = row.get("window")?;
        let JsonValue::Number(year) = key.get("year")? else { return None };
        let year = year.parse::<u64>().ok().filter(|n| (last - 2..=last).contains(n))?;
        let q = match (key.get("kind")?.as_str()?, key.get("quarter")?) {
            ("annual", JsonValue::Null) => 0,
            ("quarter", JsonValue::Number(n)) => n.parse::<u8>().ok().filter(|v| (1..=4).contains(v))?,
            _ => return None,
        };
        if !seen.insert((year, q)) { return None; }
    }
    Some(())
}

fn canonical_anchor_id(value: &str) -> bool {
    value.strip_prefix("anc_").and_then(|counter| counter.parse::<u64>().ok())
        .is_some_and(|counter| value == format!("anc_{counter:016}"))
}

/// Returns true for canonical `prepare`, `record`, and `admin` daemon verbs whose
/// registered contract requires an explicit idempotency key (`INV-SUB-29`).
pub fn requires_idempotency_key(verb: &str) -> bool {
    matches!(
        verb,
        "repair.prepare"
            | "gym.agent.register"
            | "repair.run"
            | "open.resolve"
            | "packet.prepare"
            | "prover.ppa.prepare"
            | "tariff.bill.prepare"
            | "batch.apportionment.prepare"
            | "batch.cycle.prepare"
            | "effect.prepare"
            | "effect.reconcile"
            | "effect.withdraw"
            | "tariff.true_up.prepare"
            | "ratebase.screen.register"
            | "forecast.register"
            | "forecast.receipt.record"
            | "forecast.resolve"
            | "gate.register"
            | "gate.decision.register"
            | "obligation.register"
            | "survey.raw.register"
            | "survey.slot.register"
            | "survey.source.harvest"
            | "replay.bundle.prepare"
            | "replay.restore.run"
            | "position.event.register"
            | "stamp.draft.prepare"
    )
}
/// Dispatch `inv` to `fplined` over Unix socket, or enforce §39.11 F1 stopped-daemon rules.
pub fn execute_daemon_invocation(inv: &DaemonInvocation) -> DaemonOutcome {
    if let Some(ref sock) = inv.socket_path {
        if requires_idempotency_key(inv.verb)
            && inv.idempotency_key.as_deref().is_none_or(|k| k.trim().is_empty())
        {
            return daemon_io_refusal(
                inv.verb,
                "missing required --key for write verb (INV-SUB-29; request was not dispatched).",
                ExitCode::Usage,
                201,
                "MissingIdempotencyKey",
            );
        }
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
        let Ok(mut bytes) = json::encode(&wire_req) else {
            return daemon_io_refusal(
                inv.verb,
                "encoded daemon request exceeds 1 MiB wire limit (nothing was sent to fplined).",
                ExitCode::Usage,
                201,
                "InvalidRequestPayload",
            );
        };
        if bytes.len() >= json::MAX_BYTES {
            return daemon_io_refusal(
                inv.verb,
                "encoded daemon request plus newline exceeds 1 MiB wire limit (nothing was sent to fplined).",
                ExitCode::Usage,
                201,
                "InvalidRequestPayload",
            );
        }
        bytes.push(b'\n');
        if let Ok(mut stream) = UnixStream::connect(Path::new(sock)) {
            if stream.set_write_timeout(Some(CLIENT_WRITE_TIMEOUT)).is_ok()
                && stream.write_all(&bytes).and_then(|()| stream.flush()).is_ok()
                && let Some(outcome) = read_daemon_reply(&mut stream, inv)
            {
                return outcome;
            }
            return daemon_io_refusal(
                inv.verb,
                if requires_idempotency_key(inv.verb) {
                    "No matching terminal reply from fplined. The write may have committed. Check its status or replay the same key and body."
                } else {
                    "No matching terminal reply from fplined. The outcome is indeterminate."
                },
                ExitCode::Indeterminate,
                505,
                "Indeterminate",
            );
        }
    }

    if let Some(outcome) = offline_public_snapshot(inv) {
        return outcome;
    }

    daemon_io_refusal(
        inv.verb,
        "fplined is unavailable. Only a pre-exported Public snapshot can be served offline (§39.11 F1).",
        ExitCode::Degraded,
        542,
        "WriterDegraded",
    )
}

// §39.11 F1. A stale export cannot establish --latest. Only the exact
// snapshot.export_public metadata is public, even if the file claims otherwise.
fn offline_public_snapshot(inv: &DaemonInvocation) -> Option<DaemonOutcome> {
    if inv.verb != "anchor.show" || inv.args.keys().any(|k| k != "anchor") {
        return None;
    }
    let path = Path::new(inv.public_snapshot_path.as_deref()?);
    let bytes = read_bounded_regular_file(path, json::MAX_BYTES).ok()?;
    let JsonValue::Object(mut data) = json::parse(&bytes).ok()? else { return None };
    let anchor = data.get("anchor")?.as_str()?;
    if data.len() != 4
        || !canonical_anchor_id(anchor)
        || inv.args.get("anchor").is_some_and(|id| id.as_str() != Some(anchor))
        || data.get("lane")?.as_str()? != "public"
        || data.get("stale")? != &JsonValue::Bool(true)
        || !matches!(data.get("projection_backend")?.as_str()?, "segments-only" | "fsqlite")
    {
        return None;
    }
    let anchor = anchor.to_owned();
    let digest = fpline_verbs::wire::snapshot_digest(&bytes).to_hex();
    data.insert("snapshot_blake3".into(), JsonValue::string(digest));
    data.insert("served_offline_f1".into(), JsonValue::Bool(true));
    data.insert("access_record_written".into(), JsonValue::Bool(false));
    let human = format!("Served stale Public snapshot at {anchor} offline. No access record was written.");
    let env = Envelope::result(inv.verb, Some(anchor), Mode::Shadow, data).ok()?;
    Some(DaemonOutcome { envelope_line: env.encode_line().ok()?, exit: ExitCode::Ok, human })
}

fn oracle_version(value: &JsonValue) -> Option<u32> {
    let JsonValue::Number(token) = value else { return None };
    let n = token.parse::<u32>().ok()?;
    (n != 0 && n.to_string() == *token).then_some(n)
}

fn oracle_digest(text: &str) -> bool {
    text.len() == 64 && text.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

fn books_pin(text: &str) -> bool {
    oracle_digest(text) && text.bytes().any(|b| b != b'0')
}

// Correlate the operator's discovery and export replies without linking
// the CLI to Books or giving it the operator's signing key.
fn books_reply_entity(envelope: &Envelope, book: &str) -> Option<&'static str> {
    use fpline_verbs::WorldId;
    let data = envelope.data();
    let world = WorldId::parse(data.get("world")?.as_str()?).ok()?;
    if !matches!((envelope.mode(), world),
        (Mode::Gym, WorldId::Sim { .. }) | (Mode::Shadow, WorldId::ShadowOperator { .. }))
        || data.get("synthetic")? != &JsonValue::Bool(true)
        || data.get("basis_state")?.as_str()? != "ShadowUncertified"
        || !books_pin(data.get("package_digest")?.as_str()?)
    {
        return None;
    }
    let mut matches = include_str!("../../../registries/books.toml").lines()
        .filter_map(|line| line.trim().split_once(" = "))
        .filter_map(|(id, row)| (id == book).then_some(row));
    let row = matches.next()?.strip_prefix('"')?.strip_suffix('"')?;
    let entity = row.split('|').nth(1)?;
    (matches.next().is_none() && !entity.is_empty()).then_some(entity)
}

fn check_books_discovery(envelope: &Envelope, book: &str, period: &str) -> Option<String> {
    let data = envelope.data();
    let scope = data.get("scope")?;
    let entity = books_reply_entity(envelope, book)?;
    if scope.get("book")?.as_str()? != book
        || scope.get("entity")?.as_str()? != entity
        || data.get("period")?.as_str()? != period
        || data.get("currency")?.as_str()? != "USD"
        || !matches!(data.get("untrusted"), Some(JsonValue::Array(rows)) if rows.is_empty())
        || ["outbox", "outbox_digest", "station_detail"].iter().any(|k| data.contains_key(*k))
    {
        return None;
    }
    let JsonValue::Array(cuts) = data.get("outbox_cuts")? else { return None };
    if cuts.last()?.get("approved_digest")? != data.get("workpaper_digest")? { return None; }
    books::check_history(data, cuts, book, entity, period)
}

// Each fplined connection carries exactly one request and one LF-terminated
// reply. Check EOF, including when a second frame arrives in another read.
fn read_daemon_reply(stream: &mut UnixStream, inv: &DaemonInvocation) -> Option<DaemonOutcome> {
    let deadline = std::time::Instant::now() + CLIENT_READ_TIMEOUT;
    let mut bytes = Vec::new();
    let mut buf = [0; 8192];
    loop {
        let remaining = deadline.checked_duration_since(std::time::Instant::now())?;
        fpline_runtime::unix_peer::renew_read_timeout(stream, remaining).ok()?;
        let n = stream.read(&mut buf).ok()?;
        if n == 0 { break; }
        if bytes.last() == Some(&b'\n') || bytes.len() + n > json::MAX_BYTES + 1 {
            return None;
        }
        bytes.extend_from_slice(&buf[..n]);
    }
    let body = bytes.strip_suffix(b"\n")?;
    if body.contains(&b'\n') || body.contains(&b'\r') { return None; }
    let JsonValue::Object(mut fields) = json::parse(body).ok()? else { return None };
    let JsonValue::Number(code) = fields.remove("exit")? else { return None };
    let exit = ExitCode::try_from(code.parse::<u8>().ok()?).ok()?;
    let JsonValue::String(mut human) = fields.remove("human")? else { return None };
    let value = fields.remove("envelope")?;
    if inv.verb == "books.slot.show" && exit == ExitCode::Ok && value.get("certificate")? != &JsonValue::Null {
        return None;
    }
    let envelope = Envelope::from_value(value).ok()?;
    if !fields.is_empty() { return None; }

    // These are the two refusal routes that precede handler dispatch.
    let terminal_verb = match (envelope.verb(), envelope.refusal().map(Refusal::code), exit) {
        ("service.wire", Some(201), ExitCode::Usage)
        | ("service.wire", Some(305), ExitCode::Authorization) => "service.wire",
        ("service.dispatch", Some(201), ExitCode::Usage) => "service.dispatch",
        _ => inv.verb,
    };
    let requested = |key: &str| inv.args.get(key).and_then(JsonValue::as_str);
    let station_detail = matches!(inv.args.get("station_detail"), Some(JsonValue::Bool(true)));
    let result_anchor = match inv.verb {
        "books.slot.show" => requested("outbox_at").filter(|id| canonical_anchor_id(id)),
        "anchor.show" | "survey.vintage.get" | "firm.ladder.show" => requested("anchor"),
        "firm.right.show" | "firm.event.list" => requested("as_of"),
        "survey.coverage.show" | "survey.source.show" | "legal.exposure.show" => requested("as_of"),
        "question.run" => requested("as_of").map(str::trim),
        "anchor.diff" => requested("to").filter(|id| *id != "latest"),
        _ => None,
    };
    envelope.check_rpc_terminal(terminal_verb, result_anchor, exit).ok()?;
    if inv.verb == "survey.coverage.show"
        && (exit == ExitCode::Ok || envelope.refusal().is_some_and(|r| r.code() == 254))
    {
        let data = envelope.data();
        let coverage = data.get("coverage")?;
        let state = coverage.get("coverage_rule_state")?.as_str()?;
        complete_coverage_panel(coverage)?;
        if !matches!(state, "qualified" | "provisional" | "failed")
            || (state == "failed") != (exit != ExitCode::Ok)
            || data.get("qualified")? != &JsonValue::Bool(state == "qualified")
            || data.get("system_slot_promoted")? != &JsonValue::Bool(false)
            || data.get("assured")? != &JsonValue::Bool(false)
            || coverage.get("system")?.as_str()? != requested("system")?
            || requested("company_id").is_some_and(|id| coverage.get("company_id").and_then(JsonValue::as_str) != Some(id))
            || inv.args.get("year").is_some_and(|year| data.get("case_year") != Some(year))
            || data.get("input_anchor")?.as_str()? != envelope.anchor()?
        {
            return None;
        }
    }
    if exit == ExitCode::Ok {
        let data = envelope.data();
        match inv.verb {
            "books.slot.show" if station_detail || inv.args.contains_key("outbox_at")
                || inv.args.contains_key("approved_digest") => {
                // Correlate the response with this specific approval. The
                // operator's independent key is still required for MAC verification.
                let outbox = data.get("outbox")?;
                let JsonValue::Array(cuts) = outbox.get("vintages")? else { return None };
                let cut = cuts.last()?;
                let recorded = requested("outbox_at")?;
                let approved = requested("approved_digest")?;
                let digest = |value: &JsonValue| {
                    Some(fpline_verbs::wire::snapshot_digest(&json::encode(value).ok()?).to_hex())
                };
                let owner = books_reply_entity(&envelope, requested("book")?)?;
                let tag = outbox.get("manifest_mac")?.as_str()?.strip_prefix("blake3-mac-v1:")?;
                let returned = data.get("outbox_digest")?.as_str()?;
                // A selected prefix cannot also carry current discovery rows.
                if data.len() != 7 + usize::from(station_detail)
                    || !matches!(data.get("untrusted"), Some(JsonValue::Array(rows)) if rows.is_empty())
                    || !oracle_digest(tag) || outbox.get("entity")?.as_str()? != owner
                    || outbox.get("schema")?.as_str()? != "fpline.signed-month/2"
                    || outbox.get("basis_state")? != data.get("basis_state")?
                    || outbox.get("book")?.as_str()? != requested("book")?
                    || outbox.get("period")?.as_str()? != requested("period")?
                    || outbox.get("world")?.as_str()? != data.get("world")?.as_str()?
                    || returned != digest(outbox)?
                    || requested("outbox_digest").is_some_and(|pin| pin != returned)
                    || !books_pin(approved) || cut.get("digest")?.as_str()? != approved
                    || cut.get("recorded")?.as_str()? != recorded
                    || data.contains_key("station_detail") != station_detail
                {
                    return None;
                }
                let billing = match cut.get("billing")? {
                    JsonValue::Null => None,
                    value @ JsonValue::Object(_) => Some(value),
                    _ => return None,
                };
                let station = cut.get("stations");
                if station.is_some() || billing.is_some() {
                    if !canonical_anchor_id(recorded) { return None; }
                    let mut snapshot = None;
                    for source in [station, billing].into_iter().flatten() {
                        let pin = source.get("anchor_digest")?.as_str()?;
                        if source.get("anchor")?.as_str()? != recorded || !books_pin(pin)
                            || snapshot.replace(pin).is_some_and(|other| other != pin)
                        {
                            return None;
                        }
                    }
                } else if envelope.anchor().is_some() || !books_pin(recorded)
                    || cut.get("ledger")?.as_str()? != recorded
                {
                    return None;
                }
                if station_detail {
                    let station = station?;
                    let report = data.get("station_detail")?;
                    if report.get("anchor")? != station.get("anchor")?
                        || report.get("anchor_digest")? != station.get("anchor_digest")?
                        || station.get("detail_digest")?.as_str()? != digest(report)?
                    {
                        return None;
                    }
                }
                let JsonValue::Object(row) = cut else { return None };
                let (locator, approval, _) = books::identity(row)?;
                human.push_str(&format!("\nSelected workpaper {locator} · approval {approval}"));
            }
            "books.slot.show" => {
                human.push_str(&check_books_discovery(&envelope, requested("book")?, requested("period")?)?);
            }
            "oracle.verify" => {
                let version = oracle_version(data.get("oracle_version")?)?;
                let expected = requested("expected_digest");
                let pinned_version = inv.args.get("oracle_version");
                if envelope.anchor().is_some()
                    || data.get("oracle_id")?.as_str()? != requested("oracle_id")?
                    || pinned_version.is_some_and(|v| oracle_version(v) != Some(version))
                    || expected.is_some_and(|d| data.get("record_digest").and_then(JsonValue::as_str) != Some(d))
                    || data.get("expected_digest_matched")? != &JsonValue::Bool(expected.is_some())
                    || ["index_digest", "record_digest", "inputs_digest", "outputs_digest"].iter()
                        .any(|k| !data.get(*k).and_then(JsonValue::as_str).is_some_and(oracle_digest))
                {
                    return None;
                }
                match (data.get("status")?.as_str()?, data.get("tombstoned_by_version")?) {
                    ("active", JsonValue::Null) => {}
                    ("tombstoned", next) if pinned_version.is_some() && oracle_version(next)? > version => {}
                    _ => return None,
                }
            }
            "survey.vintage.get" if inv.args.contains_key("fact_id") => {
                let id = requested("fact_id")?;
                let cut = inv.args.get("cut_unix_secs");
                let label = if cut.is_some() { "operational_as_known_at" } else { "exact_admission" };
                if data.get("input_basis")?.as_str()? != "retained_filing"
                    || data.get("read_label")?.as_str()? != label
                    || data.get("fact_id")?.as_str()? != id
                    || data.get("fact_digest")?.as_str()? != id.strip_prefix("ff_")?
                    || data.get("cut_unix_secs")? != cut.unwrap_or(&JsonValue::Null)
                    || !matches!(data.get("issuer_vintage"), Some(JsonValue::Object(_)))
                    || ["raw_sha256", "raw_cas_blake3", "fact_cas_blake3", "admission_cas_blake3", "availability_witness_cas_blake3"]
                        .iter().any(|k| !data.get(*k).and_then(JsonValue::as_str).is_some_and(oracle_digest))
                {
                    return None;
                }
            }
            "survey.vintage.get" => {
                let operational = match requested("read_mode").map(str::trim) {
                    None | Some("" | "operational" | "operational_as_known_at") => true,
                    Some("historical" | "historical_public_as_of" | "historical_public_reconstruction") => false,
                    _ => return None,
                };
                let label = if operational { "operational_as_known_at" } else { "historical_public_reconstruction" };
                let anchored = requested("anchor").is_some();
                let resolved = match data.get("resolution")?.as_str()? {
                    "resolved" => true,
                    "empty" | "conflicted" | "unknown_availability" => false,
                    _ => return None,
                };
                if data.get("read_label")?.as_str()? != label
                    || data.get("input_basis")?.as_str()? != "supplied_bundle"
                    || envelope.anchor().is_some() != anchored
                    || resolved != matches!(data.get("fact"), Some(JsonValue::Object(_)))
                    || (anchored && resolved) != matches!(data.get("verified_raw_source"), Some(JsonValue::Object(_)))
                    || (operational && inv.args.get("cut_seq").is_some_and(|cut| data.get("cut_seq") != Some(cut)))
                    || (!operational && data.get("cut_seq") != Some(&JsonValue::Null))
                {
                    return None;
                }
            }
            "anchor.show" if data.get("anchor_id").is_some_and(|id|
                id.as_str().is_none() || id.as_str() != envelope.anchor()) => return None,
            "anchor.diff" if envelope.anchor().is_none()
                || data.get("from_anchor").and_then(JsonValue::as_str) != requested("from")
                || data.get("to_anchor").and_then(JsonValue::as_str) != envelope.anchor() => return None,
            _ => {}
        }
    }
    Some(DaemonOutcome { envelope_line: envelope.encode_line().ok()?, exit, human })
}

fn read_bounded_regular_file(path: &Path, max_bytes: usize) -> Result<Vec<u8>, ()> {
    fpline_runtime::storage::OsDurableFs::new()
        .read_bytes_bounded(path, max_bytes)
        .map_err(|_| ())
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
    let disposition = if matches!(exit, ExitCode::Indeterminate | ExitCode::Degraded) {
        "await_outcome"
    } else {
        "terminal"
    };
    DaemonOutcome {
        envelope_line,
        exit,
        human: format!("FPLINE-REF-{code:03} {title}: {why}\nDisposition {disposition} (FPLINE-REF-{code:03})"),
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
    fn gym_approval_routes_keep_business_and_repair_keys_separate() {
        let original = "fpline1:sim.wabcdef.1234abcd:recontract:SYS-G1:CTR-000412:PM2027-03:g0";
        let successor = original.replace(":g0", ":g1");
        let body = r#"{"choice":"renew","months":12,"recipient":"contract-desk","purpose":"renewal"}"#;
        let answers = r#"{"term":"blake3:5aa95735037638d341358e6234f69cb68316b32c54f366f056f67ae9faf96a40"}"#;
        let origin = r#"{"wf_id":"WF-04","occurrence":"CTR-000412.PM2027-03","step_id":"recontract"}"#;
        let words = ["effect","prepare","recontract","--body",body,"--review-answers",answers,
            "--supersede",original,"--workflow-ref",origin,"--key",successor.as_str()];
        assert!(needs_catalog_for_parse(&words));
        assert!(parse_daemon_command_fast(&words).unwrap().is_none());
        let call = parse_daemon_command(&words).unwrap().unwrap();
        assert_eq!(call.verb,"effect.prepare");
        assert!(requires_idempotency_key(call.verb));
        assert_eq!(call.idempotency_key.as_deref(),Some(successor.as_str()));
        assert_eq!(call.args.len(),5);
        assert_eq!(call.args["family"],JsonValue::string("recontract"));
        assert_eq!(call.args["body"],json::parse(body.as_bytes()).unwrap());
        assert_eq!(call.args["review_answers"],json::parse(answers.as_bytes()).unwrap());
        assert_eq!(call.args["supersede"],JsonValue::string(original));
        assert_eq!(call.args["workflow_ref"],JsonValue::string(origin));
        assert!(parse_daemon_command(&words[..11]).is_err());
        let foreign = original.replace("wabcdef","wghijkl");
        let mut changed = words;
        changed[8] = &foreign;
        assert!(parse_daemon_command(&changed).is_err());
        let repair = format!("fpline1:sim.wabcdef.1234abcd:reconcile:SYS-G1:eff_{}:NT:g0","1".repeat(64));
        let retry = repair.replace(":g0",":g1");
        let probe = ["effect","reconcile",&successor,"--key",&retry,"--supersede",&repair];
        assert!(needs_catalog_for_parse(&probe));
        let parsed = parse_daemon_command(&probe).unwrap().unwrap();
        assert_eq!(parsed.verb,"effect.reconcile");
        assert_eq!(parsed.idempotency_key.as_deref(),Some(retry.as_str()));
        assert_eq!(parsed.args,BTreeMap::from([("original".into(),JsonValue::string(&successor)),
            ("supersede".into(),JsonValue::string(&repair))]));
        assert!(parse_daemon_command(&["effect","reconcile",&successor,"--key",original]).is_err());
        assert!(parse_daemon_command(&["effect","status",original,"--key",original]).is_err());
        assert!(parse_daemon_command(&["effect","list","--awaiting-release","--key",original]).is_err());
        assert!(parse_daemon_command(&["effect","prepare","recontract","--body",body,"--key",original,
            "--key",original]).is_err());
    }

    #[test]
    fn gym_custody_routes_require_catalog_and_keep_transport_out_of_commitment() {
        let key = "fpline1:sim.wabcdef.1234abcd:gym:operator-local:agent:NT:g0";
        let words = ["gym", "agent", "register", "--agent", "blake3:867d3aa7e5e175d46f104c1e64fb7f8a5859315e44f3bdbd4d7d8a2f5b38ab03",
            "--committed-at", "1767225600", "--time-receipt", "3000", "--key", key];
        assert!(needs_catalog_for_parse(&words));
        assert!(parse_daemon_command_fast(&words).unwrap().is_none());
        let call = parse_daemon_command(&words).unwrap().unwrap();
        assert_eq!(call.verb, "gym.agent.register");
        assert!(requires_idempotency_key(call.verb));
        assert_eq!(call.idempotency_key.as_deref(), Some(key));
        assert_eq!(call.args.len(), 3);
        assert_eq!(call.args["committed_at"], JsonValue::unsigned(1767225600));
        assert!(!call.args.contains_key("key"));
        assert!(parse_daemon_command(&words[..9]).is_err());
        let mut dry = words;
        dry[2] = "check";
        let preview = parse_daemon_command(&dry[..9]).unwrap().unwrap();
        assert_eq!(preview.verb, "gym.agent.check");
        assert_eq!(preview.args, call.args);
        assert!(preview.idempotency_key.is_none() && !requires_idempotency_key(preview.verb));
        assert!(parse_daemon_command(&dry).is_err());
        for (action, word, arg, id) in [
            ("budget", "check", "task", "TASK-T1"),
            ("receipt", "show", "episode", "ep_0123456789abcdef0123456789abcdef"),
        ] {
            let args = ["gym", action, word, id];
            let parsed = parse_daemon_command(&args).unwrap().unwrap();
            assert_eq!(parsed.args, BTreeMap::from([(arg.into(), JsonValue::string(id))]));
            assert!(parse_daemon_command(&["gym", action, word, id, "--key", key]).is_err());
            assert!(parse_daemon_command(&["gym", action, word, id, "--principal", "someone"]).is_err());
        }
    }

    #[test]
    fn portfolio_binds_exact_decimal_cash_and_rejects_selector_replacement() {
        let words = ["legal", "exposure", "show", "portfolio", "--reserve-usd", "8000000.01",
            "--cid", "C900001", "--calendar-json", "{}", "--as-of", "anc_0000000000000001"];
        let call = parse_daemon_command(&words).unwrap().unwrap();
        assert_eq!(call.verb, "legal.exposure.show");
        assert_eq!(call.args["legal_fact_id"].as_str(), Some("portfolio"));
        assert_eq!(call.args["company_id"].as_str(), Some("C900001"));
        assert_eq!(call.args["reserve_usd"].as_str(), Some("8000000.01"));
        assert_eq!(call.args["calendar_json"].as_str(), Some("{}"));
        let inline = parse_daemon_command(&["legal", "exposure", "show", "portfolio",
            "--calendar-json={}", "--reserve-usd=1.00", r#"--accrual={"prime":[]}"#]).unwrap().unwrap();
        assert_eq!(inline.args["accrual"].get("prime"), Some(&JsonValue::Array(vec![])));
        assert!(parse_daemon_command(&["legal", "exposure", "show", "portfolio",
            "--accrual={}", "--accrual-file=other"]).is_err());
        for name in ["--legal-fact", "--legal-fact-id", "--id", "--company-id", "--calendar-json", "--calendar-file", "--reserve-usd", "--as-of"] {
            let mut duplicate = words.to_vec();
            duplicate.extend([name, "other"]);
            assert!(parse_daemon_command(&duplicate).is_err(), "{name}");
        }
        assert!(parse_daemon_command(&["legal", "exposure", "show", "--id", "RC-case", "portfolio"]).is_err());
    }

    #[test]
    fn packet_check_and_submit_preserve_identical_selectors_and_refuse_duplicates() {
        let key = "fpline1:sho.local.1:pkt:C001060:rsc_0123456789abcdef:FY2025:g0";
        let parse = |verb: &str, extra: &[&str]| {
            let mut words = vec!["packet", verb, "--kind", "ratebase", "--cid", "C001060",
                "--screen", "rsc_0123456789abcdef", "--year", "2025", "--key", key,
                "--expect-anchor", "anc_0000000000000001", "--title", "Internal review"];
            words.extend_from_slice(extra);
            parse_daemon_command(&words)
        };
        let check = parse("check", &[]).unwrap().unwrap();
        let write = parse("prepare", &[]).unwrap().unwrap();
        assert_eq!(check.args, write.args);
        assert_eq!(check.idempotency_key.as_deref(), Some(key));
        assert_eq!(check.idempotency_key, write.idempotency_key);
        for verb in ["check", "prepare"] {
            for option in ["--company-id", "--screen-ref", "--title", "--year", "--kind", "--expect-anchor"] {
                assert!(parse(verb, &[option, "2024"]).is_err());
            }
        }
    }

    #[test]
    fn persistence_selects_an_entire_visible_roster_without_write_options() {
        let request = ["ratebase", "screen", "run", "--recipe", "rev_cos_persistence",
            "--year", "2025", "--vintage", "latest-at-cut", "--as-of", "anc_a"];
        let read = parse_daemon_command(&request).unwrap().unwrap();
        assert_eq!(read.verb, "ratebase.screen");
        assert_eq!(read.args["year"], JsonValue::unsigned(2025));
        for other in [&["--record-screen"][..], &["--cid","C001060"], &["--limit","2"],
            &["--request-json","{}"], &["--rank"], &["--key","anything"]] {
            let mut words = request.to_vec();
            words.extend_from_slice(other);
            assert!(parse_daemon_command(&words).is_err(), "{other:?}");
        }
        let mut write = request;
        write[2] = "register";
        assert!(parse_daemon_command(&write).is_err());
    }

    #[test]
    fn pct_discovery_has_typed_question_and_read_only_screen_selectors() {
        let question = parse_daemon_command(&["question", "run", "Q-REGR-01", "--index-year", "2026",
            "--page-size", "1", "--cursor", "resume"]).unwrap().unwrap();
        let direct = ["ratebase", "screen", "run", "--recipe", "pct_discovery", "--year", "2026",
            "--vintage", "latest-at-cut"];
        let mut words = direct.to_vec();
        words.extend(["--limit", "1", "--cursor", "resume"]);
        let read = parse_daemon_command(&words).unwrap().unwrap();
        assert_eq!(question.args["cursor"], read.args["cursor"]);
        assert_eq!(question.args["index_year"], read.args["year"]);
        assert_eq!(question.args["page_size"], JsonValue::unsigned(1));
        for bad in [&["--limit", "0"][..], &["--limit", "17"], &["--cursor", ""],
            &["--record-screen"], &["--vintage", "latest-at-cut"], &["--row-offset", "1"]] {
            let mut words = direct.to_vec();
            words.extend_from_slice(bad);
            assert!(parse_daemon_command(&words).is_err(), "{bad:?}");
        }
        assert!(parse_daemon_command(&["ratebase", "screen", "run", "--recipe", "pct",
            "--cursor", "resume"]).is_err());
    }

    #[test]
    fn retention_selectors_use_the_catalog_and_preserve_plain_source_reads() {
        let direct = ["survey", "source", "show", "ebb.gtn", "--dataset=ebb.oac",
            "--retention-view", "evidence", "--as-of", "anc_0000000000000001"];
        assert!(needs_catalog_for_parse(&direct));
        assert!(super::parse_daemon_command_fast(&direct).unwrap().is_none());
        assert!(!needs_catalog_for_parse(&direct[..4]));
        let read = parse_daemon_command(&direct).unwrap().unwrap();
        assert_eq!(read.args["source_key"].as_str(), Some("ebb.gtn"));
        let question = parse_daemon_command(&["question", "run", "Q-DATA-05", "--pipeline", "ebb.gtn",
            "--dataset", "ebb.oac", "--retention-view=evidence", "--as-of", "anc_0000000000000001"]).unwrap().unwrap();
        assert_eq!(question.args["pipeline"], read.args["source_key"]);
        for name in ["dataset", "retention_view", "as_of"] {
            assert_eq!(question.args[name], read.args[name]);
        }
        for bad in ["--dataset=ebb.ioc", "--source-key=ebb.viking", "--key=test", "--pages=test"] {
            let mut words = direct.to_vec();
            words.push(bad);
            assert!(parse_daemon_command(&words).is_err(), "{bad}");
        }
    }

    #[test]
    fn effect_docket_binds_keys_only_on_writes() {
        let list = ["effect", "list", "--awaiting-release", "--family=bill", "--since", "anc_0000000000000001"];
        assert!(needs_catalog_for_parse(&list));
        let read = parse_daemon_command(&list).unwrap().unwrap();
        assert_eq!(read.args["awaiting_release"], JsonValue::Bool(true));
        assert_eq!(read.args["family"].as_str(), Some("bill"));
        assert_eq!(read.args["since"].as_str(), Some("anc_0000000000000001"));
        assert!(!requires_idempotency_key(read.verb));
        assert!(parse_daemon_command(&list[..2]).is_err());
        let old = "fpline1:sim.w7kq2ma.3e81c0d9:trueup:SYS-A:trk_fuel:PM2027-03:g0";
        let status = parse_daemon_command(&["effect", "status", old]).unwrap().unwrap();
        assert_eq!(status.args["target"].as_str(), Some(old));
        assert!(status.idempotency_key.is_none());
        let digest = "a".repeat(64);
        let id = format!("eff_{digest}");
        let withdraw = format!("fpline1:sim.w7kq2ma.3e81c0d9:withdraw:SYS-A:{id}:NT:g0");
        let mut words = vec!["effect", "withdraw", &id, "--expect-digest", &digest];
        assert!(parse_daemon_command(&words).is_err());
        words.extend(["--key", withdraw.as_str()]);
        let write = parse_daemon_command(&words).unwrap().unwrap();
        assert_eq!(write.idempotency_key.as_deref(), Some(withdraw.as_str()));
        assert!(requires_idempotency_key(write.verb));
        assert_eq!(write.args, BTreeMap::from([
            ("target".into(), JsonValue::string(&id)),
            ("expect_digest".into(), JsonValue::string(&digest)),
        ]));
        words.extend(["--key", withdraw.as_str()]);
        assert!(parse_daemon_command(&words).is_err());
        let next = old.replace(":g0", ":g1");
        let prepare = ["tariff", "true-up", "prepare", "--trk", "trk_fuel", "--period", "PM2027-03",
                       "--supersede", old, "--key", &next];
        assert!(needs_catalog_for_parse(&prepare));
        let successor = parse_daemon_command(&prepare).unwrap().unwrap();
        assert_eq!(successor.idempotency_key.as_deref(), Some(next.as_str()));
        assert_eq!(successor.args["supersede"].as_str(), Some(old));
        assert!(!successor.args.contains_key("key"));
    }

    #[test]
    fn batch_preparations_need_a_key_and_their_checks_do_not() {
        for (noun, month, family) in [("apportionment", "--month", "apr"), ("cycle", "--period", "cyc")] {
            let old = format!("fpline1:sim.wabcdef.0123abcd:{family}:SYS-LIQ-1:SEG-1:NM2027-03:g0");
            let next = old.replace(":g0", ":g1");
            let check = ["batch", noun, "check", "--seg", "SEG-1", month, "2027-03"];
            assert!(needs_catalog_for_parse(&check));
            let read = parse_daemon_command(&check).unwrap().unwrap();
            assert_eq!(read.verb, format!("batch.{noun}.check"));
            assert!(read.idempotency_key.is_none() && !requires_idempotency_key(read.verb));
            let mut words = check.to_vec();
            words[2] = "prepare";
            assert!(parse_daemon_command(&words).is_err());
            words.extend(["--supersede", &old, "--key", &next]);
            let write = parse_daemon_command(&words).unwrap().unwrap();
            assert!(requires_idempotency_key(write.verb));
            assert_eq!(write.idempotency_key.as_deref(), Some(next.as_str()));
            assert_eq!(write.args, BTreeMap::from([
                ("seg".into(), JsonValue::string("SEG-1")),
                (month[2..].into(), JsonValue::string("2027-03")),
                ("supersede".into(), JsonValue::string(&old)),
            ]));
            words.push("--awarded=1");
            assert!(parse_daemon_command(&words).is_err());
        }
    }

    #[test]
    fn capture_show_accepts_only_the_term_and_cut() {
        let words = ["tariff", "capture", "show", "--term=fuel.C001060.2025", "--as-of", "anc_0000000000000001", "--allow-older-cut"];
        assert!(needs_catalog_for_parse(&words));
        assert!(parse_daemon_command_fast(&words).unwrap().is_none());
        let read = parse_daemon_command(&words).unwrap().unwrap();
        assert_eq!(read.verb, "tariff.capture.show");
        assert_eq!(read.args["term"].as_str(), Some("fuel.C001060.2025"));
        assert_eq!(read.args["allow_older_cut"], JsonValue::Bool(true));
        assert!(parse_daemon_command(&words[..3]).is_err());
        for arg in ["--owner-share=1", "--class=contract_fixed", "--clause=TRF-1", "--term=other"] {
            let mut bad = words.to_vec();
            bad.push(arg);
            assert!(parse_daemon_command(&bad).is_err(), "{arg}");
        }
    }

    #[test]
    fn ppa_uses_original_month_and_one_transport_key() {
        let key = "fpline1:sim.w7kq2ma.3e81c0d9:ppa:CTR-42:PT-100.clm_mar_v1:PM2027-03:g0";
        let mut words = vec!["prover", "ppa", "prepare", "--point-or-meter", "PT-100",
            "--production-month=PM2027-03", "--source-vintage", "clm_mar_v1",
            "--expect-predecessor", "clm_mar_v0"];
        assert!(parse_daemon_command(&words).is_err());
        words.extend(["--key", key]);
        let req = parse_daemon_command(&words).unwrap().unwrap();
        assert_eq!(req.verb, "prover.ppa.prepare");
        assert_eq!(req.args.len(), 4);
        assert_eq!(req.args["production_month"].as_str(), Some("PM2027-03"));
        assert_eq!(req.idempotency_key.as_deref(), Some(key));
        words.push("--source-vintage=clm_other");
        assert!(parse_daemon_command(&words).is_err());
        words.truncate(10);
        words[2] = "check";
        assert_eq!(parse_daemon_command(&words).unwrap().unwrap().verb, "prover.ppa.check");
    }

    #[test]
    fn fuel_show_requires_both_selectors_and_never_accepts_operands() {
        let words = ["prover", "fuel", "show", "--system", "C001060", "--period=2024-02", "--peer-uid", "1000"];
        assert!(needs_catalog_for_parse(&words));
        assert!(parse_daemon_command_fast(&words).unwrap().is_none());
        let read = parse_daemon_command(&words).unwrap().unwrap();
        assert_eq!(read.verb, "prover.fuel.show");
        assert_eq!(read.args["system"].as_str(), Some("C001060"));
        assert_eq!(read.args["period"].as_str(), Some("2024-02"));
        assert!(parse_daemon_command(&words[..5]).is_err());
        for option in ["--fuel-used", "--rate", "--lu", "--period", "--tariff-basis"] {
            assert!(parse_daemon_command(&[&words[..], &[option, "1"]].concat()).is_err());
        }
    }

    #[test]
    fn prover_posterior_accepts_selectors_only() {
        let words = ["prover", "lauf-posterior", "run", "--system", "sys_demo", "--period", "2025-03", "--level", "E1"];
        let request = parse_daemon_command(&words).unwrap().unwrap();
        assert_eq!(request.verb, "prover.lauf_posterior.run");
        assert_eq!(request.args["level"].as_str(), Some("E1"));
        assert!(parse_daemon_command(&words[..7]).is_err());
        for flag in ["--receipts", "--sigma", "--rate", "--lu", "--level", "--tolerance"] {
            assert!(parse_daemon_command(&[&words[..], &[flag, "1"]].concat()).is_err());
        }
    }

    #[test]
    fn books_questions_keep_month_and_decimal_account_as_text() {
        let command = ["question", "run", "Q-FA-01", "--book", "bk_gas", "--period=2024-04",
            "--account", "407.4"];
        let request = parse_daemon_command(&command).unwrap().unwrap();
        assert_eq!(request.verb, "question.run");
        assert_eq!(request.args["question_id"].as_str(), Some("Q-FA-01"));
        assert_eq!(request.args["book"].as_str(), Some("bk_gas"));
        assert_eq!(request.args["account"].as_str(), Some("407.4"));
        assert_eq!(request.args["period"].as_str(), Some("2024-04"));
        assert!(request.idempotency_key.is_none());
        assert!(parse_daemon_command(&[command.as_slice(), &["--book", "bk_oil"]].concat()).is_err());
        let finance = parse_daemon_command(&["question", "run", "Q-FA-04", "--definition", "metrics@1",
            "--period", "2024-08", "--book", "bk_gas"]).unwrap().unwrap();
        assert_eq!(finance.args["definition"].as_str(), Some("metrics@1"));
    }

    #[test]
    fn books_cli_routes_use_canonical_wire_verbs_and_only_named_selectors() {
        let catalog = crate::catalog::build(&fpline_verbs::StackSnapshot::embedded().unwrap()).unwrap();
        let selectors = ["--book", "bk_gas", "--period", "2024-02"];
        for (noun, action, extra) in [
            ("book", "list", &[][..]),
            ("slot", "show", &[]),
            ("slot", "check", &[]),
            ("close", "status", &[]),
            ("trial-balance", "show", &[]),
            ("trial-balance", "explain", &["--account", "254"]),
            ("metric-bridge", "run", &[]),
            ("metric", "run", &["--metric", "ReturnOnRateBase", "--definition", "ferc-after-tax-ending-total"]),
        ] {
            let mut words = vec!["books", noun, action];
            if noun != "book" {
                words.extend(selectors);
            }
            words.extend_from_slice(extra);
            assert!(needs_catalog_for_parse(&words));
            assert!(parse_daemon_command_fast(&words).unwrap().is_none());
            let request = super::parse_daemon_command(&words, &catalog).unwrap().unwrap();
            assert_eq!(request.verb, format!("books.{}.{action}", noun.replace('-', "_")));
            assert!(request.idempotency_key.is_none());
            assert_eq!(request.args.len(), (words.len() - 3) / 2);
            for pair in words[3..].as_chunks::<2>().0 {
                assert_eq!(request.args[pair[0].trim_start_matches("--")].as_str(), Some(pair[1]));
            }
            words.extend(["--amount", "42"]);
            assert!(super::parse_daemon_command(&words, &catalog).is_err());
        }
    }

    #[test]
    fn books_station_detail_selects_one_approved_export() {
        let catalog = crate::catalog::build(&fpline_verbs::StackSnapshot::embedded().unwrap()).unwrap();
        let pin = "a".repeat(64);
        let mut words = vec!["books", "slot", "show", "--book", "bk_gas", "--period", "2026-02",
            "--station-detail"];
        let parse = |argv: &[&str]| super::parse_daemon_command(argv, &catalog);
        assert!(parse(&words).is_err());
        words.extend(["--outbox-at", "anc_0000000000000007"]);
        assert!(parse(&words).is_err());
        words.extend(["--approved-digest", pin.as_str()]);
        for (option, enabled) in [("--station-detail", true), ("--station-detail=false", false)] {
            words[7] = option;
            let request = parse(&words).unwrap().unwrap();
            assert_eq!(request.verb, "books.slot.show");
            assert_eq!(request.args["station_detail"], JsonValue::Bool(enabled));
            assert_eq!(request.args["approved_digest"].as_str(), Some(pin.as_str()));
            assert_eq!(request.args["outbox_at"].as_str(), Some("anc_0000000000000007"));
            let mut argv = vec!["fpline".to_owned()];
            argv.extend(words.iter().map(|s| s.to_string()));
            let command = catalog.parse_cli(&argv).unwrap();
            let rendered = catalog.render_argv(&command).unwrap();
            assert_eq!(catalog.parse_cli(&rendered).unwrap().into_arguments(), request.args);
        }
        words.push("--station-detail");
        assert!(parse(&words).is_err());
        words.pop();
        words[7] = "--station-detail=invalid";
        assert!(parse(&words).is_err());
        let mut pinned = words[..7].to_vec();
        let export = "b".repeat(64);
        pinned.extend(["--outbox-digest", export.as_str()]);
        assert!(parse(&pinned).is_err());
        pinned.extend_from_slice(&words[8..]);
        let request = parse(&pinned).unwrap().unwrap();
        assert_eq!(request.args["approved_digest"].as_str(), Some(pin.as_str()));
        assert_eq!(request.args["outbox_digest"].as_str(), Some(export.as_str()));
        let mut argv = vec!["fpline".to_owned()];
        argv.extend(pinned.iter().map(|s| s.to_string()));
        let command = catalog.parse_cli(&argv).unwrap();
        let rendered = catalog.render_argv(&command).unwrap();
        assert_eq!(catalog.parse_cli(&rendered).unwrap().into_arguments(), request.args);
        for invalid in ["0".repeat(64), "A".repeat(64), "a".repeat(63), "a".repeat(65)] {
            let mut malformed = pinned.clone();
            malformed[8] = invalid.as_str();
            assert!(parse(&malformed).is_err());
        }
        pinned.extend(["--outbox-digest", export.as_str()]);
        assert!(parse(&pinned).is_err());
    }

    #[test]
    fn refusal_commands_round_trip_to_read_only_requests() {
        let cut = "anc_0000000000000007";
        #[allow(clippy::type_complexity)]
        let cases: &[(&[&str], &str, &[(&str, &str)])] = &[
            (&["filing", "get", "--as-of", cut, "--fact-id", "ff_rb_001", "--vintage", "latest-at-cut"],
                "filing.get", &[("fact_id", "ff_rb_001"), ("as_of", cut), ("vintage", "latest-at-cut")]),
            (&["explain", "--id", "FPLINE-REF-560"], "explain.id", &[("id", "FPLINE-REF-560")]),
            (&["doctor", "run"], "doctor.run", &[]),
            (&["log", "show"], "log.show", &[]),
            (&["log", "show", "--context", "CELL-DEC"], "log.show", &[("context", "CELL-DEC")]),
            (&["anchor", "show"], "anchor.show", &[]),
            (&["anchor", "diff", "--from", cut, "--to", cut], "anchor.diff", &[("from", cut), ("to", cut)]),
            (&["survey", "source", "check", "--source-key", "ebb.ioc"], "survey.source.check", &[("source_key", "ebb.ioc")]),
        ];
        for &(words, verb, expected) in cases {
            let invocation = parse_daemon_command(words).unwrap().unwrap();
            assert_eq!(invocation.verb, verb);
            assert_eq!(invocation.args, expected.iter().map(|&(k, v)| (k.into(), JsonValue::string(v))).collect());
            assert!(invocation.idempotency_key.is_none() && !requires_idempotency_key(verb));
        }
    }

    #[test]
    fn local_refusals_without_authority_never_suggest_privileged_commands() {
        for (code, exit, disposition) in [
            (201, ExitCode::Usage, "terminal"), (505, ExitCode::Indeterminate, "await_outcome"),
            (542, ExitCode::Degraded, "await_outcome"),
        ] {
            let outcome = daemon_io_refusal("filing.ingest", "No response", exit, code, "Transport");
            assert_eq!(outcome.human.lines().last().unwrap(), format!("Disposition {disposition} (FPLINE-REF-{code})"));
            assert!(!outcome.human.contains("Fix"));
            let env = Envelope::decode_line(&outcome.envelope_line).unwrap();
            assert_eq!(env.refusal().unwrap().code(), code);
            assert!(env.next_actions().is_empty());
        }
    }

    #[test]
    fn a_complete_reply_counts_after_the_daemon_has_closed() {
        let inv = parse_daemon_command(&["anchor", "show", "--peer-uid", "1000"]).unwrap().unwrap();
        let reply = Envelope::result("anchor.show", None, Mode::Shadow, BTreeMap::new()).unwrap();
        let mut bytes = json::encode(&JsonValue::Object(BTreeMap::from([
            ("exit".into(), JsonValue::unsigned(0)),
            ("envelope".into(), reply.to_value().unwrap()),
            ("human".into(), JsonValue::string("message")),
        ]))).unwrap();
        bytes.push(b'\n');
        let (mut daemon, mut client) = UnixStream::pair().unwrap();
        daemon.write_all(&bytes).unwrap();
        drop(daemon);
        let outcome = read_daemon_reply(&mut client, &inv).expect("the whole reply was sent before the close");
        assert_eq!((outcome.exit, outcome.human.as_str()), (ExitCode::Ok, "message"));
    }

    #[test]
    fn one_rpc_reply_must_match_the_verb_cut_and_terminal_exit() {
        let mut inv = parse_daemon_command(&["anchor", "show", "--anchor", "anc_0000000000000007",
            "--peer-uid", "1000"]).unwrap().unwrap();
        let exchange = |inv: &DaemonInvocation, value: JsonValue| {
            let (mut sender, mut receiver) = UnixStream::pair().unwrap();
            let mut bytes = json::encode(&value).unwrap();
            bytes.push(b'\n');
            sender.write_all(&bytes).unwrap();
            sender.shutdown(std::net::Shutdown::Write).unwrap();
            read_daemon_reply(&mut receiver, inv)
        };
        let wire = |env: &Envelope, exit| JsonValue::Object(BTreeMap::from([
            ("exit".into(), JsonValue::unsigned(exit)),
            ("envelope".into(), env.to_value().unwrap()),
            ("human".into(), JsonValue::string("message")),
        ]));
        // Transport correlation only. The M1 service test exercises the
        // signed documents and the reader with the separate books key.
        let anchor = "anc_0000000000000007";
        let pin = "a".repeat(64);
        let books = parse_daemon_command(&["books", "slot", "show", "--book", "bk_gas",
            "--period", "2026-02", "--station-detail", "--outbox-at", anchor,
            "--approved-digest", &pin]).unwrap().unwrap();
        let ledger = "e".repeat(64);
        let month_wire = |kind: &str, fault: &str| {
            let digest = |v: &JsonValue| fpline_verbs::wire::snapshot_digest(&json::encode(v).unwrap()).to_hex();
            let world = JsonValue::string(match fault {
                "public" => "shp.deplocal",
                "live" => "live.deplocal.1",
                "operator" => "sho.deplocal.1",
                _ => "sim.w7kq2ma.3e81c0d9",
            });
            let basis = JsonValue::string("ShadowUncertified");
            let mut report = BTreeMap::from([
                ("anchor".into(), JsonValue::string(anchor)),
                ("anchor_digest".into(), JsonValue::string("b".repeat(64))),
            ]);
            let mut station = report.clone();
            station.insert("detail_digest".into(), JsonValue::string(digest(&JsonValue::Object(report.clone()))));
            let approval = if fault == "approval" { "c".repeat(64) } else { pin.clone() };
            let recorded = if kind == "ledger" { ledger.as_str() } else { anchor };
            let mut cut = BTreeMap::from([
                ("workpaper".into(), JsonValue::string(if fault == "unsafe_id" { "wkp_a\nsecond" } else { "wkp_a" })),
                ("approval".into(), JsonValue::string(if fault == "reissued" { "approval_b" } else { "approval_a" })),
                ("recorded".into(), JsonValue::string(if fault == "recorded" { "other" } else { recorded })),
                ("digest".into(), JsonValue::string(approval)),
                ("ledger".into(), JsonValue::string(if fault == "ledger" { pin.clone() } else { ledger.clone() })),
                ("billing".into(), JsonValue::Null),
            ]);
            if kind == "billing" || kind == "combined" {
                let at = if fault == "source" { "anc_0000000000000008" } else { anchor };
                cut.insert("billing".into(), JsonValue::Object(BTreeMap::from([
                    ("anchor".into(), JsonValue::string(at)),
                    ("anchor_digest".into(), JsonValue::string(if fault == "mixed" { "f" } else { "b" }.repeat(64))),
                ])));
            }
            if kind != "billing" && kind != "ledger" {
                cut.insert("stations".into(), JsonValue::Object(station));
            }
            let mut month = BTreeMap::from([
                ("schema".into(), JsonValue::string("fpline.signed-month/2")),
                ("world".into(), world.clone()),
                ("basis_state".into(), basis.clone()),
                ("book".into(), JsonValue::string("bk_gas")),
                ("entity".into(), JsonValue::string(if fault == "owner" { "OilCo" } else { "GasCo" })),
                ("period".into(), JsonValue::string(if fault == "period" { "2026-01" } else { "2026-02" })),
                ("vintages".into(), JsonValue::Array(vec![JsonValue::Object(cut)])),
            ]);
            if fault != "unsigned" {
                let tag = if fault == "bad_tag" { "short".into() } else { "a".repeat(64) };
                month.insert("manifest_mac".into(), JsonValue::string(format!("blake3-mac-v1:{tag}")));
            }
            let outbox = JsonValue::Object(month);
            let checksum = if fault == "outbox" { "d".repeat(64) } else { digest(&outbox) };
            let mut fields = BTreeMap::from([
                ("outbox".into(), outbox),
                ("outbox_digest".into(), JsonValue::string(checksum)),
                ("package_digest".into(), JsonValue::string("f".repeat(64))),
                ("basis_state".into(), basis),
                ("world".into(), world),
                ("synthetic".into(), JsonValue::Bool(true)),
            ]);
            if fault == "zero_package" {
                fields.insert("package_digest".into(), JsonValue::string("0".repeat(64)));
            }
            if fault == "discovery_rows" {
                fields.insert("outbox_cuts".into(), JsonValue::Array(vec![]));
            }
            if fault == "report" {
                report.insert("quality".into(), JsonValue::string("changed"));
            }
            if (kind == "detail" && fault != "missing") || fault == "unexpected" {
                fields.insert("station_detail".into(), JsonValue::Object(report));
            }
            let at = if fault == "anchor" { Some("anc_0000000000000008".into()) }
                else if kind == "ledger" { None } else { Some(anchor.into()) };
            let mode = match fault {
                "operator" | "public" | "mode" => Mode::Shadow,
                "live" => Mode::LiveAdvisory,
                _ => Mode::Gym,
            };
            let mut spec = Envelope::result(books.verb, at, mode, fields).unwrap().into_spec();
            if fault == "certificate" {
                spec.certificate = Some("cert_unrelated".into());
            }
            wire(&Envelope::new(spec).unwrap(), 0)
        };
        assert!(exchange(&books, month_wire("detail", "matching")).is_some());
        // Two internally consistent replies for the same workpaper and
        // anchor. Only one is the export retained at discovery.
        let saved = month_wire("detail", "matching");
        let selected = saved.get("envelope").unwrap().get("data").unwrap()
            .get("outbox_digest").unwrap().as_str().unwrap();
        let pinned = parse_daemon_command(&["books", "slot", "show", "--book", "bk_gas",
            "--period", "2026-02", "--station-detail", "--outbox-at", anchor,
            "--approved-digest", &pin, "--outbox-digest", selected]).unwrap().unwrap();
        let selected = exchange(&pinned, saved).unwrap();
        assert_eq!(selected.human, "message\nSelected workpaper wkp_a · approval approval_a");
        assert!(exchange(&books, month_wire("detail", "reissued")).is_some());
        assert!(exchange(&pinned, month_wire("detail", "reissued")).is_none());
        assert!(exchange(&pinned, month_wire("detail", "outbox")).is_none());
        for fault in ["approval", "period", "outbox", "report", "missing", "anchor",
                      "zero_package", "discovery_rows", "certificate", "unsafe_id"] {
            assert!(exchange(&books, month_wire("detail", fault)).is_none(), "{fault}");
        }
        let discovery = parse_daemon_command(&["books", "slot", "show", "--book", "bk_gas",
            "--period", "2026-02"]).unwrap().unwrap();
        let discovery_wire = |fault: &str| {
            let selection = |at: &str, approved: &str| {
                let mut row = BTreeMap::from([
                    ("outbox_at".into(), JsonValue::string(at)),
                    ("approved_digest".into(), JsonValue::string(approved)),
                ]);
                if fault != "missing_export" {
                    let export = match fault {
                        "duplicate_export" => "c".repeat(64),
                        "bad_export" => "0".repeat(64),
                        _ if approved == pin => "d".repeat(64),
                        _ => "c".repeat(64),
                    };
                    row.insert("outbox_digest".into(), JsonValue::string(export));
                }
                JsonValue::Object(row)
            };
            let mut cuts = vec![selection(anchor, &ledger), selection(anchor, &pin)];
            match fault {
                "empty" => cuts.clear(),
                "missing_original" => { cuts.remove(0); }
                "duplicate" => cuts[0] = selection(&ledger, &pin),
                "stale" => cuts.reverse(),
                "bad_anchor" => cuts[0] = selection("anc_1", &ledger),
                "bad_pin" => cuts[0] = selection(anchor, "not-a-digest"),
                "zero" => cuts[0] = selection(anchor, &"0".repeat(64)),
                "ledger" => cuts[0] = selection(&ledger, &ledger),
                _ => {}
            }
            let scope = JsonValue::Object(BTreeMap::from([
                ("book".into(), JsonValue::string(if fault == "book" { "bk_oil" } else { "bk_gas" })),
                ("entity".into(), JsonValue::string(if fault == "owner" { "OilCo" } else { "GasCo" })),
            ]));
            // A correction with no journal entries still has a predecessor.
            let correction = JsonValue::Object(BTreeMap::from([
                ("generation".into(), JsonValue::unsigned(1)),
                ("workpaper_digest".into(), JsonValue::string(&pin)),
                ("workpaper".into(), JsonValue::string("wkp_new")),
                ("ledger".into(), JsonValue::string("1".repeat(64))),
                ("approval".into(), JsonValue::string("approved_new")),
                ("replaces".into(), JsonValue::string(if fault == "wrong_prior" { &pin } else { &ledger })),
                ("postings".into(), JsonValue::Array(vec![])),
                ("accounts".into(), if fault == "bad_accounts" { JsonValue::Null } else { JsonValue::Array(vec![]) }),
            ]));
            let mut fields = BTreeMap::from([
                ("world".into(), JsonValue::string("sim.w7kq2ma.3e81c0d9")),
                ("synthetic".into(), JsonValue::Bool(true)),
                ("basis_state".into(), JsonValue::string("ShadowUncertified")),
                ("package_digest".into(), JsonValue::string("f".repeat(64))),
                ("scope".into(), scope),
                ("currency".into(), JsonValue::string(if fault == "currency" { "CAD" } else { "USD" })),
                ("period".into(), JsonValue::string(if fault == "period" { "2026-01" } else { "2026-02" })),
                ("workpaper_digest".into(), JsonValue::string(&pin)),
                ("workpaper".into(), JsonValue::string("wkp_new")),
                ("ledger".into(), JsonValue::string("1".repeat(64))),
                ("approval".into(), JsonValue::string("approved_new")),
                ("receipts".into(), JsonValue::Array(vec![])),
                ("active_keys".into(), JsonValue::Array(vec![])),
                ("corrections".into(), JsonValue::Array(vec![correction])),
                ("outbox_cuts".into(), JsonValue::Array(cuts)),
            ]);
            if fault == "missing_correction" { fields.remove("corrections"); }
            if fault == "stale_current" { fields.insert("approval".into(), JsonValue::string("approved_old")); }
            if fault == "stray" { fields.insert("outbox_digest".into(), JsonValue::string(&pin)); }
            wire(&Envelope::result(discovery.verb, None, Mode::Gym, fields).unwrap(), 0)
        };
        for valid in ["reprice", "ledger"] {
            let reply = discovery_wire(valid);
            let original = reply.get("envelope").unwrap().clone();
            let outcome = exchange(&discovery, reply).unwrap();
            assert_eq!(Envelope::decode_line(&outcome.envelope_line).unwrap().to_value().unwrap(), original);
            let mut lines = outcome.human.lines();
            assert_eq!(lines.next(), Some("message"));
            assert!(lines.next().unwrap().contains("sim.w7kq2ma.3e81c0d9"));
            let first = if valid == "ledger" { ledger.as_str() } else { anchor };
            // Neither approval posted. The initial cut has no locator in
            // discovery and must never borrow its successor's identity.
            for (label, at, paper, export) in [
                ("Original · new receipts 0 · active 0", first, &ledger, "c".repeat(64)),
                ("Correction 1 · workpaper wkp_new · approval approved_new · new receipts 0 · active 0 · no account changes",
                 anchor, &pin, "d".repeat(64)),
            ] {
                assert_eq!(lines.next(), Some(label));
                let mut words = lines.next().unwrap().split_ascii_whitespace();
                assert_eq!(words.next(), Some("fpline"));
                assert_eq!(words.next_back(), Some("--human"));
                let command = parse_daemon_command(&words.collect::<Vec<_>>()).unwrap().unwrap();
                assert_eq!(command.verb, "books.slot.show");
                assert_eq!(command.args.len(), 5);
                for (name, value) in [("book", "bk_gas"), ("period", "2026-02"),
                    ("outbox_at", at), ("approved_digest", paper.as_str()), ("outbox_digest", export.as_str())] {
                    assert_eq!(command.args[name].as_str(), Some(value));
                }
            }
            assert!(lines.next().is_none());
        }
        for fault in ["empty", "duplicate", "stale", "bad_anchor", "bad_pin", "zero", "book", "owner",
            "period", "currency", "stray", "missing_export", "duplicate_export", "bad_export",
            "missing_original", "wrong_prior", "missing_correction", "bad_accounts", "stale_current"] {
            assert!(exchange(&discovery, discovery_wire(fault)).is_none(), "{fault}");
        }
        for kind in ["station", "billing", "ledger", "combined"] {
            let recorded = if kind == "ledger" { ledger.as_str() } else { anchor };
            let request = parse_daemon_command(&["books", "slot", "show", "--book", "bk_gas",
                "--period", "2026-02", "--outbox-at", recorded, "--approved-digest", &pin]).unwrap().unwrap();
            assert!(exchange(&request, month_wire(kind, "matching")).is_some(), "{kind}");
            assert!(exchange(&request, month_wire(kind, "operator")).is_some(), "{kind}");
            assert!(exchange(&discovery, month_wire(kind, "matching")).is_none());
            for fault in ["approval", "recorded", "period", "outbox", "anchor", "unexpected",
                "owner", "unsigned", "bad_tag", "public", "live", "mode"] {
                assert!(exchange(&request, month_wire(kind, fault)).is_none(), "{kind} {fault}");
            }
            if kind == "combined" {
                assert!(exchange(&request, month_wire(kind, "mixed")).is_none());
            }
            if kind == "billing" {
                assert!(exchange(&request, month_wire(kind, "source")).is_none());
            }
            if kind == "ledger" {
                assert!(exchange(&request, month_wire(kind, "ledger")).is_none());
            }
        }
        let coverage_cmd = ["survey", "coverage", "show", "main", "--year=2025",
            "--company-id", "C001060", "--as-of", "anc_0000000000000007"];
        assert!(needs_catalog_for_parse(&coverage_cmd));
        let coverage_inv = parse_daemon_command(&coverage_cmd).unwrap().unwrap();
        let coverage_wire = |system: &str, cid: &str, year, n, state: &str, promoted| {
            let windows = (0..n).map(|i| {
                let quarter = i % 5;
                let window = JsonValue::Object(BTreeMap::from([
                    ("year".into(), JsonValue::unsigned(2023 + i / 5)),
                    ("kind".into(), JsonValue::string(if quarter == 0 { "annual" } else { "quarter" })),
                    ("quarter".into(), if quarter == 0 { JsonValue::Null } else { JsonValue::unsigned(quarter) }),
                ]));
                JsonValue::Object(BTreeMap::from([("window".into(), window)]))
            }).collect();
            let panel = JsonValue::Object(BTreeMap::from([
                ("system".into(), JsonValue::string(system)),
                ("company_id".into(), JsonValue::string(cid)),
                ("coverage_rule_state".into(), JsonValue::string(state)),
                ("last_complete_year".into(), JsonValue::unsigned(2025)),
                ("windows".into(), JsonValue::Array(windows)),
            ]));
            let cut = "anc_0000000000000007";
            let data = BTreeMap::from([
                ("input_anchor".into(), JsonValue::string(cut)),
                ("case_year".into(), JsonValue::unsigned(year)),
                ("qualified".into(), JsonValue::Bool(true)),
                ("assured".into(), JsonValue::Bool(false)),
                ("system_slot_promoted".into(), JsonValue::Bool(promoted)),
                ("coverage".into(), panel),
            ]);
            wire(&Envelope::result("survey.coverage.show", Some(cut.into()), Mode::Shadow, data).unwrap(), 0)
        };
        assert!(exchange(&coverage_inv, coverage_wire("main", "C001060", 2025, 15, "qualified", false)).is_some());
        let mut duplicate = coverage_wire("main", "C001060", 2025, 15, "qualified", false);
        let mut cur = &mut duplicate;
        for name in ["envelope", "data", "coverage", "windows"] {
            let JsonValue::Object(map) = cur else { panic!("missing field {name}") };
            cur = map.get_mut(name).unwrap();
        }
        let JsonValue::Array(rows) = cur else { panic!("missing windows") };
        rows[2] = rows[1].clone();
        assert!(exchange(&coverage_inv, duplicate).is_none());
        for bad in [
            coverage_wire("other", "C001060", 2025, 15, "qualified", false),
            coverage_wire("main", "C000581", 2025, 15, "qualified", false),
            coverage_wire("main", "C001060", 2024, 15, "qualified", false),
            coverage_wire("main", "C001060", 2025, 14, "qualified", false),
            coverage_wire("main", "C001060", 2025, 15, "provisional", false),
            coverage_wire("main", "C001060", 2025, 15, "qualified", true),
        ] {
            assert!(exchange(&coverage_inv, bad).is_none());
        }
        let pin = "a".repeat(64);
        let cmd = ["oracle", "verify", "OR-A", "--oracle-version=1", "--expected-digest", &pin];
        assert!(needs_catalog_for_parse(&cmd));
        let check = parse_daemon_command(&cmd).unwrap().unwrap();
        assert_eq!(check.verb, "oracle.verify");
        assert_eq!(check.args["oracle_version"], JsonValue::unsigned(1));
        let current = parse_daemon_command(&["oracle", "verify", "OR-A"]).unwrap().unwrap();
        let historical = BTreeMap::from([
            ("oracle_id".to_owned(), JsonValue::string("OR-A")),
            ("oracle_version".into(), JsonValue::unsigned(1)),
            ("record_digest".into(), JsonValue::string(&pin)),
            ("inputs_digest".into(), JsonValue::string("b".repeat(64))),
            ("outputs_digest".into(), JsonValue::string("c".repeat(64))),
            ("index_digest".into(), JsonValue::string("d".repeat(64))),
            ("expected_digest_matched".into(), JsonValue::Bool(true)),
            ("status".into(), JsonValue::string("tombstoned")),
            ("tombstoned_by_version".into(), JsonValue::unsigned(2)),
        ]);
        let verified = |data| wire(&Envelope::result("oracle.verify", None, Mode::Shadow, data).unwrap(), 0);
        assert!(exchange(&check, verified(historical.clone())).is_some());
        for (k, v) in [
            ("oracle_id", JsonValue::string("OR-B")),
            ("oracle_version", JsonValue::unsigned(2)),
            ("record_digest", JsonValue::string("e".repeat(64))),
            ("outputs_digest", JsonValue::string("bad")),
            ("expected_digest_matched", JsonValue::Bool(false)),
            ("tombstoned_by_version", JsonValue::unsigned(1)),
        ] {
            let mut wrong = historical.clone();
            wrong.insert(k.into(), v);
            assert!(exchange(&check, verified(wrong)).is_none(), "{k}");
        }
        let mut latest = historical;
        latest.insert("expected_digest_matched".into(), JsonValue::Bool(false));
        assert!(exchange(&current, verified(latest.clone())).is_none());
        latest.insert("status".into(), JsonValue::string("active"));
        latest.insert("tombstoned_by_version".into(), JsonValue::Null);
        assert!(exchange(&current, verified(latest)).is_some());
        for suffix in [
            vec![], vec!["OR-A", "OR-B"], vec!["OR-A", "--path", "/tmp"],
            vec!["OR-A", "--oracle-version", "0"], vec!["OR-A", "--oracle-version", "4294967296"],
            vec!["OR-A", "--oracle-version", "1", "--oracle-version=2"],
            vec!["OR-A", "--expected-digest", "abc"],
            vec!["OR-A", "--expected-digest", &pin, "--expected-digest", &pin],
        ] {
            let mut bad = vec!["oracle", "verify"];
            bad.extend(suffix);
            assert!(parse_daemon_command(&bad).is_err(), "{bad:?}");
        }

        let anchor = "anc_0000000000000007";
        let other = "anc_0000000000000008";
        let result = |verb, id: &str| Envelope::result(verb, Some(id.into()), Mode::Shadow, BTreeMap::new()).unwrap();
        for words in [
            vec!["firm", "ladder", "show", "--cid", "C000516", "--as-of", "2026Q4", "--anchor", anchor],
            vec!["firm", "event", "list", "--cid", "C000516", "--horizon", "36m", "--as-of", anchor],
        ] {
            let call = parse_daemon_command(&words).unwrap().unwrap();
            assert!(exchange(&call, wire(&result(call.verb, anchor), 0)).is_some());
            assert!(exchange(&call, wire(&result(call.verb, other), 0)).is_none());
        }
        let right = result("anchor.show", anchor);
        let accepted = exchange(&inv, wire(&right, 0)).unwrap();
        assert_eq!(accepted.envelope_line, right.encode_line().unwrap());
        assert_eq!(accepted.exit, ExitCode::Ok);
        assert_eq!(accepted.human, "message");
        for invalid in [wire(&result("doctor.run", anchor), 0), wire(&result("anchor.show", other), 0),
            wire(&result("service.wire", anchor), 0), wire(&right, 1), wire(&right, 3)] {
            assert!(exchange(&inv, invalid).is_none());
        }
        let JsonValue::Object(fields) = wire(&right, 0) else { unreachable!() };
        for (field, value) in [("extra", JsonValue::Null), ("human", JsonValue::Bool(false)),
            ("exit", JsonValue::string("0"))] {
            let mut bad = fields.clone();
            bad.insert(field.into(), value);
            assert!(exchange(&inv, JsonValue::Object(bad)).is_none());
        }
        for (verb, code, exit) in [("service.wire", 305, 7), ("service.wire", 201, 2),
            ("service.dispatch", 201, 2), ("anchor.show", 561, 6)] {
            let refusal = Refusal::new(code, "Rejected", "Request refused.", vec![], vec![]).unwrap();
            let rejected = Envelope::from_outcome(verb, None, Mode::Shadow, Err(refusal)).unwrap();
            let out = exchange(&inv, wire(&rejected, exit)).unwrap();
            assert_eq!(out.exit as u64, exit);
            assert_eq!(out.envelope_line, rejected.encode_line().unwrap());
            assert!(exchange(&inv, wire(&rejected, 0)).is_none());
        }
        inv.verb = "anchor.diff";
        inv.args = BTreeMap::from([("from".into(), JsonValue::string(anchor)), ("to".into(), JsonValue::string(other))]);
        let diff = |from: &str, to: &str| Envelope::result("anchor.diff", Some(other.into()), Mode::Shadow,
            BTreeMap::from([("from_anchor".into(), JsonValue::string(from)), ("to_anchor".into(), JsonValue::string(to))])).unwrap();
        assert!(exchange(&inv, wire(&diff(anchor, other), 0)).is_some());
        assert!(exchange(&inv, wire(&diff(other, other), 0)).is_none());
        assert!(exchange(&inv, wire(&diff(anchor, anchor), 0)).is_none());
        inv.args.insert("to".into(), JsonValue::string("latest"));
        assert!(exchange(&inv, wire(&diff(anchor, other), 0)).is_some());

        inv.verb = "survey.vintage.get";
        inv.args = BTreeMap::from([("anchor".into(), JsonValue::string(anchor)),
            ("cut_seq".into(), JsonValue::unsigned(7))]);
        let vintage = |id: &str, label: &str, seq: JsonValue| {
            let fields = BTreeMap::from([
                ("input_basis".into(), JsonValue::string("supplied_bundle")),
                ("read_label".into(), JsonValue::string(label)),
                ("resolution".into(), JsonValue::string("empty")),
                ("cut_seq".into(), seq),
            ]);
            wire(&Envelope::result("survey.vintage.get", Some(id.into()), Mode::Shadow, fields).unwrap(), 0)
        };
        let op = "operational_as_known_at";
        let historical = "historical_public_reconstruction";
        assert!(exchange(&inv, vintage(anchor, op, JsonValue::unsigned(7))).is_some());
        assert!(exchange(&inv, vintage(other, op, JsonValue::unsigned(7))).is_none());
        assert!(exchange(&inv, vintage(anchor, op, JsonValue::unsigned(8))).is_none());
        assert!(exchange(&inv, vintage(anchor, historical, JsonValue::Null)).is_none());
        inv.args.insert("read_mode".into(), JsonValue::string("historical"));
        assert!(exchange(&inv, vintage(anchor, historical, JsonValue::Null)).is_some());
        assert!(exchange(&inv, vintage(anchor, op, JsonValue::unsigned(7))).is_none());

        let fact = format!("ff_{pin}");
        inv.args = BTreeMap::from([("anchor".into(), JsonValue::string(anchor)),
            ("fact_id".into(), JsonValue::string(&fact))]);
        let retained = |id: &str, name: &str, basis: &str, label: &str, cut: JsonValue| {
            let mut fields = BTreeMap::from([
                ("input_basis".into(), JsonValue::string(basis)),
                ("read_label".into(), JsonValue::string(label)),
                ("fact_id".into(), JsonValue::string(name)),
                ("fact_digest".into(), JsonValue::string(&pin)),
                ("issuer_vintage".into(), json::parse(br#"{"kind":"originally_filed","revision":null}"#).unwrap()),
                ("cut_unix_secs".into(), cut),
            ]);
            for k in ["raw_sha256", "raw_cas_blake3", "fact_cas_blake3", "admission_cas_blake3", "availability_witness_cas_blake3"] {
                fields.insert(k.into(), JsonValue::string(&pin));
            }
            wire(&Envelope::result("survey.vintage.get", Some(id.into()), Mode::Shadow, fields).unwrap(), 0)
        };
        let exact = "exact_admission";
        let basis = "retained_filing";
        assert!(exchange(&inv, retained(anchor, &fact, basis, exact, JsonValue::Null)).is_some());
        assert!(exchange(&inv, retained(other, &fact, basis, exact, JsonValue::Null)).is_none());
        assert!(exchange(&inv, retained(anchor, "ff_other", basis, exact, JsonValue::Null)).is_none());
        assert!(exchange(&inv, retained(anchor, &fact, "supplied_bundle", exact, JsonValue::Null)).is_none());
        inv.args.insert("cut_unix_secs".into(), JsonValue::unsigned(12));
        assert!(exchange(&inv, retained(anchor, &fact, basis, op, JsonValue::unsigned(12))).is_some());
        assert!(exchange(&inv, retained(anchor, &fact, basis, op, JsonValue::unsigned(13))).is_none());
        assert!(exchange(&inv, retained(anchor, &fact, basis, exact, JsonValue::unsigned(12))).is_none());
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
    fn crosswalk_comparison_requires_one_history_and_two_unambiguous_identifiers() {
        let get = ["alignment", "xwalk", "get", "ferc_cid:C001060", "--compare-to", "phmsa_opid:47"];
        let mut words = get.to_vec();
        assert!(parse_daemon_command(&words).is_err());
        words.extend(["--history-id", "admitted", "--policy-id", "viewer", "--cut-unix-secs", "1790000000"]);
        let request = parse_daemon_command(&words).unwrap().unwrap();
        assert_eq!(request.args["scheme"].as_str(), Some("ferc_cid"));
        assert_eq!(request.args["identifier"].as_str(), Some("C001060"));
        assert_eq!(request.args["compare_to"].as_str(), Some("phmsa_opid:47"));
        for flag in ["--identifier", "--link-id", "--name", "--compare-to", "--history-id"] {
            let mut duplicate = words.clone();
            duplicate.extend([flag, "ferc_cid:C000101"]);
            assert!(parse_daemon_command(&duplicate).is_err());
        }
        let explain = ["alignment", "xwalk", "explain", "link-a", "--history-id", "admitted"];
        let call = parse_daemon_command(&explain).unwrap().unwrap();
        assert_eq!(call.args["link_id"].as_str(), Some("link-a"));
    }

    #[test]
    fn lineage_comparison_keeps_its_subjects_disclosure_and_pinned_detail_cut() {
        let pin = "d".repeat(64);
        let args = ["ratebase", "known-answer", "run", "KA-RB-01R",
            "--mapping-id", "filings", "--workpaper-id=book", "--policy-id", "policy", "--history-id", "respondents",
            "--cut-unix-secs", "1785542400", "--cid", "C000101", "--as-of", "anc_123",
            "--comparison-digest", &pin, "--disclosure-use", r#"{"form":"typed_value"}"#];
        let request = parse_daemon_command(&args).unwrap().unwrap();
        assert_eq!(request.verb, "ratebase.known_answer");
        assert_eq!(request.args["company_id"].as_str(), Some("C000101"));
        assert_eq!(request.args["workpaper_id"].as_str(), Some("book"));
        assert_eq!(request.args["history_id"].as_str(), Some("respondents"));
        assert_eq!(request.args["mapping_id"].as_str(), Some("filings"));
        assert_eq!(request.args["comparison_digest"].as_str(), Some(pin.as_str()));
        assert_eq!(request.args["disclosure_use"].get("form").and_then(JsonValue::as_str), Some("typed_value"));
        for invalid in [
            vec!["KA-RB-01", "--workpaper-id", "book"],
            vec!["KA-RB-01R", "--comparison-digest", &pin],
            vec!["KA-RB-01R", "--as-of", "anc_123", "--comparison-digest", "wrong"],
            vec!["KA-RB-01R", "--disclosure-use", "[]"],
            vec!["KA-RB-01R", "--disclosure-use", "{}", "--disclosure-use", "{}"],
        ] {
            let mut cmd = vec!["ratebase", "known-answer", "run"];
            cmd.extend(invalid);
            assert!(parse_daemon_command(&cmd).is_err());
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
    fn historical_notice_roster_round_trips_without_a_caller_selected_year() {
        let catalog = crate::catalog::build(&fpline_verbs::StackSnapshot::embedded().unwrap()).unwrap();
        let oracle = "ca".repeat(32);
        let argv = ["fpline", "ratebase", "known-answer", "run", "KA-RB-02",
            "--stage", "historical", "--oracle", &oracle,
            "--as-of", "anc_0000000000000042", "--allow-older-cut"].map(str::to_owned);
        let parsed = catalog.parse_cli(&argv).unwrap();
        let rendered = catalog.render_argv(&parsed).unwrap();
        let call = super::parse_daemon_command(
            &rendered.iter().skip(1).map(String::as_str).collect::<Vec<_>>(), &catalog,
        ).unwrap().unwrap();
        assert_eq!(call.verb, "ratebase.known_answer");
        assert_eq!(call.args, parsed.into_arguments());
        assert_eq!(call.args["stage"].as_str(), Some("historical"));
        assert_eq!(call.args["oracle"].as_str(), Some(oracle.as_str()));
        assert_eq!(call.args["allow_older_cut"], JsonValue::Bool(true));
        assert!(!call.args.contains_key("index_year"));
        for operand in ["--versions=[]", "--expected-multiplier=1.014290", "--monthly-values=[]"] {
            assert!(super::parse_daemon_command(&["ratebase", "known-answer", "run", "KA-RB-02",
                "--stage=historical", operand], &catalog).is_err());
        }
    }

    #[test]
    fn firm_ladder_quarter_and_knowledge_cut_are_independent() {
        let catalog = crate::catalog::build(&fpline_verbs::StackSnapshot::embedded().unwrap()).unwrap();
        let base = ["firm", "ladder", "show", "--cid", "C000516", "--as-of", "2026Q4"];
        for extra in [
            vec![],
            vec!["--vintage-policy=latest-at-cut"],
            vec!["--anchor", "anc_0000000000000042", "--vintage-policy", "originally-filed"],
        ] {
            let words = base.iter().copied().chain(extra).collect::<Vec<_>>();
            assert!(super::needs_catalog_for_parse(&words));
            assert!(super::parse_daemon_command_fast(&words).unwrap().is_none());
            let call = super::parse_daemon_command(&words, &catalog).unwrap().unwrap();
            assert_eq!(call.verb, "firm.ladder.show");
            assert_eq!(call.args["cid"].as_str(), Some("C000516"));
            assert_eq!(call.args["as_of"].as_str(), Some("2026Q4"));
            let argv = std::iter::once("fpline").chain(words).map(str::to_owned).collect::<Vec<_>>();
            let parsed = catalog.parse_cli(&argv).unwrap();
            let rendered = catalog.render_argv(&parsed).unwrap();
            let replay = super::parse_daemon_command(
                &rendered.iter().skip(1).map(String::as_str).collect::<Vec<_>>(), &catalog,
            ).unwrap().unwrap();
            assert_eq!(replay.args, parsed.into_arguments());
            assert_eq!(replay.args, call.args);
        }
        for n in [3, 5] {
            assert!(super::parse_daemon_command(&base[..n], &catalog).is_err());
        }
        for quarter in ["2026Q0", "2026Q5", "0000Q1", "2026q4", "2026-10-01", "anc_0000000000000042", "２０Q1"] {
            let mut invalid = base;
            invalid[6] = quarter;
            assert!(super::parse_daemon_command(&invalid, &catalog).is_err(), "{quarter}");
        }
        for option in ["--cid=C000060", "--as-of=2026Q3", "--vintage-policy=2026-10-01",
            "--anchor=bad", "--source=ebb.ioc", "--key=secret", "--horizon=36m", "--grant=allow",
            "--term=3", "--mdq=500", "--parent=claim", "--document=/tmp/doc", "--disclosure-use={}"] {
            let mut invalid = base.to_vec();
            invalid.push(option);
            assert!(super::parse_daemon_command(&invalid, &catalog).is_err(), "{option}");
        }
    }

    #[test]
    fn firm_reads_round_trip_only_admitted_selectors() {
        let catalog = crate::catalog::build(&fpline_verbs::StackSnapshot::embedded().unwrap()).unwrap();
        let id = format!("cr_{}", "ab".repeat(32));
        for words in [
            vec!["firm", "right", "show", id.as_str()],
            vec!["firm", "event", "list", "--cid=C000060", "--horizon", "36m",
                 "--as-of=anc_0000000000000042", "--vintage-policy", "2026-10-01", "--row-offset=1", "--limit=1"],
        ] {
            assert!(super::needs_catalog_for_parse(&words));
            assert!(super::parse_daemon_command_fast(&words).unwrap().is_none());
            let call = super::parse_daemon_command(&words, &catalog).unwrap().unwrap();
            let argv = std::iter::once("fpline").chain(words).map(str::to_owned).collect::<Vec<_>>();
            let parsed = catalog.parse_cli(&argv).unwrap();
            let rendered = catalog.render_argv(&parsed).unwrap();
            let replay = super::parse_daemon_command(
                &rendered.iter().skip(1).map(String::as_str).collect::<Vec<_>>(), &catalog,
            ).unwrap().unwrap();
            assert_eq!(replay.args, parsed.into_arguments());
            assert_eq!(replay.args, call.args);
            if call.verb == "firm.event.list" {
                assert_eq!(call.args["cid"], JsonValue::string("C000060"));
                assert_eq!(call.args["row_offset"], JsonValue::unsigned(1));
            } else {
                assert_eq!(call.verb, "firm.right.show");
                assert_eq!(call.args["right_id"], JsonValue::string(&id));
            }
        }
        for extra in ["--cid=C000516", "--company-id=C000516", "--horizon=12m", "--row-offset=1",
            "--limit=257", "--limit=0", "--vintage-policy=2026-05-01", "--as-of=anc_bad",
            "--mdq=1", "--source=/tmp/index", "--key=fake", "--grant=allow"] {
            let invalid = ["firm", "event", "list", "--cid=C000060", "--horizon=36m", extra];
            assert!(super::parse_daemon_command(&invalid, &catalog).is_err(), "{extra}");
        }
        for invalid in [
            vec!["firm", "event", "list", "--cid=C60", "--horizon=36m"],
            vec!["firm", "event", "list", "--cid=C000060", "--horizon=0m"],
            vec!["firm", "event", "list", "--cid=C000060", "--horizon=36d"],
            vec!["firm", "right", "show", "cr_1"],
            vec!["firm", "right", "show", &id, "--rows=[]"],
        ] {
            assert!(super::parse_daemon_command(&invalid, &catalog).is_err(), "{invalid:?}");
        }
    }

    #[test]
    fn legal_show_round_trips_the_pinned_history_page_and_signed_time_selectors() {
        let fact = format!("lf_{}", "ab".repeat(32));
        let anchor = "anc_0000000000000042";
        let catalog = crate::catalog::build(&fpline_verbs::StackSnapshot::embedded().unwrap()).unwrap();
        let words = ["legal", "show", fact.as_str(), "--history", "--as-of", anchor,
            "--as-known=-120", "--as-effective", "-900", "--limit=128", "--row-offset", "64"];
        assert!(super::needs_catalog_for_parse(&words));
        assert!(super::parse_daemon_command_fast(&words).unwrap().is_none());
        let call = super::parse_daemon_command(&words, &catalog).unwrap().unwrap();
        assert_eq!(call.verb, "legal.show");
        assert_eq!(call.args["legal_fact_id"], JsonValue::string(&fact));
        assert_eq!(call.args["history"], JsonValue::Bool(true));
        assert_eq!(call.args["as_of"], JsonValue::string(anchor));
        assert_eq!(call.args["as_known"], JsonValue::Number("-120".into()));
        assert_eq!(call.args["as_effective"], JsonValue::Number("-900".into()));
        assert_eq!(call.args["limit"], JsonValue::unsigned(128));
        assert_eq!(call.args["row_offset"], JsonValue::unsigned(64));
        let argv = std::iter::once("fpline").chain(words).map(str::to_owned).collect::<Vec<_>>();
        let parsed = catalog.parse_cli(&argv).unwrap();
        let rendered = catalog.render_argv(&parsed).unwrap();
        let replay = super::parse_daemon_command(
            &rendered.iter().skip(1).map(String::as_str).collect::<Vec<_>>(), &catalog,
        ).unwrap().unwrap();
        assert_eq!(replay.args, parsed.into_arguments());
        assert_eq!(replay.args, call.args);
        let direct = super::parse_daemon_command(&["legal", "show", &fact, "--peer-uid=501"], &catalog)
            .unwrap().unwrap();
        assert_eq!(direct.peer_uid, 501);
        assert_eq!(direct.args, BTreeMap::from([("legal_fact_id".into(), JsonValue::string(fact))]));
    }

    #[test]
    fn legal_show_rejects_ambiguous_cuts_and_caller_supplied_exposure_data() {
        let catalog = crate::catalog::build(&fpline_verbs::StackSnapshot::embedded().unwrap()).unwrap();
        let fact = format!("lf_{}", "cd".repeat(32));
        let invalid: &[&[&str]] = &[
            &[], &["RC-1"], &["lf_short"], &[&fact, &fact],
            &[&fact, "--calendar-json={}"], &[&fact, "--status=final"],
            &[&fact, "--limit=1"], &[&fact, "--history", "--limit=0"],
            &[&fact, "--history", "--limit=129"], &[&fact, "--history", "--limit=1.5"],
            &[&fact, "--as-known=-1", "--as-known=2"], &[&fact, "--as-effective=1.25"],
            &[&fact, "--as-known=9223372036854775808"], &[&fact, "--row-offset=-1"],
            &[&fact, "--history", "--row-offset=1"], &[&fact, "--as-of=anc_0000000000000001", "--row-offset=1"],
        ];
        for suffix in invalid {
            let mut words = vec!["legal", "show"];
            words.extend_from_slice(suffix);
            assert!(super::parse_daemon_command(&words, &catalog).is_err(), "{words:?}");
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
    fn recovery_catalog_commands_keep_the_selected_host_digest_and_boolean_options() {
        let catalog = crate::catalog::build(&fpline_verbs::StackSnapshot::embedded().unwrap()).unwrap();
        let pin = JsonValue::string("0123456789abcdef".repeat(4));
        let id = JsonValue::string("erb_0123456789abcdef");
        let path = JsonValue::string("backup host/slot=2 ");
        let anchor = JsonValue::string("anc_0000000000000001");
        for enabled in [false, true] {
            for (verb, mut args) in [
                ("replay.bundle.check", BTreeMap::from([
                    ("anchor".into(), anchor.clone()), ("destination".into(), path.clone()),
                    ("include_blinding_vault".into(), JsonValue::Bool(enabled)),
                ])),
                ("replay.bundle.prepare", BTreeMap::from([
                    ("key".into(), JsonValue::string("fpline1:sho.deplocal.1:erb:m0:prepare:FY2025:g0")),
                    ("anchor".into(), anchor.clone()), ("destination".into(), path.clone()),
                    ("include_blinding_vault".into(), JsonValue::Bool(enabled)),
                ])),
                ("replay.bundle.show", BTreeMap::from([
                    ("erb_id".into(), id.clone()), ("destination".into(), path.clone()),
                    ("expected_digest".into(), pin.clone()),
                ])),
                ("replay.bundle.verify", BTreeMap::from([
                    ("erb_id".into(), id.clone()), ("destination".into(), path.clone()),
                    ("expected_digest".into(), pin.clone()), ("verify_rebuild".into(), JsonValue::Bool(enabled)),
                ])),
                ("replay.restore.run", BTreeMap::from([
                    ("key".into(), JsonValue::string("fpline1:sho.deplocal.1:erb:m0:restore:FY2025:g0")),
                    ("digest".into(), id.clone()), ("source_dir".into(), path.clone()),
                    ("expected_digest".into(), pin.clone()), ("target".into(), JsonValue::string("empty host")),
                ])),
            ] {
                let cmd = catalog.validate_input(verb, args.clone()).unwrap();
                let rendered = catalog.render_argv(&cmd).unwrap();
                let words: Vec<_> = rendered[1..].iter().map(String::as_str).collect();
                let parsed = parse_daemon_command_fast(&words).unwrap().unwrap();
                assert_eq!(parsed.verb, verb);
                let key = args.remove("key");
                assert_eq!(parsed.idempotency_key.as_deref(), key.as_ref().and_then(JsonValue::as_str));
                assert_eq!(parsed.args, args, "{rendered:?}");
            }
        }
    }

    #[test]
    fn recovery_cli_refuses_overwritten_pins_and_redirected_paths() {
        for tail in [
            vec!["bundle", "show", "first", "--erb-id", "second"],
            vec!["bundle", "verify", "--digest=first", "--digest", "second"],
            vec!["bundle", "verify", "--verify-rebuild", "--verify-rebuild=false"],
            vec!["bundle", "verify", "--verify-rebuild=maybe"],
            vec!["bundle", "prepare", "--cut", "first", "--anchor=second"],
            vec!["bundle", "check", "--destination=one", "--destination", "two"],
            vec!["restore", "run", "first", "--digest", "second"],
            vec!["restore", "run", "--source-dir", "one", "--source-dir=two"],
            vec!["restore", "run", "--target=one", "--target", "two"],
            vec!["restore", "run", "--target", "--source-dir", "backup"],
            vec!["restore", "run", "--expected-digest", "first", "--expected-digest=second"],
        ] {
            let words = ["replay"].into_iter().chain(tail).collect::<Vec<_>>();
            assert!(parse_daemon_command_fast(&words).is_err(), "{words:?}");
        }
        let parsed = parse_daemon_command_fast(&[
            "replay", "bundle", "verify", "erb_0123456789abcdef", "--verify-rebuild", "--destination=backup",
        ]).unwrap().unwrap();
        assert_eq!(parsed.args["destination"], JsonValue::string("backup"));
        assert_eq!(parsed.args["verify_rebuild"], JsonValue::Bool(true));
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
    fn invoice_batches_use_catalog_objects_and_a_pinned_source_read() {
        let mut words = vec!["tariff", "ceiling", "run", "--movement=oil", "--index-year=2025",
            r#"--invoice-batch={"lines":[]}"#];
        assert!(parse_daemon_command(&words).is_err());
        words.push("--as-of=anc_0000000000000001");
        let call = parse_daemon_command(&words).unwrap().unwrap();
        assert_eq!(call.args["invoice_batch"].get("lines"), Some(&JsonValue::Array(vec![])));
        for extra in ["--invoice-batch={}", "--invoice-batch-file=other", "--require-rules=false", "--prior-units=1"] {
            let mut bad = words.clone();
            bad.push(extra);
            assert!(parse_daemon_command(&bad).is_err(), "{extra}");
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
    fn retained_vintage_and_bundle_inputs_are_disjoint() {
        let cmd = crate::catalog::build(&fpline_verbs::StackSnapshot::embedded().unwrap()).unwrap();
        let fact = format!("ff_{}", "a".repeat(64));
        let anchor = "anc_0000000000000002";
        let args = ["survey", "vintage", "get", "--fact-id", fact.as_str(), "--anchor", anchor, "--cut-unix-secs=-1"];
        let parsed = parse_daemon_command(&args).unwrap().unwrap();
        assert_eq!(parsed.args["fact_id"].as_str(), Some(fact.as_str()));
        assert_eq!(parsed.args["cut_unix_secs"], JsonValue::Number("-1".into()));
        assert_eq!(parsed.args["anchor"].as_str(), Some(anchor));
        for extra in [["--cut", anchor], ["--policy", "as_originally_filed"], ["--bundle", "{}"],
                      ["--as-of", "0"], ["--source-key", "ferc.form2"], ["--fact-id", fact.as_str()]] {
            assert!(parse_daemon_command(&[args.as_slice(), &extra].concat()).is_err(), "{extra:?}");
        }
        assert!(parse_daemon_command(&args[..5]).is_err());
        assert!(parse_daemon_command(&["survey", "vintage", "get", "--fact-id", "x", "--anchor", anchor]).is_err());
        let question = parse_daemon_command(&["question", "run", "Q-DATA-02", "--fact-id", &fact,
            "--as-of", anchor, "--cut-unix-secs=-1"]).unwrap().unwrap();
        assert_eq!(question.args["fact_id"], parsed.args["fact_id"]);
        assert_eq!(question.args["cut_unix_secs"], parsed.args["cut_unix_secs"]);
        let schema = cmd.input_schema("survey.vintage.get").unwrap();
        assert!(matches!(schema.get("oneOf"), Some(JsonValue::Array(options)) if options.len() == 2));
        let series = BTreeMap::from(["source_key","respondent_id","schedule","concept_or_line","period_key","as_of"]
            .map(|key| (key.to_owned(), JsonValue::string("sample"))));
        assert!(cmd.validate_input("survey.vintage.get", series.clone()).is_ok());
        for name in series.keys() {
            let mut missing = series.clone();
            missing.remove(name);
            assert!(cmd.validate_input("survey.vintage.get", missing).is_err(), "{name}");
        }
    }

    #[test]
    fn identity_question_preserves_issuer_spelling_times_and_disclosure_object() {
        let use_json = r#"{"venue":{"type":"internal","name":"internal-crosswalk"},"form":"typed_value","sources":[]}"#;
        let dir = std::env::temp_dir().join(format!("fpline-identity-use-{}-{}", std::process::id(),
            std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
        std::fs::create_dir(&dir).unwrap();
        let file = dir.join("use.json");
        std::fs::write(&file, use_json).unwrap();
        let path = file.to_str().unwrap();
        let base = ["question", "run", "Q-DATA-06", "--cid", "C000101", "--opid", "47",
            "--history-id", "f6-respondents", "--policy-id", "pol-w25", "--cut-unix-secs", "1735689600",
            "--valid-at-unix-secs=-1", "--as-of", "anc_0000000000000002"];
        let read = |extra: &[&str]| parse_daemon_command(&[base.as_slice(), extra].concat());
        let inline = read(&["--disclosure-use", use_json]).unwrap().unwrap();
        let from_file = read(&["--disclosure-use-file", path]).unwrap().unwrap();
        assert_eq!(inline.args, from_file.args);
        assert_eq!(inline.args["company_id"].as_str(), Some("C000101"));
        assert_eq!(inline.args["opid"].as_str(), Some("47"));
        assert_eq!(inline.args["cut_unix_secs"], JsonValue::unsigned(1735689600));
        assert_eq!(inline.args["valid_at_unix_secs"], JsonValue::Number("-1".into()));
        assert_eq!(inline.args["disclosure_use"], json::parse(use_json.as_bytes()).unwrap());
        assert!(read(&["--disclosure-use", use_json, "--disclosure-use-file", path]).is_err());
        assert!(read(&["--disclosure-use-file", path, "--disclosure-use", use_json]).is_err());
        assert!(read(&["--disclosure-use", "[]"]).is_err());
        assert!(read(&["--link-id", "other"]).is_err());
        assert!(parse_daemon_command(&["question", "run", "Q-AGENT-06", "--disclosure-use", use_json]).is_err());
    }

    #[test]
    fn question_selectors_have_one_catalog_and_one_binding_per_slot() {
        let catalog = crate::catalog::build(&fpline_verbs::StackSnapshot::embedded().unwrap()).unwrap();
        let words = ["question", "run", "Q-RATES-07", "--as-of=anc_0000000000000002",
            "--year=2024", "--company-id", "C000118"];
        assert!(needs_catalog_for_parse(&words));
        let parsed = parse_daemon_command(&words).unwrap().unwrap();
        let argv: Vec<_> = std::iter::once("fpline").chain(words).map(str::to_owned).collect();
        assert_eq!(parsed.args, catalog.parse_cli(&argv).unwrap().into_arguments());
        assert_eq!(parsed.args["year"], JsonValue::unsigned(2024));
        let alias = parse_daemon_command(&["question", "run", "--question-id=Q-RATES-07", "--cid", "C000118",
            "--as-of", "anc_0000000000000002", "--year", "2024", "--peer-uid", "501"]).unwrap().unwrap();
        assert_eq!(alias.args, parsed.args);
        for words in [
            vec!["question", "run", "Q-RATES-02", "--company-id=C001060", "--movement=synthetic-pct-movement",
                "--index-year=2026", "--screen-ref=rsc_0123456789abcdef"],
            vec!["question", "run", "Q-RATES-05", "--company-id=C001060", "--report-year=2025"],
            vec!["ratebase", "known-answer", "run", "KA-RB-04", "--company-id=C001060", "--report-year=2025"],
            vec!["question", "run", "Q-RATES-08", "--registration-id=fc_0123456789abcdef"],
        ] {
            let parsed = parse_daemon_command(&words).unwrap().unwrap();
            let argv: Vec<_> = std::iter::once("fpline").chain(words.iter().copied()).map(str::to_owned).collect();
            assert_eq!(parsed.args, catalog.parse_cli(&argv).unwrap().into_arguments());
            if parsed.args.contains_key("report_year") {
                assert_eq!(parsed.args["report_year"], JsonValue::unsigned(2025));
            }
            if parsed.args.contains_key("screen_ref") {
                let short = parse_daemon_command(&["question", "run", "Q-RATES-02", "--cid=C001060",
                    "--movement=synthetic-pct-movement", "--index-year=2026", "--screen=rsc_0123456789abcdef"]).unwrap().unwrap();
                assert_eq!(short.args, parsed.args);
            }
        }
        let coverage = parse_daemon_command(&["question", "list", "--milestone=M1", "--coverage"]).unwrap().unwrap();
        for feed in ["48.6", "crosswalk.identity", "ferc.552"] {
            let words = ["question", "run", "Q-DATA-01", "--feeds", feed];
            let parsed = parse_daemon_command(&words).unwrap().unwrap();
            let argv: Vec<_> = std::iter::once("fpline").chain(words).map(str::to_owned).collect();
            assert_eq!(parsed.args, catalog.parse_cli(&argv).unwrap().into_arguments());
            assert_eq!(parsed.args["feeds"], JsonValue::string(feed));
        }
        assert!(parse_daemon_command(&["question", "run", "Q-DATA-01", "--feeds", "15", "--feeds=16"]).is_err());
        assert_eq!(coverage.args["coverage"], JsonValue::Bool(true));
        assert_eq!(coverage.args["milestone"], JsonValue::string("M1"));
        for bad in [
            vec!["question", "run", "Q-RATES-07", "--question-id", "Q-RATES-02"],
            vec!["question", "run", "Q-RATES-07", "--year=2024", "--year", "2025"],
            vec!["question", "run", "Q-RATES-07", "--cid=C000118", "--company-id=C000119"],
            vec!["question", "run", "Q-RATES-07", "--year=wrong"],
            vec!["question", "run", "Q-RATES-07", "--yeer=2024"],
            vec!["question", "show", "Q-RATES-07", "--year=2024"],
        ] {
            assert!(parse_daemon_command(&bad).is_err(), "{bad:?}");
        }
    }

    #[test]
    fn log_page_options_agree_with_the_catalog_and_cannot_be_overwritten() {
        let snapshot = fpline_verbs::StackSnapshot::embedded().unwrap();
        let catalog = crate::catalog::build(&snapshot).unwrap();
        for words in [
            vec!["log", "show", "--context", "CELL-DEC", "--cursor", "cur_opaque", "--limit", "7", "--as-of", "anc_0000000000000001"],
            vec!["log", "show", "--context=CELL-DEC", "--cursor=cur_opaque", "--limit=7", "--as-of=anc_0000000000000001"],
        ] {
            let invocation = parse_daemon_command(&words).unwrap().unwrap();
            let argv: Vec<_> = std::iter::once("fpline").chain(words).map(str::to_owned).collect();
            assert_eq!(invocation.args["cursor"], JsonValue::string("cur_opaque"));
            assert_eq!(invocation.args["as_of"], JsonValue::string("anc_0000000000000001"));
            assert_eq!(invocation.args["limit"], JsonValue::unsigned(7));
            assert_eq!(catalog.parse_cli(&argv).unwrap().into_arguments(), invocation.args);
        }
        for words in [
            vec!["log", "show", "--cursor", "one", "--cursor=two"],
            vec!["log", "show", "--as-of", "anc_1"],
            vec!["log", "show", "--as-of=anc_0000000000000001", "--as-of", "anc_0000000000000002"],
            vec!["log", "show", "--context=CELL-FIL", "--batch=one", "--as-of=anc_0000000000000001"],
            vec!["log", "show", "--limit=1", "--limit", "2"],
            vec!["log", "show", "--cursor="],
            vec!["log", "show", "--cursor", "bad\nline"],
            vec!["log", "show", "--limit=-1"],
            vec!["log", "show", "--cursor", "--limit", "2"],
            vec!["log", "show", "--context=CELL-FIL", "--batch=one", "--cursor=two"],
        ] {
            assert!(parse_daemon_command(&words).is_err(), "{words:?}");
        }
    }

    #[test]
    fn log_show_accepts_the_505_recovery_command_with_an_exact_scope() {
        let snapshot = fpline_verbs::StackSnapshot::embedded().unwrap();
        let catalog = crate::catalog::build(&snapshot).unwrap();
        for words in [
            vec!["log", "show", "--context", "CELL-REG", "--batch", "attempt=2"],
            vec!["log", "show", "--context=CELL-REG", "--batch=attempt=2"],
        ] {
            let invocation = parse_daemon_command(&words).unwrap().unwrap();
            let argv: Vec<_> = std::iter::once("fpline").chain(words).map(str::to_owned).collect();
            assert_eq!(invocation.args["batch"], JsonValue::string("attempt=2"));
            assert_eq!(catalog.parse_cli(&argv).unwrap().into_arguments(), invocation.args);
        }
        for words in [
            vec!["log", "show", "--batch", "a"],
            vec!["log", "show", "--context", "CELL-REG", "--batch="],
            vec!["log", "show", "--context", "CELL-REG", "--batch", "a", "--batch=b"],
            vec!["log", "show", "--context", "CELL-REG", "--batch=a", "--context=CELL-FIL"],
            vec!["log", "show", "--context", "CELL-REG", "--batch=a", "--limit", "1"],
            vec!["log", "show", "--context", "CELL-REG", "--batch=a", "--cursor", "old"],
            vec!["log", "verify", "--context", "CELL-REG", "--batch", "a"],
        ] {
            assert!(parse_daemon_command(&words).is_err(), "{words:?}");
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
    fn source_forecast_resolution_round_trips_without_caller_outcomes_or_receipts() {
        let catalog = crate::catalog::build(&fpline_verbs::StackSnapshot::embedded().unwrap()).unwrap();
        let key = "fpline1:sho.local.1:fc:C999001:q:FY2027:g0";
        let argv = ["fpline", "forecast", "resolve", "fc_0123456789abcdef", "--from-source",
            "--as-of", "anc_0000000000000042", "--expect-anchor", "anc_0000000000000042",
            "--key", key].map(str::to_owned);
        let parsed = catalog.parse_cli(&argv).unwrap();
        let rendered = catalog.render_argv(&parsed).unwrap();
        let actual = super::parse_daemon_command(
            &rendered.iter().skip(1).map(String::as_str).collect::<Vec<_>>(), &catalog,
        ).unwrap().unwrap();
        let mut expected = parsed.into_arguments();
        assert_eq!(expected.remove("key").unwrap().as_str(), actual.idempotency_key.as_deref());
        assert_eq!(actual.verb, "forecast.resolve");
        assert_eq!(actual.args, expected);
        assert_eq!(actual.args["from_source"], JsonValue::Bool(true));
        assert_eq!(actual.args["as_of"].as_str(), Some("anc_0000000000000042"));
        for field in ["outcome_value", "outcome_occurred", "disclosure_unix_secs", "proof_hex", "receipt_unix_secs"] {
            assert!(!actual.args.contains_key(field), "source mode invented {field}");
        }
        for flag in ["--from-source", "--from-source=true", "--from-source=false"] {
            let words = ["forecast", "resolve", flag, "--as-of", "anc_0000000000000042",
                "--", "fc_0123456789abcdef"];
            let direct = super::parse_daemon_command(&words, &catalog).unwrap().unwrap();
            let fast = super::parse_daemon_command_fast(&words).unwrap().unwrap();
            assert_eq!(direct.args["from_source"], JsonValue::Bool(flag != "--from-source=false"));
            assert_eq!(direct.args["registration_id"].as_str(), Some("fc_0123456789abcdef"));
            assert_eq!(direct.args["as_of"].as_str(), Some("anc_0000000000000042"));
            assert_eq!(direct.args, fast.args);
        }
        for words in [
            vec!["forecast", "resolve", "fc_example", "--from-source=invalid"],
            vec!["forecast", "resolve", "fc_example", "--from-source", "--from-source=false"],
        ] {
            assert!(super::parse_daemon_command(&words, &catalog).is_err());
            assert!(super::parse_daemon_command_fast(&words).is_err());
        }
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
        std::fs::write(&rows_file, rows).unwrap();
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

    #[test]
    fn pass1_cli_daemon_flag_and_verb_parity() {
        // 1. Contextual `--stage` bool for survey.source.harvest vs `--stage <val>` for gate.register.
        let harv_stage = parse_daemon_command(&[
            "survey", "source", "harvest", "--stage", "--request-id", "req-1", "--requires-api-key",
        ]).unwrap().unwrap();
        assert_eq!(harv_stage.verb, "survey.source.harvest");
        assert_eq!(harv_stage.args.get("stage_plan"), Some(&JsonValue::Bool(true)));
        assert_eq!(harv_stage.args.get("requires_api_key"), Some(&JsonValue::Bool(true)));

        let harv_stage_plan = parse_daemon_command(&[
            "survey", "source", "harvest", "--stage-plan", "--request-id", "req-2",
        ]).unwrap().unwrap();
        assert_eq!(harv_stage_plan.args.get("stage_plan"), Some(&JsonValue::Bool(true)));

        let gate_reg = parse_daemon_command(&[
            "gate", "register", "--gate-id", "GATE-RB-01", "--stage", "M0",
        ]).unwrap().unwrap();
        assert_eq!(gate_reg.verb, "gate.register");
        assert_eq!(gate_reg.args.get("stage"), Some(&JsonValue::string("M0")));
        for (verb, flag, first, other, second) in [
            ("run", "--stage", "other", "--stage", "M0"),
            ("run", "--cut", "a", "--anchor", "b"),
            ("run", "--anchor", "a", "--cut", "b"),
            ("run", "--from-record", "gtr_other", "--from-record", "gtr_original"),
            ("run", "--expected-digest", "bad", "--expected-digest", "good"),
            ("run", "--cohort-digest", "a", "--cohort-digest", "b"),
            ("run", "--enforce-m0-ingested-inputs", "true", "--enforce-m0-ingested-inputs", "false"),
            ("register", "--reason", "a", "--reason", "b"),
            ("register", "--registry-digest", "a", "--registry-digest", "b"),
            ("register", "--filing-cohort-digest", "a", "--filing-cohort-digest", "b"),
            ("register", "--catalogue-plan-digest", "a", "--catalogue-plan-digest", "b"),
            ("check", "--gate-id", "GATE-RB-01", "--gate-id", "KA-RB-01"),
            ("check", "--commit", "a", "--commit", "b"),
            ("check", "--milestone", "M0", "--milestone", "M1"),
            ("list", "--milestone", "M0", "--milestone", "M1"),
            ("show", "--as-of", "a", "--as-of", "b"),
        ] {
            for value in [first, second] {
                let args = ["gate", verb, flag, first, other, value];
                assert_eq!(parse_daemon_command(&args).unwrap_err(),
                    "gate evidence pins must be supplied exactly once", "{args:?}");
            }
        }
        assert!(parse_daemon_command(&["gate", "run", "GATE-RB-01", "--gate-id", "KA-RB-01"]).is_err());
        for (flag, key) in [
            ("--input-digest", "input_digests"),
            ("--admitted-m0-input", "admitted_m0_inputs"),
            ("--closure-forbidden", "closure_forbidden"),
        ] {
            let request = parse_daemon_command(&["gate", "run", "GATE-RB-01", flag, "a", flag, "b"])
                .unwrap().unwrap();
            assert_eq!(request.args[key], JsonValue::Array(vec![JsonValue::string("a"), JsonValue::string("b")]));
        }
        let log_path = concat!(env!("CARGO_MANIFEST_DIR"), "/Cargo.toml");
        let from_file = parse_daemon_command(&["gate", "register", "--testlog-file", log_path])
            .unwrap().unwrap();
        assert_eq!(from_file.args["testlog"].as_str(), Some(include_str!("../Cargo.toml")));
        assert!(parse_daemon_command(&["gate", "register", "--testlog-file", log_path, "--testlog-file", log_path]).is_err());

        // 2. Canonical world.show, world.explain, obligation.register, and newly wired flags.
        let ws = parse_daemon_command(&["world", "show", "--world", "sho.deplocal.1"]).unwrap().unwrap();
        assert_eq!(ws.verb, "world.show");
        assert_eq!(ws.args.get("world"), Some(&JsonValue::string("sho.deplocal.1")));

        let os = parse_daemon_command(&["orient", "show"]).unwrap().unwrap();
        assert_eq!(os.verb, "world.show");

        let we = parse_daemon_command(&["world", "explain", "FPLINE-REF-507"]).unwrap().unwrap();
        assert_eq!(we.verb, "explain.id");
        assert_eq!(we.args.get("id"), Some(&JsonValue::string("FPLINE-REF-507")));

        let obr = parse_daemon_command(&[
            "obligation", "register", "--id", "ob-oac-1", "--kind", "OB-OAC",
            "--event", "reserve_posting", "--due-label", "TIM",
        ]).unwrap().unwrap();
        assert_eq!(obr.verb, "obligation.register");
        assert_eq!(obr.args.get("due_label"), Some(&JsonValue::string("TIM")));

        let rb = parse_daemon_command(&[
            "ratebase", "kahn", "--cwip-cents", "12500", "--ka-id", "KA-RB-01",
        ]).unwrap().unwrap();
        assert_eq!(rb.args.get("cwip_cents"), Some(&JsonValue::string("12500")));
        assert_eq!(rb.args.get("ka_id"), Some(&JsonValue::string("KA-RB-01")));

        let open_show = parse_daemon_command(&["open", "show", "--open-id", "OPEN-001"]).unwrap().unwrap();
        assert_eq!(open_show.args.get("open_id"), Some(&JsonValue::string("OPEN-001")));

        let gate_run = parse_daemon_command(&[
            "gate", "run", "--from-record", "gtr_1234567890abcdef", "--expected-digest", "deadbeef",
        ]).unwrap().unwrap();
        assert_eq!(gate_run.verb, "gate.run");
        assert_eq!(gate_run.args.get("from_record"), Some(&JsonValue::string("gtr_1234567890abcdef")));
        assert_eq!(gate_run.args.get("expected_digest"), Some(&JsonValue::string("deadbeef")));

        let anc = parse_daemon_command(&["anchor", "show", "--anchor", "anc_0000000000000001"]).unwrap().unwrap();
        assert_eq!(anc.verb, "anchor.show");
        assert_eq!(anc.args.get("anchor"), Some(&JsonValue::string("anc_0000000000000001")));

        let greg = parse_daemon_command(&[
            "gate", "register", "--gate-id", "GATE-RB-01", "--measured-denominators", "0", "--trace-digest", "abcd",
        ]).unwrap().unwrap();
        assert_eq!(greg.args.get("measured_denominators"), Some(&JsonValue::unsigned(0)));
        assert_eq!(greg.args.get("trace_digest"), Some(&JsonValue::string("abcd")));

        let rshow = parse_daemon_command(&["reg", "show", "18 CFR 342.3", "--as-of", "2025-07-01"]).unwrap().unwrap();
        assert_eq!(rshow.verb, "reg.show");
        assert_eq!(rshow.args.get("cite"), Some(&JsonValue::string("18 CFR 342.3")));
        assert_eq!(rshow.args.get("as_of"), Some(&JsonValue::string("2025-07-01")));

        let rdiff = parse_daemon_command(&[
            "reg", "diff", "18 CFR 342.3", "--from", "2025-07-01", "--to", "2026-11-25",
        ]).unwrap().unwrap();
        assert_eq!(rdiff.verb, "reg.diff");
        assert_eq!(rdiff.args.get("from"), Some(&JsonValue::string("2025-07-01")));
        assert_eq!(rdiff.args.get("to"), Some(&JsonValue::string("2026-11-25")));

        let rlist = parse_daemon_command(&["reg", "list", "--pending"]).unwrap().unwrap();
        assert_eq!(rlist.verb, "reg.list");
        assert_eq!(rlist.args.get("pending"), Some(&JsonValue::Bool(true)));

        let slist = parse_daemon_command(&["survey", "source", "list", "--tag", "m0"]).unwrap().unwrap();
        assert_eq!(slist.verb, "survey.source.list");
        assert_eq!(slist.args.get("tag"), Some(&JsonValue::string("m0")));
        let filtered = parse_daemon_command(&[
            "survey", "source", "list", "--family", "phmsa.files", "--feeds", "crosswalk.identity",
            "--licence", "L0", "--access", "public_keyless", "--tag", "m0_catalog_manual_host_403",
        ]).unwrap().unwrap();
        for (key, value) in [("family", "phmsa.files"), ("feeds", "crosswalk.identity"),
                             ("licence", "L0"), ("access", "public_keyless"), ("tag", "m0_catalog_manual_host_403")] {
            assert_eq!(filtered.args.get(key), Some(&JsonValue::string(value)));
        }
        assert!(parse_daemon_command(&["survey", "source", "list", "--feeds", "--tag", "m0"]).is_err());
        assert!(parse_daemon_command(&["survey", "source", "list", "--access", ""]).is_err());
        assert!(parse_daemon_command(&["survey", "source", "list", "--family", "a", "--family", "b"]).is_err());

        let sshow = parse_daemon_command(&["survey", "source", "show", "ferc.ecollection"]).unwrap().unwrap();
        assert_eq!(sshow.verb, "survey.source.show");
        assert_eq!(sshow.args.get("source_key"), Some(&JsonValue::string("ferc.ecollection")));

        let tshow = parse_daemon_command(&["survey", "terms", "show", "ebb.alliance"]).unwrap().unwrap();
        assert_eq!(tshow.verb, "survey.terms.show");
        assert_eq!(tshow.args.get("source_key"), Some(&JsonValue::string("ebb.alliance")));

        let schk = parse_daemon_command(&[
            "survey", "source", "check", "ferc.ecollection", "--param", "month=11", "--param", "year=2026",
        ]).unwrap().unwrap();
        assert_eq!(schk.verb, "survey.source.check");
        assert_eq!(schk.args.get("source_key"), Some(&JsonValue::string("ferc.ecollection")));

        let grb = parse_daemon_command(&[
            "gate", "run", "GATE-RB-01", "--cut", "anc_0000000000000001", "--commit", "abc123",
        ]).unwrap().unwrap();
        assert_eq!(grb.verb, "gate.run");
        assert_eq!(grb.args.get("gate_id"), Some(&JsonValue::string("GATE-RB-01")));
        assert_eq!(grb.args.get("anchor"), Some(&JsonValue::string("anc_0000000000000001")));
        assert_eq!(grb.args.get("commit"), Some(&JsonValue::string("abc123")));

        let grb5 = parse_daemon_command(&[
            "gate", "run", "GATE-RB-05", "--release", "rel-m0-01", "--cut", "anc_0000000000000001",
        ]).unwrap().unwrap();
        assert_eq!(grb5.verb, "gate.run");
        assert_eq!(grb5.args.get("gate_id"), Some(&JsonValue::string("GATE-RB-05")));
        assert_eq!(grb5.args.get("release"), Some(&JsonValue::string("rel-m0-01")));

        let greg = parse_daemon_command(&[
            "gate", "register", "--gate-id", "GATE-DATA-01", "--stage", "M0/catalogue",
            "--catalogue-plan-digest", "1111111111111111111111111111111111111111111111111111111111111111",
            "--cited-prerequisites", "GATE-DATA-02,KA-RB-01/nopr",
        ]).unwrap().unwrap();
        assert_eq!(greg.verb, "gate.register");
        assert_eq!(
            greg.args.get("catalogue_plan_digest"),
            Some(&JsonValue::string("1111111111111111111111111111111111111111111111111111111111111111"))
        );
        assert_eq!(greg.args.get("cited_prerequisites"), Some(&JsonValue::string("GATE-DATA-02,KA-RB-01/nopr")));
    }

    #[test]
    fn bd102_every_registered_verbs_toml_example_parses_cleanly() {
        let snap = fpline_verbs::StackSnapshot::embedded().expect("embedded snapshot");
        let cat = crate::catalog::build(&snap).expect("catalog builds cleanly");
        let docs_bytes = cat.robot_docs(fpline_verbs::DocsFilter::All).expect("robot_docs");
        let docs = json::parse(&docs_bytes).expect("parse robot_docs json");
        let JsonValue::Array(verbs) = docs.get("verbs").expect("verbs array") else {
            panic!("missing verbs array");
        };
        let mut total_examples = 0usize;
        for v in verbs {
            let vid = v.get("id").and_then(JsonValue::as_str).expect("verb id");
            let JsonValue::Array(examples) = v.get("examples").expect("examples") else {
                panic!("missing examples for {vid}");
            };
            assert!(examples.len() >= 2, "verb {vid} must declare >= 2 examples");
            for ex in examples {
                total_examples += 1;
                let JsonValue::Array(raw_argv) = ex.get("argv").expect("argv") else {
                    panic!("missing argv for {vid}");
                };
                let argv: Vec<&str> = raw_argv.iter().map(|s| s.as_str().expect("str")).collect();
                assert_eq!(argv.first().copied(), Some("fpline"));
                if vid == "stack.show" {
                    continue;
                }
                // The catalog's file arguments are relative to the repository root, where an agent runs them;
                // cargo runs this test in the crate's directory. The reader refuses a path with `..` in it.
                let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..").canonicalize().expect("repository root");
                let rooted: Vec<String> = argv
                    .iter()
                    .enumerate()
                    .map(|(i, t)| {
                        if i > 0 && argv[i - 1].ends_with("-file") && Path::new(t).is_relative() {
                            root.join(t).to_string_lossy().into_owned()
                        } else {
                            (*t).to_owned()
                        }
                    })
                    .collect();
                let tail: Vec<&str> = rooted[1..]
                    .iter()
                    .map(String::as_str)
                    .filter(|t| !matches!(*t, "--json" | "--human"))
                    .collect();
                let parsed = parse_daemon_command(&tail).unwrap_or_else(|e| {
                    panic!("BD-102: example for {vid} failed to parse ({e}): {argv:?}")
                });
                let inv = parsed.unwrap_or_else(|| {
                    panic!("BD-102: example for {vid} did not route as daemon command: {argv:?}")
                });
                let expected = match vid {
                    "world.explain" => "explain.id",
                    "tariff.ceiling.run" => "tariff.ceiling",
                    "tariff.cos.run" => "tariff.cos",
                    "ratebase.screen.run" => "ratebase.screen",
                    "ratebase.known-answer.run" => "ratebase.known_answer",
                    "books.metric-bridge.run" => "books.metric_bridge.run",
                    "books.trial-balance.show" => "books.trial_balance.show",
                    "books.trial-balance.explain" => "books.trial_balance.explain",
                    "prover.lauf-posterior.run" => "prover.lauf_posterior.run",
                    "tariff.true-up.prepare" => "tariff.true_up.prepare",
                    "tariff.true-up.check" => "tariff.true_up.check",
                    other => other,
                };
                assert_eq!(inv.verb, expected, "verb routing mismatch for example {argv:?}");
            }
        }
        assert!(total_examples >= 80, "expected >= 80 verified examples, got {total_examples}");
    }

    #[test]
    fn wave5_new_verbs_and_strict_peer_uid_parse() {
        let sv = parse_daemon_command(&["stack", "verify", "--expected-digest", "abcd"]).unwrap().unwrap();
        assert_eq!(sv.verb, "stack.verify");
        assert_eq!(sv.args.get("expected_digest"), Some(&JsonValue::string("abcd")));

        let raw = parse_daemon_command(&[
            "survey", "raw", "register", "--source-key", "cer.throughput",
            "--locator", "https://example.invalid/a", "--terms-resolved", "--raw-text", "ok",
            "--robots-disallowed", "--peer-uid", "1000",
        ]).unwrap().unwrap();
        assert_eq!(raw.verb, "survey.raw.register");
        assert_eq!(raw.peer_uid, 1000);
        assert_eq!(raw.args.get("robots_disallowed"), Some(&JsonValue::Bool(true)));

        let slot = parse_daemon_command(&[
            "survey", "slot", "register", "--slot-key", "SYS-GAS-1", "--slot", "SYS-GAS-1",
            "--version", "1", "--slot-state", "active", "--internal-name", "Sample",
            "--internal-cid", "C000118", "--attached-open", "OPEN-VIKING-HEAT",
            "--decision-class", "D-14", "--evidence-json", "{}",
        ]).unwrap().unwrap();
        assert_eq!(slot.verb, "survey.slot.register");
        assert_eq!(slot.args.get("internal_cids"), Some(&JsonValue::Array(vec![JsonValue::string("C000118")])));
        assert_eq!(slot.args.get("attached_opens"), Some(&JsonValue::Array(vec![JsonValue::string("OPEN-VIKING-HEAT")])));

        let gsys = parse_daemon_command(&[
            "gate", "run", "GATE-SYS-01", "--slot-key", "SYS-GAS-1",
            "--bound-slot-record-id", "sys_0123456789abcdef", "--bound-slot-version", "2",
            "--bcv-id", "bcv_1", "--observed-min-quarter-bps", "8757", "--b7-reference-min-bps", "8757",
            "--includes-bd059-witness", "--witness-digest", "deadbeef", "--cut-anchor-id", "anc_0000000000000001",
        ]).unwrap().unwrap();
        assert_eq!(gsys.verb, "gate.run");
        assert_eq!(gsys.args.get("gate_id"), Some(&JsonValue::string("GATE-SYS-01")));
        assert_eq!(gsys.args.get("includes_bd059_witness"), Some(&JsonValue::Bool(true)));

        assert!(parse_daemon_command(&["stack", "verify", "--peer-uid", "4294967295"]).is_err());
        assert!(parse_daemon_command(&["stack", "verify", "--peer-uid", "+100"]).is_err());
        assert!(parse_daemon_command(&["stack", "verify", "--peer-uid", ""]).is_err());

        // Wave-6 A-#13: bare `stack verify` auto-defaults expected_digest to CLI's embedded StackSnapshot digest.
        let sv_bare = parse_daemon_command(&["stack", "verify"]).unwrap().unwrap();
        let expected_lock = fpline_verbs::StackSnapshot::embedded().unwrap().digest().to_owned();
        assert_eq!(expected_lock.len(), 64);
        assert_eq!(sv_bare.args.get("expected_digest"), Some(&JsonValue::string(expected_lock)));

        // Wave-6 A-#4: `--credential-file` rejects invalid peer_uid (u32::MAX / non-number).
        let cred_bad = std::env::temp_dir().join(format!("fpline_cli_bad_cred_{}.json", std::process::id()));
        std::fs::write(&cred_bad, r#"{"credential_id":"c1","token":"t1","peer_uid":4294967295}"#).unwrap();
        assert!(parse_daemon_command(&["stack", "verify", "--credential-file", cred_bad.to_str().unwrap()]).is_err());
        std::fs::write(&cred_bad, r#"{"credential_id":"c1","token":"t1","peer_uid":"1000"}"#).unwrap();
        assert!(parse_daemon_command(&["stack", "verify", "--credential-file", cred_bad.to_str().unwrap()]).is_err());
        std::fs::write(&cred_bad, r#"{"credential_id":"c1","token":"t1","peer_uid":1000}"#).unwrap();
        let ok_cred = parse_daemon_command(&["stack", "verify", "--credential-file", cred_bad.to_str().unwrap()]).unwrap().unwrap();
        assert_eq!(ok_cred.peer_uid, 1000);
        let _ = std::fs::remove_file(&cred_bad);

        // Wave-6 final 3 M0 verbs parse cleanly (positional & flagged forms).
        let gd = parse_daemon_command(&["time", "gasday", "show", "2026-03-07", "--zone", "America/Chicago"]).unwrap().unwrap();
        assert_eq!(gd.verb, "time.gasday.show");
        let selected = parse_daemon_command(&["time", "gasday", "show", "2027-07-01",
            "--calendar", "CAL-NAESB-CCT", "--cycle", "ID2", "--include-nonotice"]).unwrap().unwrap();
        assert_eq!(selected.args["calendar"], JsonValue::string("CAL-NAESB-CCT"));
        assert_eq!(selected.args["cycle"], JsonValue::string("ID2"));
        assert_eq!(selected.args["include_nonotice"], JsonValue::Bool(true));
        for bad in [&["--date", "2027-03-14"][..], &["--cycle", "TIM", "--cycle", "EVE"],
            &["--calendar", "--zone", "America/Chicago"], &["--calendar", "CAL-A", "--calendar", "CAL-B"]] {
            let mut words = vec!["time", "gasday", "show", "2027-03-13"];
            words.extend_from_slice(bad);
            assert!(parse_daemon_command(&words).is_err(), "{bad:?}");
        }
        assert_eq!(gd.args.get("date"), Some(&JsonValue::string("2026-03-07")));
        assert_eq!(gd.args.get("zone"), Some(&JsonValue::string("America/Chicago")));

        let filtered = parse_daemon_command(&["units", "basis", "list", "--registered",
            "--kind", "std_gas_volume", "--tariff", "TRF-SYNTHETIC-US", "--basis", "BASE-US"]).unwrap().unwrap();
        assert_eq!(filtered.args["registered"], JsonValue::Bool(true));
        assert_eq!(filtered.args["tariff"], JsonValue::string("TRF-SYNTHETIC-US"));
        assert_eq!(filtered.args["basis"], JsonValue::string("BASE-US"));
        let mut words = vec!["units", "conversion", "run", "--from-unit", "Mcf", "--to", "10^3m3", "--value", "-1.000"];
        for bad in [&["--from", "Mcf"][..], &["--from-basis", "A"], &["--ideal"], &["--to-basis", "--ideal"]] {
            let mut invalid = words.clone();
            invalid.extend_from_slice(bad);
            assert!(parse_daemon_command(&invalid).is_err(), "{bad:?}");
        }
        words.extend(["--from-basis", "BASE-US", "--to-basis", "BASE-CA", "--ideal"]);
        let named = parse_daemon_command(&words).unwrap().unwrap();
        assert_eq!(named.args["from_basis"], JsonValue::string("BASE-US"));
        assert_eq!(named.args["to_basis"], JsonValue::string("BASE-CA"));
        assert_eq!(named.args["ideal"], JsonValue::Bool(true));
        assert_eq!(named.args["value"], JsonValue::string("-1.000"));
        words.push("--same-base");
        assert!(parse_daemon_command(&words).is_err());

        let ub = parse_daemon_command(&["units", "basis", "list", "--kind", "energy"]).unwrap().unwrap();
        assert_eq!(ub.verb, "units.basis.list");
        assert_eq!(ub.args.get("kind"), Some(&JsonValue::string("energy")));

        let uc = parse_daemon_command(&["units", "conversion", "run", "--value", "1.5", "--from-unit", "Mcf", "--to-unit", "10^3m3", "--same-base"]).unwrap().unwrap();
        assert_eq!(uc.verb, "units.conversion.run");
        assert_eq!(uc.args.get("value"), Some(&JsonValue::string("1.5")));

        // Wave-7: --from/--to aliases on units conversion run + lane show <id> --venue <v>.
        let uc2 = parse_daemon_command(&["units", "conversion", "run", "--value", "2", "--from", "Dth", "--to", "GJ"]).unwrap().unwrap();
        assert_eq!(uc2.args.get("from"), Some(&JsonValue::string("Dth")));
        assert_eq!(uc2.args.get("to"), Some(&JsonValue::string("GJ")));
        let ls = parse_daemon_command(&["lane", "show", "anc_0000000000000001", "--venue", "controller"]).unwrap().unwrap();
        assert_eq!(ls.verb, "lane.show");
        assert_eq!(ls.args.get("id"), Some(&JsonValue::string("anc_0000000000000001")));
        assert_eq!(ls.args.get("venue"), Some(&JsonValue::string("controller")));
        assert_eq!(uc.args.get("from"), Some(&JsonValue::string("Mcf")));
        assert_eq!(uc.args.get("to"), Some(&JsonValue::string("10^3m3")));
        assert_eq!(uc.args.get("same_base"), Some(&JsonValue::Bool(true)));

        // Wave-13 W12-SD-2/3/16 + CLI parity tests (real error strings, conflict detection, file loading, new verbs).
        // Under /tmp, not temp_dir(): this directory holds unix sockets, and a worker's TMPDIR can push their
        // paths past SUN_LEN ("path must be shorter than SUN_LEN", rch trj).
        let dir = Path::new("/tmp").join(format!("fpline_cli_w13_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let pf = dir.join("pol.json");
        let itf = dir.join("items.json");
        std::fs::write(&pf, b"[{\"family\":\"early_q1\"}]").unwrap();
        std::fs::write(&itf, b"[]").unwrap();
        let ok_c12 = parse_daemon_command(&["gate", "run", "GATE-CORE-12", "--policies-file", pf.to_str().unwrap(), "--items-file", itf.to_str().unwrap(), "--peer-uid", "1000"]).unwrap().unwrap();
        assert_eq!(ok_c12.verb, "gate.run");
        assert!(matches!(ok_c12.args.get("policies"), Some(JsonValue::Array(a)) if a.len() == 1));
        assert!(matches!(ok_c12.args.get("items"), Some(JsonValue::Array(a)) if a.is_empty()));
        assert_eq!(parse_daemon_command(&["gate", "run", "GATE-CORE-12", "--policies-json", "{}"],).unwrap_err(), "--policies-json must be a JSON array");
        assert_eq!(parse_daemon_command(&["gate", "run", "GATE-CORE-12", "--items-json", "123"]).unwrap_err(), "--items-json must be a JSON array");
        assert_eq!(parse_daemon_command(&["gate", "run", "GATE-CORE-12", "--policies-json", "   "]).unwrap_err(), "invalid JSON for --policies-json");
        assert_eq!(parse_daemon_command(&["gate", "run", "GATE-CORE-12", "--policies-json", "[]", "--policies-json", "[]"]).unwrap_err(), "duplicate or conflicting --policies-json / --policies-file");
        assert_eq!(parse_daemon_command(&["gate", "run", "GATE-CORE-12", "--policies-file", pf.to_str().unwrap(), "--policies-json", "[]"]).unwrap_err(), "duplicate or conflicting --policies-json / --policies-file");
        assert_eq!(parse_daemon_command(&["gate", "run", "GATE-CORE-12", "--items-file", itf.to_str().unwrap(), "--items-json", "[]"]).unwrap_err(), "duplicate or conflicting --items-json / --items-file");
        assert_eq!(parse_daemon_command(&["gate", "run", "GATE-CORE-12", "--policies-json"]).unwrap_err(), "unknown or incomplete daemon option");
        #[cfg(unix)]
        {
            let sym = dir.join("sym_pol.json");
            std::os::unix::fs::symlink(&pf, &sym).unwrap();
            assert!(parse_daemon_command(&["gate", "run", "GATE-CORE-12", "--policies-file", sym.to_str().unwrap()]).unwrap_err().contains("regular bounded"));
        }
        // Combined > 1 MiB wire_req fails with ExitCode::Usage (201) BEFORE connecting (never 505 Indeterminate).
        let big = "a".repeat(600_000);
        let big_inv = DaemonInvocation {
            verb: "gate.run",
            args: BTreeMap::from([("policies".into(), JsonValue::Array(vec![JsonValue::string(&big)])), ("items".into(), JsonValue::Array(vec![JsonValue::string(&big)]))]),
            idempotency_key: None,
            socket_path: Some(dir.join("never_opened.sock").to_string_lossy().into_owned()),
            credential_id: "c".into(), token: "t".into(), peer_uid: 1000, public_snapshot_path: None,
        };
        let big_out = execute_daemon_invocation(&big_inv);
        assert_eq!(big_out.exit, ExitCode::Usage);
        assert!(String::from_utf8_lossy(&big_out.envelope_line).contains("201"));

        let rv = parse_daemon_command(&["replay", "verify", "anc_0000000000000001", "--peer-uid", "1000"]).unwrap().unwrap();
        assert_eq!(rv.verb, "replay.verify");
        assert_eq!(rv.args.get("anchor"), Some(&JsonValue::string("anc_0000000000000001")));
        let rl = parse_daemon_command(&["forecast", "real-lane", "evaluate", "--cards-json", "[]", "--baseline-json", "{}", "--peer-uid", "1000"]).unwrap().unwrap();
        assert_eq!(rl.verb, "forecast.real_lane.evaluate");
        let population = ["forecast", "real-lane", "evaluate", "--registration-ids-json",
            r#"["fc_0123456789abcdef"]"#, "--as-of", "anc_0000000000000001"];
        let request = parse_daemon_command(&population).unwrap().unwrap();
        assert_eq!(request.args["registration_ids"], JsonValue::Array(vec![JsonValue::string("fc_0123456789abcdef")]));
        assert_eq!(request.args["as_of"], JsonValue::string("anc_0000000000000001"));
        for extra in [["--as-of", "anc_0000000000000002"], ["--registration-ids-json", "[]"]] {
            let mut duplicate = population.to_vec();
            duplicate.extend(extra);
            assert!(parse_daemon_command(&duplicate).is_err());
        }
        assert!(parse_daemon_command(&["forecast", "real-lane", "evaluate", "--registration-ids-json", "{}"]).is_err());
        let pe = parse_daemon_command(&["position", "event", "list", "--as-of-unix", "1700000000", "--required-right", "r1", "--required-right", "r2", "--peer-uid", "1000"]).unwrap().unwrap();
        assert_eq!(pe.verb, "position.event.list");
        assert!(matches!(pe.args.get("required_rights"), Some(JsonValue::Array(a)) if a.len() == 2));
        let sv = parse_daemon_command(&["stack", "verify", "--last-verified-date", "2026-01-01", "--as-of-date", "2026-01-02", "--cadence-days", "30", "--freshness-required", "--peer-uid", "1000"]).unwrap().unwrap();
        assert_eq!(sv.args.get("freshness_required"), Some(&JsonValue::Bool(true)));
        // Wave-14 W13-SC-1..4,6: array/unsigned flag types, companion recipe flags, exact MAX_BYTES boundary.
        let gr5 = parse_daemon_command(&["gate", "run", "GATE-RB-05", "--closure-forbidden", "BD-999", "--closure-count", "42", "--peer-uid", "1000"]).unwrap().unwrap();
        assert_eq!(gr5.args.get("closure_forbidden"), Some(&JsonValue::Array(vec![JsonValue::string("BD-999")])));
        assert_eq!(gr5.args.get("closure_count"), Some(&JsonValue::unsigned(42)));
        assert!(parse_daemon_command(&["gate", "run", "GATE-RB-05", "--closure-forbidden-json", "[]", "--peer-uid", "1000"]).unwrap().unwrap().args.get("closure_forbidden") == Some(&JsonValue::Array(vec![])));
        assert!(parse_daemon_command(&["gate", "run", "GATE-RB-05", "--closure-forbidden", "X", "--closure-forbidden-json", "[]", "--peer-uid", "1000"]).is_err());
        assert!(parse_daemon_command(&["gate", "run", "GATE-RB-05", "--closure-forbidden-json", "[]", "--closure-forbidden", "X", "--peer-uid", "1000"]).is_err());
        let rc = parse_daemon_command(&["ratebase", "screen", "run", "--recipe", "rev_cos", "--revenue-year", "2024", "--cos-year", "2025", "--peer-uid", "1000"]).unwrap().unwrap();
        assert_eq!(rc.args.get("revenue_year"), Some(&JsonValue::unsigned(2024)));
        assert_eq!(rc.args.get("cos_year"), Some(&JsonValue::unsigned(2025)));
        let rm = parse_daemon_command(&["ratebase", "screen", "run", "--recipe", "rm26_6", "--ppi-prev-scaled", "1050", "--ppi-prev2-scaled", "1000", "--peer-uid", "1000"]).unwrap().unwrap();
        assert_eq!(rm.args.get("ppi_prev_scaled"), Some(&JsonValue::string("1050")));
        let p7 = parse_daemon_command(&["ratebase", "screen", "run", "--recipe", "page700", "--line1-cents", "1", "--line2-cents", "2", "--line3-cents", "3", "--line4-cents", "4", "--line7c-cents", "5", "--line8-cents", "6", "--line9-cents", "21", "--peer-uid", "1000"]).unwrap().unwrap();
        assert_eq!(p7.args.get("line7c_cents"), Some(&JsonValue::string("5")));
        let gr1 = parse_daemon_command(&["gate", "run", "GATE-RB-01", "--enforce-m0-ingested-inputs", "--admitted-m0-input", "aa", "--input-digest", "bb", "--filing-cohort-digest", "cc", "--registry-digest", "dd", "--peer-uid", "1000"]).unwrap().unwrap();
        assert_eq!(gr1.args.get("admitted_m0_inputs"), Some(&JsonValue::Array(vec![JsonValue::string("aa")])));
        assert_eq!(gr1.args.get("input_digests"), Some(&JsonValue::Array(vec![JsonValue::string("bb")])));
        let exact_probe = DaemonInvocation {
            verb: "gate.run",
            args: BTreeMap::from([("p".into(), JsonValue::string(""))]),
            idempotency_key: None,
            socket_path: Some(dir.join("never_opened.sock").to_string_lossy().into_owned()),
            credential_id: "c".into(), token: "t".into(), peer_uid: 1000, public_snapshot_path: None,
        };
        let empty_wire_len = json::encode(&JsonValue::Object(BTreeMap::from([
            ("verb".into(), JsonValue::string(exact_probe.verb)),
            ("credential_id".into(), JsonValue::string("c")),
            ("token".into(), JsonValue::string("t")),
            ("peer_uid".into(), JsonValue::unsigned(1000)),
            ("audience".into(), JsonValue::string("fplined")),
            ("args".into(), JsonValue::Object(exact_probe.args.clone())),
            ("idempotency_key".into(), JsonValue::Null),
        ]))).unwrap().len();
        let exact_inv = DaemonInvocation {
            args: BTreeMap::from([("p".into(), JsonValue::string("x".repeat(json::MAX_BYTES - empty_wire_len)))]),
            ..exact_probe
        };
        let exact_out = execute_daemon_invocation(&exact_inv);
        assert_eq!(exact_out.exit, ExitCode::Usage);
        let exact_line = String::from_utf8_lossy(&exact_out.envelope_line);
        assert!(exact_line.contains("201") && exact_line.contains("plus newline"), "expected plus-newline pre-connect cap: {exact_line}");
        // W14-SC-3: exact json::MAX_BYTES response body + trailing '\n' (MAX_BYTES + 1 wire bytes) must succeed.
        #[cfg(unix)]
        {
            use std::io::{BufRead, BufReader, Write};
            use std::os::unix::net::UnixListener;
            let resp_sock = dir.join("exact_resp.sock");
            let listener = UnixListener::bind(&resp_sock).unwrap();
            let env_line = Envelope::result("anchor.show", None, Mode::Shadow, BTreeMap::new())
                .unwrap()
                .encode_line()
                .unwrap();
            let base_env = json::parse(env_line.strip_suffix(b"\n").unwrap()).unwrap();
            let base_wire = json::encode(&JsonValue::Object(BTreeMap::from([
                ("exit".into(), JsonValue::unsigned(0)),
                ("human".into(), JsonValue::string("")),
                ("envelope".into(), base_env.clone()),
            ]))).unwrap();
            let pad = json::MAX_BYTES - base_wire.len();
            let mut full_wire = json::encode(&JsonValue::Object(BTreeMap::from([
                ("exit".into(), JsonValue::unsigned(0)),
                ("human".into(), JsonValue::string("h".repeat(pad))),
                ("envelope".into(), base_env),
            ]))).unwrap();
            assert_eq!(full_wire.len(), json::MAX_BYTES);
            full_wire.push(b'\n');
            let srv = std::thread::spawn(move || {
                let (mut s, _) = listener.accept().unwrap();
                let mut req_line = String::new();
                let _ = BufReader::new(&s).read_line(&mut req_line);
                s.write_all(&full_wire).unwrap();
                s.flush().unwrap();
            });
            let resp_inv = DaemonInvocation {
                verb: "anchor.show",
                args: BTreeMap::new(),
                idempotency_key: None,
                socket_path: Some(resp_sock.to_string_lossy().into_owned()),
                credential_id: "c".into(),
                token: "t".into(),
                peer_uid: 1000,
                public_snapshot_path: None,
            };
            let resp_out = execute_daemon_invocation(&resp_inv);
            srv.join().unwrap();
            assert_eq!(resp_out.exit, ExitCode::Ok, "exact MAX_BYTES + newline reply must not return Indeterminate");
            assert_eq!(resp_out.human.len(), pad);

            // W16-RT-3: CRLF-terminated NDJSON reply must be rejected as non-canonical framing.
            let crlf_sock = dir.join("crlf.sock");
            let crlf_listener = UnixListener::bind(&crlf_sock).unwrap();
            let crlf_srv = std::thread::spawn(move || {
                let (mut s, _) = crlf_listener.accept().unwrap();
                let mut req_buf = String::new();
                let _ = BufReader::new(s.try_clone().unwrap()).read_line(&mut req_buf);
                let _ = s.write_all(b"{\"exit\":0,\"human\":\"ok\",\"envelope\":{}}\r\n");
            });
            let crlf_inv = DaemonInvocation {
                verb: "anchor.show",
                args: BTreeMap::new(),
                idempotency_key: None,
                socket_path: Some(crlf_sock.to_string_lossy().into_owned()),
                credential_id: "c".into(),
                token: "t".into(),
                peer_uid: 1000,
                public_snapshot_path: None,
            };
            let crlf_out = execute_daemon_invocation(&crlf_inv);
            crlf_srv.join().unwrap();
            assert_ne!(crlf_out.exit, ExitCode::Ok, "CRLF daemon reply must be rejected");
        }
        // W14-SC-4: companion rev_cos / ror_interval flags parse cleanly.
        let parsed = parse_daemon_command(&[
            "ratebase", "screen", "run",
            "--require-basis-join",
            "--working-capital-cents", "100",
            "--reg-assets-cents", "200",
            "--reg-liabilities-cents", "50",
            "--peer-uid", "1000",
        ]).unwrap().unwrap();
        assert_eq!(parsed.args.get("require_basis_join"), Some(&JsonValue::Bool(true)));
        assert_eq!(parsed.args.get("working_capital_cents"), Some(&JsonValue::string("100")));
        assert_eq!(parsed.args.get("reg_assets_cents"), Some(&JsonValue::string("200")));
        assert_eq!(parsed.args.get("reg_liabilities_cents"), Some(&JsonValue::string("50")));
        // Wave-18 BD-044/045: duplicate or empty --key/--idempotency-key refused; missing --key refuses exit 2 pre-connect.
        let k1 = "fpline1:shp.fixdep:repair:CELL-FIL:seg:NT:g0";
        assert_eq!(
            parse_daemon_command(&["repair", "prepare", "--key", k1, "--key", k1, "--peer-uid", "1000"]).unwrap_err(),
            "duplicate --idempotency-key / --key"
        );
        assert_eq!(
            parse_daemon_command(&["repair", "prepare", "--key", k1, "--idempotency-key", k1, "--peer-uid", "1000"]).unwrap_err(),
            "duplicate --idempotency-key / --key"
        );
        assert_eq!(
            parse_daemon_command(&["repair", "prepare", "--key", "   ", "--peer-uid", "1000"]).unwrap_err(),
            "empty --idempotency-key / --key"
        );
        for write_verb in ["repair.prepare", "open.resolve", "repair.run"] {
            let unkeyed = DaemonInvocation {
                verb: write_verb,
                args: BTreeMap::new(),
                idempotency_key: None,
                socket_path: Some(dir.join("must_not_connect.sock").to_string_lossy().into_owned()),
                credential_id: "c".into(),
                token: "t".into(),
                peer_uid: 1000,
                public_snapshot_path: None,
            };
            let out = execute_daemon_invocation(&unkeyed);
            assert_eq!(out.exit, ExitCode::Usage, "{write_verb} without --key must exit 2 before dispatch");
        }
        let _ = std::fs::remove_dir_all(&dir);
    }
}

#[allow(clippy::too_many_arguments)]
fn insert_json_arg(
    args: &mut BTreeMap<String, JsonValue>,
    key: &str,
    raw: &str,
    is_file: bool,
    expect_array: bool,
    err_dup: &'static str,
    err_json: &'static str,
    err_kind: &'static str,
) -> Result<(), &'static str> {
    if args.contains_key(key) {
        return Err(err_dup);
    }
    let parsed = if is_file {
        let bytes = read_bounded_regular_file(Path::new(raw), json::MAX_BYTES)
            .map_err(|_| "cannot safely read regular bounded JSON input file")?;
        json::parse(&bytes).map_err(|_| err_json)?
    } else {
        json::parse(raw.as_bytes()).map_err(|_| err_json)?
    };
    let ok_kind = if expect_array {
        matches!(parsed, JsonValue::Array(_))
    } else {
        matches!(parsed, JsonValue::Object(_))
    };
    if !ok_kind {
        return Err(err_kind);
    }
    args.insert(key.into(), parsed);
    Ok(())
}

fn push_string_array_arg(args: &mut BTreeMap<String, JsonValue>, key: &str, val: &str) {
    match args.get_mut(key) {
        Some(JsonValue::Array(arr)) => arr.push(JsonValue::string(val)),
        _ => { args.insert(key.into(), JsonValue::Array(vec![JsonValue::string(val)])); }
    }
}

#[cfg(test)]
mod wave20_route_tests {
    use super::*;

    fn parse_daemon_command(words: &[&str]) -> Result<Option<DaemonInvocation>, &'static str> {
        let catalog = crate::catalog::build(&fpline_verbs::StackSnapshot::embedded().unwrap()).unwrap();
        super::parse_daemon_command(words, &catalog)
    }

    #[test]
    fn stamp_and_admitted_witness_cli_routes_parse_cleanly() {
        let key = "fpline1:sho.local.1:stamp:C001060:p700-2025:FY2025:g0";
        let stamp = parse_daemon_command(&[
            "stamp", "draft", "prepare",
            "--rules-id", "p700-2025",
            "--policy-id", "pol-1",
            "--cut-unix-secs", "1790000000",
            "--audience", "public",
            "--pipeline-label", "SyntheticLine",
            "--line10-revenue-cents", "12345600",
            "--record-identity-mismatch-as-edit-failure",
            "--non-gaap-labels-json", "[]",
            "--requested-flag-assertions-json", "[]",
            "--key", key,
            "--peer-uid", "1000",
        ]).expect("parse stamp draft prepare").expect("daemon invocation");
        assert_eq!(stamp.verb, "stamp.draft.prepare");
        assert_eq!(stamp.idempotency_key.as_deref(), Some(key));
        assert!(requires_idempotency_key("stamp.draft.prepare"));
        assert_eq!(stamp.args.get("rules_id"), Some(&JsonValue::string("p700-2025")));
        assert_eq!(stamp.args.get("audience"), Some(&JsonValue::string("public")));
        assert_eq!(stamp.args.get("record_identity_mismatch_as_edit_failure"), Some(&JsonValue::Bool(true)));

        let rol = parse_daemon_command(&[
            "tariff", "ceiling", "run",
            "--rollover-id", "rol-2025",
            "--policy-id", "pol-1",
            "--cut-unix-secs", "1759104000",
            "--reconcile-movement-ids-json", r#"["mov-a"]"#,
            "--peer-uid", "1000",
        ]).expect("parse rollover tariff ceiling run").expect("daemon invocation");
        assert_eq!(rol.verb, "tariff.ceiling");
        assert_eq!(rol.args.get("rollover_id"), Some(&JsonValue::string("rol-2025")));
        assert_eq!(rol.args.get("reconcile_movement_ids"), Some(&JsonValue::Array(vec![JsonValue::string("mov-a")])));

        let rc = parse_daemon_command(&[
            "ratebase", "screen", "run",
            "--recipe", "rev_cos",
            "--mapping-id", "map-2025",
            "--policy-id", "pol-1",
            "--cut-unix-secs", "1790000000",
            "--peer-uid", "1000",
        ]).expect("parse rev_cos admitted mapping").expect("daemon invocation");
        assert_eq!(rc.verb, "ratebase.screen");
        assert_eq!(rc.args.get("mapping_id"), Some(&JsonValue::string("map-2025")));

        assert!(parse_daemon_command(&["tariff", "ceiling", "run", "--rollover-id", "rol-2025", "--reconcile-movement-ids-json", r#"{"not":"an-array"}"#]).is_err());
        assert!(parse_daemon_command(&["stamp", "draft", "prepare", "--notes", "a", "--notes-json", r#"["b"]"#, "--key", key]).is_err());
        assert!(parse_daemon_command(&["stamp", "draft", "prepare", "--notes-json", r#"["b"]"#, "--notes", "a", "--key", key]).is_err());

        let tmp = std::env::temp_dir().join(format!("fpl-w21-cli-flags-{}", std::process::id()));
        let _ = std::fs::create_dir_all(&tmp);
        let p_file = tmp.join("payload.json");
        let u_file = tmp.join("use.json");
        let c_file = tmp.join("cmap.toml");
        std::fs::write(&p_file, br#"{"epoch":1}"#).unwrap();
        std::fs::write(&u_file, br#"{"venue":{"type":"internal","name":"internal-stamp"},"form":"typed_value"}"#).unwrap();
        std::fs::write(&c_file, b"# cmap\n").unwrap();
        let pf = p_file.to_str().unwrap();
        let uf = u_file.to_str().unwrap();
        let cf = c_file.to_str().unwrap();
        let ing = parse_daemon_command(&["filing", "ingest", "--record-kind", "admitted_disclosure_policy", "--subject", "p1", "--payload-file", pf]).unwrap().unwrap();
        assert_eq!(ing.verb, "filing.ingest");
        assert!(matches!(ing.args.get("payload"), Some(JsonValue::Object(_))));
        assert!(parse_daemon_command(&["filing", "ingest", "--payload", "{}", "--payload-file", pf]).is_err());
        let st2 = parse_daemon_command(&["stamp", "draft", "prepare", "--rules-id", "r1", "--policy-id", "p1", "--cut-unix-secs", "100", "--disclosure-use-file", uf, "--concept-map-toml-file", cf, "--plug-overrides-json", r#"{"1":"100"}"#, "--key", key]).unwrap().unwrap();
        assert!(matches!(st2.args.get("disclosure_use"), Some(JsonValue::Object(_))));
        assert_eq!(st2.args.get("concept_map_toml"), Some(&JsonValue::string("# cmap\n")));
        assert!(matches!(st2.args.get("plug_overrides"), Some(JsonValue::Object(_))));
        assert!(parse_daemon_command(&["stamp", "draft", "prepare", "--disclosure-use-file", uf, "--disclosure-use-json", "{}", "--key", key]).is_err());
        assert!(parse_daemon_command(&["stamp", "draft", "prepare", "--concept-map-toml", "x", "--concept-map-toml-file", cf, "--key", key]).is_err());
        let anc_latest = parse_daemon_command(&["anchor", "show", "--latest", "--peer-uid", "1000"]).unwrap().unwrap();
        assert_eq!(anc_latest.verb, "anchor.show");
        assert_eq!(anc_latest.args.get("latest"), Some(&JsonValue::Bool(true)));
        assert!(parse_daemon_command(&["anchor", "show", "--latest", "--anchor", "anc_0000000000000001"]).is_err());
        assert!(parse_daemon_command(&["anchor", "show", "--anchor", "anc_0000000000000001", "--latest"]).is_err());
        let dbf_f = tmp.join("sample.dbf");
        let map_f = tmp.join("map.json");
        let csv_f = tmp.join("cer.csv");
        std::fs::write(&dbf_f, b"\x03\x00").unwrap();
        std::fs::write(&map_f, br#"{"table":"T"}"#).unwrap();
        std::fs::write(&csv_f, b"Date,Company\n").unwrap();
        let dbf_ing = parse_daemon_command(&["filing", "ingest", "--record-kind", "dbf", "--raw-dbf-file", dbf_f.to_str().unwrap(), "--schedule-map-file", map_f.to_str().unwrap(), "--peer-uid", "1000"]).unwrap().unwrap();
        assert_eq!(dbf_ing.args.get("dbf_hex"), Some(&JsonValue::string("0300")));
        assert!(matches!(dbf_ing.args.get("schedule_map"), Some(JsonValue::Object(_))));
        assert!(parse_daemon_command(&["filing", "ingest", "--dbf-hex", "0300", "--raw-dbf-file", dbf_f.to_str().unwrap()]).is_err());
        let cer_ing = parse_daemon_command(&["filing", "ingest", "--record-kind", "cer_csv", "--raw-csv-file", csv_f.to_str().unwrap(), "--source-key", "cer.throughput.test", "--revision", "2", "--publication-unix-secs", "1736000000", "--peer-uid", "1000"]).unwrap().unwrap();
        assert_eq!(cer_ing.args.get("raw_csv"), Some(&JsonValue::string("Date,Company\n")));
        assert_eq!(cer_ing.args.get("revision"), Some(&JsonValue::unsigned(2)));
        assert!(parse_daemon_command(&["filing", "ingest", "--raw-csv", "a", "--raw-csv-file", csv_f.to_str().unwrap()]).is_err());
        let bcv = parse_daemon_command(&["ratebase", "screen", "--recipe", "boundary_coverage", "--company", "Foothills", "--pipeline", "Foothills", "--point", "Monchy", "--direction", "export", "--trade-type", "int-export", "--start-date", "2024-01-01", "--end-date", "2024-01-04", "--last-complete-year", "2024", "--fixed-heat-gj-per-1000m3", "38", "--compare-revision", "1", "--peer-uid", "1000"]).unwrap().unwrap();
        assert_eq!(bcv.verb, "ratebase.screen");
        assert_eq!(bcv.args.get("recipe"), Some(&JsonValue::string("boundary_coverage")));
        assert_eq!(bcv.args.get("compare_revision"), Some(&JsonValue::unsigned(1)));
        let sha = "ab".repeat(32);
        let staged = ["filing", "ingest", "--record-kind", "ecollection_rss", "--staged-rss-sha256",
            &sha, "--retrieved-at-unix-secs", "1796252100", "--key", "key", "--peer-uid", "1000"];
        let parsed = parse_daemon_command(&staged).unwrap().unwrap();
        assert_eq!(parsed.args["staged_rss_sha256"], JsonValue::string(&sha));
        assert!(!parsed.args.contains_key("raw_rss"));
        assert!(parse_daemon_command(&staged[..8]).is_err());
        for bad in ["../../feed.xml", &sha.to_uppercase(), &"0".repeat(64)] {
            let mut invalid = staged;
            invalid[5] = bad;
            assert!(parse_daemon_command(&invalid).is_err());
        }
        for extra in [["--raw-rss", "<rss/>"], ["--staged-rss-sha256", &sha], ["--retrieved-at-unix-secs", "1"]] {
            let mut invalid = staged.to_vec();
            invalid.extend(extra);
            assert!(parse_daemon_command(&invalid).is_err());
        }
        let rss_f = tmp.join("feed.xml");
        std::fs::write(&rss_f, b"<rss version=\"2.0\"/>").unwrap();
        let rss_ing = parse_daemon_command(&["filing", "ingest", "--record-kind", "ecollection_rss", "--raw-rss-file", rss_f.to_str().unwrap(), "--feed-scope", "month", "--feed-year", "2026", "--feed-month", "12", "--retrieved-at-unix-secs", "1796252100", "--peer-uid", "1000"]).unwrap().unwrap();
        assert_eq!(rss_ing.args.get("raw_rss"), Some(&JsonValue::string("<rss version=\"2.0\"/>")));
        assert_eq!(rss_ing.args.get("feed_scope"), Some(&JsonValue::string("month")));
        assert_eq!(rss_ing.args.get("feed_year"), Some(&JsonValue::Number("2026".into())));
        assert_eq!(rss_ing.args.get("feed_month"), Some(&JsonValue::unsigned(12)));
        assert!(parse_daemon_command(&["filing", "ingest", "--raw-rss", "<rss/>", "--raw-rss-file", rss_f.to_str().unwrap()]).is_err());
        let ef = parse_daemon_command(&["ratebase", "screen", "--recipe", "ecollection_feed", "--form-filter", "form6q", "--only-eligible-downloads", "--peer-uid", "1000"]).unwrap().unwrap();
        assert_eq!(ef.args.get("recipe"), Some(&JsonValue::string("ecollection_feed")));
        assert_eq!(ef.args.get("form_filter"), Some(&JsonValue::string("form6q")));
        assert_eq!(ef.args.get("only_eligible_downloads"), Some(&JsonValue::Bool(true)));
        let page = ["ratebase", "screen", "--recipe=ecollection_feed", "--limit=10",
            "--cursor=opaque", "--peer-uid", "1000"];
        let parsed = parse_daemon_command(&page).unwrap().unwrap();
        assert_eq!(parsed.args["cursor"], JsonValue::string("opaque"));
        assert_eq!(parsed.args["limit"], JsonValue::unsigned(10));
        for option in ["--cursor=x", "--limit=20", "--row-offset=4"] {
            let mut invalid = page.to_vec();
            invalid.push(option);
            assert!(parse_daemon_command(&invalid).is_err());
        }
        for option in ["--limit=0", "--limit=101", "--cursor="] {
            assert!(parse_daemon_command(&["ratebase", "screen", "--recipe", "ecollection_feed", option]).is_err());
        }
        let cc = parse_daemon_command(&["ratebase", "screen", "--recipe", "cos_cohort", "--cohort-id", "coh-1", "--policy-id", "pol-1", "--cut-unix-secs", "1790000000", "--peer-uid", "1000"]).unwrap().unwrap();
        assert_eq!(cc.args.get("cohort_id"), Some(&JsonValue::string("coh-1")));
        let csf = parse_daemon_command(&["ratebase", "screen", "--recipe", "cross_schedule_fuel", "--mapping-id", "csf-1", "--policy-id", "pol-1", "--cut-unix-secs", "1790000000", "--screen-purpose", "meter_bias", "--peer-uid", "1000"]).unwrap().unwrap();
        assert_eq!(csf.args.get("screen_purpose"), Some(&JsonValue::string("meter_bias")));
        let xwg = parse_daemon_command(&["alignment", "xwalk", "get", "--history-id", "xw-1", "--scheme", "ferc_cid", "--identifier", "C000640", "--policy-id", "pol-1", "--cut-unix-secs", "1790000000", "--valid-at-unix-secs", "1750000000", "--join-floor", "0.95", "--peer-uid", "1000"]).unwrap().unwrap();
        assert_eq!(xwg.verb, "alignment.xwalk.get");
        assert_eq!(xwg.args.get("history_id"), Some(&JsonValue::string("xw-1")));
        assert_eq!(xwg.args.get("join_floor"), Some(&JsonValue::string("0.95")));
        let xwe = parse_daemon_command(&["alignment", "xwalk", "explain", "--history-id", "xw-1", "--link-id", "l1", "--policy-id", "pol-1", "--cut-unix-secs", "1790000000", "--peer-uid", "1000"]).unwrap().unwrap();
        assert_eq!(xwe.verb, "alignment.xwalk.explain");
        assert_eq!(xwe.args.get("link_id"), Some(&JsonValue::string("l1")));

        let prov = parse_daemon_command(&["survey", "provenance", "show", "raw_0123456789abcdef", "--as-of", "anc_0000000000000001", "--expected-sha256", "0000000000000000000000000000000000000000000000000000000000000000", "--peer-uid", "1000"]).unwrap().unwrap();
        assert_eq!(prov.verb, "survey.provenance.show");
        assert_eq!(prov.args.get("fact_id"), Some(&JsonValue::string("raw_0123456789abcdef")));
        assert_eq!(prov.args.get("as_of"), Some(&JsonValue::string("anc_0000000000000001")));
        assert!(prov.args.contains_key("expected_sha256"));

        let rget = parse_daemon_command(&["survey", "raw", "get", "raw_0123456789abcdef", "--as-of", "anc_0000000000000001", "--peer-uid", "1000"]).unwrap().unwrap();
        assert_eq!(rget.verb, "survey.raw.get");
        assert_eq!(rget.args.get("raw_id"), Some(&JsonValue::string("raw_0123456789abcdef")));
        let sha = "a".repeat(64);
        let page = parse_daemon_command(&["survey", "raw", "get", &sha, "--limit", "5", "--byte-offset", "10",
            "--as-of", "anc_0000000000000001", "--peer-uid", "1000"]).unwrap().unwrap();
        assert_eq!(page.args.get("raw_id"), Some(&JsonValue::string(&sha)));
        assert_eq!(page.args.get("byte_offset"), Some(&JsonValue::unsigned(10)));
        assert_eq!(page.args.get("limit"), Some(&JsonValue::unsigned(5)));
        for flags in [["--limit", "0"], ["--limit", "262145"], ["--byte-offset", "-1"]] {
            assert!(parse_daemon_command(&["survey", "raw", "get", &sha, flags[0], flags[1], "--peer-uid", "1000"]).is_err());
        }

        let vlist = parse_daemon_command(&["survey", "vintage", "list", "--source-key", "ferc.form2", "--respondent-id", "C000640", "--schedule", "p.521", "--concept-or-line", "l1", "--period-key", "FY2025", "--bundle-json", r#"{"facts":[]}"#, "--peer-uid", "1000"]).unwrap().unwrap();
        assert_eq!(vlist.verb, "survey.vintage.list");
        assert!(matches!(vlist.args.get("bundle"), Some(JsonValue::Object(_))));

        let vdiff = parse_daemon_command(&["survey", "vintage", "diff", "--source-key", "ferc.form2", "--respondent-id", "C000640", "--from-vintage", "v1", "--to-vintage", "v2", "--facts-json", "[]", "--amendments-json", "[]", "--peer-uid", "1000"]).unwrap().unwrap();
        assert_eq!(vdiff.verb, "survey.vintage.diff");
        assert_eq!(vdiff.args.get("from_vintage"), Some(&JsonValue::string("v1")));
        assert_eq!(vdiff.args.get("to_vintage"), Some(&JsonValue::string("v2")));

        let vget = parse_daemon_command(&["survey", "vintage", "get", "--source-key", "ferc.form2", "--respondent-id", "C000640", "--schedule", "p.521", "--concept-or-line", "l1", "--period-key", "FY2025", "--as-of", "2026-08-20", "--read-mode", "operational", "--cut-seq", "42", "--policy", "latest_as_known_at", "--require-resolved", "--require-measured", "--decision-facing", "false", "--peer-uid", "1000"]).unwrap().unwrap();
        assert_eq!(vget.verb, "survey.vintage.get");
        assert_eq!(vget.args.get("cut_seq"), Some(&JsonValue::unsigned(42)));
        assert_eq!(vget.args.get("require_resolved"), Some(&JsonValue::Bool(true)));
        assert_eq!(vget.args.get("decision_facing"), Some(&JsonValue::Bool(false)));
        let pinned = ["survey", "vintage", "get", "--anchor", "anc_0000000000000001",
            "--as-of", "2026-08-20", "--cut-seq", "0", "--policy", "latest_as_known_at",
            "--read-mode", "operational", "--force-vintage", "original", "--peer-uid", "1000"];
        let cmd = parse_daemon_command(&pinned).unwrap().unwrap();
        assert_eq!(cmd.args.get("anchor"), Some(&JsonValue::string(pinned[4])));
        assert_eq!(cmd.args.get("cut_seq"), Some(&JsonValue::unsigned(0)));
        for extra in [["--anchor", pinned[4]], ["--cut", pinned[4]], ["--as-of", "2027-01-01"],
            ["--cut-seq", "9"], ["--read-mode", "historical"], ["--policy", "as_originally_filed"],
            ["--force-vintage", "new"]] {
            assert!(parse_daemon_command(&[&pinned[..], &extra].concat()).is_err(), "{extra:?}");
        }

        let sroe = parse_daemon_command(&["ratebase", "screen", "--recipe", "staff_roe_replay", "--request-json", r#"{"oracle_id":"ka-gas"}"#, "--peer-uid", "1000"]).unwrap().unwrap();
        assert_eq!(sroe.verb, "ratebase.screen");
        assert_eq!(sroe.args.get("recipe"), Some(&JsonValue::string("staff_roe_replay")));
        assert!(matches!(sroe.args.get("request"), Some(JsonValue::Object(_))));
        let _ = std::fs::remove_dir_all(&tmp);
    }
}
