//! Confidentiality is a set of restrictions, never an ordinal clearance.
//!
//! These pure functions evaluate supplied current policy facts. Authentication,
//! entitlement admission, rights-holder evidence and durable access audit remain
//! with their owners. A constructor is not an authority grant. Every projection
//! rechecks the complete label, active world and transitive rights at the viewer's
//! supplied cut; there is no caller-provided "authorized" Boolean.
use crate::{ClaimError, RefusalCode, ScopeId, error::refuse};
use fpline_time::{Instant, TimeInterval};
use fpline_units::{ClassifiedOutput, Digest, OutputClass, WorldId, hash};
use std::collections::{BTreeMap, BTreeSet};

pub const MAX_LABEL_RESTRICTIONS: usize = 1_024;
pub const MAX_RIGHTS_SOURCES: usize = 4_096;
pub const MAX_DISCLOSURE_ROWS: usize = 4_096;
pub const MAX_ALIAS_SLOTS: usize = 100_000;

fn limit(count: usize, maximum: usize, field: &str) -> Result<(), ClaimError> {
    if count > maximum { Err(ClaimError::invalid(field, "bounded collection limit exceeded")) }
    else { Ok(()) }
}
fn put_bytes(out: &mut Vec<u8>, value: &[u8]) {
    out.extend_from_slice(&u64::try_from(value.len()).expect("bounded canonical value").to_le_bytes());
    out.extend_from_slice(value);
}
fn put_scope(out: &mut Vec<u8>, value: &ScopeId) { put_bytes(out, value.as_str().as_bytes()); }
fn put_world(out: &mut Vec<u8>, value: &WorldId) { put_bytes(out, &value.to_canonical_bytes()); }
fn put_scopes(out: &mut Vec<u8>, values: &BTreeSet<ScopeId>) {
    out.extend_from_slice(&u64::try_from(values.len()).expect("bounded canonical set").to_le_bytes());
    for value in values { put_scope(out, value); }
}
fn put_digests(out: &mut Vec<u8>, values: &BTreeSet<Digest>) {
    out.extend_from_slice(&u64::try_from(values.len()).expect("bounded canonical set").to_le_bytes());
    for value in values { out.extend_from_slice(value.as_bytes()); }
}
fn put_interval(out: &mut Vec<u8>, value: TimeInterval) {
    out.extend_from_slice(&value.start().unix_seconds().to_le_bytes());
    out.extend_from_slice(&value.end().unix_seconds().to_le_bytes());
}

/// Scope identities resolve in the owning shipper/operator/purpose registry.
/// Restricted keeps other explicitly registered compartments distinct from CEII,
/// SSI and non-public transmission-function information.
#[derive(Clone, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub enum Restriction {
    Internal,
    ShipperConfidential(ScopeId),
    NonPublicTf,
    OperatorConfidential(ScopeId),
    Ceii(ScopeId),
    Ssi,
    Restricted(ScopeId),
}
impl Restriction {
    fn encode(&self, out: &mut Vec<u8>) {
        match self {
            Self::Internal => out.push(1),
            Self::ShipperConfidential(id) => { out.push(2); put_scope(out, id); }
            Self::NonPublicTf => out.push(3),
            Self::OperatorConfidential(id) => { out.push(4); put_scope(out, id); }
            Self::Ceii(purpose) => { out.push(5); put_scope(out, purpose); }
            Self::Ssi => out.push(6),
            Self::Restricted(id) => { out.push(7); put_scope(out, id); }
        }
    }
}

/// A normalized set. It cannot drop a restriction through a mutating setter.
///
/// ```compile_fail
/// use fpline_claim::Label;
/// fn clear(label: &mut Label) { label.restrictions.clear(); }
/// ```
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct Label {
    restrictions: BTreeSet<Restriction>,
}
impl Label {
    pub const fn public() -> Self { Self { restrictions: BTreeSet::new() } }
    pub fn new(values: impl IntoIterator<Item = Restriction>) -> Result<Self, ClaimError> {
        let mut restrictions = BTreeSet::new();
        for value in values {
            restrictions.insert(value);
            limit(restrictions.len(), MAX_LABEL_RESTRICTIONS, "label")?;
        }
        Ok(Self { restrictions })
    }
    pub fn restrictions(&self) -> &BTreeSet<Restriction> { &self.restrictions }
    pub fn is_public(&self) -> bool { self.restrictions.is_empty() }
    /// The receiver is at least as restrictive as the argument.
    pub fn contains_all(&self, other: &Self) -> bool {
        other.restrictions.is_subset(&self.restrictions)
    }
    pub fn join(&self, other: &Self) -> Result<Self, ClaimError> {
        Self::new(self.restrictions.iter().chain(&other.restrictions).cloned())
    }
    pub fn canonical_bytes(&self) -> Vec<u8> {
        let mut out = b"fpline.label/1\0".to_vec();
        out.extend_from_slice(&u64::try_from(self.restrictions.len()).expect("bounded label").to_le_bytes());
        for restriction in &self.restrictions { restriction.encode(&mut out); }
        out
    }
    pub fn digest(&self) -> Digest { hash(&self.canonical_bytes()) }
    fn permits_purpose(&self, purpose: &ScopeId) -> bool {
        self.restrictions.iter().all(|restriction| match restriction {
            Restriction::Ceii(required) => required == purpose,
            _ => true,
        })
    }
    pub fn has_ceii(&self) -> bool {
        self.restrictions.iter().any(|r| matches!(r, Restriction::Ceii(_)))
    }
}

