//! Commit-time law hook (D-08, §39.6, BD-023): exact zero-tolerance i128 allocation
//! conservation (`Σ ALC + OBA == M` for gas; `Σ NSV == TicketNSV` for liquids).

use crate::batch::{ContextId, LedgerBatch};
use fpline_core::determinism::{ClassifiedOutput, OutputClass};
use fpline_core::hash::Digest;
use fpline_core::numeric::checked_sum_i128;
use fpline_formats::json::{self, Value as JsonValue};
use fpline_formats::trench_m1::EpisodeRootPublication;
use std::fmt;

/// Exact gas point-day allocation claim checked at commit with zero tolerance.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct GasAllocationCheck {
    pub point_id: String,
    pub gas_day: String,
    pub vintage: u32,
    pub unit: String,
    /// Individual shipper allocations `ALC(p, d, k, v)` in exact scaled i128.
    pub shipper_allocations: Vec<(String, i128)>,
    /// Operational balancing agreement imbalance `OBA(p, d, v)` (0 if none).
    pub oba_imbalance: i128,
    /// Metered or tariff-estimated total `M(p, d, v)` at the same scale/unit.
    pub metered_total: i128,
}

/// Exact liquids delivery-ticket net standard volume conservation check.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct LiquidsAllocationCheck {
    pub ticket_id: String,
    pub unit: String,
    pub shipper_nsv: Vec<(String, i128)>,
    pub delivery_ticket_nsv: i128,
}

/// Refusal emitted by a commit-time law hook.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct LawRefusal {
    pub code: u16,
    pub title: &'static str,
    pub exit_code: u8,
    pub detail: String,
}

impl LawRefusal {
    pub fn allocation_incomplete(detail: impl Into<String>) -> Self {
        Self {
            code: 101,
            title: "AllocationIncomplete",
            exit_code: 3,
            detail: detail.into(),
        }
    }

    /// `FPLINE-REF-108 EditNotSupersede` (exit 3): attempting to edit an existing
    /// measurement vintage or authority record in place rather than writing `v + 1`.
    pub fn edit_not_supersede(detail: impl Into<String>) -> Self {
        Self {
            code: 108,
            title: "EditNotSupersede",
            exit_code: 3,
            detail: detail.into(),
        }
    }

    /// `FPLINE-REF-601 SealedTruthAccess` (exit 7): plant-state, sealed-truth, or raw
    /// seed bytes attempted on `CELL-EP` (`D-20`, `INV-SUB-13`).
    pub fn sealed_truth_access(detail: impl Into<String>) -> Self {
        Self {
            code: 601,
            title: "SealedTruthAccess",
            exit_code: 7,
            detail: detail.into(),
        }
    }

    /// `FPLINE-REF-602 AccessClassViolation` (exit 7): `CELL-EP` root publication
    /// missing a valid `fpline-scored` `SealReceipt` (`rcpt_`) or CAS root binding.
    pub fn unreceipted_episode_root(detail: impl Into<String>) -> Self {
        Self {
            code: 602,
            title: "AccessClassViolation",
            exit_code: 7,
            detail: detail.into(),
        }
    }
}

impl fmt::Display for LawRefusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "FPLINE-REF-{} ({}, exit {}): {}",
            self.code, self.title, self.exit_code, self.detail
        )
    }
}

impl std::error::Error for LawRefusal {}

impl ClassifiedOutput for LawRefusal {
    const OUTPUT_CLASS: OutputClass = OutputClass::Exact;
}

/// Extensible commit-time law trait invoked before any batch crosses its durable boundary.
pub trait CommitLaw: Send + Sync {
    fn law_id(&self) -> &'static str;
    fn check(&self, batch: &LedgerBatch) -> Result<(), LawRefusal>;
}

/// Verify gas allocation identity I: `Σ_k ALC(p,d,k,v) + OBA(p,d,v) == M(p,d,v)` exactly.
pub fn verify_gas_allocation(check: &GasAllocationCheck) -> Result<(), LawRefusal> {
    let alc_values: Vec<i128> = check.shipper_allocations.iter().map(|(_, v)| *v).collect();
    let sum_alc = checked_sum_i128(alc_values.iter().copied()).map_err(|_| {
        LawRefusal::allocation_incomplete(format!(
            "point {} day {} v{}: shipper allocation sum overflowed i128",
            check.point_id, check.gas_day, check.vintage
        ))
    })?;
    let lhs = sum_alc.checked_add(check.oba_imbalance).ok_or_else(|| {
        LawRefusal::allocation_incomplete(format!(
            "point {} day {} v{}: ALC + OBA overflowed i128",
            check.point_id, check.gas_day, check.vintage
        ))
    })?;
    if lhs != check.metered_total {
        let diff = lhs.checked_sub(check.metered_total);
        return Err(LawRefusal::allocation_incomplete(format!(
            "point {} day {} v{} ({}): Σ ALC + OBA = {lhs} != M = {} (delta={diff:?})",
            check.point_id, check.gas_day, check.vintage, check.unit, check.metered_total
        )));
    }
    Ok(())
}

