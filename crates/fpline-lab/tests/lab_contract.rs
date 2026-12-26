#![forbid(unsafe_code)]

//! Contract, property/metamorphic, golden-fixture, and negative tests for `fpline-lab` (`BD-029`).

use fpline_core::hash::hash;
use fpline_formats::testlog;
use fpline_lab::{
    ASUPERSYNC_PINNED_VERSION, BasicScheduleKind, CI_SEED_COUNT, CI_SEED_END_INCLUSIVE,
    CI_SEED_START, CaseFailureReason, CaseIdentity, CaseVerdict, ChaosProfile, FaultClass,
    FaultRecipe, LabProfile, LabSuiteKind, LabTestManifest, LabTrace, NIGHTLY_DPOR_CASES,
    PINNED_RUNTIME_FED_ORACLES, ProtocolBoundary, REF_PROTOCOL_ID, RUNTIME_FED_ORACLE_COUNT,
    RunOptions, SeedTag, encode_log_with_digest, extract_runtime_fed_observations, lab_test,
    record_from_case, run_basic_schedule, run_ci_matrix, run_dpor_exploration,
    run_racy_pinned_schedule, run_reference_protocol, run_virtual_time_events,
    verify_pinned_oracle_registry, verify_replay,
};

fn test_digests() -> (fpline_core::Digest, fpline_core::Digest) {
    (
        hash(b"fpline-lab:0.0.1:bd-029"),
        hash(include_bytes!("../../../franken-stack.lock")),
    )
}

fn make_identity(seed: u64, recipe: &FaultRecipe, schedule_id: &str) -> CaseIdentity {
    let (code, lock) = test_digests();
    CaseIdentity::new(
        seed,
        REF_PROTOCOL_ID,
        LabSuiteKind::Commit,
        "lab-only",
        schedule_id,
        recipe.id.clone(),
        hash(&seed.to_le_bytes()),
        hash(b"ref-initial-state"),
        code,
        lock,
        ChaosProfile::Off,
    )
}

// Declarative `lab_test!` registration (see CONTRACT.md `## Known gaps` for proc-macro deferral).
lab_test! {
    const REF_COMMIT_LAB_TEST;
    suite: LabSuiteKind::Commit,
    protocol: REF_PROTOCOL_ID,
    boundaries: [ProtocolBoundary::Reserve, ProtocolBoundary::Commit, ProtocolBoundary::Publish],
    fn ref_commit_protocol_full_catalog_passes() {
        for recipe in FaultRecipe::full_reference_catalog() {
            let id = make_identity(17, &recipe, "catalog.full");
            let ev = run_reference_protocol(id.clone(), recipe.clone(), &RunOptions::default());
            assert_eq!(ev.verdict, CaseVerdict::Pass, "recipe {} failed: {:?}", recipe.id, ev.failure_reason);
            assert_eq!(ev.oracle_observations.len(), RUNTIME_FED_ORACLE_COUNT);
            assert!(ev.trace.is_vt_monotone());
            if let Some(target) = recipe.target_boundary {
                assert!(ev.boundaries_reached.contains(&target), "recipe {} missed boundary {:?}", recipe.id, target);
                assert_eq!(ev.control, recipe.expected_control, "recipe {} control mismatch", recipe.id);
            }
            let rerun = run_reference_protocol(id, recipe, &RunOptions::default());
            verify_replay(&ev.trace, &rerun.trace).expect("exact replay digest parity");
        }
    }
}

#[test]
fn virtual_time_order() {
    // Two events scheduled at t=10 and t=5 in submission order (10, 5) MUST run in order (5, 10).
    let (obs1, tr1, oracles1) = run_virtual_time_events(42, &[("late_10", 10), ("early_5", 5)]);
    assert_eq!(
        obs1,
        vec![("early_5".to_owned(), 5), ("late_10".to_owned(), 10)]
    );
    assert_eq!(oracles1.len(), RUNTIME_FED_ORACLE_COUNT);
    assert!(oracles1.iter().all(|o| o.passed));
    assert!(tr1.is_vt_monotone());

    let (obs2, tr2, _) = run_virtual_time_events(42, &[("late_10", 10), ("early_5", 5)]);
    assert_eq!(obs1, obs2);
    verify_replay(&tr1, &tr2).expect("rerun virtual time trace must match");
}

#[test]
fn same_seed_trace() {
    let recipe = FaultRecipe::at_boundary(
        "commit-torn-segment",
        ProtocolBoundary::Commit,
        FaultClass::TornSegment,
        "short_write_reject_and_degrade",
    );
    let id = make_identity(42, &recipe, "default");
    let r1 = run_reference_protocol(id.clone(), recipe.clone(), &RunOptions::default());
    let r2 = run_reference_protocol(id, recipe, &RunOptions::default());
    assert_eq!(r1.verdict, CaseVerdict::Pass);
    assert_eq!(r1.trace_digest, r2.trace_digest);
    verify_replay(&r1.trace, &r2.trace).expect("same seed trace mismatch");
}

#[test]
fn different_seed_trace() {
    // Two independently pinned admissible schedules on seeds 42 and 43 with opposite ready-event order.
    let (ord_a, tr_a1, dig_a1, ora_a) = run_racy_pinned_schedule(42, "sched.a_before_b", true);
    let (ord_b, tr_b1, dig_b1, ora_b) = run_racy_pinned_schedule(43, "sched.b_before_a", false);
    assert_eq!(ord_a, vec!["event_a", "event_b"]);
    assert_eq!(ord_b, vec!["event_b", "event_a"]);
    assert_ne!(tr_a1.schedule_id, tr_b1.schedule_id);
    assert_ne!(dig_a1, dig_b1);
    assert_eq!(ora_a.len(), RUNTIME_FED_ORACLE_COUNT);
    assert_eq!(ora_b.len(), RUNTIME_FED_ORACLE_COUNT);
    assert!(ora_a.iter().all(|o| o.passed), "all 12 oracles must pass for schedule a");
    assert!(ora_b.iter().all(|o| o.passed), "all 12 oracles must pass for schedule b");

    // Exact byte-for-byte replay of each case independently.
    let (_, tr_a2, dig_a2, _) = run_racy_pinned_schedule(42, "sched.a_before_b", true);
    let (_, tr_b2, dig_b2, _) = run_racy_pinned_schedule(43, "sched.b_before_a", false);
    assert_eq!(dig_a1, dig_a2);
    assert_eq!(dig_b1, dig_b2);
    assert_eq!(tr_a1.to_canonical_bytes(), tr_a2.to_canonical_bytes());
    assert_eq!(tr_b1.to_canonical_bytes(), tr_b2.to_canonical_bytes());
}

