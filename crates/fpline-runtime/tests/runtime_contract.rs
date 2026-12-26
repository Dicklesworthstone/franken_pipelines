//! Comprehensive BD-022 contract tests for `fpline-runtime`.
#![forbid(unsafe_code)]

use fpline_core::hash;
use fpline_runtime::budget::{
    BatchLookupError, BatchStatus, BatchStatusLedger, BudgetClass, CommitOutcome,
    DURABLE_COMMIT_DEADLINE_MS, DURABLE_COMMIT_PRIORITY, EpisodicBuffer, RuntimeRefusalCode,
    SIMWORKER_CORES, SIMWORKER_DEADLINE_SECS, SIMWORKER_MEMORY_BYTES, evaluate_simworker_budget,
};
use fpline_runtime::caps::{
    CapabilityKind, CapabilityRow, LawCaps, RegionKind, harvest_cx, law_cx, ledger_writer_cx,
    narrow_cx, object_store_cx, operations_cx, projection_cx,
};
use fpline_runtime::region::{
    ChildFailure, MAX_RESTARTS_PER_WINDOW, NodeSupervisor, ProjectionStatus, SupervisorTopology,
    WriterStatus,
};
use fpline_runtime::storage::{
    BackendManifest, BackendSupportStatus, DurabilityClass, DurableFs, FlushMode, IntegrityCheck,
    PersistFault, crc32c_portable, publish_durable, publish_durable_with_fs, unlink_durable_with_fs,
};
use fpline_runtime::{Cx, Time, with_root_cx};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::time::Duration;

#[test]
fn fd_as_00_matches_the_golden_stack_row_and_locked_identity() {
    // A lockfile identity is necessary but cannot certify the isolated
    // per-process feature closure, which requires an INT-AS-001 witness.
    let pin = include_str!("../../../golden/runtime/fd-as-00.lock");
    let stack = include_str!("../../../franken-stack.lock");
    let cargo = include_str!("../../../Cargo.lock");
    let mut rows = stack.split_inclusive("\n\n").filter(|row| {
        row.lines().any(|line| line == "id = \"FD-AS-00\"")
    });
    assert_eq!(rows.next().and_then(|row| row.strip_suffix('\n')), Some(pin));
    assert!(rows.next().is_none(), "duplicate FD-AS-00 stack row");
    let mut packages = cargo.split("[[package]]\n").filter(|pkg| {
        pkg.lines().any(|line| line == "name = \"asupersync\"")
    });
    let package = packages.next().expect("missing asupersync package");
    assert!(packages.next().is_none(), "duplicate locked asupersync identity");
    assert!(package.lines().any(|line| line == "version = \"0.7.0\""));
    let value = |field: &str| {
        pin.lines()
            .find_map(|line| line.strip_prefix(field))
            .and_then(|v| v.strip_prefix('"')?.strip_suffix('"'))
            .unwrap_or_else(|| panic!("FD-AS-00 row lacks {field}"))
    };
    match value("posture = ") {
        "consume-registry" => {
            for field in ["source = ", "checksum = "] {
                let expected = pin.lines().find(|line| line.starts_with(field)).unwrap();
                assert_eq!(package.lines().find(|line| line.starts_with(field)), Some(expected));
            }
        }
        // BD-950 (owner decision 2026-12-25): a git revision has no crates.io checksum, so the lock must name
        // exactly the row's repository at its full 40-hex rev, and carry no checksum line at all.
        "consume-git" => {
            let (repo, rev) = (value("source = "), value("git_rev = "));
            assert!(rev.len() == 40 && rev.bytes().all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase()));
            assert_eq!(value("checksum = "), "");
            let expected = format!("source = \"git+{repo}?rev={rev}#{rev}\"");
            assert_eq!(
                package.lines().find(|line| line.starts_with("source = ")),
                Some(expected.as_str())
            );
            assert!(!package.lines().any(|line| line.starts_with("checksum = ")));
        }
        other => panic!("FD-AS-00 posture {other:?} is neither consume-registry nor consume-git"),
    }
}

#[test]
fn region_caps_enforce_exact_39_9_rows_and_narrowing() {
    // Compile-time monotone narrowing on real asupersync::Cx inside a live asupersync runtime:
    with_root_cx(|root| {
        let _law = law_cx(root);
        let _writer = ledger_writer_cx(root);
        let _obj = object_store_cx(root);
        let _proj = projection_cx(root);
        let _harv = harvest_cx(root);
        let _ops = operations_cx(root);
        // Narrowing from OperationsCaps -> LawCaps succeeds (monotone subset):
        let ops = operations_cx(root);
        let _narrowed_law: Cx<LawCaps> = narrow_cx(&ops);
    })
    .expect("asupersync root cx execution");

    // LawRegion denies TIME, REMOTE, RANDOM, IO, SPAWN:
    for cap in [
        CapabilityKind::Spawn,
        CapabilityKind::Time,
        CapabilityKind::Random,
        CapabilityKind::Io,
        CapabilityKind::Remote,
    ] {
        assert!(RegionKind::Law.require(cap).is_err(), "Law must deny {cap:?}");
        assert!(
            RegionKind::EngineRun.require(cap).is_err(),
            "EngineRun must deny {cap:?}"
        );
    }

    // HarvestRegion is the SOLE leaf region with REMOTE:
    let remote_regions: Vec<_> = RegionKind::ALL_LEAVES
        .into_iter()
        .filter(|r| r.capability_row().remote)
        .collect();
    assert_eq!(remote_regions, vec![RegionKind::Harvest]);

    // OperationsRegion is the SOLE leaf region with RANDOM inside fplined:
    let random_regions: Vec<_> = RegionKind::ALL_LEAVES
        .into_iter()
        .filter(|r| r.capability_row().random)
        .collect();
    assert_eq!(random_regions, vec![RegionKind::Operations]);

    // Verify exact 5-bit rows against §39.9:
    assert_eq!(
        RegionKind::LedgerWriter.capability_row(),
        CapabilityRow::new(false, true, false, true, false)
    );
    assert_eq!(
        RegionKind::Combiner.capability_row(),
        CapabilityRow::new(false, true, false, true, false)
    );
    assert_eq!(
        RegionKind::ObjectStore.capability_row(),
        CapabilityRow::new(false, false, false, true, false)
    );
    assert_eq!(
        RegionKind::Projection.capability_row(),
        CapabilityRow::new(true, false, false, true, false)
    );
    assert_eq!(
        RegionKind::Harvest.capability_row(),
        CapabilityRow::new(false, true, false, true, true)
    );
    assert_eq!(
        RegionKind::Operations.capability_row(),
        CapabilityRow::new(true, true, true, true, false)
    );
}

