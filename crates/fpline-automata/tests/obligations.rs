//! Comprehensive unit, metamorphic, calendar, conservation, and negative tests
//! for `fpline-automata` (`BD-028`, `§39.7`, `§17.4`, `§9.3`, `§40.5`).

use std::collections::BTreeSet;

use fpline_automata::*;
use fpline_core::hash::hash;
use fpline_core::{CalendarId, Digest};
use fpline_time::business::{
    BusinessCalendarRegistry, BusinessCalendarSpec, BusinessDayCalendar, CalendarRequest,
    CalendarScope, CalendarSource, CalendarUnavailableCause, DateRange, HolidayObservance,
    RollConvention,
};
use fpline_time::{
    CalendarEvidence, CivilDate, Cycle, GasDayCalendar, Instant, LocalTime, ZoneDatabase,
};

const ZONE: &str = "America/Chicago";
const TZ_BYTES: &[u8] = include_bytes!("../../fpline-time/fixtures/iana-2026c/America_Chicago.tzif");
const TZ_DIGEST_HEX: &str = "c297c8c60400f9a5c0051faad0b44086318366dfd490d09753c7712627929f05";

const OBLIGATIONS_TOML: &str = include_str!("../../../registries/obligations.toml");
const AUTOMATA_TOMLS: [(&str, &str); 6] = [
    ("posting", include_str!("../../../registries/automata/posting.toml")),
    ("effect", include_str!("../../../registries/automata/effect.toml")),
    ("harvest", include_str!("../../../registries/automata/harvest.toml")),
    ("episode", include_str!("../../../registries/automata/episode.toml")),
    ("close", include_str!("../../../registries/automata/close.toml")),
    ("nomination", include_str!("../../../registries/automata/nomination.toml")),
];

fn zones() -> ZoneDatabase {
    ZoneDatabase::from_tzif(
        "2026c",
        ZONE,
        TZ_BYTES,
        Digest::parse_hex(TZ_DIGEST_HEX).unwrap(),
    )
    .unwrap()
}

fn gas_cal(zones: &ZoneDatabase) -> GasDayCalendar {
    let ev = CalendarEvidence::synthetic("spec:BD-028", hash(b"spec:BD-028")).unwrap();
    GasDayCalendar::new(
        CalendarId::parse("CAL-NAESB-BD028").unwrap(),
        ZONE,
        LocalTime::new(9, 0, 0).unwrap(),
        zones.snapshot(),
        ev,
    )
    .unwrap()
}

fn d(s: &str) -> CivilDate {
    s.parse().unwrap()
}

fn ferc_bday_registry(holidays: Vec<CivilDate>, effective_to: CivilDate) -> (BusinessCalendarRegistry, CalendarRequest) {
    let scope = CalendarScope::new("US-FED", "FERC", "18-CFR-284.13(d)(1)").unwrap();
    let req = CalendarRequest::new(CalendarId::parse("CAL-US-FERC-BDAY").unwrap(), scope, ZONE).unwrap();
    let cal = BusinessDayCalendar::new(BusinessCalendarSpec {
        request: req.clone(),
        epoch: 1,
        effective: DateRange::new(d("2026-01-01"), effective_to).unwrap(),
        weekend: vec![6, 7],
        holidays,
        observance: HolidayObservance::NearestWeekday,
        roll: RollConvention::Following,
        sources: vec![CalendarSource::new("5-USC-6103", hash(b"5-USC-6103")).unwrap()],
    })
    .unwrap();
    (BusinessCalendarRegistry::new(vec![cal]).unwrap(), req)
}

#[test]
fn correction_clock_survives_replay_and_dispute() {
    let catalog = ObligationCatalog::load(OBLIGATIONS_TOML).unwrap();
    let row = catalog.get(ObligationKind::ObPpa).unwrap();
    assert_eq!(row.clock, "tariff_correction_window");
    assert_eq!(row.refusal_code, 142);
    assert_eq!(m1_hooks::ppa_hook_automaton().verify().unwrap().name, row.automaton);
    for dispute in [true, false] {
        let mut ledger = ObligationLedger::new();
        let deadline = Instant::from_unix_seconds(1234);
        let source = "PT-100.ms_v2";
        m1_hooks::reserve_correction(&mut ledger, source, 1, hash(b"v2"), Some(deadline)).unwrap();
        assert_eq!(ledger.list(true)[0].due_label.as_deref(), Some("exclusive-unix:1234"));
        m1_hooks::settle_correction(&mut ledger, source, 2, hash(b"decision"), dispute).unwrap();
        assert!(ledger.list(true).is_empty());
        assert!(m1_hooks::settle_correction(&mut ledger, source, 2, hash(b"decision"), !dispute).is_err());
        ledger.verify_conservation().unwrap();
    }
}

