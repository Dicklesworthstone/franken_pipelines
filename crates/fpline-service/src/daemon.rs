//! Core `fplined` service node wiring Layer-R Trench (`fpline-runtime`, `fpline-object`,
//! `fpline-ledger`, `fpline-projection`), session auth, durable idempotency, wording lint,
//! doctor checks (§44.6), reviewed repair (`repair prepare` / `repair run <digest>`),
//! F2 torn-tail quarantine, F1 Public snapshot export, and `cert show` (BD-046).

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};
#[cfg(feature = "m0")]
use std::sync::Arc;
use std::sync::OnceLock;
use std::time::{SystemTime, UNIX_EPOCH};

use fpline_core::hash::{Hasher, hash};
use fpline_core::{Digest, WorldId};
use fpline_envelope::{
    Action, ActionBindings, ActionContext, ActionKey, ActionSpec, Disposition, Envelope, ExitCode,
    IdempotencyKey, JsonValue, Mode, Refusal, json,
};
use fpline_ledger::{
    Anchor, ContextHead, ContextId, DeltaRecord, F2Disposition, HeadWitness, LedgerStore, RepairPlan,
    ServedAnchor, ServedContextHead, anchor_diff, publish_anchor, verify_segment_bytes,
};
use fpline_object::CasStore;
use fpline_projection::{
    DEFAULT_AMOUNT_SCALE, FilingFactRow, FilingQuery, ProjectionBatch, ProjectionCut,
    ProjectionEvent, ProjectionStore, RegisteredScale, TariffTextRow,
};
use fpline_registry::open_queue::OpenRegistry;
use fpline_registry::wording::{RenderContext, WordingLint};
use fpline_registry::{Idempotency, VerbClass, VerbEffect, VerbRow};

const DEFAULT_OPEN_TOML: &str = include_str!("../../../registries/open.toml");
use fpline_runtime::region::{ChildFailure, NodeSupervisor};
use fpline_runtime::storage::{
    BackendManifest, DurabilityClass, IntegrityCheck, OsDurableFs, publish_durable,
    publish_durable_with_fs,
};
use fpline_time::{Instant, TimeEvidence, TimeSource};

use crate::idempotency::{IdempotencyDecision, IdempotencyTable, StoredIdempotencyRecord};
use crate::session::{AuthError, ServiceRoleCap, SessionAuthority, SessionCredential, VerifiedSession};

/// Process role of `fplined` (§44.5, BD-046).
///
/// Outbound network I/O is permitted ONLY in `Harvester`. `Daemon` listens only on
/// one local Unix domain socket and opens zero outbound network sockets and zero TCP listeners.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ProcessRole {
    Daemon,
    Harvester,
}

impl ProcessRole {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Daemon => "daemon",
            Self::Harvester => "harvester",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "daemon" => Some(Self::Daemon),
            "harvester" => Some(Self::Harvester),
            _ => None,
        }
    }
}

/// Typed request accepted by `ServiceNode::dispatch`.
#[derive(Clone, Debug)]
pub struct ServiceRequest {
    pub credential: SessionCredential,
    pub peer_uid: u32,
    pub audience: String,
    pub verb: String,
    pub args: BTreeMap<String, JsonValue>,
    pub idempotency_key: Option<String>,
}

/// Typed reply emitted by `ServiceNode::dispatch`: one valid `FMT-ENV-1` envelope + designed exit code.
#[derive(Clone, Debug)]
pub struct ServiceReply {
    pub envelope: Envelope,
    pub exit: ExitCode,
    pub human: String,
}

/// One typed certificate record served via authorized `cert.show`.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CertificateRecord {
    pub cert_id: String,
    pub subject: String,
    pub anchor_id: String,
    pub gate_id: String,
    pub digest_hex: String,
    pub durability_claim: String,
}

/// Paged cursor pinned to an anchor cut, principal, and policy epoch (BD-045/BD-046).
#[derive(Clone, Debug, Eq, PartialEq)]
struct PageCursor {
    principal_id: String,
    policy_epoch: u64,
    context: ContextId,
    pinned_max_seq: u64,
    next_seq: u64,
}

struct StoredAnchor {
    anchor: Anchor,
    observed_at: i64,
}

const ALL_SERVICE_CONTEXTS: [ContextId; 10] = [
    ContextId::CellSrc, ContextId::CellFil, ContextId::CellReg, ContextId::CellScr,
    ContextId::CellFcst, ContextId::CellPost, ContextId::CellQuar, ContextId::CellDec,
    ContextId::CellGate, ContextId::CellAud,
];
const STACK_LOCK_BYTES: &[u8] = include_bytes!("../../../franken-stack.lock");
#[cfg(feature = "m0")]
const ROLES_TOML: &str = include_str!("../../../registries/roles.toml");

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) enum OutboxDrainError {
    KeyConflict(String),
    Other(String),
}

impl OutboxDrainError {
    pub(crate) fn into_message(self) -> String {
        match self { Self::KeyConflict(m) | Self::Other(m) => m }
    }
}

/// Complete `fplined` node state integrating all Layer-R crates and M0 service semantics.
pub struct ServiceNode {
    pub(crate) role: ProcessRole,
    pub(crate) data_dir: PathBuf,
    pub(crate) mode: Mode,
    pub(crate) supervisor: NodeSupervisor,
    pub(crate) ledger: LedgerStore,
    pub(crate) cas: CasStore,
    pub(crate) projection: ProjectionStore,
    pub(crate) sessions: SessionAuthority,
    pub(crate) idempotency: IdempotencyTable,
    pub(crate) wording: Option<WordingLint>,
    pub(crate) open_registry: OpenRegistry,
    anchors: BTreeMap<String, StoredAnchor>,
    pub(crate) latest_anchor_id: Option<String>,
    pub(crate) prepared_repairs: BTreeMap<String, RepairPlan>,
    pub(crate) executed_repairs: BTreeMap<String, JsonValue>,
    pending_repair_anchor: bool,
    cursors: BTreeMap<String, PageCursor>,
    pub(crate) certificates: BTreeMap<String, CertificateRecord>,
    #[cfg(feature = "m0")]
    pub(crate) forecasts: BTreeMap<String, crate::domain_verbs::StoredForecast>,
    #[cfg(feature = "m0")]
    pub(crate) receipt_sig_verifier: Option<Arc<dyn fpline_forecast::ReceiptSignatureVerifier + Send + Sync>>,
    #[cfg(feature = "m0")]
    pub(crate) role_catalog_count: usize,
    #[cfg(feature = "m0")]
    pub(crate) role_catalog_digest: Digest,
    pub(crate) batches_projected: Vec<ProjectionBatch>,
    pub(crate) projection_warm_status: String,
    pub(crate) anchor_counter: u64,
    pub(crate) cursor_counter: u64,
    pub(crate) lane_secret: [u8; 32],
    pub(crate) stack_lock_digest: Digest,
    pub(crate) tz_snapshot_digest: Digest,
}

impl ServiceNode {
    /// Open or initialize a `ServiceNode` under `data_dir`.
    pub fn open(role: ProcessRole, data_dir: &Path, world: WorldId, session_secret: [u8; 32], wording_toml: Option<&str>) -> Result<Self, String> {
        fs::create_dir_all(data_dir).map_err(|e| format!("create data dir: {e}"))?;
        let mode = match &world {
            WorldId::Sim { .. } => Mode::Gym,
            WorldId::ShadowPublic { .. } | WorldId::ShadowOperator { .. } => Mode::Shadow,
            WorldId::Live { .. } => Mode::LiveAdvisory,
        };

        let ledger = LedgerStore::open(data_dir.join("ledger"), "local-posix-fs")
            .map_err(|e| format!("open ledger: {e}"))?;
        let mut supervisor = NodeSupervisor::new();
        for ctx in ALL_SERVICE_CONTEXTS {
            let seq = ledger.head(ctx).seq;
            let writer_id = ledger
                .writer_owner(ctx)
                .map(ToOwned::to_owned)
                .unwrap_or_else(|| format!("fplined-{}", ctx.as_str()));
            supervisor
                .register_writer(ctx.as_str(), writer_id, seq)
                .map_err(|e| format!("register supervisor writer {}: {e}", ctx.as_str()))?;
            if let Some(refusal) = ledger.is_degraded(ctx) {
                let _ = supervisor.report_writer_failure(
                    ctx.as_str(),
                    0,
                    ChildFailure::PersistenceFault {
                        detail: refusal.detail.clone(),
                    },
                );
            }
        }
        let cas = CasStore::open(data_dir.join("cas")).map_err(|e| format!("open cas: {e}"))?;
        let scale = RegisteredScale::new("amount", DEFAULT_AMOUNT_SCALE)
            .map_err(|e| format!("registered scale: {e}"))?;
        #[cfg(feature = "projection-fsqlite")]
        let projection = ProjectionStore::open_fsqlite_deterministic(scale, 1, 1, 1)
            .map_err(|e| format!("open fsqlite projection: {e}"))?;
        #[cfg(not(feature = "projection-fsqlite"))]
        let projection = ProjectionStore::open_profile_default(scale, 1)
            .map_err(|e| format!("open projection: {e}"))?;
        let sessions = SessionAuthority::new(world, session_secret, 1);
        let idempotency = IdempotencyTable::open(&data_dir.join("idempotency"))?;
        let wording = match wording_toml {
            Some(src) => Some(WordingLint::load(src).map_err(|e| format!("wording lint: {e}"))?),
            None => None,
        };
        let open_registry = OpenRegistry::load(DEFAULT_OPEN_TOML)
            .map_err(|e| format!("open registry: {e}"))?;
        let _ = crate::question_verbs::verify_embedded_automata()?;

        #[cfg(feature = "m0")]
        let (role_catalog_count, role_catalog_digest) = {
            let rr = fpline_authz::RoleRegistry::load(ROLES_TOML)
                .map_err(|e| format!("authz role catalog: {e}"))?;
            (rr.definitions().len(), hash(ROLES_TOML.as_bytes()))
        };

        let stack_lock_digest = hash(STACK_LOCK_BYTES);
        let tz_snapshot_digest = pinned_chicago_zones()?.snapshot().digest();

        let ops_dir = data_dir.join("ops");
        fs::create_dir_all(&ops_dir).map_err(|e| format!("create ops dir: {e}"))?;
        let lane_secret = load_or_create_lane_secret(&ops_dir, &session_secret)?;
        fs::File::open(data_dir).and_then(|dir| dir.sync_all())
            .map_err(|e| format!("sync service data dir: {e}"))?;
        let anchors = load_anchors(&ops_dir, sessions.active_world())?;
        let mut persisted_anchor_counter = load_anchor_counter(&ops_dir);
        if let Some(counter) = anchors.keys().filter_map(|id| anchor_number(id)).max() {
            persisted_anchor_counter = persisted_anchor_counter.max(counter);
        }
        let ledger_total_seq: u64 = ALL_SERVICE_CONTEXTS.iter().map(|c| ledger.head(*c).seq).sum();
        persisted_anchor_counter = persisted_anchor_counter.max(ledger_total_seq);

        let mut node = Self {
            role,
            data_dir: data_dir.to_path_buf(),
            mode,
            supervisor,
            ledger,
            cas,
            projection,
            sessions,
            idempotency,
            wording,
            open_registry,
            anchors,
            latest_anchor_id: None,
            prepared_repairs: BTreeMap::new(),
            executed_repairs: BTreeMap::new(),
            pending_repair_anchor: false,
            cursors: BTreeMap::new(),
            certificates: BTreeMap::new(),
            #[cfg(feature = "m0")]
            forecasts: BTreeMap::new(),
            #[cfg(feature = "m0")]
            receipt_sig_verifier: None,
            #[cfg(feature = "m0")]
            role_catalog_count,
            #[cfg(feature = "m0")]
            role_catalog_digest,
            batches_projected: Vec::new(),
            projection_warm_status: "uninitialized".to_owned(),
            anchor_counter: persisted_anchor_counter,
            cursor_counter: 0,
            lane_secret,
            stack_lock_digest,
            tz_snapshot_digest,
        };
        node.reconcile_certificates_from_ledger();
        let _ = node.drain_harvester_outbox();
        node.reconcile_idempotency_from_ledger();
        #[cfg(feature = "m0")]
        node.reload_forecast_vault()?;
        node.publish_current_anchor()?;
        node.restore_or_rebuild_projection_from_ledger()?;
        Ok(node)
    }

    /// Recover committed idempotency keys embedded in authoritative ledger deltas across
    /// `CELL-FIL`, `CELL-SCR`, `CELL-FCST`, and `CELL-DEC`, closing the crash window between
    /// durable ledger append and `idempotency.json` persistence.
    fn reconcile_idempotency_from_ledger(&mut self) {
        for (ctx, prefix) in [
            (ContextId::CellSrc, "raw"),
            (ContextId::CellFil, "fil"),
            (ContextId::CellScr, "scr"),
            (ContextId::CellFcst, "fcst"),
            (ContextId::CellDec, "odr"),
            (ContextId::CellGate, "gtr"),
            (ContextId::CellPost, "post"),
        ] {
            for b in self.ledger.batches_for(ctx) {
                for d in &b.deltas {
                    if let Ok(JsonValue::Object(map)) = json::parse(&d.payload)
                        && let (Some(key), Some(req_digest)) = (
                            map.get("_idem_key").and_then(JsonValue::as_str),
                            map.get("_idem_req_digest").and_then(JsonValue::as_str),
                        )
                    {
                        let origin_principal = map
                            .get("_idem_principal")
                            .and_then(JsonValue::as_str)
                            .unwrap_or("recovered")
                            .to_owned();
                        let status_ref = map
                            .get("_idem_status_ref")
                            .and_then(JsonValue::as_str)
                            .map(ToOwned::to_owned)
                            .unwrap_or_else(|| format!("{prefix}_{:08}", b.seq));
                        let outcome_json = map
                            .get("_idem_outcome")
                            .or_else(|| map.get("_idem_outcome_json"))
                            .and_then(JsonValue::as_str)
                            .map_or_else(|| String::from_utf8_lossy(&d.payload).into_owned(), str::to_owned);
                        self.idempotency.insert_recovered(StoredIdempotencyRecord {
                            key: key.to_owned(),
                            request_digest: req_digest.to_owned(),
                            origin_principal,
                            status_ref,
                            outcome_json,
                        });
                    }
                }
            }
        }
    }

    /// Attempt a verified disposable `FMT-PROJ-1` warm start (`BD-955`, `SLO-SUB-08`);
    /// on any missing file, checksum error, scale mismatch, or HWM drift, discard the
    /// checkpoint and rebuild deterministically from the authoritative ledger (`INV-SUB-12`).
    fn restore_or_rebuild_projection_from_ledger(&mut self) -> Result<(), String> {
        let fil_head = self.ledger.head(ContextId::CellFil);
        let mut expected_hwms: BTreeMap<String, (u64, [u8; 32])> = BTreeMap::new();
        let mut cut_heads: BTreeMap<String, u64> = BTreeMap::new();
        if fil_head.seq > 0 {
            expected_hwms.insert(
                "CELL-FIL".to_owned(),
                (fil_head.seq, *fil_head.digest.as_bytes()),
            );
            cut_heads.insert("CELL-FIL".to_owned(), fil_head.seq);
        }
        let anchor_id = self
            .latest_anchor_id
            .clone()
            .unwrap_or_else(|| "anc_0000000000000000".to_owned());
        let target_cut = ProjectionCut::from_heads(anchor_id, cut_heads);
        let checkpoint_path = self.data_dir.join("projection").join("snapshot.fproj");

        let fallback_reason = match OsDurableFs::new()
            .read_bytes_bounded_opt(&checkpoint_path, fpline_projection::MAX_CHECKPOINT_BYTES)
        {
            Ok(None) => "missing".to_owned(),
            Err(e) => format!("io_error:{e}"),
            Ok(Some(bytes)) => match self
                .projection
                .try_warm_load_for_cut(&bytes, &expected_hwms, target_cut)
                .map_err(|e| format!("warm projection load: {e}"))?
            {
                Ok(_) => {
                    self.projection_warm_status = "warm_snapshot".to_owned();
                    if self.ledger.is_degraded(ContextId::CellFil).is_none() {
                        self.supervisor.set_projection_ready(fil_head.seq);
                    }
                    return Ok(());
                }
                Err(reason) => reason.to_string(),
            },
        };

        self.rebuild_projection_from_ledger()?;
        self.projection_warm_status = format!("rebuilt_from_log:{fallback_reason}");
        Ok(())
    }

    /// Shared pure `CELL-FIL` delta -> `ProjectionBatch` decoder for both startup rebuild and `replay.verify`.
    fn collect_cell_fil_projection_batches(&self, max_seq: Option<u64>) -> Result<(Vec<ProjectionBatch>, BTreeMap<String, u64>), String> {
        let mut batches = Vec::new();
        let mut hwm: BTreeMap<String, u64> = BTreeMap::new();
        for b in self.ledger.batches_for(ContextId::CellFil) {
            if max_seq.is_some_and(|m| b.seq > m) { break; }
            let mut events = Vec::new();
            for d in &b.deltas {
                if d.kind == "filing.fact" {
                    let row = decode_filing_delta(b.seq, d).ok_or_else(|| format!("undecodable filing.fact delta at CELL-FIL seq {} subject '{}'", b.seq, d.subject))?;
                    events.push(ProjectionEvent::UpsertFilingFact(row));
                } else if d.kind == "tariff.doc" {
                    let trow = decode_tariff_delta(b.seq, d).ok_or_else(|| format!("undecodable tariff.doc delta at CELL-FIL seq {} subject '{}'", b.seq, d.subject))?;
                    events.push(ProjectionEvent::UpsertTariffText(trow));
                }
            }
            hwm.insert("CELL-FIL".to_owned(), b.seq);
            batches.push(ProjectionBatch { context: "CELL-FIL".into(), seq: b.seq, batch_digest: *b.digest().as_bytes(), events });
        }
        Ok((batches, hwm))
    }

    fn rebuild_projection_from_ledger(&mut self) -> Result<(), String> {
        let (batches, hwm) = match self.collect_cell_fil_projection_batches(None) {
            Ok(v) => v,
            Err(m) => { self.projection.begin_rebuild(m.clone()); return Err(format!("cannot rebuild projection: {m}")); }
        };
        let anchor_id = self.latest_anchor_id.clone().unwrap_or_else(|| "anc_0000000000000000".to_owned());
        self.projection.rebuild_from_log(&batches, ProjectionCut::from_heads(anchor_id, hwm)).map_err(|e| format!("rebuild projection from ledger: {e}"))?;
        self.batches_projected = batches;
        self.projection_warm_status = "rebuilt_from_log".to_owned();
        if self.ledger.is_degraded(ContextId::CellFil).is_none() { self.supervisor.set_projection_ready(self.ledger.head(ContextId::CellFil).seq); }
        let proj_dir = self.data_dir.join("projection");
        let _ = fs::create_dir_all(&proj_dir);
        if let Err(e) = self.projection.persist_warm_checkpoint(&proj_dir, "snapshot.fproj") {
            let msg = e.to_string();
            if msg.contains("byte cap") { self.projection_warm_status = "rebuilt_from_log:checkpoint_skipped_cap".to_owned(); }
            else { return Err(format!("persist warm projection checkpoint: {msg}")); }
        }
        Ok(())
    }

    #[must_use]
    pub const fn role(&self) -> ProcessRole {
        self.role
    }

    #[must_use]
    pub fn sessions_mut(&mut self) -> &mut SessionAuthority {
        &mut self.sessions
    }

    #[must_use]
    pub fn sessions(&self) -> &SessionAuthority {
        &self.sessions
    }

    #[must_use]
    pub fn ledger(&self) -> &LedgerStore {
        &self.ledger
    }

    #[must_use]
    pub fn ledger_mut(&mut self) -> &mut LedgerStore {
        &mut self.ledger
    }

    #[must_use]
    pub fn projection(&self) -> &ProjectionStore {
        &self.projection
    }

    #[must_use]
    pub fn projection_warm_status(&self) -> &str {
        &self.projection_warm_status
    }

    #[must_use]
    pub fn cas(&self) -> &CasStore {
        &self.cas
    }

    #[must_use]
    pub fn open_registry(&self) -> &OpenRegistry {
        &self.open_registry
    }

    /// Attach or clear a pinned cryptographic [`fpline_forecast::ReceiptSignatureVerifier`]
    /// so `forecast.resolve` enforces full `GATE-CORE-12` `resolve_forecast_strict` checks.
    #[cfg(feature = "m0")]
    pub fn set_receipt_signature_verifier(
        &mut self,
        verifier: Option<Arc<dyn fpline_forecast::ReceiptSignatureVerifier + Send + Sync>>,
    ) {
        self.receipt_sig_verifier = verifier;
    }

    pub(crate) fn anchor_lags_context(&self, ctx: ContextId) -> bool {
        let Some(id) = self.latest_anchor_id.as_deref() else { return false; };
        let cur = self.ledger.head(ctx);
        self.anchors.get(id).is_none_or(|a| a.anchor.contexts.get(&ctx).copied().unwrap_or(ContextHead::GENESIS) != cur)
    }

    /// Register a certificate record durably into `CELL-DEC` (first-write-wins, append-only).
    /// Returns `Ok(())` on exact repeat (retrying anchor publish if `CELL-DEC` lags) and `Err` on conflict/IO failure.
    pub fn try_register_certificate(&mut self, cert: CertificateRecord) -> Result<(), String> {
        if let Some(prev) = self.certificates.get(&cert.cert_id) {
            if prev != &cert {
                return Err(format!("FPLINE-REF-560 conflicting cert_id '{}'", cert.cert_id));
            }
            if self.anchor_lags_context(ContextId::CellDec) {
                self.publish_current_anchor().map_err(|e| format!("FPLINE-REF-505 publish anchor after cert.register: {e}"))?;
            }
            return Ok(());
        }
        let payload_obj = JsonValue::Object(BTreeMap::from([
            ("cert_id".into(), JsonValue::string(&cert.cert_id)),
            ("subject".into(), JsonValue::string(&cert.subject)),
            ("anchor_id".into(), JsonValue::string(&cert.anchor_id)),
            ("gate_id".into(), JsonValue::string(&cert.gate_id)),
            ("digest_hex".into(), JsonValue::string(&cert.digest_hex)),
            ("durability_claim".into(), JsonValue::string(&cert.durability_claim)),
        ]));
        let payload = json::encode(&payload_obj).map_err(|e| format!("encode cert: {e}"))?;
        let head = self.ledger.head(ContextId::CellDec);
        let delta = DeltaRecord { kind: "cert.register".into(), lane: "service".into(), subject: cert.cert_id.clone(), cas_root: None, refs: Vec::new(), payload };
        let witness = HeadWitness { context: ContextId::CellDec, subject: "*".into(), expected_seq: head.seq, expected_digest: head.digest };
        let ev = TimeEvidence::new(TimeSource::DeviceRtc, Instant::from_unix_seconds(wall_clock_seconds().unwrap_or(1_751_328_000)), Some(1)).map_err(|e| e.to_string())?;
        let _ = self.append_durable_delta(ContextId::CellDec, "batch-cert", delta, witness, ev).map_err(|e| e.to_string())?;
        self.certificates.insert(cert.cert_id.clone(), cert);
        self.publish_current_anchor().map(|_| ()).map_err(|e| format!("FPLINE-REF-505 publish anchor after cert.register: {e}"))
    }

    /// Infallible compatibility wrapper over [`Self::try_register_certificate`].
    pub fn register_certificate(&mut self, cert: CertificateRecord) {
        let _ = self.try_register_certificate(cert);
    }

    fn reconcile_certificates_from_ledger(&mut self) {
        for b in self.ledger.batches_for(ContextId::CellDec) {
            for d in &b.deltas {
                if d.kind != "cert.register" { continue; }
                let Ok(JsonValue::Object(m)) = json::parse(&d.payload) else { continue; };
                let s = |k: &str| m.get(k).and_then(JsonValue::as_str).map(ToOwned::to_owned);
                if let (Some(cert_id), Some(subject), Some(anchor_id), Some(gate_id), Some(digest_hex), Some(durability_claim)) =
                    (s("cert_id"), s("subject"), s("anchor_id"), s("gate_id"), s("digest_hex"), s("durability_claim"))
                {
                    self.certificates.entry(cert_id.clone()).or_insert(CertificateRecord { cert_id, subject, anchor_id, gate_id, digest_hex, durability_claim });
                }
            }
        }
    }

    /// Drain durable checksummed receipt files staged by `fplined --role harvester --outbox` into
    /// authoritative `CELL-SRC`, archiving under `harvester/processed_outbox/` (never deleting).
    pub fn drain_harvester_outbox(&mut self) -> Result<usize, String> {
        self.drain_harvester_outbox_typed().map_err(OutboxDrainError::into_message)
    }

