//! M0 domain-engine verb handlers wired into `ServiceNode` (`fplined`).
//!
//! Connects real finished M0 crates directly to the local Unix-socket daemon:
//! - `explain.id` (`BD-047`): refusal codes (incl. tombstones via `fpline-registry::refusal_rules`) & runtime ID prefixes
//! - `packet.prepare` (`BD-092`): anchor-pinned, wording-lint-verified Ratebase evidence packet in CAS + `CELL-SCR`
//! - `ratebase.pct` (`BD-079`/`BD-089`): exact 18 CFR 342.3/343.2 Percentage Comparison Test via `fpline-regscreen::pct`
//! - `ratebase.kahn` (`BD-076`): exact RM26-6 five-year Kahn trimmed cohort via `fpline-ratebase::kahn`
//! - `forecast.register` & `forecast.resolve` (`BD-038`/`BD-039`): blinded commitments + `CELL-FCST` + `FPLINE-REF-608` + proper scores
//! - `crosswalk.normalize` (`BD-072`): issuer identifier validation + Unicode suffix policy via `fpline-crosswalk`

use std::collections::{BTreeMap, BTreeSet};

use fpline_core::{Digest, WorldId};
#[cfg(feature = "m0")]
use fpline_core::hash::hash;
use fpline_envelope::{
    Action, ActionBindings, ActionContext, ActionKey, ActionSpec, Envelope, ExitCode, IdempotencyKey,
    JsonValue, McpRoute, Refusal, json,
};
use fpline_ledger::{ContextHead, ContextId, ContextRef, DeltaRecord, HeadWitness, LedgerError};
use fpline_projection::{FilingQuery, ProjectionCut};
use fpline_automata::ObligationKind;
use fpline_registry::canonical::{CanonicalGates, CanonicalIds, CanonicalQuestions, CanonicalRefusals};
use fpline_registry::open_queue::{
    OpenStatus, OwnerDecisionInput, OwnerDecisionRecord, parse_iso_timestamp_unix_secs,
};
use fpline_registry::refusal_rules::{
    CAUSE_RELATIONS, allowed_exits_for_code, equivalent_codes_for, owner_block_for,
    resolve_tombstone,
};
use fpline_registry::wording::RenderContext;
use fpline_registry::{Idempotency, Mode, VerbClass, VerbEffect, VerbRow};
use fpline_time::{Instant, TimeEvidence, TimeSource};

use crate::daemon::{
    ServiceNode, ServiceReply, decode_filing_delta, hex_bytes, json_u64, optional_bool_arg,
    optional_opt_str_arg, optional_str_arg, request_fingerprint, scoped_idem_key, wall_clock_seconds,
};
use crate::idempotency::{IdempotencyDecision, StoredIdempotencyRecord};
use crate::session::{ServiceRoleCap, VerifiedSession};

fn is_cid(id: &str) -> bool {
    id.len() == 7 && id.starts_with('C') && id.as_bytes()[1..].iter().all(u8::is_ascii_digit)
}

#[cfg(feature = "m0")]
pub(crate) struct StoredForecast {
    pub registration: fpline_forecast::ForecastRegistration,
    pub registrar_principal: String,
    pub nonce: fpline_forecast::BlindingNonce,
    pub commitment: fpline_forecast::BlindedCommitment,
    pub resolved: bool,
    pub resolution_digest: Option<fpline_core::Digest>,
}

impl ServiceNode {
    fn explain_not_found(&self, session: Option<&VerifiedSession>) -> ServiceReply {
        let msg = "Requested record was not found or is not visible at the caller's authority level.";
        match session {
            Some(s) => self.reply_refusal_for(Some(s), None, "explain.id", 201, "RecordNotFound", msg, ExitCode::DomainLaw, vec![]),
            None => self.reply_refusal("explain.id", 201, "RecordNotFound", msg, ExitCode::DomainLaw, vec![]),
        }
    }

    fn open_resolve_err(&self, session: &VerifiedSession, code: u16, title: &str, why: &str, exit: ExitCode) -> ServiceReply {
        self.reply_refusal_for(Some(session), Some("CELL-DEC"), "open.resolve", code, title, why, exit, vec![])
    }

    /// `fpline explain <id>` (`BD-047`, IW-01): resolves refusal codes (including permanent tombstones
    /// such as `FPLINE-REF-381 -> 301`), runtime ID prefixes, and authorized live records.
    pub(crate) fn handle_explain_id(&self, session: &VerifiedSession, args: &BTreeMap<String, JsonValue>) -> ServiceReply {
        if let Err(e) = self.sessions.require_role(session, ServiceRoleCap::PublicRead) { return self.reply_auth_err("explain.id", &e); }
        let Some(id) = args.get("id").and_then(JsonValue::as_str) else { return self.reply_refusal("explain.id", 201, "MissingId", "explain requires --id <FPLINE-REF-nnn|anc_...|fc_...|cert_...|prefix>.", ExitCode::Usage, vec![]); };
        let id = id.trim();
        if id.is_empty() { return self.reply_refusal("explain.id", 201, "EmptyId", "explain --id must not be empty.", ExitCode::Usage, vec![]); }

        let mut data = BTreeMap::new();
        data.insert("id".into(), JsonValue::string(id));

        // 1. Refusal codes (`FPLINE-REF-nnn`) enriched with canonical 272-code registry + tombstones.
        if let Some(num_str) = id.strip_prefix("FPLINE-REF-")
            && num_str.len() == 3
            && num_str.bytes().all(|b| b.is_ascii_digit())
            && let Ok(code) = num_str.parse::<u16>()
        {
            let canon_refs = CanonicalRefusals::embedded();
            data.insert("kind".into(), JsonValue::string("refusal_code"));
            data.insert("code".into(), JsonValue::unsigned(u64::from(code)));
            if let Some(tomb) = resolve_tombstone(code) {
                data.insert("tombstoned".into(), JsonValue::Bool(true));
                data.insert("replacement_code".into(), JsonValue::string(format!("FPLINE-REF-{:03}", tomb.replacement_code)));
                data.insert("tombstone_reason".into(), JsonValue::string(tomb.reason));
            } else if let Some(ct) = canon_refs.tombstone(code) {
                data.insert("tombstoned".into(), JsonValue::Bool(true));
                data.insert("replacement_code".into(), JsonValue::string(&ct.use_instead));
                data.insert("tombstone_reason".into(), JsonValue::string(&ct.retired_meanings));
            } else {
                data.insert("tombstoned".into(), JsonValue::Bool(false));
            }
            if let Some(row) = canon_refs.by_code(code) {
                data.insert("name".into(), JsonValue::string(&row.name));
                data.insert("meaning".into(), JsonValue::string(&row.meaning));
                data.insert("exit".into(), JsonValue::unsigned(u64::from(row.exit)));
                data.insert("exit_display".into(), JsonValue::string(&row.exit_display));
                data.insert("owner".into(), JsonValue::string(&row.owner));
            }
            if let Some(block) = owner_block_for(code) {
                data.insert("family".into(), JsonValue::string(block.family));
                data.insert("owner_section".into(), JsonValue::string(block.owner_section));
            }
            let exits: Vec<JsonValue> = allowed_exits_for_code(code)
                .iter()
                .map(|&e| JsonValue::unsigned(u64::from(e)))
                .collect();
            data.insert("allowed_exits".into(), JsonValue::Array(exits));
            let parents: Vec<JsonValue> = CAUSE_RELATIONS
                .iter()
                .filter(|r| r.child_code == code)
                .map(|r| {
                    JsonValue::Object(BTreeMap::from([("parent_code".into(), JsonValue::string(format!("FPLINE-REF-{:03}", r.parent_code)),), ("note".into(), JsonValue::string(r.note)),]))
                })
                .collect();
            data.insert("cause_parents".into(), JsonValue::Array(parents));
            let eqs: Vec<JsonValue> = equivalent_codes_for(code)
                .into_iter()
                .map(|c| JsonValue::string(format!("FPLINE-REF-{c:03}")))
                .collect();
            data.insert("equivalent_codes".into(), JsonValue::Array(eqs));
            let anchor = self.latest_anchor_id.clone();
            return self.reply_ok("explain.id", anchor, data, format!("explain {id}"));
        }

        // 1b. OPEN items (canonical IDs and registered aliases from `registries/open.toml`),
        //     supporting optional `--as-of` anchor cut and `--as-of-date` expiry evaluation.
        if let Some(open_row) = self.open_registry.resolve_id(id) {
            let (max_dec_seq, served_anchor) = match self.resolve_dec_cut(args) { Ok(v) => v, Err(msg) => return self.reply_refusal_for(Some(session), None, "explain.id", 201, "UnknownAnchor", &msg, ExitCode::DomainLaw, vec![]) };
            let as_of_unix = match self.open_as_of(args) { Ok(v) => v, Err(msg) => return self.reply_refusal_for(Some(session), None, "explain.id", 201, "InvalidAsOfDate", &msg, ExitCode::Usage, vec![]) };
            let decisions = self.committed_open_decisions_for(&open_row.id, max_dec_seq);
            let eval = evaluate_open_decisions(open_row.status, &decisions, as_of_unix);
            data.insert("as_of_unix_seconds".into(), JsonValue::Number(as_of_unix.to_string()));
            data.insert("kind".into(), JsonValue::string("open_item"));
            data.insert("id".into(), JsonValue::string(&open_row.id));
            data.insert("matched_as".into(), JsonValue::string(id));
            data.insert("aliases".into(), JsonValue::Array(open_row.aliases.iter().map(JsonValue::string).collect()));
            data.insert("owner".into(), JsonValue::string(open_row.owner.as_str()));
            data.insert("owner_detail".into(), JsonValue::string(&open_row.owner_detail));
            data.insert("default".into(), JsonValue::string(&open_row.default));
            data.insert("blocks".into(), JsonValue::Array(open_row.blocks.iter().map(JsonValue::string).collect()));
            data.insert("blocking_milestones".into(), JsonValue::Array(open_row.blocking_milestones.iter().map(JsonValue::string).collect()));
            data.insert("needed_by".into(), JsonValue::string(&open_row.needed_by));
            data.insert("needed_by_display".into(), JsonValue::string(&open_row.needed_by_display));
            data.insert("status".into(), JsonValue::string(open_row.status.as_str()));
            data.insert("effective_status".into(), JsonValue::string(eval.effective_status.as_str()));
            data.insert("closed_by".into(), eval.closed_by.map_or(JsonValue::Null, JsonValue::string));
            data.insert("active_scopes".into(), JsonValue::Array(eval.active_scopes.into_iter().map(JsonValue::string).collect()));
            data.insert("expired_decision_count".into(), JsonValue::unsigned(eval.expired_count as u64));
            data.insert("open_registry_digest".into(), JsonValue::string(self.open_registry.digest().to_hex()));
            data.insert("found_live".into(), JsonValue::Bool(true));
            return self.reply_ok("explain.id", served_anchor, data, format!("explain {} (open_item {})", id, open_row.id));
        }

        // 1c. Owner Decision Records (`odr_`) committed to `CELL-DEC` (BD-047).
        if id.starts_with("odr_") && id.len() > 4 {
            let can_read_odr = session.roles.contains(&ServiceRoleCap::OperatorRead)
                || session.roles.contains(&ServiceRoleCap::Owner);
            if !can_read_odr { return self.explain_not_found(Some(session)); }
            let (max_dec_seq, served_anchor) = match self.resolve_dec_cut(args) { Ok(v) => v, Err(msg) => return self.reply_refusal_for(Some(session), None, "explain.id", 201, "UnknownAnchor", &msg, ExitCode::DomainLaw, vec![]) };
            if let Some((seq, cas_root, record)) = self.find_committed_odr(id, max_dec_seq) {
                data.insert("kind".into(), JsonValue::string("owner_decision"));
                data.insert("owning_context".into(), JsonValue::string("CELL-DEC (BD-047)"));
                data.insert("cell_dec_seq".into(), JsonValue::unsigned(seq));
                if let Some(root) = cas_root {
                    data.insert("cas_blake3".into(), JsonValue::string(root.to_hex()));
                }
                data.insert("record".into(), record);
                data.insert("found_live".into(), JsonValue::Bool(true));
                return self.reply_ok("explain.id", served_anchor, data, format!("explain {id} (owner_decision)"));
            }
            return self.explain_not_found(Some(session));
        }

        // 2. Runtime IDs (`anc_`, `pkt_`, `fc_`, `cert_`, `ff_`) MUST resolve against real committed state
        //    under role + record-level ownership walls (INV-SUB-32: uniform RecordNotFound for absent/walled IDs).
        if id.starts_with("anc_") && id.len() > 4 {
            let Some(anc) = self.anchor_at(id) else { return self.explain_not_found(None); };
            data.insert("kind".into(), JsonValue::string("anchor"));
            data.insert("owning_context".into(), JsonValue::string("CELL-ALL (FMT-ANCHOR-1)"));
            data.insert("anchor_digest".into(), JsonValue::string(anc.digest().to_hex()));
            data.insert("found_live".into(), JsonValue::Bool(true));
            let anchor = self.latest_anchor_id.clone();
            return self.reply_ok("explain.id", anchor, data, format!("explain {id} (anchor)"));
        }

        if id.starts_with("pkt_") && id.len() > 4 {
            if session.roles.contains(&ServiceRoleCap::OperatorRead) {
                for b in self.ledger.batches_for(ContextId::CellScr) {
                    for d in &b.deltas {
                        if d.kind == "packet.ratebase" && d.subject == id {
                            data.insert("kind".into(), JsonValue::string("evidence_packet"));
                            data.insert("owning_context".into(), JsonValue::string("CELL-SCR (BD-092)"));
                            data.insert("cell_scr_seq".into(), JsonValue::unsigned(b.seq));
                            if let Some(root) = d.cas_root {
                                data.insert("cas_blake3".into(), JsonValue::string(root.to_hex()));
                            }
                            data.insert("found_live".into(), JsonValue::Bool(true));
                            let anchor = self.latest_anchor_id.clone();
                            return self.reply_ok("explain.id", anchor, data, format!("explain {id} (evidence_packet)"));
                        }
                    }
                }
            }
            return self.explain_not_found(None);
        }

        if id.starts_with("cert_") && id.len() > 5 {
            if session.roles.contains(&ServiceRoleCap::CertRead)
                && let Some(cert) = self.certificates.get(id)
            {
                data.insert("kind".into(), JsonValue::string("certificate"));
                data.insert("owning_context".into(), JsonValue::string("CELL-DEC"));
                data.insert("found_live".into(), JsonValue::Bool(true));
                data.insert("gate_id".into(), JsonValue::string(&cert.gate_id));
                data.insert("subject".into(), JsonValue::string(&cert.subject));
                let anchor = self.latest_anchor_id.clone();
                return self.reply_ok("explain.id", anchor, data, format!("explain {id} (certificate)"));
            }
            return self.explain_not_found(None);
        }

        if id.starts_with("ff_") && id.len() > 3 {
            if session.roles.contains(&ServiceRoleCap::OperatorRead)
                && let Ok(ans) = self.projection.query_filing_facts(&FilingQuery::default())
                && let Some(row) = ans.value.iter().find(|r| r.fact_id == id)
            {
                data.insert("kind".into(), JsonValue::string("filing_fact"));
                data.insert("owning_context".into(), JsonValue::string("CELL-FIL (BD-035)"));
                data.insert("found_live".into(), JsonValue::Bool(true));
                data.insert("company_id".into(), JsonValue::string(&row.company_id));
                data.insert("form_kind".into(), JsonValue::string(&row.form_kind));
                data.insert("report_year".into(), JsonValue::unsigned(u64::from(row.report_year)));
                data.insert("amount_unit".into(), JsonValue::string(&row.amount_unit));
                let anchor = self.latest_anchor_id.clone();
                return self.reply_ok("explain.id", anchor, data, format!("explain {id} (filing_fact)"));
            }
            return self.explain_not_found(None);
        }

        if id.starts_with("fc_") && id.len() > 3 {
            #[cfg(feature = "m0")]
            if session.roles.contains(&ServiceRoleCap::OperatorRead)
                && let Some(fc) = self.forecasts.get(id)
                && (fc.registration.author_principal == session.principal_id
                    || session.roles.contains(&ServiceRoleCap::RepairAdmin))
            {
                data.insert("kind".into(), JsonValue::string("forecast_registration"));
                data.insert("owning_context".into(), JsonValue::string("CELL-FCST (BD-038)"));
                data.insert("found_live".into(), JsonValue::Bool(true));
                data.insert("question_id".into(), JsonValue::string(&fc.registration.question_id));
                data.insert("respondent_id".into(), JsonValue::string(&fc.registration.respondent_id));
                data.insert("commitment_digest".into(), JsonValue::string(fc.commitment.commitment_digest.to_hex()));
                data.insert("resolved".into(), JsonValue::Bool(fc.resolved));
                if let Some(rd) = fc.resolution_digest {
                    data.insert("resolution_digest".into(), JsonValue::string(rd.to_hex()));
                }
                let anchor = self.latest_anchor_id.clone();
                return self.reply_ok("explain.id", anchor, data, format!("explain {id} (forecast_registration)"));
            }
            return self.explain_not_found(None);
        }

        // 2b. Live `gtr_` gate witness records (`CELL-GATE`) and `dec_` decisions (`CELL-DEC`).
        if id.starts_with("gtr_") && id.len() > 4 {
            if let Some(r) = self.replay_gate_records(None).into_iter().find(|r| r.record_id == id) {
                data.insert("kind".into(), JsonValue::string("gate_record"));
                data.insert("owning_context".into(), JsonValue::string("CELL-GATE (BD-097)"));
                data.insert("gate_id".into(), JsonValue::string(&r.gate_id));
                data.insert("stage".into(), JsonValue::string(&r.stage));
                data.insert("outcome".into(), JsonValue::string(&r.outcome_str));
                data.insert("cell_gate_seq".into(), JsonValue::unsigned(r.seq));
                data.insert("found_live".into(), JsonValue::Bool(true));
                let anchor = self.latest_anchor_id.clone();
                return self.reply_ok("explain.id", anchor, data, format!("explain {id} (gate_record)"));
            }
            return self.explain_not_found(None);
        }
        if id.starts_with("dec_") && id.len() > 4 {
            if let Some(d) = self.replay_gate_decisions(None).into_iter().find(|d| d.decision_id == id) {
                data.insert("kind".into(), JsonValue::string("gate_decision"));
                data.insert("owning_context".into(), JsonValue::string("CELL-DEC (BD-310)"));
                data.insert("decision".into(), JsonValue::string(&d.decision));
                data.insert("gate_id".into(), JsonValue::string(&d.gate_id));
                data.insert("cited_record_id".into(), JsonValue::string(&d.cited_record_id));
                data.insert("cell_dec_seq".into(), JsonValue::unsigned(d.seq));
                data.insert("found_live".into(), JsonValue::Bool(true));
                let anchor = self.latest_anchor_id.clone();
                return self.reply_ok("explain.id", anchor, data, format!("explain {id} (gate_decision)"));
            }
            return self.explain_not_found(None);
        }

        // 3. Canonical registries (`gates.toml`, `questions.toml`, `obligations.toml`, `ids.toml`, BD-047 AC #3).
        if let Some(gate) = CanonicalGates::embedded().show(id) {
            data.insert("kind".into(), JsonValue::string("gate"));
            data.insert("canonical_id".into(), JsonValue::string(&gate.id));
            data.insert("owner".into(), JsonValue::string(&gate.owner));
            data.insert("milestone".into(), JsonValue::string(&gate.milestone));
            data.insert("pass_rule".into(), JsonValue::string(&gate.pass_rule));
            data.insert("found_live".into(), JsonValue::Bool(true));
            let anchor = self.latest_anchor_id.clone();
            return self.reply_ok("explain.id", anchor, data, format!("explain {id} (gate {})", gate.id));
        }
        if let Some(q) = CanonicalQuestions::embedded().get(id) {
            data.insert("kind".into(), JsonValue::string("question_card"));
            data.insert("reader".into(), JsonValue::string(&q.reader));
            data.insert("milestone".into(), JsonValue::string(&q.milestone));
            data.insert("status".into(), JsonValue::string(&q.status));
            data.insert("question".into(), JsonValue::string(&q.question));
            data.insert("found_live".into(), JsonValue::Bool(true));
            let anchor = self.latest_anchor_id.clone();
            return self.reply_ok("explain.id", anchor, data, format!("explain {id} (question_card)"));
        }
        if let Some(ob_kind) = ObligationKind::parse(id)
            && let Ok(bundle) = crate::question_verbs::verify_embedded_automata()
            && let Some(row) = bundle.catalog.get(ob_kind)
        {
            data.insert("kind".into(), JsonValue::string("obligation"));
            data.insert("name".into(), JsonValue::string(&row.name));
            data.insert("automaton".into(), JsonValue::string(&row.automaton));
            data.insert("clock".into(), JsonValue::string(&row.clock));
            data.insert("refusal_code".into(), JsonValue::unsigned(u64::from(row.refusal_code)));
            data.insert("d_plus_3_applicable".into(), JsonValue::Bool(row.d_plus_3_applicable));
            data.insert("found_live".into(), JsonValue::Bool(true));
            let anchor = self.latest_anchor_id.clone();
            return self.reply_ok("explain.id", anchor, data, format!("explain {id} (obligation)"));
        }
        let canon_ids = CanonicalIds::embedded();
        if let Some(c) = canon_ids.crates().iter().find(|c| c.name == id) {
            data.insert("kind".into(), JsonValue::string("crate"));
            data.insert("layer".into(), JsonValue::string(&c.layer));
            data.insert("subsystem".into(), JsonValue::string(&c.subsystem));
            data.insert("milestone".into(), JsonValue::string(&c.milestone));
            data.insert("status".into(), JsonValue::string(&c.status));
            data.insert("found_live".into(), JsonValue::Bool(true));
            let anchor = self.latest_anchor_id.clone();
            return self.reply_ok("explain.id", anchor, data, format!("explain {id} (crate)"));
        }
        if let Some(syn) = canon_ids.retired_synonyms().iter().find(|s| s.retired == id) {
            data.insert("kind".into(), JsonValue::string("retired_crate_synonym"));
            data.insert("retired".into(), JsonValue::string(&syn.retired));
            data.insert("canonical".into(), JsonValue::string(&syn.canonical));
            data.insert("found_live".into(), JsonValue::Bool(true));
            let anchor = self.latest_anchor_id.clone();
            return self.reply_ok("explain.id", anchor, data, format!("explain {id} -> {}", syn.canonical));
        }
        if let Some(pref) = canon_ids.prefixes().iter().find(|p| p.prefix == id) {
            data.insert("kind".into(), JsonValue::string("id_prefix"));
            data.insert("prefix".into(), JsonValue::string(&pref.prefix));
            data.insert("owner".into(), JsonValue::string(&pref.owner));
            data.insert("found_live".into(), JsonValue::Bool(true));
            let anchor = self.latest_anchor_id.clone();
            return self.reply_ok("explain.id", anchor, data, format!("explain {id} (prefix)"));
        }

        self.reply_refusal("explain.id", 201, "UnknownIdPrefix", "Unrecognized identifier; expected FPLINE-REF-nnn, OPEN-*, GATE-*/INT-*/KA-*, Q-*, OB-*, crate/prefix in ids.toml, or runtime ID.", ExitCode::DomainLaw, vec![])
    }

    /// `fpline open list` (`BD-047`, §54.2/§54.5): deterministic `(needed_by, id)` listing
    /// from `registries/open.toml` overlaid with committed `CELL-DEC` `odr_` closures.
    pub(crate) fn handle_open_list(&self, session: &VerifiedSession, args: &BTreeMap<String, JsonValue>) -> ServiceReply {
        if let Err(e) = self.sessions.require_role(session, ServiceRoleCap::PublicRead) { return self.reply_auth_err("open.list", &e); }
        let owner_only = match optional_bool_arg(args, "owner", false) { Ok(v) => v, Err(msg) => return self.reply_refusal("open.list", 201, "InvalidFilter", msg, ExitCode::Usage, vec![]) };
        let blocking = match optional_opt_str_arg(args, "blocking") { Ok(v) => v, Err(msg) => return self.reply_refusal("open.list", 201, "InvalidFilter", msg, ExitCode::Usage, vec![]) };
        let status_filter = match optional_opt_str_arg(args, "status") {
            Ok(None) => None,
            Ok(Some(s)) => match OpenStatus::parse(&s) {
                Some(st) => Some(st),
                None => {
                    return self.reply_refusal("open.list", 201, "InvalidStatus", "open list --status must be open|partial|resolved.", ExitCode::Usage, vec![]);
                }
            },
            Err(msg) => {
                return self.reply_refusal("open.list", 201, "InvalidFilter", msg, ExitCode::Usage, vec![]);
            }
        };

        let (max_dec_seq, served_anchor) = match self.resolve_dec_cut(args) { Ok(v) => v, Err(msg) => return self.reply_refusal_for(Some(session), None, "open.list", 201, "UnknownAnchor", &msg, ExitCode::DomainLaw, vec![]) };
        let as_of_unix = match self.open_as_of(args) { Ok(v) => v, Err(msg) => return self.reply_refusal_for(Some(session), None, "open.list", 201, "InvalidAsOfDate", &msg, ExitCode::Usage, vec![]) };

        let decisions_by_open = self.all_committed_open_decisions(max_dec_seq);
        let filtered_base = self
            .open_registry
            .list(owner_only, blocking.as_deref(), None);

        let mut rows = Vec::new();
        for row in filtered_base {
            let empty_vec = Vec::new();
            let history = decisions_by_open.get(&row.id).unwrap_or(&empty_vec);
            let eval = evaluate_open_decisions(row.status, history, as_of_unix);
            if let Some(wanted) = status_filter
                && eval.effective_status != wanted
            {
                continue;
            }
            rows.push(JsonValue::Object(BTreeMap::from([
                ("id".into(), JsonValue::string(&row.id)),
                (
                    "aliases".into(),
                    JsonValue::Array(row.aliases.iter().map(JsonValue::string).collect()),
                ),
                ("owner".into(), JsonValue::string(row.owner.as_str())),
                ("owner_detail".into(), JsonValue::string(&row.owner_detail)),
                ("status".into(), JsonValue::string(row.status.as_str())),
                (
                    "effective_status".into(),
                    JsonValue::string(eval.effective_status.as_str()),
                ),
                (
                    "closed_by".into(),
                    eval.closed_by.map_or(JsonValue::Null, JsonValue::string),
                ),
                (
                    "active_scopes".into(),
                    JsonValue::Array(eval.active_scopes.into_iter().map(JsonValue::string).collect()),
                ),
                (
                    "expired_decision_count".into(),
                    JsonValue::unsigned(eval.expired_count as u64),
                ),
                ("needed_by".into(), JsonValue::string(&row.needed_by)),
                (
                    "needed_by_display".into(),
                    JsonValue::string(&row.needed_by_display),
                ),
                (
                    "blocks".into(),
                    JsonValue::Array(row.blocks.iter().map(JsonValue::string).collect()),
                ),
                (
                    "blocking_milestones".into(),
                    JsonValue::Array(
                        row.blocking_milestones
                            .iter()
                            .map(JsonValue::string)
                            .collect(),
                    ),
                ),
                ("default".into(), JsonValue::string(&row.default)),
                (
                    "question_digest".into(),
                    JsonValue::string(row.question_digest.to_hex()),
                ),
            ])));
        }

        let count = rows.len() as u64;
        let mut data = BTreeMap::new();
        data.insert("open_registry_digest".into(), JsonValue::string(self.open_registry.digest().to_hex()));
        data.insert("open_authored_digest".into(), JsonValue::string(self.open_registry.authored_digest().to_hex()));
        data.insert("count".into(), JsonValue::unsigned(count));
        data.insert("as_of_unix_seconds".into(), JsonValue::Number(as_of_unix.to_string()));
        data.insert("rows".into(), JsonValue::Array(rows));
        self.reply_ok("open.list", served_anchor, data, format!("open list returned {count} item(s)"))
    }

    /// `fpline open show <id>` (`BD-047`): resolves canonical ID or alias and returns
    /// full metadata plus append-only `CELL-DEC` `odr_` decision history pinned to `--as-of`.
    pub(crate) fn handle_open_show(&self, session: &VerifiedSession, args: &BTreeMap<String, JsonValue>) -> ServiceReply {
        if let Err(e) = self.sessions.require_role(session, ServiceRoleCap::PublicRead) { return self.reply_auth_err("open.show", &e); }
        let raw_id = args
            .get("open_id")
            .or_else(|| args.get("id"))
            .and_then(JsonValue::as_str)
            .map(str::trim)
            .unwrap_or("");
        if raw_id.is_empty() { return self.reply_refusal_for(Some(session), None, "open.show", 201, "MissingOpenId", "open show requires <OPEN-id|alias>.", ExitCode::Usage, vec![]); }
        let Some(row) = self.open_registry.resolve_id(raw_id) else { return self.reply_refusal_for(Some(session), None, "open.show", 201, "UnknownOpenId", "Requested OPEN identifier or alias does not exist in registries/open.toml.", ExitCode::DomainLaw, vec![]); };
        let (max_dec_seq, served_anchor) = match self.resolve_dec_cut(args) { Ok(v) => v, Err(msg) => return self.reply_refusal_for(Some(session), None, "open.show", 201, "UnknownAnchor", &msg, ExitCode::DomainLaw, vec![]) };
        let as_of_unix = match self.open_as_of(args) { Ok(v) => v, Err(msg) => return self.reply_refusal_for(Some(session), None, "open.show", 201, "InvalidAsOfDate", &msg, ExitCode::Usage, vec![]) };
        let mut history = self.committed_open_decisions_for(&row.id, max_dec_seq);
        history.retain(|record| decision_time(record).is_some_and(|time| time <= as_of_unix));
        let eval = evaluate_open_decisions(row.status, &history, as_of_unix);

        let mut data = BTreeMap::new();
        data.insert("id".into(), JsonValue::string(&row.id));
        data.insert("matched_as".into(), JsonValue::string(raw_id));
        data.insert("as_of_unix_seconds".into(), JsonValue::Number(as_of_unix.to_string()));
        data.insert("aliases".into(), JsonValue::Array(row.aliases.iter().map(JsonValue::string).collect()));
        data.insert("question".into(), JsonValue::string(&row.question));
        data.insert("question_digest".into(), JsonValue::string(row.question_digest.to_hex()));
        data.insert("owner".into(), JsonValue::string(row.owner.as_str()));
        data.insert("owner_detail".into(), JsonValue::string(&row.owner_detail));
        data.insert("decided_by".into(), JsonValue::string(&row.decided_by));
        data.insert("default".into(), JsonValue::string(&row.default));
        data.insert("blocks".into(), JsonValue::Array(row.blocks.iter().map(JsonValue::string).collect()));
        data.insert("blocking_milestones".into(), JsonValue::Array(row.blocking_milestones.iter().map(JsonValue::string).collect()));
        data.insert("needed_by".into(), JsonValue::string(&row.needed_by));
        data.insert("needed_by_display".into(), JsonValue::string(&row.needed_by_display));
        data.insert("options".into(), JsonValue::Array(row.options.iter().map(JsonValue::string).collect()));
        data.insert("evidence_links".into(), JsonValue::Array(row.evidence_links.iter().map(JsonValue::string).collect()));
        data.insert("status".into(), JsonValue::string(row.status.as_str()));
        data.insert("effective_status".into(), JsonValue::string(eval.effective_status.as_str()));
        data.insert("closed_by".into(), eval.closed_by.map_or(JsonValue::Null, JsonValue::string));
        data.insert("active_scopes".into(), JsonValue::Array(eval.active_scopes.into_iter().map(JsonValue::string).collect()));
        data.insert("expired_decision_count".into(), JsonValue::unsigned(eval.expired_count as u64));
        data.insert("open_registry_digest".into(), JsonValue::string(self.open_registry.digest().to_hex()));
        let can_view_history = session.roles.contains(&ServiceRoleCap::OperatorRead)
            || session.roles.contains(&ServiceRoleCap::Owner);
        data.insert("decision_count".into(), JsonValue::unsigned(history.len() as u64));
        if can_view_history {
            data.insert("history_redacted".into(), JsonValue::Bool(false));
            data.insert("decision_history".into(), JsonValue::Array(history));
        } else {
            data.insert("history_redacted".into(), JsonValue::Bool(true));
            data.insert("decision_history".into(), JsonValue::Array(Vec::new()));
        }
        self.reply_ok("open.show", served_anchor, data, format!("open {} ({})", row.id, eval.effective_status.as_str()))
    }

