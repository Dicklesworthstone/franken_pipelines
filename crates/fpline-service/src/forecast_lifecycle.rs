//! Private forecast reads and append-only exclusion corrections (BD-038).
//! Retained evidence can reproduce a calculation without authenticating a TSA.

use std::collections::{BTreeMap, BTreeSet};

use fpline_core::{Digest, WorldId};
use fpline_envelope::{Envelope, ExitCode, IdempotencyKey, JsonValue, json};
use fpline_forecast::{ForecastCorrection, ForecastResolution, ResolutionDisposition, correct_resolution};
use fpline_forecast::resolved_score::{ForecastResolutionRule, RetainedForecastHistory, VerifiedForecastScore};
use fpline_ledger::{ContextHead, ContextId, ContextRef, DeltaRecord, HeadWitness, LedgerError};
use fpline_runtime::storage::DurabilityClass;

use crate::daemon::{
    ServiceNode, ServiceReply, optional_opt_str_arg, request_fingerprint, scoped_idem_key,
};
use crate::forecast_verify::{ForecastReadScope, ForecastReadVerifier, VerificationError, verify_retained};
use crate::idempotency::{IdempotencyDecision, StoredIdempotencyRecord};
use crate::session::{ServiceRoleCap, VerifiedSession};

use super::{StoredForecast, decode_hex_bytes, forecast_record, hex_bytes};

#[path = "forecast_attest.rs"]
mod attest;

#[path = "forecast_t1.rs"]
mod t1;

#[path = "forecast_source_resolve.rs"]
mod source_resolve;

struct RecordedReceipt {
    value: JsonValue,
    seq: u64,
    root: Digest,
}

struct RecordedCorrection {
    value: JsonValue,
    correction: ForecastCorrection,
    seq: u64,
    root: Digest,
}

// Only the independent verifier can construct this type. Neither the submitted
// schedule nor the structurally replayed resolution is sufficient.
fn prospective(score: &VerifiedForecastScore) -> bool {
    matches!(score.effective_disposition(), ResolutionDisposition::Counted)
        && !score.registration().is_nowcast_at_issue
        && score.receipt_latest_unix_secs() < score.registration().target_start_unix_secs
}

#[derive(Default)]
struct PopulationCounts {
    counted: u64,
    pending: u64,
    excluded: u64,
    nowcast: u64,
    authenticated: u64,
    admissible: u64,
    first_exclusion: Option<&'static str>,
}

impl PopulationCounts {
    fn record(&mut self, state: &str, authenticated: bool, admissible: bool, reason: Option<&'static str>) {
        self.authenticated += u64::from(authenticated);
        self.admissible += u64::from(admissible);
        self.first_exclusion = self.first_exclusion.or(reason);
        match state {
            "counted" => self.counted += 1,
            "pending" => self.pending += 1,
            "nowcast" => self.nowcast += 1,
            _ => self.excluded += 1,
        }
    }

    fn fields(&self) -> BTreeMap<String, JsonValue> {
        BTreeMap::from([
            ("counted".into(), JsonValue::unsigned(self.counted)),
            ("pending".into(), JsonValue::unsigned(self.pending)),
            ("excluded".into(), JsonValue::unsigned(self.excluded)),
            ("nowcast".into(), JsonValue::unsigned(self.nowcast)),
            ("authenticated".into(), JsonValue::unsigned(self.authenticated)),
            ("admissible".into(), JsonValue::unsigned(self.admissible)),
            ("first_exclusion".into(), self.first_exclusion.map_or(JsonValue::Null, JsonValue::string)),
        ])
    }
}

struct ForecastHistory {
    commit_seq: u64,
    commit_root: Digest,
    commit_record: JsonValue,
    commit_earliest_unix_secs: i64,
    commit_latest_unix_secs: i64,
    receipt: Option<RecordedReceipt>,
    original: Option<ForecastResolution>,
    original_record: Option<JsonValue>,
    original_seq: Option<u64>,
    original_root: Option<Digest>,
    corrections: Vec<RecordedCorrection>,
    legacy_correction_digest: Option<Digest>,
    legacy_disposition: Option<String>,
    legacy_correction_count: u64,
}

impl ForecastHistory {
    fn proof_digest(&self) -> Option<Digest> {
        self.legacy_correction_digest
            .or_else(|| self.corrections.last().map(|record| record.correction.correction_digest))
            .or_else(|| self.original.as_ref().map(|original| original.resolution_digest))
    }

    fn disposition(&self) -> &str {
        self.legacy_disposition.as_deref()
            .or_else(|| self.corrections.last().map(|record| record.correction.new_disposition.as_str()))
            .or_else(|| self.original.as_ref().map(|original| original.disposition.as_str()))
            .unwrap_or("unresolved")
    }

    fn status_data(&self) -> BTreeMap<String, JsonValue> {
        let original_digest = self.original.as_ref().map(|original| original.resolution_digest);
        BTreeMap::from([
            ("resolved".into(), JsonValue::Bool(self.original.is_some())),
            ("disposition".into(), JsonValue::string(self.disposition())),
            ("effective_disposition".into(), JsonValue::string(self.disposition())),
            ("proof_digest".into(), self.proof_digest().map_or(JsonValue::Null, |digest| JsonValue::string(digest.to_hex()))),
            ("resolution_digest".into(), original_digest.map_or(JsonValue::Null, |digest| JsonValue::string(digest.to_hex()))),
            ("original_resolution_digest".into(), original_digest.map_or(JsonValue::Null, |digest| JsonValue::string(digest.to_hex()))),
            ("correction_count".into(), JsonValue::unsigned(self.corrections.len() as u64 + self.legacy_correction_count)),
            // Structural receipt replay supplies no external signature authentication.
            ("receipt_authentication".into(), JsonValue::string("not_verified")),
            ("counted_eligible".into(), JsonValue::Bool(false)),
        ])
    }
}

pub(super) fn forecast_cas_matches_payload(cas_bytes: &[u8], payload: &[u8]) -> bool {
    if cas_bytes == payload {
        return true;
    }
    let Ok(JsonValue::Object(mut stripped)) = json::parse(payload) else {
        return false;
    };
    stripped.retain(|key, _| !key.starts_with("_idem_"));
    json::encode(&JsonValue::Object(stripped)).is_ok_and(|encoded| encoded == cas_bytes)
}

impl ServiceNode {
    /// Freeze a retained knowledge cut and the last admitted revision of each
    /// requested fact in that cut. Only the CELL-FIL head goes into the log's
    /// causal references; the individual source objects stay in the opening.
    pub(super) fn forecast_input_cut(
        &self,
        session: &VerifiedSession,
        args: &BTreeMap<String, JsonValue>,
        respondent: &str,
        verb: &str,
    ) -> Result<(String, Vec<Digest>, Option<ContextRef>), Box<ServiceReply>> {
        let invalid = |detail| Box::new(self.reply_refusal(
            verb, 201, "InvalidForecastInputs", detail, ExitCode::Usage, vec![],
        ));
        let requested = optional_opt_str_arg(args, "as_of").map_err(invalid)?;
        let anchor = requested.as_deref().or(self.latest_anchor_id.as_deref())
            .and_then(|id| self.anchor_at(id))
            .ok_or_else(|| Box::new(self.reply_refusal(
                verb, 201, "UnknownAnchor", "Forecast input anchor is unavailable on this node.",
                ExitCode::DomainLaw, vec![],
            )))?;
        let Some(values) = args.get("filing_facts") else {
            return Ok((anchor.anchor_id.clone(), Vec::new(), None));
        };
        let JsonValue::Array(values) = values else {
            return Err(invalid("filing_facts must be an array of filing fact IDs."));
        };
        if !(1..=128).contains(&values.len()) {
            return Err(invalid("filing_facts requires 1 through 128 distinct filing fact IDs."));
        }
        let mut pending = BTreeSet::new();
        for value in values {
            let id = value.as_str().filter(|id| !id.trim().is_empty())
                .ok_or_else(|| invalid("Each filing_facts entry must be a nonempty fact ID."))?;
            if !pending.insert(id) {
                return Err(invalid("filing_facts contains a duplicate fact ID."));
            }
        }
        let unavailable = || Box::new(self.reply_refusal_for(
            Some(session), Some("CELL-FIL"), verb, 201, "FactNotFound",
            "A requested filing fact is unavailable for this respondent at the input anchor.",
            ExitCode::DomainLaw, vec![],
        ));
        let head = anchor.contexts.get(&ContextId::CellFil).copied().unwrap_or(ContextHead::GENESIS);
        let batches = self.ledger.batches_for(ContextId::CellFil);
        let end = batches.partition_point(|batch| batch.seq <= head.seq);
        let mut sources = Vec::with_capacity(pending.len());
        // Real FilingFacts live in immutable extraction archives. Resolve them
        // through the same current disclosure guard as filing.get; their raw
        // capture and exact interpretation both participate in the commitment.
        let extracted: Vec<_> = pending.iter().copied()
            .filter(|id| crate::filing_access::is_extracted_fact_id(id)).collect();
        for id in extracted {
            let fpline_claim::Projected::Visible(view) =
                self.read_extracted_filing_at(session, id, &anchor.anchor_id, None,
                    Some(anchor.record_time.observed_at()), verb)?
            else { return Err(unavailable()); };
            if !matches!(&view.fact.key().cell.respondent,
                fpline_claim::FilingRespondent::Cid(cid) if cid.as_str() == respondent)
            {
                return Err(unavailable());
            }
            sources.extend(view.decision_sources);
            pending.remove(id);
        }
        for batch in batches[..end].iter().rev() {
            let mut resolved = BTreeSet::new();
            for delta in batch.deltas.iter().filter(|delta| {
                delta.kind == "filing.fact" && pending.contains(delta.subject.as_str())
            }) {
                if !resolved.insert(delta.subject.as_str()) {
                    return Err(Box::new(self.reply_refusal_for(
                        Some(session), Some("CELL-FIL"), verb, 542, "AmbiguousFilingEvidence",
                        "A filing authority batch contains multiple revisions of the same requested fact.",
                        ExitCode::Degraded, vec![],
                    )));
                }
                let row = self.verified_filing_delta(batch.seq, delta)
                    .map_err(|error| Box::new(self.filing_projection_error(session, verb, &error)))?;
                if row.company_id != respondent {
                    return Err(unavailable());
                }
                sources.push(Digest::from_bytes(row.source_cas_digest));
            }
            for id in resolved { pending.remove(id); }
            if pending.is_empty() { break; }
        }
        if !pending.is_empty() { return Err(unavailable()); }
        Ok((anchor.anchor_id.clone(), sources,
            Some(ContextRef { context: ContextId::CellFil, seq: head.seq, digest: head.digest })))
    }

