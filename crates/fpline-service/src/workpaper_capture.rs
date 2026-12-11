//! Owner-installed exact captures for the two RM26-6 workpaper comparisons.
//! Pins bind the original CELL-SRC cut, source admissions and independent
//! expectations. Neither installing them nor matching them qualifies a gate.
use std::collections::{BTreeMap, BTreeSet};

use fpline_claim::{FilingDecisionScope, QueryCut};
use fpline_core::Digest;
use fpline_envelope::JsonValue;
use fpline_ratebase::{comparison::Workpaper as Review, oracle::KahnOracle};

use crate::fuel_inputs::codec::atoms;
use crate::harvest_store::{
    CaptureError, CapturedBytes, RetainedSourceInput, decode_source_input,
    encode_source_input, retain_source_input,
};

/// A fixed source-owner declaration. Request callers can select its review;
/// they cannot supply amounts, a different original cut or replacement pins.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct WorkpaperKnownAnswer {
    pub(crate) scope: FilingDecisionScope,
    pub(crate) review: Review,
    pub(crate) cut: QueryCut,
    pub(crate) workpaper_pin: Digest,
    pub(crate) oracle_pin: Digest,
    /// Original workbook, reviewed cell map, extracted report, tolerance, oracle.
    pub(crate) sources: [RetainedSourceInput; 5],
}

impl WorkpaperKnownAnswer {
    /// Install separately reviewed pins after the original source cut exists.
    /// Keeping both pins outside the captured oracle avoids a circular identity:
    /// the original anchor itself includes that oracle's governed acquisition.
    #[allow(clippy::too_many_arguments)]
    pub fn from_captured(scope: FilingDecisionScope, review: Review, cut: QueryCut,
        workpaper_pin: Digest, oracle_pin: Digest, workbook: &CapturedBytes,
        mapping: &CapturedBytes, report: &CapturedBytes, tolerance: &CapturedBytes,
        oracle: &CapturedBytes) -> Result<Self, CaptureError> {
        Self::new(scope, review, cut, workpaper_pin, oracle_pin,
            [retain_source_input(workbook)?, retain_source_input(mapping)?,
                retain_source_input(report)?, retain_source_input(tolerance)?,
                retain_source_input(oracle)?])
    }

    fn new(scope: FilingDecisionScope, review: Review, cut: QueryCut,
        workpaper_pin: Digest, oracle_pin: Digest, sources: [RetainedSourceInput; 5])
        -> Result<Self, CaptureError> {
        if sources.iter().any(|source| source.world != scope.world)
            || sources.iter().map(|source| source.raw.source_sha256).collect::<BTreeSet<_>>().len() != 5
            || [workpaper_pin, oracle_pin].iter().any(|pin| pin.as_bytes() == &[0; 32]) {
            return Err(CaptureError::Invalid("RM26 requires five distinct captures and nonzero owner pins"));
        }
        Ok(Self { scope, review, cut, workpaper_pin, oracle_pin, sources })
    }

    /// Prepare immutable source-binding metadata for owner review. This validates
    /// captures and independent declarations but performs no Kahn calculation and
    /// derives no expected operand, cohort or answer from a candidate result.
    /// The owner must freeze and install the returned pins separately. This is
    /// not a retained-ledger, current-permission or physical-XLSX verification.
    #[allow(clippy::too_many_arguments)]
    pub fn binding_pins(scope: &FilingDecisionScope, review: Review, cut: &QueryCut,
        workbook: &CapturedBytes, mapping: &CapturedBytes, report: &CapturedBytes,
        tolerance: &CapturedBytes, oracle: &CapturedBytes) -> Result<(Digest, Digest), CaptureError> {
        let captures = [workbook, mapping, report, tolerance, oracle];
        let retained = captures.map(retain_source_input).into_iter().collect::<Result<Vec<_>, _>>()?;
        let sources: [RetainedSourceInput; 5] = retained.try_into()
            .map_err(|_| CaptureError::Invalid("invalid RM26 source bundle"))?;
        if sources.iter().any(|source| source.world != scope.world)
            || sources.iter().map(|source| source.raw.source_sha256).collect::<BTreeSet<_>>().len() != 5 {
            return Err(CaptureError::Invalid("RM26 requires five distinct captures in its decision world"));
        }
        let admissions = captures.map(|capture| capture.admission().clone());
        let payloads = captures.map(CapturedBytes::bytes);
        let (workpaper, expected) = crate::workpaper_inputs::assemble(scope, review, cut,
            &sources, payloads, &admissions, None)
            .ok_or(CaptureError::Invalid("invalid RM26 source-owner declarations"))?;
        let pin = KahnOracle::content_digest(&expected)
            .map_err(|_| CaptureError::Invalid("invalid RM26 independent oracle"))?;
        Ok((workpaper.identity().content_digest, pin))
    }

    pub fn capture_handles(&self) -> Result<JsonValue, CaptureError> {
        let mut fields = BTreeMap::from([
            ("cut".into(), atoms::cut(&self.cut)),
            ("workpaper_pin".into(), JsonValue::string(self.workpaper_pin.to_string())),
            ("oracle_pin".into(), JsonValue::string(self.oracle_pin.to_string())),
        ]);
        for (name, source) in ["workbook", "mapping", "report", "tolerance", "oracle"]
            .into_iter().zip(&self.sources) {
            fields.insert(name.into(), encode_source_input(source)?);
        }
        Ok(JsonValue::Object(fields))
    }

    pub(crate) fn from_handles(scope: FilingDecisionScope, review: Review, value: &JsonValue)
        -> Result<Self, CaptureError> {
        let invalid = || CaptureError::Invalid("invalid RM26 capture handles");
        atoms::fields(value, &["cut", "workpaper_pin", "oracle_pin", "workbook", "mapping", "report", "tolerance", "oracle"])
            .map_err(|_| invalid())?;
        let get = |name: &str| value.get(name).ok_or_else(invalid);
        let source = |name: &str| decode_source_input(get(name)?);
        Self::new(scope, review, atoms::read_cut(get("cut")?).map_err(|_| invalid())?,
            atoms::digest(get("workpaper_pin")?).map_err(|_| invalid())?,
            atoms::digest(get("oracle_pin")?).map_err(|_| invalid())?,
            [source("workbook")?, source("mapping")?, source("report")?, source("tolerance")?, source("oracle")?])
    }
}
