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
use fpline_core::hash::sha256_bytes;
#[cfg(feature = "m0")]
use fpline_core::hash::hash;
use fpline_envelope::{
    Action, ActionBindings, ActionContext, ActionKey, ActionSpec, Envelope, ExitCode,
    IdempotencyKey, JsonValue, McpRoute, Refusal, json,
};
#[cfg(feature = "m0")]
use fpline_envelope::Disposition;
use fpline_ledger::{ContextHead, ContextId, ContextRef, DeltaRecord, HeadWitness, LedgerError};
use fpline_projection::FilingQuery;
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
use fpline_runtime::storage::DurabilityClass;
#[cfg(feature = "m0")]
use fpline_time::{Instant, TimeSource};

use crate::daemon::{
    ServiceNode, ServiceReply, decode_filing_delta, hex_bytes, json_u64, optional_bool_arg,
    optional_opt_str_arg, optional_str_arg, request_fingerprint, scoped_idem_key, wall_clock_seconds,
};
use crate::idempotency::{IdempotencyDecision, StoredIdempotencyRecord};
use crate::session::{ServiceRoleCap, VerifiedSession};

#[path = "explain_evidence.rs"]
mod explain_evidence;

#[path = "screen_diagnostics.rs"]
mod screen_diagnostics;

#[cfg(feature = "m0")]
#[path = "forecast_mixture.rs"]
mod forecast_mixture;
#[cfg(feature = "m0")]
#[path = "forecast_comparators.rs"]
mod forecast_comparators;
#[cfg(feature = "m0")]
#[path = "forecast_policy.rs"]
pub(crate) mod forecast_policy;
#[cfg(feature = "m0")]
#[path = "forecast_record.rs"]
mod forecast_record;
#[cfg(feature = "m0")]
#[path = "forecast_lifecycle.rs"]
mod forecast_lifecycle;

pub(crate) fn is_cid(id: &str) -> bool {
    id.len() == 7 && id.starts_with('C') && id.as_bytes()[1..].iter().all(u8::is_ascii_digit)
}

#[cfg(feature = "m0")]
pub(crate) struct StoredForecast {
    pub registration: fpline_forecast::ForecastRegistration,
    comparison: Option<forecast_comparators::Comparison>,
    pub registrar_principal: String,
    pub nonce: fpline_forecast::BlindingNonce,
    pub commitment: fpline_forecast::BlindedCommitment,
    /// An indeterminate append retains its private reveal without publishing the draft.
    pub committed: bool,
    pub resolved: bool,
    pub resolution_digest: Option<fpline_core::Digest>,
}

fn open_item_base_fields(row: &fpline_registry::open_queue::OpenRow, eval: &OpenDecisionEval) -> BTreeMap<String, JsonValue> {
    let sarr = |v: &[String]| JsonValue::Array(v.iter().map(JsonValue::string).collect());
    BTreeMap::from([
        ("id".into(), JsonValue::string(&row.id)), ("aliases".into(), sarr(&row.aliases)),
        ("owner".into(), JsonValue::string(row.owner.as_str())), ("owner_detail".into(), JsonValue::string(&row.owner_detail)),
        ("status".into(), JsonValue::string(row.status.as_str())), ("effective_status".into(), JsonValue::string(eval.effective_status.as_str())),
        ("closed_by".into(), eval.closed_by.as_deref().map_or(JsonValue::Null, JsonValue::string)),
        ("active_scopes".into(), sarr(&eval.active_scopes)), ("expired_decision_count".into(), JsonValue::unsigned(eval.expired_count as u64)),
        ("needed_by".into(), JsonValue::string(&row.needed_by)), ("needed_by_display".into(), JsonValue::string(&row.needed_by_display)),
        ("blocks".into(), sarr(&row.blocks)), ("blocking_milestones".into(), sarr(&row.blocking_milestones)),
        ("default".into(), JsonValue::string(&row.default)), ("question_digest".into(), JsonValue::string(row.question_digest.to_hex())),
    ])
}

#[allow(clippy::large_enum_variant)]
enum PacketPlan {
    /// Either a refusal or an already-committed, still-visible replay.
    Terminal(ServiceReply),
    Ready(Box<PacketDraft>),
}

struct PacketDraft {
    packet_bytes: Vec<u8>,
    packet_map: BTreeMap<String, JsonValue>,
    scoped_key: String,
    req_digest: String,
    evidence: fpline_time::TimeEvidence,
    witness: HeadWitness,
    screen_commit: ContextRef,
    sref: String,
    cut_id: String,
    cut_digest: String,
    cut_seq: u64,
    fact_count: usize,
    decision_hdr_meta: Option<(String, String, JsonValue)>,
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
    fn reply_explain_live<const N: usize>(
        &self, mut data: BTreeMap<String, JsonValue>, anchor: Option<String>, kind: &str,
        fields: [(&str, JsonValue); N], human: String,
    ) -> ServiceReply {
        data.insert("kind".into(), JsonValue::string(kind));
        data.insert("found_live".into(), JsonValue::Bool(true));
        for (k, v) in fields { data.insert(k.into(), v); }
        self.reply_ok("explain.id", anchor, data, human)
    }

