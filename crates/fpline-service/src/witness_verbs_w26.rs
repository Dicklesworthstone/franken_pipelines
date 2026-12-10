//! Wave-26 live adapters: `BD-083` (`Page520Snapshot::project` & `compare_frozen_census`),
//! `BD-060`/`BD-076` (`admit_rm26_report` & `WorkpaperManifest::compare_workpaper`),
//! and `BD-072`/`BD-073` (`CandidateIndex::generate` & `fit_em`).
use crate::daemon::{ServiceNode, ServiceReply, optional_opt_str_arg};
use crate::domain_verbs::{decode_hex_bytes, m0_xwalk_policy};
use crate::session::VerifiedSession;
use fpline_claim::{FilingSelection, Projected, QueryCut, ViewContext};
use fpline_core::Digest;
use fpline_crosswalk::candidates as xwc;
use fpline_crosswalk::matching as xwm;
use fpline_envelope::{ExitCode, JsonValue, json};
use fpline_filing::witness_codec as wc;
use fpline_ratebase::capture as rcap;
use fpline_ratebase::census as rc;
use fpline_ratebase::comparison as rcmp;
use fpline_ratebase::kahn::{KahnReceipt, QuantileConvention};
use fpline_ratebase::workpaper as wp;
use fpline_time::Instant;
use fpline_units::rational::format_rational as rat_s;
use std::collections::{BTreeMap, BTreeSet};

