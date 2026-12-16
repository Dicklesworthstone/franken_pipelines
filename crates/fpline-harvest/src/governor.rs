//! Shared, deterministic request budgeting (BD-050).
//!
//! This state machine performs no I/O and grants no source permission. The
//! service must serialize its persisted transitions with source-policy fences.
//! A budget reservation is spent before dispatch and is never refunded.
//! Restoring a checkpoint restores pending requests, cooldowns and spent tokens;
//! it does not authorize retrying a request with an uncertain network outcome.
mod checkpoint;
mod retry_after;
pub use retry_after::retry_after_deadline;
pub(crate) use retry_after::http_date;

use crate::{AdmissionView, HarvestError, SourceAdmission, SourceCatalog, SourceOperation,
    SourcePolicy, SourceRequest, SourceRoute};
use fpline_claim::{ClaimError, Projected, ViewContext};
use fpline_core::{Digest, hash::Hasher};
use fpline_time::{Instant, TimeInterval};
use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

pub const MAX_HOSTS: usize = 256;
pub const MAX_PENDING: usize = 4_096;
pub const MAX_ATTEMPTS: usize = 65_536;
pub const PAUSE_SECONDS: i64 = 86_400;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[repr(u8)]
pub enum HostClass { Ebb, SecEdgar, EiaApi, FederalBulk, ELibrary }
impl HostClass {
    /// One request costs this many integer credits; one credit accrues per second.
    pub const fn interval_seconds(self) -> u64 {
        match self { Self::Ebb => fpline_registry::EBB_INTERVAL_SECONDS, Self::SecEdgar | Self::EiaApi => 1,
            Self::FederalBulk => 2, Self::ELibrary => 5 }
    }
    pub const fn burst(self) -> u64 {
        match self { Self::Ebb => fpline_registry::EBB_BURST, Self::SecEdgar | Self::EiaApi => 5,
            Self::FederalBulk | Self::ELibrary => 2 }
    }
    fn capacity(self) -> u64 { self.interval_seconds() * self.burst() }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct HostConfig {
    pub host: String,
    pub class: HostClass,
    /// Versioned caller-supplied parameters; no undocumented backoff default.
    pub initial_backoff_seconds: u32,
    pub maximum_backoff_seconds: u32,
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct GovernorConfig {
    hosts: BTreeMap<String, HostConfig>,
    seed: Digest,
    fingerprint: Digest,
}
impl GovernorConfig {
    pub fn new(hosts: Vec<HostConfig>, seed: Digest) -> Result<Self, GovernorError> {
        if hosts.is_empty() || hosts.len() > MAX_HOSTS { return Err(GovernorError::Limit); }
        let mut rows = BTreeMap::new();
        for config in hosts {
            let endpoint = format!("https://{}/", config.host);
            if host_for(&endpoint)? != config.host || config.host.contains(':')
                || config.initial_backoff_seconds == 0
                || config.maximum_backoff_seconds < config.initial_backoff_seconds
                || config.maximum_backoff_seconds > 604_800
                || rows.insert(config.host.clone(), config).is_some()
            { return Err(GovernorError::InvalidConfiguration); }
        }
        // Stable semantic schema + policy-parameter fingerprint (never `include_bytes!` of source,
        // so comments and formatting edits do not invalidate persisted checkpoints or admitted plans).
        let mut hash = Hasher::new();
        hash.update(b"fpline.harvest.governor.config.v2\0");
        hash.update(b"governor=1;checkpoint=1;retry_after=1\0");
        hash.update(&PAUSE_SECONDS.to_le_bytes());
        hash.update(&(MAX_HOSTS as u64).to_le_bytes());
        hash.update(&(MAX_PENDING as u64).to_le_bytes());
        hash.update(&(MAX_ATTEMPTS as u64).to_le_bytes());
        hash.update(seed.as_bytes());
        for row in rows.values() {
            hash.update(&(row.host.len() as u32).to_le_bytes()).update(row.host.as_bytes());
            hash.update(&[row.class as u8]);
            hash.update(&row.class.interval_seconds().to_le_bytes());
            hash.update(&row.class.burst().to_le_bytes());
            hash.update(&row.initial_backoff_seconds.to_le_bytes());
            hash.update(&row.maximum_backoff_seconds.to_le_bytes());
        }
        Ok(Self { hosts: rows, seed, fingerprint: hash.finalize() })
    }
    pub fn fingerprint(&self) -> Digest { self.fingerprint }
}

/// An already admitted pipeline/calendar binding. The governor checks window
/// consistency and counting, not the authority or timezone of that binding.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PipelineDay {
    pub pipeline: String,
    pub calendar: Digest,
    pub interval: TimeInterval,
}
impl PipelineDay {
    fn validate(&self, now: Instant) -> Result<(), GovernorError> {
        bounded(&self.pipeline)?;
        if !nonzero(self.calendar) || !self.interval.contains(now)
            || ![82_800, 86_400, 90_000].contains(&self.interval.seconds())
        { return Err(GovernorError::InvalidDay); }
        Ok(())
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct BudgetRequest {
    pub request_id: Digest,
    /// Exact request/admission identity retained by the authority owner.
    pub binding: Digest,
    pub endpoint: String,
    /// One feed identifier shared by all its workers, redirects and retries.
    pub feed: String,
    pub pipeline_day: Option<PipelineDay>,
}

/// This is only a spent-budget record, never a network capability.
#[derive(Clone, Eq, PartialEq)]
pub struct BudgetReservation {
    request: BudgetRequest,
    host: String,
    started_at: Instant,
}
impl fmt::Debug for BudgetReservation {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("BudgetReservation").field("request_id", &self.request.request_id)
            .field("started_at", &self.started_at).finish_non_exhaustive()
    }
}
impl BudgetReservation {
    pub fn request_id(&self) -> Digest { self.request.request_id }
    pub fn binding(&self) -> Digest { self.request.binding }
    pub fn started_at(&self) -> Instant { self.started_at }
    pub fn endpoint(&self) -> &str { &self.request.endpoint }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct HostState {
    /// Numerator in units of one second of refill; denominator is the host interval.
    pub credits: u64,
    pub at: Instant,
    pub consecutive_failures: u32,
    pub cooldown_until: Option<Instant>,
    pub paused_until: Option<Instant>,
}
#[derive(Clone, Debug, Eq, PartialEq)]
struct DayState { day: PipelineDay, used: u16 }

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum TransportOutcome { Http(u16), Failure }
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Completion {
    pub request_id: Digest,
    pub outcome: TransportOutcome,
    pub completed_at: Instant,
    pub consecutive_failures: u32,
    pub cooldown_until: Option<Instant>,
    pub paused_until: Option<Instant>,
    pub pause_alert: bool,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum GovernorError {
    InvalidConfiguration, InvalidEndpoint, InvalidRequest, InvalidDay,
    InvalidRetryAfter, ClockReversed, Overflow, Limit, UnknownHost,
    AlreadyReserved, UnknownReservation, FeedBusy,
    HostBudgetExceeded { retry_at: Instant },
    PipelineBudgetExceeded { retry_at: Instant },
    CheckpointInvalid, ConfigurationChanged,
}
impl GovernorError {
    pub const fn refusal_code(&self) -> Option<u16> {
        match self {
            Self::HostBudgetExceeded { .. } | Self::PipelineBudgetExceeded { .. } | Self::FeedBusy => Some(345),
            _ => None,
        }
    }
}
impl fmt::Display for GovernorError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let message = match self {
            Self::InvalidConfiguration => "invalid governor configuration",
            Self::InvalidEndpoint => "invalid governor endpoint",
            Self::InvalidRequest => "invalid budget request",
            Self::InvalidDay => "invalid or inconsistent pipeline gas-day binding",
            Self::InvalidRetryAfter => "invalid Retry-After header",
            Self::ClockReversed => "governor clock moved backwards",
            Self::Overflow => "governor time arithmetic overflow",
            Self::Limit => "governor state limit reached",
            Self::UnknownHost => "host has no configured shared budget",
            Self::AlreadyReserved => "request id already spent its budget",
            Self::UnknownReservation => "request reservation does not match retained state",
            Self::FeedBusy => "FPLINE-REF-345 HostBudgetExceeded: feed already has an active requester",
            Self::HostBudgetExceeded { .. } => "FPLINE-REF-345 HostBudgetExceeded",
            Self::PipelineBudgetExceeded { .. } => "FPLINE-REF-345 HostBudgetExceeded: pipeline daily limit",
            Self::CheckpointInvalid => "invalid governor checkpoint",
            Self::ConfigurationChanged => "governor checkpoint configuration differs",
        };
        f.write_str(message)
    }
}
impl std::error::Error for GovernorError {}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Governor {
    config: GovernorConfig,
    at: Instant,
    hosts: BTreeMap<String, HostState>,
    pending: BTreeMap<Digest, BudgetReservation>,
    completed: BTreeSet<Digest>,
    days: BTreeMap<String, DayState>,
}
impl Governor {
    pub fn new(config: GovernorConfig, now: Instant) -> Self {
        let hosts = config.hosts.iter().map(|(host, row)| (host.clone(), HostState {
            credits: row.class.capacity(), at: now, consecutive_failures: 0,
            cooldown_until: None, paused_until: None,
        })).collect();
        Self { config, at: now, hosts, pending: BTreeMap::new(),
            completed: BTreeSet::new(), days: BTreeMap::new() }
    }
    pub fn config(&self) -> &GovernorConfig { &self.config }
    pub fn host_state(&self, host: &str) -> Option<&HostState> { self.hosts.get(host) }
    pub fn pending(&self, request_id: Digest) -> Option<&BudgetReservation> { self.pending.get(&request_id) }
    pub fn completed(&self, request_id: Digest) -> bool { self.completed.contains(&request_id) }

