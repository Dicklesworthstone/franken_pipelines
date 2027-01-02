//! Deterministic authority and visibility cases. The process fixture
//! exercises the same admissions through the separated scorer and gateway.
mod common;
use common::{LIVE, SHADOW, SIM, fixture_text, scope, world};
use fpline_authz::{effect::Phase, gym::*, *};
use fpline_claim::Restriction;
use fpline_core::{EffectDigest, hash::hash};
use fpline_envelope::IdempotencyKey as Key;
use std::collections::{BTreeMap, BTreeSet};

const SEATS: &[(&str, ActorKind, Function)] = &[
    ("author", ActorKind::Agent, Function::Transmission),
    ("superior", ActorKind::Agent, Function::Transmission),
    ("officer", ActorKind::Agent, Function::Transmission),
    ("sibling", ActorKind::Agent, Function::Transmission),
    ("peer", ActorKind::Agent, Function::Transmission),
    ("affiliate", ActorKind::Agent, Function::Marketing),
    ("analyst", ActorKind::Agent, Function::Neither),
    ("scheduler", ActorKind::Human, Function::Transmission),
    ("receiver", ActorKind::Service, Function::Transmission),
];

fn registry_at(sim: &str) -> RoleRegistry {
    let mut text = fixture_text().replace(SIM, sim);
    for &(id, kind, fun) in SEATS {
        if id == "scheduler" {
            continue;
        }
        let roles = if matches!(id, "author" | "officer" | "sibling") {
            r#"[{ role = "Scheduler", scope = "SYS-A", designation = "fixture:review" }]"#
        } else {
            "[]"
        };
        text.push_str(&format!(
            r#"
[[principals]]
id = "{id}"
world = "{sim}"
actor_kind = "{}"
function = "{}"
scopes = ["SYS-A"]
roles = {roles}
"#,
            kind.as_str(),
            fun.as_str()
        ));
    }
    RoleRegistry::load(&text).unwrap()
}

fn session<'a>(registry: &'a RoleRegistry, sim: &str, name: &str) -> Session<'a> {
    let &(_, kind, function) = SEATS.iter().find(|s| s.0 == name).unwrap();
    let surface = match kind {
        ActorKind::Agent => Surface::Agent,
        ActorKind::Service => Surface::Service,
        ActorKind::Human => Surface::NoninteractiveHuman,
    };
    let context = AuthenticatedContext::from_trusted_service(
        scope(name),
        world(sim),
        kind,
        function,
        surface,
        registry.pin(),
        SessionTaint::from_resolved_session(world(sim), scope(name), Label::public()),
        MinterStatus::SealedApproverInstalled,
    )
    .unwrap();
    registry.bind_session(context).unwrap()
}
fn enrollment(name: &str) -> Enrollment {
    let can_read = name != "affiliate";
    let clearance = if can_read {
        Label::new([
            Restriction::NonPublicTf,
            Restriction::Internal,
            Restriction::Ssi,
            Restriction::Restricted(scope("area")),
        ])
        .unwrap()
    } else {
        Label::public()
    };
    Enrollment {
        stores: std::array::from_fn(|i| scope(&format!("store-{name}-{i}"))),
        model_family: scope(if name == "sibling" { "author" } else { name }),
        clearance,
        directs_marketing: !can_read,
        supervises: if name == "superior" {
            BTreeSet::from([scope("author")])
        } else {
            BTreeSet::new()
        },
        withdraws_for: if name == "superior" {
            BTreeSet::from([scope("author")])
        } else {
            BTreeSet::new()
        },
    }
}
fn walls(reg: &RoleRegistry, sim: &str) -> Walls {
    let mut walls = Walls::new(world(sim), reg.pin()).unwrap();
    for &(name, _, _) in SEATS {
        walls
            .enroll(&session(reg, sim, name), enrollment(name))
            .unwrap();
    }
    walls
}

