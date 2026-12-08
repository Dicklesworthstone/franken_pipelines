//! Standalone daemon regression over real captured and admitted synthetic ROR
//! sources. These fixtures do not claim live FERC mappings or source authority.
#![cfg(unix)]
use super::*;
use fpline_service::{FilingDeploymentConfig, filing_config_io::FilingConfigIoError};

#[path = "../filing_config_common/mod.rs"]
mod config_common;

fn deployment(rig: &Rig, commit: &ReturnPopulationCommit) -> JsonValue {
    let selector = population_selector(rig, commit);
    let mut value = config_common::bundle(
        &world(), rig.fixture.disclosure.epoch(), &Label::public(),
        &rig.fixture.entitlements, &rig.fixture.current_rights,
        &rig.scope, &rig.fixture.usage,
    );
    let fields = config_common::map(&mut value);
    fields.insert("schema".into(), JsonValue::string("fpline.filing-deployment/2"));
    fields.insert("return_mappings".into(), JsonValue::Array(vec![config_common::object([
        ("reader", JsonValue::string("reader")),
        ("calendar_year", JsonValue::Number(selector.calendar_year.to_string())),
        ("mapping", config_common::object([
            ("context", JsonValue::string(selector.mapping.context.as_str())),
            ("seq", JsonValue::unsigned(selector.mapping.seq)),
            ("digest", JsonValue::string(selector.mapping.digest.to_hex())),
        ])),
        ("sender_taint", config_common::label(&selector.sender_taint)),
    ])]));
    value
}
fn parsed(value: &JsonValue) -> FilingDeploymentConfig {
    FilingDeploymentConfig::parse(&json::encode(value).unwrap()).unwrap()
}
fn install(node: &mut ServiceNode, value: &JsonValue) {
    let config = parsed(value);
    let epoch = config.policy_epoch();
    node.install_filing_deployment(config).unwrap();
    assert_eq!(node.sessions().policy_epoch(), epoch);
}
fn fence(dir: &Path) -> PathBuf {
    dir.join("ops").join("filing-config").join("current.json")
}
fn daemon_restart(rig: Rig, install_owner: impl FnOnce(&mut ServiceNode)) -> Rig {
    let Rig { dir, node, fixture, plan, scope, clock, .. } = rig;
    drop(node);
    let mut node = ServiceNode::open_with_clock(
        ProcessRole::Daemon, &dir, world(), [72; 32], None, Box::new(clock.clone()),
    ).unwrap();
    // This is the standalone startup order: install owner authority under the
    // ledger lifetime lock, then issue the first authenticated read credential.
    install_owner(&mut node);
    let credential = node.sessions_mut().issue(
        "reader", BTreeSet::from([ServiceRoleCap::PublicRead, ServiceRoleCap::OperatorRead]),
        CallerSurface::Service, "fplined", 501,
    );
    Rig { dir, node, fixture, plan, scope, clock, credential }
}

