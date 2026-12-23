//! KA-CAP-01 and KA-CAP-03 (alias KA-SUB-14): the release, recall and renewal
//! provisions of 18 CFR part 284 and the time-basis law, on a hand-built
//! three-segment line. Every expected value here is worked by hand.
use fpline_claim::{LegalFactId, ScopeId};
use fpline_core::{
    CalendarId, ClauseId, ContractId, PointId, RuntimeId, hash::hash, ids::SegmentId,
};
use fpline_firm::algebra::*;
use fpline_firm::{
    Agreement, Directed, Direction, Error, JurisdictionalBasis, Notice, PostedUnit, Rate,
};
use fpline_tariff::SourceIdentity;
use fpline_time::chicago::resolve_chicago_gas_day;
use fpline_time::{
    CalendarEvidence, CivilDate, Cycle, CycleMoment, CycleRegistry, CycleRule, CycleSchedule,
    GasDay, GasDayCalendar, Instant, LocalTime, Month, TimeInterval, ZoneDatabase,
};
use fpline_units::{
    BasisDefinition, BasisId, BasisRow, BtuDef, DailyQty, EnergyKind, ExactQty, Registry,
    RoundingMode, Source, TimeBasis, Unit, constants::btu_it_joules, rational::cmp_rational,
};
use std::collections::{BTreeMap, BTreeSet};

fn q(n: i128) -> Q {
    Q::from_integer(n)
}
fn f(n: i128, d: u128) -> Q {
    Q::new(n, d).unwrap()
}
fn d(s: &str) -> CivilDate {
    s.parse().unwrap()
}
fn id(s: &str) -> ScopeId {
    ScopeId::parse(s).unwrap()
}
fn clause(s: &str) -> ClauseId {
    ClauseId::parse(&format!("CLAUSE-{s}")).unwrap()
}
fn fact(s: &str) -> LegalFactId {
    LegalFactId::parse(&format!("lf_{}", hash(s.as_bytes()))).unwrap()
}
fn point(s: &str) -> PointId {
    PointId::parse(&format!("PT-{s}")).unwrap()
}
fn contract(s: &str) -> ContractId {
    ContractId::parse(&format!("CTR-{s}")).unwrap()
}
fn envelope_id() -> RuntimeId {
    RuntimeId::parse("dve_0000000000000001").unwrap()
}
fn utc(date: &str, hour: u8, minute: u8) -> Instant {
    Instant::from_utc(d(date), hour, minute, 0).unwrap()
}
fn on(segment: &str, direction: Direction) -> Directed {
    Directed {
        segment: SegmentId::parse(&format!("SEG-{segment}")).unwrap(),
        direction,
    }
}
fn haul(from: &str, to: &str, path: &[(&str, Direction)]) -> Combination {
    Combination {
        receipt: point(from),
        delivery: point(to),
        path: path.iter().map(|(s, way)| on(s, *way)).collect(),
    }
}
#[track_caller]
fn refuses<T>(v: Result<T, Error>, code: u16) {
    assert_eq!(v.err().map(Error::code), Some(code), "expected {code}");
}

use Direction::{Forward, Reverse};
const START: &str = "2027-01-01";
const END: &str = "2032-01-01";

/// PT-A to PT-D over SEG-1, SEG-2 and SEG-3: 10,000 Dth/d forward, 4,000 back.
struct Line {
    zones: ZoneDatabase,
    calendar: GasDayCalendar,
    cycles: CycleRegistry,
}
impl Line {
    fn new() -> Self {
        let (zones, day) = resolve_chicago_gas_day(d("2027-01-15")).unwrap();
        let calendar = day.calendar().clone();
        let cycles = CycleRegistry::naesb_reference(&calendar).unwrap();
        Self {
            zones,
            calendar,
            cycles,
        }
    }
    fn day(&self, date: &str) -> GasDay {
        self.calendar.day(d(date), &self.zones).unwrap()
    }
    fn term(&self, from: &str, until: &str) -> Term {
        Term::gas_days(&self.calendar, &self.zones, d(from), d(until)).unwrap()
    }
    fn cycle(&self, date: &str, cycle: Cycle) -> CycleSchedule {
        self.cycles
            .schedule(&self.day(date), cycle, &self.zones)
            .unwrap()
    }
    fn cycles_on(&self, dates: &[&str]) -> Vec<CycleSchedule> {
        dates
            .iter()
            .flat_map(|date| Cycle::ALL.map(|c| self.cycle(date, c)))
            .collect()
    }
    /// The same calendar, with the last cycle's flow moved to hour 12.
    fn noon(&self, date: &str) -> CycleSchedule {
        let at = |h| CycleMoment::new(0, LocalTime::new(h, 0, 0).unwrap()).unwrap();
        let rows = self
            .cycles
            .rows()
            .map(|r| {
                if r.cycle() == Cycle::Intraday3 {
                    CycleRule::new(r.cycle(), at(18), at(19), at(20), at(21), r.bumping()).unwrap()
                } else {
                    r.clone()
                }
            })
            .collect();
        let evidence = CalendarEvidence::synthetic("hour-12 recall", hash(b"hour 12")).unwrap();
        CycleRegistry::new(&self.calendar, rows, evidence)
            .unwrap()
            .schedule(&self.day(date), Cycle::Intraday3, &self.zones)
            .unwrap()
    }
    fn years(&self) -> TimeInterval {
        self.term("2026-01-01", "2050-01-01").over()
    }
    fn system(&self) -> System {
        let segment = |from, to| Segment {
            from: point(from),
            to: point(to),
            forward: Steps::flat(self.years(), q(10_000)),
            reverse: Steps::flat(self.years(), q(4_000)),
        };
        let name = |s: &str| SegmentId::parse(&format!("SEG-{s}")).unwrap();
        System {
            unit: PostedUnit::Dth,
            basis: TimeBasis::ContractDay(clause("gas-day")),
            calendar: self.calendar.clone(),
            segments: BTreeMap::from([
                (name("1"), segment("A", "B")),
                (name("2"), segment("B", "C")),
                (name("3"), segment("C", "D")),
            ]),
            envelopes: BTreeMap::from([(
                envelope_id(),
                Envelope {
                    effective: self.years(),
                    conditions: id("design-winter-day"),
                    combinations: BTreeSet::from([
                        full(),
                        haul("A", "B", &[("1", Forward)]),
                        haul("A", "C", &[("1", Forward), ("2", Forward)]),
                        haul("B", "D", &[("2", Forward), ("3", Forward)]),
                        haul("C", "D", &[("3", Forward)]),
                        haul("B", "A", &[("1", Reverse)]),
                        haul("D", "B", &[("3", Reverse), ("2", Reverse)]),
                    ]),
                    shared: Vec::new(),
                },
            )]),
            inseparable: BTreeMap::from([(point("C"), clause("one-way-regulator"))]),
            overlap: None,
        }
    }
    fn grant(&self, name: &str, daily: i128) -> Grant {
        Grant {
            contract: contract(name),
            schedule: id("FT-1"),
            holder: id("shipper"),
            jurisdiction: JurisdictionalBasis::Part284,
            agreement: agreement(),
            unit: PostedUnit::Dth,
            basis: TimeBasis::ContractDay(clause("gas-day")),
            term: self.term(START, END),
            daily: vec![(self.term(START, END), q(daily))],
            primary: full(),
            secondary: BTreeSet::new(),
            profile: Profile::Uniform(Citation::Assumption(id("uniform-profile"))),
            standing: Standing::New {
                executed: Some(fact("executed")),
                certificate: Some(Certificate {
                    order: fact("certificate"),
                    in_force: self.years(),
                    covers: ["1", "2", "3"]
                        .map(|s| SegmentId::parse(&format!("SEG-{s}")).unwrap())
                        .into(),
                }),
                envelope: Some(envelope_id()),
            },
        }
    }
    fn root(&self, daily: i128) -> (Rights, RuntimeId) {
        Rights::new(self.system())
            .issue(self.grant("0042", daily))
            .unwrap()
    }
    fn offer(&self, right: &RuntimeId, key: &str, daily: i128, from: &str, until: &str) -> Offer {
        Offer {
            key: id(key),
            right: right.clone(),
            contract: contract("0042"),
            releasing: id("shipper"),
            designated: Some(id("replacement")),
            schedule: id("FT-1"),
            daily: q(daily),
            term: self.term(from, until),
            recall: Some(recall_terms()),
            rate: usd(30),
            consideration: None,
            exemption: None,
            earlier: None,
            award: AwardRule::HighestRate(clause("highest-rate")),
            posting_seconds: 3600,
        }
    }
    /// A release of 31 days or less, acquired without bidding.
    fn short(&self, right: &RuntimeId, key: &str, daily: i128, from: &str, until: &str) -> Release {
        let mut offer = self.offer(right, key, daily, from, until);
        offer.exemption = Some(Exemption::Short);
        exempt(offer, from)
    }
}
fn full() -> Combination {
    haul("A", "D", &[("1", Forward), ("2", Forward), ("3", Forward)])
}
fn agreement() -> Agreement {
    Agreement {
        rate: Some(Rate::Maximum {
            component: clause("maximum"),
        }),
        service_all_year: Some(true),
        rofr_clause: Some(clause("first-refusal")),
        window: Some(Notice {
            opens: d("2031-01-01"),
            closes_exclusive: d("2031-07-01"),
        }),
        rollover: Some(clause("evergreen")),
        minimum_bill: None,
        minimum_take: None,
        path: full().path,
    }
}
fn recall_terms() -> RecallTerms {
    RecallTerms {
        clause: clause("recall"),
        cycles: Cycle::ALL.into(),
        notice_seconds: 3600,
    }
}
/// Cents per Dth-day of reservation.
fn usd(cents: i128) -> Charge {
    Charge {
        usd: f(cents, 100),
        per: id("dth-day-reserved"),
    }
}
/// The filed maximum: 50 cents for schedule FT-1.
fn filed(line: &Line) -> Vec<MaximumRate> {
    vec![MaximumRate {
        charge: usd(50),
        schedule: id("FT-1"),
        clause: clause("maximum"),
        source: SourceIdentity::new("Sheet No. 20", hash(b"sheet 20")).unwrap(),
        effective: line.years(),
    }]
}
fn exempt(offer: Offer, notified: &str) -> Release {
    let line = Line::new();
    let told = d(notified).checked_add_days(-2).unwrap();
    let at = |hour| Instant::from_utc(told, hour, 0, 0).unwrap();
    let release = Release::draft(offer, &filed(&line), told).unwrap();
    assert_eq!(release.branch(), Branch::Exempt);
    release
        .designate(at(14))
        .and_then(|r| r.notify(at(15)))
        .unwrap()
}
fn bid(who: &str, cents: i128, daily: i128, days: i64) -> Bid {
    Bid {
        bidder: id(who),
        rate: usd(cents),
        daily: q(daily),
        days,
    }
}
/// Notice, a two-hour posting, and the close of bidding.
fn closed(offer: Offer, notified: &str) -> Release {
    Release::draft(offer, &filed(&Line::new()), d(notified))
        .and_then(|r| r.notice(utc(notified, 14, 0)))
        .and_then(|r| r.post(utc(notified, 15, 0), utc(notified, 17, 0)))
        .and_then(|r| r.close(utc(notified, 17, 0)))
        .unwrap()
}
fn all(rights: &Rights, id: &RuntimeId, day: &GasDay, expected: Q) {
    let got = rights.on(id, day).unwrap();
    assert!(!got.is_empty());
    for total in got.values() {
        assert_eq!(*total, Some(expected));
    }
}
/// Three decimals, as the plan prints them.
fn shown(v: Q) -> String {
    let r = v.round_scaled(3, RoundingMode::HalfEven).unwrap().value;
    format!("{}.{:03}", r / 1000, r % 1000)
}

