//! Wave-24 live adapters: `BD-084`/`BD-057` (`cross_schedule_fuel`), `BD-078`/`BD-410`
//! (`multiplier_notice`), `BD-072` (`CrosswalkHistory` get/join/explain), and `BD-076` (`Workpaper`).
mod identity;
pub(crate) use identity::check_filing_sources;

use crate::daemon::{ServiceNode, ServiceReply, optional_opt_str_arg, optional_str_arg};
use crate::session::VerifiedSession;
use crate::witness_verbs::parse_int_arg;
use fpline_claim::filing_quarters::{FilingQuarterBinding, FilingQuarterContract, FilingQuarterInputs, FilingQuarterRequest, FilingQuarterSource};
use fpline_claim::{FilingAdmission, FilingHistory, Projected, QueryCut, ViewContext};
use fpline_core::rate_basis::{RateBasisAuthority, RateBasisKnowledgeCut};
use fpline_core::{Digest, RuntimeId};
use fpline_crosswalk::history as xwh;
use fpline_crosswalk::identity as xwi;
use fpline_crosswalk::matching as xwm;
use fpline_envelope::{ExitCode, JsonValue};
use fpline_filing::witness_codec as wc;
use fpline_ratebase::kahn::QuantileConvention;
use fpline_ratebase::workpaper as wp;
use fpline_regscreen::cross_schedule_fuel as csf;
use fpline_regscreen::multiplier as mul;
use fpline_regscreen::notice_source as ns;
use fpline_time::Instant;
use fpline_units::Rational;
use std::collections::{BTreeMap, BTreeSet};

