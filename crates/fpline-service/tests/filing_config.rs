//! Explicit owner configuration over real retained synthetic filings. No test
//! source, entitlement, unit citation or clock evidence is live qualification.
#![cfg(feature = "m0")]
#[path = "../../fpline-claim/tests/common/mod.rs"] mod common;
#[path = "../../fpline-claim/tests/records_common/mod.rs"] mod records_common;
#[path = "../../fpline-harvest/tests/source_common/mod.rs"] mod source_common;
#[path = "filing_config/wngsr.rs"] mod wngsr;
mod filing_rpc_common;
mod filing_config_common;

use std::collections::{BTreeMap, BTreeSet};
use fpline_claim::*;
use fpline_core::{Digest, hash::hash};
use fpline_envelope::{ExitCode, JsonValue, json};
use fpline_service::{ServiceRequest, filing_config::{FilingDeploymentConfig, MAX_FILING_CONFIG_BYTES}};
use fpline_time::{AvailabilityTime, TimeInterval};
use filing_config_common::{bundle, map, object, path, text};
use filing_rpc_common::{Filing, Rig, filing};
use source_common::{at, id, world};

fn parse(value: &JsonValue) -> FilingDeploymentConfig {
    FilingDeploymentConfig::parse(&json::encode(value).unwrap()).unwrap()
}
fn configuration(rig: &Rig) -> JsonValue {
    bundle(&world(), rig.fixture.disclosure.epoch(), &Label::public(),
        &rig.fixture.entitlements, &rig.fixture.current_rights, &rig.scope, &rig.fixture.usage)
}
fn install(rig: &mut Rig, value: &JsonValue) {
    rig.node.configure_filing_reads(parse(value).into_read_config()).unwrap();
}
fn get(rig: &mut Rig, filing: &Filing, anchor: &str) -> fpline_service::ServiceReply {
    rig.node.dispatch(ServiceRequest {
        credential: rig.credential.clone(), peer_uid: 501, audience: "fplined".into(),
        verb: "filing.get".into(), idempotency_key: None,
        args: BTreeMap::from([
            ("fact_id".into(), text(filing.extracted.fact().id().as_str())),
            ("as_of".into(), text(anchor)),
        ]),
    })
}
fn minimal() -> JsonValue {
    let scope = FilingDecisionScope { world: world(), context: id("CELL-FIL"), principal: id("reader"),
        observation_policy: hash(b"synthetic frozen observation policy") };
    let fixture = source_common::Fixture::one();
    bundle(&world(), 1, &Label::public(), &[], &fixture.current_rights, &scope, &fixture.usage)
}

#[test]
fn installed_bases_drive_cited_exact_conversions_only_for_authorized_readers() {
    use fpline_service::{CallerSurface, ServiceRoleCap, SessionCredential};
    const US: &str = "BASE-US-1473-60F-DRY";
    const CA: &str = "BASE-CA-101325-15C";
    const LIST: &str = "units.basis.list";
    const RUN: &str = "units.conversion.run";
    let filing = filing("0012.500", FilingVintage::OriginallyFiled, -20, "v1", None);
    let mut rig = Rig::new(&[&filing]);
    for grant in &mut rig.fixture.current_rights {
        grant.validity = TimeInterval::new(at(-100), at(101)).unwrap();
    }
    rig.fixture.refresh_disclosure(2);
    let mut config = configuration(&rig);
    *path(&mut config, &["registry", "bindings"]) = JsonValue::Array(
        [(US, "Mcf"), (CA, "10^3m3"), ("BTU-IT", "Dth"), ("SI", "GJ")].into_iter()
            .map(|(basis, unit)| object([("basis", text(basis)), ("unit", text(unit))])).collect(),
    );
    let roles = BTreeSet::from([ServiceRoleCap::PublicRead, ServiceRoleCap::OperatorRead]);
    let mut issue = |principal: &str, roles| rig.node.sessions_mut().issue(
        principal, roles, CallerSurface::InteractiveHuman, "fplined", 501,
    );
    let public = issue("reader", BTreeSet::from([ServiceRoleCap::PublicRead]));
    let other = issue("unconfigured", roles.clone());
    let reader = issue("reader", roles);
    let request = |credential: &SessionCredential, verb: &str, args| ServiceRequest {
        credential: credential.clone(), peer_uid: 501, audience: "fplined".into(),
        verb: verb.into(), idempotency_key: None, args,
    };
    let list = BTreeMap::from([
        ("registered".into(), JsonValue::Bool(true)), ("kind".into(), text("std_gas_volume")),
        ("tariff".into(), text("TRF-SYNTHETIC-US")),
    ]);
    let rebase = BTreeMap::from([
        ("value".into(), text("1000.000")), ("from".into(), text("Mcf")), ("to".into(), text("10^3m3")),
        ("from_basis".into(), text(US)), ("to_basis".into(), text(CA)), ("ideal".into(), JsonValue::Bool(true)),
    ]);
    let absent = rig.node.dispatch(request(&reader, LIST, list.clone()));
    assert_eq!(absent.envelope.refusal().unwrap().code(), 270);
    install(&mut rig, &config);
    let before = rig.node.ledger().all_heads();
    let assert_hidden = |reply: &fpline_service::ServiceReply| {
        assert_eq!(reply.exit, ExitCode::Authorization, "{}", reply.human);
        assert_eq!(reply.envelope.refusal().unwrap().code(), 306, "{}", reply.human);
        assert_eq!(reply.envelope.data(),
            &BTreeMap::from([("untrusted".into(), JsonValue::Array(Vec::new()))]));
        let wire = String::from_utf8(reply.envelope.encode_line().unwrap()).unwrap();
        for private in [US, CA, "TRF-SYNTHETIC", "fixture:source.txt", "691b185de65aa938"] {
            assert!(!wire.contains(private) && !reply.human.contains(private));
        }
    };
    for credential in [&public, &other] {
        for (verb, args) in [(LIST, &list), (RUN, &rebase)] {
            let rejected = rig.node.dispatch(request(credential, verb, args.clone()));
            assert_hidden(&rejected);
        }
    }
    let listed = rig.node.dispatch(request(&reader, LIST, list.clone()));
    assert_eq!(listed.exit, ExitCode::Ok, "{}", listed.human);
    assert!(listed.human.contains(US) && !listed.human.contains(CA));
    let JsonValue::Array(rows) = &listed.envelope.data()["bases"] else { panic!("missing bases") };
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].get("basis"), Some(&text(US)));
    let source = rows[0].get("source").unwrap();
    assert_eq!(source.get("reference"), Some(&text("TRF-SYNTHETIC-US")));
    assert_eq!(source.get("origin"), Some(&text("synthetic")));
    assert_eq!(source.get("algorithm"), Some(&text("sha256")));
    let btu = rig.node.dispatch(request(&reader, LIST, BTreeMap::from([("basis".into(), text("BTU-IT"))])));
    let JsonValue::Array(definitions) = &btu.envelope.data()["bases"] else { panic!("missing energy definitions") };
    assert_eq!(definitions.len(), 1);
    assert_eq!(definitions[0].get("btu"), Some(&text("IT")));
    assert_eq!(source.get("digest"), Some(&text("691b185de65aa938171f1689a4ae223132a554c7dc79390c54dc756073f12323")));
    let mut absent = list.clone();
    absent.insert("tariff".into(), text("TRF-UNKNOWN"));
    let absent = rig.node.dispatch(request(&reader, LIST, absent));
    assert_eq!(absent.envelope.refusal().unwrap().code(), 184);

    let reply = rig.node.dispatch(request(&reader, RUN, rebase.clone()));
    assert_eq!(reply.exit, ExitCode::Ok, "{}", reply.human);
    let data = reply.envelope.data();
    // Independently reduced from 1000 Mcf × 28.316846592 × P_us/P_ca × T_ca/T_us ÷ 1000.
    assert_eq!(data["result_numerator"], text("110983515677091737911539"));
    assert_eq!(data["result_denominator"], text("3917824609375000000000"));
    assert_eq!(data["source_scale"], JsonValue::unsigned(3));
    assert_eq!(data["rounding_rule"], JsonValue::Null);
    assert_eq!(data["evidence_cap"], text("modelled_uncalibrated"));
    assert_eq!(data["same_base_assumed"], JsonValue::Bool(false));
    let JsonValue::Array(factors) = &data["factors"] else { panic!("missing cited factors") };
    assert_eq!(factors.len(), 6);
    assert_eq!(factors[1].get("source"), Some(source));
    assert_eq!(factors[2].get("source").and_then(|s| s.get("reference")), Some(&text("TRF-SYNTHETIC-CA")));
    let replay = rig.node.dispatch(request(&reader, RUN, rebase.clone()));
    assert_eq!(replay.envelope.data(), data);
    for (key, value, code) in [
        ("from", text("10^3m3"), 180), ("ideal", JsonValue::Bool(false), 180),
        ("from_basis", text("BASE-MISSING"), 184), ("same_base", JsonValue::Bool(true), 201),
        ("factor", text("1"), 184), ("from", text("psig"), 183),
    ] {
        let mut invalid = rebase.clone();
        invalid.insert(key.into(), value);
        let reply = rig.node.dispatch(request(&reader, RUN, invalid));
        assert_eq!(reply.envelope.refusal().unwrap().code(), code, "{key} {}", reply.human);
    }
    let mut missing = rebase.clone();
    missing.remove("to_basis");
    let reply = rig.node.dispatch(request(&reader, RUN, missing));
    assert_eq!(reply.envelope.refusal().unwrap().code(), 201);
    let mut energy = rebase.clone();
    energy.remove("ideal");
    energy.insert("to".into(), text("GJ"));
    energy.insert("to_basis".into(), text("SI"));
    let reply = rig.node.dispatch(request(&reader, RUN, energy.clone()));
    assert_eq!(reply.envelope.refusal().unwrap().code(), 181);
    energy.insert("from".into(), text("Dth"));
    energy.insert("from_basis".into(), text("BTU-IT"));
    energy.insert("value".into(), text("1"));
    let reply = rig.node.dispatch(request(&reader, RUN, energy));
    assert_eq!(reply.exit, ExitCode::Ok, "{}", reply.human);
    assert_eq!(reply.envelope.data()["exact_decimal"], text("1.05505585262"));
    assert_eq!(reply.envelope.data()["evidence_cap"], text("exact_definition"));
    rig.set_time(101);
    for (verb, args) in [(LIST, list), (RUN, rebase)] {
        let expired = rig.node.dispatch(request(&reader, verb, args));
        assert_hidden(&expired);
    }
    assert_eq!(rig.node.ledger().all_heads(), before);
}