    pub(crate) fn drain_harvester_outbox_typed(&mut self) -> Result<usize, OutboxDrainError> {
        let Some(outbox) = ensure_harvester_dir(&self.data_dir, Some("outbox"), false).map_err(OutboxDrainError::Other)? else {
            if self.anchor_lags_context(ContextId::CellSrc) {
                self.publish_current_anchor().map_err(|err| OutboxDrainError::Other(format!("publish anchor after outbox drain: {err}")))?;
            }
            return Ok(0);
        };
        let entries = match fs::read_dir(&outbox) {
            Ok(e) => e,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                if self.anchor_lags_context(ContextId::CellSrc) {
                    self.publish_current_anchor().map_err(|err| OutboxDrainError::Other(format!("publish anchor after outbox drain: {err}")))?;
                }
                return Ok(0);
            }
            Err(e) => return Err(OutboxDrainError::Other(format!("read outbox dir {}: {e}", outbox.display()))),
        };
        let mut files = Vec::new();
        let mut first_err: Option<OutboxDrainError> = None;
        for item in entries {
            match item {
                Ok(e) => {
                    let p = e.path();
                    if p.extension().and_then(|x| x.to_str()) == Some("json") { files.push(p); }
                }
                Err(e) if first_err.is_none() => { first_err = Some(OutboxDrainError::Other(format!("read outbox entry: {e}"))); }
                Err(_) => {}
            }
        }
        files.sort();
        if files.is_empty() {
            if self.anchor_lags_context(ContextId::CellSrc)
                && let Err(e) = self.publish_current_anchor()
                && first_err.is_none()
            {
                first_err = Some(OutboxDrainError::Other(format!("publish anchor after outbox drain: {e}")));
            }
            return match first_err { Some(e) => Err(e), None => Ok(0) };
        }
        let archived = ensure_harvester_dir(&self.data_dir, Some("processed_outbox"), true)
            .map_err(OutboxDrainError::Other)?
            .ok_or_else(|| OutboxDrainError::Other("missing processed_outbox".into()))?;
        let mut committed = 0usize;
        let mut renamed = 0usize;
        for path in files {
            let (did_commit, did_rename, err) = self.drain_one_outbox_file(&path, &archived);
            committed += usize::from(did_commit);
            renamed += usize::from(did_rename);
            if let Some(e) = err {
                if matches!(e, OutboxDrainError::KeyConflict(_)) {
                    if !matches!(first_err, Some(OutboxDrainError::KeyConflict(_))) { first_err = Some(e); }
                } else if first_err.is_none() {
                    first_err = Some(e);
                }
            }
        }
        if self.latest_anchor_id.is_some()
            && (committed > 0 || self.anchor_lags_context(ContextId::CellSrc))
            && let Err(e) = self.publish_current_anchor()
            && first_err.is_none()
        {
            first_err = Some(OutboxDrainError::Other(format!("publish anchor after outbox drain: {e}")));
        }
        if renamed > 0 {
            if let Ok(d) = fs::File::open(&archived) { let _ = d.sync_all(); }
            if let Ok(d) = fs::File::open(&outbox) { let _ = d.sync_all(); }
        }
        match first_err { Some(e) => Err(e), None => Ok(committed) }
    }

    fn drain_one_outbox_file(&mut self, path: &Path, archived: &Path) -> (bool, bool, Option<OutboxDrainError>) {
        let other = |m: String| (false, false, Some(OutboxDrainError::Other(m)));
        let raw = match read_bounded_regular_file(path, json::MAX_BYTES) { Ok(b) => b, Err(e) => return other(e) };
        let Ok(JsonValue::Object(mut env)) = json::parse(&raw) else { return other(format!("corrupt outbox JSON object at {}", path.display())); };
        let Some(payload_str) = env.remove("payload_json").and_then(|v| v.as_str().map(ToOwned::to_owned)) else { return other(format!("missing payload_json at {}", path.display())); };
        let Some(expected_hex) = env.remove("payload_blake3").and_then(|v| v.as_str().map(ToOwned::to_owned)) else { return other(format!("missing payload_blake3 at {}", path.display())); };
        if hash(payload_str.as_bytes()).to_hex() != expected_hex { return other(format!("corrupt harvester outbox checksum at {}", path.display())); }
        let Ok(JsonValue::Object(pmap)) = json::parse(payload_str.as_bytes()) else { return other(format!("corrupt outbox payload object at {}", path.display())); };
        let Some(source_key) = pmap.get("source_key").and_then(JsonValue::as_str).filter(|s| !s.trim().is_empty()).map(ToOwned::to_owned) else { return other(format!("missing source_key in outbox {}", path.display())); };
        let Some(endpoint) = pmap.get("endpoint").and_then(JsonValue::as_str).filter(|s| !s.trim().is_empty()) else { return other(format!("missing endpoint in outbox {}", path.display())); };
        let feed = match pmap.get("feed") {
            None | Some(JsonValue::Null) => None,
            Some(JsonValue::String(s)) => Some(s.as_str()),
            Some(_) => return other(format!("non-string feed in outbox {}", path.display())),
        };
        let Some(req_id) = pmap.get("request_id").and_then(JsonValue::as_str).filter(|s| !s.trim().is_empty()).map(ToOwned::to_owned) else { return other(format!("missing request_id in outbox {}", path.display())); };
        let cas_digest = match pmap.get("cas_root").and_then(JsonValue::as_str).and_then(|h| Digest::parse_hex(h).ok()) {
            Some(d) if d.as_bytes() != &[0u8; 32] => d,
            _ => return other(format!("missing/invalid/zero cas_root in outbox {}", path.display())),
        };
        let cas_hex = cas_digest.to_hex();
        let mut already = false;
        let mut scan_err: Option<String> = None;
        for b in self.ledger.batches_for(ContextId::CellSrc) {
            for d in &b.deltas {
                if d.kind != "harvest.run" { continue; }
                let v = match json::parse(&d.payload) { Ok(v) => v, Err(e) => { if scan_err.is_none() { scan_err = Some(format!("corrupt CELL-SRC harvest.run delta: {e}")); } continue; } };
                let Some(erid) = v.get("request_id").and_then(JsonValue::as_str).filter(|s| !s.trim().is_empty()) else { if scan_err.is_none() { scan_err = Some("missing request_id in CELL-SRC harvest.run delta".into()); } continue; };
                if erid == req_id.as_str() {
                    let feed_matches = match (feed, v.get("feed")) {
                        (None, None | Some(JsonValue::Null)) => true,
                        (Some(f), Some(JsonValue::String(ef))) => f == ef.as_str(),
                        _ => false,
                    };
                    if v.get("endpoint").and_then(JsonValue::as_str).is_none_or(|ep| norm_http_endpoint(ep) != norm_http_endpoint(endpoint))
                        || v.get("source_key").and_then(JsonValue::as_str) != Some(source_key.as_str())
                        || !feed_matches
                        || v.get("cas_root").and_then(JsonValue::as_str) != Some(cas_hex.as_str())
                    {
                        return (false, false, Some(OutboxDrainError::KeyConflict(format!("FPLINE-REF-560 KeyConflict draining outbox request_id '{req_id}'"))));
                    }
                    already = true;
                }
            }
        }
        if let Some(e) = scan_err { return other(e); }
        let mut did_commit = false;
        if !already {
            let head = self.ledger.head(ContextId::CellSrc);
            let delta = DeltaRecord { kind: "harvest.run".into(), lane: "harvester".into(), subject: source_key, cas_root: Some(cas_digest), refs: Vec::new(), payload: payload_str.into_bytes() };
            let witness = HeadWitness { context: ContextId::CellSrc, subject: "*".into(), expected_seq: head.seq, expected_digest: head.digest };
            let ev = match TimeEvidence::new(TimeSource::DeviceRtc, Instant::from_unix_seconds(wall_clock_seconds().unwrap_or(1_751_328_000)), Some(1)) { Ok(v) => v, Err(e) => return other(e.to_string()) };
            if let Err(e) = self.append_durable_delta(ContextId::CellSrc, "batch-src", delta, witness, ev) {
                return other(format!("commit outbox harvest receipt: {e}"));
            }
            did_commit = true;
        }
        let mut did_rename = false;
        if let Some(name) = path.file_name() {
            let dst = match unique_archive_dest(archived, name, &raw) { Ok(v) => v, Err(e) => return (did_commit, false, Some(OutboxDrainError::Other(format!("choose archive dest {}: {e}", path.display())))) };
            if let Err(e) = fs::rename(path, &dst) {
                return (did_commit, false, Some(OutboxDrainError::Other(format!("archive outbox {}: {e}", path.display()))));
            }
            did_rename = true;
        }
        (did_commit, did_rename, None)
    }

    /// Dispatch a single authenticated request through authorize -> idempotency -> handler.
    pub fn dispatch(&mut self, req: ServiceRequest) -> ServiceReply {
        let session = match self
            .sessions
            .authenticate(&req.credential, req.peer_uid, &req.audience)
        {
            Ok(s) => s.clone(),
            Err(e) => return self.reply_auth_err_unauthenticated(&req.verb, &e),
        };

        // BD-101 / D-02 / ADR-LEAD-01: refuse any request attempting to pass or assert
        // a protected flag key (canonical, retired alias, kebab/camel/past-tense spelling)
        // with 307 FlagAssertion and zero echo of the input flag key.
        if args_contain_protected_flag_key(&req.args) { return self.reply_refusal_for(Some(&session), None, &req.verb, 307, "FlagAssertion", "Protected D-02 flags are hard-false and cannot be set or asserted by caller input.", ExitCode::Authorization, vec![]); }

        match req.verb.as_str() {
            "doctor.run" => self.handle_doctor(&session),
            "log.verify" => self.handle_log_verify(&session, &req.args),
            "log.show" => self.handle_log_show(&session, &req.args),
            "anchor.show" => self.handle_anchor_show(&session, &req.args),
            "anchor.diff" => self.handle_anchor_diff(&session, &req.args),
            "repair.prepare" => {
                self.handle_repair_prepare(&session, &req.args, req.idempotency_key.as_deref())
            }
            "repair.run" => {
                self.handle_repair_run(&session, &req.args, req.idempotency_key.as_deref())
            }
            "filing.ingest" => {
                self.handle_filing_ingest(&session, &req.args, req.idempotency_key.as_deref())
            }
            "filing.query" => self.handle_filing_query(&session, &req.args),
            "filing.get" => self.handle_filing_get(&session, &req.args),
            "tariff.search" => self.handle_tariff_search(&session, &req.args),
            #[cfg(feature = "m0")]
            "tariff.ceiling" | "tariff.ceiling.run" => self.handle_tariff_ceiling(&session, &req.args),
            #[cfg(feature = "m0")]
            "ratebase.pct" => self.handle_ratebase_pct(&session, &req.args),
            #[cfg(feature = "m0")]
            "ratebase.kahn" => self.handle_ratebase_kahn(&session, &req.args),
            #[cfg(feature = "m0")]
            "ratebase.screen" | "ratebase.screen.run" => self.handle_ratebase_screen(&session, &req.args),
            #[cfg(feature = "m0")]
            "ratebase.screen.register" => {
                self.handle_ratebase_screen_record(&session, &req.args, req.idempotency_key.as_deref())
            }
            #[cfg(feature = "m0")]
            "ratebase.known_answer" | "ratebase.known_answer.run" | "ratebase.known-answer.run" => self.handle_ratebase_known_answer(&session, &req.args),
            #[cfg(feature = "m0")]
            "forecast.register" => {
                self.handle_forecast_register(&session, &req.args, req.idempotency_key.as_deref())
            }
            #[cfg(feature = "m0")]
            "forecast.resolve" => {
                self.handle_forecast_resolve(&session, &req.args, req.idempotency_key.as_deref())
            }
            #[cfg(feature = "m0")]
            "forecast.real_lane.evaluate" => self.handle_forecast_real_lane_evaluate(&session, &req.args),
            #[cfg(feature = "m0")]
            "position.event.register" => self.handle_position_event_register(&session, &req.args, req.idempotency_key.as_deref()),
            #[cfg(feature = "m0")]
            "position.event.list" => self.handle_position_event_list(&session, &req.args),
            #[cfg(feature = "m0")]
            "crosswalk.normalize" => self.handle_crosswalk_normalize(&session, &req.args),
            #[cfg(feature = "m0")]
            "stamp.draft.prepare" => self.handle_stamp_draft_prepare(&session, &req.args, req.idempotency_key.as_deref()),
            "packet.prepare" => {
                self.handle_packet_prepare(&session, &req.args, req.idempotency_key.as_deref())
            }
            "open.list" => self.handle_open_list(&session, &req.args),
            "open.show" => self.handle_open_show(&session, &req.args),
            "open.resolve" => {
                self.handle_open_resolve(&session, &req.args, req.idempotency_key.as_deref())
            }
            "explain.id" | "world.explain" => self.handle_explain_id(&session, &req.args),
            "cert.show" => self.handle_cert_show(&session, &req.args),
            "snapshot.export_public" => self.handle_export_public_snapshot(&session),
            "gate.list" => self.handle_gate_list(&session, &req.args),
            "gate.show" => self.handle_gate_show(&session, &req.args),
            "gate.check" => self.handle_gate_check(&session, &req.args),
            "gate.run" => self.handle_gate_run(&session, &req.args),
            "gate.register" => {
                self.handle_gate_register(&session, &req.args, req.idempotency_key.as_deref())
            }
            "gate.decision.register" => self.handle_gate_decision_register(
                &session,
                &req.args,
                req.idempotency_key.as_deref(),
            ),
            "obligation.list" => self.handle_obligation_list(&session, &req.args),
            "obligation.register" => self.handle_obligation_register(
                &session,
                &req.args,
                req.idempotency_key.as_deref(),
            ),
            "question.list" => self.handle_question_list(&session, &req.args),
            "question.show" => self.handle_question_show(&session, &req.args),
            "question.run" => self.handle_question_run(&session, &req.args),
            "world.show" | "orient.show" => self.handle_orient(&session),
            "principal.show" => self.handle_principal_show(&session),
            #[cfg(feature = "m0")]
            "alignment.xwalk.get" => self.handle_alignment_xwalk_get(&session, &req.args),
            #[cfg(feature = "m0")]
            "alignment.xwalk.explain" => self.handle_alignment_xwalk_explain(&session, &req.args),
            "survey.source.harvest" => self.handle_survey_source_harvest(&session, &req.args, req.idempotency_key.as_deref()),
            "survey.raw.register" => self.handle_survey_raw_register(&session, &req.args, req.idempotency_key.as_deref()),
            #[cfg(feature = "m0")]
            "survey.slot.register" => self.handle_survey_slot_register(&session, &req.args, req.idempotency_key.as_deref()),
            "stack.verify" => self.handle_stack_verify(&session, &req.args),
            "time.gasday.show" => self.handle_time_gasday_show(&session, &req.args),
            "units.basis.list" => self.handle_units_basis_list(&session, &req.args),
            "units.conversion.run" => self.handle_units_conversion_run(&session, &req.args),
            #[cfg(feature = "m0")]
            "lane.show" => self.handle_lane_show(&session, &req.args),
            #[cfg(feature = "m0")]
            "survey.source.check" => self.handle_survey_source_check(&session, &req.args),
            #[cfg(feature = "m0")]
            "survey.source.list" => self.handle_survey_source_list(&session, &req.args),
            #[cfg(feature = "m0")]
            "survey.source.show" => self.handle_survey_source_show(&session, &req.args),
            #[cfg(feature = "m0")]
            "survey.terms.show" => self.handle_survey_terms_show(&session, &req.args),
            #[cfg(feature = "m0")]
            "reg.show" => self.handle_reg_show(&session, &req.args),
            #[cfg(feature = "m0")]
            "reg.diff" => self.handle_reg_diff(&session, &req.args),
            #[cfg(feature = "m0")]
            "reg.list" => self.handle_reg_list(&session, &req.args),
            "replay.bundle.prepare" => {
                self.handle_replay_bundle_prepare(&session, &req.args, req.idempotency_key.as_deref())
            }
            "replay.bundle.show" => self.handle_replay_bundle_show(&session, &req.args),
            "replay.bundle.verify" => self.handle_replay_bundle_verify(&session, &req.args),
            "replay.verify" => self.handle_replay_verify(&session, &req.args),
            "replay.restore.run" => {
                self.handle_replay_restore_run(&session, &req.args, req.idempotency_key.as_deref())
            }
            _ => self.reply_refusal_for(Some(&session), None, "service.dispatch", 201, "UnknownVerb", "Requested service verb is not installed in this M0 build.", ExitCode::Usage, vec![]),
        }
    }

    /// Inspect a context segment file non-mutatingly with `verify_segment_bytes` (§39.11 F2).
    fn inspect_context_segment(&self, ctx: ContextId) -> Result<(F2Disposition, Vec<u8>), String> {
        let seg_path = self.ledger.active_segment_path(ctx);
        if let Some(ctx_dir) = seg_path.parent() {
            for dir in [ctx_dir.parent(), Some(ctx_dir)].into_iter().flatten() {
                match fs::symlink_metadata(dir) {
                    Ok(m) if !m.file_type().is_symlink() && m.file_type().is_dir() => {}
                    Ok(_) => return Err(format!("refusing symlink or non-directory ledger dir {}", dir.display())),
                    Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
                    Err(e) => return Err(format!("stat ledger dir {}: {e}", dir.display())),
                }
            }
        }
        if matches!(fs::symlink_metadata(&seg_path), Err(ref e) if e.kind() == std::io::ErrorKind::NotFound) {
            let head = self.ledger.head(ctx);
            let disp = if head.seq == 0 {
                F2Disposition::Healthy { context: ctx, last_seq: 0, head_digest: head.digest, mmr_peaks: Vec::new(), source_digest: hash(b"") }
            } else {
                F2Disposition::RecordedLoss { context: ctx, damaged_seq: 1, acked_boundary_seq: head.seq, source_digest: hash(b""), reason: "missing committed segment file".into() }
            };
            return Ok((disp, Vec::new()));
        }
        let bytes = fpline_runtime::storage::DurableFs::read_bytes(&OsDurableFs::new(), &seg_path)
            .map_err(|e| format!("read segment {}: {e}", seg_path.display()))?;
        let acked = self.ledger.head(ctx).seq;
        let disp = verify_segment_bytes(ctx, &bytes, acked, false);
        Ok((disp, bytes))
    }

    /// §44.6 `fpline doctor`: fast non-mutating check returning `{id, status, evidence, fix}` rows.
    pub(crate) fn handle_doctor(&self, session: &VerifiedSession) -> ServiceReply {
        if let Err(e) = self.sessions.require_role(session, ServiceRoleCap::OperatorRead) { return self.reply_auth_err("doctor.run", &e); }
        let backend_str = self.projection.backend_kind().as_str();
        let profile_str = match self.projection.backend_kind() {
            fpline_projection::ProjectionBackendKind::Fsqlite => "m0",
            fpline_projection::ProjectionBackendKind::SegmentsOnly => "m0-kill-fsql",
        };
        let manifest = BackendManifest::current("local-posix-fs");
        let probe = self.supervisor.doctor_probe();
        let sup_status = if probe.degraded_contexts.is_empty() { "pass" } else { "degraded" };
        let (mut ledger_ok, mut damage_notes) = (true, Vec::new());
        for ctx in ALL_SERVICE_CONTEXTS {
            match self.inspect_context_segment(ctx) {
                Ok((F2Disposition::Healthy { last_seq, .. }, _)) => damage_notes.push(format!("{}:healthy(seq={last_seq})", ctx.as_str())),
                Ok((other, _)) => { ledger_ok = false; damage_notes.push(format!("{}:{other:?}", ctx.as_str())); }
                Err(e) => { ledger_ok = false; damage_notes.push(format!("{}:err({e})", ctx.as_str())); }
            }
        }
        let proj_row = match self.projection.canonical_digest() {
            Ok(d) => doctor_row("CHK-PROJECTION-01", if self.projection.is_rebuilding() { "rebuilding" } else { "pass" }, &format!("anchor={} digest={} startup={}", self.projection.cut().anchor_id, hex_bytes(&d[..8]), self.projection_warm_status), "none"),
            Err(e) => doctor_row("CHK-PROJECTION-01", "fail", &e.to_string(), "fpline doctor --rebuild-projections"),
        };
        let (ob_ledger, _, post_conserved) = self.replay_cell_post_obligations();
        let persisted_ids = self.persisted_obligation_ids(&ob_ledger, None);
        let (q_status, q_detail, q_fix) = match (ob_ledger.check_quiescence(&persisted_ids), post_conserved) {
            (Ok(()), true) => ("pass", format!("quiescent=true live={} conserved=true", ob_ledger.list(true).len()), "none"),
            (Err(r), _) => ("fail", r.to_string(), "fpline log verify --context CELL-POST"),
            (Ok(()), false) => ("fail", "CELL-POST obligation conservation check failed".to_owned(), "fpline repair prepare --context CELL-POST"),
        };
        let mut checks = vec![
            doctor_row("CHK-PROFILE-01", "pass", &format!("active_profile={profile_str}, projection_backend={backend_str}"), "none"),
            doctor_row("CHK-DURABILITY-01", "warn", &format!("os={} fs={} support={:?} (OPEN-SUB-13: candidate-only pending BD-109)", manifest.os, manifest.filesystem_label, manifest.support_status), "Run BD-109 power-loss qualification before claiming durable production status."),
            doctor_row("CHK-SUPERVISOR-01", sup_status, &format!("active_writers={} degraded_writers={} projection_gen={}", probe.active_contexts.len(), probe.degraded_contexts.len(), probe.projection_generation), if sup_status == "pass" { "none" } else { "fpline repair prepare --context <ctx>" }),
            doctor_row("CHK-LEDGER-F2", if ledger_ok { "pass" } else { "fail" }, &damage_notes.join("; "), if ledger_ok { "none" } else { "fpline log verify --context <ctx>" }),
            proj_row,
        ];
        #[cfg(feature = "m0")]
        checks.push(doctor_row("CHK-AUTHZ-CATALOG", if self.role_catalog_count == 18 { "pass" } else { "fail" }, &format!("roles={} digest={}", self.role_catalog_count, self.role_catalog_digest.to_hex()), "none"));
        checks.push(doctor_row("CHK-OBLIGATION-QUIESCENCE", q_status, &q_detail, q_fix));
        checks.push(doctor_row("CHK-ROLE-ISOLATION", "pass", &format!("role={} network_listener=none outbound_http={}", self.role.as_str(), self.role == ProcessRole::Harvester), "none"));
        let mut data = BTreeMap::new();
        data.insert("role".into(), JsonValue::string(self.role.as_str()));
        data.insert("profile".into(), JsonValue::string(profile_str));
        data.insert("projection_backend".into(), JsonValue::string(backend_str));
        data.insert("checks".into(), JsonValue::Array(checks));
        let anchor = self.latest_anchor_id.clone();
        self.reply_ok("doctor.run", anchor, data, format!("doctor: profile={profile_str} backend={backend_str} ledger_ok={ledger_ok}"))
    }

    /// Non-mutating §39.11 F2 verification; quarantines proven uncommitted F2(a) torn tail
    /// while preserving its bytes; never auto-repairs F2(b) or F2(c).
    fn handle_log_verify(&mut self, session: &VerifiedSession, args: &BTreeMap<String, JsonValue>) -> ServiceReply {
        if let Err(e) = self.sessions.require_role(session, ServiceRoleCap::OperatorRead) { return self.reply_auth_err("log.verify", &e); }
        let ctx_str = match optional_str_arg(args, "context", "CELL-FIL") { Ok(v) => v, Err(msg) => return self.reply_refusal("log.verify", 201, "InvalidContext", msg, ExitCode::Usage, vec![]) };
        let Some(ctx) = parse_context(ctx_str) else { return self.reply_refusal("log.verify", 201, "InvalidContext", "Unknown ledger context identifier.", ExitCode::Usage, vec![]); };
        let quarantine_torn = match optional_bool_arg(args, "quarantine_torn_tail", false) { Ok(v) => v, Err(msg) => return self.reply_refusal("log.verify", 201, "InvalidFlag", msg, ExitCode::Usage, vec![]) };

        let (report, seg_bytes) = match self.inspect_context_segment(ctx) { Ok(v) => v, Err(e) => return self.reply_refusal("log.verify", 542, "WriterDegraded", &e, ExitCode::Degraded, vec![]) };

        let mut data = BTreeMap::new();
        data.insert("context".into(), JsonValue::string(ctx.as_str()));
        match report {
            F2Disposition::Healthy { last_seq, .. } => {
                data.insert("damage_class".into(), JsonValue::string("healthy"));
                data.insert("verified_seq".into(), JsonValue::unsigned(last_seq));
                data.insert("segment_bytes".into(), JsonValue::unsigned(seg_bytes.len() as u64));
            }
            F2Disposition::QuarantinedTornTail {
                verified_prefix_seq,
                torn_offset,
                ..
            } => {
                let tail_bytes = seg_bytes.get(torn_offset..).unwrap_or(&[]);
                data.insert("damage_class".into(), JsonValue::string("F2(a):torn_tail"));
                data.insert("verified_prefix_seq".into(), JsonValue::unsigned(verified_prefix_seq));
                data.insert("torn_offset".into(), JsonValue::unsigned(torn_offset as u64));
                data.insert("torn_tail_bytes".into(), JsonValue::unsigned(tail_bytes.len() as u64));
                if quarantine_torn && !tail_bytes.is_empty() {
                    let qdir = self.data_dir.join("quarantine");
                    if let Err(e) = fs::create_dir_all(&qdir) { return self.reply_refusal("log.verify", 542, "QuarantineWriteFailed", &format!("failed creating quarantine dir: {e}"), ExitCode::Degraded, vec![]); }
                    let qname = format!(
                        "torn-{}-{}.bin",
                        ctx.as_str().to_ascii_lowercase(),
                        torn_offset
                    );
                    let digest = hash(tail_bytes);
                    let mut osfs = OsDurableFs::default();
                    if let Err(e) = publish_durable_with_fs(
                        &mut osfs,
                        &qdir,
                        &qname,
                        tail_bytes,
                        IntegrityCheck::Blake3(digest),
                        DurabilityClass::Durable,
                        false,
                    ) {
                        return self.reply_refusal("log.verify", 542, "QuarantineWriteFailed", &format!("failed persisting torn tail quarantine: {e}"), ExitCode::Degraded, vec![]);
                    }
                    data.insert("quarantined_file".into(), JsonValue::string(qname));
                }
            }
            F2Disposition::StoppedPossiblyCommitted {
                damaged_seq,
                reason,
                ..
            } => {
                data.insert("damage_class".into(), JsonValue::string("F2(b):possibly_committed"));
                data.insert("damaged_seq".into(), JsonValue::unsigned(damaged_seq));
                data.insert("detail".into(), JsonValue::string(reason));
                data.insert("auto_repaired".into(), JsonValue::Bool(false));
            }
            F2Disposition::RecordedLoss {
                damaged_seq,
                reason,
                ..
            } => {
                data.insert("damage_class".into(), JsonValue::string("F2(c):recorded_loss"));
                data.insert("damaged_seq".into(), JsonValue::unsigned(damaged_seq));
                data.insert("detail".into(), JsonValue::string(reason));
                data.insert("auto_repaired".into(), JsonValue::Bool(false));
            }
        }
        let anchor = self.latest_anchor_id.clone();
        self.reply_ok("log.verify", anchor, data, format!("log verify {}", ctx.as_str()))
    }

    /// Paged `log.show` keeping its pinned cut under concurrent appends; cursor bound to
    /// principal + policy epoch so reuse across principals or epoch changes refuses!
    pub(crate) fn handle_log_show(&mut self, session: &VerifiedSession, args: &BTreeMap<String, JsonValue>) -> ServiceReply {
        if let Err(e) = self.sessions.require_role(session, ServiceRoleCap::OperatorRead) { return self.reply_auth_err("log.show", &e); }
        let limit = match args.get("limit") {
            None | Some(JsonValue::Null) => 10u64,
            Some(v) => match json_u64(v) {
                Some(n) => n.clamp(1, 100),
                None => {
                    return self.reply_refusal("log.show", 201, "InvalidLimit", "log show --limit must be a positive unsigned integer.", ExitCode::Usage, vec![]);
                }
            },
        };

        let (ctx, pinned_max, start_seq) = if let Some(cursor_id) =
            args.get("cursor").and_then(JsonValue::as_str)
        {
            let Some(cur) = self.cursors.get(cursor_id) else { return self.reply_refusal("log.show", 305, "WorldMismatch", "Unknown or expired page cursor; restart read at current anchor.", ExitCode::Authorization, vec![]); };
            if cur.principal_id != session.principal_id || cur.policy_epoch != session.policy_epoch
            {
                return self.reply_refusal("log.show", 305, "WorldMismatch", "Page cursor cannot be reused by another principal or after a policy-epoch change.", ExitCode::Authorization, vec![]);
            }
            (cur.context, cur.pinned_max_seq, cur.next_seq)
        } else {
            let ctx_str = match optional_str_arg(args, "context", "CELL-FIL") { Ok(v) => v, Err(msg) => return self.reply_refusal("log.show", 201, "InvalidContext", msg, ExitCode::Usage, vec![]) };
            let Some(ctx) = parse_context(ctx_str) else { return self.reply_refusal("log.show", 201, "InvalidContext", "Unknown ledger context identifier.", ExitCode::Usage, vec![]); };
            let max_seq = self.ledger.head(ctx).seq;
            (ctx, max_seq, 1)
        };

        let all_batches = self.ledger.batches_for(ctx);
        let mut page = Vec::new();
        let mut last_returned = start_seq.saturating_sub(1);
        for b in all_batches {
            if b.seq < start_seq || b.seq > pinned_max { continue; }
            if page.len() as u64 >= limit { break; }
            last_returned = b.seq;
            page.push(JsonValue::Object(BTreeMap::from([
                ("context".into(), JsonValue::string(b.context.as_str())),
                ("seq".into(), JsonValue::unsigned(b.seq)),
                ("batch_id".into(), JsonValue::string(&b.batch_id)),
                ("batch_digest".into(), JsonValue::string(b.digest().to_hex())),
                ("delta_count".into(), JsonValue::unsigned(b.deltas.len() as u64)),
            ])));
        }

        let next_cursor = if last_returned < pinned_max {
            self.cursor_counter += 1;
            let cid = format!("cur_{:012}", self.cursor_counter);
            self.cursors.insert(
                cid.clone(),
                PageCursor {
                    principal_id: session.principal_id.clone(),
                    policy_epoch: session.policy_epoch,
                    context: ctx,
                    pinned_max_seq: pinned_max,
                    next_seq: last_returned + 1,
                },
            );
            Some(cid)
        } else {
            None
        };

        let mut data = BTreeMap::new();
        data.insert("context".into(), JsonValue::string(ctx.as_str()));
        data.insert("pinned_max_seq".into(), JsonValue::unsigned(pinned_max));
        data.insert("batches".into(), JsonValue::Array(page));
        data.insert("next_cursor".into(), next_cursor.map_or(JsonValue::Null, JsonValue::string));
        let anchor = self.latest_anchor_id.clone();
        self.reply_ok("log.show", anchor, data, format!("log show {} up to seq {}", ctx.as_str(), pinned_max))
    }

    /// Lane-scoped `anchor.show` (`[--anchor <anc_>]`) hiding restricted context sequences behind opaque commitment (ADR-LEAD-08).
    pub(crate) fn handle_anchor_show(&self, session: &VerifiedSession, args: &BTreeMap<String, JsonValue>) -> ServiceReply {
        if let Err(e) = self.sessions.require_role(session, ServiceRoleCap::PublicRead) { return self.reply_auth_err("anchor.show", &e); }
        let requested_aid = match optional_opt_str_arg(args, "anchor") { Ok(v) => v, Err(m) => return self.reply_refusal("anchor.show", 201, "InvalidAnchorArg", m, ExitCode::Usage, vec![]) };
        let requested_latest = match optional_bool_arg(args, "latest", false) { Ok(v) => v, Err(m) => return self.reply_refusal("anchor.show", 201, "InvalidAnchorArg", m, ExitCode::Usage, vec![]) };
        if requested_latest && requested_aid.is_some() {
            return self.reply_refusal("anchor.show", 201, "ConflictingAnchorFilter", "anchor show --latest cannot be combined with --anchor.", ExitCode::Usage, vec![]);
        }
        let anchor = if let Some(ref req_id) = requested_aid {
            let Some(a) = self.anchor_at(req_id) else { return self.reply_refusal("anchor.show", 561, "UnknownAnchor", &format!("Requested anchor '{req_id}' does not exist."), ExitCode::Conflict, vec![]); };
            a
        } else {
            let Some(ref aid) = self.latest_anchor_id else { return self.reply_refusal("anchor.show", 542, "WriterDegraded", "No anchor published.", ExitCode::Degraded, vec![]); };
            let Some(a) = self.anchor_at(aid) else { return self.reply_refusal("anchor.show", 542, "WriterDegraded", "Latest anchor record missing.", ExitCode::Degraded, vec![]); };
            a
        };
        let (lane, readable): (&str, BTreeSet<ContextId>) =
            if session.roles.contains(&ServiceRoleCap::OperatorRead) {
                (
                    "operator",
                    [
                        ContextId::CellSrc,
                        ContextId::CellFil,
                        ContextId::CellReg,
                        ContextId::CellScr,
                        ContextId::CellFcst,
                        ContextId::CellPost,
                        ContextId::CellDec,
                    ]
                    .into_iter()
                    .collect(),
                )
            } else {
                (
                    "public",
                    [ContextId::CellSrc, ContextId::CellReg]
                        .into_iter()
                        .collect(),
                )
            };
        let served = ServedAnchor::from_anchor(anchor, lane, &readable, &self.lane_secret);

        let mut clear_heads = BTreeMap::new();
        let mut opaque_commitments = BTreeMap::new();
        for (ctx, head) in &served.contexts {
            match head {
                ServedContextHead::Clear(h) => {
                    clear_heads.insert(ctx.as_str().to_owned(), JsonValue::unsigned(h.seq));
                }
                ServedContextHead::OpaqueCommitment(d) => {
                    opaque_commitments.insert(ctx.as_str().to_owned(), JsonValue::string(d.to_hex()));
                }
            }
        }
        let mut data = BTreeMap::new();
        data.insert("anchor_id".into(), JsonValue::string(&served.anchor_id));
        data.insert("lane".into(), JsonValue::string(&served.lane));
        data.insert("clear_heads".into(), JsonValue::Object(clear_heads));
        data.insert("opaque_commitments".into(), JsonValue::Object(opaque_commitments));
        self.reply_ok("anchor.show", Some(served.anchor_id.clone()), data, format!("anchor {}", served.anchor_id))
    }

    /// Composable `BD-027` `anchor.diff` computed from the authoritative log suffix.
    pub(crate) fn handle_anchor_diff(&self, session: &VerifiedSession, args: &BTreeMap<String, JsonValue>) -> ServiceReply {
        if let Err(e) = self.sessions.require_role(session, ServiceRoleCap::OperatorRead) { return self.reply_auth_err("anchor.diff", &e); }
        let Some(from_id) = args.get("from").and_then(JsonValue::as_str) else { return self.reply_refusal("anchor.diff", 201, "MissingArgument", "anchor diff requires --from <anc_...>.", ExitCode::Usage, vec![]); };
        let to_id = args
            .get("to")
            .and_then(JsonValue::as_str)
            .or(self.latest_anchor_id.as_deref())
            .unwrap_or("");
        let (Some(from_anc), Some(to_anc)) = (self.anchor_at(from_id), self.anchor_at(to_id))
        else {
            return self.reply_refusal("anchor.diff", 201, "AnchorNotFound", "One or both requested anchors do not exist.", ExitCode::DomainLaw, vec![]);
        };
        let subject_filter = args.get("subject").and_then(JsonValue::as_str);
        let kind_filter = args.get("kind").and_then(JsonValue::as_str);
        let visible_lane = if session.roles.contains(&ServiceRoleCap::OperatorRead) {
            "operator"
        } else {
            "public"
        };
        let diff = anchor_diff(
            &self.ledger,
            from_anc,
            to_anc,
            subject_filter,
            kind_filter,
            Some(visible_lane),
        );
        let deltas: Vec<JsonValue> = diff
            .entries
            .iter()
            .map(|e| {
                JsonValue::Object(BTreeMap::from([
                    ("context".into(), JsonValue::string(e.context.as_str())),
                    ("seq".into(), JsonValue::unsigned(e.seq)),
                    ("subject".into(), JsonValue::string(&e.delta.subject)),
                    ("kind".into(), JsonValue::string(&e.delta.kind)),
                    ("batch_id".into(), JsonValue::string(&e.batch_id)),
                ]))
            })
            .collect();
        let mut data = BTreeMap::new();
        data.insert("from_anchor".into(), JsonValue::string(from_id));
        data.insert("to_anchor".into(), JsonValue::string(to_id));
        data.insert("delta_count".into(), JsonValue::unsigned(deltas.len() as u64));
        data.insert("entries".into(), JsonValue::Array(deltas));
        self.reply_ok("anchor.diff", Some(to_id.to_owned()), data, format!("anchor diff {from_id} -> {to_id}: {} change(s)", diff.entries.len()))
    }

    /// `fpline repair prepare`: compute immutable reviewed repair plan digest bound to current heads.
    fn handle_repair_prepare(&mut self, session: &VerifiedSession, args: &BTreeMap<String, JsonValue>, idem_key: Option<&str>) -> ServiceReply {
        if let Err(e) = self.sessions.require_role(session, ServiceRoleCap::RepairAdmin) { return self.reply_auth_err("repair.prepare", &e); }
        if let Err(e) = self.sessions.require_interactive_human(session) { return self.reply_auth_err("repair.prepare", &e); }
        let (scoped_key, req_digest) = match self.check_required_keyed(session, None, "repair.prepare", "rep", args, idem_key, "Idempotency key already committed with a different repair.prepare payload.") {
            Ok(Ok((_ck, sk, rd))) => (sk, rd),
            Ok(Err((_sk, rec))) => {
                let anchor = match self.flush_replay_durability(session, None, "repair.prepare") { Ok(a) => a, Err(r) => return r };
                if !self.prepared_repairs.contains_key(&rec.status_ref) && !self.executed_repairs.contains_key(&rec.status_ref) {
                    let Ok(JsonValue::Object(out_map)) = json::parse(rec.outcome_json.as_bytes()) else {
                        return self.reply_refusal_for(Some(session), None, "repair.prepare", 561, "StaleAnchor", "Corrupt persisted repair outcome_json; prepare with a fresh key.", ExitCode::Conflict, vec![]);
                    };
                    let affected = match out_map.get("affected_anchors") {
                        None => self.anchors.keys().cloned().collect(),
                        Some(JsonValue::Array(a)) => match a.iter().map(|x| x.as_str().map(ToOwned::to_owned)).collect::<Option<Vec<_>>>() { Some(v) => v, None => return self.reply_refusal_for(Some(session), None, "repair.prepare", 561, "StaleAnchor", "Corrupt persisted repair affected_anchors; prepare with a fresh key.", ExitCode::Conflict, vec![]) },
                        Some(_) => return self.reply_refusal_for(Some(session), None, "repair.prepare", 561, "StaleAnchor", "Corrupt persisted repair affected_anchors; prepare with a fresh key.", ExitCode::Conflict, vec![]),
                    };
                    let (ctx, eff, cand) = match self.compute_repair_candidate(args, affected) { Ok(v) => v, Err(r) => return r };
                    let cur_seg = self.ledger.active_segment_name(ctx);
                    let seg_ok = match out_map.get("segment") { Some(JsonValue::String(s)) => s == &cur_seg, Some(_) => false, None => cur_seg == "gen-000001.seg" };
                    if !seg_ok || cand.plan_digest.to_hex() != rec.status_ref { return self.reply_refusal_for(Some(session), None, "repair.prepare", 561, "StaleAnchor", "Prepared repair plan is no longer reproducible after restart, repair, or head advance; prepare with a fresh key.", ExitCode::Conflict, vec![]); }
                    if let Err(e) = self.ledger.repair_prepare(ctx, &eff, cand.affected_anchors.clone()) { return self.reply_refusal("repair.prepare", 542, "RepairPrepareFailed", &e.to_string(), ExitCode::Degraded, vec![]); }
                    let _ = self.supervisor.report_writer_failure(ctx.as_str(), 0, ChildFailure::PersistenceFault { detail: "publication stopped pending reviewed immutable repair".into() });
                    self.prepared_repairs.insert(rec.status_ref.clone(), cand);
                }
                let data = BTreeMap::from([("already_prepared".into(), JsonValue::Bool(true)), ("plan_digest".into(), JsonValue::string(&rec.status_ref))]);
                return self.reply_ok("repair.prepare", anchor, data, format!("repair prepare replay {}", rec.status_ref));
            }
            Err(r) => return r,
        };
        let affected: Vec<String> = self.anchors.keys().cloned().collect();
        let (ctx, effective_disp, cand) = match self.compute_repair_candidate(args, affected.clone()) { Ok(v) => v, Err(r) => return r };
        if self.executed_repairs.contains_key(&cand.plan_digest.to_hex()) { return self.reply_refusal_for(Some(session), Some(ctx.as_str()), "repair.prepare", 561, "StaleAnchor", "Repair plan for this unchanged anchor set was already executed; replay repair.run to publish its anchor before preparing again.", ExitCode::Conflict, vec![]); }
        let plan = match self.ledger.repair_prepare(ctx, &effective_disp, affected) { Ok(v) => v, Err(e) => return self.reply_refusal("repair.prepare", 542, "RepairPrepareFailed", &e.to_string(), ExitCode::Degraded, vec![]) };
        let _ = self.supervisor.report_writer_failure(ctx.as_str(), 0, ChildFailure::PersistenceFault { detail: "publication stopped pending reviewed immutable repair".into() });
        let plan_hex = plan.plan_digest.to_hex();
        self.prepared_repairs.insert(plan_hex.clone(), plan.clone());
        let outcome_val = JsonValue::Object(BTreeMap::from([("plan_digest".into(), JsonValue::string(&plan_hex)), ("segment".into(), JsonValue::string(self.ledger.active_segment_name(ctx))), ("affected_anchors".into(), JsonValue::Array(plan.affected_anchors.iter().map(JsonValue::string).collect()))]));
        let outcome_json = match json::encode(&outcome_val).map_err(|e| e.to_string()).and_then(|b| String::from_utf8(b).map_err(|e| e.to_string())) { Ok(v) => v, Err(e) => return self.reply_refusal_for(Some(session), None, "repair.prepare", 505, "Indeterminate", &format!("repair plan {plan_hex} prepared but outcome encode failed: {e}"), ExitCode::Indeterminate, vec![]) };
        self.idempotency.record_committed_in_memory(StoredIdempotencyRecord { key: scoped_key, request_digest: req_digest, origin_principal: session.principal_id.clone(), status_ref: plan_hex.clone(), outcome_json });
        if let Err(e) = self.idempotency.persist() { return self.reply_refusal_for(Some(session), None, "repair.prepare", 505, "Indeterminate", &format!("repair plan {plan_hex} prepared but idempotency persist failed: {e}"), ExitCode::Indeterminate, vec![]); }
        let mut data = BTreeMap::new();
        data.insert("plan_digest".into(), JsonValue::string(&plan_hex));
        data.insert("context".into(), JsonValue::string(ctx.as_str()));
        data.insert("verified_prefix_seq".into(), JsonValue::unsigned(plan.verified_prefix_seq));
        data.insert("next_command".into(), JsonValue::string(format!("fpline repair run --digest {plan_hex}")));
        let anchor = self.latest_anchor_id.clone();
        self.reply_ok("repair.prepare", anchor, data, format!("prepared repair plan {plan_hex}"))
    }

    fn compute_repair_candidate(&self, args: &BTreeMap<String, JsonValue>, affected: Vec<String>) -> Result<(ContextId, F2Disposition, RepairPlan), ServiceReply> {
        let ctx_str = optional_str_arg(args, "context", "CELL-FIL").map_err(|m| self.reply_refusal("repair.prepare", 201, "InvalidContext", m, ExitCode::Usage, vec![]))?;
        let Some(ctx) = parse_context(ctx_str) else { return Err(self.reply_refusal("repair.prepare", 201, "InvalidContext", "Unknown context for repair prepare.", ExitCode::Usage, vec![])); };
        let (disp, _) = self.inspect_context_segment(ctx).map_err(|e| self.reply_refusal("repair.prepare", 542, "RepairInspectFailed", &e, ExitCode::Degraded, vec![]))?;
        let eff = match disp {
            F2Disposition::Healthy { context, last_seq, head_digest, source_digest, .. } => F2Disposition::StoppedPossiblyCommitted { context, verified_prefix_seq: last_seq, verified_head_digest: head_digest, damaged_seq: last_seq + 1, source_digest, reason: "operator-reviewed segment generation roll".into() },
            other => other,
        };
        let plan = self.ledger.compute_repair_plan(ctx, &eff, affected).map_err(|e| self.reply_refusal("repair.prepare", 542, "RepairPrepareFailed", &e.to_string(), ExitCode::Degraded, vec![]))?;
        Ok((ctx, eff, plan))
    }

    fn finish_repair_replay(&mut self, session: &VerifiedSession) -> Result<Option<String>, ServiceReply> {
        let mut anchor = self.flush_replay_durability(session, None, "repair.run")?;
        let needs_anchor = self.pending_repair_anchor
            || anchor.as_deref().is_none_or(|id| self.anchor_at(id).is_none())
            || ALL_SERVICE_CONTEXTS.into_iter().any(|c| self.anchor_lags_context(c));
        if needs_anchor {
            anchor = Some(self.publish_current_anchor().map_err(|e| self.reply_refusal_for(Some(session), None, "repair.run", 505, "Indeterminate", &format!("replay anchor publish failed: {e}"), ExitCode::Indeterminate, vec![]))?);
            self.pending_repair_anchor = false;
        }
        if needs_anchor || self.projection.is_rebuilding() {
            self.rebuild_projection_from_ledger().map_err(|e| self.reply_refusal_for(Some(session), None, "repair.run", 541, "ProjectionRebuildFailed", &e, ExitCode::Degraded, vec![]))?;
        }
        Ok(anchor)
    }

    /// `fpline repair run <digest>`: interactive-human-only reviewed repair.
    /// Rejects unknown digest, advanced head (`561 StaleAnchor` exit 6), or MCP/Agent (`309 MintSurface` exit 7);
    /// retains old segment generation; replay never switches generation twice!
    fn handle_repair_run(&mut self, session: &VerifiedSession, args: &BTreeMap<String, JsonValue>, idem_key: Option<&str>) -> ServiceReply {
        // Authorize FIRST (§44.4) before inspecting idempotency or plans!
        if let Err(e) = self.sessions.require_role(session, ServiceRoleCap::RepairAdmin) { return self.reply_auth_err("repair.run", &e); }
        if let Err(e) = self.sessions.require_interactive_human(session) { return self.reply_auth_err("repair.run", &e); }

        let (scoped_key, req_digest) = match self.check_required_keyed(session, None, "repair.run", "rep", args, idem_key, "Idempotency key already committed with a different request digest.") {
            Ok(Ok((_ck, sk, rd))) => (sk, rd),
            Ok(Err((_key, rec))) => {
                let anchor = match self.finish_repair_replay(session) { Ok(a) => a, Err(r) => return r };
                let label = args.get("digest").and_then(JsonValue::as_str).unwrap_or(&rec.status_ref);
                let data = BTreeMap::from([("already_prepared".into(), JsonValue::Bool(true)), ("status_ref".into(), JsonValue::string(&rec.status_ref)), ("outcome_json".into(), JsonValue::string(&rec.outcome_json))]);
                return self.reply_ok("repair.run", anchor, data, format!("repair run replay (already_prepared) for {label}"));
            }
            Err(r) => return r,
        };
        let Some(digest_hex) = args.get("digest").and_then(JsonValue::as_str) else { return self.reply_refusal("repair.run", 201, "MissingDigest", "repair run requires --digest <prepared_plan_digest>.", ExitCode::Usage, vec![]); };

        // Idempotent replay of an already-executed repair plan digest never switches generation twice!
        if let Some(prev) = self.executed_repairs.get(digest_hex).cloned() {
            let oj = json::encode(&prev).unwrap_or_default();
            self.idempotency.record_committed_in_memory(StoredIdempotencyRecord { key: scoped_key, request_digest: req_digest, origin_principal: session.principal_id.clone(), status_ref: format!("rep_{}", &digest_hex[..12.min(digest_hex.len())]), outcome_json: String::from_utf8_lossy(&oj).into_owned() });
            let anchor = match self.finish_repair_replay(session) { Ok(a) => a, Err(r) => return r };
            let data = BTreeMap::from([("already_prepared".into(), JsonValue::Bool(true)), ("plan_digest".into(), JsonValue::string(digest_hex)), ("previous_receipt".into(), prev)]);
            return self.reply_ok("repair.run", anchor, data, format!("repair plan {digest_hex} already applied (no second switch)"));
        }

        let Some(plan) = self.prepared_repairs.get(digest_hex).cloned() else { return self.reply_refusal("repair.run", 201, "UnpreparedRepairDigest", "Refused: digest does not match any prepared repair plan.", ExitCode::DomainLaw, vec![]); };
        let Ok(approved_digest) = Digest::parse_hex(digest_hex) else {
            return self.reply_refusal("repair.run", 201, "InvalidDigest", "Malformed 64-hex repair plan digest.", ExitCode::Usage, vec![]);
        };

        let receipt = match self.ledger.repair_run(&plan, approved_digest) {
            Ok(r) => r,
            Err(e) => {
                if e.exit_code() == 6 { return self.reply_refusal_for(Some(session), Some(plan.context.as_str()), "repair.run", 561, "StaleAnchor", &e.to_string(), ExitCode::Conflict, vec![]); }
                return self.reply_refusal_for(Some(session), Some(plan.context.as_str()), "repair.run", 542, "RepairRunFailed", &e.to_string(), ExitCode::Degraded, vec![]);
            }
        };

        let receipt_obj = JsonValue::Object(BTreeMap::from([
            ("context".into(), JsonValue::string(receipt.context.as_str())),
            ("new_generation".into(), JsonValue::unsigned(receipt.new_generation)),
            ("new_segment_file".into(), JsonValue::string(&receipt.new_segment_file)),
            (
                "retained_old_segment".into(),
                JsonValue::string(receipt.retained_old_segment.display().to_string()),
            ),
            ("plan_digest".into(), JsonValue::string(digest_hex)),
        ]));
        self.supervisor.clear_degraded_after_reviewed_repair(
            receipt.context.as_str(),
            format!("fplined-{}", receipt.context.as_str()),
            receipt.restored_head.seq,
        );
        self.projection.begin_rebuild("pending projection rebuild after reviewed repair");
        self.pending_repair_anchor = true;
        self.executed_repairs
            .insert(digest_hex.to_owned(), receipt_obj.clone());

        let outcome_json = json::encode(&receipt_obj).unwrap_or_default();
        let rec = StoredIdempotencyRecord { key: scoped_key, request_digest: req_digest, origin_principal: session.principal_id.clone(), status_ref: format!("rep_{}", &digest_hex[..12.min(digest_hex.len())]), outcome_json: String::from_utf8_lossy(&outcome_json).into_owned() };
        self.idempotency.record_committed_in_memory(rec);
        if let Err(e) = self.idempotency.persist() { return self.reply_refusal_for(Some(session), Some(receipt.context.as_str()), "repair.run", 505, "Indeterminate", &format!("repair switched generation {} but idempotency persist failed (replay with same key): {e}", receipt.new_generation), ExitCode::Indeterminate, vec![]); }

        if let Err(e) = self.publish_current_anchor() { return self.reply_refusal_for(Some(session), Some(receipt.context.as_str()), "repair.run", 505, "Indeterminate", &format!("repair switched generation {} but anchor publish failed: {e}", receipt.new_generation), ExitCode::Indeterminate, vec![]); }
        self.pending_repair_anchor = false;
        if let Err(e) = self.rebuild_projection_from_ledger() { return self.reply_refusal_for(Some(session), Some(receipt.context.as_str()), "repair.run", 541, "ProjectionRebuildFailed", &e, ExitCode::Degraded, vec![]); }
        let mut data = BTreeMap::new();
        data.insert("already_prepared".into(), JsonValue::Bool(false));
        data.insert("receipt".into(), receipt_obj);
        let anchor = self.latest_anchor_id.clone();
        self.reply_ok("repair.run", anchor, data, format!("repair applied: context={} new_gen={} retained={}", receipt.context.as_str(), receipt.new_generation, receipt.retained_old_segment.display()))
    }

    /// Ingest a filing fact into CAS (`fpline-object`), commit to `LedgerStore` (`fpline-ledger`),
    /// project into `ProjectionStore` (`fpline-projection`), and seal a fresh anchor!
    fn handle_filing_ingest(&mut self, session: &VerifiedSession, args: &BTreeMap<String, JsonValue>, idem_key: Option<&str>) -> ServiceReply {
        // Authorize BEFORE dedup (§44.4)!
        if let Err(e) = self.sessions.require_role(session, ServiceRoleCap::FilingWrite) { return self.reply_auth_err("filing.ingest", &e); }

        let (scoped_key, req_digest) = match self.check_optional_keyed(session, "filing.ingest", Some("CELL-FIL"), args, idem_key, "Idempotency key already committed with a different filing payload.") {
            Ok(Ok(pair)) => pair,
            Ok(Err((key, rec))) => {
                let anchor = match self.flush_replay_durability(session, Some("CELL-FIL"), "filing.ingest") { Ok(a) => a, Err(r) => return r };
                if self.projection.is_rebuilding() && let Err(e) = self.rebuild_projection_from_ledger() { return self.reply_refusal_for(Some(session), Some("CELL-FIL"), "filing.ingest", 541, "ProjectionRebuildFailed", &e, ExitCode::Degraded, vec![]); }
                let data = BTreeMap::from([("already_prepared".into(), JsonValue::Bool(true)), ("status_ref".into(), JsonValue::string(&rec.status_ref)), ("outcome_json".into(), JsonValue::string(&rec.outcome_json))]);
                return self.reply_ok("filing.ingest", anchor, data, format!("filing ingest replay (already_prepared) for key {key}"));
            }
            Err(r) => return r,
        };

        let opt_s = |k, d| optional_str_arg(args, k, d).map(str::to_owned).map_err(|m| self.reply_refusal("filing.ingest", 201, "InvalidTariffField", m, ExitCode::Usage, vec![]));
        let opt_nb = |k, d| optional_nonblank_str_arg(args, k, d).map_err(|m| self.reply_refusal("filing.ingest", 201, "InvalidTariffField", &m, ExitCode::Usage, vec![]));
        let record_kind = match optional_str_arg(args, "record_kind", "fact") {
            Ok(s) => s,
            Err(m) => return self.reply_refusal("filing.ingest", 201, "InvalidRecordKind", m, ExitCode::Usage, vec![]),
        };
        if record_kind == "tariff_doc" {
            let (tariff_id, pipeline_id, section_id, title, body) = match (opt_nb("tariff_id", "trf-1"), opt_nb("pipeline_id", "FERC-001"), opt_nb("section_id", "S1"), opt_s("title", ""), opt_s("body", "")) {
                (Ok(a), Ok(b), Ok(c), Ok(d), Ok(e)) => (a, b, c, d, e),
                (Err(r), ..) | (_, Err(r), ..) | (.., Err(r), _, _) | (.., Err(r), _) | (.., Err(r)) => return r,
            };
            let effective_utc_ns = match args.get("effective_utc_ns") {
                None | Some(JsonValue::Null) => 1_751_328_000_000_000_000,
                Some(JsonValue::Number(s) | JsonValue::String(s)) => match s.parse::<i64>() {
                    Ok(v) => v,
                    Err(_) => return self.reply_refusal("filing.ingest", 201, "InvalidTariffField", "effective_utc_ns must be a signed 64-bit integer.", ExitCode::Usage, vec![]),
                },
                Some(_) => return self.reply_refusal("filing.ingest", 201, "InvalidTariffField", "effective_utc_ns must be a signed 64-bit integer.", ExitCode::Usage, vec![]),
            };
            if body.trim().is_empty() && title.trim().is_empty() { return self.reply_refusal("filing.ingest", 201, "MissingTariffText", "tariff_doc ingest requires non-empty title or body.", ExitCode::Usage, vec![]); }
            let mut doc_map = BTreeMap::from([("tariff_id".into(), JsonValue::string(&tariff_id)), ("pipeline_id".into(), JsonValue::string(&pipeline_id)), ("section_id".into(), JsonValue::string(&section_id)), ("title".into(), JsonValue::string(&title)), ("body".into(), JsonValue::string(&body)), ("effective_utc_ns".into(), JsonValue::Number(effective_utc_ns.to_string()))]);
            let Ok(cas_bytes) = json::encode(&JsonValue::Object(doc_map.clone())) else { return self.reply_refusal("filing.ingest", 201, "InvalidTariffDoc", "cannot encode tariff_doc", ExitCode::Usage, vec![]); };
            let (cas_m, _) = match self.cas.put_bytes(&cas_bytes) { Ok(v) => v, Err(e) => return self.reply_refusal("filing.ingest", 542, "CasWriteFailed", &e.to_string(), ExitCode::Degraded, vec![]) };
            let head = self.ledger.head(ContextId::CellFil);
            let data = BTreeMap::from([("already_prepared".into(), JsonValue::Bool(false)), ("tariff_id".into(), JsonValue::string(&tariff_id)), ("seq".into(), JsonValue::unsigned(head.seq + 1)), ("cas_root".into(), JsonValue::string(cas_m.root.to_hex()))]);
            let outcome_str = json::encode(&JsonValue::Object(data.clone())).map(|b| String::from_utf8_lossy(&b).into_owned()).unwrap_or_default();
            if let Some(ref key) = scoped_key { insert_idem_fields(&mut doc_map, key, &req_digest, &session.principal_id, &tariff_id, Some(&outcome_str)); }
            let Ok(delta_bytes) = json::encode(&JsonValue::Object(doc_map)) else { return self.reply_refusal("filing.ingest", 201, "InvalidTariffDoc", "cannot encode tariff_doc delta", ExitCode::Usage, vec![]); };
            let delta = DeltaRecord { kind: "tariff.doc".into(), lane: "operator".into(), subject: tariff_id.clone(), cas_root: Some(cas_m.root), refs: Vec::new(), payload: delta_bytes };
            let trow = fpline_projection::TariffTextRow { tariff_id: tariff_id.clone(), context: "CELL-FIL".into(), seq: head.seq + 1, pipeline_id, section_id, title, body, effective_utc_ns, source_cas_digest: *cas_m.root.as_bytes() };
            return self.commit_decoded_cell_fil(session, vec![delta], vec![ProjectionEvent::UpsertTariffText(trow)], scoped_key, req_digest, tariff_id.clone(), data, format!("ingested tariff_doc {tariff_id}"));
        }

        #[cfg(feature = "m0")]
        if matches!(record_kind, "etariff_xml" | "dbf" | "bls" | "ecfr_xml") {
            return self.handle_filing_ingest_decoded(session, record_kind, args, scoped_key, req_digest);
        }
        #[cfg(feature = "m0")]
        if record_kind == "xbrl_instance" {
            return self.ingest_xbrl_instance(session, args, scoped_key, req_digest);
        }
        #[cfg(feature = "m0")]
        if record_kind == "cer_csv" {
            return self.ingest_cer_csv(session, args, scoped_key, req_digest);
        }
        #[cfg(feature = "m0")]
        if record_kind == "ecollection_rss" {
            return self.ingest_ecollection_rss(session, args, scoped_key, req_digest);
        }
        #[cfg(feature = "m0")]
        if fpline_filing::witness_codec::is_witness_record_kind(record_kind) {
            return self.ingest_witness_record(session, record_kind, args, scoped_key, req_digest);
        }
        if record_kind != "fact" {
            let msg = if cfg!(feature = "m0") { "record_kind must be fact|tariff_doc|etariff_xml|dbf|bls|ecfr_xml|xbrl_instance|cer_csv|ecollection_rss|admitted_*." } else { "record_kind must be fact|tariff_doc (enable feature 'm0' for decoded filing kinds)." };
            return self.reply_refusal("filing.ingest", 201, "InvalidRecordKind", msg, ExitCode::Usage, vec![]);
        }

        #[cfg(feature = "m0")]
        if let Some(raw_xbrl) = args.get("raw_xbrl").and_then(JsonValue::as_str)
            && let Err(e) = fpline_xbrl::xml::parse_xml(raw_xbrl.as_bytes(), fpline_xbrl::xml::XmlLimits::default())
        {
            return self.reply_refusal("filing.ingest", 201, "InvalidXbrlXml", &format!("fpline-xbrl XML check failed: {e}"), ExitCode::Usage, vec![]);
        }

        let fil_s = |k, d| optional_str_arg(args, k, d).map(str::to_owned).map_err(|m| self.reply_refusal("filing.ingest", 201, "InvalidFilingField", m, ExitCode::Usage, vec![]));
        let (fact_id, company_id, form_kind, schedule, line_code, account, amount_unit) = match (
            fil_s("fact_id", "fact-1"), fil_s("company_id", "FERC-001"), fil_s("form_kind", "FORM-2"),
            fil_s("schedule", "S110"), fil_s("line_code", "L01"), fil_s("account", "101"), fil_s("amount_unit", "USD"),
        ) {
            (Ok(a), Ok(b), Ok(c), Ok(d), Ok(e), Ok(f), Ok(g)) => (a, b, c, d, e, f, g),
            (Err(r), ..) | (_, Err(r), ..) | (_, _, Err(r), ..) | (_, _, _, Err(r), ..) | (.., Err(r), _, _) | (.., Err(r), _) | (.., Err(r)) => return r,
        };
        let report_year_raw = match args.get("report_year") {
            None | Some(JsonValue::Null) => 2025u64,
            Some(v) => match json_u64(v) {
                Some(n) => n,
                None => return self.reply_refusal("filing.ingest", 201, "InvalidReportYear", "report_year must be an unsigned integer.", ExitCode::Usage, vec![]),
            },
        };
        let Ok(report_year) = u32::try_from(report_year_raw) else {
            return self.reply_refusal("filing.ingest", 201, "InvalidReportYear", "report_year exceeds u32 range.", ExitCode::Usage, vec![]);
        };
        let amount_str = match optional_str_arg(args, "amount_mantissa", "0") { Ok(s) => s, Err(_) => return self.reply_refusal("filing.ingest", 101, "InvalidDecimal", "amount_mantissa must be an exact signed i128 integer string.", ExitCode::Usage, vec![]) };
        let Ok(amount_mantissa) = amount_str.parse::<i128>() else {
            return self.reply_refusal("filing.ingest", 101, "InvalidDecimal", "amount_mantissa must be an exact signed i128 integer string.", ExitCode::Usage, vec![]);
        };
        let amount_scale_raw = match args.get("amount_scale") {
            None | Some(JsonValue::Null) => u64::from(DEFAULT_AMOUNT_SCALE),
            Some(v) => match json_u64(v) {
                Some(n) => n,
                None => return self.reply_refusal("filing.ingest", 201, "InvalidAmountScale", "amount_scale must be an unsigned integer.", ExitCode::Usage, vec![]),
            },
        };
        let Ok(amount_scale) = u8::try_from(amount_scale_raw) else {
            return self.reply_refusal("filing.ingest", 201, "InvalidAmountScale", "amount_scale exceeds u8 range.", ExitCode::Usage, vec![]);
        };
        if fact_id.trim().is_empty()
            || company_id.trim().is_empty()
            || form_kind.trim().is_empty()
        {
            return self.reply_refusal("filing.ingest", 201, "InvalidFilingField", "fact_id, company_id, and form_kind must be non-empty.", ExitCode::Usage, vec![]);
        }
        // Validate exact admission scale BEFORE writing CAS or advancing ledger so invalid scales leave zero side effects.
        let check_scale = RegisteredScale::new("amount", DEFAULT_AMOUNT_SCALE)
            .expect("valid default amount scale");
        if let Err(e) = check_scale.encode_exact(amount_mantissa, amount_scale) { return self.reply_refusal("filing.ingest", 101, "ProjectionAdmissionRefused", &e.to_string(), ExitCode::DomainLaw, vec![]); }

        // 1. Store pure canonical source record in CAS (no `_idem_*` leakage); embed
        //    idempotency metadata only in the `CELL-FIL` delta payload for restart recovery.
        let mut source_map = BTreeMap::from([
            ("fact_id".into(), JsonValue::string(&fact_id)),
            ("company_id".into(), JsonValue::string(&company_id)),
            ("form_kind".into(), JsonValue::string(&form_kind)),
            ("report_year".into(), JsonValue::unsigned(u64::from(report_year))),
            ("schedule".into(), JsonValue::string(&schedule)),
            ("line_code".into(), JsonValue::string(&line_code)),
            ("account".into(), JsonValue::string(&account)),
            ("amount_mantissa".into(), JsonValue::string(amount_mantissa.to_string())),
            ("amount_scale".into(), JsonValue::unsigned(u64::from(amount_scale))),
            ("amount_unit".into(), JsonValue::string(&amount_unit)),
            ("submitted_by".into(), JsonValue::string(&session.principal_id)),
        ]);
        let cas_bytes = match json::encode(&JsonValue::Object(source_map.clone())) { Ok(v) => v, Err(e) => return self.reply_refusal("filing.ingest", 201, "InvalidFilingField", &e.to_string(), ExitCode::Usage, vec![]) };
        let (cas_manifest, _) = match self.cas.put_bytes(&cas_bytes) { Ok(v) => v, Err(e) => return self.reply_refusal("filing.ingest", 542, "CasWriteFailed", &e.to_string(), ExitCode::Degraded, vec![]) };

        // 2. Append to `CELL-FIL` via the single `fplined-CELL-FIL` writer region (INV-SUB-08).
        let head = self.ledger.head(ContextId::CellFil);
        let next_seq = head.seq + 1;
        let status_ref_str = format!("fil_{next_seq:08}");
        let prelim_str = json::encode(&JsonValue::Object(BTreeMap::from([("already_prepared".into(), JsonValue::Bool(false)), ("fact_id".into(), JsonValue::string(&fact_id)), ("seq".into(), JsonValue::unsigned(next_seq)), ("cas_blake3".into(), JsonValue::string(cas_manifest.root.to_hex()))]))).map(|b| String::from_utf8_lossy(&b).into_owned()).unwrap_or_default();
        if let Some(ref key) = scoped_key {
            insert_idem_fields(&mut source_map, key, &req_digest, &session.principal_id, &status_ref_str, Some(&prelim_str));
        }
        let delta_bytes = match json::encode(&JsonValue::Object(source_map)) { Ok(v) => v, Err(e) => return self.reply_refusal("filing.ingest", 201, "InvalidFilingField", &e.to_string(), ExitCode::Usage, vec![]) };
        let evidence = TimeEvidence::new(TimeSource::Filing, Instant::from_unix_seconds(1_751_328_000), Some(1)).expect("time evidence");
        let delta = DeltaRecord { subject: fact_id.clone(), kind: "filing.fact".into(), lane: "operator".into(), cas_root: Some(cas_manifest.root), refs: Vec::new(), payload: delta_bytes };
        let witness = HeadWitness { context: ContextId::CellFil, subject: "*".into(), expected_seq: head.seq, expected_digest: head.digest };
        let receipt = match self.append_durable_delta(ContextId::CellFil, "batch-fil", delta, witness, evidence) {
            Ok(r) => r,
            Err(e) => {
                let (code, title, exit) = match e.exit_code() {
                    4 => (542, "WriterDegraded", ExitCode::Degraded), 6 => (561, "StaleWitness", ExitCode::Conflict),
                    3 => (101, "CommitLawRefused", ExitCode::DomainLaw), 7 => (306, "DuplicateWriter", ExitCode::Authorization),
                    9 => (505, "Indeterminate", ExitCode::Indeterminate), _ => (542, "LedgerAppendFailed", ExitCode::Degraded),
                };
                return self.reply_refusal_for(Some(session), Some("CELL-FIL"), "filing.ingest", code, title, &e.to_string(), exit, vec![]);
            }
        };

        // Record in-memory idempotency IMMEDIATELY after authoritative ledger commit
        // so any post-commit failure (projection/anchor/idempotency disk) still prevents
        // duplicate CELL-FIL appends on same-process retry.
        if let Some(ref key) = scoped_key {
            let prelim = JsonValue::Object(BTreeMap::from([("already_prepared".into(), JsonValue::Bool(false)), ("fact_id".into(), JsonValue::string(&fact_id)), ("seq".into(), JsonValue::unsigned(receipt.seq)), ("cas_blake3".into(), JsonValue::string(cas_manifest.root.to_hex())),]));
            let prelim_json = json::encode(&prelim).unwrap_or_default();
            self.idempotency.record_committed_in_memory(StoredIdempotencyRecord {
                key: key.clone(),
                request_digest: req_digest.clone(),
                origin_principal: session.principal_id.clone(),
                status_ref: format!("fil_{:08}", receipt.seq),
                outcome_json: String::from_utf8_lossy(&prelim_json).into_owned(),
            });
        }

        // 3. Project batch into `ProjectionStore` and seal new whole cut.
        let row = FilingFactRow {
            fact_id: fact_id.clone(),
            context: "CELL-FIL".into(),
            seq: receipt.seq,
            company_id,
            form_kind,
            report_year,
            schedule,
            line_code,
            account,
            amount_mantissa,
            amount_scale,
            amount_unit,
            source_cas_digest: *cas_manifest.root.as_bytes(),
            effective_utc_ns: 1_751_328_000_000_000_000,
            decision_utc_ns: 1_751_328_000_000_000_000,
        };
        let proj_batch = ProjectionBatch {
            context: "CELL-FIL".into(),
            seq: receipt.seq,
            batch_digest: *receipt.digest.as_bytes(),
            events: vec![ProjectionEvent::UpsertFilingFact(row)],
        };
        if let Err(e) = self.projection.apply_batch(&proj_batch) {
            self.projection
                .begin_rebuild("projection apply failed after authoritative ledger commit");
            return self.reply_refusal_for(Some(session), Some("CELL-FIL"), "filing.ingest", 541, "ProjectionRebuilding", &e.to_string(), ExitCode::Degraded, vec![]);
        }
        self.batches_projected.push(proj_batch);

        let anchor_id = match self.publish_current_anchor() {
            Ok(id) => id,
            Err(e) => {
                self.projection
                    .begin_rebuild("anchor publish failed after authoritative ledger commit");
                return self.reply_refusal_for(Some(session), Some("CELL-FIL"), "filing.ingest", 505, "Indeterminate", &format!("CELL-FIL committed seq {} but anchor publish failed: {e}", receipt.seq), ExitCode::Indeterminate, vec![]);
            }
        };
        let cut = ProjectionCut::from_heads(anchor_id.clone(), self.projection.high_water_marks());
        let proj_digest = match self.projection.seal_cut(cut) {
            Ok(d) => {
                if !self.projection.is_rebuilding() {
                    let proj_dir = self.data_dir.join("projection");
                    let _ = fs::create_dir_all(&proj_dir);
                    let _ = self.projection.persist_warm_checkpoint(&proj_dir, "snapshot.fproj");
                }
                d
            }
            Err(e) => {
                self.projection.begin_rebuild("projection cut seal failed after authoritative commit");
                return self.reply_refusal_for(Some(session), Some("CELL-FIL"), "filing.ingest", 541, "CutSealFailed", &e.to_string(), ExitCode::Degraded, vec![]);
            }
        };
        if !self.projection.is_rebuilding() {
            self.supervisor.set_projection_ready(receipt.seq);
        }

        let mut data = BTreeMap::new();
        data.insert("already_prepared".into(), JsonValue::Bool(false));
        data.insert("fact_id".into(), JsonValue::string(&fact_id));
        data.insert("seq".into(), JsonValue::unsigned(receipt.seq));
        data.insert("cas_blake3".into(), JsonValue::string(cas_manifest.root.to_hex()));
        data.insert("projection_digest".into(), JsonValue::string(hex_bytes(&proj_digest)));

        if let Some(key) = scoped_key {
            let outcome_json = json::encode(&JsonValue::Object(data.clone())).unwrap_or_default();
            if let Err(e) = self.idempotency.commit(StoredIdempotencyRecord {
                key,
                request_digest: req_digest,
                origin_principal: session.principal_id.clone(),
                status_ref: format!("fil_{:08}", receipt.seq),
                outcome_json: String::from_utf8_lossy(&outcome_json).into_owned(),
            }) {
                // Ledger already committed durably; report 505 Indeterminate (exit 9), never exit 5.
                return self.reply_refusal_for(Some(session), Some("CELL-FIL"), "filing.ingest", 505, "Indeterminate", &format!("ledger committed seq {} but idempotency table persist failed (replay with same key): {e}", receipt.seq), ExitCode::Indeterminate, vec![]);
            }
        }

        self.reply_ok("filing.ingest", Some(anchor_id), data, format!("ingested filing fact {fact_id} at CELL-FIL seq {}", receipt.seq))
    }

    /// Query indexed filing facts from `ProjectionStore` pinned to the active whole cut,
    /// supporting exact 16-byte decimal range bounds, year bounds, and checked `i128` aggregation.
    pub(crate) fn handle_filing_query(&self, session: &VerifiedSession, args: &BTreeMap<String, JsonValue>) -> ServiceReply {
        if let Err(e) = self.sessions.require_role(session, ServiceRoleCap::OperatorRead) { return self.reply_auth_err("filing.query", &e); }
        let form_kind = match optional_opt_str_arg(args, "form_kind") { Ok(v) => v, Err(msg) => return self.reply_refusal("filing.query", 201, "InvalidFilter", msg, ExitCode::Usage, vec![]) };
        let company_id = match optional_opt_str_arg(args, "company_id") { Ok(v) => v, Err(msg) => return self.reply_refusal("filing.query", 201, "InvalidFilter", msg, ExitCode::Usage, vec![]) };
        let report_year_min = match optional_u32_arg(args, "report_year_min") { Ok(v) => v, Err(msg) => return self.reply_refusal("filing.query", 201, "InvalidFilter", msg, ExitCode::Usage, vec![]) };
        let report_year_max = match optional_u32_arg(args, "report_year_max") { Ok(v) => v, Err(msg) => return self.reply_refusal("filing.query", 201, "InvalidFilter", msg, ExitCode::Usage, vec![]) };
        let min_amount = match parse_optional_decimal_bound(args, "min_amount_mantissa", "min_amount_scale") { Ok(v) => v, Err(msg) => return self.reply_refusal("filing.query", 201, "InvalidAmountBound", &msg, ExitCode::Usage, vec![]) };
        let max_amount = match parse_optional_decimal_bound(args, "max_amount_mantissa", "max_amount_scale") { Ok(v) => v, Err(msg) => return self.reply_refusal("filing.query", 201, "InvalidAmountBound", &msg, ExitCode::Usage, vec![]) };
        let allow_older_cut = match optional_bool_arg(args, "allow_older_cut", false) { Ok(v) => v, Err(msg) => return self.reply_refusal("filing.query", 201, "InvalidFilter", msg, ExitCode::Usage, vec![]) };
        let want_aggregate = match optional_bool_arg(args, "aggregate", false) { Ok(v) => v, Err(msg) => return self.reply_refusal("filing.query", 201, "InvalidFilter", msg, ExitCode::Usage, vec![]) };
        let query = FilingQuery {
            form_kind,
            company_id,
            report_year_min,
            report_year_max,
            min_amount,
            max_amount,
            allow_older_cut,
            required_cut: None,
        };

        let ans = match self.projection.query_filing_facts(&query) {
            Ok(a) => a,
            Err(e) => {
                let (code, exit) = match e.refusal_code() {
                    Some("FPLINE-REF-540") => (540, ExitCode::Degraded),
                    Some("FPLINE-REF-541") => (541, ExitCode::Degraded),
                    Some("FPLINE-REF-101") => (101, ExitCode::DomainLaw),
                    _ => (542, ExitCode::Degraded),
                };
                return self.reply_refusal("filing.query", code, "ProjectionUnavailable", &e.to_string(), exit, vec![]);
            }
        };

        let rows: Vec<JsonValue> = ans
            .value
            .iter()
            .map(|r| {
                JsonValue::Object(BTreeMap::from([
                    ("fact_id".into(), JsonValue::string(&r.fact_id)),
                    ("company_id".into(), JsonValue::string(&r.company_id)),
                    ("form_kind".into(), JsonValue::string(&r.form_kind)),
                    ("report_year".into(), JsonValue::unsigned(u64::from(r.report_year))),
                    ("schedule".into(), JsonValue::string(&r.schedule)),
                    ("line_code".into(), JsonValue::string(&r.line_code)),
                    ("account".into(), JsonValue::string(&r.account)),
                    ("amount_mantissa".into(), JsonValue::string(r.amount_mantissa.to_string())),
                    ("amount_scale".into(), JsonValue::unsigned(u64::from(r.amount_scale))),
                    ("amount_unit".into(), JsonValue::string(&r.amount_unit)),
                ]))
            })
            .collect();
        let mut data = BTreeMap::new();
        data.insert("rows".into(), JsonValue::Array(rows));
        if want_aggregate {
            match self.projection.aggregate_filing_amounts(&query) {
                Ok(agg_ans) => {
                    let a = agg_ans.value;
                    data.insert(
                        "aggregate".into(),
                        JsonValue::Object(BTreeMap::from([
                            ("count".into(), JsonValue::unsigned(a.count)),
                            ("scale".into(), JsonValue::unsigned(u64::from(a.scale))),
                            ("sum_mantissa".into(), JsonValue::string(a.sum_mantissa.to_string())),
                            (
                                "mean_quotient_mantissa".into(),
                                JsonValue::string(a.mean_quotient_mantissa.to_string()),
                            ),
                            (
                                "mean_remainder".into(),
                                JsonValue::string(a.mean_remainder.to_string()),
                            ),
                            ("min_mantissa".into(), JsonValue::string(a.min_mantissa.to_string())),
                            ("max_mantissa".into(), JsonValue::string(a.max_mantissa.to_string())),
                        ])),
                    );
                }
                Err(_) if ans.value.is_empty() => {
                    data.insert("aggregate".into(), JsonValue::Null);
                }
                Err(e) => {
                    return self.reply_refusal("filing.query", 101, "AggregateFailed", &e.to_string(), ExitCode::DomainLaw, vec![]);
                }
            }
        }
        data.insert("projection_backend".into(), JsonValue::string(ans.backend.as_str()));
        data.insert("projection_digest".into(), JsonValue::string(hex_bytes(&ans.projection_digest)));
        self.reply_ok("filing.query", Some(ans.anchor.anchor_id), data, format!("filing query returned {} row(s)", ans.value.len()))
    }

    /// Tariff full-text search + unified wording lint check (`BD-019`).
    pub(crate) fn handle_tariff_search(&self, session: &VerifiedSession, args: &BTreeMap<String, JsonValue>) -> ServiceReply {
        if let Err(e) = self.sessions.require_role(session, ServiceRoleCap::PublicRead) { return self.reply_auth_err("tariff.search", &e); }
        let q = match optional_str_arg(args, "query", "") { Ok(s) => s, Err(m) => return self.reply_refusal("tariff.search", 201, "InvalidQuery", m, ExitCode::Usage, vec![]) };
        if let Some(ref lint) = self.wording
            && let Some(draft_note) = args.get("draft_note").and_then(JsonValue::as_str)
        {
            let verdict = lint.check_text(RenderContext::Ratebase, draft_note);
            if !verdict.passed {
                let first = &verdict.findings[0];
                return self.reply_refusal("tariff.search", first.refusal_code, if first.refusal_code == 307 { "FlagAssertion" } else { "BannedWording" }, &first.replacement, ExitCode::Authorization, vec![first.rule_id.clone()]);
            }
        }
        let ans = match self.projection.search_tariffs(q, None, false) {
            Ok(a) => a,
            Err(e) => {
                let code = match e.refusal_code() {
                    Some("FPLINE-REF-540") => 540,
                    Some("FPLINE-REF-541") => 541,
                    _ => 542,
                };
                return self.reply_refusal("tariff.search", code, "ProjectionUnavailable", &e.to_string(), ExitCode::Degraded, vec![]);
            }
        };
        let rows: Vec<JsonValue> = ans
            .value
            .iter()
            .map(|r: &TariffTextRow| {
                JsonValue::Object(BTreeMap::from([("tariff_id".into(), JsonValue::string(&r.tariff_id)), ("pipeline_id".into(), JsonValue::string(&r.pipeline_id)), ("section_id".into(), JsonValue::string(&r.section_id)), ("title".into(), JsonValue::string(&r.title)),]))
            })
            .collect();
        let mut data = BTreeMap::new();
        data.insert("rows".into(), JsonValue::Array(rows));
        self.reply_ok("tariff.search", Some(ans.anchor.anchor_id), data, format!("tariff search returned {} row(s)", ans.value.len()))
    }

    /// Exact FERC 18 CFR 342.3 oil-index ceiling calculation wired directly to `fpline-tariff::ceiling::next`.
    #[cfg(feature = "m0")]
    pub(crate) fn handle_tariff_ceiling(&self, session: &VerifiedSession, args: &BTreeMap<String, JsonValue>) -> ServiceReply {
        if let Err(e) = self.sessions.require_role(session, ServiceRoleCap::OperatorRead) { return self.reply_auth_err("tariff.ceiling", &e); }
        if args.get("movement_id").is_some_and(|v| !matches!(v, JsonValue::Null))
            || args.get("rollover_id").is_some_and(|v| !matches!(v, JsonValue::Null))
        {
            return self.handle_tariff_admitted(session, args);
        }
        let prior_units = match args
            .get("prior_units")
            .and_then(JsonValue::as_str)
            .and_then(|s| s.parse::<i128>().ok())
        {
            Some(v) => v,
            None => {
                return self.reply_refusal("tariff.ceiling", 201, "MissingPriorUnits", "tariff ceiling requires --prior-units <i128 hundredths-of-cent per bbl>.", ExitCode::Usage, vec![]);
            }
        };
        let Some(mult_millionths) = args.get("multiplier_millionths").and_then(JsonValue::as_str).and_then(|s| s.parse::<i128>().ok()) else {
            return self.reply_refusal("tariff.ceiling", 201, "MissingMultiplier", "tariff ceiling requires --multiplier-millionths <i128 six-decimal notice factor>.", ExitCode::Usage, vec![]);
        };
        let source_ref = match optional_str_arg(args, "source_ref", "supplied:notice") { Ok(s) => s, Err(m) => return self.reply_refusal("tariff.ceiling", 201, "InvalidSourceRef", m, ExitCode::Usage, vec![]) };
        let basis_citation = format!("{source_ref}:basis");
        let Ok(basis_id) = fpline_units::BasisId::new("BASE-BBL-60F-GSV") else { return self.reply_refusal("tariff.ceiling", 180, "BasisError", "Failed to construct canonical barrel basis.", ExitCode::DomainLaw, vec![]); };
        let Ok(basis_src) = fpline_units::Source::new(&basis_citation, hash(basis_citation.as_bytes())) else { return self.reply_refusal("tariff.ceiling", 180, "BasisSourceError", "Invalid basis source citation.", ExitCode::Usage, vec![]); };
        let Ok(basis_row) = fpline_money::BasisRow::new(basis_id, fpline_money::Unit::Barrel, fpline_money::BasisDefinition::Liquid(fpline_money::LiqBasis::Gsv60F), basis_src) else { return self.reply_refusal("tariff.ceiling", 180, "BasisMismatch", "Invalid liquid barrel basis row.", ExitCode::DomainLaw, vec![]); };
        let price = match fpline_money::Price::new(fpline_money::Ccy::Usd, prior_units, fpline_tariff::ceiling::CEILING_SCALE, fpline_units::KindAndBasis { kind: "liq_volume", basis: basis_row.id().clone() }) {
            Ok(p) => p,
            Err(e) => return self.reply_refusal("tariff.ceiling", 182, "InvalidPrice", &e.to_string(), ExitCode::DomainLaw, vec![]),
        };
        let ceiling_cents = match fpline_tariff::CeilingCents::from_price(price, basis_row) { Ok(v) => v, Err(e) => return self.reply_refusal("tariff.ceiling", e.refusal_code().unwrap_or(180), "InvalidCeilingOperand", &e.to_string(), ExitCode::DomainLaw, vec![]) };
        let Ok(prior_src) = fpline_tariff::SourceIdentity::new(format!("{source_ref}:prior"), hash(source_ref.as_bytes())) else { return self.reply_refusal("tariff.ceiling", 201, "InvalidSourceRef", "Invalid prior ceiling source reference.", ExitCode::Usage, vec![]); };
        let Ok(notice_src) = fpline_tariff::SourceIdentity::new(format!("{source_ref}:notice"), hash(source_ref.as_bytes())) else { return self.reply_refusal("tariff.ceiling", 201, "InvalidSourceRef", "Invalid notice source reference.", ExitCode::Usage, vec![]); };
        let prior_op = fpline_tariff::CeilingOperand::new(ceiling_cents, prior_src);
        let notice = match fpline_tariff::NoticeMultiplier::from_decimal(mult_millionths, fpline_tariff::ceiling::NOTICE_SCALE, notice_src) {
            Ok(n) => n,
            Err(e) => return self.reply_refusal("tariff.ceiling", 201, "InvalidNoticeMultiplier", &e.to_string(), ExitCode::Usage, vec![]),
        };
        let rules = fpline_tariff::CeilingRules::v1();
        let outcome = match fpline_tariff::ceiling::next(&prior_op, &notice, &rules) { Ok(v) => v, Err(e) => return self.reply_refusal("tariff.ceiling", e.refusal_code().unwrap_or(180), "CeilingCalcFailed", &e.to_string(), ExitCode::DomainLaw, vec![]) };
        let mut data = BTreeMap::from([
            ("rules_version".into(), JsonValue::string(outcome.rules().rules_version())), ("rounding_id".into(), JsonValue::string(outcome.rules().rounding_id())),
            ("scale".into(), JsonValue::unsigned(u64::from(fpline_tariff::ceiling::CEILING_SCALE))), ("unit".into(), JsonValue::string("USD/bbl")),
            ("basis".into(), JsonValue::string("BASE-BBL-60F-GSV")), ("rounding_tie".into(), JsonValue::Bool(outcome.rounding_tie())),
            ("lower_units".into(), JsonValue::string(outcome.lower().units().to_string())), ("upper_units".into(), JsonValue::string(outcome.upper().units().to_string())),
            ("single_units".into(), outcome.single_value().map_or(JsonValue::Null, |s| JsonValue::string(s.units().to_string()))),
            ("fingerprint".into(), JsonValue::string(outcome.fingerprint().to_hex())),
        ]);
        if let Some(raw_year) = args.get("index_year").filter(|v| !matches!(v, JsonValue::Null)) {
            let Some(year) = (match raw_year {
                JsonValue::Number(s) | JsonValue::String(s) if !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit()) && !(s.len() > 1 && s.starts_with('0')) => s.parse::<i32>().ok(),
                _ => None,
            }) else {
                return self.reply_refusal("tariff.ceiling", 201, "InvalidIndexPeriod", "--index-year must be an integer calendar year.", ExitCode::Usage, vec![]);
            };
            let offset = match args.get("utc_offset_seconds") {
                None | Some(JsonValue::Null) => 0i32,
                Some(JsonValue::Number(s)) | Some(JsonValue::String(s)) => match s.parse::<i32>() {
                    Ok(v) => v,
                    Err(_) => return self.reply_refusal("tariff.ceiling", 201, "InvalidIndexPeriod", "--utc-offset-seconds must be a signed 32-bit integer.", ExitCode::Usage, vec![]),
                },
                _ => return self.reply_refusal("tariff.ceiling", 201, "InvalidIndexPeriod", "--utc-offset-seconds must be a signed 32-bit integer.", ExitCode::Usage, vec![]),
            };
            let period = match fpline_tariff::movement::index_period(year, offset) {
                Ok(p) => p,
                Err(e) => return self.reply_refusal("tariff.ceiling", 201, "InvalidIndexPeriod", &e.to_string(), ExitCode::Usage, vec![]),
            };
            data.insert("index_year".into(), JsonValue::Number(year.to_string()));
            data.insert("utc_offset_seconds".into(), JsonValue::Number(offset.to_string()));
            data.insert("index_period_start_unix".into(), JsonValue::Number(period.start().unix_seconds().to_string()));
            data.insert("index_period_end_unix".into(), JsonValue::Number(period.end().unix_seconds().to_string()));
        } else if args.get("utc_offset_seconds").is_some_and(|v| !matches!(v, JsonValue::Null)) {
            return self.reply_refusal("tariff.ceiling", 201, "InvalidIndexPeriod", "--utc-offset-seconds requires --index-year.", ExitCode::Usage, vec![]);
        }
        let anchor = self.latest_anchor_id.clone();
        self.reply_ok("tariff.ceiling", anchor, data, format!("oil-index ceiling: lower={} upper={} tie={}", outcome.lower().units(), outcome.upper().units(), outcome.rounding_tie()))
    }

    /// Return the authenticated caller's bound session principal metadata without exposing tokens (`BD-034`).
    pub(crate) fn handle_principal_show(&self, session: &VerifiedSession) -> ServiceReply {
        let roles: Vec<JsonValue> = session.roles.iter().map(|r| JsonValue::string(r.as_str())).collect();
        let engine = if cfg!(feature = "m0") { "session-authority+fpline-authz" } else { "session-authority" };
        let data = BTreeMap::from([
            ("principal_id".into(), JsonValue::string(&session.principal_id)),
            ("credential_id".into(), JsonValue::string(&session.credential_id)),
            ("world".into(), JsonValue::string(session.world.to_string())),
            ("policy_epoch".into(), JsonValue::unsigned(session.policy_epoch)),
            ("audience".into(), JsonValue::string(&session.audience)),
            ("surface".into(), JsonValue::string(session.surface.as_str())),
            ("bound_uid".into(), JsonValue::unsigned(u64::from(session.bound_uid))),
            ("roles".into(), JsonValue::Array(roles)),
            ("authz_engine".into(), JsonValue::string(engine)),
        ]);
        let anchor = self.latest_anchor_id.clone();
        self.reply_ok("principal.show", anchor, data, format!("principal {} in {}", session.principal_id, session.world))
    }

    /// Authorized `cert.show` lookup (BD-045 / BD-046 PR2).
    pub(crate) fn handle_cert_show(&self, session: &VerifiedSession, args: &BTreeMap<String, JsonValue>) -> ServiceReply {
        if let Err(e) = self.sessions.require_role(session, ServiceRoleCap::CertRead) { return self.reply_auth_err("cert.show", &e); }
        let Some(cert_id) = args.get("cert_id").and_then(JsonValue::as_str) else { return self.reply_refusal("cert.show", 201, "MissingCertId", "cert show requires --cert-id <cert_...>.", ExitCode::Usage, vec![]); };
        let Some(cert) = self.certificates.get(cert_id) else { return self.reply_refusal("cert.show", 201, "CertNotFound", "Requested certificate does not exist.", ExitCode::DomainLaw, vec![]); };
        let mut data = BTreeMap::new();
        data.insert("cert_id".into(), JsonValue::string(&cert.cert_id));
        data.insert("subject".into(), JsonValue::string(&cert.subject));
        data.insert("gate_id".into(), JsonValue::string(&cert.gate_id));
        data.insert("digest".into(), JsonValue::string(&cert.digest_hex));
        data.insert("durability_claim".into(), JsonValue::string(&cert.durability_claim));
        self.reply_ok("cert.show", Some(cert.anchor_id.clone()), data, format!("cert {} ({})", cert.cert_id, cert.gate_id))
    }

    fn erb_registry_epochs(&self) -> BTreeMap<String, u64> {
        let ep = self.sessions.policy_epoch().max(1);
        BTreeMap::from([("gates.toml".into(), ep), ("refusals.toml".into(), ep), ("replay_classes.toml".into(), ep), ("verbs.toml".into(), ep),])
    }

    fn handle_replay_bundle_prepare(&mut self, session: &VerifiedSession, args: &BTreeMap<String, JsonValue>, idem_key: Option<&str>) -> ServiceReply {
        let verb = "replay.bundle.prepare";
        if let Err(e) = self.sessions.require_role(session, ServiceRoleCap::OperatorRead) { return self.reply_auth_err(verb, &e); }
        let (_ck, scoped_key, req_digest) =
            match self.begin_keyed_write(session, None, verb, "erb", "erb_id", args, idem_key) {
                Ok(v) => v,
                Err(reply) => return reply,
            };
        let Some(anchor_id) = args.get("anchor").and_then(JsonValue::as_str).map(str::trim).filter(|s| !s.is_empty()) else { return self.reply_refusal(verb, 201, "MissingAnchor", "replay bundle prepare requires --anchor <anc_>.", ExitCode::Usage, vec![]); };
        if !self.anchors.contains_key(anchor_id) { return self.reply_refusal(verb, 201, "UnsealedAnchor", "Anchor is not a published sealed cut.", ExitCode::DomainLaw, vec![]); }
        let Some(anchor) = self.anchor_at(anchor_id).cloned() else { return self.reply_refusal(verb, 561, "StaleAnchor", "Anchor was retired by repair or superseded.", ExitCode::Conflict, vec![]); };
        if self.latest_anchor_id.as_deref().is_some_and(|latest| latest != anchor_id) { return self.reply_refusal(verb, 561, "StaleAnchor", "Anchor is behind the current sealed cut.", ExitCode::Conflict, vec![]); }
        let class_s = match optional_str_arg(args, "class", "decode") { Ok(s) => s, Err(m) => return self.reply_refusal(verb, 201, "InvalidReplayClass", m, ExitCode::Usage, vec![]) };
        let requested_class = match class_s {
            "integrity" => fpline_formats::erb::ReplayClass::Integrity,
            "decode" => fpline_formats::erb::ReplayClass::Decode,
            "reproduce" => fpline_formats::erb::ReplayClass::Reproduce,
            "reexecute" => fpline_formats::erb::ReplayClass::Reexecute,
            _ => return self.reply_refusal(verb, 201, "InvalidReplayClass", "class must be integrity|decode|reproduce|reexecute.", ExitCode::Usage, vec![]),
        };
        let dest_domain = match optional_str_arg(args, "destination_domain", "backup-domain") { Ok(s) => s.to_owned(), Err(m) => return self.reply_refusal(verb, 201, "InvalidDomain", m, ExitCode::Usage, vec![]) };
        let include_vault = match optional_bool_arg(args, "include_blinding_vault", false) { Ok(b) => b, Err(m) => return self.reply_refusal(verb, 201, "InvalidFlag", m, ExitCode::Usage, vec![]) };
        let epochs = self.erb_registry_epochs();
        let prepared = match fpline_ledger::recovery::prepare_recovery_bundle(
            &self.data_dir,
            fpline_ledger::recovery::PrepareBundleInput {
                anchor_id: anchor.anchor_id.clone(),
                anchor_digest: *anchor.digest().as_bytes(),
                world_id: self.sessions.active_world().to_string(),
                requested_class,
                stack_lock_digest: *self.stack_lock_digest.as_bytes(),
                registry_epochs: epochs.clone(),
                failure_domain_id: dest_domain.clone(),
                include_blinding_vault: include_vault,
                absence_list: Vec::new(),
                extra_lanes: BTreeSet::new(),
            },
        ) {
            Ok(p) => p,
            Err(e) => return self.reply_refusal(verb, 201, "ErbPrepareFailed", &e.to_string(), ExitCode::DomainLaw, vec![]),
        };
        let mut data = erb_manifest_json(&prepared.erb_id, &prepared.bundle_digest_hex, &prepared.bundle);
        data.insert("already_prepared".into(), JsonValue::Bool(false));
        if let Some(dest_dir) = args.get("destination").and_then(JsonValue::as_str).map(str::trim).filter(|s| !s.is_empty()) {
            let live_vers = BTreeSet::from([1u16, 2u16]);
            match fpline_ledger::recovery::backup_bundle_to_domain(
                &self.data_dir,
                &prepared,
                Path::new(dest_dir),
                "primary-host",
                &dest_domain,
                &live_vers,
                &epochs,
            ) {
                Ok(rep) => {
                    let verified = rep.separate_failure_domain
                        && !matches!(
                            rep.class_statuses.get(&fpline_formats::erb::ReplayClass::Integrity),
                            Some(fpline_formats::erb::ReplayClassStatus::NotMet { .. })
                        );
                    data.insert("backup_verified".into(), JsonValue::Bool(verified));
                    data.insert("backup_report".into(), erb_report_json(&rep));
                }
                Err(e) => return self.reply_refusal(verb, 201, "BackupVerificationFailed", &e.to_string(), ExitCode::DomainLaw, vec![]),
            }
        }
        let outcome_bytes = json::encode(&JsonValue::Object(data.clone())).unwrap_or_default();
        self.idempotency.record_committed_in_memory(StoredIdempotencyRecord {
            key: scoped_key,
            request_digest: req_digest,
            origin_principal: session.principal_id.clone(),
            status_ref: prepared.erb_id.clone(),
            outcome_json: String::from_utf8_lossy(&outcome_bytes).into_owned(),
        });
        if let Err(e) = self.idempotency.persist() { return self.reply_refusal_for(Some(session), None, verb, 505, "Indeterminate", &format!("ERB {} sealed on disk but idempotency persist failed (replay with same key): {e}", prepared.erb_id), ExitCode::Indeterminate, vec![]); }
        self.reply_ok(verb, Some(anchor.anchor_id), data, format!("prepared {} ({})", prepared.erb_id, requested_class.as_str()))
    }

    fn handle_replay_bundle_show(&self, session: &VerifiedSession, args: &BTreeMap<String, JsonValue>) -> ServiceReply {
        let verb = "replay.bundle.show";
        if let Err(e) = self.sessions.require_role(session, ServiceRoleCap::OperatorRead) { return self.reply_auth_err(verb, &e); }
        let Some(needle) = args.get("erb_id").or_else(|| args.get("digest")).and_then(JsonValue::as_str).map(str::trim).filter(|s| !s.is_empty()) else { return self.reply_refusal(verb, 201, "MissingErbId", "replay bundle show requires <erb_id|digest>.", ExitCode::Usage, vec![]); };
        let loaded = match fpline_ledger::recovery::load_bundle_by_id_or_digest(&self.data_dir, needle) { Ok(v) => v, Err(e) => return self.reply_refusal(verb, 201, "BundleNotFound", &e.to_string(), ExitCode::DomainLaw, vec![]) };
        if loaded.bundle.world_id != session.world.to_string() { return self.reply_refusal_for(Some(session), None, verb, 305, "WorldMismatch", "ERB bundle belongs to a different world than the caller session.", ExitCode::Authorization, vec![]); }
        let data = erb_manifest_json(&loaded.erb_id, &loaded.bundle_digest_hex, &loaded.bundle);
        self.reply_ok(verb, Some(loaded.bundle.anchor_id), data, format!("erb {}", loaded.erb_id))
    }

    fn handle_replay_bundle_verify(&self, session: &VerifiedSession, args: &BTreeMap<String, JsonValue>) -> ServiceReply {
        let verb = "replay.bundle.verify";
        if let Err(e) = self.sessions.require_role(session, ServiceRoleCap::OperatorRead) { return self.reply_auth_err(verb, &e); }
        let Some(needle) = args.get("erb_id").or_else(|| args.get("digest")).and_then(JsonValue::as_str).map(str::trim).filter(|s| !s.is_empty()) else { return self.reply_refusal(verb, 201, "MissingErbId", "replay bundle verify requires <erb_id|digest>.", ExitCode::Usage, vec![]); };
        let dest_opt = match optional_opt_str_arg(args, "destination") { Ok(v) => v, Err(m) => return self.reply_refusal(verb, 201, "InvalidDestination", m, ExitCode::Usage, vec![]) };
        let dest_dir = dest_opt.map(PathBuf::from).unwrap_or_else(|| self.data_dir.clone());
        let loaded = match fpline_ledger::recovery::load_bundle_by_id_or_digest(&dest_dir, needle)
            .or_else(|_| fpline_ledger::recovery::load_bundle_by_id_or_digest(&self.data_dir, needle))
        {
            Ok(v) => v,
            Err(e) => return self.reply_refusal(verb, 201, "BundleNotFound", &e.to_string(), ExitCode::DomainLaw, vec![]),
        };
        if loaded.bundle.world_id != session.world.to_string() { return self.reply_refusal_for(Some(session), None, verb, 305, "WorldMismatch", "ERB bundle belongs to a different world than the caller session.", ExitCode::Authorization, vec![]); }
        let same_dir = fpline_ledger::recovery::paths_overlap(&dest_dir, &self.data_dir).unwrap_or(true);
        let dest_dom_opt = match optional_opt_str_arg(args, "destination_domain") { Ok(v) => v, Err(m) => return self.reply_refusal(verb, 201, "InvalidDomain", m, ExitCode::Usage, vec![]) };
        let dest_domain = if same_dir {
            "primary-host"
        } else {
            dest_dom_opt.as_deref().unwrap_or(&loaded.bundle.failure_domain_id)
        };
        let live_vers = BTreeSet::from([1u16, 2u16]);
        let epochs = self.erb_registry_epochs();
        match fpline_ledger::recovery::verify_bundle_at_destination(
            &dest_dir,
            &loaded.frame_bytes,
            "primary-host",
            dest_domain,
            &live_vers,
            &epochs,
            false,
            0,
        ) {
            Ok(rep) => {
                let mut data = BTreeMap::new();
                data.insert("report".into(), erb_report_json(&rep));
                self.reply_ok(verb, Some(loaded.bundle.anchor_id), data, format!("verified {}", loaded.erb_id))
            }
            Err(e) => self.reply_refusal(verb, 201, "ErbVerifyFailed", &e.to_string(), ExitCode::DomainLaw, vec![]),
        }
    }

    fn handle_replay_restore_run(&mut self, session: &VerifiedSession, args: &BTreeMap<String, JsonValue>, idem_key: Option<&str>) -> ServiceReply {
        let verb = "replay.restore.run";
        // Authorize FIRST (§44.4): admin + interactive human only (refuses 309 MintSurface for MCP/agent/non-interactive).
        if let Err(e) = self.sessions.require_role(session, ServiceRoleCap::RepairAdmin) { return self.reply_auth_err(verb, &e); }
        if let Err(e) = self.sessions.require_interactive_human(session) { return self.reply_auth_err(verb, &e); }
        let (scoped_key, req_digest) = match self.begin_optional_keyed_write(session, verb, None, args, idem_key, "Idempotency key already committed with a different replay.restore.run payload.", "replay restore") { Ok(v) => v, Err(r) => return r };
        let Some(digest) = args.get("digest").or_else(|| args.get("erb_id")).and_then(JsonValue::as_str).map(str::trim).filter(|s| !s.is_empty()) else { return self.reply_refusal(verb, 201, "MissingDigest", "replay restore run requires --digest <erb-digest|erb_>.", ExitCode::Usage, vec![]); };
        let Some(target) = args.get("target").and_then(JsonValue::as_str).map(str::trim).filter(|s| !s.is_empty()) else { return self.reply_refusal(verb, 201, "MissingTarget", "replay restore run requires --target <empty-dir>.", ExitCode::Usage, vec![]); };
        let src_opt = match optional_opt_str_arg(args, "source_dir") { Ok(v) => v, Err(m) => return self.reply_refusal(verb, 201, "InvalidSourceDir", m, ExitCode::Usage, vec![]) };
        let source_dir = src_opt.map(PathBuf::from).unwrap_or_else(|| self.data_dir.clone());
        let loaded = match fpline_ledger::recovery::load_bundle_by_id_or_digest(&source_dir, digest) { Ok(v) => v, Err(e) => return self.reply_refusal(verb, 201, "BundleNotFound", &e.to_string(), ExitCode::DomainLaw, vec![]) };
        if loaded.bundle.world_id != session.world.to_string() { return self.reply_refusal_for(Some(session), None, verb, 305, "WorldMismatch", &format!("ERB '{}' belongs to world '{}', not active world '{}'.", loaded.erb_id, loaded.bundle.world_id, session.world), ExitCode::Authorization, vec![]); }
        let expected_hex = if digest.starts_with("erb_") { None } else { Some(digest) };
        let dest_domain = match optional_str_arg(args, "destination_domain", "recovery-host") { Ok(s) => s, Err(m) => return self.reply_refusal(verb, 201, "InvalidDomain", m, ExitCode::Usage, vec![]) };
        let live_vers = BTreeSet::from([1u16, 2u16]);
        let epochs = self.erb_registry_epochs();
        let world = self.sessions.active_world().clone();
        let secret = self.lane_secret;
        match fpline_ledger::recovery::restore_bundle_to_empty_host(
            &source_dir,
            &loaded.frame_bytes,
            expected_hex,
            Path::new(target),
            "primary-host",
            dest_domain,
            &live_vers,
            &epochs,
            |restored_dir| {
                let rebuilt = ServiceNode::open(ProcessRole::Daemon, restored_dir, world, secret, None)?;
                let expected_anc = &loaded.bundle.anchor_id;
                let has_anchor = rebuilt.anchor_at(expected_anc)
                    .is_some_and(|a| *a.digest().as_bytes() == loaded.bundle.anchor_digest);
                if !has_anchor && !rebuilt.anchors.is_empty() {
                    return Err(format!("restored anchor digest mismatch for {expected_anc}"));
                }
                let _ = rebuilt.projection.canonical_digest().map_err(|e| e.to_string())?;
                Ok(true)
            },
        ) {
            Ok(rep) => {
                let mut data = BTreeMap::new();
                data.insert("already_prepared".into(), JsonValue::Bool(false));
                data.insert("report".into(), erb_report_json(&rep));
                if let Some(key) = scoped_key {
                    let outcome_bytes = json::encode(&JsonValue::Object(data.clone())).unwrap_or_default();
                    self.idempotency.record_committed_in_memory(StoredIdempotencyRecord {
                        key,
                        request_digest: req_digest,
                        origin_principal: session.principal_id.clone(),
                        status_ref: loaded.erb_id.clone(),
                        outcome_json: String::from_utf8_lossy(&outcome_bytes).into_owned(),
                    });
                    if let Err(e) = self.idempotency.persist() { return self.reply_refusal_for(Some(session), None, verb, 505, "Indeterminate", &format!("restore {} succeeded on target but idempotency persist failed (replay with same key): {e}", loaded.erb_id), ExitCode::Indeterminate, vec![]); }
                }
                self.reply_ok(verb, Some(loaded.bundle.anchor_id), data, format!("restored {} to {target}", loaded.erb_id))
            }
            Err(e) => self.reply_refusal(verb, 201, "RestoreFailed", &e.to_string(), ExitCode::DomainLaw, vec![]),
        }
    }

    /// Export F1 Public-lane snapshot so `fpline` can serve stale public metadata when `fplined` is down (§39.11 F1).
    fn handle_export_public_snapshot(&self, session: &VerifiedSession) -> ServiceReply {
        if let Err(e) = self.sessions.require_role(session, ServiceRoleCap::OperatorRead) { return self.reply_auth_err("snapshot.export_public", &e); }
        let anchor_id = self.latest_anchor_id.clone().unwrap_or_else(|| "anc_0000000000000000".to_owned());
        let snap = JsonValue::Object(BTreeMap::from([("anchor".into(), JsonValue::string(&anchor_id)), ("lane".into(), JsonValue::string("public")), ("stale".into(), JsonValue::Bool(true)), ("projection_backend".into(), JsonValue::string(self.projection.backend_kind().as_str()))]));
        let bytes = json::encode(&snap).unwrap_or_default();
        let digest = hash(&bytes);
        let mut osfs = OsDurableFs::default();
        if let Err(e) = publish_durable_with_fs(&mut osfs, &self.data_dir, "public-snapshot.json", &bytes, IntegrityCheck::Blake3(digest), DurabilityClass::Checkpoint, false) { return self.reply_refusal("snapshot.export_public", 542, "SnapshotWriteFailed", &e.to_string(), ExitCode::Degraded, vec![]); }
        let path = self.data_dir.join("public-snapshot.json");
        let data = BTreeMap::from([("snapshot_path".into(), JsonValue::string(path.display().to_string())), ("snapshot_blake3".into(), JsonValue::string(digest.to_hex()))]);
        self.reply_ok("snapshot.export_public", Some(anchor_id), data, format!("exported F1 public snapshot to {}", path.display()))
    }

    pub(crate) fn handle_stack_verify(&self, session: &VerifiedSession, args: &BTreeMap<String, JsonValue>) -> ServiceReply {
        if let Err(e) = self.sessions.require_role(session, ServiceRoleCap::PublicRead) { return self.reply_auth_err("stack.verify", &e); }
        let expected = match args.get("expected_digest") {
            None | Some(JsonValue::Null) => None,
            Some(JsonValue::String(s)) => match Digest::parse_hex(s.trim()) {
                Ok(d) if d.as_bytes() != &[0u8; 32] => Some(d),
                _ => return self.reply_refusal("stack.verify", 201, "InvalidExpectedDigest", "expected_digest must be a non-zero 64-hex BLAKE3 digest.", ExitCode::Usage, vec![]),
            },
            Some(_) => return self.reply_refusal("stack.verify", 201, "InvalidExpectedDigest", "expected_digest must be a 64-hex string.", ExitCode::Usage, vec![]),
        };
        let actual = hash(STACK_LOCK_BYTES);
        if actual != self.stack_lock_digest || expected.is_some_and(|e| e != actual) { return self.reply_refusal("stack.verify", 614, "ReplayMismatch", "embedded franken-stack.lock digest disagrees with pinned expected_digest.", ExitCode::Authorization, vec![]); }
        let mut data = BTreeMap::from([
            ("verified".into(), JsonValue::Bool(true)),
            ("stack_lock_digest".into(), JsonValue::string(actual.to_hex())),
            ("stack_lock_bytes".into(), JsonValue::unsigned(STACK_LOCK_BYTES.len() as u64)),
            ("tz_snapshot_digest".into(), JsonValue::string(self.tz_snapshot_digest.to_hex())),
        ]);
        let pin_keys = ["last_verified_date", "as_of_date", "cadence_days", "row_id", "freshness_required"];
        let any_pin = pin_keys.iter().any(|k| args.get(*k).is_some_and(|v| !matches!(v, JsonValue::Null)));
        if any_pin {
            let (Some(lv_s), Some(ao_s), Some(cad)) = (
                args.get("last_verified_date").and_then(JsonValue::as_str),
                args.get("as_of_date").and_then(JsonValue::as_str),
                parse_strict_i64_field(args, "cadence_days").filter(|&c| c >= 0),
            ) else {
                return self.reply_refusal("stack.verify", 201, "InvalidPinCadence", "pin cadence requires last_verified_date, as_of_date (YYYY-MM-DD), and non-negative integer cadence_days.", ExitCode::Usage, vec![]);
            };
            let (Ok(lv), Ok(ao)) = (lv_s.trim().parse::<fpline_time::CivilDate>(), ao_s.trim().parse::<fpline_time::CivilDate>()) else {
                return self.reply_refusal("stack.verify", 201, "InvalidPinCadence", "last_verified_date and as_of_date must be valid YYYY-MM-DD civil dates.", ExitCode::Usage, vec![]);
            };
            let row_id = match optional_str_arg(args, "row_id", "FD-STACK-LOCK") { Ok(s) if !s.trim().is_empty() => s.trim(), _ => return self.reply_refusal("stack.verify", 201, "InvalidPinCadence", "row_id must be a non-empty string.", ExitCode::Usage, vec![]) };
            let fresh_req = match optional_bool_arg(args, "freshness_required", false) { Ok(b) => b, Err(m) => return self.reply_refusal("stack.verify", 201, "InvalidPinCadence", m, ExitCode::Usage, vec![]) };
            let eval = fpline_automata::clocks::evaluate_pin_cadence(row_id, lv, cad, ao, fresh_req);
            if let Some(ref r) = eval.refusal && fresh_req {
                return self.reply_refusal("stack.verify", r.refusal_code(), r.refusal_title(), &format!("OB-PIN row '{}' is stale (age_days={} > cadence_days={}; tag={}).", r.row_id, r.age_days, r.cadence_days, r.certificate_tag()), ExitCode::Verification, vec![]);
            }
            data.insert("pin_evaluation".into(), JsonValue::Object(BTreeMap::from([
                ("row_id".into(), JsonValue::string(&eval.row_id)),
                ("age_days".into(), JsonValue::Number(eval.age_days.to_string())),
                ("cadence_days".into(), JsonValue::Number(eval.cadence_days.to_string())),
                ("reserve_ob_pin".into(), JsonValue::Bool(eval.reserve_ob_pin)),
                ("stale".into(), JsonValue::Bool(eval.stale)),
                ("refusal_code".into(), eval.refusal.as_ref().map_or(JsonValue::Null, |r| JsonValue::unsigned(u64::from(r.refusal_code())))),
                ("certificate_tag".into(), eval.refusal.as_ref().map_or(JsonValue::Null, |r| JsonValue::string(r.certificate_tag()))),
            ])));
        }
        self.reply_ok("stack.verify", self.latest_anchor_id.clone(), data, format!("verified franken-stack.lock ({})", &actual.to_hex()[..16]))
    }

    pub(crate) fn handle_time_gasday_show(&self, session: &VerifiedSession, args: &BTreeMap<String, JsonValue>) -> ServiceReply {
        if let Err(e) = self.sessions.require_role(session, ServiceRoleCap::PublicRead) { return self.reply_auth_err("time.gasday.show", &e); }
        let Some(date_str) = args.get("date").and_then(JsonValue::as_str) else { return self.reply_refusal("time.gasday.show", 201, "InvalidDate", "date (YYYY-MM-DD) is required.", ExitCode::Usage, vec![]); };
        let Ok(date) = date_str.trim().parse::<fpline_time::CivilDate>() else { return self.reply_refusal("time.gasday.show", 201, "InvalidDate", "date must be a valid YYYY-MM-DD civil date.", ExitCode::Usage, vec![]); };
        let zone = match args.get("zone") { None | Some(JsonValue::Null) => "America/Chicago", Some(JsonValue::String(s)) => s.trim(), Some(_) => return self.reply_refusal("time.gasday.show", 201, "UnknownZone", "zone must be a string.", ExitCode::Usage, vec![]) };
        let Ok(zones) = pinned_chicago_zones() else { return self.reply_refusal("time.gasday.show", 542, "WriterDegraded", "pinned IANA 2026c America/Chicago TZif unavailable.", ExitCode::Degraded, vec![]); };
        let (Ok(cal_id), Ok(start)) = (fpline_core::CalendarId::parse("CAL-NAESB-CCT"), fpline_time::LocalTime::new(9, 0, 0)) else { return self.reply_refusal("time.gasday.show", 542, "WriterDegraded", "calendar definition failed.", ExitCode::Degraded, vec![]); };
        let Ok(ev) = fpline_time::CalendarEvidence::synthetic("NAESB WGQ 1.3.1 09:00 Central reference (unqualified pending reviewed tariff admission)", hash(CHICAGO_TZIF_BYTES)) else { return self.reply_refusal("time.gasday.show", 542, "WriterDegraded", "calendar evidence failed.", ExitCode::Degraded, vec![]); };
        let Ok(cal) = fpline_time::GasDayCalendar::new(cal_id, zone, start, zones.snapshot(), ev) else { return self.reply_refusal("time.gasday.show", 184, "UndeclaredUnit", "zone is not present in the pinned IANA 2026c snapshot (supported: America/Chicago).", ExitCode::DomainLaw, vec![]); };
        let Ok(day) = cal.day(date, &zones) else { return self.reply_refusal("time.gasday.show", 201, "InvalidDate", "gas day could not be resolved for the requested date.", ExitCode::Usage, vec![]); };
        let dur = day.duration_seconds();
        let whole_hours = day.hours().ok();
        let is_dst_tr = zones.is_dst_at(zone, day.span().start()).ok().zip(zones.is_dst_at(zone, day.span().end()).ok()).is_some_and(|(a, b)| a != b);
        let mut data = BTreeMap::from([("date".into(), JsonValue::string(date_str.trim())), ("zone".into(), JsonValue::string(zone)), ("calendar_id".into(), JsonValue::string("CAL-NAESB-CCT")), ("local_start".into(), JsonValue::string("09:00:00")), ("tz_version".into(), JsonValue::string("2026c")), ("tz_snapshot_digest".into(), JsonValue::string(zones.snapshot().digest().to_hex())), ("start_unix_secs".into(), JsonValue::Number(day.span().start().unix_seconds().to_string())), ("end_unix_secs".into(), JsonValue::Number(day.span().end().unix_seconds().to_string())), ("duration_seconds".into(), JsonValue::Number(dur.to_string())), ("hours".into(), whole_hours.map_or(JsonValue::Null, |h| JsonValue::unsigned(u64::from(h)))), ("is_offset_transition".into(), JsonValue::Bool(dur != 86_400)), ("is_dst_transition".into(), JsonValue::Bool(is_dst_tr)), ("qualified_tariff".into(), JsonValue::Bool(false)), ("evidence_origin".into(), JsonValue::string("synthetic_reference_not_tariff_admitted"))]);
        let attach_d3 = match optional_bool_arg(args, "attach_d_plus_3", false) { Ok(b) => b, Err(m) => return self.reply_refusal("time.gasday.show", 201, "InvalidArg", m, ExitCode::Usage, vec![]) };
        if let Some(cv) = args.get("cycle").filter(|v| !matches!(v, JsonValue::Null)) {
            let Some(cyc) = cv.as_str().and_then(parse_naesb_cycle) else { return self.reply_refusal("time.gasday.show", 201, "InvalidCycle", "cycle must be timely|evening|intraday1|intraday2|intraday3.", ExitCode::Usage, vec![]); };
            let sched = fpline_automata::clocks::schedule_oac_obligation(&day, cyc);
            if attach_d3 && let Err(e) = sched.attach_d_plus_3_deadline(day.span().end()) { return self.reply_refusal("time.gasday.show", 201, "DPlus3ForbiddenForOac", &e.to_string(), ExitCode::DomainLaw, vec![]); }
            data.insert("oac_schedule".into(), JsonValue::Object(BTreeMap::from([
                ("vintage_key".into(), JsonValue::string(&sched.vintage_key)),
                ("calendar_id".into(), JsonValue::string(&sched.calendar_id)),
                ("gas_day_duration_seconds".into(), JsonValue::Number(sched.gas_day_duration_seconds.to_string())),
            ])));
        } else if attach_d3 {
            return self.reply_refusal("time.gasday.show", 201, "DPlus3ForbiddenForOac", "attach_d_plus_3 requires --cycle and is forbidden for OB-OAC (§9.3 / MOR C079).", ExitCode::DomainLaw, vec![]);
        }
        let inc_nn = match optional_bool_arg(args, "include_nonotice", false) { Ok(b) => b, Err(m) => return self.reply_refusal("time.gasday.show", 201, "InvalidArg", m, ExitCode::Usage, vec![]) };
        let has_nn_pub = args.get("nonotice_published_unix").is_some_and(|v| !matches!(v, JsonValue::Null));
        let has_nn_avail = args.get("nonotice_available_unix").is_some_and(|v| !matches!(v, JsonValue::Null));
        if has_nn_avail && !has_nn_pub {
            return self.reply_refusal("time.gasday.show", 201, "InvalidTimestamp", "nonotice_available_unix requires nonotice_published_unix.", ExitCode::Usage, vec![]);
        }
        let bcal = match parse_business_calendar_arg(args, zone) {
            Ok(v) => v,
            Err(m) => return self.reply_refusal("time.gasday.show", 201, "InvalidBusinessCalendar", &m, ExitCode::Usage, vec![]),
        };
        if inc_nn || has_nn_pub || bcal.is_some() {
            let (reg_ref, req_ref) = match &bcal { Some((r, q)) => (Some(r), Some(q)), None => (None, None) };
            let Ok(dl) = fpline_automata::clocks::compute_nonotice_deadlines(&day, &zones, reg_ref, req_ref) else { return self.reply_refusal("time.gasday.show", 201, "InvalidDate", "unable to compute D+3 11:30 CCT OB-NONOTICE deadline.", ExitCode::Usage, vec![]); };
            let (rev_reason, rev_date, rev_nom, rev_digs) = match &dl.monthly_revision {
                fpline_automata::clocks::MonthlyRevisionDeadline::Resolved(bd) => (
                    "resolved",
                    JsonValue::string(bd.date().to_string()),
                    JsonValue::string(bd.nominal().to_string()),
                    JsonValue::Array(bd.calendars().iter().map(|c| JsonValue::string(c.digest().to_hex())).collect()),
                ),
                fpline_automata::clocks::MonthlyRevisionDeadline::Unavailable { reason, .. } => (*reason, JsonValue::Null, JsonValue::Null, JsonValue::Array(Vec::new())),
            };
            data.insert("nonotice_deadlines".into(), JsonValue::Object(BTreeMap::from([
                ("estimate_cutoff_exclusive_unix".into(), JsonValue::Number(dl.estimate_cutoff_exclusive.unix_seconds().to_string())),
                ("estimate_vintage_key".into(), JsonValue::string(&dl.estimate_vintage_key)),
                ("revision_vintage_key".into(), JsonValue::string(&dl.revision_vintage_key)),
                ("monthly_revision_reason".into(), JsonValue::string(rev_reason)),
                ("monthly_revision_date".into(), rev_date),
                ("monthly_revision_nominal_date".into(), rev_nom),
                ("monthly_revision_calendar_digests".into(), rev_digs),
            ])));
            if has_nn_pub {
                let Some(pub_u) = parse_strict_i64_field(args, "nonotice_published_unix") else { return self.reply_refusal("time.gasday.show", 201, "InvalidTimestamp", "nonotice_published_unix must be a canonical integer.", ExitCode::Usage, vec![]); };
                let avail_u = match args.get("nonotice_available_unix") { None | Some(JsonValue::Null) => pub_u, _ => match parse_strict_i64_field(args, "nonotice_available_unix") { Some(v) => v, None => return self.reply_refusal("time.gasday.show", 201, "InvalidTimestamp", "nonotice_available_unix must be a canonical integer.", ExitCode::Usage, vec![]) } };
                let tim = fpline_automata::clocks::evaluate_nonotice_timeliness(Instant::from_unix_seconds(pub_u), Instant::from_unix_seconds(avail_u), dl.estimate_cutoff_exclusive, hash(dl.estimate_vintage_key.as_bytes()));
                data.insert("nonotice_timeliness".into(), JsonValue::Object(BTreeMap::from([
                    ("timely".into(), JsonValue::Bool(tim.timely)),
                    ("published_at_unix".into(), JsonValue::Number(tim.published_at.unix_seconds().to_string())),
                    ("cutoff_exclusive_unix".into(), JsonValue::Number(tim.cutoff_exclusive.unix_seconds().to_string())),
                    ("availability_time_unix".into(), JsonValue::Number(tim.availability_time.unix_seconds().to_string())),
                ])));
            }
        }
        let human = match whole_hours { Some(h) => format!("gas day {} ({zone}): {h}h ({dur}s)", date_str.trim()), None => format!("gas day {} ({zone}): {dur}s (non-integral offset transition)", date_str.trim()) };
        self.reply_ok("time.gasday.show", self.latest_anchor_id.clone(), data, human)
    }

    pub(crate) fn handle_units_basis_list(&self, session: &VerifiedSession, args: &BTreeMap<String, JsonValue>) -> ServiceReply {
        use fpline_units::Unit as U;
        if let Err(e) = self.sessions.require_role(session, ServiceRoleCap::PublicRead) { return self.reply_auth_err("units.basis.list", &e); }
        const ALL_UNITS: [(U, Option<&str>); 19] = [(U::Dth, Some("BTU-IT")), (U::Mmbtu, Some("BTU-IT")), (U::Gigajoule, Some("SI")), (U::Mcf, None), (U::ThousandCubicMetres, None), (U::Barrel, None), (U::CubicMetre, None), (U::BarrelMile, None), (U::Hour, Some("BASE-HOUR")), (U::Second, Some("SI")), (U::MechanicalHorsepower, Some("BASE-HP-MECH")), (U::Watt, Some("SI")), (U::Mile, Some("BASE-MILE")), (U::Metre, Some("SI")), (U::Pascal, Some("SI")), (U::Kelvin, Some("SI")), (U::KelvinDelta, Some("SI")), (U::Fraction, Some("SI")), (U::FractionDelta, Some("SI"))];
        let kind_filter = match args.get("kind") { None | Some(JsonValue::Null) => None, Some(JsonValue::String(s)) => { let k = s.trim(); if !ALL_UNITS.iter().any(|(u, _)| u.kind().name() == k) { return self.reply_refusal("units.basis.list", 201, "InvalidKind", "unknown unit kind filter.", ExitCode::Usage, vec![]); } Some(k) }, Some(_) => return self.reply_refusal("units.basis.list", 201, "InvalidKind", "kind must be a string.", ExitCode::Usage, vec![]) };
        let units: Vec<JsonValue> = ALL_UNITS.iter().filter(|(u, _)| kind_filter.is_none_or(|k| u.kind().name() == k)).map(|(u, basis)| JsonValue::Object(BTreeMap::from([("symbol".into(), JsonValue::string(u.symbol())), ("kind".into(), JsonValue::string(u.kind().name())), ("default_basis".into(), basis.map_or(JsonValue::Null, JsonValue::string)), ("target_scale".into(), JsonValue::unsigned(u64::from(u.target_scale()))), ("requires_cited_tariff_row".into(), JsonValue::Bool(basis.is_none()))]))).collect();
        let constants: Vec<JsonValue> = fpline_units::constants::all().into_iter().map(|c| JsonValue::Object(BTreeMap::from([("id".into(), JsonValue::string(c.id)), ("numerator".into(), JsonValue::string(c.value.numerator().to_string())), ("denominator".into(), JsonValue::string(c.value.denominator().to_string())), ("source".into(), JsonValue::string(c.source))]))).collect();
        let data = BTreeMap::from([("units".into(), JsonValue::Array(units.clone())), ("constants".into(), JsonValue::Array(constants.clone())), ("tariff_gas_and_liquid_bases_require_cited_rows".into(), JsonValue::Bool(true)), ("heating_value_requires_claim".into(), JsonValue::Bool(true))]);
        self.reply_ok("units.basis.list", self.latest_anchor_id.clone(), data, format!("{} unit(s), {} exact §38.2 constant(s)", units.len(), constants.len()))
    }

    pub(crate) fn handle_units_conversion_run(&self, session: &VerifiedSession, args: &BTreeMap<String, JsonValue>) -> ServiceReply {
        use fpline_units::{KindId, Rational, Unit as U, constants as c};
        if let Err(e) = self.sessions.require_role(session, ServiceRoleCap::PublicRead) { return self.reply_auth_err("units.conversion.run", &e); }
        let raw_val = match args.get("value") { Some(JsonValue::String(s)) | Some(JsonValue::Number(s)) => s.as_str(), _ => return self.reply_refusal("units.conversion.run", 201, "InvalidValue", "value must be a plain non-scientific signed decimal string or JSON number.", ExitCode::Usage, vec![]) };
        let Ok(val) = parse_exact_decimal_rational(raw_val) else { return self.reply_refusal("units.conversion.run", 201, "InvalidValue", "value must be a plain non-scientific finite signed decimal fitting exact i128 rational arithmetic.", ExitCode::Usage, vec![]); };
        let (Some(fs), Some(ts)) = (args.get("from").and_then(JsonValue::as_str), args.get("to").and_then(JsonValue::as_str)) else { return self.reply_refusal("units.conversion.run", 201, "InvalidArg", "from and to unit symbols are required strings.", ExitCode::Usage, vec![]); };
        let (Ok(from), Ok(to)) = (U::parse(fs.trim()), U::parse(ts.trim())) else { return self.reply_refusal("units.conversion.run", 184, "UndeclaredUnit", "from or to is not a declared fpline-units symbol.", ExitCode::DomainLaw, vec![]); };
        let same_base = match args.get("same_base") { None | Some(JsonValue::Null) => false, Some(JsonValue::Bool(b)) => *b, Some(_) => return self.reply_refusal("units.conversion.run", 201, "InvalidArg", "same_base must be a boolean.", ExitCode::Usage, vec![]) };
        if matches!((from.kind(), to.kind()), (KindId::GasVolume, KindId::Energy) | (KindId::Energy, KindId::GasVolume)) { return self.reply_refusal("units.conversion.run", 181, "HeatingValueOrEosMismatch", "Gas volume to energy conversion requires an admitted heating-value claim.", ExitCode::DomainLaw, vec![]); }
        if from.kind() != to.kind() { return self.reply_refusal("units.conversion.run", 180, "BasisMismatch", "Cannot convert between incompatible unit kinds.", ExitCode::DomainLaw, vec![]); }
        if matches!(from.kind(), KindId::GasVolume | KindId::LiquidVolume) && from != to && !same_base { return self.reply_refusal("units.conversion.run", 180, "BasisMismatch", "Gas/liquid volume unit conversion requires explicit same_base=true or a cited tariff base row.", ExitCode::DomainLaw, vec![]); }
        if let Err(e) = fpline_units::Repr::validate(&val, from.kind()) { return self.reply_refusal("units.conversion.run", 201, "InvalidValue", &e.to_string(), ExitCode::Usage, vec![]); }
        let si = |u: U| match u { U::Dth | U::Mmbtu => c::dth_it_gigajoules(), U::Hour => c::hour_seconds(), U::MechanicalHorsepower => c::mechanical_horsepower_watts(), U::Mile => c::mile_metres(), U::Mcf => c::mcf_cubic_metres(), U::ThousandCubicMetres => Rational::from_integer(1000), U::Barrel => c::barrel_cubic_metres(), _ => Rational::ONE };
        let Ok(factor) = si(from).checked_div(si(to)) else { return self.reply_refusal("units.conversion.run", 201, "NumericOverflow", "exact rational factor overflowed i128 bounds.", ExitCode::Usage, vec![]); };
        let Ok(res) = val.checked_mul(factor) else { return self.reply_refusal("units.conversion.run", 201, "NumericOverflow", "exact rational conversion overflowed i128 bounds.", ExitCode::Usage, vec![]); };
        let dec = format_terminating_decimal(res, 18);
        let data = BTreeMap::from([("from".into(), JsonValue::string(from.symbol())), ("to".into(), JsonValue::string(to.symbol())), ("kind".into(), JsonValue::string(from.kind().name())), ("value".into(), JsonValue::string(raw_val.trim())), ("factor_numerator".into(), JsonValue::string(factor.numerator().to_string())), ("factor_denominator".into(), JsonValue::string(factor.denominator().to_string())), ("result_numerator".into(), JsonValue::string(res.numerator().to_string())), ("result_denominator".into(), JsonValue::string(res.denominator().to_string())), ("exact_decimal".into(), dec.as_ref().map_or(JsonValue::Null, JsonValue::string)), ("same_base_assumed".into(), JsonValue::Bool(same_base && matches!(from.kind(), KindId::GasVolume | KindId::LiquidVolume) && from != to)), ("evidence_cap".into(), JsonValue::string("exact_definition"))]);
        self.reply_ok("units.conversion.run", self.latest_anchor_id.clone(), data, format!("{} {} = {}/{} {}", raw_val.trim(), from.symbol(), res.numerator(), res.denominator(), to.symbol()))
    }

    #[cfg(feature = "m0")]
    pub(crate) fn handle_lane_show(&self, session: &VerifiedSession, args: &BTreeMap<String, JsonValue>) -> ServiceReply {
        use fpline_claim::{DisclosureForm, DisclosurePolicy, DisclosureUse, DisclosureVenue, EntitlementAccess, EntitlementGrant, Existence, GuardedOutput, Label, LabelInput, LaneExplanation, Projected, ProjectionTimingClass, Recipient, Restriction, RightsManifest, ScopeId, ViewContext, ViewerContext, guard_lane_show, request_declassification_m0};
        let verb = "lane.show";
        if let Err(e) = self.sessions.require_role(session, ServiceRoleCap::PublicRead) { return self.reply_auth_err(verb, &e); }
        let is_ctrl = |s: &str| {
            let t: Vec<String> = s.split(|c: char| !c.is_ascii_alphabetic()).filter(|w| !w.is_empty()).map(str::to_ascii_lowercase).collect();
            let benign_console = |w: &str| matches!(w, "consoled" | "unconsoled");
            let benign_scada = |w: &str| matches!(w, "cascada" | "subcascada" | "cascade" | "cascaded" | "cascades" | "cascading");
            t.iter().any(|w| {
                let ws = w.as_str();
                ws.contains("controller")
                    || (ws.contains("console") && !benign_console(ws))
                    || (ws.contains("scada") && !benign_scada(ws))
                    || ws.contains("controlroom")
                    || ws.contains("controlsroom")
                    || ws.contains("ctrl")
                    || ws.ends_with("plc") || ws.ends_with("hmi") || (ws.ends_with("rtu") && ws != "virtu") || ws.ends_with("dcs")
                    || ws.starts_with("hmi") || ws.starts_with("plc") || ws.starts_with("rtu") || ws.starts_with("dcs")
            }) || (t.iter().any(|w| matches!(w.as_str(), "control" | "controls")) && t.iter().any(|w| w.starts_with("room")))
        };
        if [args.get("venue"), args.get("id")].into_iter().flatten().filter_map(JsonValue::as_str).any(is_ctrl) { return self.reply_refusal_for(Some(session), None, verb, 408, "ControllerFacingLive", "Controller-facing outputs are refused in Live/M0 builds (D-04/Q-CTRL-02; structural envelope flags remain hard-false).", ExitCode::Authorization, vec![]); }
        let venue_raw = match args.get("venue") { None | Some(JsonValue::Null) => None, Some(JsonValue::String(s)) => Some(s.trim()), Some(_) => return self.reply_refusal(verb, 201, "InvalidVenue", "venue must be a string (public|internal|external).", ExitCode::Usage, vec![]) };
        let Some(id) = args.get("id").and_then(JsonValue::as_str).map(str::trim).filter(|s| !s.is_empty()) else { return self.reply_refusal(verb, 201, "MissingId", "lane show requires a non-empty <id> (named lane or live object id).", ExitCode::Usage, vec![]); };
        let scope = |s: &str| ScopeId::parse(s).expect("canonical static scope id");
        let has_role = |r: ServiceRoleCap| session.roles.contains(&r);
        let venue = match venue_raw.map(str::to_ascii_lowercase).as_deref() {
            None if [ServiceRoleCap::OperatorRead, ServiceRoleCap::Owner, ServiceRoleCap::RepairAdmin, ServiceRoleCap::CertRead, ServiceRoleCap::Harvester].into_iter().any(has_role) => DisclosureVenue::Internal(scope("daemon")),
            None | Some("public") => DisclosureVenue::Public(scope("public")),
            Some("internal") => DisclosureVenue::Internal(scope("daemon")),
            Some("external") => DisclosureVenue::External(scope("external")),
            Some(_) => return self.reply_refusal(verb, 201, "InvalidVenue", "unknown venue (supported: public, internal, external; controller-facing outputs refuse 408).", ExitCode::Usage, vec![]),
        };
        let declass_ok = request_declassification_m0().is_ok();
        let restriction_tag = |r: &Restriction| match r {
            Restriction::Internal => "internal".to_owned(), Restriction::NonPublicTf => "non_public_tf".to_owned(), Restriction::Ssi => "ssi".to_owned(),
            Restriction::ShipperConfidential(s) => format!("shipper_confidential:{}", s.as_str()),
            Restriction::OperatorConfidential(s) => format!("operator_confidential:{}", s.as_str()),
            Restriction::Ceii(s) => format!("ceii:{}", s.as_str()),
            Restriction::Restricted(s) => format!("restricted:{}", s.as_str()),
        };
        let named = match id.to_ascii_lowercase().as_str() {
            "public" => Some(Ok(("public".to_owned(), Label::public()))),
            "internal" => Some(Label::new([Restriction::Internal]).map(|l| ("internal".to_owned(), l))),
            "non_public_tf" | "non-public-tf" => Some(Label::new([Restriction::NonPublicTf]).map(|l| ("non_public_tf".to_owned(), l))),
            "ssi" => Some(Label::new([Restriction::Ssi]).map(|l| ("ssi".to_owned(), l))),
            "shipper_confidential" | "shipper-confidential" | "operator_confidential" | "operator-confidential" | "ceii" | "restricted" => return self.reply_refusal(verb, 201, "MissingLaneScope", "parameterized lane requires explicit '<lane>:<scope>' syntax (e.g. ceii:ferc.review).", ExitCode::Usage, vec![]),
            _ => id.split_once(':').and_then(|(k, sc)| {
                let r = match k.to_ascii_lowercase().as_str() {
                    "shipper_confidential" | "shipper-confidential" => ScopeId::parse(sc).map(|s| ("shipper_confidential", Restriction::ShipperConfidential(s))),
                    "operator_confidential" | "operator-confidential" => ScopeId::parse(sc).map(|s| ("operator_confidential", Restriction::OperatorConfidential(s))),
                    "ceii" => ScopeId::parse(sc).map(|s| ("ceii", Restriction::Ceii(s))),
                    "restricted" => ScopeId::parse(sc).map(|s| ("restricted", Restriction::Restricted(s))),
                    _ => return None,
                };
                Some(r.and_then(|(n, res)| Label::new([res]).map(|l| (format!("{n}:{sc}"), l))))
            }),
        };
        if let Some(res) = named {
            let Ok((lane_name, label)) = res else { return self.reply_refusal(verb, 201, "InvalidLaneScope", "lane scope must be a canonical ASCII ScopeId (1..=256 chars, [A-Za-z0-9_.-], alphanumeric ends).", ExitCode::Usage, vec![]); };
            let tags: Vec<JsonValue> = label.restrictions().iter().map(|r| JsonValue::string(restriction_tag(r))).collect();
            let data = BTreeMap::from([("kind".into(), JsonValue::string("lane_descriptor")), ("lane".into(), JsonValue::string(&lane_name)), ("lane_digest".into(), JsonValue::string(label.digest().to_hex())), ("is_public".into(), JsonValue::Bool(label.is_public())), ("has_ceii".into(), JsonValue::Bool(label.has_ceii())), ("restrictions".into(), JsonValue::Array(tags)), ("controller_reachable".into(), JsonValue::Bool(false)), ("declassification_m0_allowed".into(), JsonValue::Bool(declass_ok))]);
            return self.reply_ok(verb, self.latest_anchor_id.clone(), data, format!("lane {lane_name} (public={})", label.is_public()));
        }
        let mk_label = |rs: &[Restriction]| Label::new(rs.iter().cloned()).expect("small label");
        let role_lbl = |r: &str| mk_label(&[Restriction::Restricted(scope(r))]);
        let find_delta = |ctx: ContextId, k: &str| self.ledger.batches_for(ctx).iter().flat_map(|b| &b.deltas).find(|d| d.kind == k && d.subject == id).map(|d| d.cas_root.unwrap_or_else(|| hash(&d.payload)));
        let mut fc_author: Option<(ScopeId, bool)> = None;
        let resolved: Option<(&'static str, &'static str, Digest, Label, &'static str)> = match id {
            _ if id.starts_with("anc_") => self.anchor_at(id).map(|a| ("anchor", "CELL-ALL", a.digest(), Label::public(), "public")),
            _ if id.starts_with("gtr_") => self.replay_gate_records(None).into_iter().find(|r| r.record_id == id).map(|r| ("gate_record", "CELL-GATE", hash(format!("gtr:{}:{}", r.seq, r.record_id).as_bytes()), Label::public(), "public")),
            _ if id.starts_with("dec_") => self.replay_gate_decisions(None).into_iter().find(|d| d.decision_id == id).map(|d| ("gate_decision", "CELL-DEC", hash(format!("dec:{}:{}", d.seq, d.decision_id).as_bytes()), Label::public(), "public")),
            _ if id.starts_with("cert_") => self.certificates.get(id).map(|c| ("certificate", "CELL-DEC", Digest::parse_hex(&c.digest_hex.to_ascii_lowercase()).unwrap_or_else(|_| hash(c.digest_hex.as_bytes())), role_lbl("role.cert_read"), "internal")),
            _ if id.starts_with("raw_") && id.len() == 20 && id[4..].bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f')) => self.ledger.batches_for(ContextId::CellSrc).iter().flat_map(|b| &b.deltas).find(|d| matches!(d.kind.as_str(), "raw.register" | "harvest.run") && d.cas_root.is_some_and(|r| r.to_hex().starts_with(&id[4..]))).and_then(|d| d.cas_root).map(|r| ("raw_object", "CELL-SRC", r, role_lbl("role.raw_read"), "internal")),
            _ if id.starts_with("sys_") => find_delta(ContextId::CellDec, "sys.slot").map(|d| ("sys_slot", "CELL-DEC", d, role_lbl("role.sys_read"), "internal")),
            _ if id.starts_with("odr_") => self.find_committed_odr(id, None).map(|(s, r, _)| ("owner_decision", "CELL-DEC", r.unwrap_or_else(|| hash(format!("odr:{s}:{id}").as_bytes())), role_lbl("role.odr_read"), "internal")),
            _ if id.starts_with("pkt_") => find_delta(ContextId::CellScr, "packet.ratebase").map(|d| ("evidence_packet", "CELL-SCR", d, mk_label(&[Restriction::Internal]), "internal")),
            _ if id.starts_with("rsc_") => find_delta(ContextId::CellScr, "screen.ratebase").map(|d| ("ratebase_screen", "CELL-SCR", d, mk_label(&[Restriction::Internal]), "internal")),
            _ if id.starts_with("drf_") => find_delta(ContextId::CellDec, "stamp.draft").map(|d| ("stamp_draft", "CELL-DEC", d, mk_label(&[Restriction::Internal]), "internal")),
            _ if id.starts_with("lf_") => self.find_witness_delta("witness.admitted_legal_fact", id).map(|(s, _, r)| ("legal_fact", "CELL-FIL", r.unwrap_or_else(|| hash(format!("lf:{s}:{id}").as_bytes())), mk_label(&[Restriction::Internal]), "internal")),
            _ if id.starts_with("ff_") => self.projection.query_filing_facts(&FilingQuery::default()).ok().and_then(|a| a.value.into_iter().find(|r| r.fact_id == id)).map(|r| ("filing_fact", "CELL-FIL", hash(r.fact_id.as_bytes()), mk_label(&[Restriction::Internal]), "internal")).or_else(|| self.find_witness_delta("witness.admitted_filing_fact", id).map(|(s, _, r)| ("filing_fact", "CELL-FIL", r.unwrap_or_else(|| hash(format!("ff:{s}:{id}").as_bytes())), mk_label(&[Restriction::Internal]), "internal"))),
            _ if id.starts_with("fc_") => self.forecasts.get(id).map(|fc| { let sc = ScopeId::parse(&format!("fc.{}", &hash(fc.registration.author_principal.as_bytes()).to_hex()[..32])).expect("hex scope"); fc_author = Some((sc.clone(), fc.registration.author_principal == session.principal_id || has_role(ServiceRoleCap::RepairAdmin))); ("forecast_registration", "CELL-FCST", fc.commitment.commitment_digest, mk_label(&[Restriction::Internal, Restriction::Restricted(sc)]), "internal") }),
            _ if id.starts_with("erb_") && (has_role(ServiceRoleCap::OperatorRead) || has_role(ServiceRoleCap::RepairAdmin)) && matches!(venue, DisclosureVenue::Internal(_)) => fpline_ledger::recovery::load_bundle_by_id_or_digest(&self.data_dir, id).ok().filter(|l| l.bundle.world_id == session.world.to_string()).map(|l| ("replay_bundle", "CELL-ALL", Digest::parse_hex(&l.bundle_digest_hex).unwrap_or_else(|_| hash(l.bundle_digest_hex.as_bytes())), role_lbl("role.erb_read"), "internal")),
            _ => None,
        };
        let mut granted = Vec::new();
        if has_role(ServiceRoleCap::OperatorRead) { granted.extend([Restriction::Internal, Restriction::Restricted(scope("role.raw_read")), Restriction::Restricted(scope("role.sys_read")), Restriction::Restricted(scope("role.odr_read")), Restriction::Restricted(scope("role.erb_read"))]); }
        if has_role(ServiceRoleCap::Owner) { granted.extend([Restriction::Restricted(scope("role.sys_read")), Restriction::Restricted(scope("role.odr_read"))]); }
        if has_role(ServiceRoleCap::Harvester) { granted.push(Restriction::Restricted(scope("role.raw_read"))); }
        if has_role(ServiceRoleCap::RepairAdmin) { granted.push(Restriction::Restricted(scope("role.erb_read"))); }
        if has_role(ServiceRoleCap::CertRead) { granted.push(Restriction::Restricted(scope("role.cert_read"))); }
        if let Some((sc, true)) = fc_author { granted.push(Restriction::Restricted(sc)); }
        let at_s = wall_clock_seconds().unwrap_or(1_751_328_000).min(i64::MAX - 60);
        let (at, purpose) = (Instant::from_unix_seconds(at_s), scope("lane.show"));
        // External venue has no M0 RightsGrant rows, so suppress internal entitlements (mirrors guard_world_challenge).
        let (recipient, grants) = if granted.is_empty() || matches!(venue, DisclosureVenue::External(_)) { (Recipient::Public, Vec::new()) } else {
            let p = ScopeId::parse(&format!("p.{}", &hash(session.principal_id.as_bytes()).to_hex()[..32])).expect("hex scope");
            (Recipient::Principal(p.clone()), vec![EntitlementGrant { id: scope("grant.session"), principal: p, world: session.world.clone(), compartments: mk_label(&granted), purposes: BTreeSet::from([purpose.clone()]), access: EntitlementAccess::Content, validity: fpline_time::TimeInterval::new(at, Instant::from_unix_seconds(at_s + 60)).expect("valid interval") }])
        };
        let Ok(policy) = DisclosurePolicy::new(session.policy_epoch.max(1), vec![(session.world.clone(), Label::public())], grants, Vec::new()) else { return self.reply_refusal(verb, 542, "PolicyError", "failed constructing disclosure policy.", ExitCode::Degraded, vec![]); };
        let (viewer, usage, rights, existence) = (ViewerContext::from_resolved(session.world.clone(), recipient, purpose, at), DisclosureUse { venue, form: DisclosureForm::Identifier, sources: BTreeMap::new() }, RightsManifest::default(), Existence::ContentOnly);
        let ctx = ViewContext { viewer: &viewer, policy: &policy, usage: &usage };
        let (guarded, expl) = match &resolved {
            Some((_, _, dig, lbl, _)) => (Some(GuardedOutput { world: &session.world, label: lbl, existence: &existence, digest: *dig, rights: &rights }), LaneExplanation::new(vec![LabelInput { digest: *dig, label: lbl.clone() }], Label::public())),
            None => (None, LaneExplanation::new(Vec::new(), Label::public())),
        };
        let Ok(expl) = expl else { return self.reply_refusal(verb, 542, "PolicyError", "failed deriving lane explanation.", ExitCode::Degraded, vec![]); };
        let Ok(projected) = guard_lane_show(guarded, &ctx, &expl) else { return self.reply_refusal(verb, 542, "PolicyError", "disclosure guard failed.", ExitCode::Degraded, vec![]); };
        let timing = match projected.timing_class() { ProjectionTimingClass::Visible => "visible", ProjectionTimingClass::Redacted => "redacted", ProjectionTimingClass::Unavailable => "unavailable" };
        match projected {
            Projected::Visible(exp) => {
                let (obj_kind, owning_ctx, obj_dig, _, lane_name) = resolved.expect("visible implies resolved");
                let tags: Vec<JsonValue> = exp.label().restrictions().iter().map(|r| JsonValue::string(restriction_tag(r))).collect();
                let data = BTreeMap::from([("kind".into(), JsonValue::string("object_lane")), ("projection".into(), JsonValue::string("visible")), ("timing_class".into(), JsonValue::string(timing)), ("id".into(), JsonValue::string(id)), ("object_kind".into(), JsonValue::string(obj_kind)), ("owning_context".into(), JsonValue::string(owning_ctx)), ("object_digest".into(), JsonValue::string(obj_dig.to_hex())), ("lane".into(), JsonValue::string(lane_name)), ("lane_digest".into(), JsonValue::string(exp.label().digest().to_hex())), ("is_public".into(), JsonValue::Bool(exp.label().is_public())), ("has_ceii".into(), JsonValue::Bool(exp.label().has_ceii())), ("restrictions".into(), JsonValue::Array(tags)), ("input_count".into(), JsonValue::unsigned(exp.inputs().len() as u64)), ("policy_epoch".into(), JsonValue::unsigned(policy.epoch())), ("policy_digest".into(), JsonValue::string(policy.digest().to_hex())), ("controller_reachable".into(), JsonValue::Bool(false)), ("declassification_m0_allowed".into(), JsonValue::Bool(declass_ok))]);
                self.reply_ok(verb, self.latest_anchor_id.clone(), data, format!("lane {id}: {lane_name} ({obj_kind})"))
            }
            Projected::Redacted { digest, lane } => self.reply_ok(verb, self.latest_anchor_id.clone(), BTreeMap::from([("projection".into(), JsonValue::string("redacted")), ("timing_class".into(), JsonValue::string(timing)), ("digest".into(), JsonValue::string(digest.to_hex())), ("lane".into(), JsonValue::string(lane.to_hex())), ("controller_reachable".into(), JsonValue::Bool(false))]), "lane: redacted".into()),
            Projected::NotFound => self.reply_ok(verb, self.latest_anchor_id.clone(), BTreeMap::from([("projection".into(), JsonValue::string("not_found")), ("timing_class".into(), JsonValue::string(timing)), ("wire".into(), projected.suppressed_json().and_then(|s| json::parse(s.as_bytes()).ok()).unwrap_or(JsonValue::Null)), ("controller_reachable".into(), JsonValue::Bool(false))]), "lane: not_found".into()),
        }
    }

    pub(crate) fn publish_current_anchor(&mut self) -> Result<String, String> {
        self.anchor_counter = self.anchor_counter.checked_add(1).ok_or("anchor counter exhausted")?;
        let anchor_id = format!("anc_{:016}", self.anchor_counter);
        let ts = Instant::from_unix_seconds(1_751_328_000);
        let evidence = TimeEvidence::new(TimeSource::Filing, ts, Some(1))
            .map_err(|e| format!("time evidence: {e}"))?;
        let anchor = publish_anchor(
            &self.ledger,
            &anchor_id,
            1,
            1,
            self.sessions.policy_epoch(),
            self.tz_snapshot_digest,
            self.stack_lock_digest,
            "m0-dev",
            evidence,
        )
        .map_err(|e| format!("publish anchor: {e}"))?;
        let stored = StoredAnchor { anchor, observed_at: wall_clock_seconds()? };
        stored.persist(&self.data_dir.join("ops"), self.sessions.active_world())?;
        self.anchors.insert(anchor_id.clone(), stored);
        self.latest_anchor_id = Some(anchor_id.clone());
        self.pending_repair_anchor = false;
        Ok(anchor_id)
    }

    pub(crate) fn check_optional_idem_key_world(&self, session: &VerifiedSession, verb: &str, raw_k: &str) -> Option<ServiceReply> {
        let mut parts = raw_k.split(':');
        if parts.next() != Some("fpline1") { return None; }
        let world_seg = parts.next().unwrap_or("");
        let has_world_prefix = world_seg.starts_with("sim.")
            || world_seg.starts_with("shp.")
            || world_seg.starts_with("sho.")
            || world_seg.starts_with("live.");
        if !has_world_prefix && raw_k.split(':').count() < 7 { return None; }
        match IdempotencyKey::parse(raw_k) {
            Ok(parsed_key) if parsed_key.world() != self.sessions.active_world() => Some(self.reply_refusal_for(Some(session), None, verb, 305, "WorldMismatch", "Idempotency key world does not match active service world.", ExitCode::Authorization, vec![])),
            Ok(_) => None,
            Err(e) => Some(self.reply_refusal_for(Some(session), None, verb, 201, "InvalidIdempotencyKey", &format!("invalid canonical idempotency key: {e}"), ExitCode::Usage, vec![])),
        }
    }

    /// Validate a required canonical idempotency key (world + family) and return `Fresh` or `Replay`.
    #[allow(clippy::too_many_arguments, clippy::type_complexity)]
    pub(crate) fn check_required_keyed(
        &self, session: &VerifiedSession, cell: Option<&str>, verb: &str, expected_family: &str,
        args: &BTreeMap<String, JsonValue>, idem_key: Option<&str>, conflict_msg: &str,
    ) -> Result<Result<(String, String, String), (String, StoredIdempotencyRecord)>, ServiceReply> {
        let Some(raw_key) = idem_key.map(str::trim).filter(|s| !s.is_empty()) else {
            return Err(self.reply_refusal_for(Some(session), cell, verb, 201, "MissingIdempotencyKey", &format!("{verb} requires --key fpline1:<world>:{expected_family}:..."), ExitCode::Usage, vec![]));
        };
        let parsed_key = IdempotencyKey::parse(raw_key).map_err(|e| self.reply_refusal_for(Some(session), cell, verb, 201, "InvalidIdempotencyKey", &e.to_string(), ExitCode::Usage, vec![]))?;
        if parsed_key.world() != self.sessions.active_world() { return Err(self.reply_refusal_for(Some(session), cell, verb, 305, "WorldMismatch", "Idempotency key world mismatches active service world.", ExitCode::Authorization, vec![])); }
        if parsed_key.family() != expected_family {
            return Err(self.reply_refusal_for(Some(session), cell, verb, 201, "InvalidKeyFamily", &format!("{verb} requires key family '{expected_family}'."), ExitCode::Usage, vec![]));
        }
        let canonical_key = parsed_key.to_string();
        let scoped_key = scoped_idem_key(self.sessions.active_world(), &session.principal_id, &canonical_key);
        let req_digest = request_fingerprint(&session.principal_id, verb, args).map_err(|e| self.reply_refusal_for(Some(session), cell, verb, 201, "InvalidRequest", &e, ExitCode::Usage, vec![]))?;
        match self.idempotency.check(&scoped_key, &req_digest) {
            IdempotencyDecision::Replay(rec) => Ok(Err((scoped_key, rec.clone()))),
            IdempotencyDecision::Conflict { .. } => Err(self.reply_refusal_for(Some(session), cell, verb, 560, "KeyConflict", conflict_msg, ExitCode::Conflict, vec![])),
            IdempotencyDecision::Fresh => Ok(Ok((canonical_key, scoped_key, req_digest))),
        }
    }

    /// Shared strict keyed-write admission guard (world, family, idempotency replay/conflict).
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn begin_keyed_write(
        &mut self, session: &VerifiedSession, cell: Option<&str>, verb: &str, expected_family: &str,
        ref_field: &str, args: &BTreeMap<String, JsonValue>, idem_key: Option<&str>,
    ) -> Result<(String, String, String), ServiceReply> {
        let msg = format!("Idempotency key already committed with a different {verb} payload.");
        match self.check_required_keyed(session, cell, verb, expected_family, args, idem_key, &msg)? {
            Ok(triple) => Ok(triple),
            Err((_sk, rec)) => {
                let anchor = self.flush_replay_durability(session, cell, verb)?;
                let data = BTreeMap::from([("already_prepared".into(), JsonValue::Bool(true)), (ref_field.into(), JsonValue::string(&rec.status_ref)), ("outcome_json".into(), JsonValue::string(&rec.outcome_json))]);
                Err(self.reply_ok(verb, anchor, data, format!("{verb} replay {}", rec.status_ref)))
            }
        }
    }

    /// Retry pending idempotency-file persistence and lagging anchor publication on idempotent replay.
    pub(crate) fn flush_replay_durability(&mut self, session: &VerifiedSession, cell: Option<&str>, verb: &str) -> Result<Option<String>, ServiceReply> {
        if self.idempotency.is_dirty() && let Err(e) = self.idempotency.persist() && cell.is_none() {
            return Err(self.reply_refusal_for(Some(session), cell, verb, 505, "Indeterminate", &format!("replay idempotency persist failed: {e}"), ExitCode::Indeterminate, vec![]));
        }
        if cell.and_then(parse_context).is_some_and(|c| self.anchor_lags_context(c)) {
            return self.publish_current_anchor().map(Some).map_err(|e| self.reply_refusal_for(Some(session), cell, verb, 505, "Indeterminate", &format!("replay anchor publish failed: {e}"), ExitCode::Indeterminate, vec![]));
        }
        Ok(self.latest_anchor_id.clone())
    }

    pub(crate) fn anchor_at(&self, id: &str) -> Option<&Anchor> {
        let anchor = &self.anchors.get(id)?.anchor;
        // An immutable repair can retire a formerly valid suffix. Never serve its
        // anchor id with data from replacement batches that reuse sequence numbers.
        let retained = anchor.contexts.iter().all(|(&context, &head)| {
            if head.seq == 0 { return head == ContextHead::GENESIS; }
            let batches = self.ledger.batches_for(context);
            batches.binary_search_by_key(&head.seq, |batch| batch.seq).ok()
                .is_some_and(|i| batches[i].digest() == head.digest)
        });
        retained.then_some(anchor)
    }

    pub(crate) fn anchor_observed_at(&self, id: &str) -> Option<i64> {
        self.anchors.get(id).map(|stored| stored.observed_at)
    }

    pub(crate) fn reply_ok(&self, verb: &str, anchor: Option<String>, data: BTreeMap<String, JsonValue>, human: String) -> ServiceReply {
        // BD-019: enforce unified wording lint over EVERY rendered human prose line emitted by fplined!
        if let Some(ref lint) = self.wording {
            let ctx = if verb.starts_with("ratebase.")
                || verb.starts_with("tariff.")
                || verb.starts_with("packet.")
            {
                RenderContext::Ratebase
            } else {
                RenderContext::AllRenders
            };
            let verdict = lint.check_text(ctx, &human);
            if !verdict.passed {
                let first = &verdict.findings[0];
                return self.reply_refusal(verb, first.refusal_code, if first.refusal_code == 307 { "FlagAssertion" } else { "BannedWording" }, &first.replacement, ExitCode::Authorization, vec![first.rule_id.clone()]);
            }
        }
        match Envelope::result(verb, anchor, self.mode, data) {
            Ok(envelope) => ServiceReply {
                envelope,
                exit: ExitCode::Ok,
                human,
            },
            Err(e) => self.reply_refusal(verb, 542, "EnvelopeEncodeFailed", &format!("failed encoding FMT-ENV-1 result envelope: {e}"), ExitCode::Degraded, vec![]),
        }
    }

    pub(crate) fn reply_auth_err(&self, verb: &str, err: &AuthError) -> ServiceReply {
        self.reply_refusal_for(None, None, verb, err.refusal_code(), err.title(), &err.to_string(), ExitCode::Authorization, vec![])
    }

    fn reply_auth_err_unauthenticated(&self, verb: &str, err: &AuthError) -> ServiceReply {
        self.reply_refusal_for(None, None, verb, err.refusal_code(), err.title(), &err.to_string(), ExitCode::Authorization, vec![])
    }

    pub(crate) fn reply_ok_latest(&self, verb: &str, data: BTreeMap<String, JsonValue>, human: String) -> ServiceReply {
        self.reply_ok(verb, self.latest_anchor_id.clone(), data, human)
    }

    pub(crate) fn reply_refusal(
        &self, verb: &str, code: u16, title: &str, why: &str, exit: ExitCode, evidence: Vec<String>,
    ) -> ServiceReply {
        self.reply_refusal_for(None, None, verb, code, title, why, exit, evidence)
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn reply_refusal_for(
        &self,
        session: Option<&VerifiedSession>,
        context_hint: Option<&str>,
        verb: &str,
        code: u16,
        title: &str,
        why: &str,
        exit: ExitCode,
        evidence: Vec<String>,
    ) -> ServiceReply {
        let safe_title = sanitize_envelope_token(title, "ServiceRefusal");
        let safe_why = sanitize_envelope_token(why, "Operation refused.");
        let safe_evidence: Vec<String> = evidence
            .iter()
            .map(|e| sanitize_envelope_token(e, "evidence"))
            .collect();
        let safe_verb = if is_valid_wire_verb(verb) { verb } else { "service.dispatch" };
        let next_actions = self.eligible_next_actions_for_refusal(session, context_hint, code);
        let refusal = Refusal::new(code, &safe_title, &safe_why, safe_evidence, next_actions.clone())
            .expect("sanitized FMT-ENV-1 refusal");
        let envelope = Envelope::from_outcome(
            safe_verb,
            self.latest_anchor_id.clone(),
            self.mode,
            Err(refusal),
        )
        .and_then(|env| env.with_actions(next_actions))
        .expect("valid FMT-ENV-1 refusal envelope");
        ServiceReply {
            envelope,
            exit,
            human: format!("FPLINE-REF-{code:03} {safe_title}: {safe_why}"),
        }
    }

    /// Build caller-eligible typed `FMT-ENV-1` `next_actions`:
    /// - NEVER suggests `doctor.run` or `log.show` unless the authenticated caller holds `OperatorRead`;
    /// - Binds the exact ledger `context` (e.g. `CELL-DEC`, `CELL-SCR`, `CELL-FIL`) on `log.show`;
    /// - Falls back to `explain.id` (requires `PublicRead`) for authenticated non-operator callers,
    ///   or `Action::wait(Disposition::HumanReview, ...)` for unauthenticated / auth failures.
    fn eligible_next_actions_for_refusal(&self, session: Option<&VerifiedSession>, context_hint: Option<&str>, code: u16) -> Vec<Action> {
        let has_operator = session.is_some_and(|s| s.roles.contains(&ServiceRoleCap::OperatorRead));
        let has_public = session.is_some_and(|s| s.roles.contains(&ServiceRoleCap::PublicRead));
        let principal = session.map_or("unauthenticated", |s| s.principal_id.as_str());
        let wait = |d, c: String, m| Action::wait(d, c, m).into_iter().collect();
        if code == 307 { return wait(Disposition::Terminal, "FPLINE-REF-307".into(), "Protected flags are fixed false and cannot be asserted or modified."); }
        if code == 272 && context_hint == Some("CELL-SCR") { return wait(Disposition::Terminal, "FPLINE-REF-272".into(), "The requested cut requires admitted RateBasis evidence from its producer."); }
        if matches!(code, 305 | 306 | 309) && session.is_none() { return wait(Disposition::AwaitOutcome, format!("FPLINE-REF-{code:03}"), "Authenticate with a valid session credential holding the required role and surface."); }
        let ctx_args = || context_hint.map(|c| BTreeMap::from([("context".into(), JsonValue::string(c))])).unwrap_or_default();
        let (verb_id, args, why) = match code {
            540..=542 if has_operator => ("doctor.run", BTreeMap::new(), "Inspect daemon health, ledger F2 segment integrity, and projection cut."),
            560 | 561 if has_operator => ("log.show", ctx_args(), "Inspect committed ledger sequence before retrying with a fresh key or witness."),
            505 if has_operator => ("log.show", ctx_args(), "Write status is indeterminate; inspect ledger or replay the identical idempotency key."),
            _ if has_public || session.is_none() => ("explain.id", BTreeMap::from([("id".into(), JsonValue::string(format!("FPLINE-REF-{code:03}")))]), "Inspect refusal code semantics, owner block, cause parents, and allowed exit codes."),
            _ => return wait(Disposition::Terminal, format!("FPLINE-REF-{code:03}"), "Caller holds no eligible read verb for follow-up inspection."),
        };
        let row = VerbRow {
            id: verb_id.into(), class: VerbClass::Read, effect: VerbEffect::None, key_family: None,
            modes: vec![self.mode.into_registry_mode()], input_schema: "fpline.read/1".into(), output_schema: "fpline.env/1".into(),
            refusals: vec![], idempotency: Idempotency::None, examples: vec![], mcp_cluster: "none".into(), tui_view: "none".into(), required_principal: None,
        };
        let spec = ActionSpec { schema_version: 1, args, anchor: self.latest_anchor_id.clone(), route: None, key: ActionKey::None, bindings: ActionBindings::default(), why: why.into() };
        let ctx = ActionContext { world: self.sessions.active_world(), mode: self.mode, principal, interactive: session.is_some_and(|s| s.surface == crate::session::CallerSurface::InteractiveHuman), expected_schema_version: 1 };
        Action::from_registry(&row, spec, &ctx).into_iter().collect()
    }
}

