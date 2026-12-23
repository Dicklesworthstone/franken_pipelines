//! Reader-question registry executor (`BD-048`, `BD-096`), durable obligations (`BD-028`),
//! NS-10 bare `fpline` orientation, and daemon-side `survey.source.harvest` (`BD-953`).

#[cfg(feature = "m1")]
mod books;
mod company;
mod posting;
mod provenance;
#[cfg(feature = "m0")]
#[path = "pct_discovery.rs"]
mod pct_discovery;

use std::collections::BTreeMap;
use std::path::Path;
use std::sync::OnceLock;

use fpline_automata::{
    AutomatonTable, ObligationCatalog, ObligationKind, ObligationLedger, ObligationTransition,
};
use fpline_core::hash::hash;
use fpline_core::{Digest, WorldId};
use fpline_envelope::wire_args::{expand_slot_template, question_card_full, question_card_summary};
use fpline_envelope::{
    Action, ActionBindings, ActionContext, ActionKey, ActionSpec, Envelope, EnvelopeSpec,
    ExitCode, JsonValue, KeySpec, McpRoute, Mode, json,
};
use fpline_ledger::{ContextId, DeltaRecord, HeadWitness};
use fpline_object::RawProvenance;
use fpline_registry::canonical::CanonicalQuestions;
use fpline_runtime::storage::{
    DurabilityClass, DurableFs, IntegrityCheck, OsDurableFs, publish_durable_with_fs,
};
use fpline_time::{Instant, TimeEvidence, TimeSource};

use crate::daemon::{
    ServiceNode, ServiceReply, optional_bool_arg, optional_opt_str_arg,
    wall_clock_seconds,
};
use crate::idempotency::StoredIdempotencyRecord;
use crate::session::{CallerSurface, ServiceRoleCap, VerifiedSession};

const EMBED_OBLIGATIONS_TOML: &str = include_str!("../../../registries/obligations.toml");
const EMBED_AUTOMATA_TOMLS: [(&str, &str); 6] = [
    ("posting", include_str!("../../../registries/automata/posting.toml")),
    ("effect", include_str!("../../../registries/automata/effect.toml")),
    ("harvest", include_str!("../../../registries/automata/harvest.toml")),
    ("episode", include_str!("../../../registries/automata/episode.toml")),
    ("close", include_str!("../../../registries/automata/close.toml")),
    ("nomination", include_str!("../../../registries/automata/nomination.toml")),
];

pub(crate) struct VerifiedAutomataBundle {
    pub catalog: ObligationCatalog,
    pub tables: BTreeMap<String, AutomatonTable>,
}

/// Load and Tarjan-SCC-verify all 6 embedded `registries/automata/*.toml` tables and
/// `registries/obligations.toml` once at daemon boot (`BD-028`).
pub(crate) fn verify_embedded_automata() -> Result<&'static VerifiedAutomataBundle, String> {
    static CELL: OnceLock<Result<VerifiedAutomataBundle, String>> = OnceLock::new();
    match CELL.get_or_init(|| {
        let catalog = ObligationCatalog::load(EMBED_OBLIGATIONS_TOML)?;
        let mut tables = BTreeMap::new();
        for (name, src) in EMBED_AUTOMATA_TOMLS {
            let table = AutomatonTable::load(src).map_err(|e| format!("automaton {name}: {e}"))?;
            tables.insert(name.to_owned(), table);
        }
        Ok(VerifiedAutomataBundle { catalog, tables })
    }) {
        Ok(b) => Ok(b),
        Err(e) => Err(e.clone()),
    }
}

fn valid_question_slot(name: &str, kind: &str, value: &str) -> bool {
    if value.trim().is_empty() || value.chars().any(char::is_control) { return false; }
    let digest_id = |prefix: &str, len| value.strip_prefix(prefix).is_some_and(|s|
        s.len() == len && s.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f')));
    match kind {
        "books_id" => matches!(value, "bk_gas" | "bk_oil"),
        "books_month" => value.len() == 7 && value.split_once('-').is_some_and(|(year, month)| {
            year.len() == 4 && year.bytes().all(|b| b.is_ascii_digit())
                && month.bytes().all(|b| b.is_ascii_digit())
                && month.parse::<u8>().is_ok_and(|m| (1..=12).contains(&m))
        }),
        "books_account" => value.len() <= 16 && value.split('.').all(|part|
            !part.is_empty() && part.bytes().all(|b| b.is_ascii_digit())),
        #[cfg(feature = "m1")]
        "books_rules" => value == fpline_books::metrics::VERSION,
        "anchor_id" => (name == "to" && value == "latest")
            || fpline_ledger::anchor::anchor_number(value).is_some(),
        "filing_subject" => fpline_registry::canonical::valid_filing_subject(value),
        #[cfg(feature = "m0")]
        "coverage_system" => fpline_claim::ScopeId::parse(value).is_ok(),
        "ebb_pipeline" | "ebb_dataset" => value.strip_prefix("ebb.").is_some_and(|s|
            !s.is_empty() && s.len() <= 32 && s.bytes().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit())),
        "retention_view" => matches!(value, "summary" | "evidence"),
        "pct_page_size" => value.parse::<u8>().is_ok_and(|n| (1..=16).contains(&n) && value == n.to_string()),
        "pct_cursor" => value.len() <= 16 * 1024 && value.is_ascii(),
        "company_id" => value.strip_prefix('C').is_some_and(|digits|
            digits.len() == 6 && digits.bytes().all(|b| b.is_ascii_digit())),
        "phmsa_opid" => value.parse::<fpline_core::Opid>().is_ok_and(|id| id.get() <= 99_999),
        "witness_subject" => value.len() <= 256 && value.trim() == value,
        "unix_seconds" => value.parse::<i64>().is_ok_and(|n| n.to_string() == value),
        "year" => value.len() == 4 && value.parse::<u16>().is_ok_and(|n|
            (1900..=9999).contains(&n) && (name != "index_year" || n < 9999)),
        "movement" => value.len() <= 4096 && value == value.trim(),
        "source_feed" => value.len() <= 256 && value.split('.').all(|part| {
            !part.is_empty() && part.as_bytes()[0].is_ascii_alphanumeric()
                && part.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_'))
        }),
        "forecast_id" => digest_id("fc_", 16),
        "screen_id" => digest_id("rsc_", 16),
        "fact_id" => digest_id("ff_", 64),
        "milestone" => matches!(value.as_bytes(), [b'M', b'0'..=b'6']),
        "gate_id" | "string" => true,
        _ => false,
    }
}

/// Retain only typed catalogue fields for the dependent reads. A response
/// from a different catalogue or terms revision cannot complete this answer.
struct SourceQuestion {
    feed: String,
    epoch: JsonValue,
    digest: String,
    cards: Vec<JsonValue>,
    answers: Vec<JsonValue>,
}

impl SourceQuestion {
    fn listed(data: &BTreeMap<String, JsonValue>, feed: &str, limit: u32) -> Option<Self> {
        let JsonValue::Array(rows) = data.get("sources")? else { return None };
        let epoch @ JsonValue::Number(_) = data.get("catalog_epoch")? else { return None };
        let digest = data.get("catalog_digest")?.as_str()?;
        if rows.len() > limit as usize || data.get("count") != Some(&JsonValue::unsigned(rows.len() as u64))
            || digest.is_empty()
        {
            return None;
        }
        let mut previous = "";
        for row in rows {
            let key = row.get("source_key")?.as_str()?;
            let JsonValue::Array(feeds) = row.get("feeds")? else { return None };
            if key <= previous || !feeds.iter().any(|v| v.as_str() == Some(feed))
                || row.get("terms_digest")?.as_str()?.is_empty()
                || row.get("access_terms")?.as_str()?.is_empty()
            {
                return None;
            }
            previous = key;
        }
        Some(Self { feed: feed.into(), epoch: epoch.clone(), digest: digest.into(),
            cards: rows.clone(), answers: Vec::with_capacity(rows.len()) })
    }

    fn add_terms(&mut self, index: usize, terms: &BTreeMap<String, JsonValue>) -> Option<()> {
        let row = self.cards.get(index)?;
        if index != self.answers.len()
            || terms.get("catalog_epoch")? != &self.epoch
            || terms.get("catalog_digest")?.as_str()? != self.digest
            || terms.get("source_key")? != row.get("source_key")?
            || terms.get("terms_id")? != row.get("access_terms")?
            || terms.get("terms_digest")? != row.get("terms_digest")?
            || terms.get("valid")? != row.get("terms_valid")?
            || terms.get("licence_class")? != row.get("licence_class")?
        {
            return None;
        }
        let mut summary = BTreeMap::new();
        for field in ["source_key", "terms_id", "terms_digest", "licence_class", "attribution",
                      "artifact_scope", "publication", "owner_ruling_refs"] {
            summary.insert(field.to_owned(), terms.get(field)?.clone());
        }
        self.answers.push(JsonValue::Object(summary));
        Some(())
    }

    fn finish(self, data: &mut BTreeMap<String, JsonValue>) -> Option<String> {
        if self.answers.len() != self.cards.len() { return None; }
        let mut lines = Vec::with_capacity(self.answers.len());
        let mut blocked = false;
        for answer in &self.answers {
            let key = answer.get("source_key")?.as_str()?;
            let licence = answer.get("licence_class")?.as_str()?;
            let status = answer.get("publication")?.as_str()?;
            let reason = match status {
                "restricted" => "restricted source",
                "terms_unresolved" => "terms unresolved",
                "no_redistribution_grant" => "no redistribution grant",
                "requires_admission" => "artifact review required",
                _ => return None,
            };
            blocked |= status != "requires_admission";
            lines.push(format!("  {key} ({licence})  {reason}"));
        }
        let (status, summary) = if lines.is_empty() {
            ("no_matching_sources", format!("No registered sources match {}. Publication rights are unknown.", self.feed))
        } else if blocked {
            ("blocked", format!("Publication blocked for feed {}.", self.feed))
        } else {
            ("requires_admission", format!("Feed {} requires a publication decision for the derived artifact.", self.feed))
        };
        data.insert("feeds".into(), JsonValue::string(self.feed));
        data.insert("catalog_epoch".into(), self.epoch);
        data.insert("catalog_digest".into(), JsonValue::string(self.digest));
        data.insert("source_count".into(), JsonValue::unsigned(self.answers.len() as u64));
        data.insert("publication".into(), JsonValue::string(status));
        data.insert("sources".into(), JsonValue::Array(self.answers));
        lines.insert(0, summary);
        Some(lines.join("\n"))
    }
}

fn is_safe_request_id(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 128
        && !s.contains("..")
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-' | b'.'))
}

/// Manual declarations can narrow access, never override registry denials.
/// Check both the asserted source and the actual URL. In particular, changing
/// the source key must not turn a keyed or walled endpoint into public data.
pub(crate) fn manual_source_allowed(source: &str, locator: &str) -> bool {
    use fpline_registry::{KeyRequirement, Registry, Rows, SourceAccess};
    static CATALOG: OnceLock<Option<Registry>> = OnceLock::new();
    let Some(registry) = CATALOG.get_or_init(|| {
        Registry::load("sources", include_str!("../../../registries/sources.toml")).ok()
    }) else { return false; };
    let Rows::SourceSchema { sources, access_terms } = registry.rows() else { return false; };
    let Ok((_, host, _, _)) = crate::daemon::parse_http_endpoint_parts(locator) else { return false; };
    let mut known_host = false;
    let mut admitted_host = false;
    for card in sources {
        let same_host = card.url_template.split_once("://")
            .and_then(|(_, rest)| rest.split(['/', '?', ':']).next()) == Some(host.as_str());
        known_host |= same_host;
        if !card.source_key.eq_ignore_ascii_case(source) { continue; }
        let Some(terms) = access_terms.iter().find(|row| row.id == card.access_terms) else { return false; };
        if card.access != SourceAccess::PublicKeyless || terms.key_requirement == KeyRequirement::Required {
            return false;
        }
        // A shared host can carry independent cards. Only the named card
        // can supply its terms, never an unrelated public card on that host.
        admitted_host = same_host && terms.valid;
    }
    !known_host || admitted_host
}

enum PlanStage { Published, Replay, Conflict }

/// A worker moves a plan from pending to processed. Look in that order
/// so a concurrent move cannot make both checks report a missing file.
/// If the name disappears during verification, fail without recreating it.
fn stage_plan_once(root: &Path, pending: &Path, name: &str, bytes: &[u8]) -> Result<PlanStage, String> {
    let mut fs = OsDurableFs::new();
    let check = IntegrityCheck::Blake3(hash(bytes));
    for child in ["pending_plans", "processed_plans"] {
        let Some(dir) = crate::daemon::ensure_harvester_dir(root, Some(child), false)? else { continue; };
        let path = dir.join(name);
        if let Some(prior) = fs.read_bytes_bounded_opt(&path, json::MAX_BYTES).map_err(|e| e.to_string())? {
            if prior != bytes { return Ok(PlanStage::Conflict); }
            let mode = fs.flush_mode();
            fs.verify_and_flush_existing(&path, bytes, check, mode).map_err(|e| e.to_string())?;
            fs.flush_dir(&dir, mode).map_err(|e| e.to_string())?;
            return Ok(PlanStage::Replay);
        }
    }
    match publish_durable_with_fs(&mut fs, pending, name, bytes, check, DurabilityClass::Durable, true) {
        Ok(receipt) if receipt.preserved_existing => Ok(PlanStage::Replay),
        Ok(_) => Ok(PlanStage::Published),
        Err(e) => {
            if crate::daemon::read_bounded_regular_file(&pending.join(name), json::MAX_BYTES)
                .is_ok_and(|prior| prior != bytes) { return Ok(PlanStage::Conflict); }
            Err(e.to_string())
        }
    }
}

impl ServiceNode {
    pub(crate) fn replay_cell_post_obligations(&self) -> (ObligationLedger, Vec<JsonValue>, bool) {
        let (ledger, rows, valid, _) = self.replay_cell_post_obligations_at(None);
        (ledger, rows, valid)
    }

    fn replay_cell_post_obligations_at(&self, max_seq: Option<u64>) -> (ObligationLedger, Vec<JsonValue>, bool, posting::Book) {
        let mut ledger = ObligationLedger::new();
        let mut postings = posting::Book::default();
        let mut legacy_rows = Vec::new();
        let mut all_valid = true;
        let bundle = verify_embedded_automata().ok();
        for batch in self.ledger.batches_for(ContextId::CellPost) {
            if max_seq.is_some_and(|m| batch.seq > m) { continue; }
            for delta in &batch.deltas {
                // A preparation is not a legacy obligation. In particular
                // its scoped key and commercial terms must stay out of public reads.
                if matches!(delta.kind.as_str(), "tariff.bill.prepared.v1" | "tariff.trueup.prepared.v1" | "effect.withdrawn.v1"
                    | "batch.apportionment.prepared.v1" | "batch.cycle.prepared.v1") {
                    continue;
                }
                let Ok(JsonValue::Object(map)) = json::parse(&delta.payload) else {
                    all_valid = false;
                    continue;
                };
                if delta.kind == "obligation.transition" {
                    let Some(b) = bundle else { all_valid = false; continue; };
                    let (Some(kind), Some(ob_id), Some(tx_id), Some(event)) = (
                        map.get("kind").and_then(JsonValue::as_str).and_then(ObligationKind::parse),
                        map.get("obligation_id").and_then(JsonValue::as_str),
                        map.get("transition_id").and_then(JsonValue::as_str),
                        map.get("event").and_then(JsonValue::as_str),
                    ) else { all_valid = false; continue; };
                    let auto_name = match map.get("automaton") {
                        None => "posting",
                        Some(JsonValue::String(s)) => s.as_str(),
                        Some(_) => { all_valid = false; continue; }
                    };
                    if b.catalog.get(kind).is_some_and(|row| row.automaton != auto_name) {
                        all_valid = false;
                        continue;
                    }
                    let Some(table) = b.tables.get(auto_name) else { all_valid = false; continue; };
                    let Some(ev_dig) = map.get("evidence_digest").and_then(JsonValue::as_str).and_then(|s| Digest::parse_hex(s).ok()).filter(|d| d.as_bytes() != &[0u8; 32]) else {
                        all_valid = false;
                        continue;
                    };
                    let subject = match map.get("subject") {
                        None => delta.subject.as_str(),
                        Some(JsonValue::String(s)) => s.as_str(),
                        Some(_) => { all_valid = false; continue; }
                    };
                    let due_label = match map.get("due_label") {
                        None | Some(JsonValue::Null) => None,
                        Some(JsonValue::String(s)) => Some(s.clone()),
                        Some(_) => { all_valid = false; continue; }
                    };
                    let tx = ObligationTransition {
                        transition_id: tx_id.to_owned(), batch_id: batch.seq, obligation_id: ob_id.to_owned(),
                        kind, event: event.to_owned(),
                        subject: subject.to_owned(),
                        due_label,
                        evidence_digest: ev_dig,
                    };
                    if let Some(input) = map.get("posting_input") {
                        let Some(root) = delta.cas_root else { all_valid = false; continue; };
                        let Ok((_, stored)) = self.cas.get_verified(root) else { all_valid = false; continue; };
                        let JsonValue::Object(input) = input else { all_valid = false; continue; };
                        let mut body = map.clone();
                        body.retain(|key, _| !key.starts_with("_idem_"));
                        if !matches!(kind, ObligationKind::ObOac | ObligationKind::ObNoNotice | ObligationKind::ObPin)
                            || ob_id != delta.subject || posting::inputs(input) != *input
                            || json::encode(&JsonValue::Object(body)).as_ref().ok() != Some(&stored)
                            || ledger.get(ob_id).is_some_and(|r| r.subject != subject)
                            || postings.apply(&tx, input, batch.stack_lock_digest).is_err()
                            || map.get("posting_evidence") != postings.visible(ob_id).cloned().map(JsonValue::Object).as_ref()
                        {
                            all_valid = false;
                            continue;
                        }
                    } else if postings.visible(ob_id).is_some() || map.contains_key("posting_evidence") {
                        all_valid = false;
                        continue;
                    }
                    if ledger.apply_transition(table, &tx).is_err() || !ledger.get(ob_id).is_some_and(|r|
                        map.get("state").and_then(JsonValue::as_str) == Some(r.state.as_str())
                        && map.get("status").and_then(JsonValue::as_str) == Some(r.status.as_str()))
                    {
                        all_valid = false;
                    }
                    continue;
                }
                let mut row = map.clone();
                row.insert("cell_post_seq".into(), JsonValue::unsigned(batch.seq));
                legacy_rows.push(JsonValue::Object(row));
            }
        }
        let conserved = all_valid && ledger.verify_conservation().is_ok();
        (ledger, legacy_rows, conserved, postings)
    }