#[test]
fn owner_bundle_restores_typed_filing_reads_with_current_rights_and_service_time() {
    let filing = filing("0012.500", FilingVintage::OriginallyFiled, -20, "v1", None);
    let mut rig = Rig::new(&[&filing]);
    let (raw, witness) = rig.input(&filing, 0);
    let committed = rig.admit(&filing, &raw, &witness, "configured-filing", 100,
        AvailabilityTime::at(at(20)), None);
    let value = configuration(&rig);
    let parsed = parse(&value);
    assert_eq!(parsed.world(), &world());
    assert_eq!(parsed.policy_epoch(), rig.fixture.disclosure.epoch());
    assert_eq!(parsed.policy_digest(), rig.fixture.disclosure.digest(), "every grant coordinate is retained");
    let expected_bases = fpline_registry::Registry::load("fixture", include_str!(
        "../../../fixtures/golden/registry/bases/input.toml")).unwrap();
    assert_eq!(parsed.bases_epoch(), expected_bases.epoch());
    assert_eq!(parsed.bases_digest(), expected_bases.digest());
    rig = rig.reopen();
    assert_ne!(get(&mut rig, &filing, &committed.anchor).exit, ExitCode::Ok);
    let before = rig.node.ledger().all_heads();
    rig.node.configure_filing_reads(parsed.into_read_config()).unwrap();
    let reply = get(&mut rig, &filing, &committed.anchor);
    assert_eq!(reply.exit, ExitCode::Ok, "{}", reply.human);
    assert_eq!(reply.envelope.data()["raw_token"].as_str(), Some("0012.500"));
    assert_eq!(reply.envelope.data()["value"].get("unit").and_then(JsonValue::as_str), Some("Dth"));
    assert_eq!(rig.node.ledger().all_heads(), before, "loading and reading do not admit source records");

    // Keep the old requested anchor fixed. Grant expiry follows the service's
    // current clock and cannot be moved back by a configuration timestamp.
    for grant in &mut rig.fixture.current_rights {
        grant.validity = TimeInterval::new(at(-100), at(101)).unwrap();
    }
    rig.fixture.refresh_disclosure(2);
    let expiring = configuration(&rig);
    install(&mut rig, &expiring);
    assert_eq!(get(&mut rig, &filing, &committed.anchor).exit, ExitCode::Ok);
    rig.set_time(101);
    let denied = get(&mut rig, &filing, &committed.anchor);
    assert_ne!(denied.exit, ExitCode::Ok);
    assert!(!denied.envelope.data().contains_key("raw_token"));
    assert!(rig.node.configure_filing_reads(parse(&value).into_read_config()).is_err(), "policy rollback fails closed");

    rig.fixture.current_rights.clear();
    rig.fixture.refresh_disclosure(3);
    let revoked = configuration(&rig);
    install(&mut rig, &revoked);
    rig = rig.reopen();
    install(&mut rig, &revoked);
    assert_ne!(get(&mut rig, &filing, &committed.anchor).exit, ExitCode::Ok);
}

#[test]
fn complete_policy_schema_preserves_every_restriction_recipient_form_and_rights_dimension() {
    let mut fixture = source_common::Fixture::one();
    let restrictions = Label::new([
        Restriction::Internal, Restriction::ShipperConfidential(id("shipper")), Restriction::NonPublicTf,
        Restriction::OperatorConfidential(id("operator")), Restriction::Ceii(id("analysis")),
        Restriction::Ssi, Restriction::Restricted(id("compartment")),
    ]).unwrap();
    fixture.entitlements = [EntitlementAccess::Content, EntitlementAccess::Existence].into_iter().enumerate()
        .map(|(index, access)| EntitlementGrant {
            id: id(&format!("synthetic-entitlement-{index}")), principal: id("reader"), world: world(),
            compartments: restrictions.clone(), purposes: BTreeSet::from([id("analysis")]), access,
            validity: TimeInterval::new(at(-50), at(50)).unwrap(),
        }).collect();
    for grant in &mut fixture.current_rights {
        grant.recipients.insert(Recipient::Public);
        grant.venues.extend([DisclosureVenue::External(id("provider")), DisclosureVenue::Public(id("publication"))]);
        grant.forms.extend([
            DisclosureForm::TypedValue, DisclosureForm::FreeText, DisclosureForm::Artifact, DisclosureForm::Identifier,
            DisclosureForm::JobMetadata, DisclosureForm::Receipt, DisclosureForm::Log, DisclosureForm::WorldChallenge,
            DisclosureForm::PublicLeaderboard, DisclosureForm::PublicReplay, DisclosureForm::RobotDocs,
            DisclosureForm::UnnamedPublication,
        ]);
        grant.fields.insert(id("private-field"));
        grant.byte_objects.insert(hash(b"synthetic source byte object"));
        grant.reconstruction_inputs.insert(hash(b"synthetic reconstruction input"));
        grant.required_conditions.insert(id("attribution"));
    }
    let expected = DisclosurePolicy::new(7, vec![(world(), restrictions.clone())],
        fixture.entitlements.clone(), fixture.current_rights.clone()).unwrap();
    let scope = FilingDecisionScope { world: world(), context: id("CELL-FIL"), principal: id("reader"),
        observation_policy: hash(b"synthetic observed scope") };
    let value = bundle(&world(), 7, &restrictions, &fixture.entitlements,
        &fixture.current_rights, &scope, &fixture.usage);
    assert_eq!(parse(&value).policy_digest(), expected.digest());
}

