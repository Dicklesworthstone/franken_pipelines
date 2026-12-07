//! Length-prefixed identities over complete admitted inputs, never Debug text.
use crate::{
    AdmissionData, BoundSource, CatalogPin, HarvestError, OperationPermission, OwnerDecision,
    OwnerDecisionScope, PolicyDocuments, SourceRequestSpec, SourceRoute, SourceState,
};
use fpline_claim::{
    DisclosureForm, DisclosurePolicy, DisclosureVenue, Label, Recipient, RightsManifest, ScopeId,
    SourceRights, ViewContext,
};
use fpline_core::{Digest, hash::hash};
use fpline_registry::AccessTerms;
use fpline_time::{Instant, TimeInterval};
use std::collections::BTreeMap;

pub(crate) struct Encoder { bytes: Vec<u8> }
impl Encoder {
    pub fn new(domain: &[u8]) -> Result<Self, HarvestError> {
        let mut result = Self { bytes: Vec::new() };
        result.bytes(domain)?;
        Ok(result)
    }
    pub fn bytes(&mut self, value: &[u8]) -> Result<(), HarvestError> {
        let size = self.bytes.len().checked_add(8).and_then(|n| n.checked_add(value.len()));
        if size.is_none_or(|n| n > crate::MAX_POLICY_BYTES) {
            return Err(HarvestError::invalid("identity", "bounded canonical representation exceeded"));
        }
        let length = u64::try_from(value.len()).map_err(|_| HarvestError::invalid("identity", "length overflow"))?;
        self.bytes.extend_from_slice(&length.to_le_bytes());
        self.bytes.extend_from_slice(value);
        Ok(())
    }
    pub fn text(&mut self, value: &str) -> Result<(), HarvestError> { self.bytes(value.as_bytes()) }
    pub fn number(&mut self, value: u64) -> Result<(), HarvestError> { self.bytes(&value.to_le_bytes()) }
    pub fn count(&mut self, value: usize) -> Result<(), HarvestError> {
        self.number(u64::try_from(value).map_err(|_| HarvestError::invalid("identity", "count overflow"))?)
    }
    pub fn tag(&mut self, value: u8) -> Result<(), HarvestError> { self.bytes(&[value]) }
    pub fn digest(&mut self, value: Digest) -> Result<(), HarvestError> { self.bytes(value.as_bytes()) }
    pub fn at(&mut self, value: Instant) -> Result<(), HarvestError> { self.bytes(&value.unix_seconds().to_le_bytes()) }
    pub fn interval(&mut self, value: TimeInterval) -> Result<(), HarvestError> {
        self.at(value.start())?; self.at(value.end())
    }
    pub fn id(&mut self, value: &ScopeId) -> Result<(), HarvestError> { self.text(value.as_str()) }
    pub fn optional_id(&mut self, value: Option<&ScopeId>) -> Result<(), HarvestError> {
        match value { Some(id) => { self.tag(1)?; self.id(id) }, None => self.tag(0) }
    }
    pub fn pin(&mut self, pin: CatalogPin) -> Result<(), HarvestError> {
        self.number(pin.epoch)?; self.digest(pin.digest)
    }
    pub fn rights(&mut self, source: SourceRights) -> Result<(), HarvestError> {
        self.digest(source.source)?; self.digest(source.terms)
    }
    pub fn bound(&mut self, source: &BoundSource) -> Result<(), HarvestError> {
        self.pin(source.catalog)?; self.text(&source.source_key)?; self.text(&source.artifact_scope)?;
        self.rights(source.rights)
    }
    pub fn finish(self) -> Digest { hash(&self.bytes) }
}

