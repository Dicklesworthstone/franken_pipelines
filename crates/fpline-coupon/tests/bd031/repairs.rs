//! PO-TRENCH-10. Only private synthetic ledgers enter these ledger-side exercises.

use super::{
    cases::{at_cut, delta, witness},
    evidence::Pack,
};
use fpline_core::{Digest, hash::hash};
use fpline_ledger::{
    CommitReceipt, ContextHead, ContextId, F2Disposition, LedgerError, LedgerStore, publish_anchor,
    read_segment_batches_readonly, verify_segment_bytes,
};
use fpline_object::CasStore;
use fpline_runtime::storage::DurabilityClass;
use std::{fs, path::Path};

const FIL: ContextId = ContextId::CellFil;
const AUD: ContextId = ContextId::CellAud;

pub(super) struct ResultRow {
    pub name: &'static str,
    pub action: &'static str,
    pub source: Digest,
    pub retained: Digest,
    pub plan: Option<Digest>,
    pub restored: Option<Digest>,
    pub receipt: Digest,
    pub anchor: Digest,
    pub evidence: Vec<u8>,
}

fn write_record(
    store: &mut LedgerStore,
    context: ContextId,
    name: &str,
    revision: &str,
    lock: Digest,
) -> Result<CommitReceipt, LedgerError> {
    let w = witness(context, store.head(context));
    store.append_batch(
        context,
        name,
        "bd031-fixture",
        revision,
        lock,
        DurabilityClass::Durable,
        vec![delta(name, name.as_bytes(), None)],
        vec![w],
        Some(at_cut()),
    )
}

fn receipt_bytes(r: &CommitReceipt) -> Vec<u8> {
    format!(
        "{}\n{}\n{}\n{}\n{}\n{}\n{}\n",
        r.batch_id,
        r.context.as_str(),
        r.seq,
        r.digest,
        r.mmr_bag_digest,
        r.backend_manifest_digest,
        r.segment_file
    )
    .into_bytes()
}

// Reconstruct on a *separate* private destination only after checking the
// independent receipt. A reconstructed candidate cannot replace the source.
fn reviewed_copy(
    destination: &Path,
    intact: &[u8],
    receipt: &CommitReceipt,
    expected: Digest,
) -> Digest {
    assert_eq!(hash(intact), expected);
    let batches = read_segment_batches_readonly(intact).unwrap();
    let last = batches.last().unwrap();
    assert_eq!((last.seq, last.digest()), (receipt.seq, receipt.digest));
    let mut restored = LedgerStore::open(destination, "bd031-private").unwrap();
    for batch in batches {
        let original = batch.digest();
        let r = restored
            .append_batch(
                batch.context,
                batch.batch_id,
                batch.producer,
                batch.code_rev,
                batch.stack_lock_digest,
                batch.durability,
                batch.deltas,
                batch.witnesses,
                Some(batch.record_time),
            )
            .unwrap();
        assert_eq!(original, r.digest);
        if r.seq == receipt.seq {
            assert_eq!(&r, receipt);
        }
    }
    let bytes = fs::read(restored.active_segment_path(FIL)).unwrap();
    assert_eq!(bytes, intact);
    assert!(
        matches!(restored.log_verify_segment(FIL, receipt.seq, false).unwrap(),
        F2Disposition::Healthy { last_seq: 2, head_digest, .. } if head_digest == receipt.digest)
    );
    hash(&bytes)
}

