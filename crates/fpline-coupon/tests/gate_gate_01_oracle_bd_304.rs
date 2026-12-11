//! BD-304: OracleStore (`BD-041`) pinning, independence, and post-pin tamper controls
//! for `FIX-GATE-GATE-01` (`tests/fixtures/gate_gate_01/`).
#![forbid(unsafe_code)]

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use fpline_coupon::oracle::{
    DEFAULT_FIXTURE_BUDGET_BYTES, OracleCaptureRecord, OracleError, OracleStore,
};
use fpline_object::build_merkle_layout;

static SEQ: AtomicU64 = AtomicU64::new(1);

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(Path::parent)
        .expect("workspace root")
        .to_path_buf()
}

fn scratch(label: &str) -> PathBuf {
    let n = SEQ.fetch_add(1, Ordering::Relaxed);
    let d = std::env::temp_dir().join(format!("fpline-bd304-oracle-{label}-{}-{n}", std::process::id()));
    fs::create_dir_all(&d).expect("create scratch dir");
    d
}

#[test]
fn gate_gate_01_manifest_pins_verifies_and_refuses_self_review_candidate_or_tamper() {
    let root = repo_root();
    let dir = scratch("pin");
    let mut store = OracleStore::open(&dir.join("oracles"), DEFAULT_FIXTURE_BUDGET_BYTES)
        .expect("open OracleStore");

    let manifest_bytes = fs::read(root.join("tests/fixtures/gate_gate_01/manifest.json"))
        .expect("read FIX-GATE-GATE-01 manifest.json");
    let expected_bytes = fs::read(root.join("tests/fixtures/gate_gate_01/valid_t1_kill/expected.json"))
        .expect("read valid_t1_kill expected.json");
    let in_root = *build_merkle_layout(&manifest_bytes).root.as_bytes();
    let out_root = *build_merkle_layout(&expected_bytes).root.as_bytes();

    let base_rec = OracleCaptureRecord {
        oracle_id: "FIX-GATE-GATE-01".into(),
        version: 1,
        source: "plan:COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md:§51.10,§52.3,§52.6".into(),
        retrieved_at: "2026-12-11T00:00:00Z".into(),
        publisher_version: "fix-gate-gate-01/v1".into(),
        licence: "synthetic-test-fixture-cc0".into(),
        inputs_digest: in_root,
        outputs_digest: out_root,
        command: "python3 -I generate_bd304_corpus.py --seed 20261211".into(),
        captured_by: "agy-build-1".into(),
        reviewer: "agy-build-1".into(),
        cohort_ids: vec![],
        cfr_edition: None,
        regulation_derived: false,
        bead_ref: Some("BD-304".into()),
        erratum_reason: None,
        tombstoned_by_version: None,
        payload_bytes: (manifest_bytes.len() + expected_bytes.len()) as u64,
    };

    // 1. Self-review refuses (reviewer == captured_by).
    assert!(
        matches!(
            store.pin_oracle(base_rec.clone(), &manifest_bytes, &expected_bytes),
            Err(OracleError::SelfReviewed { .. })
        ),
        "OracleStore must refuse self-reviewed FIX-GATE-GATE-01 capture"
    );

    // 2. Candidate-generated command refuses (INV-COUP-02).
    let mut cand_rec = base_rec.clone();
    cand_rec.reviewer = "codex-build-1".into();
    cand_rec.command = "fpline gate check --milestone M0".into();
    assert!(
        matches!(
            store.pin_oracle(cand_rec, &manifest_bytes, &expected_bytes),
            Err(OracleError::CandidateGenerated { .. })
        ),
        "OracleStore must refuse candidate-generated expected output"
    );

    // 3. Edited expected.json (1 byte) refuses TamperedPayload before pinning.
    let mut peer_rec = base_rec;
    peer_rec.reviewer = "codex-build-1".into();
    let mut tampered = expected_bytes.clone();
    tampered.push(b'\n');
    assert!(
        matches!(
            store.pin_oracle(peer_rec.clone(), &manifest_bytes, &tampered),
            Err(OracleError::TamperedPayload { .. })
        ),
        "1-byte edited expected.json must fail Merkle digest verification"
    );

    // 4. Clean independent-reviewer capture pins and verifies intact.
    let pinned = store
        .pin_oracle(peer_rec, &manifest_bytes, &expected_bytes)
        .expect("pin valid independent-reviewer FIX-GATE-GATE-01");
    let verified = store
        .verify_and_read("FIX-GATE-GATE-01", 1)
        .expect("verify pinned FIX-GATE-GATE-01");
    assert_eq!(verified.record.inputs_digest, pinned.inputs_digest);
    assert_eq!(verified.inputs, manifest_bytes);
    assert_eq!(verified.outputs, expected_bytes);
    let _ = fs::remove_dir_all(&dir);
}
