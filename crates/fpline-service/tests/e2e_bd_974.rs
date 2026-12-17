//! Q-DATA-05 public and operator reads, including exact CAS replay of the carrier log.
#![cfg(all(unix, feature = "m0"))]
#![forbid(unsafe_code)]

use fpline_core::{WorldId, hash::hash};
use fpline_coupon::testlog::{ValidationContext, hash_binary_file, validate_log_bytes};
use fpline_envelope::{ExitCode, JsonValue as J};
use fpline_service::{
    CallerSurface, ProcessRole, ServiceNode, ServiceRequest, ServiceRoleCap as Role,
};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    os::unix::fs::DirBuilderExt,
    path::{Path, PathBuf},
    process::Command,
    time::{SystemTime, UNIX_EPOCH},
};

fn scratch() -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "fpl974-{}-{}",
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    fs::DirBuilder::new().mode(0o700).create(&dir).unwrap();
    dir
}

#[test]
fn public_summary_never_exposes_the_operator_view() {
    let mut node = ServiceNode::open(
        ProcessRole::Daemon,
        &scratch(),
        WorldId::parse("sho.deplocal.1").unwrap(),
        *hash(b"retention role").as_bytes(),
        None,
    )
    .unwrap();
    let credential = node.sessions_mut().issue(
        "public",
        BTreeSet::from([Role::PublicRead]),
        CallerSurface::InteractiveHuman,
        "fplined",
        501,
    );
    let mut request = ServiceRequest {
        credential,
        peer_uid: 501,
        audience: "fplined".into(),
        verb: "survey.source.show".into(),
        args: BTreeMap::from([
            ("source_key".into(), J::string("ebb.gtn")),
            ("dataset".into(), J::string("ebb.oac")),
        ]),
        idempotency_key: None,
    };
    let summary = node.dispatch(request.clone());
    assert_eq!(summary.exit, ExitCode::Ok);
    let d = summary.envelope.data();
    assert_eq!(d["process_transport_attempts"], J::unsigned(0));
    let r = &d["retention"];
    for key in [
        "input_digest",
        "terms_digest",
        "approval_receipt",
        "postings",
        "checkpoint",
    ] {
        assert!(r.get(key).is_none());
    }
    let mut forged = request.clone();
    forged.args.insert("pages".into(), J::Array(vec![]));
    assert_eq!(node.dispatch(forged).exit, ExitCode::Usage);
    request
        .args
        .insert("retention_view".into(), J::string("evidence"));
    for run in [false, true] {
        if run {
            request.verb = "question.run".into();
            request.args.remove("source_key");
            request.args.insert("pipeline".into(), J::string("ebb.gtn"));
            request
                .args
                .insert("question_id".into(), J::string("Q-DATA-05"));
        }
        let reply = node.dispatch(request.clone());
        assert_eq!(reply.exit, ExitCode::Authorization);
        assert!(
            reply
                .envelope
                .next_actions()
                .iter()
                .all(|a| a.verb_id().is_none())
        );
        assert!(!reply.envelope.data().contains_key("retention"));
    }
    for key in ["pages", "observed_span", "odr", "endpoint"] {
        let mut altered = request.clone();
        altered.args.insert(key.into(), J::string("injected"));
        assert_eq!(node.dispatch(altered).exit, ExitCode::Usage);
    }
}

