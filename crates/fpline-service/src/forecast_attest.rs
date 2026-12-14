//! Attach the first independently witnessed receipt to a still-open forecast.
use super::*;
use fpline_forecast::{IndependentTimeReceipt, TimeReceiptKind, resolved_score::VerifiedReceiptWindow};

const VERB: &str = "forecast.receipt.record";

impl ServiceNode {
    pub(crate) fn handle_forecast_receipt_record(&mut self, session: &VerifiedSession,
        args: &BTreeMap<String, JsonValue>, idem_key: Option<&str>) -> ServiceReply {
        if matches!(session.world, WorldId::Sim { .. }) {
            return self.reply_refusal(VERB, 305, "WorldMismatch", "Receipt recording requires a Shadow or Live session.", ExitCode::Authorization, vec![]);
        }
        for role in [ServiceRoleCap::FilingWrite, ServiceRoleCap::OperatorRead] {
            if let Err(e) = self.sessions.require_role(session, role) { return self.reply_auth_err(VERB, &e); }
        }
        let Some(id) = args.get("registration_id").and_then(JsonValue::as_str) else {
            return self.reply_refusal(VERB, 201, "MissingRegistrationId", "Supply the registered forecast ID.", ExitCode::Usage, vec![]);
        };
        let Some(stored) = self.forecasts.get(id).filter(|stored| stored.committed
            && stored.registration.world == session.world && (stored.registration.author_principal == session.principal_id
                || session.roles.contains(&ServiceRoleCap::RepairAdmin))) else { return self.forecast_not_found(VERB); };
        if let Err(reply) = self.verify_forecast_source_access(session, stored, VERB) { return *reply; }
        if args.keys().any(|name| !matches!(name.as_str(), "registration_id" | "log_proof_hex" | "expect_anchor")) {
            return self.reply_refusal(VERB, 201, "InvalidReceiptRequest", "Supply the forecast ID, signed log proof, and optional write anchor.", ExitCode::Usage, vec![]);
        }
        let Some(proof_hex) = args.get("log_proof_hex").and_then(JsonValue::as_str)
            .filter(|s| !s.is_empty() && s.len() <= 16_384) else {
            return self.reply_refusal(VERB, 201, "MissingLogProof", "Supply a bounded signed log proof in hexadecimal.", ExitCode::Usage, vec![]);
        };
        let Some((raw_key, key)) = idem_key.and_then(|text| IdempotencyKey::parse(text).ok().map(|key| (text, key)))
            .filter(|(_, key)| key.family() == "fc") else {
            return self.reply_refusal(VERB, 201, "InvalidIdempotencyKey", "Supply a canonical fc-family idempotency key.", ExitCode::Usage, vec![]);
        };
        if key.world() != self.sessions.active_world() {
            return self.reply_refusal(VERB, 305, "WorldMismatch", "The idempotency key names a different world.", ExitCode::Authorization, vec![]);
        }
        let scoped_key = scoped_idem_key(self.sessions.active_world(), &session.principal_id, raw_key);
        let request_digest = match request_fingerprint(&session.principal_id, VERB, args) {
            Ok(digest) => digest, Err(error) => return self.reply_refusal(VERB, 201, "InvalidRequestPayload", &error, ExitCode::Usage, vec![]),
        };
        let head = self.ledger.head(ContextId::CellFcst);
        let history = match self.forecast_history_at(stored, head) {
            Ok(Some(history)) => history, Ok(None) => return self.forecast_not_found(VERB),
            Err(error) => return self.reply_refusal(VERB, 542, "ForecastEvidenceUnavailable", &error, ExitCode::Degraded, vec![]),
        };
        let replay = history.receipt.as_ref();
        if let Some(entry) = replay {
            if entry.value.get("_idem_key").and_then(JsonValue::as_str) != Some(scoped_key.as_str())
                || entry.value.get("_idem_req_digest").and_then(JsonValue::as_str) != Some(request_digest.as_str()) {
                return self.reply_refusal(VERB, 560, "ReceiptConflict", "An immutable receipt is already recorded for this forecast.", ExitCode::Conflict, vec![]);
            }
        } else {
            match self.idempotency.check(&scoped_key, &request_digest) {
                IdempotencyDecision::Fresh => {}
                IdempotencyDecision::Conflict { .. } => return self.reply_refusal(VERB, 560, "KeyConflict",
                    "The key belongs to a different request.", ExitCode::Conflict, vec![]),
                IdempotencyDecision::Replay(_) => return self.reply_refusal(VERB, 505, "Indeterminate",
                    "The key's committed receipt is unavailable.", ExitCode::Indeterminate, vec![]),
            }
            if history.original.is_some() {
                return self.reply_refusal(VERB, 608, "ForecastAlreadyResolved", "A receipt can be attached only to an open forecast.", ExitCode::Authorization, vec![]);
            }
            if self.ledger.is_degraded(ContextId::CellFcst).is_some() {
                return self.reply_refusal(VERB, 542, "WriterDegraded", "Recover CELL-FCST before recording the receipt.", ExitCode::Degraded, vec![]);
            }
            match optional_opt_str_arg(args, "expect_anchor") {
                Ok(Some(anchor)) if self.anchor_at(&anchor).is_none_or(|value|
                    value.contexts.get(&ContextId::CellFcst).copied().unwrap_or(ContextHead::GENESIS) != head) =>
                    return self.reply_refusal(VERB, 561, "StaleAnchor", "The expected forecast head has changed.", ExitCode::Conflict, vec![]),
                Err(error) => return self.reply_refusal(VERB, 201, "InvalidWitness", error, ExitCode::Usage, vec![]),
                _ => {}
            }
        }
        let rule = match self.frozen_verification_rule(&stored.registration) {
            Ok(rule) => rule, Err(error) => return self.verification_refusal(VERB, error),
        };
        let Some(log) = self.forecast_logs.find(&stored.registration.question_id, rule.time_policy)
            .filter(|log| log.pinned_at_unix_secs() < history.commit_earliest_unix_secs
                && crate::forecast_log::enrolled_before(self, &stored.registration.question_id, rule.time_policy, history.commit_seq)) else {
            return self.verification_refusal(VERB, VerificationError::Unavailable);
        };
        let Ok(bytes) = decode_hex_bytes(proof_hex) else { return self.verification_refusal(VERB, VerificationError::Failed); };
        let Ok((receipt, window)) = log.verify_proof(&stored.commitment, &bytes) else {
            return self.verification_refusal(VERB, VerificationError::Failed);
        };
        let time = match self.record_time_for_write(session, ContextId::CellFcst, VERB) {
            Ok(time) => time, Err(reply) => return *reply,
        };
        if let Err(error) = crate::forecast_verify::check_window(window, &receipt, rule.information_cutoff_unix_secs,
            time.supported().earliest().unix_seconds()) { return self.verification_refusal(VERB, error); }
        if stored.comparison.is_some() && !super::t1::valid_window(history.commit_latest_unix_secs,
            window.earliest_unix_secs, window.latest_unix_secs) {
            return self.verification_refusal(VERB, VerificationError::Failed);
        }

        let TimeReceiptKind::TransparencyLog { checkpoint_index, inclusion_proof_digest, .. } = &receipt.kind
            else { return self.verification_refusal(VERB, VerificationError::Failed); };
        if let Some(entry) = replay {
            if forecast_record::retained_time_receipt(&entry.value, &stored.commitment).ok().as_ref() != Some(&receipt) {
                return self.verification_refusal(VERB, VerificationError::Failed);
            }
            let data = receipt_summary(id, &receipt, window, *checkpoint_index, *inclusion_proof_digest, entry.seq, entry.root, true);
            let anchor = match self.current_forecast_anchor() {
                Ok(anchor) => anchor, Err(e) => return self.reply_refusal(VERB, 505, "Indeterminate", &e, ExitCode::Indeterminate, vec![]),
            };
            return self.reply_ok(VERB, Some(anchor), data, format!("forecast {id} receipt replay"));
        }
        let mut record = forecast_record::receipt_fields(&receipt);
        record.extend([
            ("schema".into(), JsonValue::string("fpline.forecast_receipt/1")),
            ("registration_id".into(), JsonValue::string(id)),
            ("commitment_digest".into(), JsonValue::string(receipt.commitment_digest.to_hex())),
            ("creator".into(), JsonValue::string(&session.principal_id)),
            ("_idem_key".into(), JsonValue::string(&scoped_key)),
            ("_idem_raw_key".into(), JsonValue::string(raw_key)),
            ("_idem_principal".into(), JsonValue::string(&session.principal_id)),
            ("_idem_req_digest".into(), JsonValue::string(&request_digest)),
            ("_idem_status_ref".into(), JsonValue::string(inclusion_proof_digest.to_hex())),
        ]);
        let payload = match json::encode_object(&record) {
            Ok(bytes) => bytes, Err(e) => return self.reply_refusal(VERB, 542, "EncodeFailed", &e.to_string(), ExitCode::Degraded, vec![]),
        };
        let root = match self.cas.put_bytes(&payload) {
            Ok((manifest, _)) => manifest.root, Err(e) => return self.reply_refusal(VERB, 542, "CasWriteFailed", &e.to_string(), ExitCode::Degraded, vec![]),
        };
        let writer = self.ledger.writer_owner(ContextId::CellFcst).unwrap_or("fplined-CELL-FCST").to_owned();
        let recorded = match self.ledger.append_batch(ContextId::CellFcst, format!("batch-fcst-{}", head.seq + 1),
            &writer, "m0-dev", self.stack_lock_digest, DurabilityClass::Durable,
            vec![DeltaRecord { subject: id.into(), kind: "forecast.receipt".into(), lane: "operator".into(),
                cas_root: Some(root), refs: vec![], payload }],
            vec![HeadWitness { context: ContextId::CellFcst, subject: "*".into(),
                expected_seq: head.seq, expected_digest: head.digest }], Some(time)) {
            Ok(recorded) => recorded,
            Err(e) => {
                let (code, name, exit) = match &e {
                    LedgerError::PersistenceFault { .. } => (505, "Indeterminate", ExitCode::Indeterminate),
                    LedgerError::StaleWitness { .. } => (561, "StaleAnchor", ExitCode::Conflict),
                    _ => (542, "WriterDegraded", ExitCode::Degraded),
                };
                return self.reply_refusal(VERB, code, name, &e.to_string(), exit, vec![]);
            }
        };
        let _ = self.supervisor.record_verified_commit(ContextId::CellFcst.as_str(), recorded.seq);
        self.idempotency.record_committed_in_memory(StoredIdempotencyRecord {
            key: scoped_key, request_digest, origin_principal: session.principal_id.clone(),
            status_ref: inclusion_proof_digest.to_hex(), outcome_json: String::new(),
        });
        let anchor = match self.publish_current_anchor_with_evidence(time).and_then(|anchor| self.idempotency.persist().map(|_| anchor)) {
            Ok(anchor) => anchor, Err(e) => return self.reply_refusal(VERB, 505, "Indeterminate", &e, ExitCode::Indeterminate, vec![]),
        };
        let data = receipt_summary(id, &receipt, window, *checkpoint_index, *inclusion_proof_digest, recorded.seq, root, false);
        self.reply_ok(VERB, Some(anchor), data, format!("recorded independently witnessed receipt for forecast {id}"))
    }
}