    /// A private forecast remains subject to its inputs' current disclosure
    /// policy. Recover lookup IDs from the frozen authority cut, then verify
    /// every source through the same guarded read used at registration. The
    /// committed roots, rather than a mutable vault hint, determine coverage.
    pub(super) fn verify_forecast_source_access(
        &self,
        session: &VerifiedSession,
        stored: &StoredForecast,
        verb: &str,
    ) -> Result<(), Box<ServiceReply>> {
        if let Some(cmp) = &stored.comparison { cmp.verify_series(self, session, verb)?; }
        if stored.registration.source_digests.is_empty() {
            return Ok(());
        }
        // Only forecasts whose commit bound CELL-FIL inputs carry filing-source
        // disclosure restrictions; caller-supplied external source_digests without
        // a CELL-FIL ref have no filing-authority rows to reproject.
        let has_filing_ref = self.ledger.batches_for(ContextId::CellFcst).iter().any(|batch| {
            batch.deltas.iter().any(|delta| {
                delta.kind == "forecast.commit"
                    && delta.subject == stored.commitment.registration_id
                    && delta.refs.iter().any(|r| r.context == ContextId::CellFil)
            })
        });
        if !has_filing_ref && self.filing_reads.is_none() {
            return Ok(());
        }
        if let Err(error) = self.sessions.require_role(session, ServiceRoleCap::OperatorRead) {
            return Err(Box::new(self.reply_auth_err(verb, &error)));
        }
        let unavailable = || Box::new(self.reply_refusal_for(
            Some(session), Some("CELL-FCST"), verb, 542, "ForecastEvidenceUnavailable",
            "The retained source inputs could not be verified against the committed forecast opening.",
            ExitCode::Degraded, vec![],
        ));
        let anchor = self.anchor_at(&stored.registration.anchor_id).ok_or_else(unavailable)?;
        let head = anchor.contexts.get(&ContextId::CellFil).copied().unwrap_or(ContextHead::GENESIS);
        let roots: BTreeSet<_> = stored.registration.source_digests.iter().copied().collect();
        let mut latest_legacy = BTreeSet::new();
        let mut ids = BTreeSet::new();
        for batch in self.ledger.batches_for(ContextId::CellFil).iter().rev()
            .filter(|batch| batch.seq <= head.seq)
        {
            for delta in &batch.deltas {
                let eligible = match delta.kind.as_str() {
                    "filing.admitted.fact-archive" => true,
                    "filing.fact" => latest_legacy.insert(delta.subject.as_str()),
                    _ => false,
                };
                if eligible && delta.cas_root.is_some_and(|root| roots.contains(&root)) {
                    ids.insert(delta.subject.as_str());
                }
            }
        }
        if !(1..=128).contains(&ids.len()) {
            return Err(unavailable());
        }
        let args = BTreeMap::from([
            ("as_of".into(), JsonValue::string(&stored.registration.anchor_id)),
            ("filing_facts".into(), JsonValue::Array(ids.into_iter().map(JsonValue::string).collect())),
        ]);
        let (_, mut verified, _) = self.forecast_input_cut(
            session, &args, &stored.registration.respondent_id, verb,
        ).map_err(|reply| {
            if reply.envelope.refusal().is_some_and(|refusal| {
                refusal.code() == 201 && refusal.title() == "FactNotFound"
            }) {
                Box::new(self.forecast_not_found(verb))
            } else {
                reply
            }
        })?;
        verified.sort();
        verified.dedup();
        if verified != stored.registration.source_digests {
            return Err(unavailable());
        }
        Ok(())
    }

    /// Read only a complete retained prefix. Later evidence is never visited for
    /// an older cut, and neither the vault's cached status nor the idempotency
    /// sidecar can replace the original resolution or its correction history.
    fn forecast_history_at(
        &self,
        stored: &StoredForecast,
        requested: ContextHead,
    ) -> Result<Option<ForecastHistory>, String> {
        let mut observed = ContextHead::GENESIS;
        let mut history: Option<ForecastHistory> = None;
        let mut keys = BTreeSet::new();
        for batch in self.ledger.batches_for(ContextId::CellFcst).iter()
            .take_while(|batch| batch.seq <= requested.seq)
        {
            if batch.context != ContextId::CellFcst
                || observed.seq.checked_add(1) != Some(batch.seq)
                || batch.prev_hash != observed.digest
            {
                return Err("forecast cut has a noncontiguous authority prefix".into());
            }
            observed = ContextHead { seq: batch.seq, digest: batch.digest() };
            for delta in batch.deltas.iter().filter(|delta| {
                delta.subject == stored.commitment.registration_id && delta.kind.starts_with("forecast.")
            }) {
                let root = delta.cas_root.ok_or("forecast record missing CAS root")?;
                let (_, bytes) = self.cas.get_verified(root)
                    .map_err(|error| format!("forecast CAS verification: {error}"))?;
                if !forecast_cas_matches_payload(&bytes, &delta.payload) {
                    return Err("forecast CAS bytes disagree with the authority log".into());
                }
                let record = json::parse(&delta.payload).map_err(|error| error.to_string())?;
                if record.get("registration_id").and_then(JsonValue::as_str) != Some(delta.subject.as_str()) {
                    return Err("forecast record subject disagrees with registration_id".into());
                }
                match delta.kind.as_str() {
                    "forecast.commit" => {
                        if history.is_some() {
                            return Err("duplicate forecast commitment".into());
                        }
                        stored.commitment.verify_reveal(&stored.registration, stored.nonce)
                            .map_err(|error| error.to_string())?;
                        if record.get("commitment_digest").and_then(JsonValue::as_str)
                            != Some(stored.commitment.commitment_digest.to_hex().as_str())
                            || record.get("anchor_id").and_then(JsonValue::as_str)
                                != Some(stored.registration.anchor_id.as_str())
                            || record.get("is_nowcast_at_issue")
                                != Some(&JsonValue::Bool(stored.registration.is_nowcast_at_issue))
                        {
                            return Err("forecast opening disagrees with its committed evidence".into());
                        }
                        history = Some(ForecastHistory {
                            commit_root: root, commit_record: record,
                            commit_seq: batch.seq, commit_earliest_unix_secs: batch.record_time.supported().earliest().unix_seconds(),
                            commit_latest_unix_secs: batch.record_time.supported().latest().unix_seconds(),
                            receipt: None, original: None, original_record: None,
                            original_seq: None, original_root: None, corrections: Vec::new(),
                            legacy_correction_digest: None, legacy_disposition: None, legacy_correction_count: 0,
                        });
                    }
                    "forecast.receipt" => {
                        let history = history.as_mut().ok_or("forecast receipt precedes its commitment")?;
                        if history.receipt.is_some() || history.original.is_some() {
                            return Err("forecast receipt must occur once before resolution".into());
                        }
                        forecast_record::replay_attached_receipt(&record, &stored.registration, &stored.commitment)?;
                        let key = record.get("_idem_key").and_then(JsonValue::as_str)
                            .ok_or("forecast receipt missing idempotency key")?;
                        if !keys.insert(key.to_owned()) { return Err("duplicate forecast operation key".into()); }
                        history.receipt = Some(RecordedReceipt { value: record, seq: batch.seq, root });
                    }
                    "forecast.resolve" => {
                        let history = history.as_mut().ok_or("forecast resolution precedes commitment")?;
                        if history.original.is_some() {
                            return Err("duplicate forecast resolution".into());
                        }
                        if let Some(early) = &history.receipt {
                            forecast_record::check_receipt_at_resolution(&early.value, &record, &stored.commitment)?;
                        }
                        history.original = Some(forecast_record::replay_resolution(
                            &record, &stored.registration, &stored.commitment, stored.nonce,
                        )?);
                        history.original_record = Some(record);
                        history.original_seq = Some(batch.seq);
                        history.original_root = Some(root);
                    }
                    "forecast.correct" => {
                        let history = history.as_mut().ok_or("forecast correction precedes commitment")?;
                        let original = history.original.as_ref().ok_or("forecast correction precedes resolution")?;
                        let correction = forecast_record::replay_correction(
                            &record, original, history.corrections.last().map(|entry| &entry.correction),
                            &stored.registration.world,
                        )?;
                        let key = record.get("_idem_key").and_then(JsonValue::as_str)
                            .ok_or("forecast correction missing its idempotency key")?;
                        if !keys.insert(key.to_owned()) {
                            return Err("duplicate forecast correction idempotency key".into());
                        }
                        history.corrections.push(RecordedCorrection { value: record, correction, seq: batch.seq, root });
                    }
                    "forecast.correction" => {
                        let history = history.as_mut().ok_or("forecast correction precedes commitment")?;
                        let original = history.original.as_ref().ok_or("forecast correction precedes resolution")?;
                        let expected_prior = history.legacy_correction_digest.unwrap_or(original.resolution_digest);
                        let prior = record.get("prior_resolution_digest").and_then(JsonValue::as_str)
                            .and_then(|s| Digest::parse_hex(s).ok())
                            .ok_or("forecast.correction missing valid prior_resolution_digest")?;
                        if prior != expected_prior {
                            return Err("forecast.correction prior_resolution_digest chain mismatch".into());
                        }
                        let cdig = record.get("correction_digest").and_then(JsonValue::as_str)
                            .and_then(|s| Digest::parse_hex(s).ok())
                            .ok_or("forecast.correction missing valid correction_digest")?;
                        let disp = record.get("new_disposition").and_then(JsonValue::as_str)
                            .ok_or("forecast.correction missing new_disposition")?;
                        history.legacy_correction_digest = Some(cdig);
                        history.legacy_disposition = Some(disp.to_owned());
                        history.legacy_correction_count += 1;
                    }
                    _ => return Err("unsupported forecast lifecycle record".into()),
                }
            }
        }
        if observed != requested {
            return Err("forecast cut does not match a retained authority head".into());
        }
        Ok(history)
    }