// KA-CAP-03: the time-basis law.

#[test]
fn a_physical_rate_totals_differently_on_23_24_and_25_hour_days() {
    let line = Line::new();
    for (date, hours, exact, display) in [
        ("2027-03-13", 23, f(2_875, 3), "958.333"),
        ("2027-01-15", 24, q(1_000), "1000.000"),
        ("2027-11-06", 25, f(3_125, 3), "1041.667"),
    ] {
        let day = line.day(date);
        assert_eq!(day.hours().unwrap(), hours);
        let total = physical_total(q(1_000), &day).unwrap();
        assert_eq!(total, exact);
        assert_eq!(shown(total), display);
    }
}

#[test]
fn a_daily_quantity_becomes_hourly_only_through_a_cited_profile() {
    let line = Line::new();
    let uniform = Profile::Uniform(Citation::Assumption(id("uniform-profile")));
    for (date, exact, display) in [
        ("2027-03-13", f(10_000, 23), "434.783"),
        ("2027-01-15", f(1_250, 3), "416.667"),
        ("2027-11-06", q(400), "400.000"),
    ] {
        let day = line.day(date);
        let at = day.span().start();
        let hour = hourly(Some(&uniform), q(10_000), &day, at, &[]).unwrap();
        assert_eq!(hour, exact);
        assert_eq!(shown(hour), display);
        refuses(hourly(None, q(10_000), &day, at, &[]), 180);
    }
}

fn exhibit_b(reading: Option<DayEnd>) -> SwingClause {
    SwingClause {
        clause: clause("exhibit-b"),
        periods: 2,
        period_hours: 3,
        peak: f(1, 20),
        apart_hours: 8,
        overnight_hours: 9,
        between: f(1, 27),
        average: f(1, 24),
        reading,
    }
}

#[test]
fn exhibit_b_is_undecided_on_a_25_hour_day_without_a_cited_reading() {
    let line = Line::new();
    let (usual, long) = (line.day("2027-01-15"), line.day("2027-11-06"));
    let open = exhibit_b(None);
    let mdq = q(2_700);
    assert_eq!(open.day_total(mdq, mdq, &usual).unwrap(), Some(mdq));
    // Ten hours remain: 1 - 6/20 - 8/27 of the day, or 109/2700 an hour.
    assert_eq!(
        open.remaining_hours(mdq, mdq, &usual).unwrap(),
        Some(q(109))
    );
    assert_eq!(open.day_total(mdq, mdq, &long).unwrap(), None);
    assert_eq!(open.remaining_hours(mdq, mdq, &long).unwrap(), None);
    assert_eq!(
        Profile::Swing(open).day_limit(mdq, &long).unwrap(),
        None,
        "never a silent MDQ over 25 hours"
    );
    let whole = exhibit_b(Some(DayEnd::WholeSchedule(clause("day-end-1"))));
    assert_eq!(
        whole.day_total(q(2_400), mdq, &long).unwrap(),
        Some(q(2_400))
    );
    // Read literally the average is 25/24 of the schedule, which the contract
    // quantity caps when the schedule is already at it.
    let literal = exhibit_b(Some(DayEnd::LiteralAverage(clause("day-end-2"))));
    assert_eq!(
        literal.day_total(q(2_400), mdq, &long).unwrap(),
        Some(q(2_500))
    );
    assert_eq!(literal.day_total(mdq, mdq, &long).unwrap(), Some(mdq));
    refuses(literal.day_total(q(2_701), mdq, &long), 106);
}

#[test]
fn exhibit_b_periods_hold_their_gaps_within_and_across_gas_days() {
    let line = Line::new();
    let clause = exhibit_b(None);
    let (one, two) = (line.day("2027-01-15"), line.day("2027-01-16"));
    let hours = |day: &GasDay, from: u8, to: u8| {
        TimeInterval::new(day.instant(from).unwrap(), day.instant(to).unwrap()).unwrap()
    };
    let first = [hours(&one, 0, 3), hours(&one, 11, 14)];
    let next = [hours(&two, 0, 3)];
    clause
        .check_periods(&[(&one, &first[..]), (&two, &next[..])])
        .unwrap();
    // Seven hours apart within the day.
    let close = [hours(&one, 0, 3), hours(&one, 10, 13)];
    refuses(clause.check_periods(&[(&one, &close[..])]), 203);
    // The second period ends at hour 16, so the next day's may start at hour 1.
    let late = [hours(&one, 0, 3), hours(&one, 13, 16)];
    refuses(
        clause.check_periods(&[(&one, &late[..]), (&two, &next[..])]),
        203,
    );
    let later = [hours(&two, 1, 4)];
    clause
        .check_periods(&[(&one, &late[..]), (&two, &later[..])])
        .unwrap();
    let three = [hours(&one, 0, 1), hours(&one, 9, 10), hours(&one, 18, 19)];
    refuses(clause.check_periods(&[(&one, &three[..])]), 203);
    // An hour between the two periods has the lower limit.
    let swing = Profile::Swing(clause);
    let at = |h| {
        hourly(
            Some(&swing),
            q(2_700),
            &one,
            one.instant(h).unwrap(),
            &first,
        )
        .unwrap()
    };
    assert_eq!((at(1), at(5), at(12)), (q(135), q(100), q(135)));
}

