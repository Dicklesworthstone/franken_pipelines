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

const DRIVER_PIN: &str = "blake3:2eeff5067ffc63d6cfd9a5651c063fe4706639a5a8ca9ea8deb6489bc662c725";
const AGGREGATE_PIN: &str = "blake3:9e26b2d8a1a973cdab374ca6fd5e49feb9ed2cd8de59ec80bb8c0612a74f7db8";
const DEBUG_PIN: &str = "blake3:fb82e9cd22b6df48d93739b15d9098e0b691249fb77d53136d46322587398a1a";
const RELEASE_PIN: &str = "blake3:34b418f695df927f72801db711a3b67a0fe4c481d95fd7b7357012ef70f489b1";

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
        return Err(format!("ci_dsr_input_drift ({}): expected {pin}, got {observed}", path.display()));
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
    if mode == "release" { RELEASE_CONFIG } else { DEBUG_CONFIG }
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
            (DRIVER, DRIVER_PIN, "cargo test \"${cargo_flags[@]}\" --no-fail-fast", ": "),
            (DRIVER, DRIVER_PIN, "if run_check check-roster roster_gate &&", "if : &&"),
            (DRIVER, DRIVER_PIN, "check-ci --validate-receipt", "check-ci --help"),
            (AGGREGATE, AGGREGATE_PIN, "--require-live", " "),
            (DEBUG_CONFIG, DEBUG_PIN, "host: ts1", "host: mmini"),
            (RELEASE_CONFIG, RELEASE_PIN, "linux/amd64: null", "linux/amd64: lane"),
        ] {
            let raw = std::fs::read_to_string(root.join(relative)).unwrap();
            assert_eq!(blake3::prefixed_digest(raw.as_bytes()), pin);
            let changed = raw.replacen(before, after, 1);
            assert_ne!(raw, changed, "mutation did not apply to {relative}");
            let digest = blake3::prefixed_digest(changed.as_bytes());
            assert!(verify_digest(Path::new(relative), pin, digest).unwrap_err().starts_with("ci_dsr_input_drift"));
        }
    }
}