fn implementation() -> Digest {
    let mut bytes = b"fpline.source-admission-implementation/1\0".to_vec();
    for file in [
        include_bytes!("lib.rs").as_slice(), include_bytes!("model.rs").as_slice(),
        include_bytes!("catalog.rs").as_slice(), include_bytes!("policy.rs").as_slice(),
        include_bytes!("admission.rs").as_slice(), include_bytes!("admission/acquisition.rs").as_slice(),
        include_bytes!("admission/permissions.rs").as_slice(), include_bytes!("robots.rs").as_slice(),
        include_bytes!("url.rs").as_slice(), include_bytes!("identity.rs").as_slice(),
        include_bytes!("link_plan.rs").as_slice(), include_bytes!("ecollection/document.rs").as_slice(),
    ] { bytes.extend_from_slice(hash(file).as_bytes()); }
    hash(&bytes)
}

pub(crate) fn terms(terms: &AccessTerms) -> Result<Digest, HarvestError> {
    let mut out = Encoder::new(b"fpline.source-terms/1")?;
    for text in [&terms.id, terms.licence_class.as_str(), &terms.artifact_scope, &terms.rights_holder,
        &terms.licence_sha256, &terms.attribution, terms.robots.fetched_at.as_str(), &terms.robots.sha256,
        &terms.robots.agent, &terms.terms_url, &terms.terms_sha256, terms.access_method.as_str(),
        terms.automated_access.as_str(), terms.key_requirement.as_str()]
    { out.text(text)?; }
    out.count(terms.robots.disallow.len())?;
    for text in &terms.robots.disallow { out.text(text)?; }
    out.count(terms.grants.len())?;
    for grant in &terms.grants {
        out.text(grant.operation.as_str())?; out.text(&grant.scope)?; out.text(grant.expires_at.as_str())?;
        out.text(&grant.permission_ref)?; out.count(grant.conditions.len())?;
        for condition in &grant.conditions { out.text(condition)?; }
    }
    for refs in [&terms.permission_refs, &terms.owner_ruling_refs] {
        out.count(refs.len())?;
        for reference in refs { out.text(reference)?; }
    }
    out.tag(u8::from(terms.valid))?;
    Ok(out.finish())
}

pub(crate) fn request(
    spec: &SourceRequestSpec, sources: &BTreeMap<SourceRights, BoundSource>, manifest: &RightsManifest,
) -> Result<Digest, HarvestError> {
    let mut out = Encoder::new(b"fpline.source-request/1")?;
    out.bytes(&spec.world.to_canonical_bytes())?; out.bound(&spec.primary)?;
    out.bytes(&manifest.canonical_bytes())?; out.bytes(&spec.sender.canonical_bytes())?;
    out.tag(spec.operation as u8)?; out.tag(spec.target as u8)?;
    match spec.action { Some(action) => { out.tag(1)?; out.tag(action as u8)?; }, None => out.tag(0)? }
    out.optional_id(spec.credential.as_ref())?; out.optional_id(spec.output_licence.as_ref())?;
    out.count(sources.len())?;
    for source in sources.values() { out.bound(source)?; }
    out.count(spec.parameters.len())?;
    for (key, value) in &spec.parameters { out.text(key)?; out.text(value)?; }
    Ok(out.finish())
}

fn documents(out: &mut Encoder, documents: &PolicyDocuments) -> Result<(), HarvestError> {
    out.digest(documents.capture.receipt)?; out.at(documents.capture.fetched_at)?;
    out.text(&documents.capture.terms_url)?; out.text(&documents.capture.robots_url)?;
    out.text(&documents.capture.client)?; out.bytes(&documents.licence_sha256)?;
    out.bytes(&documents.terms_sha256)?; out.bytes(&documents.robots_sha256)?;
    out.count(documents.robots.rules.len())?;
    for rule in &documents.robots.rules { out.text(&rule.path)?; out.tag(u8::from(rule.allow))?; }
    Ok(())
}

