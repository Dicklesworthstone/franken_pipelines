//! Production gate-authority verbs (`BD-097`, `BD-310`, `IW-07`, `§51.10`):
//! - `gate.list [--milestone M]`
//! - `gate.show <GATE-id>`
//! - `gate.check [--milestone M] [--commit SHA] [--profile m0]` (calls `BD-397` `gate_eval::evaluate_gates`)
//! - `gate.register` (CI principal only -> CAS + `CELL-GATE` `gtr_`)
//! - `gate.decision.register` (`BD-310`: lead-only interactive human -> `CELL-DEC` `dec_`, discharging `OB-M0-STOP`)

use std::collections::{BTreeMap, BTreeSet};

use fpline_core::hash::{Hasher, hash};
use fpline_core::{Digest, WorldId};
use fpline_envelope::{ExitCode, JsonValue, json};
use fpline_ledger::ContextId;
use fpline_registry::canonical::CanonicalGates;
use fpline_registry::gate_eval::{
    AcceptanceClass, CandidateCut, ClaimKind, LogValidationState, OwnerDecisionEvidence, StageKey,
    WitnessCandidate, WitnessOutcome, evaluate_gates,
};
use fpline_registry::open_queue::parse_iso_timestamp_unix_secs;

use crate::daemon::{
    ServiceNode, ServiceReply, optional_bool_arg, optional_opt_str_arg, wall_clock_seconds,
};
use crate::session::{ServiceRoleCap, VerifiedSession};

mod review_log;
mod ratebase_log;
#[cfg(feature = "m0")]
mod ratebase;

struct GateSelection {
    inputs: Vec<Digest>,
    verdict: Digest,
    count: usize,
    ratebase: Option<JsonValue>,
}

/// Decoded committed `gtr_` record from `CELL-GATE`.
#[derive(Clone, Debug)]
pub(crate) struct CommittedGateRecord {
    pub record_id: String,
    pub seq: u64,
    pub gate_id: String,
    pub stage: String,
    pub commit: String,
    pub build_profile: String,
    pub subject: String,
    pub scope: String,
    pub claim_kind: ClaimKind,
    pub outcome_str: String,
    pub reason: String,
    pub measured_denominators: u64,
    pub log_digest: Digest,
    pub trace_digest: Digest,
    pub verdict_digest: Option<Digest>,
    ratebase: Option<JsonValue>,
    children: Option<JsonValue>,
    /// Computed for the requested evaluation cut, never written to the ledger.
    measurement_error: Option<&'static str>,
    log_error: Option<&'static str>,
    pub log_valid: bool,
    pub recorded_at_unix: i64,
    pub anchor_id: String,
    pub anchor_digest: Digest,
    pub cas_root: String,
    pub cited_prerequisites: Vec<String>,
    #[cfg_attr(not(feature = "m0"), allow(dead_code))]
    pub catalogue_plan_digest: Option<Digest>,
    #[cfg_attr(not(feature = "m0"), allow(dead_code))]
    pub input_digests: Vec<Digest>,
    #[cfg_attr(not(feature = "m0"), allow(dead_code))]
    pub filing_cohort_digest: Option<Digest>,
    pub registry_digest: Option<Digest>,
}

fn parse_digest_list_arg(args: &BTreeMap<String, JsonValue>, key: &str) -> Result<Vec<Digest>, &'static str> {
    match args.get(key) {
        None | Some(JsonValue::Null) => Ok(Vec::new()),
        Some(JsonValue::Array(arr)) => {
            let mut out = Vec::with_capacity(arr.len());
            for item in arr {
                let s = item.as_str().map(str::trim).ok_or("digest list entries must be non-zero 64-hex BLAKE3 strings.")?;
                let d = Digest::parse_hex(s).map_err(|_| "digest list entries must be valid 64-hex BLAKE3 digests.")?;
                if d.as_bytes() == &[0u8; 32] { return Err("digest list entries must be non-zero."); }
                out.push(d);
            }
            Ok(out)
        }
        Some(_) => Err("digest list argument must be a JSON string array."),
    }
}

#[cfg(feature = "m0")]
fn parse_admitted_m0_inputs(args: &BTreeMap<String, JsonValue>) -> Result<BTreeSet<Digest>, &'static str> {
    Ok(parse_digest_list_arg(args, "admitted_m0_inputs")?.into_iter().collect())
}

fn parse_cohort_digest_arg(args: &BTreeMap<String, JsonValue>) -> Result<Option<Digest>, &'static str> {
    let key = match (args.contains_key("cohort_digest"), args.contains_key("filing_cohort_digest")) {
        (false, false) => return Ok(None),
        (true, true) => return Err("Supply the filing cohort exactly once."),
        (true, false) => "cohort_digest",
        (false, true) => "filing_cohort_digest",
    };
    match parse_opt_nonzero_digest_arg(args, key) {
        Ok(Some(digest)) => Ok(Some(digest)),
        _ => Err("Supply a non-zero 64-hex BLAKE3 filing cohort digest."),
    }
}

fn json_str(map: &BTreeMap<String, JsonValue>, k: &str) -> String {
    map.get(k).and_then(JsonValue::as_str).unwrap_or("").to_owned()
}

fn strict_json_u64(map: &BTreeMap<String, JsonValue>, k: &str) -> Option<u64> {
    match map.get(k) {
        Some(JsonValue::Number(s))
            if !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit()) && !(s.len() > 1 && s.starts_with('0')) =>
        {
            s.parse().ok()
        }
        _ => None,
    }
}

fn strict_json_i64(map: &BTreeMap<String, JsonValue>, k: &str) -> Option<i64> {
    match map.get(k) {
        Some(JsonValue::Number(s)) if s != "-0" => {
            let digits = s.strip_prefix('-').unwrap_or(s);
            if !digits.is_empty() && digits.bytes().all(|b| b.is_ascii_digit()) && !(digits.len() > 1 && digits.starts_with('0')) {
                s.parse().ok()
            } else {
                None
            }
        }
        _ => None,
    }
}

fn json_u64(map: &BTreeMap<String, JsonValue>, k: &str) -> u64 {
    match map.get(k) { Some(JsonValue::Number(s)) | Some(JsonValue::String(s)) => s.parse().unwrap_or(0), _ => 0 }
}

fn json_i64(map: &BTreeMap<String, JsonValue>, k: &str) -> i64 {
    match map.get(k) { Some(JsonValue::Number(s)) | Some(JsonValue::String(s)) => s.parse().unwrap_or(0), _ => 0 }
}

/// Decoded committed `dec_` stop/resume/continue record from `CELL-DEC` (`BD-310`).
#[derive(Clone, Debug)]
pub(crate) struct CommittedDecisionRecord {
    pub decision_id: String,
    pub seq: u64,
    pub decision: String, // stop | resume | continue
    pub gate_id: String,
    pub cited_record_id: String,
    pub reason: String,
    pub lifts_stop: bool,
    pub recorded_at_unix: i64,
    pub fix_cycle: u64,
}

/// Derived `OB-M0-STOP` state from replaying `CELL-GATE` and `CELL-DEC`.
#[derive(Clone, Debug, Default)]
pub(crate) struct StopObligationState {
    pub open: bool,
    pub triggering_gtr: Option<String>,
    pub triggering_gate: Option<String>,
    pub triggering_seq: u64,
    pub ka_rb_01_fix_cycle: u64,
    pub latest_decision: Option<CommittedDecisionRecord>,
    pub delivery_stopped: bool,
}

impl ServiceNode {
    /// A current failure can withhold even a historical read. Only a measured
    /// rerun for the same stage, subject, scope and build can clear it.
    pub(crate) fn measured_k_failure(&self, gate_id: &str) -> bool {
        let mut failed = BTreeSet::new();
        for record in self.replay_gate_records(None) {
            if record.gate_id != gate_id || record.claim_kind != ClaimKind::K
                || !record.log_valid || record.measured_denominators == 0
            {
                continue;
            }
            let target = (record.stage, record.subject, record.scope, record.build_profile);
            match record.outcome_str.as_str() {
                "FAIL" | "KILL-TRIGGERED" => { failed.insert(target); }
                "PASS" => { failed.remove(&target); }
                _ => {}
            }
        }
        !failed.is_empty()
    }

    pub(crate) fn replay_gate_records(&self, max_seq: Option<u64>) -> Vec<CommittedGateRecord> {
        let mut out = Vec::new();
        for batch in self.ledger.batches_for(ContextId::CellGate) {
            if max_seq.is_some_and(|m| batch.seq > m) { continue; }
            for delta in &batch.deltas {
                if delta.kind != "gate.record" { continue; }
                let Ok(JsonValue::Object(map)) = json::parse(&delta.payload) else {
                    continue;
                };
                let parse_opt_dig = |k: &str| {
                    map.get(k)
                        .and_then(JsonValue::as_str)
                        .and_then(|s| Digest::parse_hex(s).ok())
                        .filter(|d| d.as_bytes() != &[0u8; 32])
                };
                let mut digests_ok = true;
                let parse_strict_opt_dig = |k: &str, ok: &mut bool| match map.get(k) {
                    None | Some(JsonValue::Null) => None,
                    Some(JsonValue::String(s)) => match Digest::parse_hex(s) {
                        Ok(d) if d.as_bytes() != &[0u8; 32] => Some(d),
                        _ => { *ok = false; None }
                    },
                    Some(_) => { *ok = false; None }
                };
                let log_opt = parse_opt_dig("log_digest");
                let trace_opt = parse_opt_dig("trace_digest");
                let anchor_digest = match parse_opt_dig("anchor_digest") {
                    Some(d) => d,
                    None => { digests_ok = false; Digest::from_bytes([0u8; 32]) }
                };
                let claim_kind = match map.get("claim_kind").and_then(JsonValue::as_str).and_then(|s| ClaimKind::parse(s).filter(|ck| ck.as_str() == s)) {
                    Some(ck) => ck,
                    None => { digests_ok = false; ClaimKind::K }
                };
                let measured_denominators = match strict_json_u64(&map, "measured_denominators") {
                    Some(n) => n,
                    None => { digests_ok = false; 0 }
                };
                let recorded_at_unix = match strict_json_i64(&map, "recorded_at_unix") {
                    Some(n) => n,
                    None => { digests_ok = false; 0 }
                };
                let mut cited_prerequisites = Vec::new();
                match map.get("cited_prerequisites") {
                    None | Some(JsonValue::Null) => {}
                    Some(JsonValue::Array(arr)) => { for v in arr { if let Some(s) = v.as_str() { cited_prerequisites.push(s.to_owned()); } else { digests_ok = false; } } }
                    Some(_) => { digests_ok = false; }
                }
                let catalogue_plan_digest = parse_strict_opt_dig("catalogue_plan_digest", &mut digests_ok);
                let mut input_digests = Vec::new();
                match map.get("input_digests") {
                    None | Some(JsonValue::Null) => {}
                    Some(JsonValue::Array(arr)) => {
                        for v in arr {
                            match v.as_str().and_then(|s| Digest::parse_hex(s).ok()) {
                                Some(d) if d.as_bytes() != &[0u8; 32] => input_digests.push(d),
                                _ => { digests_ok = false; }
                            }
                        }
                    }
                    Some(_) => { digests_ok = false; }
                }
                let filing_cohort_digest = parse_strict_opt_dig("filing_cohort_digest", &mut digests_ok);
                let registry_digest = parse_strict_opt_dig("registry_digest", &mut digests_ok);
                let verdict_digest = parse_strict_opt_dig("verdict_digest", &mut digests_ok);
                let mut req_str = |k: &str| match map.get(k) { Some(JsonValue::String(s)) => s.clone(), _ => { digests_ok = false; String::new() } };
                let (record_id, gate_id, stage, commit, build_profile, subject, scope, outcome_str, reason, anchor_id) = (req_str("record_id"), req_str("gate_id"), req_str("stage"), req_str("commit"), req_str("build_profile"), req_str("subject"), req_str("scope"), req_str("outcome"), req_str("reason"), req_str("anchor_id"));
                let composite = gate_id == "GATE-RB-01" && claim_kind == ClaimKind::K
                    && (outcome_str == "PASS" || verdict_digest.is_some());
                let log_error = if requires_review_pair(&gate_id, &stage, &outcome_str) {
                    review_log::verify_retained(&map, &input_digests, self.stack_lock_digest,
                        measured_denominators, verdict_digest, log_opt.zip(trace_opt)).err()
                } else if composite && map.contains_key("ratebase") {
                    ratebase_log::verify_retained(&map, &input_digests, self.stack_lock_digest,
                        measured_denominators, verdict_digest).err()
                } else if map.contains_key("testlog") || map.contains_key("ratebase") {
                    Some("log_invalid:V-07 unexpected test log for this producer")
                } else if composite && (verdict_digest != trace_opt
                    || (measured_denominators == 0 && outcome_str != "NOT-RUN")
                    || measured_denominators > 9 || input_digests.len() > 11
                    || (outcome_str == "PASS" && measured_denominators != 9)
                    || (input_digests.len() as u64) < measured_denominators
                    || log_opt != Some(selection_digest(&input_digests)))
                {
                    Some("log_invalid:V-18 composite pins differ from the selected witnesses")
                } else {
                    None
                };
                let log_valid = log_opt.is_some() && trace_opt.is_some() && digests_ok && log_error.is_none();
                out.push(CommittedGateRecord {
                    verdict_digest,
                    ratebase: map.get("ratebase").cloned(),
                    children: map.get("children").cloned(),
                    measurement_error: None,
                    log_error,
                    record_id, seq: batch.seq, gate_id, stage, commit, build_profile, subject, scope, claim_kind, outcome_str, reason, measured_denominators, log_digest: log_opt.unwrap_or(Digest::from_bytes([0u8; 32])), trace_digest: trace_opt.unwrap_or(Digest::from_bytes([0u8; 32])), log_valid, recorded_at_unix, anchor_id, anchor_digest, cas_root: delta.cas_root.map(|d| d.to_hex()).unwrap_or_default(), cited_prerequisites, catalogue_plan_digest, input_digests, filing_cohort_digest, registry_digest,
                });
            }
        }
        out
    }

    pub(crate) fn replay_gate_decisions(&self, max_seq: Option<u64>) -> Vec<CommittedDecisionRecord> {
        let mut out = Vec::new();
        for batch in self.ledger.batches_for(ContextId::CellDec) {
            if max_seq.is_some_and(|m| batch.seq > m) { continue; }
            for delta in &batch.deltas {
                if delta.kind != "gate.decision" { continue; }
                let Ok(JsonValue::Object(map)) = json::parse(&delta.payload) else {
                    continue;
                };
                let lifts_stop = matches!(map.get("lifts_stop"), Some(JsonValue::Bool(true)));
                out.push(CommittedDecisionRecord {
                    decision_id: json_str(&map, "decision_id"),
                    seq: batch.seq,
                    decision: json_str(&map, "decision"),
                    gate_id: json_str(&map, "gate_id"),
                    cited_record_id: json_str(&map, "cited_record_id"),
                    reason: json_str(&map, "reason"),
                    lifts_stop,
                    recorded_at_unix: json_i64(&map, "recorded_at_unix"),
                    fix_cycle: json_u64(&map, "fix_cycle"),
                });
            }
        }
        out
    }

    /// Derive deterministic `OB-M0-STOP` state from `CELL-GATE` + `CELL-DEC` (`BD-310`).
    ///
    /// - Only eligible adverse `FAIL` witnesses (`log_valid && measured_denominators > 0 && claim_kind == K`)
    ///   open `OB-M0-STOP` or increment `ka_rb_01_fix_cycle` (`NOT-RUN` and ineligible `FAIL` never do).
    /// - Stop discharge and delivery-stop lifting are tracked per adverse `record_id`, so a later adverse
    ///   hard stop is never cleared by an earlier `resume` or `continue` from a previous failure.
    pub(crate) fn compute_stop_obligation(&self) -> StopObligationState {
        self.compute_stop_obligation_at(None, None)
    }

    pub(crate) fn compute_stop_obligation_at(&self, max_gate_seq: Option<u64>, max_dec_seq: Option<u64>) -> StopObligationState {
        let mut gtrs = self.replay_gate_records(max_gate_seq);
        let decs = self.replay_gate_decisions(max_dec_seq);
        let gates = CanonicalGates::embedded();
        let (_, reruns) = self.replay_owner_decisions_and_reruns_for_gate_eval(gates, max_dec_seq);
        if gtrs.iter().any(|r| matches!(r.outcome_str.as_str(), "FAIL" | "KILL-TRIGGERED")
            && matches!(r.gate_id.as_str(), "KA-RB-01" | "GATE-RB-01" | "GATE-RB-04"))
        {
            self.refresh_measurements(&mut gtrs, &reruns);
        }
        let mut state = StopObligationState::default();
        for r in &gtrs {
            let cg = canonical_gate(gates, &r.gate_id);
            let is_hard_stop_gate = matches!(cg, "GATE-RB-01" | "GATE-RB-04" | "KA-RB-01");
            let eligible = r.log_valid && r.measured_denominators > 0 && r.claim_kind == ClaimKind::K;
            if is_hard_stop_gate && matches!(r.outcome_str.as_str(), "FAIL" | "KILL-TRIGGERED") && eligible {
                if let Some(JsonValue::Object(stop)) = r.ratebase.as_ref().and_then(|v| v.get("stop_request")) {
                    // Child failures already count in the composite's cut-based streak.
                    state.ka_rb_01_fix_cycle = json_u64(stop, "ka_rb_01_fix_cycle");
                } else if matches!(cg, "GATE-RB-01" | "KA-RB-01") {
                    state.ka_rb_01_fix_cycle += 1;
                }
                let discharged = decs.iter().any(|d| d.cited_record_id == r.record_id && d.decision == "stop");
                if !discharged {
                    state.open = true;
                    state.triggering_gtr = Some(r.record_id.clone());
                    state.triggering_gate = Some(cg.to_owned());
                    state.triggering_seq = r.seq;
                }
                let has_pass = has_unbroken_newer_pass(&gtrs, r, gates, &reruns);
                let lifted_for_record = has_pass && decs.iter().any(|d| {
                    d.cited_record_id == r.record_id
                        && (d.decision == "continue" || (d.decision == "resume" && d.lifts_stop))
                });
                if !lifted_for_record {
                    state.delivery_stopped = true;
                }
            }
        }
        if let Some(last) = decs.last() {
            state.latest_decision = Some(last.clone());
        }
        state
    }

    /// `fpline gate list [--milestone M]`
    pub(crate) fn handle_gate_list(&self, session: &VerifiedSession, args: &BTreeMap<String, JsonValue>) -> ServiceReply {
        if let Err(e) = self.sessions.require_role(session, ServiceRoleCap::PublicRead) { return self.reply_auth_err("gate.list", &e); }
        let milestone_owned = match optional_opt_str_arg(args, "milestone") { Ok(v) => v, Err(msg) => return self.reply_refusal("gate.list", 201, "InvalidMilestone", msg, ExitCode::Usage, vec![]) };
        let milestone = milestone_owned.as_deref();
        let as_of_opt = match optional_opt_str_arg(args, "as_of") {
            Ok(Some(s)) if s.trim().is_empty() => return self.reply_refusal("gate.list", 201, "InvalidAnchor", "as_of must be non-empty.", ExitCode::Usage, vec![]),
            Ok(o) => o.map(|s| s.trim().to_owned()),
            Err(m) => return self.reply_refusal("gate.list", 201, "InvalidAnchor", m, ExitCode::Usage, vec![]),
        };
        let (max_gate_seq, anchor) = if let Some(ref explicit) = as_of_opt {
            let Some(anc) = self.anchor_at(explicit) else { return self.reply_refusal("gate.list", 561, "StaleAnchor", &format!("Unknown or retired anchor '{explicit}'."), ExitCode::Conflict, vec![]); };
            (Some(anc.contexts.get(&ContextId::CellGate).map_or(0, |h| h.seq)), Some(explicit.clone()))
        } else {
            (None, self.latest_anchor_id.clone())
        };
        let gates = CanonicalGates::embedded();
        let records = self.replay_gate_records(max_gate_seq);
        let listed = gates.list_for_milestone(milestone);
        let mut rows = Vec::with_capacity(listed.len());
        for g in &listed {
            let latest = records.iter().rev().find(|r| r.gate_id == g.id);
            let mut obj = BTreeMap::new();
            obj.insert("id".into(), JsonValue::string(&g.id));
            obj.insert("owner".into(), JsonValue::string(&g.owner));
            obj.insert("kind".into(), JsonValue::string(&g.kind));
            obj.insert("milestone".into(), JsonValue::string(&g.milestone));
            obj.insert(
                "stages".into(),
                JsonValue::Array(g.stages.iter().map(JsonValue::string).collect()),
            );
            obj.insert(
                "latest_outcome".into(),
                latest.map_or_else(|| JsonValue::string("OPEN"), |r| JsonValue::string(&r.outcome_str)),
            );
            obj.insert(
                "latest_record_id".into(),
                latest.map_or(JsonValue::Null, |r| JsonValue::string(&r.record_id)),
            );
            rows.push(JsonValue::Object(obj));
        }
        let mut data = BTreeMap::new();
        data.insert("milestone".into(), milestone.map_or(JsonValue::Null, JsonValue::string));
        data.insert("gate_count".into(), JsonValue::unsigned(rows.len() as u64));
        data.insert("gates_registry_digest".into(), JsonValue::string(gates.digest().to_hex()));
        data.insert("gates".into(), JsonValue::Array(rows));
        self.reply_ok("gate.list", anchor, data, format!("gate list: {} gates (milestone={})", listed.len(), milestone.unwrap_or("ALL")),)
    }