#[test]
fn mixed_time_bases_refuse_180_103_and_186_at_their_own_operations() {
    let line = Line::new();
    let source = |s: &str| Source::new(s, hash(s.as_bytes())).unwrap();
    let basis = BasisId::parse("BTU-IT").unwrap();
    let registry = Registry::new(
        [BasisRow::new(
            basis.clone(),
            Unit::Dth,
            BasisDefinition::Energy {
                btu: BtuDef::It,
                joules_per_btu: btu_it_joules(),
            },
            source("International Table Btu"),
        )
        .unwrap()],
        [],
    )
    .unwrap();
    let calendar = || CalendarId::parse("CAL-NAESB-CCT").unwrap();
    let daily = |on: TimeBasis| {
        let quantity = ExactQty::<EnergyKind>::new(1_000, 0, 0, 0, basis.clone(), &registry);
        DailyQty::new(quantity.unwrap(), on)
    };
    let gas = daily(TimeBasis::GasDay(calendar()));
    let physical = daily(TimeBasis::PhysicalDuration);
    let civil = daily(TimeBasis::CalendarDay(calendar()));
    refuses(typed_sum(&gas, &physical), 180);
    refuses(typed_sum(&gas, &civil), 180);
    assert_eq!(
        typed_sum(&gas, &gas).unwrap().quantity().as_rational(),
        Ok(q(2_000))
    );
    refuses(same_support(gas.time_basis(), civil.time_basis()), 103);
    same_support(gas.time_basis(), gas.time_basis()).unwrap();
    refuses(
        same_day(&line.day("2027-01-15"), &line.day("2027-01-16")),
        186,
    );
    // The first decisive refusal of `issue`, on a grant wrong in both ways.
    let mut grant = line.grant("0042", 1_000);
    grant.basis = TimeBasis::GasDay(calendar());
    grant.term = foreign_term(&line);
    refuses(Rights::new(line.system()).issue(grant), 103);
    let mut grant = line.grant("0042", 1_000);
    grant.term = foreign_term(&line);
    refuses(Rights::new(line.system()).issue(grant), 186);
}
/// The same dates on a calendar whose gas day starts at 07:00.
fn foreign_term(line: &Line) -> Term {
    let calendar = GasDayCalendar::new(
        CalendarId::parse("CAL-OTHER").unwrap(),
        "America/Chicago",
        LocalTime::new(7, 0, 0).unwrap(),
        line.zones.snapshot(),
        CalendarEvidence::synthetic("another tariff", hash(b"another tariff")).unwrap(),
    )
    .unwrap();
    Term::gas_days(&calendar, &line.zones, d(START), d(END)).unwrap()
}

#[test]
fn an_oil_month_total_stays_on_its_calendar_day_basis() {
    let civil = TimeBasis::CalendarDay(CalendarId::parse("CAL-CIVIL").unwrap());
    for (month, total) in [(2, 16_380_000), (3, 18_135_000)] {
        let month = Month::new(2027, month).unwrap();
        let (sum, basis) = month_total(q(585_000), &civil, month).unwrap();
        assert_eq!((sum, &basis), (q(total), &civil));
    }
    let gas = TimeBasis::GasDay(CalendarId::parse("CAL-NAESB-CCT").unwrap());
    refuses(
        month_total(q(585_000), &gas, Month::new(2027, 2).unwrap()),
        103,
    );
}

#[test]
fn elapsed_quantity_follows_the_schedule_history() {
    let line = Line::new();
    let date = "2027-01-15";
    let day = line.day(date);
    // Order 809 footnote 132: 8 hours at 50 Dth/h, then 100 Dth/h.
    let eight = Elapsed::opening(&day)
        .flow(q(1_200), day.instant(8).unwrap())
        .unwrap();
    assert_eq!(eight.quantity(), q(400));
    assert_eq!(eight.reachable(q(2_400)).unwrap(), q(2_000));
    // PG&E CGT's chain through the three intraday cycles.
    let at = |c| line.cycle(date, c).flow_start();
    let first = Elapsed::opening(&day)
        .flow(q(12_000), at(Cycle::Intraday1))
        .unwrap();
    let second = first.flow(q(12_000), at(Cycle::Intraday2)).unwrap();
    let third = second.flow(q(15_000), at(Cycle::Intraday3)).unwrap();
    assert_eq!(
        [first.quantity(), second.quantity(), third.quantity()],
        [q(2_500), q(4_500), q(7_300)]
    );
    refuses(third.flow(q(7_299), day.span().end()), 742);
    // Actual-hours proration admits exactly the contract quantity on any day.
    for date in ["2027-03-13", "2027-11-06"] {
        let day = line.day(date);
        assert_eq!(Elapsed::opening(&day).reachable(q(2_400)), Ok(q(2_400)));
    }
}

// KA-CAP-01: recall and nomination, 284.12(b)(1)(ii).

#[test]
fn a_noon_recall_leaves_the_child_1800_and_returns_600() {
    let line = Line::new();
    let (rights, root) = line.root(2_400);
    let release = line.short(&root, "noon", 2_400, "2027-01-10", "2027-01-20");
    let (rights, child) = rights.release(&release).unwrap();
    let day = line.day("2027-01-15");
    all(&rights, &child, &day, q(2_400));
    all(&rights, &root, &day, q(0));
    let cycle = line.noon("2027-01-15");
    let elapsed = Elapsed::opening(&day)
        .flow(q(2_400), cycle.flow_start())
        .unwrap();
    assert_eq!(elapsed.quantity(), q(1_200));
    let mut recall = Recall {
        right: &child,
        cycle: &cycle,
        told: day.span().start(),
        cut: Cut::Rate(q(1_200)),
        elapsed: &elapsed,
        scheduled: q(2_400),
        penalties: false,
    };
    let (after, notice) = rights.recall(&recall).unwrap();
    all(&after, &child, &day, q(1_800));
    all(&after, &root, &day, q(600));
    assert_eq!((notice.retained, notice.returned), (q(1_800), q(600)));
    assert!(notice.renominate, "2,400 scheduled no longer fits");
    assert_eq!(notice.holder, id("replacement"));
    // Before the flow instant nothing moved; the day after, half has.
    let before = Instant::from_unix_seconds(cycle.flow_start().unix_seconds() - 1);
    for x in after.exercisable(&child).unwrap().values() {
        assert_eq!(
            (x.at(before), x.at(cycle.flow_start())),
            (q(2_400), q(1_200))
        );
    }
    all(&after, &child, &line.day("2027-01-14"), q(2_400));
    all(&after, &child, &line.day("2027-01-16"), q(1_200));
    // Taking 1,200 out of the day's own total empties the rest of the day.
    recall.cut = Cut::DayTotal(q(1_200));
    let (after, notice) = rights.recall(&recall).unwrap();
    all(&after, &child, &day, q(1_200));
    all(&after, &root, &day, q(1_200));
    all(&after, &child, &line.day("2027-01-16"), q(1_200));
    assert_eq!(notice.retained, elapsed.quantity());
    // One more Dth would reach into what has already flowed.
    recall.cut = Cut::DayTotal(q(1_201));
    refuses(rights.recall(&recall), 742);
}

#[test]
fn a_recall_needs_its_terms_its_notice_and_its_own_gas_day() {
    let line = Line::new();
    let (rights, root) = line.root(5_000);
    let release = line.short(&root, "id1", 2_400, "2027-01-10", "2027-01-20");
    let (rights, child) = rights.release(&release).unwrap();
    let state = rights.canonical().unwrap();
    let day = line.day("2027-01-15");
    let cycle = line.cycle("2027-01-15", Cycle::Intraday1);
    let elapsed = Elapsed::opening(&day)
        .flow(q(2_400), cycle.flow_start())
        .unwrap();
    assert_eq!(elapsed.quantity(), q(500));
    // Told exactly one hour before the 10:00 deadline.
    let told = utc("2027-01-15", 15, 0);
    let recall = |right, told, cut, elapsed| Recall {
        right,
        cycle: &cycle,
        told,
        cut,
        elapsed,
        scheduled: q(1_000),
        penalties: true,
    };
    let (_, notice) = rights
        .recall(&recall(&child, told, Cut::DayTotal(q(1_400)), &elapsed))
        .unwrap();
    assert_eq!(notice.effective, cycle.flow_start());
    assert!(!notice.renominate && notice.penalties);
    let late = Instant::from_unix_seconds(told.unix_seconds() + 1);
    let cut = Cut::DayTotal(q(1_400));
    refuses(rights.recall(&recall(&child, late, cut, &elapsed)), 222);
    refuses(rights.recall(&recall(&root, told, cut, &elapsed)), 151);
    let below = Cut::DayTotal(q(1_901));
    refuses(rights.recall(&recall(&child, told, below, &elapsed)), 742);
    let other = Elapsed::opening(&line.day("2027-01-16"));
    refuses(rights.recall(&recall(&child, told, cut, &other)), 186);
    let stale = Elapsed::opening(&day);
    refuses(rights.recall(&recall(&child, told, cut, &stale)), 186);
    assert_eq!(rights.canonical().unwrap(), state);
    // A firm release reserves no recall.
    let mut offer = line.offer(&root, "firm", 1_000, "2027-01-10", "2027-01-20");
    offer.exemption = Some(Exemption::Short);
    offer.recall = None;
    let (rights, firm) = rights.release(&exempt(offer, "2027-01-10")).unwrap();
    refuses(rights.recall(&recall(&firm, told, cut, &elapsed)), 222);
}

