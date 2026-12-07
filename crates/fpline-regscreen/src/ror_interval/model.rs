use super::{ReturnError, identity};
use fpline_claim::{
    FilingAdmission, FilingCell, FilingDecisionScope, FilingExtraction, FilingForm,
    FilingLocator, FilingPeriod, FilingRespondent, FilingSelection, FilingVintagePolicy,
    QueryCut, ScopeId, SourceSha256,
};
use fpline_cos::annual_period;
use fpline_time::TimeInterval;
use fpline_units::{Digest, Rational};
use std::collections::{BTreeMap, BTreeSet};

pub const MAX_RETURN_MEMBERS: usize = 4096;
pub const MAX_RETURN_CELLS_PER_MEMBER: usize = 128;
pub const MAX_RETURN_SOURCE_PINS: usize = 64;

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub enum Construction { C1, C2, C3, C4, C5 }

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ReturnMetric { ReturnOnRateBase, EarnedEquityReturn }

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum BaseTiming { Ending, MeanOpeningClosing }

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum TaxAllowanceRegime { Corporate, PassThroughNoAllowance, PassThroughWithAddendum }

#[derive(Clone, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub enum ReturnTerm {
    OperatingIncome, IncomeTaxAllowance, NetUtilityPlant, AdIt,
    WorkingCapital, RegulatoryAssets, RegulatoryLiabilities, Cwip,
    WorksheetAdjustment(ScopeId),
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub enum CellPosition { Annual, Opening, Closing }

/// The independently checked source-concept handoff is supplied by its owner.
/// This evaluator binds it to the exact declared cell/parser/source contract;
/// it does not authenticate the issuer, reviewer, or a BD-285 gate execution.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ConceptReceipt {
    pub concept_contract: Digest,
    pub binding_digest: Digest,
    pub independent_check_sha256: SourceSha256,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ReturnCellBinding {
    pub id: ScopeId,
    pub term: ReturnTerm,
    pub position: CellPosition,
    pub part_201_account: ScopeId,
    pub cell: FilingCell,
    pub extraction: FilingExtraction,
    /// Includes every influential raw revision or order source, not just the
    /// currently selected value. Missing operands retain their declared pins.
    pub source_sha256s: BTreeSet<SourceSha256>,
    pub concept_receipt: Option<ConceptReceipt>,
}
impl ReturnCellBinding {
    /// Digest of this exact binding, excluding the receipt that cites it.
    pub fn binding_digest(&self) -> Digest { identity::binding(self) }
}

/// Explicit source-owner interpretation of one total-capital construction.
/// No built-in card fabricates an official Form 501-G line map or tax decision.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ConstructionCard {
    pub construction: Construction,
    pub method: ScopeId,
    pub metric: ReturnMetric,
    pub base_timing: BaseTiming,
    pub tax_regime: TaxAllowanceRegime,
    pub noi_definition: ScopeId,
    pub capital_structure_basis: ScopeId,
    pub debt_cost_basis: ScopeId,
    /// The admitted regime and construction must cover the entire reporting
    /// period. A change during the year needs an explicitly supported method.
    pub effective: TimeInterval,
    pub rate_base: BTreeMap<ReturnTerm, Rational>,
    pub operating_income: BTreeMap<ReturnTerm, Rational>,
    /// Required for C3 and any worksheet-specific adjustment. The source card
    /// supplies the actual worksheet interpretation; no row numbers are guessed.
    pub worksheet_501g: Option<ScopeId>,
    pub source_sha256: SourceSha256,
    pub admission: FilingAdmission,
}
impl ConstructionCard {
    pub fn fingerprint(&self) -> Result<Digest, ReturnError> { identity::card(self) }