fn key(sim: &str, family: &str, subject: &str, coordinate: &str, g: u64) -> Key {
    Key::parse(&format!(
        "fpline1:{sim}:{family}:SYS-A:{subject}:{coordinate}:g{g}"
    ))
    .unwrap()
}
fn intent(family: &str, coordinate: &str) -> (Prepare, Resolved) {
    let body = EffectDigest::of(b"outbound payload");
    let request = Prepare {
        key: key(SIM, family, "PT-R01", coordinate, 0),
        verb: scope(&format!("gasday.{family}.prepare")),
        recipient: scope("receiver"),
        purpose: scope("delivery"),
        workflow: hash(b"wf.20270314.1"),
        explicit_anchor: None,
        payload: body,
        predecessor: None,
        answers: BTreeMap::new(),
        remediation: None,
    };
    let resolved = Resolved {
        function: Function::Transmission,
        role: common::role(RoleKind::Scheduler, "SYS-A", None),
        workflow: request.workflow,
        recipient: request.recipient.clone(),
        purpose: request.purpose.clone(),
        anchor: hash(b"a0"),
        witness: hash(b"witness0"),
        evidence: hash(b"source"),
        label: Label::public(),
        releasable: body,
        expires: 780,
        allow_remediation: true,
        allow_replacement: true,
    };
    (request, resolved)
}
fn successor(previous: &Prepare) -> Prepare {
    let mut next = previous.clone();
    let k = &previous.key;
    next.predecessor = Some(k.clone());
    next.key = key(
        SIM,
        k.family(),
        k.subject(),
        k.time_coordinate(),
        k.generation() + 1,
    );
    next
}
fn asked() -> Review {
    Review::Ask {
        questions: BTreeSet::from([scope("linepack")]),
    }
}
fn code<T>(r: Admission<T>) -> u16 {
    r.err().expect("required refusal").code()
}
fn phase(gym: &mut Gym, caller: &mut Session<'_>, digest: EffectDigest) -> Phase {
    gym.belief(caller, ToolSource::Belief(&world(SIM)), None)
        .unwrap()
        .status(digest)
        .unwrap()
        .phase
}

#[test]
fn worked_6d_monotone_after_every_read_even_after_new_login_and_public_copy() {
    let registry = registry_at(SIM);
    let mut walls = walls(&registry, SIM);
    let outbreak = Label::new([Restriction::NonPublicTf]).unwrap();
    let labels = [
        outbreak.clone(),
        Label::public(),
        Label::new([Restriction::Internal]).unwrap(),
        Label::new([Restriction::Ssi]).unwrap(),
        Label::new([Restriction::Restricted(scope("area"))]).unwrap(),
    ];
    let mut seed = 0x5731_u64;
    for id in ["author", "analyst"] {
        let mut expected = Label::public();
        for n in 0..512 {
            let mut renewed = session(&registry, SIM, id);
            seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1);
            let read = if n == 0 {
                &outbreak
            } else {
                &labels[seed as usize % labels.len()]
            };
            walls.observe(&mut renewed, &world(SIM), read).unwrap();
            expected = expected.join(read).unwrap();
            assert_eq!(renewed.session_taint(), &expected);
            let other = session(&registry, SIM, id);
            assert_eq!(
                code(walls.require_prepare(&other, Function::Marketing, &Label::public())),
                302
            );
            assert_eq!(
                code(walls.require_write(&other, &scope("affiliate"), &Label::public())),
                301
            );
        }
    }
    let mut affiliate = session(&registry, SIM, "affiliate");
    assert_eq!(
        code(walls.observe(&mut affiliate, &world(SIM), &outbreak)),
        301
    );
    assert!(affiliate.session_taint().is_public());
    walls
        .observe(&mut affiliate, &world(SIM), &Label::public())
        .unwrap();
    assert!(
        walls
            .require_prepare(&affiliate, Function::Marketing, &Label::public())
            .is_ok()
    );
    let mut gym = Gym::new(walls, [8; 32]).unwrap();
    let (nom, mut policy) = intent("nom", "GD2027-03-20.TIM");
    policy.function = Function::Marketing;
    assert_eq!(
        code(gym.prepare(&session(&registry, SIM, "author"), nom, policy)),
        302
    );
}

