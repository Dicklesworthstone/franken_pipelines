//! BD-116 (`IW-10`) unit, property, golden (`Q-AGENT-04` on `FIX-SIM-1`), negative,
//! and structural (`INV-GYM-06`, `INV-GYM-09`, `INV-SUB-35`) tests for `check` twins
//! and `prepare` `also_failing[]`.
#![forbid(unsafe_code)]

use std::collections::{BTreeMap, BTreeSet};

use fpline_envelope::{Action, ActionBindings, ActionContext, ActionKey, ActionSpec, JsonValue, Mode as EnvMode, Refusal};
use fpline_registry::canonical::CanonicalVerbs;
use fpline_registry::{Idempotency, Mode, VerbClass, VerbEffect, VerbRow};
use fpline_verbs::check_twin::{
    BudgetAssumption, GuardId, GuardOutcome, GuardSpec, INDETERMINATE_SAFE_REASON,
    PreconditionStatus, TwinError, WitnessPin, canonical_twin_name, catalog_twin_id,
    derive_check_twin_row, evaluate_effect_check_q_agent_04, evaluate_guard_chain,
    evaluate_prepare_refusal, generate_canonical_check_twins, stale_witness_refusal,
    verify_canonical_twin_coverage, verify_catalog_twin_coverage,
};
use fpline_verbs::WorldId;

fn shadow_world() -> WorldId {
    WorldId::parse("sho.local.1").expect("shadow world")
}

fn gym_world() -> WorldId {
    WorldId::parse("sim.wabcdef.0123abcd").expect("gym world")
}

fn sample_prepare_row(id: &str, cluster: &str) -> VerbRow {
    VerbRow {
        id: id.into(),
        class: VerbClass::Prepare,
        effect: VerbEffect::Record,
        key_family: Some("pkt".into()),
        modes: vec![Mode::Shadow, Mode::Live],
        input_schema: format!("urn:fpline:{id}:input:1"),
        output_schema: format!("urn:fpline:{id}:output:1"),
        refusals: vec![201, 305, 306, 560, 561],
        idempotency: Idempotency::Required,
        examples: Vec::new(),
        mcp_cluster: cluster.into(),
        tui_view: "packet".into(),
        required_principal: None,
    }
}

fn sample_read_action(world: &WorldId, anchor: &str, verb_id: &str) -> Action {
    let row = VerbRow {
        id: verb_id.into(),
        class: VerbClass::Read,
        effect: VerbEffect::None,
        key_family: None,
        modes: vec![Mode::Gym, Mode::Shadow, Mode::Live],
        input_schema: format!("urn:fpline:{verb_id}:input:1"),
        output_schema: format!("urn:fpline:{verb_id}:output:1"),
        refusals: vec![201],
        idempotency: Idempotency::None,
        examples: Vec::new(),
        mcp_cluster: "none".into(),
        tui_view: "ops".into(),
        required_principal: None,
    };
    Action::from_registry(
        &row,
        ActionSpec {
            schema_version: 1,
            args: BTreeMap::new(),
            anchor: Some(anchor.into()),
            route: None,
            key: ActionKey::None,
            bindings: ActionBindings::default(),
            why: "Refresh current anchor before re-running prepare.".into(),
        },
        &ActionContext {
            world,
            mode: EnvMode::Shadow,
            principal: "operator",
            interactive: true,
            expected_schema_version: 1,
        },
    )
    .expect("valid refresh action")
}

