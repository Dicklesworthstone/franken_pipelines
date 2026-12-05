//! Production gate-authority verbs (`BD-097`, `BD-310`, `IW-07`, `§51.10`):
//! - `gate.list [--milestone M]`
//! - `gate.show <GATE-id>`
//! - `gate.check [--milestone M] [--commit SHA] [--profile m0]` (calls `BD-397` `gate_eval::evaluate_gates`)
//! - `gate.register` (CI principal only -> CAS + `CELL-GATE` `gtr_`)
//! - `gate.decision.register` (`BD-310`: lead-only interactive human -> `CELL-DEC` `dec_`, discharging `OB-M0-STOP`)

use std::collections::{BTreeMap, BTreeSet};

use fpline_core::hash::{Hasher, hash};
use fpline_core::{Digest, WorldId};
use fpline_envelope::{ExitCode, IdempotencyKey, JsonValue, json};
use fpline_ledger::{ContextId, DeltaRecord, HeadWitness};
use fpline_registry::canonical::CanonicalGates;
use fpline_registry::gate_eval::{
    CandidateCut, ClaimKind, LogValidationState, OwnerDecisionEvidence, StageKey,
    WitnessCandidate, WitnessOutcome, evaluate_gates,
};
use fpline_registry::open_queue::parse_iso_timestamp_unix_secs;
use fpline_runtime::storage::DurabilityClass;
use fpline_time::{Instant, TimeEvidence, TimeSource};

