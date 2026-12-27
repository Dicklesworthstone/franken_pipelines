//! A protocol schedule and a separate persistence model share a seed and input.
//! Only a freshly decoded durable segment and its verified CAS object can feed recovery.

use fpline_automata::{
    AutomatonTable, ObligationKind, ObligationLedger, ObligationTransition, TransitionDisposition,
};
use fpline_core::{
    Digest,
    hash::{Hasher, hash},
};
use fpline_lab::{
    CaseEvidence, CaseIdentity, CaseVerdict, ChaosProfile, DiskFaultMode, FaultDurableFs,
    FaultRecipe, LabSuiteKind, PINNED_RUNTIME_FED_ORACLES, REF_PROTOCOL_ID, RunOptions,
    run_reference_protocol,
};
use fpline_ledger::{
    Anchor, CommitReceipt, ContextHead, ContextId, DeltaRecord, F2Disposition, HeadWitness,
    LedgerBatch, LedgerError, LedgerStore, MmrAccumulator, anchor::commit_record_head,
    compute_state_root, publish_anchor, read_segment_batches_readonly, verify_segment_bytes,
};
use fpline_object::{
    CasError, CasManifest, CasStore, ObSealStatus, build_merkle_layout_with_chunk_size,
};
use fpline_projection::{
    FilingFactRow, ProjectionBatch, ProjectionCut, ProjectionEvent, ProjectionStore,
    RegisteredScale,
};
use fpline_runtime::{
    BatchStatus, BatchStatusLedger,
    storage::{DurabilityClass, FlushMode, IntegrityCheck, publish_durable_with_fs},
};
use fpline_time::{Instant, TimeEvidence, TimeSource};
use std::path::Path;

use super::{
    digest,
    evidence::{Candidate, Pack},
};

pub(super) const POSTING: &str = include_str!("../../../../registries/automata/posting.toml");
const FIL: ContextId = ContextId::CellFil;
const AUD: ContextId = ContextId::CellAud;
const WRITER: &str = "bd031-filing";
const CHUNK: usize = 32;

pub(super) fn at_cut() -> TimeEvidence {
    TimeEvidence::new(
        TimeSource::Manual,
        Instant::from_unix_seconds(1_796_731_200),
        None,
    )
    .expect("fixture time")
}

pub(super) fn witness(context: ContextId, head: ContextHead) -> HeadWitness {
    HeadWitness {
        context,
        subject: "*".into(),
        expected_seq: head.seq,
        expected_digest: head.digest,
    }
}

pub(super) fn delta(subject: &str, payload: &[u8], root: Option<Digest>) -> DeltaRecord {
    DeltaRecord {
        subject: subject.into(),
        kind: "filing.fact".into(),
        lane: "public".into(),
        cas_root: root,
        refs: vec![],
        payload: payload.to_vec(),
    }
}

pub(super) struct Rig<'a> {
    pub work: &'a Path,
    pub revision: &'a str,
    pub lock: Digest,
    pub posting: &'a AutomatonTable,
    pub candidate: &'a Candidate,
}

#[derive(Debug, Eq, PartialEq)]
pub(super) struct State {
    pub payload: Digest,
    pub root: Digest,
    pub amount: i128,
    pub aborted: bool,
    pub posting: Digest,
    pub ledger: Digest,
    pub segment: Digest,
    pub anchor: Digest,
    pub projection: Digest,
    pub mmr: Digest,
}

impl State {
    pub fn baseline(&self, seed: u64, h: &mut Hasher) {
        h.update(&seed.to_le_bytes());
        h.update(self.payload.as_bytes());
        h.update(self.root.as_bytes());
        h.update(&self.amount.to_le_bytes());
        h.update(&[u8::from(self.aborted)]);
    }

    pub fn head(&self) -> Digest {
        let mut h = Hasher::new();
        h.update(b"bd031.state.v1\0");
        for d in [
            self.ledger,
            self.segment,
            self.mmr,
            self.root,
            self.payload,
            self.projection,
            self.anchor,
            self.posting,
        ] {
            h.update(d.as_bytes());
        }
        h.finalize()
    }
}

