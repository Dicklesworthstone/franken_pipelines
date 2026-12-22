//! Transactional custody. Generate into a private working copy, record
//! the request, draws and reply commitment, then acknowledge. A lost
//! acknowledgement replays the same record, without another debit or draw.
use super::*;
use authority::{Stamp, sign_fields, verify_statement};
use manifest::Window;
use protocol::{FrozenArm, Reservation};

/// The implementation holds an exclusive lease for its lifetime. Records
/// are private, immutable and durable before append returns successfully.
pub trait Journal {
    fn len(&self) -> Result<u64>;
    fn is_empty(&self) -> Result<bool> {
        Ok(self.len()? == 0)
    }
    fn read(&self, sequence: u64) -> Result<Vec<u8>>;
    fn append(&mut self, sequence: u64, bytes: &[u8]) -> Result<()>;
}

#[derive(Clone)]
pub struct StartPermit {
    episode: OpaqueEpisodeId,
    world: SimAlias,
    principal: String,
    seed: Digest,
    campaign: String,
    track: String,
    task: String,
    estimate: BudgetSpec,
}
impl StartPermit {
    /// Require the registered principal, exact estimate and the run's
    /// actual environment alias before opening any episode storage.
    pub fn authorize(
        &self,
        principal: &str,
        world: &SimAlias,
        spec: &fpline_gym_contract::EpisodeSpec,
        seed: Digest,
    ) -> Result<()> {
        check(
            self.principal == principal
                && self.task == spec.task
                && self.campaign == spec.campaign
                && self.track == spec.track
                && self.episode == spec.episode
                && spec.principals.iter().any(|p| p == principal),
            Error::Foreign,
        )?;
        check(self.world == *world, Error::World)?;
        check(self.seed == seed, Error::Replay)?;
        check(self.estimate == spec.budgets, Error::OverBudget)
    }
    fn actor(&self) -> V {
        obj([
            ("episode", V::string(self.episode.as_str())),
            ("world", V::string(self.world.as_str())),
            ("task", V::string(&self.task)),
            ("budget", self.estimate.to_json()),
            ("seed_commitment", pin(self.seed)),
        ])
    }
}

#[derive(Clone, Default)]
struct State {
    estimates: BTreeSet<String>,
    frozen: BTreeMap<String, FrozenArm>,
    reservation: Option<Reservation>,
    window: Option<Window>,
    stamp: Option<Stamp>,
    started: BTreeSet<String>,
    closed: BTreeMap<String, (Digest, SealReceipt)>,
    retirement: Option<V>,
}

struct Draws<'a> {
    source: Option<&'a mut dyn Entropy>,
    recorded: Vec<[u8; 32]>,
    used: usize,
    seen: BTreeSet<[u8; 32]>,
}
fn validate_draw(draw: [u8; 32]) -> Result<[u8; 32]> {
    check(draw != [0; 32], Error::Entropy)?;
    Ok(draw)
}
impl Entropy for Draws<'_> {
    fn window(&mut self, request: Digest, count: usize) -> Result<Vec<[u8; 32]>> {
        check(self.used == 0, Error::Replay)?;
        if let Some(source) = self.source.take() {
            self.recorded = source.window(request, count)?;
        }
        check(self.recorded.len() == count, Error::Replay)?;
        (0..count).map(|_| self.next()).collect()
    }
    fn next(&mut self) -> Result<[u8; 32]> {
        let draw = if let Some(source) = self.source.as_deref_mut() {
            let draw = validate_draw(source.next()?)?;
            self.recorded.push(draw);
            draw
        } else {
            validate_draw(*self.recorded.get(self.used).ok_or(Error::Replay)?)?
        };
        check(self.seen.insert(draw), Error::Entropy)?;
        self.used += 1;
        Ok(draw)
    }
}

pub struct Custody<J> {
    plan: Plan,
    state: State,
    journal: J,
    head: Digest,
    sequence: u64,
    key: [u8; 32],
    signing: [u8; 32],
    uncertain: bool,
}

