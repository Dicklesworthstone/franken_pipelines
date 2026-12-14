//! BD-131 / BD-792: the candidate's complete retained-versus-used population.
//!
//! These cases are built from original filed operands and an admitted clause,
//! never from the ledger's broad sum of both retained elements or its exception
//! list. This is a candidate calculation, not the independent census. Missing
//! tolerance, true-up coverage and comparison-form evidence remain explicit
//! unclassified cases; neither a documentary cause nor an oracle pass is inferred.

use super::{
    CensusKey, ClauseTerms, FuelRetentionLedger, Rational, RetentionError, RetentionRow, ScopeId,
};
use fpline_claim::{
    Issuer, LegalFactId, LegalKind, LegalPayloadView, LegalStatus, LegalView, QueryCut,
    Retroactivity, SourceSha256,
};
use fpline_core::Digest;
use fpline_time::{CivilDate, Instant, TimeInterval};
use std::collections::{BTreeMap, BTreeSet};

/// Source-owner-admitted interpretation of the filed retention element.
/// This is distinct from a generic fuel/LAUF component or tariff mechanism.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ComparisonForm {
    Combined,
}

impl ComparisonForm {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Combined => "combined",
        }
    }
}

/// A cited, selected true-up filing for one source-owner-declared annual scope.
///
/// The source owner authenticates the original clause bytes and interprets its
/// covered dates, service and report scope before this handoff. Legal effective
/// time is deliberately not used as the account period. This evidence supports
/// only the retained-versus-used classification: it never establishes an
/// operative new rate, a settlement, an issued bill or an independent oracle.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct TrueUpCoverage {
    key: CensusKey,
    service: ScopeId,
    covered: TimeInterval,
    period: ScopeId,
    cut: QueryCut,
    fact: LegalFactId,
    source: SourceSha256,
    witness: Digest,
}

/// The Page 520 source owner admits one civil offset for the entire calendar
/// year. Recheck that shape here without replacing it with a UTC default.
fn annual_coverage(key: &CensusKey, covered: TimeInterval) -> bool {
    let Some(next) = key.year.checked_add(1) else { return false; };
    let boundary = |year| CivilDate::new(year, 1, 1).ok()
        .and_then(|date| Instant::from_utc(date, 0, 0, 0).ok());
    let (Some(start), Some(end)) = (boundary(key.year), boundary(next)) else { return false; };
    let Some(offset) = covered.start().unix_seconds().checked_sub(start.unix_seconds()) else { return false; };
    (-840 * 60..=840 * 60).contains(&offset) && offset % 60 == 0
        && end.checked_add_seconds(offset).ok() == Some(covered.end())
}

impl TrueUpCoverage {
    /// Consume an already selected, source-owner-admitted filing. Construction
    /// validates the handoff's type and scope; native authority/source admission
    /// and the source interpretation of covered dates remain upstream.
    pub fn from_selected(
        key: CensusKey,
        service: ScopeId,
        covered: TimeInterval,
        period: &ScopeId,
        source: SourceSha256,
        view: &LegalView,
    ) -> Result<Self, RetentionError> {
        if !annual_coverage(&key, covered)
            || !matches!(view.kind(), LegalKind::FilingAct | LegalKind::TariffRecord)
            || !matches!(view.payload(), LegalPayloadView::Clause { .. })
            || !matches!(view.issuer(), Issuer::Transporter(cid) if cid == &key.cid)
            || !matches!(view.retroactivity(), Retroactivity::TrueUp { period: actual } if actual == period)
            || !view.provenance().sources.contains(&source)
        {
            return Err(RetentionError::SourceMismatch);
        }
        // A filed true-up is documentary coverage, not an operative percentage.
        // An operative remand without vacatur remains eligible on its actual
        // status; refund and judicial-review conditions are not erased.
        if !(view.status() == LegalStatus::Filed || view.status().operative())
            || view.status() == LegalStatus::EffectiveSubjectToRefund
                && view.refund_conditions().is_empty()
        {
            return Err(RetentionError::InvalidTariff);
        }
        let witness = view.status_witness().map_err(|_| RetentionError::MissingEvidence)?;
        if witness.receipt.as_bytes() == &[0; 32]
            || witness.source != view.id().digest()
            || view.query_cut() != Some(&witness.cut)
            || view.effective_at().is_none()
        {
            return Err(RetentionError::MissingEvidence);
        }
        Ok(Self {
            key,
            service,
            covered,
            period: period.clone(),
            cut: witness.cut,
            fact: view.id(),
            source,
            witness: witness.receipt,
        })
    }

