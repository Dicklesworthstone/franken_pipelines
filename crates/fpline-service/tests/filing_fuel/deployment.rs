//! Standalone owner configuration over real captured synthetic filings. These
//! declarations establish no live mapping, source right or oracle qualification.
#![cfg(unix)]
use super::*;
use std::{fs, io::Write, os::unix::fs::OpenOptionsExt};
use fpline_service::{FilingDeploymentConfig,
    filing_config_io::{FilingConfigIoError, load_filing_deployment},
    fuel_inputs::encode_cross_schedule_input};

#[path = "../filing_config_common/mod.rs"]
mod config_common;

fn declaration(input: &CrossScheduleInput) -> JsonValue {
    json::parse(&encode_cross_schedule_input(input).unwrap()).unwrap()
}
fn deployment(rig: &Rig, input: &CrossScheduleInput) -> JsonValue {
    let mut value = config_common::bundle(
        &world(), rig.fixture.disclosure.epoch(), &Label::public(),
        &rig.fixture.entitlements, &rig.fixture.current_rights,
        &rig.scope, &rig.fixture.usage,
    );
    let fields = config_common::map(&mut value);
    fields.insert("schema".into(), JsonValue::string("fpline.filing-deployment/3"));
    fields.insert("return_mappings".into(), JsonValue::Array(vec![]));
    fields.insert("cross_schedule_inputs".into(), JsonValue::Array(vec![declaration(input)]));
    value
}
fn parsed(value: &JsonValue) -> FilingDeploymentConfig {
    FilingDeploymentConfig::parse(&json::encode(value).unwrap()).unwrap()
}
fn owner_file(rig: &Rig, name: &str, value: &JsonValue) -> PathBuf {
    let path = rig.dir.join(name);
    let mut file = fs::OpenOptions::new().create_new(true).write(true).mode(0o600).open(&path).unwrap();
    file.write_all(&json::encode(value).unwrap()).unwrap();
    file.sync_all().unwrap();
    path
}
fn install(node: &mut ServiceNode, value: &JsonValue) {
    let config = parsed(value);
    let epoch = config.policy_epoch();
    node.install_filing_deployment(config).unwrap();
    assert_eq!(node.sessions().policy_epoch(), epoch);
}
fn fence(dir: &Path) -> PathBuf { dir.join("ops").join("filing-config").join("current.json") }
fn daemon_restart(rig: Rig, install_owner: impl FnOnce(&mut ServiceNode)) -> Rig {
    let Rig { dir, node, fixture, plan, scope, clock, .. } = rig;
    drop(node);
    let mut node = ServiceNode::open_with_clock(
        ProcessRole::Daemon, &dir, world(), [72; 32], None, Box::new(clock.clone()),
    ).unwrap();
    install_owner(&mut node);
    let credential = node.sessions_mut().issue(
        "reader", BTreeSet::from([ServiceRoleCap::PublicRead, ServiceRoleCap::OperatorRead]),
        CallerSurface::Service, "fplined", 501,
    );
    Rig { dir, node, fixture, plan, scope, clock, credential }
}

#[test]
fn owner_file_restores_real_fuel_arithmetic_after_daemon_restart_without_domain_writes() {
    let (rig, input, anchor) = setup(false, None);
    let owner = deployment(&rig, &input);
    let owner_path = owner_file(&rig, "fuel-owner.json", &owner);
    let mut rig = daemon_restart(rig, |node| {
        node.install_filing_deployment(load_filing_deployment(&owner_path).unwrap()).unwrap();
    });
    let heads = rig.node.ledger().all_heads();
    let roots = rig.node.cas().published_roots().clone();
    let fence_bytes = fs::read(fence(&rig.dir)).unwrap();
    let first = call(&mut rig, "ratebase.screen", args(&anchor), None); ok(&first);
    let data = first.envelope.data();
    assert_eq!(data["declaration_digest"], JsonValue::string(input.fingerprint().unwrap().to_hex()));
    assert_eq!(data["mapping_authority"], JsonValue::string("owner-declared"));
    assert_eq!(data["assured"], JsonValue::Bool(false));
    assert_eq!(array(&data["filing_inputs"]).len(), 10);
    let case = &array(&data["cases"])[0];
    let station = case.get("station_fuel").unwrap();
    assert_eq!(station.get("raw_station_sum_dth_exact"), Some(&JsonValue::string("600/1")));
    assert_eq!(station.get("adjusted_station_sum_dth_exact"), Some(&JsonValue::string("300/1")));
    let quarters = &array(case.get("annual_quarters").unwrap())[0];
    assert_eq!(quarters.get("result").unwrap().get("quarter_sum_dth_exact"), Some(&JsonValue::string("300/1")));
    assert_eq!(rig.node.ledger().all_heads(), heads);
    assert_eq!(rig.node.cas().published_roots(), &roots);

    let mut rig = daemon_restart(rig, |node| {
        node.install_filing_deployment(load_filing_deployment(&owner_path).unwrap()).unwrap();
    });
    let repeated = call(&mut rig, "ratebase.screen", args(&anchor), None); ok(&repeated);
    assert_eq!(repeated.envelope.data(), first.envelope.data());
    assert_eq!(rig.node.ledger().all_heads(), heads);
    assert_eq!(rig.node.cas().published_roots(), &roots);
    assert_eq!(fs::read(fence(&rig.dir)).unwrap(), fence_bytes);
}

