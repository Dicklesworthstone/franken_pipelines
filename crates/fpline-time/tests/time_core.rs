use fpline_core::{CalendarId, Digest, RuleId, hash::hash};
use fpline_time::*;
use std::collections::{BTreeMap, BTreeSet};

const ZONE: &str = "America/Chicago";
const TZ_BYTES: &[u8] = include_bytes!("../fixtures/iana-2026c/America_Chicago.tzif");
const CIVIL: &str = include_str!("../fixtures/civil_1900_2200.csv");
const GASDAYS: &str = include_str!("../fixtures/chicago_gasdays_2026_2030.csv");

fn digest(text: &str) -> Digest {
    Digest::parse_hex(text).unwrap()
}
fn zones() -> ZoneDatabase {
    ZoneDatabase::from_tzif(
        "2026c",
        ZONE,
        TZ_BYTES,
        digest("c297c8c60400f9a5c0051faad0b44086318366dfd490d09753c7712627929f05"),
    )
    .unwrap()
}
fn date(text: &str) -> CivilDate {
    text.parse().unwrap()
}
fn utc(text: &str, hour: u8) -> Instant {
    Instant::from_utc(date(text), hour, 0, 0).unwrap()
}
fn evidence() -> CalendarEvidence {
    CalendarEvidence::synthetic("spec:BD-016 (unqualified regression)", hash(b"spec:BD-016"))
        .unwrap()
}
fn calendar(zones: &ZoneDatabase) -> GasDayCalendar {
    GasDayCalendar::new(
        CalendarId::parse("CAL-NAESB-REGRESSION").unwrap(),
        ZONE,
        LocalTime::new(9, 0, 0).unwrap(),
        zones.snapshot(),
        evidence(),
    )
    .unwrap()
}

#[test]
fn independent_civil_and_zone_corpus_1900_2200() {
    assert_eq!(
        hash(CIVIL.as_bytes()),
        digest("a7fa3ce83d75b59002a876e3bdc7b9df68b3e0103b69ce3321ab9f032d984590")
    );
    let zones = zones();
    let calendar = calendar(&zones);
    let mut count = 0;
    let mut previous_end = None;
    for line in CIVIL.lines().skip(1) {
        let row: Vec<_> = line.split(',').collect();
        assert_eq!(row.len(), 6, "{line}");
        let date: CivilDate = row[0].parse().unwrap();
        let day: i64 = row[1].parse().unwrap();
        let iso_year: i32 = row[2].parse().unwrap();
        let iso_week: u8 = row[3].parse().unwrap();
        let weekday: u8 = row[4].parse().unwrap();
        let offset: i32 = row[5].parse().unwrap();
        assert_eq!(date.unix_days(), day, "{line}");
        assert_eq!(CivilDate::from_unix_days(day).unwrap(), date, "{line}");
        assert_eq!(date.weekday().iso_number(), weekday, "{line}");
        assert_eq!(date.iso_week().year(), iso_year, "{line}");
        assert_eq!(date.iso_week().week(), iso_week, "{line}");
        assert_eq!(date.iso_week().weekday().iso_number(), weekday, "{line}");
        let expected = Instant::from_unix_seconds(day * 86400 + 9 * 3600 - i64::from(offset));
        assert_eq!(
            zones.resolve_local(ZONE, date, 9, 0, 0).unwrap(),
            expected,
            "{line}"
        );
        assert_eq!(zones.offset_at(ZONE, expected).unwrap(), offset, "{line}");
        let gasday = calendar.day(date, &zones).unwrap();
        assert_eq!(gasday.span().start(), expected);
        if let Some(end) = previous_end {
            assert_eq!(gasday.span().start(), end, "{line}");
        }
        previous_end = Some(gasday.span().end());
        count += 1;
    }
    assert_eq!(count, 109_938);
}

