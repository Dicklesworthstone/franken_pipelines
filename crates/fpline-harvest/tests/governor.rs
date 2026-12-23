//! Pure governor tests execute real state transitions and recovery codecs.
//! Synthetic source-policy fixtures do not authorize collection from real sites.
mod source_common;
use source_common::{Fixture, at, digest, refusal, visible};
use fpline_core::{Digest, hash::hash};
use fpline_harvest::{CeaseNotice, SourceOperation};
use fpline_harvest::governor::*;
use fpline_time::{Instant, TimeInterval};

fn t(n: i64) -> Instant { Instant::from_unix_seconds(n) }
fn config(hosts: &[(&str, HostClass)]) -> GovernorConfig {
    GovernorConfig::new(hosts.iter().map(|(host, class)| HostConfig {
        host: (*host).into(), class: *class, initial_backoff_seconds: 2, maximum_backoff_seconds: 16,
    }).collect(), hash(b"recorded synthetic governor seed")).unwrap()
}
fn basic() -> Governor { Governor::new(config(&[("example.invalid", HostClass::FederalBulk)]), t(0)) }
fn request(n: u64, feed: &str) -> BudgetRequest {
    BudgetRequest { request_id: hash(&n.to_le_bytes()), binding: hash(b"synthetic request binding"),
        endpoint: "https://example.invalid/feed".into(), feed: feed.into(), pipeline_day: None }
}
fn finish(g: &mut Governor, r: &BudgetReservation, n: i64) {
    g.complete(r, TransportOutcome::Http(200), None, t(n)).unwrap();
}
fn refused_at(result: Result<BudgetReservation, GovernorError>) -> Instant {
    match result.unwrap_err() {
        GovernorError::HostBudgetExceeded { retry_at } => retry_at,
        other => panic!("unexpected budget refusal {other:?}"),
    }
}

#[test]
fn exact_fractional_refill_burst_and_saturation() {
    let mut g = basic();
    let a = g.reserve(request(1, "a"), t(0)).unwrap();
    let b = g.reserve(request(2, "b"), t(0)).unwrap();
    let before = g.checkpoint().unwrap();
    assert_eq!(refused_at(g.reserve(request(3, "c"), t(0))), t(2));
    assert_eq!(refused_at(g.reserve(request(3, "c"), t(1))), t(2));
    assert_eq!(g.checkpoint().unwrap(), before, "waiting checks cannot spend or rewrite time");
    let c = g.reserve(request(3, "c"), t(2)).unwrap();
    assert_eq!(g.host_state("example.invalid").unwrap().credits, 0);
    for r in [&a, &b, &c] { finish(&mut g, r, 2); }
    let d = g.reserve(request(4, "d"), t(1000)).unwrap();
    assert_eq!(g.host_state("example.invalid").unwrap().credits, 2);
    finish(&mut g, &d, 1000);
}

#[test]
fn schemes_ports_paths_and_workers_share_one_host_budget() {
    let mut g = basic();
    let first = g.reserve(request(1, "worker.one"), t(0)).unwrap();
    let mut second = request(2, "worker.two");
    second.endpoint = "http://example.invalid:8080/elsewhere".into();
    let second = g.reserve(second, t(0)).unwrap();
    let mut third = request(3, "worker.three");
    third.endpoint = "https://example.invalid:8443/another".into();
    assert_eq!(refused_at(g.reserve(third, t(0))), t(2));
    finish(&mut g, &first, 0);
    finish(&mut g, &second, 0);
    assert_eq!(refused_at(g.reserve(request(4, "four"), t(0))), t(2));
}

