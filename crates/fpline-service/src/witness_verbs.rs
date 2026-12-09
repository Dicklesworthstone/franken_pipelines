//! Ledger-backed admitted witness ingestion and replay adapters wiring `rev_cos::screen` (BD-081),
//! `movement::assess_movement` & `rollover::{freeze_rollover_inventory, reconcile_rollover}` (BD-079),
//! and `render_form6_p700` (BD-091) using sealed selections projected from committed `CELL-FIL` rows.
use crate::daemon::{
    ServiceNode, ServiceReply, insert_idem_fields, optional_bool_arg, optional_opt_str_arg,
    optional_str_arg,
};
use crate::session::{ServiceRoleCap, VerifiedSession};
use fpline_claim::{
    DisclosurePolicy, DisclosureUse, DisclosureVenue, FilingHistory, FilingQueryError,
    FilingSelection, FilingVintagePolicy, LegalIntervalSelection, Projected, QueryCut, ScopeId,
    ViewContext, ViewerContext,
};
use fpline_core::{RuntimeId, hash::hash};
use fpline_cos::{BlankZeroRule, Page700Binding, Page700Line, Page700Rules, Page700RulesSpec};
use fpline_envelope::{ExitCode, JsonValue, json};
use fpline_filing::witness_codec::{
    AdmittedWitnessStore, BasisRefTemplate, MovementSeedTemplate, ParsedFilingBinding,
    ParsedFilingSpec, ParsedMovementSpec, TariffPriceRefTemplate, WitnessEntry, WitnessError,
    parse_disclosure_use,
};
use fpline_ledger::{ContextId, DeltaRecord};
use fpline_money::{Ccy, Money};
use fpline_registry::wording::TextSegment;
use fpline_regscreen::rev_cos::{
    self, RevenueBasisBinding, RevenueBasisSelection, RevenueClauseBinding, RevenueCosError,
    RevenueCosInputs, RevenueCosMapping, RevenueCosMappingSpec, RevenueFilingBinding, RevenueRatio,
};
use fpline_stamp::{
    AssuranceGuard, Audience, ConceptMap, CrossScheduleInputs, FilingSpec, GateRecordCitation,
    GateRecordState, render_form6_p700,
};
use fpline_tariff::ceiling::{CeilingCents, CeilingRules, NoticeMultiplier, SourceIdentity};
use fpline_tariff::movement::{
    self, MovementCeiling, MovementCeilingSeed, MovementCeilingSpec, MovementError,
    SelectedIndexNotice, SelectedMovementBasis, SelectedTariffPrice,
};
use fpline_tariff::rollover::{self, RolloverAnchor, RolloverError, RolloverInventorySpec};
use fpline_time::{Instant, TimeSource};
use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

const EMBED_CONCEPT_MAP_TOML: &str = include_str!("../../../registries/ferc_xbrl_concepts/2025-v0.toml");

fn exit_for_code(code: u16) -> ExitCode {
    match code { 300..=399 | 618 => ExitCode::Authorization, 560 | 561 => ExitCode::Conflict, 540..=542 => ExitCode::Degraded, 505 => ExitCode::Indeterminate, _ => ExitCode::DomainLaw }
}
fn parse_p700_line(code: &str) -> Result<Page700Line, &'static str> {
    Page700Line::ALL.iter().copied().find(|l| l.printed_line() == code).ok_or("unknown Page 700 line code")
}
fn parse_int_arg<T: std::str::FromStr>(args: &BTreeMap<String, JsonValue>, key: &str) -> Result<T, String> {
    let Some(JsonValue::Number(s) | JsonValue::String(s)) = args.get(key) else {
        return Err(format!("missing or non-integer `{key}`"));
    };
    let d = s.strip_prefix('-').unwrap_or(s);
    if d.is_empty() || !d.bytes().all(|b| b.is_ascii_digit()) || s == "-0" || (d.len() > 1 && d.starts_with('0')) { return Err(format!("`{key}` must be a canonical ASCII integer")); }
    s.parse::<T>().map_err(|_| format!("`{key}` integer out of range"))
}
fn parse_str_arr(args: &BTreeMap<String, JsonValue>, key: &str) -> Result<Vec<String>, String> {
    match args.get(key) {
        None | Some(JsonValue::Null) => Ok(Vec::new()),
        Some(JsonValue::Array(a)) => a.iter().map(|v| v.as_str().map(ToOwned::to_owned).ok_or_else(|| format!("`{key}` items must be strings"))).collect(),
        Some(_) => Err(format!("`{key}` must be an array of strings")),
    }
}
fn to_filing_spec(s: &ParsedFilingSpec) -> FilingSpec {
    FilingSpec {
        id: s.id.clone(), form: s.form.clone(), form_year: s.form_year, rule_citation: s.rule_citation.clone(),
        edition_date: s.edition_date.clone(), filer_test: s.filer_test.clone(), due_date_rule: s.due_date_rule.clone(),
        renderer_version: s.renderer_version.clone(), concept_map_version: s.concept_map_version.clone(), concept_map_sha256: s.concept_map_sha256,
    }
}
fn to_rev_fb(b: &ParsedFilingBinding) -> RevenueFilingBinding {
    RevenueFilingBinding { cell: b.cell.clone(), extraction: b.extraction.clone(), source_sha256s: b.source_sha256s.clone() }
}