#[test]
fn a_recall_of_capacity_passed_on_starts_with_its_present_holder() {
    let line = Line::new();
    let (rights, root) = line.root(5_000);
    let first = line.short(&root, "first", 2_400, "2027-01-10", "2027-01-20");
    let (rights, child) = rights.release(&first).unwrap();
    let mut offer = line.offer(&child, "second", 2_000, "2027-01-10", "2027-01-20");
    offer.releasing = id("replacement");
    offer.designated = Some(id("third"));
    offer.exemption = Some(Exemption::Short);
    let (rights, holder) = rights.rerelease(&exempt(offer, "2027-01-10")).unwrap();
    let day = line.day("2027-01-15");
    let cycle = line.cycle("2027-01-15", Cycle::Timely);
    let elapsed = Elapsed::opening(&day);
    let recall = |right, amount| Recall {
        right,
        cycle: &cycle,
        told: utc("2027-01-14", 12, 0),
        cut: Cut::DayTotal(q(amount)),
        elapsed: &elapsed,
        scheduled: q(0),
        penalties: false,
    };
    refuses(rights.recall(&recall(&child, 1_000)), 106);
    let (rights, notice) = rights.recall(&recall(&holder, 1_000)).unwrap();
    assert_eq!(notice.holder, id("third"));
    let (rights, _) = rights.recall(&recall(&child, 1_000)).unwrap();
    all(&rights, &holder, &day, q(1_000));
    all(&rights, &child, &day, q(400));
    all(&rights, &root, &day, q(3_600));
}

#[test]
fn contracting_never_delays_the_first_nomination() {
    let line = Line::new();
    let (rights, root) = line.root(5_000);
    let first = line.cycle("2027-06-02", Cycle::Intraday1);
    let mut offer = line.offer(&root, "same-day", 1_000, "2027-06-02", "2027-06-20");
    offer.term = Term::from_cycle(&first, &line.zones, d("2027-06-20")).unwrap();
    offer.exemption = Some(Exemption::Short);
    let release = Release::draft(offer, &filed(&line), d("2027-06-02"))
        .and_then(|r| r.designate(utc("2027-06-02", 14, 30)))
        .and_then(|r| r.notify(utc("2027-06-02", 14, 40)))
        .unwrap();
    // Told at 09:40 local: the contract is due at 10:40, after the 10:00
    // nomination deadline that the replacement shipper can still make.
    let cycles = line.cycles_on(&["2027-06-01", "2027-06-02", "2027-06-03"]);
    let nominate = release.first_nomination(&cycles).unwrap();
    assert_eq!(nominate, &first);
    let due = release.contract_due().unwrap().unwrap();
    assert_eq!(due, utc("2027-06-02", 15, 40));
    assert!(nominate.nominations() < due);
    let active = release.start(first.flow_start()).unwrap();
    assert_eq!(active.stage(), Stage::Active);
    let (rights, child) = rights.release(&release).unwrap();
    // Nineteen of the first day's 24 hours.
    all(&rights, &child, &line.day("2027-06-02"), f(1_000 * 19, 24));
    let late = active
        .contracted(utc("2027-06-02", 20, 0), contract("0043"))
        .unwrap();
    assert_eq!(late.stage(), Stage::Active);
}

// KA-CAP-01: releases, 284.8.

#[test]
fn b2_the_cap_applies_by_term_and_start_before_rates_are_compared() {
    let line = Line::new();
    let (_, root) = line.root(5_000);
    let draft = |until: &str, cents, notified: &str, filed: &[MaximumRate]| {
        let mut offer = line.offer(&root, "b2", 1_000, "2028-01-01", until);
        offer.rate = usd(cents);
        Release::draft(offer, filed, d(notified))
    };
    let filed = filed(&line);
    refuses(draft("2030-01-01", 51, "2027-12-01", &filed), 720);
    let capped = draft("2030-01-01", 50, "2027-12-01", &filed).unwrap();
    assert_eq!(capped.cap(), filed.first());
    // Exactly one year, starting within a year of the notice.
    let waived = draft("2029-01-01", 90, "2027-12-01", &filed).unwrap();
    assert_eq!(waived.cap(), None);
    draft("2029-01-01", 90, "2027-01-01", &filed).unwrap();
    refuses(draft("2029-01-02", 90, "2027-12-01", &filed), 720);
    // One year long, but starting a year and a day after the notice.
    refuses(draft("2029-01-01", 90, "2026-12-31", &filed), 720);
    // Without a filed maximum the capped release is undecidable. The waived
    // one never needed it.
    refuses(draft("2030-01-01", 10, "2027-12-01", &[]), 201);
    draft("2029-01-01", 90, "2027-12-01", &[]).unwrap();
}

fn managed(daily: i128, days: &[i64]) -> Exemption {
    Exemption::AssetManager(AssetManagement {
        agreement: fact("asset management"),
        daily_call: q(daily),
        days_covered: days.to_vec(),
    })
}

#[test]
fn b2_and_h3_consideration_is_outside_the_cap_only_for_a_proven_asset_manager() {
    let line = Line::new();
    let (_, root) = line.root(5_000);
    let draft = |until: &str, exemption| {
        let mut offer = line.offer(&root, "ama", 1_000, "2028-01-01", until);
        offer.rate = usd(50);
        offer.consideration = Some(usd(10));
        offer.exemption = Some(exemption);
        Release::draft(offer, &filed(&line), d("2027-12-01"))
    };
    let two_years = "2030-01-01";
    let proven = draft(two_years, managed(1_000, &[155, 155])).unwrap();
    assert_eq!(proven.branch(), Branch::Exempt);
    for short in [
        managed(999, &[155, 155]),
        managed(1_000, &[155, 154]),
        managed(1_000, &[155]),
        managed(1_000, &[155, 155, 0]),
    ] {
        refuses(draft(two_years, short), 720);
    }
    // A stub after the first year needs five twelfths: 181 days need 76.
    draft("2029-07-01", managed(1_000, &[155, 76])).unwrap();
    refuses(draft("2029-07-01", managed(1_000, &[155, 75])), 720);
}

#[test]
fn e_the_highest_bid_wins_and_a_matching_designated_shipper_must() {
    let line = Line::new();
    let (rights, root) = line.root(5_000);
    let offer = line.offer(&root, "bids", 1_000, "2028-01-01", "2029-01-01");
    let release = closed(offer.clone(), "2027-12-01");
    let at = utc("2027-12-01", 18, 0);
    let bids = [
        bid("replacement", 40, 1_000, 366),
        bid("high", 45, 1_000, 366),
        bid("low", 35, 1_000, 366),
        bid("under-reserve", 29, 1_000, 366),
    ];
    for loser in ["low", "replacement", "under-reserve", "nobody"] {
        refuses(release.award(at, &bids, &id(loser)), 721);
    }
    let won = release.award(at, &bids, &id("high")).unwrap();
    assert_eq!((won.stage(), won.rate()), (Stage::Awarded, Some(&usd(45))));
    assert_eq!(won.acquired(), Some(at));
    refuses(release.no_bids(at, &bids), 721);
    let none = release.no_bids(at, &bids[3..]).unwrap();
    refuses(rights.release(&none), 722);
    // Matching the highest bid is enough for the designated shipper.
    let mut tied = bids.clone();
    tied[0].rate = usd(45);
    refuses(release.award(at, &tied, &id("high")), 721);
    release.award(at, &tied, &id("replacement")).unwrap();
    // Bids for other terms need the tariff's own ranking rule.
    let mixed = [bid("short", 45, 1_000, 100), bid("long", 40, 1_000, 366)];
    refuses(release.award(at, &mixed, &id("long")), 201);
    let mut ranked = offer;
    ranked.award = AwardRule::TotalRevenue(clause("net-present-value"));
    let ranked = closed(ranked, "2027-12-01");
    ranked.award(at, &mixed, &id("long")).unwrap();
    refuses(ranked.award(at, &mixed, &id("short")), 721);
    // Where the cap applies, a bid above it wins nothing and beats nobody.
    let long = line.offer(&root, "capped", 1_000, "2028-01-01", "2030-01-01");
    let long = closed(long, "2027-12-01");
    let bids = [bid("over", 60, 1_000, 731), bid("at-cap", 50, 1_000, 731)];
    refuses(long.award(at, &bids, &id("over")), 720);
    long.award(at, &bids, &id("at-cap")).unwrap();
}

