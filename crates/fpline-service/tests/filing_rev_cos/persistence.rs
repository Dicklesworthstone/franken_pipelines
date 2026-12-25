//! Two actual XBRL extractions and two distinct retained eTariff instruments.
use super::*;
use fpline_envelope::{JsonValue as J, json};
use fpline_service::{FilingReadConfig, FilingReader};

fn pair() -> (Setup, RevCosInput, String) {
    let p = planned("prior", RateBasisKind::Index, Some("130000000"), 2024);
    let c = planned("current", RateBasisKind::Index, Some("162000000"), 2025);
    let prior = Filing::new(
        2024,
        "130000000",
        Some("100000000"),
        std::slice::from_ref(&p),
        Variation::Matched,
    );
    let current = Filing::new(
        2025,
        "162000000",
        Some("120000000"),
        std::slice::from_ref(&c),
        Variation::Matched,
    );
    let pt = Tariff::new(&p);
    let ct = Tariff::new(&c);
    let (rig, inputs) = capture_all(&[
        MAPPING,
        &prior.raw,
        prior.witness.as_bytes(),
        pt.raw.as_bytes(),
        pt.witness.as_bytes(),
        &current.raw,
        current.witness.as_bytes(),
        ct.raw.as_bytes(),
        ct.witness.as_bytes(),
    ]);
    let mut first = admit_year(rig, 2024, &prior, &[p], &[pt], &inputs[0], &inputs[1..5]);
    first.input.spec.id = id("synthetic-prior");
    let second = admit_year(
        first.rig,
        2025,
        &current,
        &[c],
        &[ct],
        &inputs[0],
        &inputs[5..],
    );
    (second.reopen(), first.input, first.anchor)
}

fn configure(s: &mut Setup, inputs: Vec<RevCosInput>) {
    let config = FilingReadConfig::new(
        registry(),
        s.rig.fixture.disclosure.clone(),
        BTreeMap::from([(
            id("reader"),
            FilingReader {
                scope: s.scope.clone(),
                purpose: id("analysis"),
                usage: s.rig.fixture.usage.clone(),
            },
        )]),
    )
    .unwrap()
    .with_rev_cos_inputs(inputs)
    .unwrap();
    s.rig.node.configure_filing_reads(config).unwrap();
}

fn request(s: &Setup) -> BTreeMap<String, J> {
    let mut args = rpc::args(s);
    args.remove("company_id");
    args.insert("recipe".into(), J::string("rev_cos_persistence"));
    args
}

#[test]
fn one_cut_replays_both_years_and_never_discloses_revoked_inputs() {
    let (mut s, prior, early) = pair();
    let current = s.input.clone();
    configure(&mut s, vec![prior.clone(), current.clone()]);
    let query = request(&s);
    let heads = s.rig.node.ledger().all_heads();
    let roots = s.rig.node.cas().published_roots().clone();
    let result = rpc::call(&mut s, "ratebase.screen", query.clone(), None);
    rpc::ok(&result);
    let data = result.envelope.data();
    assert_eq!(data["ranked_gap_cents"], J::string("3000000000"));
    let J::Array(rows) = &data["rows"] else {
        panic!("missing rows")
    };
    assert_eq!(rows.len(), 1);
    assert_eq!(
        rows[0].get("gap_change_cents"),
        Some(&J::string("1200000000"))
    );
    for (field, year) in [("prior", 2024), ("current", 2025)] {
        let mut single = rpc::args(&s);
        single.insert("year".into(), J::unsigned(year));
        let reply = rpc::call(&mut s, "ratebase.screen", single, None);
        rpc::ok(&reply);
        assert_eq!(
            rows[0].get(field).unwrap().get("calculation_digest"),
            reply.envelope.data().get("calculation_digest")
        );
    }
    configure(&mut s, vec![current.clone(), prior.clone()]);
    let reordered = rpc::call(&mut s, "ratebase.screen", query.clone(), None);
    assert_eq!(data, reordered.envelope.data());
    let mut old = query.clone();
    old.insert("as_of".into(), J::string(early));
    old.insert("allow_older_cut".into(), J::Bool(true));
    let old = rpc::call(&mut s, "ratebase.screen", old, None);
    rpc::ok(&old);
    assert_eq!(old.envelope.data()["ranked_gap_cents"], J::Null);
    let J::Array(rows) = &old.envelope.data()["rows"] else {
        panic!("missing historical rows")
    };
    assert_eq!(
        rows[0].get("status"),
        Some(&J::string("current_unavailable"))
    );
    assert_eq!(rows[0].get("current"), Some(&J::Null));
    for name in [
        "revenue",
        "filed_cos",
        "company_id",
        "basis_rows",
        "rank",
        "threshold",
        "request",
    ] {
        let mut forged = query.clone();
        forged.insert(name.into(), J::string("1"));
        rpc::refused(&rpc::call(&mut s, "ratebase.screen", forged, None), 201);
    }
    for grant in &mut s.rig.fixture.current_rights {
        grant.forms.remove(&DisclosureForm::FreeText);
    }
    s.rig
        .fixture
        .refresh_disclosure(s.rig.fixture.disclosure.epoch() + 1);
    configure(&mut s, vec![current, prior]);
    let hidden = rpc::call(&mut s, "ratebase.screen", query, None);
    rpc::refused(&hidden, 272);
    for key in [
        "carrier_count",
        "rows",
        "ranked_gap_cents",
        "calculation_digest",
    ] {
        assert!(!hidden.envelope.data().contains_key(key));
    }
    assert_eq!(s.rig.node.ledger().all_heads(), heads);
    assert_eq!(s.rig.node.cas().published_roots(), &roots);
}

