//! BD-110 `CELL-MEAS` (measurement vintages, PPAs, period closes) and `CELL-EP`
//! (sealed episode bundle roots & scorer receipts) service hosting, projection
//! wiring, and obligation hooks inside `fplined`.

use std::collections::BTreeMap;

use fpline_automata::{ObligationKind, ObligationTransition};
use fpline_core::Digest;
use fpline_core::hash::hash;
use fpline_envelope::{ExitCode, JsonValue, json};
use fpline_formats::QtyParts;
use fpline_formats::trench_m1::{
    CloseComponentStatus, EpisodeRootPublication, MeasVintageDelta, PeriodCloseDelta,
};
use fpline_ledger::{ContextId, DeltaRecord, HeadWitness, LedgerBatch, LedgerError};
use fpline_object::RawProvenance;
use fpline_projection::delta_codec::{
    decode_episode_root_delta_payload, decode_meas_vintage_delta_payload,
    decode_period_close_delta_payload,
};
use fpline_projection::{
    EpisodeLeaderboardQuery, MeasVintageQuery, ProjectionBatch, ProjectionCut, ProjectionError,
    ProjectionEvent,
};
use fpline_runtime::storage::DurabilityClass;
use fpline_time::TimeEvidence;

use crate::daemon::{
    ServiceNode, ServiceReply, hex_bytes, optional_bool_arg, optional_opt_str_arg,
    optional_str_arg,
};
use crate::session::{CallerSurface, ServiceRoleCap, VerifiedSession};

/// The CAS evidence must match the exact measurement carried by the ledger.
pub(crate) fn meter_evidence(
    claim_id: &str, point_id: &str, gas_day: &str, vintage: u32, qty: &QtyParts,
) -> Vec<u8> {
    format!(
        "fpline.meas.evidence/1|claim={claim_id}|point={point_id}|day={gas_day}|v={vintage}|qty={}e-{}:{}:{}",
        qty.mantissa, qty.scale, qty.kind, qty.basis
    ).into_bytes()
}

pub(crate) const PROJECTED_CONTEXTS: [ContextId; 3] = [
    ContextId::CellFil,
    ContextId::CellMeas,
    ContextId::CellEp,
];

fn meas_integrity(ctx: ContextId, seq: u64, reason: &str) -> ProjectionError {
    ProjectionError::CutIntegrityViolation {
        detail: format!("{} seq {seq}: {reason}", ctx.as_str()),
    }
}

fn optional_u8_arg(
    args: &BTreeMap<String, JsonValue>,
    key: &str,
    default: u8,
) -> Result<u8, &'static str> {
    match args.get(key) {
        None | Some(JsonValue::Null) => Ok(default),
        Some(v) => json_u64_val(v)
            .and_then(|n| u8::try_from(n).ok())
            .ok_or("expected integer u8"),
    }
}

fn optional_u32_arg(
    args: &BTreeMap<String, JsonValue>,
    key: &str,
    default: u32,
) -> Result<u32, &'static str> {
    match args.get(key) {
        None | Some(JsonValue::Null) => Ok(default),
        Some(v) => json_u64_val(v)
            .and_then(|n| u32::try_from(n).ok())
            .ok_or("expected integer u32"),
    }
}

fn optional_i128_str_arg(
    args: &BTreeMap<String, JsonValue>,
    key: &str,
    default: i128,
) -> Result<i128, &'static str> {
    match args.get(key) {
        None | Some(JsonValue::Null) => Ok(default),
        Some(JsonValue::String(s)) => s.parse::<i128>().map_err(|_| "expected integer string"),
        _ => Err("expected integer string"),
    }
}

fn json_u64_val(v: &JsonValue) -> Option<u64> {
    match v {
        JsonValue::Number(s) => s.parse::<u64>().ok(),
        _ => None,
    }
}

impl ServiceNode {
    /// Collect all projected context heads `(CELL-FIL, CELL-MEAS, CELL-EP)` with `seq > 0`
    /// from an authoritative `Anchor`. When `CELL-MEAS` and `CELL-EP` are at genesis (seq 0),
    /// this produces the exact same `BTreeMap` as M0 `CELL-FIL`-only cuts.
    pub(crate) fn projected_heads_from_anchor(
        anchor: &fpline_ledger::Anchor,
    ) -> BTreeMap<String, u64> {
        let mut heads = BTreeMap::new();
        for ctx in PROJECTED_CONTEXTS {
            let seq = anchor.contexts.get(&ctx).map_or(0, |h| h.seq);
            if seq > 0 {
                heads.insert(ctx.as_str().to_owned(), seq);
            }
        }
        heads
    }

    /// Collect authoritative `(seq, batch_digest)` high-water marks across all projected contexts.
    #[allow(clippy::type_complexity)]
    pub(crate) fn projected_ledger_hwms(&self) -> (BTreeMap<String, (u64, [u8; 32])>, BTreeMap<String, u64>) {
        let mut expected_hwms = BTreeMap::new();
        let mut cut_heads = BTreeMap::new();
        for ctx in PROJECTED_CONTEXTS {
            let head = self.ledger.head(ctx);
            if head.seq > 0 {
                expected_hwms.insert(ctx.as_str().to_owned(), (head.seq, *head.digest.as_bytes()));
                cut_heads.insert(ctx.as_str().to_owned(), head.seq);
            }
        }
        (expected_hwms, cut_heads)
    }

    /// Project a committed `CELL-MEAS` batch after verifying every cited CAS root.
    fn project_meas_batch(
        cas: &fpline_object::CasStore,
        batch: &LedgerBatch,
    ) -> Result<ProjectionBatch, ProjectionError> {
        if batch.context != ContextId::CellMeas {
            return Err(meas_integrity(
                batch.context,
                batch.seq,
                "unexpected context for CELL-MEAS projector",
            ));
        }
        let mut events = Vec::new();
        for delta in &batch.deltas {
            if let Some(root) = delta.cas_root {
                cas.get_verified(root).map_err(|e| {
                    meas_integrity(
                        ContextId::CellMeas,
                        batch.seq,
                        &format!("CAS source verification failed: {e}"),
                    )
                })?;
            }
            if delta.kind.starts_with("meas.vintage") {
                let row = decode_meas_vintage_delta_payload(
                    batch.seq,
                    delta.cas_root,
                    &delta.payload,
                )
                .ok_or_else(|| {
                    meas_integrity(
                        ContextId::CellMeas,
                        batch.seq,
                        "undecodable meas.vintage delta",
                    )
                })?;
                events.push(ProjectionEvent::UpsertMeasVintage(row));
            } else if delta.kind.starts_with("meas.close") {
                let row = decode_period_close_delta_payload(
                    batch.seq,
                    delta.cas_root,
                    &delta.payload,
                )
                .ok_or_else(|| {
                    meas_integrity(
                        ContextId::CellMeas,
                        batch.seq,
                        "undecodable meas.close delta",
                    )
                })?;
                events.push(ProjectionEvent::UpsertPeriodClose(row));
            }
        }
        Ok(ProjectionBatch {
            context: ContextId::CellMeas.as_str().to_owned(),
            seq: batch.seq,
            batch_digest: *batch.digest().as_bytes(),
            events,
        })
    }

    /// Project a committed `CELL-EP` batch after verifying every cited CAS episode bundle root
    /// (guaranteeing an accepted scorer receipt never points to a missing reachable chunk).
    fn project_ep_batch(
        cas: &fpline_object::CasStore,
        batch: &LedgerBatch,
    ) -> Result<ProjectionBatch, ProjectionError> {
        if batch.context != ContextId::CellEp {
            return Err(meas_integrity(
                batch.context,
                batch.seq,
                "unexpected context for CELL-EP projector",
            ));
        }
        let mut events = Vec::new();
        for delta in &batch.deltas {
            if delta.kind.starts_with("ep.root") {
                let root = delta.cas_root.ok_or_else(|| {
                    meas_integrity(
                        ContextId::CellEp,
                        batch.seq,
                        "committed ep.root missing CAS bundle root",
                    )
                })?;
                cas.get_verified(root).map_err(|e| {
                    meas_integrity(
                        ContextId::CellEp,
                        batch.seq,
                        &format!("missing or corrupt CAS episode bundle root: {e}"),
                    )
                })?;
                let row = decode_episode_root_delta_payload(
                    batch.seq,
                    delta.cas_root,
                    &delta.payload,
                )
                .ok_or_else(|| {
                    meas_integrity(ContextId::CellEp, batch.seq, "undecodable ep.root delta")
                })?;
                events.push(ProjectionEvent::UpsertEpisodeRoot(row));
            }
        }
        Ok(ProjectionBatch {
            context: ContextId::CellEp.as_str().to_owned(),
            seq: batch.seq,
            batch_digest: *batch.digest().as_bytes(),
            events,
        })
    }