fn map_wp_kind(s: &str) -> Result<rcmp::Workpaper, String> {
    match s { "nopr" => Ok(rcmp::Workpaper::Nopr), "final" => Ok(rcmp::Workpaper::Final), _ => Err(format!("invalid workpaper `{s}`")) }
}
fn map_xwm_feat(s: &str) -> Result<xwm::Feature, String> {
    match s {
        "name" => Ok(xwm::Feature::Name), "commodity" => Ok(xwm::Feature::Commodity),
        "states" => Ok(xwm::Feature::States), "counties" => Ok(xwm::Feature::Counties),
        "coordinates" => Ok(xwm::Feature::Coordinates), _ => Err(format!("unknown crosswalk feature `{s}`")),
    }
}
fn xwm_feat_s(f: xwm::Feature) -> &'static str {
    match f { xwm::Feature::Name => "name", xwm::Feature::Commodity => "commodity", xwm::Feature::States => "states", xwm::Feature::Counties => "counties", xwm::Feature::Coordinates => "coordinates" }
}
fn block_reason_s(r: xwc::BlockReason) -> &'static str {
    match r { xwc::BlockReason::SameProfile => "same_profile", xwc::BlockReason::CommodityDisjoint => "commodity_disjoint", xwc::BlockReason::StatesDisjoint => "states_disjoint", xwc::BlockReason::ValidityDisjoint => "validity_disjoint" }
}
fn build_xwc_profile(p: &wc::ParsedCandidateProfile, world: fpline_core::WorldId) -> Result<xwc::CandidateProfile, xwc::CandidateError> {
    let map_set = |a: &wc::ParsedAvail<wc::ParsedComparableSet>| -> Result<xwc::Availability<xwc::ComparableSet>, xwc::CandidateError> {
        match a {
            wc::ParsedAvail::Unavailable(r) => Ok(xwc::Availability::Unavailable(r.clone())),
            wc::ParsedAvail::Available(s) => Ok(xwc::Availability::Available(xwc::ComparableSet::new(s.scheme.clone(), s.members.iter().cloned())?)),
        }
    };
    let name = match &p.name { wc::ParsedAvail::Available(s) => xwc::Availability::Available(s.clone()), wc::ParsedAvail::Unavailable(r) => xwc::Availability::Unavailable(r.clone()) };
    let coordinates = match &p.coordinates {
        wc::ParsedAvail::Unavailable(r) => xwc::Availability::Unavailable(r.clone()),
        wc::ParsedAvail::Available(c) => xwc::Availability::Available(xwc::AngularCoordinates::new(c.reference.clone(), c.lat_microdegrees, c.lon_microdegrees)?),
    };
    xwc::CandidateProfile::new(xwc::ProfileSpec { id: p.id.clone(), world, valid: p.valid, source: p.source, name, commodity: map_set(&p.commodity)?, states: map_set(&p.states)?, counties: map_set(&p.counties)?, coordinates })
}
fn census_result_fields(res: &rc::CensusResult) -> BTreeMap<String, JsonValue> {
    let tally = |t: &rc::CensusTally| JsonValue::Object(BTreeMap::from([("matched".into(), JsonValue::unsigned(t.matched.len() as u64)), ("denominator".into(), JsonValue::unsigned(t.denominator.len() as u64))]));
    BTreeMap::from([
        ("row_count".into(), JsonValue::unsigned(res.rows.len() as u64)), ("filed_arithmetic".into(), tally(&res.filed_arithmetic)),
        ("complete_receipts".into(), tally(&res.complete_receipts)), ("zero_fill_receipts".into(), tally(&res.zero_fill_receipts)),
        ("missing_line_30_count".into(), JsonValue::unsigned(res.missing_line_30.len() as u64)), ("missing_line_32_count".into(), JsonValue::unsigned(res.missing_line_32.len() as u64)),
    ])
}
fn frozen_cmp_json(cmp: &rc::comparison::CensusComparison) -> JsonValue {
    let ks = |set: &BTreeSet<rc::CensusKey>| JsonValue::Array(set.iter().map(|k| JsonValue::string(format!("{}:{}", k.cid.as_str(), k.year))).collect());
    let pair = |(m, d): (usize, usize)| JsonValue::Object(BTreeMap::from([("matched".into(), JsonValue::unsigned(m as u64)), ("denominator".into(), JsonValue::unsigned(d as u64))]));
    JsonValue::Object(BTreeMap::from([
        ("manifest".into(), JsonValue::string(cmp.manifest.to_hex())), ("same_inputs".into(), JsonValue::Bool(cmp.same_inputs)),
        ("agrees_frozen_2021_2025".into(), JsonValue::Bool(cmp.agrees())),
        ("measured_filed_arithmetic".into(), pair(cmp.measured.filed_arithmetic)), ("measured_complete_receipts".into(), pair(cmp.measured.complete_receipts)),
        ("measured_zero_fill_receipts".into(), pair(cmp.measured.zero_fill_receipts)), ("missing_line_30".into(), JsonValue::unsigned(cmp.measured.missing_line_30 as u64)),
        ("missing_line_32".into(), JsonValue::unsigned(cmp.measured.missing_line_32 as u64)), ("missing".into(), ks(&cmp.missing)),
        ("unexpected".into(), ks(&cmp.unexpected)), ("changed".into(), ks(&cmp.changed)), ("outside_period".into(), ks(&cmp.outside_period)),
    ]))
}
fn build_frozen_panel(spec: &wc::ParsedFrozenCensusPanelSpec) -> Result<rc::comparison::FrozenCensusPanel, String> {
    let mut rows = BTreeMap::new();
    for r in &spec.rows {
        let key = rc::CensusKey { cid: r.key.cid.clone(), year: r.key.year, system: r.key.system.clone() };
        let receipts_state = match r.receipts_state.as_str() { "positive" => rc::ReceiptsState::Positive, "missing" => rc::ReceiptsState::Missing, "nonpositive" => rc::ReceiptsState::Nonpositive, o => return Err(format!("invalid receipts_state `{o}`")) };
        rows.insert(key, rc::comparison::ExpectedCensusRow { filing_id: r.filing_id.clone(), published: r.published, source: r.source, receipts_state, present_30_32_34: r.present_30_32_34, filed_arithmetic: r.filed_arithmetic, complete_receipts: r.complete_receipts, zero_fill_receipts: r.zero_fill_receipts });
    }
    Ok(rc::comparison::FrozenCensusPanel { manifest: spec.manifest, pins: rc::CensusPins { snapshot: spec.snapshot, linkbase: spec.linkbase, tolerance_row: spec.tolerance_row }, cut: spec.cut, rows })
}