trait ModeToRegistry {
    fn into_registry_mode(self) -> fpline_registry::Mode;
}

impl ModeToRegistry for Mode {
    fn into_registry_mode(self) -> fpline_registry::Mode {
        match self {
            Mode::Gym => fpline_registry::Mode::Gym,
            Mode::Shadow => fpline_registry::Mode::Shadow,
            Mode::LiveAdvisory => fpline_registry::Mode::Live,
        }
    }
}

fn doctor_row(id: &str, status: &str, evidence: &str, fix: &str) -> JsonValue {
    JsonValue::Object(BTreeMap::from([("id".into(), JsonValue::string(id)), ("status".into(), JsonValue::string(status)), ("evidence".into(), JsonValue::string(evidence)), ("fix".into(), JsonValue::string(fix)),]))
}

fn parse_context(s: &str) -> Option<ContextId> {
    match s {
        "CELL-SRC" => Some(ContextId::CellSrc), "CELL-FIL" => Some(ContextId::CellFil),
        "CELL-REG" => Some(ContextId::CellReg), "CELL-SCR" => Some(ContextId::CellScr),
        "CELL-FCST" => Some(ContextId::CellFcst), "CELL-POST" => Some(ContextId::CellPost),
        "CELL-QUAR" => Some(ContextId::CellQuar), "CELL-DEC" => Some(ContextId::CellDec),
        "CELL-GATE" => Some(ContextId::CellGate), "CELL-AUD" => Some(ContextId::CellAud),
        _ => None,
    }
}

