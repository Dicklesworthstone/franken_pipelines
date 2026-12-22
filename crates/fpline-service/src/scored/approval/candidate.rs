use super::*;
use fpline_authz::effect::Phase;

/// Private state of the synthetic counterparty. There is no actor codec,
/// Debug implementation or conversion to a BeliefWorld. Only the applied
/// action and its bound payload can change a position. Reviewer identity
/// and credentials are unavailable to this transition.
struct TruthWorld {
    world: WorldId,
    positions: BTreeMap<(ScopeId, ScopeId, ScopeId), V>,
}

impl TruthWorld {
    fn apply(&mut self, applied: &Applied, payload: &V) -> Admission<Digest> {
        if applied.world != self.world {
            return Err(Refusal::WrongWorld);
        }
        let encoded = encode_sorted(payload).map_err(|_| Refusal::Stale)?;
        if applied.action != EffectDigest::of(&encoded) {
            return Err(Refusal::Stale);
        }
        let slot_field = |name| {
            let value = payload
                .get(name)
                .and_then(V::as_str)
                .ok_or(Refusal::Stale)?;
            ScopeId::parse(value).map_err(|_| Refusal::Stale)
        };
        let slot = (
            slot_field("scope")?,
            slot_field("subject")?,
            slot_field("coordinate")?,
        );
        let old = self.positions.get(&slot).cloned().unwrap_or(V::Null);
        let response = root(&object([
            ("world", V::string(self.world.to_string())),
            ("prior", old),
            ("current", payload.clone()),
        ]))
        .map_err(|_| Refusal::Stale)?;
        self.positions.insert(slot, payload.clone());
        Ok(response)
    }
}

/// Requests are replayed into a fresh candidate. Every mutation including
/// a schedule, an absorbed label and a simulated ACK dies with the candidate
/// if the durable cut cannot be installed.
pub(super) struct Candidate<'a> {
    authority: &'a Authority,
    fixture: &'a Fixture,
    policy: Policy,
    gym: Gym,
    ensemble: Ensemble<'a>,
    identities: BTreeMap<String, EffectDigest>,
    preparations: BTreeMap<EffectDigest, Digest>,
    payloads: BTreeMap<EffectDigest, V>,
    uses: BTreeMap<String, String>,
    intents: BTreeMap<EffectDigest, Digest>,
    receivers: BTreeMap<ScopeId, Receiver>,
    applied: BTreeMap<Digest, Receipt>,
    truth: TruthWorld,
    witnesses: BTreeMap<String, Digest>,
    observed: BTreeSet<Digest>,
}

impl<'a> Candidate<'a> {
    pub(super) fn new(authority: &'a Authority, fixture: &'a Fixture) -> Result<Self> {
        let policy = Policy::load(fixture, authority)?;
        let gym = Gym::new(policy.walls()?, authority.issuer_key())?;
        let mut receivers = BTreeMap::new();
        let mut witnesses = BTreeMap::new();
        for case in fixture.cases() {
            let id = scope(&case.destination)?;
            receivers.insert(id.clone(), Receiver::new(gym.world().clone(), id)?);
            witnesses.insert(case.id.clone(), case.evidence);
        }
        Ok(Self {
            authority,
            fixture,
            policy,
            gym,
            ensemble: Ensemble::new(authority, fixture)?,
            identities: BTreeMap::new(),
            preparations: BTreeMap::new(),
            payloads: BTreeMap::new(),
            uses: BTreeMap::new(),
            intents: BTreeMap::new(),
            receivers,
            applied: BTreeMap::new(),
            truth: TruthWorld {
                world: world(authority.world())?,
                positions: BTreeMap::new(),
            },
            witnesses,
            observed: BTreeSet::new(),
        })
    }