#[test]
fn explained_mixed_unknown_and_zero_cost_are_never_ranked() {
    for (plans, cos, basis, threshold) in [
        (negotiated("120", 2025), "100", "non_indexed", J::Bool(true)),
        (
            vec![
                planned("fixed", RateBasisKind::Negotiated, Some("20"), 2025),
                planned("indexed", RateBasisKind::Index, Some("100"), 2025),
            ],
            "100",
            "mixed",
            J::Bool(true),
        ),
        (
            vec![planned("indexed", RateBasisKind::Index, Some("100"), 2025)],
            "100",
            "unknown",
            J::Bool(true),
        ),
        (
            vec![planned("indexed", RateBasisKind::Index, Some("120"), 2025)],
            "0",
            "indexed",
            J::Null,
        ),
    ] {
        let mut s = setup(2025, "120", Some(cos), plans);
        rpc::configure(&mut s, true);
        let args = request(&s);
        let result = rpc::call(&mut s, "ratebase.screen", args, None);
        rpc::ok(&result);
        let data = result.envelope.data();
        assert_eq!(data["ranked_count"], J::unsigned(0));
        let J::Array(rows) = &data["rows"] else {
            panic!("missing rows")
        };
        let annual = rows[0].get("current").unwrap();
        assert_eq!(annual.get("basis"), Some(&J::string(basis)));
        assert_eq!(annual.get("above_threshold"), Some(&threshold));
    }
}

