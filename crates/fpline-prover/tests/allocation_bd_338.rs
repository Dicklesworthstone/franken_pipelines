//! BD-338 independent two-party reference and hostile source-selection cases.
#[path = "../../fpline-claim/tests/common/mod.rs"]
mod common;
#[path = "../../fpline-claim/tests/records_common/mod.rs"]
mod records_common;

use fpline_core::{
    Digest, MeasurementVintageId, PointId, ReceiptId,
    hash::{hash, sha256_bytes},
};
use fpline_formats::allocation::{
    self as wire, AllocationState, GasDayKey, MeasurementVintage, ReceiptRef,
};
use fpline_prover::allocation::{Error::*, Method::*, *};
use fpline_units::Rational as Q;
const SCOPE: &str = "scope:public-tariff-curtailment";
const MS: &[u8] = include_bytes!("../../../fixtures/formats/allocation/v1/ms_pt100_100dth.bin");
const A: &[u8] = include_bytes!("../../../fixtures/formats/allocation/v1/alc_shipper_a_60dth.bin");
const B: &[u8] = include_bytes!("../../../fixtures/formats/allocation/v1/alc_shipper_b_40dth.bin");
const SCH_A: &[u8] =
    include_bytes!("../../../fixtures/formats/allocation/v2/sch_bumped_epsq_curt_1.bin");
const SCH_B: &[u8] = include_bytes!("../../../fixtures/formats/allocation/v2/sch_curt_2.bin");

fn source(i: u32) -> ReceiptRef {
    ReceiptRef {
        receipt_id: ReceiptId::parse(&format!("rcpt_pda_{i}")).unwrap(),
        digest: *hash(&i.to_be_bytes()).as_bytes(),
    }
}
fn measured(n: i128, v: u32) -> MeasurementVintage {
    let mut ms = wire::decode_measurement_vintage(MS).unwrap();
    ms.measured_qty.mantissa = n;
    if v != 1 {
        ms.id = MeasurementVintageId::parse(&format!("ms_correction_{v}")).unwrap();
        ms.source_receipt = source(100 + v);
        ms.vintage = v;
    }
    ms
}
fn pin(book: &Prepared, ms: &MeasurementVintage) -> Selection {
    Selection {
        method: book.policy().method.clone(),
        book: book.book(),
        measurement: ms.id.clone(),
        vintage: ms.vintage,
        measurement_digest: ms.canonical_digest().unwrap(),
    }
}
fn pro(by: By) -> Method {
    ProRata {
        by,
        remainder: Remainder::Largest,
    }
}
fn policy(method: Method) -> Policy {
    let ms = measured(100, 1);
    let mut members = Vec::new();
    for (rank, a, s, n) in [(10, A, SCH_A, 60), (20, B, SCH_B, 40)] {
        let q = Q::from_integer(n);
        let weight = match &method {
            Percentage => Weight::Share(Q::new(n, 100).unwrap()),
            ProRata {
                by: By::Confirmed, ..
            } => Weight::Confirmed(q, source(rank)),
            Theoretical => Weight::Theoretical(Q::new(n, 7).unwrap(), source(rank)),
            WellTest => Weight::WellTest(Q::new(n, 13).unwrap(), source(rank)),
            _ => Weight::Scheduled,
        };
        members.push(Member {
            rank,
            party: wire::decode_allocation(a).unwrap().party,
            schedule: wire::decode_scheduled_quantity(s).unwrap().record,
            weight,
        });
    }
    Policy {
        point: ms.point,
        day: ms.gas_day,
        basis: ms.measured_qty.basis,
        basis_ref: ms.basis_ref,
        scale: 0,
        scope: SCOPE.into(),
        method,
        zero_weight_rank: None,
        members,
    }
}
fn clause() -> Digest {
    hash(b"synthetic exercise BD-338")
}
fn prepare(p: Policy) -> Result<Prepared, Error> {
    Prepared::synthetic(p, clause(), SCOPE, IDENTITY)
}
fn bind(p: Policy, n: i128) -> Result<Settlement, Error> {
    let book = prepare(p)?;
    let ms = measured(n, 1);
    book.bind(&ms, &pin(&book, &ms))
}
fn amounts(s: &Settlement) -> Vec<i128> {
    s.rows().iter().map(|a| a.qty.mantissa).collect()
}
fn deltas(s: &Settlement) -> Vec<i128> {
    s.deltas().iter().map(|a| a.qty.mantissa).collect()
}
fn next(old: &Settlement, ms: &MeasurementVintage) -> Result<Settlement, Error> {
    old.correct(old.digest(), ms, &pin(old.prepared(), ms), Window::Open)
}