#[test]
fn all_six_registries_automata_and_obligations_verify_clean() {
    let catalog = ObligationCatalog::load(OBLIGATIONS_TOML).expect("load obligations.toml");
    assert!(catalog.get(ObligationKind::ObPin).is_some());
    assert!(catalog.get(ObligationKind::ObOac).is_some());
    assert!(catalog.get(ObligationKind::ObNoNotice).is_some());
    assert!(catalog.get(ObligationKind::ObSeal).is_some());
    assert!(!catalog.get(ObligationKind::ObOac).unwrap().d_plus_3_applicable);
    assert!(catalog.get(ObligationKind::ObNoNotice).unwrap().d_plus_3_applicable);

    for (name, src) in AUTOMATA_TOMLS {
        let table = AutomatonTable::load(src).unwrap_or_else(|e| panic!("{name}: {e}"));
        let report = table.verify().unwrap();
        assert_eq!(report.name, name);
        assert!(report.state_count >= 5);
        assert!(report.terminal_count >= 2);
        assert!(report.transition_count >= 6);
    }
}

#[test]
fn pin_expiry_reserves_ob_pin_and_sets_507_exit_by_freshness() {
    let warn = evaluate_pin_cadence("FD-AS-00", d("2026-11-27"), 30, d("2026-12-28"), false);
    assert!(warn.reserve_ob_pin && warn.stale);
    assert_eq!(warn.age_days, 31);
    let r_warn = warn.refusal.unwrap();
    assert_eq!(r_warn.refusal_code(), 507);
    assert_eq!(r_warn.exit_code(), 0);
    assert_eq!(r_warn.certificate_tag(), "stale_foundation");

    let gate = evaluate_pin_cadence("FD-AS-00", d("2026-11-27"), 30, d("2026-12-28"), true);
    assert_eq!(gate.refusal.unwrap().exit_code(), 8);

    let fresh = evaluate_pin_cadence("FD-AS-00", d("2026-11-27"), 30, d("2026-12-27"), true);
    assert!(!fresh.stale && fresh.refusal.is_none());

    // Future-dated verification timestamp (clock skew/forgery) must fail freshness, never bypass OB-PIN.
    let future = evaluate_pin_cadence("FD-AS-00", d("2099-01-01"), 30, d("2026-12-27"), true);
    assert!(future.stale && future.reserve_ob_pin);
    assert_eq!(future.refusal.unwrap().exit_code(), 8);
}

#[test]
fn capacity_cycle_not_d_plus_3() {
    let z = zones();
    let cal = gas_cal(&z);
    // Gas day 2027-03-13 (09:00 CST to 2027-03-14 09:00 CDT) crosses spring-forward -> 23 hours.
    let gd = cal.day(d("2027-03-13"), &z).unwrap();
    let sched = schedule_oac_obligation(&gd, Cycle::Intraday2);
    assert_eq!(sched.vintage_key, "oac:2027-03-13:ID2");
    assert_eq!(sched.gas_day_duration_seconds, 23 * 3600);
    let err = sched.attach_d_plus_3_deadline(Instant::from_unix_seconds(0)).unwrap_err();
    assert!(matches!(err, OacClockError::DPlus3ForbiddenForOac { cycle: Cycle::Intraday2, .. }));

    // Negative catalog check: OB-OAC with d_plus_3_applicable = true must fail load.
    let bad = OBLIGATIONS_TOML.replacen(
        "id = \"OB-OAC\"\nname = \"OperationallyAvailableCapacityPosting\"\nowner = \"§17.4, §9.3\"\nautomaton = \"posting\"\nreserve_trigger = \"Capacity is scheduled for a NAESB scheduling cycle (TIM, EVE, ID1, ID2, ID3)\"\nresolution = \"Point capacity, operationally available, scheduled quantities, and outages posted per (gas_day, cycle) under 18 CFR 284.13(d)(1)\"\nclock = \"per_cycle\"\nrefusal_code = 748\nrefusal_name = \"PostingMissed\"\nd_plus_3_applicable = false",
        "id = \"OB-OAC\"\nname = \"OperationallyAvailableCapacityPosting\"\nowner = \"§17.4, §9.3\"\nautomaton = \"posting\"\nreserve_trigger = \"Capacity is scheduled for a NAESB scheduling cycle (TIM, EVE, ID1, ID2, ID3)\"\nresolution = \"Point capacity, operationally available, scheduled quantities, and outages posted per (gas_day, cycle) under 18 CFR 284.13(d)(1)\"\nclock = \"per_cycle\"\nrefusal_code = 748\nrefusal_name = \"PostingMissed\"\nd_plus_3_applicable = true",
        1,
    );
    assert!(ObligationCatalog::load(&bad).is_err());
}

