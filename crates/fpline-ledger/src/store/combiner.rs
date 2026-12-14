//! Immutable members and a single, root-last commit record for cross-context changes.
//!
//! A member snapshot is never a commit by itself. Readers install all members only
//! after the commit record is durable; recovery verifies the complete journal before
//! publishing a store. Ordinary v1/v2 segments keep their existing encoding.

use super::*;
use fpline_formats::frame::{self, VersionPolicy};

const COMMIT_KIND: u16 = 0x4C43;
const COMMIT_VERSION: VersionPolicy = VersionPolicy::initial();
const MAX_COMMIT_BYTES: usize = 64 * 1024;
const MAX_TRANSACTION_ID_BYTES: usize = 4096;
const MAX_CONTEXTS: usize = ContextId::ALL_KNOWN.len();
const CHECKPOINT_FILE: &str = "combiner.heads";
const CHECKPOINT_KIND: u16 = 0x4C48;
const MAX_CHECKPOINT_BYTES: usize = MAX_CONTEXTS * 32;

// An intact older generation cannot reveal that the last transaction or
// the whole journal vanished. Keep the last decision for each participating
// context in the ledger root. The member chains bind all earlier decisions.
// This is a lower bound, never a second way to commit a transaction.
#[derive(Clone, Default)]
pub(super) struct CommitCheckpoint {
    confirmed: bool,
    latest: BTreeMap<ContextId, (u64, Digest)>,
    persisted: Option<Digest>,
}

impl CommitCheckpoint {
    fn observe(&mut self, record: &CommitRecord, digest: Digest) {
        for member in &record.members {
            let slot = self.latest.entry(member.context).or_insert((member.seq, digest));
            if member.seq > slot.0 {
                *slot = (member.seq, digest);
            }
        }
    }

    fn encode(&self) -> Result<Vec<u8>, LedgerError> {
        let decisions: BTreeSet<_> = self.latest.values().map(|&(_, digest)| digest).collect();
        let mut body = Vec::with_capacity(decisions.len() * 32);
        for digest in decisions {
            body.extend_from_slice(digest.as_bytes());
        }
        frame::encode(CHECKPOINT_KIND, 1, &body, MAX_CHECKPOINT_BYTES).map_err(LedgerError::Codec)
    }

    fn read(root: &Path) -> Result<Option<Vec<u8>>, LedgerError> {
        OsDurableFs::new().read_bytes_bounded_opt(
            &root.join(CHECKPOINT_FILE),
            frame::HEADER_LEN + MAX_CHECKPOINT_BYTES + frame::CHECKSUM_LEN,
        ).map_err(|e| integrity(format!("read combiner checkpoint: {e}")))
    }

    fn recover(&mut self, root: &Path, decisions: &BTreeSet<Digest>) -> Result<(), LedgerError> {
        // Old stores and a crash after publishing the first marker can
        // legitimately have no checkpoint. A retry will establish it.
        let Some(bytes) = Self::read(root)? else { return Ok(()) };
        let frame = frame::decode(&bytes, CHECKPOINT_KIND, VersionPolicy::initial(), MAX_CHECKPOINT_BYTES)
            .map_err(|e| integrity(format!("invalid combiner checkpoint: {e}")))?;
        let mut input = frame.body;
        if input.is_empty() || !input.len().is_multiple_of(32) {
            return Err(integrity("invalid combiner checkpoint length"));
        }
        let mut previous = None;
        while !input.is_empty() {
            let digest = Digest::from_bytes(take_array(&mut input)?);
            if previous.is_some_and(|last| last >= digest) || !decisions.contains(&digest) {
                return Err(integrity("combiner checkpoint names a missing or changed decision"));
            }
            previous = Some(digest);
        }
        self.persisted = Some(hash::hash(&bytes));
        Ok(())
    }

    fn check_unchanged(&self, root: &Path) -> Result<(), LedgerError> {
        if Self::read(root)?.as_deref().map(hash::hash) != self.persisted {
            return Err(integrity("combiner checkpoint changed since open"));
        }
        Ok(())
    }

    fn persist(&mut self, fs: &mut impl DurableFs, root: &Path, bytes: &[u8]) -> Result<(), PersistFault> {
        let digest = hash::hash(bytes);
        publish_durable_with_fs(
            fs, root, CHECKPOINT_FILE, bytes, IntegrityCheck::Blake3(digest),
            DurabilityClass::Durable, self.persisted.is_none(),
        )?;
        self.persisted = Some(digest);
        self.confirmed = true;
        Ok(())
    }
}

