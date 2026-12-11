use super::{RevenueBasisBinding, RevenueCosError, RevenueCosMapping, mapping::movement_interval};
use fpline_claim::{Issuer, LegalFactId, LegalIntervalSelection, LegalKind, LegalPayloadView, LegalStatus, RecordError};
use fpline_claim::rate_basis::{RateBasisAuthorityStatus, RateBasisDisposition, RateBasisSourceDigest};
use std::collections::{BTreeMap, BTreeSet};

pub(super) fn validate(
    binding: &RevenueBasisBinding, sources: &[LegalIntervalSelection], mapping: &RevenueCosMapping,
) -> Result<(), RevenueCosError> {
    let handoff = &binding.handoff;
    let supported = matches!(handoff.disposition(), RateBasisDisposition::Supported(_));
    if supported && sources.is_empty() { return Err(RevenueCosError::RateBasisJoinMissing); }
    let span = movement_interval(handoff.movement())?;
    let mut selected = BTreeMap::new();
    for source in sources {
        if source.world() != handoff.world() || source.cut() != &mapping.spec().legal_cut || source.interval() != span {
            return Err(RevenueCosError::SupportMismatch("basis legal world, cut or interval"));
        }
        for segment in source.segments() {
            let view = segment.view();
            if !matches!(view.kind(), LegalKind::TariffRecord | LegalKind::RateComponent
                | LegalKind::ContractTerm | LegalKind::Settlement | LegalKind::Order) {
                return Err(RevenueCosError::SupportMismatch("basis legal source kind"));
            }
            let issuer_matches = match view.issuer() {
                Issuer::Transporter(cid) => cid.as_str() == handoff.movement().carrier,
                Issuer::ContractParties(parties) => parties.iter().any(|cid| cid.as_str() == handoff.movement().carrier),
                Issuer::Ferc => true,
                _ => false,
            };
            if !issuer_matches { return Err(RevenueCosError::SupportMismatch("basis legal issuer")); }
            if supported && !view.status().operative() { return Err(RecordError::LegalStatusInsufficient.into()); }
            let witness = view.status_witness()?.receipt;
            if let Some((_, previous)) = selected.insert(view.id(), (view, witness))
                && previous != witness { return Err(RevenueCosError::Conflicted); }
        }
    }
    let mut cited = BTreeSet::new();
    let mut bound_clauses = BTreeSet::new();
    for evidence in handoff.evidence() {
        let Some(authority) = &evidence.authority else {
            // Unresolved evidence can be retained without a usable authority;
            // it cannot support confirmed revenue coverage.
            if supported { return Err(RevenueCosError::RateBasisJoinMissing); }
            continue;
        };
        let id = LegalFactId::parse(authority.fact.as_str())
            .map_err(|_| RevenueCosError::RateBasisJoinMissing)?;
        let (view, witness) = selected.get(&id).ok_or(RevenueCosError::RateBasisJoinMissing)?;
        let status_matches = match authority.status {
            RateBasisAuthorityStatus::Operative => view.status().operative(),
            RateBasisAuthorityStatus::Filed => view.status() == LegalStatus::Filed,
            RateBasisAuthorityStatus::Proposed => false,
        };
        if !status_matches || (supported && authority.status != RateBasisAuthorityStatus::Operative) {
            return Err(RecordError::LegalStatusInsufficient.into());
        }
        if evidence.source_vintage != view.instrument().version.as_str()
            || evidence.locator.as_deref() != Some(view.instrument().locator.as_str())
            || *witness != evidence.receipt_digest {
            return Err(RevenueCosError::SupportMismatch("basis vintage, locator or selected witness"));
        }
        let source_matches = match &evidence.source_digest {
            RateBasisSourceDigest::Sha256(bytes) => view.provenance().sources.iter().any(|source| source.as_bytes() == bytes),
            RateBasisSourceDigest::Blake3(digest) => *digest == view.id().digest(),
        };
        if !source_matches { return Err(RevenueCosError::SourceOutsideMapping); }
        let clause_index = binding.clauses.binary_search_by(|clause|
            clause.fact.cmp(&id).then_with(|| clause.clause.cmp(&authority.clause)))
            .map_err(|_| RevenueCosError::RateBasisJoinMissing)?;
        let clause = &binding.clauses[clause_index];
        if !matches!(view.payload(), LegalPayloadView::Clause { locator, text_sha256 }
            if locator == &clause.locator && text_sha256 == &clause.text_sha256) {
            return Err(RevenueCosError::SupportMismatch("basis exact clause payload"));
        }
        cited.insert(id);
        bound_clauses.insert((clause.fact, clause.clause.clone()));
    }
    if selected.keys().any(|id| !cited.contains(id))
        || binding.clauses.iter().any(|clause| !bound_clauses.contains(&(clause.fact, clause.clause.clone()))) {
        return Err(RevenueCosError::RateBasisJoinMissing);
    }
    Ok(())
}