    /// Project any batch belonging to `CELL-FIL`, `CELL-MEAS`, or `CELL-EP`.
    pub(crate) fn project_context_batch(
        &self,
        batch: &LedgerBatch,
    ) -> Result<ProjectionBatch, ProjectionError> {
        Self::project_context_from(&self.cas, batch)
    }

    pub(crate) fn project_context_from(
        cas: &fpline_object::CasStore,
        batch: &LedgerBatch,
    ) -> Result<ProjectionBatch, ProjectionError> {
        match batch.context {
            ContextId::CellFil => Self::project_filing_from(cas, batch),
            ContextId::CellMeas => Self::project_meas_batch(cas, batch),
            ContextId::CellEp => Self::project_ep_batch(cas, batch),
            other => Err(meas_integrity(other, batch.seq, "non-projected context")),
        }
    }

    /// Commit a vintaged `CELL-MEAS` measurement or PPA (`v + 1`, never mutating `v`).
    pub(crate) fn handle_meas_vintage_commit(
        &mut self,
        session: &VerifiedSession,
        args: &BTreeMap<String, JsonValue>,
        idem_key: Option<&str>,
    ) -> ServiceReply {
        const VERB: &str = "meas.vintage.commit";
        #[cfg(feature = "m1")]
        if args.contains_key("ppa_ref") {
            return self.adopt_ppa(session, args, idem_key);
        }
        #[cfg(feature = "m1")]
        if matches!(self.sessions.active_world(), fpline_core::WorldId::Sim { .. })
            && let Err(e) = self.sessions.require_role(session, ServiceRoleCap::MeasurementAuthority)
        {
            return self.reply_auth_err(VERB, &e);
        }
        if let Err(e) = self.sessions.require_role(session, ServiceRoleCap::FilingWrite) {
            return self.reply_auth_err(VERB, &e);
        }
        let Some(point_id) = args
            .get("point_id")
            .and_then(JsonValue::as_str)
            .filter(|s| !s.trim().is_empty())
        else {
            return self.reply_refusal(VERB, 201, "MissingPointId", "point_id is required.", ExitCode::Usage, vec![]);
        };
        let Some(gas_day) = args
            .get("gas_day")
            .and_then(JsonValue::as_str)
            .filter(|s| !s.trim().is_empty())
        else {
            return self.reply_refusal(VERB, 201, "MissingGasDay", "gas_day (YYYY-MM-DD) is required.", ExitCode::Usage, vec![]);
        };
        let Some(vintage_u64) = args.get("vintage").and_then(json_u64_val) else {
            return self.reply_refusal(VERB, 201, "MissingVintage", "vintage (u32) is required.", ExitCode::Usage, vec![]);
        };
        let Ok(vintage) = u32::try_from(vintage_u64) else {
            return self.reply_refusal(VERB, 201, "InvalidVintage", "vintage exceeds u32.", ExitCode::Usage, vec![]);
        };
        let Some(qty_mantissa) = args
            .get("qty_mantissa")
            .and_then(JsonValue::as_str)
            .and_then(|s| s.parse::<i128>().ok())
        else {
            return self.reply_refusal(VERB, 201, "InvalidQty", "qty_mantissa must be an integer string.", ExitCode::Usage, vec![]);
        };
        let qty_scale = match optional_u8_arg(args, "qty_scale", 2) {
            Ok(s) => s,
            Err(m) => return self.reply_refusal(VERB, 201, "InvalidQtyScale", m, ExitCode::Usage, vec![]),
        };
        let qty_unit = match optional_str_arg(args, "qty_unit", "Dth") {
            Ok(s) => s,
            Err(m) => return self.reply_refusal(VERB, 201, "InvalidUnit", m, ExitCode::Usage, vec![]),
        };
        let qty_basis = match optional_str_arg(args, "qty_basis", "dry_60F_14.73psia") {
            Ok(s) => s,
            Err(m) => return self.reply_refusal(VERB, 201, "InvalidBasis", m, ExitCode::Usage, vec![]),
        };
        let default_claim_id = format!(
            "clm_meas_{}_{}_v{vintage}",
            point_id,
            gas_day.replace('-', "")
        );
        let claim_id = match optional_opt_str_arg(args, "claim_id") {
            Ok(Some(s)) => s,
            Ok(None) => default_claim_id,
            Err(m) => return self.reply_refusal(VERB, 201, "InvalidClaimId", m, ExitCode::Usage, vec![]),
        };
        let correction_reason = match optional_opt_str_arg(args, "correction_reason") {
            Ok(v) => v,
            Err(m) => return self.reply_refusal(VERB, 201, "InvalidReason", m, ExitCode::Usage, vec![]),
        };
        let writer_principal = match optional_opt_str_arg(args, "writer_principal") {
            Ok(Some(w)) => w,
            Ok(None) => {
                if session.surface == CallerSurface::Agent {
                    format!("agent:{}", session.principal_id)
                } else {
                    "fplined-CELL-MEAS".to_owned()
                }
            }
            Err(m) => return self.reply_refusal(VERB, 201, "InvalidWriter", m, ExitCode::Usage, vec![]),
        };

        // Ensure canonical single-writer scope is registered before write (INV-SUB-08).
        self.ledger
            .register_writer(ContextId::CellMeas, "fplined-CELL-MEAS");

        // Optional witness check against an explicit prior vintage or seq/digest.
        let mut witnesses = Vec::new();
        if let Some(ws) = args.get("witness_seq").and_then(json_u64_val) {
            let Some(wd) = args
                .get("witness_digest")
                .and_then(JsonValue::as_str)
                .and_then(|h| Digest::parse_hex(h).ok())
            else {
                return self.reply_refusal(VERB, 201, "InvalidWitness", "witness_seq requires 64-hex witness_digest.", ExitCode::Usage, vec![]);
            };
            let w_subj = args
                .get("witness_subject")
                .and_then(JsonValue::as_str)
                .map(ToOwned::to_owned)
                .unwrap_or_else(|| {
                    format!(
                        "meas:{point_id}:{gas_day}:v{}",
                        vintage.saturating_sub(1)
                    )
                });
            witnesses.push(HeadWitness {
                context: ContextId::CellMeas,
                subject: w_subj,
                expected_seq: ws,
                expected_digest: wd,
            });
        }

        let record_time = match self.record_time_for_write(session, ContextId::CellMeas, VERB) {
            Ok(t) => t,
            Err(r) => return *r,
        };

        // Stage raw measurement evidence durably in CAS (OB-SEAL root-last).
        let quantity = QtyParts {
            mantissa: qty_mantissa, scale: qty_scale, kind: qty_unit.to_owned(),
            basis: qty_basis.to_owned(), source_scale: qty_scale,
            reporting_scale: qty_scale, currency: None,
        };
        let raw_evidence = meter_evidence(&claim_id, point_id, gas_day, vintage, &quantity);
        let prov = RawProvenance {
            source_key: format!("meas:{point_id}"),
            parser_id: "fpline-meas-writer".into(),
            parser_version: "1.0.0".into(),
            locator: format!("fpline://meas/{point_id}/{gas_day}/v{vintage}"),
            retrieved_at_utc: format!("unix:{}", record_time.observed_at().unix_seconds()),
        };
        let cas_root = match self.cas.put_raw_object(&raw_evidence, prov) {
            Ok(rcpt) => rcpt.root,
            Err(e) => {
                return self.reply_refusal_for(
                    Some(session),
                    Some("CELL-MEAS"),
                    VERB,
                    542,
                    "CasWriteFailed",
                    &e.to_string(),
                    ExitCode::Degraded,
                    vec![],
                );
            }
        };

        let delta_struct = MeasVintageDelta {
            claim_id: claim_id.clone(),
            point_id: point_id.to_owned(),
            gas_day: gas_day.to_owned(),
            vintage,
            supersedes_vintage: vintage.checked_sub(1),
            quantity,
            heating_value: None,
            source_cas_digest: cas_root,
            correction_reason,
        };
        let payload = match delta_struct.encode() {
            Ok(b) => b,
            Err(e) => {
                return self.reply_refusal(
                    VERB,
                    201,
                    "InvalidMeasDelta",
                    &e.to_string(),
                    ExitCode::Usage,
                    vec![],
                );
            }
        };
        let delta = DeltaRecord {
            subject: delta_struct.vintage_subject(),
            kind: "meas.vintage.v2".into(),
            lane: "operator".into(),
            cas_root: Some(cas_root),
            refs: vec![],
            payload,
        };

        #[cfg(feature = "m1")]
        if matches!(self.sessions.active_world(), fpline_core::WorldId::Sim { .. }) {
            return self.stage_measurement(session, delta_struct, delta, witnesses, &writer_principal);
        }
        let batch_id = idem_key
            .map(ToOwned::to_owned)
            .unwrap_or_else(|| format!("meas-{claim_id}-seq{}", self.ledger.head(ContextId::CellMeas).seq + 1));

        let receipt = match self.ledger.append_batch(
            ContextId::CellMeas,
            batch_id,
            writer_principal,
            "m1-dev",
            self.stack_lock_digest,
            DurabilityClass::Durable,
            vec![delta],
            witnesses,
            Some(record_time),
        ) {
            Ok(r) => r,
            Err(err) => return self.reply_ledger_error(session, ContextId::CellMeas, VERB, err),
        };
        let _ = self.supervisor.record_verified_commit("CELL-MEAS", receipt.seq);

        let Some(committed_batch) = self.ledger.batches_for(ContextId::CellMeas).last().cloned() else {
            return self.reply_refusal(VERB, 542, "WriterDegraded", "missing committed CELL-MEAS batch", ExitCode::Degraded, vec![]);
        };
        let proj_batch = match Self::project_meas_batch(&self.cas, &committed_batch) {
            Ok(b) => b,
            Err(e) => {
                self.projection.begin_rebuild(e.to_string());
                return self.reply_refusal(VERB, 541, "ProjectionRebuilding", &e.to_string(), ExitCode::Degraded, vec![]);
            }
        };
        if let Err(e) = self.projection.apply_batch(&proj_batch) {
            self.projection.begin_rebuild(e.to_string());
            return self.reply_refusal(VERB, 541, "ProjectionRebuilding", &e.to_string(), ExitCode::Degraded, vec![]);
        }
        let anchor_id = match self.publish_current_anchor_with_evidence(record_time) {
            Ok(a) => a,
            Err(e) => return self.reply_refusal(VERB, 505, "Indeterminate", &e, ExitCode::Indeterminate, vec![]),
        };
        let cut = ProjectionCut::from_heads(anchor_id.clone(), self.projection.high_water_marks());
        let proj_digest = match self.projection.seal_cut(cut) {
            Ok(d) => d,
            Err(e) => {
                self.projection.begin_rebuild(e.to_string());
                return self.reply_refusal(VERB, 541, "ProjectionRebuilding", &e.to_string(), ExitCode::Degraded, vec![]);
            }
        };
        let proj_dir = self.data_dir.join("projection");
        let _ = std::fs::create_dir_all(&proj_dir);
        let _ = self.projection.persist_warm_checkpoint(&proj_dir, "snapshot.fproj");

        let data = BTreeMap::from([
            ("context".into(), JsonValue::string("CELL-MEAS")),
            ("claim_id".into(), JsonValue::string(&claim_id)),
            ("point_id".into(), JsonValue::string(point_id)),
            ("gas_day".into(), JsonValue::string(gas_day)),
            ("vintage".into(), JsonValue::unsigned(u64::from(vintage))),
            ("seq".into(), JsonValue::unsigned(receipt.seq)),
            ("batch_digest".into(), JsonValue::string(receipt.digest.to_hex())),
            ("cas_root".into(), JsonValue::string(cas_root.to_hex())),
            ("projection_digest".into(), JsonValue::string(hex_bytes(&proj_digest))),
        ]);
        self.reply_ok(
            VERB,
            Some(anchor_id),
            data,
            format!("committed CELL-MEAS {claim_id} v{vintage} at seq {}", receipt.seq),
        )
    }

