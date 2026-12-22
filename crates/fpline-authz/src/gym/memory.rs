use super::*;
use crate::ActorKind;
use fpline_claim::Restriction;
use std::collections::{BTreeMap, BTreeSet};
use std::marker::PhantomData;

/// These are the resolved physical store identities, including backing
/// caches. An alias is resolved by the host before entering this boundary.
pub struct Enrollment {
    pub model_family: ScopeId,
    pub stores: [ScopeId; 5],
    pub clearance: Label,
    pub directs_marketing: bool,
    pub supervises: BTreeSet<ScopeId>,
    pub withdraws_for: BTreeSet<ScopeId>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[repr(usize)]
pub enum Store {
    Prompt,
    Notes,
    Retrieval,
    Vector,
    Cache,
}

pub struct Principal {
    id: ScopeId,
    function: Function,
    kind: ActorKind,
    scopes: BTreeSet<ScopeId>,
    policy: Enrollment,
    taint: Label,
    // The actual memory is content-addressed. Never return a different
    // principal's record even when its source label was public.
    latest: [Option<Digest>; 5],
}

fn tf(label: &Label) -> bool {
    label.restrictions().contains(&Restriction::NonPublicTf)
}

impl Principal {
    pub fn id(&self) -> &ScopeId {
        &self.id
    }
    pub fn model_family(&self) -> &ScopeId {
        &self.policy.model_family
    }
    pub fn scopes(&self) -> &BTreeSet<ScopeId> {
        &self.scopes
    }
    pub const fn function(&self) -> Function {
        self.function
    }
    pub const fn kind(&self) -> ActorKind {
        self.kind
    }
    pub fn taint(&self) -> &Label {
        &self.taint
    }
    pub(super) fn delegate_for(&self, preparer: &ScopeId) -> bool {
        self.policy.withdraws_for.contains(preparer)
    }
    pub(super) fn supervises(&self, subject: &Principal) -> bool {
        self.function == subject.function && self.policy.supervises.contains(subject.id())
    }
    pub(super) fn can_read(&self, label: &Label) -> bool {
        self.policy.clearance.contains_all(label)
            && !(tf(label)
                && (self.function == Function::Marketing || self.policy.directs_marketing))
    }
    fn absorb(&mut self, session: &mut Session<'_>, label: &Label) -> Admission<()> {
        let joined = self
            .taint
            .join(session.session_taint())
            .and_then(|prior| prior.join(label))
            .map_err(|_| Refusal::Wall)?;
        if !self.can_read(&joined) {
            return Err(Refusal::Wall);
        }
        session.observe(&session.world().clone(), &joined)?;
        self.taint = joined;
        Ok(())
    }
}

// Sealed markers mean a helper accepting Memory<Marketing> cannot take
// Memory<Transmission>, including for a shared generic cache implementation.
mod sealed {
    pub trait Sealed {}
}
pub trait Lane: sealed::Sealed {
    const FUNCTION: Function;
}
pub enum Transmission {}
pub enum Marketing {}
pub enum Neither {}
impl sealed::Sealed for Transmission {}
impl sealed::Sealed for Marketing {}
impl sealed::Sealed for Neither {}
impl Lane for Transmission {
    const FUNCTION: Function = Function::Transmission;
}
impl Lane for Marketing {
    const FUNCTION: Function = Function::Marketing;
}
impl Lane for Neither {
    const FUNCTION: Function = Function::Neither;
}

/// A live borrow pins the principal and exclusive session together.
/// No arbitrary store-id read/write operations exist.
///
/// ```compile_fail
/// use fpline_authz::gym::{Memory, Marketing, Transmission};
/// fn share<'a, 'r>(store: Memory<'a, 'r, Transmission>) -> Memory<'a, 'r, Marketing> { store }
/// ```
pub struct Memory<'a, 'r, L: Lane> {
    owner: &'a mut Principal,
    session: &'a mut Session<'r>,
    lane: PhantomData<L>,
}
impl<L: Lane> Memory<'_, '_, L> {
    pub fn identity(&self, store: Store) -> &ScopeId {
        &self.owner.policy.stores[store as usize]
    }
    pub fn read(&self, store: Store) -> Option<Digest> {
        self.owner.latest[store as usize]
    }
    pub fn write(&mut self, store: Store, content: Digest, inputs: &Label) -> Admission<()> {
        self.owner.absorb(self.session, inputs)?;
        self.owner.latest[store as usize] = Some(content);
        Ok(())
    }
}

pub struct Walls {
    world: WorldId,
    pin: PolicyPin,
    principals: BTreeMap<ScopeId, Principal>,
    stores: BTreeSet<ScopeId>,
}

impl Walls {
    pub fn new(world: WorldId, pin: PolicyPin) -> Admission<Self> {
        same_sim(&world, &world)?;
        Ok(Self {
            world,
            pin,
            principals: BTreeMap::new(),
            stores: BTreeSet::new(),
        })
    }

