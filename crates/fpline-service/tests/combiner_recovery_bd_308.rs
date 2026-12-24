//! A sealed filing cut with no ordinary segment must survive all three ERB handlers.
#![forbid(unsafe_code)]

use fpline_core::{DeploymentId, Opid, WorldId, hash};
use fpline_envelope::{ExitCode, JsonValue};
use fpline_formats::erb::{ERB_CURRENT_VERSION, PROJECTION_DIGEST_RECEIPT};
use fpline_ledger::{ContextId, DeltaRecord, LedgerStore};
use fpline_object::CasStore;
use fpline_service::{CallerSurface, ProcessRole, ServiceNode, ServiceRequest, ServiceRoleCap};
use fpline_time::{Instant, TimeEvidence, TimeSource};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::time::{SystemTime, UNIX_EPOCH};

fn class_status<'a>(report: &'a JsonValue, class: &str) -> &'a str {
    report.get("classes").unwrap().get(class).unwrap().get("status").unwrap().as_str().unwrap()
}

#[cfg(feature = "m0")]
#[test]
fn filing_backed_forecast_reopens_at_its_exact_input_anchor_after_a_pending_transfer() {
    use fpline_ledger::anchor::{decode_stored_anchor_json, encode_stored_anchor_json};
    let nanos = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos();
    let root = std::env::temp_dir().join(format!("bd308-input-{}-{nanos}", std::process::id()));
    let (primary, backup, target) = (root.join("primary"), root.join("backup"), root.join("target"));
    let world = WorldId::ShadowOperator {
        deployment: DeploymentId::new("deplocal").unwrap(), opid: Opid::new(1).unwrap(),
    };
    let open = |dir: &std::path::Path, seed| {
        let mut node = ServiceNode::open(ProcessRole::Daemon, dir, world.clone(), [seed; 32], None).unwrap();
        let who = node.sessions_mut().issue("owner", BTreeSet::from([
            ServiceRoleCap::PublicRead, ServiceRoleCap::OperatorRead, ServiceRoleCap::FilingWrite, ServiceRoleCap::RepairAdmin,
        ]), CallerSurface::InteractiveHuman, "fplined", 1000);
        move |verb: &str, args, key: Option<&str>| node.dispatch(ServiceRequest {
            credential: who.clone(), peer_uid: 1000, audience: "fplined".into(), verb: verb.into(),
            args, idempotency_key: key.map(str::to_owned),
        })
    };
    let mut source = open(&primary, 1);
    let fact = |amount| BTreeMap::from([
        ("fact_id".into(), JsonValue::string("ff_input")),
        ("company_id".into(), JsonValue::string("C999001")),
        ("amount_mantissa".into(), JsonValue::string(amount)),
    ]);
    let first = source("filing.ingest", fact("20"), None);
    assert_eq!(first.exit, ExitCode::Ok, "{}", first.human);
    let input = first.envelope.anchor().unwrap();
    let newer = source("filing.ingest", fact("30"), None);
    assert_eq!(newer.exit, ExitCode::Ok, "{}", newer.human);
    let registered = source("forecast.register", BTreeMap::from([
        ("as_of".into(), JsonValue::string(input)),
        ("filing_facts".into(), JsonValue::Array(vec![JsonValue::string("ff_input")])),
        ("question_id".into(), JsonValue::string("Q-CUT")),
        ("respondent_id".into(), JsonValue::string("C999001")),
        ("target_start_unix_secs".into(), JsonValue::unsigned(2_000_000_000)),
        ("law_kind".into(), JsonValue::string("gaussian")),
        ("mean".into(), JsonValue::string("0")),
        ("std_dev".into(), JsonValue::string("1")),
    ]), None);
    assert_eq!(registered.exit, ExitCode::Ok, "{}", registered.human);
    let anchor = registered.envelope.anchor().unwrap();
    let lookup = BTreeMap::from([
        ("registration_id".into(), registered.envelope.data()["registration_id"].clone()),
        ("as_of".into(), JsonValue::string(anchor)),
    ]);
    let before = source("forecast.show", lookup.clone(), None);
    assert_eq!(before.exit, ExitCode::Ok, "{}", before.human);
    let copied = source("replay.bundle.prepare", BTreeMap::from([
        ("anchor".into(), JsonValue::string(anchor)),
        ("include_blinding_vault".into(), JsonValue::Bool(true)),
        ("destination".into(), JsonValue::string(backup.to_string_lossy())),
        ("destination_domain".into(), JsonValue::string("backup-host")),
    ]), Some("fpline1:sho.deplocal.1:erb:m0:source:FY2025:g0"));
    assert_eq!(copied.exit, ExitCode::Ok, "{}", copied.human);
    assert_eq!(copied.envelope.data()["forecast_recovery"], JsonValue::string("verified"));
    drop(source);
    let path = backup.join(format!("ops/{input}.json"));
    let original = fs::read(primary.join(format!("ops/{input}.json"))).unwrap();
    assert_eq!(fs::read(&path).unwrap(), original);
    assert!(!backup.join(format!("ops/{}.json", newer.envelope.anchor().unwrap())).exists());
    fs::rename(&primary, root.join("offline")).unwrap();
    let digest = copied.envelope.data()["bundle_digest"].as_str().unwrap();
    let sealed = fpline_ledger::recovery::load_bundle_by_id_or_digest(&backup, digest).unwrap();
    let receipt = format!("ops:forecast_input:{input}");
    let slot = sealed.bundle.external_receipts.iter().position(|r| r.receipt_id == receipt).unwrap();
    assert_eq!(sealed.bundle.external_receipts[slot].digest, *hash::hash(&original).as_bytes());
    let mut admin = open(&root.join("admin"), 2);
    let mut request = |pin: &str, restore: bool| {
        let mut args = BTreeMap::from([("digest".into(), JsonValue::string(pin))]);
        if restore {
            args.insert("source_dir".into(), JsonValue::string(backup.to_string_lossy()));
            args.insert("target".into(), JsonValue::string(target.to_string_lossy()));
            admin("replay.restore.run", args, Some("fpline1:sho.deplocal.1:erb:m0:recover:FY2025:g0"))
        } else {
            args.insert("destination".into(), JsonValue::string(backup.to_string_lossy()));
            admin("replay.bundle.verify", args, None)
        }
    };
    fs::rename(&path, root.join("saved-input")).unwrap();
    let missing = request(digest, false);
    assert_eq!(class_status(&missing.envelope.data()["report"], "integrity"), "partial");
    assert_eq!(missing.envelope.data()["forecast_recovery"], JsonValue::string("unavailable"));
    let integrity = missing.envelope.data()["report"].get("classes").unwrap().get("integrity").unwrap();
    assert_eq!(integrity.get("missing"), Some(&JsonValue::Array(vec![
        JsonValue::string(format!("missing_receipt:{receipt}")),
    ])));
    assert_eq!(request(digest, true).exit, ExitCode::DomainLaw);
    assert!(!target.exists());
    // A valid checksum cannot turn a different filing head into this input.
    let (time, original_cut) = decode_stored_anchor_json(&original, input, &world.to_string()).unwrap();
    for case in ["changed", "state", "commit", "foreign", "loose", "extra"] {
        let mut bad = sealed.bundle.clone();
        fs::write(&path, &original).unwrap();
        match case {
            "loose" => { bad.external_receipts.remove(slot); }
            "extra" => bad.external_receipts.push(fpline_formats::erb::BundleExternalReceipt {
                receipt_id: format!("ops:forecast_input:{anchor}"),
                digest: *hash::hash(&fs::read(backup.join(format!("ops/{anchor}.json"))).unwrap()).as_bytes(),
            }),
            _ => {
                let mut changed = original_cut.clone();
                let mut scope = world.to_string();
                match case {
                    "changed" => {
                        changed.contexts.insert(ContextId::CellFil, fpline_ledger::ContextHead::GENESIS);
                        changed.commit_record_head = fpline_ledger::anchor::commit_record_head(&changed.contexts);
                        changed.state_roots.insert(ContextId::CellFil, fpline_ledger::anchor::compute_state_root(&[], 0));
                    }
                    "state" => { changed.state_roots.insert(ContextId::CellFil, hash::hash(b"wrong state")); }
                    "commit" => changed.commit_record_head = hash::hash(b"wrong commit"),
                    "foreign" => scope = "sho.deplocal.2".into(),
                    _ => unreachable!(),
                }
                let wrong = encode_stored_anchor_json(&changed, time, &scope).unwrap();
                fs::write(&path, &wrong).unwrap();
                assert_eq!(class_status(&request(digest, false).envelope.data()["report"], "integrity"), "not_met");
                bad.external_receipts[slot].digest = *hash::hash(&wrong).as_bytes();
            }
        }
        let frame = backup.join(format!("erb/{}.erb", bad.erb_id().unwrap()));
        fs::write(&frame, bad.encode_frame(ERB_CURRENT_VERSION).unwrap()).unwrap();
        let pin = hash::Digest::from_bytes(bad.bundle_digest().unwrap()).to_hex();
        assert_eq!(request(&pin, false).exit, ExitCode::DomainLaw, "{case}");
        assert_eq!(request(&pin, true).exit, ExitCode::DomainLaw, "{case}");
        assert!(!target.exists());
        fs::rename(frame, root.join(format!("{case}.erb"))).unwrap();
    }
    fs::rename(backup.join("erb"), backup.join(".erb.pending")).unwrap();
    let installed = request(digest, true);
    assert_eq!(installed.exit, ExitCode::Ok, "{}", installed.human);
    assert_eq!(fs::read(target.join(format!("ops/{input}.json"))).unwrap(), original);
    fs::rename(&backup, root.join("offline-backup")).unwrap();
    let after = open(&target, 3)("forecast.show", lookup, None);
    assert_eq!(after.exit, ExitCode::Ok, "{}", after.human);
    assert!(after.envelope.data()["opening"] == before.envelope.data()["opening"]);
    assert!(after.envelope.data()["registration"] == before.envelope.data()["registration"]);
    assert_eq!(after.envelope.data()["commitment_digest"], registered.envelope.data()["commitment_digest"]);
}