    /// Inspect installed evidence only. Never execute the capture command or
    /// use caller input as a filesystem path.
    pub(crate) fn handle_oracle_verify(
        &self, session: &VerifiedSession, args: &BTreeMap<String, JsonValue>,
    ) -> ServiceReply {
        use fpline_object::capture::{OracleError, inspect_capture};
        const VERB: &str = "oracle.verify";
        if let Err(e) = self.sessions.require_role(session, ServiceRoleCap::OperatorRead) {
            return self.reply_auth_err(VERB, &e);
        }
        let usage = || self.reply_refusal(VERB, 201, "InvalidArgument",
            "Supply one oracle_id, an optional positive oracle_version and an optional lowercase 64-digit expected_digest.",
            ExitCode::Usage, vec![]);
        if args.keys().any(|k| !matches!(k.as_str(), "oracle_id" | "oracle_version" | "expected_digest")) {
            return usage();
        }
        let Some(id) = args.get("oracle_id").and_then(JsonValue::as_str)
            .filter(|s| !s.is_empty() && s.trim() == *s && !s.chars().any(char::is_control))
        else { return usage() };
        let version = if args.contains_key("oracle_version") {
            let Some(v) = strict_json_u64(args, "oracle_version")
                .and_then(|v| u32::try_from(v).ok()).filter(|v| *v != 0)
            else { return usage() };
            Some(v)
        } else { None };
        let expected = match args.get("expected_digest") {
            None => None,
            Some(v) => match v.as_str().and_then(|s| Digest::parse_hex(s).ok()) {
                Some(d) => Some(d),
                None => return usage(),
            },
        };
        let verified = match inspect_capture(&self.data_dir.join("oracles"), id, version, expected) {
            Ok(v) => v,
            Err(OracleError::StoreLocked { .. }) => return self.reply_refusal(VERB, 561,
                "OracleStoreBusy", "Retry after the capture writer releases the store.", ExitCode::Conflict, vec![]),
            Err(OracleError::OracleNotFound { .. }) => return self.reply_refusal(VERB, 201,
                "OracleNotFound", "No installed capture matches this ID and version.", ExitCode::DomainLaw, vec![]),
            Err(_) => return self.reply_refusal(VERB, 614, "ReplayMismatch",
                "Cannot verify the installed capture. Check its index, both CAS objects and the expected record digest.",
                ExitCode::Authorization, vec![]),
        };
        let r = verified.record;
        let digest = Digest::from_bytes(r.record_digest()).to_hex();
        let status = if r.tombstoned_by_version.is_none() { "active" } else { "tombstoned" };
        let basis = if expected.is_some() { "expected digest matched" } else { "local integrity only" };
        let human = format!("Oracle {id} version {} ({status}) verified, {basis}. Record digest {digest}", r.version);
        let data = BTreeMap::from([
            ("oracle_id".into(), JsonValue::string(id)),
            ("oracle_version".into(), JsonValue::unsigned(u64::from(r.version))),
            ("status".into(), JsonValue::string(status)),
            ("tombstoned_by_version".into(), r.tombstoned_by_version.map_or(JsonValue::Null, |v| JsonValue::unsigned(u64::from(v)))),
            ("record_digest".into(), JsonValue::string(digest)),
            ("expected_digest_matched".into(), JsonValue::Bool(expected.is_some())),
            ("index_digest".into(), JsonValue::string(verified.index_digest.to_hex())),
            ("inputs_digest".into(), JsonValue::string(Digest::from_bytes(r.inputs_digest).to_hex())),
            ("outputs_digest".into(), JsonValue::string(Digest::from_bytes(r.outputs_digest).to_hex())),
            ("input_bytes".into(), JsonValue::unsigned(verified.input_bytes)),
            ("output_bytes".into(), JsonValue::unsigned(verified.output_bytes)),
            ("captured_by".into(), JsonValue::string(r.captured_by)),
            ("reviewer".into(), JsonValue::string(r.reviewer)),
            ("publisher_version".into(), JsonValue::string(r.publisher_version)),
            ("retrieved_at".into(), JsonValue::string(r.retrieved_at)),
            ("licence".into(), JsonValue::string(r.licence)),
            ("cfr_edition".into(), r.cfr_edition.map_or(JsonValue::Null, JsonValue::string)),
        ]);
        self.reply_ok(VERB, None, data, human)
    }

    /// `fpline gate show <GATE-id>`
    pub(crate) fn handle_gate_show(&self, session: &VerifiedSession, args: &BTreeMap<String, JsonValue>) -> ServiceReply {
        if let Err(e) = self.sessions.require_role(session, ServiceRoleCap::PublicRead) { return self.reply_auth_err("gate.show", &e); }
        let Ok(Some(raw_id)) = opt_alias_str(args, "gate_id", "id") else {
            return self.reply_refusal("gate.show", 201, "MissingGateId", "gate show requires a gate or record id.", ExitCode::Usage, vec![]);
        };
        let gates = CanonicalGates::embedded();
        let as_of_opt = match optional_opt_str_arg(args, "as_of") {
            Ok(Some(s)) if s.trim().is_empty() => return self.reply_refusal("gate.show", 201, "InvalidAnchor", "as_of must be non-empty.", ExitCode::Usage, vec![]),
            Ok(o) => o.map(|s| s.trim().to_owned()),
            Err(m) => return self.reply_refusal("gate.show", 201, "InvalidAnchor", m, ExitCode::Usage, vec![]),
        };
        let (max_gate_seq, anchor) = if let Some(ref explicit) = as_of_opt {
            let Some(anc) = self.anchor_at(explicit) else { return self.reply_refusal("gate.show", 561, "StaleAnchor", &format!("Unknown or retired anchor '{explicit}'."), ExitCode::Conflict, vec![]); };
            (Some(anc.contexts.get(&ContextId::CellGate).map_or(0, |h| h.seq)), Some(explicit.clone()))
        } else {
            (None, self.latest_anchor_id.clone())
        };
        if raw_id.starts_with("gtr_") {
            let Some(rec) = self.replay_gate_records(max_gate_seq).into_iter().find(|r| r.record_id == raw_id) else {
                return self.reply_refusal("gate.show", 201, "RecordNotFound", "Gate record not found at the requested cut.", ExitCode::DomainLaw, vec![]);
            };
            let summary = format!("{} {}/{} = {} at input cut {}", rec.record_id, rec.gate_id, rec.stage, rec.outcome_str, rec.anchor_id);
            // Large logs are available on an individual verified receipt, not
            // repeated for every row of an unbounded history.
            let detail = if rec.ratebase.is_some() { self.verified_gate_payload(&rec).ok() } else { None };
            let mut data = gate_record_fields(rec);
            if let Some(mut payload) = detail {
                for name in ["testlog", "ratebase_crash_pack", "decision_seq", "evaluation_ms"] {
                    if let Some(value) = payload.remove(name) { data.insert(name.into(), value); }
                }
            }
            return self.reply_ok("gate.show", anchor, data, summary);
        }
        let Some(row) = gates.show(&raw_id) else { return self.reply_refusal("gate.show", 201, "GateNotFound", &format!("Unknown gate or alias '{raw_id}'."), ExitCode::DomainLaw, vec![]); };
        let records: Vec<JsonValue> = self
            .replay_gate_records(max_gate_seq)
            .into_iter()
            .filter(|r| r.gate_id == row.id)
            .map(|r| JsonValue::Object(gate_record_fields(r)))
            .collect();
        let stages: Vec<JsonValue> = gates
            .stages_for_gate(&row.id)
            .into_iter()
            .map(|s| {
                JsonValue::Object(BTreeMap::from([("stage".into(), JsonValue::string(&s.stage)), ("producer".into(), JsonValue::string(&s.producer)), ("acceptance_class".into(), JsonValue::string(&s.acceptance_class)), ("membership".into(), JsonValue::string(&s.membership)),]))
            })
            .collect();
        let mut data = BTreeMap::new();
        data.insert("gate_id".into(), JsonValue::string(&row.id));
        data.insert("aliases".into(), JsonValue::Array(row.aliases.iter().map(JsonValue::string).collect()));
        data.insert("owner".into(), JsonValue::string(&row.owner));
        data.insert("kind".into(), JsonValue::string(&row.kind));
        data.insert("milestone".into(), JsonValue::string(&row.milestone));
        data.insert("certifies".into(), JsonValue::string(&row.certifies));
        data.insert("pass_rule".into(), JsonValue::string(&row.pass_rule));
        data.insert("fallback".into(), JsonValue::string(&row.fallback));
        data.insert("stages".into(), JsonValue::Array(stages));
        if row.id == "GATE-RB-01" {
            data.insert("child_stages".into(), JsonValue::Array(gates.ratebase_children().iter().map(|r|
                JsonValue::Object(BTreeMap::from([
                    ("stage_key".into(), JsonValue::string(&r.slot)),
                    ("child_gate".into(), JsonValue::string(&r.gate_id)),
                    ("child_stage".into(), JsonValue::string(&r.stage)),
                    ("producer".into(), JsonValue::string(&r.producer)),
                    ("class".into(), JsonValue::string(&r.acceptance_class)),
                    ("threshold_row".into(), JsonValue::string(&r.threshold_row)),
                    ("threshold_row_digest".into(), JsonValue::string(r.threshold_row_digest.to_hex())),
                    ("permitted_outcomes".into(), JsonValue::Array(r.permitted_outcomes.iter().map(JsonValue::string).collect())),
                ]))).collect()));
        }
        data.insert("records".into(), JsonValue::Array(records.clone()));
        self.reply_ok("gate.show", anchor, data, format!("gate {}: milestone={} records={}", row.id, row.milestone, records.len()),)
    }

    /// `fpline gate check [--milestone M] [--commit SHA] [--profile m0] [--gate-id G]`
    /// Invokes the real `BD-397` `gate_eval::evaluate_gates` kernel over `registries/gates.toml` + `CELL-GATE` + `CELL-DEC`.
    pub(crate) fn handle_gate_check(&self, session: &VerifiedSession, args: &BTreeMap<String, JsonValue>) -> ServiceReply {
        if let Err(e) = self.sessions.require_role(session, ServiceRoleCap::PublicRead) { return self.reply_auth_err("gate.check", &e); }
        let milestone_owned = match optional_opt_str_arg(args, "milestone") { Ok(v) => v, Err(msg) => return self.reply_refusal("gate.check", 201, "InvalidMilestone", msg, ExitCode::Usage, vec![]) };
        let milestone = milestone_owned.as_deref().unwrap_or("M0");
        let commit = match crate::daemon::optional_str_arg(args, "commit", "HEAD") { Ok(s) if !s.trim().is_empty() => s.trim(), Ok(_) => return self.reply_refusal("gate.check", 201, "InvalidArgument", "commit must be non-empty.", ExitCode::Usage, vec![]), Err(m) => return self.reply_refusal("gate.check", 201, "InvalidArgument", m, ExitCode::Usage, vec![]) };
        let profile = match crate::daemon::optional_str_arg(args, "profile", "m0") { Ok(s) if !s.trim().is_empty() => s.trim(), Ok(_) => return self.reply_refusal("gate.check", 201, "InvalidArgument", "profile must be non-empty.", ExitCode::Usage, vec![]), Err(m) => return self.reply_refusal("gate.check", 201, "InvalidArgument", m, ExitCode::Usage, vec![]) };
        let filter_gate_owned = match crate::daemon::optional_opt_str_arg(args, "gate_id") { Ok(Some(s)) if s.trim().is_empty() => return self.reply_refusal("gate.check", 201, "InvalidArgument", "gate_id must be non-empty.", ExitCode::Usage, vec![]), Ok(o) => o.map(|s| s.trim().to_owned()), Err(m) => return self.reply_refusal("gate.check", 201, "InvalidArgument", m, ExitCode::Usage, vec![]) };
        let filter_gate = filter_gate_owned.as_deref();
        let as_of_owned = match optional_opt_str_arg(args, "as_of") {
            Ok(Some(s)) if s.trim().is_empty() => return self.reply_refusal("gate.check", 201, "InvalidAnchor", "as_of must be non-empty.", ExitCode::Usage, vec![]),
            Ok(o) => o.map(|s| s.trim().to_owned()),
            Err(m) => return self.reply_refusal("gate.check", 201, "InvalidAnchor", m, ExitCode::Usage, vec![]),
        };

        let gates = CanonicalGates::embedded();
        let catalogue = match gates.build_stage_catalogue(Some(milestone)) { Ok(v) => v, Err(e) => return self.reply_refusal("gate.check", 500, "CatalogueError", &e.to_string(), ExitCode::FoundationIo, vec![]) };
        let required_stages: BTreeSet<StageKey> = catalogue
            .list_stages(None)
            .into_iter()
            .filter(|s| filter_gate.is_none_or(|g| s.gate_id == catalogue.canonical_gate_id(g)))
            .map(|s| StageKey::new(&s.gate_id, &s.stage))
            .collect();
        if required_stages.is_empty() { return self.reply_refusal("gate.check", 201, "NoMatchingStages", "No registered gate stages matched the requested filter.", ExitCode::DomainLaw, vec![]); }

        let has_explicit_as_of = as_of_owned.is_some();
        let (anchor_id, anchor_digest, cut_seq, dec_cut_seq, reply_anchor) = if let Some(explicit) = as_of_owned {
            let Some(anc) = self.anchor_at(&explicit) else { return self.reply_refusal("gate.check", 561, "StaleAnchor", &format!("Unknown or retired anchor '{explicit}'."), ExitCode::Conflict, vec![]); };
            (explicit.clone(), anc.digest(), anc.contexts.get(&ContextId::CellGate).map_or(0, |h| h.seq), Some(anc.contexts.get(&ContextId::CellDec).map_or(0, |h| h.seq)), Some(explicit))
        } else {
            let (aid, dig) = self.resolve_anchor_or_zero();
            (aid, dig, self.ledger.head(ContextId::CellGate).seq, None, self.latest_anchor_id.clone())
        };
        let now_unix = wall_clock_seconds().unwrap_or(1_751_328_000);
        let cut_unix_secs = if has_explicit_as_of { reply_anchor.as_deref().and_then(|id| self.anchor_observed_at(id)).unwrap_or(now_unix) } else { now_unix };
        let subject = match crate::daemon::optional_str_arg(args, "subject", "*") { Ok(s) if !s.trim().is_empty() => s.trim().to_owned(), Ok(_) => return self.reply_refusal("gate.check", 201, "InvalidArgument", "subject must be non-empty.", ExitCode::Usage, vec![]), Err(m) => return self.reply_refusal("gate.check", 201, "InvalidArgument", m, ExitCode::Usage, vec![]) };

        let subject = if subject == "M0" && filter_gate.is_some_and(|g| canonical_gate(gates, g) == "GATE-RB-01") {
            "subject:GATE-RB-01/M0".to_owned()
        } else { subject };
        let cut = CandidateCut {
            commit: commit.to_owned(),
            build_profile: profile.to_owned(),
            subject,
            anchor_id: anchor_id.clone(),
            anchor_digest,
            registry_digest: catalogue.registry_digest(),
            cut_seq,
            cut_unix_secs,
            required_stages,
            requested_scopes: BTreeMap::new(),
            target_record_id: None,
        };

        let (owner_decisions, rerun_invalidations) = self.replay_owner_decisions_and_reruns_for_gate_eval(gates, dec_cut_seq);
        let mut replayed = self.replay_gate_records(Some(cut_seq));
        self.refresh_measurements(&mut replayed, &rerun_invalidations);
        // Match the evaluator's M0 subject to the catalogue selector only
        // after checking the original subject and every measured pin.
        for r in &mut replayed {
            if r.is_measured_m0_subject() {
                r.subject = "subject:GATE-RB-01/M0".into();
            }
        }
        let by_id: BTreeMap<String, (u64, StageKey, Digest)> = replayed
            .iter()
            .map(|r| (r.record_id.clone(), (r.seq, StageKey::new(canonical_gate(gates, &r.gate_id), &r.stage), gate_witness_digest(r))))
            .collect();
        let full_cat = gates.build_stage_catalogue(None).ok();
        let spec_cat = full_cat.as_ref().unwrap_or(&catalogue);
        let (eligible_pass, latest_adv_by_scope) = build_eligible_pass_map(&replayed, gates, Some(spec_cat), &rerun_invalidations, catalogue.registry_digest(), false, true);
        let eligible_ids: BTreeMap<String, (u64, StageKey, String, String, String, String)> = eligible_pass
            .into_iter()
            .map(|(k, (ps, sk, _, prof, sc, subj, cm))| (k.to_owned(), (ps, sk, prof.to_owned(), sc.to_owned(), subj.to_owned(), cm.to_owned())))
            .collect();
        let adv_seq_owned: BTreeMap<(String, String, String, String, String, String), u64> = latest_adv_by_scope
            .into_iter()
            .map(|((g, st, p, sc, su, cm), s)| ((g, st.to_owned(), p.to_owned(), sc.to_owned(), su.to_owned(), cm.to_owned()), s))
            .collect();
        let mut settled_adv: BTreeMap<(String, String, String, String, String, String), u64> = BTreeMap::new();
        for r in &replayed {
            if matches!(r.outcome_str.as_str(), "FAIL" | "NOT-RUN" | "KILL-TRIGGERED") && (eligible_ids.contains_key(&r.record_id) || !resolve_stage_spec(Some(spec_cat), gates, &r.gate_id, &r.stage).is_some_and(|s| matches!(s.acceptance, fpline_registry::gate_eval::AcceptanceClass::Record))) {
                let k = (canonical_gate(gates, &r.gate_id).to_owned(), r.stage.clone(), r.build_profile.clone(), r.scope.clone(), r.subject.clone(), r.commit.clone());
                settled_adv.entry(k).and_modify(|s| *s = (*s).max(r.seq)).or_insert(r.seq);
            }
        }
        let candidates: Vec<WitnessCandidate> = replayed
            .into_iter()
            .map(|r| {
                let self_cg = canonical_gate(gates, &r.gate_id);
                let outcome = match r.outcome_str.as_str() {
                    "PASS" => WitnessOutcome::Pass,
                    "FAIL" => WitnessOutcome::Fail { reason: r.reason.clone() },
                    "NOT-RUN" => WitnessOutcome::NotRun { reason: r.reason.clone() },
                    "KILL-TRIGGERED" => WitnessOutcome::KillTriggered { trigger_id: self_cg.to_owned() },
                    _ => WitnessOutcome::Fail { reason: "unknown outcome".into() },
                };
                let log_state = if r.log_valid {
                    LogValidationState::Valid {
                        log_digest: r.log_digest,
                        trace_digest: r.trace_digest,
                    }
                } else {
                    LogValidationState::Invalid {
                        violation_id: r.log_error.and_then(|s| s.strip_prefix("log_invalid:"))
                            .and_then(|s| s.split_whitespace().next()).unwrap_or("corrupt_or_zero_log_digest").into(),
                        detail: r.log_error.unwrap_or("committed gate witness has invalid digests or fields").into(),
                    }
                };
                let wd = gate_witness_digest(&r);
                let stage_spec = resolve_stage_spec(Some(spec_cat), gates, &r.gate_id, &r.stage);
                let is_record_stage = stage_spec.is_some_and(|s| matches!(s.acceptance, AcceptanceClass::Record));
                let is_adverse_breaker = matches!(outcome, WitnessOutcome::KillTriggered { .. })
                    || (matches!(outcome, WitnessOutcome::Fail { .. })
                        && (!is_record_stage
                            || r.measured_denominators == 0
                            || stage_spec.is_some_and(|s| !s.permitted_outcomes.contains(&fpline_registry::gate_eval::OutcomeKind::Fail))));
                let apply_prereq_excl = !is_adverse_breaker && (matches!(outcome, WitnessOutcome::Pass) || is_record_stage);
                let mut pre_exclusion = if let Some(reason) = r.measurement_error {
                    Some(reason.to_owned())
                } else if apply_prereq_excl {
                    find_rerun_invalidation(&rerun_invalidations, gates, &r, self_cg)
                        .map(|inv| format!("superseded_by_open_decision_rerun:{}", inv.odr_id))
                } else {
                    None
                };
                if apply_prereq_excl && matches!(outcome, WitnessOutcome::Pass) {
                    let skey = (self_cg.to_owned(), r.stage.clone(), r.build_profile.clone(), r.scope.clone(), r.subject.clone(), r.commit.clone());
                    if let Some(&asq) = adv_seq_owned.get(&skey) && asq > r.seq && !settled_adv.get(&skey).is_some_and(|&sq| sq > r.seq) {
                        pre_exclusion.get_or_insert_with(|| format!("undecided_adverse_supersession:{asq}"));
                    }
                }
                let self_sk = StageKey::new(self_cg, &r.stage);
                let mut prereq_map = BTreeMap::new();
                for pr in &r.cited_prerequisites {
                    if pr == &r.record_id {
                        if apply_prereq_excl { prereq_map.insert(self_sk.clone(), wd); }
                    } else if let Some((p_seq, sk, pd)) = by_id.get(pr) {
                        if !apply_prereq_excl && sk == &self_sk { continue; }
                        if *p_seq >= r.seq {
                            if apply_prereq_excl { pre_exclusion.get_or_insert_with(|| format!("future_prerequisite:{pr}")); }
                        } else if apply_prereq_excl
                            && sk != &self_sk
                            && !eligible_ids.get(pr).is_some_and(|(ps, esk, prof, sc, subj, cm)| {
                                *ps < r.seq
                                    && prof == &r.build_profile
                                    && sc == &r.scope
                                    && cm == &r.commit
                                    && adv_seq_owned.get(&(esk.gate_id.clone(), esk.stage.clone(), prof.clone(), sc.clone(), subj.clone(), cm.clone())).is_none_or(|&asq| asq <= *ps)
                            })
                        {
                            pre_exclusion.get_or_insert_with(|| format!("ineligible_prerequisite:{pr}"));
                        } else if prereq_map.insert(sk.clone(), *pd).is_some_and(|prev| prev != *pd) {
                            if apply_prereq_excl { pre_exclusion.get_or_insert_with(|| format!("conflicting_prerequisite:{pr}")); }
                        }
                    } else if apply_prereq_excl {
                        pre_exclusion.get_or_insert_with(|| format!("missing_prerequisite:{pr}"));
                    }
                }
                WitnessCandidate {
                    record_id: r.record_id.clone(),
                    seq: r.seq,
                    recorded_at_unix_secs: r.recorded_at_unix,
                    gate_id: r.gate_id,
                    stage: r.stage,
                    commit: r.commit,
                    build_profile: r.build_profile,
                    subject: r.subject,
                    scope: r.scope,
                    registry_digest: r.registry_digest.unwrap_or_else(|| catalogue.registry_digest()),
                    anchor_id: r.anchor_id,
                    anchor_digest: r.anchor_digest,
                    witness_anchor_seq: r.seq,
                    claim_kind: r.claim_kind,
                    outcome,
                    measured_denominators: r.measured_denominators,
                    log_state,
                    witness_digest: wd,
                    prerequisite_witnesses: prereq_map,
                    prerequisite_equivalences: BTreeMap::new(),
                    equivalence_proof: None,
                    owner_decision_id: None,
                    pre_exclusion,
                }
            })
            .collect();

        let report = match evaluate_gates(&catalogue, &cut, &candidates, &[], &owner_decisions) { Ok(v) => v, Err(e) => return self.reply_refusal("gate.check", 500, "GateEvaluationError", &e.to_string(), ExitCode::FoundationIo, vec![]) };

        let stage_rows: Vec<JsonValue> = report
            .stages
            .values()
            .map(|st| {
                JsonValue::Object(BTreeMap::from([
                    ("gate_id".into(), JsonValue::string(&st.gate_id)),
                    ("stage".into(), JsonValue::string(&st.stage)),
                    ("requirement".into(), JsonValue::string(&st.requirement)),
                    ("satisfied".into(), JsonValue::Bool(st.satisfied)),
                    (
                        "selected_record_id".into(),
                        st.selected_record_id.as_ref().map_or(JsonValue::Null, JsonValue::string),
                    ),
                    (
                        "missing_reason".into(),
                        st.missing_reason.as_ref().map_or(JsonValue::Null, |m| JsonValue::string(m.code_token())),
                    ),
                    (
                        "exclusions".into(),
                        JsonValue::Array(st.exclusions.iter().map(|ex| {
                            let mut fields = BTreeMap::from([
                                ("record_id".into(), JsonValue::string(&ex.record_id)),
                                ("reason".into(), JsonValue::string(ex.reason.code_token())),
                            ]);
                            if let fpline_registry::gate_eval::ExclusionReason::UpstreamExcluded(detail) = &ex.reason {
                                fields.insert("detail".into(), JsonValue::string(detail));
                            }
                            JsonValue::Object(fields)
                        }).collect()),
                    ),
                ]))
            })
            .collect();
        let satisfied_count = report.stages.values().filter(|s| s.satisfied).count();
        let total_count = report.stages.len();
        let stop_state = self.compute_stop_obligation_at(Some(cut_seq), dec_cut_seq);

        let mut data = BTreeMap::new();
        data.insert("milestone".into(), JsonValue::string(milestone));
        data.insert("commit".into(), JsonValue::string(commit));
        data.insert("build_profile".into(), JsonValue::string(profile));
        data.insert("overall_pass".into(), JsonValue::Bool(report.all_satisfied && !stop_state.delivery_stopped));
        data.insert("satisfied_stages".into(), JsonValue::unsigned(satisfied_count as u64));
        data.insert("total_stages".into(), JsonValue::unsigned(total_count as u64));
        data.insert("ob_m0_stop_open".into(), JsonValue::Bool(stop_state.open));
        data.insert("delivery_stopped".into(), JsonValue::Bool(stop_state.delivery_stopped));
        data.insert("report_digest".into(), JsonValue::string(report.report_digest.to_hex()));
        data.insert("stages".into(), JsonValue::Array(stage_rows));

        self.reply_ok("gate.check", reply_anchor, data, format!("gate check {milestone}: {satisfied_count}/{total_count} satisfied, overall_pass={} ob_m0_stop_open={}", report.all_satisfied && !stop_state.delivery_stopped, stop_state.open),)
    }

