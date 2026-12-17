//! BD-126. Exercise preparation and replay. This test cannot authorize issuance.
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
fn billing_preparations_survive_restart() {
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
        "billing-{}-{}",
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    fs::DirBuilder::new().mode(0o700).create(&dir).unwrap();
    let path = dir.join("billing.ndjson");
    let output = Command::new("bash")
        .arg(root.join("tests/e2e/bd126_billing_trueup_refund.sh"))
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
        ("windows", "fixtures/tariff/fix_core_11_12m.json"),
        (
            "mutation_library",
            "tests/e2e/bd126_billing_trueup_refund.py",
        ),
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
        "close",
        "tracker.wrong.basis",
        "refund.month.end",
        "tracker.basis.no.writes",
        "unprepared",
        "role",
        "world",
        "overcharge",
        "late",
        "tracker.check",
        "tracker.no.writes",
        "tracker",
        "tracker.replay",
        "tracker.cap",
        "tracker.bill",
        "missing",
        "swapped",
        "shipper",
        "billing.role",
        "bill.check",
        "bill.no.writes",
        "bill.a",
        "bill.b",
        "refund",
        "conflict",
        "pending",
        "adopt.1",
        "adopt.2",
        "out.of.order",
        "other.bill",
        "adjust.1",
        "first.receipts",
        "adjust.2",
        "net",
        "replay",
        "fresh.key",
        "original.a",
        "original.b",
        "receipts",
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
        assert_eq!(row.get("bead").and_then(|v| v.as_str()), Some("BD-126"));
        if !matches!(step, "run.start" | "run.end") {
            assert_eq!(
                row.get("gate").and_then(|v| v.as_str()),
                Some(match step {
                    "refund" => "GATE-CORE-07",
                    "role" | "world" | "overcharge" | "late" => "KA-TRF-02",
                    s if s.starts_with("tracker") => "KA-TRF-02",
                    _ => "KA-TRF-01",
                })
            );
        }
    }
}