    /// `fpline open resolve <id>` (`BD-047`, §54.5, ADR-LEAD-07): owner-only, interactive-human,
    /// non-gym record verb requiring a canonical `FMT-ENV-1` `IdempotencyKey` (`family = "odr"`)
    /// and writing an append-only `odr_` record to CAS + `CELL-DEC`.
    pub(crate) fn handle_open_resolve(&mut self, session: &VerifiedSession, args: &BTreeMap<String, JsonValue>, idem_key: Option<&str>) -> ServiceReply {
        // Authorize FIRST (§44.4 & §54.5) BEFORE touching idempotency or registry!
        if matches!(session.world, WorldId::Sim { .. }) {
            return self.open_resolve_err(session, 305, "WorldMismatch", "open resolve is refused in gym/sim worlds; owner decisions apply only in shadow/live authority contexts.", ExitCode::Authorization);
        }
        if let Err(e) = self.sessions.require_interactive_human(session) { return self.reply_auth_err("open.resolve", &e); }
        if let Err(e) = self.sessions.require_role(session, ServiceRoleCap::Owner) { return self.reply_auth_err("open.resolve", &e); }

        // Enforce shared `FMT-ENV-1` IdempotencyKey grammar, active world binding, and family `odr`!
        let Some(raw_key) = idem_key.map(str::trim).filter(|s| !s.is_empty()) else {
            return self.open_resolve_err(session, 201, "MissingIdempotencyKey", "open resolve is a record verb and requires a canonical --idempotency-key (fpline1:<world>:odr:<scope>:<subject>:<tcoord>:g<gen>).", ExitCode::Usage);
        };
        let parsed_key = match IdempotencyKey::parse(raw_key) { Ok(v) => v, Err(e) => return self.open_resolve_err(session, 201, "InvalidIdempotencyKey", &format!("invalid canonical idempotency key: {e}"), ExitCode::Usage) };
        if parsed_key.world() != self.sessions.active_world() { return self.open_resolve_err(session, 305, "WorldMismatch", "Idempotency key world does not match the active service world.", ExitCode::Authorization); }
        if parsed_key.family() != "odr" { return self.open_resolve_err(session, 201, "InvalidKeyFamily", "open resolve idempotency key must use key family 'odr'.", ExitCode::Usage); }

        let canonical_key = parsed_key.to_string();
        let scoped_key = scoped_idem_key(self.sessions.active_world(), &session.principal_id, &canonical_key);
        let req_digest = match request_fingerprint(&session.principal_id, "open.resolve", args) { Ok(v) => v, Err(e) => return self.open_resolve_err(session, 201, "InvalidRequestPayload", &e, ExitCode::Usage) };
        match self.idempotency.check(&scoped_key, &req_digest) {
            IdempotencyDecision::Replay(rec) => {
                let anchor = match self.flush_replay_durability(session, Some("CELL-DEC"), "open.resolve") { Ok(a) => a, Err(r) => return r };
                let data = BTreeMap::from([("already_prepared".into(), JsonValue::Bool(true)), ("status_ref".into(), JsonValue::string(&rec.status_ref)), ("outcome_json".into(), JsonValue::string(&rec.outcome_json))]);
                return self.reply_ok("open.resolve", anchor, data, format!("open resolve replay (already_prepared) for key {canonical_key}"));
            }
            IdempotencyDecision::Conflict { .. } => {
                return self.open_resolve_err(session, 560, "KeyConflict", "Idempotency key already committed with a different open.resolve payload.", ExitCode::Conflict);
            }
            IdempotencyDecision::Fresh => {}
        }

        let raw_id = args.get("open_id").or_else(|| args.get("id")).and_then(JsonValue::as_str).map(str::trim).unwrap_or("");
        let Some(open_row) = self.open_registry.resolve_id(raw_id).cloned() else {
            return self.open_resolve_err(session, 201, "UnknownOpenId", "Cannot resolve unknown OPEN identifier or alias.", ExitCode::DomainLaw);
        };
        let Some(decision) = args.get("decision").and_then(JsonValue::as_str).map(str::trim).filter(|s| !s.is_empty()) else {
            return self.open_resolve_err(session, 201, "MissingDecision", "open resolve requires non-empty --decision text.", ExitCode::Usage);
        };
        let decided_at = match args.get("decided_at") {
            None | Some(JsonValue::Null) => {
                match wall_clock_seconds().and_then(|now| Instant::from_unix_seconds(now).to_utc().map_err(|e| e.to_string())) {
                    Ok(utc) => format!("{}T{}Z", utc.date(), utc.time()),
                    Err(e) => return self.open_resolve_err(session, 542, "ClockUnavailable", &e, ExitCode::Degraded),
                }
            }
            Some(JsonValue::String(s)) => s.trim().to_owned(),
            Some(_) => return self.open_resolve_err(session, 201, "InvalidDecidedAt", "decided_at must be a canonical ISO date or UTC timestamp.", ExitCode::Usage),
        };
        let decided_unix = match parse_iso_timestamp_unix_secs(&decided_at) { Ok(v) => v, Err(msg) => return self.open_resolve_err(session, 201, "InvalidDecidedAt", msg, ExitCode::Usage) };
        let evidence_strs = match parse_string_list_arg(args, "evidence") { Ok(v) => v, Err(m) => return self.open_resolve_err(session, 201, "InvalidEvidence", &m, ExitCode::Usage) };
        if evidence_strs.is_empty() { return self.open_resolve_err(session, 201, "MissingEvidence", "open resolve requires at least one 64-hex evidence digest.", ExitCode::Usage); }
        let mut evidence_digests = Vec::with_capacity(evidence_strs.len());
        for hex_s in &evidence_strs {
            let Ok(d) = Digest::parse_hex(hex_s.trim()) else {
                return self.open_resolve_err(session, 201, "InvalidEvidenceDigest", &format!("evidence entry '{hex_s}' must be 64 lowercase hex characters."), ExitCode::Usage);
            };
            evidence_digests.push(d);
        }
        let gates_rerun = match parse_string_list_arg(args, "gates_rerun") { Ok(v) => v, Err(m) => return self.open_resolve_err(session, 201, "InvalidGatesRerun", &m, ExitCode::Usage) };
        let affected_sections = match parse_string_list_arg(args, "affected_sections") { Ok(v) => v, Err(m) => return self.open_resolve_err(session, 201, "InvalidAffectedSections", &m, ExitCode::Usage) };
        let supersedes = match optional_opt_str_arg(args, "supersedes") { Ok(v) => v, Err(m) => return self.open_resolve_err(session, 201, "InvalidSupersedes", m, ExitCode::Usage) };
        if let Some(id) = &supersedes
            && !self.find_committed_odr(id, None).is_some_and(|(_, _, prior)| {
                prior.get("open_id").and_then(JsonValue::as_str) == Some(open_row.id.as_str())
                    && decision_time(&prior).is_some_and(|time| time <= decided_unix)
            })
        {
            return self.open_resolve_err(session, 201, "InvalidSupersedes", "Supersedes must name an existing decision for this OPEN with an earlier or equal decision time.", ExitCode::DomainLaw);
        }
        let adr = match optional_opt_str_arg(args, "adr") { Ok(v) => v, Err(m) => return self.open_resolve_err(session, 201, "InvalidAdr", m, ExitCode::Usage) };
        let scope = match optional_opt_str_arg(args, "scope") { Ok(v) => v, Err(m) => return self.open_resolve_err(session, 201, "InvalidScope", m, ExitCode::Usage) };
        let expires_at = match optional_opt_str_arg(args, "expires_at") { Ok(v) => v, Err(m) => return self.open_resolve_err(session, 201, "InvalidExpiresAt", m, ExitCode::Usage) };

        // Validate complete §54.5 rule 5 ODR (including registered gates_rerun[] and ISO dates) BEFORE any CAS/ledger write!
        let odr = match OwnerDecisionRecord::build(OwnerDecisionInput {
            open_id: open_row.id.clone(),
            question_digest: open_row.question_digest,
            decision: decision.to_owned(),
            decider_role: "owner".into(),
            decided_at,
            evidence: evidence_digests,
            supersedes,
            affected_sections,
            gates_rerun,
            adr,
            scope,
            expires_at,
        }) {
            Ok(r) => r,
            Err(e) => {
                let title = if e.field == "gates_rerun" { "UnknownGate" } else { "InvalidOwnerDecision" };
                return self.open_resolve_err(session, 201, title, &e.to_string(), ExitCode::DomainLaw);
            }
        };

        let payload_map = BTreeMap::from([
            ("schema".into(), JsonValue::string("fpline.odr/1")),
            ("odr_id".into(), JsonValue::string(&odr.odr_id)),
            ("open_id".into(), JsonValue::string(&odr.open_id)),
            (
                "question_digest".into(),
                JsonValue::string(odr.question_digest.to_hex()),
            ),
            ("decision".into(), JsonValue::string(&odr.decision)),
            ("decider_role".into(), JsonValue::string(&odr.decider_role)),
            ("decider_principal".into(), JsonValue::string(&session.principal_id)),
            ("decided_at".into(), JsonValue::string(&odr.decided_at)),
            (
                "evidence".into(),
                JsonValue::Array(odr.evidence.iter().map(|d| JsonValue::string(d.to_hex())).collect()),
            ),
            (
                "supersedes".into(),
                odr.supersedes
                    .as_deref()
                    .map_or(JsonValue::Null, JsonValue::string),
            ),
            (
                "affected_sections".into(),
                JsonValue::Array(odr.affected_sections.iter().map(JsonValue::string).collect()),
            ),
            (
                "gates_rerun".into(),
                JsonValue::Array(odr.gates_rerun.iter().map(JsonValue::string).collect()),
            ),
            (
                "cell_gate_seq_at_decision".into(),
                JsonValue::unsigned(self.ledger.head(ContextId::CellGate).seq),
            ),
            (
                "adr".into(),
                odr.adr.as_deref().map_or(JsonValue::Null, JsonValue::string),
            ),
            (
                "scope".into(),
                odr.scope.as_deref().map_or(JsonValue::Null, JsonValue::string),
            ),
            (
                "expires_at".into(),
                odr.expires_at
                    .as_deref()
                    .map_or(JsonValue::Null, JsonValue::string),
            ),
            ("open_registry_digest".into(), JsonValue::string(self.open_registry.digest().to_hex())),
        ]);
        let mut data = BTreeMap::from([
            ("already_prepared".into(), JsonValue::Bool(false)),
            ("odr_id".into(), JsonValue::string(&odr.odr_id)),
            ("open_id".into(), JsonValue::string(&odr.open_id)),
            ("question_digest".into(), JsonValue::string(odr.question_digest.to_hex())),
            ("decider_role".into(), JsonValue::string(&odr.decider_role)),
            ("decided_at".into(), JsonValue::string(&odr.decided_at)),
            ("scope".into(), odr.scope.as_deref().map_or(JsonValue::Null, JsonValue::string)),
            ("expires_at".into(), odr.expires_at.as_deref().map_or(JsonValue::Null, JsonValue::string)),
            ("gates_rerun".into(), JsonValue::Array(odr.gates_rerun.iter().map(JsonValue::string).collect())),
        ]);
        let outcome_base = data.clone();
        let (cas_root, cell_seq, new_anchor) = match self.commit_keyed_cell_batch(session, "open.resolve", ContextId::CellDec, "batch-dec", "open.decision", "operator", odr.odr_id.clone(), payload_map, scoped_key, req_digest, odr.odr_id.clone(), move |cr, seq| {
            let mut m = outcome_base;
            m.insert("cell_dec_seq".into(), JsonValue::unsigned(seq));
            m.insert("cas_blake3".into(), JsonValue::string(cr.to_hex()));
            json::encode(&JsonValue::Object(m)).map(|b| String::from_utf8_lossy(&b).into_owned()).unwrap_or_default()
        }, TimeSource::Filing, decided_unix) {
            Ok(v) => v,
            Err(r) => return r,
        };
        data.insert("cell_dec_seq".into(), JsonValue::unsigned(cell_seq));
        data.insert("cas_blake3".into(), JsonValue::string(cas_root.to_hex()));
        self.reply_ok("open.resolve", Some(new_anchor), data, format!("recorded {} for {} at CELL-DEC seq {}", odr.odr_id, odr.open_id, cell_seq))
    }

    /// `fpline filing get <fact_id>` (`BD-092`): exact single-fact lookup supporting
    /// historical `--as-of <anc_>` cuts and explicit `--vintage <CELL-FIL seq>` selection
    /// from the authoritative append-only `CELL-FIL` ledger (never returning 201 after a
    /// newer revision overwrites the live projection row!).
    pub(crate) fn handle_filing_get(&self, session: &VerifiedSession, args: &BTreeMap<String, JsonValue>) -> ServiceReply {
        if let Err(e) = self.sessions.require_role(session, ServiceRoleCap::OperatorRead) { return self.reply_auth_err("filing.get", &e); }
        let fact_id = args
            .get("fact_id")
            .or_else(|| args.get("id"))
            .and_then(JsonValue::as_str)
            .map(str::trim)
            .unwrap_or("");
        if fact_id.is_empty() { return self.reply_refusal_for(Some(session), Some("CELL-FIL"), "filing.get", 201, "MissingFactId", "filing get requires <fact_id>.", ExitCode::Usage, vec![]); }
        let as_of = match optional_opt_str_arg(args, "as_of") { Ok(v) => v, Err(m) => return self.reply_refusal_for(Some(session), Some("CELL-FIL"), "filing.get", 201, "InvalidAsOf", m, ExitCode::Usage, vec![]) };
        let latest_at_cut = args.get("vintage").and_then(JsonValue::as_str) == Some("latest-at-cut");
        let vintage_seq = match args.get("vintage") {
            None | Some(JsonValue::Null) => None,
            Some(_) if latest_at_cut => None,
            Some(v) => match json_u64(v) {
                Some(s) if s > 0 => Some(s),
                _ => {
                    return self.reply_refusal_for(Some(session), Some("CELL-FIL"), "filing.get", 201, "InvalidVintage", "filing get --vintage must be a positive CELL-FIL sequence or latest-at-cut.", ExitCode::Usage, vec![]);
                }
            },
        };
        let allow_older_cut = match optional_bool_arg(args, "allow_older_cut", false) { Ok(v) => v, Err(m) => return self.reply_refusal_for(Some(session), Some("CELL-FIL"), "filing.get", 201, "InvalidFlag", m, ExitCode::Usage, vec![]) };

        let (required_cut, max_fil_seq, cut_anchor_digest) = if let Some(ref anc_id) = as_of {
            let Some(anc) = self.anchor_at(anc_id) else { return self.reply_refusal_for(Some(session), Some("CELL-FIL"), "filing.get", 201, "UnknownAnchor", "Requested --as-of anchor does not exist in this service node.", ExitCode::DomainLaw, vec![]); };
            let seq = anc
                .contexts
                .get(&ContextId::CellFil)
                .map_or(0, |h| h.seq);
            let cut = ProjectionCut::from_heads(
                anc_id.clone(),
                BTreeMap::from([("CELL-FIL".into(), seq)]),
            );
            (Some(cut), Some(seq), Some(anc.digest().to_hex()))
        } else {
            (None, None, None)
        };

        // Always check projection cut/rebuild readiness first (preserving 540/541 guards).
        let query = FilingQuery {
            allow_older_cut,
            required_cut,
            ..FilingQuery::default()
        };
        let ans = match self.projection.query_filing_facts(&query) {
            Ok(a) => a,
            Err(e) => {
                let (code, exit) = match e.refusal_code() {
                    Some("FPLINE-REF-540") => (540, ExitCode::Degraded),
                    Some("FPLINE-REF-541") => (541, ExitCode::Degraded),
                    Some("FPLINE-REF-101") => (101, ExitCode::DomainLaw),
                    _ => (542, ExitCode::Degraded),
                };
                return self.reply_refusal_for(Some(session), Some("CELL-FIL"), "filing.get", code, "ProjectionUnavailable", &e.to_string(), exit, vec![]);
            }
        };

        let effective_cap = max_fil_seq.unwrap_or_else(|| {
            ans.anchor.context_heads.get("CELL-FIL").copied().unwrap_or(0)
        });
        let revisions: BTreeMap<_, _> = self.ledger.batches_for(ContextId::CellFil).iter()
            .take_while(|batch| batch.seq <= effective_cap)
            .flat_map(|batch| batch.deltas.iter()
                .filter(|delta| delta.kind == "filing.fact" && delta.subject == fact_id)
                .filter_map(|delta| decode_filing_delta(batch.seq, delta).map(|row| (batch.seq, row))))
            .collect();
        if vintage_seq.is_none() && !latest_at_cut && revisions.len() > 1 {
            let vintages: Vec<_> = revisions.keys().take(12).copied().collect();
            let choices = vintages.iter().map(u64::to_string).collect::<Vec<_>>().join(", ");
            let suffix = if revisions.len() > 12 { ", …" } else { "" };
            let cut = as_of.or(Some(ans.anchor.anchor_id));
            return self.reply_vintage_required(
                session, fact_id, cut, vintages,
                format!("vintage_required: use --vintage latest-at-cut or an explicit CELL-FIL sequence: {choices}{suffix}."),
            );
        }
        if vintage_seq.is_some_and(|wanted| wanted > effective_cap) { return self.reply_refusal_for(Some(session), Some("CELL-FIL"), "filing.get", 208, "AvailabilityLookahead", "The requested CELL-FIL sequence is later than the selected cut.", ExitCode::DomainLaw, vec![]); }

        // Historical reads use the retained authority revisions rather than the latest projected row.
        let (row, served_from) = if max_fil_seq.is_some() || vintage_seq.is_some() {
            let mut revisions = revisions;
            let matched = match vintage_seq {
                Some(wanted) => revisions.remove(&wanted),
                None => revisions.pop_last().map(|(_, row)| row),
            };
            let Some(historical) = matched else { return self.reply_refusal_for(Some(session), Some("CELL-FIL"), "filing.get", 201, "FactNotFound", "Requested filing fact_id was not found at the selected --as-of cut / --vintage.", ExitCode::DomainLaw, vec![]); };
            (historical, "ledger_cut")
        } else {
            let Some(live) = ans.value.into_iter().find(|r| r.fact_id == fact_id) else { return self.reply_refusal_for(Some(session), Some("CELL-FIL"), "filing.get", 201, "FactNotFound", "Requested filing fact_id was not found at the current cut.", ExitCode::DomainLaw, vec![]); };
            (live, "projection")
        };

        let mut data = BTreeMap::new();
        data.insert("fact_id".into(), JsonValue::string(&row.fact_id));
        data.insert("company_id".into(), JsonValue::string(&row.company_id));
        data.insert("form_kind".into(), JsonValue::string(&row.form_kind));
        data.insert("report_year".into(), JsonValue::unsigned(u64::from(row.report_year)));
        data.insert("schedule".into(), JsonValue::string(&row.schedule));
        data.insert("line_code".into(), JsonValue::string(&row.line_code));
        data.insert("account".into(), JsonValue::string(&row.account));
        data.insert("amount_mantissa".into(), JsonValue::string(row.amount_mantissa.to_string()));
        data.insert("amount_scale".into(), JsonValue::unsigned(u64::from(row.amount_scale)));
        data.insert("amount_unit".into(), JsonValue::string(&row.amount_unit));
        data.insert("cell_fil_seq".into(), JsonValue::unsigned(row.seq));
        data.insert("vintage".into(), JsonValue::unsigned(row.seq));
        data.insert("served_from".into(), JsonValue::string(served_from));
        data.insert("source_cas_digest".into(), JsonValue::string(hex_bytes(&row.source_cas_digest)));
        data.insert("projection_backend".into(), JsonValue::string(ans.backend.as_str()));
        if let Some(anc_dig) = cut_anchor_digest {
            data.insert("cut_anchor_digest".into(), JsonValue::string(anc_dig));
        } else {
            data.insert("projection_digest".into(), JsonValue::string(hex_bytes(&ans.projection_digest)));
        }
        let served_anchor = as_of.unwrap_or(ans.anchor.anchor_id);
        self.reply_ok("filing.get", Some(served_anchor), data, format!("filing fact {} (vintage={})", row.fact_id, row.seq))
    }

    fn reply_vintage_required(&self, session: &VerifiedSession, fact_id: &str, cut: Option<String>, vintages: Vec<u64>, why: String) -> ServiceReply {
        let verb = "filing.get";
        // Every action repeats the fact identifier in the bounded NDJSON envelope.
        if fact_id.len() > 4096 { return self.reply_refusal_for(Some(session), Some("CELL-FIL"), verb, 221, "VintageUnspecified", &why, ExitCode::DomainLaw, vec![]); }
        let row = VerbRow {
            id: verb.into(), class: VerbClass::Read, effect: VerbEffect::None, key_family: None,
            modes: vec![Mode::Gym, Mode::Shadow, Mode::Live],
            input_schema: "urn:fpline:filing.get:input:1".into(),
            output_schema: "urn:fpline:filing.get:output:1".into(),
            refusals: vec![], idempotency: Idempotency::None, examples: vec![],
            mcp_cluster: "ratebase".into(), tui_view: "filing".into(), required_principal: None,
        };
        let ctx = ActionContext {
            world: self.sessions.active_world(), mode: self.mode, principal: &session.principal_id,
            interactive: session.surface == crate::session::CallerSurface::InteractiveHuman,
            expected_schema_version: 1,
        };
        let policies = std::iter::once(JsonValue::string("latest-at-cut"))
            .chain(vintages.into_iter().map(JsonValue::unsigned));
        let actions: Vec<_> = policies.filter_map(|vintage| {
            let mut args = BTreeMap::from([("fact_id".into(), JsonValue::string(fact_id)), ("vintage".into(), vintage)]);
            if let Some(id) = &cut {
                args.insert("as_of".into(), JsonValue::string(id));
            }
            Action::from_registry(&row, ActionSpec {
                schema_version: 1, args, anchor: cut.clone(),
                route: Some(McpRoute { cluster: "ratebase".into(), tool: "filing_get".into() }),
                key: ActionKey::None, bindings: ActionBindings::default(),
                why: "Read the selected filing vintage at this cut.".into(),
            }, &ctx).ok()
        }).collect();
        let refusal = Refusal::new(221, "VintageUnspecified", &why, vec![], actions.clone())
            .expect("bounded vintage-refusal text");
        let envelope = Envelope::from_outcome(verb, cut, self.mode, Err(refusal))
            .and_then(|env| env.with_actions(actions))
            .expect("bounded vintage-refusal actions");
        ServiceReply { envelope, exit: ExitCode::DomainLaw, human: format!("FPLINE-REF-221 VintageUnspecified: {why}") }
    }

    fn resolve_dec_cut(&self, args: &BTreeMap<String, JsonValue>) -> Result<(Option<u64>, Option<String>), String> {
        // A failed anchor publication can leave new CELL-DEC batches beyond the
        // latest published cut. Both read paths must cap history at the named cut.
        let id = optional_opt_str_arg(args, "as_of").map_err(str::to_owned)?
            .or_else(|| self.latest_anchor_id.clone())
            .ok_or("no published anchor for CELL-DEC")?;
        let anchor = self.anchor_at(&id).ok_or_else(|| format!("unavailable CELL-DEC anchor '{id}'"))?;
        let seq = anchor.contexts.get(&ContextId::CellDec).map_or(0, |head| head.seq);
        Ok((Some(seq), Some(id)))
    }

    fn open_as_of(&self, args: &BTreeMap<String, JsonValue>) -> Result<i64, String> {
        match args.get("as_of_date") {
            Some(JsonValue::String(raw)) => return parse_iso_timestamp_unix_secs(raw.trim()).map_err(str::to_owned),
            None | Some(JsonValue::Null) => {}
            Some(_) => return Err("as_of_date must be an ISO YYYY-MM-DD or YYYY-MM-DDTHH:MM:SSZ string".into()),
        }
        match optional_opt_str_arg(args, "as_of").map_err(str::to_owned)? {
            Some(id) => self.anchor_observed_at(&id).ok_or_else(|| format!("missing observation time for anchor '{id}'")),
            None => wall_clock_seconds(),
        }
    }

    fn all_committed_open_decisions(&self, max_seq: Option<u64>) -> BTreeMap<String, Vec<JsonValue>> {
        let mut out: BTreeMap<String, Vec<JsonValue>> = BTreeMap::new();
        for b in self.ledger.batches_for(ContextId::CellDec) {
            if max_seq.is_some_and(|cap| b.seq > cap) { break; }
            for d in &b.deltas {
                if d.kind != "open.decision" { continue; }
                if let Ok(JsonValue::Object(mut map)) = json::parse(&d.payload)
                    && let Some(open_id) = map.get("open_id").and_then(JsonValue::as_str).map(ToOwned::to_owned)
                {
                    map.remove("_idem_key");
                    map.remove("_idem_req_digest");
                    map.remove("_idem_principal");
                    map.remove("_idem_status_ref");
                    map.insert("cell_dec_seq".into(), JsonValue::unsigned(b.seq));
                    if let Some(root) = d.cas_root {
                        map.insert("cas_blake3".into(), JsonValue::string(root.to_hex()));
                    }
                    out.entry(open_id).or_default().push(JsonValue::Object(map));
                }
            }
        }
        out
    }

    fn committed_open_decisions_for(&self, open_id: &str, max_seq: Option<u64>) -> Vec<JsonValue> {
        self.all_committed_open_decisions(max_seq)
            .remove(open_id)
            .unwrap_or_default()
    }

    pub(crate) fn find_committed_odr(&self, odr_id: &str, max_seq: Option<u64>) -> Option<(u64, Option<Digest>, JsonValue)> {
        for b in self.ledger.batches_for(ContextId::CellDec) {
            if max_seq.is_some_and(|cap| b.seq > cap) { break; }
            for d in &b.deltas {
                if d.kind == "open.decision"
                    && d.subject == odr_id
                    && let Ok(JsonValue::Object(mut map)) = json::parse(&d.payload)
                {
                    map.remove("_idem_key");
                    map.remove("_idem_req_digest");
                    map.remove("_idem_principal");
                    map.remove("_idem_status_ref");
                    return Some((b.seq, d.cas_root, JsonValue::Object(map)));
                }
            }
        }
        None
    }

    fn screen_write_key(&self, session: &VerifiedSession, verb: &str, raw: Option<&str>, coords: [&str; 4]) -> Result<String, Box<ServiceReply>> {
        let Some((raw, key)) = raw.and_then(|s| IdempotencyKey::parse(s).ok().map(|key| (s, key))) else {
            return Err(Box::new(self.reply_refusal(verb, 201, "InvalidIdempotencyKey", "Supply --key fpline1:<world>:<family>:<cid>:<subject>:FY<year>:g0.", ExitCode::Usage, vec![])));
        };
        if key.world() != self.sessions.active_world() { return Err(Box::new(self.reply_refusal_for(Some(session), Some("CELL-SCR"), verb, 305, "WorldMismatch", "Idempotency key must name the active world.", ExitCode::Authorization, vec![]))); }
        if !raw.split(':').skip(2).take(4).eq(coords) { return Err(Box::new(self.reply_refusal(verb, 201, "InvalidIdempotencyKey", "Idempotency key must bind the verb family, CID, screen subject and filing year.", ExitCode::Usage, vec![]))); }
        Ok(scoped_idem_key(self.sessions.active_world(), &session.principal_id, raw))
    }

    fn find_committed_screen(&self, screen_id: &str) -> Option<(ContextRef, Digest, BTreeMap<String, JsonValue>)> {
        let suffix = screen_id.strip_prefix("rsc_")?;
        if suffix.len() != 16 { return None; }
        for batch in self.ledger.batches_for(ContextId::CellScr) {
            for delta in &batch.deltas {
                if delta.kind == "screen.ratebase" && delta.subject == screen_id {
                    let root = delta.cas_root?;
                    if !root.to_hex().starts_with(suffix) { return None; }
                    let (_, bytes) = self.cas.get_verified(root).ok()?;
                    if let Ok(JsonValue::Object(data)) = json::parse(&bytes) {
                        return Some((ContextRef {
                            context: ContextId::CellScr, seq: batch.seq, digest: batch.digest(),
                        }, root, data));
                    }
                }
            }
        }
        None
    }

    fn screen_head_witness(&self, session: &VerifiedSession, verb: &str, args: &BTreeMap<String, JsonValue>) -> Result<HeadWitness, Box<ServiceReply>> {
        let expected = match args.get("expect_anchor") {
            None | Some(JsonValue::Null) => self.ledger.head(ContextId::CellScr),
            Some(JsonValue::String(id)) => {
                let Some(anchor) = self.anchor_at(id) else {
                    return Err(Box::new(self.reply_refusal_for(Some(session), Some("CELL-SCR"), verb, 561, "StaleAnchor", "Refresh the CELL-SCR write witness from a retained anchor.", ExitCode::Conflict, vec![])));
                };
                anchor.contexts.get(&ContextId::CellScr).copied().unwrap_or(ContextHead::GENESIS)
            }
            Some(_) => return Err(Box::new(self.reply_refusal(verb, 201, "InvalidWitness", "--expect-anchor requires an anchor ID.", ExitCode::Usage, vec![]))),
        };
        Ok(HeadWitness { context: ContextId::CellScr, subject: "*".into(), expected_seq: expected.seq, expected_digest: expected.digest, })
    }

    fn screen_append_refusal(&self, session: &VerifiedSession, verb: &str, error: LedgerError) -> ServiceReply {
        let (code, title, exit) = match &error {
            LedgerError::StaleWitness { .. } => (561, "StaleAnchor", ExitCode::Conflict),
            LedgerError::PersistenceFault { .. } => (505, "Indeterminate", ExitCode::Indeterminate),
            LedgerError::DuplicateWriter { .. } => (306, "DuplicateWriter", ExitCode::Authorization),
            LedgerError::Law(law) => (law.code, law.title, ExitCode::try_from(law.exit_code).unwrap_or(ExitCode::DomainLaw)),
            LedgerError::WriterDegraded(_) | LedgerError::StoreLocked { .. } => (542, "WriterDegraded", ExitCode::Degraded),
            _ => (542, "LedgerAppendFailed", ExitCode::Degraded),
        };
        self.reply_refusal_for(Some(session), Some("CELL-SCR"), verb, code, title, &error.to_string(), exit, vec![])
    }

    fn check_wording_text(&self, verb: &str, text: &str) -> Option<ServiceReply> {
        let lint = self.wording.as_ref()?;
        let verdict = lint.check_text(RenderContext::Ratebase, text);
        if verdict.passed { return None; }
        let first = &verdict.findings[0];
        let title = if first.refusal_code == 307 { "FlagAssertion" } else { "BannedWording" };
        Some(self.reply_refusal(verb, first.refusal_code, title, &first.replacement, ExitCode::Authorization, vec![first.rule_id.clone()]))
    }

    /// Assemble a wording-checked internal draft from a committed screen and its filing cut.
    pub(crate) fn handle_packet_prepare(&mut self, session: &VerifiedSession, args: &BTreeMap<String, JsonValue>, idem_key: Option<&str>) -> ServiceReply {
        let verb = "packet.prepare";
        if let Err(e) = self.sessions.require_role(session, ServiceRoleCap::FilingWrite) { return self.reply_auth_err(verb, &e); }
        let kind = match optional_str_arg(args, "kind", "ratebase") { Ok(v) => v, Err(msg) => return self.reply_refusal(verb, 201, "InvalidKind", msg, ExitCode::Usage, vec![]) };
        if kind != "ratebase" { return self.reply_refusal(verb, 201, "UnsupportedPacketKind", "M0 packet prepare supports --kind ratebase.", ExitCode::Usage, vec![]); }
        let company_id = match optional_opt_str_arg(args, "company_id") { Ok(v) => v, Err(msg) => return self.reply_refusal(verb, 201, "InvalidCompanyId", msg, ExitCode::Usage, vec![]) };
        let summary_note = match optional_str_arg(args, "summary_note", "Preliminary ratebase screen assembled from admitted filing facts; screen-only evidence.") { Ok(v) => v, Err(msg) => return self.reply_refusal(verb, 201, "InvalidSummaryNote", msg, ExitCode::Usage, vec![]) };
        let title_opt = match optional_opt_str_arg(args, "title") { Ok(v) => v, Err(msg) => return self.reply_refusal(verb, 201, "InvalidTitle", msg, ExitCode::Usage, vec![]) };
        let screen_ref = match optional_opt_str_arg(args, "screen_ref") { Ok(v) => v, Err(msg) => return self.reply_refusal(verb, 201, "InvalidScreenRef", msg, ExitCode::Usage, vec![]) };
        // Enforce unified wording lint (`BD-019` / `INV-RB-02`) before admitting packet prose!
        for authored in [Some(summary_note), title_opt.as_deref()].into_iter().flatten() {
            if let Some(reply) = self.check_wording_text(verb, authored) { return reply; }
        }
        let Some(cid) = company_id.as_deref().filter(|id| is_cid(id)) else { return self.reply_refusal(verb, 201, "InvalidCompanyId", "Packet requires --cid C followed by six digits.", ExitCode::Usage, vec![]); };
        let Some(sref) = screen_ref.as_deref() else { return self.reply_refusal(verb, 201, "ScreenRequired", "Select a committed --screen rsc_ record.", ExitCode::Usage, vec![]); };
        let Some((screen_commit, screen_cas, screen)) = self.find_committed_screen(sref) else { return self.reply_refusal_for(Some(session), Some("CELL-SCR"), verb, 201, "UnknownScreenRef", "Select an available committed CELL-SCR screen.", ExitCode::DomainLaw, vec![]); };
        let scope_error = || self.reply_refusal_for(Some(session), Some("CELL-SCR"), verb, 201, "ScreenScopeMismatch", "Select a screen committed for the requested company and filing year.", ExitCode::DomainLaw, vec![]);
        let Some(year) = screen.get("report_year").and_then(json_u64) else {
            return scope_error();
        };
        if screen.get("company_id").and_then(JsonValue::as_str) != Some(cid) { return scope_error(); }
        let scoped_key = match self.screen_write_key(session, verb, idem_key, ["pkt", cid, sref, &format!("FY{year}")]) {
            Ok(key) => key,
            Err(reply) => return *reply,
        };
        let req_digest = match request_fingerprint(&session.principal_id, verb, args) { Ok(v) => v, Err(m) => return self.reply_refusal(verb, 201, "InvalidRequestPayload", &m, ExitCode::Usage, vec![]) };
        let cut_id = screen.get("cut_anchor_id").and_then(JsonValue::as_str);
        match self.idempotency.check(&scoped_key, &req_digest) {
            IdempotencyDecision::Replay(rec) => {
                let _ = match self.flush_replay_durability(session, Some("CELL-SCR"), verb) { Ok(a) => a, Err(r) => return r };
                let data = BTreeMap::from([("already_prepared".into(), JsonValue::Bool(true)), ("status_ref".into(), JsonValue::string(&rec.status_ref)), ("outcome_json".into(), JsonValue::string(&rec.outcome_json))]);
                return self.reply_ok(verb, cut_id.map(str::to_owned), data, format!("packet prepare replay for {}", rec.status_ref));
            }
            IdempotencyDecision::Conflict { .. } => {
                return self.reply_refusal_for(Some(session), Some("CELL-SCR"), verb, 560, "KeyConflict", "Idempotency key already committed with a different packet payload.", ExitCode::Conflict, vec![]);
            }
            IdempotencyDecision::Fresh => {}
        }
        let cut_error = || self.reply_refusal_for(Some(session), Some("CELL-FIL"), verb, 201, "ScreenCutUnavailable", "Select a screen whose original anchor and filing history are retained.", ExitCode::DomainLaw, vec![]);
        let Some(cut_id) = cut_id else {
            return cut_error();
        };
        let Some(anchor) = self.anchor_at(cut_id) else {
            return cut_error();
        };
        if args.get("as_of").is_some_and(|cut| cut.as_str() != Some(cut_id)) { return cut_error(); }
        let cut_digest = anchor.digest().to_hex();
        let cut_seq = anchor.contexts.get(&ContextId::CellFil).map_or(0, |head| head.seq);
        if screen.get("cut_anchor_digest").and_then(JsonValue::as_str) != Some(cut_digest.as_str())
            || screen.get("cell_fil_seq").and_then(json_u64) != Some(cut_seq)
        {
            return cut_error();
        }
        if screen.get("recipe").and_then(JsonValue::as_str) != Some("ror_interval") { return self.reply_refusal_for(Some(session), Some("CELL-SCR"), verb, 272, "RateBasisJoinMissing", "This packet needs an admitted RateBasis join at the screen cut or BD-081's frozen Keystone known-basis fixture.", ExitCode::DomainLaw, vec![]); }
        let witness = match self.screen_head_witness(session, verb, args) { Ok(v) => v, Err(refusal) => return *refusal };
        let batches = self.ledger.batches_for(ContextId::CellFil);
        if cut_seq != 0 && !batches.iter().any(|batch| {
            batch.seq == cut_seq && Some(batch.digest()) == anchor.contexts.get(&ContextId::CellFil).map(|head| head.digest)
        }) {
            return cut_error();
        }
        let mut facts = BTreeMap::new();
        for batch in batches.iter().take_while(|batch| batch.seq <= cut_seq) {
            for delta in batch.deltas.iter().filter(|delta| delta.kind == "filing.fact") {
                let Some(row) = decode_filing_delta(batch.seq, delta) else {
                    return cut_error();
                };
                facts.insert(row.fact_id.clone(), row);
            }
        }
        let facts: Vec<_> = facts.into_values()
            .filter(|row| row.company_id == cid && u64::from(row.report_year) <= year)
            .collect();

        if facts.is_empty() { return self.reply_refusal("packet.prepare", 201, "NoAdmittedFacts", "Cannot prepare a ratebase evidence packet with zero admitted filing facts.", ExitCode::DomainLaw, vec![]); }

        let fact_refs: Vec<JsonValue> = facts
            .iter()
            .map(|r| {
                JsonValue::Object(BTreeMap::from([
                    ("fact_id".into(), JsonValue::string(&r.fact_id)),
                    ("company_id".into(), JsonValue::string(&r.company_id)),
                    ("form_kind".into(), JsonValue::string(&r.form_kind)),
                    ("report_year".into(), JsonValue::unsigned(u64::from(r.report_year))),
                    ("amount_mantissa".into(), JsonValue::string(r.amount_mantissa.to_string())),
                    ("amount_scale".into(), JsonValue::unsigned(u64::from(r.amount_scale))),
                    ("source_cas_digest".into(), JsonValue::string(hex_bytes(&r.source_cas_digest))),
                ]))
            })
            .collect();
        let mut packet_map = BTreeMap::from([
            ("schema".into(), JsonValue::string("fpline.packet.ratebase/1")),
            ("status".into(), JsonValue::string("screen-only-internal-draft")),
            ("anchor".into(), JsonValue::string(cut_id)),
            ("cut_anchor_digest".into(), JsonValue::string(&cut_digest)),
            ("cell_fil_seq".into(), JsonValue::unsigned(cut_seq)),
            ("company_id".into(), JsonValue::string(cid)),
            ("report_year".into(), JsonValue::unsigned(year)),
            ("prepared_by".into(), JsonValue::string(&session.principal_id)),
            ("summary_note".into(), JsonValue::string(summary_note)),
            ("fact_count".into(), JsonValue::unsigned(fact_refs.len() as u64)),
            ("facts".into(), JsonValue::Array(fact_refs)),
        ]);
        if let Some(ref title) = title_opt {
            packet_map.insert("title".into(), JsonValue::string(title));
        }
        packet_map.insert("screen_ref".into(), JsonValue::string(sref));
        packet_map.insert("screen_cell_scr_seq".into(), JsonValue::unsigned(screen_commit.seq));
        packet_map.insert("screen_cas_blake3".into(), JsonValue::string(screen_cas.to_hex()));
        let decision_hdr_meta = match args.get("decision_header") {
            None | Some(JsonValue::Null) => None,
            Some(hv @ JsonValue::Object(_)) => {
                let Ok(hb) = json::encode(hv) else { return self.reply_refusal(verb, 201, "InvalidDecisionHeader", "cannot encode decision_header JSON.", ExitCode::Usage, vec![]); };
                let hdr = match fpline_formats::decision_header::ManifoldDecisionHeader::from_json_bytes(&hb) {
                    Ok(h) => h,
                    Err(e) => return self.reply_refusal(verb, 201, "InvalidDecisionHeader", &format!("BD-396 decision_header validation failed: {e}"), ExitCode::DomainLaw, vec![]),
                };
                let (Ok(cid_h), Ok(cdig_h), Ok(canon_b)) = (hdr.content_id(), hdr.content_digest(), hdr.to_canonical_json_bytes()) else {
                    return self.reply_refusal(verb, 542, "DecisionHeaderDigestFailed", "failed computing canonical validated decision_header.", ExitCode::Degraded, vec![]);
                };
                let Ok(canon_v) = json::parse(&canon_b) else {
                    return self.reply_refusal(verb, 542, "DecisionHeaderDigestFailed", "failed parsing canonical decision_header.", ExitCode::Degraded, vec![]);
                };
                Some((cid_h, hex_bytes(&cdig_h), canon_v))
            }
            Some(_) => return self.reply_refusal(verb, 201, "InvalidDecisionHeader", "decision_header must be a JSON object.", ExitCode::Usage, vec![]),
        };
        if let Some((ref hid, ref hdig, ref hval)) = decision_hdr_meta {
            packet_map.insert("decision_header_id".into(), JsonValue::string(hid));
            packet_map.insert("decision_header_digest".into(), JsonValue::string(hdig));
            packet_map.insert("decision_header".into(), hval.clone());
        }
        packet_map.insert("write_key_digest".into(), JsonValue::string(fpline_core::hash::hash(scoped_key.as_bytes()).to_hex()));
        let packet_bytes = match json::encode(&JsonValue::Object(packet_map.clone())) { Ok(v) => v, Err(e) => return self.reply_refusal_for(Some(session), Some("CELL-SCR"), "packet.prepare", 542, "PacketEncodeFailed", &e.to_string(), ExitCode::Degraded, vec![]) };
        let (cas_manifest, _) = match self.cas.put_bytes(&packet_bytes) { Ok(v) => v, Err(e) => return self.reply_refusal_for(Some(session), Some("CELL-SCR"), "packet.prepare", 542, "CasWriteFailed", &e.to_string(), ExitCode::Degraded, vec![]) };
        let packet_id = format!("pkt_{}", &cas_manifest.root.to_hex()[..16]);

        let head = self.ledger.head(ContextId::CellScr);
        let next_seq = head.seq + 1;
        let mut data = BTreeMap::new();
        data.insert("already_prepared".into(), JsonValue::Bool(false));
        data.insert("packet_id".into(), JsonValue::string(&packet_id));
        data.insert("kind".into(), JsonValue::string(kind));
        data.insert("status".into(), JsonValue::string("screen-only-internal-draft"));
        data.insert("fact_count".into(), JsonValue::unsigned(facts.len() as u64));
        data.insert("cas_blake3".into(), JsonValue::string(cas_manifest.root.to_hex()));
        data.insert("cell_scr_seq".into(), JsonValue::unsigned(next_seq));
        data.insert("screen_ref".into(), JsonValue::string(sref));
        data.insert("screen_cell_scr_seq".into(), JsonValue::unsigned(screen_commit.seq));
        data.insert("cut_anchor_id".into(), JsonValue::string(cut_id));
        data.insert("cut_anchor_digest".into(), JsonValue::string(&cut_digest));
        data.insert("cell_fil_seq".into(), JsonValue::unsigned(cut_seq));
        if let Some((ref hid, ref hdig, _)) = decision_hdr_meta {
            data.insert("decision_header_id".into(), JsonValue::string(hid));
            data.insert("decision_header_digest".into(), JsonValue::string(hdig));
        }

        let outcome_json = json::encode(&JsonValue::Object(data.clone())).unwrap_or_default();
        let outcome_json = String::from_utf8(outcome_json).expect("canonical JSON is UTF-8");
        crate::daemon::insert_idem_fields(&mut packet_map, &scoped_key, &req_digest, &session.principal_id, &packet_id, Some(&outcome_json));
        let payload = match json::encode(&JsonValue::Object(packet_map)) { Ok(v) => v, Err(e) => return self.reply_refusal_for(Some(session), Some("CELL-SCR"), verb, 542, "PacketEncodeFailed", &e.to_string(), ExitCode::Degraded, vec![]) };
        let evidence = TimeEvidence::new(TimeSource::Filing, Instant::from_unix_seconds(1_751_328_000), Some(1)).expect("time evidence");
        let delta = DeltaRecord { subject: packet_id.clone(), kind: "packet.ratebase".into(), lane: "operator".into(), cas_root: Some(cas_manifest.root), refs: vec![screen_commit], payload };
        let receipt = match self.append_durable_delta(ContextId::CellScr, "batch-scr", delta, witness, evidence) {
            Ok(r) => r,
            Err(e) => return self.screen_append_refusal(session, verb, e),
        };
        self.idempotency.record_committed_in_memory(StoredIdempotencyRecord { key: scoped_key, request_digest: req_digest, origin_principal: session.principal_id.clone(), status_ref: packet_id.clone(), outcome_json });

        let anchor_id = match self.publish_current_anchor() { Ok(v) => v, Err(e) => return self.reply_refusal_for(Some(session), Some("CELL-SCR"), "packet.prepare", 505, "Indeterminate", &format!("CELL-SCR committed seq {} ({packet_id}) but anchor publish failed: {e}", receipt.seq), ExitCode::Indeterminate, vec![]) };

        if let Err(e) = self.idempotency.persist() { return self.reply_refusal_for(Some(session), Some("CELL-SCR"), "packet.prepare", 505, "Indeterminate", &format!("CELL-SCR committed seq {} but idempotency table persist failed (replay with same key): {e}", receipt.seq), ExitCode::Indeterminate, vec![]); }
        self.reply_ok("packet.prepare", Some(anchor_id), data, format!("prepared ratebase packet {packet_id} ({} facts, cas={})", facts.len(), &cas_manifest.root.to_hex()[..12]))
    }