    /// An audit may supply evidence for a bare commitment, but cannot replace
    /// evidence already fixed by a receipt or a resolution.
    pub(crate) fn forecast_audit_disclosure(
        &self, session: &VerifiedSession, stored: &StoredForecast,
        submission: &fpline_forecast::m0_register::M0Submission<'_>,
        policy: &fpline_forecast::m0_register::FamilyReceiptPolicy, receipt_earliest: i64,
    ) -> Result<Option<fpline_forecast::DisclosureEvidence>, String> {
        use fpline_forecast::m0_register::M0TargetFamily;
        self.verify_forecast_source_access(session, stored, "gate.run").map_err(|_| "source access denied")?;
        let history = self.forecast_history_at(stored, self.ledger.head(ContextId::CellFcst))?
            .ok_or("missing forecast opening")?;
        if matches!(submission.family, M0TargetFamily::July2027Multiplier | M0TargetFamily::SysLiq2July2027Ceiling) {
            let reg = &stored.registration;
            let rule = self.frozen_verification_rule(reg).map_err(|_| "missing July policy binding")?;
            let scoped = scoped_idem_key(&reg.world, &reg.author_principal, submission.target_key);
            if !reg.is_nowcast_at_issue || policy.family != submission.family
                || policy.pinned_at_unix_secs >= history.commit_earliest_unix_secs
                || history.commit_latest_unix_secs > receipt_earliest
                || rule.time_policy != policy.policy_digest
                || rule.information_cutoff_unix_secs != submission.information_cutoff_unix_secs
                || history.commit_record.get("_idem_key").and_then(JsonValue::as_str) != Some(&scoped) {
                return Err("July opening and receipt policy disagree".into());
            }
            if submission.family == M0TargetFamily::SysLiq2July2027Ceiling {
                let key = IdempotencyKey::parse(submission.target_key).map_err(|_| "invalid ceiling key")?;
                let input = self.anchor_at(&reg.anchor_id).ok_or("missing ceiling input")?;
                let head = input.contexts.get(&ContextId::CellDec).copied().unwrap_or(ContextHead::GENESIS);
                let slot = self.replay_sys_slots_at(head)?.filing_slot(&reg.respondent_id)
                    .map_err(|_| "ambiguous ceiling respondent")?;
                if slot != Some(fpline_ratebase::sys_slot::SlotCode::SysLiq2)
                    || reg.target_start_unix_secs != 1_814_400_000 // 2027-07-01 UTC
                    || key.world() != &reg.world || key.family() != "fc" || key.scope() != "SYS-LIQ-2"
                    || !matches!(key.time_coordinate(), "PM2027-07" | "Q2027Q3" | "FY2027") {
                    return Err("ceiling evidence does not cover this scope and period".into());
                }
            }
        }
        if history.proof_digest().is_some() && history.disposition() != "nowcast" {
            return Err("resolution does not support a current M0 nowcast".into());
        }
        for record in history.receipt.iter().map(|r| &r.value).chain(history.original_record.iter()) {
            if forecast_record::retained_time_receipt(record, &stored.commitment)? != *submission.receipt {
                return Err("receipt differs from retained evidence".into());
            }
        }
        history.original_record.as_ref().map(forecast_record::retained_disclosure).transpose()
    }

    /// Fill optional resolution arguments from the immutable pre-outcome receipt.
    /// Substitution checks happen before outcome processing or a durable write.
    pub(super) fn forecast_resolution_args(
        &self, stored: &StoredForecast, args: &BTreeMap<String, JsonValue>,
    ) -> Result<Option<BTreeMap<String, JsonValue>>, Box<ServiceReply>> {
        let history = self.forecast_history_at(stored, self.ledger.head(ContextId::CellFcst))
            .map_err(|error| Box::new(self.reply_refusal("forecast.resolve", 542,
                "ForecastEvidenceUnavailable", &error, ExitCode::Degraded, vec![])))?;
        if stored.comparison.is_some() {
            let failed = || Box::new(self.verification_refusal("forecast.resolve", VerificationError::Failed));
            let retained = history.as_ref().filter(|h| h.receipt.is_some()).ok_or_else(failed)?;
            let cut = self.observe_record_time().map_err(|_| failed())?.supported().earliest().unix_seconds();
            self.verify_log_receipt_at(stored, retained, None, cut).map_err(|_| failed())?;
        }
        let Some(early) = history.and_then(|history| history.receipt) else { return Ok(None); };
        let receipt = forecast_record::retained_time_receipt(&early.value, &stored.commitment)
            .map_err(|error| Box::new(self.reply_refusal("forecast.resolve", 542,
                "ForecastEvidenceUnavailable", &error, ExitCode::Degraded, vec![])))?;
        let mut result = args.clone();
        let frozen = forecast_record::receipt_fields(&receipt);
        if args.contains_key("tsa_authority")
            || frozen.iter().any(|(key, value)| args.get(key).is_some_and(|submitted| submitted != value)) {
            return Err(Box::new(self.reply_refusal("forecast.resolve", 560, "ForecastReceiptConflict",
                "The forecast already has a different retained receipt. Omit its receipt fields to reuse the original.",
                ExitCode::Conflict, vec![])));
        }
        result.extend(frozen);
        Ok(Some(result))
    }

    pub(crate) fn handle_forecast_show(
        &self,
        session: &VerifiedSession,
        args: &BTreeMap<String, JsonValue>,
    ) -> ServiceReply {
        self.forecast_read_reply(session, args, "forecast.show", true)
    }

    pub(super) fn registration_data(
        id: &str, input_anchor: &str, commitment: &str, root: Digest, seq: u64, nowcast: bool,
    ) -> BTreeMap<String, JsonValue> {
        BTreeMap::from([
            ("already_prepared".into(), JsonValue::Bool(false)),
            ("registration_id".into(), JsonValue::string(id)),
            ("input_anchor".into(), JsonValue::string(input_anchor)),
            ("commitment_digest".into(), JsonValue::string(commitment)),
            ("cas_blake3".into(), JsonValue::string(root.to_hex())),
            ("cell_fcst_seq".into(), JsonValue::unsigned(seq)),
            ("is_nowcast_at_issue".into(), JsonValue::Bool(nowcast)),
            ("receipt_authentication".into(), JsonValue::string("not_verified")),
            ("counted_eligible".into(), JsonValue::Bool(false)),
        ])
    }