#[test]
fn no_notice_estimate_revision_dst_cutoff_exclusive_and_calendar_controls() {
    let z = zones();
    let cal = gas_cal(&z);

    // NAESB gas days run 09:00 CCT to 09:00 CCT next day:
    // 2027-03-13 crosses Sunday 2027-03-14 02:00 spring-forward (23 h);
    // 2027-11-06 crosses Sunday 2027-11-07 02:00 fall-back (25 h).
    let gd_23h = cal.day(d("2027-03-13"), &z).unwrap();
    assert_eq!(gd_23h.duration_seconds(), 23 * 3600);
    let gd_25h = cal.day(d("2027-11-06"), &z).unwrap();
    assert_eq!(gd_25h.duration_seconds(), 25 * 3600);

    // Month-end Friday before Monday holiday: 2027-04-30 is Friday; plant holiday on Monday 2027-05-03.
    let (breg, breq) = ferc_bday_registry(vec![d("2027-05-03")], d("2028-01-01"));
    let gd_apr = cal.day(d("2027-04-30"), &z).unwrap();
    let dl = compute_nonotice_deadlines(&gd_apr, &z, Some(&breg), Some(&breq)).unwrap();
    // D+3 = 2027-05-03 11:30 CDT (UTC-5 -> 16:30 UTC).
    let expected_cutoff = Instant::from_utc(d("2027-05-03"), 16, 30, 0).unwrap();
    assert_eq!(dl.estimate_cutoff_exclusive, expected_cutoff);
    assert_ne!(dl.estimate_vintage_key, dl.revision_vintage_key);

    // 10 business days after 2027-04-30 skipping Sat 5/1, Sun 5/2, Holiday Mon 5/3:
    // Tue 5/4 (1) .. Fri 5/7 (4), Mon 5/10 (5) .. Fri 5/14 (9), Mon 5/17 (10).
    let MonthlyRevisionDeadline::Resolved(rev) = dl.monthly_revision else {
        panic!("expected resolved monthly revision deadline");
    };
    assert_eq!(rev.date(), d("2027-05-17"));

    // Exclusive cutoff test: 1s before (timely), exactly at (late), 1s after (late).
    let before = expected_cutoff.checked_add_seconds(-1).unwrap();
    let after = expected_cutoff.checked_add_seconds(1).unwrap();
    let t_before = evaluate_nonotice_timeliness(before, before, expected_cutoff, hash(b"r1"));
    let t_exact = evaluate_nonotice_timeliness(expected_cutoff, expected_cutoff, expected_cutoff, hash(b"r2"));
    let t_after = evaluate_nonotice_timeliness(after, after, expected_cutoff, hash(b"r3"));
    assert!(t_before.timely);
    assert!(!t_exact.timely);
    assert!(!t_after.timely);
    assert_eq!(t_exact.published_at, expected_cutoff);
    assert_eq!(t_after.availability_time, after);

    // Calendar controls (BDF-018): wrong-jurisdiction / outside-effective-interval / missing
    // suppress ONLY monthly revision deadline while preserving D+3 estimate & obligation.
    let wrong_scope = CalendarScope::new("CA-CER", "CER", "wrong-rule").unwrap();
    let wrong_req = CalendarRequest::new(breq.id().clone(), wrong_scope, ZONE).unwrap();
    let dl_wrong = compute_nonotice_deadlines(&gd_apr, &z, Some(&breg), Some(&wrong_req)).unwrap();
    assert_eq!(dl_wrong.estimate_cutoff_exclusive, expected_cutoff);
    match dl_wrong.monthly_revision {
        MonthlyRevisionDeadline::Unavailable { reason, cause, preserved_obligation, .. } => {
            assert_eq!(reason, "missing_business_day_calendar");
            assert_eq!(cause, Some(CalendarUnavailableCause::WrongScope));
            assert!(preserved_obligation);
        }
        other => panic!("expected unavailable, got {other:?}"),
    }

    let dl_missing = compute_nonotice_deadlines(&gd_apr, &z, None, None).unwrap();
    assert_eq!(dl_missing.estimate_cutoff_exclusive, expected_cutoff);
    assert!(matches!(
        dl_missing.monthly_revision,
        MonthlyRevisionDeadline::Unavailable {
            reason: "missing_business_day_calendar",
            preserved_obligation: true,
            ..
        }
    ));
}

#[test]
fn no_notice_cutoff_exclusive_preserves_availability_independently() -> Result<(), Box<dyn std::error::Error>> {
    let z = zones();
    let cal = gas_cal(&z);
    for (flow, duration, cutoff, utc_hour) in [
        ("2027-03-13", 23, "2027-03-16", 16),
        ("2027-03-14", 24, "2027-03-17", 16),
        ("2027-11-06", 25, "2027-11-09", 17),
    ] {
        let day = cal.day(d(flow), &z)?;
        let deadlines = compute_nonotice_deadlines(&day, &z, None, None)?;
        let at = Instant::from_utc(d(cutoff), utc_hour, 30, 0)?;
        assert_eq!(deadlines.estimate_cutoff_exclusive, at);
        assert_eq!(deadlines.gas_day_duration_seconds, duration * 3600);
        let available = at.checked_add_seconds(3600)?;
        for offset in [-1, 0, 1] {
            let publication = at.checked_add_seconds(offset)?;
            let receipt = hash(format!("{flow}:{offset}").as_bytes());
            let result = evaluate_nonotice_timeliness(publication, available, at, receipt);
            assert_eq!(result.timely, offset < 0);
            assert_eq!(result.published_at, publication);
            assert_eq!(result.availability_time, available);
            assert_eq!(result.receipt_digest, receipt);
        }
        for cycle in Cycle::ALL {
            let schedule = schedule_oac_obligation(&day, cycle);
            assert_eq!(schedule.vintage_key, format!("oac:{flow}:{}", cycle.code()));
            assert!(schedule.attach_d_plus_3_deadline(at).is_err());
        }
    }
    Ok(())
}

