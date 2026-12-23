//! `BD-308` Layer-R filesystem recovery tests (`fpline_ledger::recovery`):
//! - real `LedgerStore` segment + CAS chunk/root + blinding-vault bundle preparation;
//! - separate-failure-domain backup copy & destination verification;
//! - single-byte chunk corruption (`NotMet`) & removed segment (`Partial`);
//! - five-step empty-host restore ignoring copied `projection/` files (`§39.5`) & non-empty target refusal;
//! - metamorphic `prepare -> backup -> restore -> re-prepare` digest invariance.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

use fpline_core::hash::hash;
use fpline_formats::CodecError;
use fpline_formats::erb::{ERB_CURRENT_VERSION, EvidenceRecoveryBundle, ReplayClass, ReplayClassStatus};
use fpline_ledger::batch::{ContextId, DeltaRecord};
use fpline_ledger::recovery::{
    PrepareBundleInput, PreparedErbArtifact, RecoveryError, RestoreReportCheck,
    backup_bundle_to_domain, backup_bundle_with_rebuild,
    load_bundle_by_id_or_digest, read_verified_bundle_context,
    prepare_recovery_bundle, prepare_recovery_bundle_with_projection, restore_bundle_to_empty_host,
    verify_bundle_at_destination,
};
use fpline_ledger::store::LedgerStore;
use fpline_object::{CasManifest, CasStore, ObSealRecord};
use fpline_projection::{
    DEFAULT_AMOUNT_SCALE, ProjectionBatch, ProjectionCut, ProjectionEvent, ProjectionStore,
    RegisteredScale, delta_codec::decode_tariff_delta_payload,
};
use fpline_runtime::DurabilityClass;
use fpline_time::{Instant, TimeEvidence, TimeSource};

fn temp_dir(tag: &str) -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let p = std::env::temp_dir().join(format!(
        "fpline_bd308_rec_{tag}_{}_{nanos}",
        std::process::id()
    ));
    fs::create_dir_all(&p).expect("create temp dir");
    p
}

fn hex32(bytes: &[u8; 32]) -> String {
    let mut s = String::with_capacity(64);
    for b in bytes {
        use std::fmt::Write as _;
        let _ = write!(&mut s, "{b:02x}");
    }
    s
}

fn make_input(domain: &str, include_vault: bool) -> PrepareBundleInput {
    PrepareBundleInput {
        anchor_id: "anc_2026_12_05_000100".into(),
        anchor_digest: *hash(b"anchor:100").as_bytes(),
        world_id: "sho.deplocal.1".into(),
        requested_class: ReplayClass::Decode,
        stack_lock_digest: *hash(b"Cargo.lock:bd308").as_bytes(),
        registry_epochs: BTreeMap::from([
            ("gates.toml".into(), 1),
            ("replay_classes.toml".into(), 1),
            ("verbs.toml".into(), 1),
        ]),
        failure_domain_id: domain.into(),
        include_blinding_vault: include_vault,
        absence_list: Vec::new(),
        extra_lanes: BTreeSet::new(),
    }
}

fn tariff() -> DeltaRecord {
    DeltaRecord {
        subject: "tariff-308".into(), kind: "tariff.doc".into(), lane: "public".into(),
        cas_root: None, refs: Vec::new(),
        payload: br#"{"tariff_id":"tariff-308","body":"Interstate transportation"}"#.to_vec(),
    }
}

fn rebuild_filings(dir: &std::path::Path, bundle: &EvidenceRecoveryBundle) -> Result<[u8; 32], String> {
    let history = read_verified_bundle_context(dir, bundle, ContextId::CellFil)
        .map_err(|e| e.to_string())?;
    let mut batches = Vec::new();
    for batch in history {
        let mut events = Vec::new();
        for d in &batch.deltas {
            match d.kind.as_str() {
                "tariff.doc" => {
                    let row = decode_tariff_delta_payload(batch.seq, d.cas_root, &d.payload)
                        .ok_or("invalid tariff")?;
                    events.push(ProjectionEvent::UpsertTariffText(row));
                }
                "commit" | "filing" => {} // No projection event for these ledger markers.
                other => return Err(format!("unexpected filing delta {other}")),
            }
        }
        batches.push(ProjectionBatch {
            context: batch.context.to_string(), seq: batch.seq,
            batch_digest: *batch.digest().as_bytes(), events,
        });
    }
    let head = batches.last().ok_or("missing filing batch")?.seq;
    let cut = ProjectionCut::from_heads(bundle.anchor_id.clone(), BTreeMap::from([("CELL-FIL".into(), head)]));
    let scale = RegisteredScale::new("amount", DEFAULT_AMOUNT_SCALE).map_err(|e| e.to_string())?;
    let mut store = ProjectionStore::open_segments(scale);
    let receipt = store.rebuild_from_log(&batches, cut).map_err(|e| e.to_string())?;
    assert_eq!(receipt.batches_replayed, head);
    assert_eq!(store.canonical_digest().unwrap(), receipt.projection_digest);
    Ok(receipt.projection_digest)
}

fn commit_pair(store: &mut LedgerStore, id: &str) {
    let entries = [ContextId::CellFil, ContextId::CellFcst].into_iter().map(|ctx| {
        let record = DeltaRecord {
            subject: format!("{ctx}-{id}"), kind: "commit".into(),
            lane: if ctx == ContextId::CellFcst { "internal" } else { "public" }.into(),
            cas_root: None, refs: vec![], payload: id.as_bytes().to_vec(),
        };
        (ctx, format!("batch-{ctx}-{id}"), format!("writer-{ctx}"), vec![record], vec![])
    }).collect();
    let time = TimeEvidence::new(TimeSource::Manual, Instant::from_unix_seconds(1_796_083_200), Some(1)).unwrap();
    store.stage_cross_context(id, entries, "rev1", hash(b"Cargo.lock:bd308"), time).unwrap();
    assert_eq!(store.commit_staged_transaction(id).unwrap().len(), 2);
}

#[test]
fn combined_only_backup_pins_each_decision_snapshot_and_checkpoint_before_restore() {
    let source = temp_dir("combined");
    let destination = temp_dir("combined-backup");
    let target = temp_dir("combined-target");
    let mut store = LedgerStore::open(source.join("ledger"), "local-posix-fs").unwrap();
    commit_pair(&mut store, "first");
    let first = store.head(ContextId::CellFil);
    commit_pair(&mut store, "second");
    let last = store.head(ContextId::CellFil);
    fs::create_dir(source.join("ops")).unwrap();
    fs::write(source.join("ops/forecast_vault.json"), b"{}").unwrap();
    // The live writer still owns its exclusive lock. Preparation must not open
    // a second writer, and the cut has no ordinary segment generations.
    let prepared = prepare_recovery_bundle(&source, make_input("backup", true)).unwrap();
    let bundle = &prepared.bundle;
    assert_eq!(bundle.segments.len(), 4);
    assert!(bundle.segments.iter().all(|s| s.context.starts_with("combiner:") && s.format_version == 2));
    assert!(bundle.lane_tags.contains("internal"));
    assert!(bundle.absence_list.is_empty());
    assert_eq!(bundle.external_receipts.len(), 4);
    assert_eq!(bundle.external_receipts.iter().filter(|r| r.receipt_id.starts_with("ledger_commit:")).count(), 2);
    assert!(bundle.external_receipts.iter().any(|r| r.receipt_id == "ledger:combiner.heads"));
    assert!(bundle.external_receipts.iter().any(|r|
        r.receipt_id == "ops:forecast_vault.json" && r.digest == *hash(b"{}").as_bytes()));
    let versions = BTreeSet::from([1, 2]);
    let epochs = &bundle.registry_epochs;
    let report = backup_bundle_to_domain(&source, &prepared, &destination, "origin", "backup",
        &versions, epochs).unwrap();
    assert_eq!(report.class_statuses[&ReplayClass::Integrity], ReplayClassStatus::Met);
    assert!(!report.projections_rebuilt_from_genesis);
    assert_eq!(report.class_statuses[&ReplayClass::Decode].tag(), "not_met");
    let root = destination.join("ledger");
    let journal = root.join("combiner");
    let lock = root.join(".ledger.lock");
    if lock.exists() {
        fs::rename(&lock, destination.join("retained.lock")).unwrap();
    }
    let verify = || verify_bundle_at_destination(&destination, &prepared.frame_bytes,
        "origin", "backup", &versions, epochs, false, 0).unwrap();
    let read = || read_verified_bundle_context(&destination, bundle, ContextId::CellFil);
    let recovered = read().unwrap();
    assert_eq!(recovered.len(), 2);
    assert_eq!([recovered[0].digest(), recovered[1].digest()], [first.digest, last.digest]);
    let mut files = Vec::new();
    for s in &bundle.segments {
        files.push((journal.join(format!("segment-{}.seg", hex32(&s.digest))),
            format!("missing_segment:{}#{}", s.context, s.seq)));
    }
    for r in &bundle.external_receipts {
        if r.receipt_id == "ops:forecast_vault.json" {
            continue;
        }
        let path = if let Some(name) = r.receipt_id.strip_prefix("ledger_commit:") {
            journal.join(name)
        } else {
            assert_eq!(r.receipt_id, "ledger:combiner.heads");
            root.join("combiner.heads")
        };
        files.push((path, format!("missing_receipt:{}", r.receipt_id)));
    }
    assert_eq!(files.len(), 7);
    for (index, (path, missing_name)) in files.iter().enumerate() {
        let saved = destination.join(format!("saved-{index}"));
        fs::rename(path, &saved).unwrap();
        let report = verify();
        assert!(matches!(&report.class_statuses[&ReplayClass::Integrity],
            ReplayClassStatus::Partial { missing } if missing.contains(missing_name)), "{missing_name}");
        assert!(read().is_err());
        assert!(restore_bundle_to_empty_host(&destination, &prepared.frame_bytes,
            Some(&prepared.bundle_digest_hex), &target, "origin", "restored", &versions, epochs,
            |_| -> Result<bool, String> { panic!("an incomplete cut must not reach projection rebuild") }).is_err());
        assert_eq!(fs::read_dir(&target).unwrap().count(), 0);
        let mut bad = fs::read(&saved).unwrap();
        bad[0] ^= 1;
        fs::write(path, &bad).unwrap();
        assert_eq!(verify().class_statuses[&ReplayClass::Integrity].tag(), "not_met");
        assert_eq!(fs::read(path).unwrap(), bad);
        fs::rename(path, destination.join(format!("damaged-{index}"))).unwrap();
        fs::rename(saved, path).unwrap();
    }
    assert!(!lock.exists());
    let report = restore_bundle_to_empty_host(&destination, &prepared.frame_bytes,
        Some(&prepared.bundle_digest_hex), &target, "origin", "restored", &versions, epochs, |dir| {
            let opened = LedgerStore::open(dir.join("ledger"), "local-posix-fs").map_err(|e| e.to_string())?;
            assert_eq!(opened.head(ContextId::CellFil), last);
            assert_eq!(opened.head(ContextId::CellFcst), store.head(ContextId::CellFcst));
            rebuild_filings(dir, bundle).map(|_| true)
        }).unwrap();
    assert_eq!(report.class_statuses[&ReplayClass::Decode], ReplayClassStatus::Met);
    let again = prepare_recovery_bundle(&target, make_input("next", true)).unwrap();
    assert_eq!(again.bundle_digest_hex, prepared.bundle_digest_hex);
}

#[test]
fn fresh_copy_reconstructs_an_ancestor_but_backup_verification_requires_the_file() {
    let base = temp_dir("materialize-ancestor");
    let primary = base.join("primary");
    let backup = base.join("backup");
    let target = base.join("target");
    let mut ledger = LedgerStore::open(primary.join("ledger"), "local-posix-fs").unwrap();
    let ctx = ContextId::CellFil;
    commit_pair(&mut ledger, "ancestor");
    let ancestor = ledger.active_segment_path(ctx);
    let expected = fs::read(&ancestor).unwrap();
    commit_pair(&mut ledger, "successor");
    let prepare = || prepare_recovery_bundle(&primary, make_input("backup", false)).unwrap();
    let original = prepare();
    fs::rename(&ancestor, base.join("saved-ancestor")).unwrap();
    let cut = prepare();
    assert_eq!(cut.frame_bytes, original.frame_bytes);
    let versions = BTreeSet::from([1, 2]);
    let epochs = &cut.bundle.registry_epochs;
    let copy = || backup_bundle_to_domain(&primary, &cut, &backup, "origin", "backup", &versions, epochs).unwrap();
    let complete = copy();
    let member = backup.join(ancestor.strip_prefix(&primary).unwrap());
    assert_eq!(fs::read(&member).unwrap(), expected);
    assert!(!ancestor.exists());
    fs::rename(&member, base.join("lost")).unwrap();
    let missing = copy();
    assert!(matches!(&missing.class_statuses[&ReplayClass::Integrity],
        ReplayClassStatus::Partial { missing } if missing.contains(&"missing_segment:combiner:CELL-FIL#1".to_owned())));
    assert!(read_verified_bundle_context(&backup, &cut.bundle, ctx).is_err());
    let restore = || restore_bundle_to_empty_host(
        &backup, &cut.frame_bytes, Some(&cut.bundle_digest_hex), &target, "origin", "restore",
        &versions, epochs, |dir| rebuild_filings(dir, &cut.bundle).map(Some),
    );
    assert!(restore().is_err());
    assert!(!target.exists() && !member.exists());
    fs::rename(base.join("lost"), &member).unwrap();
    assert_eq!(copy(), complete);
    restore().unwrap();
    assert_eq!(fs::read(target.join(ancestor.strip_prefix(&primary).unwrap())).unwrap(), expected);
    let reopened = LedgerStore::open(target.join("ledger"), "local-posix-fs").unwrap();
    assert_eq!(reopened.all_heads(), ledger.all_heads());
}

#[test]
fn backup_materializes_reviewed_members_but_never_heals_a_damaged_backup() {
    let base = temp_dir("reviewed-member");
    let primary = base.join("source");
    let backup = base.join("backup");
    let target = base.join("restored");
    let ledger = primary.join("ledger");
    fs::create_dir_all(primary.join("ops")).unwrap();
    fs::write(primary.join("ops/forecast_vault.json"), b"{}").unwrap();
    let mut store = LedgerStore::open(&ledger, "local-posix-fs").unwrap();
    let ctx = ContextId::CellFil;
    let append = |writer: &mut LedgerStore, id: &str| {
        let time = TimeEvidence::new(TimeSource::Manual, Instant::from_unix_seconds(1_796_083_200), Some(1)).unwrap();
        writer.append_batch(ctx, id, "writer-CELL-FIL", "rev1", hash(b"Cargo.lock:bd308"),
            DurabilityClass::Durable, vec![tariff()], vec![], Some(time)).unwrap();
    };
    append(&mut store, "before");
    commit_pair(&mut store, "committed");
    let committed = store.commit_staged_transaction("committed").unwrap();
    let member = store.active_segment_path(ctx);
    assert_eq!(member.parent().unwrap(), ledger.join("combiner"));
    let pristine = fs::read(&member).unwrap();
    let mut damaged = pristine.clone();
    damaged.extend_from_slice(&[0xfa, 0xce]);
    fs::rename(&member, base.join("original-member")).unwrap();
    fs::write(&member, &damaged).unwrap();
    let prepare = || prepare_recovery_bundle(&primary, make_input("backup", true));
    assert!(prepare().is_err(), "shorter history cannot reconstruct the committed member");
    let (diagnosis, evidence) = store.inspect_active_segment(ctx).unwrap();
    assert_eq!(evidence, damaged);
    let plan = store.repair_prepare(ctx, &diagnosis, vec![]).unwrap();
    assert_eq!(plan.verified_prefix_seq, store.head(ctx).seq);
    let repair = store.repair_run(&plan, plan.plan_digest).unwrap();
    assert_eq!(repair.retained_old_segment, member);
    append(&mut store, "after");
    let heads = store.all_heads();
    drop(store);
    let prepared = prepare().unwrap();
    let versions = BTreeSet::from([1, 2]);
    let epochs = &prepared.bundle.registry_epochs;
    let copy = |dir: &std::path::Path| backup_bundle_with_rebuild(&primary, &prepared, dir,
        "origin", "backup", &versions, epochs, Some(&rebuild_filings)).unwrap();

    // Orphaned staging files are not part of any committed transaction.
    let orphan = format!("combiner/segment-{}.seg", hash(b"unpublished"));
    fs::write(ledger.join(&orphan), b"unpublished").unwrap();
    assert_eq!(copy(&backup).class_statuses[&ReplayClass::Decode], ReplayClassStatus::Met);
    assert_eq!(fs::read(&member).unwrap(), damaged);
    let relative = member.strip_prefix(&primary).unwrap();
    let copied = backup.join(relative);
    assert_eq!(fs::read(&copied).unwrap(), pristine);
    assert!(!backup.join("ledger").join(&orphan).exists());
    assert!(!backup.join("ledger/.ledger.lock").exists());
    fs::rename(&member, base.join("retained-damage")).unwrap();
    assert_eq!(prepare().unwrap().frame_bytes, prepared.frame_bytes);
    let second = base.join("second");
    assert_eq!(copy(&second).class_statuses[&ReplayClass::Integrity], ReplayClassStatus::Met);
    assert_eq!(fs::read(second.join(relative)).unwrap(), pristine);
    assert!(!member.exists());

    // Even with the same verified prefix on the destination, the promised
    // member itself has to survive. Retry must not fill it in from the primary.
    let saved = base.join("saved-member");
    fs::rename(&copied, &saved).unwrap();
    for corrupt in [false, true] {
        if corrupt {
            fs::write(&copied, &damaged).unwrap();
        }
        let report = copy(&backup);
        assert_eq!(report.class_statuses[&ReplayClass::Integrity].tag(),
            if corrupt { "not_met" } else { "partial" });
        assert!(!report.projections_rebuilt_from_genesis);
        assert!(restore_bundle_to_empty_host(&backup, &prepared.frame_bytes, Some(&prepared.bundle_digest_hex),
            &target, "origin", "restored", &versions, epochs,
            |_| -> Result<bool, String> { panic!("incomplete backup reached restore") }).is_err());
        assert!(!target.exists());
        assert_eq!(copied.exists(), corrupt);
    }
    assert_eq!(fs::read(&copied).unwrap(), damaged);
    fs::rename(&copied, base.join("retained-copy")).unwrap();
    fs::rename(&saved, &copied).unwrap();
    fs::write(backup.join("ledger").join(&orphan), b"unpublished").unwrap();
    let restored = restore_bundle_to_empty_host(&backup, &prepared.frame_bytes, Some(&prepared.bundle_digest_hex),
        &target, "origin", "restored", &versions, epochs,
        |dir| rebuild_filings(dir, &prepared.bundle).map(Some)).unwrap();
    assert_eq!(restored.class_statuses[&ReplayClass::Decode], ReplayClassStatus::Met);
    assert!(!target.join("ledger").join(&orphan).exists());
    assert!(!target.join("ledger/.ledger.lock").exists());
    let mut reopened = LedgerStore::open(target.join("ledger"), "local-posix-fs").unwrap();
    assert_eq!(reopened.all_heads(), heads);
    assert_eq!(reopened.commit_staged_transaction("committed").unwrap(), committed);
    assert_eq!(prepare_recovery_bundle(&target, make_input("backup", true)).unwrap().frame_bytes,
        prepared.frame_bytes);
}

#[test]
fn generation_retirement_is_pinned_and_a_pending_retirement_stays_local() {
    use fpline_ledger::{ContextHead, F2Disposition};
    let base = temp_dir("retirement");
    let primary = base.join("primary");
    let backup = base.join("backup");
    let mut store = LedgerStore::open(primary.join("ledger"), "local-posix-fs").unwrap();
    let ctx = ContextId::CellFil;
    let time = TimeEvidence::new(TimeSource::Manual, Instant::from_unix_seconds(1_796_083_200), Some(1)).unwrap();
    store.append_batch(ctx, "fil-1", "writer-fil", "rev1", hash(b"stack"),
        DurabilityClass::Durable, vec![tariff()], vec![], Some(time)).unwrap();
    let original = fs::read(store.active_segment_path(ctx)).unwrap();
    let disposition = F2Disposition::StoppedPossiblyCommitted {
        context: ctx, verified_prefix_seq: 0, verified_head_digest: ContextHead::GENESIS.digest,
        damaged_seq: 1, source_digest: hash(&original), reason: "reviewed loss".into(),
    };
    let plan = store.repair_prepare(ctx, &disposition, vec!["anc_0000000000000001".into()]).unwrap();
    let receipt = store.repair_run(&plan, plan.plan_digest).unwrap();
    assert_eq!(receipt.new_generation, 2);
    drop(store);
    let marker = "ledger/CELL-FIL/gen-000002.retirement";
    let pending = "ledger/CELL-FIL/gen-000003.retirement";
    let bytes = fs::read(primary.join(marker)).unwrap();
    fs::write(primary.join(pending), &bytes).unwrap();
    let prepared = prepare_recovery_bundle(&primary, make_input("backup", false)).unwrap();
    let versions = BTreeSet::from([1, 2]);
    let epochs = &prepared.bundle.registry_epochs;
    let id = "ledger_retirement:CELL-FIL:2";
    assert!(prepared.bundle.external_receipts.iter().any(|r|
        r.receipt_id == id && r.digest == *hash(&bytes).as_bytes()));
    let copy = || backup_bundle_to_domain(&primary, &prepared, &backup, "origin", "backup", &versions, epochs).unwrap();
    copy();
    assert_eq!(fs::read(backup.join(marker)).unwrap(), bytes);
    assert!(!backup.join(pending).exists());
    let saved = base.join("original-retirement");
    fs::rename(backup.join(marker), &saved).unwrap();
    assert!(matches!(&copy().class_statuses[&ReplayClass::Integrity],
        ReplayClassStatus::Partial { missing } if missing.contains(&format!("missing_receipt:{id}"))));
    fs::write(backup.join(marker), [0x35; 32]).unwrap();
    assert_eq!(copy().class_statuses[&ReplayClass::Integrity].tag(), "not_met");
    let target = base.join("refused");
    assert!(restore_bundle_to_empty_host(&backup, &prepared.frame_bytes, None, &target,
        "origin", "restored", &versions, epochs,
        |_| -> Result<bool, String> { panic!("damaged retirement reached restore") }).is_err());
    assert!(!target.exists());

    // A pre-receipt bundle can still recover the exact sealed generations.
    // Its loose retirement file must not be installed as an authorization.
    let mut legacy = prepared.bundle.clone();
    legacy.external_receipts.retain(|r| r.receipt_id != id);
    let frame = legacy.encode_frame(ERB_CURRENT_VERSION).unwrap();
    fs::write(backup.join("erb").join(format!("{}.erb", legacy.erb_id().unwrap())), &frame).unwrap();
    let report = restore_bundle_to_empty_host(&backup, &frame, None, &target,
        "origin", "restored", &versions, epochs, |dir| {
            let reopened = LedgerStore::open(dir.join("ledger"), "local-posix-fs").map_err(|e| e.to_string())?;
            assert_eq!(reopened.head(ctx), ContextHead::GENESIS);
            Ok(false)
        }).unwrap();
    assert!(!report.projections_rebuilt_from_genesis);
    assert_eq!(report.class_statuses[&ReplayClass::Integrity].tag(), "partial");
    assert!(!target.join(marker).exists());
    assert_eq!(fs::read(backup.join(marker)).unwrap(), [0x35; 32]);
}

