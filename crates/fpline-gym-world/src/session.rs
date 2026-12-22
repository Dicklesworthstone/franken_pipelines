//! Scorer-side handlers for the seven BD-147 session verbs. The gateway
//! supplies an already authenticated caller. No live or shadow activation.
use crate::{
    Bytes, Control, CrashPoint, Cursor, Domain, Error, Head, Journal, Meter, Registration, Reply,
    Result, StepRequest,
    engine::{Cut, State, Turn},
    journal::Command,
    present, token,
};
use fpline_core::Digest;
use fpline_formats::json::encode_sorted;
use fpline_gym_contract::{
    BudgetSpec, DigestHex, EngineSpec, EpisodeSpec, OpaqueEpisodeId, SimAlias, StepResult, Tier,
    TrackCard,
};
use fpline_registry::Mode;
use std::collections::BTreeMap;

#[derive(Clone, Copy)]
pub struct Caller<'a> {
    pub mode: Mode,
    pub world: &'a SimAlias,
    pub episode: &'a OpaqueEpisodeId,
    pub principal: &'a str,
}

fn gym(mode: Mode) -> Result<()> {
    if mode == Mode::Gym {
        Ok(())
    } else {
        Err(Error::OutsideGym)
    }
}

impl Caller<'_> {
    /// Check the authenticated scope before opening host storage.
    pub fn authorize(self, reg: &Registration) -> Result<()> {
        self.seat(reg).map(|_| ())
    }

    fn seat<'r>(&self, reg: &'r Registration) -> Result<&'r crate::Seat> {
        gym(self.mode)?;
        if self.world != &reg.world || self.episode != &reg.spec.episode {
            return Err(Error::Unknown);
        }
        reg.seats
            .iter()
            .find(|s| s.principal == self.principal)
            .ok_or(Error::Unknown)
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Task {
    pub id: String,
    pub card: TrackCard,
    pub budget: BudgetSpec,
    pub archetype: DigestHex,
}

/// Only registered public cards and task fields are returned. No episode,
/// campaign membership, hidden calendar, private turn or future observation.
pub fn task_list(
    mode: Mode,
    catalogue: &[(&TrackCard, &EpisodeSpec)],
    track: Option<&str>,
) -> Result<Vec<Task>> {
    gym(mode)?;
    let mut rows = BTreeMap::new();
    for (card, spec) in catalogue {
        if track.is_some_and(|key| key != card.track) {
            continue;
        }
        let card = card.canonicalized()?;
        let spec = spec.canonicalized()?;
        if card.track != spec.track
            || !spec.tiers_controlled.is_subset(&card.tiers)
            || !spec.principals.iter().all(|p| card.principals.contains(p))
        {
            return Err(Error::Invalid("task and track differ"));
        }
        let key = (card.track.clone(), spec.task.clone());
        let task = Task {
            id: spec.task,
            card,
            budget: spec.budgets,
            archetype: spec.company_archetype,
        };
        if rows.insert(key, task).is_some() {
            return Err(Error::Invalid("duplicate task"));
        }
    }
    Ok(rows.into_values().collect())
}

/// This record is held by the host. The actor receives just the handle,
/// which is stable throughout a turn regardless of sibling arrivals.
#[derive(Clone, Eq, PartialEq)]
pub struct Checkpoint {
    handle: String,
    episode: OpaqueEpisodeId,
    principal: String,
    head: Head,
    binding: Digest,
    engine: Digest,
}

impl Checkpoint {
    pub fn handle(&self) -> &str {
        &self.handle
    }
    const HEADER: &'static [u8] = b"fpline.gym.checkpoint/1";
    pub fn encode(&self) -> Vec<u8> {
        let mut b = Bytes::default();
        b.0.extend(Self::HEADER);
        b.text(&self.handle);
        b.text(self.episode.as_str());
        b.text(&self.principal);
        b.uint(self.head.sequence);
        b.digest(self.head.root);
        b.digest(self.binding);
        b.digest(self.engine);
        b.0
    }

    pub fn digest(&self) -> Digest {
        fpline_core::hash::hash(&self.encode())
    }

