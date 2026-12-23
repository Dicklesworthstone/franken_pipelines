//! Synthetic M1 corridor. The reference model shares the posted terms and
//! clock with the production algebra, but no holding, Steps or tree logic.
use fpline_claim::{LegalFactId, ScopeId};
use fpline_core::{CalendarId, ClauseId, ContractId, PointId, RuntimeId, hash::hash, ids::SegmentId};
use fpline_firm::algebra::*;
use fpline_firm::{Agreement, Directed, Direction, JurisdictionalBasis, Notice, PostedUnit, Rate};
use fpline_tariff::SourceIdentity;
use fpline_time::{
    CalendarEvidence, CivilDate, Cycle, CycleRegistry, CycleSchedule, GasDay, GasDayCalendar,
    Instant, LocalTime, TimeInterval, ZoneDatabase, chicago::resolve_chicago_gas_day,
};
use fpline_units::TimeBasis;
use std::collections::{BTreeMap, BTreeSet};

pub(super) type Slot = u8;
pub(super) const LIMIT: i64 = 10_000;
pub(super) const DATES: [&str; 3] = ["2027-01-15", "2027-03-13", "2027-11-06"];

pub(super) fn q(n: i64) -> Q { Q::from_integer(i128::from(n)) }
pub(super) fn date(s: &str) -> CivilDate { s.parse().unwrap() }
pub(super) fn name(s: &str) -> ScopeId { ScopeId::parse(s).unwrap() }
pub(super) fn clause(s: &str) -> ClauseId { ClauseId::parse(&format!("CLAUSE-{s}")).unwrap() }
pub(super) fn fact(s: &str) -> LegalFactId {
    LegalFactId::parse(&format!("lf_{}", hash(s.as_bytes()))).unwrap()
}
pub(super) fn point(s: &str) -> PointId { PointId::parse(&format!("PT-{s}")).unwrap() }
pub(super) fn seg(s: &str) -> SegmentId { SegmentId::parse(&format!("SEG-{s}")).unwrap() }
pub(super) fn leg(s: &str, direction: Direction) -> Directed {
    Directed { segment: seg(s), direction }
}
pub(super) fn haul(start: &str, end: &str, path: Vec<Directed>) -> Combination {
    Combination { receipt: point(start), delivery: point(end), path }
}
pub(super) fn envelope() -> RuntimeId { RuntimeId::parse("dve_0000000000000140").unwrap() }
pub(super) fn holder(slot: Slot) -> ScopeId { name(&format!("company-{slot}")) }
pub(super) fn cents(n: i64) -> Charge {
    Charge { usd: Q::new(i128::from(n), 100).unwrap(), per: name("dth-day-reserved") }
}
pub(super) fn at(d: CivilDate, hour: u8) -> Instant { Instant::from_utc(d, hour, 0, 0).unwrap() }

#[derive(Clone, Copy, Eq, PartialEq, Debug, Ord, PartialOrd)]
pub(super) enum Route { Ac, Ab, Bc, Cb, Ba }

impl Route {
    pub(super) fn path(self) -> Combination {
        use Direction::{Forward, Reverse};
        match self {
            Self::Ac => haul("A", "C", vec![leg("AB", Forward), leg("BC", Forward)]),
            Self::Ab => haul("A", "B", vec![leg("AB", Forward)]),
            Self::Bc => haul("B", "C", vec![leg("BC", Forward)]),
            Self::Cb => haul("C", "B", vec![leg("BC", Reverse)]),
            Self::Ba => haul("B", "A", vec![leg("AB", Reverse)]),
        }
    }
}

pub struct Corridor {
    pub(super) zones: ZoneDatabase,
    pub(super) calendar: GasDayCalendar,
    pub(super) days: [GasDay; 3],
    pub(super) cycle: CycleSchedule,
    pub(super) contract: Term,
    pub(super) short: Term,
    pub(super) renewal: Term,
    pub(super) foreign: Term,
    pub(super) years: TimeInterval,
    pub(super) rates: Vec<MaximumRate>,
}