#[test]
fn operative_right_must_cover_the_selected_point_and_exact_policy() {
    use fpline_claim::{Label, LegalFact, LegalHistory, LegalPayload, LegalStatus, Retroactivity};
    use records_common::{disclosure, known, legal_spec, version, visible};
    let world = fpline_units::WorldId::parse("sim.w7kq2ma.3e81c0d9").unwrap();
    let reader = disclosure(&world, false);
    let p = policy(Percentage);
    let mut spec = legal_spec(
        &world,
        10,
        LegalStatus::Final {
            judicial_review_pending: false,
        },
    );
    spec.payload =
        LegalPayload::right(common::scope(p.point.as_str()), p.commitment().unwrap()).unwrap();
    spec.refund_conditions.clear();
    spec.retroactivity = Retroactivity::ProspectiveOnly;
    let right = LegalFact::from_admitted_act(spec, &Label::public()).unwrap();
    let raw = visible(right.project(&reader.context()).unwrap()).unwrap();
    assert_eq!(
        Prepared::admitted(p.clone(), &raw, SCOPE, IDENTITY),
        Err(MethodNotInPda)
    );
    let history = LegalHistory::from_admitted(vec![version(right, 1, 11)]).unwrap();
    let at = |t| {
        visible(
            history
                .project_at(&world, common::time(150), &known(1, t), &reader.context())
                .unwrap(),
        )
        .unwrap()
    };
    let view = at(20);
    let book = Prepared::admitted(p.clone(), &view, SCOPE, IDENTITY).unwrap();
    assert!(
        matches!(book.authority(), Authority::Admitted{fact,receipt,..} if fact==view.id() && receipt==view.status_witness().unwrap().receipt)
    );
    assert_ne!(
        book.book(),
        Prepared::admitted(p.clone(), &at(21), SCOPE, IDENTITY)
            .unwrap()
            .book()
    );
    let ms = measured(100, 1);
    assert_eq!(
        amounts(&book.bind(&ms, &pin(&book, &ms)).unwrap()),
        [60, 40]
    );
    let mut swapped = p.clone();
    swapped.members[0].weight = Weight::Share(Q::new(2, 5).unwrap());
    swapped.members[1].weight = Weight::Share(Q::new(3, 5).unwrap());
    assert_eq!(
        Prepared::admitted(swapped, &view, SCOPE, IDENTITY),
        Err(MethodNotInPda)
    );
    let mut other = p;
    other.point = PointId::parse("PT-101").unwrap();
    assert_eq!(
        Prepared::admitted(other, &view, SCOPE, IDENTITY),
        Err(MethodNotInPda)
    );
    assert_eq!(
        Prepared::admitted(policy(pro(By::Confirmed)), &view, SCOPE, IDENTITY),
        Err(MethodNotInPda)
    );
}