impl<J: Journal> Custody<J> {
    pub fn open(plan: Plan, signing: [u8; 32], journal: J) -> Result<Self> {
        validate_draw(signing)?;
        let public = fpline_forecast::ed25519_pubkey_from_seed(&signing);
        check(
            plan.clock.key != public
                && plan.reviewer != public
                && plan.funding.as_ref().is_none_or(|x| x.public != public),
            Error::Invalid,
        )?;
        let key = derive_key("fpline.gym.custody.log.v1", &signing);
        let head = keyed_hash(&key, plan.pin.as_bytes());
        let mut this = Self {
            plan,
            state: State::default(),
            journal,
            head,
            sequence: 0,
            key,
            signing,
            uncertain: false,
        };
        for seq in 0..this.journal.len()? {
            let bytes = this.journal.read(seq)?;
            this.restore(&bytes).map_err(|_| Error::Replay)?;
        }
        Ok(this)
    }

    fn restore(&mut self, bytes: &[u8]) -> Result<()> {
        let record = parse(bytes).map_err(|_| Error::Replay)?;
        record.keys(&["body", "mac"])?;
        check(canonical(&record)? == bytes, Error::Replay)?;
        let body = record.field("body")?;
        let tag = keyed_hash(&self.key, &canonical(body)?);
        check(
            tag.matches_tag(record.hash("mac")?.as_bytes()),
            Error::Replay,
        )?;
        body.keys(&[
            "previous",
            "sequence",
            "principal",
            "verb",
            "args",
            "entropy",
            "result",
        ])?;
        check(
            self.head.matches_tag(body.hash("previous")?.as_bytes())
                && body.unsigned("sequence")? == self.sequence,
            Error::Replay,
        )?;
        let principal = match body.field("principal")? {
            V::Null => None,
            _ => Some(body.id("principal")?),
        };
        let recorded = body
            .rows("entropy")?
            .iter()
            .map(|x| fixed(x.as_str().ok_or(Error::Replay)?))
            .collect::<Result<_>>()?;
        let mut draws = Draws {
            source: None,
            recorded,
            used: 0,
            seen: BTreeSet::new(),
        };
        let (value, changed) = self.state.apply(
            &self.plan,
            &self.signing,
            principal,
            body.text("verb")?,
            body.field("args")?,
            &mut draws,
        )?;
        check(
            changed
                && content(&value)? == body.hash("result")?
                && draws.used == draws.recorded.len(),
            Error::Replay,
        )?;
        self.sequence = self.sequence.checked_add(1).ok_or(Error::Replay)?;
        self.head = tag;
        Ok(())
    }

    fn execute(
        &mut self,
        principal: Option<&str>,
        verb: &str,
        args: &V,
        source: &mut dyn Entropy,
    ) -> Result<V> {
        check(!self.uncertain, Error::Busy)?;
        check(canonical(args)?.len() <= 256 * 1024, Error::Invalid)?;
        let mut candidate = self.state.clone();
        let mut draws = Draws {
            source: Some(source),
            recorded: Vec::new(),
            used: 0,
            seen: BTreeSet::new(),
        };
        let (value, changed) =
            candidate.apply(&self.plan, &self.signing, principal, verb, args, &mut draws)?;
        if changed {
            let next = self.sequence.checked_add(1).ok_or(Error::Storage)?;
            let body = obj([
                ("previous", pin(self.head)),
                ("sequence", V::unsigned(self.sequence)),
                ("principal", principal.map_or(V::Null, V::string)),
                ("verb", V::string(verb)),
                ("args", args.clone()),
                (
                    "entropy",
                    V::Array(draws.recorded.iter().map(|x| V::string(hex(x))).collect()),
                ),
                ("result", pin(content(&value)?)),
            ]);
            let tag = keyed_hash(&self.key, &canonical(&body)?);
            let bytes = canonical(&obj([("body", body), ("mac", pin(tag))]))?;
            // Any indeterminate write forces recovery from the actual
            // journal. No subsequent request can observe a stale prefix.
            self.uncertain = true;
            self.journal.append(self.sequence, &bytes)?;
            self.state = candidate;
            self.sequence = next;
            self.head = tag;
            self.uncertain = false;
        } else {
            check(draws.used == 0, Error::Replay)?;
        }
        Ok(value)
    }

