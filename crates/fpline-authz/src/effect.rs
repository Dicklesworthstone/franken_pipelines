//! BD-149. Reduce recorded lifecycle facts. An edge describes an admissible
//! transition after admission by the owning writer. It is never a token,
//! a release capability, or a way to dispatch a command.
use crate::{Mode, RoleKind, WorldId, mode_of};
use fpline_core::{Digest, EffectDigest};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Phase {
    Draft,
    Prepared,
    Held,
    InfoRequested,
    Rejected,
    Remediated,
    Superseded,
    Released,
    Dispatched,
    Indeterminate,
    Receipted,
    Reconciled,
    ConfirmedNotApplied,
    RegisteredForecast,
    AnalysisOnly,
    Resolved,
    Withdrawn,
    Refused,
    Expired,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Event {
    Prepare,
    Hold,
    ReviewDue,
    Ask,
    Reject,
    Answer,
    Remediate,
    RecordRelease,
    Deliver,
    Acknowledge,
    DeliveryUnknown,
    ProbeUnknown,
    ProbeApplied,
    ProbeNotApplied,
    Reconcile,
    RegisterForecast,
    NoTarget,
    Resolve,
    Withdraw,
    Refuse,
    Expire,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Error {
    WrongWorld,
    Stale,
}
impl Error {
    pub const fn code(self) -> u16 {
        match self {
            Self::WrongWorld => 305,
            Self::Stale => 561,
        }
    }
}

impl Phase {
    pub const fn pending(self) -> bool {
        matches!(self, Self::Prepared | Self::Held | Self::InfoRequested)
    }
    /// A rejected effect with a successor remains rejected for readers.
    pub const fn label(self) -> &'static str {
        match self {
            Self::Draft => "draft",
            Self::Prepared => "prepared",
            Self::Held => "held",
            Self::InfoRequested => "info_requested",
            Self::Rejected | Self::Remediated => "rejected",
            Self::Superseded => "superseded",
            Self::Released => "released",
            Self::Dispatched => "dispatched",
            Self::Indeterminate => "indeterminate",
            Self::Receipted => "receipted",
            Self::Reconciled => "reconciled",
            Self::ConfirmedNotApplied => "confirmed_not_applied",
            Self::RegisteredForecast => "registered_forecast",
            Self::AnalysisOnly => "analysis_only",
            Self::Resolved => "resolved",
            Self::Withdrawn => "withdrawn",
            Self::Refused => "refused",
            Self::Expired => "expired",
        }
    }
}

/// Single transition table for one generation. Answer and Remediate are
/// recorded on the predecessor in the same transaction as the successor.
pub fn step(mode: Mode, phase: Phase, event: Event) -> Result<Phase, Error> {
    use Event::*;
    use Phase::*;
    if (mode != Mode::Gym && (phase == Held || matches!(event, Hold | ReviewDue)))
        || (mode != Mode::Shadow
            && (matches!(phase, RegisteredForecast | AnalysisOnly | Resolved)
                || matches!(event, RegisterForecast | NoTarget | Resolve)))
        || (mode == Mode::Shadow
            && (matches!(
                phase,
                InfoRequested
                    | Rejected
                    | Remediated
                    | Superseded
                    | Released
                    | Dispatched
                    | Indeterminate
                    | Receipted
                    | Reconciled
                    | ConfirmedNotApplied
            ) || matches!(
                event,
                Ask | Reject
                    | Answer
                    | Remediate
                    | RecordRelease
                    | Deliver
                    | Acknowledge
                    | DeliveryUnknown
                    | ProbeUnknown
                    | ProbeApplied
                    | ProbeNotApplied
                    | Reconcile
            )))
    {
        return Err(Error::WrongWorld);
    }
    Ok(match (phase, event) {
        (Draft, Prepare) => Prepared,
        (Prepared, Hold) => Held,
        (Held, ReviewDue) => Prepared,
        (Prepared | Held, Ask) => InfoRequested,
        (Prepared | Held | InfoRequested, Reject) => Rejected,
        (InfoRequested, Answer) => Superseded,
        (Rejected, Remediate) => Remediated,
        (Prepared, RecordRelease) => Released,
        (Released, Deliver) => Dispatched,
        (Dispatched, Acknowledge) | (Indeterminate, ProbeApplied) => Receipted,
        (Receipted, Reconcile) => Reconciled,
        (Released | Dispatched, DeliveryUnknown) | (Indeterminate, ProbeUnknown) => Indeterminate,
        (Indeterminate, ProbeNotApplied) => ConfirmedNotApplied,
        (Prepared, RegisterForecast) => RegisteredForecast,
        (Prepared, NoTarget) => AnalysisOnly,
        (RegisteredForecast, Resolve) => Resolved,
        (p, Withdraw) if p.pending() => Withdrawn,
        (p, Expire) if p.pending() => Expired,
        (p, Refuse) if p.pending() => Refused,
        _ => return Err(Error::Stale),
    })
}

/// Frozen identity of a preparation. The caller verifies the body against
/// its CAS root and the preparer and operation key against the retained
/// record. Length prefixes keep boundaries unambiguous for arbitrary text.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Effect {
    world: WorldId,
    digest: EffectDigest,
    phase: Phase,
}
impl Effect {
    pub fn prepare(
        world: &WorldId,
        role: RoleKind,
        preparer: &str,
        key: &str,
        body_root: Digest,
        request: Digest,
    ) -> Result<Self, Error> {
        let mut bytes = b"fpline.effect.preparation/1\0".to_vec();
        for pair in [
            world.to_canonical_bytes().as_slice(),
            role.as_str().as_bytes(),
            preparer.as_bytes(),
            key.as_bytes(),
            body_root.as_bytes(),
            request.as_bytes(),
        ] {
            bytes.extend_from_slice(&(pair.len() as u64).to_be_bytes());
            bytes.extend_from_slice(pair);
        }
        Ok(Self {
            world: world.clone(),
            digest: EffectDigest::of(&bytes),
            phase: step(mode_of(world), Phase::Draft, Event::Prepare)?,
        })
    }
    pub fn id(&self) -> String {
        format!("eff_{}", self.digest)
    }
    pub const fn digest(&self) -> EffectDigest {
        self.digest
    }
    pub const fn phase(&self) -> Phase {
        self.phase
    }
    pub fn apply_record(
        &mut self,
        world: &WorldId,
        expected: EffectDigest,
        event: Event,
    ) -> Result<(), Error> {
        if world != &self.world {
            return Err(Error::WrongWorld);
        }
        if expected != self.digest {
            return Err(Error::Stale);
        }
        self.phase = step(mode_of(world), self.phase, event)?;
        Ok(())
    }
}
