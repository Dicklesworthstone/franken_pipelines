//! Synthetic §8.4 and §19 billing examples. Expected amounts are integer
//! cents or whole Dth and are independent of the calculation under test.
use fpline_claim::{LegalStatus, Retroactivity, ScopeId};
use fpline_core::hash::hash;
use fpline_formats::QtyParts;
use fpline_formats::allocation::*;
use fpline_money::{Ccy, Money, Rational as Q};
use fpline_tariff::{
    ChargeabilityChronology, ChargeabilityEvent, OperativeRoute, RefundScope,
    billing::{refund::Order, *},
};
use fpline_time::{CivilDate, Month};
use std::collections::{BTreeMap, BTreeSet};

fn q(v: i128) -> Q {
    Q::from_integer(v)
}
fn usd(v: i128) -> Money {
    Money::new(Ccy::Usd, v)
}
fn date(s: &str) -> CivilDate {
    s.parse().unwrap()
}
fn sample() -> (Terms, Determinant, ChargeabilityEvent) {
    let month = Month::new(2027, 3).unwrap();
    let scope = BillingScope {
        system: "SYS-A".into(),
        shipper: "ship_one".into(),
        agreement: "sa_A".into(),
        point: "PT-100".into(),
        month,
    };
    let terms = Terms {
        scope: scope.clone(),
        first: month.start(),
        last: month.end_inclusive(),
        mdq: q(500000),
        reservation: Reservation::Monthly(q(1240)),
        fuel: Fuel::InKind(Q::new(12, 1000).unwrap()),
        lauf: Q::ZERO,
        surcharge_cents_per_dth: Q::ZERO,
        overrun_cents_per_dth: Q::ZERO,
        release_credit: usd(0),
        service_credit: usd(0),
    };
    let input = Determinant {
        scope: scope.clone(),
        vintage: Some(0),
        readings: (1..=31)
            .map(|d| (CivilDate::new(2027, 3, d).unwrap(), q(480000)))
            .collect(),
        overrun_dth: q(0),
        evidence: hash(b"meter"),
    };
    let rate = ChargeabilityEvent {
        event_id: "ev_01".into(),
        system_id: scope.system,
        agreement_id: scope.agreement,
        rate_schedule: "FT".into(),
        charge_code: "USAGE".into(),
        filing_ref: "TRF-FT-1".into(),
        filing_vintage: 1,
        docket: "RP-test".into(),
        governing_rule_and_edition: "test-rule-v1".into(),
        evidence_anchor: "anc_01".into(),
        anchor_seq: 1,
        date_basis: "gas_day_cct".into(),
        route: OperativeRoute::NgaSection4Notice,
        notice_date: date("2027-01-01"),
        proposed_effective_date: month.start(),
        authorization_date: Some(date("2027-02-01")),
        actual_effective_start: Some(month.start()),
        actual_effective_end: None,
        status: LegalStatus::Final {
            judicial_review_pending: false,
        },
        stay: None,
        suspension: None,
        supersedes_event_id: None,
        precedence_rank: 1,
        rate_minor_units: 100,
        rate_scale: 4,
        rate_unit: "Dth".into(),
        currency: "USD".into(),
        refund_scope: RefundScope::None,
        retroactivity: Retroactivity::None,
        authority_resolved: true,
    };
    (terms, input, rate)
}
fn bill(t: &Terms, d: &Determinant, r: &ChargeabilityEvent) -> Result<Bill> {
    let mut c = ChargeabilityChronology::new();
    c.append(r.clone()).unwrap();
    compile(t, &t.scope, Some(d), &c, "anc_01", 1)
}

