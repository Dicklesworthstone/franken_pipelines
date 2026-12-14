//! Canonical T-1 filing identity at a retained CELL-DEC cut (§44.4).
use super::*;
use super::super::{forecast_comparators::Comparison, is_cid};
use fpline_forecast::real_lane::{CardKind, comparators::Q4_START};
use fpline_forecast::m0_register::M0_END_CUTOFF_2027_02_26_UTC as DEADLINE;

const REGISTER: &str = "forecast.register";

fn coordinates(cmp: &Comparison) -> Option<(String, &'static str)> {
    use crate::FilingForecastMeasure as Measure;
    let measure = match cmp.prepared.card().kind {
        CardKind::OilPage700Cos => Measure::Page700Cos,
        CardKind::OilPage700Revenue => Measure::Page700Revenue,
        CardKind::OilPage700BarrelMiles => Measure::Page700BarrelMiles,
        CardKind::GasPage520Fuel => Measure::Page520Fuel,
        CardKind::GasPage520FiledLauf => Measure::Page520FiledLauf,
    };
    let (page, line) = measure.fixed_line()?;
    let period = if cmp.prepared.target_start() == Q4_START { "Q2026Q4" } else { "FY2026" };
    Some((format!("p{page}.line{line}"), period))
}

pub(super) fn valid_window(commit_latest: i64, earliest: i64, latest: i64) -> bool {
    commit_latest <= earliest && latest < DEADLINE
}

impl ServiceNode {
    /// Independent, read-only review. The submitted packet supplies no
    /// authority, trust anchor, inclusion proof, clock or eligibility decision.
    pub(crate) fn audit_retained_t1(&self, session: &VerifiedSession,
        args: &BTreeMap<String, JsonValue>) -> ServiceReply {
        const VERB: &str = "gate.run";
        const STAGE: &str = "GATE-CORE-12/M0/internal";
        if let Err(error) = self.sessions.require_role(session, ServiceRoleCap::RepairAdmin) {
            return self.reply_auth_err(VERB, &error);
        }
        let refused = || self.reply_refusal(VERB, 608, "UnverifiedReceipt",
            "Cannot authenticate a complete independent T-1 opening at the requested cut.",
            ExitCode::Authorization, vec![]);
        let Some(cut) = args.get("cut_anchor_id").and_then(JsonValue::as_str)
            .and_then(|id| self.anchor_at(id)) else { return refused(); };
        let Some(JsonValue::Array(rows)) = args.get("items") else { return refused(); };
        if !fpline_registry::canonical::CanonicalGates::embedded().stages().iter().any(|s|
            s.stage == STAGE && s.acceptance_class == "pass" && s.producer == "BD-095")
            || args.len() != 3 || args.get("gate_id").and_then(JsonValue::as_str) != Some(STAGE)
            || rows.is_empty() { return refused(); }
        let mut submitted = BTreeMap::new();
        for row in rows {
            let Some(id) = row.get("registration_id").and_then(JsonValue::as_str) else { return refused(); };
            if submitted.insert(id, row).is_some() { return refused(); }
        }
        // Enumerate the authoritative prefix in ledger order, not the packet
        // or today's vault. Omitted, extra and duplicate openings all fail.
        let head = cut.contexts.get(&ContextId::CellFcst).copied().unwrap_or(ContextHead::GENESIS);
        let mut hash = fpline_core::hash::Hasher::new_derive_key("fpline.core12.t1.openings.v1");
        hash.update(cut.digest().as_bytes());
        for batch in self.ledger.batches_for(ContextId::CellFcst).iter().take_while(|b| b.seq <= head.seq) {
            for delta in batch.deltas.iter().filter(|d| d.kind == "forecast.commit") {
                let Some(stored) = self.forecasts.get(&delta.subject).filter(|row|
                    row.committed && row.registration.world == session.world) else { return refused(); };
                if stored.registration.comparator_digest().is_none() { continue; }
                let Some(packet) = submitted.remove(delta.subject.as_str()) else { return refused(); };
                let Some(expected) = self.retained_t1_opening(session, cut, head, stored, packet) else {
                    return refused();
                };
                if packet != &expected { return refused(); }
                let Ok(bytes) = json::encode(&expected) else { return refused(); };
                hash.update(fpline_core::hash::hash(&bytes).as_bytes());
            }
        }
        if !submitted.is_empty() { return refused(); }
        self.reply_ok(VERB, Some(cut.anchor_id.clone()), BTreeMap::from([
            ("gate_id".into(), JsonValue::string(STAGE)),
            ("scope".into(), JsonValue::string("retained_t1_receipts")),
            ("manifest_digest".into(), JsonValue::string(hash.finalize().to_hex())),
            ("verified_external_receipts".into(), JsonValue::unsigned(rows.len() as u64)),
            ("counted".into(), JsonValue::unsigned(0)),
            ("qualification".into(), JsonValue::string("withheld")),
        ]), format!("authenticated {} retained T-1 receipts, zero skill credit", rows.len()))
    }