#[test]
fn one_requester_per_feed_survives_checkpoint_and_completion_is_exactly_once() {
    let cfg = config(&[("example.invalid", HostClass::FederalBulk), ("other.invalid", HostClass::FederalBulk)]);
    let mut g = Governor::new(cfg.clone(), t(0));
    let first = g.reserve(request(1, "one.feed"), t(0)).unwrap();
    let bytes = g.checkpoint().unwrap();
    let mut restored = Governor::restore(cfg, &bytes).unwrap();
    assert_eq!(restored.pending(first.request_id()), Some(&first));
    let mut concurrent = request(2, "one.feed");
    concurrent.endpoint = "https://other.invalid/data".into();
    assert_eq!(restored.reserve(concurrent.clone(), t(0)), Err(GovernorError::FeedBusy));
    assert_eq!(restored.reserve(request(1, "different.feed"), t(0)), Err(GovernorError::AlreadyReserved));
    finish(&mut restored, &first, 0);
    let finished = restored.checkpoint().unwrap();
    assert!(restored.completed(first.request_id()));
    assert_eq!(restored.complete(&first, TransportOutcome::Http(304), None, t(0)),
        Err(GovernorError::UnknownReservation));
    assert_eq!(restored.checkpoint().unwrap(), finished);
    assert_eq!(restored.reserve(request(1, "different.feed"), t(0)), Err(GovernorError::AlreadyReserved));
    assert!(restored.reserve(concurrent, t(0)).is_ok());
}

#[test]
fn six_failures_pause_and_seeded_backoff_replays_bit_for_bit() {
    let mut g = basic();
    let mut twin = basic();
    let mut now = 0;
    for n in 1..=6 {
        let a = g.reserve(request(n, "one.feed"), t(now)).unwrap();
        let b = twin.reserve(request(n, "one.feed"), t(now)).unwrap();
        let outcome = g.complete(&a, TransportOutcome::Http(503), None, t(now)).unwrap();
        assert_eq!(outcome, twin.complete(&b, TransportOutcome::Http(503), None, t(now)).unwrap());
        assert_eq!(outcome.consecutive_failures, n as u32);
        assert_eq!(outcome.pause_alert, n == 6);
        let wait = outcome.cooldown_until.unwrap().unix_seconds() - now;
        let base = (2_i64 * (1_i64 << n)).min(16);
        assert!((base / 2..=base * 3 / 2).contains(&wait));
        if n == 6 {
            assert_eq!(outcome.paused_until, Some(t(now + 86_400)));
            assert_eq!(refused_at(g.reserve(request(7, "one.feed"), t(now))), t(now + 86_400));
        }
        assert_eq!(g.checkpoint().unwrap(), twin.checkpoint().unwrap());
        now = outcome.cooldown_until.unwrap().unix_seconds();
    }
}

#[test]
fn retry_after_dominates_jitter_and_a_second_success_never_erases_it() {
    let mut g = basic();
    let first = g.reserve(request(1, "a"), t(0)).unwrap();
    let second = g.reserve(request(2, "b"), t(0)).unwrap();
    let failed = g.complete(&first, TransportOutcome::Http(429), Some("172800"), t(0)).unwrap();
    assert_eq!(failed.cooldown_until, Some(t(172800)));
    let health = g.complete(&second, TransportOutcome::Http(304), None, t(0)).unwrap();
    assert_eq!(health.consecutive_failures, 0);
    assert_eq!(health.cooldown_until, Some(t(172800)));
    assert_eq!(refused_at(g.reserve(request(3, "c"), t(100))), t(172800));
    let recovered = Governor::restore(g.config().clone(), &g.checkpoint().unwrap()).unwrap();
    assert_eq!(g, recovered);
}

#[test]
fn delta_seconds_and_all_http_date_forms_have_one_exact_deadline() {
    let now = Instant::from_unix_seconds(784_111_700);
    let expected = Instant::from_unix_seconds(784_111_777);
    for header in ["77", "Sun, 06 Nov 1994 08:49:37 GMT",
        "Sunday, 06-Nov-94 08:49:37 GMT", "Sun Nov  6 08:49:37 1994"] {
        assert_eq!(retry_after_deadline(header, now), Ok(expected), "{header}");
    }
    assert_eq!(retry_after_deadline("0", now), Ok(now));
    assert_eq!(retry_after_deadline("Sun, 06 Nov 1994 08:49:37 GMT", expected.checked_add_seconds(20).unwrap()),
        Ok(expected.checked_add_seconds(20).unwrap()));
    for invalid in ["-1", "+2", "1.5", "garbage", "Mon, 06 Nov 1994 08:49:37 GMT",
        "Sun, 06 Nov 1994 08:49:37 PST", "1\r\nX: y", "Sun, 31 Feb 1994 08:49:37 GMT"] {
        assert!(retry_after_deadline(invalid, now).is_err(), "{invalid}");
    }
}

