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
use fpline_cos::{
    BlankZeroRule, CohortDeclaration, CohortError, CohortRowDeclaration, CohortRowOutcome,
    CohortSpec, CohortThreshold, CosError, Page700Binding, Page700Line, Page700Rules,
    Page700RulesSpec,
};
use fpline_envelope::{ExitCode, JsonValue, json};
use fpline_filing::witness_codec::{
    AdmittedWitnessStore, BasisRefTemplate, MovementSeedTemplate, ParsedFilingBinding,
    ParsedFilingSpec, ParsedMovementSpec, ParsedP700RuleRecord, ParsedPctRateBinding,
    TariffPriceRefTemplate, WitnessEntry, WitnessError, parse_disclosure_use,
};
use fpline_ledger::{ContextId, DeltaRecord};
use fpline_money::{Ccy, Money};
use fpline_registry::wording::TextSegment;
use fpline_regscreen::pct::PctDisposition;
use fpline_regscreen::pct_source::{
    self, PctFiledTotalBinding, PctRateBinding, PctSourceError, PctSourceInputs, PctSourceMapping,
    PctSourceMappingSpec,
};
use fpline_regscreen::rev_cos::{
    self, RevenueBasisBinding, RevenueBasisSelection, RevenueClauseBinding, RevenueCosError,
    RevenueCosInputs, RevenueCosMapping, RevenueCosMappingSpec, RevenueFilingBinding, RevenueRatio,
};
use fpline_regscreen::ror_interval::{
    self, BaseTiming, CellPosition, ConceptReceipt, Construction, ConstructionCard,
    ReturnCellBinding, ReturnEligibility, ReturnError, ReturnMemberInputs, ReturnMemberSpec,
    ReturnMetric, ReturnPopulationMapping, ReturnPopulationSpec, ReturnTerm, TaxAllowanceRegime,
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

/// Every regular file under `folder`, however it is laid out. Links are not followed.
fn files_under(folder: &std::path::Path) -> Result<Vec<Vec<u8>>, String> {
    const MAX_FILES: usize = 4096;
    let mut room = 128 * 1024 * 1024;
    let (mut files, mut folders) = (Vec::new(), vec![folder.to_path_buf()]);
    while let Some(folder) = folders.pop() {
        for entry in std::fs::read_dir(&folder).map_err(|e| e.to_string())? {
            let entry = entry.map_err(|e| e.to_string())?;
            let kind = entry.file_type().map_err(|e| e.to_string())?;
            if kind.is_dir() {
                folders.push(entry.path());
            } else if kind.is_file() {
                let bytes = crate::daemon::read_bounded_regular_file(&entry.path(), room)?;
                room -= bytes.len();
                files.push(bytes);
            }
            if files.len() + folders.len() > MAX_FILES { return Err(format!("more than {MAX_FILES} files")); }
        }
    }
    Ok(files)
}
/// Page 700 concept maps this build carries: the shared v0 map, then the reviewed map of each
/// published Form 6 taxonomy. Without a `concept_map_toml` argument the draft uses the one whose
/// SHA-256 the FilingSpec pins, and the loader refuses the digest when none matches.
const EMBED_CONCEPT_MAPS_TOML: [&str; 5] = [
    include_str!("../../../registries/ferc_xbrl_concepts/2025-v0.toml"),
    include_str!("../../../registries/ferc_xbrl_concepts/form6-p700-2022-01-01.toml"),
    include_str!("../../../registries/ferc_xbrl_concepts/form6-p700-2023-04-01.toml"),
    include_str!("../../../registries/ferc_xbrl_concepts/form6-p700-2024-04-01.toml"),
    include_str!("../../../registries/ferc_xbrl_concepts/form6-p700-2025-04-01.toml"),
];
fn embedded_concept_map(pinned_sha256: [u8; 32]) -> &'static str {
    EMBED_CONCEPT_MAPS_TOML.into_iter()
        .find(|text| fpline_core::hash::sha256_bytes(text.as_bytes()) == pinned_sha256)
        .unwrap_or(EMBED_CONCEPT_MAPS_TOML[0])
}

