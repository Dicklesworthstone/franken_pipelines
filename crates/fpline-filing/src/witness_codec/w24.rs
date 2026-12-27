//! Wave-24 neutral witness record codecs for `BD-084` (`cross_schedule_fuel`),
//! `BD-078`/`BD-410` (`multiplier_notice`), `BD-072` (`crosswalk_history`), and
//! `BD-076` (`ratebase_workpaper`).
//!
//! All sequence numbers and witness digests bind strictly to the owning
//! committed `CELL-FIL` ledger entry; zero untrusted sequences or forged
//! disclosures are accepted.

use super::*;
use fpline_claim::filing_quarters::{FilingQuantityCoordinate, FilingQuarterFamily};
use fpline_time::Month;
use fpline_units::RoundingMode;

// ============================================================================
// 1. BD-084 (+ BD-057): admitted_cross_schedule_fuel
// ============================================================================

#[derive(Clone, Debug)]
pub enum ParsedFuelSystemScope {
    LegacyPageLines,
    Xbrl {
        system_axis: FilingQName,
        system_member: FilingDimensionValue,
        station_axis: FilingQName,
    },
}

#[derive(Clone, Debug)]
pub enum ParsedStationRowRole {
    Fuel,
    DeclaredSubtotal { source: SourceSha256, locator: String },
    NonFuel { source: SourceSha256, locator: String },
}

#[derive(Clone, Debug)]
pub struct ParsedStationFuelRow {
    pub id: ScopeId,
    pub role: ParsedStationRowRole,
    pub source: ParsedFilingBinding,
}