#[test]
fn retired_generations_bind_evidence_without_replaying_the_repaired_suffix() {
    use fpline_ledger::{ContextHead, F2Disposition};
    let base = temp_dir("retired-evidence");
    let primary = base.join("primary");
    let mut cas = CasStore::open(primary.join("cas")).unwrap();
    let (object, _) = cas.put_bytes(b"retired source").unwrap();
    let ctx = ContextId::CellSrc;
    let mut store = LedgerStore::open(primary.join("ledger"), "local-posix-fs").unwrap();
    let time = TimeEvidence::new(TimeSource::Manual, Instant::from_unix_seconds(1_796_083_200), Some(1)).unwrap();
    let delta = DeltaRecord {
        subject: "retired".into(), kind: "source".into(), lane: "operator".into(),
        cas_root: Some(object.root), refs: vec![], payload: object.root.as_bytes().to_vec(),
    };
    store.append_batch(ctx, "src-1", "writer-src", "rev1", hash(b"stack"),
        DurabilityClass::Durable, vec![delta], vec![], Some(time)).unwrap();
    let old = store.active_segment_path(ctx);
    let relative = "ledger/CELL-SRC/gen-000001.seg";
    assert_eq!(old, primary.join(relative));
    let original = fs::read(&old).unwrap();
    let mut damaged = original.clone();
    damaged[4 + fpline_formats::frame::HEADER_LEN] ^= 1;
    fs::write(&old, &damaged).unwrap();
    let diagnosis = store.log_verify_segment(ctx, 0, false).unwrap();
    assert!(matches!(diagnosis, F2Disposition::StoppedPossiblyCommitted { verified_prefix_seq: 0, .. }));
    let plan = store.repair_prepare(ctx, &diagnosis, vec!["anc_0000000000000001".into()]).unwrap();
    assert_eq!(store.repair_run(&plan, plan.plan_digest).unwrap().new_generation, 2);
    assert_eq!(store.head(ctx), ContextHead::GENESIS);
    drop(store);

    let versions = BTreeSet::from([1, 2]);
    let prepare = || prepare_recovery_bundle(&primary, make_input("backup", false)).unwrap();
    let copy = |artifact: &PreparedErbArtifact, dir: &std::path::Path| backup_bundle_to_domain(
        &primary, artifact, dir, "origin", "backup", &versions, &artifact.bundle.registry_epochs,
    );
    let partial = prepare();
    assert_eq!(partial.bundle.segments.len(), 1);
    assert_eq!(partial.bundle.segments[0].seq, 2);
    assert_eq!(partial.bundle.absence_list.len(), 1);
    let loss = &partial.bundle.absence_list[0];
    assert_eq!(loss.object_ref, "retired_segment:CELL-SRC#1");
    assert!(loss.reason.contains(&hash(&damaged).to_hex()));
    let quarantine = base.join("partial");
    let report = copy(&partial, &quarantine).unwrap();
    assert!(matches!(&report.class_statuses[&ReplayClass::Integrity],
        ReplayClassStatus::Partial { missing } if missing.iter().any(|m| m.contains(&loss.object_ref))));
    assert_eq!(fs::read(&old).unwrap(), damaged);
    assert!(!quarantine.join(relative).exists());
    assert!(read_verified_bundle_context(&quarantine, &partial.bundle, ctx).unwrap().is_empty());

    // A second unreadable file at the same path is a different loss.
    let retained = base.join("retained-damage");
    fs::rename(&old, &retained).unwrap();
    fs::write(&old, &damaged[..damaged.len() - 1]).unwrap();
    let stale = base.join("stale");
    assert!(matches!(copy(&partial, &stale), Err(RecoveryError::Io(m)) if m.contains("sealed recovery cut")));
    assert!(!stale.exists());
    assert_eq!(fs::read(retained).unwrap(), damaged);

    // Recovering the earlier bytes restores their classification and CAS
    // obligations, but does not undo the reviewed switch to generation two.
    fs::rename(&old, base.join("shortened")).unwrap();
    fs::write(&old, &original).unwrap();
    fs::rename(cas.root_path(object.root), base.join("saved-root")).unwrap();
    let gap = prepare();
    assert_eq!(gap.bundle.segments.len(), 2);
    assert!(gap.bundle.lane_tags.contains("operator"));
    assert_eq!(gap.bundle.absence_list.len(), 1);
    let root_id = format!("cas_root:{}", object.root);
    assert_eq!(gap.bundle.absence_list[0].object_ref, root_id);
    fs::rename(base.join("saved-root"), cas.root_path(object.root)).unwrap();
    let full = prepare();
    assert!(full.bundle.absence_list.is_empty());
    let backup = base.join("backup");
    copy(&full, &backup).unwrap();
    let epochs = &full.bundle.registry_epochs;
    let verify = |bundle: &EvidenceRecoveryBundle| {
        let frame = install_frame(&backup, bundle, ERB_CURRENT_VERSION);
        verify_bundle_at_destination(&backup, &frame, "origin", "backup", &versions, epochs, false, 0)
    };
    let mut omitted = gap.bundle;
    omitted.absence_list.clear();
    assert!(matches!(verify(&omitted), Err(RecoveryError::Io(m)) if m.contains(&root_id)));
    let mut downgraded = full.bundle.clone();
    assert!(downgraded.lane_tags.remove("operator"));
    assert!(matches!(verify(&downgraded), Err(RecoveryError::Codec(CodecError::InvalidField("lane_join")))));

    let target = base.join("restored");
    restore_bundle_to_empty_host(&backup, &full.frame_bytes, Some(&full.bundle_digest_hex), &target,
        "origin", "restore", &versions, epochs, |dir| {
            let reopened = LedgerStore::open(dir.join("ledger"), "local-posix-fs").map_err(|e| e.to_string())?;
            assert_eq!(reopened.head(ctx), ContextHead::GENESIS);
            Ok(false)
        }).unwrap();
    assert_eq!(fs::read(target.join(relative)).unwrap(), original);
    assert_eq!(prepare_recovery_bundle(&target, make_input("backup", false)).unwrap().frame_bytes, full.frame_bytes);

    // A matching receipt for unreadable archived bytes cannot make them
    // decodable. Also bind a valid empty footer to its directory context.
    let foreign = fpline_ledger::batch::encode_segment(ContextId::CellFil, &[], 2).unwrap().0;
    for bytes in [damaged, foreign] {
        let mut invalid = full.bundle.clone();
        let retired = invalid.segments.iter_mut().find(|s| s.seq == 1).unwrap();
        retired.digest = *hash(&bytes).as_bytes();
        retired.byte_len = bytes.len() as u64;
        fs::write(backup.join(relative), bytes).unwrap();
        assert!(matches!(verify(&invalid), Err(RecoveryError::Io(m)) if m.contains("invalid retained")));
    }
}

// Install a self-consistent frame so a refusal tests the contents of the
// inventory, rather than a missing file, stale checksum or wrong bundle ID.
/// Check a restored object from its chunk files alone. Opening a store there
/// would create the journal these tests show is missing.
fn check_chunks(object: &CasManifest, chunks: &std::path::Path) {
    let read = |c: &fpline_object::ChunkRef| {
        fs::read(chunks.join(format!("{}.chunk", c.digest))).map_err(Box::<dyn std::error::Error>::from)
    };
    object.check_payload(read, |_| Ok(())).unwrap();
}

fn install_frame(dir: &std::path::Path, bundle: &EvidenceRecoveryBundle, version: u16) -> Vec<u8> {
    let frame = bundle.encode_frame(version).unwrap();
    let id = bundle.erb_id().unwrap();
    fs::write(dir.join("erb").join(format!("{id}.erb")), &frame).unwrap();
    frame
}

#[test]
fn stack_lock_is_pinned_before_backup_and_rechecked_without_the_primary() {
    use fpline_ledger::recovery::prepare_recovery_bundle_with_policy;

    let base = temp_dir("stack");
    let primary = base.join("primary");
    let backup = base.join("backup");
    let target = base.join("target");
    let lock = include_bytes!("../../../franken-stack.lock");
    let digest = hash(lock);
    let path = format!("ops/franken-stack-{digest}.lock");
    fs::create_dir_all(primary.join("ops")).unwrap();
    fs::write(primary.join("ops/forecast_vault.json"), b"{}").unwrap();
    let mut writer = LedgerStore::open(primary.join("ledger"), "local-posix-fs").unwrap();
    commit_pair(&mut writer, "stack-archive");
    drop(writer);
    let mut input = make_input("backup", true);
    input.stack_lock_digest = *digest.as_bytes();
    let prepare = |bytes: &[u8]| prepare_recovery_bundle_with_policy(
        &primary, input.clone(), None, None, &BTreeMap::new(), Some(bytes),
    );
    assert!(matches!(prepare(b"other lock"), Err(RecoveryError::BundleDigestMismatch { .. })));
    assert!(matches!(prepare(&vec![0; 4 * 1024 * 1024 + 1]), Err(RecoveryError::Io(m)) if m.contains("oversized")));
    assert!(!primary.join("erb").exists());
    let sealed = prepare(lock).unwrap();
    assert_eq!(prepare(lock).unwrap().frame_bytes, sealed.frame_bytes);
    let versions = BTreeSet::from([1, 2]);
    let epochs = &input.registry_epochs;
    let copy = || backup_bundle_with_rebuild(&primary, &sealed, &backup, "origin", "backup",
        &versions, epochs, Some(&rebuild_filings));
    let saved = base.join("saved.lock");
    fs::rename(primary.join(&path), &saved).unwrap();
    assert!(matches!(copy(), Err(RecoveryError::Io(m)) if m.contains("missing sealed ops:franken-stack.lock")));
    assert!(!backup.exists());
    fs::rename(&saved, primary.join(&path)).unwrap();
    let full = copy().unwrap();
    assert_eq!(full.class_statuses[&ReplayClass::Decode], ReplayClassStatus::Met);
    assert_eq!(fs::read(backup.join(&path)).unwrap(), lock.as_slice());
    fs::rename(&primary, base.join("offline")).unwrap();
    let verify = || verify_bundle_at_destination(&backup, &sealed.frame_bytes, "origin", "backup",
        &versions, epochs, Some(rebuild_filings(&backup, &sealed.bundle).unwrap()), 0);
    let restore = |dir: &std::path::Path| restore_bundle_to_empty_host(&backup, &sealed.frame_bytes,
        Some(&sealed.bundle_digest_hex), dir, "origin", "restore", &versions, epochs,
        |dir| rebuild_filings(dir, &sealed.bundle).map(Some));

    fs::rename(backup.join(&path), &saved).unwrap();
    fs::write(backup.join(&path), b"different lock").unwrap();
    assert!(matches!(&verify().unwrap().class_statuses[&ReplayClass::Integrity],
        ReplayClassStatus::NotMet { reason } if reason.contains("ops:franken-stack.lock")));
    assert!(matches!(restore(&target), Err(RecoveryError::BundleDigestMismatch { .. })));
    assert!(!target.exists());
    fs::rename(backup.join(&path), base.join("corrupt.lock")).unwrap();
    let partial = base.join("partial");
    let report = verify().unwrap();
    for class in [ReplayClass::Integrity, ReplayClass::Decode] {
        assert_eq!(report.class_statuses[&class], ReplayClassStatus::Partial {
            missing: vec!["missing_receipt:ops:franken-stack.lock".into()],
        });
    }
    assert_eq!(restore(&partial).unwrap(), report);
    assert!(!partial.join(&path).exists());
    fs::rename(&saved, backup.join(&path)).unwrap();
    assert_eq!(restore(&target).unwrap(), full);
    assert_eq!(fs::read(target.join(&path)).unwrap(), lock.as_slice());
}

#[test]
fn registry_bytes_are_pinned_across_retry_loss_and_restore() {
    use fpline_ledger::recovery::{prepare_recovery_bundle_with_registries, registry_digest};
    let base = temp_dir("registries");
    let primary = base.join("primary");
    let backup = base.join("backup");
    let mut writer = LedgerStore::open(primary.join("ledger"), "local-posix-fs").unwrap();
    commit_pair(&mut writer, "registry");
    let name = "replay_classes.toml";
    let original = include_str!("../../../registries/replay_classes.toml");
    let mut input = make_input("backup", false);
    input.registry_epochs = BTreeMap::from([(name.to_owned(), 1)]);
    let prepare = |text: &str| prepare_recovery_bundle_with_registries(
        &primary, input.clone(), None, None, &BTreeMap::from([(name.to_owned(), text.to_owned())]),
    ).unwrap();
    let first = prepare(original);
    let digest = hash(original.as_bytes());
    assert_eq!(registry_digest(&first.bundle, name), Some(*digest.as_bytes()));
    let path = format!("ops/registry-{digest}.toml");
    let versions = BTreeSet::from([1, 2]);
    let epochs = &input.registry_epochs;
    let copy = |dir: &std::path::Path| backup_bundle_to_domain(
        &primary, &first, dir, "origin", "backup", &versions, epochs,
    );
    let report = copy(&backup).unwrap();
    assert_eq!(fs::read_to_string(backup.join(&path)).unwrap(), original);
    // Different bytes with the same name and epoch must not overwrite the first cut.
    let updated = original.replace("0.1.0", "0.2.0");
    let next = prepare(&updated);
    assert_ne!(first.erb_id, next.erb_id);
    assert_eq!(first.erb_id, prepare(original).erb_id);
    assert_eq!(fs::read_to_string(primary.join(&path)).unwrap(), original);
    let retained = base.join("retained");
    fs::rename(primary.join(&path), &retained).unwrap();
    let fresh = base.join("fresh");
    assert!(copy(&fresh).is_err());
    assert!(!fresh.exists());
    assert_eq!(copy(&backup).unwrap(), report);
    let restore = |target: &std::path::Path| restore_bundle_to_empty_host(
        &backup, &first.frame_bytes, Some(&first.bundle_digest_hex), target, "origin", "restore",
        &versions, epochs, |dir| rebuild_filings(dir, &first.bundle).map(Some),
    );
    fs::write(backup.join(&path), &updated).unwrap();
    let damaged = copy(&backup).unwrap();
    assert!(matches!(&damaged.class_statuses[&ReplayClass::Integrity],
        ReplayClassStatus::NotMet { reason } if reason.contains("registry:replay_classes.toml")));
    assert!(matches!(restore(&fresh), Err(RecoveryError::BundleDigestMismatch { .. })));
    assert!(!fresh.exists());
    fs::rename(backup.join(&path), base.join("damaged")).unwrap();
    let missing = copy(&backup).unwrap();
    assert!(matches!(&missing.class_statuses[&ReplayClass::Integrity],
        ReplayClassStatus::Partial { missing } if missing.iter().any(|s| s == "missing_receipt:registry:replay_classes.toml")));
    assert!(!backup.join(&path).exists());
    let partial = base.join("partial");
    assert_eq!(restore(&partial).unwrap().class_statuses[&ReplayClass::Integrity],
        missing.class_statuses[&ReplayClass::Integrity]);
    assert!(!partial.join(&path).exists());
    fs::rename(retained, backup.join(&path)).unwrap();
    restore(&fresh).unwrap();
    assert_eq!(fs::read_to_string(fresh.join(&path)).unwrap(), original);
    assert!(!fresh.join(format!("ops/registry-{}.toml", hash(updated.as_bytes()))).exists());

    // A separate restore has identical evidence but does not hold the lock.
    #[cfg(unix)]
    {
        let target = base.join("swapped");
        let retained_target = base.join("retained-target");
        let result = restore_bundle_to_empty_host(
            &backup, &first.frame_bytes, Some(&first.bundle_digest_hex), &target, "origin", "restore",
            &versions, epochs, |dir| {
                let rebuilt = rebuild_filings(dir, &first.bundle)?;
                fs::rename(dir, &retained_target).unwrap();
                fs::rename(&fresh, dir).unwrap();
                Ok(Some(rebuilt))
            },
        );
        assert!(matches!(result, Err(RecoveryError::Io(e)) if e.contains("locked recovery directory changed")));
        for dir in [target, retained_target] {
            assert_eq!(fs::read_to_string(dir.join(&path)).unwrap(), original);
        }
    }
}

#[test]
fn retained_objects_without_ledger_references_require_all_chunks_and_raw_digest() {
    let base = temp_dir("cas-only");
    let primary = base.join("primary");
    fs::create_dir_all(primary.join("ops")).unwrap();
    fs::write(primary.join("ops/forecast_vault.json"), b"{}").unwrap();
    let mut cas = CasStore::open_with_chunk_size(primary.join("cas"), 4).unwrap();
    let (object, seal) = cas.put_bytes(b"abcdabcdX").unwrap();
    let common = object.chunks[0].digest;
    assert_eq!(common, object.chunks[1].digest);
    let prepare = || prepare_recovery_bundle(&primary, make_input("backup", true));

    // The frame CRC and Merkle tree both pass. Only the ordered payload
    // check can detect this error. No bundle may be published on failure.
    let path = cas.root_path(object.root);
    let mut wrong = object.clone();
    wrong.raw_sha256[0] ^= 1;
    let bad_bytes = wrong.encode_frame().unwrap();
    fs::write(&path, &bad_bytes).unwrap();
    assert!(matches!(prepare(), Err(RecoveryError::Io(m)) if m.contains("SHA-256 mismatch")));
    assert!(!primary.join("erb").exists());
    fs::write(&path, object.encode_frame().unwrap()).unwrap();
    let full = prepare().unwrap();
    assert!(full.bundle.segments.is_empty());
    assert!(full.bundle.absence_list.is_empty());
    let versions = BTreeSet::from([1, 2]);
    let epochs = &full.bundle.registry_epochs;
    let copy = |artifact: &PreparedErbArtifact, dir: &std::path::Path| {
        backup_bundle_to_domain(&primary, artifact, dir, "origin", "backup", &versions, epochs)
    };
    let saved = base.join("retained");
    fs::rename(cas.chunk_path(common), &saved).unwrap();
    let gap = prepare().unwrap();
    let missing = format!("cas_chunk:{common}");
    assert_eq!(gap.bundle.absence_list.len(), 1);
    assert_eq!(gap.bundle.absence_list[0].object_ref, missing);
    fs::rename(&saved, cas.chunk_path(common)).unwrap();
    let partial = base.join("partial");
    let report = copy(&gap, &partial).unwrap();
    assert!(matches!(&report.class_statuses[&ReplayClass::Integrity],
        ReplayClassStatus::Partial { missing: items } if items.len() == 1 && items[0].contains(&missing)));
    assert!(!partial.join(format!("cas/chunks/{common}.chunk")).exists());

    let backup = base.join("full");
    assert_eq!(copy(&full, &backup).unwrap().class_statuses[&ReplayClass::Integrity], ReplayClassStatus::Met);
    let verify = |bytes: &[u8]| verify_bundle_at_destination(
        &backup, bytes, "origin", "backup", &versions, epochs, false, 0,
    );
    // The omitted chunk happens to be on disk. Its presence cannot repair
    // the incomplete manifest or authorize installing the object.
    let mut omitted = gap.bundle;
    omitted.absence_list.clear();
    let frame = install_frame(&backup, &omitted, ERB_CURRENT_VERSION);
    assert!(matches!(verify(&frame), Err(RecoveryError::Io(m)) if m.contains(&missing)));
    let target = base.join("refused");
    let restore = restore_bundle_to_empty_host(&backup, &frame, None, &target, "origin", "restore",
        &versions, epochs, |_| -> Result<bool, String> { panic!("incomplete object reached replay") });
    assert!(matches!(restore, Err(RecoveryError::Io(m)) if m.contains(&missing)));
    assert!(!target.exists());

    // Loss of a whole journal is still a named absence. Recovery must
    // neither initialize it nor stop checking the surviving payload.
    let journal = backup.join("cas/journal");
    fs::rename(&journal, base.join("saved-journal")).unwrap();
    let report = verify(&full.frame_bytes).unwrap();
    let missing_seal = format!("missing_receipt:cas_seal:{seal}.obseal");
    assert_eq!(report.class_statuses[&ReplayClass::Integrity],
        ReplayClassStatus::Partial { missing: vec![missing_seal] });
    assert!(!journal.exists());
    let restored = base.join("restored");
    let result = restore_bundle_to_empty_host(&backup, &full.frame_bytes, Some(&full.bundle_digest_hex),
        &restored, "origin", "restore", &versions, epochs, |_| Ok(false)).unwrap();
    assert_eq!(result.class_statuses[&ReplayClass::Integrity], report.class_statuses[&ReplayClass::Integrity]);
    check_chunks(&object, &restored.join("cas/chunks"));
    assert!(!restored.join("cas/journal").exists());
    assert!(!journal.exists());

    let mut resealed = full.bundle.clone();
    let root_id = format!("cas_root:{}", object.root);
    resealed.external_receipts.iter_mut().find(|r| r.receipt_id == root_id).unwrap().digest =
        *hash(&bad_bytes).as_bytes();
    fs::write(backup.join(format!("cas/roots/{}.root", object.root)), bad_bytes).unwrap();
    let frame = install_frame(&backup, &resealed, ERB_CURRENT_VERSION);
    assert!(matches!(verify(&frame), Err(RecoveryError::Io(m)) if m.contains("SHA-256 mismatch")));
}

