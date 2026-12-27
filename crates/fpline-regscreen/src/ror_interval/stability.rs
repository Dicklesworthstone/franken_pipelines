//! BD-120. Annual T-4 diagnostics for one authorized population.
//!
//! OPEN-GYM-STAT-2 still governs the tie, denominator and multi-year rules.
//! This module measures the proposed convention without granting rank authority.

use super::{
    Construction, FilingRespondent, Rational, ReturnEligibility, ReturnPopulationView, ScopeId,
    population::compare,
};
use std::collections::{BTreeMap, BTreeSet};

pub const RULES_VERSION: &str = "fpline.ror-stability/1";
pub const FAMILIES: [Construction; 3] = [Construction::C1, Construction::C2, Construction::C3];

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum StabilityGap {
    NoEligibleMembers,
    IncompleteConstructions,
    DifferentNumerator,
    CohortMismatch,
}

/// Decile 1 is the top. Equal returns span all possible boundary deciles.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct DecileRange {
    pub best: u8,
    pub worst: u8,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct MembershipChange {
    pub intersection: usize,
    pub union: usize,
}

impl MembershipChange {
    /// Strictly greater than 50% churn. Equality does not trip T-4.
    pub fn exceeds_half(self) -> bool {
        self.intersection < self.union.div_ceil(2)
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct StabilityReport {
    pub population: usize,
    /// C1, C2 and C3, in that order.
    pub top_counts: [usize; 3],
    /// C1/C2, C1/C3 and C2/C3, respectively.
    pub pairs: [MembershipChange; 3],
    pub all: MembershipChange,
    /// Envelope over all three constructions, including boundary ties.
    pub deciles: BTreeMap<ScopeId, DecileRange>,
}

impl ReturnPopulationView {
    /// Compute on the already disclosed, frozen cohort. Optional constructions
    /// cannot substitute for a missing required value or alter T-4 membership.
    pub fn stability(&self) -> Result<StabilityReport, StabilityGap> {
        let spec = self.mapping.spec();
        let base = &spec.cards[0]; // mapping requires sorted C1, C2 and C3
        if spec.cards.iter().take(3).any(|card| {
            card.noi_definition != base.noi_definition
                || card.operating_income != base.operating_income
                || card.tax_regime != base.tax_regime
        }) {
            return Err(StabilityGap::DifferentNumerator);
        }
        let mut remaining: BTreeSet<_> = spec
            .members
            .iter()
            .map(|member| &member.respondent)
            .collect();
        let mut cohort = Vec::with_capacity(spec.members.len());
        for member in &self.rows {
            if !remaining.remove(&member.respondent) {
                return Err(StabilityGap::CohortMismatch);
            }
            if member.eligibility == ReturnEligibility::ExcludedC1AtOrBelowFloor {
                continue;
            }
            let FilingRespondent::Cid(cid) = &member.respondent else {
                return Err(StabilityGap::CohortMismatch);
            };
            let [Some(c1), Some(c2), Some(c3)] = FAMILIES.map(|kind| {
                member
                    .constructions
                    .get(&kind)
                    .and_then(|value| value.as_ref().ok())
            }) else {
                return Err(StabilityGap::IncompleteConstructions);
            };
            if c1.operating_income_usd_minor != c2.operating_income_usd_minor
                || c1.operating_income_usd_minor != c3.operating_income_usd_minor
            {
                return Err(StabilityGap::DifferentNumerator);
            }
            cohort.push((
                cid,
                [c1.return_fraction, c2.return_fraction, c3.return_fraction],
            ));
        }
        if !remaining.is_empty() || cohort.len() != self.eligible_population {
            return Err(StabilityGap::CohortMismatch);
        }
        measure(&cohort)
    }
}

#[allow(clippy::needless_range_loop)]
fn measure(cohort: &[(&ScopeId, [Rational; 3])]) -> Result<StabilityReport, StabilityGap> {
    let n = cohort.len();
    if n == 0 {
        return Err(StabilityGap::NoEligibleMembers);
    }

    // Linear inclusive percentile: in descending order the cutoff lies at
    // index (n-1)*d/10. Returns on or above it occupy indices through floor
    // of that index, extended through ties. Inverting gives the first decile
    // containing a position. No interpolation arithmetic on filing amounts.
    let decile = |index: usize| ((10 * index).div_ceil(n - 1).max(1)) as u8;
    let mut spans = vec![DecileRange { best: 10, worst: 1 }; n];
    let mut membership = vec![0u8; n];
    let mut order: Vec<_> = (0..n).collect();
    for family in 0..3 {
        let rate = |index: usize| cohort[index].1[family];
        order.sort_unstable_by(|&a, &b| compare(rate(b), rate(a)));
        let mut i = 0;
        while i < n {
            let mut end = i + 1;
            while end < n && rate(order[end]) == rate(order[i]) {
                end += 1;
            }
            // A singleton is necessarily in every top set, with no information
            // about its decile relative to another filer.
            let (best, worst) = if n == 1 {
                (1, 10)
            } else {
                (decile(i), decile(end - 1))
            };
            for &index in &order[i..end] {
                if best == 1 {
                    membership[index] |= 1 << family;
                }
                spans[index].best = spans[index].best.min(best);
                spans[index].worst = spans[index].worst.max(worst);
            }
            i = end;
        }
    }
    let change = |mask: u8| MembershipChange {
        intersection: membership
            .iter()
            .filter(|&&bits| bits & mask == mask)
            .count(),
        union: membership.iter().filter(|&&bits| bits & mask != 0).count(),
    };
    Ok(StabilityReport {
        population: n,
        top_counts: [1, 2, 4].map(|mask| change(mask).union),
        pairs: [3, 5, 6].map(change),
        all: change(7),
        deciles: cohort
            .iter()
            .zip(spans)
            .map(|(row, span)| (row.0.clone(), span))
            .collect(),
    })
}
