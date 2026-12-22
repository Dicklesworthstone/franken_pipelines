use super::*;

const DATA: &str = include_str!("../../../../fixtures/gym/approval/reviewers.json");

fn fixture() -> Fixture {
    Fixture::parse(DATA.as_bytes()).unwrap()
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
fn all_personas_scoped_demand_latency_capacity_and_fatigue() {
    let mut f = fixture();
    let a = authority(&f);
    assert_eq!(f.roster().count(), 7);
    for (member, expected) in [
        ("court-1", Decision::Ask),
        ("court-2", Decision::Ask),
        ("court-3", Decision::Approve),
        ("court-4", Decision::Ask),
        ("court-6", Decision::Ask),
    ] {
        f.cases.get_mut("renewal-1").unwrap().members = BTreeSet::from([member.to_owned()]);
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
        let mut f = fixture();
        let r = f.roster.get_mut("court-2").unwrap();
        match mode {
            "hours" => r.shift_end = 6,
            "oq" => r.qualified.clear(),
            _ => r.law.fatigue_interval = 6,
        }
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
    let mut f = fixture();
    f.cases.get_mut("renewal-1").unwrap().members = BTreeSet::from(["court-5".to_string()]);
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
        Err(Error::Budget)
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
