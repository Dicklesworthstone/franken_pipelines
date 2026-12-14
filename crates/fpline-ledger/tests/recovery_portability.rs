//! BD-308: an exact recovery cut survives without the original process or host.
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use fpline_core::hash::hash;
use fpline_formats::erb::{ERB_CURRENT_VERSION, ReplayClass, ReplayClassStatus};
use fpline_ledger::{Anchor, ContextId, DeltaRecord, LedgerStore, publish_anchor};
use fpline_ledger::recovery::{PrepareBundleInput, PreparedErbArtifact, backup_bundle_to_domain,
    load_recovery_anchor, prepare_recovery_bundle, read_recovery_histories,
    restore_bundle_to_empty_host, verify_bundle_at_destination};
use fpline_runtime::DurabilityClass;
use fpline_time::{Instant, TimeEvidence, TimeSource};

static NEXT: AtomicU64 = AtomicU64::new(0);
fn directory(label: &str) -> PathBuf {
    let path = std::env::temp_dir().join(format!("fpline-recovery-{label}-{}-{}-{}",
        std::process::id(), std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos(),
        NEXT.fetch_add(1, Ordering::Relaxed)));
    fs::create_dir_all(&path).unwrap();
    path
}
fn time() -> TimeEvidence {
    TimeEvidence::new(TimeSource::Ntp, Instant::from_unix_seconds(1_790_123_456), Some(3)).unwrap()
}
fn delta(id: &str) -> DeltaRecord {
    DeltaRecord { subject: id.into(), kind: "recovery.fixture".into(), lane: "internal".into(),
        cas_root: None, refs: Vec::new(), payload: id.as_bytes().to_vec() }
}
fn append(store: &mut LedgerStore, context: ContextId, id: &str) {
    store.append_batch(context, id, context.as_str(), "recovery-revision", hash(b"stack"),
        DurabilityClass::Durable, vec![delta(id)], Vec::new(), Some(time())).unwrap();
}
fn fixture(root: &Path) -> (PreparedErbArtifact, Anchor) {
    let mut store = LedgerStore::open(root.join("ledger"), "local-posix-fs").unwrap();
    append(&mut store, ContextId::CellReg, "ordinary-before");
    let entries = [ContextId::CellSrc, ContextId::CellFil].into_iter().map(|context|
        (context, format!("batch-{}", context.as_str()), context.as_str().to_owned(), vec![delta(context.as_str())], Vec::new())).collect();
    store.stage_cross_context("recovery-transaction", entries, "recovery-revision", hash(b"stack"), time()).unwrap();
    store.commit_staged_transaction("recovery-transaction").unwrap();
    let anchor = publish_anchor(&store, "anc_0000000000000042", 7, 11, 13, hash(b"tz"), hash(b"stack"), "exact-source-revision", time()).unwrap();
    fs::create_dir_all(root.join("ops")).unwrap();
    fs::write(root.join("ops").join(format!("{}.json", anchor.anchor_id)),
        fpline_ledger::anchor::encode_stored_anchor_json(&anchor, 1_790_123_460, "shp.recovery").unwrap()).unwrap();
    fs::write(root.join("ops/forecast_vault.json"), b"{}").unwrap();
    let input = PrepareBundleInput { anchor_id: anchor.anchor_id.clone(), anchor_digest: *anchor.digest().as_bytes(),
        world_id: "shp.recovery".into(), requested_class: ReplayClass::Decode, stack_lock_digest: *hash(b"stack").as_bytes(),
        registry_epochs: BTreeMap::from([("gates.toml".into(), 7)]), failure_domain_id: "backup".into(),
        include_blinding_vault: true, absence_list: Vec::new(), extra_lanes: BTreeSet::new() };
    (prepare_recovery_bundle(root, input).unwrap(), anchor)
}
fn backup(source: &Path, target: &Path, prepared: &PreparedErbArtifact) {
    let report = backup_bundle_to_domain(source, prepared, target, "original", "backup",
        &BTreeSet::from([1, 2]), &prepared.bundle.registry_epochs).unwrap();
    assert_eq!(report.class_statuses[&ReplayClass::Integrity], ReplayClassStatus::Met);
    assert!(!report.projections_rebuilt_from_genesis);
    assert_eq!(report.class_statuses[&ReplayClass::Decode].tag(), "not_met");
}