#[cfg(feature = "m0")]
#[test]
fn forecast_recovery_checks_the_opening_before_publication_and_before_install() {
    use fpline_envelope::json;
    let nanos = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos();
    let root = std::env::temp_dir().join(format!("bd308-forecast-{}-{nanos}", std::process::id()));
    let primary = root.join("primary");
    let backup = root.join("backup");
    let target = root.join("restored");
    let world = WorldId::ShadowOperator {
        deployment: DeploymentId::new("deplocal").unwrap(), opid: Opid::new(1).unwrap(),
    };
    let mut node = ServiceNode::open(ProcessRole::Daemon, &primary, world.clone(), [0x41; 32], None).unwrap();
    let who = node.sessions_mut().issue("owner", BTreeSet::from([
        ServiceRoleCap::PublicRead, ServiceRoleCap::OperatorRead, ServiceRoleCap::FilingWrite,
    ]), CallerSurface::InteractiveHuman, "fplined", 1000);
    let registered = node.dispatch(ServiceRequest {
        credential: who.clone(), peer_uid: 1000, audience: "fplined".into(),
        verb: "forecast.register".into(), idempotency_key: None,
        args: BTreeMap::from([
            ("question_id".into(), JsonValue::string("Q-REPLAY")),
            ("respondent_id".into(), JsonValue::string("C999001")),
            ("target_start_unix_secs".into(), JsonValue::unsigned(2_000_000_000)),
            ("law_kind".into(), JsonValue::string("gaussian")),
            ("mean".into(), JsonValue::string("0")),
            ("std_dev".into(), JsonValue::string("1")),
        ]),
    });
    assert_eq!(registered.exit, ExitCode::Ok, "{}", registered.human);
    let anchor = registered.envelope.anchor().unwrap();
    let head = node.ledger().head(ContextId::CellFcst);
    let forecast = node.ledger().batches_for(ContextId::CellFcst).first().unwrap();
    let record = forecast.deltas.first().unwrap().cas_root.unwrap();
    let chunk = node.cas().verify_object(record).unwrap().chunks.first().unwrap().digest;
    let vault = "ops/forecast_vault.json";
    let original = fs::read(primary.join(vault)).unwrap();
    let mut doc = json::parse(&original).unwrap();
    let JsonValue::Object(fields) = &mut doc else { panic!("vault object") };
    let Some(JsonValue::Array(entries)) = fields.get_mut("entries") else { panic!("vault entries") };
    let [JsonValue::Object(entry)] = entries.as_mut_slice() else { panic!("one forecast entry") };
    entry.insert("question_id".into(), JsonValue::string("PRIVATE-WRONG-QUESTION"));
    let invalid = json::encode(&doc).unwrap();
    let mut prepare = || node.dispatch(ServiceRequest {
        credential: who.clone(), peer_uid: 1000, audience: "fplined".into(),
        verb: "replay.bundle.prepare".into(),
        idempotency_key: Some("fpline1:sho.deplocal.1:erb:m0:forecast:FY2025:g0".into()),
        args: BTreeMap::from([
            ("anchor".into(), JsonValue::string(anchor)),
            ("class".into(), JsonValue::string("decode")),
            ("include_blinding_vault".into(), JsonValue::Bool(true)),
            ("destination".into(), JsonValue::string(backup.to_string_lossy())),
            ("destination_domain".into(), JsonValue::string("backup-host")),
        ]),
    });
    // The live node still holds the original opening. Check the bytes on disk.
    fs::write(primary.join(vault), &invalid).unwrap();
    let refused = prepare();
    assert_eq!(refused.exit, ExitCode::DomainLaw);
    assert!(!refused.human.contains("PRIVATE-WRONG-QUESTION"));
    assert!(!backup.exists());
    assert!(!primary.join("erb").exists() || fs::read_dir(primary.join("erb")).unwrap().next().is_none());
    fs::write(primary.join(vault), &original).unwrap();
    let copied = prepare();
    assert_eq!(copied.exit, ExitCode::Ok, "{}", copied.human);
    let data = copied.envelope.data();
    assert_eq!(data["backup_verified"], JsonValue::Bool(true));
    assert_eq!(data["forecast_recovery"], JsonValue::string("verified"));
    assert_eq!(class_status(&data["backup_report"], "decode"), "met");
    // Even a full decode with a working private opening is only a local copy.
    assert_eq!(data["backup_complete"], JsonValue::Bool(false));
    assert_eq!(data["backup_placement"], JsonValue::string("same_device"));
    assert!(copied.human.contains("backup incomplete"), "{}", copied.human);
    let id = data["erb_id"].as_str().unwrap();
    let sealed = fpline_ledger::recovery::load_bundle_by_id_or_digest(&backup, id).unwrap();
    // The public projection can rebuild without opening the forecast. The
    // operator must still see that the daemon could not reopen this copy.
    let omitted = root.join("without-vault");
    let partial = node.dispatch(ServiceRequest {
        credential: who.clone(), peer_uid: 1000, audience: "fplined".into(),
        verb: "replay.bundle.prepare".into(),
        idempotency_key: Some("fpline1:sho.deplocal.1:erb:m0:omitted:FY2025:g0".into()),
        args: BTreeMap::from([
            ("anchor".into(), JsonValue::string(anchor)),
            ("class".into(), JsonValue::string("decode")),
            ("destination".into(), JsonValue::string(omitted.to_string_lossy())),
            ("destination_domain".into(), JsonValue::string("backup-host")),
        ]),
    });
    assert_eq!(partial.exit, ExitCode::Ok, "{}", partial.human);
    let partial_data = partial.envelope.data();
    assert_eq!(partial_data["backup_verified"], JsonValue::Bool(false));
    assert_eq!(partial_data["backup_complete"], JsonValue::Bool(false));
    assert_eq!(partial_data["forecast_recovery"], JsonValue::string("missing_vault"));
    assert!(partial.human.contains("requires the sealed vault"));
    assert_eq!(class_status(&partial_data["backup_report"], "decode"), "partial");
    assert!(!omitted.join(vault).exists());
    drop(node);
    fs::rename(&primary, root.join("offline")).unwrap();
    let mut admin = ServiceNode::open(ProcessRole::Daemon, &root.join("admin"), world.clone(), [0x42; 32], None).unwrap();
    let key = admin.sessions_mut().issue("owner", BTreeSet::from([
        ServiceRoleCap::OperatorRead, ServiceRoleCap::RepairAdmin,
    ]), CallerSurface::InteractiveHuman, "fplined", 1000);
    // Even an exact, loose copy is not covered by this bundle's receipts.
    fs::write(omitted.join(vault), &original).unwrap();
    let loose = admin.dispatch(ServiceRequest {
        credential: key.clone(), peer_uid: 1000, audience: "fplined".into(),
        verb: "replay.bundle.verify".into(), idempotency_key: None,
        args: BTreeMap::from([
            ("erb_id".into(), partial_data["erb_id"].clone()),
            ("destination".into(), JsonValue::string(omitted.to_string_lossy())),
            ("verify_rebuild".into(), JsonValue::Bool(true)),
        ]),
    });
    assert_eq!(loose.exit, ExitCode::Ok, "{}", loose.human);
    assert_eq!(loose.envelope.data()["forecast_recovery"], JsonValue::string("missing_vault"));
    assert_eq!(loose.envelope.data()["report"], partial_data["backup_report"]);
    let mut request = |bundle: &str, restore: bool| {
        let mut args = BTreeMap::new();
        let verb = if restore {
            args.insert("digest".into(), JsonValue::string(bundle));
            args.insert("source_dir".into(), JsonValue::string(backup.to_string_lossy()));
            args.insert("target".into(), JsonValue::string(target.to_string_lossy()));
            "replay.restore.run"
        } else {
            args.insert("erb_id".into(), JsonValue::string(bundle));
            args.insert("destination".into(), JsonValue::string(backup.to_string_lossy()));
            "replay.bundle.verify"
        };
        admin.dispatch(ServiceRequest {
            credential: key.clone(), peer_uid: 1000, audience: "fplined".into(),
            verb: verb.into(), args,
            idempotency_key: restore.then(|| "fpline1:sho.deplocal.1:erb:m0:recover:FY2025:g0".into()),
        })
    };
    // Earlier software could seal bytes whose digest matches but whose
    // private opening no longer corresponds to the published commitment.
    let mut old = sealed.bundle.clone();
    let vault_slot = old.external_receipts.binary_search_by(|r| r.receipt_id.as_str().cmp("ops:forecast_vault.json"))
        .expect("sealed vault receipt");
    old.external_receipts[vault_slot].digest = *hash::hash(&invalid).as_bytes();
    let old_id = old.erb_id().unwrap();
    fs::write(backup.join(format!("erb/{old_id}.erb")), old.encode_frame(ERB_CURRENT_VERSION).unwrap()).unwrap();
    fs::write(backup.join(vault), &invalid).unwrap();
    assert_eq!(request(&old_id, false).exit, ExitCode::DomainLaw);
    assert_eq!(request(&old_id, true).exit, ExitCode::DomainLaw);
    assert!(!target.exists());
    let damaged = request(id, false);
    assert_eq!(class_status(&damaged.envelope.data()["report"], "integrity"), "not_met");
    assert_eq!(damaged.envelope.data()["forecast_recovery"], JsonValue::string("not_checked"));
    // An unrelated absence must neither hide a bad opening nor invalidate a good one.
    let with_gap = |mut bundle: fpline_formats::erb::EvidenceRecoveryBundle| {
        bundle.absence_list.push(fpline_formats::erb::BundleAbsenceEntry {
            object_ref: "external:registry".into(), reason: "unavailable at preparation".into(),
        });
        let name = bundle.erb_id().unwrap();
        fs::write(backup.join(format!("erb/{name}.erb")), bundle.encode_frame(ERB_CURRENT_VERSION).unwrap()).unwrap();
        name
    };
    let bad = request(&with_gap(old.clone()), false);
    assert_eq!(bad.exit, ExitCode::Ok, "{}", bad.human);
    assert_eq!(class_status(&bad.envelope.data()["report"], "integrity"), "partial");
    assert_eq!(bad.envelope.data()["forecast_recovery"], JsonValue::string("unavailable"));
    assert!(!bad.human.contains("PRIVATE-WRONG-QUESTION"));
    assert!(!String::from_utf8(json::encode_object(bad.envelope.data()).unwrap()).unwrap().contains("PRIVATE-WRONG-QUESTION"));
    fs::rename(backup.join(vault), root.join("damaged-vault")).unwrap();
    let lost = request(id, false);
    assert_eq!(class_status(&lost.envelope.data()["report"], "integrity"), "partial");
    assert_eq!(lost.envelope.data()["forecast_recovery"], JsonValue::string("missing_vault"));
    let missing = request(id, true);
    assert_eq!(missing.exit, ExitCode::DomainLaw);
    assert!(missing.human.contains("forecast_blinding_vault"), "{}", missing.human);
    assert!(!target.exists());
    fpline_runtime::fs_ops::write_atomic_private(&backup.join("ops"), "forecast_vault.json", &original).unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let path = backup.join(vault);
        fs::set_permissions(&path, fs::Permissions::from_mode(0o640)).unwrap();
        let unsafe_copy = request(id, false);
        assert_eq!(unsafe_copy.exit, ExitCode::DomainLaw);
        assert!(unsafe_copy.human.contains("unsafe retained file"));
        assert!(!unsafe_copy.envelope.data().contains_key("report"));
        assert_eq!(fs::read(&path).unwrap(), original);
        assert_eq!(fs::metadata(&path).unwrap().permissions().mode() & 0o777, 0o640);
        assert!(!target.exists());
        fs::set_permissions(&path, fs::Permissions::from_mode(0o600)).unwrap();
        assert_eq!(request(id, false).exit, ExitCode::Ok);
    }
    let good = request(&with_gap(sealed.bundle.clone()), false);
    assert_eq!(class_status(&good.envelope.data()["report"], "integrity"), "partial");
    assert_eq!(good.envelope.data()["forecast_recovery"], JsonValue::string("verified"));
    old.external_receipts.remove(vault_slot);
    let unbound = old.erb_id().unwrap();
    fs::write(backup.join(format!("erb/{unbound}.erb")), old.encode_frame(ERB_CURRENT_VERSION).unwrap()).unwrap();
    assert_eq!(request(&unbound, true).exit, ExitCode::DomainLaw);
    assert!(!target.exists());
    // Declaring an absence permits a partial inventory. A loose CAS file
    // cannot make that inventory sufficient to restart this forecast.
    for missing_root in [true, false] {
        let mut incomplete = sealed.bundle.clone();
        let object_ref = if missing_root {
            let name = format!("cas_root:{record}");
            let slot = incomplete.external_receipts.binary_search_by(|r| r.receipt_id.cmp(&name))
                .expect("sealed forecast root");
            incomplete.external_receipts.remove(slot);
            name
        } else {
            let slot = incomplete.cas_objects.binary_search_by_key(chunk.as_bytes(), |c| c.root_digest)
                .expect("sealed forecast chunk");
            incomplete.cas_objects.remove(slot);
            format!("cas_chunk:{chunk}")
        };
        incomplete.absence_list.push(fpline_formats::erb::BundleAbsenceEntry {
            object_ref, reason: "unavailable at preparation".into(),
        });
        let partial = incomplete.erb_id().unwrap();
        fs::write(backup.join(format!("erb/{partial}.erb")), incomplete.encode_frame(ERB_CURRENT_VERSION).unwrap()).unwrap();
        let inventory = request(&partial, false);
        assert_eq!(class_status(&inventory.envelope.data()["report"], "integrity"), "partial");
        assert_eq!(inventory.envelope.data()["forecast_recovery"], JsonValue::string("unavailable"));
        let rejected = request(&partial, true);
        assert_eq!(rejected.exit, ExitCode::DomainLaw);
        assert!(rejected.human.contains("CELL-FCST"), "{}", rejected.human);
        assert!(!target.exists());
    }
    let verified = request(id, false);
    assert_eq!(class_status(&verified.envelope.data()["report"], "integrity"), "met");
    assert_eq!(verified.envelope.data()["forecast_recovery"], JsonValue::string("verified"));
    let restored = request(id, true);
    assert_eq!(restored.exit, ExitCode::Ok, "{}", restored.human);
    assert_eq!(class_status(&restored.envelope.data()["report"], "decode"), "met");
    assert_eq!(hash::hash(&fs::read(target.join(vault)).unwrap()), hash::hash(&original));
    let restarted = ServiceNode::open(ProcessRole::Daemon, &target, world, [0x43; 32], None).unwrap();
    assert_eq!(restarted.ledger().head(ContextId::CellFcst), head);
    assert!(!primary.exists());
}