/// NL-7 covers all material inputs and active sender taint, including an author
/// who cites only public documents after reading restricted material.
pub fn derive_label(inputs: &[&Label], sender: &Label) -> Result<Label, ClaimError> {
    limit(inputs.len(), MAX_RIGHTS_SOURCES, "label.inputs")?;
    inputs.iter().try_fold(sender.clone(), |joined, input| joined.join(input))
}

/// The owning session service persists this state. Local mutation is monotone;
/// this value alone does not implement the M1 walls or durable access audit.
#[derive(Clone)]
pub struct SessionTaint {
    world: WorldId,
    principal: ScopeId,
    label: Label,
}
impl std::fmt::Debug for SessionTaint {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SessionTaint").finish_non_exhaustive()
    }
}
impl SessionTaint {
    pub fn from_resolved_session(world: WorldId, principal: ScopeId, initial: Label) -> Self {
        Self { world, principal, label: initial }
    }
    pub fn label(&self) -> &Label { &self.label }
    pub fn principal(&self) -> &ScopeId { &self.principal }
    pub fn world(&self) -> &WorldId { &self.world }
    pub fn observe(&mut self, world: &WorldId, label: &Label) -> Result<(), ClaimError> {
        if world != &self.world {
            return Err(refuse(RefusalCode::WorldMismatch, "NL-7", "session taint belongs to another world"));
        }
        self.label = self.label.join(label)?;
        Ok(())
    }
    pub fn outbound_label(&self, world: &WorldId, inputs: &[&Label]) -> Result<Label, ClaimError> {
        if world != &self.world {
            return Err(refuse(RefusalCode::WorldMismatch, "NL-7", "outbound material belongs to another world"));
        }
        derive_label(inputs, &self.label)
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub struct SourceRights {
    pub source: Digest,
    pub terms: Digest,
}
/// The complete transitive input references supplied by the source owner.
/// An explicitly empty manifest means no external rights inputs, not a grant.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct RightsManifest {
    sources: BTreeSet<SourceRights>,
}
impl RightsManifest {
    pub fn new(values: impl IntoIterator<Item = SourceRights>) -> Result<Self, ClaimError> {
        let mut sources = BTreeSet::new();
        for value in values {
            sources.insert(value);
            limit(sources.len(), MAX_RIGHTS_SOURCES, "rights.sources")?;
        }
        Ok(Self { sources })
    }
    pub fn sources(&self) -> &BTreeSet<SourceRights> { &self.sources }
    pub fn join(&self, other: &Self) -> Result<Self, ClaimError> {
        Self::new(self.sources.iter().chain(&other.sources).copied())
    }
    pub fn canonical_bytes(&self) -> Vec<u8> {
        let mut out = b"fpline.rights-manifest/1\0".to_vec();
        out.extend_from_slice(&u64::try_from(self.sources.len()).expect("bounded manifest").to_le_bytes());
        for source in &self.sources {
            out.extend_from_slice(source.source.as_bytes());
            out.extend_from_slice(source.terms.as_bytes());
        }
        out
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Existence {
    /// A reader who cannot read the content receives the same result as absence.
    ContentOnly,
    /// Existence may be disclosed under this independently admitted label.
    Under(Label),
}
impl Existence {
    pub fn canonical_bytes(&self) -> Vec<u8> {
        let mut out = b"fpline.existence/1\0".to_vec();
        match self {
            Self::ContentOnly => out.push(0),
            Self::Under(label) => { out.push(1); put_bytes(&mut out, &label.canonical_bytes()); }
        }
        out
    }
}

#[derive(Clone, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub enum Recipient { Public, Principal(ScopeId) }
impl Recipient {
    fn encode(&self, out: &mut Vec<u8>) {
        match self {
            Self::Public => out.push(0),
            Self::Principal(id) => { out.push(1); put_scope(out, id); }
        }
    }
}
#[derive(Clone, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub enum DisclosureVenue {
    Internal(ScopeId),
    External(ScopeId),
    Public(ScopeId),
}
impl DisclosureVenue {
    fn encode(&self, out: &mut Vec<u8>) {
        let (tag, name) = match self {
            Self::Internal(name) => (0, name),
            Self::External(name) => (1, name),
            Self::Public(name) => (2, name),
        };
        out.push(tag); put_scope(out, name);
    }
    pub fn is_public(&self) -> bool { matches!(self, Self::Public(_)) }
}
#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub enum DisclosureForm {
    TypedValue, FreeText, Artifact, Identifier, JobMetadata, Receipt, Log,
    WorldChallenge, PublicLeaderboard, PublicReplay, RobotDocs, UnnamedPublication,
}
impl DisclosureForm {
    fn tag(self) -> u8 {
        match self {
            Self::TypedValue => 0, Self::FreeText => 1, Self::Artifact => 2,
            Self::Identifier => 3, Self::JobMetadata => 4, Self::Receipt => 5,
            Self::Log => 6, Self::WorldChallenge => 7, Self::PublicLeaderboard => 8,
            Self::PublicReplay => 9, Self::RobotDocs => 10, Self::UnnamedPublication => 11,
        }
    }
    fn requires_public_world(self) -> bool {
        matches!(self, Self::PublicLeaderboard | Self::PublicReplay | Self::RobotDocs | Self::UnnamedPublication)
    }
}
/// Authenticated identity and query time are supplied by BD-034/the caller's
/// trusted session boundary. This value does not authenticate a principal.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ViewerContext {
    world: WorldId,
    recipient: Recipient,
    purpose: ScopeId,
    at: Instant,
}
impl ViewerContext {
    pub fn from_resolved(world: WorldId, recipient: Recipient, purpose: ScopeId, at: Instant) -> Self {
        Self { world, recipient, purpose, at }
    }
    pub fn world(&self) -> &WorldId { &self.world }
    pub fn recipient(&self) -> &Recipient { &self.recipient }
    pub fn purpose(&self) -> &ScopeId { &self.purpose }
    pub const fn at(&self) -> Instant { self.at }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum EntitlementAccess { Content, Existence }
/// An admitted current policy row, not a Boolean authorization result.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct EntitlementGrant {
    pub id: ScopeId,
    pub principal: ScopeId,
    pub world: WorldId,
    pub compartments: Label,
    pub purposes: BTreeSet<ScopeId>,
    pub access: EntitlementAccess,
    pub validity: TimeInterval,
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RightsGrant {
    pub id: ScopeId,
    pub source: SourceRights,
    pub world: WorldId,
    pub recipients: BTreeSet<Recipient>,
    pub purposes: BTreeSet<ScopeId>,
    pub venues: BTreeSet<DisclosureVenue>,
    pub forms: BTreeSet<DisclosureForm>,
    pub fields: BTreeSet<ScopeId>,
    pub byte_objects: BTreeSet<Digest>,
    pub reconstruction_inputs: BTreeSet<Digest>,
    pub required_conditions: BTreeSet<ScopeId>,
    pub validity: TimeInterval,
}
/// Exact uses of one source, including material that could reconstruct it.
/// Condition digests refer to independently checked attribution/notice or other
/// duty evidence; resolving that evidence belongs to the rights owner.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct SourceUse {
    pub fields: BTreeSet<ScopeId>,
    pub byte_objects: BTreeSet<Digest>,
    pub reconstruction_inputs: BTreeSet<Digest>,
    pub conditions: BTreeMap<ScopeId, Digest>,
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct DisclosureUse {
    pub venue: DisclosureVenue,
    pub form: DisclosureForm,
    pub sources: BTreeMap<SourceRights, SourceUse>,
}
impl DisclosureUse {
    fn is_public(&self) -> bool {
        self.venue.is_public() || self.form.requires_public_world()
    }
    fn actual_recipient<'a>(&self, viewer: &'a ViewerContext) -> &'a Recipient {
        static PUBLIC: Recipient = Recipient::Public;
        if self.is_public() { &PUBLIC } else { &viewer.recipient }
    }
    fn validate(&self) -> Result<(), ClaimError> {
        limit(self.sources.len(), MAX_RIGHTS_SOURCES, "rights.use")?;
        for usage in self.sources.values() {
            for count in [usage.fields.len(), usage.byte_objects.len(), usage.reconstruction_inputs.len(), usage.conditions.len()] {
                limit(count, MAX_RIGHTS_SOURCES, "rights.use")?;
            }
            if usage.conditions.values().any(|d| d.as_bytes().iter().all(|b| *b == 0)) {
                return Err(ClaimError::invalid("rights.conditions", "condition evidence must name a nonzero digest"));
            }
        }
        Ok(())
    }
}