    pub fn key(&self) -> &CensusKey { &self.key }
    pub fn service(&self) -> &ScopeId { &self.service }
    pub const fn covered(&self) -> TimeInterval { self.covered }
    pub fn period(&self) -> &ScopeId { &self.period }
    pub fn cut(&self) -> &QueryCut { &self.cut }
    pub const fn fact(&self) -> LegalFactId { self.fact }
    pub const fn source(&self) -> SourceSha256 { self.source }
    pub const fn witness(&self) -> Digest { self.witness }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Component {
    Combined,
    Unresolved,
}

impl Component {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Combined => "combined",
            Self::Unresolved => "unresolved",
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum AccountedCause {
    Foots,
    FixedRetention,
    TrackerItem,
}

impl AccountedCause {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Foots => "foots",
            Self::FixedRetention => "fixed_retention",
            Self::TrackerItem => "tracker_item",
        }
    }
}

/// The applicable subset of BD-792's closed unsupported-cause list. Units and
/// legal selection are guarded upstream; this reader cannot relabel a failed
/// unit or source authorization as a successfully classified census case.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum UnsupportedCause {
    NoCapturedClause,
    NonInKindClause,
    RetainedElementAbsent,
    RetentionFiledUnderOtherElement,
    RequiredLineMissing,
}

impl UnsupportedCause {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::NoCapturedClause => "no_captured_clause",
            Self::NonInKindClause => "non_in_kind_clause",
            Self::RetainedElementAbsent => "retained_element_absent",
            Self::RetentionFiledUnderOtherElement => "retention_filed_under_other_element",
            Self::RequiredLineMissing => "required_line_missing",
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum UnclassifiedCause {
    ComparisonFormUnresolved,
    RegisteredToleranceRequired,
    TrueUpCoverageRequired,
}

impl UnclassifiedCause {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::ComparisonFormUnresolved => "comparison_form_unresolved",
            Self::RegisteredToleranceRequired => "registered_tolerance_required",
            Self::TrueUpCoverageRequired => "true_up_coverage_required",
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Disposition {
    Accounted(AccountedCause),
    Unsupported(UnsupportedCause),
    Unclassified(UnclassifiedCause),
}

impl Disposition {
    pub const fn class(self) -> &'static str {
        match self {
            Self::Accounted(_) => "accounted",
            Self::Unsupported(_) => "unsupported",
            Self::Unclassified(_) => "unclassified",
        }
    }

    pub const fn cause(self) -> &'static str {
        match self {
            Self::Accounted(cause) => cause.as_str(),
            Self::Unsupported(cause) => cause.as_str(),
            Self::Unclassified(cause) => cause.as_str(),
        }
    }
}

/// This leg is separate from feasibility of the as-filed comparison. An exact
/// arithmetic difference does not stand in for a registered tolerance decision.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum TariffConsistency {
    NotEvaluated,
    MissingBasis,
    Unqualified {
        retained_dth: Rational,
        difference_dth: Rational,
        absolute_difference_dth: Rational,
    },
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Case {
    pub component: Component,
    pub disposition: Disposition,
    pub used_dth: Option<Rational>,
    pub retained_dth: Option<Rational>,
    /// The admitted comparison only. Unsupported cases never expose an identity.
    pub difference_dth: Option<Rational>,
    /// A reported diagnostic under the other element, never substituted into the
    /// admitted comparison. Preserves the Alliance 2021 kind of filing explicitly.
    pub other_element_difference_dth: Option<Rational>,
    pub tariff_consistency: TariffConsistency,
}

/// Complete = covered + unsupported + unresolved_form. Covered includes every
/// feasible case, with accounted + pending_classification as its current split.
/// Unclassified = pending_classification + unresolved_form is a status count,
/// not another disjoint population bucket to add to covered.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct Tally {
    pub filers: usize,
    pub complete: usize,
    /// Every feasible filed comparison, including cases whose classification
    /// still needs a registered tolerance or cited true-up period coverage.
    pub covered: usize,
    pub accounted: usize,
    pub unsupported: usize,
    pub unclassified: usize,
    /// Feasible cases counted in covered but not yet in a disposition bucket.
    pub pending_classification: usize,
    /// Cases without an admitted comparison form; these are neither proved
    /// feasible nor proved unsupported by the candidate's missing evidence.
    pub unresolved_form: usize,
    /// Equal to covered; explicitly names the as-filed feasibility denominator.
    pub filed_comparison_feasible: usize,
}

