//! Keep probes and retrievals on one write-ahead budget path.
use super::*;
use fpline_harvest::governor::Completion;

pub(super) struct Attempt<'a> {
    pub item: &'a HarvestWorkItem,
    pub clock: &'a dyn Fn() -> Result<i64, String>,
    pub version: Digest,
    pub attempted: bool,
}

impl Attempt<'_> {
    pub fn refuse(&self, code: u16, title: &str, detail: impl Into<String>) -> HarvestItemOutcome {
        HarvestItemOutcome::Refused {
            request_id: self.item.request_id.clone(),
            source_key: self.item.source_key.clone(),
            code,
            title: title.into(),
            detail: detail.into(),
            network_attempted: self.attempted,
        }
    }

    pub fn recheck(&mut self, cfg: &HarvesterConfig, now: i64) -> Result<(), HarvestItemOutcome> {
        match authority::resolve(
            &cfg.data_dir,
            self.item,
            authority::WORLD,
            now,
            cfg.allow_loopback,
        ) {
            Ok(grant) if self.version == grant.version => Ok(()),
            Ok(grant) => {
                self.version = grant.version;
                Err(self.refuse(
                    344,
                    "GrantConditionsExceeded",
                    "authority changed during dispatch",
                ))
            }
            Err(d) => {
                self.version = d.version;
                Err(self.refuse(d.code.number(), d.code.title(), d.reason))
            }
        }
    }

    pub fn record(
        &self,
        root: &Path,
        kind: &str,
        checkpoint: Digest,
        event: JsonValue,
    ) -> Result<(), String> {
        let dir = crate::daemon::ensure_harvester_dir(root, Some("attempts"), true)?
            .ok_or("missing attempts directory")?;
        let data = JsonValue::Object(BTreeMap::from([
            ("kind".into(), JsonValue::string(kind)),
            (
                "request_id".into(),
                JsonValue::string(&self.item.request_id),
            ),
            (
                "source_key".into(),
                JsonValue::string(&self.item.source_key),
            ),
            ("feed".into(), JsonValue::string(&self.item.feed)),
            (
                "endpoint_digest".into(),
                JsonValue::string(hash(self.item.endpoint.as_bytes()).to_hex()),
            ),
            (
                "policy_version".into(),
                JsonValue::string(self.version.to_hex()),
            ),
            (
                "governor_checkpoint_digest".into(),
                JsonValue::string(checkpoint.to_hex()),
            ),
            ("event".into(), event),
        ]));
        let bytes = json::encode(&data).map_err(|e| format!("encode harvest attempt: {e}"))?;
        let digest = hash(&bytes);
        publish_durable_with_fs(
            &mut OsDurableFs::new(),
            &dir,
            &format!("{}.json", digest.to_hex()),
            &bytes,
            IntegrityCheck::Blake3(digest),
            DurabilityClass::Durable,
            true,
        )
        .map_err(|e| format!("publish harvest attempt: {e}"))?;
        Ok(())
    }
}

pub(super) struct Received {
    pub response: TransportResponse,
    pub completion: Completion,
}