    /// `fpline gate run --from-record <gtr_id>` (`BD-097` AC #5, `§44.3` G/S; L->305, `§51.11`):
    /// Offline deterministic rerun from pinned inputs. Leaves `CELL-GATE` unchanged and refuses
    /// any pin/digest/CAS mismatch with `FPLINE-REF-614 ReplayMismatch`.
    pub(crate) fn handle_gate_run(&self, session: &VerifiedSession, args: &BTreeMap<String, JsonValue>) -> ServiceReply {
        if matches!(session.world, WorldId::Live { .. }) || self.mode == fpline_envelope::Mode::LiveAdvisory {
            return self.reply_refusal_for(Some(session), Some("CELL-GATE"), "gate.run", 305, "WorldMismatch", "gate run is refused in Live-advisory mode (§44.3 G, S; L->305).", ExitCode::Authorization, vec![]);
        }
        if let Err(e) = self.sessions.require_role(session, ServiceRoleCap::PublicRead) { return self.reply_auth_err("gate.run", &e); }
        if let Some(fv) = args.get("from_record")
            && !matches!(fv, JsonValue::String(s) if !s.is_empty() && s == s.trim())
        {
            return self.reply_refusal("gate.run", 201, "InvalidArg", "Supply a non-empty --from-record id without surrounding whitespace.", ExitCode::Usage, vec![]);
        }
        #[cfg(feature = "m0")]
        if args.get("from_record").and_then(JsonValue::as_str).is_none_or(|s| s.trim().is_empty())
            && let Some(gid) = args.get("gate_id").and_then(JsonValue::as_str).map(str::trim)
        {
            if matches!(gid, "GATE-RB-01" | "GATE-RB-KA") { return self.handle_gate_run_rb01(args); }
            if gid == "GATE-RB-05" { return self.handle_gate_run_rb05(args); }
            if gid == "GATE-DATA-02" { return self.handle_gate_run_data02(session, args); }
            if matches!(gid, "GATE-DATA-04" | "KA-DATA-10") { return self.handle_archive_monitor(session, args); }
            if matches!(gid, "GATE-SYS-01" | "GATE-SYS-01/M0/coverage") {
                return self.handle_gate_run_sys01(session, args);
            }
            if matches!(gid, "GATE-CORE-12" | "GATE-CORE-12/M0/internal") {
                return self.handle_gate_run_core12(session, args);
            }
        }
        let Some(from_record) = args.get("from_record").and_then(JsonValue::as_str).map(str::trim).filter(|s| !s.is_empty()) else { return self.reply_refusal("gate.run", 201, "MissingFromRecord", "gate run requires --from-record <gtr_id>, GATE-DATA-02, GATE-DATA-04, KA-DATA-10, GATE-RB-01, GATE-RB-05, GATE-SYS-01, or GATE-CORE-12.", ExitCode::Usage, vec![]); };
        let head_before = self.ledger.head(ContextId::CellGate);
        let Some(rec) = self.replay_gate_records(None).into_iter().find(|r| r.record_id == from_record) else { return self.reply_refusal("gate.run", 201, "RecordNotFound", &format!("Gate record '{from_record}' not found in CELL-GATE."), ExitCode::DomainLaw, vec![]); };
        let mismatch = |msg: &str| self.reply_refusal_for(Some(session), Some("CELL-GATE"), "gate.run", 614,
            "ReplayMismatch", &format!("{msg} Inspect gate show {} for {} at input cut {} and retry with its original pins.",
                rec.gate_id, rec.record_id, rec.anchor_id), ExitCode::Authorization, vec![rec.record_id.clone()]);
        let cas_map = match self.verified_gate_payload(&rec) {
            Ok(map) => map,
            Err(reason) => return mismatch(reason),
        };
        let recomputed_digest = gate_witness_digest(&rec).to_hex();
        for (pin, value) in args {
            if !matches_replay_pin(pin, value, &rec, &cas_map, &recomputed_digest) {
                return mismatch(&format!("Unbound or mismatched replay operand --{}.", pin.replace('_', "-")));
            }
        }
        let reproduced = if cas_map.contains_key("verdict_digest") {
            let Some(through) = rec.seq.checked_sub(1) else { return mismatch("Missing original ledger prefix."); };
            let historical_reruns = if let Some(seq) = strict_json_u64(&cas_map, "decision_seq") {
                if seq > self.ledger.head(ContextId::CellDec).seq { return mismatch("Decision prefix is unavailable."); }
                self.replay_owner_decisions_and_reruns_for_gate_eval(CanonicalGates::embedded(), Some(seq)).1
            } else { Vec::new() };
            let measurement = match self.measure_gate(&cas_map, &self.replay_gate_records(Some(through)), &historical_reruns) {
                Ok(m) => m,
                Err(reason) => return mismatch(reason),
            };
            for (key, computed) in measurement {
                if !cas_map.get(&key).is_some_and(|stored| *stored == computed) {
                    return mismatch(&format!("Recomputed {key} differs from the registered measurement."));
                }
            }
            true
        } else {
            false
        };
        let head_after = self.ledger.head(ContextId::CellGate);
        let data = BTreeMap::from([
            ("from_record".into(), JsonValue::string(&rec.record_id)),
            ("ratebase".into(), rec.ratebase.clone().unwrap_or(JsonValue::Null)),
            ("gate_id".into(), JsonValue::string(&rec.gate_id)),
            ("stage".into(), JsonValue::string(&rec.stage)),
            ("outcome".into(), JsonValue::string(&rec.outcome_str)),
            ("commit".into(), JsonValue::string(&rec.commit)),
            ("build_profile".into(), JsonValue::string(&rec.build_profile)),
            ("cas_root".into(), JsonValue::string(&rec.cas_root)),
            ("recomputed_witness_digest".into(), JsonValue::string(&recomputed_digest)),
            ("cas_payload_verified".into(), JsonValue::Bool(true)),
            ("witness_decoded".into(), JsonValue::Bool(true)),
            ("anchor_id".into(), JsonValue::string(&rec.anchor_id)),
            ("anchor_digest".into(), JsonValue::string(rec.anchor_digest.to_hex())),
            ("cell_gate_seq".into(), JsonValue::unsigned(rec.seq)),
            ("verdict_digest".into(), cas_map.get("verdict_digest").cloned().unwrap_or(JsonValue::Null)),
            ("log_evidence".into(), JsonValue::string(rec.log_evidence())),
            ("verification_mode".into(), JsonValue::string(if !reproduced { "cas_witness_integrity" }
                else if rec.gate_id == "KA-RB-01" { "review_pair" } else { "ratebase_composite" })),
            ("execution_status".into(), JsonValue::string(if reproduced { "matched" } else { "unavailable" })),
            ("reproduced".into(), JsonValue::Bool(reproduced)),
            ("cell_gate_unchanged".into(), JsonValue::Bool(head_before == head_after)),
        ]);
        let status = if reproduced { "composite verdict reproduced" } else { "witness integrity verified, producer execution unavailable" };
        self.reply_ok("gate.run", self.latest_anchor_id.clone(), data, format!("gate run --from-record {} ({}/{} at {}): {status}", rec.record_id, rec.gate_id, rec.stage, rec.anchor_id))
    }

    /// Check all fields, including the retained test log and future producer
    /// fields. Only the private idempotency metadata is absent from the CAS.
    fn verified_gate_payload(&self, record: &CommittedGateRecord)
        -> Result<BTreeMap<String, JsonValue>, &'static str>
    {
        if !record.log_valid {
            return Err(record.log_error.unwrap_or("Invalid witness digest, prerequisite or measurement fields."));
        }
        let root = Digest::parse_hex(&record.cas_root).map_err(|_| "Invalid pinned CAS root.")?;
        let (_, bytes) = self.cas.get_verified(root).map_err(|_| "Missing or corrupt pinned CAS payload.")?;
        let batches = self.ledger.batches_for(ContextId::CellGate);
        let delta = batches.binary_search_by_key(&record.seq, |batch| batch.seq).ok()
            .and_then(|index| batches.get(index))
            .and_then(|batch| batch.deltas.iter().find(|d| d.kind == "gate.record" && d.cas_root == Some(root)))
            .ok_or("Missing gate record at the pinned sequence.")?;
        let Ok(JsonValue::Object(mut committed)) = json::parse(&delta.payload) else {
            return Err("Invalid gate record in CELL-GATE.");
        };
        for field in ["_idem_key", "_idem_req_digest", "_idem_principal", "_idem_status_ref", "_idem_outcome"] {
            committed.remove(field);
        }
        if committed.get("record_id").and_then(JsonValue::as_str) != Some(record.record_id.as_str())
            || json::encode_object(&committed).as_deref() != Ok(bytes.as_slice())
        {
            return Err("CAS payload contents disagree with committed CELL-GATE witness fields.");
        }
        Ok(committed)
    }

    /// Reselect the producer's witnesses for the requested prefix. A new PASS
    /// for a child is a different input even when its reported outcome agrees.
    /// Keep historical replay separate: it uses the prefix before registration.
    fn refresh_measurements(&self, records: &mut [CommittedGateRecord], reruns: &[GateRerunInvalidation]) {
        fn cut(r: &CommittedGateRecord, stack: Digest) -> (&str, &str, &str, &str, &str, Digest) {
            (&r.commit, &r.build_profile, &r.subject, &r.scope, &r.anchor_id, r.filing_cohort_digest.unwrap_or(stack))
        }
        let measured = |r: &CommittedGateRecord| r.log_valid && r.outcome_str == "PASS" && r.verdict_digest.is_some();
        // An unrelated filing must neither change a selection nor cause a
        // full history scan for every old measurement.
        let mut by_cut = BTreeMap::new();
        for record in records.iter().filter(|r| measured(r)) {
            by_cut.entry(cut(record, self.stack_lock_digest)).or_insert_with(Vec::new);
        }
        if by_cut.is_empty() { return; }
        for record in records.iter() {
            if let Some(group) = by_cut.get_mut(&cut(record, self.stack_lock_digest)) {
                group.push(record);
            }
        }
        // New attendance changes BD-107 and downstream claim status. It
        // cannot erase a passing blocking set. Verify the reports actually
        // recorded, and keep reselecting blockers through the live cut.
        let report = |r: &CommittedGateRecord| matches!(r.gate_id.as_str(), "KA-RB-01R" | "KA-RB-GAS");
        let mut report_heads = BTreeMap::new();
        let mut selections = BTreeMap::new();
        let mut rejected = Vec::new();
        for (index, record) in records.iter().enumerate() {
            if report(record) {
                report_heads.insert(cut(record, self.stack_lock_digest), record.seq);
            }
            if !measured(record) { continue; }
            let result = self.verified_gate_payload(record).and_then(|fields| {
                // Many historical successes can cite the same cut. Do the
                // selection and child CAS checks only once per input set.
                let binding = cut(record, self.stack_lock_digest);
                let report_head = report_heads.get(&binding).copied().unwrap_or(0);
                let key = (binding, &record.gate_id, &record.stage, record.claim_kind,
                    record.anchor_digest, record.registry_digest, report_head);
                let selection = selections.entry(key).or_insert_with(|| {
                    let group = by_cut.get(&binding).ok_or("Missing original input cut.")?;
                    let records = group.iter().copied().filter(|r| !report(r) || r.seq <= report_head);
                    self.select_gate_inputs(&fields, records, reruns)
                });
                let GateSelection { inputs, verdict, count, ratebase } = selection.as_ref().map_err(|reason| *reason)?;
                if ratebase != &record.ratebase {
                    return Err("Ratebase stage evidence changed. Recompute the verdict at this cut.");
                }
                if inputs != &record.input_digests || *count as u64 != record.measured_denominators {
                    return Err("Selected witnesses changed. Rerun the producer and register the new result.");
                }
                if record.verdict_digest != Some(*verdict) {
                    return Err("Selected verdict changed. Rerun the producer and register the new result.");
                }
                Ok(())
            });
            if let Err(reason) = result {
                rejected.push((index, reason));
            }
        }
        for (index, reason) in rejected {
            records[index].measurement_error = Some(reason);
        }
    }