pub(super) struct Outcome {
    pub extra_effects: usize,
    pub live: usize,
    pub state: State,
    pub recovered: State,
    pub lab: CaseEvidence,
    pub batch: String,
    pub affected: String,
    pub action: &'static str,
    pub refusal: Option<u16>,
    pub seal: Option<Digest>,
    pub writer: Digest,
    pub replay: Digest,
    pub bundle: Vec<u8>,
}

fn obligations(
    table: &AutomatonTable,
    seed: u64,
    event: &str,
    root: Digest,
    evidence: Digest,
) -> (Digest, bool) {
    let mut ledger = ObligationLedger::new();
    let mut h = Hasher::new();
    h.update(table.digest().as_bytes());
    for (index, (name, proof)) in [("reserve", root), (event, evidence)]
        .into_iter()
        .enumerate()
    {
        let tx = ObligationTransition {
            transition_id: format!("tx-{seed}-{index}"),
            batch_id: seed * 2 + index as u64 + 1,
            obligation_id: format!("ob-oac-{seed}"),
            kind: ObligationKind::ObOac,
            event: name.into(),
            subject: "PIPE-01".into(),
            due_label: None,
            evidence_digest: proof,
        };
        assert_eq!(
            ledger.apply_transition(table, &tx).unwrap(),
            TransitionDisposition::Applied
        );
        assert_eq!(
            ledger.apply_transition(table, &tx).unwrap(),
            TransitionDisposition::AlreadyApplied
        );
        h.update(tx.canonical_body_digest().as_bytes());
    }
    let report = ledger.verify_conservation().unwrap();
    let counter = &report.by_kind[&ObligationKind::ObOac];
    assert!(counter.is_conserved());
    assert_eq!((counter.reserved, counter.live), (1, 0));
    let aborted = counter.aborted == 1;
    assert_eq!(aborted, event == "abort");
    assert_eq!(counter.committed, u64::from(!aborted));
    let status = ledger
        .get(&format!("ob-oac-{seed}"))
        .unwrap()
        .status
        .as_str();
    assert_eq!(status, if aborted { "aborted" } else { "committed" });
    h.update(status.as_bytes());
    (h.finalize(), aborted)
}

// Recovery must never receive the baseline ProjectionBatch or the original payload.
fn project(
    batch: &LedgerBatch,
    raw: &[u8],
    anchor: &Anchor,
    rebuild: bool,
) -> (Digest, i128, String) {
    let fields: Vec<_> = std::str::from_utf8(raw).unwrap().split('|').collect();
    assert_eq!(fields.len(), 3);
    let amount = fields[1].parse::<i128>().expect("filing cents");
    let entry = &batch.deltas[0];
    assert_eq!(entry.subject, format!("ff-{}", fields[0]));
    assert_eq!(entry.payload, hash(raw).as_bytes().as_slice());
    let projection = ProjectionBatch {
        context: batch.context.as_str().into(),
        seq: batch.seq,
        batch_digest: *batch.digest().as_bytes(),
        events: vec![ProjectionEvent::UpsertFilingFact(FilingFactRow {
            fact_id: entry.subject.clone(),
            context: batch.context.as_str().into(),
            seq: batch.seq,
            company_id: "C000640".into(),
            form_kind: "Form2".into(),
            report_year: 2026,
            schedule: "S200".into(),
            line_code: "L010".into(),
            account: "400".into(),
            amount_mantissa: amount,
            amount_scale: 2,
            amount_unit: "USD".into(),
            source_cas_digest: *entry.cas_root.unwrap().as_bytes(),
            effective_utc_ns: 1_767_225_600_000_000_000,
            decision_utc_ns: 1_796_731_200_000_000_000,
        })],
    };
    let mut store = ProjectionStore::open_segments(RegisteredScale::new("amount", 2).unwrap());
    let cut = ProjectionCut::from_heads(
        anchor.anchor_id.clone(),
        [(FIL.as_str().to_owned(), batch.seq)].into(),
    );
    let result = if rebuild {
        store
            .rebuild_from_log(&[projection], cut)
            .unwrap()
            .projection_digest
    } else {
        store.apply_batch(&projection).unwrap();
        store.seal_cut(cut).unwrap()
    };
    (Digest::from_bytes(result), amount, fields[2].to_owned())
}