#[test]
fn restart_window_escalates_on_sixth_panic_within_60s_and_never_restarts_seventh() {
    let mut sup = NodeSupervisor::new();
    assert_eq!(sup.node_topology(), SupervisorTopology::OneForOne);
    assert_eq!(sup.storage_topology(), SupervisorTopology::RestForOne);
    assert_eq!(sup.authority_topology(), SupervisorTopology::RestForOne);

    sup.register_writer("CELL-FIL", "writer-fil-1", 42)
        .expect("register writer");
    let ops_gen_before = sup.operations_generation();

    // First 5 panics within 60s are allowed and restart downstream projections (rest_for_one).
    for i in 1..=MAX_RESTARTS_PER_WINDOW {
        let now_ns = u64::from(i) * 5_000_000_000;
        let generation = sup
            .report_writer_failure(
                "CELL-FIL",
                now_ns,
                ChildFailure::TransientPanic {
                    detail: format!("panic #{i}"),
                },
            )
            .expect("within 5-restart budget");
        assert_eq!(generation, u64::from(i) + 1);
        assert_eq!(sup.projection_generation(), u64::from(i) + 1);
        assert_eq!(sup.operations_generation(), ops_gen_before);
    }
    assert_eq!(sup.writer_restart_count("CELL-FIL"), 5);

    // 6th panic within 60s escalates to read-only degraded mode (542, exit 4).
    let err6 = sup
        .report_writer_failure(
            "CELL-FIL",
            30_000_000_000,
            ChildFailure::TransientPanic {
                detail: "panic #6".to_owned(),
            },
        )
        .expect_err("6th failure must escalate");
    assert_eq!(err6.code, RuntimeRefusalCode::WriterDegraded);
    assert_eq!(err6.exit_code(), 4);
    assert_eq!(err6.context.as_deref(), Some("CELL-FIL"));
    assert_eq!(err6.last_verified_seq, Some(42));
    assert!(err6.fix_commands.iter().any(|c| c == "fpline doctor"));
    assert!(
        err6.fix_commands
            .iter()
            .any(|c| c.contains("fpline log verify") && c.contains("CELL-FIL"))
    );

    // 7th attempt never restarts: still degraded with restart count pinned at 5.
    let err7 = sup
        .report_writer_failure(
            "CELL-FIL",
            31_000_000_000,
            ChildFailure::TransientPanic {
                detail: "panic #7".to_owned(),
            },
        )
        .expect_err("no 7th start allowed");
    assert_eq!(err7.code, RuntimeRefusalCode::WriterDegraded);
    assert_eq!(sup.writer_restart_count("CELL-FIL"), 5);
    assert!(matches!(
        sup.writer_status("CELL-FIL"),
        Some(WriterStatus::Degraded { last_verified_seq: 42, .. })
    ));
    assert_eq!(sup.operations_generation(), ops_gen_before);
}

#[test]
fn persistence_fault_degrades_immediately_without_silent_restart() {
    let mut sup = NodeSupervisor::new();
    sup.register_writer("CELL-SRC", "writer-src-1", 7)
        .expect("register");

    let err = sup
        .report_writer_failure(
            "CELL-SRC",
            1_000_000_000,
            ChildFailure::PersistenceFault {
                detail: "short write on segment".to_owned(),
            },
        )
        .expect_err("persistence fault must immediately degrade");
    assert_eq!(err.code, RuntimeRefusalCode::WriterDegraded);
    assert_eq!(err.exit_code(), 4);
    assert_eq!(sup.writer_restart_count("CELL-SRC"), 0);
    assert_eq!(sup.active_writer_count("CELL-SRC"), 0);

    // Subsequent commits fail closed with 542.
    let commit_err = sup
        .record_verified_commit("CELL-SRC", 8)
        .expect_err("degraded writer must refuse commits");
    assert_eq!(commit_err.code, RuntimeRefusalCode::WriterDegraded);
    assert_eq!(commit_err.exit_code(), 4);
}

#[test]
fn operations_survive_writer_degradation_and_harvest_restarts() {
    let mut sup = NodeSupervisor::new();
    sup.register_writer("CELL-REG", "writer-reg-1", 10)
        .expect("register");
    sup.register_harvest_source("ferc.ecollection");
    sup.set_projection_ready(10);

    // Harvest restart leaves storage and operations completely untouched (NodeRegion one_for_one).
    let harv_gen = sup.report_harvest_failure("ferc.ecollection", 1_000);
    assert_eq!(harv_gen, 2);
    assert_eq!(sup.operations_generation(), 1);
    assert_eq!(sup.projection_generation(), 1);

    // Fresh read ahead of high-water mark returns 540 ProjectionBehind (exit 4).
    let behind = sup
        .check_fresh_read("CELL-REG", 11)
        .expect_err("behind must return 540");
    assert_eq!(behind.code, RuntimeRefusalCode::ProjectionBehind);
    assert_eq!(behind.exit_code(), 4);

    // Degrade writer; OperationsRegion doctor probe and 541 ProjectionRebuilding remain responsive.
    let _ = sup.report_writer_failure(
        "CELL-REG",
        2_000,
        ChildFailure::PersistenceFault {
            detail: "dir flush error".to_owned(),
        },
    );
    let doctor = sup.doctor_probe();
    assert_eq!(doctor.operations_generation, 1);
    assert_eq!(doctor.degraded_contexts.get("CELL-REG"), Some(&10));
    assert_eq!(
        doctor.projection_status,
        ProjectionStatus::Rebuilding {
            last_verified_seq: 10
        }
    );

    let rebuilding = sup
        .check_fresh_read("CELL-REG", 10)
        .expect_err("rebuilding must return 541");
    assert_eq!(rebuilding.code, RuntimeRefusalCode::ProjectionRebuilding);
    assert_eq!(rebuilding.exit_code(), 4);

    // Trace digest is deterministic and portable.
    let trace_digest = sup.trace().digest();
    assert_eq!(trace_digest, sup.trace().digest());
}

#[test]
fn single_writer_per_context_enforced() {
    let mut sup = NodeSupervisor::new();
    sup.register_writer("CELL-FIL", "writer-a", 1).expect("first writer");
    let conflict = sup
        .register_writer("CELL-FIL", "writer-b", 1)
        .expect_err("second concurrent writer must be refused");
    assert_eq!(conflict.code, RuntimeRefusalCode::WriterDegraded);
    assert_eq!(sup.active_writer_count("CELL-FIL"), 1);
}

#[test]
fn timeout_after_submit_returns_505_exit_9_and_reconciles_by_original_batch_id() {
    let mut ledger = BatchStatusLedger::new();
    let budget = BudgetClass::DurableCommit.to_asupersync_budget(Time::from_nanos(0));
    assert_eq!(budget.priority, DURABLE_COMMIT_PRIORITY);

    let st = ledger
        .submit("CELL-FIL", "bat_001", "principal-alpha")
        .expect("submit");
    assert_eq!(st, BatchStatus::InFlight);

    // Exceeding 250ms without proof of non-commit returns 505 (exit 9).
    let outcome = ledger.evaluate_durable_deadline(
        "CELL-FIL",
        "bat_001",
        Duration::from_millis(DURABLE_COMMIT_DEADLINE_MS + 1),
        false,
    );
    assert_eq!(outcome.exit_code(), 9);
    match outcome {
        CommitOutcome::Indeterminate { refusal, .. } => {
            assert_eq!(refusal.code, RuntimeRefusalCode::Indeterminate);
            assert_eq!(refusal.exit_code(), 9);
        }
        other => panic!("expected Indeterminate, got {other:?}"),
    }

    // Another principal cannot inspect or hijack the uncertain batch id.
    assert_eq!(
        ledger.lookup("CELL-FIL", "bat_001", "principal-beta"),
        Err(BatchLookupError::PrincipalMismatch {
            batch_id: "bat_001".to_owned()
        })
    );

    // Underlying commit completes -> status lookup settles to Committed; retry reuses same id.
    let digest = hash::hash(b"batch-001-canonical");
    ledger
        .mark_committed("CELL-FIL", "bat_001", "principal-alpha", 99, digest)
        .expect("mark committed");
    assert_eq!(
        ledger.lookup("CELL-FIL", "bat_001", "principal-alpha"),
        Ok(BatchStatus::Committed { seq: 99, digest })
    );
    // Resubmitting the same batch_id by the same principal returns the settled Committed status.
    assert_eq!(
        ledger.submit("CELL-FIL", "bat_001", "principal-alpha"),
        Ok(BatchStatus::Committed { seq: 99, digest })
    );
}

#[test]
fn definite_no_commit_returns_exit_6_not_505() {
    let mut ledger = BatchStatusLedger::new();
    ledger
        .submit("CELL-FIL", "bat_002", "principal-alpha")
        .expect("submit");
    ledger
        .mark_definite_absent("CELL-FIL", "bat_002", "principal-alpha")
        .expect("mark absent");

    let outcome = ledger.evaluate_durable_deadline(
        "CELL-FIL",
        "bat_002",
        Duration::from_millis(300),
        true,
    );
    assert_eq!(outcome.exit_code(), 6);
    assert!(matches!(
        outcome,
        CommitOutcome::DefiniteNoCommit { exit_code: 6, .. }
    ));
}

