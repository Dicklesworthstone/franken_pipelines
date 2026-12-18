//! Durable idempotency-key table behind §44.4 authorize-before-dedup dispatch (BD-046).
//!
//! Persists `{key, request_digest, origin_principal, world_tag, outcome_json, status_ref}`
//! atomically through `fpline_runtime::publish_durable`.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use fpline_core::{WorldId, hash::hash};
use fpline_envelope::IdempotencyKey;
pub use fpline_envelope::wire_args::StoredIdempotencyRecord;
use fpline_envelope::wire_args::{encode_idempotency_table_json, parse_idempotency_table_json};
use fpline_runtime::storage::{
    DurabilityClass, IntegrityCheck, OsDurableFs, publish_durable_with_fs,
};

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum IdempotencyDecision {
    Fresh,
    Replay(StoredIdempotencyRecord),
    Conflict {
        key: String,
        existing_digest: String,
        presented_digest: String,
    },
}

use std::sync::atomic::{AtomicBool, Ordering};
use fpline_runtime::storage::DurableFs;

/// Durable file-backed idempotency table persisted via `fpline-runtime` atomic rename+fsync.
pub struct IdempotencyTable {
    dir: PathBuf,
    records: BTreeMap<String, StoredIdempotencyRecord>,
    dirty: AtomicBool,
}

impl IdempotencyTable {
    pub fn open(dir: &Path) -> Result<Self, String> {
        fs::create_dir_all(dir).map_err(|e| format!("create idempotency dir: {e}"))?;
        let file = dir.join("idempotency.json");
        let records = if !matches!(fs::symlink_metadata(&file), Err(ref e) if e.kind() == std::io::ErrorKind::NotFound) {
            let bytes = OsDurableFs::new().read_bytes(&file).map_err(|e| format!("read idempotency table: {e}"))?;
            parse_idempotency_table_json(&bytes)?
        } else {
            BTreeMap::new()
        };
        Ok(Self {
            dir: dir.to_path_buf(),
            records,
            dirty: AtomicBool::new(false),
        })
    }

    /// Check an already-authorized keyed request against the table (§44.4).
    #[must_use]
    pub fn check(&self, key: &str, request_digest: &str) -> IdempotencyDecision {
        match self.records.get(key) {
            None => IdempotencyDecision::Fresh,
            Some(rec) if rec.request_digest == request_digest => {
                IdempotencyDecision::Replay(rec.clone())
            }
            Some(rec) => IdempotencyDecision::Conflict {
                key: key.to_owned(),
                existing_digest: rec.request_digest.clone(),
                presented_digest: request_digest.to_owned(),
            },
        }
    }

    // The shared packet preflight reads this reference in every feature set.
    // It still checks visibility before reporting replay status.
    pub(crate) fn status_ref(&self, scoped_key: &str) -> Option<&str> {
        self.records.get(scoped_key).map(|record| record.status_ref.as_str())
    }

    /// Insert an idempotency record recovered from the authoritative ledger on startup
    /// (closes crash window between ledger commit and idempotency-file persistence).
    pub fn insert_recovered(&mut self, record: StoredIdempotencyRecord) {
        self.records.entry(record.key.clone()).or_insert(record);
    }

    /// Only CELL-GATE can authorize a gate registration replay. The cached
    /// principal, request digest, reference and outcome are all replaceable.
    pub(crate) fn reconcile_gate_keys(
        &mut self,
        world: &WorldId,
        mut committed: BTreeMap<String, StoredIdempotencyRecord>,
    ) {
        let scope = format!("{}:{world}:", world.to_string().len());
        let mut changed = false;
        self.records.retain(|key, cached| {
            if let Some(actual) = committed.remove(key) {
                if *cached != actual {
                    *cached = actual;
                    changed = true;
                }
                return true;
            }
            // Match the suffix after the length-prefixed principal. A
            // principal containing ':' must not move a key between families.
            let gate_key = key.strip_prefix(&scope)
                .and_then(|tail| tail.split_once(':'))
                .and_then(|(len, tail)| tail.get(len.parse::<usize>().ok()?..))
                .and_then(|tail| tail.strip_prefix(':'))
                .and_then(|raw| IdempotencyKey::parse(raw).ok())
                .is_some_and(|parsed| parsed.world() == world && parsed.family() == "gate");
            changed |= gate_key;
            !gate_key
        });
        if changed || !committed.is_empty() {
            self.records.append(&mut committed);
            self.dirty.store(true, Ordering::Relaxed);
        }
    }

    /// Record a committed ledger outcome in memory immediately after an authoritative
    /// ledger append succeeds, BEFORE anchor publish or disk persistence, so a same-process
    /// retry after a post-commit 505 Indeterminate can NEVER append a second batch.
    #[must_use]
    pub fn is_dirty(&self) -> bool {
        self.dirty.load(Ordering::Relaxed)
    }

    pub fn record_committed_in_memory(&mut self, record: StoredIdempotencyRecord) {
        self.records.insert(record.key.clone(), record);
        self.dirty.store(true, Ordering::Relaxed);
    }

    /// Check the same aggregate encoding used by persist, without reserving
    /// a key or marking the table dirty. A single reply can fit by itself
    /// while its escaped outcome and the existing records exceed the limit.
    pub(crate) fn check_capacity(&self, record: StoredIdempotencyRecord) -> Result<(), String> {
        let mut proposed = self.records.clone();
        proposed.insert(record.key.clone(), record);
        encode_idempotency_table_json(&proposed).map(|_| ())
    }

    /// Persist the current in-memory table durably to `idempotency.json`.
    pub fn persist(&self) -> Result<(), String> {
        let bytes = encode_idempotency_table_json(&self.records)?;
        let digest = hash(&bytes);
        let mut fs = OsDurableFs::default();
        publish_durable_with_fs(
            &mut fs,
            &self.dir,
            "idempotency.json",
            &bytes,
            IntegrityCheck::Blake3(digest),
            DurabilityClass::Durable,
            false,
        )
        .map_err(|e| format!("durable commit idempotency table: {e}"))?;
        self.dirty.store(false, Ordering::Relaxed);
        Ok(())
    }

    /// Record a committed outcome in memory immediately and persist durably.
    /// Keeps the in-memory entry even if disk persistence fails so subsequent same-process
    /// retries never double-commit after an authoritative ledger append.
    pub fn commit(&mut self, record: StoredIdempotencyRecord) -> Result<(), String> {
        self.records.insert(record.key.clone(), record);
        self.dirty.store(true, Ordering::Relaxed);
        self.persist()
    }
}

#[test]
fn packet_lookup_requires_the_exact_scoped_key_in_all_feature_sets() {
    let mut table = IdempotencyTable {
        dir: PathBuf::new(),
        records: BTreeMap::new(),
        dirty: AtomicBool::new(false),
    };
    table.insert_recovered(StoredIdempotencyRecord {
        key: "scope-a/pkt".into(),
        origin_principal: "op-a".into(),
        request_digest: hash(b"packet").to_hex(),
        status_ref: "packet-a".into(),
        outcome_json: "{}".into(),
    });
    assert_eq!(table.status_ref("scope-a/pkt"), Some("packet-a"));
    assert_eq!(table.status_ref("scope-b/pkt"), None);
    assert_eq!(table.status_ref("pkt"), None);
}
