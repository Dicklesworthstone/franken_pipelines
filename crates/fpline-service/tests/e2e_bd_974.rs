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
