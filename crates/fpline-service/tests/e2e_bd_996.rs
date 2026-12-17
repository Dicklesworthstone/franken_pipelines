//! Validate the actual exposure CLI against a daemon and a calendar of
//! scenario inputs. No credit for billing, qualification or live data.
#![cfg(all(unix, feature = "m0"))]
#![forbid(unsafe_code)]

use fpline_coupon::testlog::{ValidationContext, hash_binary_file, validate_log_bytes};
use fpline_envelope::{JsonValue as J, json};
use std::{
    fs,
    os::unix::fs::DirBuilderExt,
    path::{Path, PathBuf},
    process::Command,
    time::{SystemTime, UNIX_EPOCH},
};

#[test]
fn portfolio_justifies_each_cash_bound_and_never_appends() {
    exercise_portfolio(false);
}

#[test]
fn refund_accrual_justifies_first_shortfall_and_never_appends() {
    exercise_portfolio(true);
}

fn exercise_portfolio(accrual: bool) {
    let bead = if accrual { "BD-1001" } else { "BD-996" };
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .parent()
        .unwrap();
    let daemon = Path::new(env!("CARGO_BIN_EXE_fplined"));
    let cli = std::env::var_os("FPLINE_BIN")
        .map(PathBuf::from)
        .unwrap_or_else(|| daemon.with_file_name("fpline"));
    assert!(cli.is_file(), "supply the same candidate's FPLINE_BIN");
    let dir = std::env::temp_dir().join(format!(
        "fpl-{bead}-{}-{}",
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    fs::DirBuilder::new().mode(0o700).create(&dir).unwrap();
    let log = dir.join("portfolio.ndjson");
    let mut ctx = ValidationContext::default();
    let bins = [("fpline", cli.as_path()), ("fplined", daemon)];
    for (k, path) in bins {
        ctx.expected_bin_digests
            .insert(k.into(), hash_binary_file(path).unwrap());
    }
    for (key, path) in [
        ("fixtures", "fixtures/tariff/reghazard/calendar_bd127.json"),
        ("client", "tests/e2e/keys_m0_matrix.py"),
        ("registry", "crates/fpline-cli/catalog/verbs.toml"),
        (
            "schema",
            "crates/fpline-cli/catalog/legal-exposure.schema.json",
        ),
        ("stack_lock", "franken-stack.lock"),
        ("driver", "tests/e2e/bd_996.py"),
        ("carrier", "crates/fpline-service/tests/e2e_bd_996.rs"),
    ] {
        ctx.expected_inputs
            .insert(key.into(), hash_binary_file(&root.join(path)).unwrap());
    }
    if accrual {
        for (key, path) in [
            ("schedule", "fixtures/tariff/reghazard/accrual_bd1001.json"),
            ("oracle", "tests/e2e/bd_1001.py"),
        ] {
            ctx.expected_inputs
                .insert(key.into(), hash_binary_file(&root.join(path)).unwrap());
        }
    }
    let output = Command::new("bash")
        .arg(root.join(if accrual {
            "tests/e2e/bd-1001.sh"
        } else {
            "tests/e2e/bd-996.sh"
        }))
        .env("FPLINE_BIN", &cli)
        .env("FPLINED_BIN", daemon)
        .env("FPLINE_DIGEST", &ctx.expected_bin_digests["fpline"])
        .env("FPLINED_DIGEST", &ctx.expected_bin_digests["fplined"])
        .env("FPLINE_TESTLOG_OUT", &log)
        .output()
        .unwrap();
    for (k, path) in bins {
        assert_eq!(ctx.expected_bin_digests[k], hash_binary_file(path).unwrap());
    }
    let raw = fs::read(&log).unwrap();
    let mut cas = fpline_object::CasStore::open(dir.join("evidence")).unwrap();
    let (manifest, _) = cas.put_bytes(&raw).unwrap();
    let restored = cas.get_verified(manifest.root).unwrap().1;
    assert_eq!(restored, raw);
    let report = validate_log_bytes(&restored, &mut ctx);
    assert!(report.valid, "{:?}", report.failures);
    assert!(
        output.status.success(),
        "{log:?} {} {}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    let result = json::parse(&output.stdout).unwrap();
    assert_eq!(
        result.get("log_digest").and_then(J::as_str),
        Some(report.log_digest.as_str())
    );
    assert!(report.trace_digest.is_some());
    assert_eq!(
        result.get("trace_digest").and_then(J::as_str),
        report.trace_digest.as_deref()
    );
    let mut expected = vec![
        "run.start",
        "missing_calendar",
        "principal",
        "reconcile_0",
        "reconcile_1",
        "example",
        "carrier",
        "prospective",
        "reserve_zero",
        "reserve_high",
        "reverse",
        "partial",
        "precision",
        "unknown_cid",
        "stale",
        "duplicate",
        "alias",
        "currency",
        "snapshot",
        "orphan",
    ];
    if accrual {
        expected.extend([
            "with_interest",
            "inline",
            "no_reserve",
            "exact_cash",
            "both_cross",
            "one_carrier",
            "missing_rate",
            "bad_pin",
            "scope",
            "missing_claim",
            "bad_volume",
            "double_count",
            "withheld",
            "unknown_state",
            "wrong_selector",
            "principal_again",
        ]);
    }
    expected.extend(["unchanged", "run.end"]);
    let count = if accrual { 36 } else { 20 };
    assert_eq!(report.counts, (count, count, 0, 0));
    let rows = fpline_formats::testlog::decode(&restored).unwrap();
    assert_eq!(rows.len(), expected.len());
    for (row, step) in rows.iter().zip(expected) {
        for (key, value) in [("step", step), ("bead", bead), ("verdict", "PASS")] {
            assert_eq!(row.get(key).and_then(|v| v.as_str()), Some(value));
        }
    }
}