pub(super) fn exercise(
    work: &Path,
    name: &'static str,
    revision: &str,
    lock: Digest,
    cas: &mut CasStore,
) -> ResultRow {
    let dir = work.join(name);
    fs::create_dir(&dir).unwrap();
    let mut ledger = LedgerStore::open(dir.join("ledger"), "bd031-private").unwrap();
    let first = write_record(&mut ledger, FIL, "fixture-1", revision, lock).unwrap();
    let corrupt = name == "corrupt_before_receipt";
    let staged = name == "staged_tx_ambiguous";
    assert!(corrupt || staged || name == "uncommitted_torn_tail");
    let receipt = if corrupt {
        write_record(&mut ledger, FIL, "fixture-2", revision, lock).unwrap()
    } else {
        first
    };
    let original = ledger.active_segment_path(FIL);
    let clean = fs::read(&original).unwrap();
    let before = hash(&clean);
    let (copy, _) = cas.put_bytes(&clean).unwrap();
    let (independent, _) = cas.put_bytes(&receipt_bytes(&receipt)).unwrap();
    let anchor = publish_anchor(
        &ledger,
        format!("anc_{name}"),
        1,
        1,
        1,
        hash(b"bd031.fixed-utc"),
        lock,
        revision,
        at_cut(),
    )
    .unwrap();
    ledger.verify_published_cut(&anchor).unwrap();
    if staged {
        // The writer infers ambiguity from its staged participant table even
        // when the verifier's caller has no independent cross-context flag.
        let entries = [FIL, AUD].map(|c| {
            (
                c,
                format!("staged-{}", c.as_str()),
                "bd031-fixture".into(),
                vec![delta("pending", b"unsettled", None)],
                vec![witness(c, ledger.head(c))],
            )
        });
        ledger
            .stage_cross_context("tx-pending", entries.into(), revision, lock, at_cut())
            .unwrap();
    }
    let mut damage = clean;
    if corrupt {
        // A malformed first record *before* the independently retained seq-2 receipt.
        damage[4] ^= 1;
    } else {
        damage.extend_from_slice(&[11, 0]);
    }
    fs::write(&original, &damage).unwrap();
    let source = hash(&damage);
    let mut pack = Pack::default();
    pack.add("source", &damage);
    pack.add("anchor", &anchor.canonical_bytes());
    let disposition = ledger.log_verify_segment(FIL, receipt.seq, false).unwrap();
    assert_eq!(
        disposition,
        verify_segment_bytes(FIL, &damage, receipt.seq, staged)
    );
    assert_eq!(fs::read(&original).unwrap(), damage);
    assert_eq!(
        cas.get_verified(independent.root).unwrap().1,
        receipt_bytes(&receipt)
    );
    let anchors = vec![anchor.anchor_id.clone()];
    let (action, plan_digest, restored) = if corrupt {
        assert!(matches!(disposition, F2Disposition::RecordedLoss {
            damaged_seq: 1, acked_boundary_seq: 2, source_digest, .. } if source_digest == source));
        // No authority to truncate confirmed loss, even with a matching hash.
        assert!(matches!(
            ledger.repair_prepare(FIL, &disposition, anchors),
            Err(LedgerError::InvalidRepairPlan { .. })
        ));
        assert!(
            matches!(write_record(&mut ledger, FIL, "blocked", revision, lock),
            Err(LedgerError::WriterDegraded(r)) if r.code.code() == 542 && r.code.exit_code() == 4)
        );
        assert!(read_segment_batches_readonly(&damage).is_err());
        let intact = cas.get_verified(copy.root).unwrap().1;
        let restored = reviewed_copy(&dir.join("reconstructed"), &intact, &receipt, before);
        pack.add("reconstruction_candidate", &intact);
        assert_eq!(ledger.active_segment_path(FIL), original);
        ("recorded_loss_copy_for_review", None, restored)
    } else {
        if staged {
            assert!(
                matches!(disposition, F2Disposition::StoppedPossiblyCommitted {
                verified_prefix_seq: 1, source_digest, .. } if source_digest == source)
            );
        } else {
            assert!(matches!(disposition, F2Disposition::QuarantinedTornTail {
                verified_prefix_seq: 1, source_digest, .. } if source_digest == source));
        }
        let mut plan = ledger
            .repair_prepare(FIL, &disposition, anchors.clone())
            .unwrap();
        assert_eq!(plan.source_segment_digest, source);
        assert_eq!(plan.expected_heads, ledger.all_heads());
        assert_eq!(plan.verified_head_digest, receipt.digest);
        assert_eq!(ledger.is_degraded(FIL).unwrap().code.code(), 542);
        assert!(
            matches!(write_record(&mut ledger, FIL, "blocked", revision, lock),
            Err(LedgerError::WriterDegraded(r)) if r.code.code() == 542)
        );
        if staged {
            pack.add("superseded_plan", &plan.canonical_bytes());
            write_record(&mut ledger, AUD, "advance", revision, lock).unwrap();
            assert!(matches!(
                ledger.repair_run(&plan, plan.plan_digest),
                Err(LedgerError::StaleRepairHeads {
                    context: AUD,
                    code: 561,
                    exit_code: 6,
                    ..
                })
            ));
            assert_eq!(fs::read(&original).unwrap(), damage);
            assert_eq!(ledger.active_segment_path(FIL), original);
            let old = plan.plan_digest;
            plan = ledger.repair_prepare(FIL, &disposition, anchors).unwrap();
            assert_ne!(old, plan.plan_digest);
        }
        assert_eq!(hash(&plan.canonical_bytes()), plan.plan_digest);
        pack.add("reviewed_plan", &plan.canonical_bytes());
        let result = ledger.repair_run(&plan, plan.plan_digest).unwrap();
        assert_eq!(result.retained_old_segment, original);
        assert_eq!(result.retained_old_digest, source);
        assert_eq!(result.new_generation, 2);
        assert_eq!(
            result.restored_head,
            ContextHead {
                seq: receipt.seq,
                digest: receipt.digest
            }
        );
        let new_path = ledger.active_segment_path(FIL);
        assert_ne!(new_path, original);
        let verified = fs::read(&new_path).unwrap();
        assert_eq!(hash(&verified), before);
        assert_eq!(verified, cas.get_verified(copy.root).unwrap().1);
        pack.add("new_generation", &verified);
        ledger.verify_published_cut(&anchor).unwrap();
        if !staged {
            let resumed = write_record(&mut ledger, FIL, "resumed", revision, lock).unwrap();
            let visible = read_segment_batches_readonly(&fs::read(&new_path).unwrap()).unwrap();
            assert_eq!(visible.len(), 2);
            assert_eq!(visible[1].prev_hash, receipt.digest);
            assert_eq!(visible[1].digest(), resumed.digest);
        }
        let action = if staged {
            "stopped_reviewed_after_561"
        } else {
            "quarantined_resumed"
        };
        (action, Some(plan.plan_digest), hash(&verified))
    };
    assert_eq!(ledger.head(ContextId::CellGate), ContextHead::GENESIS);
    let retained = fs::read(&original).unwrap();
    assert_eq!(damage, retained, "source rewrite during {name}");
    pack.add("retained", &retained);
    ResultRow {
        name,
        action,
        source,
        retained: hash(&retained),
        plan: plan_digest,
        restored: Some(restored),
        receipt: independent.root,
        anchor: anchor.digest(),
        evidence: pack.0,
    }
}