    fn select_gate_inputs<'a>(&self, fields: &BTreeMap<String, JsonValue>,
        records: impl DoubleEndedIterator<Item = &'a CommittedGateRecord> + Clone,
        reruns: &[GateRerunInvalidation]) -> Result<GateSelection, &'static str>
    {
        let field = |k: &str| fields.get(k).and_then(JsonValue::as_str)
            .filter(|s| !s.trim().is_empty()).ok_or("Missing gate measurement pin.");
        let gate = field("gate_id")?;
        let anchor_id = field("anchor_id")?;
        let anchor = self.anchor_at(anchor_id).ok_or("The original input anchor is unavailable.")?;
        let commit = field("commit")?;
        if commit == "HEAD" || field("anchor_digest")? != anchor.digest().to_hex() || field("claim_kind")? != "K" {
            return Err("Pin the exact candidate, input anchor and K claim.");
        }
        let profile = field("build_profile")?;
        let subject = field("subject")?;
        let scope = field("scope")?;
        let registry = CanonicalGates::embedded().digest();
        let mut selected = Vec::new();
        let (outcome, digest, count, ratebase) = match gate {
            "KA-RB-01" if requires_review_pair(gate, field("stage")?, field("outcome")?) => {
                // The aggregate is a conjunction. A self-asserted PASS cannot
                // stand in for either independently registered review.
                for review in ["nopr", "final"] {
                    let child = records.clone().rev().find(|r| r.gate_id == gate
                        && r.stage.strip_prefix("M0/").unwrap_or(&r.stage) == review
                        && r.build_profile == profile && r.scope == scope && r.subject == subject
                        && r.commit == commit && r.anchor_id == anchor_id
                        && r.filing_cohort_digest.unwrap_or(self.stack_lock_digest) == self.stack_lock_digest)
                        .ok_or("Missing KA-RB-01 review. Register nopr and final at the same input cut, subject and revision.")?;
                    if !child.log_valid || child.claim_kind != ClaimKind::K || child.outcome_str != "PASS"
                        || child.measured_denominators == 0 || child.anchor_digest != anchor.digest()
                        || child.registry_digest.is_some_and(|d| d != registry)
                        || !child.cited_prerequisites.is_empty()
                    {
                        return Err("KA-RB-01 requires two eligible measured review passes at the original cut.");
                    }
                    selected.push(gate_witness_digest(child));
                }
                let [nopr, final_review] = selected.as_slice() else { return Err("Missing KA-RB-01 review."); };
                ("PASS", review_log::verdict(*nopr, *final_review), selected.len(), None)
            }
            #[cfg(feature = "m0")]
            "GATE-RB-01" if field("stage")? == "M0" => {
                if field("registry_digest")? != registry.to_hex() {
                    return Err("The original registry is unavailable.");
                }
                let cohort = parse_cohort_digest_arg(fields)?.ok_or("Missing original filing cohort.")?;
                let mut cut = fpline_ratebase::gate_rb01::GateRb01Cut {
                    commit: commit.into(), build_profile: profile.into(), subject: subject.into(), scope: scope.into(),
                    anchor_id: anchor_id.into(), anchor_digest: anchor.digest(), registry_digest: registry,
                    filing_cohort_digest: cohort, enforce_m0_ingested_inputs: true,
                    admitted_m0_inputs: BTreeSet::new(),
                };
                self.bind_ratebase_sources(&mut cut, records.clone());
                let verdict = self.evaluate_rb01_at(&cut, records.clone(), reruns).map_err(|_| "Invalid Ratebase candidate cut.")?;
                if field("outcome")? == "PASS" && verdict.missing_blocking.iter().any(|(_, _, reason)|
                    *reason == fpline_ratebase::gate_rb01::IneligibilityReason::InputNotM0Ingested) {
                    return Err("input_not_m0_ingested: cite retained governed CELL-SRC content digests at the input anchor and rerun the child.");
                }
                if field("outcome")? == "PASS" && verdict.missing_blocking.iter().any(|(_, _, reason)|
                    *reason == fpline_ratebase::gate_rb01::IneligibilityReason::InvalidatedOrWithdrawn) {
                    return Err("A selected witness was invalidated. Rerun the child before the aggregate.");
                }
                // An eligible failure is actionable even on the first child.
                // Incomplete evidence stays visible without synthetic digests.
                selected.extend(verdict.blocking_stages.values().filter_map(|stage| stage.selected_record_digest));
                let count = selected.len();
                selected.extend(verdict.report_stages.values().filter_map(|stage| stage.selected_record_digest));
                (verdict.disposition.as_str(), verdict.verdict_digest, count, Some(JsonValue::Object(ratebase::evidence(&verdict))))
            }
            _ => return Err("No executable producer is available for this gate in the current profile."),
        };
        if field("outcome")? != outcome { return Err("Requested outcome disagrees with the measured result."); }
        for d in &selected {
            let child = records.clone().find(|r| gate_witness_digest(r) == *d).ok_or("Missing original witness.")?;
            if child.outcome_str == "PASS" && find_rerun_invalidation(reruns, CanonicalGates::embedded(), child, &child.gate_id).is_some() {
                return Err("A selected witness was invalidated. Rerun the child before the aggregate.");
            }
            self.verified_gate_payload(child)?;
        }
        Ok(GateSelection { inputs: selected, verdict: digest, count, ratebase })
    }

    /// Derive all persisted pins from the same selection used at acceptance.
    fn measure_gate(&self, fields: &BTreeMap<String, JsonValue>, records: &[CommittedGateRecord],
        reruns: &[GateRerunInvalidation]) -> Result<BTreeMap<String, JsonValue>, &'static str>
    {
        let started = std::time::Instant::now();
        let GateSelection { inputs: selected, verdict: digest, count, ratebase } =
            self.select_gate_inputs(fields, records.iter(), reruns)?;
        let mut pins = BTreeMap::from([
            ("verdict_digest".into(), JsonValue::string(digest.to_hex())),
            ("measured_denominators".into(), JsonValue::unsigned(count as u64)),
            ("input_digests".into(), JsonValue::Array(selected.iter().map(|d| JsonValue::string(d.to_hex())).collect())),
        ]);
        if let Some(evidence) = ratebase {
            let elapsed = strict_json_u64(fields, "evaluation_ms").unwrap_or_else(||
                u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX));
            pins.extend(ratebase_log::generate(fields, &evidence, &selected, self.stack_lock_digest, digest, elapsed)?);
            pins.insert("ratebase".into(), evidence);
        } else {
            let raw = fields.get("testlog").and_then(JsonValue::as_str)
                .ok_or("log_invalid:V-05 supply --testlog-file with the two BD-076 observations")?;
            let (log_digest, trace_digest) = review_log::verify(raw, fields, &selected, self.stack_lock_digest)?;
            pins.insert("log_digest".into(), JsonValue::string(log_digest.to_hex()));
            pins.insert("trace_digest".into(), JsonValue::string(trace_digest.to_hex()));
        }
        Ok(pins)
    }

    #[cfg(feature = "m0")]
    fn matches_ratebase_cut(&self, r: &CommittedGateRecord, cut: &fpline_ratebase::gate_rb01::GateRb01Cut) -> bool {
        r.commit == cut.commit && r.build_profile == cut.build_profile
            && r.subject == cut.subject && r.scope == cut.scope && r.anchor_id == cut.anchor_id
            && r.anchor_digest == cut.anchor_digest
            && r.filing_cohort_digest.unwrap_or(self.stack_lock_digest) == cut.filing_cohort_digest
    }

    #[cfg(feature = "m0")]
    fn bind_ratebase_sources<'a>(&self, cut: &mut fpline_ratebase::gate_rb01::GateRb01Cut,
        records: impl Iterator<Item = &'a CommittedGateRecord>) {
        use fpline_ratebase::gate_rb01::GateRb01Stage;
        // Only look up inputs already cited by children of this exact cut.
        // Passing a digest to the CLI is never a way to query arbitrary CAS
        // objects or to add evidence to the source owner's ledger.
        let wanted = records.filter(|r| self.matches_ratebase_cut(r, cut) && r.claim_kind == ClaimKind::K
            && GateRb01Stage::match_child(&r.gate_id, &r.stage).is_some_and(|s| s.is_blocking()))
            .flat_map(|r| r.input_digests.iter().copied()).collect();
        cut.admitted_m0_inputs = self.anchor_at(&cut.anchor_id).map_or_else(BTreeSet::new, |anchor|
            crate::harvest_store::gate_input_digests(&self.ledger, &self.cas,
                self.sessions.active_world(), anchor, &wanted));
    }

    #[cfg(feature = "m0")]
    fn parse_rb_cut(&self, args: &BTreeMap<String, JsonValue>, records: &[CommittedGateRecord]) -> Result<fpline_ratebase::gate_rb01::GateRb01Cut, ServiceReply> {
        let non_empty_str = |k: &str, def: &str| match crate::daemon::optional_str_arg(args, k, def) {
            Ok(s) if !s.trim().is_empty() => Ok(s.trim().to_owned()),
            Ok(_) => Err(self.reply_refusal("gate.run", 201, "InvalidArg", &format!("{k} must be non-empty."), ExitCode::Usage, vec![])),
            Err(m) => Err(self.reply_refusal("gate.run", 201, "InvalidArg", m, ExitCode::Usage, vec![])),
        };
        let commit = match opt_alias_str(args, "commit", "candidate_commit") {
            Ok(Some(v)) if !v.trim().is_empty() => v.trim().to_owned(),
            Ok(Some(_)) => return Err(self.reply_refusal("gate.run", 201, "InvalidArg", "commit must be non-empty.", ExitCode::Usage, vec![])),
            Ok(None) => "HEAD".into(),
            Err(m) => return Err(self.reply_refusal("gate.run", 201, "InvalidArg", m, ExitCode::Usage, vec![])),
        };
        let (profile, subject, scope) = (non_empty_str("profile", "m0")?, non_empty_str("subject", "M0")?, non_empty_str("scope", "m0")?);
        let anchor_opt = match optional_opt_str_arg(args, "anchor") {
            Ok(Some(s)) if s.trim().is_empty() => return Err(self.reply_refusal("gate.run", 201, "InvalidAnchor", "anchor must be non-empty.", ExitCode::Usage, vec![])),
            Ok(o) => o,
            Err(m) => return Err(self.reply_refusal("gate.run", 201, "InvalidAnchor", m, ExitCode::Usage, vec![])),
        };
        let (anchor_id, anchor_digest) = if let Some(explicit) = anchor_opt.as_deref().map(str::trim) {
            let Some(anc) = self.anchor_at(explicit) else {
                return Err(self.reply_refusal("gate.run", 201, "UnknownAnchor", &format!("Unknown cut anchor '{explicit}'."), ExitCode::DomainLaw, vec![]));
            };
            (explicit.to_owned(), anc.digest())
        } else {
            self.resolve_anchor_or_zero()
        };
        let reg_digest = CanonicalGates::embedded().digest();
        if args.contains_key("registry_digest") && parse_opt_nonzero_digest_arg(args, "registry_digest") != Ok(Some(reg_digest)) {
            return Err(self.reply_refusal("gate.run", 201, "InvalidRegistryDigest",
                "Pin the current gates registry digest.", ExitCode::Usage, vec![]));
        }
        let cohort_digest = parse_cohort_digest_arg(args)
            .map_err(|m| self.reply_refusal("gate.run", 201, "InvalidCohortDigest", m, ExitCode::Usage, vec![]))?
            .unwrap_or(self.stack_lock_digest);
        if optional_bool_arg(args, "enforce_m0_ingested_inputs", true) != Ok(true) {
            return Err(self.reply_refusal("gate.run", 201, "InvalidFlag",
                "M0 input admission is required. Omit --enforce-m0-ingested-inputs or use true.", ExitCode::Usage, vec![]));
        }
        let mut cut = fpline_ratebase::gate_rb01::GateRb01Cut {
            commit, build_profile: profile, anchor_id, anchor_digest,
            registry_digest: reg_digest, filing_cohort_digest: cohort_digest,
            subject, scope, enforce_m0_ingested_inputs: true, admitted_m0_inputs: BTreeSet::new(),
        };
        self.bind_ratebase_sources(&mut cut, records.iter());
        if args.contains_key("admitted_m0_inputs") {
            let pins = parse_admitted_m0_inputs(args)
                .map_err(|m| self.reply_refusal("gate.run", 201, "InvalidAdmittedInputs", m, ExitCode::Usage, vec![]))?;
            if pins != cut.admitted_m0_inputs {
                return Err(self.reply_refusal("gate.run", 201, "InvalidAdmittedInputs",
                    "The pinned set differs from the verified CELL-SRC inputs cited at this anchor. Check --admitted-m0-input or omit it.",
                    ExitCode::Usage, vec![]));
            }
        }
        Ok(cut)
    }

    #[cfg(feature = "m0")]
    fn ratebase_witness(&self, record: CommittedGateRecord, cut: &fpline_ratebase::gate_rb01::GateRb01Cut,
        reruns: &[GateRerunInvalidation]) -> fpline_ratebase::gate_rb01::ChildWitness
    {
        use fpline_ratebase::{gate_rb01::{ChildOutcome, GateRb01Stage}, gate_rb05::ReleaseCommonStage};
        // A live read must not fall back to an older PASS when the current
        // witness is lost. Apply supersession in the evaluator, leaving both
        // the committed outcome and any adverse records intact. Historical
        // replay verifies its selected children against its own prefix.
        let gates = CanonicalGates::embedded();
        let relevant = self.matches_ratebase_cut(&record, cut)
            && (GateRb01Stage::match_child(&record.gate_id, &record.stage).is_some()
                || ReleaseCommonStage::match_witness(&record.gate_id, &record.stage).is_some());
        let invalidated = relevant && (self.verified_gate_payload(&record).is_err()
            || (record.outcome_str == "PASS" && find_rerun_invalidation(
                reruns, gates, &record, canonical_gate(gates, &record.gate_id)).is_some()));
        let mut witness = gate_record_to_child_witness(record, cut.registry_digest, self.stack_lock_digest);
        if invalidated { witness.outcome = ChildOutcome::Invalidated; }
        witness
    }

    #[cfg(feature = "m0")]
    fn evaluate_rb01_at<'a>(&self, cut: &fpline_ratebase::gate_rb01::GateRb01Cut,
        records: impl Iterator<Item = &'a CommittedGateRecord>, reruns: &[GateRerunInvalidation])
        -> Result<fpline_ratebase::gate_rb01::GateRb01Verdict, fpline_ratebase::gate_rb01::GateRb01Error>
    {
        use fpline_ratebase::gate_rb01::{ChildOutcome, GateRb01Stage, compute_ka_rb_01_fix_cycle, evaluate_gate_rb01};
        ratebase::validate_bindings()?;
        // For the diagnosis count only cuts that actually selected the
        // workpapers. A missing review or an unrelated KA-RB-01 stage is
        // neither a new failure nor evidence of repair.
        let mut previous = BTreeMap::new();
        let mut witnesses = Vec::new();
        for r in records {
            if r.subject != cut.subject || r.scope != cut.scope || r.build_profile != cut.build_profile {
                continue;
            }
            if let Some(slot) = GateRb01Stage::match_child(&r.gate_id, &r.stage) {
                if slot.is_blocking() || self.matches_ratebase_cut(r, cut) {
                    witnesses.push(self.ratebase_witness(r.clone(), cut, reruns));
                }
                continue;
            }
            if r.gate_id != "GATE-RB-01" || !r.log_valid || r.claim_kind != ClaimKind::K
                || (r.commit == cut.commit && r.anchor_id == cut.anchor_id)
                || r.filing_cohort_digest != Some(cut.filing_cohort_digest)
                || r.registry_digest != Some(cut.registry_digest)
            {
                continue;
            }
            let Some(JsonValue::Array(stages)) = r.ratebase.as_ref().and_then(|v| v.get("blocking_stages")) else { continue };
            let reviews: Vec<_> = stages.iter().filter(|row|
                row.get("child_gate").and_then(JsonValue::as_str) == Some("KA-RB-01"))
                .filter_map(|row| row.get("outcome").and_then(JsonValue::as_str)).collect();
            let outcome = if reviews.contains(&"FAIL") { ChildOutcome::Fail }
                else if reviews == ["PASS", "PASS"] { ChildOutcome::Pass } else { continue };
            previous.insert((&r.commit, &r.anchor_id), (r.seq, outcome));
        }
        let mut cuts: Vec<_> = previous.into_values().collect();
        cuts.sort_unstable_by_key(|(seq, _)| *seq);
        let prior_streak = compute_ka_rb_01_fix_cycle(&cuts.into_iter().map(|(_, outcome)| outcome).collect::<Vec<_>>());
        evaluate_gate_rb01(cut, &witnesses, prior_streak)
    }

    #[cfg(feature = "m0")]
    fn handle_gate_run_rb01(&self, args: &BTreeMap<String, JsonValue>) -> ServiceReply {
        let head_before = self.ledger.head(ContextId::CellGate);
        let records = self.replay_gate_records(None);
        let cut = match self.parse_rb_cut(args, &records) { Ok(v) => v, Err(r) => return r };
        let (commit, profile, anchor_id) = (&cut.commit, &cut.build_profile, &cut.anchor_id);
        let (_, reruns) = self.replay_owner_decisions_and_reruns_for_gate_eval(CanonicalGates::embedded(), None);
        let verdict = match self.evaluate_rb01_at(&cut, records.iter(), &reruns) { Ok(v) => v, Err(e) => return self.reply_refusal("gate.run", 201, "GateRb01Error", &e.to_string(), ExitCode::DomainLaw, vec![]) };
        let mut data = ratebase::evidence(&verdict);
        data.extend(BTreeMap::<String, JsonValue>::from([
            ("gate_id".into(), JsonValue::string(verdict.gate_id)),
            ("verdict_digest".into(), JsonValue::string(verdict.verdict_digest.to_hex())),
            ("commit".into(), JsonValue::string(commit)),
            ("build_profile".into(), JsonValue::string(profile)),
            ("anchor_id".into(), JsonValue::string(anchor_id)),
            ("anchor_digest".into(), JsonValue::string(cut.anchor_digest.to_hex())),
            ("registry_digest".into(), JsonValue::string(cut.registry_digest.to_hex())),
            ("filing_cohort_digest".into(), JsonValue::string(cut.filing_cohort_digest.to_hex())),
            ("m0_ingested_input_check".into(), JsonValue::string("enforced_against_admitted_m0_inputs")),
            ("cell_gate_unchanged".into(), JsonValue::Bool(head_before == self.ledger.head(ContextId::CellGate))),
        ]));
        self.reply_ok("gate.run", self.latest_anchor_id.clone(), data, format!("gate run GATE-RB-01 -> {} (missing={}, failing={})", verdict.disposition.as_str(), verdict.missing_blocking.len(), verdict.failing_blocking.len()))
    }

    #[cfg(feature = "m0")]
    fn handle_gate_run_rb05(&self, args: &BTreeMap<String, JsonValue>) -> ServiceReply {
        use fpline_ratebase::gate_rb05::{ClosureCheckResult, RatebaseCapability, ReleaseWitness, attends, evaluate_gate_rb05, publishable};
        let head_before = self.ledger.head(ContextId::CellGate);
        let release_id = match crate::daemon::optional_str_arg(args, "release", "m0-candidate") { Ok(s) if !s.trim().is_empty() => s.trim().to_owned(), Ok(_) => return self.reply_refusal("gate.run", 201, "InvalidArg", "release must be non-empty.", ExitCode::Usage, vec![]), Err(m) => return self.reply_refusal("gate.run", 201, "InvalidArg", m, ExitCode::Usage, vec![]) };
        let records = self.replay_gate_records(None);
        let cut = match self.parse_rb_cut(args, &records) { Ok(v) => v, Err(r) => return r };
        let (_, reruns) = self.replay_owner_decisions_and_reruns_for_gate_eval(CanonicalGates::embedded(), None);
        let witnesses: Vec<ReleaseWitness> = records.into_iter().map(|r| {
            let plan = r.catalogue_plan_digest;
            ReleaseWitness { witness: self.ratebase_witness(r, &cut, &reruns), catalogue_plan_digest: plan }
        }).collect();
        let claimed: BTreeSet<RatebaseCapability> = RatebaseCapability::M0_CORE_CLAIMABLE.into_iter().collect();
        let forbidden: Vec<String> = match args.get("closure_forbidden") {
            None | Some(JsonValue::Null) => Vec::new(),
            Some(JsonValue::Array(a)) => {
                let mut items = Vec::with_capacity(a.len());
                for x in a {
                    let Some(s) = x.as_str() else { return self.reply_refusal("gate.run", 201, "InvalidClosureForbidden", "closure_forbidden entries must be strings.", ExitCode::Usage, vec![]); };
                    items.push(s.to_owned());
                }
                items
            }
            Some(_) => return self.reply_refusal("gate.run", 201, "InvalidClosureForbidden", "closure_forbidden must be a JSON string array.", ExitCode::Usage, vec![]),
        };
        let closure_passed_flag = match optional_bool_arg(args, "closure_passed", false) { Ok(v) => v, Err(m) => return self.reply_refusal("gate.run", 201, "InvalidFlag", m, ExitCode::Usage, vec![]) };
        let closure_count: usize = match args.get("closure_count") {
            None | Some(JsonValue::Null) => 0,
            Some(JsonValue::Number(s)) => match s.parse::<usize>() {
                Ok(n) => n,
                Err(_) => return self.reply_refusal("gate.run", 201, "InvalidClosureCount", "closure_count must be a non-negative integer.", ExitCode::Usage, vec![]),
            },
            Some(_) => return self.reply_refusal("gate.run", 201, "InvalidClosureCount", "closure_count must be a non-negative integer.", ExitCode::Usage, vec![]),
        };
        // An explicit adverse report can veto release. A positive assertion
        // can only agree with the operator's checked graph for this commit.
        let installed = self.ratebase_closures.get(&cut.commit);
        let (closure, closure_mode) = if !forbidden.is_empty() {
            (ClosureCheckResult::unverified(forbidden), "explicit_closure_witness")
        } else if let Some(measured) = installed.filter(|c| !c.passed) {
            (measured.clone(), "rejected_candidate_graph")
        } else if closure_count == 0 || !matches!(args.get("closure_passed"), Some(JsonValue::Bool(_))) {
            (ClosureCheckResult::unverified(vec![]), "deferred_to_tracker_ci_gate")
        } else if !closure_passed_flag {
            (ClosureCheckResult::unverified(vec!["negative_report".into()]), "explicit_closure_witness")
        } else if let Some(measured) = installed {
            if measured.closure_count_excluding_root == closure_count {
                (measured.clone(), "verified_candidate_graph")
            } else {
                (ClosureCheckResult::unverified(vec!["count_mismatch".into()]), "closure_count_mismatch")
            }
        } else {
            (ClosureCheckResult::unverified(vec![]), "missing_candidate_graph")
        };
        let rec = match evaluate_gate_rb05(&release_id, &cut, &witnesses, &claimed, closure, true) { Ok(v) => v, Err(e) => return self.reply_refusal("gate.run", 201, "GateRb05Error", &e.to_string(), ExitCode::DomainLaw, vec![]) };
        let caps: Vec<JsonValue> = RatebaseCapability::ALL.iter().map(|c| {
            let st = &rec.capabilities[c];
            JsonValue::Object(BTreeMap::from([("id".into(), JsonValue::string(st.id)), ("disposition".into(), JsonValue::string(st.disposition.as_str())), ("witness_count".into(), JsonValue::unsigned(st.witnesses.len() as u64)),]))
        }).collect();
        let head_after = self.ledger.head(ContextId::CellGate);
        let data = BTreeMap::from([
            ("gate_id".into(), JsonValue::string(rec.gate_id)),
            ("release_id".into(), JsonValue::string(&rec.release_id)),
            ("outcome".into(), JsonValue::string(rec.outcome.as_str())),
            ("attends".into(), JsonValue::Bool(attends(&rec))),
            ("publishable".into(), JsonValue::Bool(publishable(&rec, &claimed))),
            ("common_set_satisfied".into(), JsonValue::Bool(rec.common_set_satisfied)),
            ("data_01_plan_digest_matched".into(), JsonValue::Bool(rec.data_01_plan_digest_matched)),
            ("closure_check_mode".into(), JsonValue::string(closure_mode)),
            ("closure_graph_digest".into(), rec.closure_check.graph_digest().map_or(JsonValue::Null, |d| JsonValue::string(d.to_hex()))),
            ("closure_count".into(), JsonValue::unsigned(rec.closure_check.closure_count_excluding_root as u64)),
            ("closure_passed".into(), JsonValue::Bool(rec.closure_check.passed)),
            ("receipt_digest".into(), JsonValue::string(rec.receipt_digest.to_hex())),
            ("capabilities".into(), JsonValue::Array(caps)),
            ("cell_gate_unchanged".into(), JsonValue::Bool(head_before == head_after)),
        ]);
        self.reply_ok("gate.run", self.latest_anchor_id.clone(), data, format!("gate run GATE-RB-05 ({release_id}) -> {} (attends={}, publishable={})", rec.outcome.as_str(), attends(&rec), publishable(&rec, &claimed)))
    }

    fn replay_owner_decisions_and_reruns_for_gate_eval(&self, gates: &CanonicalGates, max_dec_seq: Option<u64>) -> (Vec<OwnerDecisionEvidence>, Vec<GateRerunInvalidation>) {
        let mut out = Vec::new();
        let mut reruns = Vec::new();
        for batch in self.ledger.batches_for(ContextId::CellDec) {
            if max_dec_seq.is_some_and(|m| batch.seq > m) { continue; }
            for delta in &batch.deltas {
                if delta.kind != "open.decision" { continue; }
                let Ok(JsonValue::Object(map)) = json::parse(&delta.payload) else {
                    continue;
                };
                let Some(open_id) = map.get("open_id").and_then(JsonValue::as_str) else { continue };
                let Some(odr_id) = map.get("odr_id").and_then(JsonValue::as_str) else { continue };
                let decided_at = map.get("decided_at").and_then(JsonValue::as_str).unwrap_or("2026-01-01");
                let decided_unix = parse_iso_timestamp_unix_secs(decided_at).unwrap_or(1_767_225_600);
                let expires_unix = map
                    .get("expires_at")
                    .and_then(JsonValue::as_str)
                    .and_then(|s| parse_iso_timestamp_unix_secs(s).ok());
                let scope = map.get("scope").and_then(JsonValue::as_str).unwrap_or("m0");
                let cell_gate_seq_at_decision = match map.get("cell_gate_seq_at_decision") {
                    Some(JsonValue::Number(s)) | Some(JsonValue::String(s)) => s.parse::<u64>().ok(),
                    _ => None,
                };
                if let Some(JsonValue::Array(arr)) = map.get("gates_rerun") {
                    for g in arr {
                        if let Some(raw_g) = g.as_str() {
                            let canonical = match raw_g.split_once('/') {
                                Some((ig, ist)) => format!("{}/{ist}", canonical_gate(gates, ig)),
                                None => canonical_gate(gates, raw_g).to_owned(),
                            };
                            reruns.push(GateRerunInvalidation {
                                odr_id: odr_id.to_owned(),
                                gate_or_stage: canonical,
                                cell_gate_seq_at_decision,
                                decided_at_unix: decided_unix,
                            });
                        }
                    }
                }
                out.push(OwnerDecisionEvidence {
                    open_id: open_id.to_owned(),
                    odr_id: odr_id.to_owned(),
                    approved_scope: scope.to_owned(),
                    decided_at_unix_secs: decided_unix,
                    expires_at_unix_secs: expires_unix,
                    superseded: false,
                    decision_digest: hash(delta.payload.as_slice()),
                });
            }
        }
        (out, reruns)
    }

    /// `fpline gate register` (CI principal only -> CAS + `CELL-GATE` `gtr_`, `BD-097`).
    pub(crate) fn handle_gate_register(&mut self, session: &VerifiedSession, args: &BTreeMap<String, JsonValue>, idem_key: Option<&str>) -> ServiceReply {
        if matches!(session.world, WorldId::Sim { .. }) {
            return self.reply_refusal_for(Some(session), Some("CELL-GATE"), "gate.register", 305, "WorldMismatch", "gate register is refused in gym/sim worlds.", ExitCode::Authorization, vec![]);
        }
        if let Err(e) = self.sessions.require_role(session, ServiceRoleCap::CiGateRunner) { return self.reply_auth_err("gate.register", &e); }
        let (_, scoped_key, req_digest) = match self.begin_keyed_write(
            session, Some("CELL-GATE"), "gate.register", "gate", "record_id", args, idem_key,
        ) {
            Ok(v) => v,
            Err(r) => return r,
        };

        let Some(raw_gate) = args.get("gate_id").and_then(JsonValue::as_str).filter(|s| !s.trim().is_empty()) else { return self.reply_refusal("gate.register", 201, "MissingGateId", "gate register requires --gate-id.", ExitCode::Usage, vec![]); };
        let gates = CanonicalGates::embedded();
        let Some(canon_gate) = gates.canonical_gate_id(raw_gate) else { return self.reply_refusal("gate.register", 201, "UnregisteredGate", &format!("Unregistered gate '{raw_gate}'."), ExitCode::DomainLaw, vec![]); };
        let stage = match crate::daemon::optional_str_arg(args, "stage", "M0") { Ok(s) if !s.is_empty() && s == s.trim() => s, Ok(_) => return self.reply_refusal("gate.register", 201, "InvalidStage", "stage must be non-empty without surrounding whitespace.", ExitCode::Usage, vec![]), Err(m) => return self.reply_refusal("gate.register", 201, "InvalidArgument", m, ExitCode::Usage, vec![]) };
        let Some(outcome) = args.get("outcome").and_then(JsonValue::as_str).map(str::to_ascii_uppercase) else {
            return self.reply_refusal_for(Some(session), Some("CELL-GATE"), "gate.register", 201, "MissingOutcome",
                "Supply the measured --outcome or record NOT-RUN with a reason.", ExitCode::Usage, vec![]);
        };
        if !matches!(outcome.as_str(), "PASS" | "FAIL" | "NOT-RUN" | "KILL-TRIGGERED") { return self.reply_refusal("gate.register", 201, "InvalidOutcome", "outcome must be PASS|FAIL|NOT-RUN|KILL-TRIGGERED.", ExitCode::Usage, vec![]); }
        // The profile is a stage selector, never a free-form subject.
        // Resolve it using the same registry the milestone evaluator reads.
        let admission = if canon_gate == "INT-AS-001" {
            let Ok(catalogue) = gates.build_stage_catalogue(None) else {
                return self.reply_refusal("gate.register", 500, "CatalogueError",
                    "Cannot resolve the profile admission catalogue.", ExitCode::FoundationIo, vec![]);
            };
            let Some(spec) = catalogue.show_stage(canon_gate, stage).filter(|s| s.admission_profile().is_some()) else {
                return self.reply_refusal("gate.register", 201, "InvalidStage",
                    "subject_selector_mismatch: use a registered INT-AS-001 profile stage from gate show.",
                    ExitCode::Usage, vec![]);
            };
            Some(spec.clone())
        } else { None };
        let default_kind = admission.as_ref().map_or("K", |s| s.claim_kind.as_str());
        let claim_kind = match crate::daemon::optional_str_arg(args, "claim_kind", default_kind) { Ok(s) => s, Err(m) => return self.reply_refusal("gate.register", 201, "InvalidArgument", m, ExitCode::Usage, vec![]) };
        if ClaimKind::parse(claim_kind).filter(|ck| ck.as_str() == claim_kind).is_none() { return self.reply_refusal("gate.register", 201, "InvalidClaimKind", "claim_kind must be exact canonical K|R|D|P|F (no surrounding whitespace).", ExitCode::Usage, vec![]); }
        let commit = match crate::daemon::optional_str_arg(args, "commit", "HEAD") { Ok(s) if !s.is_empty() && s == s.trim() => s, Ok(_) => return self.reply_refusal("gate.register", 201, "InvalidCommit", "commit must be non-empty without surrounding whitespace.", ExitCode::Usage, vec![]), Err(m) => return self.reply_refusal("gate.register", 201, "InvalidArgument", m, ExitCode::Usage, vec![]) };
        let build_profile = match crate::daemon::optional_str_arg(args, "profile", "m0") { Ok(s) if !s.is_empty() && s == s.trim() => s, Ok(_) => return self.reply_refusal("gate.register", 201, "InvalidProfile", "profile must be non-empty without surrounding whitespace.", ExitCode::Usage, vec![]), Err(m) => return self.reply_refusal("gate.register", 201, "InvalidArgument", m, ExitCode::Usage, vec![]) };
        let subject = match crate::daemon::optional_opt_str_arg(args, "subject") {
            Ok(Some(s)) => s,
            Ok(None) if canon_gate == "GATE-RB-01" && args.contains_key("expected_digest") => "M0".into(),
            Ok(None) => format!("subject:{canon_gate}/{stage}"),
            Err(m) => return self.reply_refusal("gate.register", 201, "InvalidArgument", m, ExitCode::Usage, vec![]),
        };
        let default_scope = admission.as_ref().map_or("m0", |s| s.required_scope.as_str());
        let scope = match crate::daemon::optional_str_arg(args, "scope", default_scope) { Ok(s) => s, Err(m) => return self.reply_refusal("gate.register", 201, "InvalidArgument", m, ExitCode::Usage, vec![]) };
        if let Some(spec) = &admission
            && (spec.admission_profile() != Some(build_profile) || spec.required_subject != subject
                || spec.required_scope != scope || spec.claim_kind.as_str() != claim_kind)
        {
            return self.reply_refusal("gate.register", 201, "InvalidProfile",
                &format!("subject_selector_mismatch: {stage} requires --profile {}, subject {}, scope {} and claim {}.",
                    spec.admission_profile().unwrap_or_default(), spec.required_subject, spec.required_scope, default_kind),
                ExitCode::Usage, vec![]);
        }
        let reason = match crate::daemon::optional_str_arg(args, "reason", "") { Ok(s) => s, Err(m) => return self.reply_refusal("gate.register", 201, "InvalidArgument", m, ExitCode::Usage, vec![]) };
        if outcome == "NOT-RUN" && reason.trim().is_empty() {
            return self.reply_refusal("gate.register", 201, "InvalidArgument",
                "Record why the measurement did not run with --reason.", ExitCode::Usage, vec![]);
        }
        let log_digest = match parse_opt_nonzero_digest_arg(args, "log_digest") {
            Ok(d) => d,
            Err(_) => return self.reply_refusal("gate.register", 201, "InvalidLogDigest", "log_digest must be a non-zero 64-hex BLAKE3 digest.", ExitCode::Usage, vec![]),
        };
        let measured_denominators = match args.get("measured_denominators") {
            None | Some(JsonValue::Null) => u64::from(outcome != "NOT-RUN"),
            Some(JsonValue::Number(s)) | Some(JsonValue::String(s)) => match s.trim().parse::<u64>() {
                Ok(n) => n,
                Err(_) => return self.reply_refusal("gate.register", 201, "InvalidMeasuredDenominators", "measured_denominators must be a non-negative integer.", ExitCode::Usage, vec![]),
            },
            Some(_) => return self.reply_refusal("gate.register", 201, "InvalidMeasuredDenominators", "measured_denominators must be a non-negative integer.", ExitCode::Usage, vec![]),
        };
        let trace_digest = match parse_opt_nonzero_digest_arg(args, "trace_digest") {
            Ok(d) => d,
            Err(_) => return self.reply_refusal("gate.register", 201, "InvalidTraceDigest", "trace_digest must be a non-zero 64-hex BLAKE3 digest.", ExitCode::Usage, vec![]),
        };
        if admission.is_some() && (log_digest.is_none() || trace_digest.is_none()
            || (outcome == "PASS" && (measured_denominators == 0
                || matches!(args.get("measured_denominators"), None | Some(JsonValue::Null)))))
        {
            return self.reply_refusal_for(Some(session), Some("CELL-GATE"), "gate.register",
                515, "GeneratedOnlyEvidence",
                "Supply the profile run's --log-digest and --trace-digest and a positive --measured-denominators for PASS.",
                ExitCode::Verification, vec![]);
        }
        let now_unix = wall_clock_seconds().unwrap_or(1_751_328_000);
        let anchor_opt = match crate::daemon::optional_opt_str_arg(args, "anchor") { Ok(Some(s)) if s.trim().is_empty() => return self.reply_refusal("gate.register", 201, "InvalidAnchor", "anchor must be non-empty.", ExitCode::Usage, vec![]), Ok(o) => o, Err(m) => return self.reply_refusal("gate.register", 201, "InvalidAnchor", m, ExitCode::Usage, vec![]) };
        let (anchor_id, anchor_digest) = if let Some(explicit) = anchor_opt.as_deref().map(str::trim) {
            let Some(anc) = self.anchor_at(explicit) else { return self.reply_refusal("gate.register", 201, "UnknownAnchor", &format!("Unknown anchor '{explicit}'."), ExitCode::DomainLaw, vec![]); };
            (explicit.to_owned(), anc.digest())
        } else {
            let aid = self.latest_anchor_id.clone().unwrap_or_else(|| "anc_0000000000000000".into());
            let dig = self.anchor_at(&aid).map(|a| a.digest()).unwrap_or_else(|| hash(aid.as_bytes()));
            (aid, dig)
        };

        let mut idh = Hasher::new();
        // A reviewed retirement can free a scoped key while a lead decision
        // still cites its old record. A replacement in the new generation must
        // never inherit that decision. Retries return their stored id above.
        idh.update(b"fpline.gtr.v3\0");
        idh.update(req_digest.as_bytes());
        idh.update(self.ledger.active_segment_name(ContextId::CellGate).as_bytes());
        idh.update(b"\0");
        idh.update(scoped_key.as_bytes());
        let record_id = format!("gtr_{}", &idh.finalize().to_hex()[..16]);

        let cited_prereqs: Vec<JsonValue> = match args.get("cited_prerequisites") {
            None | Some(JsonValue::Null) => Vec::new(),
            Some(JsonValue::Array(arr)) => {
                let mut out = Vec::with_capacity(arr.len());
                for v in arr {
                    let Some(s) = v.as_str() else { return self.reply_refusal("gate.register", 201, "InvalidPrerequisites", "cited_prerequisites entries must be strings.", ExitCode::Usage, vec![]); };
                    out.push(JsonValue::string(s));
                }
                out
            }
            Some(JsonValue::String(s)) => s.split(',').map(str::trim).filter(|t| !t.is_empty()).map(JsonValue::string).collect(),
            Some(_) => return self.reply_refusal("gate.register", 201, "InvalidPrerequisites", "cited_prerequisites must be a string or string array.", ExitCode::Usage, vec![]),
        };
        let input_digests_val: Vec<JsonValue> = match parse_digest_list_arg(args, "input_digests") {
            Ok(ds) => ds.into_iter().map(|d| JsonValue::string(d.to_hex())).collect(),
            Err(m) => return self.reply_refusal("gate.register", 201, "InvalidInputDigests", m, ExitCode::Usage, vec![]),
        };
        let witness_cohort_val = match parse_cohort_digest_arg(args) {
            Ok(Some(d)) => JsonValue::string(d.to_hex()),
            Ok(None) if canon_gate == "GATE-RB-01" => JsonValue::string(self.stack_lock_digest.to_hex()),
            Ok(None) => JsonValue::Null,
            Err(m) => return self.reply_refusal("gate.register", 201, "InvalidCohortDigest", m, ExitCode::Usage, vec![]),
        };
        let witness_reg_val = match parse_opt_nonzero_digest_arg(args, "registry_digest") {
            Ok(Some(d)) => JsonValue::string(d.to_hex()),
            Ok(None) => JsonValue::Null,
            Err(_) => return self.reply_refusal("gate.register", 201, "InvalidRegistryDigest", "registry_digest must be a non-zero 64-hex BLAKE3 digest.", ExitCode::Usage, vec![]),
        };
        let plan_dig_val = match parse_opt_nonzero_digest_arg(args, "catalogue_plan_digest") {
            Ok(Some(d)) => JsonValue::string(d.to_hex()),
            Ok(None) => JsonValue::Null,
            Err(_) => return self.reply_refusal("gate.register", 201, "InvalidCataloguePlanDigest", "catalogue_plan_digest must be a non-zero 64-hex BLAKE3 digest.", ExitCode::Usage, vec![]),
        };
        let mut payload_map = BTreeMap::from([
            ("record_id".into(), JsonValue::string(&record_id)),
            ("gate_id".into(), JsonValue::string(canon_gate)),
            ("stage".into(), JsonValue::string(stage)),
            ("commit".into(), JsonValue::string(commit)),
            ("build_profile".into(), JsonValue::string(build_profile)),
            ("subject".into(), JsonValue::string(&subject)),
            ("scope".into(), JsonValue::string(scope)),
            ("claim_kind".into(), JsonValue::string(claim_kind)),
            ("outcome".into(), JsonValue::string(&outcome)),
            ("reason".into(), JsonValue::string(reason)),
            ("measured_denominators".into(), JsonValue::unsigned(measured_denominators)),
            ("recorded_at_unix".into(), JsonValue::Number(now_unix.to_string())),
            ("anchor_id".into(), JsonValue::string(&anchor_id)),
            ("anchor_digest".into(), JsonValue::string(anchor_digest.to_hex())),
            ("cited_prerequisites".into(), JsonValue::Array(cited_prereqs)),
            ("input_digests".into(), JsonValue::Array(input_digests_val)),
            ("filing_cohort_digest".into(), witness_cohort_val),
            ("registry_digest".into(), witness_reg_val),
            ("catalogue_plan_digest".into(), plan_dig_val),
        ]);
        if let Some(raw) = args.get("testlog") {
            if !requires_review_pair(canon_gate, stage, &outcome) {
                return self.reply_refusal("gate.register", 201, "InvalidArgument",
                    "This review log requires KA-RB-01/M0 PASS.", ExitCode::Usage, vec![]);
            }
            payload_map.insert("testlog".into(), raw.clone());
        }
        let rb_pass = canon_gate == "GATE-RB-01" && outcome == "PASS" && claim_kind == "K";
        if requires_review_pair(canon_gate, stage, &outcome) || rb_pass || args.contains_key("expected_digest") {
            let reject = |why: &str| {
                let (code, title) = if why.starts_with("log_invalid:") {
                    (504, "PackDigestMismatch")
                } else {
                    (515, "GeneratedOnlyEvidence")
                };
                let earlier = self.replay_gate_records(None).into_iter().rev().find(|r|
                    r.gate_id == canon_gate && r.stage == stage && r.subject == subject && r.scope == scope
                    && r.build_profile == build_profile && r.outcome_str == "PASS" && r.log_valid)
                    .map(|r| format!(" Earlier PASS {} at input cut {} (CELL-GATE sequence {}).", r.record_id, r.anchor_id, r.seq))
                    .unwrap_or_default();
                self.reply_refusal_for(Some(session), Some("CELL-GATE"), "gate.register", code, title,
                    &format!("{why} Inspect gate show {canon_gate} and retry with the original measurements at input cut {anchor_id}.{earlier}"),
                    ExitCode::Verification, vec![])
            };
            if anchor_opt.is_none() {
                return reject("Supply an explicit --anchor shared by all measured children.");
            }
            if canon_gate == "GATE-RB-01" {
                if !args.contains_key("expected_digest") {
                    return reject("Run gate run GATE-RB-01 at this cut and pin --expected-digest to its verdict_digest.");
                }
                if !matches!(payload_map.get("cited_prerequisites"), Some(JsonValue::Array(v)) if v.is_empty()) {
                    return reject("The composite derives its own child witnesses. Omit --cited-prerequisites.");
                }
                payload_map.insert("decision_seq".into(), JsonValue::unsigned(self.ledger.head(ContextId::CellDec).seq));
                payload_map.insert("testlog_host".into(), JsonValue::string(format!(
                    "{}-{}", std::env::consts::OS, std::env::consts::ARCH)));
                if !args.contains_key("registry_digest") {
                    payload_map.insert("registry_digest".into(), JsonValue::string(gates.digest().to_hex()));
                }
            }
            if args.keys().any(|k| !(canon_gate == "GATE-RB-01" && matches!(k.as_str(), "cohort_digest" | "filing_cohort_digest")) && !matches!(k.as_str(),
                "gate_id" | "stage" | "commit" | "profile" | "subject" | "scope" | "claim_kind" | "outcome"
                | "reason" | "measured_denominators" | "log_digest" | "trace_digest" | "anchor"
                | "cited_prerequisites" | "input_digests" | "registry_digest" | "expected_digest" | "testlog"))
            {
                return reject("Unsupported measurement operand. Use the pinned review or composite inputs.");
            }
            let (_, reruns) = self.replay_owner_decisions_and_reruns_for_gate_eval(gates, None);
            let measurement = match self.measure_gate(&payload_map, &self.replay_gate_records(None), &reruns) {
                Ok(m) => m,
                Err(why) if canon_gate == "GATE-RB-01" && why.starts_with("A selected witness was invalidated") => {
                    return self.reply_refusal_for(Some(session), Some("CELL-GATE"), "gate.register",
                        561, "StaleAnchor", why, ExitCode::Conflict, vec![]);
                }
                Err(reason) => return reject(reason),
            };
            for (key, value) in measurement {
                let requested = if key == "verdict_digest" { "expected_digest" } else { key.as_str() };
                if args.get(requested).is_some_and(|arg| arg != &value) {
                    return self.reply_refusal_for(Some(session), Some("CELL-GATE"), "gate.register",
                        614, "ReplayMismatch", &format!("{requested} differs from the measured value at {anchor_id}. Recheck the pinned inputs and rerun the producer."),
                        ExitCode::Authorization, vec![]);
                }
                payload_map.insert(key, value);
            }
        } else {
            // Older CI receipts carry opaque pins. Keep their wire format,
            // but never present those pins as a validated producer log.
            let log = log_digest.unwrap_or_else(|| hash(format!(
                "fpline.testlog.v1:{canon_gate}:{stage}:{commit}:{outcome}").as_bytes()));
            let trace = trace_digest.unwrap_or_else(|| hash(format!(
                "fpline.trace.v1:{canon_gate}:{stage}:{log}").as_bytes()));
            payload_map.insert("log_digest".into(), JsonValue::string(log.to_hex()));
            payload_map.insert("trace_digest".into(), JsonValue::string(trace.to_hex()));
        }
        let measured = payload_map.get("verdict_digest").cloned();
        let ratebase = payload_map.get("ratebase").cloned();
        let evidence = if ratebase.is_some() { "ratebase_testlog" } else { log_evidence(canon_gate, measured.is_some()) };
        let mut summary = BTreeMap::from([
            ("record_id".into(), JsonValue::string(&record_id)),
            ("gate_id".into(), JsonValue::string(canon_gate)),
            ("stage".into(), JsonValue::string(stage)),
            ("outcome".into(), JsonValue::string(&outcome)),
        ]);
        if let Some(digest) = measured { summary.insert("verdict_digest".into(), digest); }
        if let Some(children) = payload_map.get("children") {
            summary.insert("composite".into(), JsonValue::Bool(true));
            summary.insert("children".into(), children.clone());
        }
        let mut stop_action = None;
        if let Some(JsonValue::Object(request)) = ratebase.as_ref().and_then(|v| v.get("stop_request")) {
            let mut stop = request.clone();
            stop.insert("record_id".into(), JsonValue::string(&record_id));
            summary.insert("stop_request".into(), JsonValue::Object(stop));
            // CI may raise the obligation. Only an interactive lead may act.
            // A wait action has no executable arguments under FMT-ENV-1.
            let action = fpline_envelope::Action::wait(
                fpline_envelope::Disposition::AwaitOutcome, "OB-M0-STOP",
                format!("Lead stop required for {record_id}. Inspect stop_request and cite this record in gate decision register."),
            );
            let Ok(action) = action else {
                return self.reply_refusal("gate.register", 500, "InvalidAction",
                    "Cannot encode a stop request.", ExitCode::FoundationIo, vec![]);
            };
            stop_action = Some(action);
        }
        let outcome_summary = json::encode_object(&summary)
            .map(|b| String::from_utf8_lossy(&b).into_owned())
            .unwrap_or_default();
        let (cas_root, cell_seq, anc) = match self.commit_keyed_cell_batch(session, "gate.register", ContextId::CellGate, "batch-gate", "gate.record", "ci_gate_runner", format!("{canon_gate}/{stage}"), payload_map, scoped_key, req_digest, record_id.clone(), |_, _| outcome_summary, fpline_time::TimeSource::DeviceRtc, now_unix) {
            Ok(v) => v,
            Err(r) => return r,
        };
        let new_anchor = Some(anc);
        let stop_state = self.compute_stop_obligation();

        let mut data = summary;
        data.insert("already_prepared".into(), JsonValue::Bool(false));
        if let Some(detail) = ratebase { data.insert("ratebase".into(), detail); }
        data.insert("cell_gate_seq".into(), JsonValue::unsigned(cell_seq));
        data.insert("cas_root".into(), JsonValue::string(cas_root.to_hex()));
        data.insert("log_evidence".into(), JsonValue::string(evidence));
        data.insert("ob_m0_stop_open".into(), JsonValue::Bool(stop_state.open));
        data.insert("delivery_stopped".into(), JsonValue::Bool(stop_state.delivery_stopped));
        data.insert("ka_rb_01_fix_cycle".into(), JsonValue::unsigned(stop_state.ka_rb_01_fix_cycle));
        let mut reply = self.reply_ok("gate.register", new_anchor, data, format!(
            "registered {record_id} ({canon_gate}/{stage} = {outcome}, ob_m0_stop_open={})", stop_state.open));
        if let Some(action) = stop_action {
            match reply.envelope.with_actions(vec![action]) {
                Ok(envelope) => reply.envelope = envelope,
                Err(_) => return self.reply_refusal("gate.register", 505, "Indeterminate",
                    "Stop recorded. Replay the same key to retrieve the obligation.", ExitCode::Indeterminate, vec![record_id]),
            }
        }
        reply
    }

    /// `fpline gate decision register` (`BD-310`: lead-only interactive human stop/resume/continue in `CELL-DEC`).
    pub(crate) fn handle_gate_decision_register(&mut self, session: &VerifiedSession, args: &BTreeMap<String, JsonValue>, idem_key: Option<&str>) -> ServiceReply {
        if matches!(session.world, WorldId::Sim { .. }) {
            return self.reply_refusal_for(Some(session), Some("CELL-DEC"), "gate.decision.register", 305, "WorldMismatch", "gate decision register is refused in gym/sim worlds.", ExitCode::Authorization, vec![]);
        }
        if let Err(e) = self.sessions.require_interactive_human(session) { return self.reply_auth_err("gate.decision.register", &e); }
        if let Err(e) = self.sessions.require_role(session, ServiceRoleCap::LeadDecision) { return self.reply_auth_err("gate.decision.register", &e); }
        let (canonical_key, scoped_key, req_digest) = match self.begin_keyed_write(
            session, Some("CELL-DEC"), "gate.decision.register", "dec", "decision_id", args, idem_key,
        ) {
            Ok(v) => v,
            Err(r) => return r,
        };

        let decision = args.get("decision").and_then(JsonValue::as_str).unwrap_or("").trim().to_ascii_lowercase();
        if !matches!(decision.as_str(), "stop" | "resume" | "continue") { return self.reply_refusal("gate.decision.register", 201, "InvalidDecision", "decision must be stop|resume|continue.", ExitCode::Usage, vec![]); }
        let Some(cite_gtr) = args.get("cite").and_then(JsonValue::as_str).filter(|s| s.starts_with("gtr_")) else { return self.reply_refusal("gate.decision.register", 201, "MissingCitation", "gate decision register requires --cite <gtr_...>.", ExitCode::Usage, vec![]); };
        let Some(reason) = args.get("reason").and_then(JsonValue::as_str).filter(|s| !s.trim().is_empty()) else { return self.reply_refusal("gate.decision.register", 201, "MissingReason", "gate decision register requires non-empty --reason.", ExitCode::Usage, vec![]); };
        let lifts_stop = match optional_bool_arg(args, "lift_stop", false) { Ok(v) => v, Err(m) => return self.reply_refusal("gate.decision.register", 201, "InvalidLiftStop", m, ExitCode::Usage, vec![]) };
        let mut gtrs = self.replay_gate_records(None);
        let gates = CanonicalGates::embedded();
        let (_, reruns) = self.replay_owner_decisions_and_reruns_for_gate_eval(gates, None);
        self.refresh_measurements(&mut gtrs, &reruns);
        let Some(cited) = gtrs.iter().find(|r| r.record_id == cite_gtr) else { return self.reply_refusal("gate.decision.register", 201, "UnknownGateRecord", &format!("Cited gate record '{cite_gtr}' not found in CELL-GATE."), ExitCode::DomainLaw, vec![]); };
        if (decision == "resume" && lifts_stop) || decision == "continue" {
            if !has_unbroken_newer_pass(&gtrs, cited, gates, &reruns) { return self.reply_refusal("gate.decision.register", 206, "StopCannotLiftWithoutNewerPass", "BD-310: resuming/continuing past a hard stop requires an unbroken newer same-scope eligible PASS of the failing gate.", ExitCode::DomainLaw, vec![]); }
        }

        let stop_before = self.compute_stop_obligation();
        let now_unix = wall_clock_seconds().unwrap_or(1_751_328_000);
        let mut dh = Hasher::new();
        dh.update(b"fpline.dec.v1\0");
        dh.update(decision.as_bytes());
        dh.update(b":");
        dh.update(cite_gtr.as_bytes());
        dh.update(b":");
        dh.update(canonical_key.as_bytes());
        let decision_id = format!("dec_{}", &dh.finalize().to_hex()[..16]);

        let outcome_summary = json::encode(&JsonValue::Object(BTreeMap::from([
            ("decision_id".into(), JsonValue::string(&decision_id)),
            ("decision".into(), JsonValue::string(&decision)),
            ("gate_id".into(), JsonValue::string(&cited.gate_id)),
            ("cited_record_id".into(), JsonValue::string(cite_gtr)),
            ("lifts_stop".into(), JsonValue::Bool(lifts_stop)),
        ])))
        .map(|b| String::from_utf8_lossy(&b).into_owned())
        .unwrap_or_default();

        let pure_dec = BTreeMap::from([
            ("decision_id".into(), JsonValue::string(&decision_id)),
            ("decision".into(), JsonValue::string(&decision)),
            ("gate_id".into(), JsonValue::string(&cited.gate_id)),
            ("cited_record_id".into(), JsonValue::string(cite_gtr)),
            ("reason".into(), JsonValue::string(reason)),
            ("lifts_stop".into(), JsonValue::Bool(lifts_stop)),
            ("fix_cycle".into(), JsonValue::unsigned(stop_before.ka_rb_01_fix_cycle)),
            ("recorded_at_unix".into(), JsonValue::Number(now_unix.to_string())),
            ("principal".into(), JsonValue::string(&session.principal_id)),
        ]);
        let (_, cell_seq, anc) = match self.commit_keyed_cell_batch(session, "gate.decision.register", ContextId::CellDec, "batch-dec", "gate.decision", "lead_decision", cited.gate_id.clone(), pure_dec, scoped_key, req_digest, decision_id.clone(), |_, _| outcome_summary, fpline_time::TimeSource::DeviceRtc, now_unix) { Ok(v) => v, Err(r) => return r };
        let new_anchor = Some(anc);
        let stop_after = self.compute_stop_obligation();

        let mut data = BTreeMap::new();
        data.insert("already_prepared".into(), JsonValue::Bool(false));
        data.insert("decision_id".into(), JsonValue::string(&decision_id));
        data.insert("decision".into(), JsonValue::string(&decision));
        data.insert("gate_id".into(), JsonValue::string(&cited.gate_id));
        data.insert("cited_record_id".into(), JsonValue::string(cite_gtr));
        data.insert("cell_dec_seq".into(), JsonValue::unsigned(cell_seq));
        data.insert("ob_m0_stop_open".into(), JsonValue::Bool(stop_after.open));
        data.insert("delivery_stopped".into(), JsonValue::Bool(stop_after.delivery_stopped));
        data.insert("ka_rb_01_fix_cycle".into(), JsonValue::unsigned(stop_after.ka_rb_01_fix_cycle));
        self.reply_ok("gate.decision.register", new_anchor, data, format!("recorded {decision_id} ({decision} citing {cite_gtr}, ob_m0_stop_open={})", stop_after.open),)
    }

    #[cfg(feature = "m0")]
    fn replay_sys_slots(&self) -> Result<fpline_ratebase::sys_slot::SysSlotTable, String> {
        self.replay_sys_slots_at(self.ledger.head(ContextId::CellDec))
    }

    #[cfg(feature = "m0")]
    pub(crate) fn replay_sys_slots_at(&self, cut: fpline_ledger::ContextHead)
        -> Result<fpline_ratebase::sys_slot::SysSlotTable, String> {
        let mut table = fpline_ratebase::sys_slot::SysSlotTable::new();
        let mut seen = fpline_ledger::ContextHead::GENESIS;
        for batch in self.ledger.batches_for(ContextId::CellDec).iter().take_while(|b| b.seq <= cut.seq) {
            if batch.context != ContextId::CellDec || batch.prev_hash != seen.digest
                || seen.seq.checked_add(1) != Some(batch.seq) {
                return Err("noncontiguous SYS slot history".into());
            }
            seen = fpline_ledger::ContextHead { seq: batch.seq, digest: batch.digest() };
            for delta in &batch.deltas {
                if delta.kind != "sys.slot" { continue; }
                let JsonValue::Object(map) = json::parse(&delta.payload).map_err(|_| format!("corrupt sys.slot JSON at CELL-DEC seq {}", batch.seq))? else {
                    return Err(format!("non-object sys.slot delta at CELL-DEC seq {}", batch.seq));
                };
                let rec = decode_sys_slot_map(&map, "").map_err(|e| format!("invalid sys.slot at CELL-DEC seq {}: {e}", batch.seq))?;
                let committed_id = map.get("record_id").and_then(JsonValue::as_str);
                let committed_dig = map.get("digest").and_then(JsonValue::as_str);
                let reg = table.register(rec).map_err(|e| format!("sys.slot replay law error at CELL-DEC seq {}: {}", batch.seq, sys_slot_err_detail(&e).2))?;
                if committed_id != Some(reg.record_id.as_str()) || committed_dig != Some(reg.digest.to_hex().as_str()) {
                    return Err(format!("sys.slot digest/id mismatch at CELL-DEC seq {}", batch.seq));
                }
            }
        }
        if seen != cut { return Err("unavailable SYS slot cut".into()); }
        Ok(table)
    }

    #[cfg(feature = "m0")]
    pub(crate) fn handle_survey_slot_register(&mut self, session: &VerifiedSession, args: &BTreeMap<String, JsonValue>, idem_key: Option<&str>) -> ServiceReply {
        if matches!(session.world, WorldId::Sim { .. }) || self.mode == fpline_envelope::Mode::Gym {
            return self.reply_refusal_for(Some(session), Some("CELL-DEC"), "survey.slot.register", 305, "WorldMismatch", "survey slot register is refused in Gym mode (D-14 S, L; G->305).", ExitCode::Authorization, vec![]);
        }
        if let Err(e) = self.sessions.require_role(session, ServiceRoleCap::Owner) { return self.reply_auth_err("survey.slot.register", &e); }
        let (_canon_key, scoped_key, req_digest) = match self.begin_keyed_write(session, Some("CELL-DEC"), "survey.slot.register", "sys", "status_ref", args, idem_key) { Ok(v) => v, Err(r) => return r };
        let default_anchor = self.latest_anchor_id.clone().unwrap_or_else(|| "anc_0000000000000000".into());
        let rec = match decode_sys_slot_map(args, &default_anchor) { Ok(r) => r, Err(m) => return self.reply_refusal("survey.slot.register", 201, "InvalidSlotRecord", m, ExitCode::Usage, vec![]) };
        if self.anchor_at(&rec.cut_anchor_id).is_none() { return self.reply_refusal("survey.slot.register", 561, "StaleAnchor", &format!("Unknown or retired cut anchor '{}'.", rec.cut_anchor_id), ExitCode::Conflict, vec![]); }
        let mut table = match self.replay_sys_slots() { Ok(t) => t, Err(m) => return self.reply_refusal_for(Some(session), Some("CELL-DEC"), "survey.slot.register", 542, "LedgerCorrupt", &m, ExitCode::Degraded, vec![]) };
        let registered = match table.register(rec) { Ok(r) => r, Err(e) => { let (t, ex, m) = sys_slot_err_detail(&e); return self.reply_refusal_for(Some(session), Some("CELL-DEC"), "survey.slot.register", e.refusal_code(), t, &m, ex, vec![]); } };
        let pub_sum = match registered.public_render(&self.lane_secret) { Ok(p) => p, Err(e) => return self.reply_refusal_for(Some(session), Some("CELL-DEC"), "survey.slot.register", 542, "BlindingFailed", &sys_slot_err_detail(&e).2, ExitCode::Degraded, vec![]) };
        let pure_map = encode_sys_slot_map(&registered);
        let pub_obj = JsonValue::Object(BTreeMap::from([("record_id".into(), JsonValue::string(&pub_sum.record_id)), ("slot".into(), pub_sum.slot.map_or(JsonValue::Null, |s| JsonValue::string(s.as_str()))), ("version".into(), JsonValue::unsigned(u64::from(pub_sum.version))), ("state".into(), JsonValue::string(pub_sum.state.as_str())), ("decision_class".into(), JsonValue::string(&pub_sum.decision_class)), ("attached_opens".into(), JsonValue::Array(pub_sum.attached_opens.iter().map(JsonValue::string).collect())), ("cut_anchor_id".into(), JsonValue::string(&pub_sum.cut_anchor_id)), ("public_digest".into(), JsonValue::string(pub_sum.public_digest.to_hex()))]));
        let mut data = BTreeMap::from([("already_prepared".into(), JsonValue::Bool(false)), ("record_id".into(), JsonValue::string(&registered.record_id)), ("public_record_id".into(), JsonValue::string(&pub_sum.record_id)), ("public_digest".into(), JsonValue::string(pub_sum.public_digest.to_hex())), ("public_summary".into(), pub_obj), ("slot".into(), registered.slot.map_or(JsonValue::Null, |s| JsonValue::string(s.as_str()))), ("version".into(), JsonValue::unsigned(u64::from(registered.version))), ("state".into(), JsonValue::string(registered.state.as_str())), ("cut_anchor_id".into(), JsonValue::string(&registered.cut_anchor_id)), ("digest".into(), JsonValue::string(registered.digest.to_hex()))]);
        let now_unix = wall_clock_seconds().unwrap_or(1_751_328_000);
        let outcome_base = data.clone();
        let (cas_root, cell_seq, anchor) = match self.commit_keyed_cell_batch(session, "survey.slot.register", ContextId::CellDec, "batch-dec", "sys.slot", "owner_decision", registered.record_id.clone(), pure_map, scoped_key, req_digest, registered.record_id.clone(), move |cr, seq| {
            let mut m = outcome_base;
            m.insert("cas_root".into(), JsonValue::string(cr.to_hex()));
            m.insert("cell_dec_seq".into(), JsonValue::unsigned(seq));
            json::encode(&JsonValue::Object(m)).map(|b| String::from_utf8_lossy(&b).into_owned()).unwrap_or_default()
        }, fpline_time::TimeSource::DeviceRtc, now_unix) {
            Ok(v) => v,
            Err(r) => return r,
        };
        data.insert("cas_root".into(), JsonValue::string(cas_root.to_hex()));
        data.insert("cell_dec_seq".into(), JsonValue::unsigned(cell_seq));
        self.reply_ok("survey.slot.register", Some(anchor), data, format!("registered {} v{} ({})", registered.record_id, registered.version, registered.state.as_str()))
    }

    #[cfg(feature = "m0")]
    fn handle_gate_run_sys01(&self, session: &VerifiedSession, args: &BTreeMap<String, JsonValue>) -> ServiceReply {
        use fpline_ratebase::sys_slot::{GateSys01CoverageInput, evaluate_gate_sys01_m0_coverage};
        if let Err(e) = self.sessions.require_role(session, ServiceRoleCap::OperatorRead) { return self.reply_auth_err("gate.run", &e); }
        let head_before = self.ledger.head(ContextId::CellGate);
        let req_s = |k: &str| args.get(k).and_then(JsonValue::as_str).map(str::trim).filter(|s| !s.is_empty()).map(ToOwned::to_owned);
        let (Some(slot_key), Some(bound_slot_record_id)) = (req_s("slot_key"), req_s("bound_slot_record_id")) else { return self.reply_refusal("gate.run", 201, "InvalidArg", "GATE-SYS-01 requires slot_key and bound_slot_record_id.", ExitCode::Usage, vec![]); };
        let (Ok(bound_slot_version), Ok(observed_min_quarter_bps), Ok(b7_reference_min_bps)) = (parse_u32_field(args, "bound_slot_version"), parse_u32_field(args, "observed_min_quarter_bps"), parse_u32_field(args, "b7_reference_min_bps")) else { return self.reply_refusal("gate.run", 201, "InvalidArg", "GATE-SYS-01 requires u32 bound_slot_version, observed_min_quarter_bps, and b7_reference_min_bps.", ExitCode::Usage, vec![]); };
        let includes_bd059_witness = match optional_bool_arg(args, "includes_bd059_witness", false) { Ok(b) => b, Err(m) => return self.reply_refusal("gate.run", 201, "InvalidArg", m, ExitCode::Usage, vec![]) };
        let cut_anchor_id = match opt_alias_str(args, "cut_anchor_id", "anchor") { Ok(Some(v)) if !v.trim().is_empty() => v.trim().to_owned(), Ok(_) => self.latest_anchor_id.clone().unwrap_or_else(|| "anc_0000000000000000".into()), Err(m) => return self.reply_refusal("gate.run", 201, "InvalidArg", m, ExitCode::Usage, vec![]) };
        if self.anchor_at(&cut_anchor_id).is_none() { return self.reply_refusal("gate.run", 561, "StaleAnchor", &format!("Unknown or retired cut anchor '{cut_anchor_id}'."), ExitCode::Conflict, vec![]); }
        let candidate_commit = match opt_alias_str(args, "candidate_commit", "commit") { Ok(Some(v)) => v.trim().to_owned(), Ok(None) => "HEAD".into(), Err(m) => return self.reply_refusal("gate.run", 201, "InvalidArg", m, ExitCode::Usage, vec![]) };
        let bd059_bcv_id = match opt_alias_str(args, "bd059_bcv_id", "bcv_id") { Ok(v) => v.unwrap_or_default().trim().to_owned(), Err(m) => return self.reply_refusal("gate.run", 201, "InvalidArg", m, ExitCode::Usage, vec![]) };
        let witness_digest = match args.get("witness_digest") { None | Some(JsonValue::Null) => Digest::from_bytes([0u8; 32]), Some(JsonValue::String(s)) if s.trim().is_empty() => Digest::from_bytes([0u8; 32]), Some(JsonValue::String(s)) => match Digest::parse_hex(s.trim()) { Ok(d) => d, Err(_) => return self.reply_refusal("gate.run", 201, "InvalidArg", "witness_digest must be a 64-hex BLAKE3 string.", ExitCode::Usage, vec![]) }, Some(_) => return self.reply_refusal("gate.run", 201, "InvalidArg", "witness_digest must be a string.", ExitCode::Usage, vec![]) };
        let table = match self.replay_sys_slots() { Ok(t) => t, Err(m) => return self.reply_refusal("gate.run", 542, "LedgerCorrupt", &m, ExitCode::Degraded, vec![]) };
        let input = GateSys01CoverageInput { cut_anchor_id, candidate_commit, slot_key, bound_slot_record_id, bound_slot_version, bd059_bcv_id, observed_min_quarter_bps, b7_reference_min_bps, includes_bd059_witness, witness_digest };
        let v = match evaluate_gate_sys01_m0_coverage(&table, &input) { Ok(v) => v, Err(e) => { let (t, ex, m) = sys_slot_err_detail(&e); return self.reply_refusal("gate.run", e.refusal_code(), t, &m, ex, vec![]); } };
        let data = BTreeMap::from([("stage".into(), JsonValue::string(v.stage)), ("slot_key".into(), JsonValue::string(&v.slot_key)), ("bound_slot_record_id".into(), JsonValue::string(&v.bound_slot_record_id)), ("bound_slot_version".into(), JsonValue::unsigned(u64::from(v.bound_slot_version))), ("cut_anchor_id".into(), JsonValue::string(&v.cut_anchor_id)), ("discrepancy_bps".into(), JsonValue::unsigned(u64::from(v.discrepancy_bps))), ("requires_supersession".into(), JsonValue::Bool(v.requires_supersession)), ("passed".into(), JsonValue::Bool(v.passed)), ("receipt_digest".into(), JsonValue::string(v.receipt_digest.to_hex())), ("cell_gate_unchanged".into(), JsonValue::Bool(head_before == self.ledger.head(ContextId::CellGate)))]);
        self.reply_ok("gate.run", self.latest_anchor_id.clone(), data, format!("gate run {} -> passed={} discrepancy_bps={}", v.stage, v.passed, v.discrepancy_bps))
    }

    /// `fpline gate run GATE-CORE-12` (`BD-095`): independent-reviewer `GATE-CORE-12/M0/internal`
    /// audit over live committed `CELL-FCST` registrations and pinned external receipt policies.
    #[cfg(feature = "m0")]
    fn handle_gate_run_core12(&self, session: &VerifiedSession, args: &BTreeMap<String, JsonValue>) -> ServiceReply {
        use fpline_forecast::m0_register::{FamilyReceiptPolicy, InternalOpeningPacket, M0RegistrationBatch, M0Submission, M0TargetFamily, PinnedReceiptAuthority};
        use fpline_forecast::{IndependentTimeReceipt, TimeReceiptKind};
        if let Err(e) = self.sessions.require_role(session, ServiceRoleCap::OperatorRead) { return self.reply_auth_err("gate.run", &e); }
        if args.contains_key("cut_anchor_id") {
            return self.audit_retained_t1(session, args);
        }
        let Some(ref verifier) = self.receipt_sig_verifier else { return self.reply_refusal("gate.run", 608, "UnverifiedReceipt", "GATE-CORE-12/M0/internal requires an installed ReceiptSignatureVerifier.", ExitCode::Authorization, vec![]); };
        let bad = |m: &str| self.reply_refusal("gate.run", 201, "InvalidArg", m, ExitCode::Usage, vec![]);
        let parse_fam = |s: &str| match s { "t1.page700" => Some(M0TargetFamily::T1Page700), "t1.page520" => Some(M0TargetFamily::T1Page520), "july2027.multiplier" => Some(M0TargetFamily::July2027Multiplier), "july2027.sys_liq_2.ceiling" => Some(M0TargetFamily::SysLiq2July2027Ceiling), _ => None };
        let req_dig = |m: &BTreeMap<String, JsonValue>, k: &str| m.get(k).and_then(JsonValue::as_str).and_then(|s| Digest::parse_hex(s.trim()).ok()).filter(|d| d.as_bytes() != &[0u8; 32]);
        let req_i64 = crate::daemon::parse_strict_i64_field;
        let (Some(JsonValue::Array(raw_pols)), Some(JsonValue::Array(raw_items))) = (args.get("policies"), args.get("items")) else {
            return bad("GATE-CORE-12 requires 'policies' and 'items' JSON arrays.");
        };
        let mut batch = M0RegistrationBatch::new();
        let mut policies = BTreeMap::new();
        for rp in raw_pols {
            let JsonValue::Object(pm) = rp else { return bad("policy entry must be a JSON object."); };
            let (Some(pid), Some(fam), Some(pat), Some(kind)) = (pm.get("policy_id").and_then(JsonValue::as_str), pm.get("family").and_then(JsonValue::as_str).and_then(parse_fam), req_i64(pm, "pinned_at_unix_secs"), pm.get("kind").and_then(JsonValue::as_str)) else { return bad("policy requires policy_id, family, pinned_at_unix_secs, and kind."); };
            let auth = match kind {
                "rfc3161_tsa" => {
                    let (Some(aid), Some(oid_h), Some(ta)) = (pm.get("authority_id").and_then(JsonValue::as_str), pm.get("policy_oid_hex").and_then(JsonValue::as_str), req_dig(pm, "trust_anchor_digest")) else { return bad("rfc3161_tsa policy requires authority_id, policy_oid_hex, trust_anchor_digest."); };
                    let oid_t = oid_h.trim();
                    if oid_t.len() > 256 { return bad("policy_oid_hex exceeds 256-char cap."); }
                    let Ok(oid) = crate::domain_verbs::decode_hex_bytes(oid_t) else { return bad("invalid policy_oid_hex."); };
                    PinnedReceiptAuthority::Rfc3161Tsa { authority_id: aid.into(), policy_oid_der: oid, trust_anchor_digest: ta }
                }
                "transparency_log" => {
                    let (Some(lid), Some(ta), Some(cr)) = (pm.get("log_id").and_then(JsonValue::as_str), req_dig(pm, "trust_anchor_digest"), req_dig(pm, "checkpoint_root_digest")) else { return bad("transparency_log policy requires log_id, trust_anchor_digest, checkpoint_root_digest."); };
                    PinnedReceiptAuthority::TransparencyLog { log_id: lid.into(), trust_anchor_digest: ta, checkpoint_root_digest: cr }
                }
                _ => return bad("policy kind must be rfc3161_tsa or transparency_log."),
            };
            let pol = match FamilyReceiptPolicy::pin(pid, fam, pat, auth) { Ok(p) => p, Err(e) => return self.reply_refusal("gate.run", e.refusal_code(), "InvalidPolicy", &format!("{e:?}"), ExitCode::DomainLaw, vec![]) };
            policies.insert(fam, pol.clone());
            if let Err(e) = batch.pin_policy(pol) { return self.reply_refusal("gate.run", e.refusal_code(), "PolicyPinError", &format!("{e:?}"), if e.refusal_code() == 560 { ExitCode::Conflict } else { ExitCode::DomainLaw }, vec![]); }
        }
        // Validate every item's syntax, hex bounds, and target_key uniqueness BEFORE looking up `self.forecasts` (INV-SUB-32).
        let mut seen_keys: BTreeSet<&str> = BTreeSet::new();
        let mut parsed_items = Vec::with_capacity(raw_items.len());
        for ri in raw_items {
            let JsonValue::Object(im) = ri else { return bad("item entry must be a JSON object."); };
            if let Some(rp) = im.get("registrar_principal") && !matches!(rp, JsonValue::Null | JsonValue::String(_)) { return bad("registrar_principal must be a string if supplied."); }
            let (Some(tkey), Some(rid), Some(fam), Some(ico), Some(evd), Some(msd), Some(rts), Some(ta), Some(phex), Some(rk)) = (im.get("target_key").and_then(JsonValue::as_str), im.get("registration_id").and_then(JsonValue::as_str), im.get("family").and_then(JsonValue::as_str).and_then(parse_fam), req_i64(im, "information_cutoff_unix_secs"), req_i64(im, "earliest_verifiable_disclosure_unix_secs"), req_dig(im, "model_spec_digest"), req_i64(im, "receipt_unix_secs"), req_dig(im, "trust_anchor_digest"), im.get("proof_hex").and_then(JsonValue::as_str), im.get("receipt_kind").and_then(JsonValue::as_str)) else { return bad("item missing required target/receipt fields."); };
            if !seen_keys.insert(tkey) { return bad("duplicate target_key in GATE-CORE-12 items."); }
            let pt = phex.trim();
            if pt.len() > 2 * json::MAX_BYTES { return bad("proof_hex exceeds maximum cap."); }
            let Ok(proof_bytes) = crate::domain_verbs::decode_hex_bytes(pt) else { return bad("invalid proof_hex."); };
            let rkind = match rk {
                "rfc3161_tsa" => { let (Some(aid), Some(td)) = (im.get("authority_id").and_then(JsonValue::as_str), req_dig(im, "token_digest")) else { return bad("rfc3161_tsa item requires authority_id and token_digest."); }; TimeReceiptKind::Rfc3161Tsa { authority_id: aid.into(), token_digest: td } }
                "transparency_log" => { let (Some(lid), Some(ci), Some(ipd)) = (im.get("log_id").and_then(JsonValue::as_str), im.get("checkpoint_index").and_then(|v| match v { JsonValue::Number(s) | JsonValue::String(s) if !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit()) && !(s.len() > 1 && s.starts_with('0')) => s.parse::<u64>().ok(), _ => None }), req_dig(im, "inclusion_proof_digest")) else { return bad("transparency_log item requires log_id, checkpoint_index, inclusion_proof_digest."); }; TimeReceiptKind::TransparencyLog { log_id: lid.into(), checkpoint_index: ci, inclusion_proof_digest: ipd } }
                _ => return bad("receipt_kind must be rfc3161_tsa or transparency_log."),
            };
            let extra_cutoff = match im.get("extra_cutoff_unix_secs") { None | Some(JsonValue::Null) => None, _ => match req_i64(im, "extra_cutoff_unix_secs") { Some(v) => Some(v), None => return bad("invalid extra_cutoff_unix_secs.") } };
            let is_hindcast = match optional_bool_arg(im, "is_hindcast", false) { Ok(b) => b, Err(m) => return bad(m) };
            let order = if matches!(fam, M0TargetFamily::July2027Multiplier | M0TargetFamily::SysLiq2July2027Ceiling) {
                let expected_stage = if fam == M0TargetFamily::SysLiq2July2027Ceiling {
                    fpline_forecast::m0_register::CEILING_NOWCAST_STAGE
                } else { "GATE-CORE-12/M0/internal" };
                let cut = im.get("cut_anchor_id").and_then(JsonValue::as_str);
                let order = req_i64(im, "index_order_unix_secs");
                if cut.is_none() || cut != self.latest_anchor_id.as_deref()
                    || cut.and_then(|id| self.anchor_at(id)).is_none_or(|anchor|
                        anchor.contexts.get(&ContextId::CellFcst).copied().unwrap_or(fpline_ledger::ContextHead::GENESIS)
                            != self.ledger.head(ContextId::CellFcst))
                    || im.get("stage").and_then(JsonValue::as_str) != Some(expected_stage)
                    || order.is_none_or(|t| t <= 0) || extra_cutoff.is_none_or(|t| t <= 0) {
                    return self.reply_refusal("gate.run", 608, "UnverifiedReceipt",
                        "July evidence requires its registered stage, current cut, BLS and Commission order bounds.",
                        ExitCode::Authorization, vec![]);
                }
                order
            } else {
                if im.contains_key("index_order_unix_secs") || im.contains_key("stage") || im.contains_key("cut_anchor_id") {
                    return bad("Use the retained T-1 opening route for staged evidence.");
                }
                None
            };
            parsed_items.push((tkey, rid, fam, ico, evd, msd, rts, ta, proof_bytes, rkind, extra_cutoff, is_hindcast, order));
        }
        let unverified = || self.reply_refusal("gate.run", 608, "UnverifiedReceipt", "Forecast registration absent or external receipt verification failed.", ExitCode::Authorization, vec![]);
        let mut owned: Vec<(String, &crate::domain_verbs::StoredForecast, IndependentTimeReceipt)> = Vec::new();
        let mut disclosures = BTreeMap::new();
        for (tkey, rid, fam, ico, evd, msd, rts, ta, proof_bytes, rkind, extra_cutoff, is_hindcast, order) in parsed_items {
            let Some(sf) = self.forecasts.get(rid).filter(|sf| sf.committed && sf.registration.world == session.world)
                else { return unverified(); };
            // Comparator-bearing registrations have their own enrolled log.
            // A caller-supplied policy or family cannot stand in for it.
            if sf.registration.comparator_digest().is_some() { return unverified(); }
            let receipt = IndependentTimeReceipt { commitment_digest: sf.commitment.commitment_digest, receipt_unix_secs: rts, trust_anchor_digest: ta, proof_bytes, kind: rkind };
            let Ok(attestation) = receipt.verify_strict(&sf.commitment, verifier.as_ref()) else { return unverified(); };
            if order.is_some() && self.latest_anchor_id.as_ref().and_then(|id| self.anchor_at(id)).is_none_or(|cut|
                attestation.latest_defensible_unix_secs >= cut.record_time.supported().earliest().unix_seconds()) {
                return unverified();
            }
            let sub = M0Submission { target_key: tkey, family: fam, commitment: &sf.commitment, receipt: &receipt, information_cutoff_unix_secs: ico, earliest_verifiable_disclosure_unix_secs: evd, extra_cutoff_unix_secs: extra_cutoff, is_hindcast, model_spec_digest: msd };
            let Some(policy) = policies.get(&fam) else { return unverified(); };
            match self.forecast_audit_disclosure(session, sf, &sub, policy, attestation.earliest_defensible_unix_secs) {
                Ok(Some(disclosure)) => { disclosures.insert(tkey, disclosure); }
                Ok(None) => {}
                Err(_) => return unverified(),
            }
            let result = match order {
                Some(bound) => batch.register_july_verified(&sub, bound, verifier.as_ref()),
                None => batch.register_verified(&sub, verifier.as_ref()),
            };
            match result {
                Ok(_) => owned.push((tkey.into(), sf, receipt)),
                Err(e) if e.refusal_code() == 608 && batch.exclusions().iter().any(|x| x.target_key == tkey) => {}
                Err(e) => return self.reply_refusal("gate.run", e.refusal_code(), "GateCore12Error", &format!("{e:?}"), match e.refusal_code() { 560 => ExitCode::Conflict, 608 => ExitCode::Authorization, 505 => ExitCode::Indeterminate, _ => ExitCode::DomainLaw }, vec![]),
            }
        }
        let mut openings: Vec<InternalOpeningPacket<'_>> = owned.iter().map(|(tk, sf, rcpt)| InternalOpeningPacket { target_key: tk, registrar_principal: &sf.registrar_principal, registration: &sf.registration, commitment: &sf.commitment, nonce: sf.nonce, receipt: rcpt }).collect();
        if !disclosures.is_empty() {
            let observed = openings.iter().filter_map(|p| disclosures.get(p.target_key).map(|d| (p, d)));
            batch = match batch.at_disclosures(observed) { Ok(view) => view, Err(_) => return unverified() };
            let excluded: BTreeSet<_> = batch.exclusions().into_iter().map(|e| e.target_key.as_str()).collect();
            openings.retain(|p| !excluded.contains(p.target_key));
        }
        let head_before = self.ledger.head(ContextId::CellGate);
        let audit = match batch.audit_gate_core_12_m0_internal(&session.principal_id, &openings, verifier.as_ref()) { Ok(v) => v, Err(e) => return self.reply_refusal("gate.run", e.refusal_code(), "GateCore12AuditError", &format!("{e:?}"), ExitCode::DomainLaw, vec![]) };
        let mut data = BTreeMap::from([("stage".into(), JsonValue::string(audit.stage)), ("reviewer_principal".into(), JsonValue::string(&audit.reviewer_principal)), ("total_registered".into(), JsonValue::unsigned(audit.total_registered as u64)), ("verified_external_receipts".into(), JsonValue::unsigned(audit.verified_external_receipts as u64)), ("nowcast_count".into(), JsonValue::unsigned(audit.nowcast_count as u64)), ("counted_prospective_count".into(), JsonValue::unsigned(audit.counted_prospective_count as u64)), ("holdout_count".into(), JsonValue::unsigned(audit.holdout_count as u64)), ("excluded_missed_cutoff_count".into(), JsonValue::unsigned(audit.excluded_missed_cutoff_count as u64)), ("passed".into(), JsonValue::Bool(audit.passed)), ("manifest_digest".into(), JsonValue::string(audit.manifest_digest.to_hex())), ("cell_gate_unchanged".into(), JsonValue::Bool(head_before == self.ledger.head(ContextId::CellGate)))]);
        if audit.passed && batch.ceiling_nowcasts().next().is_some() {
            let Some(cut) = self.latest_anchor_id.as_ref().and_then(|id| self.anchor_at(id)) else {
                return unverified();
            };
            let Some(report) = ceiling_nowcast_report(&batch, cut) else { return unverified(); };
            data.insert("ceiling_nowcast".into(), report);
        }
        self.reply_ok("gate.run", self.latest_anchor_id.clone(), data, format!("gate run {} -> passed={} verified={}/{}", audit.stage, audit.passed, audit.verified_external_receipts, audit.total_registered))
    }
}

