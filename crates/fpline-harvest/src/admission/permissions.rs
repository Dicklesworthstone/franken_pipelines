use super::CheckedPermission;
use crate::{
    BoundSource, HarvestError, OwnerDecisionScope, SourceOperation, SourcePolicy, SourceRefusal,
    SourceRequest, catalog, url::Url,
};
use fpline_claim::{
    DisclosurePolicy, DisclosureUse, Existence, GuardedOutput, Label, Projected, RightsManifest, ScopeId,
    ViewContext, guard,
};
use fpline_registry::{AccessOperation, LicenceClass};
use fpline_time::Instant;
use std::collections::BTreeMap;

pub(super) fn check(
    entry: &catalog::Entry, source: &BoundSource, endpoint: &Url, policy: &SourcePolicy,
    request: &SourceRequest, context: &ViewContext<'_>,
) -> Result<CheckedPermission, HarvestError> {
    let used = context.usage.sources.get(&source.rights()).ok_or(SourceRefusal::GrantConditionsExceeded)?;
    let candidates = policy.permissions.get(&source.rights()).ok_or(SourceRefusal::GrantConditionsExceeded)?;
    for permission in candidates {
        if permission.operation != request.spec.operation || permission.source.source_key() != source.source_key()
            || !catalog::within(source.artifact_scope(), permission.source.artifact_scope())
            || permission.output_licence.as_ref().is_some_and(|required| Some(required) != request.spec.output_licence.as_ref())
        { continue; }
        let grant = &entry.terms.grants[permission.registry_grant];
        if !legacy_operation(grant.operation, request.spec.operation)
            || !catalog::within(source.artifact_scope(), &grant.scope)
            || context.viewer.at() >= catalog::instant(grant.expires_at.as_str())?
            // An owner ruling alone cannot manufacture rights-holder permission.
            || !entry.terms.permission_refs.contains(&grant.permission_ref)
        { continue; }
        if source.rights() == request.spec.primary.rights() && request.spec.operation == SourceOperation::Acquire
            && !permission.endpoints.contains(&endpoint.text)
        { continue; }
        if entry.terms.licence_class == LicenceClass::L2 && request.spec.operation == SourceOperation::Publish
            && permission.output_licence.is_none()
        { continue; }
        let registry_conditions = catalog::conditions(entry, permission.registry_grant)?;
        if !registry_conditions.keys().all(|id| permission.rights.required_conditions.contains(id)) { continue; }

        // Apply the existing rights engine again with only this exact-operation
        // grant. The outer guard already checked the complete actual current
        // policy, all material inputs, world labels and confidentiality.
        let narrowed = DisclosurePolicy::new(policy.pin.epoch,
            vec![(permission.rights.world.clone(), Label::public())], Vec::new(), vec![permission.rights.clone()])?;
        let usage = DisclosureUse { venue: context.usage.venue.clone(), form: context.usage.form,
            sources: BTreeMap::from([(source.rights(), used.clone())]) };
        let narrowed_context = ViewContext { viewer: context.viewer, policy: &narrowed, usage: &usage };
        let manifest = RightsManifest::new([source.rights()])?;
        let allowed = guard(Some(GuardedOutput {
            world: &request.spec.world, label: &Label::public(), existence: &Existence::ContentOnly,
            digest: request.digest, rights: &manifest,
        }), &narrowed_context, || ());
        if !matches!(allowed, Ok(Projected::Visible(()))) { continue; }
        let satisfied_conditions = permission.rights.required_conditions.iter()
            .map(|id| used.conditions.get(id).copied().map(|digest| (id.clone(), digest)))
            .collect::<Option<BTreeMap<_, _>>>()
            .ok_or(SourceRefusal::GrantConditionsExceeded)?;
        return Ok(CheckedPermission {
            source: source.rights(), permission: permission.rights.id.clone(), permission_evidence: permission.evidence,
            permission_ref: grant.permission_ref.clone(), registry_grant: permission.registry_grant,
            registry_conditions, satisfied_conditions, output_licence: permission.output_licence.clone(),
        });
    }
    Err(SourceRefusal::GrantConditionsExceeded.into())
}

/// The legacy schema's broad operations are only upper bounds. Every accepted
/// use ALSO needs the exact seven-way permission and actual current rights.
fn legacy_operation(registered: AccessOperation, requested: SourceOperation) -> bool {
    match requested {
        SourceOperation::Acquire => registered == AccessOperation::Fetch,
        SourceOperation::FitInternal => matches!(registered, AccessOperation::Derive | AccessOperation::Train),
        SourceOperation::TransferToModelProvider | SourceOperation::ObservationDelivery
        | SourceOperation::Debrief | SourceOperation::ReplayOpen | SourceOperation::Publish =>
            registered == AccessOperation::Redistribute,
    }
}

pub(super) fn publication_decision(
    source: &BoundSource, policy: &SourcePolicy, request: &SourceRequest, now: Instant,
) -> Option<ScopeId> {
    policy.decisions.values().find_map(|decision| {
        if decision.world != request.spec.world || !decision.validity.contains(now) { return None; }
        match &decision.scope {
            OwnerDecisionScope::Publication { source_key, artifact_scope, operation, output_licence }
                if source_key == source.source_key() && catalog::within(source.artifact_scope(), artifact_scope)
                    && *operation == request.spec.operation && output_licence == &request.spec.output_licence =>
                Some(decision.id.clone()),
            _ => None,
        }
    })
}