#[test]
fn prepare_checks_the_saved_manifest_and_backup_report_without_poisoning_retries() {
    use fpline_envelope::json;
    use fpline_ledger::recovery::{backup_bundle_to_domain, load_bundle_by_id_or_digest};
    let nanos = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos();
    let root = std::env::temp_dir().join(format!("bd308-prepare-{}-{nanos}", std::process::id()));
    let primary = root.join("primary");
    let backup = root.join("backup");
    let table = primary.join("idempotency/idempotency.json");
    let world = WorldId::ShadowOperator {
        deployment: DeploymentId::new("deplocal").unwrap(), opid: Opid::new(1).unwrap(),
    };
    let open = || {
        let mut node = ServiceNode::open(ProcessRole::Daemon, &primary, world.clone(), [0x49; 32], None).unwrap();
        let credential = node.sessions_mut().issue("operator", BTreeSet::from([
            ServiceRoleCap::PublicRead, ServiceRoleCap::OperatorRead, ServiceRoleCap::FilingWrite,
        ]), CallerSurface::InteractiveHuman, "fplined", 1000);
        move |verb: &str, args, key: Option<&str>| node.dispatch(ServiceRequest {
            credential: credential.clone(), peer_uid: 1000, audience: "fplined".into(),
            verb: verb.into(), args, idempotency_key: key.map(str::to_owned),
        })
    };
    let mut call = open();
    let filing = call("filing.ingest", BTreeMap::from([
        ("fact_id".into(), JsonValue::string("ff_prepare")),
        ("company_id".into(), JsonValue::string("C999001")),
        ("amount_mantissa".into(), JsonValue::string("25")),
    ]), None);
    assert_eq!(filing.exit, ExitCode::Ok, "{}", filing.human);
    let args = |domain: &str, copy: bool| {
        let mut fields = BTreeMap::from([
            ("anchor".into(), JsonValue::string(filing.envelope.anchor().unwrap())),
            ("class".into(), JsonValue::string("decode")),
            ("destination_domain".into(), JsonValue::string(domain)),
        ]);
        if copy {
            fields.insert("destination".into(), JsonValue::string(backup.to_string_lossy()));
        }
        fields
    };
    let verb = "replay.bundle.prepare";
    let key = |i| format!("fpline1:sho.deplocal.1:erb:m0:fill{i}:FY2025:g0");
    // Each quote occupies four bytes inside the escaped durable outcome.
    // Measure the remaining fixed cost using two equal-length real records.
    let fill = "\"".repeat(56_000);
    let mut sizes = Vec::new();
    for i in 0..4 {
        let saved = call(verb, args(&fill, false), Some(&key(i)));
        assert_eq!(saved.exit, ExitCode::Ok, "{}", saved.human);
        assert_eq!(saved.envelope.data()["already_prepared"], JsonValue::Bool(false));
        sizes.push(fs::read(&table).unwrap().len());
    }
    let fixed = sizes[3] - sizes[2] - 4 * fill.len();
    // Leave room for two more identical manifests and 64..71 spare bytes.
    let boundary = "\"".repeat((json::MAX_BYTES - sizes[3] - 2 * fixed - 64) / 8);
    let last = call(verb, args(&boundary, false), Some(&key(4)));
    assert_eq!(last.exit, ExitCode::Ok, "{}", last.human);
    let id = last.envelope.data()["erb_id"].as_str().unwrap();
    let path = primary.join(format!("erb/{id}.erb"));
    let original = fs::read(&path).unwrap();
    let before = fs::read(&table).unwrap();
    assert!((64..72).contains(&(json::MAX_BYTES - before.len() - fixed - 4 * boundary.len())));
    let next = key(5);
    for (domain, case) in [
        (format!("{boundary}{}", "x".repeat(80)), "ErbPrepareFailed"),
        (boundary.clone(), "BackupVerificationFailed"),
    ] {
        let rejected = call(verb, args(&domain, true), Some(&next));
        assert_eq!(rejected.exit, ExitCode::DomainLaw, "{}", rejected.human);
        assert_eq!(rejected.envelope.refusal().unwrap().title(), "NoClaimInDomain");
        assert!(rejected.envelope.refusal().unwrap().why().starts_with(&format!("{case}: ")), "{}", rejected.human);
        assert!(rejected.human.contains("encode idempotency table"), "{}", rejected.human);
        assert_eq!(fs::read(&path).unwrap(), original);
        assert_eq!(fs::read(&table).unwrap(), before);
        assert!(!backup.exists());
        let older = call(verb, args(&fill, false), Some(&key(0)));
        assert_eq!(older.exit, ExitCode::Ok, "{}", older.human);
        assert_eq!(older.envelope.data()["already_prepared"], JsonValue::Bool(true));
    }
    // A previously installed copy skips the transfer preview. The actual
    // verification result must still fit before touching the in-memory table.
    let sealed = load_bundle_by_id_or_digest(&primary, id).unwrap();
    let installed = backup_bundle_to_domain(&primary, &sealed, &backup, "primary-host", &boundary,
        &BTreeSet::from([1, 2]), &sealed.bundle.registry_epochs).unwrap();
    assert_eq!(installed.erb_id, id);
    let existing = call(verb, args(&boundary, true), Some(&key(6)));
    assert_eq!(existing.exit, ExitCode::Indeterminate, "{}", existing.human);
    assert_eq!(existing.envelope.refusal().unwrap().code(), 505);
    assert!(existing.human.contains("encode idempotency table"), "{}", existing.human);
    assert_eq!(fs::read(&table).unwrap(), before);
    assert_eq!(load_bundle_by_id_or_digest(&backup, id).unwrap().frame_bytes, original);
    let older = call(verb, args(&boundary, false), Some(&key(4)));
    assert_eq!(older.exit, ExitCode::Ok, "{}", older.human);
    assert_eq!(older.envelope.data()["already_prepared"], JsonValue::Bool(true));
    fs::rename(&backup, root.join("prior-copy")).unwrap();

    let success = call(verb, args("backup-host", true), Some(&next));
    assert_eq!(success.exit, ExitCode::Ok, "{}", success.human);
    assert_eq!(success.envelope.data()["already_prepared"], JsonValue::Bool(false));
    assert_eq!(success.envelope.data()["backup_verified"], JsonValue::Bool(true));
    assert_eq!(success.envelope.data()["backup_complete"], JsonValue::Bool(false));
    assert_eq!(success.envelope.data()["forecast_recovery"], JsonValue::string("not_required"));
    drop(call);
    fs::rename(&backup, root.join("offline")).unwrap();
    let replay = open()(verb, args("backup-host", true), Some(&next));
    assert_eq!(replay.exit, ExitCode::Ok, "{}", replay.human);
    assert_eq!(replay.envelope.data()["already_prepared"], JsonValue::Bool(true));
    let saved = replay.envelope.data()["outcome_json"].as_str().unwrap();
    assert_eq!(json::parse(saved.as_bytes()).unwrap(), JsonValue::Object(success.envelope.data().clone()));
    assert!(!backup.exists());
}

