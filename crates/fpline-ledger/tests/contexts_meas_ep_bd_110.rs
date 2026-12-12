//! BD-110 `fpline-ledger` unit, property, and negative tests for `CELL-MEAS` and `CELL-EP`:
//! - `meas_vintage_v1_supersedes_v0_without_mutation`
//! - `meas_stale_witness_exit_6`
//! - `ep_root_requires_scorer_receipt`
//! - `ep_rejects_plant_state_delta`
//! - `second_writer_files_correction_request`
//! - random batch sequences with crash-and-reopen leaving identical digests
//! - negative `FPLINE-REF-108 EditNotSupersede` and `FPLINE-REF-542 WriterDegraded` (exit 4)
#![forbid(unsafe_code)]

use fpline_core::hash::hash;
use fpline_formats::QtyParts;
use fpline_formats::trench_m1::{
    CloseComponentStatus, EpisodeRootPublication, MeasVintageDelta, PeriodCloseDelta,
};
use fpline_ledger::{
    ContextHead, ContextId, DeltaRecord, F2Disposition, HeadWitness, LedgerError, LedgerStore,
    publish_anchor,
};
use fpline_runtime::budget::RuntimeRefusalCode;
use fpline_runtime::storage::{DurabilityClass, DurableFs, FlushMode, PersistFault};
use fpline_time::{Instant, TimeEvidence, TimeSource};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

static DIR_SEQ: AtomicU64 = AtomicU64::new(1);

fn temp_dir(tag: &str) -> PathBuf {
    let n = DIR_SEQ.fetch_add(1, Ordering::Relaxed);
    let p = std::env::temp_dir().join(format!(
        "fpline_bd110_ledger_{tag}_{}_{}",
        std::process::id(),
        n
    ));
    let _ = std::fs::remove_dir_all(&p);
    std::fs::create_dir_all(&p).unwrap();
    p
}

fn time_ev(secs: i64) -> TimeEvidence {
    TimeEvidence::new(TimeSource::Ntp, Instant::from_unix_seconds(secs), Some(10)).unwrap()
}

fn dth_qty(mantissa: i128) -> QtyParts {
    QtyParts {
        mantissa,
        scale: 2,
        kind: "Dth".into(),
        basis: "dry_60F_14.73psia".into(),
        source_scale: 2,
        reporting_scale: 2,
        currency: None,
    }
}

fn meas_delta(point: &str, day: &str, vintage: u32, mantissa: i128) -> DeltaRecord {
    let rec = MeasVintageDelta {
        claim_id: format!("clm_{point}_{day}_v{vintage}").replace('-', ""),
        point_id: point.into(),
        gas_day: day.into(),
        vintage,
        supersedes_vintage: vintage.checked_sub(1),
        quantity: dth_qty(mantissa),
        heating_value: Some(QtyParts {
            mantissa: 103_250,
            scale: 2,
            kind: "Btu_per_scf".into(),
            basis: "dry_60F_14.73psia".into(),
            source_scale: 2,
            reporting_scale: 2,
            currency: None,
        }),
        source_cas_digest: hash(format!("cas:{point}:{day}:v{vintage}").as_bytes()),
        correction_reason: if vintage > 0 {
            Some(format!("ppa_vintage_{vintage}"))
        } else {
            None
        },
    };
    let payload = rec.encode().expect("encode MeasVintageDelta");
    DeltaRecord {
        subject: rec.vintage_subject(),
        kind: "meas.vintage.v2".into(),
        lane: "operator".into(),
        cas_root: Some(rec.source_cas_digest),
        refs: vec![],
        payload,
    }
}

