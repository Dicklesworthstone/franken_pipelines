//! Join independent CER observations to a pinned, currently disclosable filing.
//! The owner admission binds the CER company alias, DBF crosswalk or taxonomy,
//! source coordinate, selected filing and reporting convention for this year.
use super::{CerFlow, KeystoneError, VolumeComparison, compare_volumes};
use crate::multiplier::SourcePin;
use fpline_claim::{
    ClaimError, DisclosureVenue, FilingAccuracyDeclaration, FilingAdmission, FilingDecisionScope,
    FilingFactId, FilingForm, FilingLocator, FilingPeriod, FilingRespondent, FilingSelection,
    FilingValueView, FilingVintagePolicy, Label, Projected, QueryCut, Recipient, Restriction,
    SourceSha256, ViewContext, project_filing_calculation,
};
use fpline_cos::annual_period;
use fpline_time::AvailabilityTime;
use fpline_units::{BasisRow, Digest, Rational, Unit};
use std::collections::{BTreeMap, BTreeSet};

/// The old DBF coordinate is a source-owner interpretation. Row 110 is its
/// printed row sequence, not a physical record offset in the DBF.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum InterstateLine {
    LegacyDbf { table: String, respondent: u32, row: u32, column: String },
    Xbrl { taxonomy_namespace: String },
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Line11Binding {
    pub raw_mapping_sha256: SourceSha256,
    pub year: i32,
    pub reporting_utc_offset_seconds: i32,
    pub published_company: String,
    pub cer_snapshot: Digest,
    pub selected_fact: FilingFactId,
    pub selection_digest: Digest,
    pub filed_source_sha256: SourceSha256,
    pub coordinate: InterstateLine,
    /// The two source owners attest the compatibility of these reported volume
    /// bases. The evaluator never infers a temperature or gross/net adjustment.
    pub filed_basis: BasisRow,
    pub admission: FilingAdmission,
}