    /// Exact 18 CFR 342.3 / 343.2 Preliminary Percentage Comparison Test wired to `fpline-regscreen::pct::evaluate`.
    #[cfg(feature = "m0")]
    pub(crate) fn handle_ratebase_pct(&self, session: &VerifiedSession, args: &BTreeMap<String, JsonValue>) -> ServiceReply {
        let require_complete = match optional_bool_arg(args, "require_complete", false) { Ok(v) => v, Err(m) => return self.reply_refusal("ratebase.pct", 201, "InvalidFlag", m, ExitCode::Usage, vec![]) };
        self.evaluate_ratebase_pct_reply(session, args, "ratebase.pct", require_complete)
    }

    #[cfg(feature = "m0")]
    fn evaluate_ratebase_pct_reply(&self, session: &VerifiedSession, args: &BTreeMap<String, JsonValue>, verb: &str, require_complete: bool) -> ServiceReply {
        if let Err(e) = self.sessions.require_role(session, ServiceRoleCap::OperatorRead) { return self.reply_auth_err(verb, &e); }
        let draft_note = match optional_opt_str_arg(args, "draft_note") { Ok(v) => v, Err(m) => return self.reply_refusal(verb, 201, "InvalidDraftNote", m, ExitCode::Usage, vec![]) };
        if let Some(ref note) = draft_note
            && let Some(reply) = self.check_wording_text(verb, note)
        {
            return reply;
        }

        let parse_opt_i128 = |key: &str| -> Result<Option<i128>, String> {
            match args.get(key) {
                None | Some(JsonValue::Null) => Ok(None),
                Some(JsonValue::String(s)) => s
                    .parse::<i128>()
                    .map(Some)
                    .map_err(|_| format!("{key} must be an exact signed i128 string")),
                Some(_) => Err(format!("{key} must be an exact signed i128 string")),
            }
        };

        let prior_rate_u = match parse_opt_i128("prior_rate_units") { Ok(v) => v, Err(m) => return self.reply_refusal(verb, 201, "InvalidOperand", &m, ExitCode::Usage, vec![]) };
        let proposed_rate_u = match parse_opt_i128("proposed_rate_units") { Ok(v) => v, Err(m) => return self.reply_refusal(verb, 201, "InvalidOperand", &m, ExitCode::Usage, vec![]) };
        let earlier_cos_cents = match parse_opt_i128("earlier_cos_cents") { Ok(v) => v, Err(m) => return self.reply_refusal(verb, 201, "InvalidOperand", &m, ExitCode::Usage, vec![]) };
        let later_cos_cents = match parse_opt_i128("later_cos_cents") { Ok(v) => v, Err(m) => return self.reply_refusal(verb, 201, "InvalidOperand", &m, ExitCode::Usage, vec![]) };

        let Ok(basis_id) = fpline_units::BasisId::new("BASE-BBL-60F-GSV") else {
            return self.reply_refusal(verb, 180, "BasisError", "Invalid barrel basis.", ExitCode::DomainLaw, vec![]);
        };
        let make_price = |units: Option<i128>| -> Result<Option<fpline_money::Price>, String> {
            units
                .map(|u| {
                    fpline_money::Price::new(
                        fpline_money::Ccy::Usd,
                        u,
                        fpline_tariff::ceiling::CEILING_SCALE,
                        fpline_units::KindAndBasis {
                            kind: "liq_volume",
                            basis: basis_id.clone(),
                        },
                    )
                    .map_err(|e| e.to_string())
                })
                .transpose()
        };
        let prior_filed_rate = match make_price(prior_rate_u) { Ok(v) => v, Err(m) => return self.reply_refusal(verb, 182, "InvalidPrice", &m, ExitCode::DomainLaw, vec![]) };
        let proposed_rate = match make_price(proposed_rate_u) { Ok(v) => v, Err(m) => return self.reply_refusal(verb, 182, "InvalidPrice", &m, ExitCode::DomainLaw, vec![]) };
        let inputs = fpline_regscreen::pct::PctInputs {
            prior_filed_rate,
            proposed_rate,
            earlier_filed_cos: earlier_cos_cents.map(|c| fpline_money::Money::new(fpline_money::Ccy::Usd, c)),
            later_filed_cos: later_cos_cents.map(|c| fpline_money::Money::new(fpline_money::Ccy::Usd, c)),
        };

        let report = match fpline_regscreen::pct::evaluate(inputs) { Ok(v) => v, Err(e) => return self.reply_refusal(verb, 180, "PctEvalFailed", &e.to_string(), ExitCode::DomainLaw, vec![]) };
        if require_complete && report.disposition() == fpline_regscreen::pct::PctDisposition::Undecidable {
            let reason_list: Vec<String> = report.reasons().iter().map(|r| format!("{r:?}")).collect();
            return self.reply_refusal(verb, 270, "FilingIncomplete", "PCT screen requires complete rate and cost-of-service operands when require_complete is set.", ExitCode::DomainLaw, reason_list);
        }

        let disp_str = match report.disposition() {
            fpline_regscreen::pct::PctDisposition::BelowThreshold => "below_threshold",
            fpline_regscreen::pct::PctDisposition::AboveThreshold => "above_threshold",
            fpline_regscreen::pct::PctDisposition::Undecidable => "undecidable",
        };
        let reasons: Vec<JsonValue> = report
            .reasons()
            .iter()
            .map(|r| JsonValue::string(format!("{r:?}")))
            .collect();

        let mut data = BTreeMap::new();
        data.insert("recipe".into(), JsonValue::string("pct"));
        data.insert("disposition".into(), JsonValue::string(disp_str));
        data.insert("threshold_pp".into(), JsonValue::unsigned(fpline_regscreen::pct::THRESHOLD_PERCENTAGE_POINTS as u64));
        data.insert("reasons".into(), JsonValue::Array(reasons));
        data.insert("function_digest".into(), JsonValue::string(fpline_regscreen::pct::function_digest().to_hex()));
        if let Some(rc) = report.rate_change_percent() {
            data.insert("rate_change_pct_exact".into(), JsonValue::string(format!("{}/{}", rc.numerator(), rc.denominator())));
        }
        if let Some(cc) = report.cos_change_percent() {
            data.insert("cos_change_pct_exact".into(), JsonValue::string(format!("{}/{}", cc.numerator(), cc.denominator())));
        }
        if let Some(gap) = report.gap_percentage_points() {
            data.insert("gap_pp_exact".into(), JsonValue::string(format!("{}/{}", gap.numerator(), gap.denominator())));
        }
        // Attach six-place nearest-half display under an explicit RoundingRule.
        if let (Ok(rule_id), Ok(src)) = (
            fpline_core::RuleId::new("ROUND-PCT-DISPLAY-1"),
            fpline_units::Source::new("18 CFR 342.3 display", hash(b"18-cfr-342-3-display")),
        ) && let Ok(rule) =
            fpline_units::RoundingRule::new(rule_id, fpline_units::RoundingMode::HalfEven, src)
            && let Ok(disp) = report.display(&rule)
            && let Some(g) = disp.gap_percentage_points()
        {
            data.insert("gap_pp_display_micro".into(), JsonValue::string(g.mantissa().to_string()));
            data.insert("gap_pp_display".into(), JsonValue::string(g.to_string()));
        }
        let anchor = self.latest_anchor_id.clone();
        self.reply_ok(verb, anchor, data, format!("ratebase pct screen: disposition={disp_str}"))
    }

    /// `fpline ratebase screen run` (`BD-092`): unified M0 Ratebase screen dispatcher
    /// over real `fpline-tariff`, `fpline-regscreen`, and `fpline-ratebase` engines.
    #[cfg(feature = "m0")]
    pub(crate) fn handle_ratebase_screen(&self, session: &VerifiedSession, args: &BTreeMap<String, JsonValue>) -> ServiceReply {
        if let Err(e) = self.sessions.require_role(session, ServiceRoleCap::OperatorRead) { return self.reply_auth_err("ratebase.screen", &e); }
        if let Some(ref lint) = self.wording
            && let Some(note) = args.get("draft_note").and_then(JsonValue::as_str)
        {
            let verdict = lint.check_text(RenderContext::Ratebase, note);
            if !verdict.passed {
                let first = &verdict.findings[0];
                return self.reply_refusal_for(Some(session), Some("CELL-SCR"), "ratebase.screen", first.refusal_code, if first.refusal_code == 307 { "FlagAssertion" } else { "BannedWording" }, &first.replacement, ExitCode::Authorization, vec![first.rule_id.clone()]);
            }
        }
        let recipe = match optional_str_arg(args, "recipe", "pct") { Ok(v) => v, Err(m) => return self.reply_refusal_for(Some(session), Some("CELL-SCR"), "ratebase.screen", 201, "InvalidRecipe", m, ExitCode::Usage, vec![]) };
        let record_screen = match optional_bool_arg(args, "record_screen", false) { Ok(v) => v, Err(m) => return self.reply_refusal_for(Some(session), Some("CELL-SCR"), "ratebase.screen", 201, "InvalidFlag", m, ExitCode::Usage, vec![]) };
        if record_screen { return self.reply_refusal("ratebase.screen", 201, "RecordVerbRequired", "Use ratebase screen register with a canonical idempotency key.", ExitCode::Usage, vec![]); }

        match recipe {
            "ceiling" => {
                let inner = self.handle_tariff_ceiling(session, args);
                if inner.exit != ExitCode::Ok { return inner; }
                let mut data = inner.envelope.data().clone();
                data.remove("untrusted");
                data.insert("recipe".into(), JsonValue::string("ceiling"));
                let anchor = self.latest_anchor_id.clone();
                self.reply_ok("ratebase.screen", anchor, data, inner.human)
            }
            "pct" => {
                let require_complete = match optional_bool_arg(args, "require_complete", false) { Ok(v) => v, Err(m) => return self.reply_refusal_for(Some(session), Some("CELL-SCR"), "ratebase.screen", 201, "InvalidFlag", m, ExitCode::Usage, vec![]) };
                self.evaluate_ratebase_pct_reply(session, args, "ratebase.screen", require_complete)
            }
            "kahn" => {
                let inner = self.handle_ratebase_kahn(session, args);
                if inner.exit != ExitCode::Ok { return inner; }
                let mut data = inner.envelope.data().clone();
                data.remove("untrusted");
                data.insert("recipe".into(), JsonValue::string("kahn"));
                let anchor = self.latest_anchor_id.clone();
                self.reply_ok("ratebase.screen", anchor, data, inner.human)
            }
            "keystone" => self.run_keystone_screen(args, "ratebase.screen"),
            "census" => self.run_page520_census_screen(args, "ratebase.screen"),
            "rev_cos" | "rev-cos" => self.run_rev_cos_screen(session, args, "ratebase.screen"),
            "page700" | "cos" => self.run_page700_cos_screen(session, args, "ratebase.screen"),
            "ror_interval" | "ror-interval" => {
                self.run_ror_interval_screen(session, args, "ratebase.screen")
            }
            "rm26_6" | "rm26-6" | "ceiling_nowcast" => self.run_rm26_6_screen(args, "ratebase.screen"),
            _ => {
                return self.reply_refusal_for(Some(session), Some("CELL-SCR"), "ratebase.screen", 201, "UnknownScreenRecipe", "ratebase screen --recipe must be ceiling|pct|kahn|keystone|census|rev_cos|page700|ror_interval|rm26_6.", ExitCode::Usage, vec![]);
            }
        }
    }

    #[cfg(feature = "m0")]
    pub(crate) fn handle_ratebase_screen_record(&mut self, session: &VerifiedSession, args: &BTreeMap<String, JsonValue>, idem_key: Option<&str>) -> ServiceReply {
        let verb = "ratebase.screen.register";
        if matches!(session.world, WorldId::Sim { .. }) {
            return self.reply_refusal_for(Some(session), Some("CELL-SCR"), verb, 305, "WorldMismatch", "Screen registration requires a Shadow or Live session.", ExitCode::Authorization, vec![]);
        }
        if let Err(e) = self.sessions.require_role(session, ServiceRoleCap::FilingWrite) { return self.reply_auth_err(verb, &e); }
        if let Err(e) = self.sessions.require_role(session, ServiceRoleCap::OperatorRead) { return self.reply_auth_err(verb, &e); }
        let Some(cid) = args.get("company_id").and_then(JsonValue::as_str).filter(|id| is_cid(id)) else { return self.reply_refusal(verb, 201, "InvalidCompanyId", "Record requires --cid C followed by six digits.", ExitCode::Usage, vec![]); };
        let Some(year) = args.get("year").and_then(json_u64).filter(|year| (1900..=9999).contains(year)) else { return self.reply_refusal(verb, 201, "InvalidReportYear", "Record requires a four-digit --year.", ExitCode::Usage, vec![]); };
        let recipe = match optional_str_arg(args, "recipe", "pct") {
            Ok("rev-cos") => "rev_cos",
            Ok("cos") => "page700",
            Ok("ror-interval") => "ror_interval",
            Ok("rm26-6" | "ceiling_nowcast") => "rm26_6",
            Ok(recipe) => recipe,
            Err(m) => return self.reply_refusal(verb, 201, "InvalidRecipe", m, ExitCode::Usage, vec![]),
        };
        let key = match self.screen_write_key(session, verb, idem_key, ["rsc", cid, recipe, &format!("FY{year}")]) {
            Ok(key) => key,
            Err(reply) => return *reply,
        };
        let req_digest = match request_fingerprint(&session.principal_id, verb, args) { Ok(v) => v, Err(m) => return self.reply_refusal(verb, 201, "InvalidRequestPayload", &m, ExitCode::Usage, vec![]) };
        match self.idempotency.check(&key, &req_digest) {
            IdempotencyDecision::Replay(rec) => {
                let _ = match self.flush_replay_durability(session, Some("CELL-SCR"), verb) { Ok(a) => a, Err(r) => return r };
                if let Some((screen_ref, root, mut data)) = self.find_committed_screen(&rec.status_ref) {
                    let anchor = data.get("cut_anchor_id").and_then(JsonValue::as_str).map(str::to_owned);
                    data.insert("already_prepared".into(), JsonValue::Bool(true));
                    data.insert("screen_id".into(), JsonValue::string(&rec.status_ref));
                    data.insert("cell_scr_seq".into(), JsonValue::unsigned(screen_ref.seq));
                    data.insert("screen_cas_blake3".into(), JsonValue::string(root.to_hex()));
                    return self.reply_ok(verb, anchor, data, format!("screen record replay for {}", rec.status_ref));
                }
                return self.reply_refusal_for(Some(session), Some("CELL-SCR"), verb, 505, "Indeterminate", "Committed screen receipt is unavailable.", ExitCode::Indeterminate, vec![]);
            }
            IdempotencyDecision::Conflict { .. } => {
                return self.reply_refusal_for(Some(session), Some("CELL-SCR"), verb, 560, "KeyConflict", "Idempotency key already committed with a different screen payload.", ExitCode::Conflict, vec![]);
            }
            IdempotencyDecision::Fresh => {}
        }
        let cut = match optional_opt_str_arg(args, "as_of") {
            Ok(cut) => cut.or_else(|| self.latest_anchor_id.clone()),
            Err(m) => return self.reply_refusal(verb, 201, "InvalidAnchor", m, ExitCode::Usage, vec![]),
        };
        let Some(anchor) = cut.as_ref().and_then(|id| self.anchor_at(id)) else { return self.reply_refusal(verb, 201, "UnknownAnchor", "Screen requires a committed cut.", ExitCode::DomainLaw, vec![]); };
        let cut_digest = anchor.digest().to_hex();
        let filing_head = anchor.contexts.get(&ContextId::CellFil).copied();
        let reply = self.handle_ratebase_screen(session, args);
        if reply.exit != ExitCode::Ok { return Self::screen_refusal_with_data(verb, reply, BTreeMap::new()); }
        let witness = match self.screen_head_witness(session, verb, args) { Ok(v) => v, Err(refusal) => return *refusal };
        let mut data = reply.envelope.data().clone();
        data.remove("untrusted");
        data.insert("recipe".into(), JsonValue::string(recipe));
        data.insert("company_id".into(), JsonValue::string(cid));
        data.insert("report_year".into(), JsonValue::unsigned(year));
        data.insert("cut_anchor_id".into(), JsonValue::string(&anchor.anchor_id));
        data.insert("cut_anchor_digest".into(), JsonValue::string(cut_digest));
        data.insert("write_key_digest".into(), JsonValue::string(hash(key.as_bytes()).to_hex()));
        data.insert("cell_fil_seq".into(), JsonValue::unsigned(filing_head.map_or(0, |head| head.seq)));
        let screen_bytes = match json::encode(&JsonValue::Object(data.clone())) { Ok(v) => v, Err(e) => return self.reply_refusal_for(Some(session), Some("CELL-SCR"), verb, 542, "EncodeFailed", &e.to_string(), ExitCode::Degraded, vec![]) };
        let (cas_manifest, _) = match self.cas.put_bytes(&screen_bytes) { Ok(v) => v, Err(e) => return self.reply_refusal_for(Some(session), Some("CELL-SCR"), verb, 542, "CasWriteFailed", &e.to_string(), ExitCode::Degraded, vec![]) };
        let screen_id = format!("rsc_{}", &cas_manifest.root.to_hex()[..16]);
        let mut ledger_data = data.clone();
        crate::daemon::insert_idem_fields(&mut ledger_data, &key, &req_digest, &session.principal_id, &screen_id, None);
        let payload = match json::encode(&JsonValue::Object(ledger_data)) { Ok(v) => v, Err(e) => return self.reply_refusal_for(Some(session), Some("CELL-SCR"), verb, 542, "EncodeFailed", &e.to_string(), ExitCode::Degraded, vec![]) };
        let refs = filing_head.filter(|head| head.seq != 0).map(|head| ContextRef { context: ContextId::CellFil, seq: head.seq, digest: head.digest }).into_iter().collect();
        let evidence = TimeEvidence::new(TimeSource::Filing, Instant::from_unix_seconds(1_751_328_000), Some(1)).expect("time evidence");
        let delta = DeltaRecord { subject: screen_id.clone(), kind: "screen.ratebase".into(), lane: "operator".into(), cas_root: Some(cas_manifest.root), refs, payload };
        let receipt = match self.append_durable_delta(ContextId::CellScr, "batch-scr", delta, witness, evidence) {
            Ok(r) => r,
            Err(e) => return self.screen_append_refusal(session, verb, e),
        };
        self.idempotency.record_committed_in_memory(StoredIdempotencyRecord {
            key, request_digest: req_digest, origin_principal: session.principal_id.clone(),
            status_ref: screen_id.clone(), outcome_json: String::new(),
        });
        if let Err(e) = self.publish_current_anchor().and_then(|_| self.idempotency.persist()) { return self.reply_refusal_for(Some(session), Some("CELL-SCR"), verb, 505, "Indeterminate", &format!("CELL-SCR committed seq {} ({screen_id}) but publication failed: {e}", receipt.seq), ExitCode::Indeterminate, vec![]); }
        data.insert("already_prepared".into(), JsonValue::Bool(false));
        data.insert("screen_id".into(), JsonValue::string(&screen_id));
        data.insert("cell_scr_seq".into(), JsonValue::unsigned(receipt.seq));
        data.insert("screen_cas_blake3".into(), JsonValue::string(cas_manifest.root.to_hex()));
        self.reply_ok(verb, cut, data, format!("{} (recorded {screen_id})", reply.human))
    }

    /// Check explicit operand incompatibilities before requiring admitted BD-081 evidence.
    #[cfg(feature = "m0")]
    fn run_rev_cos_screen(&self, session: &VerifiedSession, args: &BTreeMap<String, JsonValue>, verb: &str) -> ServiceReply {
        for flag in ["require_basis_join", "require_complete"] {
            if let Err(m) = optional_bool_arg(args, flag, false) { return self.reply_refusal_for(Some(session), Some("CELL-SCR"), verb, 201, "InvalidFlag", m, ExitCode::Usage, vec![]); }
        }
        if !matches!(args.get("basis_rows"), None | Some(JsonValue::Null | JsonValue::Array(_))) { return self.reply_refusal_for(Some(session), Some("CELL-SCR"), verb, 201, "InvalidBasisRows", "basis_rows must be an array.", ExitCode::Usage, vec![]); }
        let rev_ccy = match optional_str_arg(args, "revenue_currency", "USD") { Ok(v) => v, Err(m) => return self.reply_refusal_for(Some(session), Some("CELL-SCR"), verb, 201, "InvalidArg", m, ExitCode::Usage, vec![]) };
        let cos_ccy = match optional_str_arg(args, "cos_currency", "USD") { Ok(v) => v, Err(m) => return self.reply_refusal_for(Some(session), Some("CELL-SCR"), verb, 201, "InvalidArg", m, ExitCode::Usage, vec![]) };
        if !rev_ccy.eq_ignore_ascii_case(cos_ccy) { return self.reply_refusal_for(Some(session), Some("CELL-SCR"), verb, 182, "CurrencyMismatch", "FPLINE-REF-182: filed revenue and cost-of-service currencies must match.", ExitCode::DomainLaw, vec![]); }
        if let (Some(ry), Some(cy)) = (
            args.get("revenue_year").and_then(json_u64),
            args.get("cos_year").and_then(json_u64),
        ) && ry != cy
        {
            return self.reply_refusal_for(Some(session), Some("CELL-SCR"), verb, 103, "MetricBasisMismatch", "FPLINE-REF-103: filed revenue and cost-of-service reporting years must match.", ExitCode::DomainLaw, vec![]);
        }
        // The service's filing projection has no admitted mapping, FilingSelections or
        // LegalFact selections for the BD-081 engine. Submitted rows cannot supply them.
        self.reply_refusal_for(Some(session), Some("CELL-SCR"), verb, 272, "RateBasisJoinMissing", "No admitted BD-081 Page 700 mapping and RateBasis evidence are available at this cut.", ExitCode::DomainLaw, vec![])
    }

    /// Exact total-capital return-on-rate-base interval screen (`BD-085` / `BD-092`)
    /// Page 700 cost-of-service screen recipe wired to `fpline-cos::Page700Line` + `fpline-money`.
    #[cfg(feature = "m0")]
    fn run_page700_cos_screen(&self, session: &VerifiedSession, args: &BTreeMap<String, JsonValue>, verb: &str) -> ServiceReply {
        use fpline_cos::Page700Line;
        use fpline_money::{Ccy, Money};
        let key_for = |line: Page700Line| match line {
            Page700Line::OperatingExpense => "line1_cents",
            Page700Line::Depreciation => "line2_cents",
            Page700Line::AfudcDepreciation => "line3_cents",
            Page700Line::DeferredEarningsAmortisation => "line4_cents",
            Page700Line::Return => "line7c_cents",
            Page700Line::IncomeTax => "line8_cents",
            Page700Line::FiledTotal => "line9_cents",
        };
        let mut sum_cents: i128 = 0;
        let mut line_vals = BTreeMap::new();
        for line in Page700Line::COMPONENTS {
            let k = key_for(line);
            let Some(v) = args.get(k).and_then(|j| match j {
                JsonValue::Number(s) | JsonValue::String(s) => s.trim().parse::<i128>().ok(),
                _ => None,
            }) else {
                return self.reply_refusal_for(Some(session), Some("CELL-SCR"), verb, 270, "IncompletePage700", &format!("Missing or non-integer Page 700 line {} (`{k}`).", line.printed_line()), ExitCode::DomainLaw, vec![]);
            };
            let Some(next) = sum_cents.checked_add(v) else { return self.reply_refusal_for(Some(session), Some("CELL-SCR"), verb, 180, "ArithmeticOverflow", "Page 700 component summation overflowed i128.", ExitCode::DomainLaw, vec![]); };
            sum_cents = next;
            line_vals.insert(format!("L{}", line.printed_line()), JsonValue::string(Money::new(Ccy::Usd, v).minor().to_string()));
        }
        let Some(filed_l9) = args.get(key_for(Page700Line::FiledTotal)).and_then(|j| match j {
            JsonValue::Number(s) | JsonValue::String(s) => s.trim().parse::<i128>().ok(),
            _ => None,
        }) else {
            return self.reply_refusal_for(Some(session), Some("CELL-SCR"), verb, 270, "IncompletePage700", "Missing or non-integer Page 700 line 9 (`line9_cents`).", ExitCode::DomainLaw, vec![]);
        };
        let Some(residual) = sum_cents.checked_sub(filed_l9) else { return self.reply_refusal_for(Some(session), Some("CELL-SCR"), verb, 180, "ArithmeticOverflow", "Page 700 residual overflowed i128.", ExitCode::DomainLaw, vec![]); };
        let within_dollar = residual.unsigned_abs() <= 100;
        let data = BTreeMap::from([
            ("recipe".into(), JsonValue::string("page700")),
            ("engine".into(), JsonValue::string("fpline-cos::Page700Line+fpline-money")),
            ("status".into(), JsonValue::string("screen-only")),
            ("currency".into(), JsonValue::string("USD")),
            ("computed_total_cents".into(), JsonValue::string(Money::new(Ccy::Usd, sum_cents).minor().to_string())),
            ("filed_line9_cents".into(), JsonValue::string(Money::new(Ccy::Usd, filed_l9).minor().to_string())),
            ("residual_cents".into(), JsonValue::string(residual.to_string())),
            ("within_one_dollar".into(), JsonValue::Bool(within_dollar)),
            ("components_cents".into(), JsonValue::Object(line_vals)),
        ]);
        self.reply_ok(verb, self.latest_anchor_id.clone(), data, format!("page700 residual={residual}c within_$1={within_dollar}"))
    }

    #[cfg(feature = "m0")]
    fn run_ror_interval_screen(&self, session: &VerifiedSession, args: &BTreeMap<String, JsonValue>, verb: &str) -> ServiceReply {
        let metric = match optional_str_arg(args, "metric", "return_on_rate_base") { Ok(v) => v, Err(m) => return self.reply_refusal_for(Some(session), Some("CELL-SCR"), verb, 201, "InvalidMetric", m, ExitCode::Usage, vec![]) };
        if metric != "return_on_rate_base" { return self.reply_refusal_for(Some(session), Some("CELL-SCR"), verb, 103, "MetricBasisMismatch", "FPLINE-REF-103: ror_interval computes total-capital return_on_rate_base only, never earned_equity_return.", ExitCode::DomainLaw, vec![]); }
        let parse_opt_i128 = |key: &str| -> Result<Option<i128>, String> {
            match args.get(key) {
                None | Some(JsonValue::Null) => Ok(None),
                Some(JsonValue::String(s)) => s
                    .trim()
                    .parse::<i128>()
                    .map(Some)
                    .map_err(|_| format!("{key} must be an exact signed i128 integer string")),
                Some(_) => Err(format!("{key} must be an exact signed i128 integer string")),
            }
        };
        let (Ok(noi), Ok(nup), Ok(adit), Ok(wc), Ok(reg_a), Ok(reg_l), Ok(cwip)) = (
            parse_opt_i128("operating_income_cents"),
            parse_opt_i128("net_utility_plant_cents"),
            parse_opt_i128("adit_cents"),
            parse_opt_i128("working_capital_cents"),
            parse_opt_i128("reg_assets_cents"),
            parse_opt_i128("reg_liabilities_cents"),
            parse_opt_i128("cwip_cents"),
        ) else {
            return self.reply_refusal_for(Some(session), Some("CELL-SCR"), verb, 201, "InvalidOperand", "ror_interval operands must be exact i128 strings.", ExitCode::Usage, vec![]);
        };
        let (Some(noi), Some(nup), Some(adit)) = (noi, nup, adit) else {
            return self.reply_refusal_for(Some(session), Some("CELL-SCR"), verb, 270, "FilingIncomplete", "FPLINE-REF-270: ror_interval requires operating_income_cents, net_utility_plant_cents, and adit_cents.", ExitCode::DomainLaw, vec![]);
        };
        let overflow = || self.reply_refusal_for(Some(session), Some("CELL-SCR"), verb, 180, "ArithmeticFailed", "The rate-base adjustment is outside the signed integer range.", ExitCode::DomainLaw, vec![]);
        let Some(c1_base) = nup.checked_sub(adit) else { return overflow() };
        if c1_base <= 0 { return self.reply_refusal_for(Some(session), Some("CELL-SCR"), verb, 270, "NonpositiveRateBase", "C1 rate base (net_utility_plant - adit) must be strictly positive.", ExitCode::DomainLaw, vec![]); }
        let Ok(c1_ret) = fpline_units::Rational::new(noi, c1_base as u128) else {
            return self.reply_refusal_for(Some(session), Some("CELL-SCR"), verb, 180, "ArithmeticFailed", "failed computing C1 return fraction.", ExitCode::DomainLaw, vec![]);
        };
        let mut computed = vec![c1_ret];
        let mut data = BTreeMap::new();
        data.insert("recipe".into(), JsonValue::string("ror_interval"));
        data.insert("engine".into(), JsonValue::string("fpline-service::inline_c1_c2_c4_ratio"));
        data.insert("metric".into(), JsonValue::string("return_on_rate_base"));
        data.insert("label".into(), JsonValue::string("total-capital ROR screen"));
        data.insert("status".into(), JsonValue::string("screen-only"));
        data.insert("c1_return_exact".into(), JsonValue::string(format!("{}/{}", c1_ret.numerator(), c1_ret.denominator())));
        if let (Some(wc_v), Some(ra_v), Some(rl_v)) = (wc, reg_a, reg_l) {
            let Some(c2_base) = c1_base.checked_add(wc_v).and_then(|base| base.checked_add(ra_v))
                .and_then(|base| base.checked_sub(rl_v)) else { return overflow() };
            if c2_base > 0
                && let Ok(c2_ret) = fpline_units::Rational::new(noi, c2_base as u128)
            {
                data.insert("c2_return_exact".into(), JsonValue::string(format!("{}/{}", c2_ret.numerator(), c2_ret.denominator())));
                computed.push(c2_ret);
            }
        }
        if let Some(cwip_v) = cwip {
            let Some(c4_base) = c1_base.checked_add(cwip_v) else { return overflow() };
            if c4_base > 0
                && let Ok(c4_ret) = fpline_units::Rational::new(noi, c4_base as u128)
            {
                data.insert("c4_return_exact".into(), JsonValue::string(format!("{}/{}", c4_ret.numerator(), c4_ret.denominator())));
                computed.push(c4_ret);
            }
        }
        computed.sort_by(|a, b| cmp_rational(*a, *b));
        let min_r = computed[0];
        let max_r = computed[computed.len() - 1];
        data.insert("min_return_exact".into(), JsonValue::string(format!("{}/{}", min_r.numerator(), min_r.denominator())));
        data.insert("max_return_exact".into(), JsonValue::string(format!("{}/{}", max_r.numerator(), max_r.denominator())));
        let rank_requested = match optional_bool_arg(args, "rank", false) { Ok(v) => v, Err(message) => return self.reply_refusal(verb, 201, "InvalidRankRequest", message, ExitCode::Usage, vec![]) };
        if rank_requested {
            let median = match optional_opt_str_arg(args, "comparison_median") {
                Ok(None) => None,
                Ok(Some(value)) => match parse_rational_str(&value) {
                    Ok(median) => Some(median),
                    Err(message) => return self.reply_refusal(verb, 201, "InvalidComparisonMedian", &message, ExitCode::Usage, vec![]),
                },
                Err(message) => return self.reply_refusal(verb, 201, "InvalidComparisonMedian", message, ExitCode::Usage, vec![]),
            };
            // A supplied comparison median can explain a refusal. A rank requires
            // the admitted, source-bound BD-085 population in every case.
            let reason = if median.is_some_and(|median| {
                !cmp_rational(min_r, median).is_gt() && !cmp_rational(median, max_r).is_gt()
            }) {
                "The interval spans or touches the supplied comparison median. Ranking requires the admitted BD-085 population."
            } else {
                "Ranking requires the admitted BD-085 population. Run the interval screen without --rank for the computed bounds."
            };
            let reply = self.reply_refusal_for(Some(session), Some("CELL-SCR"), verb, 271, "RankRefused", reason, ExitCode::DomainLaw, vec![]);
            return Self::screen_refusal_with_data(verb, reply, data);
        }
        let anchor = self.latest_anchor_id.clone();
        self.reply_ok(verb, anchor, data, "ratebase ror_interval total-capital ROR screen complete".into())
    }

