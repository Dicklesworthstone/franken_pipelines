//! Canonical JSON codecs and evaluation bridges for live DBF schedule extraction (`BD-055`),
//! CER gas CSV ingestion (`BD-058`), and CER daily coverage / boundary series projection (`BD-059`).
//!
//! Every entry point delegates directly to the real domain engines (`crate::dbf::extract_dbf`,
//! `fpline_harvest::cer::{CerGasSnapshot, CerGasHistory}`, and
//! `crate::boundary_coverage::project_cer_series`) without weakening schema pins, SHA-256 checks,
//! disclosure rights, or exact decimal/rational arithmetic.

use crate::boundary_coverage::{BoundaryHeatBasis, BoundarySeries, CerBoundaryError, project_cer_series};
use crate::dbf::{
    DbfColumnPeriod, DbfExtractionError, DbfKeyValue, DbfScheduleMap, DbfScheduleRule,
    DbfScheduleSpec, DbfUnitBinding,
};
use crate::mapping::ScheduleAddress;
use fpline_claim::{
    ClaimError, DisclosureForm, DisclosurePolicy, DisclosureUse, DisclosureVenue,
    EntitlementAccess, EntitlementGrant, FilingAdmission, FilingDecisionScope, FilingForm, Label,
    Projected, QueryCut, Recipient, RightsGrant, RightsManifest, ScopeId, SourceRestrictions,
    SourceRights, SourceSha256, SourceUse, ViewContext, ViewerContext,
};
use fpline_core::{Digest, WorldId, hash::hash};
use fpline_formats::json::{self, Value};
use fpline_harvest::cer::{
    CER_GAS_SERIES_FIELD, CerCapture, CerCoverageGap, CerCoverageQuantity, CerCoverageRead,
    CerCoverageRequest, CerError, CerGasHistory, CerGasSchema, CerGasSnapshot, CerHeatBasis,
    CerHeatDisposition, CerSeriesKey, CerVintageChange, CerVintageDiffRequest, CerVintageEndpoint,
};
use fpline_harvest::ecollection::{
    ECOLLECTION_INVENTORY_FIELD, FeedCapture, FeedError, FeedFileKind, FeedForm, FeedHistory, FeedHistoryError,
    FeedCoverageGap, FeedGap, FeedPeriod, FeedScope, FeedSnapshot, FeedSnapshotCut, FeedSourceClass,
    history_fingerprint, parser_fingerprint,
};
use fpline_time::{AvailabilityTime, CivilDate, Instant, TimeInterval};
use fpline_units::Rational;
use fpline_xbrl::sha256::sha256_bytes;
use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

/// Parsed DBF schedule-map JSON alongside request coordinates for `crate::dbf::extract_dbf`.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ParsedDbfSchedule {
    pub map: DbfScheduleMap,
    pub respondent: u32,
    pub report_year: i32,
    pub require_complete: bool,
}

/// Canonical form-kind label matching `ProjectionStore` / `CELL-FIL` `filing.fact` conventions.
#[must_use]
pub const fn dbf_form_kind_label(form: &FilingForm) -> &'static str {
    match form {
        FilingForm::Form2 => "FORM-2",
        FilingForm::Form2A => "FORM-2A",
        FilingForm::Form3Q => "FORM-3Q",
        FilingForm::Form6 => "FORM-6",
        FilingForm::Form6Q => "FORM-6Q",
        FilingForm::Cer(_) => "CER",
        FilingForm::Other(_) => "OTHER",
    }
}

fn hex_bytes_32(bytes: &[u8; 32]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn decode_hex_vec(s: &str) -> Result<Vec<u8>, &'static str> {
    let raw = s.trim();
    if raw.is_empty() || !raw.len().is_multiple_of(2) {
        return Err("exact_hex must be non-empty even-length hex");
    }
    let mut out = Vec::with_capacity(raw.len() / 2);
    for pair in raw.as_bytes().as_chunks::<2>().0 {
        let hi = (pair[0] as char).to_digit(16).ok_or("invalid hex digit")?;
        let lo = (pair[1] as char).to_digit(16).ok_or("invalid hex digit")?;
        out.push(((hi << 4) | lo) as u8);
    }
    Ok(out)
}

fn obj_get<'a>(m: &'a [(String, Value)], k: &str) -> Option<&'a Value> {
    m.iter().find(|(key, _)| key == k).map(|(_, v)| v)
}

fn check_allowed_keys(m: &[(String, Value)], allowed: &[&str]) -> Result<(), DbfExtractionError> {
    for (k, _) in m {
        if !allowed.contains(&k.as_str()) {
            return Err(DbfExtractionError::InvalidMapping("unknown schedule_map key"));
        }
    }
    Ok(())
}

fn req_str<'a>(m: &'a [(String, Value)], k: &str) -> Result<&'a str, DbfExtractionError> {
    match obj_get(m, k) {
        Some(Value::String(s)) => Ok(s.as_str()),
        _ => Err(DbfExtractionError::InvalidMapping("missing or non-string field")),
    }
}

fn opt_str<'a>(m: &'a [(String, Value)], k: &str) -> Result<Option<&'a str>, DbfExtractionError> {
    match obj_get(m, k) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::String(s)) => Ok(Some(s.as_str())),
        Some(_) => Err(DbfExtractionError::InvalidMapping("expected string field")),
    }
}

fn parse_canonical_int<T: std::str::FromStr>(v: &Value) -> Result<T, DbfExtractionError> {
    let raw = match v {
        Value::Number(n) => n.as_str(),
        Value::String(s) => s.as_str(),
        _ => return Err(DbfExtractionError::InvalidMapping("expected integer")),
    };
    let d = raw.strip_prefix('-').unwrap_or(raw);
    if d.is_empty() || !d.bytes().all(|b| b.is_ascii_digit()) || raw == "-0" || (d.len() > 1 && d.starts_with('0')) {
        return Err(DbfExtractionError::InvalidMapping("non-canonical integer"));
    }
    raw.parse::<T>().map_err(|_| DbfExtractionError::InvalidMapping("integer out of range"))
}

fn req_int<T: std::str::FromStr>(m: &[(String, Value)], k: &str) -> Result<T, DbfExtractionError> {
    let v = obj_get(m, k).ok_or(DbfExtractionError::InvalidMapping("missing integer field"))?;
    parse_canonical_int(v)
}

fn opt_int<T: std::str::FromStr>(m: &[(String, Value)], k: &str) -> Result<Option<T>, DbfExtractionError> {
    match obj_get(m, k) {
        None | Some(Value::Null) => Ok(None),
        Some(v) => parse_canonical_int(v).map(Some),
    }
}

fn opt_bool(m: &[(String, Value)], k: &str, default: bool) -> Result<bool, DbfExtractionError> {
    match obj_get(m, k) {
        None | Some(Value::Null) => Ok(default),
        Some(Value::Bool(b)) => Ok(*b),
        Some(_) => Err(DbfExtractionError::InvalidMapping("expected boolean field")),
    }
}

fn parse_dbf_key_value(v: &Value) -> Result<DbfKeyValue, DbfExtractionError> {
    match v {
        Value::Number(_) | Value::String(_) => parse_canonical_int::<i128>(v).map(DbfKeyValue::Integer),
        Value::Object(m) => {
            check_allowed_keys(m, &["exact_hex", "exact_ascii"])?;
            match (opt_str(m, "exact_hex")?, opt_str(m, "exact_ascii")?) {
                (Some(h), None) => decode_hex_vec(h)
                    .map(DbfKeyValue::ExactBytes)
                    .map_err(DbfExtractionError::InvalidMapping),
                (None, Some(a)) if !a.is_empty() && a.is_ascii() => {
                    Ok(DbfKeyValue::ExactBytes(a.as_bytes().to_vec()))
                }
                _ => Err(DbfExtractionError::InvalidMapping("exact key requires exact_hex or non-empty ASCII exact_ascii")),
            }
        }
        _ => Err(DbfExtractionError::InvalidMapping("invalid DBF selector key")),
    }
}

fn parse_dbf_form(raw: &str) -> Result<FilingForm, DbfExtractionError> {
    match raw {
        "2" | "Form2" | "FORM-2" | "form2" => Ok(FilingForm::Form2),
        "2A" | "Form2A" | "FORM-2A" | "form2a" => Ok(FilingForm::Form2A),
        "6" | "Form6" | "FORM-6" | "form6" => Ok(FilingForm::Form6),
        _ => Err(DbfExtractionError::InvalidMapping("supported annual FERC form (2|2A|6) required")),
    }
}

fn parse_sha256_32(hex: &str) -> Result<[u8; 32], DbfExtractionError> {
    Digest::parse_hex(hex.trim())
        .map(|d| *d.as_bytes())
        .map_err(|_| DbfExtractionError::InvalidMapping("expected 64-hex SHA-256"))
}

