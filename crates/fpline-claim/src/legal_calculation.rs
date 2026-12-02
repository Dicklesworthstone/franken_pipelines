//! Current disclosure for calculations over complete legal interval selections.
//!
//! An earlier selected interval is not a continuing authorization grant. Domain
//! consumers retain their original selections and interpretation evidence, then
//! call this boundary for every calculation and cached projection. Restrictions
//! belong to the complete consumed query, including nonwinning corrections and
//! independently eligible ancestors, rather than only the selected payloads.

use crate::{
    ClaimError, Label, LegalIntervalSelection, MAX_RECORD_ITEMS, Projected,
    RecordError, SourceRestrictions, ViewContext, project_filing_calculation,
};
use fpline_units::WorldId;

/// Materialize a named, typed calculation only after current authorization of
/// every legal selection, interpretation source and supplied sender restriction.
///
/// A foreign world or exhausted aggregate bound suppresses the complete result
/// without invoking `materialize`. Empty selections are permitted so a domain's
/// missing-input diagnostic can still be protected by its interpretation sources
/// and sender. TypedValue and named-record policy are enforced by the common
/// calculation boundary; this function does not grant artifact export.
///
/// This guard neither combines knowledge cuts nor establishes operability,
/// coverage, a rate interpretation, billing entitlement or issuer authority.
/// The domain callback validates those semantics after disclosure succeeds.
/// Retained selections must pass this guard again when a cached result is read.
pub fn project_legal_calculation<T, E>(
    world: &WorldId,
    selections: &[&LegalIntervalSelection],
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
        || selections.iter().any(|selection| selection.world() != world)
    {
        return Ok(Projected::NotFound);
    }
    let sources: Vec<_> = selections.iter().map(|selection| selection.source_restrictions())
        .chain(additional_sources.iter().copied()).collect();
    // The common guard's internal digest only identifies disclosure inputs; it
    // is never exposed under ContentOnly and is not this domain's result ID.
    project_filing_calculation(world, &[], &sources, sender, context, materialize)
}