    /// Only authenticated principal identity is accepted from the gateway.
    /// The actor grammar cannot express a controller request.
    pub fn actor(
        &mut self,
        principal: &str,
        verb: &str,
        args: &V,
        source: &mut dyn Entropy,
    ) -> Result<V> {
        check(token(principal), Error::Foreign)?;
        self.execute(Some(principal), verb, args, source)
    }
    /// Local scorer operator only. The Unix host checks the peer before
    /// reading or decoding a message on this channel.
    pub fn control(&mut self, verb: &str, args: &V, source: &mut dyn Entropy) -> Result<V> {
        self.execute(None, verb, args, source)
    }
    pub fn start_permit(&self, principal: &str, run: u32) -> Result<StartPermit> {
        check(!self.uncertain, Error::Busy)?;
        let permit = self.state.permit(&self.plan, principal, run)?;
        check(
            self.state.started.contains(permit.episode.as_str())
                && !self.state.closed.contains_key(permit.episode.as_str()),
            Error::Foreign,
        )?;
        Ok(permit)
    }
    /// Private world adapter only. There is no wire verb for this method.
    pub fn event(&self, domain: Domain, id: &str) -> Result<Digest> {
        check(
            !self.uncertain && self.state.stamp.is_some() && self.state.retirement.is_none(),
            Error::Sealed,
        )?;
        self.state
            .window
            .as_ref()
            .ok_or(Error::Freeze)?
            .event(domain, &self.plan, id)
    }
    pub fn sequence(&self) -> u64 {
        self.sequence
    }

    fn reviewer_binding(
        &self,
        principal: &str,
        run: u32,
        fixture: &approval::Fixture,
    ) -> Result<approval::Authority> {
        check(!self.uncertain, Error::Busy)?;
        check(
            fixture.digest() == self.plan.ensemble && principal == fixture.preparer(),
            Error::Replay,
        )?;
        let p = self.state.permit(&self.plan, principal, run)?;
        check(
            self.state.started.contains(p.episode.as_str()),
            Error::Foreign,
        )?;
        let window = self.state.window.as_ref().ok_or(Error::Freeze)?;
        let mut draws = BTreeMap::new();
        for case in fixture.cases() {
            let draw = window.event(Domain::Persona, &self.plan, &case.event)?;
            let scoped = keyed_hash(draw.as_bytes(), &run.to_be_bytes());
            draws.insert(case.event.clone(), scoped);
        }
        let binding = canonical(&obj([
            ("plan", pin(self.plan.pin)),
            ("episode", V::string(p.episode.as_str())),
            ("world", V::string(p.world.as_str())),
            ("seed", pin(p.seed)),
        ]))?;
        let key = keyed_hash(
            &derive_key("fpline.gym.synthetic.episode.v1", &self.signing),
            &binding,
        )
        .into_bytes();
        Ok(approval::Authority {
            world: p.world,
            episode: p.episode,
            principal: p.principal,
            key,
            draws,
            simulator: self.plan.scorer,
            fixture: self.plan.ensemble,
            seed: p.seed,
            max_actor_calls: p.estimate.max_tool_calls,
            max_steps: p.estimate.max_steps,
        })
    }

    /// Bind an optional host journal to exactly its registered episode.
    /// Peer runs in the window retain their own log-root checks.
    pub fn approval_episode(
        &self,
        principal: &str,
        run: u32,
    ) -> Result<(&str, Option<&DigestHex>)> {
        check(!self.uncertain, Error::Busy)?;
        let episode = self
            .state
            .window
            .as_ref()
            .ok_or(Error::Freeze)?
            .binding(principal, run)?
            .episode
            .as_str();
        let sealed = self
            .state
            .closed
            .get(episode)
            .map(|(_, seal)| &seal.log_root);
        Ok((episode, sealed))
    }

    /// Private host interfaces only. A closed episode cannot issue new acts.
    pub fn approvals(
        &self,
        principal: &str,
        run: u32,
        fixture: &approval::Fixture,
    ) -> Result<approval::Authority> {
        self.start_permit(principal, run)?;
        check(self.state.retirement.is_none(), Error::Sealed)?;
        self.reviewer_binding(principal, run, fixture)
    }

    pub fn retired_approvals(
        &self,
        recipient: &str,
        run: u32,
        fixture: &approval::Fixture,
        log_root: Digest,
    ) -> Result<(approval::Authority, approval::Retired)> {
        check(recipient == self.plan.recipient, Error::Sealed)?;
        let retirement = content(self.state.retirement.as_ref().ok_or(Error::Sealed)?)?;
        let authority = self.reviewer_binding(fixture.preparer(), run, fixture)?;
        check(
            self.state
                .closed
                .get(authority.episode())
                .is_some_and(|(_, seal)| seal.log_root == DigestHex::from_digest(log_root)),
            Error::Sealed,
        )?;
        let grant = approval::Retired {
            world: authority.world.clone(),
            episode: authority.episode.clone(),
            fixture: authority.fixture,
            retirement,
            binding: authority.authenticate_cut(retirement.as_bytes()),
        };
        Ok((authority, grant))
    }
}

