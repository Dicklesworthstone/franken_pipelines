//! Current disclosure for calculations over legal and filing selections.
//!
//! An earlier selected interval is not a continuing authorization grant. Domain
//! consumers retain their original selections and interpretation evidence, then
//! call this boundary for every calculation and cached projection. Restrictions
//! belong to the complete consumed query, including nonwinning corrections and
//! independently eligible ancestors, rather than only the selected payloads.

use crate::{
    ClaimError, FilingSelection, Label, LegalIntervalSelection, MAX_RECORD_ITEMS, Projected,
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
    project_regulatory_calculation(world, selections, &[], additional_sources, sender, context, materialize)
}

/// Current, all-or-nothing disclosure for a calculation that combines legal
/// interval selections with filing selections. Every retained source, including
/// influential nonwinning records and interpretation admissions, is guarded
/// before any domain diagnostic or arithmetic is evaluated.
///
/// The caller still owns matching cuts, scopes, periods and interpretation.
/// This boundary never creates a common reporting scope or continuing grant.
/// Cached domain results must call it again with the original selections. It
/// retains ContentOnly existence and the shared typed/named-output restrictions;
/// successful projection does not authorize an artifact or public export.
pub fn project_regulatory_calculation<T, E>(
    world: &WorldId,
    legal: &[&LegalIntervalSelection],
    filings: &[&FilingSelection],
    additional_sources: &[&SourceRestrictions],
    sender: &Label,
    context: &ViewContext<'_>,
    materialize: impl FnOnce() -> Result<T, E>,
) -> Result<Projected<Result<T, E>>, ClaimError>
where
    E: From<RecordError>,
{
    if legal.len().checked_add(filings.len())
        .and_then(|count| count.checked_add(additional_sources.len()))
        .is_none_or(|count| count > MAX_RECORD_ITEMS)
        || legal.iter().any(|selection| selection.world() != world)
        || filings.iter().any(|selection| &selection.scope().world != world)
    {
        return Ok(Projected::NotFound);
    }
    let sources: Vec<_> = legal.iter().map(|selection| selection.source_restrictions())
        .chain(additional_sources.iter().copied()).collect();
    // The common guard's internal digest identifies disclosure inputs, never a
    // domain result. All filing restrictions are joined there in the same guard.
    project_filing_calculation(world, filings, &sources, sender, context, materialize)
}
