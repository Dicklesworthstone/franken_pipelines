//! BD-978 clock boundary. These reads do not establish source admission.
#![cfg(all(unix, feature = "m0"))]
#![forbid(unsafe_code)]
use fpline_core::{WorldId, hash::hash};
use fpline_coupon::testlog::{ValidationContext, hash_binary_file, validate_log_bytes};
use fpline_envelope::{ExitCode, JsonValue as J};
use fpline_service::{
    CallerSurface, ProcessRole, ServiceNode, ServiceRequest, ServiceRoleCap as Role,
    clock::RecordClock,
};
use fpline_time::{Instant, TimeEvidence, TimeSource};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    os::unix::fs::DirBuilderExt,
    path::{Path, PathBuf},
    process::Command,
    sync::{
        Arc,
        atomic::{AtomicI64, Ordering},
    },
    time::{SystemTime, UNIX_EPOCH},
};

fn scratch() -> PathBuf {
    let path = std::env::temp_dir().join(format!(
        "fpl978-{}-{}",
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    fs::DirBuilder::new().mode(0o700).create(&path).unwrap();
    path
}

struct LabClock(Arc<AtomicI64>);
impl RecordClock for LabClock {
    fn observe(&self) -> Result<TimeEvidence, String> {
        let t = self.0.load(Ordering::SeqCst);
        if t == i64::MIN {
            return Err("clock unavailable".into());
        }
        TimeEvidence::new(TimeSource::Ntp, Instant::from_unix_seconds(t), Some(3))
            .map_err(|e| e.to_string())
    }
}

#[test]
fn implicit_explicit_and_unavailable_time_are_distinct() {
    let now = 1_760_000_003;
    let limit = now - 3;
    let clock = Arc::new(AtomicI64::new(now));
    let mut node = ServiceNode::open_with_clock(
        ProcessRole::Daemon,
        &scratch(),
        WorldId::parse("sho.deplocal.1").unwrap(),
        *hash(b"clock roles").as_bytes(),
        None,
        Box::new(LabClock(clock.clone())),
    )
    .unwrap();
    let issue = |node: &mut ServiceNode, role: Role| {
        node.sessions_mut().issue(
            role.as_str(),
            BTreeSet::from([role]),
            CallerSurface::InteractiveHuman,
            "fplined",
            501,
        )
    };
    let operator = issue(&mut node, Role::OperatorRead);
    let public = issue(&mut node, Role::PublicRead);
    let before = node.ledger().all_heads();
    let read = |node: &mut ServiceNode,
                credential: &fpline_service::SessionCredential,
                value: Option<J>| {
        node.dispatch(ServiceRequest {
            credential: credential.clone(),
            peer_uid: 501,
            audience: "fplined".into(),
            verb: "position.event.list".into(),
            args: value
                .map(|v| BTreeMap::from([("as_of_unix".into(), v)]))
                .unwrap_or_default(),
            idempotency_key: None,
        })
    };
    let at = |value: i64| J::Number(value.to_string());
    let normal = read(&mut node, &operator, None);
    assert_eq!(normal.exit, ExitCode::Ok);
    assert_eq!(normal.envelope.data()["as_of_unix"], at(limit));
    assert_eq!(normal.envelope.data()["events"], J::Array(vec![]));
    clock.store(now + 1000, Ordering::SeqCst);
    assert_eq!(
        read(&mut node, &operator, None).envelope.data(),
        normal.envelope.data()
    );
    for bad_clock in [i64::MIN, now - 1000] {
        clock.store(bad_clock, Ordering::SeqCst);
        for value in [None, Some(J::Null)] {
            let unavailable = read(&mut node, &operator, value);
            assert_eq!(unavailable.exit, ExitCode::Degraded);
            assert_eq!(unavailable.envelope.refusal().unwrap().code(), 542);
            assert!(!unavailable.envelope.data().contains_key("events"));
            assert!(!unavailable.envelope.data().contains_key("as_of_unix"));
        }
        for bad in [
            J::string("01"),
            J::string("-0"),
            J::string("9223372036854775808"),
            J::Bool(false),
        ] {
            let invalid = read(&mut node, &operator, Some(bad));
            assert_eq!(invalid.exit, ExitCode::Usage);
            assert_eq!(invalid.envelope.refusal().unwrap().code(), 201);
        }
        for value in [at(limit), J::string(limit.to_string())] {
            let supported = read(&mut node, &operator, Some(value));
            assert_eq!(supported.exit, ExitCode::Ok);
            assert_eq!(supported.envelope.data(), normal.envelope.data());
            assert_eq!(supported.envelope.anchor(), normal.envelope.anchor());
        }
        for value in [limit + 1, 1_798_761_600, i64::MAX] {
            let future = read(&mut node, &operator, Some(at(value)));
            assert_eq!(future.exit, ExitCode::DomainLaw);
            assert_eq!(future.envelope.refusal().unwrap().code(), 208);
            assert!(!future.envelope.data().contains_key("events"));
        }
        let denied = read(&mut node, &public, None);
        assert_eq!(denied.exit, ExitCode::Authorization);
        assert_eq!(denied.envelope.refusal().unwrap().code(), 306);
    }
    assert_eq!(node.ledger().all_heads(), before);
}

#[test]
fn empty_calendar_cli_and_wire_cuts_survive_restart() {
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
    let dir = scratch();
    let log = dir.join("calendar.ndjson");
    let out = Command::new("bash")
        .arg(root.join("tests/e2e/bd-978.sh"))
        .env("FPLINE_BIN", &cli)
        .env("FPLINED_BIN", daemon)
        .env("FPLINE_TESTLOG_OUT", &log)
        .output()
        .unwrap();
    let raw = fs::read(&log).unwrap();
    let mut cas = fpline_object::CasStore::open(dir.join("evidence")).unwrap();
    let (manifest, _) = cas.put_bytes(&raw).unwrap();
    let restored = cas.get_verified(manifest.root).unwrap().1;
    assert_eq!(restored, raw);
    let mut ctx = ValidationContext::default();
    for (name, path) in [("fpline", cli.as_path()), ("fplined", daemon)] {
        ctx.expected_bin_digests
            .insert(name.into(), hash_binary_file(path).unwrap());
    }
    for (key, path) in [
        ("fixtures", "tests/e2e/bd_978.py"),
        ("client", "tests/e2e/keys_m0_matrix.py"),
        ("registry", "registries/refusals.toml"),
        ("stack_lock", "franken-stack.lock"),
    ] {
        ctx.expected_inputs
            .insert(key.into(), hash_binary_file(&root.join(path)).unwrap());
    }
    let report = validate_log_bytes(&restored, &mut ctx);
    assert!(report.valid, "{:?}", report.failures);
    assert!(
        out.status.success(),
        "{log:?} {} {}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    let result = fpline_envelope::json::parse(&out.stdout).unwrap();
    assert_eq!(
        result.get("log_digest").and_then(J::as_str),
        Some(report.log_digest.as_str())
    );
    assert!(report.trace_digest.is_some());
    assert_eq!(
        result.get("trace_digest").and_then(J::as_str),
        report.trace_digest.as_deref()
    );
    assert_eq!(report.counts, (14, 14, 0, 0));
    let rows = fpline_formats::testlog::decode(&restored).unwrap();
    let mut expected = vec!["run.start".to_string()];
    for visit in ["initial", "reopen"] {
        for step in [
            "anchor",
            "default",
            "null",
            "explicit",
            "malformed",
            "future",
            "unchanged",
        ] {
            expected.push(format!("{visit}.{step}"));
        }
    }
    expected.push("run.end".into());
    assert_eq!(rows.len(), expected.len());
    for (row, name) in rows.iter().zip(expected) {
        for (key, value) in [
            ("step", name.as_str()),
            ("bead", "BD-978"),
            ("verdict", "PASS"),
        ] {
            assert_eq!(row.get(key).and_then(|v| v.as_str()), Some(value));
        }
    }
}