fn ep_root_delta(ep_id: &str, principal: &str, score: i128) -> DeltaRecord {
    let bundle_root = hash(format!("bundle:{ep_id}").as_bytes());
    let rec = EpisodeRootPublication {
        episode_id: ep_id.into(),
        campaign_id: "cmp_0000000000000001".into(),
        episode_bundle_root: bundle_root,
        campaign_manifest_digest: hash(b"campaign_manifest_v0"),
        scorer_receipt_id: format!("rcpt_{ep_id}"),
        scorer_receipt_digest: hash(format!("rcpt:{ep_id}").as_bytes()),
        scorer_principal: principal.into(),
        seed_commitment: hash(format!("seed_commit:{ep_id}").as_bytes()),
        action_log_digest: hash(format!("actions:{ep_id}").as_bytes()),
        observation_digest: hash(format!("obs:{ep_id}").as_bytes()),
        primary_score_mantissa: score,
        primary_score_scale: 6,
        primary_score_unit: "score_pts".into(),
        aborted_reason: None,
        score_claim_id: Some(format!("clm_score_{ep_id}")),
    };
    let payload = rec.encode().expect("encode EpisodeRootPublication");
    DeltaRecord {
        subject: ep_id.into(),
        kind: "ep.root.v2".into(),
        lane: "gym".into(),
        cas_root: Some(bundle_root),
        refs: vec![],
        payload,
    }
}