#[test]
fn no_notice_calendar_must_cover_the_whole_window_and_govern_the_posting() -> Result<(), Box<dyn std::error::Error>> {
    let z = zones();
    let day = gas_cal(&z).day(d("2027-04-30"), &z)?;
    let make = |jurisdiction: &str, authority: &str, rule: &str, zone: &str, from, to, epoch|
        -> Result<BusinessDayCalendar, Box<dyn std::error::Error>> {
        let scope = CalendarScope::new(jurisdiction, authority, rule)?;
        let request = CalendarRequest::new(CalendarId::parse("CAL-BD-028")?, scope, zone)?;
        Ok(BusinessDayCalendar::new(BusinessCalendarSpec {
            request, epoch, effective: DateRange::new(from, to)?,
            weekend: vec![6, 7], holidays: vec![],
            observance: HolidayObservance::NearestWeekday, roll: RollConvention::Following,
            sources: vec![CalendarSource::new("BD-028 synthetic", hash(&epoch.to_le_bytes()))?],
        })?)
    };
    let start = d("2027-04-30");
    let change = d("2027-05-10");
    let end = d("2027-06-01");
    let rule = "18-CFR-284.13(d)(1)";
    let first = make("US-FED", "FERC", rule, ZONE, start, change, 1)?;
    let second = make("US-FED", "FERC", rule, ZONE, change, end, 2)?;
    let request = first.request().clone();
    let editions = BusinessCalendarRegistry::new(vec![first.clone(), second])?;
    let valid = compute_nonotice_deadlines(&day, &z, Some(&editions), Some(&request))?;
    let MonthlyRevisionDeadline::Resolved(due) = valid.monthly_revision else {
        return Err("applicable editions were unavailable".into());
    };
    assert_eq!(due.date(), d("2027-05-14"));
    assert_eq!(due.calendars().iter().map(|v| v.epoch()).collect::<Vec<_>>(), [1, 2]);
    use CalendarUnavailableCause::{OutsideEffectiveInterval, WrongScope, WrongZone};
    for (row, cause) in [
        (first, OutsideEffectiveInterval),
        (make("CA", "FERC", rule, ZONE, start, end, 1)?, WrongScope),
        (make("US", "CER", rule, ZONE, start, end, 1)?, WrongScope),
        (make("US", "FERC", "filing", ZONE, start, end, 1)?, WrongScope),
        (make("US", "FERC", rule, "America/New_York", start, end, 1)?, WrongZone),
    ] {
        // The version matches its own request. Neither may supply the rule
        // or jurisdiction that determines whether it governs the posting.
        let supplied = row.request().clone();
        let registry = BusinessCalendarRegistry::new(vec![row])?;
        let got = compute_nonotice_deadlines(&day, &z, Some(&registry), Some(&supplied))?;
        assert_eq!(got.estimate_cutoff_exclusive, valid.estimate_cutoff_exclusive);
        assert!(matches!(got.monthly_revision, MonthlyRevisionDeadline::Unavailable {
            reason: "missing_business_day_calendar", cause: Some(c), preserved_obligation: true, ..
        } if c == cause));
    }
    Ok(())
}

#[test]
fn scheduled_as_measured_and_posting_missed_refusals() {
    let sched_fact = PostingFact {
        fact_id: "pf-1".into(),
        gas_day: d("2027-03-14"),
        vintage_key: "oac:2027-03-14:TIM".into(),
        quantity_class: QuantityClass::Scheduled,
        availability_time: Instant::from_unix_seconds(1_800_000_000),
        source_digest: hash(b"oac"),
    };
    let err = sched_fact.require_measured().unwrap_err();
    assert_eq!(err.refusal_code(), 245);
    assert_eq!(err.refusal_title(), "ScheduledAsMeasured");
    assert_eq!(err.exit_code(), 3);

    let missed = PostingMissedRefusal {
        obligation_id: "ob-nn-1".into(),
        cutoff: Instant::from_unix_seconds(1_800_000_000),
        observed_at: Instant::from_unix_seconds(1_800_000_001),
    };
    assert_eq!(missed.refusal_code(), 748);
    assert_eq!(missed.exit_code(), 3);
}

