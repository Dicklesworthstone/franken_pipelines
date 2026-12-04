//! Calendar arithmetic examples are stipulated BD-016 cases. All source
//! references below are synthetic inputs, not verified regulatory calendars.
use fpline_core::hash;
use fpline_time::business::*;
use fpline_time::{CivilDate, Instant, Month, ZoneDatabase};

fn d(year: i32, month: u8, day: u8) -> CivilDate {
    CivilDate::new(year, month, day).unwrap()
}
fn scope(rule: &str) -> CalendarScope {
    CalendarScope::new("US", "FERC", rule).unwrap()
}
fn req() -> CalendarRequest {
    CalendarRequest::new(
        "CAL-FERC-FIXTURE".parse().unwrap(),
        scope("filing-fixture"),
        "America/Chicago",
    )
    .unwrap()
}
fn source(label: &str) -> CalendarSource {
    CalendarSource::new(format!("fixture:{label}"), hash::hash(label.as_bytes())).unwrap()
}
fn range() -> DateRange {
    DateRange::new(d(2026, 1, 1), d(2031, 1, 1)).unwrap()
}
fn spec() -> BusinessCalendarSpec {
    BusinessCalendarSpec {
        request: req(),
        epoch: 1,
        effective: range(),
        weekend: vec![6, 7],
        holidays: vec![d(2027, 5, 31)],
        observance: HolidayObservance::ListedDates,
        roll: RollConvention::Following,
        sources: vec![source("explicit-memorial-day-fixture")],
    }
}
fn book() -> BusinessCalendarRegistry {
    BusinessCalendarRegistry::new(vec![BusinessDayCalendar::new(spec()).unwrap()]).unwrap()
}
fn filing(form: FilingForm) -> FilingCalendar {
    FilingCalendar::new(
        form,
        "spec:BD-016-stipulated-edition",
        range(),
        req(),
        vec![source("filing-rule-fixture")],
    )
    .unwrap()
}
fn unavailable(error: CalendarError, cause: CalendarUnavailableCause) {
    let CalendarError::Unavailable(value) = error else {
        panic!("expected typed unavailable, got {error:?}")
    };
    assert_eq!(value.reason(), "missing_business_day_calendar");
    assert_eq!(value.cause(), cause);
}

#[test]
fn annual_and_quarterly_filing_examples_preserve_nominal_dates() {
    let calendars = book();
    for form in [FilingForm::Form2, FilingForm::Form6] {
        let result = filing(form)
            .deadline(FilingPeriod::Year(2026), &calendars)
            .unwrap();
        assert_eq!(result.adjusted().nominal(), d(2027, 4, 18));
        assert_eq!(result.adjusted().date(), d(2027, 4, 19));
        assert_eq!(result.rule().form(), form);
        assert_eq!(
            result.rule().sources()[0].reference(),
            "fixture:filing-rule-fixture"
        );
        assert_eq!(
            filing(form)
                .deadline(FilingPeriod::Year(2027), &calendars)
                .unwrap()
                .adjusted()
                .date(),
            d(2028, 4, 18)
        );
    }
    let major = filing(FilingForm::Form3QMajor)
        .deadline(
            FilingPeriod::Quarter(Quarter::new(2027, 1).unwrap()),
            &calendars,
        )
        .unwrap();
    assert_eq!(major.adjusted().nominal(), d(2027, 5, 30));
    assert_eq!(major.adjusted().date(), d(2027, 6, 1));
    assert_eq!(
        major.adjusted().calendars()[0].request().scope(),
        &scope("filing-fixture")
    );
    let nonmajor = filing(FilingForm::Form3QNonmajor)
        .deadline(
            FilingPeriod::Quarter(Quarter::new(2027, 1).unwrap()),
            &calendars,
        )
        .unwrap();
    assert_eq!(nonmajor.adjusted().date(), d(2027, 6, 9));
    let six_q = filing(FilingForm::Form6Q)
        .deadline(
            FilingPeriod::Quarter(Quarter::new(2026, 3).unwrap()),
            &calendars,
        )
        .unwrap();
    assert_eq!(six_q.adjusted().date(), d(2026, 12, 9));
    assert!(
        filing(FilingForm::Form2)
            .deadline(
                FilingPeriod::Quarter(Quarter::new(2027, 1).unwrap()),
                &calendars
            )
            .is_err()
    );
    assert!(
        filing(FilingForm::Form6Q)
            .deadline(FilingPeriod::Year(2027), &calendars)
            .is_err()
    );
    assert!(Quarter::new(2027, 0).is_err());
    assert!(Quarter::new(2027, 5).is_err());
}