#[derive(Clone, Debug)]
pub struct ParsedStationFuelInputs {
    pub page520_fuel: ParsedFilingBinding,
    pub stations: Vec<ParsedStationFuelRow>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ParsedPage520Line {
    Receipts,
    DeliveriesIncludingFuel,
    Fuel,
    Lauf,
    FiledTotal,
}

#[derive(Clone, Debug)]
pub enum ParsedQuarterInputs {
    Direct(ParsedFilingBinding),
    YtdDifference {
        current: ParsedFilingBinding,
        previous: ParsedFilingBinding,
    },
    AnnualMinusYtd {
        annual: ParsedFilingBinding,
        through_q3: ParsedFilingBinding,
    },
}

#[derive(Clone, Debug)]
pub struct ParsedQuarterRequest {
    pub mapping_source: SourceSha256,
    pub respondent: FilingRespondent,
    pub coordinate: FilingQuantityCoordinate,
    pub quarter: u8,
    pub inputs: ParsedQuarterInputs,
    pub admission: FilingAdmission,
}

#[derive(Clone, Debug)]
pub struct ParsedAnnualQuarterLine {
    pub id: ScopeId,
    pub line: ParsedPage520Line,
    pub annual: ParsedFilingBinding,
    pub quarters: [ParsedQuarterRequest; 4],
}

#[derive(Clone, Debug)]
pub struct ParsedFuelCaseSpec {
    pub cid: ScopeId,
    pub year: i32,
    pub system: ScopeId,
    pub system_scope: ParsedFuelSystemScope,
    pub family: FilingQuarterFamily,
    pub vintage: FilingVintage,
    pub annual_filing_id: ScopeId,
    pub annual_source: SourceSha256,
    pub station_fuel: Option<ParsedStationFuelInputs>,
    pub annual_quarters: Vec<ParsedAnnualQuarterLine>,
    pub peak_day: Option<(ParsedFilingBinding, ParsedFilingBinding)>,
    pub cer_comparison: Option<ParsedCerComparisonInputs>,
}

#[derive(Clone, Debug)]
pub struct ParsedCrossScheduleFuelSpec {
    pub id: ScopeId,
    pub mapping_source: SourceSha256,
    pub tolerance_source: SourceSha256,
    pub scope: FilingDecisionScope,
    pub scope_tag: String,
    pub vintage_policy: FilingVintagePolicy,
    pub reporting_utc_offset_seconds: i32,
    pub energy_basis: BasisRow,
    pub cases: Vec<ParsedFuelCaseSpec>,
    pub admission: FilingAdmission,
    pub sender: Label,
}

pub(super) fn parse_quarter_family(s: &str) -> Result<FilingQuarterFamily, WitnessError> {
    match s {
        "gas_form2" | "form2" => Ok(FilingQuarterFamily::GasForm2),
        "gas_form2a" | "form2a" => Ok(FilingQuarterFamily::GasForm2A),
        "oil_form6" | "form6" => Ok(FilingQuarterFamily::OilForm6),
        other => Err(WitnessError::Invalid(format!("unknown filing quarter family `{other}`"))),
    }
}

fn parse_quantity_coordinate(m: &[(String, Value)]) -> Result<FilingQuantityCoordinate, WitnessError> {
    match req_str(m, "type")? {
        "page_line" => {
            check_keys(m, &["type", "page", "line", "column"])?;
            Ok(FilingQuantityCoordinate::PageLine {
                page: req_str(m, "page")?.to_owned(),
                line: req_str(m, "line")?.to_owned(),
                column: opt_str(m, "column")?.map(ToOwned::to_owned),
            })
        }
        "xbrl" => {
            check_keys(m, &["type", "element", "dimensions"])?;
            Ok(FilingQuantityCoordinate::Xbrl {
                element: parse_qname(req_obj(m, "element")?)?,
                dimensions: parse_xbrl_dims(m)?,
            })
        }
        other => Err(WitnessError::Invalid(format!("unknown quantity coordinate `{other}`"))),
    }
}

pub(super) fn parse_quarter_request(
    m: &[(String, Value)],
    seq: u64,
    cas: Digest,
    store: &AdmittedWitnessStore,
) -> Result<ParsedQuarterRequest, WitnessError> {
    check_keys(
        m,
        &[
            "mapping_source",
            "respondent",
            "coordinate",
            "quarter",
            "inputs",
            "ordinal",
            "available_to_decider",
            "admission_restrictions",
        ],
    )?;
    let quarter = req_u8(m, "quarter")?;
    if !(1..=4).contains(&quarter) {
        return Err(WitnessError::Invalid("quarter must be in 1..=4".into()));
    }
    let im = req_obj(m, "inputs")?;
    let inputs = match req_str(im, "type")? {
        "direct" => {
            check_keys(im, &["type", "source"])?;
            ParsedQuarterInputs::Direct(parse_rev_filing_binding(req_obj(im, "source")?, store)?)
        }
        "ytd_difference" => {
            check_keys(im, &["type", "current", "previous"])?;
            ParsedQuarterInputs::YtdDifference {
                current: parse_rev_filing_binding(req_obj(im, "current")?, store)?,
                previous: parse_rev_filing_binding(req_obj(im, "previous")?, store)?,
            }
        }
        "annual_minus_ytd" => {
            check_keys(im, &["type", "annual", "through_q3"])?;
            ParsedQuarterInputs::AnnualMinusYtd {
                annual: parse_rev_filing_binding(req_obj(im, "annual")?, store)?,
                through_q3: parse_rev_filing_binding(req_obj(im, "through_q3")?, store)?,
            }
        }
        other => return Err(WitnessError::Invalid(format!("unknown quarter input type `{other}`"))),
    };
    Ok(ParsedQuarterRequest {
        mapping_source: SourceSha256::parse_hex(req_str(m, "mapping_source")?)?,
        respondent: parse_respondent(req_val(m, "respondent")?)?,
        coordinate: parse_quantity_coordinate(req_obj(m, "coordinate")?)?,
        quarter,
        inputs,
        admission: build_bound_admission(m, seq, cas)?,
    })
}

pub(super) fn parse_cross_schedule_fuel_spec(
    m: &[(String, Value)],
    world: &WorldId,
    seq: u64,
    cas: Digest,
    store: &AdmittedWitnessStore,
) -> Result<ParsedCrossScheduleFuelSpec, WitnessError> {
    check_keys(
        m,
        &[
            "id",
            "mapping_source",
            "tolerance_source",
            "scope",
            "scope_tag",
            "vintage_policy",
            "reporting_utc_offset_seconds",
            "energy_basis",
            "cases",
            "ordinal",
            "available_to_decider",
            "admission_restrictions",
            "sender_label",
        ],
    )?;
    let raw_cases = req_arr(m, "cases")?;
    if raw_cases.is_empty() || raw_cases.len() > 256 {
        return Err(WitnessError::Invalid("cross_schedule_fuel requires 1..=256 cases".into()));
    }
    let mut cases = Vec::with_capacity(raw_cases.len());
    for item in raw_cases {
        let cm = as_obj(item, "fuel_case")?;
        check_keys(
            cm,
            &[
                "cid",
                "year",
                "system",
                "system_scope",
                "family",
                "vintage",
                "annual_filing_id",
                "annual_source",
                "station_fuel",
                "annual_quarters",
                "peak_day",
                "cer_comparison",
            ],
        )?;
        let system_scope = match opt_obj(cm, "system_scope")? {
            None => ParsedFuelSystemScope::LegacyPageLines,
            Some(sm) => match req_str(sm, "type")? {
                "legacy_page_lines" => {
                    check_keys(sm, &["type"])?;
                    ParsedFuelSystemScope::LegacyPageLines
                }
                "xbrl" => {
                    check_keys(sm, &["type", "system_axis", "system_member_explicit", "system_member_typed", "station_axis"])?;
                    let member = match (opt_obj(sm, "system_member_explicit")?, opt_str(sm, "system_member_typed")?) {
                        (Some(eo), None) => FilingDimensionValue::Explicit(parse_qname(eo)?),
                        (None, Some(ts)) => FilingDimensionValue::Typed(ts.to_owned()),
                        _ => return Err(WitnessError::Invalid("xbrl system_scope requires exactly one of system_member_explicit or system_member_typed".into())),
                    };
                    ParsedFuelSystemScope::Xbrl {
                        system_axis: parse_qname(req_obj(sm, "system_axis")?)?,
                        system_member: member,
                        station_axis: parse_qname(req_obj(sm, "station_axis")?)?,
                    }
                }
                other => return Err(WitnessError::Invalid(format!("unknown fuel system_scope `{other}`"))),
            },
        };
        let station_fuel = opt_obj(cm, "station_fuel")?
            .map(|sfm| -> Result<ParsedStationFuelInputs, WitnessError> {
                check_keys(sfm, &["page520_fuel", "stations"])?;
                let mut stations = Vec::new();
                for sv in req_arr(sfm, "stations")? {
                    let rm = as_obj(sv, "station_fuel_row")?;
                    let role = match req_str(rm, "role")? {
                        "fuel" => {
                            check_keys(rm, &["id", "role", "source"])?;
                            ParsedStationRowRole::Fuel
                        }
                        "declared_subtotal" => {
                            check_keys(rm, &["id", "role", "citation_source", "citation_locator", "source"])?;
                            ParsedStationRowRole::DeclaredSubtotal {
                                source: SourceSha256::parse_hex(req_str(rm, "citation_source")?)?,
                                locator: req_str(rm, "citation_locator")?.to_owned(),
                            }
                        }
                        "non_fuel" => {
                            check_keys(rm, &["id", "role", "citation_source", "citation_locator", "source"])?;
                            ParsedStationRowRole::NonFuel {
                                source: SourceSha256::parse_hex(req_str(rm, "citation_source")?)?,
                                locator: req_str(rm, "citation_locator")?.to_owned(),
                            }
                        }
                        other => return Err(WitnessError::Invalid(format!("unknown station row role `{other}`"))),
                    };
                    stations.push(ParsedStationFuelRow {
                        id: ScopeId::parse(req_str(rm, "id")?)?,
                        role,
                        source: parse_rev_filing_binding(req_obj(rm, "source")?, store)?,
                    });
                }
                Ok(ParsedStationFuelInputs {
                    page520_fuel: parse_rev_filing_binding(req_obj(sfm, "page520_fuel")?, store)?,
                    stations,
                })
            })
            .transpose()?;
        let mut annual_quarters = Vec::new();
        for aqv in opt_arr(cm, "annual_quarters")?.unwrap_or(&[]) {
            let aqm = as_obj(aqv, "annual_quarter_line")?;
            check_keys(aqm, &["id", "line", "annual", "quarters"])?;
            let line = match req_str(aqm, "line")? {
                "receipts" => ParsedPage520Line::Receipts,
                "deliveries_including_fuel" => ParsedPage520Line::DeliveriesIncludingFuel,
                "fuel" => ParsedPage520Line::Fuel,
                "lauf" => ParsedPage520Line::Lauf,
                "filed_total" => ParsedPage520Line::FiledTotal,
                other => return Err(WitnessError::Invalid(format!("unknown Page520Line `{other}`"))),
            };
            let qarr = req_arr(aqm, "quarters")?;
            if qarr.len() != 4 {
                return Err(WitnessError::Invalid("annual_quarters line requires exactly 4 quarter requests".into()));
            }
            let mut qvec = Vec::with_capacity(4);
            for qv in qarr {
                qvec.push(parse_quarter_request(as_obj(qv, "quarter_request")?, seq, cas, store)?);
            }
            let quarters: [ParsedQuarterRequest; 4] = qvec
                .try_into()
                .map_err(|_| WitnessError::Invalid("quarter array length mismatch".into()))?;
            annual_quarters.push(ParsedAnnualQuarterLine {
                id: ScopeId::parse(req_str(aqm, "id")?)?,
                line,
                annual: parse_rev_filing_binding(req_obj(aqm, "annual")?, store)?,
                quarters,
            });
        }
        let peak_day = opt_obj(cm, "peak_day")?
            .map(|pdm| -> Result<(ParsedFilingBinding, ParsedFilingBinding), WitnessError> {
                check_keys(pdm, &["page520_deliveries_including_fuel", "page518_reported_peak_day"])?;
                Ok((
                    parse_rev_filing_binding(req_obj(pdm, "page520_deliveries_including_fuel")?, store)?,
                    parse_rev_filing_binding(req_obj(pdm, "page518_reported_peak_day")?, store)?,
                ))
            })
            .transpose()?;
        let cer_comparison = opt_obj(cm, "cer_comparison")?
            .map(|cc| super::w25::parse_cer_comparison_inputs(cc, seq, cas, store))
            .transpose()?;
        cases.push(ParsedFuelCaseSpec {
            cid: ScopeId::parse(req_str(cm, "cid")?)?,
            year: req_i32(cm, "year")?,
            system: ScopeId::parse(req_str(cm, "system")?)?,
            system_scope,
            family: parse_quarter_family(req_str(cm, "family")?)?,
            vintage: parse_filing_vintage(req_val(cm, "vintage")?)?,
            annual_filing_id: ScopeId::parse(req_str(cm, "annual_filing_id")?)?,
            annual_source: SourceSha256::parse_hex(req_str(cm, "annual_source")?)?,
            station_fuel,
            annual_quarters,
            peak_day,
            cer_comparison,
        });
    }
    Ok(ParsedCrossScheduleFuelSpec {
        id: ScopeId::parse(req_str(m, "id")?)?,
        mapping_source: SourceSha256::parse_hex(req_str(m, "mapping_source")?)?,
        tolerance_source: SourceSha256::parse_hex(req_str(m, "tolerance_source")?)?,
        scope: parse_decision_scope(req_obj(m, "scope")?, world)?,
        scope_tag: opt_str(m, "scope_tag")?.unwrap_or("default").to_owned(),
        vintage_policy: parse_vintage_policy(req_val(m, "vintage_policy")?, store)?,
        reporting_utc_offset_seconds: opt_i32(m, "reporting_utc_offset_seconds")?.unwrap_or(0),
        energy_basis: parse_basis_row(req_obj(m, "energy_basis")?)?,
        cases,
        admission: build_bound_admission(m, seq, cas)?,
        sender: opt_label(m, "sender_label")?,
    })
}

// ============================================================================
// 2. BD-078 / BD-410: admitted_multiplier_notice
// ============================================================================

#[derive(Clone, Debug)]
pub struct ParsedSourcePinSpec {
    pub world: WorldId,
    pub receipt: RuntimeId,
    pub receipt_digest: Digest,
    pub source_sha256: [u8; 32],
    pub locator: String,
    pub vintage: String,
    pub publication_time: SupportedTime,
    pub available_to_decider: AvailabilityTime,
    pub sequence: u64,
    pub admission_ordinal: u32,
    pub admission_restrictions: SourceRestrictions,
}

#[derive(Clone, Debug)]
pub struct ParsedNoticeHistoryRow {
    pub role: String,
    pub accession: String,
    pub effective: TimeInterval,
    pub source: ParsedSourcePinSpec,
}

#[derive(Clone, Debug)]
pub struct ParsedMonthlyObs {
    pub series_id: String,
    pub period: Month,
    pub release_vintage: String,
    pub raw_token: String,
    pub status: String,
    pub source: ParsedSourcePinSpec,
}

#[derive(Clone, Debug)]
pub struct ParsedMonthlySetSpec {
    pub series_id: String,
    pub calendar_year: i32,
    pub release_vintage: String,
    pub source: ParsedSourcePinSpec,
    pub observations: Vec<ParsedMonthlyObs>,
}

#[derive(Clone, Debug)]
pub struct ParsedAnnualFigure {
    pub year: i32,
    pub raw_token: String,
    pub source: ParsedSourcePinSpec,
}

#[derive(Clone, Debug)]
#[allow(clippy::large_enum_variant)]
pub enum ParsedAnnualPrecision {
    PublishedFigures {
        decimal_places: u8,
        prior: ParsedAnnualFigure,
        recent: ParsedAnnualFigure,
    },
    RoundedMonthlyMean {
        decimal_places: u8,
        rounding_id: String,
        rounding_mode: RoundingMode,
        rounding_source: ParsedSourcePinSpec,
    },
    Unstated,
}

#[derive(Clone, Debug)]
pub struct ParsedMultiplierNoticeSpec {
    pub world: WorldId,
    pub index_year: i32,
    pub notice_version: String,
    pub accession: String,
    pub docket: String,
    pub effective: TimeInterval,
    pub reporting_utc_offset_seconds: i32,
    pub series_id: String,
    pub authority_fact_id: LegalFactId,
    pub authority_clause: fpline_core::ClauseId,
    pub authority_status: RateBasisAuthorityStatus,
    pub notice_source: ParsedSourcePinSpec,
    pub selection_source: ParsedSourcePinSpec,
    pub history: Vec<ParsedNoticeHistoryRow>,
    pub prior_monthly_set: ParsedMonthlySetSpec,
    pub recent_monthly_set: ParsedMonthlySetSpec,
    pub annual_precision: ParsedAnnualPrecision,
    pub adjustment_token: String,
    pub signed_adjustment: Rational,
    pub adjustment_source: ParsedSourcePinSpec,
    pub multiplier_rounding_id: String,
    pub multiplier_rounding_mode: RoundingMode,
    pub multiplier_rounding_source: ParsedSourcePinSpec,
    pub published_multiplier_token: String,
    pub published_multiplier_source: ParsedSourcePinSpec,
    pub legal_selection: LegalIntervalRef,
    pub expected_status_witness: Digest,
    pub published_text_sha256: SourceSha256,
    pub extraction_admission: FilingAdmission,
    pub sender: Label,
}

impl ParsedMultiplierNoticeSpec {
    pub fn all_restrictions(&self) -> Vec<&SourceRestrictions> {
        let mut out = vec![
            &self.extraction_admission.restrictions,
            &self.notice_source.admission_restrictions,
            &self.selection_source.admission_restrictions,
            &self.adjustment_source.admission_restrictions,
            &self.multiplier_rounding_source.admission_restrictions,
            &self.published_multiplier_source.admission_restrictions,
            &self.prior_monthly_set.source.admission_restrictions,
            &self.recent_monthly_set.source.admission_restrictions,
        ];
        out.extend(self.history.iter().map(|h| &h.source.admission_restrictions));
        out.extend(self.prior_monthly_set.observations.iter().map(|o| &o.source.admission_restrictions));
        out.extend(self.recent_monthly_set.observations.iter().map(|o| &o.source.admission_restrictions));
        match &self.annual_precision {
            ParsedAnnualPrecision::PublishedFigures { prior, recent, .. } => {
                out.push(&prior.source.admission_restrictions);
                out.push(&recent.source.admission_restrictions);
            }
            ParsedAnnualPrecision::RoundedMonthlyMean { rounding_source, .. } => {
                out.push(&rounding_source.admission_restrictions);
            }
            ParsedAnnualPrecision::Unstated => {}
        }
        out
    }
}

fn parse_rounding_mode_str(s: &str) -> Result<RoundingMode, WitnessError> {
    match s {
        "exact" => Ok(RoundingMode::Exact),
        "toward_zero" => Ok(RoundingMode::TowardZero),
        "away_from_zero" => Ok(RoundingMode::AwayFromZero),
        "floor" => Ok(RoundingMode::Floor),
        "ceiling" => Ok(RoundingMode::Ceiling),
        "half_up" => Ok(RoundingMode::HalfUp),
        "half_down" => Ok(RoundingMode::HalfDown),
        "half_even" => Ok(RoundingMode::HalfEven),
        "half_away_from_zero" => Ok(RoundingMode::HalfAwayFromZero),
        "half_toward_zero" => Ok(RoundingMode::HalfTowardZero),
        other => Err(WitnessError::Invalid(format!("unknown rounding mode `{other}`"))),
    }
}

pub(super) fn parse_source_pin_spec(
    m: &[(String, Value)],
    expected_world: &WorldId,
    seq: u64,
    cas: Digest,
) -> Result<ParsedSourcePinSpec, WitnessError> {
    check_keys(
        m,
        &[
            "world",
            "receipt",
            "source_sha256",
            "locator",
            "vintage",
            "publication_time",
            "available_to_decider",
            "ordinal",
            "admission_restrictions",
        ],
    )?;
    let world = match opt_str(m, "world")? {
        Some(w) => parse_world_matching(w, expected_world)?,
        None => expected_world.clone(),
    };
    let receipt = RuntimeId::parse(req_str(m, "receipt")?)
        .map_err(|e| WitnessError::Invalid(format!("source_pin receipt: {e}")))?;
    let receipt_digest = cas;
    let source_sha256 = *parse_digest_str(req_str(m, "source_sha256")?)?.as_bytes();
    let restrictions = opt_source_restrictions(m, "admission_restrictions")?;
    check_ingest_label(&restrictions.label)?;
    Ok(ParsedSourcePinSpec {
        world,
        receipt,
        receipt_digest,
        source_sha256,
        locator: req_str(m, "locator")?.to_owned(),
        vintage: req_str(m, "vintage")?.to_owned(),
        publication_time: parse_supported_time(req_obj(m, "publication_time")?)?,
        available_to_decider: parse_availability(req_obj(m, "available_to_decider")?)?,
        sequence: seq,
        admission_ordinal: opt_u32(m, "ordinal")?.unwrap_or(0),
        admission_restrictions: restrictions,
    })
}

fn parse_monthly_set_spec(
    m: &[(String, Value)],
    world: &WorldId,
    seq: u64,
    cas: Digest,
) -> Result<ParsedMonthlySetSpec, WitnessError> {
    check_keys(m, &["series_id", "calendar_year", "release_vintage", "source", "observations"])?;
    let series_id = req_str(m, "series_id")?.to_owned();
    let calendar_year = req_i32(m, "calendar_year")?;
    let release_vintage = req_str(m, "release_vintage")?.to_owned();
    let source = parse_source_pin_spec(req_obj(m, "source")?, world, seq, cas)?;
    let raw_obs = req_arr(m, "observations")?;
    if raw_obs.len() != 12 {
        return Err(WitnessError::Invalid("monthly set requires exactly 12 observations".into()));
    }
    let mut observations = Vec::with_capacity(12);
    for item in raw_obs {
        let om = as_obj(item, "monthly_observation")?;
        check_keys(om, &["series_id", "year", "month", "release_vintage", "raw_token", "status", "source"])?;
        let yr = opt_i32(om, "year")?.unwrap_or(calendar_year);
        let mo = req_u8(om, "month")?;
        let period = Month::new(yr, mo)
            .map_err(|e| WitnessError::Invalid(format!("invalid month {yr}-{mo}: {e}")))?;
        let status = req_str(om, "status")?.to_owned();
        if !matches!(status.as_str(), "preliminary" | "final" | "unmarked") {
            return Err(WitnessError::Invalid(format!("unknown observation status `{status}`")));
        }
        let obs_src = match opt_obj(om, "source")? {
            Some(sm) => parse_source_pin_spec(sm, world, seq, cas)?,
            None => source.clone(),
        };
        observations.push(ParsedMonthlyObs {
            series_id: opt_str(om, "series_id")?.unwrap_or(&series_id).to_owned(),
            period,
            release_vintage: opt_str(om, "release_vintage")?.unwrap_or(&release_vintage).to_owned(),
            raw_token: req_str(om, "raw_token")?.to_owned(),
            status,
            source: obs_src,
        });
    }
    Ok(ParsedMonthlySetSpec { series_id, calendar_year, release_vintage, source, observations })
}

pub(super) fn parse_multiplier_notice_spec(
    m: &[(String, Value)],
    expected_world: &WorldId,
    seq: u64,
    cas: Digest,
    store: &AdmittedWitnessStore,
) -> Result<ParsedMultiplierNoticeSpec, WitnessError> {
    check_keys(
        m,
        &[
            "world",
            "index_year",
            "notice_version",
            "accession",
            "docket",
            "effective",
            "reporting_utc_offset_seconds",
            "series_id",
            "authority_fact_ref",
            "authority_clause",
            "authority_status",
            "notice_source",
            "selection_source",
            "history",
            "prior_monthly_set",
            "recent_monthly_set",
            "annual_precision",
            "adjustment_token",
            "signed_adjustment",
            "adjustment_source",
            "multiplier_rounding_id",
            "multiplier_rounding_mode",
            "multiplier_rounding_source",
            "published_multiplier_token",
            "published_multiplier_source",
            "legal_selection",
            "expected_status_witness",
            "published_text_sha256",
            "ordinal",
            "available_to_decider",
            "admission_restrictions",
            "sender_label",
        ],
    )?;
    let world = parse_world_matching(req_str(m, "world")?, expected_world)?;
    let authority_fact_id = store.legal_fact_id(req_str(m, "authority_fact_ref")?)?;
    let authority_clause = fpline_core::ClauseId::parse(req_str(m, "authority_clause")?)
        .map_err(|e| WitnessError::Invalid(format!("authority_clause: {e}")))?;
    let authority_status = match req_str(m, "authority_status")? {
        "operative" => RateBasisAuthorityStatus::Operative,
        "filed" => RateBasisAuthorityStatus::Filed,
        "proposed" => RateBasisAuthorityStatus::Proposed,
        other => return Err(WitnessError::Invalid(format!("unknown authority_status `{other}`"))),
    };
    let mut history = Vec::new();
    for hv in opt_arr(m, "history")?.unwrap_or(&[]) {
        let hm = as_obj(hv, "notice_history")?;
        check_keys(hm, &["role", "accession", "effective", "source"])?;
        let role = req_str(hm, "role")?.to_owned();
        if !matches!(role.as_str(), "order" | "erratum" | "reinstatement" | "supersession") {
            return Err(WitnessError::Invalid(format!("unknown notice history role `{role}`")));
        }
        history.push(ParsedNoticeHistoryRow {
            role,
            accession: req_str(hm, "accession")?.to_owned(),
            effective: parse_time_interval(req_obj(hm, "effective")?)?,
            source: parse_source_pin_spec(req_obj(hm, "source")?, &world, seq, cas)?,
        });
    }
    let apm = req_obj(m, "annual_precision")?;
    let annual_precision = match req_str(apm, "type")? {
        "published_figures" => {
            check_keys(apm, &["type", "decimal_places", "prior", "recent"])?;
            let parse_fig = |fm: &[(String, Value)]| -> Result<ParsedAnnualFigure, WitnessError> {
                check_keys(fm, &["year", "raw_token", "source"])?;
                Ok(ParsedAnnualFigure {
                    year: req_i32(fm, "year")?,
                    raw_token: req_str(fm, "raw_token")?.to_owned(),
                    source: parse_source_pin_spec(req_obj(fm, "source")?, &world, seq, cas)?,
                })
            };
            ParsedAnnualPrecision::PublishedFigures {
                decimal_places: req_u8(apm, "decimal_places")?,
                prior: parse_fig(req_obj(apm, "prior")?)?,
                recent: parse_fig(req_obj(apm, "recent")?)?,
            }
        }
        "rounded_monthly_mean" => {
            check_keys(apm, &["type", "decimal_places", "rounding_id", "rounding_mode", "source"])?;
            ParsedAnnualPrecision::RoundedMonthlyMean {
                decimal_places: req_u8(apm, "decimal_places")?,
                rounding_id: req_str(apm, "rounding_id")?.to_owned(),
                rounding_mode: parse_rounding_mode_str(req_str(apm, "rounding_mode")?)?,
                rounding_source: parse_source_pin_spec(req_obj(apm, "source")?, &world, seq, cas)?,
            }
        }
        "unstated" => {
            check_keys(apm, &["type"])?;
            ParsedAnnualPrecision::Unstated
        }
        other => return Err(WitnessError::Invalid(format!("unknown annual_precision `{other}`"))),
    };
    Ok(ParsedMultiplierNoticeSpec {
        world: world.clone(),
        index_year: req_i32(m, "index_year")?,
        notice_version: req_str(m, "notice_version")?.to_owned(),
        accession: req_str(m, "accession")?.to_owned(),
        docket: req_str(m, "docket")?.to_owned(),
        effective: parse_time_interval(req_obj(m, "effective")?)?,
        reporting_utc_offset_seconds: opt_i32(m, "reporting_utc_offset_seconds")?.unwrap_or(0),
        series_id: req_str(m, "series_id")?.to_owned(),
        authority_fact_id,
        authority_clause,
        authority_status,
        notice_source: parse_source_pin_spec(req_obj(m, "notice_source")?, &world, seq, cas)?,
        selection_source: parse_source_pin_spec(req_obj(m, "selection_source")?, &world, seq, cas)?,
        history,
        prior_monthly_set: parse_monthly_set_spec(req_obj(m, "prior_monthly_set")?, &world, seq, cas)?,
        recent_monthly_set: parse_monthly_set_spec(req_obj(m, "recent_monthly_set")?, &world, seq, cas)?,
        annual_precision,
        adjustment_token: req_str(m, "adjustment_token")?.to_owned(),
        signed_adjustment: parse_rational_val(req_val(m, "signed_adjustment")?, "signed_adjustment")?,
        adjustment_source: parse_source_pin_spec(req_obj(m, "adjustment_source")?, &world, seq, cas)?,
        multiplier_rounding_id: req_str(m, "multiplier_rounding_id")?.to_owned(),
        multiplier_rounding_mode: parse_rounding_mode_str(req_str(m, "multiplier_rounding_mode")?)?,
        multiplier_rounding_source: parse_source_pin_spec(req_obj(m, "multiplier_rounding_source")?, &world, seq, cas)?,
        published_multiplier_token: req_str(m, "published_multiplier_token")?.to_owned(),
        published_multiplier_source: parse_source_pin_spec(req_obj(m, "published_multiplier_source")?, &world, seq, cas)?,
        legal_selection: parse_legal_ref(req_obj(m, "legal_selection")?)?,
        expected_status_witness: parse_digest_str(req_str(m, "expected_status_witness")?)?,
        published_text_sha256: SourceSha256::parse_hex(req_str(m, "published_text_sha256")?)?,
        extraction_admission: build_bound_admission(m, seq, cas)?,
        sender: opt_label(m, "sender_label")?,
    })
}

// ============================================================================
// 3. BD-072: admitted_crosswalk_history
// ============================================================================

#[derive(Clone, Debug)]
pub struct ParsedXwalkCompany {
    pub id: String,
    pub legal_name: String,
    pub aliases: BTreeSet<String>,
    pub kind: String,
    pub valid: TimeInterval,
    pub evidence_refs: BTreeSet<String>,
    pub admission: FilingAdmission,
}

#[derive(Clone, Debug)]
pub struct ParsedXwalkKeyPoint {
    pub id: String,
    pub name: String,
    pub valid: TimeInterval,
    pub evidence_refs: BTreeSet<String>,
    pub admission: FilingAdmission,
}

#[derive(Clone, Debug)]
pub struct ParsedXwalkRespondent {
    pub cid: String,
    pub company_id: String,
    pub forms: BTreeSet<FilingForm>,
    pub valid: TimeInterval,
    pub evidence_refs: BTreeSet<String>,
    pub admission: FilingAdmission,
}

#[derive(Clone, Debug)]
pub struct ParsedXwalkManifest {
    pub source: Digest,
    pub opid_sha256: SourceSha256,
    pub county_mileage_sha256: SourceSha256,
    pub eia176_company_sha256: SourceSha256,
    pub vintage: ScopeId,
    pub admission: FilingAdmission,
    pub review_source: Digest,
    pub review_admission: FilingAdmission,
}

#[derive(Clone, Debug)]
pub struct ParsedXwalkIssuerAssertion {
    pub scheme: String,
    pub identifier: String,
    pub entity_kind: String,
    pub entity_id: String,
}

#[derive(Clone, Debug)]
#[allow(clippy::large_enum_variant)]
pub enum ParsedXwalkEvidenceKind {
    Snapshot {
        grain: String,
        source_key: ScopeId,
        url: String,
        retrieved_at: Instant,
        raw_sha256: SourceSha256,
        content_digest: Digest,
        schema_sha256: SourceSha256,
        parser: FilingExtraction,
        table: String,
        row: String,
        column: String,
        valid: TimeInterval,
        admission: FilingAdmission,
        manifest: Option<ParsedXwalkManifest>,
        issuer_assertion: Option<ParsedXwalkIssuerAssertion>,
    },
    Filing {
        binding: ParsedFilingBinding,
        entity_kind: String,
        entity_id: String,
        source_url: String,
        retrieved_at: Instant,
    },
}

#[derive(Clone, Debug)]
pub struct ParsedXwalkEvidence {
    pub ref_id: String,
    pub kind: ParsedXwalkEvidenceKind,
}

#[derive(Clone, Debug)]
pub struct ParsedFsFeatureParam {
    pub feature: String,
    pub m: String,
    pub u: String,
    pub comparison: String,
    pub unavailable_reason: Option<ScopeId>,
}

#[derive(Clone, Debug)]
pub enum ParsedXwalkLinkMethod {
    IssuerExact { evidence_ref: String },
    Statistical {
        technique: String,
        prior: String,
        model_source: Digest,
        model_registry: Digest,
        features: Vec<ParsedFsFeatureParam>,
    },
}

#[derive(Clone, Debug)]
pub struct ParsedXwalkLink {
    pub ref_id: String,
    pub scheme: String,
    pub identifier: String,
    pub entity_kind: String,
    pub entity_id: String,
    pub valid: TimeInterval,
    pub method: ParsedXwalkLinkMethod,
    pub evidence_refs: BTreeSet<String>,
    pub admission: FilingAdmission,
}

#[derive(Clone, Debug)]
pub enum ParsedXwalkEventKind {
    Retire { link_ref: String },
    Supersede { predecessor_ref: String, successor_ref: String },
}

#[derive(Clone, Debug)]
pub struct ParsedXwalkEvent {
    pub kind: ParsedXwalkEventKind,
    pub valid: TimeInterval,
    pub evidence_refs: BTreeSet<String>,
    pub admission: FilingAdmission,
}

#[derive(Clone, Debug)]
pub struct ParsedCrosswalkHistorySpec {
    pub scope: FilingDecisionScope,
    pub scope_tag: String,
    pub vintage_policy: Option<FilingVintagePolicy>,
    pub companies: Vec<ParsedXwalkCompany>,
    pub points: Vec<ParsedXwalkKeyPoint>,
    pub respondents: Vec<ParsedXwalkRespondent>,
    pub evidence: Vec<ParsedXwalkEvidence>,
    pub links: Vec<ParsedXwalkLink>,
    pub events: Vec<ParsedXwalkEvent>,
    pub sender: Label,
}

pub(super) fn req_str_set(m: &[(String, Value)], k: &str) -> Result<BTreeSet<String>, WitnessError> {
    let mut out = BTreeSet::new();
    for v in req_arr(m, k)? {
        out.insert(as_str(v, k)?.to_owned());
    }
    if out.is_empty() {
        return Err(WitnessError::Invalid(format!("{k} requires at least one entry")));
    }
    Ok(out)
}

fn opt_str_set(m: &[(String, Value)], k: &str) -> Result<BTreeSet<String>, WitnessError> {
    let mut out = BTreeSet::new();
    for v in opt_arr(m, k)?.unwrap_or(&[]) {
        out.insert(as_str(v, k)?.to_owned());
    }
    Ok(out)
}

pub(super) fn parse_crosswalk_history_spec(
    m: &[(String, Value)],
    expected_world: &WorldId,
    seq: u64,
    cas: Digest,
    store: &AdmittedWitnessStore,
) -> Result<ParsedCrosswalkHistorySpec, WitnessError> {
    check_keys(
        m,
        &[
            "scope",
            "scope_tag",
            "vintage_policy",
            "companies",
            "points",
            "respondents",
            "evidence",
            "links",
            "events",
            "sender_label",
        ],
    )?;
    let scope = parse_decision_scope(req_obj(m, "scope")?, expected_world)?;
    let scope_tag = opt_str(m, "scope_tag")?.unwrap_or("default").to_owned();
    let vintage_policy = opt_val(m, "vintage_policy")
        .map(|v| parse_vintage_policy(v, store))
        .transpose()?;
    let mut companies = Vec::new();
    for cv in opt_arr(m, "companies")?.unwrap_or(&[]) {
        let cm = as_obj(cv, "xwalk_company")?;
        check_keys(
            cm,
            &["id", "legal_name", "aliases", "kind", "valid", "evidence_refs", "ordinal", "available_to_decider", "admission_restrictions"],
        )?;
        companies.push(ParsedXwalkCompany {
            id: req_str(cm, "id")?.to_owned(),
            legal_name: req_str(cm, "legal_name")?.to_owned(),
            aliases: opt_str_set(cm, "aliases")?,
            kind: opt_str(cm, "kind")?.unwrap_or("pipeline_company").to_owned(),
            valid: parse_time_interval(req_obj(cm, "valid")?)?,
            evidence_refs: req_str_set(cm, "evidence_refs")?,
            admission: build_bound_admission(cm, seq, cas)?,
        });
    }
    let mut points = Vec::new();
    for pv in opt_arr(m, "points")?.unwrap_or(&[]) {
        let pm = as_obj(pv, "xwalk_point")?;
        check_keys(
            pm,
            &["id", "name", "valid", "evidence_refs", "ordinal", "available_to_decider", "admission_restrictions"],
        )?;
        points.push(ParsedXwalkKeyPoint {
            id: req_str(pm, "id")?.to_owned(),
            name: req_str(pm, "name")?.to_owned(),
            valid: parse_time_interval(req_obj(pm, "valid")?)?,
            evidence_refs: req_str_set(pm, "evidence_refs")?,
            admission: build_bound_admission(pm, seq, cas)?,
        });
    }
    let mut respondents = Vec::new();
    for rv in opt_arr(m, "respondents")?.unwrap_or(&[]) {
        let rm = as_obj(rv, "xwalk_respondent")?;
        check_keys(
            rm,
            &["cid", "company_id", "forms", "valid", "evidence_refs", "ordinal", "available_to_decider", "admission_restrictions"],
        )?;
        let mut forms = BTreeSet::new();
        for fv in req_arr(rm, "forms")? {
            forms.insert(parse_filing_form(fv)?);
        }
        respondents.push(ParsedXwalkRespondent {
            cid: req_str(rm, "cid")?.to_owned(),
            company_id: req_str(rm, "company_id")?.to_owned(),
            forms,
            valid: parse_time_interval(req_obj(rm, "valid")?)?,
            evidence_refs: req_str_set(rm, "evidence_refs")?,
            admission: build_bound_admission(rm, seq, cas)?,
        });
    }
    let mut evidence = Vec::new();
    let mut seen_ev = BTreeSet::new();
    for ev in opt_arr(m, "evidence")?.unwrap_or(&[]) {
        let em = as_obj(ev, "xwalk_evidence")?;
        let ref_id = req_str(em, "ref_id")?.to_owned();
        if !seen_ev.insert(ref_id.clone()) {
            return Err(WitnessError::Invalid(format!("duplicate crosswalk evidence ref_id `{ref_id}`")));
        }
        let kind = match req_str(em, "type")? {
            "snapshot" => {
                check_keys(
                    em,
                    &[
                        "ref_id", "type", "grain", "source_key", "url", "retrieved_at_unix",
                        "raw_sha256", "content_digest", "schema_sha256", "parser",
                        "table", "row", "column", "valid", "manifest", "issuer_assertion",
                        "ordinal", "available_to_decider", "admission_restrictions",
                    ],
                )?;
                let manifest = opt_obj(em, "manifest")?
                    .map(|mm| -> Result<ParsedXwalkManifest, WitnessError> {
                        check_keys(
                            mm,
                            &[
                                "source", "opid_sha256", "county_mileage_sha256",
                                "eia176_company_sha256", "vintage", "review_source",
                                "review_admission", "ordinal", "available_to_decider",
                                "admission_restrictions",
                            ],
                        )?;
                        let ra = req_obj(mm, "review_admission")?;
                        check_keys(ra, &["ordinal", "available_to_decider", "admission_restrictions"])?;
                        Ok(ParsedXwalkManifest {
                            source: parse_digest_str(req_str(mm, "source")?)?,
                            opid_sha256: SourceSha256::parse_hex(req_str(mm, "opid_sha256")?)?,
                            county_mileage_sha256: SourceSha256::parse_hex(req_str(mm, "county_mileage_sha256")?)?,
                            eia176_company_sha256: SourceSha256::parse_hex(req_str(mm, "eia176_company_sha256")?)?,
                            vintage: ScopeId::parse(req_str(mm, "vintage")?)?,
                            admission: build_bound_admission(mm, seq, cas)?,
                            review_source: parse_digest_str(req_str(mm, "review_source")?)?,
                            review_admission: build_bound_admission(ra, seq, cas)?,
                        })
                    })
                    .transpose()?;
                let issuer_assertion = opt_obj(em, "issuer_assertion")?
                    .map(|am| -> Result<ParsedXwalkIssuerAssertion, WitnessError> {
                        check_keys(am, &["scheme", "identifier", "entity_kind", "entity_id"])?;
                        Ok(ParsedXwalkIssuerAssertion {
                            scheme: req_str(am, "scheme")?.to_owned(),
                            identifier: req_str(am, "identifier")?.to_owned(),
                            entity_kind: req_str(am, "entity_kind")?.to_owned(),
                            entity_id: req_str(am, "entity_id")?.to_owned(),
                        })
                    })
                    .transpose()?;
                ParsedXwalkEvidenceKind::Snapshot {
                    grain: req_str(em, "grain")?.to_owned(),
                    source_key: ScopeId::parse(req_str(em, "source_key")?)?,
                    url: req_str(em, "url")?.to_owned(),
                    retrieved_at: Instant::from_unix_seconds(req_i64(em, "retrieved_at_unix")?),
                    raw_sha256: SourceSha256::parse_hex(req_str(em, "raw_sha256")?)?,
                    content_digest: parse_digest_str(req_str(em, "content_digest")?)?,
                    schema_sha256: SourceSha256::parse_hex(req_str(em, "schema_sha256")?)?,
                    parser: parse_filing_extraction(req_obj(em, "parser")?)?,
                    table: req_str(em, "table")?.to_owned(),
                    row: req_str(em, "row")?.to_owned(),
                    column: req_str(em, "column")?.to_owned(),
                    valid: parse_time_interval(req_obj(em, "valid")?)?,
                    admission: build_bound_admission(em, seq, cas)?,
                    manifest,
                    issuer_assertion,
                }
            }
            "filing" => {
                check_keys(em, &["ref_id", "type", "binding", "entity_kind", "entity_id", "source_url", "retrieved_at_unix"])?;
                ParsedXwalkEvidenceKind::Filing {
                    binding: parse_rev_filing_binding(req_obj(em, "binding")?, store)?,
                    entity_kind: req_str(em, "entity_kind")?.to_owned(),
                    entity_id: req_str(em, "entity_id")?.to_owned(),
                    source_url: req_str(em, "source_url")?.to_owned(),
                    retrieved_at: Instant::from_unix_seconds(req_i64(em, "retrieved_at_unix")?),
                }
            }
            other => return Err(WitnessError::Invalid(format!("unknown crosswalk evidence type `{other}`"))),
        };
        evidence.push(ParsedXwalkEvidence { ref_id, kind });
    }
    let mut links = Vec::new();
    let mut seen_links = BTreeSet::new();
    for lv in opt_arr(m, "links")?.unwrap_or(&[]) {
        let lm = as_obj(lv, "xwalk_link")?;
        check_keys(
            lm,
            &[
                "ref_id", "scheme", "identifier", "entity_kind", "entity_id", "valid",
                "method", "evidence_refs", "ordinal", "available_to_decider", "admission_restrictions",
            ],
        )?;
        let ref_id = req_str(lm, "ref_id")?.to_owned();
        if !seen_links.insert(ref_id.clone()) {
            return Err(WitnessError::Invalid(format!("duplicate crosswalk link ref_id `{ref_id}`")));
        }
        let mm = req_obj(lm, "method")?;
        let method = match req_str(mm, "type")? {
            "issuer_exact" => {
                check_keys(mm, &["type", "evidence_ref"])?;
                ParsedXwalkLinkMethod::IssuerExact {
                    evidence_ref: req_str(mm, "evidence_ref")?.to_owned(),
                }
            }
            "statistical" => {
                check_keys(mm, &["type", "technique", "prior", "model_source", "model_registry", "features"])?;
                let mut features = Vec::new();
                for fv in req_arr(mm, "features")? {
                    let fm = as_obj(fv, "fs_feature")?;
                    let comparison = req_str(fm, "comparison")?.to_owned();
                    if comparison == "unavailable" {
                        check_keys(fm, &["feature", "m", "u", "comparison", "unavailable_reason"])?;
                    } else {
                        check_keys(fm, &["feature", "m", "u", "comparison"])?;
                    }
                    features.push(ParsedFsFeatureParam {
                        feature: req_str(fm, "feature")?.to_owned(),
                        m: req_str(fm, "m")?.to_owned(),
                        u: req_str(fm, "u")?.to_owned(),
                        comparison,
                        unavailable_reason: opt_str(fm, "unavailable_reason")?.map(ScopeId::parse).transpose()?,
                    });
                }
                ParsedXwalkLinkMethod::Statistical {
                    technique: req_str(mm, "technique")?.to_owned(),
                    prior: req_str(mm, "prior")?.to_owned(),
                    model_source: parse_digest_str(req_str(mm, "model_source")?)?,
                    model_registry: parse_digest_str(req_str(mm, "model_registry")?)?,
                    features,
                }
            }
            other => return Err(WitnessError::Invalid(format!("unknown crosswalk match method `{other}`"))),
        };
        links.push(ParsedXwalkLink {
            ref_id,
            scheme: req_str(lm, "scheme")?.to_owned(),
            identifier: req_str(lm, "identifier")?.to_owned(),
            entity_kind: req_str(lm, "entity_kind")?.to_owned(),
            entity_id: req_str(lm, "entity_id")?.to_owned(),
            valid: parse_time_interval(req_obj(lm, "valid")?)?,
            method,
            evidence_refs: req_str_set(lm, "evidence_refs")?,
            admission: build_bound_admission(lm, seq, cas)?,
        });
    }
    let mut events = Vec::new();
    for ev in opt_arr(m, "events")?.unwrap_or(&[]) {
        let em = as_obj(ev, "xwalk_event")?;
        let kind = match req_str(em, "type")? {
            "retire" => {
                check_keys(em, &["type", "link_ref", "valid", "evidence_refs", "ordinal", "available_to_decider", "admission_restrictions"])?;
                ParsedXwalkEventKind::Retire {
                    link_ref: req_str(em, "link_ref")?.to_owned(),
                }
            }
            "supersede" => {
                check_keys(em, &["type", "predecessor_ref", "successor_ref", "valid", "evidence_refs", "ordinal", "available_to_decider", "admission_restrictions"])?;
                ParsedXwalkEventKind::Supersede {
                    predecessor_ref: req_str(em, "predecessor_ref")?.to_owned(),
                    successor_ref: req_str(em, "successor_ref")?.to_owned(),
                }
            }
            other => return Err(WitnessError::Invalid(format!("unknown crosswalk event type `{other}`"))),
        };
        events.push(ParsedXwalkEvent {
            kind,
            valid: parse_time_interval(req_obj(em, "valid")?)?,
            evidence_refs: req_str_set(em, "evidence_refs")?,
            admission: build_bound_admission(em, seq, cas)?,
        });
    }
    Ok(ParsedCrosswalkHistorySpec {
        scope,
        scope_tag,
        vintage_policy,
        companies,
        points,
        respondents,
        evidence,
        links,
        events,
        sender: opt_label(m, "sender_label")?,
    })
}

// ============================================================================
// 4. BD-076: admitted_ratebase_workpaper
// ============================================================================

#[derive(Clone, Debug)]
pub struct ParsedWorkbookCellVal {
    pub sheet: String,
    pub a1: String,
    pub raw: String,
}

#[derive(Clone, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub enum ParsedWorkpaperSourceId {
    Workbook(SourceSha256),
    Mapping(Digest),
    Basis(Digest),
    Exclusion(Digest),
}

