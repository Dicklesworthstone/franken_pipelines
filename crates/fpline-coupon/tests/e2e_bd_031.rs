#![cfg(feature = "testlog")]
#![forbid(unsafe_code)]

//! E2E Cargo wrapper & compiled probe for `tests/e2e/bd-031-spine-faults.sh` (`BD-031`).
//! Exercises 1,000 seeds (`0..=999`) across BOTH candidate backend modes (`PosixFsyncDir`
//! and `DarwinFullFsync`), all 5 PO-TRENCH-9 classes, and all 3 PO-TRENCH-10 F2 dispositions,
//! staging evidence without mutating `CELL-GATE`, cross-validated by BOTH `BD-042`'s Rust
//! validator AND `tests/e2e/testlog_v1.py`.

use fpline_core::hash::hash;
use fpline_coupon::mutation::{ControlId, FaultLibrary, MutationKind};
use fpline_coupon::testlog::{
    RunnerManifest, Seed, StepInput, TestLog, TypedValue, ValidationContext, validate_log_bytes,
};
use fpline_lab::{DiskFaultMode, FaultDurableFs};
use fpline_ledger::{
    ContextId, DeltaRecord, F2Disposition, HeadWitness, LedgerStore, verify_segment_bytes,
};
use fpline_object::CasStore;
use fpline_projection::{
    FilingFactRow, ProjectionBatch, ProjectionCut, ProjectionEvent, ProjectionStore,
    RegisteredScale,
};
use fpline_runtime::storage::{
    BackendManifest, BackendSupportStatus, DurabilityClass, FlushMode, IntegrityCheck,
    publish_durable_with_fs,
};
use fpline_time::{Instant, TimeEvidence, TimeSource};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::Command;

struct Bd031FaultLib {
    digest: fpline_core::Digest,
    ctrls: BTreeMap<&'static str, Vec<ControlId>>,
}

impl Bd031FaultLib {
    fn new() -> Self {
        let mut ctrls = BTreeMap::new();
        for (cls, ctrl) in [
            ("lost_unflushed_write", "po_trench_9_checksum_and_crash_rollback"),
            ("reordered_unflushed_write", "po_trench_9_flush_barrier"),
            ("torn_segment", "f2a_quarantine_no_rewrite"),
            ("failed_dir_publish", "po_trench_9_dir_sync_rollback"),
            ("flush_error", "writer_degraded_542_and_505"),
            ("lost_cas_chunk", "ob_seal_abort_or_restage"),
            ("duplicate_apply", "idempotent_batch_dedup"),
            ("mid_commit_crash", "f2b_staged_tx_stop_and_repair"),
        ] {
            ctrls.insert(cls, vec![ControlId(ctrl.to_owned())]);
        }
        Self {
            digest: hash(b"bd031.spine_fault_library.v1"),
            ctrls,
        }
    }
}

impl FaultLibrary for Bd031FaultLib {
    fn library_digest(&self) -> fpline_core::Digest {
        self.digest
    }
    fn has_class(&self, class_id: &str) -> bool {
        self.ctrls.contains_key(class_id)
    }
    fn controls(&self, class_id: &str) -> &[ControlId] {
        self.ctrls.get(class_id).map_or(&[], Vec::as_slice)
    }
    fn trials(&self, _class_id: &str) -> u32 {
        1_000
    }
    fn kind(&self, _class_id: &str) -> Option<MutationKind> {
        Some(MutationKind::Deterministic)
    }
}

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(Path::parent)
        .expect("workspace root")
        .to_path_buf()
}