#[test]
fn episodic_budget_checkpoints_early_and_never_drops_batches() {
    let mut buf = EpisodicBuffer::new(128);
    let mut early_checkpoints = 0usize;
    for i in 0..1_000_u64 {
        let elapsed = if i % 10 == 0 {
            Duration::from_micros(1_500) // > 1ms triggers early checkpoint
        } else {
            Duration::from_micros(200)
        };
        if buf.push(i, elapsed) {
            early_checkpoints += 1;
        }
    }
    assert!(early_checkpoints >= 100);
    let chunks = buf.flush_all();
    let out: Vec<u64> = chunks.into_iter().flatten().collect();
    assert_eq!(buf.total_in(), 1_000);
    assert_eq!(buf.total_checkpointed(), 1_000);
    assert_eq!(out.len(), 1_000);
    assert_eq!(out, (0..1_000_u64).collect::<Vec<_>>());
}

#[test]
fn simworker_timeout_cancels_returns_506_and_publishes_no_cas_root() {
    let root = hash::hash(b"candidate-root");
    let over_time = evaluate_simworker_budget(
        Duration::from_secs(SIMWORKER_DEADLINE_SECS + 1),
        1024,
        4,
        Some(root),
    );
    assert!(over_time.cancelled);
    assert_eq!(over_time.published_cas_root, None);
    let refusal = over_time.refusal.expect("506 refusal");
    assert_eq!(refusal.code, RuntimeRefusalCode::SimworkerFailure);
    assert_eq!(refusal.exit_code(), 4);

    let over_mem = evaluate_simworker_budget(
        Duration::from_secs(10),
        SIMWORKER_MEMORY_BYTES + 1,
        4,
        Some(root),
    );
    assert!(over_mem.cancelled);
    assert_eq!(over_mem.published_cas_root, None);

    let over_cores = evaluate_simworker_budget(
        Duration::from_secs(10),
        1024,
        SIMWORKER_CORES + 1,
        Some(root),
    );
    assert!(over_cores.cancelled);
    assert_eq!(over_cores.published_cas_root, None);

    let within = evaluate_simworker_budget(Duration::from_secs(10), 1024, 4, Some(root));
    assert!(!within.cancelled);
    assert_eq!(within.published_cas_root, Some(root));
    assert!(within.refusal.is_none());
}

#[derive(Default)]
struct RecordingFs {
    mode: Option<FlushMode>,
    files: BTreeMap<PathBuf, Vec<u8>>,
    calls: Vec<String>,
    inject_short_write: bool,
    inject_write_error: bool,
    inject_out_of_space: bool,
    inject_corrupt_staged: bool,
    inject_file_flush_fail: bool,
    inject_rename_fail: bool,
    inject_dir_flush_fail: bool,
}

impl DurableFs for RecordingFs {
    fn flush_mode(&self) -> FlushMode {
        self.mode.unwrap_or(FlushMode::DarwinFullFsync)
    }

    fn exists(&self, path: &Path) -> bool {
        self.files.contains_key(path)
    }

    fn read_bytes(&self, path: &Path) -> Result<Vec<u8>, PersistFault> {
        let mut bytes = self
            .files
            .get(path)
            .cloned()
            .ok_or_else(|| PersistFault::VerificationFailed {
                detail: "missing staged file".to_owned(),
            })?;
        if self.inject_corrupt_staged && !bytes.is_empty() {
            bytes[0] ^= 0xff;
        }
        Ok(bytes)
    }

    fn write_temp(&mut self, temp_path: &Path, bytes: &[u8]) -> Result<usize, PersistFault> {
        self.calls.push("write_temp".to_owned());
        if self.inject_out_of_space {
            return Err(PersistFault::OutOfSpace {
                detail: "ENOSPC".to_owned(),
            });
        }
        if self.inject_write_error {
            return Err(PersistFault::WriteError {
                detail: "EIO".to_owned(),
            });
        }
        if self.inject_short_write {
            let half = bytes.len() / 2;
            self.files
                .insert(temp_path.to_path_buf(), bytes[..half].to_vec());
            return Ok(half);
        }
        self.files.insert(temp_path.to_path_buf(), bytes.to_vec());
        Ok(bytes.len())
    }

    fn flush_file(&mut self, _temp_path: &Path, mode: FlushMode) -> Result<(), PersistFault> {
        self.calls.push(format!("flush_file:{}", mode.as_str()));
        if self.inject_file_flush_fail {
            return Err(PersistFault::FileFlushFailed {
                detail: "EIO on fsync".to_owned(),
            });
        }
        Ok(())
    }

    fn rename(&mut self, from: &Path, to: &Path) -> Result<(), PersistFault> {
        self.calls.push("rename".to_owned());
        if self.inject_rename_fail {
            return Err(PersistFault::RenameFailed {
                detail: "EXDEV".to_owned(),
            });
        }
        let data = self
            .files
            .remove(from)
            .ok_or_else(|| PersistFault::RenameFailed {
                detail: "missing source".to_owned(),
            })?;
        self.files.insert(to.to_path_buf(), data);
        Ok(())
    }

    fn flush_dir(&mut self, _dir: &Path, mode: FlushMode) -> Result<(), PersistFault> {
        self.calls.push(format!("flush_dir:{}", mode.as_str()));
        if self.inject_dir_flush_fail {
            return Err(PersistFault::DirFlushFailed {
                detail: "EIO on dir fsync".to_owned(),
            });
        }
        Ok(())
    }

    fn remove_file(&mut self, path: &Path) -> Result<(), PersistFault> {
        self.calls.push("remove_file".to_owned());
        self.files.remove(path);
        Ok(())
    }
}

#[test]
fn publish_durable_order_and_darwin_full_fsync() {
    let mut fs = RecordingFs {
        mode: Some(FlushMode::DarwinFullFsync),
        ..Default::default()
    };
    let payload = b"trench-segment-payload-v1";
    let digest = hash::hash(payload);
    let durable = publish_durable_with_fs(
        &mut fs,
        Path::new("/virtual/trench"),
        "seg-0001.fpln",
        payload,
        IntegrityCheck::Blake3(digest),
        DurabilityClass::Durable,
        true,
    )
    .expect("publish succeeds");

    assert_eq!(durable.blake3, digest);
    assert_eq!(durable.flush_mode, FlushMode::DarwinFullFsync);
    assert!(!durable.preserved_existing);
    assert_eq!(
        fs.calls,
        vec![
            "write_temp",
            "flush_file:darwin_f_fullfsync_and_dir_sync",
            "rename",
            "flush_dir:darwin_f_fullfsync_and_dir_sync",
        ]
    );

    // Preserve identical bytes without rewriting, but obtain a fresh persistence receipt.
    fs.calls.clear();
    let again = publish_durable_with_fs(
        &mut fs,
        Path::new("/virtual/trench"),
        "seg-0001.fpln",
        payload,
        IntegrityCheck::Crc32c(crc32c_portable(payload)),
        DurabilityClass::Durable,
        true,
    )
    .expect("idempotent preserve succeeds");
    assert!(again.preserved_existing);
    assert_eq!(
        fs.calls,
        vec![
            "flush_file:darwin_f_fullfsync_and_dir_sync",
            "flush_dir:darwin_f_fullfsync_and_dir_sync",
        ]
    );

    // Durable unlink removes file and flushes containing directory.
    fs.calls.clear();
    unlink_durable_with_fs(&mut fs, Path::new("/virtual/trench"), "seg-0001.fpln")
        .expect("unlink durable");
    assert_eq!(
        fs.calls,
        vec!["remove_file", "flush_dir:darwin_f_fullfsync_and_dir_sync"]
    );
}

