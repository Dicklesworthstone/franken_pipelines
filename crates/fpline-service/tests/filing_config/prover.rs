//! Real startup parsing and durable epoch fencing; synthetic permissions grant no source.
use super::*;

fn prover_bundle() -> JsonValue {
    let sim = fpline_core::WorldId::parse("sim.wprover.12345678").unwrap();
    let scope = FilingDecisionScope { world: sim.clone(), context: id("CELL-FIL"), principal: id("reader"),
        observation_policy: hash(b"synthetic period reader policy") };
    let mut usage = source_common::Fixture::one().usage;
    usage.form = DisclosureForm::TypedValue;
    for source in usage.sources.values_mut() {
        source.fields.insert(id(fpline_service::prover_measurement::PROVER_MEASUREMENT_FIELD));
    }
    let mut value = bundle(&sim, 1, &Label::public(), &[], &[], &scope, &usage);
    *path(&mut value, &["schema"]) = text("fpline.filing-deployment/17");
    for field in ["return_mappings", "cross_schedule_inputs", "keystone_inputs", "pct_inputs",
        "page520_panels", "rev_cos_inputs", "ceiling_inputs", "workpaper_inputs", "notice_inputs",
        "index_known_answers", "notice_history_known_answers", "forecast_filing_sources",
        "fuel_capture_inputs", "forecast_wngsr_sources"] {
        map(&mut value).insert(field.into(), JsonValue::Array(vec![]));
    }
    let mut reader = path(&mut value, &["readers", "0"]).clone();
    *path(&mut reader, &["scope", "context"]) = text("CELL-MEAS");
    map(&mut value).insert("prover_readers".into(), JsonValue::Array(vec![reader]));
    value
}

#[test]
fn deployment_retains_explicit_measurement_scope_and_registered_tolerance_pin() {
    let value = prover_bundle();
    let parsed = parse(&value);
    let configured = parsed.prover_read_config().expect("explicit Prover binding");
    let tolerances = fpline_registry::Registry::load("tolerances",
        include_str!("../../../../registries/tolerances.toml")).unwrap();
    assert_eq!(configured.tolerance_registry_digest(), tolerances.digest());
    assert_eq!(configured.policy_epoch(), parsed.policy_epoch());
    assert_eq!(configured.policy_digest(), parsed.policy_digest());
    let (filing, prover) = parsed.into_read_configs();
    assert!(prover.is_some());
    drop(filing);

    let mut changed = value.clone();
    *path(&mut changed, &["prover_readers", "0", "purpose"]) = text("period-review");
    assert_ne!(parse(&changed).authorization_digest(), parse(&value).authorization_digest());

    let mut empty = value.clone();
    *path(&mut empty, &["prover_readers"]) = JsonValue::Array(vec![]);
    assert!(parse(&empty).prover_read_config().is_none());
    map(&mut empty).remove("prover_readers");
    *path(&mut empty, &["schema"]) = text("fpline.filing-deployment/16");
    assert!(parse(&empty).prover_read_config().is_none());
    let legacy = parse(&empty).forecast_filing_manifest();
    let current = parse(&value).forecast_filing_manifest();
    assert_eq!(legacy.get("schema"), current.get("schema"));
    assert_eq!(legacy.get("sources"), current.get("sources"));
}

#[test]
fn deployment_never_promotes_filing_scopes_client_amounts_or_unscoped_uses_to_measurements() {
    let value = prover_bundle();
    let mut cases = Vec::new();
    let mut filing_scope = value.clone();
    *path(&mut filing_scope, &["prover_readers", "0", "scope", "context"]) = text("CELL-FIL");
    cases.push(filing_scope);
    let mut raw_use = value.clone();
    *path(&mut raw_use, &["prover_readers", "0", "usage", "form"]) = text("artifact");
    cases.push(raw_use);
    let mut fields = value.clone();
    let JsonValue::Array(sources) = path(&mut fields, &["prover_readers", "0", "usage", "sources"]) else { panic!("source uses"); };
    for source in sources { *path(source, &["fields"]) = JsonValue::Array(vec![]); }
    cases.push(fields);
    let mut amounts = value.clone();
    map(path(&mut amounts, &["prover_readers", "0"])).insert("receipts".into(), JsonValue::unsigned(10_000_000));
    cases.push(amounts);
    let mut duplicate = value.clone();
    let reader = path(&mut duplicate, &["prover_readers", "0"]).clone();
    *path(&mut duplicate, &["prover_readers"]) = JsonValue::Array(vec![reader.clone(), reader]);
    cases.push(duplicate);
    let wrong_world = String::from_utf8(json::encode(&value).unwrap()).unwrap()
        .replace("sim.wprover.12345678", "shp.fixture");
    cases.push(json::parse(wrong_world.as_bytes()).unwrap());
    for invalid in cases {
        assert!(FilingDeploymentConfig::parse(&json::encode(&invalid).unwrap()).is_err());
    }
}

#[cfg(unix)]
#[test]
fn measurement_reader_fence_survives_restart_and_rejects_same_epoch_rebinding() {
    use std::os::unix::fs::DirBuilderExt;
    use std::time::{SystemTime, UNIX_EPOCH};
    let value = prover_bundle();
    let root = std::env::temp_dir().join(format!("fpline-prover-config-{}-{}",
        std::process::id(), SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos()));
    std::fs::DirBuilder::new().mode(0o700).create(&root).unwrap();
    let data = root.join("data");
    let open = || fpline_service::ServiceNode::open(fpline_service::ProcessRole::Daemon,
        &data, fpline_core::WorldId::parse("sim.wprover.12345678").unwrap(), [39; 32], None).unwrap();
    {
        let mut node = open();
        node.install_filing_deployment(parse(&value)).unwrap();
        assert_eq!(node.sessions().policy_epoch(), 1);
    }
    let fence = data.join("ops/filing-config/current.json");
    let original = std::fs::read(&fence).unwrap();
    {
        let mut node = open();
        node.install_filing_deployment(parse(&value)).unwrap();
    }
    assert_eq!(std::fs::read(&fence).unwrap(), original);
    let mut changed = value.clone();
    *path(&mut changed, &["prover_readers", "0", "purpose"]) = text("period-review");
    {
        let mut node = open();
        assert!(node.install_filing_deployment(parse(&changed)).is_err());
    }
    assert_eq!(std::fs::read(&fence).unwrap(), original);
    *path(&mut changed, &["policy", "epoch"]) = JsonValue::unsigned(2);
    {
        let mut node = open();
        node.install_filing_deployment(parse(&changed)).unwrap();
        assert_eq!(node.sessions().policy_epoch(), 2);
    }
    assert_ne!(std::fs::read(&fence).unwrap(), original);
}