#[test]
fn complete_dst_exception_set_and_annual_totals() {
    assert_eq!(
        hash(GASDAYS.as_bytes()),
        digest("d130d887d337111e878d6191cd620058bb64f6d172efe7f2db8983790336ff59")
    );
    let expected: BTreeMap<CivilDate, (i64, i64, u8)> = GASDAYS
        .lines()
        .skip(1)
        .map(|line| {
            let row: Vec<_> = line.split(',').collect();
            assert_eq!(row.len(), 4);
            (
                row[0].parse().unwrap(),
                (
                    row[1].parse().unwrap(),
                    row[2].parse().unwrap(),
                    row[3].parse().unwrap(),
                ),
            )
        })
        .collect();
    assert_eq!(expected.len(), 10);
    let zones = zones();
    let calendar = calendar(&zones);
    let mut exceptions = BTreeSet::new();
    for year in 2026..=2030 {
        let mut day = CivilDate::new(year, 1, 1).unwrap();
        let end = CivilDate::new(year + 1, 1, 1).unwrap();
        let mut total = 0_u32;
        let mut days = 0;
        while day < end {
            let gasday = calendar.day(day, &zones).unwrap();
            let hours = gasday.hours().unwrap();
            if let Some((start, end, expected_hours)) = expected.get(&day) {
                assert_eq!(gasday.span().start().unix_seconds(), *start);
                assert_eq!(gasday.span().end().unix_seconds(), *end);
                assert_eq!(hours, *expected_hours);
            } else {
                assert_eq!(hours, 24, "{day}");
            }
            if hours != 24 {
                exceptions.insert(day);
            }
            total += u32::from(hours);
            days += 1;
            day = day.checked_add_days(1).unwrap();
        }
        assert_eq!(total, days * 24);
    }
    assert_eq!(exceptions, expected.keys().copied().collect());
}

#[test]
fn elapsed_hours_repeat_local_wall_times_without_duplicate_instants() {
    let zones = zones();
    let calendar = calendar(&zones);
    let spring = calendar.day(date("2027-03-13"), &zones).unwrap();
    assert_eq!(
        spring.span(),
        TimeInterval::new(utc("2027-03-13", 15), utc("2027-03-14", 14)).unwrap()
    );
    assert_eq!(spring.hours().unwrap(), 23);
    assert_eq!(
        spring.require_hour_divisor(24),
        Err(TimeError::SupportMismatch)
    );
    let fall = calendar.day(date("2027-11-06"), &zones).unwrap();
    assert_eq!(fall.hours().unwrap(), 25);
    assert_eq!(fall.instant(0).unwrap(), utc("2027-11-06", 14));
    assert_eq!(fall.instant(24).unwrap(), utc("2027-11-07", 14));
    assert_eq!(fall.instant(25).unwrap(), utc("2027-11-07", 15));
    assert_eq!(fall.instant(26), Err(TimeError::SupportMismatch));
    let first = zones.local_at(ZONE, fall.instant(16).unwrap()).unwrap();
    let second = zones.local_at(ZONE, fall.instant(17).unwrap()).unwrap();
    assert_eq!(first, second);
    assert_eq!(first.time(), LocalTime::new(1, 0, 0).unwrap());
    for hour in 1..=25 {
        assert!(fall.instant(hour - 1).unwrap() < fall.instant(hour).unwrap());
    }
    let midnight = TimeInterval::new(utc("2027-11-06", 0), utc("2027-11-07", 0)).unwrap();
    assert_eq!(
        fall.require_span(midnight),
        Err(TimeError::GasDayBoundaryMismatch)
    );
    assert_eq!(TimeError::GasDayBoundaryMismatch.refusal_code(), Some(186));
}

#[test]
fn gaps_folds_and_transition_instants_are_explicit() {
    let zones = zones();
    assert_eq!(
        zones.resolve_local(ZONE, date("2027-03-14"), 2, 30, 0),
        Err(TimeError::NonexistentLocalTime)
    );
    assert_eq!(
        zones.resolve_local(ZONE, date("2027-11-07"), 1, 30, 0),
        Err(TimeError::AmbiguousLocalTime)
    );
    let transition = utc("2027-03-14", 8);
    assert_eq!(
        zones
            .offset_at(ZONE, transition.checked_add_seconds(-1).unwrap())
            .unwrap(),
        -21600
    );
    assert_eq!(zones.offset_at(ZONE, transition).unwrap(), -18000);
    // 2100 exercises the POSIX rule after the explicit TZif transitions.
    assert_eq!(
        zones.offset_at(ZONE, utc("2100-01-15", 12)).unwrap(),
        -21600
    );
    assert_eq!(
        zones.offset_at(ZONE, utc("2100-07-15", 12)).unwrap(),
        -18000
    );
}

