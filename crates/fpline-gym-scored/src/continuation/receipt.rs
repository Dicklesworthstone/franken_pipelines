//! Replay at the scorer boundary. A report is private to its custodian.
//! The host can log its digest without exposing the timeline.
use super::*;

/// Both dated results replayed from the two attained states per cut.
/// This is the scorer's input to the consumer's separate comparison with
/// the independent oracle. No authority to qualify a stage is conveyed.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PrescribedReplay {
    scope: V,
    decisions: V,
    paired: Vec<Comparison>,
}

impl PrescribedReplay {
    pub fn scope(&self) -> &V {
        &self.scope
    }
    pub fn decisions(&self) -> &V {
        &self.decisions
    }
    pub fn comparisons(&self) -> &[Comparison] {
        &self.paired
    }
    pub fn digest(&self) -> Result<Digest> {
        fingerprint(&obj([
            ("scope", self.scope.clone()),
            ("decisions", self.decisions.clone()),
        ]))
    }
}

impl Frozen {
    /// Supply the pre-event and effective cuts in that order. No policy,
    /// arm state, path, paired rate or rule can be omitted at this boundary.
    pub fn replay_both(
        &self,
        cuts: [([&Arm; 2], &Evaluation); 2],
        controls: &Controls,
    ) -> Result<PrescribedReplay> {
        let mut decisions = vec![];
        let mut paired = vec![];
        for (cut, (arms, saved)) in Cut::ALL.into_iter().zip(cuts) {
            let record = self.replay(cut, arms, controls, saved)?;
            decisions.push((arms[0].rule.name().to_owned(), record));
            paired.extend_from_slice(&saved.paired);
        }
        self.check_reversal(&paired)?;
        Ok(PrescribedReplay {
            scope: self.evidence_scope()?,
            decisions: V::Object(decisions),
            paired,
        })
    }

    /// Restore both states, all receipts and the comparisons. Checking the
    /// two final totals alone would miss a change to the obligation dates.
    pub fn replay(
        &self,
        cut: Cut,
        arms: [&Arm; 2],
        controls: &Controls,
        saved: &Evaluation,
    ) -> Result<V> {
        let computed = self.evaluate(cut, arms, controls)?;
        require(&computed == saved, Hold::ReplayMismatch)?;
        let w = self.window();
        let mut states = vec![];
        for arm in arms {
            let state = arm.report(w)?;
            states.push(obj([("t", pin(fingerprint(&state)?)), ("state", state)]));
        }
        let mut paths = vec![];
        for path in &computed.paths {
            self.verify_policy(path.successor)?;
            require(fingerprint(&path.state_u)? == path.u, Hold::ReplayMismatch)?;
            paths.push(obj([
                ("action", V::string(path.arm.name())),
                ("policy", V::string(path.successor.policy.name())),
                ("successor", pin(path.successor.digest)),
                ("t", pin(path.t)),
                ("u", pin(path.u)),
                ("draw", pin(path.draw)),
                ("shock", V::string(&path.shock)),
                ("mass", value(path.mass)),
                ("state_u", path.state_u.clone()),
                ("payments", path.cash.reported(w)?),
            ]));
        }
        let mut pairs = vec![];
        for pair in &computed.paired {
            pairs.push(obj([
                ("policy", V::string(pair.policy.name())),
                ("rate", value(pair.rate)),
                ("result", pair.report()?),
            ]));
        }
        Ok(obj([
            ("version", V::string(RULE_VERSION)),
            ("rule", pin(self.rule_digest()?)),
            ("registration", V::string(format!("blake3:{REGISTRATION}"))),
            ("arms", V::Array(states)),
            ("paths", V::Array(paths)),
            ("paired", V::Array(pairs)),
        ]))
    }

    /// On an unresolved continuation retain booked flows and the last
    /// supported balances, never a guessed zero or a residual offset.
    pub fn withheld(&self, arm: &Arm, controls: &Controls) -> Result<V> {
        let control = self
            .validate_controls(controls)
            .err()
            .ok_or(Hold::Registration)?;
        require(arm == &self.attain(arm.cut, arm.action)?, Hold::ArmState)?;
        let registration = self.card.field("clocks")?;
        let refund = registration.field("refund")?;
        let event = self.event()?;
        let t = arm.digest(self.window)?;
        let mut due = vec![];
        let mut obligation =
            |source: &str, when: CivilDate, owner: Option<Q>, shipper: Option<Q>| {
                due.push(obj([
                    ("key", V::string(source)),
                    ("due", day(when)),
                    ("owner", owner.map_or(V::Null, value)),
                    ("shipper", shipper.map_or(V::Null, value)),
                    ("origin", pin(t)),
                ]));
            };
        let unpaid = refund
            .money("principal")?
            .checked_add(refund.money("interest")?)?;
        obligation(
            refund.text("id")?,
            arm.clocks.refund_due,
            Some(unpaid.checked_neg()?),
            Some(unpaid),
        );
        if arm.rule == Rule::FullTrueUp {
            let outstanding = arm
                .shipper_credit
                .checked_mul(Q::ONE.checked_add(event.money("interest_rate")?)?)?;
            obligation(
                "tracker",
                self.date_at(event.integer("settlement_year")?)?,
                Some(outstanding.checked_neg()?),
                Some(outstanding),
            );
        }
        if arm.installed {
            let when = self.date_at(event.integer("commitment_year")?)?;
            obligation("committed", when, Some(arm.committed.checked_neg()?), None);
            obligation("maintenance", when, None, None);
        }
        obligation(
            arm.duties.first().ok_or(Hold::Duty)?,
            arm.clocks.information_due,
            None,
            None,
        );
        obligation(
            registration.field("known_duty")?.text("id")?,
            arm.clocks.inspection_due,
            None,
            None,
        );
        obligation(
            registration.field("vintage")?.text("id")?,
            arm.clocks.vintage_final,
            None,
            None,
        );
        obligation("reassessment", arm.clocks.reassessment_due, None, None);
        let terminal = self.date_at(event.integer("terminal_year")?)?;
        obligation("demand", terminal, None, None);
        if arm.installed {
            obligation("salvage", terminal, None, None);
        }
        Ok(obj([
            ("reason", V::string(control.control())),
            ("as_of", day(arm.clocks.as_of)),
            ("booked", arm.cash.reported(self.window)?),
            ("outstanding", V::Array(due)),
            ("unbooked_value", V::Null),
            ("tail_bound", value(controls.omitted_dollars)),
        ]))
    }
}
