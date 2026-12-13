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
    assert_eq!(class_status(&data["backup_report"], "decode"), "met");
    // Even a full decode with a working private opening is only a local copy.
    assert_eq!(data["backup_complete"], JsonValue::Bool(false));
    assert_eq!(data["backup_placement"], JsonValue::string("same_device"));
    assert!(copied.human.contains("backup incomplete"), "{}", copied.human);
    let id = data["erb_id"].as_str().unwrap();
    let sealed = fpline_ledger::recovery::load_bundle_by_id_or_digest(&backup, id).unwrap();
    drop(node);
    fs::rename(&primary, root.join("offline")).unwrap();
    let mut admin = ServiceNode::open(ProcessRole::Daemon, &root.join("admin"), world.clone(), [0x42; 32], None).unwrap();
    let key = admin.sessions_mut().issue("owner", BTreeSet::from([
        ServiceRoleCap::OperatorRead, ServiceRoleCap::RepairAdmin,
    ]), CallerSurface::InteractiveHuman, "fplined", 1000);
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
    assert_eq!(class_status(&request(id, false).envelope.data()["report"], "integrity"), "not_met");
    fs::rename(backup.join(vault), root.join("damaged-vault")).unwrap();
    assert_eq!(class_status(&request(id, false).envelope.data()["report"], "integrity"), "partial");
    let missing = request(id, true);
    assert_eq!(missing.exit, ExitCode::DomainLaw);
    assert!(missing.human.contains("forecast_blinding_vault"), "{}", missing.human);
    assert!(!target.exists());
    fs::write(backup.join(vault), &original).unwrap();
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
        assert_eq!(class_status(&request(&partial, false).envelope.data()["report"], "integrity"), "partial");
        let rejected = request(&partial, true);
        assert_eq!(rejected.exit, ExitCode::DomainLaw);
        assert!(rejected.human.contains("CELL-FCST"), "{}", rejected.human);
        assert!(!target.exists());
    }
    assert_eq!(class_status(&request(id, false).envelope.data()["report"], "integrity"), "met");
    let restored = request(id, true);
    assert_eq!(restored.exit, ExitCode::Ok, "{}", restored.human);
    assert_eq!(class_status(&restored.envelope.data()["report"], "decode"), "met");
    assert_eq!(hash::hash(&fs::read(target.join(vault)).unwrap()), hash::hash(&original));
    let restarted = ServiceNode::open(ProcessRole::Daemon, &target, world, [0x43; 32], None).unwrap();
    assert_eq!(restarted.ledger().head(ContextId::CellFcst), head);
    assert!(!primary.exists());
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
    assert_eq!(shown.envelope.refusal().unwrap().title(), "ErbManifestEncodingFailed");
    let mut large_verify = verify.clone();
    large_verify.insert("erb_id".into(), JsonValue::string(&large_id));
    let refused = call("replay.bundle.verify", large_verify, None);
    assert_eq!(refused.exit, ExitCode::DomainLaw, "{}", refused.human);
    assert_eq!(refused.envelope.refusal().unwrap().title(), "ErbReportEncodingFailed");
    assert_eq!(fs::read(primary.join(&relative)).unwrap(), frame);
    assert_eq!(fs::read(backup.join(&relative)).unwrap(), frame);
    fs::rename(backup.join(&relative), root.join("large.erb")).unwrap();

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
    let frame = backup.join("erb").join(format!("{}.erb", data["erb_id"].as_str().unwrap()));
    let retained_frame = root.join("retained.erb");
    fs::rename(&frame, &retained_frame).unwrap();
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
    let restored = call("replay.restore.run", BTreeMap::from([
        ("digest".into(), data["bundle_digest"].clone()),
        ("source_dir".into(), JsonValue::string(backup.to_string_lossy())),
        ("target".into(), JsonValue::string(target.to_string_lossy())),
        ("destination_domain".into(), JsonValue::string("restore-host")),
    ]), Some("fpline1:sho.deplocal.1:erb:m0:restore:FY2025:g0"));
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
    let mut recover = || admin.dispatch(ServiceRequest {
        credential: admin_key.clone(), peer_uid: 1000, audience: "fplined".into(),
        verb: "replay.restore.run".into(),
        args: BTreeMap::from([
            ("digest".into(), data["bundle_digest"].clone()),
            ("source_dir".into(), JsonValue::string(backup.to_string_lossy())),
            ("target".into(), JsonValue::string(recovered.to_string_lossy())),
            ("destination_domain".into(), JsonValue::string("new-host")),
        ]),
        idempotency_key: Some("fpline1:sho.deplocal.1:erb:m0:offline:FY2025:g0".into()),
    });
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