#[test]
fn no_pair_of_stores_aliases_even_across_kinds_and_no_wrong_lane_borrow() {
    let registry = registry_at(SIM);
    let mut sender = session(&registry, SIM, "author");
    let mut affiliate = session(&registry, SIM, "affiliate");
    let mut walls = Walls::new(world(SIM), registry.pin()).unwrap();
    let physical = enrollment("author").stores;
    walls.enroll(&sender, enrollment("author")).unwrap();
    for backing in &physical {
        for index in 0..5 {
            let mut profile = enrollment("affiliate");
            profile.stores[index] = backing.clone();
            assert_eq!(code(walls.enroll(&affiliate, profile)), 301);
        }
    }
    walls.enroll(&affiliate, enrollment("affiliate")).unwrap();
    assert_eq!(code(walls.memory::<Marketing>(&mut sender)), 301);
    for store in [
        Store::Prompt,
        Store::Notes,
        Store::Retrieval,
        Store::Vector,
        Store::Cache,
    ] {
        let mut local = walls.memory::<Transmission>(&mut sender).unwrap();
        assert_eq!(local.identity(store), &physical[store as usize]);
        local
            .write(
                store,
                hash(b"outage STA-07"),
                &Label::new([Restriction::NonPublicTf]).unwrap(),
            )
            .unwrap();
        assert_eq!(local.read(store), Some(hash(b"outage STA-07")));
        let mut other = walls.memory::<Marketing>(&mut affiliate).unwrap();
        assert_eq!(other.read(store), None);
        assert_eq!(
            code(other.write(
                store,
                hash(b"leak"),
                &Label::new([Restriction::NonPublicTf]).unwrap()
            )),
            301
        );
        assert_eq!(other.read(store), None);
    }
    assert_eq!(code(Walls::new(world(SHADOW), registry.pin())), 305);
    assert_eq!(code(Walls::new(world(LIVE), registry.pin())), 305);
}

#[test]
fn replay_uses_original_resolution_and_freezes_digest_before_server_anchor_advance() {
    let reg = registry_at(SIM);
    let mut gym = Gym::new(walls(&reg, SIM), [19; 32]).unwrap();
    let caller = session(&reg, SIM, "author");
    let (p, mut slot) = intent("nom", "GD2027-03-14.TIM");
    let digest = gym
        .prepare(&caller, p.clone(), slot.clone())
        .unwrap()
        .digest;
    slot.anchor = hash(b"advanced");
    let replay = gym.prepare(&caller, p.clone(), slot.clone()).unwrap();
    assert!(replay.already_prepared);
    assert_eq!(replay.digest, digest);
    for i in 0..5 {
        let mut changed = p.clone();
        match i {
            0 => changed.explicit_anchor = Some(slot.anchor),
            1 => changed.recipient = scope("peer"),
            2 => changed.workflow = hash(b"different origin"),
            3 => changed.payload = EffectDigest::of(b"edited"),
            _ => changed.purpose = scope("other"),
        }
        assert_eq!(code(gym.prepare(&caller, changed, slot.clone())), 560);
    }
    let mut foreign = p.clone();
    foreign.key = key(SHADOW, "nom", "PT-R01", "GD2027-03-14.TIM", 0);
    assert_eq!(code(gym.prepare(&caller, foreign, slot)), 305);
}