    /// Commit a `CELL-MEAS` `PeriodCloseDelta` citing `CLOSEPOL-*` and update `OB-CLOSE` in `CELL-POST`.
    pub(crate) fn handle_meas_close_commit(
        &mut self,
        session: &VerifiedSession,
        args: &BTreeMap<String, JsonValue>,
        idem_key: Option<&str>,
    ) -> ServiceReply {
        const VERB: &str = "meas.close.commit";
        if let Err(e) = self.sessions.require_role(session, ServiceRoleCap::FilingWrite) {
            return self.reply_auth_err(VERB, &e);
        }
        let Some(period) = args
            .get("period")
            .and_then(JsonValue::as_str)
            .filter(|s| !s.trim().is_empty())
        else {
            return self.reply_refusal(VERB, 201, "MissingPeriod", "period (YYYY-MM) is required.", ExitCode::Usage, vec![]);
        };
        let close_policy_id = match optional_str_arg(args, "close_policy_id", "CLOSEPOL-STD-GAS-01") {
            Ok(s) => s,
            Err(m) => return self.reply_refusal(VERB, 201, "InvalidClosePolicy", m, ExitCode::Usage, vec![]),
        };
        let vintage = match optional_u32_arg(args, "vintage", 0) {
            Ok(v) => v,
            Err(m) => return self.reply_refusal(VERB, 201, "InvalidVintage", m, ExitCode::Usage, vec![]),
        };
        let close_id = match optional_opt_str_arg(args, "close_id") {
            Ok(Some(s)) => s,
            Ok(None) => format!("clm_close_{}_v{vintage}", period.replace('-', "")),
            Err(m) => return self.reply_refusal(VERB, 201, "InvalidCloseId", m, ExitCode::Usage, vec![]),
        };
        let parse_st = |k: &str, def: CloseComponentStatus| -> Result<CloseComponentStatus, &'static str> {
            match args.get(k) {
                None | Some(JsonValue::Null) => Ok(def),
                Some(JsonValue::String(s)) => CloseComponentStatus::parse(s).ok_or("invalid close component status"),
                _ => Err("close status must be string"),
            }
        };
        let (physical_status, evidence_status, title_status, tracker_status, settlement_status) = match (
            parse_st("physical_status", CloseComponentStatus::Provisional),
            parse_st("evidence_status", CloseComponentStatus::Closed),
            parse_st("title_status", CloseComponentStatus::Closed),
            parse_st("tracker_status", CloseComponentStatus::Provisional),
            parse_st("settlement_status", CloseComponentStatus::Provisional),
        ) {
            (Ok(a), Ok(b), Ok(c), Ok(d), Ok(e)) => (a, b, c, d, e),
            _ => return self.reply_refusal(VERB, 201, "InvalidCloseStatus", "statuses must be open|provisional|closed|withheld|finalized.", ExitCode::Usage, vec![]),
        };
        let imbalance_mantissa = match optional_i128_str_arg(args, "imbalance_mantissa", 0) {
            Ok(v) => v,
            Err(m) => return self.reply_refusal(VERB, 201, "InvalidImbalance", m, ExitCode::Usage, vec![]),
        };
        let imbalance_scale = match optional_u8_arg(args, "imbalance_scale", 2) {
            Ok(s) => s,
            Err(m) => return self.reply_refusal(VERB, 201, "InvalidImbalanceScale", m, ExitCode::Usage, vec![]),
        };
        let correction_deadline = match optional_opt_str_arg(args, "correction_deadline") {
            Ok(v) => v,
            Err(m) => return self.reply_refusal(VERB, 201, "InvalidDeadline", m, ExitCode::Usage, vec![]),
        };
        #[cfg(feature = "m1")]
        let snapshot = match self.provisional_meter_close(session, args, period) {
            Ok(s) => s,
            Err(r) => return r,
        };
        #[cfg(feature = "m1")]
        let correction_deadline = snapshot.as_ref().map(|(day, _)| day.clone()).or(correction_deadline);