#[test]
fn declared_start_controls_boundaries_and_cannot_hide_gaps_or_folds() {
    let zones = zones();
    let custom = |hour, minute| {
        GasDayCalendar::new(
            CalendarId::parse("CAL-SYNTHETIC-EARLY").unwrap(),
            ZONE,
            LocalTime::new(hour, minute, 0).unwrap(),
            zones.snapshot(),
            evidence(),
        )
        .unwrap()
    };
    let early = custom(4, 0).day(date("2027-03-13"), &zones).unwrap();
    assert_eq!(
        early.span(),
        TimeInterval::new(utc("2027-03-13", 10), utc("2027-03-14", 9)).unwrap()
    );
    assert_eq!(early.hours().unwrap(), 23);
    assert_eq!(
        custom(2, 30).day(date("2027-03-13"), &zones),
        Err(TimeError::NonexistentLocalTime)
    );
    assert_eq!(
        custom(1, 30).day(date("2027-11-06"), &zones),
        Err(TimeError::AmbiguousLocalTime)
    );
}

#[test]
fn reference_cycle_evidence_identifies_the_local_table_across_offset_changes() {
    let zones = zones();
    let calendar = calendar(&zones);
    let registry = CycleRegistry::naesb_reference(&calendar).unwrap();
    assert_eq!(registry.evidence().origin(), &CalendarOrigin::Synthetic);
    // Local table regression pin. Independent tariff review belongs to BD-041/265.
    assert_eq!(registry.evidence().source_digest(),
        digest("e61a47129ab8daaf28394a211871932604744839e499aac6a13916b26954fb6f"));
    assert_ne!(registry.evidence().source_digest(), zones.snapshot().digest());
    for (start, prior, nomination_hour, flow_hour) in [
        ("2027-03-14", "2027-03-13", 19, 14),
        ("2027-11-07", "2027-11-06", 18, 15),
    ] {
        let day = calendar.day(date(start), &zones).unwrap();
        let schedule = registry.schedule(&day, Cycle::Timely, &zones).unwrap();
        assert_eq!(schedule.nominations(), utc(prior, nomination_hour));
        assert_eq!(schedule.flow_start(), utc(start, flow_hour));
        assert_eq!(schedule.evidence(), registry.evidence());
    }
    let earlier = GasDayCalendar::new(calendar.id().clone(), ZONE, LocalTime::new(8, 0, 0).unwrap(),
        zones.snapshot(), evidence()).unwrap();
    assert!(matches!(CycleRegistry::naesb_reference(&earlier), Err(TimeError::SupportMismatch)));
}

#[test]
fn all_cycle_deadlines_and_epsq_coordinates_match_stipulated_table() {
    let zones = zones();
    let calendar = calendar(&zones);
    let registry = CycleRegistry::naesb(&calendar, evidence()).unwrap();
    let expected = [
        (
            Cycle::Timely,
            (-1, 13, 0),
            (-1, 16, 30),
            (-1, 17, 0),
            (0, 9, 0),
            Bumping::None,
        ),
        (
            Cycle::Evening,
            (-1, 18, 0),
            (-1, 20, 30),
            (-1, 21, 0),
            (0, 9, 0),
            Bumping::Allowed,
        ),
        (
            Cycle::Intraday1,
            (0, 10, 0),
            (0, 12, 30),
            (0, 13, 0),
            (0, 14, 0),
            Bumping::WithEpsq,
        ),
        (
            Cycle::Intraday2,
            (0, 14, 30),
            (0, 17, 0),
            (0, 17, 30),
            (0, 18, 0),
            Bumping::WithEpsq,
        ),
        (
            Cycle::Intraday3,
            (0, 19, 0),
            (0, 21, 30),
            (0, 22, 0),
            (0, 22, 0),
            Bumping::Forbidden,
        ),
    ];
    // Whole seconds since local midnight: a one-second deadline change must fail.
    let parts = |m: CycleMoment| (m.day_offset(), m.local_time().seconds_since_midnight());
    let at = |(day, hour, minute): (i8, u32, u32)| (day, hour * 3600 + minute * 60);
    let expected =
        expected.map(|(cycle, n, c, s, f, bumping)| (cycle, at(n), at(c), at(s), at(f), bumping));
    for (row, e) in registry.rows().zip(expected) {
        assert_eq!(
            (
                row.cycle(),
                parts(row.nominations()),
                parts(row.confirmations()),
                parts(row.scheduled()),
                parts(row.flow_start()),
                row.bumping()
            ),
            e
        );
    }
    let summer = calendar.day(date("2027-07-01"), &zones).unwrap();
    let timely = registry.schedule(&summer, Cycle::Timely, &zones).unwrap();
    assert_eq!(timely.nominations(), utc("2027-06-30", 18));
    assert_eq!(timely.flow_start(), utc("2027-07-01", 14));
    assert_eq!(
        registry
            .schedule(&summer, Cycle::Intraday2, &zones)
            .unwrap()
            .flow_start(),
        utc("2027-07-01", 23)
    );
    for (text, hours) in [("2027-03-13", 23), ("2027-07-01", 24), ("2027-11-06", 25)] {
        let day = calendar.day(date(text), &zones).unwrap();
        assert_eq!(day.hours().unwrap(), hours);
        for (cycle, elapsed) in [
            (Cycle::Intraday1, 5),
            (Cycle::Intraday2, 9),
            (Cycle::Intraday3, 13),
        ] {
            assert_eq!(
                registry.elapsed_hours(&day, cycle, &zones).unwrap(),
                elapsed
            );
        }
    }
    assert!(CycleRegistry::new(&calendar, vec![], evidence()).is_err());
    let mut rows: Vec<_> = registry.rows().cloned().collect();
    rows.push(rows[0].clone());
    assert!(CycleRegistry::new(&calendar, rows, evidence()).is_err());
}