/// Verify liquids ticket conservation: `Σ_k NSV_k == TicketNSV` exactly.
pub fn verify_liquids_allocation(check: &LiquidsAllocationCheck) -> Result<(), LawRefusal> {
    let nsv_values: Vec<i128> = check.shipper_nsv.iter().map(|(_, v)| *v).collect();
    let sum_nsv = checked_sum_i128(nsv_values.iter().copied()).map_err(|_| {
        LawRefusal::allocation_incomplete(format!(
            "ticket {}: NSV sum overflowed i128",
            check.ticket_id
        ))
    })?;
    if sum_nsv != check.delivery_ticket_nsv {
        return Err(LawRefusal::allocation_incomplete(format!(
            "ticket {} ({}): Σ NSV = {sum_nsv} != delivery ticket NSV = {}",
            check.ticket_id, check.unit, check.delivery_ticket_nsv
        )));
    }
    Ok(())
}

/// Built-in commit law that enforces `allocation.gas.v1` and `allocation.liquids.v1` deltas.
///
/// Delta wire format for `kind == "allocation.gas.v1"`:
/// `point|gas_day|vintage|unit|oba|metered|shipper1=val1,shipper2=val2`
/// Delta wire format for `kind == "allocation.liquids.v1"`:
/// `ticket|unit|ticket_nsv|shipper1=val1,shipper2=val2`
#[derive(Clone, Copy, Debug, Default)]
pub struct AllocationConservationLaw;

impl CommitLaw for AllocationConservationLaw {
    fn law_id(&self) -> &'static str {
        "LAW-D08-ALLOCATION-CONSERVATION"
    }

    fn check(&self, batch: &LedgerBatch) -> Result<(), LawRefusal> {
        for delta in &batch.deltas {
            if delta.kind == "allocation.gas.v1" {
                let text = std::str::from_utf8(&delta.payload)
                    .map_err(|_| LawRefusal::allocation_incomplete("non-UTF-8 gas allocation"))?;
                let parsed = parse_gas_allocation(text)?;
                verify_gas_allocation(&parsed)?;
            } else if delta.kind == "allocation.liquids.v1" {
                let text = std::str::from_utf8(&delta.payload).map_err(|_| {
                    LawRefusal::allocation_incomplete("non-UTF-8 liquids allocation")
                })?;
                let parsed = parse_liquids_allocation(text)?;
                verify_liquids_allocation(&parsed)?;
            }
        }
        Ok(())
    }
}

pub fn encode_gas_allocation(check: &GasAllocationCheck) -> Vec<u8> {
    let shippers: Vec<String> = check
        .shipper_allocations
        .iter()
        .map(|(k, v)| format!("{k}={v}"))
        .collect();
    format!(
        "{}|{}|{}|{}|{}|{}|{}",
        check.point_id,
        check.gas_day,
        check.vintage,
        check.unit,
        check.oba_imbalance,
        check.metered_total,
        shippers.join(",")
    )
    .into_bytes()
}

fn parse_gas_allocation(text: &str) -> Result<GasAllocationCheck, LawRefusal> {
    let parts: Vec<&str> = text.split('|').collect();
    if parts.len() != 7 {
        return Err(LawRefusal::allocation_incomplete(
            "malformed gas allocation record",
        ));
    }
    let vintage = parts[2]
        .parse::<u32>()
        .map_err(|_| LawRefusal::allocation_incomplete("invalid vintage"))?;
    let oba_imbalance = parts[4]
        .parse::<i128>()
        .map_err(|_| LawRefusal::allocation_incomplete("invalid OBA i128"))?;
    let metered_total = parts[5]
        .parse::<i128>()
        .map_err(|_| LawRefusal::allocation_incomplete("invalid metered i128"))?;
    let mut shipper_allocations = Vec::new();
    if !parts[6].is_empty() {
        for pair in parts[6].split(',') {
            let Some((k, v)) = pair.split_once('=') else {
                return Err(LawRefusal::allocation_incomplete("invalid shipper entry"));
            };
            let val = v
                .parse::<i128>()
                .map_err(|_| LawRefusal::allocation_incomplete("invalid shipper i128"))?;
            shipper_allocations.push((k.to_owned(), val));
        }
    }
    Ok(GasAllocationCheck {
        point_id: parts[0].to_owned(),
        gas_day: parts[1].to_owned(),
        vintage,
        unit: parts[3].to_owned(),
        shipper_allocations,
        oba_imbalance,
        metered_total,
    })
}