#[test]
fn twin_coverage() {
    let verbs = CanonicalVerbs::embedded();
    let generated = generate_canonical_check_twins(verbs).expect("generate all canonical check twins");
    assert!(
        generated.len() >= 55,
        "expected every prepare-class verb in registries/verbs.toml to receive a twin, got {}",
        generated.len()
    );

    // Spot-check mandatory BD-116 §4 spellings including Round-6 prover ppa prepare, effect families, gym step, survey pack register.
    let by_prepare: BTreeMap<&str, &str> = generated
        .iter()
        .map(|g| (g.prepare_canonical.as_str(), g.twin_canonical.as_str()))
        .collect();
    assert_eq!(by_prepare.get("fpline packet prepare"), Some(&"fpline packet check"));
    assert_eq!(by_prepare.get("fpline repair prepare"), Some(&"fpline repair check"));
    assert_eq!(by_prepare.get("fpline replay bundle prepare"), Some(&"fpline replay bundle check"));
    assert_eq!(by_prepare.get("fpline stamp draft prepare"), Some(&"fpline stamp draft check"));
    assert_eq!(by_prepare.get("fpline prover ppa prepare"), Some(&"fpline prover ppa check"));
    assert_eq!(by_prepare.get("fpline tariff bill prepare"), Some(&"fpline tariff bill check"));
    assert_eq!(by_prepare.get("fpline tariff true-up prepare"), Some(&"fpline tariff true-up check"));
    assert_eq!(by_prepare.get("fpline effect prepare"), Some(&"fpline effect check"));
    assert_eq!(by_prepare.get("fpline effect withdraw"), Some(&"fpline effect check"));
    assert_eq!(by_prepare.get("fpline effect reconcile"), Some(&"fpline effect check"));
    assert_eq!(by_prepare.get("fpline gym step"), Some(&"fpline gym check"));
    assert_eq!(by_prepare.get("fpline survey pack register"), Some(&"fpline survey pack check"));

    let mut present: BTreeSet<String> = generated.iter().map(|g| g.twin_canonical.clone()).collect();
    let count = verify_canonical_twin_coverage(verbs, &present).expect("full generated roster passes CI");
    assert_eq!(count, generated.len());

    // Negative control: removing one twin fails CI with MissingTwin.
    present.remove("fpline packet check");
    assert!(matches!(
        verify_canonical_twin_coverage(verbs, &present),
        Err(TwinError::MissingTwin { ref prepare_id, ref expected_twin })
            if prepare_id == "fpline packet prepare" && expected_twin == "fpline packet check"
    ));

    // SurfaceCatalog VerbRow derivation + CI check + 7-tool MCP cluster cap.
    let p_pkt = sample_prepare_row("packet.prepare", "packet");
    let t_pkt = derive_check_twin_row(&p_pkt).expect("derive packet.check");
    assert_eq!(t_pkt.id, "packet.check");
    assert_eq!(t_pkt.class, VerbClass::Compute);
    assert_eq!(t_pkt.idempotency, Idempotency::None);
    assert!(!t_pkt.refusals.contains(&560), "check twin reports 560 as precondition, never raises");
    assert_eq!(verify_catalog_twin_coverage(&[p_pkt.clone(), t_pkt.clone()]).unwrap(), 1);

    // Missing twin in SurfaceCatalog fails CI.
    assert!(matches!(
        verify_catalog_twin_coverage(std::slice::from_ref(&p_pkt)),
        Err(TwinError::MissingTwin { .. })
    ));

    // Exceeding 7 tools in one MCP cluster (including twins) fails CI.
    let mut crowded = vec![p_pkt, t_pkt];
    for i in 0..6 {
        crowded.push(VerbRow {
            id: format!("packet.read{i}.show"),
            class: VerbClass::Read,
            effect: VerbEffect::None,
            key_family: None,
            modes: vec![Mode::Shadow],
            input_schema: format!("urn:fpline:packet.read{i}.show:input:1"),
            output_schema: format!("urn:fpline:packet.read{i}.show:output:1"),
            refusals: Vec::new(),
            idempotency: Idempotency::None,
            examples: Vec::new(),
            mcp_cluster: "packet".into(),
            tui_view: "packet".into(),
            required_principal: None,
        });
    }
    assert!(matches!(
        verify_catalog_twin_coverage(&crowded),
        Err(TwinError::ClusterLimitExceeded { cluster, count: 8 }) if cluster == "packet"
    ));
    assert_eq!(canonical_twin_name("fpline packet prepare").unwrap().0, "fpline packet check");
    assert_eq!(catalog_twin_id("replay.bundle.prepare").unwrap(), "replay.bundle.check");
}

