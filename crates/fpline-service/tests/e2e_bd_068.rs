//! Synthetic GTN pages via the same-candidate gated daemon. No external requests.
#![cfg(all(unix, feature = "m0"))]

use fpline_coupon::testlog::{ValidationContext, hash_binary_file, validate_log_bytes};
use std::{
    fs,
    os::unix::fs::DirBuilderExt,
    path::{Path, PathBuf},
    process::Command,
    time::{SystemTime, UNIX_EPOCH},
};

fn private_dir() -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "fpl068-{}-{}",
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
fn optional_m3_no_data() {
    use fpline_core::{WorldId, hash::hash};
    use fpline_envelope::{ExitCode, JsonValue as J};
    use fpline_service::{
        CallerSurface, ProcessRole, ServiceNode, ServiceRequest, ServiceRoleCap as Role,
    };
    use std::collections::{BTreeMap, BTreeSet};
    let mut node = ServiceNode::open(
        ProcessRole::Daemon,
        &private_dir(),
        WorldId::parse("sho.deplocal.1").unwrap(),
        *hash(b"archive history role").as_bytes(),
        None,
    )
    .unwrap();
    for (name, roles) in [
        ("public", BTreeSet::from([Role::PublicRead])),
        (
            "operator",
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
            args: BTreeMap::from([("gate_id".into(), J::string("KA-DATA-10"))]),
            idempotency_key: None,
        };
        let reply = node.dispatch(request.clone());
        if name == "public" {
            assert_eq!(reply.exit, ExitCode::Authorization);
            assert!(!reply.envelope.data().contains_key("postings"));
        } else {
            assert_eq!(reply.exit, ExitCode::Ok);
            let d = reply.envelope.data();
            assert_eq!(d["status"], J::string("NOT-RUN"));
            assert_eq!(d["disposition"], J::string("unavailable"));
            assert_eq!(d["operational_use"], J::Bool(false));
            request.args.insert("pages".into(), J::Array(vec![]));
            assert_eq!(node.dispatch(request.clone()).exit, ExitCode::Usage);
            request.args = BTreeMap::from([("gate_id".into(), J::string("GATE-DATA-04"))]);
            let independent = node.dispatch(request);
            assert_eq!(independent.exit, ExitCode::Ok);
            assert_eq!(independent.envelope.data()["status"], J::string("pending"));
        }
    }
}

#[test]
fn replay_checkpointed_gtn_history() {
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
    let dir = private_dir();
    let log = dir.join("gtn.ndjson");
    let result = Command::new("bash")
        .arg(root.join("tests/e2e/bd068_gtn_backfill.sh"))
        .env("FPLINE_BIN", &cli)
        .env("FPLINED_BIN", daemon)
        .env("FPLINE_TESTLOG_OUT", &log)
        .output()
        .unwrap();
    let raw = fs::read(&log).unwrap();
    let mut cas = fpline_object::CasStore::open(dir.join("evidence")).unwrap();
    let (manifest, _) = cas.put_bytes(&raw).unwrap();
    assert_eq!(cas.get_verified(manifest.root).unwrap().1, raw);
    let mut ctx = ValidationContext::default();
    for (key, path) in [("fpline", cli.as_path()), ("fplined", daemon)] {
        ctx.expected_bin_digests
            .insert(key.into(), hash_binary_file(path).unwrap());
    }
    let script = root.join("tests/e2e/bd068_gtn_backfill.py");
    for key in ["fixtures", "mutation_library"] {
        ctx.expected_inputs
            .insert(key.into(), hash_binary_file(&script).unwrap());
    }
    let report = validate_log_bytes(&raw, &mut ctx);
    assert!(report.valid, "{:?}", report.failures);
    assert!(
        result.status.success(),
        "{log:?} {:?} {} {}",
        result.status.code(),
        String::from_utf8_lossy(&result.stdout),
        String::from_utf8_lossy(&result.stderr)
    );
    let rows = fpline_formats::testlog::decode(&raw).unwrap();
    let mut steps = rows
        .iter()
        .filter(|v| v.get("verdict").and_then(|v| v.as_str()) == Some("PASS"))
        .filter_map(|v| v.get("step").and_then(|v| v.as_str()));
    for required in [
        "posture_check",
        "range_validate_two_days",
        "probe_per_dataset",
        "size_plan",
        "backfill_checkpointed",
        "forward_reserve_audit",
        "ka_data_10_replay",
        "fault_truncation",
        "fault_hole",
        "fault_revoke",
        "fault_value",
        "fault_page",
        "fault_304",
        "fault_denied",
        "reject.pin",
        "reject.bad_sha",
        "reject.wrong_scope",
        "reject.collision",
    ] {
        assert!(
            steps.any(|s| s == required),
            "missing or out-of-order {required}"
        );
    }
}