        self.ledger
            .register_writer(ContextId::CellMeas, "fplined-CELL-MEAS");
        let record_time = match self.record_time_for_write(session, ContextId::CellMeas, VERB) {
            Ok(t) => t,
            Err(r) => return *r,
        };

        let raw_close = format!(
            "fpline.close.evidence/1|id={close_id}|period={period}|policy={close_policy_id}|v={vintage}"
        )
        .into_bytes();
        #[cfg(feature = "m1")]
        let raw_close = if let Some((_, statement)) = &snapshot {
            let mut m = statement.clone();
            m.insert("close_id".into(), JsonValue::string(&close_id));
            m.insert("close_policy_id".into(), JsonValue::string(close_policy_id));
            m.insert("vintage".into(), JsonValue::unsigned(u64::from(vintage)));
            match json::encode(&JsonValue::Object(m)) {
                Ok(raw) => raw,
                Err(_) => return self.reply_refusal(VERB, 201, "InvalidClose", "Cannot encode the meter statement.", ExitCode::Usage, vec![]),
            }
        } else { raw_close };
        let prov = RawProvenance {
            source_key: close_policy_id.to_owned(),
            parser_id: "fpline-close-writer".into(),
            parser_version: "1.0.0".into(),
            locator: format!("fpline://close/{period}/v{vintage}"),
            retrieved_at_utc: format!("unix:{}", record_time.observed_at().unix_seconds()),
        };
        let cas_root = match self.cas.put_raw_object(&raw_close, prov) {
            Ok(rcpt) => rcpt.root,
            Err(e) => return self.reply_refusal(VERB, 542, "CasWriteFailed", &e.to_string(), ExitCode::Degraded, vec![]),
        };

        let close_rec = PeriodCloseDelta {
            close_id: close_id.clone(),
            period: period.to_owned(),
            close_policy_id: close_policy_id.to_owned(),
            vintage,
            physical_status,
            evidence_status,
            title_status,
            tracker_status,
            settlement_status,
            net_imbalance: QtyParts {
                mantissa: imbalance_mantissa,
                scale: imbalance_scale,
                kind: "Dth".into(),
                basis: "dry_60F_14.73psia".into(),
                source_scale: imbalance_scale,
                reporting_scale: imbalance_scale,
                currency: None,
            },
            source_cas_digest: cas_root,
            correction_deadline,
        };
        let payload = match close_rec.encode() {
            Ok(b) => b,
            Err(e) => return self.reply_refusal(VERB, 201, "InvalidCloseDelta", &e.to_string(), ExitCode::Usage, vec![]),
        };
        let delta = DeltaRecord {
            subject: close_id.clone(),
            kind: "meas.close.v2".into(),
            lane: "operator".into(),
            cas_root: Some(cas_root),
            refs: vec![],
            payload,
        };

        let batch_id = idem_key
            .map(ToOwned::to_owned)
            .unwrap_or_else(|| format!("close-{close_id}-seq{}", self.ledger.head(ContextId::CellMeas).seq + 1));
        let receipt = match self.ledger.append_batch(
            ContextId::CellMeas,
            batch_id,
            "fplined-CELL-MEAS",
            "m1-dev",
            self.stack_lock_digest,
            DurabilityClass::Durable,
            vec![delta],
            vec![],
            Some(record_time),
        ) {
            Ok(r) => r,
            Err(err) => return self.reply_ledger_error(session, ContextId::CellMeas, VERB, err),
        };
        let _ = self.supervisor.record_verified_commit("CELL-MEAS", receipt.seq);

        // Reserve or finalize OB-CLOSE in CELL-POST via registries/automata/close.toml.
        let ob_close_id = format!("ob-close-{period}");
        let (ob_ledger, _, _) = self.replay_cell_post_obligations();
        let existing_ob = ob_ledger.get(&ob_close_id).cloned();
        let ob_close_recorded = if physical_status == CloseComponentStatus::Finalized {
            let mut ok = true;
            if existing_ob.is_none() {
                ok = self
                    .record_m1_obligation_transition(
                        ObligationKind::ObClose,
                        "close",
                        &ob_close_id,
                        "close_provisional",
                        period,
                        receipt.digest,
                        record_time,
                    )
                    .is_ok();
            }
            if ok {
                self.record_m1_obligation_transition(
                    ObligationKind::ObClose,
                    "close",
                    &ob_close_id,
                    "finalize",
                    period,
                    receipt.digest,
                    record_time,
                )
                .is_ok()
            } else {
                false
            }
        } else if existing_ob.is_none() {
            self.record_m1_obligation_transition(
                ObligationKind::ObClose,
                "close",
                &ob_close_id,
                "close_provisional",
                period,
                receipt.digest,
                record_time,
            )
            .is_ok()
        } else {
            true
        };

        let Some(committed_batch) = self.ledger.batches_for(ContextId::CellMeas).last().cloned() else {
            return self.reply_refusal(VERB, 542, "WriterDegraded", "missing committed CELL-MEAS close batch", ExitCode::Degraded, vec![]);
        };
        let proj_batch = match Self::project_meas_batch(&self.cas, &committed_batch) {
            Ok(b) => b,
            Err(e) => {
                self.projection.begin_rebuild(e.to_string());
                return self.reply_refusal(VERB, 541, "ProjectionRebuilding", &e.to_string(), ExitCode::Degraded, vec![]);
            }
        };
        if let Err(e) = self.projection.apply_batch(&proj_batch) {
            self.projection.begin_rebuild(e.to_string());
            return self.reply_refusal(VERB, 541, "ProjectionRebuilding", &e.to_string(), ExitCode::Degraded, vec![]);
        }
        let anchor_id = match self.publish_current_anchor_with_evidence(record_time) {
            Ok(a) => a,
            Err(e) => return self.reply_refusal(VERB, 505, "Indeterminate", &e, ExitCode::Indeterminate, vec![]),
        };
        let cut = ProjectionCut::from_heads(anchor_id.clone(), self.projection.high_water_marks());
        let proj_digest = match self.projection.seal_cut(cut) {
            Ok(d) => d,
            Err(e) => {
                self.projection.begin_rebuild(e.to_string());
                return self.reply_refusal(VERB, 541, "ProjectionRebuilding", &e.to_string(), ExitCode::Degraded, vec![]);
            }
        };
        let proj_dir = self.data_dir.join("projection");
        let _ = std::fs::create_dir_all(&proj_dir);
        let _ = self.projection.persist_warm_checkpoint(&proj_dir, "snapshot.fproj");