/// Decode and pin a `DbfScheduleMap` + extraction request coordinates from canonical JSON bytes.
pub fn parse_dbf_schedule_map(
    raw_json: &[u8],
    table_structure_sha256: [u8; 32],
) -> Result<ParsedDbfSchedule, DbfExtractionError> {
    let root = json::parse(raw_json)
        .map_err(|_| DbfExtractionError::InvalidMapping("invalid schedule_map JSON"))?;
    let Value::Object(m) = root else {
        return Err(DbfExtractionError::InvalidMapping("schedule_map must be a JSON object"));
    };
    check_allowed_keys(
        &m,
        &[
            "table",
            "respondent",
            "report_year",
            "first_report_year",
            "last_report_year",
            "structure_sha256",
            "expected_mapping_sha256",
            "respondent_field",
            "report_year_field",
            "row_field",
            "require_complete",
            "rules",
        ],
    )?;
    let table = req_str(&m, "table")?.to_owned();
    let respondent = req_int::<u32>(&m, "respondent")?;
    let report_year = req_int::<i32>(&m, "report_year")?;
    let first_report_year = opt_int::<i32>(&m, "first_report_year")?.unwrap_or(report_year);
    let last_report_year = opt_int::<i32>(&m, "last_report_year")?.unwrap_or(report_year);
    let structure_sha256 = match opt_str(&m, "structure_sha256")? {
        Some(h) => parse_sha256_32(h)?,
        None => table_structure_sha256,
    };
    let expected_mapping_sha256 = opt_str(&m, "expected_mapping_sha256")?
        .map(parse_sha256_32)
        .transpose()?;
    let respondent_field = req_str(&m, "respondent_field")?.to_owned();
    let report_year_field = req_str(&m, "report_year_field")?.to_owned();
    let row_field = req_str(&m, "row_field")?.to_owned();
    let require_complete = opt_bool(&m, "require_complete", false)?;
    let Some(Value::Array(raw_rules)) = obj_get(&m, "rules") else {
        return Err(DbfExtractionError::InvalidMapping("schedule_map requires rules array"));
    };
    let mut rules = Vec::with_capacity(raw_rules.len());
    for item in raw_rules {
        let Value::Object(rm) = item else {
            return Err(DbfExtractionError::InvalidMapping("each rule must be a JSON object"));
        };
        check_allowed_keys(
            rm,
            &[
                "id",
                "form",
                "page",
                "line",
                "column",
                "row",
                "selectors",
                "value_field",
                "period",
                "unit",
                "basis",
                "currency",
                "required",
                "collected",
            ],
        )?;
        let row_val = obj_get(rm, "row").ok_or(DbfExtractionError::InvalidMapping("rule requires row key"))?;
        let mut selectors = BTreeMap::new();
        if let Some(sv) = obj_get(rm, "selectors")
            && !matches!(sv, Value::Null)
        {
            let Value::Object(sm) = sv else {
                return Err(DbfExtractionError::InvalidMapping("rule selectors must be an object"));
            };
            for (sk, sval) in sm {
                selectors.insert(sk.clone(), parse_dbf_key_value(sval)?);
            }
        }
        let period = match opt_str(rm, "period")?.unwrap_or("current") {
            "current" => DbfColumnPeriod::CurrentYear,
            "prior" => DbfColumnPeriod::PriorYear,
            _ => return Err(DbfExtractionError::InvalidMapping("rule period must be current|prior")),
        };
        rules.push(DbfScheduleRule {
            id: req_str(rm, "id")?.to_owned(),
            address: ScheduleAddress {
                form: parse_dbf_form(req_str(rm, "form")?)?,
                page: req_str(rm, "page")?.to_owned(),
                line: req_str(rm, "line")?.to_owned(),
                column: req_str(rm, "column")?.to_owned(),
            },
            row: parse_dbf_key_value(row_val)?,
            selectors,
            value_field: req_str(rm, "value_field")?.to_owned(),
            period,
            unit: DbfUnitBinding {
                unit: req_str(rm, "unit")?.to_owned(),
                basis: opt_str(rm, "basis")?.map(str::to_owned),
                currency: opt_str(rm, "currency")?.map(str::to_owned),
            },
            required: opt_bool(rm, "required", true)?,
            collected: opt_bool(rm, "collected", true)?,
        });
    }
    let spec = DbfScheduleSpec {
        table,
        first_report_year,
        last_report_year,
        structure_sha256,
        respondent_field,
        report_year_field,
        row_field,
        rules,
    };
    let expected = match expected_mapping_sha256 {
        Some(pin) => pin,
        None => spec.sha256()?,
    };
    let map = DbfScheduleMap::from_pinned(spec, expected)?;
    Ok(ParsedDbfSchedule {
        map,
        respondent,
        report_year,
        require_complete,
    })
}

/// Source-owner metadata needed to construct a real `CerGasSnapshot` from raw CER CSV bytes.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CerIngestMeta {
    pub world: WorldId,
    pub principal: String,
    pub source_key: String,
    pub revision: u64,
    pub sequence: u64,
    pub publication_unix_secs: i64,
    pub retrieved_at_unix_secs: i64,
    pub expected_sha256: Option<String>,
    pub schema_headers: Option<Vec<String>>,
    pub terms_digest: Option<Digest>,
    pub witness_digest: Digest,
}

fn default_cer_terms_digest() -> Digest {
    hash(b"fpline.cer.open-canada-licence.v1")
}

fn default_cer_obs_policy() -> Digest {
    hash(b"fpline.cer.observation-policy.v1")
}

fn schema_evidence_source(headers: Option<&[String]>) -> Result<SourceSha256, CerError> {
    let mut buf = Vec::new();
    match headers {
        None => buf.extend_from_slice(b"fpline.cer.schema.published_gas_v1\0"),
        Some(hs) => {
            buf.extend_from_slice(b"fpline.cer.schema.custom\0");
            buf.extend_from_slice(&(hs.len() as u64).to_le_bytes());
            for h in hs {
                buf.extend_from_slice(&(h.len() as u64).to_le_bytes());
                buf.extend_from_slice(h.as_bytes());
            }
        }
    }
    Ok(SourceSha256::parse_hex(&hex_bytes_32(&sha256_bytes(&buf)))?)
}

/// Parse raw CER gas CSV bytes into an immutable `CerGasSnapshot` using the real
/// `fpline_harvest::cer::CerGasSnapshot::parse` engine.
pub fn parse_cer_csv_snapshot(
    raw_csv: &[u8],
    meta: &CerIngestMeta,
) -> Result<CerGasSnapshot, CerError> {
    let declared_sha_hex = match meta.expected_sha256.as_deref() {
        Some(h) => h.trim().to_owned(),
        None => hex_bytes_32(&sha256_bytes(raw_csv)),
    };
    let source_sha256 = SourceSha256::parse_hex(&declared_sha_hex)?;
    let schema_source = schema_evidence_source(meta.schema_headers.as_deref())?;
    let terms = match meta.terms_digest {
        Some(d) if d.as_bytes() == &[0u8; 32] => return Err(CerError::InvalidCapture),
        Some(d) => d,
        None => default_cer_terms_digest(),
    };
    let schema = match meta.schema_headers.as_ref() {
        None => CerGasSchema::published_gas_v1(schema_source)?,
        Some(headers) => {
            CerGasSchema::new(ScopeId::parse("cer.gas.headers.custom")?, schema_source, headers.clone())?
        }
    };
    let scope = FilingDecisionScope {
        world: meta.world.clone(),
        context: ScopeId::parse("cell.fil")?,
        principal: ScopeId::parse(&meta.principal)?,
        observation_policy: default_cer_obs_policy(),
    };
    let rights = RightsManifest::new([
        SourceRights {
            source: Digest::from_bytes(*source_sha256.as_bytes()),
            terms,
        },
        SourceRights {
            source: Digest::from_bytes(*schema_source.as_bytes()),
            terms,
        },
    ])?;
    let retrieved_at = Instant::from_unix_seconds(meta.retrieved_at_unix_secs);
    let publication = AvailabilityTime::at(Instant::from_unix_seconds(meta.publication_unix_secs));
    let admission = FilingAdmission {
        sequence: meta.sequence,
        ordinal: 0,
        available_to_decider: AvailabilityTime::at(retrieved_at),
        witness: meta.witness_digest,
        restrictions: SourceRestrictions {
            label: Label::public(),
            rights,
        },
    };
    let capture = CerCapture {
        source_key: meta.source_key.clone(),
        source_sha256,
        revision: meta.revision,
        revision_source: source_sha256,
        publication,
        publication_source: source_sha256,
        retrieved_at,
        scope,
        admission,
    };
    CerGasSnapshot::parse(raw_csv, schema, capture)
}

/// Request parameters for evaluating CER daily coverage, optional heat-factor checks,
/// optional vintage diff, and optional 3-year `project_cer_series` boundary handoff.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CerBoundaryScreenReq {
    pub key: CerSeriesKey,
    pub start: CivilDate,
    pub end_exclusive: CivilDate,
    pub required: BTreeSet<CerCoverageQuantity>,
    pub last_complete_year: Option<i32>,
    pub reporting_utc_offset_seconds: i32,
    pub fixed_heat_gj_per_1000m3: Option<Rational>,
    pub compare_revision: Option<u64>,
}

/// Structured summary produced by running the real `CerGasHistory` & `project_cer_series` engines.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CerBoundaryScreenReport {
    pub source_key: String,
    pub schema_digest: Digest,
    pub current_revision: u64,
    pub current_source_sha256: String,
    pub current_snapshot_digest: Digest,
    pub last_complete_revision: Option<u64>,
    pub is_complete: bool,
    pub complete_days: usize,
    pub total_days: usize,
    pub missing_windows: Vec<CerCoverageGap>,
    pub coverage_digest: Digest,
    pub parser_digest: Digest,
    pub selection_digest: Digest,
    pub selected_row_count: usize,
    pub withdrawn_date_count: usize,
    pub last_available_date: Option<CivilDate>,
    pub boundary_day_count: Option<usize>,
    pub boundary_energy_gj_total: Option<Rational>,
    pub heat_within_tolerance: Option<usize>,
    pub heat_outside_tolerance: Option<usize>,
    pub heat_missing: Option<usize>,
    pub vintage_diff_changed_days: Option<usize>,
    pub vintage_diff_lineage_changed: Option<bool>,
    pub vintage_diff_has_ambiguity: Option<bool>,
}

#[derive(Debug)]
pub enum CerScreenError {
    Cer(CerError),
    Boundary(CerBoundaryError),
    Claim(ClaimError),
    Invalid(String),
    Redacted(Digest),
    NotFound,
}