#[test]
fn recovery_caps_inventory_reads_before_hashing_or_decoding() {
    use fpline_formats::{erb::MAX_ERB_BODY_BYTES, frame};
    use fpline_object::{CHUNK_SIZE, cas::MAX_MANIFEST_BYTES};
    let overhead = frame::HEADER_LEN + frame::CHECKSUM_LEN;
    let base = temp_dir("oversized");
    let primary = base.join("primary");
    let mut cas = CasStore::open(primary.join("cas")).unwrap();
    let (object, seal) = cas.put_bytes(b"bounded").unwrap();
    let prepare = || prepare_recovery_bundle(&primary, make_input("backup", false));
    let prepared = prepare().unwrap();
    let versions = BTreeSet::from([1, 2]);
    let epochs = &prepared.bundle.registry_epochs;
    for (path, limit) in [
        (cas.chunk_path(object.chunks[0].digest), CHUNK_SIZE),
        (cas.root_path(object.root), MAX_MANIFEST_BYTES + overhead),
        (primary.join(format!("cas/journal/{seal}.obseal")), MAX_MANIFEST_BYTES + overhead),
        (prepared.bundle_path.clone(), MAX_ERB_BODY_BYTES + overhead),
    ] {
        let original = fs::read(&path).unwrap();
        fs::OpenOptions::new().write(true).open(&path).unwrap().set_len(limit as u64 + 1).unwrap();
        let error = if path == prepared.bundle_path {
            load_bundle_by_id_or_digest(&primary, &prepared.erb_id).unwrap_err()
        } else {
            prepare().unwrap_err()
        };
        let cap = format!("exceeds {limit}-byte cap");
        assert!(matches!(error, RecoveryError::Io(m) if m.contains(&cap)));
        let result = verify_bundle_at_destination(&primary, &prepared.frame_bytes, "origin", "backup",
            &versions, epochs, false, 0);
        assert!(matches!(result, Err(RecoveryError::Io(m)) if m.contains(&cap)));
        fs::write(path, original).unwrap();
    }
    assert_eq!(prepare().unwrap().frame_bytes, prepared.frame_bytes);
}

#[test]
fn historical_seals_must_decode_under_their_own_restartable_names() {
    let dir = temp_dir("cas-seals");
    let mut cas = CasStore::open(dir.join("cas")).unwrap();
    let (object, seal) = cas.put_bytes(b"history").unwrap();
    // A committed journal record may outlive a collected root.
    fs::rename(cas.root_path(object.root), dir.join("old-root")).unwrap();
    let prepare = || prepare_recovery_bundle(&dir, make_input("backup", false));
    let sealed = prepare().unwrap();
    assert!(sealed.bundle.absence_list.is_empty());
    let journal = dir.join("cas/journal");
    let path = journal.join(format!("{seal}.obseal"));
    let mut record = ObSealRecord::decode_frame(&fs::read(&path).unwrap()).unwrap();
    record.obligation_id = "obseal_00000002".into();
    assert_ne!(record.obligation_id, seal);
    let bytes = record.encode_frame().unwrap();
    fs::write(&path, &bytes).unwrap();
    let mut mislabeled = sealed.bundle;
    assert_eq!(mislabeled.external_receipts.len(), 1);
    mislabeled.external_receipts[0].digest = *hash(&bytes).as_bytes();
    let frame = install_frame(&dir, &mislabeled, ERB_CURRENT_VERSION);
    let result = verify_bundle_at_destination(&dir, &frame, "origin", "backup",
        &BTreeSet::from([1, 2]), &mislabeled.registry_epochs, false, 0);
    assert!(matches!(result, Err(RecoveryError::Io(m)) if m.contains("invalid CAS journal filename")));

    // Reload needs a representable next obligation number.
    record.obligation_id = format!("obseal_{}", u64::MAX);
    fs::rename(path, dir.join("previous-seal")).unwrap();
    fs::write(journal.join(format!("{}.obseal", record.obligation_id)), record.encode_frame().unwrap()).unwrap();
    assert!(matches!(prepare(), Err(RecoveryError::Io(m)) if m.contains("invalid CAS journal filename")));
}

#[test]
fn ledger_cas_references_survive_missing_files_and_exclude_later_objects() {
    let base = temp_dir("cas-coverage");
    let primary = base.join("primary");
    fs::create_dir_all(primary.join("ops")).unwrap();
    fs::write(primary.join("ops/forecast_vault.json"), b"{}").unwrap();
    let mut cas = CasStore::open_with_chunk_size(primary.join("cas"), 4).unwrap();
    let (a, seal) = cas.put_bytes(b"same-A").unwrap();
    let (b, _) = cas.put_bytes(b"same-B").unwrap();
    let common = a.chunks[0].digest;
    assert_eq!(b.chunks[0].digest, common);
    let mut store = LedgerStore::open(primary.join("ledger"), "local-posix-fs").unwrap();
    let time = TimeEvidence::new(TimeSource::Manual, Instant::from_unix_seconds(1_796_083_200), Some(1)).unwrap();
    let deltas = [a.root, b.root].into_iter().map(|root| DeltaRecord {
        subject: root.to_hex(), kind: "source".into(), lane: "operator".into(),
        cas_root: Some(root), refs: vec![], payload: root.as_bytes().to_vec(),
    }).collect();
    store.append_batch(ContextId::CellSrc, "batch-source", "writer-src", "rev1", hash(b"stack"),
        DurabilityClass::Durable, deltas, vec![], Some(time)).unwrap();
    let prepare = || prepare_recovery_bundle(&primary, make_input("backup", true));
    let full = prepare().unwrap();
    let versions = BTreeSet::from([1, 2]);
    let epochs = &full.bundle.registry_epochs;
    let copy = |prepared: &PreparedErbArtifact, dir: &std::path::Path| backup_bundle_to_domain(
        &primary, prepared, dir, "origin", "backup", &versions, epochs,
    );
    assert!(full.bundle.absence_list.is_empty());
    assert!(full.bundle.lane_tags.contains("operator"));
    let journal = format!("cas/journal/{seal}.obseal");
    assert!(full.bundle.external_receipts.iter().any(|r| r.receipt_id == format!("cas_seal:{seal}.obseal")));

    let saved = base.join("retained");
    fs::rename(cas.chunk_path(common), &saved).unwrap();
    let gap = prepare().unwrap();
    assert_eq!(gap.bundle.absence_list.len(), 1);
    assert_eq!(gap.bundle.absence_list[0].object_ref, format!("cas_chunk:{common}"));
    fs::rename(&saved, cas.chunk_path(common)).unwrap();
    let partial = base.join("partial");
    let report = copy(&gap, &partial).unwrap();
    assert!(matches!(&report.class_statuses[&ReplayClass::Integrity],
        ReplayClassStatus::Partial { missing } if missing.len() == 1 && missing[0].contains(&common.to_hex())));
    assert!(!partial.join(format!("cas/chunks/{common}.chunk")).exists());

    fs::rename(cas.root_path(a.root), &saved).unwrap();
    let root_gap = prepare().unwrap();
    assert_eq!(root_gap.bundle.absence_list.len(), 1);
    assert_eq!(root_gap.bundle.absence_list[0].object_ref, format!("cas_root:{}", a.root));
    fs::rename(&saved, cas.root_path(a.root)).unwrap();
    let root_partial = base.join("root-partial");
    assert_eq!(copy(&root_gap, &root_partial).unwrap().class_statuses[&ReplayClass::Integrity].tag(), "partial");
    assert!(!root_partial.join(format!("cas/roots/{}.root", a.root)).exists());

    // Valid Merkle data and valid frame checksums cannot attest the raw SHA.
    let mut wrong = a.clone();
    wrong.raw_sha256[0] ^= 1;
    fs::write(cas.root_path(a.root), wrong.encode_frame().unwrap()).unwrap();
    assert!(prepare().is_err());
    fs::write(cas.root_path(a.root), b.encode_frame().unwrap()).unwrap();
    assert!(matches!(prepare(), Err(RecoveryError::BundleDigestMismatch { .. })));
    fs::write(cas.root_path(a.root), a.encode_frame().unwrap()).unwrap();
    assert_eq!(prepare().unwrap().frame_bytes, full.frame_bytes);

    let (later, late_id) = cas.put_bytes(b"late").unwrap();
    let backup = base.join("full");
    assert_eq!(copy(&full, &backup).unwrap().class_statuses[&ReplayClass::Integrity], ReplayClassStatus::Met);
    assert_eq!(fs::read(backup.join(&journal)).unwrap(), fs::read(primary.join(&journal)).unwrap());
    assert!(!backup.join(format!("cas/journal/{late_id}.obseal")).exists());
    assert!(!backup.join(format!("cas/roots/{}.root", later.root)).exists());
    assert!(!backup.join(format!("cas/chunks/{}.chunk", later.chunks[0].digest)).exists());
    CasStore::inspect_existing(backup.join("cas"), |copy| {
        assert_eq!(copy.verify_object(a.root).unwrap(), a);
        assert_eq!(copy.verify_object(b.root).unwrap(), b);
    }).unwrap();

    // The segment context has no minimum operator label. Only replay
    // reveals that the enclosed deltas require it, on both live versions.
    let mut labels = full.bundle.clone();
    labels.lane_tags.insert("review".into());
    assert_eq!(read_verified_bundle_context(&backup, &labels, ContextId::CellSrc).unwrap().len(), 1);
    assert!(labels.lane_tags.remove("operator"));
    assert!(matches!(read_verified_bundle_context(&backup, &labels, ContextId::CellSrc),
        Err(RecoveryError::Codec(CodecError::InvalidField("lane_join")))));
    for version in [1, ERB_CURRENT_VERSION] {
        let frame = install_frame(&backup, &labels, version);
        let check = verify_bundle_at_destination(&backup, &frame, "origin", "backup", &versions, epochs, false, 0);
        assert!(matches!(check, Err(RecoveryError::Codec(CodecError::InvalidField("lane_join")))));
        let target = base.join(format!("downgraded-v{version}"));
        let restore = restore_bundle_to_empty_host(&backup, &frame, None, &target, "origin", "restore",
            &versions, epochs, |_| -> Result<bool, String> { panic!("downgraded bundle reached replay") });
        assert!(matches!(restore, Err(RecoveryError::Codec(CodecError::InvalidField("lane_join")))));
        assert!(!target.exists());
    }

    // Simulate older inventories that silently omitted a reachable item.
    // Even with the missing bytes on disk, a valid frame cannot hide the gap.
    for (idx, mut incomplete) in [gap.bundle, root_gap.bundle, full.bundle.clone()].into_iter().enumerate() {
        incomplete.absence_list.clear();
        if idx == 2 {
            incomplete.cas_objects[0].byte_len += 1;
        }
        let bytes = install_frame(&backup, &incomplete, ERB_CURRENT_VERSION);
        let check = verify_bundle_at_destination(&backup, &bytes, "origin", "backup", &versions, epochs, false, 0);
        assert!(matches!(check, Err(RecoveryError::Io(ref m))
            if m.contains("unlisted ledger evidence") || m.contains("wrong byte length")));
        let target = base.join(format!("refused-{idx}"));
        assert!(restore_bundle_to_empty_host(&backup, &bytes, None, &target, "origin", "restore",
            &versions, epochs, |_| -> Result<bool, String> { panic!("incomplete manifest reached restore") }).is_err());
        assert!(!target.exists());
    }
    fs::write(backup.join(&journal), b"changed").unwrap();
    let check = copy(&full, &backup).unwrap();
    assert_eq!(check.class_statuses[&ReplayClass::Integrity].tag(), "not_met");
    assert_eq!(fs::read(backup.join(journal)).unwrap(), b"changed");
}

#[test]
fn fresh_backup_refuses_new_losses_without_consuming_the_destination() {
    let base = temp_dir("retry-source");
    let primary = base.join("primary");
    let backup = base.join("backup");
    let vault = primary.join("ops/forecast_vault.json");
    fs::create_dir_all(primary.join("ops")).unwrap();
    fs::write(&vault, b"{}").unwrap();
    let mut store = LedgerStore::open(primary.join("ledger"), "local-posix-fs").unwrap();
    commit_pair(&mut store, "retry");
    drop(store);
    let mut cas = CasStore::open(primary.join("cas")).unwrap();
    let (object, seal) = cas.put_bytes(b"sealed evidence").unwrap();
    let chunk = cas.chunk_path(object.chunks[0].digest);
    let root = cas.root_path(object.root);
    drop(cas);
    let journal = format!("cas/journal/{seal}.obseal");
    let prepared = prepare_recovery_bundle(&primary, make_input("backup", true)).unwrap();
    let versions = BTreeSet::from([1, 2]);
    let epochs = &prepared.bundle.registry_epochs;
    let copy = || backup_bundle_to_domain(&primary, &prepared, &backup, "origin", "backup", &versions, epochs);
    let saved = base.join("saved");
    for (path, reason) in [
        (primary.clone(), "missing recovery source"),
        (primary.join("ledger"), "ledger contents differ"),
        (vault, "ops:forecast_vault.json"),
        (chunk, "missing sealed CAS chunk"),
        (root, "cas_root:"),
        (primary.join(&journal), "cas_seal:"),
        (primary.join("cas"), "missing sealed CAS chunk"),
    ] {
        fs::rename(&path, &saved).unwrap();
        let err = copy().unwrap_err();
        assert!(matches!(&err, RecoveryError::Io(m) if m.contains(reason)), "{path:?}: {err:?}");
        assert!(!backup.exists(), "source loss at {path:?} consumed the destination");
        fs::rename(&saved, &path).unwrap();
    }

    // A loose entry must fail before even an empty existing directory
    // receives a ledger. Correcting the source alone makes the retry safe.
    fs::create_dir(&backup).unwrap();
    let loose = primary.join("cas/journal/unlisted-directory");
    fs::create_dir(&loose).unwrap();
    assert!(matches!(copy(), Err(RecoveryError::Io(m)) if m.contains("non-regular")));
    assert_eq!(fs::read_dir(&backup).unwrap().count(), 0);
    fs::rename(loose, base.join("unlisted")).unwrap();
    let original = copy().unwrap();
    assert_eq!(original.class_statuses[&ReplayClass::Integrity], ReplayClassStatus::Met);
    fs::rename(&primary, &saved).unwrap();
    assert_eq!(copy().unwrap(), original);

    // Loss on the sole remaining copy still permits an honest partial restore.
    fs::rename(backup.join(&journal), base.join("lost-seal")).unwrap();
    let missing_seal = format!("missing_receipt:cas_seal:{seal}.obseal");
    let target = base.join("restore");
    let restored = restore_bundle_to_empty_host(&backup, &prepared.frame_bytes, Some(&prepared.bundle_digest_hex),
        &target, "origin", "recovery", &versions, epochs,
        |dir| rebuild_filings(dir, &prepared.bundle).map(Some)).unwrap();
    for report in [copy().unwrap(), restored] {
        assert_eq!(report.class_statuses[&ReplayClass::Integrity],
            ReplayClassStatus::Partial { missing: vec![missing_seal.clone()] });
    }
    assert!(!target.join(journal).exists());
    assert_eq!(fs::read(target.join(format!("cas/chunks/{}.chunk", object.chunks[0].digest))).unwrap(),
        b"sealed evidence");
}

#[test]
#[cfg(unix)]
fn resume_rejects_foreign_or_damaged_files_and_preserves_matching_inodes() {
    use std::os::unix::fs::{MetadataExt, PermissionsExt, symlink};

    let base = temp_dir("resume");
    let primary = base.join("primary");
    let backup = base.join("backup");
    let vault = "ops/forecast_vault.json";
    fs::create_dir_all(primary.join("ops")).unwrap();
    fs::write(primary.join(vault), b"private evidence").unwrap();
    let mut writer = LedgerStore::open(primary.join("ledger"), "local-posix-fs").unwrap();
    commit_pair(&mut writer, "resume");
    let mut cas = CasStore::open(primary.join("cas")).unwrap();
    let (obj, _) = cas.put_bytes(b"payload").unwrap();
    let prepared = prepare_recovery_bundle(&primary, make_input("backup", true)).unwrap();
    let versions = BTreeSet::from([1, 2]);
    let epochs = &prepared.bundle.registry_epochs;
    let copy = |p| backup_bundle_with_rebuild(&primary, p, &backup, "origin", "backup",
        &versions, epochs, Some(&rebuild_filings));
    let complete = copy(&prepared).unwrap();
    assert_eq!(complete.class_statuses[&ReplayClass::Decode], ReplayClassStatus::Met);
    let published = backup.join("erb");
    let pending = backup.join(".erb.pending");
    let heads = backup.join("ledger/combiner.heads");
    let chunk = backup.join(format!("cas/chunks/{}.chunk", obj.chunks[0].digest));
    let keys = backup.join(vault);
    let frame = format!("{}.erb", prepared.erb_id);
    let retained = [chunk.clone(), keys.clone(), heads.clone(), published.join(&frame)];
    let inodes = |paths: &[PathBuf; 4]| paths.each_ref().map(|p| fs::metadata(p).unwrap().ino());
    let original = inodes(&retained);

    // Recreate a pre-publication tree with one missing file. The missing
    // file must remain absent until all surviving evidence passes inspection.
    fs::rename(&published, &pending).unwrap();
    let root = backup.join(format!("cas/roots/{}.root", obj.root));
    fs::rename(&root, base.join("saved-root")).unwrap();
    let unchanged = || {
        assert!(!published.exists());
        assert!(!root.exists());
        assert_eq!(fs::read(pending.join(&frame)).unwrap(), prepared.frame_bytes);
    };
    // The physical frame binds the destination even when the logical ID
    // and digest match across failure domains.
    let mut other = prepared.clone();
    other.bundle.failure_domain_id = "other".into();
    other.frame_bytes = other.bundle.encode_frame(ERB_CURRENT_VERSION).unwrap();
    assert_eq!(other.bundle.erb_id().unwrap(), prepared.erb_id);
    assert_ne!(other.frame_bytes, prepared.frame_bytes);
    assert!(matches!(copy(&other), Err(RecoveryError::BundleDigestMismatch { .. })));
    unchanged();
    let second = pending.join("unrelated.erb");
    fs::write(&second, &other.frame_bytes).unwrap();
    assert!(matches!(copy(&prepared), Err(RecoveryError::Io(m)) if m.contains("occupied")));
    unchanged();
    fs::rename(&second, base.join("other.erb")).unwrap();
    let loose = backup.join("cas/journal/unrelated");
    fs::write(&loose, b"leave me alone").unwrap();
    assert!(matches!(copy(&prepared), Err(RecoveryError::Io(m)) if m.contains("occupied")));
    unchanged();
    assert_eq!(fs::read(&loose).unwrap(), b"leave me alone");
    fs::rename(&loose, base.join("unrelated")).unwrap();
    fs::write(&chunk, b"damaged").unwrap();
    assert!(matches!(copy(&prepared), Err(RecoveryError::BundleDigestMismatch { .. })));
    unchanged();
    assert_eq!(fs::read(&chunk).unwrap(), b"damaged");
    fs::write(&chunk, b"payload").unwrap();
    fs::set_permissions(&keys, fs::Permissions::from_mode(0o644)).unwrap();
    assert!(matches!(copy(&prepared), Err(RecoveryError::Io(m)) if m.contains("unsafe retained")));
    unchanged();
    fs::set_permissions(&keys, fs::Permissions::from_mode(0o600)).unwrap();
    let saved = base.join("saved-heads");
    fs::rename(&heads, &saved).unwrap();
    symlink(&saved, &heads).unwrap();
    assert!(copy(&prepared).is_err());
    unchanged();
    fs::rename(&heads, base.join("saved-symlink")).unwrap();
    let foreign = base.join("foreign-heads");
    fs::copy(&saved, &foreign).unwrap();
    fs::hard_link(&foreign, &heads).unwrap();
    assert!(matches!(copy(&prepared), Err(RecoveryError::Io(m)) if m.contains("unsafe retained")));
    unchanged();
    fs::rename(&heads, base.join("saved-hard-link")).unwrap();
    fs::rename(&saved, &heads).unwrap();
    assert_eq!(copy(&prepared).unwrap(), complete);
    assert_eq!(inodes(&retained), original);
    assert_eq!(fs::metadata(&keys).unwrap().mode() & 0o777, 0o600);
    assert_eq!(fs::read(&root).unwrap(), fs::read(cas.root_path(obj.root)).unwrap());
    assert!(!pending.exists());

    // Loss of a published ERB is not permission to refill the directory.
    fs::rename(&published, base.join("lost-manifest")).unwrap();
    fs::rename(&root, base.join("lost-root")).unwrap();
    assert!(matches!(copy(&prepared), Err(RecoveryError::Io(m)) if m.contains("occupied")));
    assert!(!published.exists() && !pending.exists() && !root.exists());
}