    pub(super) fn validate(&self) -> Result<(), ReturnError> {
        self.admission.fingerprint()?;
        if self.metric != ReturnMetric::ReturnOnRateBase { return Err(ReturnError::MetricBasisMismatch); }
        if self.source_sha256.as_bytes() == &[0; 32] || self.rate_base.is_empty()
            || self.rate_base.len() > 32 || self.operating_income.is_empty()
            || self.operating_income.len() > 2 {
            return Err(ReturnError::Invalid("construction card bounds or source"));
        }
        if self.rate_base.iter().any(|(term, weight)| matches!(term,
            ReturnTerm::OperatingIncome | ReturnTerm::IncomeTaxAllowance) || *weight == Rational::ZERO)
            || self.operating_income.iter().any(|(term, weight)| !matches!(term,
                ReturnTerm::OperatingIncome | ReturnTerm::IncomeTaxAllowance) || *weight == Rational::ZERO)
            || self.operating_income.get(&ReturnTerm::OperatingIncome) != Some(&Rational::ONE) {
            return Err(ReturnError::Invalid("explicit income and capital terms"));
        }
        let mut expected = BTreeMap::from([
            (ReturnTerm::NetUtilityPlant, Rational::ONE),
            (ReturnTerm::AdIt, Rational::from_integer(-1)),
        ]);
        match self.construction {
            Construction::C1 => {},
            Construction::C2 => expected.extend([
                (ReturnTerm::WorkingCapital, Rational::ONE),
                (ReturnTerm::RegulatoryAssets, Rational::ONE),
                (ReturnTerm::RegulatoryLiabilities, Rational::from_integer(-1)),
            ]),
            Construction::C4 => { expected.insert(ReturnTerm::Cwip, Rational::ONE); },
            Construction::C3 | Construction::C5 => {},
        }
        if matches!(self.construction, Construction::C1 | Construction::C2 | Construction::C4)
            && self.rate_base != expected {
            return Err(ReturnError::Invalid("C1, C2 or C4 construction definition"));
        }
        if (self.construction == Construction::C3 || self.rate_base.keys()
            .any(|term| matches!(term, ReturnTerm::WorksheetAdjustment(_))))
            && self.worksheet_501g.is_none() {
            return Err(ReturnError::Invalid("documented Form 501-G worksheet mapping"));
        }
        if self.construction == Construction::C5
            && self.tax_regime == TaxAllowanceRegime::PassThroughNoAllowance
            && (self.rate_base.contains_key(&ReturnTerm::AdIt)
                || self.operating_income.contains_key(&ReturnTerm::IncomeTaxAllowance)) {
            return Err(ReturnError::Invalid("no-allowance variant retains ADIT or tax allowance"));
        }
        Ok(())
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ReturnMemberSpec {
    pub respondent: FilingRespondent,
    pub cells: Vec<ReturnCellBinding>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ReturnPopulationSpec {
    pub id: ScopeId,
    pub recipe_digest: Digest,
    pub scope: FilingDecisionScope,
    pub cut: QueryCut,
    pub vintage_policy: FilingVintagePolicy,
    pub calendar_year: i32,
    pub reporting_utc_offset_seconds: i32,
    pub cards: Vec<ConstructionCard>,
    /// The source owner's declared population. Omitting an input does not
    /// remove this member from the result or silently improve rank coverage.
    pub members: Vec<ReturnMemberSpec>,
    pub admission: FilingAdmission,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ReturnPopulationMapping {
    pub(super) spec: ReturnPopulationSpec,
    pub(super) period: TimeInterval,
    pub(super) fingerprint: Digest,
}
impl ReturnPopulationMapping {
    pub fn from_admitted(mut spec: ReturnPopulationSpec) -> Result<Self, ReturnError> {
        spec.admission.fingerprint()?;
        if spec.recipe_digest.as_bytes() == &[0; 32] || spec.scope.observation_policy.as_bytes() == &[0; 32]
            || spec.members.is_empty() || spec.members.len() > MAX_RETURN_MEMBERS
            || !(3..=5).contains(&spec.cards.len()) {
            return Err(ReturnError::Invalid("population, recipe or construction bounds"));
        }
        let period = annual_period(spec.calendar_year, spec.reporting_utc_offset_seconds)
            .map_err(|_| ReturnError::Invalid("annual reporting calendar"))?;
        spec.cards.sort_by_key(|card| card.construction);
        let mut families = BTreeSet::new();
        for card in &spec.cards {
            card.validate()?;
            if !card.effective.contains_interval(period) {
                return Err(ReturnError::SupportMismatch("construction or tax-regime effective period"));
            }
            if !families.insert(card.construction) { return Err(ReturnError::Duplicate("construction")); }
        }
        if ![Construction::C1, Construction::C2, Construction::C3].iter().all(|kind| families.contains(kind)) {
            return Err(ReturnError::Invalid("C1, C2 and C3 cards are required"));
        }
        spec.members.sort_by(|a, b| a.respondent.cmp(&b.respondent));
        let mut respondents = BTreeSet::new();
        for member in &mut spec.members {
            let FilingRespondent::Cid(cid) = &member.respondent else {
                return Err(ReturnError::Invalid("Form 2 CID respondent"));
            };
            let bytes = cid.as_str().as_bytes();
            if bytes.len() != 7 || bytes[0] != b'C' || !bytes[1..].iter().all(u8::is_ascii_digit)
                || !respondents.insert(member.respondent.clone()) {
                return Err(ReturnError::Duplicate("noncanonical or repeated respondent"));
            }
            if member.cells.is_empty() || member.cells.len() > MAX_RETURN_CELLS_PER_MEMBER {
                return Err(ReturnError::Invalid("member cell bound"));
            }
            member.cells.sort_by(|a, b| a.id.cmp(&b.id));
            let mut ids = BTreeSet::new();
            let mut roles = BTreeSet::new();
            let mut cells = BTreeSet::new();
            for binding in &member.cells {
                if !ids.insert(binding.id.clone()) || !roles.insert((binding.term.clone(), binding.position))
                    || !cells.insert(binding.cell.clone()) {
                    return Err(ReturnError::Duplicate("cell identity, source cell or term position"));
                }
                let expected = match binding.position {
                    CellPosition::Annual => FilingPeriod::Duration(period),
                    CellPosition::Opening => FilingPeriod::Instant(period.start()),
                    CellPosition::Closing => FilingPeriod::Instant(period.end()),
                };
                if binding.cell.respondent != member.respondent
                    || !matches!(binding.cell.form, FilingForm::Form2 | FilingForm::Form2A)
                    || binding.cell.period != expected || matches!(binding.cell.locator, FilingLocator::XbrlText { .. }) {
                    return Err(ReturnError::SupportMismatch("Form 2/2-A cell, respondent or exact period"));
                }
                let income = matches!(binding.term, ReturnTerm::OperatingIncome | ReturnTerm::IncomeTaxAllowance);
                if income != (binding.position == CellPosition::Annual) {
                    return Err(ReturnError::SupportMismatch("annual income or instant balance role"));
                }
                if binding.source_sha256s.is_empty() || binding.source_sha256s.len() > MAX_RETURN_SOURCE_PINS
                    || binding.source_sha256s.iter().any(|source| source.as_bytes() == &[0; 32]) {
                    return Err(ReturnError::Invalid("declared filing source pins"));
                }
                if let Some(receipt) = &binding.concept_receipt
                    && (receipt.concept_contract.as_bytes() == &[0; 32]
                        || receipt.independent_check_sha256.as_bytes() == &[0; 32]) {
                    return Err(ReturnError::Invalid("concept contract or independent-check source"));
                }
            }
        }
        let fingerprint = identity::mapping(&spec)?;
        Ok(Self { spec, period, fingerprint })
    }
    pub fn spec(&self) -> &ReturnPopulationSpec { &self.spec }
    pub const fn period(&self) -> TimeInterval { self.period }
    pub const fn fingerprint(&self) -> Digest { self.fingerprint }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ReturnMemberInputs {
    pub respondent: FilingRespondent,
    pub selections: BTreeMap<ScopeId, FilingSelection>,
}
