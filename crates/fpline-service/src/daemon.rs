//! Core `fplined` service node wiring Layer-R Trench (`fpline-runtime`, `fpline-object`,
//! `fpline-ledger`, `fpline-projection`), session auth, durable idempotency, wording lint,
//! doctor checks (§44.6), reviewed repair (`repair prepare` / `repair run <digest>`),
//! F2 torn-tail quarantine, F1 Public snapshot export, and `cert show` (BD-046).

use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::fs;
use std::path::{Path, PathBuf};
#[cfg(feature = "m0")]
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

use fpline_core::hash::{Hasher, hash, keyed_hash};
use fpline_core::{Digest, WorldId};
use fpline_envelope::{
    Action, ActionBindings, ActionContext, ActionKey, ActionSpec, Disposition, Envelope, ExitCode,
    IdempotencyKey, JsonValue, Mode, PageScope, PageTokenCodec, Refusal, json,
};
use fpline_ledger::{
    Anchor, ContextHead, ContextId, DeltaRecord, F2Disposition, HeadWitness, LedgerStore, RepairPlan,
    ServedAnchor, ServedContextHead, publish_anchor,
};
use fpline_object::CasStore;
use fpline_projection::{
    DEFAULT_AMOUNT_SCALE, FilingFactRow, FilingQuery, ProjectionBatch, ProjectionCut,
    ProjectionEvent, ProjectionStore, RegisteredScale, TariffTextRow,
};
use fpline_registry::open_queue::OpenRegistry;
use fpline_registry::wording::{RenderContext, WordingLint};
use fpline_registry::{Idempotency, VerbClass, VerbEffect, VerbRow};

#[path = "anchor_diff.rs"]
mod diff;
#[path = "replay_verify.rs"]
mod replay;

const DEFAULT_OPEN_TOML: &str = include_str!("../../../registries/open.toml");
const REPLAY_REGISTRY_EPOCH: u64 = 1;
use fpline_runtime::region::{ChildFailure, NodeSupervisor};
use fpline_runtime::storage::{
    DurabilityClass, IntegrityCheck, OsDurableFs, admit_backend_support, publish_durable,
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

impl ServiceReply {
    /// Provenance refusals pin their cut even in the default service build.
    /// M0 screens also use this helper to attach calculation diagnostics.
    /// Keep the original exit, refusal and actions. Screens issue no certificate.
    pub(crate) fn map_screen(mut self, edit: impl FnOnce(&mut fpline_envelope::EnvelopeSpec)) -> Self {
        let mut spec = self.envelope.into_spec();
        edit(&mut spec);
        spec.certificate = None;
        spec.warnings.clear();
        self.envelope = Envelope::new(spec).expect("valid source-backed screen response");
        self
    }

    #[cfg(feature = "m0")]
    pub(crate) fn with_screen_inputs(self, data: BTreeMap<String, JsonValue>) -> Self {
        self.map_screen(|spec| {
            spec.anchor = data.get("input_anchor").and_then(JsonValue::as_str).map(str::to_owned);
            spec.data.extend(data);
        })
    }

    #[cfg(feature = "m0")]
    pub(crate) fn with_comparison(self, anchor: String, data: BTreeMap<String, JsonValue>) -> Self {
        self.map_screen(|spec| {
            spec.anchor = Some(anchor);
            spec.data.extend(data);
        })
    }

    pub(crate) fn at_screen_cut(self, anchor: &str) -> Self {
        self.map_screen(|spec| spec.anchor = Some(anchor.to_owned()))
    }
}

impl ServiceReply {
    // Only dispatch has both the final served cut and the authenticated caller.
    // Never reconstruct authority from a wire envelope or interpolate refusal prose.
    fn with_refusal_guidance(mut self, session: &VerifiedSession, req: &ServiceRequest) -> Self {
        // Some shared error constructors have no session, and can only propose
        // a generic explanation. Apply the actual grants to both wire copies.
        let operator = session.roles.contains(&ServiceRoleCap::OperatorRead);
        let public = session.roles.contains(&ServiceRoleCap::PublicRead);
        self.envelope.retain_refusal_actions(|action| match action.verb_id() {
            Some("doctor.run" | "log.show" | "filing.get") => operator,
            Some("explain.id" | "anchor.show" | "survey.source.check") => public,
            Some("anchor.diff") => public || operator,
            _ => true,
        });
        let Some(refusal) = self.envelope.refusal() else { return self };
        let fixes = refusal.fix();
        let code = refusal.code();
        if let Some(command) = fixes.iter().find_map(|action| {
            read_fix_command(action, req, code, self.envelope.anchor())
        }) {
            self.human.push_str("\nFix\n");
            self.human.push_str(&command);
        } else if let Some((disposition, reason)) = fixes.iter().find_map(|action| {
            Some((action.disposition().as_str(), action.reason_code()?))
        }) {
            self.human.push_str(&format!("\nDisposition {disposition} ({reason})"));
        } else {
            self.human.push_str(&format!("\nDisposition terminal (FPLINE-REF-{code:03})"));
        }
        self
    }
}

fn read_fix_command(
    action: &Action, req: &ServiceRequest, code: u16, cut: Option<&str>,
) -> Option<String> {
    use fpline_registry::{ActionArgument, ActionValue, FixAction, refusal_rules::render_bound_action};

    if action.disposition() != Disposition::ReadOrCompute || !matches!(action.key(), ActionKey::None)
        || action.bindings() != &ActionBindings::default()
    {
        return None;
    }
    let verb = action.verb_id()?;
    let args = action.args();
    let text = |name: &str| args.get(name).and_then(JsonValue::as_str);
    // Match complete read shapes. In particular doctor.run with an option
    // could rebuild projections and arbitrary flags could redirect the CLI.
    let eligible = match verb {
        "doctor.run" | "anchor.show" => args.is_empty(),
        "log.show" => args.is_empty()
            || (args.len() == 1 && text("context").and_then(ContextId::parse).is_some()),
        "explain.id" => args.len() == 1 && text("id")? == format!("FPLINE-REF-{code:03}"),
        "anchor.diff" => args.len() == 2 && action.anchor() == cut
            && text("from")? == cut? && text("to")? == cut?,
        "survey.source.check" => code == 342 && req.verb == verb && args.len() == 1
            && !text("source_key")?.is_empty(),
        "filing.get" => {
            let requested = req.args.get("fact_id").or_else(|| req.args.get("id"))?.as_str()?.trim();
            code == 221 && req.verb == verb && args.len() == 3
                && action.anchor() == cut && text("as_of")? == cut?
                && !requested.is_empty() && text("fact_id")? == requested
                && text("vintage")? == "latest-at-cut"
        }
        _ => false,
    };
    if !eligible { return None; }
    let arguments = args.iter().map(|(name, value)| Some(ActionArgument {
        name: name.clone(), value: ActionValue::Literal(value.as_str()?.to_owned()),
    })).collect::<Option<Vec<_>>>()?;
    let fix = FixAction { verb: verb.to_owned(), arguments };
    render_bound_action(&fix, &BTreeMap::new(), action.anchor()).ok().map(|rendered| rendered.cli_command)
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

/// Keep positions server-side. A token MAC protects integrity but does not hide
/// the sequence of records skipped by a visibility filter.
#[derive(Debug)]
struct LogPosition {
    anchor_digest: Digest,
    context: ContextId,
    next_seq: u64,
}

/// Separate bounded, non-consuming caches for log and anchor diff queries.
struct Continuations<T> {
    pages: BTreeMap<String, T>,
    order: VecDeque<String>,
}

#[test]
fn continuation_retention_is_bounded_and_duplicate_reads_do_not_evict() {
    let mut cache = Continuations::new();
    for index in 0..256 { cache.retain(index.to_string(), index); }
    cache.retain("0".to_owned(), 0);
    assert_eq!(cache.order.len(), 256);
    assert_eq!(cache.pages.get("0"), Some(&0));
    cache.retain("256".to_owned(), 256);
    assert_eq!(cache.pages.len(), 256);
    assert!(!cache.pages.contains_key("0"));
    assert_eq!(cache.pages.get("1"), Some(&1));
    assert_eq!(cache.pages.get("256"), Some(&256));
}

impl<T> Continuations<T> {
    fn new() -> Self {
        Self { pages: BTreeMap::new(), order: VecDeque::new() }
    }

    fn retain(&mut self, id: String, page: T) {
        if self.pages.contains_key(&id) { return; }
        if self.pages.len() >= 256 && let Some(oldest) = self.order.pop_front() {
            self.pages.remove(&oldest);
        }
        self.order.push_back(id.clone());
        self.pages.insert(id, page);
    }
}

pub(crate) struct StoredAnchor {
    anchor: Anchor,
    observed_at: i64,
}

const ALL_SERVICE_CONTEXTS: [ContextId; 12] = [
    ContextId::CellSrc, ContextId::CellFil, ContextId::CellReg, ContextId::CellScr,
    ContextId::CellFcst, ContextId::CellPost, ContextId::CellQuar, ContextId::CellDec,
    ContextId::CellGate, ContextId::CellAud, ContextId::CellMeas, ContextId::CellEp,
];
pub(crate) const STACK_LOCK_BYTES: &[u8] = include_bytes!("../../../franken-stack.lock");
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
    record_clock: Box<dyn crate::clock::RecordClock>,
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
    pub(crate) anchors: BTreeMap<String, StoredAnchor>,
    pub(crate) latest_anchor_id: Option<String>,
    pub(crate) prepared_repairs: BTreeMap<String, RepairPlan>,
    #[cfg(feature = "m0")]
    pub(crate) archive_monitor: Option<crate::archive_monitor::ArchiveReplay>,
    #[cfg(feature = "m0")]
    pub(crate) archive_history: Option<crate::archive_monitor::ArchiveReplay>,
    #[cfg(feature = "m1")]
    pub(crate) books_replay: Option<crate::books::Replay>,
    #[cfg(feature = "m1")]
    pub(crate) meter_plan: Option<crate::meters::Plan>,
    #[cfg(feature = "m1")]
    pub(crate) liquids_plan: Option<crate::liquids::Plan>,
    #[cfg(feature = "m3")]
    pub(crate) linepack: Option<crate::linepack::Linepack>,
    pub(crate) executed_repairs: BTreeMap<String, JsonValue>,
    pending_repair_anchor: bool,
    log_pages: Continuations<LogPosition>,
    diff_pages: Continuations<diff::Continuation>,
    pub(crate) certificates: BTreeMap<String, CertificateRecord>,
    #[cfg(feature = "m0")]
    pub(crate) forecasts: BTreeMap<String, crate::domain_verbs::StoredForecast>,
    #[cfg(feature = "m0")]
    pub(crate) receipt_sig_verifier: Option<Arc<dyn fpline_forecast::ReceiptSignatureVerifier + Send + Sync>>,
    #[cfg(feature = "m0")]
    pub(crate) role_catalog_count: usize,
    #[cfg(feature = "m0")]
    pub(crate) role_catalog_digest: Digest,
    #[cfg(feature = "m0")]
    pub(crate) forecast_verifier: Option<Box<dyn crate::forecast_verify::ForecastReadVerifier>>,
    #[cfg(feature = "m0")]
    pub(crate) skill_owner: Option<Box<dyn fpline_forecast::skill::SkillEvidenceOwner + Send + Sync>>,
    #[cfg(feature = "m0")]
    pub(crate) forecast_logs: crate::forecast_log::ForecastLogPolicies,
    #[cfg(feature = "m0")]
    pub(crate) filing_reads: Option<crate::filing_access::FilingReadConfig>,
    #[cfg(all(feature = "m0", feature = "m1"))]
    pub(crate) firm: Option<crate::firm::Pilot>,
    #[cfg(feature = "m0")]
    pub(crate) ratebase_closures: BTreeMap<String, fpline_ratebase::gate_rb05::ClosureCheckResult>,
    pub(crate) batches_projected: Vec<ProjectionBatch>,
    pub(crate) projection_warm_status: String,
    pub(crate) anchor_counter: u64,
    pub(crate) lane_secret: [u8; 32],
    pub(crate) stack_lock_digest: Digest,
    pub(crate) tz_snapshot_digest: Digest,
}

// Only omission (including the wire's optional null) selects manifest-only
// preparation. Never change which directory the operator asked us to use.
fn replay_destination(args: &BTreeMap<String, JsonValue>) -> Result<Option<&Path>, &'static str> {
    match args.get("destination") {
        None | Some(JsonValue::Null) => Ok(None),
        Some(JsonValue::String(value)) if !value.trim().is_empty() && !value.contains('\0') => {
            let path = Path::new(value);
            if path.components().any(|part| part == std::path::Component::ParentDir) {
                return Err("Backup destination must not contain parent traversal.");
            }
            Ok(Some(path))
        }
        _ => Err("Backup destination must be a nonblank directory path."),
    }
}

pub(crate) struct BackupOptions<'a> {
    destination: Option<&'a Path>,
    domain: &'a str,
    include_vault: bool,
}

// Check and prepare must agree before sealing any local files. Read-only
// verification may still inspect the primary, including an old local cut.
pub(crate) fn backup_options<'a>(
    primary: &Path, args: &'a BTreeMap<String, JsonValue>,
) -> Result<BackupOptions<'a>, (&'static str, &'static str, ExitCode)> {
    if ["source_dir", "target", "digest", "erb_id", "expected_digest"].iter().any(|key| args.contains_key(*key)) {
        return Err(("InvalidDestination", "Prepare takes an anchor and an optional backup destination.", ExitCode::Usage));
    }
    let destination = replay_destination(args).map_err(|m| ("InvalidDestination", m, ExitCode::Usage))?;
    let domain = optional_str_arg(args, "destination_domain", "backup-domain")
        .map_err(|m| ("InvalidDomain", m, ExitCode::Usage))?;
    let include_vault = optional_bool_arg(args, "include_blinding_vault", false)
        .map_err(|m| ("InvalidFlag", m, ExitCode::Usage))?;
    if domain.trim().is_empty() {
        return Err(("InvalidDomain", "Destination domain must not be blank.", ExitCode::Usage));
    }
    if let Some(dir) = destination {
        fpline_ledger::recovery::check_backup_destination(primary, dir, "primary-host", domain)
            .map_err(|_| ("BackupVerificationFailed",
                "Use a separate backup directory and failure domain outside the running service.", ExitCode::DomainLaw))?;
    }
    Ok(BackupOptions { destination, domain, include_vault })
}

fn create_private_dir_all(path: &Path) -> std::io::Result<()> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::DirBuilderExt;
        fs::DirBuilder::new().recursive(true).mode(0o700).create(path)
    }
    #[cfg(not(unix))]
    {
        fs::create_dir_all(path)
    }
}

impl ServiceNode {
    /// Open or initialize a `ServiceNode` under `data_dir`.
    pub fn open(
        role: ProcessRole,
        data_dir: &Path,
        world: WorldId,
        session_secret: [u8; 32],
        wording_toml: Option<&str>,
    ) -> Result<Self, String> {
        Self::open_with_clock(
            role,
            data_dir,
            world,
            session_secret,
            wording_toml,
            Box::new(crate::clock::SystemRecordClock),
        )
    }

