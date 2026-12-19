//! Independent content pins for the reviewed native lane entry points.
//!
//! A command-looking string in a comment, dead branch, or echo is not enough.
//! Verification admits the complete reviewed executable and dsr configuration.
//! Changes to either must update the corresponding pin after review.

use std::path::Path;

use super::read_ci_digest;

pub(super) const DRIVER: &str = "tests/ci/bd-008-lane.sh";
pub(super) const AGGREGATE: &str = "tests/ci/bd-008-aggregate.sh";
pub(super) const DEBUG_CONFIG: &str = "docs/delivery/bd-008-dsr-debug.yaml";
pub(super) const RELEASE_CONFIG: &str = "docs/delivery/bd-008-dsr-release.yaml";

pub(super) fn native_runner(target: &str) -> Option<(&'static str, &'static str)> {
    match target {
        "x86_64-unknown-linux-gnu" => Some(("linux/amd64", "trj")),
        "aarch64-apple-darwin" => Some(("darwin/arm64", "mmini")),
        _ => None,
    }
}

const DRIVER_PIN: &str = "blake3:61a17868e753ba5a7552612c4508a1e940ae28cc9004d125961a95a3f5dbec5e";
const AGGREGATE_PIN: &str =
    "blake3:5d3efbf7b489e533e80aa87914ffef507c805dd4706b1fcee2575710848a1264";
const DEBUG_PIN: &str = "blake3:23d687ce0a0c1dc334d0da576dcfe6f4551cf72009e017f50acc387a7a0414f9";
const RELEASE_PIN: &str = "blake3:57e168f532c58df63e0be25a43f637d14ebff04237146784d24fd3876cf766b0";

pub(super) const REQUIRED_STEPS: &[&str] = &[
    "cargo-deny-pin",
    "foundation-contract-tests",
    "check-security",
    "workspace-clippy",
    "fuzz-compile",
    "core-determinism-tests",
    "formats-tests",
    "xtask-tests",
];

fn verify_file(path: &Path, pin: &str) -> Result<String, String> {
    let observed = read_ci_digest(path, "ci_dsr_input_read")?;
    verify_digest(path, pin, observed)
}

fn verify_digest(path: &Path, pin: &str, observed: String) -> Result<String, String> {
    if observed != pin {
        return Err(format!(
            "ci_dsr_input_drift ({}): expected {pin}, got {observed}",
            path.display()
        ));
    }
    Ok(observed)
}

pub(super) fn verify_inputs(root: &Path, driver: &Path, aggregate: &Path) -> Vec<String> {
    [
        (root.join(driver), DRIVER_PIN),
        (root.join(aggregate), AGGREGATE_PIN),
        (root.join(DEBUG_CONFIG), DEBUG_PIN),
        (root.join(RELEASE_CONFIG), RELEASE_PIN),
    ]
    .into_iter()
    .filter_map(|(path, pin)| verify_file(&path, pin).err())
    .collect()
}

pub(super) fn verify_config(path: &Path, mode: &str) -> Result<String, String> {
    let pin = match mode {
        "debug" => DEBUG_PIN,
        "release" => RELEASE_PIN,
        _ => return Err(format!("ci_dsr_config_mode: unknown mode `{mode}`")),
    };
    verify_file(path, pin)
}

pub(super) fn config_path(mode: &str) -> &'static str {
    if mode == "release" {
        RELEASE_CONFIG
    } else {
        DEBUG_CONFIG
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hash::blake3;

    #[test]
    fn reviewed_driver_and_configs_reject_gate_and_dispatch_mutations() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
        assert!(verify_inputs(root, Path::new(DRIVER), Path::new(AGGREGATE)).is_empty());
        for (relative, pin, before, after) in [
            (
                DRIVER,
                DRIVER_PIN,
                "cargo test \"${cargo_flags[@]}\" --no-fail-fast",
                ": ",
            ),
            (
                DRIVER,
                DRIVER_PIN,
                "if run_check check-roster roster_gate &&",
                "if : &&",
            ),
            (
                DRIVER,
                DRIVER_PIN,
                "--bin fplined --features m0,projection-fsqlite",
                "--lib",
            ),
            (DRIVER, DRIVER_PIN, "FPLINED_BIN_BLAKE3=", "UNBOUND="),
            (
                DRIVER,
                DRIVER_PIN,
                "FPLINE_BD012_DSR_CANDIDATE=",
                "UNBOUND=",
            ),
            (DRIVER, DRIVER_PIN, "FPLINE_KA_SUB_12_OUTPUT=", "UNBOUND="),
            (DRIVER, DRIVER_PIN, "$lane-checks.kv", "checks.kv"),
            (
                DRIVER,
                DRIVER_PIN,
                "$evidence/ka-sub-12.txt",
                "$receipts/ka-sub-12.txt",
            ),
            (
                DRIVER,
                DRIVER_PIN,
                "check-ci --validate-receipt",
                "check-ci --help",
            ),
            (AGGREGATE, AGGREGATE_PIN, "--require-live", " "),
            (DEBUG_CONFIG, DEBUG_PIN, "host: trj", "host: ts1"),
            (
                RELEASE_CONFIG,
                RELEASE_PIN,
                "linux/amd64: null",
                "linux/amd64: lane",
            ),
        ] {
            let raw = std::fs::read_to_string(root.join(relative)).unwrap();
            assert_eq!(blake3::prefixed_digest(raw.as_bytes()), pin);
            let changed = raw.replacen(before, after, 1);
            assert_ne!(raw, changed, "mutation did not apply to {relative}");
            let digest = blake3::prefixed_digest(changed.as_bytes());
            assert!(
                verify_digest(Path::new(relative), pin, digest)
                    .unwrap_err()
                    .starts_with("ci_dsr_input_drift")
            );
        }
    }
}
