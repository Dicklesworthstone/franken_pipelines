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
const MAX_CONTEXTS: usize = 12;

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

/// Enumerate only committed journal members for a recovery manifest. A staged
/// snapshot has no authority, and a marker never substitutes for its members.
pub(crate) type RecoveryTransactions = BTreeMap<String, BTreeMap<ContextId, ContextHead>>;

pub(crate) fn recovery_journal(
    journal: &Path,
    selected_markers: Option<&BTreeSet<String>>,
) -> Result<(BTreeMap<String, Digest>, BTreeMap<ContextId, Vec<LedgerBatch>>, RecoveryTransactions), LedgerError> {
    let mut files = BTreeMap::new();
    let mut histories: BTreeMap<ContextId, Vec<LedgerBatch>> = BTreeMap::new();
    let mut transactions = BTreeMap::new();
    let reader = OsDurableFs::new();
    for entry in fs::read_dir(journal).map_err(|e| integrity(e.to_string()))? {
        let entry = entry.map_err(|e| integrity(e.to_string()))?;
        let name = entry.file_name().into_string().map_err(|_| integrity("non-UTF-8 journal entry"))?;
        if name.starts_with('.') || !name.ends_with(".commit") { continue; }
        if selected_markers.is_some_and(|selected| !selected.contains(&name)) { continue; }
        let bytes = reader.read_bytes_bounded(&entry.path(), MAX_COMMIT_BYTES + frame::HEADER_LEN + frame::CHECKSUM_LEN)
            .map_err(|e| integrity(e.to_string()))?;
        let record = CommitRecord::decode(&bytes)?;
        if name != commit_name(&record.transaction_id) || transactions.contains_key(&record.transaction_id) {
            return Err(integrity("noncanonical or duplicate recovery transaction"));
        }
        transactions.insert(record.transaction_id.clone(), record.members.iter().map(|member|
            (member.context, ContextHead { seq: member.seq, digest: member.head_digest })).collect());
        files.insert(name, hash::hash(&bytes));
        let mut submitted = Vec::new();
        for member in &record.members {
            let name = snapshot_name(member.snapshot_digest);
            let bytes = reader.read_bytes(&journal.join(&name)).map_err(|e| integrity(e.to_string()))?;
            if hash::hash(&bytes) != member.snapshot_digest {
                return Err(integrity("recovery transaction member digest mismatch"));
            }
            match verify_segment_bytes(member.context, &bytes, member.seq, true) {
                F2Disposition::Healthy { last_seq, head_digest, .. }
                    if last_seq == member.seq && head_digest == member.head_digest => {}
                _ => return Err(integrity("invalid recovery transaction member")),
            }
            let batches = decode_verified_prefix(member.context, &bytes, member.seq)?;
            let last = batches.last().ok_or_else(|| integrity("empty recovery transaction member"))?;
            if last.combiner_tx_id.as_deref() != Some(record.transaction_id.as_str()) {
                return Err(integrity("recovery member belongs to another transaction"));
            }
            submitted.push(last.clone());
            let history = histories.entry(member.context).or_default();
            if history.iter().zip(&batches).any(|(a, b)| a.digest() != b.digest()) {
                return Err(integrity("conflicting recovery transaction histories"));
            }
            if batches.len() > history.len() { *history = batches; }
            files.insert(name, member.snapshot_digest);
        }
        if request_digest(&submitted) != record.request_digest {
            return Err(integrity("recovery transaction request digest mismatch"));
        }
    }
    Ok((files, histories, transactions))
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
                detail: "combiner requires a bounded transaction id and 1..=10 distinct contexts".into(),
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
            return Ok(committed.receipts.clone());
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
        let journal = self.combiner_dir();
        fs::create_dir_all(&journal).map_err(|e| LedgerError::Io {
            detail: format!("create combiner journal `{}`: {e}", journal.display()),
        })?;
        let publication = (|| -> Result<(), PersistFault> {
            let mode = fs.flush_mode();
            // The journal directory's own name must survive before it can hold
            // any referenced durable member or the final commit record.
            fs.flush_dir(&self.root_dir, mode)?;
            if let Some(parent) = self.root_dir.parent().filter(|p| !p.as_os_str().is_empty()) {
                fs.flush_dir(parent, mode)?;
            }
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
            }
            // This is the sole cross-context publication point. No context's
            // active segment or in-memory head has changed before it.
            publish_durable_with_fs(
                fs,
                &journal,
                &commit_name(tx_id),
                &commit_bytes,
                IntegrityCheck::Blake3(hash::hash(&commit_bytes)),
                DurabilityClass::Durable,
                true,
            )?;
            Ok(())
        })();
        if let Err(cause) = publication {
            // Even a directory-flush failure after the marker's rename remains
            // unknown. Stop every participant; only a reopen can reconcile it.
            for batch in &staged {
                let verified_seq = self.head(batch.context).seq;
                self.degraded.insert(batch.context, RuntimeRefusal::writer_degraded(
                    batch.context.as_str(),
                    verified_seq,
                    format!("combiner `{tx_id}` persistence failed: {cause}"),
                ));
            }
            let context = staged[0].context;
            return Err(LedgerError::PersistenceFault {
                context,
                degraded_refusal: Box::new(self.degraded[&context].clone()),
                indeterminate_refusal: Box::new(RuntimeRefusal::indeterminate(
                    context.as_str(), tx_id, format!("combiner outcome unknown: {cause}"),
                )),
                cause,
            });
        }

        let mut receipts = Vec::with_capacity(record.members.len());
        for (member, (batches, _)) in record.members.iter().zip(snapshots) {
            receipts.push(receipt(&record, member, &batches));
            self.owners.entry(member.context).or_insert_with(|| {
                batches.last().expect("non-empty member").producer.clone()
            });
            self.batches.insert(member.context, batches);
            self.active_combiner_segments.insert(member.context, member.snapshot_digest);
        }
        self.rebuild_subject_heads();
        self.staged_combiner.remove(tx_id);
        self.committed_combiner.insert(tx_id.to_owned(), CommittedTransaction {
            record,
            receipts: receipts.clone(),
        });
        Ok(receipts)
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

    /// Verify all committed evidence before installing any recovered transaction.
    /// Staged `.seg` files and temporary files have no authority without a marker.
    pub(super) fn load_committed_transactions(&mut self) -> Result<(), LedgerError> {
        let journal = self.combiner_dir();
        let mut paths = Vec::new();
        if fs::symlink_metadata(&journal).is_ok_and(|m| m.file_type().is_dir()) {
            for entry in fs::read_dir(&journal).map_err(|e| integrity(e.to_string()))? {
                let entry = entry.map_err(|e| integrity(e.to_string()))?;
                let name = entry.file_name().to_string_lossy().into_owned();
                if !name.starts_with('.') && name.ends_with(".commit") {
                    paths.push(entry.path());
                }
            }
        }
        paths.sort();
        let reader = OsDurableFs::new();
        let mut selected = self.batches.clone();
        let mut selected_files = BTreeMap::new();
        let mut committed = BTreeMap::new();
        for path in paths {
            let bytes = reader
                .read_bytes_bounded(&path, MAX_COMMIT_BYTES + frame::HEADER_LEN + frame::CHECKSUM_LEN)
                .map_err(|e| integrity(format!("read `{}`: {e}", path.display())))?;
            let record = CommitRecord::decode(&bytes)?;
            let expected_name = commit_name(&record.transaction_id);
            if path.file_name().and_then(|n| n.to_str()) != Some(expected_name.as_str()) {
                return Err(integrity("combiner filename does not bind its transaction id"));
            }
            let mut receipts = Vec::with_capacity(record.members.len());
            let mut submitted = Vec::with_capacity(record.members.len());
            for member in &record.members {
                let snapshot = self.read_combiner_snapshot(&journal, member)?;
                match verify_segment_bytes(member.context, &snapshot, member.seq, true) {
                    F2Disposition::Healthy { last_seq, head_digest, .. }
                        if last_seq == member.seq && head_digest == member.head_digest => {}
                    _ => return Err(integrity(format!("invalid committed member {} seq {}", member.context, member.seq))),
                }
                let batches = decode_verified_prefix(member.context, &snapshot, member.seq)?;
                let last = batches.last().ok_or_else(|| integrity("empty committed member"))?;
                if last.combiner_tx_id.as_deref() != Some(record.transaction_id.as_str()) {
                    return Err(integrity("member batch does not name its combiner transaction"));
                }
                submitted.push(last.clone());
                receipts.push(receipt(&record, member, &batches));
                let current = selected.entry(member.context).or_default();
                if current.iter().zip(&batches).any(|(a, b)| a.digest() != b.digest()) {
                    return Err(integrity(format!("conflicting committed history for {}", member.context)));
                }
                if batches.len() > current.len() {
                    if self.degraded.contains_key(&member.context) {
                        return Err(integrity(format!("{} needs reviewed repair before transaction replay", member.context)));
                    }
                    *current = batches;
                    selected_files.insert(member.context, member.snapshot_digest);
                }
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
        self.active_combiner_segments = selected_files;
        self.committed_combiner = committed;
        self.rebuild_subject_heads();
        Ok(())
    }

    fn read_combiner_snapshot(&self, journal: &Path, member: &CommitMember) -> Result<Vec<u8>, LedgerError> {
        let path = journal.join(snapshot_name(member.snapshot_digest));
        if let Ok(bytes) = OsDurableFs::new().read_bytes(&path)
            && hash::hash(&bytes) == member.snapshot_digest
        {
            return Ok(bytes);
        }
        // A reviewed repair may have retained the damaged journal member and
        // published a new ordinary generation. Accept it only when its exact
        // prefix reproduces the original committed bytes, not merely the head.
        let history = self.batches_for(member.context);
        if let Ok(count) = usize::try_from(member.seq)
            && let Some(prefix) = history.get(..count)
        {
            let (bytes, _) = encode_segment(member.context, prefix, SEG_VERSION_POLICY.current())
                .map_err(LedgerError::Codec)?;
            if hash::hash(&bytes) == member.snapshot_digest {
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
