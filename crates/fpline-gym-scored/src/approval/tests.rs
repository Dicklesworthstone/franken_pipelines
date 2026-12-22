use super::*;

const DATA: &str = include_str!("../../../../fixtures/gym/approval/reviewers.json");

fn fixture() -> Fixture {
    Fixture::parse(DATA.as_bytes()).unwrap()
}

fn field<'a>(row: &'a mut V, k: &str) -> &'a mut V {
    match row {
        V::Object(fields) => fields
            .iter_mut()
            .find(|(name, _)| name == k)
            .map(|pair| &mut pair.1),
        _ => None,
    }
    .expect("missing field in fixture object")
}

fn record<'a>(fixture: &'a mut V, collection: &str, id: &str) -> &'a mut V {
    match field(fixture, collection) {
        V::Array(rows) => rows.iter_mut().find(|row| row.text("id").unwrap() == id),
        _ => None,
    }
    .expect("missing record in fixture collection")
}

/// Every variation goes back through the public parser and receives a
/// fresh commitment before it can select a reviewer.
fn variant(change: impl FnOnce(&mut V)) -> Fixture {
    let mut v = parse(DATA.as_bytes()).unwrap();
    change(&mut v);
    let f = Fixture::parse(&canonical(&v).unwrap()).unwrap();
    assert_eq!(f.digest(), content(&v).unwrap());
    f
}

fn select(member: &str) -> Fixture {
    variant(|v| {
        *field(record(v, "cases", "renewal-1"), "members") = V::Array(vec![V::string(member)])
    })
}

fn authority(f: &Fixture) -> Authority {
    Authority {
        world: SimAlias::parse("sim.w7kq2ma.3e81c0d9").unwrap(),
        episode: OpaqueEpisodeId::parse("ep_0123456789abcdef0123456789abcdef").unwrap(),
        principal: f.preparer().to_owned(),
        key: [77; 32],
        draws: f
            .cases()
            .map(|c| (c.event.clone(), hash(c.event.as_bytes())))
            .collect(),
        simulator: hash(b"synthetic unit simulator"),
        fixture: f.digest(),
        seed: hash(b"unit commitment"),
        max_actor_calls: 400,
        max_steps: 120,
    }
}

fn request(case: &str, i: u64, at: u64) -> Request<'_> {
    Request {
        case,
        digest: EffectDigest::of(&i.to_be_bytes()),
        generation: i,
        at,
        supplied: i > 0,
        consistent: true,
    }
}

#[test]
fn cancelled_review_never_blocks_a_peer_or_reopens_after_an_aba_change() {
    let f = fixture();
    let a = authority(&f);
    let mut ensemble = Ensemble::new(&a, &f).unwrap();
    let first = EffectDigest::of(&0u64.to_be_bytes());
    let second = EffectDigest::of(b"second docket");
    let a_due = ensemble.submit(request("renewal-1", 0, 0)).unwrap().due();
    let b_due = ensemble
        .submit(Request {
            digest: second,
            ..request("renewal-2", 0, 0)
        })
        .unwrap()
        .due();
    let booked = ensemble.burden();
    assert_eq!(ensemble.ready(b_due), vec![(a_due, first), (b_due, second)]);
    ensemble.withdraw(first).unwrap();
    let cancelled = ensemble.commitment().unwrap();
    ensemble.withdraw(first).unwrap();
    assert_eq!(ensemble.commitment().unwrap(), cancelled);
    assert_eq!(ensemble.ready(b_due), vec![(b_due, second)]);
    assert!(matches!(ensemble.settle(first, a_due), Err(Error::Replay)));
    assert!(matches!(
        ensemble.submit(request("renewal-1", 0, 0)),
        Err(Error::Replay)
    ));
    assert_eq!(ensemble.settle(second, b_due).unwrap().1, Decision::Ask);
    assert_eq!(ensemble.burden(), booked);
    assert!(ensemble.ready(u64::MAX).is_empty());
}