fn sanitize_envelope_token(input: &str, fallback: &str) -> String {
    let (mut out, mut prev_space) = (String::new(), true);
    for ch in input.chars() {
        if out.len() >= 480 { break; }
        if ch.is_control() || ch.is_whitespace() {
            if !prev_space { out.push(' '); prev_space = true; }
        } else { out.push(ch); prev_space = false; }
    }
    let trimmed = out.trim();
    if trimmed.is_empty() { fallback.to_owned() } else { trimmed.to_owned() }
}

pub(crate) fn scoped_idem_key(world: &WorldId, principal: &str, key: &str) -> String {
    let world_s = world.to_string();
    format!("{}:{}:{}:{}:{}", world_s.len(), world_s, principal.len(), principal, key)
}

pub(crate) fn request_fingerprint(principal: &str, verb: &str, args: &BTreeMap<String, JsonValue>) -> Result<String, String> {
    let encoded = json::encode(&JsonValue::Object(args.clone())).map_err(|e| format!("cannot canonicalize request args: {e}"))?;
    let mut h = Hasher::new();
    h.update(b"fpline.service.req.v2:");
    for part in [principal.as_bytes(), verb.as_bytes(), &encoded] {
        h.update(&(part.len() as u32).to_le_bytes());
        h.update(part);
    }
    Ok(hex_bytes(h.finalize().as_bytes()))
}