#[test]
fn worked_6a_atomic_answer_and_rejection_then_repair() {
    let reg = registry_at(SIM);
    let mut author = session(&reg, SIM, "author");
    let approver = session(&reg, SIM, "scheduler");
    for reject in [false, true] {
        let mut gym = Gym::new(walls(&reg, SIM), [27; 32]).unwrap();
        let (request, slot) = intent("ofo", "GD2027-03-14.TIM");
        let old = gym
            .prepare(&author, request.clone(), slot.clone())
            .unwrap()
            .digest;
        gym.review(&approver, old, Review::Hold { until: 8 })
            .unwrap();
        assert_eq!(code(gym.review(&approver, old, Review::Due)), 561);
        gym.advance(8).unwrap();
        gym.review(&approver, old, Review::Due).unwrap();
        gym.review(&approver, old, asked()).unwrap();
        let mut next = successor(&request);
        assert_eq!(code(gym.prepare(&author, next.clone(), slot.clone())), 561);
        assert_eq!(phase(&mut gym, &mut author, old), Phase::InfoRequested);
        if reject {
            gym.review(
                &approver,
                old,
                Review::Reject {
                    reason: scope("clause"),
                    remediable: true,
                },
            )
            .unwrap();
            assert_eq!(code(gym.prepare(&author, next.clone(), slot.clone())), 561);
            next.remediation = Some(hash(b"tariff clause"));
        } else {
            next.answers
                .insert(scope("linepack"), hash(b"linepack claim"));
        }
        let fresh = gym
            .prepare(&author, next.clone(), slot.clone())
            .unwrap()
            .digest;
        assert_ne!(fresh, old);
        let prior = gym
            .belief(&mut author, ToolSource::Belief(&world(SIM)), None)
            .unwrap();
        let old_view = prior.status(old).unwrap();
        assert_eq!(old_view.successor, Some(fresh));
        assert_eq!(
            old_view.phase,
            if reject {
                Phase::Remediated
            } else {
                Phase::Superseded
            }
        );
        if reject {
            assert_eq!(old_view.rejection, Some(scope("clause")));
        }
        next.answers
            .insert(scope("linepack"), hash(b"losing answer"));
        assert_eq!(code(gym.prepare(&author, next, slot)), 560);
        assert_eq!(code(gym.review(&approver, old, asked())), 561);
        gym.review(&approver, fresh, Review::Hold { until: 38 })
            .unwrap();
        gym.advance(38).unwrap();
        gym.review(&approver, fresh, Review::Due).unwrap();
        let permit = gym.mint(&approver, fresh, 40, Caveats::FirstParty).unwrap();
        let release = gym.release(&approver, fresh, Some(&permit)).unwrap();
        assert_eq!(gym.now(), 38);
        assert_eq!(release.act().effect_digest, fresh);
        assert_eq!(release.act().actor, scope("author"));
        assert_eq!(release.act().role, RoleKind::Scheduler);
        assert_eq!(release.act().world_id, world(SIM));
        assert_eq!(phase(&mut gym, &mut author, fresh), Phase::Released);
    }
}

#[test]
fn token_caveats_old_witness_expiry_replay_and_both_serial_orders_of_withdraw_release() {
    let reg = registry_at(SIM);
    let author = session(&reg, SIM, "author");
    let officer = session(&reg, SIM, "officer");
    let sibling = session(&reg, SIM, "sibling");
    let peer = session(&reg, SIM, "peer");
    let superior = session(&reg, SIM, "superior");
    let other = "sim.wabcdef.1234abcd";
    let r2 = registry_at(other);
    let mut foreign = Gym::new(walls(&r2, other), [27; 32]).unwrap();
    let (request, slot) = intent("nom", "GD2027-03-14.TIM");
    for release_first in [true, false] {
        let mut gym = Gym::new(walls(&reg, SIM), [27; 32]).unwrap();
        let d = gym
            .prepare(&author, request.clone(), slot.clone())
            .unwrap()
            .digest;
        assert_eq!(code(gym.release(&officer, d, None)), 304);
        assert_eq!(code(gym.mint(&officer, d, 11, Caveats::ThirdParty)), 304);
        for who in [&author, &sibling] {
            assert_eq!(code(gym.mint(who, d, 11, Caveats::FirstParty)), 322);
        }
        assert_eq!(code(gym.mint(&peer, d, 11, Caveats::FirstParty)), 306);
        let expired = gym.mint(&officer, d, 1, Caveats::FirstParty).unwrap();
        gym.advance(1).unwrap();
        assert_eq!(code(gym.release(&officer, d, Some(&expired))), 308);
        let permit = gym.mint(&officer, d, 11, Caveats::FirstParty).unwrap();
        assert_eq!(
            code(foreign.release(&session(&r2, other, "officer"), d, Some(&permit))),
            305
        );
        assert_eq!(
            code(gym.release(&officer, EffectDigest::of(b"foreign effect"), Some(&permit))),
            304
        );
        let w = key(SIM, "withdraw", &format!("eff_{d}"), "NT", 0);
        assert_eq!(code(gym.withdraw(&peer, d, &w)), 306);
        if release_first {
            gym.release(&officer, d, Some(&permit)).unwrap();
            assert_eq!(code(gym.withdraw(&author, d, &w)), 561);
            assert_eq!(code(gym.release(&officer, d, Some(&permit))), 308);
        } else {
            assert!(!gym.withdraw(&superior, d, &w).unwrap());
            assert!(gym.withdraw(&superior, d, &w).unwrap());
            assert_eq!(code(gym.release(&officer, d, Some(&permit))), 561);
            let next = gym
                .prepare(&author, successor(&request), slot.clone())
                .unwrap();
            assert_ne!(next.digest, d);
        }
    }
}