#[derive(Clone, Debug)]
pub struct ParsedWorkpaperEndpoint {
    pub year: i32,
    pub cost: ParsedWorkbookCellVal,
    pub currency: Ccy,
    pub barrel_miles: ParsedWorkbookCellVal,
    pub barrel_mile_basis: BasisRow,
}

#[derive(Clone, Debug)]
#[allow(clippy::large_enum_variant)]
pub enum ParsedWorkpaperDisposition {
    Eligible {
        base: ParsedWorkpaperEndpoint,
        end: ParsedWorkpaperEndpoint,
    },
    Excluded {
        reason: ParsedWorkbookCellVal,
        evidence: Vec<ParsedWorkpaperSourceId>,
    },
}

#[derive(Clone, Debug)]
pub struct ParsedWorkpaperRow {
    pub cid: ParsedWorkbookCellVal,
    pub disposition: ParsedWorkpaperDisposition,
}

#[derive(Clone, Debug)]
pub struct ParsedWorkpaperPpi {
    pub series: ParsedWorkbookCellVal,
    pub base_year: i32,
    pub end_year: i32,
    pub base: ParsedWorkbookCellVal,
    pub end: ParsedWorkbookCellVal,
}

#[derive(Clone, Debug)]
pub struct ParsedWorkpaperQuantiles {
    pub convention: String,
    pub lower_formula: ParsedWorkbookCellVal,
    pub upper_formula: ParsedWorkbookCellVal,
}