#[derive(Clone, Debug)]
struct CommitMember {
    context: ContextId,
    seq: u64,
    head_digest: Digest,
    snapshot_digest: Digest,
}

#[derive(Clone, Debug)]
struct CommitRecord {
    transaction_id: String,
    request_digest: Digest,
    backend_manifest_digest: Digest,
    members: Vec<CommitMember>,
}

pub(super) struct CommittedTransaction {
    record: CommitRecord,
    receipts: Vec<CommitReceipt>,
}

pub(super) fn snapshot_name(digest: Digest) -> String {
    format!("segment-{}.seg", digest.to_hex())
}

fn commit_name(transaction_id: &str) -> String {
    let mut h = hash::Hasher::new();
    h.update(b"fpline.ledger.combiner.id.v1\0");
    h.update(transaction_id.as_bytes());
    format!("tx-{}.commit", h.finalize().to_hex())
}

fn integrity(detail: impl Into<String>) -> LedgerError {
    LedgerError::CombinerIntegrity { detail: detail.into() }
}

/// Identity of submitted inputs, excluding the heads/sequence numbers assigned by
/// the writer. Exact retries therefore work after later commits or a restart, while
/// changed witnesses, producers, payloads, or time evidence conflict under one id.
fn request_digest(batches: &[LedgerBatch]) -> Digest {
    let mut h = hash::Hasher::new();
    h.update(b"fpline.ledger.combiner.request.v1\0");
    h.update(&(batches.len() as u64).to_le_bytes());
    for batch in batches {
        let mut submitted = batch.clone();
        submitted.seq = 0;
        submitted.prev_hash = ContextHead::GENESIS.digest;
        let bytes = submitted.canonical_bytes();
        h.update(&(bytes.len() as u64).to_le_bytes());
        h.update(&bytes);
    }
    h.finalize()
}

impl CommitRecord {
    fn encode(&self) -> Result<Vec<u8>, LedgerError> {
        let mut body = Vec::new();
        body.extend_from_slice(&(self.transaction_id.len() as u32).to_le_bytes());
        body.extend_from_slice(self.transaction_id.as_bytes());
        body.extend_from_slice(self.request_digest.as_bytes());
        body.extend_from_slice(self.backend_manifest_digest.as_bytes());
        body.push(self.members.len() as u8);
        for member in &self.members {
            body.push(member.context.code());
            body.extend_from_slice(&member.seq.to_le_bytes());
            body.extend_from_slice(member.head_digest.as_bytes());
            body.extend_from_slice(member.snapshot_digest.as_bytes());
        }
        frame::encode(COMMIT_KIND, COMMIT_VERSION.current(), &body, MAX_COMMIT_BYTES)
            .map_err(LedgerError::Codec)
    }

    fn decode(bytes: &[u8]) -> Result<Self, LedgerError> {
        let frame = frame::decode(bytes, COMMIT_KIND, COMMIT_VERSION, MAX_COMMIT_BYTES)
            .map_err(|e| integrity(format!("invalid combiner commit frame: {e}")))?;
        let mut input = frame.body;
        let id_len = u32::from_le_bytes(take_array(&mut input)?) as usize;
        if id_len == 0 || id_len > MAX_TRANSACTION_ID_BYTES || id_len > input.len() {
            return Err(integrity("invalid combiner transaction id length"));
        }
        let transaction_id = std::str::from_utf8(&input[..id_len])
            .map_err(|_| integrity("non-UTF-8 combiner transaction id"))?
            .to_owned();
        input = &input[id_len..];
        let request_digest = Digest::from_bytes(take_array(&mut input)?);
        let backend_manifest_digest = Digest::from_bytes(take_array(&mut input)?);
        let count = take_array::<1>(&mut input)?[0] as usize;
        if count == 0 || count > MAX_CONTEXTS {
            return Err(integrity("invalid combiner member count"));
        }
        let mut members: Vec<CommitMember> = Vec::with_capacity(count);
        for _ in 0..count {
            let context = ContextId::from_code(take_array::<1>(&mut input)?[0])
                .ok_or_else(|| integrity("invalid combiner context"))?;
            let seq = u64::from_le_bytes(take_array(&mut input)?);
            let head_digest = Digest::from_bytes(take_array(&mut input)?);
            let snapshot_digest = Digest::from_bytes(take_array(&mut input)?);
            if seq == 0 || members.last().is_some_and(|last| last.context >= context) {
                return Err(integrity("noncanonical combiner member sequence or order"));
            }
            members.push(CommitMember { context, seq, head_digest, snapshot_digest });
        }
        if !input.is_empty() {
            return Err(integrity("trailing bytes in combiner commit record"));
        }
        Ok(Self { transaction_id, request_digest, backend_manifest_digest, members })
    }
}