#[test]
fn preserved_publication_never_bypasses_an_unacknowledged_flush() {
    let payload = b"verified bytes are not a durability receipt";
    let check = IntegrityCheck::Blake3(hash::hash(payload));
    let dir = Path::new("/virtual/recovery");
    let target = dir.join("payload.bin");

    for mode in [FlushMode::PosixFsyncDir, FlushMode::DarwinFullFsync] {
        for class in [DurabilityClass::Durable, DurabilityClass::Checkpoint] {
            let mut fs = RecordingFs {
                mode: Some(mode),
                inject_dir_flush_fail: true,
                ..Default::default()
            };
            // The initial rename is visible, but its directory flush fails.
            let original = publish_durable_with_fs(
                &mut fs, dir, "payload.bin", payload, check, class, true,
            );
            assert!(matches!(&original, Err(PersistFault::DirFlushFailed { .. })));
            assert_eq!(fs.files.get(&target).unwrap(), payload);

            fs.calls.clear();
            let retry = publish_durable_with_fs(
                &mut fs, dir, "payload.bin", payload, check, class, true,
            );
            assert!(matches!(retry, Err(PersistFault::DirFlushFailed { .. })));
            assert_eq!(
                fs.calls,
                vec![
                    format!("flush_file:{}", mode.as_str()),
                    format!("flush_dir:{}", mode.as_str()),
                ]
            );

            // The existing-file path must propagate a file flush error too,
            // leaving the original object untouched and issuing no rename.
            fs.inject_dir_flush_fail = false;
            fs.inject_file_flush_fail = true;
            fs.calls.clear();
            let retry = publish_durable_with_fs(
                &mut fs, dir, "payload.bin", payload, check, class, true,
            );
            assert!(matches!(retry, Err(PersistFault::FileFlushFailed { .. })));
            assert_eq!(fs.calls, vec![format!("flush_file:{}", mode.as_str())]);
            assert_eq!(fs.files.get(&target).unwrap(), payload);

            fs.inject_file_flush_fail = false;
            fs.calls.clear();
            let current = publish_durable_with_fs(
                &mut fs, dir, "payload.bin", payload, check, class, true,
            ).expect("a new acknowledged attempt follows both successful flushes");
            assert!(current.preserved_existing);
            assert_eq!(current.class, class);
            assert_eq!(current.blake3, hash::hash(payload));
            assert_eq!(
                fs.calls,
                vec![
                    format!("flush_file:{}", mode.as_str()),
                    format!("flush_dir:{}", mode.as_str()),
                ]
            );
            assert!(original.is_err(), "a later attempt cannot acknowledge the original");

            fs.calls.clear();
            assert!(matches!(
                publish_durable_with_fs(
                    &mut fs, dir, "payload.bin", b"different bytes", check, class, true,
                ),
                Err(PersistFault::VerificationFailed { .. })
            ));
            assert!(fs.calls.is_empty(), "mismatched bytes must refuse before flush");
            assert_eq!(fs.files.get(&target).unwrap(), payload);
        }
    }
}

#[test]
fn publish_durable_never_yields_durable_name_on_any_injected_fault() {
    type FaultInjector = Box<dyn Fn(&mut RecordingFs)>;

    let payload = b"canonical-durable-bytes";
    let check = IntegrityCheck::Blake3(hash::hash(payload));
    let dir = Path::new("/virtual/faults");

    let cases: [(&str, FaultInjector); 7] = [
        ("short_write", Box::new(|f| f.inject_short_write = true)),
        ("write_error", Box::new(|f| f.inject_write_error = true)),
        ("out_of_space", Box::new(|f| f.inject_out_of_space = true)),
        ("corrupt_staged", Box::new(|f| f.inject_corrupt_staged = true)),
        ("file_flush_fail", Box::new(|f| f.inject_file_flush_fail = true)),
        ("rename_fail", Box::new(|f| f.inject_rename_fail = true)),
        ("dir_flush_fail", Box::new(|f| f.inject_dir_flush_fail = true)),
    ];

    for (label, configure) in cases {
        let mut fs = RecordingFs::default();
        configure(&mut fs);
        let result = publish_durable_with_fs(
            &mut fs,
            dir,
            "target.bin",
            payload,
            check,
            DurabilityClass::Durable,
            false,
        );
        assert!(result.is_err(), "fault `{label}` must never yield DurableName");
        if label != "dir_flush_fail" {
            assert!(
                !fs.exists(&dir.join("target.bin")),
                "fault `{label}` must not leave visible final file"
            );
        }
    }

    // Unsafe path traversal rejected.
    let mut fs = RecordingFs::default();
    assert!(matches!(
        publish_durable_with_fs(
            &mut fs,
            dir,
            "../escape",
            payload,
            check,
            DurabilityClass::Durable,
            false,
        ),
        Err(PersistFault::InvalidPath { .. })
    ));
}

#[test]
fn publish_durable_real_os_round_trip_and_backend_manifest() {
    let base = std::env::temp_dir().join(format!(
        "fpline-runtime-os-test-{}",
        std::process::id()
    ));
    std::fs::create_dir_all(&base).expect("create temp test dir");
    let payload = b"real-os-durable-publish-check";
    let digest = hash::hash(payload);
    let published = publish_durable(
        &base,
        "chunk.bin",
        payload,
        IntegrityCheck::Blake3(digest),
        DurabilityClass::Durable,
        false,
    )
    .expect("real OS publish_durable");
    assert_eq!(published.blake3, digest);
    assert_eq!(std::fs::read(&published.path).expect("read back"), payload);

    let before = std::fs::metadata(&published.path).expect("published metadata");
    let preserved = publish_durable(
        &base,
        "chunk.bin",
        payload,
        IntegrityCheck::Blake3(digest),
        DurabilityClass::Checkpoint,
        true,
    )
    .expect("real OS preserved-file checkpoint");
    let after = std::fs::metadata(&published.path).expect("preserved metadata");
    assert!(preserved.preserved_existing);
    assert_eq!(preserved.class, DurabilityClass::Checkpoint);
    assert_eq!(before.len(), after.len());
    assert_eq!(before.modified().unwrap(), after.modified().unwrap());
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        assert_eq!(before.ino(), after.ino(), "preservation must not replace the inode");
    }
    assert_eq!(std::fs::read(&preserved.path).expect("preserved bytes"), payload);

    let manifest = BackendManifest::current("local_tempfs");
    assert_eq!(manifest.support_status, BackendSupportStatus::CandidateOnly);
    assert_eq!(manifest.digest(), manifest.digest());
}

#[test]
fn batch_status_state_conflict_retry_and_idempotent_writer_preserve_restarts() {
    let mut ledger = BatchStatusLedger::new();
    ledger.submit("CELL-FIL", "bat_retry", "alice").expect("submit");
    ledger
        .mark_definite_absent("CELL-FIL", "bat_retry", "alice")
        .expect("mark absent");
    // §39.9: retrying a DefiniteAbsent batch under same batch_id returns to InFlight.
    assert_eq!(
        ledger.submit("CELL-FIL", "bat_retry", "alice"),
        Ok(BatchStatus::InFlight)
    );
    let d1 = hash::hash(b"commit-1");
    let d2 = hash::hash(b"commit-2");
    ledger
        .mark_committed("CELL-FIL", "bat_retry", "alice", 10, d1)
        .expect("commit");
    // Conflicting commit or downgrade to DefiniteAbsent returns StateConflict (not PrincipalMismatch!).
    assert!(matches!(
        ledger.mark_committed("CELL-FIL", "bat_retry", "alice", 11, d2),
        Err(BatchLookupError::StateConflict { .. })
    ));
    assert!(matches!(
        ledger.mark_definite_absent("CELL-FIL", "bat_retry", "alice"),
        Err(BatchLookupError::StateConflict { .. })
    ));

    // Never-submitted batch or DefiniteAbsent batch MUST NOT transition directly to Committed!
    assert!(matches!(
        ledger.mark_committed("CELL-FIL", "bat_never_submitted", "alice", 1, d1),
        Err(BatchLookupError::StateConflict { .. })
    ));
    ledger.submit("CELL-FIL", "bat_absent", "alice").expect("submit");
    ledger
        .mark_definite_absent("CELL-FIL", "bat_absent", "alice")
        .expect("mark absent");
    assert!(matches!(
        ledger.mark_committed("CELL-FIL", "bat_absent", "alice", 2, d1),
        Err(BatchLookupError::StateConflict { .. })
    ));

    // Unverified caller boolean `definite_absent = true` on an InFlight batch MUST STILL return 505 Indeterminate (exit 9)!
    ledger.submit("CELL-FIL", "bat_inflight", "alice").expect("submit");
    let inflated = ledger.evaluate_durable_deadline(
        "CELL-FIL",
        "bat_inflight",
        Duration::from_millis(DURABLE_COMMIT_DEADLINE_MS + 10),
        true,
    );
    assert_eq!(inflated.exit_code(), 9);
    assert!(matches!(inflated, CommitOutcome::Indeterminate { .. }));

    // Idempotent register_writer preserves restart count and sliding window.
    let mut sup = NodeSupervisor::new();
    sup.register_writer("CELL-FIL", "writer-fil", 5).expect("reg");
    let _ = sup
        .report_writer_failure(
            "CELL-FIL",
            1_000_000_000,
            ChildFailure::TransientPanic {
                detail: "panic 1".into(),
            },
        )
        .expect("restart 1");
    assert_eq!(sup.writer_restart_count("CELL-FIL"), 1);
    sup.register_writer("CELL-FIL", "writer-fil", 6)
        .expect("idempotent re-register");
    assert_eq!(
        sup.writer_restart_count("CELL-FIL"),
        1,
        "idempotent re-registration must not erase restart budget"
    );
}