#[test]
fn permission_expires_even_when_the_reader_pins_the_old_observation() {
    use fpline_service::clock::RecordClock;
    use fpline_time::{Instant, TimeEvidence, TimeSource};
    use std::sync::{
        Arc,
        atomic::{AtomicI64, Ordering},
    };

    struct Clock(Arc<AtomicI64>);
    impl RecordClock for Clock {
        fn observe(&self) -> Result<TimeEvidence, String> {
            let value = self.0.load(Ordering::SeqCst);
            if value == i64::MIN {
                return Err("unavailable".into());
            }
            TimeEvidence::new(TimeSource::Ntp, Instant::from_unix_seconds(value), Some(2))
                .map_err(|e| e.to_string())
        }
    }
    let start = 1_796_083_200;
    let end = start + 100;
    let clock = Arc::new(AtomicI64::new(start));
    let mut node = ServiceNode::open_with_clock(
        ProcessRole::Daemon,
        &scratch(),
        WorldId::parse("sho.deplocal.1").unwrap(),
        *hash(b"retention: scheduled withdrawal").as_bytes(),
        None,
        Box::new(Clock(clock.clone())),
    )
    .unwrap();
    let credential = node.sessions_mut().issue(
        "operator",
        BTreeSet::from([Role::PublicRead, Role::OperatorRead]),
        CallerSurface::InteractiveHuman,
        "fplined",
        501,
    );
    let mut read = ServiceRequest {
        credential,
        peer_uid: 501,
        audience: "fplined".into(),
        verb: "survey.source.show".into(),
        args: BTreeMap::from([
            ("source_key".into(), J::string("ebb.gtn")),
            ("dataset".into(), J::string("ebb.oac")),
        ]),
        idempotency_key: None,
    };
    let summary = node.dispatch(read.clone());
    assert_eq!(summary.exit, ExitCode::Ok);
    let anchor = summary.envelope.anchor().unwrap();
    let bytes = format!(
        r#"{{
            "schema":"fpline.archive-history/1","world":"sho.deplocal.1","anchor":"{anchor}",
            "source":"ebb.gtn","dataset":"ebb.oac","catalogue":[],"terms_digest":"{}",
            "odr":"odr_test_974","approval_receipt":"{}","valid_from":{},
            "revoked_at":{end},"revocation_receipt":"{}","previous_probe":null,
            "evaluated_at":{},"first":"2015-06-01","last":"2015-06-01","expected":[],"pages":[]
        }}"#,
        hash(b"terms").to_hex(),
        hash(b"approval").to_hex(),
        start - 50,
        hash(b"revocation").to_hex(),
        start - 10
    );
    let pin = hash(bytes.as_bytes());
    node.install_archive_history(bytes.as_bytes(), pin).unwrap();
    read.args.insert("as_of".into(), J::string(anchor));
    let heads = node.ledger().all_heads();
    let mut direct = read.clone();
    direct
        .args
        .insert("retention_view".into(), J::string("evidence"));
    let mut question = direct.clone();
    question.verb = "question.run".into();
    question.args.remove("source_key");
    question
        .args
        .insert("pipeline".into(), J::string("ebb.gtn"));
    question
        .args
        .insert("question_id".into(), J::string("Q-DATA-05"));
    for (now, allowed) in [
        (start, true),
        (i64::MIN, false),
        (start - 10, false),
        (end - 3, true),
        (end - 2, false),
        (end, false),
        (end + 1, false),
        (start, false),
    ] {
        clock.store(now, Ordering::SeqCst);
        for request in [&direct, &question] {
            let answer = node.dispatch(request.clone());
            let encoded = String::from_utf8(answer.envelope.encode_line().unwrap()).unwrap();
            assert_eq!(answer.envelope.anchor(), Some(anchor));
            if allowed {
                assert_eq!(answer.exit, ExitCode::Ok);
                assert!(encoded.contains(&pin.to_hex()));
                assert!(encoded.contains("no_probes"));
            } else {
                assert_eq!(answer.exit, ExitCode::Authorization);
                assert_eq!(answer.envelope.refusal().unwrap().code(), 340);
                for restricted in [
                    "input_digest",
                    "approval_receipt",
                    "checkpoint",
                    &pin.to_hex(),
                ] {
                    assert!(!encoded.contains(restricted));
                }
            }
        }
        let still_public = node.dispatch(read.clone());
        assert_eq!(still_public.exit, ExitCode::Ok);
        assert_eq!(still_public.envelope.data(), summary.envelope.data());
        assert_eq!(node.ledger().all_heads(), heads);
    }
}