impl HarvesterEngine {
    pub(super) fn send<T: HarvestTransport>(
        &mut self,
        attempt: &mut Attempt<'_>,
        transport: &T,
        mut request: BudgetRequest,
        probe: bool,
        headers: &[(&str, &str)],
    ) -> Result<Result<Received, HarvestItemOutcome>, String> {
        let start = (attempt.clock)()?;
        if let Err(r) = attempt.recheck(&self.config, start) {
            return Ok(Err(r));
        }
        let now = Instant::from_unix_seconds(start);
        let endpoint = request.endpoint.clone();
        // Both loopback spellings open the very same socket. They must share credits.
        if let Some(rest) = endpoint.strip_prefix("http://localhost") {
            request.endpoint = format!("http://127.0.0.1{rest}");
        }
        let previous = self.governor.clone();
        let reservation = match self.governor.reserve(request, now) {
            Ok(r) => r,
            Err(GovernorError::AlreadyReserved) => {
                return Ok(Err(attempt.refuse(
                    560,
                    "KeyConflict",
                    "request already debited",
                )));
            }
            Err(e) if e.refusal_code() == Some(345) => {
                return Ok(Err(attempt.refuse(
                    345,
                    "HostBudgetExceeded",
                    e.to_string(),
                )));
            }
            Err(e) => return Err(format!("governor reserve: {e}")),
        };
        if let Err(fault) = self.persist_governor_checkpoint_raw() {
            if matches!(
                fault,
                fpline_runtime::storage::PersistFault::DirFlushFailed { .. }
                    | fpline_runtime::storage::PersistFault::UnlinkFailed { .. }
            ) {
                self.governor
                    .complete(&reservation, TransportOutcome::Failure, None, now)
                    .map_err(|e| e.to_string())?;
                self.persist_governor_checkpoint()?;
            } else {
                self.governor = previous;
            }
            return Err(format!("persist governor checkpoint: {fault}"));
        }
        // Fsync may have paused us across a revocation. Only an unsent debit can be undone.
        let guard = (attempt.clock)().and_then(|at| {
            self.locked_directory()?;
            if at < start {
                return Err("clock reversed before dispatch".into());
            }
            let decision = attempt.recheck(&self.config, at);
            if decision.is_ok() && !probe && self.config.check_robots {
                let (scheme, host, port, path) = parse_endpoint_parts(&endpoint)?;
                let origin = crate::daemon::format_http_endpoint(&scheme, &host, port, "");
                if !self
                    .robots_cache
                    .get(&origin)
                    .is_some_and(|(version, fetched, rules)| {
                        *version == attempt.version
                            && (0..60).contains(&at.saturating_sub(*fetched))
                            && rules.allows(&path)
                    })
                {
                    return Ok(Err(attempt.refuse(
                        341,
                        "RobotsDisallowed",
                        "robots approval expired before dispatch",
                    )));
                }
            }
            Ok(decision)
        });
        if !matches!(guard, Ok(Ok(()))) {
            self.governor = previous;
            self.persist_governor_checkpoint()?;
        }
        if let Err(denial) = guard? {
            return Ok(Err(denial));
        }
        attempt.attempted = true;
        TRANSPORT_ATTEMPTS.fetch_add(1, Ordering::Relaxed);
        let result = if probe {
            transport.get(
                &endpoint,
                &self.config.user_agent,
                fpline_harvest::MAX_ROBOTS_BYTES,
            )
        } else {
            transport.get_with_headers(
                &endpoint,
                &self.config.user_agent,
                self.config.max_bytes,
                headers,
            )
        };
        let end = (attempt.clock)();
        let at = Instant::from_unix_seconds(end.as_ref().copied().unwrap_or(start).max(start));
        let retry = result.as_ref().ok().and_then(|response| {
            response
                .headers
                .iter()
                .filter(|(k, _)| k.eq_ignore_ascii_case("retry-after"))
                .filter_map(|(_, v)| {
                    fpline_harvest::governor::retry_after_deadline(v, at)
                        .ok()
                        .map(|d| (v.as_str(), d))
                })
                .max_by_key(|(_, d)| *d)
                .map(|(v, _)| v)
        });
        let outcome = match &result {
            Ok(r)
                if r.transfer_complete
                    && (200..=599).contains(&r.status)
                    && r.body.len()
                        <= if probe {
                            fpline_harvest::MAX_ROBOTS_BYTES
                        } else {
                            self.config.max_bytes
                        } =>
            {
                TransportOutcome::Http(r.status)
            }
            _ => TransportOutcome::Failure,
        };
        let completion = if probe {
            self.governor
                .complete_robots_probe(&reservation, outcome, retry, at)
        } else {
            self.governor.complete(&reservation, outcome, retry, at)
        }
        .map_err(|e| format!("governor complete: {e}"))?;
        let checkpoint = self.persist_governor_checkpoint()?;
        attempt.record(
            &self.config.data_dir,
            if probe { "robots" } else { "data" },
            checkpoint,
            JsonValue::Object(BTreeMap::from([
                (
                    "debit".into(),
                    JsonValue::string(reservation.request_id().to_hex()),
                ),
                (
                    "at_unix".into(),
                    JsonValue::Number(at.unix_seconds().to_string()),
                ),
                (
                    "status".into(),
                    result
                        .as_ref()
                        .map_or(JsonValue::Null, |r| JsonValue::unsigned(r.status.into())),
                ),
            ])),
        )?;
        if end? < start {
            return Err("clock reversed during harvest".into());
        }
        if let Err(r) = attempt.recheck(&self.config, (attempt.clock)()?) {
            return Ok(Err(r));
        }
        self.locked_directory()?;
        match result {
            Ok(r) if matches!(r.status, 401 | 403) => Ok(Err(attempt.refuse(
                342,
                "AccessControlPresent",
                format!("HTTP {} access control", r.status),
            ))),
            Ok(response) if outcome != TransportOutcome::Failure => Ok(Ok(Received {
                response,
                completion,
            })),
            _ if probe => Ok(Err(attempt.refuse(
                341,
                "RobotsDisallowed",
                "robots.txt unavailable or incomplete",
            ))),
            failure => Ok(Err(HarvestItemOutcome::TransportError {
                request_id: attempt.item.request_id.clone(),
                source_key: attempt.item.source_key.clone(),
                detail: failure
                    .err()
                    .unwrap_or_else(|| "incomplete or oversized response".into()),
                consecutive_failures: completion.consecutive_failures,
                paused: completion.paused_until.is_some(),
            })),
        }
    }
}