#[test]
fn no_jurisdiction_or_rule_or_zone_substitution() {
    let calendars = book();
    let other_jurisdiction = CalendarRequest::new(
        req().id().clone(),
        CalendarScope::new("CA", "FERC", "filing-fixture").unwrap(),
        "America/Chicago",
    )
    .unwrap();
    unavailable(
        calendars
            .roll(&other_jurisdiction, d(2027, 4, 18))
            .unwrap_err(),
        CalendarUnavailableCause::WrongScope,
    );
    let other_rule =
        CalendarRequest::new(req().id().clone(), scope("OB-NONOTICE"), "America/Chicago").unwrap();
    unavailable(
        calendars.roll(&other_rule, d(2027, 4, 18)).unwrap_err(),
        CalendarUnavailableCause::WrongScope,
    );
    let other_zone =
        CalendarRequest::new(req().id().clone(), scope("filing-fixture"), "UTC").unwrap();
    unavailable(
        calendars.roll(&other_zone, d(2027, 4, 18)).unwrap_err(),
        CalendarUnavailableCause::WrongZone,
    );
    let missing = CalendarRequest::new(
        "CAL-MISSING".parse().unwrap(),
        scope("filing-fixture"),
        "America/Chicago",
    )
    .unwrap();
    unavailable(
        calendars.roll(&missing, d(2027, 4, 18)).unwrap_err(),
        CalendarUnavailableCause::Missing,
    );
    unavailable(
        calendars.roll(&req(), d(2031, 1, 1)).unwrap_err(),
        CalendarUnavailableCause::OutsideEffectiveInterval,
    );
    unavailable(
        BusinessCalendarRegistry::new(vec![])
            .unwrap()
            .roll(&req(), d(2027, 4, 18))
            .unwrap_err(),
        CalendarUnavailableCause::Missing,
    );
}

#[test]
fn source_versions_are_retained_across_roll_and_coverage_gaps_refuse() {
    let mut first = spec();
    first.effective = DateRange::new(d(2027, 5, 1), d(2027, 6, 1)).unwrap();
    let mut second = spec();
    second.epoch = 2;
    second.effective = DateRange::new(d(2027, 6, 1), d(2027, 7, 1)).unwrap();
    second.sources = vec![source("next-edition")];
    let first = BusinessDayCalendar::new(first).unwrap();
    let second = BusinessDayCalendar::new(second).unwrap();
    let registry = BusinessCalendarRegistry::new(vec![second.clone(), first.clone()]).unwrap();
    let result = registry.roll(&req(), d(2027, 5, 30)).unwrap();
    assert_eq!(result.date(), d(2027, 6, 1));
    assert_eq!(
        result
            .calendars()
            .iter()
            .map(|row| row.epoch())
            .collect::<Vec<_>>(),
        vec![1, 2]
    );
    assert_eq!(result.calendars()[0].digest(), first.digest());
    assert_eq!(result.calendars()[1].digest(), second.digest());
    let missing_next = BusinessCalendarRegistry::new(vec![first.clone()]).unwrap();
    unavailable(
        missing_next.roll(&req(), d(2027, 5, 30)).unwrap_err(),
        CalendarUnavailableCause::OutsideEffectiveInterval,
    );
    assert!(BusinessCalendarRegistry::new(vec![first.clone(), first]).is_err());
    let mut overlapping = spec();
    overlapping.epoch = 3;
    assert!(
        BusinessCalendarRegistry::new(vec![second, BusinessDayCalendar::new(overlapping).unwrap()])
            .is_err()
    );
}

#[test]
fn conflicting_roll_conventions_do_not_silently_change_an_edition_crossing() {
    let mut first = spec();
    first.effective = DateRange::new(d(2027, 5, 1), d(2027, 6, 1)).unwrap();
    let mut second = spec();
    second.epoch = 2;
    second.effective = DateRange::new(d(2027, 6, 1), d(2027, 7, 1)).unwrap();
    second.roll = RollConvention::Preceding;
    let registry = BusinessCalendarRegistry::new(vec![
        BusinessDayCalendar::new(first).unwrap(),
        BusinessDayCalendar::new(second).unwrap(),
    ])
    .unwrap();
    unavailable(
        registry.roll(&req(), d(2027, 5, 30)).unwrap_err(),
        CalendarUnavailableCause::ChangedRollConvention,
    );
}