impl State {
    fn permit(&self, plan: &Plan, principal: &str, run: u32) -> Result<StartPermit> {
        let arm = plan.arm(principal)?;
        check(self.estimates.contains(principal), Error::Estimate)?;
        check(
            self.frozen.contains_key(principal) && self.stamp.is_some(),
            Error::Freeze,
        )?;
        let w = self.window.as_ref().ok_or(Error::Freeze)?;
        let b = w.binding(principal, run)?;
        Ok(StartPermit {
            episode: b.episode.clone(),
            world: b.world.clone(),
            principal: principal.into(),
            seed: w.seed,
            campaign: plan.campaign.clone(),
            track: plan.track.clone(),
            task: plan.task.clone(),
            estimate: arm.estimate.clone(),
        })
    }

    fn actor(&mut self, plan: &Plan, principal: &str, verb: &str, args: &V) -> Result<(V, bool)> {
        match verb {
            "gym.budget.check" => {
                args.keys(&["task"])?;
                check(args.id("task")? == plan.task, Error::Foreign)?;
                let arm = plan.arm(principal)?;
                let charge = arm.check_budget()?;
                Ok((
                    obj([
                        ("task", V::string(&plan.task)),
                        ("estimate", charge.to_json()),
                        (
                            "enrollment",
                            plan.clock
                                .enrollment(arm, self.frozen.get(principal).map(|a| a.request)),
                        ),
                    ]),
                    self.estimates.insert(principal.to_owned()),
                ))
            }
            "gym.agent.register" => {
                check(self.estimates.contains(principal), Error::Estimate)?;
                // A principal has exactly one registration slot in this plan.
                // Reject a different body under that key even after restart.
                if let Some(old) = self.frozen.get(principal) {
                    check(old.request == content(args)?, Error::KeyConflict)?;
                }
                let frozen = plan.freeze(principal, args).map_err(|_| Error::Freeze)?;
                let reply = obj([
                    ("agent_commitment", pin(frozen.commitment)),
                    ("committed_at_anchor", V::string(frozen.stamp.anchor())),
                ]);
                if let Some(old) = self.frozen.get(principal) {
                    check(
                        old.commitment == frozen.commitment
                            && old.stamp.proof == frozen.stamp.proof,
                        Error::Freeze,
                    )?;
                    return Ok((reply, false));
                }
                check(self.window.is_none(), Error::Freeze)?;
                self.frozen.insert(principal.to_owned(), frozen);
                Ok((reply, true))
            }
            "gym.start" => {
                args.keys(&["task", "run"])?;
                check(args.id("task")? == plan.task, Error::Foreign)?;
                let run = u32::try_from(args.unsigned("run")?).map_err(|_| Error::Foreign)?;
                let permit = self.permit(plan, principal, run)?;
                check(
                    self.retirement.is_none() && !self.closed.contains_key(permit.episode.as_str()),
                    Error::Foreign,
                )?;
                Ok((
                    permit.actor(),
                    self.started.insert(permit.episode.as_str().into()),
                ))
            }
            "gym.receipt.show" => {
                args.keys(&["episode"])?;
                let ep = args.id("episode")?;
                self.window
                    .as_ref()
                    .ok_or(Error::Foreign)?
                    .owner(principal, ep)?;
                let (_, r) = self.closed.get(ep).ok_or(Error::Foreign)?;
                let proof = &self.stamp.as_ref().ok_or(Error::Freeze)?.proof;
                let frozen = self.frozen.get(principal).ok_or(Error::Freeze)?;
                Ok((
                    obj([
                        ("receipt", r.to_json_for_view(AccessView::Actor)?),
                        ("agent_timestamp", V::string(hex(&frozen.stamp.proof))),
                        ("seed_timestamp", V::string(hex(proof))),
                    ]),
                    false,
                ))
            }
            "open" | "reveal" | "truth" | "key" => Err(Error::Sealed),
            "confirmation" if plan.lane == Lane::Discovery => Err(Error::Lane),
            _ => Err(Error::Visibility),
        }
    }

