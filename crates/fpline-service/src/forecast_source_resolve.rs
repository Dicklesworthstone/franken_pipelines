//! Source-derived resolution arguments for the existing durable forecast writer.
//! Only frozen selectors, retained original filings and an already attached
//! independently witnessed receipt can supply the resolving observation.

use std::collections::BTreeMap;

use fpline_core::Digest;
use fpline_envelope::{ExitCode, JsonValue};
use fpline_forecast::{ForecastOutcome, resolved_score::SourceOutcome};
use fpline_ledger::{ContextHead, ContextId, ContextRef};

use crate::{ServiceNode, ServiceReply, VerifiedSession};
use crate::daemon::optional_opt_str_arg;
use crate::forecast_verify::{VerificationError, check_window};

use super::{StoredForecast, forecast_record};

pub(crate) struct SourceForecastResolution {
    pub args: BTreeMap<String, JsonValue>,
    pub source_anchor: String,
    pub source_anchor_digest: Digest,
    pub source_context: ContextRef,
    pub receipt_latest_unix_secs: i64,
}

impl ServiceNode {
    /// Pure request validation runs before correction dispatch or deduplication.
    /// An explicit false retains the existing manual path; a source request has
    /// no surface for replacing an outcome, publication, source or receipt.
    pub(crate) fn forecast_from_source_mode(&self, args: &BTreeMap<String, JsonValue>)
        -> Result<bool, Box<ServiceReply>> {
        let mode = match args.get("from_source") {
            None | Some(JsonValue::Bool(false)) => {
                if args.contains_key("as_of") {
                    return Err(self.forecast_source_invalid("A source as_of cut requires from_source=true."));
                }
                return Ok(false);
            },
            Some(JsonValue::Bool(true)) => true,
            _ => return Err(self.forecast_source_invalid("from_source must be a boolean.")),
        };
        if args.keys().any(|key| !matches!(key.as_str(),
            "registration_id" | "from_source" | "as_of" | "expect_anchor")) {
            return Err(self.forecast_source_invalid(
                "Source resolution accepts registration_id, from_source, optional as_of and expect_anchor. It derives the outcome and disclosure and reuses the retained receipt; overrides and corrections are not accepted.",
            ));
        }
        for key in ["as_of", "expect_anchor"] {
            if args.get(key).is_some_and(|value| !matches!(value, JsonValue::String(value) if !value.is_empty())) {
                return Err(self.forecast_source_invalid("Source resolution anchors must be nonempty retained anchor IDs."));
            }
        }
        Ok(mode)
    }

    fn forecast_source_invalid(&self, message: &str) -> Box<ServiceReply> {
        Box::new(self.reply_refusal("forecast.resolve", 201, "InvalidSourceResolution", message,
            ExitCode::Usage, vec![]))
    }

