//! Real synthetic measurement writes, retained reads, and a restart with a different plan.
#![cfg(all(unix, feature = "m1"))]
use fpline_core::{WorldId, hash::hash};
use fpline_coupon::testlog::{ValidationContext, hash_binary_file, validate_log_bytes};
use fpline_envelope::{ExitCode, JsonValue as J};
use fpline_service::{CallerSurface, ProcessRole, ServiceNode, ServiceRequest, ServiceRoleCap};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    os::unix::fs::DirBuilderExt,
    path::{Path, PathBuf},
    process::Command,
    time::{SystemTime, UNIX_EPOCH},
};

fn directory() -> PathBuf {
    let p = std::env::temp_dir().join(format!(
        "meters-{}-{}",
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    fs::DirBuilder::new().mode(0o700).create(&p).unwrap();
    p
}

#[test]
fn meter_boundary_cannot_be_selected_by_a_public_reader_or_overridden_by_a_caller() {
    let mut node = ServiceNode::open(
        ProcessRole::Daemon,
        &directory(),
        WorldId::parse("sho.deplocal.1").unwrap(),
        *hash(b"meter host").as_bytes(),
        None,
    )
    .unwrap();
    let plan=br#"{"schema":"fpline.synthetic-meters/1","world":"sho.deplocal.1","periods":[{"system":"sys_a","period":"2024-02","basis":"energy","points":{"receipts":"pt_syn_a","deliveries":"pt_syn_b","fuel":"pt_syn_c","inventory_change":"pt_syn_d"},"sigma_dth":null,"assumed_tariff":null}]}"#;
    assert!(
        node.install_meter_plan(plan, hash(b"incorrect pin"))
            .is_err()
    );
    for (from, to) in [
        ("sho.deplocal.1", "sho.deplocal.2"),
        ("pt_syn_a", "pt_syn_b"),
        ("pt_syn_c", "pt_operating"),
        ("2024-02", "2023-02-29"),
        ("null", "0"),
    ] {
        let changed = std::str::from_utf8(plan).unwrap().replace(from, to);
        let raw = changed.as_bytes();
        assert!(node.install_meter_plan(raw, hash(raw)).is_err(), "{from}");
    }
    node.install_meter_plan(plan, hash(plan)).unwrap();
    assert!(node.install_meter_plan(plan, hash(plan)).is_err());
    for op in [false, true] {
        let mut roles = BTreeSet::from([ServiceRoleCap::PublicRead]);
        if op {
            roles.insert(ServiceRoleCap::OperatorRead);
        }
        let credential = node.sessions_mut().issue(
            if op { "operator" } else { "public" },
            roles,
            CallerSurface::InteractiveHuman,
            "fplined",
            501,
        );
        for verb in ["prover.fuel.show", "prover.lauf_posterior.run"] {
            let mut args = BTreeMap::from([
                ("system".into(), J::string("sys_a")),
                ("period".into(), J::string("2024-02")),
                ("receipts".into(), J::string("1")),
            ]);
            if verb.ends_with("run") {
                args.insert("level".into(), J::string("E1"));
            }
            let reply = node.dispatch(ServiceRequest {
                credential: credential.clone(),
                peer_uid: 501,
                audience: "fplined".into(),
                verb: verb.into(),
                args,
                idempotency_key: None,
            });
            assert_eq!(
                reply.exit,
                if op {
                    ExitCode::Usage
                } else {
                    ExitCode::Authorization
                }
            );
            assert!(!reply.envelope.data().contains_key("tickets"));
        }
    }
}

#[test]
fn reconcile_correct_and_replay() {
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
    let dir = directory();
    let path = dir.join("meters.ndjson");
    let output = Command::new("bash")
        .arg(root.join("tests/e2e/m1_fuel_retention.sh"))
        .env("FPLINE_BIN", &cli)
        .env("FPLINED_BIN", daemon)
        .env("FPLINE_TESTLOG_OUT", &path)
        .output()
        .unwrap();
    let raw = fs::read(&path).unwrap();
    let verifier = directory();
    let mut cas = fpline_object::CasStore::open(verifier.join("cas")).unwrap();
    let (manifest, _) = cas.put_bytes(&raw).unwrap();
    assert_eq!(cas.get_verified(manifest.root).unwrap().1, raw);
    drop(cas);
    let mut ctx = ValidationContext::default();
    for (name, file) in [("fplined", daemon), ("fpline", cli.as_path())] {
        ctx.expected_bin_digests
            .insert(name.into(), hash_binary_file(file).unwrap());
    }
    for (key, file) in [
        ("fixtures", "fixtures/prover/ka_meas_01.json"),
        ("allocation", "fixtures/prover/ka_allocation_01.json"),
        ("tolerances", "registries/tolerances.toml"),
        ("mutation_library", "tests/e2e/m1_fuel_retention.py"),
    ] {
        ctx.expected_inputs
            .insert(key.into(), hash_binary_file(&root.join(file)).unwrap());
    }
    let registry = fpline_registry::Registry::load(
        "tolerances",
        include_str!("../../../registries/tolerances.toml"),
    )
    .unwrap();
    for id in ["TOL-MEAS-01-ADJUSTMENT", "TOL-MEAS-01-CHI2"] {
        ctx.extra_tolerance_ids
            .insert(registry.tolerance(id).unwrap().id.clone());
    }
    let checked = validate_log_bytes(&raw, &mut ctx);
    assert!(checked.valid, "{:?}", checked.failures);
    assert!(
        output.status.success(),
        "{path:?} {:?} {}",
        output.status.code(),
        String::from_utf8_lossy(&output.stderr)
    );
    let rows = fpline_formats::testlog::decode(&raw).unwrap();
    let steps: Vec<_> = rows
        .iter()
        .filter(|r| r.get("verdict").and_then(|v| v.as_str()) == Some("PASS"))
        .filter_map(|r| r.get("step").and_then(|v| v.as_str()))
        .collect();
    assert_eq!(
        steps,
        [
            "run.start",
            "candidate",
            "day",
            "parity",
            "wls",
            "adjustment.receipts",
            "adjustment.deliveries",
            "adjustment.fuel",
            "adjustment.inventory_change",
            "chi_square",
            "missing.month",
            "missing.tariff",
            "fixed",
            "absent",
            "override.vintage",
            "override.tolerance",
            "attribute.e0",
            "attribute.e1",
            "allocate",
            "adjust",
            "sealed",
            "level",
            "month.readings",
            "month",
            "neutral.readings",
            "same.close.stale",
            "neutral.wrong_split",
            "neutral.invalid_shares",
            "neutral",
            "neutral.correction",
            "neutral.stale",
            "neutral.asof",
            "present",
            "duplicate",
            "correction",
            "negative",
            "stale",
            "asof",
            "restart",
            "neutral.vintages",
            "neutral.stale_chain",
            "neutral.ppa",
            "neutral.original",
            "neutral.restart",
            "run.end"
        ]
    );

    // Publish only in this test's private verifier store, after validating
    // the exact candidate, every expected step, and the stored log bytes.
    let commit = rows[0]
        .get("inputs")
        .unwrap()
        .get("commit")
        .unwrap()
        .as_str()
        .unwrap();
    let log = hash(&raw).to_hex();
    assert_eq!(checked.log_digest, format!("blake3:{log}"));
    assert_eq!(
        checked.cas_root,
        format!("blake3:{}", manifest.root.to_hex())
    );
    let trace = fpline_coupon::testlog::trace_digest_bytes(&raw)
        .unwrap()
        .to_hex();
    let mut pins = vec![J::string(manifest.root.to_hex())];
    pins.push(J::string(
        ctx.expected_inputs["allocation"]
            .strip_prefix("blake3:")
            .unwrap(),
    ));
    for name in ["fplined", "fpline"] {
        pins.push(J::string(
            ctx.expected_bin_digests[name]
                .strip_prefix("blake3:")
                .unwrap(),
        ));
    }
    let mut node = ServiceNode::open(
        ProcessRole::Daemon,
        &verifier,
        WorldId::parse("sho.deplocal.1").unwrap(),
        *hash(b"meter verifier").as_bytes(),
        None,
    )
    .unwrap();
    assert_eq!(node.cas().get_verified(manifest.root).unwrap().1, raw);
    let credential = node.sessions_mut().issue(
        "meter-ci",
        BTreeSet::from([
            ServiceRoleCap::PublicRead,
            ServiceRoleCap::OperatorRead,
            ServiceRoleCap::CiGateRunner,
        ]),
        CallerSurface::Service,
        "fplined",
        501,
    );
    let request = |verb: &str, args, idempotency_key| ServiceRequest {
        credential: credential.clone(),
        peer_uid: 501,
        audience: "fplined".into(),
        verb: verb.into(),
        args,
        idempotency_key,
    };
    let registration = node.dispatch(request(
        "gate.register",
        BTreeMap::from([
            ("gate_id".into(), J::string("KA-MEAS-01")),
            ("stage".into(), J::string("M1")),
            ("claim_kind".into(), J::string("K")),
            ("scope".into(), J::string("m1")),
            ("profile".into(), J::string("m0,m1")),
            (
                "subject".into(),
                J::string("synthetic-meter-reconciliation"),
            ),
            ("commit".into(), J::string(commit)),
            ("outcome".into(), J::string("PASS")),
            ("measured_denominators".into(), J::unsigned(5)),
            ("log_digest".into(), J::string(&log)),
            ("trace_digest".into(), J::string(&trace)),
            ("input_digests".into(), J::Array(pins.clone())),
        ]),
        Some("fpline1:sho.deplocal.1:gate:m1:KA-MEAS-01:bd162:g0".into()),
    ));
    assert_eq!(registration.exit, ExitCode::Ok);
    let id = registration.envelope.data()["record_id"].clone();
    assert!(id.as_str().unwrap().starts_with("gtr_"));
    let show = node.dispatch(request(
        "gate.show",
        BTreeMap::from([("id".into(), id)]),
        None,
    ));
    assert_eq!(show.exit, ExitCode::Ok);
    let record = show.envelope.data();
    assert_eq!(record["gate_id"], J::string("KA-MEAS-01"));
    assert_eq!(record["commit"], J::string(commit));
    assert_eq!(record["log_digest"], J::string(log));
    assert_eq!(record["trace_digest"], J::string(trace));
    assert_eq!(record["input_digests"], J::Array(pins));
}