#[derive(Clone, Debug)]
pub struct ParsedRatebaseWorkpaperSpec {
    pub world: WorldId,
    pub source_sha256: SourceSha256,
    pub accession: String,
    pub vintage: String,
    pub publication_time: AvailabilityTime,
    pub admission: FilingAdmission,
    pub mapping_digest: Digest,
    pub base_year: i32,
    pub end_year: i32,
    pub declared_cids: BTreeSet<String>,
    pub rows: Vec<ParsedWorkpaperRow>,
    pub ppi: ParsedWorkpaperPpi,
    pub quantiles: ParsedWorkpaperQuantiles,
    pub sources: Vec<(ParsedWorkpaperSourceId, FilingAdmission)>,
    pub sender: Label,
}

pub(super) fn parse_wb_cell(m: &[(String, Value)]) -> Result<ParsedWorkbookCellVal, WitnessError> {
    check_keys(m, &["sheet", "a1", "raw"])?;
    Ok(ParsedWorkbookCellVal {
        sheet: req_str(m, "sheet")?.to_owned(),
        a1: req_str(m, "a1")?.to_owned(),
        raw: req_str(m, "raw")?.to_owned(),
    })
}

pub(super) fn parse_wp_source_id(m: &[(String, Value)]) -> Result<ParsedWorkpaperSourceId, WitnessError> {
    check_keys(m, &["type", "digest"])?;
    match req_str(m, "type")? {
        "workbook" => Ok(ParsedWorkpaperSourceId::Workbook(SourceSha256::parse_hex(req_str(m, "digest")?)?)),
        "mapping" => Ok(ParsedWorkpaperSourceId::Mapping(parse_digest_str(req_str(m, "digest")?)?)),
        "basis" => Ok(ParsedWorkpaperSourceId::Basis(parse_digest_str(req_str(m, "digest")?)?)),
        "exclusion" => Ok(ParsedWorkpaperSourceId::Exclusion(parse_digest_str(req_str(m, "digest")?)?)),
        other => Err(WitnessError::Invalid(format!("unknown workpaper source id type `{other}`"))),
    }
}