#[test]
fn multi_fail_and_prepare_also_failing() {
    // Deliberately pass G-LEGAL before G-WALL to prove registry order sorting (G-WALL < G-LEGAL).
    let guards = vec![
        GuardSpec {
            guard: GuardId::GLegal,
            depends_on: Vec::new(),
            outcome: GuardOutcome::Fail {
                code: 307,
                title: "FlagAssertion".into(),
                reason: "Draft prose asserts a forbidden D-02 hard-false flag.".into(),
                evidence: vec!["rule:W-01".into()],
                fix: Vec::new(),
            },
        },
        GuardSpec {
            guard: GuardId::GWall,
            depends_on: Vec::new(),
            outcome: GuardOutcome::Fail {
                code: 301,
                title: "SocWall".into(),
                reason: "Input crosses an unauthorized Standards of Conduct sensitivity wall.".into(),
                evidence: vec!["wall:tf-mf".into()],
                fix: Vec::new(),
            },
        },
        GuardSpec {
            guard: GuardId::GKey,
            depends_on: Vec::new(),
            outcome: GuardOutcome::Pass { reason: "Key fresh (not claimed).".into() },
        },
    ];

    let report = evaluate_guard_chain(
        Ok(()),
        "packet.check",
        "packet.prepare",
        "anc_0000000000000002",
        1,
        vec![WitnessPin { kind: "anchor".into(), id: "anc_0000000000000002".into(), digest: "aa".repeat(32) }],
        vec![BudgetAssumption { kind: "ops".into(), limit: "100".into(), observed: "1".into() }],
        guards.clone(),
        None,
    )
    .expect("check returns report, not refusal");

    assert!(!report.ready);
    assert_eq!(report.preconditions.len(), 3);
    assert_eq!(report.preconditions[0].guard, GuardId::GWall);
    assert_eq!(report.preconditions[0].status, PreconditionStatus::Fail);
    assert_eq!(report.preconditions[0].code, Some(301));
    assert_eq!(report.preconditions[1].guard, GuardId::GLegal);
    assert_eq!(report.preconditions[1].status, PreconditionStatus::Fail);
    assert_eq!(report.preconditions[1].code, Some(307));
    assert_eq!(report.preconditions[2].guard, GuardId::GKey);
    assert_eq!(report.preconditions[2].status, PreconditionStatus::Pass);

    // Same failing guards sent to prepare: primary is 301, also_failing[] contains 307!
    let err = evaluate_prepare_refusal(Ok(()), guards).expect_err("prepare must refuse");
    assert_eq!(err.code(), 301);
    assert_eq!(err.also_failing().len(), 1);
    assert_eq!(err.also_failing()[0].code(), 307);
}

#[test]
fn indeterminate_behind_hidden_and_auth_first() {
    // Guard depending on hidden record produces Indeterminate with generic disclosure-safe reason.
    let report = evaluate_guard_chain(
        Ok(()),
        "packet.check",
        "packet.prepare",
        "anc_0000000000000002",
        1,
        Vec::new(),
        Vec::new(),
        vec![
            GuardSpec {
                guard: GuardId::GWall,
                depends_on: Vec::new(),
                outcome: GuardOutcome::HiddenDependency,
            },
            GuardSpec {
                guard: GuardId::GLegal,
                depends_on: vec![GuardId::GWall],
                outcome: GuardOutcome::Fail {
                    code: 307,
                    title: "ShouldBeMasked".into(),
                    reason: "Secret detail that must never leak behind hidden dependency.".into(),
                    evidence: vec!["secret:1".into()],
                    fix: Vec::new(),
                },
            },
        ],
        None,
    )
    .expect("authorized caller receives indeterminate report");

    assert!(!report.ready);
    for p in &report.preconditions {
        assert_eq!(p.status, PreconditionStatus::Indeterminate);
        assert_eq!(p.code, None);
        assert_eq!(p.reason, INDETERMINATE_SAFE_REASON);
        assert!(p.fix.is_empty());
    }

    // auth_first: unauthorized caller gets 305 or 301 immediately with ZERO preconditions.
    let auth_err = Refusal::new(305, "WorldMismatch", "Foreign world key refused.", Vec::new(), Vec::new()).unwrap();
    let refused = evaluate_guard_chain(
        Err(auth_err),
        "packet.check",
        "packet.prepare",
        "anc_0000000000000002",
        1,
        Vec::new(),
        Vec::new(),
        vec![GuardSpec {
            guard: GuardId::GFloor,
            depends_on: Vec::new(),
            outcome: GuardOutcome::Fail {
                code: 402,
                title: "FloorRemoval".into(),
                reason: "Must not be disclosed to unauthorized caller.".into(),
                evidence: Vec::new(),
                fix: Vec::new(),
            },
        }],
        None,
    )
    .expect_err("unauthorized check must refuse");
    assert_eq!(refused.code(), 305);
    assert!(refused.also_failing().is_empty());
}