/// RFC 9110 section 5.6.7: a two-digit year counts as the past century only when the whole timestamp
/// would be more than 50 years ahead. Weekdays and instants were computed with Python's calendar.
#[test]
fn a_two_digit_year_moves_back_a_century_only_past_fifty_years_ahead() {
    let now = Instant::from_unix_seconds(1_767_225_600); // 2026-01-01T00:00:00Z
    // 2076-12-15 is a Tuesday and more than 50 years ahead, so this Wednesday is 1976-12-15, in the past.
    assert_eq!(retry_after_deadline("Wednesday, 15-Dec-76 08:49:37 GMT", now), Ok(now));
    // Exactly 50 years ahead is not more than 50: 2076-01-01T00:00:00Z, a Wednesday.
    assert_eq!(retry_after_deadline("Wednesday, 01-Jan-76 00:00:00 GMT", now),
        Ok(Instant::from_unix_seconds(3_345_062_400)));
    // One second later is more than 50 years ahead: 1976-01-01T00:00:01Z, a Thursday, in the past.
    assert_eq!(retry_after_deadline("Thursday, 01-Jan-76 00:00:01 GMT", now), Ok(now));
    // So the weekday of 2076-01-01 no longer fits that second.
    assert!(retry_after_deadline("Wednesday, 01-Jan-76 00:00:01 GMT", now).is_err());
    // Within 50 years the current century stands: 2075-12-31T23:59:59Z, a Tuesday.
    assert_eq!(retry_after_deadline("Tuesday, 31-Dec-75 23:59:59 GMT", now),
        Ok(Instant::from_unix_seconds(3_345_062_399)));
}

#[test]
fn invalid_time_headers_and_overflow_leave_the_entire_transition_untouched() {
    let mut g = basic();
    let r = g.reserve(request(1, "a"), t(2)).unwrap();
    let before = g.checkpoint().unwrap();
    assert_eq!(g.reserve(request(2, "b"), t(1)), Err(GovernorError::ClockReversed));
    assert!(g.complete(&r, TransportOutcome::Http(429), Some("not-a-date"), t(2)).is_err());
    assert!(g.complete(&r, TransportOutcome::Http(100), None, t(2)).is_err());
    assert_eq!(g.checkpoint().unwrap(), before);
    let cfg = config(&[("example.invalid", HostClass::FederalBulk)]);
    let mut late = Governor::new(cfg, t(i64::MAX));
    let r = late.reserve(request(7, "late"), t(i64::MAX)).unwrap();
    let before = late.checkpoint().unwrap();
    assert_eq!(late.complete(&r, TransportOutcome::Http(503), None, t(i64::MAX)), Err(GovernorError::Overflow));
    assert_eq!(late.checkpoint().unwrap(), before);
}

#[test]
fn checkpoint_rejects_truncation_corruption_trailing_data_and_configuration_swap() {
    let mut g = basic();
    let r = g.reserve(request(1, "a"), t(0)).unwrap();
    g.complete(&r, TransportOutcome::Http(503), Some("40"), t(0)).unwrap();
    let bytes = g.checkpoint().unwrap();
    for length in 0..bytes.len() {
        assert!(Governor::restore(g.config().clone(), &bytes[..length]).is_err());
    }
    for index in 0..bytes.len() {
        let mut corrupt = bytes.clone(); corrupt[index] ^= 1;
        assert!(Governor::restore(g.config().clone(), &corrupt).is_err());
    }
    let mut extra = bytes.clone(); extra.push(0);
    assert!(Governor::restore(g.config().clone(), &extra).is_err());
    let changed = GovernorConfig::new(vec![HostConfig { host: "example.invalid".into(),
        class: HostClass::FederalBulk, initial_backoff_seconds: 2, maximum_backoff_seconds: 17 }],
        hash(b"recorded synthetic governor seed")).unwrap();
    assert_eq!(Governor::restore(changed, &bytes), Err(GovernorError::ConfigurationChanged));
}