impl ServiceNode {
    fn w_usage(&self, s: &VerifiedSession, ctx: &str, verb: &str, title: &str, msg: impl fmt::Display) -> ServiceReply {
        self.reply_refusal_for(Some(s), Some(ctx), verb, 201, title, &msg.to_string(), ExitCode::Usage, vec![])
    }
    fn w_code(&self, s: &VerifiedSession, ctx: &str, verb: &str, code: Option<u16>, title: &str, msg: impl fmt::Display) -> ServiceReply {
        let c = code.unwrap_or(201);
        self.reply_refusal_for(Some(s), Some(ctx), verb, c, title, &msg.to_string(), exit_for_code(c), vec![])
    }
    fn w_err(&self, s: &VerifiedSession, ctx: &str, verb: &str, err: WitnessError, usage_invalid: bool) -> ServiceReply {
        let (title, exit) = match &err {
            WitnessError::WorldMismatch(_) => ("WorldMismatch", ExitCode::Authorization),
            WitnessError::NotFound(_) => ("NoClaimInDomain", ExitCode::DomainLaw),
            WitnessError::Duplicate(_) => ("DuplicateWitnessSubject", ExitCode::Conflict),
            WitnessError::Invalid(_) if usage_invalid => ("InvalidWitnessPayload", ExitCode::Usage),
            _ => ("WitnessRefused", exit_for_code(err.refusal_code())),
        };
        self.reply_refusal_for(Some(s), Some(ctx), verb, err.refusal_code(), title, &err.to_string(), exit, vec![])
    }

    pub(crate) fn replay_witness_store(&self, s: &VerifiedSession, verb: &str, max_fil_seq: Option<u64>) -> Result<AdmittedWitnessStore, ServiceReply> {
        let mut store = AdmittedWitnessStore::new(self.sessions.active_world().clone());
        let corrupt = |m: String| self.reply_refusal_for(Some(s), Some("CELL-FIL"), verb, 542, "WitnessReplayCorrupt", &m, ExitCode::Degraded, vec![]);
        for batch in self.ledger.batches_for(ContextId::CellFil) {
            if max_fil_seq.is_some_and(|m| batch.seq > m) { continue; }
            for d in &batch.deltas {
                let Some(rk) = d.kind.strip_prefix("witness.") else { continue; };
                let root = d.cas_root.ok_or_else(|| corrupt("witness delta missing cas_root".into()))?;
                let (_m, bytes) = self.cas.get_verified(root).map_err(|e| corrupt(format!("CAS verify failed: {e}")))?;
                store.apply(WitnessEntry { seq: batch.seq, record_kind: rk, subject: &d.subject, cas_digest: root, payload_bytes: &bytes })
                    .map_err(|e| corrupt(format!("witness replay failed at seq {}: {e}", batch.seq)))?;
            }
        }
        Ok(store)
    }

    pub(crate) fn ingest_witness_record(&mut self, s: &VerifiedSession, rk: &str, args: &BTreeMap<String, JsonValue>, scoped_key: Option<String>, req_digest: String) -> ServiceReply {
        self.ingest_witness_inner(s, rk, args, scoped_key, req_digest).unwrap_or_else(|r| r)
    }
    fn ingest_witness_inner(&mut self, s: &VerifiedSession, rk: &str, args: &BTreeMap<String, JsonValue>, scoped_key: Option<String>, req_digest: String) -> Result<ServiceReply, ServiceReply> {
        let v = "filing.ingest";
        let subject = match optional_str_arg(args, "subject", "") {
            Ok(x) if !x.trim().is_empty() && x.len() <= 256 => x.to_owned(),
            _ => return Err(self.w_usage(s, "CELL-FIL", v, "InvalidWitnessSubject", "witness ingest requires non-blank subject (1..=256 bytes).")),
        };
        let cas_bytes = match args.get("payload") {
            Some(JsonValue::String(raw)) => raw.as_bytes().to_vec(),
            Some(obj @ JsonValue::Object(_)) => json::encode(obj).map_err(|e| self.w_usage(s, "CELL-FIL", v, "InvalidWitnessPayload", e))?,
            _ => return Err(self.w_usage(s, "CELL-FIL", v, "InvalidWitnessPayload", "witness ingest requires JSON object or string `payload`.")),
        };
        let mut store = self.replay_witness_store(s, v, None)?;
        let next_seq = self.ledger.head(ContextId::CellFil).seq + 1;
        let mut probe = store.clone();
        probe.apply(WitnessEntry { seq: next_seq, record_kind: rk, subject: &subject, cas_digest: hash(&cas_bytes), payload_bytes: &cas_bytes })
            .map_err(|e| self.w_err(s, "CELL-FIL", v, e, true))?;
        if rk == "admitted_p700_rules" {
            let rec = probe.p700_rules(&subject).map_err(|e| self.w_err(s, "CELL-FIL", v, e, true))?;
            to_filing_spec(&rec.filing_spec).validate().map_err(|e| self.w_usage(s, "CELL-FIL", v, "InvalidFilingSpec", e))?;
            for lc in rec.bindings.iter().map(|b| b.line_code.as_str()).chain(rec.blank_zero_rules.iter().map(|r| r.line_code.as_str())) {
                parse_p700_line(lc).map_err(|m| self.w_usage(s, "CELL-FIL", v, "InvalidPage700Line", m))?;
            }
        }
        let (cas_m, _) = self.cas.put_bytes(&cas_bytes).map_err(|e| self.reply_refusal(v, 542, "CasWriteFailed", &e.to_string(), ExitCode::Degraded, vec![]))?;
        let applied = store.apply(WitnessEntry { seq: next_seq, record_kind: rk, subject: &subject, cas_digest: cas_m.root, payload_bytes: &cas_bytes })
            .map_err(|e| self.w_err(s, "CELL-FIL", v, e, true))?;
        let data = BTreeMap::from([
            ("already_prepared".into(), JsonValue::Bool(false)), ("record_kind".into(), JsonValue::string(rk)),
            ("subject".into(), JsonValue::string(&subject)), ("canonical_id".into(), JsonValue::string(&applied.canonical_id)),
            ("seq".into(), JsonValue::unsigned(next_seq)), ("cas_root".into(), JsonValue::string(cas_m.root.to_hex())),
        ]);
        let outcome = json::encode(&JsonValue::Object(data.clone())).map(|b| String::from_utf8_lossy(&b).into_owned()).unwrap_or_default();
        let mut meta = BTreeMap::from([("record_kind".into(), JsonValue::string(rk)), ("subject".into(), JsonValue::string(&subject)), ("canonical_id".into(), JsonValue::string(&applied.canonical_id))]);
        if let Some(ref key) = scoped_key { insert_idem_fields(&mut meta, key, &req_digest, &s.principal_id, &applied.canonical_id, Some(&outcome)); }
        let delta_bytes = json::encode(&JsonValue::Object(meta)).map_err(|_| self.reply_refusal(v, 500, "EncodeFailed", "cannot encode witness delta", ExitCode::FoundationIo, vec![]))?;
        let delta = DeltaRecord { kind: format!("witness.{rk}"), lane: "operator".into(), subject, cas_root: Some(cas_m.root), refs: Vec::new(), payload: delta_bytes };
        let hum = format!("admitted {rk} {}", applied.canonical_id);
        Ok(self.commit_decoded_cell_fil(s, vec![delta], Vec::new(), scoped_key, req_digest, applied.canonical_id, data, hum))
    }