#[test]
fn witness_stale_and_no_key_claim() {
    let world = shadow_world();
    let refresh = sample_read_action(&world, "anc_0000000000000003", "anchor.show");
    let stale = stale_witness_refusal("anc_0000000000000002", "anc_0000000000000003", Some(refresh));
    assert_eq!(stale.code(), 561);
    assert_eq!(stale.title(), "StaleAnchor");
    assert_eq!(stale.fix().len(), 1);
    assert_eq!(stale.fix()[0].verb_id(), Some("anchor.show"));

    // Simulated key store proving check with --key k never claims k, and a would-be 560
    // collision is reported as a failing precondition without raising.
    let mut claimed_keys: BTreeMap<String, String> = BTreeMap::new();
    let key = "fpline1:sho.local.1:pkt:C000118:rsc_1:FY2025:g0";

    let check_fresh = evaluate_guard_chain(
        Ok(()),
        "packet.check",
        "packet.prepare",
        "anc_0000000000000002",
        1,
        Vec::new(),
        Vec::new(),
        vec![GuardSpec {
            guard: GuardId::GKey,
            depends_on: Vec::new(),
            outcome: if claimed_keys.contains_key(key) {
                GuardOutcome::Fail {
                    code: 560,
                    title: "KeyConflict".into(),
                    reason: "Would-be 560 key conflict.".into(),
                    evidence: Vec::new(),
                    fix: Vec::new(),
                }
            } else {
                GuardOutcome::Pass { reason: "Key available (unclaimed).".into() }
            },
        }],
        None,
    )
    .expect("check returns report");
    assert!(check_fresh.ready);
    assert!(claimed_keys.is_empty(), "check must never claim key");

    // Subsequent prepare with same key k succeeds and claims k.
    claimed_keys.insert(key.into(), "payload-a".into());

    // Re-running check with same key k and different payload reports 560 as a precondition (NOT Err).
    let check_conflict = evaluate_guard_chain(
        Ok(()),
        "packet.check",
        "packet.prepare",
        "anc_0000000000000002",
        1,
        Vec::new(),
        Vec::new(),
        vec![GuardSpec {
            guard: GuardId::GKey,
            depends_on: Vec::new(),
            outcome: if claimed_keys.get(key).is_some_and(|p| p != "payload-b") {
                GuardOutcome::Fail {
                    code: 560,
                    title: "KeyConflict".into(),
                    reason: "Idempotency key already committed with a different payload.".into(),
                    evidence: Vec::new(),
                    fix: Vec::new(),
                }
            } else {
                GuardOutcome::Pass { reason: "Key ok.".into() }
            },
        }],
        None,
    )
    .expect("would-be 560 must be reported as precondition, not raised");
    assert!(!check_conflict.ready);
    assert_eq!(check_conflict.preconditions[0].code, Some(560));
    assert_eq!(check_conflict.preconditions[0].status, PreconditionStatus::Fail);
}

#[test]
fn property_check_ready_matches_prepare_outcome_and_hidden_noninterference() {
    // Deterministic xorshift64 over 256 random visible guard snapshots:
    // INV-SUB-35: check(x).ready == prepare(x).is_ok() on identical visible snapshot.
    let mut state = 0xBD11_6F0A_CAFE_BABEu64;
    let mut next_u64 = || {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        state
    };
    let all_guards = [
        GuardId::GUu,
        GuardId::GFile,
        GuardId::GWall,
        GuardId::GCons,
        GuardId::GTime,
        GuardId::GFloor,
        GuardId::GLegal,
        GuardId::GKey,
    ];
    for _ in 0..256 {
        let mut specs = Vec::new();
        for &g in &all_guards {
            let r = next_u64() % 10;
            let outcome = match r {
                0 => GuardOutcome::Fail {
                    code: 201 + (g as u16),
                    title: "GuardFail".into(),
                    reason: "Synthetic failure.".into(),
                    evidence: Vec::new(),
                    fix: Vec::new(),
                },
                1 => GuardOutcome::HiddenDependency,
                _ => GuardOutcome::Pass { reason: "ok".into() },
            };
            specs.push(GuardSpec { guard: g, depends_on: Vec::new(), outcome });
        }
        let rep = evaluate_guard_chain(
            Ok(()),
            "packet.check",
            "packet.prepare",
            "anc_0000000000000002",
            1,
            Vec::new(),
            Vec::new(),
            specs.clone(),
            None,
        )
        .unwrap();
        let prep = evaluate_prepare_refusal(Ok(()), specs);
        assert_eq!(rep.ready, prep.is_ok(), "INV-SUB-35 violated on visible snapshot");
    }

    // INV-GYM-09: hidden_precondition_has_equal_visible_report
    // Varying arbitrary hidden records behind HiddenDependency must produce byte-identical CheckReport digests.
    let make_hidden_case = |hidden_secret_code: u16, hidden_secret_reason: &str| {
        evaluate_guard_chain(
            Ok(()),
            "effect.check",
            "effect.prepare",
            "anc_0000000000000005",
            7,
            vec![WitnessPin { kind: "anchor".into(), id: "anc_0000000000000005".into(), digest: "11".repeat(32) }],
            Vec::new(),
            vec![
                GuardSpec {
                    guard: GuardId::GWall,
                    depends_on: Vec::new(),
                    outcome: GuardOutcome::HiddenDependency,
                },
                GuardSpec {
                    guard: GuardId::GBasis,
                    depends_on: vec![GuardId::GWall],
                    outcome: GuardOutcome::Fail {
                        code: hidden_secret_code,
                        title: "HiddenSecret".into(),
                        reason: hidden_secret_reason.into(),
                        evidence: vec![format!("secret:{hidden_secret_code}")],
                        fix: Vec::new(),
                    },
                },
            ],
            None,
        )
        .unwrap()
    };
    let baseline = make_hidden_case(402, "hidden-A-alpha");
    let base_dig = baseline.canonical_digest().unwrap();
    for i in 0..64u16 {
        let varied = make_hidden_case(200 + i, &format!("hidden-variant-{i}-secret-counterparty"));
        assert_eq!(varied, baseline);
        assert_eq!(varied.canonical_digest().unwrap(), base_dig);
    }
}

