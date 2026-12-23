//! Named hand-worked paths and transformations. Each operation goes through
//! the same comparison and refusal checks used by the random campaign.
use super::{corridor::*, driver::*, scenario::*};
use std::time::Instant;

#[derive(Debug, Clone, Copy)]
pub enum Unit { OverRelease, Deep, Recall, Permanent, Orphan, Envelope, Routing }

pub const UNITS: [Unit; 7] = [
    Unit::OverRelease, Unit::Deep, Unit::Recall, Unit::Permanent, Unit::Orphan, Unit::Envelope, Unit::Routing,
];

pub fn unit(case: Unit) -> Vec<Sample> {
    use Action::*;
    use Filing::*;
    let c = Corridor::new(0);
    let root = Issue(0, 5000, Valid).ok();
    let first = Release(0, 1, 2400).ok();
    let re = Rerelease(1, 2, 2000).ok();
    let (label, commands) = match case {
        Unit::OverRelease => ("unit_over_release_refuses_106_no_mutation", vec![
            root, first, Release(0,2,2601).refuses(106), Release(0,2,2600).ok(),
            recall(1,600,false,2400).ok(), Release(0,3,1).refuses(106),
        ]),
        Unit::Deep => ("unit_deep_rerelease_telescopes", vec![
            root, first, re, Rerelease(2,3,1500).ok(), recall(1,500,true,0).refuses(106),
            recall(3,500,true,1500).ok(), recall(2,300,false,500).ok(),
        ]),
        Unit::Recall => ("unit_intraday_recall_preserves_elapsed", vec![
            root, first, recall(1,1901,true,2400).refuses(742),
            recall(1,1900,true,2400).ok(),
        ]),
        Unit::Permanent => ("unit_permanent_release_transfers_root", vec![
            root, first, Segment { parent: 1, ab: 2, bc: 3 }.ok(), Rerelease(2,4,900).ok(),
            Permanent(4,false).refuses(222), Permanent(4,true).ok(),
            renew(50,false).ok(), Expire(0,false).ok(),
        ]),
        Unit::Orphan => ("unit_orphan_derived_right_refuses_151", vec![
            root, Release(ORPHAN,1,1).refuses(151), Rerelease(0,1,1).refuses(151),
            first, Release(1,2,1).refuses(151), re,
        ]),
        Unit::Envelope => ("unit_envelope_missing_201_and_exceeded_203", vec![
            Issue(0,5000,NoEnvelope).refuses(201), root, Flex(0,Route::Ba,1).refuses(203),
            Flex(0,Route::Cb,1).ok(), Flex(0,Route::Ab,5001).refuses(106),
        ]),
        Unit::Routing => ("unit_first_guard_and_registered_refusals", vec![
            Issue(0,5000,Both).refuses(103), Issue(0,5000,OtherSupport).refuses(103),
            Issue(0,5000,OtherBoundary).refuses(186), Issue(0,5000,MinimumBill).refuses(729),
            Issue(0,5000,NoCertificate).refuses(730), root,
            renew(51,false).refuses(724), renew(50,true).refuses(725), renew(50,false).ok(),
        ]),
    };
    let mut run = execute(&c, 140, false, label, &commands);
    if run.pass() && matches!(case, Unit::Recall) {
        // ID1 is five hours into this 24-hour gas day. 500 Dth has
        // elapsed. The full remaining 1,900 Dth may be recalled.
        let start = Instant::now();
        let bytes = run.tree.canonical().unwrap();
        let totals = run.tree.on(&run.keys[&1], &c.days[1]).unwrap();
        let mut sample = Sample::measured("unit.recall.id1", 140, "2400-1900", &bytes, &bytes, start);
        sample.expected = "500-on-each-leg".into();
        sample.observed = if totals.len() == 2 && totals.values().all(|&v| v == Some(q(500))) {
            "500-on-each-leg".into()
        } else { format!("{:?}", totals.values().collect::<Vec<_>>()) };
        run.samples.push(sample);
    }
    run.samples
}

pub fn metamorphic() -> Vec<Sample> {
    use Action::*;
    let c = Corridor::new(2);
    let root = Issue(0, 6000, Filing::Valid).ok();
    let cut = Segment { parent: 0, ab: 1, bc: 2 }.ok();
    let ab = Release(1, 3, 4200).ok();
    let bc = Release(2, 4, 2100).ok();
    let mut a = execute(&c, 140, false, "metamorphic.ab-bc", &[root, cut, ab, bc]);
    let b = execute(&c, 140, false, "metamorphic.bc-ab", &[root, cut, bc, ab]);
    let both = a.pass() && b.pass();
    a.samples.extend(b.samples);
    if both {
        let one = a.tree.canonical().unwrap();
        let two = b.tree.canonical().unwrap();
        let start = Instant::now();
        // Compare by logical slot because the physical IDs bind ordinals.
        let same = a.keys.len() == b.keys.len() && a.keys.iter().all(|(slot, key)| {
            a.tree.exercisable(key).unwrap() == b.tree.exercisable(&b.keys[slot]).unwrap()
        });
        let mut order = Sample::measured("permutation", 140, "AB/BC", &one, &two, start);
        order.expected = "all-X-identical".into();
        order.observed = if same { "all-X-identical" } else { "X-differs" }.into();
        a.samples.push(order);
        let start = Instant::now();
        let before = a.tree.get(&a.keys[&0]).unwrap().entitlement();
        let mut joined = a.tree.get(&a.keys[&1]).unwrap().entitlement().clone();
        let right = a.tree.get(&a.keys[&2]).unwrap().entitlement();
        let disjoint = right.keys().all(|s| !joined.contains_key(s));
        joined.extend(right.clone());
        let restored = disjoint && joined.len() == before.len() && before.iter().all(|(segment, e)| {
            joined[segment] == e.within(c.short.over())
        });
        let mut rejoin = Sample::measured("rejoin", 140, "AB+BC", &one, &one, start);
        rejoin.expected = "restored-parent-E".into();
        rejoin.observed = if restored { "restored-parent-E" } else { "rejoin-failed" }.into();
        a.samples.push(rejoin);
    }
    a.samples
}
