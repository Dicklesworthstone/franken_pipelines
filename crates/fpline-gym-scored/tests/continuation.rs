//! Independent small calculations and refusal controls for the D-24 scorer.
#![cfg(feature = "m2")]
#![forbid(unsafe_code)]

use fpline_core::hash::hash;
use fpline_formats::json::{Value as V, encode_sorted};
use fpline_gym_scored::continuation::*;
use fpline_units::rational::{cmp_rational as cmp, format_rational as fmt};

const LAW: &[u8] = include_bytes!("../../../fixtures/gym/dated_event/v1/registration.json");
fn open() -> Result<Frozen> {
    Frozen::open(LAW)
}
fn arms(f: &Frozen, c: Cut) -> Result<[Arm; 2]> {
    Ok([f.attain(c, Action::Upgrade)?, f.attain(c, Action::Retain)?])
}

#[test]
fn two_decision_dates_two_successors_and_three_rate_signs() -> Result<()> {
    let f = open()?;
    let controls = f.controls()?;
    let mut all = vec![];
    for cut in Cut::ALL {
        let [a, b] = arms(&f, cut)?;
        assert_eq!(a.position, b.position);
        assert_eq!(
            (a.receipts_dth, a.fuel_dth, a.inventory_dth),
            (1090, 90, 48)
        );
        assert_eq!(
            (b.receipts_dth, b.fuel_dth, b.inventory_dth),
            (1100, 100, 48)
        );
        assert_eq!(a.duties.len(), 4);
        assert_eq!(a.clocks.information, Information::Open);
        assert!(a.clocks.inspection_done.is_none());
        assert_ne!(a.digest(f.window())?, b.digest(f.window())?);
        let saved = f.evaluate(cut, [&a, &b], &controls)?;
        assert_eq!(saved.paths.len(), 8);
        assert_eq!(saved.paired.len(), 6);
        for p in saved.paths.chunks_exact(2) {
            let [x, y] = p else {
                return Err(Hold::Position);
            };
            assert_eq!(x.draw, y.draw);
            assert_eq!(x.mass, Q::new(1, 2)?);
            assert_eq!(x.t, a.digest(f.window())?);
            assert_eq!(y.t, b.digest(f.window())?);
            assert_ne!(x.u, y.u);
            for path in p {
                f.reconcile_refund(&path.cash)?;
                assert_eq!(path.cash.receipt("refund-1.interest")?.year, 3);
                assert_eq!(
                    path.cash.receipt("refund-1.principal")?.owner,
                    Q::from_integer(-20)
                );
                assert_eq!(
                    path.state_u.get("reassessment_due").and_then(V::as_str),
                    Some("2035-02-01")
                );
                assert_eq!(
                    hash(&encode_sorted(&path.state_u).map_err(|_| Hold::Registration)?),
                    path.u
                );
            }
            assert_eq!(y.cash.receipt("salvage"), Err(Hold::Settlement));
            assert_eq!(x.cash.receipt("salvage")?.year, 4);
            assert_eq!(x.cash.annual(4, false)?[0], Q::from_integer(125));
            assert_eq!(y.cash.annual(4, false)?[0], Q::from_integer(100));
            assert_eq!(x.cash.annual(4, false)?[2], Q::from_integer(38));
            if cut == Cut::Effective {
                assert_eq!(
                    x.cash.receipt("tracker.principal")?.shipper,
                    Q::from_integer(40)
                );
                assert_eq!(
                    x.cash.receipt("tracker.interest")?.shipper,
                    Q::from_integer(2)
                );
                assert_eq!(y.cash.receipt("tracker.principal")?.shipper, Q::ZERO);
            } else {
                assert_eq!(x.cash.receipt("tracker.principal"), Err(Hold::Settlement));
            }
        }
        for c in &saved.paired {
            let d = c.owner_delta.total()?;
            assert!(!cmp(c.lower, d).is_gt() && !cmp(c.upper, d).is_lt());
            assert_eq!(c.sign(), if cut == Cut::Before { 1 } else { -1 });
            assert_eq!(c.omitted_dollars, Q::ZERO);
            if c.rate == Q::new(7, 100)? {
                let expected = match (cut, c.policy) {
                    (Cut::Before, Policy::Scheduled) => "2103217500/131079601",
                    (Cut::Before, Policy::LeastCost) => "2217707500/131079601",
                    (Cut::Effective, Policy::Scheduled) => "-2705362500/131079601",
                    (Cut::Effective, Policy::LeastCost) => "-2590872500/131079601",
                };
                assert_eq!(fmt(d), expected);
            }
        }
        all.extend(saved.paired);
    }
    f.check_reversal(&all)?;
    let mut shuffled = all.clone();
    shuffled.reverse();
    f.check_reversal(&shuffled)?;
    assert_eq!(f.check_reversal(&all[1..]), Err(Hold::Successor));
    let mut duplicate = all.clone();
    duplicate.push(all[0].clone());
    assert_eq!(f.check_reversal(&duplicate), Err(Hold::Successor));
    for i in 0..all.len() {
        let mut changed = all.clone();
        let row = &mut changed[i];
        row.retain.through_t = row.retain.through_t.checked_add(Q::ONE)?;
        row.upgrade.through_t = row.upgrade.through_t.checked_add(Q::ONE)?;
        assert_eq!(row.owner_delta, all[i].owner_delta);
        assert_eq!(row.sign(), all[i].sign());
        assert_eq!(f.check_reversal(&changed), Err(Hold::ReplayMismatch));
        changed[i] = all[i].clone();
        changed[i].shipper_delta.continuation =
            all[i].shipper_delta.continuation.checked_add(Q::ONE)?;
        assert_eq!(f.check_reversal(&changed), Err(Hold::ReplayMismatch));
        changed[i] = all[i].clone();
        changed[i].upper = all[i].lower;
        assert_ne!(changed[i].upper, all[i].upper);
        assert_eq!(f.check_reversal(&changed), Err(Hold::ReplayMismatch));
    }
    for row in all.iter_mut().filter(|r| r.policy == Policy::LeastCost) {
        let (lo, hi) = (row.lower, row.upper);
        row.lower = hi.checked_neg()?;
        row.upper = lo.checked_neg()?;
    }
    assert_eq!(f.check_reversal(&all), Err(Hold::Successor));
    Ok(())
}

