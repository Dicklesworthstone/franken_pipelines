use super::{MAX_REVENUE_BASIS_ROWS, RevenueCosError, identity};
use fpline_claim::{
    FilingAdmission, FilingCell, FilingDecisionScope, FilingDimensionValue, FilingExtraction,
    FilingForm, FilingLocator, FilingPeriod, FilingRespondent, FilingVintagePolicy, LegalFactId,
    QueryCut, ScopeId, SourceSha256,
};
use fpline_claim::rate_basis::{RateBasisCustomerScope, RateBasisHandoff, RateBasisMovement,
    RateBasisService, RateBasisSourceDigest};
use fpline_cos::annual_period;
use fpline_time::{Instant, TimeInterval};
use fpline_units::{ClauseId, Digest};
use std::collections::BTreeSet;

const MAX_SOURCE_PINS: usize = 256;
const MAX_BASIS_CITATIONS: usize = 4096;

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RevenueFilingBinding {
    pub cell: FilingCell,
    pub extraction: FilingExtraction,
    /// Every material raw source, including influential revision/order evidence.
    pub source_sha256s: BTreeSet<SourceSha256>,
}

/// Explicit interpretation connecting the neutral clause identifier to one
/// selected LegalFact's exact clause payload. The mapping admission covers this
/// relation; the evaluator checks it against the actual immutable source.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RevenueClauseBinding {
    pub clause: ClauseId,
    pub fact: LegalFactId,
    pub locator: String,
    pub text_sha256: SourceSha256,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RevenueBasisBinding {
    pub id: ScopeId,
    pub handoff: RateBasisHandoff,
    pub clauses: Vec<RevenueClauseBinding>,
    /// A separate, same-scope filed revenue cell. The carrier's total revenue,
    /// its COS and any throughput value cannot stand in for this determinant.
    pub revenue: Option<RevenueFilingBinding>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RevenueCosMappingSpec {
    pub id: ScopeId,
    pub mapping_digest: Digest,
    pub scope: FilingDecisionScope,
    /// Native CELL-FIL sequence for filing selections and mapping admission.
    pub cut: QueryCut,
    /// Native CELL-REG sequence for the basis handoffs and legal selections.
    /// Both authority cuts share one retained anchor and decision time.
    pub legal_cut: QueryCut,
    pub vintage_policy: FilingVintagePolicy,
    pub respondent: FilingRespondent,
    pub calendar_year: i32,
    pub reporting_utc_offset_seconds: i32,
    pub revenue: RevenueFilingBinding,
    pub filed_cos: RevenueFilingBinding,
    pub basis: Vec<RevenueBasisBinding>,
    /// Source-owner interpretation and rights for all declared raw source pins,
    /// including rows that later turn out absent or numerically unavailable.
    pub admission: FilingAdmission,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RevenueCosMapping {
    spec: RevenueCosMappingSpec,
    period: TimeInterval,
    fingerprint: Digest,
}
impl RevenueCosMapping {
    pub fn from_admitted(mut spec: RevenueCosMappingSpec) -> Result<Self, RevenueCosError> {
        if spec.mapping_digest.as_bytes() == &[0; 32] || spec.scope.observation_policy.as_bytes() == &[0; 32] {
            return Err(RevenueCosError::Invalid("mapping or observation-policy identity"));
        }
        if spec.cut.anchor() != spec.legal_cut.anchor() || spec.cut.at() != spec.legal_cut.at() {
            return Err(RevenueCosError::SupportMismatch("legal and filing cuts must share an anchor and decision time"));
        }
        spec.admission.fingerprint()?;
        let FilingRespondent::Cid(cid) = &spec.respondent else {
            return Err(RevenueCosError::Invalid("Form 6 requires an exact FERC CID"));
        };
        let bytes = cid.as_str().as_bytes();
        if bytes.len() != 7 || bytes[0] != b'C' || !bytes[1..].iter().all(u8::is_ascii_digit) {
            return Err(RevenueCosError::Invalid("canonical six-digit FERC CID"));
        }
        let period = annual_period(spec.calendar_year, spec.reporting_utc_offset_seconds)
            .map_err(|_| RevenueCosError::Invalid("annual reporting period"))?;
        validate_filing(&spec.revenue, &spec.respondent, period)?;
        validate_filing(&spec.filed_cos, &spec.respondent, period)?;
        for (binding, line) in [(&spec.revenue, "10"), (&spec.filed_cos, "9")] {
            if let FilingLocator::PageLine { page, line: actual, .. } = &binding.cell.locator
                && (page != "700" || actual != line) {
                return Err(RevenueCosError::SchemaDrift);
            }
        }
        match (&spec.revenue.cell.locator, &spec.filed_cos.cell.locator) {
            (FilingLocator::PageLine { column: a, .. }, FilingLocator::PageLine { column: b, .. }) if a == b => {},
            (FilingLocator::Xbrl { dimensions: a, .. }, FilingLocator::Xbrl { dimensions: b, .. }) if a == b => {},
            _ => return Err(RevenueCosError::SupportMismatch("annual filing representation or dimensional scope")),
        }
        if spec.basis.len() > MAX_REVENUE_BASIS_ROWS { return Err(RevenueCosError::Invalid("basis row bound")); }
        spec.basis.sort_by(|left, right| left.id.cmp(&right.id));
        let mut ids = BTreeSet::new();
        let mut cells = BTreeSet::from([spec.revenue.cell.clone(), spec.filed_cos.cell.clone()]);
        if cells.len() != 2 { return Err(RevenueCosError::SchemaDrift); }
        let mut citations = 0usize;
        for row in &mut spec.basis {
            if !ids.insert(row.id.clone()) { return Err(RevenueCosError::Conflicted); }
            let handoff = &row.handoff;
            if handoff.world() != &spec.scope.world || handoff.movement().carrier != cid.as_str()
                || handoff.cut().anchor != *spec.legal_cut.anchor() || handoff.cut().sequence != spec.legal_cut.sequence()
                || handoff.cut().at_unix_seconds != spec.legal_cut.at().unix_seconds() {
                return Err(RevenueCosError::SupportMismatch("basis carrier, world or knowledge cut"));
            }
            let span = movement_interval(handoff.movement())?;
            if !period.contains_interval(span) {
                return Err(RevenueCosError::SupportMismatch("basis outside annual reporting period"));
            }
            citations = citations.checked_add(handoff.evidence().len())
                .and_then(|count| count.checked_add(row.clauses.len()))
                .ok_or(RevenueCosError::Invalid("basis citation bound"))?;
            if citations > MAX_BASIS_CITATIONS { return Err(RevenueCosError::Invalid("basis citation bound")); }
            row.clauses.sort_by(|left, right| (&left.fact, &left.clause).cmp(&(&right.fact, &right.clause)));
            let mut clauses = BTreeSet::new();
            for clause in &row.clauses {
                bounded_text(&clause.locator)?;
                if clause.text_sha256.as_bytes() == &[0; 32] || !clauses.insert((clause.fact, clause.clause.clone())) {
                    return Err(RevenueCosError::Invalid("duplicate clause or zero clause digest"));
                }
            }
            if let Some(revenue) = &row.revenue {
                validate_filing(revenue, &spec.respondent, span)?;
                if !cells.insert(revenue.cell.clone()) {
                    return Err(RevenueCosError::SupportMismatch("reused total, COS or revenue determinant cell"));
                }
            }
        }
        for (index, left) in spec.basis.iter().enumerate() {
            for right in &spec.basis[index + 1..] {
                if left.revenue.is_some() && right.revenue.is_some()
                    && potentially_overlapping(left.handoff.movement(), right.handoff.movement()) {
                    return Err(RevenueCosError::SupportMismatch("overlapping movement revenue scopes"));
                }
            }
        }
        let fingerprint = identity::mapping(&spec)?;
        Ok(Self { spec, period, fingerprint })
    }
    pub fn spec(&self) -> &RevenueCosMappingSpec { &self.spec }
    pub const fn period(&self) -> TimeInterval { self.period }
    pub const fn fingerprint(&self) -> Digest { self.fingerprint }

    pub(super) fn check_admission(&self) -> Result<(), RevenueCosError> {
        self.spec.admission.fingerprint()?;
        let at = match &self.spec.vintage_policy {
            FilingVintagePolicy::LatestAsKnownAt(at) => *at,
            _ => self.spec.cut.at(),
        };
        if at > self.spec.cut.at() || self.spec.admission.sequence > self.spec.cut.sequence()
            || !self.spec.admission.available_to_decider.available_by(at) {
            return Err(RevenueCosError::AvailabilityLookahead);
        }
        Ok(())
    }

    pub(super) fn declared_sources_have_rights(&self, selected_legal_bodies: &BTreeSet<Digest>) -> bool {
        let rights: BTreeSet<_> = self.spec.admission.restrictions.rights.sources().iter()
            .map(|right| *right.source.as_bytes()).collect();
        let has = |bytes: &[u8; 32]| rights.contains(bytes);
        std::iter::once(&self.spec.revenue).chain(std::iter::once(&self.spec.filed_cos))
            .chain(self.spec.basis.iter().filter_map(|row| row.revenue.as_ref()))
            .flat_map(|binding| &binding.source_sha256s).all(|source| has(source.as_bytes()))
            && self.spec.basis.iter().flat_map(|row| row.handoff.evidence()).all(|evidence|
                match &evidence.source_digest {
                    RateBasisSourceDigest::Sha256(bytes) => has(bytes),
                    RateBasisSourceDigest::Blake3(digest) => selected_legal_bodies.contains(digest),
                })
    }
}

fn validate_filing(binding: &RevenueFilingBinding, respondent: &FilingRespondent, period: TimeInterval)
    -> Result<(), RevenueCosError> {
    if &binding.cell.respondent != respondent || binding.cell.form != FilingForm::Form6
        || binding.cell.period != FilingPeriod::Duration(period) {
        return Err(RevenueCosError::SupportMismatch("Form 6 respondent or exact reporting interval"));
    }
    if binding.source_sha256s.is_empty() || binding.source_sha256s.len() > MAX_SOURCE_PINS
        || binding.source_sha256s.iter().any(|source| source.as_bytes() == &[0; 32]) {
        return Err(RevenueCosError::Invalid("filing source pin set"));
    }
    match &binding.cell.locator {
        FilingLocator::XbrlText { .. } => return Err(RevenueCosError::UndeclaredUnit),
        FilingLocator::PageLine { page, line, column } => {
            bounded_text(page)?; bounded_text(line)?;
            if let Some(column) = column { bounded_text(column)?; }
        },
        FilingLocator::Xbrl { element, context, dimensions } => {
            bounded_text(&element.namespace)?; bounded_text(&element.local_name)?; bounded_text(context)?;
            if dimensions.len() > 256 { return Err(RevenueCosError::Invalid("dimension bound")); }
            for (axis, member) in dimensions {
                bounded_text(&axis.namespace)?; bounded_text(&axis.local_name)?;
                match member {
                    FilingDimensionValue::Explicit(name) => { bounded_text(&name.namespace)?; bounded_text(&name.local_name)?; },
                    FilingDimensionValue::Typed(value) => bounded_text(value)?,
                }
            }
        },
    }
    Ok(())
}
fn bounded_text(value: &str) -> Result<(), RevenueCosError> {
    if value.trim().is_empty() || value.len() > 4096 || value.chars().any(char::is_control) {
        Err(RevenueCosError::Invalid("mapping text bound"))
    } else { Ok(()) }
}
pub(super) fn movement_interval(movement: &RateBasisMovement) -> Result<TimeInterval, RevenueCosError> {
    TimeInterval::new(Instant::from_unix_seconds(movement.effective.start_unix_seconds()),
        Instant::from_unix_seconds(movement.effective.end_unix_seconds()))
        .map_err(|_| RevenueCosError::Invalid("movement interval"))
}
fn potentially_overlapping(a: &RateBasisMovement, b: &RateBasisMovement) -> bool {
    if a.origin != b.origin || a.destination != b.destination
        || a.effective.end_unix_seconds() <= b.effective.start_unix_seconds()
        || b.effective.end_unix_seconds() <= a.effective.start_unix_seconds() { return false; }
    let service_overlaps = match (&a.service_or_tariff_item, &b.service_or_tariff_item) {
        (RateBasisService::Service(a), RateBasisService::Service(b))
        | (RateBasisService::TariffItem(a), RateBasisService::TariffItem(b)) => a == b,
        _ => true, // A broad service and a tariff item have no proven disjointness.
    };
    let customers_overlap = match (&a.customer_scope, &b.customer_scope) {
        (RateBasisCustomerScope::Specific(a), RateBasisCustomerScope::Specific(b)) => a == b,
        _ => true,
    };
    service_overlaps && customers_overlap
}
