use crate::{
    CatalogPin, HarvestError, OperationPermission, OwnerDecision, OwnerDecisionScope, PolicyCapture,
    SourceCatalog, SourcePolicyPin, SourcePolicySpec, SourceRoute, SourceState, catalog, robots::RobotsRules,
};
use fpline_claim::{DisclosurePolicy, Label, ScopeId, SourceRights};
use fpline_core::{Digest, hash::sha256_bytes};
use std::collections::{BTreeMap, BTreeSet};

/// Computed hashes of supplied immutable bytes plus their declared capture.
/// Raw policy prose cannot escape this type as an instruction or payload.
#[derive(Clone, Eq, PartialEq)]
pub struct PolicyDocuments {
    pub(crate) capture: PolicyCapture,
    pub(crate) licence_sha256: [u8; 32],
    pub(crate) terms_sha256: [u8; 32],
    pub(crate) robots_sha256: [u8; 32],
    pub(crate) robots: RobotsRules,
}
impl std::fmt::Debug for PolicyDocuments {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.debug_struct("PolicyDocuments").finish_non_exhaustive()
    }
}
impl PolicyDocuments {
    pub fn from_received_bytes(
        capture: PolicyCapture, licence: &[u8], terms: &[u8], robots: &[u8],
    ) -> Result<Self, HarvestError> {
        if licence.len().checked_add(terms.len()).and_then(|n| n.checked_add(robots.len()))
            .is_none_or(|n| n > crate::MAX_POLICY_BYTES)
            || !crate::nonzero(capture.receipt)
        {
            return Err(HarvestError::invalid("capture", "bounded bytes and a nonzero capture receipt are required"));
        }
        canonical_url(&capture.terms_url)?;
        canonical_url(&capture.robots_url)?;
        let parsed = RobotsRules::parse(robots, &capture.client)?;
        Ok(Self { capture, licence_sha256: sha256_bytes(licence),
            terms_sha256: sha256_bytes(terms), robots_sha256: sha256_bytes(robots), robots: parsed })
    }
    pub fn capture(&self) -> &PolicyCapture { &self.capture }
    pub fn licence_sha256(&self) -> [u8; 32] { self.licence_sha256 }
    pub fn terms_sha256(&self) -> [u8; 32] { self.terms_sha256 }
    pub fn robots_sha256(&self) -> [u8; 32] { self.robots_sha256 }

    pub(crate) fn same_bytes(&self, other: &Self) -> bool {
        self.licence_sha256 == other.licence_sha256 && self.terms_sha256 == other.terms_sha256
            && self.robots_sha256 == other.robots_sha256
    }

    fn check_origin(&self, entry: &catalog::Entry) -> Result<(), HarvestError> {
        if self.capture.client != entry.terms.robots.agent
            || self.capture.terms_url != crate::url::Url::parse(&entry.terms.terms_url)?.text
            || self.capture.robots_url != format!("{}/robots.txt", entry.origin)
        {
            return Err(HarvestError::invalid("capture", "policy bytes have a different declared endpoint or fixed client"));
        }
        Ok(())
    }

    fn check_reading(&self, entry: &catalog::Entry) -> Result<(), HarvestError> {
        self.check_origin(entry)?;
        let parse = |value: &str| Digest::parse_hex(value)
            .map(|value| value.into_bytes())
            .map_err(|_| HarvestError::invalid("capture", "registry requires canonical SHA-256 values"));
        if self.licence_sha256 != parse(&entry.terms.licence_sha256)?
            || self.terms_sha256 != parse(&entry.terms.terms_sha256)?
            || self.robots_sha256 != parse(&entry.terms.robots.sha256)?
            || self.capture.fetched_at != catalog::instant(entry.terms.robots.fetched_at.as_str())?
        {
            return Err(HarvestError::invalid("capture", "received bytes or capture time do not match the recorded reading"));
        }
        Ok(())
    }
}