fn take_array<const N: usize>(input: &mut &[u8]) -> Result<[u8; N], LedgerError> {
    if input.len() < N {
        return Err(integrity("truncated combiner commit record"));
    }
    let mut value = [0; N];
    value.copy_from_slice(&input[..N]);
    *input = &input[N..];
    Ok(value)
}

fn receipt(record: &CommitRecord, member: &CommitMember, batches: &[LedgerBatch]) -> CommitReceipt {
    let batch = batches.last().expect("verified non-empty combiner member");
    let mut mmr = MmrAccumulator::new();
    for item in batches {
        mmr.push(item.digest());
    }
    CommitReceipt {
        batch_id: batch.batch_id.clone(),
        context: member.context,
        seq: member.seq,
        digest: member.head_digest,
        mmr_bag_digest: mmr.bag_peaks(),
        backend_manifest_digest: record.backend_manifest_digest,
        segment_file: snapshot_name(member.snapshot_digest),
    }
}

impl LedgerStore {
    pub(super) fn combiner_dir(&self) -> PathBuf {
        self.root_dir.join("combiner")
    }

    /// Stage a cross-context transaction without publishing any of its deltas.
    /// A repeated id must carry exactly the same submitted inputs, including witnesses.
    pub fn stage_cross_context(
        &mut self,
        tx_id: impl Into<String>,
        entries: Vec<CrossContextEntry>,
        code_rev: impl Into<String>,
        stack_lock_digest: Digest,
        record_time: TimeEvidence,
    ) -> Result<(), LedgerError> {
        let tx_id = tx_id.into();
        let code_rev = code_rev.into();
        if tx_id.is_empty() || tx_id.len() > MAX_TRANSACTION_ID_BYTES
            || entries.is_empty() || entries.len() > MAX_CONTEXTS
        {
            return Err(LedgerError::InvalidRepairPlan {
                detail: format!("combiner requires a bounded transaction id and 1..={MAX_CONTEXTS} distinct contexts"),
            });
        }
        let mut staged = Vec::with_capacity(entries.len());
        let mut seen = BTreeSet::new();
        for (context, batch_id, producer, mut deltas, mut witnesses) in entries {
            if !seen.insert(context) {
                return Err(LedgerError::InvalidRepairPlan {
                    detail: format!("duplicate context {context} in transaction `{tx_id}`"),
                });
            }
            deltas.sort();
            witnesses.sort();
            let head = self.head(context);
            staged.push(LedgerBatch {
                batch_id,
                context,
                cell: 0,
                epoch: 0,
                seq: head.seq.checked_add(1).ok_or_else(|| integrity("ledger sequence exhausted"))?,
                prev_hash: head.digest,
                durability: DurabilityClass::Durable,
                deltas,
                witnesses,
                producer,
                code_rev: code_rev.clone(),
                stack_lock_digest,
                record_time,
                combiner_tx_id: Some(tx_id.clone()),
            });
        }
        staged.sort_by_key(|batch| batch.context);
        let submitted_digest = request_digest(&staged);
        let existing_digest = self.committed_combiner.get(&tx_id)
            .map(|committed| committed.record.request_digest)
            .or_else(|| self.staged_combiner.get(&tx_id).map(|pending| request_digest(pending)));
        if let Some(existing) = existing_digest {
            return if existing == submitted_digest {
                Ok(())
            } else {
                Err(LedgerError::CombinerConflict { transaction_id: tx_id })
            };
        }
        self.validate_combiner(&staged)?;
        self.staged_combiner.insert(tx_id, staged);
        Ok(())
    }