#[test]
fn ledger_conservation_idempotent_replay_overdue_and_quiescence() {
    let posting = AutomatonTable::load(AUTOMATA_TOMLS[0].1).unwrap();
    let mut ledger = ObligationLedger::new();

    let tx_res = ObligationTransition {
        transition_id: "tx-1".into(),
        batch_id: 1,
        obligation_id: "ob-nonotice-2027-03-14".into(),
        kind: ObligationKind::ObNoNotice,
        event: "reserve".into(),
        subject: "2027-03-14".into(),
        due_label: Some("2027-03-17T11:30:00-05:00".into()),
        evidence_digest: hash(b"ev1"),
    };
    assert_eq!(ledger.apply_transition(&posting, &tx_res).unwrap(), TransitionDisposition::Applied);
    // Exact duplicate replay returns AlreadyApplied without double-counting!
    assert_eq!(ledger.apply_transition(&posting, &tx_res).unwrap(), TransitionDisposition::AlreadyApplied);
    assert_eq!(ledger.counter(ObligationKind::ObNoNotice).reserved, 1);
    assert_eq!(ledger.counter(ObligationKind::ObNoNotice).live, 1);

    // Changed body under same transition_id -> 560 KeyConflict!
    let mut conflict = tx_res.clone();
    conflict.subject = "tampered".into();
    let err = ledger.apply_transition(&posting, &conflict).unwrap_err();
    assert_eq!(err.refusal_code(), Some(560));

    // Illegal event from `reserved` -> Err(IllegalStep) with zero mutation!
    let bad_ev = ObligationTransition {
        transition_id: "tx-bad".into(),
        batch_id: 2,
        obligation_id: "ob-nonotice-2027-03-14".into(),
        kind: ObligationKind::ObNoNotice,
        event: "post_late".into(),
        subject: "2027-03-14".into(),
        due_label: None,
        evidence_digest: hash(b"ev-bad"),
    };
    assert!(matches!(
        ledger.apply_transition(&posting, &bad_ev),
        Err(ObligationTransitionError::IllegalStep(_))
    ));

    // Quiescence refused when live reservation is not in persisted set (INV-SUB-14)!
    assert!(ledger.check_quiescence(&BTreeSet::new()).is_err());
    let persisted = BTreeSet::from(["ob-nonotice-2027-03-14".to_owned()]);
    assert!(ledger.check_quiescence(&persisted).is_ok());

    // Deadline passes -> Overdue (still live, NEVER resolved by deadline alone!).
    let tx_overdue = ObligationTransition {
        transition_id: "tx-2".into(),
        batch_id: 3,
        obligation_id: "ob-nonotice-2027-03-14".into(),
        kind: ObligationKind::ObNoNotice,
        event: "deadline_passed".into(),
        subject: "2027-03-14".into(),
        due_label: None,
        evidence_digest: hash(b"ev2"),
    };
    ledger.apply_transition(&posting, &tx_overdue).unwrap();
    assert_eq!(ledger.get("ob-nonotice-2027-03-14").unwrap().status, ObligationStatus::Overdue);
    assert_eq!(ledger.list(true).len(), 1);
    ledger.verify_conservation().unwrap();

    // Late posting resolves -> Committed, live drops to 0, conservation exact!
    let tx_commit = ObligationTransition {
        transition_id: "tx-3".into(),
        batch_id: 4,
        obligation_id: "ob-nonotice-2027-03-14".into(),
        kind: ObligationKind::ObNoNotice,
        event: "post_late".into(),
        subject: "2027-03-14".into(),
        due_label: None,
        evidence_digest: hash(b"ev3"),
    };
    ledger.apply_transition(&posting, &tx_commit).unwrap();
    assert_eq!(ledger.get("ob-nonotice-2027-03-14").unwrap().status, ObligationStatus::Committed);
    assert_eq!(ledger.list(true).len(), 0);
    assert_eq!(ledger.list(false).len(), 1);
    let summary = ledger.verify_conservation().unwrap();
    let ctr = summary.by_kind[&ObligationKind::ObNoNotice];
    assert_eq!((ctr.reserved, ctr.committed, ctr.aborted, ctr.live), (1, 1, 0, 0));
}