struct Cut<'a> {
    seed: u64,
    receipt: &'a CommitReceipt,
    anchor: &'a Anchor,
    table: &'a AutomatonTable,
}

impl Cut<'_> {
    fn read(&self, fs: &FaultDurableFs, cas: &CasStore, bytes: &[u8], rebuild: bool) -> State {
        let receipt = self.receipt;
        let source_digest = hash(bytes);
        let head_digest = receipt.digest;
        let checked = verify_segment_bytes(FIL, bytes, receipt.seq, false);
        assert!(
            matches!(checked, F2Disposition::Healthy {
            context: FIL, last_seq: 1, head_digest: head, source_digest: source, ..
        } if head == head_digest && source == source_digest),
            "seed {}: {checked:?}",
            self.seed
        );
        let decoded = read_segment_batches_readonly(bytes).unwrap();
        assert_eq!(decoded.len(), 1, "incomplete or duplicate effect");
        let batch = &decoded[0];
        assert_eq!(batch.batch_id, receipt.batch_id);
        assert_eq!(batch.context, FIL);
        assert_eq!(batch.seq, receipt.seq);
        assert_eq!(batch.durability, DurabilityClass::Durable);
        assert_eq!(batch.digest(), head_digest);
        assert_eq!(batch.deltas.len(), 1);
        let mut mmr = MmrAccumulator::new();
        mmr.push(batch.digest());
        assert_eq!(mmr.bag_peaks(), receipt.mmr_bag_digest);
        let mut anchor = self.anchor.clone();
        anchor.contexts.insert(
            FIL,
            ContextHead {
                seq: batch.seq,
                digest: batch.digest(),
            },
        );
        anchor
            .state_roots
            .insert(FIL, compute_state_root(&decoded, batch.seq));
        anchor.commit_record_head = commit_record_head(&anchor.contexts);
        assert_eq!(anchor.digest(), self.anchor.digest());
        let root = batch.deltas[0].cas_root.expect("reachable filing payload");
        let (manifest, raw) = cas
            .get_verified_with_fs(fs, root)
            .expect("intact durable object");
        assert_eq!(manifest.root, root);
        let (projection, amount, event) = project(batch, &raw, &anchor, rebuild);
        let (posting, aborted) = obligations(self.table, self.seed, &event, root, batch.digest());
        State {
            payload: hash(&raw),
            root,
            amount,
            aborted,
            posting,
            ledger: batch.digest(),
            segment: source_digest,
            anchor: anchor.digest(),
            projection,
            mmr: mmr.bag_peaks(),
        }
    }
}

fn protocol(
    seed: u64,
    rig: &Rig<'_>,
    recipe: FaultRecipe,
    input: Digest,
    state: Digest,
) -> CaseEvidence {
    let identity = CaseIdentity::new(
        seed,
        REF_PROTOCOL_ID,
        LabSuiteKind::Commit,
        "lab-only",
        "ci.default",
        recipe.id.clone(),
        input,
        hash(
            &[
                rig.candidate.manifest.digest().as_bytes().as_slice(),
                state.as_bytes(),
            ]
            .concat(),
        ),
        hash(rig.revision.as_bytes()),
        rig.lock,
        ChaosProfile::Off,
    );
    let item = run_reference_protocol(identity, recipe, &RunOptions::default());
    assert_eq!(item.verdict, CaseVerdict::Pass, "{:?}", item.failure_reason);
    assert!(item.scheduler_steps > 0);
    assert!(
        item.boundaries_reached
            .contains(&item.recipe.target_boundary.unwrap())
    );
    assert_eq!(item.control, item.recipe.expected_control);
    assert_eq!(
        item.oracle_observations.len(),
        PINNED_RUNTIME_FED_ORACLES.len()
    );
    for (obs, name) in item
        .oracle_observations
        .iter()
        .zip(PINNED_RUNTIME_FED_ORACLES)
    {
        assert!(obs.name == name && obs.passed && obs.violation.is_none());
    }
    item
}
fn persistence_refusals(err: LedgerError, id: &str) {
    assert_eq!(err.exit_code(), 9);
    assert!(
        matches!(&err, LedgerError::PersistenceFault {
        degraded_refusal: writer, indeterminate_refusal: batch, ..
    } if (writer.code.code(), writer.code.exit_code()) == (542, 4)
        && (batch.code.code(), batch.code.exit_code()) == (505, 9)
        && batch.fix_commands.iter().any(|s| s.ends_with(&format!("--batch {id}")))),
        "expected paired refusals for {id}, got {err:?}"
    );
}

