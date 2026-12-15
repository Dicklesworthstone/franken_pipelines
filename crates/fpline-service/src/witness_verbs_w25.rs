//! Wave-25 live adapters: `BD-077` (`lineage_kahn`), `BD-076` (`KahnOracle::compare_workpaper`),
//! `BD-080` (`keystone` year/panel), `BD-411`/`BD-084` Comparison C CER, `BD-079` (`tariff_pct`), and `BD-039` (`forecast_score`).
mod lineage;

use crate::daemon::{ServiceNode, ServiceReply, optional_bool_arg, optional_opt_str_arg};
use crate::session::VerifiedSession;
use crate::witness_verbs::parse_int_arg;
use fpline_claim::boundary_coverage as bc;
use fpline_claim::filing_quarters::{FilingQuarterContract, FilingQuarterInputs, FilingQuarterRequest};
use fpline_claim::{FilingHistory, FilingSelection, FilingVintage, QueryCut, ViewContext};
use fpline_core::{CanonicalF64, Digest};
use fpline_envelope::{ExitCode, JsonValue};
use fpline_filing::{score_codec as sc, witness_codec as wc};
use fpline_forecast as ff;
use fpline_ratebase::kahn::{KahnInput, KahnRow, QuantileConvention};
use fpline_ratebase::lineage as lin;
use fpline_ratebase::oracle as ko;
use fpline_ratebase::workpaper as wp;
use fpline_regscreen::cross_schedule_fuel as csf;
use fpline_regscreen::keystone as ks;
use fpline_regscreen::multiplier as mul;
use fpline_tariff::pct as tpct;
use fpline_time::Instant;
use fpline_units::Rational;
use std::collections::BTreeMap;

use fpline_envelope::wire_args::{opt_str_field, opt_usize_field, parse_f64_val, parse_opt_i128_arg};
use fpline_units::rational::format_rational as rat_s;
fn opt_rat(r: Option<Rational>) -> JsonValue { r.map_or(JsonValue::Null, |v| JsonValue::string(rat_s(v))) }
fn f12(v: f64) -> JsonValue { JsonValue::string(format!("{v:.12}")) }
fn qconv(s: &str) -> Result<QuantileConvention, String> { match s { "type7" => Ok(QuantileConvention::Type7), "type6" => Ok(QuantileConvention::Type6), _ => Err(format!("unknown quantile convention `{s}`")) } }
fn map_cer_cause(s: &str) -> Result<csf::CerExplanationCause, String> { match s { "calendar_convention" => Ok(csf::CerExplanationCause::CalendarConvention), "entity_convention" => Ok(csf::CerExplanationCause::EntityConvention), "monchy_2020_exception" => Ok(csf::CerExplanationCause::Monchy2020Exception), _ => Err(format!("unknown cer explanation cause `{s}`")) } }
fn map_lin_op(o: wc::ParsedLineageOperand) -> lin::Operand { match o { wc::ParsedLineageOperand::BaseCost => lin::Operand::BaseCost, wc::ParsedLineageOperand::EndCost => lin::Operand::EndCost, wc::ParsedLineageOperand::BaseBarrelMiles => lin::Operand::BaseBarrelMiles, wc::ParsedLineageOperand::EndBarrelMiles => lin::Operand::EndBarrelMiles } }
fn lin_op_s(o: lin::Operand) -> &'static str { match o { lin::Operand::BaseCost => "base_cost", lin::Operand::EndCost => "end_cost", lin::Operand::BaseBarrelMiles => "base_barrel_miles", lin::Operand::EndBarrelMiles => "end_barrel_miles" } }
fn build_fact_req(r: &wc::ParsedLineageFactReq, sels: &BTreeMap<fpline_claim::FilingFactId, FilingSelection>) -> lin::FactRequirement {
    let selection_digest = r.selection_digest.unwrap_or_else(|| sels.get(&r.fact_id).map_or(Digest::from_bytes([0xff; 32]), FilingSelection::selection_digest));
    let reporting_scope = r.reporting_scope.clone().unwrap_or_else(|| sels.get(&r.fact_id).map_or_else(|| r.filing_id.clone(), |sel| sel.fact().reporting_scope().clone()));
    lin::FactRequirement { fact_id: r.fact_id.clone(), selection_digest, key: r.key.clone(), filing_id: r.filing_id.clone(), publication_time: r.publication_time, source: r.source.clone(), extraction: r.extraction.clone(), policy: r.policy.clone(), reporting_scope, lexical_scale: r.lexical_scale, source_scale: r.source_scale, reporting_scale: r.reporting_scale }
}
fn ks_cmp_json(c: &ks::VolumeComparison) -> BTreeMap<String, JsonValue> {
    let (an, ad) = c.absolute_relative_residual();
    BTreeMap::from([("year".into(), JsonValue::Number(c.year.to_string())), ("row_count".into(), JsonValue::unsigned(c.rows.len() as u64)), ("cubic_metres_exact".into(), JsonValue::string(rat_s(c.cubic_metres))), ("cer_barrels_exact".into(), JsonValue::string(rat_s(c.cer_barrels))), ("filed_barrels_exact".into(), JsonValue::string(rat_s(c.filed_barrels))), ("signed_relative_residual_exact".into(), JsonValue::string(rat_s(c.signed_relative_residual))), ("abs_relative_residual_exact".into(), JsonValue::string(format!("{an}/{ad}"))), ("within_one_percent".into(), JsonValue::Bool(c.within_one_percent))])
}
fn parse_cf64_val(v: &JsonValue, label: &str) -> Result<CanonicalF64, String> { CanonicalF64::new(parse_f64_val(v, label)?).map_err(|e| format!("{label}: {e}")) }
fn cf64(v: f64) -> Result<CanonicalF64, String> { CanonicalF64::new(v).map_err(|e| e.to_string()) }
fn tv(sp: &ff::QuantitySpace, v: f64) -> Result<ff::TargetValue, String> { Ok(ff::TargetValue::new(sp.clone(), cf64(v)?)) }
fn pr(v: f64) -> Result<ff::Probability, String> { ff::Probability::new(cf64(v)?).map_err(|e| e.to_string()) }
fn pw(v: f64) -> Result<ff::PositiveWeight, String> { ff::PositiveWeight::new(cf64(v)?).map_err(|e| e.to_string()) }
fn contrast_json(c: &ff::ScoreContrast) -> JsonValue {
    let opt = |v: Option<CanonicalF64>| v.map_or(JsonValue::Null, |x| f12(x.get()));
    let (dec, why) = match c.decision { ff::ContrastDecision::CandidateBetter => ("candidate_better", None), ff::ContrastDecision::ReferenceBetter => ("reference_better", None), ff::ContrastDecision::Withheld { reason } => ("withheld", Some(reason)) };
    JsonValue::Object(BTreeMap::from([("decision".into(), JsonValue::string(dec)), ("withheld_reason".into(), why.map_or(JsonValue::Null, JsonValue::string)), ("nominal_lead".into(), opt(c.nominal_lead)), ("combined_error".into(), f12(c.combined_error.get())), ("lower_gap".into(), opt(c.lower_gap)), ("upper_gap".into(), opt(c.upper_gap)), ("threshold".into(), f12(c.threshold.get()))]))
}
fn build_mix(sp: &ff::QuantitySpace, comps: Vec<sc::ParsedMixtureComp>) -> Result<ff::GaussianMixture, String> {
    let se = |e: ff::ScoreError| e.to_string();
    let (mut cs, mut ws) = (Vec::with_capacity(comps.len()), Vec::with_capacity(comps.len()));
    for c in comps {
        match c {
            sc::ParsedMixtureComp::Atom { value, weight } => { cs.push(ff::MixtureComponent::Atom(tv(sp, value)?)); ws.push(pw(weight)?); }
            sc::ParsedMixtureComp::Gaussian { mean, std_dev, weight } => { cs.push(ff::MixtureComponent::Gaussian(ff::Gaussian::new(tv(sp, mean)?, ff::TargetScale::new(tv(sp, std_dev)?).map_err(se)?).map_err(se)?)); ws.push(pw(weight)?); }
        }
    }
    ff::GaussianMixture::new(cs, ws).map_err(se)
}
fn eval_score_entry(m: &BTreeMap<String, JsonValue>) -> Result<(ff::Score, Option<bool>), String> {
    let raw = fpline_envelope::json::encode(&JsonValue::Object(m.clone())).map_err(|e| e.to_string())?;
    let se = |e: ff::ScoreError| e.to_string();
    match sc::decode_score_spec_json(&raw)? {
        sc::ParsedScoreSpec::GaussianCrps { quantity, unit, mean, std_dev, outcome } => { let sp = ff::QuantitySpace::new(&quantity, &unit).map_err(se)?; Ok((ff::Gaussian::new(tv(&sp, mean)?, ff::TargetScale::new(tv(&sp, std_dev)?).map_err(se)?).map_err(se)?.crps(&tv(&sp, outcome)?).map_err(se)?, None)) }
        sc::ParsedScoreSpec::GaussianLog { quantity, unit, mean, std_dev, outcome } => { let sp = ff::QuantitySpace::new(&quantity, &unit).map_err(se)?; Ok((ff::Gaussian::new(tv(&sp, mean)?, ff::TargetScale::new(tv(&sp, std_dev)?).map_err(se)?).map_err(se)?.log_score(&tv(&sp, outcome)?).map_err(se)?, None)) }
        sc::ParsedScoreSpec::BernoulliBrier { event, probability, occurred } => Ok((ff::Bernoulli::new(ff::EventSpace::new(&event).map_err(se)?, pr(probability)?).brier(occurred).map_err(se)?, None)),
        sc::ParsedScoreSpec::BernoulliLog { event, probability, occurred } => Ok((ff::Bernoulli::new(ff::EventSpace::new(&event).map_err(se)?, pr(probability)?).log_score(occurred).map_err(se)?, None)),
        sc::ParsedScoreSpec::CdfGridCrps { quantity, unit, nodes, cdf, cert, outcome } => {
            let sp = ff::QuantitySpace::new(&quantity, &unit).map_err(se)?;
            let ns = nodes.into_iter().map(|v| tv(&sp, v)).collect::<Result<Vec<_>, _>>()?;
            let cs = cdf.into_iter().map(pr).collect::<Result<Vec<_>, _>>()?;
            let c = cert.map(|q| ff::QuadratureCertificate::new(&q.rule_id, &q.tail_treatment, &q.tolerance_id, q.node_count, cf64(q.error_bound)?).map_err(se)).transpose()?;
            Ok((ff::CdfGrid::new(sp.clone(), ns, cs, c).map_err(se)?.crps(&tv(&sp, outcome)?).map_err(se)?, None))
        }
        sc::ParsedScoreSpec::QuantilePinball { quantity, unit, levels, weights, values, outcome } => {
            let sp = ff::QuantitySpace::new(&quantity, &unit).map_err(se)?;
            let rule = ff::QuantileRule::new(sp.clone(), levels.into_iter().map(pr).collect::<Result<_, _>>()?, weights.into_iter().map(pw).collect::<Result<_, _>>()?).map_err(se)?;
            Ok((ff::QuantileForecast::new(rule, values.into_iter().map(|v| tv(&sp, v)).collect::<Result<_, _>>()?).map_err(se)?.score(&tv(&sp, outcome)?).map_err(se)?, None))
        }
        sc::ParsedScoreSpec::DiscreteCrps { quantity, unit, support, weights, outcome } => { let sp = ff::QuantitySpace::new(&quantity, &unit).map_err(se)?; Ok((ff::DiscreteDistribution::new(support.into_iter().map(|v| tv(&sp, v)).collect::<Result<_, _>>()?, weights.into_iter().map(pw).collect::<Result<_, _>>()?).map_err(se)?.crps(&tv(&sp, outcome)?).map_err(se)?, None)) }
        sc::ParsedScoreSpec::DiscreteLog { quantity, unit, support, weights, outcome } => { let sp = ff::QuantitySpace::new(&quantity, &unit).map_err(se)?; Ok((ff::DiscreteDistribution::new(support.into_iter().map(|v| tv(&sp, v)).collect::<Result<_, _>>()?, weights.into_iter().map(pw).collect::<Result<_, _>>()?).map_err(se)?.log_score(&tv(&sp, outcome)?).map_err(se)?, None)) }
        sc::ParsedScoreSpec::IntervalWinkler { quantity, unit, lower, upper, alpha, outcome } => {
            let sp = ff::QuantitySpace::new(&quantity, &unit).map_err(se)?;
            let iv = ff::CentralInterval::new(tv(&sp, lower)?, tv(&sp, upper)?, pr(alpha)?).map_err(se)?;
            let y = tv(&sp, outcome)?;
            Ok((iv.winkler(&y).map_err(se)?, Some(iv.coverage(&y).map_err(se)?.covered())))
        }
        sc::ParsedScoreSpec::MixtureCrps { quantity, unit, components, outcome } => { let sp = ff::QuantitySpace::new(&quantity, &unit).map_err(se)?; Ok((build_mix(&sp, components)?.crps(&tv(&sp, outcome)?).map_err(se)?, None)) }
        sc::ParsedScoreSpec::MixtureLog { quantity, unit, components, declared_atoms, outcome } => {
            let sp = ff::QuantitySpace::new(&quantity, &unit).map_err(se)?;
            let dm = ff::DominatingMeasure::lebesgue_with_atoms(sp.clone(), declared_atoms.into_iter().map(|v| tv(&sp, v)).collect::<Result<_, _>>()?).map_err(se)?;
            Ok((build_mix(&sp, components)?.log_score(&tv(&sp, outcome)?, &dm).map_err(se)?, None))
        }
        sc::ParsedScoreSpec::EvaluatedDensityLog { value, sample_space, measure, observation_id } => {
            let dm = ff::DominatingMeasure::named(&sample_space, &measure).map_err(se)?;
            Ok((ff::EvaluatedDensity::new(cf64(value)?, dm, &observation_id).map_err(se)?.log_score().map_err(se)?, None))
        }
    }
}