#[test]
fn missing_observation() {
    let recipe = FaultRecipe::no_fault();
    let id = make_identity(42, &recipe, "default");
    let opts = RunOptions {
        oracle_feed_connected: false,
        ..RunOptions::default()
    };
    let ev = run_reference_protocol(id, recipe, &opts);
    assert_eq!(ev.verdict, CaseVerdict::Fail);
    assert_eq!(
        ev.failure_reason.as_ref().map(CaseFailureReason::code),
        Some("oracle_missing")
    );
    assert!(ev.oracle_observations.is_empty());
    let direct_err = extract_runtime_fed_observations(None).unwrap_err();
    assert!(direct_err.to_string().contains("oracle_missing"));

    // W14-LAB-10: partial OracleReport (dropping 1 of 12 pinned names) fails with OracleMissing.
    let mut lab = asupersync::lab::runtime::LabRuntime::new(
        asupersync::lab::config::LabConfig::new(7)
            .with_oracles(asupersync::lab::oracle::registry::LAB_RUNTIME_FED_ORACLE_NAMES)
            .unwrap(),
    );
    let mut partial = lab.report().oracle_report;
    let dropped = "obligation_leak";
    let mut conflicting = partial.clone();
    let mut duplicate = conflicting.entry(dropped).unwrap().clone();
    duplicate.passed = false;
    conflicting.entries.push(duplicate);
    assert!(extract_runtime_fed_observations(Some(&conflicting)).is_err());
    let before_len = partial.entries.len();
    partial.entries.retain(|e| e.invariant != dropped);
    assert!(partial.entries.len() < before_len, "expected `{dropped}` in runtime report");
    let partial_err = extract_runtime_fed_observations(Some(&partial)).unwrap_err();
    assert!(
        partial_err.to_string().contains(dropped),
        "expected missing oracle `{dropped}`, got {partial_err}"
    );

    // W14-LAB-10: planted obligation leak triggers CaseFailureReason::OracleViolation (`obligation_leak`).
    let leak_recipe = FaultRecipe::no_fault();
    let leak_ev = run_reference_protocol(
        make_identity(43, &leak_recipe, "leak"),
        leak_recipe,
        &RunOptions {
            plant_obligation_leak: true,
            ..RunOptions::default()
        },
    );
    assert_eq!(leak_ev.verdict, CaseVerdict::Fail);
    assert!(
        matches!(
            &leak_ev.failure_reason,
            Some(CaseFailureReason::OracleViolation { failed_oracles })
                if failed_oracles.iter().any(|n| n == "obligation_leak")
        ),
        "expected obligation_leak OracleViolation, got {:?}",
        leak_ev.failure_reason
    );
}

#[test]
fn skipped_boundary() {
    let recipe = FaultRecipe::at_boundary(
        "commit-torn-segment",
        ProtocolBoundary::Commit,
        FaultClass::TornSegment,
        "short_write_reject_and_degrade",
    );
    let id = make_identity(42, &recipe, "halted");
    let opts = RunOptions {
        halt_before: Some(ProtocolBoundary::Commit),
        ..RunOptions::default()
    };
    let ev = run_reference_protocol(id, recipe, &opts);
    assert_eq!(ev.verdict, CaseVerdict::Fail);
    assert_eq!(
        ev.failure_reason,
        Some(CaseFailureReason::BoundaryNotReached {
            target: ProtocolBoundary::Commit
        })
    );
    assert_eq!(
        ev.failure_reason.as_ref().map(CaseFailureReason::code),
        Some("boundary_not_reached")
    );
}

#[test]
fn wallclock_excluded() {
    let recipe = FaultRecipe::no_fault();
    let id = make_identity(99, &recipe, "default");
    let fast = run_reference_protocol(
        id.clone(),
        recipe.clone(),
        &RunOptions {
            elapsed_ms_override: Some("10".to_owned()),
            ..RunOptions::default()
        },
    );
    // Simulate a host clock slowed by 50% (1.5x wall time elapsed).
    let slow = run_reference_protocol(
        id,
        recipe,
        &RunOptions {
            elapsed_ms_override: Some("15".to_owned()),
            ..RunOptions::default()
        },
    );
    assert_eq!(fast.verdict, CaseVerdict::Pass);
    assert_eq!(slow.verdict, CaseVerdict::Pass);
    assert_eq!(fast.trace_digest, slow.trace_digest);
    assert_eq!(fast.vt_ns, slow.vt_ns);
    assert_eq!(fast.trace, slow.trace);
    assert_ne!(fast.elapsed_ms, slow.elapsed_ms);

    // W14-LAB-10: real wall-clock sleep outside override preserves trace_digest and vt_ns.
    let real_a = run_reference_protocol(
        make_identity(99, &FaultRecipe::no_fault(), "default"),
        FaultRecipe::no_fault(),
        &RunOptions::default(),
    );
    std::thread::sleep(std::time::Duration::from_millis(5));
    let real_b = run_reference_protocol(
        make_identity(99, &FaultRecipe::no_fault(), "default"),
        FaultRecipe::no_fault(),
        &RunOptions::default(),
    );
    assert_eq!(real_a.trace_digest, real_b.trace_digest);
    assert_eq!(real_a.vt_ns, real_b.vt_ns);
    assert!(real_a.scheduler_steps > 0, "protocol must execute on LabRuntime scheduler");
}