    #[cfg(feature = "m0")]
    fn run_rm26_6_screen(&self, args: &BTreeMap<String, JsonValue>, verb: &str) -> ServiceReply {
        use fpline_forecast::m0_register::{M0RegisterError, RM26_6_ADDER_MILLIONTHS, compute_ceiling_hundredths_cent, compute_rm26_6_multiplier_millionths};
        let p_i128 = |k: &str| crate::daemon::parse_strict_i128_field(args, k);
        let map_err = |e: M0RegisterError| match e {
            M0RegisterError::RoundingTie { lower, upper } => {
                let r = self.reply_refusal(verb, 505, "RoundingTie", &format!("exact half-way tie between {lower} and {upper}"), ExitCode::Indeterminate, vec![]);
                Self::screen_refusal_with_data(verb, r, BTreeMap::from([("lower".into(), JsonValue::string(lower.to_string())), ("upper".into(), JsonValue::string(upper.to_string()))]))
            }
            M0RegisterError::InvalidInput(m) => self.reply_refusal(verb, 201, "InvalidInput", m, ExitCode::Usage, vec![]),
            other => self.reply_refusal(verb, other.refusal_code(), "Rm266Error", &format!("{other:?}"), if other.refusal_code() == 505 { ExitCode::Indeterminate } else { ExitCode::DomainLaw }, vec![]),
        };
        let (Some(prev), Some(prev2)) = (p_i128("ppi_prev_scaled"), p_i128("ppi_prev2_scaled")) else {
            return self.reply_refusal(verb, 201, "InvalidInput", "rm26_6 requires integer ppi_prev_scaled and ppi_prev2_scaled.", ExitCode::Usage, vec![]);
        };
        let mult = match compute_rm26_6_multiplier_millionths(prev, prev2) { Ok(v) => v, Err(e) => return map_err(e) };
        let mut data = BTreeMap::from([
            ("recipe".into(), JsonValue::string("rm26_6")),
            ("engine".into(), JsonValue::string("fpline-forecast::m0_register")),
            ("adder_millionths".into(), JsonValue::Number(RM26_6_ADDER_MILLIONTHS.to_string())),
            ("multiplier_millionths".into(), JsonValue::unsigned(mult)),
        ]);
        if args.get("prev_ceiling_hundredths_cent").is_some_and(|v| !matches!(v, JsonValue::Null)) {
            let Some(pc) = p_i128("prev_ceiling_hundredths_cent") else { return self.reply_refusal(verb, 201, "InvalidInput", "prev_ceiling_hundredths_cent must be an integer.", ExitCode::Usage, vec![]); };
            let ceil = match compute_ceiling_hundredths_cent(pc, mult) { Ok(v) => v, Err(e) => return map_err(e) };
            data.insert("ceiling_hundredths_cent".into(), JsonValue::string(ceil.to_string()));
        }
        self.reply_ok(verb, self.latest_anchor_id.clone(), data, format!("rm26_6 multiplier_millionths={mult}"))
    }

    /// Internal daemon compute verb `forecast.real_lane.evaluate` (`BD-093`/`BD-094`/`BD-444`):
    /// validates question cards, records cohort exclusions, renders strictly blinded `public_summaries`
    /// via `self.lane_secret` (never exposing internal names/CIDs/keys), and optionally evaluates
    /// `BD-094` baseline arms and `BD-444` pre-period filing schedules.
    #[cfg(feature = "m0")]
    pub(crate) fn handle_forecast_real_lane_evaluate(&self, session: &VerifiedSession, args: &BTreeMap<String, JsonValue>) -> ServiceReply {
        use fpline_forecast::real_lane::*;
        let verb = "forecast.real_lane.evaluate";
        if let Err(e) = self.sessions.require_role(session, ServiceRoleCap::OperatorRead) { return self.reply_auth_err(verb, &e); }
        let bad = |m: &str| self.reply_refusal(verb, 201, "InvalidArg", m, ExitCode::Usage, vec![]);
        let rl_err = |e: RealLaneError| {
            let c = e.refusal_code();
            let ex = match c { 505 => ExitCode::Indeterminate, _ => ExitCode::DomainLaw };
            let msg = match e {
                RealLaneError::UnconditionedWithYtdVintage { year, .. } => format!("RLQ-V-01: unconditioned annual estimand refused because a YTD vintage exists for {year}."),
                RealLaneError::InvalidInput(m) => m.to_owned(),
                RealLaneError::DuplicateCard { .. } => "duplicate card or exclusion entry refused (internal identifier withheld).".to_owned(),
                RealLaneError::HistoryLookahead { year, published_at, cutoff } => format!("history observation for {year} published at {published_at} exceeds cutoff {cutoff}."),
                RealLaneError::ArithmeticOverflow => "exact i128 arithmetic overflow in baseline arm evaluation.".to_owned(),
                RealLaneError::ImproperScoringClaim(m) => format!("improper scoring claim: {m}"),
            };
            self.reply_refusal(verb, c, "RealLaneError", &msg, ex, vec![])
        };
        let p_i128 = crate::daemon::parse_strict_i128_field;
        let p_dig = |m: &BTreeMap<String, JsonValue>, k: &str| m.get(k).and_then(JsonValue::as_str).and_then(|s| Digest::parse_hex(s.trim()).ok()).filter(|d| d.as_bytes() != &[0u8; 32]);
        let p_u16 = |m: &BTreeMap<String, JsonValue>, k: &str| crate::daemon::parse_strict_i64_field(m, k).and_then(|v| u16::try_from(v).ok());
        let p_kind = |s: &str| match s { "oil.page700.cos" => Some(CardKind::OilPage700Cos), "oil.page700.revenue" => Some(CardKind::OilPage700Revenue), "oil.page700.barrel_miles" => Some(CardKind::OilPage700BarrelMiles), "gas.page520.fuel" => Some(CardKind::GasPage520Fuel), "gas.page520.filed_lauf" => Some(CardKind::GasPage520FiledLauf), _ => None };
        let Some(JsonValue::Array(raw_cards)) = args.get("cards") else { return bad("cards array is required."); };
        let mut reg = CohortRegistry::new();
        let mut frozen_by_key: BTreeMap<String, RealLaneQuestion> = BTreeMap::new();
        let def_anc = self.latest_anchor_id.clone().unwrap_or_else(|| "anc_0000000000000000".into());
        for rc in raw_cards {
            let JsonValue::Object(cm) = rc else { return bad("card entry must be a JSON object."); };
            let (Some(ck), Some(kind), Some(name), Some(cid), Some(hk), Some(yr), Some(unit), Some(cut), Some(pol)) = (
                cm.get("card_key").and_then(JsonValue::as_str), cm.get("kind").and_then(JsonValue::as_str).and_then(p_kind),
                cm.get("internal_respondent_name").and_then(JsonValue::as_str), cm.get("internal_cid").and_then(JsonValue::as_str),
                cm.get("horizon_kind").and_then(JsonValue::as_str), p_u16(cm, "year"),
                cm.get("unit").and_then(JsonValue::as_str), crate::daemon::parse_strict_i64_field(cm, "cutoff_unix_secs"),
                cm.get("resolution_policy").and_then(JsonValue::as_str),
            ) else { return bad("card missing required fields."); };
            let horizon = match hk {
                "annual_unconditioned" => EstimandHorizon::AnnualUnconditioned { year: yr },
                "q4_exact" => {
                    let (Some(fid), Some(fd)) = (cm.get("ytd_q3_fact_id").and_then(JsonValue::as_str), p_dig(cm, "ytd_q3_digest")) else { return bad("q4_exact requires ytd_q3_fact_id and ytd_q3_digest."); };
                    EstimandHorizon::Q4Exact { year: yr, ytd_q3_fact_id: fid.into(), ytd_q3_digest: fd }
                }
                "ytd_conditioned" => {
                    let (Some(q), Some(yv), Some(fid), Some(fd)) = (crate::daemon::parse_strict_i64_field(cm, "ytd_quarter").and_then(|v| u8::try_from(v).ok()), p_i128(cm, "ytd_value_minor"), cm.get("ytd_fact_id").and_then(JsonValue::as_str), p_dig(cm, "ytd_digest")) else { return bad("ytd_conditioned requires ytd_quarter, ytd_value_minor, ytd_fact_id, ytd_digest."); };
                    EstimandHorizon::YtdConditioned { year: yr, ytd_quarter: q, ytd_value_minor: yv, ytd_fact_id: fid.into(), ytd_digest: fd }
                }
                _ => return bad("horizon_kind must be annual_unconditioned|q4_exact|ytd_conditioned."),
            };
            let (Ok(ytd_p), Ok(ann_l), Ok(is_t1)) = (optional_bool_arg(cm, "ytd_vintage_present", false), optional_bool_arg(cm, "is_annual_labelled", false), optional_bool_arg(cm, "is_t1_nowcast", true)) else { return bad("card boolean flags must be booleans."); };
            let anc = match optional_str_arg(cm, "anchor_id", &def_anc) { Ok(s) => s.to_owned(), Err(m) => return bad(m) };
            let card = RealLaneQuestion { card_id: String::new(), card_key: ck.into(), kind, internal_respondent_name: name.into(), internal_cid: cid.into(), horizon, ytd_vintage_present: ytd_p, is_annual_labelled: ann_l, is_t1_nowcast: is_t1, unit: unit.into(), anchor_id: anc, cutoff_unix_secs: cut, resolution_policy: pol.into(), digest: Digest::from_bytes([0u8; 32]) };
            match reg.admit(card) { Ok(fr) => { frozen_by_key.insert(ck.into(), fr); } Err(e) => return rl_err(e) }
        }
        match args.get("exclusions") {
            None | Some(JsonValue::Null) => {}
            Some(JsonValue::Array(exs)) => {
                for rx in exs {
                    let JsonValue::Object(xm) = rx else { return bad("exclusion must be an object."); };
                    let sec = match xm.get("sector").and_then(JsonValue::as_str) { Some("oil") => RealLaneSector::Oil, Some("gas") => RealLaneSector::Gas, _ => return bad("exclusion sector must be oil|gas.") };
                    let (Some(cid), Some(rsn), Some(ed)) = (xm.get("internal_cid").and_then(JsonValue::as_str), xm.get("reason").and_then(JsonValue::as_str), p_dig(xm, "evidence_digest")) else { return bad("exclusion requires internal_cid, reason, evidence_digest."); };
                    if let Err(e) = reg.record_exclusion(CohortExclusion { internal_cid: cid.into(), sector: sec, reason: rsn.into(), evidence_digest: ed }) { return rl_err(e); }
                }
            }
            Some(_) => return bad("exclusions must be a JSON array."),
        }
        let den = reg.denominators();
        let pubs = match reg.public_summaries(&self.lane_secret) { Ok(p) => p, Err(e) => return rl_err(e) };
        let mut data = BTreeMap::from([
            ("denominators".into(), JsonValue::Object(BTreeMap::from([
                ("oil_distinct_filers".into(), JsonValue::unsigned(den.oil_distinct_filers as u64)), ("gas_distinct_filers".into(), JsonValue::unsigned(den.gas_distinct_filers as u64)),
                ("oil_cards".into(), JsonValue::unsigned(den.oil_cards as u64)), ("gas_cards".into(), JsonValue::unsigned(den.gas_cards as u64)),
                ("oil_shortfall".into(), JsonValue::unsigned(den.oil_shortfall as u64)), ("gas_shortfall".into(), JsonValue::unsigned(den.gas_shortfall as u64)),
                ("excluded_count".into(), JsonValue::unsigned(den.excluded_count as u64)), ("meets_bd093_minimums".into(), JsonValue::Bool(den.meets_bd093_minimums)),
            ]))),
            ("public_summaries".into(), JsonValue::Array(pubs.into_iter().map(|s| JsonValue::Object(BTreeMap::from([
                ("card_id".into(), JsonValue::string(&s.card_id)), ("kind".into(), JsonValue::string(s.kind.as_str())),
                ("is_t1_nowcast".into(), JsonValue::Bool(s.is_t1_nowcast)), ("unit".into(), JsonValue::string(&s.unit)),
                ("anchor_id".into(), JsonValue::string(&s.anchor_id)), ("cutoff_unix_secs".into(), JsonValue::Number(s.cutoff_unix_secs.to_string())),
                ("public_digest".into(), JsonValue::string(s.public_digest.to_hex())),
            ]))).collect())),
        ]);
        match args.get("baseline") {
            None | Some(JsonValue::Null) => {}
            Some(JsonValue::Object(bm)) => {
                let (Some(ck), Some(rid), Some(iref), Some(prule), Some(cw), Some(mc), Some(JsonValue::Array(rh))) = (
                    bm.get("card_key").and_then(JsonValue::as_str), bm.get("recipe_id").and_then(JsonValue::as_str), bm.get("index_ref").and_then(JsonValue::as_str),
                    bm.get("persistence_rule").and_then(JsonValue::as_str), crate::daemon::parse_strict_i64_field(bm, "climatology_window_years").and_then(|v| usize::try_from(v).ok()),
                    crate::daemon::parse_strict_i64_field(bm, "min_clim_history_years").and_then(|v| usize::try_from(v).ok()), bm.get("history"),
                ) else { return bad("baseline missing required fields."); };
                let Some(card) = frozen_by_key.get(ck) else { return bad("baseline card_key not in admitted cards."); };
                let mult = match bm.get("index_multiplier_millionths") { None | Some(JsonValue::Null) => None, _ => match crate::daemon::parse_strict_i128_field(bm, "index_multiplier_millionths").and_then(|v| u64::try_from(v).ok()) { Some(v) => Some(v), None => return bad("invalid index_multiplier_millionths.") } };
                let mut hist = Vec::with_capacity(rh.len());
                for ho in rh {
                    let JsonValue::Object(hm) = ho else { return bad("history entry must be an object."); };
                    let (Some(y), Some(vm), Some(fid), Some(fd), Some(pu)) = (p_u16(hm, "year"), p_i128(hm, "value_minor"), hm.get("fact_id").and_then(JsonValue::as_str), p_dig(hm, "fact_digest"), crate::daemon::parse_strict_i64_field(hm, "published_at_unix_secs")) else { return bad("history entry missing required fields."); };
                    hist.push(HistoricalObservation { year: y, value_minor: vm, fact_id: fid.into(), fact_digest: fd, published_at_unix_secs: pu });
                }
                let recipe = ComparatorRecipe { recipe_id: rid.into(), index_ref: iref.into(), index_multiplier_millionths: mult, persistence_rule: prule.into(), climatology_window_years: cw, min_clim_history_years: mc, anchor_id: card.anchor_id.clone(), cutoff_unix_secs: card.cutoff_unix_secs };
                let bundle = match evaluate_baseline_arms(card, &recipe, &hist) { Ok(b) => b, Err(e) => return rl_err(e) };
                let blinded = match card.public_render(&self.lane_secret) { Ok(p) => p.card_id, Err(e) => return rl_err(e) };
                let arms_obj: BTreeMap<String, JsonValue> = bundle.arms.into_iter().map(|(k, v)| (k.as_str().to_owned(), match v {
                    ArmOutcome::Forecast { value_minor, source_years, .. } => JsonValue::Object(BTreeMap::from([("status".into(), JsonValue::string("forecast")), ("value_minor".into(), JsonValue::string(value_minor.to_string())), ("source_years".into(), JsonValue::Array(source_years.into_iter().map(|y| JsonValue::unsigned(u64::from(y))).collect()))])),
                    ArmOutcome::InsufficientHistory { observed_periods, required_periods } => JsonValue::Object(BTreeMap::from([("status".into(), JsonValue::string("insufficient_history")), ("observed_periods".into(), JsonValue::unsigned(observed_periods as u64)), ("required_periods".into(), JsonValue::unsigned(required_periods as u64))])),
                    ArmOutcome::MissingIndex { observed_periods } => JsonValue::Object(BTreeMap::from([("status".into(), JsonValue::string("missing_index")), ("observed_periods".into(), JsonValue::unsigned(observed_periods as u64))])),
                })).collect();
                let mut bh = fpline_core::hash::Hasher::new();
                bh.update(b"fpline.real_lane.blinded_bundle.v1\0");
                bh.update(&self.lane_secret);
                bh.update(bundle.bundle_digest.as_bytes());
                let blinded_bundle_digest = bh.finalize().to_hex();
                data.insert("baseline_bundle".into(), JsonValue::Object(BTreeMap::from([("card_id".into(), JsonValue::string(blinded)), ("recipe_digest".into(), JsonValue::string(bundle.recipe_digest.to_hex())), ("bundle_digest".into(), JsonValue::string(blinded_bundle_digest)), ("arms".into(), JsonValue::Object(arms_obj))])));
            }
            Some(_) => return bad("baseline must be a JSON object."),
        }
        match args.get("schedules") {
            None | Some(JsonValue::Null) => {}
            Some(JsonValue::Array(raw_sc)) => {
                let mut svs = Vec::with_capacity(raw_sc.len());
                for rs in raw_sc {
                    let JsonValue::Object(sm) = rs else { return bad("schedule entry must be an object."); };
                    let fam = match sm.get("family").and_then(JsonValue::as_str) { Some("early_q1") => ForecastFamily::EarlyQ1, Some("calendar_2027") => ForecastFamily::Calendar2027, Some("t1_nowcast") => ForecastFamily::T1Nowcast, _ => return bad("schedule family must be early_q1|calendar_2027|t1_nowcast.") };
                    let sc = match sm.get("scoring_claim").and_then(JsonValue::as_str) { Some("central_interval_winkler") => ScoringClaimKind::CentralIntervalWinkler, Some("full_law_crps") => ScoringClaimKind::FullLawCrps, Some("binary_brier_log") => ScoringClaimKind::BinaryBrierLog, Some("endpoint_only_crps") => ScoringClaimKind::EndpointOnlyCrps, _ => return bad("invalid scoring_claim.") };
                    let (Some(sk), Some(cid), Some(ts), Some(epd), Some(cd)) = (sm.get("schedule_key").and_then(JsonValue::as_str), sm.get("card_id").and_then(JsonValue::as_str), crate::daemon::parse_strict_i64_field(sm, "target_start_unix_secs"), crate::daemon::parse_strict_i64_field(sm, "earliest_public_disclosure_unix_secs"), p_dig(sm, "commitment_digest")) else { return bad("schedule entry missing required fields."); };
                    let ico = match sm.get("information_cutoff_unix_secs") { None | Some(JsonValue::Null) => None, _ => match crate::daemon::parse_strict_i64_field(sm, "information_cutoff_unix_secs") { Some(v) => Some(v), None => return bad("invalid information_cutoff_unix_secs.") } };
                    let rts = match sm.get("receipt_unix_secs") { None | Some(JsonValue::Null) => None, _ => match crate::daemon::parse_strict_i64_field(sm, "receipt_unix_secs") { Some(v) => Some(v), None => return bad("invalid receipt_unix_secs.") } };
                    let syn = match optional_bool_arg(sm, "is_synthetic_receipt", false) { Ok(b) => b, Err(m) => return bad(m) };
                    let v = match classify_pre_period_forecast(&ScheduledFilingForecast { schedule_key: sk.into(), family: fam, card_id: cid.into(), target_start_unix_secs: ts, earliest_public_disclosure_unix_secs: epd, information_cutoff_unix_secs: ico, scoring_claim: sc, receipt_unix_secs: rts, is_synthetic_receipt: syn, commitment_digest: cd }) { Ok(v) => v, Err(e) => return rl_err(e) };
                    svs.push(JsonValue::Object(BTreeMap::from([("entry_id".into(), JsonValue::string(&v.entry_id)), ("disposition".into(), JsonValue::string(format!("{:?}", v.disposition))), ("counted_eligible".into(), JsonValue::Bool(v.counted_eligible)), ("refusal_code".into(), v.refusal_code.map_or(JsonValue::Null, |c| JsonValue::unsigned(u64::from(c)))), ("digest".into(), JsonValue::string(v.digest.to_hex()))])));
                }
                data.insert("schedule_verdicts".into(), JsonValue::Array(svs));
            }
            Some(_) => return bad("schedules must be a JSON array."),
        }
        self.reply_ok(verb, self.latest_anchor_id.clone(), data, format!("real_lane: oil={} gas={} excluded={}", den.oil_distinct_filers, den.gas_distinct_filers, den.excluded_count))
    }

    #[cfg(feature = "m0")]
    fn replay_position_events(&self) -> Result<fpline_ratebase::position_event::PositionEventCalendar, String> {
        let mut cal = fpline_ratebase::position_event::PositionEventCalendar::new();
        for batch in self.ledger.batches_for(ContextId::CellDec) {
            for delta in &batch.deltas {
                if !matches!(delta.kind.as_str(), "position.event" | "position.coverage") { continue; }
                let JsonValue::Object(map) = json::parse(&delta.payload).map_err(|_| format!("corrupt {} at CELL-DEC seq {}", delta.kind, batch.seq))? else { return Err(format!("non-object {} at seq {}", delta.kind, batch.seq)); };
                if delta.kind == "position.event" {
                    let ev = decode_position_event_map(&map).map_err(|e| format!("invalid position.event at seq {}: {e}", batch.seq))?;
                    let cid = map.get("event_id").and_then(JsonValue::as_str);
                    let cdig = map.get("digest").and_then(JsonValue::as_str);
                    let stored = cal.append_event(ev).map_err(|e| format!("position.event replay law error at seq {}: {e:?}", batch.seq))?;
                    if cid != Some(stored.event_id.as_str()) || cdig != Some(stored.digest.to_hex().as_str()) { return Err(format!("position.event digest/id mismatch at seq {}", batch.seq)); }
                } else {
                    let row = decode_position_coverage_map(&map).map_err(|e| format!("invalid position.coverage at seq {}: {e}", batch.seq))?;
                    cal.record_none_found_coverage(row).map_err(|e| format!("position.coverage replay law error at seq {}: {e:?}", batch.seq))?;
                }
            }
        }
        Ok(cal)
    }

    /// Internal daemon verb `position.event.register` (`BD-088`): append-only `CELL-DEC` registration of
    /// `PositionEvent` (`pev_`) or `SettlementCoverageRow` (`none_found`). Refused `305` in Gym/Sim.
    #[cfg(feature = "m0")]
    pub(crate) fn handle_position_event_register(&mut self, session: &VerifiedSession, args: &BTreeMap<String, JsonValue>, idem_key: Option<&str>) -> ServiceReply {
        let verb = "position.event.register";
        if matches!(session.world, WorldId::Sim { .. }) || self.mode == fpline_envelope::Mode::Gym {
            return self.reply_refusal_for(Some(session), Some("CELL-DEC"), verb, 305, "WorldMismatch", "position.event.register is refused in Gym/Sim worlds.", ExitCode::Authorization, vec![]);
        }
        if let Err(e) = self.sessions.require_role(session, ServiceRoleCap::FilingWrite) { return self.reply_auth_err(verb, &e); }
        let (_ck, scoped_key, req_digest) = match self.begin_keyed_write(session, Some("CELL-DEC"), verb, "pev", "event_id", args, idem_key) { Ok(v) => v, Err(r) => return r };
        let rkind = match optional_str_arg(args, "record_kind", "event") { Ok(s) => s, Err(m) => return self.reply_refusal(verb, 201, "InvalidArg", m, ExitCode::Usage, vec![]) };
        let mut cal = match self.replay_position_events() { Ok(c) => c, Err(m) => return self.reply_refusal_for(Some(session), Some("CELL-DEC"), verb, 542, "LedgerCorrupt", &m, ExitCode::Degraded, vec![]) };
        match rkind {
            "event" => {
                let ev = match decode_position_event_map(args) { Ok(e) => e, Err(m) => return self.reply_refusal(verb, 201, "InvalidEvent", m, ExitCode::Usage, vec![]) };
                let stored = match cal.append_event(ev) { Ok(s) => s, Err(e) => return self.reply_refusal_for(Some(session), Some("CELL-DEC"), verb, e.refusal_code(), "PositionEventRefused", &format!("{e:?}"), ExitCode::DomainLaw, vec![]) };
                let pure = encode_position_event_map(&stored);
                let mut data = BTreeMap::from([("already_prepared".into(), JsonValue::Bool(false)), ("record_kind".into(), JsonValue::string("event")), ("event_id".into(), JsonValue::string(&stored.event_id)), ("event_key".into(), JsonValue::string(&stored.event_key)), ("version".into(), JsonValue::unsigned(u64::from(stored.version))), ("digest".into(), JsonValue::string(stored.digest.to_hex()))]);
                let ob = data.clone();
                let (cr, seq, anc) = match self.commit_keyed_cell_batch(session, verb, ContextId::CellDec, "batch-dec", "position.event", "operator", stored.event_id.clone(), pure, scoped_key, req_digest, stored.event_id.clone(), move |cr, seq| {
                    let mut m = ob; m.insert("cas_root".into(), JsonValue::string(cr.to_hex())); m.insert("cell_dec_seq".into(), JsonValue::unsigned(seq));
                    json::encode(&JsonValue::Object(m)).map(|b| String::from_utf8_lossy(&b).into_owned()).unwrap_or_default()
                }, TimeSource::Filing, stored.available_at_unix_secs) { Ok(v) => v, Err(r) => return r };
                data.insert("cas_root".into(), JsonValue::string(cr.to_hex()));
                data.insert("cell_dec_seq".into(), JsonValue::unsigned(seq));
                self.reply_ok(verb, Some(anc), data, format!("registered {} v{}", stored.event_id, stored.version))
            }
            "coverage" => {
                let row = match decode_position_coverage_map(args) { Ok(r) => r, Err(m) => return self.reply_refusal(verb, 201, "InvalidCoverage", m, ExitCode::Usage, vec![]) };
                if let Err(e) = cal.record_none_found_coverage(row.clone()) { return self.reply_refusal_for(Some(session), Some("CELL-DEC"), verb, e.refusal_code(), "PositionCoverageRefused", &format!("{e:?}"), ExitCode::DomainLaw, vec![]); }
                let pure = BTreeMap::from([("system_key".into(), JsonValue::string(&row.system_key)), ("outcome".into(), JsonValue::string(&row.outcome)), ("search_record_digest".into(), JsonValue::string(row.search_record_digest.to_hex())), ("available_at_unix_secs".into(), JsonValue::Number(row.available_at_unix_secs.to_string()))]);
                let status_ref = format!("cov:{}", row.system_key);
                let mut data = BTreeMap::from([("already_prepared".into(), JsonValue::Bool(false)), ("record_kind".into(), JsonValue::string("coverage")), ("event_id".into(), JsonValue::string(&status_ref)), ("system_key".into(), JsonValue::string(&row.system_key)), ("outcome".into(), JsonValue::string(&row.outcome))]);
                let ob = data.clone();
                let (cr, seq, anc) = match self.commit_keyed_cell_batch(session, verb, ContextId::CellDec, "batch-dec", "position.coverage", "operator", row.system_key.clone(), pure, scoped_key, req_digest, status_ref, move |cr, seq| {
                    let mut m = ob; m.insert("cas_root".into(), JsonValue::string(cr.to_hex())); m.insert("cell_dec_seq".into(), JsonValue::unsigned(seq));
                    json::encode(&JsonValue::Object(m)).map(|b| String::from_utf8_lossy(&b).into_owned()).unwrap_or_default()
                }, TimeSource::Filing, row.available_at_unix_secs) { Ok(v) => v, Err(r) => return r };
                data.insert("cas_root".into(), JsonValue::string(cr.to_hex()));
                data.insert("cell_dec_seq".into(), JsonValue::unsigned(seq));
                self.reply_ok(verb, Some(anc), data, format!("recorded none_found coverage for {}", row.system_key))
            }
            _ => self.reply_refusal(verb, 201, "InvalidArg", "record_kind must be event|coverage.", ExitCode::Usage, vec![]),
        }
    }

    /// Internal daemon read verb `position.event.list` (`BD-088`): as-of replay enforcing `208`
    /// lookahead guard and `151 OrphanRight` (`INV-TRF-04`).
    #[cfg(feature = "m0")]
    pub(crate) fn handle_position_event_list(&self, session: &VerifiedSession, args: &BTreeMap<String, JsonValue>) -> ServiceReply {
        let verb = "position.event.list";
        if let Err(e) = self.sessions.require_role(session, ServiceRoleCap::OperatorRead) { return self.reply_auth_err(verb, &e); }
        let cal = match self.replay_position_events() { Ok(c) => c, Err(m) => return self.reply_refusal_for(Some(session), Some("CELL-DEC"), verb, 542, "LedgerCorrupt", &m, ExitCode::Degraded, vec![]) };
        let cut = match args.get("as_of_unix") { None | Some(JsonValue::Null) => wall_clock_seconds().unwrap_or(1_798_761_600), _ => match crate::daemon::parse_strict_i64_field(args, "as_of_unix") { Some(v) => v, None => return self.reply_refusal(verb, 201, "InvalidTimestamp", "as_of_unix must be a canonical integer.", ExitCode::Usage, vec![]) } };
        let mut data = BTreeMap::from([("as_of_unix".into(), JsonValue::Number(cut.to_string())), ("canonical_digest".into(), JsonValue::string(cal.canonical_digest_as_of(cut).to_hex()))]);
        match optional_opt_str_arg(args, "event_id") {
            Ok(Some(eid)) if eid.trim().is_empty() => return self.reply_refusal(verb, 201, "InvalidArg", "event_id must be non-empty.", ExitCode::Usage, vec![]),
            Ok(Some(eid)) => match cal.get_as_of(eid.trim(), cut) {
                Ok(opt) => { data.insert("event".into(), opt.map_or(JsonValue::Null, |e| JsonValue::Object(encode_position_event_map(e)))); }
                Err(e) => return self.reply_refusal(verb, e.refusal_code(), "AvailabilityLookahead", &format!("{e:?}"), ExitCode::DomainLaw, vec![]),
            },
            Ok(None) => {}
            Err(m) => return self.reply_refusal(verb, 201, "InvalidArg", m, ExitCode::Usage, vec![]),
        }
        match optional_opt_str_arg(args, "coverage_system") {
            Ok(Some(csys)) if csys.trim().is_empty() => return self.reply_refusal(verb, 201, "InvalidArg", "coverage_system must be non-empty.", ExitCode::Usage, vec![]),
            Ok(Some(csys)) => match cal.coverage_row_as_of(csys.trim(), cut) {
                Ok(opt) => { data.insert("coverage".into(), opt.map_or(JsonValue::Null, |r| JsonValue::Object(BTreeMap::from([("system_key".into(), JsonValue::string(&r.system_key)), ("outcome".into(), JsonValue::string(&r.outcome)), ("search_record_digest".into(), JsonValue::string(r.search_record_digest.to_hex())), ("available_at_unix_secs".into(), JsonValue::Number(r.available_at_unix_secs.to_string()))])))); }
                Err(e) => return self.reply_refusal(verb, e.refusal_code(), "AvailabilityLookahead", &format!("{e:?}"), ExitCode::DomainLaw, vec![]),
            },
            Ok(None) => {}
            Err(m) => return self.reply_refusal(verb, 201, "InvalidArg", m, ExitCode::Usage, vec![]),
        }
        if let Some(rrv) = args.get("required_rights").filter(|v| !matches!(v, JsonValue::Null)) {
            let JsonValue::Array(arr) = rrv else { return self.reply_refusal(verb, 201, "InvalidArg", "required_rights must be a string array.", ExitCode::Usage, vec![]); };
            let mut req_set = BTreeSet::new();
            for x in arr { let Some(s) = x.as_str() else { return self.reply_refusal(verb, 201, "InvalidArg", "required_rights entries must be strings.", ExitCode::Usage, vec![]); }; req_set.insert(s.to_owned()); }
            if let Err(e) = cal.check_inv_trf_04(&req_set, cut) { return self.reply_refusal(verb, e.refusal_code(), "OrphanRight", &format!("{e:?}"), ExitCode::DomainLaw, vec![]); }
            data.insert("inv_trf_04_passed".into(), JsonValue::Bool(true));
        }
        let rows: Vec<JsonValue> = cal.latest_events_as_of(cut).into_iter().map(|e| JsonValue::Object(encode_position_event_map(e))).collect();
        let n = rows.len();
        data.insert("events".into(), JsonValue::Array(rows));
        self.reply_ok(verb, self.latest_anchor_id.clone(), data, format!("position events at {cut}: {n} visible"))
    }

    #[cfg(feature = "m0")]
    fn screen_refusal_with_data(verb: &str, reply: ServiceReply, data: BTreeMap<String, JsonValue>) -> ServiceReply {
        let mut refusal_data = reply.envelope.data().clone();
        refusal_data.extend(data);
        let envelope = Envelope::new(fpline_envelope::EnvelopeSpec {
            event: reply.envelope.event(),
            verb: verb.into(),
            anchor: reply.envelope.anchor().map(str::to_owned),
            mode: reply.envelope.mode(),
            data: refusal_data,
            certificate: None,
            warnings: vec![],
            refusal: reply.envelope.refusal().cloned(),
            next_actions: reply.envelope.next_actions().to_vec(),
        })
        .expect("screen refusal metadata and computed data are valid FMT-ENV-1");
        ServiceReply { envelope, ..reply }
    }