    /// Prepare actual source operands for the normal append path. The caller
    /// fingerprints the original request, not these derived internal fields.
    pub(crate) fn forecast_source_resolution_args(&self, session: &VerifiedSession,
        stored: &StoredForecast, args: &BTreeMap<String, JsonValue>)
        -> Result<SourceForecastResolution, Box<ServiceReply>> {
        if !self.forecast_from_source_mode(args)? {
            return Err(self.forecast_source_invalid("Source resolution requires from_source=true."));
        }
        if let Some(expected) = args.get("expect_anchor").and_then(JsonValue::as_str) {
            let expected_head = self.anchor_at(expected).map(|anchor|
                anchor.contexts.get(&ContextId::CellFcst).copied().unwrap_or(ContextHead::GENESIS));
            if expected_head != Some(self.ledger.head(ContextId::CellFcst))
                || self.ledger.is_degraded(ContextId::CellFcst).is_some() {
                return Err(Box::new(self.reply_refusal_for(Some(session), Some("CELL-FCST"),
                    "forecast.resolve", 561, "StaleAnchor", "Refresh the CELL-FCST head before preparing this source resolution.",
                    ExitCode::Conflict, vec![])));
            }
        }
        let requested = optional_opt_str_arg(args, "as_of")
            .map_err(|error| self.forecast_source_invalid(error))?;
        let anchor = requested.as_deref().or(self.latest_anchor_id.as_deref())
            .and_then(|id| self.anchor_at(id)).ok_or_else(|| Box::new(self.reply_refusal(
                "forecast.resolve", 201, "UnknownAnchor", "The requested source resolution cut is not retained.",
                ExitCode::DomainLaw, vec![])))?;
        let refused = |error| Box::new(self.forecast_reply_at_cut(
            self.verification_refusal("forecast.resolve", error), &anchor.anchor_id));
        let rule = self.frozen_verification_rule(&stored.registration).map_err(refused)?;
        let head = anchor.contexts.get(&ContextId::CellFcst).copied().unwrap_or(ContextHead::GENESIS);
        let history = self.forecast_history_at(stored, head)
            .map_err(|_| refused(VerificationError::Unavailable))?
            .ok_or_else(|| refused(VerificationError::Unavailable))?;
        let early = history.receipt.as_ref().ok_or_else(|| Box::new(self.forecast_reply_at_cut(
            self.reply_refusal("forecast.resolve", 608, "ForecastReceiptRequired",
                "Record the independently witnessed forecast receipt before resolving from source.",
                ExitCode::Authorization, vec![]), &anchor.anchor_id)))?;
        let log = self.forecast_logs.find(&stored.registration.question_id, rule.time_policy)
            .ok_or_else(|| refused(VerificationError::Unavailable))?;
        if log.pinned_at_unix_secs() >= history.commit_earliest_unix_secs
            || !crate::forecast_log::enrolled_before(self, &stored.registration.question_id,
                rule.time_policy, history.commit_seq) {
            return Err(refused(VerificationError::Failed));
        }
        let receipt = forecast_record::retained_time_receipt(&early.value, &stored.commitment)
            .map_err(|_| refused(VerificationError::Failed))?;
        let window = log.verify(&stored.commitment, &receipt)
            .map_err(|_| refused(VerificationError::Failed))?;
        let cut = anchor.record_time.supported().earliest().unix_seconds();
        check_window(window, &receipt, rule.information_cutoff_unix_secs, cut).map_err(refused)?;
        // The retained legacy score codec uses the receipt's nominal instant.
        // A new source write must not record prospective status where only the
        // witnessed interval is trustworthy. Leave an overlapping case unresolved
        // rather than changing the frozen proof or inventing a sharper instant.
        if !stored.registration.is_nowcast_at_issue
            && window.earliest_unix_secs < stored.registration.target_start_unix_secs
            && window.latest_unix_secs >= stored.registration.target_start_unix_secs {
            return Err(refused(VerificationError::Failed));
        }
        // Only after the receipt's independent signature/window checks do we
        // read the source, under the current disclosure policy and frozen cut.
        let source = self.discover_filing_forecast(session, anchor, &stored.commitment.registration_id, &rule)
            .map_err(refused)?;
        if window.latest_unix_secs >= source.earliest_disclosure_unix_secs
            || source.earliest_disclosure_unix_secs > cut {
            return Err(refused(VerificationError::Failed));
        }
        let SourceOutcome::Observed(ForecastOutcome::Real { space, value }) = source.outcome else {
            return Err(refused(VerificationError::Unavailable));
        };
        if stored.registration.law.quantity_space() != Some(&space) {
            return Err(refused(VerificationError::Failed));
        }
        let source_head = anchor.contexts.get(&ContextId::CellFil).copied()
            .filter(|head| head.seq != 0).ok_or_else(|| refused(VerificationError::Unavailable))?;
        let mut resolved_args = args.clone();
        resolved_args.extend(forecast_record::receipt_fields(&receipt));
        resolved_args.extend([
            ("outcome_value".into(), JsonValue::string(value.get().to_string())),
            ("disclosure_unix_secs".into(), JsonValue::Number(source.earliest_disclosure_unix_secs.to_string())),
            ("disclosure_locator".into(), JsonValue::string(source.disclosure_locator)),
            ("observation_source_digest".into(), JsonValue::string(source.observation_source.to_hex())),
        ]);
        Ok(SourceForecastResolution {
            args: resolved_args, source_anchor: anchor.anchor_id.clone(),
            source_anchor_digest: anchor.digest(),
            source_context: ContextRef { context: ContextId::CellFil, seq: source_head.seq, digest: source_head.digest },
            receipt_latest_unix_secs: window.latest_unix_secs,
        })
    }

    /// The caller has already matched the original key and request fingerprint.
    /// Its expected pre-write anchor is intentionally not checked a second time.
    /// The original retained resolution is reverified against current rights and
    /// installed source/timing policies before disclosing the cached outcome.
    pub(crate) fn verify_forecast_source_resolution_replay(&self, session: &VerifiedSession,
        stored: &StoredForecast) -> Result<String, Box<ServiceReply>> {
        let refused = |error| Box::new(self.verification_refusal("forecast.resolve", error));
        let anchor = self.latest_anchor_id.as_deref().and_then(|id| self.anchor_at(id))
            .ok_or_else(|| refused(VerificationError::Unavailable))?;
        let head = anchor.contexts.get(&ContextId::CellFcst).copied().unwrap_or(ContextHead::GENESIS);
        if head != self.ledger.head(ContextId::CellFcst) {
            return Err(refused(VerificationError::Unavailable));
        }
        let history = self.forecast_history_at(stored, head)
            .map_err(|_| refused(VerificationError::Unavailable))?
            .ok_or_else(|| refused(VerificationError::Unavailable))?;
        self.verify_forecast_history(session, stored, &history, &anchor.anchor_id, anchor.digest(),
            anchor.record_time.supported().earliest().unix_seconds()).map_err(refused)?;
        Ok(anchor.anchor_id.clone())
    }
}