#[test]
fn witness_aba_requires_a_new_generation_and_mcp_never_issues_or_spends_a_permit() {
    let reg = registry_at(SIM);
    let mut author = session(&reg, SIM, "author");
    let officer = session(&reg, SIM, "officer");
    let id = scope("officer");
    let remote = reg
        .bind_session(
            AuthenticatedContext::from_trusted_service(
                id.clone(),
                world(SIM),
                ActorKind::Agent,
                Function::Transmission,
                Surface::Mcp,
                reg.pin(),
                SessionTaint::from_resolved_session(world(SIM), id, Label::public()),
                MinterStatus::SealedApproverInstalled,
            )
            .unwrap(),
        )
        .unwrap();
    let mut gym = Gym::new(walls(&reg, SIM), [25; 32]).unwrap();
    let (req, slot) = intent("nom", "GD2027-03-14.TIM");
    let d = gym
        .prepare(&author, req.clone(), slot.clone())
        .unwrap()
        .digest;
    assert_eq!(code(gym.mint(&remote, d, 11, Caveats::FirstParty)), 309);
    let permit = gym.mint(&officer, d, 11, Caveats::FirstParty).unwrap();
    assert_eq!(code(gym.release(&remote, d, Some(&permit))), 309);
    gym.witness(d, hash(b"outage")).unwrap();
    assert_eq!(code(gym.release(&officer, d, Some(&permit))), 561);
    gym.witness(d, slot.witness).unwrap();
    assert_eq!(code(gym.release(&officer, d, Some(&permit))), 561);
    assert_eq!(code(gym.mint(&officer, d, 11, Caveats::FirstParty)), 561);
    let belief = gym
        .belief(&mut author, ToolSource::Belief(&world(SIM)), None)
        .unwrap();
    assert!(belief.status(d).unwrap().witness_stale);
    let w = key(SIM, "withdraw", &format!("eff_{d}"), "NT", 0);
    assert!(!gym.withdraw(&author, d, &w).unwrap());
    assert_eq!(code(gym.witness(d, slot.witness)), 561);
    let next = gym.prepare(&author, successor(&req), slot).unwrap().digest;
    assert_ne!(next, d);
    assert_eq!(code(gym.release(&officer, next, Some(&permit))), 304);
    let new_permit = gym.mint(&officer, next, 12, Caveats::FirstParty).unwrap();
    assert_eq!(
        gym.release(&officer, next, Some(&new_permit))
            .unwrap()
            .act()
            .effect_digest,
        next
    );
}

