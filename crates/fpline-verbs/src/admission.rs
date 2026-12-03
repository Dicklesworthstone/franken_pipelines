//! Pure retry decisions. The durable owner reads one consistent slot snapshot
//! and atomically commits a New decision with its expected predecessor.
use crate::{CanonicalRequest, FilingRoster, Key, RequestDigest, VerbError};
use fpline_envelope::Refusal;
use fpline_registry::{RuntimeId, WorldId};
use std::fmt;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Surface { InteractiveHuman, NoninteractiveHuman, Service, Agent, Mcp }

/// Authentication, role resolution and policy epochs belong to the service.
/// A successful authorization here must cover this verb, capability and key
/// scope. It is checked before either the snapshot or outcome callback runs.
pub struct AdmissionContext<'a> {
    pub active_world: &'a WorldId,
    pub authorization: Result<(), Refusal>,
    pub surface: Surface,
    pub filing_roster: Option<&'a FilingRoster>,
}

/// A typed handoff from the durable owner, never proof of durability by itself.
/// Its original outcome is intentionally accessible only through admission.
pub struct KeyRecord<T> {
    key: Key, request: RequestDigest, outcome: T, status: RuntimeId,
}
impl<T> KeyRecord<T> {
    pub fn new(key: Key, request: RequestDigest, outcome: T, status: RuntimeId) -> Self {
        Self { key, request, outcome, status }
    }
}
impl<T> fmt::Debug for KeyRecord<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("KeyRecord").finish_non_exhaustive()
    }
}
pub struct KeySnapshot<T> {
    pub existing: Option<KeyRecord<T>>,
    pub current: Option<Key>,
}
impl<T> KeySnapshot<T> {
    pub fn empty() -> Self { Self { existing: None, current: None } }
}
/// The service must compare this predecessor and record both transitions in the
/// same authority transaction. No key is claimed by returning this value.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct NewKey {
    key: Key, request: RequestDigest, expected_predecessor: Option<Key>,
}
impl NewKey {
    pub fn key(&self) -> &Key { &self.key }
    pub fn request(&self) -> RequestDigest { self.request }
    pub fn expected_predecessor(&self) -> Option<&Key> { self.expected_predecessor.as_ref() }
}
pub struct Replay<T> { outcome: T, status: RuntimeId }
impl<T> Replay<T> {
    pub fn tag(&self) -> &'static str { "already_prepared" }
    pub fn exit_code(&self) -> u8 { 0 }
    pub fn outcome(&self) -> &T { &self.outcome }
    pub fn status_reference(&self) -> &RuntimeId { &self.status }
    pub fn into_outcome(self) -> T { self.outcome }
}
impl<T> fmt::Debug for Replay<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Replay").field("tag", &"already_prepared").finish_non_exhaustive()
    }
}
#[derive(Debug)]
#[allow(clippy::large_enum_variant, reason = "Keep NewKey by value in the public admission decision and avoid allocating it on successful admission")]
pub enum Admission<T> { New(NewKey), AlreadyPrepared(Replay<T>) }

#[derive(Debug)]
pub enum AdmissionError<E> { Refused(VerbError), Unauthorized(Refusal), Lookup(E) }
impl<E> From<VerbError> for AdmissionError<E> {
    fn from(error: VerbError) -> Self { Self::Refused(error) }
}
impl<E: fmt::Display> fmt::Display for AdmissionError<E> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Refused(error) => error.fmt(f),
            Self::Unauthorized(refusal) => write!(f, "FPLINE-REF-{:03} {}", refusal.code(), refusal.title()),
            Self::Lookup(error) => write!(f, "key lookup failed: {error}"),
        }
    }
}
impl<E: fmt::Debug + fmt::Display> std::error::Error for AdmissionError<E> {}

/// Authorize first; validate current world/family/identity; only then read the
/// slot. The second callback checks current disclosure rights to BOTH the stored
/// outcome and its status reference before comparison or replay. A revoked
/// entitlement cannot recover old private bytes or learn a conflict.
///
/// The lookup must return a consistent snapshot, but this function performs no
/// I/O, locking, write or claim. BD-046 owns atomic compare-and-append.
pub fn admit<T, E, L, A>(context: &AdmissionContext<'_>, key: &Key,
    request: &CanonicalRequest, lookup: L, authorize_replay: A)
    -> Result<Admission<T>, AdmissionError<E>>
where
    L: FnOnce(&Key) -> Result<KeySnapshot<T>, E>,
    A: FnOnce(&T, &RuntimeId) -> Result<(), Refusal>,
{
    if let Err(refusal) = &context.authorization {
        return Err(AdmissionError::Unauthorized(refusal.clone()));
    }
    if key.world() != context.active_world || request.world() != context.active_world {
        return Err(VerbError::WorldMismatch.into());
    }
    if request.interactive_only() && context.surface != Surface::InteractiveHuman {
        return Err(VerbError::MintSurface.into());
    }
    if request.reserved_record()
        && !matches!(context.surface, Surface::InteractiveHuman | Surface::Service)
    { return Err(VerbError::MintSurface.into()); }
    if key.family() != request.family() { return Err(VerbError::InvalidFamily.into()); }
    if matches!(key.family(), "fc" | "pkt") {
        let roster = context.filing_roster.ok_or(VerbError::NoClaimInDomain)?;
        let origin = request.filing().ok_or(VerbError::NoClaimInDomain)?;
        roster.validate(key, origin.respondent())?;
    }
    let snapshot = lookup(key).map_err(AdmissionError::Lookup)?;
    if let Some(record) = snapshot.existing {
        if record.key != *key { return Err(VerbError::InvalidSnapshot.into()); }
        authorize_replay(&record.outcome, &record.status).map_err(AdmissionError::Unauthorized)?;
        if record.request != request.digest() { return Err(VerbError::KeyConflict.into()); }
        // Replays return the original result even when the slot's current head
        // and server-selected read anchor have since advanced.
        return Ok(Admission::AlreadyPrepared(Replay { outcome: record.outcome, status: record.status }));
    }
    // Repair probes additionally depend on target delivery and previous-probe
    // states. Key ancestry alone cannot establish eligibility. Existing replays
    // above remain valid, but a fresh probe needs the effect owner's admission.
    if matches!(key.family(), "repair" | "reconcile") {
        return Err(VerbError::LifecycleAdmissionRequired.into());
    }
    match (key.generation(), request.predecessor(), snapshot.current.as_ref()) {
        (0, None, None) => {},
        (_, Some(previous), Some(current)) if key.succeeds(previous) && previous == current => {},
        _ => return Err(VerbError::StaleAnchor.into()),
    }
    Ok(Admission::New(NewKey { key: key.clone(), request: request.digest(),
        expected_predecessor: request.predecessor().cloned() }))
}