#[test]
fn seed_range() {
    let seeds = LabProfile::ci_seeds();
    assert_eq!(seeds.len(), CI_SEED_COUNT);
    assert_eq!(seeds.len(), 1_000);
    assert_eq!(seeds.first().copied(), Some(CI_SEED_START));
    assert_eq!(seeds.last().copied(), Some(CI_SEED_END_INCLUSIVE));
    for (idx, s) in seeds.iter().enumerate() {
        assert_eq!(*s, idx as u64, "skipped or out-of-order seed at index {idx}");
    }
    assert_eq!(LabProfile::Nightly.dpor_case_count(), NIGHTLY_DPOR_CASES);
    assert_eq!(NIGHTLY_DPOR_CASES, 10_000);
}

#[test]
fn property_vt_monotone_noop_invariance_and_trace_roundtrip() {
    let recipe = FaultRecipe::no_fault();
    for seed in [0u64, 1, 7, 42, 255, 999] {
        let id = make_identity(seed, &recipe, "prop.inv");
        let base = run_reference_protocol(id.clone(), recipe.clone(), &RunOptions::default());
        let with_noop = run_reference_protocol(
            id.clone(),
            recipe.clone(),
            &RunOptions {
                noop_tasks: 5,
                reverse_non_authority_order: false,
                ..RunOptions::default()
            },
        );
        let with_noop_rev = run_reference_protocol(
            id,
            recipe.clone(),
            &RunOptions {
                noop_tasks: 5,
                reverse_non_authority_order: true,
                ..RunOptions::default()
            },
        );
        assert!(base.trace.is_vt_monotone());
        // Adding no-op tasks or reversing independent non-authority order preserves authority trace & state!
        assert_eq!(base.trace_digest, with_noop.trace_digest);
        assert_eq!(base.trace_digest, with_noop_rev.trace_digest);
        assert_eq!(base.committed_state_digest, with_noop.committed_state_digest);
        assert_eq!(base.committed_state_digest, with_noop_rev.committed_state_digest);

        // Byte-stable serialize -> parse -> serialize roundtrip (including escape chars).
        let bytes1 = base.trace.to_canonical_bytes();
        let parsed = LabTrace::from_canonical_bytes(&bytes1).expect("canonical parse");
        assert_eq!(parsed, base.trace);
        assert_eq!(parsed.to_canonical_bytes(), bytes1);
    }

    // Special escape characters survive lossless roundtrip.
    let mut tr = LabTrace::new(5, "p|1\\x", "s\n2", "r\r3");
    tr.push(10, Some(ProtocolBoundary::Reserve), "k|a", "sub\\b", "d\n|\\\0z", Some((505, 9)));
    let b1 = tr.to_canonical_bytes();
    let tr2 = LabTrace::from_canonical_bytes(&b1).expect("escaped parse");
    assert_eq!(tr, tr2);
    assert_eq!(tr2.to_canonical_bytes(), b1);
    assert!(LabTrace::from_canonical_bytes(b"corrupt").is_err());
    // W14-A-6: oversized declared_len must fail cleanly without panic/OOM.
    assert!(
        LabTrace::from_canonical_bytes(
            b"FPLINE-LAB-TRACE/1|0|p|s|r|0000000000000000000000000000000000000000000000000000000000000000|18446744073709551615\n"
        )
        .is_err()
    );
    // W14-A-17: half-populated refusal code/exit must not collide with (None, None) in trace_digest.
    let mut tr_none = LabTrace::new(1, "p", "s", "r");
    tr_none.push(1, None, "k", "sub", "d", None);
    let mut tr_half = tr_none.clone();
    tr_half.events[0].refusal_code = Some(505);
    assert_ne!(tr_none.trace_digest(), tr_half.trace_digest());
}

#[test]
fn negative_replay_mismatch_keeps_both_traces_and_propagates_refusal_505_exit_9() {
    let part_recipe = FaultRecipe::at_boundary(
        "commit-partition",
        ProtocolBoundary::Commit,
        FaultClass::Partition,
        "indeterminate_505_reconcile",
    );
    let ev = run_reference_protocol(
        make_identity(55, &part_recipe, "neg.505"),
        part_recipe,
        &RunOptions::default(),
    );
    assert_eq!(ev.verdict, CaseVerdict::Pass);
    let pr = ev.propagated_refusal.as_ref().expect("propagated 505 refusal");
    assert_eq!(pr.code, 505);
    assert_eq!(pr.exit, 9);

    // Tamper one event in observed trace -> verify_replay fails keeping BOTH full traces + vt_ns.
    let mut tampered = ev.trace.clone();
    tampered.events[1].detail = "tampered_detail".to_owned();
    let err = verify_replay(&ev.trace, &tampered).expect_err("mismatch must fail");
    assert_ne!(err.expected_digest, err.observed_digest);
    assert_eq!(err.divergence.first_divergent_index, 1);
    assert_eq!(err.divergence.vt_ns, ev.trace.events[1].vt_ns);
    assert_eq!(err.expected_trace, ev.trace);
    assert_eq!(err.observed_trace, tampered);

    // Planted uncaught fault fails with `missed`.
    let torn = FaultRecipe::at_boundary(
        "commit-torn-segment",
        ProtocolBoundary::Commit,
        FaultClass::TornSegment,
        "short_write_reject_and_degrade",
    );
    let missed = run_reference_protocol(
        make_identity(77, &torn, "neg.missed"),
        torn,
        &RunOptions {
            plant_uncaught_fault: true,
            ..RunOptions::default()
        },
    );
    assert_eq!(missed.verdict, CaseVerdict::Fail);
    assert_eq!(missed.control, "missed");
    assert_eq!(
        missed.failure_reason.as_ref().map(CaseFailureReason::code),
        Some("missed")
    );
    let p542 = missed.propagated_refusal.as_ref().expect("propagated 542");
    assert_eq!(p542.code, 542);
    assert_eq!(p542.exit, 4);

    // W14-A-8: active fault with target_boundary: None and mis-targeted (boundary, class) fail closed.
    let no_target = FaultRecipe {
        id: "no-target-active".to_owned(),
        target_boundary: None,
        class: FaultClass::Crash,
        trial: 0,
        library: fpline_lab::reference_fault_library_digest(),
        expected_control: "never".to_owned(),
    };
    let nt_ev = run_reference_protocol(make_identity(81, &no_target, "neg.nt"), no_target, &RunOptions::default());
    assert_eq!(nt_ev.verdict, CaseVerdict::Fail);
    assert_eq!(nt_ev.failure_reason.as_ref().map(CaseFailureReason::code), Some("missed"));

    let wrong_pair = FaultRecipe::at_boundary("bad-pair", ProtocolBoundary::Reserve, FaultClass::TornSegment, "never");
    let wp_ev = run_reference_protocol(make_identity(82, &wrong_pair, "neg.wp"), wrong_pair, &RunOptions::default());
    assert_eq!(wp_ev.verdict, CaseVerdict::Fail);
    assert_eq!(wp_ev.control, "missed");

    // W14-A-9: LostUnflushedWrite must corrupt even all-zero and empty payloads.
    for payload in [b"".as_slice(), &[0u8; 32]] {
        let mut fs = fpline_lab::FaultDurableFs::default();
        fs.arm_fault(fpline_lab::DiskFaultMode::LostUnflushedWrite);
        let res = fpline_runtime::storage::publish_durable_with_fs(
            &mut fs,
            std::path::Path::new("/lab/zero"),
            "z.bin",
            payload,
            fpline_runtime::storage::IntegrityCheck::Blake3(hash(payload)),
            fpline_runtime::storage::DurabilityClass::Durable,
            false,
        );
        assert!(res.is_err(), "LostUnflushedWrite must be caught for len={}", payload.len());
    }
}