#[test]
fn worked_6b_lost_ack_before_timely_repair_lineage_never_resubmits() {
    let reg = registry_at(SIM);
    let mut author = session(&reg, SIM, "author");
    let officer = session(&reg, SIM, "scheduler");
    let (nom, mut slot) = intent("nom", "GD2027-03-14.TIM");
    slot.releasable = EffectDigest::of(b"limited by the deterministic shield");
    let mut gym = Gym::new(walls(&reg, SIM), [21; 32]).unwrap();
    gym.advance(12 * 60 + 47).unwrap();
    let d = gym
        .prepare(&author, nom.clone(), slot.clone())
        .unwrap()
        .digest;
    let permit = gym.mint(&officer, d, 775, Caveats::FirstParty).unwrap();
    let release = gym.release(&officer, d, Some(&permit)).unwrap();
    assert_eq!(release, gym.dispatch(d).unwrap());
    let mut receiver = Receiver::new(world(SIM), scope("receiver")).unwrap();
    let receipt = receiver
        .deliver(&release, |action| Ok(hash(action.action.as_bytes())))
        .unwrap();
    assert_eq!(
        receiver
            .deliver(&release, |_| panic!("duplicate application"))
            .unwrap(),
        receipt
    );
    assert!(receipt.shielded());
    gym.unknown(d).unwrap();
    let replay = gym.prepare(&author, nom.clone(), slot.clone()).unwrap();
    assert!(replay.already_prepared && replay.phase == Phase::Indeterminate);
    assert_eq!(code(gym.prepare(&author, successor(&nom), slot)), 561);
    let repair = |g| key(SIM, "reconcile", &format!("eff_{d}"), "NT", g);
    let mut previous = None;
    for (index, response) in [Probe::Retry506, Probe::Retry518, Probe::Indeterminate]
        .into_iter()
        .enumerate()
    {
        let current = repair(index as u64);
        let attempt = gym
            .reconcile(&author, &nom.key, current.clone(), previous.clone(), |_| {
                Ok(response.clone())
            })
            .unwrap();
        assert_eq!(attempt.intent, release.id());
        assert_eq!(attempt.outcome, response);
        assert_eq!(attempt.phase, Phase::Indeterminate);
        assert_eq!(
            code(gym.reconcile(
                &author,
                &nom.key,
                repair(index as u64 + 1),
                None,
                |_| panic!("stale")
            )),
            561
        );
        previous = Some(current);
    }
    gym.advance(12 * 60 + 52).unwrap();
    let proven = gym
        .reconcile(&author, &nom.key, repair(3), previous, |i| {
            receiver.lookup(i)
        })
        .unwrap();
    assert_eq!(proven.phase, Phase::Receipted);
    assert_eq!(proven.intent, release.id());
    assert_eq!(proven.outcome, Probe::Applied(receipt.clone()));
    assert!(gym.now() < 13 * 60);
    let old = gym
        .reconcile(&author, &nom.key, repair(0), None, |_| {
            panic!("replayed probe")
        })
        .unwrap();
    assert_eq!(old.phase, Phase::Receipted);
    assert_eq!(old.outcome, Probe::Retry506);
    assert_eq!(
        code(
            gym.reconcile(&author, &nom.key, repair(4), Some(repair(3)), |_| panic!(
                "terminal"
            ))
        ),
        561
    );
    assert_eq!(
        gym.belief(&mut author, ToolSource::Belief(&world(SIM)), None)
            .unwrap()
            .status(d)
            .unwrap()
            .receipt
            .as_ref(),
        Some(&receipt)
    );
    gym.finish(d).unwrap();
    assert_eq!(phase(&mut gym, &mut author, d), Phase::Reconciled);
}