#[test]
fn pipeline_sixty_request_day_limit_is_shared_across_hosts_and_restored() {
    let cfg = config(&[("example.invalid", HostClass::Ebb), ("other.invalid", HostClass::Ebb)]);
    let mut g = Governor::new(cfg.clone(), t(0));
    let day = PipelineDay { pipeline: "one.pipeline".into(), calendar: hash(b"admitted calendar"),
        interval: TimeInterval::new(t(0), t(86400)).unwrap() };
    for n in 0..60 {
        let mut req = request(n + 1, "one.feed");
        if n % 2 == 1 { req.endpoint = "https://other.invalid/feed".into(); }
        req.pipeline_day = Some(day.clone());
        let r = g.reserve(req, t(n as i64 * 10)).unwrap();
        finish(&mut g, &r, n as i64 * 10);
    }
    let mut g = Governor::restore(cfg, &g.checkpoint().unwrap()).unwrap();
    let mut denied = request(61, "one.feed"); denied.pipeline_day = Some(day.clone());
    assert_eq!(g.reserve(denied.clone(), t(1000)),
        Err(GovernorError::PipelineBudgetExceeded { retry_at: t(86400) }));
    denied.pipeline_day.as_mut().unwrap().calendar = hash(b"swapped calendar");
    assert_eq!(g.reserve(denied.clone(), t(1000)), Err(GovernorError::InvalidDay));
    denied.pipeline_day = Some(PipelineDay { interval: TimeInterval::new(t(86400), t(172800)).unwrap(), ..day });
    assert!(g.reserve(denied, t(86400)).is_ok());
}

#[test]
fn hundreds_of_worker_interleavings_obey_every_sliding_window_and_restart() {
    let cfg = config(&[("example.invalid", HostClass::FederalBulk)]);
    let mut g = Governor::new(cfg.clone(), t(0));
    let mut admitted = Vec::new();
    for second in 0..100 {
        for worker in 0..5 {
            let request_id = second * 5 + worker + 1;
            if let Ok(r) = g.reserve(request(request_id, &format!("worker.{worker}")), t(second as i64)) {
                admitted.push(second);
                finish(&mut g, &r, second as i64);
            }
        }
        if second % 7 == 0 {
            g = Governor::restore(cfg.clone(), &g.checkpoint().unwrap()).unwrap();
        }
    }
    assert_eq!(admitted.len(), 51);
    for start in 0..100 {
        for end in start..100 {
            let count = admitted.iter().filter(|&&at| start <= at && at <= end).count();
            assert!(count as u64 <= 2 + (end - start) / 2, "window {start}..{end}: {count}");
        }
    }
}

#[test]
fn source_admission_precedes_budget_and_pending_body_rechecks_current_epoch() {
    let mut fixture = Fixture::one();
    let mut g = Governor::new(config(&[("example.invalid", HostClass::FederalBulk)]), at(0));
    let request = fixture.request();
    let dispatch = visible(g.dispatch(&fixture.catalog, &fixture.policy(), &request, digest("request.one"), None,
        &fixture.context()));
    let view = visible(dispatch.revalidate(&fixture.catalog, &fixture.policy(), &fixture.context()));
    assert_eq!(dispatch.reservation().endpoint(), fixture.endpoint());
    assert_eq!(dispatch.reservation().binding(), view.fingerprint);
    fixture.spec.epoch += 1;
    fixture.spec.states[0].cease = Some(CeaseNotice { since: at(0), record: digest("cease") });
    assert_eq!(refusal(dispatch.revalidate(&fixture.catalog, &fixture.policy(), &fixture.context())), 340);
    let before = g.checkpoint().unwrap();
    assert_eq!(refusal(g.dispatch(&fixture.catalog, &fixture.policy(), &request, digest("request.two"), None,
        &fixture.context())), 347);
    assert_eq!(before, g.checkpoint().unwrap(), "revocation cannot spend budget or create a reservation");
}