#[test]
fn golden_fixtures_oracles_and_basic_schedules_pinned() {
    verify_pinned_oracle_registry().expect("pinned 12 runtime-fed oracles match asupersync 0.7.0");
    let oracle_toml = include_str!("../../../fixtures/lab/oracles-asupersync-0.7.0.toml");
    let stack_lock = include_str!("../../../franken-stack.lock");
    let mut parsed_oracles = Vec::new();
    let mut in_oracles_arr = false;
    let mut fixture_ver = String::new();
    let mut fixture_ck = String::new();
    let mut fixture_rev = String::new();
    for raw in oracle_toml.lines() {
        let ln = raw.trim();
        if let Some(v) = ln.strip_prefix("asupersync_version = \"").and_then(|s| s.strip_suffix('"')) {
            fixture_ver = v.to_owned();
        } else if let Some(v) = ln.strip_prefix("asupersync_checksum = \"sha256:").and_then(|s| s.strip_suffix('"')) {
            fixture_ck = v.to_owned();
        } else if let Some(v) = ln.strip_prefix("asupersync_git_rev = \"").and_then(|s| s.strip_suffix('"')) {
            fixture_rev = v.to_owned();
        } else if ln == "oracles = [" {
            in_oracles_arr = true;
        } else if in_oracles_arr && ln == "]" {
            in_oracles_arr = false;
        } else if in_oracles_arr {
            let item = ln.trim_end_matches(',').trim().trim_matches('"');
            if !item.is_empty() {
                parsed_oracles.push(item.to_owned());
            }
        }
    }
    assert_eq!(fixture_ver, ASUPERSYNC_PINNED_VERSION);
    let as_row = stack_lock
        .split("[[foundation]]")
        .find(|blk| blk.contains("id = \"FD-AS-00\""))
        .expect("FD-AS-00 row in franken-stack.lock");
    let row_field = |key: &str| {
        as_row
            .lines()
            .find_map(|l| l.trim().strip_prefix(key)?.strip_prefix(" = \"")?.strip_suffix('"'))
            .unwrap_or_else(|| panic!("FD-AS-00 {key} in franken-stack.lock"))
    };
    // The fixture must name the exact FD-AS-00 identity: the crates.io checksum for a registry pin, or the full
    // git revision for a git pin (BD-950, owner decision 2026-12-25), and not the other.
    match row_field("posture") {
        "consume-registry" => {
            assert_eq!(fixture_ck, row_field("checksum"), "oracle fixture checksum drifted from franken-stack.lock");
            assert!(fixture_rev.is_empty(), "registry FD-AS-00 but the oracle fixture names a git rev");
        }
        "consume-git" => {
            assert_eq!(fixture_rev, row_field("git_rev"), "oracle fixture git rev drifted from franken-stack.lock");
            assert!(fixture_ck.is_empty(), "git FD-AS-00 but the oracle fixture names a crates.io checksum");
        }
        other => panic!("FD-AS-00 posture {other:?} is neither consume-registry nor consume-git"),
    }
    let expected_oracles: Vec<String> = PINNED_RUNTIME_FED_ORACLES.iter().map(|s| (*s).to_owned()).collect();
    assert_eq!(parsed_oracles, expected_oracles, "oracle fixture must match exact 12 pinned names in order");

    // W14-LAB-10: entry-by-entry parsing of protocol-faults.toml (exact 20 rows, all fields + ci_matrix=true).
    let faults_toml = include_str!("../../../fixtures/lab/protocol-faults.toml");
    let mut parsed_recipes: Vec<(String, String, String, String, String)> = Vec::new();
    for blk in faults_toml.split("[[recipe]]").skip(1) {
        let mut fields = std::collections::BTreeMap::new();
        for raw in blk.lines() {
            let ln = raw.trim();
            if ln.is_empty() || ln.starts_with('#') {
                continue;
            }
            if let Some((k, v)) = ln.split_once(" = ") {
                fields.insert(k.trim().to_owned(), v.trim().trim_matches('"').to_owned());
            }
        }
        parsed_recipes.push((
            fields.remove("id").expect("recipe id"),
            fields.remove("boundary").expect("recipe boundary"),
            fields.remove("class").expect("recipe class"),
            fields.remove("control").expect("recipe control"),
            fields.remove("ci_matrix").expect("recipe ci_matrix"),
        ));
    }
    let catalog = FaultRecipe::full_reference_catalog();
    assert_eq!(parsed_recipes.len(), catalog.len(), "exact recipe count mismatch");
    for (row, recipe) in parsed_recipes.iter().zip(catalog.iter()) {
        assert_eq!(row.0, recipe.id);
        assert_eq!(row.1, recipe.target_boundary.map_or("none", ProtocolBoundary::as_str));
        assert_eq!(row.2, recipe.class.as_str());
        assert_eq!(row.3, recipe.expected_control);
        assert_eq!(row.4, "true", "recipe {} must have ci_matrix = true for AC-1", recipe.id);
    }

    // W14-LAB-10: entry-by-entry id -> pinned_trace_digest check for basic-schedules/manifest.toml.
    let (code, lock) = test_digests();
    let basic_toml = include_str!("../../../fixtures/lab/basic-schedules/manifest.toml");
    let mut pinned_map = std::collections::BTreeMap::new();
    for blk in basic_toml.split("[[schedule]]").skip(1) {
        let (mut id, mut dig) = (None, None);
        for raw in blk.lines() {
            let ln = raw.trim();
            if let Some(v) = ln.strip_prefix("id = \"").and_then(|s| s.strip_suffix('"')) {
                id = Some(v.to_owned());
            } else if let Some(v) = ln.strip_prefix("pinned_trace_digest = \"").and_then(|s| s.strip_suffix('"')) {
                dig = Some(v.to_owned());
            }
        }
        let prev = pinned_map.insert(id.expect("schedule id"), dig.expect("pinned_trace_digest"));
        assert!(prev.is_none(), "duplicate schedule id in manifest.toml");
    }
    assert_eq!(pinned_map.len(), BasicScheduleKind::ALL.len());
    let mut mismatches = Vec::new();
    for kind in BasicScheduleKind::ALL {
        let ev1 = run_basic_schedule(kind, 42, code, lock);
        let ev2 = run_basic_schedule(kind, 42, code, lock);
        assert_eq!(ev1.verdict, CaseVerdict::Pass);
        assert_eq!(ev1.trace_digest, ev2.trace_digest);
        let actual = format!("blake3:{}", ev1.trace_digest.to_hex());
        let expected = pinned_map.get(kind.as_str()).map(String::as_str).unwrap_or("");
        if actual != expected {
            mismatches.push(format!("{} -> pinned_trace_digest = \"{actual}\" (was \"{expected}\")", kind.as_str()));
        }
        // W14-LAB-06: altering code_digest or stack_lock_digest MUST change trace_digest!
        let alt_code = run_basic_schedule(kind, 42, hash(b"wrong-code"), lock);
        let alt_lock = run_basic_schedule(kind, 42, code, hash(b"wrong-lock"));
        assert_ne!(ev1.trace_digest, alt_code.trace_digest);
        assert_ne!(ev1.trace_digest, alt_lock.trace_digest);
    }
    assert!(
        mismatches.is_empty(),
        "basic-schedules/manifest.toml mismatches:\n{}",
        mismatches.join("\n")
    );
}