    fn retained_t1_opening(&self, session: &VerifiedSession, cut: &fpline_ledger::Anchor,
        head: ContextHead, stored: &StoredForecast, packet: &JsonValue) -> Option<JsonValue> {
        let reg = &stored.registration;
        let author = &reg.author_principal;
        if author == &session.principal_id || author != &stored.registrar_principal
            || !reg.is_nowcast_at_issue { return None; }
        self.verify_forecast_source_access(session, stored, "gate.run").ok()?;
        let cmp = stored.comparison.as_ref()?;
        let input = self.anchor_at(&reg.anchor_id)?;
        let roster = input.contexts.get(&ContextId::CellDec).copied().unwrap_or(ContextHead::GENESIS);
        let raw = packet.get("registration_key")?.as_str()?;
        let key = IdempotencyKey::parse(raw).ok()?;
        if key.generation() != 0 || !self.matches_t1_at(cmp, &key, roster).ok()? { return None; }
        let history = self.forecast_history_at(stored, head).ok()??;
        let receipt = history.receipt.as_ref()?;
        let read_time = cut.record_time.supported().earliest().unix_seconds();
        let verified = self.verify_log_receipt_at(stored, &history, None, read_time).ok()?;
        if history.original.is_some() {
            let score = self.verify_forecast_history(session, stored, &history, &cut.anchor_id, cut.digest(), read_time).ok()?;
            if !matches!(score.effective_disposition(), ResolutionDisposition::Nowcast) { return None; }
        }
        let id = &stored.commitment.registration_id;
        let committed = |k: &str| history.commit_record.get(k).and_then(JsonValue::as_str);
        if committed("_idem_key")? != scoped_idem_key(&session.world, author, raw)
            || committed("_idem_principal")? != author || committed("_idem_status_ref")? != id {
            return None;
        }
        Some(JsonValue::Object(BTreeMap::from([
            ("registration_id".into(), JsonValue::string(id)),
            ("registration_key".into(), JsonValue::string(raw)),
            ("request_digest".into(), JsonValue::string(committed("_idem_req_digest")?)),
            ("input_anchor".into(), JsonValue::string(&reg.anchor_id)),
            ("cut_anchor_id".into(), JsonValue::string(&cut.anchor_id)),
            ("commitment_digest".into(), JsonValue::string(stored.commitment.commitment_digest.to_hex())),
            ("receipt_cas_blake3".into(), JsonValue::string(receipt.root.to_hex())),
            ("receipt_policy_digest".into(), verified.get("receipt_policy_digest")?.clone()),
            ("receipt_proof_digest".into(), verified.get("receipt_proof_digest")?.clone()),
        ])))
    }

    fn no_filing_claim(&self) -> Box<ServiceReply> {
        Box::new(self.reply_refusal(REGISTER, 201, "NoClaimInDomain",
            "Supply the original respondent and the canonical filing key for this card.",
            ExitCode::DomainLaw, vec![]))
    }

    // Check identity even on a dedup hit. Other mutations at the same key
    // remain KeyConflict, including changes to the comparator or vintage.
    pub(in crate::domain_verbs) fn check_t1_identity(
        &self, session: &VerifiedSession, args: &BTreeMap<String, JsonValue>, scoped_key: Option<&str>,
    ) -> Result<(), Box<ServiceReply>> {
        let status = scoped_key.and_then(|key| self.idempotency.status_ref(key));
        let prior = status.and_then(|id| self.forecasts.get(id))
            .filter(|row| row.committed && row.comparison.is_some());
        if prior.is_none() && !args.contains_key("cards") && !args.contains_key("baseline") {
            // Stripping the comparison from an issued request must not open
            // the same question as a second, unbound registration.
            if status.is_none() && let Some(question) = args.get("question_id").and_then(JsonValue::as_str)
                && self.forecasts.values().any(|row| row.committed && row.comparison.is_some()
                    && row.registrar_principal == session.principal_id
                    && row.registration.question_id == question
                    && args.get("respondent_id").and_then(JsonValue::as_str) == Some(&row.registration.respondent_id)
                    && args.get("target_start_unix_secs").and_then(super::super::json_u64)
                        == u64::try_from(row.registration.target_start_unix_secs).ok()) {
                return Err(self.no_filing_claim());
            }
            return Ok(());
        }
        let cid = args.get("respondent_id").and_then(JsonValue::as_str)
            .filter(|s| is_cid(s)).ok_or_else(|| self.no_filing_claim())?;
        if scoped_key.is_none() || prior.is_some_and(|row| row.registration.respondent_id != cid)
            || matches!(args.get("cards"), Some(JsonValue::Array(cards)) if cards.iter().any(|card|
                card.get("internal_cid").and_then(JsonValue::as_str) != Some(cid))) {
            return Err(self.no_filing_claim());
        }
        Ok(())
    }