    /// `fpline obligation list [--live]` (`BD-028`, `BD-310`).
    pub(crate) fn handle_obligation_list(&self, session: &VerifiedSession, args: &BTreeMap<String, JsonValue>) -> ServiceReply {
        if let Err(e) = self.sessions.require_role(session, ServiceRoleCap::PublicRead) { return self.reply_auth_err("obligation.list", &e); }
        let live_only = match optional_bool_arg(args, "live", false) { Ok(v) => v, Err(msg) => return self.reply_refusal("obligation.list", 201, "InvalidLiveFlag", msg, ExitCode::Usage, vec![]) };
        let as_of_opt = match optional_opt_str_arg(args, "as_of") {
            Ok(Some(s)) if s.trim().is_empty() => return self.reply_refusal("obligation.list", 201, "InvalidAnchor", "as_of must be non-empty.", ExitCode::Usage, vec![]),
            Ok(o) => o.map(|s| s.trim().to_owned()),
            Err(m) => return self.reply_refusal("obligation.list", 201, "InvalidAnchor", m, ExitCode::Usage, vec![]),
        };
        let (max_gate_seq, max_dec_seq, max_post_seq, anchor) = if let Some(ref explicit) = as_of_opt {
            let Some(anc) = self.anchor_at(explicit) else {
                return self.reply_refusal("obligation.list", 561, "StaleAnchor", &format!("Unknown or retired anchor '{explicit}'."), ExitCode::Conflict, vec![]);
            };
            (
                Some(anc.contexts.get(&ContextId::CellGate).map_or(0, |h| h.seq)),
                Some(anc.contexts.get(&ContextId::CellDec).map_or(0, |h| h.seq)),
                Some(anc.contexts.get(&ContextId::CellPost).map_or(0, |h| h.seq)),
                Some(explicit.clone()),
            )
        } else {
            (None, None, None, self.latest_anchor_id.clone())
        };
        let mut items = Vec::new();

        // 1. OB-M0-STOP derived from CELL-GATE adverse hard stops & CELL-DEC stop records.
        let stop = self.compute_stop_obligation_at(max_gate_seq, max_dec_seq);
        if stop.open || !live_only {
            let latest_dec_json = stop.latest_decision.as_ref().map_or(JsonValue::Null, |d| {
                JsonValue::Object(BTreeMap::from([
                    ("decision_id".into(), JsonValue::string(&d.decision_id)),
                    ("seq".into(), JsonValue::unsigned(d.seq)),
                    ("decision".into(), JsonValue::string(&d.decision)),
                    ("gate_id".into(), JsonValue::string(&d.gate_id)),
                    ("cited_record_id".into(), JsonValue::string(&d.cited_record_id)),
                    ("reason".into(), JsonValue::string(&d.reason)),
                    ("lifts_stop".into(), JsonValue::Bool(d.lifts_stop)),
                    ("recorded_at_unix".into(), JsonValue::Number(d.recorded_at_unix.to_string())),
                    ("fix_cycle".into(), JsonValue::unsigned(d.fix_cycle)),
                ]))
            });
            items.push(JsonValue::Object(BTreeMap::from([
                ("id".into(), JsonValue::string("OB-M0-STOP")),
                ("state".into(), JsonValue::string(if stop.open { "open" } else { "discharged" })),
                ("gate_id".into(), stop.triggering_gate.map_or(JsonValue::Null, JsonValue::string)),
                ("triggering_gtr".into(), stop.triggering_gtr.map_or(JsonValue::Null, JsonValue::string)),
                ("ka_rb_01_fix_cycle".into(), JsonValue::unsigned(stop.ka_rb_01_fix_cycle)),
                ("delivery_stopped".into(), JsonValue::Bool(stop.delivery_stopped)),
                ("latest_decision".into(), latest_dec_json),
            ])));
        }

        // 2. CELL-POST automaton-verified obligations (BD-028) + legacy CELL-POST rows.
        let (ob_ledger, legacy_rows, conservation_verified, postings) = self.replay_cell_post_obligations_at(max_post_seq);
        if !conservation_verified {
            return self.reply_refusal("obligation.list", 542, "LedgerCorrupt", "CELL-POST obligation evidence failed replay.", ExitCode::Degraded, vec![]);
        }
        let persisted_ids = self.persisted_obligation_ids(&ob_ledger, max_post_seq);
        #[cfg(feature = "m1")]
        let (ob_ledger, persisted_ids) = if session.roles.contains(&ServiceRoleCap::OperatorRead)
            && matches!(session.world, WorldId::Sim { .. }) {
            let cap = anchor.as_deref().and_then(|id| self.anchor_at(id))
                .and_then(|a| a.contexts.get(&ContextId::CellMeas).map(|h| h.seq)).unwrap_or(0);
            let mut ledger = ob_ledger;
            let mut persisted = persisted_ids;
            match self.replay_meter_duties(&mut ledger, cap) {
                Ok(ids) => persisted.extend(ids),
                Err(reason) => return self.reply_refusal("obligation.list", 542, "CorrectionIntegrity", reason, ExitCode::Degraded, vec![]),
            }
            (ledger, persisted)
        } else { (ob_ledger, persisted_ids) };
        let (quiescent, unpersisted_live_ids) = match ob_ledger.check_quiescence(&persisted_ids) {
            Ok(()) => (true, Vec::new()),
            Err(r) => (false, r.unpersisted_live_ids.into_iter().map(JsonValue::string).collect()),
        };
        for rec in ob_ledger.list(live_only) {
            let mut item = BTreeMap::from([
                ("id".into(), JsonValue::string(&rec.obligation_id)),
                ("kind".into(), JsonValue::string(rec.kind.as_str())),
                ("automaton".into(), JsonValue::string(&rec.automaton)),
                ("automaton_state".into(), JsonValue::string(&rec.state)),
                ("state".into(), JsonValue::string(if rec.status.is_open() { "open" } else { rec.status.as_str() })),
                ("status".into(), JsonValue::string(rec.status.as_str())),
                ("subject".into(), JsonValue::string(&rec.subject)),
                ("due_label".into(), rec.due_label.as_ref().map_or(JsonValue::Null, JsonValue::string)),
                ((if rec.kind.as_str() == "OB-PPA" && rec.automaton == "ppa_hook" && matches!(session.world, WorldId::Sim { .. }) {
                    "cell_meas_seq"
                } else { "cell_post_seq" }).into(), JsonValue::unsigned(rec.batch_id)),
                ("last_transition_id".into(), JsonValue::string(&rec.last_transition_id)),
            ]);
            if matches!(rec.kind, ObligationKind::ObOac | ObligationKind::ObNoNotice | ObligationKind::ObPin) {
                item.insert("evidence_digest".into(), JsonValue::string(rec.evidence_digest.to_hex()));
                if let Some(view) = postings.visible(&rec.obligation_id) {
                    item.extend(view.clone());
                }
            }
            items.push(JsonValue::Object(item));
        }
        for row in legacy_rows {
            let st = row.get("state").and_then(JsonValue::as_str).unwrap_or("open");
            if live_only && st != "open" { continue; }
            items.push(row);
        }

        let mut conservation = BTreeMap::new();
        if let Ok(summary) = ob_ledger.verify_conservation() {
            for (kind, ctr) in summary.by_kind {
                conservation.insert(
                    kind.as_str().to_owned(),
                    JsonValue::Object(BTreeMap::from([("reserved".into(), JsonValue::unsigned(ctr.reserved)), ("committed".into(), JsonValue::unsigned(ctr.committed)), ("aborted".into(), JsonValue::unsigned(ctr.aborted)), ("live".into(), JsonValue::unsigned(ctr.live)),])),
                );
            }
        }

        let open_count = items
            .iter()
            .filter(|v| matches!(v.get("state").and_then(JsonValue::as_str), Some("open" | "live" | "overdue")))
            .count();
        let mut data = BTreeMap::new();
        data.insert("live_only".into(), JsonValue::Bool(live_only));
        data.insert("open_count".into(), JsonValue::unsigned(open_count as u64));
        data.insert("count".into(), JsonValue::unsigned(items.len() as u64));
        data.insert("conservation_verified".into(), JsonValue::Bool(conservation_verified));
        data.insert("quiescent".into(), JsonValue::Bool(quiescent));
        data.insert("unpersisted_live_ids".into(), JsonValue::Array(unpersisted_live_ids));
        data.insert("conservation".into(), JsonValue::Object(conservation));
        data.insert("obligations".into(), JsonValue::Array(items));
        self.reply_ok("obligation.list", anchor, data, format!("obligations: open={open_count} conserved={conservation_verified} quiescent={quiescent} (live_only={live_only})"),)
    }