#[test]
fn manifest_validation_and_testlog_sealed_commitment_roundtrip() {
    let manifest = LabTestManifest::new(vec![REF_COMMIT_LAB_TEST]).expect("valid manifest");
    assert_eq!(manifest.entries().len(), 1);
    assert_eq!(manifest.digest(), manifest.digest());
    assert!(LabTestManifest::new(vec![]).is_err());
    assert!(LabTestManifest::new(vec![REF_COMMIT_LAB_TEST, REF_COMMIT_LAB_TEST]).is_err());
    // W14-LAB-14: blank build_profile and duplicate boundaries rejected.
    let mut blank_prof = REF_COMMIT_LAB_TEST;
    blank_prof.build_profile = "   ";
    assert!(LabTestManifest::new(vec![blank_prof]).is_err());
    let mut dup_b = REF_COMMIT_LAB_TEST;
    dup_b.boundaries = &[ProtocolBoundary::Reserve, ProtocolBoundary::Reserve];
    assert!(LabTestManifest::new(vec![dup_b]).is_err());

    let recipe = FaultRecipe::no_fault();
    let ev = run_reference_protocol(make_identity(12, &recipe, "log"), recipe, &RunOptions::default());
    let open_rec = record_from_case("2026-12-08T00:00:00.000Z", "BD-029.test", 0, "open", None, ev.trace_digest, "spec:BD-029", &ev).unwrap();
    let comm = hash(b"sealed-seed-commitment-do-not-reveal-raw");
    let sealed_rec = record_from_case("2026-12-08T00:00:00.000Z", "BD-029.test", 1, "sealed", Some(comm), ev.trace_digest, "spec:BD-029", &ev).unwrap();
    let (bytes, _dig) = encode_log_with_digest(&[open_rec, sealed_rec]).unwrap();
    let decoded = testlog::decode(&bytes).unwrap();
    assert_eq!(decoded.len(), 2);
    assert_eq!(decoded[0].get("seed"), Some(&SeedTag::Lab(12).to_value()));
    assert_eq!(decoded[1].get("seed"), Some(&SeedTag::Commitment(comm).to_value()));
    let open = String::from_utf8(decoded[0].encode_line().unwrap()).unwrap();
    let sealed = String::from_utf8(decoded[1].encode_line().unwrap()).unwrap();
    assert!(open.contains("bat_lab_0012"));
    assert!(!sealed.contains("bat_lab_0012"));
    assert!(sealed.contains(&hash(b"bat_lab_0012").to_hex()));
    // W14-LAB-13: compute_inputs_digest rejects NFD input strings.
    let nfd = std::collections::BTreeMap::from([("cafe\u{0301}".to_owned(), format!("blake3:{}", hash(b"x").to_hex()))]);
    assert!(fpline_lab::compute_inputs_digest(&nfd).is_err());
    // W14-LAB-01: failure reason constant matches testlog_v1.py::CRASH_PACK_UNAVAILABLE literally.
    assert_eq!(fpline_lab::e2e::CRASH_PACK_UNAVAILABLE_MSG, "crash pack could not be persisted");
}