#[test]
fn restore_uses_archived_anchor_and_committed_members_and_ignores_later_authority() {
    let source = directory("source");
    let (prepared, anchor) = fixture(&source);
    assert_eq!(prepared.bundle.segments.len(), 1, "transaction members are not ordinary generations");
    assert_eq!(prepared.bundle.external_receipts.iter().filter(|r| r.receipt_id.starts_with("combiner:")).count(), 3);
    let copied = directory("copied");
    backup(&source, &copied, &prepared);
    // The original path disappears and the original writer is gone.
    let retired_source = source.with_extension("unavailable");
    fs::rename(&source, &retired_source).unwrap();
    // Simulate a backup destination which later acquired unrelated authority.
    let mut later = LedgerStore::open(copied.join("ledger"), "local-posix-fs").unwrap();
    append(&mut later, ContextId::CellScr, "after-sealed-cut");
    drop(later);
    fs::create_dir_all(copied.join("cas/chunks")).unwrap();
    let extra = hash(b"later-unreferenced-data").to_hex();
    fs::write(copied.join("cas/chunks").join(format!("{extra}.chunk")), b"later-unreferenced-data").unwrap();
    let target = directory("restored");
    let report = restore_bundle_to_empty_host(&copied, &prepared.frame_bytes, Some(&prepared.bundle_digest_hex),
        &target, "backup", "restored", &BTreeSet::from([1, 2]), &prepared.bundle.registry_epochs, |root| {
            let retained = load_recovery_anchor(root, &prepared.bundle).map_err(|e| e.to_string())?;
            assert_eq!(retained, anchor);
            let store = LedgerStore::open(root.join("ledger"), "local-posix-fs").map_err(|e| e.to_string())?;
            assert_eq!(store.head(ContextId::CellSrc).seq, 1);
            assert_eq!(store.head(ContextId::CellFil).seq, 1);
            assert_eq!(store.head(ContextId::CellScr).seq, 0);
            let rebuilt = publish_anchor(&store, &retained.anchor_id, retained.registry_epoch, retained.schema_epoch,
                retained.policy_epoch, retained.tz_snapshot, retained.stack_lock_digest, &retained.code_rev, retained.record_time)
                .map_err(|e| e.to_string())?;
            assert_eq!(rebuilt.digest(), anchor.digest());
            // This ledger test does not run a projection engine or claim decode.
            Ok(false)
        }).unwrap();
    assert_eq!(report.class_statuses[&ReplayClass::Integrity], ReplayClassStatus::Met);
    assert!(!report.projections_rebuilt_from_genesis);
    assert_eq!(report.class_statuses[&ReplayClass::Decode].tag(), "not_met");
    assert!(!target.join("ledger/CELL-SCR").exists());
    assert!(!target.join("cas/chunks").join(format!("{extra}.chunk")).exists());
    assert_eq!(read_recovery_histories(&target, &prepared.bundle).unwrap()[&ContextId::CellFil].len(), 1);
}

#[test]
fn marker_and_vault_corruption_are_detected_before_restore_writes() {
    let source = directory("tamper-source");
    let (prepared, _) = fixture(&source);
    let copied = directory("tamper-copy");
    backup(&source, &copied, &prepared);
    let marker = prepared.bundle.external_receipts.iter().find_map(|r|
        r.receipt_id.strip_prefix("combiner:").filter(|name| name.ends_with(".commit"))).unwrap();
    for path in [copied.join("ledger/combiner").join(marker), copied.join("ops/forecast_vault.json")] {
        let original = fs::read(&path).unwrap();
        let mut bad = original.clone();
        bad[0] ^= 1;
        fs::write(&path, bad).unwrap();
        let report = verify_bundle_at_destination(&copied, &prepared.frame_bytes, "original", "backup",
            &BTreeSet::from([1, 2]), &prepared.bundle.registry_epochs, false, 0).unwrap();
        assert_eq!(report.class_statuses[&ReplayClass::Integrity].tag(), "not_met");
        let target = directory("tamper-target");
        assert!(restore_bundle_to_empty_host(&copied, &prepared.frame_bytes, Some(&prepared.bundle_digest_hex),
            &target, "backup", "restored", &BTreeSet::from([1, 2]), &prepared.bundle.registry_epochs,
            |_| panic!("corrupt evidence must never reach the rebuild callback")).is_err());
        assert!(fs::read_dir(&target).unwrap().next().is_none());
        fs::write(path, original).unwrap();
    }
}