fn submit(status: &mut BatchStatusLedger, id: &str) {
    assert_eq!(
        status.submit(FIL.as_str(), id, WRITER),
        Ok(BatchStatus::InFlight)
    );
}

// A surviving staged member alone is never proof of submission success.
fn settle_absent(status: &mut BatchStatusLedger, id: &str, segment: &[u8]) {
    let visible = read_segment_batches_readonly(segment).expect("complete surviving prefix");
    assert!(
        visible
            .iter()
            .all(|b| b.batch_id != id && b.combiner_tx_id.as_deref() != Some(id))
    );
    status
        .mark_definite_absent(FIL.as_str(), id, WRITER)
        .unwrap();
    assert_eq!(
        status.lookup(FIL.as_str(), id, WRITER),
        Ok(BatchStatus::DefiniteAbsent)
    );
}

fn lost_chunk(
    seed: u64,
    fs: &mut FaultDurableFs,
    cas: &mut CasStore,
    pack: &mut Pack,
) -> (&'static str, Digest) {
    let bytes = format!("bd031|{seed:04}|staged-filing-evidence|second-chunk");
    let data = bytes.as_bytes();
    let layout = build_merkle_layout_with_chunk_size(data, CHUNK);
    let manifest = CasManifest {
        root: layout.root,
        total_bytes: layout.total_bytes,
        levels: layout.levels,
        raw_sha256: layout.raw_sha256,
        chunks: layout.chunks,
        provenance: None,
    };
    assert_eq!(manifest.chunks.len(), 2);
    let first = cas.chunk_path(manifest.chunks[0].digest);
    let missing = manifest.chunks[1].digest;
    let last = cas.chunk_path(missing);
    // Skip the durable reservation and first chunk. A failed reservation
    // would exercise neither chunk loss nor OB-SEAL recovery.
    fs.arm_fault_after(2, DiskFaultMode::LostUnflushedWrite);
    assert!(cas.stage_bytes_with_fs(fs, data, None).is_err());
    assert!(fs.fault_fired());
    fs.simulate_crash();
    assert_eq!(fs.durable_files()[&first], &data[..CHUNK]);
    assert!(!fs.durable_files().contains_key(&last));
    let id = cas
        .obligations()
        .values()
        .find(|r| r.root == manifest.root)
        .unwrap()
        .obligation_id
        .clone();
    assert_eq!(cas.obligations()[&id].status, ObSealStatus::Live);
    assert_eq!(cas.ob_seal_conservation().live, 1);
    assert!(matches!(cas.commit_root_with_fs(fs, &manifest, &id),
        Err(CasError::MissingChunk { root, chunk }) if root == manifest.root && chunk == missing));
    assert!(!cas.has_root(manifest.root));
    assert!(
        !fs.durable_files()
            .contains_key(&cas.root_path(manifest.root))
    );
    assert!(cas.get_verified_with_fs(fs, manifest.root).is_err());
    pack.add("staged_payload", data);
    pack.add("staged_manifest", &manifest.encode_frame().unwrap());
    let action = match seed % 16 {
        5 => {
            cas.abort_seal_with_fs(fs, &id).unwrap();
            fs.simulate_crash();
            assert_eq!(cas.obligations()[&id].status, ObSealStatus::Aborted);
            assert!(
                !fs.durable_files()
                    .contains_key(&cas.root_path(manifest.root))
            );
            assert!(cas.get_verified_with_fs(fs, manifest.root).is_err());
            "seal_aborted"
        }
        13 => {
            // Repair just the lost chunk under the original reservation. Creating
            // another seal with stage_bytes would leave the original live.
            let published = publish_durable_with_fs(
                fs,
                last.parent().unwrap(),
                last.file_name().unwrap().to_str().unwrap(),
                &data[CHUNK..],
                IntegrityCheck::Blake3(missing),
                DurabilityClass::Durable,
                true,
            )
            .unwrap();
            assert!(!published.preserved_existing);
            fs.simulate_crash();
            assert_eq!(fs.durable_files()[&last], &data[CHUNK..]);
            cas.commit_root_with_fs(fs, &manifest, &id).unwrap();
            fs.simulate_crash();
            assert_eq!(cas.obligations()[&id].status, ObSealStatus::Committed);
            assert_eq!(cas.get_verified_with_fs(fs, manifest.root).unwrap().1, data);
            "seal_restaged"
        }
        _ => unreachable!("schedule only injects chunk loss every eighth case"),
    };
    assert!(matches!(
        cas.abort_seal_with_fs(fs, &id),
        Err(CasError::ObligationAlreadyResolved { .. })
    ));
    assert!(matches!(
        cas.commit_root_with_fs(fs, &manifest, &id),
        Err(CasError::ObligationAlreadyResolved { .. })
    ));
    let record = cas.obligations()[&id].encode_frame().unwrap();
    assert!(fs.durable_files().values().any(|v| v == &record));
    pack.add("resolved_seal", &record);
    (action, manifest.root)
}