    fn resolve_cut_and_view<'a>(
        &self, store: &'a AdmittedWitnessStore, s: &VerifiedSession, ctx: &str, verb: &str,
        args: &BTreeMap<String, JsonValue>, default_venue: &str, public_venue: bool, cut: &QueryCut,
    ) -> Result<(ViewerContext, DisclosureUse, &'a DisclosurePolicy), ServiceReply> {
        let pid = optional_opt_str_arg(args, "policy_id").map_err(|m| self.w_usage(s, ctx, verb, "InvalidPolicyId", m))?
            .ok_or_else(|| self.w_usage(s, ctx, verb, "MissingPolicyId", "Admitted witness query requires `policy_id`."))?;
        let policy = store.policy(&pid).map_err(|e| self.w_err(s, ctx, verb, e, false))?;
        let purpose = optional_str_arg(args, "purpose", "analysis").map_err(|m| self.w_usage(s, ctx, verb, "InvalidPurpose", m))?;
        let viewer = store.build_viewer(&s.principal_id, purpose, cut.at()).map_err(|e| self.w_err(s, ctx, verb, e, true))?;
        let vscope = ScopeId::parse(default_venue).map_err(|e| self.w_usage(s, ctx, verb, "InvalidVenue", e))?;
        let dv = if public_venue { DisclosureVenue::Public(vscope) } else { DisclosureVenue::Internal(vscope) };
        let fmt_use = args.get("disclosure_use").filter(|v| !matches!(v, JsonValue::Null)).map(|v| {
            json::encode(v).map_err(|e| e.to_string()).and_then(|b| fpline_formats::json::parse(&b).map_err(|e| e.to_string()))
        }).transpose().map_err(|m| self.w_usage(s, ctx, verb, "InvalidDisclosureUse", m))?;
        let usage = parse_disclosure_use(fmt_use.as_ref(), dv).map_err(|e| self.w_err(s, ctx, verb, e, true))?;
        if public_venue && !matches!(usage.venue, DisclosureVenue::Public(_)) {
            return Err(self.w_usage(s, ctx, verb, "InvalidDisclosureUse", "Public audience requires a public disclosure venue."));
        }
        Ok((viewer, usage, policy))
    }

    fn resolve_witness_cut(&self, s: &VerifiedSession, ctx: &str, verb: &str, args: &BTreeMap<String, JsonValue>) -> Result<(String, u64, QueryCut, Option<u64>), ServiceReply> {
        let aid = optional_opt_str_arg(args, "as_of").map_err(|m| self.w_usage(s, ctx, verb, "InvalidAsOf", m))?
            .or_else(|| self.latest_anchor_id.clone())
            .ok_or_else(|| self.w_code(s, ctx, verb, Some(201), "NoAnchor", "No published anchor available."))?;
        let anc = self.anchor_at(&aid).ok_or_else(|| self.w_code(s, ctx, verb, Some(201), "UnknownAnchor", format!("Unknown anchor `{aid}`.")))?;
        let fil_seq = anc.contexts.get(&ContextId::CellFil).map_or(0, |h| h.seq);
        if fil_seq == 0 { return Err(self.w_code(s, ctx, verb, Some(201), "NoClaimInDomain", "Pinned anchor has no committed CELL-FIL records.")); }
        let cut_unix: i64 = parse_int_arg(args, "cut_unix_secs").map_err(|m| self.w_usage(s, ctx, verb, "InvalidCutTime", m))?;
        let rid = RuntimeId::parse(&aid).map_err(|e| self.w_usage(s, ctx, verb, "InvalidAnchor", e))?;
        let cut = QueryCut::new(rid, fil_seq, Instant::from_unix_seconds(cut_unix)).map_err(|e| self.w_usage(s, ctx, verb, "InvalidCut", e))?;
        Ok((aid, fil_seq, cut, Some(anc.contexts.get(&ContextId::CellGate).map_or(0, |h| h.seq))))
    }

    fn unwrap_proj<T, E: fmt::Display>(&self, s: &VerifiedSession, ctx: &str, verb: &str, p: Projected<Result<T, E>>, code_fn: impl FnOnce(&E) -> Option<u16>) -> Result<T, ServiceReply> {
        match p {
            Projected::Visible(Ok(v)) => Ok(v),
            Projected::Visible(Err(e)) => Err(self.w_code(s, ctx, verb, code_fn(&e), "EngineRefused", e)),
            Projected::Redacted { digest, .. } => Err(self.w_code(s, ctx, verb, Some(301), "SocWall", format!("Redacted by disclosure policy ({digest})."))),
            Projected::NotFound => Err(self.w_code(s, ctx, verb, Some(201), "NoClaimInDomain", "Record not found or not disclosed at this cut.")),
        }
    }

    fn proj_filing_opt(&self, s: &VerifiedSession, ctx: &str, verb: &str, hist: &FilingHistory, cell: fpline_claim::FilingCell, ext: fpline_claim::FilingExtraction, pol: &FilingVintagePolicy, cut: &QueryCut, mode: fpline_claim::FilingReadMode, req: Option<fpline_claim::FilingFactId>, vctx: &ViewContext<'_>) -> Result<Option<FilingSelection>, ServiceReply> {
        let p = AdmittedWitnessStore::project_filing_binding(hist, cell, ext, pol.clone(), cut.clone(), mode, req, vctx).map_err(|e| self.w_err(s, ctx, verb, e.into(), false))?;
        match p {
            Projected::Visible(Ok(sel)) => Ok(Some(sel)),
            Projected::Visible(Err(FilingQueryError::NoFactInDomain)) | Projected::NotFound => Ok(None),
            other => self.unwrap_proj(s, ctx, verb, other, |e| Some(WitnessError::Filing(e.clone()).refusal_code())).map(Some),
        }
    }

    fn res_basis(&self, st: &AdmittedWitnessStore, s: &VerifiedSession, v: &str, t: &BasisRefTemplate, cut: &QueryCut, vctx: &ViewContext<'_>) -> Result<SelectedMovementBasis, ServiceReply> {
        let handoff = t.handoff.bind_cut(cut).map_err(|e| self.w_err(s, "CELL-FIL", v, e, false))?;
        let sources: Vec<LegalIntervalSelection> = t.sources.iter().map(|lr| {
            let p = st.project_legal_ref(lr, cut, vctx).map_err(|e| self.w_err(s, "CELL-FIL", v, e, false))?;
            self.unwrap_proj(s, "CELL-FIL", v, p, |e| e.refusal_code())
        }).collect::<Result<_, _>>()?;
        Ok(SelectedMovementBasis { handoff, sources })
    }
    fn res_price(&self, st: &AdmittedWitnessStore, s: &VerifiedSession, v: &str, t: &TariffPriceRefTemplate, cut: &QueryCut, vctx: &ViewContext<'_>) -> Result<SelectedTariffPrice, ServiceReply> {
        let p = st.project_legal_ref(&t.source, cut, vctx).map_err(|e| self.w_err(s, "CELL-FIL", v, e, false))?;
        Ok(SelectedTariffPrice { movement: t.movement.clone(), selection: self.unwrap_proj(s, "CELL-FIL", v, p, |e| e.refusal_code())?, schedule: t.schedule.clone(), component: t.component.clone(), denominator: t.denominator.clone() })
    }
    fn build_movement(&self, st: &AdmittedWitnessStore, s: &VerifiedSession, v: &str, pm: &ParsedMovementSpec, cut: &QueryCut, eval_at: Instant, vctx: &ViewContext<'_>) -> Result<MovementCeiling, ServiceReply> {
        let seed = match &pm.seed {
            MovementSeedTemplate::Indexed { previous_basis, prior_ceiling, prior_rate } => MovementCeilingSeed::Indexed {
                previous_basis: self.res_basis(st, s, v, previous_basis, cut, vctx)?,
                prior_ceiling: Box::new(self.res_price(st, s, v, prior_ceiling, cut, vctx)?),
                prior_rate: self.res_price(st, s, v, prior_rate, cut, vctx)?,
            },
            MovementSeedTemplate::ResetFromNonIndex { previous_basis, prior_rate } => MovementCeilingSeed::ResetFromNonIndex {
                previous_basis: self.res_basis(st, s, v, previous_basis, cut, vctx)?, prior_rate: self.res_price(st, s, v, prior_rate, cut, vctx)?,
            },
            MovementSeedTemplate::InitialRate { rate } => MovementCeilingSeed::InitialRate { rate: self.res_price(st, s, v, rate, cut, vctx)? },
        };
        let notice = pm.notice.as_ref().map(|n| -> Result<SelectedIndexNotice, ServiceReply> {
            let p = st.project_legal_ref(&n.source, cut, vctx).map_err(|e| self.w_err(s, "CELL-FIL", v, e, false))?;
            let sel = self.unwrap_proj(s, "CELL-FIL", v, p, |e| e.refusal_code())?;
            let dig = n.multiplier_source_digest.unwrap_or_else(|| sel.fingerprint());
            let src = SourceIdentity::new(&n.multiplier_source_ref, dig).map_err(|e| self.w_usage(s, "CELL-FIL", v, "InvalidNotice", e))?;
            let multiplier = NoticeMultiplier::from_decimal(n.multiplier_mantissa, 6, src).map_err(|e| self.w_usage(s, "CELL-FIL", v, "InvalidNotice", e))?;
            Ok(SelectedIndexNotice { selection: sel, accession: n.accession.clone(), version: n.version.clone(), index_year: n.index_year, multiplier, admission: n.admission.clone() })
        }).transpose()?;
        let rules = match (&pm.rules_version, &pm.rounding_id) {
            (Some(rv), Some(ri)) => CeilingRules::new(rv, ri).map_err(|e| self.w_usage(s, "CELL-FIL", v, "InvalidCeilingRules", e))?,
            (None, None) => CeilingRules::v1(),
            _ => return Err(self.w_usage(s, "CELL-FIL", v, "InvalidCeilingRules", "rules_version and rounding_id must be paired.")),
        };
        let spec = MovementCeilingSpec {
            basis: self.res_basis(st, s, v, &pm.basis, cut, vctx)?, seed, notice, rules,
            proposed_rate: pm.proposed_rate.as_ref().map(|r| self.res_price(st, s, v, r, cut, vctx)).transpose()?,
            grandfathered_floor: pm.grandfathered_floor.as_ref().map(|r| self.res_price(st, s, v, r, cut, vctx)).transpose()?,
            index_year: pm.index_year, reporting_utc_offset_seconds: pm.reporting_utc_offset_seconds, evaluated_at: eval_at,
            admission: pm.admission.clone(), sender: pm.sender.clone(),
        };
        let r = movement::assess_movement(&spec, vctx).map_err(|e| self.w_err(s, "CELL-FIL", v, e.into(), false))?;
        self.unwrap_proj(s, "CELL-FIL", v, r, MovementError::refusal_code)
    }

    pub(crate) fn run_admitted_rev_cos(&self, s: &VerifiedSession, args: &BTreeMap<String, JsonValue>, v: &str) -> ServiceReply {
        self.run_admitted_rev_cos_inner(s, args, v).unwrap_or_else(|r| r)
    }
    fn run_admitted_rev_cos_inner(&self, s: &VerifiedSession, args: &BTreeMap<String, JsonValue>, v: &str) -> Result<ServiceReply, ServiceReply> {
        let mid = match optional_opt_str_arg(args, "mapping_id") { Ok(Some(x)) if !x.trim().is_empty() => x, _ => return Err(self.w_usage(s, "CELL-SCR", v, "InvalidMappingId", "mapping_id must be non-blank.")) };
        let (aid, fil_seq, cut, _) = self.resolve_witness_cut(s, "CELL-SCR", v, args)?;
        let st = self.replay_witness_store(s, v, Some(fil_seq))?;
        let pm = st.rev_cos_mapping(&mid).ok_or_else(|| self.w_code(s, "CELL-SCR", v, Some(272), "RateBasisJoinMissing", "No admitted BD-081 Page 700 mapping found for mapping_id at this cut."))?;
        let (viewer, usage, policy) = self.resolve_cut_and_view(&st, s, "CELL-SCR", v, args, "internal-rev-cos", false, &cut)?;
        let vctx = ViewContext { viewer: &viewer, policy, usage: &usage };
        let hist = st.build_filing_history(pm.scope.clone(), &pm.scope_tag).map_err(|e| self.w_err(s, "CELL-SCR", v, e, false))?;
        let pf = |b: &ParsedFilingBinding| self.proj_filing_opt(s, "CELL-SCR", v, &hist, b.cell.clone(), b.extraction.clone(), &pm.vintage_policy, &cut, b.read_mode, b.require_fact.clone(), &vctx);
        let (mut m_basis, mut i_basis) = (Vec::new(), Vec::new());
        for b in &pm.basis {
            let handoff = b.handoff.bind_cut(&cut).map_err(|e| self.w_err(s, "CELL-SCR", v, e, false))?;
            let legal_sources = b.legal_sources.iter().map(|lr| {
                let p = st.project_legal_ref(lr, &cut, &vctx).map_err(|e| self.w_err(s, "CELL-SCR", v, e, false))?;
                self.unwrap_proj(s, "CELL-SCR", v, p, |e| e.refusal_code())
            }).collect::<Result<Vec<_>, _>>()?;
            m_basis.push(RevenueBasisBinding { id: b.id.clone(), handoff, clauses: b.clauses.iter().map(|c| RevenueClauseBinding { clause: c.clause.clone(), fact: c.fact, locator: c.locator.clone(), text_sha256: c.text_sha256 }).collect(), revenue: b.revenue.as_ref().map(to_rev_fb) });
            i_basis.push(RevenueBasisSelection { id: b.id.clone(), legal_sources, revenue: b.revenue.as_ref().map(pf).transpose()?.flatten() });
        }
        let mapping = RevenueCosMapping::from_admitted(RevenueCosMappingSpec {
            id: pm.id.clone(), mapping_digest: pm.mapping_digest, scope: pm.scope.clone(), cut: cut.clone(),
            vintage_policy: pm.vintage_policy.clone(), respondent: pm.respondent.clone(), calendar_year: pm.calendar_year,
            reporting_utc_offset_seconds: pm.reporting_utc_offset_seconds, revenue: to_rev_fb(&pm.revenue),
            filed_cos: to_rev_fb(&pm.filed_cos), basis: m_basis, admission: pm.admission.clone(),
        }).map_err(|e| self.w_code(s, "CELL-SCR", v, e.refusal_code(), "InvalidRevCosMapping", e))?;
        let calc = self.unwrap_proj(s, "CELL-SCR", v, rev_cos::screen(&mapping, &RevenueCosInputs { revenue: pf(&pm.revenue)?, filed_cos: pf(&pm.filed_cos)?, basis: i_basis }, &pm.sender, &vctx).map_err(|e| self.w_err(s, "CELL-SCR", v, e.into(), false))?, RevenueCosError::refusal_code)?;
        let view = self.unwrap_proj(s, "CELL-SCR", v, calc.project(&vctx).map_err(|e| self.w_err(s, "CELL-SCR", v, e.into(), false))?, RevenueCosError::refusal_code)?;
        let ratio = match view.ratio() {
            RevenueRatio::Exact(r) => JsonValue::Object(BTreeMap::from([("numerator".into(), JsonValue::string(r.numerator().to_string())), ("denominator".into(), JsonValue::string(r.denominator().to_string()))])),
            RevenueRatio::Undecidable { zero_denominator, .. } => JsonValue::Object(BTreeMap::from([("undecidable".into(), JsonValue::Bool(true)), ("zero_denominator".into(), JsonValue::Bool(*zero_denominator))])),
        };
        let data = BTreeMap::from([
            ("engine".into(), JsonValue::string("fpline-regscreen::rev_cos::screen")), ("mapping_id".into(), JsonValue::string(&mid)),
            ("status".into(), JsonValue::string(view.status())), ("state".into(), JsonValue::string(format!("{:?}", view.state()))),
            ("ratio".into(), ratio), ("basis_count".into(), JsonValue::unsigned(view.basis().len() as u64)),
            ("coverage_available".into(), JsonValue::Bool(view.coverage().is_ok())), ("fingerprint".into(), JsonValue::string(view.fingerprint().to_hex())),
        ]);
        Ok(self.reply_ok(v, Some(aid), data, format!("rev_cos screen {mid}: {:?}", view.state())))
    }

    pub(crate) fn handle_tariff_admitted(&self, s: &VerifiedSession, args: &BTreeMap<String, JsonValue>) -> ServiceReply {
        self.handle_tariff_admitted_inner(s, args).unwrap_or_else(|r| r)
    }
    fn handle_tariff_admitted_inner(&self, s: &VerifiedSession, args: &BTreeMap<String, JsonValue>) -> Result<ServiceReply, ServiceReply> {
        let v = "tariff.ceiling";
        let mov_id = optional_opt_str_arg(args, "movement_id").map_err(|m| self.w_usage(s, "CELL-FIL", v, "InvalidArg", m))?;
        let rol_id = optional_opt_str_arg(args, "rollover_id").map_err(|m| self.w_usage(s, "CELL-FIL", v, "InvalidArg", m))?;
        if mov_id.is_some() && rol_id.is_some() { return Err(self.w_usage(s, "CELL-FIL", v, "ConflictingArgs", "Specify either movement_id or rollover_id, not both.")); }
        let (aid, fil_seq, cut, _) = self.resolve_witness_cut(s, "CELL-FIL", v, args)?;
        let eval_at = match args.get("evaluated_at_unix_secs") {
            None | Some(JsonValue::Null) => cut.at(),
            Some(_) => Instant::from_unix_seconds(parse_int_arg::<i64>(args, "evaluated_at_unix_secs").map_err(|m| self.w_usage(s, "CELL-FIL", v, "InvalidArg", m))?),
        };
        let st = self.replay_witness_store(s, v, Some(fil_seq))?;
        let (viewer, usage, policy) = self.resolve_cut_and_view(&st, s, "CELL-FIL", v, args, "internal-tariff", false, &cut)?;
        let vctx = ViewContext { viewer: &viewer, policy, usage: &usage };
        if let Some(mid) = mov_id {
            let pm = st.movement_spec(&mid).map_err(|e| self.w_err(s, "CELL-FIL", v, e, false))?;
            let mc = self.build_movement(&st, s, v, pm, &cut, eval_at, &vctx)?;
            let mv = self.unwrap_proj(s, "CELL-FIL", v, mc.project(&vctx).map_err(|e| self.w_err(s, "CELL-FIL", v, e.into(), false))?, MovementError::refusal_code)?;
            let ou = |c: Option<CeilingCents>| c.map_or(JsonValue::Null, |x| JsonValue::string(x.units().to_string()));
            let data = BTreeMap::from([
                ("engine".into(), JsonValue::string("fpline-tariff::movement::assess_movement")), ("movement_id".into(), JsonValue::string(&mid)),
                ("status".into(), JsonValue::string(mv.status())), ("basis".into(), JsonValue::string(mv.basis.as_str())),
                ("index_year".into(), JsonValue::Number(mv.index_year.to_string())), ("comparison".into(), JsonValue::string(format!("{:?}", mv.comparison))),
                ("change".into(), JsonValue::string(format!("{:?}", mv.change))), ("prior_ceiling_units".into(), ou(mv.prior_ceiling)),
                ("prior_filed_rate_units".into(), ou(mv.prior_filed_rate)), ("proposed_rate_units".into(), ou(mv.proposed_rate)),
                ("reset_base_units".into(), ou(mv.reset_base)), ("fingerprint".into(), JsonValue::string(mv.fingerprint.to_hex())),
            ]);
            return Ok(self.reply_ok(v, Some(aid), data, format!("movement ceiling {mid}: {:?}/{:?}", mv.comparison, mv.change)));
        }
        let rid = rol_id.unwrap_or_default();
        let pr = st.rollover_spec(&rid).map_err(|e| self.w_err(s, "CELL-FIL", v, e, false))?;
        let anchors = pr.anchors.iter().map(|a| Ok(RolloverAnchor { basis: self.res_basis(&st, s, v, &a.basis, &cut, &vctx)?, prior_ceiling: self.res_price(&st, s, v, &a.prior_ceiling, &cut, &vctx)?, filed_rate: self.res_price(&st, s, v, &a.filed_rate, &cut, &vctx)? })).collect::<Result<Vec<_>, ServiceReply>>()?;
        let spec = RolloverInventorySpec { population: pr.population.clone(), world: pr.world.clone(), carrier: pr.carrier.clone(), index_year: pr.index_year, reporting_utc_offset_seconds: pr.reporting_utc_offset_seconds, cut: cut.clone(), anchors, admission: pr.admission.clone(), sender: pr.sender.clone() };
        let inv = self.unwrap_proj(s, "CELL-FIL", v, rollover::freeze_rollover_inventory(&spec, &vctx).map_err(|e| self.w_err(s, "CELL-FIL", v, e.into(), false))?, RolloverError::refusal_code)?;
        let iv = self.unwrap_proj(s, "CELL-FIL", v, inv.project(&vctx).map_err(|e| self.w_err(s, "CELL-FIL", v, e.into(), false))?, RolloverError::refusal_code)?;
        let mut data = BTreeMap::from([
            ("engine".into(), JsonValue::string("fpline-tariff::rollover")), ("rollover_id".into(), JsonValue::string(&rid)),
            ("timing".into(), JsonValue::string(format!("{:?}", iv.timing))), ("boundary_unix_secs".into(), JsonValue::Number(iv.boundary.unix_seconds().to_string())),
            ("anchor_count".into(), JsonValue::unsigned(iv.anchors.len() as u64)), ("inventory_fingerprint".into(), JsonValue::string(iv.fingerprint.to_hex())),
        ]);
        if args.get("reconcile_movement_ids").is_some_and(|x| !matches!(x, JsonValue::Null)) {
            let mids = parse_str_arr(args, "reconcile_movement_ids").map_err(|m| self.w_usage(s, "CELL-FIL", v, "InvalidArg", m))?;
            let asses = mids.iter().map(|m| self.build_movement(&st, s, v, st.movement_spec(m).map_err(|e| self.w_err(s, "CELL-FIL", v, e, false))?, &cut, eval_at, &vctx)).collect::<Result<Vec<_>, _>>()?;
            let rec = self.unwrap_proj(s, "CELL-FIL", v, rollover::reconcile_rollover(&inv, &asses, &vctx).map_err(|e| self.w_err(s, "CELL-FIL", v, e.into(), false))?, RolloverError::refusal_code)?;
            let rv = self.unwrap_proj(s, "CELL-FIL", v, rec.project(&vctx).map_err(|e| self.w_err(s, "CELL-FIL", v, e.into(), false))?, RolloverError::refusal_code)?;
            data.insert("status".into(), JsonValue::string(rv.status()));
            data.insert("reconciled".into(), JsonValue::Object(BTreeMap::from([
                ("declared_baseline".into(), JsonValue::unsigned(rv.coverage.declared_baseline as u64)), ("assessed_at_boundary".into(), JsonValue::unsigned(rv.coverage.assessed_at_boundary as u64)),
                ("missing_at_boundary".into(), JsonValue::unsigned(rv.coverage.missing_at_boundary as u64)), ("new_to_declared_inventory".into(), JsonValue::unsigned(rv.coverage.new_to_declared_inventory as u64)),
                ("fingerprint".into(), JsonValue::string(rv.fingerprint.to_hex())),
            ])));
        }
        Ok(self.reply_ok(v, Some(aid), data, format!("rollover {rid}: {} anchor(s)", iv.anchors.len())))
    }

    fn derive_stamp_assurance(&self, gate_max_seq: Option<u64>) -> AssuranceGuard {
        let recs = self.replay_gate_records(gate_max_seq);
        let mut ordered: Vec<_> = recs.iter().collect();
        ordered.sort_by_key(|r| r.seq);
        let zero = fpline_core::Digest::from_bytes([0u8; 32]);
        let mut used = BTreeSet::new();
        let mut pick = |ids: &[&str], fallback: &str| {
            for r in ordered.iter().rev().filter(|r| ids.contains(&r.gate_id.as_str())) {
                if r.outcome_str != "PASS" { break; }
                let ok = r.log_valid && r.measured_denominators > 0 && r.claim_kind == fpline_registry::gate_eval::ClaimKind::K && !r.anchor_id.trim().is_empty() && r.anchor_digest != zero;
                if ok && !used.contains(&r.record_id) && let Ok(c) = GateRecordCitation::cited(&r.gate_id, &r.record_id, GateRecordState::Pass) {
                    used.insert(r.record_id.clone());
                    return c;
                }
            }
            GateRecordCitation::pending(fallback)
        };
        let (g1, g2, g3) = (pick(&["KA-FILE-01"], "KA-FILE-01"), pick(&["KA-RB-05", "KA-RB-05/official"], "KA-RB-05"), pick(&["GATE-TRF-01", "GATE-TRF-COS"], "GATE-TRF-01"));
        AssuranceGuard::evaluate(g1, g2, g3)
    }

    pub(crate) fn handle_stamp_draft_prepare(&mut self, s: &VerifiedSession, args: &BTreeMap<String, JsonValue>, idem_key: Option<&str>) -> ServiceReply {
        self.handle_stamp_inner(s, args, idem_key).unwrap_or_else(|r| r)
    }
    fn handle_stamp_inner(&mut self, s: &VerifiedSession, args: &BTreeMap<String, JsonValue>, idem_key: Option<&str>) -> Result<ServiceReply, ServiceReply> {
        let v = "stamp.draft.prepare";
        if let Err(e) = self.sessions.require_role(s, ServiceRoleCap::FilingWrite) { return Err(self.reply_auth_err(v, &e)); }
        let (_ck, scoped_key, req_digest) = self.begin_keyed_write(s, Some("CELL-DEC"), v, "stamp", "draft_id", args, idem_key)?;
        let Some(wording_lint) = self.wording.as_ref() else { return Err(self.reply_refusal_for(Some(s), Some("CELL-DEC"), v, 542, "WordingLintUnavailable", "Wording lint registry is not loaded on this node.", ExitCode::Degraded, vec![])); };
        let rules_id = match optional_opt_str_arg(args, "rules_id") { Ok(Some(x)) if !x.trim().is_empty() => x, _ => return Err(self.w_usage(s, "CELL-DEC", v, "MissingRulesId", "stamp.draft.prepare requires `rules_id`.")) };
        let audience = match optional_str_arg(args, "audience", "internal") { Ok("internal") => Audience::Internal, Ok("public") => Audience::Public, _ => return Err(self.w_usage(s, "CELL-DEC", v, "InvalidAudience", "audience must be `internal` or `public`.")) };
        let (_aid, fil_seq, cut, gate_seq) = self.resolve_witness_cut(s, "CELL-DEC", v, args)?;
        let st = self.replay_witness_store(s, v, Some(fil_seq))?;
        let rec = st.p700_rules(&rules_id).map_err(|e| self.w_err(s, "CELL-DEC", v, e, false))?;
        let fspec = to_filing_spec(&rec.filing_spec);
        let cmap_src = optional_opt_str_arg(args, "concept_map_toml").map_err(|m| self.w_usage(s, "CELL-DEC", v, "InvalidArg", m))?;
        let concept_map = ConceptMap::load(cmap_src.as_deref().unwrap_or(EMBED_CONCEPT_MAP_TOML), fspec.concept_map_sha256).map_err(|e| self.w_code(s, "CELL-DEC", v, e.refusal_code(), "ConceptMapError", e))?;
        let bindings = rec.bindings.iter().map(|b| parse_p700_line(&b.line_code).map(|line| Page700Binding { line, cell: b.cell.clone(), extraction: b.extraction.clone() })).collect::<Result<Vec<_>, _>>().map_err(|m| self.w_usage(s, "CELL-DEC", v, "InvalidPage700Line", m))?;
        let bzs = rec.blank_zero_rules.iter().map(|r| parse_p700_line(&r.line_code).map(|line| BlankZeroRule { line, rule: r.rule.clone(), nil_reason: r.nil_reason.clone(), admission: r.admission.clone() })).collect::<Result<Vec<_>, _>>().map_err(|m| self.w_usage(s, "CELL-DEC", v, "InvalidPage700Line", m))?;
        let rules = Page700Rules::from_admitted(Page700RulesSpec {
            rules_version: rec.rules_version.clone(), construction: rec.construction.clone(), mapping_digest: rec.mapping_digest,
            scope: rec.scope.clone(), cut: cut.clone(), vintage_policy: rec.vintage_policy.clone(), respondent: rec.respondent.clone(),
            calendar_year: rec.calendar_year, reporting_utc_offset_seconds: rec.reporting_utc_offset_seconds, admission: rec.admission.clone(), bindings, blank_zero_rules: bzs,
        }).map_err(|e| self.w_code(s, "CELL-DEC", v, e.refusal_code(), "InvalidP700Rules", e))?;
        let is_pub = audience == Audience::Public;
        let (viewer, usage, policy) = self.resolve_cut_and_view(&st, s, "CELL-DEC", v, args, if is_pub { "public-stamp" } else { "internal-stamp" }, is_pub, &cut)?;
        let vctx = ViewContext { viewer: &viewer, policy, usage: &usage };
        let hist = st.build_filing_history(rec.scope.clone(), &rec.scope_tag).map_err(|e| self.w_err(s, "CELL-DEC", v, e, false))?;
        let mut selections = Vec::new();
        for b in &rec.bindings {
            if let Some(sel) = self.proj_filing_opt(s, "CELL-DEC", v, &hist, b.cell.clone(), b.extraction.clone(), &rec.vintage_policy, &cut, b.read_mode, b.require_fact.clone(), &vctx)? { selections.push(sel); }
        }
        let extra = CrossScheduleInputs {
            pipeline_label: optional_opt_str_arg(args, "pipeline_label").map_err(|m| self.w_usage(s, "CELL-DEC", v, "InvalidArg", m))?,
            record_identity_mismatch_as_edit_failure: optional_bool_arg(args, "record_identity_mismatch_as_edit_failure", false).map_err(|m| self.w_usage(s, "CELL-DEC", v, "InvalidArg", m))?,
            non_gaap_labels: parse_str_arr(args, "non_gaap_labels").map_err(|m| self.w_usage(s, "CELL-DEC", v, "InvalidArg", m))?,
            requested_flag_assertions: parse_str_arr(args, "requested_flag_assertions").map_err(|m| self.w_usage(s, "CELL-DEC", v, "InvalidArg", m))?,
            notes: parse_str_arr(args, "notes").map_err(|m| self.w_usage(s, "CELL-DEC", v, "InvalidArg", m))?.into_iter().map(TextSegment::Authored).collect(),
            line10_revenue: args.get("line10_revenue_cents").filter(|x| !matches!(x, JsonValue::Null)).map(|_| parse_int_arg::<i128>(args, "line10_revenue_cents").map(|c| Money::new(Ccy::Usd, c))).transpose().map_err(|m| self.w_usage(s, "CELL-DEC", v, "InvalidArg", m))?,
            ..CrossScheduleInputs::default()
        };
        let req = fpline_stamp::RenderRequest { spec: Some(&fspec), concept_map: &concept_map, rules: &rules, selections: &selections, sender: &rec.sender, view_context: &vctx, audience, assurance: self.derive_stamp_assurance(gate_seq), wording_lint, extra };
        let draft = render_form6_p700(&req).map_err(|e| self.w_code(s, "CELL-DEC", v, e.refusal_code(), "StampRefused", e))?;
        let draft_hex = draft.draft_digest.to_hex();
        let draft_id = draft.id.clone();
        let flags = JsonValue::Object(draft.flags.entries().into_iter().map(|(k, _)| (k.to_owned(), JsonValue::Bool(false))).collect());
        let om = |m: Option<Money>| m.map_or(JsonValue::Null, |x| JsonValue::string(x.minor().to_string()));
        let pure = BTreeMap::from([
            ("engine".into(), JsonValue::string("fpline-stamp::render_form6_p700")), ("draft_id".into(), JsonValue::string(&draft_id)),
            ("draft_digest".into(), JsonValue::string(&draft_hex)), ("canonical_bytes_digest".into(), JsonValue::string(hash(&draft.canonical_bytes()).to_hex())),
            ("filing_spec_id".into(), JsonValue::string(&draft.filing_spec_id)), ("form".into(), JsonValue::string(&draft.form)),
            ("form_year".into(), JsonValue::Number(draft.form_year.to_string())), ("respondent_cid".into(), JsonValue::string(&draft.respondent_cid)),
            ("watermark".into(), JsonValue::string(&draft.watermark)), ("assurance_disposition".into(), JsonValue::string(draft.assurance.disposition.as_str())),
            ("computed_total_cos_minor".into(), om(draft.computed_total_cos)), ("filed_total_cos_minor".into(), om(draft.filed_total_cos)),
            ("cos_residual_minor".into(), om(draft.cos_residual)), ("gap_count".into(), JsonValue::unsigned(draft.gaps.len() as u64)),
            ("diff_count".into(), JsonValue::unsigned(draft.diffs.len() as u64)), ("edit_check_count".into(), JsonValue::unsigned(draft.edit_checks.len() as u64)),
            ("flags".into(), flags),
        ]);
        let id_c = draft_id.clone();
        let (cas_root, seq, anc) = self.commit_keyed_cell_batch(
            s, v, ContextId::CellDec, "stamp-draft", "stamp.draft", "operator", draft_id.clone(), pure.clone(),
            scoped_key, req_digest, draft_id.clone(), move |r, n| format!(r#"{{"draft_id":"{id_c}","seq":{n},"cas_root":"{}"}}"#, r.to_hex()),
            TimeSource::Filing, cut.at().unix_seconds(),
        )?;
        let mut data = pure;
        data.extend([("already_prepared".into(), JsonValue::Bool(false)), ("seq".into(), JsonValue::unsigned(seq)), ("cas_root".into(), JsonValue::string(cas_root.to_hex()))]);
        Ok(self.reply_ok(v, Some(anc), data, format!("prepared Form 6 Page 700 draft {draft_id} ({})", draft.assurance.disposition.as_str())))
    }
}