    /// The idempotency cache locates a candidate. Recover the prepared identity
    /// from the verified commitment, even if resolution has since advanced.
    pub(super) fn verified_registration_replay(
        &self, stored: &StoredForecast, scoped_key: &str, request_digest: &str,
    ) -> Result<BTreeMap<String, JsonValue>, String> {
        let history = self.forecast_history_at(stored, self.ledger.head(ContextId::CellFcst))?
            .ok_or("forecast commitment unavailable")?;
        let id = &stored.commitment.registration_id;
        for (field, expected) in [
            ("_idem_key", scoped_key), ("_idem_req_digest", request_digest),
            ("_idem_status_ref", id.as_str()), ("_idem_principal", stored.registration.author_principal.as_str()),
        ] {
            if history.commit_record.get(field).and_then(JsonValue::as_str) != Some(expected) {
                return Err("replay identity disagrees with committed registration".into());
            }
        }
        let mut data = Self::registration_data(id, &stored.registration.anchor_id,
            &stored.commitment.commitment_digest.to_hex(), history.commit_root, history.commit_seq,
            stored.registration.is_nowcast_at_issue);
        let original = json::encode(&JsonValue::Object(data.clone())).map_err(|e| e.to_string())?;
        data.insert("outcome_json".into(), JsonValue::string(String::from_utf8(original).map_err(|e| e.to_string())?));
        data.insert("already_prepared".into(), JsonValue::Bool(true));
        data.extend(forecast_record::scoring_fields(&stored.registration.law));
        data.insert("status_ref".into(), JsonValue::string(id));
        if stored.comparison.is_some() {
            data.insert("request_digest".into(), JsonValue::string(request_digest));
            if let Some(record) = &history.receipt {
                let cut = self.observe_record_time()?.supported().earliest().unix_seconds();
                data.extend(self.verify_log_receipt_at(stored, &history, None, cut)
                    .map_err(|_| "the original T-1 receipt cannot be authenticated")?);
                data.insert("receipt_cell_fcst_seq".into(), JsonValue::unsigned(record.seq));
                data.insert("receipt_cas_blake3".into(), JsonValue::string(record.root.to_hex()));
            }
        }
        Ok(data)
    }

    pub(super) fn verified_forecast_resolution_replay(
        &self,
        id: &str,
        scoped_key: &str,
        request_digest: &str,
    ) -> Result<BTreeMap<String, JsonValue>, String> {
        let stored = self.forecasts.get(id).ok_or("forecast opening unavailable")?;
        let history = self.forecast_history_at(stored, self.ledger.head(ContextId::CellFcst))?
            .ok_or("forecast commitment unavailable")?;
        let original = history.original.as_ref().ok_or("forecast resolution unavailable")?;
        let record = history.original_record.as_ref().ok_or("forecast resolution evidence unavailable")?;
        if record.get("_idem_key").and_then(JsonValue::as_str) != Some(scoped_key)
            || record.get("_idem_req_digest").and_then(JsonValue::as_str) != Some(request_digest)
        {
            return Err("cached forecast outcome has no matching authoritative resolution".into());
        }
        let mut data = forecast_record::resolution_data(original);
        // Preserve the historical response only from the checked ledger prefix.
        // The cache has no authority to supply a different nested outcome.
        if let Some(outcome) = record.get("_idem_outcome").and_then(JsonValue::as_str) {
            data.insert("outcome_json".into(), JsonValue::string(outcome));
        }
        data.insert("original_disposition".into(), JsonValue::string(original.disposition.as_str()));
        data.extend(history.status_data());
        // Source provenance belongs to the authoritative original resolution,
        // not the idempotency cache's presentation or the later replay cut.
        for field in ["source_resolved", "source_anchor", "source_anchor_digest", "source_context"] {
            if let Some(value) = record.get(field) {
                data.insert(field.into(), value.clone());
            }
        }
        if let Some(seq) = history.original_seq {
            data.insert("cell_fcst_seq".into(), JsonValue::unsigned(seq));
        }
        if let Some(root) = history.original_root {
            data.insert("cas_blake3".into(), JsonValue::string(root.to_hex()));
        }
        Ok(data)
    }

    /// Explain uses the same cut and proof, but omits the private opening,
    /// predictive law and resolution evidence from its summary.
    pub(super) fn forecast_read_reply(
        &self,
        session: &VerifiedSession,
        args: &BTreeMap<String, JsonValue>,
        verb: &str,
        include_opening: bool,
    ) -> ServiceReply {
        if matches!(session.world, WorldId::Sim { .. }) {
            return self.reply_refusal_for(Some(session), Some("CELL-FCST"), verb, 305, "WorldMismatch",
                "Private forecast history requires a Shadow or Live session.", ExitCode::Authorization, vec![]);
        }
        if let Err(error) = self.sessions.require_role(session, ServiceRoleCap::OperatorRead) {
            return if include_opening { self.reply_auth_err(verb, &error) } else { self.forecast_not_found(verb) };
        }
        let Some(id) = args.get("registration_id").and_then(JsonValue::as_str) else {
            return self.reply_refusal(verb, 201, "MissingRegistrationId",
                "Supply a forecast registration_id.", ExitCode::Usage, vec![]);
        };
        let Some(stored) = self.forecasts.get(id).filter(|stored| stored.committed
            && (stored.registration.author_principal == session.principal_id
                || session.roles.contains(&ServiceRoleCap::RepairAdmin)))
        else {
            return self.forecast_not_found(verb);
        };
        let anchor_id = match optional_opt_str_arg(args, "as_of") {
            Ok(id) => id.or_else(|| self.latest_anchor_id.clone()),
            Err(error) => return self.reply_refusal(verb, 201, "InvalidAsOf", error, ExitCode::Usage, vec![]),
        };
        let Some(anchor) = anchor_id.as_deref().and_then(|id| self.anchor_at(id)) else {
            return self.reply_refusal(verb, 201, "UnknownAnchor",
                "The requested forecast anchor is not retained.", ExitCode::DomainLaw, vec![]);
        };
        let head = anchor.contexts.get(&ContextId::CellFcst).copied().unwrap_or(ContextHead::GENESIS);
        // An older view in which this commitment did not yet exist must not
        // visit the registration's later input cut or disclose its policy state.
        let present = self.ledger.batches_for(ContextId::CellFcst).iter()
            .take_while(|batch| batch.seq <= head.seq)
            .any(|batch| batch.deltas.iter().any(|delta| {
                delta.kind == "forecast.commit" && delta.subject == id
            }));
        if !present {
            return self.forecast_reply_at_cut(self.forecast_not_found(verb), &anchor.anchor_id);
        }
        let read_flag = |name: &str| match args.get(name) {
            None | Some(JsonValue::Bool(false)) => Some(false),
            Some(JsonValue::Bool(true)) => Some(include_opening && verb == "forecast.show"),
            _ => None,
        };
        let invalid = || self.forecast_reply_at_cut(self.reply_refusal(verb, 201, "InvalidVerify",
            "Select one verification mode. A submitted log proof requires receipt verification.",
            ExitCode::Usage, vec![]), &anchor.anchor_id);
        let (Some(verify), Some(verify_receipt)) = (read_flag("verify"), read_flag("verify_receipt")) else {
            return invalid();
        };
        let supplied_proof = match args.get("log_proof_hex") {
            None => None,
            Some(JsonValue::String(hex)) if verify_receipt && !hex.is_empty() && hex.len() <= 16_384 => Some(hex.as_str()),
            _ => return invalid(),
        };
        if verify && verify_receipt { return invalid(); }
        if (verify || verify_receipt) && stored.registration.world != session.world {
            return self.forecast_reply_at_cut(self.forecast_not_found(verb), &anchor.anchor_id);
        }
        if let Err(reply) = self.verify_forecast_source_access(session, stored, verb) {
            return self.forecast_reply_at_cut(*reply, &anchor.anchor_id);
        }
        let history = match self.forecast_history_at(stored, head) {
            Ok(Some(history)) => history,
            Ok(None) => return self.forecast_reply_at_cut(self.forecast_not_found(verb), &anchor.anchor_id),
            Err(_) if verify || verify_receipt => return self.forecast_reply_at_cut(
                self.verification_refusal(verb, VerificationError::Unavailable), &anchor.anchor_id),
            Err(error) => return self.forecast_reply_at_cut(
                self.reply_refusal_for(Some(session), Some("CELL-FCST"), verb, 542, "ForecastEvidenceUnavailable",
                    &error, ExitCode::Degraded, vec![]), &anchor.anchor_id,
            ),
        };
        let mut data = history.status_data();
        let mut disposition = history.disposition().to_owned();
        if verify_receipt {
            let verified = self.verify_log_receipt_at(stored, &history, supplied_proof,
                anchor.record_time.supported().earliest().unix_seconds());
            match verified {
                Ok(fields) => data.extend(fields),
                Err(error) => return self.forecast_reply_at_cut(self.verification_refusal(verb, error), &anchor.anchor_id),
            }
        }
        if verify {
            let score = match self.verify_forecast_history(session, stored, &history, &anchor.anchor_id,
                anchor.digest(), anchor.record_time.supported().earliest().unix_seconds()) {
                Ok(score) => score,
                Err(error) => return self.forecast_reply_at_cut(self.verification_refusal(verb, error), &anchor.anchor_id),
            };
            disposition = score.effective_disposition().as_str().to_owned();
            data.extend([
                ("disposition".into(), JsonValue::string(&disposition)),
                ("effective_disposition".into(), JsonValue::string(&disposition)),
                ("counted_eligible".into(), JsonValue::Bool(prospective(&score))),
                ("receipt_authentication".into(), JsonValue::string("independently_verified")),
                ("receipt_latest_unix_secs".into(), JsonValue::Number(score.receipt_latest_unix_secs().to_string())),
                // Only the independently replayed first publication can supply
                // this bound. A retained protocol claim alone cannot.
                ("earliest_public_disclosure_unix_secs".into(), JsonValue::Number(
                    score.disclosure().earliest_public_disclosure_unix_secs.to_string())),
                ("source_observation_digest".into(), JsonValue::string(score.observation_digest().to_hex())),
                ("observation_source_digest".into(), JsonValue::string(score.outcome_source().to_hex())),
                ("disclosure_proof_digest".into(), JsonValue::string(score.disclosure_proof().to_hex())),
                ("target_rule_digest".into(), JsonValue::string(score.target_rule_digest().to_hex())),
                ("history_tip".into(), JsonValue::string(score.history_tip().to_hex())),
                ("resolved_vintage".into(), JsonValue::string(score.resolved_vintage())),
            ]);
        }
        data.insert("registration_id".into(), JsonValue::string(id));
        data.insert("commitment_digest".into(), JsonValue::string(stored.commitment.commitment_digest.to_hex()));
        data.insert("is_nowcast_at_issue".into(), JsonValue::Bool(stored.registration.is_nowcast_at_issue));
        data.insert("question_id".into(), JsonValue::string(&stored.registration.question_id));
        data.insert("respondent_id".into(), JsonValue::string(&stored.registration.respondent_id));
        data.insert("cell_fcst_seq".into(), JsonValue::unsigned(head.seq));
        data.insert("commit_seq".into(), JsonValue::unsigned(history.commit_seq));
        data.insert("cut_anchor_digest".into(), JsonValue::string(anchor.digest().to_hex()));
        if include_opening {
            if let Some(early) = &history.receipt {
                let mut fields = forecast_record::visible_record(&early.value);
                fields.insert("cell_fcst_seq".into(), JsonValue::unsigned(early.seq));
                fields.insert("cas_blake3".into(), JsonValue::string(early.root.to_hex()));
                data.insert("recorded_receipt".into(), JsonValue::Object(fields));
            }
            data.insert("registration".into(), JsonValue::Object(forecast_record::registration_data(&stored.registration)));
            if let Some(cmp) = &stored.comparison {
                if let Some(digest) = history.commit_record.get("_idem_req_digest") {
                    data.insert("request_digest".into(), digest.clone());
                }
                data.insert("comparator_bundle".into(), cmp.view(None));
                data.insert("commit_earliest_unix_secs".into(), JsonValue::Number(history.commit_earliest_unix_secs.to_string()));
                data.insert("commit_latest_unix_secs".into(), JsonValue::Number(history.commit_latest_unix_secs.to_string()));
            }
            data.insert("opening".into(), JsonValue::Object(BTreeMap::from([
                ("canonical_record_hex".into(), JsonValue::string(hex_bytes(&stored.registration.canonical_record_bytes()))),
                ("nonce_hex".into(), JsonValue::string(hex_bytes(stored.nonce.as_bytes()))),
            ])));
            let original = history.original_record.as_ref().map(|record| {
                let mut data = forecast_record::visible_record(record);
                if let Some(seq) = history.original_seq {
                    data.insert("cell_fcst_seq".into(), JsonValue::unsigned(seq));
                }
                if let Some(root) = history.original_root {
                    data.insert("cas_blake3".into(), JsonValue::string(root.to_hex()));
                }
                JsonValue::Object(data)
            }).unwrap_or(JsonValue::Null);
            data.insert("original_resolution".into(), original);
            data.insert("corrections".into(), JsonValue::Array(history.corrections.iter().map(|entry| {
                let mut data = forecast_record::visible_record(&entry.value);
                data.insert("cell_fcst_seq".into(), JsonValue::unsigned(entry.seq));
                data.insert("cas_blake3".into(), JsonValue::string(entry.root.to_hex()));
                data.insert("evidence_cas_blake3".into(), JsonValue::string(entry.root.to_hex()));
                JsonValue::Object(data)
            }).collect()));
        } else {
            data.insert("id".into(), JsonValue::string(id));
            data.insert("kind".into(), JsonValue::string("forecast_registration"));
            data.insert("owning_context".into(), JsonValue::string("CELL-FCST (BD-038)"));
            data.insert("found_live".into(), JsonValue::Bool(true));
        }
        let eligible = data.get("counted_eligible") == Some(&JsonValue::Bool(true));
        let authentication = data.get("receipt_authentication").and_then(JsonValue::as_str).unwrap_or("not_verified");
        let summary = format!("forecast {id}: {disposition} ({authentication}, counted_eligible={eligible}, {} corrections)",
            history.corrections.len());
        self.reply_ok(verb, Some(anchor.anchor_id.clone()), data, summary)
    }

