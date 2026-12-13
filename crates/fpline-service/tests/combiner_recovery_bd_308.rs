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

#[test]
fn service_verifies_and_restores_the_combined_filing_cut() {
    let nanos = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos();
    let root = std::env::temp_dir().join(format!("bd308-{}-{nanos}", std::process::id()));
    let primary = root.join("primary");
    let backup = root.join("backup");
    let target = root.join("restored");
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
    let prepared = call("replay.bundle.prepare", BTreeMap::from([
        ("anchor".into(), JsonValue::string(cut.envelope.anchor().unwrap())),
        ("class".into(), JsonValue::string("decode")),
        ("destination".into(), JsonValue::string(backup.to_string_lossy())),
        ("destination_domain".into(), JsonValue::string("backup-host")),
    ]), Some("fpline1:sho.deplocal.1:erb:m0:combined:FY2025:g0"));
    assert_eq!(prepared.exit, ExitCode::Ok, "{}", prepared.human);
    let data = prepared.envelope.data();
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
    fs::rename(retained_registry, &registry_chunk).unwrap();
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
    let mut restarted = ServiceNode::open(ProcessRole::Daemon, &recovered, world, [0x67; 32], None).unwrap();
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
}
