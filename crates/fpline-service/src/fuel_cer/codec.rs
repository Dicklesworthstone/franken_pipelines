//! Canonical source-only CER extension to cross-schedule declaration version 2.
//! Shares filing selectors and time grammar with the baseline owner codec.
use super::*;
use crate::fuel_inputs::{
    FuelInputError,
    codec::{atoms::*, quarter, read_quarter, read_selector, selector},
};
use crate::harvest_store::{decode_source_input, encode_source_input};
use fpline_envelope::JsonValue;
use fpline_harvest::cer::MAX_CER_COLUMNS;

fn bad() -> FuelInputError {
    FuelInputError::Invalid("invalid canonical captured CER declaration")
}

fn ratio(value: Rational) -> JsonValue {
    object([
        ("numerator", text(value.numerator())),
        ("denominator", text(value.denominator())),
    ])
}
fn read_ratio(value: &JsonValue) -> Result<Rational, FuelInputError> {
    fields(value, &["numerator", "denominator"])?;
    let numerator: i128 = field(value, "numerator")?.parse().map_err(|_| bad())?;
    let denominator: u128 = field(value, "denominator")?.parse().map_err(|_| bad())?;
    let result = Rational::new(numerator, denominator).map_err(|_| bad())?;
    if result.numerator() != numerator
        || result.denominator() != denominator
        || numerator.to_string() != field(value, "numerator")?
        || denominator.to_string() != field(value, "denominator")?
    {
        return Err(bad());
    }
    Ok(result)
}
fn series_key(value: &CerSeriesKey) -> Result<JsonValue, FuelInputError> {
    Ok(object([
        ("company", bounded_text(&value.company)?),
        ("pipeline", bounded_text(&value.pipeline)?),
        ("point", bounded_text(&value.point)?),
        ("direction", bounded_text(&value.direction)?),
        ("trade_type", bounded_text(&value.trade_type)?),
        (
            "commodity",
            encode_optional(value.commodity.as_ref(), |value| bounded_text(value))?,
        ),
        (
            "product",
            encode_optional(value.product.as_ref(), |value| bounded_text(value))?,
        ),
    ]))
}
fn read_series_key(value: &JsonValue) -> Result<CerSeriesKey, FuelInputError> {
    fields(
        value,
        &[
            "company",
            "pipeline",
            "point",
            "direction",
            "trade_type",
            "commodity",
            "product",
        ],
    )?;
    Ok(CerSeriesKey {
        company: field(value, "company")?.into(),
        pipeline: field(value, "pipeline")?.into(),
        point: field(value, "point")?.into(),
        direction: field(value, "direction")?.into(),
        trade_type: field(value, "trade_type")?.into(),
        commodity: optional(get(value, "commodity")?, |value| {
            string(value).map(str::to_owned)
        })?,
        product: optional(get(value, "product")?, |value| {
            string(value).map(str::to_owned)
        })?,
    })
}
fn schema(value: &CerGasSchema) -> Result<JsonValue, FuelInputError> {
    Ok(object([
        ("id", text(value.id().as_str())),
        ("source", text(value.source().to_hex())),
        (
            "headers",
            rows(value.headers(), MAX_CER_COLUMNS, |header| {
                bounded_text(header)
            })?,
        ),
    ]))
}
fn read_schema(value: &JsonValue) -> Result<CerGasSchema, FuelInputError> {
    fields(value, &["id", "source", "headers"])?;
    CerGasSchema::new(
        id(get(value, "id")?)?,
        source(get(value, "source")?)?,
        array(get(value, "headers")?, MAX_CER_COLUMNS)?
            .iter()
            .map(|value| string(value).map(str::to_owned))
            .collect::<Result<Vec<_>, _>>()?,
    )
    .map_err(|_| bad())
}
fn heat_basis(value: &BoundaryHeatBasis) -> JsonValue {
    match value {
        BoundaryHeatBasis::Daily { source } => {
            object([("kind", text("daily")), ("source", text(source.to_hex()))])
        }
        BoundaryHeatBasis::Fixed {
            gigajoules_per_thousand_cubic_metres,
            source,
        } => object([
            ("kind", text("fixed")),
            ("source", text(source.to_hex())),
            (
                "gigajoules_per_thousand_cubic_metres",
                ratio(*gigajoules_per_thousand_cubic_metres),
            ),
        ]),
    }
}
fn read_heat_basis(value: &JsonValue) -> Result<BoundaryHeatBasis, FuelInputError> {
    match field(value, "kind")? {
        "daily" => {
            fields(value, &["kind", "source"])?;
            Ok(BoundaryHeatBasis::Daily {
                source: source(get(value, "source")?)?,
            })
        }
        "fixed" => {
            fields(
                value,
                &["kind", "source", "gigajoules_per_thousand_cubic_metres"],
            )?;
            Ok(BoundaryHeatBasis::Fixed {
                source: source(get(value, "source")?)?,
                gigajoules_per_thousand_cubic_metres: read_ratio(get(
                    value,
                    "gigajoules_per_thousand_cubic_metres",
                )?)?,
            })
        }
        _ => Err(bad()),
    }
}
fn heat_bound(value: &FuelCerHeatBound) -> Result<JsonValue, FuelInputError> {
    Ok(object([
        (
            "series_source_sha256",
            text(value.series_source_sha256.to_hex()),
        ),
        ("series_revision", number(value.series_revision)),
        ("source", text(value.source.to_hex())),
        ("locator", bounded_text(&value.locator)?),
        ("period", interval(value.period)),
        ("adverse_fraction", ratio(value.adverse_fraction)),
    ]))
}
fn read_heat_bound(value: &JsonValue) -> Result<FuelCerHeatBound, FuelInputError> {
    fields(
        value,
        &[
            "series_source_sha256",
            "series_revision",
            "source",
            "locator",
            "period",
            "adverse_fraction",
        ],
    )?;
    Ok(FuelCerHeatBound {
        series_source_sha256: source(get(value, "series_source_sha256")?)?,
        series_revision: unsigned(get(value, "series_revision")?)?,
        source: source(get(value, "source")?)?,
        locator: field(value, "locator")?.into(),
        period: read_interval(get(value, "period")?)?,
        adverse_fraction: read_ratio(get(value, "adverse_fraction")?)?,
    })
}