impl ServiceNode {
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn build_cer_inputs(&self, s: &VerifiedSession, verb: &str, hist: &FilingHistory, spec: &wc::ParsedCrossScheduleFuelSpec, case_vintage: &FilingVintage, cc: &wc::ParsedCerComparisonInputs, cut: &QueryCut, vctx: &ViewContext<'_>) -> Result<csf::CerComparisonInputs, ServiceReply> {
        let mut annual_receipts = BTreeMap::new();
        for (&y, b) in &cc.annual_receipts { annual_receipts.insert(y, self.resolve_qsrc(s, "CELL-SCR", verb, hist, b, &spec.vintage_policy, cut, vctx)?); }
        let mut quarterly_receipts = BTreeMap::new();
        for (&(y, q), qr) in &cc.quarterly_receipts {
            let inputs = match &qr.inputs {
                wc::ParsedQuarterInputs::Direct(b) => FilingQuarterInputs::Direct(self.resolve_qsrc(s, "CELL-SCR", verb, hist, b, &spec.vintage_policy, cut, vctx)?),
                wc::ParsedQuarterInputs::YtdDifference { current, previous } => FilingQuarterInputs::YtdDifference { current: self.resolve_qsrc(s, "CELL-SCR", verb, hist, current, &spec.vintage_policy, cut, vctx)?, previous: self.resolve_qsrc(s, "CELL-SCR", verb, hist, previous, &spec.vintage_policy, cut, vctx)? },
                wc::ParsedQuarterInputs::AnnualMinusYtd { annual, through_q3 } => FilingQuarterInputs::AnnualMinusYtd { annual: self.resolve_qsrc(s, "CELL-SCR", verb, hist, annual, &spec.vintage_policy, cut, vctx)?, through_q3: self.resolve_qsrc(s, "CELL-SCR", verb, hist, through_q3, &spec.vintage_policy, cut, vctx)? },
            };
            let vintage = spec.cases.iter().find(|c| c.year == y).map_or_else(|| case_vintage.clone(), |c| c.vintage.clone());
            quarterly_receipts.insert((y, q), FilingQuarterRequest { contract: FilingQuarterContract { mapping_source: qr.mapping_source, admission: qr.admission.clone(), scope: spec.scope.clone(), cut: cut.clone(), policy: spec.vintage_policy.clone(), respondent: qr.respondent.clone(), year: y, reporting_utc_offset_seconds: cc.reporting_utc_offset_seconds, family: cc.family, vintage, coordinate: qr.coordinate.clone(), basis: cc.energy_basis.clone() }, quarter: q, inputs });
        }
        let boundary = bc::BoundaryCoverageRequest {
            system: cc.system.clone(), cid: cc.cid.clone(), commodity: cc.commodity.clone(), family: cc.family, filing_system: cc.filing_system.clone(), last_complete_year: cc.last_complete_year,
            decision: spec.scope.clone(), cut: cut.clone(), policy: spec.vintage_policy.clone(), reporting_utc_offset_seconds: cc.reporting_utc_offset_seconds, energy_basis: cc.energy_basis.clone(), mapping_source: cc.mapping_source, admission: cc.admission.clone(), series_key: cc.series_key.clone(),
            series: bc::BoundarySeries { key: cc.series.key.clone(), kind: cc.series.kind, decision: spec.scope.clone(), cut: cut.clone(), publication: cc.series.publication, retrieved_at: cc.series.retrieved_at, admission: cc.series.admission.clone(), selection_digest: cc.series.selection_digest, material_sequence: cc.series.material_sequence, material_availability: cc.series.material_availability, material_witnesses: cc.series.material_witnesses.clone(), sources: cc.series.sources.clone(), reporting_utc_offset_seconds: cc.series.reporting_utc_offset_seconds, heat_basis: cc.series.heat_basis.clone(), days: cc.series.days.clone() },
            annual_receipts, quarterly_receipts,
            adverse_heat: cc.adverse_heat.as_ref().map(|h| bc::BoundaryHeatBound { series_key: h.series_key.clone(), series_selection_digest: h.series_selection_digest, heat_basis: h.heat_basis.clone(), reporting_utc_offset_seconds: h.reporting_utc_offset_seconds, period: h.period, adverse_fraction: h.adverse_fraction, source: h.source, locator: h.locator.clone(), admission: h.admission.clone() }),
            meter_independence: cc.meter_independence,
        };
        let mut explanations = BTreeMap::new();
        for ex in &cc.explanations {
            let cause = map_cer_cause(&ex.cause).map_err(|m| self.w_usage(s, "CELL-SCR", verb, "InvalidCerExplanationCause", m))?;
            let affected_days = ex.affected_days.iter().map(|(&d, (src, loc))| (d, csf::CerDayCitation { source: *src, locator: loc.clone() })).collect();
            explanations.insert(ex.window, csf::CerExplanation { cause, boundary_fingerprint: ex.boundary_fingerprint, source: ex.source, locator: ex.locator.clone(), admission: ex.admission.clone(), affected_days });
        }
        Ok(csf::CerComparisonInputs { boundary, explanations })
    }