#[test]
fn explicit_unit_bindings_are_pinned_and_canonical_registry_validation_is_reused() {
    let value = minimal();
    let parsed = parse(&value);
    let mut changed = value.clone();
    *path(&mut changed, &["registry", "bindings", "0", "unit"]) = text("MMBtu");
    let changed = parse(&changed);
    assert_eq!(parsed.bases_digest(), changed.bases_digest());
    assert_ne!(parsed.registry_digest(), changed.registry_digest(), "unit assignments are part of the fence");

    let mut missing = value.clone();
    *path(&mut missing, &["registry", "bindings", "0", "basis"]) = text("BASE-NOT-DECLARED");
    assert!(FilingDeploymentConfig::parse(&json::encode(&missing).unwrap()).is_err());
    let mut wrong_unit = value.clone();
    *path(&mut wrong_unit, &["registry", "bindings", "0", "unit"]) = text("Mcf");
    assert!(FilingDeploymentConfig::parse(&json::encode(&wrong_unit).unwrap()).is_err());
    let mut duplicate = value.clone();
    let binding = path(&mut duplicate, &["registry", "bindings", "0"]).clone();
    *path(&mut duplicate, &["registry", "bindings"]) = JsonValue::Array(vec![binding.clone(), binding]);
    assert!(FilingDeploymentConfig::parse(&json::encode(&duplicate).unwrap()).is_err());
    let mut invalid_registry = value;
    let document = path(&mut invalid_registry, &["registry", "bases_toml"]).as_str().unwrap()
        .replace("epoch = 1", "epoch = 0");
    *path(&mut invalid_registry, &["registry", "bases_toml"]) = text(document);
    assert!(FilingDeploymentConfig::parse(&json::encode(&invalid_registry).unwrap()).is_err());
}