pub(crate) fn json_u64(v: &JsonValue) -> Option<u64> {
    match v { JsonValue::Number(s) => s.parse().ok(), _ => None }
}

pub(crate) fn optional_str_arg<'a>(args: &'a BTreeMap<String, JsonValue>, key: &str, default: &'a str) -> Result<&'a str, &'static str> {
    match args.get(key) { None | Some(JsonValue::Null) => Ok(default), Some(JsonValue::String(s)) => Ok(s.as_str()), Some(_) => Err("expected string argument") }
}

pub(crate) fn optional_opt_str_arg(args: &BTreeMap<String, JsonValue>, key: &str) -> Result<Option<String>, &'static str> {
    match args.get(key) { None | Some(JsonValue::Null) => Ok(None), Some(JsonValue::String(s)) => Ok(Some(s.clone())), Some(_) => Err("expected string argument") }
}

pub(crate) fn optional_nonblank_str_arg(args: &BTreeMap<String, JsonValue>, key: &str, default: &str) -> Result<String, String> {
    let s = optional_str_arg(args, key, default).map_err(str::to_owned)?;
    if s.trim().is_empty() { Err(format!("{key} must not be blank.")) } else { Ok(s.to_owned()) }
}

pub(crate) fn insert_idem_fields(map: &mut BTreeMap<String, JsonValue>, key: &str, req_digest: &str, principal: &str, status_ref: &str, outcome: Option<&str>) {
    for (k, v) in [("_idem_key", key), ("_idem_req_digest", req_digest), ("_idem_principal", principal), ("_idem_status_ref", status_ref)] {
        map.insert(k.into(), JsonValue::string(v));
    }
    if let Some(o) = outcome { map.insert("_idem_outcome".into(), JsonValue::string(o)); }
}