    pub(crate) fn archive_spent(&self, day: &PipelineDay) -> u16 {
        self.days.get(&day.pipeline).filter(|row| row.day == *day).map_or(0, |row| row.used)
    }

    /// Consume budget exactly once. The service persists this transition before
    /// sending bytes and retains an uncertain reservation across a restart.
    pub fn reserve(&mut self, request: BudgetRequest, now: Instant) -> Result<BudgetReservation, GovernorError> {
        if now < self.at { return Err(GovernorError::ClockReversed); }
        bounded(&request.feed)?;
        if !nonzero(request.request_id) || !nonzero(request.binding) { return Err(GovernorError::InvalidRequest); }
        if self.pending.contains_key(&request.request_id) || self.completed.contains(&request.request_id) {
            return Err(GovernorError::AlreadyReserved);
        }
        if self.pending.len() >= MAX_PENDING || self.pending.len() + self.completed.len() >= MAX_ATTEMPTS {
            return Err(GovernorError::Limit);
        }
        if self.pending.values().any(|row| row.request.feed == request.feed) { return Err(GovernorError::FeedBusy); }
        let host = host_for(&request.endpoint)?;
        let config = self.config.hosts.get(&host).ok_or(GovernorError::UnknownHost)?;
        let mut state = self.hosts.get(&host).ok_or(GovernorError::UnknownHost)?.clone();
        refill(&mut state, config.class, now)?;
        let mut retry_at = now;
        for deadline in [state.cooldown_until, state.paused_until].into_iter().flatten() {
            retry_at = retry_at.max(deadline);
        }
        let cost = config.class.interval_seconds();
        if state.credits < cost {
            retry_at = retry_at.max(add(now, cost - state.credits)?);
        }
        if retry_at > now { return Err(GovernorError::HostBudgetExceeded { retry_at }); }
        let next_day = match (&request.pipeline_day, config.class) {
            (Some(day), HostClass::Ebb) => {
                day.validate(now)?;
                let used = match self.days.get(&day.pipeline) {
                    Some(previous) if previous.day == *day => previous.used,
                    Some(previous) if previous.day.calendar == day.calendar
                        && previous.day.interval.end() <= day.interval.start() => 0,
                    Some(_) => return Err(GovernorError::InvalidDay),
                    None => {
                        if self.days.len() >= MAX_PENDING { return Err(GovernorError::Limit); }
                        0
                    }
                };
                if used >= fpline_registry::EBB_PIPELINE_GAS_DAY_CAP {
                    return Err(GovernorError::PipelineBudgetExceeded { retry_at: day.interval.end() });
                }
                Some(DayState { day: day.clone(), used: used + 1 })
            }
            (None, HostClass::Ebb) | (Some(_), _) => return Err(GovernorError::InvalidDay),
            (None, _) => None,
        };
        let reservation = BudgetReservation { request, host: host.clone(), started_at: now };
        state.credits -= cost;
        // All checks precede the transition; refusals never partially mutate state.
        self.hosts.insert(host, state);
        if let Some(day) = next_day { self.days.insert(day.day.pipeline.clone(), day); }
        self.pending.insert(reservation.request_id(), reservation.clone());
        self.at = now;
        Ok(reservation)
    }