#[test]
fn c_and_d_a_biddable_release_needs_its_notice_and_posting() {
    let line = Line::new();
    let (_, root) = line.root(5_000);
    let offer = line.offer(&root, "posting", 1_000, "2028-01-01", "2029-01-01");
    let draft = Release::draft(offer, &filed(&line), d("2027-12-01")).unwrap();
    let at = |hour, minute| utc("2027-12-01", hour, minute);
    let bids = [bid("high", 45, 1_000, 366)];
    refuses(draft.award(at(14, 0), &bids, &id("high")), 722);
    refuses(draft.designate(at(14, 0)), 722);
    let noticed = draft.notice(at(14, 0)).unwrap();
    refuses(noticed.award(at(14, 0), &bids, &id("high")), 722);
    refuses(noticed.post(at(15, 0), at(15, 59)), 722);
    let posted = noticed.post(at(15, 0), at(16, 0)).unwrap();
    refuses(posted.award(at(15, 30), &bids, &id("high")), 722);
    refuses(posted.close(at(15, 59)), 722);
    refuses(posted.withdraw(at(14, 59)), 208);
    assert_eq!(
        posted.withdraw(at(15, 30)).unwrap().stage(),
        Stage::Withdrawn
    );
    let won = posted
        .close(at(16, 0))
        .and_then(|r| r.award(at(16, 5), &bids, &id("high")))
        .unwrap();
    refuses(won.withdraw(at(16, 6)), 222);
}

#[test]
fn f_the_releasing_shipper_stays_liable_until_a_permanent_release() {
    let line = Line::new();
    let (rights, root) = line.root(5_000);
    let release = line.short(&root, "liable", 2_000, "2028-01-01", "2028-01-31");
    let (rights, child) = rights.release(&release).unwrap();
    assert_eq!(rights.liable(&child).unwrap(), &root);
    // 2,500 of reservation less 900 of proceeds net of a 100 fee.
    let dollars = |n: i128| usd(n * 100);
    assert_eq!(
        release.owed(&dollars(2_500), &dollars(900), &dollars(100)),
        Ok(dollars(1_700))
    );
    let sold: Vec<_> = full()
        .path
        .iter()
        .map(|s| rights.sold(s).unwrap())
        .collect();
    refuses(rights.permanent(&child, &Consent::default()), 222);
    let mut consent = Consent {
        agreed: Some(fact("pipeline agrees")),
        creditworthy: None,
    };
    refuses(rights.permanent(&child, &consent), 222);
    consent.creditworthy = Some(fact("credit approved"));
    refuses(rights.permanent(&root, &consent), 151);
    let after = rights.permanent(&child, &consent).unwrap();
    assert_eq!(after.liable(&child).unwrap(), &child);
    assert_eq!(after.get(&child).unwrap().parent(), None);
    let day = line.day("2028-01-15");
    all(&after, &root, &day, q(3_000));
    all(&after, &child, &day, q(2_000));
    all(&after, &root, &line.day("2028-02-15"), q(5_000));
    for (s, before) in full().path.iter().zip(sold) {
        assert_eq!(after.sold(s).unwrap(), before, "roots still total the same");
    }
}

#[test]
fn f_a_permanent_release_lowers_every_ancestor() {
    let line = Line::new();
    let (rights, root) = line.root(5_000);
    let first = line.short(&root, "first", 2_000, "2028-01-01", "2028-01-31");
    let (rights, child) = rights.release(&first).unwrap();
    let mut offer = line.offer(&child, "second", 500, "2028-01-05", "2028-01-25");
    offer.releasing = id("replacement");
    offer.designated = Some(id("third"));
    offer.exemption = Some(Exemption::Short);
    let mut unmarked = offer.clone();
    let second = exempt(offer, "2028-01-05");
    refuses(rights.release(&second), 151);
    let (rights, grandchild) = rights.rerelease(&second).unwrap();
    assert_eq!(rights.liable(&grandchild).unwrap(), &root);
    // A recallable right cannot be passed on as if it were firm.
    unmarked.recall = None;
    unmarked.key = id("third");
    refuses(rights.rerelease(&exempt(unmarked, "2028-01-05")), 222);
    refuses(rights.rerelease(&first), 151);
    let consent = Consent {
        agreed: Some(fact("pipeline agrees")),
        creditworthy: Some(fact("credit approved")),
    };
    let after = rights.permanent(&grandchild, &consent).unwrap();
    let day = line.day("2028-01-15");
    for (right, exercisable) in [(&root, 3_000), (&child, 1_500), (&grandchild, 500)] {
        all(&after, right, &day, q(exercisable));
    }
    for s in &full().path {
        assert_eq!(after.sold(s).unwrap().at(day.span().start()), q(5_000));
        let held = after.get(&root).unwrap().entitlement()[s].at(day.span().start());
        assert_eq!(held, q(4_500));
    }
}

#[test]
fn h1_each_exemption_skips_bidding_and_still_owes_its_posting() {
    let line = Line::new();
    let (_, root) = line.root(5_000);
    let build = |until: &str, cents, exemption| {
        let mut offer = line.offer(&root, "h1", 1_000, "2028-01-03", until);
        offer.rate = usd(cents);
        offer.exemption = Some(exemption);
        offer
    };
    let retail = |who: &str| Exemption::RetailAccess {
        program: fact("state program"),
        participant: id(who),
    };
    let exemptions = [
        build("2029-01-03", 30, managed(1_000, &[155])),
        build("2029-01-03", 30, retail("replacement")),
        build("2029-01-04", 50, Exemption::LongAtMaximum),
        build("2028-02-03", 30, Exemption::Short),
    ];
    let cycles = line.cycles_on(&["2028-01-03", "2028-01-04"]);
    for offer in exemptions {
        let release = exempt(offer, "2028-01-03");
        let stages: Vec<Step> = release.trail().iter().map(|(s, _)| *s).collect();
        assert_eq!(stages, [Step::Designate, Step::Notify]);
        // Service starts at 09:00 local on January 3; the next deadline is 10:00.
        let due = utc("2028-01-03", 16, 0);
        assert_eq!(release.posting_due(&cycles), Some(due));
        let late = Instant::from_unix_seconds(due.unix_seconds() + 1);
        refuses(release.post_exempt(late, &cycles), 722);
        let posted = release.post_exempt(due, &cycles).unwrap();
        assert_eq!(posted.posted(), Some(due));
    }
    // One step outside each exemption, the release has to be posted for bids.
    for offer in [
        build("2029-01-03", 30, managed(1_000, &[154])),
        build("2029-01-03", 30, retail("someone-else")),
        build("2029-01-03", 50, Exemption::LongAtMaximum),
        build("2029-01-04", 49, Exemption::LongAtMaximum),
        build("2028-02-04", 30, Exemption::Short),
    ] {
        let release = Release::draft(offer, &filed(&line), d("2028-01-01")).unwrap();
        assert_eq!(release.branch(), Branch::Bidding);
        refuses(release.designate(utc("2028-01-01", 14, 0)), 722);
    }
}

#[test]
fn h2_a_short_release_cannot_roll_over_inside_28_days() {
    let line = Line::new();
    let (_, root) = line.root(5_000);
    let build = |from: &str, until: &str| {
        let mut offer = line.offer(&root, "h2", 1_000, from, until);
        offer.exemption = Some(Exemption::Short);
        offer.earlier = Some(Earlier {
            releasing: id("shipper"),
            replacement: id("replacement"),
            until: d("2028-02-01"),
            used_short_exemption: true,
        });
        offer
    };
    let draft = |offer| Release::draft(offer, &filed(&line), d("2028-01-20"));
    refuses(draft(build("2028-02-01", "2028-02-20")), 723);
    refuses(draft(build("2028-02-28", "2028-03-10")), 723);
    draft(build("2028-02-29", "2028-03-10")).unwrap();
    // The hiatus is about that exemption, not about the two shippers.
    let mut posted = build("2028-02-01", "2028-02-20");
    posted.exemption = None;
    assert_eq!(draft(posted).unwrap().branch(), Branch::Bidding);
    let mut managed_now = build("2028-02-01", "2028-02-20");
    managed_now.exemption = Some(managed(1_000, &[19]));
    assert_eq!(draft(managed_now).unwrap().branch(), Branch::Exempt);
    let mut other = build("2028-02-01", "2028-02-20");
    other.designated = Some(id("another"));
    draft(other).unwrap();
}

