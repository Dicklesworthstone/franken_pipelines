//! Whole-receipt usage execution against an actual legal-history partition.
use super::*;
use crate::{MAX_USAGE_SEGMENTS, UsageChargeSegment, usage_charge_schedule};

/// Measured totals that exactly cover one selected legal interval. No receipt
/// can straddle a selected-rate boundary, and each receipt Claim is used once.
/// The measurement owner must refine unsupported interval totals upstream.
pub struct UsageScheduleRequest<'a> {
    pub rate_interpretations: &'a BTreeMap<LegalFactId, LegalChargeInterpretation>,
    pub receipts: &'a [LegalChargeReceipt],
    pub exposures: &'a BTreeMap<LegalFactId, LegalChargeExposure>,
    pub rules: &'a LegalChargeRules<'a>,
}

impl LegalIntervalSelection {
    /// Pair complete measured intervals with their actual selected usage rates,
    /// preserve every source/interpretation/exposure restriction, and round the
    /// exact sum once. The entire legal information set stays material, including
    /// eligible ancestors and nonwinning records consumed by the selection.
    ///
    /// Whole-output disclosure is checked before interval, role or availability
    /// diagnostics. Reading the returned calculation rechecks current access;
    /// a cached result never caches a grant. No billing or allocation act occurs.
    pub fn project_usage_schedule(
        &self, request: &UsageScheduleRequest<'_>, context: &ViewContext<'_>,
    ) -> Result<Projected<Result<LegalChargeCalculation, LegalChargeError>>, ClaimError> {
        if request.receipts.len() > MAX_USAGE_SEGMENTS
            || request.rate_interpretations.len() > MAX_LEGAL_VERSIONS
            || request.exposures.len() > MAX_LEGAL_VERSIONS
            || request.rules.source_restrictions.len() > crate::record::MAX_RECORD_ITEMS
            || request.receipts.iter().any(|receipt| receipt.receipt.world() != self.world()) {
            return Ok(Projected::NotFound);
        }
        let floors = std::iter::once(&self.restrictions)
            .chain(request.rate_interpretations.values().map(|i| &i.restrictions))
            .chain(request.receipts.iter().map(|r| &r.restrictions))
            .chain(request.exposures.values().map(|e| &e.restrictions))
            .chain(request.rules.source_restrictions.values());
        project_calculation(self.world(), self.fingerprint(), floors, context,
            || execute_usage_schedule(self, request))
    }
}

fn execute_usage_schedule(
    rate: &LegalIntervalSelection, request: &UsageScheduleRequest<'_>,
) -> Result<LegalChargeCalculationView, LegalChargeError> {
    if request.receipts.is_empty() {
        return Err(ChargeError::Invalid("usage segment count").into());
    }
    check_interpretation_keys(rate, request.rate_interpretations)?;
    let basis = &request.rate_interpretations.values().next()
        .ok_or(RecordError::LegalStatusInsufficient)?.basis;
    let context = ChargeContext::new(rate.world().clone(), rate.interval(), rate.cut().clone(), basis.clone())?;
    if request.exposures.keys().any(|fact| !request.rate_interpretations.contains_key(fact)) {
        return Err(RecordError::LegalStatusInsufficient.into());
    }
    check_exposure_identities(request.exposures)?;
    let rounding = request.rules.registry.rounding(request.rules.rounding)?;
    nonzero(rounding.source().digest())?;
    let mut sources = BTreeSet::from([rounding.source().digest()]);
    let rates = schedule_inputs(rate, request.rate_interpretations, LegalChargeRole::UsageRate,
        &context, request.exposures, request.rules.registry, &mut sources)?;

    let mut receipts: Vec<_> = request.receipts.iter().collect();
    receipts.sort_by_key(|receipt| (receipt.receipt.support().start(), receipt.receipt.support().end()));
    let mut segments = Vec::with_capacity(receipts.len());
    let mut cursor = context.effective().start();
    let mut rate_index = 0;
    for receipt in &receipts {
        if receipt.receipt.cut() != context.known() || receipt.admitted_sequence == 0
            || receipt.admitted_sequence > context.known().sequence()
            || !receipt.available_to_decider.available_by(context.known().at()) {
            return Err(RecordError::LegalStatusInsufficient.into());
        }
        let interval = receipt.receipt.support();
        if interval.start() != cursor || interval.end() > context.effective().end() {
            return Err(RecordError::LegalStatusInsufficient.into());
        }
        while rates.get(rate_index).is_some_and(|(span, _)| span.end() <= interval.start()) {
            rate_index += 1;
        }
        let (selected, input) = rates.get(rate_index).ok_or(RecordError::LegalStatusInsufficient)?;
        // A total is indivisible even when adjacent tariffs happen to have the
        // same price. The selected fact's legal conditions may differ.
        if !selected.contains_interval(interval) {
            return Err(RecordError::LegalStatusInsufficient.into());
        }
        let quantity = receipt.receipt.quantity();
        let registered = request.rules.registry.basis::<EnergyKind>(quantity.basis())?;
        if registered != quantity.basis_row() {
            return Err(ChargeError::CurrencyOrBasisMismatch.into());
        }
        nonzero(registered.source().digest())?;
        sources.insert(registered.source().digest());
        segments.push(UsageChargeSegment::from_admitted(input.clone(), receipt.receipt.clone()));
        cursor = interval.end();
    }
    if cursor != context.effective().end() {
        return Err(RecordError::LegalStatusInsufficient.into());
    }
    check_sources(request.rules, &sources)?;
    let charge = usage_charge_schedule(&context, &segments, rounding)?;
    Ok(LegalChargeCalculationView {
        charge, selections: vec![rate.clone()],
        interpretations: request.rate_interpretations.values().cloned().collect(),
        exposures: request.exposures.clone(), receipt: None,
        usage_receipts: receipts.into_iter().cloned().collect(),
        calculation_sources: request.rules.source_restrictions.clone(), fingerprint: rate.fingerprint(),
    })
}