#[test]
fn fault_durable_fs_crash_rollback_and_os_parity() {
    use fpline_runtime::storage::{DurableFs, FlushMode, PersistFault};
    use std::path::Path;
    let mut fs = fpline_lab::FaultDurableFs::new(FlushMode::PosixFsyncDir);
    // Missing read_bytes -> VerificationFailed; missing remove_file -> UnlinkFailed.
    assert!(matches!(fs.read_bytes(Path::new("/a/missing")), Err(PersistFault::VerificationFailed { .. })));
    assert!(matches!(fs.remove_file(Path::new("/a/missing")), Err(PersistFault::UnlinkFailed { .. })));
    // write_temp rejects overwriting existing file; CurDir `./x` matches `x`.
    assert_eq!(fs.write_temp(Path::new("./x.tmp"), b"abc").unwrap(), 3);
    assert!(fs.exists(Path::new("x.tmp")));
    assert!(matches!(fs.write_temp(Path::new("x.tmp"), b"def"), Err(PersistFault::WriteError { .. })));
    // Unflushed write dropped on simulate_crash().
    fs.simulate_crash();
    assert!(!fs.exists(Path::new("x.tmp")));
    // Rename checks source existence BEFORE consuming armed RenameError.
    fs.arm_fault(fpline_lab::DiskFaultMode::RenameError);
    assert!(matches!(fs.rename(Path::new("/a/absent"), Path::new("/a/dst")), Err(PersistFault::RenameFailed { .. })));
    assert!(!fs.fault_fired(), "absent rename must not consume RenameError");
    fs.write_temp(Path::new("/a/src.tmp"), b"hi").unwrap();
    fs.flush_file(Path::new("/a/src.tmp"), FlushMode::PosixFsyncDir).unwrap();
    assert!(matches!(fs.rename(Path::new("/a/src.tmp"), Path::new("/a/dst")), Err(PersistFault::RenameFailed { .. })));
    assert!(fs.fault_fired());
    // Successful rename without flush_dir is dropped on simulate_crash(); with flush_dir it survives.
    fs.rename(Path::new("/a/src.tmp"), Path::new("/a/dst")).unwrap();
    assert!(fs.exists(Path::new("/a/dst")));
    assert!(!fs.durable_files().contains_key(Path::new("/a/dst")));
    fs.simulate_crash();
    assert!(!fs.exists(Path::new("/a/dst")));
    fs.write_temp(Path::new("/a/src2.tmp"), b"ok").unwrap();
    fs.flush_file(Path::new("/a/src2.tmp"), FlushMode::PosixFsyncDir).unwrap();
    fs.rename(Path::new("/a/src2.tmp"), Path::new("/a/dst")).unwrap();
    fs.flush_dir(Path::new("/a"), FlushMode::PosixFsyncDir).unwrap();
    fs.simulate_crash();
    assert_eq!(fs.read_bytes(Path::new("/a/dst")).unwrap(), b"ok");
    // Unlink without flush_dir restores file on simulate_crash().
    fs.remove_file(Path::new("/a/dst")).unwrap();
    assert!(!fs.exists(Path::new("/a/dst")));
    fs.simulate_crash();
    assert_eq!(fs.read_bytes(Path::new("/a/dst")).unwrap(), b"ok");
    // flush_dir rejects empty, `..`, and path occupied by a regular file.
    assert!(matches!(fs.flush_dir(Path::new(""), FlushMode::PosixFsyncDir), Err(PersistFault::InvalidPath { .. })));
    assert!(matches!(fs.flush_dir(Path::new("/a/../b"), FlushMode::PosixFsyncDir), Err(PersistFault::InvalidPath { .. })));
    assert!(matches!(fs.flush_dir(Path::new("/a/dst"), FlushMode::PosixFsyncDir), Err(PersistFault::InvalidPath { .. })));

    // W15-LAB-1: unlink + unflushed recreate + flush_dir + crash must drop the un-synced file & respect unlink.
    fs.remove_file(Path::new("/a/dst")).unwrap();
    fs.write_temp(Path::new("/a/dst"), b"unflushed-new").unwrap();
    fs.flush_dir(Path::new("/a"), FlushMode::PosixFsyncDir).unwrap();
    fs.simulate_crash();
    assert!(!fs.exists(Path::new("/a/dst")), "unflushed write_temp after unlink must not resurrect old durable bytes");

    // W15-LAB-1: unflushed rename overwriting durable file + flush_dir + crash must not resurrect stale durable bytes.
    fs.write_temp(Path::new("/a/v1.tmp"), b"v1").unwrap();
    fs.flush_file(Path::new("/a/v1.tmp"), FlushMode::PosixFsyncDir).unwrap();
    fs.rename(Path::new("/a/v1.tmp"), Path::new("/a/live")).unwrap();
    fs.flush_dir(Path::new("/a"), FlushMode::PosixFsyncDir).unwrap();
    fs.write_temp(Path::new("/a/v2.tmp"), b"v2-unflushed").unwrap();
    fs.rename(Path::new("/a/v2.tmp"), Path::new("/a/live")).unwrap();
    fs.flush_dir(Path::new("/a"), FlushMode::PosixFsyncDir).unwrap();
    fs.simulate_crash();
    assert!(!fs.exists(Path::new("/a/live")), "unflushed rename over durable + flush_dir must unlink stale v1");

    // W15-LAB-1: arm_fault_after(skip=1, ...) skips the first matching flush and fires on the second.
    fs.arm_fault_after(1, fpline_lab::DiskFaultMode::FileFlushError);
    fs.write_temp(Path::new("/a/s0.tmp"), b"zero").unwrap();
    fs.flush_file(Path::new("/a/s0.tmp"), FlushMode::PosixFsyncDir).unwrap();
    assert!(!fs.fault_fired());
    fs.write_temp(Path::new("/a/s1.tmp"), b"one").unwrap();
    assert!(fs.flush_file(Path::new("/a/s1.tmp"), FlushMode::PosixFsyncDir).is_err());
    assert!(fs.fault_fired());

    // W15-LAB-2: plant_obligation_leak combined with halt_before: Some(Publish) still leaks and fails oracle.
    let nof = FaultRecipe::no_fault();
    let leak_ev = run_reference_protocol(
        make_identity(99, &nof, "w15.leak_halt"),
        nof,
        &RunOptions {
            plant_obligation_leak: true,
            halt_before: Some(ProtocolBoundary::Publish),
            ..RunOptions::default()
        },
    );
    assert_eq!(leak_ev.verdict, CaseVerdict::Fail);
}