    /// Require independent evidence from the producer for every installed M0 known answer.
    #[cfg(feature = "m0")]
    pub(crate) fn handle_ratebase_known_answer(&self, session: &VerifiedSession, args: &BTreeMap<String, JsonValue>) -> ServiceReply {
        if let Err(e) = self.sessions.require_role(session, ServiceRoleCap::OperatorRead) { return self.reply_auth_err("ratebase.known_answer", &e); }
        let ka_id = args
            .get("ka_id")
            .or_else(|| args.get("id"))
            .and_then(JsonValue::as_str)
            .map(str::trim)
            .unwrap_or("");
        let verb = "ratebase.known_answer";
        if let Err(message) = optional_opt_str_arg(args, "oracle") { return self.reply_refusal(verb, 201, "InvalidOracle", message, ExitCode::Usage, vec![]); }
        if let Some(value) = args.get("index_year")
            && !matches!(value, JsonValue::Null)
            && !json_u64(value).is_some_and(|year| (1995..=2100).contains(&year))
        {
            return self.reply_refusal(verb, 201, "InvalidIndexYear", "index_year must be a four-digit year in 1995..=2100.", ExitCode::Usage, vec![]);
        }
        // Look up committed CELL-GATE witness first; refuse 270 unless an eligible PASS receipt exists.
        const PRODUCERS: [(&str, &str); 4] = [
            ("KA-RB-01", "pinned proposed/final workpapers and independent replay receipts from BD-076 and BD-060"),
            ("KA-RB-02", "pinned effective-index and comparable-basis inputs with independent ceiling and PCT receipts from BD-078, BD-079 and BD-062"),
            ("KA-RB-03", "BD-080's pinned Keystone reconciliation and independently bound CER and filing receipts"),
            ("KA-RB-04", "BD-083's frozen Page 520 census and independent snapshot, linkbase and denominator receipts"),
        ];
        if let Some((_, requirement)) = PRODUCERS.iter().find(|(id, _)| *id == ka_id) {
            let passing: Vec<_> = self.replay_gate_records(None).into_iter()
                .filter(|r| (r.gate_id == ka_id || r.subject == ka_id) && r.outcome_str == "PASS" && r.log_valid && r.measured_denominators > 0)
                .collect();
            if let Some(latest) = passing.last() {
                let data = BTreeMap::from([
                    ("ka_id".into(), JsonValue::string(ka_id)),
                    ("status".into(), JsonValue::string("verified_gate_receipt")),
                    ("record_id".into(), JsonValue::string(&latest.record_id)),
                    ("stage".into(), JsonValue::string(&latest.stage)),
                    ("commit".into(), JsonValue::string(&latest.commit)),
                    ("anchor_id".into(), JsonValue::string(&latest.anchor_id)),
                    ("cas_root".into(), JsonValue::string(&latest.cas_root)),
                    ("log_digest".into(), JsonValue::string(latest.log_digest.to_hex())),
                    ("measured_denominators".into(), JsonValue::unsigned(latest.measured_denominators)),
                    ("matching_pass_receipts".into(), JsonValue::unsigned(passing.len() as u64)),
                ]);
                return self.reply_ok(verb, Some(latest.anchor_id.clone()), data, format!("{ka_id} verified by {}", latest.record_id));
            }
            return self.reply_refusal_for(Some(session), Some("CELL-SCR"), verb, 270, "IndependentReceiptRequired", &format!("{ka_id} requires {requirement}."), ExitCode::DomainLaw, vec![]);
        }
        let installed = PRODUCERS.map(|(id, _)| id).join(", ");
        self.reply_refusal(verb, 201, "UnknownKnownAnswer", &format!("Choose an installed M0 known answer: {installed}."), ExitCode::Usage, vec![])
    }

    #[cfg(feature = "m0")]
    fn run_keystone_screen(&self, args: &BTreeMap<String, JsonValue>, verb: &str) -> ServiceReply {
        use fpline_regscreen::keystone::{
            BorderDirection, CerFlow, FlowUnit, HASKETT, Product, compare_volumes,
        };
        use fpline_regscreen::multiplier::{SourcePin, SourcePinSpec};
        use fpline_time::{AvailabilityTime, Month, SupportedTime};

        let year_u = match args.get("year").and_then(json_u64) {
            Some(y) if (2020..=2025).contains(&y) => y as i32,
            _ => {
                return self.reply_refusal(verb, 201, "InvalidYear", "keystone screen requires year in 2020..=2025.", ExitCode::Usage, vec![]);
            }
        };
        let company = match optional_str_arg(args, "company", "TransCanada Keystone Pipeline, LP") {
            Ok(s) if !s.trim().is_empty() => s,
            _ => {
                return self.reply_refusal(verb, 201, "InvalidCompany", "company must be a non-empty string.", ExitCode::Usage, vec![]);
            }
        };
        let Some(filed_str) = args.get("filed_barrels").and_then(JsonValue::as_str) else { return self.reply_refusal(verb, 201, "MissingFiledBarrels", "keystone screen requires filed_barrels rational string.", ExitCode::Usage, vec![]); };
        let Ok(filed_barrels) = parse_rational_str(filed_str) else {
            return self.reply_refusal(verb, 201, "InvalidFiledBarrels", "filed_barrels must be an exact integer or num/den rational.", ExitCode::Usage, vec![]);
        };
        let Some(JsonValue::Array(raw_flows)) = args.get("cer_flows") else { return self.reply_refusal(verb, 270, "FilingIncomplete", "keystone screen requires cer_flows array (24 Heavy/Light monthly records).", ExitCode::DomainLaw, vec![]); };
        let locator = match crate::daemon::optional_str_arg(args, "snapshot_locator", "cer:open-canada:crude-oil-exports-haskett") { Ok(v) => v, Err(m) => return self.reply_refusal(verb, 201, "InvalidSourcePin", m, ExitCode::Usage, vec![]) };
        let vintage = match crate::daemon::optional_str_arg(args, "snapshot_vintage", "2025-12-31") { Ok(v) => v, Err(m) => return self.reply_refusal(verb, 201, "InvalidSourcePin", m, ExitCode::Usage, vec![]) };
        let sha_digest = match parse_nonzero_hex_pin(args, "source_sha256") { Ok(v) => v, Err(m) => return self.reply_refusal(verb, 201, "MissingSourcePin", &m, ExitCode::Usage, vec![]) };
        let receipt_digest = match parse_nonzero_hex_pin(args, "receipt_digest") { Ok(v) => v, Err(m) => return self.reply_refusal(verb, 201, "MissingSourcePin", &m, ExitCode::Usage, vec![]) };
        let Ok(receipt_id) = fpline_units::RuntimeId::parse("rcpt_m0_keystone") else {
            return self.reply_refusal(verb, 542, "InternalReceiptId", "invalid internal receipt id", ExitCode::Degraded, vec![]);
        };
        let pub_ts = Instant::from_unix_seconds(1_751_328_000);
        let snapshot = match SourcePin::from_supplied(SourcePinSpec {
            world: self.sessions.active_world().clone(),
            receipt: receipt_id,
            receipt_digest,
            source_sha256: *sha_digest.as_bytes(),
            locator: locator.to_owned(),
            vintage: vintage.to_owned(),
            publication_time: SupportedTime::at(pub_ts),
            available_to_decider: AvailabilityTime::at(pub_ts),
            sequence: 1,
        }) {
            Ok(s) => s,
            Err(e) => {
                return self.reply_refusal(verb, e.refusal_code().unwrap_or(201), "InvalidSourcePin", &e.to_string(), ExitCode::DomainLaw, vec![]);
            }
        };

        let mut flows = Vec::with_capacity(raw_flows.len());
        for (idx, item) in raw_flows.iter().enumerate() {
            let record = item.get("record").and_then(json_u64).unwrap_or((idx + 1) as u64);
            let Some(month_u) = item.get("month").and_then(json_u64).and_then(|m| u8::try_from(m).ok()) else { return self.reply_refusal(verb, 201, "InvalidCerFlow", "cer_flows entry missing month 1..=12.", ExitCode::Usage, vec![]); };
            let row_year = match item.get("year") {
                None | Some(JsonValue::Null) => year_u,
                Some(v) => match json_u64(v).and_then(|y| i32::try_from(y).ok()) {
                    Some(y) => y,
                    None => return self.reply_refusal(verb, 201, "InvalidCerFlow", "cer_flows entry has invalid year.", ExitCode::Usage, vec![]),
                },
            };
            let Ok(period) = Month::new(row_year, month_u) else {
                return self.reply_refusal(verb, 201, "InvalidCerFlow", "cer_flows entry has invalid year/month.", ExitCode::Usage, vec![]);
            };
            let product = match item.get("product").and_then(JsonValue::as_str) {
                Some("heavy" | "Heavy") => Product::Heavy,
                Some("light" | "Light") => Product::Light,
                _ => {
                    return self.reply_refusal(verb, 201, "InvalidCerFlow", "cer_flows product must be heavy|light.", ExitCode::Usage, vec![]);
                }
            };
            let row_company = item
                .get("company")
                .and_then(JsonValue::as_str)
                .unwrap_or(company);
            let point = item
                .get("point")
                .and_then(JsonValue::as_str)
                .unwrap_or(HASKETT);
            let trade_type = item
                .get("trade_type")
                .and_then(JsonValue::as_str)
                .unwrap_or("Export");
            let direction = match item
                .get("direction")
                .and_then(JsonValue::as_str)
                .unwrap_or("into_us")
            {
                "into_us" | "IntoUnitedStates" => BorderDirection::IntoUnitedStates,
                "into_canada" | "IntoCanada" => BorderDirection::IntoCanada,
                _ => {
                    return self.reply_refusal(verb, 201, "InvalidCerFlow", "direction must be into_us|into_canada.", ExitCode::Usage, vec![]);
                }
            };
            let unit = match item
                .get("unit")
                .and_then(JsonValue::as_str)
                .unwrap_or("thousand_m3_per_day")
            {
                "thousand_m3_per_day" | "ThousandCubicMetresPerDay" => {
                    FlowUnit::ThousandCubicMetresPerDay
                }
                "m3_per_day" | "CubicMetresPerDay" => FlowUnit::CubicMetresPerDay,
                _ => {
                    return self.reply_refusal(verb, 201, "InvalidCerFlow", "unit must be thousand_m3_per_day|m3_per_day.", ExitCode::Usage, vec![]);
                }
            };
            let Some(daily_token) = item.get("daily_token").and_then(JsonValue::as_str) else { return self.reply_refusal(verb, 201, "InvalidCerFlow", "cer_flows entry missing daily_token decimal string.", ExitCode::Usage, vec![]); };
            flows.push(CerFlow {
                source: snapshot.fingerprint(),
                record,
                period,
                product,
                company: row_company.to_owned(),
                point: point.to_owned(),
                trade_type: trade_type.to_owned(),
                direction,
                unit,
                daily_token: daily_token.to_owned(),
            });
        }

        let cmp = match compare_volumes(year_u, company, &snapshot, &flows, filed_barrels) {
            Ok(c) => c,
            Err(e) => {
                let code = e.refusal_code().unwrap_or(101);
                let exit = if code == 380 {
                    ExitCode::Authorization
                } else {
                    ExitCode::DomainLaw
                };
                return self.reply_refusal(verb, code, "KeystoneCheckRefused", &e.to_string(), exit, vec![]);
            }
        };

        let (abs_num, abs_den) = cmp.absolute_relative_residual();
        let mut data = BTreeMap::new();
        data.insert("recipe".into(), JsonValue::string("keystone"));
        data.insert("engine".into(), JsonValue::string("fpline-regscreen::keystone"));
        data.insert("year".into(), JsonValue::unsigned(year_u as u64));
        data.insert("row_count".into(), JsonValue::unsigned(cmp.rows.len() as u64));
        data.insert("cubic_metres_exact".into(), JsonValue::string(format!("{}/{}", cmp.cubic_metres.numerator(), cmp.cubic_metres.denominator())));
        data.insert("cer_barrels_exact".into(), JsonValue::string(format!("{}/{}", cmp.cer_barrels.numerator(), cmp.cer_barrels.denominator())));
        data.insert("filed_barrels_exact".into(), JsonValue::string(format!("{}/{}", cmp.filed_barrels.numerator(), cmp.filed_barrels.denominator())));
        data.insert("signed_relative_residual_exact".into(), JsonValue::string(format!("{}/{}", cmp.signed_relative_residual.numerator(), cmp.signed_relative_residual.denominator())));
        data.insert("abs_relative_residual_exact".into(), JsonValue::string(format!("{abs_num}/{abs_den}")));
        data.insert("within_one_percent".into(), JsonValue::Bool(cmp.within_one_percent));
        let anchor = self.latest_anchor_id.clone();
        self.reply_ok(verb, anchor, data, format!("keystone volume reconciliation {year_u}: within_one_percent={}", cmp.within_one_percent))
    }

    #[cfg(feature = "m0")]
    fn run_page520_census_screen(&self, args: &BTreeMap<String, JsonValue>, verb: &str) -> ServiceReply {
        use fpline_claim::{FilingDimensionValue, ScopeId, SourceSha256};
        use fpline_ratebase::census::{CensusKey, CensusPins, FiledDth, Page520Filing, run_page520};

        let Some(JsonValue::Array(raw_filings)) = args.get("filings") else { return self.reply_refusal(verb, 270, "FilingIncomplete", "census screen requires filings array.", ExitCode::DomainLaw, vec![]); };
        let cut_secs = args
            .get("cut_unix_secs")
            .and_then(json_u64)
            .and_then(|u| i64::try_from(u).ok())
            .unwrap_or(1_751_328_000);
        let snapshot_pin = match parse_nonzero_hex_pin(args, "snapshot_sha256")
            .and_then(|d| SourceSha256::parse_hex(&d.to_hex()).map_err(|e| e.to_string()))
        {
            Ok(p) => p,
            Err(m) => {
                return self.reply_refusal(verb, 201, "MissingSourcePin", &m, ExitCode::Usage, vec![]);
            }
        };
        let linkbase_pin = match parse_nonzero_hex_pin(args, "linkbase_sha256")
            .and_then(|d| SourceSha256::parse_hex(&d.to_hex()).map_err(|e| e.to_string()))
        {
            Ok(p) => p,
            Err(m) => {
                return self.reply_refusal(verb, 201, "MissingSourcePin", &m, ExitCode::Usage, vec![]);
            }
        };
        let tolerance_pin = match parse_nonzero_hex_pin(args, "tolerance_sha256")
            .and_then(|d| SourceSha256::parse_hex(&d.to_hex()).map_err(|e| e.to_string()))
        {
            Ok(p) => p,
            Err(m) => {
                return self.reply_refusal(verb, 201, "MissingSourcePin", &m, ExitCode::Usage, vec![]);
            }
        };
        let pins = CensusPins {
            snapshot: snapshot_pin,
            linkbase: linkbase_pin,
            tolerance_row: tolerance_pin,
        };

        let parse_dth = |item: &JsonValue, field: &str, row_source: &SourceSha256| -> Result<FiledDth, String> {
            let fact_digest = |suffix: &str| -> Result<Digest, String> {
                let explicit_key = format!("{field}_fact_digest");
                if let Some(hex_s) = item.get(&explicit_key).and_then(JsonValue::as_str) {
                    let d = Digest::parse_hex(hex_s.trim())
                        .map_err(|_| format!("{explicit_key} must be 64 lowercase hex chars"))?;
                    if d.as_bytes() == &[0u8; 32] {
                        return Err(format!("{explicit_key} must not be all-zero"));
                    }
                    return Ok(d);
                }
                let mut buf = b"fpline.census.fact.v1\0".to_vec();
                buf.extend_from_slice(row_source.as_bytes());
                buf.push(0);
                buf.extend_from_slice(field.as_bytes());
                buf.push(0);
                buf.extend_from_slice(suffix.as_bytes());
                Ok(hash(&buf))
            };
            match item.get(field) {
                None => Ok(FiledDth::Absent),
                Some(JsonValue::Null) => Ok(FiledDth::Nil {
                    fact: fact_digest("nil")?,
                }),
                Some(JsonValue::String(s)) if s.eq_ignore_ascii_case("absent") => Ok(FiledDth::Absent),
                Some(JsonValue::String(s)) if s.eq_ignore_ascii_case("nil") => Ok(FiledDth::Nil {
                    fact: fact_digest("nil")?,
                }),
                Some(JsonValue::String(s)) => {
                    let dth = parse_rational_str(s)?;
                    Ok(FiledDth::Value {
                        dth,
                        fact: fact_digest(s)?,
                    })
                }
                Some(_) => Err(format!("{field} must be rational string, \"nil\", \"absent\", or null")),
            }
        };

        let mut filings = Vec::with_capacity(raw_filings.len());
        for (idx, item) in raw_filings.iter().enumerate() {
            let Some(cid_s) = item.get("cid").and_then(JsonValue::as_str) else { return self.reply_refusal(verb, 201, "InvalidFiling", "census filing missing cid.", ExitCode::Usage, vec![]); };
            let Ok(cid) = ScopeId::parse(cid_s) else {
                return self.reply_refusal(verb, 201, "InvalidFiling", "invalid census cid token.", ExitCode::Usage, vec![]);
            };
            let Some(year_u) = item.get("year").and_then(json_u64) else { return self.reply_refusal(verb, 201, "InvalidFiling", "census filing missing year.", ExitCode::Usage, vec![]); };
            let Some(src_hex) = item.get("source_sha256").and_then(JsonValue::as_str) else { return self.reply_refusal(verb, 201, "MissingSourcePin", "each census filing requires explicit non-zero 64-hex source_sha256.", ExitCode::Usage, vec![]); };
            let Ok(row_source) = SourceSha256::parse_hex(src_hex.trim()) else {
                return self.reply_refusal(verb, 201, "MissingSourcePin", "census filing source_sha256 must be non-zero 64-hex.", ExitCode::Usage, vec![]);
            };
            let system_s = item
                .get("system")
                .and_then(JsonValue::as_str)
                .unwrap_or("system-default");
            let fid_s = item
                .get("filing_id")
                .and_then(JsonValue::as_str)
                .map(ToOwned::to_owned)
                .unwrap_or_else(|| format!("fil-{idx}"));
            let Ok(filing_id) = ScopeId::parse(&fid_s) else {
                return self.reply_refusal(verb, 201, "InvalidFiling", "invalid census filing_id token.", ExitCode::Usage, vec![]);
            };
            let pub_ts = item
                .get("published_unix_secs")
                .and_then(json_u64)
                .and_then(|u| i64::try_from(u).ok())
                .unwrap_or(cut_secs);
            let total_member = matches!(
                item.get("total_or_default_member"),
                Some(JsonValue::Bool(true))
            );
            let (Ok(r16), Ok(d30), Ok(l32), Ok(t34)) = (
                parse_dth(item, "receipts_16", &row_source),
                parse_dth(item, "deliveries_30", &row_source),
                parse_dth(item, "lauf_32", &row_source),
                parse_dth(item, "filed_total_34", &row_source),
            ) else {
                return self.reply_refusal(verb, 201, "InvalidFilingLine", "invalid rational or fact digest in census filing line.", ExitCode::Usage, vec![]);
            };
            let Ok(year_i32) = i32::try_from(year_u) else {
                return self.reply_refusal(verb, 201, "InvalidFiling", "census filing year exceeds i32 bounds.", ExitCode::Usage, vec![]);
            };
            filings.push(Page520Filing {
                key: CensusKey {
                    cid,
                    year: year_i32,
                    system: FilingDimensionValue::Typed(system_s.to_owned()),
                },
                filing_id,
                published: Instant::from_unix_seconds(pub_ts),
                source: row_source,
                total_or_default_member: total_member,
                receipts_16: r16,
                deliveries_30: d30,
                lauf_32: l32,
                filed_total_34: t34,
            });
        }

        let res = match run_page520(&filings, Instant::from_unix_seconds(cut_secs), pins) { Ok(v) => v, Err(e) => return self.reply_refusal(verb, 101, "CensusFailed", &format!("{e:?}"), ExitCode::DomainLaw, vec![]) };

        let tally_obj = |t: &fpline_ratebase::census::CensusTally| -> JsonValue {
            JsonValue::Object(BTreeMap::from([("matched".into(), JsonValue::unsigned(t.matched.len() as u64)), ("denominator".into(), JsonValue::unsigned(t.denominator.len() as u64)),]))
        };
        let mut data = BTreeMap::new();
        data.insert("recipe".into(), JsonValue::string("census"));
        data.insert("engine".into(), JsonValue::string("fpline-ratebase::census"));
        data.insert("row_count".into(), JsonValue::unsigned(res.rows.len() as u64));
        data.insert("filed_arithmetic".into(), tally_obj(&res.filed_arithmetic));
        data.insert("complete_receipts".into(), tally_obj(&res.complete_receipts));
        data.insert("zero_fill_receipts".into(), tally_obj(&res.zero_fill_receipts));
        data.insert("missing_line_30_count".into(), JsonValue::unsigned(res.missing_line_30.len() as u64));
        data.insert("missing_line_32_count".into(), JsonValue::unsigned(res.missing_line_32.len() as u64));
        let anchor = self.latest_anchor_id.clone();
        self.reply_ok(verb, anchor, data, format!("page 520 census: {} rows, complete_receipts={}/{}", res.rows.len(), res.complete_receipts.matched.len(), res.complete_receipts.denominator.len()))
    }

    /// Exact D-11 / RM26-6 five-year Kahn oil-index calculation wired to `fpline-ratebase::kahn::compute_kahn`.
    #[cfg(feature = "m0")]
    pub(crate) fn handle_ratebase_kahn(&self, session: &VerifiedSession, args: &BTreeMap<String, JsonValue>) -> ServiceReply {
        if let Err(e) = self.sessions.require_role(session, ServiceRoleCap::OperatorRead) { return self.reply_auth_err("ratebase.kahn", &e); }
        let parse_rat = |val: &JsonValue, label: &str| -> Result<fpline_units::Rational, String> {
            let Some(s) = val.as_str() else {
                return Err(format!("{label} must be an integer or 'num/den' string"));
            };
            if let Some((n_str, d_str)) = s.split_once('/') {
                let n: i128 = n_str.trim().parse().map_err(|_| format!("invalid numerator in {label}"))?;
                let d: u128 = d_str.trim().parse().map_err(|_| format!("invalid denominator in {label}"))?;
                fpline_units::Rational::new(n, d).map_err(|e| e.to_string())
            } else {
                let n: i128 = s.trim().parse().map_err(|_| format!("invalid integer in {label}"))?;
                Ok(fpline_units::Rational::from_integer(n))
            }
        };

        let Some(ppi_base_v) = args.get("ppi_base") else { return self.reply_refusal("ratebase.kahn", 201, "MissingPpiBase", "ratebase kahn requires ppi_base.", ExitCode::Usage, vec![]); };
        let Some(ppi_end_v) = args.get("ppi_end") else { return self.reply_refusal("ratebase.kahn", 201, "MissingPpiEnd", "ratebase kahn requires ppi_end.", ExitCode::Usage, vec![]); };
        let Some(JsonValue::Array(raw_rows)) = args.get("rows") else { return self.reply_refusal("ratebase.kahn", 201, "MissingRows", "ratebase kahn requires rows array.", ExitCode::Usage, vec![]); };

        let ppi_base = match parse_rat(ppi_base_v, "ppi_base") { Ok(v) => v, Err(m) => return self.reply_refusal("ratebase.kahn", 201, "InvalidPpi", &m, ExitCode::Usage, vec![]) };
        let ppi_end = match parse_rat(ppi_end_v, "ppi_end") { Ok(v) => v, Err(m) => return self.reply_refusal("ratebase.kahn", 201, "InvalidPpi", &m, ExitCode::Usage, vec![]) };

        let mut rows = Vec::with_capacity(raw_rows.len());
        for item in raw_rows {
            let Some(cid) = item.get("cid").and_then(JsonValue::as_str) else { return self.reply_refusal("ratebase.kahn", 201, "InvalidRow", "row missing cid", ExitCode::Usage, vec![]); };
            let Some(bc_v) = item.get("base_cost") else { return self.reply_refusal("ratebase.kahn", 201, "InvalidRow", "row missing base_cost", ExitCode::Usage, vec![]); };
            let Some(ec_v) = item.get("end_cost") else { return self.reply_refusal("ratebase.kahn", 201, "InvalidRow", "row missing end_cost", ExitCode::Usage, vec![]); };
            let Some(bbm_v) = item.get("base_barrel_miles") else { return self.reply_refusal("ratebase.kahn", 201, "InvalidRow", "row missing base_barrel_miles", ExitCode::Usage, vec![]); };
            let Some(ebm_v) = item.get("end_barrel_miles") else { return self.reply_refusal("ratebase.kahn", 201, "InvalidRow", "row missing end_barrel_miles", ExitCode::Usage, vec![]); };
            let (Ok(bc), Ok(ec), Ok(bbm), Ok(ebm)) = (
                parse_rat(bc_v, "base_cost"),
                parse_rat(ec_v, "end_cost"),
                parse_rat(bbm_v, "base_barrel_miles"),
                parse_rat(ebm_v, "end_barrel_miles"),
            ) else {
                return self.reply_refusal("ratebase.kahn", 201, "InvalidRow", "invalid rational operand in Kahn row", ExitCode::Usage, vec![]);
            };
            match fpline_ratebase::kahn::KahnRow::new(cid, bc, ec, bbm, ebm) {
                Ok(r) => rows.push(r),
                Err(e) => {
                    return self.reply_refusal("ratebase.kahn", 101, "InvalidKahnRow", &e.to_string(), ExitCode::DomainLaw, vec![]);
                }
            }
        }

        let input = match fpline_ratebase::kahn::KahnInput::new(
            rows,
            ppi_base,
            ppi_end,
            fpline_ratebase::kahn::QuantileConvention::Type7,
        ) {
            Ok(i) => i,
            Err(e) => {
                return self.reply_refusal("ratebase.kahn", 101, "InvalidKahnInput", &e.to_string(), ExitCode::DomainLaw, vec![]);
            }
        };
        let receipt = match fpline_ratebase::kahn::compute_kahn(&input) { Ok(v) => v, Err(e) => return self.reply_refusal("ratebase.kahn", 101, "KahnComputeFailed", &e.to_string(), ExitCode::DomainLaw, vec![]) };

        let mut data = BTreeMap::new();
        data.insert("eligible_count".into(), JsonValue::unsigned(receipt.eligible_count() as u64));
        data.insert("retained_count".into(), JsonValue::unsigned(receipt.retained_count() as u64));
        data.insert("differential_pp".into(), JsonValue::string(format!("{:.12}", receipt.differential_pp().get())));
        data.insert("input_digest".into(), JsonValue::string(receipt.input_digest().to_hex()));
        data.insert("function_digest".into(), JsonValue::string(receipt.function_digest().to_hex()));
        data.insert("receipt_digest".into(), JsonValue::string(receipt.digest().to_hex()));
        let anchor = self.latest_anchor_id.clone();
        self.reply_ok("ratebase.kahn", anchor, data, format!("kahn cohort {}/{} retained, differential_pp={:.6}", receipt.retained_count(), receipt.eligible_count(), receipt.differential_pp().get()))
    }

    /// `fpline forecast register` (`BD-038`): freezes a `ForecastRegistration`,
    /// blinds it with 256-bit OS entropy (`BLAKE3("fpline.fc.v1" || nonce || canonical_record_bytes)`),
    /// persists the private `0o600` reveal vault BEFORE appending to `CELL-FCST`, and enforces
    /// authorize-before-dedup idempotency.
    #[cfg(feature = "m0")]
    pub(crate) fn handle_forecast_register(&mut self, session: &VerifiedSession, args: &BTreeMap<String, JsonValue>, idem_key: Option<&str>) -> ServiceReply {
        use std::fs::File;
        use std::io::Read;

        if let Err(e) = self.sessions.require_role(session, ServiceRoleCap::FilingWrite) { return self.reply_auth_err("forecast.register", &e); }
        let (scoped_key, req_digest) = match self.begin_optional_keyed_write(session, "forecast.register", Some("CELL-FCST"), args, idem_key, "Idempotency key already committed with a different forecast.register payload.", "forecast register") { Ok(v) => v, Err(r) => return r };

        let Some(question_id) = args.get("question_id").and_then(JsonValue::as_str) else { return self.reply_refusal("forecast.register", 201, "MissingQuestionId", "forecast register requires question_id.", ExitCode::Usage, vec![]); };
        let Some(respondent_id) = args.get("respondent_id").and_then(JsonValue::as_str) else { return self.reply_refusal("forecast.register", 201, "MissingRespondentId", "forecast register requires respondent_id.", ExitCode::Usage, vec![]); };
        let Some(target_start_unix_secs) = args
            .get("target_start_unix_secs")
            .and_then(json_u64)
            .and_then(|v| i64::try_from(v).ok())
        else {
            return self.reply_refusal("forecast.register", 201, "MissingTargetStart", "forecast register requires positive target_start_unix_secs.", ExitCode::Usage, vec![]);
        };
        let disclosure_rule = match optional_str_arg(
            args,
            "disclosure_search_rule",
            "ferc.ecollection:earliest-public-filing",
        ) {
            Ok(s) => s,
            Err(m) => return self.reply_refusal("forecast.register", 201, "InvalidArg", m, ExitCode::Usage, vec![]),
        };
        let estimand_str = match optional_str_arg(args, "estimand", "observable") { Ok(v) => v, Err(m) => return self.reply_refusal("forecast.register", 201, "InvalidArg", m, ExitCode::Usage, vec![]) };
        let Some(estimand) = fpline_forecast::ForecastEstimand::parse(estimand_str) else { return self.reply_refusal("forecast.register", 201, "InvalidEstimand", "estimand must be observable|interventional|counterfactual.", ExitCode::Usage, vec![]); };
        let is_nowcast = match optional_bool_arg(args, "nowcast", false) { Ok(v) => v, Err(m) => return self.reply_refusal("forecast.register", 201, "InvalidArg", m, ExitCode::Usage, vec![]) };
        let law_kind = match optional_str_arg(args, "law_kind", "gaussian") { Ok(v) => v, Err(m) => return self.reply_refusal("forecast.register", 201, "InvalidArg", m, ExitCode::Usage, vec![]) };

        let parse_f64 = |key: &str| -> Result<fpline_core::CanonicalF64, String> {
            let s = args
                .get(key)
                .and_then(JsonValue::as_str)
                .ok_or_else(|| format!("{key} must be a finite decimal string"))?;
            let v: f64 = s.parse().map_err(|_| format!("{key} is not a valid f64"))?;
            fpline_core::CanonicalF64::new(v).map_err(|e| e.to_string())
        };

        let law = match law_kind {
            "gaussian" => {
                let qty = match optional_str_arg(args, "quantity", "page700_cos") { Ok(v) => v, Err(m) => return self.reply_refusal("forecast.register", 201, "InvalidArg", m, ExitCode::Usage, vec![]) };
                let unit = match optional_str_arg(args, "unit", "USD") { Ok(v) => v, Err(m) => return self.reply_refusal("forecast.register", 201, "InvalidArg", m, ExitCode::Usage, vec![]) };
                let (Ok(space), Ok(mean), Ok(std_dev)) = (
                    fpline_forecast::QuantitySpace::new(qty, unit),
                    parse_f64("mean"),
                    parse_f64("std_dev"),
                ) else {
                    return self.reply_refusal("forecast.register", 617, "ImproperScoringRule", "gaussian registration requires valid quantity, unit, mean, and positive std_dev.", ExitCode::Authorization, vec![]);
                };
                fpline_forecast::RegisteredLaw::Gaussian {
                    space,
                    mean,
                    std_dev,
                }
            }
            "interval" => {
                let qty = match optional_str_arg(args, "quantity", "page700_cos") { Ok(v) => v, Err(m) => return self.reply_refusal("forecast.register", 201, "InvalidArg", m, ExitCode::Usage, vec![]) };
                let unit = match optional_str_arg(args, "unit", "USD") { Ok(v) => v, Err(m) => return self.reply_refusal("forecast.register", 201, "InvalidArg", m, ExitCode::Usage, vec![]) };
                let (Ok(space), Ok(lower), Ok(upper), Ok(alpha_raw)) = (
                    fpline_forecast::QuantitySpace::new(qty, unit),
                    parse_f64("lower"),
                    parse_f64("upper"),
                    parse_f64("alpha"),
                ) else {
                    return self.reply_refusal("forecast.register", 617, "ImproperScoringRule", "interval registration requires valid quantity, unit, lower <= upper, and alpha in (0,1).", ExitCode::Authorization, vec![]);
                };
                let Ok(alpha) = fpline_forecast::Probability::new(alpha_raw) else {
                    return self.reply_refusal("forecast.register", 617, "ImproperScoringRule", "alpha must lie strictly between 0 and 1.", ExitCode::Authorization, vec![]);
                };
                fpline_forecast::RegisteredLaw::CentralInterval {
                    space,
                    lower,
                    upper,
                    alpha,
                }
            }
            "bernoulli" => {
                let ev_name = match optional_str_arg(args, "event", question_id) { Ok(v) => v, Err(m) => return self.reply_refusal("forecast.register", 201, "InvalidArg", m, ExitCode::Usage, vec![]) };
                let (Ok(event), Ok(p_raw)) = (
                    fpline_forecast::EventSpace::new(ev_name),
                    parse_f64("probability"),
                ) else {
                    return self.reply_refusal("forecast.register", 617, "ImproperScoringRule", "bernoulli registration requires valid event and probability in [0,1].", ExitCode::Authorization, vec![]);
                };
                let Ok(probability) = fpline_forecast::Probability::new(p_raw) else {
                    return self.reply_refusal("forecast.register", 617, "ImproperScoringRule", "probability must lie in [0, 1].", ExitCode::Authorization, vec![]);
                };
                fpline_forecast::RegisteredLaw::Bernoulli { event, probability }
            }
            _ => {
                return self.reply_refusal("forecast.register", 201, "InvalidLawKind", "law_kind must be gaussian|interval|bernoulli.", ExitCode::Usage, vec![]);
            }
        };

        let anchor_id = self
            .latest_anchor_id
            .clone()
            .unwrap_or_else(|| "anc_0000000000000001".to_owned());
        let source_digests: Vec<Digest> = match args.get("source_digests") {
            None | Some(JsonValue::Null) => Vec::new(),
            Some(JsonValue::Array(items)) => {
                let mut set = std::collections::BTreeSet::new();
                for it in items {
                    let Some(d) = it.as_str().and_then(|s| Digest::parse_hex(s.trim()).ok()).filter(|d| d.as_bytes() != &[0u8; 32]) else {
                        return self.reply_refusal("forecast.register", 201, "InvalidSourceDigests", "source_digests entries must be non-zero 64-hex BLAKE3 digests.", ExitCode::Usage, vec![]);
                    };
                    if !set.insert(d) {
                        return self.reply_refusal("forecast.register", 201, "InvalidSourceDigests", "source_digests must not contain duplicate digests.", ExitCode::Usage, vec![]);
                    }
                }
                set.into_iter().collect()
            }
            Some(_) => return self.reply_refusal("forecast.register", 201, "InvalidSourceDigests", "source_digests must be an array of 64-hex digests.", ExitCode::Usage, vec![]),
        };
        let reg = match fpline_forecast::ForecastRegistration::freeze(
            self.sessions.active_world().clone(),
            question_id,
            respondent_id,
            &anchor_id,
            &session.principal_id,
            estimand,
            target_start_unix_secs,
            disclosure_rule,
            law,
            source_digests,
            is_nowcast,
        ) {
            Ok(r) => r,
            Err(e) => {
                return self.reply_refusal("forecast.register", e.refusal_code(), "ForecastRegistrationRefused", &e.to_string(), ExitCode::try_from(e.exit_code()).unwrap_or(ExitCode::DomainLaw), vec![]);
            }
        };

        let mut nonce_bytes = [0u8; 32];
        if let Err(e) = File::open("/dev/urandom").and_then(|mut f| f.read_exact(&mut nonce_bytes)) { return self.reply_refusal_for(Some(session), Some("CELL-FCST"), "forecast.register", 542, "EntropyUnavailable", &format!("failed reading 256-bit blinding nonce from /dev/urandom: {e}"), ExitCode::Degraded, vec![]); }
        let Ok(nonce) = fpline_forecast::BlindingNonce::from_bytes(nonce_bytes) else {
            return self.reply_refusal_for(Some(session), Some("CELL-FCST"), "forecast.register", 542, "WeakNonce", "entropy check failed.", ExitCode::Degraded, vec![]);
        };
        let commitment = fpline_forecast::BlindedCommitment::commit(&reg, nonce);
        let reg_id = commitment.registration_id.clone();
        let commit_hex = commitment.commitment_digest.to_hex();

        // VAULT-BEFORE-LEDGER: persist the private 0o600 reveal vault BEFORE committing to CELL-FCST
        // so an interruption after ledger commit NEVER strands an unopenable blinded commitment!
        self.forecasts.insert(
            reg_id.clone(),
            StoredForecast {
                registration: reg,
                registrar_principal: session.principal_id.clone(),
                nonce,
                commitment: commitment.clone(),
                resolved: false,
                resolution_digest: None,
            },
        );
        if let Err(e) = self.persist_forecast_vault() {
            self.forecasts.remove(&reg_id);
            return self.reply_refusal_for(Some(session), Some("CELL-FCST"), "forecast.register", 542, "VaultPersistFailed", &e, ExitCode::Degraded, vec![]);
        }

        // Publish ONLY the pure blinded commitment to CAS (no `_idem_*` leakage); embed
        // idempotency metadata only in the `CELL-FCST` ledger delta for restart recovery.
        let mut commit_map = BTreeMap::from([("registration_id".into(), JsonValue::string(&reg_id)), ("commitment_digest".into(), JsonValue::string(&commit_hex)), ("anchor_id".into(), JsonValue::string(&anchor_id)), ("is_nowcast_at_issue".into(), JsonValue::Bool(is_nowcast))]);
        let cas_bytes = match json::encode(&JsonValue::Object(commit_map.clone())) {
            Ok(b) => b,
            Err(e) => {
                self.forecasts.remove(&reg_id);
                let _ = self.persist_forecast_vault();
                return self.reply_refusal_for(Some(session), Some("CELL-FCST"), "forecast.register", 542, "EncodeFailed", &e.to_string(), ExitCode::Degraded, vec![]);
            }
        };
        let (cas_manifest, _) = match self.cas.put_bytes(&cas_bytes) {
            Ok(m) => m,
            Err(e) => {
                self.forecasts.remove(&reg_id);
                let _ = self.persist_forecast_vault();
                return self.reply_refusal_for(Some(session), Some("CELL-FCST"), "forecast.register", 542, "CasWriteFailed", &e.to_string(), ExitCode::Degraded, vec![]);
            }
        };
        let head = self.ledger.head(ContextId::CellFcst);
        let next_seq = head.seq + 1;
        let prelim_outcome = json::encode(&JsonValue::Object(BTreeMap::from([
            ("already_prepared".into(), JsonValue::Bool(false)),
            ("registration_id".into(), JsonValue::string(&reg_id)),
            ("commitment_digest".into(), JsonValue::string(&commit_hex)),
            ("cas_blake3".into(), JsonValue::string(cas_manifest.root.to_hex())),
            ("cell_fcst_seq".into(), JsonValue::unsigned(next_seq)),
            ("is_nowcast_at_issue".into(), JsonValue::Bool(is_nowcast)),
        ]))).map(|b| String::from_utf8_lossy(&b).into_owned()).unwrap_or_default();
        if let Some(ref key) = scoped_key {
            crate::daemon::insert_idem_fields(&mut commit_map, key, &req_digest, &session.principal_id, &reg_id, Some(&prelim_outcome));
        }
        let delta_bytes = match json::encode(&JsonValue::Object(commit_map)) {
            Ok(b) => b,
            Err(e) => { self.forecasts.remove(&reg_id); let _ = self.persist_forecast_vault(); return self.reply_refusal_for(Some(session), Some("CELL-FCST"), "forecast.register", 542, "EncodeFailed", &e.to_string(), ExitCode::Degraded, vec![]); }
        };
        let evidence = TimeEvidence::new(TimeSource::Filing, Instant::from_unix_seconds(1_751_328_000), Some(1)).expect("time evidence");
        let delta = DeltaRecord { subject: reg_id.clone(), kind: "forecast.commit".into(), lane: "operator".into(), cas_root: Some(cas_manifest.root), refs: Vec::new(), payload: delta_bytes };
        let witness = HeadWitness { context: ContextId::CellFcst, subject: "*".into(), expected_seq: head.seq, expected_digest: head.digest };
        let receipt = match self.append_durable_delta(ContextId::CellFcst, "batch-fcst", delta, witness, evidence) {
            Ok(r) => r,
            Err(e) => { self.forecasts.remove(&reg_id); let _ = self.persist_forecast_vault(); return self.reply_refusal_for(Some(session), Some("CELL-FCST"), "forecast.register", 542, "LedgerAppendFailed", &e.to_string(), ExitCode::Degraded, vec![]); }
        };
        let data = BTreeMap::from([
            ("already_prepared".into(), JsonValue::Bool(false)), ("registration_id".into(), JsonValue::string(&reg_id)),
            ("commitment_digest".into(), JsonValue::string(&commit_hex)), ("cas_blake3".into(), JsonValue::string(cas_manifest.root.to_hex())),
            ("cell_fcst_seq".into(), JsonValue::unsigned(receipt.seq)), ("is_nowcast_at_issue".into(), JsonValue::Bool(is_nowcast)),
        ]);

        if let Some(ref key) = scoped_key {
            let outcome_json = json::encode(&JsonValue::Object(data.clone())).unwrap_or_default();
            self.idempotency.record_committed_in_memory(StoredIdempotencyRecord {
                key: key.clone(),
                request_digest: req_digest,
                origin_principal: session.principal_id.clone(),
                status_ref: reg_id.clone(),
                outcome_json: String::from_utf8_lossy(&outcome_json).into_owned(),
            });
        }

        let new_anchor = match self.publish_current_anchor() { Ok(v) => v, Err(e) => return self.reply_refusal_for(Some(session), Some("CELL-FCST"), "forecast.register", 505, "Indeterminate", &format!("CELL-FCST committed seq {} ({reg_id}) but anchor publish failed: {e}", receipt.seq), ExitCode::Indeterminate, vec![]) };

        if scoped_key.is_some()
            && let Err(e) = self.idempotency.persist()
        {
            return self.reply_refusal_for(Some(session), Some("CELL-FCST"), "forecast.register", 505, "Indeterminate", &format!("CELL-FCST committed seq {} but idempotency persist failed (replay with same key): {e}", receipt.seq), ExitCode::Indeterminate, vec![]);
        }
        self.reply_ok("forecast.register", Some(new_anchor), data, format!("registered blinded forecast {reg_id} (commitment={})", &commit_hex[..12]))
    }