pub(crate) fn encode_input(input: &FuelCerInput) -> Result<JsonValue, FuelInputError> {
    input.validate().map_err(|_| bad())?;
    let spec = &input.spec;
    let mut encoded = object([
        ("schema", schema(&spec.schema)?),
        ("series_key", series_key(&spec.series_key)?),
        ("last_complete_year", number(spec.last_complete_year)),
        ("heat_basis", heat_basis(&spec.heat_basis)),
        (
            "meter_independence",
            text(match spec.meter_independence {
                BoundaryMeterIndependence::SameMeter => "same_meter",
                BoundaryMeterIndependence::Independent => "independent",
                BoundaryMeterIndependence::Unknown => "unknown",
            }),
        ),
        (
            "annual_receipts",
            rows(&spec.annual_receipts, 3, |(year, source)| {
                Ok(object([
                    ("year", number(year)),
                    ("source", selector(source)?),
                ]))
            })?,
        ),
        (
            "quarterly_receipts",
            rows(&spec.quarterly_receipts, 12, |((year, q), request)| {
                Ok(object([
                    ("year", number(year)),
                    ("quarter", number(q)),
                    ("request", quarter(request)?),
                ]))
            })?,
        ),
        (
            "adverse_heat",
            encode_optional(spec.adverse_heat.as_ref(), heat_bound)?,
        ),
        (
            "captures",
            rows(
                sorted(&input.captures, MAX_FUEL_CER_CAPTURES, |capture| {
                    (
                        capture.revision,
                        capture.source.raw.source_sha256,
                        capture.source.committed,
                    )
                })?,
                MAX_FUEL_CER_CAPTURES,
                |capture| {
                    Ok(object([
                        ("source", encode_source_input(&capture.source)?),
                        ("revision", number(capture.revision)),
                        ("revision_source", text(capture.revision_source.to_hex())),
                        ("publication", availability(capture.publication)),
                        (
                            "publication_source",
                            text(capture.publication_source.to_hex()),
                        ),
                    ]))
                },
            )?,
        ),
        (
            "supporting",
            rows(
                sorted(&input.supporting, MAX_FUEL_CER_CAPTURES, |source| {
                    (source.raw.source_sha256, source.committed)
                })?,
                MAX_FUEL_CER_CAPTURES,
                |source| encode_source_input(source).map_err(Into::into),
            )?,
        ),
    ]);
    if let (Some(registry), JsonValue::Object(row)) = (&input.decision_catalog, &mut encoded) {
        row.insert("decision_catalog".into(), text(&registry.source));
    }
    Ok(encoded)
}