    /// `fpline obligation register` (`BD-028`): keyed automaton-validated transition into `CELL-POST`.
    pub(crate) fn handle_obligation_register(&mut self, session: &VerifiedSession, args: &BTreeMap<String, JsonValue>, idem_key: Option<&str>) -> ServiceReply {
        if matches!(session.world, WorldId::Sim { .. }) {
            return self.reply_refusal_for(Some(session), Some("CELL-POST"), "obligation.register", 305, "WorldMismatch", "obligation register is refused in gym/sim worlds.", ExitCode::Authorization, vec![]);
        }
        if let Err(e) = self.sessions.require_role(session, ServiceRoleCap::FilingWrite) { return self.reply_auth_err("obligation.register", &e); }
        let (canonical_key, scoped_key, req_digest) = match self.begin_keyed_write(
            session, Some("CELL-POST"), "obligation.register", "post", "obligation_id", args, idem_key,
        ) {
            Ok(v) => v,
            Err(r) => return r,
        };

        let Some(ob_id) = args.get("id").and_then(JsonValue::as_str).filter(|s| !s.trim().is_empty()) else { return self.reply_refusal("obligation.register", 201, "MissingObligationId", "obligation register requires --id <obligation-id>.", ExitCode::Usage, vec![]); };
        let Some(kind_s) = args.get("kind").and_then(JsonValue::as_str) else { return self.reply_refusal("obligation.register", 201, "MissingKind", "obligation register requires --kind OB-PIN|OB-OAC|OB-NONOTICE|OB-SEAL|OB-CLOSE|OB-EP.", ExitCode::Usage, vec![]); };
        let Some(kind) = ObligationKind::parse(kind_s) else { return self.reply_refusal("obligation.register", 201, "InvalidKind", "Unknown obligation kind.", ExitCode::Usage, vec![]); };
        if kind == ObligationKind::ObM0Stop { return self.reply_refusal_for(Some(session), Some("CELL-POST"), "obligation.register", 306, "RoleNotHeld", "OB-M0-STOP is managed exclusively by CELL-GATE and gate.decision.register (BD-310), not obligation.register.", ExitCode::Authorization, vec![]); }
        let Some(event) = args.get("event").and_then(JsonValue::as_str).filter(|s| !s.trim().is_empty()) else { return self.reply_refusal("obligation.register", 201, "MissingEvent", "obligation register requires --event <automaton-event>.", ExitCode::Usage, vec![]); };
        let event = match (kind, event) {
            (ObligationKind::ObNoNotice, "post_timely") => "estimate_timely",
            (ObligationKind::ObNoNotice, "post_late") => "estimate_late",
            _ => event,
        };
        let (mut ob_ledger, _, post_ok, mut postings) = self.replay_cell_post_obligations_at(None);
        if !post_ok { return self.reply_refusal_for(Some(session), Some("CELL-POST"), "obligation.register", 542, "LedgerCorrupt", "CELL-POST contains corrupt or illegal obligation transition; repair required.", ExitCode::Degraded, vec![]); }
        let previous = ob_ledger.get(ob_id);
        let original = previous.map_or(ob_id, |r| r.subject.as_str());
        let subject = match crate::daemon::optional_str_arg(args, "subject", original) {
            Ok(s) if !s.trim().is_empty() && (previous.is_none() || s == original) => s.to_owned(),
            _ => return self.reply_refusal("obligation.register", 201, "InvalidSubject", "The original obligation subject is required.", ExitCode::Usage, vec![]),
        };
        let due_label = match optional_opt_str_arg(args, "due_label") { Ok(v) => v, Err(m) => return self.reply_refusal("obligation.register", 201, "InvalidDueLabel", m, ExitCode::Usage, vec![]) };
        let ev_digest = match optional_opt_str_arg(args, "evidence_digest") {
            Ok(Some(s)) => match Digest::parse_hex(s.trim()).ok().filter(|d| d.as_bytes() != &[0u8; 32]) {
                Some(d) => d,
                None => return self.reply_refusal("obligation.register", 201, "InvalidEvidenceDigest", "evidence_digest must be a non-zero 64-hex BLAKE3 digest.", ExitCode::Usage, vec![]),
            },
            // This identifies the initiating request only. A dated posting
            // still needs its own explicit publication receipt.
            Ok(None) => hash(req_digest.as_bytes()),
            Err(m) => return self.reply_refusal("obligation.register", 201, "InvalidEvidenceDigest", m, ExitCode::Usage, vec![]),
        };
        if kind == ObligationKind::ObOac
            && due_label.as_deref().is_some_and(|d| d.split_whitespace().collect::<String>().to_ascii_lowercase().contains("d+3"))
        {
            return self.reply_refusal("obligation.register", 201, "DPlus3ForbiddenForOac", "§9.3 / MOR C079: OB-OAC posts per NAESB cycle and cannot attach a D+3 clock.", ExitCode::DomainLaw, vec![]);
        }
        let attach_d3 = match optional_bool_arg(args, "attach_d_plus_3", false) { Ok(b) => b, Err(m) => return self.reply_refusal("obligation.register", 201, "InvalidArg", m, ExitCode::Usage, vec![]) };
        if kind == ObligationKind::ObOac && attach_d3 {
            return self.reply_refusal("obligation.register", 201, "DPlus3ForbiddenForOac", "§9.3 / MOR C079: OB-OAC posts per NAESB cycle and cannot attach a D+3 clock.", ExitCode::DomainLaw, vec![]);
        }
        let req_meas = match optional_bool_arg(args, "require_measured", false) { Ok(b) => b, Err(m) => return self.reply_refusal("obligation.register", 201, "InvalidArg", m, ExitCode::Usage, vec![]) };
        if let Some(qcv) = args.get("quantity_class").filter(|v| !matches!(v, JsonValue::Null)) {
            use fpline_automata::clocks::QuantityClass;
            let qc = match qcv.as_str().map(|s| s.trim().to_ascii_lowercase()).as_deref() {
                Some("capacity") => QuantityClass::Capacity, Some("scheduled") => QuantityClass::Scheduled,
                Some("nonotice") => QuantityClass::NoNotice, Some("measured") => QuantityClass::Measured,
                _ => return self.reply_refusal("obligation.register", 201, "InvalidQuantityClass", "quantity_class must be capacity|scheduled|nonotice|measured.", ExitCode::Usage, vec![]),
            };
            if req_meas && qc != QuantityClass::Measured {
                let r = fpline_automata::ScheduledAsMeasuredRefusal { fact_id: ob_id.to_owned(), actual_class: qc };
                return self.reply_refusal("obligation.register", r.refusal_code(), r.refusal_title(), &format!("B7 D-10: posting '{}' has quantity_class {:?}, not Measured.", r.fact_id, r.actual_class), ExitCode::DomainLaw, vec![]);
            }
        } else if req_meas {
            return self.reply_refusal("obligation.register", 201, "InvalidQuantityClass", "require_measured requires explicit quantity_class (capacity|scheduled|nonotice|measured).", ExitCode::Usage, vec![]);
        }

        let bundle = match verify_embedded_automata() { Ok(v) => v, Err(e) => return self.reply_refusal("obligation.register", 500, "AutomataLoadFailed", &e, ExitCode::FoundationIo, vec![]) };
        let auto_name = bundle
            .catalog
            .get(kind)
            .map(|r| r.automaton.as_str())
            .unwrap_or("posting");
        let Some(table) = bundle.tables.get(auto_name) else { return self.reply_refusal("obligation.register", 500, "AutomatonMissing", "Automaton table missing.", ExitCode::FoundationIo, vec![]); };
        let tx = ObligationTransition {
            transition_id: canonical_key.clone(),
            batch_id: self.ledger.head(ContextId::CellPost).seq + 1,
            obligation_id: ob_id.to_owned(),
            kind,
            event: event.to_owned(),
            subject: subject.to_owned(),
            due_label: due_label.clone(),
            evidence_digest: ev_digest,
        };
        let mut posting_input = posting::inputs(args);
        if matches!(kind, ObligationKind::ObOac | ObligationKind::ObNoNotice | ObligationKind::ObPin) {
            if args.contains_key("foundation_row") || (kind == ObligationKind::ObPin
                && ["last_verified_date", "cadence_days", "stack_lock_digest", "row_id"].iter().any(|k| args.contains_key(*k)))
            {
                return self.reply_refusal("obligation.register", 201, "InvalidPosting", "The writer selects the foundation row from the pinned stack lock.", ExitCode::Usage, vec![]);
            }
            if kind == ObligationKind::ObPin && event == "reserve" {
                let Ok(row) = posting::foundation_row(&subject) else {
                    return self.reply_refusal("obligation.register", 201, "InvalidPosting", "Unknown foundation row.", ExitCode::Usage, vec![]);
                };
                posting_input.insert("foundation_row".into(), row);
            }
            if let Err(e) = postings.apply(&tx, &posting_input, self.stack_lock_digest) {
                return match e {
                    posting::Error::Invalid(msg) => self.reply_refusal("obligation.register", 201, "InvalidPosting", msg, ExitCode::Usage, vec![]),
                    posting::Error::Missed(msg) => self.reply_refusal("obligation.register", 748, "PostingMissed", msg, ExitCode::DomainLaw, vec![]),
                };
            }
        }
        if let Err(e) = ob_ledger.apply_transition(table, &tx) {
            let code = e.refusal_code().unwrap_or(201);
            let exit = if code == 560 { ExitCode::Conflict } else { ExitCode::DomainLaw };
            return self.reply_refusal("obligation.register", code, "IllegalObligationTransition", &e.to_string(), exit, vec![]);
        }
        if let Err(e) = ob_ledger.verify_conservation() { return self.reply_refusal("obligation.register", 500, "ConservationViolation", &e.to_string(), ExitCode::FoundationIo, vec![]); }
        let Some(rec) = ob_ledger.get(ob_id) else {
            return self.reply_refusal("obligation.register", 542, "LedgerCorrupt", "Applied obligation is absent.", ExitCode::Degraded, vec![]);
        };
        let mut data = BTreeMap::from([
            ("obligation_id".into(), JsonValue::string(&rec.obligation_id)),
            ("kind".into(), JsonValue::string(rec.kind.as_str())),
            ("state".into(), JsonValue::string(&rec.state)),
            ("status".into(), JsonValue::string(rec.status.as_str())),
            ("cell_post_seq".into(), JsonValue::unsigned(rec.batch_id)),
        ]);
        let mut pure_ob = BTreeMap::from([
            ("transition_id".into(), JsonValue::string(&tx.transition_id)),
            ("obligation_id".into(), JsonValue::string(&rec.obligation_id)),
            ("kind".into(), JsonValue::string(rec.kind.as_str())),
            ("automaton".into(), JsonValue::string(auto_name)),
            ("event".into(), JsonValue::string(event)),
            ("state".into(), JsonValue::string(&rec.state)),
            ("status".into(), JsonValue::string(rec.status.as_str())),
            ("subject".into(), JsonValue::string(subject)),
            ("due_label".into(), due_label.as_ref().map_or(JsonValue::Null, JsonValue::string)),
            ("evidence_digest".into(), JsonValue::string(tx.evidence_digest.to_hex())),
        ]);
        if let Some(view) = postings.visible(ob_id) {
            pure_ob.insert("posting_input".into(), JsonValue::Object(posting_input));
            pure_ob.insert("posting_evidence".into(), JsonValue::Object(view.clone()));
            data.extend(view.clone());
        }
        let Ok(encoded) = json::encode_object(&data) else {
            return self.reply_refusal("obligation.register", 201, "InvalidPosting", "Unable to encode posting evidence.", ExitCode::Usage, vec![]);
        };
        let outcome_summary = String::from_utf8_lossy(&encoded).into_owned();
        let time = match self.record_time_for_write(session, ContextId::CellPost, "obligation.register") {
            Ok(evidence) => evidence,
            Err(reply) => return *reply,
        };
        let (_, cell_seq, anc) = match self.commit_keyed_cell_batch_with_evidence(
            session, "obligation.register", ContextId::CellPost, "batch-post", "obligation.transition",
            "operator", ob_id.to_owned(), pure_ob, scoped_key, req_digest, rec.obligation_id.clone(),
            |_, _| outcome_summary, time,
        ) {
            Ok(v) => v,
            Err(r) => return r,
        };
        let new_anchor = Some(anc);
        data.insert("already_prepared".into(), JsonValue::Bool(false));
        data.insert("automaton_state".into(), JsonValue::string(&rec.state));
        data.insert("conservation_verified".into(), JsonValue::Bool(true));
        self.reply_ok("obligation.register", new_anchor, data, format!("obligation {} ({}) -> {} (seq={})", rec.obligation_id, rec.kind.as_str(), rec.state, cell_seq),)
    }

    /// `fpline question list [--reader R] [--milestone M] [--match TEXT]` (`BD-048`).
    pub(crate) fn handle_question_list(&self, session: &VerifiedSession, args: &BTreeMap<String, JsonValue>) -> ServiceReply {
        if let Err(e) = self.sessions.require_role(session, ServiceRoleCap::PublicRead) { return self.reply_auth_err("question.list", &e); }
        let reader = match optional_opt_str_arg(args, "reader") { Ok(v) => v, Err(m) => return self.reply_refusal("question.list", 201, "InvalidReader", m, ExitCode::Usage, vec![]) };
        let milestone = match optional_opt_str_arg(args, "milestone") { Ok(v) => v, Err(m) => return self.reply_refusal("question.list", 201, "InvalidMilestone", m, ExitCode::Usage, vec![]) };
        let match_text = match optional_opt_str_arg(args, "match") { Ok(v) => v, Err(m) => return self.reply_refusal("question.list", 201, "InvalidMatch", m, ExitCode::Usage, vec![]) };
        let qs = CanonicalQuestions::embedded();
        let coverage = match optional_bool_arg(args, "coverage", false) {
            Ok(value) => value,
            Err(m) => return self.reply_refusal("question.list", 201, "InvalidCoverage", m, ExitCode::Usage, vec![]),
        };
        let mut cards = qs.list(reader.as_deref(), if coverage { None } else { milestone.as_deref() }, match_text.as_deref());
        #[cfg(not(feature = "m1"))]
        if !coverage { cards.retain(|card| !card.is_books()); }
        if coverage {
            let through = milestone.as_deref().unwrap_or("M0");
            if !valid_question_slot("milestone", "milestone", through) {
                return self.reply_refusal("question.list", 201, "InvalidMilestone",
                    "Coverage requires a milestone from M0 through M6.", ExitCode::Usage, vec![]);
            }
            cards.retain(|c| c.milestone.as_str() <= through);
            // A stage verdict for another question or registry revision cannot
            // stand in for this recipe. Let gate.check decide witness eligibility.
            if let Some(cut) = self.latest_anchor_id.as_deref().and_then(|a| self.anchor_at(a)) {
                let records = self.replay_gate_records(Some(cut.contexts.get(&ContextId::CellGate).map_or(0, |h| h.seq)));
                cards.retain(|card| {
                    if card.status != "active" { return true; }
                    let candidates: Vec<_> = records.iter().filter(|r|
                        r.gate_id == "GATE-QST-01" && r.subject == card.id && r.outcome_str == "PASS"
                        && r.log_valid && r.input_digests.contains(&qs.digest())
                    ).collect();
                    if candidates.is_empty() { return true; }
                    let check = self.handle_gate_check(session, &BTreeMap::from([
                        ("gate_id".into(), JsonValue::string("GATE-QST-01")),
                        ("milestone".into(), JsonValue::string(&card.milestone)),
                        ("subject".into(), JsonValue::string(&card.id)),
                        ("as_of".into(), JsonValue::string(&cut.anchor_id)),
                    ]));
                    let result = check.envelope.data();
                    let Some(JsonValue::Array(stages)) = result.get("stages") else { return true };
                    result.get("overall_pass") != Some(&JsonValue::Bool(true)) || stages.is_empty()
                        || !stages.iter().all(|stage| stage.get("selected_record_id").and_then(JsonValue::as_str)
                            .is_some_and(|id| candidates.iter().any(|r| r.record_id == id)))
                });
            }
        }
        let rows: Vec<JsonValue> = cards.iter().map(|c| question_card_summary(c)).collect();
        let mut data = BTreeMap::new();
        data.insert("count".into(), JsonValue::unsigned(rows.len() as u64));
        if coverage {
            data.insert("coverage_through".into(), JsonValue::string(milestone.as_deref().unwrap_or("M0")));
        }
        data.insert("questions_registry_digest".into(), JsonValue::string(qs.digest().to_hex()));
        data.insert("questions".into(), JsonValue::Array(rows));
        let anchor = self.latest_anchor_id.clone();
        let mut human = format!("questions: {} cards", cards.len());
        if coverage {
            human.push_str(" awaiting coverage through ");
            human.push_str(milestone.as_deref().unwrap_or("M0"));
        }
        for card in cards {
            human.push_str(&format!("\n{}  {} {}  {}", card.id, card.milestone, card.status, card.question));
        }
        self.reply_ok("question.list", anchor, data, human)
    }

    /// `fpline question show <Q-id>` (`BD-048`).
    pub(crate) fn handle_question_show(&self, session: &VerifiedSession, args: &BTreeMap<String, JsonValue>) -> ServiceReply {
        if let Err(e) = self.sessions.require_role(session, ServiceRoleCap::PublicRead) { return self.reply_auth_err("question.show", &e); }
        let Some(qid) = args.get("question_id").and_then(JsonValue::as_str).filter(|s| !s.trim().is_empty()) else { return self.reply_refusal("question.show", 201, "MissingQuestionId", "question show requires --question-id <Q-id>.", ExitCode::Usage, vec![]); };
        let qs = CanonicalQuestions::embedded();
        let Some(card) = qs.get(qid) else { return self.reply_refusal("question.show", 201, "QuestionNotFound", &format!("Unknown question card '{qid}'."), ExitCode::DomainLaw, vec![]); };
        let mut data = BTreeMap::new();
        #[cfg(not(feature = "m1"))]
        if card.is_books() {
            return self.reply_refusal("question.show", 201, "StepUnavailable",
                "Books questions require the M1 service.", ExitCode::DomainLaw, vec![]);
        }
        data.insert("card".into(), question_card_full(card));
        data.insert("questions_registry_digest".into(), JsonValue::string(qs.digest().to_hex()));
        let anchor = self.latest_anchor_id.clone();
        let mut human = format!("question {}: {}\n{} {}  Modes {}  {}",
            card.id, card.question, card.milestone, card.status, card.modes.join("/"), card.audience);
        if let Some(access) = &card.access {
            human.push_str(&format!("\n{access}"));
        }
        for slot in &card.slots {
            let flag = if card.status == "active" {
                format!("--{}", slot.name.replace('_', "-"))
            } else {
                slot.name.clone()
            };
            let requirement = match &slot.default {
                Some(value) => format!("default {value}"),
                None if slot.required => "required".to_owned(),
                None => "optional".to_owned(),
            };
            human.push_str(&format!("\n  {flag}  {} ({requirement})", slot.kind));
        }
        for (index, step) in card.recipe.iter().enumerate() {
            human.push_str(&format!("\n  {}. {} [{}]", index + 1, step.verb, step.class));
            for (arg, value) in &step.args {
                human.push_str(&format!(" {arg}={value}"));
            }
        }
        self.reply_ok("question.show", anchor, data, human)
    }