    /// `fpline forecast resolve` (`BD-038`/`BD-039`): enforces principal wall & idempotency,
    /// verifies blinded commitment opening + pinned pre-resolution proof bytes + `FPLINE-REF-608`,
    /// derives `Nowcast` automatically from `target_start_unix_secs`, evaluates exact BD-039
    /// proper scores, and appends a replayable resolution record to `CELL-FCST`.
    #[cfg(feature = "m0")]
    pub(crate) fn handle_forecast_resolve(&mut self, session: &VerifiedSession, args: &BTreeMap<String, JsonValue>, idem_key: Option<&str>) -> ServiceReply {
        if let Err(e) = self.sessions.require_role(session, ServiceRoleCap::FilingWrite) { return self.reply_auth_err("forecast.resolve", &e); }
        let (scoped_key, req_digest) = match self.begin_optional_keyed_write(session, "forecast.resolve", Some("CELL-FCST"), args, idem_key, "Idempotency key already committed with a different forecast.resolve payload.", "forecast resolve") { Ok(v) => v, Err(r) => return r };
        let Some(reg_id) = args.get("registration_id").and_then(JsonValue::as_str) else { return self.reply_refusal("forecast.resolve", 201, "MissingRegistrationId", "forecast resolve requires registration_id.", ExitCode::Usage, vec![]); };
        let Some(stored) = self.forecasts.get(reg_id) else { return self.reply_refusal("forecast.resolve", 201, "ForecastNotFound", "Unknown or unauthorized forecast registration_id.", ExitCode::DomainLaw, vec![]); };
        // Record-level ownership wall (INV-SUB-32): another non-admin principal cannot resolve this forecast!
        if stored.registration.author_principal != session.principal_id
            && !session.roles.contains(&ServiceRoleCap::RepairAdmin)
        {
            return self.reply_refusal("forecast.resolve", 201, "ForecastNotFound", "Unknown or unauthorized forecast registration_id.", ExitCode::DomainLaw, vec![]);
        }
        if let Some(cd_val) = args.get("correct_disposition").filter(|v| !matches!(v, JsonValue::Null)) {
            if !stored.resolved {
                return self.reply_refusal("forecast.resolve", 201, "NotResolved", "correct_disposition requires an already-resolved forecast registration.", ExitCode::DomainLaw, vec![]);
            }
            let Some(cd_str) = cd_val.as_str().map(str::trim) else {
                return self.reply_refusal("forecast.resolve", 201, "InvalidArg", "correct_disposition must be a string (counted|nowcast|void|withheld|uncounted).", ExitCode::Usage, vec![]);
            };
            let c_reason = match optional_opt_str_arg(args, "correction_reason") {
                Ok(Some(s)) => s,
                Ok(None) => match optional_opt_str_arg(args, "void_reason") { Ok(Some(s)) => s, Ok(None) => String::new(), Err(m) => return self.reply_refusal("forecast.resolve", 201, "InvalidArg", m, ExitCode::Usage, vec![]) },
                Err(m) => return self.reply_refusal("forecast.resolve", 201, "InvalidArg", m, ExitCode::Usage, vec![]),
            };
            let parse_disp = |name: &str, reason: String| -> Option<fpline_forecast::ResolutionDisposition> {
                match name.to_ascii_lowercase().as_str() {
                    "counted" => Some(fpline_forecast::ResolutionDisposition::Counted),
                    "nowcast" => Some(fpline_forecast::ResolutionDisposition::Nowcast),
                    "void" => Some(fpline_forecast::ResolutionDisposition::Void { reason }),
                    "withheld" => Some(fpline_forecast::ResolutionDisposition::Withheld { reason }),
                    "uncounted" => Some(fpline_forecast::ResolutionDisposition::Uncounted { reason }),
                    _ => None,
                }
            };
            let Some(new_disp) = parse_disp(cd_str, c_reason) else {
                return self.reply_refusal("forecast.resolve", 201, "InvalidArg", "correct_disposition must be counted|nowcast|void|withheld|uncounted.", ExitCode::Usage, vec![]);
            };
            let Some(ev_hex) = args.get("evidence_digest").and_then(JsonValue::as_str) else {
                return self.reply_refusal("forecast.resolve", 201, "MissingEvidenceDigest", "correct_disposition requires 64-hex evidence_digest.", ExitCode::Usage, vec![]);
            };
            let Ok(ev_dig) = fpline_core::Digest::parse_hex(ev_hex.trim()) else {
                return self.reply_refusal("forecast.resolve", 201, "InvalidEvidenceDigest", "evidence_digest must be 64 lowercase hex chars.", ExitCode::Usage, vec![]);
            };
            let mut prior_disp = None;
            let mut prior_dig = None;
            for b in self.ledger.batches_for(ContextId::CellFcst) {
                for d in &b.deltas {
                    if d.subject != reg_id || !matches!(d.kind.as_str(), "forecast.resolve" | "forecast.correction") { continue; }
                    let Ok(JsonValue::Object(m)) = json::parse(&d.payload) else {
                        return self.reply_refusal_for(Some(session), Some("CELL-FCST"), "forecast.resolve", 542, "LedgerCorrupt", "corrupt forecast resolution/correction delta JSON in CELL-FCST.", ExitCode::Degraded, vec![]);
                    };
                    let (dk, rk, gk) = if d.kind == "forecast.resolve" {
                        ("disposition", "disposition_reason", "resolution_digest")
                    } else {
                        ("new_disposition", "new_disposition_reason", "correction_digest")
                    };
                    let rs = m.get(rk).and_then(JsonValue::as_str).unwrap_or("").to_owned();
                    let (Some(disp), Some(dig)) = (
                        m.get(dk).and_then(JsonValue::as_str).and_then(|s| parse_disp(s, rs)),
                        m.get(gk).and_then(JsonValue::as_str).and_then(|s| Digest::parse_hex(s).ok()),
                    ) else {
                        return self.reply_refusal_for(Some(session), Some("CELL-FCST"), "forecast.resolve", 542, "LedgerCorrupt", "corrupt forecast resolution/correction disposition or digest in CELL-FCST.", ExitCode::Degraded, vec![]);
                    };
                    prior_disp = Some(disp);
                    prior_dig = Some(dig);
                }
            }
            let (Some(pdisp), Some(pdig)) = (prior_disp, prior_dig) else {
                return self.reply_refusal_for(Some(session), Some("CELL-FCST"), "forecast.resolve", 542, "LedgerCorrupt", "prior resolution record missing in CELL-FCST.", ExitCode::Degraded, vec![]);
            };
            let prior = fpline_forecast::ForecastResolution { registration_id: reg_id.to_owned(), commitment_digest: stored.commitment.commitment_digest, disposition: pdisp, primary_score: None, secondary_log_score: None, coverage_diagnostic: None, resolution_digest: pdig };
            let corr = match fpline_forecast::ledger::correct_resolution(&prior, new_disp, ev_dig) {
                Ok(c) => c,
                Err(e) => return self.reply_refusal("forecast.resolve", e.refusal_code(), "ForecastCorrectionRefused", &e.to_string(), ExitCode::try_from(e.exit_code()).unwrap_or(ExitCode::Authorization), vec![]),
            };
            let mut cas_map = BTreeMap::from([
                ("registration_id".into(), JsonValue::string(&corr.registration_id)),
                ("prior_resolution_digest".into(), JsonValue::string(corr.prior_resolution_digest.to_hex())),
                ("new_disposition".into(), JsonValue::string(corr.new_disposition.as_str())),
                ("evidence_digest".into(), JsonValue::string(corr.evidence_digest.to_hex())),
                ("correction_digest".into(), JsonValue::string(corr.correction_digest.to_hex())),
            ]);
            if let Some(r) = corr.new_disposition.reason() { cas_map.insert("new_disposition_reason".into(), JsonValue::string(r)); }
            let cas_bytes = match json::encode(&JsonValue::Object(cas_map.clone())) { Ok(v) => v, Err(e) => return self.reply_refusal_for(Some(session), Some("CELL-FCST"), "forecast.resolve", 542, "EncodeFailed", &e.to_string(), ExitCode::Degraded, vec![]) };
            let (cas_m, _) = match self.cas.put_bytes(&cas_bytes) { Ok(v) => v, Err(e) => return self.reply_refusal_for(Some(session), Some("CELL-FCST"), "forecast.resolve", 542, "CasWriteFailed", &e.to_string(), ExitCode::Degraded, vec![]) };
            let head = self.ledger.head(ContextId::CellFcst);
            let mut out = cas_map.clone();
            out.insert("is_correction".into(), JsonValue::Bool(true));
            out.insert("already_prepared".into(), JsonValue::Bool(false));
            out.insert("cell_fcst_seq".into(), JsonValue::unsigned(head.seq + 1));
            out.insert("cas_blake3".into(), JsonValue::string(cas_m.root.to_hex()));
            let out_str = json::encode(&JsonValue::Object(out.clone())).map(|b| String::from_utf8_lossy(&b).into_owned()).unwrap_or_default();
            if let Some(ref key) = scoped_key {
                crate::daemon::insert_idem_fields(&mut cas_map, key, &req_digest, &session.principal_id, reg_id, Some(&out_str));
            }
            let db = match json::encode(&JsonValue::Object(cas_map)) { Ok(v) => v, Err(e) => return self.reply_refusal_for(Some(session), Some("CELL-FCST"), "forecast.resolve", 542, "EncodeFailed", &e.to_string(), ExitCode::Degraded, vec![]) };
            let ev = TimeEvidence::new(TimeSource::Filing, Instant::from_unix_seconds(1_751_328_000), Some(1)).expect("time evidence");
            let delta = DeltaRecord { subject: corr.registration_id.clone(), kind: "forecast.correction".into(), lane: "operator".into(), cas_root: Some(cas_m.root), refs: Vec::new(), payload: db };
            let witness = HeadWitness { context: ContextId::CellFcst, subject: "*".into(), expected_seq: head.seq, expected_digest: head.digest };
            let rec = match self.append_durable_delta(ContextId::CellFcst, "batch-fcst", delta, witness, ev) {
                Ok(r) => r,
                Err(e) => return self.reply_refusal_for(Some(session), Some("CELL-FCST"), "forecast.resolve", 542, "LedgerAppendFailed", &e.to_string(), ExitCode::Degraded, vec![]),
            };
            if let Some(sf) = self.forecasts.get_mut(reg_id) { sf.resolution_digest = Some(corr.correction_digest); }
            let _ = self.persist_forecast_vault();
            if let Some(ref key) = scoped_key {
                self.idempotency.record_committed_in_memory(StoredIdempotencyRecord { key: key.clone(), request_digest: req_digest, origin_principal: session.principal_id.clone(), status_ref: reg_id.to_owned(), outcome_json: out_str });
            }
            let new_anchor = match self.publish_current_anchor() { Ok(v) => v, Err(e) => return self.reply_refusal_for(Some(session), Some("CELL-FCST"), "forecast.resolve", 505, "Indeterminate", &format!("CELL-FCST committed correction seq {} but anchor publish failed: {e}", rec.seq), ExitCode::Indeterminate, vec![]) };
            if scoped_key.is_some() && let Err(e) = self.idempotency.persist() {
                return self.reply_refusal_for(Some(session), Some("CELL-FCST"), "forecast.resolve", 505, "Indeterminate", &format!("CELL-FCST committed correction seq {} but idempotency persist failed: {e}", rec.seq), ExitCode::Indeterminate, vec![]);
            }
            return self.reply_ok("forecast.resolve", Some(new_anchor), out, format!("corrected forecast {reg_id} -> {}", corr.new_disposition.as_str()));
        }
        if stored.resolved { return self.reply_refusal_for(Some(session), Some("CELL-FCST"), "forecast.resolve", 560, "AlreadyResolved", "Forecast registration is already resolved.", ExitCode::Conflict, vec![]); }

        let Some(receipt_ts) = args.get("receipt_unix_secs").and_then(json_u64).and_then(|v| i64::try_from(v).ok()) else { return self.reply_refusal("forecast.resolve", 201, "MissingReceiptTime", "forecast resolve requires receipt_unix_secs.", ExitCode::Usage, vec![]); };
        let Some(disclosure_ts) = args.get("disclosure_unix_secs").and_then(json_u64).and_then(|v| i64::try_from(v).ok()) else { return self.reply_refusal("forecast.resolve", 201, "MissingDisclosureTime", "forecast resolve requires disclosure_unix_secs.", ExitCode::Usage, vec![]); };
        let receipt_kind_str = match optional_str_arg(args, "receipt_kind", "rfc3161_tsa") { Ok(v) => v, Err(m) => return self.reply_refusal("forecast.resolve", 201, "InvalidArg", m, ExitCode::Usage, vec![]) };
        let late = |why: &str| {
            self.reply_refusal("forecast.resolve", 608, "LateRegistration", why, ExitCode::Authorization, vec![])
        };
        let Some(trust_hex) = args.get("trust_anchor_digest").and_then(JsonValue::as_str) else {
            return late("FPLINE-REF-608: forecast resolve requires 64-hex pinned trust_anchor_digest.");
        };
        let Ok(trust_anchor_digest) = fpline_core::Digest::parse_hex(trust_hex.trim()) else {
            return late("FPLINE-REF-608: trust_anchor_digest must be a 64-character hex digest.");
        };
        let Some(proof_hex) = args.get("proof_hex").and_then(JsonValue::as_str) else {
            return late("FPLINE-REF-608: forecast resolve requires hex-encoded pinned proof_hex bytes.");
        };
        let Ok(proof_bytes) = decode_hex_bytes(proof_hex.trim()) else {
            return late("FPLINE-REF-608: proof_hex is not valid hex.");
        };
        let Some(token_hex) = args.get("receipt_token_digest").and_then(JsonValue::as_str) else {
            return late("FPLINE-REF-608: forecast resolve requires 64-hex receipt_token_digest matching BLAKE3(proof_bytes).");
        };
        let Ok(token_digest) = fpline_core::Digest::parse_hex(token_hex.trim()) else {
            return late("FPLINE-REF-608: receipt_token_digest must be a 64-character hex digest.");
        };
        let receipt_kind = match receipt_kind_str {
            "rfc3161_tsa" => {
                let tsa_id = match optional_str_arg(args, "tsa_authority", "rfc3161.tsa.verified") { Ok(v) => v, Err(m) => return self.reply_refusal("forecast.resolve", 201, "InvalidArg", m, ExitCode::Usage, vec![]) };
                fpline_forecast::TimeReceiptKind::Rfc3161Tsa { authority_id: tsa_id.to_owned(), token_digest }
            }
            "transparency_log" => {
                let log_id = match optional_str_arg(args, "log_id", "tlog.public.v1") { Ok(v) => v, Err(m) => return self.reply_refusal("forecast.resolve", 201, "InvalidArg", m, ExitCode::Usage, vec![]) };
                let Some(checkpoint_index) = args.get("checkpoint_index").and_then(json_u64) else {
                    return late("FPLINE-REF-608: transparency_log receipt requires checkpoint_index.");
                };
                fpline_forecast::TimeReceiptKind::TransparencyLog { log_id: log_id.to_owned(), checkpoint_index, inclusion_proof_digest: token_digest }
            }
            _ => return self.reply_refusal("forecast.resolve", 201, "InvalidReceiptKind", "receipt_kind must be rfc3161_tsa|transparency_log.", ExitCode::Usage, vec![]),
        };
        let locator = match optional_str_arg(args, "disclosure_locator", "ferc:elibrary:realized") { Ok(v) => v, Err(m) => return self.reply_refusal("forecast.resolve", 201, "InvalidArg", m, ExitCode::Usage, vec![]) };
        let disc_question = match optional_str_arg(args, "question_id", &stored.registration.question_id) {
            Ok(s) => s.to_owned(),
            Err(m) => return self.reply_refusal("forecast.resolve", 201, "InvalidArg", m, ExitCode::Usage, vec![]),
        };
        let disc_respondent = match optional_str_arg(args, "respondent_id", &stored.registration.respondent_id) {
            Ok(s) => s.to_owned(),
            Err(m) => return self.reply_refusal("forecast.resolve", 201, "InvalidArg", m, ExitCode::Usage, vec![]),
        };
        let Some(obs_hex) = args.get("observation_source_digest").and_then(JsonValue::as_str) else {
            return late("FPLINE-REF-608: forecast resolve requires 64-hex observation_source_digest.");
        };
        let Ok(observation_source_digest) = fpline_core::Digest::parse_hex(obs_hex.trim()) else {
            return late("FPLINE-REF-608: observation_source_digest must be a 64-character hex digest.");
        };
        let void_reason = match optional_opt_str_arg(args, "void_reason") { Ok(v) => v, Err(m) => return self.reply_refusal("forecast.resolve", 201, "InvalidArg", m, ExitCode::Usage, vec![]) };

        let receipt = fpline_forecast::IndependentTimeReceipt {
            commitment_digest: stored.commitment.commitment_digest,
            receipt_unix_secs: receipt_ts,
            trust_anchor_digest,
            proof_bytes,
            kind: receipt_kind,
        };
        let disclosure = fpline_forecast::DisclosureEvidence {
            question_id: disc_question.clone(),
            respondent_id: disc_respondent.clone(),
            earliest_public_disclosure_unix_secs: disclosure_ts,
            disclosure_locator: locator.to_owned(),
            observation_source_digest,
        };

        let outcome = if void_reason.is_some() {
            None
        } else {
            match &stored.registration.law {
                fpline_forecast::RegisteredLaw::Gaussian { space, .. }
                | fpline_forecast::RegisteredLaw::CentralInterval { space, .. } => {
                    let Some(val_str) = args.get("outcome_value").and_then(JsonValue::as_str) else { return self.reply_refusal("forecast.resolve", 201, "MissingOutcome", "forecast resolve requires outcome_value for real-valued law.", ExitCode::Usage, vec![]); };
                    let Ok(parsed) = val_str.parse::<f64>() else { return self.reply_refusal("forecast.resolve", 201, "InvalidOutcome", "outcome_value must be a finite decimal string.", ExitCode::Usage, vec![]); };
                    let Ok(cf) = fpline_core::CanonicalF64::new(parsed) else { return self.reply_refusal("forecast.resolve", 617, "ImproperScoringRule", "outcome_value must be finite.", ExitCode::Authorization, vec![]); };
                    Some(fpline_forecast::ForecastOutcome::Real { space: space.clone(), value: cf })
                }
                fpline_forecast::RegisteredLaw::GaussianMixture { mixture, .. } => {
                    let Some(val_str) = args.get("outcome_value").and_then(JsonValue::as_str) else { return self.reply_refusal("forecast.resolve", 201, "MissingOutcome", "forecast resolve requires outcome_value for mixture law.", ExitCode::Usage, vec![]); };
                    let Ok(parsed) = val_str.parse::<f64>() else { return self.reply_refusal("forecast.resolve", 201, "InvalidOutcome", "outcome_value must be a finite decimal string.", ExitCode::Usage, vec![]); };
                    let Ok(cf) = fpline_core::CanonicalF64::new(parsed) else { return self.reply_refusal("forecast.resolve", 617, "ImproperScoringRule", "outcome_value must be finite.", ExitCode::Authorization, vec![]); };
                    Some(fpline_forecast::ForecastOutcome::Real { space: mixture.quantity_space().clone(), value: cf })
                }
                fpline_forecast::RegisteredLaw::Bernoulli { event, .. } => {
                    let occurred = match args.get("outcome_occurred") {
                        Some(JsonValue::Bool(b)) => *b,
                        None | Some(JsonValue::Null) => {
                            return self.reply_refusal("forecast.resolve", 201, "MissingOutcome", "bernoulli resolve requires outcome_occurred boolean.", ExitCode::Usage, vec![]);
                        }
                        Some(_) => {
                            return self.reply_refusal("forecast.resolve", 201, "InvalidOutcome", "outcome_occurred must be boolean.", ExitCode::Usage, vec![]);
                        }
                    };
                    Some(fpline_forecast::ForecastOutcome::Binary { event: event.clone(), occurred })
                }
            }
        };

        let strict_receipt = match optional_bool_arg(args, "strict_receipt", false) { Ok(v) => v, Err(m) => return self.reply_refusal("forecast.resolve", 201, "InvalidArg", m, ExitCode::Usage, vec![]) };
        let is_structured_proof = match &receipt.kind {
            fpline_forecast::TimeReceiptKind::Rfc3161Tsa { .. } => {
                !receipt.proof_bytes.starts_with(stored.commitment.commitment_digest.as_bytes())
                    && fpline_forecast::looks_like_der_rfc3161_token(&receipt.proof_bytes)
            }
            fpline_forecast::TimeReceiptKind::TransparencyLog { .. } => {
                receipt.proof_bytes.starts_with(b"FPLMKL01")
            }
        };
        // When a pinned cryptographic verifier is installed on the node, ALWAYS enforce
        // resolve_forecast_strict (prevents downgrading via strict_receipt=false + legacy proof).
        let (resolved, receipt_verification_mode, effective_latest_ts) = if let Some(ref sig_verifier) = self.receipt_sig_verifier {
            match fpline_forecast::resolve_forecast_strict(
                &stored.registration, &stored.commitment, stored.nonce, &receipt, &disclosure,
                outcome.as_ref(), void_reason.as_deref(), sig_verifier.as_ref(),
            ) {
                Ok((r, att)) => {
                    let mode = match &receipt.kind {
                        fpline_forecast::TimeReceiptKind::Rfc3161Tsa { .. } => "rfc3161_der_sig_verified",
                        fpline_forecast::TimeReceiptKind::TransparencyLog { .. } => "rfc6962_merkle_sig_verified",
                    };
                    (r, mode, att.latest_defensible_unix_secs)
                }
                Err(e) => {
                    let code = e.refusal_code();
                    let title = if code == 608 { "LateRegistration" } else if code == 617 { "ImproperScoringRule" } else { "ForecastResolveRefused" };
                    return self.reply_refusal("forecast.resolve", code, title, &e.to_string(), ExitCode::try_from(e.exit_code()).unwrap_or(ExitCode::Authorization), vec![]);
                }
            }
        } else {
            let (mode, latest_ts) = match &receipt.kind {
                fpline_forecast::TimeReceiptKind::Rfc3161Tsa { .. } if is_structured_proof || strict_receipt => {
                    let check = fpline_forecast::receipt_verify::split_tst_info_and_signature(&receipt.proof_bytes).and_then(|(tst, sig)| {
                        let parsed = fpline_forecast::receipt_verify::parse_rfc3161_tst_info(tst)?;
                        if parsed.hashed_message.as_slice() != stored.commitment.commitment_digest.as_bytes() { return Err(fpline_forecast::LedgerForecastError::ReceiptBindingMismatch); }
                        if parsed.gen_time_unix_secs != receipt_ts { return Err(fpline_forecast::LedgerForecastError::InvalidReceipt("receipt_unix_secs disagrees with RFC 3161 TSTInfo.genTime")); }
                        if strict_receipt && sig.is_empty() { return Err(fpline_forecast::LedgerForecastError::InvalidReceipt("strict_receipt requires non-empty RFC 3161 signature bytes")); }
                        Ok((!sig.is_empty(), parsed.latest_defensible_unix_secs))
                    });
                    match check {
                        Ok((has_sig, lts)) => (if has_sig { "rfc3161_der_structural_sig_unverified" } else { "rfc3161_der_unsigned" }, lts),
                        Err(e) => return late(&format!("FPLINE-REF-608: RFC 3161 DER structural check failed: {e}")),
                    }
                }
                fpline_forecast::TimeReceiptKind::TransparencyLog { checkpoint_index, .. } if is_structured_proof || strict_receipt => {
                    let check = fpline_forecast::receipt_verify::decode_merkle_proof_frame(&receipt.proof_bytes).and_then(|pf| {
                        if pf.leaf_index != *checkpoint_index { return Err(fpline_forecast::LedgerForecastError::ReceiptBindingMismatch); }
                        let mut leaf_payload = Vec::with_capacity(40);
                        leaf_payload.extend_from_slice(stored.commitment.commitment_digest.as_bytes());
                        leaf_payload.extend_from_slice(&receipt_ts.to_le_bytes());
                        let lh = fpline_forecast::receipt_verify::merkle_leaf_hash_blake3(&leaf_payload);
                        fpline_forecast::receipt_verify::verify_merkle_inclusion_proof(pf.leaf_index, pf.tree_size, lh, &pf.audit_path, &pf.expected_root, fpline_forecast::receipt_verify::merkle_node_hash_blake3)?;
                        if strict_receipt && pf.signature.is_empty() { return Err(fpline_forecast::LedgerForecastError::InvalidReceipt("strict_receipt requires non-empty transparency-log STH signature bytes")); }
                        Ok(!pf.signature.is_empty())
                    });
                    match check {
                        Ok(has_sig) => (if has_sig { "rfc6962_merkle_structural_sig_unverified" } else { "rfc6962_merkle_unsigned" }, receipt_ts),
                        Err(e) => return late(&format!("FPLINE-REF-608: RFC 6962 Merkle structural check failed: {e}")),
                    }
                }
                _ => ("legacy_substring_binding_only", receipt_ts),
            };
            // resolve_forecast enforces latest_defensible_unix_secs for both disclosure (608) and target_start (Nowcast).
            let r = match fpline_forecast::resolve_forecast(
                &stored.registration, &stored.commitment, stored.nonce, &receipt, &disclosure,
                outcome.as_ref(), void_reason.as_deref(),
            ) {
                Ok(r) => r,
                Err(e) => {
                    let code = e.refusal_code();
                    let title = if code == 608 { "LateRegistration" } else if code == 617 { "ImproperScoringRule" } else { "ForecastResolveRefused" };
                    return self.reply_refusal("forecast.resolve", code, title, &e.to_string(), ExitCode::try_from(e.exit_code()).unwrap_or(ExitCode::Authorization), vec![]);
                }
            };
            (r, mode, latest_ts)
        };

        let mut data = BTreeMap::new();
        data.insert("registration_id".into(), JsonValue::string(&resolved.registration_id));
        data.insert("disposition".into(), JsonValue::string(resolved.disposition.as_str()));
        if let Some(r) = resolved.disposition.reason() { data.insert("disposition_reason".into(), JsonValue::string(r)); }
        data.insert("resolution_digest".into(), JsonValue::string(resolved.resolution_digest.to_hex()));
        data.insert("receipt_verification_mode".into(), JsonValue::string(receipt_verification_mode));
        if let Some(ref s) = resolved.primary_score {
            data.insert("rule".into(), JsonValue::string(format!("{:?}", s.contract().rule())));
            data.insert("primary_loss".into(), match s.loss().finite() { Some(v) => JsonValue::string(format!("{:.12}", v.get())), None => JsonValue::string("+inf"), });
        }
        if let Some(ref s) = resolved.secondary_log_score {
            data.insert("log_loss".into(), match s.loss().finite() { Some(v) => JsonValue::string(format!("{:.12}", v.get())), None => JsonValue::string("+inf"), });
        }

        if let Some(cov) = resolved.coverage_diagnostic {
            data.insert("interval_covered".into(), JsonValue::Bool(cov.covered()));
        }

        // Persist all inputs needed to independently replay `resolution_digest` in CAS + CELL-FCST.
        let mut cas_map = data.clone();
        cas_map.insert("question_id".into(), JsonValue::string(&disc_question));
        cas_map.insert("respondent_id".into(), JsonValue::string(&disc_respondent));
        cas_map.insert("receipt_unix_secs".into(), JsonValue::unsigned(u64::try_from(receipt_ts).unwrap_or(0)),);
        cas_map.insert("effective_latest_receipt_unix_secs".into(), JsonValue::unsigned(u64::try_from(effective_latest_ts).unwrap_or(0)),);
        cas_map.insert("disclosure_unix_secs".into(), JsonValue::unsigned(u64::try_from(disclosure_ts).unwrap_or(0)),);
        cas_map.insert("trust_anchor_digest".into(), JsonValue::string(trust_anchor_digest.to_hex()));
        cas_map.insert("receipt_token_digest".into(), JsonValue::string(token_digest.to_hex()));
        cas_map.insert("proof_hex".into(), JsonValue::string(proof_hex.trim()));
        cas_map.insert("disclosure_locator".into(), JsonValue::string(locator));
        cas_map.insert("observation_source_digest".into(), JsonValue::string(observation_source_digest.to_hex()),);
        let cas_bytes = match json::encode(&JsonValue::Object(cas_map.clone())) { Ok(v) => v, Err(e) => return self.reply_refusal_for(Some(session), Some("CELL-FCST"), "forecast.resolve", 542, "EncodeFailed", &e.to_string(), ExitCode::Degraded, vec![]) };
        let (cas_manifest, _) = match self.cas.put_bytes(&cas_bytes) { Ok(v) => v, Err(e) => return self.reply_refusal_for(Some(session), Some("CELL-FCST"), "forecast.resolve", 542, "CasWriteFailed", &e.to_string(), ExitCode::Degraded, vec![]) };
        let head = self.ledger.head(ContextId::CellFcst);
        data.insert("already_prepared".into(), JsonValue::Bool(false));
        data.insert("cell_fcst_seq".into(), JsonValue::unsigned(head.seq + 1));
        data.insert("cas_blake3".into(), JsonValue::string(cas_manifest.root.to_hex()));
        let outcome_str = json::encode(&JsonValue::Object(data.clone())).map(|b| String::from_utf8_lossy(&b).into_owned()).unwrap_or_default();
        if let Some(ref key) = scoped_key {
            crate::daemon::insert_idem_fields(&mut cas_map, key, &req_digest, &session.principal_id, reg_id, Some(&outcome_str));
        }
        let delta_bytes = match json::encode(&JsonValue::Object(cas_map)) { Ok(v) => v, Err(e) => return self.reply_refusal_for(Some(session), Some("CELL-FCST"), "forecast.resolve", 542, "EncodeFailed", &e.to_string(), ExitCode::Degraded, vec![]) };
        let evidence = TimeEvidence::new(TimeSource::Filing, Instant::from_unix_seconds(1_751_328_000), Some(1)).expect("time evidence");
        let delta = DeltaRecord { subject: resolved.registration_id.clone(), kind: "forecast.resolve".into(), lane: "operator".into(), cas_root: Some(cas_manifest.root), refs: Vec::new(), payload: delta_bytes };
        let witness = HeadWitness { context: ContextId::CellFcst, subject: "*".into(), expected_seq: head.seq, expected_digest: head.digest };
        let ledger_rec = match self.append_durable_delta(ContextId::CellFcst, "batch-fcst", delta, witness, evidence) {
            Ok(r) => r,
            Err(e) => return self.reply_refusal_for(Some(session), Some("CELL-FCST"), "forecast.resolve", 542, "LedgerAppendFailed", &e.to_string(), ExitCode::Degraded, vec![]),
        };
        if let Some(entry) = self.forecasts.get_mut(reg_id) { entry.resolved = true; entry.resolution_digest = Some(resolved.resolution_digest); }
        let _ = self.persist_forecast_vault();
        if let Some(ref key) = scoped_key {
            self.idempotency.record_committed_in_memory(StoredIdempotencyRecord { key: key.clone(), request_digest: req_digest, origin_principal: session.principal_id.clone(), status_ref: reg_id.to_owned(), outcome_json: outcome_str });
        }

        let anchor_id = match self.publish_current_anchor() { Ok(v) => v, Err(e) => return self.reply_refusal_for(Some(session), Some("CELL-FCST"), "forecast.resolve", 505, "Indeterminate", &format!("CELL-FCST committed seq {} ({reg_id}) but anchor publish failed: {e}", ledger_rec.seq), ExitCode::Indeterminate, vec![]) };
        if scoped_key.is_some()
            && let Err(e) = self.idempotency.persist()
        {
            return self.reply_refusal_for(Some(session), Some("CELL-FCST"), "forecast.resolve", 505, "Indeterminate", &format!("CELL-FCST committed seq {} but idempotency persist failed (replay with same key): {e}", ledger_rec.seq), ExitCode::Indeterminate, vec![]);
        }
        self.reply_ok("forecast.resolve", Some(anchor_id), data, format!("resolved forecast {reg_id} ({})", resolved.disposition.as_str()))
    }