#[test]
fn civil_boundaries_are_checked_and_iso_week_year_is_distinct() {
    assert_eq!(
        CivilDate::from_unix_days(-25567).unwrap(),
        date("1900-01-01")
    );
    assert_eq!(CivilDate::from_unix_days(0).unwrap(), date("1970-01-01"));
    assert_eq!(
        CivilDate::from_unix_days(84370).unwrap(),
        date("2200-12-31")
    );
    let week = date("2027-01-01").iso_week();
    assert_eq!(
        (week.year(), week.week(), week.weekday().iso_number()),
        (2026, 53, 5)
    );
    assert!(CivilDate::new(1900, 2, 29).is_err());
    assert!(CivilDate::new(2100, 2, 29).is_err());
    assert_eq!(
        CivilDate::new(2000, 2, 29)
            .unwrap()
            .checked_add_days(1)
            .unwrap(),
        date("2000-03-01")
    );
    assert!(date("0001-01-01").checked_add_days(-1).is_err());
    assert!(date("9999-12-31").checked_add_days(1).is_err());
    assert!(CivilDate::from_unix_days(i64::MIN).is_err());
    assert!(CivilDate::from_unix_days(i64::MAX).is_err());
    assert!("2027-1-01".parse::<CivilDate>().is_err());
    assert!("2027-01-01 ".parse::<CivilDate>().is_err());
    assert!("2027-00-01".parse::<CivilDate>().is_err());
    assert!(LocalTime::new(23, 59, 60).is_err());
    assert!(LocalTime::new(24, 0, 0).is_err());
    let december = Month::new(2027, 12).unwrap();
    assert_eq!(
        december.checked_add_months(1).unwrap(),
        Month::new(2028, 1).unwrap()
    );
    assert_eq!(
        Month::new(2028, 2).unwrap().end_inclusive(),
        date("2028-02-29")
    );
    assert!(Month::new(1, 1).unwrap().checked_add_months(-1).is_err());
    assert!(Month::new(9999, 12).unwrap().checked_add_months(1).is_err());
    assert!(
        Instant::from_unix_seconds(i64::MAX)
            .checked_add_seconds(1)
            .is_err()
    );
    assert!(
        TimeInterval::new(
            Instant::from_unix_seconds(i64::MIN),
            Instant::from_unix_seconds(i64::MAX)
        )
        .is_err()
    );
}

#[test]
fn snapshot_change_changes_identity_and_is_never_silently_used() {
    let original = zones();
    let updated =
        ZoneDatabase::from_tzif("2026c-labelled-other-epoch", ZONE, TZ_BYTES, hash(TZ_BYTES))
            .unwrap();
    assert_ne!(original.snapshot().digest(), updated.snapshot().digest());
    assert_eq!(
        calendar(&original).day(date("2027-07-01"), &updated),
        Err(TimeError::SnapshotMismatch)
    );
    assert!(matches!(
        ZoneDatabase::from_tzif("2026c", ZONE, TZ_BYTES, Digest::from_bytes([0; 32])),
        Err(TimeError::SnapshotMismatch)
    ));
    let file = ZoneFile::new(ZONE, TZ_BYTES, hash(TZ_BYTES)).unwrap();
    assert!(ZoneDatabase::snapshot_digest("2026c", &[file.clone(), file]).is_err());
}