#[test]
fn revision_replays_one_obligation_at_every_prefix() -> Result<(), Box<dyn std::error::Error>> {
    let table = AutomatonTable::load(AUTOMATA_TOMLS[0].1)?;
    let kind = ObligationKind::ObNoNotice;
    let events = [
        ("reserve", ObligationStatus::Live),
        ("deadline_passed", ObligationStatus::Overdue),
        ("estimate_late", ObligationStatus::Live),
        ("bind_calendar", ObligationStatus::Live),
        ("revision_deadline_passed", ObligationStatus::Overdue),
        ("post_revision_late", ObligationStatus::Committed),
    ];
    let mut staged = Vec::new();
    for (idx, (event, state)) in events.iter().enumerate() {
        staged.push(ObligationTransition {
            transition_id: format!("bd028-{idx}"), batch_id: (idx + 1) as u64,
            obligation_id: "nn".to_owned(), kind, event: event.to_string(),
            subject: "segment-a".to_owned(), due_label: None, evidence_digest: hash(event.as_bytes()),
        });
        let mut ledger = ObligationLedger::new();
        for tx in &staged {
            assert_eq!(ledger.apply_transition(&table, tx)?, TransitionDisposition::Applied);
            ledger.verify_conservation()?;
        }
        let record = ledger.get("nn").ok_or("lost reserve")?.clone();
        assert_eq!(record.status, *state);
        for tx in &staged {
            assert_eq!(ledger.apply_transition(&table, tx)?, TransitionDisposition::AlreadyApplied);
            let moved = ObligationTransition { batch_id: tx.batch_id + 1, ..tx.clone() };
            assert!(matches!(ledger.apply_transition(&table, &moved),
                Err(ObligationTransitionError::KeyConflict { .. })));
        }
        assert_eq!(ledger.get("nn"), Some(&record));
        let pending = u64::from(state.is_open());
        assert_eq!(ledger.counter(kind), ConservationCounter {
            reserved: 1, live: pending, committed: 1 - pending, aborted: 0,
        });
        ledger.verify_conservation()?;
    }
    Ok(())
}

#[test]
fn terminal_requires_a_recorded_disposition_and_exact_conservation() -> Result<(), Box<dyn std::error::Error>> {
    assert!(!ConservationCounter { reserved: u64::MAX, committed: u64::MAX, aborted: 1, live: 0 }.is_conserved());
    let source = AUTOMATA_TOMLS[0].1.replacen("obligation_op = \"commit\"", "obligation_op = \"none\"", 1);
    let table = AutomatonTable::load(&source)?;
    let mut ledger = ObligationLedger::new();
    let first = ObligationTransition {
        transition_id: "tx-a".into(), batch_id: 1, obligation_id: "duty-a".into(),
        kind: ObligationKind::ObOac, event: "reserve".into(), subject: "segment-a".into(),
        due_label: None, evidence_digest: hash(b"first"),
    };
    ledger.apply_transition(&table, &first)?;
    for event in ["post_timely", "estimate_timely"] {
        let bad = ObligationTransition { event: event.into(), transition_id: event.into(),
            batch_id: 2, ..first.clone() };
        assert!(matches!(ledger.apply_transition(&table, &bad), Err(ObligationTransitionError::IllegalStep(_))));
        assert_eq!(ledger.get("duty-a").map(|r| r.status), Some(ObligationStatus::Live));
        ledger.verify_conservation()?;
    }
    Ok(())
}

#[test]
fn negative_unreachable_state_and_livelock_trap_rejected() {
    let unreachable_toml = r#"
schema = 1
registry = "automaton"
name = "bad_unreachable"
initial = "a"
states = ["a", "b", "orphan"]
terminals = ["b"]

[[transition]]
from = "a"
event = "go"
to = "b"
guard = "ok"
obligation_op = "none"
obligation_kind = "none"
"#;
    assert!(matches!(
        AutomatonTable::load(unreachable_toml),
        Err(AutomatonError::UnreachableStates(ref s)) if s == &vec!["orphan".to_owned()]
    ));

    let livelock_toml = r#"
schema = 1
registry = "automaton"
name = "bad_livelock"
initial = "a"
states = ["a", "trap1", "trap2", "done"]
terminals = ["done"]

[[transition]]
from = "a"
event = "finish"
to = "done"
guard = "ok"
obligation_op = "none"
obligation_kind = "none"

[[transition]]
from = "a"
event = "enter_trap"
to = "trap1"
guard = "ok"
obligation_op = "none"
obligation_kind = "none"

[[transition]]
from = "trap1"
event = "ping"
to = "trap2"
guard = "ok"
obligation_op = "none"
obligation_kind = "none"

[[transition]]
from = "trap2"
event = "pong"
to = "trap1"
guard = "ok"
obligation_op = "none"
obligation_kind = "none"
"#;
    assert!(matches!(
        AutomatonTable::load(livelock_toml),
        Err(AutomatonError::DeadEndOrLivelockStates(ref s)) if s == &vec!["trap1".to_owned(), "trap2".to_owned()]
    ));
}

