//! Persistence for the scorer host. A journal directory belongs to a
//! single episode in scorer custody. It is never an actor-facing bundle.
use fpline_core::{Digest, hash::hash};
use fpline_gym_scored::custody;
use fpline_gym_world::{
    BoundPublication, Caller, Checkpoint, Domain, Error, Head, Journal, MAX_JOURNAL_BYTES,
    Registration, Result, Session,
};
use fpline_ledger::{ContextId, DeltaRecord, LedgerStore};
use fpline_object::{AnchorRetention, CasStore};
use fpline_runtime::storage::{
    DurabilityClass, DurableFs, IntegrityCheck, OsDurableFs, publish_durable,
};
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

/// A link can be visible after a failed directory sync. Verify and sync
/// the very same inode and directory before acknowledging it on recovery.
fn confirm_existing(
    fs: &mut impl DurableFs,
    dir: &Path,
    file: &str,
    bytes: &[u8],
) -> Result<Digest> {
    let mode = fs.flush_mode();
    let root = hash(bytes);
    fs.verify_and_flush_existing(&dir.join(file), bytes, IntegrityCheck::Blake3(root), mode)
        .and_then(|()| fs.flush_dir(dir, mode))
        .map_err(|_| Error::Storage)?;
    Ok(root)
}

impl EpisodeJournal {
    /// The parent must be a durably created private directory. A gap or a
    /// damaged entry is an error, never permission to open a new episode.
    pub fn open(directory: impl AsRef<Path>) -> Result<Self> {
        let directory = directory.as_ref().to_path_buf();
        let mut fs = OsDurableFs::new();
        fs.check_dir(&directory).map_err(|_| Error::Storage)?;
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
                root: confirm_existing(
                    &mut fs,
                    &writer.directory,
                    &name(sequence),
                    &writer.read(sequence)?,
                )?,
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

#[cfg(test)]
mod recovery_tests {
    use super::*;
    use fpline_lab::faults::{DiskFaultMode, FaultDurableFs};
    use fpline_runtime::storage::publish_durable_with_fs;

    #[test]
    fn a_visible_cut_is_acknowledged_only_after_successful_resync() {
        let mut fs = FaultDurableFs::default();
        let dir = Path::new("episode");
        let file = name(1);
        let path = dir.join(&file);
        let record = b"admission with lost directory acknowledgement";
        fs.arm_fault(DiskFaultMode::DirFlushError);
        let attempt = publish_durable_with_fs(
            &mut fs,
            dir,
            &file,
            record,
            IntegrityCheck::Blake3(hash(record)),
            DurabilityClass::Durable,
            true,
        );
        assert!(attempt.is_err() && fs.fault_fired());
        assert!(fs.exists(&path));
        let mut crash = fs.clone();
        crash.simulate_crash();
        assert!(!crash.exists(&path));
        assert_eq!(
            confirm_existing(&mut fs, dir, &file, b"replacement"),
            Err(Error::Storage)
        );
        fs.arm_fault(DiskFaultMode::DirFlushError);
        assert_eq!(
            confirm_existing(&mut fs, dir, &file, record),
            Err(Error::Storage)
        );
        assert!(fs.fault_fired());
        assert_eq!(
            confirm_existing(&mut fs, dir, &file, record),
            Ok(hash(record))
        );
        fs.simulate_crash();
        assert_eq!(fs.read_bytes(&path).unwrap(), record);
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
        // The private checkpoint contains only fixed digests and bounded
        // identifiers. A substituted multi-GB root must not be materialized.
        let meta = store
            .verify_object(self.root)
            .map_err(|_| Error::Checkpoint)?;
        if meta.total_bytes > 2048 {
            return Err(Error::Checkpoint);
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

/// Private host paths are selected by the authenticated world and episode.
/// The caller never supplies a directory, CAS address or journal sequence.
pub struct EpisodeFiles<'a> {
    pub journal: &'a Path,
    pub checkpoints: &'a Path,
    pub cas: &'a mut CasStore,
}

/// Keep the custody refusal (including 609) distinct from a subsequent
/// world rejection or storage failure. Neither carries secret data.
#[derive(Debug)]
pub enum StartError {
    Custody(custody::Error),
    World(Error),
}

impl StartError {
    pub fn code(&self) -> Option<u16> {
        match self {
            Self::Custody(e) => e.refusal(),
            Self::World(e) => e.code(),
        }
    }
}

impl EpisodeFiles<'_> {
    fn locator(&self, handle: &str) -> Result<Option<CheckpointLocation>> {
        if !handle.strip_prefix("ckpt_").is_some_and(|v| {
            v.len() == 32
                && v.bytes()
                    .all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase())
        }) {
            return Err(Error::Unknown);
        }
        let mut fs = OsDurableFs::new();
        fs.check_dir(self.checkpoints).map_err(|_| Error::Storage)?;
        let Some(bytes) = fs
            .read_bytes_bounded_opt(&self.checkpoints.join(handle), 96)
            .map_err(|_| Error::Checkpoint)?
        else {
            return Ok(None);
        };
        if bytes.len() != 96
            || hash(&[handle.as_bytes(), &bytes[..64]].concat()).as_bytes() != &bytes[64..]
        {
            return Err(Error::Checkpoint);
        }
        confirm_existing(&mut fs, self.checkpoints, handle, &bytes)?;
        Ok(Some(CheckpointLocation {
            root: Digest::from_bytes(bytes[..32].try_into().map_err(|_| Error::Checkpoint)?),
            digest: Digest::from_bytes(bytes[32..64].try_into().map_err(|_| Error::Checkpoint)?),
        }))
    }

    /// Production admission. Check the live custody record for both a
    /// fresh start and a resume before opening an episode or loading a CAS
    /// object. A caller cannot substitute its own estimate or seed.
    pub fn start_admitted<D: Domain, J: custody::Journal>(
        &self,
        scorer: &custody::Custody<J>,
        run: u32,
        caller: Caller<'_>,
        reg: Registration,
        domain: D,
        resume: Option<&str>,
    ) -> std::result::Result<Session<D, EpisodeJournal>, StartError> {
        let permit = scorer
            .start_permit(caller.principal, run)
            .map_err(StartError::Custody)?;
        permit
            .authorize(
                caller.principal,
                caller.world,
                &reg.spec,
                reg.seed_commitment,
            )
            .map_err(StartError::Custody)?;
        self.start(caller, reg, domain, resume).map_err(StartError::World)
    }

    /// Server side of gym start [--resume HANDLE]. The host looks up the
    /// original prefix, then replays through the latest durable admission.
    pub fn start<D: Domain>(
        &self,
        caller: Caller<'_>,
        reg: Registration,
        domain: D,
        resume: Option<&str>,
    ) -> Result<Session<D, EpisodeJournal>> {
        caller.authorize(&reg)?;
        match resume {
            None => Session::start(caller, reg, domain, EpisodeJournal::open(self.journal)?),
            Some(handle) => {
                let location = self.locator(handle)?.ok_or(Error::Unknown)?;
                let cp = location
                    .load(self.cas, handle)
                    .map_err(|_| Error::Checkpoint)?;
                Session::resume(
                    caller,
                    reg,
                    domain,
                    EpisodeJournal::open(self.journal)?,
                    &cp,
                    location.digest,
                )
            }
        }
    }

    /// The first registration wins for this principal and slot. A retry
    /// after an intervening sibling admission returns the exact same handle.
    pub fn checkpoint_register<D: Domain>(
        &mut self,
        caller: Caller<'_>,
        session: &Session<D, EpisodeJournal>,
    ) -> Result<String> {
        let cp = session.checkpoint_register(caller)?;
        let handle = cp.handle();
        if self.locator(handle)?.is_none() {
            let stored = CheckpointLocation::publish(self.cas, &cp)?;
            let mut bytes = Vec::with_capacity(96);
            bytes.extend(stored.root.as_bytes());
            bytes.extend(stored.digest.as_bytes());
            let pin = hash(&[handle.as_bytes(), &bytes].concat());
            bytes.extend(pin.as_bytes());
            publish_durable(
                self.checkpoints,
                handle,
                &bytes,
                IntegrityCheck::Blake3(hash(&bytes)),
                DurabilityClass::Durable,
                true,
            )
            .map_err(|_| Error::Storage)?;
        }
        let location = self.locator(handle)?.ok_or(Error::Checkpoint)?;
        let saved = location
            .load(self.cas, handle)
            .map_err(|_| Error::Checkpoint)?;
        session.verify_registered_prefix(caller, &saved)?;
        Ok(handle.to_owned())
    }

    /// Add these roots to the CAS retention cut before collecting. A
    /// malformed index withholds the entire cut rather than losing a root.
    pub fn checkpoint_anchors(&self) -> Result<Vec<AnchorRetention>> {
        let mut anchors = Vec::new();
        OsDurableFs::new()
            .check_dir(self.checkpoints)
            .map_err(|_| Error::Storage)?;
        for entry in std::fs::read_dir(self.checkpoints).map_err(|_| Error::Storage)? {
            let file = entry.map_err(|_| Error::Storage)?.file_name();
            let handle = file.to_str().ok_or(Error::Checkpoint)?;
            if handle.starts_with('.') && handle.ends_with(".tmp") {
                continue;
            }
            let loc = self
                .locator(handle)
                .map_err(|_| Error::Checkpoint)?
                .ok_or(Error::Checkpoint)?;
            loc.load(self.cas, handle).map_err(|_| Error::Checkpoint)?;
            anchors.push(AnchorRetention {
                anchor_id: handle.to_owned(),
                roots: [loc.root].into_iter().collect(),
            });
        }
        anchors.sort();
        Ok(anchors)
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
        // Reconstruct the expected object from the committed session. A
        // matching pair of supplied addresses cannot attest to its contents.
        let expected = fpline_object::build_merkle_layout(bound.manifest());
        if self.stack_lock != bound.stack_lock() || expected.root != record.episode_bundle_root {
            return Err(Error::Checkpoint);
        }
        let bundle = self
            .cas
            .verify_object(record.episode_bundle_root)
            .map_err(|_| Error::Checkpoint)?;
        if bundle.root != expected.root || bundle.total_bytes != bound.manifest().len() as u64 {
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