    /// Open with a trusted record-time provider. Source publication, receipt,
    /// legal-decision and effective times remain independent input evidence.
    pub fn open_with_clock(
        role: ProcessRole,
        data_dir: &Path,
        world: WorldId,
        session_secret: [u8; 32],
        wording_toml: Option<&str>,
        record_clock: Box<dyn crate::clock::RecordClock>,
    ) -> Result<Self, String> {
        let mode = match &world {
            WorldId::Sim { .. } => Mode::Gym,
            WorldId::ShadowPublic { .. } | WorldId::ShadowOperator { .. } => Mode::Shadow,
            WorldId::Live { .. } => Mode::LiveAdvisory,
        };

        // Ledger startup creates private ancestors and persists each name
        // before descending. Pre-creating data_dir here would bypass that.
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
        create_private_dir_all(&ops_dir).map_err(|e| format!("create ops dir: {e}"))?;
        let lane_secret = load_or_create_lane_secret(&ops_dir, &session_secret)?;
        let mut osfs_init = OsDurableFs::new();
        let flush_mode = fpline_runtime::storage::DurableFs::flush_mode(&osfs_init);
        fpline_runtime::storage::DurableFs::flush_dir(&mut osfs_init, data_dir, flush_mode)
            .map_err(|e| format!("sync service data dir: {e}"))?;
        let anchors = load_anchors(data_dir, &world, &ledger)?;
        // Opening publishes an anchor before any deployment is installed. Under
        // a lower policy epoch than the retained cuts it could never be diffed.
        let policy_epoch = anchors.values().map(|stored| stored.anchor.policy_epoch).max().unwrap_or(1);
        let sessions = SessionAuthority::new(world, session_secret, policy_epoch);
        let mut persisted_anchor_counter = load_anchor_counter(&ops_dir);
        if let Some((counter, latest)) = anchors.iter()
            .filter_map(|(id, stored)| anchor_number(id).map(|number| (number, stored)))
            .max_by_key(|(number, _)| *number)
        {
            // Verify before draining queued work, reconciling retry keys or
            // publishing an anchor over an unexpectedly shortened history.
            ledger.verify_published_cut(&latest.anchor).map_err(|e| e.to_string())?;
            persisted_anchor_counter = persisted_anchor_counter.max(counter);
        }
        let ledger_total_seq: u64 = ALL_SERVICE_CONTEXTS.iter().map(|c| ledger.head(*c).seq).sum();
        persisted_anchor_counter = persisted_anchor_counter.max(ledger_total_seq);

        let mut node = Self {
            record_clock,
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
            #[cfg(feature = "m0")]
            archive_monitor: None,
            #[cfg(feature = "m0")]
            archive_history: None,
            #[cfg(feature = "m1")]
            books_replay: None,
            #[cfg(feature = "m1")]
            meter_plan: None,
            #[cfg(feature = "m1")]
            liquids_plan: None,
            #[cfg(feature = "m3")]
            linepack: None,
            executed_repairs: BTreeMap::new(),
            pending_repair_anchor: false,
            log_pages: Continuations::new(),
            diff_pages: Continuations::new(),
            certificates: BTreeMap::new(),
            #[cfg(feature = "m0")]
            forecasts: BTreeMap::new(),
            #[cfg(feature = "m0")]
            receipt_sig_verifier: None,
            #[cfg(feature = "m0")]
            role_catalog_count,
            #[cfg(feature = "m0")]
            role_catalog_digest,
            #[cfg(feature = "m0")]
            forecast_verifier: None,
            #[cfg(feature = "m0")]
            skill_owner: None,
            #[cfg(feature = "m0")]
            forecast_logs: Default::default(),
            #[cfg(feature = "m0")]
            filing_reads: None,
            #[cfg(all(feature = "m0", feature = "m1"))]
            firm: None,
            #[cfg(feature = "m0")]
            ratebase_closures: BTreeMap::new(),
            batches_projected: Vec::new(),
            projection_warm_status: "uninitialized".to_owned(),
            anchor_counter: persisted_anchor_counter,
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

    /// A committed gate key always has a ledger delta. Reconstruct those
    /// outcomes from the retained history even when a stale table claims
    /// a different winner. Other key families can have table-only state.
    fn reconcile_idempotency_from_ledger(&mut self) {
        for (ctx, prefix) in [
            // Rebuild the gate namespace before filling gaps from other
            // contexts. Optional-key writes can use a canonical key too.
            (ContextId::CellGate, "gtr"),
            (ContextId::CellSrc, "raw"),
            (ContextId::CellFil, "fil"),
            (ContextId::CellScr, "scr"),
            (ContextId::CellFcst, "fcst"),
            (ContextId::CellDec, "odr"),
            (ContextId::CellPost, "post"),
            (ContextId::CellMeas, "meas"),
            (ContextId::CellEp, "ep"),
        ] {
            let mut gate_keys = BTreeMap::new();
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
                        let record = StoredIdempotencyRecord {
                            key: key.to_owned(),
                            request_digest: req_digest.to_owned(),
                            origin_principal,
                            status_ref,
                            outcome_json,
                        };
                        if ctx == ContextId::CellGate && d.kind == "gate.record" {
                            gate_keys.entry(record.key.clone()).or_insert(record);
                        } else {
                            self.idempotency.insert_recovered(record);
                        }
                    }
                }
            }
            if ctx == ContextId::CellGate {
                self.idempotency.reconcile_gate_keys(self.sessions.active_world(), gate_keys);
            }
        }
    }

    /// Attempt a verified disposable `FMT-PROJ-1` warm start (`BD-955`, `SLO-SUB-08`);
    /// on any missing file, checksum error, scale mismatch, or HWM drift, discard the
    /// checkpoint and rebuild deterministically from the authoritative ledger (`INV-SUB-12`).
    fn restore_or_rebuild_projection_from_ledger(&mut self) -> Result<(), String> {
        let fil_head = self.ledger.head(ContextId::CellFil);
        let (expected_hwms, cut_heads) = self.projected_ledger_hwms();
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
                    // Verify every committed CELL-FIL / CELL-MEAS / CELL-EP batch's CAS source even on warm snapshot hit
                    // so missing/corrupt CAS roots fail closed on restart (BD-026, BD-110).
                    for ctx in crate::meas_ep::PROJECTED_CONTEXTS {
                        for batch in self.ledger.batches_for(ctx) {
                            if let Err(error) = self.project_context_batch(batch) {
                                self.projection.begin_rebuild(error.to_string());
                                return Err(error.to_string());
                            }
                        }
                    }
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

    /// Deterministically rebuild `self.projection` from the authoritative `LedgerStore`
    /// and seal it to `self.latest_anchor_id` (used at startup and after reviewed repair).
    /// Fails closed if any committed filing, measurement, or episode root cannot be decoded
    /// or verified against CAS.
    pub(crate) fn rebuild_projection_from_ledger(&mut self) -> Result<(), String> {
        let mut batches = Vec::new();
        let mut hwm: BTreeMap<String, u64> = BTreeMap::new();
        for ctx in crate::meas_ep::PROJECTED_CONTEXTS {
            for batch in self.ledger.batches_for(ctx) {
                match self.project_context_batch(batch) {
                    Ok(pb) => {
                        hwm.insert(pb.context.clone(), pb.seq);
                        batches.push(pb);
                    }
                    Err(error) => {
                        self.projection.begin_rebuild(error.to_string());
                        return Err(error.to_string());
                    }
                }
            }
        }
        let anchor_id = self
            .latest_anchor_id
            .clone()
            .unwrap_or_else(|| "anc_0000000000000000".to_owned());
        let cut = ProjectionCut::from_heads(anchor_id, hwm);
        self.projection
            .rebuild_from_log(&batches, cut)
            .map_err(|e| format!("rebuild projection from ledger: {e}"))?;
        self.batches_projected = batches;
        self.projection_warm_status = "rebuilt_from_log".to_owned();
        if self.ledger.is_degraded(ContextId::CellFil).is_none() {
            self.supervisor
                .set_projection_ready(self.ledger.head(ContextId::CellFil).seq);
        }
        let proj_dir = self.data_dir.join("projection");
        let _ = fs::create_dir_all(&proj_dir);
        if let Err(e) = self.projection.persist_warm_checkpoint(&proj_dir, "snapshot.fproj") {
            let msg = e.to_string();
            if msg.contains("byte cap") {
                self.projection_warm_status = "rebuilt_from_log:checkpoint_skipped_cap".to_owned();
            } else {
                return Err(format!("persist warm projection checkpoint: {msg}"));
            }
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

    /// Run an admitted source-owner operation against this node's existing
    /// stores. The caller supplies the resolved principal and trusted policy
    /// snapshots to the capture API while holding its policy-update lock.
    /// This Rust owner entry point performs no HTTP and mints no source grant.
    ///
    /// Reconcile committed source state even if the operation later refuses,
    /// for example because disclosure rights changed while a request was in
    /// flight. An anchor publication failure leaves its durable receipt/pending
    /// reservation available for authoritative recovery rather than dispatching
    /// the same request a second time.
    #[cfg(feature = "m0")]
    pub fn with_governed_capture<T>(
        &mut self,
        principal: fpline_claim::ScopeId,
        config: fpline_harvest::governor::GovernorConfig,
        initial_at: Instant,
        operation: impl FnOnce(
            &mut crate::harvest_store::GovernedCaptureStore<'_>,
        ) -> Result<T, crate::harvest_store::CaptureError>,
    ) -> Result<T, crate::harvest_store::CaptureError> {
        use crate::harvest_store::{CaptureError, CaptureScope, GovernedCaptureStore};

        if self.role != ProcessRole::Harvester
            || matches!(self.sessions.active_world(), WorldId::Sim { .. })
        {
            return Err(CaptureError::Invalid(
                "governed capture requires a Shadow or Live harvester owner",
            ));
        }
        let scope = CaptureScope {
            world: self.sessions.active_world().clone(),
            principal,
            producer: self.ledger.writer_owner(ContextId::CellSrc)
                .unwrap_or("fplined-CELL-SRC").to_owned(),
            code_revision: "m0-dev".into(),
            stack_lock_digest: self.stack_lock_digest,
        };
        let result = {
            let mut store = GovernedCaptureStore::recover(
                &mut self.ledger, &mut self.cas, scope, config, initial_at,
            )?;
            operation(&mut store)
        };
        if let Some(refusal) = self.ledger.is_degraded(ContextId::CellSrc) {
            let _ = self.supervisor.report_writer_failure(
                ContextId::CellSrc.as_str(),
                0,
                ChildFailure::PersistenceFault { detail: refusal.detail.clone() },
            );
            return match result {
                Err(error) => Err(error),
                Ok(_) => Err(CaptureError::Stopped),
            };
        }
        let head = self.ledger.head(ContextId::CellSrc);
        self.supervisor.record_verified_commit(ContextId::CellSrc.as_str(), head.seq)
            .map_err(|error| CaptureError::Publication(error.to_string()))?;
        let published = self.latest_anchor_id.as_deref()
            .and_then(|id| self.anchor_at(id))
            .is_some_and(|anchor| {
                anchor.contexts.get(&ContextId::CellSrc).copied()
                    .unwrap_or(ContextHead::GENESIS) == head
            });
        if !published {
            let time = self.ledger.batches_for(ContextId::CellSrc).last()
                .ok_or(CaptureError::Integrity("source head has no retained record-time evidence"))?
                .record_time;
            self.publish_current_anchor_with_evidence(time)
                .map_err(CaptureError::Publication)?;
        }
        result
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
            // A valid outbox checksum only protects the receipt. Verify the
            // separate object before advancing CELL-SRC. Older metadata-only
            // receipts (body_sha256/byte_len) are ineligible for raw reads.
            if pmap.contains_key("loopback_fixture") || pmap.contains_key("raw_sha256") {
                let Ok(manifest) = self.cas.verify_object(cas_digest) else {
                    return other(format!("unverified raw object in outbox {}", path.display()));
                };
                if pmap.get("raw_sha256").and_then(JsonValue::as_str) != Some(manifest.raw_sha256_hex().as_str())
                    || pmap.get("bytes").and_then(json_u64) != Some(manifest.total_bytes)
                {
                    return other(format!("raw object disagrees with outbox {}", path.display()));
                }
            }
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
        if args_contain_protected_flag_key(&req.args) {
            return self.reply_refusal_for(Some(&session), None, &req.verb, 307, "FlagAssertion",
                "Protected D-02 flags are hard-false and cannot be set or asserted by caller input.",
                ExitCode::Authorization, vec![]).with_refusal_guidance(&session, &req);
        }

        let reply = match req.verb.as_str() {
            "doctor.run" => self.handle_doctor(&session, &req.args),
            "log.verify" => self.handle_log_verify(&session, &req.args),
            "log.show" => self.handle_log_show(&session, &req.args),
            "anchor.show" => self.handle_anchor_show(&session, &req.args),
            "anchor.diff" => self.handle_anchor_diff(&session, &req.args),
            "repair.prepare" => {
                self.handle_repair_prepare(&session, &req.args, req.idempotency_key.as_deref())
            }
            "repair.check" => {
                self.handle_repair_check(&session, &req.args, req.idempotency_key.as_deref())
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
            "tariff.cos" => self.handle_tariff_cos(&session, &req.args),
            #[cfg(feature = "m0")]
            "tariff.hazard.run" => self.handle_tariff_hazard_run(&session, &req.args),
            #[cfg(feature = "m0")]
            "legal.exposure.show" => self.handle_legal_exposure_show(&session, &req.args),
            #[cfg(feature = "m0")]
            "legal.show" => self.handle_legal_show(&session, &req.args),
            #[cfg(all(feature = "m0", feature = "m1"))]
            "firm.right.show" | "firm.event.list" | "firm.ladder.show" => self.handle_firm(&session, &req.verb, &req.args),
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
            "forecast.show" => self.handle_forecast_show(&session, &req.args),
            #[cfg(feature = "m0")]
            "forecast.receipt.record" => self.handle_forecast_receipt_record(&session, &req.args, req.idempotency_key.as_deref()),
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
            "stamp.draft.check" => self.handle_stamp_draft_check(&session, &req.args, req.idempotency_key.as_deref()),
            "packet.prepare" => {
                self.handle_packet_prepare(&session, &req.args, req.idempotency_key.as_deref())
            }
            "packet.check" => {
                self.handle_packet_check(&session, &req.args, req.idempotency_key.as_deref())
            }
            #[cfg(feature = "m1")]
            "effect.list" | "effect.status" => self.effect_docket(&session, &req.verb, &req.args),
            #[cfg(feature = "m1")]
            "effect.withdraw" => self.withdraw_effect(&session, &req.verb, &req.args, req.idempotency_key.as_deref()),
            "effect.check" => {
                self.handle_effect_check(&session, &req.args, req.idempotency_key.as_deref())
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
            "oracle.verify" => self.handle_oracle_verify(&session, &req.args),
            "gate.check" => self.handle_gate_check(&session, &req.args),
            "gate.run" => self.handle_gate_run(&session, &req.args),
            #[cfg(feature = "m1")]
            "tariff.bill.prepare" | "tariff.bill.check" =>
                self.tariff_preparation(&session, &req.verb, "bill", &req.args, req.idempotency_key.as_deref()),
            #[cfg(feature = "m1")]
            "tariff.true_up.prepare" | "tariff.true_up.check" =>
                self.tariff_preparation(&session, &req.verb, "trueup", &req.args, req.idempotency_key.as_deref()),
            #[cfg(feature = "m1")]
            "batch.apportionment.prepare" | "batch.apportionment.check" =>
                self.batch_preparation(&session, &req.verb, "apr", &req.args, req.idempotency_key.as_deref()),
            #[cfg(feature = "m1")]
            "batch.cycle.prepare" | "batch.cycle.check" =>
                self.batch_preparation(&session, &req.verb, "cyc", &req.args, req.idempotency_key.as_deref()),
            #[cfg(feature = "m1")]
            "prover.ppa.prepare" => self.prepare_ppa(&session, &req.args, req.idempotency_key.as_deref()),
            #[cfg(feature = "m1")]
            "prover.ppa.check" => self.check_ppa(&session, &req.verb, &req.args, req.idempotency_key.as_deref()),
            #[cfg(feature = "m1")]
            "prover.lauf_posterior.run" => self.run_meters(&session, &req.verb, &req.args),
            #[cfg(feature = "m1")]
            "batch.apportionment.show" | "batch.position.show" | "batch.qbank.show" | "batch.linefill.show" =>
                self.show_liquids(&session, &req.verb, &req.args),
            #[cfg(feature = "m3")]
            "linepack.solve.run" | "linepack.whatif.run" | "linepack.inventory.get" | "linepack.capacity.run" | "linepack.surge.check"
            | "linepack.contract.explain" =>
                self.run_linepack(&session, &req.verb, &req.args),
            #[cfg(feature = "m1")]
            "prover.fuel.show" if req.args.get("system").and_then(JsonValue::as_str).is_some_and(|s| s.starts_with("sys_")) =>
                self.run_meters(&session, &req.verb, &req.args),
            #[cfg(all(feature = "m0", feature = "m1"))]
            "prover.fuel.show" => self.run_retention(&session, &req.args),
            #[cfg(all(feature = "m0", feature = "m1"))]
            "tariff.capture.show" => self.run_tariff_capture(&session, &req.args),
            #[cfg(feature = "m1")]
            "books.book.list" | "books.slot.check" | "books.slot.show"
            | "books.trial_balance.show" | "books.trial_balance.explain"
            | "books.metric.run" | "books.metric_bridge.run" | "books.close.status" => self.handle_books(&session, &req.verb, &req.args),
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
            "meas.vintage.commit" => self.handle_meas_vintage_commit(
                &session,
                &req.args,
                req.idempotency_key.as_deref(),
            ),
            "meas.close.commit" => self.handle_meas_close_commit(
                &session,
                &req.args,
                req.idempotency_key.as_deref(),
            ),
            "meas.vintage.query" => self.handle_meas_vintage_query(&session, &req.args),
            "ep.root.publish" => self.handle_ep_root_publish(
                &session,
                &req.args,
                req.idempotency_key.as_deref(),
            ),
            "ep.leaderboard.query" => self.handle_ep_leaderboard_query(&session, &req.args),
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
            "survey.raw.get" => self.handle_survey_raw_get(&session, &req.args),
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
            "survey.coverage.show" if req.idempotency_key.is_some() => self.reply_refusal(
                "survey.coverage.show", 201, "UnexpectedKey", "This read takes no idempotency key.", ExitCode::Usage, vec![]),
            #[cfg(feature = "m0")]
            "survey.coverage.show" => self.handle_survey_coverage_show(&session, &req.args),
            #[cfg(feature = "m0")]
            "survey.source.show" => self.handle_survey_source_show(&session, &req.args),
            #[cfg(feature = "m0")]
            "survey.terms.show" => self.handle_survey_terms_show(&session, &req.args),
            "survey.provenance.show" => self.handle_survey_provenance_show(&session, &req.args),
            #[cfg(feature = "m0")]
            "survey.vintage.list" => self.handle_survey_vintage_list(&session, &req.args),
            #[cfg(feature = "m0")]
            "survey.vintage.diff" => self.handle_survey_vintage_diff(&session, &req.args),
            #[cfg(feature = "m0")]
            "survey.vintage.get" => self.handle_survey_vintage_get(&session, &req.args),
            #[cfg(feature = "m0")]
            "reg.show" => self.handle_reg_show(&session, &req.args),
            #[cfg(feature = "m0")]
            "reg.diff" => self.handle_reg_diff(&session, &req.args),
            #[cfg(feature = "m0")]
            "reg.list" => self.handle_reg_list(&session, &req.args),
            "replay.bundle.prepare" => {
                self.handle_replay_bundle_prepare(&session, &req.args, req.idempotency_key.as_deref())
            }
            "replay.bundle.check" => {
                self.handle_replay_bundle_check(&session, &req.args, req.idempotency_key.as_deref())
            }
            "replay.bundle.show" => self.handle_replay_bundle_show(&session, &req.args),
            "replay.bundle.verify" => self.handle_replay_bundle_verify(&session, &req.args),
            "replay.verify" => self.handle_replay_verify(&session, &req.args, req.idempotency_key.as_deref()),
            "replay.restore.run" => {
                self.handle_replay_restore_run(&session, &req.args, req.idempotency_key.as_deref())
            }
            _ => self.reply_refusal_for(Some(&session), None, "service.dispatch", 201, "UnknownVerb", "Requested service verb is not installed in this M0 build.", ExitCode::Usage, vec![]),
        };
        reply.with_refusal_guidance(&session, &req)
    }

    /// Diagnosis, quarantine and repair must observe the same committed history.
    pub(crate) fn inspect_context_segment(&self, ctx: ContextId) -> Result<(F2Disposition, Vec<u8>), String> {
        self.ledger.inspect_active_segment(ctx).map_err(|error| error.to_string())
    }

    /// §44.6 `fpline doctor`: fast non-mutating check returning `{id, status, evidence, fix}` rows,
    /// plus RepairAdmin-gated `--rebuild-projections` recovery when drift or rebuild is requested.
    pub(crate) fn handle_doctor(&mut self, session: &VerifiedSession, args: &BTreeMap<String, JsonValue>) -> ServiceReply {
        if let Err(e) = self.sessions.require_role(session, ServiceRoleCap::OperatorRead) { return self.reply_auth_err("doctor.run", &e); }
        let rebuild_req = match optional_bool_arg(args, "rebuild_projections", false) {
            Ok(v) => v,
            Err(m) => return self.reply_refusal("doctor.run", 201, "InvalidFlag", m, ExitCode::Usage, vec![]),
        };
        if rebuild_req {
            if let Err(e) = self.sessions.require_role(session, ServiceRoleCap::RepairAdmin) { return self.reply_auth_err("doctor.run", &e); }
            if let Err(e) = self.rebuild_projection_from_ledger() {
                return self.reply_refusal_for(Some(session), None, "doctor.run", 541, "ProjectionRebuildFailed", &e, ExitCode::Degraded, vec![]);
            }
        }
        let backend_str = self.projection.backend_kind().as_str();
        let profile_str = match self.projection.backend_kind() {
            fpline_projection::ProjectionBackendKind::Fsqlite => "m0",
            fpline_projection::ProjectionBackendKind::SegmentsOnly => "m0-kill-fsql",
        };
        let (support, backend, [durability, deployment]) = self.doctor_backend();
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
        let proj_row = self.doctor_projection();
        let (ob_ledger, _, post_conserved) = self.replay_cell_post_obligations();
        let persisted_ids = self.persisted_obligation_ids(&ob_ledger, None);
        let (q_status, q_detail, q_fix) = match (ob_ledger.check_quiescence(&persisted_ids), post_conserved) {
            (Ok(()), true) => ("pass", format!("quiescent=true live={} conserved=true", ob_ledger.list(true).len()), "none"),
            (Err(r), _) => ("fail", r.to_string(), "fpline log verify --context CELL-POST"),
            (Ok(()), false) => ("fail", "CELL-POST obligation conservation check failed".to_owned(), "fpline repair prepare --context CELL-POST"),
        };
        let mut checks = vec![
            doctor_row("CHK-PROFILE-01", "pass", &format!("active_profile={profile_str}, projection_backend={backend_str}"), "none"),
            durability,
            deployment,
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
        data.insert("backend_manifest".into(), backend);
        data.insert("projections_rebuilt".into(), JsonValue::Bool(rebuild_req));
        data.insert("checks".into(), JsonValue::Array(checks));
        let anchor = self.latest_anchor_id.clone();
        self.reply_ok("doctor.run", anchor, data, format!("doctor: profile={profile_str} backend={backend_str} deployment_support={support} ledger_ok={ledger_ok} rebuilt={rebuild_req}"))
    }

    fn doctor_backend(&self) -> (&'static str, JsonValue, [JsonValue; 2]) {
        let manifest = self.ledger.backend_manifest();
        let digest = self.ledger.backend_manifest_digest();
        // The opened ledger supplies candidate evidence only. Neither a caller
        // nor this host can supply the independent BD-109 qualification.
        let (support, reason) = admit_backend_support(manifest, digest, true, None);
        #[cfg(unix)]
        let device = self.ledger.verified_backend_device().ok();
        #[cfg(not(unix))]
        let device: Option<u64> = None;
        let (status, fix) = if device.is_some() {
            ("warn", "Run BD-109 power-loss qualification before claiming durable production status.")
        } else {
            ("fail", "Verify the ledger directory and writer lock identity before resuming writes.")
        };
        let evidence = format!(
            "os={} arch={} fs={} device={} flush={} manifest={} support={support} (OPEN-SUB-13: candidate-only pending BD-109)",
            manifest.os, manifest.arch, manifest.filesystem_label,
            device.map_or_else(|| "unverified".to_owned(), |d| d.to_string()),
            manifest.flush_mode.as_str(), digest.to_hex()
        );
        let fields = BTreeMap::from([
            ("os".into(), JsonValue::string(&manifest.os)),
            ("arch".into(), JsonValue::string(&manifest.arch)),
            ("filesystem_label".into(), JsonValue::string(&manifest.filesystem_label)),
            ("flush_mode".into(), JsonValue::string(manifest.flush_mode.as_str())),
            ("support_status".into(), JsonValue::string(manifest.support_status.as_str())),
            ("digest".into(), JsonValue::string(digest.to_hex())),
            ("device".into(), device.map_or(JsonValue::Null, JsonValue::unsigned)),
            ("reference_host".into(), JsonValue::Null),
            ("deployment_support".into(), JsonValue::string(support)),
            ("support_reason".into(), JsonValue::string(reason)),
        ]);
        // §44.6 distinguishes a working candidate from a qualified deployment.
        let deployment = doctor_row(
            "CHK-DEPLOYMENT-SUPPORT",
            if support == "supported" && device.is_some() { "pass" } else { "fail" },
            &format!("support={support} reason={reason} manifest={}", digest.to_hex()),
            "Require a matching GATE-TRENCH-LAB-01 qualification and support ADR before deployment.",
        );
        let durability = doctor_row("CHK-DURABILITY-01", status, &evidence, fix);
        (support, JsonValue::Object(fields), [durability, deployment])
    }

    /// Non-mutating §39.11 F2 verification; quarantines proven uncommitted F2(a) torn tail
    /// while preserving its bytes; never auto-repairs F2(b) or F2(c).
    pub(crate) fn handle_log_verify(&mut self, session: &VerifiedSession, args: &BTreeMap<String, JsonValue>) -> ServiceReply {
        if let Err(e) = self.sessions.require_role(session, ServiceRoleCap::OperatorRead) { return self.reply_auth_err("log.verify", &e); }
        let ctx_str = match optional_str_arg(args, "context", "CELL-FIL") { Ok(v) => v, Err(msg) => return self.reply_refusal("log.verify", 201, "InvalidContext", msg, ExitCode::Usage, vec![]) };
        let Some(ctx) = ContextId::parse(ctx_str) else { return self.reply_refusal("log.verify", 201, "InvalidContext", "Unknown ledger context identifier.", ExitCode::Usage, vec![]); };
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
                    if let Err(e) = create_private_dir_all(&qdir) { return self.reply_refusal("log.verify", 542, "QuarantineWriteFailed", &format!("failed creating quarantine dir: {e}"), ExitCode::Degraded, vec![]); }
                    if !fs::symlink_metadata(&qdir).is_ok_and(|meta| meta.is_dir()) {
                        return self.reply_refusal("log.verify", 542, "QuarantineWriteFailed", "Quarantine must be a local directory.", ExitCode::Degraded, vec![]);
                    }
                    // A subsequent tear can occur at the same offset. Retain
                    // distinct evidence and verify identical retries in place.
                    let digest = hash(tail_bytes);
                    let qname = format!(
                        "torn-{}-{}-{}.bin",
                        ctx.as_str().to_ascii_lowercase(),
                        torn_offset,
                        digest.to_hex(),
                    );
                    let mut osfs = OsDurableFs::default();
                    use fpline_runtime::storage::DurableFs;
                    let mode = osfs.flush_mode();
                    if let Err(e) = osfs.flush_dir(&self.data_dir, mode) {
                        return self.reply_refusal("log.verify", 542, "QuarantineWriteFailed", &format!("failed syncing quarantine directory entry: {e}"), ExitCode::Degraded, vec![]);
                    }
                    if let Err(e) = publish_durable_with_fs(
                        &mut osfs,
                        &qdir,
                        &qname,
                        tail_bytes,
                        IntegrityCheck::Blake3(digest),
                        DurabilityClass::Durable,
                        true,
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

    fn invalid_log_cursor(&self, session: &VerifiedSession) -> ServiceReply {
        // OperatorRead is checked before any cursor lookup. Never disclose
        // whether a rejected cursor exists, its owner, position or context.
        let restart = self.build_read_action(session, "log.show", BTreeMap::new(),
            "Start a new operator log read at the current published cut.");
        self.reply_refusal_with_actions(
            "log.show", 305, "WorldMismatch",
            "The continuation is unavailable for this query or session. Start a fresh read.",
            ExitCode::Authorization, vec![], restart.into_iter().collect(),
        )
    }

    /// A log page and its envelope refer to the same retained publication.
    pub(crate) fn handle_log_show(&mut self, session: &VerifiedSession, args: &BTreeMap<String, JsonValue>) -> ServiceReply {
        if let Err(e) = self.sessions.require_role(session, ServiceRoleCap::OperatorRead) { return self.reply_auth_err("log.show", &e); }
        let visible = |batch: &fpline_ledger::LedgerBatch| {
            // Archive batch IDs and counts can disclose a guarded admission.
            !batch.deltas.iter().any(|delta| delta.kind.starts_with("filing.admitted")
                || matches!(delta.kind.as_str(), "legal.admitted" | "legal.admitted.fact-archive"))
        };
        let summary = |b: &fpline_ledger::LedgerBatch| JsonValue::Object(BTreeMap::from([
            ("context".into(), JsonValue::string(b.context.as_str())),
            ("seq".into(), JsonValue::unsigned(b.seq)),
            ("batch_id".into(), JsonValue::string(&b.batch_id)),
            ("batch_digest".into(), JsonValue::string(b.digest().to_hex())),
            ("delta_count".into(), JsonValue::unsigned(b.deltas.len() as u64)),
        ]));
        if let Some(batch) = args.get("batch") {
            let ctx = args.get("context").and_then(JsonValue::as_str).and_then(ContextId::parse);
            let id = batch.as_str().filter(|s| !s.trim().is_empty() && !s.chars().any(char::is_control));
            let (Some(ctx), Some(id), 2) = (ctx, id, args.len()) else {
                return self.reply_refusal("log.show", 201, "InvalidBatchLookup",
                    "Supply exactly one context and batch ID without paging.", ExitCode::Usage, vec![]);
            };
            let Ok(matches) = self.ledger.verified_batch_matches(ctx, id) else {
                return self.reply_refusal("log.show", 542, "WriterDegraded",
                    "Cannot verify the committed cut for this lookup.", ExitCode::Degraded, vec![]);
            };
            // Apply the ordinary log visibility rule before counting matches.
            // Neither a hidden record nor a staged write authorizes a retry.
            let mut rows = matches.filter(|b| visible(b));
            let found = rows.next();
            if rows.next().is_some() {
                return self.reply_refusal("log.show", 505, "Indeterminate",
                    "Multiple committed records match this ID. Do not retry.", ExitCode::Indeterminate, vec![]);
            }
            let (status, message) = match found {
                Some(_) => ("committed", "Batch committed."),
                None => ("no_visible_match", "No visible committed match. A retry may still duplicate a write."),
            };
            let data = BTreeMap::from([
                ("context".into(), JsonValue::string(ctx.as_str())),
                ("pinned_max_seq".into(), JsonValue::unsigned(self.ledger.head(ctx).seq)),
                ("batch_status".into(), JsonValue::string(status)),
                ("batches".into(), JsonValue::Array(found.into_iter().map(summary).collect())),
                ("next_cursor".into(), JsonValue::Null),
            ]);
            return self.reply_ok("log.show", self.latest_anchor_id.clone(), data, message.to_owned());
        }
        let limit = match args.get("limit") {
            None | Some(JsonValue::Null) => 10u64,
            Some(v) => match json_u64(v) {
                Some(n) => n.clamp(1, 100),
                None => {
                    return self.reply_refusal("log.show", 201, "InvalidLimit", "log show --limit must be a positive unsigned integer.", ExitCode::Usage, vec![]);
                }
            },
        };

        if args.keys().any(|name| !matches!(name.as_str(), "context" | "cursor" | "limit" | "as_of")) {
            return self.reply_refusal_for(Some(session), None, "log.show", 201, "InvalidArgument",
                "Unknown log page argument.", ExitCode::Usage, vec![]);
        }
        let as_of = match args.get("as_of") {
            None | Some(JsonValue::Null) => None,
            Some(value) => {
                let Some(id) = value.as_str().filter(|s| fpline_ledger::anchor::anchor_number(s).is_some()) else {
                    return self.reply_refusal_for(Some(session), None, "log.show", 201, "InvalidAnchor",
                        "Use a canonical anchor ID for --as-of.", ExitCode::Usage, vec![]);
                };
                Some(id)
            }
        };
        let codec = PageTokenCodec::new(self.lane_secret);
        let reader = keyed_hash(&self.lane_secret,
            format!("fpline.log.reader/1\0{}", session.principal_id).as_bytes()).to_hex();
        // The context and sequence are bound by the opaque position handle.
        // Page size may change without changing the authorized query.
        let query = hash(format!("fpline.log.show.seq/1\0{}\0{:?}\0{}",
            session.world, session.roles, session.surface.as_str()).as_bytes());
        let (ctx, anchor, start_seq) = if let Some(value) = args.get("cursor") {
            let Some(cursor) = value.as_str().and_then(|s| s.strip_prefix("cur_")).and_then(|token| {
                codec.resume_at_pinned_cut(token, &reader, session.policy_epoch, query).ok()
            }) else { return self.invalid_log_cursor(session) };
            let Some(position) = self.log_pages.pages.get(cursor.sort_key()) else {
                return self.invalid_log_cursor(session);
            };
            let Some(anchor) = self.anchor_at(cursor.scope().anchor()) else {
                return self.invalid_log_cursor(session);
            };
            if position.anchor_digest != anchor.digest()
                || as_of.is_some_and(|id| id != anchor.anchor_id)
                || args.get("context").is_some_and(|v| v.as_str() != Some(position.context.as_str())) {
                return self.invalid_log_cursor(session);
            }
            (position.context, anchor, position.next_seq)
        } else {
            let ctx_str = match optional_str_arg(args, "context", "CELL-FIL") { Ok(v) => v, Err(msg) => return self.reply_refusal("log.show", 201, "InvalidContext", msg, ExitCode::Usage, vec![]) };
            let Some(ctx) = ContextId::parse(ctx_str) else { return self.reply_refusal("log.show", 201, "InvalidContext", "Unknown ledger context identifier.", ExitCode::Usage, vec![]); };
            let Some(anchor) = as_of.or(self.latest_anchor_id.as_deref()).and_then(|id| self.anchor_at(id)) else {
                if as_of.is_some() {
                    return self.reply_refusal_for(Some(session), None, "log.show", 561, "StaleAnchor",
                        "The requested log anchor is unknown or retired.", ExitCode::Conflict, vec![]);
                }
                return self.reply_refusal_for(Some(session), None, "log.show", 542, "WriterDegraded",
                    "No verified published cut is available for this log read.", ExitCode::Degraded, vec![]);
            };
            (ctx, anchor, 1)
        };
        let pinned_max = anchor.contexts.get(&ctx).map_or(0, |head| head.seq);
        let anchor_id = anchor.anchor_id.clone();

        let all_batches = self.ledger.batches_for(ctx);
        let mut page = Vec::new();
        let mut last_returned = start_seq.saturating_sub(1);
        let start = all_batches.partition_point(|batch| batch.seq < start_seq);
        for b in all_batches[start..].iter().take_while(|batch| batch.seq <= pinned_max) {
            // Legal and extracted filing histories use their typed readers.
            // Advance across hidden batches even when the visible page is full
            // so a hidden-only suffix cannot create an empty continuation.
            if !visible(b) {
                last_returned = b.seq;
                continue;
            }
            if page.len() as u64 >= limit {
                break;
            }
            last_returned = b.seq;
            page.push(summary(b));
        }

        let next_cursor = if last_returned < pinned_max {
            let Ok(scope) = PageScope::new(&anchor_id, reader, session.policy_epoch, query) else {
                return self.invalid_log_cursor(session);
            };
            let position = LogPosition {
                anchor_digest: anchor.digest(), context: ctx, next_seq: last_returned + 1,
            };
            let handle = keyed_hash(&self.lane_secret,
                format!("fpline.log.position/1\0{scope:?}\0{position:?}").as_bytes()).to_hex();
            let Ok(token) = codec.issue(&scope, &handle) else { return self.invalid_log_cursor(session) };
            self.log_pages.retain(handle, position);
            Some(format!("cur_{token}"))
        } else {
            None
        };

        let mut data = BTreeMap::new();
        data.insert("context".into(), JsonValue::string(ctx.as_str()));
        data.insert("pinned_max_seq".into(), JsonValue::unsigned(pinned_max));
        data.insert("batches".into(), JsonValue::Array(page));
        data.insert("next_cursor".into(), next_cursor.map_or(JsonValue::Null, JsonValue::string));
        self.reply_ok("log.show", Some(anchor_id), data, format!("log show {} up to seq {}", ctx.as_str(), pinned_max))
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
                        ContextId::CellMeas,
                        ContextId::CellEp,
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
        // An operator can date a missing forecast even when no registration
        // exists at this cut. Never substitute the local wall clock.
        if session.roles.contains(&ServiceRoleCap::OperatorRead) {
            data.insert("cut_earliest_unix_secs".into(),
                JsonValue::Number(anchor.record_time.supported().earliest().unix_seconds().to_string()));
        }
        data.insert("clear_heads".into(), JsonValue::Object(clear_heads));
        data.insert("opaque_commitments".into(), JsonValue::Object(opaque_commitments));
        self.reply_ok("anchor.show", Some(served.anchor_id.clone()), data, format!("anchor {}", served.anchor_id))
    }


    /// `fpline repair prepare`: compute immutable reviewed repair plan digest bound to current heads.
    fn handle_repair_prepare(&mut self, session: &VerifiedSession, args: &BTreeMap<String, JsonValue>, idem_key: Option<&str>) -> ServiceReply {
        if let Err(e) = self.sessions.require_role(session, ServiceRoleCap::RepairAdmin) { return self.reply_auth_err("repair.prepare", &e); }
        if let Err(e) = self.sessions.require_interactive_human(session) { return self.reply_auth_err("repair.prepare", &e); }
        if let Some(refusal_reply) = self.repair_prepare_preflight_refusal(session, args, idem_key) {
            return refusal_reply;
        }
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

    #[allow(clippy::result_large_err)]
    pub(crate) fn compute_repair_candidate(&self, args: &BTreeMap<String, JsonValue>, affected: Vec<String>) -> Result<(ContextId, F2Disposition, RepairPlan), ServiceReply> {
        let ctx_str = optional_str_arg(args, "context", "CELL-FIL").map_err(|m| self.reply_refusal("repair.prepare", 201, "InvalidContext", m, ExitCode::Usage, vec![]))?;
        let Some(ctx) = ContextId::parse(ctx_str) else { return Err(self.reply_refusal("repair.prepare", 201, "InvalidContext", "Unknown context for repair prepare.", ExitCode::Usage, vec![])); };
        let (disp, _) = self.inspect_context_segment(ctx).map_err(|e| self.reply_refusal("repair.prepare", 542, "RepairInspectFailed", &e, ExitCode::Degraded, vec![]))?;
        let eff = match disp {
            F2Disposition::Healthy { context, last_seq, head_digest, source_digest, .. } => F2Disposition::StoppedPossiblyCommitted { context, verified_prefix_seq: last_seq, verified_head_digest: head_digest, damaged_seq: last_seq + 1, source_digest, reason: "operator-reviewed segment generation roll".into() },
            other => other,
        };
        let plan = self.ledger.compute_repair_plan(ctx, &eff, affected).map_err(|e| self.reply_refusal("repair.prepare", 542, "RepairPrepareFailed", &e.to_string(), ExitCode::Degraded, vec![]))?;
        Ok((ctx, eff, plan))
    }

    #[allow(clippy::result_large_err)]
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

        // A reviewed repair can retire a corrupt, future-dated suffix. Check
        // the heads it will retain, while observing the clock before any switch.
        let evidence = match self.record_clock.observe().and_then(|evidence| {
            self.check_record_time_at_retained_heads(evidence, Some(&plan))?;
            Ok(evidence)
        }) {
            Ok(evidence) => evidence,
            Err(error) => return self.reply_refusal_for(
                Some(session), Some(plan.context.as_str()), "repair.run", 542,
                "ClockUnavailable", &error, ExitCode::Degraded, vec![],
            ),
        };
        let receipt = match self.ledger.repair_run(&plan, approved_digest) {
            Ok(r) => r,
            Err(e) => {
                if e.exit_code() == 6 { return self.reply_refusal_for(Some(session), Some(plan.context.as_str()), "repair.run", 561, "StaleAnchor", &e.to_string(), ExitCode::Conflict, vec![]); }
                return self.reply_refusal_for(Some(session), Some(plan.context.as_str()), "repair.run", 542, "RepairRunFailed", &e.to_string(), ExitCode::Degraded, vec![]);
            }
        };
        if receipt.context == ContextId::CellGate {
            // A reviewed repair may have retired a suffix of the gate log.
            self.reconcile_idempotency_from_ledger();
        }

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

        if let Err(e) = self.publish_current_anchor_with_evidence(evidence) {
            return self.reply_refusal_for(
                Some(session),
                Some(receipt.context.as_str()),
                "repair.run",
                505,
                "Indeterminate",
                &format!("repair switched generation {} but anchor publish failed: {e}", receipt.new_generation),
                ExitCode::Indeterminate,
                vec![],
            );
        }
        self.pending_repair_anchor = false;
        if let Err(e) = self.rebuild_projection_from_ledger() {
            return self.reply_refusal_for(
                Some(session),
                Some(receipt.context.as_str()),
                "repair.run",
                541,
                "ProjectionRebuildFailed",
                &e,
                ExitCode::Degraded,
                vec![],
            );
        }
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
        for (staged, record_kind, inline, title, why) in [
            ("staged_rss_sha256", "ecollection_rss", "raw_rss", "InvalidStagedRss",
                "Staged RSS requires keyed ecollection_rss ingest without raw_rss on a Shadow or Live Unix m0 daemon."),
            ("staged_xbrl_sha256", "xbrl_instance", "raw_xbrl", "InvalidStagedFiling",
                "A staged filing requires keyed xbrl_instance ingest without raw_xbrl on a Shadow or Live Unix m0 daemon."),
        ] {
            if !args.contains_key(staged) { continue; }
            if let Err(e) = self.sessions.require_role(session, ServiceRoleCap::OperatorRead) {
                return self.reply_auth_err("filing.ingest", &e);
            }
            if !cfg!(all(feature = "m0", unix))
                || args.get("record_kind").and_then(JsonValue::as_str) != Some(record_kind)
                || args.contains_key(inline) || idem_key.is_none()
                || matches!(session.world, WorldId::Sim { .. })
            {
                return self.reply_refusal("filing.ingest", 201, title, why, ExitCode::Usage, vec![]);
            }
        }

        #[cfg(feature = "m0")]
        if matches!(args.get("record_kind"), None | Some(JsonValue::Null) | Some(JsonValue::String(_)) if args.get("record_kind").and_then(JsonValue::as_str).unwrap_or("fact") == "fact")
            && args.get("fact_id").and_then(JsonValue::as_str)
                .map(str::trim)
                .is_some_and(crate::filing_access::is_extracted_fact_id)
        {
            return self.reply_refusal(
                "filing.ingest",
                201,
                "ReservedFilingIdentity",
                "Content-addressed ff_ identities are created by source-backed filing admission.",
                ExitCode::Usage,
                vec![],
            );
        }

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

        #[allow(clippy::result_large_err)]
        let opt_s = |k, d| optional_str_arg(args, k, d).map(str::to_owned).map_err(|m| self.reply_refusal("filing.ingest", 201, "InvalidTariffField", m, ExitCode::Usage, vec![]));
        #[allow(clippy::result_large_err)]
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
            #[cfg(feature = "m0")]
            let gtext = {
                let combined = format!("{title}\n{body}");
                match self.check_gtext_quarantine("filing.ingest", args, hash(combined.as_bytes()), &tariff_id, combined.as_bytes(), &section_id) {
                    Ok(v) => v,
                    Err(r) => return r,
                }
            };
            let mut doc_map = BTreeMap::from([("tariff_id".into(), JsonValue::string(&tariff_id)), ("pipeline_id".into(), JsonValue::string(&pipeline_id)), ("section_id".into(), JsonValue::string(&section_id)), ("title".into(), JsonValue::string(&title)), ("body".into(), JsonValue::string(&body)), ("effective_utc_ns".into(), JsonValue::Number(effective_utc_ns.to_string()))]);
            let Ok(cas_bytes) = json::encode(&JsonValue::Object(doc_map.clone())) else { return self.reply_refusal("filing.ingest", 201, "InvalidTariffDoc", "cannot encode tariff_doc", ExitCode::Usage, vec![]); };
            let (cas_m, _) = match self.cas.put_bytes(&cas_bytes) { Ok(v) => v, Err(e) => return self.reply_refusal("filing.ingest", 542, "CasWriteFailed", &e.to_string(), ExitCode::Degraded, vec![]) };
            let head = self.ledger.head(ContextId::CellFil);
            #[allow(unused_mut)]
            let mut data = BTreeMap::from([("already_prepared".into(), JsonValue::Bool(false)), ("tariff_id".into(), JsonValue::string(&tariff_id)), ("seq".into(), JsonValue::unsigned(head.seq + 1)), ("cas_root".into(), JsonValue::string(cas_m.root.to_hex()))]);
            #[cfg(feature = "m0")]
            data.insert("g_text_quarantine".into(), gtext);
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
        if args.get("fact_id").and_then(JsonValue::as_str)
            .map(str::trim)
            .is_some_and(crate::filing_access::is_extracted_fact_id)
        {
            return self.reply_refusal(
                "filing.ingest",
                201,
                "ReservedFilingIdentity",
                "Content-addressed ff_ identities are created by source-backed filing admission.",
                ExitCode::Usage,
                vec![],
            );
        }

        #[cfg(feature = "m0")]
        if let Some(raw_xbrl) = args.get("raw_xbrl").and_then(JsonValue::as_str)
            && let Err(e) = fpline_xbrl::xml::parse_xml(raw_xbrl.as_bytes(), fpline_xbrl::xml::XmlLimits::default())
        {
            return self.reply_refusal("filing.ingest", 201, "InvalidXbrlXml", &format!("fpline-xbrl XML check failed: {e}"), ExitCode::Usage, vec![]);
        }

        #[allow(clippy::result_large_err)]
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

        let evidence = match self.record_time_for_write(session, ContextId::CellFil, "filing.ingest") {
            Ok(evidence) => evidence,
            Err(reply) => return *reply,
        };

        // 1. Store pure canonical source record in CAS and in the `filing.fact` delta payload
        //    (byte-for-byte identical, zero `_idem_*` leakage); record idempotency metadata in a
        //    companion `filing.idempotency` delta in the same atomic `CELL-FIL` batch for crash recovery.
        let source_map = BTreeMap::from([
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
        let cas_bytes = match json::encode(&JsonValue::Object(source_map)) { Ok(v) => v, Err(e) => return self.reply_refusal("filing.ingest", 201, "InvalidFilingField", &e.to_string(), ExitCode::Usage, vec![]) };
        let (cas_manifest, _) = match self.cas.put_bytes(&cas_bytes) { Ok(v) => v, Err(e) => return self.reply_refusal("filing.ingest", 542, "CasWriteFailed", &e.to_string(), ExitCode::Degraded, vec![]) };

        // 2. Append to `CELL-FIL` via the single `fplined-CELL-FIL` writer region (INV-SUB-08).
        let head = self.ledger.head(ContextId::CellFil);
        let next_seq = head.seq + 1;
        let status_ref_str = format!("fil_{next_seq:08}");
        let prelim_str = json::encode(&JsonValue::Object(BTreeMap::from([("already_prepared".into(), JsonValue::Bool(false)), ("fact_id".into(), JsonValue::string(&fact_id)), ("seq".into(), JsonValue::unsigned(next_seq)), ("cas_blake3".into(), JsonValue::string(cas_manifest.root.to_hex()))]))).map(|b| String::from_utf8_lossy(&b).into_owned()).unwrap_or_default();
        let mut deltas = vec![DeltaRecord { subject: fact_id.clone(), kind: "filing.fact".into(), lane: "operator".into(), cas_root: Some(cas_manifest.root), refs: Vec::new(), payload: cas_bytes }];
        if let Some(ref key) = scoped_key {
            let mut idem_map = BTreeMap::new();
            insert_idem_fields(&mut idem_map, key, &req_digest, &session.principal_id, &status_ref_str, Some(&prelim_str));
            let idem_bytes = match json::encode(&JsonValue::Object(idem_map)) { Ok(v) => v, Err(e) => return self.reply_refusal("filing.ingest", 201, "InvalidFilingField", &e.to_string(), ExitCode::Usage, vec![]) };
            deltas.push(DeltaRecord { subject: fact_id.clone(), kind: "filing.idempotency".into(), lane: "operator".into(), cas_root: None, refs: Vec::new(), payload: idem_bytes });
        }
        let witness = HeadWitness { context: ContextId::CellFil, subject: "*".into(), expected_seq: head.seq, expected_digest: head.digest };
        let writer_owner = self.ledger.writer_owner(ContextId::CellFil).unwrap_or("fplined-CELL-FIL").to_owned();
        let receipt = match self.ledger.append_batch(
            ContextId::CellFil,
            format!("batch-fil-{next_seq}"),
            &writer_owner,
            "m0-dev",
            self.stack_lock_digest,
            DurabilityClass::Durable,
            deltas,
            vec![witness],
            Some(evidence),
        ) {
            Ok(r) => r,
            Err(e) => return self.reply_ledger_error(session, ContextId::CellFil, "filing.ingest", e),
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

        let anchor_id = match self.publish_current_anchor_with_evidence(evidence) {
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
    pub(crate) fn handle_filing_query(
        &self,
        session: &VerifiedSession,
        args: &BTreeMap<String, JsonValue>,
    ) -> ServiceReply {
        if let Err(e) = self.sessions.require_role(session, ServiceRoleCap::OperatorRead) {
            return self.reply_auth_err("filing.query", &e);
        }
        match args.get("source") {
            Some(JsonValue::String(source)) if source == "extracted" => {
                #[cfg(feature = "m0")]
                return self.handle_extracted_filing_query(session, args);
                #[cfg(not(feature = "m0"))]
                return self.reply_refusal("filing.query", 201, "SourceUnavailable",
                    "Source-extracted filing queries require the m0 service feature.", ExitCode::Usage, vec![]);
            }
            None | Some(JsonValue::Null) => {},
            Some(JsonValue::String(source)) if source == "projection" => {},
            _ => return self.reply_refusal("filing.query", 201, "InvalidSource",
                "source must be projection or extracted.", ExitCode::Usage, vec![]),
        }
        if args.keys().any(|key| matches!(key.as_str(), "parser" | "parser_version"
            | "read_mode" | "vintage_policy" | "decided_at_unix_secs" | "schedule" | "concept"))
        {
            return self.reply_refusal("filing.query", 201, "InvalidSourceFilter",
                "Read mode, parser, vintage policy, decision time, schedule and concept filters require source=extracted.",
                ExitCode::Usage, vec![]);
        }
        let form_kind = match optional_opt_str_arg(args, "form_kind") {
            Ok(v) => v,
            Err(msg) => {
                return self.reply_refusal("filing.query", 201, "InvalidFilter", msg, ExitCode::Usage, vec![]);
            }
        };
        let company_id = match optional_opt_str_arg(args, "company_id") {
            Ok(v) => v,
            Err(msg) => {
                return self.reply_refusal("filing.query", 201, "InvalidFilter", msg, ExitCode::Usage, vec![]);
            }
        };
        let report_year_min = match optional_u32_arg(args, "report_year_min") {
            Ok(v) => v,
            Err(msg) => {
                return self.reply_refusal("filing.query", 201, "InvalidFilter", msg, ExitCode::Usage, vec![]);
            }
        };
        let report_year_max = match optional_u32_arg(args, "report_year_max") {
            Ok(v) => v,
            Err(msg) => {
                return self.reply_refusal("filing.query", 201, "InvalidFilter", msg, ExitCode::Usage, vec![]);
            }
        };
        let min_amount = match parse_optional_decimal_bound(args, "min_amount_mantissa", "min_amount_scale", DEFAULT_AMOUNT_SCALE) {
            Ok(v) => v,
            Err(msg) => {
                return self.reply_refusal("filing.query", 201, "InvalidAmountBound", &msg, ExitCode::Usage, vec![]);
            }
        };
        let max_amount = match parse_optional_decimal_bound(args, "max_amount_mantissa", "max_amount_scale", DEFAULT_AMOUNT_SCALE) {
            Ok(v) => v,
            Err(msg) => {
                return self.reply_refusal("filing.query", 201, "InvalidAmountBound", &msg, ExitCode::Usage, vec![]);
            }
        };
        let allow_older_cut = match optional_bool_arg(args, "allow_older_cut", false) {
            Ok(b) => b,
            Err(msg) => {
                return self.reply_refusal("filing.query", 201, "InvalidFilter", msg, ExitCode::Usage, vec![]);
            }
        };
        let want_aggregate = match optional_bool_arg(args, "aggregate", false) {
            Ok(b) => b,
            Err(msg) => {
                return self.reply_refusal("filing.query", 201, "InvalidFilter", msg, ExitCode::Usage, vec![]);
            }
        };
        let page = match self.resolve_filing_page(session, args, allow_older_cut, want_aggregate) {
            Ok(page) => page,
            Err(reply) => return *reply,
        };
        let cut = &page.cut;
        let replay;
        let projection = if cut == self.projection.cut() {
            if let Err(error) = self.verify_filing_cut(cut) {
                return self.filing_reply_at_cut(
                    self.filing_projection_error(session, "filing.query", &error), cut,
                );
            }
            &self.projection
        } else {
            replay = match self.replay_filing_cut(cut.clone()) {
                Ok(store) => store,
                Err(error) => return self.filing_reply_at_cut(
                    self.filing_projection_error(session, "filing.query", &error), cut,
                ),
            };
            &replay
        };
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

        let ans = match projection.query_filing_page(&query, page.offset, page.limit + 1) {
            Ok(a) => a,
            Err(error) => return self.filing_reply_at_cut(
                self.filing_projection_error(session, "filing.query", &error), cut,
            ),
        };

        let (rows, next_cursor) = match self.filing_page_rows(&page, session, &ans.value) {
            Ok(data) => data,
            Err(reply) => return *reply,
        };
        let returned = rows.len();
        let mut data = BTreeMap::from([
            ("rows".into(), JsonValue::Array(rows)),
            ("next_cursor".into(), next_cursor),
        ]);
        if want_aggregate {
            match projection.aggregate_filing_amounts(&query) {
                Ok(agg_ans) => {
                    let av = fpline_projection::delta_codec::encode_filing_aggregate_json(&agg_ans.value)
                        .ok()
                        .and_then(|b| json::parse(&b).ok())
                        .unwrap_or(JsonValue::Null);
                    data.insert("aggregate".into(), av);
                }
                Err(_) if ans.value.is_empty() => {
                    data.insert("aggregate".into(), JsonValue::Null);
                }
                Err(e) => {
                    return self.filing_reply_at_cut(
                        self.reply_refusal(
                            "filing.query",
                            101,
                            "AggregateFailed",
                            &e.to_string(),
                            ExitCode::DomainLaw,
                            vec![],
                        ),
                        cut,
                    );
                }
            }
        }
        data.insert(
            "projection_backend".into(),
            JsonValue::string(ans.backend.as_str()),
        );
        data.insert(
            "projection_digest".into(),
            JsonValue::string(hex_bytes(&ans.projection_digest)),
        );
        self.reply_ok(
            "filing.query",
            Some(ans.anchor.anchor_id),
            data,
            format!("filing query returned {returned} row(s)"),
        )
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
        let ans = match self.search_tariffs_at_cut(session, args, q) {
            Ok(a) => a,
            Err(reply) => return *reply,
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
        #[cfg(feature = "m0")]
        {
            let joined = ans.value.iter().map(|r| format!("{}\n{}", r.title, r.body)).collect::<Vec<_>>().join("\n");
            let gtext = match self.check_gtext_quarantine("tariff.search", args, hash(joined.as_bytes()), "tariff-search", joined.as_bytes(), "search-results") {
                Ok(v) => v,
                Err(r) => return r,
            };
            data.insert("g_text_quarantine".into(), gtext);
        }
        self.reply_ok("tariff.search", Some(ans.anchor.anchor_id), data, format!("tariff search returned {} row(s)", ans.value.len()))
    }

    /// Resolve the actual dated movement and source-reconstructed index notice.
    #[cfg(feature = "m0")]
    pub(crate) fn handle_tariff_ceiling(&self, session: &VerifiedSession, args: &BTreeMap<String, JsonValue>) -> ServiceReply {
        if let Err(e) = self.sessions.require_role(session, ServiceRoleCap::OperatorRead) { return self.reply_auth_err("tariff.ceiling", &e); }
        if args.get("movement_id").is_some_and(|v| !matches!(v, JsonValue::Null))
            || args.get("rollover_id").is_some_and(|v| !matches!(v, JsonValue::Null))
        {
            if args.contains_key("invoice_batch") {
                return self.refuse_invoice_batch(session, "tariff.ceiling",
                    "Invoice screening requires a retained source movement.");
            }
            return self.handle_tariff_admitted(session, args);
        }
        self.run_ceiling_source_screen(session, args, "tariff.ceiling")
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

    fn erb_record(
        session: &VerifiedSession, key: String, request_digest: String,
        erb_id: &str, data: &mut BTreeMap<String, JsonValue>,
    ) -> Result<StoredIdempotencyRecord, String> {
        // Store the complete result data, including Envelope::result's default.
        // A failed encoding must never become a successful empty replay.
        data.entry("untrusted".into()).or_insert_with(|| JsonValue::Array(Vec::new()));
        let bytes = json::encode_object(data).map_err(|e| e.to_string())?;
        let outcome_json = String::from_utf8(bytes).map_err(|e| e.to_string())?;
        Ok(StoredIdempotencyRecord {
            key, request_digest, origin_principal: session.principal_id.clone(),
            status_ref: erb_id.to_owned(), outcome_json,
        })
    }

    // A valid reply can still be too large when escaped for a retry or
    // stored alongside older outcomes. Check before commit dirties the table.
    fn checked_erb_outcome(
        &self, verb: &str, ref_field: &str, result: ServiceReply, record: StoredIdempotencyRecord,
    ) -> Result<(ServiceReply, StoredIdempotencyRecord), String> {
        check_success_wire_reply(&result)?;
        let replay = self.keyed_replay_reply(verb, self.latest_anchor_id.clone(), ref_field, &record);
        check_success_wire_reply(&replay)?;
        self.idempotency.check_capacity(record.clone())?;
        Ok((result, record))
    }

    fn erb_write_indeterminate(&self, session: &VerifiedSession, verb: &str, id: &str, error: &str) -> ServiceReply {
        self.reply_refusal_for(Some(session), None, verb, 505, "Indeterminate",
            &format!("{verb} wrote {id} but could not save the outcome. Check the destination and retry only with the same key. {error}"),
            ExitCode::Indeterminate, vec![])
    }

    fn handle_replay_bundle_prepare(&mut self, session: &VerifiedSession, args: &BTreeMap<String, JsonValue>, idem_key: Option<&str>) -> ServiceReply {
        let verb = "replay.bundle.prepare";
        if let Err(e) = self.sessions.require_role(session, ServiceRoleCap::OperatorRead) { return self.reply_auth_err(verb, &e); }
        // A committed retry has no new destination write. Its original
        // anchor and backup path may have both changed since publication.
        let admission = match self.begin_keyed_write(session, None, verb, "erb", "erb_id", args, idem_key) {
            Err(reply) if matches!(reply.exit, ExitCode::Ok | ExitCode::Indeterminate) => return reply,
            result => result,
        };
        if let Some(refusal_reply) = self.replay_bundle_prepare_preflight_refusal(session, args, idem_key) {
            return refusal_reply;
        }
        let (_, scoped_key, req_digest) = match admission {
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
        let BackupOptions { destination, domain: dest_domain, include_vault } = match backup_options(&self.data_dir, args) {
            Ok(options) => options,
            Err((title, message, exit)) => return self.reply_refusal(verb, 201, title, message, exit, vec![]),
        };
        let registries = match replay_registries() {
            Ok(registries) if anchor.registry_epoch == REPLAY_REGISTRY_EPOCH => registries,
            Ok(_) => return self.reply_refusal(verb, 201, "ErbPrepareFailed",
                "The sealed registry epoch is unavailable on this host.", ExitCode::DomainLaw, vec![]),
            Err(e) => return self.reply_refusal(verb, 201, "ErbPrepareFailed", &e, ExitCode::DomainLaw, vec![]),
        };
        let epochs: BTreeMap<_, _> = registries.keys().map(|name| (name.clone(), anchor.registry_epoch)).collect();
        // A non-projecting write can advance the anchor without changing
        // projected rows. The anchor ID is itself part of the digest.
        let cut = ProjectionCut::from_heads(anchor.anchor_id.clone(), Self::projected_heads_from_anchor(&anchor));
        let projection_digest = match self.projection.sealed_digest().filter(|_| self.projection.cut() == &cut) {
            Some(digest) => digest,
            None => match self.replay_filing_cut(cut).and_then(|store| store.canonical_digest()) {
                Ok(digest) => digest,
                Err(e) => return self.reply_refusal(verb, 201, "ErbPrepareFailed", &e.to_string(), ExitCode::DomainLaw, vec![]),
            },
        };
        let outcome = |id: &str, mut data, summary| {
            let record = Self::erb_record(session, scoped_key.clone(), req_digest.clone(), id, &mut data)?;
            let result = self.reply_ok(verb, Some(anchor.anchor_id.clone()), data, summary);
            self.checked_erb_outcome(verb, "erb_id", result, record)
        };
        let (prepared, manifest) = match fpline_ledger::recovery::prepare_recovery_bundle_with_admission(
            &self.data_dir,
            fpline_ledger::recovery::PrepareBundleInput {
                anchor_id: anchor.anchor_id.clone(),
                anchor_digest: *anchor.digest().as_bytes(),
                world_id: self.sessions.active_world().to_string(),
                requested_class,
                stack_lock_digest: *self.stack_lock_digest.as_bytes(),
                registry_epochs: epochs.clone(),
                failure_domain_id: dest_domain.to_owned(),
                include_blinding_vault: include_vault,
                absence_list: Vec::new(),
                extra_lanes: BTreeSet::new(),
            },
            Some(projection_digest),
            Some(&|batches, vault| self.check_forecast_openings(batches, vault, &self.cas, None)),
            registries,
            Some(STACK_LOCK_BYTES),
            |id, digest, bundle| {
                let mut data = erb_manifest_json(id, digest, bundle)?;
                data.insert("already_prepared".into(), JsonValue::Bool(false));
                outcome(id, data, format!("prepared {id} ({})", requested_class.as_str()))
            },
        ) {
            Ok(p) => p,
            Err(e) => return self.reply_refusal(verb, 201, "ErbPrepareFailed", &e.to_string(), ExitCode::DomainLaw, vec![]),
        };
        let (result, record) = if let Some(dest_dir) = destination {
            use fpline_formats::erb::{RecoveryVerificationReport, ReplayClass, ReplayClassStatus};
            use fpline_ledger::recovery::{BackupPlacement, ForecastRecovery, TransferReportCheck};
            let (base, _) = manifest;
            let with_backup = |rep: &RecoveryVerificationReport, placement: BackupPlacement, recovery| {
                let mut data = base.envelope.data().clone();
                // Omitting a vault is harmless only when the sealed history
                // can actually be reopened without any private openings.
                let openings_ok = matches!(recovery, ForecastRecovery::Verified | ForecastRecovery::NotRequired);
                let verified = rep.separate_failure_domain && openings_ok && match rep.class_statuses.get(&ReplayClass::Integrity) {
                    Some(ReplayClassStatus::Met) => true,
                    Some(ReplayClassStatus::Partial { missing }) => {
                        !include_vault && !prepared.bundle.blinding_vault_included
                            && matches!(missing.as_slice(), [item] if item == "forecast_blinding_vault(OPEN-SUB-14)")
                    }
                    _ => false,
                };
                let complete = verified && placement == BackupPlacement::RemoteMount
                    && matches!(rep.class_statuses.get(&requested_class), Some(ReplayClassStatus::Met));
                data.insert("backup_verified".into(), JsonValue::Bool(verified));
                data.insert("backup_placement".into(), JsonValue::string(placement.as_str()));
                data.insert("backup_complete".into(), JsonValue::Bool(complete));
                data.insert("backup_report".into(), erb_report_json(rep)?);
                let state = if complete { "complete" } else { "incomplete" };
                let mut summary = format!("{}, backup {state} ({})", base.human, placement.description());
                summary.push_str(record_forecast_recovery(&mut data, recovery));
                outcome(&prepared.erb_id, data, summary)
            };
            let live_vers = live_segment_versions();
            let (checked, placement) = match fpline_ledger::recovery::backup_bundle_with_report_check(
                &self.data_dir,
                &prepared,
                dest_dir,
                "primary-host",
                dest_domain,
                &live_vers,
                &epochs,
                Some(&|dir, bundle| self.verify_disposable_projection_rebuild(dir, bundle)),
                Some(&|batches, vault| self.check_backup_forecasts(dest_dir, &prepared.bundle, batches, vault)),
                Some(TransferReportCheck {
                    replay_digest: projection_digest,
                    // Size the complete report with the longest possible placement
                    // and opening labels. Discard this estimate before installation.
                    check: &|preview| {
                        let placement = if dest_domain.trim() == prepared.bundle.failure_domain_id {
                            BackupPlacement::RemoteMount
                        } else {
                            BackupPlacement::DomainMismatch
                        };
                        with_backup(preview, placement, ForecastRecovery::MissingVault).map(|_| ())
                    },
                }),
            ) {
                Ok(pair) => pair,
                Err(e) => return self.reply_refusal(verb, 201, "BackupVerificationFailed", &e.to_string(), ExitCode::DomainLaw, vec![]),
            };
            match with_backup(&checked.report, placement, checked.forecast_recovery) {
                Ok(pair) => pair,
                Err(e) => return self.erb_write_indeterminate(session, verb, &prepared.erb_id, &e),
            }
        } else {
            manifest
        };
        if let Err(e) = self.idempotency.commit(record) {
            return self.erb_write_indeterminate(session, verb, &prepared.erb_id, &e);
        }
        result
    }

    // Both positional operands and named arguments can carry either form.
    // Resolve them identically for inspection, verification and installation.
    // Always pass the full pin to the reader, even when the short ID matches.
    #[allow(clippy::result_large_err)]
    fn recovery_selector<'a>(
        &self, verb: &str, args: &'a BTreeMap<String, JsonValue>,
    ) -> Result<&'a str, ServiceReply> {
        let restore = verb == "replay.restore.run";
        let invalid = |message| self.reply_refusal(verb, 201, "InvalidBundleSelector", message, ExitCode::Usage, vec![]);
        if restore && args.contains_key("destination") {
            return Err(invalid("Use --source-dir and --target for restore."));
        }
        if !restore && (args.contains_key("source_dir") || args.contains_key("target")) {
            return Err(invalid("Use --destination to read a backup directory."));
        }
        let mut id: Option<&str> = None;
        let mut digest: Option<&str> = None;
        let mut selected = false;
        for name in ["erb_id", "digest", "expected_digest"] {
            let Some(value) = args.get(name) else { continue };
            if value == &JsonValue::Null { continue; }
            selected |= name != "expected_digest";
            let Some(pin) = value.as_str().map(str::trim).filter(|s| !s.is_empty()) else {
                return Err(invalid("Bundle identifiers must be nonblank strings."));
            };
            if pin.len() == 64 && pin.bytes().all(|b| b.is_ascii_hexdigit()) {
                if digest.replace(pin).is_some_and(|other| !pin.eq_ignore_ascii_case(other)) {
                    return Err(invalid("Conflicting bundle digests."));
                }
            } else if name == "expected_digest" {
                return Err(invalid("--expected-digest requires the full 64-hex bundle digest."));
            } else if id.replace(pin).is_some_and(|other| other != pin) {
                return Err(invalid("Conflicting bundle identifiers."));
            }
        }
        if let (Some(id), Some(pin)) = (id, digest)
            && id != format!("erb_{}", pin[..16].to_ascii_lowercase())
        {
            return Err(invalid("Bundle ID disagrees with the supplied digest."));
        }
        digest.or(id).filter(|_| selected).ok_or_else(|| self.reply_refusal(verb, 201,
            if restore { "MissingDigest" } else { "MissingErbId" },
            "Supply an erb_ ID or a full 64-hex bundle digest.", ExitCode::Usage, vec![]))
    }

    #[allow(clippy::result_large_err)]
    fn load_recovery_bundle(
        &self, session: &VerifiedSession, verb: &str, args: &BTreeMap<String, JsonValue>,
    ) -> Result<(PathBuf, fpline_ledger::recovery::PreparedErbArtifact), ServiceReply> {
        let needle = self.recovery_selector(verb, args)?;
        let dir = replay_destination(args)
            .map_err(|m| self.reply_refusal(verb, 201, "InvalidDestination", m, ExitCode::Usage, vec![]))?
            .map_or_else(|| self.data_dir.clone(), Path::to_owned);
        let loaded = fpline_ledger::recovery::load_bundle_by_id_or_digest(&dir, needle)
            .map_err(|e| self.reply_refusal(verb, 201, "BundleNotFound", &e.to_string(), ExitCode::DomainLaw, vec![]))?;
        if loaded.bundle.world_id != session.world.to_string() {
            return Err(self.reply_refusal_for(Some(session), None, verb, 305, "WorldMismatch",
                "ERB bundle belongs to a different world than the caller session.", ExitCode::Authorization, vec![]));
        }
        Ok((dir, loaded))
    }

    fn recovery_read_reply(&self, verb: &str, title: &str, reply: ServiceReply) -> ServiceReply {
        // A bounded report can still overflow once wrapped for the client.
        if reply.exit == ExitCode::Ok && let Err(error) = check_success_wire_reply(&reply) {
            return self.reply_refusal(verb, 201, title, &error, ExitCode::DomainLaw, vec![]);
        }
        reply
    }

    pub(crate) fn handle_replay_bundle_show(&self, session: &VerifiedSession, args: &BTreeMap<String, JsonValue>) -> ServiceReply {
        let verb = "replay.bundle.show";
        if let Err(e) = self.sessions.require_role(session, ServiceRoleCap::OperatorRead) { return self.reply_auth_err(verb, &e); }
        let (_, loaded) = match self.load_recovery_bundle(session, verb, args) {
            Ok(found) => found,
            Err(reply) => return reply,
        };
        let data = match erb_manifest_json(&loaded.erb_id, &loaded.bundle_digest_hex, &loaded.bundle) {
            Ok(data) => data,
            Err(e) => return self.reply_refusal(verb, 201, "ErbManifestEncodingFailed", &e, ExitCode::DomainLaw, vec![]),
        };
        let reply = self.reply_ok(verb, Some(loaded.bundle.anchor_id), data, format!("erb {}", loaded.erb_id));
        self.recovery_read_reply(verb, "ErbManifestEncodingFailed", reply)
    }

    pub(crate) fn handle_replay_bundle_verify(&self, session: &VerifiedSession, args: &BTreeMap<String, JsonValue>) -> ServiceReply {
        let verb = "replay.bundle.verify";
        if let Err(e) = self.sessions.require_role(session, ServiceRoleCap::OperatorRead) { return self.reply_auth_err(verb, &e); }
        let verify_rebuild = match optional_bool_arg(args, "verify_rebuild", false) { Ok(v) => v, Err(m) => return self.reply_refusal(verb, 201, "InvalidFlag", m, ExitCode::Usage, vec![]) };
        let (dest_dir, loaded) = match self.load_recovery_bundle(session, verb, args) {
            Ok(found) => found,
            Err(reply) => return reply,
        };
        if anchor_number(&loaded.bundle.anchor_id).is_none() {
            return self.reply_refusal(verb, 201, "ErbVerifyFailed",
                "Service verification requires a numbered, sealed service anchor.", ExitCode::DomainLaw, vec![]);
        }
        let same_dir = fpline_ledger::recovery::paths_overlap(&dest_dir, &self.data_dir).unwrap_or(true);
        let dest_dom_opt = match optional_opt_str_arg(args, "destination_domain") { Ok(v) => v, Err(m) => return self.reply_refusal(verb, 201, "InvalidDomain", m, ExitCode::Usage, vec![]) };
        let dest_domain = if same_dir {
            "primary-host"
        } else {
            dest_dom_opt.as_deref().unwrap_or(&loaded.bundle.failure_domain_id)
        };
        // A standalone verify is read-only. Report observed placement from
        // this host separately from the historical logical-domain report.
        let destination = fs::File::open(&dest_dir).ok();
        let copied_projections = count_regular_files_readonly(&dest_dir.join("projection"));
        let rebuilt_digest = if verify_rebuild {
            self.verify_disposable_projection_rebuild(&dest_dir, &loaded.bundle).ok()
        } else {
            None
        };
        let live_vers = live_segment_versions();
        let epochs = match available_replay_epochs(&loaded.bundle) {
            Ok(epochs) => epochs,
            Err(e) => return self.reply_refusal(verb, 201, "ErbVerifyFailed", &e, ExitCode::DomainLaw, vec![]),
        };
        match fpline_ledger::recovery::verify_recovery_evidence(
            &dest_dir,
            &loaded.frame_bytes,
            "primary-host",
            dest_domain,
            &live_vers,
            &epochs,
            rebuilt_digest,
            copied_projections,
            Some(&|batches, vault| self.check_backup_forecasts(&dest_dir, &loaded.bundle, batches, vault)),
        ) {
            Ok(checked) => {
                use fpline_ledger::recovery::BackupPlacement;
                let rep = checked.report;
                let placement = destination.as_ref().map_or(BackupPlacement::Unconfirmed, |dir| {
                    BackupPlacement::observe(&self.data_dir, &dest_dir, dir, &loaded.bundle,
                        dest_dom_opt.as_deref().unwrap_or(&loaded.bundle.failure_domain_id))
                });
                let mut data = BTreeMap::new();
                data.insert("backup_placement".into(), JsonValue::string(placement.as_str()));
                let report = match erb_report_json(&rep) {
                    Ok(value) => value,
                    Err(e) => return self.reply_refusal(verb, 201, "ErbReportEncodingFailed", &e, ExitCode::DomainLaw, vec![]),
                };
                data.insert("report".into(), report);
                let note = record_forecast_recovery(&mut data, checked.forecast_recovery);
                let class = loaded.bundle.requested_class;
                let status = rep.class_statuses[&class].tag();
                let reply = self.reply_ok(verb, Some(loaded.bundle.anchor_id), data,
                    format!("{} verification for {} is {status}, {}{note}", class.as_str(), loaded.erb_id, placement.description()));
                self.recovery_read_reply(verb, "ErbReportEncodingFailed", reply)
            }
            Err(e) => self.reply_refusal(verb, 201, "ErbVerifyFailed", &e.to_string(), ExitCode::DomainLaw, vec![]),
        }
    }

    fn check_backup_forecasts(
        &self, dir: &Path, bundle: &fpline_formats::erb::EvidenceRecoveryBundle,
        batches: &[fpline_ledger::LedgerBatch], vault: Option<&[u8]>,
    ) -> Result<(), String> {
        if batches.is_empty() && vault.is_none() {
            return Ok(());
        }
        CasStore::inspect_existing(dir.join("cas"), |cas| {
            self.check_forecast_openings(batches, vault, cas, Some(bundle))
        }).map_err(|e| e.to_string())?
    }

    fn check_forecast_openings(
        &self, batches: &[fpline_ledger::LedgerBatch], vault: Option<&[u8]>,
        cas: &CasStore, bundle: Option<&fpline_formats::erb::EvidenceRecoveryBundle>,
    ) -> Result<(), String> {
        if vault.is_none() && fpline_ledger::recovery::requires_forecast_vault(batches) {
            return Err("partial recovery: forecast_blinding_vault(OPEN-SUB-14) is required to reopen committed forecasts".into());
        }
        #[cfg(not(feature = "m0"))]
        {
            let _ = (cas, bundle);
            if vault.is_some() {
                return Err("forecast vault verification requires the m0 service profile".into());
            }
            Ok(())
        }
        #[cfg(feature = "m0")]
        {
            Self::recover_forecasts(self.sessions.active_world(), batches, vault, |root| {
                // Loose files do not travel to the restored host. The decoder
                // already enforces canonical receipt and chunk order.
                if let Some(b) = bundle {
                    let id = format!("cas_root:{root}");
                    if b.external_receipts.binary_search_by(|r| r.receipt_id.cmp(&id)).is_err() {
                        return Err("unsealed forecast record".into());
                    }
                }
                let (manifest, bytes) = cas.get_verified(root).map_err(|e| e.to_string())?;
                if let Some(b) = bundle
                    && manifest.chunks.iter().any(|c|
                        b.cas_objects.binary_search_by_key(c.digest.as_bytes(), |obj| obj.root_digest).is_err())
                {
                    return Err("unsealed forecast chunk".into());
                }
                Ok(bytes)
            }).map(|_| ()).map_err(|_| {
                // Never include parser details from private vault entries in an RPC response.
                "forecast evidence or private openings disagree with the sealed CELL-FCST history".into()
            })
        }
    }

    fn verify_disposable_projection_rebuild(
        &self, dir: &Path, bundle: &fpline_formats::erb::EvidenceRecoveryBundle,
    ) -> Result<[u8; 32], String> {
        let histories = fpline_ledger::recovery::read_verified_bundle_histories(dir, bundle)
            .map_err(|e| e.to_string())?;
        let roots: BTreeSet<_> = bundle.external_receipts.iter()
            .filter_map(|r| r.receipt_id.strip_prefix("cas_root:")).collect();
        let chunks: BTreeSet<_> = bundle.cas_objects.iter().map(|c| c.root_digest).collect();
        CasStore::inspect_existing(dir.join("cas"), |cas| {
            let mut batches = Vec::new();
            let mut heads = BTreeMap::new();
            let mut checked = BTreeSet::new();
            for ctx in crate::meas_ep::PROJECTED_CONTEXTS {
                for batch in histories.get(&ctx).into_iter().flatten() {
                    // A readable object outside this manifest cannot establish
                    // that the sealed bundle alone is sufficient for replay.
                    for root in batch.deltas.iter().filter_map(|d| d.cas_root) {
                        if checked.insert(root) {
                            if !roots.contains(root.to_hex().as_str()) {
                                return Err(format!("unsealed CAS root in {ctx} batch {}", batch.seq));
                            }
                            let manifest = cas.verify_object(root).map_err(|e| e.to_string())?;
                            if manifest.chunks.iter().any(|c| !chunks.contains(c.digest.as_bytes())) {
                                return Err(format!("unsealed CAS chunk in {ctx} batch {}", batch.seq));
                            }
                        }
                    }
                    let projected = Self::project_context_from(cas, batch).map_err(|e| e.to_string())?;
                    heads.insert(projected.context.clone(), projected.seq);
                    batches.push(projected);
                }
            }
            let mut store = ProjectionStore::open_segments(self.projection.amount_scale().clone());
            let cut = ProjectionCut::from_heads(bundle.anchor_id.clone(), heads);
            store.rebuild_from_log(&batches, cut)
                .map(|r| r.projection_digest).map_err(|e| e.to_string())
        }).map_err(|e| e.to_string())?
    }

    fn handle_replay_restore_run(&mut self, session: &VerifiedSession, args: &BTreeMap<String, JsonValue>, idem_key: Option<&str>) -> ServiceReply {
        let verb = "replay.restore.run";
        // Authorize FIRST (§44.4): admin + interactive human only (refuses 309 MintSurface for MCP/agent/non-interactive).
        if let Err(e) = self.sessions.require_role(session, ServiceRoleCap::RepairAdmin) { return self.reply_auth_err(verb, &e); }
        if let Err(e) = self.sessions.require_interactive_human(session) { return self.reply_auth_err(verb, &e); }
        // An exact retry can return its committed outcome even if the
        // backup is offline and the target is now populated. For a missing
        // key preserve world and occupied-target refusal precedence.
        let admission = match self.begin_keyed_write(session, None, verb, "erb", "status_ref", args, idem_key) {
            Err(reply) if idem_key.is_some_and(|k| !k.trim().is_empty()) => return reply,
            result => result,
        };
        let digest = match self.recovery_selector(verb, args) {
            Ok(pin) => pin,
            Err(reply) => return reply,
        };
        let Some(target) = args.get("target").and_then(JsonValue::as_str).filter(|s| !s.trim().is_empty()) else { return self.reply_refusal(verb, 201, "MissingTarget", "replay restore run requires --target <empty-dir>.", ExitCode::Usage, vec![]); };
        let src_opt = match optional_opt_str_arg(args, "source_dir") { Ok(v) => v, Err(m) => return self.reply_refusal(verb, 201, "InvalidSourceDir", m, ExitCode::Usage, vec![]) };
        let source_dir = src_opt.map(PathBuf::from).unwrap_or_else(|| self.data_dir.clone());
        let source = match fpline_ledger::recovery::RestoreSource::open(&source_dir, digest) {
            Ok(v) => v,
            Err(e) => return self.reply_refusal(verb, 201, "BundleNotFound", &e.to_string(), ExitCode::DomainLaw, vec![]),
        };
        let loaded = source.artifact();
        if loaded.bundle.world_id != session.world.to_string() { return self.reply_refusal_for(Some(session), None, verb, 305, "WorldMismatch", &format!("ERB '{}' belongs to world '{}', not active world '{}'.", loaded.erb_id, loaded.bundle.world_id, session.world), ExitCode::Authorization, vec![]); }
        if let Err(e) = fpline_ledger::recovery::check_empty_restore_target(Path::new(target)) {
            return self.reply_refusal(verb, 201, "RestoreFailed", &e.to_string(), ExitCode::DomainLaw, vec![]);
        }
        let (_, scoped_key, req_digest) = match admission {
            Ok(write) => write,
            Err(missing_key) => return missing_key,
        };
        let dest_domain = match optional_str_arg(args, "destination_domain", "recovery-host") { Ok(s) => s, Err(m) => return self.reply_refusal(verb, 201, "InvalidDomain", m, ExitCode::Usage, vec![]) };
        let live_vers = live_segment_versions();
        let epochs = match available_replay_epochs(&loaded.bundle) {
            Ok(epochs) => epochs,
            Err(e) => return self.reply_refusal(verb, 201, "RestoreFailed", &e, ExitCode::DomainLaw, vec![]),
        };
        let world = self.sessions.active_world().clone();
        let secret = self.lane_secret;
        if anchor_number(&loaded.bundle.anchor_id).is_none() {
            return self.reply_refusal(verb, 201, "RestoreFailed",
                "Service recovery requires a numbered, sealed service anchor.", ExitCode::DomainLaw, vec![]);
        }
        // Missing objects may be reported as partial only when the live
        // projectors can actually restart without them. Check that before the
        // first target write so a repaired backup can retry the same request.
        let replayed = match self.verify_disposable_projection_rebuild(&source_dir, &loaded.bundle) {
            Ok(digest) => digest,
            Err(e) => return self.reply_refusal(verb, 201, "RestoreFailed", &e, ExitCode::DomainLaw, vec![]),
        };
        if loaded.bundle.expected_projection_digest().is_some_and(|expected| expected != replayed) {
            return self.reply_refusal(verb, 201, "RestoreFailed",
                "Rebuilt projection digest differs from the sealed cut.", ExitCode::DomainLaw, vec![]);
        }
        // With an external source the administrator is a third data root.
        // Check after the slow projection replay, immediately before the
        // ledger pins the target. Even a vacant generation path is unsafe.
        if !matches!(fpline_ledger::recovery::paths_overlap(&self.data_dir, Path::new(target)), Ok(false)) {
            return self.reply_refusal(verb, 201, "RestoreFailed",
                "Choose an empty restore target outside the running service data directory.", ExitCode::DomainLaw, vec![]);
        }
        // The report, its enclosing socket response, the escaped retry and
        // the durable table each have a byte limit. An encoding failure after
        // installation would leave the caller with a nonempty, unusable target.
        let outcome = |rep: &fpline_formats::erb::RecoveryVerificationReport| -> Result<_, String> {
            let mut data = BTreeMap::from([
                ("already_prepared".into(), JsonValue::Bool(false)),
                ("report".into(), erb_report_json(rep)?),
            ]);
            let record = Self::erb_record(session, scoped_key.clone(), req_digest.clone(), &loaded.erb_id, &mut data)?;
            let class = loaded.bundle.requested_class;
            let status = rep.class_statuses[&class].tag();
            let provenance = if source.is_unpublished() { " from an unpublished transfer" } else { "" };
            let result = self.reply_ok(verb, Some(loaded.bundle.anchor_id.clone()), data,
                format!("{} recovery for {} at {target} is {status}{provenance}", class.as_str(), loaded.erb_id));
            self.checked_erb_outcome(verb, "status_ref", result, record)
        };
        match source.restore_with_report_check(
            Path::new(target),
            "primary-host",
            dest_domain,
            &live_vers,
            &epochs,
            Some(&|batches, vault| self.check_backup_forecasts(&source_dir, &loaded.bundle, batches, vault)),
            Some(fpline_ledger::recovery::RestoreReportCheck {
                replay_digest: replayed,
                check: &|preview| outcome(preview).map(|_| ()),
            }),
            |restored_dir| {
                let mut rebuilt = ServiceNode::open(ProcessRole::Daemon, restored_dir, world, secret, None)?;
                // The recovery engine checks the installed manifest around
                // this callback. Check the resulting writer state independently
                // of whether a context came from generations or the journal.
                for ctx in ContextId::ALL_KNOWN {
                    if rebuilt.ledger.is_degraded(ctx).is_some() {
                        return Err(format!("restored context {ctx} is degraded"));
                    }
                }
                // Restart publishes a new cut. The old cut must remain queryable
                // by its original ID on the restored host, even after total loss
                // of the source and regardless of the admin node's own anchors.
                let id = &loaded.bundle.anchor_id;
                let installed = rebuilt.anchor_at(id)
                    .ok_or_else(|| format!("restored anchor {id} is unavailable"))?;
                if installed.contexts != rebuilt.ledger.all_heads()
                    || *installed.digest().as_bytes() != loaded.bundle.anchor_digest
                {
                    return Err(format!("restored anchor mismatch for {id}"));
                }
                // Compare the restarted backend to the disposable replay at
                // the archived ID. Only this temporary in-memory cut changes.
                let cut = ProjectionCut::from_heads(id.clone(), Self::projected_heads_from_anchor(installed));
                let digest = rebuilt.projection.seal_cut(cut).map_err(|e| e.to_string())?;
                if digest != replayed {
                    return Err(format!("restored projection differs from backup replay at {id}"));
                }
                Ok(fpline_ledger::recovery::ProjectionReplay::Rebuilt(digest))
            },
        ) {
            Ok(rep) => {
                let (result, record) = match outcome(&rep) {
                    Ok(pair) => pair,
                    Err(e) => return self.erb_write_indeterminate(session, verb, &loaded.erb_id, &e),
                };
                if let Err(e) = self.idempotency.commit(record) {
                    return self.erb_write_indeterminate(session, verb, &loaded.erb_id, &e);
                }
                result
            }
            Err(e) => self.reply_refusal(verb, 201, "RestoreFailed", &e.to_string(), ExitCode::DomainLaw, vec![]),
        }
    }

    /// Export F1 Public-lane snapshot so `fpline` can serve stale public metadata when `fplined` is down (§39.11 F1).
    fn handle_export_public_snapshot(&self, session: &VerifiedSession) -> ServiceReply {
        if let Err(e) = self.sessions.require_role(session, ServiceRoleCap::OperatorRead) { return self.reply_auth_err("snapshot.export_public", &e); }
        let (anchor_id, path, digest) = match self.publish_public_snapshot() {
            Ok(export) => export,
            Err(why) => return self.reply_refusal("snapshot.export_public", 542, "SnapshotWriteFailed", why, ExitCode::Degraded, vec![]),
        };
        let data = BTreeMap::from([("snapshot_path".into(), JsonValue::string(path.display().to_string())), ("snapshot_blake3".into(), JsonValue::string(digest.to_hex()))]);
        self.reply_ok("snapshot.export_public", Some(anchor_id), data, format!("exported F1 public snapshot to {}", path.display()))
    }

    pub(crate) fn publish_public_snapshot(&self) -> Result<(String, PathBuf, Digest), &'static str> {
        const NAME: &str = "public-snapshot.json";
        let anchor = self.latest_anchor_id.as_deref().filter(|id| self.anchor_at(id).is_some())
            .ok_or("No retained public cut is available.")?;
        let path = self.data_dir.join(NAME);
        let mut osfs = OsDurableFs::new();
        let previous = osfs.read_bytes_bounded_opt(&path, 1024)
            .map_err(|_| "Cannot safely inspect the public snapshot destination.")?;
        // Only replace canonical public metadata for a known anchor.
        let encode = |cut: &str, backend: &str| json::encode(&JsonValue::Object(BTreeMap::from([
            ("anchor".into(), JsonValue::string(cut)),
            ("lane".into(), JsonValue::string("public")),
            ("stale".into(), JsonValue::Bool(true)),
            ("projection_backend".into(), JsonValue::string(backend)),
        ]))).map_err(|_| "Cannot encode the public snapshot.");
        if let Some(raw) = &previous {
            let old = json::parse(raw).map_err(|_| "Unrecognized public snapshot destination.")?;
            let known = old.get("anchor").and_then(JsonValue::as_str)
                .filter(|id| self.anchors.contains_key(*id));
            let backend = old.get("projection_backend").and_then(JsonValue::as_str);
            let (Some(id), Some(kind @ ("segments-only" | "fsqlite"))) = (known, backend) else {
                return Err("Unrecognized public snapshot destination.");
            };
            if encode(id, kind)? != *raw {
                return Err("Unrecognized public snapshot destination.");
            }
        }
        let bytes = encode(anchor, self.projection.backend_kind().as_str())?;
        let digest = hash(&bytes);
        // Exclusive first publication also protects a racing creator.
        publish_durable_with_fs(&mut osfs, &self.data_dir, NAME, &bytes, IntegrityCheck::Blake3(digest),
            DurabilityClass::Checkpoint, previous.is_none() || previous.as_ref() == Some(&bytes))
            .map_err(|_| "Cannot durably publish the public snapshot.")?;
        Ok((anchor.to_owned(), path, digest))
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
        if args.keys().any(|k| !matches!(k.as_str(), "date" | "calendar" | "zone" | "cycle" |
            "attach_d_plus_3" | "include_nonotice" | "nonotice_published_unix" |
            "nonotice_available_unix" | "business_calendar")) {
            return self.reply_refusal("time.gasday.show", 201, "InvalidArg",
                "Use a calendar ID and declared gas-day options.", ExitCode::Usage, vec![]);
        }
        for (key, expected) in [("calendar", fpline_time::chicago::REFERENCE_CALENDAR), ("zone", "America/Chicago")] {
            match args.get(key) {
                None | Some(JsonValue::Null) => {}
                Some(JsonValue::String(value)) if value.trim() == expected => {}
                Some(JsonValue::String(_)) => return self.reply_refusal("time.gasday.show", 184,
                    "UndeclaredUnit", "Only CAL-NAESB-CCT in America/Chicago is installed for this reference read.",
                    ExitCode::DomainLaw, vec![]),
                _ => return self.reply_refusal("time.gasday.show", 201, "InvalidArg",
                    "Calendar and zone must be strings.", ExitCode::Usage, vec![]),
            }
        }
        let (zones, day) = match resolve_chicago_gas_day(date) {
            Ok(resolved) => resolved,
            Err(GasDayResolveErr::CalendarUnavailable) => return self.reply_refusal("time.gasday.show",
                542, "WriterDegraded", "Pinned Chicago reference calendar unavailable.", ExitCode::Degraded, vec![]),
            Err(GasDayResolveErr::InvalidDate) => return self.reply_refusal("time.gasday.show", 201,
                "InvalidDate", "Gas day cannot be resolved on this calendar.", ExitCode::Usage, vec![]),
        };
        let zone = day.calendar().zone();
        let dur = day.duration_seconds();
        let whole_hours = day.hours().ok();
        let is_dst_tr = zones.is_dst_at(zone, day.span().start()).ok().zip(zones.is_dst_at(zone, day.span().end()).ok()).is_some_and(|(a, b)| a != b);
        let mut data = BTreeMap::from([
            ("date".into(), JsonValue::string(day.date().to_string())),
            ("zone".into(), JsonValue::string(zone)),
            ("calendar_id".into(), JsonValue::string(day.calendar().id().as_str())),
            ("local_start".into(), JsonValue::string(day.calendar().local_start().to_string())),
            ("tz_version".into(), JsonValue::string(day.snapshot().release())),
            ("tz_snapshot_digest".into(), JsonValue::string(day.snapshot().digest().to_hex())),
            ("start_unix_secs".into(), JsonValue::Number(day.span().start().unix_seconds().to_string())),
            ("end_unix_secs".into(), JsonValue::Number(day.span().end().unix_seconds().to_string())),
            ("duration_seconds".into(), JsonValue::Number(dur.to_string())),
            ("hours".into(), whole_hours.map_or(JsonValue::Null, |h| JsonValue::unsigned(u64::from(h)))),
            ("is_offset_transition".into(), JsonValue::Bool(dur != 86_400)),
            ("is_dst_transition".into(), JsonValue::Bool(is_dst_tr)),
            ("qualified_tariff".into(), JsonValue::Bool(false)),
            ("evidence_origin".into(), JsonValue::string("synthetic_reference_not_tariff_admitted")),
        ]);
        let mut cycle_summary = String::new();
        let attach_d3 = match optional_bool_arg(args, "attach_d_plus_3", false) { Ok(b) => b, Err(m) => return self.reply_refusal("time.gasday.show", 201, "InvalidArg", m, ExitCode::Usage, vec![]) };
        if let Some(cv) = args.get("cycle").filter(|v| !matches!(v, JsonValue::Null)) {
            let Some(cyc) = cv.as_str().and_then(parse_naesb_cycle) else { return self.reply_refusal("time.gasday.show", 201, "InvalidCycle", "cycle must be timely|evening|intraday1|intraday2|intraday3.", ExitCode::Usage, vec![]); };
            let sched = fpline_automata::clocks::schedule_oac_obligation(&day, cyc);
            if attach_d3 && let Err(e) = sched.attach_d_plus_3_deadline(day.span().end()) { return self.reply_refusal("time.gasday.show", 201, "DPlus3ForbiddenForOac", &e.to_string(), ExitCode::DomainLaw, vec![]); }
            let Ok(clock) = fpline_time::CycleRegistry::naesb_reference(day.calendar())
                .and_then(|table| table.schedule(&day, cyc, &zones)) else {
                return self.reply_refusal("time.gasday.show", 103, "SupportMismatch",
                    "The cycle cannot be resolved on this gas day.", ExitCode::DomainLaw, vec![]);
            };
            let instant = |at: fpline_time::Instant| JsonValue::Number(at.unix_seconds().to_string());
            data.insert("cycle_schedule".into(), JsonValue::Object(BTreeMap::from([
                ("cycle".into(), JsonValue::string(clock.cycle().code())),
                ("nominations_unix_secs".into(), instant(clock.nominations())),
                ("confirmations_unix_secs".into(), instant(clock.confirmations())),
                ("scheduled_unix_secs".into(), instant(clock.scheduled())),
                ("flow_start_unix_secs".into(), instant(clock.flow_start())),
                ("elapsed_hours".into(), clock.elapsed_hours().map_or(JsonValue::Null, |h| JsonValue::unsigned(h.into()))),
                ("bumping".into(), JsonValue::string(clock.bumping().code())),
                ("source".into(), JsonValue::string(clock.evidence().reference())),
                ("table_digest".into(), JsonValue::string(clock.evidence().source_digest().to_hex())),
            ])));
            let utc = |at: fpline_time::Instant| match at.to_utc() {
                Ok(t) => format!("{}T{}Z", t.date(), t.time()),
                Err(_) => format!("Unix {}", at.unix_seconds()),
            };
            cycle_summary = format!("\n{} reference  nominations {}  confirmations {}  scheduled {}  flow start {}",
                clock.cycle().code(), utc(clock.nominations()), utc(clock.confirmations()),
                utc(clock.scheduled()), utc(clock.flow_start()));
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
        self.reply_ok_latest("time.gasday.show", data, human + &cycle_summary)
    }

    pub(crate) fn handle_units_basis_list(&self, session: &VerifiedSession, args: &BTreeMap<String, JsonValue>) -> ServiceReply {
        use fpline_units::Unit as U;
        if let Err(e) = self.sessions.require_role(session, ServiceRoleCap::PublicRead) { return self.reply_auth_err("units.basis.list", &e); }
        if args.keys().any(|k| k != "kind") {
            if let Some(JsonValue::String(kind)) = args.get("kind")
                && !ALL_UNITS.iter().map(|(u, _)| *u).chain([U::Kilogram, U::KgPerCubicMetre])
                    .any(|u| u.kind().name() == kind.trim())
            {
                return self.reply_refusal("units.basis.list", 201, "InvalidKind",
                    "Unknown unit kind filter.", ExitCode::Usage, vec![]);
            }
            return self.handle_registered_bases(session, args);
        }
        const ALL_UNITS: [(U, Option<&str>); 19] = [(U::Dth, Some("BTU-IT")), (U::Mmbtu, Some("BTU-IT")), (U::Gigajoule, Some("SI")), (U::Mcf, None), (U::ThousandCubicMetres, None), (U::Barrel, None), (U::CubicMetre, None), (U::BarrelMile, None), (U::Hour, Some("BASE-HOUR")), (U::Second, Some("SI")), (U::MechanicalHorsepower, Some("BASE-HP-MECH")), (U::Watt, Some("SI")), (U::Mile, Some("BASE-MILE")), (U::Metre, Some("SI")), (U::Pascal, Some("SI")), (U::Kelvin, Some("SI")), (U::KelvinDelta, Some("SI")), (U::Fraction, Some("SI")), (U::FractionDelta, Some("SI"))];
        let kind_filter = match args.get("kind") { None | Some(JsonValue::Null) => None, Some(JsonValue::String(s)) => { let k = s.trim(); if !ALL_UNITS.iter().any(|(u, _)| u.kind().name() == k) { return self.reply_refusal("units.basis.list", 201, "InvalidKind", "unknown unit kind filter.", ExitCode::Usage, vec![]); } Some(k) }, Some(_) => return self.reply_refusal("units.basis.list", 201, "InvalidKind", "kind must be a string.", ExitCode::Usage, vec![]) };
        let units: Vec<JsonValue> = ALL_UNITS.iter().filter(|(u, _)| kind_filter.is_none_or(|k| u.kind().name() == k)).map(|(u, basis)| JsonValue::Object(BTreeMap::from([("symbol".into(), JsonValue::string(u.symbol())), ("kind".into(), JsonValue::string(u.kind().name())), ("default_basis".into(), basis.map_or(JsonValue::Null, JsonValue::string)), ("target_scale".into(), JsonValue::unsigned(u64::from(u.target_scale()))), ("requires_cited_tariff_row".into(), JsonValue::Bool(basis.is_none()))]))).collect();
        let constants: Vec<JsonValue> = fpline_units::constants::all().into_iter().map(|c| JsonValue::Object(BTreeMap::from([("id".into(), JsonValue::string(c.id)), ("numerator".into(), JsonValue::string(c.value.numerator().to_string())), ("denominator".into(), JsonValue::string(c.value.denominator().to_string())), ("source".into(), JsonValue::string(c.source))]))).collect();
        let data = BTreeMap::from([("units".into(), JsonValue::Array(units.clone())), ("constants".into(), JsonValue::Array(constants.clone())), ("tariff_gas_and_liquid_bases_require_cited_rows".into(), JsonValue::Bool(true)), ("heating_value_requires_claim".into(), JsonValue::Bool(true))]);
        self.reply_ok("units.basis.list", self.latest_anchor_id.clone(), data, format!("{} unit(s), {} exact §38.2 constant(s)", units.len(), constants.len()))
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
        let evidence = self.observe_record_time()?;
        self.publish_current_anchor_with_evidence(evidence)
    }

    pub(crate) fn publish_current_anchor_with_evidence(&mut self, evidence: TimeEvidence) -> Result<String, String> {
        self.check_record_time(evidence)?;
        self.anchor_counter = self.anchor_counter.checked_add(1).ok_or("anchor counter exhausted")?;
        let anchor_id = format!("anc_{:016}", self.anchor_counter);
        let anchor = publish_anchor(
            &self.ledger,
            &anchor_id,
            REPLAY_REGISTRY_EPOCH,
            1,
            self.sessions.policy_epoch(),
            self.tz_snapshot_digest,
            self.stack_lock_digest,
            "m0-dev",
            evidence,
        )
        .map_err(|e| format!("publish anchor: {e}"))?;
        let stored = StoredAnchor { anchor, observed_at: evidence.observed_at().unix_seconds() };
        stored.persist(&self.data_dir, self.sessions.active_world())?;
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
    #[allow(clippy::result_large_err)]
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
    #[allow(clippy::result_large_err)]
    pub(crate) fn begin_keyed_write(
        &mut self, session: &VerifiedSession, cell: Option<&str>, verb: &str, expected_family: &str,
        ref_field: &str, args: &BTreeMap<String, JsonValue>, idem_key: Option<&str>,
    ) -> Result<(String, String, String), ServiceReply> {
        let msg = format!("Idempotency key already committed with a different {verb} payload.");
        match self.check_required_keyed(session, cell, verb, expected_family, args, idem_key, &msg)? {
            Ok(triple) => Ok(triple),
            Err((_sk, rec)) => {
                let anchor = self.flush_replay_durability(session, cell, verb)?;
                Err(self.keyed_replay_reply(verb, anchor, ref_field, &rec))
            }
        }
    }

    fn keyed_replay_reply(
        &self, verb: &str, anchor: Option<String>, ref_field: &str, rec: &StoredIdempotencyRecord,
    ) -> ServiceReply {
        let data = BTreeMap::from([
            ("already_prepared".into(), JsonValue::Bool(true)),
            (ref_field.into(), JsonValue::string(&rec.status_ref)),
            ("outcome_json".into(), JsonValue::string(&rec.outcome_json)),
        ]);
        self.reply_ok(verb, anchor, data, format!("{verb} replay {}", rec.status_ref))
    }

    /// Retry pending idempotency-file persistence and lagging anchor publication on idempotent replay.
    #[allow(clippy::result_large_err)]
    pub(crate) fn flush_replay_durability(&mut self, session: &VerifiedSession, cell: Option<&str>, verb: &str) -> Result<Option<String>, ServiceReply> {
        if self.idempotency.is_dirty() && let Err(e) = self.idempotency.persist() && cell.is_none() {
            return Err(self.reply_refusal_for(Some(session), cell, verb, 505, "Indeterminate", &format!("replay idempotency persist failed: {e}"), ExitCode::Indeterminate, vec![]));
        }
        if cell.and_then(ContextId::parse).is_some_and(|c| self.anchor_lags_context(c)) {
            return self.publish_current_anchor().map(Some).map_err(|e| self.reply_refusal_for(Some(session), cell, verb, 505, "Indeterminate", &format!("replay anchor publish failed: {e}"), ExitCode::Indeterminate, vec![]));
        }
        Ok(self.latest_anchor_id.clone())
    }

    fn check_record_time(&self, evidence: TimeEvidence) -> Result<(), String> {
        self.check_record_time_at_retained_heads(evidence, None)
    }

    fn check_record_time_at_retained_heads(
        &self,
        evidence: TimeEvidence,
        repair: Option<&RepairPlan>,
    ) -> Result<(), String> {
        // A cut cannot claim a record time earlier than any included head. The
        // contexts are bounded; do not scan or rebuild projections to read time.
        for context in ALL_SERVICE_CONTEXTS {
            let batches = self.ledger.batches_for(context);
            let retained_head = match repair.filter(|plan| plan.context == context) {
                Some(plan) if plan.verified_prefix_seq == 0 => None,
                Some(plan) => {
                    let index = batches.binary_search_by_key(&plan.verified_prefix_seq, |batch| batch.seq)
                        .map_err(|_| format!("record-time evidence unavailable for repaired {} prefix", context.as_str()))?;
                    let batch = &batches[index];
                    if batch.digest() != plan.verified_head_digest {
                        return Err(format!("record-time evidence differs from repaired {} prefix", context.as_str()));
                    }
                    Some(batch)
                }
                None => batches.last(),
            };
            if retained_head.is_some_and(|batch| {
                batch.record_time.observed_at() > evidence.observed_at()
            }) {
                return Err(format!("record clock precedes committed {} head", context.as_str()));
            }
        }
        Ok(())
    }

    pub(crate) fn observe_record_time(&self) -> Result<TimeEvidence, String> {
        let evidence = self.record_clock.observe()?;
        self.check_record_time(evidence)?;
        Ok(evidence)
    }

    pub(crate) fn record_time_for_write(
        &self,
        session: &VerifiedSession,
        context: ContextId,
        verb: &str,
    ) -> Result<TimeEvidence, Box<ServiceReply>> {
        self.observe_record_time().map_err(|error| Box::new(self.reply_refusal_for(
            Some(session), Some(context.as_str()), verb, 542, "ClockUnavailable",
            &error, ExitCode::Degraded, vec![],
        )))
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
        let safe_verb = if is_valid_wire_verb(verb) { verb } else { "service.dispatch" };
        let safe_title = sanitize_envelope_token(err.title(), "AuthenticationFailed");
        let safe_why = sanitize_envelope_token(&err.to_string(), "Authentication refused.");
        let refusal = Refusal::new(err.refusal_code(), &safe_title, &safe_why, vec![], vec![])
            .expect("sanitized unauthenticated refusal");
        let envelope = Envelope::from_outcome(safe_verb, None, self.mode, Err(refusal))
            .expect("valid unauthenticated refusal envelope");
        ServiceReply {
            envelope,
            exit: ExitCode::Authorization,
            human: format!("FPLINE-REF-{0:03} {safe_title}: {safe_why}\nDisposition await_outcome (FPLINE-REF-{0:03})", err.refusal_code()),
        }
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
        let next_actions = self.eligible_next_actions_for_refusal(session, context_hint, code);
        self.reply_refusal_with_actions(verb, code, title, why, exit, evidence, next_actions)
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn reply_refusal_with_actions(
        &self,
        verb: &str,
        code: u16,
        title: &str,
        why: &str,
        exit: ExitCode,
        evidence: Vec<String>,
        next_actions: Vec<Action>,
    ) -> ServiceReply {
        let (title, why) = crate::refusals::worded(code, title, why, exit);
        let safe_title = sanitize_envelope_token(&title, "ServiceRefusal");
        let safe_why = sanitize_envelope_token(&why, "Operation refused.");
        let safe_evidence: Vec<String> = evidence
            .iter()
            .map(|e| sanitize_envelope_token(e, "evidence"))
            .collect();
        let safe_verb = if is_valid_wire_verb(verb) { verb } else { "service.dispatch" };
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

    pub(crate) fn reply_refusal_object(
        &self,
        verb: &str,
        refusal: Refusal,
        exit: ExitCode,
    ) -> ServiceReply {
        let safe_verb = if is_valid_wire_verb(verb) { verb } else { "service.dispatch" };
        let human = format!(
            "FPLINE-REF-{:03} {}: {}",
            refusal.code(),
            refusal.title(),
            refusal.why()
        );
        let actions = refusal.fix().to_vec();
        let envelope = Envelope::from_outcome(
            safe_verb,
            self.latest_anchor_id.clone(),
            self.mode,
            Err(refusal),
        )
        .and_then(|env| env.with_actions(actions))
        .expect("valid FMT-ENV-1 refusal envelope");
        ServiceReply { envelope, exit, human }
    }

    pub(crate) fn build_read_action(
        &self,
        session: &VerifiedSession,
        verb_id: &str,
        args: BTreeMap<String, JsonValue>,
        why: &str,
    ) -> Option<Action> {
        let row = VerbRow {
            id: verb_id.into(),
            class: VerbClass::Read,
            effect: VerbEffect::None,
            key_family: None,
            modes: vec![self.mode.into_registry_mode()],
            input_schema: "fpline.read/1".into(),
            output_schema: "fpline.env/1".into(),
            refusals: vec![],
            idempotency: Idempotency::None,
            examples: vec![],
            mcp_cluster: "none".into(),
            tui_view: "none".into(),
            required_principal: None,
        };
        let spec = ActionSpec {
            schema_version: 1,
            args,
            anchor: self.latest_anchor_id.clone(),
            route: None,
            key: ActionKey::None,
            bindings: ActionBindings::default(),
            why: sanitize_envelope_token(why, "Follow-up read action."),
        };
        let ctx = ActionContext {
            world: self.sessions.active_world(),
            mode: self.mode,
            principal: session.principal_id.as_str(),
            interactive: session.surface == crate::session::CallerSurface::InteractiveHuman,
            expected_schema_version: 1,
        };
        Action::from_registry(&row, spec, &ctx).ok()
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

pub(crate) use fpline_envelope::wire_args::{
    insert_idem_fields, json_u64, optional_bool_arg, optional_nonblank_str_arg,
    optional_opt_str_arg, optional_str_arg, parse_strict_i64_field,
};
use fpline_envelope::wire_args::{
    args_contain_protected_flag_key, is_valid_wire_verb, optional_u32_arg,
    parse_optional_decimal_bound, sanitize_envelope_token,
};
pub(crate) use fpline_formats::hex::encode as hex_bytes;
pub(crate) use fpline_formats::http_endpoint::{
    format_http_endpoint, norm_http_endpoint, parse_http_endpoint_parts,
};
pub use fpline_runtime::fs_ops::{ensure_harvester_dir, unique_archive_dest};
use fpline_runtime::fs_ops::load_or_create_lane_secret;
pub(crate) use fpline_time::chicago::{
    GasDayResolveErr, parse_naesb_cycle, pinned_chicago_zones,
    resolve_chicago_gas_day,
};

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

pub fn read_bounded_regular_file(path: &Path, max_bytes: usize) -> Result<Vec<u8>, String> {
    OsDurableFs::new().read_bytes_bounded(path, max_bytes).map_err(|e| e.to_string())
}

pub(crate) fn parse_business_calendar_arg(
    args: &BTreeMap<String, JsonValue>,
    expected_zone: &str,
) -> Result<Option<(fpline_time::business::BusinessCalendarRegistry, fpline_time::business::CalendarRequest)>, String> {
    let Some(val) = args.get("business_calendar").filter(|v| !matches!(v, JsonValue::Null)) else { return Ok(None); };
    let raw = json::encode(val).map_err(|e| format!("encode business_calendar: {e}"))?;
    fpline_projection::calendar_codec::parse_business_calendar_json(&raw, expected_zone)
}

impl ServiceNode {
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn commit_decoded_cell_fil(&mut self, session: &VerifiedSession, deltas: Vec<DeltaRecord>, events: Vec<ProjectionEvent>, scoped_key: Option<String>, req_digest: String, status_ref: String, mut data: BTreeMap<String, JsonValue>, human: String) -> ServiceReply {
        let head = self.ledger.head(ContextId::CellFil);
        let witness = HeadWitness { context: ContextId::CellFil, subject: "*".into(), expected_seq: head.seq, expected_digest: head.digest };
        let writer = self.ledger.writer_owner(ContextId::CellFil).unwrap_or("fplined-CELL-FIL").to_owned();
        let ev = match self.record_time_for_write(session, ContextId::CellFil, "filing.ingest") {
            Ok(v) => v,
            Err(r) => return *r,
        };
        let rec = match self.ledger.append_batch(ContextId::CellFil, format!("batch-fil-{}", head.seq + 1), &writer, "m0-dev", self.stack_lock_digest, DurabilityClass::Durable, deltas, vec![witness], Some(ev)) { Ok(r) => r, Err(e) => return self.reply_ledger_error(session, ContextId::CellFil, "filing.ingest", e) };
        let _ = self.supervisor.record_verified_commit(ContextId::CellFil.as_str(), rec.seq);
        data.insert("seq".into(), JsonValue::unsigned(rec.seq));
        let outcome_str = json::encode(&JsonValue::Object(data.clone())).map(|b| String::from_utf8_lossy(&b).into_owned()).unwrap_or_default();
        let had_idem = scoped_key.is_some();
        if let Some(key) = scoped_key { self.idempotency.record_committed_in_memory(StoredIdempotencyRecord { key, request_digest: req_digest, origin_principal: session.principal_id.clone(), status_ref, outcome_json: outcome_str }); }
        let pbatch = ProjectionBatch { context: "CELL-FIL".into(), seq: rec.seq, batch_digest: *rec.digest.as_bytes(), events };
        if let Err(e) = self.projection.apply_batch(&pbatch) { self.projection.begin_rebuild("CELL-FIL projection apply failed after commit"); return self.reply_refusal_for(Some(session), Some("CELL-FIL"), "filing.ingest", 541, "ProjectionRebuilding", &e.to_string(), ExitCode::Degraded, vec![]); }
        self.batches_projected.push(pbatch);
        let new_anchor = match self.publish_current_anchor_with_evidence(ev) { Ok(a) => a, Err(e) => { self.projection.begin_rebuild("CELL-FIL anchor publish failed after commit"); return self.reply_refusal_for(Some(session), Some("CELL-FIL"), "filing.ingest", 505, "Indeterminate", &format!("CELL-FIL committed seq {} but anchor publish failed: {e}", rec.seq), ExitCode::Indeterminate, vec![]); } };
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
                let pre = match fpline_filing::ingest_codec::decode_etariff_ingest(raw_xml.as_bytes(), &def_pipe, exp_sha, "probe") {
                    Ok(d) => d,
                    Err(e) => return bad("InvalidEtariffXml", &e),
                };
                let gtext = match self.check_gtext_quarantine("filing.ingest", args, hash(raw_xml.as_bytes()), &def_pipe, raw_xml.as_bytes(), "etariff_xml") {
                    Ok(v) => v,
                    Err(r) => return r,
                };
                let (cas_m, _) = match self.cas.put_bytes(raw_xml.as_bytes()) { Ok(v) => v, Err(e) => return self.reply_refusal("filing.ingest", 542, "CasWriteFailed", &e.to_string(), ExitCode::Degraded, vec![]) };
                let doc = match fpline_filing::ingest_codec::decode_etariff_ingest(raw_xml.as_bytes(), &def_pipe, exp_sha, &cas_m.root.to_hex()[..12]) {
                    Ok(d) => d,
                    Err(e) => return self.reply_refusal("filing.ingest", 201, "InvalidEtariffXml", &e, ExitCode::Usage, vec![]),
                };
                let sha_hex = hex_bytes(&pre.source_sha256);
                let (mut ids, mut rows, mut dmaps) = (Vec::new(), Vec::new(), Vec::new());
                for r in doc.records {
                    dmaps.push(BTreeMap::from([("tariff_id".into(), JsonValue::string(&r.tariff_id)), ("pipeline_id".into(), JsonValue::string(&r.pipeline_id)), ("section_id".into(), JsonValue::string(&r.section_id)), ("title".into(), JsonValue::string(&r.title)), ("body".into(), JsonValue::string(&r.body)), ("effective_utc_ns".into(), JsonValue::string("1751328000000000000"))]));
                    ids.push(r.tariff_id.clone());
                    rows.push(ProjectionEvent::UpsertTariffText(fpline_projection::TariffTextRow { tariff_id: r.tariff_id, context: "CELL-FIL".into(), seq: next_seq, pipeline_id: r.pipeline_id, section_id: r.section_id, title: r.title, body: r.body, effective_utc_ns: 1_751_328_000_000_000_000, source_cas_digest: *cas_m.root.as_bytes() }));
                }
                let sref = format!("etrf_{}", &cas_m.root.to_hex()[..16]);
                let data = BTreeMap::from([("already_prepared".into(), JsonValue::Bool(false)), ("record_kind".into(), JsonValue::string("etariff_xml")), ("seq".into(), JsonValue::unsigned(next_seq)), ("cas_root".into(), JsonValue::string(cas_m.root.to_hex())), ("source_sha256".into(), JsonValue::string(&sha_hex)), ("tariff_count".into(), JsonValue::unsigned(doc.tariff_count as u64)), ("record_count".into(), JsonValue::unsigned(doc.record_count as u64)), ("indexed_tariff_ids".into(), JsonValue::Array(ids.iter().map(JsonValue::string).collect())), ("g_text_quarantine".into(), gtext)]);
                let mut deltas = Vec::new();
                if dmaps.is_empty() {
                    let mut m = BTreeMap::from([("source_sha256".into(), JsonValue::string(&sha_hex)), ("tariff_count".into(), JsonValue::unsigned(doc.tariff_count as u64)), ("record_count".into(), JsonValue::unsigned(0))]);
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
                self.commit_decoded_cell_fil(session, deltas, rows, scoped_key, req_digest, sref, data, format!("ingested etariff_xml ({} tariffs, {} records)", doc.tariff_count, doc.record_count))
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
                let decoded = match fpline_filing::bls::decode_bls_year(raw_json.as_bytes(), sha, series_id, year) {
                    Ok(o) => o,
                    Err(e) => return bad("InvalidBls", &format!("fpline-filing BLS decode failed: {e}")),
                };
                let obs = decoded.observations;
                let mean = decoded.raw_monthly_mean;
                let mean_exact = JsonValue::string(format!("{}/{}", mean.numerator(), mean.denominator()));
                let parser_id = JsonValue::string(fpline_filing::bls::PARSER_ID);
                let (cas_m, _) = match self.cas.put_bytes(raw_json.as_bytes()) { Ok(v) => v, Err(e) => return self.reply_refusal("filing.ingest", 542, "CasWriteFailed", &e.to_string(), ExitCode::Degraded, vec![]) };
                let sha_hex = hex_bytes(&sha);
                let sref = format!("bls_{}", &cas_m.root.to_hex()[..16]);
                let obs_arr: Vec<JsonValue> = obs.iter().map(|o| JsonValue::Object(BTreeMap::from([("period".into(), JsonValue::string(o.period.to_string())), ("raw_token".into(), JsonValue::string(&o.raw_token)), ("preliminary".into(), JsonValue::Bool(o.preliminary)), ("locator".into(), JsonValue::string(&o.locator))]))).collect();
                let mut dm = BTreeMap::from([
                    ("source_sha256".into(), JsonValue::string(&sha_hex)), ("series_id".into(), JsonValue::string(series_id)),
                    ("year".into(), JsonValue::Number(year.to_string())), ("observation_count".into(), JsonValue::unsigned(obs.len() as u64)),
                    ("parser_id".into(), parser_id), ("raw_monthly_mean_exact".into(), mean_exact),
                ]);
                let mut data = dm.clone();
                data.extend([
                    ("already_prepared".to_owned(), JsonValue::Bool(false)), ("record_kind".to_owned(), JsonValue::string("bls")),
                    ("seq".to_owned(), JsonValue::unsigned(next_seq)), ("cas_root".to_owned(), JsonValue::string(cas_m.root.to_hex())),
                    ("observations".to_owned(), JsonValue::Array(obs_arr)),
                ]);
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
                let gtext = match self.check_gtext_quarantine("filing.ingest", args, hash(raw_xml.as_bytes()), part, raw_xml.as_bytes(), &format!("{title}-cfr-{part}")) {
                    Ok(v) => v,
                    Err(r) => return r,
                };
                let (cas_m, _) = match self.cas.put_bytes(raw_xml.as_bytes()) { Ok(v) => v, Err(e) => return self.reply_refusal("filing.ingest", 542, "CasWriteFailed", &e.to_string(), ExitCode::Degraded, vec![]) };
                let sha_hex = hex_bytes(&sha);
                let sref = format!("ecfr_{}", &cas_m.root.to_hex()[..16]);
                let data = BTreeMap::from([("already_prepared".into(), JsonValue::Bool(false)), ("record_kind".into(), JsonValue::string("ecfr_xml")), ("seq".into(), JsonValue::unsigned(next_seq)), ("cas_root".into(), JsonValue::string(cas_m.root.to_hex())), ("source_sha256".into(), JsonValue::string(&sha_hex)), ("title".into(), JsonValue::unsigned(u64::from(title))), ("part".into(), JsonValue::string(part)), ("edition".into(), JsonValue::string(edition.to_string())), ("division_count".into(), JsonValue::unsigned(doc.divisions().len() as u64)), ("section_count".into(), JsonValue::unsigned(doc.sections().len() as u64)), ("g_text_quarantine".into(), gtext)]);
                let mut dm = BTreeMap::from([("source_sha256".into(), JsonValue::string(&sha_hex)), ("title".into(), JsonValue::unsigned(u64::from(title))), ("part".into(), JsonValue::string(part)), ("edition".into(), JsonValue::string(edition.to_string())), ("section_count".into(), JsonValue::unsigned(doc.sections().len() as u64))]);
                attach_idem(&mut dm, &sref, &data);
                let Ok(pb) = json::encode(&JsonValue::Object(dm)) else { return self.reply_refusal("filing.ingest", 201, "InvalidEcfrXml", "cannot encode eCFR metadata delta.", ExitCode::Usage, vec![]); };
                let hum = format!("ingested ecfr_xml {title} CFR {part} @ {edition} ({} sections)", doc.sections().len());
                self.commit_decoded_cell_fil(session, vec![DeltaRecord { kind: "filing.ecfr".into(), lane: "operator".into(), subject: sref.clone(), cas_root: Some(cas_m.root), refs: Vec::new(), payload: pb }], Vec::new(), scoped_key, req_digest, sref, data, hum)
            }
        }
    }
    #[cfg(feature = "m0")]
    pub(crate) fn check_gtext_quarantine(&self, verb: &str, args: &BTreeMap<String, JsonValue>, cas_digest: Digest, source_ref: &str, raw_bytes: &[u8], locator: &str) -> Result<JsonValue, ServiceReply> {
        let reject = optional_bool_arg(args, "reject_quarantined", false).map_err(|m| self.reply_refusal(verb, 201, "InvalidFlag", m, ExitCode::Usage, vec![]))?;
        let anchor_id = self.latest_anchor_id.as_deref().unwrap_or("anc_gtext_00000001");
        let seq = self.ledger.head(ContextId::CellFil).seq.max(1);
        let (quarantined, raw) = fpline_filing::w26_bridge::scan_untrusted_text_gtext_json(self.sessions.active_world(), anchor_id, seq, cas_digest, source_ref, raw_bytes, locator)
            .map_err(|m| self.reply_refusal(verb, 542, "GTextScanFailed", &m, ExitCode::Degraded, vec![]))?;
        if reject && quarantined {
            return Err(self.reply_refusal(verb, 483, "ToolRoutingInData", "UntrustedText G-TEXT quarantine flagged prompt-injection or tool-routing pattern in source text.", ExitCode::Authorization, vec![]));
        }
        Ok(json::parse(&raw).unwrap_or(JsonValue::Null))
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
    #[allow(clippy::result_large_err)]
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
        self.commit_keyed_cell_batch_with_evidence(
            session, verb, context, batch_prefix, delta_kind, delta_lane, delta_subject,
            pure_map, scoped_key, req_digest, status_ref, build_outcome, ev,
        )
    }

    /// Retain the admitted clock's source, observation and uncertainty together.
    #[allow(clippy::too_many_arguments)]
    #[allow(clippy::result_large_err)]
    pub(crate) fn commit_keyed_cell_batch_with_evidence(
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
        ev: TimeEvidence,
    ) -> Result<(Digest, u64, String), ServiceReply> {
        let ctx_s = context.as_str();
        let cas_bytes = json::encode(&JsonValue::Object(pure_map.clone()))
            .map_err(|e| self.reply_refusal_for(Some(session), Some(ctx_s), verb, 542, "EncodeFailed", &e.to_string(), ExitCode::Degraded, vec![]))?;
        let (cas_m, _) = self.cas.put_bytes(&cas_bytes)
            .map_err(|e| self.reply_refusal_for(Some(session), Some(ctx_s), verb, 542, "CasWriteFailed", &e.to_string(), ExitCode::Degraded, vec![]))?;
        let head = self.ledger.head(context);
        let outcome_json = build_outcome(cas_m.root, head.seq + 1);
        let mut dmap = pure_map;
        insert_idem_fields(&mut dmap, &scoped_key, &req_digest, &session.principal_id, &status_ref, Some(&outcome_json));
        let payload = json::encode(&JsonValue::Object(dmap))
            .map_err(|e| self.reply_refusal_for(Some(session), Some(ctx_s), verb, 542, "EncodeFailed", &e.to_string(), ExitCode::Degraded, vec![]))?;
        let delta = DeltaRecord { kind: delta_kind.into(), lane: delta_lane.into(), subject: delta_subject, cas_root: Some(cas_m.root), refs: Vec::new(), payload };
        let witness = HeadWitness { context, subject: "*".into(), expected_seq: head.seq, expected_digest: head.digest };
        let receipt = self.append_durable_delta(context, batch_prefix, delta, witness, ev)
            .map_err(|e| self.reply_ledger_error(session, context, verb, e))?;
        let idem = StoredIdempotencyRecord { key: scoped_key, request_digest: req_digest, origin_principal: session.principal_id.clone(), status_ref, outcome_json };
        let anchor = self.finalize_idem_commit(session, ctx_s, verb, "", receipt.seq, Some(idem))?;
        Ok((cas_m.root, receipt.seq, anchor))
    }
}

pub(crate) fn decode_tariff_delta(seq: u64, delta: &DeltaRecord) -> Option<fpline_projection::TariffTextRow> {
    fpline_projection::delta_codec::decode_tariff_delta_payload(seq, delta.cas_root, &delta.payload)
}

pub(crate) fn decode_filing_delta(seq: u64, delta: &DeltaRecord) -> Option<FilingFactRow> {
    fpline_projection::delta_codec::decode_filing_delta_payload(seq, delta.cas_root, &delta.payload)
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
    fpline_ledger::anchor::anchor_number(id)
}

// Keep the last acknowledged cut outside the numbered archive. Otherwise
// losing its newest file and the corresponding ledger suffix together looks
// exactly like a clean restart at the preceding cut.
const PUBLISHED_ANCHOR: &str = "published.anchor";

fn load_anchors(
    data_dir: &Path,
    world: &WorldId,
    ledger: &LedgerStore,
) -> Result<BTreeMap<String, StoredAnchor>, String> {
    let dir = data_dir.join("ops");
    let reader = OsDurableFs::new();
    // Older stores have only the archive. A present but unreadable copy
    // cannot be treated as an older store.
    let mut published = reader.read_bytes_bounded_opt(&data_dir.join(PUBLISHED_ANCHOR), json::MAX_BYTES)
        .map_err(|e| format!("FPLINE-REF-542 read published anchor: {e}"))?;
    let mut anchors = BTreeMap::new();
    for entry in fs::read_dir(&dir).map_err(|e| format!("read anchor archive: {e}"))? {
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
        let bytes = reader.read_bytes_bounded(&path, json::MAX_BYTES)
            .map_err(|e| format!("read durable anchor {id}: {e}"))?;
        let record = StoredAnchor::decode(&bytes, id, world)
            .ok_or_else(|| format!("corrupt or foreign durable anchor {id}"))?;
        // A crash after archive publication can leave the copy one or more
        // cuts behind. The newer immutable entries still win in that case.
        if published.as_deref() == Some(bytes.as_slice()) {
            published = None;
        }
        anchors.insert(id.to_owned(), record);
    }
    if let Some(bytes) = published {
        let envelope = json::parse(&bytes)
            .map_err(|e| format!("FPLINE-REF-542 invalid published anchor: {e}"))?;
        let id = envelope.get("body").and_then(|body| body.get("id")).and_then(JsonValue::as_str)
            .filter(|id| anchor_number(id).is_some())
            .ok_or("FPLINE-REF-542 invalid published anchor ID")?;
        let record = StoredAnchor::decode(&bytes, id, world)
            .ok_or_else(|| format!("FPLINE-REF-542 corrupt or foreign published anchor {id}"))?;
        if anchors.contains_key(id) {
            return Err(format!("FPLINE-REF-542 published anchor {id} conflicts with its archive"));
        }
        // Restore only a missing latest entry, never a conflicting file or
        // an unverified historical cut. Do not rewrite the receipt on error.
        if anchors.keys().filter_map(|key| anchor_number(key)).max() > anchor_number(id) {
            return Err(format!("FPLINE-REF-542 missing historical archive for published anchor {id}"));
        }
        ledger.verify_published_cut(&record.anchor).map_err(|e| e.to_string())?;
        persist_archive_entry(&dir, id, &bytes)?;
        anchors.insert(id.to_owned(), record);
    }
    Ok(anchors)
}

fn persist_archive_entry(dir: &Path, id: &str, bytes: &[u8]) -> Result<(), String> {
    publish_durable(
        dir, &format!("{id}.json"), bytes,
        IntegrityCheck::Blake3(hash(bytes)), DurabilityClass::Durable, true,
    ).map(|_| ()).map_err(|e| format!("persist durable anchor {id}: {e}"))
}

impl StoredAnchor {
    fn persist(&self, data_dir: &Path, world: &WorldId) -> Result<(), String> {
        let bytes = fpline_ledger::anchor::encode_stored_anchor_json(&self.anchor, self.observed_at, &world.to_string())?;
        persist_archive_entry(&data_dir.join("ops"), &self.anchor.anchor_id, &bytes)?;
        // Acknowledge only once both names have been flushed. The caller
        // keeps the prior in-memory cut if this second publication fails.
        publish_durable(
            data_dir, PUBLISHED_ANCHOR, &bytes,
            IntegrityCheck::Blake3(hash(&bytes)), DurabilityClass::Durable, false,
        ).map(|_| ()).map_err(|e| format!("persist published anchor {}: {e}", self.anchor.anchor_id))
    }

    fn decode(bytes: &[u8], id: &str, world: &WorldId) -> Option<Self> {
        let (observed_at, anchor) = fpline_ledger::anchor::decode_stored_anchor_json(bytes, id, &world.to_string())?;
        Some(Self { anchor, observed_at })
    }
}

impl ServiceNode {
    /// Record an optional committed idempotency entry, publish the updated anchor, and persist the idempotency log.
    #[allow(clippy::result_large_err)]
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

    #[allow(clippy::type_complexity)]
    #[allow(clippy::result_large_err)]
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
}

fn count_regular_files_readonly(dir: &Path) -> usize {
    let Ok(meta) = fs::symlink_metadata(dir) else { return 0; };
    if meta.file_type().is_symlink() || !meta.file_type().is_dir() { return 0; }
    let Ok(rd) = fs::read_dir(dir) else { return 0; };
    let mut n = 0usize;
    for entry in rd.flatten() {
        let p = entry.path();
        if let Ok(m) = fs::symlink_metadata(&p) {
            if m.file_type().is_symlink() { continue; }
            if m.file_type().is_dir() { n = n.saturating_add(count_regular_files_readonly(&p)); }
            else if m.file_type().is_file() { n = n.saturating_add(1); }
        }
    }
    n
}

// FMT-ERB-1 can hold more evidence than a single FMT-ENV-1 reply.
fn erb_object(encoded: Result<Vec<u8>, fpline_formats::CodecError>) -> Result<BTreeMap<String, JsonValue>, String> {
    let bytes = encoded.map_err(|e| format!("Cannot encode recovery evidence as JSON. {e}"))?;
    match json::parse(&bytes) {
        Ok(JsonValue::Object(data)) => Ok(data),
        Ok(_) => Err("Recovery evidence must be a JSON object.".into()),
        Err(e) => Err(format!("Cannot represent recovery evidence in a service reply. {e}")),
    }
}

fn live_segment_versions() -> BTreeSet<u16> {
    let policy = fpline_ledger::SEG_VERSION_POLICY;
    (policy.oldest_live()..=policy.current()).collect()
}

// Seal exactly the canonical TOML used by the shipped readers. Archive
// contents are evidence only and never replace the running service's policy.
fn replay_registries() -> Result<&'static BTreeMap<String, String>, String> {
    use fpline_registry::canonical::{CanonicalGates, CanonicalRefusals, CanonicalReplayClasses, CanonicalVerbs};
    use fpline_registry::profile::{canonical, parse};
    static DOCS: std::sync::OnceLock<Result<BTreeMap<String, String>, String>> = std::sync::OnceLock::new();
    DOCS.get_or_init(|| {
        let mut docs = BTreeMap::new();
        for (name, source, digest) in [
            ("gates.toml", include_str!("../../../registries/gates.toml"), CanonicalGates::embedded().digest()),
            ("refusals.toml", include_str!("../../../registries/refusals.toml"), CanonicalRefusals::embedded().digest()),
            ("replay_classes.toml", include_str!("../../../registries/replay_classes.toml"), CanonicalReplayClasses::embedded().digest()),
            ("verbs.toml", include_str!("../../../registries/verbs.toml"), CanonicalVerbs::embedded().digest()),
        ] {
            let text = canonical(&parse(source)?);
            if hash(text.as_bytes()) != digest {
                return Err(format!("Cannot reproduce shipped registry {name}."));
            }
            docs.insert(name.to_owned(), text);
        }
        Ok(docs)
    }).as_ref().map_err(Clone::clone)
}

// An older epoch-only bundle can still recover bytes. It cannot establish
// that the local decoder has the same registries, even at the same epoch.
fn available_replay_epochs(
    bundle: &fpline_formats::erb::EvidenceRecoveryBundle,
) -> Result<BTreeMap<String, u64>, String> {
    let mut epochs = BTreeMap::new();
    for (name, text) in replay_registries()? {
        if !bundle.registry_epochs.contains_key(name) {
            return Err(format!("Missing required replay registry epoch for {name}."));
        }
        if fpline_ledger::recovery::registry_digest(bundle, name) == Some(*hash(text.as_bytes()).as_bytes()) {
            epochs.insert(name.clone(), REPLAY_REGISTRY_EPOCH);
        }
    }
    Ok(epochs)
}

fn record_forecast_recovery(
    data: &mut BTreeMap<String, JsonValue>, recovery: fpline_ledger::recovery::ForecastRecovery,
) -> &'static str {
    use fpline_ledger::recovery::ForecastRecovery;
    let (tag, note) = match recovery {
        ForecastRecovery::NotChecked => ("not_checked", ", forecast recovery unchecked"),
        ForecastRecovery::NotRequired => ("not_required", ""),
        ForecastRecovery::Verified => ("verified", ""),
        ForecastRecovery::MissingVault => ("missing_vault", ", forecast recovery requires the sealed vault"),
        ForecastRecovery::Unavailable => ("unavailable", ", forecast history could not be reopened"),
    };
    data.insert("forecast_recovery".into(), JsonValue::string(tag));
    note
}

fn erb_manifest_json(
    erb_id: &str,
    digest_hex: &str,
    b: &fpline_formats::erb::EvidenceRecoveryBundle,
) -> Result<BTreeMap<String, JsonValue>, String> {
    let rc = fpline_registry::canonical::CanonicalReplayClasses::embedded();
    let m0: Vec<&str> = rc.m0_qualified_classes().into_iter().map(|c| c.id.as_str()).collect();
    let mut data = erb_object(fpline_formats::erb::encode_manifest_json(erb_id, digest_hex, b, &m0))?;
    // Show the historical pin even when this binary embeds a newer stack.
    // Only destination verification can establish that the file survived.
    let included = b.external_receipts.iter().any(|r| r.receipt_id == fpline_formats::erb::STACK_LOCK_RECEIPT);
    data.insert("stack_lock_digest".into(), JsonValue::string(Digest::from_bytes(b.stack_lock_digest).to_hex()));
    data.insert("stack_lock_included".into(), JsonValue::Bool(included));
    let registries = b.registry_epochs.iter().map(|(name, epoch)| {
        let digest = fpline_ledger::recovery::registry_digest(b, name);
        (name.clone(), JsonValue::Object(BTreeMap::from([
            ("epoch".into(), JsonValue::unsigned(*epoch)),
            ("blake3".into(), digest.map_or(JsonValue::Null, |d| JsonValue::string(Digest::from_bytes(d).to_hex()))),
        ])))
    }).collect();
    data.insert("registries".into(), JsonValue::Object(registries));
    // Names and digests are also subject to the envelope's size bound.
    json::encode_object(&data).map_err(|e| format!("Cannot represent recovery registries in a service reply. {e}"))?;
    Ok(data)
}

/// Include the socket's human and exit fields in the JSON size limit.
pub(crate) fn check_success_wire_reply(reply: &ServiceReply) -> Result<(), String> {
    if reply.exit != ExitCode::Ok {
        return Err(reply.human.clone());
    }
    let envelope = reply.envelope.to_value().map_err(|e| e.to_string())?;
    crate::socket::encode_wire_reply(reply.exit, &reply.human, envelope).map(|_| ())
}

fn erb_report_json(rep: &fpline_formats::erb::RecoveryVerificationReport) -> Result<JsonValue, String> {
    erb_object(fpline_formats::erb::encode_report_json(rep)).map(JsonValue::Object)
}