#[test]
fn duplicate_reserve_on_cyclic_automaton_refused_preserving_conservation() {
    let cyclic_reserve = r#"
schema = 1
registry = "automaton"
name = "cyclic_reserve"
initial = "idle"
states = ["idle", "live", "done"]
terminals = ["done"]

[[transition]]
from = "idle"
event = "reserve"
to = "live"
guard = "ok"
obligation_op = "reserve"
obligation_kind = "OB-OAC"

[[transition]]
from = "live"
event = "re_reserve"
to = "live"
guard = "ok"
obligation_op = "reserve"
obligation_kind = "OB-OAC"

[[transition]]
from = "live"
event = "finish"
to = "done"
guard = "ok"
obligation_op = "commit"
obligation_kind = "OB-OAC"
"#;
    let table = AutomatonTable::load(cyclic_reserve).unwrap();
    let mut ledger = ObligationLedger::new();
    let tx1 = ObligationTransition {
        transition_id: "tx-1".into(),
        batch_id: 1,
        obligation_id: "ob-1".into(),
        kind: ObligationKind::ObOac,
        event: "reserve".into(),
        subject: "pipe-a".into(),
        due_label: None,
        evidence_digest: hash(b"e1"),
    };
    assert_eq!(ledger.apply_transition(&table, &tx1).unwrap(), TransitionDisposition::Applied);
    let tx2 = ObligationTransition {
        transition_id: "tx-2".into(),
        batch_id: 2,
        obligation_id: "ob-1".into(),
        kind: ObligationKind::ObOac,
        event: "re_reserve".into(),
        subject: "pipe-a".into(),
        due_label: None,
        evidence_digest: hash(b"e2"),
    };
    assert!(matches!(
        ledger.apply_transition(&table, &tx2),
        Err(ObligationTransitionError::AlreadyReserved { .. })
    ));
    assert!(ledger.verify_conservation().is_ok());
}