impl ServiceNode {
    pub(crate) fn compare_receipt_against_manifest(
        &self, s: &VerifiedSession, verb: &str, store: &wc::AdmittedWitnessStore, manifest_id: &str,
        args: &BTreeMap<String, JsonValue>, receipt: &KahnReceipt,
    ) -> Result<JsonValue, ServiceReply> {
        let mspec = store.workpaper_manifest(manifest_id).map_err(|e| self.w_err(s, "CELL-SCR", verb, e, false))?;
        let wp_kind = map_wp_kind(&mspec.workpaper).map_err(|m| self.w_usage(s, "CELL-SCR", verb, "InvalidManifestWorkpaper", m))?;
        let wb_hex = optional_opt_str_arg(args, "workbook_hex").map_err(|m| self.w_usage(s, "CELL-SCR", verb, "InvalidWorkbookHex", m))?
            .ok_or_else(|| self.w_usage(s, "CELL-SCR", verb, "MissingWorkbookHex", "manifest comparison requires --workbook-hex."))?;
        let wb_bytes = decode_hex_bytes(&wb_hex).ok_or_else(|| self.w_usage(s, "CELL-SCR", verb, "InvalidWorkbookHex", "workbook_hex must be valid hex"))?;
        let rows = mspec.rows.iter().map(|r| rcmp::ExpectedRow { cid: r.cid.clone(), base_barrel_miles: r.base_barrel_miles, retained: r.retained }).collect();
        let manifest = rcmp::WorkpaperManifest::new(wp_kind, mspec.workbook_blake3, mspec.extracted_input_digest, rows)
            .map_err(|e| self.w_code(s, "CELL-SCR", verb, Some(270), "ManifestInvalid", format!("{e:?}")))?;
        let cmp = rcmp::compare_workpaper(&manifest, &wb_bytes, receipt)
            .map_err(|e| self.w_code(s, "CELL-SCR", verb, Some(270), "ManifestReplayMismatch", format!("{e:?}")))?;
        Ok(JsonValue::Object(BTreeMap::from([
            ("engine".into(), JsonValue::string("fpline-ratebase::comparison::compare_workpaper")),
            ("accession".into(), JsonValue::string(cmp.workpaper().accession())),
            ("answer_cell".into(), JsonValue::string(cmp.workpaper().answer_cell())),
            ("workbook_blake3".into(), JsonValue::string(cmp.workbook_blake3().to_hex())),
            ("input_digest".into(), JsonValue::string(cmp.input_digest().to_hex())),
            ("receipt_digest".into(), JsonValue::string(cmp.receipt_digest().to_hex())),
            ("observed_pp".into(), JsonValue::string(format!("{:.12}", cmp.observed_pp().get()))),
            ("signed_residual_pp".into(), JsonValue::string(format!("{:.12}", cmp.signed_residual_pp().get()))),
            ("observed_display".into(), JsonValue::string(cmp.observed_display())),
            ("published_display".into(), JsonValue::string(cmp.workpaper().published_display())),
            ("within_tolerance".into(), JsonValue::Bool(cmp.within_tolerance())),
            ("agrees".into(), JsonValue::Bool(cmp.agrees())),
        ])))
    }

    pub(crate) fn compare_inline_filings_against_panel(
        &self, s: &VerifiedSession, verb: &str, args: &BTreeMap<String, JsonValue>,
        filings: &[rc::Page520Filing], cut: Instant, pins: rc::CensusPins, panel_id: &str,
    ) -> Result<JsonValue, ServiceReply> {
        let (_, fil_seq, _, _) = self.resolve_witness_cut(s, "CELL-SCR", verb, args)?;
        let store = self.replay_witness_store(s, verb, Some(fil_seq))?;
        let pspec = store.frozen_census_panel(panel_id).map_err(|e| self.w_err(s, "CELL-SCR", verb, e, false))?;
        let panel = build_frozen_panel(pspec).map_err(|m| self.w_usage(s, "CELL-SCR", verb, "InvalidFrozenPanel", m))?;
        let cmp = rc::comparison::compare_frozen_census(filings, cut, pins, &panel)
            .map_err(|e| self.w_code(s, "CELL-SCR", verb, Some(101), "FrozenCensusRefused", format!("{e:?}")))?;
        Ok(frozen_cmp_json(&cmp))
    }

