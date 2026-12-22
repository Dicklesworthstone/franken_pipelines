//! Finite, real HTTPS attempts for the authenticated source owner (BD-046/050).
//!
//! This is a keyless owner API, not a permission-file loader or a general fetch
//! verb. It consumes the existing source admissions and durable governor. The
//! separately inventoried native client is pinned by exact executable hashes,
//! version and invocation profile. Parsers and the daemon gain no network path.
//! Responses are bounded in memory; bulk streaming ingestion is not implied.

mod headers;
mod process;
mod receipt;
#[cfg(test)]
mod tests;

use std::{collections::BTreeSet, fmt, fs::File, io::Read, path::Path,
    process::Command, time::Duration};
use fpline_claim::{ClaimError, DisclosureForm, Projected, Recipient, ScopeId,
    SourceSha256, ViewContext};
use fpline_core::{Digest, WorldId, hash::{hash, sha256_bytes}};
use fpline_envelope::{JsonValue, json};
use fpline_harvest::{HarvestError, HarvestPlan, SourceCatalog, SourceOperation, SourcePolicy, SourceRequest,
    governor::{GovernorConfig, PipelineDay}, response::ReceivedResponse};
use fpline_ledger::ContextRef;
use fpline_registry::{KeyRequirement, SourceAccess};
use fpline_runtime::{harvest_cx, with_root_cx};
use fpline_time::{Instant, TimeEvidence};
use crate::{CallerSurface, ProcessRole, ServiceNode, ServiceRoleCap, SessionCredential, VerifiedSession,
    harvest_store::{CaptureDisposition, CaptureError, CaptureReceipt, DurableRequest, InvocationEnd,
        PendingCapture, PrepareOutcome, ReconciledCapture, TerminatedInvocation, guard_capture_history}, session::AuthError};
use headers::Headers;

const MAX_BODY: usize = 64 * 1024 * 1024;
const MAX_EXECUTABLE: u64 = 64 * 1024 * 1024;

/// Already approved deployment configuration. `inventory_receipt` identifies
/// the owner's external-client inventory; this constructor authenticates no
/// inventory, source permission, native dependency or issuer publication.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct HttpsClientProfile {
    pub canonical_path: String,
    /// Exact first line from the pinned executable's `--version` output.
    pub version: String,
    pub executable_sha256: SourceSha256,
    pub executable_blake3: Digest,
    pub inventory_receipt: Digest,
    pub user_agent: String,
    /// Additional confinement, never a replacement for exact source admission.
    pub allowed_origins: BTreeSet<String>,
    pub connect_timeout_seconds: u64,
    pub total_timeout_seconds: u64,
    pub max_body_bytes: usize,
    pub max_header_bytes: usize,
}

impl HttpsClientProfile {
    pub fn fingerprint(&self) -> Result<Digest, TransportError> {
        self.validate()?;
        Ok(hash(&receipt::profile_bytes(self)?))
    }
    fn validate(&self) -> Result<(), TransportError> {
        if !matches!(self.canonical_path.as_str(), "/usr/bin/curl" | "/usr/local/bin/curl" | "/opt/homebrew/bin/curl")
            || !text_field(&self.version, 1024) || !self.version.starts_with("curl ")
            || !text_field(&self.user_agent, 256) || self.allowed_origins.is_empty() || self.allowed_origins.len() > 64
            || self.allowed_origins.iter().any(|origin| !valid_origin(origin))
            || self.executable_blake3 == Digest::from_bytes([0; 32]) || self.executable_sha256.as_bytes() == &[0; 32]
            || self.inventory_receipt == Digest::from_bytes([0; 32])
            || !(1..=300).contains(&self.total_timeout_seconds)
            || !(1..=self.total_timeout_seconds).contains(&self.connect_timeout_seconds)
            || !(1..=MAX_BODY).contains(&self.max_body_bytes) || !(1..=65_536).contains(&self.max_header_bytes) {
            return Err(TransportError::Invalid("HTTPS client requires an exact approved identity, HTTPS origins and finite supported limits"));
        }
        Ok(())
    }
}