fn parse_liquids_allocation(text: &str) -> Result<LiquidsAllocationCheck, LawRefusal> {
    let parts: Vec<&str> = text.split('|').collect();
    if parts.len() != 4 {
        return Err(LawRefusal::allocation_incomplete(
            "malformed liquids allocation record",
        ));
    }
    let delivery_ticket_nsv = parts[2]
        .parse::<i128>()
        .map_err(|_| LawRefusal::allocation_incomplete("invalid ticket NSV i128"))?;
    let mut shipper_nsv = Vec::new();
    if !parts[3].is_empty() {
        for pair in parts[3].split(',') {
            let Some((k, v)) = pair.split_once('=') else {
                return Err(LawRefusal::allocation_incomplete("invalid shipper NSV entry"));
            };
            let val = v
                .parse::<i128>()
                .map_err(|_| LawRefusal::allocation_incomplete("invalid shipper NSV i128"))?;
            shipper_nsv.push((k.to_owned(), val));
        }
    }
    Ok(LiquidsAllocationCheck {
        ticket_id: parts[0].to_owned(),
        unit: parts[1].to_owned(),
        shipper_nsv,
        delivery_ticket_nsv,
    })
}

/// Built-in commit law enforcing the `CELL-EP` authority boundary (`BD-110`, `D-20`, `INV-SUB-13`):
/// - Refuses any plant-state, sealed-truth, or raw-seed delta (`FPLINE-REF-601 SealedTruthAccess`).
/// - Requires every `CELL-EP` bundle-root publication to carry a valid `fpline-scored`
///   `SealReceipt` (`rcpt_`), non-zero `seed_commitment`, non-zero `campaign_manifest_digest`,
///   and matching `cas_root`.
#[derive(Clone, Copy, Debug, Default)]
pub struct CellEpBoundaryLaw;

const FORBIDDEN_EP_KEYS: &[&str] = &[
    "plant_state",
    "plant_state_delta",
    "sealed_truth",
    "sealed_seed",
    "seed_bytes",
    "truth_world",
    "pressures",
    "flows",
    "linepack",
];

impl CommitLaw for CellEpBoundaryLaw {
    fn law_id(&self) -> &'static str {
        "LAW-BD110-CELL-EP-BOUNDARY"
    }

    fn check(&self, batch: &LedgerBatch) -> Result<(), LawRefusal> {
        if batch.context != ContextId::CellEp {
            return Ok(());
        }
        if batch.deltas.is_empty() {
            return Err(LawRefusal::unreceipted_episode_root(
                "CELL-EP batch must contain at least one sealed root or abort delta",
            ));
        }
        for delta in &batch.deltas {
            let kind_lc = delta.kind.to_ascii_lowercase();
            if kind_lc.contains("plant")
                || kind_lc.contains("truth")
                || kind_lc.contains("seed_bytes")
                || kind_lc.contains("raw_seed")
                || kind_lc.contains("step_state")
            {
                return Err(LawRefusal::sealed_truth_access(format!(
                    "CELL-EP refuses delta kind `{}`: plant state and sealed truth never enter CELL-EP (INV-SUB-13)",
                    delta.kind
                )));
            }
            match delta.kind.as_str() {
                "ep.root" | "ep.root.v1" | "ep.root.v2" => {
                    validate_ep_root_delta(delta.cas_root, &delta.payload)?;
                }
                "ep.abort" => {
                    validate_ep_abort_delta(&delta.payload)?;
                }
                other => {
                    return Err(LawRefusal::sealed_truth_access(format!(
                        "CELL-EP refuses unauthorized delta kind `{other}` (only ep.root / ep.abort permitted; INV-SUB-13)"
                    )));
                }
            }
        }
        Ok(())
    }
}