#[allow(clippy::too_many_arguments)]
fn receipt_summary(id: &str, receipt: &IndependentTimeReceipt, window: VerifiedReceiptWindow,
    size: u64, proof_digest: Digest, seq: u64, root: Digest, replay: bool) -> BTreeMap<String, JsonValue> {
    BTreeMap::from([
        ("registration_id".into(), JsonValue::string(id)), ("commitment_digest".into(), JsonValue::string(receipt.commitment_digest.to_hex())),
        ("receipt_authentication".into(), JsonValue::string("timing_verified")), ("receipt_source".into(), JsonValue::string("retained_commitment")),
        ("receipt_policy_digest".into(), JsonValue::string(receipt.trust_anchor_digest.to_hex())),
        ("receipt_proof_digest".into(), JsonValue::string(proof_digest.to_hex())), ("receipt_checkpoint_size".into(), JsonValue::unsigned(size)),
        ("receipt_earliest_unix_secs".into(), JsonValue::Number(window.earliest_unix_secs.to_string())),
        ("receipt_latest_unix_secs".into(), JsonValue::Number(window.latest_unix_secs.to_string())),
        ("counted_eligible".into(), JsonValue::Bool(false)), ("already_prepared".into(), JsonValue::Bool(replay)),
        ("cell_fcst_seq".into(), JsonValue::unsigned(seq)), ("cas_blake3".into(), JsonValue::string(root.to_hex())),
    ])
}