    pub(crate) fn serialize_cer_comparison(cmp: &csf::CerComparison) -> JsonValue {
        match cmp {
            csf::CerComparison::NoMatchedSeries => JsonValue::Object(BTreeMap::from([("status".into(), JsonValue::string("no_matched_series"))])),
            csf::CerComparison::Refused(e) => JsonValue::Object(BTreeMap::from([("status".into(), JsonValue::string("refused")), ("error".into(), JsonValue::string(e.to_string())), ("refusal_code".into(), e.refusal_code().map_or(JsonValue::Null, |c| JsonValue::unsigned(u64::from(c))))])),
            csf::CerComparison::Compared(cv) => {
                let wins: Vec<JsonValue> = cv.windows.iter().map(|(k, w)| {
                    let wk = match k { bc::BoundaryWindowKey::Annual(y) => format!("FY{y}"), bc::BoundaryWindowKey::Quarter { year, quarter } => format!("FY{year}Q{quarter}") };
                    let cls = match &w.class { csf::CerWindowClass::Coverage => "coverage".into(), csf::CerWindowClass::WithinHeatBound => "within_heat_bound".into(), csf::CerWindowClass::Explained(c) => format!("explained:{c:?}"), csf::CerWindowClass::ExplainedUnboundedFixedHeat => "explained_unbounded_fixed_heat".into(), csf::CerWindowClass::UndecidableHeatBasis => "undecidable_heat_basis".into(), csf::CerWindowClass::IssuerDiscrepancy => "issuer_discrepancy".into(), csf::CerWindowClass::Refused(e) => format!("refused:{e}") };
                    JsonValue::Object(BTreeMap::from([("window".into(), JsonValue::string(wk)), ("class".into(), JsonValue::string(cls)), ("delta_dth".into(), opt_rat(w.delta_dth)), ("relative_delta".into(), opt_rat(w.relative_delta)), ("discrepancy_threshold".into(), opt_rat(w.discrepancy_threshold))]))
                }).collect();
                JsonValue::Object(BTreeMap::from([("status".into(), JsonValue::string("compared")), ("coverage_fingerprint".into(), JsonValue::string(cv.coverage.fingerprint().to_hex())), ("window_count".into(), JsonValue::unsigned(wins.len() as u64)), ("windows".into(), JsonValue::Array(wins))]))
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn evaluate_workpaper_oracle(&self, s: &VerifiedSession, verb: &str, store: &wc::AdmittedWitnessStore, oid: &str, workpaper: &wp::Workpaper, wp_sender: &fpline_claim::Label, cut: &QueryCut, vctx: &ViewContext<'_>) -> Result<(wp::WorkpaperView, JsonValue), ServiceReply> {
        let ospec = store.kahn_oracle(oid).map_err(|e| self.w_err(s, "CELL-SCR", verb, e, false))?;
        let oe = |e: ko::OracleError| self.w_code(s, "CELL-SCR", verb, e.refusal_code(), "OracleRefused", e);
        let qc = qconv(&ospec.quantile_convention).map_err(|m| self.w_usage(s, "CELL-SCR", verb, "InvalidOracleInput", m))?;
        let rows = ospec.expected_rows.iter().map(|r| KahnRow::new(&r.cid, r.base_cost, r.end_cost, r.base_barrel_miles, r.end_barrel_miles)).collect::<Result<Vec<_>, _>>().map_err(|e| self.w_usage(s, "CELL-SCR", verb, "InvalidOracleInput", e))?;
        let expected_input = KahnInput::new(rows, ospec.ppi_base, ospec.ppi_end, qc).map_err(|e| self.w_usage(s, "CELL-SCR", verb, "InvalidOracleInput", e))?;
        let ks = ko::KahnOracleSpec { id: ospec.id.clone(), world: ospec.world.clone(), cut: cut.clone(), manifest_source: ospec.manifest_source, workpaper: wp::WorkpaperIdentity { source_sha256: ospec.workpaper_source_sha256, content_digest: ospec.workpaper_content_digest.unwrap_or_else(|| workpaper.identity().content_digest) }, expected_input, retained_cids: ospec.retained_cids.clone(), expected_pp: ospec.expected_pp, tolerance: ospec.tolerance.clone(), answer_worksheet: ospec.answer_worksheet.clone(), answer_cell: ospec.answer_cell.clone(), admission: ospec.admission.clone() };
        let pin = match ospec.expected_pin { Some(p) => p, None => ko::KahnOracle::content_digest(&ks).map_err(&oe)? };
        let oracle = ko::KahnOracle::from_pinned(ks, pin).map_err(&oe)?;
        let sender = wp_sender.join(&ospec.sender).map_err(|e| self.w_err(s, "CELL-SCR", verb, e.into(), false))?;
        let conf = self.unwrap_proj(s, "CELL-SCR", verb, ko::compare_workpaper(workpaper, &oracle, &sender, vctx).map_err(|e| self.w_err(s, "CELL-SCR", verb, e.into(), false))?, ko::OracleError::refusal_code)?;
        let view = self.unwrap_proj(s, "CELL-SCR", verb, conf.project(vctx).map_err(|e| self.w_err(s, "CELL-SCR", verb, e.into(), false))?, ko::OracleError::refusal_code)?;
        let rep = view.report();
        let verdict = match rep.verdict() { ko::ComparisonVerdict::WithinTolerance => "within_tolerance", ko::ComparisonVerdict::OutsideTolerance => "outside_tolerance", ko::ComparisonVerdict::StructuralMismatch => "structural_mismatch" };
        let num = rep.numeric().map_or(JsonValue::Null, |n| JsonValue::Object(BTreeMap::from([("observed_pp".into(), f12(n.observed_pp().get())), ("expected_pp".into(), JsonValue::string(rat_s(n.expected_pp()))), ("residual_pp".into(), JsonValue::string(rat_s(n.residual_pp()))), ("absolute_error_pp".into(), JsonValue::string(rat_s(n.absolute_error_pp()))), ("within_tolerance".into(), JsonValue::Bool(n.within_tolerance())), ("observed_display_bp".into(), JsonValue::string(n.observed_display().value.to_string())), ("expected_display_bp".into(), JsonValue::string(n.expected_display().value.to_string()))])));
        let oj = JsonValue::Object(BTreeMap::from([("oracle_id".into(), JsonValue::string(ospec.id.as_str())), ("oracle_pin".into(), JsonValue::string(oracle.pin().to_hex())), ("oracle_pin_supplied".into(), JsonValue::Bool(ospec.expected_pin.is_some())), ("verdict".into(), JsonValue::string(verdict)), ("structural_mismatch_count".into(), JsonValue::unsigned(rep.structural_mismatches().len() as u64)), ("structural_mismatches".into(), JsonValue::Array(rep.structural_mismatches().iter().map(|m| JsonValue::string(format!("{m:?}"))).collect())), ("numeric".into(), num), ("report_fingerprint".into(), JsonValue::string(rep.fingerprint().to_hex())), ("conformance_fingerprint".into(), JsonValue::string(view.fingerprint().to_hex()))]));
        Ok((view.workpaper().clone(), oj))
    }

    pub(crate) fn run_lineage_kahn_screen(&self, s: &VerifiedSession, args: &BTreeMap<String, JsonValue>, verb: &str) -> ServiceReply { self.run_lineage_kahn_inner(s, args, verb).unwrap_or_else(|r| r) }
    fn run_lineage_kahn_inner(&self, s: &VerifiedSession, args: &BTreeMap<String, JsonValue>, verb: &str) -> Result<ServiceReply, ServiceReply> {
        let mid = optional_opt_str_arg(args, "mapping_id").map_err(|m| self.w_usage(s, "CELL-SCR", verb, "InvalidMappingId", m))?.ok_or_else(|| self.w_usage(s, "CELL-SCR", verb, "MissingMappingId", "lineage_kahn requires --mapping-id."))?;
        let wp_id = optional_opt_str_arg(args, "workpaper_id").map_err(|m| self.w_usage(s, "CELL-SCR", verb, "InvalidWorkpaperId", m))?;
        let (aid, fil_seq, cut, _) = self.resolve_witness_cut(s, "CELL-SCR", verb, args)?;
        let store = self.replay_witness_store(s, verb, Some(fil_seq))?;
        let spec = store.lineage_plan(&mid).map_err(|e| self.w_err(s, "CELL-SCR", verb, e, false))?;
        let (viewer, usage, policy) = self.resolve_cut_and_view(&store, s, "CELL-SCR", verb, args, "internal-lineage-kahn", false, &cut)?;
        let viewer = if verb == "ratebase.known_answer" {
            if usage.form != fpline_claim::DisclosureForm::TypedValue
                || !matches!(&usage.venue, fpline_claim::DisclosureVenue::Internal(id) if id.as_str() == "internal-lineage-kahn")
            {
                return Err(self.w_usage(s, "CELL-SCR", verb, "InvalidDisclosureUse", "Lineage review requires a typed disclosure for internal-lineage-kahn."));
            }
            // Historical filing selection cannot move the viewer's grants
            // back in time. Keep the chosen cut for the calculation alone.
            let now = self.observe_record_time().map_err(|_| self.w_code(s, "CELL-SCR", verb,
                Some(542), "ClockUnavailable", "Current disclosure time is unavailable."))?.observed_at();
            if cut.at() > now || self.anchor_at(&aid).is_none_or(|anchor| cut.at() > anchor.record_time.supported().earliest()) {
                return Err(self.w_code(s, "CELL-SCR", verb, Some(208), "AvailabilityLookahead",
                    "The decision time exceeds the served anchor or current disclosure time."));
            }
            store.build_viewer(&s.principal_id, viewer.purpose().as_str(), now)
                .map_err(|e| self.w_err(s, "CELL-SCR", verb, e, false))?
        } else { viewer };
        let vctx = ViewContext { viewer: &viewer, policy, usage: &usage };
        let hist = store.build_filing_history(spec.scope.clone(), &spec.scope_tag).map_err(|e| self.w_err(s, "CELL-SCR", verb, e, false))?;
        let mut selections = BTreeMap::new();
        for slot in &spec.selections {
            if let Some(sel) = self.proj_filing_opt(s, "CELL-SCR", verb, &hist, slot.binding.cell.clone(), slot.binding.extraction.clone(), &slot.vintage_policy, &cut, slot.binding.read_mode, slot.binding.require_fact.clone(), &vctx)? { selections.insert(sel.fact().id().clone(), sel); }
        }
        let sources = spec.sources.iter().map(|(k, v)| (k.clone(), lin::SourceAuthority { pin: match &v.pin { wc::ParsedLineageSourcePin::Raw(r) => lin::SourcePin::Raw(*r), wc::ParsedLineageSourcePin::Artifact(d) => lin::SourcePin::Artifact(*d) }, uri: v.uri.clone(), locator: v.locator.clone(), admission: v.admission.clone() })).collect();
        let rows = spec.rows.iter().map(|r| lin::FilerPlan {
            cid: r.cid.clone(),
            disposition: match &r.disposition {
                wc::ParsedLineageDisposition::Excluded { authority, reason } => lin::PlannedDisposition::Excluded { authority: authority.clone(), reason: reason.clone() },
                wc::ParsedLineageDisposition::Eligible { authority, operands } => lin::PlannedDisposition::Eligible {
                    authority: authority.clone(),
                    operands: operands.iter().map(|(&op, op_p)| (map_lin_op(op), lin::OperandPlan {
                        initial: build_fact_req(&op_p.initial, &selections),
                        transforms: op_p.transforms.iter().map(|t| match t {
                            wc::ParsedLineageTransform::Scale { factor, authority } => lin::Transform::Scale { factor: *factor, authority: authority.clone() },
                            wc::ParsedLineageTransform::Correction { delta, authority } => lin::Transform::Correction { delta: *delta, authority: authority.clone() },
                            wc::ParsedLineageTransform::FinalRoeAdjustment { delta, authority } => lin::Transform::FinalRoeAdjustment { delta: *delta, authority: authority.clone() },
                            wc::ParsedLineageTransform::Consolidate { fact, authority } => lin::Transform::Consolidate { fact: build_fact_req(fact, &selections), authority: authority.clone() },
                        }).collect(),
                    })).collect(),
                },
            },
        }).collect();
        let qc = qconv(&spec.quantiles).map_err(|m| self.w_usage(s, "CELL-SCR", verb, "InvalidLineagePlan", m))?;
        let lspec = lin::LineagePlanSpec { scope: spec.scope.clone(), cut: cut.clone(), manifest: spec.manifest.clone(), base_period: spec.base_period, end_period: spec.end_period, barrel_mile_basis: spec.barrel_mile_basis.clone(), basis_source: spec.basis_source.clone(), ppi: lin::LineagePpi { series: spec.ppi_series.clone(), base: spec.ppi_base, end: spec.ppi_end, authority: spec.ppi_authority.clone() }, quantiles: qc, quantile_source: spec.quantile_source.clone(), rows, sources };
        let le = |e: lin::LineageError| self.w_code(s, "CELL-SCR", verb, e.refusal_code(), "LineageRefused", e);
        let pin = match spec.plan_pin { Some(p) => p, None => lin::LineagePlan::content_digest(&lspec).map_err(&le)? };
        let recon = lin::Reconstruction::new(lin::LineagePlan::from_pinned(lspec, pin).map_err(&le)?, selections).map_err(&le)?;
        let mut data = BTreeMap::from([("recipe".into(), JsonValue::string("lineage_kahn")), ("cut_anchor_id".into(), JsonValue::string(&aid)), ("manifest".into(), JsonValue::string(spec.manifest.as_str())), ("plan_digest".into(), JsonValue::string(recon.plan_digest().to_hex())), ("plan_pin_supplied".into(), JsonValue::Bool(spec.plan_pin.is_some())), ("lineage_status".into(), JsonValue::string("incomplete")), ("function_digest".into(), JsonValue::string(lin::function_digest().to_hex()))]);
        if let Some(wid) = wp_id {
            let wp_spec = store.ratebase_workpaper(&wid).map_err(|e| self.w_err(s, "CELL-SCR", verb, e, false))?;
            let wp_obj = self.build_workpaper_from_spec(s, verb, wp_spec, cut.clone())?;
            let sender = spec.sender.join(&wp_spec.sender).map_err(|e| self.w_err(s, "CELL-SCR", verb, e.into(), false))?;
            let cmp = self.unwrap_proj(s, "CELL-SCR", verb, recon.compare_workpaper(&wp_obj, &sender, &vctx).map_err(|e| self.w_err(s, "CELL-SCR", verb, e.into(), false))?, lin::LineageError::refusal_code)?;
            if verb == "ratebase.known_answer" {
                return self.lineage_review(s, args, data, &cmp, &wp_spec.accession, &cut, &vctx, &sender);
            }
            let av = match cmp.arithmetic_verdict() { lin::RowComparisonVerdict::ExactTie => "exact_tie", lin::RowComparisonVerdict::Failed => "failed", lin::RowComparisonVerdict::Incomplete => "incomplete" };
            data.extend([("engine".into(), JsonValue::string("fpline-ratebase::lineage::Reconstruction::compare_workpaper")), ("arithmetic_verdict".into(), JsonValue::string(av)), ("comparison_digest".into(), JsonValue::string(cmp.digest().to_hex())), ("reconstruction_digest".into(), JsonValue::string(cmp.reconstruction().digest().to_hex())), ("mismatch_count".into(), JsonValue::unsigned(cmp.mismatches().len() as u64)), ("mismatches".into(), JsonValue::Array(cmp.mismatches().iter().map(|m| JsonValue::string(format!("{m:?}"))).collect())), ("issue_count".into(), JsonValue::unsigned(cmp.reconstruction().issues().len() as u64)), ("issues".into(), JsonValue::Array(cmp.reconstruction().issues().iter().map(|i| JsonValue::string(format!("{i:?}"))).collect())), ("row_count".into(), JsonValue::unsigned(cmp.rows().len() as u64)), ("rows".into(), JsonValue::Array(cmp.rows().iter().map(|r| JsonValue::Object(BTreeMap::from([("cid".into(), JsonValue::string(r.cid())), ("verdict".into(), JsonValue::string(format!("{:?}", r.verdict()))), ("operands".into(), JsonValue::Object(r.operands().iter().map(|(&o, oc)| (lin_op_s(o).to_owned(), JsonValue::Object(BTreeMap::from([("exact".into(), JsonValue::Bool(oc.exact())), ("expected".into(), JsonValue::string(rat_s(oc.expected()))), ("observed".into(), opt_rat(oc.observed()))])))).collect()))]))).collect()))]);
            if let Some(d) = cmp.differential() { data.insert("differential".into(), JsonValue::Object(BTreeMap::from([("observed".into(), f12(d.observed().get())), ("expected".into(), f12(d.expected().get())), ("residual".into(), f12(d.residual().get()))]))); }
            return Ok(self.reply_ok(verb, Some(aid), data, format!("lineage_kahn compare {}: arithmetic_verdict={av} lineage_status=incomplete mismatches={}", spec.manifest, cmp.mismatches().len())));
        }
        let rv = self.unwrap_proj(s, "CELL-SCR", verb, recon.project(&spec.sender, &vctx).map_err(|e| self.w_err(s, "CELL-SCR", verb, e.into(), false))?, lin::LineageError::refusal_code)?;
        let ast = match rv.arithmetic_status() { lin::ArithmeticStatus::Complete => "complete", lin::ArithmeticStatus::Incomplete => "incomplete", lin::ArithmeticStatus::Failed => "failed" };
        data.extend([("engine".into(), JsonValue::string("fpline-ratebase::lineage::Reconstruction::project")), ("arithmetic_status".into(), JsonValue::string(ast)), ("reconstruction_digest".into(), JsonValue::string(rv.digest().to_hex())), ("row_count".into(), JsonValue::unsigned(rv.rows().len() as u64)), ("issue_count".into(), JsonValue::unsigned(rv.issues().len() as u64)), ("issues".into(), JsonValue::Array(rv.issues().iter().map(|i| JsonValue::string(format!("{i:?}"))).collect()))]);
        if let Some(k) = rv.kahn() { data.insert("differential_pp".into(), f12(k.differential_pp().get())); data.insert("kahn_receipt_digest".into(), JsonValue::string(k.digest().to_hex())); }
        Ok(self.reply_ok(verb, Some(aid), data, format!("lineage_kahn {}: arithmetic_status={ast} lineage_status=incomplete issues={}", spec.manifest, rv.issues().len())))
    }

    pub(crate) fn run_admitted_keystone_screen(&self, s: &VerifiedSession, args: &BTreeMap<String, JsonValue>, verb: &str) -> ServiceReply { self.run_admitted_keystone_inner(s, args, verb).unwrap_or_else(|r| r) }
    fn run_admitted_keystone_inner(&self, s: &VerifiedSession, args: &BTreeMap<String, JsonValue>, verb: &str) -> Result<ServiceReply, ServiceReply> {
        let mid = optional_opt_str_arg(args, "mapping_id").map_err(|m| self.w_usage(s, "CELL-SCR", verb, "InvalidMappingId", m))?.ok_or_else(|| self.w_usage(s, "CELL-SCR", verb, "MissingMappingId", "admitted keystone requires --mapping-id."))?;
        let filter_year = if args.get("year").is_none_or(|v| matches!(v, JsonValue::Null)) { None } else { Some(parse_int_arg::<i32>(args, "year").map_err(|m| self.w_usage(s, "CELL-SCR", verb, "InvalidYear", m))?) };
        let force_panel = optional_bool_arg(args, "panel", false).map_err(|m| self.w_usage(s, "CELL-SCR", verb, "InvalidPanelFlag", m))?;
        let (aid, fil_seq, cut, _) = self.resolve_witness_cut(s, "CELL-SCR", verb, args)?;
        let store = self.replay_witness_store(s, verb, Some(fil_seq))?;
        let spec = store.keystone_panel(&mid).map_err(|e| self.w_err(s, "CELL-SCR", verb, e, false))?;
        let (viewer, usage, policy) = self.resolve_cut_and_view(&store, s, "CELL-SCR", verb, args, "internal-keystone-filing", false, &cut)?;
        let vctx = ViewContext { viewer: &viewer, policy, usage: &usage };
        let hist = store.build_filing_history(spec.scope.clone(), &spec.scope_tag).map_err(|e| self.w_err(s, "CELL-SCR", verb, e, false))?;
        let build_year = |y: &wc::ParsedKeystoneYearSpec| -> Result<ks::KeystoneYear, ServiceReply> {
            let p = &y.snapshot;
            let snap = mul::SourcePin::from_supplied(mul::SourcePinSpec { world: p.world.clone(), receipt: p.receipt.clone(), receipt_digest: p.receipt_digest, source_sha256: p.source_sha256, locator: p.locator.clone(), vintage: p.vintage.clone(), publication_time: p.publication_time, available_to_decider: p.available_to_decider, sequence: p.sequence }).map_err(|e| self.w_code(s, "CELL-SCR", verb, e.refusal_code(), "InvalidSourcePin", e))?;
            let filing = self.proj_filing_opt(s, "CELL-SCR", verb, &hist, y.filing_binding.cell.clone(), y.filing_binding.extraction.clone(), &spec.vintage_policy, &cut, y.filing_binding.read_mode, y.filing_binding.require_fact.clone(), &vctx)?.ok_or_else(|| self.w_code(s, "CELL-SCR", verb, Some(270), "FilingIncomplete", format!("keystone year {} filing selection absent at cut", y.year)))?;
            let coordinate = match &y.coordinate { wc::ParsedInterstateLine::LegacyDbf { table, respondent, row, column } => ks::InterstateLine::LegacyDbf { table: table.clone(), respondent: *respondent, row: *row, column: column.clone() }, wc::ParsedInterstateLine::Xbrl { taxonomy_namespace } => ks::InterstateLine::Xbrl { taxonomy_namespace: taxonomy_namespace.clone() } };
            let mut observations = Vec::with_capacity(y.observations.len());
            for o in &y.observations {
                let product = match o.product.as_str() { "heavy" => ks::Product::Heavy, "light" => ks::Product::Light, other => return Err(self.w_usage(s, "CELL-SCR", verb, "InvalidKeystoneObs", format!("unknown product `{other}`"))) };
                let direction = match o.direction.as_str() { "into_us" => ks::BorderDirection::IntoUnitedStates, "into_canada" => ks::BorderDirection::IntoCanada, other => return Err(self.w_usage(s, "CELL-SCR", verb, "InvalidKeystoneObs", format!("unknown direction `{other}`"))) };
                let unit = match o.unit.as_str() { "thousand_m3_per_day" => ks::FlowUnit::ThousandCubicMetresPerDay, "m3_per_day" => ks::FlowUnit::CubicMetresPerDay, other => return Err(self.w_usage(s, "CELL-SCR", verb, "InvalidKeystoneObs", format!("unknown unit `{other}`"))) };
                observations.push(ks::CerFlow { source: snap.fingerprint(), record: o.record, period: o.period, product, company: o.company.clone(), point: o.point.clone(), trade_type: o.trade_type.clone(), direction, unit, daily_token: o.daily_token.clone() });
            }
            Ok(ks::KeystoneYear { binding: ks::Line11Binding { raw_mapping_sha256: y.raw_mapping_sha256, year: y.year, reporting_utc_offset_seconds: y.reporting_utc_offset_seconds, published_company: y.published_company.clone(), cer_snapshot: snap.fingerprint(), selected_fact: y.selected_fact.clone(), selection_digest: y.selection_digest.unwrap_or_else(|| filing.selection_digest()), filed_source_sha256: y.filed_source_sha256, coordinate, filed_basis: y.filed_basis.clone(), admission: y.binding_admission.clone() }, snapshot: snap, cer_admission: y.cer_admission.clone(), observations, filing })
        };
        if !force_panel && (filter_year.is_some() || spec.years.len() == 1) {
            let target = if let Some(fy) = filter_year { spec.years.iter().find(|y| y.year == fy).ok_or_else(|| self.w_code(s, "CELL-SCR", verb, Some(201), "UnknownYear", format!("keystone panel {mid} has no year {fy}")))? } else { &spec.years[0] };
            let ky = build_year(target)?;
            let rec = self.unwrap_proj(s, "CELL-SCR", verb, ks::reconcile_year(&ky, &spec.scope, &cut, &spec.vintage_policy, &spec.sender, &vctx).map_err(|e| self.w_err(s, "CELL-SCR", verb, e.into(), false))?, ks::KeystoneError::refusal_code)?;
            let mut data = ks_cmp_json(&rec.comparison);
            data.extend([("recipe".into(), JsonValue::string("keystone")), ("engine".into(), JsonValue::string("fpline-regscreen::keystone::reconcile_year")), ("cut_anchor_id".into(), JsonValue::string(&aid)), ("selection_digest".into(), JsonValue::string(rec.filing.selection_digest().to_hex()))]);
            return Ok(self.reply_ok(verb, Some(aid), data, format!("keystone filing {}: within_one_percent={}", rec.comparison.year, rec.comparison.within_one_percent)));
        }
        let built = spec.years.iter().map(build_year).collect::<Result<Vec<_>, _>>()?;
        let panel = self.unwrap_proj(s, "CELL-SCR", verb, ks::reconcile_panel(&built, &spec.scope, &cut, &spec.vintage_policy, &spec.sender, &vctx).map_err(|e| self.w_err(s, "CELL-SCR", verb, e.into(), false))?, ks::KeystoneError::refusal_code)?;
        let years_j: Vec<JsonValue> = panel.years.values().map(|r| { let mut m = ks_cmp_json(&r.comparison); m.insert("selection_digest".into(), JsonValue::string(r.filing.selection_digest().to_hex())); JsonValue::Object(m) }).collect();
        let data = BTreeMap::from([("recipe".into(), JsonValue::string("keystone")), ("engine".into(), JsonValue::string("fpline-regscreen::keystone::reconcile_panel")), ("cut_anchor_id".into(), JsonValue::string(&aid)), ("year_count".into(), JsonValue::unsigned(years_j.len() as u64)), ("all_within_one_percent".into(), JsonValue::Bool(panel.all_within_one_percent)), ("years".into(), JsonValue::Array(years_j))]);
        Ok(self.reply_ok(verb, Some(aid), data, format!("keystone panel ({} years): all_within_one_percent={}", panel.years.len(), panel.all_within_one_percent)))
    }

    pub(crate) fn run_tariff_pct_screen(&self, s: &VerifiedSession, args: &BTreeMap<String, JsonValue>, verb: &str) -> ServiceReply { self.run_tariff_pct_inner(s, args, verb).unwrap_or_else(|r| r) }
    fn run_tariff_pct_inner(&self, s: &VerifiedSession, args: &BTreeMap<String, JsonValue>, verb: &str) -> Result<ServiceReply, ServiceReply> {
        let mid = optional_opt_str_arg(args, "mapping_id").map_err(|m| self.w_usage(s, "CELL-SCR", verb, "InvalidMappingId", m))?.ok_or_else(|| self.w_usage(s, "CELL-SCR", verb, "MissingMappingId", "tariff_pct requires --mapping-id."))?;
        let (aid, fil_seq, cut, _) = self.resolve_witness_cut(s, "CELL-SCR", verb, args)?;
        let eval_at = match args.get("evaluated_at_unix_secs") { None | Some(JsonValue::Null) => cut.at(), Some(_) => Instant::from_unix_seconds(parse_int_arg::<i64>(args, "evaluated_at_unix_secs").map_err(|m| self.w_usage(s, "CELL-SCR", verb, "InvalidArg", m))?) };
        let store = self.replay_witness_store(s, verb, Some(fil_seq))?;
        let spec = store.tariff_pct(&mid).map_err(|e| self.w_err(s, "CELL-SCR", verb, e, false))?;
        let pm = store.movement_spec(&spec.movement_id).map_err(|e| self.w_err(s, "CELL-SCR", verb, e, false))?;
        let (viewer, usage, policy) = self.resolve_cut_and_view(&store, s, "CELL-SCR", verb, args, "internal-tariff-pct", false, &cut)?;
        let vctx = ViewContext { viewer: &viewer, policy, usage: &usage };
        let movement = self.build_movement(&store, s, verb, pm, &cut, eval_at, &vctx)?;
        let hist = store.build_filing_history(spec.scope.clone(), &spec.scope_tag).map_err(|e| self.w_err(s, "CELL-SCR", verb, e, false))?;
        let proj_side = |opt_b: &Option<wc::ParsedFilingBinding>| -> Result<Option<FilingSelection>, ServiceReply> {
            match opt_b { None => Ok(None), Some(b) => self.proj_filing_opt(s, "CELL-SCR", verb, &hist, b.cell.clone(), b.extraction.clone(), &spec.vintage_policy, &cut, b.read_mode, b.require_fact.clone(), &vctx) }
        };
        let cost_rules = tpct::PctCostRules::from_admitted(tpct::PctCostRulesSpec { rules_version: spec.rules_version.clone(), mapping_digest: spec.mapping_digest, scope: spec.scope.clone(), cut: cut.clone(), vintage_policy: spec.vintage_policy.clone(), respondent: spec.respondent.clone(), index_year: spec.index_year, reporting_utc_offset_seconds: spec.reporting_utc_offset_seconds, earlier: tpct::PctCostBinding { cell: spec.earlier_cell.clone(), extraction: spec.earlier_extraction.clone() }, later: tpct::PctCostBinding { cell: spec.later_cell.clone(), extraction: spec.later_extraction.clone() }, admission: spec.admission.clone() }).map_err(|e| self.w_code(s, "CELL-SCR", verb, e.refusal_code(), "TariffPctRefused", e))?;
        let req = tpct::PctRequest { movement, cost_rules, earlier: proj_side(&spec.earlier_filing)?, later: proj_side(&spec.later_filing)?, sender: spec.sender.clone() };
        let scr = self.unwrap_proj(s, "CELL-SCR", verb, tpct::screen_pct(&req, &vctx).map_err(|e| self.w_err(s, "CELL-SCR", verb, e.into(), false))?, tpct::PctError::refusal_code)?;
        let view = self.unwrap_proj(s, "CELL-SCR", verb, scr.project(&vctx).map_err(|e| self.w_err(s, "CELL-SCR", verb, e.into(), false))?, tpct::PctError::refusal_code)?;
        let (state_s, reasons_j) = match view.state() { tpct::PctState::BelowThreshold => ("below_threshold", vec![]), tpct::PctState::AboveThreshold => ("above_threshold", vec![]), tpct::PctState::Undecidable { reasons } => ("undecidable", reasons.iter().map(|r| JsonValue::string(format!("{r:?}"))).collect()), tpct::PctState::NotApplicable { reason } => ("not_applicable", vec![JsonValue::string(format!("{reason:?}"))]) };
        let disp = view.display().map_or(JsonValue::Null, |d| JsonValue::Object(BTreeMap::from([("rounding_id".into(), JsonValue::string(d.rounding_id())), ("rate_change_percent".into(), JsonValue::string(&d.rate_change_percent)), ("cost_change_percent".into(), JsonValue::string(&d.cost_change_percent)), ("gap_pp".into(), JsonValue::string(&d.gap_pp))])));
        let data = BTreeMap::from([("recipe".into(), JsonValue::string("tariff_pct")), ("engine".into(), JsonValue::string("fpline-tariff::pct::screen_pct")), ("status".into(), JsonValue::string(view.status())), ("cut_anchor_id".into(), JsonValue::string(&aid)), ("movement_id".into(), JsonValue::string(&spec.movement_id)), ("state".into(), JsonValue::string(state_s)), ("reasons".into(), JsonValue::Array(reasons_j)), ("rate_change_percent".into(), opt_rat(view.rate_change_percent())), ("cost_change_percent".into(), opt_rat(view.cost_change_percent())), ("gap_pp".into(), opt_rat(view.gap_pp())), ("display".into(), disp), ("rules_fingerprint".into(), JsonValue::string(view.rules().fingerprint().to_hex())), ("screen_fingerprint".into(), JsonValue::string(view.fingerprint().to_hex()))]);
        Ok(self.reply_ok(verb, Some(aid), data, format!("tariff_pct {}: state={state_s} status={}", spec.movement_id, view.status())))
    }

    pub(crate) fn run_forecast_score_screen(&self, s: &VerifiedSession, args: &BTreeMap<String, JsonValue>, verb: &str) -> ServiceReply {
        let Some(JsonValue::Object(req)) = args.get("request") else { return self.w_usage(s, "CELL-FCST", verb, "MissingRequest", "forecast_score requires --request-json or --request-file object."); };
        let Some(mode) = req.get("mode").and_then(JsonValue::as_str) else { return self.w_usage(s, "CELL-FCST", verb, "InvalidMode", "forecast_score request requires `mode`."); };
        let bad617 = |msg: String| self.reply_refusal_for(Some(s), Some("CELL-FCST"), verb, 617, "ImproperScoringRule", &msg, ExitCode::Authorization, vec![]);
        match mode {
            "cubic_cdf_crps" => {
                let eval_cubic = |obj: &BTreeMap<String, JsonValue>| -> Result<ff::cdf::CertifiedCrps, String> {
                    let raw = fpline_envelope::json::encode(&JsonValue::Object(obj.clone())).map_err(|e| e.to_string())?;
                    let parsed = sc::decode_cubic_cdf_spec_json(&raw)?;
                    let se = |e: ff::ScoreError| e.to_string();
                    let sp = ff::QuantitySpace::new(&parsed.quantity, &parsed.unit).map_err(se)?;
                    let start = tv(&sp, parsed.start)?;
                    let mut segs = Vec::with_capacity(parsed.segments.len());
                    for seg in &parsed.segments {
                        let c = [pr(seg.controls[0])?, pr(seg.controls[1])?, pr(seg.controls[2])?];
                        segs.push(ff::cdf::CubicCdfSegment::new(tv(&sp, seg.right)?, c));
                    }
                    let cdf = ff::cdf::PiecewiseCubicCdf::new(start, segs).map_err(se)?;
                    let tol = ff::cdf::CrpsTolerance::from_admitted_row(
                        &parsed.tolerance_id,
                        parsed.tolerance_row_digest,
                        tv(&sp, parsed.tolerance_absolute)?,
                    ).map_err(se)?;
                    cdf.crps(&tv(&sp, parsed.outcome)?, &tol).map_err(se)
                };
                let cert = match eval_cubic(req) { Ok(v) => v, Err(m) => return bad617(m) };
                let mut data = BTreeMap::from([
                    ("recipe".into(), JsonValue::string("forecast_score")),
                    ("mode".into(), JsonValue::string("cubic_cdf_crps")),
                    ("engine".into(), JsonValue::string("fpline-forecast::cdf::PiecewiseCubicCdf::crps")),
                    ("method".into(), JsonValue::string(cert.method())),
                    ("evaluation".into(), JsonValue::string(format!("{:?}", cert.evaluation()))),
                    ("representation".into(), JsonValue::string(cert.representation().schema_name())),
                    ("rule".into(), JsonValue::string(format!("{:?}", cert.rule()))),
                    ("segment_count".into(), JsonValue::unsigned(cert.law().segments().len() as u64)),
                    ("estimate".into(), f12(cert.estimate().get())),
                    ("lower".into(), f12(cert.lower().get())),
                    ("upper".into(), f12(cert.upper().get())),
                    ("absolute_error".into(), f12(cert.absolute_error().get())),
                    ("estimate_bits".into(), JsonValue::string(cert.estimate().to_bits().to_string())),
                    ("lower_bits".into(), JsonValue::string(cert.lower().to_bits().to_string())),
                    ("upper_bits".into(), JsonValue::string(cert.upper().to_bits().to_string())),
                    ("absolute_error_bits".into(), JsonValue::string(cert.absolute_error().to_bits().to_string())),
                    ("tolerance_id".into(), JsonValue::string(cert.tolerance().id())),
                    ("tolerance_row_digest".into(), JsonValue::string(cert.tolerance().row_digest().to_hex())),
                    ("tolerance_absolute".into(), f12(cert.tolerance().absolute().value().get())),
                ]);
                if let Some(ref_val) = req.get("reference").filter(|v| !matches!(v, JsonValue::Null)) {
                    let JsonValue::Object(ref_obj) = ref_val else {
                        return bad617("cubic_cdf_crps `reference` must be an object".into());
                    };
                    let ref_cert = match eval_cubic(ref_obj) { Ok(v) => v, Err(m) => return bad617(m) };
                    let thresh_raw = match req.get("threshold") {
                        None | Some(JsonValue::Null) => CanonicalF64::new(0.0).expect("0.0"),
                        Some(v) => match parse_cf64_val(v, "threshold") { Ok(x) => x, Err(m) => return bad617(m) },
                    };
                    let thresh_tv = ff::TargetValue::new(cert.observation().space().clone(), thresh_raw);
                    let cmp = match cert.improvement_over(&ref_cert, &thresh_tv) {
                        Ok(c) => c,
                        Err(e) => return bad617(e.to_string()),
                    };
                    let dec = match cmp.decision() {
                        ff::cdf::ContrastDecision::Above => "above",
                        ff::cdf::ContrastDecision::Below => "below",
                        ff::cdf::ContrastDecision::Withheld => "withheld",
                    };
                    data.insert("reference_estimate".into(), f12(ref_cert.estimate().get()));
                    data.insert("contrast".into(), JsonValue::Object(BTreeMap::from([
                        ("decision".into(), JsonValue::string(dec)),
                        ("lower".into(), f12(cmp.lower().get())),
                        ("upper".into(), f12(cmp.upper().get())),
                        ("threshold".into(), f12(cmp.threshold().value().get())),
                    ])));
                }
                self.reply_ok_latest(verb, data, format!("forecast_score cubic_cdf_crps evaluated ({}, err<={:.3e})", cert.method(), cert.absolute_error().get()))
            }
            "cdf_grid_crps" | "score" => {
                let mut entry = req.clone();
                if mode == "cdf_grid_crps" { entry.insert("kind".into(), JsonValue::string("cdf_grid_crps")); }
                let (sc, cov) = match eval_score_entry(&entry) { Ok(v) => v, Err(m) => return bad617(m) };
                let loss = match sc.loss() { ff::LossValue::Finite(v) => f12(v.get()), ff::LossValue::PositiveInfinity => JsonValue::string("+inf") };
                let mut data = BTreeMap::from([("recipe".into(), JsonValue::string("forecast_score")), ("mode".into(), JsonValue::string(mode)), ("engine".into(), JsonValue::string(if mode == "cdf_grid_crps" { "fpline-forecast::score::CdfGrid::crps" } else { "fpline-forecast::score" })), ("loss".into(), loss), ("error_bound".into(), sc.error_bound().map_or(JsonValue::Null, |e| f12(e.get()))), ("evaluation".into(), JsonValue::string(format!("{:?}", sc.evaluation()))), ("representation".into(), JsonValue::string(sc.representation().schema_name())), ("law_support".into(), JsonValue::string(format!("{:?}", sc.law_support()))), ("rule".into(), JsonValue::string(format!("{:?}", sc.contract().rule())))]);
                if let Some(c) = cov { data.insert("interval_covered".into(), JsonValue::Bool(c)); }
                self.reply_ok_latest(verb, data, format!("forecast_score {mode} evaluated ({:?})", sc.evaluation()))
            }
            "contrast" => {
                let thresh = match req.get("threshold") { None | Some(JsonValue::Null) => CanonicalF64::new(0.0).expect("0.0"), Some(v) => match parse_cf64_val(v, "threshold") { Ok(x) => x, Err(m) => return bad617(m) } };
                let parse_list = |k: &str| -> Result<Vec<ff::Score>, String> {
                    match req.get(k) { Some(JsonValue::Object(o)) => Ok(vec![eval_score_entry(o)?.0]), Some(JsonValue::Array(arr)) => arr.iter().map(|v| match v { JsonValue::Object(o) => Ok(eval_score_entry(o)?.0), _ => Err(format!("`{k}` items must be objects")) }).collect(), _ => Err(format!("contrast requires `{k}` object or array")) }
                };
                let (cands, refs) = match (parse_list("candidate"), parse_list("reference")) { (Ok(c), Ok(r)) => (c, r), (Err(m), _) | (_, Err(m)) => return bad617(m) };
                let contrast = match if cands.len() == 1 && refs.len() == 1 { ff::contrast_scores(&cands[0], &refs[0], thresh) } else { ff::contrast_mean_losses(&cands, &refs, thresh) } { Ok(v) => v, Err(e) => return bad617(e.to_string()) };
                let skill = match ff::skill_score(&cands, &refs) { Ok(v) => v, Err(e) => return bad617(e.to_string()) };
                let data = BTreeMap::from([("recipe".into(), JsonValue::string("forecast_score")), ("mode".into(), JsonValue::string("contrast")), ("engine".into(), JsonValue::string("fpline-forecast::score::{contrast_scores,skill_score}")), ("count".into(), JsonValue::unsigned(skill.count as u64)), ("candidate_mean_loss".into(), f12(skill.candidate_mean_loss.get())), ("reference_mean_loss".into(), f12(skill.reference_mean_loss.get())), ("skill".into(), skill.skill.map_or(JsonValue::Null, |v| f12(v.get()))), ("contrast".into(), contrast_json(&contrast))]);
                self.reply_ok_latest(verb, data, format!("forecast_score contrast count={}", skill.count))
            }
            "m0_register_info" => {
                let target_key = match optional_opt_str_arg(req, "target_key") { Ok(v) => v, Err(m) => return self.w_usage(s, "CELL-FCST", verb, "InvalidTargetKey", m) };
                let is_hindcast = match optional_bool_arg(req, "is_hindcast", false) { Ok(v) => v, Err(m) => return self.w_usage(s, "CELL-FCST", verb, "InvalidHindcastFlag", m) };
                if target_key.is_some() || is_hindcast {
                    if let Err(e) = ff::m0_register::reject_hindcast_as_prospective_skill(target_key.as_deref().unwrap_or(""), is_hindcast) {
                        return self.w_code(s, "CELL-FCST", verb, Some(e.refusal_code()), "HindcastAsSkill", format!("{e:?}"));
                    }
                }
                let p1 = match parse_opt_i128_arg(req, "ppi_prev_scaled") { Ok(v) => v, Err(m) => return self.w_usage(s, "CELL-FCST", verb, "InvalidPpi", m) };
                let p2 = match parse_opt_i128_arg(req, "ppi_prev2_scaled") { Ok(v) => v, Err(m) => return self.w_usage(s, "CELL-FCST", verb, "InvalidPpi", m) };
                let prev_c = match parse_opt_i128_arg(req, "prev_ceiling_hundredths_cent") { Ok(v) => v, Err(m) => return self.w_usage(s, "CELL-FCST", verb, "InvalidCeiling", m) };
                let batch = ff::m0_register::M0RegistrationBatch::new();
                let holdouts: Vec<JsonValue> = ff::m0_register::canonical_gtn_xpress_holdouts().into_iter().map(|h| JsonValue::Object(BTreeMap::from([("item_key".into(), JsonValue::string(h.item_key)), ("station_or_scope".into(), JsonValue::string(h.station_or_scope)), ("docket".into(), JsonValue::string(h.docket)), ("status".into(), JsonValue::string(h.status)), ("reason".into(), JsonValue::string(h.reason))]))).collect();
                let mut data = BTreeMap::from([("recipe".into(), JsonValue::string("forecast_score")), ("mode".into(), JsonValue::string("m0_register_info")), ("engine".into(), JsonValue::string("fpline-forecast::m0_register")), ("holdout_count".into(), JsonValue::unsigned(holdouts.len() as u64)), ("holdouts".into(), JsonValue::Array(holdouts)), ("empty_batch_manifest_digest".into(), JsonValue::string(batch.manifest_digest().to_hex())), ("public_manifest_count".into(), JsonValue::unsigned(batch.public_manifest().len() as u64)), ("rm26_6_adder_millionths".into(), JsonValue::Number(ff::m0_register::RM26_6_ADDER_MILLIONTHS.to_string())), ("m0_end_cutoff_utc".into(), JsonValue::Number(ff::m0_register::M0_END_CUTOFF_2027_02_26_UTC.to_string()))]);
                if let (Some(a), Some(b)) = (p1, p2) {
                    let mult = match ff::m0_register::compute_rm26_6_multiplier_millionths(a, b) { Ok(v) => v, Err(e) => return self.w_code(s, "CELL-FCST", verb, Some(e.refusal_code()), "M0RegisterRefused", format!("{e:?}")) };
                    data.insert("multiplier_millionths".into(), JsonValue::unsigned(mult));
                    if let Some(pc) = prev_c {
                        let ceil = match ff::m0_register::compute_ceiling_hundredths_cent(pc, mult) { Ok(v) => v, Err(e) => return self.w_code(s, "CELL-FCST", verb, Some(e.refusal_code()), "M0RegisterRefused", format!("{e:?}")) };
                        data.insert("ceiling_hundredths_cent".into(), JsonValue::Number(ceil.to_string()));
                    }
                } else if p1.is_some() || p2.is_some() {
                    return self.w_usage(s, "CELL-FCST", verb, "MissingPpiOperand", "m0_register_info requires both ppi_prev_scaled and ppi_prev2_scaled when computing multiplier.");
                }
                self.reply_ok_latest(verb, data, "forecast_score m0_register_info evaluated".into())
            }
            "climatology_and_leak" => {
                let ev_name = match opt_str_field(req, "event", "binary_event") { Ok(v) => v, Err(m) => return bad617(m) };
                let ev = match ff::EventSpace::new(ev_name) { Ok(v) => v, Err(e) => return bad617(e.to_string()) };
                let bools = |k: &str| -> Result<Vec<bool>, String> {
                    let Some(JsonValue::Array(a)) = req.get(k) else { return Err(format!("`{k}` must be boolean array")); };
                    a.iter().map(|v| match v { JsonValue::Bool(b) => Ok(*b), _ => Err(format!("`{k}` items must be booleans")) }).collect()
                };
                let (history, outcomes) = match (bools("history"), bools("outcomes")) { (Ok(h), Ok(o)) => (h, o), (Err(m), _) | (_, Err(m)) => return bad617(m) };
                let Some(JsonValue::Array(ps)) = req.get("candidate_probs") else { return bad617("`candidate_probs` array required".into()); };
                if ps.len() != outcomes.len() { return bad617("`candidate_probs` and `outcomes` must have equal length".into()); }
                let clim = match ff::empirical_climatology(ev.clone(), &history) { Ok(v) => v, Err(e) => return bad617(e.to_string()) };
                let (mut c_scores, mut r_scores) = (Vec::with_capacity(outcomes.len()), Vec::with_capacity(outcomes.len()));
                for (pv, &o) in ps.iter().zip(outcomes.iter()) {
                    let p = match parse_cf64_val(pv, "prob").and_then(|c| ff::Probability::new(c).map_err(|e| e.to_string())) { Ok(v) => v, Err(m) => return bad617(m) };
                    match (ff::Bernoulli::new(ev.clone(), p).brier(o), clim.brier(o)) { (Ok(cs), Ok(rs)) => { c_scores.push(cs); r_scores.push(rs); } (Err(e), _) | (_, Err(e)) => return bad617(e.to_string()) }
                }
                let min_cases = match opt_usize_field(req, "min_cases", 2) { Ok(v) => v, Err(m) => return bad617(m) };
                let refused = match opt_usize_field(req, "refused_count", 0) { Ok(v) => v, Err(m) => return bad617(m) };
                let max_ref_share = match req.get("max_refusal_share") { None | Some(JsonValue::Null) => CanonicalF64::new(0.25).expect("0.25"), Some(v) => match parse_cf64_val(v, "max_refusal_share") { Ok(x) => x, Err(m) => return bad617(m) } };
                let max_ref_prob = match ff::Probability::new(max_ref_share) { Ok(v) => v, Err(e) => return bad617(e.to_string()) };
                let (skill, leak, ref_gate) = match (ff::skill_score(&c_scores, &r_scores), ff::is_clairvoyant_leak_flagged(&outcomes, &c_scores, min_cases), ff::evaluate_arm_refusals(c_scores.len(), refused, max_ref_prob)) { (Ok(sk), Ok(lk), Ok(rg)) => (sk, lk, rg), (Err(e), _, _) | (_, Err(e), _) | (_, _, Err(e)) => return bad617(e.to_string()) };
                let data = BTreeMap::from([("recipe".into(), JsonValue::string("forecast_score")), ("mode".into(), JsonValue::string("climatology_and_leak")), ("engine".into(), JsonValue::string("fpline-forecast::score::{empirical_climatology,is_clairvoyant_leak_flagged,evaluate_arm_refusals,skill_score}")), ("climatology_prob".into(), f12(clim.probability().value().get())), ("clairvoyant_leak_flagged".into(), JsonValue::Bool(leak)), ("refusal_gate_passed".into(), JsonValue::Bool(ref_gate.passed)), ("refusal_share".into(), f12(ref_gate.refusal_share.get())), ("candidate_mean_brier".into(), f12(skill.candidate_mean_loss.get())), ("climatology_mean_brier".into(), f12(skill.reference_mean_loss.get())), ("brier_skill_score".into(), skill.skill.map_or(JsonValue::Null, |v| f12(v.get())))]);
                self.reply_ok_latest(verb, data, format!("forecast_score climatology_and_leak: leak={leak} refusal_gate_passed={}", ref_gate.passed))
            }
            _ => self.w_usage(s, "CELL-FCST", verb, "InvalidMode", "forecast_score mode must be score|cdf_grid_crps|cubic_cdf_crps|contrast|climatology_and_leak|m0_register_info."),
        }
    }

    pub(crate) fn run_staff_roe_replay_screen(&self, s: &VerifiedSession, args: &BTreeMap<String, JsonValue>, verb: &str) -> ServiceReply {
        use fpline_filing::staff_roe_codec as src;
        use fpline_regscreen::recipes::staff_roe_replay as sr;
        use fpline_regscreen::ror_interval::ReturnMetric;
        let Some(JsonValue::Object(req_obj)) = args.get("request") else {
            return self.w_usage(s, "CELL-SCR", verb, "MissingRequest", "staff_roe_replay requires --request-json or --request-file object.");
        };
        let raw = match fpline_envelope::json::encode(&JsonValue::Object(req_obj.clone())) {
            Ok(b) => b,
            Err(e) => return self.w_usage(s, "CELL-SCR", verb, "InvalidRequest", &e.to_string()),
        };
        let parsed = match src::decode_staff_roe_request_json(&raw) {
            Ok(p) => p,
            Err(m) => return self.w_usage(s, "CELL-SCR", verb, "InvalidStaffRoeRequest", &m),
        };
        let map_err = |e: sr::StaffRoeError| {
            let code = e.refusal_code().unwrap_or(201);
            let title = e.refusal_title().unwrap_or("StaffRoeInvalid");
            let exit = match code {
                103 | 187 => ExitCode::DomainLaw,
                247 => ExitCode::Verification,
                346 | 618 => ExitCode::Authorization,
                _ => ExitCode::Usage,
            };
            self.reply_refusal_for(Some(s), Some("CELL-SCR"), verb, code, title, &e.to_string(), exit, vec!["KA-RB-GAS".into()])
        };
        let map_reason = |r: src::ParsedUnresolvedReason| match r {
            src::ParsedUnresolvedReason::InputNotDisclosed => sr::UnresolvedReason::InputNotDisclosed,
            src::ParsedUnresolvedReason::AppendixTermAmbiguous => sr::UnresolvedReason::AppendixTermAmbiguous,
        };
        let origin = match parsed.evidence_origin {
            src::ParsedEvidenceOrigin::AuthenticCapturedBd064 => sr::EvidenceOrigin::AuthenticCapturedBd064,
            src::ParsedEvidenceOrigin::SyntheticUnitFixture => sr::EvidenceOrigin::SyntheticUnitFixture,
        };
        let mut targets = Vec::with_capacity(parsed.cases.len());
        let mut cards = Vec::with_capacity(parsed.cases.len());
        for c in parsed.cases {
            targets.push(sr::StaffRoeCaseTarget {
                case_id: c.case_id.clone(), pipeline_name: c.pipeline_name, public_alias: c.public_alias,
                cid: c.cid, year: c.year, docket: c.docket, order_locator: c.order_locator,
                order_vintage: c.order_vintage, appendix_page_row: c.appendix_page_row,
                source_sha256: c.source_sha256,
                expected: match c.expected {
                    src::ParsedCaseExpectation::DisplayedTenthsPp(t) => sr::CaseExpectation::DisplayedTenthsPp(t),
                    src::ParsedCaseExpectation::Unresolved(r) => sr::CaseExpectation::Unresolved(map_reason(r)),
                },
            });
            cards.push(sr::StaffRoeCard {
                case_id: c.case_id, version: c.card_version,
                metric: match c.metric {
                    src::ParsedReturnMetric::EarnedEquityReturn => ReturnMetric::EarnedEquityReturn,
                    src::ParsedReturnMetric::ReturnOnRateBase => ReturnMetric::ReturnOnRateBase,
                },
                rounding_mode: c.rounding_mode, author: c.author, reviewer: c.reviewer,
                inputs: match c.inputs {
                    src::ParsedStaffRoeInputs::Supported { operating_income, tax_and_other_adjustment, rate_base, debt_share, debt_cost, equity_share, dollar_scale_factor, citations } =>
                        sr::StaffRoeInputs::Supported { operating_income, tax_and_other_adjustment, rate_base, debt_share, debt_cost, equity_share, dollar_scale_factor, citations },
                    src::ParsedStaffRoeInputs::Undisclosed { missing_terms, reason } =>
                        sr::StaffRoeInputs::Undisclosed { missing_terms, reason: map_reason(reason) },
                },
                c2_c3_attribution: c.c2_c3_attribution.map(|a| sr::C2C3AttributionCheck {
                    concept_id: a.concept_id, balance_sheet_locator: a.balance_sheet_locator,
                    expected_vintage: a.expected_vintage, actual_vintage: a.actual_vintage,
                    independent_support_sha256: a.independent_support_sha256,
                }),
            });
        }
        let mut manifest = match sr::StaffRoeOracleManifest::from_cases(&parsed.oracle_id, &parsed.captured_by, &parsed.reviewer, origin, targets) {
            Ok(m) => m, Err(e) => return map_err(e),
        };
        if let Some(exp) = parsed.expected_manifest_digest { manifest.manifest_digest = exp; }
        let mut frozen = match sr::FrozenCardBundle::freeze(Instant::from_unix_seconds(parsed.frozen_at_unix_secs), cards) {
            Ok(f) => f, Err(e) => return map_err(e),
        };
        if let Some(exp) = parsed.expected_bundle_digest { frozen.bundle_digest = exp; }
        let tol = match sr::DisplayPrecisionTolerance::new(&parsed.tolerance_id, parsed.tolerance_row_digest, parsed.tolerance_max_tenths_pp) {
            Ok(t) => t, Err(e) => return map_err(e),
        };
        let Some(anc_id) = self.latest_anchor_id.clone() else {
            return self.reply_refusal_for(Some(s), Some("CELL-SCR"), verb, 561, "StaleAnchor", "No retained anchor available.", ExitCode::Conflict, vec![]);
        };
        let Some(anc) = self.anchor_at(&anc_id) else {
            return self.reply_refusal_for(Some(s), Some("CELL-SCR"), verb, 561, "StaleAnchor", "Retained anchor unavailable.", ExitCode::Conflict, vec![]);
        };
        let res = match sr::run(&anc_id, anc.digest(), Instant::from_unix_seconds(parsed.compared_at_unix_secs), &manifest, &frozen, &tol) {
            Ok(r) => r, Err(e) => return map_err(e),
        };
        let audience = if parsed.audience_internal {
            sr::RenderAudience::Internal
        } else {
            sr::RenderAudience::Public { naming_odr: parsed.naming_odr.clone() }
        };
        let summary = match res.render_summary(audience, parsed.note.as_deref()) {
            Ok(txt) => txt, Err(e) => return map_err(e),
        };
        let expose_names = parsed.audience_internal
            || parsed.naming_odr.as_deref().is_some_and(|id| id.starts_with("odr_") && id.len() > 4);
        let cases_json: Vec<JsonValue> = res.cases.values().map(|rec| {
            let mut row = BTreeMap::from([
                ("public_alias".into(), JsonValue::string(&rec.public_alias)),
                ("year".into(), JsonValue::Number(rec.year.to_string())),
                ("card_version".into(), JsonValue::unsigned(u64::from(rec.card_version))),
                ("card_digest".into(), JsonValue::string(rec.card_digest.to_hex())),
                ("outcome".into(), match &rec.outcome {
                    sr::CaseOutcome::Match { recomputed_display_tenths_pp, expected_display_tenths_pp, display_residual_tenths_pp, .. } => JsonValue::Object(BTreeMap::from([
                        ("status".into(), JsonValue::string("match")),
                        ("recomputed_display_tenths_pp".into(), JsonValue::Number(recomputed_display_tenths_pp.to_string())),
                        ("expected_display_tenths_pp".into(), JsonValue::Number(expected_display_tenths_pp.to_string())),
                        ("display_residual_tenths_pp".into(), JsonValue::Number(display_residual_tenths_pp.to_string())),
                    ])),
                    sr::CaseOutcome::Mismatch { recomputed_display_tenths_pp, expected_display_tenths_pp, display_residual_tenths_pp, .. } => JsonValue::Object(BTreeMap::from([
                        ("status".into(), JsonValue::string("mismatch")),
                        ("recomputed_display_tenths_pp".into(), JsonValue::Number(recomputed_display_tenths_pp.to_string())),
                        ("expected_display_tenths_pp".into(), JsonValue::Number(expected_display_tenths_pp.to_string())),
                        ("display_residual_tenths_pp".into(), JsonValue::Number(display_residual_tenths_pp.to_string())),
                    ])),
                    sr::CaseOutcome::Unresolved { reason } => JsonValue::Object(BTreeMap::from([
                        ("status".into(), JsonValue::string("unresolved")),
                        ("reason".into(), JsonValue::string(reason.as_str())),
                    ])),
                }),
                ("attribution_status".into(), match &rec.attribution_status {
                    sr::AttributionStatus::NotLinked => JsonValue::string("not_linked"),
                    sr::AttributionStatus::Qualified { concept_id } => JsonValue::string(format!("qualified:{concept_id}")),
                    sr::AttributionStatus::Withheld { reason, .. } => JsonValue::string(format!("withheld:{reason}")),
                }),
            ]);
            if expose_names {
                row.insert("case_id".into(), JsonValue::string(&rec.case_id));
                row.insert("pipeline_name".into(), JsonValue::string(&rec.pipeline_name));
                row.insert("cid".into(), JsonValue::string(&rec.cid));
                row.insert("docket".into(), JsonValue::string(&rec.docket));
            }
            JsonValue::Object(row)
        }).collect();
        let data = BTreeMap::from([
            ("recipe".into(), JsonValue::string("staff_roe_replay")),
            ("engine".into(), JsonValue::string("fpline-regscreen::recipes::staff_roe_replay::run")),
            ("gate_id".into(), JsonValue::string(res.gate_id)),
            ("stage".into(), JsonValue::string(res.stage)),
            ("claim_kind".into(), JsonValue::string(res.claim_kind)),
            ("gate_class".into(), JsonValue::string(res.gate_class)),
            ("determinism_class".into(), JsonValue::string(res.determinism_class)),
            ("staff_comparable_claim".into(), JsonValue::Bool(res.staff_comparable_claim)),
            ("evidence_origin".into(), JsonValue::string(res.evidence_origin.as_str())),
            ("oracle_id".into(), JsonValue::string(&res.oracle_id)),
            ("oracle_manifest_digest".into(), JsonValue::string(res.oracle_manifest_digest.to_hex())),
            ("frozen_cards_digest".into(), JsonValue::string(res.frozen_cards_digest.to_hex())),
            ("result_digest".into(), JsonValue::string(res.result_digest.to_hex())),
            ("matched".into(), JsonValue::unsigned(res.matched as u64)),
            ("mismatched".into(), JsonValue::unsigned(res.mismatched as u64)),
            ("unresolved".into(), JsonValue::unsigned(res.unresolved as u64)),
            ("denominator_all".into(), JsonValue::unsigned(res.denominator_all as u64)),
            ("denominator_supported".into(), JsonValue::unsigned(res.denominator_supported as u64)),
            ("summary".into(), JsonValue::string(&summary)),
            ("cases".into(), JsonValue::Array(cases_json)),
        ]);
        self.reply_ok(verb, Some(anc_id), data, format!("staff_roe_replay KA-RB-GAS: {}/{} all, {}/{} supported ({} unresolved)", res.matched, res.denominator_all, res.matched, res.denominator_supported, res.unresolved))
    }
}