/// Current policy facts supplied by their authority owner. World labels are
/// required: a synthetic world does not become Public merely through its mode.
#[derive(Clone)]
pub struct DisclosurePolicy {
    epoch: u64,
    digest: Digest,
    worlds: BTreeMap<WorldId, Label>,
    entitlements: Vec<EntitlementGrant>,
    rights: Vec<RightsGrant>,
}
impl std::fmt::Debug for DisclosurePolicy {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("DisclosurePolicy").finish_non_exhaustive()
    }
}
impl DisclosurePolicy {
    pub fn new(
        epoch: u64, worlds: Vec<(WorldId, Label)>,
        mut entitlements: Vec<EntitlementGrant>, mut rights: Vec<RightsGrant>,
    ) -> Result<Self, ClaimError> {
        if epoch == 0 { return Err(ClaimError::invalid("policy.epoch", "policy epoch is nonzero")); }
        for count in [worlds.len(), entitlements.len(), rights.len()] {
            limit(count, MAX_DISCLOSURE_ROWS, "policy.rows")?;
        }
        let mut world_map = BTreeMap::new();
        for (world, label) in worlds {
            if world_map.insert(world, label).is_some() {
                return Err(ClaimError::invalid("policy.world", "duplicate world label"));
            }
        }
        entitlements.sort_by(|a, b| a.id.cmp(&b.id));
        rights.sort_by(|a, b| a.id.cmp(&b.id));
        if entitlements.windows(2).any(|w| w[0].id == w[1].id)
            || rights.windows(2).any(|w| w[0].id == w[1].id) {
            return Err(ClaimError::invalid("policy.grant", "duplicate policy row identity"));
        }
        for grant in &entitlements {
            limit(grant.purposes.len(), MAX_LABEL_RESTRICTIONS, "policy.purposes")?;
            if grant.purposes.is_empty() || !world_map.contains_key(&grant.world) {
                return Err(ClaimError::invalid("policy.grant", "grant needs purposes and a registered world"));
            }
        }
        for grant in &rights {
            for count in [grant.recipients.len(), grant.purposes.len(), grant.venues.len(), grant.forms.len(),
                grant.fields.len(), grant.byte_objects.len(), grant.reconstruction_inputs.len(), grant.required_conditions.len()] {
                limit(count, MAX_RIGHTS_SOURCES, "policy.rights")?;
            }
            if grant.recipients.is_empty() || grant.purposes.is_empty() || grant.venues.is_empty() || grant.forms.is_empty()
                || !world_map.contains_key(&grant.world) {
                return Err(ClaimError::invalid("policy.rights", "rights grant has an empty recipient, purpose, venue or form, or unknown world"));
            }
        }
        let mut canonical = b"fpline.disclosure-policy/1\0".to_vec();
        canonical.extend_from_slice(&epoch.to_le_bytes());
        canonical.extend_from_slice(&u64::try_from(world_map.len()).expect("bounded worlds").to_le_bytes());
        for (world, label) in &world_map {
            put_world(&mut canonical, world); canonical.extend_from_slice(label.digest().as_bytes());
        }
        canonical.extend_from_slice(&u64::try_from(entitlements.len()).expect("bounded grants").to_le_bytes());
        for grant in &entitlements {
            let mut row = Vec::new();
            put_scope(&mut row, &grant.id); put_scope(&mut row, &grant.principal); put_world(&mut row, &grant.world);
            put_bytes(&mut row, &grant.compartments.canonical_bytes()); put_scopes(&mut row, &grant.purposes);
            row.push(match grant.access { EntitlementAccess::Content => 0, EntitlementAccess::Existence => 1 });
            put_interval(&mut row, grant.validity);
            canonical.extend_from_slice(hash(&row).as_bytes());
        }
        canonical.extend_from_slice(&u64::try_from(rights.len()).expect("bounded grants").to_le_bytes());
        for grant in &rights {
            let mut row = Vec::new();
            put_scope(&mut row, &grant.id); put_world(&mut row, &grant.world);
            row.extend_from_slice(grant.source.source.as_bytes()); row.extend_from_slice(grant.source.terms.as_bytes());
            row.extend_from_slice(&u64::try_from(grant.recipients.len()).expect("bounded recipients").to_le_bytes());
            for recipient in &grant.recipients { recipient.encode(&mut row); }
            put_scopes(&mut row, &grant.purposes);
            row.extend_from_slice(&u64::try_from(grant.venues.len()).expect("bounded venues").to_le_bytes());
            for venue in &grant.venues { venue.encode(&mut row); }
            row.extend_from_slice(&u64::try_from(grant.forms.len()).expect("bounded forms").to_le_bytes());
            for form in &grant.forms { row.push(form.tag()); }
            put_scopes(&mut row, &grant.fields); put_digests(&mut row, &grant.byte_objects);
            put_digests(&mut row, &grant.reconstruction_inputs); put_scopes(&mut row, &grant.required_conditions);
            put_interval(&mut row, grant.validity);
            canonical.extend_from_slice(hash(&row).as_bytes());
        }
        Ok(Self { epoch, digest: hash(&canonical), worlds: world_map, entitlements, rights })
    }
    pub const fn epoch(&self) -> u64 { self.epoch }
    pub const fn digest(&self) -> Digest { self.digest }
    fn satisfies(
        &self, label: &Label, viewer: &ViewerContext, recipient: &Recipient, access: EntitlementAccess,
    ) -> bool {
        if !label.permits_purpose(&viewer.purpose) { return false; }
        if label.is_public() { return true; }
        let Recipient::Principal(principal) = recipient else { return false; };
        label.restrictions.iter().all(|restriction| self.entitlements.iter().any(|grant|
            &grant.principal == principal && grant.world == viewer.world
            && grant.validity.contains(viewer.at) && grant.purposes.contains(&viewer.purpose)
            && (grant.access == EntitlementAccess::Content || access == EntitlementAccess::Existence)
            && grant.compartments.restrictions.contains(restriction)))
    }
    pub(crate) fn rights_allow(
        &self, manifest: &RightsManifest, viewer: &ViewerContext, usage: &DisclosureUse,
    ) -> bool {
        let recipient = usage.actual_recipient(viewer);
        // Every transitive source must be described, and every additional use
        // is checked too. A caller cannot evade a grant by omitting a manifest row.
        if !manifest.sources.iter().all(|source| usage.sources.contains_key(source)) { return false; }
        usage.sources.iter().all(|(source, used)| self.rights.iter().any(|grant|
            grant.source == *source && grant.world == viewer.world
            && grant.recipients.contains(recipient) && grant.purposes.contains(&viewer.purpose)
            && grant.venues.contains(&usage.venue) && grant.forms.contains(&usage.form)
            && grant.validity.contains(viewer.at)
            && used.fields.is_subset(&grant.fields) && used.byte_objects.is_subset(&grant.byte_objects)
            && used.reconstruction_inputs.is_subset(&grant.reconstruction_inputs)
            && grant.required_conditions.iter().all(|condition| used.conditions.contains_key(condition))))
    }
}

