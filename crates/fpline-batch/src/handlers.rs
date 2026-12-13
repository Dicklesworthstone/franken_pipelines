//! Pure Layer-K kernel handlers for the six §18.5 Batch verbs (wired to CLI/MCP/TUI by `BD-178`)
//! plus the `BD-179` M1 metamorphic integration export record.
//!
//! - `handle_apportionment_prepare`: returns allocations, clause citations, effect key, and the
//!   §18.5 identity-swap equivariance self-check.
//! - `handle_apportionment_show`: read view of a prepared/committed `ApportionmentEvent`.
//! - `handle_cycle_prepare`: sequences a pumping `Cycle` enforcing `FPLINE-REF-763`.
//! - `handle_batch_position_show`: returns linear-referenced head/tail Claims and exact ETA.
//! - `handle_qbank_show`: returns physical blend, settlement basis, per-shipper entries, and Σ QB.
//! - `handle_linefill_show`: returns lots filtered by shipper (or all) by owner & custodian, with
//!   return obligations.

use std::collections::BTreeMap;

use fpline_core::determinism::{ClassifiedOutput, OutputClass};
use fpline_core::hash::Digest;
use fpline_time::Month;
use fpline_units::{Rational, RoundingRule};

use crate::apportionment::{
    ApportionmentEvent, ApportionmentRule, JurisdictionalBasis, LiquidsNomination, ShipperHistory,
    apportion_segment, apportionment_effect_key,
};
use crate::batch::{
    Batch, BatchPositionClaim, Cycle, SegmentFlowSpec, SequencedCycle, evaluate_batch_position,
    sequence_cycle,
};
use crate::error::BatchError;
use crate::linefill::{LinefillLot, LinefillRecord, TitleOwner};
use crate::quality_bank::{
    QualityBankSettlement, QualitySchedule, QualityTender, ZeroSumDeclaration, settle_quality_bank,
};

/// Result of `fpline batch apportionment prepare --cid <cid> --seg <SEG-> --month <m>`.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ApportionmentPrepareResult {
    pub company_cid: String,
    pub system_id: String,
    pub effect_key: String,
    pub event: ApportionmentEvent,
    pub integration_export_bd179: BatchIntegrationExport,
}

impl ClassifiedOutput for ApportionmentPrepareResult {
    const OUTPUT_CLASS: OutputClass = OutputClass::Exact;
}

/// Integration-control record published to `BD-179` (`fpl-bd-179-i2gc`) carrying the eligible
/// apportionment result, original tariff qualifiers, and inverse-mapped self-check result while
/// leaving the M2 audit verdict (`FPLINE-REF-762`) strictly with `BD-188`.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct BatchIntegrationExport {
    pub event_id: String,
    pub tariff_ref: String,
    pub clause_citation: String,
    pub jurisdictional_basis: JurisdictionalBasis,
    pub identity_swap_self_check_passed: bool,
    pub m2_audit_verdict_deferred_to: String,
    pub event_digest: Digest,
}

/// Pure kernel handler for `fpline batch apportionment prepare`.
#[allow(clippy::too_many_arguments)]
pub fn handle_apportionment_prepare(
    company_cid: &str,
    scenario: &str,
    seal8: &str,
    system_id: &str,
    segment_id: &str,
    month: Month,
    capacity: Rational,
    rule: &ApportionmentRule,
    nominations: &[LiquidsNomination],
    histories: &BTreeMap<String, ShipperHistory>,
) -> Result<ApportionmentPrepareResult, BatchError> {
    let event = apportion_segment(segment_id, month, capacity, rule, nominations, histories)?;
    let effect_key = apportionment_effect_key(scenario, seal8, system_id, segment_id, month);
    let integration_export_bd179 = BatchIntegrationExport {
        event_id: event.event_id.clone(),
        tariff_ref: rule.tariff_ref.clone(),
        clause_citation: rule.clause_citation.clone(),
        jurisdictional_basis: rule.jurisdictional_basis,
        identity_swap_self_check_passed: event.identity_swap_self_check_passed,
        m2_audit_verdict_deferred_to: "BD-188".into(),
        event_digest: event.digest,
    };
    Ok(ApportionmentPrepareResult {
        company_cid: company_cid.to_owned(),
        system_id: system_id.to_owned(),
        effect_key,
        event,
        integration_export_bd179,
    })
}

/// Pure kernel handler for `fpline batch apportionment show`.
#[must_use]
pub fn handle_apportionment_show(event: &ApportionmentEvent) -> ApportionmentEvent {
    event.clone()
}

/// Pure kernel handler for `fpline batch cycle prepare --seg <SEG-> --period <m>`.
pub fn handle_cycle_prepare(
    cycle: Cycle,
    candidates: &[Batch],
    spec: &SegmentFlowSpec,
) -> Result<SequencedCycle, BatchError> {
    sequence_cycle(cycle, candidates, spec)
}

/// Pure kernel handler for `fpline batch position show <btch_>`.
pub fn handle_batch_position_show(
    batch: &Batch,
    spec: &SegmentFlowSpec,
    as_of_unix_secs: i64,
) -> Result<BatchPositionClaim, BatchError> {
    evaluate_batch_position(batch, spec, as_of_unix_secs)
}

/// Pure kernel handler for `fpline batch qbank show --month <m>`.
pub fn handle_qbank_show(
    month_label: &str,
    tenders: &[QualityTender],
    schedule: &QualitySchedule,
    zero_sum_case: ZeroSumDeclaration,
    rounding: &RoundingRule,
) -> Result<QualityBankSettlement, BatchError> {
    settle_quality_bank(month_label, tenders, schedule, zero_sum_case, rounding)
}

/// Filtered read view returned by `fpline batch linefill show --shipper <id>`.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct LinefillShowView {
    pub linefill_id: String,
    pub segment_id: String,
    pub physical_total_bbl: Rational,
    pub owner_columns: BTreeMap<String, Rational>,
    pub matching_lots: Vec<LinefillLot>,
    pub rate_base_treatment_asserted: bool,
    pub digest: Digest,
}

impl ClassifiedOutput for LinefillShowView {
    const OUTPUT_CLASS: OutputClass = OutputClass::Exact;
}

/// Pure kernel handler for `fpline batch linefill show --shipper <id>`.
pub fn handle_linefill_show(
    record: &LinefillRecord,
    shipper_filter: Option<&str>,
) -> Result<LinefillShowView, BatchError> {
    let owner_columns = record.owner_columns()?;
    let matching_lots = match shipper_filter {
        Some(sid) => record
            .lots
            .iter()
            .filter(|l| matches!(&l.owner, TitleOwner::Shipper(s) if s == sid))
            .cloned()
            .collect(),
        None => record.lots.clone(),
    };
    Ok(LinefillShowView {
        linefill_id: record.linefill_id.clone(),
        segment_id: record.segment_id.clone(),
        physical_total_bbl: record.total_required_bbl,
        owner_columns,
        matching_lots,
        rate_base_treatment_asserted: false,
        digest: record.digest,
    })
}