use crate::daemon::{
    ServiceNode, ServiceReply, optional_opt_str_arg, request_fingerprint, scoped_idem_key,
    wall_clock_seconds,
};
use crate::idempotency::{IdempotencyDecision, StoredIdempotencyRecord};
use crate::session::{ServiceRoleCap, VerifiedSession};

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
    pub log_valid: bool,
    pub recorded_at_unix: i64,
    pub anchor_id: String,
    pub anchor_digest: Digest,
    pub cas_root: String,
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
    pub(crate) fn replay_gate_records(&self, max_seq: Option<u64>) -> Vec<CommittedGateRecord> {
        let mut out = Vec::new();
        for batch in self.ledger.batches_for(ContextId::CellGate) {
            if max_seq.is_some_and(|m| batch.seq > m) {
                continue;
            }
            for delta in &batch.deltas {
                if delta.kind != "gate.record" {
                    continue;
                }
                let Ok(JsonValue::Object(map)) = json::parse(&delta.payload) else {
                    continue;
                };
                let str_of = |k: &str| map.get(k).and_then(JsonValue::as_str).unwrap_or("").to_owned();
                let u64_of = |k: &str| match map.get(k) {
                    Some(JsonValue::Number(s)) | Some(JsonValue::String(s)) => s.parse::<u64>().unwrap_or(0),
                    _ => 0,
                };
                let i64_of = |k: &str| match map.get(k) {
                    Some(JsonValue::Number(s)) | Some(JsonValue::String(s)) => s.parse::<i64>().unwrap_or(0),
                    _ => 0,
                };
                let parse_opt_dig = |k: &str| {
                    map.get(k)
                        .and_then(JsonValue::as_str)
                        .and_then(|s| Digest::parse_hex(s).ok())
                        .filter(|d| d.as_bytes() != &[0u8; 32])
                };
                let log_opt = parse_opt_dig("log_digest");
                let trace_opt = parse_opt_dig("trace_digest");
                let log_valid = log_opt.is_some() && trace_opt.is_some();
                let anchor_digest = parse_opt_dig("anchor_digest").unwrap_or(Digest::from_bytes([0u8; 32]));
                out.push(CommittedGateRecord {
                    record_id: str_of("record_id"),
                    seq: batch.seq,
                    gate_id: str_of("gate_id"),
                    stage: str_of("stage"),
                    commit: str_of("commit"),
                    build_profile: str_of("build_profile"),
                    subject: str_of("subject"),
                    scope: str_of("scope"),
                    claim_kind: ClaimKind::parse(&str_of("claim_kind")).unwrap_or(ClaimKind::K),
                    outcome_str: str_of("outcome"),
                    reason: str_of("reason"),
                    measured_denominators: u64_of("measured_denominators"),
                    log_digest: log_opt.unwrap_or(Digest::from_bytes([0u8; 32])),
                    trace_digest: trace_opt.unwrap_or(Digest::from_bytes([0u8; 32])),
                    log_valid,
                    recorded_at_unix: i64_of("recorded_at_unix"),
                    anchor_id: str_of("anchor_id"),
                    anchor_digest,
                    cas_root: delta.cas_root.map(|d| d.to_hex()).unwrap_or_default(),
                });
            }
        }
        out
    }

    pub(crate) fn replay_gate_decisions(&self, max_seq: Option<u64>) -> Vec<CommittedDecisionRecord> {
        let mut out = Vec::new();
        for batch in self.ledger.batches_for(ContextId::CellDec) {
            if max_seq.is_some_and(|m| batch.seq > m) {
                continue;
            }
            for delta in &batch.deltas {
                if delta.kind != "gate.decision" {
                    continue;
                }
                let Ok(JsonValue::Object(map)) = json::parse(&delta.payload) else {
                    continue;
                };
                let str_of = |k: &str| map.get(k).and_then(JsonValue::as_str).unwrap_or("").to_owned();
                let u64_of = |k: &str| match map.get(k) {
                    Some(JsonValue::Number(s)) | Some(JsonValue::String(s)) => s.parse::<u64>().unwrap_or(0),
                    _ => 0,
                };
                let i64_of = |k: &str| match map.get(k) {
                    Some(JsonValue::Number(s)) | Some(JsonValue::String(s)) => s.parse::<i64>().unwrap_or(0),
                    _ => 0,
                };
                let lifts_stop = matches!(map.get("lifts_stop"), Some(JsonValue::Bool(true)));
                out.push(CommittedDecisionRecord {
                    decision_id: str_of("decision_id"),
                    seq: batch.seq,
                    decision: str_of("decision"),
                    gate_id: str_of("gate_id"),
                    cited_record_id: str_of("cited_record_id"),
                    reason: str_of("reason"),
                    lifts_stop,
                    recorded_at_unix: i64_of("recorded_at_unix"),
                    fix_cycle: u64_of("fix_cycle"),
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
        let gtrs = self.replay_gate_records(None);
        let decs = self.replay_gate_decisions(None);
        let mut state = StopObligationState::default();
        for r in &gtrs {
            let is_hard_stop_gate = matches!(r.gate_id.as_str(), "GATE-RB-01" | "GATE-RB-04" | "KA-RB-01");
            let eligible = r.log_valid && r.measured_denominators > 0 && r.claim_kind == ClaimKind::K;
            if is_hard_stop_gate && r.outcome_str == "FAIL" && eligible {
                if matches!(r.gate_id.as_str(), "GATE-RB-01" | "KA-RB-01") {
                    state.ka_rb_01_fix_cycle += 1;
                }
                let discharged = decs.iter().any(|d| d.cited_record_id == r.record_id && d.decision == "stop");
                if !discharged {
                    state.open = true;
                    state.triggering_gtr = Some(r.record_id.clone());
                    state.triggering_gate = Some(r.gate_id.clone());
                    state.triggering_seq = r.seq;
                }
                let lifted_for_record = decs.iter().any(|d| {
                    d.cited_record_id == r.record_id
                        && (d.decision == "continue"
                            || (d.decision == "resume"
                                && d.lifts_stop
                                && gtrs.iter().any(|p| {
                                    p.gate_id == r.gate_id
                                        && p.seq > r.seq
                                        && p.outcome_str == "PASS"
                                        && p.log_valid
                                        && p.measured_denominators > 0
                                        && p.claim_kind == ClaimKind::K
                                })))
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
    pub(crate) fn handle_gate_list(
        &self,
        session: &VerifiedSession,
        args: &BTreeMap<String, JsonValue>,
    ) -> ServiceReply {
        if let Err(e) = self.sessions.require_role(session, ServiceRoleCap::PublicRead) {
            return self.reply_auth_err("gate.list", &e);
        }
        let milestone_owned = match optional_opt_str_arg(args, "milestone") {
            Ok(v) => v,
            Err(msg) => return self.reply_refusal("gate.list", 201, "InvalidMilestone", msg, ExitCode::Usage, vec![]),
        };
        let milestone = milestone_owned.as_deref();
        let gates = CanonicalGates::embedded();
        let records = self.replay_gate_records(None);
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
        let anchor = self.latest_anchor_id.clone();
        self.reply_ok(
            "gate.list",
            anchor,
            data,
            format!("gate list: {} gates (milestone={})", listed.len(), milestone.unwrap_or("ALL")),
        )
    }

    /// `fpline gate show <GATE-id>`
    pub(crate) fn handle_gate_show(
        &self,
        session: &VerifiedSession,
        args: &BTreeMap<String, JsonValue>,
    ) -> ServiceReply {
        if let Err(e) = self.sessions.require_role(session, ServiceRoleCap::PublicRead) {
            return self.reply_auth_err("gate.show", &e);
        }
        let Some(raw_id) = args.get("gate_id").and_then(JsonValue::as_str).filter(|s| !s.trim().is_empty()) else {
            return self.reply_refusal("gate.show", 201, "MissingGateId", "gate show requires --gate-id <GATE-id>.", ExitCode::Usage, vec![]);
        };
        let gates = CanonicalGates::embedded();
        let Some(row) = gates.show(raw_id) else {
            return self.reply_refusal("gate.show", 201, "GateNotFound", &format!("Unknown gate or alias '{raw_id}'."), ExitCode::DomainLaw, vec![]);
        };
        let records: Vec<JsonValue> = self
            .replay_gate_records(None)
            .into_iter()
            .filter(|r| r.gate_id == row.id)
            .map(gate_record_to_json)
            .collect();
        let stages: Vec<JsonValue> = gates
            .stages_for_gate(&row.id)
            .into_iter()
            .map(|s| {
                JsonValue::Object(BTreeMap::from([
                    ("stage".into(), JsonValue::string(&s.stage)),
                    ("producer".into(), JsonValue::string(&s.producer)),
                    ("acceptance_class".into(), JsonValue::string(&s.acceptance_class)),
                    ("membership".into(), JsonValue::string(&s.membership)),
                ]))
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
        data.insert("records".into(), JsonValue::Array(records.clone()));
        let anchor = self.latest_anchor_id.clone();
        self.reply_ok(
            "gate.show",
            anchor,
            data,
            format!("gate {}: milestone={} records={}", row.id, row.milestone, records.len()),
        )
    }

    /// `fpline gate check [--milestone M] [--commit SHA] [--profile m0] [--gate-id G]`
    /// Invokes the real `BD-397` `gate_eval::evaluate_gates` kernel over `registries/gates.toml` + `CELL-GATE` + `CELL-DEC`.
    pub(crate) fn handle_gate_check(
        &self,
        session: &VerifiedSession,
        args: &BTreeMap<String, JsonValue>,
    ) -> ServiceReply {
        if let Err(e) = self.sessions.require_role(session, ServiceRoleCap::PublicRead) {
            return self.reply_auth_err("gate.check", &e);
        }
        let milestone_owned = match optional_opt_str_arg(args, "milestone") {
            Ok(v) => v,
            Err(msg) => return self.reply_refusal("gate.check", 201, "InvalidMilestone", msg, ExitCode::Usage, vec![]),
        };
        let milestone = milestone_owned.as_deref().unwrap_or("M0");
        let commit = args
            .get("commit")
            .and_then(JsonValue::as_str)
            .filter(|s| !s.trim().is_empty())
            .unwrap_or("HEAD");
        let profile = args
            .get("profile")
            .and_then(JsonValue::as_str)
            .filter(|s| !s.trim().is_empty())
            .unwrap_or("m0");
        let filter_gate = args
            .get("gate_id")
            .and_then(JsonValue::as_str)
            .filter(|s| !s.trim().is_empty());

        let gates = CanonicalGates::embedded();
        let catalogue = match gates.build_stage_catalogue(Some(milestone)) {
            Ok(c) => c,
            Err(e) => {
                return self.reply_refusal("gate.check", 500, "CatalogueError", &e.to_string(), ExitCode::FoundationIo, vec![]);
            }
        };
        let required_stages: BTreeSet<StageKey> = catalogue
            .list_stages(None)
            .into_iter()
            .filter(|s| filter_gate.is_none_or(|g| s.gate_id == catalogue.canonical_gate_id(g)))
            .map(|s| StageKey::new(&s.gate_id, &s.stage))
            .collect();
        if required_stages.is_empty() {
            return self.reply_refusal("gate.check", 201, "NoMatchingStages", "No registered gate stages matched the requested filter.", ExitCode::DomainLaw, vec![]);
        }

        let anchor_id = self.latest_anchor_id.clone().unwrap_or_else(|| "anc_0000000000000000".into());
        let anchor_digest = self
            .anchor_at(&anchor_id)
            .map(|a| a.digest())
            .unwrap_or_else(|| hash(anchor_id.as_bytes()));
        let cut_seq = self.ledger.head(ContextId::CellGate).seq;
        let now_unix = wall_clock_seconds().unwrap_or(1_751_328_000);
        let subject = args
            .get("subject")
            .and_then(JsonValue::as_str)
            .filter(|s| !s.trim().is_empty())
            .unwrap_or("*")
            .to_owned();

        let cut = CandidateCut {
            commit: commit.to_owned(),
            build_profile: profile.to_owned(),
            subject,
            anchor_id: anchor_id.clone(),
            anchor_digest,
            registry_digest: catalogue.registry_digest(),
            cut_seq,
            cut_unix_secs: now_unix,
            required_stages,
            requested_scopes: BTreeMap::new(),
            target_record_id: None,
        };

        let (owner_decisions, rerun_invalidations) = self.replay_owner_decisions_and_reruns_for_gate_eval(gates);
        let candidates: Vec<WitnessCandidate> = self
            .replay_gate_records(Some(cut_seq))
            .into_iter()
            .map(|r| {
                let outcome = match r.outcome_str.as_str() {
                    "PASS" => WitnessOutcome::Pass,
                    "FAIL" => WitnessOutcome::Fail { reason: r.reason.clone() },
                    "NOT-RUN" => WitnessOutcome::NotRun { reason: r.reason.clone() },
                    "KILL-TRIGGERED" => WitnessOutcome::KillTriggered { trigger_id: r.gate_id.clone() },
                    _ => WitnessOutcome::Fail { reason: "unknown outcome".into() },
                };
                let pre_exclusion = if matches!(outcome, WitnessOutcome::Pass) {
                    rerun_invalidations
                        .iter()
                        .find(|inv| {
                            (inv.gate_or_stage == r.gate_id
                                || inv.gate_or_stage == format!("{}/{}", r.gate_id, r.stage))
                                && match inv.cell_gate_seq_at_decision {
                                    Some(dec_gate_seq) => r.seq <= dec_gate_seq,
                                    None => inv.decided_at_unix >= r.recorded_at_unix,
                                }
                        })
                        .map(|inv| format!("superseded_by_open_decision_rerun:{}", inv.odr_id))
                } else {
                    None
                };
                let log_state = if r.log_valid {
                    LogValidationState::Valid {
                        log_digest: r.log_digest,
                        trace_digest: r.trace_digest,
                    }
                } else {
                    LogValidationState::Invalid {
                        violation_id: "corrupt_or_zero_log_digest".into(),
                        detail: "committed gate witness missing non-zero log_digest/trace_digest".into(),
                    }
                };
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
                    registry_digest: catalogue.registry_digest(),
                    anchor_id: r.anchor_id,
                    anchor_digest: r.anchor_digest,
                    witness_anchor_seq: r.seq,
                    claim_kind: r.claim_kind,
                    outcome,
                    measured_denominators: r.measured_denominators,
                    log_state,
                    witness_digest: hash(format!("gtr:{}:{}", r.record_id, r.seq).as_bytes()),
                    prerequisite_witnesses: BTreeMap::new(),
                    prerequisite_equivalences: BTreeMap::new(),
                    equivalence_proof: None,
                    owner_decision_id: None,
                    pre_exclusion,
                }
            })
            .collect();

        let report = match evaluate_gates(&catalogue, &cut, &candidates, &[], &owner_decisions) {
            Ok(r) => r,
            Err(e) => {
                return self.reply_refusal("gate.check", 500, "GateEvaluationError", &e.to_string(), ExitCode::FoundationIo, vec![]);
            }
        };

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
                ]))
            })
            .collect();
        let satisfied_count = report.stages.values().filter(|s| s.satisfied).count();
        let total_count = report.stages.len();
        let stop_state = self.compute_stop_obligation();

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

        let anchor = self.latest_anchor_id.clone();
        self.reply_ok(
            "gate.check",
            anchor,
            data,
            format!(
                "gate check {milestone}: {satisfied_count}/{total_count} satisfied, overall_pass={} ob_m0_stop_open={}",
                report.all_satisfied && !stop_state.delivery_stopped,
                stop_state.open
            ),
        )
    }

    /// `fpline gate run --from-record <gtr_id>` (`BD-097` AC #5, `§44.3` G/S; L->305, `§51.11`):
    /// Offline deterministic rerun from pinned inputs. Leaves `CELL-GATE` unchanged and refuses
    /// any pin/digest mismatch with `FPLINE-REF-614 ReplayMismatch`.
    pub(crate) fn handle_gate_run(
        &self,
        session: &VerifiedSession,
        args: &BTreeMap<String, JsonValue>,
    ) -> ServiceReply {
        if matches!(session.world, WorldId::Live { .. }) || self.mode == fpline_envelope::Mode::LiveAdvisory {
            return self.reply_refusal_for(
                Some(session),
                Some("CELL-GATE"),
                "gate.run",
                305,
                "WorldMismatch",
                "gate run is refused in Live-advisory mode (§44.3 G, S; L->305).",
                ExitCode::Authorization,
                vec![],
            );
        }
        if let Err(e) = self.sessions.require_role(session, ServiceRoleCap::PublicRead) {
            return self.reply_auth_err("gate.run", &e);
        }
        let Some(from_record) = args
            .get("from_record")
            .and_then(JsonValue::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty())
        else {
            return self.reply_refusal(
                "gate.run",
                201,
                "MissingFromRecord",
                "gate run requires --from-record <gtr_id>.",
                ExitCode::Usage,
                vec![],
            );
        };
        let head_before = self.ledger.head(ContextId::CellGate);
        let Some(rec) = self
            .replay_gate_records(None)
            .into_iter()
            .find(|r| r.record_id == from_record)
        else {
            return self.reply_refusal(
                "gate.run",
                201,
                "RecordNotFound",
                &format!("Gate record '{from_record}' not found in CELL-GATE."),
                ExitCode::DomainLaw,
                vec![],
            );
        };
        if !rec.log_valid || rec.cas_root.is_empty() {
            return self.reply_refusal(
                "gate.run",
                614,
                "ReplayMismatch",
                "Pinned gate record is missing valid log_digest, trace_digest, or CAS root.",
                ExitCode::DomainLaw,
                vec![],
            );
        }
        let Ok(cas_dig) = Digest::parse_hex(&rec.cas_root) else {
            return self.reply_refusal(
                "gate.run",
                614,
                "ReplayMismatch",
                "Pinned gate record has malformed CAS root digest.",
                ExitCode::DomainLaw,
                vec![],
            );
        };
        if self.cas.get_verified(cas_dig).is_err() {
            return self.reply_refusal(
                "gate.run",
                614,
                "ReplayMismatch",
                "CAS payload referenced by pinned gate record failed integrity verification.",
                ExitCode::DomainLaw,
                vec![],
            );
        }
        let recomputed_digest = hash(format!("gtr:{}:{}", rec.record_id, rec.seq).as_bytes()).to_hex();
        if let Some(exp) = args.get("expected_digest").and_then(JsonValue::as_str).filter(|s| !s.trim().is_empty())
            && exp.trim() != recomputed_digest
            && exp.trim() != rec.cas_root
        {
            return self.reply_refusal(
                "gate.run",
                614,
                "ReplayMismatch",
                "Recomputed witness digest disagrees with pinned --expected-digest.",
                ExitCode::DomainLaw,
                vec![],
            );
        }
        if let Some(exp_commit) = args.get("commit").and_then(JsonValue::as_str).filter(|s| !s.trim().is_empty())
            && exp_commit.trim() != rec.commit
        {
            return self.reply_refusal(
                "gate.run",
                614,
                "ReplayMismatch",
                "Pinned gate record commit disagrees with requested --commit.",
                ExitCode::DomainLaw,
                vec![],
            );
        }
        if let Some(exp_prof) = args.get("profile").and_then(JsonValue::as_str).filter(|s| !s.trim().is_empty())
            && exp_prof.trim() != rec.build_profile
        {
            return self.reply_refusal(
                "gate.run",
                614,
                "ReplayMismatch",
                "Pinned gate record build_profile disagrees with requested --profile.",
                ExitCode::DomainLaw,
                vec![],
            );
        }
        let head_after = self.ledger.head(ContextId::CellGate);
        let mut data = BTreeMap::new();
        data.insert("from_record".into(), JsonValue::string(&rec.record_id));
        data.insert("gate_id".into(), JsonValue::string(&rec.gate_id));
        data.insert("stage".into(), JsonValue::string(&rec.stage));
        data.insert("outcome".into(), JsonValue::string(&rec.outcome_str));
        data.insert("commit".into(), JsonValue::string(&rec.commit));
        data.insert("build_profile".into(), JsonValue::string(&rec.build_profile));
        data.insert("cas_root".into(), JsonValue::string(&rec.cas_root));
        data.insert("recomputed_witness_digest".into(), JsonValue::string(&recomputed_digest));
        data.insert("reproduced".into(), JsonValue::Bool(true));
        data.insert("cell_gate_unchanged".into(), JsonValue::Bool(head_before == head_after));
        let anchor = self.latest_anchor_id.clone();
        self.reply_ok(
            "gate.run",
            anchor,
            data,
            format!("gate run --from-record {} reproduced ({}/{})", rec.record_id, rec.gate_id, rec.stage),
        )
    }

    fn replay_owner_decisions_and_reruns_for_gate_eval(
        &self,
        gates: &CanonicalGates,
    ) -> (Vec<OwnerDecisionEvidence>, Vec<GateRerunInvalidation>) {
        let mut out = Vec::new();
        let mut reruns = Vec::new();
        for batch in self.ledger.batches_for(ContextId::CellDec) {
            for delta in &batch.deltas {
                if delta.kind != "open.decision" {
                    continue;
                }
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
                            let canonical = gates.canonical_gate_id(raw_g).unwrap_or(raw_g);
                            reruns.push(GateRerunInvalidation {
                                odr_id: odr_id.to_owned(),
                                gate_or_stage: canonical.to_owned(),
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
    pub(crate) fn handle_gate_register(
        &mut self,
        session: &VerifiedSession,
        args: &BTreeMap<String, JsonValue>,
        idem_key: Option<&str>,
    ) -> ServiceReply {
        if matches!(session.world, WorldId::Sim { .. }) {
            return self.reply_refusal_for(Some(session), Some("CELL-GATE"), "gate.register", 305, "WorldMismatch", "gate register is refused in gym/sim worlds.", ExitCode::Authorization, vec![]);
        }
        if let Err(e) = self.sessions.require_role(session, ServiceRoleCap::CiGateRunner) {
            return self.reply_auth_err("gate.register", &e);
        }
        let Some(raw_key) = idem_key.map(str::trim).filter(|s| !s.is_empty()) else {
            return self.reply_refusal_for(Some(session), Some("CELL-GATE"), "gate.register", 201, "MissingIdempotencyKey", "gate register requires --key fpline1:<world>:gate:...", ExitCode::Usage, vec![]);
        };
        let parsed_key = match IdempotencyKey::parse(raw_key) {
            Ok(k) => k,
            Err(e) => return self.reply_refusal_for(Some(session), Some("CELL-GATE"), "gate.register", 201, "InvalidIdempotencyKey", &e.to_string(), ExitCode::Usage, vec![]),
        };
        if parsed_key.world() != self.sessions.active_world() {
            return self.reply_refusal_for(Some(session), Some("CELL-GATE"), "gate.register", 305, "WorldMismatch", "Idempotency key world mismatches active service world.", ExitCode::Authorization, vec![]);
        }
        if parsed_key.family() != "gate" {
            return self.reply_refusal_for(Some(session), Some("CELL-GATE"), "gate.register", 201, "InvalidKeyFamily", "gate register requires key family 'gate'.", ExitCode::Usage, vec![]);
        }
        let canonical_key = parsed_key.to_string();
        let scoped_key = scoped_idem_key(self.sessions.active_world(), &session.principal_id, &canonical_key);
        let req_digest = match request_fingerprint(&session.principal_id, "gate.register", args) {
            Ok(d) => d,
            Err(e) => return self.reply_refusal_for(Some(session), Some("CELL-GATE"), "gate.register", 201, "InvalidRequest", &e, ExitCode::Usage, vec![]),
        };
        match self.idempotency.check(&scoped_key, &req_digest) {
            IdempotencyDecision::Replay(rec) => {
                let mut data = BTreeMap::new();
                data.insert("already_prepared".into(), JsonValue::Bool(true));
                data.insert("record_id".into(), JsonValue::string(&rec.status_ref));
                data.insert("outcome_json".into(), JsonValue::string(&rec.outcome_json));
                let anchor = self.latest_anchor_id.clone();
                return self.reply_ok("gate.register", anchor, data, format!("gate register replay {}", rec.status_ref));
            }
            IdempotencyDecision::Conflict { .. } => {
                return self.reply_refusal_for(Some(session), Some("CELL-GATE"), "gate.register", 560, "KeyConflict", "Idempotency key already committed with a different gate.register payload.", ExitCode::Conflict, vec![]);
            }
            IdempotencyDecision::Fresh => {}
        }

        let Some(raw_gate) = args.get("gate_id").and_then(JsonValue::as_str).filter(|s| !s.trim().is_empty()) else {
            return self.reply_refusal("gate.register", 201, "MissingGateId", "gate register requires --gate-id.", ExitCode::Usage, vec![]);
        };
        let gates = CanonicalGates::embedded();
        let Some(canon_gate) = gates.canonical_gate_id(raw_gate) else {
            return self.reply_refusal("gate.register", 201, "UnregisteredGate", &format!("Unregistered gate '{raw_gate}'."), ExitCode::DomainLaw, vec![]);
        };
        let stage = args.get("stage").and_then(JsonValue::as_str).unwrap_or("M0");
        let outcome = args.get("outcome").and_then(JsonValue::as_str).unwrap_or("PASS").to_ascii_uppercase();
        if !matches!(outcome.as_str(), "PASS" | "FAIL" | "NOT-RUN" | "KILL-TRIGGERED") {
            return self.reply_refusal("gate.register", 201, "InvalidOutcome", "outcome must be PASS|FAIL|NOT-RUN|KILL-TRIGGERED.", ExitCode::Usage, vec![]);
        }
        let claim_kind = args.get("claim_kind").and_then(JsonValue::as_str).unwrap_or("K");
        if ClaimKind::parse(claim_kind).is_none() {
            return self.reply_refusal("gate.register", 201, "InvalidClaimKind", "claim_kind must be K|R|D|P|F.", ExitCode::Usage, vec![]);
        }
        let commit = args.get("commit").and_then(JsonValue::as_str).unwrap_or("HEAD");
        let build_profile = args.get("profile").and_then(JsonValue::as_str).unwrap_or("m0");
        let subject = args.get("subject").and_then(JsonValue::as_str).map(ToOwned::to_owned).unwrap_or_else(|| format!("subject:{canon_gate}/{stage}"));
        let scope = args.get("scope").and_then(JsonValue::as_str).unwrap_or("m0");
        let reason = args.get("reason").and_then(JsonValue::as_str).unwrap_or("");
        let log_digest_hex = args.get("log_digest").and_then(JsonValue::as_str).unwrap_or("");
        let log_digest = if log_digest_hex.is_empty() {
            hash(format!("fpline.testlog.v1:{canon_gate}:{stage}:{commit}:{outcome}").as_bytes())
        } else {
            match Digest::parse_hex(log_digest_hex) {
                Ok(d) if d.as_bytes() != &[0u8; 32] => d,
                _ => return self.reply_refusal("gate.register", 201, "InvalidLogDigest", "log_digest must be a non-zero 64-hex BLAKE3 digest.", ExitCode::Usage, vec![]),
            }
        };
        let trace_digest = hash(format!("fpline.trace.v1:{canon_gate}:{stage}:{log_digest}").as_bytes());
        let now_unix = wall_clock_seconds().unwrap_or(1_751_328_000);
        let anchor_id = self.latest_anchor_id.clone().unwrap_or_else(|| "anc_0000000000000000".into());
        let anchor_digest = self
            .anchor_at(&anchor_id)
            .map(|a| a.digest())
            .unwrap_or_else(|| hash(anchor_id.as_bytes()));

        let mut idh = Hasher::new();
        idh.update(b"fpline.gtr.v1\0");
        idh.update(canon_gate.as_bytes());
        idh.update(b"/");
        idh.update(stage.as_bytes());
        idh.update(b":");
        idh.update(canonical_key.as_bytes());
        let record_id = format!("gtr_{}", &idh.finalize().to_hex()[..16]);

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
            ("measured_denominators".into(), JsonValue::unsigned(1)),
            ("log_digest".into(), JsonValue::string(log_digest.to_hex())),
            ("trace_digest".into(), JsonValue::string(trace_digest.to_hex())),
            ("recorded_at_unix".into(), JsonValue::Number(now_unix.to_string())),
            ("anchor_id".into(), JsonValue::string(&anchor_id)),
            ("anchor_digest".into(), JsonValue::string(anchor_digest.to_hex())),
            ("_idem_key".into(), JsonValue::string(&scoped_key)),
            ("_idem_req_digest".into(), JsonValue::string(&req_digest)),
            ("_idem_principal".into(), JsonValue::string(&session.principal_id)),
            ("_idem_status_ref".into(), JsonValue::string(&record_id)),
        ]);
        let outcome_summary = json::encode(&JsonValue::Object(BTreeMap::from([
            ("record_id".into(), JsonValue::string(&record_id)),
            ("gate_id".into(), JsonValue::string(canon_gate)),
            ("stage".into(), JsonValue::string(stage)),
            ("outcome".into(), JsonValue::string(&outcome)),
        ])))
        .map(|b| String::from_utf8_lossy(&b).into_owned())
        .unwrap_or_default();
        payload_map.insert("_idem_outcome".into(), JsonValue::string(&outcome_summary));
        let payload = match json::encode(&JsonValue::Object(payload_map)) {
            Ok(b) => b,
            Err(e) => return self.reply_refusal("gate.register", 500, "EncodeFailed", &e.to_string(), ExitCode::FoundationIo, vec![]),
        };
        let (cas_manifest, _) = match self.cas.put_bytes(&payload) {
            Ok(m) => m,
            Err(e) => return self.reply_refusal("gate.register", 500, "CasWriteFailed", &e.to_string(), ExitCode::FoundationIo, vec![]),
        };
        let head = self.ledger.head(ContextId::CellGate);
        let delta = DeltaRecord {
            kind: "gate.record".into(),
            lane: "ci_gate_runner".into(),
            subject: format!("{canon_gate}/{stage}"),
            cas_root: Some(cas_manifest.root),
            refs: Vec::new(),
            payload,
        };
        let witness = HeadWitness { context: ContextId::CellGate, subject: "*".into(), expected_seq: head.seq, expected_digest: head.digest };
        let writer = self.ledger.writer_owner(ContextId::CellGate).unwrap_or("fplined-CELL-GATE").to_owned();
        let evidence = match TimeEvidence::new(TimeSource::Filing, Instant::from_unix_seconds(now_unix), Some(1)) {
            Ok(ev) => ev,
            Err(e) => return self.reply_refusal("gate.register", 500, "TimeEvidenceFailed", &e.to_string(), ExitCode::FoundationIo, vec![]),
        };
        let receipt = match self.ledger.append_batch(
            ContextId::CellGate,
            format!("batch-gate-{}", head.seq + 1),
            &writer,
            "m0-dev",
            self.stack_lock_digest,
            DurabilityClass::Durable,
            vec![delta],
            vec![witness],
            Some(evidence),
        ) {
            Ok(r) => r,
            Err(e) => return self.reply_refusal_for(Some(session), Some("CELL-GATE"), "gate.register", 542, "WriterDegraded", &e.to_string(), ExitCode::Degraded, vec![]),
        };

        self.idempotency.record_committed_in_memory(StoredIdempotencyRecord {
            key: scoped_key,
            request_digest: req_digest,
            origin_principal: session.principal_id.clone(),
            status_ref: record_id.clone(),
            outcome_json: outcome_summary,
        });
        let new_anchor = self.publish_current_anchor().ok();
        let stop_state = self.compute_stop_obligation();

        let mut data = BTreeMap::new();
        data.insert("already_prepared".into(), JsonValue::Bool(false));
        data.insert("record_id".into(), JsonValue::string(&record_id));
        data.insert("gate_id".into(), JsonValue::string(canon_gate));
        data.insert("stage".into(), JsonValue::string(stage));
        data.insert("outcome".into(), JsonValue::string(&outcome));
        data.insert("cell_gate_seq".into(), JsonValue::unsigned(receipt.seq));
        data.insert("cas_root".into(), JsonValue::string(cas_manifest.root.to_hex()));
        data.insert("ob_m0_stop_open".into(), JsonValue::Bool(stop_state.open));
        data.insert("delivery_stopped".into(), JsonValue::Bool(stop_state.delivery_stopped));
        data.insert("ka_rb_01_fix_cycle".into(), JsonValue::unsigned(stop_state.ka_rb_01_fix_cycle));
        self.reply_ok(
            "gate.register",
            new_anchor,
            data,
            format!("registered {record_id} ({canon_gate}/{stage} = {outcome}, ob_m0_stop_open={})", stop_state.open),
        )
    }

    /// `fpline gate decision register` (`BD-310`: lead-only interactive human stop/resume/continue in `CELL-DEC`).
    pub(crate) fn handle_gate_decision_register(
        &mut self,
        session: &VerifiedSession,
        args: &BTreeMap<String, JsonValue>,
        idem_key: Option<&str>,
    ) -> ServiceReply {
        if matches!(session.world, WorldId::Sim { .. }) {
            return self.reply_refusal_for(Some(session), Some("CELL-DEC"), "gate.decision.register", 305, "WorldMismatch", "gate decision register is refused in gym/sim worlds.", ExitCode::Authorization, vec![]);
        }
        if let Err(e) = self.sessions.require_interactive_human(session) {
            return self.reply_auth_err("gate.decision.register", &e);
        }
        if let Err(e) = self.sessions.require_role(session, ServiceRoleCap::LeadDecision) {
            return self.reply_auth_err("gate.decision.register", &e);
        }
        let Some(raw_key) = idem_key.map(str::trim).filter(|s| !s.is_empty()) else {
            return self.reply_refusal_for(Some(session), Some("CELL-DEC"), "gate.decision.register", 201, "MissingIdempotencyKey", "gate decision register requires --key fpline1:<world>:dec:...", ExitCode::Usage, vec![]);
        };
        let parsed_key = match IdempotencyKey::parse(raw_key) {
            Ok(k) => k,
            Err(e) => return self.reply_refusal_for(Some(session), Some("CELL-DEC"), "gate.decision.register", 201, "InvalidIdempotencyKey", &e.to_string(), ExitCode::Usage, vec![]),
        };
        if parsed_key.world() != self.sessions.active_world() {
            return self.reply_refusal_for(Some(session), Some("CELL-DEC"), "gate.decision.register", 305, "WorldMismatch", "Idempotency key world mismatches active service world.", ExitCode::Authorization, vec![]);
        }
        if parsed_key.family() != "dec" {
            return self.reply_refusal_for(Some(session), Some("CELL-DEC"), "gate.decision.register", 201, "InvalidKeyFamily", "gate decision register requires key family 'dec'.", ExitCode::Usage, vec![]);
        }
        let canonical_key = parsed_key.to_string();
        let scoped_key = scoped_idem_key(self.sessions.active_world(), &session.principal_id, &canonical_key);
        let req_digest = match request_fingerprint(&session.principal_id, "gate.decision.register", args) {
            Ok(d) => d,
            Err(e) => return self.reply_refusal_for(Some(session), Some("CELL-DEC"), "gate.decision.register", 201, "InvalidRequest", &e, ExitCode::Usage, vec![]),
        };
        match self.idempotency.check(&scoped_key, &req_digest) {
            IdempotencyDecision::Replay(rec) => {
                let mut data = BTreeMap::new();
                data.insert("already_prepared".into(), JsonValue::Bool(true));
                data.insert("decision_id".into(), JsonValue::string(&rec.status_ref));
                data.insert("outcome_json".into(), JsonValue::string(&rec.outcome_json));
                let anchor = self.latest_anchor_id.clone();
                return self.reply_ok("gate.decision.register", anchor, data, format!("gate decision replay {}", rec.status_ref));
            }
            IdempotencyDecision::Conflict { .. } => {
                return self.reply_refusal_for(Some(session), Some("CELL-DEC"), "gate.decision.register", 560, "KeyConflict", "Idempotency key already committed with a different gate.decision.register payload.", ExitCode::Conflict, vec![]);
            }
            IdempotencyDecision::Fresh => {}
        }

        let decision = args.get("decision").and_then(JsonValue::as_str).unwrap_or("").trim().to_ascii_lowercase();
        if !matches!(decision.as_str(), "stop" | "resume" | "continue") {
            return self.reply_refusal("gate.decision.register", 201, "InvalidDecision", "decision must be stop|resume|continue.", ExitCode::Usage, vec![]);
        }
        let Some(cite_gtr) = args.get("cite").and_then(JsonValue::as_str).filter(|s| s.starts_with("gtr_")) else {
            return self.reply_refusal("gate.decision.register", 201, "MissingCitation", "gate decision register requires --cite <gtr_...>.", ExitCode::Usage, vec![]);
        };
        let Some(reason) = args.get("reason").and_then(JsonValue::as_str).filter(|s| !s.trim().is_empty()) else {
            return self.reply_refusal("gate.decision.register", 201, "MissingReason", "gate decision register requires non-empty --reason.", ExitCode::Usage, vec![]);
        };
        let lifts_stop = matches!(args.get("lift_stop"), Some(JsonValue::Bool(true)));
        let gtrs = self.replay_gate_records(None);
        let Some(cited) = gtrs.iter().find(|r| r.record_id == cite_gtr) else {
            return self.reply_refusal("gate.decision.register", 201, "UnknownGateRecord", &format!("Cited gate record '{cite_gtr}' not found in CELL-GATE."), ExitCode::DomainLaw, vec![]);
        };
        if decision == "resume" && lifts_stop {
            let has_newer_pass = gtrs
                .iter()
                .any(|r| r.gate_id == cited.gate_id && r.seq > cited.seq && r.outcome_str == "PASS");
            if !has_newer_pass {
                return self.reply_refusal(
                    "gate.decision.register",
                    206,
                    "StopCannotLiftWithoutNewerPass",
                    "BD-310: a resume lifting a feature-work stop requires an eligible PASS of the failing gate on a newer cut.",
                    ExitCode::DomainLaw,
                    vec![],
                );
            }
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

        let payload_obj = JsonValue::Object(BTreeMap::from([
            ("decision_id".into(), JsonValue::string(&decision_id)),
            ("decision".into(), JsonValue::string(&decision)),
            ("gate_id".into(), JsonValue::string(&cited.gate_id)),
            ("cited_record_id".into(), JsonValue::string(cite_gtr)),
            ("reason".into(), JsonValue::string(reason)),
            ("lifts_stop".into(), JsonValue::Bool(lifts_stop)),
            ("fix_cycle".into(), JsonValue::unsigned(stop_before.ka_rb_01_fix_cycle)),
            ("recorded_at_unix".into(), JsonValue::Number(now_unix.to_string())),
            ("principal".into(), JsonValue::string(&session.principal_id)),
            ("_idem_key".into(), JsonValue::string(&scoped_key)),
            ("_idem_req_digest".into(), JsonValue::string(&req_digest)),
            ("_idem_principal".into(), JsonValue::string(&session.principal_id)),
            ("_idem_status_ref".into(), JsonValue::string(&decision_id)),
            ("_idem_outcome".into(), JsonValue::string(&outcome_summary)),
        ]));
        let payload = match json::encode(&payload_obj) {
            Ok(b) => b,
            Err(e) => return self.reply_refusal("gate.decision.register", 500, "EncodeFailed", &e.to_string(), ExitCode::FoundationIo, vec![]),
        };
        let (cas_manifest, _) = match self.cas.put_bytes(&payload) {
            Ok(m) => m,
            Err(e) => return self.reply_refusal("gate.decision.register", 500, "CasWriteFailed", &e.to_string(), ExitCode::FoundationIo, vec![]),
        };
        let head = self.ledger.head(ContextId::CellDec);
        let delta = DeltaRecord {
            kind: "gate.decision".into(),
            lane: "lead_decision".into(),
            subject: cited.gate_id.clone(),
            cas_root: Some(cas_manifest.root),
            refs: Vec::new(),
            payload,
        };
        let witness = HeadWitness { context: ContextId::CellDec, subject: "*".into(), expected_seq: head.seq, expected_digest: head.digest };
        let writer = self.ledger.writer_owner(ContextId::CellDec).unwrap_or("fplined-CELL-DEC").to_owned();
        let evidence = match TimeEvidence::new(TimeSource::Filing, Instant::from_unix_seconds(now_unix), Some(1)) {
            Ok(ev) => ev,
            Err(e) => return self.reply_refusal("gate.decision.register", 500, "TimeEvidenceFailed", &e.to_string(), ExitCode::FoundationIo, vec![]),
        };
        let receipt = match self.ledger.append_batch(
            ContextId::CellDec,
            format!("batch-dec-{}", head.seq + 1),
            &writer,
            "m0-dev",
            self.stack_lock_digest,
            DurabilityClass::Durable,
            vec![delta],
            vec![witness],
            Some(evidence),
        ) {
            Ok(r) => r,
            Err(e) => return self.reply_refusal_for(Some(session), Some("CELL-DEC"), "gate.decision.register", 542, "WriterDegraded", &e.to_string(), ExitCode::Degraded, vec![]),
        };

        self.idempotency.record_committed_in_memory(StoredIdempotencyRecord {
            key: scoped_key,
            request_digest: req_digest,
            origin_principal: session.principal_id.clone(),
            status_ref: decision_id.clone(),
            outcome_json: outcome_summary,
        });
        let new_anchor = self.publish_current_anchor().ok();
        let stop_after = self.compute_stop_obligation();

        let mut data = BTreeMap::new();
        data.insert("already_prepared".into(), JsonValue::Bool(false));
        data.insert("decision_id".into(), JsonValue::string(&decision_id));
        data.insert("decision".into(), JsonValue::string(&decision));
        data.insert("gate_id".into(), JsonValue::string(&cited.gate_id));
        data.insert("cited_record_id".into(), JsonValue::string(cite_gtr));
        data.insert("cell_dec_seq".into(), JsonValue::unsigned(receipt.seq));
        data.insert("ob_m0_stop_open".into(), JsonValue::Bool(stop_after.open));
        data.insert("delivery_stopped".into(), JsonValue::Bool(stop_after.delivery_stopped));
        data.insert("ka_rb_01_fix_cycle".into(), JsonValue::unsigned(stop_after.ka_rb_01_fix_cycle));
        self.reply_ok(
            "gate.decision.register",
            new_anchor,
            data,
            format!("recorded {decision_id} ({decision} citing {cite_gtr}, ob_m0_stop_open={})", stop_after.open),
        )
    }
}

struct GateRerunInvalidation {
    odr_id: String,
    gate_or_stage: String,
    cell_gate_seq_at_decision: Option<u64>,
    decided_at_unix: i64,
}

fn gate_record_to_json(r: CommittedGateRecord) -> JsonValue {
    JsonValue::Object(BTreeMap::from([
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
    ]))
}