#[cfg(unix)]
#[test]
fn os_durable_fs_rejects_dangling_and_live_symlinks() {
    use fpline_runtime::storage::OsDurableFs;
    use std::os::unix::fs::symlink;
    use std::time::{SystemTime, UNIX_EPOCH};

    let nanos = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0);
    let root = std::env::temp_dir().join(format!("fpline_rt_symlink_{}_{nanos}", std::process::id()));
    std::fs::create_dir_all(&root).expect("mkdir");
    let regular = root.join("regular.bin");
    std::fs::write(&regular, b"hello").expect("write regular");
    let live_link = root.join("live.lnk");
    let dangling_link = root.join("dangling.lnk");
    symlink(&regular, &live_link).expect("live symlink");
    symlink(root.join("missing.bin"), &dangling_link).expect("dangling symlink");

    let fs = OsDurableFs::default();
    assert!(fs.exists(&regular));
    assert!(!fs.exists(&live_link), "live symlink must not report as regular file");
    assert!(!fs.exists(&dangling_link), "dangling symlink must not report as existing");
    assert_eq!(fs.read_bytes(&regular).expect("read regular"), b"hello");
    assert!(fs.read_bytes(&live_link).is_err(), "read_bytes must reject live symlink");
    assert!(fs.read_bytes(&dangling_link).is_err(), "read_bytes must reject dangling symlink");

    // Wave-6 B-#2/#3: pre-planted symlink at final_path with preserve_existing=true MUST fail closed
    // and leave the symlink untouched (never silently overwritten via rename).
    let mut osfs = OsDurableFs::default();
    let payload = b"immutable-object";
    let res = publish_durable_with_fs(
        &mut osfs,
        &root,
        "live.lnk",
        payload,
        IntegrityCheck::Blake3(fpline_core::hash::hash(payload)),
        DurabilityClass::Durable,
        true,
    );
    assert!(res.is_err(), "publish_durable preserve_existing must fail closed on planted symlink");
    assert!(std::fs::symlink_metadata(&live_link).expect("lstat").file_type().is_symlink());
    assert_eq!(std::fs::read(&regular).expect("target untouched"), b"hello");

    // Wave-8: OsDurableFs::read_bytes_bounded enforces byte cap and rejects symlinks.
    assert_eq!(osfs.read_bytes_bounded(&regular, 5).expect("exact cap ok"), b"hello");
    assert!(osfs.read_bytes_bounded(&regular, 4).is_err(), "must reject file exceeding max_bytes");
    assert!(osfs.read_bytes_bounded(&live_link, 64).is_err(), "read_bytes_bounded must reject symlink");

    // Wave-8 D-HIGH #1: UnlinkFailed after hard_link MUST still call flush_dir before returning Err,
    // and existing-file verify faults carry EXISTING_DURABLE_FILE_PREFIX.
    struct UnlinkFailFs {
        inner: std::collections::BTreeMap<std::path::PathBuf, Vec<u8>>,
        dir_flushes: usize,
    }
    impl DurableFs for UnlinkFailFs {
        fn flush_mode(&self) -> FlushMode { FlushMode::for_current_target() }
        fn exists(&self, p: &std::path::Path) -> bool { self.inner.contains_key(p) }
        fn read_bytes(&self, p: &std::path::Path) -> Result<Vec<u8>, PersistFault> {
            self.inner.get(p).cloned().ok_or_else(|| PersistFault::VerificationFailed { detail: "missing".into() })
        }
        fn write_temp(&mut self, p: &std::path::Path, b: &[u8]) -> Result<usize, PersistFault> {
            self.inner.insert(p.to_path_buf(), b.to_vec());
            Ok(b.len())
        }
        fn flush_file(&mut self, _: &std::path::Path, _: FlushMode) -> Result<(), PersistFault> { Ok(()) }
        fn rename(&mut self, f: &std::path::Path, t: &std::path::Path) -> Result<(), PersistFault> {
            let b = self.inner.remove(f).unwrap();
            self.inner.insert(t.to_path_buf(), b);
            Ok(())
        }
        fn link_exclusive(&mut self, f: &std::path::Path, t: &std::path::Path) -> Result<bool, PersistFault> {
            let b = self.inner.get(f).cloned().unwrap();
            self.inner.insert(t.to_path_buf(), b);
            Err(PersistFault::UnlinkFailed { detail: "injected post-link unlink failure".into() })
        }
        fn flush_dir(&mut self, _: &std::path::Path, _: FlushMode) -> Result<(), PersistFault> {
            self.dir_flushes += 1;
            Ok(())
        }
        fn remove_file(&mut self, p: &std::path::Path) -> Result<(), PersistFault> {
            self.inner.remove(p);
            Ok(())
        }
    }
    let mut ufs = UnlinkFailFs { inner: Default::default(), dir_flushes: 0 };
    let err = publish_durable_with_fs(
        &mut ufs,
        &root,
        "after_link.bin",
        b"abc",
        IntegrityCheck::Blake3(fpline_core::hash::hash(b"abc")),
        DurabilityClass::Durable,
        true,
    )
    .expect_err("must surface UnlinkFailed");
    assert!(matches!(err, PersistFault::UnlinkFailed { .. }));
    assert_eq!(ufs.dir_flushes, 1, "flush_dir must run after hard_link succeeded even when staging unlink fails");

    let mismatch = publish_durable_with_fs(
        &mut ufs,
        &root,
        "after_link.bin",
        b"xyz",
        IntegrityCheck::Blake3(fpline_core::hash::hash(b"xyz")),
        DurabilityClass::Durable,
        true,
    )
    .expect_err("digest mismatch on existing file");
    assert!(matches!(
        mismatch,
        PersistFault::VerificationFailed { ref detail } if detail.starts_with(fpline_runtime::storage::EXISTING_DURABLE_FILE_PREFIX)
    ));

    // Wave-9 SD-LOW #13: default DurableFs::write_temp_exclusive must NOT treat negated "no such file exists"
    // as AlreadyExists (must return WriteError on the first attempt, not collide 64 times).
    struct NegatedErrFs { calls: usize }
    impl DurableFs for NegatedErrFs {
        fn flush_mode(&self) -> FlushMode { FlushMode::for_current_target() }
        fn exists(&self, _: &std::path::Path) -> bool { false }
        fn read_bytes(&self, _: &std::path::Path) -> Result<Vec<u8>, PersistFault> {
            Err(PersistFault::VerificationFailed { detail: "missing".into() })
        }
        fn write_temp(&mut self, _: &std::path::Path, _: &[u8]) -> Result<usize, PersistFault> {
            self.calls += 1;
            Err(PersistFault::WriteError { detail: "no such file exists".into() })
        }
        fn flush_file(&mut self, _: &std::path::Path, _: FlushMode) -> Result<(), PersistFault> { Ok(()) }
        fn rename(&mut self, _: &std::path::Path, _: &std::path::Path) -> Result<(), PersistFault> { Ok(()) }
        fn flush_dir(&mut self, _: &std::path::Path, _: FlushMode) -> Result<(), PersistFault> { Ok(()) }
        fn remove_file(&mut self, _: &std::path::Path) -> Result<(), PersistFault> { Ok(()) }
    }
    let mut nfs = NegatedErrFs { calls: 0 };
    let nerr = publish_durable_with_fs(
        &mut nfs,
        &root,
        "neg.bin",
        b"1",
        IntegrityCheck::Blake3(fpline_core::hash::hash(b"1")),
        DurabilityClass::Durable,
        false,
    )
    .expect_err("must surface WriteError immediately");
    assert!(matches!(nerr, PersistFault::WriteError { .. }), "got {nerr:?}");
    assert_eq!(nfs.calls, 1, "must not retry 64 nonces on negated phrase");

    // Wave-10 SD-LOW #13 + SD-MED #10: "does not allow overwrite: file exists" preserves colliding
    // temp file (NOT deleted); "preexisting" does not match word-boundary "eexist"; read_bytes_opt
    // returns Ok(None) strictly on NotFound and Err on symlink.
    struct PhraseFs { msg: &'static str, removed: bool, calls: usize }
    impl DurableFs for PhraseFs {
        fn flush_mode(&self) -> FlushMode { FlushMode::for_current_target() }
        fn exists(&self, _: &std::path::Path) -> bool { false }
        fn path_present(&self, _: &std::path::Path) -> bool { self.calls > 0 }
        fn read_bytes(&self, _: &std::path::Path) -> Result<Vec<u8>, PersistFault> {
            Err(PersistFault::VerificationFailed { detail: "missing".into() })
        }
        fn write_temp(&mut self, _: &std::path::Path, _: &[u8]) -> Result<usize, PersistFault> {
            self.calls += 1;
            Err(PersistFault::WriteError { detail: self.msg.into() })
        }
        fn flush_file(&mut self, _: &std::path::Path, _: FlushMode) -> Result<(), PersistFault> { Ok(()) }
        fn rename(&mut self, _: &std::path::Path, _: &std::path::Path) -> Result<(), PersistFault> { Ok(()) }
        fn flush_dir(&mut self, _: &std::path::Path, _: FlushMode) -> Result<(), PersistFault> { Ok(()) }
        fn remove_file(&mut self, _: &std::path::Path) -> Result<(), PersistFault> { self.removed = true; Ok(()) }
    }
    let mut allow_fs = PhraseFs { msg: "O_EXCL does not allow overwrite: file exists", removed: false, calls: 0 };
    assert_eq!(allow_fs.write_temp_exclusive(&root.join("p.tmp"), b"x").unwrap(), None);
    assert!(!allow_fs.removed, "colliding file must NOT be removed on 'does not allow overwrite: file exists'");
    let mut pre_fs = PhraseFs { msg: "corrupt preexisting header", removed: false, calls: 0 };
    assert!(matches!(pre_fs.write_temp_exclusive(&root.join("p2.tmp"), b"x"), Err(PersistFault::WriteError { .. })));
    // Wave-11 SD-5 & Wave-12 SD-9: mid-string negation, negated eexist, trailing value negation,
    // dotted identifier `file.exists`, and compound *file exists must NOT return Ok(None).
    for non_exists in [
        "write failed: no temp file exists",
        "no eexist: disk full",
        "not eexist (eio)",
        "stale lockfile exists",
        "open failed: no lockfile exists",
        "method file.exists failed",
        "file exists: no",
        "file exists: false",
        "eexist=false",
        "file exists = false",
        "(file exists: false)",
        "{\"already_exists\": false}",
        "[eexist: 0]",
        "file exists: \"no\"",
        "file exists: false!",
        "errno != eexist",
        "errno!=eexist",
        "!eexist",
        "file exists == false",
        "cannot open file. exists in cache",
        "cannot open file! exists in cache",
        "cannot open file? exists in cache",
        "!(eexist)",
        "! eexist",
        "!(file exists)",
        "!\"already_exists\"",
        "errno !== eexist",
        "errno!==eexist",
        "eexist != true",
        "file exists != true",
        "already_exists != 1",
        "eexist !== yes",
        "eexist === false",
        "file exists === false",
        "eexist === 0",
        "eexist ===false",
        "!errno=eexist",
        "open(\"/tmp/x\") ! eexist",
        "\"! eexist\"",
        "msg: \"! file exists\"",
        "errno!=\"eexist\"",
        "errno!==\"eexist\"",
        "!errno=\"eexist\"",
        "\"say \\\"! eexist\\\"\"",
        "\"foo: bar\" \"! eexist\"",
    ] {
        let mut pfs = PhraseFs { msg: non_exists, removed: false, calls: 0 };
        assert!(
            matches!(pfs.write_temp_exclusive(&root.join("p3.tmp"), b"x"), Err(PersistFault::WriteError { .. })),
            "phrase `{non_exists}` must fail with WriteError, not Ok(None)"
        );
        assert!(pfs.removed, "non-exists WriteError `{non_exists}` must clean partial temp");
    }
    for real_exists in [
        "'file exists'",
        "errno=EEXIST",
        "already_exists",
        "/tmp/no/stage.tmp (File exists)",
        "File exists.",
        "file exists (no overwrite)",
        "file exists: no overwrite",
        "did not overwrite. file exists.",
        "did not overwrite! file exists.",
        "no lock file exists (eexist)",
        "errno==eexist",
        "foo: eexist!",
        "error (os 17)! eexist",
        "open(\"/tmp/x\")! file exists",
        "create [tmp]! already exists",
        "(no)! eexist",
        "did not overwrite (tmp). file exists",
        "open(\"/tmp/a:b\")! file exists",
        "\"unclosed\n\"foo\"! file exists",
    ] {
        let mut efs = PhraseFs { msg: real_exists, removed: false, calls: 0 };
        assert_eq!(
            efs.write_temp_exclusive(&root.join("p4.tmp"), b"x").unwrap(),
            None,
            "phrase `{real_exists}` must classify as AlreadyExists"
        );
        assert!(!efs.removed, "AlreadyExists `{real_exists}` must preserve colliding file");
    }
    // W16-RT-1: escaped quote before `!` is NOT a closer; `! err = eexist`, `! = eexist`, and quoted colon clauses are negated.
    for neg_phrase in [
        "\"foo\\\"!eexist\"",
        "\"foo\\\"! eexist\"",
        "! err = eexist",
        "! = eexist",
        "! err=eexist",
        "\"not: eexist\"",
        "\"no; eexist\"",
    ] {
        let mut efs = PhraseFs { msg: neg_phrase, removed: false, calls: 0 };
        assert!(
            efs.write_temp_exclusive(&root.join("p4_neg.tmp"), b"x").is_err(),
            "W16-RT-1 negated phrase `{neg_phrase}` must NOT classify as AlreadyExists"
        );
        assert!(efs.removed, "W16-RT-1 negated phrase `{neg_phrase}` must clean up partial temp file");
    }
    // W16-RT-2: admit_backend_support rejects whitespace/control-char manifest fields & adr_id.
    let clean_bm = fpline_runtime::storage::BackendManifest {
        os: "linux".into(),
        arch: "x86_64".into(),
        filesystem_label: "ext4".into(),
        flush_mode: FlushMode::PosixFsyncDir,
        support_status: fpline_runtime::storage::BackendSupportStatus::CandidateOnly,
    };
    let bad_bm = fpline_runtime::storage::BackendManifest {
        os: "linux\n".into(),
        ..clean_bm.clone()
    };
    let bad_adr = fpline_runtime::storage::SupportAdrRef {
        adr_id: " adr-1 ".into(),
        qualified_manifest_digest: clean_bm.digest(),
        is_m1_gate_trench_lab_01: true,
    };
    assert_eq!(fpline_runtime::storage::admit_backend_support(&bad_bm, bad_bm.digest(), false, None).0, "unsupported");
    assert_eq!(fpline_runtime::storage::admit_backend_support(&clean_bm, clean_bm.digest(), false, Some(&bad_adr)), ("unsupported", "invalid_adr_id"));
    let mut os_fs = OsDurableFs::new();
    assert_eq!(os_fs.read_bytes_opt(&root.join("definitely_absent.bin")).unwrap(), None);
    let real_f = root.join("opt_real.bin");
    std::fs::write(&real_f, b"hello-opt").unwrap();
    assert_eq!(os_fs.read_bytes_opt(&real_f).unwrap().as_deref(), Some(b"hello-opt".as_slice()));
    assert_eq!(os_fs.read_bytes_bounded_opt(&real_f, 9).unwrap().as_deref(), Some(b"hello-opt".as_slice()));
    let cap_err = os_fs.read_bytes_bounded_opt(&real_f, 4).expect_err("oversized file must fail cap");
    assert!(cap_err.to_string().contains("cap"), "got {cap_err}");
    assert!(os_fs.read_bytes_opt(&root.join("sub").join("..").join("opt_real.bin")).is_err(), "parent traversal must fail closed");
    assert!(os_fs.read_bytes_bounded(&root.join("sub").join("..").join("opt_real.bin"), 64).is_err(), "read_bytes_bounded parent traversal must fail closed");
    assert!(os_fs.read_bytes(&root.join("sub").join("..").join("opt_real.bin")).is_err(), "read_bytes parent traversal must fail closed");
    assert!(os_fs.flush_dir(&real_f, FlushMode::for_current_target()).is_err(), "flush_dir on regular file must fail closed");
    #[cfg(unix)]
    {
        let live_sym = root.join("opt_live_sym.bin");
        let dang_sym = root.join("opt_dang_sym.bin");
        let sym_dir = root.join("opt_sym_dir");
        std::os::unix::fs::symlink(&real_f, &live_sym).unwrap();
        std::os::unix::fs::symlink(root.join("no_such_target.bin"), &dang_sym).unwrap();
        std::os::unix::fs::symlink(&root, &sym_dir).unwrap();
        assert!(os_fs.read_bytes_opt(&live_sym).is_err(), "live symlink must fail closed, not Ok(None)");
        assert!(os_fs.read_bytes_opt(&dang_sym).is_err(), "dangling symlink must fail closed, not Ok(None)");
        assert!(os_fs.flush_dir(&sym_dir, FlushMode::for_current_target()).is_err(), "flush_dir on symlink dir must fail closed");
        // Wave-13 W12-SD-8: publish_durable / unlink_durable MUST fail before mutating inside a symlinked dir.
        let sym_pub_err = fpline_runtime::publish_durable(
            &sym_dir,
            "should_not_create.bin",
            b"nope",
            IntegrityCheck::Blake3(hash::hash(b"nope")),
            DurabilityClass::Durable,
            false,
        );
        assert!(matches!(sym_pub_err, Err(PersistFault::InvalidPath { .. })), "got {sym_pub_err:?}");
        assert!(std::fs::symlink_metadata(root.join("should_not_create.bin")).is_err(), "symlink publish mutated target dir");
        let sym_un_err = fpline_runtime::unlink_durable(&sym_dir, "opt_real.bin");
        assert!(matches!(sym_un_err, Err(PersistFault::InvalidPath { .. })), "got {sym_un_err:?}");
        assert!(std::fs::symlink_metadata(&real_f).is_ok(), "symlink unlink deleted target file");
        let dang_slash = std::path::PathBuf::from(format!("{}/", dang_sym.display()));
        let dang_dot = std::path::PathBuf::from(format!("{}/.", dang_sym.display()));
        assert!(os_fs.read_bytes_opt(&dang_slash).is_err(), "dangling symlink/ must fail closed");
        assert!(os_fs.read_bytes_opt(&dang_dot).is_err(), "dangling symlink/. must fail closed");
        assert!(os_fs.read_bytes_opt(&real_f.join("child")).is_err(), "ENOTDIR must fail closed");
    }
}