#[test]
fn download_retry_and_operation_changes_need_fresh_exact_admission() {
    let mut fixture = Fixture::one();
    let mut g = Governor::new(config(&[("example.invalid", HostClass::FederalBulk)]), at(0));
    fixture.request_spec.parameters.insert("year".into(), "2027".into());
    let before = g.checkpoint().unwrap();
    assert_eq!(refusal(g.dispatch(&fixture.catalog, &fixture.policy(), &fixture.request(), digest("offplan"), None,
        &fixture.context())), 344);
    assert_eq!(g.checkpoint().unwrap(), before);
    fixture.request_spec.parameters.insert("year".into(), "2026".into());
    fixture.set_operation(SourceOperation::FitInternal);
    assert!(matches!(g.dispatch(&fixture.catalog, &fixture.policy(), &fixture.request(), digest("wrong-operation"), None,
        &fixture.context()).unwrap(), fpline_claim::Projected::Visible(Err(_))));
    assert_eq!(g.checkpoint().unwrap(), before);
}

#[test]
fn invalid_host_and_zero_attempt_identity_cannot_allocate_a_new_bucket() {
    let mut g = basic();
    let mut request = request(1, "a");
    request.endpoint = "https://unconfigured.invalid/feed".into();
    assert_eq!(g.reserve(request.clone(), t(0)), Err(GovernorError::UnknownHost));
    request.endpoint = "https://example.invalid@unconfigured.invalid/feed".into();
    assert_eq!(g.reserve(request.clone(), t(0)), Err(GovernorError::InvalidEndpoint));
    request.endpoint = "https://example.invalid/feed".into();
    request.request_id = Digest::from_bytes([0; 32]);
    assert_eq!(g.reserve(request, t(0)), Err(GovernorError::InvalidRequest));
    assert_eq!(g, basic());
}

#[test]
fn governor_config_fingerprint_is_stable_and_sensitive_to_semantic_policy_parameters() {
    let mk = |host: &str, class: HostClass, init_s: u32, max_s: u32, seed_label: &str| {
        GovernorConfig::new(
            vec![HostConfig {
                host: host.into(),
                class,
                initial_backoff_seconds: init_s,
                maximum_backoff_seconds: max_s,
            }],
            digest(seed_label),
        )
        .unwrap()
    };
    let a = mk("example.invalid", HostClass::FederalBulk, 2, 16, "seed-a");
    let b = mk("example.invalid", HostClass::FederalBulk, 2, 16, "seed-a");
    assert_eq!(a.fingerprint(), b.fingerprint());
    assert_ne!(a.fingerprint(), mk("example.invalid", HostClass::ELibrary, 2, 16, "seed-a").fingerprint());
    assert_ne!(a.fingerprint(), mk("other.invalid", HostClass::FederalBulk, 2, 16, "seed-a").fingerprint());
    assert_ne!(a.fingerprint(), mk("example.invalid", HostClass::FederalBulk, 3, 16, "seed-a").fingerprint());
    assert_ne!(a.fingerprint(), mk("example.invalid", HostClass::FederalBulk, 2, 32, "seed-a").fingerprint());
    assert_ne!(a.fingerprint(), mk("example.invalid", HostClass::FederalBulk, 2, 16, "seed-b").fingerprint());
    let g = Governor::new(a, t(0));
    let cp = g.checkpoint().unwrap();
    let restored = Governor::restore(b, &cp).expect("identical semantic config restores checkpoint");
    assert_eq!(restored, g);
}