#[test]
fn pinned_digest_isolates_a_healthy_cut_from_unrelated_manifest_damage() {
    use fpline_ledger::recovery::RestoreSource;

    let base = temp_dir("pinned");
    let primary = base.join("primary");
    let backup = base.join("backup");
    let target = base.join("target");
    let mut writer = LedgerStore::open(primary.join("ledger"), "local-posix-fs").unwrap();
    commit_pair(&mut writer, "healthy");
    let heads = writer.all_heads();
    drop(writer);
    let prepared = prepare_recovery_bundle(&primary, make_input("backup", false)).unwrap();
    let versions = BTreeSet::from([1, 2]);
    let epochs = &prepared.bundle.registry_epochs;
    backup_bundle_to_domain(&primary, &prepared, &backup, "origin", "backup", &versions, epochs).unwrap();
    fs::rename(&primary, base.join("offline")).unwrap();

    let dir = backup.join("erb");
    let selected = dir.join(format!("{}.erb", prepared.erb_id));
    let damaged = dir.join("erb_0000000000000000.erb");
    assert!(damaged < selected);
    fs::write(&damaged, b"torn").unwrap();
    let pin = &prepared.bundle_digest_hex;
    let by_pin = load_bundle_by_id_or_digest(&backup, &pin.to_ascii_uppercase()).unwrap();
    assert_eq!(by_pin.bundle_path, selected);
    assert_eq!(by_pin.frame_bytes, prepared.frame_bytes);
    let mut wrong = pin.clone();
    wrong.replace_range(63.., if pin.ends_with('0') { "1" } else { "0" });
    assert!(matches!(RestoreSource::open(&backup, &wrong),
        Err(RecoveryError::BundleDigestMismatch { expected, observed }) if expected == wrong && &observed == pin));
    fs::rename(&selected, base.join("retained")).unwrap();
    assert!(matches!(RestoreSource::open(&backup, pin), Err(RecoveryError::BundleNotFound(_))));
    fs::write(&selected, b"damaged selected frame").unwrap();
    assert!(matches!(RestoreSource::open(&backup, pin), Err(RecoveryError::Codec(_))));
    fs::rename(&selected, base.join("damaged")).unwrap();
    fs::rename(base.join("retained"), &selected).unwrap();
    let source = RestoreSource::open(&backup, pin).unwrap();
    let report = source.restore_to_empty_host(&target, "origin", "recovery", &versions, epochs, None,
        |dir| rebuild_filings(dir, &prepared.bundle).map(Some)).unwrap();
    assert!(report.projections_rebuilt_from_genesis);
    assert_eq!(LedgerStore::open(target.join("ledger"), "local-posix-fs").unwrap().all_heads(), heads);
    assert_eq!(fs::read(&damaged).unwrap(), b"torn");
    assert!(!target.join("erb/erb_0000000000000000.erb").exists());
}

#[test]
fn offline_recovery_requires_a_locked_complete_transfer_and_the_full_digest() {
    use fpline_ledger::recovery::RestoreSource;

    let base = temp_dir("offline");
    let primary = base.join("primary");
    let backup = base.join("backup");
    let target = base.join("target");
    let vault = "ops/forecast_vault.json";
    fs::create_dir_all(primary.join("ops")).unwrap();
    fs::write(primary.join(vault), b"private evidence").unwrap();
    let mut writer = LedgerStore::open(primary.join("ledger"), "local-posix-fs").unwrap();
    commit_pair(&mut writer, "offline");
    let heads = writer.all_heads();
    drop(writer);
    let mut cas = CasStore::open(primary.join("cas")).unwrap();
    let (object, seal) = cas.put_bytes(b"only surviving copy").unwrap();
    drop(cas);
    let prepared = prepare_recovery_bundle(&primary, make_input("backup", true)).unwrap();
    let versions = BTreeSet::from([1, 2]);
    let epochs = &prepared.bundle.registry_epochs;
    let digest = &prepared.bundle_digest_hex;
    let copy = || backup_bundle_to_domain(&primary, &prepared, &backup, "origin", "backup", &versions, epochs);
    assert_eq!(copy().unwrap().class_statuses[&ReplayClass::Integrity], ReplayClassStatus::Met);
    let pending = backup.join(".erb.pending");
    let frame = pending.join(format!("{}.erb", prepared.erb_id));
    let published = RestoreSource::open(&backup, &prepared.erb_id).unwrap();
    assert!(!published.is_unpublished());
    fs::rename(backup.join("erb"), &pending).unwrap();
    fs::rename(&primary, base.join("offline-primary")).unwrap();
    assert!(published.restore_to_empty_host(&target, "origin", "recovery", &versions, epochs, None,
        |_| -> Result<bool, String> { panic!("withdrawn published frame reached replay") }).is_err());
    assert!(!target.exists());
    assert!(RestoreSource::open(&backup, &prepared.erb_id).is_err());
    let mut wrong = digest.clone();
    wrong.replace_range(63.., if digest.ends_with('0') { "1" } else { "0" });
    assert!(RestoreSource::open(&backup, &wrong).is_err());
    let publisher = fs::File::open(&backup).unwrap();
    publisher.try_lock().unwrap();
    assert!(matches!(RestoreSource::open(&backup, digest), Err(RecoveryError::Io(m)) if m.contains("lock")));
    drop(publisher);
    let source = RestoreSource::open(&backup, digest).unwrap();
    assert!(source.is_unpublished());
    assert_eq!(source.artifact().frame_bytes, prepared.frame_bytes);
    assert!(matches!(copy(), Err(RecoveryError::Io(m)) if m.contains("lock")));
    // A detached copy of the manifest must not confer the lock holder's authority.
    assert!(matches!(restore_bundle_to_empty_host(&backup, &prepared.frame_bytes, Some(digest),
        &target, "origin", "recovery", &versions, epochs, |_| Ok(false)),
        Err(RecoveryError::Io(m)) if m.contains("unpublished")));
    let refuse = || {
        let result = source.restore_to_empty_host(&target, "origin", "recovery", &versions, epochs, None,
            |_| -> Result<bool, String> { panic!("incomplete transfer reached projection replay") });
        assert!(result.is_err());
        assert!(!target.exists());
    };
    #[cfg(unix)]
    {
        // Moving the original bytes into a new directory preserves all
        // hashes but leaves the lock attached to the old directory.
        let held = base.join("held");
        fs::rename(&backup, &held).unwrap();
        fs::create_dir(&backup).unwrap();
        let dirs = ["ledger", "cas", "ops", ".erb.pending"];
        for entry in dirs {
            fs::rename(held.join(entry), backup.join(entry)).unwrap();
        }
        let result = source.restore_to_empty_host(&target, "origin", "recovery", &versions, epochs, None,
            |_| -> Result<bool, String> { panic!("swapped directory reached projection replay") });
        assert!(matches!(result, Err(RecoveryError::Io(m)) if m.contains("locked recovery directory changed")));
        assert!(!target.exists());
        for entry in dirs {
            fs::rename(backup.join(entry), held.join(entry)).unwrap();
        }
        fs::rename(&backup, base.join("replacement")).unwrap();
        fs::rename(&held, &backup).unwrap();
    }
    let retained = base.join("retained");
    for path in [
        backup.join("ledger/combiner.heads"),
        backup.join(format!("cas/chunks/{}.chunk", object.chunks[0].digest)),
        backup.join(format!("cas/roots/{}.root", object.root)),
        backup.join(format!("cas/journal/{seal}.obseal")),
        backup.join(vault),
        frame.clone(),
    ] {
        fs::rename(&path, &retained).unwrap();
        refuse();
        fs::rename(&retained, &path).unwrap();
    }
    // A different wire frame can have the same logical digest.
    let mut changed = prepared.bundle.clone();
    changed.failure_domain_id = "different".into();
    assert_eq!(changed.bundle_digest().unwrap(), prepared.bundle.bundle_digest().unwrap());
    fs::write(&frame, changed.encode_frame(ERB_CURRENT_VERSION).unwrap()).unwrap();
    refuse();
    fs::write(&frame, &prepared.frame_bytes).unwrap();
    fs::create_dir(backup.join("erb")).unwrap();
    refuse();
    fs::rename(backup.join("erb"), base.join("conflict")).unwrap();

    let replay_digest = rebuild_filings(&backup, &prepared.bundle).unwrap();
    let refused = source.restore_with_report_check(&target, "origin", "recovery", &versions, epochs, None,
        Some(RestoreReportCheck { replay_digest, check: &|preview| {
            assert_eq!(preview.class_statuses[&ReplayClass::Decode], ReplayClassStatus::Met);
            assert!(!target.exists());
            Err("report refused before installation".into())
        }}), |_| -> Result<bool, String> { panic!("refused report reached installation") });
    assert!(matches!(refused, Err(RecoveryError::Io(m)) if m == "report refused before installation"));
    assert!(!target.exists());
    assert_eq!(fs::read(&frame).unwrap(), prepared.frame_bytes);

    let report = source.restore_to_empty_host(&target, "origin", "recovery", &versions, epochs, None,
        |dir| rebuild_filings(dir, &prepared.bundle).map(Some)).unwrap();
    assert_eq!(report.class_statuses[&ReplayClass::Decode], ReplayClassStatus::Met);
    assert_eq!(LedgerStore::open(target.join("ledger"), "local-posix-fs").unwrap().all_heads(), heads);
    check_chunks(&object, &target.join("cas/chunks"));
    assert_eq!(fs::read(target.join(vault)).unwrap(), b"private evidence");
    assert_eq!(load_bundle_by_id_or_digest(&target, digest).unwrap().frame_bytes, prepared.frame_bytes);
    assert_eq!(fs::read(frame).unwrap(), prepared.frame_bytes);
    assert!(!primary.exists() && !backup.join("erb").exists());
    assert!(matches!(load_bundle_by_id_or_digest(&backup, digest), Err(RecoveryError::BundleNotFound(_))));
    drop(source);
    fs::File::open(&backup).unwrap().try_lock().unwrap();
}

#[test]
fn restore_distinguishes_a_detached_frame_from_a_conflicting_or_withdrawn_publication() {
    use fpline_ledger::recovery::{restore_bundle_to_empty_host_checked, verify_bundle_at_destination_checked};
    let base = temp_dir("published-frame");
    let dir = base.join("source");
    let target = base.join("target");
    fs::create_dir_all(dir.join("ops")).unwrap();
    fs::write(dir.join("ops/forecast_vault.json"), b"sealed keys").unwrap();
    let mut store = LedgerStore::open(dir.join("ledger"), "local-posix-fs").unwrap();
    commit_pair(&mut store, "frame");
    drop(store);
    let prepared = prepare_recovery_bundle(&dir, make_input("backup", true)).unwrap();
    let file = &prepared.bundle_path;
    let pin = &prepared.bundle_digest_hex;
    let versions = BTreeSet::from([1, 2]);
    let epochs = &prepared.bundle.registry_epochs;
    let restore = |expected: Option<&str>, during: &dyn Fn()| restore_bundle_to_empty_host_checked(
        &dir, &prepared.frame_bytes, expected, &target, "origin", "restore", &versions, epochs,
        Some(&|_, keys| {
            assert_eq!(keys, Some(b"sealed keys".as_slice()));
            during();
            Ok(())
        }), |dst| rebuild_filings(dst, &prepared.bundle).map(Some),
    );
    let unexpected = || panic!("unverified publication reached private openings");
    for blank in ["", " \t"] {
        assert!(matches!(restore(Some(blank), &unexpected), Err(RecoveryError::BundleDigestMismatch { .. })));
    }
    let mut relabeled = prepared.bundle.clone();
    relabeled.failure_domain_id = "other-host".into();
    assert_eq!(relabeled.bundle_digest().unwrap(), prepared.bundle.bundle_digest().unwrap());
    let replacement = relabeled.encode_frame(ERB_CURRENT_VERSION).unwrap();
    assert!(matches!(restore(Some(pin), &|| fs::write(file, &replacement).unwrap()),
        Err(RecoveryError::BundleDigestMismatch { .. })));
    assert!(matches!(restore(None, &unexpected), Err(RecoveryError::BundleDigestMismatch { .. })));
    let check = verify_bundle_at_destination_checked(&dir, &prepared.frame_bytes,
        "origin", "backup", &versions, epochs, false, 0, Some(&|_, _| panic!("unverified frame")));
    assert!(matches!(check, Err(RecoveryError::BundleDigestMismatch { .. })));
    fs::write(file, &prepared.frame_bytes).unwrap();
    let pending = dir.join(".erb.pending");
    assert!(matches!(restore(Some(pin), &|| fs::rename(dir.join("erb"), &pending).unwrap()),
        Err(RecoveryError::Io(e)) if e.contains("unpublished")));
    fs::rename(pending, dir.join("erb")).unwrap();
    let detached = base.join("historical.erb");
    assert!(matches!(restore(Some(pin), &|| fs::rename(file, &detached).unwrap()),
        Err(RecoveryError::BundleNotFound(_))));
    assert!(!target.exists());
    // A new offline request with a separately retained frame is legitimate.
    assert_eq!(fs::read(&detached).unwrap(), prepared.frame_bytes);
    let report = restore(Some(&pin.to_ascii_uppercase()), &|| {}).unwrap();
    assert_eq!(report.class_statuses[&ReplayClass::Decode], ReplayClassStatus::Met);
    assert!(!file.exists());
}

#[cfg(unix)]
#[test]
fn published_verify_and_restore_reject_identical_replacement_directories() {
    use fpline_ledger::recovery::{RestoreSource, restore_bundle_to_empty_host_checked, verify_bundle_at_destination_checked};
    let base = temp_dir("source-pin");
    let primary = base.join("primary");
    let backup = base.join("backup");
    let other = base.join("other");
    let held = base.join("held");
    let target = base.join("target");
    fs::create_dir_all(primary.join("ops")).unwrap();
    fs::write(primary.join("ops/forecast_vault.json"), b"sealed keys").unwrap();
    let mut store = LedgerStore::open(primary.join("ledger"), "local-posix-fs").unwrap();
    commit_pair(&mut store, "same-cut");
    drop(store);
    let prepared = prepare_recovery_bundle(&primary, make_input("backup", true)).unwrap();
    let versions = BTreeSet::from([1, 2]);
    let epochs = &prepared.bundle.registry_epochs;
    for dir in [&backup, &other] {
        let report = backup_bundle_to_domain(&primary, &prepared, dir, "origin", "backup", &versions, epochs).unwrap();
        assert_eq!(report.class_statuses[&ReplayClass::Integrity], ReplayClassStatus::Met);
    }
    let source = RestoreSource::open(&backup, &prepared.bundle_digest_hex).unwrap();
    // Published readers pin an inode without acquiring a writer lock.
    fs::File::open(&backup).unwrap().try_lock().unwrap();
    let swap = || {
        fs::rename(&backup, &held).unwrap();
        fs::rename(&other, &backup).unwrap();
    };
    let refused = |result| {
        assert!(matches!(result, Err(RecoveryError::Io(e)) if e.contains("selected recovery directory changed")));
        assert!(!target.exists());
        fs::rename(&backup, &other).unwrap();
        fs::rename(&held, &backup).unwrap();
    };
    let during = |_: &[_], keys: Option<&[u8]>| {
        assert_eq!(keys, Some(b"sealed keys".as_slice()));
        swap();
        Ok(())
    };
    let rebuild = |dir: &std::path::Path| rebuild_filings(dir, &prepared.bundle).map(Some);
    swap();
    refused(source.restore_to_empty_host(&target, "origin", "restore", &versions, epochs,
        Some(&|_, _| panic!("stale selection reached private openings")), rebuild));
    refused(source.restore_to_empty_host(&target, "origin", "restore", &versions, epochs, Some(&during), rebuild));
    refused(restore_bundle_to_empty_host_checked(&backup, &prepared.frame_bytes, Some(&prepared.bundle_digest_hex),
        &target, "origin", "restore", &versions, epochs, Some(&during), rebuild));
    refused(verify_bundle_at_destination_checked(&backup, &prepared.frame_bytes, "origin", "backup",
        &versions, epochs, false, 0, Some(&during)));
    let restored = source.restore_to_empty_host(&target, "origin", "restore", &versions, epochs, None, rebuild).unwrap();
    assert_eq!(restored.class_statuses[&ReplayClass::Decode], ReplayClassStatus::Met);
}

#[test]
fn restore_pins_the_verified_inventory_across_the_opening_check() {
    use fpline_ledger::recovery::restore_bundle_to_empty_host_checked;

    let base = temp_dir("restore-transfer");
    let source = base.join("source");
    fs::create_dir_all(source.join("ops")).unwrap();
    fs::write(source.join("ops/forecast_vault.json"), b"{}").unwrap();
    let mut cas = CasStore::open(source.join("cas")).unwrap();
    let (object, _) = cas.put_bytes(b"transfer").unwrap();
    let chunk = cas.chunk_path(object.chunks[0].digest);
    let saved = base.join("retained");
    let prepared = prepare_recovery_bundle(&source, make_input("backup", true)).unwrap();
    // Move the actual file in the interval between inventory and installation.
    // No scheduler timing or concurrent writer is needed.
    let restore = |target: &std::path::Path, from: &std::path::Path, to: &std::path::Path| {
        restore_bundle_to_empty_host_checked(&source, &prepared.frame_bytes, Some(&prepared.bundle_digest_hex),
            target, "origin", "restore", &BTreeSet::from([1, 2]), &prepared.bundle.registry_epochs,
            Some(&|batches, vault| {
                assert!(batches.is_empty());
                assert_eq!(vault, Some(b"{}".as_slice()));
                fs::rename(from, to).map_err(|e| e.to_string())
            }), |_| Ok(false))
    };
    let lost = base.join("lost");
    assert!(matches!(restore(&lost, &chunk, &saved), Err(RecoveryError::Io(m)) if m.contains(".chunk")));
    assert!(saved.exists());
    assert!(!lost.join("erb").exists());
    let partial = base.join("partial");
    let report = restore(&partial, &saved, &chunk).unwrap();
    assert!(chunk.exists());
    assert!(!partial.join(chunk.strip_prefix(&source).unwrap()).exists());
    assert!(matches!(&report.class_statuses[&ReplayClass::Integrity],
        ReplayClassStatus::Partial { missing } if missing.len() == 1 && missing[0].starts_with("missing_cas:")));
}

#[cfg(unix)]
#[test]
fn restore_refuses_a_parent_redirected_during_preflight_before_writing_any_files() {
    use fpline_ledger::recovery::restore_bundle_to_empty_host_checked;
    use std::os::unix::fs::symlink;
    let base = temp_dir("restore-alias");
    let source = base.join("source");
    let safe = base.join("empty-host");
    let link = base.join("selected");
    let unrelated = base.join("live-host");
    fs::create_dir_all(source.join("ops")).unwrap();
    fs::write(source.join("ops/forecast_vault.json"), b"{}").unwrap();
    let mut writer = LedgerStore::open(source.join("ledger"), "local-posix-fs").unwrap();
    commit_pair(&mut writer, "redirect");
    let cut = prepare_recovery_bundle(&source, make_input("backup", true)).unwrap();
    fs::create_dir(&safe).unwrap();
    fs::create_dir(&unrelated).unwrap();
    symlink(&safe, &link).unwrap();
    let result = restore_bundle_to_empty_host_checked(
        &source, &cut.frame_bytes, Some(&cut.bundle_digest_hex), &link.join("new"),
        "origin", "restore", &BTreeSet::from([1, 2]), &cut.bundle.registry_epochs,
        Some(&|_, _| {
            fs::rename(&link, base.join("old-selection")).unwrap();
            symlink(&unrelated, &link).unwrap();
            Ok(())
        }), |_| -> Result<bool, String> { panic!("redirected target reached rebuild") },
    );
    assert!(matches!(result, Err(RecoveryError::Io(e)) if e.contains("restore target changed")));
    assert!(!safe.join("new").exists() && !unrelated.join("new").exists());
}

#[cfg(unix)]
#[test]
fn backup_placement_tracks_the_verified_directory_even_on_retry() {
    use fpline_ledger::recovery::{BackupPlacement, backup_bundle_with_placement};
    let base = temp_dir("placement");
    let primary = base.join("source");
    let backup = base.join("copy");
    fs::create_dir_all(primary.join("ops")).unwrap();
    fs::write(primary.join("ops/forecast_vault.json"), b"retained").unwrap();
    let mut writer = LedgerStore::open(primary.join("ledger"), "local-posix-fs").unwrap();
    commit_pair(&mut writer, "placement");
    drop(writer);
    let prepared = prepare_recovery_bundle(&primary, make_input("vault", true)).unwrap();
    let versions = BTreeSet::from([1, 2]);
    let epochs = &prepared.bundle.registry_epochs;
    let copy = |domain: &str| backup_bundle_with_placement(
        &primary, &prepared, &backup, "origin", domain, &versions, epochs, Some(&rebuild_filings),
    ).unwrap();
    let (report, location) = copy("vault");
    assert_eq!(report.class_statuses[&ReplayClass::Decode], ReplayClassStatus::Met);
    assert_eq!(location, BackupPlacement::SameDevice);
    assert_eq!(copy("other").1, BackupPlacement::DomainMismatch);
    let offline = base.join("offline");
    fs::rename(&primary, &offline).unwrap();
    assert_eq!(copy("vault"), (report, BackupPlacement::Unconfirmed));
    fs::rename(offline, &primary).unwrap();

    // A replacement with the same bytes can pass every replay and digest
    // check. Its directory identity must still match the publisher's lock.
    let replacement = base.join("replacement");
    backup_bundle_to_domain(&primary, &prepared, &replacement, "origin", "vault", &versions, epochs).unwrap();
    let swap = |dir: &std::path::Path, bundle: &EvidenceRecoveryBundle| {
        fs::rename(dir, base.join("held")).unwrap();
        fs::rename(&replacement, dir).unwrap();
        rebuild_filings(dir, bundle)
    };
    let result = backup_bundle_with_placement(
        &primary, &prepared, &backup, "origin", "vault", &versions, epochs, Some(&swap),
    );
    assert!(matches!(result, Err(RecoveryError::Io(msg)) if msg.contains("locked recovery directory changed")));
}