#[test]
fn malformed_authority_coordinates_and_ambiguous_sets_fail_before_installation() {
    let value = minimal();
    for (coordinate, replacement) in [
        (vec!["schema"], text("fpline.filing-deployment/999")),
        (vec!["policy", "epoch"], JsonValue::unsigned(0)),
        (vec!["policy", "worlds", "0", "world"], text("sho.different.1")),
        (vec!["policy", "worlds"], JsonValue::Array(vec![])),
        (vec!["policy", "rights", "0", "world"], text("shp.other")),
        (vec!["policy", "rights", "0", "source", "terms"], text(Digest::from_bytes([0; 32]))),
        (vec!["policy", "rights", "0", "forms"], JsonValue::Array(vec![text("wildcard")])),
        (vec!["policy", "rights", "0", "purposes"], JsonValue::Array(vec![text("analysis"), text("analysis")])),
        (vec!["policy", "rights", "0", "validity", "start_unix_seconds"], JsonValue::Number("1e0".into())),
        (vec!["policy", "rights", "0", "validity", "end_unix_seconds"], JsonValue::Number(i64::MIN.to_string())),
        (vec!["readers", "0", "scope", "world"], text("shp.other")),
        (vec!["readers", "0", "scope", "context"], text("CELL-SRC")),
        (vec!["readers", "0", "scope", "observation_policy"], text(Digest::from_bytes([0; 32]))),
        (vec!["readers", "0", "usage", "form"], text("artifact")),
        (vec!["readers", "0", "usage", "venue", "kind"], text("public")),
    ] {
        let mut changed = value.clone();
        *path(&mut changed, &coordinate) = replacement;
        assert!(FilingDeploymentConfig::parse(&json::encode(&changed).unwrap()).is_err(), "accepted {coordinate:?}");
    }
    for coordinate in [vec![], vec!["policy"], vec!["readers", "0"], vec!["readers", "0", "usage"]] {
        let mut changed = value.clone();
        map(path(&mut changed, &coordinate)).insert("current_time".into(), JsonValue::unsigned(0));
        assert!(FilingDeploymentConfig::parse(&json::encode(&changed).unwrap()).is_err());
    }
    for coordinate in [vec!["readers"], vec!["policy", "rights"], vec!["readers", "0", "usage", "sources"]] {
        let mut changed = value.clone();
        let JsonValue::Array(values) = path(&mut changed, &coordinate) else { panic!("fixture array"); };
        values.push(values[0].clone());
        assert!(FilingDeploymentConfig::parse(&json::encode(&changed).unwrap()).is_err());
    }
    let mut zero_condition = value.clone();
    *path(&mut zero_condition, &["readers", "0", "usage", "sources", "0", "conditions"]) =
        object([("synthetic-condition", text(Digest::from_bytes([0; 32])))]);
    assert!(FilingDeploymentConfig::parse(&json::encode(&zero_condition).unwrap()).is_err());
    assert!(FilingDeploymentConfig::parse(br#"{"schema":"a","schema":"b"}"#).is_err());
    assert!(FilingDeploymentConfig::parse(&vec![b' '; MAX_FILING_CONFIG_BYTES + 1]).is_err());
}

#[test]
fn durable_mapping_selectors_bind_an_existing_reader_and_never_accept_calculated_values() {
    let mut value = minimal();
    let selector = object([
        ("reader", text("reader")), ("company_id", text("C001060")),
        ("calendar_year", JsonValue::unsigned(2025)),
        ("mapping", object([
            ("context", text("CELL-FIL")), ("seq", JsonValue::unsigned(3)),
            ("digest", text(hash(b"synthetic retained mapping reference"))),
        ])),
        ("sender_taint", JsonValue::Array(vec![])),
    ]);
    *path(&mut value, &["page700_mappings"]) = JsonValue::Array(vec![selector.clone()]);
    parse(&value);
    for (coordinate, replacement) in [
        (vec!["reader"], text("unconfigured")),
        (vec!["company_id"], text("OPID-1")),
        (vec!["calendar_year"], JsonValue::unsigned(9999)),
        (vec!["mapping", "context"], text("CELL-SRC")),
        (vec!["mapping", "seq"], JsonValue::unsigned(0)),
        (vec!["mapping", "digest"], text(Digest::from_bytes([0; 32]))),
    ] {
        let mut changed = value.clone();
        *path(path(&mut changed, &["page700_mappings", "0"]), &coordinate) = replacement;
        assert!(FilingDeploymentConfig::parse(&json::encode(&changed).unwrap()).is_err());
    }
    let mut duplicate = value.clone();
    *path(&mut duplicate, &["page700_mappings"]) = JsonValue::Array(vec![selector.clone(), selector]);
    assert!(FilingDeploymentConfig::parse(&json::encode(&duplicate).unwrap()).is_err());
    map(path(&mut value, &["page700_mappings", "0"])).insert("computed_total".into(), text("6500"));
    assert!(FilingDeploymentConfig::parse(&json::encode(&value).unwrap()).is_err());
}

#[test]
fn explicit_deny_all_bundle_is_valid_without_inventing_a_unit_or_reader() {
    let parsed = FilingDeploymentConfig::parse(include_bytes!(
        "fixtures/filing-deployment-deny-all.json")).unwrap();
    assert_eq!(parsed.world().to_string(), "shp.fixture");
    assert_eq!(parsed.policy_epoch(), 1);
    assert_eq!(parsed.bases_epoch(), 1);
    let expected = DisclosurePolicy::new(1, vec![(world(), Label::public())], vec![], vec![]).unwrap();
    assert_eq!(parsed.policy_digest(), expected.digest());
}

#[test]
fn authorization_fingerprint_binds_reader_decider_use_and_mapping_independently_of_bases() {
    let value = minimal();
    let original = parse(&value);
    let encoded = json::encode(&value).unwrap();
    let mut padded = b" \n\t".to_vec();
    padded.extend_from_slice(&encoded);
    padded.extend_from_slice(b"\r\n ");
    let padded = FilingDeploymentConfig::parse(&padded).unwrap();
    assert_eq!(original.authorization_digest(), padded.authorization_digest());

    for (coordinate, replacement) in [
        (vec!["readers", "0", "principal"], text("another-authenticated-reader")),
        (vec!["readers", "0", "scope", "principal"], text("another-original-decider")),
        (vec!["readers", "0", "purpose"], text("different-purpose")),
        (vec!["readers", "0", "usage", "sources", "0", "conditions"],
            object([("synthetic-attribution", text(hash(b"synthetic attribution evidence")))])),
    ] {
        let mut changed = value.clone();
        *path(&mut changed, &coordinate) = replacement;
        let changed = parse(&changed);
        assert_eq!(original.policy_digest(), changed.policy_digest());
        assert_ne!(original.authorization_digest(), changed.authorization_digest(), "unbound {coordinate:?}");
        assert_eq!(original.registry_digest(), changed.registry_digest());
    }
    let mut mapping = value.clone();
    *path(&mut mapping, &["page700_mappings"]) = JsonValue::Array(vec![object([
        ("reader", text("reader")), ("company_id", text("C001060")), ("calendar_year", JsonValue::unsigned(2025)),
        ("mapping", object([("context", text("CELL-FIL")), ("seq", JsonValue::unsigned(3)),
            ("digest", text(hash(b"synthetic mapping selection")))])),
        ("sender_taint", JsonValue::Array(vec![])),
    ])]);
    let mapping = parse(&mapping);
    assert_eq!(original.policy_digest(), mapping.policy_digest());
    assert_ne!(original.authorization_digest(), mapping.authorization_digest());

    let mut units = value.clone();
    *path(&mut units, &["registry", "bindings", "0", "unit"]) = text("MMBtu");
    let units = parse(&units);
    assert_eq!(original.authorization_digest(), units.authorization_digest());
    assert_ne!(original.registry_digest(), units.registry_digest());
    let mut epoch = value;
    let document = path(&mut epoch, &["registry", "bases_toml"]).as_str().unwrap()
        .replace("epoch = 1", "epoch = 2");
    *path(&mut epoch, &["registry", "bases_toml"]) = text(document);
    let epoch = parse(&epoch);
    assert_eq!(original.authorization_digest(), epoch.authorization_digest());
    assert_eq!(epoch.bases_epoch(), 2);
    assert_ne!(original.registry_digest(), epoch.registry_digest());
}

fn return_selector() -> JsonValue {
    object([
        ("reader", text("reader")), ("calendar_year", JsonValue::unsigned(2025)),
        ("mapping", object([
            ("context", text("CELL-FIL")), ("seq", JsonValue::unsigned(7)),
            ("digest", text(hash(b"synthetic retained annual population admission"))),
        ])),
        ("sender_taint", JsonValue::Array(vec![])),
    ])
}
fn return_configuration() -> JsonValue {
    let mut value = minimal();
    *path(&mut value, &["schema"]) = text("fpline.filing-deployment/2");
    map(&mut value).insert("return_mappings".into(), JsonValue::Array(vec![return_selector()]));
    value
}

#[test]
fn version_two_selects_complete_retained_populations_and_rejects_invented_authority() {
    let value = return_configuration();
    parse(&value);
    for (coordinate, replacement) in [
        (vec!["reader"], text("unconfigured")),
        (vec!["calendar_year"], JsonValue::unsigned(1899)),
        (vec!["calendar_year"], JsonValue::unsigned(9999)),
        (vec!["calendar_year"], text("2025")),
        (vec!["mapping", "context"], text("CELL-SRC")),
        (vec!["mapping", "seq"], JsonValue::unsigned(0)),
        (vec!["mapping", "digest"], text(Digest::from_bytes([0; 32]))),
        (vec!["sender_taint"], JsonValue::Array(vec![object([
            ("kind", text("restricted")), ("scope", JsonValue::Null),
        ])])),
    ] {
        let mut changed = value.clone();
        *path(path(&mut changed, &["return_mappings", "0"]), &coordinate) = replacement;
        assert!(FilingDeploymentConfig::parse(&json::encode(&changed).unwrap()).is_err(), "accepted {coordinate:?}");
    }
    for (key, operand) in [
        ("company_ids", JsonValue::Array(vec![text("C000101")])),
        ("cards", JsonValue::Array(vec![])), ("fact_ids", JsonValue::Array(vec![])),
        ("median", text("1/10")), ("available_at", JsonValue::unsigned(0)),
        ("concept_qualified", JsonValue::Bool(true)),
    ] {
        let mut changed = value.clone();
        map(path(&mut changed, &["return_mappings", "0"])).insert(key.into(), operand);
        assert!(FilingDeploymentConfig::parse(&json::encode(&changed).unwrap()).is_err(), "accepted {key}");
    }
    let mut duplicate = value.clone();
    *path(&mut duplicate, &["return_mappings"]) = JsonValue::Array(vec![return_selector(), return_selector()]);
    assert!(FilingDeploymentConfig::parse(&json::encode(&duplicate).unwrap()).is_err());
    let mut second_reader = value.clone();
    let mut alias = path(&mut second_reader, &["readers", "0"]).clone();
    *path(&mut alias, &["principal"]) = text("alias-reader");
    let JsonValue::Array(readers) = path(&mut second_reader, &["readers"]) else { panic!("reader array"); };
    readers.push(alias);
    let mut alias_selector = return_selector();
    *path(&mut alias_selector, &["reader"]) = text("alias-reader");
    *path(&mut second_reader, &["return_mappings"]) = JsonValue::Array(vec![return_selector(), alias_selector]);
    assert!(FilingDeploymentConfig::parse(&json::encode(&second_reader).unwrap()).is_err(),
        "two current principals cannot install competing populations for the same original-decider scope");
    let mut missing = value.clone(); map(&mut missing).remove("return_mappings");
    assert!(FilingDeploymentConfig::parse(&json::encode(&missing).unwrap()).is_err());
    let mut old = value; *path(&mut old, &["schema"]) = text("fpline.filing-deployment/1");
    assert!(FilingDeploymentConfig::parse(&json::encode(&old).unwrap()).is_err(), "version one cannot ignore new selectors");
}

#[test]
fn population_authority_changes_are_fenced_and_version_one_fingerprints_remain_identical() {
    let old = minimal();
    let expected = JsonValue::Object(["schema", "world", "policy", "readers", "page700_mappings"]
        .into_iter().map(|name| (name.to_owned(), old.get(name).unwrap().clone())).collect());
    assert_eq!(parse(&old).authorization_digest(), hash(&json::encode(&expected).unwrap()),
        "the new parser must preserve already-persisted version one fences");
    let mut empty_upgrade = old.clone();
    *path(&mut empty_upgrade, &["schema"]) = text("fpline.filing-deployment/2");
    map(&mut empty_upgrade).insert("return_mappings".into(), JsonValue::Array(vec![]));
    assert_ne!(parse(&old).authorization_digest(), parse(&empty_upgrade).authorization_digest(),
        "a schema migration is an explicit authority change");
    let value = return_configuration(); let original = parse(&value);
    for (coordinate, replacement) in [
        (vec!["calendar_year"], JsonValue::unsigned(2024)),
        (vec!["mapping", "seq"], JsonValue::unsigned(8)),
        (vec!["mapping", "digest"], text(hash(b"synthetic revised population"))),
        (vec!["sender_taint"], JsonValue::Array(vec![object([
            ("kind", text("restricted")), ("scope", text("reviewers")),
        ])])),
    ] {
        let mut changed = value.clone();
        *path(path(&mut changed, &["return_mappings", "0"]), &coordinate) = replacement;
        let changed = parse(&changed);
        assert_eq!(original.policy_digest(), changed.policy_digest());
        assert_eq!(original.registry_digest(), changed.registry_digest());
        assert_ne!(original.authorization_digest(), changed.authorization_digest(), "unbound {coordinate:?}");
    }
}

#[test]
fn version_three_requires_explicit_declarations_and_preserves_earlier_epoch_fingerprints() {
    for old in [minimal(), return_configuration()] {
        let mut names = vec!["schema", "world", "policy", "readers", "page700_mappings"];
        if old.get("return_mappings").is_some() { names.push("return_mappings"); }
        let original = JsonValue::Object(names.into_iter()
            .map(|name| (name.to_owned(), old.get(name).unwrap().clone())).collect());
        assert_eq!(parse(&old).authorization_digest(), hash(&json::encode(&original).unwrap()),
            "existing version one and two fences must remain byte-identical");
    }
    let mut value = return_configuration();
    let old_digest = parse(&value).authorization_digest();
    *path(&mut value, &["schema"]) = text("fpline.filing-deployment/3");
    assert!(FilingDeploymentConfig::parse(&json::encode(&value).unwrap()).is_err());
    map(&mut value).insert("cross_schedule_inputs".into(), JsonValue::Array(vec![]));
    let parsed = parse(&value);
    assert_ne!(parsed.authorization_digest(), old_digest);
    assert!(parsed.quantity_registry().basis::<fpline_units::EnergyKind>(
        &fpline_core::BasisId::parse("BTU-IT").unwrap()).is_ok());
    for invalid in [JsonValue::Null, text("path-to-implicit-input.json"), JsonValue::Array(vec![object([])])] {
        let mut changed = value.clone();
        *path(&mut changed, &["cross_schedule_inputs"]) = invalid;
        assert!(FilingDeploymentConfig::parse(&json::encode(&changed).unwrap()).is_err());
    }
}

fn historical_configuration() -> JsonValue {
    let mut value = minimal();
    *path(&mut value, &["schema"]) = text("fpline.filing-deployment/12");
    for name in ["return_mappings", "cross_schedule_inputs", "keystone_inputs", "pct_inputs",
        "page520_panels", "rev_cos_inputs", "ceiling_inputs", "workpaper_inputs", "notice_inputs",
        "index_known_answers", "notice_history_known_answers"] {
        map(&mut value).insert(name.into(), JsonValue::Array(vec![]));
    }
    value
}

// Canonical synthetic handles exercise configuration decoding only. They are
// deliberately unadmitted and cannot produce a historical comparison result.
fn historical_roster_selector() -> JsonValue {
    let source = "11".repeat(32);
    object([
        ("reader", text("reader")),
        ("captures", object([("manifest", object([
            ("world", text(world())), ("request", text(hash(b"synthetic roster request"))),
            ("sha256", text(&source)), ("root", text(hash(b"synthetic roster CAS root"))),
            ("content", text(hash(b"synthetic roster bytes"))),
            ("committed", object([("context", text("CELL-SRC")), ("seq", JsonValue::unsigned(7)),
                ("digest", text(hash(b"synthetic roster admission")))])),
            ("restrictions", object([("label", JsonValue::Array(vec![])),
                ("rights", JsonValue::Array(vec![object([("source", text(source)),
                    ("terms", text(hash(b"synthetic roster terms")))])]))])),
            ("material", JsonValue::Null),
        ]))])),
    ])
}

#[test]
fn historical_roster_configuration_is_explicit_bounded_and_bound_to_authorization() {
    let mut value = historical_configuration();
    let empty = parse(&value);
    let selector = historical_roster_selector();
    *path(&mut value, &["notice_history_known_answers"]) = JsonValue::Array(vec![selector.clone()]);
    let configured = parse(&value);
    assert_eq!(empty.policy_digest(), configured.policy_digest());
    assert_ne!(empty.authorization_digest(), configured.authorization_digest());

    for (coordinate, replacement) in [
        (vec!["captures", "manifest", "sha256"], text("22".repeat(32))),
        (vec!["captures", "manifest", "root"], text(hash(b"changed retained roster root"))),
        (vec!["captures", "manifest", "committed", "seq"], JsonValue::unsigned(8)),
    ] {
        let mut changed = value.clone();
        *path(path(&mut changed, &["notice_history_known_answers", "0"]), &coordinate) = replacement;
        assert_ne!(configured.authorization_digest(), parse(&changed).authorization_digest(),
            "every historical capture identity is part of the restart fence");
    }
    for malformed in [
        JsonValue::Null, JsonValue::Array(vec![object([])]),
        JsonValue::Array(vec![selector.clone(), selector.clone()]),
        JsonValue::Array(vec![selector; 129]),
    ] {
        let mut changed = value.clone();
        *path(&mut changed, &["notice_history_known_answers"]) = malformed;
        assert!(FilingDeploymentConfig::parse(&json::encode(&changed).unwrap()).is_err());
    }
    let mut unknown_reader = value.clone();
    *path(&mut unknown_reader, &["notice_history_known_answers", "0", "reader"]) = text("unconfigured-reader");
    assert!(FilingDeploymentConfig::parse(&json::encode(&unknown_reader).unwrap()).is_err());
    let mut numeric_injection = value.clone();
    map(path(&mut numeric_injection, &["notice_history_known_answers", "0"]))
        .insert("expected_multiplier".into(), text("1.014290"));
    assert!(FilingDeploymentConfig::parse(&json::encode(&numeric_injection).unwrap()).is_err());
    let mut missing = value;
    map(&mut missing).remove("notice_history_known_answers");
    assert!(FilingDeploymentConfig::parse(&json::encode(&missing).unwrap()).is_err());
}

#[test]
fn historical_schema_upgrade_preserves_the_version_eleven_authorization_digest() {
    let mut previous = historical_configuration();
    *path(&mut previous, &["schema"]) = text("fpline.filing-deployment/11");
    map(&mut previous).remove("notice_history_known_answers");
    let JsonValue::Object(fields) = &previous else { unreachable!() };
    let authority = JsonValue::Object(fields.iter().filter(|(key, _)| key.as_str() != "registry")
        .map(|(key, value)| (key.clone(), value.clone())).collect());
    assert_eq!(parse(&previous).authorization_digest(), hash(&json::encode(&authority).unwrap()));
    assert_ne!(parse(&previous).authorization_digest(), parse(&historical_configuration()).authorization_digest());
    map(&mut previous).insert("notice_history_known_answers".into(), JsonValue::Array(vec![]));
    assert!(FilingDeploymentConfig::parse(&json::encode(&previous).unwrap()).is_err(),
        "an older schema cannot silently ignore historical source authority");
}

fn forecast_source_selector() -> JsonValue {
    object([
        ("reader", text("reader")), ("question_id", text("page700-2027")),
        ("source_locator", text("ferc.ecollection:form6:C999001:p700.line9:FY2027")),
        ("respondent_id", text("C999001")),
        ("target_start_unix_secs", JsonValue::unsigned(1_798_761_600)),
        ("target_end_unix_secs", JsonValue::unsigned(1_830_297_600)),
        ("parser", object([("parser", text("ferc-form6")), ("parser_version", text("v1"))])),
        ("mapping_sha256", text("12".repeat(32))),
        ("column", text("current-year")), ("member_role", text("reported")),
    ])
}

fn forecast_configuration() -> JsonValue {
    let mut value = historical_configuration();
    *path(&mut value, &["schema"]) = text("fpline.filing-deployment/13");
    map(&mut value).insert("forecast_filing_sources".into(), JsonValue::Array(vec![forecast_source_selector()]));
    value
}

#[test]
fn forecast_source_selectors_freeze_every_coordinate_without_supplying_an_outcome() {
    let value = forecast_configuration();
    let original = parse(&value);
    let manifest = original.forecast_filing_manifest();
    assert_eq!(manifest.get("schema").and_then(JsonValue::as_str), Some("fpline.filing-forecast-policies/1"));
    let JsonValue::Array(sources) = manifest.get("sources").unwrap() else { panic!("source array"); };
    assert_eq!(sources.len(), 1);
    assert_eq!(sources[0].get("first_disclosure_search").and_then(JsonValue::as_str),
        Some(fpline_service::forecast_filing::FILING_FORECAST_DISCLOSURE_SEARCH));
    assert_eq!(sources[0].get("vintage").and_then(JsonValue::as_str), Some("first_published"));
    assert_eq!(sources[0].get("quantity").and_then(JsonValue::as_str), Some("page700_cos"));
    let source_policy = sources[0].get("source_policy").unwrap();
    assert_ne!(source_policy.as_str(), Some(Digest::from_bytes([0; 32]).to_hex().as_str()));
    assert!(sources[0].get("outcome").is_none());
    assert!(sources[0].get("disclosure_time").is_none());
    for (coordinate, replacement) in [
        (vec!["question_id"], text("a-different-question")),
        (vec!["source_locator"], text("a-different-source")),
        (vec!["respondent_id"], text("C999002")),
        (vec!["target_start_unix_secs"], JsonValue::unsigned(1_798_761_601)),
        (vec!["target_end_unix_secs"], JsonValue::unsigned(1_830_297_601)),
        (vec!["parser", "parser_version"], text("v2")),
        (vec!["mapping_sha256"], text("21".repeat(32))),
        (vec!["column"], text("prior-year")),
        (vec!["member_role"], text("total")),
    ] {
        let mut changed = value.clone();
        *path(path(&mut changed, &["forecast_filing_sources", "0"]), &coordinate) = replacement;
        let changed = parse(&changed);
        assert_eq!(original.policy_digest(), changed.policy_digest());
        assert_ne!(original.authorization_digest(), changed.authorization_digest(), "unfenced {coordinate:?}");
        let changed_manifest = changed.forecast_filing_manifest();
        let JsonValue::Array(rows) = changed_manifest.get("sources").unwrap() else { panic!("source array"); };
        assert_ne!(rows[0].get("source_policy").unwrap(), source_policy,
            "a changed {coordinate:?} must not reinterpret the earlier frozen rule");
    }
}

#[test]
fn forecast_source_configuration_rejects_ambiguous_or_caller_supplied_truth() {
    let value = forecast_configuration();
    for (coordinate, replacement) in [
        (vec!["reader"], text("unconfigured-reader")),
        (vec!["respondent_id"], text("SYS-LIQ-1")),
        (vec!["target_start_unix_secs"], JsonValue::unsigned(0)),
        (vec!["target_end_unix_secs"], JsonValue::unsigned(1_798_761_600)),
        (vec!["mapping_sha256"], text("00".repeat(32))),
        (vec!["column"], text("")),
        (vec!["member_role"], text("member")),
    ] {
        let mut changed = value.clone();
        *path(path(&mut changed, &["forecast_filing_sources", "0"]), &coordinate) = replacement;
        assert!(FilingDeploymentConfig::parse(&json::encode(&changed).unwrap()).is_err(), "accepted {coordinate:?}");
    }
    for key in ["outcome", "source_digest", "publication_time", "receipt_time", "fact_id"] {
        let mut changed = value.clone();
        map(path(&mut changed, &["forecast_filing_sources", "0"])).insert(key.into(), text("caller-supplied"));
        assert!(FilingDeploymentConfig::parse(&json::encode(&changed).unwrap()).is_err(), "accepted {key}");
    }
    let mut duplicate = value.clone();
    *path(&mut duplicate, &["forecast_filing_sources"]) = JsonValue::Array(vec![forecast_source_selector(); 2]);
    assert!(FilingDeploymentConfig::parse(&json::encode(&duplicate).unwrap()).is_err());
    let mut missing = value.clone(); map(&mut missing).remove("forecast_filing_sources");
    assert!(FilingDeploymentConfig::parse(&json::encode(&missing).unwrap()).is_err());
    let mut old = value; *path(&mut old, &["schema"]) = text("fpline.filing-deployment/12");
    assert!(FilingDeploymentConfig::parse(&json::encode(&old).unwrap()).is_err());
}

fn typed_forecast_configuration(measure: &str, basis: Option<&str>) -> JsonValue {
    let mut value = forecast_configuration();
    *path(&mut value, &["schema"]) = text("fpline.filing-deployment/14");
    map(path(&mut value, &["forecast_filing_sources", "0"])).insert("observation".into(), object([
        ("measure", text(measure)),
        ("basis", basis.map_or(JsonValue::Null, text)),
        ("dimensions", JsonValue::Array(vec![])),
    ]));
    if measure.starts_with("page520_") {
        *path(&mut value, &["forecast_filing_sources", "0", "parser", "parser"]) = text("ferc-form2");
    }
    if measure == "page700_barrel_miles" {
        let bases = path(&mut value, &["registry", "bases_toml"]).as_str().unwrap().to_owned();
        *path(&mut value, &["registry", "bases_toml"]) = text(format!("{bases}\n\
[[bases]]\n\
id = \"BASE-SYNTHETIC-BBL-MILES\"\n\
kind = \"volume_distance\"\n\
liquid_basis = \"gsv_60f\"\n\
source = {{ reference = \"SPEC-FIXTURE-BBL-MILES\", locator = \"fixture:barrel-miles.txt\", digest = {{ algorithm = \"sha256\", hex = \"{}\" }}, origin = \"synthetic\" }}\n", "12".repeat(32)));
        let JsonValue::Array(bindings) = path(&mut value, &["registry", "bindings"]) else { panic!("bindings"); };
        bindings.push(object([("basis", text("BASE-SYNTHETIC-BBL-MILES")), ("unit", text("bbl-mi"))]));
    }
    value
}

fn forecast_dimension(axis: &str, member: &str) -> JsonValue {
    object([
        ("axis", object([("namespace", text("urn:synthetic:forecast")), ("local_name", text(axis))])),
        ("member", object([("explicit", object([
            ("namespace", text("urn:synthetic:forecast")), ("local_name", text(member)),
        ]))])),
    ])
}

fn forecast_manifest_source(value: &JsonValue) -> JsonValue {
    let manifest = parse(value).forecast_filing_manifest();
    let JsonValue::Array(rows) = manifest.get("sources").unwrap() else { panic!("source array"); };
    rows[0].clone()
}

fn scheduled_source(measure: &str, page: &str, line: &str, support: &str) -> JsonValue {
    let gas = measure.starts_with("page520");
    let basis = if measure == "page700_barrel_miles" { Some("BASE-SYNTHETIC-BBL-MILES") }
        else { gas.then_some("BTU-IT") };
    let mut config = typed_forecast_configuration(measure, basis);
    *path(&mut config, &["schema"]) = text("fpline.filing-deployment/15");
    let row = path(&mut config, &["forecast_filing_sources", "0"]);
    *path(row, &["question_id"]) = text(format!("synthetic-2027-{support}-{measure}"));
    *path(row, &["source_locator"]) = text(format!("synthetic:2027:{support}:{measure}"));
    if support != "annual" {
        *path(row, &["target_end_unix_secs"]) = JsonValue::unsigned(1_806_537_600);
        *path(row, &["parser", "parser"]) = text(if gas { "ferc-form3q" } else { "ferc-form6q" });
    }
    map(row).insert("target".into(), object([
        ("page", text(page)), ("line", text(line)), ("support", text(support)),
        ("concept", object([("namespace", text("urn:synthetic:calendar")), ("local_name", text("Current"))])),
        ("law", text("gaussian")), ("score_rule", text("crps")), ("schedule_digest", text("12".repeat(32))),
        ("input_anchor", text("anc_0000000000000051")), ("time_policy", text("fa".repeat(32))),
        ("information_cutoff_unix_secs", JsonValue::unsigned(1_798_761_599)),
        ("q1_equivalence_sha256", if support == "q1_ytd" { text("a1".repeat(32)) } else { JsonValue::Null }),
    ]));
    config
}

const CALENDAR: [(&str, &str, &str, &str, &str); 8] = [
        ("page520_fuel", "520", "28", "direct_quarter", "3-Q"),
        ("page520_filed_lauf", "520", "32", "q1_ytd", "3-Q"),
        ("operating_revenue", "910", "1", "direct_quarter", "6-Q"),
        ("page520_fuel", "520", "28", "annual", "2"),
        ("page520_filed_lauf", "520", "32", "annual", "2"),
        ("page700_cos", "700", "9", "annual", "6"),
        ("page700_revenue", "700", "10", "annual", "6"),
        ("page700_barrel_miles", "700", "12", "annual", "6"),
];

#[test]
fn four_filing_routes_preserve_period_score_and_authority_in_the_private_manifest() {
    for (measure, page, line, support, form) in CALENDAR {
        let value = scheduled_source(measure, page, line, support);
        let row = forecast_manifest_source(&value);
        assert_eq!(row.get("quantity"), Some(&text(measure)));
        let target = row.get("target").unwrap();
        assert_eq!(target.get("form"), Some(&text(form)));
        assert_eq!(target.get("support"), Some(&text(support)));
        assert_eq!(target.get("route"), Some(&text(format!("{form}/{measure}"))));
        assert_eq!(target.get("representation"), Some(&text("cdf_closed_form")));
        assert_eq!(target.get("elicited_object"), Some(&text("full_distribution")));
        assert_eq!(target.get("source_policy"), row.get("source_policy"));
        assert_eq!(target.get("q1_equivalence_proof"), Some(&if support == "q1_ytd" {
            text("a1".repeat(32))
        } else { JsonValue::Null }));
        let rule = row.get("resolution_policy").unwrap();
        assert_eq!(rule.get("source_policy"), row.get("source_policy"));
        assert_eq!(rule.get("vintage"), Some(&text("first_published")));
        assert_eq!(rule.get("information_cutoff_unix_secs"), Some(&JsonValue::unsigned(1_798_761_599)));
        assert_eq!(rule.get("time_policy"), Some(&text("fa".repeat(32))));
        assert_eq!(rule.get("target_end_unix_secs"), Some(&JsonValue::unsigned(
            if support == "annual" { 1_830_297_600 } else { 1_806_537_600 })));
    }
    let mut legacy = typed_forecast_configuration("page700_cos", None);
    let original = parse(&legacy).forecast_filing_manifest();
    *path(&mut legacy, &["schema"]) = text("fpline.filing-deployment/15");
    map(path(&mut legacy, &["forecast_filing_sources", "0"])).insert("target".into(), JsonValue::Null);
    let unchanged = forecast_manifest_source(&legacy);
    let JsonValue::Array(rows) = original.get("sources").unwrap() else { unreachable!() };
    assert_eq!(unchanged, rows[0]);
}

#[cfg(unix)]
#[test]
fn owner_can_export_the_full_minimum_calendar_before_daemon_startup() -> std::io::Result<()> {
    use std::fs::{DirBuilder, OpenOptions};
    use std::io::Write;
    use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt};
    use std::process::Command;
    // Use the registry with both energy and volume-distance bases.
    let mut config = scheduled_source("page700_barrel_miles", "700", "12", "annual");
    let mut sources = Vec::new();
    for (measure, page, line, support, _) in CALENDAR {
        let mut example = scheduled_source(measure, page, line, support);
        let row = path(&mut example, &["forecast_filing_sources", "0"]);
        let gas = measure.starts_with("page520");
        let population = if gas { 1..=40 } else { 41..=90 };
        for respondent in population {
            let mut entry = row.clone();
            *path(&mut entry, &["respondent_id"]) = text(format!("C{respondent:06}"));
            *path(&mut entry, &["source_locator"]) = text(format!("synthetic:{respondent}:{measure}:{support}"));
            sources.push(entry);
        }
    }
    assert_eq!(sources.len(), 360);
    *path(&mut config, &["forecast_filing_sources"]) = JsonValue::Array(sources);
    let stamp = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos();
    let root = std::fs::canonicalize("/tmp")?.join(format!("filing-calendar-{}-{stamp}", std::process::id()));
    DirBuilder::new().mode(0o700).create(&root)?;
    let owner = root.join("owner.json");
    OpenOptions::new().create_new(true).write(true).mode(0o600).open(&owner)?
        .write_all(&json::encode(&config).unwrap())?;
    let output = Command::new(env!("CARGO_BIN_EXE_fplined")).current_dir(&root)
        .args(["--role", "daemon", "--filing-config"]).arg(&owner)
        .args(["--print-filing-forecast-policies", "--data-dir", "data", "--socket", "rpc.sock",
            "--credential-out", "operator.json"]).output()?;
    assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));
    let manifest = json::parse(&output.stdout).unwrap();
    assert_eq!(manifest.get("schema"), Some(&text("fpline.filing-forecast-policies/2")));
    let JsonValue::Array(rows) = manifest.get("sources").unwrap() else { unreachable!() };
    assert_eq!(rows.len(), 360);
    let mut seen = BTreeSet::new();
    for row in rows {
        let card = row.get("target").unwrap();
        let rule = row.get("resolution_policy").unwrap();
        assert!(seen.insert((card.get("respondent_id").unwrap().as_str().unwrap(),
            card.get("route").unwrap().as_str().unwrap())));
        assert_eq!(card.get("source_policy"), rule.get("source_policy"));
        assert_eq!(card.get("cutoff"), rule.get("information_cutoff_unix_secs"));
        assert_eq!(card.get("end"), rule.get("target_end_unix_secs"));
    }
    assert_eq!(std::fs::read_dir(root)?.count(), 1);
    Ok(())
}