    fn latest_freeze(&self) -> Result<u64> {
        self.frozen
            .values()
            .map(|f| f.stamp.latest)
            .max()
            .ok_or(Error::Freeze)
    }
    fn apply(
        &mut self,
        plan: &Plan,
        signing: &[u8; 32],
        principal: Option<&str>,
        verb: &str,
        args: &V,
        source: &mut dyn Entropy,
    ) -> Result<(V, bool)> {
        if let Some(principal) = principal {
            return self.actor(plan, principal, verb, args);
        }
        match verb {
            "attempt" => {
                args.keys(&[])?;
                Ok((obj([("attempt", pin(plan.attempt(&self.frozen)?))]), false))
            }
            "reserve" => {
                check(plan.lane == Lane::Confirmation, Error::Lane)?;
                let res = plan.funding(plan.attempt(&self.frozen)?, args, self.latest_freeze()?)?;
                let changed = self.reservation.is_none();
                check(
                    self.reservation.is_none_or(|old| old.digest == res.digest),
                    Error::Unfunded,
                )?;
                self.reservation = Some(res);
                Ok((obj([("reservation", pin(res.digest))]), changed))
            }
            "draw" => {
                let attempt = plan.attempt(&self.frozen)?;
                if plan.lane == Lane::Confirmation {
                    check(self.reservation.is_some(), Error::Unfunded)?;
                }
                check(args.text("lane")? == plan.lane.as_str(), Error::Lane)?;
                let changed = self.window.is_none();
                if let Some(window) = &self.window {
                    check(window.draw_request == content(args)?, Error::Freeze)?;
                } else {
                    self.window = Some(Window::draw(
                        plan,
                        attempt,
                        self.reservation.map(|r| r.digest),
                        args,
                        source,
                    )?);
                }
                let w = self.window.as_ref().ok_or(Error::Freeze)?;
                Ok((
                    obj([
                        ("seed_commitment", pin(w.seed)),
                        ("truth_commitment", pin(w.truth)),
                    ]),
                    changed,
                ))
            }
            "commit" => {
                args.keys(&["time_receipt"])?;
                let w = self.window.as_ref().ok_or(Error::Freeze)?;
                let stamp = plan.clock.verify(w.seed, args.text("time_receipt")?)?;
                let after = self
                    .latest_freeze()?
                    .max(self.reservation.map_or(0, |r| r.charged));
                check(stamp.earliest > after, Error::Clock)?;
                let changed = self.stamp.is_none();
                check(
                    self.stamp
                        .as_ref()
                        .is_none_or(|old| old.proof == stamp.proof),
                    Error::Freeze,
                )?;
                let reply = obj([
                    ("seed_commitment", pin(w.seed)),
                    ("truth_commitment", pin(w.truth)),
                    ("time_receipt", V::string(hex(&stamp.proof))),
                ]);
                self.stamp = Some(stamp);
                Ok((reply, changed))
            }
            "close" => self.close(plan, signing, args),
            "review" => {
                args.keys(&["decision", "verification"])?;
                Ok((
                    self.review(
                        plan,
                        signing,
                        args.hash("decision")?,
                        args.hash("verification")?,
                    )?,
                    false,
                ))
            }
            "retire" => {
                args.keys(&["body", "signature"])?;
                let body = args.field("body")?;
                let actual = self.review(
                    plan,
                    signing,
                    body.hash("decision")?,
                    body.hash("verification")?,
                )?;
                check(canonical(body)? == canonical(&actual)?, Error::Replay)?;
                verify_statement(
                    &plan.reviewer,
                    b"FPLINE-GYM-RETIRE-V1\0",
                    body,
                    args.text("signature")?,
                    Error::Sealed,
                )?;
                let changed = self.retirement.is_none();
                if let Some(old) = &self.retirement {
                    check(content(old)? == content(args)?, Error::Sealed)?;
                }
                self.retirement = Some(args.clone());
                Ok((obj([("retirement", pin(content(args)?))]), changed))
            }
            "reveal" => {
                args.keys(&["recipient"])?;
                check(args.id("recipient")? == plan.recipient, Error::Sealed)?;
                let retirement = self.retirement.as_ref().ok_or(Error::Sealed)?;
                let window = self.window.as_ref().ok_or(Error::Sealed)?;
                Ok((
                    obj([
                        ("retirement", retirement.clone()),
                        ("opening", window.open()),
                    ]),
                    false,
                ))
            }
            _ => Err(Error::Invalid),
        }
    }