/// Distinct §55.3 record. Hash the actual review cut and verified timings,
/// without exposing target keys, principals, source locators or nonce bytes.
#[cfg(feature = "m0")]
fn ceiling_nowcast_report(batch: &fpline_forecast::m0_register::M0RegistrationBatch,
    cut: &fpline_ledger::Anchor) -> Option<JsonValue> {
    use fpline_forecast::m0_register::CEILING_NOWCAST_STAGE;
    let registry = CanonicalGates::embedded();
    let stage = registry.stages().iter().find(|s| s.stage == CEILING_NOWCAST_STAGE
        && s.acceptance_class == "record" && s.producer == "BD-095")?;
    let time = |v: i64| JsonValue::Number(v.to_string());
    let mut rows = BTreeMap::new();
    for record in batch.ceiling_nowcasts() {
        let e = record.entry;
        rows.insert(e.commitment_digest, JsonValue::Object(BTreeMap::from([
            ("cmt".into(), JsonValue::string(e.commitment_digest.to_hex())),
            ("receipt_digest".into(), JsonValue::string(e.receipt_digest.to_hex())),
            ("policy_digest".into(), JsonValue::string(e.policy_digest.to_hex())),
            ("latest_receipt_unix_secs".into(), time(e.latest_defensible_receipt_unix_secs)),
            ("bls_release_unix_secs".into(), time(record.bls_release_unix_secs)),
            ("index_order_unix_secs".into(), time(record.index_order_unix_secs)),
            ("disclosure_unix_secs".into(), time(record.disclosure_unix_secs)),
            ("effective_cutoff_unix_secs".into(), time(e.effective_cutoff_unix_secs)),
        ])));
    }
    let mut report = BTreeMap::from([
        ("stage".into(), JsonValue::string(&stage.stage)),
        ("acceptance_class".into(), JsonValue::string(&stage.acceptance_class)),
        ("registry_digest".into(), JsonValue::string(registry.digest().to_hex())),
        ("cut_digest".into(), JsonValue::string(cut.digest().to_hex())),
        ("manifest_digest".into(), JsonValue::string(batch.manifest_digest().to_hex())),
        ("purpose".into(), JsonValue::string("mechanics_and_reproduction_accuracy")),
        ("counted_prospective_count".into(), JsonValue::unsigned(0)),
        ("commitments".into(), JsonValue::Array(rows.into_values().collect())),
    ]);
    let digest = hash(&json::encode(&JsonValue::Object(report.clone())).ok()?);
    report.insert("report_digest".into(), JsonValue::string(digest.to_hex()));
    Some(JsonValue::Object(report))
}