#[test]
fn offline_retention_on_two_cuts() {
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
    let log = dir.join("retention.ndjson");
    let output = Command::new("bash")
        .arg(root.join("tests/e2e/bd-974.sh"))
        .env("FPLINE_BIN", &cli)
        .env("FPLINED_BIN", daemon)
        .env("FPLINE_TESTLOG_OUT", &log)
        .output()
        .unwrap();
    let disk = fs::read(&log).unwrap();
    let mut cas = fpline_object::CasStore::open(dir.join("evidence")).unwrap();
    let (manifest, _) = cas.put_bytes(&disk).unwrap();
    let restored = cas.get_verified(manifest.root).unwrap().1;
    assert_eq!(disk, restored);
    let mut ctx = ValidationContext::default();
    for (key, path) in [("fpline", cli.as_path()), ("fplined", daemon)] {
        ctx.expected_bin_digests
            .insert(key.into(), hash_binary_file(path).unwrap());
    }
    for (key, path) in [
        ("fixtures", "tests/e2e/bd_974.py"),
        ("mutation_library", "tests/e2e/bd_974.py"),
        ("registry", "registries/questions.toml"),
        ("stack_lock", "franken-stack.lock"),
        ("sources", "registries/sources.toml"),
        ("client", "tests/e2e/keys_m0_matrix.py"),
        ("replay", "tests/e2e/bd068_gtn_backfill.py"),
    ] {
        ctx.expected_inputs
            .insert(key.into(), hash_binary_file(&root.join(path)).unwrap());
    }
    let check = validate_log_bytes(&restored, &mut ctx);
    assert!(check.valid, "{:?}", check.failures);
    assert!(
        output.status.success(),
        "{log:?} {} {}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    let result = fpline_envelope::json::parse(&output.stdout).unwrap();
    assert_eq!(
        result.get("log_digest").and_then(J::as_str),
        Some(check.log_digest.as_str())
    );
    assert!(check.trace_digest.is_some());
    assert_eq!(
        result.get("trace_digest").and_then(J::as_str),
        check.trace_digest.as_deref()
    );
    assert_eq!(check.counts, (112, 112, 0, 0));
    let rows = fpline_formats::testlog::decode(&restored).unwrap();
    let mut expected = vec!["run.start".to_string()];
    for visit in [
        "public",
        "early",
        "late",
        "restart",
        "reordered",
        "split",
        "empty",
        "challenge",
        "revoked",
        "future",
    ] {
        let mut add = |name: &str| expected.push(format!("{visit}.{name}"));
        add("before");
        if visit == "public" {
            for name in ["list", "show", "legacy"] {
                add(name);
            }
        }
        for name in ["summary.direct", "summary.question", "reference"] {
            add(name);
        }
        match visit {
            "public" => {
                for name in ["nbpl.direct", "nbpl.question", "empty"] {
                    add(name);
                }
                for case in ["missing", "mismatch", "ioc", "unresolved"] {
                    add(&format!("{case}.direct"));
                    add(&format!("{case}.question"));
                }
            }
            "challenge" | "revoked" | "future" => {
                add("denial.direct");
                add("denial.question");
            }
            _ => {
                add("archive.direct");
                add("archive.question");
                if visit == "late" {
                    add("older.direct");
                    add("older.question");
                }
                add("coverage");
            }
        }
        for name in ["repeat.direct", "repeat.question", "unchanged"] {
            add(name);
        }
        if visit == "restart" {
            expected.push("restart.same_cut".into());
        }
        if visit == "split" {
            expected.push("order.invariant".into());
        }
    }
    expected.push("run.end".into());
    assert_eq!(rows.len(), expected.len());
    for (row, step) in rows.iter().zip(expected) {
        for (key, value) in [
            ("step", step.as_str()),
            ("bead", "BD-974"),
            ("verdict", "PASS"),
        ] {
            assert_eq!(row.get(key).and_then(|v| v.as_str()), Some(value));
        }
    }
}