#[test]
fn missing_manifest_files_refuse_before_any_restore_or_backup_writes() {
    let source = directory("missing-source");
    let (prepared, _) = fixture(&source);
    let copied = directory("missing-copy");
    backup(&source, &copied, &prepared);
    let member = prepared.bundle.external_receipts.iter().find_map(|receipt|
        receipt.receipt_id.strip_prefix("combiner:").filter(|name| name.ends_with(".seg"))).unwrap();
    let generation = &prepared.bundle.segments[0];
    let paths = [
        copied.join("ledger/combiner").join(member),
        copied.join("ops/forecast_vault.json"),
        copied.join("ledger").join(&generation.context).join(format!("gen-{:06}.seg", generation.seq)),
    ];
    for path in paths {
        // Preserve the evidence outside the copy instead of deleting a fixture.
        let withheld = directory("withheld-evidence").join("retained-file");
        fs::rename(&path, &withheld).unwrap();
        let target = directory("missing-restore-target");
        let error = restore_bundle_to_empty_host(&copied, &prepared.frame_bytes, Some(&prepared.bundle_digest_hex),
            &target, "backup", "restored", &BTreeSet::from([1, 2]), &prepared.bundle.registry_epochs,
            |_| panic!("missing retained evidence must never reach the rebuild callback")).unwrap_err();
        assert!(error.to_string().contains("retained recovery file is missing"));
        assert!(fs::read_dir(&target).unwrap().next().is_none());
        let second_copy = directory("missing-backup-target");
        assert!(backup_bundle_to_domain(&copied, &prepared, &second_copy, "backup", "second-backup",
            &BTreeSet::from([1, 2]), &prepared.bundle.registry_epochs).is_err());
        assert!(fs::read_dir(&second_copy).unwrap().next().is_none());
        fs::rename(&withheld, &path).unwrap();
    }
}

#[test]
fn delayed_copy_refuses_a_rewritten_segment_instead_of_changing_the_sealed_cut() {
    let source = directory("advance-source");
    let (prepared, _) = fixture(&source);
    let mut store = LedgerStore::open(source.join("ledger"), "local-posix-fs").unwrap();
    append(&mut store, ContextId::CellReg, "ordinary-after");
    drop(store);
    let copied = directory("advance-copy");
    assert!(backup_bundle_to_domain(&source, &prepared, &copied, "original", "backup",
        &BTreeSet::from([1, 2]), &prepared.bundle.registry_epochs).is_err());
    assert!(fs::read_dir(copied).unwrap().next().is_none());
}

#[test]
fn legacy_bundle_without_full_anchor_refuses_empty_host_restore() {
    let source = directory("legacy-source");
    let (prepared, _) = fixture(&source);
    let mut legacy = prepared.bundle.clone();
    legacy.external_receipts.retain(|r| !r.receipt_id.starts_with("anchor:"));
    let frame = legacy.encode_frame(ERB_CURRENT_VERSION).unwrap();
    let target = directory("legacy-target");
    assert!(restore_bundle_to_empty_host(&source, &frame, None, &target, "original", "restored",
        &BTreeSet::from([1, 2]), &legacy.registry_epochs,
        |_| panic!("missing anchor cannot be replaced by invented metadata")).is_err());
    assert!(fs::read_dir(target).unwrap().next().is_none());
}
