use fpline_coupon::testlog::{ValidationContext, hash_binary_file, validate_log_bytes};
use fpline_envelope::{JsonValue, json};
use std::{fs, path::Path, process::Command};

pub(super) fn evidence_log(dir: &Path, frames: &JsonValue) {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .parent()
        .unwrap();
    let daemon = Path::new(env!("CARGO_BIN_EXE_fplined"));
    let replies = dir.join("capture-replies.json");
    let log = dir.join("capture.ndjson");
    fs::write(&replies, json::encode(frames).unwrap()).unwrap();
    let output = Command::new("bash")
        .arg(root.join("tests/e2e/tariff_capture.sh"))
        .env("FPLINED_BIN", daemon)
        .env("FPLINE_CAPTURE_REPLAY", &replies)
        .env("FPLINE_TESTLOG_OUT", &log)
        .output()
        .unwrap();
    let raw = fs::read(&log).unwrap();
    let mut cas = fpline_object::CasStore::open(dir.join("capture-evidence")).unwrap();
    let (manifest, _) = cas.put_bytes(&raw).unwrap();
    assert_eq!(cas.get_verified(manifest.root).unwrap().1, raw);
    let mut ctx = ValidationContext::default();
    ctx.expected_bin_digests
        .insert("fplined".into(), hash_binary_file(daemon).unwrap());
    ctx.expected_inputs
        .insert("fixtures".into(), hash_binary_file(&replies).unwrap());
    let checked = validate_log_bytes(&raw, &mut ctx);
    assert!(checked.valid, "{:?}", checked.failures);
    assert!(
        output.status.success(),
        "{log:?} {}",
        String::from_utf8_lossy(&output.stderr)
    );
    eprintln!(
        "BD-124 retained testlog {} at {}",
        manifest.root,
        log.display()
    );
}