impl CerScreenError {
    #[must_use]
    pub const fn refusal_code(&self) -> u16 {
        match self {
            Self::Cer(e) => match e.refusal_code() {
                Some(c) => c,
                None => 201,
            },
            Self::Boundary(e) => match e.refusal_code() {
                Some(c) => c,
                None => 201,
            },
            Self::Claim(ClaimError::Refused(r)) => r.code.number(),
            Self::Claim(_) | Self::Invalid(_) | Self::NotFound => 201,
            Self::Redacted(_) => 301,
        }
    }
}

impl fmt::Display for CerScreenError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Cer(e) => write!(f, "{e}"),
            Self::Boundary(e) => write!(f, "{e}"),
            Self::Claim(e) => write!(f, "{e}"),
            Self::Invalid(m) => f.write_str(m),
            Self::Redacted(d) => write!(f, "redacted by disclosure policy ({d})"),
            Self::NotFound => f.write_str("CER series not found or not disclosed at this cut"),
        }
    }
}

impl std::error::Error for CerScreenError {}
impl From<CerError> for CerScreenError { fn from(e: CerError) -> Self { Self::Cer(e) } }
impl From<CerBoundaryError> for CerScreenError { fn from(e: CerBoundaryError) -> Self { Self::Boundary(e) } }
impl From<ClaimError> for CerScreenError { fn from(e: ClaimError) -> Self { Self::Claim(e) } }

fn build_internal_cer_view_policy(
    world: &WorldId,
    principal: &str,
    cut: &QueryCut,
    snapshots: &[CerGasSnapshot],
) -> Result<(DisclosurePolicy, DisclosureUse), CerScreenError> {
    let p_scope = ScopeId::parse(principal).map_err(|e| CerScreenError::Invalid(e.to_string()))?;
    let purpose = ScopeId::parse("analysis").map_err(|e| CerScreenError::Invalid(e.to_string()))?;
    let venue_scope = ScopeId::parse("ratebase.screen").map_err(|e| CerScreenError::Invalid(e.to_string()))?;
    let venue = DisclosureVenue::Internal(venue_scope);
    let field = ScopeId::parse(CER_GAS_SERIES_FIELD).map_err(|e| CerScreenError::Invalid(e.to_string()))?;
    let cut_sec = cut.at().unix_seconds();
    let v_start = cut_sec.min(0);
    let v_end = cut_sec.saturating_add(1).max(4_102_444_800);
    let validity = TimeInterval::new(
        Instant::from_unix_seconds(v_start),
        Instant::from_unix_seconds(v_end),
    )
    .map_err(|e| CerScreenError::Invalid(e.to_string()))?;
    let mut rights_grants = Vec::new();
    let mut use_sources = BTreeMap::new();
    let mut seen = BTreeSet::new();
    for (idx, snap) in snapshots.iter().enumerate() {
        for sr in snap.capture().admission.restrictions.rights.sources() {
            if !seen.insert(*sr) {
                continue;
            }
            let gid = ScopeId::parse(&format!("cer.grant.{idx}.{}", seen.len()))
                .map_err(|e| CerScreenError::Invalid(e.to_string()))?;
            rights_grants.push(RightsGrant {
                id: gid,
                source: *sr,
                world: world.clone(),
                recipients: BTreeSet::from([Recipient::Principal(p_scope.clone())]),
                purposes: BTreeSet::from([purpose.clone()]),
                venues: BTreeSet::from([venue.clone()]),
                forms: BTreeSet::from([DisclosureForm::TypedValue, DisclosureForm::FreeText]),
                fields: BTreeSet::from([field.clone()]),
                byte_objects: BTreeSet::new(),
                reconstruction_inputs: BTreeSet::new(),
                required_conditions: BTreeSet::new(),
                validity,
            });
            use_sources.insert(
                *sr,
                SourceUse {
                    fields: BTreeSet::from([field.clone()]),
                    byte_objects: BTreeSet::new(),
                    reconstruction_inputs: BTreeSet::new(),
                    conditions: BTreeMap::new(),
                },
            );
        }
    }
    let entitlement = EntitlementGrant {
        id: ScopeId::parse("cer.entitlement.internal").map_err(|e| CerScreenError::Invalid(e.to_string()))?,
        principal: p_scope,
        world: world.clone(),
        compartments: Label::public(),
        purposes: BTreeSet::from([purpose]),
        access: EntitlementAccess::Content,
        validity,
    };
    let policy = DisclosurePolicy::new(1, vec![(world.clone(), Label::public())], vec![entitlement], rights_grants)?;
    let usage = DisclosureUse {
        venue,
        form: DisclosureForm::TypedValue,
        sources: use_sources,
    };
    Ok((policy, usage))
}

fn unwrap_projected<T, E: Into<CerScreenError>>(p: Projected<Result<T, E>>) -> Result<T, CerScreenError> {
    match p {
        Projected::Visible(Ok(v)) => Ok(v),
        Projected::Visible(Err(e)) => Err(e.into()),
        Projected::Redacted { digest, .. } => Err(CerScreenError::Redacted(digest)),
        Projected::NotFound => Err(CerScreenError::NotFound),
    }
}

fn snapshot_eligible_at_cut(snap: &CerGasSnapshot, cut: &QueryCut) -> bool {
    let cap = snap.capture();
    cap.admission.sequence <= cut.sequence()
        && cap.admission.available_to_decider.available_by(cut.at())
        && cap.publication.available_by(cut.at())
        && cap.retrieved_at <= cut.at()
}

/// Evaluate live CER coverage, series selection, optional `project_cer_series` 3-year handoff,
/// optional heat-factor check, and optional vintage diff over persisted `CerGasSnapshot`s.
pub fn evaluate_cer_boundary_screen(
    snapshots: Vec<CerGasSnapshot>,
    world: &WorldId,
    principal: &str,
    cut: &QueryCut,
    req: &CerBoundaryScreenReq,
) -> Result<CerBoundaryScreenReport, CerScreenError> {
    if snapshots.is_empty() {
        return Err(CerScreenError::NotFound);
    }
    let (policy, usage) = build_internal_cer_view_policy(world, principal, cut, &snapshots)?;
    let p_scope = ScopeId::parse(principal).map_err(|e| CerScreenError::Invalid(e.to_string()))?;
    let purpose = ScopeId::parse("analysis").map_err(|e| CerScreenError::Invalid(e.to_string()))?;
    let viewer = ViewerContext::from_resolved(world.clone(), Recipient::Principal(p_scope), purpose, cut.at());
    let view_ctx = ViewContext {
        viewer: &viewer,
        policy: &policy,
        usage: &usage,
    };
    let mut eligible_by_digest: BTreeMap<Digest, CerGasSnapshot> = BTreeMap::new();
    for s in &snapshots {
        if snapshot_eligible_at_cut(s, cut) {
            eligible_by_digest.insert(s.fingerprint(), s.clone());
        }
    }
    let compare_meta = if let Some(before_rev) = req.compare_revision {
        let mut shas: BTreeSet<SourceSha256> = BTreeSet::new();
        for s in eligible_by_digest.values() {
            if s.capture().revision == before_rev {
                shas.insert(s.capture().source_sha256);
            }
        }
        match shas.len() {
            0 => None,
            1 => Some((before_rev, *shas.iter().next().expect("single sha"))),
            _ => return Err(CerError::Conflicted.into()),
        }
    } else {
        None
    };

    let history = CerGasHistory::new(snapshots)?;
    let selected = unwrap_projected(history.project_series(&req.key, cut, &Label::public(), &view_ctx)?)?;
    let schema_digest = selected.schema().fingerprint();
    let cov_req = CerCoverageRequest {
        key: req.key.clone(),
        start: req.start,
        end_exclusive: req.end_exclusive,
        required: req.required.clone(),
        schema: schema_digest,
        read: CerCoverageRead::LatestAtCut,
    };
    let cov = unwrap_projected(history.project_coverage(&cov_req, cut, &Label::public(), &view_ctx)?)?;
    let last_available_date = selected.last_available()?.map(|la| la.row.date);

    let (boundary_day_count, boundary_energy_gj_total) = if let Some(lcy) = req.last_complete_year {
        let src = selected.capture().source_sha256;
        let hb = match req.fixed_heat_gj_per_1000m3 {
            Some(r) => BoundaryHeatBasis::Fixed {
                gigajoules_per_thousand_cubic_metres: r,
                source: src,
            },
            None => BoundaryHeatBasis::Daily { source: src },
        };
        let bseries: BoundarySeries = unwrap_projected(project_cer_series(
            &selected,
            lcy,
            req.reporting_utc_offset_seconds,
            hb,
            &Label::public(),
            &view_ctx,
        )?)?;
        let mut total = Rational::from_integer(0);
        for d in &bseries.days {
            if let Some(gj) = d.energy_gj {
                total = total
                    .checked_add(gj)
                    .map_err(|_| CerScreenError::Invalid("energy GJ sum overflow".into()))?;
            }
        }
        (Some(bseries.days.len()), Some(total))
    } else {
        (None, None)
    };

    let (heat_within_tolerance, heat_outside_tolerance, heat_missing) =
        if let Some(fixed_r) = req.fixed_heat_gj_per_1000m3 {
            let cur_snap = eligible_by_digest
                .get(&cov.current().snapshot)
                .ok_or(CerScreenError::NotFound)?;
            let hc = cur_snap.check_heat(
                &req.key,
                CerHeatBasis::Fixed {
                    gj_per_thousand_m3: fixed_r,
                    source: cur_snap.capture().source_sha256,
                },
                &[],
            )?;
            let (mut ok, mut bad, mut miss) = (0usize, 0usize, 0usize);
            for (_, _, disp) in &hc.rows {
                match disp {
                    CerHeatDisposition::FixedComparison { within_point_zero_one: true, .. } => ok += 1,
                    CerHeatDisposition::FixedComparison { within_point_zero_one: false, .. } => bad += 1,
                    CerHeatDisposition::MissingObservation => miss += 1,
                    CerHeatDisposition::ListedException { .. } | CerHeatDisposition::Daily { .. } => {}
                }
            }
            (Some(ok), Some(bad), Some(miss))
        } else {
            (None, None, None)
        };

    let (vintage_diff_changed_days, vintage_diff_lineage_changed, vintage_diff_has_ambiguity) =
        if let Some(before_rev) = req.compare_revision {
            let Some((rev, before_sha)) = compare_meta else {
                return Err(CerScreenError::Invalid(format!(
                    "compare_revision {before_rev} not found or ineligible at this cut"
                )));
            };
            let diff_req = CerVintageDiffRequest {
                key: req.key.clone(),
                start: req.start,
                end_exclusive: req.end_exclusive,
                required: req.required.clone(),
                schema: schema_digest,
                before: CerVintageEndpoint {
                    revision: rev,
                    source_sha256: before_sha,
                    cut: cut.clone(),
                },
                after: CerVintageEndpoint {
                    revision: cov.current().revision,
                    source_sha256: cov.current().source_sha256,
                    cut: cut.clone(),
                },
            };
            let dv = unwrap_projected(history.project_vintage_diff(&diff_req, &Label::public(), &view_ctx)?)?;
            let changed = dv
                .days()
                .iter()
                .filter(|d| d.changes.iter().any(|c| *c != CerVintageChange::ProvenanceChanged))
                .count();
            (Some(changed), Some(dv.lineage_changed()), Some(dv.has_ambiguity()))
        } else {
            (None, None, None)
        };

    Ok(CerBoundaryScreenReport {
        source_key: cov.source_key().to_owned(),
        schema_digest,
        current_revision: cov.current().revision,
        current_source_sha256: cov.current().source_sha256.to_hex(),
        current_snapshot_digest: cov.current().snapshot,
        last_complete_revision: cov.last_complete().map(|w| w.revision),
        is_complete: cov.is_complete(),
        complete_days: cov.complete_count(),
        total_days: cov.days().len(),
        missing_windows: cov.missing_windows().to_vec(),
        coverage_digest: cov.fingerprint(),
        parser_digest: cov.parser_fingerprint(),
        selection_digest: selected.fingerprint(),
        selected_row_count: selected.rows().len(),
        withdrawn_date_count: selected.withdrawn_dates().len(),
        last_available_date,
        boundary_day_count,
        boundary_energy_gj_total,
        heat_within_tolerance,
        heat_outside_tolerance,
        heat_missing,
        vintage_diff_changed_days,
        vintage_diff_lineage_changed,
        vintage_diff_has_ambiguity,
    })
}

