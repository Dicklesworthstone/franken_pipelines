//! Durable idempotency-key table behind §44.4 authorize-before-dedup dispatch (BD-046).
//!
//! Persists `{key, request_digest, origin_principal, world_tag, outcome_json, status_ref}`
//! atomically through `fpline_runtime::publish_durable`.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use fpline_core::hash::hash;
use fpline_envelope::{JsonValue, json};
use fpline_runtime::storage::{
    DurabilityClass, IntegrityCheck, OsDurableFs, publish_durable_with_fs,
};

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct StoredIdempotencyRecord {
    pub key: String,
    pub request_digest: String,
    pub origin_principal: String,
    pub status_ref: String,
    pub outcome_json: String,
}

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
        let mut records = BTreeMap::new();
        if !matches!(fs::symlink_metadata(&file), Err(ref e) if e.kind() == std::io::ErrorKind::NotFound) {
            let bytes = OsDurableFs::new().read_bytes(&file).map_err(|e| format!("read idempotency table: {e}"))?;
            let parsed = json::parse(&bytes).map_err(|e| format!("parse idempotency table: {e}"))?;
            if let JsonValue::Array(items) = parsed {
                for item in items {
                    let key = item
                        .get("key")
                        .and_then(JsonValue::as_str)
                        .ok_or("idempotency entry missing key")?
                        .to_owned();
                    let request_digest = item
                        .get("request_digest")
                        .and_then(JsonValue::as_str)
                        .ok_or("idempotency entry missing request_digest")?
                        .to_owned();
                    let origin_principal = item
                        .get("origin_principal")
                        .and_then(JsonValue::as_str)
                        .ok_or("idempotency entry missing origin_principal")?
                        .to_owned();
                    let status_ref = item
                        .get("status_ref")
                        .and_then(JsonValue::as_str)
                        .ok_or("idempotency entry missing status_ref")?
                        .to_owned();
                    let outcome_json = item
                        .get("outcome_json")
                        .and_then(JsonValue::as_str)
                        .ok_or("idempotency entry missing outcome_json")?
                        .to_owned();
                    records.insert(
                        key.clone(),
                        StoredIdempotencyRecord {
                            key,
                            request_digest,
                            origin_principal,
                            status_ref,
                            outcome_json,
                        },
                    );
                }
            }
        }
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

    /// Insert an idempotency record recovered from the authoritative ledger on startup
    /// (closes crash window between ledger commit and idempotency-file persistence).
    pub fn insert_recovered(&mut self, record: StoredIdempotencyRecord) {
        self.records.entry(record.key.clone()).or_insert(record);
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

    /// Persist the current in-memory table durably to `idempotency.json`.
    pub fn persist(&self) -> Result<(), String> {
        let arr: Vec<JsonValue> = self
            .records
            .values()
            .map(|r| {
                JsonValue::Object(BTreeMap::from([
                    ("key".into(), JsonValue::string(&r.key)),
                    ("origin_principal".into(), JsonValue::string(&r.origin_principal)),
                    ("outcome_json".into(), JsonValue::string(&r.outcome_json)),
                    ("request_digest".into(), JsonValue::string(&r.request_digest)),
                    ("status_ref".into(), JsonValue::string(&r.status_ref)),
                ]))
            })
            .collect();
        let bytes = json::encode(&JsonValue::Array(arr))
            .map_err(|e| format!("encode idempotency table: {e}"))?;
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
