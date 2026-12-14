//! Exercise the shipped CLI and daemon together on an isolated Shadow ledger.
#![cfg(all(feature = "m0", unix))]
#![forbid(unsafe_code)]

mod cos_rpc_common;
#[path = "forecast_filing/signed.rs"] mod signed;

use std::{
    collections::{BTreeMap, BTreeSet},
    io::{ErrorKind, Write},
    os::unix::{fs::{DirBuilderExt, OpenOptionsExt}, net::UnixListener},
    path::{Path, PathBuf},
    process::{Command, Stdio},
    time::{Duration, Instant},
};

use fpline_envelope::{ExitCode, JsonValue, json};
use fpline_service::{CallerSurface, ServiceRoleCap, handle_connection};

#[test]
fn forecast_protocol_is_separate_from_prospective_membership() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap().parent().unwrap();
    let daemon = Path::new(env!("CARGO_BIN_EXE_fplined"));
    let cli = std::env::var_os("FPLINE_BIN").map(PathBuf::from)
        .unwrap_or_else(|| daemon.with_file_name("fpline"));
    assert!(cli.is_file(), "supply same-candidate fpline through FPLINE_BIN");
    let start = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap();
    let dir = std::env::temp_dir().join(format!("bd965-{}-{}", std::process::id(), start.as_nanos()));
    std::fs::DirBuilder::new().mode(0o700).create(&dir).expect("fresh BD-965 directory");
    let log = dir.join("forecast.ndjson");
    // Use the same prepublication fixture as the signed filing tests. The
    // CLI uses the real socket handler, including kernel peer authentication.
    let (mut rig, registration) = signed::prepare(true);
    assert_eq!(registration.source.question_id, signed::QUESTION);
    assert_ne!(registration.before_source, rig.commit.anchor);
    assert_eq!(registration.receipt, signed::signed_receipt(&registration.policy, registration.commitment));
    let recorded = signed::attach_receipt(&mut rig, &registration, &registration.receipt);
    assert_eq!(recorded.exit, ExitCode::Ok, "{}", recorded.human);
    rig.set_time(30);
    let uid = fpline_runtime::unix_peer::current_process_uid().unwrap();
    let credential = rig.node.sessions_mut().issue("reader", BTreeSet::from([
        ServiceRoleCap::OperatorRead, ServiceRoleCap::FilingWrite,
    ]), CallerSurface::Service, "fplined", uid);
    let private = dir.join("reader");
    let fields = JsonValue::Object(BTreeMap::from([
        ("credential_id".into(), JsonValue::string(credential.credential_id)),
        ("token".into(), JsonValue::string(credential.token)),
        ("peer_uid".into(), JsonValue::unsigned(uid.into())),
    ]));
    std::fs::OpenOptions::new().write(true).create_new(true).mode(0o600).open(&private).unwrap()
        .write_all(&json::encode(&fields).unwrap()).unwrap();
    let socket = dir.join("signed.sock");
    let listener = UnixListener::bind(&socket).unwrap();
    listener.set_nonblocking(true).unwrap();
    let mut child = Command::new("bash").arg(root.join("tests/e2e/bd-965.sh"))
        .env("FPLINED_BIN", daemon)
        .env("FPLINE_BIN", cli.canonicalize().unwrap())
        .env("FPLINE_TESTLOG_OUT", &log)
        .env("BD965_SIGNED_SOCKET", socket)
        .env("BD965_SIGNED_READER", private)
        .env("BD965_SIGNED_ID", &registration.id)
        .env("BD965_SIGNED_CUT", recorded.envelope.anchor().unwrap())
        .env("BD965_SIGNED_WORLD", cos_rpc_common::world().to_string())
        .stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().expect("run BD-965");
    // A launcher failure must not strand the parent waiting for a fixed
    // number of connections. The CLI bounds each RPC independently.
    let deadline = Instant::now() + Duration::from_secs(600);
    while child.try_wait().unwrap().is_none() {
        if Instant::now() >= deadline {
            child.kill().expect("stop timed-out BD-965 launcher");
            child.wait().unwrap();
            panic!("BD-965 launcher timed out");
        }
        match listener.accept() {
            Ok((stream, _)) => {
                stream.set_nonblocking(false).unwrap();
                handle_connection(&mut rig.node, stream).expect("signed fixture CLI request");
            }
            Err(error) if error.kind() == ErrorKind::WouldBlock => std::thread::sleep(Duration::from_millis(10)),
            Err(error) => panic!("accept signed fixture request: {error}"),
        }
    }
    let run = child.wait_with_output().unwrap();
    let bytes = std::fs::read(&log).expect("BD-965 log is mandatory");
    let records = fpline_formats::testlog::decode(&bytes).expect("valid FMT-TESTLOG-1");
    assert!(run.status.success(), "BD-965 {:?}, log {log:?}: {} {}",
        run.status.code(), String::from_utf8_lossy(&run.stdout), String::from_utf8_lossy(&run.stderr));
    let expected = [
        "run.start", "orient.0", "register.counted", "schedule.matrix", "tie.counted",
        "tie.unchanged", "population.pending", "resolve.counted", "show.protocol", "show.verify",
        "gate.unverified", "register.nowcast", "resolve.nowcast", "population.final", "head",
        "orient.1", "retry.counted", "replay.counted", "population.restored", "population.historical",
        "unchanged", "signed.timing", "signed.pending", "signed.resolve", "signed.verify",
        "signed.population", "signed.historical", "run.end",
    ];
    assert_eq!(records.len(), expected.len());
    for (record, step) in records.iter().zip(expected) {
        assert_eq!(record.get("step").unwrap().as_str(), Some(step));
        assert_eq!(record.get("bead").unwrap().as_str(), Some("BD-965"));
        assert_eq!(record.get("verdict").unwrap().as_str(), Some("PASS"), "{step}");
        if !step.starts_with("run.") {
            let execution = record.get("exec").unwrap();
            assert_eq!(execution.get("bin").unwrap().as_str(), Some("fpline"));
        }
        if matches!(step, "show.verify" | "tie.counted" | "gate.unverified") {
            assert_eq!(record.get("refusal").unwrap().get("code").unwrap().as_str(), Some("FPLINE-REF-608"));
            assert_eq!(record.get("decision").unwrap().as_str(), Some("caught"));
        }
    }
}