#[test]
fn no_annual_substitution_or_unpinned_q1_ytd_conversion() {
    let reject = |v: JsonValue| assert!(FilingDeploymentConfig::parse(&json::encode(&v).unwrap()).is_err());
    reject(scheduled_source("page700_cos", "700", "9", "direct_quarter"));
    reject(scheduled_source("page700_revenue", "700", "10", "q1_ytd"));
    reject(scheduled_source("page700_barrel_miles", "700", "12", "direct_quarter"));
    reject(scheduled_source("operating_revenue", "700", "10", "direct_quarter"));
    reject(scheduled_source("operating_revenue", "910", "1", "annual"));
    reject(scheduled_source("page520_fuel", "520", "32", "annual"));
    reject(typed_forecast_configuration("operating_revenue", None));
    let value = scheduled_source("page520_fuel", "520", "28", "q1_ytd");
    let pin = forecast_manifest_source(&value);
    for (key, replacement) in [
        ("q1_equivalence_sha256", JsonValue::Null),
        ("q1_equivalence_sha256", text("00".repeat(32))),
        ("score_rule", text("log")),
        ("score_rule", text("winkler")),
        ("law", text("interval")),
        ("law", text("quantiles")),
        ("information_cutoff_unix_secs", JsonValue::unsigned(1_798_761_600)),
        ("input_anchor", text("latest")),
    ] {
        let mut changed = value.clone();
        *path(&mut changed, &["forecast_filing_sources", "0", "target", key]) = replacement;
        reject(changed);
    }
    for (key, replacement) in [
        ("q1_equivalence_sha256", text("83".repeat(32))),
        ("schedule_digest", text("21".repeat(32))),
        ("law", text("mixture")),
        ("information_cutoff_unix_secs", JsonValue::unsigned(1_798_761_598)),
        ("input_anchor", text("anc_0000000000000050")),
        ("time_policy", text("ae".repeat(32))),
    ] {
        let mut changed = value.clone();
        *path(&mut changed, &["forecast_filing_sources", "0", "target", key]) = replacement;
        assert_ne!(forecast_manifest_source(&changed).get("source_policy"), pin.get("source_policy"), "{key}");
    }
    for end in [1_806_537_599, 1_806_537_601, 1_830_297_600] {
        let mut changed = value.clone();
        *path(&mut changed, &["forecast_filing_sources", "0", "target_end_unix_secs"]) = JsonValue::unsigned(end);
        reject(changed);
    }
}