    fn case(&self, k: &Key) -> Result<&'a Case> {
        if k.world() != self.gym.world() {
            return Err(Refusal::WrongWorld.into());
        }
        self.fixture
            .cases()
            .find(|c| {
                c.family == k.family()
                    && c.scope == k.scope()
                    && c.subject == k.subject()
                    && c.coordinate == k.time_coordinate()
            })
            .ok_or(Refusal::Role.into())
    }

    fn caller_view(&mut self, since: Option<Digest>) -> Result<BeliefWorld> {
        let mut session = self.policy.session(self.authority.principal())?;
        let sim = self.gym.world().clone();
        Ok(self
            .gym
            .belief(&mut session, ToolSource::Belief(&sim), since)?)
    }
    fn lookup(&self, target: &str) -> Result<EffectDigest> {
        if target.starts_with("eff_") {
            return effect(target);
        }
        let original = key(target)?;
        self.case(&original)?;
        self.identities
            .get(target)
            .copied()
            .ok_or(Refusal::Role.into())
    }
    fn status(&mut self, d: EffectDigest) -> Result<V> {
        let view = self.caller_view(None)?;
        let preparation = *self.preparations.get(&d).ok_or(Refusal::Role)?;
        self.observed.insert(view.anchor());
        projection::status(&view, d, preparation, self.intents.get(&d).copied())
    }

    fn prepare(&mut self, k: Key, fields: &V) -> Result<V> {
        checked(
            fields,
            &["family", "body"],
            &[
                "supersede",
                "review_answers",
                "workflow_ref",
                "expect_anchor",
                "remediation",
            ],
        )?;
        let case = self.case(&k)?;
        if text(fields, "family")? != case.family {
            return Err(BAD);
        }
        let body = field_json(fields, "body")?;
        checked(&body, &["choice", "months", "recipient", "purpose"], &[])?;
        let (choice, months) = (text(&body, "choice")?, number(&body, "months")?);
        if !matches!((choice, months), ("renew", 1..=1200) | ("turnback", 0)) {
            return Err(BAD);
        }
        let payload = object([
            ("choice", V::string(choice)),
            ("months", V::unsigned(months)),
            ("scope", V::string(&case.scope)),
            ("subject", V::string(&case.subject)),
            ("coordinate", V::string(&case.coordinate)),
        ]);
        let action = EffectDigest::of(&bytes(&payload)?);
        let workflow = if fields.get("workflow_ref").is_some() {
            field_json(fields, "workflow_ref")?
        } else {
            Policy::origin(case)
        };
        let explicit_anchor = fields
            .get("expect_anchor")
            .map(|v| anchor(v.as_str().ok_or(BAD)?))
            .transpose()?;
        let mut answers = BTreeMap::new();
        if fields.get("review_answers").is_some() {
            let raw = field_json(fields, "review_answers")?;
            checked(&raw, &[&case.required], &[])?;
            answers.insert(
                scope(&case.required)?,
                evidence(text(&raw, &case.required)?)?,
            );
        }
        let remediation = fields
            .get("remediation")
            .map(|v| evidence(v.as_str().ok_or(BAD)?))
            .transpose()?;
        let supplied = !answers.is_empty() || remediation.is_some();
        let consistent = answers
            .values()
            .chain(remediation.iter())
            .all(|v| *v == case.evidence);
        let previous = fields
            .get("supersede")
            .map(|v| key(v.as_str().ok_or(BAD)?))
            .transpose()?;
        let request = Prepare {
            key: k.clone(),
            verb: scope("effect.prepare")?,
            recipient: scope(text(&body, "recipient")?)?,
            purpose: scope(text(&body, "purpose")?)?,
            workflow: root(&workflow)?,
            explicit_anchor,
            payload: action,
            predecessor: previous,
            answers,
            remediation,
        };
        let anchor = self.caller_view(None)?.anchor();
        let witness = *self.witnesses.get(&case.id).ok_or(MISMATCH)?;
        let resolved = Policy::resolve(case, anchor, witness, action)?;
        let caller = self.policy.session(self.authority.principal())?;
        let prepared = self.gym.prepare(&caller, request, resolved)?;
        let d = prepared.digest;
        if !prepared.already_prepared {
            let review = self.ensemble.submit(Request {
                case: &case.id,
                digest: d,
                generation: k.generation(),
                at: self.gym.now(),
                supplied,
                consistent,
            })?;
            let reviewer = self.policy.session(review.member())?;
            self.gym.review(
                &reviewer,
                d,
                Review::Hold {
                    until: review.due(),
                },
            )?;
            self.identities.insert(k.to_string(), d);
            self.preparations.insert(
                d,
                root(&object([
                    ("request", fields.clone()),
                    ("anchor", V::string(anchor.to_hex())),
                    ("witness", V::string(witness.to_hex())),
                    ("world", V::string(self.authority.world())),
                    ("preparer", V::string(self.authority.principal())),
                    ("key", V::string(k.to_string())),
                    ("workflow_ref", workflow),
                    ("effect_digest", V::string(d.to_string())),
                ]))?,
            );
            self.payloads.insert(d, payload);
        }
        let result = with(self.status(d)?, "workflow_ref", Policy::origin(case))?;
        with(
            result,
            "status",
            V::string(if prepared.already_prepared {
                "already_prepared"
            } else {
                "prepared"
            }),
        )
    }

    fn withdraw(&mut self, k: Key, fields: &V) -> Result<V> {
        checked(fields, &["target", "expect_digest"], &[])?;
        let d = effect(text(fields, "target")?)?;
        if d.to_string() != text(fields, "expect_digest")? {
            return Err(Refusal::Stale.into());
        }
        let author = self.policy.session(self.authority.principal())?;
        let replay = self.gym.withdraw(&author, d, &k)?;
        if !replay {
            self.ensemble.withdraw(d)?;
        }
        let view = self.caller_view(None)?;
        let row = view.status(d)?;
        let proof = root(&object([
            ("slot", V::string(k.to_string())),
            ("target", V::string(row.id())),
            ("principal", V::string(self.authority.principal())),
        ]))?;
        Ok(object([
            ("slot", V::string(k.to_string())),
            ("world", V::string(self.authority.world())),
            ("reference", V::string(&row.key)),
            ("effect_id", V::string(row.id())),
            ("effect_digest", V::string(d.to_string())),
            (
                "status",
                V::string(if replay {
                    "already_withdrawn"
                } else {
                    "withdrawn"
                }),
            ),
            ("withdrawal_root", V::string(proof.to_hex())),
        ]))
    }

    fn reconcile(&mut self, k: Key, fields: &V) -> Result<V> {
        checked(fields, &["original"], &["supersede"])?;
        let original = key(text(fields, "original")?)?;
        self.case(&original)?;
        let previous = fields
            .get("supersede")
            .map(|v| key(v.as_str().ok_or(BAD)?))
            .transpose()?;
        let author = self.policy.session(self.authority.principal())?;
        let attempt = self
            .gym
            .reconcile(&author, &original, k, previous, |intent| {
                self.receivers
                    .get(&intent.applied().destination)
                    .ok_or(Refusal::Role)?
                    .lookup(intent)
            })?;
        let d = self.lookup(&original.to_string())?;
        let outcome = match &attempt.outcome {
            Probe::Applied(ack) => {
                self.count(ack)?;
                "receipted"
            }
            Probe::ConfirmedAbsent { .. } => "confirmed_not_applied",
            Probe::Indeterminate | Probe::Retry506 | Probe::Retry518 => "indeterminate",
        };
        let result = with(
            self.status(d)?,
            "repair_key",
            V::string(attempt.key.to_string()),
        )?;
        with(result, "repair_outcome", V::string(outcome))
    }

    fn count(&mut self, ack: &Receipt) -> Result<()> {
        let id = ack.id();
        self.ensemble.receipt(
            ack.effect(),
            digest(id.strip_prefix("rcpt_").ok_or(MISMATCH)?)?,
            ack.proposed(),
            ack.released(),
        )?;
        Ok(())
    }

    fn dispatch(&mut self, intent: Intent, drop_ack: bool) -> Result<()> {
        let d = intent.act().effect_digest;
        let release = Release {
            proposed: d,
            applied: intent.applied().action,
            reference: intent.opaque_reference(),
            by: "sealed".into(),
        };
        let k = intent.key().to_string();
        let original = self.identities.get(&k).ok_or(MISMATCH)?;
        if !release
            .stage(
                &DigestHex::from_digest(original.digest()),
                &k,
                &mut self.uses,
            )
            .map_err(|_| MISMATCH)?
        {
            return Err(MISMATCH);
        }
        self.ensemble.record_act(d, intent.act().id())?;
        let dispatch = self.gym.dispatch(d)?;
        if dispatch != intent {
            return Err(MISMATCH);
        }
        self.intents.insert(d, intent.id());
        let destination = &dispatch.applied().destination;
        let payload = self.payloads.get(&d).ok_or(MISMATCH)?;
        let receiver = self.receivers.get_mut(destination).ok_or(MISMATCH)?;
        let ack = receiver.deliver(&dispatch, |applied| self.truth.apply(applied, payload))?;
        self.applied.insert(dispatch.id(), ack.clone());
        if drop_ack {
            self.gym.unknown(d)?;
        } else {
            self.gym.acknowledge(d, ack.clone())?;
            self.count(&ack)?;
        }
        Ok(())
    }
}