impl Tally {
    fn record(&mut self, case: &Case) {
        self.complete += 1;
        let feasible = case.difference_dth.is_some();
        self.covered += usize::from(feasible);
        self.filed_comparison_feasible += usize::from(feasible);
        match case.disposition {
            Disposition::Accounted(_) => self.accounted += 1,
            Disposition::Unsupported(_) => self.unsupported += 1,
            Disposition::Unclassified(_) => {
                self.unclassified += 1;
                self.pending_classification += usize::from(feasible);
                self.unresolved_form += usize::from(!feasible);
            }
        }
    }
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct Report {
    /// One combined or unresolved case per complete source scope. A separate
    /// fuel/LAUF clause is not silently reinterpreted as a combined clause.
    pub cases: BTreeMap<CensusKey, Case>,
    pub years: BTreeMap<i32, Tally>,
    pub total: Tally,
}

fn unresolved(disposition: Disposition) -> Case {
    Case {
        component: Component::Unresolved,
        disposition,
        used_dth: None,
        retained_dth: None,
        difference_dth: None,
        other_element_difference_dth: None,
        tariff_consistency: TariffConsistency::NotEvaluated,
    }
}

fn evaluate(row: &RetentionRow, form: Option<ComparisonForm>, coverage: Option<&TrueUpCoverage>) -> Result<Case, RetentionError> {
    let Some(basis) = &row.tariff else {
        return Ok(unresolved(Disposition::Unsupported(
            UnsupportedCause::NoCapturedClause,
        )));
    };
    // Resolve clause and comparison form before calculating any residual.
    let (zones, fixed) = match &basis.terms {
        ClauseTerms::NonInKind => {
            return Ok(unresolved(Disposition::Unsupported(
                UnsupportedCause::NonInKindClause,
            )));
        }
        ClauseTerms::Ambiguous | ClauseTerms::NotOperative => {
            return Ok(unresolved(Disposition::Unclassified(
                UnclassifiedCause::ComparisonFormUnresolved,
            )));
        }
        ClauseTerms::FixedRetention(zones) => (zones, true),
        ClauseTerms::Tracker { zones, .. } => (zones, false),
    };
    if basis.component.as_str() != "fuel-lauf" || form != Some(ComparisonForm::Combined) {
        return Ok(unresolved(Disposition::Unclassified(
            UnclassifiedCause::ComparisonFormUnresolved,
        )));
    }
    let used = || {
        row.filed
            .fuel_used
            .amount()
            .zip(row.filing.lauf_32.amount())
            .map(|(fuel, lauf)| super::add(fuel, lauf))
            .transpose()
    };
    let retained = row.filed.retained_fuel.amount();
    let mut case = Case {
        component: Component::Combined,
        disposition: Disposition::Unsupported(UnsupportedCause::RequiredLineMissing),
        used_dth: None,
        retained_dth: retained,
        difference_dth: None,
        other_element_difference_dth: None,
        tariff_consistency: TariffConsistency::NotEvaluated,
    };
    // Test the identity of the retained observation before general missing
    // operands. Nil is not an observed quantity; its fact remains in the source
    // projection. Neither a nil nor an absent value becomes a numerical zero.
    let Some(retained) = retained else {
        let other = row.filed.retained_lauf.amount();
        case.disposition = Disposition::Unsupported(if other.is_some() {
            UnsupportedCause::RetentionFiledUnderOtherElement
        } else {
            UnsupportedCause::RetainedElementAbsent
        });
        if other.is_some() {
            case.used_dth = used()?;
            case.other_element_difference_dth = super::difference(other, case.used_dth)?;
        }
        return Ok(case);
    };
    case.used_dth = used()?;
    let Some(used) = case.used_dth else {
        return Ok(case);
    };
    let difference = super::sub(retained, used)?;
    case.difference_dth = Some(difference);
    if fixed {
        // Recompute from the admitted original tariff cells, not from mutable
        // assessment fields or from either filed retained element as a proxy.
        let mut seen = BTreeSet::new();
        for cell in [
            row.filing.lauf_32,
            row.filed.fuel_used,
            row.filed.retained_fuel,
            row.filed.retained_lauf,
        ] {
            super::check_fact(&mut seen, cell)?;
        }
        case.tariff_consistency = match super::retained(zones, &mut seen)? {
            None => TariffConsistency::MissingBasis,
            Some(expected) => {
                let difference_dth = super::sub(retained, expected)?;
                let absolute_difference_dth = if difference_dth.numerator() < 0 {
                    difference_dth
                        .checked_neg()
                        .map_err(|_| RetentionError::ArithmeticOverflow)?
                } else {
                    difference_dth
                };
                TariffConsistency::Unqualified {
                    retained_dth: expected,
                    difference_dth,
                    absolute_difference_dth,
                }
            }
        };
    }
    case.disposition = if difference == Rational::ZERO {
        Disposition::Accounted(AccountedCause::Foots)
    } else if fixed && case.tariff_consistency == TariffConsistency::MissingBasis {
        // BD-131 explicitly keeps a feasible filed comparison covered when a
        // distinct tariff rate × determinant identity lacks the correct basis.
        Disposition::Accounted(AccountedCause::FixedRetention)
    } else if !fixed && coverage.is_some() {
        Disposition::Accounted(AccountedCause::TrackerItem)
    } else {
        Disposition::Unclassified(if fixed {
            UnclassifiedCause::RegisteredToleranceRequired
        } else {
            // A settled-credit amount or a projected settlement date does not
            // establish a cited true-up filing covering this report year.
            UnclassifiedCause::TrueUpCoverageRequired
        })
    };
    Ok(case)
}

/// Recompute every admitted filing scope before any caller selection or paging.
/// The result does not assert independent infeasibility, documentary causation
/// or a KA-MEAS-05 pass. Its population is deliberately independent of the
/// ledger's exception list, receipts sign and precomputed assessment values.
pub fn candidate(
    ledger: &FuelRetentionLedger,
    forms: &BTreeMap<CensusKey, ComparisonForm>,
    coverage: &BTreeMap<CensusKey, TrueUpCoverage>,
) -> Result<Report, RetentionError> {
    if ledger.filing_cut > ledger.cut {
        return Err(RetentionError::AvailabilityLookahead);
    }
    if forms.keys().chain(coverage.keys()).any(|key| !ledger.rows.contains_key(key)) {
        return Err(RetentionError::SourceMismatch);
    }
    let mut report = Report::default();
    let mut filers: BTreeSet<ScopeId> = BTreeSet::new();
    let mut yearly_filers = BTreeSet::new();
    for (key, row) in &ledger.rows {
        let filing = &row.filing;
        if filing.published > ledger.filing_cut
            || row
                .tariff
                .as_ref()
                .is_some_and(|basis| basis.cut > ledger.cut)
        {
            return Err(RetentionError::AvailabilityLookahead);
        }
        if &filing.key != key
            || filing.total_or_default_member
            || row
                .tariff
                .as_ref()
                .is_some_and(|basis| basis.key != *key || basis.cut != ledger.cut)
        {
            return Err(RetentionError::SourceMismatch);
        }
        if row.tariff.as_ref().is_some_and(|basis| {
            basis.clause.digest().as_bytes() == &[0; 32] || basis.witness.as_bytes() == &[0; 32]
        }) {
            return Err(RetentionError::InvalidTariff);
        }
        if let Some(proof) = coverage.get(key) {
            if proof.cut.at() > ledger.cut {
                return Err(RetentionError::AvailabilityLookahead);
            }
            let Some(basis) = &row.tariff else { return Err(RetentionError::SourceMismatch); };
            if proof.key != *key || proof.cut.at() != ledger.cut || proof.service != basis.service
                || !annual_coverage(key, proof.covered) || proof.source.as_bytes() == &[0; 32]
                || !matches!(&basis.terms, ClauseTerms::Tracker { .. })
                || proof.fact.digest().as_bytes() == &[0; 32] || proof.witness.as_bytes() == &[0; 32]
            {
                return Err(RetentionError::SourceMismatch);
            }
        }
        let mut seen = BTreeSet::new();
        for cell in [
            filing.receipts_16,
            filing.deliveries_30,
            filing.filed_total_34,
            filing.lauf_32,
            row.filed.fuel_used,
            row.filed.retained_fuel,
            row.filed.retained_lauf,
        ] {
            super::check_fact(&mut seen, cell)?;
        }
        let case = evaluate(row, forms.get(key).copied(), coverage.get(key))?;
        let year = report.years.entry(key.year).or_default();
        year.record(&case);
        year.filers += usize::from(yearly_filers.insert((key.year, key.cid.clone())));
        report.total.record(&case);
        filers.insert(key.cid.clone());
        report.cases.insert(key.clone(), case);
    }
    report.total.filers = filers.len();
    Ok(report)
}

#[cfg(test)]
mod tests;