#[test]
fn version_two_daemon_restores_the_full_durable_population_and_repeats_after_restart_without_writes() {
    let middle = Filing::new("C000101", VALUES, None, -20, FilingVintage::OriginallyFiled);
    let mut values = VALUES;
    values[0] = "5000000";
    let low = Filing::new("C000102", values, None, -20, FilingVintage::OriginallyFiled);
    values[0] = "20000000";
    let high = Filing::new("C000103", values, None, -20, FilingVintage::OriginallyFiled);
    let filings = [&middle, &low, &high];
    let (mut rig, inputs, population, _) = setup(&filings);
    let capture = capture_population(&mut rig, &population, 600);
    let committed = admit_population(&mut rig, &inputs, &capture, "synthetic-daemon-population");
    rig.time(650);
    let owner = deployment(&rig, &committed);
    let mut rig = daemon_restart(rig, |node| install(node, &owner));
    let heads = rig.node.ledger().all_heads();
    let roots = rig.node.cas().published_roots().clone();
    let fence_bytes = fs::read(fence(&rig.dir)).unwrap();

    let first = run(&mut rig, &middle.cid, &committed.anchor);
    ok(&first);
    let data = first.envelope.data();
    assert_eq!(data["min_return_exact"], JsonValue::string("1/11"));
    assert_eq!(data["max_return_exact"], JsonValue::string("1/10"));
    assert_eq!(data["c2_return_exact"], JsonValue::string("5/53"));
    assert_eq!(data["population_n"], JsonValue::unsigned(3));
    assert_eq!(data["source_evidence_schema"], JsonValue::string("fpline.ror-source/1"));
    assert_eq!(data["population_declaration_digest"], JsonValue::string(population.mapping.fingerprint().to_hex()));
    assert_eq!(data["population_archive_digest"], JsonValue::string(hash(capture.source.bytes()).to_hex()));
    assert_eq!(data["population_admission_input_digest"], JsonValue::string(committed.receipt.input_digest.to_hex()));
    let admission = config_common::object([
        ("context", JsonValue::string(ContextId::CellFil.as_str())),
        ("seq", JsonValue::unsigned(committed.receipt.committed.seq)),
        ("digest", JsonValue::string(committed.receipt.committed.digest.to_hex())),
    ]);
    assert_eq!(data["mapping_admission"], admission);
    assert!(array(&data["evidence_refs"]).contains(&admission));
    let declared = population.mapping.spec();
    assert_eq!(data["population_declaration_cut"].get("anchor"),
        Some(&JsonValue::string(declared.cut.anchor().as_str())));
    assert_eq!(data["population_declaration_cut"].get("cell_fil_seq"),
        Some(&JsonValue::unsigned(declared.cut.sequence())));
    assert_eq!(data["population_declaration_cut"].get("decision_unix_seconds"),
        Some(&JsonValue::Number(declared.cut.at().unix_seconds().to_string())));
    for (name, card) in ["C1", "C2", "C3"].into_iter().zip(&declared.cards) {
        assert_eq!(data["population_declaration_cards"].get(name),
            Some(&JsonValue::string(card.fingerprint().unwrap().to_hex())));
    }
    assert_ne!(data["mapping_digest"], data["population_declaration_digest"],
        "the served cut and real durable admission have their own mapping identity");
    let expected: BTreeSet<_> = filings.iter().flat_map(|filing|
        filing.facts.iter().map(|fact| fact.fact().id().as_str().to_owned())).collect();
    let actual: BTreeSet<_> = array(&data["filing_inputs"]).iter().map(|fact|
        fact.get("fact_id").unwrap().as_str().unwrap().to_owned()).collect();
    assert_eq!(actual, expected);
    assert_eq!(array(&data["filing_inputs"]).len(), 21);

    let mut ranked = args(&high.cid, &committed.anchor);
    ranked.insert("rank".into(), JsonValue::Bool(true));
    let ranked = call(&mut rig, "ratebase.screen", ranked, None);
    ok(&ranked);
    assert_eq!(ranked.envelope.data()["rank"].get("C1").unwrap().get("best_position"),
        Some(&JsonValue::unsigned(1)));
    assert_eq!(rig.node.ledger().all_heads(), heads);
    assert_eq!(rig.node.cas().published_roots(), &roots);

    let mut rig = daemon_restart(rig, |node| install(node, &owner));
    let repeated = run(&mut rig, &middle.cid, &committed.anchor);
    ok(&repeated);
    assert_eq!(repeated.envelope.data(), first.envelope.data());
    assert_eq!(rig.node.ledger().all_heads(), heads);
    assert_eq!(rig.node.cas().published_roots(), &roots);
    assert_eq!(fs::read(fence(&rig.dir)).unwrap(), fence_bytes);
}