#[test]
fn declaration_substitution_needs_a_new_epoch_and_current_revocation_hides_reopened_sources() {
    let (rig, input, anchor) = setup(false, None);
    let owner = deployment(&rig, &input);
    let epoch = parsed(&owner).policy_epoch();
    let mut rig = daemon_restart(rig, |node| install(node, &owner));
    ok(&call(&mut rig, "ratebase.screen", args(&anchor), None));
    let fence_path = fence(&rig.dir);
    let fence_bytes = fs::read(&fence_path).unwrap();

    let mut changed_input = input.clone();
    let StationRowRole::DeclaredSubtotal(citation) = &mut changed_input.snapshot.cases[0]
        .station_fuel.as_mut().unwrap().stations[2].role else { panic!("synthetic subtotal"); };
    citation.locator.push_str("; revised owner interpretation");
    let substituted = deployment(&rig, &changed_input);
    assert_eq!(parsed(&substituted).policy_digest(), parsed(&owner).policy_digest());
    assert_ne!(parsed(&substituted).authorization_digest(), parsed(&owner).authorization_digest());
    let mut rig = daemon_restart(rig, |node| {
        let heads = node.ledger().all_heads();
        let roots = node.cas().published_roots().clone();
        let before_epoch = node.sessions().policy_epoch();
        assert!(matches!(node.install_filing_deployment(parsed(&substituted)),
            Err(FilingConfigIoError::Fence(message)) if message.contains("within an epoch")));
        assert_eq!(node.sessions().policy_epoch(), before_epoch);
        assert_eq!(node.ledger().all_heads(), heads);
        assert_eq!(node.cas().published_roots(), &roots);
        assert_eq!(fs::read(&fence_path).unwrap(), fence_bytes);
        install(node, &owner);
    });
    ok(&call(&mut rig, "ratebase.screen", args(&anchor), None));
    let previous_credential = rig.credential.clone();

    let mut revoked = owner.clone();
    *config_common::path(&mut revoked, &["policy", "epoch"]) = JsonValue::unsigned(epoch + 1);
    let JsonValue::Array(grants) = config_common::path(&mut revoked, &["policy", "rights"]) else {
        panic!("synthetic rights array");
    };
    let before = grants.len();
    let source = sha(TOLERANCE).to_hex();
    grants.retain(|grant| grant.get("source").unwrap().get("source").unwrap().as_str() != Some(source.as_str()));
    assert!(grants.len() < before);
    let mut rig = daemon_restart(rig, |node| install(node, &revoked));
    assert!(rig.node.sessions().authenticate(&previous_credential, 501, "fplined").is_err());
    let heads = rig.node.ledger().all_heads();
    let roots = rig.node.cas().published_roots().clone();
    hidden(&call(&mut rig, "ratebase.screen", args(&anchor), None));
    assert_eq!(rig.node.ledger().all_heads(), heads);
    assert_eq!(rig.node.cas().published_roots(), &roots);
    let mut rig = daemon_restart(rig, |node| install(node, &revoked));
    hidden(&call(&mut rig, "ratebase.screen", args(&anchor), None));
    assert_eq!(rig.node.ledger().all_heads(), heads);
    assert_eq!(rig.node.cas().published_roots(), &roots);
}

#[test]
fn startup_rejects_ambiguous_unbound_or_modified_declarations() {
    let (rig, input, _) = setup(false, None);
    let value = deployment(&rig, &input);
    parsed(&value);
    let mut duplicate = value.clone();
    *config_common::path(&mut duplicate, &["cross_schedule_inputs"]) =
        JsonValue::Array(vec![declaration(&input), declaration(&input)]);
    assert!(FilingDeploymentConfig::parse(&json::encode(&duplicate).unwrap()).is_err());
    let mut unbound = value.clone();
    *config_common::path(&mut unbound, &["readers"]) = JsonValue::Array(vec![]);
    assert!(FilingDeploymentConfig::parse(&json::encode(&unbound).unwrap()).is_err());
    let mut modified = value.clone();
    config_common::map(config_common::path(&mut modified, &["cross_schedule_inputs", "0"]))
        .insert("station_sum_dth".into(), JsonValue::unsigned(300));
    assert!(FilingDeploymentConfig::parse(&json::encode(&modified).unwrap()).is_err());
    let mut missing = value.clone();
    config_common::map(&mut missing).remove("cross_schedule_inputs");
    assert!(FilingDeploymentConfig::parse(&json::encode(&missing).unwrap()).is_err());
    let mut legacy = value;
    *config_common::path(&mut legacy, &["schema"]) = JsonValue::string("fpline.filing-deployment/2");
    assert!(FilingDeploymentConfig::parse(&json::encode(&legacy).unwrap()).is_err());
}
