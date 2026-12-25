#![forbid(unsafe_code)]

//! Cargo integration test wrapper for `tests/e2e/bd-004-check-deps.sh`.
//!
//! Runs the BD-004 end-to-end script on the remote rch worker with `XTASK_BIN`
//! pointed at Cargo's freshly built `xtask` executable (`CARGO_BIN_EXE_xtask`),
//! avoiding any local compilation on macOS and strictly enforcing FMT-TESTLOG-1
//! via the shared validator. Only independently proven inactive profile steps may be skipped.

#[path = "common/mod.rs"]
mod common;

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

fn repo_root() -> &'static Path {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("xtask crate must reside directly under repository root")
}

fn locked_activation_proof(root: &Path, profiles: Option<&Path>) -> common::json::Json {
    let mut command = Command::new(env!("CARGO_BIN_EXE_xtask"));
    command.current_dir(root).arg("profile-activation");
    if let Some(path) = profiles {
        command.arg("--profiles").arg(path);
    }
    let out = command.output().expect("run the locked activation proof");
    assert!(out.status.success(), "activation proof: {}", String::from_utf8_lossy(&out.stderr));
    common::json::parse(&String::from_utf8(out.stdout).unwrap()).expect("parse activation proof")
}

#[test]
fn e2e_bd_004_check_deps() {
    let root = repo_root();
    let script = root.join("tests/e2e/bd-004-check-deps.sh");
    assert!(
        script.is_file(),
        "expected BD-004 e2e script at {}",
        script.display()
    );

    let log_out = common::external_temp_dir(repo_root())
        .join(format!("fpline-e2e-bd-004-{}.ndjson", std::process::id()));

    let status = Command::new("bash")
        .arg(&script)
        .current_dir(root)
        .env("XTASK_BIN", env!("CARGO_BIN_EXE_xtask"))
        .env("FPLINE_TESTLOG_OUT", &log_out)
        .stdout(Stdio::inherit())
        .stderr(Stdio::inherit())
        .status()
        .expect("failed to execute tests/e2e/bd-004-check-deps.sh");

    assert!(
        status.success(),
        "tests/e2e/bd-004-check-deps.sh exited with {status} (log: {})\nNon-PASS steps:\n{}",
        log_out.display(),
        common::format_non_pass_steps(&log_out)
    );

    let proof = locked_activation_proof(root, None);
    let mut inactive_steps = BTreeMap::new();
    let mut step_names = BTreeSet::new();
    for (index, profile) in proof.get("profiles").and_then(common::json::Json::as_array).unwrap().iter().enumerate() {
        let name = profile.get("profile_id").and_then(common::json::Json::as_str).unwrap();
        let label: String = name.chars().map(|ch| {
            if ch.is_ascii_alphanumeric() { ch.to_ascii_lowercase() } else { '_' }
        }).collect();
        let mut step = format!("profile.live.{label}");
        if !step_names.insert(step.clone()) {
            step.push_str(&format!("_{index}"));
            assert!(step_names.insert(step.clone()), "duplicate profile testlog step");
        }
        match profile.get("verdict").and_then(common::json::Json::as_str) {
            Some("NOT-ACTIVE") => {
                let reason = profile.get("reason").and_then(common::json::Json::as_str).unwrap();
                let digest = profile.get("activation_digest").and_then(common::json::Json::as_str).unwrap();
                inactive_steps.insert(step, (reason, digest));
            }
            Some("ACTIVE") => {}
            verdict => panic!("invalid locked activation verdict {verdict:?}"),
        }
    }
    let mut verified = BTreeSet::new();
    let (pass_count, total_lines) = common::validate_testlog_allowing_not_run(&log_out, |row| {
        let Some(step) = row.get("step").and_then(common::json::Json::as_str) else { return false };
        let Some((reason, digest)) = inactive_steps.get(step) else { return false };
        row.get("reason").and_then(common::json::Json::as_str) == Some(reason)
            && row.get("inputs").and_then(|inputs| inputs.get("profile_activation"))
                .and_then(common::json::Json::as_str) == Some(digest)
            && row.get("decision").and_then(common::json::Json::as_str) == Some("none")
            && row.get("observed") == Some(&common::json::Json::Null)
            && row.get("exec").and_then(|exec| exec.get("exit"))
                .and_then(common::json::Json::as_i64) == Some(0)
            && verified.insert(step.to_owned())
    }).unwrap_or_else(|error| panic!("FMT-TESTLOG-1 verification failed: {error}"));
    assert_eq!(verified.len(), inactive_steps.len(), "missing NOT-ACTIVE testlog records");
    assert!(
        total_lines >= 35 && pass_count >= 33,
        "expected >= 33 passing steps (>= 35 NDJSON lines), got pass={pass_count}, lines={total_lines}"
    );

    let log_text = fs::read_to_string(&log_out)
        .expect("BD-004 e2e script must write a readable FMT-TESTLOG-1 NDJSON log");
    for required_step in [
        "\"step\":\"workspace.live_check_deps\"",
        "\"step\":\"workspace.live_cargo_deny\"",
        "\"step\":\"profile.live.m0\"",
        "\"step\":\"profile.live.m0_kill_fsql\"",
        "\"step\":\"fixture.m0.check_deps\"",
        "\"step\":\"fixture.m0.cargo_deny\"",
        "\"step\":\"fixture.m0_kill_fsql.check_deps\"",
        "\"step\":\"fixture.m0_kill_fsql.cargo_deny\"",
        "\"step\":\"fault.second_asupersync_501\"",
        "\"code\":\"FPLINE-REF-501\"",
        "\"step\":\"fault.floating_branch.cargo_deny\"",
        "\"step\":\"fault.floating_tag.cargo_deny\"",
        "\"step\":\"fault.floating_bare.cargo_deny\"",
        "\"step\":\"fault.unknown_registry.check_deps\"",
        "\"step\":\"fault.unknown_registry.cargo_deny\"",
        "\"step\":\"fault.rogue_rider.check_deps\"",
        "\"step\":\"fault.rogue_rider.cargo_deny\"",
        "\"step\":\"fault.vulnerable_ring.cargo_deny\"",
        "\"step\":\"fault.cargo_deny_wrong_arg_order\"",
        "\"step\":\"fault.cargo_deny_log_error\"",
        "\"step\":\"fault.cargo_deny_advisory_db_error\"",
        "\"step\":\"fault.all_features_receipt\"",
        "\"step\":\"fixtures.verify_suite\"",
    ] {
        assert!(
            log_text.contains(required_step),
            "BD-004 e2e log missing required record marker: {required_step}"
        );
    }
}