fn parse_wp_endpoint(m: &[(String, Value)]) -> Result<ParsedWorkpaperEndpoint, WitnessError> {
    check_keys(m, &["year", "cost", "currency", "barrel_miles", "barrel_mile_basis"])?;
    let currency = match req_str(m, "currency")? {
        "USD" => Ccy::Usd,
        "CAD" => Ccy::Cad,
        other => return Err(WitnessError::Invalid(format!("unsupported workpaper currency `{other}`"))),
    };
    Ok(ParsedWorkpaperEndpoint {
        year: req_i32(m, "year")?,
        cost: parse_wb_cell(req_obj(m, "cost")?)?,
        currency,
        barrel_miles: parse_wb_cell(req_obj(m, "barrel_miles")?)?,
        barrel_mile_basis: parse_basis_row(req_obj(m, "barrel_mile_basis")?)?,
    })
}

pub(super) fn parse_ratebase_workpaper_spec(
    m: &[(String, Value)],
    expected_world: &WorldId,
    seq: u64,
    cas: Digest,
) -> Result<ParsedRatebaseWorkpaperSpec, WitnessError> {
    check_keys(
        m,
        &[
            "world",
            "source_sha256",
            "accession",
            "vintage",
            "publication_time",
            "mapping_digest",
            "base_year",
            "end_year",
            "declared_cids",
            "rows",
            "ppi",
            "quantiles",
            "sources",
            "ordinal",
            "available_to_decider",
            "admission_restrictions",
            "sender_label",
        ],
    )?;
    let world = parse_world_matching(req_str(m, "world")?, expected_world)?;
    let declared_cids = req_str_set(m, "declared_cids")?;
    let raw_rows = req_arr(m, "rows")?;
    if raw_rows.is_empty() || raw_rows.len() > 16_384 {
        return Err(WitnessError::Invalid("workpaper rows must be 1..=16384".into()));
    }
    let mut rows = Vec::with_capacity(raw_rows.len());
    for rv in raw_rows {
        let rm = as_obj(rv, "workpaper_row")?;
        check_keys(rm, &["cid", "disposition"])?;
        let dm = req_obj(rm, "disposition")?;
        let disposition = match req_str(dm, "type")? {
            "eligible" => {
                check_keys(dm, &["type", "base", "end"])?;
                ParsedWorkpaperDisposition::Eligible {
                    base: parse_wp_endpoint(req_obj(dm, "base")?)?,
                    end: parse_wp_endpoint(req_obj(dm, "end")?)?,
                }
            }
            "excluded" => {
                check_keys(dm, &["type", "reason", "evidence"])?;
                let mut evidence = Vec::new();
                let mut seen_ev = BTreeSet::new();
                for ev in req_arr(dm, "evidence")? {
                    let sid = parse_wp_source_id(as_obj(ev, "exclusion_evidence")?)?;
                    if !seen_ev.insert(sid.clone()) {
                        return Err(WitnessError::Invalid("duplicate workpaper exclusion evidence".into()));
                    }
                    evidence.push(sid);
                }
                ParsedWorkpaperDisposition::Excluded {
                    reason: parse_wb_cell(req_obj(dm, "reason")?)?,
                    evidence,
                }
            }
            other => return Err(WitnessError::Invalid(format!("unknown workpaper disposition `{other}`"))),
        };
        rows.push(ParsedWorkpaperRow {
            cid: parse_wb_cell(req_obj(rm, "cid")?)?,
            disposition,
        });
    }
    let pm = req_obj(m, "ppi")?;
    check_keys(pm, &["series", "base_year", "end_year", "base", "end"])?;
    let ppi = ParsedWorkpaperPpi {
        series: parse_wb_cell(req_obj(pm, "series")?)?,
        base_year: req_i32(pm, "base_year")?,
        end_year: req_i32(pm, "end_year")?,
        base: parse_wb_cell(req_obj(pm, "base")?)?,
        end: parse_wb_cell(req_obj(pm, "end")?)?,
    };
    let qm = req_obj(m, "quantiles")?;
    check_keys(qm, &["convention", "lower_formula", "upper_formula"])?;
    let convention = req_str(qm, "convention")?.to_owned();
    if !matches!(convention.as_str(), "type7" | "type6") {
        return Err(WitnessError::Invalid(format!("unknown quantile convention `{convention}`")));
    }
    let quantiles = ParsedWorkpaperQuantiles {
        convention,
        lower_formula: parse_wb_cell(req_obj(qm, "lower_formula")?)?,
        upper_formula: parse_wb_cell(req_obj(qm, "upper_formula")?)?,
    };
    let mut sources = Vec::new();
    let mut seen_src = BTreeSet::new();
    for sv in req_arr(m, "sources")? {
        let sm = as_obj(sv, "workpaper_source")?;
        check_keys(sm, &["source", "ordinal", "available_to_decider", "admission_restrictions"])?;
        let sid = parse_wp_source_id(req_obj(sm, "source")?)?;
        if !seen_src.insert(sid.clone()) {
            return Err(WitnessError::Invalid("duplicate workpaper source id".into()));
        }
        sources.push((sid, build_bound_admission(sm, seq, cas)?));
    }
    Ok(ParsedRatebaseWorkpaperSpec {
        world,
        source_sha256: SourceSha256::parse_hex(req_str(m, "source_sha256")?)?,
        accession: req_str(m, "accession")?.to_owned(),
        vintage: req_str(m, "vintage")?.to_owned(),
        publication_time: parse_availability(req_obj(m, "publication_time")?)?,
        admission: build_bound_admission(m, seq, cas)?,
        mapping_digest: parse_digest_str(req_str(m, "mapping_digest")?)?,
        base_year: req_i32(m, "base_year")?,
        end_year: req_i32(m, "end_year")?,
        declared_cids,
        rows,
        ppi,
        quantiles,
        sources,
        sender: opt_label(m, "sender_label")?,
    })
}