    /// `fpline question run <Q-id>` (`BD-048`, `BD-096`, `GATE-QST-01`):
    /// Pins ONE anchor cut, executes strictly `read` and `compute` steps, NEVER mutates authority,
    /// and stops at the VERY FIRST `prepare` or `record` step returning it as ONE typed `next_action`.
    pub(crate) fn handle_question_run(&mut self, session: &VerifiedSession, args: &BTreeMap<String, JsonValue>) -> ServiceReply {
        if let Err(e) = self.sessions.require_role(session, ServiceRoleCap::PublicRead) { return self.reply_auth_err("question.run", &e); }
        let Some(qid) = args.get("question_id").and_then(JsonValue::as_str).filter(|s| !s.trim().is_empty()) else { return self.reply_refusal("question.run", 201, "MissingQuestionId", "question run requires --question-id <Q-id>.", ExitCode::Usage, vec![]); };
        let qs = CanonicalQuestions::embedded();
        let Some(card) = qs.get(qid) else { return self.reply_refusal("question.run", 201, "QuestionNotFound", &format!("Unknown question card '{qid}'."), ExitCode::DomainLaw, vec![]); };
        let mode_letter = match self.mode {
            Mode::Gym => "G",
            Mode::Shadow => "S",
            Mode::LiveAdvisory => "L",
        };
        if !card.modes.iter().any(|m| m == mode_letter) { return self.reply_refusal("question.run", 305, "WorldMismatch", &format!("Question '{}' is not permitted in mode {mode_letter}.", card.id), ExitCode::Authorization, vec![]); }
        if card.status != "active" { return self.reply_refusal("question.run", 201, "QuestionNotActiveInM0", &format!("Question '{}' is declared for milestone {} and not runnable in M0.", card.id, card.milestone), ExitCode::DomainLaw, vec![],); }

        // Never silently answer for the default scope after ignoring a supplied selector.
        if card.is_books() {
            #[cfg(not(feature = "m1"))]
            return self.reply_refusal("question.run", 201, "StepUnavailable",
                "Books questions require the M1 service.", ExitCode::DomainLaw, vec![]);
            #[cfg(feature = "m1")]
            if let Err(e) = self.sessions.require_role(session, ServiceRoleCap::OperatorRead) {
                return self.reply_auth_err("question.run", &e);
            }
        }
        for (key, value) in args {
            if matches!(key.as_str(), "question_id" | "as_of")
                || (key == "allow_older_cut" && matches!(card.id.as_str(), "Q-RATES-01" | "Q-RATES-05")
                    && matches!(value, JsonValue::Bool(_)))
                || card.slots.iter().any(|slot| &slot.name == key)
            {
                continue;
            }
            return self.reply_refusal("question.run", 201, "InvalidQuestionSlot",
                "Supply only the typed selectors listed by question show.", ExitCode::Usage, vec![]);
        }
        if card.id == "Q-RATES-01" && let Some(value) = args.get("oracle")
            && !matches!(value.as_str(), Some("nopr" | "final"))
        {
            return self.reply_refusal("question.run", 201, "InvalidWorkpaperSelection",
                "Select oracle nopr or final.", ExitCode::Usage, vec![]);
        }
        // Only omission selects a default. Validate even slots used after a write boundary.
        let mut slot_values: BTreeMap<String, String> = BTreeMap::new();
        for slot in &card.slots {
            if slot.kind == "disclosure_use" {
                #[cfg(not(feature = "m0"))]
                return self.reply_refusal("question.run", 201, "StepUnavailable",
                    "This service was built without the M0 crosswalk handlers.", ExitCode::DomainLaw, vec![]);
                #[cfg(feature = "m0")]
                {
                    if !args.get(&slot.name).is_some_and(company::valid_disclosure) {
                        return self.reply_refusal("question.run", 201, "InvalidDisclosureUse",
                            "Supply a typed disclosure use for internal-crosswalk.", ExitCode::Usage, vec![]);
                    }
                    continue;
                }
            }
            let value = match args.get(&slot.name) {
                None if slot.default.is_none() && !slot.required => continue,
                None if slot.default.is_none() => return self.reply_refusal("question.run", 201, "MissingQuestionSlot",
                    &format!("Question {} requires {} ({}).", card.id, slot.name, slot.kind), ExitCode::Usage, vec![]),
                None => slot.default.as_deref(),
                Some(JsonValue::String(s)) => Some(s.as_str()),
                Some(JsonValue::Number(n)) if matches!(slot.kind.as_str(), "year" | "unix_seconds" | "pct_page_size") => Some(n.as_str()),
                Some(_) => None,
            };
            let Some(value) = value.filter(|s| valid_question_slot(&slot.name, &slot.kind, s)) else {
                return self.reply_refusal("question.run", 201, "InvalidQuestionSlot",
                    &format!("Slot {} requires a valid {}.", slot.name, slot.kind), ExitCode::Usage, vec![]);
            };
            slot_values.insert(slot.name.clone(), value.to_owned());
        }

        if card.id == "Q-REGR-01" {
            let selected = ["company_id", "movement", "fact_id"].iter()
                .filter(|key| slot_values.contains_key(**key)).count();
            if selected == 0 {
                #[cfg(feature = "m0")]
                return self.discover_pct(session, args, &slot_values, card);
                #[cfg(not(feature = "m0"))]
                return self.reply_refusal("question.run", 201, "StepUnavailable",
                    "PCT discovery requires the M0 service.", ExitCode::DomainLaw, vec![]);
            }
            if selected != 3 || slot_values.contains_key("page_size") || slot_values.contains_key("cursor") {
                return self.reply_refusal("question.run", 201, "InvalidQuestionSlot",
                    "Use an index year to discover screens or supply company, movement and fact together without paging.",
                    ExitCode::Usage, vec![]);
            }
        }
        // Pin ONE anchor cut for the entire recipe execution (mid-run appends cannot move the cut).
        let explicit_as_of = match optional_opt_str_arg(args, "as_of") {
            Ok(Some(s)) if s.trim().is_empty() => return self.reply_refusal("question.run", 201, "InvalidAnchor", "as_of must be non-empty.", ExitCode::Usage, vec![]),
            Ok(Some(s)) => {
                let t = s.trim().to_owned();
                if self.anchor_at(&t).is_none() { return self.reply_refusal("question.run", 561, "StaleAnchor", &format!("Unknown or retired anchor '{t}'."), ExitCode::Conflict, vec![]); }
                Some(t)
            }
            Ok(None) => None,
            Err(m) => return self.reply_refusal("question.run", 201, "InvalidAnchor", m, ExitCode::Usage, vec![]),
        };
        // A diff's upper bound is also the cut for its obligation read.
        let to = slot_values.get("to").filter(|id| id.as_str() != "latest");
        if let (Some(as_of), Some(to)) = (&explicit_as_of, to)
            && as_of != to
        {
            return self.reply_refusal("question.run", 201, "ConflictingAnchors",
                "Use the same anchor for --to and --as-of.", ExitCode::Usage, vec![]);
        }
        let pinned_anchor = explicit_as_of.or_else(|| to.cloned()).or_else(|| self.latest_anchor_id.clone());
        let heads_before = self.ledger.all_heads();

        let mut step_results = Vec::new();
        let mut next_action: Option<JsonValue> = None;
        let mut actions = Vec::new();
        let mut answered_by_expected_refusal = false;
        let mut filing_summary = None;
        let mut failed_step = None;

        let mut survey: Option<SourceQuestion> = None;
        let mut comparison: Option<company::Comparison> = None;
        let mut trace_bytes = 0usize;
        let mut steps: std::collections::VecDeque<_> = card.recipe.iter().enumerate()
            .map(|(idx, step)| (idx, step, None::<usize>)).collect();
        while let Some((idx, step, result_index)) = steps.pop_front() {
            let source_index = result_index.filter(|_| step.reads_listed_terms());
            let side = step.comparison_side();
            if let Some(side) = side && result_index.is_none() {
                let Some(links) = comparison.as_ref().and_then(|c| c.links(side))
                    .filter(|ids| !ids.is_empty() && ids.len() <= step.page_limit as usize)
                else {
                    return self.reply_refusal("question.run", 542, "IncompleteComparison",
                        "The issuer decision lacks links or exceeds the explanation limit.", ExitCode::Degraded, vec![]);
                };
                for index in (0..links.len()).rev() {
                    steps.push_front((idx, step, Some(index)));
                }
                continue;
            }
            if step.reads_listed_terms() && source_index.is_none() {
                let Some(list) = &survey else {
                    return self.reply_refusal("question.run", 542, "MissingSourceList",
                        "Cannot resolve the preceding source list.", ExitCode::Degraded, vec![]);
                };
                // Preserve list order and use the same role, anchor, refusal
                // handling and trace path for each concrete read.
                for index in (0..list.cards.len()).rev() {
                    steps.push_front((idx, step, Some(index)));
                }
                continue;
            }
            // Single-pass `{slot}` expansion prevents cross-slot second-pass substitution and keeps literal `{` inside values.
            let mut step_args = BTreeMap::new();
            for (k, template) in &step.args {
                if step.reads_verified_fact() && k == "fact_id" {
                    let Some(id) = slot_values.get("fact_id")
                        .and_then(|id| provenance::verified_id(&step_results, id)) else {
                        return self.reply_refusal("question.run", 542, "InvalidFilingProof",
                            "The source trace does not verify this filing fact.", ExitCode::Degraded, vec![]);
                    };
                    step_args.insert(k.clone(), id.clone());
                    continue;
                }
                if k == "disclosure_use" {
                    let Some(value @ JsonValue::Object(_)) = args.get(k) else {
                        return self.reply_refusal("question.run", 201, "InvalidDisclosureUse",
                            "A disclosure object is required.", ExitCode::Usage, vec![]);
                    };
                    step_args.insert(k.clone(), value.clone());
                    continue;
                }
                if k == "link_id" && let (Some(side), Some(index)) = (side, result_index) {
                    let Some(link) = comparison.as_ref().and_then(|c| c.links(side)).and_then(|ids| ids.get(index)) else {
                        return self.reply_refusal("question.run", 542, "MissingDecisionLink",
                            "The issuer decision has no such link.", ExitCode::Degraded, vec![]);
                    };
                    step_args.insert(k.clone(), JsonValue::string(link));
                    continue;
                }
                if let Some(index) = source_index {
                    let Some(key) = survey.as_ref().and_then(|s| s.cards.get(index)).and_then(|c| c.get("source_key")) else {
                        return self.reply_refusal("question.run", 542, "MissingSourceKey",
                            "The listed source has no identity.", ExitCode::Degraded, vec![]);
                    };
                    step_args.insert(k.clone(), key.clone());
                    continue;
                }
                let expanded = match expand_slot_template(template, &slot_values) { Ok(v) => v, Err(e) => return self.reply_refusal("question.run", 500, "MalformedQuestionTemplate", e, ExitCode::FoundationIo, vec![]) };
                let Some(val) = expanded.filter(|s| !s.is_empty()) else { continue };
                if template == "true" {
                    step_args.insert(k.clone(), JsonValue::Bool(true));
                } else if template == "false" {
                    step_args.insert(k.clone(), JsonValue::Bool(false));
                } else if matches!(k.as_str(), "cut_unix_secs" | "valid_at_unix_secs") {
                    step_args.insert(k.clone(), JsonValue::Number(val));
                } else if matches!(k.as_str(), "limit" | "report_year" | "report_year_min" | "report_year_max" | "year" | "index_year")
                    && let Ok(n) = val.parse::<u64>()
                {
                    step_args.insert(k.clone(), JsonValue::unsigned(n));
                } else {
                    step_args.insert(k.clone(), JsonValue::string(val));
                }
            }
            if matches!(step.verb.as_str(), "log.show" | "anchor.diff" | "filing.query") {
                step_args.entry("limit".into()).or_insert_with(|| JsonValue::unsigned(step.page_limit.into()));
            }
            // Embedded catalogue handlers serve the current cut only. Never
            // label current policy with an older anchor supplied by a caller.
            if card.is_books() {
                if pinned_anchor != self.latest_anchor_id {
                    return self.reply_refusal("question.run", 561, "StaleAnchor",
                        "Books questions require the current anchor and installed workpaper.", ExitCode::Conflict, vec![]);
                }
            } else if matches!(step.verb.as_str(), "survey.source.list" | "survey.terms.show") {
                if pinned_anchor != self.latest_anchor_id {
                    return self.reply_refusal("question.run", 561, "StaleAnchor",
                        "The installed source catalogue is available only at the latest anchor.", ExitCode::Conflict, vec![]);
                }
            } else if let Some(ref anc) = pinned_anchor {
                let key = match step.verb.as_str() {
                    "anchor.show" | "survey.vintage.get" => "anchor",
                    "anchor.diff" => "to",
                    _ => "as_of",
                };
                step_args.insert(key.into(), JsonValue::string(anc));
            }
            if matches!(step.verb.as_str(), "ratebase.known_answer" | "filing.query")
                && let Some(allow) = args.get("allow_older_cut")
            {
                step_args.insert("allow_older_cut".into(), allow.clone());
            }

            // STOP at the VERY FIRST prepare or record step (ZERO authority writes!).
            if matches!(step.class.as_str(), "prepare" | "record") {
                let previous = step_results.last().and_then(|step: &JsonValue| step.get("envelope"))
                    .and_then(|env| env.get("data"));
                let mut stop = if card.id == "Q-RATES-02" && step.verb == "packet.prepare" {
                    let (code, title, guard, why) = self.movement_packet_stop(session, &step_args,
                        pinned_anchor.as_deref(), previous);
                    BTreeMap::from([
                        ("class".into(), JsonValue::string(&step.class)),
                        ("disposition".into(), JsonValue::string("await_outcome")),
                        ("callable".into(), JsonValue::Bool(false)),
                        ("guard".into(), JsonValue::string(guard)),
                        ("code".into(), JsonValue::string(format!("FPLINE-REF-{code:03}"))),
                        ("title".into(), JsonValue::string(title)),
                        ("why".into(), JsonValue::string(why)),
                    ])
                } else { match self.question_write_action(session, &step.verb, &step_args,
                    pinned_anchor.as_deref()) {
                    Ok(action) => {
                        let JsonValue::Object(fields) = action.to_value() else {
                            return self.reply_refusal("question.run", 542, "EnvelopeEncodeFailed",
                                "Cannot encode the write boundary.", ExitCode::Degraded, vec![]);
                        };
                        actions.push(action);
                        fields
                    }
                    Err(why) => BTreeMap::from([
                        ("class".into(), JsonValue::string(&step.class)),
                        ("args".into(), JsonValue::Object(step_args)),
                        ("disposition".into(), JsonValue::string("await_outcome")),
                        ("why".into(), JsonValue::string(why)),
                    ]),
                }};
                stop.insert("verb".into(), JsonValue::string(&step.verb));
                stop.insert("step_index".into(), JsonValue::unsigned(idx as u64));
                stop.insert("pinned_anchor".into(), pinned_anchor.as_ref().map_or(JsonValue::Null, JsonValue::string));
                stop.insert("requires_explicit_caller_invocation".into(), JsonValue::Bool(true));
                next_action = Some(JsonValue::Object(stop));
                break;
            }

            let step_reply = self.dispatch_read_or_compute_step(session, &step.verb, &step_args);
            let step_ok = step_reply.exit == ExitCode::Ok;
            let expected_refusal_answer = !step_ok && step_reply.envelope.refusal()
                .is_some_and(|refusal| card.expected_refusals.contains(&refusal.code()))
                // A refusal before materializing the panel cannot answer D-14.
                && (card.id != "Q-DATA-04" || step_reply.envelope.data().contains_key("coverage"))
                // A protected retention denial carries no measured answer.
                && card.id != "Q-DATA-05";
            if !step_ok && (card.is_books() || matches!(card.id.as_str(), "Q-DATA-02" | "Q-DATA-06")) {
                // A later disclosure refusal must not leave an earlier match
                // or source evidence embedded in a partial answer.
                step_results.clear();
                comparison = None;
            }
            // Refusals such as a tariff breach or a census mismatch can carry
            // measured evidence. They must obey the same cut as a success.
            if (step_ok || expected_refusal_answer) && step_reply.envelope.anchor() != pinned_anchor.as_deref() {
                return self.reply_refusal_for(Some(session), None, "question.run",
                    561, "StaleAnchor", "A recipe step was served at a different anchor. Retry at a common cut.",
                    ExitCode::Conflict, vec![]);
            }
            if card.id == "Q-DATA-05" && step_ok {
                let panel = step_reply.envelope.data();
                if card.answer_fields.iter().any(|k| !panel.contains_key(k))
                    || panel.get("source_key") != step_args.get("source_key")
                    || panel.get("dataset") != step_args.get("dataset")
                    || panel.get("input_anchor").and_then(JsonValue::as_str) != pinned_anchor.as_deref()
                    || panel.get("retention").and_then(|r| r.get("view")) != step_args.get("retention_view")
                {
                    return self.reply_refusal("question.run", 542, "InvalidRetentionAnswer",
                        "The retention answer does not match the requested source, feed, view or cut.", ExitCode::Degraded, vec![]);
                }
                filing_summary = Some(step_reply.human.clone());
            }
            if card.id == "Q-DATA-04" && (step_ok || expected_refusal_answer) {
                let panel = step_reply.envelope.data();
                let coverage = panel.get("coverage");
                let state = coverage.and_then(|v| v.get("coverage_rule_state")).and_then(JsonValue::as_str);
                if card.answer_fields.iter().any(|key| !panel.contains_key(key))
                    || panel.get("input_anchor").and_then(JsonValue::as_str) != pinned_anchor.as_deref()
                    || coverage.and_then(|v| v.get("system")) != step_args.get("system")
                    || step_args.get("company_id").is_some_and(|cid|
                        coverage.and_then(|v| v.get("company_id")) != Some(cid))
                    || step_args.get("year").is_some_and(|year| panel.get("case_year") != Some(year))
                    || !matches!((state, step_ok), (Some("qualified" | "provisional"), true) | (Some("failed"), false))
                    || panel.get("qualified") != Some(&JsonValue::Bool(state == Some("qualified")))
                    || panel.get("assured") != Some(&JsonValue::Bool(false))
                    || panel.get("system_slot_promoted") != Some(&JsonValue::Bool(false))
                {
                    return self.reply_refusal("question.run", 542, "InvalidCoverageAnswer",
                        "The boundary panel does not match the selected case, state and cut.", ExitCode::Degraded, vec![]);
                }
                // Keep one copy of the large source trace in the step envelope.
                filing_summary = Some(step_reply.human.clone());
            }
            if step_ok && step.verb == "alignment.xwalk.get" {
                comparison = pinned_anchor.as_deref().and_then(|anchor|
                    company::Comparison::read(step_reply.envelope.data(), &slot_values, anchor));
                if comparison.is_none() {
                    return self.reply_refusal("question.run", 542, "InvalidCompanyComparison",
                        "The result does not bind both identifiers at the requested cut.", ExitCode::Degraded, vec![]);
                }
            }
            if step_ok && let (Some(side), Some(index)) = (side, result_index)
                && comparison.as_mut().and_then(|c| c.accept(side, index, step_reply.envelope.data())).is_none()
            {
                return self.reply_refusal("question.run", 561, "StaleAnchor",
                    "The explanation does not match the comparison link and cut.", ExitCode::Conflict, vec![]);
            }
            if step_ok && step.verb == "survey.source.list" {
                survey = step_args.get("feeds").and_then(JsonValue::as_str)
                    .and_then(|feed| SourceQuestion::listed(step_reply.envelope.data(), feed, step.page_limit));
                if survey.is_none() {
                    return self.reply_refusal("question.run", 542, "IncompleteSourceList",
                        "The catalogue result is inconsistent or exceeds the recipe limit.", ExitCode::Degraded, vec![]);
                }
            }
            if step_ok && let Some(index) = source_index
                && survey.as_mut().and_then(|s| s.add_terms(index, step_reply.envelope.data())).is_none()
            {
                return self.reply_refusal("question.run", 561, "StaleAnchor",
                    "A source or its terms changed during the question. Retry at a common cut.", ExitCode::Conflict, vec![]);
            }
            if step_ok && step.verb == "ratebase.screen" && step_args.get("recipe").and_then(JsonValue::as_str) == Some("pct") {
                let evidence = step_reply.envelope.data();
                // Do not attach another filing's bytes or a different movement
                // to a valid calculation, even when both are individually visible.
                if card.id == "Q-REGR-01" {
                    let Some(JsonValue::Array(inputs)) = evidence.get("filing_inputs") else {
                        return self.reply_refusal("question.run", 270, "FilingIncomplete",
                            "The screen did not return filing inputs.", ExitCode::DomainLaw, vec![]);
                    };
                    if !inputs.iter().any(|input| input.get("fact_id") == args.get("fact_id")) {
                        return self.reply_refusal("question.run", 201, "UnrelatedFilingFact",
                            "Select a fact from this screen's filing inputs.", ExitCode::Usage, vec![]);
                    }
                } else if card.id == "Q-RATES-02" {
                    let ceiling = step_results.first().and_then(|row: &JsonValue| row.get("envelope"))
                        .and_then(|env| env.get("data"));
                    if evidence.get("movement").is_none()
                        || ceiling.and_then(|d| d.get("movement")) != evidence.get("movement")
                    {
                        return self.reply_refusal("question.run", 201, "MovementMismatch",
                            "Ceiling and PCT evidence must cover the same movement.", ExitCode::DomainLaw, vec![]);
                    }
                }
            }
            let Ok(step_env_json) = step_reply.envelope.to_value() else {
                return self.reply_refusal("question.run", 542, "EnvelopeEncodeFailed",
                    "Cannot encode the answer step.", ExitCode::Degraded, vec![]);
            };
            if card.id == "Q-DATA-03" && step_ok {
                // Carry the diff's exact continuation (including its resolved
                // target) so callers never have to re-resolve "latest".
                actions.extend_from_slice(step_reply.envelope.next_actions());
                let page = step_reply.envelope.data();
                let Some(JsonValue::Array(entries)) = page.get("entries") else {
                    return self.reply_refusal("question.run", 542, "InvalidFilingDiff",
                        "The filing diff has no entries array.", ExitCode::Degraded, vec![]);
                };
                let mut summary = format!("{} visible filing change(s) on this page", entries.len());
                for row in entries {
                    let vintage = row.get("issuer_vintage");
                    let kind = vintage.and_then(|v| v.get("kind")).and_then(JsonValue::as_str);
                    let id = row.get("subject").and_then(JsonValue::as_str);
                    let source = row.get("source_key").and_then(JsonValue::as_str);
                    let (Some(kind), Some(id), Some(source)) = (kind, id, source) else {
                        return self.reply_refusal("question.run", 542, "InvalidFilingDiff",
                            "A filing change lacks its source, fact or vintage.", ExitCode::Degraded, vec![]);
                    };
                    summary.push('\n');
                    summary.push_str(id);
                    summary.push_str("  ");
                    summary.extend(source.escape_default());
                    if let Some(cid) = row.get("company_id").and_then(JsonValue::as_str) {
                        summary.push_str("  ");
                        summary.extend(cid.escape_default());
                    }
                    summary.push_str("  ");
                    summary.push_str(kind);
                    if let Some(JsonValue::Number(n)) = vintage.and_then(|v| v.get("revision")) {
                        summary.push(' ');
                        summary.push_str(n);
                    }
                }
                if page.get("complete") == Some(&JsonValue::Bool(false)) {
                    summary.push_str("\nMore changes available. Follow the anchor.diff action.");
                }
                filing_summary = Some(summary);
            }
            if (card.is_books() || card.id == "Q-DATA-06") && step_ok {
                // Bound the complete trace, not just each individual read.
                let size = json::encode(&step_env_json).map_or(json::MAX_BYTES, |bytes| bytes.len());
                trace_bytes = trace_bytes.saturating_add(size);
                if trace_bytes > 768 * 1024 {
                    if card.is_books() {
                        return self.reply_refusal("question.run", 542, "BooksAnswerTooLarge",
                            "Inspect individual Books commands for this workpaper.", ExitCode::Degraded, vec![]);
                    }
                    return self.reply_refusal("question.run", 542, "ComparisonTooLarge",
                        "The combined evidence exceeds the question budget. Inspect the individual links.",
                        ExitCode::Degraded, vec![]);
                }
            }
            if expected_refusal_answer {
                answered_by_expected_refusal = true;
                actions.extend_from_slice(step_reply.envelope.next_actions());
            }
            step_results.push(JsonValue::Object(BTreeMap::from([
                ("step_index".into(), JsonValue::unsigned(idx as u64)),
                ("verb".into(), JsonValue::string(&step.verb)),
                ("class".into(), JsonValue::string(&step.class)),
                ("ok".into(), JsonValue::Bool(step_ok)),
                ("expected_refusal_answer".into(), JsonValue::Bool(expected_refusal_answer)),
                ("exit_code".into(), JsonValue::unsigned(step_reply.exit as u64)),
                ("envelope".into(), step_env_json),
            ])));
            if !step_ok {
                if !expected_refusal_answer {
                    failed_step = Some(step_reply);
                }
                break;
            }
        }

        let authority_unchanged = heads_before == self.ledger.all_heads();
        let mut data = BTreeMap::from([
            ("questions_registry_digest".into(), JsonValue::string(qs.digest().to_hex())),
            ("untrusted".into(), JsonValue::Array(vec![])),
            ("question_id".into(), JsonValue::string(&card.id)), ("reader".into(), JsonValue::string(&card.reader)),
            ("question".into(), JsonValue::string(&card.question)), ("pinned_anchor".into(), pinned_anchor.as_ref().map_or(JsonValue::Null, JsonValue::string)),
            ("authority_unchanged".into(), JsonValue::Bool(authority_unchanged)), ("answered_by_expected_refusal".into(), JsonValue::Bool(answered_by_expected_refusal)),
            ("steps_executed".into(), JsonValue::unsigned(step_results.len() as u64)), ("steps".into(), JsonValue::Array(step_results)),
            ("next_action".into(), next_action.unwrap_or(JsonValue::Null)),
            ("expected_refusals".into(), JsonValue::Array(card.expected_refusals.iter().map(|c| JsonValue::unsigned(u64::from(*c))).collect())),
        ]);
        // Only a refusal explicitly listed by the card is itself an answer.
        // Preserve the step trace and recovery actions on an unexpected failure.
        if let Some(failed) = failed_step {
            let Ok(envelope) = Envelope::new(EnvelopeSpec {
                verb: "question.run".into(),
                event: failed.envelope.event(),
                mode: failed.envelope.mode(),
                anchor: pinned_anchor,
                data,
                certificate: None,
                warnings: vec![],
                refusal: failed.envelope.refusal().cloned(),
                next_actions: failed.envelope.next_actions().to_vec(),
            }) else {
                return self.reply_refusal("question.run", 542, "EnvelopeEncodeFailed",
                    "Cannot encode the question refusal.", ExitCode::Degraded, vec![]);
            };
            return ServiceReply { envelope, ..failed };
        }
        let mut human = format!("question run {}: authority_unchanged={authority_unchanged}", card.id);
        if card.id == "Q-RATES-02" && let Some(stop) = data.get("next_action")
            && let (Some(code), Some(why)) = (stop.get("code").and_then(JsonValue::as_str),
                stop.get("why").and_then(JsonValue::as_str))
        {
            human.push_str(&format!("\nPacket unavailable ({code}). {why}"));
        }
        #[cfg(feature = "m1")]
        if card.is_books() {
            let Some((fields, summary)) = books::answer(card, &data, &slot_values) else {
                return self.reply_refusal("question.run", 542, "InconsistentBooksAnswer",
                    "Books steps must agree on one approved shadow workpaper and fold.", ExitCode::Degraded, vec![]);
            };
            data.extend(fields);
            human.push('\n');
            human.push_str(&summary);
        }
        if let Some(summary) = filing_summary {
            human.push('\n');
            human.push_str(&summary);
        }
        if card.id == "Q-DATA-02" {
            if answered_by_expected_refusal {
                human.push_str("\nNo verified filing vintage was available at this cut.");
            } else {
                let Some((fields, summary)) = provenance::answer(&data, &slot_values) else {
                    return self.reply_refusal("question.run", 542, "InconsistentFilingVintage",
                        "The provenance and vintage reads disagree.", ExitCode::Degraded, vec![]);
                };
                data.extend(fields);
                // Include the selected locator as well as both full step envelopes.
                if json::encode_object(&data).map_or(true, |bytes| bytes.len() > 768 * 1024) {
                    return self.reply_refusal("question.run", 542, "EvidenceTooLarge",
                        "The combined evidence exceeds the question budget. Inspect the individual reads.",
                        ExitCode::Degraded, vec![]);
                }
                human.push('\n');
                human.push_str(&summary);
            }
        }
        if let Some(answer) = comparison {
            let Some(summary) = answer.finish(&mut data) else {
                return self.reply_refusal("question.run", 542, "IncompleteComparison",
                    "The decision is missing a link explanation.", ExitCode::Degraded, vec![]);
            };
            human.push('\n');
            human.push_str(&summary);
        } else if card.id == "Q-DATA-06" && answered_by_expected_refusal {
            human.push_str("\nThe identity evidence is conflicting or below the required confidence.");
        }
        if let Some(answer) = survey {
            let Some(summary) = answer.finish(&mut data) else {
                return self.reply_refusal("question.run", 542, "IncompleteSourceTerms",
                    "Every listed source must have a matching terms read.", ExitCode::Degraded, vec![]);
            };
            human.push('\n');
            human.push_str(&summary);
        }
        let reply = self.reply_ok("question.run", pinned_anchor, data, human);
        self.attach_question_actions(reply, actions)
    }