#[test]
fn res_monthly_vs_daily() {
    let (mut t, d, r) = sample();
    let monthly = bill(&t, &d, &r).unwrap();
    assert_eq!(monthly.lines.reservation, usd(620000000));
    t.reservation = Reservation::Daily(q(40));
    assert_eq!(bill(&t, &d, &r).unwrap().lines, monthly.lines);
}
#[test]
fn mid_month_entry() {
    let (mut t, mut d, r) = sample();
    t.first = date("2027-03-16");
    d.readings.retain(|(day, _)| *day >= t.first);
    assert_eq!(bill(&t, &d, &r).unwrap().lines.reservation, usd(320000000));
}
#[test]
fn fuel_in_kind_and_cash() {
    let (mut t, d, r) = sample();
    let a = bill(&t, &d, &r).unwrap().lines;
    assert_eq!(
        (a.fuel_dth, a.fuel_cash, a.revenue().unwrap()),
        (178560, usd(0), usd(634880000))
    );
    t.fuel = Fuel::CashCentsPerDth(Q::new(1, 2).unwrap());
    t.lauf = Q::new(1, 1000).unwrap();
    let b = bill(&t, &d, &r).unwrap().lines;
    assert_eq!(
        (b.fuel_dth, b.fuel_cash, b.lauf_dth, b.revenue().unwrap()),
        (0, usd(7440000), 14880, usd(642320000))
    );
}
#[test]
fn two_agreements_one_shipper() {
    let (t, d, r) = sample();
    let base = bill(&t, &d, &r).unwrap();
    let mut other = t.clone();
    other.scope.agreement = "sa_B".into();
    let mut c = ChargeabilityChronology::new();
    c.append(r.clone()).unwrap();
    assert_eq!(
        compile(&other, &other.scope, None, &c, "anc_01", 1),
        Err(Refusal(201))
    );
    for field in 0..5 {
        let mut x = d.clone();
        match field {
            0 => x.scope.agreement = "sa_B".into(),
            1 => x.scope.shipper = "ship_two".into(),
            2 => x.scope.system = "SYS-B".into(),
            3 => x.scope.point = "PT-200".into(),
            _ => x.scope.month = Month::new(2027, 4).unwrap(),
        }
        assert_eq!(bill(&t, &x, &r), Err(Refusal(103)));
        assert_eq!(
            compile(&t, &x.scope, Some(&d), &c, "anc_01", 1),
            Err(Refusal(103))
        );
    }
    let mut missing = d.clone();
    missing.readings.pop();
    assert_eq!(bill(&t, &missing, &r), Err(Refusal(201)));
    assert_eq!(bill(&t, &d, &r).unwrap(), base);
}
#[test]
fn determinant_vintage_unspecified_221() {
    let (t, mut d, r) = sample();
    d.vintage = None;
    assert_eq!(bill(&t, &d, &r), Err(Refusal(221)));
    d.vintage = Some(2);
    assert_eq!(bill(&t, &d, &r).unwrap().vintage, 2);
}
#[test]
fn ppa_8c_deltas() {
    let (t, mut d, r) = sample();
    let original = bill(&t, &d, &r).unwrap().lines;
    d.readings[0].1 = q(428102);
    d.vintage = Some(1);
    let first = bill(&t, &d, &r).unwrap().lines;
    d.readings[0].1 = q(430000);
    d.vintage = Some(2);
    let second = bill(&t, &d, &r).unwrap().lines;
    let a = first.difference(original).unwrap();
    let b = second.difference(first).unwrap();
    assert_eq!(
        (a.revenue().unwrap(), a.reservation, a.fuel_dth),
        (usd(-51898), usd(0), -623)
    );
    assert_eq!(
        (b.revenue().unwrap(), b.reservation, b.fuel_dth),
        (usd(1898), usd(0), 23)
    );
    for [a, b] in [[a, b], [b, a]] {
        assert_eq!(
            a.revenue()
                .unwrap()
                .checked_add(b.revenue().unwrap())
                .unwrap(),
            usd(-50000)
        );
        assert_eq!(a.fuel_dth + b.fuel_dth, -600);
    }
}
#[test]
fn revenue_identity_and_partition() {
    let (mut t, mut d, r) = sample();
    for i in 1..=64 {
        t.surcharge_cents_per_dth = q(i);
        t.overrun_cents_per_dth = q(10);
        t.release_credit = usd(15 * i);
        t.service_credit = usd(7 * i);
        d.overrun_dth = q(i);
        let a = bill(&t, &d, &r).unwrap();
        assert_eq!(
            a.lines.revenue().unwrap().minor(),
            634880000 + 14880000 * i + 10 * i - 22 * i
        );
        let mut split = d.clone();
        split.readings[0].1 = q(i);
        split.readings.push((t.first, q(480000 - i)));
        split.readings.reverse();
        assert_eq!(bill(&t, &split, &r).unwrap(), a);
    }
}
#[test]
fn remand_without_vacatur_bills() {
    let (t, d, mut r) = sample();
    r.status = LegalStatus::VacatedOrRemanded { vacatur: false };
    assert_eq!(bill(&t, &d, &r), Err(Refusal(222)));
    r.refund_scope = RefundScope::OperativeRemandWithExposure {
        remand_order_ref: "order_1".into(),
        controlling_docket: r.docket.clone(),
        nl18_exposure: true,
        rule: "rule-1".into(),
    };
    r.retroactivity = Retroactivity::RefundWithInterest {
        rule: ScopeId::parse("rule-1").unwrap(),
    };
    assert_eq!(
        bill(&t, &d, &r).unwrap().refund_exposures,
        BTreeSet::from(["TRF-FT-1".into()])
    );
    r.status = LegalStatus::VacatedOrRemanded { vacatur: true };
    assert_eq!(bill(&t, &d, &r), Err(Refusal(222)));
    r.status = LegalStatus::Suspended;
    assert_eq!(bill(&t, &d, &r), Err(Refusal(705)));
    r.agreement_id = "sa_B".into();
    assert_eq!(bill(&t, &d, &r), Err(Refusal(700)));
}