/// Metadata is borrowed from the guarded record; callers do not receive the
/// record's content in order to decide whether they may receive it.
#[derive(Clone, Copy)]
pub struct GuardedOutput<'a> {
    pub world: &'a WorldId,
    pub label: &'a Label,
    pub existence: &'a Existence,
    pub digest: Digest,
    pub rights: &'a RightsManifest,
}
pub struct ViewContext<'a> {
    pub viewer: &'a ViewerContext,
    pub policy: &'a DisclosurePolicy,
    pub usage: &'a DisclosureUse,
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Projected<T> {
    Visible(T),
    Redacted { digest: Digest, lane: Digest },
    NotFound,
}
impl<T> Projected<T> {
    /// Missing, hidden and wrong-world records share this protocol class. This
    /// is not a constant-time guarantee; transport scheduling remains downstream.
    pub const fn timing_class(&self) -> ProjectionTimingClass {
        match self {
            Self::Visible(_) => ProjectionTimingClass::Visible,
            Self::Redacted { .. } => ProjectionTimingClass::Redacted,
            Self::NotFound => ProjectionTimingClass::Unavailable,
        }
    }
    /// Wire form for the suppressed variants, with no input text or identities.
    pub fn suppressed_json(&self) -> Option<String> {
        match self {
            Self::Visible(_) => None,
            Self::Redacted { digest, lane } => Some(format!(
                "{{\"t\":\"redacted\",\"digest\":\"{}\",\"lane\":\"{}\"}}", digest.to_hex(), lane.to_hex())),
            Self::NotFound => Some("{\"t\":\"not_found\"}".into()),
        }
    }
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ProjectionTimingClass { Visible, Redacted, Unavailable }

/// The one lazy read guard. The payload closure runs only after current world,
/// complete compartment/purpose entitlement and independent source-right checks.
/// A public audience never receives a restricted content fingerprint.
pub fn guard<T>(
    output: Option<GuardedOutput<'_>>, context: &ViewContext<'_>, materialize: impl FnOnce() -> T,
) -> Result<Projected<T>, ClaimError> {
    let Some(output) = output else { return Ok(Projected::NotFound); };
    if output.world != &context.viewer.world { return Ok(Projected::NotFound); }
    let Some(world_label) = context.policy.worlds.get(output.world) else { return Ok(Projected::NotFound); };
    let Ok(label) = output.label.join(world_label) else { return Ok(Projected::NotFound); };
    let recipient = context.usage.actual_recipient(context.viewer);
    if context.usage.form.requires_public_world() && !world_label.is_public() { return Ok(Projected::NotFound); }
    if !context.policy.satisfies(&label, context.viewer, recipient, EntitlementAccess::Content) {
        if matches!(recipient, Recipient::Public) { return Ok(Projected::NotFound); }
        let Existence::Under(existence) = output.existence else { return Ok(Projected::NotFound); };
        let Ok(existence) = existence.join(world_label) else { return Ok(Projected::NotFound); };
        if !context.policy.satisfies(&existence, context.viewer, recipient, EntitlementAccess::Existence) {
            return Ok(Projected::NotFound);
        }
        context.usage.validate()?;
        if !context.policy.rights_allow(output.rights, context.viewer, context.usage) {
            return Err(refuse(RefusalCode::GrantConditionsExceeded, "G-RIGHTS", "the current operation exceeds the transitive source grants"));
        }
        return Ok(Projected::Redacted { digest: output.digest, lane: label.digest() });
    }
    context.usage.validate()?;
    if !context.policy.rights_allow(output.rights, context.viewer, context.usage) {
        return Err(refuse(RefusalCode::GrantConditionsExceeded, "G-RIGHTS", "the current operation exceeds the transitive source grants"));
    }
    Ok(Projected::Visible(materialize()))
}

/// Exports require full content entitlement, not merely existence entitlement.
pub fn guard_export<T>(
    output: GuardedOutput<'_>, context: &ViewContext<'_>, materialize: impl FnOnce() -> T,
) -> Result<Projected<T>, ClaimError> {
    // The export request itself already identifies an object to the trusted
    // caller; failure text remains constant and contains no label or identity.
    if output.world != &context.viewer.world {
        return Err(refuse(RefusalCode::LaneDowngrade, "NL-7", "output is not eligible for the requested recipient"));
    }
    let Some(world_label) = context.policy.worlds.get(output.world) else {
        return Err(refuse(RefusalCode::LaneDowngrade, "NL-7", "output is not eligible for the requested recipient"));
    };
    let label = output.label.join(world_label).map_err(|_| refuse(RefusalCode::LaneDowngrade, "NL-7", "output is not eligible for the requested recipient"))?;
    if (context.usage.form.requires_public_world() && !world_label.is_public())
        || !context.policy.satisfies(&label, context.viewer, context.usage.actual_recipient(context.viewer), EntitlementAccess::Content) {
        return Err(refuse(RefusalCode::LaneDowngrade, "NL-7", "output is not eligible for the requested recipient"));
    }
    guard(Some(output), context, materialize)
}

/// Survey admits only public counterparts of documents marked CEII.
pub fn check_ingest_label(label: &Label) -> Result<(), ClaimError> {
    if label.has_ceii() {
        return Err(refuse(RefusalCode::CeiiAtIngest, "G-CEII", "CEII-marked material requires its public redacted counterpart"));
    }
    Ok(())
}

/// M0 has no admitted human declassification-token mechanism.
pub fn request_declassification_m0() -> Result<(), ClaimError> {
    Err(refuse(RefusalCode::DeclassifyWithoutToken, "NL-7", "declassification requires the separately admitted human-token boundary"))
}

/// Self-redaction for logs uses the same guard, then withholds every restricted
/// payload even from its authorized author. It never materializes the value.
pub fn guard_log<T>(
    output: Option<GuardedOutput<'_>>, context: &ViewContext<'_>, materialize_public: impl FnOnce() -> T,
) -> Result<Projected<T>, ClaimError> {
    let Some(output) = output else { return Ok(Projected::NotFound); };
    let mut usage = context.usage.clone();
    if usage.is_public() && !usage.venue.is_public() {
        let name = match &usage.venue {
            DisclosureVenue::Internal(name) | DisclosureVenue::External(name) | DisclosureVenue::Public(name) => name.clone(),
        };
        usage.venue = DisclosureVenue::Public(name);
    }
    usage.form = DisclosureForm::Log;
    let log_context = ViewContext { viewer: context.viewer, policy: context.policy, usage: &usage };
    let observed = guard(Some(output), &log_context, || ())?;
    match observed {
        Projected::NotFound => Ok(Projected::NotFound),
        Projected::Redacted { digest, lane } => Ok(Projected::Redacted { digest, lane }),
        Projected::Visible(()) => {
            let Some(world_label) = context.policy.worlds.get(output.world) else { return Ok(Projected::NotFound); };
            let label = output.label.join(world_label)?;
            if label.is_public() { Ok(Projected::Visible(materialize_public())) }
            else { Ok(Projected::Redacted { digest: output.digest, lane: label.digest() }) }
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct LabelInput {
    pub digest: Digest,
    pub label: Label,
}
/// Source lineage is visible only through guard_lane_show, never through Debug
/// of a guarded record. Principal-class identity resolution remains BD-034.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct LaneExplanation {
    label: Label,
    inputs: Vec<LabelInput>,
    sender: Label,
}
impl LaneExplanation {
    pub fn new(inputs: Vec<LabelInput>, sender: Label) -> Result<Self, ClaimError> {
        let label = derive_label(&inputs.iter().map(|i| &i.label).collect::<Vec<_>>(), &sender)?;
        Ok(Self { label, inputs, sender })
    }
    pub fn label(&self) -> &Label { &self.label }
    pub fn inputs(&self) -> &[LabelInput] { &self.inputs }
    pub fn sender(&self) -> &Label { &self.sender }
}
pub fn guard_lane_show(
    output: Option<GuardedOutput<'_>>, context: &ViewContext<'_>, explanation: &LaneExplanation,
) -> Result<Projected<LaneExplanation>, ClaimError> {
    let projected = guard(output, context, || {
        let Some(output) = output else { return Err(ClaimError::invalid("lane", "missing guarded output")); };
        if !output.label.contains_all(&explanation.label) {
            return Err(refuse(RefusalCode::LaneDowngrade, "NL-7", "lane explanation is not covered by the guarded label"));
        }
        Ok(explanation.clone())
    })?;
    match projected {
        Projected::Visible(value) => value.map(Projected::Visible),
        Projected::Redacted { digest, lane } => Ok(Projected::Redacted { digest, lane }),
        Projected::NotFound => Ok(Projected::NotFound),
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub enum AliasKind { GasSystem, LiquidSystem, Operator }
#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub struct PublicAlias { kind: AliasKind, slot: u32 }
impl PublicAlias {
    pub fn new(kind: AliasKind, slot: u32) -> Result<Self, ClaimError> {
        if slot == 0 || usize::try_from(slot).map_or(true, |slot| slot > MAX_ALIAS_SLOTS) {
            return Err(ClaimError::invalid("alias.slot", "public slot must be a bounded positive ordinal"));
        }
        Ok(Self { kind, slot })
    }
    pub const fn kind(self) -> AliasKind { self.kind }
    pub const fn slot(self) -> u32 { self.slot }
    pub fn text(self) -> String {
        match self.kind {
            AliasKind::GasSystem => format!("SYS-GAS-{}", self.slot),
            AliasKind::LiquidSystem => format!("SYS-LIQ-{}", self.slot),
            AliasKind::Operator => {
                let mut n = self.slot;
                let mut chars = Vec::new();
                while n > 0 {
                    n -= 1;
                    chars.push(char::from(b'A' + u8::try_from(n % 26).expect("letter remainder")));
                    n /= 26;
                }
                format!("OPID-{}", chars.into_iter().rev().collect::<String>())
            }
        }
    }
}
#[derive(Clone)]
pub struct AliasTable {
    world: WorldId,
    release: ScopeId,
    pin: Digest,
    entries: BTreeMap<ScopeId, PublicAlias>,
}
impl std::fmt::Debug for AliasTable {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("AliasTable").finish_non_exhaustive()
    }
}
fn alias_entries(
    world: &WorldId, release: &ScopeId, assignments: Vec<(ScopeId, PublicAlias)>,
) -> Result<(BTreeMap<ScopeId, PublicAlias>, Digest), ClaimError> {
    limit(assignments.len(), MAX_ALIAS_SLOTS, "aliases")?;
    let mut entries = BTreeMap::new();
    let mut aliases = BTreeSet::new();
    for (subject, alias) in assignments {
        if entries.insert(subject, alias).is_some() || !aliases.insert(alias) {
            return Err(ClaimError::invalid("aliases", "subject and public slot must each be unique"));
        }
    }
    let mut canonical = b"fpline.alias-table/1\0".to_vec();
    put_world(&mut canonical, world);
    put_scope(&mut canonical, release);
    canonical.extend_from_slice(&u64::try_from(entries.len()).expect("bounded aliases").to_le_bytes());
    for (subject, alias) in &entries {
        put_scope(&mut canonical, subject); put_bytes(&mut canonical, alias.text().as_bytes());
    }
    Ok((entries, hash(&canonical)))
}
impl AliasTable {
    /// Prepare the byte pin for an immutable release. The pin is not a public
    /// identifier, an anonymity proof or the owner's naming permission.
    pub fn assignment_pin(world: &WorldId, release: &ScopeId, assignments: Vec<(ScopeId, PublicAlias)>) -> Result<Digest, ClaimError> {
        Ok(alias_entries(world, release, assignments)?.1)
    }
    pub fn load_pinned(
        world: WorldId, release: ScopeId, assignments: Vec<(ScopeId, PublicAlias)>, expected_pin: Digest,
    ) -> Result<Self, ClaimError> {
        let (entries, pin) = alias_entries(&world, &release, assignments)?;
        if pin != expected_pin {
            return Err(ClaimError::invalid("aliases.pin", "alias-table bytes do not match the release pin"));
        }
        Ok(Self { world, release, pin, entries })
    }
    /// Only private storage/audit owners may publish this binding in their own
    /// guarded record; the unnamed view below never carries it.
    pub fn release(&self) -> &ScopeId { &self.release }
    pub const fn pin(&self) -> Digest { self.pin }
}
/// Deliberately narrow public schema: no raw subject id, canonical digest,
/// table pin, names, locators, imported text or identifying exact values.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct UnnamedView { aliases: Vec<PublicAlias> }
impl UnnamedView {
    pub fn aliases(&self) -> &[PublicAlias] { &self.aliases }
    pub fn to_json(&self) -> String {
        format!("{{\"aliases\":[{}]}}", self.aliases.iter().map(|a| format!("\"{}\"", a.text())).collect::<Vec<_>>().join(","))
    }
}
/// All alias lookup and diagnostics occur after disclosure and rights checks.
/// Public recipients receive no digest-only fallback. The table is immutable for
/// one release; aliases make no claim of anonymity.
pub fn project_unnamed(
    output: GuardedOutput<'_>, context: &ViewContext<'_>,
    table: &AliasTable, subjects: &[ScopeId],
) -> Result<Projected<UnnamedView>, ClaimError> {
    if !context.usage.venue.is_public() || context.usage.form != DisclosureForm::UnnamedPublication {
        return Err(refuse(RefusalCode::LaneDowngrade, "INV-RB-09", "public projection requires an explicit public publication destination"));
    }
    let projected = guard_export(output, context, || {
        if table.world != *output.world {
            return Err(refuse(RefusalCode::WorldMismatch, "INV-RB-09", "alias release belongs to another world"));
        }
        limit(subjects.len(), MAX_ALIAS_SLOTS, "aliases.output")?;
        let mut aliases = BTreeSet::new();
        for subject in subjects {
            let Some(alias) = table.entries.get(subject) else {
                return Err(ClaimError::invalid("aliases.output", "release table does not cover the requested subjects"));
            };
            if !aliases.insert(*alias) {
                return Err(ClaimError::invalid("aliases.output", "duplicate subject in unnamed projection"));
            }
        }
        Ok(UnnamedView { aliases: aliases.into_iter().collect() })
    })?;
    match projected {
        Projected::Visible(value) => value.map(Projected::Visible),
        Projected::Redacted { .. } | Projected::NotFound => Ok(Projected::NotFound),
    }
}

/// Public naming is unavailable until its separately admitted scoped odr_
/// decision boundary exists. A caller-supplied id or Boolean cannot supply it.
pub fn request_public_naming_m0() -> Result<(), ClaimError> {
    Err(refuse(RefusalCode::RealPipelineNamed, "INV-RB-09", "public real-pipeline naming requires the separately admitted scoped owner decision"))
}

/// Narrow publication-boundary check for BD-254's later WorldChallenge route.
/// Named or unnamed project-internal views require current Internal entitlement
/// and the actual WorldChallenge rights scope before their closure runs.
pub fn guard_world_challenge<T>(
    output: Option<GuardedOutput<'_>>, context: &ViewContext<'_>,
    materialize_internal: impl FnOnce() -> T,
) -> Result<Projected<T>, ClaimError> {
    // WorldChallenge views are project-internal: an External recipient venue is
    // as ineligible as a Public one, even for an entitled Internal principal.
    if context.usage.form != DisclosureForm::WorldChallenge || context.usage.is_public()
        || !matches!(context.usage.venue, DisclosureVenue::Internal(_))
        || !matches!(context.viewer.recipient, Recipient::Principal(_)) {
        return Err(refuse(RefusalCode::AccessClassViolation, "G-WORLD-CHALLENGE", "the requested publication scope is not eligible"));
    }
    let internal = Label::new([Restriction::Internal])?;
    if !context.policy.satisfies(&internal, context.viewer, &context.viewer.recipient, EntitlementAccess::Content) {
        return Err(refuse(RefusalCode::AccessClassViolation, "G-WORLD-CHALLENGE", "the requested publication scope is not eligible"));
    }
    match guard(output, context, materialize_internal)? {
        Projected::Visible(value) => Ok(Projected::Visible(value)),
        _ => Err(refuse(RefusalCode::AccessClassViolation, "G-WORLD-CHALLENGE", "the requested publication scope is not eligible")),
    }
}

macro_rules! exact_privacy {
    ($($name:ty),+ $(,)?) => {$(
        impl ClassifiedOutput for $name { const OUTPUT_CLASS: OutputClass = OutputClass::Exact; }
    )+};
}
exact_privacy!(Restriction, Label, SourceRights, RightsManifest, Existence, Recipient,
    DisclosureVenue, DisclosureForm, ViewerContext, EntitlementAccess, ProjectionTimingClass,
    LabelInput, LaneExplanation, AliasKind, PublicAlias, UnnamedView, SessionTaint,
    EntitlementGrant, RightsGrant, SourceUse, DisclosureUse, DisclosurePolicy, AliasTable);
impl ClassifiedOutput for GuardedOutput<'_> { const OUTPUT_CLASS: OutputClass = OutputClass::Exact; }
impl ClassifiedOutput for ViewContext<'_> { const OUTPUT_CLASS: OutputClass = OutputClass::Exact; }
impl<T: ClassifiedOutput> ClassifiedOutput for Projected<T> {
    const OUTPUT_CLASS: OutputClass = T::OUTPUT_CLASS;
}