    pub(crate) fn run_admitted_page520_census_screen(&self, s: &VerifiedSession, args: &BTreeMap<String, JsonValue>, verb: &str) -> ServiceReply {
        self.run_admitted_page520_inner(s, args, verb).unwrap_or_else(|r| r)
    }
    fn run_admitted_page520_inner(&self, s: &VerifiedSession, args: &BTreeMap<String, JsonValue>, verb: &str) -> Result<ServiceReply, ServiceReply> {
        let cid = optional_opt_str_arg(args, "census_id").map_err(|m| self.w_usage(s, "CELL-SCR", verb, "InvalidCensusId", m))?.ok_or_else(|| self.w_usage(s, "CELL-SCR", verb, "MissingCensusId", "missing census_id"))?;
        let panel_id = optional_opt_str_arg(args, "panel_id").map_err(|m| self.w_usage(s, "CELL-SCR", verb, "InvalidPanelId", m))?;
        let (aid, fil_seq, cut, _) = self.resolve_witness_cut(s, "CELL-SCR", verb, args)?;
        let store = self.replay_witness_store(s, verb, Some(fil_seq))?;
        let spec = store.page520_census(&cid).map_err(|e| self.w_err(s, "CELL-SCR", verb, e, false))?;
        let (viewer, usage, policy) = self.resolve_cut_and_view(&store, s, "CELL-SCR", verb, args, "internal-page520-census", false, &cut)?;
        let vctx = ViewContext { viewer: &viewer, policy, usage: &usage };
        let hist = store.build_filing_history(spec.decision.clone(), &spec.scope_tag).map_err(|e| self.w_err(s, "CELL-SCR", verb, e, false))?;
        let mut roster = Vec::with_capacity(spec.roster.len());
        let mut proj_opt = |opt: &Option<wc::ParsedFilingBinding>| -> Result<Option<FilingSelection>, ServiceReply> {
            let Some(b) = opt else { return Ok(None); };
            let p = wc::AdmittedWitnessStore::project_filing_binding(&hist, b.cell.clone(), b.extraction.clone(), spec.vintage_policy.clone(), cut.clone(), b.read_mode, b.require_fact.clone(), &vctx)
                .map_err(|e| self.w_err(s, "CELL-SCR", verb, e.into(), false))?;
            Ok(Some(self.unwrap_proj(s, "CELL-SCR", verb, p, |e| e.refusal_code())?))
        };
        for row in &spec.roster {
            roster.push(rc::source::Page520Selections {
                key: rc::CensusKey { cid: row.key.cid.clone(), year: row.key.year, system: row.key.system.clone() },
                filing_id: row.filing_id.clone(), published: row.published, source: row.source,
                receipts_16: proj_opt(&row.receipts_16)?, deliveries_30: proj_opt(&row.deliveries_30)?,
                lauf_32: proj_opt(&row.lauf_32)?, filed_total_34: proj_opt(&row.filed_total_34)?,
            });
        }
        let pins = rc::CensusPins { snapshot: spec.snapshot, linkbase: spec.linkbase, tolerance_row: spec.tolerance_row };
        let snap = rc::source::Page520Snapshot {
            pins, cut: cut.clone(), decision: spec.decision.clone(), read_mode: spec.read_mode,
            concepts: rc::source::Page520Concepts { receipts_16: spec.receipts_16_qname.clone(), deliveries_30: spec.deliveries_30_qname.clone(), lauf_32: spec.lauf_32_qname.clone(), filed_total_34: spec.filed_total_34_qname.clone() },
            system_axis: spec.system_axis.clone(), members: spec.members.clone(), totals: spec.totals.clone(),
            basis: spec.basis.clone(), minutes_east_of_utc: spec.minutes_east_of_utc, restrictions: spec.restrictions.clone(), roster,
        };
        let proj = snap.project(&spec.sender, &vctx).map_err(|e| self.w_err(s, "CELL-SCR", verb, e.into(), false))?;
        let res = match proj {
            Projected::Value(Ok(r)) => r,
            Projected::Value(Err(e)) => return Err(self.w_code(s, "CELL-SCR", verb, Some(270), "SourceCensusRefused", format!("{e:?}"))),
            Projected::Denied(r) => return Err(self.w_code(s, "CELL-SCR", verb, Some(r.refusal_code()), "DisclosureRefused", format!("{r:?}"))),
            Projected::NotFound => return Err(self.w_code(s, "CELL-SCR", verb, Some(270), "CensusNotFound", "census snapshot unavailable or exceeds cap")),
        };
        let mut data = census_result_fields(&res);
        data.insert("recipe".into(), JsonValue::string("census"));
        data.insert("engine".into(), JsonValue::string("fpline-ratebase::census::source::Page520Snapshot::project"));
        data.insert("cut_anchor_id".into(), JsonValue::string(&aid));
        if let Some(pid) = panel_id.as_deref() {
            let pspec = store.frozen_census_panel(pid).map_err(|e| self.w_err(s, "CELL-SCR", verb, e, false))?;
            let panel = build_frozen_panel(pspec).map_err(|m| self.w_usage(s, "CELL-SCR", verb, "InvalidFrozenPanel", m))?;
            let filings: Vec<_> = res.rows.values().map(|r| r.filing.clone()).collect();
            let cmp = rc::comparison::compare_frozen_census(&filings, cut.at(), pins, &panel)
                .map_err(|e| self.w_code(s, "CELL-SCR", verb, Some(101), "FrozenCensusRefused", format!("{e:?}")))?;
            data.insert("frozen_comparison".into(), frozen_cmp_json(&cmp));
        }
        Ok(self.reply_ok(verb, Some(aid), data, format!("admitted page 520 census: {} rows", res.rows.len())))
    }