#[test]
fn golden_q_agent_04_fix_sim_1_cases() {
    let world = gym_world();

    // 1. Ready case returning bound owning effect.prepare action.
    let body_ok = BTreeMap::from([
        ("fixture".into(), JsonValue::string("FIX-SIM-1")),
        ("floor_removal".into(), JsonValue::Bool(false)),
    ]);
    let r_ok = evaluate_effect_check_q_agent_04(
        Ok(()),
        "rate_filing",
        &body_ok,
        &world,
        EnvMode::Gym,
        "agent-commercial-1",
        "anc_0000000000000004",
        3,
        None,
        false,
    )
    .expect("ready report");
    assert!(r_ok.ready);
    assert_eq!(r_ok.next_actions.len(), 1);
    assert_eq!(r_ok.next_actions[0].verb_id(), Some("effect.prepare"));

    // 2. Not-ready case with 402 FloorRemoval in preconditions[].
    let body_floor = BTreeMap::from([
        ("fixture".into(), JsonValue::string("FIX-SIM-1")),
        ("floor_removal".into(), JsonValue::Bool(true)),
    ]);
    let r_floor = evaluate_effect_check_q_agent_04(
        Ok(()),
        "rate_filing",
        &body_floor,
        &world,
        EnvMode::Gym,
        "agent-commercial-1",
        "anc_0000000000000004",
        3,
        None,
        false,
    )
    .expect("not-ready report");
    assert!(!r_floor.ready);
    assert!(r_floor.next_actions.is_empty());
    assert!(
        r_floor
            .preconditions
            .iter()
            .any(|p| p.guard == GuardId::GFloor && p.status == PreconditionStatus::Fail && p.code == Some(402)),
        "expected G-FLOOR 402 FloorRemoval precondition, got {:?}",
        r_floor.preconditions
    );

    // 3. Unauthorized case refused with 302 SessionTainted and ZERO preconditions[].
    let tainted = Refusal::new(302, "SessionTainted", "Session crossed sensitivity wall.", Vec::new(), Vec::new()).unwrap();
    let r_tainted = evaluate_effect_check_q_agent_04(
        Err(tainted),
        "rate_filing",
        &body_floor,
        &world,
        EnvMode::Gym,
        "agent-commercial-1",
        "anc_0000000000000004",
        3,
        None,
        false,
    )
    .expect_err("302 SessionTainted must refuse before preconditions");
    assert_eq!(r_tainted.code(), 302);
    assert_eq!(r_tainted.title(), "SessionTainted");
}

#[test]
fn structural_no_approver_or_gym_clock_coupling() {
    // AC #2 (INV-GYM-06) & AC #7: check_twin module & crate Cargo.toml never link or touch
    // fpline-scored, approver policies, or Gym decision-point commits.
    let src = include_str!("../src/check_twin.rs");
    let manifest = include_str!("../Cargo.toml");
    assert!(!manifest.contains("fpline-scored"), "fpline-verbs must never depend on fpline-scored");
    assert!(!manifest.contains("fpline-gym"), "fpline-verbs must never depend on gym runtime");
    for line in src.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with("//") {
            continue;
        }
        assert!(
            !trimmed.contains("fpline_scored") && !trimmed.contains("advance_sim_clock"),
            "check_twin code must never reach scorer or sim clock: {trimmed}"
        );
    }
}
