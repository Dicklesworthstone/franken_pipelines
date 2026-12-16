use fpline_claim::{Finality, Freshness, ScopeId, StaleReason};
use fpline_core::{ClaimId, WorldId, hash::hash};
use fpline_tariff::correction::*;
use fpline_time::{Instant, ProductionMonth};

fn ts(s: i64) -> Instant {
    Instant::from_unix_seconds(s)
}
fn pm(s: &str) -> ProductionMonth {
    production_month(s).unwrap()
}
fn march() -> ProductionMonth {
    pm("PM2027-03")
}
fn world() -> WorldId {
    WorldId::parse("sim.w7kq2ma.3e81c0d9").unwrap()
}
fn tariff(b: Boundary) -> SimulationTariff {
    let scope = |s: &str| ScopeId::parse(s).unwrap();
    SimulationTariff {
        transporter: scope("SYS-TEST"),
        tariff: scope("test-tariff"),
        version: scope("v1"),
        clause: scope("test-11.6"),
        from: pm("PM2027-01"),
        until: pm("PM2028-01"),
        terms: Terms {
            submit_months: 6,
            rebuttal_months: 3,
            boundary: b,
        },
    }
}
fn window(b: Boundary) -> CorrectionWindow {
    tariff(b)
        .resolve(&world(), march(), ts(1815238800))
        .unwrap()
}
fn balance<'a>() -> Balance<'a> {
    Balance {
        now: ts(1815238800),
        verified_until: ts(1854021600),
        digest: hash(b"march"),
        superseded_by: None,
        title_balanced: true,
        adjustment_posted: false,
        pending: false,
        disputed: false,
        settlement: None,
    }
}
#[test]
fn window_resolves_shoshone_shape_at_two_explicit_synthetic_boundaries() {
    // No claim of captured or reviewed Shoshone text.
    for (b, submit, end) in [
        (Boundary::Midnight, 1822366800, 1830319200),
        (Boundary::GasDay, 1822399200, 1830351600),
    ] {
        let w = window(b);
        assert_eq!(w.last_submission_day().unwrap().to_string(), "2027-09-30");
        assert_eq!(
            w.deadlines().unwrap(),
            Deadlines {
                submit_before: ts(submit),
                rebuttal_before: ts(end)
            }
        );
        assert_eq!(w.decision(ts(submit - 1)), Decision::Open);
        assert_eq!(w.decision(ts(submit)), Decision::Late);
        assert_eq!(w.decision(ts(submit + 1)), Decision::Late);
    }
}
#[test]
fn window_boundary_unresolved_held() {
    let w = window(Boundary::Unresolved);
    let received = ts(1822384800);
    let [midnight, gas] = w.sensitivities();
    assert!(midnight.submit_before < received && received < gas.submit_before);
    assert_eq!(w.decision(received), Decision::Held);
    assert_eq!(w.last_submission_day(), None);
    assert!(w.deadlines().is_none());
    assert!(w.governing_rule().is_some());
    assert!(!w.close(balance()).unwrap().provisional_close);
}
#[test]
fn window_missing_text_is_assumed() {
    let w = CorrectionWindow::missing_text(march()).unwrap();
    assert!(w.governing_rule().is_none());
    assert_eq!(w.decision(ts(1815238800)), Decision::Held);
    assert_eq!(
        w.sensitivities(),
        window(Boundary::Unresolved).sensitivities()
    );
    assert!(w.close(balance()).unwrap().finality.is_none());
    let operator = WorldId::parse("sho.deplocal.1").unwrap();
    assert_eq!(
        tariff(Boundary::GasDay).resolve(&operator, march(), ts(1815238800)),
        Err(Error::Authority)
    );
}
#[test]
fn window_versioned() {
    let mut old = tariff(Boundary::GasDay);
    let mut new = old.clone();
    old.until = pm("PM2027-07");
    new.from = old.until;
    new.version = ScopeId::parse("v2").unwrap();
    new.terms.submit_months = 1;
    new.terms.rebuttal_months = 0;
    let cut = ts(1835535600);
    assert_eq!(
        new.resolve(&world(), march(), cut),
        Err(Error::InvalidVersion)
    );
    assert_eq!(
        old.resolve(&world(), old.until, cut),
        Err(Error::InvalidVersion)
    );
    let first = old.resolve(&world(), march(), cut).unwrap();
    let second = new.resolve(&world(), old.until, cut).unwrap();
    assert_ne!(first.governing_rule(), second.governing_rule());
    assert_eq!(first.deadlines().unwrap().submit_before, ts(1822399200));
    let later = second.deadlines().unwrap();
    assert_eq!(later.submit_before, ts(1819807200));
    assert_eq!(later.submit_before, later.rebuttal_before);
}
#[test]
fn provisional_not_stale_for_twelve_consecutive_production_months() {
    let t = tariff(Boundary::GasDay);
    for n in 0..12 {
        let month = t.from.month().checked_add_months(n).unwrap();
        let date = start(month.checked_add_months(1).unwrap(), Boundary::GasDay).unwrap();
        let cut = ts(date.unix_seconds() + 10 * 86400);
        let w = t
            .resolve(&world(), ProductionMonth::new(month), cut)
            .unwrap();
        let state = w
            .close(Balance {
                now: cut,
                ..balance()
            })
            .unwrap();
        assert!(state.provisional_close && !state.adjustment_close && !state.final_settlement);
        assert_eq!(state.freshness, Freshness::Current);
        let Some(Finality::Provisional { windows }) = state.finality else {
            panic!("lost provisional close")
        };
        assert_eq!(
            windows.first().unwrap().correction_deadline,
            w.deadlines().unwrap().submit_before
        );
    }
}
#[test]
fn superseded_is_stale_and_historical_query_is_unchanged() {
    let w = window(Boundary::GasDay);
    let original = w.close(balance()).unwrap();
    let by = ClaimId::parse("clm_march_v2").unwrap();
    let old = w
        .close(Balance {
            superseded_by: Some(&by),
            ..balance()
        })
        .unwrap();
    assert!(
        matches!(old.freshness,Freshness::Stale{reasons} if reasons.contains(&StaleReason::Superseded{by}))
    );
    assert!(!old.provisional_close);
    let expired = w
        .close(Balance {
            verified_until: balance().now,
            ..balance()
        })
        .unwrap();
    assert!(
        matches!(expired.freshness,Freshness::Stale{reasons} if reasons.contains(&StaleReason::Expired))
    );
    assert_eq!(original, w.close(balance()).unwrap());
}
#[test]
fn final_only_on_event() {
    let w = window(Boundary::GasDay);
    let after = ts(1835535600);
    let e = SettlementEvent {
        rule: w.governing_rule().unwrap(),
        period: march(),
        at: after,
        balance: balance().digest,
        event: hash(b"settlement"),
    };
    for (disputed, pending, settlement, expected) in [
        (false, false, None, false),
        (true, false, Some(e), false),
        (false, true, Some(e), false),
        (false, false, Some(e), true),
    ] {
        let s = w
            .close(Balance {
                now: after,
                disputed,
                pending,
                settlement,
                adjustment_posted: true,
                ..balance()
            })
            .unwrap();
        assert!(s.adjustment_close);
        assert_eq!(s.final_settlement, expected);
        assert_eq!(matches!(s.finality, Some(Finality::Final { .. })), expected);
    }
    for bad in [
        SettlementEvent {
            balance: hash(b"other"),
            ..e
        },
        SettlementEvent {
            at: ts(1815238800),
            ..e
        },
    ] {
        assert_eq!(
            w.close(Balance {
                now: after,
                settlement: Some(bad),
                ..balance()
            }),
            Err(Error::Authority)
        );
    }
}
#[test]
fn ppa_delta_8c() {
    let q = |n: i128| Quantities {
        measured: n,
        usage_cents: n,
        retained: (n * 12 + 500) / 1000,
        reservation_cents: 620_000_000,
    };
    let m = q(14_880_000);
    let corrected = q((m.measured * 10000 + 5017) / 10035);
    assert_eq!(corrected.measured, 14_828_102);
    assert_eq!(
        corrected.delta_from(m).unwrap(),
        Quantities {
            measured: -51_898,
            usage_cents: -51_898,
            retained: -623,
            reservation_cents: 0
        }
    );
    let mut total = 0;
    let mut fuel = 0;
    let mut prior = m;
    for i in 0..512 {
        let next = q(14_820_000 + (i * 739) % 12041);
        let delta = next.delta_from(prior).unwrap();
        total += delta.measured;
        fuel += delta.retained;
        assert_eq!(total, next.measured - m.measured);
        assert_eq!(fuel, next.retained - m.retained);
        prior = next;
    }
}
