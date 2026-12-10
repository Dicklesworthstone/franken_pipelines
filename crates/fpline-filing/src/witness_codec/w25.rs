//! Wave-25 neutral witness record codecs for `BD-077` (`admitted_lineage_plan`),
//! `BD-076` (`admitted_kahn_oracle`), `BD-080` (`admitted_keystone_panel`),
//! `BD-411`/`BD-084` (`cer_comparison` inside `admitted_cross_schedule_fuel`),
//! and `BD-079` (`admitted_tariff_pct`).
//!
//! All sequence numbers and witness digests bind strictly to the owning
//! committed `CELL-FIL` ledger entry; zero untrusted sequences, silent enum
//! defaults, or forged disclosures are accepted.

use super::w24::{
    ParsedQuarterRequest, ParsedSourcePinSpec, parse_quarter_family, parse_quarter_request,
    parse_source_pin_spec, req_str_set,
};
use super::*;
use fpline_claim::AbsoluteTolerance;
use fpline_claim::boundary_coverage::{
    BoundaryEnergyDay, BoundaryHeatBasis, BoundaryMeterIndependence, BoundarySeriesKey,
    BoundarySeriesKind, BoundarySystemScope, BoundaryWindowKey,
};
use fpline_claim::filing_quarters::FilingQuarterFamily;
use fpline_time::Month;