#[test]
fn restore_rejects_unreportable_outcomes_before_consuming_the_target_or_key() {
    use fpline_envelope::json;
    use fpline_formats::erb::BundleAbsenceEntry;
    use fpline_ledger::recovery::load_bundle_by_id_or_digest;

    let nanos = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos();
    let root = std::env::temp_dir().join(format!("bd308-report-{}-{nanos}", std::process::id()));
    let primary = root.join("primary");
    let backup = root.join("backup");
    let target = root.join("recovered");
    let world = WorldId::ShadowOperator {
        deployment: DeploymentId::new("deplocal").unwrap(), opid: Opid::new(1).unwrap(),
    };
    let mut node = ServiceNode::open(ProcessRole::Daemon, &primary, world, [0x48; 32], None).unwrap();
    let credential = node.sessions_mut().issue("operator", BTreeSet::from([
        ServiceRoleCap::PublicRead, ServiceRoleCap::OperatorRead, ServiceRoleCap::RepairAdmin, ServiceRoleCap::FilingWrite,
    ]), CallerSurface::InteractiveHuman, "fplined", 1000);
    let mut call = |verb: &str, args, key: Option<&str>| node.dispatch(ServiceRequest {
        credential: credential.clone(), peer_uid: 1000, audience: "fplined".into(),
        verb: verb.into(), args, idempotency_key: key.map(str::to_owned),
    });
    let filing = call("filing.ingest", BTreeMap::from([
        ("fact_id".into(), JsonValue::string("ff_report")),
        ("company_id".into(), JsonValue::string("C999001")),
        ("amount_mantissa".into(), JsonValue::string("25")),
    ]), None);
    assert_eq!(filing.exit, ExitCode::Ok, "{}", filing.human);
    let args = BTreeMap::from([
        ("anchor".into(), JsonValue::string(filing.envelope.anchor().unwrap())),
        ("class".into(), JsonValue::string("decode")),
        ("destination".into(), JsonValue::string(backup.to_string_lossy())),
        ("destination_domain".into(), JsonValue::string("backup-host")),
    ]);
    let prepare = call("replay.bundle.prepare", args.clone(), Some("fpline1:sho.deplocal.1:erb:m0:cut:FY2025:g0"));
    assert_eq!(prepare.exit, ExitCode::Ok, "{}", prepare.human);
    let sealed = load_bundle_by_id_or_digest(&backup, prepare.envelope.data()["erb_id"].as_str().unwrap()).unwrap();
    // Populate the real durable table enough to distinguish the limit on
    // saved outcomes from the limit on a single escaped reply.
    for i in 0..3 {
        let key = format!("fpline1:sho.deplocal.1:erb:m0:copy{i}:FY2025:g0");
        let copy = call("replay.bundle.prepare", args.clone(), Some(&key));
        assert_eq!(copy.exit, ExitCode::Ok, "{}", copy.human);
        assert_eq!(copy.envelope.data()["erb_id"], prepare.envelope.data()["erb_id"]);
    }
    let table = primary.join("idempotency/idempotency.json");
    let before = fs::read(&table).unwrap();
    assert!(before.len() > json::MAX_BYTES - 2 * 9 * 58_000);
    // Measure a real result, then grow only its ASCII reasons. Keep the
    // envelope within its limit and cross the boundary in the socket wrapper.
    for (verb, copies, case) in [
        ("replay.bundle.show", 1, "ErbManifestEncodingFailed"),
        ("replay.bundle.verify", 2, "ErbReportEncodingFailed"),
    ] {
        let mut read = |width: usize| {
            let mut bundle = sealed.bundle.clone();
            bundle.absence_list.extend((0..18 / copies).map(|i| BundleAbsenceEntry {
                object_ref: format!("read-{i:02}"), reason: "x".repeat(width),
            }));
            let id = bundle.erb_id().unwrap();
            let path = backup.join(format!("erb/{id}.erb"));
            fs::write(path, bundle.encode_frame(ERB_CURRENT_VERSION).unwrap()).unwrap();
            let mut fields = BTreeMap::from([
                ("erb_id".into(), JsonValue::string(id)),
                ("destination".into(), JsonValue::string(backup.to_string_lossy())),
            ]);
            if copies == 2 {
                fields.insert("verify_rebuild".into(), JsonValue::Bool(true));
            }
            call(verb, fields, None)
        };
        let small = read(57_000);
        assert_eq!(small.exit, ExitCode::Ok, "{}", small.human);
        let remaining = json::MAX_BYTES - small.envelope.encode_line().unwrap().len();
        let refused = read(57_000 + remaining / 18);
        assert_eq!(refused.exit, ExitCode::DomainLaw, "{}", refused.human);
        assert_eq!(refused.envelope.refusal().unwrap().title(), "NoClaimInDomain");
        assert!(refused.envelope.refusal().unwrap().why().starts_with(&format!("{case}: ")), "{}", refused.human);
        assert!(refused.human.contains("encode wire reply"), "{}", refused.human);
        assert!(refused.envelope.encode_line().unwrap().len() < 4096);
    }
    let mut restore = |digest: &str| call("replay.restore.run", BTreeMap::from([
        ("digest".into(), JsonValue::string(digest)),
        ("source_dir".into(), JsonValue::string(backup.to_string_lossy())),
        ("target".into(), JsonValue::string(target.to_string_lossy())),
    ]), Some("fpline1:sho.deplocal.1:erb:m0:restore:FY2025:g0"));
    // Both integrity and decode list each absence. Quotes double again
    // when the stored outcome is returned as a JSON string on replay.
    for (count, reason, failure) in [
        (20, "x".repeat(55_000), "Cannot encode recovery evidence"),
        (4, "\"".repeat(40_000), "encode wire reply"),
        (9, "x".repeat(58_000), "encode idempotency table"),
    ] {
        let mut bundle = sealed.bundle.clone();
        bundle.absence_list.extend((0..count).map(|i| BundleAbsenceEntry {
            object_ref: format!("absent-{i:02}"), reason: reason.clone(),
        }));
        let path = backup.join(format!("erb/{}.erb", bundle.erb_id().unwrap()));
        let bytes = bundle.encode_frame(ERB_CURRENT_VERSION).unwrap();
        fs::write(&path, &bytes).unwrap();
        let digest = hash::Digest::from_bytes(bundle.bundle_digest().unwrap()).to_hex();
        let refused = restore(&digest);
        assert_eq!(refused.exit, ExitCode::DomainLaw, "{}", refused.human);
        assert_eq!(refused.envelope.refusal().unwrap().code(), 201);
        assert!(refused.human.contains(failure), "expected {failure} in {}", refused.human);
        assert!(!target.exists());
        assert_eq!(fs::read(&table).unwrap(), before);
        assert_eq!(fs::read(path).unwrap(), bytes);
    }
    let success = restore(&sealed.bundle_digest_hex);
    assert_eq!(success.exit, ExitCode::Ok, "{}", success.human);
    assert_eq!(success.envelope.data()["already_prepared"], JsonValue::Bool(false));
    assert_eq!(load_bundle_by_id_or_digest(&target, &sealed.bundle_digest_hex).unwrap().frame_bytes, sealed.frame_bytes);
    fs::rename(&backup, root.join("offline")).unwrap();
    let replay = restore(&sealed.bundle_digest_hex);
    assert_eq!(replay.exit, ExitCode::Ok, "{}", replay.human);
    assert_eq!(replay.envelope.data()["already_prepared"], JsonValue::Bool(true));
    let saved = replay.envelope.data()["outcome_json"].as_str().unwrap();
    assert_eq!(json::parse(saved.as_bytes()).unwrap(), JsonValue::Object(success.envelope.data().clone()));
}