    fn question_action(
        &self, session: &VerifiedSession, verb: &str, args: BTreeMap<String, JsonValue>,
        anchor: Option<&str>, key: ActionKey, why: &str,
    ) -> Option<Action> {
        let row = CanonicalQuestions::registered_verb(verb).ok()?;
        let route = (row.mcp_cluster != "none").then(|| McpRoute {
            cluster: row.mcp_cluster.clone(), tool: row.id.replace(['.', '-'], "_"),
        });
        Action::from_registry(row, ActionSpec {
            schema_version: 1, args, anchor: anchor.map(str::to_owned), route, key,
            bindings: ActionBindings::default(), why: why.into(),
        }, &ActionContext {
            world: self.sessions.active_world(), mode: self.mode, principal: &session.principal_id,
            interactive: session.surface == CallerSurface::InteractiveHuman, expected_schema_version: 1,
        }).ok()
    }

    /// Q-RATES-02 ends on a PCT diagnostic. A different eligible screen can
    /// never stand in for this comparison, even when its displayed gap agrees.
    fn movement_packet_stop(
        &self, session: &VerifiedSession, args: &BTreeMap<String, JsonValue>,
        cut: Option<&str>, previous: Option<&JsonValue>,
    ) -> (u16, &'static str, &'static str, &'static str) {
        if self.mode == Mode::Gym || !session.roles.contains(&ServiceRoleCap::FilingWrite) {
            return (306, "RoleNotHeld", "G-AUTH", "Submission requires FilingWrite in Shadow or Live.");
        }
        let Some(screen) = args.get("screen_ref").and_then(JsonValue::as_str) else {
            return (201, "ScreenRequired", "G-UU",
                "Review this diagnostic and its sources. A packet check needs a committed screen reference.");
        };
        let unavailable = (201, "UnknownScreenRef", "G-FILE",
            "Select a visible screen for this movement at the pinned cut.");
        let Some(evidence) = previous else { return unavailable; };
        let Some(at) = cut.and_then(|id| self.anchor_at(id)) else { return unavailable; };
        let cap = at.contexts.get(&ContextId::CellScr).map_or(0, |head| head.seq);
        let Some((_, _, body)) = self.find_committed_screen_at(session, screen, cap) else { return unavailable; };
        // Registration advances CELL-SCR. Compare the underlying authority
        // heads and exact evidence, not a digest containing the newer anchor.
        if body.get("company_id") != args.get("company_id") || body.get("report_year") != evidence.get("year")
            || !["company_id", "recipe", "source_evidence_schema", "movement_id", "movement", "declaration_digest",
                "function_digest", "vintage", "cell_fil_seq", "cell_reg_seq", "gap_pp_exact", "disposition",
                "rate_tokens", "filing_inputs"].iter().all(|&k| evidence.get(k).is_some_and(|v| body.get(k) == Some(v)))
        {
            return (201, "ScreenScopeMismatch", "G-FILE",
                "Use this comparison's exact movement, basis, vintage and filing evidence. Refresh the screen if its inputs changed.");
        }
        if !Self::supports_ratebase_packet(body.get("recipe").and_then(JsonValue::as_str)) {
            let why = if evidence.get("disposition").and_then(JsonValue::as_str) == Some("undecidable") {
                "Inspect the undecidable PCT reasons. This diagnostic cannot supply the required RateBasis join."
            } else {
                "This PCT diagnostic lacks the admitted RateBasis join required for a packet. Review the filing inputs."
            };
            return (272, "RateBasisJoinMissing", "G-BASIS", why);
        }
        // This recipe is fixed to PCT. Fail closed if the registry changes
        // under it, instead of preparing an unrelated packet.
        (542, "UnexpectedScreenRecipe", "G-FILE", "The movement question requires its own PCT diagnostic.")
    }