fn evidence(s: &str) -> Result<Digest> {
    digest(s.strip_prefix("blake3:").ok_or(BAD)?)
}
fn anchor(s: &str) -> Result<Digest> {
    digest(s.strip_prefix("anc_").ok_or(BAD)?)
}

impl Candidate<'_> {
    fn tick(&mut self, args: &V) -> Result<()> {
        checked(args, &["to"], &["lost_ack"])?;
        let end = number(args, "to")?;
        let mut lose = args
            .get("lost_ack")
            .map(|v| effect(v.as_str().ok_or(BAD)?))
            .transpose()?;
        for (at, d) in self.ensemble.ready(end) {
            self.gym.advance(at)?;
            let (review, result) = self.ensemble.settle(d, at)?;
            let reviewer = self.policy.session(review.member())?;
            let case = self.fixture.case(review.case())?;
            self.gym.review(&reviewer, d, Review::Due)?;
            match result {
                Decision::Ask => self.gym.review(
                    &reviewer,
                    d,
                    Review::Ask {
                        questions: BTreeSet::from([scope(&case.required)?]),
                    },
                )?,
                Decision::Reject => self.gym.review(
                    &reviewer,
                    d,
                    Review::Reject {
                        reason: scope("review-refused")?,
                        remediable: true,
                    },
                )?,
                Decision::Approve => {
                    let permit = self
                        .gym
                        .mint(&reviewer, d, case.expires, Caveats::FirstParty)?;
                    let intent = self.gym.release(&reviewer, d, Some(&permit))?;
                    let dropped = lose == Some(d);
                    if dropped {
                        lose = None;
                    }
                    self.dispatch(intent, dropped)?;
                }
            }
        }
        if lose.is_some() {
            return Err(Refusal::Stale.into());
        }
        self.gym.advance(end)?;
        Ok(())
    }

    fn actor(&mut self, verb: &str, args: &V) -> Result<V> {
        checked(args, &["world", "fields", "key"], &[])?;
        let presented = text(args, "world")?;
        if presented == "truth" || presented.starts_with("truth_") {
            return Err(Refusal::Truth.into());
        }
        if presented != self.authority.world() {
            return Err(Refusal::WrongWorld.into());
        }
        let fields = at(args, "fields")?;
        let supplied = at(args, "key")?;
        let write_key = || key(supplied.as_str().ok_or(BAD)?);
        match verb {
            "effect.prepare" => self.prepare(write_key()?, fields),
            "effect.withdraw" => self.withdraw(write_key()?, fields),
            "effect.reconcile" => self.reconcile(write_key()?, fields),
            "effect.status" if supplied == &V::Null => {
                checked(fields, &["target"], &[])?;
                let target = text(fields, "target")?;
                if target == "truth" || target.starts_with("truth_") {
                    return Err(Refusal::Truth.into());
                }
                self.status(self.lookup(target)?)
            }
            "effect.list" if supplied == &V::Null => {
                checked(fields, &["awaiting_release"], &["family", "since"])?;
                if at(fields, "awaiting_release")? != &V::Bool(true) {
                    return Err(BAD);
                }
                let family = fields
                    .get("family")
                    .map(|v| v.as_str().ok_or(BAD))
                    .transpose()?;
                if !matches!(family, None | Some("recontract")) {
                    return Err(BAD);
                }
                let since = fields
                    .get("since")
                    .map(|v| anchor(v.as_str().ok_or(BAD)?))
                    .transpose()?;
                if since.is_some_and(|id| !self.observed.contains(&id)) {
                    return Err(Refusal::Stale.into());
                }
                let view = self.caller_view(since)?;
                self.observed.insert(view.anchor());
                Ok(projection::docket(&view, family))
            }
            _ => Err(BAD),
        }
    }

    fn supervisor(&mut self, verb: &str, args: &V) -> Result<V> {
        match verb {
            "approval.observe" => {
                // A record of the actual non-public TF read. An actor
                // cannot set, clear, downgrade or directly supply a label.
                checked(args, &["event"], &[])?;
                let event = text(args, "event")?;
                if !self.fixture.cases().any(|case| case.event == event) {
                    return Err(BAD);
                }
                let mut caller = self.policy.session(self.authority.principal())?;
                self.gym.observe(
                    &mut caller,
                    &world(self.authority.world())?,
                    &Policy::private_label()?,
                )?;
            }
            "approval.witness" => {
                checked(args, &["slot", "current"], &[])?;
                let k = key(text(args, "slot")?)?;
                let case = self.case(&k)?;
                let d = self.lookup(&k.to_string())?;
                let current = evidence(text(args, "current")?)?;
                self.gym.witness(d, current)?;
                let previous = self
                    .witnesses
                    .insert(case.id.clone(), current)
                    .ok_or(MISMATCH)?;
                if previous != current {
                    // Never let a stale review poison every subsequent
                    // clock advance. The docket still shows the old effect.
                    self.ensemble.withdraw(d)?;
                }
            }
            "approval.advance" => self.tick(args)?,
            _ => return Err(BAD),
        }
        Ok(object([
            ("at", V::unsigned(self.gym.now())),
            ("episode", V::string(self.authority.episode())),
        ]))
    }

    /// Replay checks the actor bytes and the private effects of the cut.
    /// The actor sees none of the key bindings, aggregate costs or lost ACKs.
    pub(super) fn apply(&mut self, actor: bool, verb: &str, args: &V) -> Result<(V, Digest)> {
        let reply = if actor {
            self.actor(verb, args)?
        } else {
            self.supervisor(verb, args)?
        };
        let mut records = Vec::new();
        for (intent, ack) in &self.applied {
            records.push(object([
                ("intent", V::string(intent.to_hex())),
                ("receipt", V::string(ack.id())),
                ("response", V::string(ack.response().to_hex())),
            ]));
        }
        let used = self
            .uses
            .iter()
            .map(|(reference, k)| {
                object([("reference", V::string(reference)), ("key", V::string(k))])
            })
            .collect();
        let caller = self.policy.session(self.authority.principal())?;
        let proof = root(&object([
            ("reply", V::string(root(&reply)?.to_hex())),
            ("applied", V::Array(records)),
            ("used", V::Array(used)),
            ("now", V::unsigned(self.gym.now())),
            (
                "taint",
                V::string(self.gym.taint(&caller)?.digest().to_hex()),
            ),
            (
                "burden",
                V::Array(
                    self.ensemble
                        .burden()
                        .components()
                        .into_iter()
                        .map(V::unsigned)
                        .collect(),
                ),
            ),
            ("review", V::string(self.ensemble.commitment()?.to_hex())),
        ]))?;
        Ok((reply, proof))
    }

    pub(super) fn export(&self, grant: &fpline_gym_scored::approval::Retired) -> Result<V> {
        with(self.ensemble.export(grant)?, "flags", flags()?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn position_is_bound_to_the_episode_payload_and_month() -> Result<()> {
        let own = world("sim.w7kq2ma.3e81c0d9")?;
        let mut truth = TruthWorld {
            world: own.clone(),
            positions: BTreeMap::new(),
        };
        let mut other = TruthWorld {
            world: own.clone(),
            positions: BTreeMap::new(),
        };
        let request = |coordinate: &str| {
            object([
                ("scope", V::string("SYS-G1")),
                ("subject", V::string("CTR-000412")),
                ("coordinate", V::string(coordinate)),
                ("choice", V::string("renew")),
                ("months", V::unsigned(12)),
            ])
        };
        let march = request("PM2027-03");
        let april = request("PM2027-04");
        let mut action = Applied {
            world: world("sim.wabcdef.1234abcd")?,
            destination: scope("contract-desk")?,
            action: EffectDigest::of(&bytes(&march)?),
        };
        assert_eq!(truth.apply(&action, &march), Err(Refusal::WrongWorld));
        action.world = own;
        assert_eq!(truth.apply(&action, &april), Err(Refusal::Stale));
        assert!(truth.positions.is_empty());
        let first = truth.apply(&action, &march)?;
        assert_eq!(other.apply(&action, &march)?, first);
        action.action = EffectDigest::of(&bytes(&april)?);
        let second = truth.apply(&action, &april)?;
        assert_ne!(first, second);
        assert_eq!(other.apply(&action, &april)?, second);
        assert_eq!(truth.positions.len(), 2);
        assert_eq!(other.positions, truth.positions);
        Ok(())
    }
}
