mod acquisition;
mod permissions;

use crate::{
    BoundSource, CatalogPin, HarvestError, SourceCatalog, SourceOperation, SourcePolicy, SourcePolicyPin,
    SourceRefusal, SourceRequest, SourceState, catalog,
};
use fpline_claim::{
    ClaimError, DisclosureForm, DisclosureVenue, Existence, GuardedOutput, Label, Projected, Recipient,
    Restriction, RightsManifest, ScopeId, SourceRights, ViewContext, check_ingest_label, guard,
};
use fpline_core::{Digest, WorldId};
use fpline_registry::{AutomatedAccess, LicenceClass};
use fpline_time::Instant;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CheckedPermission {
    pub source: SourceRights,
    pub permission: ScopeId,
    pub permission_evidence: Digest,
    pub permission_ref: String,
    pub registry_grant: usize,
    pub registry_conditions: BTreeMap<ScopeId, String>,
    pub satisfied_conditions: BTreeMap<ScopeId, Digest>,
    pub output_licence: Option<ScopeId>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AdmissionData {
    pub catalog: CatalogPin,
    pub source_policy: SourcePolicyPin,
    pub disclosure_epoch: u64,
    pub disclosure_policy: Digest,
    pub disclosure_use: Digest,
    pub request: Digest,
    pub checked_at: Instant,
    pub world: WorldId,
    pub source_key: String,
    pub endpoint: String,
    pub operation: SourceOperation,
    pub permissions: Vec<CheckedPermission>,
    pub owner_decisions: Vec<ScopeId>,
    pub attributions: Vec<String>,
    pub sources: Vec<BoundSource>,
    pub rights: RightsManifest,
    pub label: Label,
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AdmissionView {
    pub data: AdmissionData,
    pub fingerprint: Digest,
}
/// Historical policy replay is a different result from a current request check.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct HistoricalAdmissionView { pub original: AdmissionView }

/// Necessary admission predicates over one exact request. This is not a
/// dispatch capability, acquisition receipt or proof that any request occurred.
#[derive(Clone)]
pub struct SourceAdmission {
    request: SourceRequest,
    view: AdmissionView,
}
impl std::fmt::Debug for SourceAdmission {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.debug_struct("SourceAdmission").finish_non_exhaustive()
    }
}
impl SourceCatalog {
    pub fn admit(
        &self, request: &SourceRequest, current: &SourcePolicy, context: &ViewContext<'_>,
    ) -> Result<Projected<Result<SourceAdmission, HarvestError>>, ClaimError> {
        self.guard_request(request, current, context, None, |label| {
            let view = self.evaluate(request, current, context, label)?;
            Ok(SourceAdmission { request: request.clone(), view })
        })
    }

    pub(crate) fn guard_request<T>(
        &self, request: &SourceRequest, policy: &SourcePolicy, context: &ViewContext<'_>,
        retained: Option<&Label>, calculate: impl FnOnce(&Label) -> Result<T, HarvestError>,
    ) -> Result<Projected<Result<T, HarvestError>>, ClaimError> {
        let mut label = request.spec.sender.clone();
        if let Some(retained) = retained {
            let Ok(joined) = label.join(retained) else { return Ok(Projected::NotFound); };
            label = joined;
        }
        for source in request.sources.values() {
            let Some(state) = policy.states.get(source.source_key()) else { return Ok(Projected::NotFound); };
            let Ok(joined) = label.join(&state.label) else { return Ok(Projected::NotFound); };
            label = joined;
        }
        if let Some(document) = &request.document
            && !document.visible(&label, context)?
        {
            return Ok(Projected::NotFound);
        }
        guard(Some(GuardedOutput {
            world: &request.spec.world, label: &label, existence: &Existence::ContentOnly,
            digest: request.digest, rights: &request.manifest,
        }), context, || calculate(&label))
    }

    pub(crate) fn evaluate(
        &self, request: &SourceRequest, policy: &SourcePolicy, context: &ViewContext<'_>, label: &Label,
    ) -> Result<AdmissionView, HarvestError> {
        if policy.catalog != self.pin { return Err(SourceRefusal::TermsUnresolved.into()); }
        if context.usage.sources.keys().copied().collect::<BTreeSet<_>>() != *request.manifest.sources() {
            return Err(SourceRefusal::GrantConditionsExceeded.into());
        }
        operation_context(request.spec.operation, context)?;
        let now = context.viewer.at();
        let endpoint = request.endpoint(self)?;
        let mut attributions = BTreeSet::new();
        let mut owner_decisions = BTreeSet::new();
        for source in request.sources.values() {
            let entry = self.bound_entry(source)?;
            let state = policy.states.get(source.source_key()).ok_or(SourceRefusal::TermsUnresolved)?;
            current_terms(entry, state, now)?;
            if !entry.terms.attribution.is_empty() { attributions.insert(entry.terms.attribution.clone()); }
            if request.spec.operation == SourceOperation::Publish
                && matches!(entry.terms.licence_class, LicenceClass::L2 | LicenceClass::L3)
            {
                let decision = permissions::publication_decision(source, policy, request, now)
                    .ok_or(SourceRefusal::GrantConditionsExceeded)?;
                owner_decisions.insert(decision);
            }
        }
        if request.spec.operation == SourceOperation::Acquire {
            check_ingest_label(label)?;
            if label.restrictions().contains(&Restriction::Ssi) {
                return Err(SourceRefusal::RestrictedClass.into());
            }
            if matches!(&request.spec.world, WorldId::Sim { .. }) { return Err(SourceRefusal::WorldMismatch.into()); }
            let entry = self.bound_entry(&request.spec.primary)?;
            let state = policy.states.get(request.spec.primary.source_key()).ok_or(SourceRefusal::TermsUnresolved)?;
            owner_decisions.extend(acquisition::check(entry, state, &endpoint, policy, request, context)?);
        }
        let mut checked = Vec::new();
        for source in request.sources.values() {
            checked.push(permissions::check(self.bound_entry(source)?, source, &endpoint, policy, request, context)?);
        }
        let data = AdmissionData {
            catalog: self.pin, source_policy: policy.pin, disclosure_epoch: context.policy.epoch(),
            disclosure_policy: context.policy.digest(), disclosure_use: crate::identity::context(context)?,
            request: request.digest, checked_at: now, world: request.spec.world.clone(),
            source_key: request.spec.primary.source_key().to_owned(), endpoint: endpoint.text,
            operation: request.spec.operation, permissions: checked, owner_decisions: owner_decisions.into_iter().collect(),
            attributions: attributions.into_iter().collect(), sources: request.sources.values().cloned().collect(),
            rights: request.manifest.clone(), label: label.clone(),
        };
        let fingerprint = crate::identity::admission(&data)?;
        Ok(AdmissionView { data, fingerprint })
    }
}
impl SourceAdmission {
    pub(crate) const fn view_ref(&self) -> &AdmissionView {
        &self.view
    }

    /// Recheck age, expiry, current rights, policy and catalogue pins. Even an
    /// equally permissive changed policy requires preparing a new request.
    pub fn project(
        &self, catalog: &SourceCatalog, current: &SourcePolicy, context: &ViewContext<'_>,
    ) -> Result<Projected<Result<AdmissionView, HarvestError>>, ClaimError> {
        catalog.guard_request(&self.request, current, context, Some(&self.view.data.label), |label| {
            if current.pin != self.view.data.source_policy || catalog.pin != self.view.data.catalog
                || context.policy.epoch() != self.view.data.disclosure_epoch
                || context.policy.digest() != self.view.data.disclosure_policy
                || crate::identity::context(context)? != self.view.data.disclosure_use
            { return Err(SourceRefusal::TermsUnresolved.into()); }
            catalog.evaluate(&self.request, current, context, label)
        })
    }

    /// Recompute the original decision using its original admitted snapshots.
    /// The separate current context authorizes disclosure of that historical
    /// metadata record. It does not open source or derived material; that needs a
    /// fresh `admit` with `SourceOperation::ReplayOpen` and current source policy.
    /// Historical terms never become a current dispatch permission.
    pub fn replay(
        &self, catalog: &SourceCatalog, original: &SourcePolicy,
        original_context: &ViewContext<'_>, current_context: &ViewContext<'_>,
    ) -> Result<Projected<Result<HistoricalAdmissionView, HarvestError>>, ClaimError> {
        catalog.guard_request(&self.request, original, current_context, Some(&self.view.data.label), |_| {
            if original.pin != self.view.data.source_policy || catalog.pin != self.view.data.catalog
                || original_context.viewer.at() != self.view.data.checked_at
                || original_context.policy.epoch() != self.view.data.disclosure_epoch
                || original_context.policy.digest() != self.view.data.disclosure_policy
                || crate::identity::context(original_context)? != self.view.data.disclosure_use
            { return Err(HarvestError::invalid("replay", "original catalogue, policy, requester or use pin differs")); }
            let replay = catalog.evaluate(&self.request, original, original_context, &self.view.data.label)?;
            if replay != self.view { return Err(HarvestError::invalid("replay", "decision no longer reproduces exactly")); }
            Ok(HistoricalAdmissionView { original: replay })
        })
    }
}

fn operation_context(operation: SourceOperation, context: &ViewContext<'_>) -> Result<(), HarvestError> {
    let principal = matches!(context.viewer.recipient(), Recipient::Principal(_));
    let allowed = match operation {
        SourceOperation::Acquire => principal && matches!(context.usage.venue, DisclosureVenue::Internal(_))
            && context.usage.form == DisclosureForm::Artifact,
        SourceOperation::FitInternal => principal && matches!(context.usage.venue, DisclosureVenue::Internal(_)),
        SourceOperation::TransferToModelProvider => principal && matches!(context.usage.venue, DisclosureVenue::External(_)),
        SourceOperation::Publish => matches!(context.usage.venue, DisclosureVenue::Public(_)),
        SourceOperation::ObservationDelivery | SourceOperation::Debrief | SourceOperation::ReplayOpen => true,
    };
    if allowed { Ok(()) } else { Err(SourceRefusal::GrantConditionsExceeded.into()) }
}

fn current_terms(entry: &catalog::Entry, state: &SourceState, now: Instant) -> Result<(), HarvestError> {
    if entry.terms.licence_class == LicenceClass::L4 { return Err(SourceRefusal::RestrictedClass.into()); }
    if !entry.terms.valid || !matches!(entry.terms.automated_access, AutomatedAccess::Permitted | AutomatedAccess::Silent) {
        return Err(SourceRefusal::TermsUnresolved.into());
    }
    let reading = state.reading.as_ref().ok_or(SourceRefusal::TermsUnresolved)?;
    let current = state.current.as_ref().ok_or(SourceRefusal::TermsUnresolved)?;
    let verified = Instant::from_utc(catalog::date(entry.card.last_verified.as_str())?, 0, 0, 0)
        .map_err(|_| HarvestError::invalid("date", "source verification date cannot be represented"))?;
    for at in [verified, reading.read_at, current.capture.fetched_at, state.access.observed_at] {
        let age = now.checked_seconds_since(at).map_err(|_| SourceRefusal::TermsUnresolved)?;
        if !(0..=crate::TERMS_REVIEW_SECONDS).contains(&age) { return Err(SourceRefusal::TermsUnresolved.into()); }
    }
    if !reading.documents.same_bytes(current) { return Err(SourceRefusal::TermsUnresolved.into()); }
    if entry.terms.licence_class == LicenceClass::L1 && entry.terms.attribution.is_empty() {
        return Err(SourceRefusal::GrantConditionsExceeded.into());
    }
    Ok(())
}