#[test]
fn historical_recovery_roots_match_the_published_v1_bytes_at_each_prefix() {
    let base = temp_dir("input-roots");
    let mut store = LedgerStore::open(base.join("ledger"), "local-posix-fs").unwrap();
    commit_pair(&mut store, "first");
    commit_pair(&mut store, "second");
    for ctx in [ContextId::CellFil, ContextId::CellFcst] {
        let history = store.batches_for(ctx);
        assert_eq!(history.len(), 2);
        let mut bytes = b"fpline.state_root.v1\0".to_vec();
        assert_eq!(fpline_ledger::anchor::compute_state_root(history, 0), hash(&bytes));
        for batch in history {
            bytes.extend_from_slice(&batch.seq.to_le_bytes());
            bytes.extend_from_slice(batch.digest().as_bytes());
            assert_eq!(fpline_ledger::anchor::compute_state_root(history, batch.seq), hash(&bytes));
        }
    }
}

#[test]
fn refused_outcomes_leave_policy_manifest_and_backup_available_for_retry() {
    use fpline_ledger::recovery::{
        TransferReportCheck, backup_bundle_with_report_check, prepare_recovery_bundle_with_admission,
    };
    let base = temp_dir("admission");
    let primary = base.join("primary");
    let backup = base.join("backup");
    let mut writer = LedgerStore::open(primary.join("ledger"), "local-posix-fs").unwrap();
    commit_pair(&mut writer, "admission");
    let prepare = |domain: &str, allow: bool| prepare_recovery_bundle_with_admission(
        &primary, make_input(domain, false), None, None, &BTreeMap::new(), Some(b"Cargo.lock:bd308"),
        |id, digest, bundle| {
            assert_eq!(bundle.failure_domain_id, domain);
            assert_eq!(id, bundle.erb_id().unwrap());
            assert_eq!(digest, hex32(&bundle.bundle_digest().unwrap()));
            if allow { Ok(id.to_owned()) } else { Err("manifest refused".into()) }
        },
    );
    assert!(matches!(prepare("one", false), Err(RecoveryError::Io(m)) if m == "manifest refused"));
    assert!(!primary.join("ops").exists());
    assert!(!primary.join("erb").exists());
    let (prepared, id) = prepare("one", true).unwrap();
    assert_eq!(id, prepared.erb_id);
    assert!(matches!(prepare("two", false), Err(RecoveryError::Io(m)) if m == "manifest refused"));
    assert_eq!(fs::read(&prepared.bundle_path).unwrap(), prepared.frame_bytes);

    let replay_digest = rebuild_filings(&primary, &prepared.bundle).unwrap();
    let copy = |allow: bool| backup_bundle_with_report_check(
        &primary, &prepared, &backup, "source", "one", &BTreeSet::from([1, 2]),
        &prepared.bundle.registry_epochs, None, None, Some(TransferReportCheck {
            replay_digest,
            check: &|preview| {
                assert_eq!(preview.erb_id, id);
                assert!(preview.projections_rebuilt_from_genesis);
                assert!(matches!(preview.class_statuses[&ReplayClass::Decode], ReplayClassStatus::Partial { .. }));
                if allow { Ok(()) } else { Err("report refused".into()) }
            },
        }),
    );
    assert!(matches!(copy(false), Err(RecoveryError::Io(m)) if m == "report refused"));
    assert!(!backup.exists());
    fs::create_dir(&backup).unwrap();
    assert!(matches!(copy(false), Err(RecoveryError::Io(m)) if m == "report refused"));
    assert_eq!(fs::read_dir(&backup).unwrap().count(), 0);
    // The source replay only sized the report. No destination projector ran.
    let (checked, _) = copy(true).unwrap();
    assert!(!checked.report.projections_rebuilt_from_genesis);
    assert!(matches!(checked.report.class_statuses[&ReplayClass::Decode], ReplayClassStatus::NotMet { .. }));
    assert_eq!(load_bundle_by_id_or_digest(&backup, &id).unwrap().frame_bytes, prepared.frame_bytes);
}

#[test]
fn preparing_again_preserves_the_manifest_and_only_rebinds_a_verified_domain() {
    let base = temp_dir("sealed-retry");
    let primary = base.join("primary");
    let backup = base.join("nested/host/backup");
    let target = base.join("other/host/restored");
    fs::create_dir_all(primary.join("ops")).unwrap();
    fs::write(primary.join("ops/forecast_vault.json"), b"{}").unwrap();
    let mut writer = LedgerStore::open(primary.join("ledger"), "local-posix-fs").unwrap();
    commit_pair(&mut writer, "pinned");
    let prepare = |domain| prepare_recovery_bundle(&primary, make_input(domain, true));
    let first = prepare("one").unwrap();
    let file = &first.bundle_path;
    let saved = base.join("first.erb");
    fs::rename(file, &saved).unwrap();

    // Neither a checksum failure nor a valid frame filed under the wrong
    // short id permits a new preparation to overwrite the old evidence.
    let mut damaged = first.frame_bytes.clone();
    *damaged.last_mut().unwrap() ^= 1;
    fs::write(file, &damaged).unwrap();
    assert!(matches!(prepare("one"), Err(RecoveryError::Codec(_))));
    assert_eq!(fs::read(file).unwrap(), damaged);
    fs::rename(file, base.join("damaged.erb")).unwrap();
    let mut different = first.bundle.clone();
    different.requested_class = ReplayClass::Integrity;
    let other = different.encode_frame(ERB_CURRENT_VERSION).unwrap();
    fs::write(file, &other).unwrap();
    assert!(matches!(prepare("two"), Err(RecoveryError::BundleDigestMismatch { .. })));
    assert_eq!(fs::read(file).unwrap(), other);
    fs::rename(file, base.join("different.erb")).unwrap();

    // An unchanged legacy artifact stays byte-identical and in place.
    let legacy = first.bundle.encode_frame(1).unwrap();
    fs::write(file, &legacy).unwrap();
    let (decoded, _) = EvidenceRecoveryBundle::decode_frame(&legacy).unwrap();
    let prior = fs::File::open(file).unwrap();
    let same = prepare(&decoded.failure_domain_id).unwrap();
    assert_eq!(same.bundle, decoded);
    assert_eq!(same.frame_bytes, legacy);
    assert_eq!(fs::read(file).unwrap(), legacy);
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        assert_eq!(prior.metadata().unwrap().ino(), fs::metadata(file).unwrap().ino());
    }
    drop(prior);
    let next = prepare("two").unwrap();
    assert_eq!(next.bundle_digest_hex, first.bundle_digest_hex);
    assert_eq!(next.bundle.failure_domain_id, "two");
    assert_eq!(next.frame_bytes, next.bundle.encode_frame(ERB_CURRENT_VERSION).unwrap());
    assert_eq!(fs::read(file).unwrap(), next.frame_bytes);
    assert_eq!(fs::read(saved).unwrap(), first.frame_bytes);
    let versions = BTreeSet::from([1, 2]);
    let epochs = &next.bundle.registry_epochs;
    let copy = || backup_bundle_with_rebuild(&primary, &next, &backup, "source", "two",
        &versions, epochs, Some(&rebuild_filings)).unwrap();
    let report = copy();
    assert_eq!(report.class_statuses[&ReplayClass::Decode], ReplayClassStatus::Met);
    assert_eq!(copy(), report);
    let restore = restore_bundle_to_empty_host(&backup, &next.frame_bytes, Some(&next.bundle_digest_hex),
        &target, "source", "restored", &versions, epochs,
        |dir| rebuild_filings(dir, &next.bundle).map(Some)).unwrap();
    assert_eq!(restore, report);
    assert_eq!(load_bundle_by_id_or_digest(&target, &next.bundle_digest_hex).unwrap().frame_bytes, next.frame_bytes);
    assert_eq!(LedgerStore::open(target.join("ledger"), "local-posix-fs").unwrap().all_heads(), writer.all_heads());
}

#[test]
fn backup_verification_rechecks_files_after_private_openings_on_copy_and_retry() {
    use fpline_ledger::recovery::{ForecastRecovery, backup_bundle_with_openings};
    let base = temp_dir("opening-drift");
    let primary = base.join("primary");
    let backup = base.join("backup");
    let vault = "ops/forecast_vault.json";
    fs::create_dir_all(primary.join("ops")).unwrap();
    fs::write(primary.join(vault), b"sealed keys").unwrap();
    let mut writer = LedgerStore::open(primary.join("ledger"), "local-posix-fs").unwrap();
    commit_pair(&mut writer, "sealed");
    let mut cas = CasStore::open(primary.join("cas")).unwrap();
    let (object, _) = cas.put_bytes(b"retained evidence").unwrap();
    let digest = object.chunks[0].digest;
    let original = cas.chunk_path(digest);
    let chunk = backup.join(original.strip_prefix(&primary).unwrap());
    let saved = base.join("saved.chunk");
    let prepared = prepare_recovery_bundle(&primary, make_input("backup", true)).unwrap();
    let frame = backup.join(format!("erb/{}.erb", prepared.erb_id));
    let verify = |during: &dyn Fn()| {
        let calls = std::cell::Cell::new(0);
        let result = backup_bundle_with_openings(
            &primary, &prepared, &backup, "origin", "backup", &BTreeSet::from([1, 2]),
            &prepared.bundle.registry_epochs, Some(&rebuild_filings),
            Some(&|batches, keys| {
                assert_eq!(calls.replace(1), 0, "private check ran twice");
                assert_eq!(batches, writer.batches_for(ContextId::CellFcst));
                assert_eq!(keys, Some(b"sealed keys".as_slice()));
                during();
                Ok(())
            }),
        );
        assert_eq!(calls.get(), 1);
        assert_eq!(fs::read(&frame).unwrap(), prepared.frame_bytes);
        result.map(|(checked, _)| checked)
    };

    // Move a real chunk after its first successful inventory. A stale
    // report could otherwise acknowledge this first transfer as complete.
    let lost = verify(&|| fs::rename(&chunk, &saved).unwrap()).unwrap();
    let missing_cas = format!("missing_cas:{}", &digest.to_hex()[..16]);
    assert!(matches!(&lost.report.class_statuses[&ReplayClass::Integrity],
        ReplayClassStatus::Partial { missing } if missing == &[missing_cas]));
    assert_eq!(lost.forecast_recovery, ForecastRecovery::Unavailable);
    assert!(!chunk.exists());
    assert_eq!(fs::read(&original).unwrap(), b"retained evidence");

    // The inverse change cannot promote an opening checked against a
    // partial copy. Only a fresh stable observation earns credit.
    assert!(matches!(verify(&|| fs::rename(&saved, &chunk).unwrap()),
        Err(RecoveryError::Io(e)) if e.contains("appeared during forecast verification")));
    let stable = verify(&|| {}).unwrap();
    assert_eq!(stable.report.class_statuses[&ReplayClass::Decode], ReplayClassStatus::Met);
    assert_eq!(stable.forecast_recovery, ForecastRecovery::NotRequired);

    #[cfg(unix)]
    {
        use std::os::unix::fs::{MetadataExt, PermissionsExt};
        let keys = backup.join(vault);
        let original_inode = fs::metadata(&keys).unwrap().ino();
        let change = |mode| fs::set_permissions(&keys, fs::Permissions::from_mode(mode)).unwrap();
        let retry = || backup_bundle_to_domain(&primary, &prepared, &backup, "origin", "backup",
            &BTreeSet::from([1, 2]), &prepared.bundle.registry_epochs);
        // A mode change leaves every digest unchanged. Refuse the stale
        // result as well as a retry against the same published directory.
        assert!(matches!(verify(&|| change(0o644)), Err(RecoveryError::Io(e)) if e.contains("unsafe retained file")));
        assert!(matches!(retry(), Err(RecoveryError::Io(e)) if e.contains("unsafe retained file")));
        assert_eq!(fs::metadata(&keys).unwrap().mode() & 0o7777, 0o644);
        change(0o600);
        assert_eq!(verify(&|| {}).unwrap().report, stable.report);
        let alias = base.join("retained-vault-link");
        assert!(matches!(verify(&|| fs::hard_link(&keys, &alias).unwrap()),
            Err(RecoveryError::Io(e)) if e.contains("unsafe retained file")));
        assert!(matches!(retry(), Err(RecoveryError::Io(e)) if e.contains("unsafe retained file")));
        assert_eq!(fs::metadata(&keys).unwrap().ino(), original_inode);
        assert_eq!(fs::read(&alias).unwrap(), b"sealed keys");
        fs::rename(&keys, base.join("retained-vault")).unwrap();
        fpline_runtime::fs_ops::write_atomic_private(&backup.join("ops"), "forecast_vault.json", b"sealed keys").unwrap();
        assert_eq!(verify(&|| {}).unwrap().report, stable.report);
    }

    let damaged = verify(&|| {
        fs::rename(&chunk, &saved).unwrap();
        fs::write(&chunk, b"altered evidence!").unwrap();
    }).unwrap();
    assert!(matches!(&damaged.report.class_statuses[&ReplayClass::Integrity],
        ReplayClassStatus::NotMet { reason } if reason.contains("CAS object digest mismatch")));
    assert_eq!(damaged.forecast_recovery, ForecastRecovery::Unavailable);
    fs::rename(&chunk, base.join("corrupt.chunk")).unwrap();
    fs::rename(&saved, &chunk).unwrap();

    for (filename, receipt) in [("ledger/combiner.heads", "ledger:combiner.heads"),
        (vault, "ops:forecast_vault.json")]
    {
        let file = backup.join(filename);
        let held = base.join("retained");
        let partial = verify(&|| fs::rename(&file, &held).unwrap()).unwrap();
        assert!(matches!(&partial.report.class_statuses[&ReplayClass::Integrity],
            ReplayClassStatus::Partial { missing } if missing.contains(&format!("missing_receipt:{receipt}"))));
        assert_eq!(partial.forecast_recovery, ForecastRecovery::Unavailable);
        assert!(!file.exists());
        fs::rename(held, file).unwrap();
        assert_eq!(verify(&|| {}).unwrap().report, stable.report);
    }

    // Every listed byte still matches, but restart would select a different
    // cut if another context appeared while the callback was running.
    let advanced = verify(&|| {
        let mut other = LedgerStore::open(backup.join("ledger"), "local-posix-fs").unwrap();
        let time = TimeEvidence::new(TimeSource::Manual, Instant::from_unix_seconds(1_796_083_201), Some(1)).unwrap();
        other.append_batch(ContextId::CellReg, "new", "registry", "rev1", hash(b"stack"),
            DurabilityClass::Durable, vec![tariff()], vec![], Some(time)).unwrap();
    });
    assert!(matches!(advanced, Err(RecoveryError::Io(e)) if e.contains("sealed recovery cut")));
}

#[test]
fn backup_retry_rechecks_the_saved_cut_and_never_replaces_it_with_the_live_store() {
    use fpline_ledger::recovery::{ForecastRecovery, backup_bundle_with_openings};
    let base = temp_dir("immutable");
    let primary = base.join("primary");
    let backup = base.join("backup");
    let vault = "ops/forecast_vault.json";
    fs::create_dir_all(primary.join("ops")).unwrap();
    fs::write(primary.join(vault), b"first keys").unwrap();
    let mut writer = LedgerStore::open(primary.join("ledger"), "local-posix-fs").unwrap();
    commit_pair(&mut writer, "first");
    let first_head = writer.head(ContextId::CellFil);
    let unpinned = prepare_recovery_bundle(&primary, make_input("backup", true)).unwrap();
    let expected = rebuild_filings(&primary, &unpinned.bundle).unwrap();
    let first = prepare_recovery_bundle_with_projection(&primary, make_input("backup", true), Some(expected)).unwrap();
    assert_ne!(first.erb_id, unpinned.erb_id);
    let versions = BTreeSet::from([1, 2]);
    let epochs = &first.bundle.registry_epochs;
    let copy = |prepared, dir: &std::path::Path| backup_bundle_with_rebuild(
        &primary, prepared, dir, "origin", "backup", &versions, epochs, Some(&rebuild_filings),
    );
    let checks = std::cell::Cell::new(0);
    let checked_copy = || backup_bundle_with_openings(
        &primary, &first, &backup, "origin", "backup", &versions, epochs, Some(&rebuild_filings),
        Some(&|batches, bytes| {
            let lock = fs::File::open(&backup).unwrap();
            assert!(matches!(lock.try_lock(), Err(fs::TryLockError::WouldBlock)));
            assert_eq!(batches.len(), 1);
            assert_eq!(batches[0].deltas[0].payload, b"first");
            assert_eq!(bytes, Some(fs::read(backup.join(vault)).unwrap().as_slice()));
            assert_eq!(bytes, Some(b"first keys".as_slice()));
            checks.set(checks.get() + 1);
            Ok(())
        }),
    ).unwrap().0;
    fs::create_dir(&backup).unwrap();
    let lock = fs::File::open(&backup).unwrap();
    lock.try_lock().unwrap();
    assert!(matches!(copy(&first, &backup), Err(RecoveryError::Io(e)) if e.contains("lock recovery directory")));
    assert_eq!(fs::read_dir(&backup).unwrap().count(), 0);
    drop(lock);
    let initial = checked_copy();
    assert_eq!(initial.forecast_recovery, ForecastRecovery::NotRequired);
    assert_eq!(checks.get(), 1);
    let original = initial.report;
    assert_eq!(original.class_statuses[&ReplayClass::Decode], ReplayClassStatus::Met);
    let flag_only = verify_bundle_at_destination(&backup, &first.frame_bytes, "origin", "backup",
        &versions, epochs, true, 0).unwrap();
    assert_eq!(flag_only.class_statuses[&ReplayClass::Decode].tag(), "not_met");
    let mut different = expected;
    different[0] ^= 1;
    let wrong = prepare_recovery_bundle_with_projection(&primary, make_input("backup", true), Some(different)).unwrap();
    let mismatched = copy(&wrong, &base.join("mismatched")).unwrap();
    assert!(mismatched.projections_rebuilt_from_genesis);
    assert_eq!(mismatched.class_statuses[&ReplayClass::Integrity], ReplayClassStatus::Met);
    assert_eq!(mismatched.class_statuses[&ReplayClass::Decode].tag(), "not_met");
    let heads = fs::read(backup.join("ledger/combiner.heads")).unwrap();
    let frame = backup.join("erb").join(format!("{}.erb", first.erb_id));
    commit_pair(&mut writer, "second");
    let stale = base.join("stale");
    assert!(copy(&first, &stale).is_err());
    assert!(!stale.exists());
    fs::write(primary.join(vault), b"second keys").unwrap();
    let next = prepare_recovery_bundle(&primary, make_input("backup", true)).unwrap();
    assert_ne!(next.erb_id, first.erb_id);
    assert!(matches!(copy(&next, &backup), Err(RecoveryError::Io(e)) if e.contains("occupied")));
    assert_eq!(copy(&first, &backup).unwrap(), original);
    assert_eq!(checked_copy().report, original);
    assert_eq!(checks.get(), 2);
    assert_eq!(fs::read(backup.join("ledger/combiner.heads")).unwrap(), heads);
    assert_eq!(fs::read(backup.join(vault)).unwrap(), b"first keys");
    assert_eq!(fs::read(&frame).unwrap(), first.frame_bytes);
    assert_eq!(fs::read_dir(backup.join("erb")).unwrap().count(), 1);

    // Even a retry with a usable primary cannot conceal a damaged destination.
    let saved = base.join("retained-heads");
    fs::rename(backup.join("ledger/combiner.heads"), &saved).unwrap();
    let incomplete = copy(&first, &backup).unwrap();
    assert!(matches!(&incomplete.class_statuses[&ReplayClass::Integrity],
        ReplayClassStatus::Partial { missing } if missing.iter().any(|s| s == "missing_receipt:ledger:combiner.heads")));
    assert!(!incomplete.projections_rebuilt_from_genesis);
    assert_eq!(checked_copy().forecast_recovery, ForecastRecovery::NotChecked);
    assert_eq!(checks.get(), 2);
    assert!(!backup.join("ledger/combiner.heads").exists());
    fs::rename(saved, backup.join("ledger/combiner.heads")).unwrap();
    let fresh = base.join("next");
    assert_eq!(copy(&next, &fresh).unwrap().class_statuses[&ReplayClass::Decode], ReplayClassStatus::Met);
    assert_eq!(fs::read(fresh.join(vault)).unwrap(), b"second keys");

    let restored = base.join("restored");
    let result = restore_bundle_to_empty_host(&backup, &first.frame_bytes,
        Some(&first.bundle_digest_hex), &restored, "origin", "recovery", &versions, epochs,
        |dir| rebuild_filings(dir, &first.bundle).map(Some)).unwrap();
    assert_eq!(result.class_statuses[&ReplayClass::Decode], ReplayClassStatus::Met);
    let reopened = LedgerStore::open(restored.join("ledger"), "local-posix-fs").unwrap();
    assert_eq!(reopened.head(ContextId::CellFil), first_head);
    assert_eq!(fs::read(restored.join(vault)).unwrap(), b"first keys");
}