#[test]
fn typed_forecast_manifest_reports_each_oil_and_gas_measure() {
    for (measure, basis, unit) in [
        ("page700_cos", None, "USD"),
        ("page700_revenue", None, "USD"),
        ("page700_barrel_miles", Some("BASE-SYNTHETIC-BBL-MILES"), "bbl-mi"),
        ("page520_fuel", Some("BTU-IT"), "Dth"),
        ("page520_filed_lauf", Some("BTU-IT"), "Dth"),
    ] {
        let value = typed_forecast_configuration(measure, basis);
        let source = forecast_manifest_source(&value);
        assert_eq!(source.get("quantity").and_then(JsonValue::as_str), Some(measure));
        assert_eq!(source.get("unit").and_then(JsonValue::as_str), Some(unit));
        assert!(source.get("outcome").is_none());
    }
}

#[test]
fn typed_forecast_policy_freezes_dimensions_and_the_full_physical_basis() {
    let value = typed_forecast_configuration("page520_fuel", Some("BTU-IT"));
    let original = forecast_manifest_source(&value);
    let original_policy = original.get("source_policy").unwrap();
    let mut dimensions = value.clone();
    *path(&mut dimensions, &["forecast_filing_sources", "0", "observation", "dimensions"]) =
        JsonValue::Array(vec![forecast_dimension("SystemAxis", "NorthSystemMember")]);
    assert_ne!(forecast_manifest_source(&dimensions).get("source_policy").unwrap(), original_policy);
    assert_ne!(parse(&dimensions).authorization_digest(), parse(&value).authorization_digest());

    let mut different_member = dimensions.clone();
    *path(&mut different_member, &["forecast_filing_sources", "0", "observation", "dimensions", "0", "member", "explicit", "local_name"]) =
        text("SouthSystemMember");
    assert_ne!(forecast_manifest_source(&different_member).get("source_policy"),
        forecast_manifest_source(&dimensions).get("source_policy"));

    // Retaining a basis ID must not permit its physical definition or citation
    // to reinterpret the frozen forecast. These changes also engage the existing
    // separate bases-registry epoch fence when installed.
    for (before, after) in [
        ("SPEC-FIXTURE-BTU", "SPEC-FIXTURE-BTU-REVISED"),
        ("fixture:source.txt", "fixture:revised-source.txt"),
    ] {
        let mut changed = value.clone();
        let bases = path(&mut changed, &["registry", "bases_toml"]).as_str().unwrap().replace(before, after);
        *path(&mut changed, &["registry", "bases_toml"]) = text(bases);
        assert_ne!(forecast_manifest_source(&changed).get("source_policy").unwrap(), original_policy,
            "the complete physical basis must be frozen: {before}");
    }

    let barrel = typed_forecast_configuration("page700_barrel_miles", Some("BASE-SYNTHETIC-BBL-MILES"));
    let mut net_barrel = barrel.clone();
    let bases = path(&mut net_barrel, &["registry", "bases_toml"]).as_str().unwrap().replace("gsv_60f", "nsv_60f");
    *path(&mut net_barrel, &["registry", "bases_toml"]) = text(bases);
    assert_ne!(forecast_manifest_source(&barrel).get("source_policy"),
        forecast_manifest_source(&net_barrel).get("source_policy"),
        "gross and net standard barrel-miles cannot share a frozen observation policy");

    let mut different_measure = value.clone();
    *path(&mut different_measure, &["forecast_filing_sources", "0", "observation", "measure"]) =
        text("page520_filed_lauf");
    assert_ne!(forecast_manifest_source(&different_measure).get("source_policy").unwrap(), original_policy);
}

