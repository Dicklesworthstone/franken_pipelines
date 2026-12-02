use crate::{
    AccessBarrier, AcquisitionAction, HarvestError, OwnerDecisionScope, SourcePolicy, SourceRefusal,
    SourceRequest, SourceRoute, SourceState, catalog::Entry, url::Url,
};
use fpline_claim::{Recipient, ScopeId, ViewContext};
use fpline_registry::{AccessMethod, KeyRequirement, SourceAccess};
use std::collections::BTreeSet;

pub(super) fn check(
    entry: &Entry, state: &SourceState, endpoint: &Url, policy: &SourcePolicy,
    request: &SourceRequest, context: &ViewContext<'_>,
) -> Result<BTreeSet<ScopeId>, HarvestError> {
    let now = context.viewer.at();
    if state.cease.as_ref().is_some_and(|notice| notice.since <= now)
        || state.access.state == AccessBarrier::Blocked
    { return Err(SourceRefusal::CeaseActive.into()); }
    if state.access.state != AccessBarrier::NoneObserved
        || matches!(entry.card.access, SourceAccess::Private | SourceAccess::Walled)
        || entry.terms.access_method == AccessMethod::ManualImport
    { return Err(SourceRefusal::AccessControlPresent.into()); }
    let action = request.spec.action.ok_or_else(|| HarvestError::invalid("action", "acquisition action missing"))?;
    let mut decisions = BTreeSet::new();
    let current = state.current.as_ref().ok_or(SourceRefusal::TermsUnresolved)?;
    // A cross-host terms page needs its own catalogue/robots admission; the
    // original publisher's rules cannot authorize another host.
    if endpoint.origin != Url::parse(&current.capture.robots_url)?.origin {
        return Err(SourceRefusal::TermsUnresolved.into());
    }
    if !current.robots.allows(&endpoint.path_query)
        || crate::robots::disallowed(&entry.disallow, &endpoint.path_query)
    { return Err(SourceRefusal::RobotsDisallowed.into()); }

    if let SourceRoute::EbbArchive { operator, dataset } = &state.route {
        let decision = policy.decisions.values().find(|decision| {
            decision.world == request.spec.world && decision.validity.contains(now) && matches!(&decision.scope,
                OwnerDecisionScope::Archive { source_key, operator: admitted_operator, dataset: admitted_dataset,
                    endpoint: admitted_endpoint, actions }
                if source_key == &state.source_key && admitted_operator == operator && admitted_dataset == dataset
                    && admitted_endpoint == &endpoint.text && actions.contains(&action))
        }).ok_or(SourceRefusal::TermsUnresolved)?;
        decisions.insert(decision.id.clone());
    }

    let requires_key = entry.terms.key_requirement == KeyRequirement::Required
        || entry.card.access == SourceAccess::Keyed;
    if requires_key || request.spec.credential.is_some() {
        let key = state.key.as_ref().ok_or(SourceRefusal::AccessControlPresent)?;
        let Recipient::Principal(principal) = context.viewer.recipient() else {
            return Err(SourceRefusal::AccessControlPresent.into());
        };
        if request.spec.credential.as_ref() != Some(&key.reference) || principal != &key.principal
            || !key.validity.contains(now)
        { return Err(SourceRefusal::AccessControlPresent.into()); }
        let decision = policy.decisions.values().find(|decision| {
            decision.world == request.spec.world && decision.validity.contains(now) && matches!(&decision.scope,
                OwnerDecisionScope::Key { source_key, endpoint: allowed, key: reference }
                    if source_key == &state.source_key && allowed == &endpoint.text && reference == &key.reference)
        }).ok_or(SourceRefusal::AccessControlPresent)?;
        decisions.insert(decision.id.clone());
    }

    if state.route == SourceRoute::SecEdgar {
        let contact = state.contact.as_ref().filter(|contact| contact.validity.contains(now))
            .ok_or(SourceRefusal::TermsUnresolved)?;
        let decision = policy.decisions.values().find(|decision| {
            decision.world == request.spec.world && decision.validity.contains(now) && matches!(&decision.scope,
                OwnerDecisionScope::Contact { source_key, contact: reference }
                    if source_key == &state.source_key && reference == &contact.reference)
        }).ok_or(SourceRefusal::TermsUnresolved)?;
        decisions.insert(decision.id.clone());
    }

    // Manual registration is still an acquisition. It receives every owner,
    // grant, endpoint and access restriction above, never an offline exception.
    if action == AcquisitionAction::ManualRegister && entry.terms.access_method == AccessMethod::AuthenticatedApi {
        return Err(SourceRefusal::AccessControlPresent.into());
    }
    Ok(decisions)
}
