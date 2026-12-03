use crate::{ClaimError, RefusalCode, ScopeId, TransformId, error::refuse};
use fpline_units::Digest;
use fpline_time::TimeInterval;
use fpline_units::{AdditiveKind, ExactQty, Kind, Rational};
use std::collections::BTreeMap;

pub const MAX_SUPPORT_CELLS: usize = 100_000;

/// One named subject and a half-open interval in integer UTC seconds.
#[derive(Clone, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub struct SupportCell {
    subject: ScopeId,
    interval: TimeInterval,
}
impl SupportCell {
    pub const fn new(subject: ScopeId, interval: TimeInterval) -> Self { Self { subject, interval } }
    pub fn subject(&self) -> &ScopeId { &self.subject }
    pub const fn interval(&self) -> TimeInterval { self.interval }
}

/// A canonical set, with touching/overlapping intervals merged only within the
/// same subject. Counting coverage never duplicates overlapping cells.
#[derive(Clone, Debug, Eq, PartialEq, Default)]
pub struct Support { cells: Vec<SupportCell> }
impl Support {
    pub fn new(mut cells: Vec<SupportCell>) -> Result<Self, ClaimError> {
        if cells.len() > MAX_SUPPORT_CELLS {
            return Err(ClaimError::invalid("support", "too many cells"));
        }
        cells.sort();
        let mut out: Vec<SupportCell> = Vec::new();
        for cell in cells {
            if let Some(last) = out.last_mut()
                && last.subject == cell.subject && cell.interval.start() <= last.interval.end() {
                last.interval = TimeInterval::new(last.interval.start(), last.interval.end().max(cell.interval.end()))?;
                continue;
            }
            out.push(cell);
        }
        Ok(Self { cells: out })
    }
    pub fn empty() -> Self { Self::default() }
    pub fn cells(&self) -> &[SupportCell] { &self.cells }
    pub fn is_empty(&self) -> bool { self.cells.is_empty() }
    pub fn union(&self, other: &Self) -> Result<Self, ClaimError> {
        let count = self.cells.len().checked_add(other.cells.len()).ok_or(ClaimError::Arithmetic)?;
        if count > MAX_SUPPORT_CELLS {
            return Err(ClaimError::invalid("support", "too many cells before union"));
        }
        Self::new(self.cells.iter().chain(&other.cells).cloned().collect())
    }
    pub fn intersection(&self, other: &Self) -> Result<Self, ClaimError> {
        let (mut i, mut j) = (0, 0);
        let mut cells = Vec::new();
        while let (Some(a), Some(b)) = (self.cells.get(i), other.cells.get(j)) {
            match a.subject.cmp(&b.subject) {
                std::cmp::Ordering::Less => i += 1,
                std::cmp::Ordering::Greater => j += 1,
                std::cmp::Ordering::Equal => {
                    if let Some(interval) = a.interval.intersection(b.interval) {
                        cells.push(SupportCell::new(a.subject.clone(), interval));
                    }
                    if a.interval.end() <= b.interval.end() { i += 1; } else { j += 1; }
                }
            }
        }
        Self::new(cells)
    }
    pub fn difference(&self, other: &Self) -> Result<Self, ClaimError> {
        let mut cells = Vec::new();
        let mut j = 0;
        for a in &self.cells {
            let mut start = a.interval.start();
            while j < other.cells.len() && (other.cells[j].subject < a.subject
                || (other.cells[j].subject == a.subject && other.cells[j].interval.end() <= start)) { j += 1; }
            let mut k = j;
            while let Some(b) = other.cells.get(k) {
                if b.subject != a.subject || b.interval.start() >= a.interval.end() { break; }
                if start < b.interval.start() {
                    cells.push(SupportCell::new(a.subject.clone(), TimeInterval::new(start, b.interval.start())?));
                }
                start = start.max(b.interval.end());
                if start >= a.interval.end() { break; }
                k += 1;
            }
            if start < a.interval.end() {
                cells.push(SupportCell::new(a.subject.clone(), TimeInterval::new(start, a.interval.end())?));
            }
        }
        Self::new(cells)
    }
    pub fn is_subset_of(&self, other: &Self) -> Result<bool, ClaimError> { Ok(self.difference(other)?.is_empty()) }
    pub fn seconds(&self) -> Result<u128, ClaimError> {
        self.cells.iter().try_fold(0_u128, |sum, cell| sum.checked_add(cell.interval.seconds() as u128).ok_or(ClaimError::Arithmetic))
    }
    pub fn shift_seconds(&self, delta: i64) -> Result<Self, ClaimError> {
        Self::new(self.cells.iter().map(|cell| {
            Ok(SupportCell::new(cell.subject.clone(), TimeInterval::new(
                cell.interval.start().checked_add_seconds(delta)?,
                cell.interval.end().checked_add_seconds(delta)?,
            )?))
        }).collect::<Result<Vec<_>, ClaimError>>()?)
    }
}