pub(crate) fn optional_bool_arg(args: &BTreeMap<String, JsonValue>, key: &str, default: bool) -> Result<bool, &'static str> {
    match args.get(key) { None | Some(JsonValue::Null) => Ok(default), Some(JsonValue::Bool(b)) => Ok(*b), Some(_) => Err("expected boolean argument") }
}

fn optional_u32_arg(args: &BTreeMap<String, JsonValue>, key: &str) -> Result<Option<u32>, &'static str> {
    match args.get(key) { None | Some(JsonValue::Null) => Ok(None), Some(v) => json_u64(v).and_then(|n| u32::try_from(n).ok()).map(Some).ok_or("expected unsigned 32-bit integer argument") }
}

fn parse_optional_decimal_bound(
    args: &BTreeMap<String, JsonValue>,
    mantissa_key: &str,
    scale_key: &str,
) -> Result<Option<(i128, u8)>, String> {
    let Some(val) = args.get(mantissa_key) else {
        return Ok(None);
    };
    if matches!(val, JsonValue::Null) { return Ok(None); }
    let Some(s) = val.as_str() else {
        return Err(format!("{mantissa_key} must be an exact signed i128 integer string"));
    };
    let mantissa: i128 = s
        .parse()
        .map_err(|_| format!("{mantissa_key} must be an exact signed i128 integer string"))?;
    let scale = match args.get(scale_key) {
        None | Some(JsonValue::Null) => DEFAULT_AMOUNT_SCALE,
        Some(v) => json_u64(v)
            .and_then(|n| u8::try_from(n).ok())
            .ok_or_else(|| format!("{scale_key} must be an unsigned u8 integer"))?,
    };
    Ok(Some((mantissa, scale)))
}

const CHICAGO_TZIF_BYTES: &[u8] = include_bytes!("../../fpline-time/fixtures/iana-2026c/America_Chicago.tzif");
const CHICAGO_TZIF_BLAKE3: &str = "c297c8c60400f9a5c0051faad0b44086318366dfd490d09753c7712627929f05";

pub(crate) fn pinned_chicago_zones() -> Result<fpline_time::ZoneDatabase, String> {
    let pin = Digest::parse_hex(CHICAGO_TZIF_BLAKE3).map_err(|_| "invalid TZif pin".to_owned())?;
    fpline_time::ZoneDatabase::from_tzif("2026c", "America/Chicago", CHICAGO_TZIF_BYTES, pin)
        .map_err(|e| format!("pinned America/Chicago TZif: {e}"))
}

fn parse_exact_decimal_rational(raw: &str) -> Result<fpline_units::Rational, ()> {
    let s = raw.trim();
    let (neg, body) = match s.as_bytes().first() { Some(b'-') => (true, &s[1..]), Some(b'+') => (false, &s[1..]), Some(_) => (false, s), None => return Err(()) };
    let (int_p, frac_raw) = match body.split_once('.') { Some((a, b)) if !a.is_empty() && !b.is_empty() => (a, b), Some(_) => return Err(()), None if !body.is_empty() => (body, ""), None => return Err(()) };
    if !int_p.bytes().all(|b| b.is_ascii_digit()) || !frac_raw.bytes().all(|b| b.is_ascii_digit()) { return Err(()); }
    let frac_p = frac_raw.trim_end_matches('0');
    let scale = u8::try_from(frac_p.len()).map_err(|_| ())?;
    let mut mag = 0u128;
    for b in int_p.bytes().chain(frac_p.bytes()) { mag = mag.checked_mul(10).and_then(|v| v.checked_add(u128::from(b - b'0'))).ok_or(())?; }
    let mantissa = if neg && mag == 1u128 << 127 { i128::MIN } else { let m = i128::try_from(mag).map_err(|_| ())?; if neg { -m } else { m } };
    fpline_units::Rational::from_decimal(mantissa, scale).map_err(|_| ())
}

fn format_terminating_decimal(r: fpline_units::Rational, max_scale: u32) -> Option<String> {
    let den = r.denominator();
    if den == 0 { return None; }
    let (mut d, mut c2, mut c5) = (den, 0u32, 0u32);
    while d.is_multiple_of(2) { d /= 2; c2 += 1; }
    while d.is_multiple_of(5) { d /= 5; c5 += 1; }
    let k = c2.max(c5);
    if d != 1 || k > max_scale { return None; }
    let abs = r.numerator().unsigned_abs();
    let (int_p, rem) = (abs / den, abs % den);
    let sign = if r.numerator() < 0 { "-" } else { "" };
    if k == 0 { return Some(format!("{sign}{int_p}")); }
    let frac = rem.checked_mul(2u128.checked_pow(k - c2)?)?.checked_mul(5u128.checked_pow(k - c5)?)?;
    Some(format!("{sign}{int_p}.{frac:0>width$}", width = k as usize))
}

/// Return a collision-free archive path inside `dir` (rejecting path separators/`..`, preserving
/// trailing file extensions such as `.json`, bounding retries, and keeping names `<= 255` UTF-8 bytes).
pub fn unique_archive_dest(dir: &Path, name: &std::ffi::OsStr, content: &[u8]) -> std::io::Result<PathBuf> {
    let mut comps = Path::new(name).components();
    let raw = name.as_encoded_bytes();
    if raw.iter().any(|b| matches!(b, b'/' | b'\\' | b'\0'))
        || !matches!((comps.next(), comps.next()), (Some(std::path::Component::Normal(c)), None) if c == name)
    {
        return Err(std::io::Error::new(std::io::ErrorKind::InvalidInput, "archive filename must be a single normal path component"));
    }
    let base = dir.join(name);
    match fs::symlink_metadata(&base) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(base),
        Err(e) => return Err(e),
        Ok(_) => {}
    }
    let tag = &hash(content).to_hex()[..12];
    let lossy = name.to_string_lossy();
    let (stem, ext) = match lossy.rfind('.') {
        Some(dot) if dot > 0 && lossy.len() - dot <= 32 => (&lossy[..dot], &lossy[dot..]),
        _ => (lossy.as_ref(), ""),
    };
    for n in 0..10_000u64 {
        let prefix = if n == 0 { format!("{tag}.") } else { format!("{tag}.{n}.") };
        let keep_ext = if prefix.len() + ext.len() < 255 { ext } else { "" };
        let max_stem = 255usize.saturating_sub(prefix.len() + keep_ext.len());
        let mut end = stem.len().min(max_stem);
        while end > 0 && !stem.is_char_boundary(end) { end -= 1; }
        let cand = dir.join(format!("{prefix}{}{keep_ext}", &stem[..end]));
        match fs::symlink_metadata(&cand) {
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(cand),
            Err(e) => return Err(e),
            Ok(_) => {}
        }
    }
    Err(std::io::Error::new(std::io::ErrorKind::AlreadyExists, "exhausted archive collision suffixes"))
}

pub fn read_bounded_regular_file(path: &Path, max_bytes: usize) -> Result<Vec<u8>, String> {
    OsDurableFs::new().read_bytes_bounded(path, max_bytes).map_err(|e| e.to_string())
}

/// Validate (and optionally create) `<data_dir>/harvester` and an optional single normal child `sub`,
/// refusing empty/`..` traversal paths and symlinks at `<data_dir>`, `harvester`, and `<sub>`.
pub fn ensure_harvester_dir(data_dir: &Path, sub: Option<&str>, create: bool) -> Result<Option<PathBuf>, String> {
    if data_dir.as_os_str().is_empty() || data_dir.components().any(|c| matches!(c, std::path::Component::ParentDir)) {
        return Err(format!("refusing empty or parent-traversal data_dir {}", data_dir.display()));
    }
    let check_or_make = |p: &Path, recursive: bool, label: &str| -> Result<bool, String> {
        match fs::symlink_metadata(p) {
            Ok(m) if !m.file_type().is_symlink() && m.file_type().is_dir() => Ok(true),
            Ok(_) => Err(format!("refusing symlink or non-directory {label} {}", p.display())),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound && !create => Ok(false),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                let r = if recursive { fs::create_dir_all(p) } else { fs::create_dir(p) };
                if let Err(ce) = r && ce.kind() != std::io::ErrorKind::AlreadyExists {
                    return Err(format!("create {label} {}: {ce}", p.display()));
                }
                match fs::symlink_metadata(p) {
                    Ok(m) if !m.file_type().is_symlink() && m.file_type().is_dir() => Ok(true),
                    Ok(_) => Err(format!("refusing symlink or non-directory {label} {}", p.display())),
                    Err(se) => Err(format!("stat {label} {}: {se}", p.display())),
                }
            }
            Err(e) => Err(format!("stat {label} {}: {e}", p.display())),
        }
    };
    let root: PathBuf = data_dir.components().collect();
    if !check_or_make(&root, true, "data_dir")? { return Ok(None); }
    let harv = root.join("harvester");
    if !check_or_make(&harv, false, "harvester dir")? { return Ok(None); }
    let Some(child) = sub else { return Ok(Some(harv)); };
    let mut cc = Path::new(child).components();
    if !matches!((cc.next(), cc.next()), (Some(std::path::Component::Normal(_)), None)) {
        return Err(format!("invalid harvester subdir '{child}'"));
    }
    let target = harv.join(child);
    if !check_or_make(&target, false, child)? { return Ok(None); }
    Ok(Some(target))
}

pub(crate) fn parse_http_endpoint_parts(endpoint: &str) -> Result<(String, String, Option<u16>, String), String> {
    if endpoint.len() > 4_096
        || !endpoint.is_ascii()
        || endpoint.bytes().any(|b| {
            b <= 0x20 || b == 0x7f
                || matches!(b, b'\\' | b'#' | b'{' | b'}' | b'*' | b'$' | b'"' | b'<' | b'>' | b'^' | b'`' | b'|' | b'[' | b']')
        })
    {
        return Err("endpoint contains forbidden characters, fragment, non-ASCII, or exceeds 4096 bytes".into());
    }
    let (scheme, rest) = endpoint.split_once("://").ok_or_else(|| format!("missing scheme in '{endpoint}'"))?;
    if !matches!(scheme, "http" | "https") { return Err(format!("unsupported scheme '{scheme}'")); }
    let split = rest.find(['/', '?']).unwrap_or(rest.len());
    let (authority, suffix) = (&rest[..split], &rest[split..]);
    if authority.is_empty() || authority.contains(['@', '%']) {
        return Err(format!("invalid authority in '{endpoint}'"));
    }
    let (host, port) = match authority.split_once(':') {
        Some((h, p)) => {
            if h.is_empty() || p.is_empty() || p.starts_with('0') || !p.bytes().all(|b| b.is_ascii_digit()) {
                return Err(format!("invalid host or port '{p}' in '{endpoint}'"));
            }
            let num = p.parse::<u16>().map_err(|_| format!("invalid port '{p}'"))?;
            if num == 0 || (scheme == "http" && num == 80) || (scheme == "https" && num == 443) {
                return Err(format!("non-canonical or zero port '{p}' in '{endpoint}'"));
            }
            (h.to_owned(), Some(num))
        }
        None => (authority.to_owned(), None),
    };
    if host.len() > 253
        || host.split('.').any(|part| {
            part.is_empty()
                || part.len() > 63
                || part.starts_with('-')
                || part.ends_with('-')
                || !part.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
        })
    {
        return Err(format!("invalid lowercase DNS host '{host}' in '{endpoint}'"));
    }
    let raw_pq = if suffix.is_empty() { "/".into() } else if suffix.starts_with('?') { format!("/{suffix}") } else { suffix.to_owned() };
    let hex_nib = |b: u8| match b { b'0'..=b'9' => Some(b - b'0'), b'a'..=b'f' => Some(b - b'a' + 10), b'A'..=b'F' => Some(b - b'A' + 10), _ => None };
    let mut path_query = String::with_capacity(raw_pq.len());
    let pb = raw_pq.as_bytes();
    let mut off = 0usize;
    while off < pb.len() {
        if pb[off] != b'%' { path_query.push(char::from(pb[off])); off += 1; continue; }
        let (Some(hi), Some(lo)) = (pb.get(off + 1).copied().and_then(hex_nib), pb.get(off + 2).copied().and_then(hex_nib)) else {
            return Err(format!("invalid percent-escape in '{endpoint}'"));
        };
        let dec = hi * 16 + lo;
        if dec <= b' ' || dec == 127 || matches!(dec, b'/' | b'\\' | b'%' | b'#' | b'?') {
            return Err(format!("forbidden percent-encoded byte in '{endpoint}'"));
        }
        if dec.is_ascii_alphanumeric() || matches!(dec, b'-' | b'.' | b'_' | b'~') {
            path_query.push(char::from(dec));
        } else {
            path_query.push('%');
            path_query.push(char::from(b"0123456789ABCDEF"[usize::from(hi)]));
            path_query.push(char::from(b"0123456789ABCDEF"[usize::from(lo)]));
        }
        off += 3;
    }
    let path_only = path_query.split('?').next().unwrap_or(&path_query);
    if path_only.contains("//") || path_only.split('/').any(|part| matches!(part, "." | "..")) {
        return Err(format!("non-canonical path in '{endpoint}'"));
    }
    Ok((scheme.to_owned(), host, port, path_query))
}

pub(crate) fn format_http_endpoint(scheme: &str, host: &str, port: Option<u16>, path_query: &str) -> String {
    match port { Some(p) => format!("{scheme}://{host}:{p}{path_query}"), None => format!("{scheme}://{host}{path_query}") }
}

pub(crate) fn parse_naesb_cycle(raw: &str) -> Option<fpline_time::Cycle> {
    match raw.trim().to_ascii_lowercase().as_str() {
        "timely" | "tim" => Some(fpline_time::Cycle::Timely),
        "evening" | "eve" => Some(fpline_time::Cycle::Evening),
        "intraday1" | "id1" => Some(fpline_time::Cycle::Intraday1),
        "intraday2" | "id2" => Some(fpline_time::Cycle::Intraday2),
        "intraday3" | "id3" => Some(fpline_time::Cycle::Intraday3),
        _ => None,
    }
}

pub(crate) fn parse_strict_i128_field(m: &BTreeMap<String, JsonValue>, key: &str) -> Option<i128> {
    match m.get(key) {
        Some(JsonValue::Number(s) | JsonValue::String(s)) if s != "-0" => {
            let d = s.strip_prefix('-').unwrap_or(s);
            (!d.is_empty() && d.bytes().all(|b| b.is_ascii_digit()) && !(d.len() > 1 && d.starts_with('0'))).then(|| s.parse::<i128>().ok()).flatten()
        }
        _ => None,
    }
}

pub(crate) fn parse_strict_i64_field(m: &BTreeMap<String, JsonValue>, key: &str) -> Option<i64> {
    parse_strict_i128_field(m, key).and_then(|v| i64::try_from(v).ok())
}

pub(crate) enum GasDayResolveErr {
    CalendarUnavailable,
    InvalidDate,
}

pub(crate) fn resolve_chicago_gas_day(date: fpline_time::CivilDate) -> Result<(fpline_time::ZoneDatabase, fpline_time::GasDay), GasDayResolveErr> {
    let zones = pinned_chicago_zones().map_err(|_| GasDayResolveErr::CalendarUnavailable)?;
    let cal_id = fpline_core::CalendarId::parse("CAL-NAESB-CCT").map_err(|_| GasDayResolveErr::CalendarUnavailable)?;
    let start = fpline_time::LocalTime::new(9, 0, 0).map_err(|_| GasDayResolveErr::CalendarUnavailable)?;
    let ev = fpline_time::CalendarEvidence::synthetic("NAESB WGQ 1.3.1 09:00 Central reference", hash(CHICAGO_TZIF_BYTES)).map_err(|_| GasDayResolveErr::CalendarUnavailable)?;
    let cal = fpline_time::GasDayCalendar::new(cal_id, "America/Chicago", start, zones.snapshot(), ev).map_err(|_| GasDayResolveErr::CalendarUnavailable)?;
    let day = cal.day(date, &zones).map_err(|_| GasDayResolveErr::InvalidDate)?;
    Ok((zones, day))
}

fn load_or_create_lane_secret(ops_dir: &Path, session_secret: &[u8; 32]) -> Result<[u8; 32], String> {
    let om = fs::symlink_metadata(ops_dir).map_err(|e| format!("stat ops dir: {e}"))?;
    if om.file_type().is_symlink() || !om.file_type().is_dir() {
        return Err(format!("refusing symlink or non-directory ops dir {}", ops_dir.display()));
    }
    let key_path = ops_dir.join("lane_secret.key");
    let mut os_fs = OsDurableFs::new();
    let read_valid = |_fs_ref: &mut OsDurableFs| -> Result<Option<[u8; 32]>, String> {
        #[cfg(unix)]
        let bytes = {
            use std::io::Read as _;
            use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
            let mut opts = fs::OpenOptions::new();
            opts.read(true).custom_flags(fpline_runtime::storage::unix_nofollow_nonblock_flags());
            let file = match opts.open(&key_path) {
                Ok(f) => f,
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
                Err(e) => return Err(format!("open lane_secret.key: {e}")),
            };
            let meta = file.metadata().map_err(|e| format!("fstat lane_secret.key: {e}"))?;
            if !meta.file_type().is_file() { return Err("refusing symlink or non-file ops/lane_secret.key".into()); }
            let mode = meta.permissions().mode();
            if mode & 0o7177 != 0 { return Err(format!("ops/lane_secret.key has insecure permissions {:04o}; expected 0600", mode & 0o7777)); }
            let mut buf = Vec::with_capacity(33);
            file.take(33).read_to_end(&mut buf).map_err(|e| format!("read lane_secret.key: {e}"))?;
            buf
        };
        #[cfg(not(unix))]
        let Some(bytes) = _fs_ref.read_bytes_bounded_opt(&key_path, 64).map_err(|e| format!("read lane_secret.key: {e}"))? else { return Ok(None); };
        let arr: [u8; 32] = bytes.try_into().map_err(|_| "corrupt ops/lane_secret.key: expected 32 bytes".to_owned())?;
        if arr.iter().all(|&b| b == arr[0]) { return Err("degenerate constant-byte ops/lane_secret.key".into()); }
        Ok(Some(arr))
    };
    if let Some(arr) = read_valid(&mut os_fs)? { return Ok(arr); }
    let mut h = Hasher::new(); h.update(b"fpline.service.lane_secret.v1"); h.update(session_secret);
    let mut secret = *h.finalize().as_bytes();
    if secret.iter().all(|&b| b == secret[0]) { let mut h2 = Hasher::new(); h2.update(&secret); h2.update(&[1]); secret = *h2.finalize().as_bytes(); }
    static LANE_NONCE: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
    let mut staged = None;
    for _ in 0..64 {
        let cand = ops_dir.join(format!(".lane_secret.{}.{}.tmp", std::process::id(), LANE_NONCE.fetch_add(1, std::sync::atomic::Ordering::Relaxed)));
        let mut opts = fs::OpenOptions::new(); opts.write(true).create_new(true);
        #[cfg(unix)] { use std::os::unix::fs::OpenOptionsExt; opts.mode(0o600); }
        match opts.open(&cand) { Ok(f) => { staged = Some((cand, f)); break; } Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue, Err(e) => return Err(format!("stage lane_secret.key: {e}")) }
    }
    let (tmp, mut f) = staged.ok_or_else(|| "lane_secret.key staging collision after 64 probes".to_owned())?;
    let still_real_dir = || fs::symlink_metadata(ops_dir).ok().is_some_and(|m| !m.file_type().is_symlink() && m.file_type().is_dir());
    let fail_tmp = |f_opt: Option<fs::File>, msg: String| { drop(f_opt); if still_real_dir() { let _ = fs::remove_file(&tmp); } Err(msg) };
    #[cfg(unix)] { use std::os::unix::fs::PermissionsExt; if let Err(e) = f.set_permissions(fs::Permissions::from_mode(0o600)) { return fail_tmp(Some(f), format!("chmod lane_secret.key: {e}")); } }
    use std::io::Write as _;
    if let Err(e) = f.write_all(&secret).and_then(|()| f.sync_all()) { return fail_tmp(Some(f), format!("write lane_secret.key: {e}")); }
    drop(f);
    if !still_real_dir() { return Err(format!("refusing symlink or replaced ops dir {}", ops_dir.display())); }
    let link_res = fs::hard_link(&tmp, &key_path);
    if still_real_dir() { let _ = fs::remove_file(&tmp); }
    match link_res {
        Ok(()) => { fpline_runtime::storage::DurableFs::flush_dir(&mut os_fs, ops_dir, fpline_runtime::storage::FlushMode::for_current_target()).map_err(|e| format!("flush ops dir for lane_secret.key: {e}"))?; Ok(secret) }
        Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => read_valid(&mut os_fs)?.ok_or_else(|| "ops/lane_secret.key vanished during concurrent open".to_owned()),
        Err(e) => Err(format!("publish lane_secret.key: {e}")),
    }
}