#[test]
fn typed_forecast_configuration_rejects_missing_or_ambiguous_observations() {
    let value = typed_forecast_configuration("page520_fuel", Some("BTU-IT"));
    for (coordinate, replacement) in [
        (vec!["measure"], text("gas_without_a_schedule")),
        (vec!["basis"], JsonValue::Null),
        (vec!["basis"], text("BASE-UNDECLARED")),
        (vec!["basis"], text("BASE-US-1473-60F-DRY")),
        (vec!["dimensions"], JsonValue::Array(vec![
            forecast_dimension("SystemAxis", "NorthSystemMember"),
            forecast_dimension("SystemAxis", "SouthSystemMember"),
        ])),
        (vec!["dimensions"], JsonValue::Array(vec![forecast_dimension("", "NorthSystemMember")])),
    ] {
        let mut changed = value.clone();
        *path(path(&mut changed, &["forecast_filing_sources", "0", "observation"]), &coordinate) = replacement;
        assert!(FilingDeploymentConfig::parse(&json::encode(&changed).unwrap()).is_err(), "accepted {coordinate:?}");
    }
    let mut wrong_unit = value.clone();
    *path(&mut wrong_unit, &["registry", "bindings", "0", "unit"]) = text("MMBtu");
    assert!(FilingDeploymentConfig::parse(&json::encode(&wrong_unit).unwrap()).is_err(),
        "a Dth outcome cannot silently reuse another unit on the same named basis");
    let mut corrupt_basis = value.clone();
    let bases = path(&mut corrupt_basis, &["registry", "bases_toml"]).as_str().unwrap()
        .replace("52752792631", "52752792633");
    *path(&mut corrupt_basis, &["registry", "bases_toml"]) = text(bases);
    assert!(FilingDeploymentConfig::parse(&json::encode(&corrupt_basis).unwrap()).is_err(),
        "a different conversion constant cannot be declared as the IT Btu definition");
    let monetary_with_basis = typed_forecast_configuration("page700_revenue", Some("BTU-IT"));
    assert!(FilingDeploymentConfig::parse(&json::encode(&monetary_with_basis).unwrap()).is_err());

    let mut missing = value.clone();
    map(path(&mut missing, &["forecast_filing_sources", "0"])).remove("observation");
    assert!(FilingDeploymentConfig::parse(&json::encode(&missing).unwrap()).is_err());
    let mut unknown = value.clone();
    map(path(&mut unknown, &["forecast_filing_sources", "0", "observation"])).insert("outcome".into(), text("1"));
    assert!(FilingDeploymentConfig::parse(&json::encode(&unknown).unwrap()).is_err());
    let mut old = value;
    *path(&mut old, &["schema"]) = text("fpline.filing-deployment/13");
    assert!(FilingDeploymentConfig::parse(&json::encode(&old).unwrap()).is_err(),
        "the old schema cannot ignore typed observation authority");
}

