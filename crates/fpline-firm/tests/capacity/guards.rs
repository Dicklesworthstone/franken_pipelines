//! Independently route the three time guards and the bidding exceptions.
//! Both sides of each boundary use the production entry point.
use super::{corridor::*, driver::*, scenario::{Action, Filing}};
use fpline_core::{CalendarId, hash::hash};
use fpline_firm::{Error, algebra::*};
use fpline_units::{
    BasisDefinition, BasisId, BasisRow, BtuDef, DailyQty, EnergyKind, ExactQty, Registry, Source,
    TimeBasis, Unit, constants::btu_it_joules,
};
use std::time::Instant;

fn observe(
    rights: &Rights, label: &str, expected: Option<u16>, check: impl FnOnce() -> Result<bool,Error>,
) -> Sample {
    let clock = Instant::now();
    let before = rights.canonical().unwrap();
    let outcome = check();
    let after = rights.canonical().unwrap();
    let mut s = Sample::measured(format!("guard.{label}"), 140, label, &before, &after, clock);
    s.check_codes(expected, outcome.err().map(Error::code));
    if outcome == Ok(false) { s.observed = "unexpected-receipt".into(); }
    if before != after { s.observed = "guard-changed-rights".into(); }
    s
}

fn time_guards(tree: &Rights, c: &Corridor) -> Vec<Sample> {
    let basis = BasisId::parse("BTU-IT").unwrap();
    let registry = Registry::new([BasisRow::new(
        basis.clone(), Unit::Dth,
        BasisDefinition::Energy { btu: BtuDef::It, joules_per_btu: btu_it_joules() },
        Source::new("International Table", hash(b"Btu IT")).unwrap(),
    ).unwrap()], []).unwrap();
    let daily = |kind| DailyQty::new(
        ExactQty::<EnergyKind>::new(500, 0, 0, 0, basis.clone(), &registry).unwrap(), kind,
    );
    let cal = CalendarId::parse("CAL-NAESB-CCT").unwrap();
    let gas = daily(TimeBasis::GasDay(cal.clone()));
    let civil = daily(TimeBasis::CalendarDay(cal));
    let duration = daily(TimeBasis::PhysicalDuration);
    vec![
        observe(tree, "support.gas-gas", None, || {
            same_support(gas.time_basis(), gas.time_basis())?;
            Ok(true)
        }),
        observe(tree, "support.gas-civil", Some(103), || {
            same_support(gas.time_basis(), civil.time_basis())?;
            Ok(true)
        }),
        observe(tree, "sum.gas-gas", None, || {
            Ok(typed_sum(&gas, &gas)?.quantity().as_rational() == Ok(q(1000)))
        }),
        observe(tree, "sum.gas-duration", Some(180), || {
            Ok(typed_sum(&gas, &duration)?.quantity().as_rational() == Ok(q(1000)))
        }),
        observe(tree, "boundary.same", None, || {
            same_day(&c.days[1], c.cycle.day())?;
            Ok(true)
        }),
        observe(tree, "boundary.adjacent", Some(186), || {
            same_day(&c.days[0], c.cycle.day())?;
            Ok(true)
        }),
    ]
}

pub fn guards() -> Vec<Sample> {
    let c = Corridor::new(1);
    let mut run = execute(&c, 140, false, "guard", &[Action::Issue(0, 5000, Filing::Valid).ok()]);
    if !run.pass() { return run.samples; }
    let tree = &run.tree;
    let key = &run.keys[&0];
    let mut cases = time_guards(tree, &c);
    let offer = |a, b, rate| {
        let mut o = c.offer(key, 0, 1, 1000);
        o.term = c.term(a,b);
        o.rate = cents(rate);
        o
    };
    let notice = date("2027-12-01");
    for (price, code) in [(50,None),(51,Some(720))] {
        cases.push(observe(tree, &format!("maximum.{price}"), code, || {
            let long = offer("2028-01-01","2030-01-01",price);
            Ok(Release::draft(long, &c.rates, notice)?.cap() == c.rates.first())
        }));
    }
    let draft = Release::draft(offer("2028-01-01","2029-01-01",30), &c.rates, notice).unwrap();
    let closed = draft.notice(at(notice,14)).unwrap().post(at(notice,15), at(notice,17))
        .unwrap().close(at(notice,17)).unwrap();
    let bid = |slot, price| Bid { bidder: holder(slot), rate: cents(price), daily: q(1000), days: 366 };
    let bids = [bid(1,35), bid(2,45)];
    let preserved = (draft.clone(), closed.clone());
    for (stage, bidder, expected, label) in [
        (&draft, 2, Some(722), "before-posting"),
        (&closed, 1, Some(721), "lower-bid"),
        (&closed, 2, None, "highest-bid"),
    ] {
        cases.push(observe(tree, label, expected, || {
            let award = stage.award(at(notice,18), &bids, &holder(bidder))?;
            Ok(award.rate() == Some(&cents(45)) && award.acquired() == Some(at(notice,18)))
        }));
    }
    assert_eq!((draft, closed), preserved, "offer receipts changed in place");
    for (day, code) in [("2028-02-28", Some(723)), ("2028-02-29", None)] {
        cases.push(observe(tree,&format!("hiatus.{day}"),code, || {
            let mut o = offer(day,"2028-03-10",30);
            o.exemption = Some(Exemption::Short);
            o.earlier = Some(Earlier { releasing: holder(0), replacement: holder(1),
                until: date("2028-02-01"), used_short_exemption: true });
            Ok(Release::draft(o,&c.rates,date("2028-01-20"))?.branch() == Branch::Exempt)
        }));
    }
    cases.push(observe(tree, "unjustified-denial", Some(726), || {
        tree.deny_segmentation(key,&point("B"))?;
        Ok(true)
    }));
    for (posted, code) in [(4999,Some(727)),(5000,None)] {
        cases.push(observe(tree, &format!("post.{posted}"), code, || {
            tree.post(&Route::Ac.path().path[0], c.contract.over(), q(posted))?;
            Ok(true)
        }));
    }
    run.samples.extend(cases);
    run.samples
}