#[test]
fn observed_holidays_are_data_and_can_cross_the_civil_year() {
    let mut row = spec();
    row.holidays = vec![d(2027, 7, 4), d(2028, 1, 1)];
    row.observance = HolidayObservance::NearestWeekday;
    let registry =
        BusinessCalendarRegistry::new(vec![BusinessDayCalendar::new(row).unwrap()]).unwrap();
    assert_eq!(
        registry.roll(&req(), d(2027, 7, 4)).unwrap().date(),
        d(2027, 7, 6)
    );
    assert_eq!(
        registry.roll(&req(), d(2027, 12, 31)).unwrap().date(),
        d(2028, 1, 3)
    );
    assert_eq!(
        registry
            .preceding_business_day(&req(), d(2027, 12, 31))
            .unwrap()
            .date(),
        d(2027, 12, 30)
    );
    let mut listed = spec();
    listed.holidays.clear();
    let listed =
        BusinessCalendarRegistry::new(vec![BusinessDayCalendar::new(listed).unwrap()]).unwrap();
    assert_eq!(
        listed.roll(&req(), d(2027, 5, 30)).unwrap().date(),
        d(2027, 5, 31),
        "no ambient holiday assumption"
    );
    let mut monday = spec();
    monday.holidays = vec![d(2027, 6, 19)];
    monday.observance = HolidayObservance::FollowingMonday;
    let monday =
        BusinessCalendarRegistry::new(vec![BusinessDayCalendar::new(monday).unwrap()]).unwrap();
    assert_eq!(
        monday.roll(&req(), d(2027, 6, 19)).unwrap().date(),
        d(2027, 6, 22)
    );
}

#[test]
fn business_day_addition_is_exclusive_and_reversible_over_open_dates() {
    let registry = book();
    assert_eq!(
        registry
            .add_business_days(&req(), d(2027, 5, 28), 1)
            .unwrap()
            .date(),
        d(2027, 6, 1)
    );
    assert_eq!(
        registry
            .add_business_days(&req(), d(2027, 6, 1), -1)
            .unwrap()
            .date(),
        d(2027, 5, 28)
    );
    assert_eq!(
        registry
            .add_business_days(&req(), d(2027, 5, 30), 0)
            .unwrap()
            .date(),
        d(2027, 5, 30)
    );
    assert_eq!(
        registry
            .add_business_days(&req(), d(2027, 5, 31), 10)
            .unwrap()
            .date(),
        d(2027, 6, 14)
    );
    for day in 0..365 {
        let start = d(2027, 1, 1).checked_add_days(day).unwrap();
        let rolled = registry.next_business_day(&req(), start).unwrap();
        assert!(registry.is_business_day(&req(), rolled.date()).unwrap());
        if rolled.date() > start {
            assert!(
                !registry
                    .is_business_day(&req(), rolled.date().checked_add_days(-1).unwrap())
                    .unwrap()
            );
        }
        let shifted = registry
            .add_business_days(&req(), rolled.date(), 10)
            .unwrap();
        assert_eq!(
            registry
                .add_business_days(&req(), shifted.date(), -10)
                .unwrap()
                .date(),
            rolled.date()
        );
    }
}

#[test]
fn invalid_rows_are_rejected_and_digest_covers_the_rules() {
    let baseline = BusinessDayCalendar::new(spec()).unwrap();
    let mut row = spec();
    row.weekend.reverse();
    row.sources.reverse();
    row.holidays.reverse();
    assert_eq!(
        BusinessDayCalendar::new(row).unwrap().digest(),
        baseline.digest()
    );
    let mut row = spec();
    row.weekend = (1..=7).collect();
    assert!(BusinessDayCalendar::new(row).is_err());
    let mut row = spec();
    row.weekend = vec![0];
    assert!(BusinessDayCalendar::new(row).is_err());
    let mut row = spec();
    row.weekend = vec![6, 6];
    assert!(BusinessDayCalendar::new(row).is_err());
    let mut row = spec();
    row.holidays.push(d(2027, 5, 31));
    assert!(BusinessDayCalendar::new(row).is_err());
    let mut row = spec();
    row.sources.clear();
    assert!(BusinessDayCalendar::new(row).is_err());
    let mut row = spec();
    row.sources.push(source("different-source"));
    assert_ne!(
        BusinessDayCalendar::new(row).unwrap().digest(),
        baseline.digest()
    );
    let mut row = spec();
    row.roll = RollConvention::Preceding;
    assert_ne!(
        BusinessDayCalendar::new(row).unwrap().digest(),
        baseline.digest()
    );
    let mut row = spec();
    row.observance = HolidayObservance::FollowingMonday;
    assert_ne!(
        BusinessDayCalendar::new(row).unwrap().digest(),
        baseline.digest()
    );
    assert!(CalendarSource::new(" ", hash::hash(b"")).is_err());
    assert!(DateRange::new(d(2027, 1, 1), d(2027, 1, 1)).is_err());
    assert!(LocalDeadline::new(24, 0, 0).is_err());
}