#[test]
fn the_consumer_receives_one_complete_ordered_pair_of_replays() -> Result<()> {
    let f = open()?;
    let controls = f.controls()?;
    let [a, b] = arms(&f, Cut::Before)?;
    let [c, d] = arms(&f, Cut::Effective)?;
    let first = f.evaluate(Cut::Before, [&a, &b], &controls)?;
    let last = f.evaluate(Cut::Effective, [&c, &d], &controls)?;
    let inputs = [([&a, &b], &first), ([&c, &d], &last)];
    let result = f.replay_both(inputs, &controls)?;
    assert_eq!(result.comparisons().len(), 12);
    assert_eq!(
        result.scope().get("currency").and_then(V::as_str),
        Some("USD")
    );
    assert_eq!(
        result.digest()?,
        open()?.replay_both(inputs, &controls)?.digest()?
    );
    for rule in [Rule::FixedDelivery, Rule::FullTrueUp] {
        let cut = result.decisions().get(rule.name()).ok_or(Hold::Position)?;
        assert_eq!(cut.get("version").and_then(V::as_str), Some(RULE_VERSION));
    }
    assert_eq!(
        f.replay_both([inputs[1], inputs[0]], &controls),
        Err(Hold::Position)
    );
    assert_eq!(
        f.replay_both([inputs[0], inputs[0]], &controls),
        Err(Hold::Position)
    );
    let mut altered = last.clone();
    altered.paths[0].mass = Q::ONE;
    assert_eq!(
        f.replay_both([inputs[0], ([&c, &d], &altered)], &controls),
        Err(Hold::ReplayMismatch)
    );
    Ok(())
}

