//! Byte-specific permission handoffs for responses unknown before acquisition.
use super::*;
use crate::{ServiceNode, SessionCredential, harvest_store::CapturedBytes};

/// Actual permission-checked captures from the governed acquisition owner.
/// Both must match the exact raw handles and completion references in the
/// FilingWrite. A prospective source identity needs an explicit read_material
/// handoff; a fetch grant never becomes permission for different source bytes.
#[derive(Clone, Copy)]
pub struct FilingMaterial<'a> {
    pub source: &'a CapturedBytes,
    pub witness: &'a CapturedBytes,
}

impl ServiceNode {
    /// Admit an extraction with its original and byte-specific source grants.
    /// Version-two events retain the exact material audits and their CELL-SRC
    /// policy references. Current rights still apply independently on every
    /// read; retained grants never authorize later disclosure by themselves.
    ///
    /// Existing version-one admissions keep their original encoding, input
    /// identity and replay semantics. An old receipt is not upgraded in place:
    /// reusing its key through this distinct handoff conflicts.
    #[allow(clippy::too_many_arguments)]
    pub fn admit_captured_filing(
        &mut self, credential: &SessionCredential, peer_uid: u32,
        scope: &FilingDecisionScope, write: &FilingWrite<'_>, material: FilingMaterial<'_>,
        registry: &Registry, context: &ViewContext<'_>,
    ) -> Result<Projected<FilingCommit>, FilingStoreError> {
        self.admit_filing_with_material(credential, peer_uid, scope, write, Some(material), registry, context)
    }
}