#[test]
fn bd_110_petri_conservation_for_ob_ppa_ob_close_ob_ep_and_ob_seal() {
    let catalog = ObligationCatalog::load(OBLIGATIONS_TOML).expect("load obligations.toml");
    let ob_close_row = catalog.get(ObligationKind::ObClose).expect("OB-CLOSE row");
    assert_eq!(ob_close_row.automaton, "close");
    assert_eq!(ob_close_row.refusal_code, 102);
    let ob_ep_row = catalog.get(ObligationKind::ObEp).expect("OB-EP row");
    assert_eq!(ob_ep_row.automaton, "episode");

    let close_table = AutomatonTable::load(AUTOMATA_TOMLS[4].1).expect("close.toml");
    let ep_table = AutomatonTable::load(AUTOMATA_TOMLS[3].1).expect("episode.toml");
    let mut ledger = ObligationLedger::new();
    let mut seq = 1u64;

    // Property sweep: 40 deterministic interleaved lifecycles across OB-PPA, OB-CLOSE, OB-EP, OB-SEAL.
    let mut rng: u64 = 0xBD11_0A07_05EA_1001;
    let mut next_rand = || {
        rng = rng.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        rng
    };

    for idx in 0..40u64 {
        let mode = next_rand() % 3; // 0 = commit, 1 = abort/withhold, 2 = stay live

        // 1. OB-PPA hook (CELL-MEAS)
        let ppa_id = format!("ob-ppa-{idx}");
        m1_hooks::reserve_ob_ppa(
            &mut ledger,
            format!("tx-ppa-res-{idx}"),
            seq,
            &ppa_id,
            format!("pt_01:2026-01:v{}", idx + 1),
            hash(ppa_id.as_bytes()),
        )
        .unwrap();
        seq += 1;
        if mode != 2 {
            m1_hooks::resolve_ob_ppa(
                &mut ledger,
                format!("tx-ppa-end-{idx}"),
                seq,
                &ppa_id,
                format!("pt_01:2026-01:v{}", idx + 1),
                mode == 0,
                hash(format!("{ppa_id}:end").as_bytes()),
            )
            .unwrap();
            seq += 1;
            // Duplicate resolution must fail without breaking conservation.
            assert!(
                m1_hooks::resolve_ob_ppa(
                    &mut ledger,
                    format!("tx-ppa-dup-{idx}"),
                    seq,
                    &ppa_id,
                    format!("pt_01:2026-01:v{}", idx + 1),
                    true,
                    hash(format!("{ppa_id}:dup").as_bytes()),
                )
                .is_err()
            );
        }

        // 2. OB-CLOSE on close.toml (CELL-MEAS)
        let close_id = format!("ob-close-{idx}");
        ledger
            .apply_transition(
                &close_table,
                &ObligationTransition {
                    transition_id: format!("tx-cl-prov-{idx}"),
                    batch_id: seq,
                    obligation_id: close_id.clone(),
                    kind: ObligationKind::ObClose,
                    event: "close_provisional".into(),
                    subject: format!("2026-{:02}", (idx % 12) + 1),
                    due_label: None,
                    evidence_digest: hash(close_id.as_bytes()),
                },
            )
            .unwrap();
        seq += 1;
        if mode == 0 {
            ledger
                .apply_transition(
                    &close_table,
                    &ObligationTransition {
                        transition_id: format!("tx-cl-fin-{idx}"),
                        batch_id: seq,
                        obligation_id: close_id.clone(),
                        kind: ObligationKind::ObClose,
                        event: "finalize".into(),
                        subject: format!("2026-{:02}", (idx % 12) + 1),
                        due_label: None,
                        evidence_digest: hash(format!("{close_id}:fin").as_bytes()),
                    },
                )
                .unwrap();
            seq += 1;
        } else if mode == 1 {
            ledger
                .apply_transition(
                    &close_table,
                    &ObligationTransition {
                        transition_id: format!("tx-cl-ppa-{idx}"),
                        batch_id: seq,
                        obligation_id: close_id.clone(),
                        kind: ObligationKind::ObClose,
                        event: "apply_ppa".into(),
                        subject: format!("2026-{:02}", (idx % 12) + 1),
                        due_label: None,
                        evidence_digest: hash(format!("{close_id}:ppa").as_bytes()),
                    },
                )
                .unwrap();
            seq += 1;
            ledger
                .apply_transition(
                    &close_table,
                    &ObligationTransition {
                        transition_id: format!("tx-cl-wh-{idx}"),
                        batch_id: seq,
                        obligation_id: close_id.clone(),
                        kind: ObligationKind::ObClose,
                        event: "withhold".into(),
                        subject: format!("2026-{:02}", (idx % 12) + 1),
                        due_label: None,
                        evidence_digest: hash(format!("{close_id}:wh").as_bytes()),
                    },
                )
                .unwrap();
            seq += 1;
        }

        // 3. OB-EP on episode.toml (CELL-EP)
        let ep_id = format!("ob-ep-{idx}");
        ledger
            .apply_transition(
                &ep_table,
                &ObligationTransition {
                    transition_id: format!("tx-ep-start-{idx}"),
                    batch_id: seq,
                    obligation_id: ep_id.clone(),
                    kind: ObligationKind::ObEp,
                    event: "start".into(),
                    subject: format!("ep_{idx:016}"),
                    due_label: None,
                    evidence_digest: hash(ep_id.as_bytes()),
                },
            )
            .unwrap();
        seq += 1;
        if mode == 0 {
            ledger
                .apply_transition(
                    &ep_table,
                    &ObligationTransition {
                        transition_id: format!("tx-ep-close-{idx}"),
                        batch_id: seq,
                        obligation_id: ep_id.clone(),
                        kind: ObligationKind::ObEp,
                        event: "close".into(),
                        subject: format!("ep_{idx:016}"),
                        due_label: None,
                        evidence_digest: hash(format!("{ep_id}:root").as_bytes()),
                    },
                )
                .unwrap();
            seq += 1;
        } else if mode == 1 {
            ledger
                .apply_transition(
                    &ep_table,
                    &ObligationTransition {
                        transition_id: format!("tx-ep-chk-{idx}"),
                        batch_id: seq,
                        obligation_id: ep_id.clone(),
                        kind: ObligationKind::ObEp,
                        event: "checkpoint".into(),
                        subject: format!("ep_{idx:016}"),
                        due_label: None,
                        evidence_digest: hash(format!("{ep_id}:chk").as_bytes()),
                    },
                )
                .unwrap();
            seq += 1;
            ledger
                .apply_transition(
                    &ep_table,
                    &ObligationTransition {
                        transition_id: format!("tx-ep-abort-{idx}"),
                        batch_id: seq,
                        obligation_id: ep_id.clone(),
                        kind: ObligationKind::ObEp,
                        event: "abort".into(),
                        subject: format!("ep_{idx:016}"),
                        due_label: None,
                        evidence_digest: hash(format!("{ep_id}:abort").as_bytes()),
                    },
                )
                .unwrap();
            seq += 1;
        }

        // 4. OB-SEAL hook (CELL-EP bundle root staging)
        let seal_id = format!("ob-seal-{idx}");
        m1_hooks::reserve_ob_seal(
            &mut ledger,
            format!("tx-seal-stage-{idx}"),
            seq,
            &seal_id,
            format!("ep_{idx:016}"),
            hash(seal_id.as_bytes()),
        )
        .unwrap();
        seq += 1;
        if mode != 2 {
            m1_hooks::resolve_ob_seal(
                &mut ledger,
                format!("tx-seal-end-{idx}"),
                seq,
                &seal_id,
                format!("ep_{idx:016}"),
                mode == 0,
                hash(format!("{seal_id}:end").as_bytes()),
            )
            .unwrap();
            seq += 1;
        }

        // Exact Petri P-invariant conservation MUST hold after EVERY single iteration!
        let summary = ledger.verify_conservation().expect("Petri conservation holds");
        for kind in [
            ObligationKind::ObPpa,
            ObligationKind::ObClose,
            ObligationKind::ObEp,
            ObligationKind::ObSeal,
        ] {
            let c = summary.by_kind[&kind];
            assert_eq!(c.reserved, idx + 1);
            assert!(c.is_conserved());
        }
    }
}