#[test]
fn a_release_key_makes_one_right() {
    let line = Line::new();
    let (rights, root) = line.root(5_000);
    let release = line.short(&root, "once", 1_000, "2028-01-01", "2028-01-31");
    let (once, child) = rights.release(&release).unwrap();
    let (again, same) = once.release(&release).unwrap();
    assert!(again == once && same == child);
    let other = line.short(&root, "once", 1_001, "2028-01-01", "2028-01-31");
    refuses(once.release(&other), 560);
}

#[test]
fn the_release_automaton_has_no_dead_or_ambiguous_stage() {
    let mut reached = BTreeSet::from([Stage::Draft]);
    while let Some((_, _, to)) = RELEASE_EDGES
        .iter()
        .find(|(from, _, to)| reached.contains(from) && !reached.contains(to))
    {
        reached.insert(*to);
    }
    let named: BTreeSet<Stage> = RELEASE_EDGES
        .iter()
        .flat_map(|(from, _, to)| [*from, *to])
        .collect();
    assert_eq!(reached, named, "every stage is reachable");
    let pairs: BTreeSet<_> = RELEASE_EDGES
        .iter()
        .map(|(from, by, _)| (from, by))
        .collect();
    assert_eq!(pairs.len(), RELEASE_EDGES.len(), "one target per step");
    for stage in named {
        let out: Vec<Step> = RELEASE_EDGES
            .iter()
            .filter(|(from, _, _)| *from == stage)
            .map(|(_, by, _)| *by)
            .collect();
        assert_eq!(out.is_empty(), stage.is_final(), "{stage:?}");
        // Withdrawal exists exactly until the capacity is acquired.
        let open = !stage.is_final() && !stage.is_acquired();
        assert_eq!(out.contains(&Step::Withdraw), open, "{stage:?}");
    }
}

// KA-CAP-01: the end of the contract, 284.221(d).

#[test]
fn d1_a_right_ends_with_its_term() {
    let line = Line::new();
    let (rights, root) = line.root(5_000);
    let end = rights.get(&root).unwrap().term().over().end();
    let early = Instant::from_unix_seconds(end.unix_seconds() - 1);
    refuses(rights.expire(&root, early), 208);
    let after = rights.expire(&root, end).unwrap();
    assert_eq!(after.get(&root).unwrap().ended(), Some(end));
    all(&after, &root, &line.day("2031-12-31"), q(5_000));
    for x in after.exercisable(&root).unwrap().values() {
        assert_eq!((x.at(early), x.at(end)), (q(5_000), q(0)));
    }
}

#[test]
fn d2i_a_rollover_follows_its_own_clause() {
    let line = Line::new();
    let (rights, root) = line.root(5_000);
    let mut c = Continuation {
        clause: clause("evergreen"),
        notice: d("2031-06-30"),
        notice_by: d("2031-06-30"),
        term: line.term(END, "2033-01-01"),
    };
    let (after, next) = rights.continue_contract(&root, &c).unwrap();
    let held = after.get(&next).unwrap();
    assert!(matches!(held.origin(), Origin::Continued { former, .. } if former == &root));
    all(&after, &next, &line.day("2032-06-01"), q(5_000));
    refuses(after.continue_contract(&root, &c), 108);
    c.notice = d("2031-07-01");
    refuses(rights.continue_contract(&root, &c), 222);
    c.notice = c.notice_by;
    c.clause = clause("first-refusal");
    refuses(rights.continue_contract(&root, &c), 222);
}

#[test]
fn d2ii_a_match_is_capped_at_the_maximum_rate() {
    let line = Line::new();
    let (rights, root) = line.root(5_000);
    let filed = filed(&line);
    let renewal = |until: &str, cents| Renewal {
        term: line.term(END, until),
        rate: usd(cents),
    };
    let mut m = Match {
        notice: d("2031-03-01"),
        offers: vec![renewal("2035-01-01", 70), renewal("2037-01-01", 40)],
        matching: renewal("2037-01-01", 50),
        agreement: agreement(),
        executed: Some(fact("renewed agreement")),
    };
    // The longest term offered, at the 70-cent bid capped at the 50 filed.
    let (after, next) = rights.rofr(&root, &m, &filed).unwrap();
    all(&after, &next, &line.day("2036-06-01"), q(5_000));
    assert_eq!(after.get(&next).unwrap().parent(), None);
    refuses(rights.deny_match(&root, &m, &filed), 724);
    m.matching = renewal("2037-01-01", 51);
    refuses(rights.rofr(&root, &m, &filed), 724);
    m.matching = renewal("2037-01-01", 49);
    refuses(rights.rofr(&root, &m, &filed), 721);
    assert_eq!(
        rights.deny_match(&root, &m, &filed),
        Ok(Error::NotHighestBid)
    );
    m.matching = renewal("2036-12-31", 50);
    refuses(rights.rofr(&root, &m, &filed), 721);
    // Below the maximum the highest offer is what has to be met.
    m.offers = vec![renewal("2034-01-01", 45)];
    m.matching = renewal("2034-01-01", 45);
    rights.rofr(&root, &m, &filed).unwrap();
    m.executed = None;
    refuses(rights.rofr(&root, &m, &filed), 222);
    // With no other offer the capacity is kept at the maximum rate.
    m.executed = Some(fact("renewed agreement"));
    m.offers.clear();
    refuses(rights.rofr(&root, &m, &filed), 721);
    m.matching = renewal("2033-01-01", 50);
    rights.rofr(&root, &m, &filed).unwrap();
    for outside in ["2030-12-31", "2031-07-01"] {
        m.notice = d(outside);
        refuses(rights.rofr(&root, &m, &filed), 725);
    }
}

#[test]
fn d2ii_eligibility_needs_the_term_the_rate_and_the_agreement() {
    let line = Line::new();
    let status = |until: &str, change: fn(&mut Agreement)| {
        let mut grant = line.grant("0042", 1_000);
        grant.term = line.term(START, until);
        grant.daily = vec![(grant.term.clone(), q(1_000))];
        change(&mut grant.agreement);
        let (rights, root) = Rights::new(line.system()).issue(grant).unwrap();
        let m = Match {
            notice: d("2031-03-01"),
            offers: Vec::new(),
            matching: Renewal {
                term: line.term(until, "2035-01-01"),
                rate: usd(50),
            },
            agreement: agreement(),
            executed: Some(fact("renewed agreement")),
        };
        let refused = rights.rofr(&root, &m, &filed(&line)).err().map(Error::code);
        (rights.first_refusal(&root).unwrap(), refused)
    };
    let seasonal: fn(&mut Agreement) = |a| a.service_all_year = Some(false);
    let discounted: fn(&mut Agreement) = |a| {
        a.rate = Some(Rate::Discounted {
            rate: clause("discount"),
            conditions: clause("conditions"),
        });
    };
    let same: fn(&mut Agreement) = |_| {};
    assert!(matches!(
        status("2028-01-01", same).0,
        FirstRefusal::Eligible { .. }
    ));
    for (until, change) in [
        ("2027-12-01", same),
        ("2027-12-31", same),
        ("2028-01-01", seasonal),
        (END, discounted),
    ] {
        assert!(status(until, change) == (FirstRefusal::Ineligible, Some(725)));
    }
    assert!(matches!(
        status("2028-01-02", seasonal).0,
        FirstRefusal::Eligible { .. }
    ));
    // A posted flag and a five-year term prove nothing without the agreement.
    let unseen: [fn(&mut Agreement); 3] = [
        |a| a.rate = None,
        |a| a.service_all_year = None,
        |a| a.rofr_clause = None,
    ];
    for hide in unseen {
        assert!(status(END, hide) == (FirstRefusal::Unknown, Some(201)));
    }
}

// Issue, segment and flex.