#[test]
fn meas_vintage_v1_supersedes_v0_without_mutation() {
    let dir = temp_dir("v1_supersedes_v0");
    let mut store = LedgerStore::open(&dir, "local-posix-fs").unwrap();
    store.register_writer(ContextId::CellMeas, "meas-writer");

    let d0 = meas_delta("pt_01", "2026-01-15", 0, 12_500_000);
    let r0 = store
        .append_batch(
            ContextId::CellMeas,
            "bat-meas-0",
            "meas-writer",
            "rev-1",
            hash(b"lock"),
            DurabilityClass::Durable,
            vec![d0.clone()],
            vec![],
            Some(time_ev(1_768_435_200)),
        )
        .unwrap();
    assert_eq!(r0.seq, 1);
    let v0_bytes_before = store.batches_for(ContextId::CellMeas)[0].deltas[0]
        .payload
        .clone();
    let v0_digest_before = store.batches_for(ContextId::CellMeas)[0].digest();
    assert!(store.meas_vintage_is_active("pt_01", "2026-01-15", 0));

    // Witness asserting v0 exists and is not yet superseded.
    let w_v0 = HeadWitness {
        context: ContextId::CellMeas,
        subject: "meas:pt_01:2026-01-15:v0".into(),
        expected_seq: r0.seq,
        expected_digest: r0.digest,
    };
    let d1 = meas_delta("pt_01", "2026-01-15", 1, 12_545_000);
    let r1 = store
        .append_batch(
            ContextId::CellMeas,
            "bat-meas-1",
            "meas-writer",
            "rev-1",
            hash(b"lock"),
            DurabilityClass::Durable,
            vec![d1],
            vec![w_v0],
            Some(time_ev(1_768_521_600)),
        )
        .unwrap();
    assert_eq!(r1.seq, 2);

    // v0 MUST remain byte-identical (INV-SUB-10 / PO-TRENCH-5)!
    assert_eq!(
        store.batches_for(ContextId::CellMeas)[0].deltas[0].payload,
        v0_bytes_before
    );
    assert_eq!(
        store.batches_for(ContextId::CellMeas)[0].digest(),
        v0_digest_before
    );
    assert!(!store.meas_vintage_is_active("pt_01", "2026-01-15", 0));
    assert!(store.meas_vintage_is_active("pt_01", "2026-01-15", 1));
    assert_eq!(
        store.meas_latest_vintage("pt_01", "2026-01-15").map(|(v, s, _)| (v, s)),
        Some((1, 2))
    );

    // Reopen from disk and confirm keyed vintage index is rebuilt identically!
    drop(store);
    let reopened = LedgerStore::open(&dir, "local-posix-fs").unwrap();
    assert_eq!(
        reopened.batches_for(ContextId::CellMeas)[0].deltas[0].payload,
        v0_bytes_before
    );
    assert!(!reopened.meas_vintage_is_active("pt_01", "2026-01-15", 0));
    assert!(reopened.meas_vintage_is_active("pt_01", "2026-01-15", 1));

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn meas_stale_witness_exit_6() {
    let dir = temp_dir("stale_witness");
    let mut store = LedgerStore::open(&dir, "local-posix-fs").unwrap();
    store.register_writer(ContextId::CellMeas, "meas-writer");

    let r0 = store
        .append_batch(
            ContextId::CellMeas,
            "bat-m0",
            "meas-writer",
            "rev-1",
            hash(b"lock"),
            DurabilityClass::Durable,
            vec![meas_delta("pt_02", "2026-01-16", 0, 5_000_000)],
            vec![],
            Some(time_ev(1_768_435_200)),
        )
        .unwrap();

    // Legitimate PPA v1 consumes v0 witness.
    let w_v0 = HeadWitness {
        context: ContextId::CellMeas,
        subject: "meas:pt_02:2026-01-16:v0".into(),
        expected_seq: r0.seq,
        expected_digest: r0.digest,
    };
    let r1 = store
        .append_batch(
            ContextId::CellMeas,
            "bat-m1",
            "meas-writer",
            "rev-1",
            hash(b"lock"),
            DurabilityClass::Durable,
            vec![meas_delta("pt_02", "2026-01-16", 1, 5_100_000)],
            vec![w_v0.clone()],
            Some(time_ev(1_768_521_600)),
        )
        .unwrap();
    assert_eq!(r1.seq, 2);

    // Competing write citing stale v0 witness (now superseded by v1) MUST refuse with exit 6
    // and consume ZERO sequence numbers!
    let err = store
        .append_batch(
            ContextId::CellMeas,
            "bat-m2-stale",
            "meas-writer",
            "rev-1",
            hash(b"lock"),
            DurabilityClass::Durable,
            vec![meas_delta("pt_02", "2026-01-16", 2, 5_200_000)],
            vec![w_v0],
            Some(time_ev(1_768_608_000)),
        )
        .unwrap_err();
    assert_eq!(err.exit_code(), 6);
    assert!(matches!(err, LedgerError::StaleWitness { .. }), "got {err:?}");
    assert_eq!(store.head(ContextId::CellMeas).seq, 2);

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn ep_root_requires_scorer_receipt() {
    let dir = temp_dir("ep_receipt");
    let mut store = LedgerStore::open(&dir, "local-posix-fs").unwrap();
    store.register_writer(ContextId::CellEp, "gym-host-ep-writer");

    // 1. JSON payload missing scorer_receipt_id / non-fpline-scored principal -> refused at commit!
    let missing_rcpt = DeltaRecord {
        subject: "ep_unreceipted".into(),
        kind: "ep.root".into(),
        lane: "gym".into(),
        cas_root: Some(hash(b"bundle")),
        refs: vec![],
        payload: br#"{"episode_id":"ep_unreceipted","campaign_id":"cmp_1","episode_bundle_root":"0101010101010101010101010101010101010101010101010101010101010101","campaign_manifest_digest":"0202020202020202020202020202020202020202020202020202020202020202","scorer_principal":"untrusted-actor","seed_commitment":"0303030303030303030303030303030303030303030303030303030303030303"}"#.to_vec(),
    };
    let err = store
        .append_batch(
            ContextId::CellEp,
            "bat-ep-bad",
            "gym-host-ep-writer",
            "rev-1",
            hash(b"lock"),
            DurabilityClass::Durable,
            vec![missing_rcpt],
            vec![],
            Some(time_ev(1_768_435_200)),
        )
        .unwrap_err();
    assert!(matches!(err, LedgerError::Law(ref l) if l.code == 602), "got {err:?}");
    assert_eq!(store.head(ContextId::CellEp).seq, 0);

    // 2. Valid EpisodeRootPublication with fpline-scored rcpt_ + matching cas_root commits cleanly!
    let ok_delta = ep_root_delta("ep_0000000000000001", "fpline-scored", 987_654_321);
    let receipt = store
        .append_batch(
            ContextId::CellEp,
            "bat-ep-ok",
            "gym-host-ep-writer",
            "rev-1",
            hash(b"lock"),
            DurabilityClass::Durable,
            vec![ok_delta],
            vec![],
            Some(time_ev(1_768_435_201)),
        )
        .unwrap();
    assert_eq!(receipt.seq, 1);

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn ep_rejects_plant_state_delta() {
    let dir = temp_dir("ep_rejects_plant");
    let mut store = LedgerStore::open(&dir, "local-posix-fs").unwrap();
    store.register_writer(ContextId::CellEp, "gym-host-ep-writer");

    // Plant-state delta kind -> refused with 601 SealedTruthAccess!
    let plant_delta = DeltaRecord {
        subject: "ep_0001:step_1".into(),
        kind: "ep.plant_state".into(),
        lane: "gym".into(),
        cas_root: None,
        refs: vec![],
        payload: br#"{"pressures":[650.0],"linepack":12000}"#.to_vec(),
    };
    let err = store
        .append_batch(
            ContextId::CellEp,
            "bat-ep-plant",
            "gym-host-ep-writer",
            "rev-1",
            hash(b"lock"),
            DurabilityClass::Durable,
            vec![plant_delta],
            vec![],
            Some(time_ev(1_768_435_200)),
        )
        .unwrap_err();
    assert!(matches!(err, LedgerError::Law(ref l) if l.code == 601), "got {err:?}");
    assert_eq!(store.head(ContextId::CellEp).seq, 0);

    // Sealed-truth / raw seed_bytes embedded inside JSON ep.root -> also refused with 601!
    let leaked_truth = DeltaRecord {
        subject: "ep_0001".into(),
        kind: "ep.root".into(),
        lane: "gym".into(),
        cas_root: Some(hash(b"bundle")),
        refs: vec![],
        payload: br#"{"episode_id":"ep_0001","sealed_seed":"deadbeef","plant_state":[1,2,3]}"#
            .to_vec(),
    };
    let err2 = store
        .append_batch(
            ContextId::CellEp,
            "bat-ep-truth",
            "gym-host-ep-writer",
            "rev-1",
            hash(b"lock"),
            DurabilityClass::Durable,
            vec![leaked_truth],
            vec![],
            Some(time_ev(1_768_435_205)),
        )
        .unwrap_err();
    assert!(matches!(err2, LedgerError::Law(ref l) if l.code == 601), "got {err2:?}");
    assert_eq!(store.head(ContextId::CellEp).seq, 0);

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn second_writer_files_correction_request() {
    let dir = temp_dir("second_writer");
    let mut store = LedgerStore::open(&dir, "local-posix-fs").unwrap();
    store.register_writer(ContextId::CellMeas, "meas-owner");
    store.register_writer(ContextId::CellEp, "gym-host-ep-writer");

    // Second writer attempting CELL-MEAS is refused and correction request lands in CELL-QUAR!
    let err_meas = store
        .append_batch(
            ContextId::CellMeas,
            "bat-rogue-meas",
            "shadow-agent-rogue",
            "rev-1",
            hash(b"lock"),
            DurabilityClass::Durable,
            vec![meas_delta("pt_01", "2026-01-15", 0, 999)],
            vec![],
            Some(time_ev(1_768_435_200)),
        )
        .unwrap_err();
    assert!(
        matches!(
            err_meas,
            LedgerError::DuplicateWriter {
                context: ContextId::CellMeas,
                quarantined_seq: 1,
                ..
            }
        ),
        "got {err_meas:?}"
    );
    assert_eq!(store.head(ContextId::CellMeas).seq, 0);
    assert_eq!(store.head(ContextId::CellQuar).seq, 1);
    assert!(
        store.batches_for(ContextId::CellQuar)[0].deltas[0]
            .subject
            .starts_with("correction:CELL-MEAS:")
    );

    // Second writer attempting CELL-EP is refused and correction request lands in CELL-QUAR!
    let err_ep = store
        .append_batch(
            ContextId::CellEp,
            "bat-rogue-ep",
            "rogue-gym-actor",
            "rev-1",
            hash(b"lock"),
            DurabilityClass::Durable,
            vec![ep_root_delta("ep_0000000000000099", "fpline-scored", 100)],
            vec![],
            Some(time_ev(1_768_435_205)),
        )
        .unwrap_err();
    assert!(
        matches!(
            err_ep,
            LedgerError::DuplicateWriter {
                context: ContextId::CellEp,
                quarantined_seq: 2,
                ..
            }
        ),
        "got {err_ep:?}"
    );
    assert_eq!(store.head(ContextId::CellEp).seq, 0);
    assert_eq!(store.head(ContextId::CellQuar).seq, 2);
    assert!(
        store.batches_for(ContextId::CellQuar)[1].deltas[0]
            .subject
            .starts_with("correction:CELL-EP:")
    );

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn negative_edit_in_place_108_and_degraded_writer_542() {
    let dir = temp_dir("neg_108_542");
    let mut store = LedgerStore::open(&dir, "local-posix-fs").unwrap();
    store.register_writer(ContextId::CellMeas, "meas-writer");

    store
        .append_batch(
            ContextId::CellMeas,
            "bat-v0",
            "meas-writer",
            "rev-1",
            hash(b"lock"),
            DurabilityClass::Durable,
            vec![meas_delta("pt_03", "2026-01-17", 0, 1_000_000)],
            vec![],
            Some(time_ev(1_768_435_200)),
        )
        .unwrap();

    // Edit-in-place of v0 MUST refuse FPLINE-REF-108 EditNotSupersede (exit 3)!
    let err_108 = store
        .append_batch(
            ContextId::CellMeas,
            "bat-edit-v0",
            "meas-writer",
            "rev-1",
            hash(b"lock"),
            DurabilityClass::Durable,
            vec![meas_delta("pt_03", "2026-01-17", 0, 9_999_999)],
            vec![],
            Some(time_ev(1_768_435_210)),
        )
        .unwrap_err();
    assert_eq!(err_108.exit_code(), 3);
    assert!(
        matches!(err_108, LedgerError::Law(ref l) if l.code == 108 && l.title == "EditNotSupersede"),
        "expected 108 EditNotSupersede, got {err_108:?}"
    );
    assert_eq!(store.head(ContextId::CellMeas).seq, 1);

    // Inject persistence fault on CELL-MEAS -> writer degrades (542, exit 4), subsequent write refuses 542!
    #[derive(Default)]
    struct MeasFlushFaultFs {
        files: BTreeMap<PathBuf, Vec<u8>>,
    }
    impl DurableFs for MeasFlushFaultFs {
        fn flush_mode(&self) -> FlushMode {
            FlushMode::PosixFsyncDir
        }
        fn exists(&self, path: &Path) -> bool {
            self.files.contains_key(path)
        }
        fn read_bytes(&self, path: &Path) -> Result<Vec<u8>, PersistFault> {
            self.files
                .get(path)
                .cloned()
                .ok_or_else(|| PersistFault::VerificationFailed {
                    detail: "missing".to_owned(),
                })
        }
        fn write_temp(&mut self, temp_path: &Path, bytes: &[u8]) -> Result<usize, PersistFault> {
            self.files.insert(temp_path.to_path_buf(), bytes.to_vec());
            Ok(bytes.len())
        }
        fn flush_file(&mut self, _temp_path: &Path, _mode: FlushMode) -> Result<(), PersistFault> {
            Err(PersistFault::FileFlushFailed {
                detail: "EIO injected on CELL-MEAS segment fsync".to_owned(),
            })
        }
        fn rename(&mut self, from: &Path, to: &Path) -> Result<(), PersistFault> {
            if let Some(d) = self.files.remove(from) {
                self.files.insert(to.to_path_buf(), d);
            }
            Ok(())
        }
        fn flush_dir(&mut self, _dir: &Path, _mode: FlushMode) -> Result<(), PersistFault> {
            Ok(())
        }
        fn remove_file(&mut self, path: &Path) -> Result<(), PersistFault> {
            self.files.remove(path);
            Ok(())
        }
    }

    let mut vfs = MeasFlushFaultFs::default();
    let fault_err = store
        .append_batch_with_fs(
            &mut vfs,
            ContextId::CellMeas,
            "bat-fault",
            "meas-writer",
            "rev-1",
            hash(b"lock"),
            DurabilityClass::Durable,
            vec![meas_delta("pt_03", "2026-01-17", 1, 1_050_000)],
            vec![],
            Some(time_ev(1_768_435_220)),
            None,
        )
        .unwrap_err();
    assert_eq!(fault_err.exit_code(), 9);
    match fault_err {
        LedgerError::PersistenceFault {
            context,
            degraded_refusal,
            indeterminate_refusal,
            cause,
        } => {
            assert_eq!(context, ContextId::CellMeas);
            assert!(matches!(cause, PersistFault::FileFlushFailed { .. }));
            assert_eq!(degraded_refusal.code, RuntimeRefusalCode::WriterDegraded);
            assert_eq!(degraded_refusal.exit_code(), 4);
            assert_eq!(indeterminate_refusal.code, RuntimeRefusalCode::Indeterminate);
            assert_eq!(indeterminate_refusal.exit_code(), 9);
        }
        other => panic!("expected PersistenceFault on CELL-MEAS, got {other:?}"),
    }

    // Subsequent write on degraded writer MUST refuse 542 WriterDegraded with exit 4!
    let deg_err = store
        .append_batch(
            ContextId::CellMeas,
            "bat-after-degrade",
            "meas-writer",
            "rev-1",
            hash(b"lock"),
            DurabilityClass::Durable,
            vec![meas_delta("pt_03", "2026-01-17", 1, 1_050_000)],
            vec![],
            Some(time_ev(1_768_435_230)),
        )
        .unwrap_err();
    assert_eq!(deg_err.exit_code(), 4);
    assert!(
        matches!(deg_err, LedgerError::WriterDegraded(ref r) if r.code == RuntimeRefusalCode::WriterDegraded),
        "expected 542 WriterDegraded, got {deg_err:?}"
    );

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn property_random_batches_with_crash_and_reopen_leave_identical_digests() {
    // Run the exact same seeded batch sequence twice:
    // Run A: continuous single open;
    // Run B: random crash-and-reopen between commits.
    // Both runs MUST produce byte-identical segment digests, heads, and anchor digests!
    let dir_a = temp_dir("prop_crash_a");
    let dir_b = temp_dir("prop_crash_b");

    let mut store_a = LedgerStore::open(&dir_a, "local-posix-fs").unwrap();
    let mut store_b = LedgerStore::open(&dir_b, "local-posix-fs").unwrap();
    store_a.register_writer(ContextId::CellMeas, "meas-writer");
    store_a.register_writer(ContextId::CellEp, "ep-writer");
    store_b.register_writer(ContextId::CellMeas, "meas-writer");
    store_b.register_writer(ContextId::CellEp, "ep-writer");

    let mut rng: u64 = 0xBD11_0C4A_5400_7777;
    let mut next = || {
        rng = rng.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        rng
    };
    let mut next_vintage = [0u32; 4];

    for step in 0..24u64 {
        let ts = time_ev(1_768_435_200 + (step as i64) * 60);
        let roll = next() % 3;
        if roll == 0 {
            let slot = (next() % 4) as usize;
            let pt = format!("pt_{slot:02}");
            let v = next_vintage[slot];
            next_vintage[slot] += 1;
            let qty_val = 10_000_000 + ((step as i128) * 1_250);
            let d = meas_delta(&pt, "2026-01-15", v, qty_val);
            for st in [&mut store_a, &mut store_b] {
                st.append_batch(
                    ContextId::CellMeas,
                    format!("bat-m-{step}"),
                    "meas-writer",
                    "rev-1",
                    hash(b"lock"),
                    DurabilityClass::Durable,
                    vec![d.clone()],
                    vec![],
                    Some(ts),
                )
                .unwrap();
            }
        } else if roll == 1 {
            let close = PeriodCloseDelta {
                close_id: format!("clm_close_{step:04}"),
                period: "2026-01".into(),
                close_policy_id: "CLOSEPOL-STD-GAS-01".into(),
                vintage: step as u32,
                physical_status: CloseComponentStatus::Provisional,
                evidence_status: CloseComponentStatus::Closed,
                title_status: CloseComponentStatus::Closed,
                tracker_status: CloseComponentStatus::Provisional,
                settlement_status: CloseComponentStatus::Provisional,
                net_imbalance: dth_qty(-(step as i128) * 50),
                source_cas_digest: hash(format!("close:{step}").as_bytes()),
                correction_deadline: Some("2026-07-31".into()),
            };
            let d = DeltaRecord {
                subject: close.close_id.clone(),
                kind: "meas.close.v2".into(),
                lane: "operator".into(),
                cas_root: Some(close.source_cas_digest),
                refs: vec![],
                payload: close.encode().unwrap(),
            };
            for st in [&mut store_a, &mut store_b] {
                st.append_batch(
                    ContextId::CellMeas,
                    format!("bat-c-{step}"),
                    "meas-writer",
                    "rev-1",
                    hash(b"lock"),
                    DurabilityClass::Durable,
                    vec![d.clone()],
                    vec![],
                    Some(ts),
                )
                .unwrap();
            }
        } else {
            let ep_id = format!("ep_{step:016}");
            let d = ep_root_delta(&ep_id, "fpline-scored", 1_000_000 - (step as i128) * 10_000);
            for st in [&mut store_a, &mut store_b] {
                st.append_batch(
                    ContextId::CellEp,
                    format!("bat-e-{step}"),
                    "ep-writer",
                    "rev-1",
                    hash(b"lock"),
                    DurabilityClass::Durable,
                    vec![d.clone()],
                    vec![],
                    Some(ts),
                )
                .unwrap();
            }
        }

        // Simulate random crash-and-reopen on store_b!
        if next() % 2 == 0 {
            drop(store_b);
            store_b = LedgerStore::open(&dir_b, "local-posix-fs").unwrap();
            store_b.register_writer(ContextId::CellMeas, "meas-writer");
            store_b.register_writer(ContextId::CellEp, "ep-writer");
        }
    }

    assert_eq!(store_a.all_heads(), store_b.all_heads());
    assert_ne!(store_a.head(ContextId::CellMeas), ContextHead::GENESIS);
    assert_ne!(store_a.head(ContextId::CellEp), ContextHead::GENESIS);

    for ctx in [ContextId::CellMeas, ContextId::CellEp] {
        let disp_a = store_a.log_verify_segment(ctx, store_a.head(ctx).seq, false).unwrap();
        let disp_b = store_b.log_verify_segment(ctx, store_b.head(ctx).seq, false).unwrap();
        assert!(matches!(disp_a, F2Disposition::Healthy { .. }));
        assert_eq!(disp_a, disp_b);
    }

    let anc_a = publish_anchor(
        &store_a,
        "anc_0000000000000001",
        1,
        1,
        1,
        hash(b"tz"),
        hash(b"lock"),
        "rev-1",
        time_ev(1_768_500_000),
    )
    .unwrap();
    let anc_b = publish_anchor(
        &store_b,
        "anc_0000000000000001",
        1,
        1,
        1,
        hash(b"tz"),
        hash(b"lock"),
        "rev-1",
        time_ev(1_768_500_000),
    )
    .unwrap();
    assert_eq!(anc_a.digest(), anc_b.digest());
    assert!(anc_a.contexts.contains_key(&ContextId::CellMeas));
    assert!(anc_a.contexts.contains_key(&ContextId::CellEp));

    let _ = std::fs::remove_dir_all(&dir_a);
    let _ = std::fs::remove_dir_all(&dir_b);
}
