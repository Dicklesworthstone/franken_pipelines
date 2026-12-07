use crate::{BoundSource, HarvestError, PolicyDocuments};
use fpline_claim::{Label, RightsGrant, RightsManifest, ScopeId};
use fpline_core::{Digest, WorldId};
use fpline_time::{Instant, TimeInterval};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct CatalogPin { pub epoch: u64, pub digest: Digest }
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct SourcePolicyPin { pub epoch: u64, pub digest: Digest }

/// Section 47.5's operation boundary. None is inferred from the licence class,
/// the confidentiality label or a generic permission to derive a value.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
#[repr(u8)]
pub enum SourceOperation {
    Acquire,
    FitInternal,
    TransferToModelProvider,
    ObservationDelivery,
    Debrief,
    ReplayOpen,
    Publish,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
#[repr(u8)]
pub enum AcquisitionAction { Fetch, Retry, Redirect, Probe, Bootstrap, LinkCheck, ManualRegister }

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
#[repr(u8)]
pub enum EndpointTarget { Data, Terms, Robots }

/// Classification comes from admitted source policy, never from request flags.
/// A customer index is its own source and is not archive permission.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum SourceRoute {
    Standard,
    EbbArchive { operator: ScopeId, dataset: ScopeId },
    CustomerIndex { operator: ScopeId, dataset: ScopeId },
    SecEdgar,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[repr(u8)]
pub enum AccessBarrier { NoneObserved, Login, Captcha, BotChallenge, Blocked }

/// A supplied observation of the endpoint, not a claim that a request was sent.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AccessObservation {
    pub state: AccessBarrier,
    pub observed_at: Instant,
    pub receipt: Digest,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CeaseNotice { pub since: Instant, pub record: Digest }

/// Records availability of a service-held key, without containing a key.
/// Actual secret lookup and authentication remain at dispatch.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct KeyAvailability {
    pub reference: ScopeId,
    pub principal: ScopeId,
    pub validity: TimeInterval,
    pub receipt: Digest,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct DeclaredContact {
    pub reference: ScopeId,
    pub validity: TimeInterval,
    pub receipt: Digest,
}

/// The caller obtained these bytes independently. SHA-256 is computed here;
/// the capture receipt and origin are retained, not authenticated here.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PolicyCapture {
    pub receipt: Digest,
    pub fetched_at: Instant,
    pub terms_url: String,
    pub robots_url: String,
    pub client: String,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct TermsReading {
    pub documents: PolicyDocuments,
    pub read_at: Instant,
    pub reviewer_role: ScopeId,
    pub witness: Digest,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SourceState {
    pub source_key: String,
    pub route: SourceRoute,
    pub label: Label,
    pub reading: Option<TermsReading>,
    pub current: Option<PolicyDocuments>,
    pub access: AccessObservation,
    pub cease: Option<CeaseNotice>,
    pub key: Option<KeyAvailability>,
    pub contact: Option<DeclaredContact>,
}

/// A source owner's admitted, exact-operation permission. The existing
/// RightsGrant supplies its actual recipient, purpose, venue, artifact form,
/// field/byte/reconstruction limits, conditions, world and validity interval.
/// The caller's current DisclosurePolicy must independently permit the same
/// operation use: this record cannot replace or widen that policy.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct OperationPermission {
    pub source: BoundSource,
    pub operation: SourceOperation,
    pub registry_grant: usize,
    pub rights: RightsGrant,
    pub evidence: Digest,
    /// Exact concrete endpoints, required for a primary acquisition.
    pub endpoints: BTreeSet<String>,
    /// An explicitly admitted compatibility condition. Conflicting required
    /// output licences cannot be silently joined or discharged by a label.
    pub output_licence: Option<ScopeId>,
}

/// Owner decisions are separate from rights-holder permissions. Each decision
/// names its exact subject; no host-level, prefix or wildcard authorization.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum OwnerDecisionScope {
    Archive {
        source_key: String,
        operator: ScopeId,
        dataset: ScopeId,
        endpoint: String,
        actions: BTreeSet<AcquisitionAction>,
    },
    Key { source_key: String, endpoint: String, key: ScopeId },
    Contact { source_key: String, contact: ScopeId },
    Publication {
        source_key: String,
        artifact_scope: String,
        operation: SourceOperation,
        output_licence: Option<ScopeId>,
    },
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct OwnerDecision {
    pub id: ScopeId,
    pub world: WorldId,
    pub record: Digest,
    pub validity: TimeInterval,
    pub scope: OwnerDecisionScope,
}

/// All rows are already admitted by their authority owner. The constructor
/// checks this snapshot and binds its digest; it authenticates no evidence.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SourcePolicySpec {
    pub epoch: u64,
    pub catalog: CatalogPin,
    pub states: Vec<SourceState>,
    pub permissions: Vec<OperationPermission>,
    pub owner_decisions: Vec<OwnerDecision>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SourceRequestSpec {
    pub world: WorldId,
    pub primary: BoundSource,
    pub inputs: Vec<BoundSource>,
    /// Complete upstream manifest, including derived and reconstruction inputs.
    /// The primary source is added automatically; every remaining row must
    /// resolve to one of the explicitly bound inputs.
    pub material_rights: RightsManifest,
    pub sender: Label,
    pub operation: SourceOperation,
    pub action: Option<AcquisitionAction>,
    pub target: EndpointTarget,
    pub parameters: BTreeMap<String, String>,
    /// Exact service-held credential requested; None never means an implicit key.
    pub credential: Option<ScopeId>,
    pub output_licence: Option<ScopeId>,
}

/// Canonical request with a complete, checked source-binding manifest.
#[derive(Clone)]
pub struct SourceRequest {
    pub(crate) spec: SourceRequestSpec,
    pub(crate) sources: BTreeMap<fpline_claim::SourceRights, BoundSource>,
    pub(crate) manifest: RightsManifest,
    pub(crate) digest: Digest,
    pub(crate) document: Option<crate::ecollection::DocumentEndpoint>,
}
impl std::fmt::Debug for SourceRequest {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.debug_struct("SourceRequest").finish_non_exhaustive()
    }
}
impl SourceRequest {
    pub fn new(spec: SourceRequestSpec) -> Result<Self, HarvestError> {
        if spec.inputs.len() > crate::MAX_OPERATION_INPUTS || spec.parameters.len() > 32 {
            return Err(HarvestError::invalid("request", "bounded input or parameter limit exceeded"));
        }
        if (spec.operation == SourceOperation::Acquire) != spec.action.is_some()
            || (spec.operation != SourceOperation::Acquire && (spec.target != EndpointTarget::Data || spec.credential.is_some()))
        {
            return Err(HarvestError::invalid("request", "only acquisition has an action or policy-document endpoint"));
        }
        let mut sources = BTreeMap::new();
        for source in std::iter::once(&spec.primary).chain(&spec.inputs) {
            if let Some(previous) = sources.insert(source.rights(), source.clone())
                && previous != *source
            {
                return Err(HarvestError::invalid("request", "one source identity has conflicting provenance bindings"));
            }
        }
        if sources.len() > crate::MAX_OPERATION_INPUTS {
            return Err(HarvestError::invalid("request", "bounded source limit exceeded"));
        }
        let manifest = spec.material_rights.join(&RightsManifest::new([spec.primary.rights()])?)?;
        if manifest.sources() != &sources.keys().copied().collect() {
            return Err(HarvestError::invalid("request", "complete rights manifest and source bindings disagree"));
        }
        crate::url::validate_parameters(&spec.parameters)?;
        let digest = crate::identity::request(&spec, &sources, &manifest)?;
        Ok(Self { spec, sources, manifest, digest, document: None })
    }
    pub(crate) fn with_document(mut self, document: &crate::ecollection::DocumentEndpoint) -> Result<Self, HarvestError> {
        let mut identity = crate::identity::Encoder::new(b"fpline.source-request/ecollection-document/1")?;
        identity.digest(self.digest)?;
        identity.digest(document.pin())?;
        self.digest = identity.finish();
        self.document = Some(document.clone());
        Ok(self)
    }