fn staged_crash(
    rig: &Rig<'_>,
    fs: &mut FaultDurableFs,
    ledger: &mut LedgerStore,
    id: &str,
    pack: &mut Pack,
) {
    let before = ledger.all_heads();
    let entries = [FIL, AUD].map(|ctx| {
        (
            ctx,
            format!("{id}-{}", ctx.as_str()),
            WRITER.to_owned(),
            vec![delta("staged", id.as_bytes(), None)],
            vec![witness(ctx, ledger.head(ctx))],
        )
    });
    ledger
        .stage_cross_context(id, entries.into(), rig.revision, rig.lock, at_cut())
        .unwrap();
    fs.arm_fault_after(1, DiskFaultMode::FileFlushError);
    let err = ledger
        .commit_staged_transaction_with_fs(fs, id)
        .unwrap_err();
    persistence_refusals(err, id);
    assert!(fs.fault_fired());
    fs.simulate_crash();
    assert_eq!(ledger.all_heads(), before);
    for ctx in [FIL, AUD] {
        assert_eq!(ledger.is_degraded(ctx).unwrap().code.code(), 542);
    }
    let mut snapshots = fs.durable_files().iter().filter(|(p, _)| {
        p.file_name()
            .unwrap()
            .to_string_lossy()
            .starts_with("segment-")
    });
    let (_, staged) = snapshots.next().expect("first member durable");
    assert!(snapshots.next().is_none());
    assert!(
        !fs.durable_files()
            .keys()
            .any(|p| p.extension().is_some_and(|x| x == "commit"))
    );
    let records = read_segment_batches_readonly(staged).unwrap();
    let member = records.last().unwrap();
    assert_eq!(member.combiner_tx_id.as_deref(), Some(id));
    assert_eq!(member.seq, ledger.head(member.context).seq + 1);
    pack.add("staged_member", staged);
    let mut damaged = staged.clone();
    damaged.extend_from_slice(&[1, 0]);
    assert!(matches!(
        verify_segment_bytes(member.context, &damaged, member.seq - 1, true),
        F2Disposition::StoppedPossiblyCommitted { .. }
    ));
    pack.add("ambiguous_tail", &damaged);
    // Independently retain the rename boundary covered by the original rehearsal.
    let dir = rig.work.join("rename");
    fs.arm_fault(DiskFaultMode::RenameError);
    assert!(
        publish_durable_with_fs(
            fs,
            &dir,
            "next.seg",
            id.as_bytes(),
            IntegrityCheck::Blake3(hash(id.as_bytes())),
            DurabilityClass::Durable,
            false
        )
        .is_err()
    );
    assert!(fs.fault_fired());
    fs.simulate_crash();
    assert!(!fs.durable_files().contains_key(&dir.join("next.seg")));
}