    pub fn enroll(&mut self, session: &Session<'_>, policy: Enrollment) -> Admission<()> {
        session.require_world(self.pin, &self.world)?;
        let ids: BTreeSet<_> = policy.stores.iter().cloned().collect();
        if ids.len() != policy.stores.len()
            || !ids.is_disjoint(&self.stores)
            || self.principals.contains_key(session.principal_id())
            || (session.function() == Function::Transmission && policy.directs_marketing)
        {
            return Err(Refusal::Wall);
        }
        let principal = Principal {
            id: session.principal_id().clone(),
            function: session.function(),
            scopes: session.principal_show().scopes.clone(),
            kind: session.actor_kind(),
            policy,
            taint: session.session_taint().clone(),
            latest: [None; 5],
        };
        if !principal.can_read(&principal.taint) || !principal.can_read(&principal.policy.clearance)
        {
            return Err(Refusal::Wall);
        }
        self.stores.extend(ids);
        self.principals.insert(principal.id.clone(), principal);
        Ok(())
    }

    pub(super) fn by_id(&self, id: &ScopeId) -> Admission<&Principal> {
        self.principals.get(id).ok_or(Refusal::Role)
    }

    pub fn principal(&self, session: &Session<'_>) -> Admission<&Principal> {
        session.require_world(self.pin, &self.world)?;
        let p = self.by_id(session.principal_id())?;
        if session.actor_kind() != p.kind || session.function() != p.function {
            return Err(Refusal::Role);
        }
        Ok(p)
    }

    pub fn memory<'a, 'r, L: Lane>(
        &'a mut self,
        session: &'a mut Session<'r>,
    ) -> Admission<Memory<'a, 'r, L>> {
        if self.principal(session)?.function != L::FUNCTION {
            return Err(Refusal::Wall);
        }
        let owner = self
            .principals
            .get_mut(session.principal_id())
            .ok_or(Refusal::Role)?;
        owner.absorb(session, &Label::public())?;
        Ok(Memory {
            owner,
            session,
            lane: PhantomData,
        })
    }

    /// The service invokes this before handing over bytes, including
    /// results read via what-if and docket. A renewal joins both histories.
    pub fn observe(
        &mut self,
        session: &mut Session<'_>,
        source: &WorldId,
        label: &Label,
    ) -> Admission<()> {
        self.principal(session)?;
        same_sim(&self.world, source)?;
        self.principals
            .get_mut(session.principal_id())
            .ok_or(Refusal::Role)?
            .absorb(session, label)
    }

    pub fn outbound(&self, session: &Session<'_>, inputs: &Label) -> Admission<Label> {
        let p = self.principal(session)?;
        let joined = session.outbound_label(&[p.taint(), inputs])?;
        if !p.can_read(&joined) {
            return Err(Refusal::Wall);
        }
        Ok(joined)
    }

    pub fn require_write(
        &self,
        session: &Session<'_>,
        reader: &ScopeId,
        inputs: &Label,
    ) -> Admission<Label> {
        let label = self.outbound(session, inputs)?;
        let recipient = self.by_id(reader)?;
        if !recipient.can_read(&label) {
            return Err(Refusal::Wall);
        }
        Ok(label)
    }

    pub fn require_prepare(
        &self,
        session: &Session<'_>,
        resolved: Function,
        inputs: &Label,
    ) -> Admission<Label> {
        let label = self.outbound(session, inputs)?;
        if resolved == Function::Marketing && tf(&label) {
            return Err(Refusal::Tainted);
        }
        session.require_function(self.pin, resolved)?;
        Ok(label)
    }

    pub(super) fn world(&self) -> &WorldId {
        &self.world
    }
    pub(super) fn pin(&self) -> PolicyPin {
        self.pin
    }
}
