//! BD-121, §14.10. Exact, reported-energy fuel and retention arithmetic.
//!
//! The input owner selects and authorizes the entire filing, clause and
//! determinant set at one cut. These functions consume those selections.
//! They do not infer a clause from a residual, an energy basis from a unit,
//! or physical loss from the sign of a filing line. No result is a posting,
//! a billing authorization or a qualification of an independent oracle.

pub mod comparison;
pub mod e104;

use crate::census::{CensusKey, CensusPins, CensusResult, FiledDth, Page520Filing, source};
use crate::kahn::compare_rational;
use fpline_claim::{FilingFactView, FilingValueView, LegalFactId, ScopeId, SourceSha256};
use fpline_core::Digest;
use fpline_time::Instant;
use fpline_units::{BasisRow, Rational, Unit};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum RetentionError {
    MissingEvidence,
    SourceMismatch,
    AvailabilityLookahead,
    BasisMismatch,
    MissingHeatingValue,
    UndeclaredUnit,
    InvalidTariff,
    ArithmeticOverflow,
}

impl RetentionError {
    pub const fn refusal_code(self) -> u16 {
        match self {
            Self::BasisMismatch => 180,
            Self::MissingHeatingValue => 181,
            Self::UndeclaredUnit => 184,
            Self::AvailabilityLookahead => 208,
            Self::MissingEvidence | Self::SourceMismatch => 270,
            Self::InvalidTariff | Self::ArithmeticOverflow => 201,
        }
    }
}

impl std::fmt::Display for RetentionError {
    fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        out.write_str(match self {
            Self::MissingEvidence => "missing or unsupported reported energy evidence",
            Self::SourceMismatch => "inconsistent filing, system, evidence cut or role",
            Self::AvailabilityLookahead => "input unavailable at the selected cut",
            Self::BasisMismatch => "expected a shared Dth energy basis",
            Self::MissingHeatingValue => "Mcf has no admitted heating-value conversion",
            Self::UndeclaredUnit => "undeclared unit in a reported energy term",
            Self::InvalidTariff => "invalid tariff evidence or determinant",
            Self::ArithmeticOverflow => "exact retention arithmetic exceeded its bounds",
        })
    }
}
impl std::error::Error for RetentionError {}

/// For an already authorized, exact-context FilingFact. Keep nil distinct
/// from absent. There is no implicit Mcf-to-Dth conversion at this boundary.
pub fn reported_dth(fact: &FilingFactView, basis: &BasisRow) -> Result<FiledDth, RetentionError> {
    if basis.unit() != Unit::Dth {
        return Err(RetentionError::BasisMismatch);
    }
    match fact.value() {
        FilingValueView::Quantity {
            unit,
            basis: observed,
            ..
        }
        | FilingValueView::ReportedQuantity {
            unit,
            basis: observed,
            ..
        } => {
            validate_energy(unit, observed, basis)?;
        }
        FilingValueView::Nil { .. } => {}
        _ => return Err(RetentionError::MissingEvidence),
    }
    source::amount(fact.value(), fact.digest(), basis).map_err(|_| RetentionError::MissingEvidence)
}

fn validate_energy(
    unit: &str,
    observed: &BasisRow,
    expected: &BasisRow,
) -> Result<(), RetentionError> {
    let unit = Unit::parse(unit).map_err(|_| RetentionError::UndeclaredUnit)?;
    if unit == Unit::Mcf {
        return Err(RetentionError::MissingHeatingValue);
    }
    if unit != Unit::Dth || observed != expected {
        return Err(RetentionError::BasisMismatch);
    }
    Ok(())
}

/// Additional annual cells in the *same* filing as line 32. Neither retained
/// element is an alias for the other, including in replacement filings.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct FiledRetention {
    pub fuel_used: FiledDth,
    pub retained_fuel: FiledDth,
    pub retained_lauf: FiledDth,
}

