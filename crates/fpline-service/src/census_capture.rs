//! Exact capture handles for the Page 520 known-answer replay (BD-083).
//! The operator installs one complete panel per filing decision scope. Requests
//! may name its expected oracle digest but cannot replace any input.
use std::collections::BTreeSet;

use fpline_claim::FilingDecisionScope;
use fpline_envelope::JsonValue;
use crate::harvest_store::{
    CaptureError, CapturedBytes, RetainedSourceInput, decode_source_input, encode_source_input,
    retain_source_input,
};

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Page520KnownAnswer {
    pub(crate) scope: FilingDecisionScope,
    /// Frozen filing roster, concept/linkbase mapping, D-11 tolerance, independently frozen panel.
    pub(crate) sources: [RetainedSourceInput; 4],
    #[cfg(feature = "m1")]
    pub(crate) fuel_manifest: Option<crate::fuel_manifest::handoff::Sources>,
}

impl Page520KnownAnswer {
    pub fn from_captured(scope: FilingDecisionScope, snapshot: &CapturedBytes, linkbase: &CapturedBytes,
        tolerance: &CapturedBytes, oracle: &CapturedBytes) -> Result<Self, CaptureError> {
        Self::new(scope, [retain_source_input(snapshot)?, retain_source_input(linkbase)?,
            retain_source_input(tolerance)?, retain_source_input(oracle)?])
    }

    fn new(scope: FilingDecisionScope, sources: [RetainedSourceInput; 4]) -> Result<Self, CaptureError> {
        if sources.iter().any(|source| source.world != scope.world)
            || sources.iter().map(|source| source.raw.source_sha256).collect::<BTreeSet<_>>().len() != 4 {
            return Err(CaptureError::Invalid("Page 520 requires four distinct captures in its decision world"));
        }
        Ok(Self { scope, sources,
            #[cfg(feature = "m1")]
            fuel_manifest: None,
        })
    }

    /// Attach a private BD-314 review and precisely the exports it references.
    /// Nothing in a prover request can select or replace these captures.
    #[cfg(feature = "m1")]
    pub fn with_fuel_manifest(self, review: &CapturedBytes, tolerances: &CapturedBytes,
        exports: &[&CapturedBytes]) -> Result<Self, CaptureError> {
        self.attach(crate::fuel_manifest::handoff::Sources::capture(review, tolerances, exports)?)
    }

    #[cfg(feature = "m1")]
    fn attach(mut self, evidence: crate::fuel_manifest::handoff::Sources) -> Result<Self, CaptureError> {
        let mut seen = BTreeSet::new();
        if self.fuel_manifest.is_some() || self.sources.iter().chain(evidence.inputs())
            .any(|source| source.world != self.scope.world || !seen.insert(source.raw.source_sha256)) {
            return Err(CaptureError::Invalid("fuel review requires distinct captures in the filing world"));
        }
        self.fuel_manifest = Some(evidence);
        Ok(self)
    }

    /// Value of the captures object in an owner-installed deployment declaration.
    pub fn capture_handles(&self) -> Result<JsonValue, CaptureError> {
        let names = ["snapshot", "linkbase", "tolerance", "oracle"];
        let mut fields = std::collections::BTreeMap::new();
        for (name, source) in names.into_iter().zip(&self.sources) {
            fields.insert(name.into(), encode_source_input(source)?);
        }
        #[cfg(feature = "m1")]
        if let Some(review) = &self.fuel_manifest {
            fields.insert("fuel_manifest".into(), review.handles()?);
        }
        Ok(JsonValue::Object(fields))
    }

    pub(crate) fn from_handles(scope: FilingDecisionScope, value: &JsonValue) -> Result<Self, CaptureError> {
        let invalid = || CaptureError::Invalid("invalid Page 520 capture handles");
        let JsonValue::Object(fields) = value else { return Err(invalid()); };
        let source = |name: &str| decode_source_input(fields.get(name).ok_or_else(invalid)?);
        let panel = Self::new(scope, [source("snapshot")?, source("linkbase")?, source("tolerance")?, source("oracle")?])?;
        #[cfg(feature = "m1")]
        if let Some(value) = fields.get("fuel_manifest") {
            if fields.len() != 5 { return Err(invalid()); }
            return panel.attach(crate::fuel_manifest::handoff::Sources::decode(value)?);
        }
        if fields.len() != 4 { return Err(invalid()); }
        Ok(panel)
    }
}