pub(crate) fn decode_input(value: &JsonValue) -> Result<FuelCerInput, FuelInputError> {
    let mut allowed = vec![
            "schema",
            "series_key",
            "last_complete_year",
            "heat_basis",
            "meter_independence",
            "annual_receipts",
            "quarterly_receipts",
            "adverse_heat",
            "captures",
            "supporting",
        ];
    let decision_catalog = value.get("decision_catalog");
    if decision_catalog.is_some() { allowed.push("decision_catalog"); }
    fields(value, &allowed)?;
    let mut annual_receipts = BTreeMap::new();
    for row in array(get(value, "annual_receipts")?, 3)? {
        fields(row, &["year", "source"])?;
        if annual_receipts
            .insert(
                i32_value(get(row, "year")?)?,
                read_selector(get(row, "source")?)?,
            )
            .is_some()
        {
            return Err(bad());
        }
    }
    let mut quarterly_receipts = BTreeMap::new();
    for row in array(get(value, "quarterly_receipts")?, 12)? {
        fields(row, &["year", "quarter", "request"])?;
        let key = (
            i32_value(get(row, "year")?)?,
            u8::try_from(unsigned(get(row, "quarter")?)?).map_err(|_| bad())?,
        );
        if quarterly_receipts
            .insert(key, read_quarter(get(row, "request")?)?)
            .is_some()
        {
            return Err(bad());
        }
    }
    let spec = FuelCerSpec {
        schema: read_schema(get(value, "schema")?)?,
        series_key: read_series_key(get(value, "series_key")?)?,
        last_complete_year: i32_value(get(value, "last_complete_year")?)?,
        heat_basis: read_heat_basis(get(value, "heat_basis")?)?,
        meter_independence: match field(value, "meter_independence")? {
            "same_meter" => BoundaryMeterIndependence::SameMeter,
            "independent" => BoundaryMeterIndependence::Independent,
            "unknown" => BoundaryMeterIndependence::Unknown,
            _ => return Err(bad()),
        },
        annual_receipts,
        quarterly_receipts,
        adverse_heat: optional(get(value, "adverse_heat")?, read_heat_bound)?,
    };
    let captures = array(get(value, "captures")?, MAX_FUEL_CER_CAPTURES)?
        .iter()
        .map(|row| {
            fields(
                row,
                &[
                    "source",
                    "revision",
                    "revision_source",
                    "publication",
                    "publication_source",
                ],
            )?;
            Ok(RetainedCerCapture {
                source: decode_source_input(get(row, "source")?)?,
                revision: unsigned(get(row, "revision")?)?,
                revision_source: source(get(row, "revision_source")?)?,
                publication: read_availability(get(row, "publication")?)?,
                publication_source: source(get(row, "publication_source")?)?,
            })
        })
        .collect::<Result<Vec<_>, FuelInputError>>()?;
    let supporting = array(get(value, "supporting")?, MAX_FUEL_CER_CAPTURES)?
        .iter()
        .map(decode_source_input)
        .collect::<Result<Vec<_>, _>>()?;
    let input = FuelCerInput {
        spec,
        captures,
        supporting,
        decision_catalog: None,
    };
    let input = match decision_catalog {
        Some(value) => input.with_decision_catalog(value.as_str().ok_or_else(bad)?.to_owned()).map_err(|_| bad())?,
        None => input,
    };
    input.validate().map_err(|_| bad())?;
    Ok(input)
}
