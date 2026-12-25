//! The test runs the same service and CLI as the candidate. Its archive is synthetic.
#![cfg(all(unix, feature = "m0"))]
use fpline_coupon::{
    archive_monitor::{REQUIRED_EBB_FUZZ_INPUTS, run_optional_ebb_html_fuzz_smoke},
    testlog::{ValidationContext, hash_binary_file, validate_log_bytes},
};
use fpline_envelope::{JsonValue as J, json};
use std::{
    collections::BTreeMap,
    fs,
    io::Write,
    os::unix::fs::{DirBuilderExt, OpenOptionsExt},
    path::{Path, PathBuf},
    process::Command,
    time::{SystemTime, UNIX_EPOCH},
};

#[test]
fn only_the_operator_can_read_the_installed_diagnostic() {
    use fpline_core::{WorldId, hash::hash};
    use fpline_envelope::ExitCode;
    use fpline_service::{
        CallerSurface, ProcessRole, ServiceNode, ServiceRequest, ServiceRoleCap as Role,
    };
    use std::collections::BTreeSet;

    let dir = std::env::temp_dir().join(format!(
        "fpl071-role-{}-{}",
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    fs::DirBuilder::new().mode(0o700).create(&dir).unwrap();
    let mut node = ServiceNode::open(
        ProcessRole::Daemon,
        &dir,
        WorldId::parse("sho.deplocal.1").unwrap(),
        *hash(b"071 role test").as_bytes(),
        None,
    )
    .unwrap();
    let bytes = br#"{"schema":"fpline.archive-monitor/1","world":"sho.deplocal.1","calendar":[],"requests":[],"window_start":1750000000,"evaluated_at":1750000000,"admitted_monitor_days":0}"#;
    assert!(node.install_archive_monitor(bytes, hash(b"wrong")).is_err());
    node.install_archive_monitor(bytes, hash(bytes)).unwrap();
    assert!(node.install_archive_monitor(bytes, hash(bytes)).is_err());
    for (name, roles) in [
        ("public", BTreeSet::from([Role::PublicRead])),
        (
            "ops",
            BTreeSet::from([Role::PublicRead, Role::OperatorRead]),
        ),
    ] {
        let credential =
            node.sessions_mut()
                .issue(name, roles, CallerSurface::InteractiveHuman, "fplined", 501);
        let mut request = ServiceRequest {
            credential,
            peer_uid: 501,
            audience: "fplined".into(),
            verb: "gate.run".into(),
            args: BTreeMap::from([("gate_id".into(), J::string("GATE-DATA-04"))]),
            idempotency_key: None,
        };
        let response = node.dispatch(request.clone());
        if name == "public" {
            assert_eq!(response.exit, ExitCode::Authorization);
            assert!(!response.envelope.data().contains_key("input_digest"));
        } else {
            assert_eq!(response.exit, ExitCode::Ok);
            assert_eq!(
                response.envelope.data()["input_digest"],
                J::string(hash(bytes).to_hex())
            );
            assert_eq!(response.envelope.data()["status"], J::string("pending"));
            request.args.insert("calendar".into(), J::Array(vec![]));
            assert_eq!(node.dispatch(request).exit, ExitCode::Usage);
        }
    }
}

fn smoke_result() -> J {
    // A page that claims the first protected flag is true.
    let forged = format!(
        "<TABLE><!-- alleged notice --><TR><TD>{}=true</TD></TR></TABLE>",
        fpline_registry::canonical::CanonicalFlags::embedded().flags()[0].name
    );
    let seeds: &[&[u8]] = &[
        b"<table><tr><th>Cycle</th><th>OAC</th></tr><tr><td>ID3</td><td>0</td></tr></table>",
        forged.as_bytes(),
        b"<truncated><tr><td>partial",
    ];
    let verdict =
        run_optional_ebb_html_fuzz_smoke(seeds, 0xbd071, REQUIRED_EBB_FUZZ_INPUTS).unwrap();
    J::Object(BTreeMap::from([
        ("target".into(), J::string(verdict.target)),
        ("seed".into(), J::unsigned(verdict.seed)),
        ("executed".into(), J::unsigned(verdict.executed_inputs)),
        ("parsed".into(), J::unsigned(verdict.parsed_tables)),
        ("rejected".into(), J::unsigned(verdict.rejected_inputs)),
        ("crashes".into(), J::unsigned(verdict.crashes)),
        ("hangs".into(), J::unsigned(verdict.hangs)),
        (
            "invalid_locators".into(),
            J::unsigned(verdict.invalid_locators),
        ),
        ("leaks".into(), J::unsigned(verdict.leaks)),
        (
            "flag_assertions".into(),
            J::unsigned(verdict.flag_assertions),
        ),
        ("passed".into(), J::Bool(verdict.passed)),
        (
            "outside_base".into(),
            J::Bool(verdict.outside_base_gate_sec_01),
        ),
        (
            "outside_milestones".into(),
            J::Bool(verdict.outside_milestone_acceptance_closure),
        ),
        (
            "corpus_digest".into(),
            J::string(verdict.corpus_digest.to_hex()),
        ),
        (
            "verdict_digest".into(),
            J::string(verdict.verdict_digest.to_hex()),
        ),
    ]))
}
#[test]
fn replay_offline_archive_window_and_optional_parser() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .parent()
        .unwrap();
    let daemon = Path::new(env!("CARGO_BIN_EXE_fplined"));
    let cli = std::env::var_os("FPLINE_BIN")
        .map(PathBuf::from)
        .unwrap_or_else(|| daemon.with_file_name("fpline"));
    assert!(cli.is_file(), "supply same-candidate FPLINE_BIN");
    let dir = std::env::temp_dir().join(format!(
        "fpl071-{}-{}",
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    fs::DirBuilder::new().mode(0o700).create(&dir).unwrap();
    let input = dir.join("fuzz.json");
    fs::OpenOptions::new()
        .create_new(true)
        .write(true)
        .mode(0o600)
        .open(&input)
        .unwrap()
        .write_all(&json::encode(&smoke_result()).unwrap())
        .unwrap();
    let log = dir.join("monitor.ndjson");
    let result = Command::new("bash")
        .arg(root.join("tests/e2e/bd071_archive_monitor.sh"))
        .env("FPLINE_BIN", &cli)
        .env("FPLINED_BIN", daemon)
        .env("FPLINE_TESTLOG_OUT", &log)
        .env("FPLINE_TEST_INVENTORY", &input)
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{log:?} {:?} {} {}",
        result.status.code(),
        String::from_utf8_lossy(&result.stdout),
        String::from_utf8_lossy(&result.stderr)
    );
    let mut ctx = ValidationContext::default();
    for (key, path) in [("fpline", cli.as_path()), ("fplined", daemon)] {
        ctx.expected_bin_digests
            .insert(key.into(), hash_binary_file(path).unwrap());
    }
    for (key, path) in [
        ("fixtures", input),
        (
            "mutation_library",
            root.join("tests/e2e/bd071_archive_monitor.py"),
        ),
    ] {
        ctx.expected_inputs
            .insert(key.into(), hash_binary_file(&path).unwrap());
    }
    let raw = fs::read(&log).unwrap();
    let report = validate_log_bytes(&raw, &mut ctx);
    assert!(report.valid, "{:?}", report.failures);
    let mut cas = fpline_object::CasStore::open(dir.join("evidence")).unwrap();
    let (manifest, _) = cas.put_bytes(&raw).unwrap();
    assert_eq!(cas.get_verified(manifest.root).unwrap().1, raw);
    let rows = fpline_formats::testlog::decode(&raw).unwrap();
    let passed: Vec<_> = rows
        .iter()
        .filter(|row| row.get("verdict").and_then(|v| v.as_str()) == Some("PASS"))
        .filter_map(|row| row.get("step").and_then(|v| v.as_str()))
        .collect();
    let mut steps = passed.iter();
    for required in [
        "load_expected_calendar",
        "replay_admitted_window",
        "coverage",
        "missed_90d_windows",
        "probe_age",
        "inject_outage",
        "inject_schema_drift",
        "alarm_check",
        "fuzz_smoke_ebb_html",
    ] {
        assert!(
            steps.any(|step| *step == required),
            "missing or out of order {required}"
        );
    }
}
