//! Consume a pinned report from the offline RM26-6 XLSX reader.
//! The capture owner supplies the independently reviewed pins, universe,
//! exclusions, basis and source admissions. The result retains the ordinary
//! workpaper projection boundary. Reading a report never creates a gate verdict.
use crate::comparison::Workpaper as Review;
use crate::canonical::Encoder;
use crate::kahn::QuantileConvention;
use crate::oracle::{self, MAX_ERROR_PP, NumericComparison, OracleError};
use crate::workpaper::*;
use fpline_claim::{FilingAdmission, QueryCut, SourceSha256};
use fpline_core::{Digest, hash::hash};
use fpline_formats::json::{self, Value};
use fpline_money::Ccy;
use fpline_time::AvailabilityTime;
use fpline_units::{BasisRow, Rational, WorldId};
use std::{collections::{BTreeMap, BTreeSet}, sync::Arc};

mod percentile;
pub use percentile::{CacheResidual, CapturedGrowthComparison, CapturedPercentileComparison,
    PercentileCohortComparison, PercentileReplay};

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
    let mut growth = BTreeMap::new();
    let mut growth_cells = BTreeSet::new();
    let mut operand_cells = BTreeSet::new();
    for row in eligible {
        let cid = text_cell(field(row, "cid")?)?;
        if !seen.insert(cid.raw().to_owned()) {
            return Err(WorkpaperError::CohortMismatch);
        }
        operand_cells.insert(cid.cell().clone());
        for role in ["base_cost", "base_barrel_miles", "end_cost", "end_barrel_miles"] {
            operand_cells.insert(located(field(row, role)?, "number")?);
        }
        if let Some(value) = row.get("growth") {
            let value = decimal(value)?;
            if !growth_cells.insert(value.cell().clone()) {
                return Err(WorkpaperError::CohortMismatch);
            }
            growth.insert(cid.raw().to_owned(), value);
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
    for role in ["ppi_base", "ppi_end", "quantile_lower", "quantile_upper", "answer"] {
        operand_cells.insert(located(field(&report, role)?, "number")?);
    }
    operand_cells.insert(located(field(&report, "ppi_series")?, "text")?);
    if (!growth.is_empty() && growth.len() != eligible.len())
        || !growth_cells.is_disjoint(&operand_cells)
    {
        return Err(WorkpaperError::InvalidSchema("complete distinct eligible growth cell map"));
    }
    let mut included = BTreeMap::new();
    for cell in retained {
        let cid = text_cell(cell)?;
        if !seen.contains(cid.raw()) || included.insert(cid.raw().to_owned(), cid).is_some() {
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
    let answer_unit = match report.get("answer_unit").map(Value::as_str) {
        None => None,
        Some(Some("fraction")) => Some(AnswerUnit::Fraction),
        Some(Some("percentage_points")) => Some(AnswerUnit::PercentagePoints),
        _ => return Err(WorkpaperError::InvalidSchema("RM26-6 answer unit")),
    };
    let mut workpaper = Workpaper::from_admitted(WorkpaperSpec {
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
    })?;
    workpaper.captured_outputs = Some(Arc::new(CapturedOutputs {
        report_digest: input.report_digest,
        retained: included,
        answer,
        answer_unit,
        growth: if growth.is_empty() { None } else { Some(growth) },
        lower_quantile: decimal(field(&report, "quantile_lower")?)?,
        upper_quantile: decimal(field(&report, "quantile_upper")?)?,
    }));
    Ok(workpaper)
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum AnswerUnit {
    Fraction,
    PercentagePoints,
}

/// Observations from the workbook's output tables. Only authorized views can
/// open them. The Kahn kernel receives none of these fields.
pub(crate) struct CapturedOutputs {
    pub(crate) report_digest: Digest,
    retained: BTreeMap<String, WorkbookText>,
    answer: WorkbookDecimal,
    answer_unit: Option<AnswerUnit>,
    growth: Option<BTreeMap<String, WorkbookDecimal>>,
    lower_quantile: WorkbookDecimal,
    upper_quantile: WorkbookDecimal,
}

#[derive(Debug)]
pub struct Rm26Replay<'a> {
    pub report_digest: Digest,
    /// Located retained CID cells, including their source spellings.
    pub workbook_retained: &'a BTreeMap<String, WorkbookText>,
    pub workbook_answer: &'a WorkbookDecimal,
    pub answer_unit: Option<AnswerUnit>,
    /// CIDs in the workbook retained set but absent from the calculation.
    pub missing: BTreeSet<String>,
    /// CIDs retained by the calculation but absent from the workbook table.
    pub unexpected: BTreeSet<String>,
    /// Formula-cohort evidence and report-only cached growth/percentile residuals.
    pub percentiles: PercentileReplay<'a>,
    pub answer_comparison: AnswerComparison,
    pub fingerprint: Digest,
}

#[derive(Debug)]
#[allow(clippy::large_enum_variant)]
pub enum AnswerComparison {
    RetainedSetMismatch,
    MissingAnswerUnit,
    Compared(NumericComparison),
}

impl Rm26Replay<'_> {
    /// Retained-set and answer agreement after proving the mapped eligible
    /// growth-cell cohort equals both source percentile ranges. Intermediate
    /// cache residuals are report-only, with no assumed rounding tolerance.
    pub fn agrees(&self) -> bool {
        self.percentiles.cohort_matches()
            && matches!(&self.answer_comparison, AnswerComparison::Compared(number)
            if number.within_tolerance()
            && number.observed_display().value == number.expected_display().value)
    }
}

impl WorkpaperView {
    /// Check the calculated selection against the mapped workbook rows before
    /// evaluating its cached answer. Legacy maps without a unit support the
    /// membership comparison. Missing growth-cell mappings leave percentile
    /// cohort evidence incomplete even when the final answer agrees. Workpapers
    /// supplied without a report return None.
    pub fn compare_captured_outputs(&self) -> Result<Option<Rm26Replay<'_>>, OracleError> {
        let Some(outputs) = &self.captured_outputs else { return Ok(None); };
        let calculated: BTreeSet<_> = self.receipt().rows().iter()
            .filter(|row| row.retained()).map(|row| row.row().cid()).collect();
        let recorded: BTreeSet<_> = outputs.retained.keys().map(String::as_str).collect();
        let missing: BTreeSet<_> = recorded.difference(&calculated).map(|s| (*s).to_owned()).collect();
        let unexpected: BTreeSet<_> = calculated.difference(&recorded).map(|s| (*s).to_owned()).collect();
        let answer_comparison = if !missing.is_empty() || !unexpected.is_empty() {
            AnswerComparison::RetainedSetMismatch
        } else if let Some(unit) = outputs.answer_unit {
            let answer = outputs.answer.value();
            let expected_pp = match unit {
                AnswerUnit::Fraction => answer.checked_mul(Rational::from_integer(100))?,
                AnswerUnit::PercentagePoints => answer,
            };
            AnswerComparison::Compared(oracle::compare_number(
                self.receipt().differential_pp(), expected_pp, MAX_ERROR_PP,
            )?)
        } else {
            AnswerComparison::MissingAnswerUnit
        };
        let mut fingerprint = Encoder::new(b"fpline-ratebase/rm26-captured-output-replay/v1");
        fingerprint.digest(self.fingerprint());
        fingerprint.digest(hash(include_bytes!("capture.rs")));
        fingerprint.digest(hash(include_bytes!("capture/percentile.rs")));
        fingerprint.digest(oracle::function_digest());
        Ok(Some(Rm26Replay {
            report_digest: outputs.report_digest, workbook_retained: &outputs.retained,
            workbook_answer: &outputs.answer, answer_unit: outputs.answer_unit, missing,
            unexpected, percentiles: percentile::compare(self, outputs),
            answer_comparison, fingerprint: fingerprint.finish(),
        }))
    }
}