    fn matches_t1_at(&self, cmp: &Comparison, key: &IdempotencyKey, cut: ContextHead) -> Result<bool, String> {
        let cid = &cmp.prepared.card().internal_cid;
        let slot = self.replay_sys_slots_at(cut)?.filing_slot(cid).map_err(|e| format!("{e:?}"))?;
        let (subject, period) = coordinates(cmp).ok_or("unknown filing line")?;
        Ok(key.world() == self.sessions.active_world() && key.family() == "fc"
            && key.subject() == subject && key.time_coordinate() == period
            && key.matches_filing_scope(cid, slot.map(|s| s.as_str())))
    }

    pub(in crate::domain_verbs) fn check_new_t1(
        &self, session: &VerifiedSession, args: &BTreeMap<String, JsonValue>,
        raw: Option<&str>, cmp: &Comparison,
    ) -> Result<(), Box<ServiceReply>> {
        let key = raw.and_then(|text| IdempotencyKey::parse(text).ok())
            .ok_or_else(|| self.no_filing_claim())?;
        let card = cmp.prepared.card();
        let anchor = self.anchor_at(&card.anchor_id).ok_or_else(|| self.no_filing_claim())?;
        let frozen = anchor.contexts.get(&ContextId::CellDec).copied().unwrap_or(ContextHead::GENESIS);
        if self.ledger.is_degraded(ContextId::CellDec).is_some() {
            return Err(Box::new(self.reply_refusal(REGISTER, 542, "ForecastEvidenceUnavailable",
                "Recover the filing roster before registering a T-1 card.", ExitCode::Degraded, vec![])));
        }
        let current = self.ledger.head(ContextId::CellDec);
        for head in std::iter::once(frozen).chain((current != frozen).then_some(current)) {
            if !self.matches_t1_at(cmp, &key, head).map_err(|_| Box::new(self.reply_refusal(
                REGISTER, 542, "ForecastEvidenceUnavailable", "Cannot verify the retained filing roster.",
                ExitCode::Degraded, vec![])))? {
                return Err(self.no_filing_claim());
            }
        }
        let witness = optional_opt_str_arg(args, "expect_anchor").map_err(|_| self.no_filing_claim())?;
        if key.generation() != 0 || witness.is_some_and(|id| self.anchor_at(&id).is_none_or(|a|
            a.contexts.get(&ContextId::CellFcst).copied().unwrap_or(ContextHead::GENESIS)
                != self.ledger.head(ContextId::CellFcst))) {
            return Err(Box::new(self.reply_refusal(REGISTER, 561, "StaleAnchor",
                "Use generation zero and a current forecast head for a new T-1 card.", ExitCode::Conflict, vec![])));
        }
        // A later slot reassignment cannot reopen an already issued question
        // under another key. Exact retries have already taken the replay path.
        if self.forecasts.values().any(|row| row.committed && row.registrar_principal == session.principal_id
            && row.registration.respondent_id == card.internal_cid
            && row.comparison.as_ref().is_some_and(|other|
                other.prepared.card().kind == card.kind && other.prepared.target_start() == cmp.prepared.target_start())) {
            return Err(self.no_filing_claim());
        }
        Ok(())
    }

    pub(in crate::domain_verbs) fn check_t1_policy(
        &self, question: &str, policy: Digest, earliest: i64, latest: i64,
    ) -> Result<(), Box<ServiceReply>> {
        let next = self.ledger.head(ContextId::CellFcst).seq.saturating_add(1);
        if latest >= DEADLINE || !self.forecast_logs.find(question, policy)
            .is_some_and(|log| log.pinned_at_unix_secs() < earliest
                && crate::forecast_log::enrolled_before(self, question, policy, next)) {
            return Err(Box::new(self.reply_refusal(REGISTER, 608, "ForecastTimePolicyUnavailable",
                "T-1 requires a previously enrolled witness policy and a commit before the M0 deadline.",
                ExitCode::Authorization, vec![])));
        }
        Ok(())
    }
}