    pub fn decode(bytes: &[u8], expected: Digest) -> Result<Self> {
        let mut input = crate::journal::Read(bytes);
        if input.take(Self::HEADER.len())? != Self::HEADER
            || fpline_core::hash::hash(bytes) != expected
        {
            return Err(Error::Checkpoint);
        }
        let c = Self {
            handle: input.name()?,
            episode: OpaqueEpisodeId::parse(&input.name()?).map_err(|_| Error::Checkpoint)?,
            principal: input.name()?,
            head: Head {
                sequence: input.uint()?,
                root: input.digest()?,
            },
            binding: input.digest()?,
            engine: input.digest()?,
        };
        if !input.0.is_empty() || c.head.sequence == 0 || !c.handle.starts_with("ckpt_") {
            return Err(Error::Checkpoint);
        }
        Ok(c)
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct LocalReplay {
    pub decisions: u64,
    pub at: i64,
    pub log_root: Digest,
    pub action_root: Digest,
    pub observation_root: Digest,
    pub c0: Digest,
    pub c1: Digest,
    pub effects: usize,
    pub open_obligations: usize,
    pub settled_obligations: usize,
    pub invalid: bool,
    pub ended: bool,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ComparisonClass {
    C0,
    C1,
    C2,
    C3,
    C4,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum EvidenceScope {
    LocalStaging,
    IntegratedM1,
}

impl LocalReplay {
    pub fn cite(&self, scope: EvidenceScope) -> Result<Digest> {
        if scope != EvidenceScope::LocalStaging
            || self.invalid
            || !self.ended
            || !present(self.log_root)
        {
            return Err(Error::Comparison);
        }
        Ok(self.log_root)
    }

    /// A local replay comparison cannot serve as the integrated BD-328 gate.
    pub fn compare(&self, other: &Self, class: ComparisonClass) -> Result<bool> {
        if self.invalid
            || other.invalid
            || matches!(class, ComparisonClass::C3 | ComparisonClass::C4)
        {
            return Err(Error::Comparison);
        }
        Ok(self == other)
    }
}

struct Saved {
    principal: String,
    fingerprint: Digest,
    reply: StepResult,
}

pub struct Session<D: Domain, J: Journal> {
    reg: Registration,
    model: D,
    store: J,
    head: Head,
    engine: Digest,
    binding: Digest,
    state: State,
    turns: BTreeMap<String, Turn>,
    cutoff: bool,
    saved: BTreeMap<String, Saved>,
    controls: BTreeMap<(String, String, Tier), Control>,
    run_seconds: u64,
}

fn engine_pin(engine: &EngineSpec, model: &impl Domain) -> Result<Digest> {
    engine.validate()?;
    let mut b = Bytes::default();
    b.blob(&encode_sorted(&engine.to_json()).map_err(|_| Error::EngineChanged)?);
    b.digest(model.revision());
    Ok(b.root())
}

enum Mutation {
    Submit(String, Turn),
    Cutoff,
    Control(String, String, Control, Box<State>),
    Cut(Box<Cut>),
    Close(Digest),
}

impl Control {
    fn tier(&self) -> Tier {
        match self {
            Self::TakeOver { tier } | Self::Delegate { tier, .. } => *tier,
        }
    }
}

impl<D: Domain, J: Journal> Session<D, J> {
    /// Start only on an empty journal. A host must explicitly reopen its
    /// existing journal after interruption, never reset on a read failure.
    pub fn start(caller: Caller<'_>, reg: Registration, model: D, store: J) -> Result<Self> {
        caller.seat(&reg)?;
        if store.head()? != Head::EMPTY {
            return Err(Error::KeyConflict);
        }
        Self::open(reg, model, store, true, None)
    }

    /// Read the latest durable head following an infrastructure interruption,
    /// including a lost acknowledgement of an admission or a published cut.
    pub fn recover(caller: Caller<'_>, reg: Registration, model: D, store: J) -> Result<Self> {
        caller.seat(&reg)?;
        Self::open(reg, model, store, false, None)
    }

    pub fn resume(
        caller: Caller<'_>,
        reg: Registration,
        model: D,
        store: J,
        checkpoint: &Checkpoint,
        expected: Digest,
    ) -> Result<Self> {
        caller.seat(&reg)?;
        if checkpoint.episode != reg.spec.episode || checkpoint.principal != caller.principal {
            return Err(Error::Unknown);
        }
        if checkpoint.digest() != expected {
            return Err(Error::Checkpoint);
        }
        if checkpoint.engine != engine_pin(&reg.spec.engine, &model)? {
            return Err(Error::EngineChanged);
        }
        Self::open(reg, model, store, false, Some(checkpoint))
    }

    fn open(
        reg: Registration,
        model: D,
        mut store: J,
        start: bool,
        cp: Option<&Checkpoint>,
    ) -> Result<Self> {
        let observed = store.head()?;
        let engine = engine_pin(&reg.spec.engine, &model)?;
        if !start {
            if observed.sequence == 0 {
                return Err(Error::Unknown);
            }
            match Command::decode(Head::EMPTY, &store.read(1)?)? {
                Command::Start { engine: old, .. } if old == engine => (),
                Command::Start { .. } => return Err(Error::EngineChanged),
                _ => return Err(Error::Checkpoint),
            }
        }
        let binding = reg.binding(model.revision())?;
        if cp.is_some_and(|c| {
            c.binding != binding || c.head.sequence == 0 || c.head.sequence > observed.sequence
        }) {
            return Err(Error::Checkpoint);
        }
        let (state, evidence) = State::start(&reg, &model, binding)?;
        let first = Command::Start {
            registration: binding,
            engine,
        }
        .encode(Head::EMPTY, &evidence)?;
        let head = Head::EMPTY.next(&first)?;
        if start {
            store.compare_append(Head::EMPTY, &first)?;
        } else if store.read(1)? != first {
            return Err(Error::Checkpoint);
        }
        let mut session = Self {
            reg,
            model,
            store,
            head,
            engine,
            binding,
            state,
            turns: BTreeMap::new(),
            cutoff: false,
            saved: BTreeMap::new(),
            controls: BTreeMap::new(),
            run_seconds: 0,
        };
        session.validate_checkpoint(cp)?;
        for n in 2..=observed.sequence {
            let bytes = session.store.read(n)?;
            let command = Command::decode(session.head, &bytes)?;
            let (record, mutation) = session
                .prepare(command, &mut |_| Ok(()))
                .map_err(|_| Error::Checkpoint)?;
            if bytes != record {
                return Err(Error::Checkpoint);
            }
            let next = session.head.next(&bytes)?;
            session.install(next, mutation);
            session.validate_checkpoint(cp)?;
        }
        if session.head != session.store.head()? {
            return Err(Error::ConcurrentWriter);
        }
        Ok(session)
    }

    fn validate_checkpoint(&self, checkpoint: Option<&Checkpoint>) -> Result<()> {
        if let Some(cp) = checkpoint
            && cp.head.sequence == self.head.sequence
            && (self.head != cp.head || self.handle(&cp.principal) != cp.handle)
        {
            return Err(Error::Checkpoint);
        }
        Ok(())
    }

    fn prepare(
        &self,
        command: Command,
        boundary: &mut impl FnMut(CrashPoint) -> Result<()>,
    ) -> Result<(Vec<u8>, Mutation)> {
        if self.state.ended() {
            return Err(Error::Ended);
        }
        let slot = self.state.slot(&self.reg);
        if self.cutoff && !matches!(&command, Command::Publish { .. }) {
            return Err(Error::Stale { cursor: slot });
        }
        match &command {
            Command::Start { .. } => Err(Error::KeyConflict),
            Command::Submit {
                principal,
                request,
                meter,
            } => {
                let seat = self
                    .reg
                    .seats
                    .iter()
                    .find(|s| &s.principal == principal)
                    .ok_or(Error::Unknown)?;
                let turn = Turn {
                    request: request.clone(),
                    meter: *meter,
                };
                if self.turns.contains_key(principal) || self.saved.contains_key(&request.key) {
                    return Err(Error::KeyConflict);
                }
                self.state.validate_turn(&self.reg, seat, &turn)?;
                Ok((
                    command.encode(self.head, &[])?,
                    Mutation::Submit(principal.clone(), turn),
                ))
            }
            Command::Control {
                principal,
                slot: seen,
                change,
            } => {
                if seen != &slot {
                    return Err(Error::Stale { cursor: slot });
                }
                if self.turns.contains_key(principal)
                    || self
                        .controls
                        .contains_key(&(slot.clone(), principal.clone(), change.tier()))
                {
                    return Err(Error::KeyConflict);
                }
                let mut state = Box::new(self.state.clone());
                state.control(&self.reg, principal, change)?;
                Ok((
                    command.encode(self.head, &state.control_evidence()?)?,
                    Mutation::Control(slot, principal.clone(), change.clone(), state),
                ))
            }
            Command::Cutoff { slot: seen } => {
                if seen != &slot {
                    return Err(Error::Stale { cursor: slot });
                }
                let missing = self
                    .state
                    .missing_turns(&self.reg, &self.turns)?
                    .ok_or(Error::Checkpoint)?;
                Ok((command.encode(self.head, &missing)?, Mutation::Cutoff))
            }
            Command::Publish { slot: seen } => {
                if seen != &slot {
                    return Err(Error::Stale { cursor: slot });
                }
                if self.cutoff != self.state.missing_turns(&self.reg, &self.turns)?.is_some() {
                    return Err(Error::Checkpoint);
                }
                let cut =
                    Box::new(
                        self.state
                            .cut(&self.reg, &self.model, &self.turns, boundary)?,
                    );
                if self.turns.keys().ne(cut.replies.keys()) {
                    return Err(Error::Checkpoint);
                }
                Ok((
                    command.encode(self.head, &cut.evidence)?,
                    Mutation::Cut(cut),
                ))
            }
            Command::Close => {
                if !self.turns.is_empty() {
                    return Err(Error::KeyConflict);
                }
                let mut event = Bytes::default();
                event.text("fpline.gym.close/1");
                event.digest(self.state.log);
                event.text(&slot);
                event.blob(&self.state.control_evidence()?);
                Ok((
                    command.encode(self.head, &event.0)?,
                    Mutation::Close(event.root()),
                ))
            }
        }
    }

    fn install(&mut self, head: Head, mutation: Mutation) {
        match mutation {
            Mutation::Cutoff => self.cutoff = true,
            Mutation::Submit(principal, turn) => {
                self.turns.insert(principal, turn);
            }
            Mutation::Control(slot, principal, change, state) => {
                self.controls
                    .insert((slot, principal, change.tier()), change);
                self.state = *state;
            }
            Mutation::Cut(cut) => {
                self.cutoff = false;
                for ((principal, turn), reply) in std::mem::take(&mut self.turns)
                    .into_iter()
                    .zip(cut.replies.into_values())
                {
                    let fingerprint = turn.request.fingerprint();
                    self.saved.insert(
                        turn.request.key,
                        Saved {
                            principal,
                            fingerprint,
                            reply,
                        },
                    );
                }
                self.state = cut.state;
            }
            Mutation::Close(log) => {
                self.state.closed = true;
                self.state.log = log;
            }
        }
        self.head = head;
    }

    fn commit(
        &mut self,
        cmd: Command,
        boundary: &mut impl FnMut(CrashPoint) -> Result<()>,
    ) -> Result<()> {
        if self.run_seconds >= 3600 {
            return Err(Error::Interrupted(CrashPoint::BeforeRelease));
        }
        if self.engine != engine_pin(&self.reg.spec.engine, &self.model)? {
            return Err(Error::EngineChanged);
        }
        let (bytes, mutation) = self.prepare(cmd, boundary)?;
        let next = self.head.next(&bytes)?;
        self.store.compare_append(self.head, &bytes)?;
        self.install(next, mutation);
        Ok(())
    }
}

impl<D: Domain, J: Journal> Session<D, J> {
    pub fn cursor(&self, caller: Caller<'_>) -> Result<Cursor> {
        caller.seat(&self.reg)?;
        self.state.cursor(&self.reg, caller.principal)
    }

    /// Host run timer, never simulated time. Reopening resets this timer
    /// only. The episode's remaining attention, tokens and latency persist.
    pub fn set_run_elapsed(&mut self, seconds: u64) -> Result<()> {
        if seconds < self.run_seconds {
            return Err(Error::Invalid("run timer regressed"));
        }
        self.run_seconds = seconds;
        if seconds >= 3600 {
            return Err(Error::Interrupted(CrashPoint::BeforeRelease));
        }
        Ok(())
    }

    fn handle(&self, principal: &str) -> String {
        let mut b = Bytes::default();
        b.text(self.reg.spec.episode.as_str());
        b.text(principal);
        b.text(&self.state.slot(&self.reg));
        format!("ckpt_{}", &b.root().to_hex()[..32])
    }

    pub fn checkpoint_register(&self, caller: Caller<'_>) -> Result<Checkpoint> {
        caller.seat(&self.reg)?;
        if self.store.head()? != self.head {
            return Err(Error::ConcurrentWriter);
        }
        Ok(Checkpoint {
            handle: self.handle(caller.principal),
            episode: self.reg.spec.episode.clone(),
            principal: caller.principal.to_owned(),
            head: self.head,
            binding: self.binding,
            engine: self.engine,
        })
    }

    /// A handle is stable across sibling admissions in its slot. A second
    /// registration can reuse the first durable prefix only after checking
    /// its engine, principal, registration and journal membership.
    pub fn verify_registered_prefix(&self, caller: Caller<'_>, saved: &Checkpoint) -> Result<()> {
        let current = self.checkpoint_register(caller)?;
        if saved.episode != current.episode
            || saved.principal != current.principal
            || saved.handle != current.handle
        {
            return Err(Error::Unknown);
        }
        if saved.engine != current.engine {
            return Err(Error::EngineChanged);
        }
        if saved.binding != current.binding
            || saved.head.sequence == 0
            || saved.head.sequence > current.head.sequence
            || fpline_core::hash::hash(&self.store.read(saved.head.sequence)?) != saved.head.root
        {
            return Err(Error::Checkpoint);
        }
        Ok(())
    }

    pub fn prepare_control(
        &mut self,
        caller: Caller<'_>,
        slot: &str,
        change: Control,
    ) -> Result<()> {
        caller.seat(&self.reg)?;
        let key = (slot.to_owned(), caller.principal.to_owned(), change.tier());
        if let Some(old) = self.controls.get(&key) {
            return if old == &change {
                Ok(())
            } else {
                Err(Error::KeyConflict)
            };
        }
        self.commit(
            Command::Control {
                principal: caller.principal.into(),
                slot: slot.into(),
                change,
            },
            &mut |_| Ok(()),
        )
    }

    fn previous(&self, principal: &str, request: &StepRequest) -> Result<Option<Reply>> {
        if let Some(saved) = self.saved.get(&request.key) {
            if saved.principal != principal {
                return Err(Error::Lane);
            }
            if request.fingerprint() != saved.fingerprint {
                return Err(Error::KeyConflict);
            }
            return Ok(Some(Reply::Committed(Box::new(saved.reply.clone()))));
        }
        if let Some(turn) = self.turns.get(principal)
            && turn.request.key == request.key
        {
            if turn.request != *request {
                return Err(Error::KeyConflict);
            }
            return Ok(Some(Reply::AwaitingStepCommit));
        }
        Ok(None)
    }

    pub fn step(
        &mut self,
        caller: Caller<'_>,
        request: StepRequest,
        meter: Meter,
    ) -> Result<Reply> {
        self.step_with(caller, request, meter, &mut |_| Ok(()))
    }

    /// A multi-chair arrival always returns the identical opaque status.
    /// Only the frozen publication schedule can release its result.
    pub fn step_with(
        &mut self,
        caller: Caller<'_>,
        request: StepRequest,
        meter: Meter,
        boundary: &mut impl FnMut(CrashPoint) -> Result<()>,
    ) -> Result<Reply> {
        caller.seat(&self.reg)?;
        let principal = caller.principal;
        if let Some(replay) = self.previous(principal, &request)? {
            // A single-seat cut interrupted after admission needs no sibling
            // or timeout. Finish from the original durable turn and meter.
            if replay == Reply::AwaitingStepCommit && self.reg.seats.len() == 1 {
                self.publish_due(&request.slot, 0, boundary)?;
                return self.previous(principal, &request)?.ok_or(Error::Checkpoint);
            }
            return Ok(replay);
        }
        if !token(&request.slot) || request.key != State::key(&self.reg, &request.slot, principal) {
            return Err(Error::Lane);
        }
        if self.state.ended() {
            return Err(Error::Ended);
        }
        let current = self.state.slot(&self.reg);
        if current != request.slot {
            return Err(Error::Stale { cursor: current });
        }
        self.commit(
            Command::Submit {
                principal: principal.into(),
                request: request.clone(),
                meter,
            },
            boundary,
        )?;
        if self.reg.seats.len() == 1 {
            self.publish_due(&current, meter.turn_elapsed, boundary)?;
        }
        self.previous(principal, &request)?.ok_or(Error::Checkpoint)
    }

    /// Called by the host scheduler, never by a sibling turn. The slot
    /// comparison also protects against a duplicated timeout notification.
    pub fn publish_due(
        &mut self,
        slot: &str,
        elapsed: u64,
        boundary: &mut impl FnMut(CrashPoint) -> Result<()>,
    ) -> Result<bool> {
        let immediate = self.reg.seats.len() == 1 && self.turns.len() == 1;
        if !immediate && !self.cutoff && elapsed < self.reg.publish_at {
            return Ok(false);
        }
        // Once the host has observed the deadline, restart may not replace
        // an absent turn with a late submission, even with an earlier meter.
        if !self.cutoff && self.state.missing_turns(&self.reg, &self.turns)?.is_some() {
            self.commit(
                Command::Cutoff {
                    slot: slot.to_owned(),
                },
                &mut |_| Ok(()),
            )?;
        }
        self.commit(
            Command::Publish {
                slot: slot.to_owned(),
            },
            boundary,
        )?;
        boundary(CrashPoint::AfterCut)?;
        Ok(true)
    }

    pub fn close(&mut self, caller: Caller<'_>) -> Result<()> {
        caller.seat(&self.reg)?;
        if self.state.ended() {
            return Ok(());
        }
        self.commit(Command::Close, &mut |_| Ok(()))
    }

    /// Custody-side inspection. Deliberately separate from StepResult.
    pub fn evidence(&self) -> LocalReplay {
        let s = &self.state;
        let (c0, c1) = s.world.column_pins();
        LocalReplay {
            decisions: s.decision,
            at: s.now,
            log_root: s.log,
            action_root: s.action_root,
            observation_root: s.observation_root,
            c0,
            c1,
            effects: s.effects(),
            open_obligations: s.obligations.len(),
            settled_obligations: s.settled.len(),
            invalid: !s.invalid.is_empty(),
            ended: s.ended(),
        }
    }

    /// Scorer custody only. Visit the actual committed log in order, excluding
    /// transport admissions (whose order may vary). The caller must discard
    /// the stream on error. No plant bytes are appended to a CELL-EP row.
    pub fn visit_committed_log(&self, mut visit: impl FnMut(&[u8])) -> Result<()> {
        let mut head = Head::EMPTY;
        let mut root = self.binding;
        for n in 1..=self.head.sequence {
            let record = self.store.read(n)?;
            let (command, evidence) = Command::parts(head, &record)?;
            match command {
                Command::Start { .. } | Command::Publish { .. } | Command::Close => {
                    root = fpline_core::hash::hash(evidence);
                    visit(evidence);
                }
                Command::Submit { .. } | Command::Control { .. } | Command::Cutoff { .. } => {}
            }
            head = head.next(&record)?;
        }
        if root != self.state.log || head != self.head || self.store.head()? != head {
            return Err(Error::Checkpoint);
        }
        Ok(())
    }

    pub fn into_journal(self) -> J {
        self.store
    }
}

/// Inputs already authorized by the scorer. This engine checks binding to
/// the committed episode. It neither scores nor signs a receipt.
pub struct ScorerOutput<'a> {
    /// Root returned by the scorer's CAS publication of this bundle.
    pub published_bundle_root: Digest,
    pub stack_lock: Digest,
    pub receipt: &'a fpline_gym_contract::SealReceipt,
    pub score: &'a fpline_gym_contract::ScoreRecord,
    pub primary_column: &'a str,
    pub primary_unit: &'a str,
    pub publication: &'a fpline_formats::trench_m1::EpisodeRootPublication,
}

/// Only the public BD-110 record goes to the writer, never a world,
/// admission, checkpoint or full scorer receipt.
pub struct BoundPublication {
    record: fpline_formats::trench_m1::EpisodeRootPublication,
    manifest: Vec<u8>,
    stack_lock: Digest,
}

impl BoundPublication {
    pub fn record(&self) -> &fpline_formats::trench_m1::EpisodeRootPublication {
        &self.record
    }

    pub fn manifest(&self) -> &[u8] {
        &self.manifest
    }

    pub fn stack_lock(&self) -> Digest {
        self.stack_lock
    }
}

impl<D: Domain, J: Journal> Session<D, J> {
    /// Commitment-only FMT-EPISODE-1 root object for the scorer to put
    /// in CAS before presenting the observed root to the CELL-EP writer.
    /// Neither the private journal nor a seed opening crosses this boundary.
    pub fn episode_manifest(
        &self,
        receipt: &fpline_gym_contract::SealReceipt,
        stack_lock: Digest,
    ) -> Result<Vec<u8>> {
        use fpline_core::hash::hash;
        use fpline_formats::json::Value;
        use fpline_gym_contract::AccessView::CustodySealed;
        let spec = &self.reg.spec;
        let seal = receipt.canonicalized()?;
        if !self.state.ended()
            || self.store.head()? != self.head
            || !present(stack_lock)
            || seal.revealed_seed.is_some()
            || seal.episode != spec.episode
            || seal.campaign != spec.campaign
            || seal.seed_commitment != DigestHex::from_digest(self.reg.seed_commitment)
            || seal.log_root != DigestHex::from_digest(self.state.log)
        {
            return Err(Error::Checkpoint);
        }
        let pin = |d: Digest| Value::string(d.to_hex());
        encode_sorted(&Value::Object(vec![
            ("schema".into(), Value::string("FMT-EPISODE-1")),
            ("episode_id".into(), Value::string(spec.episode.as_str())),
            ("campaign_id".into(), Value::string(&spec.campaign)),
            (
                "campaign_manifest_digest".into(),
                pin(self.reg.campaign_manifest),
            ),
            ("seed_commitment".into(), pin(self.reg.seed_commitment)),
            ("log_root".into(), pin(self.state.log)),
            ("action_log_digest".into(), pin(self.state.action_root)),
            (
                "observation_digest".into(),
                pin(self.state.observation_root),
            ),
            ("scorer_receipt_id".into(), Value::string(&seal.receipt)),
            (
                "scorer_receipt_digest".into(),
                pin(hash(&seal.encode_for_view(CustodySealed)?)),
            ),
            ("stack_lock".into(), pin(stack_lock)),
        ]))
        .map_err(|_| Error::Checkpoint)
    }

    pub fn bind_cell_ep(&self, output: ScorerOutput<'_>) -> Result<BoundPublication> {
        use fpline_core::hash::hash;
        use fpline_gym_contract::AccessView::CustodySealed;
        let manifest = self.episode_manifest(output.receipt, output.stack_lock)?;
        let spec = &self.reg.spec;
        let p = output.publication;
        p.validate().map_err(|_| Error::Checkpoint)?;
        let seal = output.receipt.canonicalized()?;
        let score = output.score.canonicalized()?;
        let mut primary_columns = score
            .columns
            .iter()
            .filter(|c| c.column_id == output.primary_column);
        let primary = primary_columns.next().ok_or(Error::Checkpoint)?;
        let seed = DigestHex::from_digest(self.reg.seed_commitment);
        let aborted = self.state.aborted();
        if aborted != p.aborted_reason.is_some()
            || primary_columns.next().is_some()
            || score.member.is_some()
            || !score.seed_openings.is_empty()
            || score.campaign != spec.campaign
            || score.task != spec.task
            || score.track != spec.track
            || !score.episode_set.contains(&spec.episode)
            || !score.seed_commitments.contains(&seed)
            || score.agent_commitment != seal.agent_commitment
            || seal.score_digest
                != DigestHex::from_digest(hash(&score.encode_for_view(CustodySealed)?))
            || p.episode_id != spec.episode.as_str()
            || p.campaign_id != spec.campaign
            || p.scorer_receipt_id != seal.receipt
            || p.scorer_receipt_digest != hash(&seal.encode_for_view(CustodySealed)?)
            || p.episode_bundle_root != output.published_bundle_root
            || p.campaign_manifest_digest != self.reg.campaign_manifest
            || p.seed_commitment != self.reg.seed_commitment
            || p.action_log_digest != self.state.action_root
            || p.observation_digest != self.state.observation_root
            || p.primary_score_mantissa != primary.estimate.mantissa
            || p.primary_score_scale != primary.estimate.scale
            || p.primary_score_unit != output.primary_unit
        {
            return Err(Error::Checkpoint);
        }
        Ok(BoundPublication {
            record: p.clone(),
            manifest,
            stack_lock: output.stack_lock,
        })
    }
}