    /// Commit all members through one final durable commit record. The original
    /// transaction id also reconciles an interrupted commit after a reopen.
    pub fn commit_staged_transaction(&mut self, tx_id: &str) -> Result<Vec<CommitReceipt>, LedgerError> {
        self.commit_staged_transaction_with_fs(&mut OsDurableFs::new(), tx_id)
    }

    /// The production protocol with an explicit filesystem seam for persistence faults.
    pub fn commit_staged_transaction_with_fs<F: DurableFs>(
        &mut self,
        fs: &mut F,
        tx_id: &str,
    ) -> Result<Vec<CommitReceipt>, LedgerError> {
        if let Some(committed) = self.committed_combiner.get(tx_id) {
            let contexts = committed.record.members.iter().map(|member| member.context).collect();
            let receipts = committed.receipts.clone();
            self.verify_pinned_root_dir()?;
            self.check_active_sources(fs, contexts, !self.combiner_checkpoint.confirmed)?;
            if !self.combiner_checkpoint.confirmed {
                // A marker may have landed before a directory flush or the
                // checkpoint completed. Re-establish both names before
                // returning the original receipts after a restart.
                let journal = self.combiner_dir();
                let publication_dir = PublicationDir::pin(&journal)?;
                let mut checkpoint = self.combiner_checkpoint.clone();
                let bytes = checkpoint.encode()?;
                let mode = fs.flush_mode();
                let result = fs.flush_dir(&journal, mode).and_then(|()| {
                    publication_dir.confirm(self)?;
                    if checkpoint.persisted == Some(hash::hash(&bytes)) {
                        fs.flush_dir(&self.root_dir, mode)?;
                        checkpoint.confirmed = true;
                    } else {
                        checkpoint.persist(fs, &self.root_dir, &bytes)?;
                    }
                    publication_dir.confirm(self)
                });
                if let Err(cause) = result {
                    return Err(self.combiner_fault(tx_id, receipts.iter().map(|r| r.context), cause));
                }
                self.combiner_checkpoint = checkpoint;
            }
            return Ok(receipts);
        }
        let staged = self.staged_combiner.get(tx_id).cloned().ok_or_else(|| {
            LedgerError::InvalidRepairPlan {
                detail: format!("unknown staged combiner transaction `{tx_id}`"),
            }
        })?;
        // All witnesses see the original committed cut, not earlier members' updates.
        self.validate_combiner(&staged)?;

        let mut snapshots = Vec::with_capacity(staged.len());
        let mut members = Vec::with_capacity(staged.len());
        for batch in &staged {
            let mut batches = self.batches_for(batch.context).to_vec();
            batches.push(batch.clone());
            let (bytes, _) = encode_segment(batch.context, &batches, SEG_VERSION_POLICY.current())
                .map_err(LedgerError::Codec)?;
            members.push(CommitMember {
                context: batch.context,
                seq: batch.seq,
                head_digest: batch.digest(),
                snapshot_digest: hash::hash(&bytes),
            });
            snapshots.push((batches, bytes));
        }
        let record = CommitRecord {
            transaction_id: tx_id.to_owned(),
            request_digest: request_digest(&staged),
            backend_manifest_digest: self.backend_manifest_digest(),
            members,
        };
        let commit_bytes = record.encode()?;
        let commit_digest = hash::hash(&commit_bytes);
        let mut checkpoint = self.combiner_checkpoint.clone();
        checkpoint.observe(&record, commit_digest);
        let checkpoint_bytes = checkpoint.encode()?;
        let journal = self.combiner_dir();
        // A staged transaction can outlive the directory it was staged in.
        // Never publish into a different ledger or recreate a lost journal.
        self.verify_pinned_root_dir()?;
        self.check_append_sources(fs, &staged)?;
        if self.committed_combiner.is_empty() {
            ensure_ledger_child(&journal)?;
        } else {
            Self::check_real_context_dir(&journal, false)?;
        }
        let publication_dir = PublicationDir::pin(&journal)?;
        self.verify_pinned_root_dir()?;
        let publication = (|| -> Result<(), PersistFault> {
            // The journal directory's own name must survive before it can hold
            // any referenced durable member or the final commit record.
            self.flush_writer_directories(fs)?;
            publication_dir.confirm(self)?;
            for (member, (_, bytes)) in record.members.iter().zip(&snapshots) {
                publish_durable_with_fs(
                    fs,
                    &journal,
                    &snapshot_name(member.snapshot_digest),
                    bytes,
                    IntegrityCheck::Blake3(member.snapshot_digest),
                    DurabilityClass::Durable,
                    true,
                )?;
                publication_dir.confirm(self)?;
            }
            // This is the sole cross-context publication point. No context's
            // active segment or in-memory head has changed before it.
            publish_durable_with_fs(
                fs,
                &journal,
                &commit_name(tx_id),
                &commit_bytes,
                IntegrityCheck::Blake3(commit_digest),
                DurabilityClass::Durable,
                true,
            )?;
            // Acknowledgement requires a surviving record outside the journal.
            publication_dir.confirm(self)?;
            checkpoint.persist(fs, &self.root_dir, &checkpoint_bytes)?;
            publication_dir.confirm(self)
        })();
        if let Err(cause) = publication {
            return Err(self.combiner_fault(tx_id, staged.iter().map(|b| b.context), cause));
        }
        self.combiner_checkpoint = checkpoint;

        let mut receipts = Vec::with_capacity(record.members.len());
        for (member, (batches, bytes)) in record.members.iter().zip(snapshots) {
            receipts.push(receipt(&record, member, &batches));
            self.owners.entry(member.context).or_insert_with(|| {
                batches.last().expect("non-empty member").producer.clone()
            });
            self.batches.insert(member.context, batches);
            self.snapshots.insert(member.context, SegmentPin {
                len: bytes.len(), digest: member.snapshot_digest, origin: SegmentOrigin::Snapshot,
            });
        }
        self.rebuild_subject_heads();
        self.staged_combiner.remove(tx_id);
        self.committed_combiner.insert(tx_id.to_owned(), CommittedTransaction {
            record,
            receipts: receipts.clone(),
        });
        Ok(receipts)
    }