pub(crate) fn policy(
    epoch: u64, catalog: CatalogPin, states: &BTreeMap<String, SourceState>,
    permissions: &BTreeMap<SourceRights, Vec<OperationPermission>>, decisions: &BTreeMap<ScopeId, OwnerDecision>,
) -> Result<Digest, HarvestError> {
    let mut out = Encoder::new(b"fpline.source-policy/1")?;
    out.digest(implementation())?; out.number(epoch)?; out.pin(catalog)?;
    out.count(states.len())?;
    for state in states.values() {
        out.text(&state.source_key)?; out.bytes(&state.label.canonical_bytes())?;
        match &state.route {
            SourceRoute::Standard => out.tag(0)?,
            SourceRoute::EbbArchive { operator, dataset } => { out.tag(1)?; out.id(operator)?; out.id(dataset)?; }
            SourceRoute::CustomerIndex { operator, dataset } => { out.tag(2)?; out.id(operator)?; out.id(dataset)?; }
            SourceRoute::SecEdgar => out.tag(3)?,
        }
        match &state.reading {
            Some(reading) => {
                out.tag(1)?; documents(&mut out, &reading.documents)?; out.at(reading.read_at)?;
                out.id(&reading.reviewer_role)?; out.digest(reading.witness)?;
            }
            None => out.tag(0)?,
        }
        match &state.current {
            Some(current) => { out.tag(1)?; documents(&mut out, current)?; }
            None => out.tag(0)?,
        }
        out.tag(state.access.state as u8)?; out.at(state.access.observed_at)?; out.digest(state.access.receipt)?;
        match &state.cease {
            Some(cease) => { out.tag(1)?; out.at(cease.since)?; out.digest(cease.record)?; }
            None => out.tag(0)?,
        }
        match &state.key {
            Some(key) => {
                out.tag(1)?; out.id(&key.reference)?; out.id(&key.principal)?; out.interval(key.validity)?; out.digest(key.receipt)?;
            }
            None => out.tag(0)?,
        }
        match &state.contact {
            Some(contact) => { out.tag(1)?; out.id(&contact.reference)?; out.interval(contact.validity)?; out.digest(contact.receipt)?; }
            None => out.tag(0)?,
        }
    }
    out.count(permissions.len())?;
    for (source, rows) in permissions {
        out.rights(*source)?; out.count(rows.len())?;
        for permission in rows {
            out.bound(&permission.source)?; out.tag(permission.operation as u8)?;
            out.count(permission.registry_grant)?; out.digest(permission.evidence)?;
            let rights = DisclosurePolicy::new(1, vec![(permission.rights.world.clone(), Label::public())],
                Vec::new(), vec![permission.rights.clone()])?;
            out.digest(rights.digest())?;
            out.count(permission.endpoints.len())?;
            for endpoint in &permission.endpoints { out.text(endpoint)?; }
            out.optional_id(permission.output_licence.as_ref())?;
        }
    }
    out.count(decisions.len())?;
    for decision in decisions.values() {
        out.id(&decision.id)?; out.digest(decision.record)?; out.interval(decision.validity)?;
        out.bytes(&decision.world.to_canonical_bytes())?;
        match &decision.scope {
            OwnerDecisionScope::Archive { source_key, operator, dataset, endpoint, actions } => {
                out.tag(0)?; out.text(source_key)?; out.id(operator)?; out.id(dataset)?; out.text(endpoint)?;
                out.count(actions.len())?; for action in actions { out.tag(*action as u8)?; }
            }
            OwnerDecisionScope::Key { source_key, endpoint, key } => {
                out.tag(1)?; out.text(source_key)?; out.text(endpoint)?; out.id(key)?;
            }
            OwnerDecisionScope::Contact { source_key, contact } => {
                out.tag(2)?; out.text(source_key)?; out.id(contact)?;
            }
            OwnerDecisionScope::Publication { source_key, artifact_scope, operation, output_licence } => {
                out.tag(3)?; out.text(source_key)?; out.text(artifact_scope)?; out.tag(*operation as u8)?;
                out.optional_id(output_licence.as_ref())?;
            }
        }
    }
    Ok(out.finish())
}