#[test]
fn archived_zone_must_reconstruct_the_sealed_snapshot_without_the_primary() {
    use fpline_ledger::anchor::{encode_stored_anchor_json, publish_anchor};
    use fpline_time::chicago::{CHICAGO_TZIF_BLAKE3, CHICAGO_TZIF_BYTES, pinned_chicago_zones};

    let base = temp_dir("tzif");
    let primary = base.join("primary");
    let backup = base.join("backup");
    let target = base.join("target");
    fs::create_dir_all(primary.join("ops")).unwrap();
    fs::write(primary.join("ops/forecast_vault.json"), b"{}").unwrap();
    let mut store = LedgerStore::open(primary.join("ledger"), "local-posix-fs").unwrap();
    commit_pair(&mut store, "tzif");
    let time = TimeEvidence::new(TimeSource::Ntp, Instant::from_unix_seconds(1_796_083_222), Some(7)).unwrap();
    let zones = pinned_chicago_zones().unwrap();
    let anchor = publish_anchor(&store, "anc_0000000000000042", 1, 1, 1, zones.snapshot().digest(),
        hash(b"Cargo.lock:bd308"), "rev-a", time).unwrap();
    drop(store);
    let mut input = make_input("backup", true);
    input.anchor_id = anchor.anchor_id.clone();
    input.anchor_digest = *anchor.digest().as_bytes();
    fs::write(primary.join(format!("ops/{}.json", anchor.anchor_id)),
        encode_stored_anchor_json(&anchor, time.observed_at().unix_seconds(), &input.world_id).unwrap()).unwrap();
    let sealed = prepare_recovery_bundle(&primary, input.clone()).unwrap();
    let path = format!("ops/timezone-{CHICAGO_TZIF_BLAKE3}.tzif");
    let receipt = "tzif:America/Chicago:2026c";
    let index = sealed.bundle.external_receipts.iter().position(|r| r.receipt_id == receipt).unwrap();
    assert_eq!(hex32(&sealed.bundle.external_receipts[index].digest), CHICAGO_TZIF_BLAKE3);
    assert_eq!(fs::read(primary.join(&path)).unwrap(), CHICAGO_TZIF_BYTES);
    let versions = BTreeSet::from([1, 2]);
    let epochs = &input.registry_epochs;
    let copy = || backup_bundle_with_rebuild(&primary, &sealed, &backup, "origin", "backup",
        &versions, epochs, Some(&rebuild_filings));
    let held = base.join("held.tzif");
    fs::rename(primary.join(&path), &held).unwrap();
    assert!(matches!(copy(), Err(RecoveryError::Io(m)) if m.contains(receipt)));
    assert!(!backup.exists());
    fs::rename(&held, primary.join(&path)).unwrap();
    let full = copy().unwrap();
    assert_eq!(full.class_statuses[&ReplayClass::Decode], ReplayClassStatus::Met);
    fs::rename(&primary, base.join("offline")).unwrap();
    let verify = |frame: &[u8]| verify_bundle_at_destination(&backup, frame, "origin", "backup",
        &versions, epochs, Some(rebuild_filings(&backup, &sealed.bundle).unwrap()), 0);
    let restore = |frame: &[u8], dir: &std::path::Path| restore_bundle_to_empty_host(&backup, frame,
        None, dir, "origin", "restore", &versions, epochs, |dir| rebuild_filings(dir, &sealed.bundle).map(Some));

    // A matching file digest and valid frame do not authenticate the release.
    let mut wrong = sealed.bundle.clone();
    wrong.external_receipts[index].receipt_id = "tzif:America/Chicago:2026b".into();
    let relabeled = install_frame(&backup, &wrong, 1);
    for result in [verify(&relabeled), restore(&relabeled, &target)] {
        assert!(matches!(result, Err(RecoveryError::Io(m)) if m.contains("sealed anchor snapshot")));
    }
    assert!(!target.exists());
    let frame = &sealed.frame_bytes;
    fs::rename(backup.join(&path), &held).unwrap();
    fs::write(backup.join(&path), b"damaged").unwrap();
    assert!(matches!(&verify(frame).unwrap().class_statuses[&ReplayClass::Integrity],
        ReplayClassStatus::NotMet { reason } if reason.contains(receipt)));
    assert!(matches!(restore(frame, &target), Err(RecoveryError::BundleDigestMismatch { .. })));
    assert!(!target.exists());
    fs::rename(backup.join(&path), base.join("damaged.tzif")).unwrap();
    let partial = base.join("partial");
    let report = verify(frame).unwrap();
    for class in [ReplayClass::Integrity, ReplayClass::Decode] {
        assert_eq!(report.class_statuses[&class], ReplayClassStatus::Partial {
            missing: vec![format!("missing_receipt:{receipt}")],
        });
    }
    assert_eq!(restore(frame, &partial).unwrap(), report);
    assert!(!partial.join(&path).exists());
    fs::rename(&held, backup.join(&path)).unwrap();
    assert_eq!(restore(frame, &target).unwrap(), full);
    assert_eq!(fs::read(target.join(&path)).unwrap(), CHICAGO_TZIF_BYTES);
    assert_eq!(prepare_recovery_bundle(&target, input).unwrap().frame_bytes, sealed.frame_bytes);
}

#[test]
fn numbered_anchor_must_match_the_replayed_cut_before_sealing_or_installation() {
    use fpline_ledger::anchor::{encode_stored_anchor_json, publish_anchor};

    let base = temp_dir("numbered");
    let source = base.join("source");
    let backup = base.join("backup");
    let target = base.join("target");
    fs::create_dir_all(source.join("ops")).unwrap();
    let mut store = LedgerStore::open(source.join("ledger"), "local-posix-fs").unwrap();
    commit_pair(&mut store, "first");
    let time = TimeEvidence::new(TimeSource::Ntp, Instant::from_unix_seconds(1_796_083_222), Some(7)).unwrap();
    let stack = hash(b"Cargo.lock:bd308");
    let anchor = publish_anchor(&store, "anc_0000000000000042", 2, 3, 4, hash(b"tz"),
        stack, "rev-a", time).unwrap();
    let mut input = make_input("backup", false);
    input.anchor_id = anchor.anchor_id.clone();
    input.anchor_digest = *anchor.digest().as_bytes();
    let path = format!("ops/{}.json", anchor.anchor_id);
    let seconds = time.observed_at().unix_seconds();
    let encode = |a, world: &str| encode_stored_anchor_json(a, seconds, world).unwrap();
    let prepare = || prepare_recovery_bundle(&source, input.clone());
    assert!(prepare().is_err(), "missing numbered anchor");
    fs::write(source.join(&path), encode(&anchor, "sho.foreign.1")).unwrap();
    assert!(prepare().is_err(), "valid envelope from another world");
    let original = encode(&anchor, &input.world_id);
    fs::write(source.join(&path), &original).unwrap();
    let mut bad_stack = input.clone();
    bad_stack.stack_lock_digest = *hash(b"another lock").as_bytes();
    assert!(prepare_recovery_bundle(&source, bad_stack).is_err());

    // Re-seal the envelope AND the caller's anchor digest around a false
    // state root. Only recomputing the cut from the real history catches it.
    let mut forged = anchor.clone();
    forged.state_roots.insert(ContextId::CellFil, hash(b"another root"));
    fs::write(source.join(&path), encode(&forged, &input.world_id)).unwrap();
    let mut bad_root = input.clone();
    bad_root.anchor_digest = *forged.digest().as_bytes();
    assert!(matches!(prepare_recovery_bundle(&source, bad_root),
        Err(RecoveryError::Io(detail)) if detail.contains("does not match sealed recovery anchor")));
    assert!(!source.join("erb").exists());
    fs::write(source.join(&path), &original).unwrap();
    let prepared = prepare().unwrap();
    let bundle = &prepared.bundle;
    assert!(bundle.external_receipts.iter().any(|r|
        r.receipt_id == "ops:sealed_anchor" && r.digest == *hash(&original).as_bytes()));
    assert!(bundle.absence_list.iter().any(|a|
        a.object_ref == "ops:tz_snapshot" && a.reason.contains(&anchor.tz_snapshot.to_hex())));
    assert!(!bundle.external_receipts.iter().any(|r| r.receipt_id.starts_with("tzif:")));
    let versions = BTreeSet::from([1, 2]);
    let epochs = &bundle.registry_epochs;
    let copy = || backup_bundle_to_domain(&source, &prepared, &backup, "origin", "backup", &versions, epochs);
    // The archive frame itself is pinned, including data outside the
    // canonical Anchor digest. No copy may take a substitute from disk.
    let mut alternate = anchor.clone();
    alternate.record_time = TimeEvidence::new(TimeSource::Manual, time.observed_at(), Some(7)).unwrap();
    assert_eq!(alternate.digest(), anchor.digest());
    let other = encode(&alternate, &input.world_id);
    assert_ne!(other, original);
    fs::write(source.join(&path), &other).unwrap();
    assert!(matches!(copy(), Err(RecoveryError::BundleDigestMismatch { .. })));
    assert!(!backup.exists());
    fs::write(source.join(&path), &original).unwrap();
    copy().unwrap();
    assert_eq!(fs::read(backup.join(&path)).unwrap(), original);
    let verify = || verify_bundle_at_destination(&backup, &prepared.frame_bytes, "origin", "backup",
        &versions, epochs, false, 0).unwrap();
    let refuse = || {
        let result = restore_bundle_to_empty_host(&backup, &prepared.frame_bytes,
            Some(&prepared.bundle_digest_hex), &target, "origin", "restored", &versions, epochs,
            |_| -> Result<bool, String> { panic!("invalid anchor must be refused before projection replay") });
        assert!(result.is_err());
        assert!(!target.exists());
    };
    fs::rename(backup.join(&path), base.join("saved-anchor")).unwrap();
    assert!(matches!(&verify().class_statuses[&ReplayClass::Integrity],
        ReplayClassStatus::Partial { missing } if missing.iter().any(|s| s == "missing_receipt:ops:sealed_anchor")));
    refuse();
    fs::write(backup.join(&path), &other).unwrap();
    assert_eq!(verify().class_statuses[&ReplayClass::Integrity].tag(), "not_met");
    refuse();
    fs::write(backup.join(&path), &original).unwrap();
    assert_eq!(read_verified_bundle_context(&backup, bundle, ContextId::CellFil).unwrap().len(), 1);
    #[cfg(unix)]
    {
        let stale = backup.join("projection/stale");
        let journal = backup.join("cas/journal");
        fs::create_dir_all(&stale).unwrap();
        fs::create_dir_all(&journal).unwrap();
        fs::write(stale.join("ignored"), b"untrusted projection").unwrap();
        // Neither an unlisted CAS entry nor an ignored projection may
        // leave the numbered anchor installed on a failed restore.
        for (i, dir) in [&journal, &stale].into_iter().enumerate() {
            let link = dir.join("loose");
            std::os::unix::fs::symlink(backup.join(&path), &link).unwrap();
            refuse();
            fs::rename(link, base.join(format!("saved-link-{i}"))).unwrap();
        }
        let restored = restore_bundle_to_empty_host(&backup, &prepared.frame_bytes,
            Some(&prepared.bundle_digest_hex), &target, "origin", "restored", &versions, epochs,
            |dir| rebuild_filings(dir, bundle).map(Some)).unwrap();
        assert!(restored.projections_rebuilt_from_genesis);
        assert_eq!(restored.copied_projections_ignored, 1);
        assert!(!target.join("projection").exists());
        assert_eq!(fs::read(target.join(&path)).unwrap(), original);
    }
    commit_pair(&mut store, "second");
    assert!(matches!(prepare(), Err(RecoveryError::Io(detail))
        if detail.contains("does not match sealed recovery anchor")));
}

#[test]
fn restore_missing_decoder_partial_for_later_batches_and_footers() {
    let ctx = ContextId::CellFil;
    // Isolate a footer, an interior batch, and a version repeated in both.
    for (first, second, last) in [(2, 2, 1), (1, 2, 1), (2, 1, 1)] {
        let base = temp_dir("mixed-decoders");
        let primary = base.join("primary");
        let backup = base.join("backup");
        let target = base.join("restore");
        fs::create_dir_all(primary.join("ops")).unwrap();
        fs::write(primary.join("ops/forecast_vault.json"), b"{}").unwrap();
        let mut store = LedgerStore::open(primary.join("ledger"), "local-posix-fs").unwrap();
        let time = TimeEvidence::new(TimeSource::Manual, Instant::from_unix_seconds(1_796_083_200), Some(1)).unwrap();
        let filing = DeltaRecord {
            subject: "filing-308".into(), kind: "filing".into(), lane: "public".into(),
            cas_root: None, refs: vec![], payload: b"filed".to_vec(),
        };
        for (id, delta) in [("tariff", tariff()), ("filing", filing)] {
            store.append_batch(ctx, id, "writer-fil", "rev1", hash(b"Cargo.lock:bd308"),
                DurabilityClass::Durable, vec![delta], vec![], Some(time)).unwrap();
        }
        let path = store.active_segment_path(ctx);
        let batches = store.batches_for(ctx);
        let (_, footer) = fpline_ledger::encode_segment(ctx, batches, last).unwrap();
        let mut mixed = Vec::new();
        for frame in [batches[0].encode_frame(first).unwrap(), batches[1].encode_frame(second).unwrap(),
            footer.encode_frame(last).unwrap()] {
            mixed.extend_from_slice(&(frame.len() as u32).to_le_bytes());
            mixed.extend_from_slice(&frame);
        }
        drop(store);
        fs::rename(&path, base.join("uniform.seg")).unwrap();
        fs::write(&path, &mixed).unwrap();

        let cut = prepare_recovery_bundle(&primary, make_input("backup", true)).unwrap();
        let expected = rebuild_filings(&primary, &cut.bundle).unwrap();
        let prepared = prepare_recovery_bundle_with_projection(&primary, make_input("backup", true), Some(expected)).unwrap();
        let bundle = &prepared.bundle;
        assert_eq!(bundle.segments.len(), 1);
        assert_eq!(bundle.segments[0].format_version, first);
        let epochs = &bundle.registry_epochs;
        let limited = BTreeSet::from([first]);
        let copy = |versions| backup_bundle_with_rebuild(&primary, &prepared, &backup,
            "origin", "backup", versions, epochs, Some(&rebuild_filings)).unwrap();
        let partial = copy(&limited);
        assert_eq!(partial.class_statuses[&ReplayClass::Integrity], ReplayClassStatus::Met);
        let missing = if first == 1 { 2 } else { 1 };
        assert_eq!(partial.class_statuses[&ReplayClass::Decode], ReplayClassStatus::Partial {
            missing: vec![format!("format_version:CELL-FIL#1@v{missing}")],
        });
        let full = copy(&BTreeSet::from([1, 2]));
        assert_eq!(full.class_statuses[&ReplayClass::Decode], ReplayClassStatus::Met);
        assert_ne!(partial.report_digest, full.report_digest);
        let source = fpline_ledger::recovery::RestoreSource::open(&backup, &prepared.bundle_digest_hex).unwrap();
        let empty = base.join("empty");
        fs::create_dir(&empty).unwrap();
        let admitted = std::cell::Cell::new(false);
        let checked = source.restore_with_report_check(&empty, "origin", "restore", &limited, epochs, None,
            Some(RestoreReportCheck { replay_digest: expected, check: &|preview| {
                assert_eq!(preview, &partial);
                assert!(fs::read_dir(&empty).unwrap().next().is_none());
                assert!(!admitted.replace(true));
                Ok(())
            }}), |dir| {
                assert!(admitted.get());
                let digest = rebuild_filings(dir, bundle)?;
                // The independently measured result must supersede admission.
                fs::rename(dir.join("ops/forecast_vault.json"), base.join("held-vault"))
                    .map_err(|e| e.to_string())?;
                Ok(Some(digest))
            }).unwrap();
        assert_ne!(checked.report_digest, partial.report_digest);
        assert!(matches!(&checked.class_statuses[&ReplayClass::Integrity],
            ReplayClassStatus::Partial { missing } if missing.iter().any(|item| item.contains("forecast_blinding_vault"))));
        let restored = restore_bundle_to_empty_host(&backup, &prepared.frame_bytes,
            Some(&prepared.bundle_digest_hex), &target, "origin", "restore", &limited, epochs,
            |dir| rebuild_filings(dir, bundle).map(Some)).unwrap();
        assert_eq!(restored, partial);
        assert_eq!(fs::read(target.join(path.strip_prefix(&primary).unwrap())).unwrap(), mixed);
    }
}

#[test]
fn vault_limit_matches_service_restart_on_prepare_copy_verify_and_restore() {
    let base = temp_dir("vault-bound");
    let primary = base.join("primary");
    let backup = base.join("backup");
    let target = base.join("target");
    let vault = "ops/forecast_vault.json";
    let limit = fpline_formats::json::MAX_BYTES;
    let mut bytes = b"{}".to_vec();
    bytes.resize(limit, b' ');
    fpline_runtime::fs_ops::write_atomic_private(&primary.join("ops"), "forecast_vault.json", &bytes).unwrap();
    let prepare = || prepare_recovery_bundle(&primary, make_input("backup", true));
    let sealed = prepare().unwrap();
    let versions = BTreeSet::from([1, 2]);
    let epochs = &sealed.bundle.registry_epochs;
    let copy = || backup_bundle_to_domain(&primary, &sealed, &backup, "origin", "backup", &versions, epochs);
    let oversize = |path| fs::OpenOptions::new().write(true).open(path).unwrap().set_len(limit as u64 + 1).unwrap();
    let capped = |e| matches!(e, RecoveryError::Io(m) if m.contains(&format!("exceeds {limit}-byte cap")));
    oversize(primary.join(vault));
    assert!(capped(prepare().unwrap_err()));
    assert!(capped(copy().unwrap_err()));
    assert!(!backup.exists());
    fs::write(primary.join(vault), &bytes).unwrap();
    let report = copy().unwrap();
    assert_eq!(fs::read(backup.join(vault)).unwrap(), bytes);
    oversize(backup.join(vault));
    assert!(capped(copy().unwrap_err()));
    assert!(capped(verify_bundle_at_destination(&backup, &sealed.frame_bytes,
        "origin", "backup", &versions, epochs, false, 0).unwrap_err()));
    assert!(capped(restore_bundle_to_empty_host(&backup, &sealed.frame_bytes, Some(&sealed.bundle_digest_hex),
        &target, "origin", "restore", &versions, epochs, |_| Ok(false)).unwrap_err()));
    assert!(!target.exists());
    assert_eq!(fs::metadata(backup.join(vault)).unwrap().len(), limit as u64 + 1);
    fs::write(backup.join(vault), &bytes).unwrap();
    assert_eq!(copy().unwrap(), report);
}

#[test]
fn vault_is_sealed_even_without_forecasts_and_only_authenticated_bytes_are_installed() {
    let base = temp_dir("vault");
    let primary = base.join("primary");
    let backup = base.join("backup");
    let vault = "ops/forecast_vault.json";
    let original = br#"{"nonce":"abcd"}"#;
    let replaced = br#"{"nonce":"abce"}"#;
    fs::create_dir_all(primary.join("ops")).unwrap();
    fs::write(primary.join(vault), original).unwrap();
    let mut store = LedgerStore::open(primary.join("ledger"), "local-posix-fs").unwrap();
    let time = TimeEvidence::new(TimeSource::Manual, Instant::from_unix_seconds(1_796_083_200), Some(1)).unwrap();
    store.append_batch(ContextId::CellFil, "batch-vault", "writer-fil", "rev1", hash(b"stack"),
        DurabilityClass::Durable, vec![tariff()], vec![], Some(time)).unwrap();
    let prepared = prepare_recovery_bundle(&primary, make_input("backup", true)).unwrap();
    let bundle = &prepared.bundle;
    assert!(bundle.lane_tags.contains("internal"));
    assert!(bundle.blinding_vault_included);
    assert_eq!(bundle.external_receipts.len(), 1);
    assert_eq!(bundle.external_receipts[0].receipt_id, "ops:forecast_vault.json");
    assert_eq!(bundle.external_receipts[0].digest, *hash(original).as_bytes());
    let versions = BTreeSet::from([1, 2]);
    let epochs = &bundle.registry_epochs;
    let copy = || backup_bundle_with_rebuild(&primary, &prepared, &backup, "origin", "backup",
        &versions, epochs, Some(&rebuild_filings));
    fs::write(primary.join(vault), replaced).unwrap();
    assert!(matches!(copy(), Err(RecoveryError::BundleDigestMismatch { .. })));
    assert!(!backup.exists());
    fs::write(primary.join(vault), original).unwrap();
    assert_eq!(copy().unwrap().class_statuses[&ReplayClass::Decode], ReplayClassStatus::Met);
    let verify = |frame: &[u8]| verify_bundle_at_destination(&backup, frame,
        "origin", "backup", &versions, epochs, false, 0);
    let installed = backup.join("erb").join(format!("{}.erb", prepared.erb_id));
    let retained = base.join("retained.erb");
    fs::rename(&installed, &retained).unwrap();
    assert!(matches!(verify(&prepared.frame_bytes), Err(RecoveryError::BundleNotFound(_))));
    fs::rename(retained, installed).unwrap();
    let restore = |manifest: &EvidenceRecoveryBundle, target: &str| {
        restore_bundle_to_empty_host(&backup, &manifest.encode_frame(ERB_CURRENT_VERSION).unwrap(),
            Some(&hex32(&manifest.bundle_digest().unwrap())), &base.join(target),
            "origin", "recovery", &versions, epochs, |dir| rebuild_filings(dir, manifest).map(|_| true))
    };
    fs::write(backup.join(vault), replaced).unwrap();
    let report = verify(&prepared.frame_bytes).unwrap();
    assert_eq!(report.class_statuses[&ReplayClass::Integrity].tag(), "not_met");
    assert!(matches!(restore(bundle, "corrupt"), Err(RecoveryError::BundleDigestMismatch { .. })));
    assert!(!base.join("corrupt").exists());

    fs::rename(backup.join(vault), base.join("retained")).unwrap();
    let missing = restore(bundle, "missing").unwrap();
    assert!(matches!(&missing.class_statuses[&ReplayClass::Decode],
        ReplayClassStatus::Partial { missing } if
            missing.iter().any(|s| s == "missing_receipt:ops:forecast_vault.json")
            && missing.iter().any(|s| s == "forecast_blinding_vault(OPEN-SUB-14)")));
    assert!(!base.join("missing").join(vault).exists());

    // An old frame only claimed inclusion. Even a readable file cannot
    // authenticate itself, and should never be installed as trusted keys.
    fpline_runtime::fs_ops::write_atomic_private(&backup.join("ops"), "forecast_vault.json", original).unwrap();
    let mut legacy = bundle.clone();
    legacy.external_receipts.clear();
    let legacy_report = restore(&legacy, "legacy").unwrap();
    assert!(matches!(&legacy_report.class_statuses[&ReplayClass::Integrity],
        ReplayClassStatus::Partial { missing } if missing == &["forecast_blinding_vault(OPEN-SUB-14)"]));
    assert!(!base.join("legacy").join(vault).exists());
    let mut mislabeled = bundle.clone();
    mislabeled.lane_tags.remove("internal");
    assert!(verify(&mislabeled.encode_frame(ERB_CURRENT_VERSION).unwrap()).is_err());
    let mut undeclared = bundle.clone();
    undeclared.blinding_vault_included = false;
    assert!(verify(&undeclared.encode_frame(ERB_CURRENT_VERSION).unwrap()).is_err());
    assert_eq!(restore(bundle, "valid").unwrap().class_statuses[&ReplayClass::Decode], ReplayClassStatus::Met);
    assert_eq!(fs::read(base.join("valid").join(vault)).unwrap(), original);
    #[cfg(unix)]
    for path in [backup.join(vault), base.join("valid").join(vault)] {
        use std::os::unix::fs::PermissionsExt;
        assert_eq!(fs::metadata(path).unwrap().permissions().mode() & 0o777, 0o600);
    }
}