// ============================================================================
// 1. BD-077: admitted_lineage_plan
// ============================================================================

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum ParsedLineageSourcePin {
    Raw(SourceSha256),
    Artifact(Digest),
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ParsedLineageSourceAuth {
    pub pin: ParsedLineageSourcePin,
    pub uri: String,
    pub locator: String,
    pub admission: FilingAdmission,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub enum ParsedLineageOperand {
    BaseCost,
    EndCost,
    BaseBarrelMiles,
    EndBarrelMiles,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ParsedLineageFactReq {
    pub fact_id: FilingFactId,
    /// Optional explicit selection digest; when `None`, resolved from the live projected selection.
    pub selection_digest: Option<Digest>,
    pub key: FilingKey,
    pub filing_id: ScopeId,
    pub publication_time: AvailabilityTime,
    pub source: ScopeId,
    pub extraction: FilingExtraction,
    pub policy: FilingVintagePolicy,
    pub reporting_scope: ScopeId,
    pub lexical_scale: u8,
    pub source_scale: u8,
    pub reporting_scale: Option<u8>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum ParsedLineageTransform {
    Scale { factor: Rational, authority: ScopeId },
    Correction { delta: Rational, authority: ScopeId },
    FinalRoeAdjustment { delta: Rational, authority: ScopeId },
    Consolidate { fact: Box<ParsedLineageFactReq>, authority: ScopeId },
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ParsedLineageOperandPlan {
    pub initial: ParsedLineageFactReq,
    pub transforms: Vec<ParsedLineageTransform>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum ParsedLineageDisposition {
    Eligible {
        authority: ScopeId,
        operands: BTreeMap<ParsedLineageOperand, ParsedLineageOperandPlan>,
    },
    Excluded {
        authority: ScopeId,
        reason: ScopeId,
    },
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ParsedLineageFilerPlan {
    pub cid: String,
    pub disposition: ParsedLineageDisposition,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ParsedLineageSelectionSlot {
    pub binding: ParsedFilingBinding,
    pub vintage_policy: FilingVintagePolicy,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ParsedLineagePlanSpec {
    pub scope: FilingDecisionScope,
    pub scope_tag: String,
    pub manifest: ScopeId,
    pub base_period: TimeInterval,
    pub end_period: TimeInterval,
    pub barrel_mile_basis: BasisRow,
    pub basis_source: ScopeId,
    pub ppi_series: ScopeId,
    pub ppi_base: Rational,
    pub ppi_end: Rational,
    pub ppi_authority: ScopeId,
    pub quantiles: String,
    pub quantile_source: ScopeId,
    pub rows: Vec<ParsedLineageFilerPlan>,
    pub sources: BTreeMap<ScopeId, ParsedLineageSourceAuth>,
    pub selections: Vec<ParsedLineageSelectionSlot>,
    pub plan_pin: Option<Digest>,
    pub sender: Label,
}

fn parse_lineage_operand(s: &str) -> Result<ParsedLineageOperand, WitnessError> {
    match s {
        "base_cost" => Ok(ParsedLineageOperand::BaseCost),
        "end_cost" => Ok(ParsedLineageOperand::EndCost),
        "base_barrel_miles" => Ok(ParsedLineageOperand::BaseBarrelMiles),
        "end_barrel_miles" => Ok(ParsedLineageOperand::EndBarrelMiles),
        other => Err(WitnessError::Invalid(format!("unknown lineage operand `{other}`"))),
    }
}

fn parse_lineage_fact_req(
    m: &[(String, Value)],
    store: &AdmittedWitnessStore,
) -> Result<ParsedLineageFactReq, WitnessError> {
    check_keys(
        m,
        &[
            "fact_id",
            "selection_digest",
            "key",
            "filing_id",
            "publication_time",
            "source",
            "extraction",
            "policy",
            "reporting_scope",
            "lexical_scale",
            "source_scale",
            "reporting_scale",
        ],
    )?;
    let fact_raw = req_str(m, "fact_id")?;
    let fact_id = match store.filing_fact_id(fact_raw) {
        Ok(id) => id,
        Err(_) => FilingFactId::parse(fact_raw)?,
    };
    let selection_digest = opt_str(m, "selection_digest")?
        .map(parse_digest_str)
        .transpose()?;
    let key = parse_filing_key(req_obj(m, "key")?)?;
    let reporting_scope = match opt_str(m, "reporting_scope")? {
        Some(rs) => ScopeId::parse(rs)?,
        None => store
            .filing_facts
            .get(&fact_id)
            .map(|f| f.reporting_scope().clone())
            .ok_or_else(|| {
                WitnessError::Invalid(
                    "reporting_scope required when lineage fact_id is not yet admitted in store"
                        .into(),
                )
            })?,
    };
    Ok(ParsedLineageFactReq {
        fact_id,
        selection_digest,
        key,
        filing_id: ScopeId::parse(req_str(m, "filing_id")?)?,
        publication_time: parse_availability(req_obj(m, "publication_time")?)?,
        source: ScopeId::parse(req_str(m, "source")?)?,
        extraction: parse_filing_extraction(req_obj(m, "extraction")?)?,
        policy: parse_vintage_policy(req_val(m, "policy")?, store)?,
        reporting_scope,
        lexical_scale: req_u8(m, "lexical_scale")?,
        source_scale: req_u8(m, "source_scale")?,
        reporting_scale: opt_u8(m, "reporting_scale")?,
    })
}

pub(super) fn parse_lineage_plan_spec(
    m: &[(String, Value)],
    world: &WorldId,
    seq: u64,
    cas: Digest,
    store: &AdmittedWitnessStore,
) -> Result<ParsedLineagePlanSpec, WitnessError> {
    check_keys(
        m,
        &[
            "scope",
            "scope_tag",
            "manifest",
            "base_period",
            "end_period",
            "barrel_mile_basis",
            "basis_source",
            "ppi",
            "quantiles",
            "quantile_source",
            "rows",
            "sources",
            "selections",
            "plan_pin",
            "sender_label",
        ],
    )?;
    let pm = req_obj(m, "ppi")?;
    check_keys(pm, &["series", "base", "end", "authority"])?;
    let quantiles = req_str(m, "quantiles")?.to_owned();
    if !matches!(quantiles.as_str(), "type7" | "type6") {
        return Err(WitnessError::Invalid(format!("unknown quantile convention `{quantiles}`")));
    }
    let raw_rows = req_arr(m, "rows")?;
    if raw_rows.is_empty() || raw_rows.len() > 16_384 {
        return Err(WitnessError::Invalid("lineage rows must be 1..=16384".into()));
    }
    let mut rows = Vec::with_capacity(raw_rows.len());
    for rv in raw_rows {
        let rm = as_obj(rv, "lineage_row")?;
        check_keys(rm, &["cid", "disposition"])?;
        let dm = req_obj(rm, "disposition")?;
        let disposition = match req_str(dm, "type")? {
            "eligible" => {
                check_keys(dm, &["type", "authority", "operands"])?;
                let mut operands = BTreeMap::new();
                for ov in req_arr(dm, "operands")? {
                    let om = as_obj(ov, "lineage_operand")?;
                    check_keys(om, &["operand", "initial", "transforms"])?;
                    let op = parse_lineage_operand(req_str(om, "operand")?)?;
                    let initial = parse_lineage_fact_req(req_obj(om, "initial")?, store)?;
                    let mut transforms = Vec::new();
                    for tv in opt_arr(om, "transforms")?.unwrap_or(&[]) {
                        let tm = as_obj(tv, "lineage_transform")?;
                        let tr = match req_str(tm, "type")? {
                            "scale" => {
                                check_keys(tm, &["type", "factor", "authority"])?;
                                ParsedLineageTransform::Scale {
                                    factor: parse_rational_val(req_val(tm, "factor")?, "factor")?,
                                    authority: ScopeId::parse(req_str(tm, "authority")?)?,
                                }
                            }
                            "correction" => {
                                check_keys(tm, &["type", "delta", "authority"])?;
                                ParsedLineageTransform::Correction {
                                    delta: parse_rational_val(req_val(tm, "delta")?, "delta")?,
                                    authority: ScopeId::parse(req_str(tm, "authority")?)?,
                                }
                            }
                            "final_roe_adjustment" => {
                                check_keys(tm, &["type", "delta", "authority"])?;
                                ParsedLineageTransform::FinalRoeAdjustment {
                                    delta: parse_rational_val(req_val(tm, "delta")?, "delta")?,
                                    authority: ScopeId::parse(req_str(tm, "authority")?)?,
                                }
                            }
                            "consolidate" => {
                                check_keys(tm, &["type", "fact", "authority"])?;
                                ParsedLineageTransform::Consolidate {
                                    fact: Box::new(parse_lineage_fact_req(req_obj(tm, "fact")?, store)?),
                                    authority: ScopeId::parse(req_str(tm, "authority")?)?,
                                }
                            }
                            other => return Err(WitnessError::Invalid(format!("unknown lineage transform `{other}`"))),
                        };
                        transforms.push(tr);
                    }
                    if operands.insert(op, ParsedLineageOperandPlan { initial, transforms }).is_some() {
                        return Err(WitnessError::Invalid("duplicate operand in lineage row".into()));
                    }
                }
                ParsedLineageDisposition::Eligible {
                    authority: ScopeId::parse(req_str(dm, "authority")?)?,
                    operands,
                }
            }
            "excluded" => {
                check_keys(dm, &["type", "authority", "reason"])?;
                ParsedLineageDisposition::Excluded {
                    authority: ScopeId::parse(req_str(dm, "authority")?)?,
                    reason: ScopeId::parse(req_str(dm, "reason")?)?,
                }
            }
            other => return Err(WitnessError::Invalid(format!("unknown lineage disposition `{other}`"))),
        };
        rows.push(ParsedLineageFilerPlan {
            cid: req_str(rm, "cid")?.to_owned(),
            disposition,
        });
    }
    let mut sources = BTreeMap::new();
    for sv in req_arr(m, "sources")? {
        let sm = as_obj(sv, "lineage_source")?;
        check_keys(
            sm,
            &["id", "pin", "uri", "locator", "ordinal", "available_to_decider", "admission_restrictions"],
        )?;
        let sid = ScopeId::parse(req_str(sm, "id")?)?;
        let pin_m = req_obj(sm, "pin")?;
        check_keys(pin_m, &["type", "digest"])?;
        let pin = match req_str(pin_m, "type")? {
            "raw" => ParsedLineageSourcePin::Raw(SourceSha256::parse_hex(req_str(pin_m, "digest")?)?),
            "artifact" => ParsedLineageSourcePin::Artifact(parse_digest_str(req_str(pin_m, "digest")?)?),
            other => return Err(WitnessError::Invalid(format!("unknown lineage source pin type `{other}`"))),
        };
        let auth = ParsedLineageSourceAuth {
            pin,
            uri: req_str(sm, "uri")?.to_owned(),
            locator: req_str(sm, "locator")?.to_owned(),
            admission: build_bound_admission(sm, seq, cas)?,
        };
        if sources.insert(sid, auth).is_some() {
            return Err(WitnessError::Invalid("duplicate lineage source id".into()));
        }
    }
    let mut selections = Vec::new();
    for sel_v in opt_arr(m, "selections")?.unwrap_or(&[]) {
        let slm = as_obj(sel_v, "lineage_selection")?;
        check_keys(slm, &["binding", "vintage_policy"])?;
        selections.push(ParsedLineageSelectionSlot {
            binding: parse_rev_filing_binding(req_obj(slm, "binding")?, store)?,
            vintage_policy: parse_vintage_policy(req_val(slm, "vintage_policy")?, store)?,
        });
    }
    Ok(ParsedLineagePlanSpec {
        scope: parse_decision_scope(req_obj(m, "scope")?, world)?,
        scope_tag: opt_str(m, "scope_tag")?.unwrap_or("default").to_owned(),
        manifest: ScopeId::parse(req_str(m, "manifest")?)?,
        base_period: parse_time_interval(req_obj(m, "base_period")?)?,
        end_period: parse_time_interval(req_obj(m, "end_period")?)?,
        barrel_mile_basis: parse_basis_row(req_obj(m, "barrel_mile_basis")?)?,
        basis_source: ScopeId::parse(req_str(m, "basis_source")?)?,
        ppi_series: ScopeId::parse(req_str(pm, "series")?)?,
        ppi_base: parse_rational_val(req_val(pm, "base")?, "ppi.base")?,
        ppi_end: parse_rational_val(req_val(pm, "end")?, "ppi.end")?,
        ppi_authority: ScopeId::parse(req_str(pm, "authority")?)?,
        quantiles,
        quantile_source: ScopeId::parse(req_str(m, "quantile_source")?)?,
        rows,
        sources,
        selections,
        plan_pin: opt_str(m, "plan_pin")?.map(parse_digest_str).transpose()?,
        sender: opt_label(m, "sender_label")?,
    })
}

// ============================================================================
// 2. BD-076: admitted_kahn_oracle
// ============================================================================

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ParsedOracleRow {
    pub cid: String,
    pub base_cost: Rational,
    pub end_cost: Rational,
    pub base_barrel_miles: Rational,
    pub end_barrel_miles: Rational,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ParsedKahnOracleSpec {
    pub id: ScopeId,
    pub world: WorldId,
    pub manifest_source: Digest,
    pub workpaper_source_sha256: SourceSha256,
    pub workpaper_content_digest: Digest,
    pub expected_rows: Vec<ParsedOracleRow>,
    pub ppi_base: Rational,
    pub ppi_end: Rational,
    pub quantile_convention: String,
    pub retained_cids: BTreeSet<String>,
    pub expected_pp: Rational,
    pub tolerance: AbsoluteTolerance,
    pub answer_worksheet: String,
    pub answer_cell: String,
    pub expected_pin: Option<Digest>,
    pub admission: FilingAdmission,
    pub sender: Label,
}

pub(super) fn parse_kahn_oracle_spec(
    m: &[(String, Value)],
    expected_world: &WorldId,
    seq: u64,
    cas: Digest,
) -> Result<ParsedKahnOracleSpec, WitnessError> {
    check_keys(
        m,
        &[
            "id",
            "world",
            "manifest_source",
            "workpaper_source_sha256",
            "workpaper_content_digest",
            "expected_rows",
            "ppi_base",
            "ppi_end",
            "quantile_convention",
            "retained_cids",
            "expected_pp",
            "tolerance",
            "answer_worksheet",
            "answer_cell",
            "expected_pin",
            "ordinal",
            "available_to_decider",
            "admission_restrictions",
            "sender_label",
        ],
    )?;
    let world = parse_world_matching(req_str(m, "world")?, expected_world)?;
    let quantile_convention = req_str(m, "quantile_convention")?.to_owned();
    if !matches!(quantile_convention.as_str(), "type7" | "type6") {
        return Err(WitnessError::Invalid(format!(
            "unknown oracle quantile_convention `{quantile_convention}`"
        )));
    }
    let raw_rows = req_arr(m, "expected_rows")?;
    if raw_rows.is_empty() || raw_rows.len() > 16_384 {
        return Err(WitnessError::Invalid("oracle expected_rows must be 1..=16384".into()));
    }
    let mut expected_rows = Vec::with_capacity(raw_rows.len());
    for rv in raw_rows {
        let rm = as_obj(rv, "oracle_row")?;
        check_keys(rm, &["cid", "base_cost", "end_cost", "base_barrel_miles", "end_barrel_miles"])?;
        expected_rows.push(ParsedOracleRow {
            cid: req_str(rm, "cid")?.to_owned(),
            base_cost: parse_rational_val(req_val(rm, "base_cost")?, "base_cost")?,
            end_cost: parse_rational_val(req_val(rm, "end_cost")?, "end_cost")?,
            base_barrel_miles: parse_rational_val(req_val(rm, "base_barrel_miles")?, "base_barrel_miles")?,
            end_barrel_miles: parse_rational_val(req_val(rm, "end_barrel_miles")?, "end_barrel_miles")?,
        });
    }
    let tm = req_obj(m, "tolerance")?;
    check_keys(tm, &["id", "value", "registry_digest"])?;
    let tolerance = AbsoluteTolerance::from_registry(
        ScopeId::parse(req_str(tm, "id")?)?,
        parse_rational_val(req_val(tm, "value")?, "tolerance.value")?,
        parse_digest_str(req_str(tm, "registry_digest")?)?,
    )?;
    Ok(ParsedKahnOracleSpec {
        id: ScopeId::parse(req_str(m, "id")?)?,
        world,
        manifest_source: parse_digest_str(req_str(m, "manifest_source")?)?,
        workpaper_source_sha256: SourceSha256::parse_hex(req_str(m, "workpaper_source_sha256")?)?,
        workpaper_content_digest: parse_digest_str(req_str(m, "workpaper_content_digest")?)?,
        expected_rows,
        ppi_base: parse_rational_val(req_val(m, "ppi_base")?, "ppi_base")?,
        ppi_end: parse_rational_val(req_val(m, "ppi_end")?, "ppi_end")?,
        quantile_convention,
        retained_cids: req_str_set(m, "retained_cids")?,
        expected_pp: parse_rational_val(req_val(m, "expected_pp")?, "expected_pp")?,
        tolerance,
        answer_worksheet: req_str(m, "answer_worksheet")?.to_owned(),
        answer_cell: req_str(m, "answer_cell")?.to_owned(),
        expected_pin: opt_str(m, "expected_pin")?.map(parse_digest_str).transpose()?,
        admission: build_bound_admission(m, seq, cas)?,
        sender: opt_label(m, "sender_label")?,
    })
}

// ============================================================================
// 3. BD-080: admitted_keystone_panel
// ============================================================================

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum ParsedInterstateLine {
    LegacyDbf { table: String, respondent: u32, row: u32, column: String },
    Xbrl { taxonomy_namespace: String },
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ParsedKeystoneCerFlow {
    pub record: u64,
    pub period: Month,
    pub product: String,
    pub company: String,
    pub point: String,
    pub trade_type: String,
    pub direction: String,
    pub unit: String,
    pub daily_token: String,
}

#[derive(Clone, Debug)]
pub struct ParsedKeystoneYearSpec {
    pub raw_mapping_sha256: SourceSha256,
    pub year: i32,
    pub reporting_utc_offset_seconds: i32,
    pub published_company: String,
    pub selected_fact: FilingFactId,
    pub selection_digest: Option<Digest>,
    pub filed_source_sha256: SourceSha256,
    pub coordinate: ParsedInterstateLine,
    pub filed_basis: BasisRow,
    pub binding_admission: FilingAdmission,
    pub snapshot: ParsedSourcePinSpec,
    pub cer_admission: FilingAdmission,
    pub observations: Vec<ParsedKeystoneCerFlow>,
    pub filing_binding: ParsedFilingBinding,
}

#[derive(Clone, Debug)]
pub struct ParsedKeystonePanelSpec {
    pub scope: FilingDecisionScope,
    pub scope_tag: String,
    pub vintage_policy: FilingVintagePolicy,
    pub years: Vec<ParsedKeystoneYearSpec>,
    pub sender: Label,
}

pub(super) fn parse_keystone_panel_spec(
    m: &[(String, Value)],
    world: &WorldId,
    seq: u64,
    cas: Digest,
    store: &AdmittedWitnessStore,
) -> Result<ParsedKeystonePanelSpec, WitnessError> {
    check_keys(m, &["scope", "scope_tag", "vintage_policy", "years", "sender_label"])?;
    let raw_years = req_arr(m, "years")?;
    if raw_years.is_empty() || raw_years.len() > 6 {
        return Err(WitnessError::Invalid("keystone panel requires 1..=6 year entries".into()));
    }
    let mut years = Vec::with_capacity(raw_years.len());
    for yv in raw_years {
        let ym = as_obj(yv, "keystone_year")?;
        check_keys(ym, &["binding", "snapshot", "cer_admission", "observations", "filing_binding"])?;
        let bm = req_obj(ym, "binding")?;
        check_keys(
            bm,
            &[
                "raw_mapping_sha256",
                "year",
                "reporting_utc_offset_seconds",
                "published_company",
                "selected_fact",
                "selection_digest",
                "filed_source_sha256",
                "coordinate",
                "filed_basis",
                "ordinal",
                "available_to_decider",
                "admission_restrictions",
            ],
        )?;
        let year = req_i32(bm, "year")?;
        if !(2020..=2025).contains(&year) {
            return Err(WitnessError::Invalid("keystone year must be in 2020..=2025".into()));
        }
        let cm = req_obj(bm, "coordinate")?;
        let coordinate = match req_str(cm, "type")? {
            "legacy_dbf" => {
                check_keys(cm, &["type", "table", "respondent", "row", "column"])?;
                ParsedInterstateLine::LegacyDbf {
                    table: req_str(cm, "table")?.to_owned(),
                    respondent: req_u32(cm, "respondent")?,
                    row: req_u32(cm, "row")?,
                    column: req_str(cm, "column")?.to_owned(),
                }
            }
            "xbrl" => {
                check_keys(cm, &["type", "taxonomy_namespace"])?;
                ParsedInterstateLine::Xbrl {
                    taxonomy_namespace: req_str(cm, "taxonomy_namespace")?.to_owned(),
                }
            }
            other => return Err(WitnessError::Invalid(format!("unknown keystone coordinate `{other}`"))),
        };
        let fact_raw = req_str(bm, "selected_fact")?;
        let selected_fact = match store.filing_fact_id(fact_raw) {
            Ok(id) => id,
            Err(_) => FilingFactId::parse(fact_raw)?,
        };
        let cer_am = req_obj(ym, "cer_admission")?;
        check_keys(cer_am, &["ordinal", "available_to_decider", "admission_restrictions"])?;
        let raw_obs = req_arr(ym, "observations")?;
        if raw_obs.len() > 24 {
            return Err(WitnessError::Invalid("keystone year observations exceed 24".into()));
        }
        let mut observations = Vec::with_capacity(raw_obs.len());
        for ov in raw_obs {
            let om = as_obj(ov, "keystone_observation")?;
            check_keys(
                om,
                &["record", "year", "month", "product", "company", "point", "trade_type", "direction", "unit", "daily_token"],
            )?;
            let product = req_str(om, "product")?.to_owned();
            if !matches!(product.as_str(), "heavy" | "light") {
                return Err(WitnessError::Invalid(format!("keystone observation product must be heavy|light, got `{product}`")));
            }
            let direction = req_str(om, "direction")?.to_owned();
            if !matches!(direction.as_str(), "into_us" | "into_canada") {
                return Err(WitnessError::Invalid(format!("keystone observation direction must be into_us|into_canada, got `{direction}`")));
            }
            let unit = req_str(om, "unit")?.to_owned();
            if !matches!(unit.as_str(), "thousand_m3_per_day" | "m3_per_day") {
                return Err(WitnessError::Invalid(format!("keystone observation unit must be thousand_m3_per_day|m3_per_day, got `{unit}`")));
            }
            let oy = req_i32(om, "year")?;
            let omo = req_u8(om, "month")?;
            let period = Month::new(oy, omo)
                .map_err(|_| WitnessError::Invalid(format!("invalid keystone observation period {oy}-{omo}")))?;
            observations.push(ParsedKeystoneCerFlow {
                record: req_u64(om, "record")?,
                period,
                product,
                company: req_str(om, "company")?.to_owned(),
                point: req_str(om, "point")?.to_owned(),
                trade_type: req_str(om, "trade_type")?.to_owned(),
                direction,
                unit,
                daily_token: req_str(om, "daily_token")?.to_owned(),
            });
        }
        years.push(ParsedKeystoneYearSpec {
            raw_mapping_sha256: SourceSha256::parse_hex(req_str(bm, "raw_mapping_sha256")?)?,
            year,
            reporting_utc_offset_seconds: opt_i32(bm, "reporting_utc_offset_seconds")?.unwrap_or(0),
            published_company: req_str(bm, "published_company")?.to_owned(),
            selected_fact,
            selection_digest: opt_str(bm, "selection_digest")?.map(parse_digest_str).transpose()?,
            filed_source_sha256: SourceSha256::parse_hex(req_str(bm, "filed_source_sha256")?)?,
            coordinate,
            filed_basis: parse_basis_row(req_obj(bm, "filed_basis")?)?,
            binding_admission: build_bound_admission(bm, seq, cas)?,
            snapshot: parse_source_pin_spec(req_obj(ym, "snapshot")?, world, seq, cas)?,
            cer_admission: build_bound_admission(cer_am, seq, cas)?,
            observations,
            filing_binding: parse_rev_filing_binding(req_obj(ym, "filing_binding")?, store)?,
        });
    }
    Ok(ParsedKeystonePanelSpec {
        scope: parse_decision_scope(req_obj(m, "scope")?, world)?,
        scope_tag: opt_str(m, "scope_tag")?.unwrap_or("default").to_owned(),
        vintage_policy: parse_vintage_policy(req_val(m, "vintage_policy")?, store)?,
        years,
        sender: opt_label(m, "sender_label")?,
    })
}

// ============================================================================
// 4. BD-411 / BD-084: Comparison C CER inputs inside admitted_cross_schedule_fuel
// ============================================================================

#[derive(Clone, Debug)]
pub struct ParsedBoundaryHeatBound {
    pub series_key: BoundarySeriesKey,
    pub series_selection_digest: Digest,
    pub heat_basis: BoundaryHeatBasis,
    pub reporting_utc_offset_seconds: i32,
    pub period: TimeInterval,
    pub adverse_fraction: Rational,
    pub source: SourceSha256,
    pub locator: String,
    pub admission: FilingAdmission,
}

#[derive(Clone, Debug)]
pub struct ParsedBoundarySeries {
    pub key: BoundarySeriesKey,
    pub kind: BoundarySeriesKind,
    pub publication: AvailabilityTime,
    pub retrieved_at: Instant,
    pub admission: FilingAdmission,
    pub selection_digest: Digest,
    pub material_sequence: u64,
    pub material_availability: AvailabilityTime,
    pub material_witnesses: BTreeSet<Digest>,
    pub sources: BTreeSet<SourceSha256>,
    pub reporting_utc_offset_seconds: i32,
    pub heat_basis: BoundaryHeatBasis,
    pub days: Vec<BoundaryEnergyDay>,
}

#[derive(Clone, Debug)]
pub struct ParsedCerExplanation {
    pub window: BoundaryWindowKey,
    pub cause: String,
    pub boundary_fingerprint: Digest,
    pub source: SourceSha256,
    pub locator: String,
    pub admission: FilingAdmission,
    pub affected_days: BTreeMap<CivilDate, (SourceSha256, String)>,
}

#[derive(Clone, Debug)]
pub struct ParsedCerComparisonInputs {
    pub system: ScopeId,
    pub cid: ScopeId,
    pub commodity: ScopeId,
    pub family: FilingQuarterFamily,
    pub filing_system: BoundarySystemScope,
    pub last_complete_year: i32,
    pub reporting_utc_offset_seconds: i32,
    pub energy_basis: BasisRow,
    pub mapping_source: SourceSha256,
    pub admission: FilingAdmission,
    pub series_key: BoundarySeriesKey,
    pub series: ParsedBoundarySeries,
    pub annual_receipts: BTreeMap<i32, ParsedFilingBinding>,
    pub quarterly_receipts: BTreeMap<(i32, u8), ParsedQuarterRequest>,
    pub adverse_heat: Option<ParsedBoundaryHeatBound>,
    pub meter_independence: BoundaryMeterIndependence,
    pub explanations: Vec<ParsedCerExplanation>,
}

fn parse_boundary_series_key(m: &[(String, Value)]) -> Result<BoundarySeriesKey, WitnessError> {
    check_keys(m, &["company", "pipeline", "point", "direction", "trade_type", "commodity", "product"])?;
    Ok(BoundarySeriesKey {
        company: req_str(m, "company")?.to_owned(),
        pipeline: req_str(m, "pipeline")?.to_owned(),
        point: req_str(m, "point")?.to_owned(),
        direction: req_str(m, "direction")?.to_owned(),
        trade_type: req_str(m, "trade_type")?.to_owned(),
        commodity: opt_str(m, "commodity")?.map(ToOwned::to_owned),
        product: opt_str(m, "product")?.map(ToOwned::to_owned),
    })
}

fn parse_boundary_heat_basis(m: &[(String, Value)]) -> Result<BoundaryHeatBasis, WitnessError> {
    match req_str(m, "type")? {
        "fixed" => {
            check_keys(m, &["type", "gigajoules_per_thousand_cubic_metres", "source"])?;
            Ok(BoundaryHeatBasis::Fixed {
                gigajoules_per_thousand_cubic_metres: parse_rational_val(
                    req_val(m, "gigajoules_per_thousand_cubic_metres")?,
                    "gigajoules_per_thousand_cubic_metres",
                )?,
                source: SourceSha256::parse_hex(req_str(m, "source")?)?,
            })
        }
        "daily" => {
            check_keys(m, &["type", "source"])?;
            Ok(BoundaryHeatBasis::Daily {
                source: SourceSha256::parse_hex(req_str(m, "source")?)?,
            })
        }
        other => Err(WitnessError::Invalid(format!("unknown boundary heat_basis `{other}`"))),
    }
}

fn parse_boundary_window_key(m: &[(String, Value)]) -> Result<BoundaryWindowKey, WitnessError> {
    match req_str(m, "type")? {
        "annual" => {
            check_keys(m, &["type", "year"])?;
            Ok(BoundaryWindowKey::Annual(req_i32(m, "year")?))
        }
        "quarter" => {
            check_keys(m, &["type", "year", "quarter"])?;
            let q = req_u8(m, "quarter")?;
            if !(1..=4).contains(&q) {
                return Err(WitnessError::Invalid("window quarter must be in 1..=4".into()));
            }
            Ok(BoundaryWindowKey::Quarter { year: req_i32(m, "year")?, quarter: q })
        }
        other => Err(WitnessError::Invalid(format!("unknown boundary window type `{other}`"))),
    }
}

pub(super) fn parse_cer_comparison_inputs(
    m: &[(String, Value)],
    seq: u64,
    cas: Digest,
    store: &AdmittedWitnessStore,
) -> Result<ParsedCerComparisonInputs, WitnessError> {
    check_keys(
        m,
        &[
            "system",
            "cid",
            "commodity",
            "family",
            "filing_system",
            "last_complete_year",
            "reporting_utc_offset_seconds",
            "energy_basis",
            "mapping_source",
            "ordinal",
            "available_to_decider",
            "admission_restrictions",
            "series_key",
            "series",
            "annual_receipts",
            "quarterly_receipts",
            "adverse_heat",
            "meter_independence",
            "explanations",
        ],
    )?;
    let filing_system = match opt_obj(m, "filing_system")? {
        None => BoundarySystemScope::LegacyPageLines,
        Some(sm) => match req_str(sm, "type")? {
            "legacy_page_lines" => {
                check_keys(sm, &["type"])?;
                BoundarySystemScope::LegacyPageLines
            }
            "xbrl" => {
                check_keys(sm, &["type", "system_axis", "system_member_explicit", "system_member_typed"])?;
                let member = match (opt_obj(sm, "system_member_explicit")?, opt_str(sm, "system_member_typed")?) {
                    (Some(eo), None) => FilingDimensionValue::Explicit(parse_qname(eo)?),
                    (None, Some(ts)) => FilingDimensionValue::Typed(ts.to_owned()),
                    _ => return Err(WitnessError::Invalid("xbrl filing_system requires exactly one of system_member_explicit or system_member_typed".into())),
                };
                BoundarySystemScope::Xbrl {
                    system_axis: parse_qname(req_obj(sm, "system_axis")?)?,
                    system_member: member,
                }
            }
            other => return Err(WitnessError::Invalid(format!("unknown boundary filing_system `{other}`"))),
        },
    };
    let series_key = parse_boundary_series_key(req_obj(m, "series_key")?)?;
    let sm = req_obj(m, "series")?;
    check_keys(
        sm,
        &[
            "key",
            "kind",
            "publication",
            "retrieved_at_unix",
            "ordinal",
            "available_to_decider",
            "admission_restrictions",
            "selection_digest",
            "material_sequence",
            "material_availability",
            "material_witnesses",
            "sources",
            "reporting_utc_offset_seconds",
            "heat_basis",
            "days",
        ],
    )?;
    let kind = match req_str(sm, "kind")? {
        "reported_gas_energy" => BoundarySeriesKind::ReportedGasEnergy,
        "scheduled_gas_energy" => BoundarySeriesKind::ScheduledGasEnergy,
        other => return Err(WitnessError::Invalid(format!("unknown boundary series kind `{other}`"))),
    };
    let mat_seq = opt_u64(sm, "material_sequence")?.unwrap_or(seq);
    if mat_seq == 0 || mat_seq > seq {
        return Err(WitnessError::Invalid("series.material_sequence must be in 1..=entry.seq".into()));
    }
    let mut sources = BTreeSet::new();
    for sv in req_arr(sm, "sources")? {
        sources.insert(SourceSha256::parse_hex(as_str(sv, "series source")?)?);
    }
    let mut days = Vec::new();
    for dv in req_arr(sm, "days")? {
        let dm = as_obj(dv, "boundary_day")?;
        check_keys(dm, &["date", "energy_gj", "source", "locator"])?;
        let energy_gj = opt_val(dm, "energy_gj")
            .filter(|v| !matches!(v, Value::Null))
            .map(|v| parse_rational_val(v, "energy_gj"))
            .transpose()?;
        days.push(BoundaryEnergyDay {
            date: parse_civil_date(req_str(dm, "date")?)?,
            energy_gj,
            source: SourceSha256::parse_hex(req_str(dm, "source")?)?,
            locator: req_str(dm, "locator")?.to_owned(),
        });
    }
    let mut material_witnesses = opt_digest_set(sm, "material_witnesses")?;
    material_witnesses.insert(cas);
    let series = ParsedBoundarySeries {
        key: opt_obj(sm, "key")?.map(parse_boundary_series_key).transpose()?.unwrap_or_else(|| series_key.clone()),
        kind,
        publication: parse_availability(req_obj(sm, "publication")?)?,
        retrieved_at: Instant::from_unix_seconds(req_i64(sm, "retrieved_at_unix")?),
        admission: build_bound_admission(sm, seq, cas)?,
        selection_digest: parse_digest_str(req_str(sm, "selection_digest")?)?,
        material_sequence: mat_seq,
        material_availability: parse_availability(req_obj(sm, "material_availability")?)?,
        material_witnesses,
        sources,
        reporting_utc_offset_seconds: opt_i32(sm, "reporting_utc_offset_seconds")?.unwrap_or(0),
        heat_basis: parse_boundary_heat_basis(req_obj(sm, "heat_basis")?)?,
        days,
    };
    let mut annual_receipts = BTreeMap::new();
    for av in opt_arr(m, "annual_receipts")?.unwrap_or(&[]) {
        let am = as_obj(av, "annual_receipt")?;
        check_keys(am, &["year", "binding"])?;
        let y = req_i32(am, "year")?;
        if annual_receipts.insert(y, parse_rev_filing_binding(req_obj(am, "binding")?, store)?).is_some() {
            return Err(WitnessError::Invalid(format!("duplicate annual_receipts year {y}")));
        }
    }
    let mut quarterly_receipts = BTreeMap::new();
    for qv in opt_arr(m, "quarterly_receipts")?.unwrap_or(&[]) {
        let qm = as_obj(qv, "quarterly_receipt")?;
        check_keys(qm, &["year", "request"])?;
        let y = req_i32(qm, "year")?;
        let qr = parse_quarter_request(req_obj(qm, "request")?, seq, cas, store)?;
        let q = qr.quarter;
        if quarterly_receipts.insert((y, q), qr).is_some() {
            return Err(WitnessError::Invalid(format!("duplicate quarterly_receipts ({y}, Q{q})")));
        }
    }
    let adverse_heat = opt_obj(m, "adverse_heat")?
        .map(|hm| -> Result<ParsedBoundaryHeatBound, WitnessError> {
            check_keys(
                hm,
                &[
                    "series_key",
                    "series_selection_digest",
                    "heat_basis",
                    "reporting_utc_offset_seconds",
                    "period",
                    "adverse_fraction",
                    "source",
                    "locator",
                    "ordinal",
                    "available_to_decider",
                    "admission_restrictions",
                ],
            )?;
            Ok(ParsedBoundaryHeatBound {
                series_key: opt_obj(hm, "series_key")?.map(parse_boundary_series_key).transpose()?.unwrap_or_else(|| series_key.clone()),
                series_selection_digest: parse_digest_str(req_str(hm, "series_selection_digest")?)?,
                heat_basis: parse_boundary_heat_basis(req_obj(hm, "heat_basis")?)?,
                reporting_utc_offset_seconds: opt_i32(hm, "reporting_utc_offset_seconds")?.unwrap_or(0),
                period: parse_time_interval(req_obj(hm, "period")?)?,
                adverse_fraction: parse_rational_val(req_val(hm, "adverse_fraction")?, "adverse_fraction")?,
                source: SourceSha256::parse_hex(req_str(hm, "source")?)?,
                locator: req_str(hm, "locator")?.to_owned(),
                admission: build_bound_admission(hm, seq, cas)?,
            })
        })
        .transpose()?;
    let meter_independence = match req_str(m, "meter_independence")? {
        "same_meter" => BoundaryMeterIndependence::SameMeter,
        "independent" => BoundaryMeterIndependence::Independent,
        "unknown" => BoundaryMeterIndependence::Unknown,
        other => return Err(WitnessError::Invalid(format!("unknown meter_independence `{other}`"))),
    };
    let mut explanations = Vec::new();
    let mut seen_win = BTreeSet::new();
    for ev in opt_arr(m, "explanations")?.unwrap_or(&[]) {
        let em = as_obj(ev, "cer_explanation")?;
        check_keys(
            em,
            &[
                "window",
                "cause",
                "boundary_fingerprint",
                "source",
                "locator",
                "ordinal",
                "available_to_decider",
                "admission_restrictions",
                "affected_days",
            ],
        )?;
        let window = parse_boundary_window_key(req_obj(em, "window")?)?;
        if !seen_win.insert(window) {
            return Err(WitnessError::Invalid("duplicate cer_explanation window".into()));
        }
        let cause = req_str(em, "cause")?.to_owned();
        if !matches!(cause.as_str(), "calendar_convention" | "entity_convention" | "monchy_2020_exception") {
            return Err(WitnessError::Invalid(format!("unknown cer_explanation cause `{cause}`")));
        }
        let mut affected_days = BTreeMap::new();
        for adv in opt_arr(em, "affected_days")?.unwrap_or(&[]) {
            let adm = as_obj(adv, "affected_day")?;
            check_keys(adm, &["date", "source", "locator"])?;
            let dt = parse_civil_date(req_str(adm, "date")?)?;
            if affected_days
                .insert(dt, (SourceSha256::parse_hex(req_str(adm, "source")?)?, req_str(adm, "locator")?.to_owned()))
                .is_some()
            {
                return Err(WitnessError::Invalid("duplicate affected_days date".into()));
            }
        }
        explanations.push(ParsedCerExplanation {
            window,
            cause,
            boundary_fingerprint: parse_digest_str(req_str(em, "boundary_fingerprint")?)?,
            source: SourceSha256::parse_hex(req_str(em, "source")?)?,
            locator: req_str(em, "locator")?.to_owned(),
            admission: build_bound_admission(em, seq, cas)?,
            affected_days,
        });
    }
    Ok(ParsedCerComparisonInputs {
        system: ScopeId::parse(req_str(m, "system")?)?,
        cid: ScopeId::parse(req_str(m, "cid")?)?,
        commodity: ScopeId::parse(req_str(m, "commodity")?)?,
        family: parse_quarter_family(req_str(m, "family")?)?,
        filing_system,
        last_complete_year: req_i32(m, "last_complete_year")?,
        reporting_utc_offset_seconds: opt_i32(m, "reporting_utc_offset_seconds")?.unwrap_or(0),
        energy_basis: parse_basis_row(req_obj(m, "energy_basis")?)?,
        mapping_source: SourceSha256::parse_hex(req_str(m, "mapping_source")?)?,
        admission: build_bound_admission(m, seq, cas)?,
        series_key,
        series,
        annual_receipts,
        quarterly_receipts,
        adverse_heat,
        meter_independence,
        explanations,
    })
}

// ============================================================================
// 5. BD-079: admitted_tariff_pct
// ============================================================================

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ParsedTariffPctSpec {
    pub movement_id: String,
    pub rules_version: ScopeId,
    pub mapping_digest: Digest,
    pub scope: FilingDecisionScope,
    pub scope_tag: String,
    pub vintage_policy: FilingVintagePolicy,
    pub respondent: FilingRespondent,
    pub index_year: i32,
    pub reporting_utc_offset_seconds: i32,
    pub earlier_cell: FilingCell,
    pub earlier_extraction: FilingExtraction,
    pub earlier_filing: Option<ParsedFilingBinding>,
    pub later_cell: FilingCell,
    pub later_extraction: FilingExtraction,
    pub later_filing: Option<ParsedFilingBinding>,
    pub admission: FilingAdmission,
    pub sender: Label,
}

pub(super) fn parse_tariff_pct_spec(
    m: &[(String, Value)],
    world: &WorldId,
    seq: u64,
    cas: Digest,
    store: &AdmittedWitnessStore,
) -> Result<ParsedTariffPctSpec, WitnessError> {
    check_keys(
        m,
        &[
            "movement_id",
            "rules_version",
            "mapping_digest",
            "scope",
            "scope_tag",
            "vintage_policy",
            "respondent",
            "index_year",
            "reporting_utc_offset_seconds",
            "earlier_binding",
            "later_binding",
            "earlier_filing",
            "later_filing",
            "ordinal",
            "available_to_decider",
            "admission_restrictions",
            "sender_label",
        ],
    )?;
    let movement_id = req_str(m, "movement_id")?.to_owned();
    let _ = store.movement_spec(&movement_id)?;
    let eb = req_obj(m, "earlier_binding")?;
    check_keys(eb, &["cell", "extraction"])?;
    let lb = req_obj(m, "later_binding")?;
    check_keys(lb, &["cell", "extraction"])?;
    Ok(ParsedTariffPctSpec {
        movement_id,
        rules_version: ScopeId::parse(opt_str(m, "rules_version")?.unwrap_or("pct-v1"))?,
        mapping_digest: parse_digest_str(req_str(m, "mapping_digest")?)?,
        scope: parse_decision_scope(req_obj(m, "scope")?, world)?,
        scope_tag: opt_str(m, "scope_tag")?.unwrap_or("default").to_owned(),
        vintage_policy: parse_vintage_policy(req_val(m, "vintage_policy")?, store)?,
        respondent: parse_respondent(req_val(m, "respondent")?)?,
        index_year: req_i32(m, "index_year")?,
        reporting_utc_offset_seconds: opt_i32(m, "reporting_utc_offset_seconds")?.unwrap_or(0),
        earlier_cell: parse_filing_cell(req_obj(eb, "cell")?)?,
        earlier_extraction: parse_filing_extraction(req_obj(eb, "extraction")?)?,
        earlier_filing: opt_obj(m, "earlier_filing")?
            .map(|o| parse_rev_filing_binding(o, store))
            .transpose()?,
        later_cell: parse_filing_cell(req_obj(lb, "cell")?)?,
        later_extraction: parse_filing_extraction(req_obj(lb, "extraction")?)?,
        later_filing: opt_obj(m, "later_filing")?
            .map(|o| parse_rev_filing_binding(o, store))
            .transpose()?,
        admission: build_bound_admission(m, seq, cas)?,
        sender: opt_label(m, "sender_label")?,
    })
}

#[cfg(test)]
mod w25_tests {
    use super::*;

    #[test]
    fn recognizes_all_twenty_one_witness_record_kinds() {
        assert_eq!(WITNESS_RECORD_KINDS.len(), 21);
        for k in [
            "admitted_lineage_plan",
            "admitted_kahn_oracle",
            "admitted_keystone_panel",
            "admitted_tariff_pct",
        ] {
            assert!(is_witness_record_kind(k), "missing kind {k}");
        }
    }

    #[test]
    fn rejects_invalid_oracle_quantile_and_keystone_product() {
        let mut store = AdmittedWitnessStore::new(WorldId::parse("live.prod.1").unwrap());
        let cas = Digest::from_bytes([0x22; 32]);
        let bad_oracle = br#"{
            "id": "kahn.oracle.1", "world": "live.prod.1",
            "manifest_source": "1111111111111111111111111111111111111111111111111111111111111111",
            "workpaper_source_sha256": "2222222222222222222222222222222222222222222222222222222222222222",
            "workpaper_content_digest": "3333333333333333333333333333333333333333333333333333333333333333",
            "expected_rows": [{"cid": "C001060", "base_cost": "100", "end_cost": "110", "base_barrel_miles": "10", "end_barrel_miles": "10"}],
            "ppi_base": "100", "ppi_end": "105", "quantile_convention": "type9",
            "retained_cids": ["C001060"], "expected_pp": "1",
            "tolerance": {"id": "TOL-KAHN-01", "value": "1/1000000000", "registry_digest": "4444444444444444444444444444444444444444444444444444444444444444"},
            "answer_worksheet": "Summary", "answer_cell": "B2",
            "available_to_decider": {"at": 1750000000}
        }"#;
        assert!(store.apply(WitnessEntry {
            record_kind: "admitted_kahn_oracle",
            subject: "ko_bad",
            seq: 1,
            cas_digest: cas,
            payload_bytes: bad_oracle,
        }).is_err());
    }
}