#[test]
fn daemon_fences_same_epoch_population_substitution_and_applies_current_source_revocation_after_restart() {
    let filing = Filing::new("C000101", VALUES, None, -20, FilingVintage::OriginallyFiled);
    let (mut rig, inputs, population, _) = setup(&[&filing]);
    let capture = capture_population(&mut rig, &population, 600);
    let committed = admit_population(&mut rig, &inputs, &capture, "synthetic-fenced-population");
    rig.time(650);
    let owner = deployment(&rig, &committed);
    let epoch = parsed(&owner).policy_epoch();
    let mut rig = daemon_restart(rig, |node| install(node, &owner));
    ok(&run(&mut rig, &filing.cid, &committed.anchor));
    let fence_path = fence(&rig.dir);
    let fence_bytes = fs::read(&fence_path).unwrap();

    let mut substituted = owner.clone();
    *config_common::path(&mut substituted, &["return_mappings", "0", "mapping", "digest"]) =
        JsonValue::string(hash(b"synthetic different population selector").to_hex());
    assert_eq!(parsed(&substituted).policy_digest(), parsed(&owner).policy_digest());
    assert_ne!(parsed(&substituted).authorization_digest(), parsed(&owner).authorization_digest());
    let mut rig = daemon_restart(rig, |node| {
        let prior_session_epoch = node.sessions().policy_epoch();
        let heads = node.ledger().all_heads();
        let roots = node.cas().published_roots().clone();
        let error = node.install_filing_deployment(parsed(&substituted)).unwrap_err();
        assert!(matches!(error, FilingConfigIoError::Fence(message) if message.contains("within an epoch")));
        assert_eq!(node.sessions().policy_epoch(), prior_session_epoch);
        assert_eq!(node.ledger().all_heads(), heads);
        assert_eq!(node.cas().published_roots(), &roots);
        assert_eq!(fs::read(&fence_path).unwrap(), fence_bytes);
        // A failed substitution must leave startup eligible for the unchanged
        // explicit owner bundle, still before the helper issues a credential.
        install(node, &owner);
    });
    ok(&run(&mut rig, &filing.cid, &committed.anchor));
    let old_credential = rig.credential.clone();

    let mut revoked = owner.clone();
    *config_common::path(&mut revoked, &["policy", "epoch"]) = JsonValue::unsigned(epoch + 1);
    let JsonValue::Array(grants) = config_common::path(&mut revoked, &["policy", "rights"]) else {
        panic!("synthetic rights array required");
    };
    let prior_count = grants.len();
    let review_source = sha(REVIEW).to_hex();
    grants.retain(|grant| grant.get("source").unwrap().get("source").unwrap().as_str()
        != Some(review_source.as_str()));
    assert!(grants.len() < prior_count, "the synthetic review source must actually lose its grants");
    let mut rig = daemon_restart(rig, |node| install(node, &revoked));
    assert_eq!(rig.node.sessions().policy_epoch(), epoch + 1);
    assert!(rig.node.sessions().authenticate(&old_credential, 501, "fplined").is_err());
    let heads = rig.node.ledger().all_heads();
    let roots = rig.node.cas().published_roots().clone();
    let denied = run(&mut rig, &filing.cid, &committed.anchor);
    hidden(&denied);
    for key in ["mapping_admission", "population_declaration_digest", "population_archive_digest", "population_declaration_cut"] {
        assert!(!denied.envelope.data().contains_key(key), "denied population disclosed {key}");
    }
    assert_eq!(rig.node.ledger().all_heads(), heads);
    assert_eq!(rig.node.cas().published_roots(), &roots);
    assert_ne!(fs::read(&fence_path).unwrap(), fence_bytes);

    let mut rig = daemon_restart(rig, |node| install(node, &revoked));
    hidden(&run(&mut rig, &filing.cid, &committed.anchor));
    assert_eq!(rig.node.ledger().all_heads(), heads);
    assert_eq!(rig.node.cas().published_roots(), &roots);
}
