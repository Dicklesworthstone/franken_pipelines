//! BD-112 produces frozen correction evidence. Only the integrated close owns BD-143.
#![cfg(all(unix, feature = "m1"))]
use fpline_coupon::testlog::{ValidationContext, hash_binary_file, validate_log_bytes};
use std::{
    fs,
    os::unix::fs::DirBuilderExt,
    path::{Path, PathBuf},
    process::Command,
    time::{SystemTime, UNIX_EPOCH},
};

#[test]
fn correction_window_fixture_producer() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .parent()
        .unwrap();
    let daemon = Path::new(env!("CARGO_BIN_EXE_fplined"));
    let cli = std::env::var_os("FPLINE_BIN")
        .map(PathBuf::from)
        .unwrap_or_else(|| daemon.with_file_name("fpline"));
    assert!(cli.is_file(), "supply same-candidate FPLINE_BIN");
    let dir = std::env::temp_dir().join(format!(
        "ppa-{}-{}",
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    fs::DirBuilder::new().mode(0o700).create(&dir).unwrap();
    let path = dir.join("corrections.ndjson");
    let output = Command::new("bash")
        .arg(root.join("tests/e2e/bd112_correction_windows.sh"))
        .env("FPLINE_BIN", &cli)
        .env("FPLINED_BIN", daemon)
        .env("FPLINE_TESTLOG_OUT", &path)
        .output()
        .unwrap();
    let raw = fs::read(&path).unwrap();
    let mut cas = fpline_object::CasStore::open(dir.join("cas")).unwrap();
    let (manifest, _) = cas.put_bytes(&raw).unwrap();
    assert_eq!(cas.get_verified(manifest.root).unwrap().1, raw);
    let mut ctx = ValidationContext::default();
    for (name, file) in [("fplined", daemon), ("fpline", cli.as_path())] {
        ctx.expected_bin_digests
            .insert(name.into(), hash_binary_file(file).unwrap());
    }
    for (name, file) in [
        ("fixtures", "fixtures/tariff/fix_core_11_12m.json"),
        ("mutation_library", "tests/e2e/bd112_correction_windows.py"),
    ] {
        ctx.expected_inputs
            .insert(name.into(), hash_binary_file(&root.join(file)).unwrap());
    }
    let checked = validate_log_bytes(&raw, &mut ctx);
    assert!(checked.valid, "{:?}", checked.failures);
    assert!(
        output.status.success(),
        "{path:?} {:?} {}",
        output.status.code(),
        String::from_utf8_lossy(&output.stderr)
    );
    let rows = fpline_formats::testlog::decode(&raw).unwrap();
    let expected = [
        "run.start",
        "candidate",
        "fixture.month.01",
        "fixture.month.02",
        "fixture.month.03",
        "fixture.month.04",
        "fixture.month.05",
        "fixture.month.06",
        "fixture.month.07",
        "fixture.month.08",
        "fixture.month.09",
        "fixture.month.10",
        "fixture.month.11",
        "fixture.month.12",
        "incomplete.month",
        "override.deadline",
        "unearned.final",
        "monthly.close",
        "original",
        "physical.pin",
        "reserved",
        "wrong.role",
        "check",
        "read.only",
        "competing",
        "prepare.first",
        "pending",
        "adopt.first",
        "stale.adopt",
        "stale.prepare",
        "conflict",
        "duplicate",
        "prepare.second",
        "adopt.second",
        "same.key",
        "same.key.receipts",
        "fresh.key",
        "fresh.key.receipts",
        "latest",
        "retained",
        "historical",
        "late",
        "late.repeat",
        "dispute",
        "expired",
        "assumed",
        "missing",
        "ambiguous",
        "dependent.expired",
        "settlement.blocked",
        "monthly.close.01",
        "monthly.close.02",
        // March is the retained multi-vintage case above.
        "monthly.close.04",
        "monthly.close.05",
        "monthly.close.06",
        "monthly.close.07",
        "monthly.close.08",
        "monthly.close.09",
        "monthly.close.10",
        "monthly.close.11",
        "monthly.close.12",
        "run.end",
    ];
    assert_eq!(rows.len(), expected.len());
    for (row, step) in rows.iter().zip(expected) {
        assert_eq!(row.get("step").and_then(|v| v.as_str()), Some(step));
        assert_eq!(
            row.get("verdict").and_then(|v| v.as_str()),
            Some("PASS"),
            "{step}"
        );
        assert_eq!(row.get("bead").and_then(|v| v.as_str()), Some("BD-112"));
        if !matches!(step, "run.start" | "run.end") {
            assert_eq!(
                row.get("gate").and_then(|v| v.as_str()),
                Some("GATE-CORE-11")
            );
        }
    }
}