    pub(crate) fn run_rm26_report_screen(&self, s: &VerifiedSession, args: &BTreeMap<String, JsonValue>, verb: &str) -> ServiceReply {
        self.run_rm26_report_inner(s, args, verb).unwrap_or_else(|r| r)
    }
    fn run_rm26_report_inner(&self, s: &VerifiedSession, args: &BTreeMap<String, JsonValue>, verb: &str) -> Result<ServiceReply, ServiceReply> {
        let mid = optional_opt_str_arg(args, "manifest_id").map_err(|m| self.w_usage(s, "CELL-SCR", verb, "InvalidManifestId", m))?.ok_or_else(|| self.w_usage(s, "CELL-SCR", verb, "MissingManifestId", "rm26_report requires --manifest-id."))?;
        let raw_report = optional_opt_str_arg(args, "rm26_report_json").map_err(|m| self.w_usage(s, "CELL-SCR", verb, "InvalidRm26Report", m))?.ok_or_else(|| self.w_usage(s, "CELL-SCR", verb, "MissingRm26Report", "rm26_report requires --rm26-report-json."))?;
        let (aid, fil_seq, cut, _) = self.resolve_witness_cut(s, "CELL-SCR", verb, args)?;
        let store = self.replay_witness_store(s, verb, Some(fil_seq))?;
        let mspec = store.workpaper_manifest(&mid).map_err(|e| self.w_err(s, "CELL-SCR", verb, e, false))?;
        let meta = mspec.rm26.as_ref().ok_or_else(|| self.w_usage(s, "CELL-SCR", verb, "MissingRm26Meta", "workpaper_manifest lacks rm26 admission metadata"))?;
        let review = map_wp_kind(&mspec.workpaper).map_err(|m| self.w_usage(s, "CELL-SCR", verb, "InvalidManifestWorkpaper", m))?;
        let (viewer, usage, policy) = self.resolve_cut_and_view(&store, s, "CELL-SCR", verb, args, "internal-rm26-report", false, &cut)?;
        let vctx = ViewContext { viewer: &viewer, policy, usage: &usage };
        let we = |e: wp::WorkpaperError| self.w_code(s, "CELL-SCR", verb, e.refusal_code(), "Rm26ReportRefused", e);
        let map_src = |id: &wc::ParsedWorkpaperSourceId| match id {
            wc::ParsedWorkpaperSourceId::Workbook => wp::WorkpaperSourceId::Workbook,
            wc::ParsedWorkpaperSourceId::Mapping => wp::WorkpaperSourceId::Mapping,
            wc::ParsedWorkpaperSourceId::Accession(a) => wp::WorkpaperSourceId::Accession(a.clone()),
            wc::ParsedWorkpaperSourceId::PpiSeries(p) => wp::WorkpaperSourceId::PpiSeries(p.clone()),
        };
        let mut sources = BTreeMap::new();
        for (sid, adm) in &meta.sources { sources.insert(map_src(sid), adm.clone()); }
        let exclusions = meta.exclusions.iter().map(|r| match &r.disposition {
            wc::ParsedWorkpaperDisposition::Excluded { reason, evidence } => Ok(wp::WorkpaperRow {
                cid: wp::WorkbookText::new(wp::WorkbookCell::new(&r.cid.sheet, &r.cid.a1)?, &r.cid.raw)?,
                disposition: wp::WorkpaperDisposition::Excluded { reason: wp::WorkbookText::new(wp::WorkbookCell::new(&reason.sheet, &reason.a1)?, &reason.raw)?, evidence: evidence.iter().map(map_src).collect() },
            }),
            wc::ParsedWorkpaperDisposition::Eligible { .. } => Err(wp::WorkpaperError::CohortMismatch),
        }).collect::<Result<Vec<_>, _>>().map_err(&we)?;
        let input = rcap::Rm26Admission {
            review, report_digest: meta.report_digest, map_sha256: meta.map_sha256, mapping_digest: meta.mapping_digest,
            source_sha256: meta.source_sha256, world: meta.world.clone(), cut: cut.clone(), vintage: meta.vintage.clone(),
            publication_time: meta.publication_time, admission: meta.admission.clone(), sources, barrel_mile_basis: meta.barrel_mile_basis.clone(),
            declared_cids: meta.declared_cids.clone(), exclusions,
            quantile_convention: if meta.quantile_convention == "type6" { QuantileConvention::Type6 } else { QuantileConvention::Type7 },
        };
        let workpaper = rcap::admit_rm26_report(raw_report.as_bytes(), input).map_err(&we)?;
        let calc = self.unwrap_proj(s, "CELL-SCR", verb, workpaper.project(&mspec.sender, &vctx).map_err(|e| self.w_err(s, "CELL-SCR", verb, e.into(), false))?, wp::WorkpaperError::refusal_code)?;
        let view = self.unwrap_proj(s, "CELL-SCR", verb, calc.project(&vctx).map_err(|e| self.w_err(s, "CELL-SCR", verb, e.into(), false))?, wp::WorkpaperError::refusal_code)?;
        let rec = view.receipt();
        let mut data = BTreeMap::from([
            ("recipe".into(), JsonValue::string("rm26_report")), ("engine".into(), JsonValue::string("fpline-ratebase::capture::admit_rm26_report")),
            ("cut_anchor_id".into(), JsonValue::string(&aid)), ("accession".into(), JsonValue::string(review.accession())),
            ("eligible_count".into(), JsonValue::unsigned(rec.eligible_count() as u64)), ("retained_count".into(), JsonValue::unsigned(rec.retained_count() as u64)),
            ("differential_pp".into(), JsonValue::string(format!("{:.12}", rec.differential_pp().get()))), ("kahn_receipt_digest".into(), JsonValue::string(rec.digest().to_hex())),
        ]);
        if args.get("workbook_hex").is_some_and(|v| !matches!(v, JsonValue::Null)) {
            data.insert("manifest_comparison".into(), self.compare_receipt_against_manifest(s, verb, &store, &mid, args, rec)?);
        }
        Ok(self.reply_ok(verb, Some(aid), data, format!("rm26_report {}: diff_pp={:.6}", review.accession(), rec.differential_pp().get())))
    }