fn requires_review_pair(gate: &str, stage: &str, outcome: &str) -> bool {
    gate == "KA-RB-01" && matches!(stage, "M0" | "m0" | "default") && outcome == "PASS"
}

fn selection_digest(selected: &[Digest]) -> Digest {
    let mut log = Hasher::new();
    log.update(b"fpline.gate.selected-witnesses/1\0");
    for d in selected { log.update(d.as_bytes()); }
    log.finalize()
}

fn log_evidence(gate: &str, measured: bool) -> &'static str {
    match (gate, measured) {
        ("KA-RB-01", true) => "review_testlog",
        ("GATE-RB-01", true) => "selected_witnesses",
        _ => "unverified_digests",
    }
}

impl CommittedGateRecord {
    fn is_measured_m0_subject(&self) -> bool {
        self.gate_id == "GATE-RB-01" && self.stage == "M0" && self.subject == "M0"
            && self.claim_kind == ClaimKind::K && self.verdict_digest.is_some() && self.ratebase.is_some()
    }

    fn log_evidence(&self) -> &'static str {
        if !self.log_valid { return "invalid"; }
        if self.ratebase.is_some() { return "ratebase_testlog"; }
        log_evidence(&self.gate_id, self.verdict_digest.is_some())
    }
}

fn gate_witness_digest(r: &CommittedGateRecord) -> Digest {
    hash(format!("gtr:{}:{}:{}", r.record_id, r.seq, r.cas_root).as_bytes())
}