pub(crate) fn parse_business_calendar_arg(
    args: &BTreeMap<String, JsonValue>,
    expected_zone: &str,
) -> Result<Option<(fpline_time::business::BusinessCalendarRegistry, fpline_time::business::CalendarRequest)>, String> {
    use fpline_time::business::{BusinessCalendarRegistry, BusinessCalendarSpec, BusinessDayCalendar, CalendarRequest, CalendarScope, CalendarSource, DateRange, HolidayObservance, RollConvention};
    let Some(val) = args.get("business_calendar").filter(|v| !matches!(v, JsonValue::Null)) else { return Ok(None); };
    let JsonValue::Object(m) = val else { return Err("business_calendar must be a JSON object.".into()); };
    if let Some(k) = m.keys().find(|k| !matches!(k.as_str(), "calendar_id" | "jurisdiction" | "authority" | "rule" | "zone" | "epoch" | "effective_from" | "effective_to" | "weekend" | "holidays" | "observance" | "roll" | "sources")) { return Err(format!("unknown business_calendar field '{k}'.")); }
    let req_s = |k: &str| m.get(k).and_then(JsonValue::as_str).map(str::trim).filter(|s| !s.is_empty()).ok_or_else(|| format!("business_calendar.{k} must be a non-empty string."));
    let cal_id = fpline_core::CalendarId::parse(req_s("calendar_id")?).map_err(|e| format!("invalid calendar_id: {e:?}"))?;
    let scope = CalendarScope::new(req_s("jurisdiction")?, req_s("authority")?, req_s("rule")?).map_err(|e| format!("invalid scope: {e}"))?;
    let zone = match m.get("zone") { None | Some(JsonValue::Null) => expected_zone, Some(JsonValue::String(s)) if !s.trim().is_empty() => s.trim(), _ => return Err("business_calendar.zone must be a non-empty string.".into()) };
    let epoch = match m.get("epoch") { None | Some(JsonValue::Null) => 1u64, _ => parse_strict_i128_field(m, "epoch").and_then(|v| u64::try_from(v).ok()).ok_or("business_calendar.epoch must be a non-negative u64 integer.")? };
    let ef: fpline_time::CivilDate = req_s("effective_from")?.parse().map_err(|_| "invalid business_calendar.effective_from (YYYY-MM-DD).")?;
    let et: fpline_time::CivilDate = req_s("effective_to")?.parse().map_err(|_| "invalid business_calendar.effective_to (YYYY-MM-DD).")?;
    let effective = DateRange::new(ef, et).map_err(|e| format!("invalid effective interval: {e}"))?;
    let Some(JsonValue::Array(wk_raw)) = m.get("weekend") else { return Err("business_calendar.weekend must be an explicit JSON array of ISO weekday numbers (1..=7).".into()); };
    let weekend: Vec<u8> = wk_raw.iter().map(|item| match item { JsonValue::Number(s) | JsonValue::String(s) if matches!(s.as_str(), "1" | "2" | "3" | "4" | "5" | "6" | "7") => s.parse::<u8>().ok(), _ => None }.ok_or("weekend entries must be canonical integers 1..=7.")).collect::<Result<_, _>>()?;
    let holidays: Vec<fpline_time::CivilDate> = match m.get("holidays") {
        None | Some(JsonValue::Null) => Vec::new(),
        Some(JsonValue::Array(hs)) => hs.iter().map(|h| h.as_str().and_then(|s| s.trim().parse().ok()).ok_or("holidays entries must be YYYY-MM-DD strings.")).collect::<Result<_, _>>()?,
        Some(_) => return Err("business_calendar.holidays must be a JSON array.".into()),
    };
    let observance = match m.get("observance") { None | Some(JsonValue::Null) => HolidayObservance::ListedDates, Some(JsonValue::String(s)) => match s.trim() { "listed_dates" => HolidayObservance::ListedDates, "nearest_weekday" => HolidayObservance::NearestWeekday, "following_monday" => HolidayObservance::FollowingMonday, _ => return Err("invalid observance (listed_dates|nearest_weekday|following_monday).".into()) }, _ => return Err("observance must be a string.".into()) };
    let roll = match m.get("roll") { None | Some(JsonValue::Null) => RollConvention::Following, Some(JsonValue::String(s)) => match s.trim() { "following" => RollConvention::Following, "preceding" => RollConvention::Preceding, "unadjusted" => RollConvention::Unadjusted, _ => return Err("invalid roll (following|preceding|unadjusted).".into()) }, _ => return Err("roll must be a string.".into()) };
    let Some(JsonValue::Array(src_raw)) = m.get("sources") else { return Err("business_calendar.sources must be a non-empty array of {reference, digest}.".into()); };
    let mut sources = Vec::with_capacity(src_raw.len());
    for s in src_raw {
        let JsonValue::Object(sm) = s else { return Err("business_calendar.sources entry must be an object.".into()); };
        if sm.keys().any(|k| !matches!(k.as_str(), "reference" | "digest")) { return Err("unknown field in business_calendar.sources entry.".into()); }
        let r = sm.get("reference").and_then(JsonValue::as_str).map(str::trim).filter(|v| !v.is_empty()).ok_or("source.reference required.")?;
        let d = sm.get("digest").and_then(JsonValue::as_str).and_then(|v| Digest::parse_hex(v.trim()).ok()).filter(|d| d.as_bytes() != &[0u8; 32]).ok_or("source.digest must be a non-zero 64-hex digest.")?;
        sources.push(CalendarSource::new(r, d).map_err(|e| format!("invalid source: {e}"))?);
    }
    let cal_req = CalendarRequest::new(cal_id.clone(), scope.clone(), zone).map_err(|e| format!("invalid calendar zone: {e}"))?;
    let lookup_req = CalendarRequest::new(cal_id, scope, expected_zone).map_err(|e| format!("invalid calendar request: {e}"))?;
    let cal = BusinessDayCalendar::new(BusinessCalendarSpec { request: cal_req, epoch, effective, weekend, holidays, observance, roll, sources }).map_err(|e| format!("invalid business calendar: {e}"))?;
    let reg = BusinessCalendarRegistry::new(vec![cal]).map_err(|e| format!("calendar registry error: {e}"))?;
    Ok(Some((reg, lookup_req)))
}

impl ServiceNode {
    /// Canonical §39 `fpline replay verify [--anchor <anc_>]`: non-mutating deterministic replay
    /// across all 10 service contexts, on-disk F2 segment verification, CAS reachability/hash check,
    /// and disposable `ProjectionStore` rebuild from genesis up to the target anchor cut.
    pub(crate) fn handle_replay_verify(&self, session: &VerifiedSession, args: &BTreeMap<String, JsonValue>) -> ServiceReply {
        let verb = "replay.verify";
        if let Err(e) = self.sessions.require_role(session, ServiceRoleCap::OperatorRead) { return self.reply_auth_err(verb, &e); }
        let requested_anc = match optional_opt_str_arg(args, "anchor") {
            Ok(Some(s)) if s.trim().is_empty() => return self.reply_refusal(verb, 201, "InvalidAnchor", "anchor must be non-empty.", ExitCode::Usage, vec![]),
            Ok(Some(s)) => Some(s.trim().to_owned()),
            Ok(None) => match optional_opt_str_arg(args, "as_of") {
                Ok(Some(s)) if s.trim().is_empty() => return self.reply_refusal(verb, 201, "InvalidAnchor", "as_of must be non-empty.", ExitCode::Usage, vec![]),
                Ok(o) => o.map(|s| s.trim().to_owned()),
                Err(m) => return self.reply_refusal(verb, 201, "InvalidAnchor", m, ExitCode::Usage, vec![]),
            },
            Err(m) => return self.reply_refusal(verb, 201, "InvalidAnchor", m, ExitCode::Usage, vec![]),
        };
        let expected_proj = match optional_opt_str_arg(args, "expected_projection_digest") {
            Ok(Some(s)) => match Digest::parse_hex(s.trim()) {
                Ok(d) => Some(d),
                Err(_) => return self.reply_refusal(verb, 201, "InvalidDigest", "expected_projection_digest must be 64 lowercase hex chars.", ExitCode::Usage, vec![]),
            },
            Ok(None) => None,
            Err(m) => return self.reply_refusal(verb, 201, "InvalidDigest", m, ExitCode::Usage, vec![]),
        };
        let is_explicit = requested_anc.is_some();
        let (target_anchor_id, target_anchor_digest, ctx_heads, reply_anc) = if let Some(aid) = requested_anc {
            let Some(anc) = self.anchor_at(&aid) else {
                return self.reply_refusal(verb, 561, "StaleAnchor", &format!("Unknown or retired anchor '{aid}'."), ExitCode::Conflict, vec![]);
            };
            (aid.clone(), anc.digest(), anc.contexts.clone(), Some(aid))
        } else if let Some(aid) = self.latest_anchor_id.clone() && let Some(anc) = self.anchor_at(&aid) {
            (aid.clone(), anc.digest(), anc.contexts.clone(), Some(aid))
        } else {
            let (aid, dig) = self.resolve_anchor_or_zero();
            (aid, dig, BTreeMap::new(), None)
        };
        let heads_before = self.ledger.all_heads();
        let live_digest_before = self.projection.canonical_digest().ok();
        let mut batches_verified = 0u64;
        let mut checked_cas: BTreeSet<Digest> = BTreeSet::new();
        for ctx in ALL_SERVICE_CONTEXTS {
            if let Some(reason) = self.ledger.is_degraded(ctx) { return self.reply_refusal_for(Some(session), Some(ctx.as_str()), verb, 542, "WriterDegraded", &format!("{} writer is degraded: {reason}", ctx.as_str()), ExitCode::Degraded, vec![]); }
            let target = ctx_heads.get(&ctx).copied().unwrap_or(fpline_ledger::ContextHead::GENESIS);
            let live_head = self.ledger.head(ctx);
            let (disp, seg_bytes) = match self.inspect_context_segment(ctx) { Ok(v) => v, Err(e) => return self.reply_refusal_for(Some(session), Some(ctx.as_str()), verb, 542, "WriterDegraded", &e, ExitCode::Degraded, vec![]) };
            match disp {
                F2Disposition::Healthy { last_seq, head_digest, .. } => {
                    let unanchored = !is_explicit && (last_seq != target.seq || head_digest != target.digest);
                    if last_seq != live_head.seq || head_digest != live_head.digest || last_seq < target.seq || unanchored || (last_seq > 0 && seg_bytes.is_empty()) {
                        return self.reply_refusal_for(Some(session), Some(ctx.as_str()), verb, 614, "ReplayMismatch", &format!("{} on-disk segment (seq={last_seq}) disagrees with ledger/anchor head (target={}, live={}).", ctx.as_str(), target.seq, live_head.seq), ExitCode::Verification, vec![]);
                    }
                }
                other => return self.reply_refusal_for(Some(session), Some(ctx.as_str()), verb, 542, "WriterDegraded", &format!("{} segment unhealthy: {other:?}", ctx.as_str()), ExitCode::Degraded, vec![]),
            }
            let bs = self.ledger.batches_for(ctx);
            if target.seq > 0 && !bs.binary_search_by_key(&target.seq, |b| b.seq).ok().is_some_and(|i| bs[i].digest() == target.digest) {
                return self.reply_refusal_for(Some(session), Some(ctx.as_str()), verb, 614, "ReplayMismatch", &format!("{} anchor head digest mismatch at seq {}.", ctx.as_str(), target.seq), ExitCode::Verification, vec![]);
            }
            for b in bs.iter().take_while(|b| b.seq <= target.seq) {
                batches_verified += 1;
                for root in b.deltas.iter().filter_map(|d| d.cas_root) {
                    if checked_cas.insert(root) && let Err(e) = self.cas.get_verified(root) {
                        return self.reply_refusal_for(Some(session), Some(ctx.as_str()), verb, 614, "ReplayMismatch", &format!("CAS verification failed for {} ({}): {e}", root.to_hex(), ctx.as_str()), ExitCode::Verification, vec![]);
                    }
                }
            }
        }
        let target_fil_seq = ctx_heads.get(&ContextId::CellFil).map_or(0, |h| h.seq);
        let witness_deltas = self.ledger.batches_for(ContextId::CellFil).iter().take_while(|b| b.seq <= target_fil_seq).flat_map(|b| &b.deltas).filter(|d| d.kind.starts_with("witness.")).count() as u64;
        #[cfg(feature = "m0")]
        if witness_deltas > 0 && let Err(r) = self.replay_witness_store(session, verb, Some(target_fil_seq)) {
            return self.reply_refusal_for(Some(session), Some("CELL-FIL"), verb, 614, "ReplayMismatch", &r.human, ExitCode::Verification, vec![]);
        }
        #[cfg(not(feature = "m0"))]
        if witness_deltas > 0 {
            return self.reply_refusal_for(Some(session), Some("CELL-FIL"), verb, 614, "ReplayMismatch", "CELL-FIL contains witness.* deltas requiring an m0-enabled node to verify.", ExitCode::Verification, vec![]);
        }
        let witness_records_verified = witness_deltas;
        let target_dec_seq = ctx_heads.get(&ContextId::CellDec).map_or(0, |h| h.seq);
        let mut stamp_drafts_verified = 0u64;
        for b in self.ledger.batches_for(ContextId::CellDec).iter().take_while(|b| b.seq <= target_dec_seq) {
            for d in b.deltas.iter().filter(|d| d.kind == "stamp.draft") {
                let Some(root) = d.cas_root else { return self.reply_refusal_for(Some(session), Some("CELL-DEC"), verb, 614, "ReplayMismatch", "stamp.draft delta missing cas_root.", ExitCode::Verification, vec![]); };
                let Ok((_, bytes)) = self.cas.get_verified(root) else { return self.reply_refusal_for(Some(session), Some("CELL-DEC"), verb, 614, "ReplayMismatch", "stamp.draft CAS verification failed.", ExitCode::Verification, vec![]); };
                let Ok(JsonValue::Object(m)) = json::parse(&bytes) else { return self.reply_refusal_for(Some(session), Some("CELL-DEC"), verb, 614, "ReplayMismatch", "stamp.draft CAS payload is not a JSON object.", ExitCode::Verification, vec![]); };
                if m.get("draft_id").and_then(JsonValue::as_str) != Some(d.subject.as_str()) { return self.reply_refusal_for(Some(session), Some("CELL-DEC"), verb, 614, "ReplayMismatch", "stamp.draft CAS draft_id disagrees with delta subject.", ExitCode::Verification, vec![]); }
                match m.get("draft_bytes_cas_root") {
                    None => {}
                    Some(JsonValue::String(br_hex)) => {
                        let Ok(br) = Digest::parse_hex(br_hex) else { return self.reply_refusal_for(Some(session), Some("CELL-DEC"), verb, 614, "ReplayMismatch", "stamp.draft draft_bytes_cas_root is not valid 64-hex.", ExitCode::Verification, vec![]); };
                        let Ok((_, raw_b)) = self.cas.get_verified(br) else { return self.reply_refusal_for(Some(session), Some("CELL-DEC"), verb, 614, "ReplayMismatch", "stamp.draft canonical bytes CAS verification failed.", ExitCode::Verification, vec![]); };
                        if m.get("canonical_bytes_digest").and_then(JsonValue::as_str) != Some(hash(&raw_b).to_hex().as_str()) { return self.reply_refusal_for(Some(session), Some("CELL-DEC"), verb, 614, "ReplayMismatch", "stamp.draft canonical_bytes_digest mismatch.", ExitCode::Verification, vec![]); }
                    }
                    Some(_) => return self.reply_refusal_for(Some(session), Some("CELL-DEC"), verb, 614, "ReplayMismatch", "stamp.draft draft_bytes_cas_root must be a 64-hex string.", ExitCode::Verification, vec![]),
                }
                stamp_drafts_verified += 1;
            }
        }
        let (proj_batches, hwm) = match self.collect_cell_fil_projection_batches(Some(target_fil_seq)) {
            Ok(v) => v,
            Err(m) => return self.reply_refusal_for(Some(session), Some("CELL-FIL"), verb, 614, "ReplayMismatch", &m, ExitCode::Verification, vec![]),
        };
        let Ok(scale) = RegisteredScale::new("amount", DEFAULT_AMOUNT_SCALE) else { return self.reply_refusal(verb, 500, "ScaleError", "registered projection scale unavailable.", ExitCode::FoundationIo, vec![]); };
        #[cfg(feature = "projection-fsqlite")]
        let mut candidate = match ProjectionStore::open_fsqlite_deterministic(scale.clone(), 1, 1, 1) {
            Ok(p) => p,
            Err(e) => return self.reply_refusal(verb, 614, "ReplayMismatch", &format!("failed opening deterministic fsqlite projection: {e}"), ExitCode::Verification, vec![]),
        };
        #[cfg(not(feature = "projection-fsqlite"))]
        let mut candidate = ProjectionStore::open_segments(scale);
        let target_cut = ProjectionCut::from_heads(target_anchor_id.clone(), hwm.clone());
        #[cfg(feature = "projection-fsqlite")]
        let rebuild_cut = target_cut.clone();
        #[cfg(not(feature = "projection-fsqlite"))]
        let rebuild_cut = target_cut;
        if let Err(e) = candidate.rebuild_from_log(&proj_batches, rebuild_cut) { return self.reply_refusal(verb, 614, "ReplayMismatch", &format!("disposable projection rebuild failed: {e}"), ExitCode::Verification, vec![]); }
        let Ok(rebuilt_raw) = candidate.canonical_digest() else { return self.reply_refusal(verb, 614, "ReplayMismatch", "failed computing rebuilt projection digest.", ExitCode::Verification, vec![]); };
        #[cfg(feature = "projection-fsqlite")]
        {
            let mut seg = ProjectionStore::open_segments(scale);
            if let Err(e) = seg.rebuild_from_log(&proj_batches, target_cut) { return self.reply_refusal(verb, 614, "ReplayMismatch", &format!("segments-only parity rebuild failed: {e}"), ExitCode::Verification, vec![]); }
            if seg.canonical_digest().ok() != Some(rebuilt_raw) { return self.reply_refusal(verb, 614, "ReplayMismatch", "fsqlite vs segments-only projection digest parity mismatch.", ExitCode::Verification, vec![]); }
        }
        let rebuilt_hex = hex_bytes(&rebuilt_raw);
        if let Some(exp) = expected_proj && exp.as_bytes() != &rebuilt_raw { return self.reply_refusal(verb, 614, "ReplayMismatch", &format!("projection digest mismatch: expected {}, rebuilt {rebuilt_hex}.", exp.to_hex()), ExitCode::Verification, vec![]); }
        let live_matched = if !self.projection.is_rebuilding() {
            if self.projection.high_water_marks() == hwm {
                let exp_live = if target_anchor_id == self.projection.cut().anchor_id { Ok(rebuilt_raw) } else { candidate.seal_cut(self.projection.cut().clone()) };
                match (exp_live, live_digest_before) {
                    (Ok(ed), Some(ld)) if ld == ed => JsonValue::Bool(true),
                    _ => return self.reply_refusal(verb, 614, "ReplayMismatch", &format!("live projection digest disagrees with deterministic replay ({rebuilt_hex})."), ExitCode::Verification, vec![]),
                }
            } else if !is_explicit || target_anchor_id == self.projection.cut().anchor_id {
                return self.reply_refusal(verb, 614, "ReplayMismatch", &format!("live projection high-water marks disagree with deterministic replay ({rebuilt_hex})."), ExitCode::Verification, vec![]);
            } else { JsonValue::Null }
        } else if !is_explicit { JsonValue::Bool(false) } else { JsonValue::Null };
        let data = BTreeMap::from([("verified".into(), JsonValue::Bool(true)), ("anchor_id".into(), JsonValue::string(&target_anchor_id)), ("anchor_digest".into(), JsonValue::string(target_anchor_digest.to_hex())), ("projection_backend".into(), JsonValue::string(self.projection.backend_kind().as_str())), ("dual_backend_parity".into(), JsonValue::Bool(cfg!(feature = "projection-fsqlite"))), ("contexts_verified".into(), JsonValue::unsigned(ALL_SERVICE_CONTEXTS.len() as u64)), ("batches_verified".into(), JsonValue::unsigned(batches_verified)), ("cas_objects_verified".into(), JsonValue::unsigned(checked_cas.len() as u64)), ("witness_records_verified".into(), JsonValue::unsigned(witness_records_verified)), ("stamp_drafts_verified".into(), JsonValue::unsigned(stamp_drafts_verified)), ("projection_batches_replayed".into(), JsonValue::unsigned(proj_batches.len() as u64)), ("projection_digest".into(), JsonValue::string(&rebuilt_hex)), ("live_projection_matched".into(), live_matched), ("live_projection_unchanged".into(), JsonValue::Bool(self.projection.canonical_digest().ok() == live_digest_before)), ("authority_unchanged".into(), JsonValue::Bool(self.ledger.all_heads() == heads_before))]);
        self.reply_ok(verb, reply_anc, data, format!("replay verify {target_anchor_id}: OK ({batches_verified} batches, {} CAS, proj={})", checked_cas.len(), &rebuilt_hex[..16]))
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn commit_decoded_cell_fil(&mut self, session: &VerifiedSession, deltas: Vec<DeltaRecord>, events: Vec<ProjectionEvent>, scoped_key: Option<String>, req_digest: String, status_ref: String, mut data: BTreeMap<String, JsonValue>, human: String) -> ServiceReply {
        let head = self.ledger.head(ContextId::CellFil);
        let witness = HeadWitness { context: ContextId::CellFil, subject: "*".into(), expected_seq: head.seq, expected_digest: head.digest };
        let writer = self.ledger.writer_owner(ContextId::CellFil).unwrap_or("fplined-CELL-FIL").to_owned();
        let Ok(ev) = TimeEvidence::new(TimeSource::Filing, Instant::from_unix_seconds(1_751_328_000), Some(1)) else { return self.reply_refusal("filing.ingest", 542, "ClockUnavailable", "invalid time evidence", ExitCode::Degraded, vec![]); };
        let rec = match self.ledger.append_batch(ContextId::CellFil, format!("batch-fil-{}", head.seq + 1), &writer, "m0-dev", self.stack_lock_digest, DurabilityClass::Durable, deltas, vec![witness], Some(ev)) { Ok(r) => r, Err(e) => return self.reply_refusal_for(Some(session), Some("CELL-FIL"), "filing.ingest", 542, "LedgerAppendFailed", &e.to_string(), ExitCode::Degraded, vec![]) };
        let _ = self.supervisor.record_verified_commit(ContextId::CellFil.as_str(), rec.seq);
        data.insert("seq".into(), JsonValue::unsigned(rec.seq));
        let outcome_str = json::encode(&JsonValue::Object(data.clone())).map(|b| String::from_utf8_lossy(&b).into_owned()).unwrap_or_default();
        let had_idem = scoped_key.is_some();
        if let Some(key) = scoped_key { self.idempotency.record_committed_in_memory(StoredIdempotencyRecord { key, request_digest: req_digest, origin_principal: session.principal_id.clone(), status_ref, outcome_json: outcome_str }); }
        let pbatch = ProjectionBatch { context: "CELL-FIL".into(), seq: rec.seq, batch_digest: *rec.digest.as_bytes(), events };
        if let Err(e) = self.projection.apply_batch(&pbatch) { self.projection.begin_rebuild("CELL-FIL projection apply failed after commit"); return self.reply_refusal_for(Some(session), Some("CELL-FIL"), "filing.ingest", 541, "ProjectionRebuilding", &e.to_string(), ExitCode::Degraded, vec![]); }
        self.batches_projected.push(pbatch);
        let new_anchor = match self.publish_current_anchor() { Ok(a) => a, Err(e) => { self.projection.begin_rebuild("CELL-FIL anchor publish failed after commit"); return self.reply_refusal_for(Some(session), Some("CELL-FIL"), "filing.ingest", 505, "Indeterminate", &format!("CELL-FIL committed seq {} but anchor publish failed: {e}", rec.seq), ExitCode::Indeterminate, vec![]); } };
        if let Err(e) = self.projection.seal_cut(ProjectionCut::from_heads(new_anchor.clone(), self.projection.high_water_marks())) { self.projection.begin_rebuild("CELL-FIL cut seal failed after commit"); return self.reply_refusal_for(Some(session), Some("CELL-FIL"), "filing.ingest", 541, "CutSealFailed", &e.to_string(), ExitCode::Degraded, vec![]); }
        if !self.projection.is_rebuilding() {
            let proj_dir = self.data_dir.join("projection"); let _ = fs::create_dir_all(&proj_dir);
            let _ = self.projection.persist_warm_checkpoint(&proj_dir, "snapshot.fproj");
            self.supervisor.set_projection_ready(rec.seq);
        }
        if had_idem && let Err(e) = self.idempotency.persist() { return self.reply_refusal_for(Some(session), Some("CELL-FIL"), "filing.ingest", 505, "Indeterminate", &format!("CELL-FIL committed seq {} but idempotency persist failed: {e}", rec.seq), ExitCode::Indeterminate, vec![]); }
        self.reply_ok("filing.ingest", Some(new_anchor), data, human)
    }

    #[cfg(feature = "m0")]
    fn handle_filing_ingest_decoded(&mut self, session: &VerifiedSession, rkind: &str, args: &BTreeMap<String, JsonValue>, scoped_key: Option<String>, req_digest: String) -> ServiceReply {
        let bad = |code_name: &str, m: &str| self.reply_refusal("filing.ingest", 201, code_name, m, ExitCode::Usage, vec![]);
        let parse_opt_sha = |raw: &[u8]| -> Result<[u8; 32], &'static str> {
            match optional_opt_str_arg(args, "expected_sha256").map_err(|_| "expected_sha256 must be a string")? {
                None => Ok(fpline_xbrl::sha256::sha256_bytes(raw)),
                Some(s) => Digest::parse_hex(s.trim()).map(|d| *d.as_bytes()).map_err(|_| "expected_sha256 must be 64 lowercase hex chars"),
            }
        };
        let attach_idem = |m: &mut BTreeMap<String, JsonValue>, status_ref: &str, out_map: &BTreeMap<String, JsonValue>| {
            if let Some(ref key) = scoped_key {
                let os = json::encode(&JsonValue::Object(out_map.clone())).map(|b| String::from_utf8_lossy(&b).into_owned()).unwrap_or_default();
                insert_idem_fields(m, key, &req_digest, &session.principal_id, status_ref, Some(&os));
            }
        };
        let next_seq = self.ledger.head(ContextId::CellFil).seq + 1;
        match rkind {
            "etariff_xml" => {
                let Some(raw_xml) = args.get("raw_xml").and_then(JsonValue::as_str) else { return bad("InvalidEtariffXml", "etariff_xml requires raw_xml string."); };
                let def_pipe = match optional_str_arg(args, "pipeline_id", "FERC-ETARIFF") { Ok(s) if !s.trim().is_empty() => s.trim().to_owned(), _ => return bad("InvalidTariffField", "pipeline_id must be non-empty.") };
                let exp_sha = match parse_opt_sha(raw_xml.as_bytes()) { Ok(s) => s, Err(m) => return bad("InvalidEtariffXml", m) };
                if fpline_xbrl::sha256::sha256_bytes(raw_xml.as_bytes()) != exp_sha { return bad("InvalidEtariffXml", "etariff_xml source SHA-256 does not match expected_sha256."); }
                let doc = match fpline_filing::etariff::decode_etariff_with_limits(raw_xml.as_bytes(), fpline_filing::etariff::EtariffLimits::default()) {
                    Ok(d) => d,
                    Err(e) => return bad("InvalidEtariffXml", &format!("fpline-filing eTariff decode failed: {e}")),
                };
                let sha_hex = hex_bytes(&doc.source_sha256());
                let (cas_m, _) = match self.cas.put_bytes(raw_xml.as_bytes()) { Ok(v) => v, Err(e) => return self.reply_refusal("filing.ingest", 542, "CasWriteFailed", &e.to_string(), ExitCode::Degraded, vec![]) };
                let cas_pfx = &cas_m.root.to_hex()[..12];
                let mut ids = Vec::new();
                let mut rows = Vec::new();
                let mut dmaps = Vec::new();
                for (ti, t) in doc.tariffs().iter().enumerate() {
                    let pipe = t.field("company_id").and_then(|f| f.value()).map(str::trim).filter(|s| !s.is_empty()).unwrap_or(&def_pipe).to_owned();
                    let t_num = t.field("tariff_id").and_then(|f| f.value()).map(str::trim).filter(|s| !s.is_empty()).unwrap_or("0");
                    for (ri, r) in t.records().iter().enumerate() {
                        let rec_id = r.field("record_id").and_then(|f| f.value()).map(str::trim).filter(|s| !s.is_empty()).unwrap_or("0");
                        let tid = format!("etrf-{cas_pfx}-{t_num}-{rec_id}-{ti}-{ri}");
                        let ne = |k: &str| r.field(k).and_then(|f| f.value()).map(str::trim).filter(|s| !s.is_empty());
                        let sec = ne("record_content_desc").or_else(|| ne("record_title")).unwrap_or(rec_id).to_owned();
                        let title = ne("record_title").unwrap_or("").to_owned();
                        let body = ne("record_plain_text")
                            .or_else(|| r.payload().filter(|p| p.kind() == fpline_filing::etariff::EtariffPayloadKind::Opaque).and_then(|p| std::str::from_utf8(p.bytes()).ok()).map(str::trim).filter(|s| !s.is_empty()))
                            .unwrap_or("").to_owned();
                        let title = if title.is_empty() && body.is_empty() { format!("eTariff {t_num}/{rec_id}") } else { title };
                        let dm = BTreeMap::from([("tariff_id".into(), JsonValue::string(&tid)), ("pipeline_id".into(), JsonValue::string(&pipe)), ("section_id".into(), JsonValue::string(&sec)), ("title".into(), JsonValue::string(&title)), ("body".into(), JsonValue::string(&body)), ("effective_utc_ns".into(), JsonValue::string("1751328000000000000"))]);
                        rows.push(ProjectionEvent::UpsertTariffText(fpline_projection::TariffTextRow { tariff_id: tid.clone(), context: "CELL-FIL".into(), seq: next_seq, pipeline_id: pipe.clone(), section_id: sec, title, body, effective_utc_ns: 1_751_328_000_000_000_000, source_cas_digest: *cas_m.root.as_bytes() }));
                        ids.push(tid);
                        dmaps.push(dm);
                    }
                }
                let sref = format!("etrf_{}", &cas_m.root.to_hex()[..16]);
                let data = BTreeMap::from([("already_prepared".into(), JsonValue::Bool(false)), ("record_kind".into(), JsonValue::string("etariff_xml")), ("seq".into(), JsonValue::unsigned(next_seq)), ("cas_root".into(), JsonValue::string(cas_m.root.to_hex())), ("source_sha256".into(), JsonValue::string(&sha_hex)), ("tariff_count".into(), JsonValue::unsigned(doc.tariffs().len() as u64)), ("record_count".into(), JsonValue::unsigned(doc.record_count() as u64)), ("indexed_tariff_ids".into(), JsonValue::Array(ids.iter().map(JsonValue::string).collect()))]);
                let mut deltas = Vec::new();
                if dmaps.is_empty() {
                    let mut m = BTreeMap::from([("source_sha256".into(), JsonValue::string(&sha_hex)), ("tariff_count".into(), JsonValue::unsigned(doc.tariffs().len() as u64)), ("record_count".into(), JsonValue::unsigned(0))]);
                    attach_idem(&mut m, &sref, &data);
                    let Ok(pb) = json::encode(&JsonValue::Object(m)) else { return self.reply_refusal("filing.ingest", 201, "InvalidEtariffXml", "cannot encode eTariff metadata delta.", ExitCode::Usage, vec![]); };
                    deltas.push(DeltaRecord { kind: "filing.etariff".into(), lane: "operator".into(), subject: sref.clone(), cas_root: Some(cas_m.root), refs: Vec::new(), payload: pb });
                } else {
                    for (idx, (tid, mut dm)) in ids.iter().zip(dmaps.into_iter()).enumerate() {
                        if idx == 0 { attach_idem(&mut dm, &sref, &data); }
                        let Ok(pb) = json::encode(&JsonValue::Object(dm)) else { return self.reply_refusal("filing.ingest", 201, "InvalidEtariffXml", "cannot encode eTariff tariff.doc delta.", ExitCode::Usage, vec![]); };
                        deltas.push(DeltaRecord { kind: "tariff.doc".into(), lane: "operator".into(), subject: tid.clone(), cas_root: Some(cas_m.root), refs: Vec::new(), payload: pb });
                    }
                }
                let hum = format!("ingested etariff_xml ({} tariffs, {} records)", doc.tariffs().len(), doc.record_count());
                self.commit_decoded_cell_fil(session, deltas, rows, scoped_key, req_digest, sref, data, hum)
            }
            "dbf" => {
                if args.get("schedule_map").is_some_and(|v| !matches!(v, JsonValue::Null)) {
                    return self.ingest_dbf_mapped(session, args, scoped_key, req_digest);
                }
                let Some(dh) = args.get("dbf_hex").and_then(JsonValue::as_str) else { return bad("InvalidDbf", "dbf requires dbf_hex string."); };
                let Ok(dbf_bytes) = crate::domain_verbs::decode_hex_bytes(dh.trim()) else { return bad("InvalidDbf", "dbf_hex is not valid hex."); };
                let fpt_bytes = match optional_opt_str_arg(args, "fpt_hex") {
                    Ok(None) => None,
                    Ok(Some(fh)) => match crate::domain_verbs::decode_hex_bytes(fh.trim()) { Ok(b) => Some(b), Err(_) => return bad("InvalidDbf", "fpt_hex is not valid hex.") },
                    Err(m) => return bad("InvalidDbf", m),
                };
                let exp_sha = match parse_opt_sha(&dbf_bytes) { Ok(s) => s, Err(m) => return bad("InvalidDbf", m) };
                let actual_sha = fpline_xbrl::sha256::sha256_bytes(&dbf_bytes);
                if actual_sha != exp_sha { return bad("InvalidDbf", "dbf source SHA-256 does not match expected_sha256."); }
                let tbl = match fpline_xbrl::dbf::decode_dbf_with_limits(&dbf_bytes, fpt_bytes.as_deref(), fpline_xbrl::dbf::DbfLimits::default()) {
                    Ok(t) => t,
                    Err(e) => return bad("InvalidDbf", &format!("fpline-xbrl DBF decode failed: {e}")),
                };
                let src_sha = hex_bytes(&actual_sha);
                let struct_sha = hex_bytes(&fpline_filing::dbf::structure_sha256(&tbl));
                let (cas_m, _) = match self.cas.put_bytes(&dbf_bytes) { Ok(v) => v, Err(e) => return self.reply_refusal("filing.ingest", 542, "CasWriteFailed", &e.to_string(), ExitCode::Degraded, vec![]) };
                let fpt_stored = if let Some(ref fpt) = fpt_bytes {
                    let (fm, _) = match self.cas.put_bytes(fpt) { Ok(v) => v, Err(e) => return self.reply_refusal("filing.ingest", 542, "CasWriteFailed", &e.to_string(), ExitCode::Degraded, vec![]) };
                    Some((fm.root, hex_bytes(&fpline_xbrl::sha256::sha256_bytes(fpt))))
                } else { None };
                let sref = format!("dbf_{}", &cas_m.root.to_hex()[..16]);
                let mut data = BTreeMap::from([("already_prepared".into(), JsonValue::Bool(false)), ("record_kind".into(), JsonValue::string("dbf")), ("seq".into(), JsonValue::unsigned(next_seq)), ("cas_root".into(), JsonValue::string(cas_m.root.to_hex())), ("source_sha256".into(), JsonValue::string(&src_sha)), ("structure_sha256".into(), JsonValue::string(&struct_sha)), ("field_count".into(), JsonValue::unsigned(tbl.fields().len() as u64)), ("record_count".into(), JsonValue::unsigned(tbl.records().len() as u64))]);
                let mut dm = BTreeMap::from([("source_sha256".into(), JsonValue::string(&src_sha)), ("structure_sha256".into(), JsonValue::string(&struct_sha)), ("field_count".into(), JsonValue::unsigned(tbl.fields().len() as u64)), ("record_count".into(), JsonValue::unsigned(tbl.records().len() as u64))]);
                let mut deltas = Vec::new();
                if let Some((froot, fsha)) = fpt_stored {
                    data.insert("fpt_cas_root".into(), JsonValue::string(froot.to_hex()));
                    data.insert("fpt_sha256".into(), JsonValue::string(&fsha));
                    dm.insert("fpt_cas_root".into(), JsonValue::string(froot.to_hex()));
                    dm.insert("fpt_sha256".into(), JsonValue::string(&fsha));
                    deltas.push(DeltaRecord { kind: "filing.dbf.memo".into(), lane: "operator".into(), subject: format!("{sref}:fpt"), cas_root: Some(froot), refs: Vec::new(), payload: Vec::new() });
                }
                attach_idem(&mut dm, &sref, &data);
                let Ok(pb) = json::encode(&JsonValue::Object(dm)) else { return self.reply_refusal("filing.ingest", 201, "InvalidDbf", "cannot encode DBF metadata delta.", ExitCode::Usage, vec![]); };
                deltas.insert(0, DeltaRecord { kind: "filing.dbf".into(), lane: "operator".into(), subject: sref.clone(), cas_root: Some(cas_m.root), refs: Vec::new(), payload: pb });
                let hum = format!("ingested dbf ({} fields, {} records)", tbl.fields().len(), tbl.records().len());
                self.commit_decoded_cell_fil(session, deltas, Vec::new(), scoped_key, req_digest, sref, data, hum)
            }
            "bls" => {
                let (Some(raw_json), Some(series_id), Some(year)) = (args.get("raw_json").and_then(JsonValue::as_str), args.get("series_id").and_then(JsonValue::as_str).map(str::trim).filter(|s| !s.is_empty()), parse_strict_i64_field(args, "year").and_then(|v| i32::try_from(v).ok())) else {
                    return bad("InvalidBls", "bls requires raw_json, series_id, and integer year.");
                };
                let sha = match parse_opt_sha(raw_json.as_bytes()) { Ok(s) => s, Err(m) => return bad("InvalidBls", m) };
                let obs = match fpline_filing::bls::decode_bls_months(raw_json.as_bytes(), sha, series_id, year) {
                    Ok(o) => o,
                    Err(e) => return bad("InvalidBls", &format!("fpline-filing BLS decode failed: {e}")),
                };
                let (cas_m, _) = match self.cas.put_bytes(raw_json.as_bytes()) { Ok(v) => v, Err(e) => return self.reply_refusal("filing.ingest", 542, "CasWriteFailed", &e.to_string(), ExitCode::Degraded, vec![]) };
                let sha_hex = hex_bytes(&sha);
                let sref = format!("bls_{}", &cas_m.root.to_hex()[..16]);
                let obs_arr: Vec<JsonValue> = obs.iter().map(|o| JsonValue::Object(BTreeMap::from([("period".into(), JsonValue::string(o.period.to_string())), ("raw_token".into(), JsonValue::string(&o.raw_token)), ("preliminary".into(), JsonValue::Bool(o.preliminary)), ("locator".into(), JsonValue::string(&o.locator))]))).collect();
                let data = BTreeMap::from([("already_prepared".into(), JsonValue::Bool(false)), ("record_kind".into(), JsonValue::string("bls")), ("seq".into(), JsonValue::unsigned(next_seq)), ("cas_root".into(), JsonValue::string(cas_m.root.to_hex())), ("source_sha256".into(), JsonValue::string(&sha_hex)), ("series_id".into(), JsonValue::string(series_id)), ("year".into(), JsonValue::Number(year.to_string())), ("observation_count".into(), JsonValue::unsigned(obs.len() as u64)), ("observations".into(), JsonValue::Array(obs_arr))]);
                let mut dm = BTreeMap::from([("source_sha256".into(), JsonValue::string(&sha_hex)), ("series_id".into(), JsonValue::string(series_id)), ("year".into(), JsonValue::Number(year.to_string())), ("observation_count".into(), JsonValue::unsigned(obs.len() as u64))]);
                attach_idem(&mut dm, &sref, &data);
                let Ok(pb) = json::encode(&JsonValue::Object(dm)) else { return self.reply_refusal("filing.ingest", 201, "InvalidBls", "cannot encode BLS metadata delta.", ExitCode::Usage, vec![]); };
                let hum = format!("ingested bls {series_id} {year} ({} months)", obs.len());
                self.commit_decoded_cell_fil(session, vec![DeltaRecord { kind: "filing.bls".into(), lane: "operator".into(), subject: sref.clone(), cas_root: Some(cas_m.root), refs: Vec::new(), payload: pb }], Vec::new(), scoped_key, req_digest, sref, data, hum)
            }
            _ => {
                let (Some(raw_xml), Some(title), Some(part), Some(ed_s)) = (args.get("raw_xml").and_then(JsonValue::as_str), parse_strict_i64_field(args, "title").and_then(|v| u16::try_from(v).ok()), args.get("part").and_then(JsonValue::as_str).map(str::trim).filter(|s| !s.is_empty()), args.get("edition").and_then(JsonValue::as_str)) else {
                    return bad("InvalidEcfrXml", "ecfr_xml requires raw_xml, title (u16), part, and edition (YYYY-MM-DD).");
                };
                let Ok(edition) = ed_s.trim().parse::<fpline_time::CivilDate>() else { return bad("InvalidEcfrXml", "edition must be YYYY-MM-DD."); };
                let sha = match parse_opt_sha(raw_xml.as_bytes()) { Ok(s) => s, Err(m) => return bad("InvalidEcfrXml", m) };
                let src = fpline_filing::ecfr::EcfrSource { title, part: part.to_owned(), edition };
                let doc = match fpline_filing::ecfr::decode_ecfr_with_limits(raw_xml.as_bytes(), sha, &src, fpline_filing::ecfr::EcfrLimits::default()) {
                    Ok(d) => d,
                    Err(e) => return bad("InvalidEcfrXml", &format!("fpline-filing eCFR decode failed: {e}")),
                };
                let (cas_m, _) = match self.cas.put_bytes(raw_xml.as_bytes()) { Ok(v) => v, Err(e) => return self.reply_refusal("filing.ingest", 542, "CasWriteFailed", &e.to_string(), ExitCode::Degraded, vec![]) };
                let sha_hex = hex_bytes(&sha);
                let sref = format!("ecfr_{}", &cas_m.root.to_hex()[..16]);
                let data = BTreeMap::from([("already_prepared".into(), JsonValue::Bool(false)), ("record_kind".into(), JsonValue::string("ecfr_xml")), ("seq".into(), JsonValue::unsigned(next_seq)), ("cas_root".into(), JsonValue::string(cas_m.root.to_hex())), ("source_sha256".into(), JsonValue::string(&sha_hex)), ("title".into(), JsonValue::unsigned(u64::from(title))), ("part".into(), JsonValue::string(part)), ("edition".into(), JsonValue::string(edition.to_string())), ("division_count".into(), JsonValue::unsigned(doc.divisions().len() as u64)), ("section_count".into(), JsonValue::unsigned(doc.sections().len() as u64))]);
                let mut dm = BTreeMap::from([("source_sha256".into(), JsonValue::string(&sha_hex)), ("title".into(), JsonValue::unsigned(u64::from(title))), ("part".into(), JsonValue::string(part)), ("edition".into(), JsonValue::string(edition.to_string())), ("section_count".into(), JsonValue::unsigned(doc.sections().len() as u64))]);
                attach_idem(&mut dm, &sref, &data);
                let Ok(pb) = json::encode(&JsonValue::Object(dm)) else { return self.reply_refusal("filing.ingest", 201, "InvalidEcfrXml", "cannot encode eCFR metadata delta.", ExitCode::Usage, vec![]); };
                let hum = format!("ingested ecfr_xml {title} CFR {part} @ {edition} ({} sections)", doc.sections().len());
                self.commit_decoded_cell_fil(session, vec![DeltaRecord { kind: "filing.ecfr".into(), lane: "operator".into(), subject: sref.clone(), cas_root: Some(cas_m.root), refs: Vec::new(), payload: pb }], Vec::new(), scoped_key, req_digest, sref, data, hum)
            }
        }
    }
    pub(crate) fn persisted_obligation_ids(&self, ob_ledger: &fpline_automata::ObligationLedger, max_seq: Option<u64>) -> BTreeSet<String> {
        let matches_batch = |seq: u64, dig: Digest| -> bool {
            if seq == 0 { return true; }
            let bs = self.ledger.batches_for(ContextId::CellPost);
            bs.binary_search_by_key(&seq, |b| b.seq).ok().is_some_and(|i| bs[i].digest() == dig)
        };
        let durable = match self.inspect_context_segment(ContextId::CellPost) {
            Ok((F2Disposition::Healthy { last_seq, head_digest, .. }, seg_bytes))
                if (last_seq == 0 || !seg_bytes.is_empty()) && matches_batch(last_seq, head_digest) => last_seq,
            Ok((F2Disposition::QuarantinedTornTail { verified_prefix_seq, verified_head_digest, .. }
                | F2Disposition::StoppedPossiblyCommitted { verified_prefix_seq, verified_head_digest, .. }, seg_bytes))
                if (verified_prefix_seq == 0 || !seg_bytes.is_empty()) && matches_batch(verified_prefix_seq, verified_head_digest) => verified_prefix_seq,
            _ => 0,
        };
        let cap = max_seq.map_or(durable, |m| durable.min(m));
        ob_ledger.list(false).into_iter().filter(|r| r.batch_id <= cap).map(|r| r.obligation_id.clone()).collect()
    }