    pub(crate) fn run_crosswalk_candidates_screen(&self, s: &VerifiedSession, args: &BTreeMap<String, JsonValue>, verb: &str) -> ServiceReply {
        self.run_crosswalk_candidates_inner(s, args, verb).unwrap_or_else(|r| r)
    }
    fn run_crosswalk_candidates_inner(&self, s: &VerifiedSession, args: &BTreeMap<String, JsonValue>, verb: &str) -> Result<ServiceReply, ServiceReply> {
        let raw_bytes = match args.get("crosswalk_json").or_else(|| args.get("request")) {
            Some(JsonValue::String(st)) => st.as_bytes().to_vec(),
            Some(v @ JsonValue::Object(_)) => json::encode(v).map_err(|e| self.w_usage(s, "CELL-SCR", verb, "InvalidCrosswalkRequest", e))?,
            _ => return Err(self.w_usage(s, "CELL-SCR", verb, "MissingCrosswalkRequest", "crosswalk_candidates requires --crosswalk-json or --request object.")),
        };
        let req = wc::decode_crosswalk_candidates_json(&raw_bytes).map_err(|e| self.w_err(s, "CELL-SCR", verb, e, true))?;
        let ce = |e: xwc::CandidateError| self.w_code(s, "CELL-SCR", verb, Some(201), "CrosswalkCandidateRefused", e);
        let world = self.sessions.active_world().clone();
        let names = m0_xwalk_policy().map_err(|m| self.w_code(s, "CELL-SCR", verb, Some(542), "PolicyInitFailed", m))?;
        let tol = xwc::AngularTolerance::new(req.policy.lat_tol_microdegrees, req.policy.lon_tol_microdegrees).map_err(&ce)?;
        let policy = xwc::ComparisonPolicy::from_admitted(req.policy.id, req.policy.source, names, req.policy.state_threshold, req.policy.county_threshold, req.policy.coordinate_reference, tol).map_err(&ce)?;
        let profiles = req.universe.iter().map(|p| build_xwc_profile(p, world.clone())).collect::<Result<Vec<_>, _>>().map_err(&ce)?;
        let query = build_xwc_profile(&req.query, world.clone()).map_err(&ce)?;
        let index = xwc::CandidateIndex::new(world, profiles).map_err(&ce)?;
        let receipt = index.generate(&query, &policy).map_err(&ce)?;
        let pairs: Vec<JsonValue> = receipt.pairs().iter().map(|pair| {
            let comps: BTreeMap<String, JsonValue> = pair.comparisons().iter().map(|(&f, c)| (xwm_feat_s(f).into(), match c { xwm::Comparison::Agree => JsonValue::string("agree"), xwm::Comparison::Disagree => JsonValue::string("disagree"), xwm::Comparison::Unavailable(r) => JsonValue::string(format!("unavailable:{}", r.as_str())) })).collect();
            let details: BTreeMap<String, JsonValue> = pair.details().iter().map(|(&f, d)| (xwm_feat_s(f).into(), match d {
                xwc::ComparisonDetail::Names { query, candidate } => JsonValue::Object(BTreeMap::from([("kind".into(), JsonValue::string("names")), ("query".into(), JsonValue::string(query.canonical())), ("candidate".into(), JsonValue::string(candidate.canonical()))])),
                xwc::ComparisonDetail::SetOverlap { scheme, intersection, union, jaccard } => JsonValue::Object(BTreeMap::from([("kind".into(), JsonValue::string("set_overlap")), ("scheme".into(), JsonValue::string(scheme.as_str())), ("intersection".into(), JsonValue::unsigned(*intersection as u64)), ("union".into(), JsonValue::unsigned(*union as u64)), ("jaccard".into(), JsonValue::string(rat_s(*jaccard)))])),
                xwc::ComparisonDetail::AngularCoordinates { reference, latitude_delta_microdegrees, longitude_delta_microdegrees } => JsonValue::Object(BTreeMap::from([("kind".into(), JsonValue::string("angular_coordinates")), ("reference".into(), JsonValue::string(reference.as_str())), ("lat_delta_microdegrees".into(), JsonValue::unsigned(u64::from(*latitude_delta_microdegrees))), ("lon_delta_microdegrees".into(), JsonValue::unsigned(u64::from(*longitude_delta_microdegrees)))])),
                xwc::ComparisonDetail::Unavailable { reason, .. } => JsonValue::Object(BTreeMap::from([("kind".into(), JsonValue::string("unavailable")), ("reason".into(), JsonValue::string(format!("{reason:?}")))])),
            })).collect();
            JsonValue::Object(BTreeMap::from([("candidate_id".into(), JsonValue::string(pair.candidate_id().as_str())), ("pair_digest".into(), JsonValue::string(pair.digest().to_hex())), ("comparisons".into(), JsonValue::Object(comps)), ("details".into(), JsonValue::Object(details))]))
        }).collect();
        let blocked: Vec<JsonValue> = receipt.blocked().iter().map(|b| JsonValue::Object(BTreeMap::from([("id".into(), JsonValue::string(b.id().as_str())), ("causes".into(), JsonValue::Array(b.causes().iter().map(|c| JsonValue::string(block_reason_s(*c))).collect()))]))).collect();
        let data = BTreeMap::from([
            ("recipe".into(), JsonValue::string("crosswalk_candidates")), ("engine".into(), JsonValue::string("fpline-crosswalk::candidates::CandidateIndex::generate")),
            ("universe_digest".into(), JsonValue::string(receipt.universe_digest().to_hex())), ("query_digest".into(), JsonValue::string(receipt.query_digest().to_hex())),
            ("policy_digest".into(), JsonValue::string(receipt.policy_digest().to_hex())), ("receipt_digest".into(), JsonValue::string(receipt.digest().to_hex())),
            ("total_count".into(), JsonValue::unsigned(receipt.total_count() as u64)), ("pair_count".into(), JsonValue::unsigned(pairs.len() as u64)),
            ("blocked_count".into(), JsonValue::unsigned(blocked.len() as u64)), ("pairs".into(), JsonValue::Array(pairs)), ("blocked".into(), JsonValue::Array(blocked)),
        ]);
        Ok(self.reply_ok_latest(verb, data, format!("crosswalk_candidates: pairs={} blocked={}", receipt.pairs().len(), receipt.blocked().len())))
    }

