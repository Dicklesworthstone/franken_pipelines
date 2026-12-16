use fpline_authz::{
    Mode, RoleKind, WorldId,
    effect::{Effect, Error, Event, Phase, step},
};
use fpline_core::hash::hash;

#[test]
fn gym_table_has_no_extra_edges() {
    use Event::*;
    use Phase::*;
    let all = [
        Draft,
        Prepared,
        Held,
        InfoRequested,
        Rejected,
        Remediated,
        Superseded,
        Released,
        Dispatched,
        Indeterminate,
        Receipted,
        Reconciled,
        ConfirmedNotApplied,
        RegisteredForecast,
        AnalysisOnly,
        Resolved,
        Withdrawn,
        Refused,
        Expired,
    ];
    let events = [
        Prepare,
        Hold,
        ReviewDue,
        Ask,
        Reject,
        Answer,
        Remediate,
        RecordRelease,
        Deliver,
        Acknowledge,
        DeliveryUnknown,
        ProbeUnknown,
        ProbeApplied,
        ProbeNotApplied,
        Reconcile,
        RegisterForecast,
        NoTarget,
        Resolve,
        Withdraw,
        Refuse,
        Expire,
    ];
    let mut transitions = vec![
        (Draft, Prepare, Prepared),
        (Prepared, Hold, Held),
        (Held, ReviewDue, Prepared),
        (Prepared, Ask, InfoRequested),
        (Held, Ask, InfoRequested),
        (InfoRequested, Answer, Superseded),
        (Rejected, Remediate, Remediated),
        (Prepared, RecordRelease, Released),
        (Released, Deliver, Dispatched),
        (Dispatched, Acknowledge, Receipted),
        (Dispatched, DeliveryUnknown, Indeterminate),
        (Released, DeliveryUnknown, Indeterminate),
        (Indeterminate, ProbeUnknown, Indeterminate),
        (Indeterminate, ProbeApplied, Receipted),
        (Indeterminate, ProbeNotApplied, ConfirmedNotApplied),
        (Receipted, Reconcile, Reconciled),
    ];
    for p in [Prepared, Held, InfoRequested] {
        transitions.extend([
            (p, Reject, Rejected),
            (p, Withdraw, Withdrawn),
            (p, Refuse, Refused),
            (p, Expire, Expired),
        ]);
    }
    for from in all {
        for event in events {
            let expected = transitions
                .iter()
                .find_map(|&(x, e, y)| (x == from && e == event).then_some(y));
            let result = step(Mode::Gym, from, event);
            assert_eq!(result.ok(), expected, "{from:?} {event:?}");
            if let Err(err) = result {
                let shadow = matches!(from, RegisteredForecast | AnalysisOnly | Resolved)
                    || matches!(event, RegisterForecast | NoTarget | Resolve);
                assert_eq!(err.code(), if shadow { 305 } else { 561 });
            }
        }
    }
}
#[test]
fn shadow_edges_in_table() {
    use Event::*;
    use Phase::*;
    for (e, p) in [
        (RegisterForecast, RegisteredForecast),
        (NoTarget, AnalysisOnly),
    ] {
        assert_eq!(step(Mode::Shadow, Prepared, e), Ok(p));
        assert_eq!(step(Mode::Live, Prepared, e), Err(Error::WrongWorld));
    }
    assert_eq!(
        step(Mode::Shadow, RegisteredForecast, Resolve),
        Ok(Resolved)
    );
    for p in [
        Draft,
        Prepared,
        RegisteredForecast,
        Resolved,
        AnalysisOnly,
        Withdrawn,
        Refused,
        Expired,
    ] {
        assert_eq!(step(Mode::Shadow, p, RecordRelease), Err(Error::WrongWorld));
    }
    assert_eq!(step(Mode::Live, Prepared, Hold), Err(Error::WrongWorld));
}
fn gym() -> WorldId {
    WorldId::parse("sim.w7kq2ma.3e81c0d9").unwrap()
}
fn sample() -> Effect {
    Effect::prepare(
        &gym(),
        RoleKind::BillingIssuer,
        "op",
        "bill",
        hash(b"close"),
        hash(b"request"),
    )
    .unwrap()
}
#[test]
fn world_role_principal_key_body_and_request_bind_independently() {
    let other = WorldId::parse("sim.w7kq2ma.3e81c0d8").unwrap();
    let a = sample();
    let role = RoleKind::BillingIssuer;
    for (w, r, p, k, b, q) in [
        (other.clone(), role, "op", "bill", "close", "request"),
        (
            gym(),
            RoleKind::TrackerFiler,
            "op",
            "bill",
            "close",
            "request",
        ),
        (gym(), role, "o", "pbill", "close", "request"),
        (gym(), role, "op", "bill2", "close", "request"),
        (gym(), role, "op", "bill", "new", "request"),
        (gym(), role, "op", "bill", "close", "request2"),
    ] {
        let b = Effect::prepare(&w, r, p, k, hash(b.as_bytes()), hash(q.as_bytes())).unwrap();
        assert_ne!(a.digest(), b.digest());
        assert_ne!(a.id(), b.id());
    }
    let mut b = sample();
    assert_eq!(a, b);
    assert_eq!(
        b.apply_record(&other, a.digest(), Event::Withdraw),
        Err(Error::WrongWorld)
    );
    assert_eq!(
        b.apply_record(
            &gym(),
            fpline_core::EffectDigest::of(b"old"),
            Event::Withdraw
        ),
        Err(Error::Stale)
    );
    assert_eq!(a, b);
}
#[test]
fn one_winner_per_decision_and_no_replacement_dispatch_on_repair() {
    use Event::*;
    for (first, second) in [
        (Withdraw, RecordRelease),
        (RecordRelease, Withdraw),
        (Withdraw, Withdraw),
    ] {
        let mut e = sample();
        e.apply_record(&gym(), e.digest(), first).unwrap();
        let accepted = e.clone();
        assert_eq!(
            e.apply_record(&gym(), e.digest(), second),
            Err(Error::Stale)
        );
        assert_eq!(e, accepted);
    }
    let mut e = sample();
    for event in [Hold, Ask, Answer] {
        e.apply_record(&gym(), e.digest(), event).unwrap();
    }
    assert_eq!(
        e.apply_record(&gym(), e.digest(), Answer),
        Err(Error::Stale)
    );
    assert_eq!(e.phase(), Phase::Superseded);
    let mut e = sample();
    let id = e.id();
    for event in [
        RecordRelease,
        Deliver,
        DeliveryUnknown,
        ProbeUnknown,
        ProbeApplied,
        Reconcile,
    ] {
        e.apply_record(&gym(), e.digest(), event).unwrap();
        assert_eq!(e.id(), id);
    }
    assert_eq!(e.phase(), Phase::Reconciled);
    assert_eq!(
        e.apply_record(&gym(), e.digest(), Deliver),
        Err(Error::Stale)
    );
}