/// Immutable current policy supplied by the admission service. Loading verifies
/// its structure and content bindings, never the authority behind its rows.
#[derive(Clone)]
pub struct SourcePolicy {
    pub(crate) pin: SourcePolicyPin,
    pub(crate) catalog: CatalogPin,
    pub(crate) states: BTreeMap<String, SourceState>,
    pub(crate) permissions: BTreeMap<SourceRights, Vec<OperationPermission>>,
    pub(crate) decisions: BTreeMap<ScopeId, OwnerDecision>,
}
impl std::fmt::Debug for SourcePolicy {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.debug_struct("SourcePolicy").finish_non_exhaustive()
    }
}
impl SourcePolicy {
    pub fn from_admitted(catalog: &SourceCatalog, spec: SourcePolicySpec) -> Result<Self, HarvestError> {
        if spec.epoch == 0 || spec.catalog != catalog.pin
            || spec.states.len() > crate::MAX_CATALOG_SOURCES
            || spec.permissions.len() > crate::MAX_POLICY_ROWS
            || spec.owner_decisions.len() > crate::MAX_POLICY_ROWS
        {
            return Err(HarvestError::invalid("policy", "nonzero epoch, exact catalogue pin and bounded rows are required"));
        }
        let mut states = BTreeMap::new();
        for state in spec.states {
            let entry = catalog.sources.get(&state.source_key)
                .ok_or_else(|| HarvestError::invalid("policy", "state names an unregistered source"))?;
            if !crate::nonzero(state.access.receipt)
                || state.cease.as_ref().is_some_and(|notice| !crate::nonzero(notice.record))
                || state.key.as_ref().is_some_and(|key| !crate::nonzero(key.receipt))
                || state.contact.as_ref().is_some_and(|contact| !crate::nonzero(contact.receipt))
            { return Err(HarvestError::invalid("policy", "observations must retain their nonzero evidence records")); }
            // A shared host or an ebb.ioc entry in a pipeline's feeds does
            // not make an archive route the independently admitted D-11 index.
            if let SourceRoute::CustomerIndex { dataset, .. } = &state.route
                && (state.source_key != "ebb.ioc" || dataset.as_str() != "ioc")
            {
                return Err(HarvestError::invalid("route", "customer-index scope requires ebb.ioc and dataset ioc"));
            }
            if state.source_key.starts_with("ebb.")
                && !matches!(state.route, SourceRoute::EbbArchive { .. } | SourceRoute::CustomerIndex { .. })
            { return Err(HarvestError::invalid("route", "EBB sources need an explicit archive or customer-index classification")); }
            if state.source_key.starts_with("sec.edgar") && !matches!(state.route, SourceRoute::SecEdgar) {
                return Err(HarvestError::invalid("route", "EDGAR cannot omit its declared-contact condition"));
            }
            if let Some(reading) = &state.reading {
                reading.documents.check_reading(entry)?;
                if !crate::nonzero(reading.witness)
                    || reading.read_at < reading.documents.capture.fetched_at
                { return Err(HarvestError::invalid("reading", "reading needs a witness and cannot precede its captured bytes")); }
            }
            if let Some(current) = &state.current {
                current.check_origin(entry)?;
                if state.reading.as_ref().is_some_and(|reading|
                    current.capture.fetched_at < reading.documents.capture.fetched_at)
                { return Err(HarvestError::invalid("current", "current observation predates the reading's capture")); }
            }
            if states.insert(state.source_key.clone(), state).is_some() {
                return Err(HarvestError::invalid("policy", "duplicate source state"));
            }
        }
        let mut permissions: BTreeMap<SourceRights, Vec<OperationPermission>> = BTreeMap::new();
        let mut ids = BTreeSet::new();
        for permission in spec.permissions {
            let entry = catalog.bound_entry(&permission.source)?;
            if !crate::nonzero(permission.evidence) || permission.rights.source != permission.source.rights()
                || permission.registry_grant >= entry.terms.grants.len()
                || permission.endpoints.len() > 64
                || (permission.operation != crate::SourceOperation::Acquire && !permission.endpoints.is_empty())
            { return Err(HarvestError::invalid("permission", "source, grant, endpoint or evidence binding is invalid")); }
            for endpoint in &permission.endpoints { canonical_url(endpoint)?; }
            // Reuse the actual common grant validator; no weaker local replica.
            DisclosurePolicy::new(spec.epoch, vec![(permission.rights.world.clone(), Label::public())],
                Vec::new(), vec![permission.rights.clone()])?;
            if !ids.insert((permission.source.rights(), permission.operation, permission.rights.id.clone())) {
                return Err(HarvestError::invalid("permission", "duplicate exact-operation permission identity"));
            }
            let rows = permissions.entry(permission.source.rights()).or_default();
            rows.push(permission);
            if rows.len() > crate::MAX_PERMISSION_ROWS_PER_SOURCE {
                return Err(HarvestError::invalid("permissions", "too many candidate permissions for one source"));
            }
        }
        for rows in permissions.values_mut() {
            rows.sort_by(|left, right| (left.operation, &left.rights.id).cmp(&(right.operation, &right.rights.id)));
        }
        let mut decisions = BTreeMap::new();
        for decision in spec.owner_decisions {
            if !crate::nonzero(decision.record) {
                return Err(HarvestError::invalid("owner_decision", "a decision must name its recorded evidence"));
            }
            let key = match &decision.scope {
                OwnerDecisionScope::Archive { source_key, endpoint, actions, .. } => {
                    canonical_url(endpoint)?;
                    if actions.is_empty() { return Err(HarvestError::invalid("owner_decision", "empty archive action scope")); }
                    source_key
                }
                OwnerDecisionScope::Key { source_key, endpoint, .. } => { canonical_url(endpoint)?; source_key }
                OwnerDecisionScope::Contact { source_key, .. } => source_key,
                OwnerDecisionScope::Publication { source_key, artifact_scope, operation, .. } => {
                    catalog::scope(artifact_scope)?;
                    if *operation == crate::SourceOperation::Acquire {
                        return Err(HarvestError::invalid("owner_decision", "publication disposition cannot approve acquisition"));
                    }
                    source_key
                }
            };
            let entry = catalog.sources.get(key)
                .ok_or_else(|| HarvestError::invalid("owner_decision", "unregistered source"))?;
            if !entry.terms.owner_ruling_refs.iter().any(|id| id == decision.id.as_str()) {
                return Err(HarvestError::invalid("owner_decision", "decision is not referenced by these source terms"));
            }
            if let OwnerDecisionScope::Publication { artifact_scope, .. } = &decision.scope
                && !catalog::within(artifact_scope, &entry.terms.artifact_scope)
            { return Err(HarvestError::invalid("owner_decision", "publication scope exceeds the source artifact")); }
            if decisions.insert(decision.id.clone(), decision).is_some() {
                return Err(HarvestError::invalid("owner_decision", "duplicate decision identity"));
            }
        }
        let digest = crate::identity::policy(spec.epoch, spec.catalog, &states, &permissions, &decisions)?;
        Ok(Self { pin: SourcePolicyPin { epoch: spec.epoch, digest }, catalog: spec.catalog, states, permissions, decisions })
    }
    pub fn pin(&self) -> SourcePolicyPin { self.pin }
    pub fn catalog(&self) -> CatalogPin { self.catalog }
}

fn canonical_url(text: &str) -> Result<(), HarvestError> {
    if crate::url::Url::parse(text)?.text != text {
        return Err(HarvestError::invalid("endpoint", "policy endpoint must already be canonical"));
    }
    Ok(())
}