    /// Recompute membership at one retained cut. Never return an opening, a
    /// submitted proof or a partial cohort when a registration is inaccessible.
    pub(super) fn forecast_population(
        &self, session: &VerifiedSession, args: &BTreeMap<String, JsonValue>, verb: &str,
    ) -> ServiceReply {
        let invalid = || self.reply_refusal(verb, 201, "InvalidPopulation",
            "Supply 1 to 128 registration IDs and optionally one retained as_of anchor only.",
            ExitCode::Usage, vec![]);
        if matches!(session.world, WorldId::Sim { .. }) {
            return self.reply_refusal(verb, 305, "WorldMismatch", "A retained Shadow or Live cut is required.",
                ExitCode::Authorization, vec![]);
        }
        let Some(JsonValue::Array(requested)) = args.get("registration_ids") else { return invalid(); };
        if !(1..=128).contains(&requested.len())
            || args.keys().any(|k| !matches!(k.as_str(), "registration_ids" | "as_of")) {
            return invalid();
        }
        let mut ids = BTreeSet::new();
        for value in requested {
            let Some(id) = value.as_str() else { return invalid(); };
            if !id.strip_prefix("fc_").is_some_and(|s| s.len() == 16
                && s.bytes().all(|b| b.is_ascii_digit() || matches!(b, b'a'..=b'f'))) {
                return invalid();
            }
            ids.insert(id);
        }
        let cut = match args.get("as_of") {
            None => self.latest_anchor_id.as_deref(),
            Some(value) => value.as_str(),
        };
        let Some(anchor) = cut.and_then(|id| self.anchor_at(id)) else { return invalid(); };
        let head = anchor.contexts.get(&ContextId::CellFcst).copied().unwrap_or(ContextHead::GENESIS);
        let time = anchor.record_time.supported().earliest().unix_seconds();
        let digest = anchor.digest();
        let denied = || self.forecast_reply_at_cut(self.forecast_not_found(verb), &anchor.anchor_id);
        let mut rows = Vec::with_capacity(ids.len());
        let mut eligible = Vec::new();
        let mut totals = PopulationCounts::default();
        let mut routes = BTreeMap::<String, PopulationCounts>::new();
        for id in ids {
            let Some(stored) = self.forecasts.get(id).filter(|stored| stored.committed
                && stored.registration.world == session.world
                && (stored.registration.author_principal == session.principal_id
                    || session.roles.contains(&ServiceRoleCap::RepairAdmin))) else { return denied(); };
            let history = match self.forecast_history_at(stored, head) {
                Ok(Some(history)) => history,
                Ok(None) => return denied(),
                Err(_) => return self.forecast_reply_at_cut(
                    self.verification_refusal(verb, VerificationError::Unavailable), &anchor.anchor_id),
            };
            if self.verify_forecast_source_access(session, stored, verb).is_err() { return denied(); }
            let issued_nowcast = stored.registration.is_nowcast_at_issue;
            let mut auth = "not_verified";
            let mut effective = None;
            let mut admissible = false;
            let mut refusal = None;
            let (state, reason) = if history.original.is_none() {
                let mut in_period = false;
                let mut overlaps = false;
                if history.receipt.is_some() {
                    match self.verify_log_receipt_at(stored, &history, None, time) {
                        Ok(fields) => {
                            auth = "timing_verified";
                            in_period = fields.get("receipt_in_period") == Some(&JsonValue::Bool(true));
                            overlaps = fields.get("receipt_before_target_start") != Some(&JsonValue::Bool(true));
                        }
                        Err(VerificationError::Denied) => return denied(),
                        Err(_) => refusal = Some(608),
                    }
                }
                if issued_nowcast { ("nowcast", Some("nowcast_at_issue")) }
                else if in_period { ("nowcast", Some("in_period_receipt")) }
                else if overlaps { ("excluded", Some("receipt_not_before_target")) }
                else if refusal.is_some() { ("excluded", Some("receipt_unverified")) }
                else { ("pending", Some(if history.receipt.is_some() { "awaiting_outcome" } else { "missing_receipt" })) }
            } else {
                match self.verify_forecast_history(session, stored, &history, &anchor.anchor_id, digest, time) {
                    Ok(score) => {
                        auth = "independently_verified";
                        let disposition = score.effective_disposition().as_str();
                        effective = Some(disposition);
                        admissible = matches!(score.effective_disposition(),
                            ResolutionDisposition::Counted | ResolutionDisposition::Nowcast);
                        if prospective(&score) {
                            eligible.push(JsonValue::string(id));
                            ("counted", None)
                        } else if issued_nowcast || disposition == "nowcast" { ("nowcast", Some("nowcast")) }
                        else { ("excluded", Some(disposition)) }
                    }
                    Err(VerificationError::Denied) => return denied(),
                    Err(error) => {
                        refusal = Some(608);
                        // An outcome or source mismatch cannot erase a separately
                        // verifiable commitment. Keep its weaker timing claim.
                        if self.verify_log_receipt_at(stored, &history, None, time).is_ok() {
                            auth = "timing_verified";
                        }
                        if issued_nowcast { ("nowcast", Some("nowcast_at_issue")) }
                        else if matches!(error, VerificationError::Unavailable) { ("excluded", Some("verification_unavailable")) }
                        else { ("excluded", Some("verification_failed")) }
                    }
                }
            };
            // Group by the frozen question within this authorized private read.
            let route = &stored.registration.question_id;
            totals.record(state, auth != "not_verified", admissible, reason);
            routes.entry(route.clone()).or_default().record(state, auth != "not_verified", admissible, reason);
            let mut row = BTreeMap::from([
                ("registration_id".into(), JsonValue::string(id)),
                ("route".into(), JsonValue::string(route)),
                ("state".into(), JsonValue::string(state)),
                ("protocol_disposition".into(), JsonValue::string(history.disposition())),
                ("effective_disposition".into(), effective.map_or(JsonValue::Null, JsonValue::string)),
                ("receipt_authentication".into(), JsonValue::string(auth)),
                ("admissible".into(), JsonValue::Bool(admissible)),
                ("counted_eligible".into(), JsonValue::Bool(state == "counted")),
                ("exclusion_reason".into(), reason.map_or(JsonValue::Null, JsonValue::string)),
                ("refusal_code".into(), refusal.map_or(JsonValue::Null, JsonValue::unsigned)),
            ]);
            row.extend(forecast_record::scoring_fields(&stored.registration.law));
            rows.push(JsonValue::Object(row));
        }
        let scope = if matches!(session.world, WorldId::Live { .. }) { "live" } else { "shadow" };
        let mut data = totals.fields();
        data.extend([
            ("evaluation_scope".into(), JsonValue::string("retained_registrations")),
            ("world_scope".into(), JsonValue::string(scope)),
            ("cut_anchor_digest".into(), JsonValue::string(digest.to_hex())),
            ("submitted".into(), JsonValue::unsigned(requested.len() as u64)),
            ("unique_registrations".into(), JsonValue::unsigned(rows.len() as u64)),
            ("eligible_registration_ids".into(), JsonValue::Array(eligible)),
            ("registrations".into(), JsonValue::Array(rows)),
            ("routes".into(), JsonValue::Object(routes.into_iter()
                .map(|(k, counts)| (k, JsonValue::Object(counts.fields()))).collect())),
        ]);
        self.reply_ok(verb, Some(anchor.anchor_id.clone()), data,
            format!("{scope} forecast population ({} counted, {} pending, {} nowcast, {} excluded)",
                totals.counted, totals.pending, totals.nowcast, totals.excluded))
    }