fn recipient(out: &mut Encoder, recipient: &Recipient) -> Result<(), HarvestError> {
    match recipient { Recipient::Public => out.tag(0),
        Recipient::Principal(id) => { out.tag(1)?; out.id(id) } }
}
fn venue(out: &mut Encoder, venue: &DisclosureVenue) -> Result<(), HarvestError> {
    let (tag, id) = match venue { DisclosureVenue::Internal(id) => (0, id),
        DisclosureVenue::External(id) => (1, id), DisclosureVenue::Public(id) => (2, id) };
    out.tag(tag)?; out.id(id)
}
fn form(form: DisclosureForm) -> u8 {
    match form {
        DisclosureForm::TypedValue => 0, DisclosureForm::FreeText => 1, DisclosureForm::Artifact => 2,
        DisclosureForm::Identifier => 3, DisclosureForm::JobMetadata => 4, DisclosureForm::Receipt => 5,
        DisclosureForm::Log => 6, DisclosureForm::WorldChallenge => 7, DisclosureForm::PublicLeaderboard => 8,
        DisclosureForm::PublicReplay => 9, DisclosureForm::RobotDocs => 10, DisclosureForm::UnnamedPublication => 11,
    }
}

/// The instant and policy identity have separate fields in the decision. This
/// pin binds every requester/use field, allowing later expiry rechecks without
/// substituting a recipient, purpose, venue, form or material-source use.
pub(crate) fn context(context: &ViewContext<'_>) -> Result<Digest, HarvestError> {
    let mut out = Encoder::new(b"fpline.source-use/1")?;
    out.bytes(&context.viewer.world().to_canonical_bytes())?;
    recipient(&mut out, context.viewer.recipient())?; out.id(context.viewer.purpose())?;
    venue(&mut out, &context.usage.venue)?; out.tag(form(context.usage.form))?;
    out.count(context.usage.sources.len())?;
    for (source, used) in &context.usage.sources {
        out.rights(*source)?;
        out.count(used.fields.len())?; for field in &used.fields { out.id(field)?; }
        out.count(used.byte_objects.len())?; for digest in &used.byte_objects { out.digest(*digest)?; }
        out.count(used.reconstruction_inputs.len())?; for digest in &used.reconstruction_inputs { out.digest(*digest)?; }
        out.count(used.conditions.len())?; for (id, evidence) in &used.conditions { out.id(id)?; out.digest(*evidence)?; }
    }
    Ok(out.finish())
}

pub(crate) fn admission(data: &AdmissionData) -> Result<Digest, HarvestError> {
    let mut out = Encoder::new(b"fpline.source-admission/1")?;
    out.digest(implementation())?; out.pin(data.catalog)?; out.number(data.source_policy.epoch)?;
    out.digest(data.source_policy.digest)?; out.number(data.disclosure_epoch)?; out.digest(data.disclosure_policy)?;
    out.digest(data.disclosure_use)?; out.digest(data.request)?; out.at(data.checked_at)?;
    out.bytes(&data.world.to_canonical_bytes())?; out.text(&data.source_key)?; out.text(&data.endpoint)?;
    out.tag(data.operation as u8)?; out.bytes(&data.rights.canonical_bytes())?; out.bytes(&data.label.canonical_bytes())?;
    out.count(data.sources.len())?; for source in &data.sources { out.bound(source)?; }
    out.count(data.attributions.len())?; for text in &data.attributions { out.text(text)?; }
    out.count(data.owner_decisions.len())?; for id in &data.owner_decisions { out.id(id)?; }
    out.count(data.permissions.len())?;
    for permission in &data.permissions {
        out.rights(permission.source)?; out.id(&permission.permission)?; out.digest(permission.permission_evidence)?;
        out.text(&permission.permission_ref)?; out.count(permission.registry_grant)?;
        out.count(permission.registry_conditions.len())?;
        for (id, text) in &permission.registry_conditions { out.id(id)?; out.text(text)?; }
        out.count(permission.satisfied_conditions.len())?;
        for (id, evidence) in &permission.satisfied_conditions { out.id(id)?; out.digest(*evidence)?; }
        out.optional_id(permission.output_licence.as_ref())?;
    }
    Ok(out.finish())
}