#[test]
fn retry_reconstructs_both_state_hashes_and_detects_a_relabelled_policy() -> Result<()> {
    let f = open()?;
    let controls = f.controls()?;
    let [a, b] = arms(&f, Cut::Effective)?;
    let saved = f.evaluate(Cut::Effective, [&a, &b], &controls)?;
    let replay = |v| f.replay(Cut::Effective, [&a, &b], &controls, v);
    assert_eq!(
        replay(&saved)?,
        open()?.replay(Cut::Effective, [&a, &b], &controls, &saved)?
    );
    let mut corrupt = saved.clone();
    corrupt.paths[0].u = corrupt.paths[1].u;
    assert_eq!(replay(&corrupt), Err(Hold::ReplayMismatch));
    let mut corrupt = saved.clone();
    corrupt.paths[0].state_u = corrupt.paths[1].state_u.clone();
    assert_eq!(replay(&corrupt), Err(Hold::ReplayMismatch));
    let mut corrupt = saved.clone();
    corrupt.paths[0].t = corrupt.paths[1].t;
    assert_eq!(replay(&corrupt), Err(Hold::ReplayMismatch));
    let mut policy = f.successor(Policy::Scheduled)?;
    assert_eq!(
        policy.invoice(true, Q::from_integer(3))?,
        Q::from_integer(5)
    );
    assert_eq!(policy.invoice(false, Q::from_integer(3))?, Q::ZERO);
    policy.policy = Policy::LeastCost;
    assert_eq!(f.verify_policy(policy), Err(Hold::Successor));
    assert_eq!(
        f.evaluate(Cut::Effective, [&a, &a], &controls),
        Err(Hold::ArmState)
    );
    let mut changed = a.clone();
    changed.duties.pop();
    assert_eq!(
        f.evaluate(Cut::Effective, [&changed, &b], &controls),
        Err(Hold::Duty)
    );
    assert_eq!(f.evaluate(Cut::Effective, [&a, &b], &controls)?, saved);
    Ok(())
}

#[test]
fn disclosure_is_observed_and_never_synthesized_from_the_deadline() -> Result<()> {
    let f = open()?;
    let at = |days| -> Result<_> {
        Ok("2028-02-01"
            .parse::<fpline_time::CivilDate>()
            .map_err(|_| Hold::Registration)?
            .checked_add_days(days)?)
    };
    for offset in [179, 180, 181] {
        let absent = f.clocks(f.trace("absent")?, at(offset)?)?;
        assert_eq!(
            absent.information,
            if offset == 179 {
                Information::Open
            } else {
                Information::Missed
            }
        );
        assert_eq!((absent.discovery, absent.response_due), (None, None));
        assert_eq!(
            absent.inspection_done,
            Some("2028-05-31".parse().map_err(|_| Hold::Duty)?)
        );
        let exc = f.clocks(f.trace("exception")?, at(offset)?)?;
        assert_eq!(
            exc.information,
            if offset == 179 {
                Information::Open
            } else {
                Information::Exception
            }
        );
        assert!(exc.discovery.is_none());
        let timely = f.clocks(f.trace("on_time")?, at(offset)?)?;
        assert_eq!(
            timely.discovery,
            if offset < 180 { None } else { Some(at(180)?) }
        );
    }
    let mut invented = f.trace("absent")?;
    invented.determination = Some(180);
    assert_eq!(f.clocks(invented, at(180)?), Err(Hold::Evidence));
    let late = f.clocks(f.trace("late")?, at(205)?)?;
    assert_eq!(
        (late.information, late.notice, late.response_due),
        (Information::Missed, Notice::Timely, Some(at(235)?))
    );
    let mut bad_notice = f.trace("late")?;
    bad_notice.notice = Some(181);
    assert_eq!(f.clocks(bad_notice, at(205)?), Err(Hold::Evidence));
    let exc = f.clocks(f.trace("resolved_exception")?, at(209)?)?;
    assert_eq!(
        (exc.information, exc.discovery),
        (Information::Exception, Some(at(209)?))
    );
    assert_eq!(exc.vintage_cut.to_string(), "2028-08-01");
    assert_eq!(exc.vintage_final.to_string(), "2028-11-01");
    assert_eq!(exc.refund_due.to_string(), "2030-02-01");
    Ok(())
}

