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

    assert!(
        status.success(),
        "tests/e2e/bd-001-workspace-roster.sh exited with {status}"
    );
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
}