impl Corridor {
    pub fn new(index: usize) -> Self {
        let center = date(DATES[index]);
        let (zones, day) = resolve_chicago_gas_day(center).unwrap();
        let calendar = day.calendar().clone();
        let cycle = CycleRegistry::naesb_reference(&calendar).unwrap()
            .schedule(&day, Cycle::Intraday1, &zones).unwrap();
        let offset = |n| center.checked_add_days(n).unwrap();
        let days = [-1, 0, 1].map(|n| calendar.day(offset(n), &zones).unwrap());
        assert_eq!(day.duration_seconds(), [24, 23, 25][index] * 3600);
        let foreign = GasDayCalendar::new(
            CalendarId::parse("CAL-OTHER").unwrap(), "America/Chicago",
            LocalTime::new(7,0,0).unwrap(), zones.snapshot(),
            CalendarEvidence::synthetic("alternate boundary", hash(b"07:00")).unwrap(),
        ).unwrap();
        let span = |cal: &GasDayCalendar, a, b| Term::gas_days(cal, &zones, a, b).unwrap();
        let years = span(&calendar, date("2026-01-01"), date("2040-01-01")).over();
        let main = |cal: &GasDayCalendar| span(cal, date("2027-01-01"), date("2032-01-01"));
        Self {
            contract: main(&calendar),
            foreign: main(&foreign),
            short: span(&calendar, offset(-1), offset(2)),
            renewal: span(&calendar, date("2032-01-01"), date("2033-01-01")),
            years, days, cycle, zones, calendar,
            rates: vec![MaximumRate {
                charge: cents(50), schedule: name("FT-1"), clause: clause("maximum"),
                source: SourceIdentity::new("synthetic tariff", hash(b"FT-1 max 50")).unwrap(),
                effective: years,
            }],
        }
    }

    pub(super) fn term(&self, a: &str, b: &str) -> Term {
        Term::gas_days(&self.calendar, &self.zones, date(a), date(b)).unwrap()
    }

    pub(super) fn pipe(&self, a: &str, b: &str, capacity: i64) -> Segment {
        Segment {
            from: point(a), to: point(b),
            forward: Steps::flat(self.years, q(capacity)), reverse: Steps::flat(self.years, q(capacity)),
        }
    }

    pub(super) fn system(&self, overlap: bool) -> System {
        use Route::{Ab, Ac, Bc, Cb};
        System {
            unit: PostedUnit::Dth, basis: TimeBasis::ContractDay(clause("gas-day")),
            calendar: self.calendar.clone(),
            segments: BTreeMap::from([
                (seg("AB"), self.pipe("A","B", LIMIT)), (seg("BC"), self.pipe("B","C", LIMIT)),
            ]),
            envelopes: BTreeMap::from([(envelope(), Envelope {
                effective: self.years, conditions: name("synthetic-design"),
                combinations: [Ac, Ab, Bc, Cb].map(Route::path).into(),
                shared: Vec::new(),
            })]),
            inseparable: BTreeMap::new(),
            overlap: Some(Overlap { clause: clause("overlap"), allowed: overlap }),
        }
    }

    pub(super) fn grant(&self, slot: Slot, daily: i64, route: Combination) -> Grant {
        Grant {
            contract: ContractId::parse(&format!("CTR-CAP-{slot}")).unwrap(),
            schedule: name("FT-1"), holder: holder(slot), jurisdiction: JurisdictionalBasis::Part284,
            agreement: Agreement {
                rate: Some(Rate::Maximum { component: clause("maximum") }),
                service_all_year: Some(true), rofr_clause: Some(clause("match")),
                window: Some(Notice { opens: date("2031-01-01"), closes_exclusive: date("2031-07-01") }),
                rollover: None, minimum_bill: None, minimum_take: None, path: route.path.clone(),
            },
            unit: PostedUnit::Dth, basis: TimeBasis::ContractDay(clause("gas-day")),
            term: self.contract.clone(), daily: vec![(self.contract.clone(), q(daily))],
            primary: route, secondary: BTreeSet::new(),
            profile: Profile::Uniform(Citation::Assumption(name("uniform"))),
            standing: Standing::New {
                executed: Some(fact("signed")),
                certificate: Some(Certificate {
                    order: fact("certificate"), in_force: self.years,
                    covers: [seg("AB"), seg("BC")].into(),
                }),
                envelope: Some(envelope()),
            },
        }
    }

    pub(super) fn offer(&self, right: &RuntimeId, from: Slot, to: Slot, daily: i64) -> Offer {
        Offer {
            key: name(&format!("offer-{from}-{to}")), right: right.clone(),
            contract: ContractId::parse(&format!("CTR-CAP-{to}")).unwrap(),
            releasing: holder(from), designated: Some(holder(to)), schedule: name("FT-1"),
            daily: q(daily), term: self.short.clone(),
            recall: Some(RecallTerms { clause: clause("recall"), cycles: Cycle::ALL.into(), notice_seconds: 3600 }),
            rate: cents(30), consideration: None, exemption: None, earlier: None,
            award: AwardRule::HighestRate(clause("highest-rate")), posting_seconds: 3600,
        }
    }

    pub(super) fn acquire(&self, mut offer: Offer) -> Result<Release, fpline_firm::Error> {
        offer.exemption = Some(Exemption::Short);
        let told = offer.term.from().checked_add_days(-2).unwrap();
        Release::draft(offer, &self.rates, told)?.designate(at(told,14))?.notify(at(told,15))
    }
}