    pub(crate) fn endpoint(&self, catalog: &crate::SourceCatalog) -> Result<crate::url::Url, HarvestError> {
        if let Some(document) = &self.document {
            let entry = catalog.bound_entry(self.primary())?;
            if document.url().origin != entry.origin {
                return Err(crate::SourceRefusal::TermsUnresolved.into());
            }
            return Ok(document.url().clone());
        }
        catalog.endpoint(self.primary(), self.spec.target, &self.spec.parameters)
    }

    /// Derive the request used to open a stored representation. Preserve the
    /// observed endpoint and every material input. Replay needs an independent
    /// admission and cannot inherit acquisition permission or key credentials.
    pub fn replay_open(&self) -> Result<Self, HarvestError> {
        let mut spec = self.spec.clone();
        spec.operation = SourceOperation::ReplayOpen;
        spec.action = None;
        spec.credential = None;
        let replay = Self::new(spec)?;
        match &self.document {
            Some(document) => replay.with_document(document),
            None => Ok(replay),
        }
    }

    /// Request an explicitly permissioned material binding for bytes acquired
    /// under a declared artifact identity. This creates no grant. The caller
    /// must supply current ReplayOpen rights for the exact material source as
    /// well as every retained acquisition input. Document endpoints survive.
    pub fn replay_material(&self, material: BoundSource) -> Result<Self, HarvestError> {
        if material.source_key() != self.primary().source_key()
            || material.artifact_scope() != self.primary().artifact_scope()
            || material.catalog() != self.primary().catalog()
        {
            return Err(HarvestError::invalid("material", "material must bind the same catalogue source and artifact scope"));
        }
        let mut spec = self.replay_open()?.spec;
        spec.primary = material.clone();
        spec.inputs = self.sources.values().filter(|source| source.rights() != material.rights()).cloned().collect();
        spec.material_rights = self.manifest.join(&RightsManifest::new([material.rights()])?)?;
        let replay = Self::new(spec)?;
        match &self.document {
            Some(document) => replay.with_document(document),
            None => Ok(replay),
        }
    }

    pub fn fingerprint(&self) -> Digest { self.digest }
    pub fn manifest(&self) -> &RightsManifest { &self.manifest }
    pub fn primary(&self) -> &BoundSource { &self.spec.primary }
    pub fn operation(&self) -> SourceOperation { self.spec.operation }
}