impl Default for FiledRetention {
    fn default() -> Self {
        Self {
            fuel_used: FiledDth::Absent,
            retained_fuel: FiledDth::Absent,
            retained_lauf: FiledDth::Absent,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Mechanism {
    FixedRetention,
    Tracker,
    Unknown,
}

impl Mechanism {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::FixedRetention => "fixed_retention",
            Self::Tracker => "tracker",
            Self::Unknown => "unknown",
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub enum UnknownCause {
    MissingClause,
    NonInKindClause,
    AmbiguousClause,
    NotOperative,
}

impl UnknownCause {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::MissingClause => "missing_clause",
            Self::NonInKindClause => "non_in_kind_clause",
            Self::AmbiguousClause => "ambiguous_clause",
            Self::NotOperative => "not_operative",
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum BasisStatus {
    Matched,
    MissingBasis,
}

impl BasisStatus {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Matched => "matched",
            Self::MissingBasis => "missing_basis",
        }
    }
}

/// Each entry is a disjoint, source-owner-selected path/zone and time slice.
/// The rate is a fraction (1/100 means 1%). An unmatched slice is retained
/// with an absent or nil determinant, never with an annual proxy.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Zone {
    pub rate_ref: LegalFactId,
    pub rate: Rational,
    pub determinant: FiledDth,
}

pub type Zones = BTreeMap<ScopeId, Zone>;

/// A tracker post represents a separately settled credit, in Dth. An empty
/// post is *unknown*. A documented no-credit period needs a witnessed zero.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum ClauseTerms {
    FixedRetention(Zones),
    Tracker {
        zones: Zones,
        opening: FiledDth,
        true_up_posted: FiledDth,
    },
    NonInKind,
    Ambiguous,
    NotOperative,
}

/// Admitted interpretation of the complete applicable clause set for one
/// component and service, under the same energy basis as the selected filing.
/// The witness binds the selected legal history, tariff scope, exact rates,
/// complete determinant roster and the represented coverage period. The
/// upstream owner verifies those bindings and disclosure before projection.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct TariffBasis {
    pub key: CensusKey,
    pub cut: Instant,
    pub component: ScopeId,
    pub service: ScopeId,
    pub clause: LegalFactId,
    pub source: SourceSha256,
    pub witness: Digest,
    pub terms: ClauseTerms,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RetentionInput {
    pub filing_id: ScopeId,
    pub published: Instant,
    pub source: SourceSha256,
    pub filed: FiledRetention,
    pub tariff: Option<TariffBasis>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct RetentionAssessment {
    pub measurement_dominated: Option<bool>,
    pub actual_dth: Option<Rational>,
    /// The two reported retention cells, only when both exist.
    pub filed_retained_dth: Option<Rational>,
    pub filed_difference_dth: Option<Rational>,
    /// The §14.10 E104 convention uses only retained-for-fuel minus
    /// (fuel used + LAUF). A retained-for-LAUF cell never fills its place.
    pub fuel_only_difference_dth: Option<Rational>,
    pub tariff_basis: Mechanism,
    pub unknown_cause: Option<UnknownCause>,
    pub basis_status: BasisStatus,
    /// Derived sum of rate × determinant. No filed quantity substitutes.
    pub retained_dth: Option<Rational>,
    pub difference_dth: Option<Rational>,
    /// Positive means a cumulative over-recovery owed to shippers.
    pub tracker_balance_dth: Option<Rational>,
}

fn add(a: Rational, b: Rational) -> Result<Rational, RetentionError> {
    a.checked_add(b)
        .map_err(|_| RetentionError::ArithmeticOverflow)
}

fn sub(a: Rational, b: Rational) -> Result<Rational, RetentionError> {
    a.checked_sub(b)
        .map_err(|_| RetentionError::ArithmeticOverflow)
}

fn difference(
    a: Option<Rational>,
    b: Option<Rational>,
) -> Result<Option<Rational>, RetentionError> {
    a.zip(b).map(|(a, b)| sub(a, b)).transpose()
}

/// Full liquidation only. A credit reduces the next recovery requirement.
/// No clipping, rounding or substitution for a missing determinant.
pub fn liquidation_rate(
    eligible_cost: Rational,
    opening: Rational,
    eligible_determinant: Rational,
) -> Result<Rational, RetentionError> {
    if !eligible_determinant.is_positive() || eligible_cost.numerator() < 0 {
        return Err(RetentionError::InvalidTariff);
    }
    sub(eligible_cost, opening)?
        .checked_div(eligible_determinant)
        .map_err(|_| RetentionError::ArithmeticOverflow)
}

fn check_fact(seen: &mut BTreeSet<Digest>, cell: FiledDth) -> Result<(), RetentionError> {
    if let FiledDth::Nil { fact } | FiledDth::Value { fact, .. } = cell
        && (fact.as_bytes() == &[0; 32] || !seen.insert(fact))
    {
        return Err(RetentionError::SourceMismatch);
    }
    Ok(())
}

fn retained(
    zones: &Zones,
    seen: &mut BTreeSet<Digest>,
) -> Result<Option<Rational>, RetentionError> {
    let mut sum = Rational::ZERO;
    let mut complete = !zones.is_empty();
    for zone in zones.values() {
        // Preserve a signed adjustment where the selected clause returns
        // a credit through the rate. Rates here are fractions, never whole
        // percentage points.
        if zone.rate_ref.digest().as_bytes() == &[0; 32]
            || compare_rational(zone.rate, Rational::from_integer(-1)).is_lt()
            || compare_rational(zone.rate, Rational::ONE).is_gt()
        {
            return Err(RetentionError::InvalidTariff);
        }
        check_fact(seen, zone.determinant)?;
        let Some(quantity) = zone.determinant.amount() else {
            complete = false;
            continue;
        };
        if quantity.numerator() < 0 {
            return Err(RetentionError::InvalidTariff);
        }
        let amount = quantity
            .checked_mul(zone.rate)
            .map_err(|_| RetentionError::ArithmeticOverflow)?;
        sum = add(sum, amount)?;
    }
    Ok(complete.then_some(sum))
}

/// One already selected row. Use `ledger` to enforce the census membership,
/// knowledge cut and whole-filing join rather than joining by year alone.
pub fn assess(
    lauf: FiledDth,
    inputs: &FiledRetention,
    tariff: Option<&TariffBasis>,
) -> Result<RetentionAssessment, RetentionError> {
    let mut seen = BTreeSet::new();
    for cell in [
        lauf,
        inputs.fuel_used,
        inputs.retained_fuel,
        inputs.retained_lauf,
    ] {
        check_fact(&mut seen, cell)?;
    }
    let actual = inputs
        .fuel_used
        .amount()
        .zip(lauf.amount())
        .map(|(fuel, lu)| add(fuel, lu))
        .transpose()?;
    let filed = inputs
        .retained_fuel
        .amount()
        .zip(inputs.retained_lauf.amount())
        .map(|(fuel, lu)| add(fuel, lu))
        .transpose()?;
    let mut assessment = RetentionAssessment {
        measurement_dominated: lauf.amount().map(|x| x.numerator() < 0),
        actual_dth: actual,
        filed_retained_dth: filed,
        filed_difference_dth: difference(filed, actual)?,
        fuel_only_difference_dth: difference(inputs.retained_fuel.amount(), actual)?,
        tariff_basis: Mechanism::Unknown,
        unknown_cause: Some(UnknownCause::MissingClause),
        basis_status: BasisStatus::MissingBasis,
        retained_dth: None,
        difference_dth: None,
        tracker_balance_dth: None,
    };
    let Some(basis) = tariff else {
        return Ok(assessment);
    };
    if basis.clause.digest().as_bytes() == &[0; 32] || basis.witness.as_bytes() == &[0; 32] {
        return Err(RetentionError::InvalidTariff);
    }
    let (mechanism, zones) = match &basis.terms {
        ClauseTerms::FixedRetention(zones) => (Mechanism::FixedRetention, zones),
        ClauseTerms::Tracker { zones, .. } => (Mechanism::Tracker, zones),
        ClauseTerms::NonInKind => {
            assessment.unknown_cause = Some(UnknownCause::NonInKindClause);
            return Ok(assessment);
        }
        ClauseTerms::NotOperative => {
            assessment.unknown_cause = Some(UnknownCause::NotOperative);
            return Ok(assessment);
        }
        ClauseTerms::Ambiguous => {
            assessment.unknown_cause = Some(UnknownCause::AmbiguousClause);
            return Ok(assessment);
        }
    };
    assessment.tariff_basis = mechanism;
    assessment.unknown_cause = None;
    assessment.retained_dth = retained(zones, &mut seen)?;
    if assessment.retained_dth.is_some() {
        assessment.basis_status = BasisStatus::Matched;
    }
    assessment.difference_dth = difference(assessment.retained_dth, actual)?;
    if let ClauseTerms::Tracker {
        opening,
        true_up_posted,
        ..
    } = &basis.terms
    {
        check_fact(&mut seen, *opening)?;
        check_fact(&mut seen, *true_up_posted)?;
        if let (Some(open), Some(delta), Some(credit)) = (
            opening.amount(),
            assessment.difference_dth,
            true_up_posted.amount(),
        ) {
            assessment.tracker_balance_dth = Some(sub(add(open, delta)?, credit)?);
        }
    }
    Ok(assessment)
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RetentionRow {
    pub filing: Page520Filing,
    pub filed: FiledRetention,
    pub tariff: Option<TariffBasis>,
    pub assessment: RetentionAssessment,
}

/// Counts refer to complete census membership, including missing observations.
/// Filers are distinct CIDs. A CID with two system members counts once in
/// negative_filers if either member reports a negative line 32.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct AnnualTally {
    pub filers: usize,
    pub negative_filers: usize,
    pub members: usize,
    pub captured: usize,
    pub classified: usize,
    pub negative_lauf: usize,
    pub observed_lauf: usize,
    pub comparable: usize,
    pub differences: usize,
    pub unknown: BTreeMap<UnknownCause, usize>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct FuelRetentionLedger {
    /// Knowledge cut for the admitted tariff interpretation and this read.
    pub cut: Instant,
    /// The frozen filing cohort can predate a later legal interpretation.
    /// Advancing the decision cut never reselects these filing vintages.
    pub filing_cut: Instant,
    pub pins: CensusPins,
    pub rows: BTreeMap<CensusKey, RetentionRow>,
    pub years: BTreeMap<i32, AnnualTally>,
    /// All nonzero, comparable filed differences, without a tolerance,
    /// independent-oracle disposition, cause attribution or assurance.
    pub exceptions: BTreeSet<CensusKey>,
}

/// Left join against every selected non-total census member. An omitted
/// supplement cannot drop a system or cause another filing's terms to leak
/// into this vintage. Explicit stale or extraneous inputs fail the whole join.
pub fn ledger(
    census: &CensusResult,
    inputs: &BTreeMap<CensusKey, RetentionInput>,
) -> Result<FuelRetentionLedger, RetentionError> {
    ledger_at_cut(census, inputs, census.cut)
}

/// Apply a source-selected tariff at a later knowledge cut while preserving
/// the original, independently frozen filing cohort. Neither the filing cut
/// nor a tariff witness may be later than the requested decision cut.
pub fn ledger_at_cut(
    census: &CensusResult,
    inputs: &BTreeMap<CensusKey, RetentionInput>,
    decision_cut: Instant,
) -> Result<FuelRetentionLedger, RetentionError> {
    if census.cut > decision_cut {
        return Err(RetentionError::AvailabilityLookahead);
    }
    if inputs.keys().any(|key| !census.rows.contains_key(key)) {
        return Err(RetentionError::SourceMismatch);
    }
    let mut result = FuelRetentionLedger {
        cut: decision_cut,
        filing_cut: census.cut,
        pins: census.pins,
        rows: BTreeMap::new(),
        years: BTreeMap::new(),
        exceptions: BTreeSet::new(),
    };
    let mut filers = BTreeSet::new();
    let mut negative_filers = BTreeSet::new();
    for (key, row) in &census.rows {
        let filing = &row.filing;
        if filing.published > census.cut {
            return Err(RetentionError::AvailabilityLookahead);
        }
        if &filing.key != key || filing.total_or_default_member {
            return Err(RetentionError::SourceMismatch);
        }
        let (filed, tariff) = if let Some(input) = inputs.get(key) {
            if input.published > census.cut
                || input
                    .tariff
                    .as_ref()
                    .is_some_and(|basis| basis.cut > decision_cut)
            {
                return Err(RetentionError::AvailabilityLookahead);
            }
            if input.filing_id != filing.filing_id
                || input.published != filing.published
                || input.source != filing.source
                || input
                    .tariff
                    .as_ref()
                    .is_some_and(|basis| &basis.key != key || basis.cut != decision_cut)
            {
                return Err(RetentionError::SourceMismatch);
            }
            (input.filed, input.tariff.as_ref())
        } else {
            (FiledRetention::default(), None)
        };
        // A supplemental field cannot simply reuse receipts, deliveries,
        // the total or line 32 as fuel, even if the amounts happen to match.
        let mut seen = BTreeSet::new();
        for cell in [
            filing.receipts_16,
            filing.deliveries_30,
            filing.filed_total_34,
            filing.lauf_32,
            filed.fuel_used,
            filed.retained_fuel,
            filed.retained_lauf,
        ] {
            check_fact(&mut seen, cell)?;
        }
        // Receipt/delivery cells may legitimately be the tariff determinant.
        // They cannot also be account openings or separately settled credits.
        // `assess` additionally checks these roles against every tariff zone.
        if let Some(TariffBasis { terms: ClauseTerms::Tracker { opening, true_up_posted, .. }, .. }) = tariff {
            check_fact(&mut seen, *opening)?;
            check_fact(&mut seen, *true_up_posted)?;
        }
        let assessment = assess(filing.lauf_32, &filed, tariff)?;
        let counts = result.years.entry(key.year).or_default();
        counts.members += 1;
        counts.filers += usize::from(filers.insert((key.year, &key.cid)));
        counts.captured += usize::from(tariff.is_some());
        if let Some(cause) = assessment.unknown_cause {
            *counts.unknown.entry(cause).or_default() += 1;
        } else {
            counts.classified += 1;
        }
        if let Some(negative) = assessment.measurement_dominated {
            counts.observed_lauf += 1;
            if negative {
                counts.negative_lauf += 1;
                counts.negative_filers += usize::from(negative_filers.insert((key.year, &key.cid)));
            }
        }
        if let Some(delta) = assessment.filed_difference_dth {
            counts.comparable += 1;
            if delta != Rational::ZERO {
                counts.differences += 1;
                result.exceptions.insert(key.clone());
            }
        }
        result.rows.insert(
            key.clone(),
            RetentionRow {
                filing: filing.clone(),
                filed,
                tariff: tariff.cloned(),
                assessment,
            },
        );
    }
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;
    use fpline_units::{BasisDefinition, BasisId, BtuDef, Source, constants, hash};

    #[test]
    fn reported_energy_needs_a_declared_unit_and_identical_btu_definition() {
        let row = |name: &str, btu, joules_per_btu| {
            BasisRow::new(
                BasisId::parse(name).unwrap(),
                Unit::Dth,
                BasisDefinition::Energy {
                    btu,
                    joules_per_btu,
                },
                Source::new("synthetic energy definition", hash(name.as_bytes())).unwrap(),
            )
            .unwrap()
        };
        let it = row("BTU-IT", BtuDef::It, constants::btu_it_joules());
        let other = row(
            "BTU-ALT",
            BtuDef::Thermochemical,
            Rational::new(1_054_350, 1_000).unwrap(),
        );
        assert_eq!(validate_energy("Dth", &it, &it), Ok(()));
        for (symbol, observed, refusal) in [
            ("Dth", &other, 180),
            ("Mcf", &it, 181),
            ("GJ", &it, 180),
            ("unknown", &it, 184),
        ] {
            assert_eq!(
                validate_energy(symbol, observed, &it)
                    .unwrap_err()
                    .refusal_code(),
                refusal
            );
        }
    }
}