pub(crate) use fpline_envelope::wire_args::parse_int_arg;
use fpline_envelope::wire_args::{exit_for_code, json_u64, parse_opt_i128_arg, parse_str_arr, parse_str_map};
fn parse_p700_line(code: &str) -> Result<Page700Line, &'static str> {
    Page700Line::ALL.iter().copied().find(|l| l.printed_line() == code).ok_or("unknown Page 700 line code")
}
fn parse_usd_map(args: &BTreeMap<String, JsonValue>, key: &str) -> Result<BTreeMap<String, Money>, String> {
    match args.get(key) {
        None | Some(JsonValue::Null) => Ok(BTreeMap::new()),
        Some(JsonValue::Object(m)) => m.iter().map(|(k, _)| parse_int_arg::<i128>(m, k).map(|c| (k.clone(), Money::new(Ccy::Usd, c)))).collect(),
        Some(_) => Err(format!("`{key}` must be a JSON object of USD minor-cent integers")),
    }
}
fn parse_opt_pct(args: &BTreeMap<String, JsonValue>) -> Result<Option<fpline_stamp::pct::PctInput>, String> {
    match args.get("pct") {
        None | Some(JsonValue::Null) => Ok(None),
        Some(JsonValue::Object(m)) => {
            let ps = m.get("proposed_increase_pp").and_then(JsonValue::as_str).ok_or("`pct.proposed_increase_pp` must be a rational string")?;
            let proposed_increase_pp = crate::domain_verbs::parse_rational_str(ps)?;
            let prior_year_minus_2_cos = parse_opt_i128_arg(m, "prior_year_minus_2_cos_cents")?.map(|c| Money::new(Ccy::Usd, c));
            let prior_year_minus_1_cos = parse_opt_i128_arg(m, "prior_year_minus_1_cos_cents")?.map(|c| Money::new(Ccy::Usd, c));
            Ok(Some(fpline_stamp::pct::PctInput { proposed_increase_pp, prior_year_minus_2_cos, prior_year_minus_1_cos }))
        }
        Some(_) => Err("`pct` must be a JSON object".into()),
    }
}
fn parse_opt_ceiling(args: &BTreeMap<String, JsonValue>) -> Result<Option<fpline_stamp::pct::CeilingComparison>, String> {
    match args.get("ceiling") {
        None | Some(JsonValue::Null) => Ok(None),
        Some(JsonValue::Object(m)) => {
            let proposed_rate_minor = Money::new(Ccy::Usd, parse_int_arg::<i128>(m, "proposed_rate_minor")?);
            let ceiling_rate_minor = Money::new(Ccy::Usd, parse_int_arg::<i128>(m, "ceiling_rate_minor")?);
            let Some(JsonValue::Bool(within_ceiling)) = m.get("within_ceiling") else { return Err("`ceiling.within_ceiling` must be boolean".into()); };
            Ok(Some(fpline_stamp::pct::CeilingComparison { proposed_rate_minor, ceiling_rate_minor, within_ceiling: *within_ceiling }))
        }
        Some(_) => Err("`ceiling` must be a JSON object".into()),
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
    pub(crate) fn w_usage(&self, s: &VerifiedSession, ctx: &str, verb: &str, title: &str, msg: impl fmt::Display) -> ServiceReply {
        self.reply_refusal_for(Some(s), Some(ctx), verb, 201, title, &msg.to_string(), ExitCode::Usage, vec![])
    }
    pub(crate) fn w_code(&self, s: &VerifiedSession, ctx: &str, verb: &str, code: Option<u16>, title: &str, msg: impl fmt::Display) -> ServiceReply {
        let c = code.unwrap_or(201);
        self.reply_refusal_for(Some(s), Some(ctx), verb, c, title, &msg.to_string(), exit_for_code(c), vec![])
    }
    pub(crate) fn w_err(&self, s: &VerifiedSession, ctx: &str, verb: &str, err: WitnessError, usage_invalid: bool) -> ServiceReply {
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

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn resolve_cut_and_view<'a>(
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

    pub(crate) fn resolve_witness_cut(&self, s: &VerifiedSession, ctx: &str, verb: &str, args: &BTreeMap<String, JsonValue>) -> Result<(String, u64, QueryCut, Option<u64>), ServiceReply> {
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

    pub(crate) fn unwrap_proj<T, E: fmt::Display>(&self, s: &VerifiedSession, ctx: &str, verb: &str, p: Projected<Result<T, E>>, code_fn: impl FnOnce(&E) -> Option<u16>) -> Result<T, ServiceReply> {
        match p {
            Projected::Visible(Ok(v)) => Ok(v),
            Projected::Visible(Err(e)) => Err(self.w_code(s, ctx, verb, code_fn(&e), "EngineRefused", e)),
            Projected::Redacted { digest, .. } => Err(self.w_code(s, ctx, verb, Some(301), "SocWall", format!("Redacted by disclosure policy ({digest})."))),
            Projected::NotFound => Err(self.w_code(s, ctx, verb, Some(201), "NoClaimInDomain", "Record not found or not disclosed at this cut.")),
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn proj_filing_opt(&self, s: &VerifiedSession, ctx: &str, verb: &str, hist: &FilingHistory, cell: fpline_claim::FilingCell, ext: fpline_claim::FilingExtraction, pol: &FilingVintagePolicy, cut: &QueryCut, mode: fpline_claim::FilingReadMode, req: Option<fpline_claim::FilingFactId>, vctx: &ViewContext<'_>) -> Result<Option<FilingSelection>, ServiceReply> {
        let p = AdmittedWitnessStore::project_filing_binding(hist, cell, ext, pol.clone(), cut.clone(), mode, req, vctx).map_err(|e| self.w_err(s, ctx, verb, e.into(), false))?;
        match p {
            Projected::Visible(Ok(sel)) => Ok(Some(sel)),
            Projected::Visible(Err(FilingQueryError::NoFactInDomain)) | Projected::NotFound => Ok(None),
            other => self.unwrap_proj(s, ctx, verb, other, |e| Some(WitnessError::Filing(e.clone()).refusal_code())).map(Some),
        }
    }

    fn proj_legal_opt(&self, st: &AdmittedWitnessStore, s: &VerifiedSession, ctx: &str, verb: &str, lr: &fpline_filing::witness_codec::LegalIntervalRef, cut: &QueryCut, vctx: &ViewContext<'_>) -> Result<Option<LegalIntervalSelection>, ServiceReply> {
        let p = st.project_legal_ref(lr, cut, vctx).map_err(|e| self.w_err(s, ctx, verb, e, false))?;
        match p {
            Projected::Visible(Ok(sel)) => Ok(Some(sel)),
            Projected::NotFound => Ok(None),
            other => self.unwrap_proj(s, ctx, verb, other, |e| e.refusal_code()).map(Some),
        }
    }

    fn build_p700_rules(&self, s: &VerifiedSession, ctx: &str, v: &str, rec: &ParsedP700RuleRecord, cut: &QueryCut) -> Result<Page700Rules, ServiceReply> {
        let bindings = rec.bindings.iter().map(|b| parse_p700_line(&b.line_code).map(|line| Page700Binding { line, cell: b.cell.clone(), extraction: b.extraction.clone() })).collect::<Result<Vec<_>, _>>().map_err(|m| self.w_usage(s, ctx, v, "InvalidPage700Line", m))?;
        let bzs = rec.blank_zero_rules.iter().map(|r| parse_p700_line(&r.line_code).map(|line| BlankZeroRule { line, rule: r.rule.clone(), nil_reason: r.nil_reason.clone(), admission: r.admission.clone() })).collect::<Result<Vec<_>, _>>().map_err(|m| self.w_usage(s, ctx, v, "InvalidPage700Line", m))?;
        Page700Rules::from_admitted(Page700RulesSpec {
            rules_version: rec.rules_version.clone(), construction: rec.construction.clone(), mapping_digest: rec.mapping_digest,
            scope: rec.scope.clone(), cut: cut.clone(), vintage_policy: rec.vintage_policy.clone(), respondent: rec.respondent.clone(),
            calendar_year: rec.calendar_year, reporting_utc_offset_seconds: rec.reporting_utc_offset_seconds, admission: rec.admission.clone(), bindings, blank_zero_rules: bzs,
        }).map_err(|e| self.w_code(s, ctx, v, e.refusal_code(), "InvalidP700Rules", e))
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
    pub(crate) fn build_movement(&self, st: &AdmittedWitnessStore, s: &VerifiedSession, v: &str, pm: &ParsedMovementSpec, cut: &QueryCut, eval_at: Instant, vctx: &ViewContext<'_>) -> Result<MovementCeiling, ServiceReply> {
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
            id: pm.id.clone(), mapping_digest: pm.mapping_digest, scope: pm.scope.clone(), cut: cut.clone(), legal_cut: cut.clone(),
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

    pub(crate) fn run_admitted_page700_cos(&self, s: &VerifiedSession, args: &BTreeMap<String, JsonValue>, v: &str) -> ServiceReply {
        self.run_admitted_page700_cos_inner(s, args, v).unwrap_or_else(|r| r)
    }
    fn run_admitted_page700_cos_inner(&self, s: &VerifiedSession, args: &BTreeMap<String, JsonValue>, v: &str) -> Result<ServiceReply, ServiceReply> {
        let rid = match optional_opt_str_arg(args, "rules_id") { Ok(Some(x)) if !x.trim().is_empty() => x, _ => return Err(self.w_usage(s, "CELL-SCR", v, "InvalidRulesId", "rules_id must be non-blank.")) };
        let (aid, fil_seq, cut, _) = self.resolve_witness_cut(s, "CELL-SCR", v, args)?;
        let st = self.replay_witness_store(s, v, Some(fil_seq))?;
        let rec = st.p700_rules(&rid).map_err(|e| self.w_err(s, "CELL-SCR", v, e, false))?;
        let (viewer, usage, policy) = self.resolve_cut_and_view(&st, s, "CELL-SCR", v, args, "internal-cos", false, &cut)?;
        let vctx = ViewContext { viewer: &viewer, policy, usage: &usage };
        let rules = self.build_p700_rules(s, "CELL-SCR", v, rec, &cut)?;
        let hist = st.build_filing_history(rec.scope.clone(), &rec.scope_tag).map_err(|e| self.w_err(s, "CELL-SCR", v, e, false))?;
        let mut selections = Vec::new();
        for b in &rec.bindings {
            if let Some(sel) = self.proj_filing_opt(s, "CELL-SCR", v, &hist, b.cell.clone(), b.extraction.clone(), &rec.vintage_policy, &cut, b.read_mode, b.require_fact.clone(), &vctx)? { selections.push(sel); }
        }
        let calc = self.unwrap_proj(s, "CELL-SCR", v, fpline_cos::cos(&rules, &selections, &rec.sender, &vctx).map_err(|e| self.w_err(s, "CELL-SCR", v, e.into(), false))?, CosError::refusal_code)?;
        let view = self.unwrap_proj(s, "CELL-SCR", v, calc.project(&vctx).map_err(|e| self.w_err(s, "CELL-SCR", v, e.into(), false))?, CosError::refusal_code)?;
        let comp_map: BTreeMap<String, JsonValue> = view.components().iter().map(|(l, c)| (format!("L{}", l.printed_line()), JsonValue::string(c.amount().minor().to_string()))).collect();
        let blank_applied = view.components().values().filter(|c| c.blank_rule().is_some()).count() as u64;
        let residual = view.residual().minor();
        let data = BTreeMap::from([
            ("recipe".into(), JsonValue::string("page700")), ("engine".into(), JsonValue::string("fpline-cos::cos")),
            ("rules_id".into(), JsonValue::string(&rid)), ("status".into(), JsonValue::string(view.status().as_str())),
            ("currency".into(), JsonValue::string("USD")), ("computed_total_cents".into(), JsonValue::string(view.computed_total().minor().to_string())),
            ("filed_line9_cents".into(), JsonValue::string(view.filed_total().minor().to_string())), ("residual_cents".into(), JsonValue::string(residual.to_string())),
            ("within_one_dollar".into(), JsonValue::Bool(residual.unsigned_abs() <= 100)), ("blank_rules_applied".into(), JsonValue::unsigned(blank_applied)),
            ("components_cents".into(), JsonValue::Object(comp_map)), ("rules_fingerprint".into(), JsonValue::string(rules.fingerprint().to_hex())),
            ("fingerprint".into(), JsonValue::string(view.fingerprint().to_hex())),
        ]);
        Ok(self.reply_ok(v, Some(aid), data, format!("admitted page700 cos {rid}: residual={residual}c")))
    }

    pub(crate) fn run_admitted_cos_cohort(&self, s: &VerifiedSession, args: &BTreeMap<String, JsonValue>, v: &str) -> ServiceReply {
        self.run_admitted_cos_cohort_inner(s, args, v).unwrap_or_else(|r| r)
    }
    fn run_admitted_cos_cohort_inner(&self, s: &VerifiedSession, args: &BTreeMap<String, JsonValue>, v: &str) -> Result<ServiceReply, ServiceReply> {
        let cid = match optional_opt_str_arg(args, "cohort_id") { Ok(Some(x)) if !x.trim().is_empty() => x, _ => return Err(self.w_usage(s, "CELL-SCR", v, "MissingCohortId", "cos_cohort requires non-blank `cohort_id`.")) };
        let (aid, fil_seq, cut, _) = self.resolve_witness_cut(s, "CELL-SCR", v, args)?;
        let st = self.replay_witness_store(s, v, Some(fil_seq))?;
        let pc = st.cos_cohort(&cid).map_err(|e| self.w_err(s, "CELL-SCR", v, e, false))?;
        let (viewer, usage, policy) = self.resolve_cut_and_view(&st, s, "CELL-SCR", v, args, "internal-cos-cohort", false, &cut)?;
        let vctx = ViewContext { viewer: &viewer, policy, usage: &usage };
        let (mut decl_rows, mut inputs) = (Vec::with_capacity(pc.rows.len()), Vec::with_capacity(pc.rows.len()));
        for row in &pc.rows {
            let rec = st.p700_rules(&row.rules_ref).map_err(|e| self.w_err(s, "CELL-SCR", v, e, false))?;
            let rules = self.build_p700_rules(s, "CELL-SCR", v, rec, &cut)?;
            let hist = st.build_filing_history(rec.scope.clone(), &rec.scope_tag).map_err(|e| self.w_err(s, "CELL-SCR", v, e, false))?;
            let mut sels = Vec::new();
            for b in &rec.bindings {
                if let Some(sel) = self.proj_filing_opt(s, "CELL-SCR", v, &hist, b.cell.clone(), b.extraction.clone(), &rec.vintage_policy, &cut, b.read_mode, b.require_fact.clone(), &vctx)? { sels.push(sel); }
            }
            decl_rows.push(CohortRowDeclaration { id: row.id.clone(), rules, source_snapshots: row.source_snapshots.clone() });
            inputs.push((row.id.clone(), sels));
        }
        let decl = CohortDeclaration::from_admitted(CohortSpec {
            candidate_revision: pc.candidate_revision.clone(), cohort_registry_sha256: pc.cohort_registry_sha256,
            rows: decl_rows, admission: pc.admission.clone(), sender: pc.sender.clone(),
        }).map_err(|e| self.w_code(s, "CELL-SCR", v, e.refusal_code(), "InvalidCosCohort", e))?;
        let rep = self.unwrap_proj(s, "CELL-SCR", v, decl.evaluate(&inputs, &vctx).map_err(|e| self.w_err(s, "CELL-SCR", v, e.into(), false))?, CohortError::refusal_code)?;
        let view = self.unwrap_proj(s, "CELL-SCR", v, rep.project(&vctx).map_err(|e| self.w_err(s, "CELL-SCR", v, e.into(), false))?, CohortError::refusal_code)?;
        let thr = |t: CohortThreshold| match t { CohortThreshold::NoCompleteRows => "no_complete_rows", CohortThreshold::BelowTarget => "below_target", CohortThreshold::MeetsTarget => "meets_target" };
        let rows_j: Vec<JsonValue> = view.rows.iter().map(|r| {
            let resp = match &r.respondent { fpline_claim::FilingRespondent::Cid(c) => c.as_str().to_owned(), fpline_claim::FilingRespondent::Opid(o) => format!("OPID:{o}") };
            let mut m = BTreeMap::from([("id".into(), JsonValue::string(r.id.as_str())), ("respondent".into(), JsonValue::string(resp)), ("calendar_year".into(), JsonValue::Number(r.calendar_year.to_string()))]);
            match &r.outcome {
                CohortRowOutcome::Complete(cv) => { m.insert("outcome".into(), JsonValue::string("complete")); m.insert("computed_total_cents".into(), JsonValue::string(cv.computed_total().minor().to_string())); m.insert("filed_line9_cents".into(), JsonValue::string(cv.filed_total().minor().to_string())); m.insert("residual_cents".into(), JsonValue::string(cv.residual().minor().to_string())); }
                CohortRowOutcome::Incomplete(err) => { m.insert("outcome".into(), JsonValue::string("incomplete")); m.insert("error".into(), JsonValue::string(err.to_string())); if let Some(rc) = err.refusal_code() { m.insert("refusal_code".into(), JsonValue::unsigned(u64::from(rc))); } }
            }
            JsonValue::Object(m)
        }).collect();
        let inc_ids: Vec<JsonValue> = view.incomplete_row_ids().into_iter().map(|i| JsonValue::string(i.as_str())).collect();
        let data = BTreeMap::from([
            ("recipe".into(), JsonValue::string("cos_cohort")), ("engine".into(), JsonValue::string("fpline-cos::cohort::CohortDeclaration::evaluate")),
            ("cohort_id".into(), JsonValue::string(&cid)), ("status".into(), JsonValue::string(view.status().as_str())),
            ("declaration_fingerprint".into(), JsonValue::string(view.declaration_fingerprint.to_hex())), ("fingerprint".into(), JsonValue::string(view.fingerprint.to_hex())),
            ("total".into(), JsonValue::unsigned(view.total as u64)), ("complete".into(), JsonValue::unsigned(view.complete as u64)),
            ("incomplete".into(), JsonValue::unsigned(view.incomplete as u64)), ("within_one_dollar".into(), JsonValue::unsigned(view.within_one_dollar as u64)),
            ("exceptions".into(), JsonValue::unsigned(view.exceptions as u64)), ("threshold".into(), JsonValue::string(thr(view.threshold))),
            ("declared_population_threshold".into(), JsonValue::string(thr(view.declared_population_threshold()))),
            ("omission_flips_threshold".into(), JsonValue::Bool(view.omission_flips_threshold())),
            ("incomplete_row_ids".into(), JsonValue::Array(inc_ids)), ("rows".into(), JsonValue::Array(rows_j)),
        ]);
        Ok(self.reply_ok(v, Some(aid), data, format!("cos_cohort {cid}: {}/{} complete, within_$1={}", view.complete, view.total, view.within_one_dollar)))
    }

    pub(crate) fn run_admitted_pct_source(&self, s: &VerifiedSession, args: &BTreeMap<String, JsonValue>, v: &str, require_complete: bool) -> ServiceReply {
        self.run_admitted_pct_source_inner(s, args, v, require_complete).unwrap_or_else(|r| r)
    }
    fn run_admitted_pct_source_inner(&self, s: &VerifiedSession, args: &BTreeMap<String, JsonValue>, v: &str, require_complete: bool) -> Result<ServiceReply, ServiceReply> {
        let mid = match optional_opt_str_arg(args, "mapping_id") { Ok(Some(x)) if !x.trim().is_empty() => x, _ => return Err(self.w_usage(s, "CELL-SCR", v, "InvalidMappingId", "mapping_id must be non-blank.")) };
        let (aid, fil_seq, cut, _) = self.resolve_witness_cut(s, "CELL-SCR", v, args)?;
        let st = self.replay_witness_store(s, v, Some(fil_seq))?;
        let pm = st.pct_source_mapping(&mid).map_err(|e| self.w_err(s, "CELL-SCR", v, e, false))?;
        let (viewer, usage, policy) = self.resolve_cut_and_view(&st, s, "CELL-SCR", v, args, "internal-pct", false, &cut)?;
        let vctx = ViewContext { viewer: &viewer, policy, usage: &usage };
        let hist = st.build_filing_history(pm.scope.clone(), &pm.scope_tag).map_err(|e| self.w_err(s, "CELL-SCR", v, e, false))?;
        let res_rate = |opt: Option<&ParsedPctRateBinding>| -> Result<(Option<LegalIntervalSelection>, Option<PctRateBinding>), ServiceReply> {
            let Some(rb) = opt else { return Ok((None, None)); };
            let sel = self.proj_legal_opt(&st, s, "CELL-SCR", v, &rb.source, &cut, &vctx)?;
            let fp = rb.selection_fingerprint.or_else(|| sel.as_ref().map(LegalIntervalSelection::fingerprint));
            Ok((sel, fp.map(|selection_fingerprint| PctRateBinding { movement: rb.movement.clone(), selection_fingerprint, schedule: rb.schedule.clone(), component: rb.component.clone(), denominator: rb.denominator.clone() })))
        };
        let (prior_sel, prior_bind) = res_rate(pm.prior_rate.as_ref())?;
        let (prop_sel, prop_bind) = res_rate(pm.proposed_rate.as_ref())?;
        let pf = |b: &ParsedFilingBinding| self.proj_filing_opt(s, "CELL-SCR", v, &hist, b.cell.clone(), b.extraction.clone(), &pm.vintage_policy, &cut, b.read_mode, b.require_fact.clone(), &vctx);
        let (earlier_sel, later_sel) = (pf(&pm.earlier_total)?, pf(&pm.later_total)?);
        let to_tot = |b: &ParsedFilingBinding| PctFiledTotalBinding { binding: Page700Binding { line: Page700Line::FiledTotal, cell: b.cell.clone(), extraction: b.extraction.clone() }, source_sha256s: b.source_sha256s.clone() };
        let mapping = PctSourceMapping::from_admitted(PctSourceMappingSpec {
            id: pm.id.clone(), mapping_digest: pm.mapping_digest, scope: pm.scope.clone(), cut: cut.clone(), legal_cut: cut.clone(),
            vintage_policy: pm.vintage_policy.clone(), index_year: pm.index_year, reporting_utc_offset_seconds: pm.reporting_utc_offset_seconds,
            movement: pm.movement.clone(), prior_rate: prior_bind, proposed_rate: prop_bind,
            earlier_total: to_tot(&pm.earlier_total), later_total: to_tot(&pm.later_total), admission: pm.admission.clone(),
        }).map_err(|e| self.w_code(s, "CELL-SCR", v, e.refusal_code(), "InvalidPctMapping", e))?;
        let inputs = PctSourceInputs { prior_filed_rate: prior_sel, proposed_rate: prop_sel, earlier_filed_cos: earlier_sel, later_filed_cos: later_sel };
        let calc = self.unwrap_proj(s, "CELL-SCR", v, pct_source::assess_pct(&mapping, &inputs, &pm.sender, &vctx).map_err(|e| self.w_err(s, "CELL-SCR", v, e.into(), false))?, PctSourceError::refusal_code)?;
        let view = self.unwrap_proj(s, "CELL-SCR", v, calc.project(&vctx).map_err(|e| self.w_err(s, "CELL-SCR", v, e.into(), false))?, PctSourceError::refusal_code)?;
        let rep = view.arithmetic();
        if require_complete && rep.disposition() == PctDisposition::Undecidable {
            let rs: Vec<String> = rep.reasons().iter().map(|r| format!("{r:?}")).collect();
            return Err(self.reply_refusal_for(Some(s), Some("CELL-SCR"), v, 270, "FilingIncomplete", "Admitted PCT screen requires complete operands when require_complete is set.", ExitCode::DomainLaw, rs));
        }
        let disp = match rep.disposition() { PctDisposition::BelowThreshold => "below_threshold", PctDisposition::AboveThreshold => "above_threshold", PctDisposition::Undecidable => "undecidable" };
        let mut data = BTreeMap::from([
            ("recipe".into(), JsonValue::string("pct")), ("engine".into(), JsonValue::string("fpline-regscreen::pct_source::assess_pct")),
            ("mapping_id".into(), JsonValue::string(&mid)), ("status".into(), JsonValue::string(view.status())), ("disposition".into(), JsonValue::string(disp)),
            ("threshold_pp".into(), JsonValue::unsigned(fpline_regscreen::pct::THRESHOLD_PERCENTAGE_POINTS as u64)),
            ("reasons".into(), JsonValue::Array(rep.reasons().iter().map(|r| JsonValue::string(format!("{r:?}"))).collect())),
            ("unavailable".into(), JsonValue::Array(view.unavailable().iter().map(|u| JsonValue::Object(BTreeMap::from([("role".into(), JsonValue::string(format!("{:?}", u.role))), ("reason".into(), JsonValue::string(format!("{:?}", u.reason)))]))).collect())),
            ("mapping_fingerprint".into(), JsonValue::string(mapping.fingerprint().to_hex())), ("fingerprint".into(), JsonValue::string(view.fingerprint().to_hex())),
            ("function_digest".into(), JsonValue::string(fpline_regscreen::pct::function_digest().to_hex())),
        ]);
        if let Some(rc) = rep.rate_change_percent() { data.insert("rate_change_pct_exact".into(), JsonValue::string(format!("{}/{}", rc.numerator(), rc.denominator()))); }
        if let Some(cc) = rep.cos_change_percent() { data.insert("cos_change_pct_exact".into(), JsonValue::string(format!("{}/{}", cc.numerator(), cc.denominator()))); }
        if let Some(gap) = rep.gap_percentage_points() { data.insert("gap_pp_exact".into(), JsonValue::string(format!("{}/{}", gap.numerator(), gap.denominator()))); }
        Ok(self.reply_ok(v, Some(aid), data, format!("admitted pct_source {mid}: disposition={disp}")))
    }

    pub(crate) fn run_admitted_ror_interval(&self, s: &VerifiedSession, args: &BTreeMap<String, JsonValue>, v: &str) -> ServiceReply {
        self.run_admitted_ror_interval_inner(s, args, v).unwrap_or_else(|r| r)
    }
    fn run_admitted_ror_interval_inner(&self, s: &VerifiedSession, args: &BTreeMap<String, JsonValue>, v: &str) -> Result<ServiceReply, ServiceReply> {
        let metric = optional_str_arg(args, "metric", "return_on_rate_base")
            .map_err(|m| self.w_usage(s, "CELL-SCR", v, "InvalidMetric", m))?;
        if metric != "return_on_rate_base" {
            return Err(self.reply_refusal_for(
                Some(s),
                Some("CELL-SCR"),
                v,
                103,
                "MetricBasisMismatch",
                "FPLINE-REF-103: ror_interval computes total-capital return_on_rate_base only, never earned_equity_return.",
                ExitCode::DomainLaw,
                vec![],
            ));
        }
        let mid = match optional_opt_str_arg(args, "mapping_id") { Ok(Some(x)) if !x.trim().is_empty() => x, _ => return Err(self.w_usage(s, "CELL-SCR", v, "InvalidMappingId", "mapping_id must be non-blank.")) };
        let rank_req = optional_bool_arg(args, "rank", false).map_err(|m| self.w_usage(s, "CELL-SCR", v, "InvalidRankRequest", m))?;
        let (aid, fil_seq, cut, _) = self.resolve_witness_cut(s, "CELL-SCR", v, args)?;
        let st = self.replay_witness_store(s, v, Some(fil_seq))?;
        let pm = st.ror_population(&mid).map_err(|e| self.w_err(s, "CELL-SCR", v, e, false))?;
        let (viewer, usage, policy) = self.resolve_cut_and_view(&st, s, "CELL-SCR", v, args, "internal-ror", false, &cut)?;
        let vctx = ViewContext { viewer: &viewer, policy, usage: &usage };
        let hist = st.build_filing_history(pm.scope.clone(), &pm.scope_tag).map_err(|e| self.w_err(s, "CELL-SCR", v, e, false))?;
        let parse_term = |t: &str| -> Result<ReturnTerm, ServiceReply> {
            match t {
                "operating_income" => Ok(ReturnTerm::OperatingIncome), "income_tax_allowance" => Ok(ReturnTerm::IncomeTaxAllowance),
                "net_utility_plant" => Ok(ReturnTerm::NetUtilityPlant), "adit" => Ok(ReturnTerm::AdIt),
                "working_capital" => Ok(ReturnTerm::WorkingCapital), "regulatory_assets" => Ok(ReturnTerm::RegulatoryAssets),
                "regulatory_liabilities" => Ok(ReturnTerm::RegulatoryLiabilities), "cwip" => Ok(ReturnTerm::Cwip),
                _ => t.strip_prefix("worksheet:").and_then(|x| ScopeId::parse(x).ok()).map(ReturnTerm::WorksheetAdjustment)
                    .ok_or_else(|| self.w_usage(s, "CELL-SCR", v, "InvalidRorTerm", format!("unknown ror term `{t}`"))),
            }
        };
        let mut cards = Vec::with_capacity(pm.cards.len());
        for c in &pm.cards {
            let construction = match c.construction.as_str() { "C1" => Construction::C1, "C2" => Construction::C2, "C3" => Construction::C3, "C4" => Construction::C4, "C5" => Construction::C5, _ => return Err(self.w_usage(s, "CELL-SCR", v, "InvalidRorCard", "bad construction")) };
            let metric = match c.metric.as_str() {
                "return_on_rate_base" => ReturnMetric::ReturnOnRateBase,
                "earned_equity_return" => ReturnMetric::EarnedEquityReturn,
                _ => return Err(self.w_usage(s, "CELL-SCR", v, "InvalidRorCard", "bad metric")),
            };
            let base_timing = match c.base_timing.as_str() {
                "ending" => BaseTiming::Ending,
                "mean_opening_closing" => BaseTiming::MeanOpeningClosing,
                _ => return Err(self.w_usage(s, "CELL-SCR", v, "InvalidRorCard", "bad base_timing")),
            };
            let tax_regime = match c.tax_regime.as_str() {
                "corporate" => TaxAllowanceRegime::Corporate,
                "pass_through_no_allowance" => TaxAllowanceRegime::PassThroughNoAllowance,
                "pass_through_with_addendum" => TaxAllowanceRegime::PassThroughWithAddendum,
                _ => return Err(self.w_usage(s, "CELL-SCR", v, "InvalidRorCard", "bad tax_regime")),
            };
            let mut rate_base = BTreeMap::new();
            for (tk, w) in &c.rate_base { rate_base.insert(parse_term(tk)?, *w); }
            let mut operating_income = BTreeMap::new();
            for (tk, w) in &c.operating_income { operating_income.insert(parse_term(tk)?, *w); }
            cards.push(ConstructionCard { construction, method: c.method.clone(), metric, base_timing, tax_regime, noi_definition: c.noi_definition.clone(), capital_structure_basis: c.capital_structure_basis.clone(), debt_cost_basis: c.debt_cost_basis.clone(), effective: c.effective, rate_base, operating_income, worksheet_501g: c.worksheet_501g.clone(), source_sha256: c.source_sha256, admission: c.admission.clone() });
        }
        let (mut members, mut inputs) = (Vec::with_capacity(pm.members.len()), Vec::with_capacity(pm.members.len()));
        for mem in &pm.members {
            let (mut cells, mut sels) = (Vec::with_capacity(mem.cells.len()), BTreeMap::new());
            for cb in &mem.cells {
                let position = match cb.position.as_str() {
                    "annual" => CellPosition::Annual,
                    "opening" => CellPosition::Opening,
                    "closing" => CellPosition::Closing,
                    _ => return Err(self.w_usage(s, "CELL-SCR", v, "InvalidRorCell", "bad cell position")),
                };
                cells.push(ReturnCellBinding { id: cb.id.clone(), term: parse_term(&cb.term)?, position, part_201_account: cb.part_201_account.clone(), cell: cb.cell.clone(), extraction: cb.extraction.clone(), source_sha256s: cb.source_sha256s.clone(), concept_receipt: cb.concept_receipt.as_ref().map(|r| ConceptReceipt { concept_contract: r.concept_contract, binding_digest: r.binding_digest, independent_check_sha256: r.independent_check_sha256 }) });
                if let Some(sel) = self.proj_filing_opt(s, "CELL-SCR", v, &hist, cb.cell.clone(), cb.extraction.clone(), &pm.vintage_policy, &cut, cb.read_mode, cb.require_fact.clone(), &vctx)? { sels.insert(cb.id.clone(), sel); }
            }
            members.push(ReturnMemberSpec { respondent: mem.respondent.clone(), cells });
            inputs.push(ReturnMemberInputs { respondent: mem.respondent.clone(), selections: sels });
        }
        let mapping = ReturnPopulationMapping::from_admitted(ReturnPopulationSpec { id: pm.id.clone(), recipe_digest: pm.recipe_digest, scope: pm.scope.clone(), cut: cut.clone(), vintage_policy: pm.vintage_policy.clone(), calendar_year: pm.calendar_year, reporting_utc_offset_seconds: pm.reporting_utc_offset_seconds, cards, members, admission: pm.admission.clone() }).map_err(|e| self.w_code(s, "CELL-SCR", v, e.refusal_code(), "InvalidRorMapping", e))?;
        let calc = self.unwrap_proj(s, "CELL-SCR", v, ror_interval::screen(&mapping, &inputs, &pm.sender, &vctx).map_err(|e| self.w_err(s, "CELL-SCR", v, e.into(), false))?, ReturnError::refusal_code)?;
        let view = self.unwrap_proj(s, "CELL-SCR", v, calc.project(&vctx).map_err(|e| self.w_err(s, "CELL-SCR", v, e.into(), false))?, ReturnError::refusal_code)?;
        let rat_s = |r: fpline_units::Rational| JsonValue::string(format!("{}/{}", r.numerator(), r.denominator()));
        let medians_j: BTreeMap<String, JsonValue> = view.medians.iter().map(|(k, m)| (format!("{k:?}"), JsonValue::Object(BTreeMap::from([("value_exact".into(), rat_s(m.value)), ("population".into(), JsonValue::unsigned(m.population as u64))])))).collect();
        let rows_j: Vec<JsonValue> = view.rows.iter().map(|row| {
            let cons: BTreeMap<String, JsonValue> = row.constructions.iter().map(|(k, res)| (format!("{k:?}"), match res {
                Ok(c) => JsonValue::Object(BTreeMap::from([("rate_base_exact".into(), rat_s(c.rate_base_usd_minor)), ("operating_income_exact".into(), rat_s(c.operating_income_usd_minor)), ("return_exact".into(), rat_s(c.return_fraction)), ("card_digest".into(), JsonValue::string(c.card_digest.to_hex()))])),
                Err(u) => { let mut m = BTreeMap::from([("unavailable".into(), JsonValue::string(format!("{u:?}")))]); if let Some(rc) = u.refusal_code() { m.insert("refusal_code".into(), JsonValue::unsigned(u64::from(rc))); } JsonValue::Object(m) }
            })).collect();
            let rank_j = match &row.rank {
                Ok(rm) => JsonValue::Object(rm.iter().map(|(k, r)| (format!("{k:?}"), JsonValue::Object(BTreeMap::from([("best_position".into(), JsonValue::unsigned(r.best_position as u64)), ("worst_position".into(), JsonValue::unsigned(r.worst_position as u64)), ("population".into(), JsonValue::unsigned(r.population as u64)), ("best_decile".into(), JsonValue::unsigned(u64::from(r.best_decile))), ("worst_decile".into(), JsonValue::unsigned(u64::from(r.worst_decile)))])))).collect()),
                Err(rr) => JsonValue::Object(BTreeMap::from([("refused".into(), JsonValue::string(format!("{rr:?}"))), ("refusal_code".into(), JsonValue::unsigned(u64::from(rr.refusal_code())))])),
            };
            let iv_j = row.interval.map_or(JsonValue::Null, |iv| JsonValue::Object(BTreeMap::from([("lower_exact".into(), rat_s(iv.lower)), ("upper_exact".into(), rat_s(iv.upper))])));
            let resp = match &row.respondent { fpline_claim::FilingRespondent::Cid(c) => c.as_str().to_owned(), fpline_claim::FilingRespondent::Opid(o) => format!("OPID:{o}") };
            JsonValue::Object(BTreeMap::from([("respondent".into(), JsonValue::string(resp)), ("eligibility".into(), JsonValue::string(format!("{:?}", row.eligibility))), ("interval".into(), iv_j), ("constructions".into(), JsonValue::Object(cons)), ("rank".into(), rank_j)]))
        }).collect();
        let data = BTreeMap::from([
            ("recipe".into(), JsonValue::string("ror_interval")), ("engine".into(), JsonValue::string("fpline-regscreen::ror_interval::screen")),
            ("mapping_id".into(), JsonValue::string(&mid)), ("metric".into(), JsonValue::string("return_on_rate_base")), ("label".into(), JsonValue::string(view.label())),
            ("status".into(), JsonValue::string(view.status())), ("declared_population".into(), JsonValue::unsigned(view.declared_population as u64)),
            ("eligible_population".into(), JsonValue::unsigned(view.eligible_population as u64)), ("excluded_population".into(), JsonValue::unsigned(view.excluded_population as u64)),
            ("unavailable_population".into(), JsonValue::unsigned(view.unavailable_population as u64)), ("medians".into(), JsonValue::Object(medians_j)),
            ("rows".into(), JsonValue::Array(rows_j)), ("mapping_fingerprint".into(), JsonValue::string(mapping.fingerprint().to_hex())), ("fingerprint".into(), JsonValue::string(view.fingerprint.to_hex())),
        ]);
        if rank_req && (view.eligible_population == 0 || view.rows.iter().any(|r| r.eligibility == ReturnEligibility::Eligible && r.rank.is_err())) {
            let reply = self.reply_refusal_for(Some(s), Some("CELL-SCR"), v, 271, "RankRefused", "Admitted BD-085 population rank refused for one or more eligible rows (incomplete population or interval spans median).", ExitCode::DomainLaw, vec![]);
            return Ok(Self::screen_refusal_with_data(v, reply, data));
        }
        Ok(self.reply_ok(v, Some(aid), data, format!("admitted ror_interval {mid}: eligible={}/{}", view.eligible_population, view.declared_population)))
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
        if matches!(s.world, fpline_core::WorldId::Sim { .. }) {
            return Err(self.reply_refusal_for(Some(s), Some("CELL-DEC"), v, 305, "WorldMismatch", "stamp.draft.prepare is forbidden in Gym/Sim worlds (modes S/L only).", ExitCode::Authorization, vec![]));
        }
        let (_ck, scoped_key, req_digest) = self.begin_keyed_write(s, Some("CELL-DEC"), v, "stamp", "draft_id", args, idem_key)?;
        let Some(wording_lint) = self.wording.as_ref() else { return Err(self.reply_refusal_for(Some(s), Some("CELL-DEC"), v, 542, "WordingLintUnavailable", "Wording lint registry is not loaded on this node.", ExitCode::Degraded, vec![])); };
        let rules_id = match optional_opt_str_arg(args, "rules_id") { Ok(Some(x)) if !x.trim().is_empty() => x, _ => return Err(self.w_usage(s, "CELL-DEC", v, "MissingRulesId", "stamp.draft.prepare requires `rules_id`.")) };
        let audience = match optional_str_arg(args, "audience", "internal") { Ok("internal") => Audience::Internal, Ok("public") => Audience::Public, _ => return Err(self.w_usage(s, "CELL-DEC", v, "InvalidAudience", "audience must be `internal` or `public`.")) };
        let (_aid, fil_seq, cut, gate_seq) = self.resolve_witness_cut(s, "CELL-DEC", v, args)?;
        let st = self.replay_witness_store(s, v, Some(fil_seq))?;
        let rec = st.p700_rules(&rules_id).map_err(|e| self.w_err(s, "CELL-DEC", v, e, false))?;
        let fspec = to_filing_spec(&rec.filing_spec);
        let cmap_src = optional_opt_str_arg(args, "concept_map_toml").map_err(|m| self.w_usage(s, "CELL-DEC", v, "InvalidArg", m))?;
        let concept_map = ConceptMap::load(cmap_src.as_deref().unwrap_or_else(|| embedded_concept_map(fspec.concept_map_sha256)), fspec.concept_map_sha256).map_err(|e| self.w_code(s, "CELL-DEC", v, e.refusal_code(), "ConceptMapError", e))?;
        let rules = self.build_p700_rules(s, "CELL-DEC", v, rec, &cut)?;
        let is_pub = audience == Audience::Public;
        let (viewer, usage, policy) = self.resolve_cut_and_view(&st, s, "CELL-DEC", v, args, if is_pub { "public-stamp" } else { "internal-stamp" }, is_pub, &cut)?;
        let vctx = ViewContext { viewer: &viewer, policy, usage: &usage };
        let hist = st.build_filing_history(rec.scope.clone(), &rec.scope_tag).map_err(|e| self.w_err(s, "CELL-DEC", v, e, false))?;
        let mut selections = Vec::new();
        for b in &rec.bindings {
            if let Some(sel) = self.proj_filing_opt(s, "CELL-DEC", v, &hist, b.cell.clone(), b.extraction.clone(), &rec.vintage_policy, &cut, b.read_mode, b.require_fact.clone(), &vctx)? { selections.push(sel); }
        }
        let extra = CrossScheduleInputs {
            line10_revenue: parse_opt_i128_arg(args, "line10_revenue_cents").map_err(|m| self.w_usage(s, "CELL-DEC", v, "InvalidArg", m))?.map(|c| Money::new(Ccy::Usd, c)),
            line11_barrels: parse_opt_i128_arg(args, "line11_barrels").map_err(|m| self.w_usage(s, "CELL-DEC", v, "InvalidArg", m))?,
            line12_barrel_miles: parse_opt_i128_arg(args, "line12_barrel_miles").map_err(|m| self.w_usage(s, "CELL-DEC", v, "InvalidArg", m))?,
            pages_600_barrels: parse_opt_i128_arg(args, "pages_600_barrels").map_err(|m| self.w_usage(s, "CELL-DEC", v, "InvalidArg", m))?,
            pages_601_barrel_miles: parse_opt_i128_arg(args, "pages_601_barrel_miles").map_err(|m| self.w_usage(s, "CELL-DEC", v, "InvalidArg", m))?,
            cer_annual_barrels: parse_opt_i128_arg(args, "cer_annual_barrels").map_err(|m| self.w_usage(s, "CELL-DEC", v, "InvalidArg", m))?,
            pct: parse_opt_pct(args).map_err(|m| self.w_usage(s, "CELL-DEC", v, "InvalidArg", m))?,
            ceiling: parse_opt_ceiling(args).map_err(|m| self.w_usage(s, "CELL-DEC", v, "InvalidArg", m))?,
            plug_overrides: parse_usd_map(args, "plug_overrides").map_err(|m| self.w_usage(s, "CELL-DEC", v, "InvalidArg", m))?,
            expected_concepts: parse_str_map(args, "expected_concepts").map_err(|m| self.w_usage(s, "CELL-DEC", v, "InvalidArg", m))?,
            expected_amounts: parse_usd_map(args, "expected_amounts").map_err(|m| self.w_usage(s, "CELL-DEC", v, "InvalidArg", m))?,
            pipeline_label: optional_opt_str_arg(args, "pipeline_label").map_err(|m| self.w_usage(s, "CELL-DEC", v, "InvalidArg", m))?,
            record_identity_mismatch_as_edit_failure: optional_bool_arg(args, "record_identity_mismatch_as_edit_failure", false).map_err(|m| self.w_usage(s, "CELL-DEC", v, "InvalidArg", m))?,
            non_gaap_labels: parse_str_arr(args, "non_gaap_labels").map_err(|m| self.w_usage(s, "CELL-DEC", v, "InvalidArg", m))?,
            requested_flag_assertions: parse_str_arr(args, "requested_flag_assertions").map_err(|m| self.w_usage(s, "CELL-DEC", v, "InvalidArg", m))?,
            notes: parse_str_arr(args, "notes").map_err(|m| self.w_usage(s, "CELL-DEC", v, "InvalidArg", m))?.into_iter().map(TextSegment::Authored).collect(),
        };
        let req = fpline_stamp::RenderRequest { spec: Some(&fspec), concept_map: &concept_map, rules: &rules, selections: &selections, sender: &rec.sender, view_context: &vctx, audience, assurance: self.derive_stamp_assurance(gate_seq), wording_lint, extra };
        let draft = render_form6_p700(&req).map_err(|e| self.w_code(s, "CELL-DEC", v, e.refusal_code(), "StampRefused", e))?;
        let draft_hex = draft.draft_digest.to_hex();
        let draft_id = draft.id.clone();
        let canon_bytes = draft.canonical_bytes();
        let canon_dig = hash(&canon_bytes).to_hex();
        let (bytes_cas, _) = self.cas.put_bytes(&canon_bytes).map_err(|e| self.reply_refusal_for(Some(s), Some("CELL-DEC"), v, 542, "CasWriteFailed", &e.to_string(), ExitCode::Degraded, vec![]))?;
        let flags = JsonValue::Object(draft.flags.entries().into_iter().map(|(k, _)| (k.to_owned(), JsonValue::Bool(false))).collect());
        let om = |m: Option<Money>| m.map_or(JsonValue::Null, |x| JsonValue::string(x.minor().to_string()));
        let pure = BTreeMap::from([
            ("engine".into(), JsonValue::string("fpline-stamp::render_form6_p700")), ("draft_id".into(), JsonValue::string(&draft_id)),
            ("draft_digest".into(), JsonValue::string(&draft_hex)), ("canonical_bytes_digest".into(), JsonValue::string(&canon_dig)),
            ("draft_bytes_cas_root".into(), JsonValue::string(bytes_cas.root.to_hex())),
            ("filing_spec_id".into(), JsonValue::string(&draft.filing_spec_id)), ("form".into(), JsonValue::string(&draft.form)),
            ("form_year".into(), JsonValue::Number(draft.form_year.to_string())), ("respondent_cid".into(), JsonValue::string(&draft.respondent_cid)),
            ("watermark".into(), JsonValue::string(&draft.watermark)), ("assurance_disposition".into(), JsonValue::string(draft.assurance.disposition.as_str())),
            ("computed_total_cos_minor".into(), om(draft.computed_total_cos)), ("filed_total_cos_minor".into(), om(draft.filed_total_cos)),
            ("cos_residual_minor".into(), om(draft.cos_residual)), ("gap_count".into(), JsonValue::unsigned(draft.gaps.len() as u64)),
            ("diff_count".into(), JsonValue::unsigned(draft.diffs.len() as u64)), ("edit_check_count".into(), JsonValue::unsigned(draft.edit_checks.len() as u64)),
            ("flags".into(), flags),
        ]);
        let mut cas_obj = pure.clone();
        let pages_j: Vec<JsonValue> = draft.pages.iter().map(|p| JsonValue::Object(BTreeMap::from([
            ("page_number".into(), JsonValue::unsigned(u64::from(p.page_number))), ("schedule".into(), JsonValue::string(&p.schedule)), ("watermark".into(), JsonValue::string(&p.watermark)),
            ("lines".into(), JsonValue::Array(p.lines.iter().map(|l| JsonValue::Object(BTreeMap::from([
                ("line".into(), JsonValue::string(&l.line)), ("caption".into(), JsonValue::string(&l.caption)), ("concept".into(), JsonValue::string(&l.concept)),
                ("sign".into(), JsonValue::string(&l.sign)), ("scale".into(), JsonValue::unsigned(u64::from(l.scale))), ("unit".into(), JsonValue::string(&l.unit)),
                ("amount_minor".into(), om(l.amount)), ("quantity_scalar".into(), l.quantity_scalar.map_or(JsonValue::Null, |q| JsonValue::string(q.to_string()))),
                ("source_fact_id".into(), l.source_fact_id.as_deref().map_or(JsonValue::Null, JsonValue::string)),
                ("raw_token".into(), l.raw_token.as_deref().map_or(JsonValue::Null, JsonValue::string)), ("locator_desc".into(), JsonValue::string(&l.locator_desc)),
            ]))).collect())),
        ]))).collect();
        cas_obj.extend([
            ("pages".into(), JsonValue::Array(pages_j)),
            ("gaps".into(), JsonValue::Array(draft.gaps.iter().map(|g| JsonValue::Object(BTreeMap::from([("line".into(), JsonValue::string(&g.line)), ("concept".into(), JsonValue::string(&g.concept)), ("reason".into(), JsonValue::string(&g.reason)), ("evidence_needed".into(), JsonValue::string(&g.evidence_needed))]))).collect())),
            ("diffs".into(), JsonValue::Array(draft.diffs.iter().map(|d| JsonValue::Object(BTreeMap::from([("line".into(), JsonValue::string(&d.line)), ("field".into(), JsonValue::string(&d.field)), ("expected".into(), JsonValue::string(&d.expected)), ("observed".into(), JsonValue::string(&d.observed)), ("locator".into(), JsonValue::string(&d.locator))]))).collect())),
            ("edit_checks".into(), JsonValue::Array(draft.edit_checks.iter().map(|c| JsonValue::Object(BTreeMap::from([("id".into(), JsonValue::string(&c.id)), ("rule_source".into(), JsonValue::string(&c.rule_source)), ("outcome".into(), JsonValue::string(format!("{:?}", c.outcome))), ("detail".into(), JsonValue::string(&c.detail))]))).collect())),
        ]);
        let id_c = draft_id.clone();
        let (cas_root, seq, anc) = self.commit_keyed_cell_batch(
            s, v, ContextId::CellDec, "stamp-draft", "stamp.draft", "operator", draft_id.clone(), cas_obj,
            scoped_key, req_digest, draft_id.clone(), move |r, n| format!(r#"{{"draft_id":"{id_c}","seq":{n},"cas_root":"{}"}}"#, r.to_hex()),
            TimeSource::Filing, cut.at().unix_seconds(),
        )?;
        let mut data = pure;
        data.extend([("already_prepared".into(), JsonValue::Bool(false)), ("seq".into(), JsonValue::unsigned(seq)), ("cas_root".into(), JsonValue::string(cas_root.to_hex()))]);
        Ok(self.reply_ok(v, Some(anc), data, format!("prepared Form 6 Page 700 draft {draft_id} ({})", draft.assurance.disposition.as_str())))
    }

    /// A filing too large for a request, left by the operator as `ops/filings/<sha256>.xbrl`.
    fn staged_filing(&self, hex: &str) -> Result<String, &'static str> {
        let source = fpline_claim::SourceSha256::parse_hex(hex).ok().filter(|sha| sha.to_hex() == hex)
            .ok_or("staged_xbrl_sha256 must be a nonzero lowercase 64-digit SHA-256.")?;
        #[cfg(unix)]
        {
            let bytes = crate::filing_config_io::read_staged_filing(&self.data_dir, source)
                .map_err(|_| "Cannot read ops/filings/<sha256>.xbrl: it must be a regular file of the daemon's owner, inside the size limit.")?;
            if fpline_core::hash::sha256_bytes(&bytes) != *source.as_bytes() { return Err("The staged file does not match its SHA-256 name."); }
            String::from_utf8(bytes).map_err(|_| "The staged filing is not UTF-8.")
        }
        #[cfg(not(unix))]
        {
            let _ = source;
            Err("Staged filings need a Unix daemon.")
        }
    }

    pub(crate) fn ingest_xbrl_instance(&mut self, s: &VerifiedSession, args: &BTreeMap<String, JsonValue>, scoped_key: Option<String>, req_digest: String) -> ServiceReply {
        self.ingest_xbrl_inner(s, args, scoped_key, req_digest).unwrap_or_else(|r| r)
    }
    fn ingest_xbrl_inner(&mut self, s: &VerifiedSession, args: &BTreeMap<String, JsonValue>, scoped_key: Option<String>, req_digest: String) -> Result<ServiceReply, ServiceReply> {
        use fpline_filing::extract::{CellStatus, MappedValue};
        use fpline_projection::{DEFAULT_AMOUNT_SCALE, RegisteredScale};
        use fpline_xbrl::sha256::sha256_bytes;
        let v = "filing.ingest";
        let given = |k: &str| args.get(k).filter(|value| !matches!(value, JsonValue::Null));
        let staged;
        let raw_xbrl = match (given("raw_xbrl"), given("staged_xbrl_sha256")) {
            (Some(JsonValue::String(text)), None) => text.as_str(),
            (None, Some(JsonValue::String(hex))) => { staged = self.staged_filing(hex).map_err(|why| self.w_usage(s, "CELL-FIL", v, "InvalidStagedFiling", why))?; staged.as_str() }
            _ => return Err(self.w_usage(s, "CELL-FIL", v, "InvalidXbrl", "xbrl_instance requires either `raw_xbrl` or `staged_xbrl_sha256`.")),
        };
        let opt_sha = |k: &str, def: [u8; 32]| -> Result<[u8; 32], ServiceReply> {
            match optional_opt_str_arg(args, k).map_err(|m| self.w_usage(s, "CELL-FIL", v, "InvalidSha256", m))? {
                None => Ok(def),
                Some(h) => fpline_core::Digest::parse_hex(h.trim()).map(|d| *d.as_bytes()).map_err(|_| self.w_usage(s, "CELL-FIL", v, "InvalidSha256", format!("{k} must be 64 lowercase hex chars."))),
            }
        };
        let exp_sha = opt_sha("expected_sha256", sha256_bytes(raw_xbrl.as_bytes()))?;
        let req_comp = optional_bool_arg(args, "require_complete", false).map_err(|m| self.w_usage(s, "CELL-FIL", v, "InvalidFlag", m))?;
        // A caller who names no map, taxonomy or request is asking for the reviewed schedule of a Form 6 or
        // Form 2, read with FERC's taxonomy.
        let own = ["concept_map_toml", "expected_concept_map_sha256", "taxonomy_package", "request"];
        let inline = if own.iter().any(|k| args.get(*k).is_some_and(|value| !matches!(value, JsonValue::Null))) {
            let Some(cmap_toml) = args.get("concept_map_toml").and_then(JsonValue::as_str) else { return Err(self.w_usage(s, "CELL-FIL", v, "InvalidConceptMap", "xbrl_instance requires `concept_map_toml` string.")); };
            let cmap_sha = opt_sha("expected_concept_map_sha256", sha256_bytes(cmap_toml.as_bytes()))?;
            let Some(tp @ JsonValue::Object(_)) = args.get("taxonomy_package") else { return Err(self.w_usage(s, "CELL-FIL", v, "InvalidTaxonomyPackage", "xbrl_instance requires `taxonomy_package` JSON object.")); };
            let Some(rq @ JsonValue::Object(_)) = args.get("request") else { return Err(self.w_usage(s, "CELL-FIL", v, "InvalidExtractionRequest", "xbrl_instance requires `request` JSON object.")); };
            Some((cmap_toml, cmap_sha, tp, rq))
        } else { None };
        let mut year_before = None;
        let dec = if let Some((cmap_toml, cmap_sha, tp, rq)) = inline {
            let tax_b = json::encode(tp).map_err(|e| self.w_usage(s, "CELL-FIL", v, "InvalidTaxonomyPackage", e))?;
            let req_b = json::encode(rq).map_err(|e| self.w_usage(s, "CELL-FIL", v, "InvalidExtractionRequest", e))?;
            fpline_filing::ingest_codec::decode_xbrl_ingest_json(raw_xbrl, cmap_toml, exp_sha, cmap_sha, &tax_b, &req_b, req_comp)
        } else {
            let Some(company) = args.get("company_id").and_then(JsonValue::as_str).filter(|id| !id.trim().is_empty()) else { return Err(self.w_usage(s, "CELL-FIL", v, "InvalidCompanyId", "Reading an annual filing requires `company_id`, the company's FERC identifier, such as C010477.")); };
            let Some(year) = args.get("report_year").and_then(json_u64).and_then(|year| i32::try_from(year).ok()) else { return Err(self.w_usage(s, "CELL-FIL", v, "InvalidReportYear", "Reading an annual filing requires `report_year`.")); };
            fpline_filing::annual::AnnualSchedule::for_filing(raw_xbrl, year).and_then(|schedule| {
                let folder = self.data_dir.join("taxonomies").join(schedule.taxonomy_name());
                let files = files_under(&folder).map_err(|e| fpline_filing::ingest_codec::XbrlIngestError {
                    code: Some(242), title: "TaxonomyNotInstalled", is_usage: false,
                    message: format!("FERC's taxonomy {} is read from {}: {e}", schedule.taxonomy_name(), folder.display()),
                })?;
                let documents = schedule.documents(&files)?;
                let taxonomy = schedule.taxonomy(&documents)?;
                let decoded = schedule.read(&taxonomy, raw_xbrl, exp_sha, company, req_comp)?;
                year_before = schedule.read_year_before(&taxonomy, raw_xbrl, exp_sha, company)?;
                Ok(decoded)
            })
        };
        let dec = dec
            .map_err(|e| if e.is_usage { self.w_usage(s, "CELL-FIL", v, e.title, e.message) } else { self.w_code(s, "CELL-FIL", v, e.code, e.title, e.message) })?;
        let (cmap, batch, form_kind, ryear) = (dec.cmap, dec.batch, dec.form_kind, dec.report_year);
        let eid = dec.entity_identifier.as_str();
        // Pre-validate every projected decimal against ProjectionStore's registered amount scale BEFORE CAS/ledger writes.
        let check_scale = RegisteredScale::new("amount", DEFAULT_AMOUNT_SCALE)
            .map_err(|_| self.reply_refusal(v, 500, "ScaleError", "registered projection scale unavailable.", ExitCode::FoundationIo, vec![]))?;
        // An amount finer than that is stored at that scale when its filer claims no finer accuracy, with the filed text beside it.
        let mut rounded = BTreeMap::new();
        for cell in batch.cells() {
            for ef in cell.facts() {
                if let Ok(MappedValue::Decimal(dec) | MappedValue::DurationHours(dec)) = ef.require_usable()
                    && let Err(e) = check_scale.encode_exact(dec.mantissa, dec.scale)
                {
                    if let Some((at_scale, filed)) = batch.at_stated_accuracy(ef, *dec, DEFAULT_AMOUNT_SCALE) {
                        rounded.insert(ef.fact_index(), (at_scale, filed.to_owned()));
                        continue;
                    }
                    return Err(self.reply_refusal_for(Some(s), Some("CELL-FIL"), v, 101, "ProjectionAdmissionRefused", &format!("extracted fact `{}` exceeds registered amount scale {DEFAULT_AMOUNT_SCALE}: {e}", cell.rule_id()), ExitCode::DomainLaw, vec![]));
                }
            }
        }
        // Optional Survey-to-Plumb atomic witness admission (`fpline-filing::admission::admit_xbrl`, BD-055).
        let adm_bundle = match (args.get("admission_context"), optional_opt_str_arg(args, "legal_fact_ref").map_err(|m| self.w_usage(s, "CELL-FIL", v, "InvalidLegalFactRef", m))?) {
            (None | Some(JsonValue::Null), None) => None,
            (Some(ac @ JsonValue::Object(_)), Some(lf_ref)) if !lf_ref.trim().is_empty() => {
                // The admitted record carries its own taxonomy so that replay needs nothing else, and FERC's does not fit in one.
                let Some((cmap_toml, cmap_sha, tp, rq)) = inline else {
                    return Err(self.w_usage(s, "CELL-FIL", v, "InvalidAdmissionBundle", "`admission_context` requires `concept_map_toml`, `taxonomy_package` and `request` in the same call."));
                };
                let mut bm = BTreeMap::from([
                    ("raw_xbrl".into(), JsonValue::string(raw_xbrl)),
                    ("concept_map_toml".into(), JsonValue::string(cmap_toml)),
                    ("expected_sha256".into(), JsonValue::string(crate::daemon::hex_bytes(&exp_sha))),
                    ("expected_concept_map_sha256".into(), JsonValue::string(crate::daemon::hex_bytes(&cmap_sha))),
                    ("taxonomy_package".into(), tp.clone()), ("request".into(), rq.clone()),
                    ("admission_context".into(), ac.clone()), ("legal_fact_ref".into(), JsonValue::string(&lf_ref)),
                ]);
                for k in ["bases", "confidentiality", "rights", "sender_label", "ordinal", "available_to_decider", "admission_restrictions", "public_proof"] {
                    if let Some(val) = args.get(k) && !matches!(val, JsonValue::Null) { bm.insert(k.into(), val.clone()); }
                }
                let b_bytes = json::encode(&JsonValue::Object(bm)).map_err(|e| self.w_usage(s, "CELL-FIL", v, "InvalidAdmissionBundle", e))?;
                let next_seq_p = self.ledger.head(ContextId::CellFil).seq + 1;
                let mut probe = self.replay_witness_store(s, v, None)?;
                let applied = probe.apply(WitnessEntry { seq: next_seq_p, record_kind: "admitted_xbrl_extraction", subject: "xbrl_adm_probe", cas_digest: hash(&b_bytes), payload_bytes: &b_bytes })
                    .map_err(|e| self.w_err(s, "CELL-FIL", v, e, true))?;
                Some((b_bytes, applied.canonical_id))
            }
            _ => return Err(self.w_usage(s, "CELL-FIL", v, "InvalidAdmissionBundle", "Survey-to-Plumb XBRL admission requires both `admission_context` object and non-blank `legal_fact_ref`.")),
        };
        let (cas_m, _) = self.cas.put_bytes(raw_xbrl.as_bytes()).map_err(|e| self.reply_refusal(v, 542, "CasWriteFailed", &e.to_string(), ExitCode::Degraded, vec![]))?;
        let adm_committed = if let Some((ref b_bytes, ref first_id)) = adm_bundle {
            let (am, _) = self.cas.put_bytes(b_bytes).map_err(|e| self.reply_refusal(v, 542, "CasWriteFailed", &e.to_string(), ExitCode::Degraded, vec![]))?;
            Some((format!("xbrl_adm_{}", &am.root.to_hex()[..16]), am.root, first_id.clone()))
        } else { None };
        let next_seq = self.ledger.head(ContextId::CellFil).seq + 1;
        let sha_hex: String = batch.source_sha256().iter().map(|b| format!("{b:02x}")).collect();
        let sref = format!("xbrl_{}", &cas_m.root.to_hex()[..16]);
        let mut events = Vec::new();
        let mut deltas = Vec::new();
        let mut cells_j = Vec::new();
        let mut fact_ids = Vec::new();
        for cell in batch.cells() {
            let rule = cmap.rules().iter().find(|r| r.id() == cell.rule_id());
            let (sched, line_c, unit_s) = rule.map_or(("xbrl", cell.rule_id(), "UNIT"), |r| (r.address().page.as_str(), r.address().line.as_str(), r.unit().map_or("UNIT", |u| u.unit.as_str())));
            let mut vals_j = Vec::new();
            let unusable = cell.facts().iter().filter_map(|fact| fact.require_usable().err()).map(|e| JsonValue::string(e.detail)).collect();
            for (fi, ef) in cell.facts().iter().enumerate() {
                if let Ok(mv) = ef.require_usable() {
                    let members = rule.map(|r| fpline_filing::annual::typed_members(&batch, r, ef)).unwrap_or_default();
                    let members = (!members.is_empty()).then(|| JsonValue::Object(members.into_iter().map(|(axis, text)| (axis.to_owned(), JsonValue::string(text))).collect()));
                    match mv {
                        MappedValue::Decimal(dec) | MappedValue::DurationHours(dec) => {
                            let (dec, rounded_from) = rounded.get(&ef.fact_index()).map_or((dec, None), |(at_scale, filed)| (at_scale, Some(filed)));
                            let fid = format!("ff_{}", &hash(format!("xbrl:{}:{}:{fi}", cas_m.root.to_hex(), cell.rule_id()).as_bytes()).to_hex()[..16]);
                            let frow = fpline_projection::FilingFactRow { fact_id: fid.clone(), context: "CELL-FIL".into(), seq: next_seq, company_id: eid.to_owned(), form_kind: form_kind.to_owned(), report_year: ryear, schedule: sched.to_owned(), line_code: line_c.to_owned(), account: cell.rule_id().to_owned(), amount_mantissa: dec.mantissa, amount_scale: dec.scale, amount_unit: unit_s.to_owned(), effective_utc_ns: 1_751_328_000_000_000_000, decision_utc_ns: 1_751_328_000_000_000_000, source_cas_digest: *cas_m.root.as_bytes() };
                            let mut fm = crate::stored_filings::fact_record(&frow);
                            if let Some(members) = &members { fm.insert("members".into(), members.clone()); }
                            if let Some(filed) = rounded_from { fm.insert("rounded_from".into(), JsonValue::string(filed)); }
                            let pb = json::encode(&JsonValue::Object(fm)).map_err(|_| self.reply_refusal(v, 500, "EncodeFailed", "cannot encode projected XBRL fact delta.", ExitCode::FoundationIo, vec![]))?;
                            deltas.push(DeltaRecord { kind: "filing.fact".into(), lane: "operator".into(), subject: fid.clone(), cas_root: Some(cas_m.root), refs: Vec::new(), payload: pb });
                            events.push(fpline_projection::ProjectionEvent::UpsertFilingFact(frow));
                            fact_ids.push(fid.clone());
                            let mut value = BTreeMap::from([("fact_id".into(), JsonValue::string(&fid)), ("mantissa".into(), JsonValue::string(dec.mantissa.to_string())), ("scale".into(), JsonValue::unsigned(u64::from(dec.scale)))]);
                            if let Some(members) = members { value.insert("members".into(), members); }
                            if let Some(filed) = rounded_from { value.insert("rounded_from".into(), JsonValue::string(filed)); }
                            vals_j.push(JsonValue::Object(value));
                        }
                        MappedValue::Text(t) => vals_j.push(JsonValue::Object(BTreeMap::from([("text".into(), JsonValue::string(t))]))),
                        MappedValue::DateSupport(ds) => vals_j.push(JsonValue::Object(BTreeMap::from([("date_support".into(), JsonValue::string(format!("{ds:?}")))]))),
                        MappedValue::Nil => vals_j.push(JsonValue::string("nil")),
                        MappedValue::Blank => vals_j.push(JsonValue::string("blank")),
                    }
                }
            }
            let st_s = match cell.status() { CellStatus::Present => "present", CellStatus::Absent => "absent", CellStatus::NotCollected => "not_collected" };
            cells_j.push(JsonValue::Object(BTreeMap::from([("rule_id".into(), JsonValue::string(cell.rule_id())), ("status".into(), JsonValue::string(st_s)), ("fact_count".into(), JsonValue::unsigned(cell.facts().len() as u64)), ("values".into(), JsonValue::Array(vals_j)), ("unusable".into(), JsonValue::Array(unusable))])));
        }
        // Column (c) of Page 700 says what the year before was. It is stored apart from that year's own filing.
        let mut year_before_j = None;
        if let Some(batch) = &year_before {
            let found = crate::page700_restated::year_before(batch, eid, ryear, next_seq, cas_m.root)
                .map_err(|why| self.reply_refusal(v, 500, "ScaleError", &why, ExitCode::FoundationIo, vec![]))?;
            let mut amounts = Vec::with_capacity(found.amounts.len());
            for (row, rounded_from) in found.amounts {
                let mut record = crate::stored_filings::fact_record(&row);
                if let Some(filed) = rounded_from { record.insert("rounded_from".into(), JsonValue::string(filed)); }
                let record = JsonValue::Object(record);
                let payload = json::encode(&record).map_err(|_| self.reply_refusal(v, 500, "EncodeFailed", "cannot encode projected XBRL fact delta.", ExitCode::FoundationIo, vec![]))?;
                deltas.push(DeltaRecord { kind: "filing.fact".into(), lane: "operator".into(), subject: row.fact_id.clone(), cas_root: Some(cas_m.root), refs: Vec::new(), payload });
                fact_ids.push(row.fact_id.clone());
                events.push(fpline_projection::ProjectionEvent::UpsertFilingFact(row));
                amounts.push(record);
            }
            let unusable = found.unusable.into_iter()
                .map(|(line, why)| JsonValue::Object(BTreeMap::from([("line".into(), JsonValue::string(line)), ("why".into(), JsonValue::string(why))])))
                .collect();
            year_before_j = Some(JsonValue::Object(BTreeMap::from([("amounts".into(), JsonValue::Array(amounts)), ("unusable".into(), JsonValue::Array(unusable))])));
        }
        let mut data = BTreeMap::from([
            ("already_prepared".into(), JsonValue::Bool(false)), ("record_kind".into(), JsonValue::string("xbrl_instance")),
            ("engine".into(), JsonValue::string("fpline-filing::extract::extract_xbrl_with_limits")),
            ("seq".into(), JsonValue::unsigned(next_seq)), ("cas_root".into(), JsonValue::string(cas_m.root.to_hex())),
            ("source_sha256".into(), JsonValue::string(&sha_hex)), ("concept_map_id".into(), JsonValue::string(cmap.id())),
            ("cell_count".into(), JsonValue::unsigned(batch.cells().len() as u64)), ("projected_fact_count".into(), JsonValue::unsigned(fact_ids.len() as u64)),
            ("projected_fact_ids".into(), JsonValue::Array(fact_ids.iter().map(JsonValue::string).collect())),
            ("unmapped_count".into(), JsonValue::unsigned(batch.unmapped().len() as u64)), ("cells".into(), JsonValue::Array(cells_j)),
        ]);
        if let Some(before) = year_before_j { data.insert("year_before".into(), before); }
        if let Some((ref asubj, aroot, ref afid)) = adm_committed {
            let wm = BTreeMap::from([("record_kind".into(), JsonValue::string("admitted_xbrl_extraction")), ("subject".into(), JsonValue::string(asubj)), ("canonical_id".into(), JsonValue::string(afid))]);
            let wb = json::encode(&JsonValue::Object(wm)).map_err(|_| self.reply_refusal(v, 500, "EncodeFailed", "cannot encode admitted_xbrl_extraction delta.", ExitCode::FoundationIo, vec![]))?;
            deltas.push(DeltaRecord { kind: "witness.admitted_xbrl_extraction".into(), lane: "operator".into(), subject: asubj.clone(), cas_root: Some(aroot), refs: Vec::new(), payload: wb });
            data.insert("admitted_witness_subject".into(), JsonValue::string(asubj));
            data.insert("admitted_witness_first_fact_id".into(), JsonValue::string(afid));
            data.insert("admitted_witness_cas_root".into(), JsonValue::string(aroot.to_hex()));
        }
        let out_s = json::encode(&JsonValue::Object(data.clone())).map(|b| String::from_utf8_lossy(&b).into_owned()).unwrap_or_default();
        let mut dm = BTreeMap::from([("source_sha256".into(), JsonValue::string(&sha_hex)), ("concept_map_id".into(), JsonValue::string(cmap.id())), ("projected_fact_count".into(), JsonValue::unsigned(fact_ids.len() as u64))]);
        if let Some(ref key) = scoped_key { insert_idem_fields(&mut dm, key, &req_digest, &s.principal_id, &sref, Some(&out_s)); }
        let mpb = json::encode(&JsonValue::Object(dm)).map_err(|_| self.reply_refusal(v, 500, "EncodeFailed", "cannot encode xbrl_instance metadata delta.", ExitCode::FoundationIo, vec![]))?;
        deltas.insert(0, DeltaRecord { kind: "filing.xbrl".into(), lane: "operator".into(), subject: sref.clone(), cas_root: Some(cas_m.root), refs: Vec::new(), payload: mpb });
        let hum = format!("ingested xbrl_instance ({} cells, {} projected facts, {} unmapped)", batch.cells().len(), fact_ids.len(), batch.unmapped().len());
        Ok(self.commit_decoded_cell_fil(s, deltas, events, scoped_key, req_digest, sref, data, hum))
    }

    pub(crate) fn ingest_dbf_mapped(&mut self, s: &VerifiedSession, args: &BTreeMap<String, JsonValue>, scoped_key: Option<String>, req_digest: String) -> ServiceReply {
        self.ingest_dbf_mapped_inner(s, args, scoped_key, req_digest).unwrap_or_else(|r| r)
    }

    fn ingest_dbf_mapped_inner(&mut self, s: &VerifiedSession, args: &BTreeMap<String, JsonValue>, scoped_key: Option<String>, req_digest: String) -> Result<ServiceReply, ServiceReply> {
        use fpline_filing::dbf::{DbfCellStatus, DbfExtractionLimits, DbfExtractionRequest, extract_dbf, structure_sha256};
        use fpline_filing::ingest_codec::{dbf_form_kind_label, parse_dbf_schedule_map};
        use fpline_projection::{DEFAULT_AMOUNT_SCALE, RegisteredScale};
        use fpline_xbrl::dbf::{DbfLimits, decode_dbf_with_limits};
        use fpline_xbrl::sha256::sha256_bytes;
        let v = "filing.ingest";
        let Some(dh) = args.get("dbf_hex").and_then(JsonValue::as_str) else { return Err(self.w_usage(s, "CELL-FIL", v, "InvalidDbf", "dbf requires dbf_hex string.")); };
        let dbf_bytes = crate::domain_verbs::decode_hex_bytes(dh.trim()).map_err(|_| self.w_usage(s, "CELL-FIL", v, "InvalidDbf", "dbf_hex is not valid hex."))?;
        let fpt_bytes = match optional_opt_str_arg(args, "fpt_hex").map_err(|m| self.w_usage(s, "CELL-FIL", v, "InvalidDbf", m))? {
            None => None,
            Some(fh) => Some(crate::domain_verbs::decode_hex_bytes(fh.trim()).map_err(|_| self.w_usage(s, "CELL-FIL", v, "InvalidDbf", "fpt_hex is not valid hex."))?),
        };
        let map_bytes = match args.get("schedule_map") {
            Some(JsonValue::String(raw)) => raw.as_bytes().to_vec(),
            Some(obj @ JsonValue::Object(_)) => json::encode(obj).map_err(|e| self.w_usage(s, "CELL-FIL", v, "InvalidDbfMapping", e))?,
            _ => return Err(self.w_usage(s, "CELL-FIL", v, "InvalidDbfMapping", "schedule_map must be a JSON object or string.")),
        };
        let exp_sha = match optional_opt_str_arg(args, "expected_sha256").map_err(|m| self.w_usage(s, "CELL-FIL", v, "InvalidDbf", m))? {
            Some(h) => *fpline_core::Digest::parse_hex(h.trim()).map_err(|_| self.w_usage(s, "CELL-FIL", v, "InvalidDbf", "expected_sha256 must be 64 hex chars."))?.as_bytes(),
            None => sha256_bytes(&dbf_bytes),
        };
        if sha256_bytes(&dbf_bytes) != exp_sha {
            return Err(self.w_code(s, "CELL-FIL", v, fpline_filing::dbf::DbfExtractionError::SourceMismatch.refusal_code(), "DbfExtractionRefused", fpline_filing::dbf::DbfExtractionError::SourceMismatch));
        }
        let tbl = decode_dbf_with_limits(&dbf_bytes, fpt_bytes.as_deref(), DbfLimits::default()).map_err(|e| self.w_usage(s, "CELL-FIL", v, "InvalidDbf", format!("fpline-xbrl DBF decode failed: {e}")))?;
        let ssha = structure_sha256(&tbl);
        let parsed = parse_dbf_schedule_map(&map_bytes, ssha).map_err(|e| self.w_code(s, "CELL-FIL", v, e.refusal_code(), "DbfMappingRefused", e))?;
        let req = DbfExtractionRequest { table: parsed.map.spec().table.clone(), respondent: parsed.respondent, report_year: parsed.report_year, source_sha256: exp_sha, memo_sha256: fpt_bytes.as_deref().map(sha256_bytes) };
        let batch = extract_dbf(&dbf_bytes, fpt_bytes.as_deref(), &parsed.map, &req, DbfExtractionLimits::default()).map_err(|e| self.w_code(s, "CELL-FIL", v, e.refusal_code(), "DbfExtractionRefused", e))?;
        if (parsed.require_complete || optional_bool_arg(args, "require_complete", false).map_err(|m| self.w_usage(s, "CELL-FIL", v, "InvalidFlag", m))?)
            && let Err(e) = batch.require_complete() { return Err(self.w_code(s, "CELL-FIL", v, e.refusal_code(), "DbfIncomplete", e)); }
        let check_scale = RegisteredScale::new("amount", DEFAULT_AMOUNT_SCALE).map_err(|_| self.reply_refusal(v, 500, "ScaleError", "registered projection scale unavailable.", ExitCode::FoundationIo, vec![]))?;
        for cell in batch.cells() {
            if let Ok(obs) = cell.require_usable() && let Some(dec) = obs.value() {
                if let Err(e) = check_scale.encode_exact(dec.mantissa, dec.scale) {
                    return Err(self.reply_refusal_for(Some(s), Some("CELL-FIL"), v, 101, "ProjectionAdmissionRefused", &format!("DBF cell `{}` exceeds registered amount scale {DEFAULT_AMOUNT_SCALE}: {e}", cell.rule_id()), ExitCode::DomainLaw, vec![]));
                }
                if u32::try_from(cell.reporting_year()).is_err() {
                    return Err(self.w_usage(s, "CELL-FIL", v, "InvalidReportYear", "DBF cell reporting year out of u32 range."));
                }
            }
        }
        let cid_s = optional_opt_str_arg(args, "company_id").map_err(|m| self.w_usage(s, "CELL-FIL", v, "InvalidCompanyId", m))?.unwrap_or_else(|| format!("RESP-{}", parsed.respondent));
        let (cas_m, _) = self.cas.put_bytes(&dbf_bytes).map_err(|e| self.reply_refusal(v, 542, "CasWriteFailed", &e.to_string(), ExitCode::Degraded, vec![]))?;
        let fpt_stored = if let Some(ref fpt) = fpt_bytes {
            let (fm, _) = self.cas.put_bytes(fpt).map_err(|e| self.reply_refusal(v, 542, "CasWriteFailed", &e.to_string(), ExitCode::Degraded, vec![]))?;
            Some((fm.root, sha256_bytes(fpt).iter().map(|b| format!("{b:02x}")).collect::<String>()))
        } else { None };
        let next_seq = self.ledger.head(ContextId::CellFil).seq + 1;
        let sref = format!("dbf_{}", &cas_m.root.to_hex()[..16]);
        let src_sha: String = exp_sha.iter().map(|b| format!("{b:02x}")).collect();
        let struct_sha: String = ssha.iter().map(|b| format!("{b:02x}")).collect();
        let map_sha: String = parsed.map.sha256().iter().map(|b| format!("{b:02x}")).collect();
        let (mut deltas, mut events, mut cells_j, mut fact_ids) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
        for cell in batch.cells() {
            let rule = parsed.map.rule(cell.rule_id());
            let (fk, pg, lc, un) = rule.map_or(("FORM-6", "dbf", cell.rule_id(), "UNIT"), |r| (dbf_form_kind_label(&r.address.form), r.address.page.as_str(), r.address.line.as_str(), r.unit.unit.as_str()));
            let st_s = match cell.status() { DbfCellStatus::Present => "present", DbfCellStatus::Blank => "blank", DbfCellStatus::Absent => "absent", DbfCellStatus::NotCollected => "not_collected", DbfCellStatus::Conflicted => "conflicted" };
            let mut cm = BTreeMap::from([("rule_id".into(), JsonValue::string(cell.rule_id())), ("reporting_year".into(), JsonValue::Number(cell.reporting_year().to_string())), ("status".into(), JsonValue::string(st_s)), ("observation_count".into(), JsonValue::unsigned(cell.observations().len() as u64))]);
            if let Ok(obs) = cell.require_usable() && let Some(dec) = obs.value() {
                let ryear = u32::try_from(cell.reporting_year()).unwrap_or(2025);
                let fid = format!("ff_{}", &hash(format!("dbf:{}:{}:{}:{}:{}", cas_m.root.to_hex(), parsed.respondent, cid_s, cell.rule_id(), ryear).as_bytes()).to_hex()[..16]);
                let frow = fpline_projection::FilingFactRow { fact_id: fid.clone(), context: "CELL-FIL".into(), seq: next_seq, company_id: cid_s.clone(), form_kind: fk.to_owned(), report_year: ryear, schedule: pg.to_owned(), line_code: lc.to_owned(), account: cell.rule_id().to_owned(), amount_mantissa: dec.mantissa, amount_scale: dec.scale, amount_unit: un.to_owned(), effective_utc_ns: 1_751_328_000_000_000_000, decision_utc_ns: 1_751_328_000_000_000_000, source_cas_digest: *cas_m.root.as_bytes() };
                let fm = BTreeMap::from([("fact_id".into(), JsonValue::string(&fid)), ("company_id".into(), JsonValue::string(&cid_s)), ("form_kind".into(), JsonValue::string(fk)), ("report_year".into(), JsonValue::unsigned(u64::from(ryear))), ("schedule".into(), JsonValue::string(pg)), ("line_code".into(), JsonValue::string(lc)), ("account".into(), JsonValue::string(cell.rule_id())), ("amount_mantissa".into(), JsonValue::string(dec.mantissa.to_string())), ("amount_scale".into(), JsonValue::unsigned(u64::from(dec.scale))), ("amount_unit".into(), JsonValue::string(un))]);
                let pb = json::encode(&JsonValue::Object(fm)).map_err(|_| self.reply_refusal(v, 500, "EncodeFailed", "cannot encode projected DBF fact delta.", ExitCode::FoundationIo, vec![]))?;
                deltas.push(DeltaRecord { kind: "filing.fact".into(), lane: "operator".into(), subject: fid.clone(), cas_root: Some(cas_m.root), refs: Vec::new(), payload: pb });
                events.push(fpline_projection::ProjectionEvent::UpsertFilingFact(frow));
                fact_ids.push(fid.clone());
                cm.insert("fact_id".into(), JsonValue::string(&fid));
                cm.insert("mantissa".into(), JsonValue::string(dec.mantissa.to_string()));
                cm.insert("scale".into(), JsonValue::unsigned(u64::from(dec.scale)));
                cm.insert("record_index".into(), JsonValue::unsigned(obs.record_index() as u64));
            }
            cells_j.push(JsonValue::Object(cm));
        }
        let mut data = BTreeMap::from([
            ("already_prepared".into(), JsonValue::Bool(false)), ("record_kind".into(), JsonValue::string("dbf")),
            ("engine".into(), JsonValue::string("fpline-filing::dbf::extract_dbf")),
            ("seq".into(), JsonValue::unsigned(next_seq)), ("cas_root".into(), JsonValue::string(cas_m.root.to_hex())),
            ("source_sha256".into(), JsonValue::string(&src_sha)), ("structure_sha256".into(), JsonValue::string(&struct_sha)),
            ("mapping_sha256".into(), JsonValue::string(&map_sha)), ("field_count".into(), JsonValue::unsigned(batch.table().fields().len() as u64)),
            ("record_count".into(), JsonValue::unsigned(batch.table().records().len() as u64)), ("cell_count".into(), JsonValue::unsigned(batch.cells().len() as u64)),
            ("projected_fact_count".into(), JsonValue::unsigned(fact_ids.len() as u64)),
            ("projected_fact_ids".into(), JsonValue::Array(fact_ids.iter().map(JsonValue::string).collect())),
            ("unmatched_record_count".into(), JsonValue::unsigned(batch.unmatched_records().len() as u64)), ("cells".into(), JsonValue::Array(cells_j)),
        ]);
        let mut dm = BTreeMap::from([("source_sha256".into(), JsonValue::string(&src_sha)), ("structure_sha256".into(), JsonValue::string(&struct_sha)), ("mapping_sha256".into(), JsonValue::string(&map_sha)), ("projected_fact_count".into(), JsonValue::unsigned(fact_ids.len() as u64))]);
        if let Some((froot, fsha)) = fpt_stored {
            data.insert("fpt_cas_root".into(), JsonValue::string(froot.to_hex()));
            data.insert("fpt_sha256".into(), JsonValue::string(&fsha));
            dm.insert("fpt_cas_root".into(), JsonValue::string(froot.to_hex()));
            dm.insert("fpt_sha256".into(), JsonValue::string(&fsha));
            deltas.push(DeltaRecord { kind: "filing.dbf.memo".into(), lane: "operator".into(), subject: format!("{sref}:fpt"), cas_root: Some(froot), refs: Vec::new(), payload: Vec::new() });
        }
        let out_s = json::encode(&JsonValue::Object(data.clone())).map(|b| String::from_utf8_lossy(&b).into_owned()).unwrap_or_default();
        if let Some(ref key) = scoped_key { insert_idem_fields(&mut dm, key, &req_digest, &s.principal_id, &sref, Some(&out_s)); }
        let mpb = json::encode(&JsonValue::Object(dm)).map_err(|_| self.reply_refusal(v, 500, "EncodeFailed", "cannot encode DBF metadata delta.", ExitCode::FoundationIo, vec![]))?;
        deltas.insert(0, DeltaRecord { kind: "filing.dbf".into(), lane: "operator".into(), subject: sref.clone(), cas_root: Some(cas_m.root), refs: Vec::new(), payload: mpb });
        let hum = format!("ingested mapped dbf ({} cells, {} projected facts, {} unmatched)", batch.cells().len(), fact_ids.len(), batch.unmatched_records().len());
        Ok(self.commit_decoded_cell_fil(s, deltas, events, scoped_key, req_digest, sref, data, hum))
    }

    pub(crate) fn ingest_cer_csv(&mut self, s: &VerifiedSession, args: &BTreeMap<String, JsonValue>, scoped_key: Option<String>, req_digest: String) -> ServiceReply {
        self.ingest_cer_csv_inner(s, args, scoped_key, req_digest).unwrap_or_else(|r| r)
    }

    fn ingest_cer_csv_inner(&mut self, s: &VerifiedSession, args: &BTreeMap<String, JsonValue>, scoped_key: Option<String>, req_digest: String) -> Result<ServiceReply, ServiceReply> {
        use fpline_filing::ingest_codec::{CerIngestMeta, parse_cer_csv_snapshot};
        let v = "filing.ingest";
        let Some(raw_csv) = args.get("raw_csv").and_then(JsonValue::as_str).filter(|x| !x.is_empty()) else {
            return Err(self.w_usage(s, "CELL-FIL", v, "InvalidCerCsv", "cer_csv requires non-empty raw_csv string."));
        };
        let source_key = optional_str_arg(args, "source_key", "cer.throughput.daily-gas").map_err(|m| self.w_usage(s, "CELL-FIL", v, "InvalidCerCsv", m))?.to_owned();
        let revision = if args.get("revision").is_none_or(|x| matches!(x, JsonValue::Null)) { 1u64 } else { parse_int_arg::<u64>(args, "revision").map_err(|m| self.w_usage(s, "CELL-FIL", v, "InvalidCerCsv", m))? };
        let pub_unix = if args.get("publication_unix_secs").is_none_or(|x| matches!(x, JsonValue::Null)) { 1_751_328_000i64 } else { parse_int_arg::<i64>(args, "publication_unix_secs").map_err(|m| self.w_usage(s, "CELL-FIL", v, "InvalidCerCsv", m))? };
        let ret_unix = if args.get("retrieved_at_unix_secs").is_none_or(|x| matches!(x, JsonValue::Null)) { pub_unix } else { parse_int_arg::<i64>(args, "retrieved_at_unix_secs").map_err(|m| self.w_usage(s, "CELL-FIL", v, "InvalidCerCsv", m))? };
        let expected_sha256 = optional_opt_str_arg(args, "expected_sha256").map_err(|m| self.w_usage(s, "CELL-FIL", v, "InvalidCerCsv", m))?;
        let schema_headers = if args.get("schema_headers").is_none_or(|x| matches!(x, JsonValue::Null)) { None } else { Some(parse_str_arr(args, "schema_headers").map_err(|m| self.w_usage(s, "CELL-FIL", v, "InvalidCerCsv", m))?) };
        let terms_digest = match optional_opt_str_arg(args, "terms_digest").map_err(|m| self.w_usage(s, "CELL-FIL", v, "InvalidCerCsv", m))? {
            None => None,
            Some(h) => {
                let d = fpline_core::Digest::parse_hex(h.trim()).map_err(|_| self.w_usage(s, "CELL-FIL", v, "InvalidCerCsv", "terms_digest must be 64 hex chars."))?;
                if d.as_bytes() == &[0u8; 32] { return Err(self.w_usage(s, "CELL-FIL", v, "InvalidCerCsv", "terms_digest must be non-zero.")); }
                Some(d)
            }
        };
        let next_seq = self.ledger.head(ContextId::CellFil).seq + 1;
        let mut meta = CerIngestMeta { world: self.sessions.active_world().clone(), principal: s.principal_id.clone(), source_key: source_key.clone(), revision, sequence: next_seq, publication_unix_secs: pub_unix, retrieved_at_unix_secs: ret_unix, expected_sha256, schema_headers: schema_headers.clone(), terms_digest, witness_digest: hash(raw_csv.as_bytes()) };
        // Validate BEFORE writing CAS or ledger.
        parse_cer_csv_snapshot(raw_csv.as_bytes(), &meta).map_err(|e| self.w_code(s, "CELL-FIL", v, e.refusal_code(), "CerCsvRefused", e))?;
        let (cas_m, _) = self.cas.put_bytes(raw_csv.as_bytes()).map_err(|e| self.reply_refusal(v, 542, "CasWriteFailed", &e.to_string(), ExitCode::Degraded, vec![]))?;
        meta.witness_digest = cas_m.root;
        let snap = parse_cer_csv_snapshot(raw_csv.as_bytes(), &meta).map_err(|e| self.w_code(s, "CELL-FIL", v, e.refusal_code(), "CerCsvRefused", e))?;
        let sref = format!("cer_{}", &cas_m.root.to_hex()[..16]);
        let src_sha = snap.capture().source_sha256.to_hex();
        let schema_dig = snap.schema().fingerprint().to_hex();
        let snap_dig = snap.fingerprint().to_hex();
        let min_d = snap.rows().iter().map(|r| r.date).min().map(|d| d.to_string()).unwrap_or_default();
        let max_d = snap.rows().iter().map(|r| r.date).max().map(|d| d.to_string()).unwrap_or_default();
        let keys_set: BTreeSet<_> = snap.rows().iter().map(|r| &r.key).collect();
        let keys_j: Vec<JsonValue> = keys_set.iter().map(|k| JsonValue::Object(BTreeMap::from([("company".into(), JsonValue::string(&k.company)), ("pipeline".into(), JsonValue::string(&k.pipeline)), ("point".into(), JsonValue::string(&k.point)), ("direction".into(), JsonValue::string(&k.direction)), ("trade_type".into(), JsonValue::string(&k.trade_type))]))).collect();
        let data = BTreeMap::from([
            ("already_prepared".into(), JsonValue::Bool(false)), ("record_kind".into(), JsonValue::string("cer_csv")),
            ("engine".into(), JsonValue::string("fpline-harvest::cer::CerGasSnapshot::parse")),
            ("seq".into(), JsonValue::unsigned(next_seq)), ("cas_root".into(), JsonValue::string(cas_m.root.to_hex())),
            ("source_key".into(), JsonValue::string(&source_key)), ("revision".into(), JsonValue::unsigned(revision)),
            ("source_sha256".into(), JsonValue::string(&src_sha)), ("schema_digest".into(), JsonValue::string(&schema_dig)),
            ("snapshot_digest".into(), JsonValue::string(&snap_dig)), ("row_count".into(), JsonValue::unsigned(snap.rows().len() as u64)),
            ("series_count".into(), JsonValue::unsigned(keys_j.len() as u64)), ("series_keys".into(), JsonValue::Array(keys_j)),
            ("min_date".into(), JsonValue::string(&min_d)), ("max_date".into(), JsonValue::string(&max_d)),
        ]);
        let out_s = json::encode(&JsonValue::Object(data.clone())).map(|b| String::from_utf8_lossy(&b).into_owned()).unwrap_or_default();
        let mut dm = BTreeMap::from([
            ("source_key".into(), JsonValue::string(&source_key)), ("principal".into(), JsonValue::string(&s.principal_id)),
            ("revision".into(), JsonValue::unsigned(revision)), ("publication_unix_secs".into(), JsonValue::Number(pub_unix.to_string())),
            ("retrieved_at_unix_secs".into(), JsonValue::Number(ret_unix.to_string())), ("source_sha256".into(), JsonValue::string(&src_sha)),
            ("schema_digest".into(), JsonValue::string(&schema_dig)), ("snapshot_digest".into(), JsonValue::string(&snap_dig)),
            ("row_count".into(), JsonValue::unsigned(snap.rows().len() as u64)),
        ]);
        if let Some(hdrs) = schema_headers { dm.insert("schema_headers".into(), JsonValue::Array(hdrs.into_iter().map(JsonValue::string).collect())); }
        if let Some(td) = terms_digest { dm.insert("terms_digest".into(), JsonValue::string(td.to_hex())); }
        if let Some(ref key) = scoped_key { insert_idem_fields(&mut dm, key, &req_digest, &s.principal_id, &sref, Some(&out_s)); }
        let pb = json::encode(&JsonValue::Object(dm)).map_err(|_| self.reply_refusal(v, 500, "EncodeFailed", "cannot encode CER metadata delta.", ExitCode::FoundationIo, vec![]))?;
        let hum = format!("ingested cer_csv {source_key} rev={revision} ({} rows, {} series)", snap.rows().len(), keys_set.len());
        Ok(self.commit_decoded_cell_fil(s, vec![DeltaRecord { kind: "filing.cer".into(), lane: "operator".into(), subject: sref.clone(), cas_root: Some(cas_m.root), refs: Vec::new(), payload: pb }], Vec::new(), scoped_key, req_digest, sref, data, hum))
    }

    pub(crate) fn run_cer_boundary_coverage_screen(&self, s: &VerifiedSession, args: &BTreeMap<String, JsonValue>, verb: &str) -> ServiceReply {
        self.run_cer_boundary_coverage_inner(s, args, verb).unwrap_or_else(|r| r)
    }

    fn run_cer_boundary_coverage_inner(&self, s: &VerifiedSession, args: &BTreeMap<String, JsonValue>, verb: &str) -> Result<ServiceReply, ServiceReply> {
        use fpline_filing::ingest_codec::{CerBoundaryScreenReq, CerIngestMeta, evaluate_cer_boundary_screen, parse_cer_csv_snapshot};
        use fpline_harvest::cer::{CerCoverageQuantity, CerSeriesKey};
        let aid = optional_opt_str_arg(args, "as_of").map_err(|m| self.w_usage(s, "CELL-SCR", verb, "InvalidAsOf", m))?
            .or_else(|| self.latest_anchor_id.clone())
            .ok_or_else(|| self.w_code(s, "CELL-SCR", verb, Some(201), "NoAnchor", "No published anchor available."))?;
        let anc = self.anchor_at(&aid).ok_or_else(|| self.w_code(s, "CELL-SCR", verb, Some(201), "UnknownAnchor", format!("Unknown anchor `{aid}`.")))?;
        let fil_seq = anc.contexts.get(&ContextId::CellFil).map_or(0, |h| h.seq);
        if fil_seq == 0 { return Err(self.w_code(s, "CELL-SCR", verb, Some(201), "NoClaimInDomain", "Pinned anchor has no committed CELL-FIL records.")); }
        let want_sk = optional_opt_str_arg(args, "source_key").map_err(|m| self.w_usage(s, "CELL-SCR", verb, "InvalidSourceKey", m))?;
        let corrupt = |m: String| self.reply_refusal_for(Some(s), Some("CELL-FIL"), verb, 542, "CerReplayCorrupt", &m, ExitCode::Degraded, vec![]);
        let mut by_key: BTreeMap<String, Vec<fpline_harvest::cer::CerGasSnapshot>> = BTreeMap::new();
        let mut max_ret: i64 = 1_751_328_000;
        for b in self.ledger.batches_for(ContextId::CellFil) {
            if b.seq > fil_seq { continue; }
            for d in &b.deltas {
                if d.kind != "filing.cer" { continue; }
                let root = d.cas_root.ok_or_else(|| corrupt("filing.cer delta missing cas_root".into()))?;
                let JsonValue::Object(dm) = json::parse(&d.payload).map_err(|e| corrupt(format!("corrupt filing.cer metadata: {e}")))? else { return Err(corrupt("filing.cer metadata is not object".into())); };
                let sk = dm.get("source_key").and_then(JsonValue::as_str).ok_or_else(|| corrupt("missing source_key".into()))?.to_owned();
                if want_sk.as_deref().is_some_and(|w| w != sk) { continue; }
                let rev = parse_int_arg::<u64>(&dm, "revision").map_err(corrupt)?;
                let pub_u = parse_int_arg::<i64>(&dm, "publication_unix_secs").map_err(corrupt)?;
                let ret_u = parse_int_arg::<i64>(&dm, "retrieved_at_unix_secs").map_err(corrupt)?;
                max_ret = max_ret.max(ret_u).max(pub_u);
                let exp_sha = dm.get("source_sha256").and_then(JsonValue::as_str).map(ToOwned::to_owned);
                let hdrs = if dm.get("schema_headers").is_none_or(|x| matches!(x, JsonValue::Null)) { None } else { Some(parse_str_arr(&dm, "schema_headers").map_err(corrupt)?) };
                let terms = dm.get("terms_digest").and_then(JsonValue::as_str).map(|h| fpline_core::Digest::parse_hex(h).map_err(|_| corrupt("bad terms_digest".into()))).transpose()?;
                let (_m, bytes) = self.cas.get_verified(root).map_err(|e| corrupt(format!("CAS verify failed: {e}")))?;
                let snap = parse_cer_csv_snapshot(&bytes, &CerIngestMeta { world: self.sessions.active_world().clone(), principal: s.principal_id.clone(), source_key: sk.clone(), revision: rev, sequence: b.seq, publication_unix_secs: pub_u, retrieved_at_unix_secs: ret_u, expected_sha256: exp_sha, schema_headers: hdrs, terms_digest: terms, witness_digest: root }).map_err(|e| corrupt(format!("CER replay failed: {e}")))?;
                by_key.entry(sk).or_default().push(snap);
            }
        }
        let snaps = match by_key.len() {
            0 => return Err(self.w_code(s, "CELL-SCR", verb, Some(201), "NoCerSnapshots", "No matching committed filing.cer snapshots in CELL-FIL.")),
            1 => by_key.into_values().next().expect("single source_key"),
            _ => return Err(self.w_usage(s, "CELL-SCR", verb, "AmbiguousSourceKey", "Multiple CER source_keys committed; specify --source-key.")),
        };
        let cut_unix = if args.get("cut_unix_secs").is_none_or(|x| matches!(x, JsonValue::Null)) { max_ret } else { parse_int_arg::<i64>(args, "cut_unix_secs").map_err(|m| self.w_usage(s, "CELL-SCR", verb, "InvalidCutTime", m))? };
        let rid = RuntimeId::parse(&aid).map_err(|e| self.w_usage(s, "CELL-SCR", verb, "InvalidAnchor", e))?;
        let cut = QueryCut::new(rid, fil_seq, Instant::from_unix_seconds(cut_unix)).map_err(|e| self.w_usage(s, "CELL-SCR", verb, "InvalidCut", e))?;
        let req_f = |k: &str| optional_opt_str_arg(args, k).map_err(|m| self.w_usage(s, "CELL-SCR", verb, "InvalidSeriesKey", m))?.ok_or_else(|| self.w_usage(s, "CELL-SCR", verb, "InvalidSeriesKey", format!("boundary_coverage requires `{k}`.")));
        let key = CerSeriesKey { company: req_f("company")?, pipeline: req_f("pipeline")?, point: req_f("point")?, direction: req_f("direction")?, trade_type: req_f("trade_type")?, commodity: optional_opt_str_arg(args, "commodity").map_err(|m| self.w_usage(s, "CELL-SCR", verb, "InvalidSeriesKey", m))?, product: optional_opt_str_arg(args, "product").map_err(|m| self.w_usage(s, "CELL-SCR", verb, "InvalidSeriesKey", m))? };
        let start = req_f("start_date")?.trim().parse::<fpline_time::CivilDate>().map_err(|_| self.w_usage(s, "CELL-SCR", verb, "InvalidDate", "start_date must be YYYY-MM-DD."))?;
        let end_exclusive = req_f("end_date")?.trim().parse::<fpline_time::CivilDate>().map_err(|_| self.w_usage(s, "CELL-SCR", verb, "InvalidDate", "end_date must be YYYY-MM-DD."))?;
        let req_qs = if args.get("required_quantities").is_none_or(|x| matches!(x, JsonValue::Null)) {
            BTreeSet::from([CerCoverageQuantity::Energy, CerCoverageQuantity::Volume])
        } else {
            let mut set = BTreeSet::new();
            for q in parse_str_arr(args, "required_quantities").map_err(|m| self.w_usage(s, "CELL-SCR", verb, "InvalidQuantities", m))? {
                match q.as_str() {
                    "volume" => { set.insert(CerCoverageQuantity::Volume); }
                    "energy" => { set.insert(CerCoverageQuantity::Energy); }
                    "capacity_volume" => { set.insert(CerCoverageQuantity::CapacityVolume); }
                    "capacity_energy" => { set.insert(CerCoverageQuantity::CapacityEnergy); }
                    _ => return Err(self.w_usage(s, "CELL-SCR", verb, "InvalidQuantities", "required_quantities entries must be volume|energy|capacity_volume|capacity_energy.")),
                }
            }
            set
        };
        let last_complete_year = if args.get("last_complete_year").is_none_or(|x| matches!(x, JsonValue::Null)) { None } else { Some(parse_int_arg::<i32>(args, "last_complete_year").map_err(|m| self.w_usage(s, "CELL-SCR", verb, "InvalidYear", m))?) };
        let utc_off = if args.get("utc_offset_seconds").is_none_or(|x| matches!(x, JsonValue::Null)) { 0i32 } else { parse_int_arg::<i32>(args, "utc_offset_seconds").map_err(|m| self.w_usage(s, "CELL-SCR", verb, "InvalidUtcOffset", m))? };
        let fixed_heat = match optional_opt_str_arg(args, "fixed_heat_gj_per_1000m3").map_err(|m| self.w_usage(s, "CELL-SCR", verb, "InvalidHeatBasis", m))? {
            None => None,
            Some(r) => Some(crate::domain_verbs::parse_rational_str(&r).map_err(|m| self.w_usage(s, "CELL-SCR", verb, "InvalidHeatBasis", m))?),
        };
        let compare_revision = if args.get("compare_revision").is_none_or(|x| matches!(x, JsonValue::Null)) { None } else { Some(parse_int_arg::<u64>(args, "compare_revision").map_err(|m| self.w_usage(s, "CELL-SCR", verb, "InvalidRevision", m))?) };
        let req = CerBoundaryScreenReq { key, start, end_exclusive, required: req_qs, last_complete_year, reporting_utc_offset_seconds: utc_off, fixed_heat_gj_per_1000m3: fixed_heat, compare_revision };
        let rep = evaluate_cer_boundary_screen(snaps, self.sessions.active_world(), &s.principal_id, &cut, &req)
            .map_err(|e| self.w_code(s, "CELL-SCR", verb, Some(e.refusal_code()), "BoundaryCoverageRefused", e))?;
        let gaps_j: Vec<JsonValue> = rep.missing_windows.iter().map(|g| JsonValue::Object(BTreeMap::from([("start".into(), JsonValue::string(g.start.to_string())), ("end_exclusive".into(), JsonValue::string(g.end_exclusive.to_string()))]))).collect();
        let mut data = BTreeMap::from([
            ("recipe".into(), JsonValue::string("boundary_coverage")),
            ("engine".into(), JsonValue::string("fpline-harvest::cer::CerGasHistory+fpline-filing::boundary_coverage::project_cer_series")),
            ("cut_anchor_id".into(), JsonValue::string(&aid)), ("source_key".into(), JsonValue::string(&rep.source_key)),
            ("schema_digest".into(), JsonValue::string(rep.schema_digest.to_hex())),
            ("current_revision".into(), JsonValue::unsigned(rep.current_revision)),
            ("current_source_sha256".into(), JsonValue::string(&rep.current_source_sha256)),
            ("current_snapshot_digest".into(), JsonValue::string(rep.current_snapshot_digest.to_hex())),
            ("last_complete_revision".into(), rep.last_complete_revision.map_or(JsonValue::Null, JsonValue::unsigned)),
            ("is_complete".into(), JsonValue::Bool(rep.is_complete)), ("complete_days".into(), JsonValue::unsigned(rep.complete_days as u64)),
            ("total_days".into(), JsonValue::unsigned(rep.total_days as u64)), ("missing_windows".into(), JsonValue::Array(gaps_j)),
            ("coverage_digest".into(), JsonValue::string(rep.coverage_digest.to_hex())), ("parser_digest".into(), JsonValue::string(rep.parser_digest.to_hex())),
            ("selection_digest".into(), JsonValue::string(rep.selection_digest.to_hex())), ("selected_row_count".into(), JsonValue::unsigned(rep.selected_row_count as u64)),
            ("withdrawn_date_count".into(), JsonValue::unsigned(rep.withdrawn_date_count as u64)),
            ("last_available_date".into(), rep.last_available_date.map_or(JsonValue::Null, |d| JsonValue::string(d.to_string()))),
        ]);
        if let Some(n) = rep.boundary_day_count { data.insert("boundary_day_count".into(), JsonValue::unsigned(n as u64)); }
        if let Some(r) = rep.boundary_energy_gj_total {
            data.insert("boundary_energy_gj_num".into(), JsonValue::string(r.numerator().to_string()));
            data.insert("boundary_energy_gj_den".into(), JsonValue::string(r.denominator().to_string()));
        }
        if let Some(n) = rep.heat_within_tolerance { data.insert("heat_within_tolerance".into(), JsonValue::unsigned(n as u64)); }
        if let Some(n) = rep.heat_outside_tolerance { data.insert("heat_outside_tolerance".into(), JsonValue::unsigned(n as u64)); }
        if let Some(n) = rep.heat_missing { data.insert("heat_missing".into(), JsonValue::unsigned(n as u64)); }
        if let Some(n) = rep.vintage_diff_changed_days { data.insert("vintage_diff_changed_days".into(), JsonValue::unsigned(n as u64)); }
        if let Some(b) = rep.vintage_diff_lineage_changed { data.insert("vintage_diff_lineage_changed".into(), JsonValue::Bool(b)); }
        if let Some(b) = rep.vintage_diff_has_ambiguity { data.insert("vintage_diff_has_ambiguity".into(), JsonValue::Bool(b)); }
        let hum = format!("boundary_coverage {}: complete={}/{} rev={}", rep.source_key, rep.complete_days, rep.total_days, rep.current_revision);
        Ok(self.reply_ok(verb, Some(aid), data, hum))
    }

    pub(crate) fn ingest_ecollection_rss(&mut self, s: &VerifiedSession, args: &BTreeMap<String, JsonValue>, scoped_key: Option<String>, req_digest: String) -> ServiceReply {
        self.ingest_ecollection_rss_inner(s, args, scoped_key, req_digest).unwrap_or_else(|r| r)
    }
    fn ingest_ecollection_rss_inner(&mut self, s: &VerifiedSession, args: &BTreeMap<String, JsonValue>, scoped_key: Option<String>, req_digest: String) -> Result<ServiceReply, ServiceReply> {
        use fpline_filing::ingest_codec::{EcollectionIngestMeta, parse_ecollection_rss_snapshot};
        use fpline_harvest::ecollection::FeedScope;
        let v = "filing.ingest";
        let invalid = |m: &str| self.w_usage(s, "CELL-FIL", v, "InvalidRss", m);
        let expected_sha256 = optional_opt_str_arg(args, "expected_sha256").map_err(invalid)?;
        let staged = args.get("staged_rss_sha256").map(|value| {
            let text = value.as_str().ok_or_else(|| invalid("Expected staged RSS SHA-256."))?;
            fpline_claim::SourceSha256::parse_hex(text).ok()
                .filter(|sha| sha.to_hex() == text)
                .ok_or_else(|| invalid("Expected canonical nonzero staged RSS SHA-256."))
        }).transpose()?;
        let raw_rss = match (args.get("raw_rss"), staged) {
            (Some(JsonValue::String(xml)), None) if !xml.is_empty() => xml.as_bytes().to_vec(),
            #[cfg(unix)]
            (None, Some(sha)) if scoped_key.is_some() => {
                crate::filing_config_io::read_staged_ecollection(&self.data_dir, sha)
                    .map_err(|_| invalid("Cannot read a safe, bounded, owner-staged RSS file for this digest."))?
            }
            _ => return Err(invalid("Supply nonempty raw_rss or a keyed staged_rss_sha256.")),
        };
        // Check content addresses before CAS, including for older clients
        // that omitted the now mandatory capture time.
        if staged.is_some() || expected_sha256.is_some() {
            let actual = fpline_core::hash::sha256_bytes(&raw_rss);
            let expected = expected_sha256.as_deref().map(|h| fpline_claim::SourceSha256::parse_hex(h.trim()))
                .transpose().map_err(|_| invalid("Invalid expected SHA-256."))?;
            if staged.into_iter().chain(expected).any(|sha| *sha.as_bytes() != actual) {
                return Err(self.w_code(s, "CELL-FIL", v, Some(247), "EcollectionRssRefused", "RSS SHA-256 mismatch."));
            }
        }
        let feed_scope = match optional_str_arg(args, "feed_scope", "current").map_err(|m| self.w_usage(s, "CELL-FIL", v, "InvalidFeedScope", m))? {
            "current" if !args.contains_key("feed_year") && !args.contains_key("feed_month") => FeedScope::Current,
            "current" => return Err(invalid("feed_year and feed_month require feed_scope=month.")),
            "month" => FeedScope::Month { year: parse_int_arg::<i32>(args, "feed_year").map_err(|m| self.w_usage(s, "CELL-FIL", v, "InvalidFeedScope", m))?, month: parse_int_arg::<u8>(args, "feed_month").map_err(|m| self.w_usage(s, "CELL-FIL", v, "InvalidFeedScope", m))? },
            _ => return Err(self.w_usage(s, "CELL-FIL", v, "InvalidFeedScope", "feed_scope must be current|month.")),
        };
        let ret_unix = parse_int_arg::<i64>(args, "retrieved_at_unix_secs")
            .map_err(|_| invalid("ecollection_rss requires retrieved_at_unix_secs from the capture."))?;
        let terms_digest = match optional_opt_str_arg(args, "terms_digest").map_err(|m| self.w_usage(s, "CELL-FIL", v, "InvalidRss", m))? {
            None => None,
            Some(h) => {
                let d = fpline_core::Digest::parse_hex(h.trim()).map_err(|_| self.w_usage(s, "CELL-FIL", v, "InvalidRss", "terms_digest must be 64 hex chars."))?;
                if d.as_bytes() == &[0u8; 32] { return Err(self.w_usage(s, "CELL-FIL", v, "InvalidRss", "terms_digest must be non-zero.")); }
                Some(d)
            }
        };
        let next_seq = self.ledger.head(ContextId::CellFil).seq + 1;
        let mut meta = EcollectionIngestMeta { world: self.sessions.active_world().clone(), principal: "cell-fil.ecollection".into(), feed_scope, sequence: next_seq, retrieved_at_unix_secs: ret_unix, expected_sha256, terms_digest, witness_digest: hash(&raw_rss) };
        parse_ecollection_rss_snapshot(&raw_rss, &meta).map_err(|e| self.w_code(s, "CELL-FIL", v, e.refusal_code(), "EcollectionRssRefused", e))?;
        let (cas_m, _) = self.cas.put_bytes(&raw_rss).map_err(|e| self.reply_refusal(v, 542, "CasWriteFailed", &e.to_string(), ExitCode::Degraded, vec![]))?;
        meta.witness_digest = cas_m.root;
        let snap = parse_ecollection_rss_snapshot(&raw_rss, &meta).map_err(|e| self.w_code(s, "CELL-FIL", v, e.refusal_code(), "EcollectionRssRefused", e))?;
        let sref = format!("ecol_{}", &cas_m.root.to_hex()[..16]);
        let (src_sha, inv_dig, snap_dig) = (snap.capture().source_sha256.to_hex(), snap.inventory_digest().to_hex(), snap.fingerprint().to_hex());
        let elig_dl: u64 = snap.items().iter().map(|i| i.eligible_files().count() as u64).sum();
        let mut data = BTreeMap::from([
            ("already_prepared".into(), JsonValue::Bool(false)), ("record_kind".into(), JsonValue::string("ecollection_rss")),
            ("engine".into(), JsonValue::string("fpline-harvest::ecollection::FeedSnapshot::parse")),
            ("seq".into(), JsonValue::unsigned(next_seq)), ("cas_root".into(), JsonValue::string(cas_m.root.to_hex())),
            ("source_sha256".into(), JsonValue::string(&src_sha)), ("inventory_digest".into(), JsonValue::string(&inv_dig)),
            ("snapshot_digest".into(), JsonValue::string(&snap_dig)), ("item_count".into(), JsonValue::unsigned(snap.items().len() as u64)),
            ("gap_count".into(), JsonValue::unsigned(snap.gaps().len() as u64)), ("eligible_download_count".into(), JsonValue::unsigned(elig_dl)),
        ]);
        let mut dm = BTreeMap::from([("retrieved_at_unix_secs".into(), JsonValue::Number(ret_unix.to_string())), ("source_sha256".into(), JsonValue::string(&src_sha)), ("inventory_digest".into(), JsonValue::string(&inv_dig)), ("snapshot_digest".into(), JsonValue::string(&snap_dig))]);
        match feed_scope {
            FeedScope::Current => { dm.insert("feed_scope".into(), JsonValue::string("current")); }
            FeedScope::Month { year, month } => { dm.insert("feed_scope".into(), JsonValue::string("month")); dm.insert("feed_year".into(), JsonValue::Number(year.to_string())); dm.insert("feed_month".into(), JsonValue::unsigned(u64::from(month))); }
        }
        dm.insert("retrieval_time_source".into(), JsonValue::string("operator"));
        data.extend(dm.clone());
        let out_s = json::encode(&JsonValue::Object(data.clone()))
            .map(|b| String::from_utf8_lossy(&b).into_owned())
            .map_err(|_| self.reply_refusal(v, 500, "EncodeFailed", "Cannot encode RSS receipt.", ExitCode::FoundationIo, vec![]))?;
        if let Some(td) = terms_digest { dm.insert("terms_digest".into(), JsonValue::string(td.to_hex())); }
        if let Some(ref key) = scoped_key { insert_idem_fields(&mut dm, key, &req_digest, &s.principal_id, &sref, Some(&out_s)); }
        let pb = json::encode(&JsonValue::Object(dm)).map_err(|_| self.reply_refusal(v, 500, "EncodeFailed", "cannot encode ecollection delta.", ExitCode::FoundationIo, vec![]))?;
        let hum = format!("ingested ecollection_rss ({} items, {} gaps, {} eligible files)", snap.items().len(), snap.gaps().len(), elig_dl);
        Ok(self.commit_decoded_cell_fil(s, vec![DeltaRecord { kind: "filing.ecollection".into(), lane: "operator".into(), subject: sref.clone(), cas_root: Some(cas_m.root), refs: Vec::new(), payload: pb }], Vec::new(), scoped_key, req_digest, sref, data, hum))
    }

    pub(crate) fn run_ecollection_feed_screen(&self, s: &VerifiedSession, args: &BTreeMap<String, JsonValue>, verb: &str) -> ServiceReply {
        self.run_ecollection_feed_inner(s, args, verb).unwrap_or_else(|r| r)
    }
    fn run_ecollection_feed_inner(&self, s: &VerifiedSession, args: &BTreeMap<String, JsonValue>, verb: &str) -> Result<ServiceReply, ServiceReply> {
        use fpline_filing::ingest_codec::{EcollectionFeedScreenReq, EcollectionIngestMeta, evaluate_ecollection_feed_screen, parse_ecollection_rss_snapshot, parse_feed_form};
        use fpline_harvest::ecollection::FeedScope;
        use fpline_core::hash::Hasher;
        use fpline_envelope::{PageScope, PageTokenCodec};
        let invalid = |m: &str| self.w_usage(s, "CELL-SCR", verb, "InvalidFeedQuery", m);
        if args.keys().any(|key| !matches!(key.as_str(),
            "recipe" | "company_id" | "form_filter" | "year" | "only_eligible_downloads"
                | "as_of" | "cut_unix_secs" | "limit" | "cursor" | "require_complete"
                | "draft_note" | "record_screen"))
        {
            return Err(invalid("Unsupported eCollection option. Use --cursor to continue a feed page."));
        }
        if optional_bool_arg(args, "require_complete", false).map_err(invalid)? {
            return Err(self.w_code(s, "CELL-SCR", verb, Some(270), "FilingIncomplete",
                "RSS alone cannot establish a complete cohort. Reconcile against the official submission inventory."));
        }
        let invalid_cursor = || self.reply_refusal_for(
            Some(s), Some("CELL-SCR"), verb, 305, "WorldMismatch",
            "Invalid or out-of-scope eCollection cursor.", ExitCode::Authorization, vec![],
        );
        let limit = match args.get("limit") {
            None | Some(JsonValue::Null) => 100,
            Some(_) => parse_int_arg::<usize>(args, "limit").ok()
                .filter(|n| (1..=100).contains(n))
                .ok_or_else(|| invalid("limit must be between 1 and 100."))?,
        };
        let cut_time = match args.get("cut_unix_secs") {
            None | Some(JsonValue::Null) => None,
            Some(_) => Some(parse_int_arg::<i64>(args, "cut_unix_secs")
                .map_err(|_| invalid("Expected an integer cut_unix_secs."))?),
        };
        let mut filters = args.clone();
        for key in ["as_of", "cursor", "limit"] {
            filters.remove(key);
        }
        let mut query = Hasher::new();
        query.update(b"fpline.service.ratebase.screen.ecollection_feed.page/1\0");
        query.update(s.world.to_string().as_bytes());
        query.update(b"\0");
        query.update(&json::encode_object(&filters).map_err(|_| invalid("Oversize feed query."))?);
        let fingerprint = query.finalize();
        let codec = PageTokenCodec::new(self.lane_secret);
        let cursor = optional_opt_str_arg(args, "cursor").map_err(|_| invalid_cursor())?
            .map(|token| codec.resume_at_pinned_cut(&token, &s.principal_id, s.policy_epoch, fingerprint))
            .transpose().map_err(|_| invalid_cursor())?;
        let requested = optional_opt_str_arg(args, "as_of").map_err(invalid)?;
        let aid = if let Some(page) = &cursor {
            let pinned = page.scope().anchor();
            if requested.as_deref().is_some_and(|value| value != pinned) {
                return Err(invalid_cursor());
            }
            pinned.to_owned()
        } else {
            requested.or_else(|| self.latest_anchor_id.clone()).ok_or_else(|| invalid("No published anchor available."))?
        };
        let anc = self.anchor_at(&aid).ok_or_else(|| self.w_code(s, "CELL-SCR", verb, Some(201), "UnknownAnchor", format!("Unknown anchor `{aid}`.")))?;
        let fil_seq = anc.contexts.get(&ContextId::CellFil).map_or(0, |h| h.seq);
        if fil_seq == 0 { return Err(self.w_code(s, "CELL-SCR", verb, Some(201), "NoClaimInDomain", "Pinned anchor has no committed CELL-FIL records.")); }
        let corrupt = |m: String| self.reply_refusal_for(Some(s), Some("CELL-FIL"), verb, 542, "EcollectionReplayCorrupt", &m, ExitCode::Degraded, vec![]);
        let mut snaps = Vec::new();
        let mut legacy_captures = 0_u64;
        for b in self.ledger.batches_for(ContextId::CellFil) {
            if b.seq > fil_seq { continue; }
            for d in &b.deltas {
                if d.kind != "filing.ecollection" { continue; }
                let JsonValue::Object(dm) = json::parse(&d.payload)
                    .map_err(|_| corrupt("Corrupt eCollection metadata.".into()))? else {
                    return Err(corrupt("Expected eCollection metadata object.".into()));
                };
                let retrieved = parse_int_arg::<i64>(&dm, "retrieved_at_unix_secs").map_err(corrupt)?;
                if cut_time.is_some_and(|cut| retrieved > cut) { continue; }
                match dm.get("retrieval_time_source") {
                    Some(JsonValue::String(source)) if source == "operator" => {}
                    None => legacy_captures += 1,
                    _ => return Err(corrupt("Invalid RSS retrieval time source.".into())),
                }
                let root = d.cas_root.ok_or_else(|| corrupt("Missing RSS CAS root.".into()))?;
                let feed_scope = match dm.get("feed_scope").and_then(JsonValue::as_str) {
                    Some("month") => FeedScope::Month {
                        year: parse_int_arg::<i32>(&dm, "feed_year").map_err(corrupt)?,
                        month: parse_int_arg::<u8>(&dm, "feed_month").map_err(corrupt)?,
                    },
                    Some("current") if !dm.contains_key("feed_year") && !dm.contains_key("feed_month") => FeedScope::Current,
                    _ => return Err(corrupt("Invalid RSS feed scope.".into())),
                };
                let digest = |key: &str| {
                    dm.get(key).and_then(JsonValue::as_str)
                        .and_then(|h| fpline_core::Digest::parse_hex(h).ok().filter(|d| d.to_hex() == h))
                        .ok_or_else(|| corrupt(format!("Missing or invalid RSS {key}.")))
                };
                let meta = EcollectionIngestMeta {
                    world: self.sessions.active_world().clone(),
                    principal: "cell-fil.ecollection".into(),
                    feed_scope, sequence: b.seq, retrieved_at_unix_secs: retrieved,
                    expected_sha256: Some(digest("source_sha256")?.to_hex()),
                    terms_digest: dm.contains_key("terms_digest").then(|| digest("terms_digest")).transpose()?,
                    witness_digest: root,
                };
                let (_, bytes) = self.cas.get_verified(root)
                    .map_err(|_| corrupt("RSS CAS verification failed.".into()))?;
                let snap = parse_ecollection_rss_snapshot(&bytes, &meta)
                    .map_err(|e| corrupt(format!("eCollection replay failed: {e}")))?;
                if snap.inventory_digest() != digest("inventory_digest")? || snap.fingerprint() != digest("snapshot_digest")? {
                    return Err(corrupt("RSS evidence differs from its retained receipt.".into()));
                }
                snaps.push(snap);
            }
        }
        let latest = snaps.iter().map(|snap| snap.capture().retrieved_at.unix_seconds()).max()
            .ok_or_else(|| self.w_code(s, "CELL-SCR", verb, Some(201), "NoEcollectionSnapshots",
                "No committed eCollection captures visible at this cut."))?;
        let cut_unix = cut_time.unwrap_or(latest);
        let cut = QueryCut::new(RuntimeId::parse(&aid).map_err(|e| self.w_usage(s, "CELL-SCR", verb, "InvalidAnchor", e))?, fil_seq, Instant::from_unix_seconds(cut_unix)).map_err(|e| self.w_usage(s, "CELL-SCR", verb, "InvalidCut", e))?;
        let form_filter = optional_opt_str_arg(args, "form_filter").map_err(|m| self.w_usage(s, "CELL-SCR", verb, "InvalidFormFilter", m))?.map(|f| parse_feed_form(&f).map_err(|m| self.w_usage(s, "CELL-SCR", verb, "InvalidFormFilter", m))).transpose()?;
        let cid_filter = optional_opt_str_arg(args, "company_id").map_err(|m| self.w_usage(s, "CELL-SCR", verb, "InvalidCompanyId", m))?;
        if cid_filter.as_deref().is_some_and(|cid| !crate::domain_verbs::is_cid(cid)) {
            return Err(invalid("Expected a FERC CID, C followed by six digits."));
        }
        let year_filter = if args.get("year").is_none_or(|x| matches!(x, JsonValue::Null)) { None } else { Some(parse_int_arg::<i32>(args, "year").map_err(|m| self.w_usage(s, "CELL-SCR", verb, "InvalidYear", m))?) };
        let only_eligible_downloads = optional_bool_arg(args, "only_eligible_downloads", false).map_err(|m| self.w_usage(s, "CELL-SCR", verb, "InvalidFlag", m))?;
        let rep = evaluate_ecollection_feed_screen(snaps, self.sessions.active_world(), &s.principal_id, &cut, &EcollectionFeedScreenReq { form_filter, cid_filter, year_filter, only_eligible_downloads }).map_err(|e| self.w_code(s, "CELL-SCR", verb, Some(e.refusal_code()), "EcollectionFeedRefused", e))?;
        let total = rep.submissions.len();
        let offset = if let Some(page) = &cursor {
            let (position, pinned) = page.sort_key().split_once('.').ok_or_else(invalid_cursor)?;
            if pinned != rep.fingerprint.to_hex() { return Err(invalid_cursor()); }
            position.parse::<usize>().ok().filter(|n| (1..total).contains(n)).ok_or_else(invalid_cursor)?
        } else { 0 };
        // Both the machine envelope and rendered output travel over the wire.
        // Leave room for the summary, cursor and framing. Never split a filing.
        let mut budget = 3 * json::MAX_BYTES / 4;
        let mut subs_j = Vec::new();
        let mut human = format!(
            "eCollection at {aid}  {total}/{} filings matched  {} coverage gaps  {} parse gaps  {} conflicts  {legacy_captures} legacy capture times",
            rep.total_submission_count, rep.coverage_gap_count, rep.parse_gap_count, rep.conflicting_submission_ids.len(),
        );
        for row in rep.submissions.iter().skip(offset).take(limit) {
            let (data, line) = ecollection_row(row);
            let size = json::encode(&data).map_err(|_| invalid("Oversize feed row."))?.len()
                + json::encode(&JsonValue::string(&line)).map_err(|_| invalid("Oversize feed line."))?.len() + 1;
            if size > budget {
                if subs_j.is_empty() { return Err(invalid("A filing exceeds the feed page size.")); }
                break;
            }
            budget -= size;
            subs_j.push(data);
            human.push_str(&line);
        }
        let page_count = subs_j.len();
        let next = offset + page_count;
        let next_cursor = if next < total {
            let scope = PageScope::new(&aid, &s.principal_id, s.policy_epoch, fingerprint)
                .map_err(|_| invalid_cursor())?;
            let token = codec.issue(&scope, format!("{next}.{}", rep.fingerprint.to_hex()))
                .map_err(|_| invalid_cursor())?;
            human.push_str(&format!("\nContinue with --cursor {token}"));
            JsonValue::string(token)
        } else { JsonValue::Null };
        let form_counts = rep.form_counts.iter()
            .map(|(form, count)| ((*form).to_owned(), JsonValue::unsigned(*count as u64))).collect();
        let conflicts = rep.conflicting_submission_ids.iter().take(32).map(JsonValue::string).collect();
        let data = BTreeMap::from([
            ("cut_unix_secs".into(), JsonValue::Number(cut_unix.to_string())),
            ("complete_cohort".into(), JsonValue::Bool(false)),
            ("legacy_capture_count".into(), JsonValue::unsigned(legacy_captures)),
            ("coverage_gaps".into(), JsonValue::Array(rep.coverage_gaps.iter().map(ecollection_coverage_gap).collect())),
            ("parse_gaps".into(), JsonValue::Array(rep.parse_gaps.iter().map(ecollection_parse_gap).collect())),
            ("form_counts".into(), JsonValue::Object(form_counts)),
            ("conflicting_submission_count".into(), JsonValue::unsigned(rep.conflicting_submission_ids.len() as u64)),
            ("conflicting_submission_ids".into(), JsonValue::Array(conflicts)),
            ("page_count".into(), JsonValue::unsigned(page_count as u64)),
            ("next_cursor".into(), next_cursor),
            ("recipe".into(), JsonValue::string("ecollection_feed")), ("engine".into(), JsonValue::string("fpline-harvest::ecollection::FeedHistory::project")),
            ("cut_anchor_id".into(), JsonValue::string(&aid)), ("snapshot_count".into(), JsonValue::unsigned(rep.snapshot_count as u64)),
            ("total_submission_count".into(), JsonValue::unsigned(rep.total_submission_count as u64)), ("filtered_submission_count".into(), JsonValue::unsigned(total as u64)),
            ("transition_count".into(), JsonValue::unsigned(rep.transition_count as u64)), ("continuous_transition_count".into(), JsonValue::unsigned(rep.continuous_transition_count as u64)),
            ("coverage_gap_count".into(), JsonValue::unsigned(rep.coverage_gap_count as u64)), ("parse_gap_count".into(), JsonValue::unsigned(rep.parse_gap_count as u64)),
            ("inventory_digest".into(), JsonValue::string(rep.inventory_digest.to_hex())), ("fingerprint".into(), JsonValue::string(rep.fingerprint.to_hex())),
            ("parser_digest".into(), JsonValue::string(rep.parser_digest.to_hex())), ("history_digest".into(), JsonValue::string(rep.history_digest.to_hex())),
            ("submissions".into(), JsonValue::Array(subs_j)),
        ]);
        Ok(self.reply_ok(verb, Some(aid), data, human))
    }
}

fn ecollection_coverage_gap(gap: &fpline_harvest::ecollection::FeedCoverageGap) -> JsonValue {
    use fpline_harvest::ecollection::FeedCoverageGapReason as Reason;
    let reason = match gap.reason() {
        Reason::EmptyWindow => "empty_window",
        Reason::MalformedItem => "malformed_item",
        Reason::AmbiguousSourceOrder => "ambiguous_source_order",
        Reason::AmbiguousCaptureOrder => "ambiguous_capture_order",
        Reason::Discontinuity => "discontinuity",
    };
    let mut fields = BTreeMap::from([
        ("reason".into(), JsonValue::string(reason)),
        ("after_sequence".into(), JsonValue::unsigned(gap.after().admission_sequence)),
        ("after_sha256".into(), JsonValue::string(gap.after().source_sha256.to_hex())),
        ("affected_month_count".into(), JsonValue::unsigned(gap.affected_months().len() as u64)),
    ]);
    if let Some(before) = gap.before() {
        fields.insert("before_sequence".into(), JsonValue::unsigned(before.admission_sequence));
        fields.insert("before_sha256".into(), JsonValue::string(before.source_sha256.to_hex()));
    }
    if let Some((from, to)) = gap.unresolved_interval() {
        fields.insert("from_unix_secs".into(), JsonValue::Number(from.unix_seconds().to_string()));
        fields.insert("to_unix_secs".into(), JsonValue::Number(to.unix_seconds().to_string()));
    }
    JsonValue::Object(fields)
}

fn ecollection_parse_gap(
    (pin, gap): &(fpline_harvest::ecollection::FeedSnapshotCut, fpline_harvest::ecollection::FeedGap),
) -> JsonValue {
    use fpline_harvest::ecollection::FeedGapReason as Reason;
    let reason = match gap.reason {
        Reason::MissingField(field) => format!("missing_field.{field}"),
        Reason::DuplicateField(field) => format!("duplicate_field.{field}"),
        Reason::UnexpectedField => "unexpected_field".into(),
        Reason::InvalidIdentifier => "invalid_identifier".into(),
        Reason::UnknownForm => "unknown_form".into(),
        Reason::InvalidPeriod => "invalid_period".into(),
        Reason::InvalidTimestamp => "invalid_timestamp".into(),
        Reason::InvalidDescriptor => "invalid_descriptor".into(),
        Reason::UnsafeDownloadUrl => "unsafe_download_url".into(),
        Reason::Limit => "limit".into(),
        Reason::DatedAfterCapture => "dated_after_capture".into(),
    };
    JsonValue::Object(BTreeMap::from([
        ("reason".into(), JsonValue::string(reason)),
        ("source_sha256".into(), JsonValue::string(pin.source_sha256.to_hex())),
        ("source_sequence".into(), JsonValue::unsigned(pin.admission_sequence)),
        ("source_record".into(), JsonValue::unsigned(gap.locator.record)),
        ("byte_start".into(), JsonValue::unsigned(gap.locator.bytes.start as u64)),
        ("byte_end".into(), JsonValue::unsigned(gap.locator.bytes.end as u64)),
    ]))
}

fn ecollection_row(row: &fpline_filing::ingest_codec::EcollectionSubmissionSummary) -> (JsonValue, String) {
    use fpline_harvest::ecollection::FeedSourceClass;
    let source_class = match row.source_class {
        FeedSourceClass::Unknown => "unknown",
        FeedSourceClass::Original => "original",
        FeedSourceClass::Amended => "amended",
        FeedSourceClass::Migrated => "migrated",
    };
    let mut human = format!("\n{}  {}  {} {} {}  published {}  seen {}..{}",
        row.filing_id, row.cid, row.form, row.year, row.period, row.published_unix_secs,
        row.first_seen_unix_secs, row.last_seen_unix_secs);
    let documents = row.documents.iter().map(|doc| {
        human.push_str(&format!("\n  {}  {}", doc.kind, doc.url));
        JsonValue::Object(BTreeMap::from([
            ("kind".into(), JsonValue::string(doc.kind)),
            ("name".into(), JsonValue::string(&doc.name)),
            ("url".into(), JsonValue::string(&doc.url)),
            ("byte_start".into(), JsonValue::unsigned(doc.byte_start as u64)),
            ("byte_end".into(), JsonValue::unsigned(doc.byte_end as u64)),
        ]))
    }).collect();
    let number = |n: i64| JsonValue::Number(n.to_string());
    let data = JsonValue::Object(BTreeMap::from([
        ("filing_id".into(), JsonValue::string(&row.filing_id)),
        ("source_class".into(), JsonValue::string(source_class)),
        ("cid".into(), JsonValue::string(&row.cid)),
        ("form".into(), JsonValue::string(row.form)),
        ("year".into(), number(i64::from(row.year))),
        ("period".into(), JsonValue::string(&row.period)),
        ("status".into(), JsonValue::string(&row.status)),
        ("first_seen_unix_secs".into(), number(row.first_seen_unix_secs)),
        ("last_seen_unix_secs".into(), number(row.last_seen_unix_secs)),
        ("published_unix_secs".into(), number(row.published_unix_secs)),
        ("updated_unix_secs".into(), number(row.updated_unix_secs)),
        ("source_sha256".into(), JsonValue::string(&row.source_sha256)),
        ("source_cas_root".into(), JsonValue::string(row.source_witness.to_hex())),
        ("source_sequence".into(), JsonValue::unsigned(row.source_sequence)),
        ("source_retrieved_at_unix_secs".into(), number(row.source_retrieved_at_unix_secs)),
        ("source_record".into(), JsonValue::unsigned(row.source_record)),
        ("evidence_count".into(), JsonValue::unsigned(row.evidence_count as u64)),
        ("eligible_download_count".into(), JsonValue::unsigned(row.eligible_download_count as u64)),
        ("documents".into(), JsonValue::Array(documents)),
    ]));
    (data, human)
}

#[cfg(test)]
mod concept_map_tests {
    use super::{EMBED_CONCEPT_MAPS_TOML, embedded_concept_map};
    use fpline_core::hash::sha256_bytes;
    use fpline_stamp::ConceptMap;

    #[test]
    fn the_default_map_is_the_one_the_filing_spec_pins() {
        for text in EMBED_CONCEPT_MAPS_TOML {
            let pinned = sha256_bytes(text.as_bytes());
            assert_eq!(embedded_concept_map(pinned), text);
            let map = ConceptMap::load(embedded_concept_map(pinned), pinned).expect("stamp loads every embedded map");
            assert!(map.entry_for_line("7c").is_some() && map.entry_for_line("8").is_some());
        }
        // A digest no embedded map has still reaches the loader, which refuses it.
        let unknown = sha256_bytes(b"no such concept map");
        assert!(ConceptMap::load(embedded_concept_map(unknown), unknown).is_err());
    }
}
