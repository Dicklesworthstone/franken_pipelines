#![forbid(unsafe_code)]

mod common;

use std::fs;
use std::path::Path;
use std::process::{Command, Stdio};

#[test]
fn e2e_bd_001_workspace_roster_script() {
    let manifest_dir = Path::new(env!("CARGO_MANIFEST_DIR"));
    let repo_root = manifest_dir
        .parent()
        .expect("xtask crate must reside under repository root");
    let script = repo_root.join("tests/e2e/bd-001-workspace-roster.sh");
    assert!(
        script.is_file(),
        "expected BD-001 e2e script at {}",
        script.display()
    );

    let log_out = std::env::temp_dir().join(format!(
        "fpline-e2e-bd001-{}.ndjson",
        std::process::id()
    ));

    let status = Command::new("bash")
        .arg(&script)
        .current_dir(repo_root)
        .env("XTASK_BIN", env!("CARGO_BIN_EXE_xtask"))
        .env("FPLINE_TESTLOG_OUT", &log_out)
        .stdout(Stdio::inherit())
        .stderr(Stdio::inherit())
        .status()
        .expect("failed to execute tests/e2e/bd-001-workspace-roster.sh");

    if !status.success() {
        let failing = common::format_non_pass_steps(&log_out);
        let _ = fs::remove_file(&log_out);
        panic!(
            "tests/e2e/bd-001-workspace-roster.sh exited with {status}\nnon-PASS steps:\n{failing}"
        );
    }
    let (pass_count, total_lines) = common::assert_testlog_pass(&log_out);
    assert!(
        pass_count >= 16 && total_lines >= 18,
        "expected >= 16 passed BD-001 e2e steps (got pass={pass_count}, lines={total_lines})"
    );
    let _ = fs::remove_file(&log_out);
}

#[test]
fn assert_testlog_pass_rejects_false_passes() {
    let base = std::env::temp_dir().join(format!(
        "fpline-common-testlog-neg-{}",
        std::process::id()
    ));
    fs::create_dir_all(&base).unwrap();

    let cases: &[(&str, &str)] = &[
        ("one_byte.ndjson", "x"),
        (
            "run_end_fail.ndjson",
            concat!(
                "{\"schema\":\"fpline.testlog/1\",\"seq\":0,\"step\":\"run.start\",\"verdict\":\"PASS\"}\n",
                "{\"schema\":\"fpline.testlog/1\",\"seq\":1,\"step\":\"s1\",\"verdict\":\"PASS\"}\n",
                "{\"schema\":\"fpline.testlog/1\",\"seq\":2,\"step\":\"run.end\",\"verdict\":\"FAIL\",\"observed\":{\"t\":\"counts\",\"n\":\"1\",\"pass\":\"1\",\"fail\":\"0\",\"not_run\":\"0\"}}\n"
            ),
        ),
        (
            "not_run_nonzero.ndjson",
            concat!(
                "{\"schema\":\"fpline.testlog/1\",\"seq\":0,\"step\":\"run.start\",\"verdict\":\"PASS\"}\n",
                "{\"schema\":\"fpline.testlog/1\",\"seq\":1,\"step\":\"s1\",\"verdict\":\"NOT-RUN\"}\n",
                "{\"schema\":\"fpline.testlog/1\",\"seq\":2,\"step\":\"run.end\",\"verdict\":\"PASS\",\"observed\":{\"t\":\"counts\",\"n\":\"1\",\"pass\":\"0\",\"fail\":\"0\",\"not_run\":\"1\"}}\n"
            ),
        ),
        (
            "pass_zero.ndjson",
            concat!(
                "{\"schema\":\"fpline.testlog/1\",\"seq\":0,\"step\":\"run.start\",\"verdict\":\"PASS\"}\n",
                "{\"schema\":\"fpline.testlog/1\",\"seq\":1,\"step\":\"s1\",\"verdict\":\"PASS\"}\n",
                "{\"schema\":\"fpline.testlog/1\",\"seq\":2,\"step\":\"run.end\",\"verdict\":\"PASS\",\"observed\":{\"t\":\"counts\",\"n\":\"0\",\"pass\":\"0\",\"fail\":\"0\",\"not_run\":\"0\"}}\n"
            ),
        ),
        (
            "missing_verdict.ndjson",
            concat!(
                "{\"schema\":\"fpline.testlog/1\",\"seq\":0,\"step\":\"run.start\",\"verdict\":\"PASS\"}\n",
                "{\"schema\":\"fpline.testlog/1\",\"seq\":1,\"step\":\"s1\"}\n",
                "{\"schema\":\"fpline.testlog/1\",\"seq\":2,\"step\":\"run.end\",\"verdict\":\"PASS\",\"observed\":{\"t\":\"counts\",\"n\":\"1\",\"pass\":\"1\",\"fail\":\"0\",\"not_run\":\"0\"}}\n"
            ),
        ),
    ];

    for (name, body) in cases {
        let p = base.join(name);
        fs::write(&p, body).unwrap();
        let res = std::panic::catch_unwind(|| common::assert_testlog_pass(&p));
        assert!(
            res.is_err(),
            "common::assert_testlog_pass MUST reject false-pass fixture `{name}`"
        );
        let _ = fs::remove_file(&p);
    }

    // Verify both validate_testlog_pass and format_non_pass_steps list ALL failing steps & reasons.
    let multi_fail = base.join("multi_fail.ndjson");
    fs::write(
        &multi_fail,
        concat!(
            "{\"schema\":\"fpline.testlog/1\",\"seq\":0,\"step\":\"run.start\",\"verdict\":\"PASS\"}\n",
            "{\"schema\":\"fpline.testlog/1\",\"seq\":1,\"step\":\"step.alpha\",\"verdict\":\"FAIL\",\"decision\":\"refused\",\"reason\":\"alpha broke\"}\n",
            "{\"schema\":\"fpline.testlog/1\",\"seq\":2,\"step\":\"step.ok\",\"verdict\":\"PASS\",\"decision\":\"accepted\",\"reason\":null}\n",
            "{\"schema\":\"fpline.testlog/1\",\"seq\":3,\"step\":\"step.beta\",\"verdict\":\"FAIL\",\"decision\":\"missed\",\"reason\":\"beta broke\"}\n",
            "{\"schema\":\"fpline.testlog/1\",\"seq\":4,\"step\":\"run.end\",\"verdict\":\"FAIL\",\"observed\":{\"t\":\"counts\",\"n\":\"3\",\"pass\":\"1\",\"fail\":\"2\",\"not_run\":\"0\"}}\n"
        ),
    )
    .unwrap();
    let err = common::validate_testlog_pass(&multi_fail)
        .expect_err("multi-fail log must be rejected");
    assert!(
        err.contains("step.alpha")
            && err.contains("alpha broke")
            && err.contains("step.beta")
            && err.contains("beta broke"),
        "validate_testlog_pass must report all failing steps and reasons: {err}"
    );
    let summary = common::format_non_pass_steps(&multi_fail);
    assert!(
        summary.contains("step.alpha")
            && summary.contains("alpha broke")
            && summary.contains("step.beta")
            && summary.contains("beta broke"),
        "format_non_pass_steps must report all failing steps and reasons: {summary}"
    );
    let _ = fs::remove_file(&multi_fail);
}
