//! BD-304 integration tests for `xtask gate-corpus-check` (`FIX-GATE-GATE-01`).
#![forbid(unsafe_code)]

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};

static SEQ: AtomicU64 = AtomicU64::new(1);

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("workspace root")
        .to_path_buf()
}

fn scratch(label: &str) -> PathBuf {
    let n = SEQ.fetch_add(1, Ordering::Relaxed);
    let d = std::env::temp_dir().join(format!("fpline-bd304-xtask-{label}-{}-{n}", std::process::id()));
    fs::create_dir_all(&d).expect("create scratch dir");
    d
}

fn copy_dir_recursive(src: &Path, dst: &Path) {
    fs::create_dir_all(dst).expect("mkdir dst");
    for entry in fs::read_dir(src).expect("read_dir") {
        let entry = entry.expect("dir entry");
        let ty = entry.file_type().expect("file_type");
        let dst_path = dst.join(entry.file_name());
        if ty.is_dir() {
            copy_dir_recursive(&entry.path(), &dst_path);
        } else {
            fs::copy(entry.path(), dst_path).expect("copy file");
        }
    }
}

fn run_checker(dir: &Path, extra_args: &[&str]) -> (bool, String, String) {
    let root = repo_root();
    let xtask = env!("CARGO_BIN_EXE_xtask");
    let mut cmd = Command::new(xtask);
    cmd.arg("gate-corpus-check")
        .arg("--dir")
        .arg(dir)
        .arg("--roster")
        .arg(root.join("docs/delivery/roster.toml"))
        .arg("--json");
    for a in extra_args {
        cmd.arg(a);
    }
    let out = cmd.output().expect("run xtask gate-corpus-check");
    (
        out.status.success(),
        String::from_utf8_lossy(&out.stdout).into_owned(),
        String::from_utf8_lossy(&out.stderr).into_owned(),
    )
}

#[test]
fn gate_corpus_check_passes_with_allow_pending_and_refuses_strict_pending() {
    let corpus = repo_root().join("tests/fixtures/gate_gate_01");
    let (ok, stdout, stderr) = run_checker(&corpus, &["--allow-pending-review"]);
    assert!(ok, "gate-corpus-check --allow-pending-review failed:\nstdout={stdout}\nstderr={stderr}");
    assert!(stdout.contains("\"case_count\":63"), "expected 63 cases: {stdout}");
    assert!(stdout.contains("\"ok\":true"), "expected ok=true: {stdout}");

    // Strict mode (without --allow-pending-review) must refuse pending_independent_review.
    let (strict_ok, strict_out, _) = run_checker(&corpus, &[]);
    assert!(!strict_ok, "strict mode must refuse unreviewed corpus");
    assert!(strict_out.contains("review_pending"), "expected review_pending defect: {strict_out}");
}

#[test]
fn gate_corpus_check_negative_controls() {
    let src = repo_root().join("tests/fixtures/gate_gate_01");

    // 1. Deliberately removed case fails with missing_required_case.
    let d1 = scratch("removed_case");
    copy_dir_recursive(&src, &d1);
    let m_path = d1.join("manifest.json");
    let m_txt = fs::read_to_string(&m_path).unwrap();
    let replaced = m_txt.replace("\"orphan_id\"", "\"removed_case_placeholder\"");
    fs::write(&m_path, replaced).unwrap();
    let (ok, out, _) = run_checker(&d1, &["--allow-pending-review"]);
    assert!(!ok, "removed case must fail");
    assert!(out.contains("missing_required_case"), "expected missing_required_case: {out}");
    let _ = fs::remove_dir_all(&d1);

    // 2. Reviewer == author fails with self_review even under --allow-pending-review.
    let d2 = scratch("self_review");
    copy_dir_recursive(&src, &d2);
    let cap_path = d2.join("orphan_id/capture.json");
    let cap_txt = fs::read_to_string(&cap_path).unwrap();
    let self_cap = cap_txt.replace("\"reviewer\": \"\"", "\"reviewer\": \"agy-build-1\"");
    fs::write(&cap_path, self_cap).unwrap();
    let (ok, out, _) = run_checker(&d2, &["--allow-pending-review"]);
    assert!(!ok, "self_review must fail");
    assert!(out.contains("self_review"), "expected self_review defect: {out}");
    let _ = fs::remove_dir_all(&d2);

    // 3. Missing capture.json fails.
    let d3 = scratch("missing_capture");
    copy_dir_recursive(&src, &d3);
    fs::remove_file(d3.join("orphan_id/capture.json")).unwrap();
    let (ok, out, _) = run_checker(&d3, &["--allow-pending-review"]);
    assert!(!ok, "missing capture.json must fail");
    assert!(out.contains("missing_case_file"), "expected missing_case_file: {out}");
    let _ = fs::remove_dir_all(&d3);

    // 4. Duplicate case_id fails.
    let d4 = scratch("dup_case");
    copy_dir_recursive(&src, &d4);
    let m4 = fs::read_to_string(d4.join("manifest.json")).unwrap();
    let dup = m4.replace("\"case_id\": \"alias_not_canonical\"", "\"case_id\": \"orphan_id\"");
    fs::write(d4.join("manifest.json"), dup).unwrap();
    let (ok, out, _) = run_checker(&d4, &["--allow-pending-review"]);
    assert!(!ok, "duplicate case_id must fail");
    assert!(out.contains("duplicate_case_id"), "expected duplicate_case_id: {out}");
    let _ = fs::remove_dir_all(&d4);

    // 5. Missing plan clause in expected.json fails.
    let d5 = scratch("no_clause");
    copy_dir_recursive(&src, &d5);
    let e5 = fs::read_to_string(d5.join("orphan_id/expected.json")).unwrap();
    let bad_e5 = e5.replace("\"§51.10\",\n    \"§52.3\"", "");
    fs::write(d5.join("orphan_id/expected.json"), bad_e5).unwrap();
    let (ok, out, _) = run_checker(&d5, &["--allow-pending-review"]);
    assert!(!ok, "empty plan_clauses must fail");
    assert!(out.contains("missing_plan_clause"), "expected missing_plan_clause: {out}");
    let _ = fs::remove_dir_all(&d5);

    // 6. 1-byte edit to expected.json fails digest_mismatch.
    let d6 = scratch("tamper_expected");
    copy_dir_recursive(&src, &d6);
    let mut bytes = fs::read(d6.join("valid_t1_kill/expected.json")).unwrap();
    bytes.push(b' ');
    fs::write(d6.join("valid_t1_kill/expected.json"), bytes).unwrap();
    let (ok, out, _) = run_checker(&d6, &["--allow-pending-review"]);
    assert!(!ok, "1-byte edited expected.json must fail");
    assert!(out.contains("digest_mismatch"), "expected digest_mismatch: {out}");
    let _ = fs::remove_dir_all(&d6);
}