    pub(crate) fn run_crosswalk_em_screen(&self, s: &VerifiedSession, args: &BTreeMap<String, JsonValue>, verb: &str) -> ServiceReply {
        self.run_crosswalk_em_inner(s, args, verb).unwrap_or_else(|r| r)
    }
    fn run_crosswalk_em_inner(&self, s: &VerifiedSession, args: &BTreeMap<String, JsonValue>, verb: &str) -> Result<ServiceReply, ServiceReply> {
        let raw_bytes = match args.get("crosswalk_json").or_else(|| args.get("request")) {
            Some(JsonValue::String(st)) => st.as_bytes().to_vec(),
            Some(v @ JsonValue::Object(_)) => json::encode(v).map_err(|e| self.w_usage(s, "CELL-SCR", verb, "InvalidCrosswalkEmRequest", e))?,
            _ => return Err(self.w_usage(s, "CELL-SCR", verb, "MissingCrosswalkEmRequest", "crosswalk_em requires --crosswalk-json or --request object.")),
        };
        let req = wc::decode_crosswalk_em_json(&raw_bytes).map_err(|e| self.w_err(s, "CELL-SCR", verb, e, true))?;
        let me = |e: xwm::MatchError| self.w_code(s, "CELL-SCR", verb, Some(201), "CrosswalkEmRefused", e);
        let mut params = Vec::with_capacity(req.parameters.len());
        for p in &req.parameters {
            let f = map_xwm_feat(&p.feature).map_err(|m| self.w_usage(s, "CELL-SCR", verb, "InvalidFeature", m))?;
            params.push(xwm::FeatureParameters::new(f, p.m, p.u).map_err(&me)?);
        }
        let computed_pin = xwm::FsModel::parameter_digest(req.prior, &params).map_err(&me)?;
        let binding = xwm::ModelBinding { source: req.source, registry: req.registry, model: req.model_pin.unwrap_or(computed_pin) };
        let initial = xwm::FsModel::new(req.prior, params, binding).map_err(&me)?;
        let mut obs = Vec::with_capacity(req.observations.len());
        for o in &req.observations {
            let mut cm = BTreeMap::new();
            for (fk, fv) in &o.comparisons {
                let f = map_xwm_feat(fk).map_err(|m| self.w_usage(s, "CELL-SCR", verb, "InvalidFeature", m))?;
                let c = match fv { wc::ParsedEmComp::Agree => xwm::Comparison::Agree, wc::ParsedEmComp::Disagree => xwm::Comparison::Disagree, wc::ParsedEmComp::Unavailable(r) => xwm::Comparison::Unavailable(r.clone()) };
                cm.insert(f, c);
            }
            obs.push(xwm::EmObservation::new(o.candidate_input, cm).map_err(&me)?);
        }
        let policy = xwm::EmPolicy::new(req.max_iterations, req.max_parameter_change).map_err(&me)?;
        let fit = xwm::fit_em(&initial, obs, policy).map_err(&me)?;
        let status_s = match fit.status() { xwm::EmStatus::Converged => "converged", xwm::EmStatus::IterationLimit => "iteration_limit" };
        let fitted_params: BTreeMap<String, JsonValue> = fit.model().parameters().iter().map(|(&f, fp)| (xwm_feat_s(f).into(), JsonValue::Object(BTreeMap::from([("m".into(), JsonValue::string(format!("{:.12}", fp.m().get()))), ("u".into(), JsonValue::string(format!("{:.12}", fp.u().get())))])))).collect();
        let data = BTreeMap::from([
            ("recipe".into(), JsonValue::string("crosswalk_em")), ("engine".into(), JsonValue::string("fpline-crosswalk::matching::fit_em")),
            ("status".into(), JsonValue::string(status_s)), ("iterations".into(), JsonValue::unsigned(fit.steps().len() as u64)),
            ("initial_model_digest".into(), JsonValue::string(fit.initial_model_digest().to_hex())), ("fitted_model_digest".into(), JsonValue::string(fit.model().digest().to_hex())),
            ("fit_digest".into(), JsonValue::string(fit.digest().to_hex())), ("input_digest".into(), JsonValue::string(fit.input_digest().to_hex())),
            ("prior".into(), JsonValue::string(format!("{:.12}", fit.model().prior().get()))), ("parameters".into(), JsonValue::Object(fitted_params)),
        ]);
        Ok(self.reply_ok_latest(verb, data, format!("crosswalk_em: status={status_s} iterations={}", fit.steps().len())))
    }
}
