//! BD-149. Require the complete authorized docket and restart trace.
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
fn effect_docket_preserves_predecessors_across_restart() {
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
        "effects-{}-{}",
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    fs::DirBuilder::new().mode(0o700).create(&dir).unwrap();
    let path = dir.join("effects.ndjson");
    let output = Command::new("bash")
        .arg(root.join("tests/e2e/bd149_worlds_automaton.sh"))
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
        ("fixtures", "fixtures/tariff/fix_billing_126.json"),
        ("flags", "registries/flags.toml"),
        ("windows", "fixtures/tariff/fix_core_11_12m.json"),
        ("mutation_library", "tests/e2e/bd149_worlds_automaton.py"),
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
        "empty",
        "close",
        "tracker",
        "bill.a",
        "bill.b",
        "cut",
        "role",
        "world",
        "by.key",
        "visible",
        "same.cut",
        "bad.cut",
        "dependent",
        "stale",
        "scope",
        "check.stale",
        "check",
        "no.writes",
        "proposal",
        "adopt",
        "changed",
        "unrelated",
        "withdraw",
        "conflict",
        "check.conflict",
        "filtered",
        "withdraw.once",
        "withdraw.replay",
        "original",
        "retired",
        "missing.parent",
        "wrong.parent",
        "skipped",
        "restart.no.writes",
        "successor",
        "successor.replay",
        "historic",
        "pending",
        "journal",
        "adjust",
        "adjust.fresh",
        "protect.base",
        "withdraw.adjust",
        "withdraw.base",
        "withdraw.tracker",
        "survivor",
        "unwind",
        "obligations",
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
        assert_eq!(row.get("bead").and_then(|v| v.as_str()), Some("BD-149"));
        if !matches!(step, "run.start" | "run.end") {
            assert_eq!(
                row.get("gate").and_then(|v| v.as_str()),
                Some("GATE-VERBS-01")
            );
        }
    }
}
