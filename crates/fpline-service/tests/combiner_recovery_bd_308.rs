//! A sealed filing cut with no ordinary segment must survive all three ERB handlers.
#![forbid(unsafe_code)]

use fpline_core::{DeploymentId, Opid, WorldId, hash};
use fpline_envelope::{ExitCode, JsonValue};
use fpline_ledger::{ContextId, DeltaRecord, LedgerStore};
use fpline_service::{CallerSurface, ProcessRole, ServiceNode, ServiceRequest, ServiceRoleCap};
use fpline_time::{Instant, TimeEvidence, TimeSource};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::time::{SystemTime, UNIX_EPOCH};

#[test]
fn service_verifies_and_restores_the_combined_filing_cut() {
    let nanos = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos();
    let root = std::env::temp_dir().join(format!("bd308-{}-{nanos}", std::process::id()));
    let primary = root.join("primary");
    let backup = root.join("backup");
    let target = root.join("restored");
    fs::create_dir_all(&primary).unwrap();
    let mut ledger = LedgerStore::open(primary.join("ledger"), "local-posix-fs").unwrap();
    let entries = [ContextId::CellFil, ContextId::CellReg].into_iter().map(|ctx| {
        let delta = DeltaRecord {
            subject: ctx.to_string(), kind: "bd308".into(), lane: "public".into(),
            payload: b"sealed".to_vec(), cas_root: None, refs: vec![],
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
    let mut node = ServiceNode::open(ProcessRole::Daemon, &primary, world, [0x23; 32], None).unwrap();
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
    let prepared = call("replay.bundle.prepare", BTreeMap::from([
        ("anchor".into(), JsonValue::string(cut.envelope.anchor().unwrap())),
        ("class".into(), JsonValue::string("decode")),
        ("destination".into(), JsonValue::string(backup.to_string_lossy())),
        ("destination_domain".into(), JsonValue::string("backup-host")),
    ]), Some("fpline1:sho.deplocal.1:erb:m0:combined:FY2025:g0"));
    assert_eq!(prepared.exit, ExitCode::Ok, "{}", prepared.human);
    let data = prepared.envelope.data();
    assert_eq!(data["backup_verified"], JsonValue::Bool(true));
    // No blinding vault was requested. A verified transfer is still partial.
    assert_eq!(data["backup_complete"], JsonValue::Bool(false));
    let verify = BTreeMap::from([
        ("erb_id".into(), data["erb_id"].clone()),
        ("destination".into(), JsonValue::string(backup.to_string_lossy())),
        ("verify_rebuild".into(), JsonValue::Bool(true)),
    ]);
    let rebuild = |reply: &fpline_service::ServiceReply| {
        assert_eq!(reply.exit, ExitCode::Ok, "{}", reply.human);
        reply.envelope.data()["report"].get("projections_rebuilt_from_genesis").cloned().unwrap()
    };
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
    let mut reopened = LedgerStore::open(target.join("ledger"), "local-posix-fs").unwrap();
    assert_eq!(reopened.all_heads(), heads);
    assert_eq!(reopened.commit_staged_transaction("tx-308").unwrap(), receipts);
}