#[test]
fn live_profiles_check_actual_binary_closures_and_block_missing_features() {
    let unique = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos();
    let root = common::external_temp_dir(repo_root())
        .join(format!("fpline-bd004-live-{}-{unique}", std::process::id()));
    fs::create_dir_all(&root).unwrap();
    fs::copy(repo_root().join("rust-toolchain.toml"), root.join("rust-toolchain.toml")).unwrap();
    fs::write(root.join("Cargo.toml"), r#"
[workspace]
resolver = "3"
members = ["app", "builder", "guarded", "noise", "shared", "tokio"]
"#).unwrap();
    for (name, extra) in [
        ("app", r#"
[features]
net = ["shared/net"]
[dependencies]
shared = { path = "../shared", default-features = false }
[dev-dependencies]
tokio = { path = "../tokio" }
"#),
        ("builder", "[build-dependencies]\ntokio = { path = \"../tokio\" }\n"),
        ("guarded", r#"
[features]
default = ["release_gate"]
release = ["release_gate"]
release_gate = []
[[bin]]
name = "guarded"
path = "src/main.rs"
required-features = ["release_gate"]
"#),
        ("shared", r#"
[features]
net = ["dep:tokio"]
[dependencies]
tokio = { path = "../tokio", optional = true }
"#),
        ("noise", "[dependencies]\nshared = { path = \"../shared\", features = [\"net\"] }\n"),
        ("tokio", ""),
    ] {
        let dir = root.join(name);
        fs::create_dir_all(dir.join("src")).unwrap();
        let target = if matches!(name, "app" | "builder" | "guarded") { "main.rs" } else { "lib.rs" };
        fs::write(dir.join("src").join(target), if target == "main.rs" { "fn main() {}\n" } else { "" }).unwrap();
        fs::write(dir.join("Cargo.toml"), format!("[package]\nname = \"{name}\"\nversion = \"0.0.1\"\nedition = \"2024\"\nlicense = \"MIT\"\npublish = false\n{extra}")).unwrap();
    }
    fs::write(root.join("builder/build.rs"), "fn main() {}\n").unwrap();
    let lock = Command::new("cargo").args(["generate-lockfile", "--offline"]).current_dir(&root).output().unwrap();
    assert!(lock.status.success(), "{}", String::from_utf8_lossy(&lock.stderr));

    let target = if cfg!(target_os = "macos") { "aarch64-apple-darwin" } else { "x86_64-unknown-linux-gnu" };
    let mut profiles = String::from("schema = 1\n");
    for (id, package, features) in [
        ("clean", "app", "[]"),
        ("banned", "app", "[\"net\"]"),
        ("build", "builder", "[]"),
        ("missing", "app", "[\"not_present\"]"),
        ("required_disabled", "guarded", "[]"),
        ("required_enabled", "guarded", "[\"release\"]"),
        ("unresolvable", "app", "[]"),
    ] {
        let target = if id == "unresolvable" { "x86_64-unknown-fpline-test" } else { target };
        profiles.push_str(&format!(r#"
[[profile]]
id = "{id}"
binaries = ["{package}"]
target_triple = "{target}"
milestone = "M0"
fallbacks = []
edge_classes_allowed = ["normal", "build"]
[profile.features]
{package} = {features}
[profile.process]
{package} = {{ os_user = "test", package = "{package}", uses_runtime = false }}
"#));
    }
    fs::write(root.join("profiles.toml"), profiles).unwrap();
    let invoke_with_path = |id, code, path: Option<&std::ffi::OsStr>| {
        let mut command = Command::new(env!("CARGO_BIN_EXE_xtask"));
        command
            .current_dir(&root)
            .args(["check-deps", "--profiles", "profiles.toml", "--profile", id, "--deny"])
            .arg(repo_root().join("deny.toml"))
            .arg("--json");
        if let Some(path) = path {
            command.env("PATH", path);
        }
        let out = command.output().unwrap();
        let stdout = String::from_utf8(out.stdout).unwrap();
        assert_eq!(out.status.code(), Some(code), "{id}: {stdout}\n{}", String::from_utf8_lossy(&out.stderr));
        stdout
    };
    let invoke = |id, code| invoke_with_path(id, code, None);

    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;

        let tools = root.join("old-deny");
        fs::create_dir(&tools).unwrap();
        let fake = tools.join("cargo-deny");
        fs::write(&fake, r#"#!/bin/sh
if [ "$#" -eq 1 ] && [ "$1" = --version ]; then
    printf '%s\n' 'cargo-deny 0.19.0'
    exit 0
fi
: > "$0.used"
exit 99
"#).unwrap();
        fs::set_permissions(&fake, fs::Permissions::from_mode(0o755)).unwrap();
        let original_path = std::env::var_os("PATH").unwrap();
        let path = std::env::join_paths(std::iter::once(tools.clone()).chain(std::env::split_paths(&original_path))).unwrap();
        let refused = invoke_with_path("clean", 3, Some(&path));
        assert!(
            refused.matches("\"verdict\":\"NOT-RUN\"").count() == 2
                && refused.contains("\"code\":\"tool_version_mismatch\"")
                && refused.contains("\"expected\":\"0.20.2\"")
                && refused.contains("\"observed\":\"0.19.0\"")
                && refused.contains("\"tool\":\"cargo-deny\"")
                && refused.contains("\"evidence\":null"),
            "{refused}"
        );
        assert!(!tools.join("cargo-deny.used").exists(), "old cargo-deny ran beyond --version");
    }

    let clean = invoke("clean", 0);
    assert!(clean.contains("\"cargo_deny\":{") && !clean.contains("\"name\":\"tokio\""), "{clean}");
    for id in ["banned", "build"] {
        let report = invoke(id, 1);
        assert!(report.contains("\"code\":\"l4_banned_crate\"") && report.contains("error[banned]"), "{report}");
    }
    let missing = invoke("missing", 0);
    assert!(missing.matches("\"verdict\":\"NOT-ACTIVE\"").count() == 2 && missing.contains("missing feature `app/not_present`"), "{missing}");
    assert!(missing.contains("\"evidence\":null") && !missing.contains("\"cargo_deny\":"), "{missing}");

    let proof = locked_activation_proof(&root, Some(Path::new("profiles.toml")));
    let manifest_digest = proof.get("manifest_digest").unwrap().clone();
    let rows = proof.get("profiles").and_then(common::json::Json::as_array).unwrap();
    let proof_missing = rows.iter().find(|row| {
        row.get("profile_id").and_then(common::json::Json::as_str) == Some("missing")
    }).unwrap().clone();
    let proof = common::json::Json::Object(BTreeMap::from([
        ("manifest_digest".into(), manifest_digest),
        ("profiles".into(), common::json::Json::Array(vec![proof_missing])),
    ]));
    let report_path = root.join("live-missing.json");
    let proof_path = root.join("locked-proof.json");
    fs::write(&report_path, &missing).unwrap();
    fs::write(&proof_path, proof.to_canonical_json()).unwrap();
    let verified = Command::new("python3")
        .arg(repo_root().join("tests/e2e/bd-004-check-deps.py"))
        .arg("--test-live-activation").arg(&report_path).arg(&proof_path)
        .output().unwrap();
    assert!(verified.status.success(), "lying NOT-ACTIVE control: {}", String::from_utf8_lossy(&verified.stderr));

    let disabled = invoke("required_disabled", 1);
    assert!(
        disabled.contains("\"profile_id\":\"required_disabled\"")
            && disabled.matches("\"verdict\":\"FAIL\"").count() == 2
            && disabled.contains("\"reason_code\":\"required_features_unmet\"")
            && disabled.contains("binary `guarded` in package `guarded` has unmet required features (requires `release_gate`)")
            && disabled.contains("\"evidence\":null")
            && !disabled.contains("\"cargo_deny\":"),
        "{disabled}"
    );
    let enabled = invoke("required_enabled", 0);
    assert!(
        enabled.contains("\"profile_id\":\"required_enabled\"")
            && enabled.contains("\"cargo_deny\":{")
            && enabled.contains("\"unit_graph_digest\":\"blake3:"),
        "{enabled}"
    );
    let unresolvable = invoke("unresolvable", 1);
    assert!(
        unresolvable.matches("\"verdict\":\"FAIL\"").count() == 2
            && unresolvable.contains("\"activation\":null")
            && unresolvable.contains("x86_64-unknown-fpline-test")
            && unresolvable.contains("\"evidence\":null"),
        "{unresolvable}"
    );
}

#[test]
fn bd004_records_signaled_xtask_as_a_signal() {
    let output = Command::new("python3")
        .arg(repo_root().join("tests/e2e/bd-004-check-deps.py"))
        .arg("--test-xtask-exec")
        .output()
        .expect("run BD-004 execution record test");
    assert!(output.status.success(), "BD-004 execution record test failed: {}", String::from_utf8_lossy(&output.stderr));
}

#[test]
fn wrapper_rejects_not_run_log() {
    let tmp = common::external_temp_dir(repo_root()).join(format!(
        "fpline-e2e-bd-004-not-run-neg-{}.ndjson",
        std::process::id()
    ));
    let fake_not_run = concat!(
        "{\"schema\":\"fpline.testlog/1\",\"seq\":0,\"step\":\"run.start\",\"verdict\":\"PASS\"}\n",
        "{\"schema\":\"fpline.testlog/1\",\"seq\":1,\"step\":\"workspace.live_cargo_deny\",\"verdict\":\"NOT-RUN\",\"decision\":\"none\",\"reason\":\"tool_unavailable:cargo-deny\"}\n",
        "{\"schema\":\"fpline.testlog/1\",\"seq\":2,\"step\":\"run.end\",\"verdict\":\"NOT-RUN\",\"observed\":{\"fail\":\"0\",\"n\":\"1\",\"not_run\":\"1\",\"pass\":\"0\",\"t\":\"counts\"}}\n",
    );
    fs::write(&tmp, fake_not_run).expect("write synthetic NOT-RUN log");
    let err = common::validate_testlog_pass(&tmp)
        .expect_err("assert_testlog_pass / validate_testlog_pass MUST reject NOT-RUN logs");
    assert!(
        err.contains("NOT-RUN"),
        "rejection diagnostic must mention NOT-RUN, got: {err}"
    );
}

#[cfg(unix)]
fn find_in_path(tool: &str) -> Option<PathBuf> {
    let path_var = std::env::var_os("PATH")?;
    for dir in std::env::split_paths(&path_var) {
        let candidate = dir.join(tool);
        if candidate.is_file() {
            return Some(candidate);
        }
    }
    None
}

#[cfg(unix)]
#[test]
fn missing_cargo_deny_fails_honestly_without_not_run() {
    use std::os::unix::fs::symlink;

    let root = repo_root();
    let script = root.join("tests/e2e/bd-004-check-deps.sh");
    let unique = format!(
        "fpline-e2e-bd-004-no-cd-{}",
        std::process::id()
    );
    let fake_bin = common::external_temp_dir(repo_root()).join(format!("{unique}-bin"));
    let _ = fs::create_dir_all(&fake_bin);

    // Populate fake_bin with required POSIX/Python/Cargo utilities ONLY — intentionally omitting `cargo-deny`.
    for tool in [
        "bash", "sh", "env", "python3", "date", "mkdir", "dirname", "git", "cargo", "rustc", "b3sum",
    ] {
        let dst = fake_bin.join(tool);
        if !dst.exists()
            && let Some(src) = find_in_path(tool)
        {
            let _ = symlink(&src, &dst);
        }
    }
    assert!(
        !fake_bin.join("cargo-deny").exists(),
        "fake_bin must not contain cargo-deny"
    );

    let log_out = common::external_temp_dir(repo_root()).join(format!("{unique}.ndjson"));
    let output = Command::new(fake_bin.join("bash"))
        .arg(&script)
        .current_dir(root)
        .env("PATH", &fake_bin)
        .env("XTASK_BIN", env!("CARGO_BIN_EXE_xtask"))
        .env("FPLINE_TESTLOG_OUT", &log_out)
        .env_remove("BD004_REQUIRE_CARGO_DENY")
        .output()
        .expect("failed to execute bd-004-check-deps.sh without cargo-deny");

    assert!(
        !output.status.success(),
        "bd-004-check-deps.sh MUST exit non-zero when cargo-deny is absent (stdout={}, stderr={})",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );

    let log_text = fs::read_to_string(&log_out)
        .expect("bd-004-check-deps.sh must still emit FMT-TESTLOG-1 log when cargo-deny is absent");
    assert!(
        log_text.lines().any(|line| line.contains("\"step\":\"workspace.live_cargo_deny\"")
            && line.contains("\"verdict\":\"FAIL\"") && line.contains("\"reason\":\"cargo-deny not found\"")),
        "absent cargo-deny steps must fail with reason 'cargo-deny not found'"
    );
    assert!(
        log_text.lines().filter(|line| line.contains("\"verdict\":\"NOT-RUN\"")).all(|line|
            line.contains("\"step\":\"profile.live.") && line.contains("\"reason\":\"NOT-ACTIVE ")
                && line.contains("\"profile_activation\":\"blake3:")),
        "only unavailable profile inputs may record NOT-RUN"
    );
    assert!(
        common::validate_testlog_pass(&log_out).is_err(),
        "validate_testlog_pass must reject the failed absent-cargo-deny log"
    );
}