    pub(crate) fn append_durable_delta(&mut self, context: ContextId, batch_prefix: &str, delta: DeltaRecord, witness: HeadWitness, evidence: TimeEvidence) -> Result<fpline_ledger::CommitReceipt, fpline_ledger::LedgerError> {
        let ctx_s = context.as_str();
        let next_seq = self.ledger.head(context).seq + 1;
        let writer = self.ledger.writer_owner(context).map(ToOwned::to_owned).unwrap_or_else(|| format!("fplined-{ctx_s}"));
        let receipt = self.ledger.append_batch(context, format!("{batch_prefix}-{next_seq}"), &writer, "m0-dev", self.stack_lock_digest, DurabilityClass::Durable, vec![delta], vec![witness], Some(evidence))?;
        let _ = self.supervisor.record_verified_commit(ctx_s, receipt.seq);
        Ok(receipt)
    }

    pub(crate) fn resolve_anchor_or_zero(&self) -> (String, Digest) {
        let aid = self.latest_anchor_id.clone().unwrap_or_else(|| "anc_0000000000000000".into());
        let dig = self.anchor_at(&aid).map(|a| a.digest()).unwrap_or_else(|| hash(aid.as_bytes()));
        (aid, dig)
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn commit_keyed_cell_batch(
        &mut self,
        session: &VerifiedSession,
        verb: &str,
        context: ContextId,
        batch_prefix: &str,
        delta_kind: &str,
        delta_lane: &str,
        delta_subject: String,
        pure_map: BTreeMap<String, JsonValue>,
        scoped_key: String,
        req_digest: String,
        status_ref: String,
        build_outcome: impl FnOnce(Digest, u64) -> String,
        time_source: TimeSource,
        now_unix: i64,
    ) -> Result<(Digest, u64, String), ServiceReply> {
        let ctx_s = context.as_str();
        let ev = TimeEvidence::new(time_source, Instant::from_unix_seconds(now_unix), Some(1))
            .map_err(|e| self.reply_refusal_for(Some(session), Some(ctx_s), verb, 201, "InvalidTimestamp", &e.to_string(), ExitCode::Usage, vec![]))?;
        let cas_bytes = json::encode(&JsonValue::Object(pure_map.clone()))
            .map_err(|e| self.reply_refusal_for(Some(session), Some(ctx_s), verb, 500, "EncodeFailed", &e.to_string(), ExitCode::FoundationIo, vec![]))?;
        let (cas_m, _) = self.cas.put_bytes(&cas_bytes)
            .map_err(|e| self.reply_refusal_for(Some(session), Some(ctx_s), verb, 500, "CasWriteFailed", &e.to_string(), ExitCode::FoundationIo, vec![]))?;
        let head = self.ledger.head(context);
        let outcome_json = build_outcome(cas_m.root, head.seq + 1);
        let mut dmap = pure_map;
        insert_idem_fields(&mut dmap, &scoped_key, &req_digest, &session.principal_id, &status_ref, Some(&outcome_json));
        let payload = json::encode(&JsonValue::Object(dmap))
            .map_err(|e| self.reply_refusal_for(Some(session), Some(ctx_s), verb, 500, "EncodeFailed", &e.to_string(), ExitCode::FoundationIo, vec![]))?;
        let delta = DeltaRecord { kind: delta_kind.into(), lane: delta_lane.into(), subject: delta_subject, cas_root: Some(cas_m.root), refs: Vec::new(), payload };
        let witness = HeadWitness { context, subject: "*".into(), expected_seq: head.seq, expected_digest: head.digest };
        let receipt = self.append_durable_delta(context, batch_prefix, delta, witness, ev)
            .map_err(|e| self.reply_refusal_for(Some(session), Some(ctx_s), verb, 542, "WriterDegraded", &e.to_string(), ExitCode::Degraded, vec![]))?;
        let idem = StoredIdempotencyRecord { key: scoped_key, request_digest: req_digest, origin_principal: session.principal_id.clone(), status_ref, outcome_json };
        let anchor = self.finalize_idem_commit(session, ctx_s, verb, "", receipt.seq, Some(idem))?;
        Ok((cas_m.root, receipt.seq, anchor))
    }
}

pub(crate) fn decode_tariff_delta(seq: u64, delta: &DeltaRecord) -> Option<fpline_projection::TariffTextRow> {
    let source_cas_digest = delta.cas_root.map(|d| *d.as_bytes()).unwrap_or_else(|| *hash(&delta.payload).as_bytes());
    let JsonValue::Object(map) = json::parse(&delta.payload).ok()? else { return None; };
    let opt_str = |k: &str, default: &str| match map.get(k) {
        None | Some(JsonValue::Null) => Some(default.to_owned()),
        Some(JsonValue::String(s)) => Some(s.clone()),
        _ => None,
    };
    let effective_utc_ns = match map.get("effective_utc_ns") {
        None | Some(JsonValue::Null) => 1_751_328_000_000_000_000,
        Some(JsonValue::Number(s) | JsonValue::String(s)) => s.parse::<i64>().ok()?,
        _ => return None,
    };
    let tariff_id = map.get("tariff_id").and_then(JsonValue::as_str).filter(|s| !s.trim().is_empty())?.to_owned();
    let pipeline_id = opt_str("pipeline_id", "FERC-001").filter(|s| !s.trim().is_empty())?;
    let section_id = opt_str("section_id", "S1").filter(|s| !s.trim().is_empty())?;
    let title = opt_str("title", "")?;
    let body = opt_str("body", "")?;
    if title.trim().is_empty() && body.trim().is_empty() { return None; }
    Some(fpline_projection::TariffTextRow { tariff_id, context: "CELL-FIL".into(), seq, pipeline_id, section_id, title, body, effective_utc_ns, source_cas_digest })
}

pub(crate) fn decode_filing_delta(seq: u64, delta: &DeltaRecord) -> Option<FilingFactRow> {
    let source_cas_digest = delta
        .cas_root
        .map(|d| *d.as_bytes())
        .unwrap_or_else(|| *hash(&delta.payload).as_bytes());
    if let Ok(JsonValue::Object(map)) = json::parse(&delta.payload) {
        let fact_id = map.get("fact_id").and_then(JsonValue::as_str)?.to_owned();
        let company_id = map.get("company_id").and_then(JsonValue::as_str)?.to_owned();
        let form_kind = map.get("form_kind").and_then(JsonValue::as_str)?.to_owned();
        let report_year = u32::try_from(json_u64(map.get("report_year")?)?).ok()?;
        let schedule = map
            .get("schedule")
            .and_then(JsonValue::as_str)
            .unwrap_or("S110")
            .to_owned();
        let line_code = map
            .get("line_code")
            .and_then(JsonValue::as_str)
            .unwrap_or("L01")
            .to_owned();
        let account = map
            .get("account")
            .and_then(JsonValue::as_str)
            .unwrap_or("101")
            .to_owned();
        let amount_mantissa = map
            .get("amount_mantissa")
            .and_then(JsonValue::as_str)?
            .parse::<i128>()
            .ok()?;
        let amount_scale = u8::try_from(json_u64(map.get("amount_scale")?)?).ok()?;
        let amount_unit = map
            .get("amount_unit")
            .and_then(JsonValue::as_str)
            .unwrap_or("USD")
            .to_owned();
        return Some(FilingFactRow {
            fact_id,
            context: "CELL-FIL".into(),
            seq,
            company_id,
            form_kind,
            report_year,
            schedule,
            line_code,
            account,
            amount_mantissa,
            amount_scale,
            amount_unit,
            source_cas_digest,
            effective_utc_ns: 1_751_328_000_000_000_000,
            decision_utc_ns: 1_751_328_000_000_000_000,
        });
    }
    // Backward-compatible fallback for legacy pipe-delimited filing payloads.
    let text = std::str::from_utf8(&delta.payload).ok()?;
    let parts: Vec<&str> = text.split('|').collect();
    if parts.len() != 5 { return None; }
    let report_year = parts[3].parse::<u32>().ok()?;
    let (m_str, s_str) = parts[4].split_once("e-")?;
    let amount_mantissa = m_str.parse::<i128>().ok()?;
    let amount_scale = s_str.parse::<u8>().ok()?;
    Some(FilingFactRow {
        fact_id: parts[0].to_owned(),
        context: "CELL-FIL".into(),
        seq,
        company_id: parts[1].to_owned(),
        form_kind: parts[2].to_owned(),
        report_year,
        schedule: "S110".into(),
        line_code: "L01".into(),
        account: "101".into(),
        amount_mantissa,
        amount_scale,
        amount_unit: "USD".into(),
        source_cas_digest,
        effective_utc_ns: 1_751_328_000_000_000_000,
        decision_utc_ns: 1_751_328_000_000_000_000,
    })
}

fn load_anchor_counter(ops_dir: &Path) -> u64 {
    let path = ops_dir.join("node_state.json");
    let Ok(bytes) = fpline_runtime::storage::DurableFs::read_bytes(&OsDurableFs::new(), &path) else {
        return 0;
    };
    let Ok(val) = json::parse(&bytes) else {
        return 0;
    };
    val.get("anchor_counter").and_then(json_u64).unwrap_or(0)
}

pub(crate) fn wall_clock_seconds() -> Result<i64, String> {
    let elapsed = SystemTime::now().duration_since(UNIX_EPOCH)
        .map_err(|e| format!("system clock before the Unix epoch: {e}"))?;
    i64::try_from(elapsed.as_secs()).map_err(|e| format!("system clock out of range: {e}"))
}

fn anchor_number(id: &str) -> Option<u64> {
    let counter = id.strip_prefix("anc_")?.parse().ok()?;
    (id == format!("anc_{counter:016}")).then_some(counter)
}

fn load_anchors(dir: &Path, world: &WorldId) -> Result<BTreeMap<String, StoredAnchor>, String> {
    let mut anchors = BTreeMap::new();
    for entry in fs::read_dir(dir).map_err(|e| format!("read anchor archive: {e}"))? {
        let entry = entry.map_err(|e| format!("read anchor directory entry: {e}"))?;
        let name = entry.file_name();
        let Some(id) = name.to_str().and_then(|s| s.strip_suffix(".json")).filter(|s| s.starts_with("anc_")) else {
            continue;
        };
        let path = entry.path();
        let meta = fs::symlink_metadata(&path).map_err(|e| format!("inspect anchor {id}: {e}"))?;
        if anchor_number(id).is_none() || !meta.is_file() || meta.len() > json::MAX_BYTES as u64 {
            return Err(format!("invalid durable anchor file {id}"));
        }
        let bytes = fpline_runtime::storage::DurableFs::read_bytes(&OsDurableFs::new(), &path)
            .map_err(|e| format!("read durable anchor {id}: {e}"))?;
        let record = StoredAnchor::decode(&bytes, id, world)
            .ok_or_else(|| format!("corrupt or foreign durable anchor {id}"))?;
        anchors.insert(id.to_owned(), record);
    }
    Ok(anchors)
}

impl StoredAnchor {
    fn persist(&self, dir: &Path, world: &WorldId) -> Result<(), String> {
        let anchor = &self.anchor;
        let contexts = anchor.contexts.iter().map(|(&context, head)| {
            (context.as_str().to_owned(), JsonValue::Array(vec![
                JsonValue::unsigned(head.seq),
                JsonValue::string(head.digest.to_hex()),
                JsonValue::string(anchor.state_roots[&context].to_hex()),
            ]))
        }).collect();
        let time_source = match anchor.record_time.source() {
            TimeSource::Gnss => "gnss",
            TimeSource::Ntp => "ntp",
            TimeSource::DeviceRtc => "device-rtc",
            TimeSource::Filing => "filing",
            TimeSource::Manual => "manual",
        };
        let body = JsonValue::Object(BTreeMap::from([
            ("schema".into(), JsonValue::string("fpline.service.anchor/1")),
            ("world".into(), JsonValue::string(world.to_string())),
            ("id".into(), JsonValue::string(&anchor.anchor_id)),
            ("observed_at".into(), JsonValue::Number(self.observed_at.to_string())),
            ("contexts".into(), JsonValue::Object(contexts)),
            ("commit_head".into(), JsonValue::string(anchor.commit_record_head.to_hex())),
            ("registry_epoch".into(), JsonValue::unsigned(anchor.registry_epoch)),
            ("schema_epoch".into(), JsonValue::unsigned(anchor.schema_epoch)),
            ("policy_epoch".into(), JsonValue::unsigned(anchor.policy_epoch)),
            ("tz_snapshot".into(), JsonValue::string(anchor.tz_snapshot.to_hex())),
            ("stack_lock".into(), JsonValue::string(anchor.stack_lock_digest.to_hex())),
            ("code_rev".into(), JsonValue::string(&anchor.code_rev)),
            ("record_time".into(), JsonValue::Number(anchor.record_time.observed_at().unix_seconds().to_string())),
            ("record_bound".into(), JsonValue::unsigned(anchor.record_time.offset_bound())),
            ("record_source".into(), JsonValue::string(time_source)),
        ]));
        let body_bytes = json::encode(&body).map_err(|e| format!("encode anchor body: {e}"))?;
        let bytes = json::encode(&JsonValue::Object(BTreeMap::from([("body".into(), body), ("body_blake3".into(), JsonValue::string(hash(&body_bytes).to_hex())),]))).map_err(|e| format!("encode anchor archive: {e}"))?;
        publish_durable(
            dir, &format!("{}.json", anchor.anchor_id), &bytes,
            IntegrityCheck::Blake3(hash(&bytes)), DurabilityClass::Durable, true,
        ).map(|_| ()).map_err(|e| format!("persist durable anchor {}: {e}", anchor.anchor_id))
    }

    fn decode(bytes: &[u8], id: &str, world: &WorldId) -> Option<Self> {
        let record = json::parse(bytes).ok()?;
        let body = record.get("body")?;
        let text = |key| body.get(key)?.as_str();
        let unsigned = |key| json_u64(body.get(key)?);
        let seconds = |key| match body.get(key)? {
            JsonValue::Number(value) => value.parse::<i64>().ok(),
            _ => None,
        };
        let digest = |key| Digest::parse_hex(text(key)?).ok();
        if text("schema")? != "fpline.service.anchor/1"
            || text("world")? != world.to_string()
            || text("id")? != id
            || record.get("body_blake3")?.as_str()? != hash(&json::encode(body).ok()?).to_hex()
        {
            return None;
        }
        let JsonValue::Object(rows) = body.get("contexts")? else { return None };
        if rows.is_empty() { return None; }
        let mut contexts = BTreeMap::new();
        let mut state_roots = BTreeMap::new();
        for (label, value) in rows {
            let context = ContextId::parse(label)?;
            let JsonValue::Array(fields) = value else { return None };
            let [seq, head, root] = fields.as_slice() else { return None };
            contexts.insert(context, ContextHead {
                seq: json_u64(seq)?,
                digest: Digest::parse_hex(head.as_str()?).ok()?,
            });
            state_roots.insert(context, Digest::parse_hex(root.as_str()?).ok()?);
        }
        let source = match text("record_source")? {
            "gnss" => TimeSource::Gnss,
            "ntp" => TimeSource::Ntp,
            "device-rtc" => TimeSource::DeviceRtc,
            "filing" => TimeSource::Filing,
            "manual" => TimeSource::Manual,
            _ => return None,
        };
        let record_time = TimeEvidence::new(
            source, Instant::from_unix_seconds(seconds("record_time")?), Some(unsigned("record_bound")?),
        ).ok()?;
        Some(Self {
            observed_at: seconds("observed_at")?,
            anchor: Anchor {
                anchor_id: id.into(), contexts, state_roots, record_time,
                commit_record_head: digest("commit_head")?,
                registry_epoch: unsigned("registry_epoch")?,
                schema_epoch: unsigned("schema_epoch")?,
                policy_epoch: unsigned("policy_epoch")?,
                tz_snapshot: digest("tz_snapshot")?,
                stack_lock_digest: digest("stack_lock")?,
                code_rev: text("code_rev")?.into(),
            },
        })
    }
}

impl ServiceNode {
    /// Record an optional committed idempotency entry, publish the updated anchor, and persist the idempotency log.
    pub(crate) fn finalize_idem_commit(&mut self, session: &VerifiedSession, ctx_s: &str, verb: &str, tag: &str, seq: u64, idem: Option<StoredIdempotencyRecord>) -> Result<String, ServiceReply> {
        let has_idem = idem.is_some();
        if let Some(rec) = idem { self.idempotency.record_committed_in_memory(rec); }
        let suffix = if tag.is_empty() { String::new() } else { format!(" ({tag})") };
        let anchor = self.publish_current_anchor().map_err(|e| self.reply_refusal_for(Some(session), Some(ctx_s), verb, 505, "Indeterminate", &format!("{ctx_s} committed seq {seq}{suffix} but anchor publish failed: {e}"), ExitCode::Indeterminate, vec![]))?;
        if has_idem {
            self.idempotency.persist().map_err(|e| self.reply_refusal_for(Some(session), Some(ctx_s), verb, 505, "Indeterminate", &format!("{ctx_s} committed seq {seq}{suffix} but idempotency persist failed (replay with same key): {e}"), ExitCode::Indeterminate, vec![]))?;
        }
        Ok(anchor)
    }

    /// Fingerprint `args` and check an already-scoped idempotency key, flushing replay durability on hit.
    pub(crate) fn check_scoped_idem_replay(&mut self, session: &VerifiedSession, ctx: Option<&str>, verb: &str, scoped_key: &str, args: &BTreeMap<String, JsonValue>, conflict_msg: &str) -> Result<Result<String, StoredIdempotencyRecord>, ServiceReply> {
        let req_digest = request_fingerprint(&session.principal_id, verb, args).map_err(|e| self.reply_refusal(verb, 201, "InvalidRequestPayload", &e, ExitCode::Usage, vec![]))?;
        match self.idempotency.check(scoped_key, &req_digest) {
            IdempotencyDecision::Replay(rec) => {
                let rec = rec.clone();
                let _ = self.flush_replay_durability(session, ctx, verb)?;
                Ok(Err(rec))
            }
            IdempotencyDecision::Conflict { .. } => Err(self.reply_refusal_for(Some(session), ctx, verb, 560, "KeyConflict", conflict_msg, ExitCode::Conflict, vec![])),
            IdempotencyDecision::Fresh => Ok(Ok(req_digest)),
        }
    }

    #[allow(clippy::type_complexity)]
    pub(crate) fn check_optional_keyed(&mut self, session: &VerifiedSession, verb: &str, ctx: Option<&str>, args: &BTreeMap<String, JsonValue>, idem_key: Option<&str>, conflict_msg: &str) -> Result<Result<(Option<String>, String), (String, StoredIdempotencyRecord)>, ServiceReply> {
        let clean_key = idem_key.map(str::trim).filter(|s| !s.is_empty());
        if let Some(raw_k) = clean_key && let Some(refusal) = self.check_optional_idem_key_world(session, verb, raw_k) { return Err(refusal); }
        let scoped_key = clean_key.map(|k| scoped_idem_key(self.sessions.active_world(), &session.principal_id, k));
        let req_digest = request_fingerprint(&session.principal_id, verb, args).map_err(|e| self.reply_refusal(verb, 201, "InvalidRequestPayload", &e, ExitCode::Usage, vec![]))?;
        if let Some(ref key) = scoped_key {
            match self.idempotency.check(key, &req_digest) {
                IdempotencyDecision::Replay(rec) => return Ok(Err((key.clone(), rec.clone()))),
                IdempotencyDecision::Conflict { .. } => return Err(self.reply_refusal_for(Some(session), ctx, verb, 560, "KeyConflict", conflict_msg, ExitCode::Conflict, vec![])),
                IdempotencyDecision::Fresh => {}
            }
        }
        Ok(Ok((scoped_key, req_digest)))
    }

    pub(crate) fn begin_optional_keyed_write(&mut self, session: &VerifiedSession, verb: &str, ctx: Option<&str>, args: &BTreeMap<String, JsonValue>, idem_key: Option<&str>, conflict_msg: &str, label: &str) -> Result<(Option<String>, String), ServiceReply> {
        match self.check_optional_keyed(session, verb, ctx, args, idem_key, conflict_msg)? {
            Ok(pair) => Ok(pair),
            Err((key, rec)) => {
                let anchor = self.flush_replay_durability(session, ctx, verb)?;
                let data = BTreeMap::from([("already_prepared".into(), JsonValue::Bool(true)), ("status_ref".into(), JsonValue::string(&rec.status_ref)), ("outcome_json".into(), JsonValue::string(&rec.outcome_json))]);
                Err(self.reply_ok(verb, anchor, data, format!("{label} replay (already_prepared) for key {key}")))
            }
        }
    }
}

pub(crate) fn norm_http_endpoint(ep: &str) -> String {
    if ep.len() > 4_096 { return ep.to_owned(); }
    let cand = ep.split_once("://").map_or_else(|| ep.to_owned(), |(sc, rest)| {
        let (sl, sp) = (sc.to_ascii_lowercase(), rest.find(['/', '?']).unwrap_or(rest.len()));
        let al = rest[..sp].to_ascii_lowercase();
        let auth = match (sl.as_str(), al.strip_suffix(":80"), al.strip_suffix(":443")) {
            ("http", Some(h), _) | ("https", _, Some(h)) if !h.contains(':') => h,
            _ => al.as_str(),
        };
        format!("{sl}://{auth}{}", &rest[sp..])
    });
    parse_http_endpoint_parts(&cand).map_or_else(|_| ep.to_owned(), |(sc, ho, po, pa)| format_http_endpoint(&sc, &ho, po, &pa))
}

pub(crate) fn hex_bytes(bytes: &[u8]) -> String {
    let mut s = String::with_capacity(bytes.len() * 2);
    for b in bytes {
        use std::fmt::Write as _;
        let _ = write!(&mut s, "{b:02x}");
    }
    s
}

fn erb_manifest_json(
    erb_id: &str,
    digest_hex: &str,
    b: &fpline_formats::erb::EvidenceRecoveryBundle,
) -> BTreeMap<String, JsonValue> {
    let rc = fpline_registry::canonical::CanonicalReplayClasses::embedded();
    BTreeMap::from([
        ("erb_id".into(), JsonValue::string(erb_id)),
        ("bundle_digest".into(), JsonValue::string(digest_hex)),
        ("anchor_id".into(), JsonValue::string(&b.anchor_id)),
        ("world_id".into(), JsonValue::string(&b.world_id)),
        ("requested_class".into(), JsonValue::string(b.requested_class.as_str())),
        ("segment_count".into(), JsonValue::unsigned(b.segments.len() as u64)),
        ("cas_count".into(), JsonValue::unsigned(b.cas_objects.len() as u64)),
        ("receipt_count".into(), JsonValue::unsigned(b.external_receipts.len() as u64)),
        ("blinding_vault_included".into(), JsonValue::Bool(b.blinding_vault_included)),
        ("failure_domain_id".into(), JsonValue::string(&b.failure_domain_id)),
        ("lane_tags".into(), JsonValue::Array(b.lane_tags.iter().map(JsonValue::string).collect())),
        ("absence_list".into(), JsonValue::Array(b.absence_list.iter().map(|a| JsonValue::Object(BTreeMap::from([("object_ref".into(), JsonValue::string(&a.object_ref)), ("reason".into(), JsonValue::string(&a.reason)),]))).collect())),
        ("m0_qualified_classes".into(), JsonValue::Array(rc.m0_qualified_classes().into_iter().map(|c| JsonValue::string(&c.id)).collect())),
    ])
}

fn erb_report_json(rep: &fpline_formats::erb::RecoveryVerificationReport) -> JsonValue {
    let mut classes = BTreeMap::new();
    for (cls, st) in &rep.class_statuses {
        let mut obj = BTreeMap::from([("status".into(), JsonValue::string(st.tag()))]);
        match st {
            fpline_formats::erb::ReplayClassStatus::Met => {}
            fpline_formats::erb::ReplayClassStatus::Partial { missing } => {
                obj.insert("missing".into(), JsonValue::Array(missing.iter().map(JsonValue::string).collect()));
            }
            fpline_formats::erb::ReplayClassStatus::NotMet { reason } => {
                obj.insert("reason".into(), JsonValue::string(reason));
            }
        }
        classes.insert(cls.as_str().to_owned(), JsonValue::Object(obj));
    }
    JsonValue::Object(BTreeMap::from([
        ("erb_id".into(), JsonValue::string(&rep.erb_id)),
        ("anchor_id".into(), JsonValue::string(&rep.anchor_id)),
        ("separate_failure_domain".into(), JsonValue::Bool(rep.separate_failure_domain)),
        ("projections_rebuilt_from_genesis".into(), JsonValue::Bool(rep.projections_rebuilt_from_genesis)),
        ("copied_projections_ignored".into(), JsonValue::unsigned(rep.copied_projections_ignored as u64)),
        ("effective_lane_tags".into(), JsonValue::Array(rep.effective_lane_tags.iter().map(JsonValue::string).collect())),
        ("report_digest".into(), JsonValue::string(hex_bytes(&rep.report_digest))),
        ("classes".into(), JsonValue::Object(classes)),
    ]))
}

fn is_valid_wire_verb(value: &str) -> bool {
    value.len() <= 256 && value.contains('.') && !value.split('.').any(|p| p.is_empty() || !p.as_bytes()[0].is_ascii_lowercase() || !p.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_'))
}

fn normalize_flag_key(s: &str) -> String {
    s.bytes().filter(|b| b.is_ascii_alphanumeric()).map(|b| b.to_ascii_lowercase() as char).collect()
}

fn protected_flag_key_set() -> &'static BTreeSet<String> {
    static SET: OnceLock<BTreeSet<String>> = OnceLock::new();
    SET.get_or_init(|| {
        let cf = fpline_registry::canonical::CanonicalFlags::embedded();
        let mut out = BTreeSet::new();
        for row in cf.flags() {
            out.insert(normalize_flag_key(&row.name));
            if let Some((head, rest)) = row.name.split_once('_') && head.len() >= 4 && !head.ends_with("ed") && !head.ends_with("ing") {
                out.insert(normalize_flag_key(&format!("{head}ed_{rest}")));
            }
            for alias in &row.retired_aliases { out.insert(normalize_flag_key(alias)); }
        }
        for (alias, _) in cf.retired_flags() { out.insert(normalize_flag_key(alias)); }
        out
    })
}

fn args_contain_protected_flag_key(args: &BTreeMap<String, JsonValue>) -> bool {
    fn walk_obj(map: &BTreeMap<String, JsonValue>, set: &BTreeSet<String>, depth: usize) -> bool {
        if depth > json::MAX_DEPTH { return true; }
        map.iter().any(|(k, v)| { let n = normalize_flag_key(k); (!n.is_empty() && set.contains(&n)) || walk_val(v, set, depth + 1) })
    }
    fn walk_val(val: &JsonValue, set: &BTreeSet<String>, depth: usize) -> bool {
        if depth > json::MAX_DEPTH { return true; }
        match val { JsonValue::Object(m) => walk_obj(m, set, depth), JsonValue::Array(a) => a.iter().any(|x| walk_val(x, set, depth + 1)), _ => false }
    }
    walk_obj(args, protected_flag_key_set(), 0)
}