#[test]
fn tzif_truncations_and_malformed_inputs_fail_without_fallback() {
    for length in 0..TZ_BYTES.len() {
        let bytes = &TZ_BYTES[..length];
        assert!(
            ZoneDatabase::from_tzif("truncated", ZONE, bytes, hash(bytes)).is_err(),
            "accepted prefix {length}"
        );
    }
    for (index, value) in [(0, b'X'), (4, b'4'), (5, 1), (31, 1)] {
        let mut bytes = TZ_BYTES.to_vec();
        bytes[index] = value;
        assert!(
            ZoneDatabase::from_tzif("corrupt", ZONE, &bytes, hash(&bytes)).is_err(),
            "accepted mutation {index}"
        );
    }
    let newline = TZ_BYTES[..TZ_BYTES.len() - 1]
        .iter()
        .rposition(|b| *b == b'\n')
        .unwrap();
    for footer in [
        "CST6CDT,J60,J300",
        "CST6CDT,M13.2.0,M11.1.0",
        "CST5CDT,M3.2.0,M11.1.0",
    ] {
        let mut bytes = TZ_BYTES[..=newline].to_vec();
        bytes.extend_from_slice(footer.as_bytes());
        bytes.push(b'\n');
        assert!(ZoneDatabase::from_tzif("invalid-footer", ZONE, &bytes, hash(&bytes)).is_err());
    }
}

fn fixed_tzif(offset: i32, footer: &str) -> Vec<u8> {
    // A real minimal TZif2 encoding exercises the parser, not a replacement
    // implementation or a production timezone oracle.
    let mut bytes = Vec::new();
    for _ in 0..2 {
        bytes.extend_from_slice(b"TZif2");
        bytes.extend_from_slice(&[0; 15]);
        for count in [0_u32, 0, 0, 0, 1, 4] {
            bytes.extend_from_slice(&count.to_be_bytes());
        }
        bytes.extend_from_slice(&offset.to_be_bytes());
        bytes.extend_from_slice(&[0, 0]);
        bytes.extend_from_slice(b"TST\0");
    }
    bytes.push(b'\n');
    bytes.extend_from_slice(footer.as_bytes());
    bytes.push(b'\n');
    bytes
}

