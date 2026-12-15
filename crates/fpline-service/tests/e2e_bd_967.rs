//! BD-967. Prove all three processes reached the same durable history.
#![forbid(unsafe_code)]

#[cfg(all(
    unix,
    feature = "m0",
    any(feature = "projection-fsqlite", feature = "projection-segments")
))]
mod bridge_support;

#[test]
fn bridge_evidence_controls() {
    let status = std::process::Command::new("python3")
        .current_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/../.."))
        .args(["-I", "-B", "tests/scripts/test_bd967_bridge.py"])
        .status()
        .expect("start process and recovery controls");
    assert!(status.success());
}

#[cfg(all(
    unix,
    feature = "m0",
    any(feature = "projection-fsqlite", feature = "projection-segments")
))]
#[test]
fn one_durable_history() -> Result<(), Box<dyn std::error::Error>> {
    bridge_support::run(
        "BD-967",
        "bd-967.sh",
        std::path::Path::new(env!("CARGO_BIN_EXE_fplined")),
        &[
            "candidate.pins",
            "initial.raw_match",
            "warm.raw_match",
            "missing.raw_match",
            "corrupt.raw_match",
            "lost.write",
            "reopen.retry",
            "reopen.once",
            "reopen.raw_match",
            "authority.refusal",
        ],
    )
}