    pub(crate) fn handle_explain_id(&self, session: &VerifiedSession, args: &BTreeMap<String, JsonValue>) -> ServiceReply {
        if let Err(e) = self.sessions.require_role(session, ServiceRoleCap::PublicRead) { return self.reply_auth_err("explain.id", &e); }
        let Some(id) = args.get("id").and_then(JsonValue::as_str) else { return self.reply_refusal("explain.id", 201, "MissingId", "explain requires --id <FPLINE-REF-nnn|anc_...|fc_...|cert_...|prefix>.", ExitCode::Usage, vec![]); };
        let id = id.trim();
        if id.is_empty() { return self.reply_refusal("explain.id", 201, "EmptyId", "explain --id must not be empty.", ExitCode::Usage, vec![]); }

        let mut data = BTreeMap::from([("id".into(), JsonValue::string(id))]);
        let latest = || self.latest_anchor_id.clone();

        // 1. Refusal codes (`FPLINE-REF-nnn`) enriched with canonical 272-code registry + tombstones.
        if let Some(num_str) = id.strip_prefix("FPLINE-REF-")
            && num_str.len() == 3 && num_str.bytes().all(|b| b.is_ascii_digit())
            && let Ok(code) = num_str.parse::<u16>()
        {
            let canon_refs = CanonicalRefusals::embedded();
            data.insert("kind".into(), JsonValue::string("refusal_code"));
            data.insert("code".into(), JsonValue::unsigned(u64::from(code)));
            if let Some(tomb) = resolve_tombstone(code) {
                data.extend([("tombstoned".into(), JsonValue::Bool(true)), ("replacement_code".into(), JsonValue::string(format!("FPLINE-REF-{:03}", tomb.replacement_code))), ("tombstone_reason".into(), JsonValue::string(tomb.reason))]);
            } else if let Some(ct) = canon_refs.tombstone(code) {
                data.extend([("tombstoned".into(), JsonValue::Bool(true)), ("replacement_code".into(), JsonValue::string(&ct.use_instead)), ("tombstone_reason".into(), JsonValue::string(&ct.retired_meanings))]);
            } else {
                data.insert("tombstoned".into(), JsonValue::Bool(false));
            }
            if let Some(row) = canon_refs.by_code(code) {
                data.extend([("name".into(), JsonValue::string(&row.name)), ("meaning".into(), JsonValue::string(&row.meaning)), ("exit".into(), JsonValue::unsigned(u64::from(row.exit))), ("exit_display".into(), JsonValue::string(&row.exit_display)), ("owner".into(), JsonValue::string(&row.owner))]);
            }
            if let Some(block) = owner_block_for(code) {
                data.extend([("family".into(), JsonValue::string(block.family)), ("owner_section".into(), JsonValue::string(block.owner_section))]);
            }
            data.insert("allowed_exits".into(), JsonValue::Array(allowed_exits_for_code(code).iter().map(|&e| JsonValue::unsigned(u64::from(e))).collect()));
            data.insert("cause_parents".into(), JsonValue::Array(CAUSE_RELATIONS.iter().filter(|r| r.child_code == code).map(|r| JsonValue::Object(BTreeMap::from([("parent_code".into(), JsonValue::string(format!("FPLINE-REF-{:03}", r.parent_code))), ("note".into(), JsonValue::string(r.note))]))).collect()));
            data.insert("equivalent_codes".into(), JsonValue::Array(equivalent_codes_for(code).into_iter().map(|c| JsonValue::string(format!("FPLINE-REF-{c:03}"))).collect()));
            return self.reply_ok_latest("explain.id", data, format!("explain {id}"));
        }

        // 1b. OPEN items (canonical IDs and registered aliases from `registries/open.toml`).
        if let Some(open_row) = self.open_registry.resolve_id(id) {
            let (max_dec_seq, served_anchor) = match self.resolve_dec_cut(args) { Ok(v) => v, Err(msg) => return self.reply_refusal_for(Some(session), None, "explain.id", 201, "UnknownAnchor", &msg, ExitCode::DomainLaw, vec![]) };
            let as_of_unix = match self.open_as_of(args) { Ok(v) => v, Err(msg) => return self.reply_refusal_for(Some(session), None, "explain.id", 201, "InvalidAsOfDate", &msg, ExitCode::Usage, vec![]) };
            let eval = evaluate_open_decisions(open_row.status, &self.committed_open_decisions_for(&open_row.id, max_dec_seq), as_of_unix);
            let sarr = |v: &[String]| JsonValue::Array(v.iter().map(JsonValue::string).collect());
            return self.reply_explain_live(data, served_anchor, "open_item", [
                ("as_of_unix_seconds", JsonValue::Number(as_of_unix.to_string())), ("id", JsonValue::string(&open_row.id)),
                ("matched_as", JsonValue::string(id)), ("aliases", sarr(&open_row.aliases)),
                ("owner", JsonValue::string(open_row.owner.as_str())), ("owner_detail", JsonValue::string(&open_row.owner_detail)),
                ("default", JsonValue::string(&open_row.default)), ("blocks", sarr(&open_row.blocks)),
                ("blocking_milestones", sarr(&open_row.blocking_milestones)), ("needed_by", JsonValue::string(&open_row.needed_by)),
                ("needed_by_display", JsonValue::string(&open_row.needed_by_display)), ("status", JsonValue::string(open_row.status.as_str())),
                ("effective_status", JsonValue::string(eval.effective_status.as_str())), ("closed_by", eval.closed_by.map_or(JsonValue::Null, JsonValue::string)),
                ("active_scopes", JsonValue::Array(eval.active_scopes.into_iter().map(JsonValue::string).collect())),
                ("expired_decision_count", JsonValue::unsigned(eval.expired_count as u64)),
                ("open_registry_digest", JsonValue::string(self.open_registry.digest().to_hex())),
            ], format!("explain {} (open_item {})", id, open_row.id));
        }

        // 1c. Owner Decision Records (`odr_`) committed to `CELL-DEC` (BD-047).
        if id.starts_with("odr_") && id.len() > 4 {
            if !session.roles.contains(&ServiceRoleCap::OperatorRead) && !session.roles.contains(&ServiceRoleCap::Owner) { return self.explain_not_found(Some(session)); }
            let (max_dec_seq, served_anchor) = match self.resolve_dec_cut(args) { Ok(v) => v, Err(msg) => return self.reply_refusal_for(Some(session), None, "explain.id", 201, "UnknownAnchor", &msg, ExitCode::DomainLaw, vec![]) };
            if let Some((seq, cas_root, record)) = self.find_committed_odr(id, max_dec_seq) {
                if let Some(root) = cas_root { data.insert("cas_blake3".into(), JsonValue::string(root.to_hex())); }
                return self.reply_explain_live(data, served_anchor, "owner_decision", [("owning_context", JsonValue::string("CELL-DEC (BD-047)")), ("cell_dec_seq", JsonValue::unsigned(seq)), ("record", record)], format!("explain {id} (owner_decision)"));
            }
            return self.explain_not_found(Some(session));
        }

        // 2. Runtime IDs (`anc_`, `pkt_`, `fc_`, `cert_`, `ff_`) under role + ownership walls (INV-SUB-32).
        if id.starts_with("anc_") && id.len() > 4 {
            let Some(anc) = self.anchor_at(id) else { return self.explain_not_found(None); };
            return self.reply_explain_live(data, latest(), "anchor", [("owning_context", JsonValue::string("CELL-ALL (FMT-ANCHOR-1)")), ("anchor_digest", JsonValue::string(anc.digest().to_hex()))], format!("explain {id} (anchor)"));
        }
        if id.starts_with("pkt_") || id.starts_with("rsc_") {
            return self.explain_screen_evidence(session, args, id);
        }
        if id.starts_with("cert_") && id.len() > 5 {
            if session.roles.contains(&ServiceRoleCap::CertRead) && let Some(cert) = self.certificates.get(id) {
                return self.reply_explain_live(data, latest(), "certificate", [("owning_context", JsonValue::string("CELL-DEC")), ("gate_id", JsonValue::string(&cert.gate_id)), ("subject", JsonValue::string(&cert.subject))], format!("explain {id} (certificate)"));
            }
            return self.explain_not_found(None);
        }
        if id.starts_with("lf_") && id.len() > 3 {
            if session.roles.contains(&ServiceRoleCap::OperatorRead) && let Some((seq, subj, root)) = self.find_witness_delta("witness.admitted_legal_fact", id) {
                if let Some(r) = root { data.insert("cas_blake3".into(), JsonValue::string(r.to_hex())); }
                return self.reply_explain_live(data, latest(), "legal_fact", [("owning_context", JsonValue::string("CELL-FIL (BD-033)")), ("cell_fil_seq", JsonValue::unsigned(seq)), ("subject", JsonValue::string(&subj))], format!("explain {id} (legal_fact)"));
            }
            return self.explain_not_found(None);
        }
        if id.starts_with("drf_") && id.len() > 4 {
            if session.roles.contains(&ServiceRoleCap::OperatorRead)
                && let Some((seq, root)) = self.ledger.batches_for(ContextId::CellDec).iter().flat_map(|b| b.deltas.iter().map(move |d| (b.seq, d))).find(|(_, d)| d.kind == "stamp.draft" && d.subject == id).map(|(s, d)| (s, d.cas_root))
            {
                if let Some(r) = root { data.insert("cas_blake3".into(), JsonValue::string(r.to_hex())); }
                return self.reply_explain_live(data, latest(), "stamp_draft", [("owning_context", JsonValue::string("CELL-DEC (BD-091)")), ("cell_dec_seq", JsonValue::unsigned(seq))], format!("explain {id} (stamp_draft)"));
            }
            return self.explain_not_found(None);
        }
        if id.starts_with("ff_") {
            let reply = self.explain_filing_evidence(session, args, id);
            if reply.exit == ExitCode::Ok || reply.exit == ExitCode::Degraded {
                return reply;
            }
            if id.len() > 3 && session.roles.contains(&ServiceRoleCap::OperatorRead)
                && let Some((seq, subj, root)) = self.find_witness_delta("witness.admitted_filing_fact", id)
            {
                if let Some(r) = root { data.insert("cas_blake3".into(), JsonValue::string(r.to_hex())); }
                return self.reply_explain_live(data, latest(), "filing_fact", [("owning_context", JsonValue::string("CELL-FIL (BD-035)")), ("cell_fil_seq", JsonValue::unsigned(seq)), ("subject", JsonValue::string(&subj))], format!("explain {id} (filing_fact)"));
            }
            return reply;
        }
        if id.starts_with("fc_") && id.len() > 3 {
            #[cfg(feature = "m0")]
            {
                let mut forecast_args = args.clone();
                forecast_args.insert("registration_id".into(), JsonValue::string(id));
                return self.forecast_read_reply(session, &forecast_args, "explain.id", false);
            }
            #[cfg(not(feature = "m0"))]
            return self.explain_not_found(None);
        }

        // 2b. Live `gtr_` gate witness records (`CELL-GATE`) and `dec_` decisions (`CELL-DEC`).
        if id.starts_with("gtr_") && id.len() > 4 {
            return match self.replay_gate_records(None).into_iter().find(|r| r.record_id == id) {
                Some(r) => self.reply_explain_live(data, latest(), "gate_record", [("owning_context", JsonValue::string("CELL-GATE (BD-097)")), ("gate_id", JsonValue::string(&r.gate_id)), ("stage", JsonValue::string(&r.stage)), ("outcome", JsonValue::string(&r.outcome_str)), ("cell_gate_seq", JsonValue::unsigned(r.seq))], format!("explain {id} (gate_record)")),
                None => self.explain_not_found(None),
            };
        }
        if id.starts_with("dec_") && id.len() > 4 {
            return match self.replay_gate_decisions(None).into_iter().find(|d| d.decision_id == id) {
                Some(d) => self.reply_explain_live(data, latest(), "gate_decision", [("owning_context", JsonValue::string("CELL-DEC (BD-310)")), ("decision", JsonValue::string(&d.decision)), ("gate_id", JsonValue::string(&d.gate_id)), ("cited_record_id", JsonValue::string(&d.cited_record_id)), ("cell_dec_seq", JsonValue::unsigned(d.seq))], format!("explain {id} (gate_decision)")),
                None => self.explain_not_found(None),
            };
        }

        // 3. Canonical registries (`gates.toml`, `questions.toml`, `obligations.toml`, `ids.toml`, BD-047 AC #3).
        if let Some(g) = CanonicalGates::embedded().show(id) {
            return self.reply_explain_live(data, latest(), "gate", [("canonical_id", JsonValue::string(&g.id)), ("owner", JsonValue::string(&g.owner)), ("milestone", JsonValue::string(&g.milestone)), ("pass_rule", JsonValue::string(&g.pass_rule))], format!("explain {id} (gate {})", g.id));
        }
        if let Some(q) = CanonicalQuestions::embedded().get(id) {
            return self.reply_explain_live(data, latest(), "question_card", [("reader", JsonValue::string(&q.reader)), ("milestone", JsonValue::string(&q.milestone)), ("status", JsonValue::string(&q.status)), ("question", JsonValue::string(&q.question))], format!("explain {id} (question_card)"));
        }
        if let Some(ob_kind) = ObligationKind::parse(id) && let Ok(bundle) = crate::question_verbs::verify_embedded_automata() && let Some(row) = bundle.catalog.get(ob_kind) {
            return self.reply_explain_live(data, latest(), "obligation", [("name", JsonValue::string(&row.name)), ("automaton", JsonValue::string(&row.automaton)), ("clock", JsonValue::string(&row.clock)), ("refusal_code", JsonValue::unsigned(u64::from(row.refusal_code))), ("d_plus_3_applicable", JsonValue::Bool(row.d_plus_3_applicable))], format!("explain {id} (obligation)"));
        }
        let canon_ids = CanonicalIds::embedded();
        if let Some(c) = canon_ids.crates().iter().find(|c| c.name == id) {
            return self.reply_explain_live(data, latest(), "crate", [("layer", JsonValue::string(&c.layer)), ("subsystem", JsonValue::string(&c.subsystem)), ("milestone", JsonValue::string(&c.milestone)), ("status", JsonValue::string(&c.status))], format!("explain {id} (crate)"));
        }
        if let Some(syn) = canon_ids.retired_synonyms().iter().find(|s| s.retired == id) {
            return self.reply_explain_live(data, latest(), "retired_crate_synonym", [("retired", JsonValue::string(&syn.retired)), ("canonical", JsonValue::string(&syn.canonical))], format!("explain {id} -> {}", syn.canonical));
        }
        if let Some(pref) = canon_ids.prefixes().iter().find(|p| p.prefix == id) {
            return self.reply_explain_live(data, latest(), "id_prefix", [("prefix", JsonValue::string(&pref.prefix)), ("owner", JsonValue::string(&pref.owner))], format!("explain {id} (prefix)"));
        }

        self.reply_refusal("explain.id", 201, "UnknownIdPrefix", "Unrecognized identifier; expected FPLINE-REF-nnn, OPEN-*, GATE-*/INT-*/KA-*, Q-*, OB-*, crate/prefix in ids.toml, or runtime ID (odr_, anc_, rsc_, pkt_, fc_, cert_, ff_, lf_, drf_, gtr_, dec_).", ExitCode::DomainLaw, vec![])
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
            if status_filter.is_some_and(|wanted| eval.effective_status != wanted) { continue; }
            rows.push(JsonValue::Object(open_item_base_fields(row, &eval)));
        }
        let count = rows.len() as u64;
        let data = BTreeMap::from([
            ("open_registry_digest".into(), JsonValue::string(self.open_registry.digest().to_hex())),
            ("open_authored_digest".into(), JsonValue::string(self.open_registry.authored_digest().to_hex())),
            ("count".into(), JsonValue::unsigned(count)), ("as_of_unix_seconds".into(), JsonValue::Number(as_of_unix.to_string())),
            ("rows".into(), JsonValue::Array(rows)),
        ]);
        self.reply_ok("open.list", served_anchor, data, format!("open list returned {count} item(s)"))
    }

    /// `fpline open show <id>` (`BD-047`): resolves canonical ID or alias and returns
    /// full metadata plus append-only `CELL-DEC` `odr_` decision history pinned to `--as-of`.
    pub(crate) fn handle_open_show(&self, session: &VerifiedSession, args: &BTreeMap<String, JsonValue>) -> ServiceReply {
        if let Err(e) = self.sessions.require_role(session, ServiceRoleCap::PublicRead) { return self.reply_auth_err("open.show", &e); }
        let raw_id = args.get("open_id").or_else(|| args.get("id")).and_then(JsonValue::as_str).map(str::trim).unwrap_or("");
        if raw_id.is_empty() { return self.reply_refusal_for(Some(session), None, "open.show", 201, "MissingOpenId", "open show requires <OPEN-id|alias>.", ExitCode::Usage, vec![]); }
        let Some(row) = self.open_registry.resolve_id(raw_id) else { return self.reply_refusal_for(Some(session), None, "open.show", 201, "UnknownOpenId", "Requested OPEN identifier or alias does not exist in registries/open.toml.", ExitCode::DomainLaw, vec![]); };
        let (max_dec_seq, served_anchor) = match self.resolve_dec_cut(args) { Ok(v) => v, Err(msg) => return self.reply_refusal_for(Some(session), None, "open.show", 201, "UnknownAnchor", &msg, ExitCode::DomainLaw, vec![]) };
        let as_of_unix = match self.open_as_of(args) { Ok(v) => v, Err(msg) => return self.reply_refusal_for(Some(session), None, "open.show", 201, "InvalidAsOfDate", &msg, ExitCode::Usage, vec![]) };
        let mut history = self.committed_open_decisions_for(&row.id, max_dec_seq);
        history.retain(|record| decision_time(record).is_some_and(|time| time <= as_of_unix));
        let eval = evaluate_open_decisions(row.status, &history, as_of_unix);
        let sarr = |v: &[String]| JsonValue::Array(v.iter().map(JsonValue::string).collect());
        let can_view_history = session.roles.contains(&ServiceRoleCap::OperatorRead) || session.roles.contains(&ServiceRoleCap::Owner);
        let mut data = open_item_base_fields(row, &eval);
        data.extend([
            ("matched_as".into(), JsonValue::string(raw_id)), ("as_of_unix_seconds".into(), JsonValue::Number(as_of_unix.to_string())),
            ("question".into(), JsonValue::string(&row.question)), ("decided_by".into(), JsonValue::string(&row.decided_by)),
            ("options".into(), sarr(&row.options)), ("evidence_links".into(), sarr(&row.evidence_links)),
            ("open_registry_digest".into(), JsonValue::string(self.open_registry.digest().to_hex())),
            ("decision_count".into(), JsonValue::unsigned(history.len() as u64)),
            ("history_redacted".into(), JsonValue::Bool(!can_view_history)),
            ("decision_history".into(), JsonValue::Array(if can_view_history { history } else { Vec::new() })),
        ]);
        let mut human = format!("open {} ({})", row.id, eval.effective_status.as_str());
        if row.id == "OPEN-010" {
            // The packet reads the installed catalogue. The decision history
            // above is still cut- and role-filtered, and cannot grant access.
            let Some((packet, summary)) = crate::ebb_posture::decision_packet(row) else {
                return self.reply_refusal("open.show", 542, "IncompleteEbbCatalogue",
                    "The installed archive source cards and terms could not be matched.", ExitCode::Degraded, vec![]);
            };
            data.insert("ebb_decision_packet".into(), packet);
            human.push('\n');
            human.push_str(&summary);
        }
        self.reply_ok("open.show", served_anchor, data, human)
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

        // Reuse shared strict keyed-write admission guard (`FMT-ENV-1` key, world, family `odr`, replay/560).
        let (_canonical_key, scoped_key, req_digest) = match self.begin_keyed_write(session, Some("CELL-DEC"), "open.resolve", "odr", "status_ref", args, idem_key) {
            Ok(v) => v,
            Err(reply) => return reply,
        };

        let raw_id = args.get("open_id").or_else(|| args.get("id")).and_then(JsonValue::as_str).map(str::trim).unwrap_or("");
        let Some(open_row) = self.open_registry.resolve_id(raw_id).cloned() else {
            return self.open_resolve_err(session, 201, "UnknownOpenId", "Cannot resolve unknown OPEN identifier or alias.", ExitCode::DomainLaw);
        };
        let Some(decision) = args.get("decision").and_then(JsonValue::as_str).map(str::trim).filter(|s| !s.is_empty()) else {
            return self.open_resolve_err(session, 201, "MissingDecision", "open resolve requires non-empty --decision text.", ExitCode::Usage);
        };
        let evidence_time = match self.record_time_for_write(session, ContextId::CellDec, "open.resolve") {
            Ok(evidence) => evidence,
            Err(reply) => return *reply,
        };
        let decided_at = match args.get("decided_at") {
            None | Some(JsonValue::Null) => {
                match evidence_time.observed_at().to_utc() {
                    Ok(utc) => format!("{}T{}Z", utc.date(), utc.time()),
                    Err(e) => return self.open_resolve_err(session, 542, "ClockUnavailable", &e.to_string(), ExitCode::Degraded),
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

        let opt_j = |o: &Option<String>| o.as_deref().map_or(JsonValue::Null, JsonValue::string);
        let s_arr = |v: &[String]| JsonValue::Array(v.iter().map(JsonValue::string).collect());
        let payload_map = BTreeMap::from([
            ("schema".into(), JsonValue::string("fpline.odr/1")), ("odr_id".into(), JsonValue::string(&odr.odr_id)),
            ("open_id".into(), JsonValue::string(&odr.open_id)), ("question_digest".into(), JsonValue::string(odr.question_digest.to_hex())),
            ("decision".into(), JsonValue::string(&odr.decision)), ("decider_role".into(), JsonValue::string(&odr.decider_role)),
            ("decider_principal".into(), JsonValue::string(&session.principal_id)), ("decided_at".into(), JsonValue::string(&odr.decided_at)),
            ("evidence".into(), JsonValue::Array(odr.evidence.iter().map(|d| JsonValue::string(d.to_hex())).collect())),
            ("supersedes".into(), opt_j(&odr.supersedes)), ("affected_sections".into(), s_arr(&odr.affected_sections)),
            ("gates_rerun".into(), s_arr(&odr.gates_rerun)), ("cell_gate_seq_at_decision".into(), JsonValue::unsigned(self.ledger.head(ContextId::CellGate).seq)),
            ("adr".into(), opt_j(&odr.adr)), ("scope".into(), opt_j(&odr.scope)), ("expires_at".into(), opt_j(&odr.expires_at)),
            ("open_registry_digest".into(), JsonValue::string(self.open_registry.digest().to_hex())),
        ]);
        let mut data = BTreeMap::from([
            ("already_prepared".into(), JsonValue::Bool(false)), ("odr_id".into(), JsonValue::string(&odr.odr_id)),
            ("open_id".into(), JsonValue::string(&odr.open_id)), ("question_digest".into(), JsonValue::string(odr.question_digest.to_hex())),
            ("decider_role".into(), JsonValue::string(&odr.decider_role)), ("decided_at".into(), JsonValue::string(&odr.decided_at)),
            ("scope".into(), opt_j(&odr.scope)), ("expires_at".into(), opt_j(&odr.expires_at)), ("gates_rerun".into(), s_arr(&odr.gates_rerun)),
        ]);
        let mut payload_map = payload_map;
        let cas_bytes = match json::encode(&JsonValue::Object(payload_map.clone())) {
            Ok(b) => b,
            Err(e) => return self.reply_refusal_for(Some(session), Some("CELL-DEC"), "open.resolve", 542, "EncodeFailed", &e.to_string(), ExitCode::Degraded, vec![]),
        };
        let (cas_manifest, _) = match self.cas.put_bytes(&cas_bytes) {
            Ok(m) => m,
            Err(e) => return self.reply_refusal_for(Some(session), Some("CELL-DEC"), "open.resolve", 542, "CasWriteFailed", &e.to_string(), ExitCode::Degraded, vec![]),
        };
        let head = self.ledger.head(ContextId::CellDec);
        data.insert("cell_dec_seq".into(), JsonValue::unsigned(head.seq + 1));
        data.insert("cas_blake3".into(), JsonValue::string(cas_manifest.root.to_hex()));
        let outcome_json = json::encode(&JsonValue::Object(data.clone()))
            .map(|b| String::from_utf8_lossy(&b).into_owned())
            .unwrap_or_default();
        crate::daemon::insert_idem_fields(&mut payload_map, &scoped_key, &req_digest, &session.principal_id, &odr.odr_id, Some(&outcome_json));
        let delta_bytes = match json::encode(&JsonValue::Object(payload_map)) {
            Ok(b) => b,
            Err(e) => return self.reply_refusal_for(Some(session), Some("CELL-DEC"), "open.resolve", 542, "EncodeFailed", &e.to_string(), ExitCode::Degraded, vec![]),
        };
        let delta = DeltaRecord {
            subject: odr.odr_id.clone(),
            kind: "open.decision".into(),
            lane: "operator".into(),
            cas_root: Some(cas_manifest.root),
            refs: Vec::new(),
            payload: delta_bytes,
        };
        let witness = HeadWitness {
            context: ContextId::CellDec,
            subject: "*".into(),
            expected_seq: head.seq,
            expected_digest: head.digest,
        };
        let dec_writer = self.ledger.writer_owner(ContextId::CellDec).unwrap_or("fplined-CELL-DEC").to_owned();
        let receipt = match self.ledger.append_batch(
            ContextId::CellDec,
            format!("batch-dec-{}", head.seq + 1),
            &dec_writer,
            "m0-dev",
            self.stack_lock_digest,
            DurabilityClass::Durable,
            vec![delta],
            vec![witness],
            Some(evidence_time),
        ) {
            Ok(r) => r,
            Err(e) => return self.reply_ledger_error(session, ContextId::CellDec, "open.resolve", e),
        };
        let _ = self.supervisor.record_verified_commit(ContextId::CellDec.as_str(), receipt.seq);
        self.idempotency.record_committed_in_memory(StoredIdempotencyRecord {
            key: scoped_key,
            request_digest: req_digest,
            origin_principal: session.principal_id.clone(),
            status_ref: odr.odr_id.clone(),
            outcome_json,
        });
        let new_anchor = match self.publish_current_anchor_with_evidence(evidence_time) {
            Ok(a) => a,
            Err(e) => {
                return self.reply_refusal_for(
                    Some(session), Some("CELL-DEC"), "open.resolve", 505, "Indeterminate",
                    &format!("CELL-DEC committed seq {} ({}) but anchor publish failed: {e}", receipt.seq, odr.odr_id),
                    ExitCode::Indeterminate, vec![],
                );
            }
        };
        if let Err(e) = self.idempotency.persist() {
            return self.reply_refusal_for(
                Some(session), Some("CELL-DEC"), "open.resolve", 505, "Indeterminate",
                &format!("CELL-DEC committed seq {} ({}) but idempotency persist failed (replay with same key): {e}", receipt.seq, odr.odr_id),
                ExitCode::Indeterminate, vec![],
            );
        }
        self.reply_ok("open.resolve", Some(new_anchor), data, format!("recorded {} for {} at CELL-DEC seq {}", odr.odr_id, odr.open_id, receipt.seq))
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
        if fact_id.is_empty() {
            return self.reply_refusal_for(Some(session), Some("CELL-FIL"), "filing.get", 201, "MissingFactId", "filing get requires <fact_id>.", ExitCode::Usage, vec![]);
        }
        #[cfg(feature = "m0")]
        if crate::filing_access::is_extracted_fact_id(fact_id) {
            return self.handle_extracted_filing_get(session, args, fact_id);
        }
        let explicit_cut = args.get("as_of").is_some_and(|value| value != &JsonValue::Null);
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

        // Resolve readiness once. An explicitly allowed fallback is the ready
        // cut, never the requested newer cut with old projection data attached.
        let cut = match self.filing_read_cut(session, "filing.get", args, allow_older_cut) {
            Ok(cut) => cut,
            Err(reply) => return *reply,
        };
        let at_cut = |reply| self.filing_reply_at_cut(reply, &cut);
        let ans = match self.projection.query_filing_facts(&FilingQuery::default()) {
            Ok(answer) => answer,
            Err(error) => return at_cut(self.filing_projection_error(session, "filing.get", &error)),
        };
        let cap = cut.context_heads.get(ContextId::CellFil.as_str()).copied().unwrap_or(0);
        let mut revisions = BTreeMap::new();
        let mut verified_seq = 0_u64;
        for batch in self.ledger.batches_for(ContextId::CellFil).iter()
            .take_while(|batch| batch.seq <= cap)
        {
            if verified_seq.checked_add(1) != Some(batch.seq) {
                return at_cut(self.filing_projection_error(session, "filing.get",
                    &fpline_projection::ProjectionError::CutIntegrityViolation {
                        detail: "filing authority prefix is not contiguous".into(),
                    },
                ));
            }
            let checked = match self.project_filing_batch(batch) {
                Ok(batch) => batch,
                Err(error) => return at_cut(self.filing_projection_error(session, "filing.get", &error)),
            };
            verified_seq = batch.seq;
            for event in checked.events {
                if let fpline_projection::ProjectionEvent::UpsertFilingFact(row) = event
                    && row.fact_id == fact_id
                {
                    revisions.insert(batch.seq, row);
                }
            }
        }
        if verified_seq != cap {
            return at_cut(self.filing_projection_error(session, "filing.get",
                &fpline_projection::ProjectionError::CutIntegrityViolation {
                    detail: "filing authority prefix does not reach the served cut".into(),
                },
            ));
        }
        if vintage_seq.is_none() && !latest_at_cut && revisions.len() > 1 {
            let vintages: Vec<_> = revisions.keys().take(12).copied().collect();
            let choices = vintages.iter().map(u64::to_string).collect::<Vec<_>>().join(", ");
            let suffix = if revisions.len() > 12 { ", …" } else { "" };
            return at_cut(self.reply_vintage_required(
                session, fact_id, Some(cut.anchor_id.clone()), vintages,
                format!("vintage_required: use --vintage latest-at-cut or an explicit CELL-FIL sequence: {choices}{suffix}."),
            ));
        }
        if vintage_seq.is_some_and(|wanted| wanted > cap) {
            return at_cut(self.reply_refusal_for(
                Some(session), Some("CELL-FIL"), "filing.get", 208, "AvailabilityLookahead",
                "The requested CELL-FIL sequence is later than the served cut.", ExitCode::DomainLaw, vec![],
            ));
        }

        let (row, served_from) = if explicit_cut || vintage_seq.is_some() {
            let matched = match vintage_seq {
                Some(wanted) => revisions.remove(&wanted),
                None => revisions.pop_last().map(|(_, row)| row),
            };
            let Some(historical) = matched else {
                return at_cut(self.reply_refusal_for(
                    Some(session), Some("CELL-FIL"), "filing.get", 201, "FactNotFound",
                    "Requested filing fact_id was not found at the served cut / vintage.",
                    ExitCode::DomainLaw, vec![],
                ));
            };
            (historical, "ledger_cut")
        } else {
            let Some(live) = ans.value.into_iter().find(|row| row.fact_id == fact_id) else {
                if !revisions.is_empty() {
                    return at_cut(self.filing_projection_error(session, "filing.get",
                        &fpline_projection::ProjectionError::CutIntegrityViolation {
                            detail: "projected filing is missing its verified authority revision".into(),
                        },
                    ));
                }
                return at_cut(self.reply_refusal_for(
                    Some(session), Some("CELL-FIL"), "filing.get", 201, "FactNotFound",
                    "Requested filing fact_id was not found at the served cut.",
                    ExitCode::DomainLaw, vec![],
                ));
            };
            if revisions.last_key_value().map(|(_, row)| row) != Some(&live) {
                return at_cut(self.filing_projection_error(session, "filing.get",
                    &fpline_projection::ProjectionError::CutIntegrityViolation {
                        detail: "projected filing differs from its verified authority revision".into(),
                    },
                ));
            }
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
        if explicit_cut {
            let anchor = self.anchor_at(&cut.anchor_id).expect("validated served filing anchor");
            data.insert("cut_anchor_digest".into(), JsonValue::string(anchor.digest().to_hex()));
        } else {
            data.insert("projection_digest".into(), JsonValue::string(hex_bytes(&ans.projection_digest)));
        }
        let served_anchor = cut.anchor_id;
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

    pub(crate) fn find_witness_delta(&self, kind: &str, id: &str) -> Option<(u64, String, Option<Digest>)> {
        self.ledger.batches_for(ContextId::CellFil).iter().flat_map(|b| b.deltas.iter().map(move |d| (b.seq, d))).find_map(|(seq, d)| {
            if d.kind != kind { return None; }
            let matched = d.subject == id || json::parse(&d.payload).ok().and_then(|v| v.get("canonical_id").and_then(JsonValue::as_str).map(|s| s == id)).unwrap_or(false);
            matched.then(|| (seq, d.subject.clone(), d.cas_root))
        })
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

    pub(crate) fn screen_write_key(&self, session: &VerifiedSession, verb: &str, raw: Option<&str>, coords: [&str; 4]) -> Result<String, Box<ServiceReply>> {
        let Some((raw, key)) = raw.and_then(|s| IdempotencyKey::parse(s).ok().map(|key| (s, key))) else {
            return Err(Box::new(self.reply_refusal(verb, 201, "InvalidIdempotencyKey", "Supply --key fpline1:<world>:<family>:<cid>:<subject>:FY<year>:g0.", ExitCode::Usage, vec![])));
        };
        if key.world() != self.sessions.active_world() { return Err(Box::new(self.reply_refusal_for(Some(session), Some("CELL-SCR"), verb, 305, "WorldMismatch", "Idempotency key must name the active world.", ExitCode::Authorization, vec![]))); }
        if !raw.split(':').skip(2).take(4).eq(coords) { return Err(Box::new(self.reply_refusal(verb, 201, "InvalidIdempotencyKey", "Idempotency key must bind the verb family, CID, screen subject and filing year.", ExitCode::Usage, vec![]))); }
        Ok(scoped_idem_key(self.sessions.active_world(), &session.principal_id, raw))
    }

    pub(crate) fn find_committed_screen(&self, session: &VerifiedSession, screen_id: &str) -> Option<(ContextRef, Digest, BTreeMap<String, JsonValue>)> {
        self.find_committed_screen_at(session, screen_id, self.ledger.head(ContextId::CellScr).seq)
    }

    pub(crate) fn find_committed_screen_at(
        &self,
        session: &VerifiedSession,
        screen_id: &str,
        max_seq: u64,
    ) -> Option<(ContextRef, Digest, BTreeMap<String, JsonValue>)> {
        for batch in self.ledger.batches_for(ContextId::CellScr).iter().take_while(|batch| batch.seq <= max_seq) {
            if let Some(delta) = batch.deltas.iter().find(|delta| delta.kind == "screen.ratebase" && delta.subject == screen_id) {
                return self.visible_screen_delta(session, batch, delta);
            }
        }
        None
    }

    pub(crate) fn has_filing_reads(&self) -> bool {
        #[cfg(feature = "m0")]
        { self.filing_reads.is_some() }
        #[cfg(not(feature = "m0"))]
        { false }
    }

    pub(crate) fn visible_screen_delta(
        &self, session: &VerifiedSession, batch: &fpline_ledger::LedgerBatch, delta: &DeltaRecord,
    ) -> Option<(ContextRef, Digest, BTreeMap<String, JsonValue>)> {
        let screen_id = &delta.subject;
        let suffix = screen_id.strip_prefix("rsc_")?;
        if suffix.len() != 16 { return None; }
        let root = delta.cas_root?;
        if !root.to_hex().starts_with(suffix) { return None; }
        let JsonValue::Object(mut metadata) = json::parse(&delta.payload).ok()? else { return None; };
        let is_originator = metadata.get("_idem_principal").and_then(JsonValue::as_str)
            == Some(session.principal_id.as_str());
        metadata.retain(|key, _| !key.starts_with("_idem_"));
        let encoded = json::encode(&JsonValue::Object(metadata.clone())).ok()?;
        let source_screen = match screen_diagnostics::archive_route(&metadata) {
            screen_diagnostics::ArchiveRoute::Source => true,
            // Legacy caller calculations have no per-source disclosure
            // manifest. Only their originator may recover them.
            screen_diagnostics::ArchiveRoute::LegacyDiagnostic if is_originator => false,
            // An installed census is source-backed, but its archive does not
            // yet have current-policy reprojection. Originator ownership is
            // not continuing permission to disclose its captured panel.
            _ => return None,
        };
        #[cfg(feature = "m0")]
        let fresh = if source_screen {
            // Verify the entire current source/owner scope and
            // whole-body rights before opening the stored CAS.
            let input = crate::fuel_compute::declaration::in_batch(batch, screen_id).ok()?;
            Some(self.reproject_source_screen_archive(session, &metadata, &encoded, input)?)
        } else { None };
        #[cfg(not(feature = "m0"))]
        if source_screen { return None; }
        let (_, bytes) = self.cas.get_verified(root).ok()?;
        if bytes != encoded { return None; }
        if let Ok(JsonValue::Object(data)) = json::parse(&bytes) {
            #[cfg(feature = "m0")]
            let data = {
                let mut data = data;
                if let Some(fresh) = fresh { data.extend(fresh); }
                data
            };
            return Some((ContextRef {
                context: ContextId::CellScr, seq: batch.seq, digest: batch.digest(),
            }, root, data));
        }
        None
    }

    pub(crate) fn source_packet_visible(&self, session: &VerifiedSession, packet_id: &str) -> bool {
        self.find_committed_packet_at(session, packet_id, self.ledger.head(ContextId::CellScr).seq).is_some()
    }

    fn screen_head_witness(
        &self,
        session: &VerifiedSession,
        verb: &str,
        args: &BTreeMap<String, JsonValue>,
    ) -> Result<HeadWitness, Box<ServiceReply>> {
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

    pub(crate) fn check_wording_text(&self, verb: &str, text: &str) -> Option<ServiceReply> {
        let lint = self.wording.as_ref()?;
        let verdict = lint.check_text(RenderContext::Ratebase, text);
        if verdict.passed { return None; }
        let first = &verdict.findings[0];
        let title = if first.refusal_code == 307 { "FlagAssertion" } else { "BannedWording" };
        Some(self.reply_refusal(verb, first.refusal_code, title, &first.replacement, ExitCode::Authorization, vec![first.rule_id.clone()]))
    }

    /// A caller action must obey the same RateBasis restriction as submission.
    pub(crate) fn supports_ratebase_packet(recipe: Option<&str>) -> bool {
        matches!(recipe, Some("ror_interval" | "cross_schedule_fuel" | "keystone"))
    }

    /// Build and authorize the exact bytes without publishing a CAS object,
    /// claiming a key or appending a ledger batch. Submission repeats this
    /// under the caller's current credentials and disclosure policy.
    fn packet_plan(&self, session: &VerifiedSession, args: &BTreeMap<String, JsonValue>, idem_key: Option<&str>) -> PacketPlan {
        let verb = "packet.prepare";
        let kind = match optional_str_arg(args, "kind", "ratebase") { Ok(v) => v, Err(msg) => return PacketPlan::Terminal(self.reply_refusal(verb, 201, "InvalidKind", msg, ExitCode::Usage, vec![])) };
        if kind != "ratebase" { return PacketPlan::Terminal(self.reply_refusal(verb, 201, "UnsupportedPacketKind", "M0 packet prepare supports --kind ratebase.", ExitCode::Usage, vec![])); }
        let company_id = match optional_opt_str_arg(args, "company_id") { Ok(v) => v, Err(msg) => return PacketPlan::Terminal(self.reply_refusal(verb, 201, "InvalidCompanyId", msg, ExitCode::Usage, vec![])) };
        let summary_note = match optional_str_arg(args, "summary_note", "Preliminary ratebase screen assembled from admitted filing facts; screen-only evidence.") { Ok(v) => v, Err(msg) => return PacketPlan::Terminal(self.reply_refusal(verb, 201, "InvalidSummaryNote", msg, ExitCode::Usage, vec![])) };
        let title_opt = match optional_opt_str_arg(args, "title") { Ok(v) => v, Err(msg) => return PacketPlan::Terminal(self.reply_refusal(verb, 201, "InvalidTitle", msg, ExitCode::Usage, vec![])) };
        let screen_ref = match optional_opt_str_arg(args, "screen_ref") { Ok(v) => v, Err(msg) => return PacketPlan::Terminal(self.reply_refusal(verb, 201, "InvalidScreenRef", msg, ExitCode::Usage, vec![])) };
        // Enforce unified wording lint (`BD-019` / `INV-RB-02`) before admitting packet prose!
        for authored in [Some(summary_note), title_opt.as_deref()].into_iter().flatten() {
            if let Some(reply) = self.check_wording_text(verb, authored) { return PacketPlan::Terminal(reply); }
        }
        let Some(cid) = company_id.as_deref().filter(|id| is_cid(id)) else { return PacketPlan::Terminal(self.reply_refusal(verb, 201, "InvalidCompanyId", "Packet requires --cid C followed by six digits.", ExitCode::Usage, vec![])); };
        let Some(sref) = screen_ref.as_deref() else { return PacketPlan::Terminal(self.reply_refusal(verb, 201, "ScreenRequired", "Select a committed --screen rsc_ record.", ExitCode::Usage, vec![])); };
        let Some((screen_commit, screen_cas, screen)) = self.find_committed_screen(session, sref) else { return PacketPlan::Terminal(self.reply_refusal_for(Some(session), Some("CELL-SCR"), verb, 201, "UnknownScreenRef", "Select an available committed CELL-SCR screen.", ExitCode::DomainLaw, vec![])); };
        let scope_error = || self.reply_refusal_for(Some(session), Some("CELL-SCR"), verb, 201, "ScreenScopeMismatch", "Select a screen committed for the requested company and filing year.", ExitCode::DomainLaw, vec![]);
        let Some(year) = screen.get("report_year").and_then(json_u64) else {
            return PacketPlan::Terminal(scope_error());
        };
        if screen.get("company_id").and_then(JsonValue::as_str) != Some(cid) { return PacketPlan::Terminal(scope_error()); }
        let scoped_key = match self.screen_write_key(session, verb, idem_key, ["pkt", cid, sref, &format!("FY{year}")]) {
            Ok(key) => key,
            Err(reply) => return PacketPlan::Terminal(*reply),
        };
        let req_digest = match request_fingerprint(&session.principal_id, verb, args) {
            Ok(digest) => digest,
            Err(m) => return PacketPlan::Terminal(self.reply_refusal(verb, 201, "InvalidRequestPayload", &m, ExitCode::Usage, vec![])),
        };
        let cut_id = screen.get("cut_anchor_id").and_then(JsonValue::as_str);
        match self.idempotency.check(&scoped_key, &req_digest) {
            IdempotencyDecision::Replay(rec) => {
                if !self.source_packet_visible(session, &rec.status_ref) {
                    return PacketPlan::Terminal(self.reply_refusal_for(Some(session), Some("CELL-SCR"), verb,
                        201, "RecordNotFound", "The packet is unavailable under current source and archive permissions.",
                        ExitCode::DomainLaw, vec![]));
                }
                let mut data = match fpline_envelope::json::parse(rec.outcome_json.as_bytes()) {
                    Ok(JsonValue::Object(map)) => map,
                    _ => BTreeMap::new(),
                };
                data.insert("already_prepared".into(), JsonValue::Bool(true));
                data.insert("status_ref".into(), JsonValue::string(&rec.status_ref));
                data.insert("outcome_json".into(), JsonValue::string(&rec.outcome_json));
                return PacketPlan::Terminal(self.reply_ok(verb, cut_id.map(str::to_owned), data, format!("packet prepare replay for {}", rec.status_ref)));
            }
            IdempotencyDecision::Conflict { existing_digest, .. } => {
                let visible = match self.idempotency.check(&scoped_key, &existing_digest) {
                    IdempotencyDecision::Replay(record) => self.source_packet_visible(session, &record.status_ref),
                    _ => false,
                };
                if !visible {
                    return PacketPlan::Terminal(self.reply_refusal_for(Some(session), Some("CELL-SCR"), verb,
                        201, "RecordNotFound", "The packet is unavailable under current source and archive permissions.",
                        ExitCode::DomainLaw, vec![]));
                }
                return PacketPlan::Terminal(self.reply_refusal_for(Some(session), Some("CELL-SCR"), verb, 560, "KeyConflict", "Idempotency key already committed with a different packet payload.", ExitCode::Conflict, vec![]));
            }
            IdempotencyDecision::Fresh => {}
        }
        // The committed screen is the only source of evidence. Older clients
        // may echo its year. Never silently ignore conflicting selectors.
        if args.get("year").is_some_and(|value| json_u64(value) != Some(year))
            || args.keys().any(|key| !matches!(key.as_str(), "kind" | "company_id" | "screen_ref"
                | "year" | "as_of" | "expect_anchor" | "title" | "summary_note" | "decision_header"))
        {
            return PacketPlan::Terminal(self.reply_refusal(verb, 201, "ScreenScopeMismatch",
                "Use the committed screen's year and reference. Additional evidence selectors cannot override its inputs.",
                ExitCode::Usage, vec![]));
        }
        let cut_error = || self.reply_refusal_for(
            Some(session), Some("CELL-FIL"), verb, 201, "ScreenCutUnavailable",
            "Select a screen whose original anchor and filing history are retained.",
            ExitCode::DomainLaw, vec![],
        );
        let Some(cut_id) = cut_id else {
            return PacketPlan::Terminal(cut_error());
        };
        let Some(anchor) = self.anchor_at(cut_id) else {
            return PacketPlan::Terminal(cut_error());
        };
        if args.get("as_of").is_some_and(|cut| cut.as_str() != Some(cut_id)) { return PacketPlan::Terminal(cut_error()); }
        let cut_digest = anchor.digest().to_hex();
        let cut_seq = anchor.contexts.get(&ContextId::CellFil).map_or(0, |head| head.seq);
        if screen.get("cut_anchor_digest").and_then(JsonValue::as_str) != Some(cut_digest.as_str())
            || screen.get("cell_fil_seq").and_then(json_u64) != Some(cut_seq)
        {
            return PacketPlan::Terminal(cut_error());
        }
        if !Self::supports_ratebase_packet(screen.get("recipe").and_then(JsonValue::as_str)) {
            return PacketPlan::Terminal(self.reply_refusal_for(Some(session), Some("CELL-SCR"), verb, 272, "RateBasisJoinMissing",
                "This packet needs an admitted RateBasis join at the screen cut or BD-081's frozen Keystone known-basis fixture.", ExitCode::DomainLaw, vec![]));
        }
        // A visible historical screen is not authority for a new draft after
        // its owner has replaced or withdrawn the exact basis declaration.
        // Already-committed drafts were handled above under current grants.
        #[cfg(feature = "m0")]
        if matches!(screen.get("recipe").and_then(JsonValue::as_str), Some("keystone" | "cross_schedule_fuel"))
            && self.screen_declaration_bytes(session, &screen).is_none()
        {
            return PacketPlan::Terminal(self.reply_refusal_for(Some(session), Some("CELL-SCR"), verb,
                561, "StaleAnchor", "Refresh the source screen with the current owner declaration before preparing a draft.",
                ExitCode::Conflict, vec![]));
        }
        let witness = match self.screen_head_witness(session, verb, args) {
            Ok(witness) => witness,
            Err(refusal) => return PacketPlan::Terminal(*refusal),
        };
        let current_screen_head = self.ledger.head(ContextId::CellScr);
        if witness.expected_seq != current_screen_head.seq || witness.expected_digest != current_screen_head.digest {
            return PacketPlan::Terminal(self.reply_refusal_for(Some(session), Some("CELL-SCR"), verb, 561, "StaleAnchor",
                "Refresh the CELL-SCR write witness from a retained current anchor.", ExitCode::Conflict, vec![]));
        }
        let decision_hdr_meta = match args.get("decision_header") {
            None | Some(JsonValue::Null) => None,
            Some(hv @ JsonValue::Object(_)) => {
                let Ok(hb) = json::encode(hv) else { return PacketPlan::Terminal(self.reply_refusal(verb, 201, "InvalidDecisionHeader", "cannot encode decision_header JSON.", ExitCode::Usage, vec![])); };
                let hdr = match fpline_formats::decision_header::ManifoldDecisionHeader::from_json_bytes(&hb) { Ok(h) => h, Err(e) => return PacketPlan::Terminal(self.reply_refusal(verb, 201, "InvalidDecisionHeader", &format!("BD-396 decision_header validation failed: {e}"), ExitCode::DomainLaw, vec![])) };
                let (Ok(cid_h), Ok(cdig_h), Ok(canon_b)) = (hdr.content_id(), hdr.content_digest(), hdr.to_canonical_json_bytes()) else { return PacketPlan::Terminal(self.reply_refusal(verb, 542, "DecisionHeaderDigestFailed", "failed computing canonical validated decision_header.", ExitCode::Degraded, vec![])); };
                let Ok(canon_v) = json::parse(&canon_b) else { return PacketPlan::Terminal(self.reply_refusal(verb, 542, "DecisionHeaderDigestFailed", "failed parsing canonical decision_header.", ExitCode::Degraded, vec![])); };
                Some((cid_h, hex_bytes(&cdig_h), canon_v))
            }
            Some(_) => return PacketPlan::Terminal(self.reply_refusal(verb, 201, "InvalidDecisionHeader", "decision_header must be a JSON object.", ExitCode::Usage, vec![])),
        };
        let is_witness_ror = !screen.contains_key("source_evidence_schema")
            && !self.has_filing_reads()
            && screen.get("recipe").and_then(JsonValue::as_str) == Some("ror_interval")
            && matches!(
                screen.get("engine").and_then(JsonValue::as_str),
                Some("fpline-regscreen::ror_interval" | "fpline-regscreen::ror_interval::screen")
            );
        let (mut packet_map, fact_count) = if is_witness_ror {
            let batches = self.ledger.batches_for(ContextId::CellFil);
            if cut_seq != 0 && !batches.iter().any(|batch| {
                batch.seq == cut_seq && Some(batch.digest()) == anchor.contexts.get(&ContextId::CellFil).map(|head| head.digest)
            }) {
                return PacketPlan::Terminal(cut_error());
            }
            let mut facts_map = BTreeMap::new();
            for batch in batches.iter().take_while(|batch| batch.seq <= cut_seq) {
                for delta in batch.deltas.iter().filter(|delta| delta.kind == "filing.fact") {
                    let Some(row) = decode_filing_delta(batch.seq, delta) else { return PacketPlan::Terminal(cut_error()); };
                    facts_map.insert(row.fact_id.clone(), row);
                }
            }
            let facts: Vec<_> = facts_map.into_values()
                .filter(|row| row.company_id == cid && u64::from(row.report_year) <= year)
                .collect();
            if facts.is_empty() {
                return PacketPlan::Terminal(self.reply_refusal(verb, 201, "NoAdmittedFacts", "Cannot prepare a ratebase evidence packet with zero admitted filing facts.", ExitCode::DomainLaw, vec![]));
            }
            let fact_refs: Vec<JsonValue> = facts.iter().map(|r| JsonValue::Object(BTreeMap::from([
                ("fact_id".into(), JsonValue::string(&r.fact_id)), ("company_id".into(), JsonValue::string(&r.company_id)),
                ("form_kind".into(), JsonValue::string(&r.form_kind)), ("report_year".into(), JsonValue::unsigned(u64::from(r.report_year))),
                ("amount_mantissa".into(), JsonValue::string(r.amount_mantissa.to_string())), ("amount_scale".into(), JsonValue::unsigned(u64::from(r.amount_scale))),
                ("source_cas_digest".into(), JsonValue::string(hex_bytes(&r.source_cas_digest))),
            ]))).collect();
            let count = fact_refs.len();
            let map = BTreeMap::from([
                ("schema".into(), JsonValue::string("fpline.packet.ratebase/1")),
                ("status".into(), JsonValue::string("screen-only-internal-draft")),
                ("anchor".into(), JsonValue::string(cut_id)),
                ("cut_anchor_digest".into(), JsonValue::string(&cut_digest)),
                ("cell_fil_seq".into(), JsonValue::unsigned(cut_seq)),
                ("company_id".into(), JsonValue::string(cid)),
                ("report_year".into(), JsonValue::unsigned(year)),
                ("prepared_by".into(), JsonValue::string(&session.principal_id)),
                ("summary_note".into(), JsonValue::string(summary_note)),
                ("fact_count".into(), JsonValue::unsigned(count as u64)),
                ("facts".into(), JsonValue::Array(fact_refs)),
            ]);
            (map, count)
        } else {
            // Source-derived packets inherit the complete guarded evidence:
            // the return population, every fuel comparison or all Keystone years.
            // Scalar projection rows cannot supply this source chain.
            let fuel = screen.get("recipe").and_then(JsonValue::as_str) == Some("cross_schedule_fuel");
            let keystone = screen.get("recipe").and_then(JsonValue::as_str) == Some("keystone");
            let source_schema = if fuel { "fpline.cross-schedule-fuel-source/1" }
                else if keystone { "fpline.keystone-source/1" } else { "fpline.ror-source/1" };
            let fact_scope = if fuel { "declared_cross_schedule_systems" }
                else if keystone { "declared_keystone_six_year_panel" } else { "declared_return_population" };
            let Some(JsonValue::Array(facts)) = screen.get("filing_inputs") else {
                return PacketPlan::Terminal(cut_error());
            };
            if facts.is_empty()
                || screen.get("source_evidence_schema").and_then(JsonValue::as_str) != Some(source_schema)
            {
                return PacketPlan::Terminal(self.reply_refusal_for(Some(session), Some("CELL-FIL"), verb, 270,
                    "FilingIncomplete", "The screen has no retained source-derived filing evidence.",
                    ExitCode::DomainLaw, vec![]));
            }
            let fact_refs = facts.clone();
            let count = fact_refs.len();
            let mut map = BTreeMap::from([
                ("schema".into(), JsonValue::string("fpline.packet.ratebase/1")),
                ("status".into(), JsonValue::string("screen-only-internal-draft")),
                ("anchor".into(), JsonValue::string(cut_id)),
                ("cut_anchor_digest".into(), JsonValue::string(&cut_digest)),
                ("cell_fil_seq".into(), JsonValue::unsigned(cut_seq)),
                ("company_id".into(), JsonValue::string(cid)),
                ("report_year".into(), JsonValue::unsigned(year)),
                ("prepared_by".into(), JsonValue::string(&session.principal_id)),
                ("summary_note".into(), JsonValue::string(summary_note)),
                ("fact_count".into(), JsonValue::unsigned(count as u64)),
                ("facts".into(), JsonValue::Array(fact_refs)),
                ("fact_scope".into(), JsonValue::string(fact_scope)),
                ("source_evidence_schema".into(), JsonValue::string(source_schema)),
            ]);
            if fuel {
                for name in ["state", "cases", "comparison_counts", "declaration_digest", "calculation_digest"] {
                    let Some(value) = screen.get(name) else { return PacketPlan::Terminal(cut_error()); };
                    map.insert(name.into(), value.clone());
                }
                map.insert("recipe".into(), JsonValue::string("cross_schedule_fuel"));
            }
            if keystone {
                for name in ["state", "years", "denominators", "provenance", "declaration_digest", "calculation_digest",
                    "all_within_one_percent", "mapping_source_sha256", "filed_basis", "reporting_utc_offset_seconds",
                    "evidence_digests", "owner_interpretation_witnesses", "assured", "slot_promoted", "known_answer_qualified"] {
                    let Some(value) = screen.get(name) else { return PacketPlan::Terminal(cut_error()); };
                    map.insert(name.into(), value.clone());
                }
                map.insert("recipe".into(), JsonValue::string("keystone"));
            }
            #[cfg(feature = "m0")]
            if !fuel && !keystone {
                let Some(result) = crate::ror_compute::return_packet_fields(&screen) else {
                    return PacketPlan::Terminal(cut_error());
                };
                map.extend(result);
            }
            (map, count)
        };
        if let Some(ref title) = title_opt {
            packet_map.insert("title".into(), JsonValue::string(title));
        }
        packet_map.insert("screen_ref".into(), JsonValue::string(sref));
        packet_map.insert("screen_cell_scr_seq".into(), JsonValue::unsigned(screen_commit.seq));
        packet_map.insert("screen_cas_blake3".into(), JsonValue::string(screen_cas.to_hex()));
        packet_map.insert("write_key_digest".into(), JsonValue::string(fpline_core::hash::hash(scoped_key.as_bytes()).to_hex()));
        if let Some((ref hid, ref hdig, ref hval)) = decision_hdr_meta {
            packet_map.extend([
                ("decision_header_id".into(), JsonValue::string(hid)),
                ("decision_header_digest".into(), JsonValue::string(hdig)),
                ("decision_header".into(), hval.clone()),
            ]);
        }
        let packet_bytes = match json::encode(&JsonValue::Object(packet_map.clone())) {
            Ok(b) => b,
            Err(e) => return PacketPlan::Terminal(self.reply_refusal_for(Some(session), Some("CELL-SCR"), verb, 542, "PacketEncodeFailed", &e.to_string(), ExitCode::Degraded, vec![])),
        };
        let evidence = match self.record_time_for_write(session, ContextId::CellScr, verb) {
            Ok(evidence) => evidence,
            Err(reply) => return PacketPlan::Terminal(*reply),
        };
        if !is_witness_ror {
            let archive_permitted = {
                #[cfg(feature = "m0")]
                { self.reproject_packet_archive(session, sref, screen_commit, &screen, &packet_bytes).is_some() }
                #[cfg(not(feature = "m0"))]
                { false }
            };
            if !archive_permitted {
                return PacketPlan::Terminal(self.reply_refusal_for(Some(session), Some("CELL-SCR"), verb, 270,
                    "FilingIncomplete", "The source-derived packet body is unavailable under current archive permissions.",
                    ExitCode::DomainLaw, vec![]));
            }
        }
        PacketPlan::Ready(Box::new(PacketDraft {
            packet_bytes, packet_map, scoped_key, req_digest, evidence, witness,
            screen_commit, sref: sref.to_owned(), cut_id: cut_id.to_owned(), cut_digest, cut_seq,
            fact_count, decision_hdr_meta,
        }))
    }

    pub(crate) fn packet_candidate_refusal(&self, session: &VerifiedSession,
        args: &BTreeMap<String, JsonValue>, key: &str) -> Option<ServiceReply> {
        match self.packet_plan(session, args, Some(key)) {
            PacketPlan::Terminal(reply) if reply.exit != ExitCode::Ok => Some(reply),
            PacketPlan::Ready(_) | PacketPlan::Terminal(_) => None,
        }
    }

    /// The first write is deliberately below the complete, repeatable preflight.
    pub(crate) fn handle_packet_prepare(&mut self, session: &VerifiedSession, args: &BTreeMap<String, JsonValue>, idem_key: Option<&str>) -> ServiceReply {
        let verb = "packet.prepare";
        if let Err(e) = self.sessions.require_role(session, ServiceRoleCap::FilingWrite) { return self.reply_auth_err(verb, &e); }
        if let Some(refusal) = self.packet_prepare_preflight_refusal(session, args, idem_key) { return refusal; }
        let draft = match self.packet_plan(session, args, idem_key) {
            PacketPlan::Terminal(reply) => return reply,
            PacketPlan::Ready(draft) => draft,
        };
        let PacketDraft { packet_bytes, mut packet_map, scoped_key, req_digest, evidence, witness,
            screen_commit, sref, cut_id, cut_digest, cut_seq, fact_count, decision_hdr_meta } = *draft;
        let kind = "ratebase";
        let (cas_manifest, _) = match self.cas.put_bytes(&packet_bytes) {
            Ok(m) => m,
            Err(e) => return self.reply_refusal_for(Some(session), Some("CELL-SCR"), verb, 542, "CasWriteFailed", &e.to_string(), ExitCode::Degraded, vec![]),
        };
        let packet_id = format!("pkt_{}", &cas_manifest.root.to_hex()[..16]);
        let head = self.ledger.head(ContextId::CellScr);
        let next_seq = head.seq + 1;
        let mut data = BTreeMap::from([
            ("already_prepared".into(), JsonValue::Bool(false)), ("packet_id".into(), JsonValue::string(&packet_id)), ("kind".into(), JsonValue::string(kind)),
            ("status".into(), JsonValue::string("screen-only-internal-draft")), ("fact_count".into(), JsonValue::unsigned(fact_count as u64)),
            ("cas_blake3".into(), JsonValue::string(cas_manifest.root.to_hex())), ("cell_scr_seq".into(), JsonValue::unsigned(next_seq)),
            ("screen_ref".into(), JsonValue::string(sref)), ("screen_cell_scr_seq".into(), JsonValue::unsigned(screen_commit.seq)),
            ("cut_anchor_id".into(), JsonValue::string(cut_id)), ("cut_anchor_digest".into(), JsonValue::string(&cut_digest)), ("cell_fil_seq".into(), JsonValue::unsigned(cut_seq)),
        ]);
        if packet_map.contains_key("result_schema") {
            for name in ["result_schema", "state", "cause", "metric", "screen_only", "reporting"] {
                if let Some(value) = packet_map.get(name) { data.insert(name.into(), value.clone()); }
            }
        }
        if let Some((ref hid, ref hdig, _)) = decision_hdr_meta {
            data.extend([("decision_header_id".into(), JsonValue::string(hid)), ("decision_header_digest".into(), JsonValue::string(hdig))]);
        }

        let outcome_json = json::encode(&JsonValue::Object(data.clone())).unwrap_or_default();
        let outcome_json = String::from_utf8(outcome_json).expect("canonical JSON is UTF-8");
        crate::daemon::insert_idem_fields(&mut packet_map, &scoped_key, &req_digest, &session.principal_id, &packet_id, Some(&outcome_json));
        let payload = match json::encode(&JsonValue::Object(packet_map)) {
            Ok(bytes) => bytes,
            Err(e) => return self.reply_refusal_for(Some(session), Some("CELL-SCR"), verb, 542, "PacketEncodeFailed", &e.to_string(), ExitCode::Degraded, vec![]),
        };
        let delta = DeltaRecord {
            subject: packet_id.clone(),
            kind: "packet.ratebase".into(),
            lane: "operator".into(),
            cas_root: Some(cas_manifest.root),
            refs: vec![screen_commit],
            payload,
        };
        let scr_writer = self.ledger.writer_owner(ContextId::CellScr).unwrap_or("fplined-CELL-SCR").to_owned();
        let receipt = match self.ledger.append_batch(
            ContextId::CellScr,
            format!("batch-scr-{}", head.seq + 1),
            &scr_writer,
            "m0-dev",
            self.stack_lock_digest,
            DurabilityClass::Durable,
            vec![delta],
            vec![witness],
            Some(evidence),
        ) {
            Ok(r) => r,
            Err(e) => return self.screen_append_refusal(session, verb, e),
        };
        let _ = self.supervisor.record_verified_commit(ContextId::CellScr.as_str(), receipt.seq);
        self.idempotency.record_committed_in_memory(StoredIdempotencyRecord {
            key: scoped_key,
            request_digest: req_digest,
            origin_principal: session.principal_id.clone(),
            status_ref: packet_id.clone(),
            outcome_json,
        });
        let anchor_id = match self.publish_current_anchor_with_evidence(evidence) {
            Ok(a) => a,
            Err(e) => {
                return self.reply_refusal_for(
                    Some(session), Some("CELL-SCR"), verb, 505, "Indeterminate",
                    &format!("CELL-SCR committed seq {} ({packet_id}) but anchor publish failed: {e}", receipt.seq),
                    ExitCode::Indeterminate, vec![],
                );
            }
        };
        if let Err(e) = self.idempotency.persist() {
            return self.reply_refusal_for(
                Some(session), Some("CELL-SCR"), verb, 505, "Indeterminate",
                &format!("CELL-SCR committed seq {} but idempotency table persist failed (replay with same key): {e}", receipt.seq),
                ExitCode::Indeterminate, vec![],
            );
        }
        self.reply_ok(verb, Some(anchor_id), data, format!("prepared ratebase packet {packet_id} ({fact_count} facts, cas={})", &cas_manifest.root.to_hex()[..12]))
    }

    /// Source-backed PCT over retained eTariff legal rates and filed Page 700 line 9 totals.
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
        if args.get("mapping_id").is_some_and(|v| !matches!(v, JsonValue::Null)) {
            return self.run_admitted_pct_source(session, args, verb, require_complete);
        }

        self.run_pct_screen(session, args, verb, require_complete)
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
                if args.get("movement_id").is_some_and(|v| !matches!(v, JsonValue::Null))
                    || args.get("rollover_id").is_some_and(|v| !matches!(v, JsonValue::Null))
                {
                    let inner = self.handle_tariff_admitted(session, args);
                    if inner.exit != ExitCode::Ok {
                        return Self::screen_refusal_with_data("ratebase.screen", inner, BTreeMap::new());
                    }
                    let mut data = inner.envelope.data().clone();
                    data.remove("untrusted");
                    data.insert("recipe".into(), JsonValue::string("ceiling"));
                    let anchor = inner.envelope.anchor().map(ToOwned::to_owned).or_else(|| self.latest_anchor_id.clone());
                    self.reply_ok("ratebase.screen", anchor, data, inner.human)
                } else {
                    self.run_ceiling_source_screen(session, args, "ratebase.screen")
                }
            }
            "pct_discovery" => self.run_pct_discovery(session, args),
            "rev_cos_persistence" => self.run_rev_cos_persistence(session, args),
            "pct" => {
                let require_complete = match optional_bool_arg(args, "require_complete", false) { Ok(v) => v, Err(m) => return self.reply_refusal_for(Some(session), Some("CELL-SCR"), "ratebase.screen", 201, "InvalidFlag", m, ExitCode::Usage, vec![]) };
                self.evaluate_ratebase_pct_reply(session, args, "ratebase.screen", require_complete)
            }
            "kahn" => self.evaluate_ratebase_kahn(session, args, "ratebase.screen"),
            "keystone" => {
                if args.get("mapping_id").is_some_and(|v| !matches!(v, JsonValue::Null)) {
                    self.run_admitted_keystone_screen(session, args, "ratebase.screen")
                } else {
                    self.run_keystone_screen(session, args, "ratebase.screen")
                }
            }
            "census" if args.get("census_id").is_some_and(|v| !matches!(v, JsonValue::Null)) => {
                self.run_admitted_page520_census_screen(session, args, "ratebase.screen")
            }
            "census" if !args.contains_key("filings") => {
                self.run_frozen_page520(session, args, "ratebase.screen")
            }
            "census" if screen_diagnostics::census_has_source_selectors(args) => {
                self.reply_refusal("ratebase.screen", 201, "MixedCensusInputs",
                    "Choose an installed census at a retained anchor or supply rows for a diagnostic calculation.",
                    ExitCode::Usage, vec![])
            }
            "census" => self.run_page520_census_screen(session, args, "ratebase.screen"),
            "basis_coverage" => self.run_basis_coverage(session, args, "ratebase.screen"),
            "basis_review" if args.contains_key("movement") => self.run_ceiling_source_screen(session, args, "ratebase.screen"),
            "basis_review" => self.run_rev_cos_source_screen(session, args, "ratebase.screen"),
            "rev_cos" | "rev-cos" => self.run_rev_cos_screen(session, args, "ratebase.screen"),
            "page700" | "cos" => self.run_page700_cos_screen(session, args, "ratebase.screen"),
            "page700_restated" | "page700-restated" => self.run_page700_restated(session, args, "ratebase.screen"),
            "page520" => self.run_page520_from_filings(session, args, "ratebase.screen"),
            "cos_cohort" | "cos-cohort" => self.run_admitted_cos_cohort(session, args, "ratebase.screen"),
            "ror_stability" | "ror-stability" =>
                self.run_ror_interval_screen(session, args, "ratebase.screen"),
            "ror_interval" | "ror-interval" => {
                if args.get("mapping_id").is_some_and(|v| !matches!(v, JsonValue::Null)) {
                    self.run_admitted_ror_interval(session, args, "ratebase.screen")
                } else {
                    self.run_ror_interval_screen(session, args, "ratebase.screen")
                }
            }
            "rm26_6" | "rm26-6" | "ceiling_nowcast" => self.run_rm26_6_screen(args, "ratebase.screen"),
            "boundary_coverage" | "boundary-coverage" => self.run_cer_boundary_coverage_screen(session, args, "ratebase.screen"),
            "ecollection_feed" | "ecollection-feed" => self.run_ecollection_feed_screen(session, args, "ratebase.screen"),
            "cross_schedule_fuel" | "cross-schedule-fuel" => {
                if args.get("mapping_id").is_some_and(|v| !matches!(v, JsonValue::Null)) {
                    self.run_admitted_cross_schedule_fuel_screen(session, args, "ratebase.screen")
                } else {
                    self.run_cross_schedule_fuel_screen(session, args, "ratebase.screen")
                }
            }
            "multiplier_notice" | "multiplier-notice" => self.run_multiplier_notice_screen(session, args, "ratebase.screen"),
            "workpaper_kahn" | "workpaper-kahn" => self.run_workpaper_kahn_screen(session, args, "ratebase.screen"),
            "lineage_kahn" | "lineage-kahn" => self.run_lineage_kahn_screen(session, args, "ratebase.screen"),
            "tariff_pct" | "tariff-pct" => self.run_tariff_pct_screen(session, args, "ratebase.screen"),
            "forecast_score" | "forecast-score" => self.run_forecast_score_screen(session, args, "ratebase.screen"),
            "rm26_report" | "rm26-report" => self.run_rm26_report_screen(session, args, "ratebase.screen"),
            "crosswalk_candidates" | "crosswalk-candidates" => self.run_crosswalk_candidates_screen(session, args, "ratebase.screen"),
            "crosswalk_em" | "crosswalk-em" => self.run_crosswalk_em_screen(session, args, "ratebase.screen"),
            "staff_roe_replay" | "staff-roe-replay" => self.run_staff_roe_replay_screen(session, args, "ratebase.screen"),
            _ => {
                return self.reply_refusal_for(Some(session), Some("CELL-SCR"), "ratebase.screen", 201, "UnknownScreenRecipe", "ratebase screen --recipe must be ceiling|pct|pct_discovery|rev_cos_persistence|kahn|keystone|census|rev_cos|basis_review|basis_coverage|page700|page700_restated|page520|cos_cohort|ror_interval|ror_stability|rm26_6|boundary_coverage|ecollection_feed|cross_schedule_fuel|multiplier_notice|workpaper_kahn|lineage_kahn|tariff_pct|forecast_score|rm26_report|crosswalk_candidates|crosswalk_em|staff_roe_replay.", ExitCode::Usage, vec![]);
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
            Ok("ror_stability" | "ror-stability") => return self.reply_refusal(verb, 201, "ReadOnlyRecipe",
                "Rank stability is a read-only diagnostic. Register the underlying return screen separately.", ExitCode::Usage, vec![]),
            Ok("basis_review" | "basis_coverage") => return self.reply_refusal(verb, 201, "ReadOnlyRecipe",
                "Clause comparisons are read-only. Register the underlying source screen separately.", ExitCode::Usage, vec![]),
            Ok("rev-cos") => "rev_cos",
            Ok("cos") => "page700",
            Ok("cos-cohort") => "cos_cohort",
            Ok("ror-interval") => "ror_interval",
            Ok("rm26-6" | "ceiling_nowcast") => "rm26_6",
            Ok("boundary-coverage") => "boundary_coverage",
            Ok("ecollection-feed") => "ecollection_feed",
            Ok("cross-schedule-fuel") => "cross_schedule_fuel",
            Ok("multiplier-notice") => "multiplier_notice",
            Ok("workpaper-kahn") => "workpaper_kahn",
            Ok("lineage-kahn") => "lineage_kahn",
            Ok("tariff-pct") => "tariff_pct",
            Ok("forecast-score") => "forecast_score",
            Ok("rm26-report") => "rm26_report",
            Ok("crosswalk-candidates") => "crosswalk_candidates",
            Ok("crosswalk-em") => "crosswalk_em",
            Ok("staff-roe-replay") => "staff_roe_replay",
            Ok("rev_cos_persistence") => return self.reply_refusal(verb, 201, "NoClaimInDomain",
                "A cross-carrier comparison cannot be registered as a carrier-year screen.", ExitCode::DomainLaw, vec![]),
            Ok("pct_discovery") => return self.reply_refusal(verb, 201, "ReadOnlyDiscovery",
                "Discovery pages cannot be registered as individual movement screens.", ExitCode::Usage, vec![]),
            Ok(recipe) => recipe,
            Err(m) => return self.reply_refusal(verb, 201, "InvalidRecipe", m, ExitCode::Usage, vec![]),
        };
        let key = match self.screen_write_key(session, verb, idem_key, ["rsc", cid, recipe, &format!("FY{year}")]) {
            Ok(key) => key,
            Err(reply) => return *reply,
        };
        let req_digest = match request_fingerprint(&session.principal_id, verb, args) {
            Ok(digest) => digest,
            Err(m) => return self.reply_refusal(verb, 201, "InvalidRequestPayload", &m, ExitCode::Usage, vec![]),
        };
        match self.idempotency.check(&key, &req_digest) {
            IdempotencyDecision::Replay(rec) => {
                if let Some((screen_ref, root, mut data)) = self.find_committed_screen(session, &rec.status_ref) {
                    let anchor = data.get("cut_anchor_id").and_then(JsonValue::as_str).map(str::to_owned);
                    data.insert("already_prepared".into(), JsonValue::Bool(true));
                    data.insert("screen_id".into(), JsonValue::string(&rec.status_ref));
                    data.insert("cell_scr_seq".into(), JsonValue::unsigned(screen_ref.seq));
                    data.insert("screen_cas_blake3".into(), JsonValue::string(root.to_hex()));
                    return self.reply_ok(verb, anchor, data, format!("screen record replay for {}", rec.status_ref));
                }
                if matches!(recipe, "ror_interval" | "cross_schedule_fuel" | "keystone" | "pct" | "rev_cos" | "ceiling" | "census") { return self.source_screen_unavailable(session, verb, recipe); }
                return self.reply_refusal_for(Some(session), Some("CELL-SCR"), verb, 505, "Indeterminate", "Committed screen receipt is unavailable.", ExitCode::Indeterminate, vec![]);
            }
            IdempotencyDecision::Conflict { existing_digest, .. } => {
                if matches!(recipe, "ror_interval" | "cross_schedule_fuel" | "keystone" | "pct" | "rev_cos" | "ceiling" | "census") {
                    let visible = match self.idempotency.check(&key, &existing_digest) {
                        IdempotencyDecision::Replay(record) => self.find_committed_screen(session, &record.status_ref).is_some(),
                        _ => false,
                    };
                    if !visible { return self.source_screen_unavailable(session, verb, recipe); }
                }
                return self.reply_refusal_for(Some(session), Some("CELL-SCR"), verb, 560, "KeyConflict", "Idempotency key already committed with a different screen payload.", ExitCode::Conflict, vec![]);
            }
            IdempotencyDecision::Fresh => {}
        }
        // A numeric diagnostic is not an admission from CELL-FIL. Preserve
        // originator-only replay of existing diagnostic records above, but do
        // not attach an arbitrary CID, filing year or source cut to new ones.
        // The installed census is also compute-only until it has the same
        // current-rights archive/replay path as the supported source recipes.
        if !screen_diagnostics::has_source_archive(recipe) {
            if !matches!(recipe, "kahn" | "census") {
                return self.reply_refusal(verb, 201, "UnknownScreenRecipe",
                    "Choose a registered screen recipe.", ExitCode::Usage, vec![]);
            }
            return self.reply_refusal_for(
                Some(session), Some("CELL-SCR"), verb, 270, "SourceScreenRequired",
                "Durable screen registration requires a source-backed recipe with current-permission archive replay. Kahn and census remain compute-only.",
                ExitCode::DomainLaw, vec![],
            );
        }
        let cut = match optional_opt_str_arg(args, "as_of") {
            Ok(cut) => cut.or_else(|| self.latest_anchor_id.clone()),
            Err(m) => return self.reply_refusal(verb, 201, "InvalidAnchor", m, ExitCode::Usage, vec![]),
        };
        if cut.as_ref().and_then(|id| self.anchor_at(id)).is_none() {
            return self.reply_refusal(verb, 201, "UnknownAnchor", "Screen requires a committed cut.", ExitCode::DomainLaw, vec![]);
        }
        let reply = self.handle_ratebase_screen(session, args);
        // A fully source-bound incomplete return calculation is itself useful
        // packet evidence. Retain its missing constructions so packet.prepare
        // can produce the required refused disposition. An explicit rank
        // request, hidden population or unverified input still writes nothing.
        let retained_incomplete_return = recipe == "ror_interval"
            && reply.exit == ExitCode::DomainLaw
            && reply.envelope.refusal().is_some_and(|refusal| refusal.code() == 270)
            && reply.envelope.data().get("source_evidence_schema").and_then(JsonValue::as_str)
                == Some("fpline.ror-source/1")
            && reply.envelope.data().get("eligibility").and_then(JsonValue::as_str)
                == Some("refused_incomplete")
            && !matches!(args.get("rank"), Some(JsonValue::Bool(true)));
        if reply.exit != ExitCode::Ok && !retained_incomplete_return {
            return Self::screen_refusal_with_data(verb, reply, BTreeMap::new());
        }
        let is_source_screen = reply.envelope.data().contains_key("source_evidence_schema");
        // An allowed older projection may serve a different retained input
        // anchor. Archive the cut actually evaluated, independently of the
        // current CELL-SCR write witness and the caller's requested anchor.
        let cut = if is_source_screen {
            let Some(served) = reply.envelope.data().get("input_anchor").and_then(JsonValue::as_str) else {
                return self.source_screen_unavailable(session, verb, recipe);
            };
            Some(served.to_owned())
        } else { cut };
        let Some(anchor) = cut.as_ref().and_then(|id| self.anchor_at(id)) else {
            return self.source_screen_unavailable(session, verb, recipe);
        };
        let cut_digest = anchor.digest().to_hex();
        let filing_head = anchor.contexts.get(&ContextId::CellFil).copied();
        let witness = match self.screen_head_witness(session, verb, args) {
            Ok(witness) => witness,
            Err(refusal) => return *refusal,
        };
        let current_screen_head = self.ledger.head(ContextId::CellScr);
        if witness.expected_seq != current_screen_head.seq || witness.expected_digest != current_screen_head.digest {
            return self.reply_refusal_for(Some(session), Some("CELL-SCR"), verb, 561, "StaleAnchor",
                "Refresh the CELL-SCR write witness from a retained current anchor.", ExitCode::Conflict, vec![]);
        }
        let mut data = reply.envelope.data().clone();
        // Source-backed clause screens commit exact verified excerpts in the
        // standard untrusted channel. Earlier screen bodies omitted the
        // envelope's empty default array and retain their existing identity.
        if !(is_source_screen && matches!(recipe, "rev_cos" | "ceiling")) { data.remove("untrusted"); }
        data.insert("recipe".into(), JsonValue::string(recipe));
        data.insert("company_id".into(), JsonValue::string(cid));
        data.insert("report_year".into(), JsonValue::unsigned(year));
        data.insert("cut_anchor_id".into(), JsonValue::string(&anchor.anchor_id));
        data.insert("cut_anchor_digest".into(), JsonValue::string(cut_digest));
        data.insert("write_key_digest".into(), JsonValue::string(hash(key.as_bytes()).to_hex()));
        data.insert("cell_fil_seq".into(), JsonValue::unsigned(filing_head.map_or(0, |head| head.seq)));
        if is_source_screen {
            // The archive commits immutable calculation evidence. Current
            // disclosure metadata belongs to the response, not its identity.
            data.remove("disclosure_policy_epoch");
            data.remove("disclosure_policy_digest");
        }
        let screen_bytes = match json::encode(&JsonValue::Object(data.clone())) {
            Ok(b) => b,
            Err(e) => return self.reply_refusal_for(Some(session), Some("CELL-SCR"), verb, 542, "EncodeFailed", &e.to_string(), ExitCode::Degraded, vec![]),
        };
        let evidence = match self.record_time_for_write(session, ContextId::CellScr, verb) {
            Ok(evidence) => evidence,
            Err(reply) => return *reply,
        };
        if is_source_screen
            && self.reproject_source_screen_archive(session, &data, &screen_bytes, None).is_none()
        {
            return self.source_screen_unavailable(session, verb, recipe);
        }
        let declaration = if is_source_screen && matches!(recipe, "keystone" | "cross_schedule_fuel" | "pct" | "rev_cos" | "ceiling") {
            let Some(bytes) = self.screen_declaration_bytes(session, &data) else {
                return self.source_screen_unavailable(session, verb, recipe);
            };
            Some(bytes)
        } else { None };
        let (cas_manifest, _) = match self.cas.put_bytes(&screen_bytes) {
            Ok(m) => m,
            Err(e) => return self.reply_refusal_for(Some(session), Some("CELL-SCR"), verb, 542, "CasWriteFailed", &e.to_string(), ExitCode::Degraded, vec![]),
        };
        let screen_id = format!("rsc_{}", &cas_manifest.root.to_hex()[..16]);
        let mut ledger_data = data.clone();
        crate::daemon::insert_idem_fields(&mut ledger_data, &key, &req_digest, &session.principal_id, &screen_id, None);
        let payload = match json::encode(&JsonValue::Object(ledger_data)) {
            Ok(bytes) => bytes,
            Err(e) => return self.reply_refusal_for(Some(session), Some("CELL-SCR"), verb, 542, "EncodeFailed", &e.to_string(), ExitCode::Degraded, vec![]),
        };
        let refs = if is_source_screen {
            let Some(refs) = crate::ror_compute::return_evidence_refs(&data) else {
                return self.source_screen_unavailable(session, verb, recipe);
            };
            refs
        } else {
            filing_head.filter(|head| head.seq != 0).map(|head| ContextRef {
                context: ContextId::CellFil, seq: head.seq, digest: head.digest,
            }).into_iter().collect()
        };
        let head = self.ledger.head(ContextId::CellScr);
        let delta = DeltaRecord {
            subject: screen_id.clone(),
            kind: "screen.ratebase".into(),
            lane: "operator".into(),
            cas_root: Some(cas_manifest.root),
            refs,
            payload,
        };
        let mut deltas = vec![delta];
        if let Some(bytes) = declaration {
            deltas.push(crate::fuel_compute::declaration::record(&screen_id, bytes));
        }
        let scr_writer = self.ledger.writer_owner(ContextId::CellScr).unwrap_or("fplined-CELL-SCR").to_owned();
        let receipt = match self.ledger.append_batch(
            ContextId::CellScr,
            format!("batch-scr-{}", head.seq + 1),
            &scr_writer,
            "m0-dev",
            self.stack_lock_digest,
            DurabilityClass::Durable,
            deltas,
            vec![witness],
            Some(evidence),
        ) {
            Ok(r) => r,
            Err(e) => return self.screen_append_refusal(session, verb, e),
        };
        let _ = self.supervisor.record_verified_commit(ContextId::CellScr.as_str(), receipt.seq);
        self.idempotency.record_committed_in_memory(StoredIdempotencyRecord {
            key, request_digest: req_digest, origin_principal: session.principal_id.clone(),
            status_ref: screen_id.clone(), outcome_json: String::new(),
        });
        if let Err(e) = self.publish_current_anchor_with_evidence(evidence).and_then(|_| self.idempotency.persist()) {
            return self.reply_refusal_for(Some(session), Some("CELL-SCR"), verb, 505, "Indeterminate", &format!("CELL-SCR committed seq {} ({screen_id}) but publication failed: {e}", receipt.seq), ExitCode::Indeterminate, vec![]);
        }
        data.insert("already_prepared".into(), JsonValue::Bool(false));
        data.insert("screen_id".into(), JsonValue::string(&screen_id));
        data.insert("cell_scr_seq".into(), JsonValue::unsigned(receipt.seq));
        data.insert("screen_cas_blake3".into(), JsonValue::string(cas_manifest.root.to_hex()));
        self.reply_ok(verb, cut, data, format!("{} (recorded {screen_id})", reply.human))
    }

    /// Resolve the retained carrier-year declaration and actual filing/legal inputs.
    #[cfg(feature = "m0")]
    fn run_rev_cos_screen(&self, session: &VerifiedSession, args: &BTreeMap<String, JsonValue>, verb: &str) -> ServiceReply {
        if args.get("mapping_id").is_some_and(|v| !matches!(v, JsonValue::Null)) {
            return self.run_admitted_rev_cos(session, args, verb);
        }
        if self.filing_reads.is_none() && args.keys().all(|k| k == "recipe") {
            return self.reply_refusal_for(Some(session), Some("CELL-SCR"), verb, 272, "RateBasisJoinMissing", "No admitted BD-081 Page 700 mapping and RateBasis evidence are available at this cut.", ExitCode::DomainLaw, vec![]);
        }
        self.run_rev_cos_source_screen(session, args, verb)
    }

    /// Page 700 cost-of-service screen recipe wired to `fpline-cos::Page700Line` + `fpline-money`.
    #[cfg(feature = "m0")]
    fn run_page700_cos_screen(&self, session: &VerifiedSession, args: &BTreeMap<String, JsonValue>, verb: &str) -> ServiceReply {
        if args.get("rules_id").is_some_and(|v| !matches!(v, JsonValue::Null)) {
            return self.run_admitted_page700_cos(session, args, verb);
        }
        // No amounts typed in: read them from the filings already stored.
        let given = |key: &str| args.get(key).is_some_and(|v| !matches!(v, JsonValue::Null));
        if (given("year") || given("company_id"))
            && !args.keys().any(|key| key.starts_with("line") && key.ends_with("_cents") && given(key))
        {
            return self.run_page700_from_filings(session, args, verb);
        }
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

    /// Preserve computed diagnostics when a keyed screen cannot be recorded.
    #[cfg(feature = "m0")]
    fn run_rm26_6_screen(&self, args: &BTreeMap<String, JsonValue>, verb: &str) -> ServiceReply {
        use fpline_forecast::m0_register::{M0RegisterError, RM26_6_ADDER_MILLIONTHS, compute_ceiling_hundredths_cent, compute_rm26_6_multiplier_millionths};
        let p_i128 = |k: &str| fpline_envelope::wire_args::parse_strict_i128_field(args, k);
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
        if args.contains_key("registration_ids") {
            return self.forecast_population(session, args, verb);
        }
        let bad = |m: &str| self.reply_refusal(verb, 201, "InvalidArg", m, ExitCode::Usage, vec![]);
        if args.get("baseline").is_some_and(|row|
            ["schema", "manifest_digest", "series_digest", "series_available_at", "ytd_available_at"]
                .iter().any(|k| row.get(k).is_some())) {
            if args.len() != 2 || !args.contains_key("cards") {
                return bad("A T-1 preview requires only cards and baseline.");
            }
            let cmp = match forecast_comparators::Comparison::read(args) {
                Ok(value) => value, Err(error) => return self.comparator_refusal(verb, error),
            };
            let card = cmp.prepared.card();
            if !self.anchor_at(&card.anchor_id).is_some_and(|anchor|
                anchor.record_time.supported().available_by(Instant::from_unix_seconds(card.cutoff_unix_secs)))
                || !self.observe_record_time().is_ok_and(|now|
                    card.cutoff_unix_secs <= now.supported().earliest().unix_seconds()) {
                return self.comparator_refusal(verb, comparators::ComparatorError::Lookahead);
            }
            if let Err(reply) = cmp.verify_series(self, session, verb) { return *reply; }
            return self.reply_ok(verb, Some(card.anchor_id.clone()), BTreeMap::from([
                ("baseline_bundle".into(), cmp.view(Some(&self.lane_secret))),
                ("evaluation_scope".into(), JsonValue::string("t1_comparator_preview")),
                ("counted_eligible".into(), JsonValue::Bool(false)),
            ]), "three T-1 comparator arms at the requested cut".into());
        }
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
        let def_anc = self.latest_anchor_id.clone().unwrap_or_else(|| "anc_0000000000000000".into());
        let raw_req = match json::encode(&JsonValue::Object(args.clone())) { Ok(b) => b, Err(e) => return bad(&format!("encode args: {e}")) };
        let parsed = match fpline_filing::vault_codec::decode_real_lane_request_json(&raw_req, &def_anc) { Ok(p) => p, Err(m) => return bad(&m) };
        let mut reg = CohortRegistry::new();
        let mut frozen_by_key: BTreeMap<String, RealLaneQuestion> = BTreeMap::new();
        for c in parsed.cards {
            match forecast_comparators::card(c).and_then(|card| reg.admit(card)) {
                Ok(fr) => { frozen_by_key.insert(fr.card_key.clone(), fr); }
                Err(e) => return rl_err(e),
            }
        }
        for ex in parsed.exclusions {
            let sec = if ex.sector == "oil" { RealLaneSector::Oil } else { RealLaneSector::Gas };
            if let Err(e) = reg.record_exclusion(CohortExclusion { internal_cid: ex.internal_cid, sector: sec, reason: ex.reason, evidence_digest: ex.evidence_digest }) { return rl_err(e); }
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
        if let Some(bm) = parsed.baseline {
            let Some(card) = frozen_by_key.get(&bm.card_key) else { return bad("baseline card_key not in admitted cards."); };
            let hist: Vec<HistoricalObservation> = bm.history.into_iter().map(|h| HistoricalObservation { year: h.year, value_minor: h.value_minor, fact_id: h.fact_id, fact_digest: h.fact_digest, published_at_unix_secs: h.published_at_unix_secs }).collect();
            let recipe = ComparatorRecipe { recipe_id: bm.recipe_id, index_ref: bm.index_ref, index_multiplier_millionths: bm.index_multiplier_millionths, persistence_rule: bm.persistence_rule, climatology_window_years: bm.climatology_window_years, min_clim_history_years: bm.min_clim_history_years, anchor_id: card.anchor_id.clone(), cutoff_unix_secs: card.cutoff_unix_secs };
            let bundle = match evaluate_baseline_arms(card, &recipe, &hist) { Ok(b) => b, Err(e) => return rl_err(e) };
            let blinded = match card.public_render(&self.lane_secret) { Ok(p) => p.card_id, Err(e) => return rl_err(e) };
            let arms_obj: BTreeMap<String, JsonValue> = bundle.arms.into_iter().map(|(k, v)| (k.as_str().to_owned(), match v {
                ArmOutcome::Forecast { value_minor, source_years, .. } => JsonValue::Object(BTreeMap::from([("status".into(), JsonValue::string("forecast")), ("value_minor".into(), JsonValue::string(value_minor.to_string())), ("source_years".into(), JsonValue::Array(source_years.into_iter().map(|y| JsonValue::unsigned(u64::from(y))).collect()))])),
                ArmOutcome::InsufficientHistory { observed_periods, required_periods } => JsonValue::Object(BTreeMap::from([("status".into(), JsonValue::string("insufficient_history")), ("observed_periods".into(), JsonValue::unsigned(observed_periods as u64)), ("required_periods".into(), JsonValue::unsigned(required_periods as u64))])),
                ArmOutcome::MissingIndex { observed_periods } => JsonValue::Object(BTreeMap::from([("status".into(), JsonValue::string("missing_index")), ("observed_periods".into(), JsonValue::unsigned(observed_periods as u64))])),
            })).collect();
            let mut bh = fpline_core::hash::Hasher::new();
            bh.update(b"fpline.real_lane.blinded_bundle.v1\0"); bh.update(&self.lane_secret); bh.update(bundle.bundle_digest.as_bytes());
            data.insert("baseline_bundle".into(), JsonValue::Object(BTreeMap::from([("card_id".into(), JsonValue::string(blinded)), ("recipe_digest".into(), JsonValue::string(bundle.recipe_digest.to_hex())), ("bundle_digest".into(), JsonValue::string(bh.finalize().to_hex())), ("arms".into(), JsonValue::Object(arms_obj))])));
        }
        if !parsed.schedules.is_empty() {
            let mut svs = Vec::with_capacity(parsed.schedules.len());
            for rs in parsed.schedules {
                let fam = match rs.family.as_str() { "early_q1" => ForecastFamily::EarlyQ1, "calendar_2027" => ForecastFamily::Calendar2027, _ => ForecastFamily::T1Nowcast };
                let sc = match rs.scoring_claim.as_str() { "central_interval_winkler" => ScoringClaimKind::CentralIntervalWinkler, "full_law_crps" => ScoringClaimKind::FullLawCrps, "binary_brier_log" => ScoringClaimKind::BinaryBrierLog, _ => ScoringClaimKind::EndpointOnlyCrps };
                let v = match classify_pre_period_forecast(&ScheduledFilingForecast { schedule_key: rs.schedule_key, family: fam, card_id: rs.card_id, target_start_unix_secs: rs.target_start_unix_secs, earliest_public_disclosure_unix_secs: rs.earliest_public_disclosure_unix_secs, information_cutoff_unix_secs: rs.information_cutoff_unix_secs, scoring_claim: sc, receipt_unix_secs: rs.receipt_unix_secs, is_synthetic_receipt: rs.is_synthetic_receipt, commitment_digest: rs.commitment_digest }) { Ok(v) => v, Err(e) => return rl_err(e) };
                svs.push(JsonValue::Object(BTreeMap::from([
                    ("entry_id".into(), JsonValue::string(&v.entry_id)),
                    ("disposition".into(), JsonValue::string(format!("{:?}", v.disposition))),
                    ("timing_candidate".into(), JsonValue::Bool(v.timing_candidate())),
                    ("receipt_authentication".into(), JsonValue::string("not_verified")),
                    ("counted_eligible".into(), JsonValue::Bool(false)),
                    ("refusal_code".into(), v.refusal_code.map_or(JsonValue::Null, |c| JsonValue::unsigned(u64::from(c)))),
                    ("digest".into(), JsonValue::string(v.digest.to_hex())),
                ])));
            }
            data.insert("schedule_verdicts".into(), JsonValue::Array(svs));
            data.insert("evaluation_scope".into(), JsonValue::string("schedule_diagnostic"));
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
        let explicit = match args.get("as_of_unix") {
            None | Some(JsonValue::Null) => None,
            Some(_) => match crate::daemon::parse_strict_i64_field(args, "as_of_unix") {
                Some(value) => Some(value),
                None => return self.reply_refusal(verb, 201, "InvalidTimestamp",
                    "as_of_unix must be a canonical integer.", ExitCode::Usage, vec![]),
            },
        };
        // Do not attach a newer ledger to an older anchor. Publication time
        // bounds what the calendar may show even when the clock is ahead.
        let Some(anchor) = self.latest_anchor_id.as_deref().and_then(|id| self.anchor_at(id))
            .filter(|a| a.contexts.get(&ContextId::CellDec).copied().unwrap_or(ContextHead::GENESIS)
                == self.ledger.head(ContextId::CellDec))
        else {
            return self.reply_refusal_for(Some(session), Some("CELL-DEC"), verb, 561, "StaleAnchor",
                "A retained anchor covering the current decision ledger is required.", ExitCode::Conflict, vec![]);
        };
        let horizon = anchor.record_time.supported().earliest().unix_seconds();
        let cut = match explicit {
            Some(value) if value > horizon => return self.reply_refusal(verb, 208, "AvailabilityLookahead",
                "The requested time exceeds the supported calendar cut.", ExitCode::DomainLaw, vec![]),
            Some(value) => value,
            None => match self.observe_record_time() {
                Ok(now) if now.supported().latest().unix_seconds() >= horizon =>
                    now.supported().earliest().unix_seconds().min(horizon),
                _ => return self.reply_refusal_for(Some(session), Some("CELL-DEC"), verb, 542, "ClockUnavailable",
                    "Cannot establish calendar time. Supply an explicit as_of_unix within the retained cut.",
                    ExitCode::Degraded, vec![]),
            },
        };
        let cal = match self.replay_position_events() { Ok(c) => c, Err(m) => return self.reply_refusal_for(Some(session), Some("CELL-DEC"), verb, 542, "LedgerCorrupt", &m, ExitCode::Degraded, vec![]) };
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
    pub(crate) fn screen_refusal_with_data(verb: &str, reply: ServiceReply, data: BTreeMap<String, JsonValue>) -> ServiceReply {
        reply.map_screen(|spec| {
            spec.verb = verb.to_owned();
            spec.data.extend(data);
        })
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
        if ka_id == "KA-RB-01R" && ["mapping_id", "workpaper_id", "company_id", "comparison_digest", "history_id"]
            .iter().any(|key| args.contains_key(*key))
        {
            return self.run_lineage_known_answer(session, args, verb);
        }
        if ka_id != "KA-RB-01R" && (args.contains_key("workpaper_id") || args.contains_key("comparison_digest") || args.contains_key("history_id")) {
            return self.reply_refusal(verb, 201, "InvalidLineageSelection",
                "Workpaper and lineage digest selectors require KA-RB-01R.", ExitCode::Usage, vec![]);
        }
        if (args.contains_key("company_id") || args.contains_key("report_year"))
            && !matches!(ka_id, "KA-RB-04" | "KA-MEAS-02")
        {
            return self.reply_refusal(verb, 201, "InvalidKnownAnswerMember",
                "Only a Page 520 census accepts a company and reporting year.", ExitCode::Usage, vec![]);
        }
        let oracle = match optional_opt_str_arg(args, "oracle") { Ok(v) => v, Err(message) => return self.reply_refusal(verb, 201, "InvalidOracle", message, ExitCode::Usage, vec![]) };
        let index_year = match args.get("index_year") {
            None | Some(JsonValue::Null) => None,
            Some(value) => match json_u64(value).filter(|year| (1995..=2100).contains(year)) {
                Some(y) => Some(y),
                None => return self.reply_refusal(verb, 201, "InvalidIndexYear", "index_year must be a four-digit year in 1995..=2100.", ExitCode::Usage, vec![]),
            },
        };
        if args.contains_key("stage") && ka_id != "KA-RB-02" {
            return self.reply_refusal(verb, 201, "InvalidKnownAnswerStage",
                "stage is supported only for KA-RB-02.", ExitCode::Usage, vec![]);
        }
        // A gate describes a run, not the operands of a requested comparison.
        // In particular a KA-RB-02 receipt does not establish an index year.
        // Route status inquiries through gate.show + gate.check (Q-RATES-06).
        if ka_id == "KA-RB-01"
            && !(args.get("manifest_id").is_some_and(|v| !matches!(v, JsonValue::Null))
                && args.get("mapping_id").is_some_and(|v| !matches!(v, JsonValue::Null)))
            && (self.filing_reads.is_some() || matches!(oracle.as_deref(), Some("nopr" | "final")))
        {
            return self.run_rm26_known_answer(session, args, verb);
        }
        if ka_id == "KA-RB-02"
            && (self.filing_reads.is_some()
                || args.contains_key("stage")
                || (index_year.is_some()
                    && !args.contains_key("prior_units")
                    && !args.contains_key("multiplier_millionths")))
        {
            let stage = match args.get("stage") {
                None | Some(JsonValue::Null) => Some("multipliers"),
                Some(value) => value.as_str(),
            };
            return match stage {
                Some("movements") => self.run_index_known_answer(session, args, verb),
                Some("historical") => self.run_notice_history_known_answer(session, args, verb),
                Some("multipliers") => {
                    let mut notice_args = args.clone();
                    notice_args.remove("stage");
                    self.run_notice_known_answer(session, &notice_args, verb)
                }
                _ => self.reply_refusal(verb, 201, "InvalidKnownAnswerStage",
                    "KA-RB-02 stage must be multipliers, movements or historical.", ExitCode::Usage, vec![]),
            };
        }
        if ka_id == "KA-RB-03" && self.filing_reads.is_some() {
            return self.run_keystone_known_answer(session, args, verb);
        }
        if (ka_id == "KA-MEAS-02") || (ka_id == "KA-RB-04" && self.filing_reads.is_some()) {
            return self.run_frozen_page520(session, args, verb);
        }
        const PRODUCERS: [(&str, &str); 6] = [
            ("KA-RB-01", "pinned proposed/final workpapers and independent replay receipts from BD-076 and BD-060"),
            ("KA-RB-01R", "BD-077's Form 6 lineage replay and independently verified Kahn workpaper receipts"),
            ("KA-RB-02", "pinned effective-index and comparable-basis inputs with independent ceiling and PCT receipts from BD-078, BD-079 and BD-062"),
            ("KA-RB-03", "BD-080's pinned Keystone reconciliation and independently bound CER and filing receipts"),
            ("KA-RB-04", "BD-083's frozen Page 520 census and independent snapshot, linkbase and denominator receipts"),
            ("KA-RB-GAS", "BD-086's Form 2 Page 520/320 gas cost-of-service and fuel replay receipts"),
        ];
        if let Some((_, requirement)) = PRODUCERS.iter().find(|(id, _)| *id == ka_id) {
            if ka_id == "KA-RB-01" && args.get("manifest_id").is_some_and(|v| !matches!(v, JsonValue::Null)) && args.get("mapping_id").is_some_and(|v| !matches!(v, JsonValue::Null)) {
                let inner = self.run_workpaper_kahn_screen(session, args, verb);
                if inner.exit != ExitCode::Ok { return inner; }
                let mut data = inner.envelope.data().clone();
                data.insert("ka_id".into(), JsonValue::string(ka_id));
                data.insert("status".into(), JsonValue::string("screen_comparison_not_gate_receipt"));
                if let Some(ref o) = oracle { data.insert("oracle".into(), JsonValue::string(o)); }
                if let Some(iy) = index_year { data.insert("index_year".into(), JsonValue::unsigned(iy)); }
                return self.reply_ok(verb, inner.envelope.anchor().map(ToOwned::to_owned).or_else(|| self.latest_anchor_id.clone()), data, format!("{ka_id} screen comparison (not a gate receipt)"));
            }
            let mut detail = format!("{ka_id} requires {requirement}. Inspect recorded evidence with fpline gate show {ka_id}.");
            if let Some(ref o) = oracle { detail.push_str(&format!(" (oracle filter: {o})")); }
            if let Some(iy) = index_year { detail.push_str(&format!(" (index_year: {iy})")); }
            return self.reply_refusal_for(Some(session), Some("CELL-SCR"), verb, 270, "IndependentReceiptRequired", &detail, ExitCode::DomainLaw, vec![]);
        }
        let installed = PRODUCERS.map(|(id, _)| id).join(", ");
        self.reply_refusal(verb, 201, "UnknownKnownAnswer", &format!("Choose an installed M0 known answer: {installed}."), ExitCode::Usage, vec![])
    }

    #[cfg(feature = "m0")]
    fn run_page520_census_screen(&self, session: &VerifiedSession, args: &BTreeMap<String, JsonValue>, verb: &str) -> ServiceReply {
        if args.get("census_id").is_some_and(|v| !matches!(v, JsonValue::Null)) {
            return self.run_admitted_page520_census_screen(session, args, verb);
        }
        use fpline_filing::w26_bridge::{ParsedInlineFiledDth as PD, decode_inline_census_args_json};
        use fpline_ratebase::census::{CensusKey, CensusPins, FiledDth, Page520Filing, run_page520};
        let Ok(raw) = json::encode(&JsonValue::Object(args.clone())) else {
            return self.reply_refusal(verb, 201, "InvalidCensusArgs", "cannot encode census args.", ExitCode::Usage, vec![]);
        };
        let parsed = match decode_inline_census_args_json(&raw) {
            Ok(v) => v,
            Err((code, title, msg)) => return self.reply_refusal(verb, code, title, &msg, if code == 270 { ExitCode::DomainLaw } else { ExitCode::Usage }, vec![]),
        };
        let map_dth = |d: PD| match d { PD::Absent => FiledDth::Absent, PD::Nil { fact } => FiledDth::Nil { fact }, PD::Value { dth, fact } => FiledDth::Value { dth, fact } };
        let filings: Vec<Page520Filing> = parsed.rows.into_iter().map(|r| Page520Filing {
            key: CensusKey { cid: r.cid, year: r.year, system: r.system }, filing_id: r.filing_id, published: r.published,
            source: r.source, total_or_default_member: r.total_or_default_member,
            receipts_16: map_dth(r.receipts_16), deliveries_30: map_dth(r.deliveries_30),
            lauf_32: map_dth(r.lauf_32), filed_total_34: map_dth(r.filed_total_34),
        }).collect();
        let pins = CensusPins { snapshot: parsed.snapshot, linkbase: parsed.linkbase, tolerance_row: parsed.tolerance_row };
        let cut_inst = Instant::from_unix_seconds(parsed.cut_unix_secs);
        let res = match run_page520(&filings, cut_inst, pins) { Ok(v) => v, Err(e) => return self.reply_refusal(verb, 101, "CensusFailed", &format!("{e:?}"), ExitCode::DomainLaw, vec![]) };
        let tally_obj = |t: &fpline_ratebase::census::CensusTally| JsonValue::Object(BTreeMap::from([("matched".into(), JsonValue::unsigned(t.matched.len() as u64)), ("denominator".into(), JsonValue::unsigned(t.denominator.len() as u64))]));
        let mut data = BTreeMap::from([
            ("recipe".into(), JsonValue::string("census")), ("engine".into(), JsonValue::string("fpline-ratebase::census")),
            ("input_source".into(), JsonValue::string("caller_supplied")),
            ("independent_comparison".into(), JsonValue::Bool(false)),
            ("row_count".into(), JsonValue::unsigned(res.rows.len() as u64)), ("filed_arithmetic".into(), tally_obj(&res.filed_arithmetic)),
            ("complete_receipts".into(), tally_obj(&res.complete_receipts)), ("zero_fill_receipts".into(), tally_obj(&res.zero_fill_receipts)),
            ("missing_line_30_count".into(), JsonValue::unsigned(res.missing_line_30.len() as u64)), ("missing_line_32_count".into(), JsonValue::unsigned(res.missing_line_32.len() as u64)),
        ]);
        if let Some(pid) = match optional_opt_str_arg(args, "panel_id") { Ok(v) => v, Err(m) => return self.reply_refusal(verb, 201, "InvalidPanelId", m, ExitCode::Usage, vec![]) } {
            match self.compare_inline_filings_against_panel(session, verb, args, &filings, cut_inst, pins, &pid) {
                Ok(fc) => { data.insert("frozen_comparison".into(), fc); }
                Err(r) => return r,
            }
        }
        let has_panel = data.contains_key("frozen_comparison");
        self.reply_ok(
            verb,
            if has_panel { self.latest_anchor_id.clone() } else { None },
            data,
            format!(
                "page 520 census: {} rows, complete_receipts={}/{}",
                res.rows.len(),
                res.complete_receipts.matched.len(),
                res.complete_receipts.denominator.len()
            ),
        )
    }

    /// Caller-supplied D-11 arithmetic; this route admits no filing evidence.
    #[cfg(feature = "m0")]
    pub(crate) fn handle_ratebase_kahn(
        &self,
        session: &VerifiedSession,
        args: &BTreeMap<String, JsonValue>,
    ) -> ServiceReply {
        self.evaluate_ratebase_kahn(session, args, "ratebase.kahn")
    }

    /// Keep both successful diagnostics and refusals on the requested surface.
    #[cfg(feature = "m0")]
    fn evaluate_ratebase_kahn(
        &self,
        session: &VerifiedSession,
        args: &BTreeMap<String, JsonValue>,
        verb: &str,
    ) -> ServiceReply {
        if let Err(error) = self.sessions.require_role(session, ServiceRoleCap::OperatorRead) {
            return self.reply_auth_err(verb, &error);
        }
        match screen_diagnostics::compute_kahn(args) {
            Ok(diagnostic) => self.reply_ok(verb, None, diagnostic.data, diagnostic.human),
            Err(error) => self.reply_refusal(
                verb, error.code, error.title, &error.message, error.exit, vec![],
            ),
        }
    }

    /// `fpline forecast register` (`BD-038`): freezes a `ForecastRegistration`,
    /// blinds it with 256-bit OS entropy (`BLAKE3("fpline.fc.v1" || nonce || canonical_record_bytes)`),
    /// persists the private `0o600` reveal vault BEFORE appending to `CELL-FCST`, and enforces
    /// authorize-before-dedup idempotency.
    #[cfg(feature = "m0")]
    pub(crate) fn handle_forecast_register(&mut self, session: &VerifiedSession, args: &BTreeMap<String, JsonValue>, idem_key: Option<&str>) -> ServiceReply {
        use std::fs::File;
        use std::io::Read;

        if let Err(e) = self.sessions.require_role(session, ServiceRoleCap::FilingWrite) {
            return self.reply_auth_err("forecast.register", &e);
        }
        // A replay must not disclose an existing outcome after filing read access is lost.
        if args.contains_key("filing_facts")
            && let Err(error) = self.sessions.require_role(session, ServiceRoleCap::OperatorRead)
        {
            return self.reply_auth_err("forecast.register", &error);
        }
        if let Some(raw_k) = idem_key
            && let Some(world_seg) = raw_k.strip_prefix("fpline1:").and_then(|rest| rest.split(':').next())
            && let Ok(key_world) = WorldId::parse(world_seg)
            && &key_world != self.sessions.active_world()
        {
            return self.reply_refusal_for(
                Some(session),
                Some("CELL-FCST"),
                "forecast.register",
                305,
                "WorldMismatch",
                "Idempotency key world does not match the active service world.",
                ExitCode::Authorization,
                vec![],
            );
        }
        let scoped_key =
            idem_key.map(|k| scoped_idem_key(self.sessions.active_world(), &session.principal_id, k));
        if let Err(reply) = self.check_t1_identity(session, args, scoped_key.as_deref()) { return *reply; }
        let req_digest = match request_fingerprint(&session.principal_id, "forecast.register", args) {
            Ok(d) => d,
            Err(e) => {
                return self.reply_refusal("forecast.register", 201, "InvalidRequestPayload", &e, ExitCode::Usage, vec![]);
            }
        };
        if let Some(ref key) = scoped_key {
            match self.idempotency.check(key, &req_digest) {
                IdempotencyDecision::Replay(rec) => {
                    let Some(stored) = self.forecasts.get(&rec.status_ref).filter(|stored|
                        stored.committed && stored.registration.author_principal == session.principal_id)
                    else {
                        return self.reply_refusal_for(
                            Some(session), Some("CELL-FCST"), "forecast.register", 542, "ForecastEvidenceUnavailable",
                            "The replay key has no matching committed forecast opening.", ExitCode::Degraded, vec![],
                        );
                    };
                    // Recheck source rights at the frozen input cut before
                    // disclosing a cached registration outcome. A same-key
                    // replay cannot keep a revoked source view alive.
                    if let Err(reply) = self.verify_forecast_source_access(session, stored, "forecast.register") {
                        return *reply;
                    }
                    let data = match self.verified_registration_replay(stored, key, &req_digest) {
                        Ok(data) => data,
                        Err(error) => return self.reply_refusal_for(
                            Some(session), Some("CELL-FCST"), "forecast.register", 542, "ForecastEvidenceUnavailable",
                            &error, ExitCode::Degraded, vec![],
                        ),
                    };
                    let anchor = self.latest_anchor_id.clone();
                    return self.reply_ok(
                        "forecast.register",
                        anchor,
                        data,
                        format!("already prepared {} (unscored)", rec.status_ref),
                    );
                }
                IdempotencyDecision::Conflict { .. } => {
                    return self.reply_refusal_for(
                        Some(session),
                        Some("CELL-FCST"),
                        "forecast.register",
                        560,
                        "KeyConflict",
                        "Idempotency key already committed with a different forecast.register payload.",
                        ExitCode::Conflict,
                        vec![],
                    );
                }
                IdempotencyDecision::Fresh => {}
            }
        }

        if self.ledger.is_degraded(ContextId::CellFcst).is_some() {
            return self.reply_refusal_for(
                Some(session), Some("CELL-FCST"), "forecast.register", 542, "WriterDegraded",
                "CELL-FCST has an unresolved persistence fault; reconcile the retained ledger and reveal vault before retrying.",
                ExitCode::Degraded, vec![],
            );
        }

        let Some(question_id) = args.get("question_id").and_then(JsonValue::as_str) else {
            return self.reply_refusal("forecast.register", 201, "MissingQuestionId", "forecast register requires question_id.", ExitCode::Usage, vec![]);
        };
        let Some(respondent_id) = args.get("respondent_id").and_then(JsonValue::as_str) else {
            return self.reply_refusal("forecast.register", 201, "MissingRespondentId", "forecast register requires respondent_id.", ExitCode::Usage, vec![]);
        };
        let Some(target_start_unix_secs) = args
            .get("target_start_unix_secs")
            .and_then(json_u64)
            .and_then(|v| i64::try_from(v).ok())
        else {
            return self.reply_refusal("forecast.register", 201, "MissingTargetStart", "forecast register requires positive target_start_unix_secs.", ExitCode::Usage, vec![]);
        };
        let estimand_str = match optional_str_arg(args, "estimand", "observable") {
            Ok(s) => s,
            Err(m) => return self.reply_refusal("forecast.register", 201, "InvalidArg", m, ExitCode::Usage, vec![]),
        };
        let Some(estimand) = fpline_forecast::ForecastEstimand::parse(estimand_str) else {
            return self.reply_refusal("forecast.register", 201, "InvalidEstimand", "estimand must be observable|interventional|counterfactual.", ExitCode::Usage, vec![]);
        };
        let selectors = self.filing_reads.as_ref().map(|config|
            config.forecast_sources_for(&session.principal_id, question_id, respondent_id)).unwrap_or_default();
        // Keep historical, explicitly configured periods usable. A changed
        // start without a selector cannot opt out of a scheduled question.
        let scheduled = selectors.iter().any(|source| source.target.is_some())
            && !selectors.iter().any(|source| source.target.is_none()
                && source.target_start_unix_secs == target_start_unix_secs);
        if scheduled {
            if !selectors.iter().any(|source| source.target_start_unix_secs == target_start_unix_secs) {
                return self.reply_refusal("forecast.register", 608, "ForecastVerificationFailed",
                    "The filing period must match the frozen schedule.", ExitCode::Authorization, vec![]);
            }
            if let Some(raw) = args.get("source_digests")
                && !matches!(raw, JsonValue::Null)
                && !matches!(raw, JsonValue::Array(items) if items.is_empty()) {
                return self.reply_refusal("forecast.register", 208, "AvailabilityLookahead",
                    "Use filing facts available at the frozen anchor instead of external digests.",
                    ExitCode::DomainLaw, vec![]);
            }
            let input = args.get("resolution_policy");
            if input.and_then(|value| value.get("vintage")).and_then(JsonValue::as_str) != Some("first_published") {
                return self.reply_refusal("forecast.register", 221, "VintageUnspecified",
                    "The filing schedule requires first_published.", ExitCode::DomainLaw, vec![]);
            }
            if input.and_then(|value| value.get("information_cutoff_unix_secs")).and_then(json_u64)
                .is_some_and(|cut| cut >= target_start_unix_secs as u64) {
                return self.reply_refusal("forecast.register", 208, "AvailabilityLookahead",
                    "The information cutoff must precede the filing period.", ExitCode::DomainLaw, vec![]);
            }
        }
        if ["comparator_digest", "comparator_bundle", "comparator_inputs"].iter().any(|k| args.contains_key(*k)) {
            return self.reply_refusal("forecast.register", 201, "InvalidComparator",
                "Submit cards and baseline so the service can recompute the comparison.", ExitCode::Usage, vec![]);
        }
        let comparison = if args.contains_key("cards") || args.contains_key("baseline") {
            use fpline_forecast::real_lane::comparators::ComparatorError;
            let refuse = |error| self.comparator_refusal("forecast.register", error);
            if args.get("nowcast") != Some(&JsonValue::Bool(true)) {
                return refuse(ComparatorError::NowcastRequired);
            }
            if args.get("resolution_policy").and_then(|v| v.get("vintage")).and_then(JsonValue::as_str)
                != Some("first_published") {
                return refuse(ComparatorError::VintageUnspecified);
            }
            if args.contains_key("source_digests") { return refuse(ComparatorError::Lookahead); }
            match forecast_comparators::Comparison::read(args) {
                Ok(value) => {
                    if let Err(reply) = self.check_new_t1(session, args, idem_key, &value) { return *reply; }
                    Some(value)
                }
                Err(error) => return refuse(error),
            }
        } else { None };
        let policy = if let Some(input) = args.get("resolution_policy") {
            if args.contains_key("disclosure_search_rule") {
                return self.reply_refusal("forecast.register", 201, "AmbiguousDisclosureRule",
                    "Supply resolution_policy or disclosure_search_rule, not both.", ExitCode::Usage, vec![]);
            }
            match forecast_policy::read(input, self.sessions.active_world(), question_id,
                respondent_id, target_start_unix_secs, estimand, comparison.is_some())
            {
                Ok(rule) => Some(rule),
                Err(error) => return self.reply_refusal("forecast.register", error.refusal_code(),
                    "InvalidResolutionPolicy", &error.to_string(),
                    ExitCode::try_from(error.exit_code()).unwrap_or(ExitCode::Usage), vec![]),
            }
        } else { None };
        let disclosure_rule = match &policy {
            Some(rule) => rule.registration_binding(),
            None => match optional_str_arg(args, "disclosure_search_rule", "ferc.ecollection:earliest-public-filing") {
                Ok(value) if value.starts_with(fpline_forecast::resolved_score::RESOLUTION_RULE_PREFIX) => {
                    return self.reply_refusal("forecast.register", 201, "InvalidResolutionPolicy",
                        "Use resolution_policy to register a typed verification rule.", ExitCode::Usage, vec![]);
                }
                Ok(value) => value.to_owned(),
                Err(reason) => return self.reply_refusal("forecast.register", 201, "InvalidArg", reason, ExitCode::Usage, vec![]),
            },
        };
        let is_nowcast = match optional_bool_arg(args, "nowcast", false) {
            Ok(b) => b,
            Err(m) => return self.reply_refusal("forecast.register", 201, "InvalidArg", m, ExitCode::Usage, vec![]),
        };
        let law_kind = match optional_str_arg(args, "law_kind", "gaussian") {
            Ok(s) => s,
            Err(m) => return self.reply_refusal("forecast.register", 201, "InvalidArg", m, ExitCode::Usage, vec![]),
        };
        let parse_f64 = |key: &str| -> Result<fpline_core::CanonicalF64, String> {
            let s = args.get(key).and_then(JsonValue::as_str).ok_or_else(|| format!("{key} must be a finite decimal string"))?;
            let v: f64 = s.parse().map_err(|_| format!("{key} is not a valid f64"))?;
            fpline_core::CanonicalF64::new(v).map_err(|e| e.to_string())
        };

        if args.contains_key("measure_atoms") && law_kind != "mixture" {
            return self.reply_refusal("forecast.register", 617, "ImproperScoringRule",
                "measure_atoms requires a mixture report.", ExitCode::Authorization, vec![]);
        }
        if args.contains_key("law_points") && !matches!(law_kind, "discrete" | "quantiles" | "mixture") {
            return self.reply_refusal("forecast.register", 617, "ImproperScoringRule",
                "law_points requires a discrete, quantiles or mixture report.", ExitCode::Authorization, vec![]);
        }

        let law = match law_kind {
            "mixture" if args.contains_key("components") && !args.contains_key("law_points") => {
                let qty = match optional_str_arg(args, "quantity", "page700_cos") { Ok(v) => v, Err(m) => return self.reply_refusal("forecast.register", 201, "InvalidArg", m, ExitCode::Usage, vec![]) };
                let unit = match optional_str_arg(args, "unit", "USD") { Ok(v) => v, Err(m) => return self.reply_refusal("forecast.register", 201, "InvalidArg", m, ExitCode::Usage, vec![]) };
                let Ok(space) = fpline_forecast::QuantitySpace::new(qty, unit) else { return self.reply_refusal("forecast.register", 617, "ImproperScoringRule", "mixture registration requires valid quantity and unit.", ExitCode::Authorization, vec![]); };
                let Some(JsonValue::Array(raw_cs)) = args.get("components") else { return self.reply_refusal("forecast.register", 617, "ImproperScoringRule", "mixture registration requires non-empty `components` array.", ExitCode::Authorization, vec![]); };
                let p_f64 = |v: &JsonValue| match v { JsonValue::String(s) | JsonValue::Number(s) => s.trim().parse::<f64>().ok().and_then(|f| fpline_core::CanonicalF64::new(f).ok()), _ => None };
                let (mut comps, mut ws) = (Vec::with_capacity(raw_cs.len()), Vec::with_capacity(raw_cs.len()));
                for c in raw_cs {
                    let Some(w) = c.get("weight").and_then(&p_f64).and_then(|f| fpline_forecast::PositiveWeight::new(f).ok()) else { return self.reply_refusal("forecast.register", 617, "ImproperScoringRule", "each mixture component requires positive finite `weight`.", ExitCode::Authorization, vec![]); };
                    ws.push(w);
                    match c.get("kind").and_then(JsonValue::as_str) {
                        Some("atom") => {
                            let Some(val) = c.get("value").and_then(&p_f64) else { return self.reply_refusal("forecast.register", 617, "ImproperScoringRule", "atom component requires finite `value`.", ExitCode::Authorization, vec![]); };
                            comps.push(fpline_forecast::MixtureComponent::Atom(fpline_forecast::TargetValue::new(space.clone(), val)));
                        }
                        Some("gauss" | "gaussian") => {
                            let (Some(m), Some(sd)) = (c.get("mean").and_then(&p_f64), c.get("std_dev").and_then(&p_f64)) else { return self.reply_refusal("forecast.register", 617, "ImproperScoringRule", "gaussian component requires finite `mean` and positive `std_dev`.", ExitCode::Authorization, vec![]); };
                            let Ok(g) = fpline_forecast::TargetScale::new(fpline_forecast::TargetValue::new(space.clone(), sd)).and_then(|s| fpline_forecast::Gaussian::new(fpline_forecast::TargetValue::new(space.clone(), m), s)) else { return self.reply_refusal("forecast.register", 617, "ImproperScoringRule", "invalid gaussian mixture component parameters.", ExitCode::Authorization, vec![]); };
                            comps.push(fpline_forecast::MixtureComponent::Gaussian(g));
                        }
                        _ => return self.reply_refusal("forecast.register", 617, "ImproperScoringRule", "mixture component `kind` must be atom|gaussian.", ExitCode::Authorization, vec![]),
                    }
                }
                let mut declared_atoms = Vec::new();
                if let Some(JsonValue::Array(av)) = args.get("declared_atoms") {
                    for a in av {
                        let Some(v) = p_f64(a) else { return self.reply_refusal("forecast.register", 617, "ImproperScoringRule", "declared_atoms entries must be finite numbers.", ExitCode::Authorization, vec![]); };
                        declared_atoms.push(fpline_forecast::TargetValue::new(space.clone(), v));
                    }
                } else if args.get("declared_atoms").is_some_and(|v| !matches!(v, JsonValue::Null)) {
                    return self.reply_refusal("forecast.register", 617, "ImproperScoringRule", "declared_atoms must be a JSON array.", ExitCode::Authorization, vec![]);
                }
                let mixture = match fpline_forecast::GaussianMixture::new(comps, ws) { Ok(m) => m, Err(e) => return self.reply_refusal("forecast.register", 617, "ImproperScoringRule", &e.to_string(), ExitCode::Authorization, vec![]) };
                let measure = match fpline_forecast::DominatingMeasure::lebesgue_with_atoms(space, declared_atoms) { Ok(m) => m, Err(e) => return self.reply_refusal("forecast.register", 617, "ImproperScoringRule", &e.to_string(), ExitCode::Authorization, vec![]) };
                match fpline_forecast::ledger::RegisteredMixture::new(mixture, measure) {
                    Ok(rm) => fpline_forecast::RegisteredLaw::GaussianMixture(rm),
                    Err(e) => return self.reply_refusal("forecast.register", 617, "ImproperScoringRule", &e.to_string(), ExitCode::Authorization, vec![]),
                }
            }
            "discrete" | "quantiles" | "mixture" => {
                let quantity = optional_str_arg(args, "quantity", "page700_cos");
                let unit = optional_str_arg(args, "unit", "USD");
                let result = quantity.and_then(|q| unit.map(|u| (q, u)))
                    .map_err(str::to_owned)
                    .and_then(|(q, u)| fpline_forecast::QuantitySpace::new(q, u).map_err(|e| e.to_string()))
                    .and_then(|space| {
                        let encoding = forecast_record::PointEncoding::Decimal;
                        if law_kind == "mixture" {
                            forecast_mixture::read(space, args.get("law_points"), args.get("measure_atoms"), encoding)
                        } else {
                            forecast_record::table_law(law_kind, space, args.get("law_points"), encoding)
                        }
                    });
                match result {
                    Ok(law) => law,
                    Err(reason) => return self.reply_refusal("forecast.register", 617,
                        "ImproperScoringRule", &reason, ExitCode::Authorization, vec![]),
                }
            }
            "gaussian" => {
                let qty = match optional_str_arg(args, "quantity", "page700_cos") { Ok(v) => v, Err(m) => return self.reply_refusal("forecast.register", 201, "InvalidArg", m, ExitCode::Usage, vec![]) };
                let unit = match optional_str_arg(args, "unit", "USD") { Ok(v) => v, Err(m) => return self.reply_refusal("forecast.register", 201, "InvalidArg", m, ExitCode::Usage, vec![]) };
                let (Ok(space), Ok(mean), Ok(std_dev)) = (fpline_forecast::QuantitySpace::new(qty, unit), parse_f64("mean"), parse_f64("std_dev")) else { return self.reply_refusal("forecast.register", 617, "ImproperScoringRule", "gaussian registration requires valid quantity, unit, mean, and positive std_dev.", ExitCode::Authorization, vec![]); };
                fpline_forecast::RegisteredLaw::Gaussian { space, mean, std_dev }
            }
            "interval" => {
                let qty = match optional_str_arg(args, "quantity", "page700_cos") { Ok(v) => v, Err(m) => return self.reply_refusal("forecast.register", 201, "InvalidArg", m, ExitCode::Usage, vec![]) };
                let unit = match optional_str_arg(args, "unit", "USD") { Ok(v) => v, Err(m) => return self.reply_refusal("forecast.register", 201, "InvalidArg", m, ExitCode::Usage, vec![]) };
                let (Ok(space), Ok(lower), Ok(upper), Ok(alpha_raw)) = (fpline_forecast::QuantitySpace::new(qty, unit), parse_f64("lower"), parse_f64("upper"), parse_f64("alpha")) else { return self.reply_refusal("forecast.register", 617, "ImproperScoringRule", "interval registration requires valid quantity, unit, lower <= upper, and alpha in (0,1).", ExitCode::Authorization, vec![]); };
                let Ok(alpha) = fpline_forecast::Probability::new(alpha_raw) else { return self.reply_refusal("forecast.register", 617, "ImproperScoringRule", "alpha must lie strictly between 0 and 1.", ExitCode::Authorization, vec![]); };
                fpline_forecast::RegisteredLaw::CentralInterval { space, lower, upper, alpha }
            }
            "bernoulli" => {
                let ev_name = match optional_str_arg(args, "event", question_id) { Ok(v) => v, Err(m) => return self.reply_refusal("forecast.register", 201, "InvalidArg", m, ExitCode::Usage, vec![]) };
                let (Ok(event), Ok(p_raw)) = (fpline_forecast::EventSpace::new(ev_name), parse_f64("probability")) else { return self.reply_refusal("forecast.register", 617, "ImproperScoringRule", "bernoulli registration requires valid event and probability in [0,1].", ExitCode::Authorization, vec![]); };
                let Ok(probability) = fpline_forecast::Probability::new(p_raw) else { return self.reply_refusal("forecast.register", 617, "ImproperScoringRule", "probability must lie in [0, 1].", ExitCode::Authorization, vec![]); };
                fpline_forecast::RegisteredLaw::Bernoulli { event, probability }
            }
            _ => return self.reply_refusal("forecast.register", 201, "InvalidLawKind", "law_kind must be gaussian|interval|bernoulli|discrete|quantiles|mixture.", ExitCode::Usage, vec![]),
        };

        let frozen_anchor = if scheduled && let Some(rule) = &policy {
            let Some(source) = selectors.iter().find(|source| source.matches_rule(rule)) else {
                return self.reply_refusal("forecast.register", 608, "ForecastVerificationFailed",
                    "The source selection differs from the frozen schedule.", ExitCode::Authorization, vec![]);
            };
            if !source.accepts_law(&law) {
                return self.reply_refusal("forecast.register", 617, "ImproperScoringRule",
                    "An observable filing report must match the scheduled quantity, unit, law and primary score.",
                    ExitCode::Authorization, vec![]);
            }
            if self.forecast_logs.find(question_id, rule.time_policy).is_none() {
                return self.reply_refusal("forecast.register", 608, "ForecastTimePolicyUnavailable",
                    "The scheduled forecast requires an independently enrolled log.", ExitCode::Authorization, vec![]);
            }
            source.target.as_ref().map(|target| target.input_anchor.as_str())
        } else { None };
        let (anchor_id, source_digests, source_ref) = if !scheduled && args.contains_key("source_digests") && !args.contains_key("filing_facts") {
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
            let anchor_id = match optional_opt_str_arg(args, "as_of") {
                Ok(Some(id)) => {
                    if self.anchor_at(&id).is_none() {
                        return self.reply_refusal("forecast.register", 201, "UnknownAnchor", "Requested forecast anchor is not retained.", ExitCode::DomainLaw, vec![]);
                    }
                    id
                }
                Ok(None) => self.latest_anchor_id.clone().unwrap_or_else(|| "anc_0000000000000001".to_owned()),
                Err(m) => return self.reply_refusal("forecast.register", 201, "InvalidAsOf", m, ExitCode::Usage, vec![]),
            };
            (anchor_id, source_digests, None)
        } else {
            match self.forecast_input_cut(session, args, respondent_id, "forecast.register") {
                Ok(inputs) => inputs,
                Err(reply) => return *reply,
            }
        };
        if let Some(cut) = frozen_anchor && cut != anchor_id {
            return self.reply_refusal("forecast.register", 208, "AvailabilityLookahead",
                "Use the input anchor frozen in the filing schedule.", ExitCode::DomainLaw, vec![]);
        }
        if let Some(policy) = &policy {
            if self.forecast_logs.contains_question(question_id) {
                let native = self.forecast_logs.find(question_id, policy.time_policy);
                let next = self.ledger.head(ContextId::CellFcst).seq.saturating_add(1);
                let entrusted = match native {
                    Some(_) => crate::forecast_log::enrolled_before(self, question_id, policy.time_policy, next),
                    None => self.forecast_verifier.as_ref().is_some_and(|owner| owner.time_policy() == policy.time_policy),
                };
                if !entrusted {
                    return self.reply_refusal("forecast.register", 608, "ForecastTimePolicyUnavailable",
                        "The question has no enrolled authority for the selected time policy.", ExitCode::Authorization, vec![]);
                }
            }
            let cutoff = Instant::from_unix_seconds(policy.information_cutoff_unix_secs);
            if !self.anchor_at(&anchor_id).is_some_and(|anchor| anchor.record_time.supported().available_by(cutoff)) {
                if scheduled || comparison.is_some() {
                    return self.reply_refusal("forecast.register", 208, "AvailabilityLookahead",
                        "The input anchor must be available at the scheduled cutoff.", ExitCode::DomainLaw, vec![]);
                }
                return self.reply_refusal("forecast.register", 608, "ForecastInputCutMismatch",
                    "The retained input anchor must be available by the registered information cutoff.",
                    ExitCode::Authorization, vec![]);
            }
        }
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
            Err(e) => return self.reply_refusal("forecast.register", e.refusal_code(), "ForecastRegistrationRefused", &e.to_string(), ExitCode::try_from(e.exit_code()).unwrap_or(ExitCode::DomainLaw), vec![]),
        };

        let t1 = comparison.is_some();
        let reg = if let Some(cmp) = &comparison {
            if let Err(reply) = cmp.verify_series(self, session, "forecast.register") { return *reply; }
            match cmp.bind(reg) {
                Ok(bound) => bound,
                Err(error) => return self.comparator_refusal("forecast.register", error),
            }
        } else { reg };
        let evidence = match self.record_time_for_write(session, ContextId::CellFcst, "forecast.register") {
            Ok(evidence) => evidence,
            Err(reply) => return *reply,
        };
        if comparison.as_ref().is_some_and(|cmp|
            cmp.prepared.card().cutoff_unix_secs > evidence.supported().earliest().unix_seconds()) {
            return self.comparator_refusal("forecast.register", fpline_forecast::real_lane::comparators::ComparatorError::Lookahead);
        }
        if t1 && let Some(rule) = &policy && let Err(reply) = self.check_t1_policy(question_id,
            rule.time_policy, evidence.supported().earliest().unix_seconds(), evidence.supported().latest().unix_seconds()) {
            return *reply;
        }
        let mut nonce_bytes = [0u8; 32];
        if let Err(e) = File::open("/dev/urandom").and_then(|mut f| f.read_exact(&mut nonce_bytes)) { return self.reply_refusal_for(Some(session), Some("CELL-FCST"), "forecast.register", 542, "EntropyUnavailable", &format!("failed reading 256-bit blinding nonce from /dev/urandom: {e}"), ExitCode::Degraded, vec![]); }
        let Ok(nonce) = fpline_forecast::BlindingNonce::from_bytes(nonce_bytes) else { return self.reply_refusal_for(Some(session), Some("CELL-FCST"), "forecast.register", 542, "WeakNonce", "entropy check failed.", ExitCode::Degraded, vec![]); };
        let scoring = forecast_record::scoring_fields(&reg.law);
        let commitment = fpline_forecast::BlindedCommitment::commit(&reg, nonce);
        let reg_id = commitment.registration_id.clone();
        let commit_hex = commitment.commitment_digest.to_hex();

        // VAULT-BEFORE-LEDGER: persist the private 0o600 reveal vault BEFORE committing to CELL-FCST
        // so an interruption after ledger commit NEVER strands an unopenable blinded commitment!
        self.forecasts.insert(
            reg_id.clone(),
            StoredForecast {
                registration: reg,
                comparison,
                registrar_principal: session.principal_id.clone(),
                nonce,
                commitment: commitment.clone(),
                committed: false,
                resolved: false,
                resolution_digest: None,
            },
        );
        if let Err(e) = self.persist_forecast_vault() {
            self.forecasts.remove(&reg_id);
            return self.reply_refusal_for(Some(session), Some("CELL-FCST"), "forecast.register", 542, "VaultPersistFailed", &e, ExitCode::Degraded, vec![]);
        }
        let mut commit_map = BTreeMap::from([
            ("registration_id".into(), JsonValue::string(&reg_id)),
            ("commitment_digest".into(), JsonValue::string(&commit_hex)),
            ("anchor_id".into(), JsonValue::string(&anchor_id)),
            ("is_nowcast_at_issue".into(), JsonValue::Bool(is_nowcast)),
        ]);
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
        let data = Self::registration_data(&reg_id, &anchor_id, &commit_hex, cas_manifest.root, head.seq + 1, is_nowcast);
        let outcome_str = json::encode(&JsonValue::Object(data.clone()))
            .map(|b| String::from_utf8_lossy(&b).into_owned())
            .unwrap_or_default();
        if let Some(ref key) = scoped_key {
            crate::daemon::insert_idem_fields(&mut commit_map, key, &req_digest, &session.principal_id, &reg_id, Some(&outcome_str));
        }
        let delta_bytes = match json::encode(&JsonValue::Object(commit_map)) {
            Ok(b) => b,
            Err(e) => {
                self.forecasts.remove(&reg_id);
                let _ = self.persist_forecast_vault();
                return self.reply_refusal_for(Some(session), Some("CELL-FCST"), "forecast.register", 542, "EncodeFailed", &e.to_string(), ExitCode::Degraded, vec![]);
            }
        };
        let delta = DeltaRecord {
            subject: reg_id.clone(),
            kind: "forecast.commit".into(),
            lane: "operator".into(),
            cas_root: Some(cas_manifest.root),
            refs: source_ref.into_iter().collect(),
            payload: delta_bytes,
        };
        let witness = HeadWitness {
            context: ContextId::CellFcst,
            subject: "*".into(),
            expected_seq: head.seq,
            expected_digest: head.digest,
        };
        let fcst_writer = self.ledger.writer_owner(ContextId::CellFcst).unwrap_or("fplined-CELL-FCST").to_owned();
        let receipt = match self.ledger.append_batch(
            ContextId::CellFcst,
            format!("batch-fcst-{}", head.seq + 1),
            &fcst_writer,
            "m0-dev",
            self.stack_lock_digest,
            DurabilityClass::Durable,
            vec![delta],
            vec![witness],
            Some(evidence),
        ) {
            Ok(r) => r,
            Err(e) => {
                if matches!(&e, LedgerError::PersistenceFault { .. }) {
                    // Rename may already have published the commitment. Keep its only
                    // opening until authoritative recovery settles whether it committed.
                    return self.reply_refusal_for(
                        Some(session), Some("CELL-FCST"), "forecast.register", 505, "Indeterminate",
                        &format!("Forecast commitment publication is indeterminate; its private reveal is retained for recovery: {e}"),
                        ExitCode::Indeterminate, vec![],
                    );
                }
                self.forecasts.remove(&reg_id);
                let _ = self.persist_forecast_vault();
                return self.reply_refusal_for(Some(session), Some("CELL-FCST"), "forecast.register", 542, "LedgerAppendFailed", &e.to_string(), ExitCode::Degraded, vec![]);
            }
        };
        if let Some(stored) = self.forecasts.get_mut(&reg_id) {
            stored.committed = true;
        }
        let _ = self.supervisor.record_verified_commit(ContextId::CellFcst.as_str(), receipt.seq);
        if let Some(key) = scoped_key {
            self.idempotency.record_committed_in_memory(StoredIdempotencyRecord {
                key,
                request_digest: req_digest.clone(),
                origin_principal: session.principal_id.clone(),
                status_ref: reg_id.clone(),
                outcome_json: outcome_str,
            });
        }
        let new_anchor = match self.publish_current_anchor_with_evidence(evidence) {
            Ok(a) => a,
            Err(e) => {
                return self.reply_refusal_for(
                    Some(session), Some("CELL-FCST"), "forecast.register", 505, "Indeterminate",
                    &format!("CELL-FCST committed seq {} ({reg_id}) but anchor publish failed: {e}", receipt.seq),
                    ExitCode::Indeterminate, vec![],
                );
            }
        };
        if let Err(e) = self.idempotency.persist() {
            return self.reply_refusal_for(
                Some(session), Some("CELL-FCST"), "forecast.register", 505, "Indeterminate",
                &format!("CELL-FCST committed seq {} ({reg_id}) but idempotency persist failed: {e}", receipt.seq),
                ExitCode::Indeterminate, vec![],
            );
        }
        let mut data = data;
        if t1 {
            data.insert("request_digest".into(), JsonValue::string(req_digest));
        }
        data.extend(scoring);
        self.reply_ok("forecast.register", Some(new_anchor), data,
            format!("registered blinded forecast {reg_id} (commitment={}, receipt unverified, unscored)", &commit_hex[..12]))
    }

    /// `fpline forecast resolve` (`BD-038`/`BD-039`): enforces principal wall & idempotency,
    /// verifies blinded commitment opening + pinned pre-resolution proof bytes + `FPLINE-REF-608`,
    /// derives `Nowcast` automatically from `target_start_unix_secs`, evaluates exact BD-039
    /// proper scores, and appends a replayable resolution record to `CELL-FCST`.
    #[cfg(feature = "m0")]
    pub(crate) fn handle_forecast_resolve(
        &mut self,
        session: &VerifiedSession,
        args: &BTreeMap<String, JsonValue>,
        idem_key: Option<&str>,
    ) -> ServiceReply {
        let from_source = match self.forecast_from_source_mode(args) {
            Ok(value) => value,
            Err(reply) => return *reply,
        };
        if args.contains_key("correction") {
            return self.handle_forecast_correction(session, args, idem_key);
        }
        if let Err(e) = self.sessions.require_role(session, ServiceRoleCap::FilingWrite) {
            return self.reply_auth_err("forecast.resolve", &e);
        }
        let Some(reg_id) = args.get("registration_id").and_then(JsonValue::as_str) else {
            return self.reply_refusal("forecast.resolve", 201, "MissingRegistrationId", "forecast resolve requires registration_id.", ExitCode::Usage, vec![]);
        };
        let Some(stored) = self.forecasts.get(reg_id).filter(|stored| stored.committed) else {
            return self.reply_refusal("forecast.resolve", 201, "ForecastNotFound", "Unknown or unauthorized forecast registration_id.", ExitCode::DomainLaw, vec![]);
        };
        // A formerly privileged principal cannot replay another author's outcome
        // after losing its reviewer role. Record authorization precedes dedup.
        if stored.registration.author_principal != session.principal_id
            && !session.roles.contains(&ServiceRoleCap::RepairAdmin)
        {
            return self.reply_refusal("forecast.resolve", 201, "ForecastNotFound", "Unknown or unauthorized forecast registration_id.", ExitCode::DomainLaw, vec![]);
        }
        if let Err(reply) = self.verify_forecast_source_access(session, stored, "forecast.resolve") {
            return *reply;
        }
        if let Some(raw_k) = idem_key
            && let Some(world_seg) = raw_k.strip_prefix("fpline1:").and_then(|rest| rest.split(':').next())
            && let Ok(key_world) = WorldId::parse(world_seg)
            && &key_world != self.sessions.active_world()
        {
            return self.reply_refusal_for(
                Some(session),
                Some("CELL-FCST"),
                "forecast.resolve",
                305,
                "WorldMismatch",
                "Idempotency key world does not match the active service world.",
                ExitCode::Authorization,
                vec![],
            );
        }
        let scoped_key =
            idem_key.map(|k| scoped_idem_key(self.sessions.active_world(), &session.principal_id, k));
        let req_digest = match request_fingerprint(&session.principal_id, "forecast.resolve", args) {
            Ok(d) => d,
            Err(e) => {
                return self.reply_refusal("forecast.resolve", 201, "InvalidRequestPayload", &e, ExitCode::Usage, vec![]);
            }
        };
        if let Some(ref key) = scoped_key {
            match self.idempotency.check(key, &req_digest) {
                IdempotencyDecision::Replay(_) => {
                    let source_replay_anchor = if from_source {
                        match self.verify_forecast_source_resolution_replay(session, stored) {
                            Ok(anchor) => Some(anchor),
                            Err(reply) => return *reply,
                        }
                    } else { None };
                    let mut data = match self.verified_forecast_resolution_replay(reg_id, key, &req_digest) {
                        Ok(data) => data,
                        Err(error) => return self.reply_refusal_for(
                            Some(session), Some("CELL-FCST"), "forecast.resolve", 505, "Indeterminate",
                            &error, ExitCode::Indeterminate, vec![],
                        ),
                    };
                    if source_replay_anchor.is_some() {
                        // The source replay above reauthenticated this exact retained resolution.
                        data.insert("receipt_authentication".into(), JsonValue::string("independently_verified"));
                    }
                    data.insert("already_prepared".into(), JsonValue::Bool(true));
                    data.insert("status_ref".into(), JsonValue::string(reg_id));
                    let anchor = match source_replay_anchor {
                        Some(anchor) => anchor,
                        None => match self.current_forecast_anchor() {
                            Ok(anchor) => anchor,
                            Err(error) => return self.reply_refusal_for(
                                Some(session), Some("CELL-FCST"), "forecast.resolve", 505, "Indeterminate",
                                &error, ExitCode::Indeterminate, vec![],
                            ),
                        },
                    };
                    return self.reply_ok(
                        "forecast.resolve",
                        Some(anchor),
                        data,
                        format!("already resolved {reg_id} (replayed, unscored)"),
                    );
                }
                IdempotencyDecision::Conflict { .. } => {
                    return self.reply_refusal_for(
                        Some(session),
                        Some("CELL-FCST"),
                        "forecast.resolve",
                        560,
                        "KeyConflict",
                        "Idempotency key already committed with a different forecast.resolve payload.",
                        ExitCode::Conflict,
                        vec![],
                    );
                }
                IdempotencyDecision::Fresh => {}
            }
        }
        if self.ledger.is_degraded(ContextId::CellFcst).is_some() {
            return self.reply_refusal_for(
                Some(session), Some("CELL-FCST"), "forecast.resolve", 542, "WriterDegraded",
                "CELL-FCST has an unresolved persistence fault; reconcile the retained ledger and reveal vault before retrying.",
                ExitCode::Degraded, vec![],
            );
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
            let ev = match self.record_time_for_write(session, ContextId::CellFcst, "forecast.resolve") {
                Ok(evidence) => evidence,
                Err(reply) => return *reply,
            };
            let delta = DeltaRecord { subject: corr.registration_id.clone(), kind: "forecast.correction".into(), lane: "operator".into(), cas_root: Some(cas_m.root), refs: Vec::new(), payload: db };
            let witness = HeadWitness { context: ContextId::CellFcst, subject: "*".into(), expected_seq: head.seq, expected_digest: head.digest };
            let rec = match self.append_durable_delta(ContextId::CellFcst, "batch-fcst", delta, witness, ev) {
                Ok(r) => r,
                Err(e) => return self.reply_ledger_error(session, ContextId::CellFcst, "forecast.resolve", e),
            };
            if let Some(sf) = self.forecasts.get_mut(reg_id) { sf.resolution_digest = Some(corr.correction_digest); }
            let _ = self.persist_forecast_vault();
            if let Some(key) = scoped_key {
                self.idempotency.record_committed_in_memory(StoredIdempotencyRecord { key, request_digest: req_digest, origin_principal: session.principal_id.clone(), status_ref: reg_id.to_owned(), outcome_json: out_str });
            }
            let new_anchor = match self.publish_current_anchor_with_evidence(ev) {
                Ok(a) => a,
                Err(e) => return self.reply_refusal_for(Some(session), Some("CELL-FCST"), "forecast.resolve", 505, "Indeterminate", &format!("CELL-FCST committed seq {} (correction) but anchor publish failed: {e}", rec.seq), ExitCode::Indeterminate, vec![]),
            };
            if let Err(e) = self.idempotency.persist() {
                return self.reply_refusal_for(Some(session), Some("CELL-FCST"), "forecast.resolve", 505, "Indeterminate", &format!("CELL-FCST committed seq {} (correction) but idempotency persist failed: {e}", rec.seq), ExitCode::Indeterminate, vec![]);
            }
            return self.reply_ok("forecast.resolve", Some(new_anchor), out, format!("corrected forecast {reg_id} -> {}", corr.new_disposition.as_str()));
        }
        if stored.resolved { return self.reply_refusal_for(Some(session), Some("CELL-FCST"), "forecast.resolve", 560, "AlreadyResolved", "Forecast registration is already resolved.", ExitCode::Conflict, vec![]); }

        let source_resolution = if from_source {
            match self.forecast_source_resolution_args(session, stored, args) {
                Ok(value) => Some(value),
                Err(reply) => return *reply,
            }
        } else { None };
        let supplied_args = source_resolution.as_ref().map_or(args, |source| &source.args);
        let inherited = match self.forecast_resolution_args(stored, supplied_args) {
            Ok(value) => value, Err(reply) => return *reply,
        };
        let args = inherited.as_ref().unwrap_or(supplied_args);
        let Some(receipt_ts) = args.get("receipt_unix_secs").and_then(json_u64).and_then(|v| i64::try_from(v).ok()) else { return self.reply_refusal("forecast.resolve", 201, "MissingReceiptTime", "forecast resolve requires receipt_unix_secs.", ExitCode::Usage, vec![]); };
        let Some(disclosure_ts) = args.get("disclosure_unix_secs").and_then(json_u64).and_then(|v| i64::try_from(v).ok()) else { return self.reply_refusal("forecast.resolve", 201, "MissingDisclosureTime", "forecast resolve requires disclosure_unix_secs.", ExitCode::Usage, vec![]); };
        let receipt_kind_str = match optional_str_arg(args, "receipt_kind", "rfc3161_tsa") { Ok(v) => v, Err(m) => return self.reply_refusal("forecast.resolve", 201, "InvalidArg", m, ExitCode::Usage, vec![]) };
        let late = |why: &str| self.reply_refusal("forecast.resolve", 608, "LateRegistration", why, ExitCode::Authorization, vec![]);
        let Some(trust_hex) = args.get("trust_anchor_digest").and_then(JsonValue::as_str) else { return late("FPLINE-REF-608: forecast resolve requires 64-hex pinned trust_anchor_digest."); };
        let Ok(trust_anchor_digest) = fpline_core::Digest::parse_hex(trust_hex.trim()) else { return late("FPLINE-REF-608: trust_anchor_digest must be a 64-character hex digest."); };
        let Some(proof_hex) = args.get("proof_hex").and_then(JsonValue::as_str) else { return late("FPLINE-REF-608: forecast resolve requires hex-encoded pinned proof_hex bytes."); };
        let Ok(proof_bytes) = decode_hex_bytes(proof_hex.trim()) else { return late("FPLINE-REF-608: proof_hex is not valid hex."); };
        let Some(token_hex) = args.get("receipt_token_digest").and_then(JsonValue::as_str) else { return late("FPLINE-REF-608: forecast resolve requires 64-hex receipt_token_digest matching BLAKE3(proof_bytes)."); };
        let Ok(token_digest) = fpline_core::Digest::parse_hex(token_hex.trim()) else { return late("FPLINE-REF-608: receipt_token_digest must be a 64-character hex digest."); };
        let receipt_kind = match receipt_kind_str {
            "rfc3161_tsa" => {
                let tsa_id = match optional_str_arg(args, "tsa_authority", "rfc3161.tsa.verified") { Ok(v) => v, Err(m) => return self.reply_refusal("forecast.resolve", 201, "InvalidArg", m, ExitCode::Usage, vec![]) };
                fpline_forecast::TimeReceiptKind::Rfc3161Tsa { authority_id: tsa_id.to_owned(), token_digest }
            }
            "transparency_log" => {
                let log_id = match optional_str_arg(args, "log_id", "tlog.public.v1") { Ok(v) => v, Err(m) => return self.reply_refusal("forecast.resolve", 201, "InvalidArg", m, ExitCode::Usage, vec![]) };
                let Some(checkpoint_index) = args.get("checkpoint_index").and_then(json_u64) else { return late("FPLINE-REF-608: transparency_log receipt requires checkpoint_index."); };
                fpline_forecast::TimeReceiptKind::TransparencyLog { log_id: log_id.to_owned(), checkpoint_index, inclusion_proof_digest: token_digest }
            }
            _ => return self.reply_refusal("forecast.resolve", 201, "InvalidReceiptKind", "receipt_kind must be rfc3161_tsa|transparency_log.", ExitCode::Usage, vec![]),
        };
        let locator = match optional_str_arg(args, "disclosure_locator", "ferc:elibrary:realized") { Ok(v) => v, Err(m) => return self.reply_refusal("forecast.resolve", 201, "InvalidArg", m, ExitCode::Usage, vec![]) };
        let disc_question = match optional_str_arg(args, "question_id", &stored.registration.question_id) { Ok(s) => s.to_owned(), Err(m) => return self.reply_refusal("forecast.resolve", 201, "InvalidArg", m, ExitCode::Usage, vec![]) };
        let disc_respondent = match optional_str_arg(args, "respondent_id", &stored.registration.respondent_id) { Ok(s) => s.to_owned(), Err(m) => return self.reply_refusal("forecast.resolve", 201, "InvalidArg", m, ExitCode::Usage, vec![]) };
        let Some(obs_hex) = args.get("observation_source_digest").and_then(JsonValue::as_str) else { return late("FPLINE-REF-608: forecast resolve requires 64-hex observation_source_digest."); };
        let Ok(observation_source_digest) = fpline_core::Digest::parse_hex(obs_hex.trim()) else { return late("FPLINE-REF-608: observation_source_digest must be a 64-character hex digest."); };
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

        if void_reason.is_some() && (args.contains_key("outcome_value") || args.contains_key("outcome_occurred")) {
            return self.reply_refusal("forecast.resolve", 617, "ImproperScoringRule",
                "A source void cannot include a realized outcome.", ExitCode::Authorization, vec![]);
        }
        let outcome = if void_reason.is_some() {
            None
        } else {
            match (&stored.registration.law, stored.registration.law.quantity_space()) {
                (_, Some(space)) => {
                    let Some(val_str) = args.get("outcome_value").and_then(JsonValue::as_str) else {
                        return self.reply_refusal("forecast.resolve", 201, "MissingOutcome", "forecast resolve requires outcome_value for real-valued law.", ExitCode::Usage, vec![]);
                    };
                    let Ok(parsed) = val_str.parse::<f64>() else {
                        return self.reply_refusal("forecast.resolve", 201, "InvalidOutcome", "outcome_value must be a finite decimal string.", ExitCode::Usage, vec![]);
                    };
                    let Ok(cf) = fpline_core::CanonicalF64::new(parsed) else {
                        return self.reply_refusal("forecast.resolve", 617, "ImproperScoringRule", "outcome_value must be finite.", ExitCode::Authorization, vec![]);
                    };
                    Some(fpline_forecast::ForecastOutcome::Real {
                        space: space.clone(),
                        value: cf,
                    })
                }
                (fpline_forecast::RegisteredLaw::Bernoulli { event, .. }, None) => {
                    let occurred = match args.get("outcome_occurred") {
                        Some(JsonValue::Bool(b)) => *b,
                        None | Some(JsonValue::Null) => return self.reply_refusal("forecast.resolve", 201, "MissingOutcome", "bernoulli resolve requires outcome_occurred boolean.", ExitCode::Usage, vec![]),
                        Some(_) => return self.reply_refusal("forecast.resolve", 201, "InvalidOutcome", "outcome_occurred must be boolean.", ExitCode::Usage, vec![]),
                    };
                    Some(fpline_forecast::ForecastOutcome::Binary { event: event.clone(), occurred })
                }
                _ => return self.reply_refusal("forecast.resolve", 617, "ImproperScoringRule",
                    "Forecast has no supported outcome coordinate.", ExitCode::Authorization, vec![]),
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
        // Source-derived resolutions already authenticated this exact attached
        // witnessed-log receipt under its enrolled policy. Its frame differs
        // from the legacy verifier's frame; never reinterpret the authenticated
        // proof with that parser. Supplied-evidence requests still enforce an
        // installed cryptographic verifier regardless of strict_receipt=false.
        let (resolved, receipt_verification_mode, _effective_latest_ts) = if let Some(source) = &source_resolution {
            match fpline_forecast::resolve_forecast(
                &stored.registration, &stored.commitment, stored.nonce, &receipt, &disclosure,
                outcome.as_ref(), void_reason.as_deref(),
            ) {
                Ok(resolved) => (resolved, "enrolled_witnessed_log_verified", source.receipt_latest_unix_secs),
                Err(error) => return self.reply_refusal("forecast.resolve", error.refusal_code(),
                    "ForecastSourceResolveRefused", &error.to_string(),
                    ExitCode::try_from(error.exit_code()).unwrap_or(ExitCode::Authorization), vec![]),
            }
        } else if let Some(ref sig_verifier) = self.receipt_sig_verifier {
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
                    let title = if code == 223 { "Laundering" } else if code == 608 { "LateRegistration" } else if code == 617 { "ImproperScoringRule" } else { "ForecastResolveRefused" };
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
                    let title = if code == 223 { "Laundering" } else if code == 608 { "LateRegistration" } else if code == 617 { "ImproperScoringRule" } else { "ForecastResolveRefused" };
                    return self.reply_refusal("forecast.resolve", code, title, &e.to_string(), ExitCode::try_from(e.exit_code()).unwrap_or(ExitCode::Authorization), vec![]);
                }
            };
            (r, mode, latest_ts)
        };

        let mut data = forecast_record::resolution_data(&resolved);
        data.insert("proof_digest".into(), JsonValue::string(resolved.resolution_digest.to_hex()));
        data.insert("original_resolution_digest".into(), JsonValue::string(resolved.resolution_digest.to_hex()));
        data.insert("effective_disposition".into(), JsonValue::string(resolved.disposition.as_str()));
        data.insert("receipt_authentication".into(), JsonValue::string(
            if source_resolution.is_some() { "independently_verified" } else { "not_verified" }));
        data.insert("counted_eligible".into(), JsonValue::Bool(false));
        data.insert("receipt_verification_mode".into(), JsonValue::string(receipt_verification_mode));
        if let Some(r) = resolved.disposition.reason() {
            data.insert("disposition_reason".into(), JsonValue::string(r));
        }
        // Record every digest-bearing operand, including exact outcome bits and the
        // receipt variant. A rounded score cannot reconstruct its observation.
        let evidence = match self.record_time_for_write(session, ContextId::CellFcst, "forecast.resolve") {
            Ok(evidence) => evidence,
            Err(reply) => return *reply,
        };
        let mut cas_map = forecast_record::resolution_record(
            &resolved, &receipt, &disclosure, outcome.as_ref(), void_reason.as_deref(),
        );
        if let Some(source) = &source_resolution {
            for map in [&mut data, &mut cas_map] {
                map.insert("source_resolved".into(), JsonValue::Bool(true));
                map.insert("source_anchor".into(), JsonValue::string(&source.source_anchor));
                map.insert("source_anchor_digest".into(), JsonValue::string(source.source_anchor_digest.to_hex()));
                map.insert("source_context".into(), JsonValue::Object(BTreeMap::from([
                    ("context".into(), JsonValue::string(source.source_context.context.as_str())),
                    ("seq".into(), JsonValue::unsigned(source.source_context.seq)),
                    ("digest".into(), JsonValue::string(source.source_context.digest.to_hex())),
                ])));
            }
        }
        let cas_bytes = match json::encode(&JsonValue::Object(cas_map.clone())) {
            Ok(b) => b,
            Err(e) => return self.reply_refusal_for(Some(session), Some("CELL-FCST"), "forecast.resolve", 542, "EncodeFailed", &e.to_string(), ExitCode::Degraded, vec![]),
        };
        let (cas_manifest, _) = match self.cas.put_bytes(&cas_bytes) {
            Ok(m) => m,
            Err(e) => return self.reply_refusal_for(Some(session), Some("CELL-FCST"), "forecast.resolve", 542, "CasWriteFailed", &e.to_string(), ExitCode::Degraded, vec![]),
        };
        let head = self.ledger.head(ContextId::CellFcst);
        data.insert("already_prepared".into(), JsonValue::Bool(false));
        data.insert("cell_fcst_seq".into(), JsonValue::unsigned(head.seq + 1));
        data.insert("cas_blake3".into(), JsonValue::string(cas_manifest.root.to_hex()));
        let outcome_str = json::encode(&JsonValue::Object(data.clone()))
            .map(|b| String::from_utf8_lossy(&b).into_owned())
            .unwrap_or_default();
        if let Some(ref key) = scoped_key {
            crate::daemon::insert_idem_fields(&mut cas_map, key, &req_digest, &session.principal_id, reg_id, Some(&outcome_str));
        }
        let delta_bytes = match json::encode(&JsonValue::Object(cas_map)) {
            Ok(b) => b,
            Err(e) => return self.reply_refusal_for(Some(session), Some("CELL-FCST"), "forecast.resolve", 542, "EncodeFailed", &e.to_string(), ExitCode::Degraded, vec![]),
        };
        let delta = DeltaRecord {
            subject: resolved.registration_id.clone(),
            kind: "forecast.resolve".into(),
            lane: "operator".into(),
            cas_root: Some(cas_manifest.root),
            refs: source_resolution.as_ref().map(|source| vec![source.source_context]).unwrap_or_default(),
            payload: delta_bytes,
        };
        let witness = HeadWitness {
            context: ContextId::CellFcst,
            subject: "*".into(),
            expected_seq: head.seq,
            expected_digest: head.digest,
        };
        let fcst_writer = self.ledger.writer_owner(ContextId::CellFcst).unwrap_or("fplined-CELL-FCST").to_owned();
        let ledger_rec = match self.ledger.append_batch(
            ContextId::CellFcst,
            format!("batch-fcst-{}", head.seq + 1),
            &fcst_writer,
            "m0-dev",
            self.stack_lock_digest,
            DurabilityClass::Durable,
            vec![delta],
            vec![witness],
            Some(evidence),
        ) {
            Ok(r) => r,
            Err(e) => {
                if matches!(&e, LedgerError::PersistenceFault { .. }) {
                    return self.reply_refusal_for(
                        Some(session), Some("CELL-FCST"), "forecast.resolve", 505, "Indeterminate",
                        &format!("Forecast resolution publication is indeterminate; recover CELL-FCST before retrying: {e}"),
                        ExitCode::Indeterminate, vec![],
                    );
                }
                return self.reply_refusal_for(Some(session), Some("CELL-FCST"), "forecast.resolve", 542, "LedgerAppendFailed", &e.to_string(), ExitCode::Degraded, vec![]);
            }
        };
        let _ = self.supervisor.record_verified_commit(ContextId::CellFcst.as_str(), ledger_rec.seq);
        if let Some(entry) = self.forecasts.get_mut(reg_id) {
            entry.resolved = true;
            entry.resolution_digest = Some(resolved.resolution_digest);
        }
        let _ = self.persist_forecast_vault();
        if let Some(key) = scoped_key {
            self.idempotency.record_committed_in_memory(StoredIdempotencyRecord {
                key,
                request_digest: req_digest,
                origin_principal: session.principal_id.clone(),
                status_ref: reg_id.to_owned(),
                outcome_json: outcome_str,
            });
        }
        let anchor_id = match self.publish_current_anchor_with_evidence(evidence) {
            Ok(a) => a,
            Err(e) => {
                return self.reply_refusal_for(
                    Some(session), Some("CELL-FCST"), "forecast.resolve", 505, "Indeterminate",
                    &format!("CELL-FCST committed seq {} ({reg_id}) but anchor publish failed: {e}", ledger_rec.seq),
                    ExitCode::Indeterminate, vec![],
                );
            }
        };
        if let Err(e) = self.idempotency.persist() {
            return self.reply_refusal_for(
                Some(session), Some("CELL-FCST"), "forecast.resolve", 505, "Indeterminate",
                &format!("CELL-FCST committed seq {} ({reg_id}) but idempotency persist failed: {e}", ledger_rec.seq),
                ExitCode::Indeterminate, vec![],
            );
        }
        self.reply_ok("forecast.resolve", Some(anchor_id), data, format!(
            "resolved forecast {reg_id} (protocol {}, unscored until verified)", resolved.disposition.as_str()))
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
        if args.get("history_id").is_some_and(|v| !matches!(v, JsonValue::Null)) {
            return self.run_crosswalk_history_query(session, args, verb, false);
        }
        if args.contains_key("compare_to") || args.contains_key("link_id") {
            return self.w_usage(session, "CELL-FIL", verb, "MissingHistoryId", "Comparing identifiers or selecting a link requires an admitted history.");
        }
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
        if args.get("history_id").is_some_and(|v| !matches!(v, JsonValue::Null)) {
            return self.run_crosswalk_history_query(session, args, verb, true);
        }
        if args.contains_key("compare_to") || args.contains_key("link_id") {
            return self.w_usage(session, "CELL-FIL", verb, "MissingHistoryId", "Explaining an admitted link requires a history.");
        }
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
        let entries: Vec<JsonValue> = self.forecasts.values().map(|stored| {
            let reg = &stored.registration;
            let mut law_fields = forecast_record::law_data(&reg.law);
            // Preserve the private vault's bit-exact shape. Decimal renderings
            // are only used in authorized reader output.
            law_fields.retain(|key, _| matches!(key.as_str(), "kind" | "quantity" | "unit" | "event") || key.ends_with("_bits"));
            let law_obj = JsonValue::Object(law_fields);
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
                ("registrar_principal".into(), JsonValue::string(&stored.registrar_principal)),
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
                ("resolved".into(), JsonValue::Bool(stored.resolved)),
            ]);
            if let Some(cmp) = &stored.comparison {
                obj.insert("comparator_inputs".into(), cmp.inputs.clone());
            }
            if let Some(rd) = stored.resolution_digest {
                obj.insert("resolution_digest".into(), JsonValue::string(rd.to_hex()));
            }
            JsonValue::Object(obj)
        }).collect();
        let vault_doc = JsonValue::Object(BTreeMap::from([
            ("schema".into(), JsonValue::string("fpline.forecast_vault/1")),
            ("entries".into(), JsonValue::Array(entries)),
        ]));
        let bytes = json::encode(&vault_doc).map_err(|e| format!("encode forecast vault: {e}"))?;
        fpline_runtime::fs_ops::write_atomic_private(&self.data_dir.join("ops"), "forecast_vault.json", &bytes)
    }

    /// Recover forecast state from verified CELL-FCST records and their private openings.
    /// The vault's cached resolution flags never define authority.
    #[cfg(feature = "m0")]
    pub(crate) fn reload_forecast_vault(&mut self) -> Result<(), String> {
        let raw = fpline_runtime::storage::OsDurableFs::new()
            .read_bytes_bounded_opt(&self.data_dir.join("ops/forecast_vault.json"), json::MAX_BYTES)
            .map_err(|error| format!("committed forecast reveal vault unavailable: {error}"))?;
        self.forecasts = Self::recover_forecasts(
            self.sessions.active_world(), self.ledger.batches_for(ContextId::CellFcst), raw.as_deref(),
            |root| self.cas.get_verified(root).map(|(_, bytes)| bytes).map_err(|e| e.to_string()),
        )?;
        Ok(())
    }

    /// Restart and read-only backup verification must open the same commitments.
    /// The caller supplies the records available on the host being checked.
    #[cfg(feature = "m0")]
    pub(crate) fn recover_forecasts(
        world: &WorldId,
        batches: &[fpline_ledger::LedgerBatch],
        vault: Option<&[u8]>,
        mut read_record: impl FnMut(Digest) -> Result<Vec<u8>, String>,
    ) -> Result<BTreeMap<String, StoredForecast>, String> {
        let mut committed_in_ledger = BTreeMap::new();
        let mut resolved_in_ledger = BTreeMap::new();
        let mut receipts_in_ledger = BTreeMap::new();
        let mut corrected_in_ledger: BTreeMap<String, Vec<JsonValue>> = BTreeMap::new();
        let mut legacy_corrections_in_ledger: BTreeMap<String, Digest> = BTreeMap::new();
        let mut correction_keys = BTreeSet::new();
        for b in batches {
            for d in &b.deltas {
                if !matches!(
                    d.kind.as_str(),
                    "forecast.commit" | "forecast.receipt" | "forecast.resolve" | "forecast.correct" | "forecast.correction"
                ) {
                    continue;
                }
                let root = d.cas_root.ok_or("committed forecast record missing CAS root")?;
                let bytes = read_record(root)
                    .map_err(|error| format!("forecast record CAS verification: {error}"))?;
                if !forecast_lifecycle::forecast_cas_matches_payload(&bytes, &d.payload) {
                    return Err("forecast record CAS bytes disagree with the authority log".into());
                }
                let record = json::parse(&d.payload)
                    .map_err(|error| format!("committed forecast record: {error}"))?;
                if record.get("registration_id").and_then(JsonValue::as_str) != Some(d.subject.as_str()) {
                    return Err("forecast record subject disagrees with registration_id".into());
                }
                if d.kind == "forecast.commit" {
                    if committed_in_ledger.insert(d.subject.clone(), record).is_some() {
                        return Err("duplicate forecast commitment in CELL-FCST".into());
                    }
                } else if d.kind == "forecast.receipt" {
                    if !committed_in_ledger.contains_key(&d.subject) || resolved_in_ledger.contains_key(&d.subject) {
                        return Err("forecast receipt is outside the committed, unresolved interval".into());
                    }
                    let key = record.get("_idem_key").and_then(JsonValue::as_str)
                        .ok_or("forecast receipt missing idempotency key")?;
                    if !correction_keys.insert(key.to_owned()) || receipts_in_ledger.insert(d.subject.clone(), record).is_some() {
                        return Err("duplicate committed forecast receipt or operation key".into());
                    }
                } else if d.kind == "forecast.resolve" {
                    if !committed_in_ledger.contains_key(&d.subject) {
                        return Err("forecast resolution precedes its commitment".into());
                    }
                    if resolved_in_ledger.insert(d.subject.clone(), record).is_some() {
                        return Err("duplicate forecast resolution in CELL-FCST".into());
                    }
                } else if d.kind == "forecast.correction" {
                    if !resolved_in_ledger.contains_key(&d.subject) {
                        return Err("forecast correction precedes its resolution".into());
                    }
                    let cdig = record.get("correction_digest").and_then(JsonValue::as_str)
                        .and_then(|s| Digest::parse_hex(s).ok())
                        .ok_or("corrupt forecast.correction delta: missing valid correction_digest")?;
                    legacy_corrections_in_ledger.insert(d.subject.clone(), cdig);
                } else {
                    if !resolved_in_ledger.contains_key(&d.subject) {
                        return Err("forecast correction precedes its resolution".into());
                    }
                    let key = record.get("_idem_key").and_then(JsonValue::as_str)
                        .ok_or("forecast correction missing idempotency key")?;
                    if !correction_keys.insert(key.to_owned()) {
                        return Err("duplicate forecast correction idempotency key".into());
                    }
                    corrected_in_ledger.entry(d.subject.clone()).or_default().push(record);
                }
            }
        }
        let Some(raw) = vault else {
            if committed_in_ledger.is_empty() {
                return Ok(BTreeMap::new());
            }
            return Err("committed forecast reveal vault unavailable: file not found".into());
        };
        let val = json::parse(raw).map_err(|error| format!("parse forecast vault: {error}"))?;
        if val.get("schema").and_then(JsonValue::as_str) != Some("fpline.forecast_vault/1") {
            return Err("unsupported forecast vault schema".into());
        }
        let Some(JsonValue::Array(entries)) = val.get("entries") else {
            return Err("forecast vault missing entries array".into());
        };
        let mut recovered = BTreeMap::new();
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
            let expected_id = item.get("registration_id").and_then(JsonValue::as_str)
                .ok_or("forecast vault entry missing registration_id")?;
            // A crash before publication can leave a private draft. It cannot create
            // a forecast without a matching authoritative commitment.
            let Some(committed) = committed_in_ledger.get(expected_id) else {
                continue;
            };
            let question_id = item.get("question_id").and_then(JsonValue::as_str).ok_or("vault entry missing question_id")?;
            let respondent_id = item.get("respondent_id").and_then(JsonValue::as_str).ok_or("vault entry missing respondent_id")?;
            let anchor_id = item.get("anchor_id").and_then(JsonValue::as_str).ok_or("vault entry missing anchor_id")?;
            let author_principal = item.get("author_principal").and_then(JsonValue::as_str).ok_or("vault entry missing author_principal")?;
            let registrar_principal = item.get("registrar_principal").and_then(JsonValue::as_str).unwrap_or(author_principal).to_owned();
            let estimand_str = item.get("estimand").and_then(JsonValue::as_str).ok_or("vault entry missing estimand")?;
            let estimand = fpline_forecast::ForecastEstimand::parse(estimand_str).ok_or("vault entry invalid estimand")?;
            let target_start_unix_secs = item.get("target_start_unix_secs").and_then(json_u64).and_then(|v| i64::try_from(v).ok()).ok_or("vault entry missing target_start_unix_secs")?;
            let disclosure_rule = item.get("disclosure_search_rule").and_then(JsonValue::as_str).ok_or("vault entry missing disclosure_search_rule")?;
            let Some(JsonValue::Bool(is_nowcast)) = item.get("is_nowcast_at_issue") else {
                return Err("vault entry missing is_nowcast_at_issue".into());
            };
            let is_nowcast = *is_nowcast;
            let law_val = item.get("law").ok_or("vault entry missing law")?;
            let law_kind = law_val.get("kind").and_then(JsonValue::as_str).ok_or("vault law missing kind")?;
            let law = match law_kind {
                "discrete" | "quantiles" | "mixture" => {
                    let quantity = law_val.get("quantity").and_then(JsonValue::as_str).ok_or("missing tabulated forecast quantity")?;
                    let unit = law_val.get("unit").and_then(JsonValue::as_str).ok_or("missing tabulated forecast unit")?;
                    let space = fpline_forecast::QuantitySpace::new(quantity, unit).map_err(|e| e.to_string())?;
                    let encoding = forecast_record::PointEncoding::Bits;
                    if law_kind == "mixture" {
                        forecast_mixture::read(space, law_val.get("point_bits"), law_val.get("measure_atom_bits"), encoding)?
                    } else {
                        forecast_record::table_law(law_kind, space, law_val.get("point_bits"), encoding)?
                    }
                }
                "gaussian" => {
                    let qty = law_val.get("quantity").and_then(JsonValue::as_str).ok_or("vault gaussian missing quantity")?;
                    let unit = law_val.get("unit").and_then(JsonValue::as_str).ok_or("vault gaussian missing unit")?;
                    let space = fpline_forecast::QuantitySpace::new(qty, unit).map_err(|e| format!("vault space: {e}"))?;
                    fpline_forecast::RegisteredLaw::Gaussian {
                        space,
                        mean: parse_bits(law_val, "mean_bits")?,
                        std_dev: parse_bits(law_val, "std_dev_bits")?,
                    }
                }
                "interval" => {
                    let qty = law_val.get("quantity").and_then(JsonValue::as_str).ok_or("vault interval missing quantity")?;
                    let unit = law_val.get("unit").and_then(JsonValue::as_str).ok_or("vault interval missing unit")?;
                    let space = fpline_forecast::QuantitySpace::new(qty, unit).map_err(|e| format!("vault space: {e}"))?;
                    let alpha = fpline_forecast::Probability::new(parse_bits(law_val, "alpha_bits")?).map_err(|e| format!("vault alpha: {e}"))?;
                    fpline_forecast::RegisteredLaw::CentralInterval {
                        space,
                        lower: parse_bits(law_val, "lower_bits")?,
                        upper: parse_bits(law_val, "upper_bits")?,
                        alpha,
                    }
                }
                "bernoulli" => {
                    let event_name = law_val.get("event").and_then(JsonValue::as_str).ok_or("vault bernoulli missing event")?;
                    let event = fpline_forecast::EventSpace::new(event_name).map_err(|e| format!("vault event: {e}"))?;
                    let probability = fpline_forecast::Probability::new(parse_bits(law_val, "probability_bits")?).map_err(|e| format!("vault probability: {e}"))?;
                    fpline_forecast::RegisteredLaw::Bernoulli { event, probability }
                }
                _ => return Err(format!("unsupported vault law kind '{law_kind}'")),
            };
            let Some(JsonValue::Array(arr)) = item.get("source_digests") else {
                return Err("vault entry missing source_digests".into());
            };
            let mut source_digests = Vec::with_capacity(arr.len());
            for s in arr {
                let hex_s = s.as_str().ok_or("vault source_digest must be string")?;
                let d = fpline_core::Digest::parse_hex(hex_s).map_err(|e| format!("vault source_digest: {e}"))?;
                source_digests.push(d);
            }
            let reg = fpline_forecast::ForecastRegistration::freeze(
                world.clone(),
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
            let (reg, comparison) = match item.get("comparator_inputs") {
                None => (reg, None),
                Some(JsonValue::Object(inputs)) if inputs.len() == 2 => {
                    let cmp = forecast_comparators::Comparison::read(inputs)
                        .map_err(|_| "invalid private comparator inputs")?;
                    let reg = cmp.bind(reg).map_err(|_| "private comparator does not match forecast")?;
                    (reg, Some(cmp))
                }
                _ => return Err("malformed private comparator inputs".into()),
            };
            let nonce_hex = item.get("nonce_hex").and_then(JsonValue::as_str).ok_or("vault entry missing nonce_hex")?;
            let nonce_digest = fpline_core::Digest::parse_hex(nonce_hex).map_err(|e| format!("vault nonce_hex: {e}"))?;
            let nonce = fpline_forecast::BlindingNonce::from_bytes(*nonce_digest.as_bytes()).map_err(|e| format!("vault nonce: {e}"))?;
            let commitment = fpline_forecast::BlindedCommitment::commit(&reg, nonce);
            let reg_id = commitment.registration_id.clone();
            if expected_id != reg_id {
                return Err(format!("forecast vault integrity failure: stored registration_id '{expected_id}' disagrees with blinded ID '{reg_id}'"));
            }
            let expected_commit = item.get("commitment_digest").and_then(JsonValue::as_str).ok_or("forecast vault entry missing commitment_digest")?;
            if commitment.commitment_digest.to_hex() != expected_commit {
                return Err(format!("forecast vault integrity failure for {reg_id}: recomputed commitment does not match stored commitment"));
            }
            if committed.get("commitment_digest").and_then(JsonValue::as_str) != Some(expected_commit)
                || committed.get("anchor_id").and_then(JsonValue::as_str) != Some(reg.anchor_id.as_str())
                || committed.get("is_nowcast_at_issue") != Some(&JsonValue::Bool(reg.is_nowcast_at_issue))
            {
                return Err(format!("forecast opening disagrees with committed evidence for {reg_id}"));
            }
            if let Some(early) = receipts_in_ledger.get(&reg_id) {
                forecast_record::replay_attached_receipt(early, &reg, &commitment)?;
                if let Some(record) = resolved_in_ledger.get(&reg_id) {
                    forecast_record::check_receipt_at_resolution(early, record, &commitment)?;
                }
            }
            let resolution = resolved_in_ledger.get(&reg_id)
                .map(|record| forecast_record::replay_resolution(record, &reg, &commitment, nonce))
                .transpose()?;
            if let Some(corrections) = corrected_in_ledger.get(&reg_id) {
                let original = resolution.as_ref().ok_or("forecast correction has no original resolution")?;
                let mut prior = None;
                for record in corrections {
                    prior = Some(forecast_record::replay_correction(record, original, prior.as_ref(), &reg.world)?);
                }
            }
            let resolution_digest = legacy_corrections_in_ledger
                .get(&reg_id)
                .copied()
                .or_else(|| resolution.map(|resolution| resolution.resolution_digest));
            if recovered.insert(
                reg_id,
                StoredForecast {
                    registration: reg,
                    comparison,
                    registrar_principal,
                    nonce,
                    commitment,
                    committed: true,
                    resolved: resolution_digest.is_some(),
                    resolution_digest,
                },
            ).is_some() {
                return Err("duplicate committed forecast opening in private vault".into());
            }
        }
        if recovered.len() != committed_in_ledger.len() {
            return Err("one or more committed forecasts have no private reveal".into());
        }
        Ok(recovered)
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
        use fpline_filing::reg_quote::RegCitationCatalog;
        if let Err(e) = self.sessions.require_role(session, ServiceRoleCap::PublicRead) { return self.reply_auth_err("reg.show", &e); }
        let Some(cite) = args.get("cite").and_then(JsonValue::as_str).map(str::trim).filter(|s| !s.is_empty()) else { return self.reply_refusal("reg.show", 201, "MissingCite", "reg show requires <cite>.", ExitCode::Usage, vec![]); };
        let as_of = match optional_opt_str_arg(args, "as_of") {
            Ok(Some(s)) => match s.parse::<fpline_time::CivilDate>() { Ok(d) => Some(d), Err(_) => return self.reply_refusal("reg.show", 201, "InvalidDate", "reg show --as-of must be YYYY-MM-DD.", ExitCode::Usage, vec![]) },
            Ok(None) => None,
            Err(m) => return self.reply_refusal("reg.show", 201, "InvalidDate", m, ExitCode::Usage, vec![]),
        };
        let cat = match RegCitationCatalog::embedded() { Ok(c) => c, Err(e) => return self.reply_reg_err("reg.show", e) };
        let res = match cat.show(cite, as_of) { Ok(r) => r, Err(e) => return self.reply_reg_err("reg.show", e) };
        let joined_text = res.paragraphs.iter().map(|p| p.text.as_str()).collect::<Vec<_>>().join("\n");
        let gtext = match self.check_gtext_quarantine("reg.show", args, Digest::from_bytes(res.source_sha256), &res.cite, joined_text.as_bytes(), &res.cite) { Ok(v) => v, Err(r) => return r };
        let Ok(JsonValue::Object(mut data)) = fpline_filing::w26_bridge::encode_reg_show_json(&res).ok().and_then(|b| json::parse(&b).ok()).ok_or(()) else { return self.reply_refusal("reg.show", 542, "EncodeFailed", "cannot encode reg.show.", ExitCode::Degraded, vec![]); };
        data.insert("g_text_quarantine".into(), gtext);
        self.reply_ok_latest("reg.show", data, format!("{} @ {} ({} paragraphs, regime_pending={})", res.cite, res.edition, res.paragraphs.len(), res.regime_pending))
    }

    #[cfg(feature = "m0")]
    pub(crate) fn handle_reg_diff(&self, session: &VerifiedSession, args: &BTreeMap<String, JsonValue>) -> ServiceReply {
        use fpline_filing::reg_quote::RegCitationCatalog;
        if let Err(e) = self.sessions.require_role(session, ServiceRoleCap::PublicRead) { return self.reply_auth_err("reg.diff", &e); }
        if args.get("kind").and_then(JsonValue::as_str) == Some("etariff") {
            let load_side = |cas_k: &str, xml_k: &str| -> Result<Vec<u8>, ServiceReply> {
                if let Some(hex_s) = optional_opt_str_arg(args, cas_k).map_err(|m| self.reply_refusal("reg.diff", 201, "InvalidCasDigest", m, ExitCode::Usage, vec![]))? {
                    if let Err(e) = self.sessions.require_role(session, ServiceRoleCap::OperatorRead) { return Err(self.reply_auth_err("reg.diff", &e)); }
                    let dig = Digest::parse_hex(hex_s.trim()).map_err(|_| self.reply_refusal("reg.diff", 201, "InvalidCasDigest", "CAS digest must be 64 lowercase hex chars.", ExitCode::Usage, vec![]))?;
                    let (_, bytes) = self.cas.get_verified(dig).map_err(|e| self.reply_refusal("reg.diff", 201, "CasObjectMissing", &format!("CAS read {cas_k} failed: {e}"), ExitCode::DomainLaw, vec![]))?;
                    return Ok(bytes);
                }
                if let Some(xml) = args.get(xml_k).and_then(JsonValue::as_str).filter(|s| !s.is_empty()) { return Ok(xml.as_bytes().to_vec()); }
                Err(self.reply_refusal("reg.diff", 201, "MissingEtariffInput", &format!("reg diff --kind etariff requires --{cas_k} or --{xml_k}."), ExitCode::Usage, vec![]))
            };
            let (before, after) = match (load_side("before_cas", "before_xml"), load_side("after_cas", "after_xml")) { (Ok(a), Ok(b)) => (a, b), (Err(r), _) | (_, Err(r)) => return r };
            let raw = match fpline_filing::w26_bridge::diff_etariff_xml_json(&before, &after) { Ok(b) => b, Err(m) => return self.reply_refusal("reg.diff", 201, "EtariffDiffFailed", &m, ExitCode::DomainLaw, vec![]) };
            let Ok(JsonValue::Object(data)) = json::parse(&raw) else { return self.reply_refusal("reg.diff", 542, "EncodeFailed", "cannot decode etariff diff JSON.", ExitCode::Degraded, vec![]); };
            let total = data.get("total_changes").and_then(json_u64).unwrap_or(0);
            return self.reply_ok_latest("reg.diff", data, format!("etariff diff ({total} change(s))"));
        }
        let Some(cite) = args.get("cite").and_then(JsonValue::as_str).map(str::trim).filter(|s| !s.is_empty()) else { return self.reply_refusal("reg.diff", 201, "MissingCite", "reg diff requires <cite>.", ExitCode::Usage, vec![]); };
        let parse_opt_date = |k: &str| -> Result<Option<fpline_time::CivilDate>, String> {
            match optional_opt_str_arg(args, k)? { Some(s) => s.parse().map(Some).map_err(|_| format!("--{k} must be YYYY-MM-DD")), None => Ok(None) }
        };
        let (from_d, to_d) = match (parse_opt_date("from"), parse_opt_date("to")) { (Ok(a), Ok(b)) => (a, b), (Err(m), _) | (_, Err(m)) => return self.reply_refusal("reg.diff", 201, "InvalidDate", &m, ExitCode::Usage, vec![]) };
        let cat = match RegCitationCatalog::embedded() { Ok(c) => c, Err(e) => return self.reply_reg_err("reg.diff", e) };
        let res = match cat.diff(cite, from_d, to_d) { Ok(r) => r, Err(e) => return self.reply_reg_err("reg.diff", e) };
        let Ok(JsonValue::Object(data)) = fpline_filing::w26_bridge::encode_reg_diff_json(&res).ok().and_then(|b| json::parse(&b).ok()).ok_or(()) else { return self.reply_refusal("reg.diff", 542, "EncodeFailed", "cannot encode reg.diff.", ExitCode::Degraded, vec![]); };
        self.reply_ok_latest("reg.diff", data, format!("{} diff {} -> {} ({} changed)", res.cite, res.from_edition, res.to_edition, res.changed_count))
    }

    #[cfg(feature = "m0")]
    pub(crate) fn handle_reg_list(&self, session: &VerifiedSession, args: &BTreeMap<String, JsonValue>) -> ServiceReply {
        use fpline_filing::reg_quote::RegCitationCatalog;
        if let Err(e) = self.sessions.require_role(session, ServiceRoleCap::PublicRead) { return self.reply_auth_err("reg.list", &e); }
        let pending_only = match optional_bool_arg(args, "pending", false) { Ok(v) => v, Err(m) => return self.reply_refusal("reg.list", 201, "InvalidFlag", m, ExitCode::Usage, vec![]) };
        let cat = match RegCitationCatalog::embedded() { Ok(c) => c, Err(e) => return self.reply_reg_err("reg.list", e) };
        let rows = cat.list(pending_only);
        let Ok(JsonValue::Object(data)) = fpline_filing::w26_bridge::encode_reg_list_json(pending_only, &rows).ok().and_then(|b| json::parse(&b).ok()).ok_or(()) else { return self.reply_refusal("reg.list", 542, "EncodeFailed", "cannot encode reg.list.", ExitCode::Degraded, vec![]); };
        self.reply_ok_latest("reg.list", data, format!("{} regulatory citation row(s)", rows.len()))
    }

    #[cfg(feature = "m0")]
    pub(crate) fn handle_survey_source_list(&self, session: &VerifiedSession, args: &BTreeMap<String, JsonValue>) -> ServiceReply {
        if let Err(e) = self.sessions.require_role(session, ServiceRoleCap::PublicRead) { return self.reply_auth_err("survey.source.list", &e); }
        let mut filter = fpline_harvest::plan_codec::SurveySourceFilter::default();
        let invalid = |message: &str| self.reply_refusal("survey.source.list", 201, "InvalidFilter", message, ExitCode::Usage, vec![]);
        for (key, value) in args {
            let Some(text) = value.as_str() else { return invalid("Source filters require string values."); };
            match key.as_str() {
                "tag" => filter.tag = Some(text),
                "family" => filter.family = Some(text),
                "feeds" => filter.feeds = Some(text),
                "licence" => filter.licence = Some(text),
                "access" => filter.access = Some(text),
                _ => return invalid("Expected tag, family, feeds, licence or access."),
            }
        }
        if let Err(message) = filter.validate() { return invalid(message); }
        let cat = match fpline_harvest::SourceCatalog::embedded() { Ok(v) => v, Err(e) => return self.reply_refusal("survey.source.list", 542, "CatalogLoadFailed", &e.to_string(), ExitCode::Degraded, vec![]) };
        let Ok((count, raw)) = fpline_harvest::plan_codec::encode_filtered_source_list_json(&cat, filter) else { return self.reply_refusal("survey.source.list", 542, "EncodeFailed", "cannot encode survey.source.list.", ExitCode::Degraded, vec![]); };
        let Ok(JsonValue::Object(data)) = json::parse(&raw) else { return self.reply_refusal("survey.source.list", 542, "EncodeFailed", "cannot decode survey.source.list.", ExitCode::Degraded, vec![]); };
        self.reply_ok_latest("survey.source.list", data, format!("{count} registered source card(s)"))
    }

    #[cfg(feature = "m0")]
    pub(crate) fn handle_survey_source_show(&self, session: &VerifiedSession, args: &BTreeMap<String, JsonValue>) -> ServiceReply {
        if let Err(e) = self.sessions.require_role(session, ServiceRoleCap::PublicRead) { return self.reply_auth_err("survey.source.show", &e); }
        let Some(key) = args.get("source_key").and_then(JsonValue::as_str).map(str::trim).filter(|s| !s.is_empty()) else { return self.reply_refusal("survey.source.show", 201, "MissingSourceKey", "survey source show requires <source_key>.", ExitCode::Usage, vec![]); };
        if args.contains_key("dataset") || args.contains_key("retention_view") || args.contains_key("as_of") {
            return self.read_archive_retention(session, args);
        }
        let cat = match fpline_harvest::SourceCatalog::embedded() { Ok(v) => v, Err(e) => return self.reply_refusal("survey.source.show", 542, "CatalogLoadFailed", &e.to_string(), ExitCode::Degraded, vec![]) };
        let Ok(Some((acc, valid, raw))) = fpline_harvest::plan_codec::encode_survey_source_show_json(&cat, key) else { return self.reply_refusal("survey.source.show", 240, "NoSourceCard", &format!("no SourceCard for `{key}` in registries/sources.toml"), ExitCode::DomainLaw, vec![]); };
        let Ok(JsonValue::Object(data)) = json::parse(&raw) else { return self.reply_refusal("survey.source.show", 542, "EncodeFailed", "cannot decode survey.source.show.", ExitCode::Degraded, vec![]); };
        self.reply_ok_latest("survey.source.show", data, format!("source {key} ({acc}, terms_valid={valid})"))
    }

    #[cfg(feature = "m0")]
    pub(crate) fn handle_survey_terms_show(&self, session: &VerifiedSession, args: &BTreeMap<String, JsonValue>) -> ServiceReply {
        if let Err(e) = self.sessions.require_role(session, ServiceRoleCap::PublicRead) { return self.reply_auth_err("survey.terms.show", &e); }
        let Some(key) = args.get("source_key").and_then(JsonValue::as_str).map(str::trim).filter(|s| !s.is_empty()) else { return self.reply_refusal("survey.terms.show", 201, "MissingSourceKey", "survey terms show requires <source_key>.", ExitCode::Usage, vec![]); };
        let cat = match fpline_harvest::SourceCatalog::embedded() { Ok(v) => v, Err(e) => return self.reply_refusal("survey.terms.show", 542, "CatalogLoadFailed", &e.to_string(), ExitCode::Degraded, vec![]) };
        let Ok(Some((tid, valid, grants, raw))) = fpline_harvest::plan_codec::encode_survey_terms_show_json(&cat, key) else { return self.reply_refusal("survey.terms.show", 240, "NoSourceCard", &format!("no AccessTerms bound to `{key}` in registries/sources.toml"), ExitCode::DomainLaw, vec![]); };
        let Ok(JsonValue::Object(data)) = json::parse(&raw) else { return self.reply_refusal("survey.terms.show", 542, "EncodeFailed", "cannot decode survey.terms.show.", ExitCode::Degraded, vec![]); };
        self.reply_ok_latest("survey.terms.show", data, format!("terms {tid} for {key} (valid={valid}, grants={grants})"))
    }

    #[cfg(feature = "m0")]
    pub(crate) fn handle_survey_source_check(&self, session: &VerifiedSession, args: &BTreeMap<String, JsonValue>) -> ServiceReply {
        if let Err(e) = self.sessions.require_role(session, ServiceRoleCap::PublicRead) { return self.reply_auth_err("survey.source.check", &e); }
        let Some(key) = args.get("source_key").and_then(JsonValue::as_str).map(str::trim).filter(|s| !s.is_empty()) else { return self.reply_refusal("survey.source.check", 201, "MissingSourceKey", "survey source check requires <source_key>.", ExitCode::Usage, vec![]); };
        let mut params = BTreeMap::new();
        if let Some(value) = args.get("params") {
            let JsonValue::Object(map) = value else {
                return self.reply_refusal("survey.source.check", 201, "InvalidParam", "Expected a parameter object.", ExitCode::Usage, vec![]);
            };
            for (k, v) in map {
                let Some(s) = v.as_str() else { return self.reply_refusal("survey.source.check", 201, "InvalidParam", "survey source check params values must be strings.", ExitCode::Usage, vec![]); };
                params.insert(k.clone(), s.to_owned());
            }
        }
        let link_check = match optional_bool_arg(args, "link_check", false) { Ok(v) => v, Err(m) => return self.reply_refusal("survey.source.check", 201, "InvalidFlag", m, ExitCode::Usage, vec![]) };
        let cat = match fpline_harvest::SourceCatalog::embedded() { Ok(v) => v, Err(e) => return self.reply_refusal("survey.source.check", 542, "CatalogLoadFailed", &e.to_string(), ExitCode::Degraded, vec![]) };
        let now = Instant::from_unix_seconds(wall_clock_seconds().unwrap_or(1_796_083_200));
        // A link check classifies every endpoint without requesting a key.
        // Ordinary dataset checks retain the ranked OPEN-008 repair actions.
        let canonical = key.to_ascii_lowercase();
        let key = if canonical.starts_with("ferc.data_api.") { canonical.as_str() } else { key };
        if key.starts_with("ferc.data_api.") && !params.is_empty() {
            return self.reply_refusal("survey.source.check", 201, "InvalidParam",
                "A qualified FERC dataset key already selects its endpoint.", ExitCode::Usage, vec![]);
        }
        if !link_check && key.starts_with("ferc.data_api.") {
            return match fpline_harvest::data_api::DataApiDataset::from_source_key(key).and_then(|ds| {
                fpline_harvest::data_api::plan_request(ds, fpline_harvest::data_api::DataApiFormat::Json, &session.world, now, None, None, true)
            }) {
                Ok(_) => self.reply_refusal_for(Some(session), Some("CELL-SURV"), "survey.source.check", 542, "UnexpectedDataApiPlan", "Unapproved default ferc.data_api check unexpectedly planned a request.", ExitCode::Degraded, vec!["OPEN-008".to_owned()]),
                Err(fpline_harvest::data_api::DataApiError::AccessControlPresent { dataset, repairs, reason }) => {
                    let mut evidence = vec!["OPEN-008".to_owned(), format!("dataset={}", dataset.id())];
                    let mut fixes = Vec::new();
                    for r in &repairs {
                        evidence.push(format!("repair.{}: {} ({})", r.rank, r.target_source, r.summary));
                        let why = format!("rank {}: {}", r.rank, r.summary);
                        if r.target_source.contains('/') {
                            if let Ok(act) = Action::wait(Disposition::AwaitOutcome, r.target_source, &why) {
                                fixes.push(act);
                            }
                        } else if let Some(act) = self.build_read_action(
                            session,
                            "survey.source.check",
                            BTreeMap::from([("source_key".into(), JsonValue::string(r.target_source))]),
                            &why,
                        ) {
                            fixes.push(act);
                        }
                    }
                    if let Ok(act) = Action::wait(
                        Disposition::AwaitOutcome,
                        "OPEN-008",
                        "Record owner OPEN-008 decision and dataset-scoped API key grant before keyed pull.",
                    ) {
                        fixes.push(act);
                    }
                    self.reply_refusal_with_actions("survey.source.check", 342, "AccessControlPresent", reason, ExitCode::Authorization, evidence, fixes)
                }
                Err(err) => {
                    let code = err.refusal_code().unwrap_or(201);
                    let title = err.refusal_title().unwrap_or("InvalidSourceKey");
                    let exit = ExitCode::try_from(err.exit_code()).unwrap_or(ExitCode::DomainLaw);
                    self.reply_refusal_for(Some(session), Some("CELL-SURV"), "survey.source.check", code, title, &err.to_string(), exit, vec!["OPEN-008".to_owned()])
                }
            };
        }
        if link_check {
            return match cat.dry_run_link_check(&session.world, key, &params, now) {
                Ok(fpline_harvest::DryRunLinkCheckResult::Planned { source_key, catalog_digest, terms_digest, plan_fingerprint, entries }) => {
                    let n = entries.len();
                    let Ok(JsonValue::Object(data)) = fpline_harvest::plan_codec::encode_link_check_plan_json(&source_key, catalog_digest, terms_digest, plan_fingerprint, &entries).ok().and_then(|b| json::parse(&b).ok()).ok_or(()) else { return self.reply_refusal("survey.source.check", 542, "EncodeFailed", "cannot encode link-check plan.", ExitCode::Degraded, vec![]); };
                    self.reply_ok_latest("survey.source.check", data, format!("source link-check plan {source_key}: {n} target(s)"))
                }
                Ok(fpline_harvest::DryRunLinkCheckResult::Refused { code, title, exit_code, detail, owner_ruling_refs, .. }) => self.reply_refusal("survey.source.check", code, &title, &detail, ExitCode::try_from(exit_code).unwrap_or(ExitCode::Authorization), owner_ruling_refs),
                Err(e) => self.reply_refusal("survey.source.check", 542, "LinkPlanError", &e.to_string(), ExitCode::Degraded, vec![]),
            };
        }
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
                self.reply_ok_latest("survey.source.check", data, format!("source check {source_key}: admitted ({endpoint})"))
            }
            Ok(fpline_harvest::DryRunCheckResult::Refused { code, title, exit_code, detail, owner_ruling_refs, .. }) => {
                let exit = ExitCode::try_from(exit_code).unwrap_or(ExitCode::Authorization);
                self.reply_refusal("survey.source.check", code, &title, &detail, exit, owner_ruling_refs)
            }
            Err(e) => self.reply_refusal("survey.source.check", 542, "AdmissionCheckError", &e.to_string(), ExitCode::Degraded, vec![]),
        }
    }

    /// `fpline survey provenance show <fact_id>` (`BD-051`/`BD-099`, §47, `INV-DATA-01`):
    /// verifies full raw/CAS provenance for committed `CELL-SRC` `raw_` and `CELL-FIL` filing facts,
    /// refusing `FPLINE-REF-246 NoProvenanceChain` without an existence oracle when missing or corrupt.
    pub(crate) fn handle_survey_provenance_show(&self, session: &VerifiedSession, args: &BTreeMap<String, JsonValue>) -> ServiceReply {
        if let Err(e) = self.sessions.require_role(session, ServiceRoleCap::PublicRead) { return self.reply_auth_err("survey.provenance.show", &e); }
        let fact_id = args.get("fact_id").or_else(|| args.get("id")).and_then(JsonValue::as_str).map(str::trim).filter(|s| !s.is_empty());
        let Some(fact_id) = fact_id else {
            return self.reply_refusal("survey.provenance.show", 201, "MissingFactId", "survey provenance show requires <fact_id>.", ExitCode::Usage, vec![]);
        };
        if fact_id.starts_with("raw_") || fact_id.starts_with("sha256:") || (fact_id.len() == 64 && fact_id.bytes().all(|b| b.is_ascii_hexdigit())) {
            return self.survey_raw_at(session, args, "survey.provenance.show", fact_id);
        }
        let requested_anchor = match optional_opt_str_arg(args, "as_of") { Ok(v) => v, Err(m) => return self.reply_refusal("survey.provenance.show", 201, "InvalidAsOf", m, ExitCode::Usage, vec![]) };
        let expected_sha = match optional_opt_str_arg(args, "expected_sha256") {
            Ok(Some(s)) => {
                let norm = s.trim().to_ascii_lowercase();
                if norm.len() != 64 || !norm.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f')) {
                    return self.reply_refusal("survey.provenance.show", 201, "InvalidExpectedSha256", "expected_sha256 must be 64 hex characters.", ExitCode::Usage, vec![]);
                }
                Some(norm)
            }
            Ok(None) => None,
            Err(m) => return self.reply_refusal("survey.provenance.show", 201, "InvalidExpectedSha256", m, ExitCode::Usage, vec![]),
        };
        let anchor_obj = if let Some(ref aid) = requested_anchor {
            let Some(a) = self.anchor_at(aid) else {
                return self.reply_refusal("survey.provenance.show", 561, "UnknownAnchor", &format!("Requested anchor '{aid}' does not exist."), ExitCode::Conflict, vec![]);
            };
            Some(a)
        } else {
            self.latest_anchor_id.as_deref().and_then(|aid| self.anchor_at(aid))
        };
        let served_anchor = anchor_obj.map(|a| a.anchor_id.clone());
        // A retained cut without CELL-FIL predates the first filing.
        let fil_cap = anchor_obj.map_or_else(
            || self.ledger.head(ContextId::CellFil).seq,
            |a| a.contexts.get(&ContextId::CellFil).map_or(0, |head| head.seq),
        );
        // Every negative finding describes the cut actually inspected.
        let refused_at_cut = |code, title: &str, message: &str| {
            let reply = self.reply_refusal("survey.provenance.show", code, title, message, ExitCode::DomainLaw, vec![]);
            match anchor_obj {
                Some(anchor) => reply.at_screen_cut(&anchor.anchor_id),
                None => reply,
            }
        };
        let no_chain = || refused_at_cut(246, "NoProvenanceChain",
            "No verified provenance chain available for requested fact at this cut.");
        let check_reparse = |actual_sha: &str| {
            expected_sha.as_ref().filter(|exp| *exp != actual_sha).map(|exp| {
                refused_at_cut(247, "ReparseMismatch",
                    &format!("Verified raw SHA-256 {actual_sha} disagrees with expected {exp}."))
            })
        };

        if !session.roles.contains(&ServiceRoleCap::OperatorRead) {
            return no_chain();
        }

        #[cfg(feature = "m0")]
        if crate::filing_access::is_extracted_fact_id(fact_id) {
            let Some(ref aid) = served_anchor else { return no_chain(); };
            return match self.read_extracted_filing_at(session, fact_id, aid, None, None, "survey.provenance.show") {
                Ok(fpline_claim::Projected::Visible(view)) => {
                    if self.cas.verify_object(view.fact_cas_root).is_err() { return no_chain(); }
                    if let Err(error) = crate::filing_store::trace_filing(&self.cas, &view) {
                        let (code, title) = error.refusal();
                        return refused_at_cut(code, title,
                            "Retained source bytes, physical locator or parser binding could not be reproduced.");
                    }
                    if let Some(r) = check_reparse(&view.fact.source_sha256().to_hex()) { return r; }
                    let data = BTreeMap::from([
                        ("provenance_verified".into(), JsonValue::Bool(true)),
                        ("verification_mode".into(), JsonValue::string("source_token_and_locator")),
                        ("source_trace_verified".into(), JsonValue::Bool(true)),
                        ("extraction".into(), crate::filing_wire::extraction(&view.provenance)),
                        ("issuer_vintage".into(), crate::filing_wire::vintage(view.fact.key().vintage)),
                        ("fact_digest".into(), JsonValue::string(view.fact.digest().to_hex())),
                        ("kind".into(), JsonValue::string("extracted_filing_fact")),
                        ("fact_id".into(), JsonValue::string(fact_id)),
                        ("owning_context".into(), JsonValue::string("CELL-FIL")),
                        ("filing_id".into(), JsonValue::string(view.fact.filing_id().as_str())),
                        ("filing_act".into(), JsonValue::string(view.fact.filing_act().to_string())),
                        ("schedule".into(), JsonValue::string(&view.provenance.address.page)),
                        ("line_code".into(), JsonValue::string(&view.provenance.address.line)),
                        ("cell_fil_seq".into(), JsonValue::unsigned(view.committed.seq)),
                        ("cell_src_seq".into(), JsonValue::unsigned(view.capture.seq)),
                        ("raw_sha256".into(), JsonValue::string(view.fact.source_sha256().to_hex())),
                        ("raw_cas_blake3".into(), JsonValue::string(view.raw_cas_root.to_hex())),
                        ("fact_cas_blake3".into(), JsonValue::string(view.fact_cas_root.to_hex())),
                        ("admission_cas_blake3".into(), JsonValue::string(view.admission_cas_root.to_hex())),
                        ("availability_witness_cas_blake3".into(), JsonValue::string(view.witness_cas_root.to_hex())),
                    ]);
                    self.reply_ok("survey.provenance.show", served_anchor, data, format!("provenance verified for {fact_id} (CELL-FIL seq {})", view.committed.seq))
                }
                _ => no_chain(),
            };
        }

        for batch in self.ledger.batches_for(ContextId::CellFil).iter().rev() {
            if batch.seq > fil_cap { continue; }
            for delta in batch.deltas.iter().rev() {
                if delta.kind != "filing.fact" || delta.subject != fact_id { continue; }
                let Some(root) = delta.cas_root else { return no_chain(); };
                let Ok((_, stored)) = self.cas.get_verified(root) else { return no_chain(); };
                if stored != delta.payload { return no_chain(); }
                let Ok(JsonValue::Object(map)) = json::parse(&stored) else { return no_chain(); };
                let raw_sha = hex_bytes(&sha256_bytes(&stored));
                if let Some(r) = check_reparse(&raw_sha) { return r; }
                let mut data = BTreeMap::from([
                    ("provenance_verified".into(), JsonValue::Bool(true)),
                    ("kind".into(), JsonValue::string("filing_fact")),
                    ("verification_mode".into(), JsonValue::string("stored_row_only")),
                    ("source_trace_verified".into(), JsonValue::Bool(false)),
                    ("fact_id".into(), JsonValue::string(fact_id)),
                    ("owning_context".into(), JsonValue::string("CELL-FIL")),
                    ("cell_fil_seq".into(), JsonValue::unsigned(batch.seq)),
                    ("batch_digest".into(), JsonValue::string(batch.digest().to_hex())),
                    ("cas_blake3".into(), JsonValue::string(root.to_hex())),
                    ("raw_sha256".into(), JsonValue::string(&raw_sha)),
                    ("bytes".into(), JsonValue::unsigned(stored.len() as u64)),
                ]);
                for k in ["company_id", "form_kind", "report_year", "schedule", "line_code", "amount_unit"] {
                    if let Some(v) = map.get(k) { data.insert(k.to_owned(), v.clone()); }
                }
                return self.reply_ok("survey.provenance.show", served_anchor, data, format!("Stored row verified for {fact_id} (CELL-FIL seq {}). Original source trace unavailable.", batch.seq));
            }
        }
        no_chain()
    }

    /// Look up the receipt at the requested cut before opening any bytes. The
    /// short identifier names the Merkle root, whereas the full hash names the
    /// exact transferred bytes. Neither is authority to open an arbitrary root.
    pub(crate) fn handle_survey_raw_get(&self, session: &VerifiedSession, args: &BTreeMap<String, JsonValue>) -> ServiceReply {
        let verb = "survey.raw.get";
        if let Err(e) = self.sessions.require_role(session, ServiceRoleCap::PublicRead) { return self.reply_auth_err(verb, &e); }
        let Some(key) = args.get("raw_id").or_else(|| args.get("id")).and_then(JsonValue::as_str).map(str::trim).filter(|s| !s.is_empty()) else {
            return self.reply_refusal(verb, 201, "MissingRawId", "Supply the source SHA-256 or raw identifier.", ExitCode::Usage, vec![]);
        };
        self.survey_raw_at(session, args, verb, key)
    }

    fn survey_raw_at(&self, session: &VerifiedSession, args: &BTreeMap<String, JsonValue>, verb: &str, key: &str) -> ServiceReply {
        self.survey_raw_at_receipt(session, args, verb, key, None)
    }

    fn survey_raw_at_receipt(
        &self, session: &VerifiedSession, args: &BTreeMap<String, JsonValue>,
        verb: &str, key: &str, receipt: Option<&str>,
    ) -> ServiceReply {
        use std::io::Read;
        let bytes_requested = verb == "survey.raw.get";
        let invalid = |title: &str, why: &str| self.reply_refusal(verb, 201, title, why, ExitCode::Usage, vec![]);
        let no_chain = || self.reply_refusal(verb, 246, "NoProvenanceChain", "No verified RawObject available at this cut.", ExitCode::DomainLaw, vec![]);
        let as_of = match optional_opt_str_arg(args, "as_of") { Ok(v) => v, Err(m) => return invalid("InvalidAsOf", m) };
        let expected = match optional_opt_str_arg(args, "expected_sha256") {
            Ok(Some(s)) if s.trim().len() == 64 && s.trim().bytes().all(|b| b.is_ascii_hexdigit()) => Some(s.trim().to_ascii_lowercase()),
            Ok(None) => None,
            _ => return invalid("InvalidExpectedSha256", "expected_sha256 must be 64 hex characters."),
        };
        let hash_key = key.strip_prefix("sha256:").unwrap_or(key);
        let by_hash = hash_key.len() == 64 && hash_key.bytes().all(|b| b.is_ascii_hexdigit());
        let page_error = || invalid("InvalidByteRange", "Use --limit 1 through 262144. For continuation supply --byte-offset, --as-of and the full source SHA-256.");
        let limit = match args.get("limit") {
            Some(v) => match json_u64(v).filter(|n| (1..=262144).contains(n)) { Some(n) if bytes_requested => Some(n), _ => return page_error() },
            None => None,
        };
        let offset = match args.get("byte_offset") {
            Some(v) => match json_u64(v) { Some(n) if limit.is_some() => n, _ => return page_error() },
            None => 0,
        };
        if offset > 0 && (as_of.is_none() || (!by_hash && expected.is_none())) { return page_error(); }
        let Some(id) = as_of.as_deref().or(self.latest_anchor_id.as_deref()) else { return no_chain(); };
        let Some(anchor) = self.anchor_at(id) else {
            return self.reply_refusal(verb, 561, "UnknownAnchor", "The requested anchor is unavailable.", ExitCode::Conflict, vec![]);
        };
        let Some(head) = anchor.contexts.get(&ContextId::CellSrc) else { return no_chain(); };
        let mut denied = false;
        for batch in self.ledger.batches_for(ContextId::CellSrc).iter().rev() {
            if batch.seq > head.seq { continue; }
            for delta in batch.deltas.iter().rev() {
                let harvested = delta.kind == "harvest.run";
                if !harvested && delta.kind != "raw.register" { continue; }
                let Some(root) = delta.cas_root else { continue; };
                let root_hex = root.to_hex();
                let raw_id = format!("raw_{}", &root_hex[..16]);
                if !by_hash && key != raw_id { continue; }
                let Ok(JsonValue::Object(map)) = json::parse(&delta.payload) else { continue; };
                let field = |k: &str| map.get(k).and_then(JsonValue::as_str);
                let Some(sha) = field("raw_sha256") else { continue; };
                if by_hash && !sha.eq_ignore_ascii_case(hash_key) { continue; }
                if receipt.is_some_and(|digest| batch.digest().to_hex() != digest) { continue; }
                // The original grant is audit evidence only. Recheck both the
                // session and the current policy even on historical reads.
                let permitted = || {
                    #[cfg(feature = "m0")]
                    { crate::harvester::authority::permits_replay(&self.data_dir, &session.world.to_string(), &map) }
                    #[cfg(not(feature = "m0"))]
                    { false }
                };
                if harvested {
                    if !session.roles.contains(&ServiceRoleCap::OperatorRead) && !session.roles.contains(&ServiceRoleCap::Harvester) { continue; }
                    if !permitted() { denied = true; continue; }
                    #[cfg(feature = "m0")]
                    if !crate::harvester::authority::capture_matches(&self.data_dir, &map, &delta.payload) { return no_chain(); }
                } else {
                    if field("raw_id") != Some(raw_id.as_str()) { return no_chain(); }
                    let Some(locator) = field("locator") else { return no_chain(); };
                    if !crate::question_verbs::manual_source_allowed(&delta.subject, locator) {
                        denied = true;
                        continue;
                    }
                }
                if delta.lane != "harvester" || field("source_key") != Some(delta.subject.as_str())
                    || field("cas_root") != Some(root_hex.as_str()) { return no_chain(); }
                let Ok(mut reader) = self.cas.open_verified(root) else { return no_chain(); };
                let total = reader.manifest().total_bytes;
                if map.get("bytes").and_then(json_u64) != Some(total) || sha != reader.manifest().raw_sha256_hex() { return no_chain(); }
                if expected.as_deref().is_some_and(|exp| exp != sha) {
                    return self.reply_refusal(verb, 247, "ReparseMismatch", "The verified source SHA-256 differs from the expected digest.", ExitCode::DomainLaw, vec![]);
                }
                let mut data = BTreeMap::from([
                    ("raw_id".into(), JsonValue::string(&raw_id)),
                    ("cell_src_seq".into(), JsonValue::unsigned(batch.seq)),
                    ("batch_digest".into(), JsonValue::string(batch.digest().to_hex())),
                    ("cas_blake3".into(), JsonValue::string(root_hex)),
                    ("raw_sha256".into(), JsonValue::string(sha)),
                    ("bytes".into(), JsonValue::unsigned(total)),
                ]);
                for k in ["source_key", "locator", "host_class", "recorded_at_unix"] {
                    if let Some(v) = map.get(k) { data.insert(k.to_owned(), v.clone()); }
                }
                if harvested {
                    let Some(endpoint) = field("endpoint") else { return no_chain(); };
                    data.insert("locator".into(), JsonValue::string(endpoint));
                    for k in ["request_id", "feed", "retrieved_at_unix", "loopback_fixture", "policy_version"] {
                        if let Some(v) = map.get(k) { data.insert(k.to_owned(), v.clone()); }
                    }
                }
                let summary = if bytes_requested {
                    if offset >= total && offset != 0 { return page_error(); }
                    let count = limit.unwrap_or(total).min(total - offset);
                    if count > (json::MAX_BYTES / 2) as u64 { return page_error(); }
                    if offset > 0 && std::io::copy(&mut reader.by_ref().take(offset), &mut std::io::sink()).ok() != Some(offset) { return no_chain(); }
                    let mut bytes = vec![0; count as usize];
                    if reader.read_exact(&mut bytes).is_err() { return no_chain(); }
                    if limit.is_some() {
                        let end = offset + count;
                        data.insert("byte_offset".into(), JsonValue::unsigned(offset));
                        data.insert("page_bytes".into(), JsonValue::unsigned(count));
                        data.insert("next_offset".into(), if end < total { JsonValue::unsigned(end) } else { JsonValue::Null });
                    } else {
                        data.insert("raw_utf8".into(), std::str::from_utf8(&bytes).ok().map(JsonValue::string).unwrap_or(JsonValue::Null));
                    }
                    data.insert("raw_hex".into(), JsonValue::string(hex_bytes(&bytes)));
                    format!("retrieved {count} verified bytes of {raw_id} at offset {offset}")
                } else {
                    data.insert("provenance_verified".into(), JsonValue::Bool(true));
                    data.insert("kind".into(), JsonValue::string("raw_object"));
                    data.insert("fact_id".into(), JsonValue::string(key));
                    data.insert("owning_context".into(), JsonValue::string("CELL-SRC"));
                    format!("provenance verified for {raw_id} (CELL-SRC seq {})", batch.seq)
                };
                if harvested && !permitted() { denied = true; continue; }
                let reply = self.reply_ok(verb, Some(anchor.anchor_id.clone()), data, summary);
                if reply.exit == ExitCode::Ok && crate::daemon::check_success_wire_reply(&reply).is_err() { return page_error(); }
                return reply;
            }
        }
        if denied {
            return self.reply_refusal(verb, 344, "GrantConditionsExceeded", "The current grant does not authorize this raw read.", ExitCode::Authorization, vec![]);
        }
        no_chain()
    }

    #[cfg(feature = "m0")]
    fn reply_vintage_error(&self, verb: &str, err: fpline_harvest::vintage::VintageError) -> ServiceReply {
        let (code, title, exit) = match (err.refusal_code(), err.refusal_title()) {
            (Some(614), Some(t)) => (614, t, ExitCode::Authorization),
            (Some(c), Some(t)) => (c, t, ExitCode::DomainLaw),
            _ => match err {
                fpline_harvest::vintage::VintageError::AmbiguousAmendment(_) => (201, "AmbiguousAmendment", ExitCode::DomainLaw),
                _ => (201, "InvalidVintageRequest", ExitCode::Usage),
            },
        };
        self.reply_refusal(verb, code, title, &err.to_string(), exit, vec![])
    }

    /// `fpline survey vintage list` (`BD-051`, §47.7/§47.11): ordered distinct vintages for a series.
    #[cfg(feature = "m0")]
    pub(crate) fn handle_survey_vintage_list(&self, session: &VerifiedSession, args: &BTreeMap<String, JsonValue>) -> ServiceReply {
        if let Err(e) = self.sessions.require_role(session, ServiceRoleCap::PublicRead) { return self.reply_auth_err("survey.vintage.list", &e); }
        let Ok(raw) = json::encode(&JsonValue::Object(args.clone())) else { return self.reply_refusal("survey.vintage.list", 542, "EncodeFailed", "failed encoding vintage list args.", ExitCode::Degraded, vec![]); };
        let bytes = match fpline_filing::vintage_codec::run_vintage_list_json(&raw) { Ok(b) => b, Err(e) => return self.reply_vintage_error("survey.vintage.list", e) };
        let Ok(JsonValue::Object(mut data)) = json::parse(&bytes) else { return self.reply_refusal("survey.vintage.list", 542, "EncodeFailed", "failed decoding vintage list response.", ExitCode::Degraded, vec![]); };
        let skey = data.get("source_key").and_then(JsonValue::as_str).unwrap_or_default().to_owned();
        let raw_matches = self.ledger.batches_for(ContextId::CellSrc).iter()
            .flat_map(|b| b.deltas.iter())
            .filter(|d| d.kind == "raw.register" && d.subject == skey)
            .count() as u64;
        data.insert("cell_src_raw_matches".into(), JsonValue::unsigned(raw_matches));
        let n = data.get("vintage_count").and_then(json_u64).unwrap_or(0);
        self.reply_ok_latest("survey.vintage.list", data, format!("survey vintage list ({skey}): {n} vintage(s)"))
    }

    /// `fpline survey vintage diff` (`BD-051`, §47.7/§47.11): typed schedule/concept diff between vintages.
    #[cfg(feature = "m0")]
    pub(crate) fn handle_survey_vintage_diff(&self, session: &VerifiedSession, args: &BTreeMap<String, JsonValue>) -> ServiceReply {
        if let Err(e) = self.sessions.require_role(session, ServiceRoleCap::PublicRead) { return self.reply_auth_err("survey.vintage.diff", &e); }
        let Ok(raw) = json::encode(&JsonValue::Object(args.clone())) else { return self.reply_refusal("survey.vintage.diff", 542, "EncodeFailed", "failed encoding vintage diff args.", ExitCode::Degraded, vec![]); };
        let bytes = match fpline_filing::vintage_codec::run_vintage_diff_json(&raw) { Ok(b) => b, Err(e) => return self.reply_vintage_error("survey.vintage.diff", e) };
        let Ok(JsonValue::Object(data)) = json::parse(&bytes) else { return self.reply_refusal("survey.vintage.diff", 542, "EncodeFailed", "failed decoding vintage diff response.", ExitCode::Degraded, vec![]); };
        let n = data.get("diff_count").and_then(json_u64).unwrap_or(0);
        self.reply_ok_latest("survey.vintage.diff", data, format!("survey vintage diff: {n} difference(s)"))
    }

    /// The caller supplies the extraction. Bind its raw input to a retained
    /// CELL-SRC receipt without certifying the parser, token or publication.
    #[cfg(feature = "m0")]
    fn survey_vintage_source(
        &self, session: &VerifiedSession, anchor: &str, fact: &JsonValue,
        decision: Option<Instant>,
    ) -> Result<JsonValue, ServiceReply> {
        const VERB: &str = "survey.vintage.get";
        let missing = || self.reply_refusal(VERB, 246, "NoProvenanceChain",
            "The selected fact does not match a retained source receipt at this anchor.",
            ExitCode::DomainLaw, vec![]);
        let admission = fact.get("admission").ok_or_else(missing)?;
        let provenance = fact.get("provenance").ok_or_else(missing)?;
        let sha = provenance.get("raw_sha256").and_then(JsonValue::as_str).ok_or_else(missing)?;
        let receipt = provenance.get("harvest_receipt_digest").and_then(JsonValue::as_str).ok_or_else(missing)?;
        let admitted_id = admission.get("anchor_id").and_then(JsonValue::as_str).ok_or_else(missing)?;
        let admitted = self.anchor_at(admitted_id).ok_or_else(missing)?;
        let cut = self.anchor_at(anchor).ok_or_else(missing)?;
        let src = admitted.contexts.get(&ContextId::CellSrc).ok_or_else(missing)?;
        let number = |id| fpline_ledger::anchor::anchor_number(id).ok_or_else(missing);
        if number(admitted_id)? > number(anchor)? || admitted.contexts.iter().any(|(ctx, head)|
            head.seq > cut.contexts.get(ctx).map_or(0, |h| h.seq))
            || admission.get("admission_seq").and_then(json_u64) != Some(src.seq)
            || admission.get("parser_id") != provenance.get("parser_id")
            || admission.get("parser_version") != provenance.get("parser_version")
        {
            return Err(missing());
        }

        // Look up the specific registration, even if identical bytes were
        // acquired again. Recheck current grants and the physical CAS object.
        let args = BTreeMap::from([("as_of".into(), JsonValue::string(admitted_id))]);
        let raw = self.survey_raw_at_receipt(session, &args, VERB, sha, Some(receipt));
        if raw.exit != ExitCode::Ok { return Err(raw); }
        let data = raw.envelope.data();
        if data.get("source_key") != fact.get("source_key")
            || data.get("cas_blake3") != provenance.get("cas_blake3")
            || data.get("raw_sha256") != Some(&JsonValue::string(sha))
            || data.get("batch_digest") != Some(&JsonValue::string(receipt))
        {
            return Err(missing());
        }
        let raw_seq = data.get("cell_src_seq").and_then(json_u64).ok_or_else(missing)?;
        let raw_digest = Digest::parse_hex(receipt).map_err(|_| missing())?;
        let kind = if let Some(retrieved) = data.get("retrieved_at_unix") {
            if Some(retrieved) != fact.get("retrieved_at_unix_secs") { return Err(missing()); }
            "harvest.run"
        } else if data.contains_key("recorded_at_unix") {
            "raw.register"
        } else {
            return Err(missing());
        };
        if let Some(at) = decision {
            let mut ready = BTreeMap::new();
            let references = [
                ContextRef { context: ContextId::CellSrc, seq: raw_seq, digest: raw_digest },
                ContextRef { context: ContextId::CellSrc, seq: src.seq, digest: src.digest },
            ];
            if admitted.record_time.supported().latest() > at || references.into_iter().any(|reference|
                !crate::filing_store::operationally_available(&self.ledger, reference, at, &mut ready))
            {
                return Err(self.reply_refusal(VERB, 208, "AvailabilityLookahead",
                    "The retained source or its admission was not available by the decision.",
                    ExitCode::DomainLaw, vec![]));
            }
        }
        let mut binding = BTreeMap::from([
            ("kind".into(), JsonValue::string(kind)),
            ("cell_src_seq".into(), JsonValue::unsigned(raw_seq)),
            ("batch_digest".into(), JsonValue::string(receipt)),
            ("raw_id".into(), data.get("raw_id").cloned().ok_or_else(missing)?),
            ("bytes".into(), data.get("bytes").cloned().ok_or_else(missing)?),
        ]);
        for name in ["loopback_fixture", "retrieved_at_unix", "recorded_at_unix"] {
            if let Some(value) = data.get(name) {
                binding.insert(name.into(), value.clone());
            }
        }
        Ok(JsonValue::Object(binding))
    }

    /// Select a specific retained filing or verify its eligibility at a decision.
    #[cfg(feature = "m0")]
    fn retained_filing_vintage(&self, session: &VerifiedSession, args: &BTreeMap<String, JsonValue>) -> ServiceReply {
        use crate::filing_wire::{publication_time, vintage};
        use fpline_envelope::wire_args::parse_int_arg;
        let verb = "survey.vintage.get";
        if let Err(error) = self.sessions.require_role(session, ServiceRoleCap::OperatorRead) {
            return self.reply_auth_err(verb, &error);
        }
        let usage = || self.reply_refusal(verb, 201, "InvalidRetainedVintage",
            "Use a canonical filing fact ID, an anchor and optionally a decision time. Omit series inputs.",
            ExitCode::Usage, vec![]);
        if args.keys().any(|k| !matches!(k.as_str(), "fact_id" | "anchor" | "cut_unix_secs")) {
            return usage();
        }
        let Some(id) = args.get("fact_id").and_then(JsonValue::as_str)
            .filter(|id| crate::filing_access::is_extracted_fact_id(id)) else { return usage(); };
        let Some(aid) = args.get("anchor").and_then(JsonValue::as_str)
            .filter(|id| fpline_ledger::anchor::anchor_number(id).is_some()) else { return usage(); };
        let decision = match args.get("cut_unix_secs") {
            None => None,
            Some(JsonValue::Number(_)) => match parse_int_arg::<i64>(args, "cut_unix_secs") {
                Ok(seconds) => Some(Instant::from_unix_seconds(seconds)),
                Err(_) => return usage(),
            },
            _ => return usage(),
        };
        let Some(anchor) = self.anchor_at(aid) else {
            return self.reply_refusal(verb, 561, "UnknownAnchor", "The requested filing anchor is unavailable.", ExitCode::Conflict, vec![]);
        };
        let cut = match self.filing_read_cut(session, verb,
            &BTreeMap::from([("as_of".into(), JsonValue::string(aid))]), false) {
            Ok(cut) if cut.anchor_id == aid => cut,
            Ok(_) => return self.reply_refusal(verb, 561, "StaleAnchor", "The served filing cut changed.", ExitCode::Conflict, vec![]),
            Err(reply) => return *reply,
        };
        let at_cut = |reply| self.filing_reply_at_cut(reply, &cut);
        if decision.is_some_and(|at| at > anchor.record_time.supported().earliest()) {
            return at_cut(self.reply_refusal(verb, 208, "AvailabilityLookahead",
                "Decision time is later than the supported filing cut.", ExitCode::DomainLaw, vec![]));
        }
        // This read rechecks current access even for a historical decision.
        // Supplying a decision also requires the named fact to win LatestAsKnownAt.
        let view = match self.read_extracted_filing_at(session, id, aid, None, decision, verb) {
            Ok(fpline_claim::Projected::Visible(view)) => view,
            // Operational recovery omits entire batches recorded too late.
            // Distinguish that from a missing fact only when the caller can
            // independently see the exact admission under current grants.
            Ok(fpline_claim::Projected::NotFound) if decision.is_some_and(|at| {
                matches!(self.read_extracted_filing_at(session, id, aid, None, None, verb),
                    Ok(fpline_claim::Projected::Visible(exact))
                        if !crate::filing_store::operationally_available(
                            &self.ledger, exact.committed, at, &mut BTreeMap::new()))
            }) => return at_cut(self.reply_refusal(verb, 208, "AvailabilityLookahead",
                "The filing or a prerequisite was recorded after the decision.",
                ExitCode::DomainLaw, vec![])),
            Ok(_) => return at_cut(self.reply_refusal(verb, 246, "NoProvenanceChain",
                "No verified filing version is available at this cut.", ExitCode::DomainLaw, vec![])),
            Err(reply) => return at_cut(*reply),
        };
        let fact = &view.fact;
        let label = if decision.is_some() { "operational_as_known_at" } else { "exact_admission" };
        let issuer = vintage(fact.key().vintage);
        let data = BTreeMap::from([
            ("input_basis".into(), JsonValue::string("retained_filing")),
            ("read_label".into(), JsonValue::string(label)),
            ("cut_unix_secs".into(), args.get("cut_unix_secs").cloned().unwrap_or(JsonValue::Null)),
            ("fact_id".into(), JsonValue::string(fact.id().as_str())),
            ("fact_digest".into(), JsonValue::string(fact.digest().to_hex())),
            ("filing_id".into(), JsonValue::string(fact.filing_id().as_str())),
            ("issuer_vintage".into(), issuer),
            ("publication_time".into(), publication_time(fact.publication_time())),
            ("cell_fil_seq".into(), JsonValue::unsigned(view.committed.seq)),
            ("cell_src_seq".into(), JsonValue::unsigned(view.capture.seq)),
            ("raw_sha256".into(), JsonValue::string(fact.source_sha256().to_hex())),
            ("raw_cas_blake3".into(), JsonValue::string(view.raw_cas_root.to_hex())),
            ("fact_cas_blake3".into(), JsonValue::string(view.fact_cas_root.to_hex())),
            ("admission_cas_blake3".into(), JsonValue::string(view.admission_cas_root.to_hex())),
            ("availability_witness_cas_blake3".into(), JsonValue::string(view.witness_cas_root.to_hex())),
        ]);
        self.reply_ok(verb, Some(aid.to_owned()), data,
            format!("{id} issuer vintage {:?} ({label}, CELL-FIL sequence {})", fact.key().vintage, view.committed.seq))
    }

    /// `fpline survey vintage get` (`BD-051`, §47.7/§47.11) accepts a retained ID or a supplied series.
    #[cfg(feature = "m0")]
    pub(crate) fn handle_survey_vintage_get(&self, session: &VerifiedSession, args: &BTreeMap<String, JsonValue>) -> ServiceReply {
        if let Err(e) = self.sessions.require_role(session, ServiceRoleCap::PublicRead) { return self.reply_auth_err("survey.vintage.get", &e); }
        if self.measured_k_failure("KA-DATA-04") {
            return self.reply_vintage_error("survey.vintage.get",
                fpline_harvest::vintage::VintageError::KaData04Failed("KA-DATA-04 failed"));
        }
        if args.contains_key("fact_id") || args.contains_key("cut_unix_secs") {
            return self.retained_filing_vintage(session, args);
        }
        let (default_cut_seq, served_anchor) = match optional_opt_str_arg(args, "anchor") {
            Ok(Some(aid)) => {
                let Some(a) = self.anchor_at(&aid) else {
                    return self.reply_refusal("survey.vintage.get", 561, "UnknownAnchor", &format!("Requested anchor '{aid}' does not exist."), ExitCode::Conflict, vec![]);
                };
                (a.contexts.get(&ContextId::CellSrc).map_or(0, |h| h.seq), Some(a.anchor_id.clone()))
            }
            Ok(None) => (u64::MAX, None),
            Err(m) => return self.reply_refusal("survey.vintage.get", 201, "InvalidAnchor", m, ExitCode::Usage, vec![]),
        };
        let Ok(raw) = json::encode(&JsonValue::Object(args.clone())) else { return self.reply_refusal("survey.vintage.get", 542, "EncodeFailed", "failed encoding vintage get args.", ExitCode::Degraded, vec![]); };
        let bytes = match fpline_filing::vintage_codec::run_vintage_get_json(&raw, default_cut_seq) { Ok(b) => b, Err(e) => return self.reply_vintage_error("survey.vintage.get", e) };
        let Ok(JsonValue::Object(mut data)) = json::parse(&bytes) else { return self.reply_refusal("survey.vintage.get", 542, "EncodeFailed", "failed decoding vintage get response.", ExitCode::Degraded, vec![]); };
        data.insert("input_basis".into(), JsonValue::string("supplied_bundle"));
        if let (Some(anchor), Some(fact)) = (served_anchor.as_deref(), data.get("fact")) {
            let decision = match data.get("read_label").and_then(JsonValue::as_str) {
                Some("historical_public_reconstruction") => None,
                _ => match data.get("as_of_unix_secs").and_then(|value| match value {
                    JsonValue::Number(s) => s.parse::<i64>().ok(),
                    _ => None,
                }) {
                    Some(at) => Some(Instant::from_unix_seconds(at)),
                    _ => return self.reply_refusal("survey.vintage.get", 542, "EncodeFailed",
                        "Missing decision time in vintage result.", ExitCode::Degraded, vec![]),
                },
            };
            let source = match self.survey_vintage_source(session, anchor, fact, decision) {
                Ok(source) => source,
                Err(reply) => return reply,
            };
            data.insert("verified_raw_source".into(), source);
        }
        let lbl = data.get("read_label").and_then(JsonValue::as_str).unwrap_or("operational");
        let res = data.get("resolution").and_then(JsonValue::as_str).unwrap_or("unknown");
        let summary = format!("survey vintage get ({lbl}): {res}");
        self.reply_ok("survey.vintage.get", served_anchor, data, summary)
    }
}

use fpline_envelope::wire_args::{
    OpenDecisionEval, decision_time, evaluate_open_decisions, parse_string_list_arg,
};
#[cfg(feature = "m0")]
pub(crate) use fpline_formats::hex::decode as decode_hex_bytes;
#[cfg(feature = "m0")]
pub(crate) use fpline_units::rational::parse_rational_str;

#[cfg(feature = "m0")]
fn decode_position_coverage_map(m: &BTreeMap<String, JsonValue>) -> Result<fpline_ratebase::position_event::SettlementCoverageRow, &'static str> {
    let raw = json::encode(&JsonValue::Object(m.clone())).map_err(|_| "encode coverage")?;
    let p = fpline_filing::vault_codec::decode_position_coverage_json(&raw)?;
    Ok(fpline_ratebase::position_event::SettlementCoverageRow { system_key: p.system_key, outcome: p.outcome, search_record_digest: p.search_record_digest, available_at_unix_secs: p.available_at_unix_secs })
}

#[cfg(feature = "m0")]
fn decode_position_event_map(m: &BTreeMap<String, JsonValue>) -> Result<fpline_ratebase::position_event::PositionEvent, &'static str> {
    use fpline_filing::vault_codec::{ParsedEffectiveDateRoute as PR, ParsedPositionEventKind as PK};
    use fpline_ratebase::position_event::{CalendarDate, EffectiveDateRoute, LegalStatusKind, PositionEvent, PositionEventKind};
    let raw = json::encode(&JsonValue::Object(m.clone())).map_err(|_| "encode event")?;
    let p = fpline_filing::vault_codec::decode_position_event_json(&raw)?;
    let cd = |(y, mo, d)| CalendarDate::new(y, mo, d);
    let kind = match p.kind {
        PK::OilIndexCeilingEffective { index_year_start, route } => PositionEventKind::OilIndexCeilingEffective {
            index_year_start: cd(index_year_start).ok_or("invalid index_year_start")?,
            route: match route { PR::Order(docket) => EffectiveDateRoute::Order { docket }, PR::OilNotice342_3a(notice_ref) => EffectiveDateRoute::OilNotice342_3a { notice_ref }, PR::Withheld(reason) => EffectiveDateRoute::Withheld { reason } },
        },
        PK::SettlementMoratoriumEnd(elibrary_accession) => PositionEventKind::SettlementMoratoriumEnd { elibrary_accession },
        PK::SettlementComeback(elibrary_accession) => PositionEventKind::SettlementComeback { elibrary_accession },
        PK::ContractExpiry(source_selection_rule) => PositionEventKind::ContractExpiry { source_selection_rule },
        PK::RofrWindow { .. } => return Err("ROFR windows require the controlling agreement".into()),
    };
    let event_date = match p.event_date { None => None, Some(ymd) => Some(cd(ymd).ok_or("invalid event_date")?) };
    let legal_status = match p.legal_status.as_str() {
        "effective" => LegalStatusKind::Effective, "effective_subject_to_refund" => LegalStatusKind::EffectiveSubjectToRefund,
        "final" => LegalStatusKind::Final, "suspended" => LegalStatusKind::Suspended, "proposed" => LegalStatusKind::Proposed,
        "draft" => LegalStatusKind::Draft, "withdrawn" => LegalStatusKind::Withdrawn, "vacated" => LegalStatusKind::Vacated,
        _ => return Err("invalid legal_status"),
    };
    Ok(PositionEvent { event_id: String::new(), event_key: p.event_key, version: p.version, supersedes: p.supersedes, right_id: p.right_id, system_key: p.system_key, kind, event_date, legal_fact_id: p.legal_fact_id, legal_fact_digest: p.legal_fact_digest, legal_status, available_at_unix_secs: p.available_at_unix_secs, digest: Digest::from_bytes([0u8; 32]) })
}