    fn combiner_fault(
        &mut self, tx_id: &str, contexts: impl Iterator<Item = ContextId>, cause: PersistFault,
    ) -> LedgerError {
        // Even a directory-flush failure after publication remains unknown.
        // Stop every participant until the original id can be reconciled.
        let mut first = None;
        for context in contexts {
            first.get_or_insert(context);
            self.degraded.insert(context, RuntimeRefusal::writer_degraded(
                context.as_str(), self.head(context).seq,
                format!("combiner `{tx_id}` persistence failed: {cause}"),
            ));
        }
        let Some(context) = first else { return integrity("empty transaction during persistence") };
        LedgerError::PersistenceFault {
            context,
            degraded_refusal: Box::new(self.degraded[&context].clone()),
            indeterminate_refusal: Box::new(RuntimeRefusal::indeterminate(
                context.as_str(), tx_id, format!("combiner outcome unknown: {cause}"),
            )),
            cause,
        }
    }

    fn validate_combiner(&self, staged: &[LedgerBatch]) -> Result<(), LedgerError> {
        for batch in staged {
            if let Some(refusal) = self.degraded.get(&batch.context) {
                return Err(LedgerError::WriterDegraded(refusal.clone()));
            }
            if let Some(owner) = self.owners.get(&batch.context)
                && owner != &batch.producer && batch.context != ContextId::CellQuar
            {
                return Err(LedgerError::DuplicateWriter {
                    context: batch.context,
                    owner: owner.clone(),
                    attempted: batch.producer.clone(),
                    quarantined_seq: 0,
                });
            }
            self.validate_witnesses(&batch.witnesses)?;
            if batch.context == ContextId::CellMeas {
                self.validate_cell_meas_deltas(&batch.deltas)?;
            }
            let head = self.head(batch.context);
            if head.seq.checked_add(1) != Some(batch.seq) || head.digest != batch.prev_hash {
                return Err(LedgerError::StaleWitness {
                    context: batch.context,
                    subject: "<context-head>".to_owned(),
                    expected_seq: batch.seq.saturating_sub(1),
                    observed_seq: head.seq,
                });
            }
            for law in &self.laws {
                law.check(batch).map_err(LedgerError::Law)?;
            }
        }
        // A committed transaction cannot introduce a dangling dependency even if
        // both source and destination are members of this same transaction.
        for batch in staged {
            for reference in batch.deltas.iter().flat_map(|delta| &delta.refs) {
                let observed = staged.iter()
                    .find(|b| b.context == reference.context && b.seq == reference.seq)
                    .or_else(|| self.batches_for(reference.context).iter().find(|b| b.seq == reference.seq));
                if !observed.is_some_and(|b| b.digest() == reference.digest) {
                    return Err(LedgerError::InvalidRepairPlan {
                        detail: format!("transaction references unavailable {} seq {}", reference.context, reference.seq),
                    });
                }
            }
        }
        Ok(())
    }