#[test]
fn registry_compatibility_tracks_bytes_and_sealed_epochs_not_session_policy() {
    use fpline_registry::canonical::{CanonicalGates, CanonicalRefusals, CanonicalReplayClasses, CanonicalVerbs};
    let nanos = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos();
    let root = std::env::temp_dir().join(format!("bd308-registries-{}-{nanos}", std::process::id()));
    let primary = root.join("primary");
    let backup = root.join("backup");
    let world = WorldId::ShadowOperator {
        deployment: DeploymentId::new("deplocal").unwrap(), opid: Opid::new(1).unwrap(),
    };
    let mut node = ServiceNode::open(ProcessRole::Daemon, &primary, world, [0x35; 32], None).unwrap();
    let issue = |node: &mut ServiceNode| node.sessions_mut().issue("operator", BTreeSet::from([
        ServiceRoleCap::PublicRead, ServiceRoleCap::OperatorRead, ServiceRoleCap::RepairAdmin, ServiceRoleCap::FilingWrite,
    ]), CallerSurface::InteractiveHuman, "fplined", 1000);
    let mut who = issue(&mut node);
    let call = |node: &mut ServiceNode, who: &fpline_service::SessionCredential, verb: &str, args, key: Option<&str>| {
        node.dispatch(ServiceRequest {
            credential: who.clone(), peer_uid: 1000, audience: "fplined".into(),
            verb: verb.into(), args, idempotency_key: key.map(str::to_owned),
        })
    };
    let fact = call(&mut node, &who, "filing.ingest", BTreeMap::from([
        ("fact_id".into(), JsonValue::string("ff_registry")),
        ("company_id".into(), JsonValue::string("C999001")),
        ("amount_mantissa".into(), JsonValue::string("25")),
    ]), None);
    assert_eq!(fact.exit, ExitCode::Ok, "{}", fact.human);
    let args = BTreeMap::from([
        ("anchor".into(), JsonValue::string(fact.envelope.anchor().unwrap())),
        ("class".into(), JsonValue::string("decode")),
        ("destination".into(), JsonValue::string(backup.to_string_lossy())),
        ("destination_domain".into(), JsonValue::string("backup-host")),
    ]);
    let first = call(&mut node, &who, "replay.bundle.prepare", args.clone(),
        Some("fpline1:sho.deplocal.1:erb:m0:registries:FY2025:g0"));
    assert_eq!(first.exit, ExitCode::Ok, "{}", first.human);
    let data = first.envelope.data();
    let id = data["erb_id"].as_str().unwrap();
    let sealed = fpline_ledger::recovery::load_bundle_by_id_or_digest(&backup, id).unwrap();
    let lock = include_bytes!("../../../franken-stack.lock");
    let lock_digest = hash::hash(lock);
    assert_eq!(data["stack_lock_digest"], JsonValue::string(lock_digest.to_hex()));
    assert_eq!(data["stack_lock_included"], JsonValue::Bool(true));
    assert_eq!(sealed.bundle.stack_lock_digest, *lock_digest.as_bytes());
    let slot = sealed.bundle.external_receipts.binary_search_by(|r|
        r.receipt_id.as_str().cmp("ops:franken-stack.lock")).unwrap();
    assert_eq!(sealed.bundle.external_receipts[slot].digest, *lock_digest.as_bytes());
    let lock_path = format!("ops/franken-stack-{lock_digest}.lock");
    let tzif = &data["tzif"];
    let tzif_digest = fpline_time::chicago::CHICAGO_TZIF_BLAKE3;
    assert_eq!(tzif.get("zone"), Some(&JsonValue::string("America/Chicago")));
    assert_eq!(tzif.get("release"), Some(&JsonValue::string("2026c")));
    assert_eq!(tzif.get("blake3"), Some(&JsonValue::string(tzif_digest)));
    let tzif_path = format!("ops/timezone-{tzif_digest}.tzif");
    for dir in [&primary, &backup] {
        assert_eq!(fs::read(dir.join(&lock_path)).unwrap(), lock.as_slice());
        assert_eq!(fs::read(dir.join(&tzif_path)).unwrap(), fpline_time::chicago::CHICAGO_TZIF_BYTES);
    }
    let mut historical = sealed.bundle.clone();
    historical.external_receipts.remove(slot);
    let previous = hash::hash(b"earlier stack");
    historical.stack_lock_digest = *previous.as_bytes();
    let old_id = historical.erb_id().unwrap();
    fs::write(primary.join(format!("erb/{old_id}.erb")), historical.encode_frame(1).unwrap()).unwrap();
    let shown = call(&mut node, &who, "replay.bundle.show",
        BTreeMap::from([("erb_id".into(), JsonValue::string(old_id))]), None);
    assert_eq!(shown.exit, ExitCode::Ok, "{}", shown.human);
    assert_eq!(shown.envelope.data()["stack_lock_digest"], JsonValue::string(previous.to_hex()));
    assert_eq!(shown.envelope.data()["stack_lock_included"], JsonValue::Bool(false));
    let expected = [
        ("gates.toml", CanonicalGates::embedded().digest()),
        ("verbs.toml", CanonicalVerbs::embedded().digest()),
        ("refusals.toml", CanonicalRefusals::embedded().digest()),
        ("replay_classes.toml", CanonicalReplayClasses::embedded().digest()),
    ];
    assert_eq!(sealed.bundle.registry_epochs.len(), expected.len());
    for (name, digest) in expected {
        let pin = data["registries"].get(name).unwrap();
        assert_eq!(pin.get("epoch"), Some(&JsonValue::unsigned(1)));
        assert_eq!(pin.get("blake3"), Some(&JsonValue::string(digest.to_hex())));
        assert_eq!(fpline_ledger::recovery::registry_digest(&sealed.bundle, name), Some(*digest.as_bytes()));
        let path = format!("ops/registry-{digest}.toml");
        let archived = fs::read_to_string(backup.join(&path)).unwrap();
        assert_eq!(hash::hash(archived.as_bytes()), digest);
        assert_eq!(fs::read_to_string(primary.join(&path)).unwrap(), archived);
        assert_eq!(fpline_registry::profile::canonical(&fpline_registry::profile::parse(&archived).unwrap()), archived);
    }
    node.sessions_mut().bump_policy_epoch();
    who = issue(&mut node);
    let rotated_key = Some("fpline1:sho.deplocal.1:erb:m0:rotated:FY2025:g0");
    let second = call(&mut node, &who, "replay.bundle.prepare", args.clone(), rotated_key);
    assert_eq!(second.exit, ExitCode::Ok, "{}", second.human);
    assert_eq!(second.envelope.data()["bundle_digest"], data["bundle_digest"]);
    let verify = |node: &mut ServiceNode, id: &str| call(node, &who, "replay.bundle.verify", BTreeMap::from([
        ("erb_id".into(), JsonValue::string(id)),
        ("destination".into(), JsonValue::string(backup.to_string_lossy())),
        ("verify_rebuild".into(), JsonValue::Bool(true)),
    ]), None);
    assert_eq!(verify(&mut node, id).envelope.data()["report"], data["backup_report"]);
    let install = |bundle: &fpline_formats::erb::EvidenceRecoveryBundle| {
        let id = bundle.erb_id().unwrap();
        fs::write(backup.join(format!("erb/{id}.erb")), bundle.encode_frame(ERB_CURRENT_VERSION).unwrap()).unwrap();
        id
    };
    // A loose file with exactly the current pin cannot repair a legacy frame.
    let mut no_zone = sealed.bundle.clone();
    no_zone.external_receipts.retain(|r| !r.receipt_id.starts_with("tzif:"));
    let checked = verify(&mut node, &install(&no_zone));
    assert_eq!(checked.exit, ExitCode::Ok, "{}", checked.human);
    for name in ["integrity", "decode"] {
        let class = checked.envelope.data()["report"].get("classes").unwrap().get(name).unwrap();
        assert_eq!(class.get("status"), Some(&JsonValue::string("partial")));
        assert_eq!(class.get("missing"), Some(&JsonValue::Array(vec![
            JsonValue::string("missing_receipt:ops:tz_snapshot"),
            JsonValue::string("forecast_blinding_vault(OPEN-SUB-14)"),
        ])));
    }
    let mut legacy = sealed.bundle.clone();
    legacy.external_receipts.retain(|r| !r.receipt_id.starts_with("registry:"));
    let checked = verify(&mut node, &install(&legacy));
    let report = &checked.envelope.data()["report"];
    let missing = report.get("classes").unwrap().get("decode").unwrap().get("missing").unwrap();
    let JsonValue::Array(items) = missing else { panic!("missing registry evidence must be named") };
    for (name, _) in expected {
        assert!(items.contains(&JsonValue::string(format!("registry:{name}@epoch1"))));
    }
    legacy.registry_epochs.remove("verbs.toml");
    let incomplete = install(&legacy);
    assert_eq!(verify(&mut node, &incomplete).exit, ExitCode::DomainLaw);
    let target = root.join("target");
    let restore = |node: &mut ServiceNode, id: &str| call(node, &who, "replay.restore.run", BTreeMap::from([
        ("digest".into(), JsonValue::string(id)),
        ("source_dir".into(), JsonValue::string(backup.to_string_lossy())),
        ("target".into(), JsonValue::string(target.to_string_lossy())),
    ]), Some("fpline1:sho.deplocal.1:erb:m0:regrestore:FY2025:g0"));
    assert_eq!(restore(&mut node, &incomplete).exit, ExitCode::DomainLaw);
    assert!(!target.exists());
    // A historical document may be intact while this decoder has a different
    // version at the same numeric epoch. Recover the bytes without promoting decode.
    let mut historic = sealed.bundle.clone();
    let text = include_str!("../../../registries/replay_classes.toml").replace("0.1.0", "0.2.0");
    let digest = CanonicalReplayClasses::load(&text).unwrap().digest();
    let bytes = fpline_registry::profile::canonical(&fpline_registry::profile::parse(&text).unwrap());
    let path = format!("ops/registry-{digest}.toml");
    fs::write(backup.join(&path), &bytes).unwrap();
    let slot = historic.external_receipts.binary_search_by(|r| r.receipt_id.as_str().cmp("registry:replay_classes.toml")).unwrap();
    historic.external_receipts[slot].digest = *digest.as_bytes();
    let old = install(&historic);
    let verified = verify(&mut node, &old);
    let restored = restore(&mut node, &old);
    for reply in [&verified, &restored] {
        assert_eq!(reply.exit, ExitCode::Ok, "{}", reply.human);
        let classes = reply.envelope.data()["report"].get("classes").unwrap();
        assert_eq!(classes.get("integrity"), data["backup_report"].get("classes").unwrap().get("integrity"));
        assert_eq!(classes.get("decode").unwrap().get("missing"), Some(&JsonValue::Array(vec![
            JsonValue::string("forecast_blinding_vault(OPEN-SUB-14)"),
            JsonValue::string("registry:replay_classes.toml@epoch1"),
        ])));
    }
    assert_eq!(fs::read_to_string(target.join(&path)).unwrap(), bytes);
    assert_eq!(fs::read(target.join(&lock_path)).unwrap(), lock.as_slice());
    assert_eq!(fs::read(target.join(&tzif_path)).unwrap(), fpline_time::chicago::CHICAGO_TZIF_BYTES);
    assert!(!target.join("franken-stack.lock").exists());
    assert!(!target.join(format!("ops/registry-{}.toml", CanonicalReplayClasses::embedded().digest())).exists());

    // Both new-write guards now fail. An exact committed retry must still
    // return its original evidence without trying to use the path again.
    let newer = call(&mut node, &who, "filing.ingest", BTreeMap::from([
        ("fact_id".into(), JsonValue::string("ff_next")),
        ("company_id".into(), JsonValue::string("C999001")),
        ("amount_mantissa".into(), JsonValue::string("26")),
    ]), None);
    assert_eq!(newer.exit, ExitCode::Ok, "{}", newer.human);
    assert_ne!(newer.envelope.anchor(), fact.envelope.anchor());
    fs::rename(&backup, root.join("offline")).unwrap();
    fs::write(&backup, b"occupied").unwrap();
    let replay = call(&mut node, &who, "replay.bundle.prepare", args, rotated_key);
    assert_eq!(replay.exit, ExitCode::Ok, "{}", replay.human);
    assert_eq!(replay.envelope.data()["already_prepared"], JsonValue::Bool(true));
    let saved = replay.envelope.data()["outcome_json"].as_str().unwrap();
    assert_eq!(fpline_envelope::json::parse(saved.as_bytes()).unwrap(), JsonValue::Object(second.envelope.data().clone()));
    assert_eq!(fs::read(&backup).unwrap(), b"occupied");
}