/// Source-owner metadata for parsing a real FERC eCollection RSS 2.0 snapshot (`BD-052`).
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct EcollectionIngestMeta {
    pub world: WorldId,
    pub principal: String,
    pub feed_scope: FeedScope,
    pub sequence: u64,
    pub retrieved_at_unix_secs: i64,
    pub expected_sha256: Option<String>,
    pub terms_digest: Option<Digest>,
    pub witness_digest: Digest,
}

fn default_ecollection_terms_digest() -> Digest {
    hash(b"fpline.ferc.ecollection-rss-public.v1")
}

fn default_ecollection_obs_policy() -> Digest {
    hash(b"fpline.ferc.ecollection-observation-policy.v1")
}

/// Parse a canonical form filter string into `FeedForm`.
pub fn parse_feed_form(raw: &str) -> Result<FeedForm, String> {
    match raw.trim().to_ascii_lowercase().as_str() {
        "form1" | "form-1" | "1" => Ok(FeedForm::Form1),
        "form1f" | "form-1f" | "1f" => Ok(FeedForm::Form1F),
        "form2" | "form-2" | "2" => Ok(FeedForm::Form2),
        "form2a" | "form-2a" | "2a" => Ok(FeedForm::Form2A),
        "form3qgas" | "form-3q-gas" | "3q-gas" | "3qgas" => Ok(FeedForm::Form3QGas),
        "form3qelectric" | "form-3q-electric" | "3q-electric" | "3qelectric" => Ok(FeedForm::Form3QElectric),
        "form6" | "form-6" | "6" => Ok(FeedForm::Form6),
        "form6q" | "form-6q" | "6q" => Ok(FeedForm::Form6Q),
        "form60" | "form-60" | "60" => Ok(FeedForm::Form60),
        "form714" | "form-714" | "714" => Ok(FeedForm::Form714),
        other => Err(format!("unknown eCollection form `{other}`")),
    }
}

/// Canonical string label for a `FeedForm`.
#[must_use]
pub const fn feed_form_label(form: FeedForm) -> &'static str {
    match form {
        FeedForm::Form1 => "FORM-1",
        FeedForm::Form1F => "FORM-1F",
        FeedForm::Form2 => "FORM-2",
        FeedForm::Form2A => "FORM-2A",
        FeedForm::Form3QGas => "FORM-3Q-GAS",
        FeedForm::Form3QElectric => "FORM-3Q-ELECTRIC",
        FeedForm::Form6 => "FORM-6",
        FeedForm::Form6Q => "FORM-6Q",
        FeedForm::Form60 => "FORM-60",
        FeedForm::Form714 => "FORM-714",
    }
}