#[test]
fn issue_refuses_in_its_registered_order() {
    let line = Line::new();
    let empty = Rights::new(line.system());
    let new = |change: fn(&mut Grant)| {
        let mut grant = line.grant("0042", 1_000);
        change(&mut grant);
        empty.issue(grant)
    };
    let standing = |g: &mut Grant, change: fn(&mut Option<Certificate>)| {
        if let Standing::New { certificate, .. } = &mut g.standing {
            change(certificate);
        }
    };
    refuses(
        new(|g| {
            g.agreement.minimum_bill = Some(clause("minimum-bill"));
            g.unit = PostedUnit::Mcf;
        }),
        729,
    );
    refuses(new(|g| g.unit = PostedUnit::Mcf), 103);
    let mut uncertified = line.grant("0042", 1_000);
    standing(&mut uncertified, |c| *c = None);
    refuses(empty.issue(uncertified), 730);
    let mut elsewhere = line.grant("0042", 1_000);
    standing(&mut elsewhere, |c| {
        if let Some(c) = c {
            c.covers.remove(&SegmentId::parse("SEG-3").unwrap());
        }
    });
    refuses(empty.issue(elsewhere), 730);
    refuses(
        new(|g| {
            if let Standing::New {
                executed, envelope, ..
            } = &mut g.standing
            {
                *executed = None;
                *envelope = None;
            }
        }),
        222,
    );
    refuses(
        new(|g| {
            if let Standing::New { envelope, .. } = &mut g.standing {
                *envelope = None;
            }
        }),
        201,
    );
    refuses(new(|g| g.primary.path.reverse()), 103);
    refuses(empty.issue(line.grant("0042", 10_001)), 106);
    let (rights, _) = empty.issue(line.grant("0042", 6_000)).unwrap();
    refuses(rights.issue(line.grant("0043", 4_001)), 106);
    rights.issue(line.grant("0043", 4_000)).unwrap();
    let mut outside = line.grant("0042", 1_000);
    outside.secondary = BTreeSet::from([haul("C", "B", &[("2", Reverse)])]);
    refuses(empty.issue(outside), 203);
    // A filed right is recorded as filed, even beyond the design capacity.
    let mut recorded = line.grant("0044", 12_000);
    recorded.standing = Standing::Recorded(fact("549B row"));
    let (rights, filed) = empty.issue(recorded).unwrap();
    assert_eq!(rights.get(&filed).unwrap().envelope(), None);
    assert!(
        rights
            .available(&on("1", Forward))
            .unwrap()
            .is_negative_anywhere()
    );
}

#[test]
fn seasonal_quantities_never_overlap() {
    let line = Line::new();
    let mut grant = line.grant("0042", 0);
    grant.daily = vec![
        (line.term("2027-01-01", "2027-04-01"), q(3_000)),
        (line.term("2027-04-01", "2032-01-01"), q(1_000)),
    ];
    let empty = Rights::new(line.system());
    let (rights, root) = empty.issue(grant.clone()).unwrap();
    all(&rights, &root, &line.day("2027-03-31"), q(3_000));
    all(&rights, &root, &line.day("2027-04-01"), q(1_000));
    let release = line.short(&root, "winter", 2_000, "2027-03-20", "2027-04-02");
    refuses(rights.release(&release), 106);
    grant.daily[1].0 = line.term("2027-03-31", "2032-01-01");
    refuses(empty.issue(grant), 103);
}

#[test]
fn segmentation_splits_the_path_and_grants_nothing_new() {
    let line = Line::new();
    let (rights, root) = line.root(5_000);
    let term = line.term("2028-01-01", "2028-02-01");
    let (after, [near, far]) = rights.segment(&root, &point("B"), &term).unwrap();
    let day = line.day("2028-01-15");
    all(&after, &root, &day, q(0));
    all(&after, &near, &day, q(5_000));
    all(&after, &far, &day, q(5_000));
    all(&after, &root, &line.day("2028-02-01"), q(5_000));
    let paths: Vec<Directed> = [&near, &far]
        .iter()
        .flat_map(|r| after.get(r).unwrap().path().path.clone())
        .collect();
    assert!(paths == full().path);
    assert_eq!(after.liable(&far).unwrap(), &root);
    refuses(after.segment(&root, &point("B"), &term), 106);
    refuses(rights.segment(&root, &point("D"), &term), 103);
    // The tariff rules PT-C out, so refusing there is legitimate. At PT-B it
    // is not.
    refuses(rights.segment(&root, &point("C"), &term), 203);
    assert_eq!(
        rights.deny_segmentation(&root, &point("C")),
        Ok(clause("one-way-regulator"))
    );
    refuses(rights.deny_segmentation(&root, &point("B")), 726);
}

#[test]
fn flexible_points_take_their_class_from_the_path_and_stay_in_the_envelope() {
    let line = Line::new();
    let (rights, root) = line.root(5_000);
    let inside = haul("A", "B", &[("1", Forward)]);
    let (after, class) = rights.flex(&root, &inside, q(5_000)).unwrap();
    assert_eq!(class, Priority::SecondaryInPath);
    assert!(after.get(&root).unwrap().uses().contains_key(&inside));
    let back = haul("B", "A", &[("1", Reverse)]);
    let (_, class) = rights.flex(&root, &back, q(1)).unwrap();
    assert_eq!((class, class.code()), (Priority::SecondaryOutOfPath, "SOP"));
    assert_eq!(
        rights.get(&root).unwrap().uses().get(&full()),
        Some(&Priority::PrimaryFirm)
    );
    refuses(rights.flex(&root, &inside, q(5_001)), 106);
    refuses(
        rights.flex(&root, &haul("C", "B", &[("2", Reverse)]), q(1)),
        203,
    );
    refuses(
        rights.flex(&root, &haul("A", "C", &[("1", Forward)]), q(1)),
        103,
    );
}

#[test]
fn head_on_hauls_to_one_point_are_the_tariffs_question() {
    let line = Line::new();
    let term = line.term("2028-01-01", "2028-02-01");
    let back = haul("D", "B", &[("3", Reverse), ("2", Reverse)]);
    let far_flex = |overlap: Option<bool>| {
        let mut system = line.system();
        system.overlap = overlap.map(|allowed| Overlap {
            clause: clause("overlap"),
            allowed,
        });
        let (rights, root) = Rights::new(system)
            .issue(line.grant("0042", 3_000))
            .unwrap();
        let (rights, [near, far]) = rights.segment(&root, &point("B"), &term).unwrap();
        // Reaching past the split in the same direction is never allowed.
        let past = haul("A", "C", &[("1", Forward), ("2", Forward)]);
        refuses(rights.flex(&near, &past, q(1)), 106);
        rights.flex(&far, &back, q(0)).map(|(_, class)| class)
    };
    refuses(far_flex(None), 201);
    refuses(far_flex(Some(false)), 106);
    assert_eq!(far_flex(Some(true)), Ok(Priority::SecondaryOutOfPath));
}

const BRANCHES: [&str; 3] = ["W", "E", "BYPASS"];
fn branch(to: &str) -> Combination {
    haul("S", to, &[(to, Forward)])
}
/// Three branches of 100 leave S. One station passes 150 to W and E together;
/// the bypass avoids it.
fn behind_one_station(line: &Line) -> System {
    let mut system = line.system();
    system.segments = BRANCHES
        .map(|to| {
            let segment = Segment {
                from: point("S"),
                to: point(to),
                forward: Steps::flat(line.years(), q(100)),
                reverse: Steps::default(),
            };
            (SegmentId::parse(&format!("SEG-{to}")).unwrap(), segment)
        })
        .into();
    let envelope = system.envelopes.get_mut(&envelope_id()).unwrap();
    envelope.combinations = BRANCHES.map(branch).into();
    envelope.shared = vec![SharedLimit {
        across: BTreeSet::from([on("W", Forward), on("E", Forward)]),
        most: q(150),
    }];
    system
}
fn branch_grant(line: &Line, path: &Combination, daily: i128) -> Grant {
    let mut g = line.grant("0042", daily);
    g.primary = path.clone();
    if let Standing::New {
        certificate: Some(c),
        ..
    } = &mut g.standing
    {
        c.covers = BRANCHES
            .map(|s| SegmentId::parse(&format!("SEG-{s}")).unwrap())
            .into();
    }
    g
}

#[test]
fn a_shared_station_limit_refuses_what_each_segment_passes() {
    let line = Line::new();
    let system = behind_one_station(&line);
    let (west, east) = (branch("W"), branch("E"));
    let grant = |path: &Combination, daily| branch_grant(&line, path, daily);
    let (one, _) = Rights::new(system).issue(grant(&west, 100)).unwrap();
    refuses(one.issue(grant(&east, 100)), 203);
    let over = line.term(START, END).over();
    assert!(one.deny(&east, over, q(100)) == Ok(Denial::NotQualified));
    refuses(one.deny(&east, over, q(50)), 727);
    one.issue(grant(&east, 50)).unwrap();
}