#[test]
fn section_14_6_controls_and_source_pins() {
    let registry = fpline_registry::Registry::load(
        "tolerances",
        include_str!("../../../registries/tolerances.toml"),
    )
    .unwrap();
    let row = registry.tolerance(IDENTITY).unwrap();
    assert_eq!(
        row.source.digest.hex,
        fpline_formats::hex::encode(&sha256_bytes(include_bytes!(
            "../../../fixtures/prover/ka_allocation_01.json"
        )))
    );
    let mut p = policy(Oba {
        account: "OBA-1".into(),
    });
    p.members[0].schedule.qty.mantissa = 55;
    p.members[1].schedule.qty.mantissa = 45;
    for (m, diff) in [(95, -5), (100, 0), (105, 5)] {
        let s = bind(p.clone(), m).unwrap();
        assert_eq!(amounts(&s), [55, 45, diff]);
        assert_eq!(s.residues(), [0, 0, diff]);
        assert_eq!(s.prepared().tolerance_digest(), row.content_digest());
        assert!(
            matches!(&s.rows()[2].party,wire::AllocationParty::ObaOperatorAccount{operator_account_id} if operator_account_id=="OBA-1")
        );
        assert_eq!(s.prepared().authority(), Authority::Synthetic(clause()));
    }
    let mut confirmed = bind(policy(pro(By::Confirmed)), 100).unwrap();
    let mut scheduled = bind(policy(pro(By::FinalScheduled)), 100).unwrap();
    assert_eq!(amounts(&confirmed), [60, 40]);
    assert_eq!(amounts(&scheduled), [56, 44]);
    assert_ne!(confirmed.prepared().book(), scheduled.prepared().book());
    for (v, m, c, f, d) in [
        (2, 96, [58, 38], [54, 42], [-2, -2]),
        (3, 104, [62, 42], [59, 45], [5, 3]),
    ] {
        let ms = measured(m, v);
        confirmed = next(&confirmed, &ms).unwrap();
        scheduled = next(&scheduled, &ms).unwrap();
        assert_eq!(amounts(&confirmed), c);
        assert_eq!(amounts(&scheduled), f);
        assert_eq!(deltas(&scheduled), d);
    }
}

#[test]
fn zero_denominator_ties_and_residue_leg_are_contractual() {
    let mut p = policy(pro(By::FinalScheduled));
    for m in &mut p.members {
        m.schedule.qty.mantissa = 0;
    }
    assert_eq!(amounts(&bind(p.clone(), 0).unwrap()), [0, 0]);
    assert_eq!(bind(p.clone(), 7), Err(AllocationIncomplete));
    p.zero_weight_rank = Some(10);
    assert_eq!(amounts(&bind(p.clone(), 7).unwrap()), [7, 0]);
    p.zero_weight_rank = Some(11);
    assert_eq!(prepare(p.clone()), Err(MethodNotInPda));
    p.zero_weight_rank = None;
    for m in &mut p.members {
        m.schedule.qty.mantissa = 10;
    }
    p.members.reverse();
    assert_eq!(amounts(&bind(p.clone(), 7).unwrap()), [4, 3]);
    p.method = ProRata {
        by: By::FinalScheduled,
        remainder: Remainder::Rank(20),
    };
    let award = bind(p, 7).unwrap();
    assert_eq!(amounts(&award), [3, 4]);
    assert_eq!(award.residues(), [0, 1]);
    assert_eq!(bind(policy(Ranked), 40), Err(AllocationIncomplete));
    assert_eq!(
        bind(policy(Swing { rank: 20 }), 40),
        Err(AllocationIncomplete)
    );
    assert_eq!(prepare(policy(Swing { rank: 30 })), Err(MethodNotInPda));
    assert_eq!(identity(100, [59, 40]), Err(AllocationIncomplete));
    assert_eq!(identity(100, [i128::MAX, 1]), Err(Arithmetic));
    assert_eq!(title_balance([100, -99]), Err(TitleUnbalanced));
    assert_eq!(title_balance([100, -100]), Ok(()));
}

#[test]
fn swapped_parties_can_balance_but_are_not_the_pda() {
    let s = bind(policy(Percentage), 100).unwrap();
    let mut frames = [
        wire::decode_allocation(B).unwrap(),
        wire::decode_allocation(A).unwrap(),
    ];
    s.verify(&frames).unwrap();
    frames[0].qty.mantissa = 60;
    frames[1].qty.mantissa = 40;
    assert_eq!(s.verify(&frames), Err(AllocationIncomplete));
    let mut bad = s.rows().to_vec();
    bad[0].curtailment_ref.as_mut().unwrap().originating_receipt = source(13);
    assert_eq!(s.verify(&bad), Err(Custody));
    bad = s.rows().to_vec();
    bad[1].qty.mantissa -= 1;
    assert_eq!(s.verify(&bad), Err(AllocationIncomplete));
}