/// Owns every launched child until its exit and bounded output are observed.
/// A failed cleanup stays here and in the durable pending reservation. Dropping
/// this owner requests cancellation but never makes that reservation retryable.
pub struct PinnedHttpsClient {
    profile: HttpsClientProfile,
    fingerprint: Digest,
    probe: Option<process::Running>,
    active: Option<Active>,
    // The verified inode stays open through exec. Linux procfs permits an
    // exact open-file executable path, so a path replacement cannot swap it.
    pinned_file: Option<File>,
    #[cfg(test)]
    loopback: Option<std::net::SocketAddrV4>,
}
impl fmt::Debug for PinnedHttpsClient {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("PinnedHttpsClient").field("profile", &self.fingerprint)
            .field("has_active_attempt", &self.active.is_some()).finish_non_exhaustive()
    }
}
impl PinnedHttpsClient {
    /// Pure configuration validation; executable I/O occurs only after the
    /// ServiceNode authenticates a harvester service session.
    pub fn new(profile: HttpsClientProfile, approved_profile: Digest) -> Result<Self, TransportError> {
        let fingerprint = profile.fingerprint()?;
        if fingerprint != approved_profile { return Err(TransportError::Invalid("HTTPS invocation profile differs from its approved pin")); }
        Ok(Self { profile, fingerprint, probe: None, active: None, pinned_file: None, #[cfg(test)] loopback: None })
    }
    pub fn profile(&self) -> Digest { self.fingerprint }
    pub fn pending_request(&self) -> Option<Digest> { self.active.as_ref().map(|a| a.request.request_id()) }

    fn verify_executable(&mut self) -> Result<(), TransportError> {
        if !cfg!(target_os = "linux") { return Err(TransportError::UnsupportedClient); }
        if let Some(probe) = &mut self.probe {
            if !probe.poll(process::REAP_GRACE) { return Err(TransportError::TerminationUncertain); }
            self.probe = None;
        }
        let path = Path::new(&self.profile.canonical_path);
        if !path.is_file() || std::fs::canonicalize(path).map_err(|_| TransportError::ClientPin)? != path {
            return Err(TransportError::ClientPin);
        }
        let mut bytes = Vec::new();
        let mut executable = File::open(path).map_err(|_| TransportError::ClientPin)?;
        (&mut executable).take(MAX_EXECUTABLE + 1)
            .read_to_end(&mut bytes).map_err(|_| TransportError::ClientPin)?;
        if bytes.len() as u64 > MAX_EXECUTABLE || hash(&bytes) != self.profile.executable_blake3
            || &sha256_bytes(&bytes) != self.profile.executable_sha256.as_bytes() { return Err(TransportError::ClientPin); }
        self.pinned_file = Some(executable);
        // Parse every actual production option before --version, without a URL.
        // An unsupported option/profile fails before a governor reservation.
        let mut command = self.command();
        command.arg("--version");
        let running = with_root_cx(|cx| process::Running::spawn(&harvest_cx(cx), command,
            Duration::from_secs(5), 8192, 8192)).map_err(TransportError::Runtime)??;
        self.probe = Some(running);
        if !self.probe.as_mut().expect("owned probe").poll(Duration::from_secs(5) + process::REAP_GRACE) {
            return Err(TransportError::TerminationUncertain);
        }
        let completed = match self.probe.take().expect("owned probe").complete() {
            Ok(value) => value,
            Err(pending) => { self.probe = Some(pending); return Err(TransportError::TerminationUncertain); },
        };
        let version = std::str::from_utf8(&completed.body.bytes).map_err(|_| TransportError::ClientPin)?;
        if !completed.status.success() || completed.stop != ExecutionStop::Returned
            || completed.body.overflow || completed.body.failed || completed.headers.overflow || completed.headers.failed
            || !completed.headers.bytes.is_empty() || version.lines().next() != Some(self.profile.version.as_str())
            || !version.lines().any(|line| line.strip_prefix("Protocols:").is_some_and(|v| v.split_ascii_whitespace().any(|v| v == "https")))
            || !version.lines().any(|line| line.strip_prefix("Features:").is_some_and(|v| v.split_ascii_whitespace().any(|v| v == "SSL"))) {
            return Err(TransportError::UnsupportedClient);
        }
        Ok(())
    }

    fn command(&self) -> Command {
        #[cfg(target_os = "linux")]
        let path = {
            use std::os::fd::AsRawFd;
            self.pinned_file.as_ref().map_or_else(|| self.profile.canonical_path.clone(),
                |file| format!("/proc/{}/fd/{}", std::process::id(), file.as_raw_fd()))
        };
        #[cfg(not(target_os = "linux"))]
        let path = self.profile.canonical_path.clone();
        let mut command = Command::new(path);
        // --disable MUST be first. Clear ambient proxy, CA overrides, HOME,
        // credentials, dynamic-loader overrides and client configuration.
        command.arg("--disable").env_clear().current_dir("/")
            .args(["--silent", "--no-location", "--no-location-trusted", "--globoff", "--path-as-is",
                "--no-netrc", "--http1.1", "--request", "GET", "--retry", "0", "--max-redirs", "0",
                "--proxy", "", "--noproxy", "*", "--proto", "=https", "--proto-redir", "=https",
                "--header", "Accept-Encoding: identity", "--header", "Connection: close", "--dump-header", "/dev/stderr", "--output", "-"])
            .arg("--user-agent").arg(&self.profile.user_agent)
            .arg("--connect-timeout").arg(self.profile.connect_timeout_seconds.to_string())
            .arg("--max-time").arg(self.profile.total_timeout_seconds.to_string())
            .arg("--max-filesize").arg(self.profile.max_body_bytes.to_string());
        command
    }

    fn request_command(&self, request: &DurableRequest) -> Result<Command, TransportError> {
        let prepared = request.prepared();
        let endpoint = prepared.dispatch().endpoint();
        let origin = endpoint_origin(endpoint).ok_or(TransportError::Invalid("transport requires a canonical admitted HTTPS endpoint"))?;
        if !self.profile.allowed_origins.contains(origin) || prepared.method() != "GET" || !prepared.body().is_empty()
            || prepared.headers().user_agent() != self.profile.user_agent || prepared.headers().accept_encoding() != "identity" {
            return Err(TransportError::Invalid("prepared request exceeds the approved HTTPS invocation profile"));
        }
        let mut command = self.command();
        for (name, value) in [("If-None-Match", prepared.headers().if_none_match()),
            ("If-Modified-Since", prepared.headers().if_modified_since())] {
            if let Some(value) = value {
                if !text_field(value, 8192) { return Err(TransportError::Invalid("unsafe retained conditional request header")); }
                command.arg("--header").arg(format!("{name}: {value}"));
            }
        }
        #[cfg(test)]
        if let Some(address) = self.loopback {
            // Test builds only: a real loopback HTTP server exercises the exact
            // native process, framing and storage path without a TLS fixture.
            command.args(["--proto", "=http"]);
            command.arg("--").arg(format!("http://{address}{}", &endpoint[origin.len()..]));
            return Ok(command);
        }
        command.arg("--").arg(endpoint);
        Ok(command)
    }
}

/// The service passes its single observed clock to the owner, which resolves
/// policies at that time while holding the same lock used for policy updates.
/// The callback runs under that lock. It must not treat a network response or
/// this interface as evidence that a source grant exists.
pub trait HarvestPolicyResolver {
    fn with_current<T>(&mut self, phase: PolicyPhase, time: TimeEvidence,
        operation: impl FnOnce(&SourceCatalog, &SourcePolicy, &ViewContext<'_>) -> Result<T, TransportError>,
    ) -> Result<T, TransportError>;
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PolicyPhase { Dispatch, Completion }

pub struct HarvestAttempt<'a> {
    pub plan: &'a HarvestPlan,
    pub request: &'a SourceRequest,
    pub slot: u64,
    pub attempt: u32,
    pub pipeline_day: Option<PipelineDay>,
    pub governor: GovernorConfig,
    pub governor_started_at: Instant,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ExecutionStop { Returned, Deadline, BodyLimit, HeaderLimit, PipeFailure, ObservationFailure, SpawnFailure }

/// Metadata only; neither these digests nor a successful process exit are a
/// publisher timestamp, an issuer act, admitted parser output or data coverage.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ExecutionReceipt {
    pub committed: ContextRef,
    pub evidence_digest: Digest,
    pub invocation: Digest,
    pub request_id: Digest,
    pub reserved: ContextRef,
    pub profile: Digest,
    pub end: InvocationEnd,
    pub stop: ExecutionStop,
    pub observed_body_bytes: u64,
    pub observed_header_bytes: u64,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum HarvestAttemptResult {
    Recorded { capture: CaptureReceipt, execution: Option<ExecutionReceipt>, already_recorded: bool },
    Pending { capture: PendingCapture, execution: Option<ExecutionReceipt> },
    Reconciled { capture: ReconciledCapture, execution: Option<ExecutionReceipt>, already_reconciled: bool },
}

#[derive(Debug)]
pub enum TransportError {
    CustomerIndex(fpline_harvest::ebb_ioc::Error),
    Authorization(AuthError), Capture(CaptureError), Claim(ClaimError), Harvest(HarvestError),
    Invalid(&'static str), Integrity(&'static str), Conflict(&'static str),
    ClientPin, UnsupportedClient, SpawnFailed, TerminationUncertain, Clock(String), Runtime(String),
}
impl fmt::Display for TransportError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::CustomerIndex(e) => fmt::Display::fmt(e, f),
            Self::Authorization(e) => e.fmt(f), Self::Capture(e) => e.fmt(f), Self::Claim(e) => e.fmt(f), Self::Harvest(e) => e.fmt(f),
            Self::Invalid(s) | Self::Integrity(s) | Self::Conflict(s) => f.write_str(s),
            Self::ClientPin => f.write_str("native HTTPS executable differs from its exact approved pin"),
            Self::UnsupportedClient => f.write_str("native HTTPS client does not support its approved invocation profile"),
            Self::SpawnFailed => f.write_str("native HTTPS client could not be spawned"),
            Self::TerminationUncertain => f.write_str("client exit or pipe closure is unconfirmed; reservation stays spent and pending"),
            Self::Clock(s) => write!(f, "harvest record clock: {s}"), Self::Runtime(s) => write!(f, "harvest runtime: {s}"),
        }
    }
}
impl std::error::Error for TransportError {}
macro_rules! convert {
    ($source:ty, $variant:ident) => { impl From<$source> for TransportError { fn from(value: $source) -> Self { Self::$variant(value) } } };
}
convert!(AuthError, Authorization);
convert!(CaptureError, Capture);
convert!(ClaimError, Claim);
convert!(HarvestError, Harvest);

struct Active {
    world: WorldId,
    principal: ScopeId,
    request: DurableRequest,
    plan: Digest,
    request_digest: Digest,
    governor: Digest,
    pipeline_day: Option<PipelineDay>,
    started_at: Instant,
    deadline: Instant,
    process: Option<process::Running>,
    completed: Option<process::Completed>,
    spawn_failed: bool,
    execution: Option<receipt::StoredExecution>,
}

enum Preflight { Fresh, Finished(Projected<HarvestAttemptResult>) }

impl ServiceNode {
    /// Run at most one actually admitted native request. This is a synchronous,
    /// finite source-owner workflow, not a background scheduler or a wire verb.
    /// The policy resolver is trusted deployment code; neither a caller-supplied
    /// registry nor successful HTTP authenticates a permission or publication.
    ///
    /// Existing attempts never launch a process, including a version probe.
    /// A live owner keeps an uncertain child. After owner loss only retained
    /// terminal evidence can reconcile the old spent reservation, and unknown
    /// header suffixes/cooldowns prevent automatic reconciliation.
    pub fn run_harvest_attempt<O: HarvestPolicyResolver>(
        &mut self, credential: &SessionCredential, peer_uid: u32,
        client: &mut PinnedHttpsClient, attempt: &HarvestAttempt<'_>, policy_owner: &mut O,
    ) -> Result<Projected<HarvestAttemptResult>,TransportError> {
        let session = self.sessions.authenticate(credential,peer_uid,"fplined")?.clone();
        self.sessions.require_role(&session,ServiceRoleCap::Harvester)?;
        if self.role != ProcessRole::Harvester || matches!(session.world,WorldId::Sim { .. })
            || session.surface != CallerSurface::Service {
            return Err(TransportError::Invalid("HTTPS execution requires an authenticated Shadow or Live harvester service owner"));
        }
        let principal = ScopeId::parse(&session.principal_id)?;
        let request_id = attempt.plan.request_id(attempt.slot,attempt.attempt)?;
        if let Some(active) = &client.active {
            if active.world != session.world || active.principal != principal || active.request.request_id() != request_id
                || active.request_digest != attempt.request.fingerprint() || active.plan != attempt.plan.fingerprint()
                || active.governor != attempt.governor.fingerprint() || active.pipeline_day != attempt.pipeline_day {
                return Err(TransportError::Conflict("this client still owns a different finite invocation"));
            }
            return self.drive_owned_harvest(&session,client,attempt,policy_owner);
        }

        let time = self.observe_record_time().map_err(TransportError::Clock)?;
        let first = policy_owner.with_current(PolicyPhase::Dispatch,time,|catalog,policy,context| {
            transport_context(&session,context,time)?;
            if !admitted_keyless(attempt,client,catalog,policy,context)? { return Ok(Preflight::Finished(Projected::NotFound)); }
            if !matches!(guard_capture_history(&self.ledger,&session.world,&principal,context)?,Projected::Visible(())) {
                return Ok(Preflight::Finished(Projected::NotFound));
            }
            let existing = self.with_governed_capture(principal.clone(),attempt.governor.clone(),attempt.governor_started_at,
                |store| Ok(store.has_reserved_request(request_id)))?;
            if !existing { return Ok(Preflight::Fresh); }
            let outcome = self.with_governed_capture(principal.clone(),attempt.governor.clone(),attempt.governor_started_at,
                |store| store.prepare(attempt.plan,attempt.request,attempt.slot,attempt.attempt,attempt.pipeline_day.clone(),catalog,policy,context,time))?;
            self.replay_harvest(&session,attempt,outcome,catalog,policy,context,time).map(Preflight::Finished)
        })?;
        if let Preflight::Finished(result) = first { return Ok(result); }

        // No reservation or source network request exists for this fresh intent.
        // Probe the complete supported option profile without a URL, then take
        // a new clock/policy snapshot immediately before durable dispatch.
        client.verify_executable()?;
        let time = self.observe_record_time().map_err(TransportError::Clock)?;
        let dispatched = policy_owner.with_current(PolicyPhase::Dispatch,time,|catalog,policy,context| {
            transport_context(&session,context,time)?;
            if !admitted_keyless(attempt,client,catalog,policy,context)? { return Ok(Some(Projected::NotFound)); }
            if !matches!(guard_capture_history(&self.ledger,&session.world,&principal,context)?,Projected::Visible(())) {
                return Ok(Some(Projected::NotFound));
            }
            let deadline = time.observed_at().checked_add_seconds(client.profile.total_timeout_seconds as i64)
                .map_err(|_| TransportError::Invalid("finite native invocation deadline overflow"))?;
            let outcome = self.with_governed_capture(principal.clone(),attempt.governor.clone(),attempt.governor_started_at,
                |store| store.prepare(attempt.plan,attempt.request,attempt.slot,attempt.attempt,attempt.pipeline_day.clone(),catalog,policy,context,time))?;
            let request = match outcome {
                Projected::Visible(PrepareOutcome::Dispatch(request))=>request,
                other=>return self.replay_harvest(&session,attempt,other,catalog,policy,context,time).map(Some),
            };
            let command = client.request_command(&request)?;
            client.active = Some(Active { world:session.world.clone(),principal:principal.clone(),request,
                plan:attempt.plan.fingerprint(),request_digest:attempt.request.fingerprint(),governor:attempt.governor.fingerprint(),
                pipeline_day:attempt.pipeline_day.clone(),started_at:time.observed_at(),deadline,
                process:None,completed:None,spawn_failed:false,execution:None });
            // This is the only source-network spawn site. The resolver still
            // holds its policy-update lock and the reservation is already durable.
            let running = with_root_cx(|cx| process::Running::spawn(&harvest_cx(cx),command,
                Duration::from_secs(client.profile.total_timeout_seconds),client.profile.max_body_bytes,client.profile.max_header_bytes));
            let active = client.active.as_mut().expect("owned fresh attempt");
            match running {
                Ok(Ok(child))=>active.process=Some(child),
                // Both failures prove that no Child was handed out. There is no
                // optimistic timer-based termination or spent-token refund.
                Ok(Err(_)) | Err(_)=>active.spawn_failed=true,
            }
            Ok(None)
        })?;
        if let Some(result) = dispatched { return Ok(result); }
        self.drive_owned_harvest(&session,client,attempt,policy_owner)
    }

    fn drive_owned_harvest<O: HarvestPolicyResolver>(&mut self, session: &VerifiedSession,
        client: &mut PinnedHttpsClient, attempt: &HarvestAttempt<'_>, owner: &mut O,
    ) -> Result<Projected<HarvestAttemptResult>,TransportError> {
        let active = client.active.as_mut().ok_or(TransportError::Integrity("native invocation owner is absent"))?;
        if let Some(child) = &mut active.process {
            if !child.poll(Duration::from_secs(client.profile.total_timeout_seconds)+process::REAP_GRACE) {
                return Err(TransportError::TerminationUncertain);
            }
            match active.process.take().expect("owned child").complete() {
                Ok(done)=>active.completed=Some(done),
                Err(child)=>{ active.process=Some(child); return Err(TransportError::TerminationUncertain); },
            }
        }
        // A clock outage after a confirmed exit keeps the owned bounded result.
        // A subsequent call records the same invocation, never another request.
        let time = self.observe_record_time().map_err(TransportError::Clock)?;
        if time.observed_at() < active.started_at { return Err(TransportError::Invalid("native completion clock precedes its reserved start")); }
        let headers = if active.spawn_failed { Headers::Absent } else {
            let completed = active.completed.as_ref().ok_or(TransportError::TerminationUncertain)?;
            match Headers::parse(&completed.headers) {
                Headers::Absent if !completed.body.bytes.is_empty() || completed.status.success()=>Headers::Uncertain,
                other=>other,
            }
        };
        #[cfg(test)] let protocol = if client.loopback.is_some() { "test_loopback_http" } else { "https" };
        #[cfg(not(test))] let protocol = "https";
        let mut finished = false;
        let result = owner.with_current(PolicyPhase::Completion,time,|catalog,policy,context| {
            transport_context(session,context,time)?;
            let active = client.active.as_mut().expect("owned terminal attempt");
            // The source guard includes the retained dispatch label and current
            // rights. A revoked owner can still account its real outcome, but
            // neither execution diagnostics nor receipt existence are disclosed.
            let visible = matches!(guard_capture_history(&self.ledger,&session.world,&active.principal,context),Ok(Projected::Visible(())))
                && matches!(active.request.prepared().project_admission_for_storage(catalog,policy,context),Ok(Projected::Visible(Ok(_))));
            let result = (|| {
                self.with_governed_capture(active.principal.clone(),attempt.governor.clone(),attempt.governor_started_at,
                    |store| store.record_policy_fence(catalog,policy,context,time))?;
                if active.execution.is_none() {
                    active.execution=Some(receipt::retain(self,active,&client.profile,protocol,&headers,time)?);
                }
                let execution = active.execution.as_ref().expect("retained execution");
                let ended_at = execution.ended_at();
                let completion = match &headers {
                    Headers::Absent=>self.with_governed_capture(active.principal.clone(),attempt.governor.clone(),attempt.governor_started_at,
                        |store| store.finish_failure(&active.request,ended_at,catalog,policy,context,time))?,
                    Headers::Complete { status,fields }=>{
                        let pairs=fields.iter().map(|(k,v)| (k.as_str(),v.as_str())).collect::<Vec<_>>();
                        let completed=active.completed.as_ref().ok_or(TransportError::TerminationUncertain)?;
                        let response=ReceivedResponse { endpoint:active.request.prepared().dispatch().endpoint(),status:*status,headers:&pairs,
                            body:&completed.body.bytes,transfer_complete:completed.status.success() && completed.stop == ExecutionStop::Returned
                                && !completed.body.overflow && !completed.body.failed,retrieved_at:ended_at };
                        self.with_governed_capture(active.principal.clone(),attempt.governor.clone(),attempt.governor_started_at,
                            |store| store.finish_response(&active.request,response,catalog,policy,context,time))?
                    },
                    Headers::Uncertain=>{
                        // Reconcile/publish the audit head while preserving the
                        // uncertain reservation. No fabricated HTTP status.
                        self.with_governed_capture(active.principal.clone(),attempt.governor.clone(),attempt.governor_started_at,|_| Ok(()))?;
                        finished=true;
                        return Ok(Projected::Visible(HarvestAttemptResult::Pending { capture:PendingCapture {
                            request_id:active.request.request_id(),plan:active.plan,reserved:active.request.reserved(),dispatched_at:active.started_at },
                            execution:Some(execution.receipt.clone()) }));
                    },
                };
                finished=true;
                Ok(match completion {
                    Projected::Visible(capture)=>Projected::Visible(HarvestAttemptResult::Recorded { capture,
                        execution:Some(execution.receipt.clone()),already_recorded:false }),
                    _=>Projected::NotFound,
                })
            })();
            if visible { result } else { Ok(Projected::NotFound) }
        });
        if finished { client.active=None; }
        result
    }

    #[allow(clippy::too_many_arguments)]
    fn replay_harvest(&mut self, session: &VerifiedSession, attempt: &HarvestAttempt<'_>, outcome: Projected<PrepareOutcome>,
        catalog: &SourceCatalog, policy: &SourcePolicy, context: &ViewContext<'_>, time: TimeEvidence,
    ) -> Result<Projected<HarvestAttemptResult>,TransportError> {
        let Projected::Visible(outcome)=outcome else { return Ok(Projected::NotFound); };
        if matches!(outcome,PrepareOutcome::Dispatch(_)) { return Err(TransportError::Integrity("existing native attempt unexpectedly redispatched")); }
        // prepare resolved both current source permission and the exact retained
        // admission before this metadata or its CAS root can be diagnosed.
        let principal=ScopeId::parse(&session.principal_id)?;
        let execution=receipt::find(self,&session.world,&principal,attempt.plan.request_id(attempt.slot,attempt.attempt)?,
            attempt.plan.fingerprint(),attempt.request.fingerprint())?;
        let pending=matches!(&outcome,PrepareOutcome::Pending(_)) || matches!(&outcome,
            PrepareOutcome::Recorded(c) if c.disposition == CaptureDisposition::Uncertain);
        if pending && let Some(execution)=&execution && execution.can_reconcile(time.observed_at()) {
            let termination=execution.termination();
            let reconciled=self.with_governed_capture(principal,attempt.governor.clone(),attempt.governor_started_at,
                |store| store.reconcile_terminated(attempt.request,&termination,catalog,policy,context,time))?;
            return Ok(match reconciled {
                Projected::Visible(capture)=>Projected::Visible(HarvestAttemptResult::Reconciled { capture,
                    execution:Some(execution.receipt.clone()),already_reconciled:false }), _=>Projected::NotFound,
            });
        }
        let execution=execution.map(|v| v.receipt);
        Ok(Projected::Visible(match outcome {
            PrepareOutcome::Recorded(capture)=>HarvestAttemptResult::Recorded { capture,execution,already_recorded:true },
            PrepareOutcome::Pending(capture)=>HarvestAttemptResult::Pending { capture,execution },
            PrepareOutcome::Reconciled(capture)=>HarvestAttemptResult::Reconciled { capture,execution,already_reconciled:true },
            PrepareOutcome::Dispatch(_)=>unreachable!("rejected above"),
        }))
    }
}

fn transport_context(session: &VerifiedSession, context: &ViewContext<'_>, time: TimeEvidence) -> Result<(),TransportError> {
    if context.viewer.world() != &session.world || context.viewer.recipient() != &Recipient::Principal(ScopeId::parse(&session.principal_id)?)
        || context.viewer.at() != time.observed_at() || context.usage.form != DisclosureForm::Artifact {
        return Err(TransportError::Invalid("transport policy view must match the authenticated service owner and its single clock observation"));
    }
    Ok(())
}
fn admitted_keyless(attempt: &HarvestAttempt<'_>, client: &PinnedHttpsClient, catalog: &SourceCatalog,
    policy: &SourcePolicy, context: &ViewContext<'_>,
) -> Result<bool,TransportError> {
    if attempt.request.primary().source_key() == fpline_harvest::ebb_ioc::SOURCE {
        use fpline_harvest::ebb_ioc::{Access, Error};
        let posting = attempt.plan.index().ok_or(TransportError::CustomerIndex(Error::Unavailable))?;
        posting.check(attempt.request, &Access { catalog, policy, context })
            .map_err(TransportError::CustomerIndex)?;
    }
    let admission=match catalog.admit(attempt.request,policy,context) {
        Ok(Projected::Visible(value))=>value?, _=>return Ok(false),
    };
    let view=match admission.project(catalog,policy,context) {
        Ok(Projected::Visible(value))=>value?, _=>return Ok(false),
    };
    let source=catalog.source(&view.data.source_key).ok_or(TransportError::Integrity("admitted source card is absent"))?;
    let terms=catalog.terms(&view.data.source_key).ok_or(TransportError::Integrity("admitted source terms are absent"))?;
    if source.access != SourceAccess::PublicKeyless || terms.key_requirement == KeyRequirement::Required || !view.data.owner_decisions.is_empty()
        || attempt.request.operation() != SourceOperation::Acquire || attempt.plan.client() != client.profile.user_agent
        || !endpoint_origin(&view.data.endpoint).is_some_and(|origin| client.profile.allowed_origins.contains(origin)) {
        return Err(TransportError::Invalid("finite HTTPS runner requires an admitted public keyless GET within its exact client/origin profile"));
    }
    Ok(true)
}

fn text_field(text: &str, max: usize) -> bool {
    !text.is_empty() && text.len() <= max && text.is_ascii() && !text.bytes().any(|b| b < b' ' || b == 127)
}
fn valid_origin(origin: &str) -> bool {
    let Some(host) = origin.strip_prefix("https://") else { return false; };
    if host.len() > 260 || host.contains(['/', '?', '#', '@', '%', '\\']) { return false; }
    let host = match host.split_once(':') {
        Some((host, port)) if !port.starts_with('0') && port != "443" && port.bytes().all(|b| b.is_ascii_digit())
            && port.parse::<u16>().is_ok_and(|v| v > 0) => host,
        Some(_) => return false, None => host,
    };
    !host.is_empty() && host.split('.').all(|part| !part.is_empty() && part.len() <= 63
        && !part.starts_with('-') && !part.ends_with('-')
        && part.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-'))
}
fn endpoint_origin(endpoint: &str) -> Option<&str> {
    if !endpoint.starts_with("https://") || !text_field(endpoint, 4096) { return None; }
    let boundary = endpoint[8..].find('/').map(|index| index + 8)?;
    let origin = &endpoint[..boundary];
    valid_origin(origin).then_some(origin)
}