/// Parse raw FERC eCollection RSS 2.0 XML bytes via the real `fpline_harvest::ecollection::FeedSnapshot::parse`.
pub fn parse_ecollection_rss_snapshot(
    raw_xml: &[u8],
    meta: &EcollectionIngestMeta,
) -> Result<FeedSnapshot, FeedError> {
    let declared_sha_hex = match meta.expected_sha256.as_deref() {
        Some(h) => h.trim().to_owned(),
        None => hex_bytes_32(&sha256_bytes(raw_xml)),
    };
    let source_sha256 = SourceSha256::parse_hex(&declared_sha_hex)?;
    let terms = match meta.terms_digest {
        Some(d) if d.as_bytes() == &[0u8; 32] => return Err(FeedError::InvalidCapture),
        Some(d) => d,
        None => default_ecollection_terms_digest(),
    };
    let decision = FilingDecisionScope {
        world: meta.world.clone(),
        context: ScopeId::parse("cell.fil")?,
        principal: ScopeId::parse(&meta.principal)?,
        observation_policy: default_ecollection_obs_policy(),
    };
    let rights = RightsManifest::new([SourceRights {
        source: Digest::from_bytes(*source_sha256.as_bytes()),
        terms,
    }])?;
    let retrieved_at = Instant::from_unix_seconds(meta.retrieved_at_unix_secs);
    let admission = FilingAdmission {
        sequence: meta.sequence,
        ordinal: 0,
        available_to_decider: AvailabilityTime::at(retrieved_at),
        witness: meta.witness_digest,
        restrictions: SourceRestrictions {
            label: Label::public(),
            rights,
        },
    };
    let capture = FeedCapture {
        source_sha256,
        retrieved_at,
        feed_scope: meta.feed_scope,
        decision,
        admission,
    };
    FeedSnapshot::parse(raw_xml, capture)
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct EcollectionFeedScreenReq {
    pub form_filter: Option<FeedForm>,
    pub cid_filter: Option<String>,
    pub year_filter: Option<i32>,
    pub only_eligible_downloads: bool,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct EcollectionDocument {
    pub kind: &'static str,
    pub name: String,
    pub url: String,
    /// Half-open byte range in the submission's source_sha256, before XML decoding.
    pub byte_start: usize,
    pub byte_end: usize,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct EcollectionSubmissionSummary {
    pub filing_id: String,
    pub source_class: FeedSourceClass,
    pub first_seen_unix_secs: i64,
    pub last_seen_unix_secs: i64,
    pub published_unix_secs: i64,
    pub updated_unix_secs: i64,
    /// The source of the exact row and file locators. Subsequent captures can
    /// confirm the same evidence with different byte offsets.
    pub source_sha256: String,
    pub source_witness: Digest,
    pub source_sequence: u64,
    pub source_retrieved_at_unix_secs: i64,
    pub source_record: u64,
    pub documents: Vec<EcollectionDocument>,
    pub cid: String,
    pub form: &'static str,
    pub year: i32,
    pub period: String,
    pub status: String,
    pub evidence_count: usize,
    pub eligible_download_count: usize,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct EcollectionFeedReport {
    pub snapshot_count: usize,
    pub total_submission_count: usize,
    pub submissions: Vec<EcollectionSubmissionSummary>,
    /// Whole-inventory counts before applying the reader's filters.
    pub form_counts: BTreeMap<&'static str, usize>,
    pub conflicting_submission_ids: Vec<String>,
    /// The first 32 gaps of each kind in capture order. Counts cover the full cut.
    pub coverage_gaps: Vec<FeedCoverageGap>,
    pub parse_gaps: Vec<(FeedSnapshotCut, FeedGap)>,
    pub transition_count: usize,
    pub continuous_transition_count: usize,
    pub coverage_gap_count: usize,
    pub parse_gap_count: usize,
    pub inventory_digest: Digest,
    pub fingerprint: Digest,
    pub parser_digest: Digest,
    pub history_digest: Digest,
}

#[derive(Debug)]
pub enum EcollectionScreenError {
    History(FeedHistoryError),
    Claim(ClaimError),
    Invalid(String),
    Redacted(Digest),
    NotFound,
}

impl EcollectionScreenError {
    #[must_use]
    pub const fn refusal_code(&self) -> u16 {
        match self {
            Self::History(e) => match e.refusal_code() {
                Some(c) => c,
                None => 201,
            },
            Self::Claim(ClaimError::Refused(r)) => r.code.number(),
            Self::Claim(_) | Self::Invalid(_) | Self::NotFound => 201,
            Self::Redacted(_) => 301,
        }
    }
}

impl fmt::Display for EcollectionScreenError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::History(e) => write!(f, "{e}"),
            Self::Claim(e) => write!(f, "{e}"),
            Self::Invalid(m) => f.write_str(m),
            Self::Redacted(d) => write!(f, "redacted by disclosure policy ({d})"),
            Self::NotFound => f.write_str("eCollection feed inventory not found or not disclosed at this cut"),
        }
    }
}
impl std::error::Error for EcollectionScreenError {}
impl From<FeedHistoryError> for EcollectionScreenError { fn from(e: FeedHistoryError) -> Self { Self::History(e) } }
impl From<ClaimError> for EcollectionScreenError { fn from(e: ClaimError) -> Self { Self::Claim(e) } }

/// Evaluate persisted FERC eCollection RSS snapshots via the real `FeedHistory::new` & `FeedHistory::project`.
pub fn evaluate_ecollection_feed_screen(
    mut snapshots: Vec<FeedSnapshot>,
    world: &WorldId,
    principal: &str,
    cut: &QueryCut,
    req: &EcollectionFeedScreenReq,
) -> Result<EcollectionFeedReport, EcollectionScreenError> {
    snapshots.retain(|s| {
        let c = s.capture();
        c.admission.sequence <= cut.sequence()
            && c.retrieved_at <= cut.at()
            && c.admission.available_to_decider.available_by(cut.at())
    });
    if snapshots.is_empty() {
        return Err(EcollectionScreenError::NotFound);
    }
    let snapshot_count = snapshots.len();
    let p_scope = ScopeId::parse(principal).map_err(|e| EcollectionScreenError::Invalid(e.to_string()))?;
    let purpose = ScopeId::parse("analysis").map_err(|e| EcollectionScreenError::Invalid(e.to_string()))?;
    let venue = DisclosureVenue::Internal(ScopeId::parse("ratebase.screen").map_err(|e| EcollectionScreenError::Invalid(e.to_string()))?);
    let field = ScopeId::parse(ECOLLECTION_INVENTORY_FIELD).map_err(|e| EcollectionScreenError::Invalid(e.to_string()))?;
    let cut_sec = cut.at().unix_seconds();
    let validity = TimeInterval::new(
        Instant::from_unix_seconds(cut_sec.min(0)),
        Instant::from_unix_seconds(cut_sec.saturating_add(1).max(4_102_444_800)),
    )
    .map_err(|e| EcollectionScreenError::Invalid(e.to_string()))?;
    let mut rights_grants = Vec::new();
    let mut use_sources = BTreeMap::new();
    let mut seen = BTreeSet::new();
    for (idx, snap) in snapshots.iter().enumerate() {
        for sr in snap.capture().admission.restrictions.rights.sources() {
            if !seen.insert(*sr) {
                continue;
            }
            rights_grants.push(RightsGrant {
                id: ScopeId::parse(&format!("ecol.grant.{idx}.{}", seen.len()))
                    .map_err(|e| EcollectionScreenError::Invalid(e.to_string()))?,
                source: *sr,
                world: world.clone(),
                recipients: BTreeSet::from([Recipient::Principal(p_scope.clone())]),
                purposes: BTreeSet::from([purpose.clone()]),
                venues: BTreeSet::from([venue.clone()]),
                forms: BTreeSet::from([DisclosureForm::TypedValue, DisclosureForm::FreeText]),
                fields: BTreeSet::from([field.clone()]),
                byte_objects: BTreeSet::new(),
                reconstruction_inputs: BTreeSet::new(),
                required_conditions: BTreeSet::new(),
                validity,
            });
            use_sources.insert(
                *sr,
                SourceUse {
                    fields: BTreeSet::from([field.clone()]),
                    byte_objects: BTreeSet::new(),
                    reconstruction_inputs: BTreeSet::new(),
                    conditions: BTreeMap::new(),
                },
            );
        }
    }
    let entitlement = EntitlementGrant {
        id: ScopeId::parse("ecol.entitlement.internal").map_err(|e| EcollectionScreenError::Invalid(e.to_string()))?,
        principal: p_scope.clone(),
        world: world.clone(),
        compartments: Label::public(),
        purposes: BTreeSet::from([purpose.clone()]),
        access: EntitlementAccess::Content,
        validity,
    };
    let policy = DisclosurePolicy::new(1, vec![(world.clone(), Label::public())], vec![entitlement], rights_grants)?;
    let usage = DisclosureUse {
        venue,
        form: DisclosureForm::TypedValue,
        sources: use_sources,
    };
    let viewer = ViewerContext::from_resolved(world.clone(), Recipient::Principal(p_scope), purpose, cut.at());
    let vctx = ViewContext { viewer: &viewer, policy: &policy, usage: &usage };
    let history = FeedHistory::new(snapshots)?;
    let inv = match history.project(cut, &Label::public(), &vctx)? {
        Projected::Visible(Ok(v)) => v,
        Projected::Visible(Err(e)) => return Err(EcollectionScreenError::History(e)),
        Projected::Redacted { digest, .. } => return Err(EcollectionScreenError::Redacted(digest)),
        Projected::NotFound => return Err(EcollectionScreenError::NotFound),
    };
    let total_submission_count = inv.submissions().len();
    let mut submissions = Vec::new();
    let mut conflicting_submission_ids = Vec::new();
    let mut form_counts = BTreeMap::new();
    for sub in inv.submissions() {
        // Evidence is grouped by semantic digest. Only its capture list is
        // chronological. A -> B -> A must select A again, even on a replay.
        let observations = sub.evidence().iter().filter_map(|e| {
            let c = e.captures().last()?;
            Some((c.retrieved_at, e))
        });
        let Some((latest, latest_ev)) = observations.clone().max_by_key(|(k, _)| *k) else {
            return Err(EcollectionScreenError::History(FeedHistoryError::InvalidInput));
        };
        // Ledger order cannot resolve different publisher evidence captured
        // at the same instant (FeedCoverageGapReason::AmbiguousCaptureOrder).
        if observations.filter(|(k, _)| *k == latest).count() > 1 {
            conflicting_submission_ids.push(sub.filing_id().to_owned());
            continue;
        }
        let item = latest_ev.item();
        *form_counts.entry(feed_form_label(item.form)).or_default() += 1;
        if req.form_filter.is_some_and(|f| item.form != f) { continue; }
        if req.cid_filter.as_deref().is_some_and(|c| item.cid != c) { continue; }
        if req.year_filter.is_some_and(|y| item.year != y) { continue; }
        let documents: Vec<_> = item.eligible_files().filter_map(|file| {
            let kind = match file.kind {
                FeedFileKind::XbrlInstance => "XBRL_INSTANCE_FILE",
                FeedFileKind::HtmlRendering => "HTML_RENDERING",
                FeedFileKind::Other(_) => return None,
            };
            Some(EcollectionDocument {
                kind,
                name: file.name.clone(),
                url: file.url.clone(),
                byte_start: file.locator.bytes.start,
                byte_end: file.locator.bytes.end,
            })
        }).collect();
        if req.only_eligible_downloads && documents.is_empty() { continue; }
        let source = latest_ev.item_capture();
        let period = match item.period {
            FeedPeriod::Annual => "Annual".to_owned(),
            FeedPeriod::Quarter(q) => format!("Q{q}"),
        };
        submissions.push(EcollectionSubmissionSummary {
            filing_id: sub.filing_id().to_owned(),
            source_class: item.source_class,
            first_seen_unix_secs: sub.first_seen().unix_seconds(),
            last_seen_unix_secs: latest.unix_seconds(),
            published_unix_secs: item.publication.instant.unix_seconds(),
            updated_unix_secs: item.updated.instant.unix_seconds(),
            source_sha256: source.source_sha256.to_hex(),
            source_witness: source.admission_witness,
            source_sequence: source.admission_sequence,
            source_retrieved_at_unix_secs: source.retrieved_at.unix_seconds(),
            source_record: item.locator.record,
            cid: item.cid.clone(),
            form: feed_form_label(item.form),
            year: item.year,
            period,
            status: item.status.clone(),
            evidence_count: sub.evidence().len(),
            eligible_download_count: documents.len(),
            documents,
        });
    }
    let continuous_transition_count = inv.transitions().iter().filter(|t| t.continuous()).count();
    Ok(EcollectionFeedReport {
        snapshot_count,
        total_submission_count,
        submissions,
        form_counts,
        conflicting_submission_ids,
        coverage_gaps: inv.gaps().iter().take(32).cloned().collect(),
        parse_gaps: inv.parse_gaps().iter().take(32).cloned().collect(),
        transition_count: inv.transitions().len(),
        continuous_transition_count,
        coverage_gap_count: inv.gaps().len(),
        parse_gap_count: inv.parse_gaps().len(),
        inventory_digest: inv.inventory_digest(),
        fingerprint: inv.fingerprint(),
        parser_digest: parser_fingerprint(),
        history_digest: history_fingerprint(),
    })
}

/// Decoded `etariff_xml` record ready for `CELL-FIL` projection and delta creation.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct DecodedEtariffRecord {
    pub tariff_id: String,
    pub pipeline_id: String,
    pub section_id: String,
    pub title: String,
    pub body: String,
}

/// Decoded `etariff_xml` document summary + normalized records.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct DecodedEtariffDoc {
    pub source_sha256: [u8; 32],
    pub tariff_count: usize,
    pub record_count: usize,
    pub records: Vec<DecodedEtariffRecord>,
}