    pub(super) fn include_transaction_members(
        &self,
        contexts: &mut BTreeSet<ContextId>,
        id: &str,
    ) -> Result<(), LedgerError> {
        let tx = self.committed_combiner.get(id)
            .ok_or_else(|| integrity(format!("no commit record for transaction `{id}`")))?;
        contexts.extend(tx.record.members.iter().map(|m| m.context));
        Ok(())
    }

    /// A later ordinary segment can carry the entire batch chain but cannot
    /// replace the commit decision. Recheck each relevant marker once, even
    /// when several of its members participate in this write.
    pub(super) fn check_commit_markers(
        &self, contexts: &BTreeSet<ContextId>, publishing_checkpoint: bool,
    ) -> Result<(), LedgerError> {
        // A replacement checkpoint also vouches for the latest decisions in
        // disjoint contexts. Check those markers before carrying them forward.
        let checkpoint = &self.combiner_checkpoint;
        let mut records = self.committed_combiner.values().map(|tx| &tx.record)
            .filter(|record| record.members.iter().any(|m| {
                contexts.contains(&m.context)
                    || publishing_checkpoint && checkpoint.latest.get(&m.context).is_some_and(|v| v.0 == m.seq)
            }))
            .peekable();
        if publishing_checkpoint || records.peek().is_some() {
            checkpoint.check_unchanged(&self.root_dir)?;
        }
        if records.peek().is_none() {
            return Ok(());
        }
        let journal = self.combiner_dir();
        Self::check_real_context_dir(&journal, false)?;
        let reader = OsDurableFs::new();
        for record in records {
            let path = journal.join(commit_name(&record.transaction_id));
            let expected = record.encode()?;
            if !reader.read_bytes_bounded(&path, expected.len()).is_ok_and(|bytes| bytes == expected) {
                return Err(integrity(format!("missing or changed commit record `{}`", path.display())));
            }
        }
        Ok(())
    }

    /// A new decision can precede its checkpoint. Check the inventory as well
    /// as every expected marker's name and bytes before retiring any history.
    pub(super) fn check_repair_decisions(&self) -> Result<(), LedgerError> {
        if self.commit_paths()?.len() != self.committed_combiner.len() {
            return Err(integrity("combiner decisions changed since open, reopen before repair"));
        }
        self.check_commit_markers(&BTreeSet::from(ContextId::ALL_KNOWN), true)
    }

    /// Staged `.seg` files and temporary files have no authority without a marker.
    fn commit_paths(&self) -> Result<Vec<PathBuf>, LedgerError> {
        let journal = self.combiner_dir();
        let mut paths = Vec::new();
        // Only a truly absent journal can mean "no transactions". Ignoring
        // a replaced or unreadable directory would expose pre-commit heads.
        let present = match fs::symlink_metadata(&journal) {
            Ok(meta) if meta.is_dir() => true,
            Ok(_) => return Err(integrity("combiner journal is not a real directory")),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => false,
            Err(e) => return Err(integrity(format!("inspect combiner journal: {e}"))),
        };
        if present {
            for entry in fs::read_dir(&journal).map_err(|e| integrity(e.to_string()))? {
                let entry = entry.map_err(|e| integrity(e.to_string()))?;
                let name = entry.file_name().to_string_lossy().into_owned();
                if !name.starts_with('.') && name.ends_with(".commit") {
                    paths.push(entry.path());
                }
            }
        }
        Ok(paths)
    }