        let data = BTreeMap::from([
            ("context".into(), JsonValue::string("CELL-MEAS")),
            ("close_id".into(), JsonValue::string(&close_id)),
            ("period".into(), JsonValue::string(period)),
            ("close_policy_id".into(), JsonValue::string(close_policy_id)),
            ("ob_close_id".into(), JsonValue::string(&ob_close_id)),
            ("ob_close_recorded".into(), JsonValue::Bool(ob_close_recorded)),
            ("seq".into(), JsonValue::unsigned(receipt.seq)),
            ("batch_digest".into(), JsonValue::string(receipt.digest.to_hex())),
            ("cas_root".into(), JsonValue::string(cas_root.to_hex())),
            ("projection_digest".into(), JsonValue::string(hex_bytes(&proj_digest))),
        ]);
        #[cfg(feature = "m1")]
        let data = if let Some((_, statement)) = snapshot {
            data.into_iter().chain(statement).collect()
        } else { data };
        self.reply_ok(
            VERB,
            Some(anchor_id),
            data,
            format!("committed CELL-MEAS close {close_id} ({close_policy_id})"),
        )
    }

    /// Publish a sealed `CELL-EP` episode bundle root with `fpline-scored` `SealReceipt` (`rcpt_`),
    /// resolving `OB-EP` in `CELL-POST` and refusing any plant-state or sealed-truth delta.
    pub(crate) fn handle_ep_root_publish(
        &mut self,
        session: &VerifiedSession,
        args: &BTreeMap<String, JsonValue>,
        idem_key: Option<&str>,
    ) -> ServiceReply {
        const VERB: &str = "ep.root.publish";
        if let Err(e) = self.sessions.require_role(session, ServiceRoleCap::FilingWrite) {
            return self.reply_auth_err(VERB, &e);
        }
        let writer_principal = match optional_opt_str_arg(args, "writer_principal") {
            Ok(Some(w)) => w,
            Ok(None) => "gym-host-ep-writer".to_owned(),
            Err(m) => return self.reply_refusal(VERB, 201, "InvalidWriter", m, ExitCode::Usage, vec![]),
        };
        self.ledger
            .register_writer(ContextId::CellEp, "gym-host-ep-writer");
        let record_time = match self.record_time_for_write(session, ContextId::CellEp, VERB) {
            Ok(t) => t,
            Err(r) => return *r,
        };

        // Explicit negative-path passthrough: if caller sends a non-root delta_kind (e.g.
        // `ep.plant_state` or `sealed_truth`), route straight through LedgerStore's CellEpBoundaryLaw!
        let delta_kind = match optional_str_arg(args, "delta_kind", "ep.root.v2") {
            Ok(s) => s,
            Err(m) => return self.reply_refusal(VERB, 201, "InvalidDeltaKind", m, ExitCode::Usage, vec![]),
        };
        if delta_kind != "ep.root.v2" && delta_kind != "ep.root" {
            let subj = args
                .get("episode_id")
                .and_then(JsonValue::as_str)
                .unwrap_or("ep_rejected")
                .to_owned();
            let raw_delta = DeltaRecord {
                subject: subj,
                kind: delta_kind.to_owned(),
                lane: "gym".into(),
                cas_root: None,
                refs: vec![],
                payload: b"{}".to_vec(),
            };
            return match self.ledger.append_batch(
                ContextId::CellEp,
                format!("ep-neg-{}", self.ledger.head(ContextId::CellEp).seq + 1),
                writer_principal,
                "m1-dev",
                self.stack_lock_digest,
                DurabilityClass::Durable,
                vec![raw_delta],
                vec![],
                Some(record_time),
            ) {
                Ok(_) => self.reply_refusal(VERB, 601, "SealedTruthAccess", "unexpected accept", ExitCode::Authorization, vec![]),
                Err(err) => self.reply_ledger_error(session, ContextId::CellEp, VERB, err),
            };
        }

        let Some(episode_id) = args
            .get("episode_id")
            .and_then(JsonValue::as_str)
            .filter(|s| !s.trim().is_empty())
        else {
            return self.reply_refusal(VERB, 201, "MissingEpisodeId", "episode_id (ep_*) is required.", ExitCode::Usage, vec![]);
        };
        let campaign_id = match optional_str_arg(args, "campaign_id", "cmp_0000000000000001") {
            Ok(s) => s,
            Err(m) => return self.reply_refusal(VERB, 201, "InvalidCampaignId", m, ExitCode::Usage, vec![]),
        };
        let scorer_principal = match optional_str_arg(args, "scorer_principal", "fpline-scored") {
            Ok(s) => s,
            Err(m) => return self.reply_refusal(VERB, 201, "InvalidScorer", m, ExitCode::Usage, vec![]),
        };
        let scorer_receipt_id = match optional_opt_str_arg(args, "scorer_receipt_id") {
            Ok(Some(s)) => s,
            Ok(None) => String::new(),
            Err(m) => return self.reply_refusal(VERB, 201, "InvalidReceiptId", m, ExitCode::Usage, vec![]),
        };
        let seed_commitment = match optional_opt_str_arg(args, "seed_commitment") {
            Ok(Some(h)) => match Digest::parse_hex(h.trim()) {
                Ok(d) => d,
                Err(_) => return self.reply_refusal(VERB, 201, "InvalidSeedCommitment", "seed_commitment must be 64 lowercase hex.", ExitCode::Usage, vec![]),
            },
            Ok(None) => hash(format!("fpline.seed_commitment/{episode_id}/{campaign_id}").as_bytes()),
            Err(m) => return self.reply_refusal(VERB, 201, "InvalidSeedCommitment", m, ExitCode::Usage, vec![]),
        };
        let score_mantissa = match optional_i128_str_arg(args, "score_mantissa", 950_000) {
            Ok(v) => v,
            Err(m) => return self.reply_refusal(VERB, 201, "InvalidScore", m, ExitCode::Usage, vec![]),
        };
        let score_scale = match optional_u8_arg(args, "score_scale", 6) {
            Ok(s) => s,
            Err(m) => return self.reply_refusal(VERB, 201, "InvalidScoreScale", m, ExitCode::Usage, vec![]),
        };

        // Stage sealed FMT-EPISODE-1 bundle root in CAS (commitments ONLY, never sealed seed bytes!).
        let bundle_manifest = json::encode(&JsonValue::Object(BTreeMap::from([
            ("schema".into(), JsonValue::string("FMT-EPISODE-1")),
            ("episode_id".into(), JsonValue::string(episode_id)),
            ("campaign_id".into(), JsonValue::string(campaign_id)),
            ("scorer_receipt_id".into(), JsonValue::string(&scorer_receipt_id)),
            ("seed_commitment".into(), JsonValue::string(seed_commitment.to_hex())),
        ])))
        .map_err(|e| format!("encode bundle manifest: {e}"))
        .unwrap_or_else(|_| b"{}".to_vec());
        let prov = RawProvenance {
            source_key: scorer_principal.to_owned(),
            parser_id: "fpline-scored-seal".into(),
            parser_version: "1.0.0".into(),
            locator: format!("fpline://gym/episodes/{episode_id}"),
            retrieved_at_utc: format!("unix:{}", record_time.observed_at().unix_seconds()),
        };
        let bundle_root = match self.cas.put_raw_object(&bundle_manifest, prov) {
            Ok(rcpt) => rcpt.root,
            Err(e) => return self.reply_refusal(VERB, 542, "CasWriteFailed", &e.to_string(), ExitCode::Degraded, vec![]),
        };

        // If scorer_receipt_id or scorer_principal is invalid, encode JSON so CellEpBoundaryLaw
        // enforces exact 602 refusal at the ledger commit boundary!
        let pub_rec = EpisodeRootPublication {
            episode_id: episode_id.to_owned(),
            campaign_id: campaign_id.to_owned(),
            episode_bundle_root: bundle_root,
            campaign_manifest_digest: hash(format!("manifest:{campaign_id}").as_bytes()),
            scorer_receipt_id: scorer_receipt_id.clone(),
            scorer_receipt_digest: hash(format!("rcpt:{episode_id}:{scorer_receipt_id}").as_bytes()),
            scorer_principal: scorer_principal.to_owned(),
            seed_commitment,
            action_log_digest: hash(format!("actions:{episode_id}").as_bytes()),
            observation_digest: hash(format!("obs:{episode_id}").as_bytes()),
            primary_score_mantissa: score_mantissa,
            primary_score_scale: score_scale,
            primary_score_unit: "score_pts".into(),
            aborted_reason: None,
            score_claim_id: Some(format!("clm_score_{episode_id}")),
        };
        let (kind_str, payload) = match pub_rec.encode() {
            Ok(framed) => ("ep.root.v2", framed),
            Err(_) => {
                // Pass structured JSON through to CellEpBoundaryLaw for exact commit-law refusal.
                let json_bytes = json::encode(&JsonValue::Object(BTreeMap::from([
                    ("episode_id".into(), JsonValue::string(episode_id)),
                    ("campaign_id".into(), JsonValue::string(campaign_id)),
                    ("episode_bundle_root".into(), JsonValue::string(bundle_root.to_hex())),
                    ("campaign_manifest_digest".into(), JsonValue::string(pub_rec.campaign_manifest_digest.to_hex())),
                    ("scorer_receipt_id".into(), JsonValue::string(&scorer_receipt_id)),
                    ("scorer_receipt_digest".into(), JsonValue::string(pub_rec.scorer_receipt_digest.to_hex())),
                    ("scorer_principal".into(), JsonValue::string(scorer_principal)),
                    ("seed_commitment".into(), JsonValue::string(seed_commitment.to_hex())),
                ])))
                .unwrap_or_else(|_| b"{}".to_vec());
                ("ep.root", json_bytes)
            }
        };

        let delta = DeltaRecord {
            subject: episode_id.to_owned(),
            kind: kind_str.into(),
            lane: "gym".into(),
            cas_root: Some(bundle_root),
            refs: vec![],
            payload,
        };
        let batch_id = idem_key
            .map(ToOwned::to_owned)
            .unwrap_or_else(|| format!("ep-{episode_id}-seq{}", self.ledger.head(ContextId::CellEp).seq + 1));

        let receipt = match self.ledger.append_batch(
            ContextId::CellEp,
            batch_id,
            writer_principal,
            "m1-dev",
            self.stack_lock_digest,
            DurabilityClass::Durable,
            vec![delta],
            vec![],
            Some(record_time),
        ) {
            Ok(r) => r,
            Err(err) => return self.reply_ledger_error(session, ContextId::CellEp, VERB, err),
        };
        let _ = self.supervisor.record_verified_commit("CELL-EP", receipt.seq);

        // Ensure OB-EP is reserved (if not yet open) and resolved (`close`) in CELL-POST!
        let ob_ep_id = format!("ob-ep-{episode_id}");
        let (ob_ledger, _, _) = self.replay_cell_post_obligations();
        if ob_ledger.get(&ob_ep_id).is_none() {
            let _ = self.record_m1_obligation_transition(
                ObligationKind::ObEp,
                "episode",
                &ob_ep_id,
                "start",
                episode_id,
                seed_commitment,
                record_time,
            );
        }
        let ob_ep_resolved = self
            .record_m1_obligation_transition(
                ObligationKind::ObEp,
                "episode",
                &ob_ep_id,
                "close",
                episode_id,
                receipt.digest,
                record_time,
            )
            .is_ok();

        let Some(committed_batch) = self.ledger.batches_for(ContextId::CellEp).last().cloned() else {
            return self.reply_refusal(VERB, 542, "WriterDegraded", "missing committed CELL-EP batch", ExitCode::Degraded, vec![]);
        };
        let proj_batch = match Self::project_ep_batch(&self.cas, &committed_batch) {
            Ok(b) => b,
            Err(e) => {
                self.projection.begin_rebuild(e.to_string());
                return self.reply_refusal(VERB, 541, "ProjectionRebuilding", &e.to_string(), ExitCode::Degraded, vec![]);
            }
        };
        if let Err(e) = self.projection.apply_batch(&proj_batch) {
            self.projection.begin_rebuild(e.to_string());
            return self.reply_refusal(VERB, 541, "ProjectionRebuilding", &e.to_string(), ExitCode::Degraded, vec![]);
        }
        let anchor_id = match self.publish_current_anchor_with_evidence(record_time) {
            Ok(a) => a,
            Err(e) => return self.reply_refusal(VERB, 505, "Indeterminate", &e, ExitCode::Indeterminate, vec![]),
        };
        let cut = ProjectionCut::from_heads(anchor_id.clone(), self.projection.high_water_marks());
        let proj_digest = match self.projection.seal_cut(cut) {
            Ok(d) => d,
            Err(e) => {
                self.projection.begin_rebuild(e.to_string());
                return self.reply_refusal(VERB, 541, "ProjectionRebuilding", &e.to_string(), ExitCode::Degraded, vec![]);
            }
        };
        let proj_dir = self.data_dir.join("projection");
        let _ = std::fs::create_dir_all(&proj_dir);
        let _ = self.projection.persist_warm_checkpoint(&proj_dir, "snapshot.fproj");

        let data = BTreeMap::from([
            ("context".into(), JsonValue::string("CELL-EP")),
            ("episode_id".into(), JsonValue::string(episode_id)),
            ("campaign_id".into(), JsonValue::string(campaign_id)),
            ("episode_bundle_root".into(), JsonValue::string(bundle_root.to_hex())),
            ("scorer_receipt_id".into(), JsonValue::string(&scorer_receipt_id)),
            ("seed_commitment".into(), JsonValue::string(seed_commitment.to_hex())),
            ("ob_ep_id".into(), JsonValue::string(&ob_ep_id)),
            ("ob_ep_resolved".into(), JsonValue::Bool(ob_ep_resolved)),
            ("seq".into(), JsonValue::unsigned(receipt.seq)),
            ("batch_digest".into(), JsonValue::string(receipt.digest.to_hex())),
            ("projection_digest".into(), JsonValue::string(hex_bytes(&proj_digest))),
        ]);
        self.reply_ok(
            VERB,
            Some(anchor_id),
            data,
            format!("published CELL-EP root {episode_id} with receipt {scorer_receipt_id}"),
        )
    }

    /// Query `CELL-MEAS` projected vintages (enforcing 540 `ProjectionBehind` / 541 `ProjectionRebuilding`).
    pub(crate) fn handle_meas_vintage_query(
        &self,
        session: &VerifiedSession,
        args: &BTreeMap<String, JsonValue>,
    ) -> ServiceReply {
        const VERB: &str = "meas.vintage.query";
        if let Err(e) = self.sessions.require_role(session, ServiceRoleCap::OperatorRead) {
            return self.reply_auth_err(VERB, &e);
        }
        let include_superseded = match optional_bool_arg(args, "include_superseded", false) {
            Ok(b) => b,
            Err(m) => return self.reply_refusal(VERB, 201, "InvalidFlag", m, ExitCode::Usage, vec![]),
        };
        let allow_older_cut = match optional_bool_arg(args, "allow_older_cut", false) {
            Ok(b) => b,
            Err(m) => return self.reply_refusal(VERB, 201, "InvalidFlag", m, ExitCode::Usage, vec![]),
        };
        let required_cut = match self.parse_required_cut_arg(args, ContextId::CellMeas) {
            Ok(c) => c,
            Err((code, title, msg, exit)) => return self.reply_refusal(VERB, code, title, &msg, exit, vec![]),
        };
        let query = MeasVintageQuery {
            point_id: args.get("point_id").and_then(JsonValue::as_str).map(ToOwned::to_owned),
            gas_day: args.get("gas_day").and_then(JsonValue::as_str).map(ToOwned::to_owned),
            vintage: args
                .get("vintage")
                .and_then(json_u64_val)
                .and_then(|v| u32::try_from(v).ok()),
            include_superseded,
            min_qty: None,
            max_qty: None,
            required_cut,
            allow_older_cut,
        };
        let ans = match self.projection.query_meas_vintages(&query) {
            Ok(a) => a,
            Err(e) => return self.reply_projection_error(session, ContextId::CellMeas, VERB, &e),
        };
        let rows: Vec<JsonValue> = ans
            .value
            .iter()
            .map(|r| {
                JsonValue::Object(BTreeMap::from([
                    ("claim_id".into(), JsonValue::string(&r.claim_id)),
                    ("point_id".into(), JsonValue::string(&r.point_id)),
                    ("gas_day".into(), JsonValue::string(&r.gas_day)),
                    ("vintage".into(), JsonValue::unsigned(u64::from(r.vintage))),
                    (
                        "superseded_by".into(),
                        r.superseded_by.map_or(JsonValue::Null, |v| JsonValue::unsigned(u64::from(v))),
                    ),
                    ("qty_mantissa".into(), JsonValue::string(r.qty_mantissa.to_string())),
                    ("qty_scale".into(), JsonValue::unsigned(u64::from(r.qty_scale))),
                    ("qty_unit".into(), JsonValue::string(&r.qty_unit)),
                    ("record_digest".into(), JsonValue::string(hex_bytes(&r.record_digest))),
                ]))
            })
            .collect();
        let data = BTreeMap::from([
            ("context".into(), JsonValue::string("CELL-MEAS")),
            ("count".into(), JsonValue::unsigned(rows.len() as u64)),
            ("projection_digest".into(), JsonValue::string(hex_bytes(&ans.projection_digest))),
            ("backend".into(), JsonValue::string(ans.backend.as_str())),
            ("rows".into(), JsonValue::Array(rows)),
        ]);
        self.reply_ok(
            VERB,
            Some(ans.anchor.anchor_id),
            data,
            format!("CELL-MEAS query returned {} rows", ans.value.len()),
        )
    }

    /// Query `CELL-EP` projected leaderboard (enforcing 540 `ProjectionBehind` / 541 `ProjectionRebuilding`).
    pub(crate) fn handle_ep_leaderboard_query(
        &self,
        session: &VerifiedSession,
        args: &BTreeMap<String, JsonValue>,
    ) -> ServiceReply {
        const VERB: &str = "ep.leaderboard.query";
        if let Err(e) = self.sessions.require_role(session, ServiceRoleCap::OperatorRead) {
            return self.reply_auth_err(VERB, &e);
        }
        let allow_older_cut = match optional_bool_arg(args, "allow_older_cut", false) {
            Ok(b) => b,
            Err(m) => return self.reply_refusal(VERB, 201, "InvalidFlag", m, ExitCode::Usage, vec![]),
        };
        let required_cut = match self.parse_required_cut_arg(args, ContextId::CellEp) {
            Ok(c) => c,
            Err((code, title, msg, exit)) => return self.reply_refusal(VERB, code, title, &msg, exit, vec![]),
        };
        let query = EpisodeLeaderboardQuery {
            campaign_id: args.get("campaign_id").and_then(JsonValue::as_str).map(ToOwned::to_owned),
            min_score: None,
            max_score: None,
            required_cut,
            allow_older_cut,
        };
        let ans = match self.projection.query_episode_leaderboard(&query) {
            Ok(a) => a,
            Err(e) => return self.reply_projection_error(session, ContextId::CellEp, VERB, &e),
        };
        let rows: Vec<JsonValue> = ans
            .value
            .iter()
            .map(|r| {
                JsonValue::Object(BTreeMap::from([
                    ("episode_id".into(), JsonValue::string(&r.episode_id)),
                    ("campaign_id".into(), JsonValue::string(&r.campaign_id)),
                    ("episode_bundle_root".into(), JsonValue::string(hex_bytes(&r.episode_bundle_root))),
                    ("scorer_receipt_id".into(), JsonValue::string(&r.scorer_receipt_id)),
                    ("seed_commitment".into(), JsonValue::string(hex_bytes(&r.seed_commitment))),
                    ("score_mantissa".into(), JsonValue::string(r.score_mantissa.to_string())),
                    ("score_scale".into(), JsonValue::unsigned(u64::from(r.score_scale))),
                    ("score_unit".into(), JsonValue::string(&r.score_unit)),
                ]))
            })
            .collect();
        let data = BTreeMap::from([
            ("context".into(), JsonValue::string("CELL-EP")),
            ("count".into(), JsonValue::unsigned(rows.len() as u64)),
            ("projection_digest".into(), JsonValue::string(hex_bytes(&ans.projection_digest))),
            ("backend".into(), JsonValue::string(ans.backend.as_str())),
            ("rows".into(), JsonValue::Array(rows)),
        ]);
        self.reply_ok(
            VERB,
            Some(ans.anchor.anchor_id),
            data,
            format!("CELL-EP leaderboard returned {} rows", ans.value.len()),
        )
    }

    fn parse_required_cut_arg(
        &self,
        args: &BTreeMap<String, JsonValue>,
        ctx: ContextId,
    ) -> Result<Option<ProjectionCut>, (u16, &'static str, String, ExitCode)> {
        if let Some(v) = args.get("require_seq").filter(|v| !matches!(v, JsonValue::Null)) {
            let Some(req_seq) = json_u64_val(v) else {
                return Err((201, "InvalidRequireSeq", "require_seq must be a non-negative integer.".into(), ExitCode::Usage));
            };
            let aid = self
                .latest_anchor_id
                .clone()
                .unwrap_or_else(|| "anc_required".to_owned());
            return Ok(Some(ProjectionCut::from_heads(
                aid,
                BTreeMap::from([(ctx.as_str().to_owned(), req_seq)]),
            )));
        }
        if let Some(v) = args.get("as_of").filter(|v| !matches!(v, JsonValue::Null)) {
            let Some(as_of) = v.as_str() else {
                return Err((201, "InvalidAsOf", "as_of must be a string anchor id.".into(), ExitCode::Usage));
            };
            let Some(anc) = self.anchor_at(as_of) else {
                return Err((561, "StaleAnchor", format!("Unknown or retired anchor '{as_of}'."), ExitCode::Conflict));
            };
            return Ok(Some(ProjectionCut::from_heads(
                as_of.to_owned(),
                Self::projected_heads_from_anchor(anc),
            )));
        }
        Ok(None)
    }

    #[allow(clippy::too_many_arguments)]
    fn record_m1_obligation_transition(
        &mut self,
        kind: ObligationKind,
        automaton: &str,
        obligation_id: &str,
        event: &str,
        subject: &str,
        evidence_digest: Digest,
        record_time: TimeEvidence,
    ) -> Result<(), String> {
        let bundle = crate::question_verbs::verify_embedded_automata()?;
        let table = bundle
            .tables
            .get(automaton)
            .ok_or_else(|| format!("missing automaton '{automaton}'"))?;
        let (mut ob_ledger, _, ok) = self.replay_cell_post_obligations();
        if !ok {
            return Err("CELL-POST obligation ledger invalid".into());
        }
        let next_seq = self.ledger.head(ContextId::CellPost).seq + 1;
        let tx_id = format!("tx-{}-{obligation_id}-{event}-seq{next_seq}", kind.as_str().to_ascii_lowercase());
        let tx = ObligationTransition {
            transition_id: tx_id.clone(),
            batch_id: next_seq,
            obligation_id: obligation_id.to_owned(),
            kind,
            event: event.to_owned(),
            subject: subject.to_owned(),
            due_label: None,
            evidence_digest,
        };
        ob_ledger.apply_transition(table, &tx).map_err(|e| e.to_string())?;
        ob_ledger.verify_conservation().map_err(|e| e.to_string())?;
        let rec = ob_ledger
            .get(obligation_id)
            .ok_or_else(|| "applied obligation missing".to_owned())?;
        let payload_obj = BTreeMap::from([
            ("transition_id".into(), JsonValue::string(&tx_id)),
            ("obligation_id".into(), JsonValue::string(&rec.obligation_id)),
            ("kind".into(), JsonValue::string(rec.kind.as_str())),
            ("automaton".into(), JsonValue::string(automaton)),
            ("event".into(), JsonValue::string(event)),
            ("state".into(), JsonValue::string(&rec.state)),
            ("status".into(), JsonValue::string(rec.status.as_str())),
            ("subject".into(), JsonValue::string(subject)),
            ("due_label".into(), JsonValue::Null),
            ("evidence_digest".into(), JsonValue::string(evidence_digest.to_hex())),
        ]);
        let payload = json::encode(&JsonValue::Object(payload_obj))
            .map_err(|e| format!("encode obligation transition: {e}"))?;
        let delta = DeltaRecord {
            subject: obligation_id.to_owned(),
            kind: "obligation.transition".into(),
            lane: "operator".into(),
            cas_root: None,
            refs: vec![],
            payload,
        };
        let head = self.ledger.head(ContextId::CellPost);
        let witness = HeadWitness {
            context: ContextId::CellPost,
            subject: "*".into(),
            expected_seq: head.seq,
            expected_digest: head.digest,
        };
        self.append_durable_delta(ContextId::CellPost, "ob-m1", delta, witness, record_time)
            .map_err(|e| e.to_string())?;
        Ok(())
    }

    pub(crate) fn reply_ledger_error(
        &self,
        session: &VerifiedSession,
        ctx: ContextId,
        verb: &str,
        err: LedgerError,
    ) -> ServiceReply {
        match err {
            LedgerError::Law(l) => {
                let exit = ExitCode::try_from(l.exit_code).unwrap_or(ExitCode::DomainLaw);
                self.reply_refusal_for(
                    Some(session),
                    Some(ctx.as_str()),
                    verb,
                    l.code,
                    l.title,
                    &l.detail,
                    exit,
                    vec![],
                )
            }
            LedgerError::StaleWitness {
                subject,
                expected_seq,
                observed_seq,
                ..
            } => self.reply_refusal_for(
                Some(session),
                Some(ctx.as_str()),
                verb,
                561,
                "StaleWitness",
                &format!("stale witness on {}/{subject}: expected seq {expected_seq}, observed {observed_seq}", ctx.as_str()),
                ExitCode::Conflict,
                vec![],
            ),
            LedgerError::DuplicateWriter {
                owner,
                attempted,
                quarantined_seq,
                ..
            } => self.reply_refusal_for(
                Some(session),
                Some(ctx.as_str()),
                verb,
                306,
                "DuplicateWriter",
                &format!("writer '{attempted}' refused on {} (owner '{owner}'); correction queued in CELL-QUAR seq {quarantined_seq}", ctx.as_str()),
                ExitCode::Authorization,
                vec![format!("CELL-QUAR:seq={quarantined_seq}")],
            ),
            LedgerError::WriterDegraded(r) => self.reply_refusal_for(
                Some(session),
                Some(ctx.as_str()),
                verb,
                542,
                "WriterDegraded",
                &r.to_string(),
                ExitCode::Degraded,
                vec![],
            ),
            // The flush failed after the segment may already have reached its
            // final name. Only reopening the ledger can tell which happened.
            fault @ LedgerError::PersistenceFault { .. } => self.reply_refusal_for(
                Some(session),
                Some(ctx.as_str()),
                verb,
                505,
                "Indeterminate",
                &format!("This {} write may have been saved. Recover the writer and check before repeating it; a keyed request can be repeated with the same key. {fault}", ctx.as_str()),
                ExitCode::Indeterminate,
                vec![],
            ),
            other => self.reply_refusal_for(
                Some(session),
                Some(ctx.as_str()),
                verb,
                542,
                "LedgerError",
                &other.to_string(),
                ExitCode::Degraded,
                vec![],
            ),
        }
    }

    fn reply_projection_error(
        &self,
        session: &VerifiedSession,
        ctx: ContextId,
        verb: &str,
        err: &ProjectionError,
    ) -> ServiceReply {
        match err {
            ProjectionError::ProjectionBehind { refusal, .. } => self.reply_refusal_for(
                Some(session),
                Some(ctx.as_str()),
                verb,
                540,
                "ProjectionBehind",
                &refusal.to_string(),
                ExitCode::Degraded,
                vec![],
            ),
            ProjectionError::ProjectionRebuilding { refusal, .. } => self.reply_refusal_for(
                Some(session),
                Some(ctx.as_str()),
                verb,
                541,
                "ProjectionRebuilding",
                &refusal.to_string(),
                ExitCode::Degraded,
                vec![],
            ),
            other => self.reply_refusal_for(
                Some(session),
                Some(ctx.as_str()),
                verb,
                541,
                "ProjectionError",
                &other.to_string(),
                ExitCode::Degraded,
                vec![],
            ),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ProcessRole;
    use fpline_core::{DeploymentId, Opid, WorldId};
    use fpline_runtime::storage::{DurableFs, FlushMode, OsDurableFs, PersistFault};
    use fpline_time::{Instant, TimeSource};
    use std::path::Path;
    use std::time::{SystemTime, UNIX_EPOCH};

    /// The real filesystem, except that flushing the directory fails once the
    /// segment has been published under its final name.
    struct FailedFlush {
        os: OsDurableFs,
        published: bool,
    }

    impl DurableFs for FailedFlush {
        fn flush_mode(&self) -> FlushMode { self.os.flush_mode() }
        fn check_dir(&self, dir: &Path) -> Result<(), PersistFault> { self.os.check_dir(dir) }
        fn exists(&self, path: &Path) -> bool { self.os.exists(path) }
        fn path_present(&self, path: &Path) -> bool { self.os.path_present(path) }
        fn read_bytes(&self, path: &Path) -> Result<Vec<u8>, PersistFault> { self.os.read_bytes(path) }
        fn read_bytes_bounded(&self, path: &Path, n: usize) -> Result<Vec<u8>, PersistFault> {
            self.os.read_bytes_bounded(path, n)
        }
        fn write_temp(&mut self, path: &Path, bytes: &[u8]) -> Result<usize, PersistFault> {
            self.os.write_temp(path, bytes)
        }
        fn write_temp_exclusive(&mut self, path: &Path, bytes: &[u8]) -> Result<Option<usize>, PersistFault> {
            self.os.write_temp_exclusive(path, bytes)
        }
        fn flush_file(&mut self, path: &Path, mode: FlushMode) -> Result<(), PersistFault> {
            self.os.flush_file(path, mode)
        }
        fn rename(&mut self, from: &Path, to: &Path) -> Result<(), PersistFault> {
            self.os.rename(from, to)?;
            self.published = true;
            Ok(())
        }
        fn link_exclusive(&mut self, from: &Path, to: &Path) -> Result<bool, PersistFault> {
            let linked = self.os.link_exclusive(from, to)?;
            self.published |= linked;
            Ok(linked)
        }
        fn flush_dir(&mut self, dir: &Path, mode: FlushMode) -> Result<(), PersistFault> {
            if self.published {
                return Err(PersistFault::DirFlushFailed { detail: "disk went away".into() });
            }
            self.os.flush_dir(dir, mode)
        }
        fn remove_file(&mut self, path: &Path) -> Result<(), PersistFault> { self.os.remove_file(path) }
    }

    #[test]
    fn a_write_that_may_have_been_saved_is_indeterminate_and_the_next_one_is_degraded() {
        let dir = std::env::temp_dir().join(format!(
            "fpline-ledger-reply-{}-{}",
            std::process::id(),
            SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos(),
        ));
        let world = WorldId::ShadowOperator {
            deployment: DeploymentId::new("ledgerreply").unwrap(),
            opid: Opid::new(1).unwrap(),
        };
        let mut node = ServiceNode::open(ProcessRole::Daemon, &dir, world, [44; 32], None).unwrap();
        let credential = node.sessions_mut().issue(
            "owner", [ServiceRoleCap::Owner].into_iter().collect(),
            CallerSurface::InteractiveHuman, "fplined", 501,
        );
        let session = node.sessions().authenticate(&credential, 501, "fplined").unwrap().clone();
        let context = ContextId::CellDec;
        let append = |node: &mut ServiceNode, fs: &mut FailedFlush| {
            let writer = node.ledger.writer_owner(context).unwrap_or("fplined-CELL-DEC").to_owned();
            node.ledger.append_batch_with_fs(
                fs, context, "attempt", writer, "test", hash(b"stack"), DurabilityClass::Durable,
                vec![DeltaRecord {
                    subject: "odr_attempt".into(), kind: "open.decision".into(), lane: "operator".into(),
                    cas_root: None, refs: vec![], payload: b"{}".to_vec(),
                }],
                vec![],
                Some(TimeEvidence::new(TimeSource::DeviceRtc, Instant::from_unix_seconds(1_751_328_000), Some(1)).unwrap()),
                None,
            ).unwrap_err()
        };
        let mut fs = FailedFlush { os: OsDurableFs::new(), published: false };
        let fault = append(&mut node, &mut fs);
        assert!(fs.published, "the segment must reach its final name first: {fault}");
        let reply = node.reply_ledger_error(&session, context, "open.resolve", fault);
        assert_eq!(reply.exit, ExitCode::Indeterminate);
        assert_eq!(reply.envelope.refusal().unwrap().code(), 505);

        // The writer now refuses before touching the disk, so this one is known
        // not to have been saved.
        let refused = append(&mut node, &mut FailedFlush { os: OsDurableFs::new(), published: false });
        let reply = node.reply_ledger_error(&session, context, "open.resolve", refused);
        assert_eq!(reply.exit, ExitCode::Degraded);
        assert_eq!(reply.envelope.refusal().unwrap().code(), 542);
    }
}