#[cfg(feature = "m0")]
pub(crate) fn encode_position_event_map(e: &fpline_ratebase::position_event::PositionEvent) -> BTreeMap<String, JsonValue> {
    use fpline_filing::vault_codec::{ParsedEffectiveDateRoute as PR, ParsedPositionEvent, ParsedPositionEventKind as PK};
    use fpline_ratebase::position_event::{EffectiveDateRoute, LegalStatusKind, PositionEventKind};
    let legal_status = match e.legal_status {
        LegalStatusKind::Effective => "effective", LegalStatusKind::EffectiveSubjectToRefund => "effective_subject_to_refund",
        LegalStatusKind::Final => "final", LegalStatusKind::Suspended => "suspended", LegalStatusKind::Proposed => "proposed",
        LegalStatusKind::Draft => "draft", LegalStatusKind::Withdrawn => "withdrawn", LegalStatusKind::Vacated => "vacated",
        LegalStatusKind::Filed => "filed",
    }.to_owned();
    let kind = match &e.kind {
        PositionEventKind::OilIndexCeilingEffective { index_year_start, route } => PK::OilIndexCeilingEffective {
            index_year_start: (index_year_start.year, index_year_start.month, index_year_start.day),
            route: match route { EffectiveDateRoute::Order { docket } => PR::Order(docket.clone()), EffectiveDateRoute::OilNotice342_3a { notice_ref } => PR::OilNotice342_3a(notice_ref.clone()), EffectiveDateRoute::Withheld { reason } => PR::Withheld(reason.clone()) },
        },
        PositionEventKind::SettlementMoratoriumEnd { elibrary_accession } => PK::SettlementMoratoriumEnd(elibrary_accession.clone()),
        PositionEventKind::SettlementComeback { elibrary_accession } => PK::SettlementComeback(elibrary_accession.clone()),
        PositionEventKind::ContractExpiry { source_selection_rule } => PK::ContractExpiry(source_selection_rule.clone()),
        PositionEventKind::RofrWindow { clause, closes_exclusive: d } => PK::RofrWindow {
            clause: clause.clone(), closes_exclusive: (d.year, d.month, d.day),
        },
    };
    let wire = ParsedPositionEvent { event_key: e.event_key.clone(), version: e.version, supersedes: e.supersedes.clone(), right_id: e.right_id.clone(), system_key: e.system_key.clone(), kind, event_date: e.event_date.map(|d| (d.year, d.month, d.day)), legal_fact_id: e.legal_fact_id.clone(), legal_fact_digest: e.legal_fact_digest, legal_status, available_at_unix_secs: e.available_at_unix_secs };
    let bytes = fpline_filing::vault_codec::encode_position_event_json(&wire, &e.event_id, e.digest).unwrap_or_else(|_| b"{}".to_vec());
    match json::parse(&bytes) { Ok(JsonValue::Object(m)) => m, _ => BTreeMap::new() }
}

#[cfg(feature = "m0")]
pub(crate) fn m0_xwalk_policy() -> Result<fpline_crosswalk::normalization::NamePolicy, String> {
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
    fpline_crosswalk::identity::IdentifierScheme::from_wire_str(s)
}