use fpline_units::rational::format_rational as rat_str;
fn fuel_class_str(c: csf::FuelScreenClass) -> String {
    match c { csf::FuelScreenClass::Consistent => "consistent".into(), csf::FuelScreenClass::ExplainedSubtotal => "explained_subtotal".into(), csf::FuelScreenClass::ExplainedDocumentary(cause) => format!("explained_documentary:{}", cause.as_str()), csf::FuelScreenClass::IssuerDiscrepancy => "issuer_discrepancy".into(), csf::FuelScreenClass::MissingInputs => "missing_inputs".into(), csf::FuelScreenClass::Unsupported(u) => format!("unsupported:{u:?}") }
}
fn build_pin(p: &wc::ParsedSourcePinSpec, adms: &mut BTreeMap<Digest, FilingAdmission>) -> Result<mul::SourcePin, mul::MultiplierError> {
    let pin = mul::SourcePin::from_supplied(mul::SourcePinSpec { world: p.world.clone(), receipt: p.receipt.clone(), receipt_digest: p.receipt_digest, source_sha256: p.source_sha256, locator: p.locator.clone(), vintage: p.vintage.clone(), publication_time: p.publication_time, available_to_decider: p.available_to_decider, sequence: p.sequence })?;
    let adm = FilingAdmission { sequence: p.sequence, ordinal: p.admission_ordinal, available_to_decider: p.available_to_decider, witness: p.receipt_digest, restrictions: p.admission_restrictions.clone() };
    if let Some(prev) = adms.get(&pin.fingerprint()) && prev != &adm {
        return Err(mul::MultiplierError::Invalid("conflicting source admissions"));
    }
    adms.insert(pin.fingerprint(), adm);
    Ok(pin)
}
fn build_mset(ms: &wc::ParsedMonthlySetSpec, adms: &mut BTreeMap<Digest, FilingAdmission>) -> Result<mul::MonthlySet, mul::MultiplierError> {
    let source = build_pin(&ms.source, adms)?;
    let observations = ms.observations.iter().map(|o| Ok(mul::MonthlyObservation {
        series_id: o.series_id.clone(), period: o.period, release_vintage: o.release_vintage.clone(), raw_token: o.raw_token.clone(),
        status: match o.status.as_str() { "preliminary" => mul::ObservationStatus::Preliminary, "final" => mul::ObservationStatus::Final, _ => mul::ObservationStatus::Unmarked },
        source: build_pin(&o.source, adms)?,
    })).collect::<Result<Vec<_>, mul::MultiplierError>>()?;
    mul::MonthlySet::from_supplied(mul::MonthlySetSpec { series_id: ms.series_id.clone(), calendar_year: ms.calendar_year, release_vintage: ms.release_vintage.clone(), source, observations })
}
fn parse_xw_ent(k: &str, id: &str) -> Result<xwi::EntityRef, xwi::CrosswalkError> { xwi::EntityRef::parse_kind_id(k, id) }
fn parse_xw_sch(s: &str) -> Result<xwi::IdentifierScheme, xwi::CrosswalkError> {
    xwi::IdentifierScheme::from_wire_str(s).ok_or(xwi::CrosswalkError::Invalid("unknown identifier scheme"))
}
fn ent_pair(e: &xwi::EntityRef) -> (&'static str, &str) { e.kind_and_id() }
fn lstate_str(st: xwh::LinkState) -> &'static str { match st { xwh::LinkState::Known => "known", xwh::LinkState::Estimated => "estimated", xwh::LinkState::Conflicted => "conflicted", xwh::LinkState::Retired => "retired" } }
fn map_wp_src(s: &wc::ParsedWorkpaperSourceId) -> wp::WorkpaperSourceId {
    match s { wc::ParsedWorkpaperSourceId::Workbook(h) => wp::WorkpaperSourceId::Workbook(*h), wc::ParsedWorkpaperSourceId::Mapping(d) => wp::WorkpaperSourceId::Mapping(*d), wc::ParsedWorkpaperSourceId::Basis(d) => wp::WorkpaperSourceId::Basis(*d), wc::ParsedWorkpaperSourceId::Exclusion(d) => wp::WorkpaperSourceId::Exclusion(*d) }
}
fn wb_txt(c: &wc::ParsedWorkbookCellVal) -> Result<wp::WorkbookText, wp::WorkpaperError> { wp::WorkbookText::new(wp::WorkbookCell::new(&c.sheet, &c.a1)?, &c.raw) }
fn wb_dec(c: &wc::ParsedWorkbookCellVal) -> Result<wp::WorkbookDecimal, wp::WorkpaperError> { wp::WorkbookDecimal::new(wp::WorkbookCell::new(&c.sheet, &c.a1)?, &c.raw) }
fn wp_ep(ep: &wc::ParsedWorkpaperEndpoint) -> Result<wp::WorkpaperEndpoint, wp::WorkpaperError> {
    Ok(wp::WorkpaperEndpoint { year: ep.year, cost: wb_dec(&ep.cost)?, currency: ep.currency, barrel_miles: wb_dec(&ep.barrel_miles)?, barrel_mile_basis: ep.barrel_mile_basis.clone() })
}

impl ServiceNode {
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn resolve_qsrc(&self, s: &VerifiedSession, ctx: &str, verb: &str, hist: &FilingHistory, b: &wc::ParsedFilingBinding, pol: &fpline_claim::FilingVintagePolicy, cut: &QueryCut, vctx: &ViewContext<'_>) -> Result<FilingQuarterSource, ServiceReply> {
        let selected = self.proj_filing_opt(s, ctx, verb, hist, b.cell.clone(), b.extraction.clone(), pol, cut, b.read_mode, b.require_fact.clone(), vctx)?;
        Ok(FilingQuarterSource { binding: FilingQuarterBinding { cell: b.cell.clone(), extraction: b.extraction.clone(), source_sha256s: b.source_sha256s.clone(), expected_fact: b.require_fact.clone() }, selected })
    }

    pub(crate) fn run_admitted_cross_schedule_fuel_screen(&self, s: &VerifiedSession, args: &BTreeMap<String, JsonValue>, verb: &str) -> ServiceReply {
        self.run_cross_schedule_fuel_inner(s, args, verb).unwrap_or_else(|r| r)
    }
    fn run_cross_schedule_fuel_inner(&self, s: &VerifiedSession, args: &BTreeMap<String, JsonValue>, verb: &str) -> Result<ServiceReply, ServiceReply> {
        let mid = optional_opt_str_arg(args, "mapping_id").map_err(|m| self.w_usage(s, "CELL-SCR", verb, "InvalidMappingId", m))?.ok_or_else(|| self.w_usage(s, "CELL-SCR", verb, "MissingMappingId", "cross_schedule_fuel requires --mapping-id."))?;
        let sp = match optional_str_arg(args, "screen_purpose", "reported_arithmetic").map_err(|m| self.w_usage(s, "CELL-SCR", verb, "InvalidPurpose", m))? {
            "reported_arithmetic" => csf::CrossSchedulePurpose::ReportedArithmetic, "meter_bias" => csf::CrossSchedulePurpose::MeterBias,
            "lauf_behavior" => csf::CrossSchedulePurpose::LaufBehavior, "physical_capacity" => csf::CrossSchedulePurpose::PhysicalCapacity,
            _ => return Err(self.w_usage(s, "CELL-SCR", verb, "InvalidPurpose", "screen_purpose must be reported_arithmetic|meter_bias|lauf_behavior|physical_capacity.")),
        };
        let (aid, fil_seq, cut, _) = self.resolve_witness_cut(s, "CELL-SCR", verb, args)?;
        let store = self.replay_witness_store(s, verb, Some(fil_seq))?;
        let spec = store.cross_schedule_fuel(&mid).map_err(|e| self.w_err(s, "CELL-SCR", verb, e, false))?;
        let (viewer, usage, policy) = self.resolve_cut_and_view(&store, s, "CELL-SCR", verb, args, "internal-cross-schedule-fuel", false, &cut)?;
        let vctx = ViewContext { viewer: &viewer, policy, usage: &usage };
        let hist = store.build_filing_history(spec.scope.clone(), &spec.scope_tag).map_err(|e| self.w_err(s, "CELL-SCR", verb, e, false))?;
        let mut cases = Vec::with_capacity(spec.cases.len());
        let mut cer_map = BTreeMap::new();
        for c in &spec.cases {
            let system = match &c.system_scope {
                wc::ParsedFuelSystemScope::LegacyPageLines => csf::FuelSystemScope::LegacyPageLines,
                wc::ParsedFuelSystemScope::Xbrl { system_axis, system_member, station_axis } => csf::FuelSystemScope::Xbrl { system_axis: system_axis.clone(), system_member: system_member.clone(), station_axis: station_axis.clone() },
            };
            let station_fuel = c.station_fuel.as_ref().map(|sf| -> Result<csf::StationFuelInputs, ServiceReply> {
                let p520 = self.resolve_qsrc(s, "CELL-SCR", verb, &hist, &sf.page520_fuel, &spec.vintage_policy, &cut, &vctx)?;
                let mut stations = Vec::with_capacity(sf.stations.len());
                for r in &sf.stations {
                    let role = match &r.role {
                        wc::ParsedStationRowRole::Fuel => csf::StationRowRole::Fuel,
                        wc::ParsedStationRowRole::DeclaredSubtotal { source, locator } => csf::StationRowRole::DeclaredSubtotal(csf::FuelCitation { source: *source, locator: locator.clone() }),
                        wc::ParsedStationRowRole::NonFuel { source, locator } => csf::StationRowRole::NonFuel(csf::FuelCitation { source: *source, locator: locator.clone() }),
                    };
                    stations.push(csf::StationFuelRow { id: r.id.clone(), role, source: self.resolve_qsrc(s, "CELL-SCR", verb, &hist, &r.source, &spec.vintage_policy, &cut, &vctx)? });
                }
                Ok(csf::StationFuelInputs { page520_fuel: p520, stations })
            }).transpose()?;
            let mut annual_quarters = Vec::with_capacity(c.annual_quarters.len());
            for aq in &c.annual_quarters {
                let line = match aq.line { wc::ParsedPage520Line::Receipts => csf::Page520Line::Receipts, wc::ParsedPage520Line::DeliveriesIncludingFuel => csf::Page520Line::DeliveriesIncludingFuel, wc::ParsedPage520Line::Fuel => csf::Page520Line::Fuel, wc::ParsedPage520Line::Lauf => csf::Page520Line::Lauf, wc::ParsedPage520Line::FiledTotal => csf::Page520Line::FiledTotal };
                let annual = self.resolve_qsrc(s, "CELL-SCR", verb, &hist, &aq.annual, &spec.vintage_policy, &cut, &vctx)?;
                let mut qreqs = Vec::with_capacity(4);
                for q in &aq.quarters {
                    let inputs = match &q.inputs {
                        wc::ParsedQuarterInputs::Direct(b) => FilingQuarterInputs::Direct(self.resolve_qsrc(s, "CELL-SCR", verb, &hist, b, &spec.vintage_policy, &cut, &vctx)?),
                        wc::ParsedQuarterInputs::YtdDifference { current, previous } => FilingQuarterInputs::YtdDifference { current: self.resolve_qsrc(s, "CELL-SCR", verb, &hist, current, &spec.vintage_policy, &cut, &vctx)?, previous: self.resolve_qsrc(s, "CELL-SCR", verb, &hist, previous, &spec.vintage_policy, &cut, &vctx)? },
                        wc::ParsedQuarterInputs::AnnualMinusYtd { annual: a, through_q3 } => FilingQuarterInputs::AnnualMinusYtd { annual: self.resolve_qsrc(s, "CELL-SCR", verb, &hist, a, &spec.vintage_policy, &cut, &vctx)?, through_q3: self.resolve_qsrc(s, "CELL-SCR", verb, &hist, through_q3, &spec.vintage_policy, &cut, &vctx)? },
                    };
                    qreqs.push(FilingQuarterRequest { contract: FilingQuarterContract { mapping_source: q.mapping_source, admission: q.admission.clone(), scope: spec.scope.clone(), cut: cut.clone(), policy: spec.vintage_policy.clone(), respondent: q.respondent.clone(), year: c.year, reporting_utc_offset_seconds: spec.reporting_utc_offset_seconds, family: c.family, vintage: c.vintage.clone(), coordinate: q.coordinate.clone(), basis: spec.energy_basis.clone() }, quarter: q.quarter, inputs });
                }
                let quarters: [FilingQuarterRequest; 4] = qreqs.try_into().map_err(|_| self.w_usage(s, "CELL-SCR", verb, "InvalidQuarters", "expected 4 quarters"))?;
                annual_quarters.push(csf::AnnualQuarterLine { id: aq.id.clone(), line, annual, quarters });
            }
            let peak_day = c.peak_day.as_ref().map(|(del, pk)| -> Result<csf::PeakDayInputs, ServiceReply> {
                Ok(csf::PeakDayInputs { page520_deliveries_including_fuel: self.resolve_qsrc(s, "CELL-SCR", verb, &hist, del, &spec.vintage_policy, &cut, &vctx)?, page518_reported_peak_day: self.resolve_qsrc(s, "CELL-SCR", verb, &hist, pk, &spec.vintage_policy, &cut, &vctx)? })
            }).transpose()?;
            let key = csf::FuelCaseKey { cid: c.cid.clone(), year: c.year, system: c.system.clone() };
            if let Some(cc) = &c.cer_comparison {
                cer_map.insert(key.clone(), self.build_cer_inputs(s, verb, &hist, spec, &c.vintage, cc, &cut, &vctx)?);
            }
            cases.push(csf::CrossScheduleCase { key, system, family: c.family, vintage: c.vintage.clone(), annual_filing_id: c.annual_filing_id.clone(), annual_source: c.annual_source, station_fuel, annual_quarters, peak_day });
        }
        let snap = csf::CrossScheduleSnapshot { id: spec.id.clone(), mapping_source: spec.mapping_source, tolerance_source: spec.tolerance_source, admission: spec.admission.clone(), decision: spec.scope.clone(), cut, policy: spec.vintage_policy.clone(), reporting_utc_offset_seconds: spec.reporting_utc_offset_seconds, energy_basis: spec.energy_basis.clone(), cases };
        let view = self.unwrap_proj(s, "CELL-SCR", verb, snap.project_for_with_cer(sp, &cer_map, &spec.sender, &vctx).map_err(|e| self.w_err(s, "CELL-SCR", verb, e.into(), false))?, csf::CrossScheduleError::refusal_code)?;
        let opt_r = |r: Option<Rational>| r.map_or(JsonValue::Null, |v| JsonValue::string(rat_str(v)));
        let cases_j: Vec<JsonValue> = view.cases.iter().map(|(k, cv)| {
            let mut cm = BTreeMap::from([("cid".into(), JsonValue::string(k.cid.as_str())), ("year".into(), JsonValue::Number(k.year.to_string())), ("system".into(), JsonValue::string(k.system.as_str()))]);
            if let Some(sf_r) = &cv.station_fuel {
                cm.insert("station_fuel".into(), JsonValue::Object(match sf_r {
                    Ok(sf) => BTreeMap::from([("class".into(), JsonValue::string(fuel_class_str(sf.class))), ("raw_station_sum".into(), opt_r(sf.raw_station_sum)), ("adjusted_station_sum".into(), opt_r(sf.adjusted_station_sum)), ("raw_delta".into(), opt_r(sf.raw_delta)), ("adjusted_delta".into(), opt_r(sf.adjusted_delta)), ("tolerance_dth".into(), opt_r(sf.tolerance_dth)), ("subtotal_candidates".into(), JsonValue::Array(sf.subtotal_candidates.iter().map(|x| JsonValue::string(x.as_str())).collect())), ("excluded_subtotal".into(), sf.excluded_subtotal.as_ref().map_or(JsonValue::Null, |x| JsonValue::string(x.as_str())))]),
                    Err(e) => BTreeMap::from([("error".into(), JsonValue::string(e.to_string())), ("refusal_code".into(), e.refusal_code().map_or(JsonValue::Null, |c| JsonValue::unsigned(u64::from(c))))]),
                }));
            }
            cm.insert("annual_quarters".into(), JsonValue::Array(cv.annual_quarters.iter().map(|(qid, res)| JsonValue::Object(match res {
                Ok(aq) => BTreeMap::from([("id".into(), JsonValue::string(qid.as_str())), ("class".into(), JsonValue::string(fuel_class_str(aq.class))), ("quarter_sum".into(), opt_r(aq.quarter_sum)), ("delta".into(), opt_r(aq.delta)), ("quarters_ok".into(), JsonValue::unsigned(aq.quarters.values().filter(|q| q.is_ok()).count() as u64))]),
                Err(e) => BTreeMap::from([("id".into(), JsonValue::string(qid.as_str())), ("error".into(), JsonValue::string(e.to_string()))]),
            })).collect()));
            if let Some(pd_r) = &cv.peak_day {
                cm.insert("peak_day".into(), JsonValue::Object(match pd_r {
                    Ok(pd) => BTreeMap::from([("class".into(), JsonValue::string(fuel_class_str(pd.class))), ("divisor_days".into(), JsonValue::unsigned(u64::from(pd.divisor_days))), ("average_daily_deliveries".into(), opt_r(pd.average_daily_deliveries)), ("capacity".into(), JsonValue::string("unsupported_reported_numbers_only"))]),
                    Err(e) => BTreeMap::from([("error".into(), JsonValue::string(e.to_string()))]),
                }));
            }
            cm.insert("cer_comparison".into(), Self::serialize_cer_comparison(&cv.cer_comparison));
            JsonValue::Object(cm)
        }).collect();
        let eng = if cer_map.is_empty() { "fpline-regscreen::cross_schedule_fuel::CrossScheduleSnapshot::project_for" } else { "fpline-regscreen::cross_schedule_fuel::CrossScheduleSnapshot::project_for_with_cer" };
        let data = BTreeMap::from([("recipe".into(), JsonValue::string("cross_schedule_fuel")), ("engine".into(), JsonValue::string(eng)), ("cut_anchor_id".into(), JsonValue::string(&aid)), ("snapshot_id".into(), JsonValue::string(view.snapshot.id.as_str())), ("case_count".into(), JsonValue::unsigned(cases_j.len() as u64)), ("cases".into(), JsonValue::Array(cases_j))]);
        Ok(self.reply_ok(verb, Some(aid), data, format!("cross_schedule_fuel {}: {} case(s)", view.snapshot.id, view.cases.len())))
    }

    pub(crate) fn run_multiplier_notice_screen(&self, s: &VerifiedSession, args: &BTreeMap<String, JsonValue>, verb: &str) -> ServiceReply {
        self.run_multiplier_notice_inner(s, args, verb).unwrap_or_else(|r| r)
    }
    fn run_multiplier_notice_inner(&self, s: &VerifiedSession, args: &BTreeMap<String, JsonValue>, verb: &str) -> Result<ServiceReply, ServiceReply> {
        let mid = optional_opt_str_arg(args, "mapping_id").map_err(|m| self.w_usage(s, "CELL-SCR", verb, "InvalidMappingId", m))?.ok_or_else(|| self.w_usage(s, "CELL-SCR", verb, "MissingMappingId", "multiplier_notice requires --mapping-id."))?;
        let (aid, fil_seq, cut, _) = self.resolve_witness_cut(s, "CELL-SCR", verb, args)?;
        let store = self.replay_witness_store(s, verb, Some(fil_seq))?;
        let spec = store.multiplier_notice(&mid).map_err(|e| self.w_err(s, "CELL-SCR", verb, e, false))?;
        let (viewer, usage, policy) = self.resolve_cut_and_view(&store, s, "CELL-SCR", verb, args, "internal-multiplier-notice", false, &cut)?;
        let vctx = ViewContext { viewer: &viewer, policy, usage: &usage };
        let selection = self.unwrap_proj(s, "CELL-SCR", verb, store.project_legal_ref(&spec.legal_selection, &cut, &vctx).map_err(|e| self.w_err(s, "CELL-SCR", verb, e, false))?, |e| e.refusal_code())?;
        let internal_sender = spec.sender.join(&fpline_claim::Label::new([fpline_claim::Restriction::Internal]).map_err(|e| self.w_err(s, "CELL-SCR", verb, e.into(), false))?).map_err(|e| self.w_err(s, "CELL-SCR", verb, e.into(), false))?;
        let pre = fpline_claim::project_legal_calculation(&spec.world, &[&selection], &spec.all_restrictions(), &internal_sender, &vctx, || Ok::<(), ns::NoticeSourceError>(())).map_err(|e| self.w_err(s, "CELL-SCR", verb, e.into(), false))?;
        self.unwrap_proj(s, "CELL-SCR", verb, pre, ns::NoticeSourceError::refusal_code)?;
        let mut pin_adm = BTreeMap::new();
        let me = |e: mul::MultiplierError| self.w_code(s, "CELL-SCR", verb, e.refusal_code(), "MultiplierRefused", e);
        let prior_set = build_mset(&spec.prior_monthly_set, &mut pin_adm).map_err(&me)?;
        let recent_set = build_mset(&spec.recent_monthly_set, &mut pin_adm).map_err(&me)?;
        let history = spec.history.iter().map(|h| Ok(mul::NoticeHistoryEvidence {
            role: match h.role.as_str() { "order" => mul::NoticeHistoryRole::Order, "erratum" => mul::NoticeHistoryRole::Erratum, "reinstatement" => mul::NoticeHistoryRole::Reinstatement, _ => mul::NoticeHistoryRole::Supersession },
            accession: h.accession.clone(), effective: h.effective, source: build_pin(&h.source, &mut pin_adm)?,
        })).collect::<Result<Vec<_>, mul::MultiplierError>>().map_err(&me)?;
        let auth_fact = RuntimeId::parse(&spec.authority_fact_id.to_string()).map_err(|e| self.w_usage(s, "CELL-SCR", verb, "InvalidAuthorityFact", e))?;
        let context = mul::NoticeContext {
            world: spec.world.clone(), cut: RateBasisKnowledgeCut { anchor: cut.anchor().clone(), sequence: cut.sequence(), at_unix_seconds: cut.at().unix_seconds() },
            index_year: spec.index_year, notice_version: spec.notice_version.clone(), accession: spec.accession.clone(), docket: spec.docket.clone(), effective: spec.effective,
            reporting_utc_offset_seconds: spec.reporting_utc_offset_seconds, notice_source: build_pin(&spec.notice_source, &mut pin_adm).map_err(&me)?,
            selection_source: build_pin(&spec.selection_source, &mut pin_adm).map_err(&me)?, authority: RateBasisAuthority { fact: auth_fact, clause: spec.authority_clause.clone(), status: spec.authority_status }, history,
        };
        let annual_precision = match &spec.annual_precision {
            wc::ParsedAnnualPrecision::PublishedFigures { decimal_places, prior, recent } => mul::AnnualPrecision::PublishedFigures {
                decimal_places: *decimal_places,
                prior: mul::PublishedAnnualFigure { year: prior.year, raw_token: prior.raw_token.clone(), source: build_pin(&prior.source, &mut pin_adm).map_err(&me)? },
                recent: mul::PublishedAnnualFigure { year: recent.year, raw_token: recent.raw_token.clone(), source: build_pin(&recent.source, &mut pin_adm).map_err(&me)? },
            },
            wc::ParsedAnnualPrecision::RoundedMonthlyMean { decimal_places, rounding_id, rounding_mode, rounding_source } => mul::AnnualPrecision::RoundedMonthlyMean {
                decimal_places: *decimal_places, rounding: mul::PinnedRounding { id: rounding_id.clone(), mode: *rounding_mode, source: build_pin(rounding_source, &mut pin_adm).map_err(&me)? },
            },
            wc::ParsedAnnualPrecision::Unstated => mul::AnnualPrecision::Unstated,
        };
        let notice = mul::NoticeBasis::from_supplied(mul::NoticeBasisSpec {
            context, series_id: spec.series_id.clone(), monthly_calendar: mul::MonthlyCalendar::CalendarYear,
            prior_monthly_set: prior_set.fingerprint(), recent_monthly_set: recent_set.fingerprint(), annual_precision,
            adjustment_token: spec.adjustment_token.clone(), signed_adjustment: spec.signed_adjustment,
            adjustment_source: build_pin(&spec.adjustment_source, &mut pin_adm).map_err(&me)?,
            multiplier_rounding: mul::PinnedRounding { id: spec.multiplier_rounding_id.clone(), mode: spec.multiplier_rounding_mode, source: build_pin(&spec.multiplier_rounding_source, &mut pin_adm).map_err(&me)? },
            published_multiplier_token: spec.published_multiplier_token.clone(), published_multiplier_source: build_pin(&spec.published_multiplier_source, &mut pin_adm).map_err(&me)?,
        }).map_err(&me)?;
        let recon = mul::reconstruct(&notice, &prior_set, &recent_set).map_err(&me)?;
        let mut seen = BTreeSet::new();
        let sources: Vec<_> = recon.material_sources().into_iter().filter_map(|p| { let fp = p.fingerprint(); (seen.insert(fp)).then(|| pin_adm.get(&fp).map(|a| ns::NoticeSourceAdmission { source_fingerprint: fp, admission: a.clone() })).flatten() }).collect();
        let ns_spec = ns::NoticeSourceSpec {
            reconstruction: recon.clone(),
            extraction: ns::NoticeExtractionBinding { reconstruction_fingerprint: recon.fingerprint(), selection_fingerprint: selection.fingerprint(), expected_status_witness: spec.expected_status_witness, published_text_sha256: spec.published_text_sha256, admission: spec.extraction_admission.clone() },
            selection, sources, sender: spec.sender.clone(),
        };
        let ap = ns::assess_notice(&ns_spec, &vctx).map_err(|e| self.w_err(s, "CELL-SCR", verb, e.into(), false))?;
        let admitted = match ap {
            Projected::Visible(Err(ns::NoticeSourceError::Multiplier(mul::MultiplierError::PublishedMismatch { computed_millionths, published_millionths }))) => {
                let diag = BTreeMap::from([("recipe".into(), JsonValue::string("multiplier_notice")), ("cut_anchor_id".into(), JsonValue::string(&aid)), ("computed_millionths".into(), JsonValue::Number(computed_millionths.to_string())), ("published_millionths".into(), JsonValue::Number(published_millionths.to_string())), ("residual_millionths".into(), JsonValue::Number((computed_millionths - published_millionths).to_string())), ("matches_published".into(), JsonValue::Bool(false)), ("reconstruction_fingerprint".into(), JsonValue::string(recon.fingerprint().to_hex()))]);
                let reply = self.reply_refusal_for(Some(s), Some("CELL-SCR"), verb, 201, "PublishedMismatch", "Reconstructed multiplier differs from published notice at six decimals.", ExitCode::DomainLaw, vec![]);
                return Err(Self::screen_refusal_with_data(verb, reply, diag));
            }
            other => self.unwrap_proj(s, "CELL-SCR", verb, other, ns::NoticeSourceError::refusal_code)?,
        };
        let view = self.unwrap_proj(s, "CELL-SCR", verb, admitted.project(&vctx).map_err(|e| self.w_err(s, "CELL-SCR", verb, e.into(), false))?, ns::NoticeSourceError::refusal_code)?;
        let data = BTreeMap::from([
            ("recipe".into(), JsonValue::string("multiplier_notice")), ("engine".into(), JsonValue::string("fpline-regscreen::multiplier::reconstruct+notice_source::assess_notice")),
            ("status".into(), JsonValue::string(view.status())), ("cut_anchor_id".into(), JsonValue::string(&aid)), ("accession".into(), JsonValue::string(&view.accession)),
            ("version".into(), JsonValue::string(&view.version)), ("docket".into(), JsonValue::string(&view.docket)), ("index_year".into(), JsonValue::Number(view.index_year.to_string())),
            ("computed_millionths".into(), JsonValue::Number(recon.computed_millionths().to_string())), ("published_millionths".into(), JsonValue::Number(view.published_millionths.to_string())),
            ("matches_published".into(), JsonValue::Bool(recon.matches_published())), ("residual_millionths".into(), JsonValue::Number(recon.residual_millionths().unwrap_or(0).to_string())),
            ("exact_unrounded".into(), JsonValue::string(rat_str(recon.exact_unrounded()))), ("raw_monthly_unrounded".into(), JsonValue::string(rat_str(recon.raw_monthly_unrounded()))),
            ("source_reference".into(), JsonValue::string(&view.source_reference)), ("selected_fact".into(), JsonValue::string(view.selected_fact.to_string())),
            ("legal_status".into(), JsonValue::string(format!("{:?}", view.legal_status))), ("status_witness".into(), JsonValue::string(view.status_witness.to_hex())),
            ("reconstruction_fingerprint".into(), JsonValue::string(view.reconstruction_fingerprint.to_hex())), ("notice_fingerprint".into(), JsonValue::string(view.notice_fingerprint.to_hex())),
            ("view_fingerprint".into(), JsonValue::string(view.fingerprint.to_hex())),
        ]);
        Ok(self.reply_ok(verb, Some(aid), data, format!("multiplier_notice {}: computed={} published={}", view.source_reference, recon.computed_millionths(), view.published_millionths)))
    }

    pub(crate) fn run_crosswalk_history_query(&self, s: &VerifiedSession, args: &BTreeMap<String, JsonValue>, verb: &str, explain_mode: bool) -> ServiceReply {
        self.run_crosswalk_history_inner(s, args, verb, explain_mode).unwrap_or_else(|r| r)
    }
    fn run_crosswalk_history_inner(&self, s: &VerifiedSession, args: &BTreeMap<String, JsonValue>, verb: &str, explain_mode: bool) -> Result<ServiceReply, ServiceReply> {
        let hid = optional_opt_str_arg(args, "history_id").map_err(|m| self.w_usage(s, "CELL-FIL", verb, "InvalidHistoryId", m))?.ok_or_else(|| self.w_usage(s, "CELL-FIL", verb, "MissingHistoryId", "Missing --history-id."))?;
        let (_, fil_seq, cut, _) = self.resolve_witness_cut(s, "CELL-FIL", verb, args)?;
        let valid_at = Instant::from_unix_seconds(if args.get("valid_at_unix_secs").is_none_or(|x| matches!(x, JsonValue::Null)) { cut.at().unix_seconds() } else { parse_int_arg::<i64>(args, "valid_at_unix_secs").map_err(|m| self.w_usage(s, "CELL-FIL", verb, "InvalidValidAt", m))? });
        let store = self.replay_witness_store(s, verb, Some(fil_seq))?;
        let spec = store.crosswalk_history(&hid).map_err(|e| self.w_err(s, "CELL-FIL", verb, e, false))?;
        let (viewer, usage, policy) = self.resolve_cut_and_view(&store, s, "CELL-FIL", verb, args, "internal-crosswalk", false, &cut)?;
        let viewer = self.review_viewer(&store, s, verb, "CELL-FIL", &cut, viewer.purpose().as_str(), &usage, "internal-crosswalk")?;
        let vctx = ViewContext { viewer: &viewer, policy, usage: &usage };
        let (history, link_map) = self.admitted_crosswalk(s, verb, &store, spec, &cut, &vctx)?;
        let query = identity::Lookup { history: &history, spec, cut: &cut, valid_at, context: &vctx };
        if args.contains_key("compare_to") {
            if explain_mode || args.contains_key("name") || args.contains_key("link_id") {
                return Err(self.w_usage(s, "CELL-FIL", verb, "InvalidComparison", "Compare two identifiers without a name or link override."));
            }
            return self.compare_companies(s, args, &hid, &query);
        }
        self.single_crosswalk(s, verb, args, explain_mode, &hid, &query, &link_map)
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn review_viewer(&self, store: &wc::AdmittedWitnessStore, s: &VerifiedSession,
        verb: &str, cell: &str, cut: &QueryCut, purpose: &str, usage: &fpline_claim::DisclosureUse, venue: &str,
    ) -> Result<fpline_claim::ViewerContext, ServiceReply> {
        if usage.form != fpline_claim::DisclosureForm::TypedValue
            || !matches!(&usage.venue, fpline_claim::DisclosureVenue::Internal(id) if id.as_str() == venue)
        {
            return Err(self.w_usage(s, cell, verb, "InvalidDisclosureUse", format!("Review requires a typed disclosure for {venue}.")));
        }
        // A historical decision must not move the reader's rights back in time.
        let now = self.observe_record_time().map_err(|_| self.w_code(s, cell, verb,
            Some(542), "ClockUnavailable", "Current disclosure time is unavailable."))?.observed_at();
        if cut.at() > now || self.anchor_at(cut.anchor().as_str()).is_none_or(|anchor| cut.at() > anchor.record_time.supported().earliest()) {
            return Err(self.w_code(s, cell, verb, Some(208), "AvailabilityLookahead",
                "The decision time exceeds the served anchor or current disclosure time."));
        }
        store.build_viewer(&s.principal_id, purpose, now).map_err(|e| self.w_err(s, cell, verb, e, false))
    }

    fn admitted_crosswalk(&self, s: &VerifiedSession, verb: &str, store: &wc::AdmittedWitnessStore,
        spec: &wc::ParsedCrosswalkHistorySpec, cut: &QueryCut, vctx: &ViewContext<'_>,
    ) -> Result<(xwh::CrosswalkHistory, BTreeMap<String, Digest>), ServiceReply> {
        let xe = |e: xwi::CrosswalkError| self.w_code(s, "CELL-FIL", verb, e.refusal_code(), "CrosswalkRefused", e);
        let fhist = spec.evidence.iter().any(|e| matches!(e.kind, wc::ParsedXwalkEvidenceKind::Filing { .. })).then(|| store.build_filing_history(spec.scope.clone(), &spec.scope_tag).map_err(|e| self.w_err(s, "CELL-FIL", verb, e, false))).transpose()?;
        let origins = fhist.as_ref().map(|_| identity::filing_origins(spec)).unwrap_or_default();
        let (mut ev_map, mut evidence) = (BTreeMap::new(), Vec::with_capacity(spec.evidence.len()));
        for ev in &spec.evidence {
            let built = match &ev.kind {
                wc::ParsedXwalkEvidenceKind::Snapshot { grain, source_key, url, retrieved_at, raw_sha256, content_digest, schema_sha256, parser, table, row, column, valid, admission, manifest, issuer_assertion } => {
                    let g = match grain.as_str() {
                        "ferc_dbf_respondent" => xwi::SourceGrain::FercDbfRespondent, "phmsa_opid" => xwi::SourceGrain::PhmsaOpid,
                        "npms_county_mileage" => xwi::SourceGrain::NpmsCountyMileage, "eia176_company" => xwi::SourceGrain::Eia176Company,
                        "cer_company" => xwi::SourceGrain::CerCompany, "cer_key_point" => xwi::SourceGrain::CerKeyPoint,
                        "match_model" => xwi::SourceGrain::MatchModel, "method_registry" => xwi::SourceGrain::MethodRegistry,
                        _ => return Err(self.w_usage(s, "CELL-FIL", verb, "InvalidGrain", format!("unknown grain `{grain}`"))),
                    };
                    let man = manifest.as_ref().map(|mm| xwi::SnapshotManifest::from_admitted(xwi::SnapshotManifestSpec { source: mm.source, opid_sha256: mm.opid_sha256, county_mileage_sha256: mm.county_mileage_sha256, eia176_company_sha256: mm.eia176_company_sha256, vintage: mm.vintage.clone(), admission: mm.admission.clone(), review_source: mm.review_source, review_admission: mm.review_admission.clone() })).transpose().map_err(&xe)?;
                    let ia = issuer_assertion.as_ref().map(|a| Ok::<_, xwi::CrosswalkError>(xwi::IssuerAssertion { identifier: xwi::Identifier::new(parse_xw_sch(&a.scheme)?, &a.identifier)?, entity: parse_xw_ent(&a.entity_kind, &a.entity_id)? })).transpose().map_err(&xe)?;
                    xwi::Evidence::from_snapshot(xwi::SnapshotRow::from_admitted(xwi::SnapshotRowSpec { world: spec.scope.world.clone(), grain: g, source_key: source_key.clone(), url: url.clone(), retrieved_at: *retrieved_at, raw_sha256: *raw_sha256, content_digest: *content_digest, schema_sha256: *schema_sha256, parser: parser.clone(), locator: xwi::RowLocator { table: table.clone(), row: row.clone(), column: column.clone() }, valid: *valid, admission: admission.clone(), manifest: man, issuer_assertion: ia }).map_err(&xe)?)
                }
                wc::ParsedXwalkEvidenceKind::Filing { binding, entity_kind, entity_id, source_url, retrieved_at } => {
                    let fh = fhist.as_ref().ok_or_else(|| self.w_usage(s, "CELL-FIL", verb, "MissingFilingHistory", "missing filing history"))?;
                    let vp = spec.vintage_policy.as_ref().ok_or_else(|| self.w_usage(s, "CELL-FIL", verb, "MissingVintagePolicy", "filing evidence requires vintage_policy"))?;
                    let receipt_cut = match origins.get(ev.ref_id.as_str()) {
                        Some((seq, Some(at))) => QueryCut::new(cut.anchor().clone(), cut.sequence().min(*seq), cut.at().min(*at))
                            .map_err(|e| self.w_err(s, "CELL-FIL", verb, e.into(), false))?,
                        Some((_, None)) => return Err(xe(xwi::CrosswalkError::VintageUnspecified)),
                        None => cut.clone(),
                    };
                    let p = wc::AdmittedWitnessStore::project_filing_binding(fh, binding.cell.clone(), binding.extraction.clone(), vp.clone(), receipt_cut, binding.read_mode, binding.require_fact.clone(), vctx).map_err(|e| self.w_err(s, "CELL-FIL", verb, e.into(), false))?;
                    let sel = self.unwrap_proj(s, "CELL-FIL", verb, p, |e| Some(wc::WitnessError::Filing(e.clone()).refusal_code()))?;
                    check_filing_sources(&sel, binding).map_err(&xe)?;
                    xwi::Evidence::from_filing(sel, parse_xw_ent(entity_kind, entity_id).map_err(&xe)?, source_url.clone(), *retrieved_at).map_err(&xe)?
                }
            };
            ev_map.insert(ev.ref_id.clone(), built.id());
            evidence.push(built);
        }
        let rev_set = |refs: &BTreeSet<String>| refs.iter().map(|r| ev_map.get(r).copied().ok_or_else(|| self.w_code(s, "CELL-FIL", verb, Some(246), "NoProvenance", format!("unknown evidence_ref `{r}`")))).collect::<Result<BTreeSet<_>, _>>();
        let companies = spec.companies.iter().map(|c| {
            let kind = match c.kind.as_str() { "pipeline_company" => xwi::CompanyKind::PipelineCompany, "partnership" => xwi::CompanyKind::Partnership, "parent" => xwi::CompanyKind::Parent, "operator_services" => xwi::CompanyKind::OperatorServices, "shipper" => xwi::CompanyKind::Shipper, "producer" => xwi::CompanyKind::Producer, "ldc" => xwi::CompanyKind::Ldc, _ => return Err(self.w_usage(s, "CELL-FIL", verb, "InvalidCompanyKind", "unknown company kind")) };
            xwh::Company::from_admitted(xwh::CompanySpec { world: spec.scope.world.clone(), id: xwi::CompanyId::parse(&c.id).map_err(&xe)?, legal_name: c.legal_name.clone(), aliases: c.aliases.clone(), kind, valid: c.valid, evidence: rev_set(&c.evidence_refs)?, admission: c.admission.clone() }).map_err(&xe)
        }).collect::<Result<Vec<_>, _>>()?;
        let points = spec.points.iter().map(|p| xwh::KeyPoint::from_admitted(xwh::KeyPointSpec { world: spec.scope.world.clone(), id: xwi::KeyPointId::parse(&p.id).map_err(&xe)?, name: p.name.clone(), valid: p.valid, evidence: rev_set(&p.evidence_refs)?, admission: p.admission.clone() }).map_err(&xe)).collect::<Result<Vec<_>, _>>()?;
        let respondents = spec.respondents.iter().map(|r| xwh::JurisdictionalRespondent::from_admitted(xwh::JurisdictionalRespondentSpec { world: spec.scope.world.clone(), cid: xwi::Identifier::new(xwi::IdentifierScheme::FercCid, &r.cid).map_err(&xe)?, company: xwi::CompanyId::parse(&r.company_id).map_err(&xe)?, forms: r.forms.clone(), valid: r.valid, evidence: rev_set(&r.evidence_refs)?, admission: r.admission.clone() }).map_err(&xe)).collect::<Result<Vec<_>, _>>()?;
        let (mut link_map, mut links) = (BTreeMap::new(), Vec::with_capacity(spec.links.len()));
        for l in &spec.links {
            let id_v = xwi::Identifier::new(parse_xw_sch(&l.scheme).map_err(&xe)?, &l.identifier).map_err(&xe)?;
            let ent = parse_xw_ent(&l.entity_kind, &l.entity_id).map_err(&xe)?;
            let evs = rev_set(&l.evidence_refs)?;
            let method = match &l.method {
                wc::ParsedXwalkLinkMethod::IssuerExact { evidence_ref } => xwh::MatchMethod::IssuerExact { evidence: ev_map.get(evidence_ref).copied().ok_or_else(|| self.w_code(s, "CELL-FIL", verb, Some(246), "NoProvenance", format!("unknown evidence_ref `{evidence_ref}`")))? },
                wc::ParsedXwalkLinkMethod::Statistical { technique, prior, model_source, model_registry, features } => {
                    let tech = match technique.as_str() { "normalized_name" => xwh::MatchTechnique::NormalizedName, "name_commodity_state" => xwh::MatchTechnique::NameCommodityState, "county_footprint" => xwh::MatchTechnique::CountyFootprint, "spatial" => xwh::MatchTechnique::Spatial, "manual" => xwh::MatchTechnique::Manual, _ => return Err(self.w_usage(s, "CELL-FIL", verb, "InvalidTechnique", "unknown match technique")) };
                    let prior_f: f64 = prior.parse().map_err(|_| self.w_usage(s, "CELL-FIL", verb, "InvalidPrior", "invalid prior float"))?;
                    let (mut fp, mut cmps) = (Vec::with_capacity(features.len()), BTreeMap::new());
                    for f in features {
                        let feat = match f.feature.as_str() { "name" => xwm::Feature::Name, "commodity" => xwm::Feature::Commodity, "states" => xwm::Feature::States, "counties" => xwm::Feature::Counties, "coordinates" => xwm::Feature::Coordinates, _ => return Err(self.w_usage(s, "CELL-FIL", verb, "InvalidFeature", "unknown feature")) };
                        let (mf, uf): (f64, f64) = (f.m.parse().map_err(|_| self.w_usage(s, "CELL-FIL", verb, "InvalidProb", "invalid m"))?, f.u.parse().map_err(|_| self.w_usage(s, "CELL-FIL", verb, "InvalidProb", "invalid u"))?);
                        fp.push(xwm::FeatureParameters::new(feat, mf, uf).map_err(|e| self.w_usage(s, "CELL-FIL", verb, "InvalidFsModel", e))?);
                        cmps.insert(feat, match f.comparison.as_str() { "agree" => xwm::Comparison::Agree, "disagree" => xwm::Comparison::Disagree, "unavailable" => xwm::Comparison::Unavailable(f.unavailable_reason.clone().ok_or_else(|| self.w_usage(s, "CELL-FIL", verb, "InvalidComparison", "missing unavailable_reason"))?), _ => return Err(self.w_usage(s, "CELL-FIL", verb, "InvalidComparison", "unknown comparison")) });
                    }
                    let md = xwm::FsModel::parameter_digest(prior_f, &fp).map_err(|e| self.w_usage(s, "CELL-FIL", verb, "InvalidFsModel", e))?;
                    let model = xwm::FsModel::new(prior_f, fp, xwm::ModelBinding { source: *model_source, registry: *model_registry, model: md }).map_err(|e| self.w_usage(s, "CELL-FIL", verb, "InvalidFsModel", e))?;
                    let score = xwm::score(&model, xwh::candidate_input_digest(&spec.scope.world, &id_v, &ent, l.valid, &evs), cmps).map_err(|e| self.w_usage(s, "CELL-FIL", verb, "InvalidFsScore", e))?;
                    xwh::MatchMethod::Statistical { technique: tech, score }
                }
            };
            let built = xwh::IdentifierLink::from_admitted(xwh::LinkSpec { world: spec.scope.world.clone(), identifier: id_v, entity: ent, valid: l.valid, method, evidence: evs, admission: l.admission.clone() }).map_err(&xe)?;
            link_map.insert(l.ref_id.clone(), built.id());
            links.push(built);
        }
        let events = spec.events.iter().map(|ev| {
            let kind = match &ev.kind {
                wc::ParsedXwalkEventKind::Retire { link_ref } => xwh::LinkEventKind::Retire { link: link_map.get(link_ref).copied().ok_or_else(|| self.w_code(s, "CELL-FIL", verb, Some(246), "NoProvenance", "unknown link_ref"))? },
                wc::ParsedXwalkEventKind::Supersede { predecessor_ref, successor_ref } => xwh::LinkEventKind::Supersede { predecessor: link_map.get(predecessor_ref).copied().ok_or_else(|| self.w_code(s, "CELL-FIL", verb, Some(246), "NoProvenance", "unknown predecessor_ref"))?, successor: link_map.get(successor_ref).copied().ok_or_else(|| self.w_code(s, "CELL-FIL", verb, Some(246), "NoProvenance", "unknown successor_ref"))? },
            };
            xwh::LinkEvent::from_admitted(xwh::LinkEventSpec { world: spec.scope.world.clone(), kind, valid: ev.valid, evidence: rev_set(&ev.evidence_refs)?, admission: ev.admission.clone() }).map_err(&xe)
        }).collect::<Result<Vec<_>, _>>()?;
        let history = xwh::CrosswalkHistory::from_admitted(spec.scope.clone(), companies, points, respondents, evidence, links, events).map_err(&xe)?;
        Ok((history, link_map))
    }

    #[allow(clippy::too_many_arguments)]
    fn single_crosswalk(&self, s: &VerifiedSession, verb: &str, args: &BTreeMap<String, JsonValue>,
        explain_mode: bool, hid: &str, query: &identity::Lookup<'_, '_>, link_map: &BTreeMap<String, Digest>,
    ) -> Result<ServiceReply, ServiceReply> {
        let (history, spec, cut, valid_at, vctx) = (query.history, query.spec, query.cut.clone(), query.valid_at, query.context);
        let aid = cut.anchor().as_str().to_owned();
        let xe = |e: xwi::CrosswalkError| self.w_code(s, "CELL-FIL", verb, e.refusal_code(), "CrosswalkRefused", e);
        let parse_lid = |raw: &str| link_map.get(raw).copied().map(Ok).unwrap_or_else(|| Digest::parse_hex(raw.trim()).map_err(|_| self.w_usage(s, "CELL-FIL", verb, "InvalidLinkId", "invalid link_id")));
        let read_p = if explain_mode {
            let lid = parse_lid(&optional_opt_str_arg(args, "link_id").map_err(|m| self.w_usage(s, "CELL-FIL", verb, "InvalidLinkId", m))?.ok_or_else(|| self.w_usage(s, "CELL-FIL", verb, "MissingLinkId", "explain --history-id requires --link-id."))?)?;
            history.explain(lid, valid_at, cut, &spec.sender, vctx).map_err(|e| self.w_err(s, "CELL-FIL", verb, e.into(), false))?
        } else {
            let sch = optional_opt_str_arg(args, "scheme").map_err(|m| self.w_usage(s, "CELL-FIL", verb, "InvalidScheme", m))?.ok_or_else(|| self.w_usage(s, "CELL-FIL", verb, "MissingScheme", "--history-id get requires --scheme."))?;
            let id_s = optional_opt_str_arg(args, "identifier").map_err(|m| self.w_usage(s, "CELL-FIL", verb, "InvalidIdentifier", m))?.ok_or_else(|| self.w_usage(s, "CELL-FIL", verb, "MissingIdentifier", "--history-id get requires --identifier."))?;
            let require_link = optional_opt_str_arg(args, "link_id").map_err(|m| self.w_usage(s, "CELL-FIL", verb, "InvalidLinkId", m))?.as_deref().map(parse_lid).transpose()?;
            history.get(&xwh::CrosswalkQuery { identifier: xwi::Identifier::new(parse_xw_sch(&sch).map_err(&xe)?, id_s).map_err(&xe)?, valid_at, cut, require_link }, &spec.sender, vctx).map_err(|e| self.w_err(s, "CELL-FIL", verb, e.into(), false))?
        };
        let read = self.unwrap_proj(s, "CELL-FIL", verb, read_p, xwi::CrosswalkError::refusal_code)?;
        let view = self.unwrap_proj(s, "CELL-FIL", verb, read.project(vctx).map_err(|e| self.w_err(s, "CELL-FIL", verb, e.into(), false))?, xwi::CrosswalkError::refusal_code)?;
        let join_j = if let Some(floor) = identity::floor(args).map_err(|e| self.w_usage(s, "CELL-FIL", verb, "InvalidJoinFloor", e))? {
            let dj = self.unwrap_proj(s, "CELL-FIL", verb, read.join(floor, vctx).map_err(|e| self.w_err(s, "CELL-FIL", verb, e.into(), false))?, xwi::CrosswalkError::refusal_code)?;
            Some(identity::join_json(&dj))
        } else { None };
        let cands_j: Vec<_> = view.candidates().iter().map(|c| identity::candidate_json(c, explain_mode)).collect();
        let mut data = BTreeMap::from([
            ("engine".into(), JsonValue::string(if explain_mode { "fpline-crosswalk::history::CrosswalkHistory::explain" } else { "fpline-crosswalk::history::CrosswalkHistory::get" })),
            ("history_id".into(), JsonValue::string(hid)), ("cut_anchor_id".into(), JsonValue::string(&aid)), ("scheme".into(), JsonValue::string(view.identifier().scheme().as_str())),
            ("identifier".into(), JsonValue::string(view.identifier().value())), ("valid_at_unix_secs".into(), JsonValue::Number(view.valid_at().unix_seconds().to_string())),
            ("candidate_count".into(), JsonValue::unsigned(cands_j.len() as u64)), ("company_count".into(), JsonValue::unsigned(view.companies().len() as u64)),
            ("key_point_count".into(), JsonValue::unsigned(view.key_points().len() as u64)), ("respondent_count".into(), JsonValue::unsigned(view.respondents().len() as u64)),
            ("lifecycle_event_count".into(), JsonValue::unsigned(view.lifecycle_events().len() as u64)), ("evidence_count".into(), JsonValue::unsigned(view.evidence().len() as u64)),
            ("view_fingerprint".into(), JsonValue::string(view.fingerprint().to_hex())), ("candidates".into(), JsonValue::Array(cands_j)),
        ]);
        if let Some(jj) = join_j { data.insert("decision_join".into(), jj); }
        if explain_mode { identity::explain(&mut data, &view, query); }
        self.bound_identity_reply(s, verb, &data)?;
        Ok(self.reply_ok(verb, Some(aid), data, format!("crosswalk history {hid} {}: {} candidate(s)", view.identifier().value(), view.candidates().len())))
    }

    pub(crate) fn build_workpaper_from_spec(&self, s: &VerifiedSession, verb: &str, spec: &wc::ParsedRatebaseWorkpaperSpec, cut: QueryCut) -> Result<wp::Workpaper, ServiceReply> {
        let we = |e: wp::WorkpaperError| self.w_code(s, "CELL-SCR", verb, e.refusal_code(), "WorkpaperRefused", e);
        let rows = spec.rows.iter().map(|r| Ok(wp::WorkpaperRow {
            cid: wb_txt(&r.cid)?,
            disposition: match &r.disposition {
                wc::ParsedWorkpaperDisposition::Eligible { base, end } => wp::WorkpaperDisposition::Eligible { base: wp_ep(base)?, end: wp_ep(end)? },
                wc::ParsedWorkpaperDisposition::Excluded { reason, evidence } => wp::WorkpaperDisposition::Excluded { reason: wb_txt(reason)?, evidence: evidence.iter().map(map_wp_src).collect() },
            },
        })).collect::<Result<Vec<_>, wp::WorkpaperError>>().map_err(&we)?;
        let mut sources = BTreeMap::new();
        for (sid, adm) in &spec.sources {
            if sources.insert(map_wp_src(sid), adm.clone()).is_some() { return Err(self.w_usage(s, "CELL-SCR", verb, "DuplicateWorkpaperSource", "duplicate workpaper source id")); }
        }
        wp::Workpaper::from_admitted(wp::WorkpaperSpec {
            schema_version: wp::WORKPAPER_SCHEMA, world: spec.world.clone(), cut, source_sha256: spec.source_sha256, accession: spec.accession.clone(),
            vintage: spec.vintage.clone(), publication_time: spec.publication_time, admission: spec.admission.clone(), mapping_digest: spec.mapping_digest,
            base_year: spec.base_year, end_year: spec.end_year, declared_cids: spec.declared_cids.clone(), rows,
            ppi: wp::WorkpaperPpi { series: wb_txt(&spec.ppi.series).map_err(&we)?, base_year: spec.ppi.base_year, end_year: spec.ppi.end_year, base: wb_dec(&spec.ppi.base).map_err(&we)?, end: wb_dec(&spec.ppi.end).map_err(&we)? },
            quantiles: wp::WorkpaperQuantiles { convention: if spec.quantiles.convention == "type6" { QuantileConvention::Type6 } else { QuantileConvention::Type7 }, lower_formula: wb_txt(&spec.quantiles.lower_formula).map_err(&we)?, upper_formula: wb_txt(&spec.quantiles.upper_formula).map_err(&we)? },
            sources,
        }).map_err(&we)
    }

    pub(crate) fn run_workpaper_kahn_screen(&self, s: &VerifiedSession, args: &BTreeMap<String, JsonValue>, verb: &str) -> ServiceReply {
        self.run_workpaper_kahn_inner(s, args, verb).unwrap_or_else(|r| r)
    }
    fn run_workpaper_kahn_inner(&self, s: &VerifiedSession, args: &BTreeMap<String, JsonValue>, verb: &str) -> Result<ServiceReply, ServiceReply> {
        let mid = optional_opt_str_arg(args, "mapping_id").map_err(|m| self.w_usage(s, "CELL-SCR", verb, "InvalidMappingId", m))?.ok_or_else(|| self.w_usage(s, "CELL-SCR", verb, "MissingMappingId", "workpaper_kahn requires --mapping-id."))?;
        let oracle_id = optional_opt_str_arg(args, "oracle_id").map_err(|m| self.w_usage(s, "CELL-SCR", verb, "InvalidOracleId", m))?;
        let (aid, fil_seq, cut, _) = self.resolve_witness_cut(s, "CELL-SCR", verb, args)?;
        let store = self.replay_witness_store(s, verb, Some(fil_seq))?;
        let spec = store.ratebase_workpaper(&mid).map_err(|e| self.w_err(s, "CELL-SCR", verb, e, false))?;
        let (viewer, usage, policy) = self.resolve_cut_and_view(&store, s, "CELL-SCR", verb, args, "internal-workpaper-kahn", false, &cut)?;
        let vctx = ViewContext { viewer: &viewer, policy, usage: &usage };
        let workpaper = self.build_workpaper_from_spec(s, verb, spec, cut.clone())?;
        let (view, oracle_j) = if let Some(oid) = oracle_id.as_deref() {
            let (wv, oj) = self.evaluate_workpaper_oracle(s, verb, &store, oid, &workpaper, &spec.sender, &cut, &vctx)?;
            (wv, Some(oj))
        } else {
            let calc = self.unwrap_proj(s, "CELL-SCR", verb, workpaper.project(&spec.sender, &vctx).map_err(|e| self.w_err(s, "CELL-SCR", verb, e.into(), false))?, wp::WorkpaperError::refusal_code)?;
            let wv = self.unwrap_proj(s, "CELL-SCR", verb, calc.project(&vctx).map_err(|e| self.w_err(s, "CELL-SCR", verb, e.into(), false))?, wp::WorkpaperError::refusal_code)?;
            (wv, None)
        };
        let rec = view.receipt();
        let eng = if oracle_j.is_some() { "fpline-ratebase::oracle::compare_workpaper" } else { "fpline-ratebase::workpaper::Workpaper::project" };
        let mut data = BTreeMap::from([
            ("recipe".into(), JsonValue::string("workpaper_kahn")), ("engine".into(), JsonValue::string(eng)),
            ("status".into(), JsonValue::string("screen-only")), ("cut_anchor_id".into(), JsonValue::string(&aid)), ("accession".into(), JsonValue::string(&spec.accession)),
            ("vintage".into(), JsonValue::string(&spec.vintage)), ("base_year".into(), JsonValue::Number(spec.base_year.to_string())), ("end_year".into(), JsonValue::Number(spec.end_year.to_string())),
            ("workpaper_content_digest".into(), JsonValue::string(view.identity().content_digest.to_hex())), ("function_digest".into(), JsonValue::string(view.function_digest().to_hex())),
            ("calculation_fingerprint".into(), JsonValue::string(view.fingerprint().to_hex())), ("kahn_receipt_digest".into(), JsonValue::string(rec.digest().to_hex())),
            ("kahn_input_digest".into(), JsonValue::string(rec.input_digest().to_hex())), ("eligible_count".into(), JsonValue::unsigned(rec.eligible_count() as u64)),
            ("retained_count".into(), JsonValue::unsigned(rec.retained_count() as u64)), ("ppi_growth".into(), JsonValue::string(rat_str(rec.ppi_growth()))),
            ("differential_pp".into(), JsonValue::string(format!("{:.12}", rec.differential_pp().get()))), ("annualized_mean".into(), JsonValue::string(format!("{:.12}", rec.annualized().mean.get()))),
            ("annualized_ppi".into(), JsonValue::string(format!("{:.12}", rec.annualized().ppi.get()))), ("lower_quantile".into(), JsonValue::string(format!("{:.12}", rec.lower_quantile().value().get()))),
            ("upper_quantile".into(), JsonValue::string(format!("{:.12}", rec.upper_quantile().value().get()))),
        ]);
        if let Some(oj) = oracle_j { data.insert("oracle_conformance".into(), oj); }
        if let Some(manifest_id) = optional_opt_str_arg(args, "manifest_id").map_err(|m| self.w_usage(s, "CELL-SCR", verb, "InvalidManifestId", m))? {
            data.insert("manifest_comparison".into(), self.compare_receipt_against_manifest(s, verb, &store, &manifest_id, args, rec)?);
        }
        Ok(self.reply_ok(verb, Some(aid), data, format!("workpaper_kahn {}: eligible={} retained={} diff_pp={:.6}", spec.accession, rec.eligible_count(), rec.retained_count(), rec.differential_pp().get())))
    }
}