#[test]
fn expired_filing_rule_does_not_produce_a_deadline() {
    let rule = FilingCalendar::new(
        FilingForm::Form2,
        "expired-fixture",
        DateRange::new(d(2026, 1, 1), d(2027, 1, 1)).unwrap(),
        req(),
        vec![source("expired")],
    )
    .unwrap();
    assert!(rule.deadline(FilingPeriod::Year(2026), &book()).is_err());
    let mut row = spec();
    row.roll = RollConvention::Preceding;
    let registry =
        BusinessCalendarRegistry::new(vec![BusinessDayCalendar::new(row).unwrap()]).unwrap();
    assert!(
        filing(FilingForm::Form2)
            .deadline(FilingPeriod::Year(2026), &registry)
            .is_err()
    );
    // The nominal 2027-04-18 is inside a rule that ends 2027-04-19 (exclusive), but the
    // calendar rolls that Sunday to Monday 2027-04-19, which the rule no longer covers.
    let ends_before_roll = FilingCalendar::new(
        FilingForm::Form2,
        "ends-before-roll-fixture",
        DateRange::new(d(2026, 1, 1), d(2027, 4, 19)).unwrap(),
        req(),
        vec![source("ends-before-roll")],
    )
    .unwrap();
    assert_eq!(
        book().roll(&req(), d(2027, 4, 18)).unwrap().date(),
        d(2027, 4, 19)
    );
    let CalendarError::Unavailable(refused) = ends_before_roll
        .deadline(FilingPeriod::Year(2026), &book())
        .unwrap_err()
    else {
        panic!("expected the post-roll guard to refuse")
    };
    assert_eq!(
        refused.cause(),
        CalendarUnavailableCause::OutsideEffectiveInterval
    );
    // One more covered day admits the same rolled deadline.
    let covers_roll = FilingCalendar::new(
        FilingForm::Form2,
        "covers-roll-fixture",
        DateRange::new(d(2026, 1, 1), d(2027, 4, 20)).unwrap(),
        req(),
        vec![source("covers-roll")],
    )
    .unwrap();
    assert_eq!(
        covers_roll
            .deadline(FilingPeriod::Year(2026), &book())
            .unwrap()
            .adjusted()
            .date(),
        d(2027, 4, 19)
    );
}

