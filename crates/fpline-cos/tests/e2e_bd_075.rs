//! Exercise the archived staging diagnostic with Python and on-disk SQLite.
//! The default population is synthetic and never a production gate oracle.
use std::path::Path;
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

const ROOT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../..");

#[test]
fn staging_probe_controls() {
    let result = Command::new("python3")
        .current_dir(ROOT)
        .args(["-I", "-B", "tests/scripts/test_bd075_cos_staging_probe.py", "--require-all"])
        .output()
        .expect("start isolated Page 700 controls");
    assert!(result.status.success(), "{}", String::from_utf8_lossy(&result.stderr));
}

#[test]
fn archived_probe_replays_three_years_and_rejects_invalid_inputs() {
    let stamp = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos();
    let dir = std::env::temp_dir().join(format!("bd075-{}-{stamp}", std::process::id()));
    std::fs::create_dir(&dir).expect("fresh staging evidence directory");
    let log = dir.join("staging.ndjson");
    let output = Command::new("bash")
        .current_dir(ROOT)
        .arg(Path::new("tests/e2e/bd075_cos_probe_rerun.sh"))
        .arg("--synthetic")
        .env("FPLINE_TESTLOG_OUT", &log)
        .output()
        .expect("run archived Page 700 probe");
    assert!(
        output.status.success(),
        "BD-075 {log:?} failed with {}: {} {}",
        output.status,
        String::from_utf8_lossy(&output.stderr),
        String::from_utf8_lossy(&output.stdout)
    );
    // The Python validator checks the full schema and fault library on the
    // saved bytes. Require that the launcher actually left those bytes.
    let events = std::fs::read_to_string(&log).expect("read retained BD-075 evidence");
    assert_eq!(events.lines().count(), 13, "expected start, eleven steps and end");
    for line in events.lines() {
        assert!(line.contains(r#""verdict":"PASS""#), "non-passing BD-075 record in {log:?}");
    }
}
