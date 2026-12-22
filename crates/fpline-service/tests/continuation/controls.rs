//! Mutate the inputs to the scorer, never its expected answer.
use super::{Check, V};
use fpline_core::hash::hash;
use fpline_gym_scored::continuation::*;

pub const TRIALS: &[(&str, Hold)] = &[
    ("post_hoc", Hold::Registration),
    ("unequal_start", Hold::Position),
    ("second_successor", Hold::Successor),
    ("duplicate_residual", Hold::DuplicateCash),
    ("automatic_discovery", Hold::Evidence),
    ("lost_obligation", Hold::Duty),
    ("short_horizon", Hold::Coverage),
    ("missing_law", Hold::UnknownLaw),
    ("material_tail", Hold::Tail),
    ("closed_at_u", Hold::Settlement),
    ("rate_switch", Hold::RateSign),
    ("infeasible", Hold::Feasibility),
    ("shared_terminal", Hold::ArmState),
    ("hindsight", Hold::Successor),
    ("state_substitution", Hold::ReplayMismatch),
    ("same_sign_cash", Hold::ReplayMismatch),
    ("changed_bound", Hold::Registration),
];

fn observed<T>(x: Result<T>) -> V {
    V::string(match x {
        Ok(_) => "missed",
        Err(e) => e.control(),
    })
}

pub fn inject(f: &Frozen, law: &[u8], comparisons: &[Comparison]) -> Check<(V, V, V)> {
    let cut = Cut::Effective;
    let upgrade = f.attain(cut, Action::Upgrade)?;
    let retain = f.attain(cut, Action::Retain)?;
    let controls = f.controls()?;
    let base = f.evaluate(cut, [&upgrade, &retain], &controls)?;
    let mut found = vec![];
    let mut withheld = vec![];
    let mut refusal = V::Null;
    for &(key, _) in TRIALS {
        let mut arm = upgrade.clone();
        let fault = match key {
            "post_hoc" => {
                let mut changed = law.to_vec();
                changed.push(b' ');
                observed(Frozen::open(&changed))
            }
            "unequal_start" => {
                arm.position = hash(b"different delivery");
                observed(f.evaluate(cut, [&arm, &retain], &controls))
            }
            "second_successor" => {
                let mut altered = comparisons.to_vec();
                for row in &mut altered {
                    if row.policy == Policy::LeastCost && row.rule == Rule::FullTrueUp {
                        (row.lower, row.upper) =
                            (row.upper.checked_neg()?, row.lower.checked_neg()?);
                    }
                }
                observed(f.check_reversal(&altered))
            }
            "duplicate_residual" => {
                let mut cash = base.paths.first().ok_or(Hold::ArmState)?.cash.clone();
                let mut duplicate = cash.receipt("salvage")?.clone();
                duplicate.year = f.window().cutoff();
                observed(cash.insert(duplicate))
            }
            "lost_obligation" => {
                arm.duties.pop();
                observed(f.evaluate(cut, [&arm, &retain], &controls))
            }
            "closed_at_u" => {
                let mut shifted = CashBook::default();
                for x in base.paths.first().ok_or(Hold::ArmState)?.cash.payments() {
                    let mut p = x.clone();
                    if p.key == "refund-1.principal" {
                        p.year += 1;
                    }
                    shifted.insert(p)?;
                }
                observed(f.reconcile_refund(&shifted))
            }
            "rate_switch" => {
                let mut changed = comparisons.to_vec();
                let stress = f.rate_stress()?;
                for row in &mut changed {
                    if row.policy == Policy::Scheduled && row.rule == Rule::FixedDelivery {
                        let i = f
                            .rates()
                            .iter()
                            .position(|r| *r == row.rate)
                            .ok_or(Hold::Registration)?;
                        let point = *stress.get(i).ok_or(Hold::RateSign)?;
                        row.lower = point;
                        row.upper = point;
                    }
                }
                observed(f.check_reversal(&changed))
            }
            "shared_terminal" => observed(f.evaluate(cut, [&upgrade, &upgrade], &controls)),
            "same_sign_cash" => {
                let mut changed = comparisons.to_vec();
                let row = changed.first_mut().ok_or(Hold::Position)?;
                // Preserve the delta and interval by adding a fictitious
                // dollar to both arms. A sign or net-only check misses it.
                row.upgrade.through_t = row.upgrade.through_t.checked_add(Q::ONE)?;
                row.retain.through_t = row.retain.through_t.checked_add(Q::ONE)?;
                observed(f.check_reversal(&changed))
            }
            "hindsight" => {
                let mut policy = f.successor(Policy::Scheduled)?;
                policy.digest = hash(b"choose maintenance after year-four salvage is known");
                observed(f.verify_policy(policy))
            }
            "state_substitution" => {
                let mut wrong = base.clone();
                let other = wrong.paths.get(1).ok_or(Hold::Position)?.u;
                wrong.paths.first_mut().ok_or(Hold::Position)?.u = other;
                let result = f.replay(cut, [&upgrade, &retain], &controls, &wrong);
                if let Err(hold) = &result {
                    refusal = hold
                        .refusal()
                        .map_or(V::Null, |code| V::unsigned(u64::from(code)));
                }
                observed(result)
            }
            _ => {
                let mut c = controls.clone();
                match key {
                    "automatic_discovery" => {
                        c.evidence = f.trace("absent")?;
                        c.evidence.determination = Some(180);
                    }
                    "short_horizon" => c.window = Window::new(1, 1)?,
                    "missing_law" => c.residual_law = None,
                    "material_tail" => c.omitted_dollars = Q::new(11, 1000)?,
                    "changed_bound" => c.omitted_dollars = Q::new(1, 1000)?,
                    "infeasible" => c.continuing_feasible = false,
                    _ => return Err("unknown continuation trial".into()),
                }
                let actual = f.evaluate(cut, [&upgrade, &retain], &c);
                if actual.is_err() {
                    withheld.push((key.to_owned(), f.withheld(&upgrade, &c)?));
                }
                observed(actual)
            }
        };
        found.push((key.to_owned(), fault));
    }
    Ok((V::Object(found), V::Object(withheld), refusal))
}