#[test]
fn chaos_profiles_and_full_input_digest_binding() {
    let (code, lock) = test_digests();
    let nof = FaultRecipe::no_fault();
    let off = run_reference_protocol(make_identity(5, &nof, "ch"), nof.clone(), &RunOptions::default());
    let mut saw_vt_shift = false;
    for seed in 0u64..24 {
        let mut id_l = make_identity(seed, &nof, "ch");
        id_l.chaos = ChaosProfile::Light;
        let ev_l = run_reference_protocol(id_l.clone(), nof.clone(), &RunOptions::default());
        let ev_l2 = run_reference_protocol(id_l, nof.clone(), &RunOptions::default());
        assert_eq!(ev_l.verdict, CaseVerdict::Pass);
        assert!(ev_l.scheduler_steps > 0);
        verify_replay(&ev_l.trace, &ev_l2.trace).expect("Light chaos exact replay");
        let mut id_h = make_identity(seed, &nof, "ch");
        id_h.chaos = ChaosProfile::Heavy;
        let ev_h = run_reference_protocol(id_h.clone(), nof.clone(), &RunOptions::default());
        let ev_h2 = run_reference_protocol(id_h, nof.clone(), &RunOptions::default());
        assert_eq!(ev_h.verdict, CaseVerdict::Pass);
        verify_replay(&ev_h.trace, &ev_h2.trace).expect("Heavy chaos exact replay");
        if seed == 5 {
            assert_ne!(off.trace_digest, ev_l.trace_digest);
            assert_ne!(ev_l.trace_digest, ev_h.trace_digest);
        }
        if ev_h.vt_ns != off.vt_ns {
            saw_vt_shift = true;
        }
    }
    assert!(saw_vt_shift, "ChaosProfile::Heavy must execute live scheduler chaos hooks");

    // W14-LAB-06: full 256-bit input_digest affects trace_digest even on reserve-cancel abort.
    let rc = FaultRecipe::at_boundary("reserve-cancel", ProtocolBoundary::Reserve, FaultClass::Cancel, "obligation_abort_on_cancel");
    let b1 = [0x11u8; 32];
    let mut b2 = b1;
    b2[31] ^= 0x01;
    let id1 = CaseIdentity::new(9, REF_PROTOCOL_ID, LabSuiteKind::Commit, "lab-only", "s", "reserve-cancel", fpline_core::Digest::from_bytes(b1), hash(b"st"), code, lock, ChaosProfile::Off);
    let id2 = CaseIdentity::new(9, REF_PROTOCOL_ID, LabSuiteKind::Commit, "lab-only", "s", "reserve-cancel", fpline_core::Digest::from_bytes(b2), hash(b"st"), code, lock, ChaosProfile::Off);
    assert_ne!(
        run_reference_protocol(id1, rc.clone(), &RunOptions::default()).trace_digest,
        run_reference_protocol(id2, rc, &RunOptions::default()).trace_digest,
    );
}

#[test]
fn ci_matrix_1000_seeds_and_dpor_sample_visit_all_boundaries() {
    let (code, lock) = test_digests();
    let recipes = FaultRecipe::ci_boundary_recipes();
    assert_eq!(recipes.len(), 20, "AC-1 requires all 20 reference recipes in CI matrix");
    let summary = run_ci_matrix(&recipes, code, lock, "lab-only");
    assert_eq!(summary.seed_count, 1_000);
    assert_eq!(summary.total_cases, 20_000);
    assert_eq!(summary.failed_cases, 0, "first failure: {:?}", summary.first_failure);
    assert_eq!(summary.passed_cases, 20_000);
    assert_eq!(summary.exact_replays, 20_000);
    assert!(summary.is_complete());
    assert_eq!(summary.boundary_hits[&ProtocolBoundary::Reserve], 20_000);
    assert_eq!(summary.boundary_hits[&ProtocolBoundary::Commit], 17_000);
    assert_eq!(summary.boundary_hits[&ProtocolBoundary::Publish], 10_000);
    assert_eq!(summary.total_vt_ns, 47_000_000_000);
    assert!(!run_ci_matrix(&[], code, lock, "lab-only").is_complete());
    for b in ProtocolBoundary::ALL {
        assert!(
            summary.boundary_hits[&b] >= 1_000,
            "boundary {:?} visited only {} times",
            b,
            summary.boundary_hits[&b]
        );
    }

    let dpor = run_dpor_exploration(0, 25);
    assert_eq!(dpor.configured_nightly_cases, 10_000);
    assert_eq!(dpor.executed_runs, 25);
    assert!(dpor.unique_classes >= 1);
    assert!(dpor.distinct_orders >= 2, "concurrent protocol DPOR must explore >=2 distinct interleavings, got {}", dpor.distinct_orders);
    assert_eq!(dpor.violations, 0);
    for b in ProtocolBoundary::ALL {
        assert_eq!(dpor.boundary_hits[&b], 25);
    }
    let dpor2 = run_dpor_exploration(0, 25);
    assert_eq!(dpor.summary_digest, dpor2.summary_digest);
}