/// A separately admitted imputation's scope and witness. This retains the
/// external proof reference; it does not qualify an imputation by itself.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ImputedSupport {
    pub transform: TransformId,
    pub witness: Digest,
    pub support: Support,
}

/// A disjoint partition of declared support. Missing coverage is calculated;
/// callers cannot set a measured/missing fraction independently of the sets.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Coverage {
    domain: Support,
    measured: Support,
    imputed: Vec<ImputedSupport>,
    missing: Support,
}
impl Coverage {
    pub fn new(domain: Support, measured: Support, mut imputed: Vec<ImputedSupport>) -> Result<Self, ClaimError> {
        if domain.is_empty() || !measured.is_subset_of(&domain)? {
            return Err(refuse(RefusalCode::SupportMismatch, "NL-2", "measured support must be inside a nonempty declared domain"));
        }
        if imputed.len() > MAX_SUPPORT_CELLS {
            return Err(ClaimError::invalid("imputed", "too many imputation records"));
        }
        // Empty intersections contain no imputed mass and must not demote
        // otherwise measured coverage or retain a nonmaterial qualification.
        imputed.retain(|row| !row.support.is_empty());
        let count = imputed.iter().try_fold(0_usize, |sum, row|
            sum.checked_add(row.support.cells().len()).ok_or(ClaimError::Arithmetic))?;
        if count > MAX_SUPPORT_CELLS {
            return Err(ClaimError::invalid("imputed", "too many imputed cells"));
        }
        if imputed.iter().any(|row| row.witness.as_bytes().iter().all(|byte| *byte == 0)) {
            return Err(refuse(RefusalCode::Laundering, "NL-2", "material imputation needs its admitted witness"));
        }
        imputed.sort_by(|a, b| (&a.transform, a.witness).cmp(&(&b.transform, b.witness)));
        let mut occupied = measured.clone();
        for row in &imputed {
            if !row.support.is_subset_of(&domain)? || !row.support.intersection(&occupied)?.is_empty() {
                return Err(refuse(RefusalCode::SupportMismatch, "NL-2", "imputed coverage overlaps known coverage or invents support"));
            }
            occupied = occupied.union(&row.support)?;
        }
        let missing = domain.difference(&occupied)?;
        Ok(Self { domain, measured, imputed, missing })
    }
    pub fn measured(domain: Support, measured: Support) -> Result<Self, ClaimError> { Self::new(domain, measured, Vec::new()) }
    pub fn complete(domain: Support) -> Result<Self, ClaimError> { Self::measured(domain.clone(), domain) }
    pub fn domain(&self) -> &Support { &self.domain }
    pub fn measured_support(&self) -> &Support { &self.measured }
    pub fn imputed(&self) -> &[ImputedSupport] { &self.imputed }
    pub fn missing(&self) -> &Support { &self.missing }
    pub fn measured_fraction(&self) -> Result<Rational, ClaimError> {
        let numerator = i128::try_from(self.measured.seconds()?).map_err(|_| ClaimError::Arithmetic)?;
        Ok(Rational::new(numerator, self.domain.seconds()?)?)
    }
    pub fn known_support(&self) -> Result<Support, ClaimError> { self.domain.difference(&self.missing) }
    pub(crate) fn restrict(&self, domain: Support) -> Result<Self, ClaimError> {
        Self::new(domain.clone(), self.measured.intersection(&domain)?,
            self.imputed.iter().map(|row| Ok(ImputedSupport {
                transform: row.transform.clone(), witness: row.witness,
                support: row.support.intersection(&domain)?,
            })).collect::<Result<Vec<_>, ClaimError>>()?)
    }
    pub(crate) fn union(inputs: &[&Self], domain: Support) -> Result<Self, ClaimError> {
        let mut measured = Support::empty();
        let mut grouped: BTreeMap<(TransformId, Digest), Support> = BTreeMap::new();
        for input in inputs {
            measured = measured.union(&input.measured)?;
            for row in &input.imputed {
                let key = (row.transform.clone(), row.witness);
                let previous = grouped.remove(&key).unwrap_or_default();
                grouped.insert(key, previous.union(&row.support)?);
            }
        }
        measured = measured.intersection(&domain)?;
        let imputed = grouped.into_iter().map(|((transform, witness), support)| {
            Ok(ImputedSupport { transform, witness, support: support.intersection(&domain)?.difference(&measured)? })
        }).collect::<Result<Vec<_>, ClaimError>>()?;
        Self::new(domain, measured, imputed)
    }
    pub(crate) fn pointwise(inputs: &[&Self], domain: Support, transform: TransformId, witness: Digest) -> Result<Self, ClaimError> {
        let mut measured = domain.clone();
        let mut known = domain.clone();
        for input in inputs {
            measured = measured.intersection(&input.measured)?;
            known = known.intersection(&input.known_support()?)?;
        }
        let imputed = known.difference(&measured)?;
        let imputed = if imputed.is_empty() { Vec::new() }
            else { vec![ImputedSupport { transform, witness, support: imputed }] };
        Self::new(domain, measured, imputed)
    }
    pub(crate) fn shifted(&self, delta: i64) -> Result<Self, ClaimError> {
        Self::new(self.domain.shift_seconds(delta)?, self.measured.shift_seconds(delta)?,
            self.imputed.iter().map(|row| Ok(ImputedSupport {
                transform: row.transform.clone(), witness: row.witness, support: row.support.shift_seconds(delta)?,
            })).collect::<Result<Vec<_>, ClaimError>>()?)
    }
}