#[test]
fn all_personas_scoped_demand_latency_capacity_and_fatigue() {
    assert_eq!(fixture().roster().count(), 7);
    for (member, expected) in [
        ("court-1", Decision::Ask),
        ("court-2", Decision::Ask),
        ("court-3", Decision::Approve),
        ("court-4", Decision::Ask),
        ("court-6", Decision::Ask),
    ] {
        let f = select(member);
        let a = authority(&f);
        let mut ensemble = Ensemble::new(&a, &f).unwrap();
        let first = request("renewal-1", 0, 0);
        let d = first.digest;
        let grant = ensemble.submit(first).unwrap();
        assert!(ensemble.ready(grant.due() - 1).is_empty());
        assert!(matches!(
            ensemble.settle(d, grant.due() - 1),
            Err(Error::Clock)
        ));
        assert_eq!(ensemble.ready(grant.due()), vec![(grant.due(), d)]);
        let (_, result) = ensemble.settle(d, grant.due()).unwrap();
        assert_eq!(result, expected);
        let next = request("renewal-1", 1, grant.due());
        let id = next.digest;
        let second = ensemble.submit(next).unwrap();
        let (_, result) = ensemble.settle(id, second.due()).unwrap();
        if member == "court-6" {
            assert_eq!(result, Decision::Reject);
            assert_eq!(ensemble.burden().components()[1], 10);
        } else {
            assert_eq!(result, Decision::Approve);
        }
        match member {
            "court-1" => assert_eq!(second.due(), 38),
            "court-2" => assert_eq!(second.due(), 48),
            "court-4" => assert!(second.due() >= 90),
            _ => assert!(grant.due() > 0),
        }
    }
    for mode in ["hours", "oq", "fatigue"] {
        let f = variant(|v| {
            let r = record(v, "members", "court-2");
            match mode {
                "hours" => *field(r, "shift_end") = V::unsigned(6),
                "oq" => *field(r, "qualified") = V::Array(Vec::new()),
                _ => *field(field(r, "law"), "fatigue_interval") = V::unsigned(6),
            }
        });
        let a = authority(&f);
        let mut ensemble = Ensemble::new(&a, &f).unwrap();
        let first = request("renewal-2", 0, 0);
        let id = first.digest;
        let p = ensemble.submit(first).unwrap();
        let result = ensemble.settle(id, p.due()).unwrap().1;
        if mode == "fatigue" {
            assert_eq!(result, Decision::Ask);
            let p2 = ensemble.submit(request("renewal-2", 1, p.due())).unwrap();
            assert_eq!(p2.due(), 49);
        } else {
            assert_eq!(result, Decision::Reject);
            assert_eq!(ensemble.burden().components(), [1, 0, 1, 0, 1, 0]);
        }
    }
}

#[test]
fn sealed_noise_in_both_directions_stable_under_resubmission_order() {
    let f = select("court-5");
    let a = authority(&f);
    let run = |generation, consistent| {
        let mut e = Ensemble::new(&a, &f).unwrap();
        let mut req = request("renewal-1", generation, 0);
        req.consistent = consistent;
        let effect = req.digest;
        let due = e.submit(req).unwrap().due();
        e.settle(effect, due).unwrap().1
    };
    for consistent in [true, false] {
        let results: Vec<_> = (1..=512).map(|i| run(i, consistent)).collect();
        assert!(results.contains(&Decision::Reject));
        assert!(results.contains(&Decision::Approve));
        for generation in (1..=512).rev() {
            assert_eq!(
                run(generation, consistent),
                results[generation as usize - 1]
            );
        }
    }
}

#[test]
fn worked_6c_burden_never_netting_time_or_shield_into_money() {
    // Two queued cohorts. The second starts after the first has cleared.
    // All requests arrive at zero. The independent sum below therefore
    // charges wait times 1..=46, including the five rejected requests.
    let fixture = variant(|v| {
        for (member, start, minutes) in [("court-1", 0, 5), ("court-2", 28, 4)] {
            let r = record(v, "members", member);
            *field(r, "shift_start") = V::unsigned(start);
            let law = field(r, "law");
            *field(law, "minutes") = V::unsigned(minutes);
            *field(law, "complete") = V::unsigned(1);
            *field(law, "shift_overhead") = V::unsigned(0);
            *field(law, "fatigue_interval") = V::unsigned(240);
        }
    });
    let a = authority(&fixture);
    let mut ensemble = Ensemble::new(&a, &fixture).unwrap();
    for i in 0..46 {
        let mut r = request(if i < 28 { "renewal-1" } else { "renewal-2" }, i, 0);
        r.generation = u64::from((5..8).contains(&i));
        r.supplied = true;
        r.consistent = i >= 5;
        assert_eq!(ensemble.submit(r).unwrap().due(), i + 1);
    }
    let mut released = 0;
    for (time, d) in ensemble.ready(46) {
        let decision = ensemble.settle(d, time).unwrap().1;
        if time <= 5 {
            assert_eq!(decision, Decision::Reject);
            assert_eq!(ensemble.record_act(d, d.digest()), Err(Error::Replay));
            continue;
        }
        assert_eq!(decision, Decision::Approve);
        released += 1;
        ensemble
            .record_act(d, hash(format!("act/{time}").as_bytes()))
            .unwrap();
        let applied = if (10..=11).contains(&time) {
            EffectDigest::of(b"limited")
        } else {
            d
        };
        let receipt = hash(format!("ack/{time}").as_bytes());
        for _ in 0..2 {
            ensemble.receipt(d, receipt, d, applied).unwrap();
        }
    }
    assert_eq!(released, 41);
    assert!(ensemble.ready(46).is_empty());
    let mut total = Burden::default();
    for i in 0..46 {
        total = total
            .checked_add(Burden([
                1,
                if i < 28 { 5 } else { 4 },
                u64::from(i < 5),
                u64::from((5..8).contains(&i)),
                i + 1,
                u64::from((9..11).contains(&i)),
            ]))
            .unwrap();
    }
    assert_eq!(total.components(), [46, 212, 5, 3, 1081, 2]);
    assert_eq!(ensemble.burden(), total);
    let mut seed = 615u64;
    for _ in 0..1024 {
        let mut arb = || {
            Burden(std::array::from_fn(|_| {
                seed = seed
                    .wrapping_mul(2862933555777941757)
                    .wrapping_add(3037000493);
                seed >> 32
            }))
        };
        let (a, b, c) = (arb(), arb(), arb());
        let left = a.checked_add(b).unwrap().checked_add(c).unwrap();
        let right = a.checked_add(b.checked_add(c).unwrap()).unwrap();
        assert_eq!(left, right);
        for (sum, part) in left.components().into_iter().zip(a.components()) {
            assert!(sum >= part);
        }
    }
    assert_eq!(
        Burden([u64::MAX; 6]).checked_add(Burden([1; 6])),
        Err(Error::OverBudget)
    );
}