#[test]
fn typed_forecast_schema_preserves_legacy_cost_of_service_authority() {
    let legacy = forecast_configuration();
    let JsonValue::Object(fields) = &legacy else { unreachable!() };
    let authority = JsonValue::Object(fields.iter().filter(|(key, _)| key.as_str() != "registry")
        .map(|(key, value)| (key.clone(), value.clone())).collect());
    assert_eq!(parse(&legacy).authorization_digest(), hash(&json::encode(&authority).unwrap()));

    let typed = typed_forecast_configuration("page700_cos", None);
    assert_ne!(forecast_manifest_source(&legacy).get("source_policy"),
        forecast_manifest_source(&typed).get("source_policy"),
        "explicit dimension matching is a new source policy, not a reinterpretation of legacy COS");
    assert_ne!(parse(&legacy).authorization_digest(), parse(&typed).authorization_digest());
}

#[test]
fn typed_forecast_deployment_can_keep_existing_cost_of_service_registrations() {
    let legacy = forecast_configuration();
    let legacy_policy = forecast_manifest_source(&legacy).get("source_policy").unwrap().clone();
    let mut upgraded = legacy.clone();
    *path(&mut upgraded, &["schema"]) = text("fpline.filing-deployment/14");
    map(path(&mut upgraded, &["forecast_filing_sources", "0"])).insert("observation".into(), JsonValue::Null);
    assert_eq!(forecast_manifest_source(&upgraded).get("source_policy"), Some(&legacy_policy),
        "an explicit legacy row must keep the policy frozen by existing registrations");

    let mut gas = typed_forecast_configuration("page520_fuel", Some("BTU-IT"));
    let mut gas_source = path(&mut gas, &["forecast_filing_sources", "0"]).clone();
    *path(&mut gas_source, &["question_id"]) = text("page520-fuel-2027");
    let JsonValue::Array(sources) = path(&mut upgraded, &["forecast_filing_sources"]) else { panic!("sources"); };
    sources.push(gas_source);
    let manifest = parse(&upgraded).forecast_filing_manifest();
    let JsonValue::Array(sources) = manifest.get("sources").unwrap() else { panic!("sources"); };
    assert_eq!(sources.len(), 2);
    assert_eq!(sources[0].get("source_policy"), Some(&legacy_policy));
    assert_eq!(sources[1].get("quantity").and_then(JsonValue::as_str), Some("page520_fuel"));
    assert_ne!(parse(&legacy).authorization_digest(), parse(&upgraded).authorization_digest(),
        "keeping an old source policy does not bypass the deployment's authorization fence");
}