/// A replay request can narrow the pinned record, never override it. Compare every
/// supplied alias independently, including both spellings in a single request.
fn matches_replay_pin(
    pin: &str, value: &JsonValue, rec: &CommittedGateRecord,
    cas: &BTreeMap<String, JsonValue>, witness_digest: &str,
) -> bool {
    let key = match pin {
        "from_record" | "record_id" => "record_id",
        "candidate_commit" => "commit",
        "profile" => "build_profile",
        "anchor" => "anchor_id",
        "cohort_digest" => "filing_cohort_digest",
        // For executable records the expected digest pins the producer's
        // result. Neither a genuine CAS root nor a witness ID proves it.
        "expected_digest" if rec.verdict_digest.is_some() => "verdict_digest",
        "expected_digest" => return value.as_str().is_some_and(|s| s == witness_digest || s == rec.cas_root),
        "cas_root" => return value.as_str() == Some(rec.cas_root.as_str()),
        "cell_gate_seq" => return *value == JsonValue::unsigned(rec.seq),
        "gate_id" => return value.as_str().is_some_and(|g| canonical_gate(CanonicalGates::embedded(), g) == rec.gate_id),
        "cited_prerequisites" if value.as_str().is_some() => {
            return value.as_str().is_some_and(|s| s.split(',').map(str::trim).eq(rec.cited_prerequisites.iter().map(String::as_str)));
        }
        "stage" | "commit" | "build_profile" | "subject" | "scope" | "reason" | "claim_kind"
        | "outcome" | "measured_denominators" | "anchor_id" | "anchor_digest" | "log_digest"
        | "trace_digest" | "input_digests" | "filing_cohort_digest" | "registry_digest"
        | "catalogue_plan_digest" | "cited_prerequisites" | "recorded_at_unix" | "verdict_digest" => pin,
        _ => return false,
    };
    !matches!(value, JsonValue::Null) && cas.get(key) == Some(value)
}

fn canonical_gate<'a>(gates: &'a CanonicalGates, g: &'a str) -> &'a str {
    gates.canonical_gate_id(g).unwrap_or(g)
}

fn find_rerun_invalidation<'a>(reruns: &'a [GateRerunInvalidation], gates: &CanonicalGates, r: &CommittedGateRecord, r_cg: &str) -> Option<&'a GateRerunInvalidation> {
    reruns.iter().find(|inv| {
        let m = match inv.gate_or_stage.split_once('/') {
            Some((ig, ist)) => canonical_gate(gates, ig) == r_cg && ist == r.stage,
            None => canonical_gate(gates, &inv.gate_or_stage) == r_cg,
        };
        m && inv.cell_gate_seq_at_decision.map_or(inv.decided_at_unix >= r.recorded_at_unix, |s| r.seq <= s)
    })
}

fn is_unconditional_adverse(r: &CommittedGateRecord, spec: Option<&fpline_registry::gate_eval::GateStageSpec>) -> bool {
    let is_rec = spec.is_some_and(|s| matches!(s.acceptance, AcceptanceClass::Record));
    let nr_breaks = !spec.is_some_and(|s| s.not_run_preserves_prior_pass);
    match r.outcome_str.as_str() {
        "KILL-TRIGGERED" => true,
        "FAIL" => !is_rec || r.measured_denominators == 0 || spec.is_some_and(|s| !s.permitted_outcomes.contains(&fpline_registry::gate_eval::OutcomeKind::Fail)),
        "NOT-RUN" => !is_rec && nr_breaks,
        _ => false,
    }
}

fn is_permitted_record_non_pass(r: &CommittedGateRecord, spec: Option<&fpline_registry::gate_eval::GateStageSpec>) -> bool {
    spec.is_some_and(|s| {
        matches!(s.acceptance, AcceptanceClass::Record)
            && match r.outcome_str.as_str() {
                "FAIL" => s.permitted_outcomes.contains(&fpline_registry::gate_eval::OutcomeKind::Fail),
                "NOT-RUN" => s.permitted_outcomes.contains(&fpline_registry::gate_eval::OutcomeKind::NotRun)
                    && s.permitted_not_run_reasons.contains(r.reason.trim()),
                _ => false,
            }
    })
}

fn spec_admits_record(r: &CommittedGateRecord, spec: Option<&fpline_registry::gate_eval::GateStageSpec>) -> bool {
    spec.is_none_or(|s| {
        r.claim_kind == s.claim_kind
            && s.admission_profile().is_none_or(|profile| profile == r.build_profile && r.scope == s.required_scope)
            && (r.subject == s.required_subject || r.is_measured_m0_subject() || (s.stage == "default" && r.subject == format!("subject:{}/{}", s.gate_id, r.stage)))
            && !s.forbidden_scopes.contains(&r.scope)
    })
}

type EligiblePassEntry<'a> = (u64, StageKey, Digest, &'a str, &'a str, &'a str, &'a str);
type AdvScopeKey<'a> = (String, &'a str, &'a str, &'a str, &'a str, &'a str);

fn resolve_stage_spec<'a>(cat: Option<&'a fpline_registry::gate_eval::GateCatalogue>, gates: &CanonicalGates, gate_id: &str, stage: &str) -> Option<&'a fpline_registry::gate_eval::GateStageSpec> {
    let c = cat?;
    let cg = canonical_gate(gates, gate_id);
    c.show_stage(gate_id, stage).or_else(|| c.show_stage(cg, stage)).or_else(|| matches!(stage, "M0" | "M1" | "M2" | "M3" | "M4" | "M5" | "M6" | "m0" | "m1" | "m2" | "m3" | "m4" | "m5" | "m6").then(|| c.show_stage(cg, "default")).flatten())
}

