//! BD-956. The Python controls always run. Each full profile also exercises the real binaries.
#![forbid(unsafe_code)]

#[cfg(all(unix, feature = "m0", any(feature = "projection-fsqlite", feature = "projection-segments")))]
mod bridge_support;

#[test]
fn bridge_controls() {
    let status = std::process::Command::new("python3")
        .current_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/../.."))
        .args(["-I", "-B", "tests/scripts/test_bridge_m0.py"])
        .status()
        .expect("start bridge controls");
    assert!(status.success());
}

#[cfg(all(unix, feature = "m0", any(feature = "projection-fsqlite", feature = "projection-segments")))]
#[test]
fn seven_bridge_scenarios() -> Result<(), Box<dyn std::error::Error>> {
    bridge_support::run("BD-956", "bd-956-bridge-m0.sh",
        std::path::Path::new(env!("CARGO_BIN_EXE_fplined")), &[])
}