    /// `fpline crosswalk normalize` (`BD-072`): validates issuer identifiers (`ferc_cid`, `phmsa_opid`,
    /// `eia176_company`, `ferc_dbf_respondent`, `cer_company_name`, `cer_key_point`) and normalizes
    /// legal names through `fpline-crosswalk::normalization::NamePolicy`.
    #[cfg(feature = "m0")]
    pub(crate) fn handle_crosswalk_normalize(&self, session: &VerifiedSession, args: &BTreeMap<String, JsonValue>) -> ServiceReply {
        if let Err(e) = self.sessions.require_role(session, ServiceRoleCap::OperatorRead) { return self.reply_auth_err("crosswalk.normalize", &e); }
        let name_opt = match optional_opt_str_arg(args, "name") { Ok(v) => v, Err(m) => return self.reply_refusal("crosswalk.normalize", 201, "InvalidName", m, ExitCode::Usage, vec![]) };
        let scheme_opt = match optional_opt_str_arg(args, "scheme") { Ok(v) => v, Err(m) => return self.reply_refusal("crosswalk.normalize", 201, "InvalidScheme", m, ExitCode::Usage, vec![]) };
        let identifier_opt = match optional_opt_str_arg(args, "identifier") { Ok(v) => v, Err(m) => return self.reply_refusal("crosswalk.normalize", 201, "InvalidIdentifier", m, ExitCode::Usage, vec![]) };
        if name_opt.is_none() && identifier_opt.is_none() { return self.reply_refusal("crosswalk.normalize", 201, "MissingInput", "crosswalk normalize requires --name and/or (--scheme + --identifier).", ExitCode::Usage, vec![]); }

        let mut data = BTreeMap::new();
        if let Some(raw_name) = name_opt {
            let Ok(policy) = m0_xwalk_policy() else {
                return self.reply_refusal_for(Some(session), None, "crosswalk.normalize", 542, "PolicyError", "Invalid crosswalk suffix policy.", ExitCode::Degraded, vec![]);
            };
            match policy.normalize(&raw_name) {
                Ok(norm) => {
                    data.insert("raw_name".into(), JsonValue::string(&raw_name));
                    data.insert("normalized_name".into(), JsonValue::string(norm.as_str()));
                    data.insert("policy_digest".into(), JsonValue::string(policy.digest().to_hex()));
                    data.insert("unicode_version".into(), JsonValue::string(fpline_crosswalk::normalization::UNICODE_VERSION));
                }
                Err(e) => {
                    return self.reply_refusal("crosswalk.normalize", 201, "NormalizationRefused", &e.to_string(), ExitCode::DomainLaw, vec![]);
                }
            }
        }
        if let Some(raw_id) = identifier_opt {
            let Some(scheme_str) = scheme_opt else { return self.reply_refusal("crosswalk.normalize", 201, "MissingScheme", "--identifier requires --scheme.", ExitCode::Usage, vec![]); };
            let Some(scheme) = parse_xwalk_scheme(&scheme_str) else {
                return self.reply_refusal("crosswalk.normalize", 201, "UnknownScheme", "scheme must be ferc_cid|ferc_dbf_respondent|phmsa_opid|eia176_company|cer_company_name|cer_key_point.", ExitCode::Usage, vec![]);
            };
            match fpline_crosswalk::identity::Identifier::new(scheme, raw_id) {
                Ok(valid) => {
                    data.insert("scheme".into(), JsonValue::string(valid.scheme().as_str()));
                    data.insert("identifier".into(), JsonValue::string(valid.value()));
                    data.insert("identifier_valid".into(), JsonValue::Bool(true));
                }
                Err(e) => {
                    return self.reply_refusal("crosswalk.normalize", e.refusal_code().unwrap_or(201), "InvalidIdentifier", &e.to_string(), ExitCode::DomainLaw, vec![]);
                }
            }
        }

        let anchor = self.latest_anchor_id.clone();
        self.reply_ok("crosswalk.normalize", anchor, data, "crosswalk normalize ok".into())
    }

    /// Canonical `fpline alignment xwalk get` (`BD-072`): validates identifier and/or normalizes legal
    /// name through `fpline-crosswalk`, checks admitted `CELL-FIL` projection rows, and reports engine digests.
    #[cfg(feature = "m0")]
    pub(crate) fn handle_alignment_xwalk_get(&self, session: &VerifiedSession, args: &BTreeMap<String, JsonValue>) -> ServiceReply {
        let verb = "alignment.xwalk.get";
        if let Err(e) = self.sessions.require_role(session, ServiceRoleCap::OperatorRead) { return self.reply_auth_err(verb, &e); }
        let name_opt = match optional_opt_str_arg(args, "name") { Ok(v) => v, Err(m) => return self.reply_refusal(verb, 201, "InvalidName", m, ExitCode::Usage, vec![]) };
        let scheme_opt = match optional_opt_str_arg(args, "scheme") { Ok(v) => v, Err(m) => return self.reply_refusal(verb, 201, "InvalidScheme", m, ExitCode::Usage, vec![]) };
        let id_opt = match optional_opt_str_arg(args, "identifier") { Ok(v) => v, Err(m) => return self.reply_refusal(verb, 201, "InvalidIdentifier", m, ExitCode::Usage, vec![]) };
        let require_admitted = match optional_bool_arg(args, "require_admitted", false) { Ok(v) => v, Err(m) => return self.reply_refusal(verb, 201, "InvalidFlag", m, ExitCode::Usage, vec![]) };
        if name_opt.is_none() && id_opt.is_none() { return self.reply_refusal(verb, 201, "MissingQuery", "Provide --name and/or --scheme with --identifier.", ExitCode::Usage, vec![]); }
        if scheme_opt.is_some() && id_opt.is_none() { return self.reply_refusal(verb, 201, "MissingIdentifier", "--scheme requires --identifier.", ExitCode::Usage, vec![]); }
        if require_admitted && id_opt.is_none() { return self.reply_refusal(verb, 201, "MissingIdentifier", "--require-admitted requires --scheme and --identifier.", ExitCode::Usage, vec![]); }
        let Ok(policy) = m0_xwalk_policy() else { return self.reply_refusal(verb, 542, "PolicyError", "Invalid crosswalk suffix policy.", ExitCode::Degraded, vec![]); };
        let mut data = BTreeMap::from([
            ("name_policy_digest".into(), JsonValue::string(policy.digest().to_hex())),
            ("normalization_function_digest".into(), JsonValue::string(fpline_crosswalk::normalization::function_digest().to_hex())),
            ("matching_function_digest".into(), JsonValue::string(fpline_crosswalk::matching::function_digest().to_hex())),
            ("history_function_digest".into(), JsonValue::string(fpline_crosswalk::history::function_digest().to_hex())),
        ]);
        if let Some(raw_name) = name_opt {
            match policy.normalize(&raw_name) {
                Ok(n) => { data.insert("raw_name".into(), JsonValue::string(raw_name)); data.insert("normalized_name".into(), JsonValue::string(n.as_str())); }
                Err(e) => return self.reply_refusal(verb, 201, "NormalizationRefused", &e.to_string(), ExitCode::DomainLaw, vec![]),
            }
        }
        let mut anchor = self.latest_anchor_id.clone();
        if let Some(raw_id) = id_opt {
            let Some(scheme_str) = scheme_opt else { return self.reply_refusal(verb, 201, "MissingScheme", "--identifier requires --scheme.", ExitCode::Usage, vec![]); };
            let Some(scheme) = parse_xwalk_scheme(&scheme_str) else { return self.reply_refusal(verb, 201, "UnknownScheme", "Unsupported crosswalk identifier scheme.", ExitCode::Usage, vec![]); };
            let valid = match fpline_crosswalk::identity::Identifier::new(scheme, raw_id) {
                Ok(v) => v,
                Err(e) => return self.reply_refusal(verb, e.refusal_code().unwrap_or(201), "InvalidIdentifier", &e.to_string(), ExitCode::DomainLaw, vec![]),
            };
            let query = fpline_projection::FilingQuery { form_kind: None, company_id: Some(valid.value().to_owned()), report_year_min: None, report_year_max: None, min_amount: None, max_amount: None, allow_older_cut: false, required_cut: None };
            let mut fact_ids: std::collections::BTreeSet<String> = std::collections::BTreeSet::new();
            match self.projection.query_filing_facts(&query) {
                Ok(ans) => {
                    anchor = Some(ans.anchor.anchor_id);
                    for row in ans.value { fact_ids.insert(row.fact_id); }
                }
                Err(e) => {
                    let (code, exit) = match e.refusal_code() {
                        Some("FPLINE-REF-540") => (540, ExitCode::Degraded),
                        Some("FPLINE-REF-541") => (541, ExitCode::Degraded),
                        Some("FPLINE-REF-101") => (101, ExitCode::DomainLaw),
                        _ => (542, ExitCode::Degraded),
                    };
                    return self.reply_refusal(verb, code, "ProjectionUnavailable", &e.to_string(), exit, vec![]);
                }
            }
            let count = fact_ids.len() as u64;
            if require_admitted && count == 0 { return self.reply_refusal(verb, 201, "NoClaimInDomain", "No admitted filing facts match the requested crosswalk identifier at this cut.", ExitCode::DomainLaw, vec![]); }
            data.insert("scheme".into(), JsonValue::string(valid.scheme().as_str()));
            data.insert("identifier".into(), JsonValue::string(valid.value()));
            data.insert("match_scope".into(), JsonValue::string("projection_company_id"));
            data.insert("admitted_fact_count".into(), JsonValue::unsigned(count));
            data.insert("has_admitted_records".into(), JsonValue::Bool(count > 0));
            data.insert("truncated".into(), JsonValue::Bool(count > 64));
            data.insert("admitted_fact_ids".into(), JsonValue::Array(fact_ids.into_iter().take(64).map(JsonValue::string).collect()));
            data.insert("disposition".into(), JsonValue::string(if count > 0 { "admitted_facts_found" } else { "unmatched_in_projection" }));
            return self.reply_ok(verb, anchor, data, format!("alignment xwalk get ({count} admitted facts)"));
        }
        data.insert("disposition".into(), JsonValue::string("name_normalized_only"));
        self.reply_ok(verb, anchor, data, "alignment xwalk get (name normalized only)".into())
    }

    /// Canonical `fpline alignment xwalk explain` (`BD-072`): normalizes two names and computes exact
    /// rational token Jaccard overlap via `fpline_crosswalk::matching::jaccard` (plus optional ID equality).
    #[cfg(feature = "m0")]
    pub(crate) fn handle_alignment_xwalk_explain(&self, session: &VerifiedSession, args: &BTreeMap<String, JsonValue>) -> ServiceReply {
        let verb = "alignment.xwalk.explain";
        if let Err(e) = self.sessions.require_role(session, ServiceRoleCap::OperatorRead) { return self.reply_auth_err(verb, &e); }
        let left_raw = match optional_opt_str_arg(args, "left_name") { Ok(Some(v)) => v, _ => return self.reply_refusal(verb, 201, "MissingLeftName", "alignment xwalk explain requires --left-name.", ExitCode::Usage, vec![]) };
        let right_raw = match optional_opt_str_arg(args, "right_name") { Ok(Some(v)) => v, _ => return self.reply_refusal(verb, 201, "MissingRightName", "alignment xwalk explain requires --right-name.", ExitCode::Usage, vec![]) };
        let Ok(policy) = m0_xwalk_policy() else { return self.reply_refusal(verb, 542, "PolicyError", "Invalid crosswalk suffix policy.", ExitCode::Degraded, vec![]); };
        let left_norm = match policy.normalize(&left_raw) { Ok(v) => v, Err(e) => return self.reply_refusal(verb, 201, "NormalizationRefused", &e.to_string(), ExitCode::DomainLaw, vec![]) };
        let right_norm = match policy.normalize(&right_raw) { Ok(v) => v, Err(e) => return self.reply_refusal(verb, 201, "NormalizationRefused", &e.to_string(), ExitCode::DomainLaw, vec![]) };
        let lt: std::collections::BTreeSet<&str> = left_norm.as_str().split_ascii_whitespace().collect();
        let rt: std::collections::BTreeSet<&str> = right_norm.as_str().split_ascii_whitespace().collect();
        let score = match fpline_crosswalk::matching::jaccard(&lt, &rt) {
            Ok(v) => v,
            Err(e) => return self.reply_refusal(verb, 101, "MatchError", &e.to_string(), ExitCode::DomainLaw, vec![]),
        };
        let parse_side = |sk: &str, ik: &str| -> Result<Option<fpline_crosswalk::identity::Identifier>, ServiceReply> {
            let s = optional_opt_str_arg(args, sk).map_err(|m| self.reply_refusal(verb, 201, "InvalidScheme", m, ExitCode::Usage, vec![]))?;
            let id = optional_opt_str_arg(args, ik).map_err(|m| self.reply_refusal(verb, 201, "InvalidIdentifier", m, ExitCode::Usage, vec![]))?;
            match (s, id) {
                (None, None) => Ok(None),
                (Some(ss), Some(ii)) => {
                    let scheme = parse_xwalk_scheme(&ss).ok_or_else(|| self.reply_refusal(verb, 201, "UnknownScheme", "Unsupported crosswalk identifier scheme.", ExitCode::Usage, vec![]))?;
                    fpline_crosswalk::identity::Identifier::new(scheme, ii).map(Some).map_err(|e| self.reply_refusal(verb, e.refusal_code().unwrap_or(201), "InvalidIdentifier", &e.to_string(), ExitCode::DomainLaw, vec![]))
                }
                _ => Err(self.reply_refusal(verb, 201, "IncompleteIdentifier", "Provide both scheme and identifier when comparing IDs.", ExitCode::Usage, vec![])),
            }
        };
        let left_id = match parse_side("left_scheme", "left_id") { Ok(v) => v, Err(r) => return r };
        let right_id = match parse_side("right_scheme", "right_id") { Ok(v) => v, Err(r) => return r };
        let id_match = match (left_id, right_id) {
            (Some(l), Some(r)) => JsonValue::Bool(l == r),
            (None, None) => JsonValue::Null,
            _ => return self.reply_refusal(verb, 201, "IncompleteIdentifier", "Provide both left and right identifiers when comparing IDs.", ExitCode::Usage, vec![]),
        };
        let to_arr = |it: Vec<&&str>| JsonValue::Array(it.into_iter().map(|s| JsonValue::string(*s)).collect());
        let mut data = BTreeMap::from([
            ("left_normalized".into(), JsonValue::string(left_norm.as_str())),
            ("right_normalized".into(), JsonValue::string(right_norm.as_str())),
            ("exact_normalized_match".into(), JsonValue::Bool(left_norm == right_norm)),
            ("shared_tokens".into(), to_arr(lt.intersection(&rt).collect())),
            ("left_only_tokens".into(), to_arr(lt.difference(&rt).collect())),
            ("right_only_tokens".into(), to_arr(rt.difference(&lt).collect())),
            ("identifier_match".into(), id_match),
            ("name_policy_digest".into(), JsonValue::string(policy.digest().to_hex())),
            ("normalization_function_digest".into(), JsonValue::string(fpline_crosswalk::normalization::function_digest().to_hex())),
            ("matching_function_digest".into(), JsonValue::string(fpline_crosswalk::matching::function_digest().to_hex())),
        ]);
        match score {
            Some(r) => {
                data.insert("token_jaccard".into(), JsonValue::string(format!("{}/{}", r.numerator(), r.denominator())));
                data.insert("token_jaccard_numerator".into(), JsonValue::Number(r.numerator().to_string()));
                data.insert("token_jaccard_denominator".into(), JsonValue::Number(r.denominator().to_string()));
            }
            None => {
                data.insert("token_jaccard".into(), JsonValue::Null);
            }
        }
        let anchor = self.latest_anchor_id.clone();
        self.reply_ok(verb, anchor, data, "alignment xwalk explain ok".into())
    }

    /// Persist private forecast reveal vault (`0o600`, atomic temp+sync+rename) under
    /// `<data_dir>/ops/forecast_vault.json`, keeping raw blinding nonces strictly outside
    /// public CAS objects and `CELL-FCST` ledger deltas.
    #[cfg(feature = "m0")]
    pub(crate) fn persist_forecast_vault(&self) -> Result<(), String> {
        use std::fs::OpenOptions;
        use std::io::Write;
        use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
        use std::sync::atomic::{AtomicU64, Ordering};

        static VAULT_NONCE: AtomicU64 = AtomicU64::new(1);

        let ops_dir = self.data_dir.join("ops");
        std::fs::create_dir_all(&ops_dir).map_err(|e| format!("create ops dir: {e}"))?;
        let mut items = Vec::with_capacity(self.forecasts.len());
        for stored in self.forecasts.values() {
            let reg = &stored.registration;
            let law_obj = match &reg.law {
                fpline_forecast::RegisteredLaw::Gaussian { space, mean, std_dev } => JsonValue::Object(BTreeMap::from([("kind".into(), JsonValue::string("gaussian")), ("quantity".into(), JsonValue::string(space.quantity())), ("unit".into(), JsonValue::string(space.unit())), ("mean_bits".into(), JsonValue::string(mean.to_bits().to_string())), ("std_dev_bits".into(), JsonValue::string(std_dev.to_bits().to_string()))])),
                fpline_forecast::RegisteredLaw::CentralInterval { space, lower, upper, alpha } => JsonValue::Object(BTreeMap::from([("kind".into(), JsonValue::string("interval")), ("quantity".into(), JsonValue::string(space.quantity())), ("unit".into(), JsonValue::string(space.unit())), ("lower_bits".into(), JsonValue::string(lower.to_bits().to_string())), ("upper_bits".into(), JsonValue::string(upper.to_bits().to_string())), ("alpha_bits".into(), JsonValue::string(alpha.value().to_bits().to_string()))])),
                fpline_forecast::RegisteredLaw::Bernoulli { event, probability } => JsonValue::Object(BTreeMap::from([("kind".into(), JsonValue::string("bernoulli")), ("event".into(), JsonValue::string(event.id())), ("probability_bits".into(), JsonValue::string(probability.value().to_bits().to_string()))])),
                fpline_forecast::RegisteredLaw::GaussianMixture { mixture, declared_atoms } => {
                    let comps = mixture.components().iter().zip(mixture.weights()).map(|(c, w)| match c {
                        fpline_forecast::MixtureComponent::Atom(a) => JsonValue::Object(BTreeMap::from([("t".into(), JsonValue::string("atom")), ("v".into(), JsonValue::string(a.value().to_bits().to_string())), ("w".into(), JsonValue::string(w.value().to_bits().to_string()))])),
                        fpline_forecast::MixtureComponent::Gaussian(g) => JsonValue::Object(BTreeMap::from([("t".into(), JsonValue::string("gauss")), ("m".into(), JsonValue::string(g.mean().value().to_bits().to_string())), ("s".into(), JsonValue::string(g.standard_deviation().target().value().to_bits().to_string())), ("w".into(), JsonValue::string(w.value().to_bits().to_string()))])),
                    }).collect();
                    let atoms = declared_atoms.iter().map(|a| JsonValue::string(a.value().to_bits().to_string())).collect();
                    JsonValue::Object(BTreeMap::from([("kind".into(), JsonValue::string("mixture")), ("quantity".into(), JsonValue::string(mixture.quantity_space().quantity())), ("unit".into(), JsonValue::string(mixture.quantity_space().unit())), ("components".into(), JsonValue::Array(comps)), ("atoms".into(), JsonValue::Array(atoms))]))
                }
            };
            let source_digests: Vec<JsonValue> = reg
                .source_digests
                .iter()
                .map(|d| JsonValue::string(d.to_hex()))
                .collect();
            let mut obj = BTreeMap::from([
                ("registration_id".into(), JsonValue::string(&stored.commitment.registration_id)),
                ("question_id".into(), JsonValue::string(&reg.question_id)),
                ("respondent_id".into(), JsonValue::string(&reg.respondent_id)),
                ("anchor_id".into(), JsonValue::string(&reg.anchor_id)),
                ("author_principal".into(), JsonValue::string(&reg.author_principal)),
                ("estimand".into(), JsonValue::string(reg.estimand.as_str())),
                (
                    "target_start_unix_secs".into(),
                    JsonValue::unsigned(u64::try_from(reg.target_start_unix_secs).unwrap_or(0)),
                ),
                (
                    "disclosure_search_rule".into(),
                    JsonValue::string(&reg.disclosure_search_rule),
                ),
                ("law".into(), law_obj),
                ("source_digests".into(), JsonValue::Array(source_digests)),
                ("is_nowcast_at_issue".into(), JsonValue::Bool(reg.is_nowcast_at_issue)),
                ("nonce_hex".into(), JsonValue::string(hex_bytes(stored.nonce.as_bytes()))),
                (
                    "commitment_digest".into(),
                    JsonValue::string(stored.commitment.commitment_digest.to_hex()),
                ),
                ("registrar_principal".into(), JsonValue::string(&stored.registrar_principal)),
                ("resolved".into(), JsonValue::Bool(stored.resolved)),
            ]);
            if let Some(rd) = stored.resolution_digest {
                obj.insert("resolution_digest".into(), JsonValue::string(rd.to_hex()));
            }
            items.push(JsonValue::Object(obj));
        }
        let doc = JsonValue::Object(BTreeMap::from([("schema".into(), JsonValue::string("fpline.forecast_vault/1")), ("entries".into(), JsonValue::Array(items)),]));
        let bytes = json::encode(&doc).map_err(|e| format!("encode forecast vault: {e}"))?;
        let seq = VAULT_NONCE.fetch_add(1, Ordering::Relaxed);
        let tag = &hash(&bytes).to_hex()[..12];
        let staging = ops_dir.join(format!(
            ".forecast_vault.json.staging.{}.{seq}.{tag}.tmp",
            std::process::id()
        ));
        let final_path = ops_dir.join("forecast_vault.json");
        let mut f = OpenOptions::new()
            .create_new(true)
            .write(true)
            .mode(0o600)
            .open(&staging)
            .map_err(|e| format!("open forecast vault staging: {e}"))?;
        f.set_permissions(std::fs::Permissions::from_mode(0o600))
            .map_err(|e| format!("chmod forecast vault staging: {e}"))?;
        f.write_all(&bytes)
            .and_then(|()| f.write_all(b"\n"))
            .and_then(|()| f.sync_all())
            .map_err(|e| format!("write forecast vault staging: {e}"))?;
        drop(f);
        std::fs::rename(&staging, &final_path).map_err(|e| format!("rename forecast vault: {e}"))?;
        fpline_runtime::storage::DurableFs::flush_dir(
            &mut fpline_runtime::storage::OsDurableFs::new(),
            &ops_dir,
            fpline_runtime::storage::FlushMode::for_current_target(),
        )
        .map_err(|e| format!("sync ops dir after vault rename: {e}"))?;
        Ok(())
    }

    /// Reload private forecast reveal vault on daemon startup and reconcile resolved IDs
    /// against committed `CELL-FCST` `forecast.resolve` deltas.
    #[cfg(feature = "m0")]
    pub(crate) fn reload_forecast_vault(&mut self) -> Result<(), String> {
        let path = self.data_dir.join("ops/forecast_vault.json");
        if matches!(std::fs::symlink_metadata(&path), Err(ref e) if e.kind() == std::io::ErrorKind::NotFound) { return Ok(()); }
        let raw = fpline_runtime::storage::DurableFs::read_bytes(&fpline_runtime::storage::OsDurableFs::new(), &path)
            .map_err(|e| format!("read forecast vault: {e}"))?;
        let val = json::parse(&raw).map_err(|e| format!("parse forecast vault: {e}"))?;
        let Some(JsonValue::Array(entries)) = val.get("entries") else {
            return Err("forecast vault missing entries array".into());
        };
        let mut committed_in_ledger = std::collections::BTreeSet::new();
        let mut resolved_in_ledger: BTreeMap<String, fpline_core::Digest> = BTreeMap::new();
        for b in self.ledger.batches_for(ContextId::CellFcst) {
            for d in &b.deltas {
                if d.kind == "forecast.commit" {
                    committed_in_ledger.insert(d.subject.clone());
                } else if matches!(d.kind.as_str(), "forecast.resolve" | "forecast.correction") {
                    let key = if d.kind == "forecast.resolve" { "resolution_digest" } else { "correction_digest" };
                    let rd = json::parse(&d.payload)
                        .ok()
                        .and_then(|v| v.get(key).and_then(JsonValue::as_str).and_then(|s| fpline_core::Digest::parse_hex(s).ok()))
                        .ok_or_else(|| format!("corrupt {} delta for '{}' at CELL-FCST seq {}: missing valid {key}", d.kind, d.subject, b.seq))?;
                    resolved_in_ledger.insert(d.subject.clone(), rd);
                }
            }
        }
        let parse_bits = |obj: &JsonValue, key: &str| -> Result<fpline_core::CanonicalF64, String> {
            let s = obj
                .get(key)
                .and_then(JsonValue::as_str)
                .ok_or_else(|| format!("vault entry missing {key}"))?;
            let bits: u64 = s.parse().map_err(|_| format!("invalid u64 bits for {key}"))?;
            fpline_core::CanonicalF64::new(f64::from_bits(bits))
                .map_err(|e| format!("invalid f64 for {key}: {e}"))
        };

        for item in entries {
            let question_id = item
                .get("question_id")
                .and_then(JsonValue::as_str)
                .ok_or("vault entry missing question_id")?;
            let respondent_id = item
                .get("respondent_id")
                .and_then(JsonValue::as_str)
                .ok_or("vault entry missing respondent_id")?;
            let anchor_id = item
                .get("anchor_id")
                .and_then(JsonValue::as_str)
                .ok_or("vault entry missing anchor_id")?;
            let author_principal = item
                .get("author_principal")
                .and_then(JsonValue::as_str)
                .ok_or("vault entry missing author_principal")?;
            let estimand_str = item
                .get("estimand")
                .and_then(JsonValue::as_str)
                .ok_or("vault entry missing estimand")?;
            let estimand = fpline_forecast::ForecastEstimand::parse(estimand_str)
                .ok_or("vault entry invalid estimand")?;
            let target_start_unix_secs = item
                .get("target_start_unix_secs")
                .and_then(json_u64)
                .and_then(|v| i64::try_from(v).ok())
                .ok_or("vault entry missing target_start_unix_secs")?;
            let disclosure_rule = item
                .get("disclosure_search_rule")
                .and_then(JsonValue::as_str)
                .ok_or("vault entry missing disclosure_search_rule")?;
            let is_nowcast = matches!(item.get("is_nowcast_at_issue"), Some(JsonValue::Bool(true)));
            let law_val = item.get("law").ok_or("vault entry missing law")?;
            let law_kind = law_val
                .get("kind")
                .and_then(JsonValue::as_str)
                .ok_or("vault law missing kind")?;
            let law = match law_kind {
                "gaussian" => {
                    let qty = law_val
                        .get("quantity")
                        .and_then(JsonValue::as_str)
                        .ok_or("vault gaussian missing quantity")?;
                    let unit = law_val
                        .get("unit")
                        .and_then(JsonValue::as_str)
                        .ok_or("vault gaussian missing unit")?;
                    let space = fpline_forecast::QuantitySpace::new(qty, unit)
                        .map_err(|e| format!("vault space: {e}"))?;
                    fpline_forecast::RegisteredLaw::Gaussian {
                        space,
                        mean: parse_bits(law_val, "mean_bits")?,
                        std_dev: parse_bits(law_val, "std_dev_bits")?,
                    }
                }
                "interval" => {
                    let qty = law_val
                        .get("quantity")
                        .and_then(JsonValue::as_str)
                        .ok_or("vault interval missing quantity")?;
                    let unit = law_val
                        .get("unit")
                        .and_then(JsonValue::as_str)
                        .ok_or("vault interval missing unit")?;
                    let space = fpline_forecast::QuantitySpace::new(qty, unit)
                        .map_err(|e| format!("vault space: {e}"))?;
                    let alpha = fpline_forecast::Probability::new(parse_bits(law_val, "alpha_bits")?)
                        .map_err(|e| format!("vault alpha: {e}"))?;
                    fpline_forecast::RegisteredLaw::CentralInterval {
                        space,
                        lower: parse_bits(law_val, "lower_bits")?,
                        upper: parse_bits(law_val, "upper_bits")?,
                        alpha,
                    }
                }
                "bernoulli" => {
                    let ev = law_val.get("event").and_then(JsonValue::as_str).ok_or("vault bernoulli missing event")?;
                    let event = fpline_forecast::EventSpace::new(ev).map_err(|e| format!("vault event: {e}"))?;
                    let probability = fpline_forecast::Probability::new(parse_bits(law_val, "probability_bits")?).map_err(|e| format!("vault probability: {e}"))?;
                    fpline_forecast::RegisteredLaw::Bernoulli { event, probability }
                }
                "mixture" => {
                    let sp = fpline_forecast::QuantitySpace::new(law_val.get("quantity").and_then(JsonValue::as_str).ok_or("vault mix qty")?, law_val.get("unit").and_then(JsonValue::as_str).ok_or("vault mix unit")?).map_err(|e| format!("vault space: {e}"))?;
                    let Some(JsonValue::Array(cs)) = law_val.get("components") else { return Err("vault mix components".into()); };
                    let (mut comps, mut ws) = (Vec::with_capacity(cs.len()), Vec::with_capacity(cs.len()));
                    for c in cs {
                        ws.push(fpline_forecast::PositiveWeight::new(parse_bits(c, "w")?).map_err(|e| format!("vault w: {e}"))?);
                        match c.get("t").and_then(JsonValue::as_str) {
                            Some("atom") => comps.push(fpline_forecast::MixtureComponent::Atom(fpline_forecast::TargetValue::new(sp.clone(), parse_bits(c, "v")?))),
                            Some("gauss") => comps.push(fpline_forecast::MixtureComponent::Gaussian(fpline_forecast::Gaussian::new(fpline_forecast::TargetValue::new(sp.clone(), parse_bits(c, "m")?), fpline_forecast::TargetScale::new(fpline_forecast::TargetValue::new(sp.clone(), parse_bits(c, "s")?)).map_err(|e| format!("vault s: {e}"))?).map_err(|e| format!("vault g: {e}"))?)),
                            _ => return Err("vault mix comp kind".into()),
                        }
                    }
                    let Some(JsonValue::Array(av)) = law_val.get("atoms") else { return Err("vault atoms must be array".into()); };
                    let mut atoms = Vec::with_capacity(av.len());
                    for a in av { let b: u64 = a.as_str().ok_or("vault atom")?.parse().map_err(|_| "vault atom bits")?; atoms.push(fpline_forecast::TargetValue::new(sp.clone(), fpline_core::CanonicalF64::new(f64::from_bits(b)).map_err(|e| format!("vault a: {e}"))?)); }
                    fpline_forecast::RegisteredLaw::GaussianMixture { mixture: fpline_forecast::GaussianMixture::new(comps, ws).map_err(|e| format!("vault mix: {e}"))?, declared_atoms: atoms }
                }
                _ => return Err("vault entry unknown law kind".into()),
            };
            let mut source_digests = Vec::new();
            if let Some(JsonValue::Array(arr)) = item.get("source_digests") {
                for s in arr {
                    let hex_s = s.as_str().ok_or("vault source_digest must be string")?;
                    let d = fpline_core::Digest::parse_hex(hex_s)
                        .map_err(|e| format!("vault source_digest: {e}"))?;
                    source_digests.push(d);
                }
            }
            let reg = fpline_forecast::ForecastRegistration::freeze(
                self.sessions.active_world().clone(),
                question_id,
                respondent_id,
                anchor_id,
                author_principal,
                estimand,
                target_start_unix_secs,
                disclosure_rule,
                law,
                source_digests,
                is_nowcast,
            )
            .map_err(|e| format!("vault registration: {e}"))?;
            let nonce_hex = item
                .get("nonce_hex")
                .and_then(JsonValue::as_str)
                .ok_or("vault entry missing nonce_hex")?;
            let nonce_digest = fpline_core::Digest::parse_hex(nonce_hex)
                .map_err(|e| format!("vault nonce_hex: {e}"))?;
            let nonce = fpline_forecast::BlindingNonce::from_bytes(*nonce_digest.as_bytes())
                .map_err(|e| format!("vault nonce: {e}"))?;
            let commitment = fpline_forecast::BlindedCommitment::commit(&reg, nonce);
            let reg_id = commitment.registration_id.clone();
            if let Some(expected_id) = item.get("registration_id").and_then(JsonValue::as_str)
                && expected_id != reg_id
            {
                return Err(format!(
                    "forecast vault integrity failure: stored registration_id '{expected_id}' disagrees with blinded ID '{reg_id}'"
                ));
            }
            if let Some(expected_commit) = item.get("commitment_digest").and_then(JsonValue::as_str)
                && commitment.commitment_digest.to_hex() != expected_commit
            {
                return Err(format!(
                    "forecast vault integrity failure for {reg_id}: recomputed commitment does not match stored commitment"
                ));
            }
            // Ignore uncommitted vault drafts from a crash before CELL-FCST append;
            // committed forecasts are always present in both vault and CELL-FCST.
            if !committed_in_ledger.contains(&reg_id) { continue; }
            let resolution_digest = resolved_in_ledger.get(&reg_id).copied();
            let resolved = resolution_digest.is_some();
            let registrar_principal = match item.get("registrar_principal") {
                None => reg.author_principal.clone(),
                Some(JsonValue::String(s)) if !s.trim().is_empty() => s.clone(),
                Some(_) => return Err(format!("corrupt forecast vault entry for {reg_id}: invalid registrar_principal")),
            };
            self.forecasts.insert(
                reg_id,
                StoredForecast {
                    registration: reg,
                    registrar_principal,
                    nonce,
                    commitment,
                    resolved,
                    resolution_digest,
                },
            );
        }
        Ok(())
    }

    #[cfg(feature = "m0")]
    fn reply_reg_err(&self, verb: &str, err: fpline_filing::reg_quote::RegQuoteError) -> ServiceReply {
        let exit = match err.refusal_code() {
            201 => ExitCode::Usage,
            406 => ExitCode::Authorization,
            _ => ExitCode::DomainLaw,
        };
        let why = err.to_string();
        self.reply_refusal(verb, err.refusal_code(), err.refusal_name(), &why, exit, vec![])
    }