#[test]
fn legacy_combiner_cut_rejects_unlisted_authority_and_noncanonical_receipt_names() {
    let dir = temp_dir("legacy-cut");
    let root = dir.join("ledger");
    let mut store = LedgerStore::open(&root, "local-posix-fs").unwrap();
    commit_pair(&mut store, "one");
    drop(store);
    fs::rename(root.join("combiner.heads"), dir.join("old.heads")).unwrap();
    let sealed = prepare_recovery_bundle(&dir, make_input("backup", false)).unwrap();
    let versions = BTreeSet::from([1, 2]);
    let verify = |frame: &[u8]| verify_bundle_at_destination(&dir, frame, "origin", "backup", &versions,
        &sealed.bundle.registry_epochs, false, 0);
    assert!(verify(&sealed.frame_bytes).is_ok());
    assert!(!root.join("combiner.heads").exists());
    let mut forged = sealed.bundle.clone();
    forged.external_receipts[0].receipt_id = "ledger_commit:tx-../../outside.commit".into();
    assert!(verify(&forged.encode_frame(2).unwrap()).is_err());
    let mut store = LedgerStore::open(&root, "local-posix-fs").unwrap();
    commit_pair(&mut store, "two");
    drop(store);
    fs::rename(root.join("combiner.heads"), dir.join("new.heads")).unwrap();
    // All original files still match, but this journal replays a later cut.
    assert!(verify(&sealed.frame_bytes).is_err());
    assert!(fpline_ledger::recovery::read_verified_bundle_context(
        &dir, &sealed.bundle, ContextId::CellFil).is_err());
}