#[cfg(unix)]
#[test]
fn installed_agent_reopens_the_ranked_filings_at_one_cut() {
    use fpline_coupon::testlog::{ValidationContext, hash_binary_file, validate_log_bytes};
    use std::{
        fs,
        io::Write,
        os::unix::{
            fs::{DirBuilderExt, OpenOptionsExt},
            net::UnixListener,
        },
        process::{Command, Stdio},
        time::Duration,
    };
    let (mut s, prior, early) = pair();
    let current = s.input.clone();
    configure(&mut s, vec![current, prior]);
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
    let dir = PathBuf::from("/tmp").join(format!(
        "fpl999-{}-{}",
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    fs::DirBuilder::new().mode(0o700).create(&dir).unwrap();
    let uid = fpline_runtime::current_euid().unwrap();
    let cred = s.rig.node.sessions_mut().issue(
        "reader",
        [ServiceRoleCap::PublicRead, ServiceRoleCap::OperatorRead]
            .into_iter()
            .collect(),
        CallerSurface::Service,
        "fplined",
        uid,
    );
    let mut file = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(dir.join("reader"))
        .unwrap();
    writeln!(
        file,
        r#"{{"credential_id":"{}","token":"{}","peer_uid":{}}}"#,
        cred.credential_id, cred.token, uid
    )
    .unwrap();
    drop(file);
    // Opening the service again published an anchor of its own. It answers there when a question names no cut.
    let shown = s.rig.node.dispatch(fpline_service::ServiceRequest {
        credential: cred.clone(),
        peer_uid: uid,
        audience: "fplined".into(),
        verb: "anchor.show".into(),
        args: BTreeMap::new(),
        idempotency_key: None,
    });
    rpc::ok(&shown);
    let served = shown.envelope.anchor().unwrap();
    assert_ne!(served, s.anchor, "the reopened service must have an anchor of its own");
    let socket = UnixListener::bind(dir.join("data")).unwrap();
    socket.set_nonblocking(true).unwrap();
    let log = dir.join("persistence.ndjson");
    let mut ctx = ValidationContext::default();
    let bins = [("fpline", cli.as_path()), ("fplined", daemon)];
    for (name, path) in bins {
        ctx.expected_bin_digests
            .insert(name.into(), hash_binary_file(path).unwrap());
    }
    for (name, path) in [
        ("fixtures", "crates/fpline-service/tests/filing_rev_cos.rs"),
        (
            "filing",
            "crates/fpline-service/tests/filing_rev_cos/filing.rs",
        ),
        (
            "tariff",
            "crates/fpline-service/tests/filing_rev_cos/tariff.rs",
        ),
        (
            "xml",
            "crates/fpline-filing/fuzz/corpus/etariff_xml/synthetic_export.xml",
        ),
        (
            "carrier",
            "crates/fpline-service/tests/filing_rev_cos/persistence.rs",
        ),
        ("client", "tests/e2e/keys_m0_matrix.py"),
        (
            "schema",
            "crates/fpline-cli/catalog/ratebase-screen.schema.json",
        ),
        ("registry", "crates/fpline-cli/catalog/verbs.toml"),
        ("stack_lock", "franken-stack.lock"),
        ("driver", "tests/e2e/bd_999.py"),
        ("script", "tests/e2e/bd-999.sh"),
    ] {
        ctx.expected_inputs
            .insert(name.into(), hash_binary_file(&root.join(path)).unwrap());
    }
    let docs = Command::new(&cli)
        .args(["robot-docs", "--verb", "ratebase.screen.run", "--json"])
        .env_clear()
        .output()
        .unwrap();
    assert!(docs.status.success());
    let contract = dir.join("discovery.json");
    fs::write(&contract, docs.stdout).unwrap();
    ctx.expected_inputs
        .insert("discovery".into(), hash_binary_file(&contract).unwrap());
    let heads = s.rig.node.ledger().all_heads();
    let roots = s.rig.node.cas().published_roots().clone();
    let mut child = Command::new("bash")
        .arg(root.join("tests/e2e/bd-999.sh"))
        .env("FPLINE_BIN", &cli)
        .env("FPLINED_BIN", daemon)
        .env("FPLINE_TESTLOG_OUT", &log)
        .env("PANEL_DIR", &dir)
        .env("PANEL_ANCHOR", served)
        .env("PANEL_EARLY", early)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let start = std::time::Instant::now();
    while child.try_wait().unwrap().is_none() {
        if start.elapsed() > Duration::from_secs(180) {
            let _ = child.kill();
            let _ = child.wait();
            panic!("persistence driver deadline");
        }
        match socket.accept() {
            Ok((stream, _)) => fpline_service::handle_connection_with_timeout(
                &mut s.rig.node,
                stream,
                Duration::from_secs(15),
            )
            .unwrap(),
            Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                std::thread::sleep(Duration::from_millis(5))
            }
            Err(e) => panic!("socket failed: {e}"),
        };
    }
    let output = child.wait_with_output().unwrap();
    assert_eq!(s.rig.node.ledger().all_heads(), heads);
    assert_eq!(s.rig.node.cas().published_roots(), &roots);
    for (name, path) in bins {
        assert_eq!(
            ctx.expected_bin_digests[name],
            hash_binary_file(path).unwrap()
        );
    }
    let raw = fs::read(&log).unwrap();
    let mut cas = fpline_object::CasStore::open(dir.join("evidence")).unwrap();
    let (manifest, _) = cas.put_bytes(&raw).unwrap();
    let restored = cas.get_verified(manifest.root).unwrap().1;
    assert_eq!(raw, restored);
    let report = validate_log_bytes(&restored, &mut ctx);
    assert!(report.valid, "{:?}", report.failures);
    assert!(
        output.status.success(),
        "{log:?} {} {}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    let result = json::parse(&output.stdout).unwrap();
    assert_eq!(
        result.get("log_digest").and_then(J::as_str),
        Some(report.log_digest.as_str())
    );
    assert!(report.trace_digest.is_some());
    assert_eq!(
        result.get("trace_digest").and_then(J::as_str),
        report.trace_digest.as_deref()
    );
    let steps = [
        "run.start",
        "discover",
        "rank",
        "prior",
        "current",
        "one_year",
        "no_vintage",
        "empty",
        "repeat",
        "run.end",
    ];
    assert_eq!(report.counts, (8, 8, 0, 0));
    let records = fpline_formats::testlog::decode(&restored).unwrap();
    assert_eq!(records.len(), steps.len());
    for (record, step) in records.iter().zip(steps) {
        for (key, value) in [("step", step), ("bead", "BD-999"), ("verdict", "PASS")] {
            assert_eq!(record.get(key).and_then(|v| v.as_str()), Some(value));
        }
    }
}