#[test]
fn pins_disallow_cross_day_foreign_and_reselected_inputs() {
    let p = policy(Percentage);
    let other = PointId::parse("PT-101").unwrap();
    let tomorrow = GasDayKey::new(2025, 2, 2).unwrap();
    let book = prepare(p.clone()).unwrap();
    let ms = measured(100, 1);
    let pins = pin(&book, &ms);
    for n in 0..10 {
        let mut bad = p.clone();
        let m = &mut bad.members[0];
        let expected = match n {
            0 => {
                m.schedule.gas_day = tomorrow;
                GasDayBoundaryMismatch
            }
            1 => {
                m.schedule.point = other.clone();
                Support
            }
            2 => {
                m.schedule.receipt_scope = "scope:private".into();
                OutOfScope
            }
            3 => {
                m.schedule
                    .curtailment_ref
                    .as_mut()
                    .unwrap()
                    .source_access_scope = "scope:private".into();
                Custody
            }
            4 => {
                m.rank = 20;
                KeyConflict
            }
            5 => {
                m.schedule.qty.scale = 3;
                Basis
            }
            6 => {
                m.weight = Weight::Scheduled;
                MethodNotInPda
            }
            7 => {
                m.weight = Weight::Share(Q::ONE);
                MethodNotInPda
            }
            8 => {
                m.schedule.posted_receipt = None;
                Support
            }
            _ => {
                m.schedule.qty.kind = "Dth".into();
                Basis
            }
        };
        assert_eq!(prepare(bad), Err(expected), "{n}");
    }
    for n in 0..7 {
        let mut bad = ms.clone();
        let mut sel = pins.clone();
        let expected = match n {
            0 => {
                bad.point = other.clone();
                Support
            }
            1 => {
                bad.gas_day = tomorrow;
                GasDayBoundaryMismatch
            }
            2 => {
                bad.vintage = 2;
                StaleAnchor
            }
            3 => {
                bad.measured_qty.mantissa += 1;
                StaleAnchor
            }
            4 => {
                sel.method = Ranked;
                MethodNotInPda
            }
            5 => {
                bad.basis_ref = "foreign".into();
                Basis
            }
            _ => {
                sel.measurement = measured(100, 2).id;
                StaleAnchor
            }
        };
        assert_eq!(book.bind(&bad, &sel), Err(expected));
    }
    for id in ["0", "TOL-MEAS-01-ADJUSTMENT", "TOL-ABSENT"] {
        assert_eq!(
            Prepared::synthetic(p.clone(), clause(), SCOPE, id),
            Err(ToleranceUnregistered)
        );
    }
    let mut altered = p;
    altered.members[0].schedule.qty.mantissa += 1;
    assert_eq!(prepare(altered).unwrap().bind(&ms, &pins), Err(StaleAnchor));
}

#[test]
fn preview_is_ineligible_and_correction_chain_is_locked_and_replayable() {
    let original = bind(policy(Percentage), 100).unwrap();
    let snapshot = original.clone();
    let book = original.prepared();
    let ms = original.measurement();
    let preview = book.preview(ms, &pin(book, ms)).unwrap();
    assert_ne!(preview.digest(), original.digest());
    assert!(
        preview
            .rows()
            .iter()
            .all(|r| r.state == AllocationState::Provisional)
    );
    let m2 = measured(96, 2);
    let m3 = measured(104, 3);
    assert_eq!(next(&preview, &m2), Err(EditNotSupersede));
    assert_eq!(next(&original, &measured(99, 1)), Err(EditNotSupersede));
    assert_eq!(next(&original, &m3), Err(StaleAnchor));
    assert_eq!(
        original.correct(original.digest(), &m2, &pin(book, &m2), Window::Expired),
        Err(CorrectionOutsideWindow)
    );
    let mut reused = m2.clone();
    reused.id = ms.id.clone();
    assert_eq!(next(&original, &reused), Err(KeyConflict));
    let second = next(&original, &m2).unwrap();
    let third = next(&second, &m3).unwrap();
    let mut conflict = m2.clone();
    conflict.measured_qty.mantissa += 1;
    assert_eq!(
        second.correct(
            original.digest(),
            &conflict,
            &pin(book, &conflict),
            Window::Open
        ),
        Err(KeyConflict)
    );
    let mut reused_receipt = m3.clone();
    reused_receipt.source_receipt = ms.source_receipt.clone();
    assert_eq!(next(&second, &reused_receipt), Err(KeyConflict));
    assert_eq!(next(&original, &m2).unwrap(), second);
    assert_eq!(
        second
            .correct(original.digest(), &m2, &pin(book, &m2), Window::Expired)
            .unwrap(),
        second
    );
    assert_eq!(
        second.correct(original.digest(), &m3, &pin(book, &m3), Window::Open),
        Err(StaleAnchor)
    );
    assert_eq!(next(&third, &m2), Err(ClosedVintageMutation));
    assert_eq!(original, snapshot);
    assert_eq!(third.prepared(), book);
    assert_eq!(
        third.ppa_subject().as_deref(),
        Some("PT-100.ppa.ms_correction_3")
    );
    for (old, new) in [(&original, &second), (&second, &third)] {
        assert_eq!(new.production_month(), "PM2025-02");
        assert_eq!(new.predecessor(), Some(old.digest()));
        for (i, d) in new.deltas().iter().enumerate() {
            assert_eq!(d.state, AllocationState::PriorPeriodAdjusted);
            assert_eq!(d.supersedes.as_ref(), Some(&old.rows()[i].id));
            assert_eq!(
                d.qty.mantissa,
                new.rows()[i].qty.mantissa - old.rows()[i].qty.mantissa
            );
            assert_eq!(
                d.curtailment_ref.as_ref().unwrap(),
                book.policy().members[i]
                    .schedule
                    .curtailment_ref
                    .as_ref()
                    .unwrap()
            );
            assert_eq!(wire::decode_allocation(&d.encode().unwrap()).unwrap(), *d);
        }
    }
}