#[test]
fn docket_is_a_belief_projection_and_its_cursor_does_not_advance_for_hidden_reviews() {
    let registry = registry_at(SIM);
    let mut author = session(&registry, SIM, "author");
    let reviewer = session(&registry, SIM, "scheduler");
    let mut gym = Gym::new(walls(&registry, SIM), [18; 32]).unwrap();
    let mut ids = Vec::new();
    for i in 0..4 {
        let (p, mut resolved) = intent("ofo", &format!("GD2027-03-1{i}.TIM"));
        resolved.evidence = hash(&[i]);
        let d = gym.prepare(&author, p, resolved).unwrap().digest;
        match i {
            0 => {
                let token = gym.mint(&reviewer, d, 40, Caveats::FirstParty).unwrap();
                gym.release(&reviewer, d, Some(&token)).unwrap();
            }
            1 => gym
                .review(&reviewer, d, Review::Hold { until: 15 })
                .unwrap(),
            2 => gym.review(&reviewer, d, asked()).unwrap(),
            _ => gym.witness(d, hash(b"reorg")).unwrap(),
        }
        ids.push(d);
    }
    let w = world(SIM);
    assert_eq!(code(gym.belief(&mut author, ToolSource::Truth, None)), 610);
    assert_eq!(
        code(gym.belief(&mut author, ToolSource::Belief(&world(LIVE)), None)),
        305
    );
    let mut cursor = None;
    for name in ["author", "superior", "officer"] {
        let mut caller = session(&registry, SIM, name);
        let view = gym
            .belief(&mut caller, ToolSource::Belief(&w), None)
            .unwrap();
        let rows = view.awaiting_release(Some("ofo"));
        assert_eq!(rows["ofo"].len(), 3);
        assert!(view.awaiting_release(Some("nom")).is_empty());
        assert_eq!(view.status(ids[1]).unwrap().phase, Phase::Held);
        assert_eq!(view.status(ids[2]).unwrap().phase, Phase::InfoRequested);
        assert!(view.status(ids[3]).unwrap().witness_stale);
        for row in &rows["ofo"] {
            let diff = row.difference.as_ref().unwrap();
            assert_eq!(diff.last_released, ids[0]);
            assert!(diff.evidence_changed && !diff.payload_changed && !diff.recipient_changed);
        }
        if name == "author" {
            cursor = Some(view.anchor());
        }
    }
    for name in ["affiliate", "peer", "sibling", "analyst", "scheduler"] {
        let mut caller = session(&registry, SIM, name);
        let got = gym
            .belief(&mut caller, ToolSource::Belief(&w), None)
            .unwrap();
        assert!(got.awaiting_release(None).is_empty());
        assert_eq!(code(got.status(ids[0])), 306);
        assert_eq!(
            code(gym.belief(&mut caller, ToolSource::Belief(&w), cursor)),
            561
        );
    }
    // `sibling` runs the author's model family, so the author can never review
    // its work and must not learn of it from the docket or the cursor.
    let sibling = session(&registry, SIM, "sibling");
    let (p, slot) = intent("nom", "GD2027-03-17.TIM");
    let hidden = gym.prepare(&sibling, p, slot).unwrap().digest;
    gym.review(&reviewer, hidden, asked()).unwrap();
    let after = gym
        .belief(&mut author, ToolSource::Belief(&w), cursor)
        .unwrap();
    assert_eq!(Some(after.anchor()), cursor);
    assert!(after.awaiting_release(None).is_empty());
    assert_eq!(code(after.status(hidden)), 306);
    gym.advance(15).unwrap();
    gym.review(&reviewer, ids[1], Review::Due).unwrap();
    let after = gym
        .belief(&mut author, ToolSource::Belief(&w), cursor)
        .unwrap();
    assert_eq!(after.awaiting_release(None)["ofo"].len(), 1);
    assert_eq!(after.awaiting_release(None)["ofo"][0].digest, ids[1]);
    assert_ne!(Some(after.anchor()), cursor);
    // The author holds the officer's role row, so it may review `peer`. That
    // effect reaches its docket and moves the cursor.
    let cursor = Some(after.anchor());
    let peer = session(&registry, SIM, "peer");
    let (p, slot) = intent("nom", "GD2027-03-18.TIM");
    let reviewable = gym.prepare(&peer, p, slot).unwrap().digest;
    let after = gym
        .belief(&mut author, ToolSource::Belief(&w), cursor)
        .unwrap();
    assert_ne!(Some(after.anchor()), cursor);
    let rows = after.awaiting_release(None);
    assert_eq!(rows.len(), 1);
    assert_eq!(rows["nom"].len(), 1);
    assert_eq!(rows["nom"][0].digest, reviewable);
}

#[test]
fn reviewer_permutations_change_neither_the_action_nor_the_simulated_response() {
    let reg = registry_at(SIM);
    let author = session(&reg, SIM, "author");
    let run = |name| {
        let mut gym = Gym::new(walls(&reg, SIM), [9; 32]).unwrap();
        let reviewer = session(&reg, SIM, name);
        let (request, slot) = intent("nom", "GD2027-03-14.TIM");
        let d = gym.prepare(&author, request, slot).unwrap().digest;
        let token = gym.mint(&reviewer, d, 40, Caveats::FirstParty).unwrap();
        gym.release(&reviewer, d, Some(&token)).unwrap();
        let released = gym.dispatch(d).unwrap();
        let mut receiver = Receiver::new(world(SIM), scope("receiver")).unwrap();
        let receipt = receiver
            .deliver(&released, |a| Ok(hash(a.action.as_bytes())))
            .unwrap();
        gym.acknowledge(d, receipt.clone()).unwrap();
        (released.act().clone(), receipt)
    };
    assert_eq!(run("scheduler"), run("officer"));
}
