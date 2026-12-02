//! Consume a pinned report from the offline RM26-6 XLSX reader.
//! The capture owner supplies the independently reviewed pins, universe,
//! exclusions, basis and source admissions. The result retains the ordinary
//! workpaper projection boundary. Reading a report never creates a gate verdict.
use crate::comparison::Workpaper as Review;
use crate::kahn::QuantileConvention;
use crate::workpaper::*;
use fpline_claim::{FilingAdmission, QueryCut, SourceSha256};
use fpline_core::{Digest, hash::hash};
use fpline_formats::json::{self, Value};
use fpline_money::Ccy;
use fpline_time::AvailabilityTime;
use fpline_units::{BasisRow, WorldId};
use std::collections::{BTreeMap, BTreeSet};

pub struct Rm26Admission {
    pub review: Review,
    /// BLAKE3 of the exact extracted JSON, including the trailing newline.
    pub report_digest: Digest,
    /// Both digests of the independently reviewed input map.
    pub map_sha256: SourceSha256,
    pub mapping_digest: Digest,
    pub source_sha256: SourceSha256,
    pub world: WorldId,
    pub cut: QueryCut,
    pub vintage: String,
    pub publication_time: AvailabilityTime,
    pub admission: FilingAdmission,
    pub sources: BTreeMap<WorkpaperSourceId, FilingAdmission>,
    pub barrel_mile_basis: BasisRow,
    /// The source owner's complete universe, including explicitly excluded CIDs.
    pub declared_cids: BTreeSet<String>,
    pub exclusions: Vec<WorkpaperRow>,
    pub quantile_convention: QuantileConvention,
}

fn invalid() -> WorkpaperError {
    WorkpaperError::InvalidSchema("RM26-6 extracted cell report")
}

fn field<'a>(value: &'a Value, name: &str) -> Result<&'a Value, WorkpaperError> {
    value.get(name).ok_or_else(invalid)
}

fn string<'a>(value: &'a Value, name: &str) -> Result<&'a str, WorkpaperError> {
    field(value, name)?.as_str().ok_or_else(invalid)
}

fn array<'a>(value: &'a Value, name: &str) -> Result<&'a [Value], WorkpaperError> {
    match field(value, name)? {
        Value::Array(items) => Ok(items),
        _ => Err(invalid()),
    }
}

fn located(value: &Value, kind: &str) -> Result<WorkbookCell, WorkpaperError> {
    if string(value, "kind")? != kind {
        return Err(invalid());
    }
    WorkbookCell::new(string(value, "sheet")?, string(value, "cell")?)
}

fn text_cell(value: &Value) -> Result<WorkbookText, WorkpaperError> {
    WorkbookText::new(located(value, "text")?, string(value, "value")?)
}

fn decimal(value: &Value) -> Result<WorkbookDecimal, WorkpaperError> {
    WorkbookDecimal::new(located(value, "number")?, string(value, "value")?)
}

fn formula(value: &Value) -> Result<WorkbookText, WorkpaperError> {
    let cached = decimal(value)?;
    if !matches!(string(value, "formula_type")?, "normal" | "shared") {
        return Err(WorkpaperError::UnsupportedFormula);
    }
    // SpreadsheetML f stores the expression without Excel's leading '='.
    WorkbookText::new(cached.cell().clone(), format!("={}", string(value, "formula")?))
}

/// Assemble the existing guarded workpaper from its actual extracted operands.
/// The independently established map and report must cover this exact source.
/// Percentile caches and answer values never enter the Kahn calculation.
pub fn admit_rm26_report(bytes: &[u8], input: Rm26Admission) -> Result<Workpaper, WorkpaperError> {
    if bytes.len() > json::MAX_BYTES || hash(bytes) != input.report_digest {
        return Err(WorkpaperError::SourceManifestMismatch);
    }
    let report = json::parse(bytes).map_err(|_| invalid())?;
    if string(&report, "schema")? != "fpline.rm26-extracted-cells/1"
        || string(&report, "accession")? != input.review.accession()
        || SourceSha256::parse_hex(string(&report, "source_sha256")?)? != input.source_sha256
        || SourceSha256::parse_hex(string(&report, "mapping_sha256")?)? != input.map_sha256
    {
        return Err(WorkpaperError::SourceManifestMismatch);
    }
    let (eligible_count, retained_count) = input.review.counts();
    let eligible = array(&report, "eligible")?;
    let retained = array(&report, "retained")?;
    if eligible.len() != eligible_count || retained.len() != retained_count
        || input.exclusions.iter().any(|row| !matches!(&row.disposition, WorkpaperDisposition::Excluded { .. }))
    {
        return Err(WorkpaperError::CohortMismatch);
    }
    let mut rows = input.exclusions;
    let mut seen = BTreeSet::new();
    for row in eligible {
        let cid = text_cell(field(row, "cid")?)?;
        if !seen.insert(cid.raw().to_owned()) {
            return Err(WorkpaperError::CohortMismatch);
        }
        let endpoint = |year, cost, mileage| -> Result<WorkpaperEndpoint, WorkpaperError> {
            Ok(WorkpaperEndpoint {
                year, cost: decimal(field(row, cost)?)?, currency: Ccy::Usd,
                barrel_miles: decimal(field(row, mileage)?)?,
                barrel_mile_basis: input.barrel_mile_basis.clone(),
            })
        };
        rows.push(WorkpaperRow { cid, disposition: WorkpaperDisposition::Eligible {
            base: endpoint(2019, "base_cost", "base_barrel_miles")?,
            end: endpoint(2024, "end_cost", "end_barrel_miles")?,
        } });
    }
    let mut included = BTreeSet::new();
    for cell in retained {
        let cid = text_cell(cell)?;
        if !seen.contains(cid.raw()) || !included.insert(cid.raw().to_owned()) {
            return Err(WorkpaperError::CohortMismatch);
        }
    }
    let answer = decimal(field(&report, "answer")?)?;
    let (sheet, a1) = match input.review {
        Review::Nopr => ("Exhibit 1", "C11"),
        Review::Final => ("Exh1", "D12"),
    };
    if answer.cell().sheet() != sheet || answer.cell().a1() != a1 {
        return Err(WorkpaperError::SourceManifestMismatch);
    }
    Workpaper::from_admitted(WorkpaperSpec {
        schema_version: WORKPAPER_SCHEMA, world: input.world, cut: input.cut,
        source_sha256: input.source_sha256, accession: input.review.accession().into(),
        vintage: input.vintage, publication_time: input.publication_time,
        admission: input.admission, mapping_digest: input.mapping_digest,
        base_year: 2019, end_year: 2024, declared_cids: input.declared_cids, rows,
        ppi: WorkpaperPpi {
            series: text_cell(field(&report, "ppi_series")?)?, base_year: 2019, end_year: 2024,
            base: decimal(field(&report, "ppi_base")?)?, end: decimal(field(&report, "ppi_end")?)?,
        },
        quantiles: WorkpaperQuantiles {
            convention: input.quantile_convention,
            lower_formula: formula(field(&report, "quantile_lower")?)?,
            upper_formula: formula(field(&report, "quantile_upper")?)?,
        },
        sources: input.sources,
    })
}