impl Rig<'_> {
    pub fn dispatch(&self, seed: u64, recipe: FaultRecipe) -> Outcome {
        let mode = self.candidate.manifest.flush_mode;
        let mut fs = FaultDurableFs::new(mode);
        // Only lock files and empty directories exist in this private root on the
        // host. Each invocation creates an entirely new modeled namespace.
        let mut ledger = LedgerStore::open(self.work.join("ledger"), "bd031-model").unwrap();
        let mut cas = CasStore::open_with_chunk_size(self.work.join("objects"), CHUNK).unwrap();
        let gate = ledger.head(ContextId::CellGate);
        assert_eq!(gate, ContextHead::GENESIS);
        assert_eq!(ledger.head(FIL), ContextHead::GENESIS);
        assert_eq!(cas.ob_seal_conservation().reserved, 0);
        let mut pack = Pack::default();
        let mut status = BatchStatusLedger::new();
        let batch = format!("fil-{seed:04}");
        let raw = format!(
            "{seed:04}|{}|{}",
            1000 + seed,
            if seed.is_multiple_of(2) {
                "post_timely"
            } else {
                "abort"
            }
        );
        let (manifest, seal_id) = cas
            .put_bytes_with_fs(&mut fs, raw.as_bytes(), None)
            .unwrap();
        assert_eq!(manifest.chunks.len(), 1);
        assert_eq!(cas.obligations()[&seal_id].status, ObSealStatus::Committed);
        fs.simulate_crash();
        assert_eq!(
            cas.get_verified_with_fs(&fs, manifest.root).unwrap().1,
            raw.as_bytes()
        );
        let entry = delta(
            &format!("ff-{seed:04}"),
            hash(raw.as_bytes()).as_bytes(),
            Some(manifest.root),
        );
        let baseline = |ledger: &mut LedgerStore, fs: &mut FaultDurableFs| {
            ledger.append_batch_with_fs(
                fs,
                FIL,
                &batch,
                WRITER,
                self.revision,
                self.lock,
                DurabilityClass::Durable,
                vec![entry.clone()],
                vec![witness(FIL, ContextHead::GENESIS)],
                Some(at_cut()),
                None,
            )
        };
        submit(&mut status, &batch);
        let receipt = baseline(&mut ledger, &mut fs).unwrap();
        assert_eq!(
            receipt.backend_manifest_digest,
            ledger.backend_manifest_digest()
        );
        status
            .mark_committed(FIL.as_str(), &batch, WRITER, receipt.seq, receipt.digest)
            .unwrap();
        let path = ledger.active_segment_path(FIL);
        assert_eq!(path.file_name().unwrap(), receipt.segment_file.as_str());
        let before = fs.durable_files()[&path].clone();
        let anchor = publish_anchor(
            &ledger,
            format!("anc_{seed:04}"),
            1,
            1,
            1,
            hash(b"bd031.fixed-utc"),
            self.lock,
            self.revision,
            at_cut(),
        )
        .unwrap();
        ledger.verify_published_cut(&anchor).unwrap();
        let cut = Cut {
            seed,
            receipt: &receipt,
            anchor: &anchor,
            table: self.posting,
        };
        let state = cut.read(&fs, &cas, &before, false);
        assert_eq!(state.amount, 1_000 + i128::from(seed));
        assert_eq!(state.aborted, seed % 2 == 1);
        pack.add("filing", raw.as_bytes());
        pack.add("anchor", &anchor.canonical_bytes());
        pack.add("segment_before", &before);
        pack.add("manifest", &manifest.encode_frame().unwrap());
        pack.add("writer", &ledger.backend_manifest().canonical_bytes());
        pack.add(
            "receipt",
            format!(
                "{}|{}|{}|{}|{}|{}|{}",
                receipt.context.as_str(),
                receipt.batch_id,
                receipt.seq,
                receipt.digest,
                receipt.mmr_bag_digest,
                receipt.backend_manifest_digest,
                receipt.segment_file
            )
            .as_bytes(),
        );
        let lab = protocol(seed, self, recipe, state.payload, state.head());
        pack.add("lab_trace", &lab.trace.to_canonical_bytes());
        let mut affected = format!("next-{seed:04}");
        let mut seal = None;
        let (action, refusal) = match seed % 8 {
            index @ 0..=4 => {
                let (fault, skip, name) = [
                    (DiskFaultMode::LostUnflushedWrite, 0, "lost_write_rollback"),
                    (
                        DiskFaultMode::ReorderedUnflushedWrite,
                        0,
                        "reordered_rollback",
                    ),
                    (DiskFaultMode::TornStageWrite, 0, "torn_quarantined"),
                    // The writer flushes the root and its parent before the segment.
                    (DiskFaultMode::DirFlushError, 2, "rename_rolled_back"),
                    (DiskFaultMode::FileFlushError, 0, "flush_degraded"),
                ][index as usize];
                let append = |ledger: &mut LedgerStore, fs: &mut FaultDurableFs| {
                    let w = witness(FIL, ledger.head(FIL));
                    ledger.append_batch_with_fs(
                        fs,
                        FIL,
                        &affected,
                        WRITER,
                        self.revision,
                        self.lock,
                        DurabilityClass::Durable,
                        vec![delta("unacked", affected.as_bytes(), None)],
                        vec![w],
                        Some(at_cut()),
                        None,
                    )
                };
                submit(&mut status, &affected);
                let renames = fs.counters().2;
                fs.arm_fault_after(skip, fault);
                persistence_refusals(append(&mut ledger, &mut fs).unwrap_err(), &affected);
                assert!(fs.fault_fired());
                assert_eq!(fs.counters().2 - renames, u64::from(index == 3));
                if index == 3 {
                    let volatile = &fs.files()[&path];
                    let candidate = read_segment_batches_readonly(volatile).unwrap();
                    assert_eq!(candidate.len(), 2);
                    assert_eq!(candidate[1].batch_id, affected);
                    assert_eq!(candidate[1].prev_hash, state.ledger);
                    pack.add("before_dir_sync", volatile);
                }
                assert!(
                    matches!(append(&mut ledger, &mut fs), Err(LedgerError::WriterDegraded(r))
                    if r.code.code() == 542 && r.code.exit_code() == 4)
                );
                fs.simulate_crash();
                settle_absent(&mut status, &affected, &fs.durable_files()[&path]);
                if index == 2 {
                    // The storage model discards a failed stage. Exercise the separately
                    // pinned F2(a) suffix beyond this exact acknowledged prefix.
                    let mut tail = before.clone();
                    tail.extend_from_slice(&[9, 0]);
                    assert!(
                        matches!(verify_segment_bytes(FIL, &tail, receipt.seq, false),
                        F2Disposition::QuarantinedTornTail { verified_prefix_seq: 1, source_digest, .. }
                        if source_digest == hash(&tail))
                    );
                    pack.add("uncommitted_tail", &tail);
                }
                (name, Some(if index == 3 { 505 } else { 542 }))
            }
            5 => {
                let (name, root) = lost_chunk(seed, &mut fs, &mut cas, &mut pack);
                affected = digest(root);
                seal = Some(root);
                (name, None)
            }
            6 => {
                affected = batch.clone();
                fs.simulate_crash();
                let row = read_segment_batches_readonly(&fs.durable_files()[&path]).unwrap();
                assert_eq!(row.len(), 1);
                let committed = BatchStatus::Committed {
                    seq: row[0].seq,
                    digest: row[0].digest(),
                };
                assert_eq!(status.submit(FIL.as_str(), &batch, WRITER), Ok(committed));
                let err = baseline(&mut ledger, &mut fs).unwrap_err();
                assert_eq!(err.exit_code(), 6);
                assert!(matches!(
                    err,
                    LedgerError::StaleWitness {
                        expected_seq: 0,
                        observed_seq: 1,
                        ..
                    }
                ));
                let dup = publish_durable_with_fs(
                    &mut fs,
                    path.parent().unwrap(),
                    &receipt.segment_file,
                    &before,
                    IntegrityCheck::Blake3(state.segment),
                    DurabilityClass::Durable,
                    true,
                )
                .unwrap();
                assert!(dup.preserved_existing);
                assert_eq!(ledger.batches_for(FIL).len(), 1);
                ("original_disposition", None)
            }
            _ => {
                affected = format!("tx-{seed:04}");
                submit(&mut status, &affected);
                staged_crash(self, &mut fs, &mut ledger, &affected, &mut pack);
                settle_absent(&mut status, &affected, &fs.durable_files()[&path]);
                ("staged_stop", Some(505))
            }
        };
        fs.simulate_crash();
        let after = &fs.durable_files()[&path];
        let recovered = cut.read(&fs, &cas, after, true);
        assert_eq!(state, recovered, "seed {seed} on {mode:?}");
        assert_eq!(after, &before);
        ledger.verify_published_cut(&anchor).unwrap();
        assert_eq!(ledger.head(ContextId::CellGate), gate);
        assert_eq!(ledger.head(AUD), ContextHead::GENESIS);
        let totals = cas.ob_seal_conservation();
        assert!(totals.holds());
        assert_eq!(totals.live, 0);
        assert_eq!(totals.reserved, 1 + usize::from(seal.is_some()));
        assert_eq!(totals.aborted, usize::from(action == "seal_aborted"));
        pack.add("segment_after", after);
        pack.add(
            "filing_seal",
            &cas.obligations()[&seal_id].encode_frame().unwrap(),
        );
        pack.add("action", action.as_bytes());
        let mut replay = Hasher::new();
        replay.update(b"bd031.replay.v1\0");
        replay.update(self.candidate.manifest.digest().as_bytes());
        replay.update(recovered.head().as_bytes());
        replay.update(lab.trace_digest.as_bytes());
        replay.update(action.as_bytes());
        replay.update(affected.as_bytes());
        Outcome {
            extra_effects: ledger
                .batches_for(FIL)
                .len()
                .checked_sub(1)
                .expect("missing filing"),
            live: totals.live,
            state,
            recovered,
            lab,
            batch,
            affected,
            action,
            refusal,
            seal,
            writer: receipt.backend_manifest_digest,
            replay: replay.finalize(),
            bundle: pack.0,
        }
    }
}

