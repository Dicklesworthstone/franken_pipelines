//! Commit-time law hook (D-08, §39.6, BD-023): exact zero-tolerance i128 allocation
//! conservation (`Σ ALC + OBA == M` for gas; `Σ NSV == TicketNSV` for liquids).

use crate::batch::LedgerBatch;
use fpline_core::determinism::{ClassifiedOutput, OutputClass};
use fpline_core::numeric::checked_sum_i128;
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