#[test]
fn erb_prepare_backup_verify_corrupt_partial_and_empty_host_restore() {
    let src_dir = temp_dir("src");
    let backup_dir = temp_dir("backup");
    let restore_dir = temp_dir("restore");
    // Ensure restore_dir is genuinely empty.
    assert!(fs::read_dir(&restore_dir).unwrap().next().is_none());

    // 1. Write real authority ledger segments (CELL-FIL + CELL-FCST).
    let mut store = LedgerStore::open(src_dir.join("ledger"), "local-posix-fs").unwrap();
    let lock_dig = hash(b"Cargo.lock:bd308");
    let te1 = TimeEvidence::new(TimeSource::Manual, Instant::from_unix_seconds(1_796_083_200), Some(1)).unwrap();
    let te2 = TimeEvidence::new(TimeSource::Manual, Instant::from_unix_seconds(1_796_083_210), Some(1)).unwrap();
    store
        .append_batch(
            ContextId::CellFil,
            "bat_fil_1",
            "writer-fil",
            "rev1",
            lock_dig,
            DurabilityClass::Durable,
            vec![DeltaRecord {
                subject: "ff_bd308_01".into(),
                kind: "filing".into(),
                lane: "public".into(),
                cas_root: None,
                refs: Vec::new(),
                payload: b"185000000".to_vec(),
            }, tariff()],
            Vec::new(),
            Some(te1),
        )
        .unwrap();
    store
        .append_batch(
            ContextId::CellFcst,
            "bat_fcst_1",
            "writer-fcst",
            "rev1",
            lock_dig,
            DurabilityClass::Durable,
            vec![DeltaRecord {
                subject: "fc_bd308_01".into(),
                kind: "forecast".into(),
                lane: "internal".into(),
                cas_root: None,
                refs: Vec::new(),
                payload: b"commit-digest".to_vec(),
            }],
            Vec::new(),
            Some(te2),
        )
        .unwrap();
    drop(store);

    // 2. Write real CAS chunk + root + forecast blinding vault.
    let chunk_bytes = b"sealed-filing-pdf-payload-bytes";
    let mut cas = CasStore::open(src_dir.join("cas")).unwrap();
    let (object, seal) = cas.put_bytes(chunk_bytes).unwrap();
    assert_eq!(cas.verify_object(object.root).unwrap(), object);
    let chunk_hex = hex32(hash(chunk_bytes).as_bytes());
    let root_hex = object.root.to_hex();
    let root_bytes = fs::read(cas.root_path(object.root)).unwrap();
    let seal_bytes = fs::read(src_dir.join("cas/journal").join(format!("{seal}.obseal"))).unwrap();
    fs::create_dir_all(src_dir.join("ops")).unwrap();
    fs::write(
        src_dir.join("ops").join("forecast_vault.json"),
        br#"{"fc_bd308_01":{"nonce":"abcd"}}"#,
    )
    .unwrap();

    // 3. Prepare sealed ERB bundle; CELL-FCST automatically taints lane_tags with "internal".
    let prepared = prepare_recovery_bundle(&src_dir, make_input("backup-host-b", true)).unwrap();
    assert!(prepared.erb_id.starts_with("erb_"));
    assert!(prepared.bundle.lane_tags.contains("internal"));
    assert_eq!(prepared.bundle.segments.len(), 2);
    assert!(
        prepared.bundle.segments.iter().all(|s| s.format_version == 2),
        "must record real FPLN v2 header format_version from disk segments"
    );
    assert_eq!(prepared.bundle.cas_objects.len(), 1);
    assert_eq!(prepared.bundle.external_receipts.len(), 3);
    assert!(prepared.bundle.external_receipts.iter().any(|r|
        r.receipt_id == format!("cas_root:{root_hex}") && r.digest == *hash(&root_bytes).as_bytes()));
    assert!(prepared.bundle.external_receipts.iter().any(|r|
        r.receipt_id == format!("cas_seal:{seal}.obseal") && r.digest == *hash(&seal_bytes).as_bytes()));
    assert!(prepared.bundle.external_receipts.iter().any(|r|
        r.receipt_id == "ops:forecast_vault.json"
            && r.digest == *hash(br#"{"fc_bd308_01":{"nonce":"abcd"}}"#).as_bytes()));
    assert!(prepared.bundle.blinding_vault_included);

    // Lookup by both erb_id and full 64-hex bundle_digest works cleanly; path traversal is refused!
    let by_id = load_bundle_by_id_or_digest(&src_dir, &prepared.erb_id).unwrap();
    let by_dig = load_bundle_by_id_or_digest(&src_dir, &prepared.bundle_digest_hex).unwrap();
    assert_eq!(by_id.bundle_digest_hex, prepared.bundle_digest_hex);
    assert_eq!(by_dig.erb_id, prepared.erb_id);
    assert!(matches!(
        load_bundle_by_id_or_digest(&src_dir, "erb_../../etc/passwd"),
        Err(RecoveryError::BundleNotFound(_))
    ));

    let live_vers = BTreeSet::from([1u16, 2u16]);
    let epochs = prepared.bundle.registry_epochs.clone();

    // 4. Same failure domain is refused.
    assert_eq!(
        backup_bundle_to_domain(
            &src_dir,
            &prepared,
            &backup_dir,
            "primary-host-a",
            "primary-host-a",
            &live_vers,
            &epochs,
        ),
        Err(RecoveryError::SameFailureDomain)
    );
    assert_eq!(
        backup_bundle_to_domain(
            &src_dir,
            &prepared,
            &src_dir,
            "primary-host-a",
            "backup-host-b",
            &live_vers,
            &epochs,
        ),
        Err(RecoveryError::SameFailureDomain)
    );
    // Nested backup inside source_data_dir MUST be refused WITHOUT creating the nested directory.
    let nested_backup = src_dir.join("nested_backup_sub");
    assert_eq!(
        backup_bundle_to_domain(
            &src_dir,
            &prepared,
            &nested_backup,
            "primary-host-a",
            "backup-host-b",
            &live_vers,
            &epochs,
        ),
        Err(RecoveryError::SameFailureDomain)
    );
    assert!(
        !nested_backup.exists(),
        "rejected nested backup must not mutate source directory"
    );

    // 5. Exercise distinct declared domains in local directories. Physical
    // placement requires independent evidence beyond the class report.
    let backup_rep = backup_bundle_with_rebuild(
        &src_dir,
        &prepared,
        &backup_dir,
        "primary-host-a",
        "backup-host-b",
        &live_vers,
        &epochs,
        Some(&rebuild_filings),
    )
    .unwrap();
    assert!(backup_rep.separate_failure_domain);
    assert!(backup_rep.projections_rebuilt_from_genesis);
    assert_eq!(backup_rep.class_statuses[&ReplayClass::Integrity], ReplayClassStatus::Met);
    assert_eq!(backup_rep.class_statuses[&ReplayClass::Decode], ReplayClassStatus::Met);
    assert_eq!(backup_rep.class_statuses[&ReplayClass::Reproduce].tag(), "not_met");
    assert_eq!(backup_rep.class_statuses[&ReplayClass::Reexecute].tag(), "not_met");

    // 6. Corrupting a single byte of a CAS chunk makes destination verify fail (NotMet).
    let backup_chunk = backup_dir
        .join("cas")
        .join("chunks")
        .join(format!("{chunk_hex}.chunk"));
    let mut bad_bytes = chunk_bytes.to_vec();
    bad_bytes[0] ^= 0xFF;
    fs::write(&backup_chunk, &bad_bytes).unwrap();
    let bad_rep = verify_bundle_at_destination(
        &backup_dir,
        &prepared.frame_bytes,
        "primary-host-a",
        "backup-host-b",
        &live_vers,
        &epochs,
        true,
        0,
    )
    .unwrap();
    assert_eq!(bad_rep.class_statuses[&ReplayClass::Integrity].tag(), "not_met");
    assert_eq!(bad_rep.class_statuses[&ReplayClass::Decode].tag(), "not_met");
    let reject_corrupt_cas = || {
        let result = restore_bundle_to_empty_host(
            &backup_dir, &prepared.frame_bytes, Some(&prepared.bundle_digest_hex),
            &restore_dir, "primary-host-a", "recovery-host-c", &live_vers, &epochs,
            |_| -> Result<bool, String> { panic!("corrupt CAS must never be installed") },
        );
        assert!(matches!(result, Err(RecoveryError::BundleDigestMismatch { .. })));
        assert_eq!(fs::read_dir(&restore_dir).unwrap().count(), 0);
    };
    reject_corrupt_cas();
    // Restore original chunk bytes.
    fs::write(&backup_chunk, chunk_bytes).unwrap();
    let backup_root = backup_dir.join("cas/roots").join(format!("{root_hex}.root"));
    fs::write(&backup_root, b"incorrect root").unwrap();
    reject_corrupt_cas();
    fs::write(&backup_root, root_bytes).unwrap();

    // 7. Plant 2 fake copied projection files in backup_dir/projection/ and verify restore IGNORES them (§39.5).
    fs::create_dir_all(backup_dir.join("projection")).unwrap();
    fs::write(backup_dir.join("projection").join("copied.db"), b"untrusted-projection").unwrap();
    fs::write(backup_dir.join("projection").join("stale.wal"), b"untrusted-wal").unwrap();

    let restore_rep = restore_bundle_to_empty_host(
        &backup_dir,
        &prepared.frame_bytes,
        Some(&prepared.bundle_digest_hex),
        &restore_dir,
        "primary-host-a",
        "recovery-host-c",
        &live_vers,
        &epochs,
        |target| {
            // Re-open LedgerStore from restored bytes to prove segments replay cleanly from genesis.
            let reopened = LedgerStore::open(target.join("ledger"), "local-posix-fs")
                .map_err(|e| e.to_string())?;
            if reopened.head(ContextId::CellFil).seq != 1
                || reopened.head(ContextId::CellFcst).seq != 1
            {
                return Err("restored ledger heads did not match committed sequences".into());
            }
            rebuild_filings(target, &prepared.bundle).map(|_| true)
        },
    )
    .unwrap();
    assert_eq!(restore_rep.copied_projections_ignored, 2);
    assert!(restore_rep.projections_rebuilt_from_genesis);
    assert!(
        !restore_dir.join("projection").exists(),
        "copied projection files must NEVER be copied onto restored host"
    );
    assert_eq!(restore_rep.class_statuses[&ReplayClass::Integrity], ReplayClassStatus::Met);
    assert_eq!(restore_rep.class_statuses[&ReplayClass::Decode], ReplayClassStatus::Met);
    CasStore::inspect_existing(restore_dir.join("cas"), |restored| {
        assert_eq!(restored.verify_object(object.root).unwrap(), object);
        assert_eq!(restored.obligations()[&seal], ObSealRecord::decode_frame(&seal_bytes).unwrap());
    }).unwrap();

    // 8. Restoring onto a non-empty target, regular file, or overlapping backup dir MUST be refused.
    let non_empty_err = restore_bundle_to_empty_host(
        &backup_dir,
        &prepared.frame_bytes,
        None,
        &restore_dir,
        "primary-host-a",
        "recovery-host-c",
        &live_vers,
        &epochs,
        |_| Ok(true),
    );
    assert_eq!(non_empty_err, Err(RecoveryError::TargetNotEmpty));

    let colliding_file = temp_dir("file-collision").join("not_a_dir");
    fs::write(&colliding_file, b"regular-file").unwrap();
    assert_eq!(
        restore_bundle_to_empty_host(
            &backup_dir,
            &prepared.frame_bytes,
            None,
            &colliding_file,
            "primary-host-a",
            "recovery-host-c",
            &live_vers,
            &epochs,
            |_| Ok(true),
        ),
        Err(RecoveryError::TargetNotEmpty)
    );
    assert_eq!(
        restore_bundle_to_empty_host(
            &backup_dir,
            &prepared.frame_bytes,
            None,
            &backup_dir.join("nested_restore"),
            "primary-host-a",
            "recovery-host-c",
            &live_vers,
            &epochs,
            |_| Ok(true),
        ),
        Err(RecoveryError::SameFailureDomain)
    );

    // 9. Metamorphic invariant: Prepare -> backup -> restore -> re-prepare at same anchor yields identical digest!
    let reprepared = prepare_recovery_bundle(&restore_dir, make_input("backup-host-d", true)).unwrap();
    assert_eq!(reprepared.bundle_digest_hex, prepared.bundle_digest_hex);
    assert_eq!(reprepared.erb_id, prepared.erb_id);

    // 10. Wave-8 hardening: traversal context/cas_root rejected, plus-sign hex rejected, and symlinks fail closed!
    let mut bad_ctx = prepared.bundle.clone();
    bad_ctx.segments.push(fpline_formats::erb::BundleSegmentEntry {
        context: "../../etc".into(),
        seq: 1,
        format_version: 1,
        digest: [0x11; 32],
        byte_len: 1,
        lanes: BTreeSet::new(),
    });
    assert!(
        verify_bundle_at_destination(
            &backup_dir,
            &bad_ctx.encode_frame(fpline_formats::erb::ERB_CURRENT_VERSION).unwrap(),
            "primary-host-a",
            "backup-host-b",
            &live_vers,
            &epochs,
            true,
            0,
        )
        .is_err(),
        "non-canonical traversal segment context must fail closed"
    );
    let mut bad_root = prepared.bundle.clone();
    bad_root.external_receipts.push(fpline_formats::erb::BundleExternalReceipt {
        receipt_id: "cas_root:../../secret".into(),
        digest: [0x22; 32],
    });
    assert!(
        verify_bundle_at_destination(
            &backup_dir,
            &bad_root.encode_frame(fpline_formats::erb::ERB_CURRENT_VERSION).unwrap(),
            "primary-host-a",
            "backup-host-b",
            &live_vers,
            &epochs,
            true,
            0,
        )
        .is_err(),
        "traversal cas_root receipt_id must fail closed"
    );
    // Wave-9 SD-LOW #8: non-vacuous +a hex rejection (pre-scan rejection even with corrupt .erb present,
    // plus non-canonical chunk filename rejected during prepare_recovery_bundle).
    let plus_dir = std::env::temp_dir().join(format!("fpline_erb_plus_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&plus_dir);
    std::fs::create_dir_all(plus_dir.join("erb")).unwrap();
    std::fs::write(plus_dir.join("erb").join("corrupt.erb"), b"not-a-frame").unwrap();
    assert!(
        matches!(
            load_bundle_by_id_or_digest(&plus_dir, &"+a".repeat(32)),
            Err(RecoveryError::BundleNotFound(_))
        ),
        "plus-sign hex must be rejected BEFORE scanning erb/"
    );
    std::fs::create_dir_all(plus_dir.join("cas").join("chunks")).unwrap();
    std::fs::write(
        plus_dir.join("cas").join("chunks").join(format!("{}.chunk", "+a".repeat(32))),
        b"bad",
    )
    .unwrap();
    assert!(
        matches!(
            prepare_recovery_bundle(
                &plus_dir,
                PrepareBundleInput {
                    anchor_id: prepared.bundle.anchor_id.clone(),
                    anchor_digest: prepared.bundle.anchor_digest,
                    world_id: prepared.bundle.world_id.clone(),
                    requested_class: ReplayClass::Decode,
                    stack_lock_digest: prepared.bundle.stack_lock_digest,
                    registry_epochs: epochs.clone(),
                    failure_domain_id: "dom-a".into(),
                    include_blinding_vault: false,
                    absence_list: Vec::new(),
                    extra_lanes: BTreeSet::new(),
                },
            ),
            Err(RecoveryError::Io(ref m)) if m.contains("non-canonical")
        ),
        "plus-sign .chunk filename must fail with non-canonical error"
    );
    let _ = std::fs::remove_dir_all(&plus_dir);

    // Wave-9 SD-HIGH #1: tampered prepared.erb_id traversal / absolute path refused with BundleDigestMismatch!
    for evil_id in ["../../pwn", "/tmp/fpline_erb_evil_abs"] {
        let mut evil = prepared.clone();
        evil.erb_id = evil_id.into();
        let evil_bak = std::env::temp_dir().join(format!("fpline_erb_evil_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&evil_bak);
        let res = backup_bundle_to_domain(&src_dir, &evil, &evil_bak, "src-dom", "dst-dom", &live_vers, &epochs);
        assert!(matches!(res, Err(RecoveryError::BundleDigestMismatch { .. })), "evil erb_id `{evil_id}` must fail: {res:?}");
        assert!(!std::path::Path::new("/tmp/fpline_erb_evil_abs.erb").exists());
        let _ = std::fs::remove_dir_all(&evil_bak);
    }

    // Wave-9 SD-LOW #10: digest-scan rejects mismatched .erb filename & non-canonical gen-+ / gen-1 segments are ignored.
    let mis_dir = std::env::temp_dir().join(format!("fpline_erb_mis_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&mis_dir);
    std::fs::create_dir_all(mis_dir.join("erb")).unwrap();
    std::fs::write(mis_dir.join("erb").join("spoofed.erb"), &prepared.frame_bytes).unwrap();
    assert!(
        matches!(
            load_bundle_by_id_or_digest(&mis_dir, &prepared.bundle_digest_hex),
            Err(RecoveryError::BundleDigestMismatch { .. })
        ),
        "digest scan must verify filename == <erb_id>.erb"
    );
    std::fs::create_dir_all(mis_dir.join("ledger").join("CELL-FIL")).unwrap();
    std::fs::write(mis_dir.join("ledger").join("CELL-FIL").join("gen-+000001.seg"), b"garbage").unwrap();
    std::fs::write(mis_dir.join("ledger").join("CELL-FIL").join("gen-1.seg"), b"garbage").unwrap();
    let prep_mis = prepare_recovery_bundle(
        &mis_dir,
        PrepareBundleInput {
            anchor_id: prepared.bundle.anchor_id.clone(),
            anchor_digest: prepared.bundle.anchor_digest,
            world_id: prepared.bundle.world_id.clone(),
            requested_class: ReplayClass::Decode,
            stack_lock_digest: prepared.bundle.stack_lock_digest,
            registry_epochs: epochs.clone(),
            failure_domain_id: "dom-a".into(),
            include_blinding_vault: false,
            absence_list: Vec::new(),
            extra_lanes: BTreeSet::new(),
        },
    )
    .expect("non-canonical gen-+ / gen-1 ignored");
    assert!(prep_mis.bundle.segments.is_empty());
    let _ = std::fs::remove_dir_all(&mis_dir);

    #[cfg(unix)]
    {
        let sym_dir = std::env::temp_dir().join(format!("fpline_erb_sym_{}", std::process::id()));
        let sym_bak = std::env::temp_dir().join(format!("fpline_erb_sym_bak_{}", std::process::id()));
        let ext_dir = std::env::temp_dir().join(format!("fpline_erb_ext_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&sym_dir);
        let _ = std::fs::remove_dir_all(&sym_bak);
        let _ = std::fs::remove_dir_all(&ext_dir);
        let sym_erb = sym_dir.join("erb");
        std::fs::create_dir_all(&sym_erb).unwrap();
        let target_erb = backup_dir.join("erb").join(format!("{}.erb", prepared.erb_id));
        std::os::unix::fs::symlink(&target_erb, sym_erb.join(format!("{}.erb", prepared.erb_id))).unwrap();
        assert!(
            matches!(load_bundle_by_id_or_digest(&sym_dir, &prepared.erb_id), Err(RecoveryError::Io(_))),
            "symlinked .erb file must fail closed with RecoveryError::Io"
        );
        // Sibling backup dir so paths_overlap is false and copy_tree_files actually executes!
        let sym_cas = sym_dir.join("cas").join("chunks");
        std::fs::create_dir_all(&sym_cas).unwrap();
        let ext = sym_dir.join("outside.bin");
        std::fs::write(&ext, b"x").unwrap();
        std::os::unix::fs::symlink(&ext, sym_cas.join(format!("{}.chunk", "c".repeat(64)))).unwrap();
        let r_sym_copy = backup_bundle_to_domain(
            &sym_dir,
            &prepared,
            &sym_bak,
            "src-dom",
            "dst-dom",
            &live_vers,
            &epochs,
        );
        assert!(
            matches!(r_sym_copy, Err(RecoveryError::Io(ref m)) if m.contains("symlink")),
            "backup copy_tree_files must fail closed on planted symlink: {r_sym_copy:?}"
        );
        // Wave-9 SD-HIGH #2: destination dir symlink write escape (backup_dir/cas -> ext_dir) blocked!
        let _ = std::fs::remove_dir_all(&sym_bak);
        std::fs::create_dir_all(&sym_bak).unwrap();
        std::fs::create_dir_all(&ext_dir).unwrap();
        std::os::unix::fs::symlink(&ext_dir, sym_bak.join("cas")).unwrap();
        let r_dst_sym = backup_bundle_to_domain(&src_dir, &prepared, &sym_bak, "src-dom", "dst-dom", &live_vers, &epochs);
        assert!(
            matches!(r_dst_sym, Err(RecoveryError::Io(ref m)) if m.contains("symlink")),
            "destination dir symlink escape must fail closed: {r_dst_sym:?}"
        );
        // Wave-9 SD-HIGH #2: symlinked erb/ directory read escape blocked!
        let _ = std::fs::remove_dir_all(&sym_dir);
        std::fs::create_dir_all(&sym_dir).unwrap();
        std::os::unix::fs::symlink(backup_dir.join("erb"), sym_dir.join("erb")).unwrap();
        assert!(
            matches!(load_bundle_by_id_or_digest(&sym_dir, &prepared.erb_id), Err(RecoveryError::Io(ref m)) if m.contains("symlink")),
            "symlinked erb/ directory must fail closed"
        );
        // Wave-9 SD-HIGH #2: dangling cas symlink on source fails closed (NOT silently skipped!)
        let _ = std::fs::remove_dir_all(&sym_bak);
        std::os::unix::fs::symlink(ext_dir.join("missing_target"), sym_dir.join("cas")).unwrap();
        let r_dang = backup_bundle_to_domain(&sym_dir, &prepared, &sym_bak, "src-dom", "dst-dom", &live_vers, &epochs);
        assert!(
            matches!(r_dang, Err(RecoveryError::Io(ref m)) if m.contains("symlink")),
            "dangling source cas symlink must fail closed: {r_dang:?}"
        );
        // Wave-9 SD-HIGH #2: dangling restore target_dir symlink fails closed!
        let dang_tgt = std::env::temp_dir().join(format!("fpline_erb_dtgt_{}", std::process::id()));
        let _ = std::fs::remove_file(&dang_tgt);
        std::os::unix::fs::symlink(ext_dir.join("no_such_dir"), &dang_tgt).unwrap();
        let r_rt = restore_bundle_to_empty_host(
            &backup_dir,
            &prepared.frame_bytes,
            Some(&prepared.bundle_digest_hex),
            &dang_tgt,
            "src-dom",
            "dst-dom",
            &live_vers,
            &epochs,
            |_| Ok(true),
        );
        assert!(
            matches!(r_rt, Err(RecoveryError::Io(ref m)) if m.contains("symlink")),
            "dangling restore target symlink must fail closed: {r_rt:?}"
        );
        // Wave-10 SD-HIGH #1, SD-MED #5/#8, SD-HIGH #2: lexical `link/..` and dangling `paths_overlap`,
        // trailing-slash symlink backup_dir, tampered bundle_digest_hex/bundle, symlink LedgerStore root.
        let ov_base = std::env::temp_dir().join(format!("fpline_erb_ov_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&ov_base);
        std::fs::create_dir_all(ov_base.join("src").join("sub")).unwrap();
        std::fs::create_dir_all(ov_base.join("other")).unwrap();
        std::os::unix::fs::symlink(ov_base.join("src").join("sub"), ov_base.join("other").join("link")).unwrap();
        assert!(
            fpline_ledger::recovery::paths_overlap(&ov_base.join("src"), &ov_base.join("other").join("link").join("..")).unwrap(),
            "link/.. resolving into src must report overlap"
        );
        std::os::unix::fs::symlink(ov_base.join("src").join("new_sub"), ov_base.join("other").join("dang")).unwrap();
        assert!(
            fpline_ledger::recovery::paths_overlap(&ov_base.join("src"), &ov_base.join("other").join("dang")).unwrap(),
            "dangling symlink pointing inside src must report overlap"
        );
        let trailing_sym = std::path::PathBuf::from(format!("{}/", ov_base.join("other").join("link").display()));
        assert!(
            matches!(
                backup_bundle_to_domain(&src_dir, &prepared, &trailing_sym, "src-dom", "dst-dom", &live_vers, &epochs),
                Err(RecoveryError::Io(ref m)) if m.contains("symlink")
            ),
            "trailing-slash symlink backup_dir must fail closed"
        );
        let mut bad_dig = prepared.clone();
        bad_dig.bundle_digest_hex = "0".repeat(64);
        assert!(matches!(
            backup_bundle_to_domain(&src_dir, &bad_dig, &ov_base.join("fresh_bak"), "src-dom", "dst-dom", &live_vers, &epochs),
            Err(RecoveryError::BundleDigestMismatch { .. })
        ));
        let mut bad_bundle = prepared.clone();
        bad_bundle.bundle.blinding_vault_included = !bad_bundle.bundle.blinding_vault_included;
        assert!(matches!(
            backup_bundle_to_domain(&src_dir, &bad_bundle, &ov_base.join("fresh_bak2"), "src-dom", "dst-dom", &live_vers, &epochs),
            Err(RecoveryError::BundleDigestMismatch { .. })
        ));
        let err_ls = fpline_ledger::LedgerStore::open(ov_base.join("other").join("link"), "test")
            .err()
            .expect("symlinked LedgerStore root_dir must fail closed");
        assert!(format!("{err_ls:?}").contains("symlink"), "got {err_ls:?}");
        // Wave-11 SD-1/SD-2/SD-3/SD-9/SD-11: parent-traversal (`..`) bypasses, overflowing seg gen, struct-mismatch.
        let mut domain_mismatch = prepared.clone();
        domain_mismatch.bundle.failure_domain_id = "tampered-domain".into();
        assert!(
            matches!(
                backup_bundle_to_domain(&src_dir, &domain_mismatch, &ov_base.join("fresh_bak3"), "src-dom", "dst-dom", &live_vers, &epochs),
                Err(RecoveryError::BundleDigestMismatch { ref observed, .. }) if observed.contains("struct-mismatch")
            ),
            "failure_domain_id-only mismatch must emit distinct struct-mismatch error"
        );
        let bak_via_src = src_dir.join("never_create").join("..").join("..").join("other_bak");
        assert!(
            matches!(
                backup_bundle_to_domain(&src_dir, &prepared, &bak_via_src, "src-dom", "dst-dom", &live_vers, &epochs),
                Err(RecoveryError::Io(ref m)) if m.contains("parent-traversal")
            ),
            "backup_dir with `..` must fail closed without creating dirs inside src"
        );
        assert!(fs::symlink_metadata(src_dir.join("never_create")).is_err());
        let nonempty_tgt = ov_base.join("nonempty_host");
        fs::create_dir_all(&nonempty_tgt).unwrap();
        fs::write(nonempty_tgt.join("keep.txt"), b"keep").unwrap();
        let valid_bak = ov_base.join("valid_bak");
        backup_bundle_to_domain(&src_dir, &prepared, &valid_bak, "src-dom", "dst-dom", &live_vers, &epochs).unwrap();
        assert!(
            matches!(
                restore_bundle_to_empty_host(
                    &valid_bak,
                    &prepared.frame_bytes,
                    None,
                    &nonempty_tgt.join("newdir").join(".."),
                    "src-dom",
                    "dst-dom",
                    &live_vers,
                    &epochs,
                    |_| Ok(true),
                ),
                Err(RecoveryError::Io(ref m)) if m.contains("parent-traversal")
            ),
            "restore to <nonempty>/newdir/.. must fail closed"
        );
        assert!(fs::symlink_metadata(nonempty_tgt.join("newdir")).is_err());
        let err_dd = LedgerStore::open(ov_base.join("other").join("link").join("sub").join(".."), "test")
            .err()
            .expect("parent-traversal LedgerStore root_dir must fail closed");
        assert!(format!("{err_dd:?}").contains("parent-traversal"), "got {err_dd:?}");
        let ovf_dir = ov_base.join("ovf_ledger");
        fs::create_dir_all(ovf_dir.join("CELL-FIL")).unwrap();
        fs::write(ovf_dir.join("CELL-FIL").join("gen-18446744073709551616.seg"), b"").unwrap();
        let err_ovf = LedgerStore::open(&ovf_dir, "test")
            .err()
            .expect("overflowing segment gen must fail closed");
        assert!(format!("{err_ovf:?}").contains("overflow"), "got {err_ovf:?}");
        // Wave-11 SC-2: CellGate advancing 0 -> 1 after repair_prepare must trigger 561 StaleRepairHeads on repair_run.
        let cg_dir = ov_base.join("cg_stale_ledger");
        let mut cg_store = LedgerStore::open(&cg_dir, "test").unwrap();
        let cg_te = TimeEvidence::new(TimeSource::Manual, Instant::from_unix_seconds(1_796_083_200), Some(1)).unwrap();
        cg_store.register_writer(ContextId::CellFil, "w-fil");
        cg_store.register_writer(ContextId::CellGate, "w-gate");
        let fil_rcpt = cg_store
            .append_batch(
                ContextId::CellFil,
                "bat_cg_fil",
                "w-fil",
                "rev1",
                hash(b"lock"),
                DurabilityClass::Durable,
                vec![DeltaRecord {
                    subject: "ff_1".into(),
                    kind: "filing".into(),
                    lane: "public".into(),
                    cas_root: None,
                    refs: Vec::new(),
                    payload: b"{}".to_vec(),
                }],
                vec![],
                Some(cg_te.clone()),
            )
            .unwrap();
        let seg_bytes = fs::read(cg_store.active_segment_path(ContextId::CellFil)).unwrap();
        let f2 = fpline_ledger::F2Disposition::StoppedPossiblyCommitted {
            context: ContextId::CellFil,
            verified_prefix_seq: fil_rcpt.seq,
            verified_head_digest: fil_rcpt.digest,
            damaged_seq: fil_rcpt.seq + 1,
            source_digest: hash(&seg_bytes),
            reason: "test roll".into(),
        };
        let plan = cg_store.repair_prepare(ContextId::CellFil, &f2, vec![]).unwrap();
        cg_store
            .append_batch(
                ContextId::CellGate,
                "bat_cg_gate",
                "w-gate",
                "rev1",
                hash(b"lock"),
                DurabilityClass::Durable,
                vec![DeltaRecord {
                    subject: "gtr_1".into(),
                    kind: "gate".into(),
                    lane: "public".into(),
                    cas_root: None,
                    refs: Vec::new(),
                    payload: b"{}".to_vec(),
                }],
                vec![],
                Some(cg_te),
            )
            .unwrap();
        assert!(
            matches!(
                cg_store.repair_run(&plan, plan.plan_digest),
                Err(fpline_ledger::store::LedgerError::StaleRepairHeads {
                    code: 561,
                    context: ContextId::CellGate,
                    ..
                })
            ),
            "CellGate 0->1 advance must return 561 StaleRepairHeads"
        );
        let _ = std::fs::remove_dir_all(&ov_base);
        let _ = std::fs::remove_file(&dang_tgt);
        let _ = std::fs::remove_dir_all(&sym_dir);
        let _ = std::fs::remove_dir_all(&sym_bak);
        let _ = std::fs::remove_dir_all(&ext_dir);
    }

    // Wave-12 SD-2/3/4/12/13/15 (cross-platform): empty path, tampered RepairPlan, CellAud 0->1,
    // prepare_recovery_bundle overflow, leading-zero non-canonical gen ignored, deleted root_dir never recreated.
    let w12_base = std::env::temp_dir().join(format!("fpline_w12_ledger_{}", std::process::id()));
    let _ = fs::remove_dir_all(&w12_base);
    fs::create_dir_all(&w12_base).unwrap();
    assert!(matches!(fpline_ledger::recovery::paths_overlap(std::path::Path::new(""), &w12_base), Err(RecoveryError::Io(_))));
    assert!(LedgerStore::open(std::path::Path::new(""), "test").is_err());

    let erb_ovf = w12_base.join("erb_ovf");
    fs::create_dir_all(erb_ovf.join("ledger").join("CELL-FIL")).unwrap();
    fs::write(erb_ovf.join("ledger").join("CELL-FIL").join("gen-000000000000000000001.seg"), b"").unwrap();
    // Wave-13 W12-SD-11: leading '0' + value > u64::MAX proves guard skips before parse::<u64>() PosOverflow.
    fs::write(erb_ovf.join("ledger").join("CELL-FIL").join("gen-018446744073709551616.seg"), b"").unwrap();
    assert!(
        prepare_recovery_bundle(&erb_ovf, make_input("h-lz", false)).is_ok(),
        "leading-zero 7+ digit non-canonical segment must be ignored, not overflow"
    );
    assert!(LedgerStore::open(erb_ovf.join("ledger"), "test").is_ok());
    fs::write(erb_ovf.join("ledger").join("CELL-FIL").join("gen-18446744073709551616.seg"), b"").unwrap();
    assert!(
        matches!(
            prepare_recovery_bundle(&erb_ovf, make_input("h-ovf", false)),
            Err(RecoveryError::Io(ref m)) if m.contains("overflow")
        ),
        "prepare_recovery_bundle must fail closed on u64-overflowing segment generation"
    );

    let aud_dir = w12_base.join("aud_ledger");
    let mut aud_store = LedgerStore::open(&aud_dir, "test").unwrap();
    let te = TimeEvidence::new(TimeSource::Manual, Instant::from_unix_seconds(1_796_083_200), Some(1)).unwrap();
    aud_store.register_writer(ContextId::CellFil, "w-fil");
    aud_store.register_writer(ContextId::CellAud, "w-aud");
    let fil_r = aud_store
        .append_batch(
            ContextId::CellFil,
            "bat_w12_fil",
            "w-fil",
            "rev1",
            hash(b"lock"),
            DurabilityClass::Durable,
            vec![DeltaRecord {
                subject: "ff_w12".into(),
                kind: "filing".into(),
                lane: "public".into(),
                cas_root: None,
                refs: Vec::new(),
                payload: b"{}".to_vec(),
            }],
            vec![],
            Some(te.clone()),
        )
        .unwrap();
    let f_bytes = fs::read(aud_store.active_segment_path(ContextId::CellFil)).unwrap();
    let disp = fpline_ledger::F2Disposition::StoppedPossiblyCommitted {
        context: ContextId::CellFil,
        verified_prefix_seq: fil_r.seq,
        verified_head_digest: fil_r.digest,
        damaged_seq: fil_r.seq + 1,
        source_digest: hash(&f_bytes),
        reason: "w12".into(),
    };
    let plan = aud_store.repair_prepare(ContextId::CellFil, &disp, vec![]).unwrap();
    let aud_r = aud_store
        .append_batch(
            ContextId::CellAud,
            "bat_w12_aud",
            "w-aud",
            "rev1",
            hash(b"lock"),
            DurabilityClass::Durable,
            vec![DeltaRecord {
                subject: "aud_1".into(),
                kind: "audit".into(),
                lane: "internal".into(),
                cas_root: None,
                refs: Vec::new(),
                payload: b"{}".to_vec(),
            }],
            vec![],
            Some(te.clone()),
        )
        .unwrap();
    // Tampering pub RepairPlan.expected_heads while keeping old plan_digest MUST fail InvalidRepairPlan (W11-SD-3).
    let mut tampered = plan.clone();
    tampered.expected_heads.insert(
        ContextId::CellAud,
        fpline_ledger::ContextHead { seq: aud_r.seq, digest: aud_r.digest },
    );
    assert!(matches!(
        aud_store.repair_run(&tampered, plan.plan_digest),
        Err(fpline_ledger::store::LedgerError::InvalidRepairPlan { .. })
    ));
    // Unmodified plan MUST refuse 561 StaleRepairHeads for CellAud 0 -> 1.
    assert!(matches!(
        aud_store.repair_run(&plan, plan.plan_digest),
        Err(fpline_ledger::store::LedgerError::StaleRepairHeads {
            code: 561,
            context: ContextId::CellAud,
            ..
        })
    ));
    // Wave-13 W12-SD-12: newline/CR/NUL in affected_anchors rejected in compute_repair_plan & repair_run.
    assert!(matches!(
        aud_store.compute_repair_plan(ContextId::CellFil, &disp, vec!["anc_1\nanchor:anc_2".into()]),
        Err(fpline_ledger::store::LedgerError::InvalidRepairPlan { .. })
    ));
    let mut inj_plan = plan.clone();
    inj_plan.affected_anchors = vec!["anc_1\nanchor:anc_2".into()];
    inj_plan.plan_digest = hash(&inj_plan.canonical_bytes());
    assert!(matches!(
        aud_store.repair_run(&inj_plan, inj_plan.plan_digest),
        Err(fpline_ledger::store::LedgerError::InvalidRepairPlan { .. })
    ));
    // Wave-13 W12-SD-6: post-open symlinked context dir refused by log_verify_segment and repair_run.
    #[cfg(unix)]
    {
        let outside_ctx = w12_base.join("outside_ctx");
        fs::create_dir_all(&outside_ctx).unwrap();
        let sym_ledger = w12_base.join("sym_ctx_ledger");
        let mut sym_store = LedgerStore::open(&sym_ledger, "test").unwrap();
        sym_store
            .append_batch(
                ContextId::CellFil,
                "bat_sym_1",
                "w-fil",
                "rev1",
                hash(b"lock"),
                DurabilityClass::Durable,
                vec![],
                vec![],
                Some(te.clone()),
            )
            .unwrap();
        let real_ctx = sym_ledger.join("CELL-FIL");
        let seg_bytes = fs::read(real_ctx.join("gen-000001.seg")).unwrap();
        fs::write(outside_ctx.join("gen-000001.seg"), &seg_bytes).unwrap();
        let sym_disp = fpline_ledger::F2Disposition::StoppedPossiblyCommitted {
            context: ContextId::CellFil,
            verified_prefix_seq: 1,
            verified_head_digest: sym_store.head(ContextId::CellFil).digest,
            damaged_seq: 2,
            source_digest: hash(&seg_bytes),
            reason: "sym".into(),
        };
        let sym_plan = sym_store.compute_repair_plan(ContextId::CellFil, &sym_disp, vec![]).unwrap();
        fs::remove_dir_all(&real_ctx).unwrap();
        std::os::unix::fs::symlink(&outside_ctx, &real_ctx).unwrap();
        let err_lv = sym_store.log_verify_segment(ContextId::CellFil, 1, false).unwrap_err();
        assert!(format!("{err_lv}").contains("symlink"), "got {err_lv}");
        let err_rr = sym_store.repair_run(&sym_plan, sym_plan.plan_digest).unwrap_err();
        assert!(format!("{err_rr}").contains("symlink"), "got {err_rr}");
    }
    // Deleting root_dir post-open must fail closed WITHOUT recreating root_dir (W11-SD-2)
    // and without leaking first-writer ownership (W12-SD-13).
    let del_dir = w12_base.join("del_ledger");
    let mut del_store = LedgerStore::open(&del_dir, "test").unwrap();
    fs::remove_dir_all(&del_dir).unwrap();
    assert!(del_store
        .append_batch(
            ContextId::CellFil,
            "bat_after_del",
            "w-fil",
            "rev1",
            hash(b"lock"),
            DurabilityClass::Durable,
            vec![],
            vec![],
            Some(te),
        )
        .is_err());
    assert_eq!(
        del_store.writer_owner(ContextId::CellFil),
        None,
        "failed pre-publish append must not leak first-writer ownership (W13-SC-7)"
    );
    assert!(fs::symlink_metadata(&del_dir).is_err(), "deleted ledger root must NOT be recreated without lock");
    let _ = fs::remove_dir_all(&w12_base);
}