/// Exact values at indivisible source cells. Partial overlaps are deliberately
/// refused: subdividing a daily total would need a qualified time-profile map.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ExactSeries<K: Kind> { values: BTreeMap<SupportCell, ExactQty<K>> }
impl<K: Kind> ExactSeries<K> {
    pub fn new(values: Vec<(SupportCell, ExactQty<K>)>) -> Result<Self, ClaimError> {
        if values.is_empty() || values.len() > MAX_SUPPORT_CELLS {
            return Err(ClaimError::invalid("series", "expected 1..100000 exact source cells"));
        }
        let mut result: BTreeMap<SupportCell, ExactQty<K>> = BTreeMap::new();
        for (cell, value) in values {
            if let Some(first) = result.values().next()
                && first.basis_row() != value.basis_row() {
                return Err(refuse(RefusalCode::BasisMismatch, "NL-19", "series members have different registered bases"));
            }
            if let Some(previous) = result.get(&cell) {
                if previous.as_rational()? != value.as_rational()? {
                    return Err(refuse(RefusalCode::Conflicted, "NL-5", "overlapping cells have unequal exact quantities"));
                }
                // Same value but different source precision is not silently discarded.
                if previous != &value {
                    return Err(refuse(RefusalCode::SupportMismatch, "NL-2", "overlap requires matching quantity precision or an explicit reconciliation"));
                }
            } else { result.insert(cell, value); }
        }
        let mut previous: Option<&SupportCell> = None;
        for cell in result.keys() {
            if let Some(a) = previous
                && a.subject == cell.subject && a.interval.intersection(cell.interval).is_some() {
                return Err(refuse(RefusalCode::SupportMismatch, "NL-2", "partial overlapping totals need a qualified resampling rule"));
            }
            previous = Some(cell);
        }
        Ok(Self { values: result })
    }
    pub fn values(&self) -> &BTreeMap<SupportCell, ExactQty<K>> { &self.values }
    pub fn support(&self) -> Result<Support, ClaimError> { Support::new(self.values.keys().cloned().collect()) }
    pub fn coverage_over(&self, domain: Support) -> Result<Coverage, ClaimError> { Coverage::measured(domain, self.support()?) }
}
impl<K: AdditiveKind> ExactSeries<K> {
    pub fn total(&self) -> Result<ExactQty<K>, ClaimError> {
        if K::ID == fpline_units::KindId::Fraction { return Err(refuse(RefusalCode::NonAdditiveAggregate, "NL-2", "fractional attributes require their registered weighted mixing rule")); }
        let mut values = self.values.values();
        let first = values.next().ok_or_else(|| ClaimError::invalid("series", "empty series"))?.clone();
        values.try_fold(first, |sum, value| Ok(sum.checked_add(value)?))
    }
}
pub fn additive_union<K: AdditiveKind>(inputs: &[&ExactSeries<K>]) -> Result<ExactSeries<K>, ClaimError> {
    if K::ID == fpline_units::KindId::Fraction { return Err(refuse(RefusalCode::NonAdditiveAggregate, "NL-2", "fractional attributes require their registered weighted mixing rule")); }
    if inputs.len() > MAX_SUPPORT_CELLS {
        return Err(ClaimError::invalid("series", "too many material input series"));
    }
    let count = inputs.iter().try_fold(0_usize, |sum, series|
        sum.checked_add(series.values.len()).ok_or(ClaimError::Arithmetic))?;
    if count > MAX_SUPPORT_CELLS {
        return Err(ClaimError::invalid("series", "too many source cells before aggregation"));
    }
    ExactSeries::new(inputs.iter().flat_map(|series| series.values.iter().map(|(cell, value)| (cell.clone(), value.clone()))).collect())
}