    /// Record an observed response once. A timeout/uncertain dispatch is not an
    /// excuse to refund a token or discard the original request id.
    pub fn complete(&mut self, reservation: &BudgetReservation, outcome: TransportOutcome,
        retry_after: Option<&str>, now: Instant) -> Result<Completion, GovernorError>
    {
        self.settle(reservation, outcome, retry_after, now, false)
    }

    /// A missing robots file is a completed policy lookup. Preserve its HTTP
    /// status, spent credit and Retry-After without blocking the data request.
    pub fn complete_robots_probe(&mut self, reservation: &BudgetReservation, outcome: TransportOutcome,
        retry_after: Option<&str>, now: Instant) -> Result<Completion, GovernorError>
    {
        let url = crate::url::Url::parse(reservation.endpoint()).map_err(|_| GovernorError::InvalidEndpoint)?;
        if url.path_query != "/robots.txt" { return Err(GovernorError::InvalidEndpoint); }
        self.settle(reservation, outcome, retry_after, now, true)
    }

    fn settle(&mut self, reservation: &BudgetReservation, outcome: TransportOutcome,
        retry_after: Option<&str>, now: Instant, robots_probe: bool) -> Result<Completion, GovernorError>
    {
        if now < self.at || now < reservation.started_at { return Err(GovernorError::ClockReversed); }
        if self.pending.get(&reservation.request_id()) != Some(reservation) {
            return Err(GovernorError::UnknownReservation);
        }
        if let TransportOutcome::Http(code) = outcome
            && !(200..=599).contains(&code) { return Err(GovernorError::InvalidRequest); }
        let requested_wait = retry_after.map(|text| retry_after_deadline(text, now)).transpose()?;
        let config = self.config.hosts.get(&reservation.host).ok_or(GovernorError::UnknownHost)?;
        let mut state = self.hosts.get(&reservation.host).ok_or(GovernorError::UnknownHost)?.clone();
        refill(&mut state, config.class, now)?;
        let failed = match outcome {
            TransportOutcome::Http(404 | 410) if robots_probe => false,
            TransportOutcome::Failure | TransportOutcome::Http(400..=599) => true,
            _ => false,
        };
        let mut pause_alert = false;
        if failed {
            state.consecutive_failures = state.consecutive_failures.checked_add(1).ok_or(GovernorError::Overflow)?;
            let wait = backoff(config, self.config.seed, reservation.request_id(), state.consecutive_failures);
            state.cooldown_until = Some(state.cooldown_until.unwrap_or(now).max(add(now, wait)?));
            if state.consecutive_failures >= 6 {
                state.paused_until = Some(state.paused_until.unwrap_or(now).max(add(now, PAUSE_SECONDS as u64)?));
                pause_alert = true;
            }
        } else {
            state.consecutive_failures = 0;
        }
        // A second in-flight success never erases another request's Retry-After.
        if let Some(wait) = requested_wait {
            state.cooldown_until = Some(state.cooldown_until.unwrap_or(now).max(wait));
        }
        let completion = Completion { request_id: reservation.request_id(), outcome, completed_at: now,
            consecutive_failures: state.consecutive_failures, cooldown_until: state.cooldown_until,
            paused_until: state.paused_until, pause_alert };
        self.hosts.insert(reservation.host.clone(), state);
        self.pending.remove(&reservation.request_id());
        self.completed.insert(reservation.request_id());
        self.at = now;
        Ok(completion)
    }