    /// Verify timing of an existing commitment even while its target is outstanding.
    /// A retained resolution fixes the proof identity. This read cannot change an outcome or eligibility.
    fn verify_log_receipt_at(
        &self, stored: &StoredForecast, history: &ForecastHistory, supplied_hex: Option<&str>, cut: i64,
    ) -> Result<BTreeMap<String, JsonValue>, VerificationError> {
        use fpline_forecast::TimeReceiptKind;
        let registration = &stored.registration;
        let rule = self.frozen_verification_rule(registration)?;
        let log = self.forecast_logs.find(&registration.question_id, rule.time_policy)
            .ok_or(VerificationError::Unavailable)?;
        if !crate::forecast_log::enrolled_before(self, &registration.question_id, rule.time_policy, history.commit_seq)
            || log.pinned_at_unix_secs() >= history.commit_earliest_unix_secs {
            return Err(VerificationError::Failed);
        }
        let record = history.receipt.as_ref().map(|early| (&early.value, "retained_commitment"))
            .or_else(|| history.original_record.as_ref().map(|record| (record, "retained_resolution")));
        let supplied = supplied_hex.map(decode_hex_bytes).transpose().map_err(|_| VerificationError::Failed)?;
        let (receipt, window, origin) = match record {
            Some((record, origin)) => {
                let receipt = forecast_record::retained_time_receipt(record, &stored.commitment)
                    .map_err(|_| VerificationError::Failed)?;
                if supplied.as_deref().is_some_and(|bytes| bytes != receipt.proof_bytes.as_slice()) {
                    return Err(VerificationError::Failed);
                }
                let window = log.verify(&stored.commitment, &receipt).map_err(|_| VerificationError::Failed)?;
                (receipt, window, origin)
            }
            None => {
                let bytes = supplied.as_deref().ok_or(VerificationError::Unavailable)?;
                let (receipt, window) = log.verify_proof(&stored.commitment, bytes).map_err(|_| VerificationError::Failed)?;
                (receipt, window, "submitted")
            }
        };
        crate::forecast_verify::check_window(window, &receipt, rule.information_cutoff_unix_secs, cut)?;
        if stored.comparison.is_some() && !t1::valid_window(history.commit_latest_unix_secs,
            window.earliest_unix_secs, window.latest_unix_secs) {
            return Err(VerificationError::Failed);
        }
        let TimeReceiptKind::TransparencyLog { checkpoint_index, inclusion_proof_digest, .. } = receipt.kind else {
            return Err(VerificationError::Failed);
        };
        Ok(BTreeMap::from([
            ("receipt_authentication".into(), JsonValue::string("timing_verified")),
            ("receipt_source".into(), JsonValue::string(origin)),
            ("receipt_policy_digest".into(), JsonValue::string(rule.time_policy.to_hex())),
            ("receipt_proof_digest".into(), JsonValue::string(inclusion_proof_digest.to_hex())),
            ("receipt_checkpoint_size".into(), JsonValue::unsigned(checkpoint_index)),
            ("receipt_earliest_unix_secs".into(), JsonValue::Number(window.earliest_unix_secs.to_string())),
            ("receipt_latest_unix_secs".into(), JsonValue::Number(window.latest_unix_secs.to_string())),
            // Authentication covers the whole uncertainty window. A valid
            // receipt can still overlap the target or belong to a nowcast.
            ("receipt_before_target_start".into(),
                JsonValue::Bool(window.latest_unix_secs < registration.target_start_unix_secs)),
            ("receipt_in_period".into(),
                JsonValue::Bool(window.earliest_unix_secs >= registration.target_start_unix_secs)),
        ]))
    }

    fn frozen_verification_rule(&self, registration: &fpline_forecast::ForecastRegistration)
        -> Result<ForecastResolutionRule, VerificationError> {
        let rule = if registration.comparator_digest().is_some() {
            ForecastResolutionRule::for_registration(registration).map_err(|_| VerificationError::Failed)?
        } else {
            let rule = ForecastResolutionRule::from_registration_binding(&registration.disclosure_search_rule)
                .map_err(|_| VerificationError::Unavailable)?;
            rule.validate(registration).map_err(|_| VerificationError::Failed)?;
            rule
        };
        let inputs = self.anchor_at(&registration.anchor_id).ok_or(VerificationError::Unavailable)?;
        if inputs.record_time.supported().latest().unix_seconds() > rule.information_cutoff_unix_secs {
            return Err(VerificationError::Failed);
        }
        Ok(rule)
    }

    /// Replay and independently verify one committed `CELL-FCST` forecast at a retained history cut.
    /// Used by paired skill evaluation so every candidate, fallback, and reference observation flows
    /// through the same source-access, CAS-prefix, and `ForecastReadVerifier` checks as `forecast.show --verify`.
    pub(crate) fn verify_committed_forecast_at(
        &self,
        session: &VerifiedSession,
        registration_id: &str,
        anchor_id: &str,
        anchor_digest: Digest,
        head: ContextHead,
        cut_earliest_unix_secs: i64,
    ) -> Result<VerifiedForecastScore, VerificationError> {
        let Some(stored) = self.forecasts.get(registration_id).filter(|stored| {
            stored.committed
                && stored.registration.world == session.world
                && (stored.registration.author_principal == session.principal_id
                    || session.roles.contains(&ServiceRoleCap::RepairAdmin))
        }) else {
            return Err(VerificationError::Denied);
        };
        let present = self
            .ledger
            .batches_for(ContextId::CellFcst)
            .iter()
            .take_while(|batch| batch.seq <= head.seq)
            .any(|batch| {
                batch
                    .deltas
                    .iter()
                    .any(|delta| delta.kind == "forecast.commit" && delta.subject == registration_id)
            });
        if !present {
            return Err(VerificationError::Unavailable);
        }
        if self
            .verify_forecast_source_access(session, stored, "forecast.skill")
            .is_err()
        {
            return Err(VerificationError::Denied);
        }
        let history = self
            .forecast_history_at(stored, head)
            .map_err(|_| VerificationError::Unavailable)?
            .ok_or(VerificationError::Unavailable)?;
        self.verify_forecast_history(
            session,
            stored,
            &history,
            anchor_id,
            anchor_digest,
            cut_earliest_unix_secs,
        )
    }