// A separate inode wins the real link(2) race after our candidate was flushed.
// Only the selected failure is injected. All other operations go to the OS.
mod competing_publish {
    use super::*;
    use fpline_runtime::storage::{EXISTING_DURABLE_FILE_PREFIX, OsDurableFs};
    use std::{cell::Cell, fs, time::SystemTime};

    const PAYLOAD: &[u8] = b"candidate";
    const NAME: &str = "object.bin";

    fn directory(tag: &str) -> PathBuf {
        let stamp = SystemTime::now()
            .duration_since(SystemTime::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!("bd022-{tag}-{}-{stamp}", std::process::id()));
        fs::create_dir(&dir).unwrap();
        dir
    }

    #[derive(Clone, Copy, Debug, Eq, PartialEq)]
    enum Failure {
        None,
        Cleanup,
        File,
        Directory,
    }

    struct Race {
        os: OsDurableFs,
        peer: PathBuf,
        fault: Failure,
        events: Vec<&'static str>,
        winner_bound: Cell<Option<usize>>,
    }

    impl Race {
        fn new(dir: &Path, competitor: &[u8], fault: Failure) -> Self {
            let peer = dir.join("peer");
            fs::write(&peer, competitor).unwrap();
            Self {
                os: OsDurableFs::new(),
                peer,
                fault,
                events: vec![],
                winner_bound: Cell::new(None),
            }
        }
    }