    /// Fresh source admission is evaluated before any shared budget is spent.
    /// Caller must hold the service's admission-epoch/state-store lock through
    /// this transition and actual dispatch. This pure call cannot hold that lock.
    pub fn dispatch(&mut self, catalog: &SourceCatalog, policy: &SourcePolicy,
        request: &SourceRequest, request_id: Digest, pipeline_day: Option<PipelineDay>,
        context: &ViewContext<'_>) -> Result<Projected<Result<GovernedDispatch, HarvestError>>, ClaimError>
    {
        self.dispatch_scoped(catalog, policy, request, request_id, pipeline_day, context, None)
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn dispatch_scoped(&mut self, catalog: &SourceCatalog, policy: &SourcePolicy,
        request: &SourceRequest, request_id: Digest, pipeline_day: Option<PipelineDay>,
        context: &ViewContext<'_>, queued: Option<&crate::archive::Selection<'_>>)
        -> Result<Projected<Result<GovernedDispatch, HarvestError>>, ClaimError>
    {
        self.dispatch_visible(
            catalog.admit(request, policy, context)?,
            |admitted| admitted.project(catalog, policy, context),
            |governor, admitted, view| {
                if view.data.operation != SourceOperation::Acquire {
                    return Err(HarvestError::invalid("governor", "dispatch requires acquisition"));
                }
                let host = host_for(&view.data.endpoint).map_err(HarvestError::Governor)?;
                let class = governor.config.hosts.get(&host).ok_or(GovernorError::UnknownHost)
                    .map_err(HarvestError::Governor)?.class;
                let state = policy.states.get(&view.data.source_key)
                    .ok_or(crate::SourceRefusal::TermsUnresolved)?;
                match (&state.route, class, &pipeline_day) {
                    (SourceRoute::EbbArchive { operator, .. } | SourceRoute::CustomerIndex { operator, .. },
                        HostClass::Ebb, Some(day)) if day.pipeline == operator.as_str() => {}
                    (SourceRoute::EbbArchive { .. } | SourceRoute::CustomerIndex { .. }, _, _)
                        | (_, HostClass::Ebb, _) => return Err(HarvestError::Governor(GovernorError::InvalidDay)),
                    (_, _, None) => {}
                    _ => return Err(HarvestError::Governor(GovernorError::InvalidDay)),
                }
                if let (SourceRoute::EbbArchive { .. }, Some(day)) = (&state.route, &pipeline_day) {
                    // BD-068. Reuse the durable counter. A retry or redirect cannot
                    // bypass the forward reserve through ordinary dispatch.
                    let forward = queued.is_some_and(|item| item.forward_for(request_id));
                    if !forward && governor.archive_spent(day) >= crate::archive::BACKFILL_LIMIT {
                        return Err(HarvestError::Governor(GovernorError::PipelineBudgetExceeded {
                            retry_at: day.interval.end(),
                        }));
                    }
                } else if queued.is_some() {
                    return Err(HarvestError::invalid("archive", "queue requires an approved EBB archive route"));
                }
                let reservation = governor.reserve(BudgetRequest { request_id, binding: view.fingerprint,
                    endpoint: view.data.endpoint, feed: view.data.source_key, pipeline_day },
                    context.viewer.at()).map_err(HarvestError::Governor)?;
                Ok(GovernedDispatch { reservation, admission: admitted })
            },
        )
    }

    fn dispatch_visible<A>(
        &mut self,
        admission: Projected<Result<A, HarvestError>>,
        project: impl FnOnce(&A) -> Result<Projected<Result<AdmissionView, HarvestError>>, ClaimError>,
        dispatch: impl FnOnce(&mut Self, A, AdmissionView) -> Result<GovernedDispatch, HarvestError>,
    ) -> Result<Projected<Result<GovernedDispatch, HarvestError>>, ClaimError> {
        // A redacted result supplies no dispatch authority (owner ruling, 5fca8d1): refuse it
        // as NotFound before any projection, dispatch or budget reservation.
        let admitted = match admission {
            Projected::NotFound | Projected::Redacted { .. } => return Ok(Projected::NotFound),
            Projected::Visible(Err(error)) => return Ok(Projected::Visible(Err(error))),
            Projected::Visible(Ok(value)) => value,
        };
        let view = match project(&admitted)? {
            Projected::NotFound | Projected::Redacted { .. } => return Ok(Projected::NotFound),
            Projected::Visible(Err(error)) => return Ok(Projected::Visible(Err(error))),
            Projected::Visible(Ok(value)) => value,
        };
        Ok(Projected::Visible(dispatch(self, admitted, view)))
    }
}

/// The retained admission is opaque. A feed admission cannot be repurposed for
/// an instance link, redirect or retry: each new request calls dispatch again.
#[derive(Clone)]
pub struct GovernedDispatch { reservation: BudgetReservation, admission: SourceAdmission }
impl fmt::Debug for GovernedDispatch {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("GovernedDispatch").field("reservation", &self.reservation).finish_non_exhaustive()
    }
}
impl GovernedDispatch {
    pub fn reservation(&self) -> &BudgetReservation { &self.reservation }
    /// Invoke again immediately before CAS admission under the same service
    /// epoch lock. A changed policy/terms/rights/cease state refuses the body.
    pub fn revalidate(&self, catalog: &SourceCatalog, policy: &SourcePolicy,
        context: &ViewContext<'_>) -> Result<Projected<Result<AdmissionView, HarvestError>>, ClaimError>
    { self.admission.project(catalog, policy, context) }
}

fn bounded(value: &str) -> Result<(), GovernorError> {
    if value.is_empty() || value.len() > 256
        || !value.bytes().all(|c| c.is_ascii_alphanumeric() || matches!(c, b'.' | b'-' | b'_' | b':' | b'/'))
    { Err(GovernorError::InvalidRequest) } else { Ok(()) }
}
fn nonzero(value: Digest) -> bool { value.as_bytes().iter().any(|byte| *byte != 0) }
fn host_for(endpoint: &str) -> Result<String, GovernorError> {
    let url = crate::url::Url::parse(endpoint).map_err(|_| GovernorError::InvalidEndpoint)?;
    let (_, authority) = url.origin.split_once("://").ok_or(GovernorError::InvalidEndpoint)?;
    // Ports and schemes do not create additional budgets for one DNS host.
    Ok(authority.split(':').next().ok_or(GovernorError::InvalidEndpoint)?.to_owned())
}
fn add(now: Instant, seconds: u64) -> Result<Instant, GovernorError> {
    let seconds = i64::try_from(seconds).map_err(|_| GovernorError::Overflow)?;
    now.checked_add_seconds(seconds).map_err(|_| GovernorError::Overflow)
}
fn refill(state: &mut HostState, class: HostClass, now: Instant) -> Result<(), GovernorError> {
    let elapsed = i128::from(now.unix_seconds()) - i128::from(state.at.unix_seconds());
    if elapsed < 0 { return Err(GovernorError::ClockReversed); }
    state.credits = (u128::from(state.credits) + elapsed as u128).min(u128::from(class.capacity())) as u64;
    state.at = now;
    Ok(())
}
fn backoff(config: &HostConfig, seed: Digest, request_id: Digest, failures: u32) -> u64 {
    let base = u64::from(config.initial_backoff_seconds)
        .saturating_mul(1_u64.checked_shl(failures).unwrap_or(u64::MAX))
        .min(u64::from(config.maximum_backoff_seconds));
    let mut hash = Hasher::new();
    hash.update(b"fpline.harvest.jitter.v1\0").update(seed.as_bytes())
        .update(request_id.as_bytes()).update(&failures.to_le_bytes())
        .update(config.host.as_bytes());
    let bytes = hash.finalize().into_bytes();
    let draw = u128::from(u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]));
    let scale = u128::from(u32::MAX);
    // Exact discrete U[0.5,1.5], rounded upward to the injected clock's seconds.
    let numerator = u128::from(base) * (scale + 2 * draw);
    numerator.div_ceil(2 * scale) as u64
}

#[cfg(test)]
mod tests {
    use super::{BudgetRequest, Governor, GovernorConfig, GovernorError, HostClass, HostConfig, TransportOutcome};
    use fpline_claim::Projected;
    use fpline_core::hash::hash;
    use fpline_time::Instant;