    /// Verify all committed evidence before installing any recovered transaction.
    pub(super) fn load_committed_transactions(&mut self) -> Result<(), LedgerError> {
        let journal = self.combiner_dir();
        let mut paths = self.commit_paths()?;
        paths.sort();
        let reader = OsDurableFs::new();
        let mut records = Vec::with_capacity(paths.len());
        let mut checkpoint = CommitCheckpoint::default();
        let mut decisions = BTreeSet::new();
        for path in paths {
            let bytes = reader
                .read_bytes_bounded(&path, MAX_COMMIT_BYTES + frame::HEADER_LEN + frame::CHECKSUM_LEN)
                .map_err(|e| integrity(format!("read `{}`: {e}", path.display())))?;
            let record = CommitRecord::decode(&bytes)?;
            let expected_name = commit_name(&record.transaction_id);
            if path.file_name().and_then(|n| n.to_str()) != Some(expected_name.as_str()) {
                return Err(integrity("combiner filename does not bind its transaction id"));
            }
            let digest = hash::hash(&bytes);
            decisions.insert(digest);
            checkpoint.observe(&record, digest);
            records.push(record);
        }
        checkpoint.recover(&self.root_dir, &decisions)?;

        // A marker's filename hashes its id, not its place in a chain. Visit
        // each context's longest committed snapshot first. Its verified prefix
        // can reproduce a lost earlier member even without an ordinary rollover.
        // Only members named by a decision participate, never staged files.
        let mut selected = self.batches.clone();
        let mut selected_snapshots = BTreeMap::new();
        let mut members: Vec<_> = records.iter().flat_map(|r| &r.members).collect();
        members.sort_unstable_by_key(|m| std::cmp::Reverse(m.seq));
        for member in members {
            let current = selected.entry(member.context).or_default();
            let snapshot = Self::read_combiner_snapshot(
                &journal, member.context, member.seq, member.snapshot_digest, current,
            )?;
            let mut contents = SegmentContents::default();
            match verify_segment_against_history(member.context, &snapshot, member.seq, true, &[], Some(&mut contents)) {
                F2Disposition::Healthy { last_seq, head_digest, .. }
                    if last_seq == member.seq && head_digest == member.head_digest => {}
                _ => return Err(integrity(format!("invalid committed member {} seq {}", member.context, member.seq))),
            }
            if current.iter().zip(&contents.batches).any(|(a, b)| a.digest() != b.digest()) {
                return Err(integrity(format!("conflicting committed history for {}", member.context)));
            }
            if contents.batches.len() > current.len() {
                if self.degraded.contains_key(&member.context) {
                    return Err(integrity(format!("{} needs reviewed repair before transaction replay", member.context)));
                }
                *current = contents.batches;
                selected_snapshots.insert(member.context, SegmentPin {
                    len: snapshot.len(), digest: member.snapshot_digest, origin: SegmentOrigin::Snapshot,
                });
            }
        }

        // Reconcile each decision in its original member order. Its receipt
        // commits to the MMR at that sequence, excluding any later batches.
        let mut committed = BTreeMap::new();
        for record in records {
            let mut receipts = Vec::with_capacity(record.members.len());
            let mut submitted = Vec::with_capacity(record.members.len());
            for member in &record.members {
                let batches = selected.get(&member.context)
                    .and_then(|chain| chain.get(..usize::try_from(member.seq).ok()?))
                    .ok_or_else(|| integrity("missing committed prefix"))?;
                let last = batches.last().ok_or_else(|| integrity("empty committed member"))?;
                if last.combiner_tx_id.as_deref() != Some(record.transaction_id.as_str())
                    || last.digest() != member.head_digest
                {
                    return Err(integrity("member batch does not name its combiner transaction"));
                }
                submitted.push(last.clone());
                receipts.push(receipt(&record, member, batches));
            }
            if request_digest(&submitted) != record.request_digest {
                return Err(integrity("combiner submitted-input digest mismatch"));
            }
            let id = record.transaction_id.clone();
            if committed.insert(id, CommittedTransaction { record, receipts }).is_some() {
                return Err(integrity("duplicate combiner transaction id"));
            }
        }
        // Check the entire resulting history, including transaction batches now
        // carried by later ordinary generations. Missing ancestor markers must
        // not be mistaken for legacy evidence or an absent transaction.
        for batches in selected.values() {
            for batch in batches {
                if let Some(id) = &batch.combiner_tx_id {
                    let transaction = committed.get(id).ok_or_else(|| integrity(format!(
                        "{} seq {} names unjournaled transaction `{id}`; atomicity cannot be established",
                        batch.context, batch.seq,
                    )))?;
                    if !transaction.record.members.iter().any(|member| {
                        member.context == batch.context && member.seq == batch.seq
                            && member.head_digest == batch.digest()
                    }) {
                        return Err(integrity("transaction batch does not match its committed member"));
                    }
                    for reference in batch.deltas.iter().flat_map(|delta| &delta.refs) {
                        let observed = selected.get(&reference.context)
                            .and_then(|history| history.iter().find(|b| b.seq == reference.seq));
                        if !observed.is_some_and(|b| b.digest() == reference.digest) {
                            return Err(integrity("committed transaction has an unavailable dependency"));
                        }
                    }
                }
            }
        }
        for (&context, batches) in &selected {
            if let Some(first) = batches.first() {
                self.owners.entry(context).or_insert_with(|| first.producer.clone());
            }
        }
        self.batches = selected;
        self.snapshots = selected_snapshots;
        self.combiner_checkpoint = checkpoint;
        self.committed_combiner = committed;
        self.rebuild_subject_heads();
        Ok(())
    }