    fn close(&mut self, plan: &Plan, signing: &[u8; 32], args: &V) -> Result<(V, bool)> {
        args.keys(&["episode", "score", "log_root"])?;
        let ep = args.id("episode")?;
        check(self.started.contains(ep), Error::Foreign)?;
        let input = content(args)?;
        if let Some((old, receipt)) = self.closed.get(ep) {
            check(*old == input, Error::Replay)?;
            return Ok((receipt.to_json_for_view(AccessView::Actor)?, false));
        }
        check(self.retirement.is_none(), Error::Sealed)?;
        let window = self.window.as_ref().ok_or(Error::Freeze)?;
        let stamp = self.stamp.as_ref().ok_or(Error::Freeze)?;
        let b = window
            .bindings
            .iter()
            .find(|b| b.episode.as_str() == ep)
            .ok_or(Error::Foreign)?;
        let arm = self.frozen.get(&b.principal).ok_or(Error::Freeze)?;
        let score = ScoreRecord::from_json(args.field("score")?, AccessView::CustodySealed)?;
        check(
            score.campaign == plan.campaign
                && score.task == plan.task
                && score.track == plan.track
                && score.lane == plan.lane
                && score.episode_set == [b.episode.clone()]
                && score.agent_commitment == DigestHex::from_digest(arm.commitment)
                && score.seed_commitments == [DigestHex::from_digest(window.seed)],
            Error::Replay,
        )?;
        let score_digest = hash(&score.encode_for_view(AccessView::CustodySealed)?);
        let receipt_id = format!("rcpt_{}", hash(ep.as_bytes()));
        let fields = obj([
            (
                "schema",
                V::string(fpline_gym_contract::SCHEMA_SEAL_RECEIPT_V0),
            ),
            (
                "schema_version",
                V::unsigned(fpline_gym_contract::SCHEMA_VERSION_V0.into()),
            ),
            ("receipt", V::string(receipt_id)),
            ("episode", V::string(ep)),
            ("campaign", V::string(&plan.campaign)),
            ("agent_commitment", pin(arm.commitment)),
            ("committed_at_anchor", V::string(arm.stamp.anchor())),
            ("seed_commitment", pin(window.seed)),
            ("drawn_at_anchor", V::string(stamp.anchor())),
            ("truth_commitment", pin(window.truth)),
            ("ensemble_commitment", pin(window.ensemble)),
            ("member_commitment", pin(window.member)),
            ("scorer_build", pin(plan.scorer)),
            ("battery_identity", pin(plan.battery)),
            ("adv_budgets", V::Null),
            (
                "assurance_contracts",
                V::Array(vec![V::string("process_custody_v0")]),
            ),
            ("log_root", pin(args.hash("log_root")?)),
            ("score_digest", pin(score_digest)),
        ]);
        let receipt = sign_fields(signing, fields)?;
        let public = receipt.to_json_for_view(AccessView::Actor)?;
        self.closed.insert(ep.to_owned(), (input, receipt));
        Ok((public, true))
    }

    fn review(
        &self,
        plan: &Plan,
        signing: &[u8; 32],
        decision: Digest,
        verification: Digest,
    ) -> Result<V> {
        let w = self.window.as_ref().ok_or(Error::Sealed)?;
        check(
            self.closed.len() == w.bindings.len() && self.started.len() == self.closed.len(),
            Error::Sealed,
        )?;
        let key = fpline_forecast::ed25519_pubkey_from_seed(signing);
        let mut seals = vec![];
        for binding in &w.bindings {
            let (_, r) = self
                .closed
                .get(binding.episode.as_str())
                .ok_or(Error::Sealed)?;
            verify_seal(&key, r)?;
            seals.push(pin(hash(&r.encode_for_view(AccessView::Actor)?)));
        }
        Ok(obj([
            ("attempt", pin(plan.attempt(&self.frozen)?)),
            ("release", pin(plan.release)),
            ("seed_commitment", pin(w.seed)),
            ("receipts", V::Array(seals)),
            ("decision", pin(decision)),
            ("verification", pin(verification)),
            ("recipient", V::string(&plan.recipient)),
        ]))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn all_zero_draw_refused() {
        assert_eq!(validate_draw([0; 32]), Err(Error::Entropy));
        assert_eq!(validate_draw([1; 32]), Ok([1; 32]));
    }
}
