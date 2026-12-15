//! Canonical source selectors and capture audits, without cached numbers or authority.
use super::*;
use crate::fuel_inputs::{FuelInputError, codec::atoms::*};
use crate::harvest_store::{decode_source_input, encode_source_input};
use fpline_core::hash::hash;
use fpline_envelope::{JsonValue, json};

const SCHEMA: &str = "fpline.notice-input/1";
pub const MAX_NOTICE_DECLARATION_BYTES: usize = json::MAX_BYTES;
fn bad() -> FuelInputError { FuelInputError::Invalid("invalid canonical notice source declaration") }
fn invalid() -> NoticeInputError { NoticeInputError::Invalid("invalid canonical notice source declaration") }

fn span(value: &NoticeTextSpan) -> JsonValue {
    object([("source", text(value.source.to_hex())), ("start", number(value.start)), ("end", number(value.end))])
}
fn read_span(value: &JsonValue) -> Result<NoticeTextSpan, FuelInputError> {
    fields(value, &["source", "start", "end"])?;
    Ok(NoticeTextSpan { source: source(get(value, "source")?)?,
        start: usize::try_from(unsigned(get(value, "start")?)?).map_err(|_| bad())?,
        end: usize::try_from(unsigned(get(value, "end")?)?).map_err(|_| bad())? })
}
fn rounding(value: &NoticeRoundingSpec) -> Result<JsonValue, FuelInputError> {
    let mode = match value.mode {
        RoundingMode::Exact => "exact", RoundingMode::TowardZero => "toward_zero",
        RoundingMode::AwayFromZero => "away_from_zero", RoundingMode::Floor => "floor",
        RoundingMode::Ceiling => "ceiling", RoundingMode::HalfUp => "half_up",
        RoundingMode::HalfDown => "half_down", RoundingMode::HalfEven => "half_even",
        RoundingMode::HalfAwayFromZero => "half_away_from_zero",
        RoundingMode::HalfTowardZero => "half_toward_zero",
    };
    Ok(object([("id", bounded_text(&value.id)?), ("mode", text(mode)), ("authority", span(&value.authority))]))
}
fn read_rounding(value: &JsonValue) -> Result<NoticeRoundingSpec, FuelInputError> {
    fields(value, &["id", "mode", "authority"])?;
    let mode = match field(value, "mode")? {
        "exact" => RoundingMode::Exact, "toward_zero" => RoundingMode::TowardZero,
        "away_from_zero" => RoundingMode::AwayFromZero, "floor" => RoundingMode::Floor,
        "ceiling" => RoundingMode::Ceiling, "half_up" => RoundingMode::HalfUp,
        "half_down" => RoundingMode::HalfDown, "half_even" => RoundingMode::HalfEven,
        "half_away_from_zero" => RoundingMode::HalfAwayFromZero,
        "half_toward_zero" => RoundingMode::HalfTowardZero, _ => return Err(bad()),
    };
    Ok(NoticeRoundingSpec { id: field(value, "id")?.into(), mode,
        authority: read_span(get(value, "authority")?)? })
}
fn precision(value: &NoticeAnnualPrecision) -> Result<JsonValue, FuelInputError> {
    Ok(match value {
        NoticeAnnualPrecision::PublishedFigures { decimal_places, prior, recent } => object([
            ("kind", text("published_figures")), ("decimal_places", number(decimal_places)),
            ("prior", span(prior)), ("recent", span(recent)),
        ]),
        NoticeAnnualPrecision::RoundedMonthlyMean { decimal_places, rounding: rule } => object([
            ("kind", text("rounded_monthly_mean")), ("decimal_places", number(decimal_places)),
            ("rounding", rounding(rule)?),
        ]),
    })
}
fn read_precision(value: &JsonValue) -> Result<NoticeAnnualPrecision, FuelInputError> {
    let decimal_places = u8::try_from(unsigned(get(value, "decimal_places")?)?).map_err(|_| bad())?;
    Ok(match field(value, "kind")? {
        "published_figures" => {
            fields(value, &["kind", "decimal_places", "prior", "recent"])?;
            NoticeAnnualPrecision::PublishedFigures { decimal_places,
                prior: read_span(get(value, "prior")?)?, recent: read_span(get(value, "recent")?)? }
        },
        "rounded_monthly_mean" => {
            fields(value, &["kind", "decimal_places", "rounding"])?;
            NoticeAnnualPrecision::RoundedMonthlyMean { decimal_places, rounding: read_rounding(get(value, "rounding")?)? }
        },
        _ => return Err(bad()),
    })
}
fn version(value: &NoticeVersionSpec) -> Result<JsonValue, FuelInputError> {
    Ok(object([
        ("notice_source", text(value.notice_source.to_hex())), ("clause", span(&value.clause)),
        ("docket", span(&value.docket)), ("series", span(&value.series)),
        ("adjustment", span(&value.adjustment)), ("annual_precision", precision(&value.annual_precision)?),
        ("published_multiplier", span(&value.published_multiplier)),
        ("multiplier_rounding", rounding(&value.multiplier_rounding)?),
        ("prior_monthly", text(value.prior_monthly.to_hex())), ("recent_monthly", text(value.recent_monthly.to_hex())),
    ]))
}
fn read_version(value: &JsonValue) -> Result<NoticeVersionSpec, FuelInputError> {
    fields(value, &["notice_source", "clause", "docket", "series", "adjustment", "annual_precision",
        "published_multiplier", "multiplier_rounding", "prior_monthly", "recent_monthly"])?;
    Ok(NoticeVersionSpec {
        notice_source: source(get(value, "notice_source")?)?, clause: read_span(get(value, "clause")?)?,
        docket: read_span(get(value, "docket")?)?, series: read_span(get(value, "series")?)?,
        adjustment: read_span(get(value, "adjustment")?)?, annual_precision: read_precision(get(value, "annual_precision")?)?,
        published_multiplier: read_span(get(value, "published_multiplier")?)?,
        multiplier_rounding: read_rounding(get(value, "multiplier_rounding")?)?,
        prior_monthly: source(get(value, "prior_monthly")?)?, recent_monthly: source(get(value, "recent_monthly")?)?,
    })
}
pub(crate) fn capture(value: &NoticeCapture) -> Result<JsonValue, FuelInputError> {
    Ok(object([("source", text(value.spec.source.to_hex())), ("vintage", bounded_text(&value.spec.vintage)?),
        ("publication", availability(value.spec.publication)),
        ("available_to_decider", availability(value.spec.available_to_decider)),
        ("capture", encode_source_input(&value.input)?)]))
}
pub(crate) fn read_capture(value: &JsonValue) -> Result<NoticeCapture, FuelInputError> {
    fields(value, &["source", "vintage", "publication", "available_to_decider", "capture"])?;
    Ok(NoticeCapture { spec: NoticeCaptureSpec {
        source: source(get(value, "source")?)?, vintage: field(value, "vintage")?.into(),
        publication: read_availability(get(value, "publication")?)?,
        available_to_decider: read_availability(get(value, "available_to_decider")?)?,
    }, input: decode_source_input(get(value, "capture")?)? })
}
fn payload(input: &NoticeInput) -> Result<JsonValue, FuelInputError> {
    input.validate().map_err(|_| bad())?;
    let spec = &input.spec;
    Ok(object([
        ("profile", text(NOTICE_SOURCE_PROFILE)), ("id", text(spec.id.as_str())),
        ("scope", scope(&spec.scope)), ("cut", cut(&spec.cut)), ("admission", admission(&spec.admission)?),
        ("instrument", text(spec.instrument.as_str())), ("index_year", number(spec.index_year)),
        ("effective", interval(spec.effective)), ("reporting_utc_offset_seconds", number(spec.reporting_utc_offset_seconds)),
        ("versions", rows(&spec.versions, MAX_NOTICE_VERSIONS, |(fact, selector)| Ok(object([
            ("fact", text(fact)), ("selector", version(selector)?),
        ])))?),
        ("sender_taint", label(&input.sender_taint)?), ("mapping_capture", encode_source_input(&input.mapping)?),
        ("sources", rows(input.sources.values(), MAX_NOTICE_CAPTURES, capture)?),
    ]))
}
fn read_payload(value: &JsonValue) -> Result<NoticeInput, FuelInputError> {
    fields(value, &["profile", "id", "scope", "cut", "admission", "instrument", "index_year",
        "effective", "reporting_utc_offset_seconds", "versions", "sender_taint", "mapping_capture", "sources"])?;
    if field(value, "profile")? != NOTICE_SOURCE_PROFILE { return Err(bad()); }
    let mut versions = BTreeMap::new();
    for row in array(get(value, "versions")?, MAX_NOTICE_VERSIONS)? {
        fields(row, &["fact", "selector"])?;
        let fact = LegalFactId::parse(field(row, "fact")?).map_err(|_| bad())?;
        if versions.insert(fact, read_version(get(row, "selector")?)?).is_some() { return Err(bad()); }
    }
    let mut sources = BTreeMap::new();
    for row in array(get(value, "sources")?, MAX_NOTICE_CAPTURES)? {
        let source = read_capture(row)?;
        if sources.insert(source.spec.source, source).is_some() { return Err(bad()); }
    }
    let input = NoticeInput { spec: NoticeSpec {
        id: id(get(value, "id")?)?, scope: read_scope(get(value, "scope")?)?, cut: read_cut(get(value, "cut")?)?,
        admission: read_admission(get(value, "admission")?)?, instrument: id(get(value, "instrument")?)?,
        index_year: i32_value(get(value, "index_year")?)?, effective: read_interval(get(value, "effective")?)?,
        reporting_utc_offset_seconds: i32_value(get(value, "reporting_utc_offset_seconds")?)?, versions,
    }, sender_taint: read_label(get(value, "sender_taint")?)?,
        mapping: decode_source_input(get(value, "mapping_capture")?)?, sources };
    input.validate().map_err(|_| bad())?;
    Ok(input)
}
pub(crate) fn fingerprint(input: &NoticeInput) -> Result<Digest, NoticeInputError> {
    let mut bytes = b"fpline.notice-declaration/1\0".to_vec();
    bytes.extend(json::encode(&payload(input).map_err(|_| invalid())?).map_err(|_| invalid())?);
    Ok(hash(&bytes))
}
pub fn encode_notice_input(input: &NoticeInput) -> Result<Vec<u8>, NoticeInputError> {
    let payload = payload(input).map_err(|_| invalid())?;
    let restored = read_payload(&payload).map_err(|_| invalid())?;
    if fingerprint(&restored)? != fingerprint(input)? { return Err(invalid()); }
    let checksum = hash(&json::encode(&payload).map_err(|_| invalid())?);
    json::encode(&object([("schema", text(SCHEMA)), ("checksum", text(checksum)), ("payload", payload)]))
        .map_err(|_| invalid())
}
pub fn decode_notice_input(bytes: &[u8]) -> Result<NoticeInput, NoticeInputError> {
    fn decode(bytes: &[u8]) -> Result<NoticeInput, FuelInputError> {
        if bytes.len() > MAX_NOTICE_DECLARATION_BYTES { return Err(bad()); }
        let value = json::parse(bytes).map_err(|_| bad())?;
        fields(&value, &["schema", "checksum", "payload"])?;
        if field(&value, "schema")? != SCHEMA { return Err(bad()); }
        let payload = get(&value, "payload")?;
        if hash(&json::encode(payload).map_err(|_| bad())?) != digest(get(&value, "checksum")?)? { return Err(bad()); }
        read_payload(payload)
    }
    let restored = decode(bytes).map_err(|_| invalid())?;
    if encode_notice_input(&restored)? != bytes { return Err(invalid()); }
    Ok(restored)
}