    fn question_write_action(
        &self, session: &VerifiedSession, verb: &str, args: &BTreeMap<String, JsonValue>, anchor: Option<&str>,
    ) -> Result<Action, &'static str> {
        let cut = anchor.ok_or("A published anchor is required.")?;
        if self.mode == Mode::Gym || !session.roles.contains(&ServiceRoleCap::FilingWrite) {
            return Err("Submission requires FilingWrite in Shadow or Live.");
        }
        let cid = args.get("company_id").and_then(JsonValue::as_str).ok_or("Select a company.")?;
        let mut bound = args.clone();
        let (family, subject, year, why) = match verb {
            "ratebase.screen.register" => {
                if !cfg!(feature = "m0") || !session.roles.contains(&ServiceRoleCap::OperatorRead) {
                    return Err("Registration requires the M0 service and OperatorRead.");
                }
                let recipe = args.get("recipe").and_then(JsonValue::as_str).ok_or("Select a screen recipe.")?;
                let year = args.get("year").and_then(crate::daemon::json_u64).ok_or("Select the filing year.")?;
                bound.insert("vintage".into(), JsonValue::string("latest-at-cut"));
                ("rsc", recipe, year, "Review the source screen and current Artifact grants before registering it at this witness.")
            }
            _ => return Err("The owning write verb is unavailable."),
        };
        bound.insert("expect_anchor".into(), JsonValue::string(cut));
        let key = KeySpec::new(family, cid, subject, format!("FY{year}"), 0)
            .map_err(|_| "The selected scope cannot bind a screen key.")?;
        self.question_action(session, verb, bound, Some(cut), ActionKey::Spec(key), why)
            .ok_or("The registered action is unavailable to this caller.")
    }

    fn attach_question_actions(&self, mut reply: ServiceReply, actions: Vec<Action>) -> ServiceReply {
        if reply.exit != ExitCode::Ok || actions.is_empty() { return reply; }
        let verb = reply.envelope.verb().to_owned();
        let Ok(envelope) = reply.envelope.with_actions(actions) else {
            return self.reply_refusal(&verb, 542, "EnvelopeEncodeFailed",
                "Cannot encode the question actions.", ExitCode::Degraded, vec![]);
        };
        reply.envelope = envelope;
        reply
    }

    /// An admitted rate is read from its legal history at the pinned cut. A
    /// scenario calendar cannot establish a refund amount or a claim.
    #[cfg(feature = "m0")]
    pub(crate) fn admitted_rate_exposure(&self, session: &VerifiedSession, args: &BTreeMap<String, JsonValue>) -> ServiceReply {
        use fpline_claim::{FilingDecisionScope, LegalFactId, LegalPayloadView, LegalStatus, LegalUse, Projected, ScopeId};
        use crate::pct_wire::{interval, legal_source, price, retroactivity, status};
        const VERB: &str = "legal.exposure.show";
        let unavailable = || self.reply_refusal_for(Some(session), Some("CELL-REG"), VERB, 222,
            "LegalStatusInsufficient", "An authorized, complete rate history is unavailable at this cut.",
            ExitCode::DomainLaw, vec![]);
        let Some(anchor) = args.get("as_of").and_then(JsonValue::as_str).and_then(|id| self.anchor_at(id))
            else { return unavailable(); };
        let result = self.with_filing_read_context(session, VERB, |registry, reader, context, _, _| {
            let id = LegalFactId::parse(args.get("legal_fact_id")?.as_str()?).ok()?;
            let scope = FilingDecisionScope {
                context: ScopeId::parse(ContextId::CellReg.as_str()).ok()?, ..reader.scope.clone()
            };
            let Projected::Visible(Ok(stored)) = crate::legal_store::read_rate_history(
                &self.ledger, &self.cas, &scope, id, registry, context, anchor,
            ).ok()? else { return None; };
            let segments = stored.selection.segments().iter().map(|segment| {
                let view = segment.view();
                let LegalPayloadView::Rate { schedule, component, value, minimum, maximum } = view.payload() else { return None; };
                let witness = view.status_witness().ok()?;
                Some(JsonValue::Object(BTreeMap::from([
                    ("interval".into(), interval(segment.interval())),
                    ("legal_fact_id".into(), JsonValue::string(view.id().to_string())),
                    ("instrument".into(), JsonValue::string(view.instrument().identity.as_str())),
                    ("schedule".into(), JsonValue::string(schedule.as_str())),
                    ("component".into(), JsonValue::string(component.as_str())),
                    ("rate".into(), price(value)),
                    ("minimum".into(), minimum.as_ref().map_or(JsonValue::Null, price)),
                    ("maximum".into(), maximum.as_ref().map_or(JsonValue::Null, price)),
                    ("status".into(), status(view.status())),
                    ("status_witness".into(), JsonValue::string(witness.receipt.to_hex())),
                    ("effective_subject_to_refund".into(), JsonValue::Bool(view.status() == LegalStatus::EffectiveSubjectToRefund)),
                    ("retroactivity".into(), retroactivity(view.retroactivity())),
                    ("refund_conditions".into(), JsonValue::Array(view.refund_conditions().iter()
                        .map(|condition| JsonValue::string(condition.as_str())).collect())),
                    ("resolutions".into(), JsonValue::Array(view.resolutions().iter().map(|resolution|
                        JsonValue::Object(BTreeMap::from([
                            ("condition".into(), JsonValue::string(resolution.condition.as_str())),
                            ("order".into(), JsonValue::string(resolution.order.to_string())),
                        ]))).collect())),
                    ("history".into(), JsonValue::Array(view.history().iter()
                        .map(|fact| JsonValue::string(fact.to_string())).collect())),
                    ("legal_status_sufficient_without_exposure".into(),
                        JsonValue::Bool(view.require_use(LegalUse::RecognizeRevenue, None).is_ok())),
                ])))
            }).collect::<Option<Vec<_>>>()?;
            Some(BTreeMap::from([
                ("legal_fact_id".into(), JsonValue::string(id.to_string())),
                ("sequence".into(), JsonValue::unsigned(stored.selection.cut().sequence())),
                ("segments".into(), JsonValue::Array(segments)),
                ("selection_digest".into(), JsonValue::string(stored.selection.fingerprint().to_hex())),
                ("sources".into(), JsonValue::Array(stored.sources.iter().map(legal_source).collect())),
                ("amount_status".into(), JsonValue::string("requires_admitted_exposure_claim")),
                ("claim_id".into(), JsonValue::Null),
                ("exposure_low_cents".into(), JsonValue::Null),
                ("exposure_high_cents".into(), JsonValue::Null),
            ]))
        });
        match result {
            Err(reply) => *reply,
            Ok(None) => unavailable(),
            Ok(Some(data)) => self.reply_ok(VERB, Some(anchor.anchor_id.clone()), data,
                "Rate history and refund conditions. A monetary estimate requires an admitted exposure claim.".into()),
        }
    }

    fn dispatch_read_or_compute_step(&mut self, session: &VerifiedSession, verb: &str, args: &BTreeMap<String, JsonValue>) -> ServiceReply {
        match verb {
            #[cfg(feature = "m1")]
            "books.trial_balance.show" | "books.trial_balance.explain" | "books.close.status"
            | "books.slot.show" | "books.metric.run" | "books.metric_bridge.run" =>
                self.read_books(session, verb, args, self.latest_anchor_id.as_deref()),
            "anchor.show" => self.handle_anchor_show(session, args),
            "anchor.diff" => self.handle_anchor_diff(session, args),
            "doctor.run" => self.handle_doctor(session, &BTreeMap::new()),
            "replay.verify" => self.handle_replay_verify(session, args, None),
            "replay.bundle.show" => self.handle_replay_bundle_show(session, args),
            "replay.bundle.verify" => self.handle_replay_bundle_verify(session, args),
            "log.show" => self.handle_log_show(session, args),
            "log.verify" => self.handle_log_verify(session, args),
            "filing.query" => self.handle_filing_query(session, args),
            "filing.get" => self.handle_filing_get(session, args),
            "open.list" => self.handle_open_list(session, args),
            "open.show" => self.handle_open_show(session, args),
            "gate.list" => self.handle_gate_list(session, args),
            "gate.show" => self.handle_gate_show(session, args),
            "gate.check" => self.handle_gate_check(session, args),
            "gate.run" => self.handle_gate_run(session, args),
            "obligation.list" => self.handle_obligation_list(session, args),
            "explain.id" | "world.explain" => self.handle_explain_id(session, args),
            "cert.show" => self.handle_cert_show(session, args),
            "tariff.search" => self.handle_tariff_search(session, args),
            "stack.verify" => self.handle_stack_verify(session, args),
            "time.gasday.show" => self.handle_time_gasday_show(session, args),
            "units.basis.list" => self.handle_units_basis_list(session, args),
            "units.conversion.run" => self.handle_units_conversion_run(session, args),
            "principal.show" => self.handle_principal_show(session),
            #[cfg(feature = "m0")]
            "lane.show" => self.handle_lane_show(session, args),
            #[cfg(feature = "m0")]
            "tariff.ceiling" | "tariff.ceiling.run" => self.handle_tariff_ceiling(session, args),
            #[cfg(feature = "m0")]
            "ratebase.pct" => self.handle_ratebase_pct(session, args),
            #[cfg(feature = "m0")]
            "ratebase.kahn" => self.handle_ratebase_kahn(session, args),
            #[cfg(feature = "m0")]
            "ratebase.screen" | "ratebase.screen.run" => self.handle_ratebase_screen(session, args),
            #[cfg(feature = "m0")]
            "ratebase.known_answer" | "ratebase.known_answer.run" | "ratebase.known-answer.run" => self.handle_ratebase_known_answer(session, args),
            #[cfg(feature = "m0")]
            "crosswalk.normalize" => self.handle_crosswalk_normalize(session, args),
            #[cfg(feature = "m0")]
            "alignment.xwalk.get" => self.handle_alignment_xwalk_get(session, args),
            #[cfg(feature = "m0")]
            "alignment.xwalk.explain" => self.handle_alignment_xwalk_explain(session, args),
            #[cfg(feature = "m0")]
            "reg.show" => self.handle_reg_show(session, args),
            #[cfg(feature = "m0")]
            "reg.diff" => self.handle_reg_diff(session, args),
            #[cfg(feature = "m0")]
            "reg.list" => self.handle_reg_list(session, args),
            #[cfg(feature = "m0")]
            "survey.source.list" => self.handle_survey_source_list(session, args),
            #[cfg(feature = "m0")]
            "survey.source.show" => self.handle_survey_source_show(session, args),
            #[cfg(feature = "m0")]
            "survey.source.check" => self.handle_survey_source_check(session, args),
            #[cfg(feature = "m0")]
            "survey.terms.show" => self.handle_survey_terms_show(session, args),
            #[cfg(feature = "m0")]
            "survey.coverage.show" => self.handle_survey_coverage_show(session, args),
            "survey.provenance.show" => self.handle_survey_provenance_show(session, args),
            "survey.raw.get" => self.handle_survey_raw_get(session, args),
            #[cfg(feature = "m0")]
            "survey.vintage.list" => self.handle_survey_vintage_list(session, args),
            #[cfg(feature = "m0")]
            "survey.vintage.diff" => self.handle_survey_vintage_diff(session, args),
            #[cfg(feature = "m0")]
            "survey.vintage.get" => self.handle_survey_vintage_get(session, args),
            #[cfg(feature = "m0")]
            "position.event.list" => self.handle_position_event_list(session, args),
            #[cfg(feature = "m0")]
            "forecast.show" => self.handle_forecast_show(session, args),
            #[cfg(feature = "m0")]
            "forecast.real_lane.evaluate" => self.handle_forecast_real_lane_evaluate(session, args),
            other => self.reply_refusal("question.run", 201, "StepUnavailable", &format!("Read/compute step '{other}' is not installed in this M0 service."), ExitCode::DomainLaw, vec![],),
        }
    }

    /// NS-10 bare `fpline` orientation (`BD-048`): compact status + open obligations + top 3 eligible `question run` actions.
    pub(crate) fn handle_orient(&self, session: &VerifiedSession) -> ServiceReply {
        if let Err(e) = self.sessions.require_role(session, ServiceRoleCap::PublicRead) { return self.reply_auth_err("world.show", &e); }
        let stop = self.compute_stop_obligation();
        let (ob_ledger, legacy_rows, conservation_verified) = self.replay_cell_post_obligations();
        let post_open = ob_ledger.list(true).len()
            + legacy_rows.iter().filter(|v| matches!(v.get("state").and_then(JsonValue::as_str), Some("open" | "live" | "overdue"))).count();
        let total_open_obligations = u64::from(stop.open) + (post_open as u64);
        let health = if self.supervisor.doctor_probe().degraded_contexts.is_empty() && !stop.open && conservation_verified { "healthy" } else { "degraded" };
        let mode_str = match self.mode { Mode::Gym => "G", Mode::Shadow => "S", Mode::LiveAdvisory => "L" };
        let qs = CanonicalQuestions::embedded();
        let mut top3 = Vec::new();
        let mut actions = Vec::new();
        for card in qs.cards().iter()
            .filter(|c| c.status == "active" && c.milestone == "M0" && c.modes.iter().any(|m| m == mode_str))
            // Bare commands can only advertise runnable, read-only recipes.
            // A required slot such as the previous anchor cannot be guessed.
            .filter(|c| c.slots.iter().all(|slot| !slot.required || slot.default.is_some()))
            .filter(|c| c.recipe.iter().all(|step| match step.verb.as_str() {
                "anchor.show" => self.latest_anchor_id.is_some(),
                "doctor.run" => session.roles.contains(&ServiceRoleCap::OperatorRead),
                "gate.list" | "gate.show" | "gate.check" | "open.list" => true,
                _ => false,
            }))
            .take(3)
        {
            let mut args = BTreeMap::from([("question_id".into(), JsonValue::string(&card.id))]);
            if let Some(anchor) = &self.latest_anchor_id {
                args.insert("as_of".into(), JsonValue::string(anchor));
            }
            let Some(action) = self.question_action(session, "question.run", args.clone(),
                self.latest_anchor_id.as_deref(), ActionKey::None, &card.question) else {
                return self.reply_refusal("world.show", 542, "QuestionActionUnavailable",
                    "Cannot bind the question to the installed registry.", ExitCode::Degraded, vec![]);
            };
            actions.push(action);
            top3.push(JsonValue::Object(BTreeMap::from([
                ("verb".into(), JsonValue::string("question.run")),
                ("question_id".into(), JsonValue::string(&card.id)),
                ("args".into(), JsonValue::Object(args)),
                ("question".into(), JsonValue::string(&card.question)),
                ("cli".into(), JsonValue::string(format!("fpline question run {}", card.id))),
            ])));
        }
        let (mut heads, mut since_last_anchor) = (BTreeMap::new(), BTreeMap::new());
        let latest_anchor_ref = self.latest_anchor_id.as_deref().and_then(|id| self.anchor_at(id));
        for (ctx, h) in self.ledger.all_heads() {
            heads.insert(ctx.as_str().to_owned(), JsonValue::unsigned(h.seq));
            let base_seq = latest_anchor_ref.and_then(|a| a.contexts.get(&ctx)).map_or(0, |ah| ah.seq);
            since_last_anchor.insert(ctx.as_str().to_owned(), JsonValue::unsigned(h.seq.saturating_sub(base_seq)));
        }
        let data = BTreeMap::from([
            ("mode".into(), JsonValue::string(mode_str)), ("world".into(), JsonValue::string(session.world.to_string())),
            ("principal".into(), JsonValue::string(&session.principal_id)),
            ("roles".into(), JsonValue::Array(session.roles.iter().map(|r| JsonValue::string(r.as_str())).collect())),
            ("latest_anchor".into(), self.latest_anchor_id.as_ref().map_or(JsonValue::Null, JsonValue::string)),
            ("health".into(), JsonValue::string(health)), ("open_obligations".into(), JsonValue::unsigned(total_open_obligations)),
            ("conservation_verified".into(), JsonValue::Bool(conservation_verified)),
            ("questions_registry_digest".into(), JsonValue::string(qs.digest().to_hex())),
            ("since_last_anchor".into(), JsonValue::Object(since_last_anchor)), ("context_heads".into(), JsonValue::Object(heads)),
            ("next_actions".into(), JsonValue::Array(top3)),
        ]);
        let reply = self.reply_ok("world.show", self.latest_anchor_id.clone(), data, format!("franken_pipelines ({mode_str}) principal={} world={} health={health} open_obligations={total_open_obligations}", session.principal_id, session.world));
        self.attach_question_actions(reply, actions)
    }

    /// Daemon-side `survey.source.harvest` (`BD-953`): strictly ZERO outbound network I/O in `ProcessRole::Daemon`.
    /// Inspects committed `CELL-SRC` `HarvestRun` receipts (`OperatorRead`) or stages a validated harvest plan
    /// for `fplined --role harvester` (`Harvester` role).
    pub(crate) fn handle_survey_source_harvest(&mut self, session: &VerifiedSession, args: &BTreeMap<String, JsonValue>, idem_key: Option<&str>) -> ServiceReply {
        // Even the status form drains the outbox into CELL-SRC. Enforce the
        // mint boundary here, including calls that bypass the CLI catalog.
        if matches!(session.surface, CallerSurface::Mcp | CallerSurface::Agent) {
            return self.reply_refusal_for(Some(session), Some("CELL-SRC"), "survey.source.harvest", 309, "MintSurface", "This caller surface cannot stage or commit harvest receipts.", ExitCode::Authorization, vec![]);
        }
        if matches!(session.world, WorldId::Sim { .. }) || self.mode == Mode::Gym {
            return self.reply_refusal_for(Some(session), Some("CELL-SRC"), "survey.source.harvest", 305, "WorldMismatch", "Harvest plans and receipt commits are unavailable in Gym.", ExitCode::Authorization, vec![]);
        }
        let stage_flag = match optional_bool_arg(args, "stage_plan", false) { Ok(v) => v, Err(m) => return self.reply_refusal("survey.source.harvest", 201, "InvalidStageFlag", m, ExitCode::Usage, vec![]) };
        let legacy_stage_flag = match optional_bool_arg(args, "stage", false) { Ok(v) => v, Err(m) => return self.reply_refusal("survey.source.harvest", 201, "InvalidStageFlag", m, ExitCode::Usage, vec![]) };
        let stage_mode = stage_flag
            || legacy_stage_flag
            || args.get("endpoint").is_some_and(|v| !matches!(v, JsonValue::Null));

        if stage_mode {
            if let Err(e) = self.sessions.require_role(session, ServiceRoleCap::Harvester) { return self.reply_auth_err("survey.source.harvest", &e); }
            if args.keys().any(|k| !matches!(k.as_str(), "stage_plan" | "stage" | "source_key" | "endpoint"
                | "host_class" | "feed" | "request_id" | "terms_resolved" | "requires_api_key" | "robots_disallowed")) {
                return self.reply_refusal("survey.source.harvest", 344, "GrantConditionsExceeded", "unsupported harvest argument", ExitCode::Authorization, vec![]);
            }
            let verb = "survey.source.harvest";
            // Existing direct socket clients can supply only a request_id.
            // A CLI harvest key is scoped to the authenticated principal and
            // world. A replay returns the original outcome without restaging.
            let keyed = if idem_key.is_some() {
                match self.check_required_keyed(session, None, verb, "harvest", args, idem_key,
                    "Harvest key already bound to a different staging request.") {
                    Ok(Ok((_, key, digest))) => Some((key, digest)),
                    Ok(Err((_, record))) => {
                        let anchor = match self.flush_replay_durability(session, None, verb) {
                            Ok(anchor) => anchor, Err(reply) => return reply,
                        };
                        let Ok(JsonValue::Object(mut data)) = json::parse(record.outcome_json.as_bytes()) else {
                            return self.reply_refusal(verb, 542, "InvalidHarvestOutcome", "Stored harvest outcome is unreadable.", ExitCode::Degraded, vec![]);
                        };
                        data.insert("already_prepared".into(), JsonValue::Bool(true));
                        data.insert("outcome_json".into(), JsonValue::string(record.outcome_json));
                        return self.reply_ok(verb, anchor, data, format!("harvest plan {} already prepared", record.status_ref));
                    }
                    Err(reply) => return reply,
                }
            } else { None };
            let valid_tok = |s: &str| !s.is_empty() && s == s.trim() && !s.bytes().any(|b| b < 0x20 || b == 0x7f);
            let Some(source_key) = args.get("source_key").and_then(JsonValue::as_str).filter(|s| valid_tok(s)) else { return self.reply_refusal("survey.source.harvest", 201, "MissingSourceKey", "staging requires trimmed, control-free --source-key.", ExitCode::Usage, vec![]); };
            if source_key.eq_ignore_ascii_case("ebb") || source_key.to_ascii_lowercase().starts_with("ebb.") { return self.reply_refusal("survey.source.harvest", 340, "TermsUnresolved", "OPEN-EBB-HARVEST default forbids staging EBB harvest plans.", ExitCode::Authorization, vec![]); }
            let Some(endpoint_raw) = args.get("endpoint").and_then(JsonValue::as_str).filter(|s| !s.trim().is_empty()) else { return self.reply_refusal("survey.source.harvest", 201, "MissingEndpoint", "staging requires --endpoint.", ExitCode::Usage, vec![]); };
            let (ep_scheme, ep_host, ep_port, ep_pq) = match crate::daemon::parse_http_endpoint_parts(endpoint_raw) { Ok(p) => p, Err(msg) => return self.reply_refusal("survey.source.harvest", 201, "InvalidEndpoint", &msg, ExitCode::Usage, vec![]) };
            let endpoint = crate::daemon::format_http_endpoint(&ep_scheme, &ep_host, ep_port, &ep_pq);
            let host_class = match crate::daemon::optional_str_arg(args, "host_class", "federal_bulk") { Ok(s) => s, Err(m) => return self.reply_refusal("survey.source.harvest", 201, "InvalidHostClass", m, ExitCode::Usage, vec![]) };
            if host_class.trim().eq_ignore_ascii_case("ebb") { return self.reply_refusal("survey.source.harvest", 340, "TermsUnresolved", "OPEN-EBB-HARVEST default forbids staging EBB harvest plans.", ExitCode::Authorization, vec![]); }
            if !matches!(host_class, "sec_edgar" | "eia_api" | "federal_bulk" | "elibrary") { return self.reply_refusal("survey.source.harvest", 201, "InvalidHostClass", "host_class must be sec_edgar|eia_api|federal_bulk|elibrary (ebb refused 340).", ExitCode::Usage, vec![]); }
            let feed = match crate::daemon::optional_str_arg(args, "feed", "public.feed") {
                Ok(s) if valid_tok(s) => s,
                Ok(_) => return self.reply_refusal("survey.source.harvest", 201, "InvalidFeed", "feed must be a non-empty trimmed string without control characters.", ExitCode::Usage, vec![]),
                Err(m) => return self.reply_refusal("survey.source.harvest", 201, "InvalidFeed", m, ExitCode::Usage, vec![]),
            };
            let requires_api_key = match optional_bool_arg(args, "requires_api_key", false) { Ok(v) => v, Err(m) => return self.reply_refusal("survey.source.harvest", 201, "InvalidApiKeyFlag", m, ExitCode::Usage, vec![]) };
            if requires_api_key { return self.reply_refusal("survey.source.harvest", 340, "TermsUnresolved", "OPEN-DATA-KEY default forbids staging keyed sources.", ExitCode::Authorization, vec![]); }
            let terms_resolved = match optional_bool_arg(args, "terms_resolved", false) { Ok(v) => v, Err(m) => return self.reply_refusal("survey.source.harvest", 201, "InvalidTermsFlag", m, ExitCode::Usage, vec![]) };
            let now_unix = match wall_clock_seconds() {
                Ok(now) => now,
                Err(e) => return self.reply_refusal("survey.source.harvest", 500, "ClockUnavailable", &e, ExitCode::FoundationIo, vec![]),
            };
            let req_id = match args.get("request_id") {
                None | Some(JsonValue::Null) => {
                    if let Some((key, _)) = &keyed {
                        format!("hrq_{}", hash(key.as_bytes()).to_hex())
                    } else {
                        format!("hrq_{}", &hash(format!("{source_key}:{endpoint}:{now_unix}").as_bytes()).to_hex()[..16])
                    }
                }
                Some(JsonValue::String(s)) if is_safe_request_id(s) => s.clone(),
                _ => {
                    return self.reply_refusal("survey.source.harvest", 201, "InvalidRequestId", "request_id must match [A-Za-z0-9_.-]{1,128} with no path separators or '..'.", ExitCode::Usage, vec![],);
                }
            };
            let caller_robots = match optional_bool_arg(args, "robots_disallowed", false) { Ok(v) => v, Err(m) => return self.reply_refusal("survey.source.harvest", 201, "InvalidRobotsFlag", m, ExitCode::Usage, vec![]) };
            if let Err(e) = crate::daemon::ensure_harvester_dir(&self.data_dir, None, false) {
                return self.reply_refusal("survey.source.harvest", 500, "StageWriteFailed", &e, ExitCode::FoundationIo, vec![]);
            }
            #[cfg(feature = "m0")]
            let review = {
                use crate::harvester::{HarvestWorkItem, authority, parse_host_class};
                let Ok(class) = parse_host_class(host_class) else {
                    return self.reply_refusal("survey.source.harvest", 201, "InvalidHostClass", "unknown host class", ExitCode::Usage, vec![]);
                };
                let item = HarvestWorkItem {
                    request_id: req_id.clone(), source_key: source_key.to_owned(), feed: feed.to_owned(),
                    endpoint: endpoint.clone(), host_class: class, requires_api_key, terms_resolved,
                    terms_reviewed_at_unix: now_unix, robots_disallowed: caller_robots,
                    expected_format: "application/octet-stream".into(),
                };
                authority::resolve(&self.data_dir, &item, &session.world.to_string(), now_unix, true)
                    .map(|grant| grant.reviewed)
                    .map_err(|d| (d.code.number(), d.code.title(), format!("{} (policy {})", d.reason, d.version.to_hex())))
            };
            #[cfg(not(feature = "m0"))]
            let review: Result<i64, (u16, &str, String)> = Err((340, "TermsUnresolved", "harvest authority unavailable without m0".into()));
            let reviewed = match review {
                Ok(at) => at,
                Err((code, title, reason)) => {
                    let exit = ExitCode::for_refusal(code, fpline_envelope::FreshnessPolicy::RequiredByGate).unwrap_or(ExitCode::Authorization);
                    return self.reply_refusal("survey.source.harvest", code, title, &reason, exit, vec![]);
                }
            };
            let plan = JsonValue::Object(BTreeMap::from([("world".into(), JsonValue::string(session.world.to_string())), ("items".into(), JsonValue::Array(vec![JsonValue::Object(BTreeMap::from([
                ("request_id".into(), JsonValue::string(&req_id)), ("source_key".into(), JsonValue::string(source_key)),
                ("feed".into(), JsonValue::string(feed)), ("endpoint".into(), JsonValue::string(&endpoint)),
                ("host_class".into(), JsonValue::string(host_class)), ("requires_api_key".into(), JsonValue::Bool(false)),
                ("terms_resolved".into(), JsonValue::Bool(terms_resolved)), ("terms_reviewed_at_unix".into(), JsonValue::Number(reviewed.to_string())),
                ("robots_disallowed".into(), JsonValue::Bool(caller_robots)),
            ]))]))]));
            let bytes = match json::encode(&plan) { Ok(v) => v, Err(e) => return self.reply_refusal("survey.source.harvest", 500, "EncodeFailed", &e.to_string(), ExitCode::FoundationIo, vec![]) };
            let pending_dir = match crate::daemon::ensure_harvester_dir(&self.data_dir, Some("pending_plans"), true) {
                Ok(Some(d)) => d,
                Ok(None) => return self.reply_refusal("survey.source.harvest", 500, "StageWriteFailed", "missing harvester pending_plans directory.", ExitCode::FoundationIo, vec![]),
                Err(e) => return self.reply_refusal("survey.source.harvest", 500, "StageWriteFailed", &e, ExitCode::FoundationIo, vec![]),
            };
            let filename = format!("{req_id}.json");
            let data = BTreeMap::from([
                ("already_prepared".into(), JsonValue::Bool(false)), ("staged".into(), JsonValue::Bool(true)),
                ("daemon_outbound_network".into(), JsonValue::Bool(false)), ("request_id".into(), JsonValue::string(&req_id)),
                ("plan_file".into(), JsonValue::string(pending_dir.join(&filename).display().to_string())),
            ]);
            let prepared = self.reply_ok_latest(verb, data, format!("staged harvest plan {req_id} for fplined --role harvester (zero daemon outbound network)"));
            if prepared.exit != ExitCode::Ok { return prepared; }
            let record = if let Some((key, request_digest)) = keyed {
                let outcome_json = match json::encode_object(prepared.envelope.data()).ok().and_then(|v| String::from_utf8(v).ok()) {
                    Some(s) => s,
                    None => return self.reply_refusal(verb, 500, "EncodeFailed", "Cannot encode the staging outcome.", ExitCode::FoundationIo, vec![]),
                };
                let record = StoredIdempotencyRecord { key, request_digest, origin_principal: session.principal_id.clone(), status_ref: req_id.clone(), outcome_json };
                if let Err(e) = self.idempotency.check_capacity(record.clone()) {
                    return self.reply_refusal(verb, 500, "StageWriteFailed", &e, ExitCode::FoundationIo, vec![]);
                }
                Some(record)
            } else { None };
            let replay = match stage_plan_once(&self.data_dir, &pending_dir, &filename, &bytes) {
                Ok(PlanStage::Replay) => true,
                Ok(PlanStage::Published) => false,
                Ok(PlanStage::Conflict) => return self.reply_refusal(verb, 560, "KeyConflict", "Harvest request_id is bound to another plan.", ExitCode::Conflict, vec![]),
                Err(e) => return self.reply_refusal(verb, 500, "StageWriteFailed", &e, ExitCode::FoundationIo, vec![]),
            };
            if let Some(record) = record && let Err(e) = self.idempotency.commit(record) {
                return self.reply_refusal(verb, 505, "Indeterminate", &format!("Plan published but staging outcome persistence failed: {e}"), ExitCode::Indeterminate, vec![]);
            }
            if replay {
                let mut data = prepared.envelope.data().clone();
                data.insert("already_prepared".into(), JsonValue::Bool(true));
                return self.reply_ok_latest(verb, data, format!("harvest plan {req_id} already prepared"));
            }
            return prepared;
        }

        if let Err(e) = self.sessions.require_role(session, ServiceRoleCap::OperatorRead) { return self.reply_auth_err("survey.source.harvest", &e); }
        if let Err(e) = self.drain_harvester_outbox_typed() {
            let (code, name, exit, msg) = match e {
                crate::daemon::OutboxDrainError::KeyConflict(m) => (560, "KeyConflict", ExitCode::Conflict, m),
                crate::daemon::OutboxDrainError::Other(m) => (542, "OutboxDrainFailed", ExitCode::Degraded, m),
            };
            return self.reply_refusal_for(Some(session), Some("CELL-SRC"), "survey.source.harvest", code, name, &msg, exit, vec![]);
        }
        let filter_source = match optional_opt_str_arg(args, "source_key") { Ok(v) => v, Err(m) => return self.reply_refusal("survey.source.harvest", 201, "InvalidSourceKey", m, ExitCode::Usage, vec![]) };
        let mut receipts = Vec::new();
        for batch in self.ledger.batches_for(ContextId::CellSrc) {
            for delta in &batch.deltas {
                if delta.kind != "harvest.run" { continue; }
                if filter_source.as_deref().is_some_and(|s| delta.subject != s) { continue; }
                if let Ok(JsonValue::Object(mut map)) = json::parse(&delta.payload) {
                    map.insert("cell_src_seq".into(), JsonValue::unsigned(batch.seq));
                    receipts.push(JsonValue::Object(map));
                }
            }
        }
        let mut data = BTreeMap::new();
        data.insert("daemon_outbound_network".into(), JsonValue::Bool(false));
        data.insert("receipt_count".into(), JsonValue::unsigned(receipts.len() as u64));
        data.insert("receipts".into(), JsonValue::Array(receipts));
        let anchor = self.latest_anchor_id.clone();
        self.reply_ok("survey.source.harvest", anchor, data, "survey source harvest status (zero daemon outbound network)".to_string(),)
    }

    /// `fpline survey raw register` (`BD-049`/`BD-050`, §47.3 manual intake: `S, L; G->305`).
    pub(crate) fn handle_survey_raw_register(&mut self, session: &VerifiedSession, args: &BTreeMap<String, JsonValue>, idem_key: Option<&str>) -> ServiceReply {
        if !matches!(session.surface, CallerSurface::InteractiveHuman | CallerSurface::NoninteractiveHuman) {
            return self.reply_refusal_for(Some(session), Some("CELL-SRC"), "survey.raw.register", 309, "MintSurface", "Manual raw intake requires a human caller.", ExitCode::Authorization, vec![]);
        }
        if matches!(session.world, WorldId::Sim { .. }) || self.mode == Mode::Gym {
            return self.reply_refusal_for(Some(session), Some("CELL-SRC"), "survey.raw.register", 305, "WorldMismatch", "survey raw register is refused in Gym mode (§47.3 S, L; G->305).", ExitCode::Authorization, vec![]);
        }
        if let Err(e) = self.sessions.require_role(session, ServiceRoleCap::Harvester) { return self.reply_auth_err("survey.raw.register", &e); }
        let (_canon_key, scoped_key, req_digest) = match self.begin_keyed_write(session, Some("CELL-SRC"), "survey.raw.register", "raw", "status_ref", args, idem_key) { Ok(v) => v, Err(r) => return r };
        let Some(source_key) = args.get("source_key").and_then(JsonValue::as_str).map(str::trim).filter(|s| !s.is_empty()) else { return self.reply_refusal("survey.raw.register", 201, "MissingSourceKey", "survey raw register requires --source-key.", ExitCode::Usage, vec![]); };
        let Some(locator) = args.get("locator").and_then(JsonValue::as_str).map(str::trim).filter(|s| !s.is_empty()) else { return self.reply_refusal("survey.raw.register", 201, "MissingLocator", "survey raw register requires --locator.", ExitCode::Usage, vec![]); };
        let host_class = match optional_opt_str_arg(args, "host_class") {
            Ok(Some(v)) => {
                let norm = v.trim().to_ascii_lowercase();
                if !matches!(norm.as_str(), "ebb" | "sec_edgar" | "eia_api" | "federal_bulk" | "elibrary") { return self.reply_refusal("survey.raw.register", 201, "InvalidHostClass", "host_class must be ebb|sec_edgar|eia_api|federal_bulk|elibrary.", ExitCode::Usage, vec![]); }
                norm
            }
            Ok(None) => "federal_bulk".to_owned(),
            Err(m) => return self.reply_refusal("survey.raw.register", 201, "InvalidHostClass", m, ExitCode::Usage, vec![]),
        };
        let requires_api_key = match optional_bool_arg(args, "requires_api_key", false) { Ok(b) => b, Err(m) => return self.reply_refusal("survey.raw.register", 201, "InvalidFlag", m, ExitCode::Usage, vec![]) };
        let terms_resolved = match optional_bool_arg(args, "terms_resolved", false) { Ok(b) => b, Err(m) => return self.reply_refusal("survey.raw.register", 201, "InvalidFlag", m, ExitCode::Usage, vec![]) };
        let robots_disallowed = match optional_bool_arg(args, "robots_disallowed", false) { Ok(b) => b, Err(m) => return self.reply_refusal("survey.raw.register", 201, "InvalidFlag", m, ExitCode::Usage, vec![]) };
        let is_ebb = host_class == "ebb" || source_key.eq_ignore_ascii_case("ebb") || source_key.to_ascii_lowercase().starts_with("ebb.");
        if is_ebb || requires_api_key || !terms_resolved || !manual_source_allowed(source_key, locator) {
            return self.reply_refusal_for(Some(session), Some("CELL-SRC"), "survey.raw.register", 340, "TermsUnresolved", "Manual intake requires a valid URL, resolved terms and a keyless source allowed by the registry.", ExitCode::Authorization, vec![]);
        }
        if robots_disallowed { return self.reply_refusal_for(Some(session), Some("CELL-SRC"), "survey.raw.register", 341, "RobotsDisallowed", "§47.3 admission refused because robots_disallowed=true.", ExitCode::Authorization, vec![]); }
        let raw_bytes = match (args.get("raw_hex"), args.get("raw_text")) {
            (Some(JsonValue::String(hx)), None | Some(JsonValue::Null)) => {
                let t = hx.trim();
                if t.is_empty() || t.len() % 2 != 0 || t.len() / 2 > json::MAX_BYTES { return self.reply_refusal("survey.raw.register", 201, "InvalidRawHex", "raw_hex must be non-empty even-length hex within 1 MiB.", ExitCode::Usage, vec![]); }
                let mut out = Vec::with_capacity(t.len() / 2);
                for ch in t.as_bytes().chunks_exact(2) {
                    if !ch[0].is_ascii_hexdigit() || !ch[1].is_ascii_hexdigit() { return self.reply_refusal("survey.raw.register", 201, "InvalidRawHex", "raw_hex contains invalid ASCII hex digit.", ExitCode::Usage, vec![]); }
                    let Ok(s) = std::str::from_utf8(ch) else { return self.reply_refusal("survey.raw.register", 201, "InvalidRawHex", "raw_hex must be ASCII hex.", ExitCode::Usage, vec![]); };
                    let Ok(b) = u8::from_str_radix(s, 16) else { return self.reply_refusal("survey.raw.register", 201, "InvalidRawHex", "raw_hex contains invalid hex byte.", ExitCode::Usage, vec![]); };
                    out.push(b);
                }
                out
            }
            (None | Some(JsonValue::Null), Some(JsonValue::String(txt))) if !txt.is_empty() && txt.len() <= json::MAX_BYTES => txt.as_bytes().to_vec(),
            _ => return self.reply_refusal("survey.raw.register", 201, "InvalidRawPayload", "supply exactly one non-empty raw_hex or raw_text (<= 1 MiB).", ExitCode::Usage, vec![]),
        };
        let now_unix = wall_clock_seconds().unwrap_or(1_751_328_000);
        let prov = RawProvenance { source_key: source_key.to_owned(), parser_id: "manual.intake".into(), parser_version: "0.1.0".into(), locator: locator.to_owned(), retrieved_at_utc: format!("unix:{now_unix}") };
        let cas_r = match self.cas.put_raw_object(&raw_bytes, prov) { Ok(v) => v, Err(e) => return self.reply_refusal_for(Some(session), Some("CELL-SRC"), "survey.raw.register", 542, "CasWriteFailed", &e.to_string(), ExitCode::Degraded, vec![]) };
        let sha_hex = cas_r.raw_sha256_hex();
        let raw_id = format!("raw_{}", &cas_r.root.to_hex()[..16]);
        let head = self.ledger.head(ContextId::CellSrc);
        let data = BTreeMap::from([("already_prepared".into(), JsonValue::Bool(false)), ("raw_id".into(), JsonValue::string(&raw_id)), ("source_key".into(), JsonValue::string(source_key)), ("locator".into(), JsonValue::string(locator)), ("cas_root".into(), JsonValue::string(cas_r.root.to_hex())), ("raw_sha256".into(), JsonValue::string(&sha_hex)), ("bytes".into(), JsonValue::unsigned(cas_r.total_bytes)), ("cell_src_seq".into(), JsonValue::unsigned(head.seq + 1))]);
        let outcome_str = json::encode(&JsonValue::Object(data.clone())).map(|b| String::from_utf8_lossy(&b).into_owned()).unwrap_or_default();
        let mut dmap = BTreeMap::from([("raw_id".into(), JsonValue::string(&raw_id)), ("source_key".into(), JsonValue::string(source_key)), ("locator".into(), JsonValue::string(locator)), ("host_class".into(), JsonValue::string(&host_class)), ("cas_root".into(), JsonValue::string(cas_r.root.to_hex())), ("raw_sha256".into(), JsonValue::string(&sha_hex)), ("bytes".into(), JsonValue::unsigned(cas_r.total_bytes)), ("recorded_at_unix".into(), JsonValue::Number(now_unix.to_string()))]);
        crate::daemon::insert_idem_fields(&mut dmap, &scoped_key, &req_digest, &session.principal_id, &raw_id, Some(&outcome_str));
        let Ok(payload) = json::encode(&JsonValue::Object(dmap)) else { return self.reply_refusal("survey.raw.register", 542, "EncodeFailed", "failed encoding raw.register delta.", ExitCode::Degraded, vec![]); };
        let delta = DeltaRecord { kind: "raw.register".into(), lane: "harvester".into(), subject: source_key.to_owned(), cas_root: Some(cas_r.root), refs: Vec::new(), payload };
        let witness = HeadWitness { context: ContextId::CellSrc, subject: "*".into(), expected_seq: head.seq, expected_digest: head.digest };
        let Ok(ev) = TimeEvidence::new(TimeSource::DeviceRtc, Instant::from_unix_seconds(now_unix), Some(1)) else { return self.reply_refusal("survey.raw.register", 542, "ClockUnavailable", "invalid RTC time evidence.", ExitCode::Degraded, vec![]); };
        let rec = match self.append_durable_delta(ContextId::CellSrc, "batch-src", delta, witness, ev) { Ok(r) => r, Err(e) => return self.reply_ledger_error(session, ContextId::CellSrc, "survey.raw.register", e) };
        self.idempotency.record_committed_in_memory(StoredIdempotencyRecord { key: scoped_key, request_digest: req_digest, origin_principal: session.principal_id.clone(), status_ref: raw_id.clone(), outcome_json: outcome_str });
        let anchor = match self.publish_current_anchor() { Ok(a) => a, Err(e) => return self.reply_refusal_for(Some(session), Some("CELL-SRC"), "survey.raw.register", 505, "Indeterminate", &format!("CELL-SRC committed seq {} but anchor publish failed: {e}", rec.seq), ExitCode::Indeterminate, vec![]) };
        if let Err(e) = self.idempotency.persist() { return self.reply_refusal_for(Some(session), Some("CELL-SRC"), "survey.raw.register", 505, "Indeterminate", &format!("CELL-SRC committed seq {} but idempotency persist failed: {e}", rec.seq), ExitCode::Indeterminate, vec![]); }
        self.reply_ok("survey.raw.register", Some(anchor), data, format!("registered manual RawObject {raw_id} ({source_key})"))
    }
}

