//! Wave-26 neutral witness and domain request codecs for:
//! - `BD-083` (`admitted_page520_census` -> `Page520Snapshot::project`, `admitted_frozen_census` -> `compare_frozen_census`)
//! - `BD-060`/`BD-076` (`admitted_workpaper_manifest` -> `WorkpaperManifest::compare_workpaper` & `admit_rm26_report`)
//! - `BD-072`/`BD-073` (`crosswalk_candidates` -> `CandidateIndex::generate`, `crosswalk_em` -> `fit_em`).

use super::w24::{ParsedWorkpaperDisposition, ParsedWorkpaperRow, ParsedWorkpaperSourceId, parse_wb_cell, parse_wp_source_id};
use super::*;

fn find_val<'a>(m: &'a [(String, Value)], k: &str) -> Option<&'a Value> {
    m.iter().find(|(name, _)| name == k).map(|(_, v)| v)
}

// ============================================================================
// 1. BD-083: admitted_page520_census & admitted_frozen_census
// ============================================================================

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ParsedCensusKey {
    pub cid: ScopeId,
    pub year: i32,
    pub system: FilingDimensionValue,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ParsedPage520RosterRow {
    pub key: ParsedCensusKey,
    pub filing_id: ScopeId,
    pub published: Instant,
    pub source: SourceSha256,
    pub receipts_16: Option<ParsedFilingBinding>,
    pub deliveries_30: Option<ParsedFilingBinding>,
    pub lauf_32: Option<ParsedFilingBinding>,
    pub filed_total_34: Option<ParsedFilingBinding>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ParsedPage520CensusSpec {
    pub snapshot: SourceSha256,
    pub linkbase: SourceSha256,
    pub tolerance_row: SourceSha256,
    pub decision: FilingDecisionScope,
    pub scope_tag: String,
    pub vintage_policy: FilingVintagePolicy,
    pub read_mode: FilingReadMode,
    pub receipts_16_qname: FilingQName,
    pub deliveries_30_qname: FilingQName,
    pub lauf_32_qname: FilingQName,
    pub filed_total_34_qname: FilingQName,
    pub system_axis: FilingQName,
    pub members: BTreeMap<FilingDimensionValue, FilingDimensionValue>,
    pub totals: BTreeSet<FilingDimensionValue>,
    pub basis: BasisRow,
    pub minutes_east_of_utc: i16,
    pub restrictions: SourceRestrictions,
    pub roster: Vec<ParsedPage520RosterRow>,
    pub sender: Label,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ParsedExpectedCensusRow {
    pub key: ParsedCensusKey,
    pub filing_id: ScopeId,
    pub published: Instant,
    pub source: SourceSha256,
    pub receipts_state: String,
    pub present_30_32_34: (bool, bool, bool),
    pub filed_arithmetic: Option<bool>,
    pub complete_receipts: Option<bool>,
    pub zero_fill_receipts: Option<bool>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ParsedFrozenCensusPanelSpec {
    pub manifest: SourceSha256,
    pub snapshot: SourceSha256,
    pub linkbase: SourceSha256,
    pub tolerance_row: SourceSha256,
    pub cut: Instant,
    pub rows: Vec<ParsedExpectedCensusRow>,
    pub sender: Label,
}

fn parse_dim_val(v: &Value) -> Result<FilingDimensionValue, WitnessError> {
    if let Value::String(s) = v {
        return Ok(FilingDimensionValue::Typed(s.clone()));
    }
    let m = as_obj(v, "dimension_value")?;
    check_keys(m, &["explicit", "typed"])?;
    if let Some(eo) = opt_obj(m, "explicit")? {
        Ok(FilingDimensionValue::Explicit(parse_qname(eo)?))
    } else {
        Ok(FilingDimensionValue::Typed(req_str(m, "typed")?.to_owned()))
    }
}

fn parse_census_key(m: &[(String, Value)]) -> Result<ParsedCensusKey, WitnessError> {
    check_keys(m, &["cid", "year", "system"])?;
    Ok(ParsedCensusKey {
        cid: ScopeId::parse(req_str(m, "cid")?)?,
        year: req_i32(m, "year")?,
        system: parse_dim_val(req_val(m, "system")?)?,
    })
}

pub(super) fn parse_page520_census_spec(
    obj: &[(String, Value)],
    expected_world: &WorldId,
    store: &AdmittedWitnessStore,
) -> Result<ParsedPage520CensusSpec, WitnessError> {
    check_keys(obj, &[
        "snapshot", "linkbase", "tolerance_row", "decision", "scope_tag", "vintage_policy",
        "read_mode", "concepts", "system_axis", "members", "totals", "basis",
        "minutes_east_of_utc", "restrictions", "roster", "sender_label",
    ])?;
    let decision = parse_decision_scope(req_obj(obj, "decision")?, expected_world)?;
    let scope_tag = opt_str(obj, "scope_tag")?.unwrap_or("default").to_owned();
    let vintage_policy = parse_vintage_policy(req_val(obj, "vintage_policy")?, store)?;
    let read_mode = parse_read_mode(opt_str(obj, "read_mode")?)?;
    let cobj = req_obj(obj, "concepts")?;
    check_keys(cobj, &["receipts_16", "deliveries_30", "lauf_32", "filed_total_34"])?;
    let mut members = BTreeMap::new();
    for item in opt_arr(obj, "members")?.unwrap_or(&[]) {
        let mm = as_obj(item, "member_alias")?;
        check_keys(mm, &["from", "to"])?;
        let from = parse_dim_val(req_val(mm, "from")?)?;
        let to = parse_dim_val(req_val(mm, "to")?)?;
        if members.insert(from, to).is_some() {
            return Err(WitnessError::Invalid("duplicate member alias in admitted_page520_census".into()));
        }
    }
    let mut totals = BTreeSet::new();
    for item in opt_arr(obj, "totals")?.unwrap_or(&[]) {
        totals.insert(parse_dim_val(item)?);
    }
    let rm = req_obj(obj, "restrictions")?;
    check_keys(rm, &["label", "rights"])?;
    let restrictions = SourceRestrictions {
        label: opt_label(rm, "label")?,
        rights: opt_rights_manifest(rm, "rights")?,
    };
    let minutes_east_of_utc = i16::try_from(req_i32(obj, "minutes_east_of_utc")?)
        .map_err(|_| WitnessError::Invalid("minutes_east_of_utc exceeds i16".into()))?;
    let mut roster = Vec::new();
    for item in req_arr(obj, "roster")? {
        let row = as_obj(item, "census roster row")?;
        check_keys(row, &[
            "key", "filing_id", "published", "source",
            "receipts_16", "deliveries_30", "lauf_32", "filed_total_34",
        ])?;
        let opt_fb = |k: &str| -> Result<Option<ParsedFilingBinding>, WitnessError> {
            opt_obj(row, k)?.map(|m| parse_rev_filing_binding(m, store)).transpose()
        };
        roster.push(ParsedPage520RosterRow {
            key: parse_census_key(req_obj(row, "key")?)?,
            filing_id: ScopeId::parse(req_str(row, "filing_id")?)?,
            published: Instant::from_unix_seconds(req_i64(row, "published")?),
            source: SourceSha256::parse_hex(req_str(row, "source")?)?,
            receipts_16: opt_fb("receipts_16")?,
            deliveries_30: opt_fb("deliveries_30")?,
            lauf_32: opt_fb("lauf_32")?,
            filed_total_34: opt_fb("filed_total_34")?,
        });
    }
    Ok(ParsedPage520CensusSpec {
        snapshot: SourceSha256::parse_hex(req_str(obj, "snapshot")?)?,
        linkbase: SourceSha256::parse_hex(req_str(obj, "linkbase")?)?,
        tolerance_row: SourceSha256::parse_hex(req_str(obj, "tolerance_row")?)?,
        decision,
        scope_tag,
        vintage_policy,
        read_mode,
        receipts_16_qname: parse_qname(req_obj(cobj, "receipts_16")?)?,
        deliveries_30_qname: parse_qname(req_obj(cobj, "deliveries_30")?)?,
        lauf_32_qname: parse_qname(req_obj(cobj, "lauf_32")?)?,
        filed_total_34_qname: parse_qname(req_obj(cobj, "filed_total_34")?)?,
        system_axis: parse_qname(req_obj(obj, "system_axis")?)?,
        members,
        totals,
        basis: parse_basis_row(req_obj(obj, "basis")?)?,
        minutes_east_of_utc,
        restrictions,
        roster,
        sender: opt_label(obj, "sender_label")?,
    })
}

fn opt_bool_field(m: &[(String, Value)], k: &str) -> Result<Option<bool>, WitnessError> {
    match find_val(m, k) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::Bool(b)) => Ok(Some(*b)),
        Some(_) => Err(WitnessError::Invalid(format!("`{k}` must be boolean or null"))),
    }
}

pub(super) fn parse_frozen_census_panel_spec(
    obj: &[(String, Value)],
) -> Result<ParsedFrozenCensusPanelSpec, WitnessError> {
    check_keys(obj, &["manifest", "snapshot", "linkbase", "tolerance_row", "cut", "rows", "sender_label"])?;
    let mut rows = Vec::new();
    for item in req_arr(obj, "rows")? {
        let rm = as_obj(item, "frozen census row")?;
        check_keys(rm, &[
            "key", "filing_id", "published", "source", "receipts_state",
            "present_30", "present_32", "present_34",
            "filed_arithmetic", "complete_receipts", "zero_fill_receipts",
        ])?;
        let rs = req_str(rm, "receipts_state")?;
        if !matches!(rs, "positive" | "missing" | "nonpositive") {
            return Err(WitnessError::Invalid(format!("invalid receipts_state `{rs}`")));
        }
        rows.push(ParsedExpectedCensusRow {
            key: parse_census_key(req_obj(rm, "key")?)?,
            filing_id: ScopeId::parse(req_str(rm, "filing_id")?)?,
            published: Instant::from_unix_seconds(req_i64(rm, "published")?),
            source: SourceSha256::parse_hex(req_str(rm, "source")?)?,
            receipts_state: rs.to_owned(),
            present_30_32_34: (req_bool(rm, "present_30")?, req_bool(rm, "present_32")?, req_bool(rm, "present_34")?),
            filed_arithmetic: opt_bool_field(rm, "filed_arithmetic")?,
            complete_receipts: opt_bool_field(rm, "complete_receipts")?,
            zero_fill_receipts: opt_bool_field(rm, "zero_fill_receipts")?,
        });
    }
    Ok(ParsedFrozenCensusPanelSpec {
        manifest: SourceSha256::parse_hex(req_str(obj, "manifest")?)?,
        snapshot: SourceSha256::parse_hex(req_str(obj, "snapshot")?)?,
        linkbase: SourceSha256::parse_hex(req_str(obj, "linkbase")?)?,
        tolerance_row: SourceSha256::parse_hex(req_str(obj, "tolerance_row")?)?,
        cut: Instant::from_unix_seconds(req_i64(obj, "cut")?),
        rows,
        sender: opt_label(obj, "sender_label")?,
    })
}

// ============================================================================
// 2. BD-060 / BD-076: admitted_workpaper_manifest & RM26-6 report admission
// ============================================================================

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ParsedManifestRow {
    pub cid: String,
    pub base_barrel_miles: Rational,
    pub retained: bool,
}

#[derive(Clone, Debug)]
pub struct ParsedRm26AdmissionMeta {
    pub report_digest: Digest,
    pub map_sha256: SourceSha256,
    pub mapping_digest: Digest,
    pub source_sha256: SourceSha256,
    pub world: WorldId,
    pub vintage: String,
    pub publication_time: AvailabilityTime,
    pub admission: FilingAdmission,
    pub sources: Vec<(ParsedWorkpaperSourceId, FilingAdmission)>,
    pub barrel_mile_basis: BasisRow,
    pub declared_cids: BTreeSet<String>,
    pub exclusions: Vec<ParsedWorkpaperRow>,
    pub quantile_convention: String,
}

#[derive(Clone, Debug)]
pub struct ParsedWorkpaperManifestSpec {
    pub workpaper: String,
    pub workbook_blake3: Digest,
    pub extracted_input_digest: Digest,
    pub rows: Vec<ParsedManifestRow>,
    pub rm26: Option<ParsedRm26AdmissionMeta>,
    pub sender: Label,
}

pub(super) fn parse_workpaper_manifest_spec(
    obj: &[(String, Value)],
    expected_world: &WorldId,
    seq: u64,
    cas_digest: Digest,
) -> Result<ParsedWorkpaperManifestSpec, WitnessError> {
    check_keys(obj, &[
        "workpaper", "workbook_blake3", "extracted_input_digest", "rows", "rm26", "sender_label",
    ])?;
    let wp = req_str(obj, "workpaper")?;
    if !matches!(wp, "nopr" | "final") {
        return Err(WitnessError::Invalid(format!("workpaper must be nopr|final, got `{wp}`")));
    }
    let mut rows = Vec::new();
    for item in req_arr(obj, "rows")? {
        let rm = as_obj(item, "manifest row")?;
        check_keys(rm, &["cid", "base_barrel_miles", "retained"])?;
        rows.push(ParsedManifestRow {
            cid: req_str(rm, "cid")?.to_owned(),
            base_barrel_miles: parse_rational_val(req_val(rm, "base_barrel_miles")?, "base_barrel_miles")?,
            retained: req_bool(rm, "retained")?,
        });
    }
    let rm26 = if let Some(rm) = opt_obj(obj, "rm26")? {
        check_keys(rm, &[
            "report_digest", "map_sha256", "mapping_digest", "source_sha256", "world", "vintage",
            "publication_time", "sources", "barrel_mile_basis", "declared_cids", "exclusions",
            "quantile_convention", "ordinal", "available_to_decider", "admission_restrictions",
        ])?;
        let world = parse_world_matching(req_str(rm, "world")?, expected_world)?;
        let qc = opt_str(rm, "quantile_convention")?.unwrap_or("type7");
        if !matches!(qc, "type7" | "type6") {
            return Err(WitnessError::Invalid(format!("invalid quantile_convention `{qc}`")));
        }
        let mut sources = Vec::new();
        for s in req_arr(rm, "sources")? {
            let sm = as_obj(s, "rm26 source")?;
            check_keys(sm, &["id", "ordinal", "available_to_decider", "admission_restrictions"])?;
            sources.push((
                parse_wp_source_id(req_obj(sm, "id")?)?,
                build_bound_admission(sm, seq, cas_digest)?,
            ));
        }
        let mut declared_cids = BTreeSet::new();
        for c in req_arr(rm, "declared_cids")? {
            declared_cids.insert(as_str(c, "declared_cid")?.to_owned());
        }
        let mut exclusions = Vec::new();
        for ex in opt_arr(rm, "exclusions")?.unwrap_or(&[]) {
            let em = as_obj(ex, "rm26 exclusion")?;
            check_keys(em, &["cid", "reason", "evidence"])?;
            let mut evidence = Vec::new();
            for ev in req_arr(em, "evidence")? {
                evidence.push(parse_wp_source_id(as_obj(ev, "exclusion evidence")?)?);
            }
            exclusions.push(ParsedWorkpaperRow {
                cid: parse_wb_cell(req_obj(em, "cid")?)?,
                disposition: ParsedWorkpaperDisposition::Excluded {
                    reason: parse_wb_cell(req_obj(em, "reason")?)?,
                    evidence,
                },
            });
        }
        Some(ParsedRm26AdmissionMeta {
            report_digest: parse_digest_str(req_str(rm, "report_digest")?)?,
            map_sha256: SourceSha256::parse_hex(req_str(rm, "map_sha256")?)?,
            mapping_digest: parse_digest_str(req_str(rm, "mapping_digest")?)?,
            source_sha256: SourceSha256::parse_hex(req_str(rm, "source_sha256")?)?,
            world,
            vintage: req_str(rm, "vintage")?.to_owned(),
            publication_time: parse_availability(req_obj(rm, "publication_time")?)?,
            admission: build_bound_admission(rm, seq, cas_digest)?,
            sources,
            barrel_mile_basis: parse_basis_row(req_obj(rm, "barrel_mile_basis")?)?,
            declared_cids,
            exclusions,
            quantile_convention: qc.to_owned(),
        })
    } else {
        None
    };
    Ok(ParsedWorkpaperManifestSpec {
        workpaper: wp.to_owned(),
        workbook_blake3: parse_digest_str(req_str(obj, "workbook_blake3")?)?,
        extracted_input_digest: parse_digest_str(req_str(obj, "extracted_input_digest")?)?,
        rows,
        rm26,
        sender: opt_label(obj, "sender_label")?,
    })
}

// ============================================================================
// 3. BD-072 / BD-073: Pure JSON codecs for crosswalk_candidates & crosswalk_em
// ============================================================================

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum ParsedAvail<T> {
    Available(T),
    Unavailable(ScopeId),
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ParsedComparableSet {
    pub scheme: ScopeId,
    pub members: Vec<ScopeId>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ParsedAngularCoords {
    pub reference: ScopeId,
    pub lat_microdegrees: i32,
    pub lon_microdegrees: i32,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ParsedCandidateProfile {
    pub id: ScopeId,
    pub valid: TimeInterval,
    pub source: Digest,
    pub name: ParsedAvail<String>,
    pub commodity: ParsedAvail<ParsedComparableSet>,
    pub states: ParsedAvail<ParsedComparableSet>,
    pub counties: ParsedAvail<ParsedComparableSet>,
    pub coordinates: ParsedAvail<ParsedAngularCoords>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ParsedComparisonPolicy {
    pub id: ScopeId,
    pub source: Digest,
    pub state_threshold: Rational,
    pub county_threshold: Rational,
    pub coordinate_reference: ScopeId,
    pub lat_tol_microdegrees: u32,
    pub lon_tol_microdegrees: u32,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ParsedCrosswalkCandidatesReq {
    pub universe: Vec<ParsedCandidateProfile>,
    pub query: ParsedCandidateProfile,
    pub policy: ParsedComparisonPolicy,
}

fn parse_avail<T, F>(v: Option<&Value>, label: &str, parse_inner: F) -> Result<ParsedAvail<T>, WitnessError>
where
    F: FnOnce(&Value) -> Result<T, WitnessError>,
{
    let Some(val) = v else {
        return Ok(ParsedAvail::Unavailable(ScopeId::parse("xwalk-missing")?));
    };
    let m = as_obj(val, label)?;
    check_keys(m, &["available", "unavailable"])?;
    if let Some(reason) = opt_str(m, "unavailable")? {
        Ok(ParsedAvail::Unavailable(ScopeId::parse(reason)?))
    } else if let Some(av) = find_val(m, "available") {
        Ok(ParsedAvail::Available(parse_inner(av)?))
    } else {
        Err(WitnessError::Invalid(format!("`{label}` requires `available` or `unavailable`")))
    }
}

fn parse_comp_set(v: &Value) -> Result<ParsedComparableSet, WitnessError> {
    let m = as_obj(v, "comparable_set")?;
    check_keys(m, &["scheme", "members"])?;
    let mut members = Vec::new();
    for item in req_arr(m, "members")? {
        members.push(ScopeId::parse(as_str(item, "member")?)?);
    }
    Ok(ParsedComparableSet { scheme: ScopeId::parse(req_str(m, "scheme")?)?, members })
}

fn parse_coords(v: &Value) -> Result<ParsedAngularCoords, WitnessError> {
    let m = as_obj(v, "coordinates")?;
    check_keys(m, &["reference", "lat_microdegrees", "lon_microdegrees"])?;
    Ok(ParsedAngularCoords {
        reference: ScopeId::parse(req_str(m, "reference")?)?,
        lat_microdegrees: req_i32(m, "lat_microdegrees")?,
        lon_microdegrees: req_i32(m, "lon_microdegrees")?,
    })
}

fn parse_candidate_profile(m: &[(String, Value)]) -> Result<ParsedCandidateProfile, WitnessError> {
    check_keys(m, &["id", "valid", "source", "name", "commodity", "states", "counties", "coordinates"])?;
    Ok(ParsedCandidateProfile {
        id: ScopeId::parse(req_str(m, "id")?)?,
        valid: parse_time_interval(req_obj(m, "valid")?)?,
        source: parse_digest_str(req_str(m, "source")?)?,
        name: parse_avail(find_val(m, "name"), "name", |v| Ok(as_str(v, "name")?.to_owned()))?,
        commodity: parse_avail(find_val(m, "commodity"), "commodity", parse_comp_set)?,
        states: parse_avail(find_val(m, "states"), "states", parse_comp_set)?,
        counties: parse_avail(find_val(m, "counties"), "counties", parse_comp_set)?,
        coordinates: parse_avail(find_val(m, "coordinates"), "coordinates", parse_coords)?,
    })
}

pub fn decode_crosswalk_candidates_json(raw: &[u8]) -> Result<ParsedCrosswalkCandidatesReq, WitnessError> {
    let root = json::parse(raw).map_err(|e| WitnessError::Invalid(format!("invalid crosswalk JSON: {e}")))?;
    let m = as_obj(&root, "crosswalk_candidates")?;
    check_keys(m, &["universe", "query", "policy"])?;
    let mut universe = Vec::new();
    for item in req_arr(m, "universe")? {
        universe.push(parse_candidate_profile(as_obj(item, "universe profile")?)?);
    }
    let query = parse_candidate_profile(req_obj(m, "query")?)?;
    let pm = req_obj(m, "policy")?;
    check_keys(pm, &[
        "id", "source", "state_threshold", "county_threshold",
        "coordinate_reference", "lat_tol_microdegrees", "lon_tol_microdegrees",
    ])?;
    let policy = ParsedComparisonPolicy {
        id: ScopeId::parse(req_str(pm, "id")?)?,
        source: parse_digest_str(req_str(pm, "source")?)?,
        state_threshold: parse_rational_val(req_val(pm, "state_threshold")?, "state_threshold")?,
        county_threshold: parse_rational_val(req_val(pm, "county_threshold")?, "county_threshold")?,
        coordinate_reference: ScopeId::parse(req_str(pm, "coordinate_reference")?)?,
        lat_tol_microdegrees: req_u32(pm, "lat_tol_microdegrees")?,
        lon_tol_microdegrees: req_u32(pm, "lon_tol_microdegrees")?,
    };
    Ok(ParsedCrosswalkCandidatesReq { universe, query, policy })
}

#[derive(Clone, Debug, PartialEq)]
pub struct ParsedEmFeatureParam {
    pub feature: String,
    pub m: f64,
    pub u: f64,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum ParsedEmComp {
    Agree,
    Disagree,
    Unavailable(ScopeId),
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ParsedEmObs {
    pub candidate_input: Digest,
    pub comparisons: Vec<(String, ParsedEmComp)>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ParsedCrosswalkEmReq {
    pub prior: f64,
    pub source: Digest,
    pub registry: Digest,
    pub model_pin: Option<Digest>,
    pub parameters: Vec<ParsedEmFeatureParam>,
    pub observations: Vec<ParsedEmObs>,
    pub max_iterations: u32,
    pub max_parameter_change: f64,
}

fn parse_f64_j(v: &Value, k: &str) -> Result<f64, WitnessError> {
    let s = match v {
        Value::String(s) | Value::Number(s) => s.as_str(),
        _ => return Err(WitnessError::Invalid(format!("`{k}` must be decimal string or number"))),
    };
    let n = s.trim().parse::<f64>().map_err(|_| WitnessError::Invalid(format!("`{k}` invalid f64")))?;
    if !n.is_finite() {
        return Err(WitnessError::Invalid(format!("`{k}` must be finite")));
    }
    Ok(n)
}

pub fn decode_crosswalk_em_json(raw: &[u8]) -> Result<ParsedCrosswalkEmReq, WitnessError> {
    let root = json::parse(raw).map_err(|e| WitnessError::Invalid(format!("invalid crosswalk_em JSON: {e}")))?;
    let m = as_obj(&root, "crosswalk_em")?;
    check_keys(m, &["prior", "source", "registry", "model_pin", "parameters", "observations", "max_iterations", "max_parameter_change"])?;
    let mut parameters = Vec::new();
    for item in req_arr(m, "parameters")? {
        let pm = as_obj(item, "parameter")?;
        check_keys(pm, &["feature", "m", "u"])?;
        parameters.push(ParsedEmFeatureParam {
            feature: req_str(pm, "feature")?.to_owned(),
            m: parse_f64_j(req_val(pm, "m")?, "m")?,
            u: parse_f64_j(req_val(pm, "u")?, "u")?,
        });
    }
    let mut observations = Vec::new();
    for item in req_arr(m, "observations")? {
        let om = as_obj(item, "observation")?;
        check_keys(om, &["candidate_input", "comparisons"])?;
        let cmap = req_obj(om, "comparisons")?;
        let mut comparisons = Vec::with_capacity(cmap.len());
        for (fk, fv) in cmap {
            let c = match fv {
                Value::String(s) if s == "agree" => ParsedEmComp::Agree,
                Value::String(s) if s == "disagree" => ParsedEmComp::Disagree,
                Value::Object(cm) => {
                    check_keys(cm, &["unavailable"])?;
                    ParsedEmComp::Unavailable(ScopeId::parse(req_str(cm, "unavailable")?)?)
                }
                _ => return Err(WitnessError::Invalid(format!("invalid comparison for `{fk}`"))),
            };
            comparisons.push((fk.clone(), c));
        }
        observations.push(ParsedEmObs {
            candidate_input: parse_digest_str(req_str(om, "candidate_input")?)?,
            comparisons,
        });
    }
    Ok(ParsedCrosswalkEmReq {
        prior: parse_f64_j(req_val(m, "prior")?, "prior")?,
        source: parse_digest_str(req_str(m, "source")?)?,
        registry: parse_digest_str(req_str(m, "registry")?)?,
        model_pin: opt_str(m, "model_pin")?.map(parse_digest_str).transpose()?,
        parameters,
        observations,
        max_iterations: req_u32(m, "max_iterations")?,
        max_parameter_change: parse_f64_j(req_val(m, "max_parameter_change")?, "max_parameter_change")?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decodes_crosswalk_candidates_and_em_json() {
        let cand_raw = br#"{
            "universe": [{
                "id": "p1",
                "valid": {"start": 1700000000, "end": 1800000000},
                "source": "1111111111111111111111111111111111111111111111111111111111111111",
                "name": {"available": "Alpha Pipe LLC"},
                "commodity": {"available": {"scheme": "comm-v1", "members": ["gas"]}},
                "states": {"available": {"scheme": "usps", "members": ["TX", "LA"]}},
                "counties": {"unavailable": "not-filed"},
                "coordinates": {"available": {"reference": "wgs84-deg", "lat_microdegrees": 30000000, "lon_microdegrees": -95000000}}
            }],
            "query": {
                "id": "q1",
                "valid": {"start": 1700000000, "end": 1800000000},
                "source": "2222222222222222222222222222222222222222222222222222222222222222",
                "name": {"available": "ALPHA PIPE"},
                "commodity": {"available": {"scheme": "comm-v1", "members": ["gas"]}},
                "states": {"available": {"scheme": "usps", "members": ["TX"]}},
                "counties": {"unavailable": "not-filed"},
                "coordinates": {"available": {"reference": "wgs84-deg", "lat_microdegrees": 30001000, "lon_microdegrees": -95001000}}
            },
            "policy": {
                "id": "pol-1",
                "source": "3333333333333333333333333333333333333333333333333333333333333333",
                "state_threshold": "1/2",
                "county_threshold": "1/2",
                "coordinate_reference": "wgs84-deg",
                "lat_tol_microdegrees": 5000,
                "lon_tol_microdegrees": 5000
            }
        }"#;
        let parsed = decode_crosswalk_candidates_json(cand_raw).unwrap();
        assert_eq!(parsed.universe.len(), 1);
        assert_eq!(parsed.query.id.as_str(), "q1");

        let em_raw = br#"{
            "prior": "0.3",
            "source": "1111111111111111111111111111111111111111111111111111111111111111",
            "registry": "2222222222222222222222222222222222222222222222222222222222222222",
            "parameters": [{"feature": "name", "m": "0.9", "u": "0.1"}],
            "observations": [{"candidate_input": "3333333333333333333333333333333333333333333333333333333333333333", "comparisons": {"name": "agree"}}],
            "max_iterations": 50,
            "max_parameter_change": "0.0001"
        }"#;
        let em = decode_crosswalk_em_json(em_raw).unwrap();
        assert_eq!(em.observations.len(), 1);
        assert_eq!(WITNESS_RECORD_KINDS.len(), 25);
        for k in [
            "admitted_page520_census",
            "admitted_frozen_census",
            "admitted_workpaper_manifest",
            "admitted_xbrl_extraction",
        ] {
            assert!(is_witness_record_kind(k), "missing Wave-26 witness kind {k}");
        }
    }
}