fn tracker() -> Tracker {
    Tracker {
        opening: q(10),
        forecast_cost: q(100),
        forecast_basis: q(10000),
        actual_cost: q(100),
        actual_basis: q(10000),
        separately_settled: q(0),
        floor: q(0),
        cap: q(1),
        filed: Q::new(9, 1000).unwrap(),
        period: Month::new(2027, 3).unwrap(),
        due: date("2027-04-20"),
        evaluated: date("2027-04-10"),
    }
}
#[test]
fn tracker_90_dth_and_late_ppa() {
    let mut t = tracker();
    let a = t.reconcile().unwrap();
    assert_eq!((a.recovery, a.balance), (q(90), q(0)));
    t.actual_cost = q(104);
    assert_eq!(t.reconcile().unwrap().balance, q(-4));
    t.filed = Q::new(11, 1000).unwrap();
    assert_eq!(t.reconcile(), Err(Refusal(709)));
    t.evaluated = date("2027-04-21");
    assert_eq!(t.reconcile(), Err(Refusal(710)));
}
#[test]
fn tracker_capped_rate() {
    // Plan §19.4: B_close = B_open + eligible recovery − eligible actual cost
    // − separately settled credits. At the 8/1000 cap the period recovers
    // 80 Dth against 100 Dth of cost, so each period leaves 20 Dth plus its
    // settled credit unrecovered, and the shortfall carries forward:
    // 10 + 80 − 100 − 0 = −10, then −10 + 80 − 100 − 1 = −31, then −53, −73.
    let mut t = tracker();
    t.filed = Q::new(8, 1000).unwrap();
    t.cap = t.filed;
    let mut balance = 10;
    let mut closes = Vec::new();
    for i in 0..48 {
        t.opening = q(balance);
        t.separately_settled = q(i % 3);
        let u = t.reconcile().unwrap();
        assert_eq!(u.fraction, t.cap);
        balance += 80 - 100 - i % 3;
        assert_eq!((u.recovery, u.balance), (q(80), q(balance)));
        closes.push(balance);
    }
    assert_eq!(closes[..4], [-10, -31, -53, -73]);
    // 48 periods of 20 Dth shortfall, plus 16 cycles of 0 + 1 + 2 settled.
    assert_eq!(balance, 10 - 48 * 20 - 16 * 3);
}
fn order(first: &str, count: i64, amount: i128, final_day: &str, pay: &str) -> Order {
    let start = date(first);
    Order {
        final_order: date(final_day),
        due: None,
        report_due: None,
        payment: date(pay),
        prime: (2027..=2028)
            .flat_map(|y| (1..=4).map(move |i| ((y, i), Q::new(7, 100).unwrap())))
            .collect(),
        collections: (0..count)
            .map(|i| (start.checked_add_days(i).unwrap(), q(amount)))
            .collect(),
    }
}
#[test]
fn refund_8a() {
    let mut o = order("2027-08-01", 366, 1500000, "2028-07-31", "2028-09-29");
    let r = o.calculate().unwrap();
    assert_eq!(
        (r.principal, r.interest, r.total),
        (usd(549000000), usd(26144117), usd(575144117))
    );
    assert_eq!(r.accrued_at_quarter_end.len(), 4);
    assert_eq!(
        (r.due, r.report_due),
        (date("2028-09-29"), date("2028-10-29"))
    );
    r.verify_payment(Some(r.total), r.payment, r.report_due)
        .unwrap();
    for p in [None, Some(r.principal)] {
        assert_eq!(
            r.verify_payment(p, r.payment, r.report_due),
            Err(Refusal(708))
        )
    }
    o.payment = date("2028-09-30");
    assert_eq!(o.calculate(), Err(Refusal(708)));
}
#[test]
fn refund_quarter_boundary() {
    let mut o = order("2028-03-30", 2, 1000000, "2028-03-31", "2028-04-02");
    o.prime.insert((2028, 1), Q::new(8, 100).unwrap());
    o.prime.insert((2028, 2), Q::new(75, 1000).unwrap());
    o.due = Some(date("2028-04-02"));
    o.report_due = Some(date("2028-04-15"));
    let r = o.calculate().unwrap();
    assert_eq!(r.total, usd(2001480));
    assert_eq!(r.report_due, o.report_due.unwrap());
    o.prime.remove(&(2028, 2));
    assert_eq!(o.calculate(), Err(Refusal(201)));
}
#[test]
fn accrual_stops_at_the_cut_and_preserves_fractional_quarter_interest() {
    let mut o = order("2028-03-30", 3, 1000000, "2028-04-01", "2028-04-02");
    o.prime.insert((2028, 1), Q::new(8, 100).unwrap());
    o.prime.remove(&(2028, 2));
    let end = date("2028-03-31");
    let march = o.accrue_through(end).unwrap();
    // Two collections, three principal-days, no April collection or rate.
    assert_eq!(march.through, end);
    assert_eq!(march.principal, usd(2000000));
    assert_eq!(march.interest, usd(658));
    assert_eq!(march.total, usd(2000658));
    assert_eq!(
        march.accrued_at_quarter_end[&end],
        Q::new(240000, 365).unwrap()
    );
    assert_eq!(o.accrue_through(date("2028-04-01")), Err(Refusal(201)));
    o.prime.insert((2028, 2), Q::new(75, 1000).unwrap());
    assert_eq!(o.accrue_through(end).unwrap(), march);
    let full = o.calculate().unwrap();
    let payment = o.accrue_through(o.payment).unwrap();
    assert_eq!(payment.total, usd(3001891));
    assert_eq!(payment.total, full.total);
    assert_eq!(payment.interest, full.interest);
    assert_eq!(payment.principal, usd(3000000));
    assert_eq!(payment.accrued_at_quarter_end, full.accrued_at_quarter_end);
    for cut in ["2028-03-29", "2028-04-03"] {
        assert_eq!(o.accrue_through(date(cut)), Err(Refusal(708)));
    }
    o.due = Some(date("2028-04-01"));
    assert_eq!(o.accrue_through(end), Err(Refusal(708)));
}