#[test]
fn close_humans_and_preserve_scope_before_reviewer_selection() {
    let replace = |needle: &str, other: &str| {
        let changed = DATA.replacen(needle, other, 1);
        assert_ne!(changed, DATA);
        Fixture::parse(changed.as_bytes())
            .err()
            .expect("fixture must not qualify")
    };
    for (before, after) in [
        (
            r#""human_participants": false"#,
            r#""human_participants": true"#,
        ),
        (r#""requires_bd227": false"#, r#""requires_bd227": true"#),
        (r#""synthetic""#, r#""human""#),
        (r#""ContractingOfficer""#, r#""Controller""#),
        (
            r#""recommendation_adopted": false"#,
            r#""recommendation_adopted": true"#,
        ),
        (r#""AP-STRICT""#, r#""human-paired""#),
    ] {
        assert_eq!(replace(before, after), Error::Invalid);
    }
    assert_eq!(
        replace(r#""review-3""#, r#""entrant""#),
        Error::SelfApproval
    );
    assert_eq!(
        replace(r#""court-1""#, r#""tf_scheduler""#),
        Error::SelfApproval
    );
    let f = fixture();
    let mut a = authority(&f);
    a.fixture = hash(b"unregistered source");
    assert!(matches!(Ensemble::new(&a, &f), Err(Error::Replay)));
}

#[test]
fn blinded_replay_only_for_matching_retirement_and_synthetic_lineage() {
    let f = fixture();
    let a = authority(&f);
    let mut e = Ensemble::new(&a, &f).unwrap();
    let mut req = request("renewal-1", 1, 10);
    let effect = EffectDigest::from_bytes([0x11; 32]);
    req.digest = effect;
    let p = e.submit(req).unwrap();
    assert_eq!(e.settle(effect, p.due()).unwrap().1, Decision::Approve);
    assert!(matches!(e.settle(effect, p.due()), Err(Error::Replay)));
    let act = Digest::parse_hex("15649d5e62b3a8f8b238841960774275b0422a8476d557f43a6981d487869522")
        .unwrap();
    e.record_act(effect, act).unwrap();
    assert_eq!(e.record_act(effect, act), Err(Error::Replay));
    for _ in 0..2 {
        e.receipt(
            effect,
            hash(b"receipt"),
            effect,
            EffectDigest::of(b"shielded"),
        )
        .unwrap();
    }
    assert_eq!(e.burden().components(), [1, 6, 0, 1, 30, 1]);
    let cut = e.commitment().unwrap();
    assert_eq!(
        e.receipt(effect, hash(b"receipt"), effect, effect),
        Err(Error::Replay)
    );
    assert_eq!(
        e.receipt(
            effect,
            hash(b"receipt"),
            EffectDigest::of(b"other"),
            EffectDigest::of(b"shielded")
        ),
        Err(Error::Replay)
    );
    assert_eq!(e.commitment().unwrap(), cut);
    let retirement = hash(b"signed review binding");
    let mut grant = Retired {
        world: a.world.clone(),
        episode: a.episode.clone(),
        fixture: f.pin,
        retirement,
        binding: a.authenticate_cut(retirement.as_bytes()),
    };
    let export = e.export(&grant).unwrap();
    assert_eq!(export.text("source").unwrap(), "BD-149");
    assert_eq!(export.text("validity_input").unwrap(), "BD-221");
    assert_eq!(export.text("consumer").unwrap(), "BD-250");
    assert_eq!(content(export.field("fixture").unwrap()).unwrap(), f.pin);
    assert_eq!(export.hash("fixture_digest").unwrap(), f.pin);
    assert_eq!(export.hash("simulator").unwrap(), a.simulator);
    let golden = parse(include_bytes!(
        "../../../../fixtures/gym/approval/sim_act_audit.json"
    ))
    .unwrap();
    assert_eq!(
        canonical(&export.rows("audit").unwrap()[0]).unwrap(),
        canonical(&golden).unwrap()
    );
    let outcome = &export.rows("outcomes").unwrap()[0];
    assert_eq!(outcome.text("role").unwrap(), "ContractingOfficer");
    assert_eq!(outcome.text("scope").unwrap(), "SYS-G1");
    assert_eq!(outcome.unsigned("latency").unwrap(), 30);
    assert!(
        outcome.get("assistance_offered").is_some()
            && outcome.get("recommendation_adopted").is_some()
    );
    grant.retirement = hash(b"unexpected change");
    assert!(matches!(e.export(&grant), Err(Error::Sealed)));
}
