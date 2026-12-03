//! Exact usage charges over a complete partition of indivisible receipt totals.
//! A total is never prorated across a rate change or counted under two spans.
use super::*;

/// Bound input validation, sorting and retained source receipts before execution.
pub const MAX_USAGE_SEGMENTS: usize = 4_096;

/// One whole, source-owner-admitted measurement paired with a legally usable
/// rate. The interval comes from the receipt; callers cannot supply a different
/// span for the same amount. Construction does not admit the source or status.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct UsageChargeSegment {
    rate: AdmittedLegalChargeInput,
    receipt: AdmittedReceipt,
}
impl UsageChargeSegment {
    pub fn from_admitted(rate: AdmittedLegalChargeInput, receipt: AdmittedReceipt) -> Self {
        Self { rate, receipt }
    }
    pub const fn interval(&self) -> TimeInterval { self.receipt.support() }
    pub fn rate(&self) -> &AdmittedLegalChargeInput { &self.rate }
    pub fn receipt(&self) -> &AdmittedReceipt { &self.receipt }
}

/// Price complete measured interval totals under their actual selected rates.
/// The receipts must partition the complete effective interval, with no gaps,
/// overlaps, repeated Claim identities or implicit conversion. One immutable
/// receipt Claim supplies one indivisible total; a source series needs distinct
/// admitted cell Claims before using this API. Equal source digests alone are
/// not duplicates: independent Claims may cite different cells in one document.
///
/// Legal availability, status, exposure, original cut and selected support are
/// checked for each complete receipt before any arithmetic. A receipt straddling
/// a selection boundary must be refined by its measurement owner, never divided
/// here by elapsed time. Exact products are summed and the invoice line is
/// rounded once. This calculation neither issues a bill nor admits a Claim.
pub fn usage_charge_schedule(
    context: &ChargeContext, segments: &[UsageChargeSegment], rule: &RoundingRule,
) -> Result<ComputedCharge, ChargeError> {
    if segments.is_empty() || segments.len() > MAX_USAGE_SEGMENTS {
        return Err(ChargeError::Invalid("usage segment count"));
    }
    if segments.iter().any(|segment|
        segment.rate.spec.witness.state == LegalWitnessState::Invalidated) {
        return Err(ChargeError::InvalidatedWitness);
    }
    let mut ordered: Vec<_> = segments.iter().collect();
    ordered.sort_by_key(|segment| (segment.interval().start(), segment.interval().end()));
    let mut cursor = context.effective().start();
    let mut legal_identities = BTreeMap::new();
    let mut receipt_identities = BTreeSet::new();
    let mut currency = None;
    let mut denominator = None;
    let mut quantity_basis = None;
    for segment in &ordered {
        let interval = segment.interval();
        if interval.start() != cursor || interval.end() > context.effective().end() {
            return Err(ChargeError::LegalStatusInsufficient("usage receipts have a gap, overlap or outside span"));
        }
        if !receipt_identities.insert(segment.receipt.claim()) {
            return Err(ChargeError::InputMismatch("one receipt Claim cannot supply two usage totals"));
        }
        let local = ChargeContext::new(context.world().clone(), interval,
            context.known().clone(), context.basis().clone())?;
        preflight(&[&segment.rate], &local)?;
        segment.receipt.check(&local)?;
        if let Some(previous) = legal_identities.insert(&segment.rate.spec.fact, &segment.rate.spec)
            && previous != &segment.rate.spec {
            return Err(ChargeError::LegalStatusInsufficient("one LegalFact identity carries conflicting source bodies"));
        }
        let rate = price(&segment.rate, ChargeRateKind::Usage)?;
        let quantity = segment.receipt.quantity();
        if rate.per() != &quantity.kind_and_basis()
            || currency.is_some_and(|ccy| ccy != rate.ccy())
            || denominator.as_ref().is_some_and(|per| per != rate.per())
            || quantity_basis.as_ref().is_some_and(|row| row != quantity.basis_row()) {
            return Err(ChargeError::CurrencyOrBasisMismatch);
        }
        currency = Some(rate.ccy());
        denominator = Some(rate.per().clone());
        quantity_basis = Some(quantity.basis_row().clone());
        cursor = interval.end();
    }
    if cursor != context.effective().end() {
        return Err(ChargeError::LegalStatusInsufficient("usage receipts do not cover the full period"));
    }

    let mut exact = Rational::ZERO;
    let mut inputs = Vec::with_capacity(ordered.len());
    for segment in &ordered {
        exact = exact.checked_add(exact_product(
            price(&segment.rate, ChargeRateKind::Usage)?, segment.receipt.quantity(),
        )?)?;
        inputs.push(segment.rate.clone());
    }
    let currency = currency.ok_or(ChargeError::Invalid("usage segment count"))?;
    let mut result = finish_charge(ComputedChargeKind::Usage, context, exact,
        ChargeUnit::Money(currency), rule, inputs, ChargeEvidence::UsageSchedule)?;
    result.usage_segments = ordered.into_iter().cloned().collect();
    Ok(result)
}