    /// Replay an existing directory without opening a lock file, creating
    /// directories or updating a checkpoint. Only committed members belong
    /// in a sealed recovery cut, even when an interrupted write left orphans.
    pub(crate) fn read_recovery_cut(
        root: &Path,
        expected: Option<&crate::anchor::Anchor>,
    ) -> Result<RecoveryCut, LedgerError> {
        let root = norm_ledger_dir(root)?;
        Self::check_real_context_dir(&root, false)?;
        let mut cut = RecoveryCut::default();
        let store = Self::load(root, BackendManifest::current("read-only"), None, Some(&mut cut))?;
        if let Some(refusal) = store.degraded.values().next().cloned() {
            return Err(LedgerError::WriterDegraded(refusal));
        }
        if let Some(anchor) = expected {
            // A retained prefix is valid for as-of reads. A full-host backup
            // must reproduce the exact published cut, including every head.
            let replayed = crate::anchor::publish_anchor(
                &store, &anchor.anchor_id, anchor.registry_epoch, anchor.schema_epoch,
                anchor.policy_epoch, anchor.tz_snapshot, anchor.stack_lock_digest,
                &anchor.code_rev, anchor.record_time,
            ).map_err(|e| integrity(format!("cannot replay recovery anchor: {e}")))?;
            if &replayed != anchor {
                return Err(integrity(format!(
                    "ledger does not match sealed recovery anchor {}", anchor.anchor_id
                )));
            }
        }
        cut.batches = store.batches;
        cut.checkpoint = store.combiner_checkpoint.persisted;
        for (id, tx) in store.committed_combiner {
            cut.decisions.insert(commit_name(&id), hash::hash(&tx.record.encode()?));
            for member in tx.record.members {
                cut.snapshots.insert((member.context, member.seq), member.snapshot_digest);
            }
        }
        Ok(cut)
    }

    /// Restart and primary backup must agree on the exact committed bytes
    /// even after repair moves the active history into a new generation.
    pub(crate) fn read_combiner_snapshot(
        journal: &Path, context: ContextId, seq: u64, digest: Digest, history: &[LedgerBatch],
    ) -> Result<Vec<u8>, LedgerError> {
        let path = journal.join(snapshot_name(digest));
        if let Ok(bytes) = OsDurableFs::new().read_bytes(&path)
            && hash::hash(&bytes) == digest
        {
            return Ok(bytes);
        }
        // A verified ordinary generation or later committed member can
        // supply the exact old bytes. Never rewrite the damaged source.
        if let Ok(count) = usize::try_from(seq)
            && let Some(prefix) = history.get(..count)
        {
            let (bytes, _) = encode_segment(context, prefix, SEG_VERSION_POLICY.current())
                .map_err(LedgerError::Codec)?;
            if hash::hash(&bytes) == digest {
                return Ok(bytes);
            }
        }
        Err(integrity(format!("missing or corrupt committed member `{}`", path.display())))
    }

    pub(super) fn check_combiner_repair_prefix(
        &self,
        context: ContextId,
        prefix: &[LedgerBatch],
    ) -> Result<(), LedgerError> {
        for transaction in self.committed_combiner.values() {
            for member in transaction.record.members.iter().filter(|m| m.context == context) {
                let retained = prefix.iter().find(|b| b.seq == member.seq);
                if !retained.is_some_and(|batch| batch.digest() == member.head_digest) {
                    return Err(LedgerError::InvalidRepairPlan {
                        detail: format!(
                            "repair would split committed transaction `{}` at {context} seq {}",
                            transaction.record.transaction_id, member.seq,
                        ),
                    });
                }
            }
        }
        Ok(())
    }
}