fn zones() -> ZoneDatabase {
    let bytes = include_bytes!("../fixtures/iana-2026c/America_Chicago.tzif");
    let expected = "c297c8c60400f9a5c0051faad0b44086318366dfd490d09753c7712627929f05"
        .parse()
        .unwrap();
    ZoneDatabase::from_tzif("2026c", "America/Chicago", bytes, expected).unwrap()
}
fn nomination() -> (BusinessCalendarRegistry, NominationRule) {
    let request = CalendarRequest::new(
        "CAL-LIQUIDS-FIXTURE".parse().unwrap(),
        CalendarScope::new("US-NM", "synthetic-DKL", "tariff-items-6-7-fixture").unwrap(),
        "America/Chicago",
    )
    .unwrap();
    let row = BusinessDayCalendar::new(BusinessCalendarSpec {
        request: request.clone(),
        epoch: 1,
        effective: range(),
        weekend: vec![6, 7],
        holidays: vec![],
        observance: HolidayObservance::ListedDates,
        roll: RollConvention::Preceding,
        sources: vec![source("liquids-weekend-rule")],
    })
    .unwrap();
    let rule = NominationRule::new(
        "fixture:DKL-prior-month-15-noon",
        range(),
        1,
        15,
        LocalDeadline::new(12, 0, 0).unwrap(),
        request,
        vec![source("DKL-synthetic-stipulation")],
    )
    .unwrap();
    (BusinessCalendarRegistry::new(vec![row]).unwrap(), rule)
}
#[test]
fn liquids_deadlines_use_their_own_calendar_zone_and_rule() {
    let (calendars, rule) = nomination();
    let zones = zones();
    for (year, month, due_date) in [
        (2027, 9, d(2027, 8, 13)),
        (2027, 6, d(2027, 5, 14)),
        (2027, 10, d(2027, 9, 15)),
        (2028, 1, d(2027, 12, 15)),
    ] {
        let coordinate = rule
            .for_month(Month::new(year, month).unwrap(), &calendars, &zones)
            .unwrap();
        assert_eq!(coordinate.adjusted().date(), due_date);
        assert_eq!(
            coordinate.due(),
            zones
                .resolve_local("America/Chicago", due_date, 12, 0, 0)
                .unwrap()
        );
        assert_eq!(coordinate.month(), Month::new(year, month).unwrap());
        assert_eq!(coordinate.snapshot(), zones.snapshot());
        assert_eq!(coordinate.rule().digest(), rule.digest());
        assert_eq!(coordinate.local_tz(), "America/Chicago");
    }
    let summer = rule
        .for_month(Month::new(2027, 9).unwrap(), &calendars, &zones)
        .unwrap();
    assert_eq!(
        summer.due(),
        Instant::from_unix_seconds(d(2027, 8, 13).unix_days() * 86400 + 17 * 3600)
    );
    let winter = rule
        .for_month(Month::new(2028, 1).unwrap(), &calendars, &zones)
        .unwrap();
    assert_eq!(
        winter.due(),
        Instant::from_unix_seconds(d(2027, 12, 15).unix_days() * 86400 + 18 * 3600)
    );
    assert!(
        rule.for_month(Month::new(2027, 9).unwrap(), &book(), &zones)
            .is_err(),
        "FERC filing calendar cannot substitute for liquid tariff calendar"
    );
}
#[test]
fn leap_quarter_and_expiring_observed_holiday_calendar() {
    let result = filing(FilingForm::Form3QMajor)
        .deadline(
            FilingPeriod::Quarter(Quarter::new(2027, 4).unwrap()),
            &book(),
        )
        .unwrap();
    assert_eq!(result.adjusted().nominal(), d(2028, 2, 29));
    let mut row = spec();
    row.effective = DateRange::new(d(2027, 1, 1), d(2028, 1, 1)).unwrap();
    row.holidays = vec![d(2028, 1, 1)];
    row.observance = HolidayObservance::NearestWeekday;
    let registry =
        BusinessCalendarRegistry::new(vec![BusinessDayCalendar::new(row).unwrap()]).unwrap();
    unavailable(
        registry.roll(&req(), d(2027, 12, 31)).unwrap_err(),
        CalendarUnavailableCause::OutsideEffectiveInterval,
    );
}

#[test]
fn commercial_coordinates_cannot_mix_gas_cycles_and_liquids() {
    let (calendars, rule) = nomination();
    let month = rule
        .for_month(Month::new(2027, 9).unwrap(), &calendars, &zones())
        .unwrap();
    assert!(CommercialCoordinate::from_parts(None, None, Some(month.clone())).is_ok());
    assert!(CommercialCoordinate::from_parts(None, None, None).is_err());
    // A gas cycle without a gas day is invalid even when a liquids month exists.
    assert!(
        CommercialCoordinate::from_parts(
            None,
            Some(fpline_time::Cycle::Timely),
            Some(month.clone())
        )
        .is_err()
    );
    // A complete gas coordinate is valid alone and refused when a liquids month is also present.
    let zones = zones();
    let gas_days = fpline_time::GasDayCalendar::new(
        "CAL-NAESB-REGRESSION".parse().unwrap(),
        "America/Chicago",
        fpline_time::LocalTime::new(9, 0, 0).unwrap(),
        zones.snapshot(),
        fpline_time::CalendarEvidence::synthetic(
            "spec:BD-016 (unqualified regression)",
            hash::hash(b"spec:BD-016"),
        )
        .unwrap(),
    )
    .unwrap();
    let day = gas_days.day(d(2027, 9, 1), &zones).unwrap();
    let timely = Some(fpline_time::Cycle::Timely);
    assert!(matches!(
        CommercialCoordinate::from_parts(Some(day.clone()), timely, None),
        Ok(CommercialCoordinate::Gas { .. })
    ));
    assert_eq!(
        CommercialCoordinate::from_parts(Some(day.clone()), timely, Some(month.clone())),
        Err(fpline_time::TimeError::SupportMismatch)
    );
    assert_eq!(
        CommercialCoordinate::from_parts(Some(day), None, Some(month)),
        Err(fpline_time::TimeError::SupportMismatch)
    );
}