#[test]
fn boundary_shift_and_reset_representation_preserve_the_same_path() -> Result<()> {
    let f = open()?;
    for name in ["inside", "boundary", "after", "trigger"] {
        for offer in [true, false] {
            let result = f.reset(name, offer)?;
            result.verify()?;
            assert_eq!(
                result.triggered,
                if name == "trigger" && offer {
                    Some(2)
                } else {
                    None
                }
            );
            if name == "after" && offer {
                assert_eq!(
                    result.net.annual(5, false)?,
                    [20, 20, 20, 11, 11].map(Q::from_integer)
                );
            }
            if name == "inside" && offer {
                assert_eq!(
                    result.net.annual(5, false)?,
                    [20, 11, 11, 11, 11].map(Q::from_integer)
                );
            }
            if result.triggered.is_some() {
                assert_eq!(
                    result.net.annual(5, false)?,
                    [20, 9, 17, 11, 11].map(Q::from_integer)
                );
            }
            for &rate in f.rates() {
                let value = result.net.present(f.window(), rate)?.0.total()?;
                for t in 1..5 {
                    for k in 1..=5 - t {
                        assert_eq!(
                            result.net.present(Window::new(t, k)?, rate)?.0.total()?,
                            value
                        );
                    }
                }
            }
            let mut corrupt = result;
            corrupt.reductions[4] = Q::ZERO;
            assert_eq!(corrupt.verify(), Err(Hold::DuplicateCash));
        }
    }
    Ok(())
}

#[test]
fn unknown_law_short_coverage_and_unresolved_duties_withhold_priced_claims() -> Result<()> {
    let f = open()?;
    let [a, b] = arms(&f, Cut::Effective)?;
    let original = f.controls()?;
    let test = |controls: Controls, reason: Hold| -> Result<()> {
        assert_eq!(f.evaluate(Cut::Effective, [&a, &b], &controls), Err(reason));
        let report = f.withheld(&a, &controls)?;
        assert_eq!(report.get("unbooked_value"), Some(&V::Null));
        assert_eq!(
            report.get("reason").and_then(V::as_str),
            Some(reason.control())
        );
        let Some(V::Array(rows)) = report.get("outstanding") else {
            return Err(Hold::Duty);
        };
        let tracker = rows
            .iter()
            .find(|r| r.get("key").and_then(V::as_str) == Some("tracker"))
            .ok_or(Hold::Duty)?;
        assert_eq!(tracker.get("shipper").and_then(V::as_str), Some("42"));
        assert_eq!(tracker.get("owner").and_then(V::as_str), Some("-42"));
        Ok(())
    };
    test(
        Controls {
            residual_law: None,
            ..original.clone()
        },
        Hold::UnknownLaw,
    )?;
    test(
        Controls {
            continuing_feasible: false,
            ..original.clone()
        },
        Hold::Feasibility,
    )?;
    test(
        Controls {
            evidence: f.trace("absent")?,
            ..original.clone()
        },
        Hold::Duty,
    )?;
    test(
        Controls {
            evidence: f.trace("exception")?,
            ..original.clone()
        },
        Hold::Feasibility,
    )?;
    test(
        Controls {
            window: Window::new(1, 1)?,
            ..original.clone()
        },
        Hold::Coverage,
    )?;
    test(
        Controls {
            omitted_dollars: Q::new(1, 1000)?,
            ..original.clone()
        },
        Hold::Registration,
    )?;
    test(
        Controls {
            omitted_dollars: Q::new(11, 1000)?,
            ..original
        },
        Hold::Tail,
    )?;
    assert_eq!(
        f.rate_stress()?
            .iter()
            .map(|v| v.numerator().signum())
            .collect::<Vec<_>>(),
        vec![1, 0, -1]
    );
    Ok(())
}

#[test]
fn long_capacity_contracts_are_compared_on_the_same_vacancy_law() -> Result<()> {
    let f = open()?;
    let report = f.renewal(Q::new(7, 100)?)?;
    let display = report.get("display").ok_or(Hold::UnknownLaw)?;
    assert_eq!(display.get("truncated"), Some(&V::unsigned(1149)));
    assert_eq!(
        display.get("binding_only"),
        Some(&V::Number("-9770".to_owned()))
    );
    assert_eq!(display.get("symmetric"), Some(&V::unsigned(2924)));
    assert_eq!(report.get("lengthen_next"), Some(&V::Bool(true)));
    let conditional = f.conditional()?;
    assert_eq!(conditional.get("A").and_then(V::as_str), Some("11"));
    assert_eq!(conditional.get("B").and_then(V::as_str), Some("13/2"));
    for &q in f.rates() {
        let val = |book: CashBook| book.present(f.window(), q)?.0.total();
        let prudent = val(f.build(true)?)?;
        let bad = val(f.build(false)?)?;
        assert!(prudent.is_positive() && bad.numerator() < 0);
        assert!(cmp(val(f.latent(true)?)?, val(f.latent(false)?)?).is_gt());
    }
    Ok(())
}