#[cfg(test)]
mod w25_question_parity_tests {
    use super::*;
    use crate::ProcessRole;
    use crate::session::CallerSurface;
    use fpline_core::{DeploymentId, Opid};
    use std::collections::BTreeSet;
    use std::time::{SystemTime, UNIX_EPOCH};

    #[cfg(feature = "m0")]
    #[test]
    fn question_requires_complete_ordered_results_and_exact_catalogue_bindings() {
        use fpline_harvest::plan_codec::{SurveySourceFilter, encode_filtered_source_list_json,
            encode_survey_terms_show_json};
        let catalog = fpline_harvest::SourceCatalog::embedded().unwrap();
        let (_, bytes) = encode_filtered_source_list_json(&catalog, SurveySourceFilter {
            feeds: Some("ferc.552"), ..Default::default()
        }).unwrap();
        let JsonValue::Object(list) = json::parse(&bytes).unwrap() else { panic!("missing list") };
        let listed = || SourceQuestion::listed(&list, "ferc.552", 3).unwrap();
        assert!(SourceQuestion::listed(&list, "ferc.552", 2).is_none());
        assert!(SourceQuestion::listed(&list, "ferc.549b", 3).is_none());
        let mut altered = list.clone();
        altered.insert("count".into(), JsonValue::unsigned(4));
        assert!(SourceQuestion::listed(&altered, "ferc.552", 4).is_none());
        let JsonValue::Array(mut rows) = list["sources"].clone() else { panic!("missing cards") };
        for duplicate in [false, true] {
            if duplicate { rows[1] = rows[0].clone(); } else { rows.swap(1, 2); }
            altered.insert("sources".into(), JsonValue::Array(rows.clone()));
            altered.insert("count".into(), JsonValue::unsigned(3));
            assert!(SourceQuestion::listed(&altered, "ferc.552", 3).is_none());
        }
        let read = |key| {
            let (_, _, _, bytes) = encode_survey_terms_show_json(&catalog, key).unwrap().unwrap();
            let JsonValue::Object(row) = json::parse(&bytes).unwrap() else { panic!("missing terms") };
            row
        };
        let parent = read("ferc.data_api");
        let mut complete = listed();
        for (i, key) in ["ferc.data_api", "ferc.data_api.0", "ferc.data_api.1"].into_iter().enumerate() {
            complete.add_terms(i, &read(key)).unwrap();
        }
        let mut data = BTreeMap::new();
        let text = complete.finish(&mut data).unwrap();
        assert_eq!(data["publication"].as_str(), Some("blocked"));
        assert_eq!(text.lines().next(), Some("Publication blocked for feed ferc.552."));
        assert_eq!(text.matches("terms unresolved").count(), 3);
        for key in ["ferc.data_api", "ferc.data_api.0", "ferc.data_api.1"] {
            assert!(text.contains(&format!("  {key} (")));
        }
        let (_, bytes) = encode_filtered_source_list_json(&catalog, SurveySourceFilter {
            feeds: Some("48.60"), ..Default::default()
        }).unwrap();
        let JsonValue::Object(none) = json::parse(&bytes).unwrap() else { panic!("missing empty list") };
        let empty = SourceQuestion::listed(&none, "48.60", 3).unwrap();
        let text = empty.finish(&mut data).unwrap();
        assert_eq!(data["publication"].as_str(), Some("no_matching_sources"));
        assert_eq!(text, "No registered sources match 48.60. Publication rights are unknown.");
        let mut partial = listed();
        assert!(partial.add_terms(1, &read("ferc.data_api.0")).is_none());
        assert!(partial.add_terms(0, &read("ferc.data_api.1")).is_none());
        partial.add_terms(0, &parent).unwrap();
        assert!(partial.finish(&mut BTreeMap::new()).is_none());
        for field in ["catalog_epoch", "catalog_digest", "source_key", "terms_id", "terms_digest",
                      "valid", "licence_class", "publication", "attribution"] {
            let mut bad = parent.clone();
            bad.remove(field);
            assert!(listed().add_terms(0, &bad).is_none(), "{field}");
            if !matches!(field, "publication" | "attribution") {
                bad.insert(field.into(), JsonValue::string("changed"));
                assert!(listed().add_terms(0, &bad).is_none(), "{field}");
            }
        }
    }