    fn verify_forecast_history(
        &self, session: &VerifiedSession, stored: &StoredForecast, history: &ForecastHistory,
        anchor_id: &str, anchor_digest: Digest, cut_earliest_unix_secs: i64,
    ) -> Result<VerifiedForecastScore, VerificationError> {
        let registration = &stored.registration;
        let rule = self.frozen_verification_rule(registration)?;
        let record = history.original_record.as_ref().ok_or(VerificationError::Unavailable)?;
        let original = history.original.as_ref().ok_or(VerificationError::Unavailable)?;
        let source_digest = forecast_record::retained_observation_source(record).map_err(|_| VerificationError::Failed)?;
        if stored.comparison.is_some() {
            self.verify_log_receipt_at(stored, history, None, cut_earliest_unix_secs)?;
        }
        let disclosure = forecast_record::retained_disclosure_time(record).map_err(|_| VerificationError::Failed)?;
        if disclosure > cut_earliest_unix_secs {
            return Err(VerificationError::Failed);
        }
        let receipt = forecast_record::retained_time_receipt(record, &stored.commitment)
            .map_err(|_| VerificationError::Failed)?;
        let retained = RetainedForecastHistory {
            anchor: anchor_digest, original_resolution: original.resolution_digest,
            effective_tip: history.proof_digest().ok_or(VerificationError::Unavailable)?,
            corrections: history.corrections.iter().map(|entry| entry.correction.clone()).collect(),
        };
        let log = self.forecast_logs.find(&registration.question_id, rule.time_policy);
        if log.is_some_and(|p| p.pinned_at_unix_secs() >= history.commit_earliest_unix_secs
            || !crate::forecast_log::enrolled_before(self, &registration.question_id, rule.time_policy, history.commit_seq)) {
            return Err(VerificationError::Failed);
        }
        let scope = ForecastReadScope {
            session, anchor_id, anchor_digest, cut_earliest_unix_secs,
            registration_id: &stored.commitment.registration_id, rule: &rule, source_digest,
        };
        // An embedding can retain its explicitly installed verifier. The shipped
        // daemon can independently verify owner-configured filing outcomes using
        // fresh guarded authority reads and an enrolled witnessed log policy.
        let filing_owner = if self.forecast_verifier.is_none() {
            if log.is_none() { return Err(VerificationError::Unavailable); }
            Some(self.filing_forecast_verifier(&scope)?)
        } else { None };
        let owner: &dyn ForecastReadVerifier = match self.forecast_verifier.as_deref() {
            Some(owner) => owner,
            None => filing_owner.as_ref().ok_or(VerificationError::Unavailable)?,
        };
        let access = scope.authorize(owner)?;
        verify_retained(access, registration, &stored.commitment, stored.nonce, &receipt, retained, log)
    }

    fn verification_refusal(&self, verb: &str, error: VerificationError) -> ServiceReply {
        let (name, detail) = match error {
            VerificationError::Denied => return self.forecast_not_found(verb),
            VerificationError::Unavailable => ("ForecastVerificationUnavailable",
                "Independent forecast verification is unavailable for this registration and cut."),
            VerificationError::Failed => ("ForecastVerificationFailed",
                "Independent forecast verification could not establish this resolution at the requested cut."),
        };
        self.reply_refusal(verb, 608, name, detail, ExitCode::Authorization, vec![])
    }

    fn forecast_not_found(&self, verb: &str) -> ServiceReply {
        self.reply_refusal(verb, 201, "ForecastNotFound",
            "Unknown or unauthorized forecast registration_id.", ExitCode::DomainLaw, vec![])
    }

    fn forecast_reply_at_cut(&self, mut reply: ServiceReply, anchor: &str) -> ServiceReply {
        if let Some(refusal) = reply.envelope.refusal().cloned() {
            let actions = reply.envelope.next_actions().to_vec();
            reply.envelope = Envelope::from_outcome(
                reply.envelope.verb().to_owned(), Some(anchor.to_owned()), self.mode, Err(refusal),
            ).and_then(|envelope| envelope.with_actions(actions))
                .expect("existing forecast refusal with a retained served anchor");
        }
        reply
    }