#[test]
fn fixed_and_southern_hemisphere_posix_rules_are_exact() {
    let bytes = fixed_tzif(19800, "<+0530>-5:30");
    let zones = ZoneDatabase::from_tzif("synthetic", "Test/Fixed", &bytes, hash(&bytes)).unwrap();
    assert!(!zones.is_dst_at("Test/Fixed", utc("1970-01-01", 0)).unwrap());
    assert_eq!(
        zones
            .resolve_local("Test/Fixed", date("1970-01-01"), 1, 30, 0)
            .unwrap(),
        utc("1969-12-31", 20)
    );
    let bytes = fixed_tzif(36000, "AEST-10AEDT,M10.1.0,M4.1.0/3");
    let zones = ZoneDatabase::from_tzif("synthetic", "Test/South", &bytes, hash(&bytes)).unwrap();
    assert_eq!(
        zones
            .offset_at("Test/South", utc("2050-01-15", 12))
            .unwrap(),
        39600
    );
    assert!(zones.is_dst_at("Test/South", utc("2050-01-15", 12)).unwrap());
    assert_eq!(
        zones
            .offset_at("Test/South", utc("2050-07-15", 12))
            .unwrap(),
        36000
    );
    assert!(!zones.is_dst_at("Test/South", utc("2050-07-15", 12)).unwrap());

    // Wave-9 SD-LOW #9: Chicago exact DST transition + footer is_dst continuity + UTC-coincident + TZif3 hour 167.
    let chi = crate::zones();
    assert!(!chi.is_dst_at(ZONE, Instant::from_unix_seconds(1_772_956_799)).unwrap());
    assert!(chi.is_dst_at(ZONE, Instant::from_unix_seconds(1_772_956_800)).unwrap());
    // Footer continuity checks both offset AND is_dst: transition ends with (-18000, is_dst=1) vs footer EST5 (-18000, is_dst=0).
    let mut bad_cont = Vec::new();
    for width in [4usize, 8usize] {
        bad_cont.extend_from_slice(b"TZif2");
        bad_cont.extend_from_slice(&[0; 15]);
        for count in [0_u32, 0, 0, 1, 1, 4] {
            bad_cont.extend_from_slice(&count.to_be_bytes());
        }
        if width == 4 {
            bad_cont.extend_from_slice(&100_i32.to_be_bytes());
        } else {
            bad_cont.extend_from_slice(&100_i64.to_be_bytes());
        }
        bad_cont.push(0);
        bad_cont.extend_from_slice(&(-18000_i32).to_be_bytes());
        bad_cont.extend_from_slice(&[1, 0]);
        bad_cont.extend_from_slice(b"EDT\0");
    }
    bad_cont.extend_from_slice(b"\nEST5\n");
    assert!(ZoneDatabase::from_tzif("bad-cont", "Test/Cont", &bad_cont, hash(&bad_cont)).is_err());
    // UTC-coincident POSIX transition rules (same or distinct month/week/weekday colliding in UTC).
    for coinc_rule in [
        "EST5EDT,M3.2.0/2,M3.2.0/3",
        "EST5EDT,M2.4.0/2,M2.5.0/3",
        "EST5EDT,M3.2.0/24,M3.2.1/1",
        "EST5EDT,M2.4.2/2,M2.5.2/3", // first collides in 2001 (not 2000)
    ] {
        let coinc = fixed_tzif(-18000, coinc_rule);
        let err = ZoneDatabase::from_tzif("coinc", "Test/Coinc", &coinc, hash(&coinc))
            .expect_err(&format!("expected {coinc_rule} rejection"));
        assert!(format!("{err:?}").contains("coincident POSIX transition rules"), "{coinc_rule}: {err:?}");
    }
    for v3_coinc in [
        "EST5EDT,M3.1.0/167,M3.2.0/0",
        "EST5EDT,M12.5.0/167,M1.1.0/0",
        "EST5EDT,M3.2.0/26,M3.2.1/3",
        "EST5EDT,M2.4.1/167,M2.5.1/0", // first collides in 2016 (exercises multi-year 400-yr scan)
    ] {
        let mut b = Vec::new();
        for _ in 0..2 {
            b.extend_from_slice(b"TZif3");
            b.extend_from_slice(&[0; 15]);
            for count in [0_u32, 0, 0, 0, 1, 4] { b.extend_from_slice(&count.to_be_bytes()); }
            b.extend_from_slice(&(-18000_i32).to_be_bytes());
            b.extend_from_slice(&[0, 0]);
            b.extend_from_slice(b"EST\0");
        }
        b.push(b'\n');
        b.extend_from_slice(v3_coinc.as_bytes());
        b.push(b'\n');
        let err = ZoneDatabase::from_tzif("v3c", "Test/V3C", &b, hash(&b))
            .expect_err(&format!("expected {v3_coinc} rejection"));
        assert!(format!("{err:?}").contains("coincident POSIX transition rules"), "{v3_coinc}: {err:?}");
    }
    // TZif3 extended hour 167 pushes 2025 Dec transition into Jan 2026 -> requires year-2..=year+1 scan.
    let mut v3 = Vec::new();
    for _ in 0..2 {
        v3.extend_from_slice(b"TZif3");
        v3.extend_from_slice(&[0; 15]);
        for count in [0_u32, 0, 0, 0, 1, 4] {
            v3.extend_from_slice(&count.to_be_bytes());
        }
        v3.extend_from_slice(&(-18000_i32).to_be_bytes());
        v3.extend_from_slice(&[0, 0]);
        v3.extend_from_slice(b"EST\0");
    }
    v3.extend_from_slice(b"\nEST5EDT,M12.5.0/167,M12.5.6/167\n");
    let z3 = ZoneDatabase::from_tzif("v3", "Test/Ext", &v3, hash(&v3)).unwrap();
    assert!(z3.is_dst_at("Test/Ext", utc("2026-01-01", 0)).unwrap());
}