fn validate_ep_root_delta(cas_root: Option<Digest>, payload: &[u8]) -> Result<(), LawRefusal> {
    if payload.starts_with(b"FPLN") {
        let (rec, _) = EpisodeRootPublication::decode_frame(payload).map_err(|e| {
            LawRefusal::unreceipted_episode_root(format!(
                "invalid FPLN EpisodeRootPublication (requires fpline-scored rcpt_ and seed_commitment): {e}"
            ))
        })?;
        if cas_root != Some(rec.episode_bundle_root) {
            return Err(LawRefusal::unreceipted_episode_root(
                "CELL-EP delta cas_root must equal EpisodeRootPublication.episode_bundle_root",
            ));
        }
        return Ok(());
    }

    let val = json::parse(payload).map_err(|e| {
        LawRefusal::unreceipted_episode_root(format!(
            "CELL-EP ep.root payload must be FPLN EpisodeRootPublication or canonical JSON: {e}"
        ))
    })?;
    let JsonValue::Object(_) = &val else {
        return Err(LawRefusal::unreceipted_episode_root(
            "CELL-EP ep.root JSON payload must be an object",
        ));
    };
    for forbidden in FORBIDDEN_EP_KEYS {
        if val.get(forbidden).is_some() {
            return Err(LawRefusal::sealed_truth_access(format!(
                "CELL-EP refuses forbidden field `{forbidden}` (INV-SUB-13, D-20)"
            )));
        }
    }
    let req_str = |k: &str| -> Result<&str, LawRefusal> {
        val.get(k)
            .and_then(JsonValue::as_str)
            .filter(|s| !s.trim().is_empty())
            .ok_or_else(|| {
                LawRefusal::unreceipted_episode_root(format!("CELL-EP ep.root missing `{k}`"))
            })
    };
    let req_digest = |k: &str| -> Result<Digest, LawRefusal> {
        let hex = req_str(k)?;
        let d = Digest::parse_hex(hex).map_err(|_| {
            LawRefusal::unreceipted_episode_root(format!("CELL-EP `{k}` invalid hex digest"))
        })?;
        if d.as_bytes() == &[0u8; 32] {
            return Err(LawRefusal::unreceipted_episode_root(format!(
                "CELL-EP `{k}` must be non-zero"
            )));
        }
        Ok(d)
    };
    let ep_id = req_str("episode_id")?;
    if !ep_id.starts_with("ep_") {
        return Err(LawRefusal::unreceipted_episode_root(
            "CELL-EP episode_id must carry ep_ prefix",
        ));
    }
    let cmp_id = req_str("campaign_id")?;
    if !cmp_id.starts_with("cmp_") {
        return Err(LawRefusal::unreceipted_episode_root(
            "CELL-EP campaign_id must carry cmp_ prefix",
        ));
    }
    let bundle_root = req_digest("episode_bundle_root")?;
    if cas_root != Some(bundle_root) {
        return Err(LawRefusal::unreceipted_episode_root(
            "CELL-EP delta cas_root must match episode_bundle_root",
        ));
    }
    let _manifest_dig = req_digest("campaign_manifest_digest")?;
    let rcpt_id = req_str("scorer_receipt_id")?;
    if !rcpt_id.starts_with("rcpt_") {
        return Err(LawRefusal::unreceipted_episode_root(
            "CELL-EP scorer_receipt_id must carry rcpt_ prefix",
        ));
    }
    let _rcpt_dig = req_digest("scorer_receipt_digest")?;
    let principal = req_str("scorer_principal")?;
    if principal != "fpline-scored" && !principal.starts_with("fpline-scored:") {
        return Err(LawRefusal::unreceipted_episode_root(format!(
            "CELL-EP scorer_principal `{principal}` is not fpline-scored"
        )));
    }
    let _seed_commit = req_digest("seed_commitment")?;
    Ok(())
}

fn validate_ep_abort_delta(payload: &[u8]) -> Result<(), LawRefusal> {
    let val = json::parse(payload).map_err(|e| {
        LawRefusal::unreceipted_episode_root(format!("CELL-EP ep.abort invalid JSON: {e}"))
    })?;
    let JsonValue::Object(_) = &val else {
        return Err(LawRefusal::unreceipted_episode_root(
            "CELL-EP ep.abort payload must be a JSON object",
        ));
    };
    for forbidden in FORBIDDEN_EP_KEYS {
        if val.get(forbidden).is_some() {
            return Err(LawRefusal::sealed_truth_access(format!(
                "CELL-EP ep.abort refuses forbidden field `{forbidden}` (INV-SUB-13)"
            )));
        }
    }
    let ep_id = val
        .get("episode_id")
        .and_then(JsonValue::as_str)
        .filter(|s| s.starts_with("ep_"))
        .ok_or_else(|| {
            LawRefusal::unreceipted_episode_root("CELL-EP ep.abort missing ep_ episode_id")
        })?;
    let _ = ep_id;
    if val
        .get("aborted_reason")
        .and_then(JsonValue::as_str)
        .filter(|s| !s.trim().is_empty())
        .is_none()
    {
        return Err(LawRefusal::unreceipted_episode_root(
            "CELL-EP ep.abort requires non-empty aborted_reason",
        ));
    }
    Ok(())
}