/// Verify SHA-256 and decode `etariff_xml` into deterministic tariff text records.
pub fn decode_etariff_ingest(
    raw_xml: &[u8],
    default_pipeline_id: &str,
    expected_sha256: [u8; 32],
    cas_prefix: &str,
) -> Result<DecodedEtariffDoc, String> {
    if fpline_xbrl::sha256::sha256_bytes(raw_xml) != expected_sha256 {
        return Err("etariff_xml source SHA-256 does not match expected_sha256.".into());
    }
    let doc = crate::etariff::decode_etariff_with_limits(raw_xml, crate::etariff::EtariffLimits::default())
        .map_err(|e| format!("fpline-filing eTariff decode failed: {e}"))?;
    let mut records = Vec::new();
    for (ti, t) in doc.tariffs().iter().enumerate() {
        let pipe = t
            .field("company_id")
            .and_then(|f| f.value())
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or(default_pipeline_id)
            .to_owned();
        let t_num = t
            .field("tariff_id")
            .and_then(|f| f.value())
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or("0");
        for (ri, r) in t.records().iter().enumerate() {
            let rec_id = r
                .field("record_id")
                .and_then(|f| f.value())
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .unwrap_or("0");
            let tariff_id = format!("etrf-{cas_prefix}-{t_num}-{rec_id}-{ti}-{ri}");
            let ne = |k: &str| {
                r.field(k)
                    .and_then(|f| f.value())
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
            };
            let section_id = ne("record_content_desc")
                .or_else(|| ne("record_title"))
                .unwrap_or(rec_id)
                .to_owned();
            let title = ne("record_title").unwrap_or("").to_owned();
            let body = ne("record_plain_text")
                .or_else(|| {
                    r.payload()
                        .filter(|p| p.kind() == crate::etariff::EtariffPayloadKind::Opaque)
                        .and_then(|p| std::str::from_utf8(p.bytes()).ok())
                        .map(str::trim)
                        .filter(|s| !s.is_empty())
                })
                .unwrap_or("")
                .to_owned();
            let title = if title.is_empty() && body.is_empty() {
                format!("eTariff {t_num}/{rec_id}")
            } else {
                title
            };
            records.push(DecodedEtariffRecord {
                tariff_id,
                pipeline_id: pipe.clone(),
                section_id,
                title,
                body,
            });
        }
    }
    Ok(DecodedEtariffDoc {
        source_sha256: doc.source_sha256(),
        tariff_count: doc.tariffs().len(),
        record_count: doc.record_count(),
        records,
    })
}

/// Error from parsing & running JSON-supplied XBRL taxonomy + extraction request.
#[derive(Debug)]
pub struct XbrlIngestError {
    pub code: Option<u16>,
    pub title: &'static str,
    pub message: String,
    pub is_usage: bool,
}

/// Parsed + extracted XBRL batch together with canonical form metadata.
pub struct DecodedXbrlIngest<'a> {
    pub cmap: crate::mapping::ConceptMap,
    pub batch: crate::extract::ExtractionBatch<'a>,
    pub entity_identifier: String,
    pub form_kind: &'static str,
    pub report_year: u32,
}