#[test]
fn a_secondary_route_counts_against_a_shared_station_limit() {
    let line = Line::new();
    let (west, east, bypass) = (branch("W"), branch("E"), branch("BYPASS"));
    let grant = |path: &Combination, daily| branch_grant(&line, path, daily);
    let (one, _) = Rights::new(behind_one_station(&line))
        .issue(grant(&east, 100))
        .unwrap();

    // Naming the route in the contract, or adding it later, authorizes the
    // whole 100 through a station that has 50 left.
    let mut named = grant(&bypass, 100);
    named.secondary = BTreeSet::from([west.clone()]);
    refuses(one.issue(named), 203);
    let (taken, right) = one.issue(grant(&bypass, 100)).unwrap();
    refuses(taken.flex(&right, &west, q(1)), 203);

    // 50 fits, and then the station is spoken for.
    let over = line.term(START, END).over();
    let (two, right) = one.issue(grant(&bypass, 50)).unwrap();
    refuses(two.deny(&west, over, q(50)), 727);
    let (three, class) = two.flex(&right, &west, q(50)).unwrap();
    assert_eq!(class, Priority::SecondaryOutOfPath);
    assert!(three.deny(&west, over, q(1)) == Ok(Denial::NotQualified));
    refuses(three.issue(grant(&west, 1)), 203);

    // Passing half of it on neither adds to the load nor frees the station.
    let half = line.short(&right, "half", 25, "2028-01-01", "2028-01-31");
    let (four, _) = three.release(&half).unwrap();
    four.flex(&right, &west, q(1)).unwrap();
    refuses(four.issue(grant(&west, 1)), 203);
}

#[test]
fn segments_in_series_use_a_shared_limit_once() {
    let line = Line::new();
    let mut system = line.system();
    let envelope = system.envelopes.get_mut(&envelope_id()).unwrap();
    envelope.shared = vec![SharedLimit {
        across: BTreeSet::from([on("1", Forward), on("2", Forward)]),
        most: q(5_000),
    }];
    let (rights, root) = Rights::new(system)
        .issue(line.grant("0042", 5_000))
        .unwrap();
    let term = line.term("2028-01-01", "2028-02-01");
    let (parts, [_, far]) = rights.segment(&root, &point("B"), &term).unwrap();
    let last = haul("C", "D", &[("3", Forward)]);
    let (_, class) = parts.flex(&far, &last, q(5_000)).unwrap();
    assert_eq!(class, Priority::SecondaryInPath);
    refuses(rights.issue(line.grant("0043", 1)), 203);
}

#[test]
fn available_capacity_is_posted_and_sold() {
    let line = Line::new();
    let (rights, _) = line.root(6_000);
    let over = line.term("2028-01-01", "2028-02-01").over();
    refuses(rights.post(&on("2", Forward), over, q(3_999)), 727);
    rights.post(&on("2", Forward), over, q(4_000)).unwrap();
    refuses(rights.deny(&full(), over, q(4_000)), 727);
    let sold = rights.deny(&full(), over, q(4_001)).unwrap();
    assert!(
        sold == Denial::Sold {
            on: on("1", Forward),
            available: q(4_000)
        }
    );
    let unqualified = haul("C", "B", &[("2", Reverse)]);
    assert!(rights.deny(&unqualified, over, q(1)) == Ok(Denial::NotQualified));
}

#[test]
fn an_unknown_right_is_an_orphan() {
    let line = Line::new();
    let (rights, _) = line.root(5_000);
    let stranger = RuntimeId::parse(&format!("cr_{}", hash(b"stranger"))).unwrap();
    refuses(rights.get(&stranger).map(|_| ()), 151);
    refuses(rights.exercisable(&stranger), 151);
    let release = line.short(&stranger, "orphan", 1, "2028-01-01", "2028-01-31");
    refuses(rights.release(&release), 151);
}

// Properties over random release trees.

struct Random(u64);
impl Random {
    fn below(&mut self, n: u64) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0 % n
    }
    fn pick<T: Clone>(&mut self, from: &[T]) -> T {
        from[usize::try_from(self.below(from.len() as u64)).unwrap()].clone()
    }
}

/// The root under a right, and the exercisable quantities below each root.
fn telescopes(rights: &Rights, at: Instant) {
    let mut below: BTreeMap<RuntimeId, BTreeMap<Directed, Q>> = BTreeMap::new();
    for (id, _) in rights.iter() {
        let sums = below.entry(rights.liable(id).unwrap().clone()).or_default();
        for (s, x) in rights.exercisable(id).unwrap() {
            let x = x.at(at);
            assert!(cmp_rational(x, Q::ZERO).is_ge());
            let sum = sums.entry(s).or_insert(Q::ZERO);
            *sum = sum.checked_add(x).unwrap();
        }
    }
    for (root, sums) in below {
        for (s, held) in rights.get(&root).unwrap().entitlement() {
            assert!(sums.get(s) == Some(&held.at(at)));
        }
    }
}

#[test]
fn random_trees_conserve_rights_and_never_rewrite_the_past() {
    let line = Line::new();
    let mut done = [0_u32; 5];
    let mut refused = 0_u32;
    for seed in 1..=24_u64 {
        let mut r = Random(0x9e37_79b9_7f4a_7c15_u64.wrapping_mul(seed));
        let (mut rights, _) = line.root(5_000);
        for op in 0..14 {
            let ids: Vec<RuntimeId> = rights.iter().map(|(id, _)| id.clone()).collect();
            let right = r.pick(&ids);
            let start = d("2028-01-02")
                .checked_add_days(i64::try_from(r.below(12)).unwrap())
                .unwrap();
            let from = start.to_string();
            let days = i64::try_from(1 + r.below(16)).unwrap();
            let until = start.checked_add_days(days).unwrap().to_string();
            let before = rights.canonical().unwrap();
            let kind = usize::try_from(r.below(5)).unwrap();
            let mut elapsed_until = None;
            let result = match kind {
                0 | 1 => {
                    let key = format!("s{seed}-{op}");
                    let daily = i128::from(1 + r.below(3_000));
                    let mut offer = line.offer(&right, &key, daily, &from, &until);
                    offer.releasing = rights.get(&right).unwrap().holder().clone();
                    offer.designated = Some(id(&format!("party-{key}")));
                    offer.exemption = Some(Exemption::Short);
                    let release = exempt(offer, &from);
                    if kind == 0 {
                        rights.release(&release).map(|(next, _)| next)
                    } else {
                        rights.rerelease(&release).map(|(next, _)| next)
                    }
                }
                2 => {
                    let cycle = line.cycle(&from, r.pick(&Cycle::ALL));
                    let day = line.day(&from);
                    let held = rights.on(&right, &day).unwrap();
                    let scheduled = held
                        .values()
                        .flatten()
                        .copied()
                        .reduce(|a, b| if cmp_rational(a, b).is_le() { a } else { b });
                    let scheduled = scheduled.unwrap_or(Q::ZERO);
                    let elapsed = if cycle.flow_start() == day.span().start() {
                        Elapsed::opening(&day)
                    } else {
                        Elapsed::opening(&day)
                            .flow(scheduled, cycle.flow_start())
                            .unwrap()
                    };
                    let amount = q(i128::from(1 + r.below(1_500)));
                    elapsed_until = Some(cycle.flow_start());
                    rights
                        .recall(&Recall {
                            right: &right,
                            cycle: &cycle,
                            told: utc("2027-12-01", 0, 0),
                            cut: if r.below(2) == 0 {
                                Cut::Rate(amount)
                            } else {
                                Cut::DayTotal(amount)
                            },
                            elapsed: &elapsed,
                            scheduled,
                            penalties: false,
                        })
                        .map(|(next, _)| next)
                }
                3 => rights.permanent(
                    &right,
                    &Consent {
                        agreed: Some(fact("agreed")),
                        creditworthy: Some(fact("credit")),
                    },
                ),
                _ => rights
                    .segment(&right, &point("B"), &line.term(&from, &until))
                    .map(|(next, _)| next),
            };
            let Ok(next) = result else {
                refused += 1;
                assert_eq!(rights.canonical().unwrap(), before);
                continue;
            };
            done[kind] += 1;
            next.verify().unwrap();
            for day in 0..20 {
                telescopes(
                    &next,
                    utc("2028-01-02", 0, 0)
                        .checked_add_seconds(day * 86_400 + 1)
                        .unwrap(),
                );
            }
            if let Some(t) = elapsed_until {
                for (id, _) in rights.iter() {
                    let (old, new) = (
                        rights.exercisable(id).unwrap(),
                        next.exercisable(id).unwrap(),
                    );
                    let past = TimeInterval::new(utc(START, 0, 0), t).unwrap();
                    assert!(
                        old.iter()
                            .all(|(s, x)| x.within(past) == new[s].within(past))
                    );
                }
            }
            rights = next;
        }
    }
    // The generator has to reach every operation, and some refusals.
    assert!(done.iter().all(|n| *n > 0), "{done:?}");
    assert!(refused > 0);
}

#[test]
fn identical_inputs_give_identical_bytes() {
    let line = Line::new();
    let build = || {
        let (rights, root) = line.root(5_000);
        let release = line.short(&root, "same", 1_250, "2028-01-01", "2028-01-31");
        rights.release(&release).unwrap().0.canonical().unwrap()
    };
    assert_eq!(build(), build());
}
