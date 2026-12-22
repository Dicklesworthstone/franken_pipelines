//! Persistence for the scorer host. A journal directory belongs to a
//! single episode in scorer custody. It is never an actor-facing bundle.
use fpline_core::{Digest, hash::hash};
use fpline_gym_world::{
    BoundPublication, Checkpoint, Error, Head, Journal, MAX_JOURNAL_BYTES, Result,
};
use fpline_ledger::{ContextId, DeltaRecord, LedgerStore};
use fpline_object::CasStore;
use fpline_runtime::storage::{DurabilityClass, IntegrityCheck, OsDurableFs, publish_durable};
use fpline_time::TimeEvidence;
use std::path::{Path, PathBuf};

/// One immutable, durably named record per admission, control or cut. The
/// last consecutive name is the head. There is no second mutable pointer
/// whose acknowledgement could race publication of the cut.
pub struct EpisodeJournal {
    directory: PathBuf,
    head: Head,
}

fn name(sequence: u64) -> String {
    format!("{sequence:020}.cut")
}

impl EpisodeJournal {
    /// The parent must be a durably created private directory. A gap or a
    /// damaged entry is an error, never permission to open a new episode.
    pub fn open(directory: impl AsRef<Path>) -> Result<Self> {
        let directory = directory.as_ref().to_path_buf();
        let mut count = 0u64;
        let mut sequence = 0u64;
        for entry in std::fs::read_dir(&directory).map_err(|_| Error::Storage)? {
            let entry = entry.map_err(|_| Error::Storage)?;
            let file = entry.file_name();
            let file = file.to_str().ok_or(Error::Checkpoint)?;
            if file.starts_with('.') && file.ends_with(".tmp") {
                continue;
            }
            let number = file
                .strip_suffix(".cut")
                .and_then(|n| n.parse::<u64>().ok())
                .filter(|&n| n > 0 && name(n) == file)
                .ok_or(Error::Checkpoint)?;
            count = count.checked_add(1).ok_or(Error::Checkpoint)?;
            sequence = sequence.max(number);
        }
        if count != sequence {
            return Err(Error::Checkpoint);
        }
        let mut writer = Self {
            directory,
            head: Head::EMPTY,
        };
        if sequence > 0 {
            writer.head = Head {
                sequence,
                root: hash(&writer.read(sequence)?),
            };
        }
        Ok(writer)
    }

    fn exists(&self, n: u64) -> Result<bool> {
        self.directory
            .join(name(n))
            .try_exists()
            .map_err(|_| Error::Storage)
    }
}

impl Journal for EpisodeJournal {
    fn head(&self) -> Result<Head> {
        let next = self.head.sequence.checked_add(1).ok_or(Error::Checkpoint)?;
        if self.exists(next)? {
            return Err(Error::ConcurrentWriter);
        }
        if self.head.sequence > 0 && self.head.root != hash(&self.read(self.head.sequence)?) {
            return Err(Error::Checkpoint);
        }
        Ok(self.head)
    }

    fn read(&self, sequence: u64) -> Result<Vec<u8>> {
        OsDurableFs::new()
            .read_bytes_bounded(&self.directory.join(name(sequence)), MAX_JOURNAL_BYTES)
            .map_err(|_| Error::Storage)
    }

    fn compare_append(&mut self, expected: Head, record: &[u8]) -> Result<()> {
        if record.is_empty() || record.len() > MAX_JOURNAL_BYTES {
            return Err(Error::Storage);
        }
        if expected != self.head()? {
            return Err(Error::ConcurrentWriter);
        }
        let next = expected.next(record)?;
        let saved = publish_durable(
            &self.directory,
            &name(next.sequence),
            record,
            IntegrityCheck::Blake3(next.root),
            DurabilityClass::Durable,
            true,
        )
        .map_err(|_| Error::Storage)?;
        if saved.blake3 != next.root || saved.preserved_existing {
            return Err(Error::ConcurrentWriter);
        }
        self.head = next;
        Ok(())
    }
}