#[test]
fn replay_checks_more_than_trace_or_copied_pass() {
    let recipe = FaultRecipe::no_fault();
    let id = make_identity(92, &recipe, "replay.check");
    let run = run_reference_protocol(id, recipe, &RunOptions::default());
    assert_eq!(run.verdict, CaseVerdict::Pass);
    for invalid in ["NaN", "01", "-1", "1.230", "0.0001"] {
        let opts = RunOptions { elapsed_ms_override: Some(invalid.into()), ..RunOptions::default() };
        let bad = run_reference_protocol(run.identity.clone(), run.recipe.clone(), &opts);
        assert_eq!(bad.verdict, CaseVerdict::Fail);
        assert_eq!(bad.trace_digest, run.trace_digest);
        assert_eq!(bad.failure_reason, Some(CaseFailureReason::InconsistentEvidence { field: "elapsed_ms" }));
    }
    let record = |ev: &fpline_lab::CaseEvidence, expected| {
        record_from_case(
            "2026-12-08T00:00:00.000Z", "BD-029.check", 1, "replay.check",
            None, expected, "spec:BD-029", ev,
        ).expect("self-checked record")
    };
    let wrong = record(&run, hash(b"some other schedule"));
    assert_eq!(wrong.get("verdict").and_then(testlog::Value::as_str), Some("FAIL"));
    assert_eq!(wrong.get("reason").and_then(testlog::Value::as_str), Some("trace_digest_mismatch"));

    let mut changed = run.clone();
    changed.elapsed_ms = "99999.125".into();
    assert_eq!(run.replay_difference(&changed), None);
    changed.committed_state_digest = hash(b"other durable cut");
    assert_eq!(run.replay_difference(&changed), Some(CaseFailureReason::ReplayDivergence {
        index: run.trace.events.len(), vt_ns: run.vt_ns,
    }));
    let mut shifted = run.clone();
    shifted.trace.events[1].detail = "unexpected event".into();
    shifted.trace_digest = shifted.trace.trace_digest();
    assert_eq!(run.replay_difference(&shifted), Some(CaseFailureReason::ReplayDivergence {
        index: 1, vt_ns: run.trace.events[1].vt_ns,
    }));

    for defect in ["duplicate", "missing", "violation", "stale_digest", "recipe", "control", "batch", "branch"] {
        let mut copy = run.clone();
        match defect {
            "duplicate" => copy.oracle_observations[2] = copy.oracle_observations[0].clone(),
            "missing" => { assert!(copy.oracle_observations.pop().is_some()); }
            "batch" => copy.reconciled_batch_id = "unrelated".into(),
            "branch" => copy.observed_branch = "skipped".into(),
            "violation" => copy.oracle_observations[0].violation = Some("unexpected".into()),
            "stale_digest" => copy.trace.events[0].vt_ns += 1,
            "recipe" => copy.recipe.id = "wrong".into(),
            "control" => copy.control = "missed".into(),
            _ => unreachable!(),
        }
        assert!(copy.replay_difference(&copy).is_some(), "{defect}");
        let failed = record(&copy, run.trace_digest);
        assert_eq!(failed.get("verdict").and_then(testlog::Value::as_str), Some("FAIL"), "{defect}");
        assert_ne!(failed.get("decision").and_then(testlog::Value::as_str), Some("admitted"));
    }
}

#[test]
fn controls_and_targets_are_measured_for_every_recipe() {
    for stop in ProtocolBoundary::ALL {
        let recipe = FaultRecipe::no_fault();
        let opts = RunOptions { halt_before: Some(stop), ..RunOptions::default() };
        let ev = run_reference_protocol(make_identity(0, &recipe, "halt"), recipe, &opts);
        assert_eq!(ev.verdict, CaseVerdict::Fail);
        assert_eq!(ev.failure_reason, Some(CaseFailureReason::BoundaryNotReached { target: stop }));
    }
    let recipes = FaultRecipe::ci_boundary_recipes();
    let run = |recipe: &FaultRecipe| run_reference_protocol(
        make_identity(0, recipe, "recovery"), recipe.clone(), &RunOptions::default(),
    );
    let durable = run(&recipes[0]);
    let empty = run(&recipes[1]);
    assert_ne!(empty.committed_state_digest, durable.committed_state_digest);
    for recipe in recipes {
        let case = run(&recipe);
        let expected_commit = recipe.class == FaultClass::None || recipe.class == FaultClass::Replay
            || (recipe.target_boundary == Some(ProtocolBoundary::Publish)
                && recipe.class != FaultClass::FailedDirPublish);
        let cut = if expected_commit { &durable } else { &empty };
        assert_eq!(case.verdict, CaseVerdict::Pass, "{}", recipe.id);
        assert_eq!(case.committed_state_digest, cut.committed_state_digest, "{}", recipe.id);
        assert_eq!(case.reconciled_batch_id, "bat_lab_0000");
        let refusal = match recipe.class {
            FaultClass::Partition => Some((505, 9, "Indeterminate")),
            FaultClass::TornSegment | FaultClass::LostWrite | FaultClass::ReorderedWrite
                | FaultClass::FlushError | FaultClass::FailedDirPublish => Some((542, 4, "WriterDegraded")),
            _ => None,
        };
        assert_eq!(case.propagated_refusal.as_ref().map(|r| (r.code, r.exit, r.title.as_str())),
                   refusal, "{}", recipe.id);
        let mut wrong = recipe.clone();
        wrong.expected_control = "wrong_control".into();
        assert_eq!(run(&wrong).failure_reason,
                   Some(CaseFailureReason::InconsistentEvidence { field: "control" }));
        let mut id = make_identity(0, &recipe, "recovery");
        id.fault_recipe_id = "unrelated".into();
        let drift = run_reference_protocol(id, recipe, &RunOptions::default());
        assert_eq!(drift.failure_reason,
                   Some(CaseFailureReason::InconsistentEvidence { field: "recipe_id" }));
    }
}