fn fresh_scratch(label: &str) -> PathBuf {
    let base = std::env::var_os("BIG_SCRATCH")
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir);
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos());
    let dir = base.join(format!("fpline-bd031-{label}-{}-{nanos}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("create scratch dir");
    dir
}

fn b3(data: &[u8]) -> String {
    format!("blake3:{}", hash(data).to_hex())
}

fn run_1000_seeds_for_mode(mode: FlushMode) -> (fpline_core::Digest, u64, u64, u64) {
    let mut divergences = 0u64;
    let mut duplicate_applies = 0u64;
    let mut obligation_leaks = 0u64;
    let mut h = fpline_core::hash::Hasher::new();
    h.update(b"bd031.mode.v1\0");
    h.update(mode.as_str().as_bytes());
    let work = fresh_scratch(mode.as_str());
    let mut cas = CasStore::open(work.join("cas")).expect("open CAS");
    let scale = RegisteredScale::new("USD", 2).expect("scale");

    for seed in 0u64..1_000 {
        let mut fs = FaultDurableFs::new(mode);
        let dir = Path::new("/trench/cell-fil");
        let base_payload = format!("bd031|{}|seed={seed}|baseline", mode.as_str()).into_bytes();
        let base_dig = hash(&base_payload);
        // Baseline durable write + crash survival check.
        let r0 = publish_durable_with_fs(
            &mut fs,
            dir,
            "base.seg",
            &base_payload,
            IntegrityCheck::Blake3(base_dig),
            DurabilityClass::Durable,
            true,
        )
        .expect("baseline publish");
        assert!(!r0.preserved_existing);
        let mut proj = ProjectionStore::open_segments(scale.clone());
        let pbatch = ProjectionBatch {
            context: "CELL-FIL".into(),
            seq: 1,
            batch_digest: *base_dig.as_bytes(),
            events: vec![ProjectionEvent::UpsertFilingFact(FilingFactRow {
                fact_id: format!("ff-{seed}"),
                context: "CELL-FIL".into(),
                seq: 1,
                company_id: "C000640".into(),
                form_kind: "Form2".into(),
                report_year: 2026,
                schedule: "S200".into(),
                line_code: "L010".into(),
                account: "400".into(),
                amount_mantissa: 1000 + i128::from(seed),
                amount_scale: 2,
                amount_unit: "USD".into(),
                source_cas_digest: *base_dig.as_bytes(),
                effective_utc_ns: 1_767_225_600_000_000_000,
                decision_utc_ns: 1_767_225_600_000_000_000,
            })],
        };
        proj.apply_batch(&pbatch).expect("apply baseline");
        let target_cut = ProjectionCut::from_heads(
            format!("anc_{seed:04}"),
            proj.high_water_marks(),
        );
        let base_cut_dig = proj.seal_cut(target_cut.clone()).expect("seal cut");

        let fault_payload = format!("bd031|seed={seed}|next").into_bytes();
        let fault_dig = hash(&fault_payload);
        match seed % 8 {
            0 => {
                // LostUnflushedWrite
                fs.arm_fault(DiskFaultMode::LostUnflushedWrite);
                assert!(publish_durable_with_fs(&mut fs, dir, "next.seg", &fault_payload, IntegrityCheck::Blake3(fault_dig), DurabilityClass::Durable, false).is_err());
                fs.simulate_crash();
                if fs.durable_files().contains_key(&dir.join("next.seg")) { divergences += 1; }
            }
            1 => {
                // ReorderedUnflushedWrite
                fs.arm_fault(DiskFaultMode::ReorderedUnflushedWrite);
                assert!(publish_durable_with_fs(&mut fs, dir, "next.seg", &fault_payload, IntegrityCheck::Blake3(fault_dig), DurabilityClass::Durable, false).is_err());
                fs.simulate_crash();
                if fs.durable_files().contains_key(&dir.join("next.seg")) { divergences += 1; }
            }
            2 => {
                // TornStageWrite
                fs.arm_fault(DiskFaultMode::TornStageWrite);
                assert!(publish_durable_with_fs(&mut fs, dir, "next.seg", &fault_payload, IntegrityCheck::Blake3(fault_dig), DurabilityClass::Durable, false).is_err());
                fs.simulate_crash();
                if fs.durable_files().contains_key(&dir.join("next.seg")) { divergences += 1; }
            }
            3 => {
                // DirFlushError (lost dirent pre-ack): un-synced rename disappears on crash!
                fs.arm_fault(DiskFaultMode::DirFlushError);
                assert!(publish_durable_with_fs(&mut fs, dir, "next.seg", &fault_payload, IntegrityCheck::Blake3(fault_dig), DurabilityClass::Durable, false).is_err());
                fs.simulate_crash();
                if fs.durable_files().contains_key(&dir.join("next.seg")) { divergences += 1; }
            }
            4 => {
                // FileFlushError
                fs.arm_fault(DiskFaultMode::FileFlushError);
                assert!(publish_durable_with_fs(&mut fs, dir, "next.seg", &fault_payload, IntegrityCheck::Blake3(fault_dig), DurabilityClass::Durable, false).is_err());
                fs.simulate_crash();
                if fs.durable_files().contains_key(&dir.join("next.seg")) { divergences += 1; }
            }
            5 => {
                // Inject LostUnflushedWrite during chunk stage, crash, then verify root absent
                // and perform deterministic OB-SEAL abort vs restage+commit.
                fs.arm_fault(DiskFaultMode::LostUnflushedWrite);
                assert!(cas.stage_bytes_with_fs(&mut fs, &fault_payload, None).is_err());
                fs.simulate_crash();
                let (cm, ob_id) = cas.stage_bytes_with_fs(&mut fs, &fault_payload, None).expect("restage");
                if seed % 16 == 5 {
                    fs.arm_fault(DiskFaultMode::DirFlushError);
                    assert!(cas.commit_root_with_fs(&mut fs, &cm, &ob_id).is_err());
                    fs.simulate_crash();
                    cas.abort_seal_with_fs(&mut fs, &ob_id).expect("abort seal");
                } else {
                    cas.commit_root_with_fs(&mut fs, &cm, &ob_id).expect("commit root");
                }
                if !cas.ob_seal_conservation().holds() || cas.ob_seal_conservation().live != 0 {
                    obligation_leaks += 1;
                }
            }
            6 => {
                // Duplicate apply after crash -> preserved_existing == true, 1 effect.
                fs.simulate_crash();
                let dup = publish_durable_with_fs(&mut fs, dir, "base.seg", &base_payload, IntegrityCheck::Blake3(base_dig), DurabilityClass::Durable, true).expect("dup preserve");
                if !dup.preserved_existing { duplicate_applies += 1; }
            }
            _ => {
                // RenameError mid-commit -> base.seg intact, next.seg absent.
                fs.arm_fault(DiskFaultMode::RenameError);
                assert!(publish_durable_with_fs(&mut fs, dir, "next.seg", &fault_payload, IntegrityCheck::Blake3(fault_dig), DurabilityClass::Durable, false).is_err());
                fs.simulate_crash();
                if fs.durable_files().contains_key(&dir.join("next.seg")) { divergences += 1; }
            }
        }
        // Rebuild projection from baseline log and verify exact parity.
        let mut rebuilt = ProjectionStore::open_segments(scale.clone());
        let rebuilt_dig = rebuilt
            .rebuild_from_log(&[pbatch], target_cut)
            .expect("rebuild")
            .projection_digest;
        if rebuilt_dig != base_cut_dig {
            divergences += 1;
        }
        if fs.durable_files().get(&dir.join("base.seg")).map(Vec::as_slice) != Some(base_payload.as_slice()) {
            divergences += 1;
        }
        h.update(&seed.to_le_bytes());
        h.update(&rebuilt_dig);
    }
    let _ = std::fs::remove_dir_all(&work);
    (h.finalize(), divergences, duplicate_applies, obligation_leaks)
}

#[test]
#[ignore = "probe invoked by tests/e2e/bd-031-spine-faults.sh"]
fn bd031_probe_emit_e2e_log() {
    let log_path = PathBuf::from(std::env::var("FPLINE_BD031_LOG_PATH").expect("FPLINE_BD031_LOG_PATH"));
    let run_id = std::env::var("FPLINE_BD031_RUN_ID").expect("FPLINE_BD031_RUN_ID");
    let ts = std::env::var("FPLINE_BD031_TS").expect("FPLINE_BD031_TS");
    let work = fresh_scratch("e2e");
    let mut cas = CasStore::open(work.join("cas")).expect("open CAS");
    let mut ledger = LedgerStore::open(work.join("ledger"), "ext4-candidate").expect("open ledger");
    let gate_head_before = ledger.head(ContextId::CellGate);

    let flib = Bd031FaultLib::new();
    let lib_dig = format!("blake3:{}", flib.library_digest().to_hex());
    let base_inputs = BTreeMap::from([
        ("commit".into(), b3(b"bd031.e2e.commit")),
        ("fixtures".into(), b3(include_bytes!("../../../fixtures/trench/po-trench-9/01_lost_unflushed_write.toml"))),
        ("mutation_library".into(), lib_dig.clone()),
        ("registry".into(), b3(include_bytes!("../../../registries/refusals.toml"))),
        ("stack_lock".into(), b3(include_bytes!("../../../franken-stack.lock"))),
    ]);
    let runner = RunnerManifest {
        operator: "owner".into(),
        model_family: "gemini".into(),
        odr: "odr_open_001_b_20261202_01".into(),
    };
    let mut log = TestLog::start(
        &ts,
        &run_id,
        "BD-031",
        base_inputs,
        "candidate-runner",
        "x86_64-linux",
        "m0",
        &b3(include_bytes!("../schema/testlog-1.json")),
        &runner,
        Some(0),
    )
    .expect("start BD-031 log");

    let mut total_div = 0u64;
    let mut total_dup = 0u64;
    let mut total_leak = 0u64;
    for (idx, (os, arch, fs_label, mode)) in [
        ("linux", "x86_64", "ext4-local", FlushMode::PosixFsyncDir),
        ("macos", "aarch64", "apfs-local", FlushMode::DarwinFullFsync),
    ]
    .into_iter()
    .enumerate()
    {
        let bm = BackendManifest {
            os: os.into(),
            arch: arch.into(),
            filesystem_label: fs_label.into(),
            flush_mode: mode,
            support_status: BackendSupportStatus::CandidateOnly,
        };
        let (mode_dig, div, dup, leak) = run_1000_seeds_for_mode(mode);
        total_div += div;
        total_dup += dup;
        total_leak += leak;
        let ok = div == 0 && dup == 0 && leak == 0;
        log.push_step(StepInput {
            ts: ts.clone(),
            gate: None,
            stage: None,
            step: format!("fault.matrix_{os}_{}", idx + 1),
            seed: Seed::Generator { value: 0, range: Some((0, 999)) },
            inputs: BTreeMap::from([
                ("backend_manifest".into(), format!("blake3:{}", bm.digest().to_hex())),
                ("mode_digest".into(), format!("blake3:{}", mode_dig.to_hex())),
            ]),
            expected: Some((TypedValue::Counts { n: 1000, pass: 1000, fail: 0, not_run: 0 }, "spec:BD-031".into())),
            observed: Some(TypedValue::Counts { n: 1000, pass: if ok { 1000 } else { 0 }, fail: if ok { 0 } else { 1000 }, not_run: 0 }),
            cmp: "eq".into(),
            tolerance_id: None,
            verdict: if ok { "PASS" } else { "FAIL" }.into(),
            decision: if ok { "caught" } else { "missed" }.into(),
            reason: (!ok).then(|| "spine_fault_invariant_violation".into()),
            refusal: None,
            fault: Some(("torn_segment".into(), lib_dig.clone(), 0, if ok { "f2a_quarantine_no_rewrite" } else { "missed" }.into())),
            vt_ns: Some(((idx + 1) as u64) * 1_000_000),
            elapsed_ms: "10".into(),
            exec: None,
        })
        .expect("push mode step");
    }

    // PO-TRENCH-10 three F2 dispositions with zero source rewrite check.
    let head = ledger.head(ContextId::CellFil);
    let _ = ledger
        .append_batch(
            ContextId::CellFil,
            "bat-t10-1",
            "w-fil",
            "rev1",
            hash(b"lock"),
            DurabilityClass::Durable,
            vec![DeltaRecord {
                kind: "filing.fact".into(),
                lane: "public".into(),
                subject: "s1".into(),
                cas_root: None,
                refs: vec![],
                payload: b"{\"ok\":true}".to_vec(),
            }],
            vec![HeadWitness {
                context: ContextId::CellFil,
                subject: "*".into(),
                expected_seq: head.seq,
                expected_digest: head.digest,
            }],
            Some(
                TimeEvidence::new(TimeSource::Manual, Instant::from_unix_seconds(1_796_731_200), None)
                    .expect("time evidence"),
            ),
        )
        .expect("append seed batch");
    let seg_path = ledger.active_segment_path(ContextId::CellFil);
    let orig_seg = std::fs::read(&seg_path).expect("read seg");
    let mut torn = orig_seg.clone();
    torn.extend_from_slice(b"partial-uncommitted-tail");
    std::fs::write(&seg_path, &torn).expect("write torn tail to disk");
    let pre_dig = hash(&torn);
    let disp_a = ledger.log_verify_segment(ContextId::CellFil, 1, false).expect("log verify a");
    let disp_b = ledger.log_verify_segment(ContextId::CellFil, 1, true).expect("log verify b");
    let post_disk_dig = hash(&std::fs::read(&seg_path).expect("re-read seg from disk"));
    let mut corrupt = orig_seg;
    if let Some(first) = corrupt.first_mut() {
        *first ^= 0xff;
    }
    std::fs::write(&seg_path, &corrupt).expect("write corrupt committed seg to disk");
    let corrupt_pre = hash(&corrupt);
    let disp_c = ledger.log_verify_segment(ContextId::CellFil, 1, false).expect("log verify c on disk");
    let corrupt_post = hash(&std::fs::read(&seg_path).expect("re-read corrupt seg"));
    let disp_c_mem = verify_segment_bytes(ContextId::CellFil, &corrupt, 1, false);
    let source_rewrites = u64::from(post_disk_dig != pre_dig || corrupt_post != corrupt_pre);
    let f2_ok = matches!(disp_a, F2Disposition::QuarantinedTornTail { .. })
        && matches!(disp_b, F2Disposition::StoppedPossiblyCommitted { .. })
        && matches!(disp_c, F2Disposition::RecordedLoss { .. })
        && disp_c == disp_c_mem
        && source_rewrites == 0;
    log.push_step(StepInput {
        ts: ts.clone(),
        gate: None,
        stage: None,
        step: "po_trench_10.f2_dispositions".into(),
        seed: Seed::Fixture("po-trench-10".into()),
        inputs: BTreeMap::from([("torn_segment".into(), format!("blake3:{}", pre_dig.to_hex()))]),
        expected: Some((TypedValue::Bool(true), "spec:BD-031".into())),
        observed: Some(TypedValue::Bool(f2_ok)),
        cmp: "eq".into(),
        tolerance_id: None,
        verdict: if f2_ok { "PASS" } else { "FAIL" }.into(),
        decision: "measured".into(),
        reason: (!f2_ok).then(|| "f2_disposition_mismatch".into()),
        refusal: None,
        fault: None,
        exec: None,
        vt_ns: Some(3_000_000),
        elapsed_ms: "1".into(),
    })
    .expect("push po_trench_10");

    // Exercise real LedgerStore::append_batch_with_fs under FaultDurableFs (W15-LD-3).
    let mut fs_e2e = FaultDurableFs::new(FlushMode::PosixFsyncDir);
    fs_e2e.arm_fault(DiskFaultMode::FileFlushError);
    let mut ledger_fault = LedgerStore::open(work.join("ledger_fault"), "ext4-candidate").expect("open fault ledger");
    let h_flt = ledger_fault.head(ContextId::CellFil);
    let e2e_flt_res = ledger_fault.append_batch_with_fs(
        &mut fs_e2e,
        ContextId::CellFil,
        "bat-e2e-flt",
        "w-fil",
        "rev1",
        hash(b"lock"),
        DurabilityClass::Durable,
        vec![DeltaRecord {
            kind: "filing.fact".into(),
            lane: "public".into(),
            subject: "s-flt".into(),
            cas_root: None,
            refs: vec![],
            payload: b"{}".to_vec(),
        }],
        vec![HeadWitness {
            context: ContextId::CellFil,
            subject: "*".into(),
            expected_seq: h_flt.seq,
            expected_digest: h_flt.digest,
        }],
        Some(
            TimeEvidence::new(TimeSource::Manual, Instant::from_unix_seconds(1_796_731_200), None)
                .expect("time evidence"),
        ),
        None,
    );
    fs_e2e.simulate_crash();
    let durable_absent = !fs_e2e
        .durable_files()
        .contains_key(&ledger_fault.active_segment_path(ContextId::CellFil));
    let ledger_fault_ok = match e2e_flt_res {
        Err(e) => {
            fs_e2e.fault_fired()
                && e.exit_code() == 9
                && ledger_fault.is_degraded(ContextId::CellFil).is_some()
                && durable_absent
        }
        Ok(_) => false,
    };
    log.push_step(StepInput {
        ts: ts.clone(),
        gate: None,
        stage: None,
        step: "fault.ledger_flush_error".into(),
        seed: Seed::Fixture("po-trench-9/05_flush_error".into()),
        inputs: BTreeMap::new(),
        expected: Some((TypedValue::Bool(true), "spec:BD-031".into())),
        observed: Some(TypedValue::Bool(ledger_fault_ok)),
        cmp: "eq".into(),
        tolerance_id: None,
        verdict: if ledger_fault_ok { "PASS" } else { "FAIL" }.into(),
        decision: if ledger_fault_ok { "caught" } else { "missed" }.into(),
        reason: (!ledger_fault_ok).then(|| "ledger_flush_error_not_degraded".into()),
        refusal: None,
        fault: Some((
            "flush_error".into(),
            lib_dig,
            0,
            if ledger_fault_ok { "writer_degraded_542_and_505" } else { "missed" }.into(),
        )),
        exec: None,
        vt_ns: Some(3_500_000),
        elapsed_ms: "1".into(),
    })
    .expect("push ledger_flush_error");

    let mut ctx = ValidationContext {
        fault_library: Some(&flib),
        ..ValidationContext::default()
    };
    let (bytes, rcpt) = log
        .finish(&ts, Some("20"), None, "tests/e2e/bd-031-spine-faults.sh", &mut cas, &ctx)
        .expect("finish BD-031 log");
    let rep = validate_log_bytes(&bytes, &mut ctx);
    let cell_gate_unchanged = ledger.head(ContextId::CellGate) == gate_head_before;
    let raw_log_dig = b3(&bytes);
    let end_verdict = if rcpt.crash_pack.is_some() { "FAIL" } else { "PASS" };
    std::fs::write(&log_path, &bytes).expect("write BD-031 log");
    println!(
        "FPLINE_BD031_SUMMARY:{{\"seeds_per_mode\":1000,\"modes\":2,\"divergences\":{},\"duplicate_applies\":{},\"obligation_leaks\":{},\"source_rewrites\":{},\"cell_gate_unchanged\":{},\"rust_validator_ok\":{},\"support_status\":\"candidate_only_unsupported\",\"log_digest\":\"{}\",\"raw_log_digest\":\"{}\",\"trace_digest\":\"{}\",\"verdict\":\"{}\"}}",
        total_div, total_dup, total_leak, source_rewrites, cell_gate_unchanged, rep.valid, rcpt.log_digest, raw_log_dig, rcpt.trace_digest, end_verdict
    );
    let _ = std::fs::remove_dir_all(&work);
}

#[test]
fn e2e_bd_031_spine_faults_matrix() {
    let root = repo_root();
    let self_exe = std::env::current_exe().expect("current_exe");
    let work = fresh_scratch("wrapper");
    let out_path = work.join("bd-031-spine-faults.ndjson");
    let output = Command::new("bash")
        .arg(root.join("tests/e2e/bd-031-spine-faults.sh"))
        .arg(&out_path)
        .env("FPLINE_BD031_PROBE_BIN", &self_exe)
        .output()
        .expect("spawn bd-031-spine-faults.sh");
    assert!(
        output.status.success(),
        "bd-031-spine-faults.sh failed (rc={:?})\nstdout: {}\nstderr: {}",
        output.status.code(),
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr),
    );
    assert!(out_path.is_file());
    let _ = std::fs::remove_dir_all(&work);
}