pub(super) fn flush_fixture(work: &Path, revision: &str, lock: Digest) -> Digest {
    let mut writer = LedgerStore::open(work.join("flush-fixture"), "bd031-model").unwrap();
    let mut fs = FaultDurableFs::new(FlushMode::PosixFsyncDir);
    fs.arm_fault(DiskFaultMode::FileFlushError);
    let id = "fixture-flush-error";
    let mut status = BatchStatusLedger::new();
    submit(&mut status, id);
    let err = writer
        .append_batch_with_fs(
            &mut fs,
            FIL,
            id,
            WRITER,
            revision,
            lock,
            DurabilityClass::Durable,
            vec![delta(id, b"flush", None)],
            vec![witness(FIL, ContextHead::GENESIS)],
            Some(at_cut()),
            None,
        )
        .unwrap_err();
    persistence_refusals(err, id);
    assert!(fs.fault_fired());
    fs.simulate_crash();
    assert!(
        !fs.durable_files()
            .contains_key(&writer.active_segment_path(FIL))
    );
    status
        .mark_definite_absent(FIL.as_str(), id, WRITER)
        .unwrap();
    assert_eq!(
        status.lookup(FIL.as_str(), id, WRITER),
        Ok(BatchStatus::DefiniteAbsent)
    );
    assert_eq!(writer.head(FIL), ContextHead::GENESIS);
    assert_eq!(writer.is_degraded(FIL).unwrap().code.code(), 542);
    writer.backend_manifest_digest()
}
