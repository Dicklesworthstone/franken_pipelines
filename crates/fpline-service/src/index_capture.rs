//! Owner-installed independent annual index comparison captures (BD-078/079/092).
//! The captured oracle names existing ceiling and PCT declarations and their
//! expected results. Installing it grants no access or historical qualification.

use std::collections::BTreeMap;

use fpline_claim::FilingDecisionScope;
use fpline_envelope::JsonValue;

use crate::harvest_store::{
    CaptureError, CapturedBytes, RetainedSourceInput, decode_source_input,
    encode_source_input, retain_source_input,
};

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct IndexKnownAnswer {
    pub(crate) scope: FilingDecisionScope,
    pub(crate) index_year: i32,
    pub(crate) oracle: RetainedSourceInput,
}

impl IndexKnownAnswer {
    /// Bind an independently captured expected cohort to one configured reader
    /// scope and index year. Its bytes are interpreted only after retained-cut
    /// availability and current source rights have been verified by the service.
    pub fn from_captured(
        scope: FilingDecisionScope,
        index_year: i32,
        oracle: &CapturedBytes,
    ) -> Result<Self, CaptureError> {
        Self::new(scope, index_year, retain_source_input(oracle)?)
    }

    fn new(
        scope: FilingDecisionScope,
        index_year: i32,
        oracle: RetainedSourceInput,
    ) -> Result<Self, CaptureError> {
        if oracle.world != scope.world || !(1995..=2100).contains(&index_year) {
            return Err(CaptureError::Invalid("annual index comparison requires a matching world and supported index year"));
        }
        Ok(Self { scope, index_year, oracle })
    }

    /// The captures object for an owner-controlled deployment declaration.
    /// It contains an immutable source handle, never caller-supplied operands.
    pub fn capture_handles(&self) -> Result<JsonValue, CaptureError> {
        Ok(JsonValue::Object(BTreeMap::from([
            ("oracle".into(), encode_source_input(&self.oracle)?),
        ])))
    }

    pub(crate) fn from_handles(
        scope: FilingDecisionScope,
        index_year: i32,
        value: &JsonValue,
    ) -> Result<Self, CaptureError> {
        let invalid = || CaptureError::Invalid("invalid annual index comparison capture handles");
        let JsonValue::Object(fields) = value else { return Err(invalid()); };
        if fields.len() != 1 { return Err(invalid()); }
        Self::new(scope, index_year,
            decode_source_input(fields.get("oracle").ok_or_else(invalid)?)?)
    }
}