    /// An exclusion is a new event, not a new outcome. No branch in this handler
    /// can upgrade a forecast to counted or authenticate caller-supplied evidence.
    pub(super) fn handle_forecast_correction(
        &mut self,
        session: &VerifiedSession,
        args: &BTreeMap<String, JsonValue>,
        idem_key: Option<&str>,
    ) -> ServiceReply {
        let verb = "forecast.resolve";
        if matches!(session.world, WorldId::Sim { .. }) {
            return self.reply_refusal_for(Some(session), Some("CELL-FCST"), verb, 305, "WorldMismatch",
                "Forecast correction requires a Shadow or Live session.", ExitCode::Authorization, vec![]);
        }
        if let Err(error) = self.sessions.require_role(session, ServiceRoleCap::FilingWrite) {
            return self.reply_auth_err(verb, &error);
        }
        let Some(id) = args.get("registration_id").and_then(JsonValue::as_str) else {
            return self.reply_refusal(verb, 201, "MissingRegistrationId",
                "Correction requires registration_id.", ExitCode::Usage, vec![]);
        };
        // Authorize the actual record before reading keys, evidence or outcomes.
        let Some(stored) = self.forecasts.get(id).filter(|stored| stored.committed
            && (stored.registration.author_principal == session.principal_id
                || session.roles.contains(&ServiceRoleCap::RepairAdmin)))
        else {
            return self.forecast_not_found(verb);
        };
        if let Err(reply) = self.verify_forecast_source_access(session, stored, verb) {
            return *reply;
        }
        let allowed = ["registration_id", "correction", "reason", "evidence_locator",
            "evidence_hex", "expect_predecessor", "expect_anchor"];
        if args.keys().any(|key| !allowed.contains(&key.as_str())) {
            return self.reply_refusal(verb, 201, "MixedCorrectionInputs",
                "Correction accepts only registration_id, correction, reason, evidence_locator, evidence_hex, expect_predecessor and optional expect_anchor; outcomes and receipt inputs are immutable.",
                ExitCode::Usage, vec![]);
        }
        let Some(raw_key) = idem_key else {
            return self.reply_refusal(verb, 201, "InvalidIdempotencyKey",
                "Correction requires a canonical --key fpline1:<world>:fc:<scope>:<subject>:<tcoord>:g<generation>.",
                ExitCode::Usage, vec![]);
        };
        let key = match IdempotencyKey::parse(raw_key) {
            Ok(key) if key.family() == "fc" => key,
            _ => return self.reply_refusal(verb, 201, "InvalidIdempotencyKey",
                "Correction requires a canonical fc-family idempotency key.", ExitCode::Usage, vec![]),
        };
        if key.world() != self.sessions.active_world() {
            return self.reply_refusal_for(Some(session), Some("CELL-FCST"), verb, 305, "WorldMismatch",
                "Idempotency key must name the active world.", ExitCode::Authorization, vec![]);
        }
        let scoped_key = scoped_idem_key(self.sessions.active_world(), &session.principal_id, raw_key);
        let request_digest = match request_fingerprint(&session.principal_id, verb, args) {
            Ok(digest) => digest,
            Err(error) => return self.reply_refusal(verb, 201, "InvalidRequestPayload", &error, ExitCode::Usage, vec![]),
        };
        let head = self.ledger.head(ContextId::CellFcst);
        let history = match self.forecast_history_at(stored, head) {
            Ok(Some(history)) => history,
            Ok(None) => return self.forecast_not_found(verb),
            Err(error) => return self.reply_refusal_for(Some(session), Some("CELL-FCST"), verb, 542,
                "ForecastEvidenceUnavailable", &error, ExitCode::Degraded, vec![]),
        };
        // Reconstruct the original typed outcome from verified authority, even
        // after sidecar loss. Replaying an older correction also reports today's
        // effective proof separately from that immutable correction.
        if let Some(entry) = history.corrections.iter().find(|entry| {
            entry.value.get("_idem_key").and_then(JsonValue::as_str) == Some(scoped_key.as_str())
        }) {
            if entry.value.get("_idem_req_digest").and_then(JsonValue::as_str) != Some(request_digest.as_str()) {
                return self.reply_refusal_for(Some(session), Some("CELL-FCST"), verb, 560, "KeyConflict",
                    "Idempotency key already committed with a different forecast correction.", ExitCode::Conflict, vec![]);
            }
            let data = correction_reply_data(entry, &history, true);
            let anchor = match self.current_forecast_anchor() {
                Ok(anchor) => anchor,
                Err(error) => return self.reply_refusal_for(Some(session), Some("CELL-FCST"), verb, 505,
                    "Indeterminate", &error, ExitCode::Indeterminate, vec![]),
            };
            return self.reply_ok(verb, Some(anchor), data, format!("forecast correction replay for {id}"));
        }
        match self.idempotency.check(&scoped_key, &request_digest) {
            IdempotencyDecision::Fresh => {}
            IdempotencyDecision::Conflict { .. } => return self.reply_refusal_for(
                Some(session), Some("CELL-FCST"), verb, 560, "KeyConflict",
                "Idempotency key already belongs to a different committed request.", ExitCode::Conflict, vec![]),
            IdempotencyDecision::Replay(_) => return self.reply_refusal_for(
                Some(session), Some("CELL-FCST"), verb, 505, "Indeterminate",
                "The key's cached outcome has no verified matching correction.", ExitCode::Indeterminate, vec![]),
        }
        if self.ledger.is_degraded(ContextId::CellFcst).is_some() {
            return self.reply_refusal_for(Some(session), Some("CELL-FCST"), verb, 542, "WriterDegraded",
                "Recover CELL-FCST before appending another forecast correction.", ExitCode::Degraded, vec![]);
        }
        let Some(original) = history.original.as_ref() else {
            return self.reply_refusal(verb, 201, "ForecastUnresolved",
                "A correction requires an existing committed resolution.", ExitCode::DomainLaw, vec![]);
        };
        let required = |name: &str| -> Result<&str, String> {
            args.get(name).and_then(JsonValue::as_str).ok_or_else(|| format!("Correction requires string {name}."))
        };
        let parsed = (|| -> Result<_, String> {
            let disposition = forecast_record::exclusion_disposition(required("correction")?, required("reason")?)?;
            let expected_hex = required("expect_predecessor")?;
            let expected = Digest::parse_hex(expected_hex).map_err(|error| error.to_string())?;
            if expected.to_hex() != expected_hex {
                return Err("expect_predecessor must be a canonical lower-case 64-hex proof digest".into());
            }
            let evidence_hex = required("evidence_hex")?;
            if evidence_hex.len() > forecast_record::MAX_CORRECTION_EVIDENCE_BYTES * 2 {
                return Err("correction evidence exceeds 65536 bytes".into());
            }
            let bytes = decode_hex_bytes(evidence_hex).map_err(str::to_owned)?;
            let evidence = forecast_record::correction_evidence(required("evidence_locator")?, &bytes)?;
            Ok((disposition, expected, evidence))
        })();
        let (disposition, expected, evidence) = match parsed {
            Ok(values) => values,
            Err(error) => return self.reply_refusal(verb, 201, "InvalidCorrection",
                &error, ExitCode::Usage, vec![]),
        };
        if history.proof_digest() != Some(expected) {
            return self.reply_refusal_for(Some(session), Some("CELL-FCST"), verb, 561, "StaleAnchor",
                "The forecast proof has changed; read forecast show and submit its current proof_digest.",
                ExitCode::Conflict, vec![]);
        }
        match optional_opt_str_arg(args, "expect_anchor") {
            Ok(Some(id)) if self.anchor_at(&id).is_none_or(|anchor| {
                anchor.contexts.get(&ContextId::CellFcst).copied().unwrap_or(ContextHead::GENESIS) != head
            }) => return self.reply_refusal_for(Some(session), Some("CELL-FCST"), verb, 561, "StaleAnchor",
                "The expected CELL-FCST anchor no longer names the current head.", ExitCode::Conflict, vec![]),
            Err(error) => return self.reply_refusal(verb, 201, "InvalidWitness", error, ExitCode::Usage, vec![]),
            _ => {}
        }
        let evidence_digest = match forecast_record::correction_evidence_digest(&evidence) {
            Ok(digest) => digest,
            Err(error) => return self.reply_refusal(verb, 201, "InvalidCorrection", &error, ExitCode::Usage, vec![]),
        };
        let correction = match history.corrections.last() {
            Some(prior) => prior.correction.append(disposition, evidence_digest),
            None => correct_resolution(original, disposition, evidence_digest),
        };
        let correction = match correction {
            Ok(correction) => correction,
            Err(error) => return self.reply_refusal(verb, 201, "InvalidCorrection",
                &error.to_string(), ExitCode::Usage, vec![]),
        };
        let mut record = forecast_record::correction_record(original, &correction, evidence, &session.principal_id);
        record.insert("_idem_key".into(), JsonValue::string(&scoped_key));
        record.insert("_idem_raw_key".into(), JsonValue::string(raw_key));
        record.insert("_idem_req_digest".into(), JsonValue::string(&request_digest));
        record.insert("_idem_principal".into(), JsonValue::string(&session.principal_id));
        record.insert("_idem_status_ref".into(), JsonValue::string(correction.correction_digest.to_hex()));
        let record = JsonValue::Object(record);
        let bytes = match json::encode(&record) {
            Ok(bytes) => bytes,
            Err(error) => return self.reply_refusal_for(Some(session), Some("CELL-FCST"), verb, 542,
                "EncodeFailed", &error.to_string(), ExitCode::Degraded, vec![]),
        };
        // Observe the trusted local record clock before any durable mutation.
        // It does not authenticate the submitted correction or its publication.
        let record_time = match self.record_time_for_write(session, ContextId::CellFcst, verb) {
            Ok(time) => time,
            Err(reply) => return *reply,
        };
        let manifest = match self.cas.put_bytes(&bytes) {
            Ok((manifest, _)) => manifest,
            Err(error) => return self.reply_refusal_for(Some(session), Some("CELL-FCST"), verb, 542,
                "CasWriteFailed", &error.to_string(), ExitCode::Degraded, vec![]),
        };
        let writer = self.ledger.writer_owner(ContextId::CellFcst).unwrap_or("fplined-CELL-FCST").to_owned();
        let receipt = match self.ledger.append_batch(
            ContextId::CellFcst, format!("batch-fcst-{}", head.seq + 1), &writer, "m0-dev",
            self.stack_lock_digest, DurabilityClass::Durable,
            vec![DeltaRecord {
                subject: id.to_owned(), kind: "forecast.correct".into(), lane: "operator".into(),
                cas_root: Some(manifest.root), refs: Vec::new(), payload: bytes,
            }],
            vec![HeadWitness {
                context: ContextId::CellFcst, subject: "*".into(),
                expected_seq: head.seq, expected_digest: head.digest,
            }],
            Some(record_time),
        ) {
            Ok(receipt) => receipt,
            Err(error) => {
                let (code, title, exit) = match &error {
                    LedgerError::PersistenceFault { .. } => (505, "Indeterminate", ExitCode::Indeterminate),
                    LedgerError::StaleWitness { .. } => (561, "StaleAnchor", ExitCode::Conflict),
                    _ => (542, "WriterDegraded", ExitCode::Degraded),
                };
                return self.reply_refusal_for(Some(session), Some("CELL-FCST"), verb, code, title,
                    &error.to_string(), exit, vec![]);
            }
        };
        let _ = self.supervisor.record_verified_commit(ContextId::CellFcst.as_str(), receipt.seq);
        let entry = RecordedCorrection { value: record, correction, seq: receipt.seq, root: manifest.root };
        let mut history = history;
        history.corrections.push(entry);
        let entry = history.corrections.last().expect("just appended correction");
        let data = correction_reply_data(entry, &history, false);
        self.idempotency.record_committed_in_memory(StoredIdempotencyRecord {
            key: scoped_key, request_digest, origin_principal: session.principal_id.clone(),
            status_ref: entry.correction.correction_digest.to_hex(),
            outcome_json: String::new(),
        });
        let anchor = match self.publish_current_anchor_with_evidence(record_time).and_then(|anchor| {
            self.idempotency.persist().map(|_| anchor)
        }) {
            Ok(anchor) => anchor,
            Err(error) => return self.reply_refusal_for(Some(session), Some("CELL-FCST"), verb, 505, "Indeterminate",
                &format!("Forecast correction committed at CELL-FCST seq {} but publication failed: {error}", receipt.seq),
                ExitCode::Indeterminate, vec![]),
        };
        self.reply_ok(verb, Some(anchor), data, format!("forecast {id} corrected to {}", history.disposition()))
    }

    pub(super) fn current_forecast_anchor(&mut self) -> Result<String, String> {
        let head = self.ledger.head(ContextId::CellFcst);
        if let Some(id) = &self.latest_anchor_id
            && self.anchor_at(id).is_some_and(|anchor| {
                anchor.contexts.get(&ContextId::CellFcst).copied().unwrap_or(ContextHead::GENESIS) == head
            })
        {
            return Ok(id.clone());
        }
        self.publish_current_anchor()
    }
}

fn correction_reply_data(
    entry: &RecordedCorrection,
    history: &ForecastHistory,
    replay: bool,
) -> BTreeMap<String, JsonValue> {
    let mut data = forecast_record::visible_record(&entry.value);
    // The submitted bytes remain available through the authorized history read;
    // the write receipt carries their stable identity and locator.
    data.remove("evidence");
    data.insert("evidence_locator".into(), entry.value.get("evidence")
        .and_then(|evidence| evidence.get("locator")).cloned().unwrap_or(JsonValue::Null));
    data.insert("already_prepared".into(), JsonValue::Bool(replay));
    data.insert("cell_fcst_seq".into(), JsonValue::unsigned(entry.seq));
    data.insert("cas_blake3".into(), JsonValue::string(entry.root.to_hex()));
    data.insert("evidence_cas_blake3".into(), JsonValue::string(entry.root.to_hex()));
    data.insert("proof_digest".into(), history.proof_digest()
        .map_or(JsonValue::Null, |digest| JsonValue::string(digest.to_hex())));
    data.insert("effective_disposition".into(), JsonValue::string(history.disposition()));
    data.insert("receipt_authentication".into(), JsonValue::string("not_verified"));
    data.insert("counted_eligible".into(), JsonValue::Bool(false));
    data
}