/// This locator stays on the host. Only the opaque checkpoint handle goes
/// to the caller. Recovery still validates every intervening journal record.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct CheckpointLocation {
    pub root: Digest,
    pub digest: Digest,
}

impl CheckpointLocation {
    pub fn publish(store: &mut CasStore, checkpoint: &Checkpoint) -> Result<Self> {
        let (manifest, _) = store
            .put_bytes(&checkpoint.encode())
            .map_err(|_| Error::Storage)?;
        let location = Self {
            root: manifest.root,
            digest: checkpoint.digest(),
        };
        if location.load(store, checkpoint.handle())? != *checkpoint {
            return Err(Error::Checkpoint);
        }
        Ok(location)
    }

    pub fn load(self, store: &CasStore, handle: &str) -> Result<Checkpoint> {
        if !store.has_root(self.root) {
            return Err(Error::Unknown);
        }
        let (manifest, bytes) = store
            .get_verified(self.root)
            .map_err(|_| Error::Checkpoint)?;
        if manifest.root != self.root {
            return Err(Error::Checkpoint);
        }
        let saved = Checkpoint::decode(&bytes, self.digest)?;
        if saved.handle() != handle {
            return Err(Error::Unknown);
        }
        Ok(saved)
    }
}

/// A CELL-EP receipt identifies the accepted ledger batch and the verified
/// CAS root. It is distinct from the underlying scorer's SealReceipt.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct EpisodePublication {
    pub sequence: u64,
    pub batch: Digest,
    pub bundle_root: Digest,
    pub record_digest: Digest,
}

pub struct EpisodeWriter<'a> {
    pub ledger: &'a mut LedgerStore,
    pub cas: &'a CasStore,
    pub producer: &'a str,
    pub revision: &'a str,
    pub stack_lock: Digest,
}

impl EpisodeWriter<'_> {
    fn published(&self, delta: &DeltaRecord) -> Result<Option<EpisodePublication>> {
        let mut found = None;
        for batch in self.ledger.batches_for(ContextId::CellEp) {
            for stored in &batch.deltas {
                if stored.subject != delta.subject {
                    continue;
                }
                if stored != delta || found.is_some() {
                    return Err(Error::KeyConflict);
                }
                found = Some(EpisodePublication {
                    sequence: batch.seq,
                    batch: batch.digest(),
                    bundle_root: stored.cas_root.ok_or(Error::Checkpoint)?,
                    record_digest: hash(&stored.payload),
                });
            }
        }
        Ok(found)
    }

    /// Root-last: verify the actual object before the ledger append. A retry
    /// after the commit returns the original observation of the same batch.
    pub fn publish(
        &mut self,
        bound: &BoundPublication,
        time: TimeEvidence,
    ) -> Result<EpisodePublication> {
        let record = bound.record();
        let bundle = self
            .cas
            .verify_object(record.episode_bundle_root)
            .map_err(|_| Error::Checkpoint)?;
        if bundle.root != record.episode_bundle_root || bundle.total_bytes == 0 {
            return Err(Error::Checkpoint);
        }
        let delta = DeltaRecord {
            subject: record.episode_id.clone(),
            kind: "ep.root.v2".into(),
            lane: "gym".into(),
            cas_root: Some(bundle.root),
            refs: vec![],
            payload: record.encode().map_err(|_| Error::Checkpoint)?,
        };
        if let Some(previous) = self.published(&delta)? {
            return Ok(previous);
        }
        let id = format!("bat-ep-{}", hash(&delta.payload));
        let receipt = self
            .ledger
            .append_batch(
                ContextId::CellEp,
                id,
                self.producer,
                self.revision,
                self.stack_lock,
                DurabilityClass::Durable,
                vec![delta.clone()],
                vec![],
                Some(time),
            )
            .map_err(|_| Error::Storage)?;
        let observed = self.published(&delta)?.ok_or(Error::Storage)?;
        if observed.sequence != receipt.seq
            || observed.batch != receipt.digest
            || observed.bundle_root != bundle.root
        {
            return Err(Error::Checkpoint);
        }
        Ok(observed)
    }
}