    #[cfg(feature = "m0")]
    pub(crate) fn handle_reg_show(&self, session: &VerifiedSession, args: &BTreeMap<String, JsonValue>) -> ServiceReply {
        use fpline_filing::reg_quote::{RegCitationCatalog, format_sha256};
        if let Err(e) = self.sessions.require_role(session, ServiceRoleCap::PublicRead) { return self.reply_auth_err("reg.show", &e); }
        let Some(cite) = args.get("cite").and_then(JsonValue::as_str).map(str::trim).filter(|s| !s.is_empty()) else { return self.reply_refusal("reg.show", 201, "MissingCite", "reg show requires <cite>.", ExitCode::Usage, vec![]); };
        let as_of = match optional_opt_str_arg(args, "as_of") {
            Ok(Some(s)) => match s.parse::<fpline_time::CivilDate>() {
                Ok(d) => Some(d),
                Err(_) => return self.reply_refusal("reg.show", 201, "InvalidDate", "reg show --as-of must be YYYY-MM-DD.", ExitCode::Usage, vec![]),
            },
            Ok(None) => None,
            Err(m) => return self.reply_refusal("reg.show", 201, "InvalidDate", m, ExitCode::Usage, vec![]),
        };
        let cat = match RegCitationCatalog::embedded() { Ok(c) => c, Err(e) => return self.reply_reg_err("reg.show", e) };
        let res = match cat.show(cite, as_of) { Ok(r) => r, Err(e) => return self.reply_reg_err("reg.show", e) };
        let paras: Vec<JsonValue> = res.paragraphs.iter().map(|p| JsonValue::Object(BTreeMap::from([
            ("paragraph".into(), JsonValue::string(&p.paragraph)),
            ("text".into(), JsonValue::string(&p.text)),
            ("text_sha256".into(), JsonValue::string(format_sha256(p.text_sha256))),
            ("raw_sha256".into(), JsonValue::string(format_sha256(p.raw_sha256))),
            ("locator_path".into(), JsonValue::string(&p.locator.element_path)),
            ("status".into(), JsonValue::string(p.status.as_str())),
        ]))).collect();
        let notices: Vec<JsonValue> = res.pending_notices.iter().map(|n| JsonValue::Object(BTreeMap::from([("citation_id".into(), JsonValue::string(&n.citation_id)), ("docket".into(), JsonValue::string(&n.docket)), ("fr_cite".into(), JsonValue::string(&n.fr_cite)), ("comments_close".into(), JsonValue::string(n.comments_close.to_string())),]))).collect();
        let data = BTreeMap::from([
            ("cite".into(), JsonValue::string(&res.cite)),
            ("edition".into(), JsonValue::string(res.edition.to_string())),
            ("as_of".into(), JsonValue::string(res.as_of.to_string())),
            ("effective_from".into(), JsonValue::string(res.effective_from.to_string())),
            ("superseded_on".into(), res.superseded_on.map(|d| JsonValue::string(d.to_string())).unwrap_or(JsonValue::Null)),
            ("heading".into(), res.heading.as_deref().map(JsonValue::string).unwrap_or(JsonValue::Null)),
            ("source_sha256".into(), JsonValue::string(format_sha256(res.source_sha256))),
            ("provenance".into(), JsonValue::string(&res.provenance)),
            ("regime_pending".into(), JsonValue::Bool(res.regime_pending)),
            ("pending_notices".into(), JsonValue::Array(notices)),
            ("paragraphs".into(), JsonValue::Array(paras)),
        ]);
        let anchor = Some(self.projection.cut().anchor_id.clone());
        self.reply_ok("reg.show", anchor, data, format!("{} @ {} ({} paragraphs, regime_pending={})", res.cite, res.edition, res.paragraphs.len(), res.regime_pending))
    }

    #[cfg(feature = "m0")]
    pub(crate) fn handle_reg_diff(&self, session: &VerifiedSession, args: &BTreeMap<String, JsonValue>) -> ServiceReply {
        use fpline_filing::reg_quote::{RegCitationCatalog, format_sha256};
        if let Err(e) = self.sessions.require_role(session, ServiceRoleCap::PublicRead) { return self.reply_auth_err("reg.diff", &e); }
        let Some(cite) = args.get("cite").and_then(JsonValue::as_str).map(str::trim).filter(|s| !s.is_empty()) else { return self.reply_refusal("reg.diff", 201, "MissingCite", "reg diff requires <cite>.", ExitCode::Usage, vec![]); };
        let parse_opt_date = |k: &str| -> Result<Option<fpline_time::CivilDate>, String> {
            match optional_opt_str_arg(args, k)? {
                Some(s) => s.parse().map(Some).map_err(|_| format!("--{k} must be YYYY-MM-DD")),
                None => Ok(None),
            }
        };
        let from_d = match parse_opt_date("from") { Ok(v) => v, Err(m) => return self.reply_refusal("reg.diff", 201, "InvalidDate", &m, ExitCode::Usage, vec![]) };
        let to_d = match parse_opt_date("to") { Ok(v) => v, Err(m) => return self.reply_refusal("reg.diff", 201, "InvalidDate", &m, ExitCode::Usage, vec![]) };
        let cat = match RegCitationCatalog::embedded() { Ok(c) => c, Err(e) => return self.reply_reg_err("reg.diff", e) };
        let res = match cat.diff(cite, from_d, to_d) { Ok(r) => r, Err(e) => return self.reply_reg_err("reg.diff", e) };
        let entries: Vec<JsonValue> = res.entries.iter().map(|e| JsonValue::Object(BTreeMap::from([
            ("ordinal".into(), JsonValue::unsigned(e.ordinal as u64)),
            ("change".into(), JsonValue::string(e.change)),
            ("from_text".into(), e.from_text.as_deref().map(JsonValue::string).unwrap_or(JsonValue::Null)),
            ("to_text".into(), e.to_text.as_deref().map(JsonValue::string).unwrap_or(JsonValue::Null)),
            ("from_raw_sha256".into(), e.from_raw_sha256.map(|h| JsonValue::string(format_sha256(h))).unwrap_or(JsonValue::Null)),
            ("to_raw_sha256".into(), e.to_raw_sha256.map(|h| JsonValue::string(format_sha256(h))).unwrap_or(JsonValue::Null)),
            ("from_text_sha256".into(), e.from_text_sha256.map(|h| JsonValue::string(format_sha256(h))).unwrap_or(JsonValue::Null)),
            ("to_text_sha256".into(), e.to_text_sha256.map(|h| JsonValue::string(format_sha256(h))).unwrap_or(JsonValue::Null)),
            ("from_locator".into(), e.from_locator.as_ref().map(|l| JsonValue::string(&l.element_path)).unwrap_or(JsonValue::Null)),
            ("to_locator".into(), e.to_locator.as_ref().map(|l| JsonValue::string(&l.element_path)).unwrap_or(JsonValue::Null)),
        ]))).collect();
        let data = BTreeMap::from([
            ("cite".into(), JsonValue::string(&res.cite)),
            ("from_edition".into(), JsonValue::string(res.from_edition.to_string())),
            ("to_edition".into(), JsonValue::string(res.to_edition.to_string())),
            ("from_source_sha256".into(), JsonValue::string(format_sha256(res.from_source_sha256))),
            ("to_source_sha256".into(), JsonValue::string(format_sha256(res.to_source_sha256))),
            ("changed_count".into(), JsonValue::unsigned(res.changed_count as u64)),
            ("entries".into(), JsonValue::Array(entries)),
        ]);
        let anchor = Some(self.projection.cut().anchor_id.clone());
        self.reply_ok("reg.diff", anchor, data, format!("{} diff {} -> {} ({} changed)", res.cite, res.from_edition, res.to_edition, res.changed_count))
    }

    #[cfg(feature = "m0")]
    pub(crate) fn handle_reg_list(&self, session: &VerifiedSession, args: &BTreeMap<String, JsonValue>) -> ServiceReply {
        use fpline_filing::reg_quote::RegCitationCatalog;
        if let Err(e) = self.sessions.require_role(session, ServiceRoleCap::PublicRead) { return self.reply_auth_err("reg.list", &e); }
        let pending_only = match optional_bool_arg(args, "pending", false) { Ok(v) => v, Err(m) => return self.reply_refusal("reg.list", 201, "InvalidFlag", m, ExitCode::Usage, vec![]) };
        let cat = match RegCitationCatalog::embedded() { Ok(c) => c, Err(e) => return self.reply_reg_err("reg.list", e) };
        let rows: Vec<JsonValue> = cat.list(pending_only).into_iter().map(|r| JsonValue::Object(BTreeMap::from([
            ("id".into(), JsonValue::string(&r.id)),
            ("cite".into(), JsonValue::string(&r.cite)),
            ("edition".into(), JsonValue::string(r.edition.to_string())),
            ("owning_row".into(), JsonValue::string(&r.owning_row)),
            ("status".into(), JsonValue::string(r.status.as_str())),
            ("regime_pending".into(), JsonValue::Bool(r.regime_pending)),
        ]))).collect();
        let n = rows.len();
        let data = BTreeMap::from([("pending_only".into(), JsonValue::Bool(pending_only)), ("count".into(), JsonValue::unsigned(n as u64)), ("citations".into(), JsonValue::Array(rows)),]);
        let anchor = Some(self.projection.cut().anchor_id.clone());
        self.reply_ok("reg.list", anchor, data, format!("{n} regulatory citation row(s)"))
    }

    #[cfg(feature = "m0")]
    pub(crate) fn handle_survey_source_list(&self, session: &VerifiedSession, args: &BTreeMap<String, JsonValue>) -> ServiceReply {
        if let Err(e) = self.sessions.require_role(session, ServiceRoleCap::PublicRead) { return self.reply_auth_err("survey.source.list", &e); }
        let tag_filter = match optional_opt_str_arg(args, "tag") { Ok(v) => v, Err(m) => return self.reply_refusal("survey.source.list", 201, "InvalidFilter", m, ExitCode::Usage, vec![]) };
        let cat = match fpline_harvest::SourceCatalog::embedded() { Ok(v) => v, Err(e) => return self.reply_refusal("survey.source.list", 542, "CatalogLoadFailed", &e.to_string(), ExitCode::Degraded, vec![]) };
        let rows: Vec<JsonValue> = cat.cards()
            .filter(|c| tag_filter.as_deref().is_none_or(|t| c.tag == t))
            .map(|c| {
                let valid = cat.terms(&c.source_key).is_some_and(|t| t.valid);
                JsonValue::Object(BTreeMap::from([
                    ("source_key".into(), JsonValue::string(&c.source_key)),
                    ("publisher".into(), JsonValue::string(&c.publisher)),
                    ("access".into(), JsonValue::string(c.access.as_str())),
                    ("access_terms".into(), JsonValue::string(&c.access_terms)),
                    ("terms_valid".into(), JsonValue::Bool(valid)),
                    ("tag".into(), JsonValue::string(&c.tag)),
                    ("last_verified".into(), JsonValue::string(c.last_verified.as_str())),
                ]))
            })
            .collect();
        let count = rows.len() as u64;
        let data = BTreeMap::from([("catalog_epoch".into(), JsonValue::unsigned(cat.pin().epoch)), ("catalog_digest".into(), JsonValue::string(cat.pin().digest.to_hex())), ("count".into(), JsonValue::unsigned(count)), ("sources".into(), JsonValue::Array(rows)),]);
        let anchor = Some(self.projection.cut().anchor_id.clone());
        self.reply_ok("survey.source.list", anchor, data, format!("{count} registered source card(s)"))
    }

    #[cfg(feature = "m0")]
    pub(crate) fn handle_survey_source_show(&self, session: &VerifiedSession, args: &BTreeMap<String, JsonValue>) -> ServiceReply {
        if let Err(e) = self.sessions.require_role(session, ServiceRoleCap::PublicRead) { return self.reply_auth_err("survey.source.show", &e); }
        let Some(key) = args.get("source_key").and_then(JsonValue::as_str).map(str::trim).filter(|s| !s.is_empty()) else { return self.reply_refusal("survey.source.show", 201, "MissingSourceKey", "survey source show requires <source_key>.", ExitCode::Usage, vec![]); };
        let cat = match fpline_harvest::SourceCatalog::embedded() { Ok(v) => v, Err(e) => return self.reply_refusal("survey.source.show", 542, "CatalogLoadFailed", &e.to_string(), ExitCode::Degraded, vec![]) };
        let Some(c) = cat.source(key) else { return self.reply_refusal("survey.source.show", 240, "NoSourceCard", &format!("no SourceCard for `{key}` in registries/sources.toml"), ExitCode::DomainLaw, vec![]); };
        let terms_valid = cat.terms(key).is_some_and(|t| t.valid);
        let data = BTreeMap::from([
            ("source_key".into(), JsonValue::string(&c.source_key)),
            ("publisher".into(), JsonValue::string(&c.publisher)),
            ("url_template".into(), JsonValue::string(&c.url_template)),
            ("content".into(), JsonValue::string(&c.content)),
            ("granularity".into(), JsonValue::string(&c.granularity)),
            ("format".into(), JsonValue::string(&c.format)),
            ("access".into(), JsonValue::string(c.access.as_str())),
            ("access_terms".into(), JsonValue::string(&c.access_terms)),
            ("terms_valid".into(), JsonValue::Bool(terms_valid)),
            ("feeds".into(), JsonValue::Array(c.feeds.iter().map(JsonValue::string).collect())),
            ("parser_ids".into(), JsonValue::Array(c.parser_ids.iter().map(JsonValue::string).collect())),
            ("tag".into(), JsonValue::string(&c.tag)),
            ("last_verified".into(), JsonValue::string(c.last_verified.as_str())),
            ("catalog_digest".into(), JsonValue::string(cat.pin().digest.to_hex())),
        ]);
        let anchor = Some(self.projection.cut().anchor_id.clone());
        self.reply_ok("survey.source.show", anchor, data, format!("source {} ({}, terms_valid={terms_valid})", c.source_key, c.access.as_str()))
    }

    #[cfg(feature = "m0")]
    pub(crate) fn handle_survey_terms_show(&self, session: &VerifiedSession, args: &BTreeMap<String, JsonValue>) -> ServiceReply {
        if let Err(e) = self.sessions.require_role(session, ServiceRoleCap::PublicRead) { return self.reply_auth_err("survey.terms.show", &e); }
        let Some(key) = args.get("source_key").and_then(JsonValue::as_str).map(str::trim).filter(|s| !s.is_empty()) else { return self.reply_refusal("survey.terms.show", 201, "MissingSourceKey", "survey terms show requires <source_key>.", ExitCode::Usage, vec![]); };
        let cat = match fpline_harvest::SourceCatalog::embedded() { Ok(v) => v, Err(e) => return self.reply_refusal("survey.terms.show", 542, "CatalogLoadFailed", &e.to_string(), ExitCode::Degraded, vec![]) };
        let (Some(t), Some(td)) = (cat.terms(key), cat.terms_digest(key)) else {
            return self.reply_refusal("survey.terms.show", 240, "NoSourceCard", &format!("no AccessTerms bound to `{key}` in registries/sources.toml"), ExitCode::DomainLaw, vec![]);
        };
        let data = BTreeMap::from([
            ("source_key".into(), JsonValue::string(key)),
            ("terms_id".into(), JsonValue::string(&t.id)),
            ("terms_digest".into(), JsonValue::string(td.to_hex())),
            ("licence_class".into(), JsonValue::string(t.licence_class.as_str())),
            ("artifact_scope".into(), JsonValue::string(&t.artifact_scope)),
            ("rights_holder".into(), JsonValue::string(&t.rights_holder)),
            ("terms_url".into(), JsonValue::string(&t.terms_url)),
            ("terms_sha256".into(), JsonValue::string(&t.terms_sha256)),
            ("licence_sha256".into(), JsonValue::string(&t.licence_sha256)),
            ("access_method".into(), JsonValue::string(t.access_method.as_str())),
            ("automated_access".into(), JsonValue::string(t.automated_access.as_str())),
            ("key_requirement".into(), JsonValue::string(t.key_requirement.as_str())),
            ("robots_agent".into(), JsonValue::string(&t.robots.agent)),
            ("robots_fetched_at".into(), JsonValue::string(t.robots.fetched_at.as_str())),
            ("robots_sha256".into(), JsonValue::string(&t.robots.sha256)),
            ("robots_disallow".into(), JsonValue::Array(t.robots.disallow.iter().map(JsonValue::string).collect())),
            ("grants_count".into(), JsonValue::unsigned(t.grants.len() as u64)),
            ("permission_refs".into(), JsonValue::Array(t.permission_refs.iter().map(JsonValue::string).collect())),
            ("owner_ruling_refs".into(), JsonValue::Array(t.owner_ruling_refs.iter().map(JsonValue::string).collect())),
            ("valid".into(), JsonValue::Bool(t.valid)),
        ]);
        let anchor = Some(self.projection.cut().anchor_id.clone());
        self.reply_ok("survey.terms.show", anchor, data, format!("terms {} for {key} (valid={}, grants={})", t.id, t.valid, t.grants.len()))
    }

    #[cfg(feature = "m0")]
    pub(crate) fn handle_survey_source_check(&self, session: &VerifiedSession, args: &BTreeMap<String, JsonValue>) -> ServiceReply {
        if let Err(e) = self.sessions.require_role(session, ServiceRoleCap::PublicRead) { return self.reply_auth_err("survey.source.check", &e); }
        let Some(key) = args.get("source_key").and_then(JsonValue::as_str).map(str::trim).filter(|s| !s.is_empty()) else { return self.reply_refusal("survey.source.check", 201, "MissingSourceKey", "survey source check requires <source_key>.", ExitCode::Usage, vec![]); };
        let mut params = BTreeMap::new();
        if let Some(JsonValue::Object(map)) = args.get("params") {
            for (k, v) in map {
                let Some(s) = v.as_str() else { return self.reply_refusal("survey.source.check", 201, "InvalidParam", "survey source check params values must be strings.", ExitCode::Usage, vec![]); };
                params.insert(k.clone(), s.to_owned());
            }
        }
        let cat = match fpline_harvest::SourceCatalog::embedded() { Ok(v) => v, Err(e) => return self.reply_refusal("survey.source.check", 542, "CatalogLoadFailed", &e.to_string(), ExitCode::Degraded, vec![]) };
        let now = Instant::from_unix_seconds(wall_clock_seconds().unwrap_or(1_796_083_200));
        match cat.dry_run_check(&session.world, key, &params, now) {
            Ok(fpline_harvest::DryRunCheckResult::Admitted { source_key, endpoint, catalog_digest, terms_digest, admission_fingerprint }) => {
                let data = BTreeMap::from([
                    ("source_key".into(), JsonValue::string(&source_key)),
                    ("endpoint".into(), JsonValue::string(&endpoint)),
                    ("admitted".into(), JsonValue::Bool(true)),
                    ("catalog_digest".into(), JsonValue::string(catalog_digest.to_hex())),
                    ("terms_digest".into(), JsonValue::string(terms_digest.to_hex())),
                    ("admission_fingerprint".into(), JsonValue::string(admission_fingerprint.to_hex())),
                ]);
                self.reply_ok("survey.source.check", Some(self.projection.cut().anchor_id.clone()), data, format!("source check {source_key}: admitted ({endpoint})"))
            }
            Ok(fpline_harvest::DryRunCheckResult::Refused { code, title, exit_code, detail, owner_ruling_refs, .. }) => {
                let exit = ExitCode::try_from(exit_code).unwrap_or(ExitCode::Authorization);
                self.reply_refusal("survey.source.check", code, &title, &detail, exit, owner_ruling_refs)
            }
            Err(e) => self.reply_refusal("survey.source.check", 542, "AdmissionCheckError", &e.to_string(), ExitCode::Degraded, vec![]),
        }
    }
}

fn parse_string_list_arg(
    args: &BTreeMap<String, JsonValue>,
    key: &str,
) -> Result<Vec<String>, String> {
    match args.get(key) {
        None | Some(JsonValue::Null) => Ok(Vec::new()),
        Some(JsonValue::String(s)) => Ok(s
            .split(',')
            .map(str::trim)
            .filter(|part| !part.is_empty())
            .map(ToOwned::to_owned)
            .collect()),
        Some(JsonValue::Array(items)) => {
            let mut out = Vec::with_capacity(items.len());
            for item in items {
                let Some(s) = item.as_str() else {
                    return Err(format!("{key} array entries must be strings"));
                };
                if !s.trim().is_empty() {
                    out.push(s.trim().to_owned());
                }
            }
            Ok(out)
        }
        Some(_) => Err(format!("{key} must be a string array or comma-separated string")),
    }
}

#[cfg(feature = "m0")]
fn parse_rational_str(s: &str) -> Result<fpline_units::Rational, String> {
    if let Some((n_str, d_str)) = s.split_once('/') {
        let n: i128 = n_str
            .trim()
            .parse()
            .map_err(|_| "invalid rational numerator".to_owned())?;
        let d: u128 = d_str
            .trim()
            .parse()
            .map_err(|_| "invalid rational denominator".to_owned())?;
        fpline_units::Rational::new(n, d).map_err(|e| e.to_string())
    } else {
        let n: i128 = s
            .trim()
            .parse()
            .map_err(|_| "invalid rational integer".to_owned())?;
        Ok(fpline_units::Rational::from_integer(n))
    }
}

#[cfg(feature = "m0")]
pub(crate) fn decode_hex_bytes(hex: &str) -> Result<Vec<u8>, &'static str> {
    let (pairs, rem) = hex.as_bytes().as_chunks::<2>();
    if pairs.is_empty() || !rem.is_empty() { return Err("hex string must be non-empty and even-length"); }
    let mut out = Vec::with_capacity(pairs.len());
    for &[h, l] in pairs {
        let hi = hex_nibble(h).ok_or("invalid hex nibble")?;
        let lo = hex_nibble(l).ok_or("invalid hex nibble")?;
        out.push((hi << 4) | lo);
    }
    Ok(out)
}

#[cfg(feature = "m0")]
const fn hex_nibble(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

struct OpenDecisionEval {
    effective_status: OpenStatus,
    closed_by: Option<String>,
    active_scopes: Vec<String>,
    expired_count: usize,
}

fn decision_time(record: &JsonValue) -> Option<i64> {
    parse_iso_timestamp_unix_secs(record.get("decided_at")?.as_str()?).ok()
}

fn evaluate_open_decisions(
    base_status: OpenStatus,
    history: &[JsonValue],
    as_of_unix: i64,
) -> OpenDecisionEval {
    let mut superseded = BTreeSet::new();
    let mut dated = BTreeMap::new();
    let visible: Vec<_> = history.iter().filter_map(|record| {
        let when = decision_time(record).filter(|when| *when <= as_of_unix)?;
        let id = record.get("odr_id")?.as_str()?;
        if let Some(prior) = record.get("supersedes").and_then(JsonValue::as_str)
            && dated.get(prior).is_some_and(|&time| time <= when)
        {
            superseded.insert(prior);
        }
        dated.insert(id, when);
        Some((id, when, record))
    }).collect();

    let mut unconditional = None;
    let mut active_scopes = Vec::new();
    let mut expired_count = 0;
    for (id, when, record) in visible {
        if let Some(expiry) = record.get("expires_at").and_then(JsonValue::as_str) {
            let Ok(expires_at) = parse_iso_timestamp_unix_secs(expiry) else { continue };
            if expires_at < as_of_unix {
                expired_count += 1;
                continue;
            }
        }
        // Expiry leaves the supersession recorded. It cannot revive the prior approval.
        if superseded.contains(id) { continue; }
        if let Some(scope) = record.get("scope").and_then(JsonValue::as_str).map(str::trim).filter(|s| !s.is_empty()) {
            if !active_scopes.iter().any(|existing| existing == scope) {
                active_scopes.push(scope.to_owned());
            }
        } else if unconditional.is_none_or(|(_, previous)| when >= previous) {
            unconditional = Some((id, when));
        }
    }
    let closed_by = unconditional.map(|(id, _)| id.to_owned());
    let effective_status = if closed_by.is_some() {
        OpenStatus::Resolved
    } else if !active_scopes.is_empty() {
        OpenStatus::Partial
    } else {
        base_status
    };
    OpenDecisionEval { effective_status, closed_by, active_scopes, expired_count }
}

#[cfg(feature = "m0")]
fn cmp_rational(a: fpline_units::Rational, b: fpline_units::Rational) -> std::cmp::Ordering {
    use std::cmp::Ordering;
    let sign = a.numerator().signum().cmp(&b.numerator().signum());
    if sign != Ordering::Equal { return sign; }
    let (mut an, mut ad) = (a.numerator().unsigned_abs(), a.denominator());
    let (mut bn, mut bd) = (b.numerator().unsigned_abs(), b.denominator());
    let mut reverse = a.numerator() < 0;
    loop {
        let order = (an / ad).cmp(&(bn / bd));
        if order != Ordering::Equal {
            return if reverse { order.reverse() } else { order };
        }
        let (ar, br) = (an % ad, bn % bd);
        if ar == 0 || br == 0 {
            let order = ar.cmp(&br);
            return if reverse { order.reverse() } else { order };
        }
        (an, ad, bn, bd) = (ad, ar, bd, br);
        reverse = !reverse;
    }
}

#[cfg(feature = "m0")]
fn parse_cal_date(s: &str) -> Option<fpline_ratebase::position_event::CalendarDate> {
    let t = s.trim();
    let mut it = t.split('-');
    let (ys, ms, ds) = (it.next()?, it.next()?, it.next()?);
    if it.next().is_some() || ys.len() != 4 || ms.len() != 2 || ds.len() != 2 || ![ys, ms, ds].iter().all(|p| p.bytes().all(|b| b.is_ascii_digit())) { return None; }
    fpline_ratebase::position_event::CalendarDate::new(ys.parse().ok()?, ms.parse().ok()?, ds.parse().ok()?)
}

#[cfg(feature = "m0")]
fn decode_position_coverage_map(m: &BTreeMap<String, JsonValue>) -> Result<fpline_ratebase::position_event::SettlementCoverageRow, &'static str> {
    let sk = m.get("system_key").and_then(JsonValue::as_str).ok_or("missing system_key")?;
    let oc = match m.get("outcome") { None | Some(JsonValue::Null) => "none_found", Some(JsonValue::String(s)) => s.as_str(), _ => return Err("outcome must be a string") };
    let sd = m.get("search_record_digest").and_then(JsonValue::as_str).and_then(|s| Digest::parse_hex(s.trim()).ok()).ok_or("invalid search_record_digest")?;
    let av = crate::daemon::parse_strict_i64_field(m, "available_at_unix_secs").filter(|&v| v < i64::MAX).ok_or("invalid available_at_unix_secs")?;
    Ok(fpline_ratebase::position_event::SettlementCoverageRow { system_key: sk.into(), outcome: oc.into(), search_record_digest: sd, available_at_unix_secs: av })
}

#[cfg(feature = "m0")]
fn decode_position_event_map(m: &BTreeMap<String, JsonValue>) -> Result<fpline_ratebase::position_event::PositionEvent, &'static str> {
    use fpline_ratebase::position_event::{EffectiveDateRoute, LegalStatusKind, PositionEvent, PositionEventKind};
    let ek = m.get("event_key").and_then(JsonValue::as_str).ok_or("missing event_key")?;
    let ver = crate::daemon::parse_strict_i64_field(m, "version").and_then(|v| u32::try_from(v).ok()).ok_or("invalid version")?;
    let sup = match m.get("supersedes") { None | Some(JsonValue::Null) => None, Some(JsonValue::String(s)) => Some(s.clone()), _ => return Err("supersedes must be a string") };
    let rid = m.get("right_id").and_then(JsonValue::as_str).ok_or("missing right_id")?;
    let sk = m.get("system_key").and_then(JsonValue::as_str).ok_or("missing system_key")?;
    let kind = match m.get("kind").and_then(JsonValue::as_str) {
        Some("oil_index_ceiling_effective") => {
            let iys = m.get("index_year_start").and_then(JsonValue::as_str).and_then(parse_cal_date).ok_or("invalid index_year_start")?;
            let route = match m.get("route_kind").and_then(JsonValue::as_str) {
                Some("order") => EffectiveDateRoute::Order { docket: m.get("route_ref").and_then(JsonValue::as_str).ok_or("missing route_ref")?.into() },
                Some("oil_notice_342_3a") => EffectiveDateRoute::OilNotice342_3a { notice_ref: m.get("route_ref").and_then(JsonValue::as_str).ok_or("missing route_ref")?.into() },
                Some("withheld") => EffectiveDateRoute::Withheld { reason: m.get("route_ref").and_then(JsonValue::as_str).ok_or("missing route_ref")?.into() },
                _ => return Err("route_kind must be order|oil_notice_342_3a|withheld"),
            };
            PositionEventKind::OilIndexCeilingEffective { index_year_start: iys, route }
        }
        Some("settlement_moratorium_end") => PositionEventKind::SettlementMoratoriumEnd { elibrary_accession: m.get("elibrary_accession").and_then(JsonValue::as_str).ok_or("missing elibrary_accession")?.into() },
        Some("settlement_comeback") => PositionEventKind::SettlementComeback { elibrary_accession: m.get("elibrary_accession").and_then(JsonValue::as_str).ok_or("missing elibrary_accession")?.into() },
        Some("contract_expiry") => PositionEventKind::ContractExpiry { source_selection_rule: m.get("source_selection_rule").and_then(JsonValue::as_str).ok_or("missing source_selection_rule")?.into() },
        _ => return Err("invalid position event kind"),
    };
    let ed = match m.get("event_date") { None | Some(JsonValue::Null) => None, Some(JsonValue::String(s)) => Some(parse_cal_date(s).ok_or("invalid event_date")?), _ => return Err("event_date must be YYYY-MM-DD or null") };
    let lfid = m.get("legal_fact_id").and_then(JsonValue::as_str).ok_or("missing legal_fact_id")?;
    let lfdig = m.get("legal_fact_digest").and_then(JsonValue::as_str).and_then(|s| Digest::parse_hex(s.trim()).ok()).ok_or("invalid legal_fact_digest")?;
    let ls = match m.get("legal_status").and_then(JsonValue::as_str) {
        Some("effective") => LegalStatusKind::Effective, Some("effective_subject_to_refund") => LegalStatusKind::EffectiveSubjectToRefund,
        Some("final") => LegalStatusKind::Final, Some("suspended") => LegalStatusKind::Suspended, Some("proposed") => LegalStatusKind::Proposed,
        Some("draft") => LegalStatusKind::Draft, Some("withdrawn") => LegalStatusKind::Withdrawn, Some("vacated") => LegalStatusKind::Vacated,
        _ => return Err("invalid legal_status"),
    };
    let av = crate::daemon::parse_strict_i64_field(m, "available_at_unix_secs").filter(|&v| v < i64::MAX).ok_or("invalid available_at_unix_secs")?;
    Ok(PositionEvent { event_id: String::new(), event_key: ek.into(), version: ver, supersedes: sup, right_id: rid.into(), system_key: sk.into(), kind, event_date: ed, legal_fact_id: lfid.into(), legal_fact_digest: lfdig, legal_status: ls, available_at_unix_secs: av, digest: Digest::from_bytes([0u8; 32]) })
}

#[cfg(feature = "m0")]
fn encode_position_event_map(e: &fpline_ratebase::position_event::PositionEvent) -> BTreeMap<String, JsonValue> {
    use fpline_ratebase::position_event::{EffectiveDateRoute, LegalStatusKind, PositionEventKind};
    let ls = match e.legal_status {
        LegalStatusKind::Effective => "effective", LegalStatusKind::EffectiveSubjectToRefund => "effective_subject_to_refund",
        LegalStatusKind::Final => "final", LegalStatusKind::Suspended => "suspended", LegalStatusKind::Proposed => "proposed",
        LegalStatusKind::Draft => "draft", LegalStatusKind::Withdrawn => "withdrawn", LegalStatusKind::Vacated => "vacated",
    };
    let mut m = BTreeMap::from([
        ("event_id".into(), JsonValue::string(&e.event_id)), ("event_key".into(), JsonValue::string(&e.event_key)),
        ("version".into(), JsonValue::unsigned(u64::from(e.version))), ("supersedes".into(), e.supersedes.as_ref().map_or(JsonValue::Null, JsonValue::string)),
        ("right_id".into(), JsonValue::string(&e.right_id)), ("system_key".into(), JsonValue::string(&e.system_key)),
        ("event_date".into(), e.event_date.map_or(JsonValue::Null, |d| JsonValue::string(d.iso()))),
        ("legal_fact_id".into(), JsonValue::string(&e.legal_fact_id)), ("legal_fact_digest".into(), JsonValue::string(e.legal_fact_digest.to_hex())),
        ("legal_status".into(), JsonValue::string(ls)), ("available_at_unix_secs".into(), JsonValue::Number(e.available_at_unix_secs.to_string())),
        ("digest".into(), JsonValue::string(e.digest.to_hex())),
    ]);
    match &e.kind {
        PositionEventKind::OilIndexCeilingEffective { index_year_start, route } => {
            m.insert("kind".into(), JsonValue::string("oil_index_ceiling_effective"));
            m.insert("index_year_start".into(), JsonValue::string(index_year_start.iso()));
            let (rk, rr) = match route { EffectiveDateRoute::Order { docket } => ("order", docket), EffectiveDateRoute::OilNotice342_3a { notice_ref } => ("oil_notice_342_3a", notice_ref), EffectiveDateRoute::Withheld { reason } => ("withheld", reason) };
            m.insert("route_kind".into(), JsonValue::string(rk)); m.insert("route_ref".into(), JsonValue::string(rr));
        }
        PositionEventKind::SettlementMoratoriumEnd { elibrary_accession } => { m.insert("kind".into(), JsonValue::string("settlement_moratorium_end")); m.insert("elibrary_accession".into(), JsonValue::string(elibrary_accession)); }
        PositionEventKind::SettlementComeback { elibrary_accession } => { m.insert("kind".into(), JsonValue::string("settlement_comeback")); m.insert("elibrary_accession".into(), JsonValue::string(elibrary_accession)); }
        PositionEventKind::ContractExpiry { source_selection_rule } => { m.insert("kind".into(), JsonValue::string("contract_expiry")); m.insert("source_selection_rule".into(), JsonValue::string(source_selection_rule)); }
    }
    m
}

#[cfg(feature = "m0")]
fn parse_nonzero_hex_pin(
    args: &BTreeMap<String, JsonValue>,
    key: &str,
) -> Result<Digest, String> {
    let Some(hex_s) = args.get(key).and_then(JsonValue::as_str) else {
        return Err(format!("missing required non-zero 64-hex pin '{key}'"));
    };
    let d = Digest::parse_hex(hex_s.trim())
        .map_err(|_| format!("'{key}' must be 64 lowercase hexadecimal characters"))?;
    if d.as_bytes() == &[0u8; 32] {
        return Err(format!("'{key}' must not be all-zero"));
    }
    Ok(d)
}

#[cfg(feature = "m0")]
fn m0_xwalk_policy() -> Result<fpline_crosswalk::normalization::NamePolicy, String> {
    let scope = fpline_claim::ScopeId::parse("xwalk.m0.corporate_suffixes").map_err(|e| e.to_string())?;
    let suffixes = ["llc", "l.l.c.", "l.p.", "lp", "inc", "corp", "corporation", "company", "co", "limited", "ltd"];
    fpline_crosswalk::normalization::NamePolicy::from_admitted(
        scope,
        hash(b"fpline.xwalk.m0.suffix-policy.v1"),
        suffixes.into_iter().map(ToOwned::to_owned),
    )
    .map_err(|e| e.to_string())
}

#[cfg(feature = "m0")]
fn parse_xwalk_scheme(s: &str) -> Option<fpline_crosswalk::identity::IdentifierScheme> {
    use fpline_crosswalk::identity::IdentifierScheme;
    match s {
        "ferc_cid" => Some(IdentifierScheme::FercCid),
        "ferc_dbf_respondent" => Some(IdentifierScheme::FercDbfRespondent),
        "phmsa_opid" => Some(IdentifierScheme::PhmsaOpid),
        "eia176_company" => Some(IdentifierScheme::Eia176Company),
        "cer_company_name" => Some(IdentifierScheme::CerCompanyName),
        "cer_key_point" => Some(IdentifierScheme::CerKeyPoint),
        _ => None,
    }
}