fn build_eligible_pass_map<'a>(
    gtrs: &'a [CommittedGateRecord],
    gates: &CanonicalGates,
    catalogue: Option<&fpline_registry::gate_eval::GateCatalogue>,
    reruns: &[GateRerunInvalidation],
    reg_digest: Digest,
    require_kind_k: bool,
    scope_adv_by_commit: bool,
) -> (BTreeMap<&'a str, EligiblePassEntry<'a>>, BTreeMap<AdvScopeKey<'a>, u64>) {
    let mut ordered: Vec<&CommittedGateRecord> = gtrs.iter().collect();
    ordered.sort_by_key(|r| r.seq);
    let adv_cm = |c: &'a str| if scope_adv_by_commit { c } else { "" };
    let mut latest_adv: BTreeMap<AdvScopeKey<'a>, u64> = BTreeMap::new();
    let zero_dig = Digest::from_bytes([0u8; 32]);
    let base_ok = |r: &CommittedGateRecord| {
        r.log_valid && r.measurement_error.is_none() && (!require_kind_k || r.claim_kind == ClaimKind::K)
            && !r.anchor_id.trim().is_empty() && r.anchor_digest != zero_dig
            && !r.registry_digest.is_some_and(|d| d != reg_digest)
    };
    for r in &ordered {
        if !base_ok(r) { continue; }
        let spec = resolve_stage_spec(catalogue, gates, &r.gate_id, &r.stage);
        if !spec_admits_record(r, spec) { continue; }
        if is_unconditional_adverse(r, spec) {
            let key = (canonical_gate(gates, &r.gate_id).to_owned(), r.stage.as_str(), r.build_profile.as_str(), r.scope.as_str(), r.subject.as_str(), adv_cm(r.commit.as_str()));
            let slot = latest_adv.entry(key).or_insert(0);
            if r.seq > *slot { *slot = r.seq; }
        }
    }
    let base_adv = latest_adv.clone();
    let scope_of = |r: &'a CommittedGateRecord| (canonical_gate(gates, &r.gate_id).to_owned(), r.stage.as_str(), r.build_profile.as_str(), r.scope.as_str(), r.subject.as_str(), adv_cm(r.commit.as_str()));
    let mut cands: Vec<(&'a CommittedGateRecord, bool, EligiblePassEntry<'a>)> = Vec::new();
    for r in &ordered {
        if r.measured_denominators == 0 || !base_ok(r) { continue; }
        let spec = resolve_stage_spec(catalogue, gates, &r.gate_id, &r.stage);
        if !spec_admits_record(r, spec) { continue; }
        let is_pass = r.outcome_str == "PASS";
        let is_rec_np = !is_pass && is_permitted_record_non_pass(r, spec);
        if !is_pass && !is_rec_np { continue; }
        let cg = canonical_gate(gates, &r.gate_id);
        if find_rerun_invalidation(reruns, gates, r, cg).is_some() { continue; }
        cands.push((r, is_rec_np, (r.seq, StageKey::new(cg, &r.stage), gate_witness_digest(r), r.build_profile.as_str(), r.scope.as_str(), r.subject.as_str(), r.commit.as_str())));
    }
    let build_adv = |active: &std::collections::BTreeSet<&'a str>| {
        let mut adv = base_adv.clone();
        for (r, is_rnp, _) in &cands {
            if *is_rnp && active.contains(r.record_id.as_str()) {
                let slot = adv.entry(scope_of(r)).or_insert(0);
                if r.seq > *slot { *slot = r.seq; }
            }
        }
        adv
    };
    let eval_set = |blocking: &std::collections::BTreeSet<&'a str>| {
        let adv = build_adv(blocking);
        let mut acc: BTreeMap<&'a str, (bool, &EligiblePassEntry<'a>)> = BTreeMap::new();
        for (r, is_rnp, ent) in &cands {
            let mut seen: BTreeMap<StageKey, Digest> = BTreeMap::new();
            let ok = !acc.contains_key(r.record_id.as_str()) && r.cited_prerequisites.iter().all(|pr| {
                pr != &r.record_id && acc.get(pr.as_str()).is_some_and(|(p_rnp, (ps, sk, pd, pp, psc, psu, pcm))| {
                    (!require_kind_k || *is_rnp || !*p_rnp) && *ps < r.seq && *sk != ent.1 && *pp == r.build_profile.as_str()
                        && *psc == r.scope.as_str() && *pcm == r.commit.as_str()
                        && adv.get(&(sk.gate_id.clone(), sk.stage.as_str(), *pp, *psc, *psu, adv_cm(*pcm))).is_none_or(|&asq| asq <= *ps)
                        && !seen.insert(sk.clone(), *pd).is_some_and(|prev| prev != *pd)
                })
            });
            if ok { acc.insert(r.record_id.as_str(), (*is_rnp, ent)); }
        }
        acc.into_keys().collect::<std::collections::BTreeSet<&'a str>>()
    };
    let mut must_in: std::collections::BTreeSet<&'a str> = std::collections::BTreeSet::new();
    let mut may_in: std::collections::BTreeSet<&'a str> = cands.iter().map(|(r, _, _)| r.record_id.as_str()).collect();
    for _ in 0..=cands.len() {
        let next_must = eval_set(&may_in);
        let next_may = eval_set(&next_must);
        if next_must == must_in && next_may == may_in { break; }
        must_in = next_must;
        may_in = next_may;
    }
    latest_adv = build_adv(&may_in);
    let eligible_pass = cands.into_iter().filter(|(r, is_rnp, _)| must_in.contains(r.record_id.as_str()) && (!require_kind_k || !*is_rnp)).map(|(r, _, ent)| (r.record_id.as_str(), ent)).collect();
    (eligible_pass, latest_adv)
}

fn has_unbroken_newer_pass(gtrs: &[CommittedGateRecord], cited: &CommittedGateRecord, gates: &CanonicalGates, reruns: &[GateRerunInvalidation]) -> bool {
    let cat = gates.build_stage_catalogue(None).ok();
    let (eligible_pass, adv_map) = build_eligible_pass_map(gtrs, gates, cat.as_ref(), reruns, gates.digest(), true, false);
    let cited_cg = canonical_gate(gates, &cited.gate_id);
    let latest_pass = gtrs.iter().filter(|r| {
        r.seq > cited.seq && r.outcome_str == "PASS" && canonical_gate(gates, &r.gate_id) == cited_cg && r.stage == cited.stage
            && r.build_profile == cited.build_profile && r.subject == cited.subject && r.scope == cited.scope
            && eligible_pass.contains_key(r.record_id.as_str())
    }).map(|r| r.seq).max();
    let latest_adv = adv_map.get(&(cited_cg.to_owned(), cited.stage.as_str(), cited.build_profile.as_str(), cited.scope.as_str(), cited.subject.as_str(), "")).copied().filter(|&s| s > cited.seq);
    matches!((latest_pass, latest_adv), (Some(p), Some(f)) if p > f) || (latest_pass.is_some() && latest_adv.is_none())
}

#[cfg(feature = "m0")]
fn gate_record_to_child_witness(r: CommittedGateRecord, reg_digest: Digest, stack_lock_digest: Digest) -> fpline_ratebase::gate_rb01::ChildWitness {
    use fpline_ratebase::gate_rb01::{ChildEvidenceDetail, ChildOutcome, ChildWitness};
    let outcome = match r.outcome_str.as_str() { "PASS" => ChildOutcome::Pass, "FAIL" | "KILL-TRIGGERED" => ChildOutcome::Fail, _ => ChildOutcome::NotRun };
    let slot = fpline_ratebase::gate_rb01::GateRb01Stage::match_child(&r.gate_id, &r.stage);
    let blocking = slot.is_some_and(|s| s.is_blocking());
    let threshold_row_digest = slot.and_then(ratebase::threshold).unwrap_or(reg_digest);
    ChildWitness {
        record_digest: gate_witness_digest(&r),
        record_id: r.record_id, seq: r.seq, gate_id: r.gate_id, stage: r.stage,
        offered_slot: None, subject: r.subject, scope: r.scope, commit: r.commit,
        build_profile: r.build_profile, anchor_id: r.anchor_id, anchor_digest: r.anchor_digest,
        registry_digest: r.registry_digest.unwrap_or(reg_digest),
        // A query can select another cohort. It cannot assign that cohort to
        // historical witnesses that were registered against the default.
        filing_cohort_digest: r.filing_cohort_digest.unwrap_or(stack_lock_digest), outcome,
        measured_denominators: r.measured_denominators, log_valid: r.log_valid && (!blocking || r.claim_kind == ClaimKind::K),
        threshold_row_digest, input_digests: r.input_digests,
        cited_prerequisites: r.cited_prerequisites, earlier_commit_equivalence_digest: None,
        detail: ChildEvidenceDetail::Standard,
    }
}

#[cfg(feature = "m0")]
fn sys_slot_err_detail(e: &fpline_ratebase::sys_slot::SysSlotError) -> (&'static str, ExitCode, String) {
    use fpline_ratebase::sys_slot::SysSlotError as E;
    match e { E::CoverageInsufficient { key, failing_windows } => ("CoverageInsufficient", ExitCode::DomainLaw, format!("D-14 rule-1 coverage failed for '{key}': {}", failing_windows.join(", "))), E::EditNotSupersede { key, existing_version, attempted_version } => ("EditNotSupersede", ExitCode::DomainLaw, format!("in-place edit refused for '{key}': existing v{existing_version}, attempted v{attempted_version}; supersede with v{}", existing_version.saturating_add(1))), E::InvalidRecord(m) => ("InvalidSlotRecord", ExitCode::Usage, (*m).to_owned()), E::TermsUnresolved(m) => ("TermsUnresolved", ExitCode::Authorization, (*m).to_owned()), E::IneligibleCoverageWitness(m) => ("IneligibleCoverageWitness", ExitCode::Conflict, (*m).to_owned()) }
}

#[cfg(feature = "m0")]
fn parse_u32_field(map: &BTreeMap<String, JsonValue>, key: &str) -> Result<u32, &'static str> {
    let raw = match map.get(key) { Some(JsonValue::Number(n)) => n.as_str(), Some(JsonValue::String(s)) => s.trim(), _ => return Err("missing or invalid u32 field") };
    if raw.is_empty() || !raw.bytes().all(|b| b.is_ascii_digit()) { return Err("expected unsigned integer"); }
    raw.parse::<u32>().map_err(|_| "u32 overflow")
}

fn opt_alias_str(map: &BTreeMap<String, JsonValue>, primary: &str, alias: &str) -> Result<Option<String>, &'static str> {
    let pick = |k: &str| match map.get(k) { None | Some(JsonValue::Null) => Ok(None), Some(JsonValue::String(s)) => Ok(Some(s.clone())), Some(_) => Err("expected string argument") };
    match (pick(primary)?, pick(alias)?) { (Some(a), Some(b)) if a != b => Err("conflicting alias string arguments"), (Some(a), _) | (None, Some(a)) => Ok(Some(a)), (None, None) => Ok(None) }
}

#[cfg(feature = "m0")]
fn parse_str_array(map: &BTreeMap<String, JsonValue>, key: &str) -> Result<Vec<String>, &'static str> {
    match map.get(key) { None | Some(JsonValue::Null) => Ok(Vec::new()), Some(JsonValue::Array(arr)) => arr.iter().map(|v| v.as_str().map(ToOwned::to_owned).ok_or("array entries must be strings")).collect(), Some(_) => Err("expected JSON string array") }
}

#[cfg(feature = "m0")]
fn decode_sys_slot_map(map: &BTreeMap<String, JsonValue>, default_anchor: &str) -> Result<fpline_ratebase::sys_slot::SysSlotRecord, &'static str> {
    use fpline_ratebase::sys_slot::{CoverageWindowReceipt, SlotCode, SlotEvidence, SlotState, SysSlotRecord, WindowKind};
    let key = opt_alias_str(map, "slot_key", "key")?.ok_or("slot_key required")?;
    let slot = match map.get("slot") { None | Some(JsonValue::Null) => None, Some(JsonValue::String(s)) if s.trim().is_empty() => None, Some(JsonValue::String(s)) => Some(SlotCode::parse(s).ok_or("unknown slot code")?), Some(_) => return Err("slot must be a string or null") };
    let version = parse_u32_field(map, "version")?;
    let supersedes = match map.get("supersedes") { None | Some(JsonValue::Null) => None, Some(JsonValue::String(s)) if s.is_empty() => None, Some(JsonValue::String(s)) => Some(s.clone()), Some(_) => return Err("supersedes must be a string or null") };
    let state = match opt_alias_str(map, "slot_state", "state")?.as_deref() { Some("active") => SlotState::Active, Some("provisional") => SlotState::Provisional, Some("designated") => SlotState::Designated, Some("demoted") => SlotState::Demoted, Some("candidate_only") => SlotState::CandidateOnly, _ => return Err("state must be active|provisional|designated|demoted|candidate_only") };
    let req = |m: &BTreeMap<String, JsonValue>, k: &str| m.get(k).and_then(JsonValue::as_str).map(ToOwned::to_owned).ok_or("missing required string field");
    let (internal_name, decision_class) = (req(map, "internal_name")?, req(map, "decision_class")?);
    let cut_anchor_id = match opt_alias_str(map, "cut_anchor_id", "anchor")? { Some(s) if !s.is_empty() => s, _ => default_anchor.to_owned() };
    let notes = match map.get("notes") { None | Some(JsonValue::Null) => String::new(), Some(JsonValue::String(s)) => s.clone(), Some(_) => return Err("notes must be a string") };
    let (internal_cids, attached_opens) = (parse_str_array(map, "internal_cids")?, parse_str_array(map, "attached_opens")?);
    let ev_owned: BTreeMap<String, JsonValue>;
    let em = match (map.get("evidence"), map.get("evidence_json")) {
        (Some(JsonValue::Object(o)), None | Some(JsonValue::Null)) => o,
        (None | Some(JsonValue::Null), Some(JsonValue::String(s))) => { let JsonValue::Object(o) = json::parse(s.as_bytes()).map_err(|_| "evidence_json is invalid JSON")? else { return Err("evidence_json must be a JSON object"); }; ev_owned = o; &ev_owned }
        _ => return Err("supply exactly one of evidence object or evidence_json string"),
    };
    let evidence = match em.get("kind").and_then(JsonValue::as_str) {
        Some("gas_boundary_rule1") => {
            let fuel_excluded_reason = match em.get("fuel_excluded_reason") { None | Some(JsonValue::Null) => None, Some(JsonValue::String(s)) => Some(s.clone()), Some(_) => return Err("fuel_excluded_reason must be a string") };
            let JsonValue::Array(warr) = em.get("windows").ok_or("windows array required")? else { return Err("windows must be an array"); };
            let mut windows = Vec::with_capacity(warr.len());
            for wv in warr {
                let JsonValue::Object(wm) = wv else { return Err("window entry must be an object"); };
                let kind = match wm.get("kind").and_then(JsonValue::as_str) { Some("annual") => WindowKind::Annual, Some("quarterly") => WindowKind::Quarterly, _ => return Err("window kind must be annual|quarterly") };
                let receipt_digest = Digest::parse_hex(wm.get("receipt_digest").and_then(JsonValue::as_str).ok_or("window receipt_digest required")?).map_err(|_| "invalid window receipt_digest")?;
                windows.push(CoverageWindowReceipt { label: req(wm, "label")?, kind, coverage_bps: parse_u32_field(wm, "coverage_bps")?, receipt_digest });
            }
            SlotEvidence::GasBoundaryRule1 { bcv_id: req(em, "bcv_id")?, windows, min_quarter_bps: parse_u32_field(em, "min_quarter_bps")?, b7_reference_min_bps: parse_u32_field(em, "b7_reference_min_bps")?, fuel_excluded_reason }
        }
        Some("manufactured_hydraulic") => {
            let Some(JsonValue::Bool(gaslib_excluded)) = em.get("gaslib_excluded") else { return Err("gaslib_excluded bool required"); };
            SlotEvidence::ManufacturedHydraulic { benchmark_nodes: parse_u32_field(em, "benchmark_nodes")?, scale_fixture_min_nodes: parse_u32_field(em, "scale_fixture_min_nodes")?, gaslib_excluded: *gaslib_excluded, gaslib_open_id: req(em, "gaslib_open_id")?, validation_milestone: req(em, "validation_milestone")? }
        }
        Some("liquids_monthly_rule3") => {
            let evidence_digest = Digest::parse_hex(em.get("evidence_digest").and_then(JsonValue::as_str).ok_or("evidence_digest required")?).map_err(|_| "invalid evidence_digest")?;
            SlotEvidence::LiquidsMonthlyRule3 { ka_gate: req(em, "ka_gate")?, cadence_rule: req(em, "cadence_rule")?, evidence_digest }
        }
        _ => return Err("evidence.kind must be gas_boundary_rule1|manufactured_hydraulic|liquids_monthly_rule3"),
    };
    Ok(SysSlotRecord { record_id: String::new(), key, slot, version, supersedes, state, internal_name, internal_cids, decision_class, attached_opens, cut_anchor_id, evidence, notes, digest: Digest::from_bytes([0u8; 32]) })
}

#[cfg(feature = "m0")]
fn encode_sys_slot_map(rec: &fpline_ratebase::sys_slot::SysSlotRecord) -> BTreeMap<String, JsonValue> {
    use fpline_ratebase::sys_slot::{SlotEvidence, WindowKind};
    let ev = match &rec.evidence {
        SlotEvidence::GasBoundaryRule1 { bcv_id, windows, min_quarter_bps, b7_reference_min_bps, fuel_excluded_reason } => BTreeMap::from([("kind".into(), JsonValue::string("gas_boundary_rule1")), ("bcv_id".into(), JsonValue::string(bcv_id)), ("min_quarter_bps".into(), JsonValue::unsigned(u64::from(*min_quarter_bps))), ("b7_reference_min_bps".into(), JsonValue::unsigned(u64::from(*b7_reference_min_bps))), ("fuel_excluded_reason".into(), fuel_excluded_reason.as_ref().map_or(JsonValue::Null, JsonValue::string)), ("windows".into(), JsonValue::Array(windows.iter().map(|w| JsonValue::Object(BTreeMap::from([("label".into(), JsonValue::string(&w.label)), ("kind".into(), JsonValue::string(match w.kind { WindowKind::Annual => "annual", WindowKind::Quarterly => "quarterly" })), ("coverage_bps".into(), JsonValue::unsigned(u64::from(w.coverage_bps))), ("receipt_digest".into(), JsonValue::string(w.receipt_digest.to_hex()))]))).collect()))]),
        SlotEvidence::ManufacturedHydraulic { benchmark_nodes, scale_fixture_min_nodes, gaslib_excluded, gaslib_open_id, validation_milestone } => BTreeMap::from([("kind".into(), JsonValue::string("manufactured_hydraulic")), ("benchmark_nodes".into(), JsonValue::unsigned(u64::from(*benchmark_nodes))), ("scale_fixture_min_nodes".into(), JsonValue::unsigned(u64::from(*scale_fixture_min_nodes))), ("gaslib_excluded".into(), JsonValue::Bool(*gaslib_excluded)), ("gaslib_open_id".into(), JsonValue::string(gaslib_open_id)), ("validation_milestone".into(), JsonValue::string(validation_milestone))]),
        SlotEvidence::LiquidsMonthlyRule3 { ka_gate, cadence_rule, evidence_digest } => BTreeMap::from([("kind".into(), JsonValue::string("liquids_monthly_rule3")), ("ka_gate".into(), JsonValue::string(ka_gate)), ("cadence_rule".into(), JsonValue::string(cadence_rule)), ("evidence_digest".into(), JsonValue::string(evidence_digest.to_hex()))]),
    };
    BTreeMap::from([("record_id".into(), JsonValue::string(&rec.record_id)), ("slot_key".into(), JsonValue::string(&rec.key)), ("slot".into(), rec.slot.map_or(JsonValue::Null, |s| JsonValue::string(s.as_str()))), ("version".into(), JsonValue::unsigned(u64::from(rec.version))), ("supersedes".into(), rec.supersedes.as_ref().map_or(JsonValue::Null, JsonValue::string)), ("state".into(), JsonValue::string(rec.state.as_str())), ("internal_name".into(), JsonValue::string(&rec.internal_name)), ("internal_cids".into(), JsonValue::Array(rec.internal_cids.iter().map(JsonValue::string).collect())), ("decision_class".into(), JsonValue::string(&rec.decision_class)), ("attached_opens".into(), JsonValue::Array(rec.attached_opens.iter().map(JsonValue::string).collect())), ("cut_anchor_id".into(), JsonValue::string(&rec.cut_anchor_id)), ("notes".into(), JsonValue::string(&rec.notes)), ("evidence".into(), JsonValue::Object(ev)), ("digest".into(), JsonValue::string(rec.digest.to_hex()))])
}

struct GateRerunInvalidation {
    odr_id: String,
    gate_or_stage: String,
    cell_gate_seq_at_decision: Option<u64>,
    decided_at_unix: i64,
}

fn parse_opt_nonzero_digest_arg(args: &BTreeMap<String, JsonValue>, key: &str) -> Result<Option<Digest>, ()> {
    let raw = match args.get(key) {
        None | Some(JsonValue::Null) => return Ok(None),
        Some(JsonValue::String(s)) if s.trim().is_empty() => return Ok(None),
        Some(JsonValue::String(s)) => s.trim(),
        _ => return Err(()),
    };
    Digest::parse_hex(raw).ok().filter(|d| d.as_bytes() != &[0u8; 32]).map(Some).ok_or(())
}

fn gate_record_fields(r: CommittedGateRecord) -> BTreeMap<String, JsonValue> {
    BTreeMap::from([
        ("log_evidence".into(), JsonValue::string(r.log_evidence())),
        ("log_error".into(), r.log_error.map_or(JsonValue::Null, JsonValue::string)),
        ("subject".into(), JsonValue::string(&r.subject)),
        ("scope".into(), JsonValue::string(&r.scope)),
        ("verdict_digest".into(), r.verdict_digest.map_or(JsonValue::Null, |d| JsonValue::string(d.to_hex()))),
        ("witness_digest".into(), JsonValue::string(gate_witness_digest(&r).to_hex())),
        ("trace_digest".into(), JsonValue::string(r.trace_digest.to_hex())),
        ("measured_denominators".into(), JsonValue::unsigned(r.measured_denominators)),
        ("input_digests".into(), JsonValue::Array(r.input_digests.iter().map(|d| JsonValue::string(d.to_hex())).collect())),
        ("registry_digest".into(), r.registry_digest.map_or(JsonValue::Null, |d| JsonValue::string(d.to_hex()))),
        ("filing_cohort_digest".into(), r.filing_cohort_digest.map_or(JsonValue::Null, |d| JsonValue::string(d.to_hex()))),
        ("catalogue_plan_digest".into(), r.catalogue_plan_digest.map_or(JsonValue::Null, |d| JsonValue::string(d.to_hex()))),
        ("composite".into(), JsonValue::Bool(r.ratebase.is_some())),
        ("children".into(), r.children.unwrap_or(JsonValue::Null)),
        ("ratebase".into(), r.ratebase.unwrap_or(JsonValue::Null)),
        ("reason".into(), JsonValue::string(r.reason)),
        ("record_id".into(), JsonValue::string(r.record_id)),
        ("seq".into(), JsonValue::unsigned(r.seq)),
        ("gate_id".into(), JsonValue::string(r.gate_id)),
        ("stage".into(), JsonValue::string(r.stage)),
        ("commit".into(), JsonValue::string(r.commit)),
        ("build_profile".into(), JsonValue::string(r.build_profile)),
        ("outcome".into(), JsonValue::string(r.outcome_str)),
        ("claim_kind".into(), JsonValue::string(r.claim_kind.as_str())),
        ("anchor_id".into(), JsonValue::string(r.anchor_id)),
        ("anchor_digest".into(), JsonValue::string(r.anchor_digest.to_hex())),
        ("log_digest".into(), JsonValue::string(r.log_digest.to_hex())),
        ("cas_root".into(), JsonValue::string(r.cas_root)),
    ])
}