    #[test]
    fn dispatch_read_or_compute_step_routes_w25_parity_verbs_without_mutating_authority() {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let dir = std::env::temp_dir().join(format!(
            "fpline_w25_qparity_{}_{nanos}",
            std::process::id()
        ));
        std::fs::create_dir_all(&dir).expect("temp dir");
        let world = WorldId::ShadowOperator {
            deployment: DeploymentId::new("deplocal").expect("dep"),
            opid: Opid::new(1).expect("opid"),
        };
        let mut node =
            ServiceNode::open(ProcessRole::Daemon, &dir, world, [7u8; 32], None).expect("open");
        let retained = node.latest_anchor_id.clone().expect("initial anchor");
        let newer = node.publish_current_anchor().expect("second anchor");
        assert_ne!(retained, newer);
        let roles: BTreeSet<ServiceRoleCap> = [
            ServiceRoleCap::PublicRead,
            ServiceRoleCap::OperatorRead,
            ServiceRoleCap::CertRead,
        ]
        .into_iter()
        .collect();
        let cred = node
            .sessions_mut()
            .issue("op-qparity", roles, CallerSurface::InteractiveHuman, "fplined", 1000);
        let session = node
            .sessions()
            .authenticate(&cred, 1000, "fplined")
            .expect("authenticate")
            .clone();
        let heads_before = node.ledger().all_heads();
        let empty = BTreeMap::new();

        // The provenance refusal is an answer at the retained cut, including
        // without m0. It must stop the recipe before the vintage lookup.
        let public = node.sessions_mut().issue("public-qparity", BTreeSet::from([ServiceRoleCap::PublicRead]),
            CallerSurface::InteractiveHuman, "fplined", 1000);
        let reader = node.sessions().authenticate(&public, 1000, "fplined").expect("reader").clone();
        let trace = node.handle_question_run(&reader, &BTreeMap::from([
            ("question_id".into(), JsonValue::string("Q-DATA-02")),
            ("fact_id".into(), JsonValue::string(format!("ff_{}", "a".repeat(64)))),
            ("as_of".into(), JsonValue::string(&retained)),
        ]));
        assert_eq!(trace.exit, ExitCode::Ok, "{}", trace.human);
        assert_eq!(trace.envelope.anchor(), Some(retained.as_str()));
        let result = trace.envelope.data();
        assert_eq!(result["answered_by_expected_refusal"], JsonValue::Bool(true));
        assert_eq!(result["authority_unchanged"], JsonValue::Bool(true));
        assert_eq!(result["steps_executed"], JsonValue::unsigned(1));
        let JsonValue::Array(steps) = &result["steps"] else { unreachable!("steps must be an array") };
        assert_eq!(steps.len(), 1);
        let cause = steps[0].get("envelope").expect("provenance step");
        assert_eq!(cause.get("anchor"), Some(&JsonValue::string(&retained)));
        assert_eq!(cause.get("refusal").and_then(|r| r.get("code")), Some(&JsonValue::string("FPLINE-REF-246")));
        assert_eq!(node.latest_anchor_id.as_deref(), Some(newer.as_str()));

        let p_reply = node.dispatch_read_or_compute_step(&session, "principal.show", &empty);
        assert_eq!(p_reply.exit, ExitCode::Ok, "principal.show must succeed");

        let bogus = node.dispatch_read_or_compute_step(&session, "bogus.unknown.step", &empty);
        assert_ne!(bogus.exit, ExitCode::Ok);
        let bogus_line = String::from_utf8(bogus.envelope.encode_line().expect("enc")).expect("utf8");
        assert!(bogus_line.contains("StepUnavailable"), "bogus verb must return StepUnavailable: {bogus_line}");

        #[cfg(feature = "m0")]
        {
            for ok_verb in ["reg.list", "survey.source.list", "position.event.list"] {
                let r = node.dispatch_read_or_compute_step(&session, ok_verb, &empty);
                assert_eq!(r.exit, ExitCode::Ok, "{ok_verb} must succeed in question.run");
            }
            for wired_verb in [
                "alignment.xwalk.get",
                "alignment.xwalk.explain",
                "reg.show",
                "reg.diff",
                "survey.source.show",
                "survey.source.check",
                "survey.terms.show",
                "survey.coverage.show",
                "survey.provenance.show",
                "survey.raw.get",
                "survey.vintage.list",
                "survey.vintage.diff",
                "survey.vintage.get",
                "forecast.real_lane.evaluate",
            ] {
                let r = node.dispatch_read_or_compute_step(&session, wired_verb, &empty);
                let line = String::from_utf8(r.envelope.encode_line().expect("enc")).expect("utf8");
                assert!(
                    !line.contains("StepUnavailable"),
                    "{wired_verb} must dispatch to handler, got: {line}"
                );
            }
        }

        assert_eq!(
            node.ledger().all_heads(),
            heads_before,
            "read/compute steps must never mutate ledger authority"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }
}