    #[test]
    fn only_a_missing_robots_probe_avoids_failure_backoff() {
        let now = Instant::from_unix_seconds(100);
        for status in [404, 410, 429, 503] {
            for (path, probe) in [("/data", false), ("/robots.txt", false), ("/robots.txt", true)] {
                let config = GovernorConfig::new(vec![HostConfig {
                    host: "example.invalid".into(), class: HostClass::FederalBulk,
                    initial_backoff_seconds: 2, maximum_backoff_seconds: 60,
                }], hash(b"probe seed")).unwrap();
                let mut governor = Governor::new(config, now);
                let reservation = governor.reserve(BudgetRequest {
                    request_id: hash(b"probe"), binding: hash(b"grant"),
                    endpoint: format!("https://example.invalid{path}"),
                    feed: "test".into(), pipeline_day: None,
                }, now).unwrap();
                let http = TransportOutcome::Http(status);
                if path == "/data" {
                    let before = governor.checkpoint().unwrap();
                    assert_eq!(governor.complete_robots_probe(&reservation, http, None, now),
                        Err(GovernorError::InvalidEndpoint));
                    assert_eq!(governor.checkpoint().unwrap(), before);
                }
                let done = if probe {
                    governor.complete_robots_probe(&reservation, http, None, now)
                } else {
                    governor.complete(&reservation, http, None, now)
                }.unwrap();
                let failed = !probe || !matches!(status, 404 | 410);
                assert_eq!(done.outcome, http);
                assert_eq!(done.consecutive_failures, u32::from(failed));
                assert_eq!(done.cooldown_until.is_some(), failed);
                assert!(governor.completed(reservation.request_id()));
                assert_eq!(governor.host_state("example.invalid").unwrap().credits, 2);
            }
        }
    }