#[test]
fn partial_quarter_accrues_unpaid_days_without_daily_cent_rounding() {
    let o = order("2028-02-27", 1, 1000, "2028-03-01", "2028-03-10");
    let feb = o.accrue_through(date("2028-02-29")).unwrap();
    assert_eq!(
        (feb.principal, feb.interest, feb.total),
        (usd(1000), usd(1), usd(1001))
    );
    assert!(feb.accrued_at_quarter_end.is_empty());
}

#[test]
fn refund_leap_day() {
    assert_eq!(
        order("2028-02-28", 3, 1000000, "2028-03-01", "2028-03-01")
            .calculate()
            .unwrap()
            .total,
        usd(3001151)
    );
}

fn outage() -> (CurtailmentEvent, ScheduledQuantity) {
    let qty = |mantissa, unit: &str| QtyParts {
        mantissa,
        kind: unit.into(),
        scale: 0,
        basis: "BTU-IT".into(),
        source_scale: 0,
        reporting_scale: 0,
        currency: None,
    };
    let receipt = |name: &str| ReceiptRef {
        receipt_id: name.parse().unwrap(),
        digest: *hash(name.as_bytes()).as_bytes(),
    };
    let e = CurtailmentEvent {
        id: "curt_test_1".parse().unwrap(),
        event_vintage: 1,
        supersedes: None,
        system_id: "SYS-A".into(),
        gas_day: GasDayKey::new(2027, 3, 1).unwrap(),
        cycle: NaesbCycle::Intraday1,
        event_instant_unix_secs: 1803920400,
        affected_scope: vec!["PT-100".into()],
        schedule_vintage: 2,
        shortfall: qty(20, "Dth_per_d"),
        remaining_flow_limit: qty(80, "Dth_per_d"),
        elapsed_qty: qty(20, "Dth"),
        applied_rule: "TRF-1".into(),
        cause: "outage".into(),
        predecessor_schedules: vec!["sch_orig".parse().unwrap()],
        affected_rights: vec!["CTR-A".parse().unwrap(), "CTR-B".parse().unwrap()],
        notice_receipts: vec![receipt("rcpt_notice")],
        credit_inputs: BTreeMap::from([
            ("CTR-A".into(), qty(15, "Dth")),
            ("CTR-B".into(), qty(5, "Dth")),
        ]),
        initiating_schedule_receipt: receipt("rcpt_init"),
        anchor_id: "anc_0000000000000010".parse().unwrap(),
        originating_receipt: receipt("rcpt_outage"),
        source_access_scope: "scope:tariff".into(),
    };
    let s = ScheduledQuantity {
        id: "sch_current".parse().unwrap(),
        nom: "nom_current".parse().unwrap(),
        point: "PT-100".parse().unwrap(),
        gas_day: e.gas_day,
        cycle: e.cycle,
        qty: qty(80, "Dth_per_d"),
        priority_class: PriorityClass::FirmPrimary,
        binding_constraint: None,
        bumped_qty: qty(20, "Dth_per_d"),
        epsq: qty(25, "Dth_per_d"),
        posted_receipt: Some(receipt("rcpt_posted")),
        receipt_scope: e.source_access_scope.clone(),
        curtailment_ref: Some(e.citation().unwrap()),
    };
    (e, s)
}
fn credit(e: &CurtailmentEvent, s: &[&[u8]], id: &str) -> Result<Money> {
    outage_credit(
        e,
        s,
        id,
        &sample().0.scope,
        &BTreeSet::from([e.source_access_scope.clone()]),
        q(40),
    )
    .map(|p| p.0)
}
#[test]
fn service_credit_outage() {
    let (e, s) = outage();
    let raw = e.encode().unwrap();
    assert_eq!(
        credit(
            &decode_curtailment_event(&raw).unwrap(),
            &[&s.encode_v2().unwrap()],
            "CTR-A"
        ),
        Ok(usd(600))
    );
}
#[test]
fn one_event_multiple_schedules() {
    let (e, mut s) = outage();
    let a = s.encode_v2().unwrap();
    s.id = "sch_other".parse().unwrap();
    let b = s.encode_v2().unwrap();
    assert_eq!(credit(&e, &[&a, &b], "CTR-A"), Ok(usd(600)));
    assert_eq!(credit(&e, &[&b], "CTR-B"), Ok(usd(200)));
}
#[test]
fn replay_bd816_shared_firm_shortfall_from_five_frozen_frames() {
    let event = decode_curtailment_event(include_bytes!(
        "../../../fixtures/formats/allocation/v1/curt_event_001.bin"
    ))
    .unwrap();
    let allocation = decode_allocation(include_bytes!(
        "../../../fixtures/formats/allocation/v1/alc_curt_covered.bin"
    ))
    .unwrap();
    let mut credit = decode_service_credit_citation(include_bytes!(
        "../../../fixtures/formats/allocation/v1/bil_curt_credit_1.bin"
    ))
    .unwrap();
    let schedules: [&[u8]; 2] = [
        include_bytes!("../../../fixtures/formats/allocation/v2/sch_bumped_epsq_curt_1.bin"),
        include_bytes!("../../../fixtures/formats/allocation/v2/sch_curt_2.bin"),
    ];
    let scope = BillingScope {
        month: Month::new(2025, 2).unwrap(),
        system: "SYS-GAS-1".into(),
        shipper: "SHP-ALPHA".into(),
        ..sample().0.scope
    };
    let custody = BTreeSet::from(["scope:public-tariff-curtailment".into()]);
    let replay = |credit: &ServiceCreditCitation, s: &BillingScope, contract: &str| {
        Outage {
            event: &event,
            schedules: &schedules,
            allocation: &allocation,
            credit,
        }
        .for_agreement(s, contract, &custody, q(40))
    };
    let right = "CTR-FT-001";
    assert_eq!(
        replay(&credit, &scope, right),
        Ok(ServiceCredit {
            amount: usd(600),
            dth: q(15),
            pool: q(20)
        })
    );
    let other = BillingScope {
        shipper: "SHP-BETA".into(),
        ..scope.clone()
    };
    assert_eq!(replay(&credit, &other, right), Err(Refusal(103)));
    assert_eq!(replay(&credit, &scope, "CTR-FT-002"), Err(Refusal(103)));
    credit.credited_qty.mantissa = 21;
    assert_eq!(replay(&credit, &scope, right), Err(Refusal(103)));
    credit.credited_qty.mantissa = 15;
    credit.curtailment_ref.originating_receipt.digest[0] ^= 1;
    assert_eq!(replay(&credit, &scope, right), Err(Refusal(103)));
}
#[test]
fn credit_needs_posted_schedule_and_compatible_daily_limit() {
    let (mut e, mut s) = outage();
    let posted = s.posted_receipt.take();
    assert_eq!(
        credit(&e, &[&s.encode_v2().unwrap()], "CTR-A"),
        Err(Refusal(103))
    );
    s.posted_receipt = posted;
    for (kind, basis, limit) in [
        ("Dth", "BTU-IT", 20),
        ("Dth_per_d", "other", 20),
        ("Dth_per_d", "BTU-IT", 19),
    ] {
        e.shortfall.kind = kind.into();
        e.shortfall.basis = basis.into();
        e.shortfall.mantissa = limit;
        s.curtailment_ref = Some(e.citation().unwrap());
        assert_eq!(
            credit(&e, &[&s.encode_v2().unwrap()], "CTR-A"),
            Err(Refusal(103))
        );
    }
}
#[test]
fn custody_and_legacy_scope() {
    let (e, mut s) = outage();
    assert_eq!(
        outage_credit(
            &e,
            &[&s.encode_v2().unwrap()],
            "CTR-A",
            &sample().0.scope,
            &BTreeSet::new(),
            q(40)
        ),
        Err(Refusal(380))
    );
    s.curtailment_ref = None;
    let old = s.encode_legacy_v1().unwrap();
    assert_eq!(
        decode_scheduled_quantity(&old)
            .unwrap()
            .record
            .receipt_scope,
        e.source_access_scope
    );
    assert_eq!(credit(&e, &[&old], "CTR-A"), Err(Refusal(103)));
}
#[test]
fn superseded_outage_requires_new_receipt() {
    let (e, mut s) = outage();
    let old = s.encode_v2().unwrap();
    let mut next = e.clone();
    next.id = "curt_test_2".parse().unwrap();
    next.event_vintage = 2;
    next.supersedes = Some(e.id.clone());
    next.originating_receipt.receipt_id = "rcpt_changed".parse().unwrap();
    next.credit_inputs.get_mut("CTR-A").unwrap().mantissa = 12;
    assert_eq!(credit(&next, &[&old], "CTR-A"), Err(Refusal(103)));
    s.curtailment_ref = Some(next.citation().unwrap());
    assert_eq!(
        credit(&next, &[&s.encode_v2().unwrap()], "CTR-A"),
        Ok(usd(480))
    );
    assert_eq!(credit(&e, &[&old], "CTR-A"), Ok(usd(600)));
}