// For two parties, nearest integer for the first party with halves up
// is equivalent to largest remainder with priority for the first rank.
// The second party receives the exact complement.
fn oracle(rule: &Method, m: i128, a: i128, b: i128) -> Vec<i128> {
    match rule {
        Oba { .. } => vec![a, b, m - a - b],
        Ranked => vec![a, m - a],
        Swing { .. } => vec![m - b, b],
        _ => {
            let (x, y) = if matches!(
                rule,
                ProRata {
                    by: By::FinalScheduled,
                    ..
                }
            ) {
                (a, b)
            } else {
                (60, 40)
            };
            let first = (2 * m * x + x + y) / (2 * (x + y));
            vec![first, m - first]
        }
    }
}

#[test]
fn ka_sched_04_thousand_point_days_per_method_and_determinant() {
    for method in [
        Oba {
            account: "OBA-1".into(),
        },
        Ranked,
        Swing { rank: 10 },
        pro(By::Confirmed),
        pro(By::FinalScheduled),
        Percentage,
        Theoretical,
        WellTest,
    ] {
        let base = policy(method.clone());
        for i in 0..1000_i128 {
            let day = GasDayKey::new(
                2022 + (i / 336) as u16,
                1 + ((i / 28) % 12) as u8,
                1 + (i % 28) as u8,
            )
            .unwrap();
            let mut p = base.clone();
            p.day = day;
            let (a, b) = (1 + (i * 73) % 79, 1 + (i * 43) % 71);
            let quantity = 90 + i * 53 % 105;
            for (member, n) in p.members.iter_mut().zip([a, b]) {
                member.schedule.qty.mantissa = n;
                member.schedule.gas_day = day;
                member.schedule.curtailment_ref = None;
            }
            let mut ms = measured(quantity, 1);
            ms.gas_day = day;
            let book = prepare(p.clone()).unwrap();
            let sel = pin(&book, &ms);
            let before = book.bind(&ms, &sel).unwrap();
            assert_eq!(amounts(&before), oracle(&method, quantity, a, b));
            p.members.reverse();
            assert_eq!(prepare(p).unwrap().bind(&ms, &sel).unwrap(), before);
            let change = i % 11 - 5;
            let mut corrected = measured(quantity + change, 2);
            corrected.gas_day = day;
            let after = next(&before, &corrected).unwrap();
            assert_eq!(amounts(&after), oracle(&method, quantity + change, a, b));
            assert_eq!(
                deltas(&after)
                    .into_iter()
                    .try_fold(0_i128, i128::checked_add),
                Some(change)
            );
            for ((old, new), d) in before.rows().iter().zip(after.rows()).zip(after.deltas()) {
                assert_eq!(
                    old.qty.mantissa.checked_add(d.qty.mantissa),
                    Some(new.qty.mantissa)
                );
            }
        }
    }
}