/// Parse JSON-encoded `taxonomy_package` and `request` objects, load `ConceptMap` & `TaxonomySet`,
/// and run `extract_xbrl_with_limits` (plus optional `require_complete`).
#[allow(clippy::too_many_arguments)]
pub fn decode_xbrl_ingest_json<'a>(
    raw_xbrl: &'a str,
    cmap_toml: &str,
    exp_sha: [u8; 32],
    cmap_sha: [u8; 32],
    tax_json: &[u8],
    req_json: &[u8],
    require_complete: bool,
) -> Result<DecodedXbrlIngest<'a>, XbrlIngestError> {
    use fpline_xbrl::taxonomy::{
        PinnedResource, PinnedTaxonomyPackage, TaxonomyLimits, TaxonomySet, package_manifest_sha256,
    };
    use fpline_xbrl::xbrl::{PeriodDate, PeriodDateKind, XbrlPeriod};
    fn usage(title: &'static str, msg: impl Into<String>) -> XbrlIngestError {
        XbrlIngestError {
            code: Some(201),
            title,
            message: msg.into(),
            is_usage: true,
        }
    }
    let cmap = crate::mapping::ConceptMap::load(cmap_toml, cmap_sha).map_err(|e| XbrlIngestError {
        code: Some(e.refusal_code()),
        title: "InvalidConceptMap",
        message: e.to_string(),
        is_usage: false,
    })?;
    let tp = fpline_formats::json::parse(tax_json)
        .map_err(|e| usage("InvalidTaxonomyPackage", format!("invalid taxonomy_package JSON: {e}")))?;
    let (Some(pkg_id), Some(pkg_ver), Some(entry_uri), Some(fpline_formats::json::Value::Array(raw_res))) = (
        tp.get("package_id").and_then(fpline_formats::json::Value::as_str),
        tp.get("version").and_then(fpline_formats::json::Value::as_str),
        tp.get("entrypoint").and_then(fpline_formats::json::Value::as_str),
        tp.get("resources"),
    ) else {
        return Err(usage("InvalidTaxonomyPackage", "taxonomy_package requires package_id, version, entrypoint, and resources[]."));
    };
    let mut res_owned: Vec<(String, Vec<u8>, [u8; 32])> = Vec::with_capacity(raw_res.len());
    for item in raw_res {
        let (Some(uri), Some(xml)) = (
            item.get("uri").and_then(fpline_formats::json::Value::as_str),
            item.get("xml").and_then(fpline_formats::json::Value::as_str),
        ) else {
            return Err(usage("InvalidTaxonomyPackage", "each taxonomy resource requires uri and xml strings."));
        };
        let rsha = match item.get("sha256") {
            None | Some(fpline_formats::json::Value::Null) => sha256_bytes(xml.as_bytes()),
            Some(fpline_formats::json::Value::String(h)) => {
                *Digest::parse_hex(h.trim())
                    .map_err(|_| usage("InvalidTaxonomyPackage", "resource sha256 must be 64 hex chars."))?
                    .as_bytes()
            }
            Some(_) => return Err(usage("InvalidTaxonomyPackage", "resource sha256 must be a 64-hex string.")),
        };
        res_owned.push((uri.to_owned(), xml.as_bytes().to_vec(), rsha));
    }
    let pinned: Vec<PinnedResource<'_>> = res_owned
        .iter()
        .map(|(u, b, d)| PinnedResource { uri: u.as_str(), bytes: b.as_slice(), sha256: *d })
        .collect();
    let mut pkg = PinnedTaxonomyPackage {
        package_id: pkg_id,
        version: pkg_ver,
        entrypoint: entry_uri,
        resources: &pinned,
        package_sha256: [0; 32],
    };
    pkg.package_sha256 = match tp.get("package_sha256") {
        None | Some(fpline_formats::json::Value::Null) => {
            package_manifest_sha256(&pkg).map_err(|e| usage("InvalidTaxonomyPackage", e.to_string()))?
        }
        Some(fpline_formats::json::Value::String(h)) => {
            *Digest::parse_hex(h.trim())
                .map_err(|_| usage("InvalidTaxonomyPackage", "package_sha256 must be 64 hex chars."))?
                .as_bytes()
        }
        Some(_) => return Err(usage("InvalidTaxonomyPackage", "package_sha256 must be a 64-hex string.")),
    };
    let taxonomy = TaxonomySet::load(&[pkg], TaxonomyLimits::default()).map_err(|e| XbrlIngestError {
        code: Some(242),
        title: "InvalidTaxonomy",
        message: e.to_string(),
        is_usage: false,
    })?;
    let rq = fpline_formats::json::parse(req_json)
        .map_err(|e| usage("InvalidExtractionRequest", format!("invalid request JSON: {e}")))?;
    let (Some(form_s), Some(scheme), Some(eid), Some(eff_s), Some(fpline_formats::json::Value::Object(p_obj))) = (
        rq.get("form").and_then(fpline_formats::json::Value::as_str),
        rq.get("entity_scheme").and_then(fpline_formats::json::Value::as_str),
        rq.get("entity_identifier").and_then(fpline_formats::json::Value::as_str),
        rq.get("effective_on").and_then(fpline_formats::json::Value::as_str),
        rq.get("periods"),
    ) else {
        return Err(usage("InvalidExtractionRequest", "request requires form, entity_scheme, entity_identifier, effective_on, periods."));
    };
    let (form, form_kind) = match form_s {
        "2" | "form2" => (FilingForm::Form2, "FORM-2"),
        "2A" | "form2a" => (FilingForm::Form2A, "FORM-2A"),
        "3Q" | "form3q" => (FilingForm::Form3Q, "FORM-3Q"),
        "6" | "form6" => (FilingForm::Form6, "FORM-6"),
        "6Q" | "form6q" => (FilingForm::Form6Q, "FORM-6Q"),
        o => return Err(usage("InvalidExtractionRequest", format!("unknown filing form `{o}`."))),
    };
    let effective_on = eff_s
        .trim()
        .parse::<CivilDate>()
        .map_err(|_| usage("InvalidExtractionRequest", "effective_on must be YYYY-MM-DD."))?;
    let pdate = |raw: &str| PeriodDate {
        lexical: raw.to_owned(),
        kind: if raw.contains('T') { PeriodDateKind::DateTime } else { PeriodDateKind::Date },
    };
    let mut periods = BTreeMap::new();
    for (pk, pv) in p_obj {
        let xp = match pv {
            fpline_formats::json::Value::String(t) if t == "forever" => XbrlPeriod::Forever,
            fpline_formats::json::Value::Object(_) => {
                if let Some(inst) = pv.get("instant").and_then(fpline_formats::json::Value::as_str) {
                    XbrlPeriod::Instant(pdate(inst))
                } else if let (Some(st), Some(en)) = (
                    pv.get("start").and_then(fpline_formats::json::Value::as_str),
                    pv.get("end").and_then(fpline_formats::json::Value::as_str),
                ) {
                    XbrlPeriod::Duration { start: pdate(st), end: pdate(en) }
                } else {
                    return Err(usage("InvalidExtractionRequest", "period requires instant or start+end."));
                }
            }
            _ => return Err(usage("InvalidExtractionRequest", "invalid period entry.")),
        };
        periods.insert(pk.clone(), xp);
    }
    let req = crate::extract::ExtractionRequest {
        form,
        entity_scheme: scheme.to_owned(),
        entity_identifier: eid.to_owned(),
        effective_on,
        periods,
    };
    let batch = crate::extract::extract_xbrl_with_limits(
        raw_xbrl.as_bytes(),
        exp_sha,
        &taxonomy,
        &cmap,
        &req,
        crate::extract::ExtractionLimits::default(),
    )
    .map_err(|e| XbrlIngestError {
        code: e.refusal_code(),
        title: "XbrlExtractionRefused",
        message: e.to_string(),
        is_usage: false,
    })?;
    if require_complete && let Err(e) = batch.require_complete() {
        return Err(XbrlIngestError {
            code: Some(e.refusal_code),
            title: "XbrlIncomplete",
            message: e.to_string(),
            is_usage: false,
        });
    }
    Ok(DecodedXbrlIngest {
        cmap,
        batch,
        entity_identifier: eid.to_owned(),
        form_kind,
        report_year: u32::try_from(effective_on.year()).unwrap_or(2025),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dbf::{DbfExtractionLimits, DbfExtractionRequest, extract_dbf, structure_sha256};
    use fpline_core::RuntimeId;
    use fpline_xbrl::dbf::{DbfLimits, decode_dbf_with_limits};

    fn synthetic_dbf(rows: &[(u32, i32, i32, &str)]) -> Vec<u8> {
        let fields = [
            ("RESPONDENT", b'N', 6u8, 0u8),
            ("REPORT_YR", b'N', 4u8, 0u8),
            ("ROW_NUMBER", b'N', 4u8, 0u8),
            ("AMOUNT", b'N', 12u8, 2u8),
        ];
        let header_len: u16 = 32 + (fields.len() as u16) * 32 + 1;
        let rec_len: u16 = 1 + fields.iter().map(|f| u16::from(f.2)).sum::<u16>();
        let mut out = vec![0u8; 32];
        out[0] = 0x03;
        out[4..8].copy_from_slice(&(rows.len() as u32).to_le_bytes());
        out[8..10].copy_from_slice(&header_len.to_le_bytes());
        out[10..12].copy_from_slice(&rec_len.to_le_bytes());
        let mut offset = 1u32;
        for (name, ft, len, dec) in fields {
            let mut desc = [0u8; 32];
            desc[..name.len()].copy_from_slice(name.as_bytes());
            desc[11] = ft;
            desc[12..16].copy_from_slice(&offset.to_le_bytes());
            desc[16] = len;
            desc[17] = dec;
            out.extend_from_slice(&desc);
            offset += u32::from(len);
        }
        out.push(0x0D);
        for (resp, yr, row, amt) in rows {
            out.push(b' ');
            out.extend_from_slice(format!("{resp:>6}{yr:>4}{row:>4}{amt:>12}").as_bytes());
        }
        out
    }

    #[test]
    fn dbf_schedule_map_json_extracts_and_rejects_drift() {
        let dbf = synthetic_dbf(&[(118, 2024, 11, "12345.67")]);
        let tbl = decode_dbf_with_limits(&dbf, None, DbfLimits::default()).expect("decode dbf");
        let ssha = structure_sha256(&tbl);
        let map_json = br#"{
            "table":"F6_P700",
            "respondent":118,
            "report_year":2024,
            "respondent_field":"RESPONDENT",
            "report_year_field":"REPORT_YR",
            "row_field":"ROW_NUMBER",
            "require_complete":true,
            "rules":[{
                "id":"p700.l11.cur",
                "form":"6",
                "page":"700",
                "line":"11",
                "column":"b",
                "row":11,
                "value_field":"AMOUNT",
                "period":"current",
                "unit":"USD",
                "currency":"USD"
            }]
        }"#;
        let parsed = parse_dbf_schedule_map(map_json, ssha).expect("parse map");
        let req = DbfExtractionRequest {
            table: parsed.map.spec().table.clone(),
            respondent: parsed.respondent,
            report_year: parsed.report_year,
            source_sha256: sha256_bytes(&dbf),
            memo_sha256: None,
        };
        let batch = extract_dbf(&dbf, None, &parsed.map, &req, DbfExtractionLimits::default()).expect("extract");
        batch.require_complete().expect("complete");
        let obs = batch.cell("p700.l11.cur").expect("cell").require_usable().expect("usable");
        let dec = obs.value().expect("decimal");
        assert_eq!(dec.mantissa, 1_234_567);
        assert_eq!(dec.scale, 2);

        let bad_pin = br#"{
            "table":"F6_P700","respondent":118,"report_year":2024,
            "expected_mapping_sha256":"1111111111111111111111111111111111111111111111111111111111111111",
            "respondent_field":"RESPONDENT","report_year_field":"REPORT_YR","row_field":"ROW_NUMBER",
            "rules":[{"id":"r1","form":"6","page":"700","line":"11","column":"b","row":11,"value_field":"AMOUNT","unit":"USD","currency":"USD"}]
        }"#;
        assert_eq!(parse_dbf_schedule_map(bad_pin, ssha), Err(DbfExtractionError::MappingMismatch));
    }

    #[test]
    fn cer_csv_ingest_coverage_and_boundary_series_roundtrip() {
        let header = "Date,Day,Month,Year,Company,Pipeline,Key Point,Latitude,Longitude,Direction Of Flow,Trade Type,Capacity (1000 m3/d),Throughput (1000 m3/d),Throughput (GJ/d)\r\n";
        let csv_v1 = format!(
            "{header}2024-01-01,1,1,2024,Foothills,Foothills,Monchy,49.0,-107.8,export,int-export,1000,100.0,3800.0\r\n2024-01-03,3,1,2024,Foothills,Foothills,Monchy,49.0,-107.8,export,int-export,1000,110.0,4180.0\r\n"
        );
        let csv_v2 = format!(
            "{header}2024-01-01,1,1,2024,Foothills,Foothills,Monchy,49.0,-107.8,export,int-export,1000,100.0,3800.0\r\n2024-01-02,2,1,2024,Foothills,Foothills,Monchy,49.0,-107.8,export,int-export,1000,105.0,3990.0\r\n2024-01-03,3,1,2024,Foothills,Foothills,Monchy,49.0,-107.8,export,int-export,1000,110.0,4180.0\r\n"
        );
        let world = WorldId::parse("sho.unitcer.1").expect("world");
        let s1 = parse_cer_csv_snapshot(
            csv_v1.as_bytes(),
            &CerIngestMeta {
                world: world.clone(),
                principal: "operator".into(),
                source_key: "cer.throughput.foothills-daily-gas".into(),
                revision: 1,
                sequence: 1,
                publication_unix_secs: 1_736_000_000,
                retrieved_at_unix_secs: 1_736_000_100,
                expected_sha256: None,
                schema_headers: None,
                terms_digest: None,
                witness_digest: hash(b"w1"),
            },
        )
        .expect("parse v1");
        let s2 = parse_cer_csv_snapshot(
            csv_v2.as_bytes(),
            &CerIngestMeta {
                world: world.clone(),
                principal: "operator".into(),
                source_key: "cer.throughput.foothills-daily-gas".into(),
                revision: 2,
                sequence: 2,
                publication_unix_secs: 1_736_100_000,
                retrieved_at_unix_secs: 1_736_100_100,
                expected_sha256: None,
                schema_headers: None,
                terms_digest: None,
                witness_digest: hash(b"w2"),
            },
        )
        .expect("parse v2");

        let key = s1.rows()[0].key.clone();
        let cut = QueryCut::new(
            RuntimeId::parse("anc_0000000000000002").expect("anchor"),
            2,
            Instant::from_unix_seconds(1_740_000_000),
        )
        .expect("cut");
        let req = CerBoundaryScreenReq {
            key,
            start: CivilDate::new(2024, 1, 1).expect("d1"),
            end_exclusive: CivilDate::new(2024, 1, 4).expect("d4"),
            required: BTreeSet::from([CerCoverageQuantity::Energy, CerCoverageQuantity::Volume]),
            last_complete_year: Some(2024),
            reporting_utc_offset_seconds: 0,
            fixed_heat_gj_per_1000m3: Some(Rational::from_integer(38)),
            compare_revision: Some(1),
        };
        let rep = evaluate_cer_boundary_screen(vec![s1, s2], &world, "operator", &cut, &req)
            .expect("evaluate");
        assert!(rep.is_complete);
        assert_eq!(rep.complete_days, 3);
        assert_eq!(rep.total_days, 3);
        assert_eq!(rep.boundary_day_count, Some(3));
        assert_eq!(rep.boundary_energy_gj_total, Some(Rational::from_integer(11_970)));
        assert_eq!(rep.heat_within_tolerance, Some(3));
        assert_eq!(rep.heat_outside_tolerance, Some(0));
        assert_eq!(rep.vintage_diff_changed_days, Some(1));
    }

    #[test]
    fn ecollection_evidence_follows_observations_and_keeps_the_original_file_offsets() {
        // Only the first window is the retained publisher excerpt. The other
        // windows exercise changes in status, visibility and whitespace.
        let original = include_str!("../../fpline-harvest/tests/fixtures/ecollection/rss-2026-12-02-first-item.xml");
        let changed = original.replace(">Accepted<", ">Revised<")
            .replacen("availability=\"Public\"", "availability=\"Private\"", 1);
        let repeated = original.replace("<item>", "\n   <item>");
        let world = WorldId::parse("sho.unitecol.1").expect("world");
        let snapshot = |xml: &str, sequence: u64| {
            parse_ecollection_rss_snapshot(xml.as_bytes(), &EcollectionIngestMeta {
                world: world.clone(), principal: "op".into(), feed_scope: FeedScope::Current,
                sequence, retrieved_at_unix_secs: 1_796_252_100 + sequence as i64,
                expected_sha256: None, terms_digest: None, witness_digest: hash(xml.as_bytes()),
            }).expect("window")
        };
        let screen = |windows, seq, time| {
            let cut = QueryCut::new(RuntimeId::parse("anc_0000000000000003").expect("anchor"),
                seq, Instant::from_unix_seconds(time)).expect("cut");
            evaluate_ecollection_feed_screen(windows, &world, "op", &cut,
                &EcollectionFeedScreenReq::default()).expect("inventory")
        };
        let windows = || vec![snapshot(&repeated, 3), snapshot(original, 1), snapshot(&changed, 2)];
        let second = screen(windows(), 3, 1_796_252_102);
        assert_eq!(second.snapshot_count, 2);
        assert_eq!(second, screen(vec![snapshot(original, 1), snapshot(&changed, 2)], 3, 1_796_252_102));
        let revised = &second.submissions[0];
        assert_eq!(revised.status, "Revised");
        assert_eq!(revised.eligible_download_count, 1);
        assert_eq!(revised.documents.len(), 1);
        assert_eq!(revised.documents[0].kind, "HTML_RENDERING");
        assert_eq!(revised.source_sequence, 2);
        assert_eq!(screen(windows(), 2, 1_796_252_103).submissions, second.submissions);

        let third = screen(windows(), 3, 1_796_252_103);
        assert_eq!(third.form_counts, BTreeMap::from([("FORM-6Q", 1)]));
        let row = &third.submissions[0];
        assert_eq!((row.status.as_str(), row.evidence_count), ("Accepted", 2));
        assert_eq!((row.published_unix_secs, row.updated_unix_secs), (1_796_252_076, 1_796_252_076));
        assert_eq!((row.first_seen_unix_secs, row.last_seen_unix_secs), (1_796_252_101, 1_796_252_103));
        assert_eq!(row.source_retrieved_at_unix_secs, row.first_seen_unix_secs);
        assert_eq!((row.source_sequence, row.source_record), (1, 1));
        assert_eq!(row.source_sha256, hex_bytes_32(&sha256_bytes(original.as_bytes())));
        assert_eq!(row.source_witness, hash(original.as_bytes()));
        assert_eq!(row.documents.len(), 2);
        for doc in &row.documents {
            let descriptor = &original[doc.byte_start..doc.byte_end];
            assert!(descriptor.starts_with("<ferc:xbrlFile "));
            assert!(descriptor.contains(&doc.url) && descriptor.contains(&doc.name));
        }
        assert!(row.documents.iter().any(|d| d.url ==
            "https://ecollection.ferc.gov/api/DownloadDocument/497388/1?filename=393407-C000633-Form_6Q-2026-Q3.xbrl"));

        let other_item = changed.split_once("<item>").expect("item").1.split_once("</item>").expect("end").0;
        let clash = original.replace("</channel>", &format!("<item>{other_item}</item></channel>"));
        let conflict = screen(vec![snapshot(&clash, 1)], 1, 1_796_252_101);
        assert_eq!(conflict.total_submission_count, 1);
        assert_eq!(conflict.conflicting_submission_ids, ["393407"]);
        assert!(conflict.submissions.is_empty() && conflict.form_counts.is_empty());
        let simultaneous = parse_ecollection_rss_snapshot(changed.as_bytes(), &EcollectionIngestMeta {
            world: world.clone(), principal: "op".into(), feed_scope: FeedScope::Current,
            sequence: 2, retrieved_at_unix_secs: 1_796_252_101,
            expected_sha256: None, terms_digest: None, witness_digest: hash(changed.as_bytes()),
        }).expect("simultaneous capture");
        let tied = screen(vec![simultaneous, snapshot(original, 1)], 2, 1_796_252_101);
        assert_eq!(tied.conflicting_submission_ids, ["393407"]);
        assert_eq!(tied.coverage_gaps[0].reason(),
            fpline_harvest::ecollection::FeedCoverageGapReason::AmbiguousCaptureOrder);
        assert_eq!(row.source_class, FeedSourceClass::Unknown);

        let unsafe_links = original.replace("https://ecollection.ferc.gov", "https://invalid.example");
        let bad = screen(vec![snapshot(&unsafe_links, 1)], 1, 1_796_252_101);
        assert!(bad.submissions.is_empty());
        assert_eq!(bad.parse_gap_count, 1);
        let (pin, gap) = &bad.parse_gaps[0];
        assert_eq!(pin.admission_sequence, 1);
        assert_eq!(gap.locator.record, 1);
        assert_eq!(gap.reason, fpline_harvest::ecollection::FeedGapReason::UnsafeDownloadUrl);
        assert_eq!(bad.coverage_gaps.len(), bad.coverage_gap_count);
        assert_eq!(bad.coverage_gap_count, 1);
    }

    #[test]
    fn ecollection_rss_ingest_history_rollover_and_refusals() {
        let mk_item = |fid: &str, pub_rfc: &str, iso: &str| format!(
            r#"<item><guid isPermaLink="false">g-{fid}</guid><link>https://ferc.gov/</link><title>Pipe Co</title><description>Form 6Q</description><pubDate>{pub_rfc}</pubDate><a10:updated>{iso}</a10:updated><ferc:xbrlFiling xmlns:ferc="https://ferc.gov"><ferc:FilingID>{fid}</ferc:FilingID><ferc:CID>C000633</ferc:CID><ferc:CpaCertRequired>False</ferc:CpaCertRequired><ferc:CpaCertUploaded>False</ferc:CpaCertUploaded><ferc:FormName>Form 6Q</ferc:FormName><ferc:Period>Q3</ferc:Period><ferc:PrivilegedAccessionNumber></ferc:PrivilegedAccessionNumber><ferc:Status>Accepted</ferc:Status><ferc:SubmittedOn>12/2/2026 5:54:36 PM</ferc:SubmittedOn><ferc:Year>2026</ferc:Year><ferc:xbrlFile file="{fid}-C000633-Form_6Q-2026-Q3.xbrl" type="XBRL_INSTANCE_FILE" url="https://ecollection.ferc.gov/api/DownloadDocument/{fid}/1?filename={fid}-C000633-Form_6Q-2026-Q3.xbrl" availability="Public" /><ferc:xbrlFile file="{fid}-C000633-Form_6Q-2026-Q3.html" type="HTML_RENDERING" url="https://ecollection.ferc.gov/api/DownloadDocument/{fid}/3?filename={fid}-C000633-Form_6Q-2026-Q3.html" availability="Public" /></ferc:xbrlFiling></item>"#
        );
        let wrap = |items: &str| format!(
            r#"<?xml version="1.0" encoding="utf-8"?><rss xmlns:a10="http://www.w3.org/2005/Atom" version="2.0"><channel><title>FERC</title><link>http://ferc.gov/</link><description>FERC</description>{items}</channel></rss>"#
        );
        let rss1 = wrap(&mk_item("393407", "Wed, 02 Dec 2026 17:54:36 -0500", "2026-12-02T17:54:36-05:00"));
        let rss2 = wrap(&format!(
            "{}{}",
            mk_item("393408", "Wed, 02 Dec 2026 18:05:00 -0500", "2026-12-02T18:05:00-05:00"),
            mk_item("393407", "Wed, 02 Dec 2026 17:54:36 -0500", "2026-12-02T17:54:36-05:00"),
        ));
        let world = WorldId::parse("sho.unitecol.1").expect("world");
        let s1 = parse_ecollection_rss_snapshot(
            rss1.as_bytes(),
            &EcollectionIngestMeta { world: world.clone(), principal: "op".into(), feed_scope: FeedScope::Current, sequence: 1, retrieved_at_unix_secs: 1_796_252_100, expected_sha256: None, terms_digest: None, witness_digest: hash(b"e1") },
        ).expect("rss1");
        let s2 = parse_ecollection_rss_snapshot(
            rss2.as_bytes(),
            &EcollectionIngestMeta { world: world.clone(), principal: "op".into(), feed_scope: FeedScope::Current, sequence: 2, retrieved_at_unix_secs: 1_796_252_800, expected_sha256: None, terms_digest: None, witness_digest: hash(b"e2") },
        ).expect("rss2");
        let err = parse_ecollection_rss_snapshot(
            rss1.as_bytes(),
            &EcollectionIngestMeta { world: world.clone(), principal: "op".into(), feed_scope: FeedScope::Current, sequence: 1, retrieved_at_unix_secs: 1_796_252_100, expected_sha256: Some("aa".repeat(32)), terms_digest: None, witness_digest: hash(b"e1") },
        ).expect_err("sha mismatch");
        assert_eq!(err.refusal_code(), Some(247));
        let zerr = parse_ecollection_rss_snapshot(
            rss1.as_bytes(),
            &EcollectionIngestMeta { world: world.clone(), principal: "op".into(), feed_scope: FeedScope::Current, sequence: 1, retrieved_at_unix_secs: 1_796_252_100, expected_sha256: None, terms_digest: Some(Digest::from_bytes([0u8; 32])), witness_digest: hash(b"e1") },
        ).expect_err("zero terms");
        assert_eq!(zerr, FeedError::InvalidCapture);

        let cut = QueryCut::new(RuntimeId::parse("anc_0000000000000002").expect("a"), 2, Instant::from_unix_seconds(1_796_253_000)).expect("cut");
        let rep = evaluate_ecollection_feed_screen(
            vec![s1, s2], &world, "op", &cut,
            &EcollectionFeedScreenReq { form_filter: Some(FeedForm::Form6Q), cid_filter: Some("C000633".into()), year_filter: Some(2026), only_eligible_downloads: true },
        ).expect("eval");
        assert_eq!(rep.snapshot_count, 2);
        assert_eq!(rep.total_submission_count, 2);
        assert_eq!(rep.submissions.len(), 2);
        assert_eq!(rep.transition_count, 1);
        assert_eq!(rep.continuous_transition_count, 1);
        assert_eq!(rep.coverage_gap_count, 0);
        assert_eq!(rep.parse_gap_count, 0);
    }
}