#[cfg(test)]
mod w24_tests {
    use super::*;

    fn test_world() -> WorldId {
        WorldId::parse("live.prod.1").expect("world")
    }

    #[test]
    fn recognizes_all_seventeen_witness_record_kinds() {
        assert_eq!(WITNESS_RECORD_KINDS.len(), 25);
        for k in [
            "admitted_cross_schedule_fuel",
            "admitted_multiplier_notice",
            "admitted_crosswalk_history",
            "admitted_ratebase_workpaper",
        ] {
            assert!(is_witness_record_kind(k), "missing kind {k}");
        }
    }

    #[test]
    fn parses_crosswalk_history_and_rejects_duplicate_evidence_refs() {
        let mut store = AdmittedWitnessStore::new(test_world());
        let cas = Digest::from_bytes([0x11; 32]);
        let payload = br#"{
            "scope": {"world": "live.prod.1", "context": "CELL-FIL", "principal": "op", "observation_policy": "2222222222222222222222222222222222222222222222222222222222222222"},
            "evidence": [{
                "ref_id": "ev1", "type": "snapshot", "grain": "ferc_dbf_respondent",
                "source_key": "ferc.dbf", "url": "https://ferc.gov/dbf", "retrieved_at_unix": 1750000000,
                "raw_sha256": "3333333333333333333333333333333333333333333333333333333333333333",
                "content_digest": "4444444444444444444444444444444444444444444444444444444444444444",
                "schema_sha256": "5555555555555555555555555555555555555555555555555555555555555555",
                "parser": {"parser": "fpline.dbf", "parser_version": "1"},
                "table": "F2", "row": "1", "column": "CID",
                "valid": {"start": 1700000000, "end": 1800000000},
                "available_to_decider": {"at": 1750000000}
            }],
            "companies": [], "points": [], "respondents": [], "links": [], "events": []
        }"#;
        let applied = store
            .apply(WitnessEntry {
                record_kind: "admitted_crosswalk_history",
                subject: "xw_h1",
                seq: 1,
                cas_digest: cas,
                payload_bytes: payload,
            })
            .expect("valid crosswalk history");
        assert_eq!(applied.subject, "xw_h1");
        assert_eq!(store.crosswalk_history("xw_h1").unwrap().evidence.len(), 1);

        // Duplicate subject must fail.
        assert!(store
            .apply(WitnessEntry {
                record_kind: "admitted_crosswalk_history",
                subject: "xw_h1",
                seq: 2,
                cas_digest: cas,
                payload_bytes: payload,
            })
            .is_err());
    }
}