#[derive(Clone)]
pub struct KeystoneYear {
    pub binding: Line11Binding,
    pub snapshot: SourcePin,
    pub cer_admission: FilingAdmission,
    pub observations: Vec<CerFlow>,
    pub filing: FilingSelection,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AnnualReconciliation {
    pub comparison: VolumeComparison,
    pub filing: FilingSelection,
    pub binding: Line11Binding,
    pub cer_admission: FilingAdmission,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct KeystonePanel {
    pub years: BTreeMap<i32, AnnualReconciliation>,
    /// True only for six complete, individually in-tolerance issuer comparisons.
    pub all_within_one_percent: bool,
}

fn has_source(admission: &FilingAdmission, source: &[u8; 32]) -> bool {
    source != &[0; 32] && admission.restrictions.rights.sources().iter()
        .any(|rights| rights.source.as_bytes() == source)
}

fn guarded<T>(scope: &FilingDecisionScope, years: &[KeystoneYear], sender: &Label,
    context: &ViewContext<'_>, compute: impl FnOnce() -> Result<T, KeystoneError>)
    -> Result<Projected<Result<T, KeystoneError>>, ClaimError> {
    if years.len() > 6 || years.iter().any(|year| {
        year.observations.len() > 24 || year.snapshot.spec().world != scope.world
            || !has_source(&year.cer_admission, &year.snapshot.spec().source_sha256)
            || !has_source(&year.binding.admission, year.binding.raw_mapping_sha256.as_bytes())
            || year.observations.iter().any(|row| row.source != year.snapshot.fingerprint())
    }) {
        return Ok(Projected::NotFound);
    }
    let selections: Vec<_> = years.iter().map(|year| &year.filing).collect();
    let sources: Vec<_> = years.iter().flat_map(|year|
        [&year.binding.admission.restrictions, &year.cer_admission.restrictions]).collect();
    let sender = sender.join(&Label::new([Restriction::Internal])?)?;
    project_filing_calculation(&scope.world, &selections, &sources, &sender, context, || {
        if !matches!(context.usage.venue, DisclosureVenue::Internal(_))
            || matches!(context.viewer.recipient(), Recipient::Public) {
            return Err(KeystoneError::InternalOnly);
        }
        compute()
    })
}

pub fn reconcile_year(year: &KeystoneYear, scope: &FilingDecisionScope, cut: &QueryCut,
    policy: &FilingVintagePolicy, sender: &Label, context: &ViewContext<'_>)
    -> Result<Projected<Result<AnnualReconciliation, KeystoneError>>, ClaimError> {
    guarded(scope, std::slice::from_ref(year), sender, context, || calculate(year, scope, cut, policy))
}

pub fn reconcile_panel(years: &[KeystoneYear], scope: &FilingDecisionScope, cut: &QueryCut,
    policy: &FilingVintagePolicy, sender: &Label, context: &ViewContext<'_>)
    -> Result<Projected<Result<KeystonePanel, KeystoneError>>, ClaimError> {
    guarded(scope, years, sender, context, || {
        if years.len() != 6 { return Err(KeystoneError::Incomplete); }
        let mut results = BTreeMap::new();
        let mut raw_records = BTreeSet::new();
        for year in years {
            let result = calculate(year, scope, cut, policy)?;
            if year.observations.iter().any(|row| !raw_records.insert((year.snapshot.spec().source_sha256, row.record))) {
                return Err(KeystoneError::Duplicate);
            }
            if results.insert(year.binding.year, result).is_some() { return Err(KeystoneError::Duplicate); }
        }
        let all_within_one_percent = results.values().all(|result| result.comparison.within_one_percent);
        Ok(KeystonePanel { years: results, all_within_one_percent })
    })
}

fn calculate(input: &KeystoneYear, scope: &FilingDecisionScope, cut: &QueryCut,
    policy: &FilingVintagePolicy) -> Result<AnnualReconciliation, KeystoneError> {
    let binding = &input.binding;
    let selected = &input.filing;
    selected.require_operational()?;
    if selected.scope() != scope || selected.cut() != cut || selected.policy() != policy {
        return Err(KeystoneError::SourceMismatch);
    }
    let at = match policy { FilingVintagePolicy::LatestAsKnownAt(at) => *at, _ => cut.at() };
    let pin = input.snapshot.spec();
    if at > cut.at() || pin.publication_time.latest() > at { return Err(KeystoneError::Lookahead); }
    for admission in [&binding.admission, &input.cer_admission] { admission.fingerprint()?; }
    for (sequence, available) in [(binding.admission.sequence, binding.admission.available_to_decider),
        (input.cer_admission.sequence, input.cer_admission.available_to_decider),
        (pin.sequence, pin.available_to_decider)] {
        if available == AvailabilityTime::Unknown { return Err(KeystoneError::VintageUnspecified); }
        if sequence > cut.sequence() || !available.available_by(at) { return Err(KeystoneError::Lookahead); }
    }
    let fact = selected.fact();
    let cell = &fact.key().cell;
    let year = binding.year;
    let period = annual_period(year, binding.reporting_utc_offset_seconds)
        .map_err(|_| KeystoneError::Invalid("reporting period"))?;
    if binding.filed_source_sha256.as_bytes() == &pin.source_sha256
        || binding.cer_snapshot != input.snapshot.fingerprint()
        || fact.id() != &binding.selected_fact || fact.source_sha256() != binding.filed_source_sha256
        || selected.selection_digest() != binding.selection_digest || cell.form != FilingForm::Form6
        || cell.period != FilingPeriod::Duration(period)
        || !matches!(&cell.respondent, FilingRespondent::Cid(cid) if cid.as_str() == "C001060") {
        return Err(KeystoneError::SourceMismatch);
    }
    match (year, &binding.coordinate, &cell.locator) {
        (2020, InterstateLine::LegacyDbf { table, respondent: 286, row: 110, column },
            FilingLocator::PageLine { page, line, column: Some(filed_column) })
            if table == "f6_annual_cost_serv" && matches!(column.as_str(), "current" | "current-year") && filed_column == column
                && page == "700" && line == "11" => {}
        (2021..=2025, InterstateLine::Xbrl { taxonomy_namespace },
            FilingLocator::Xbrl { element, dimensions, .. })
            if !taxonomy_namespace.is_empty() && &element.namespace == taxonomy_namespace
                && element.local_name == "NumberOfBarrelsReceivedAndDeliveredOutInterstate"
                && dimensions.is_empty() => {}
        _ => return Err(KeystoneError::SourceMismatch),
    }
    let (mantissa, scale, unit, basis) = match fact.value() {
        FilingValueView::Quantity { quantity, unit, basis } => (quantity.mantissa, quantity.scale, unit, basis),
        FilingValueView::ReportedQuantity { quantity, unit, basis, accuracy }
            if accuracy.declaration() != FilingAccuracyDeclaration::Precision(0) =>
                (quantity.mantissa, quantity.scale, unit, basis),
        _ => return Err(KeystoneError::Incomplete),
    };
    if basis != &binding.filed_basis || basis.unit() != Unit::Barrel || unit != Unit::Barrel.symbol() {
        return Err(KeystoneError::SourceMismatch);
    }
    let comparison = compare_volumes(year, &binding.published_company, &input.snapshot,
        &input.observations, Rational::from_decimal(mantissa, scale)?)?;
    Ok(AnnualReconciliation { comparison, filing: selected.clone(), binding: binding.clone(),
        cer_admission: input.cer_admission.clone() })
}