#[test]
fn availability_upper_bound_and_cut_membership_both_gate_use() {
    let before = Instant::from_unix_seconds(90);
    let after = Instant::from_unix_seconds(110);
    let cut = Instant::from_unix_seconds(100);
    let record = TimeEvidence::new(TimeSource::Ntp, before, Some(1)).unwrap();
    let physical = TimeInterval::new(
        Instant::from_unix_seconds(0),
        Instant::from_unix_seconds(50),
    )
    .unwrap();
    let make = |availability| {
        QuadTemporalStamp::new(physical, SupportedTime::at(before), availability, record)
    };
    let filter = DecisionTimeFilter::new(cut);
    assert!(!filter.allows(
        &make(AvailabilityTime::Supported(
            SupportedTime::new(before, after).unwrap()
        )),
        CutMembership::Included
    ));
    assert!(filter.allows(&make(AvailabilityTime::at(cut)), CutMembership::Included));
    assert!(!filter.allows(&make(AvailabilityTime::at(before)), CutMembership::Excluded));
    assert!(!filter.allows(&make(AvailabilityTime::Unknown), CutMembership::Included));
    // An early observed posting stays eligible independently of its later duty deadline.
    assert!(filter.allows(&make(AvailabilityTime::at(before)), CutMembership::Included));
}

#[test]
fn retroactive_legal_time_keeps_the_known_at_cut() {
    let at = Instant::from_unix_seconds;
    let legal = LegalTime::new(
        SupportedTime::at(at(200)),
        TimeInterval::new(at(-100), at(0)).unwrap(),
        AvailabilityTime::at(at(210)),
        TimeEvidence::new(TimeSource::Filing, at(215), Some(0)).unwrap(),
    );
    assert!(!EffectiveTimeFilter::new(at(-50), at(200)).allows(&legal, CutMembership::Included));
    assert!(EffectiveTimeFilter::new(at(-50), at(220)).allows(&legal, CutMembership::Included));
    assert!(!EffectiveTimeFilter::new(at(0), at(220)).allows(&legal, CutMembership::Included));
    assert!(!EffectiveTimeFilter::new(at(-50), at(220)).allows(&legal, CutMembership::Excluded));
}

#[test]
fn evidence_bounds_and_declared_import_clocks_are_required() {
    let manual =
        TimeEvidence::new(TimeSource::Manual, Instant::from_unix_seconds(100), None).unwrap();
    assert_eq!(manual.source(), TimeSource::Manual);
    assert_eq!(manual.observed_at(), Instant::from_unix_seconds(100));
    assert_eq!(manual.offset_bound(), 60);
    assert_eq!(manual.supported().earliest().unix_seconds(), 40);
    assert_eq!(manual.supported().latest().unix_seconds(), 160);
    let gnss =
        TimeEvidence::new(TimeSource::Gnss, Instant::from_unix_seconds(100), Some(1)).unwrap();
    assert_eq!(gnss.source(), TimeSource::Gnss);
    assert_eq!(gnss.offset_bound(), 1);
    assert_ne!(
        gnss,
        TimeEvidence::new(TimeSource::Ntp, Instant::from_unix_seconds(100), Some(1)).unwrap()
    );
    assert!(TimeEvidence::new(TimeSource::Ntp, Instant::from_unix_seconds(100), None).is_err());
    assert!(
        TimeEvidence::new(
            TimeSource::Ntp,
            Instant::from_unix_seconds(i64::MAX),
            Some(1)
        )
        .is_err()
    );
    let zones = zones();
    let local = LocalTime::new(9, 0, 0).unwrap();
    assert_eq!(
        ImportedTimestamp::resolve(None, date("2027-07-01"), local, &zones),
        Err(TimeError::UndeclaredClock)
    );
    let cct = ImportedTimestamp::resolve(
        Some(ClockDeclaration::Cct),
        date("2027-07-01"),
        local,
        &zones,
    )
    .unwrap();
    assert_eq!(cct.instant(), utc("2027-07-01", 14));
    let unknown = zones
        .resolve_local("missing/zone", date("2027-07-01"), 9, 0, 0)
        .unwrap_err();
    assert_eq!(unknown.refusal_code(), Some(184));
    assert_eq!(unknown.exit_code(), Some(3));
    assert_eq!(TimeError::SupportMismatch.refusal_code(), Some(103));
    assert!(
        AccountingPeriod::new(
            date("2027-02-01"),
            date("2027-01-01"),
            RuleId::parse("RULE-PERIOD").unwrap(),
            hash(b"period")
        )
        .is_err()
    );
    let period = AccountingPeriod::new(
        date("2028-02-01"),
        date("2028-03-01"),
        RuleId::parse("RULE-PERIOD").unwrap(),
        hash(b"period"),
    )
    .unwrap();
    assert_eq!(period.civil_days(), 29);
}