    impl DurableFs for Race {
        fn flush_mode(&self) -> FlushMode {
            self.os.flush_mode()
        }
        fn exists(&self, path: &Path) -> bool {
            self.os.exists(path)
        }
        fn path_present(&self, path: &Path) -> bool {
            self.os.path_present(path)
        }
        fn check_dir(&self, dir: &Path) -> Result<(), PersistFault> {
            self.os.check_dir(dir)
        }
        fn read_bytes(&self, _: &Path) -> Result<Vec<u8>, PersistFault> {
            panic!("publication attempted an unbounded read")
        }
        fn read_bytes_bounded(&self, path: &Path, limit: usize) -> Result<Vec<u8>, PersistFault> {
            if path.ends_with(NAME) {
                assert_eq!(self.winner_bound.replace(Some(limit)), None);
            }
            self.os.read_bytes_bounded(path, limit)
        }
        fn write_temp(&mut self, p: &Path, b: &[u8]) -> Result<usize, PersistFault> {
            self.os.write_temp(p, b)
        }
        fn write_temp_exclusive(
            &mut self,
            p: &Path,
            b: &[u8],
        ) -> Result<Option<usize>, PersistFault> {
            self.os.write_temp_exclusive(p, b)
        }
        fn flush_file(&mut self, path: &Path, mode: FlushMode) -> Result<(), PersistFault> {
            if path.ends_with(NAME) {
                self.events.push("winner");
                if self.fault == Failure::File {
                    return Err(PersistFault::FileFlushFailed {
                        detail: "winner sync interrupted".into(),
                    });
                }
            } else {
                self.events.push("staged");
            }
            self.os.flush_file(path, mode)
        }
        fn rename(&mut self, from: &Path, to: &Path) -> Result<(), PersistFault> {
            self.os.rename(from, to)
        }
        fn link_exclusive(&mut self, from: &Path, to: &Path) -> Result<bool, PersistFault> {
            assert!(to.ends_with(NAME));
            fs::hard_link(&self.peer, to).unwrap();
            self.events.push("peer");
            let linked = self.os.link_exclusive(from, to)?;
            assert!(!linked);
            Ok(linked)
        }
        fn remove_file(&mut self, path: &Path) -> Result<(), PersistFault> {
            assert!(!path.ends_with(NAME));
            self.events.push("cleanup");
            if self.fault == Failure::Cleanup {
                return Err(PersistFault::UnlinkFailed {
                    detail: "staging unlink refused".into(),
                });
            }
            self.os.remove_file(path)
        }
        fn flush_dir(&mut self, dir: &Path, mode: FlushMode) -> Result<(), PersistFault> {
            self.events.push("directory");
            if self.fault == Failure::Directory {
                return Err(PersistFault::DirFlushFailed {
                    detail: "directory sync interrupted".into(),
                });
            }
            self.os.flush_dir(dir, mode)
        }
    }

