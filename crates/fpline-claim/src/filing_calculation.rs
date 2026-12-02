//! Current disclosure for calculations over a pinned set of filing selections.
//!
//! A selected value is an earlier authorized projection, not a continuing grant.
//! Domain calculators retain the original opaque selections and call this guard
//! again for every projection. The complete selection lineage remains material:
//! revision, issuer-order and original-admission restrictions are included even
//! when their records did not supply the final numeric cell.
//!
//! This boundary does not combine reporting scopes, admit a mapping, qualify a
//! calculation, or validate its temporal semantics. Those checks run in the
//! lazy domain callback after all material sources pass current disclosure.

use crate::{
    ClaimError, DisclosureForm, Existence, FilingSelection, GuardedOutput, Label,
    MAX_RECORD_ITEMS, Projected, RecordError, RightsManifest, SourceRestrictions,
    ViewContext, guard,
};
use crate::record::guard_named_record;
use std::collections::BTreeSet;

// These are the same value owners already used by the public filing API. The
// reexports let domain consumers keep their declared claim/money crate edges.
pub use fpline_time::{AvailabilityTime, CivilDate, Instant, TimeInterval};
pub use fpline_units::{Digest, WorldId, hash};

/// Project one named, typed calculation only after checking every source.
///
/// `additional_sources` must include every admitted mapping, blank-value rule,
/// or other material interpretation used by the callback. `sender` includes
/// the current author's monotone taint and the domain's additional restrictions.
/// Neither parameter authenticates an external admission. The domain owner
/// still validates its exact witness, world, knowledge cut and vintage policy
/// inside `materialize` and retains those immutable inputs for later replay.
///
/// The whole operation uses ContentOnly existence. A hidden input, wrong world,
/// or exhausted aggregate bound returns NotFound without evaluating the domain
/// callback or exposing which row caused the suppression. There is no partial
/// successful calculation. Empty selections are allowed, so an all-missing
/// diagnostic can still be protected by its admitted mapping and sender label.
///
/// This is a TypedValue projection, not an archive/export API. Other disclosure
/// forms are rejected after authorization. An owning record's archive guard
/// must independently require Artifact permission for its complete body digest;
/// this helper never supplies that permission or a calculation identity.
pub fn project_filing_calculation<T, E>(
    world: &WorldId,
    selections: &[&FilingSelection],
    additional_sources: &[&SourceRestrictions],
    sender: &Label,
    context: &ViewContext<'_>,
    materialize: impl FnOnce() -> Result<T, E>,
) -> Result<Projected<Result<T, E>>, ClaimError>
where
    E: From<RecordError>,
{
    if selections.len().checked_add(additional_sources.len())
        .is_none_or(|count| count > MAX_RECORD_ITEMS)
        || selections.iter().any(|selection| &selection.scope().world != world)
    {
        return Ok(Projected::NotFound);
    }

    let sources: Vec<_> = selections.iter().map(|selection| selection.source_restrictions())
        .chain(additional_sources.iter().copied()).collect();
    let Ok(label) = Label::new(sender.restrictions().iter().cloned().chain(
        sources.iter().flat_map(|source| source.label.restrictions().iter().cloned()),
    )) else { return Ok(Projected::NotFound); };
    let Ok(rights) = RightsManifest::new(
        sources.iter().flat_map(|source| source.rights.sources().iter().copied()),
    ) else { return Ok(Projected::NotFound); };

    // This internal fingerprint identifies the authorization inputs, not a
    // CostOfService or other domain result. ContentOnly never releases it.
    let mut bytes = b"fpline.filing-calculation-disclosure/1\0".to_vec();
    bytes.extend_from_slice(&world.to_canonical_bytes());
    bytes.extend_from_slice(label.digest().as_bytes());
    bytes.extend_from_slice(hash(&rights.canonical_bytes()).as_bytes());
    let selections: BTreeSet<_> = selections.iter().map(|selection| selection.selection_digest()).collect();
    bytes.extend_from_slice(&(selections.len() as u64).to_le_bytes());
    for selection in selections { bytes.extend_from_slice(selection.as_bytes()); }

    guard(Some(GuardedOutput {
        world, label: &label, existence: &Existence::ContentOnly,
        digest: hash(&bytes), rights: &rights,
    }), context, || {
        guard_named_record(context).map_err(E::from)?;
        if context.usage.form != DisclosureForm::TypedValue {
            return Err(RecordError::Invalid("filing calculation requires TypedValue disclosure").into());
        }
        materialize()
    })
}