#[test]
fn service_verifies_and_restores_the_combined_filing_cut() {
    let nanos = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos();
    let root = std::env::temp_dir().join(format!("bd308-{}-{nanos}", std::process::id()));
    let primary = root.join("primary");
    // A legal space in the directory name must survive both prepare and verify.
    let backup = root.join("backup ");
    let target = root.join("restored ");
    fs::create_dir_all(&primary).unwrap();
    let mut ledger = LedgerStore::open(primary.join("ledger"), "local-posix-fs").unwrap();
    let evidence = br#"{"claim_id":"clm_308","point_id":"pt_01","gas_day":"2026-01-15","vintage":0,"qty_mantissa":"3400","qty_scale":2}"#;
    let mut cas = CasStore::open(primary.join("cas")).unwrap();
    let (manifest, _) = cas.put_bytes(evidence).unwrap();
    let chunk = cas.chunk_path(manifest.chunks[0].digest);
    let (registry, _) = cas.put_bytes(b"operator register at original cut").unwrap();
    let registry_chunk = cas.chunk_path(registry.chunks[0].digest);
    drop(cas);
    let entries = [ContextId::CellFil, ContextId::CellReg, ContextId::CellMeas].into_iter().map(|ctx| {
        let delta = if ctx == ContextId::CellMeas {
            DeltaRecord {
                subject: "meas:pt_01:2026-01-15:v0".into(), kind: "meas.vintage".into(),
                lane: "internal".into(), payload: evidence.to_vec(),
                cas_root: Some(manifest.root), refs: vec![],
            }
        } else if ctx == ContextId::CellReg {
            DeltaRecord {
                subject: ctx.to_string(), kind: "bd308".into(), lane: "operator".into(),
                payload: b"sealed".to_vec(), cas_root: Some(registry.root), refs: vec![],
            }
        } else {
            DeltaRecord {
                subject: ctx.to_string(), kind: "bd308".into(), lane: "public".into(),
                payload: b"sealed".to_vec(), cas_root: None, refs: vec![],
            }
        };
        (ctx, format!("batch-{ctx}"), format!("writer-{ctx}"), vec![delta], vec![])
    }).collect();
    let time = TimeEvidence::new(TimeSource::Ntp, Instant::from_unix_seconds(1_700_000_000), Some(1)).unwrap();
    ledger.stage_cross_context("tx-308", entries, "test", hash::hash(b"stack"), time).unwrap();
    let receipts = ledger.commit_staged_transaction("tx-308").unwrap();
    let heads = ledger.all_heads();
    drop(ledger);

    let world = WorldId::ShadowOperator {
        deployment: DeploymentId::new("deplocal").unwrap(), opid: Opid::new(1).unwrap(),
    };
    let mut node = ServiceNode::open(ProcessRole::Daemon, &primary, world.clone(), [0x23; 32], None).unwrap();
    let source_digest = node.projection().canonical_digest().unwrap();
    let credential = node.sessions_mut().issue("operator",
        BTreeSet::from([ServiceRoleCap::OperatorRead, ServiceRoleCap::PublicRead, ServiceRoleCap::RepairAdmin]),
        CallerSurface::InteractiveHuman, "fplined", 1000);
    let mut call = |verb: &str, args, key: Option<&str>| {
        node.dispatch(ServiceRequest {
            credential: credential.clone(), peer_uid: 1000, audience: "fplined".into(),
            verb: verb.into(), args, idempotency_key: key.map(str::to_owned),
        })
    };
    let cut = call("log.verify", BTreeMap::from([
        ("context".into(), JsonValue::string("CELL-FIL")),
    ]), None);
    assert_eq!(cut.exit, ExitCode::Ok, "{}", cut.human);
    let original_id = cut.envelope.anchor().unwrap();
    let archive = format!("ops/{original_id}.json");
    let original = fs::read(primary.join(&archive)).unwrap();
    let key = Some("fpline1:sho.deplocal.1:erb:m0:combined:FY2025:g0");
    let args = BTreeMap::from([
        ("anchor".into(), JsonValue::string(cut.envelope.anchor().unwrap())),
        ("class".into(), JsonValue::string("decode")),
        ("destination".into(), JsonValue::string(backup.to_string_lossy())),
        ("destination_domain".into(), JsonValue::string("backup-host")),
    ]);
    for invalid in [JsonValue::Bool(false), JsonValue::string("  "), JsonValue::string("../elsewhere")] {
        let mut malformed = args.clone();
        malformed.insert("destination".into(), invalid.clone());
        let check = call("replay.bundle.check", malformed.clone(), key);
        assert_eq!(check.exit, ExitCode::Ok);
        assert_eq!(check.envelope.data()["ready"], JsonValue::Bool(false));
        let refused = call("replay.bundle.prepare", malformed, key);
        assert_eq!(refused.exit, ExitCode::Usage, "{}", refused.human);
        assert_eq!(refused.envelope.refusal().unwrap().code(), 201);
        assert!(!backup.exists());
        assert!(!primary.join("erb").exists() || fs::read_dir(primary.join("erb")).unwrap().next().is_none());
        let verify = call("replay.bundle.verify", BTreeMap::from([
            ("erb_id".into(), JsonValue::string("erb_0000000000000000")),
            ("destination".into(), invalid),
        ]), None);
        assert_eq!(verify.exit, ExitCode::Usage);
    }
    let nested = primary.join("ledger/CELL-FIL/gen-999999.seg");
    let occupied = root.join("occupied");
    fs::write(&occupied, b"retained").unwrap();
    for (arg, value, expected) in [
        ("destination", JsonValue::string(nested.to_string_lossy()), ExitCode::DomainLaw),
        ("destination", JsonValue::string(occupied.to_string_lossy()), ExitCode::DomainLaw),
        ("destination", JsonValue::string(root.to_string_lossy()), ExitCode::DomainLaw),
        ("destination_domain", JsonValue::string(" primary-host "), ExitCode::DomainLaw),
        ("destination_domain", JsonValue::string(" "), ExitCode::Usage),
        ("destination_domain", JsonValue::Bool(true), ExitCode::Usage),
        ("include_blinding_vault", JsonValue::string("false"), ExitCode::Usage),
        ("source_dir", JsonValue::string(primary.to_string_lossy()), ExitCode::Usage),
        ("target", JsonValue::string(target.to_string_lossy()), ExitCode::Usage),
        ("expected_digest", JsonValue::string("0".repeat(64)), ExitCode::Usage),
        ("digest", JsonValue::string("0".repeat(64)), ExitCode::Usage),
        ("erb_id", JsonValue::string("erb_0000000000000000"), ExitCode::Usage),
    ] {
        let mut invalid = args.clone();
        invalid.insert(arg.into(), value);
        let checked = call("replay.bundle.check", invalid.clone(), key);
        assert_eq!(checked.exit, ExitCode::Ok, "{}", checked.human);
        assert_eq!(checked.envelope.data()["ready"], JsonValue::Bool(false));
        let refused = call("replay.bundle.prepare", invalid, key);
        assert_eq!(refused.exit, expected, "{}", refused.human);
        assert_eq!(refused.envelope.refusal().unwrap().code(), 201);
        assert!(!nested.exists() && !backup.exists());
        assert_eq!(fs::read(&occupied).unwrap(), b"retained");
        assert!(!primary.join("erb").exists() || fs::read_dir(primary.join("erb")).unwrap().next().is_none());
    }
    let ready = call("replay.bundle.check", args.clone(), key);
    assert_eq!(ready.envelope.data()["ready"], JsonValue::Bool(true));
    let prepared = call("replay.bundle.prepare", args.clone(), key);
    assert_eq!(prepared.exit, ExitCode::Ok, "{}", prepared.human);
    assert!(!root.join("backup").exists());
    let data = prepared.envelope.data();
    let repeated = call("replay.bundle.prepare", args, key);
    assert_eq!(repeated.exit, ExitCode::Ok, "{}", repeated.human);
    assert_eq!(repeated.envelope.data()["already_prepared"], JsonValue::Bool(true));
    let saved = repeated.envelope.data()["outcome_json"].as_str().unwrap();
    assert_eq!(fpline_envelope::json::parse(saved.as_bytes()).unwrap(), JsonValue::Object(data.clone()));
    assert_eq!(data["backup_verified"], JsonValue::Bool(true));
    assert_eq!(data["forecast_recovery"], JsonValue::string("not_required"));
    let local = call("replay.bundle.verify", BTreeMap::from([
        ("erb_id".into(), data["erb_id"].clone()),
        ("destination".into(), JsonValue::string(primary.to_string_lossy())),
    ]), None);
    assert_eq!(local.exit, ExitCode::Ok, "{}", local.human);
    assert_eq!(local.envelope.data()["report"].get("separate_failure_domain"), Some(&JsonValue::Bool(false)));
    assert_eq!(fs::read(backup.join(&archive)).unwrap(), original);
    assert!(!backup.join("ops/node_state.json").exists());
    assert!(!backup.join("published.anchor").exists());
    assert_eq!(data["backup_report"].get("projections_rebuilt_from_genesis"), Some(&JsonValue::Bool(true)));
    assert_eq!(class_status(&data["backup_report"], "decode"), "partial");
    let sealed = fpline_ledger::recovery::load_bundle_by_id_or_digest(
        &backup, data["erb_id"].as_str().unwrap(),
    ).unwrap();
    assert_eq!(sealed.bundle.expected_projection_digest(), Some(source_digest));
    assert!(sealed.bundle.lane_tags.contains("operator"));
    // CELL-REG does not feed the projection. A successful replay and an
    // intentionally excluded vault cannot excuse a lost registry chunk.
    let retained_registry = root.join("retained-registry");
    fs::rename(&registry_chunk, &retained_registry).unwrap();
    let incomplete = root.join("incomplete");
    let gap = call("replay.bundle.prepare", BTreeMap::from([
        ("anchor".into(), JsonValue::string(original_id)),
        ("class".into(), JsonValue::string("integrity")),
        ("destination".into(), JsonValue::string(incomplete.to_string_lossy())),
        ("destination_domain".into(), JsonValue::string("backup-host")),
    ]), Some("fpline1:sho.deplocal.1:erb:m0:registrygap:FY2025:g0"));
    assert_eq!(gap.exit, ExitCode::Ok, "{}", gap.human);
    let gap_data = gap.envelope.data();
    assert_eq!(gap_data["backup_verified"], JsonValue::Bool(false));
    assert_eq!(gap_data["backup_complete"], JsonValue::Bool(false));
    assert_eq!(gap_data["backup_report"].get("projections_rebuilt_from_genesis"), Some(&JsonValue::Bool(true)));
    assert_eq!(class_status(&gap_data["backup_report"], "integrity"), "partial");
    let listed = fpline_ledger::recovery::load_bundle_by_id_or_digest(
        &incomplete, gap_data["erb_id"].as_str().unwrap(),
    ).unwrap();
    assert!(listed.bundle.absence_list.iter().any(|a|
        a.object_ref == format!("cas_chunk:{}", registry.chunks[0].digest)));
    fs::rename(&retained_registry, &registry_chunk).unwrap();
    // No blinding vault was requested. A verified transfer is still partial.
    assert_eq!(data["backup_complete"], JsonValue::Bool(false));
    let requested = root.join("requested-vault");
    assert!(!primary.join("ops/forecast_vault.json").exists());
    let missing = call("replay.bundle.prepare", BTreeMap::from([
        ("anchor".into(), JsonValue::string(cut.envelope.anchor().unwrap())),
        ("class".into(), JsonValue::string("integrity")),
        ("include_blinding_vault".into(), JsonValue::Bool(true)),
        ("destination".into(), JsonValue::string(requested.to_string_lossy())),
        ("destination_domain".into(), JsonValue::string("backup-host")),
    ]), Some("fpline1:sho.deplocal.1:erb:m0:vault:FY2025:g0"));
    assert_eq!(missing.exit, ExitCode::Ok, "{}", missing.human);
    assert_eq!(missing.envelope.data()["backup_verified"], JsonValue::Bool(false));
    assert_eq!(missing.envelope.data()["backup_complete"], JsonValue::Bool(false));
    let verify = BTreeMap::from([
        ("erb_id".into(), data["erb_id"].clone()),
        ("destination".into(), JsonValue::string(backup.to_string_lossy())),
        ("verify_rebuild".into(), JsonValue::Bool(true)),
    ]);
    let rebuild = |reply: &fpline_service::ServiceReply| {
        assert_eq!(reply.exit, ExitCode::Ok, "{}", reply.human);
        reply.envelope.data()["report"].get("projections_rebuilt_from_genesis").cloned().unwrap()
    };
    let checked = call("replay.bundle.verify", verify.clone(), None);
    assert_eq!(rebuild(&checked), JsonValue::Bool(true));
    assert_eq!(class_status(&checked.envelope.data()["report"], "decode"), "partial");
    assert_eq!(data["backup_placement"], JsonValue::string("same_device"));
    assert_eq!(checked.envelope.data()["backup_placement"], JsonValue::string("same_device"));
    let mut relabelled = verify.clone();
    relabelled.insert("destination_domain".into(), JsonValue::string("offsite"));
    let relabelled = call("replay.bundle.verify", relabelled, None);
    assert_eq!(rebuild(&relabelled), JsonValue::Bool(true));
    assert_eq!(relabelled.envelope.data()["backup_placement"], JsonValue::string("domain_mismatch"));

    // The frame can encode more absences than a single service reply.
    // Neither read may turn a failed conversion into empty evidence.
    let mut large = sealed.bundle.clone();
    large.absence_list.extend((0..20).map(|i| fpline_formats::erb::BundleAbsenceEntry {
        object_ref: format!("missing-{i:02}"), reason: "x".repeat(55_000),
    }));
    let large_id = large.erb_id().unwrap();
    let frame = large.encode_frame(ERB_CURRENT_VERSION).unwrap();
    assert!(frame.len() > fpline_envelope::json::MAX_BYTES);
    let relative = format!("erb/{large_id}.erb");
    fs::write(primary.join(&relative), &frame).unwrap();
    fs::write(backup.join(&relative), &frame).unwrap();
    let shown = call("replay.bundle.show",
        BTreeMap::from([("erb_id".into(), JsonValue::string(&large_id))]), None);
    assert_eq!(shown.exit, ExitCode::DomainLaw, "{}", shown.human);
    assert_eq!(shown.envelope.refusal().unwrap().title(), "NoClaimInDomain");
    assert!(shown.envelope.refusal().unwrap().why().starts_with("ErbManifestEncodingFailed: "), "{}", shown.human);
    let mut large_verify = verify.clone();
    large_verify.insert("erb_id".into(), JsonValue::string(&large_id));
    let refused = call("replay.bundle.verify", large_verify, None);
    assert_eq!(refused.exit, ExitCode::DomainLaw, "{}", refused.human);
    assert_eq!(refused.envelope.refusal().unwrap().title(), "NoClaimInDomain");
    assert!(refused.envelope.refusal().unwrap().why().starts_with("ErbReportEncodingFailed: "), "{}", refused.human);
    assert_eq!(fs::read(primary.join(&relative)).unwrap(), frame);
    assert_eq!(fs::read(backup.join(&relative)).unwrap(), frame);
    fs::rename(backup.join(&relative), root.join("large.erb")).unwrap();

    // Registry names are added after the base manifest has been encoded.
    // They must fit in the same bounded reply as the rest of the evidence.
    let mut oversized = sealed.bundle.clone();
    for i in 0..20 {
        oversized.registry_epochs.insert(format!("other-{i}-{}", "x".repeat(55_000)), 1);
    }
    let oversized_id = oversized.erb_id().unwrap();
    let frame = oversized.encode_frame(ERB_CURRENT_VERSION).unwrap();
    fs::write(primary.join(format!("erb/{oversized_id}.erb")), frame).unwrap();
    let shown = call("replay.bundle.show",
        BTreeMap::from([("erb_id".into(), JsonValue::string(&oversized_id))]), None);
    assert_eq!(shown.exit, ExitCode::DomainLaw, "{}", shown.human);
    assert_eq!(shown.envelope.refusal().unwrap().title(), "NoClaimInDomain");
    assert!(shown.envelope.refusal().unwrap().why().starts_with("ErbManifestEncodingFailed: "), "{}", shown.human);

    // Keep valid framing, a matching ID and every file intact. Only the
    // expected result of projecting the authority log is different.
    let mut wrong = sealed.bundle.clone();
    wrong.external_receipts.iter_mut().find(|r| r.receipt_id == PROJECTION_DIGEST_RECEIPT)
        .unwrap().digest[0] ^= 1;
    let wrong_id = wrong.erb_id().unwrap();
    assert_ne!(wrong_id, sealed.erb_id);
    fs::write(backup.join("erb").join(format!("{wrong_id}.erb")), wrong.encode_frame(ERB_CURRENT_VERSION).unwrap()).unwrap();
    let mut wrong_verify = verify.clone();
    wrong_verify.insert("erb_id".into(), JsonValue::string(&wrong_id));
    let mismatch = call("replay.bundle.verify", wrong_verify, None);
    assert_eq!(rebuild(&mismatch), JsonValue::Bool(true));
    assert_eq!(class_status(&mismatch.envelope.data()["report"], "integrity"), "partial");
    assert_eq!(class_status(&mismatch.envelope.data()["report"], "decode"), "not_met");
    let refused_target = root.join("refused");
    let refused = call("replay.restore.run", BTreeMap::from([
        ("digest".into(), JsonValue::string(&wrong_id)),
        ("source_dir".into(), JsonValue::string(backup.to_string_lossy())),
        ("target".into(), JsonValue::string(refused_target.to_string_lossy())),
    ]), Some("fpline1:sho.deplocal.1:erb:m0:mismatch:FY2025:g0"));
    assert_eq!(refused.exit, ExitCode::DomainLaw, "{}", refused.human);
    assert!(refused.human.contains("projection digest"), "{}", refused.human);
    assert!(!refused_target.exists());

    // A short ID authenticates only the first eight bytes. Even a pin with
    // exactly that prefix must be checked against the selected frame.
    let pin = data["bundle_digest"].as_str().unwrap();
    let mut wrong_tail = pin.to_owned();
    wrong_tail.replace_range(63.., if pin.ends_with('0') { "1" } else { "0" });
    let restore_key = Some("fpline1:sho.deplocal.1:erb:m0:restore:FY2025:g0");
    for verb in ["replay.bundle.show", "replay.bundle.verify", "replay.restore.run"] {
        let restore = verb == "replay.restore.run";
        let key = if restore { restore_key } else { None };
        let mut selected = BTreeMap::from([("erb_id".into(), data["erb_id"].clone())]);
        let host = if restore { "source_dir" } else { "destination" };
        selected.insert(host.into(), JsonValue::string(backup.to_string_lossy()));
        if restore {
            selected.insert("target".into(), JsonValue::string(target.to_string_lossy()));
        }
        for name in ["digest", "expected_digest"] {
            let mut forged = selected.clone();
            forged.insert(name.into(), JsonValue::string(&wrong_tail));
            let reply = call(verb, forged, key);
            assert_eq!(reply.exit, ExitCode::DomainLaw, "{verb} {name}: {}", reply.human);
            assert_eq!(reply.envelope.refusal().unwrap().title(), "NoClaimInDomain");
            assert!(reply.envelope.refusal().unwrap().why().starts_with("BundleNotFound: "), "{}", reply.human);
        }
        let mut pinned = selected.clone();
        pinned.insert("digest".into(), data["bundle_digest"].clone());
        let other_host = if restore { "destination" } else { "source_dir" };
        for (name, value) in [
            ("erb_id", JsonValue::string(&wrong_id)),
            ("expected_digest", JsonValue::string(&wrong_tail)),
            ("expected_digest", data["erb_id"].clone()),
            ("expected_digest", JsonValue::string(" ")),
            ("expected_digest", JsonValue::Bool(false)),
            (other_host, JsonValue::string(primary.to_string_lossy())),
        ] {
            let mut conflicting = pinned.clone();
            conflicting.insert(name.into(), value);
            let reply = call(verb, conflicting, key);
            assert_eq!(reply.exit, ExitCode::Usage, "{verb} {name}: {}", reply.human);
            assert_eq!(reply.envelope.refusal().unwrap().title(), "InvalidBundleSelector");
        }
        assert!(!target.exists());
        if !restore {
            selected.insert("expected_digest".into(), JsonValue::string(pin.to_ascii_uppercase()));
            let reply = call(verb, selected, key);
            assert_eq!(reply.exit, ExitCode::Ok, "{verb}: {}", reply.human);
            if verb == "replay.bundle.show" {
                assert_eq!(reply.envelope.data()["bundle_digest"], data["bundle_digest"]);
            } else {
                assert_eq!(reply.envelope.data()["report"].get("erb_id"), Some(&data["erb_id"]));
            }
        }
    }
    let frame = backup.join("erb").join(format!("{}.erb", data["erb_id"].as_str().unwrap()));
    let retained_frame = root.join("retained.erb");
    fs::rename(&frame, &retained_frame).unwrap();
    let mut show = BTreeMap::from([("erb_id".into(), data["erb_id"].clone())]);
    assert_eq!(call("replay.bundle.show", show.clone(), None).exit, ExitCode::Ok);
    show.insert("destination".into(), JsonValue::string(backup.to_string_lossy()));
    assert_eq!(call("replay.bundle.show", show, None).exit, ExitCode::DomainLaw);
    assert_eq!(call("replay.bundle.verify", verify.clone(), None).exit, ExitCode::DomainLaw);
    fs::write(&frame, b"truncated").unwrap();
    assert_eq!(call("replay.bundle.verify", verify.clone(), None).exit, ExitCode::DomainLaw);
    assert_eq!(fs::read(&frame).unwrap(), b"truncated");
    fs::rename(&frame, root.join("truncated.erb")).unwrap();
    fs::rename(retained_frame, frame).unwrap();
    // Losing the measurement source only on the destination must disable
    // decode even with a healthy primary and an intact filing history.
    let chunks = backup.join("cas/chunks");
    let copied = chunks.join(chunk.file_name().unwrap());
    let retained = root.join("retained-chunk");
    fs::rename(&copied, &retained).unwrap();
    assert_eq!(fs::read(&chunk).unwrap(), evidence);
    assert_eq!(rebuild(&call("replay.bundle.verify", verify.clone(), None)), JsonValue::Bool(false));
    assert!(!copied.exists());
    fs::rename(retained, &copied).unwrap();
    let saved_chunks = root.join("retained-chunks");
    fs::rename(&chunks, &saved_chunks).unwrap();
    assert_eq!(rebuild(&call("replay.bundle.verify", verify.clone(), None)), JsonValue::Bool(false));
    assert!(!chunks.exists(), "inspection must never initialize missing CAS directories");
    fs::rename(saved_chunks, &chunks).unwrap();
    assert_eq!(rebuild(&call("replay.bundle.verify", verify.clone(), None)), JsonValue::Bool(true));
    let journal = backup.join("ledger/combiner");
    let saved = root.join("retained");
    fs::rename(&journal, &saved).unwrap();
    assert_eq!(rebuild(&call("replay.bundle.verify", verify, None)), JsonValue::Bool(false));
    assert!(!journal.exists());
    fs::rename(saved, journal).unwrap();
    // No refused selector may consume the restore key or create the target.
    let restored = call("replay.restore.run", BTreeMap::from([
        ("erb_id".into(), data["erb_id"].clone()),
        ("digest".into(), data["bundle_digest"].clone()),
        ("expected_digest".into(), JsonValue::string(pin.to_ascii_uppercase())),
        ("source_dir".into(), JsonValue::string(backup.to_string_lossy())),
        ("target".into(), JsonValue::string(target.to_string_lossy())),
        ("destination_domain".into(), JsonValue::string("restore-host")),
    ]), restore_key);
    assert_eq!(rebuild(&restored), JsonValue::Bool(true));
    assert!(restored.human.contains("partial"));
    assert!(!root.join("restored").exists());
    assert_eq!(fs::read(target.join(&archive)).unwrap(), original);
    let mut reopened = LedgerStore::open(target.join("ledger"), "local-posix-fs").unwrap();
    assert_eq!(reopened.all_heads(), heads);
    assert!(reopened.meas_vintage_is_active("pt_01", "2026-01-15", 0));
    assert_eq!(fs::read(target.join(chunk.strip_prefix(&primary).unwrap())).unwrap(), evidence);
    assert_eq!(reopened.commit_staged_transaction("tx-308").unwrap(), receipts);
    drop(reopened);
    drop(node);

    // A fresh admin process cannot consult the primary's in-memory archive.
    // Keep the original directory out of reach even under its old path.
    fs::rename(&primary, root.join("offline-primary")).unwrap();
    let control = root.join("fresh-admin");
    let mut admin = ServiceNode::open(ProcessRole::Daemon, &control, world.clone(), [0x45; 32], None).unwrap();
    assert!(!control.join(&archive).exists());
    let admin_key = admin.sessions_mut().issue("operator", BTreeSet::from([ServiceRoleCap::RepairAdmin]),
        CallerSurface::InteractiveHuman, "fplined", 1000);
    let recovered = root.join("empty-host");
    let mut recover_to = |destination: &std::path::Path| admin.dispatch(ServiceRequest {
        credential: admin_key.clone(), peer_uid: 1000, audience: "fplined".into(),
        verb: "replay.restore.run".into(),
        args: BTreeMap::from([
            ("digest".into(), data["bundle_digest"].clone()),
            ("source_dir".into(), JsonValue::string(backup.to_string_lossy())),
            ("target".into(), JsonValue::string(destination.to_string_lossy())),
            ("destination_domain".into(), JsonValue::string("new-host")),
        ]),
        idempotency_key: Some("fpline1:sho.deplocal.1:erb:m0:offline:FY2025:g0".into()),
    });
    // The backup is independent of the running admin. A new directory with
    // this name would be mistaken for a ledger generation on admin restart.
    let live = control.join("ledger/CELL-FIL/gen-999999.seg");
    let refused = recover_to(&live);
    assert_eq!(refused.exit, ExitCode::DomainLaw, "{}", refused.human);
    assert_eq!(refused.envelope.refusal().unwrap().title(), "NoClaimInDomain");
    assert!(refused.envelope.refusal().unwrap().why().starts_with("RestoreFailed: "), "{}", refused.human);
    assert!(!live.exists());
    #[cfg(unix)]
    {
        let alias = root.join("admin-alias");
        std::os::unix::fs::symlink(control.join("ledger"), &alias).unwrap();
        let refused = recover_to(&alias.join("CELL-FIL/gen-999999.seg"));
        assert_eq!(refused.exit, ExitCode::DomainLaw, "{}", refused.human);
        assert!(!live.exists());
    }
    let mut recover = || recover_to(&recovered);
    let saved_anchor = root.join("retained-anchor");
    fs::rename(backup.join(&archive), &saved_anchor).unwrap();
    assert_eq!(recover().exit, ExitCode::DomainLaw);
    assert!(!recovered.exists());
    fs::rename(saved_anchor, backup.join(&archive)).unwrap();
    let missing_chunk = root.join("offline-chunk");
    fs::rename(&copied, &missing_chunk).unwrap();
    assert_eq!(recover().exit, ExitCode::DomainLaw);
    assert!(!recovered.exists(), "failed preflight must leave the destination reusable");
    fs::rename(missing_chunk, &copied).unwrap();
    let result = recover();
    assert_eq!(rebuild(&result), JsonValue::Bool(true));
    assert_eq!(class_status(&result.envelope.data()["report"], "decode"), "partial");
    assert_eq!(result.envelope.anchor(), Some(original_id));
    assert_eq!(fs::read(recovered.join(&archive)).unwrap(), original);
    assert_eq!(fs::read(recovered.join(registry_chunk.strip_prefix(&primary).unwrap())).unwrap(),
        b"operator register at original cut");
    #[cfg(unix)]
    for dir in [&backup, &recovered, &recovered.join("ops")] {
        use std::os::unix::fs::PermissionsExt;
        assert_eq!(fs::metadata(dir).unwrap().permissions().mode() & 0o077, 0);
    }
    let mut restarted = ServiceNode::open(ProcessRole::Daemon, &recovered, world.clone(), [0x67; 32], None).unwrap();
    assert_eq!(restarted.ledger().all_heads(), heads);
    let reader = restarted.sessions_mut().issue("reader", BTreeSet::from([ServiceRoleCap::PublicRead]),
        CallerSurface::InteractiveHuman, "fplined", 1000);
    let shown = restarted.dispatch(ServiceRequest {
        credential: reader, peer_uid: 1000, audience: "fplined".into(), verb: "anchor.show".into(),
        args: BTreeMap::from([("anchor".into(), JsonValue::string(original_id))]),
        idempotency_key: None,
    });
    assert_eq!(shown.exit, ExitCode::Ok, "{}", shown.human);
    assert_eq!(shown.envelope.data()["anchor_id"], JsonValue::string(original_id));
    assert!(!primary.exists());

    // The primary failed after the last object landed but before the ERB
    // directory rename. Keep the first, published recovery as a control.
    fs::rename(backup.join(format!("erb/{wrong_id}.erb")), root.join("alternate.erb")).unwrap();
    let pending = backup.join(".erb.pending");
    fs::rename(backup.join("erb"), &pending).unwrap();
    let salvage = root.join("recovered-transfer");
    let agent_key = admin.sessions_mut().issue("agent", BTreeSet::from([ServiceRoleCap::RepairAdmin]),
        CallerSurface::Agent, "fplined", 1000);
    let request = |credential, digest| ServiceRequest {
        credential, peer_uid: 1000, audience: "fplined".into(),
        verb: "replay.restore.run".into(),
        args: BTreeMap::from([
            ("digest".into(), digest),
            ("source_dir".into(), JsonValue::string(backup.to_string_lossy())),
            ("target".into(), JsonValue::string(salvage.to_string_lossy())),
            ("destination_domain".into(), JsonValue::string("new-host")),
        ]),
        idempotency_key: Some("fpline1:sho.deplocal.1:erb:m0:transfer:FY2025:g0".into()),
    };
    let denied = admin.dispatch(request(agent_key, data["bundle_digest"].clone()));
    assert_eq!(denied.exit, ExitCode::Authorization);
    assert_eq!(denied.envelope.refusal().unwrap().code(), 309);
    for (key, exit, code) in [
        (None, ExitCode::Usage, 201),
        (Some("  "), ExitCode::Usage, 201),
        (Some("unscoped"), ExitCode::Usage, 201),
        (Some("fpline1:sho.deplocal.1:restore:m0:transfer:FY2025:g0"), ExitCode::Usage, 201),
        (Some("fpline1:sho.deplocal.2:erb:m0:transfer:FY2025:g0"), ExitCode::Authorization, 305),
    ] {
        let mut attempt = request(admin_key.clone(), data["bundle_digest"].clone());
        attempt.idempotency_key = key.map(str::to_owned);
        let refused = admin.dispatch(attempt);
        assert_eq!(refused.exit, exit, "{key:?} {}", refused.human);
        assert_eq!(refused.envelope.refusal().unwrap().code(), code);
        assert!(!salvage.exists());
    }
    assert_eq!(admin.dispatch(request(admin_key.clone(), data["erb_id"].clone())).exit, ExitCode::DomainLaw);
    assert!(!salvage.exists());
    let mut recover = || admin.dispatch(request(admin_key.clone(), data["bundle_digest"].clone()));
    // This chunk is not projected. Successful disposable replay cannot
    // excuse an incomplete transfer, even when a vault was never requested.
    let registry_copy = backup.join(registry_chunk.strip_prefix(&primary).unwrap());
    fs::rename(&registry_copy, &retained_registry).unwrap();
    assert_eq!(recover().exit, ExitCode::DomainLaw);
    assert!(!salvage.exists());
    fs::rename(retained_registry, &registry_copy).unwrap();
    let from_transfer = recover();
    assert_eq!(rebuild(&from_transfer), JsonValue::Bool(true));
    assert!(from_transfer.human.contains("unpublished transfer"));
    assert_eq!(from_transfer.envelope.data()["report"], result.envelope.data()["report"]);
    assert_eq!(from_transfer.envelope.anchor(), Some(original_id));
    assert_eq!(fs::read(salvage.join(&archive)).unwrap(), original);
    let restored = LedgerStore::open(salvage.join("ledger"), "local-posix-fs").unwrap();
    assert_eq!(restored.all_heads(), heads);
    assert_eq!(fs::read(pending.join(format!("{}.erb", sealed.erb_id))).unwrap(), sealed.frame_bytes);
    assert!(!backup.join("erb").exists() && !primary.exists());

    // The caller lost the reply. Only the persisted outcome is available
    // after restart, with an occupied destination and no source host.
    drop(admin);
    fs::rename(&backup, root.join("offline-backup")).unwrap();
    let mut admin = ServiceNode::open(ProcessRole::Daemon, &control, world, [0x45; 32], None).unwrap();
    let fresh = admin.sessions_mut().issue("operator", BTreeSet::from([ServiceRoleCap::RepairAdmin]),
        CallerSurface::InteractiveHuman, "fplined", 1000);
    let retry = admin.dispatch(request(fresh.clone(), data["bundle_digest"].clone()));
    assert_eq!(retry.exit, ExitCode::Ok, "{}", retry.human);
    assert_eq!(retry.envelope.data()["already_prepared"], JsonValue::Bool(true));
    assert_eq!(retry.envelope.data()["status_ref"], data["erb_id"]);
    let outcome = retry.envelope.data()["outcome_json"].as_str().unwrap();
    assert_eq!(fpline_envelope::json::parse(outcome.as_bytes()).unwrap(),
        JsonValue::Object(from_transfer.envelope.data().clone()));
    let other = root.join("different-target");
    let mut changed = request(fresh, data["bundle_digest"].clone());
    changed.args.insert("target".into(), JsonValue::string(other.to_string_lossy()));
    let conflict = admin.dispatch(changed);
    assert_eq!(conflict.exit, ExitCode::Conflict);
    assert_eq!(conflict.envelope.refusal().unwrap().code(), 560);
    assert!(!other.exists() && !backup.exists());
    assert_eq!(fs::read(salvage.join(&archive)).unwrap(), original);
}