    #[test]
    fn every_lost_link_must_verify_and_sync_the_winning_file_before_ack() {
        for (class, check) in [
            (
                DurabilityClass::Durable,
                IntegrityCheck::Blake3(hash::hash(PAYLOAD)),
            ),
            (
                DurabilityClass::Checkpoint,
                IntegrityCheck::Crc32c(crc32c_portable(PAYLOAD)),
            ),
        ] {
            for fault in [
                Failure::None,
                Failure::Cleanup,
                Failure::File,
                Failure::Directory,
            ] {
                let dir = directory("race");
                let mut race = Race::new(&dir, PAYLOAD, fault);
                let outcome =
                    publish_durable_with_fs(&mut race, &dir, NAME, PAYLOAD, check, class, true);
                let mut expected = vec!["staged", "peer", "cleanup"];
                if fault != Failure::Cleanup {
                    assert_eq!(race.winner_bound.get(), Some(PAYLOAD.len()));
                    expected.push("winner");
                    if fault != Failure::File {
                        expected.push("directory");
                    }
                } else {
                    assert_eq!(race.winner_bound.get(), None);
                }
                assert_eq!(race.events, expected);
                let path = dir.join(NAME);
                assert_eq!(fs::read(&path).unwrap(), PAYLOAD);
                #[cfg(unix)]
                {
                    use std::os::unix::fs::MetadataExt;
                    assert_eq!(
                        fs::metadata(&path).unwrap().ino(),
                        fs::metadata(&race.peer).unwrap().ino()
                    );
                }
                match fault {
                    Failure::None => {
                        let receipt = outcome.unwrap();
                        assert!(receipt.preserved_existing);
                        assert_eq!(receipt.bytes_written, PAYLOAD.len());
                        assert_eq!(receipt.path, path);
                        assert_eq!(receipt.class, class);
                        assert_eq!(receipt.blake3, hash::hash(PAYLOAD));
                    }
                    Failure::Cleanup => {
                        assert!(matches!(outcome, Err(PersistFault::UnlinkFailed { .. })))
                    }
                    Failure::File => {
                        assert!(matches!(outcome, Err(PersistFault::FileFlushFailed { .. })))
                    }
                    Failure::Directory => {
                        assert!(matches!(outcome, Err(PersistFault::DirFlushFailed { .. })))
                    }
                }
            }
        }
    }

    #[test]
    fn conflicting_or_oversized_winner_refuses_before_flush_and_survives_retry() {
        let check = IntegrityCheck::Blake3(hash::hash(PAYLOAD));
        for peer in [b"different".as_slice(), b"short", b"candidate-with-tail"] {
            let dir = directory("mismatch");
            let mut race = Race::new(&dir, peer, Failure::None);
            let err = publish_durable_with_fs(
                &mut race,
                &dir,
                NAME,
                PAYLOAD,
                check,
                DurabilityClass::Durable,
                true,
            )
            .unwrap_err();
            assert_eq!(race.winner_bound.get(), Some(PAYLOAD.len()));
            assert_eq!(race.events, ["staged", "peer", "cleanup"]);
            assert!(matches!(&err, PersistFault::VerificationFailed { detail }
                if peer.len() > PAYLOAD.len() || detail.starts_with(EXISTING_DURABLE_FILE_PREFIX)));
            let retry = publish_durable(&dir, NAME, PAYLOAD, check, DurabilityClass::Durable, true);
            assert!(matches!(
                retry,
                Err(PersistFault::VerificationFailed { .. })
            ));
            assert_eq!(fs::read(dir.join(NAME)).unwrap(), peer);
        }
    }

    #[cfg(unix)]
    #[test]
    fn swapped_staging_names_cannot_be_published_or_cleaned_up_as_our_own() {
        use std::os::unix::fs::symlink;
        for exclusive in [false, true] {
            let dir = directory("replaced");
            let stage = dir.join("stage");
            let target = dir.join(NAME);
            let saved = dir.join("saved");
            let mut os = OsDurableFs::new();
            let mode = os.flush_mode();
            os.write_temp(&stage, PAYLOAD).unwrap();
            os.flush_file(&stage, mode).unwrap();
            fs::rename(&stage, &saved).unwrap();
            fs::write(&stage, b"peer").unwrap();
            if exclusive {
                assert!(os.link_exclusive(&stage, &target).is_err());
            } else {
                assert!(os.rename(&stage, &target).is_err());
            }
            assert!(os.remove_file(&stage).is_err());
            assert!(!target.exists());
            assert_eq!(fs::read(&stage).unwrap(), b"peer");
            assert_eq!(fs::read(&saved).unwrap(), PAYLOAD);
            symlink(&saved, &target).unwrap();
            assert!(os.flush_file(&target, mode).is_err());
            assert!(
                os.verify_and_flush_existing(
                    &target,
                    PAYLOAD,
                    IntegrityCheck::Blake3(hash::hash(PAYLOAD)),
                    mode
                )
                .is_err()
            );
        }
    }

    #[test]
    fn winner_flush_failure_keeps_operations_and_same_batch_recovery_available() {
        let dir = directory("uncertain");
        let mut race = Race::new(&dir, PAYLOAD, Failure::File);
        let mut sup = NodeSupervisor::new();
        let mut ledger = BatchStatusLedger::new();
        let (context, batch, principal) = ("CELL-FIL", "bat_winner", "origin");
        sup.register_writer(context, "writer", 12).unwrap();
        let operations = sup.operations_generation();
        assert_eq!(
            ledger.submit(context, batch, principal),
            Ok(BatchStatus::InFlight)
        );
        let check = IntegrityCheck::Blake3(hash::hash(PAYLOAD));
        let fault = publish_durable_with_fs(
            &mut race,
            &dir,
            NAME,
            PAYLOAD,
            check,
            DurabilityClass::Durable,
            true,
        )
        .unwrap_err();
        assert!(matches!(fault, PersistFault::FileFlushFailed { .. }));
        let refusal = sup
            .report_writer_failure(
                context,
                1,
                ChildFailure::PersistenceFault {
                    detail: fault.to_string(),
                },
            )
            .unwrap_err();
        assert_eq!(refusal.code, RuntimeRefusalCode::WriterDegraded);
        assert_eq!(refusal.exit_code(), 4);
        assert_eq!(refusal.last_verified_seq, Some(12));
        let doctor = sup.doctor_probe();
        assert_eq!(doctor.operations_generation, operations);
        assert_eq!(doctor.degraded_contexts[context], 12);
        assert_eq!(sup.writer_restart_count(context), 0);
        assert_eq!(sup.active_writer_count(context), 0);
        assert_eq!(
            sup.check_fresh_read(context, 13).unwrap_err().code,
            RuntimeRefusalCode::ProjectionRebuilding
        );
        let unknown =
            ledger.evaluate_durable_deadline(context, batch, Duration::from_millis(1), false);
        assert_eq!(unknown.exit_code(), 9);
        assert!(
            matches!(&unknown, CommitOutcome::Indeterminate { batch_id, refusal }
            if batch_id == batch && refusal.code == RuntimeRefusalCode::Indeterminate)
        );
        assert!(matches!(
            ledger.lookup(context, batch, "other"),
            Err(BatchLookupError::PrincipalMismatch { .. })
        ));
        assert!(matches!(
            ledger.submit(context, batch, "other"),
            Err(BatchLookupError::PrincipalMismatch { .. })
        ));
        // A successful sync of the same file does not settle the original batch.
        let retry =
            publish_durable(&dir, NAME, PAYLOAD, check, DurabilityClass::Durable, true).unwrap();
        assert!(retry.preserved_existing);
        assert_eq!(
            ledger.lookup(context, batch, principal),
            Ok(BatchStatus::InFlight)
        );
        assert!(sup.record_verified_commit(context, 13).is_err());
    }
}