    #[test]
    fn dispatch_refuses_redactions_as_not_found_without_spending_budget() {
        let config = GovernorConfig::new(
            vec![HostConfig {
                host: "example.invalid".into(),
                class: HostClass::FederalBulk,
                initial_backoff_seconds: 2,
                maximum_backoff_seconds: 16,
            }],
            hash(b"governor test seed"),
        ).unwrap();
        let mut governor = Governor::new(config, Instant::from_unix_seconds(0));
        let before = governor.checkpoint().unwrap();

        // Source admission currently uses ContentOnly, which suppresses hidden
        // records as NotFound. Exercise both redacted outcomes at the dispatch boundary: a
        // redaction supplies no dispatch authority, so each is refused as NotFound.
        let digest = hash(b"redacted admission");
        let lane = hash(b"admission lane");
        let result = governor.dispatch_visible::<()>(
            Projected::Redacted { digest, lane },
            |_| panic!("redacted admission must not be projected"),
            |_, _, _| panic!("redacted admission must not dispatch"),
        ).unwrap();
        assert!(matches!(result, Projected::NotFound));
        assert_eq!(governor.checkpoint().unwrap(), before);

        let digest = hash(b"redacted projection");
        let lane = hash(b"projection lane");
        let result = governor.dispatch_visible(
            Projected::Visible(Ok(())),
            |_| Ok(Projected::Redacted { digest, lane }),
            |_, _, _| panic!("redacted projection must not dispatch"),
        ).unwrap();
        assert!(matches!(result, Projected::NotFound));
        assert_eq!(governor.checkpoint().unwrap(), before);
    }
}
