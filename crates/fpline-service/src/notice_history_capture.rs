//! Owner-installed, independently captured historical multiplier rosters.
//! The capture fixes required versions and replay cuts; installing it does not
//! grant source access or qualify a known answer.
use std::collections::BTreeMap;

use fpline_claim::FilingDecisionScope;
use fpline_envelope::JsonValue;

use crate::harvest_store::{CaptureError, CapturedBytes, RetainedSourceInput,
    decode_source_input, encode_source_input, retain_source_input};

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct NoticeHistoryKnownAnswer {
    pub(crate) scope: FilingDecisionScope,
    pub(crate) manifest: RetainedSourceInput,
}

impl NoticeHistoryKnownAnswer {
    /// Retain an independent roster capture. Its contents are read only after
    /// the service checks the requested cut and current disclosure authority.
    pub fn from_captured(scope: FilingDecisionScope, manifest: &CapturedBytes)
        -> Result<Self, CaptureError> {
        Self::new(scope, retain_source_input(manifest)?)
    }

    fn new(scope: FilingDecisionScope, manifest: RetainedSourceInput) -> Result<Self, CaptureError> {
        if manifest.world != scope.world {
            return Err(CaptureError::Invalid("historical notice roster requires a matching world"));
        }
        Ok(Self { scope, manifest })
    }

    pub fn capture_handles(&self) -> Result<JsonValue, CaptureError> {
        Ok(JsonValue::Object(BTreeMap::from([
            ("manifest".into(), encode_source_input(&self.manifest)?),
        ])))
    }

    pub(crate) fn from_handles(scope: FilingDecisionScope, value: &JsonValue) -> Result<Self, CaptureError> {
        let invalid = || CaptureError::Invalid("invalid historical notice roster capture handles");
        let JsonValue::Object(fields) = value else { return Err(invalid()); };
        if fields.len() != 1 { return Err(invalid()); }
        Self::new(scope, decode_source_input(fields.get("manifest").ok_or_else(invalid)?)?)
    }
}
