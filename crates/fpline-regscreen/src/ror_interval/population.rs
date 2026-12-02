use super::*;
use std::cmp::Ordering;

/// The domain boundary is strict: C1 must exceed USD 50 million.
pub const MIN_C1_RATE_BASE_USD_MINOR: i128 = 5_000_000_000;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ReturnInterval { pub lower: Rational, pub upper: Rational }

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ReturnEligibility {
    Eligible,
    ExcludedC1AtOrBelowFloor,
    RefusedIncomplete,
    UndecidableConstructionsBelowThree,
}
impl ReturnEligibility {
    pub const fn refusal_code(self) -> Option<u16> {
        match self { Self::RefusedIncomplete => Some(270), _ => None }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct PopulationMedian { pub value: Rational, pub population: usize }

/// Rank one is the highest return. Ties occupy an explicit position span; no
/// CID ordering silently breaks a tie or manufactures a precise decile.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ReturnRank {
    pub best_position: usize,
    pub worst_position: usize,
    pub population: usize,
    pub best_decile: u8,
    pub worst_decile: u8,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum RankRefusal {
    IntervalUnavailable,
    IncompletePopulation,
    SpansMedian { construction: Construction, median: Rational },
}
impl RankRefusal { pub const fn refusal_code(&self) -> u16 { 271 } }

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ReturnMemberView {
    pub respondent: FilingRespondent,
    pub constructions: BTreeMap<Construction, Result<ComputedReturn, ConstructionUnavailable>>,
    pub eligibility: ReturnEligibility,
    pub interval: Option<ReturnInterval>,
    pub rank: Result<BTreeMap<Construction, ReturnRank>, RankRefusal>,
}

pub(super) fn member(respondent: FilingRespondent,
    constructions: BTreeMap<Construction, Result<ComputedReturn, ConstructionUnavailable>>)
    -> Result<ReturnMemberView, ReturnError> {
    let c1 = constructions.get(&Construction::C1)
        .ok_or(ReturnError::Invalid("missing C1 construction result"))?;
    let eligibility = match c1 {
        Ok(value) if compare(value.rate_base_usd_minor, Rational::from_integer(MIN_C1_RATE_BASE_USD_MINOR))
            != Ordering::Greater => ReturnEligibility::ExcludedC1AtOrBelowFloor,
        Err(ConstructionUnavailable::NonpositiveRateBase { .. }) => ReturnEligibility::ExcludedC1AtOrBelowFloor,
        Err(_) => ReturnEligibility::RefusedIncomplete,
        Ok(_) => {
            if constructions.values().filter(|value| value.is_ok()).count() >= 3 { ReturnEligibility::Eligible }
            else if constructions.values().any(|value| matches!(value, Err(reason)
                if !matches!(reason, ConstructionUnavailable::NonpositiveRateBase { .. }))) {
                ReturnEligibility::RefusedIncomplete
            } else { ReturnEligibility::UndecidableConstructionsBelowThree }
        },
    };
    let interval = if eligibility == ReturnEligibility::Eligible {
        let mut values: Vec<_> = constructions.values().filter_map(|value|
            value.as_ref().ok().map(|value| value.return_fraction)).collect();
        values.sort_by(|a, b| compare(*a, *b));
        Some(ReturnInterval { lower: values[0], upper: values[values.len() - 1] })
    } else { None };
    Ok(ReturnMemberView { respondent, constructions, eligibility, interval,
        rank: Err(RankRefusal::IntervalUnavailable) })
}

pub(super) fn rank(rows: &mut [ReturnMemberView], cards: &[ConstructionCard])
    -> Result<(BTreeMap<Construction, PopulationMedian>, usize, usize, usize), ReturnError> {
    let eligible = rows.iter().filter(|row| row.eligibility == ReturnEligibility::Eligible).count();
    let excluded = rows.iter().filter(|row| row.eligibility == ReturnEligibility::ExcludedC1AtOrBelowFloor).count();
    let unavailable = rows.len() - eligible - excluded;
    let mut values = BTreeMap::<Construction, Vec<Rational>>::new();
    let mut medians = BTreeMap::new();
    for card in cards {
        let mut population: Vec<_> = rows.iter().filter(|row| row.eligibility == ReturnEligibility::Eligible)
            .filter_map(|row| row.constructions.get(&card.construction)?.as_ref().ok())
            .map(|result| result.return_fraction).collect();
        population.sort_by(|a, b| compare(*a, *b));
        let n = population.len();
        if n != 0 {
            let value = if n % 2 == 1 { population[n / 2] }
                else { population[n / 2 - 1].checked_div(Rational::from_integer(2))?
                    .checked_add(population[n / 2].checked_div(Rational::from_integer(2))?)? };
            medians.insert(card.construction, PopulationMedian { value, population: n });
        }
        values.insert(card.construction, population);
    }
    // A stated population cannot silently shrink to whichever input rows happen
    // to be usable. Per-construction medians remain diagnostics with denominators;
    // ranks require the same complete eligible cohort for every declared card.
    let complete = unavailable == 0 && eligible != 0 && medians.len() == cards.len()
        && medians.values().all(|median| median.population == eligible);
    for row in rows {
        let Some(interval) = row.interval else { continue; };
        if !complete { row.rank = Err(RankRefusal::IncompletePopulation); continue; }
        if let Some((kind, median)) = medians.iter().find(|(_, median)|
            compare(interval.lower, median.value) != Ordering::Greater
                && compare(median.value, interval.upper) != Ordering::Greater) {
            row.rank = Err(RankRefusal::SpansMedian { construction: *kind, median: median.value });
            continue;
        }
        let mut ranks = BTreeMap::new();
        for (kind, population) in &values {
            let own = row.constructions.get(kind).and_then(|value| value.as_ref().ok())
                .ok_or(ReturnError::Invalid("incomplete rankable construction"))?.return_fraction;
            let less = population.partition_point(|value| compare(*value, own) == Ordering::Less);
            let through_equal = population.partition_point(|value| compare(*value, own) != Ordering::Greater);
            let greater = population.len() - through_equal;
            let equal = through_equal - less;
            let best = greater + 1;
            let worst = greater + equal;
            let decile = |position: usize| -> u8 {
                // n <= MAX_RETURN_MEMBERS; multiplication is bounded by 40960.
                ((10 * position).div_ceil(population.len())) as u8
            };
            ranks.insert(*kind, ReturnRank { best_position: best, worst_position: worst,
                population: population.len(), best_decile: decile(best), worst_decile: decile(worst) });
        }
        row.rank = Ok(ranks);
    }
    Ok((medians, eligible, excluded, unavailable))
}

/// Compare reduced exact ratios across the full i128/u128 boundary without a
/// cross product that could overflow. Euclidean quotients reverse order after
/// each reciprocal; zero remainders terminate the continued-fraction comparison.
pub(super) fn compare(a: Rational, b: Rational) -> Ordering {
    let sign = a.numerator().signum().cmp(&b.numerator().signum());
    if sign != Ordering::Equal { return sign; }
    let (mut an, mut ad) = (a.numerator().unsigned_abs(), a.denominator());
    let (mut bn, mut bd) = (b.numerator().unsigned_abs(), b.denominator());
    let mut reverse = a.numerator() < 0;
    loop {
        let order = (an / ad).cmp(&(bn / bd));
        if order != Ordering::Equal { return if reverse { order.reverse() } else { order }; }
        let (ar, br) = (an % ad, bn % bd);
        if ar == 0 || br == 0 {
            let order = ar.cmp(&br);
            return if reverse { order.reverse() } else { order };
        }
        (an, ad, bn, bd) = (ad, ar, bd, br);
        reverse = !reverse;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ratio_order_retains_full_width_extremes_and_signs() {
        let a = Rational::new(i128::MAX, u128::MAX).unwrap();
        let b = Rational::new(i128::MAX - 1, u128::MAX - 1).unwrap();
        assert_eq!(compare(a, b), Ordering::Greater);
        assert_eq!(compare(a.checked_neg().unwrap(), b.checked_neg().unwrap()), Ordering::Less);
        assert_eq!(compare(Rational::from_integer(i128::MIN), Rational::from_integer(-1)), Ordering::Less);
        assert_eq!(compare(Rational::ZERO, Rational::new(1, u128::MAX).unwrap()), Ordering::Less);
        assert_eq!(compare(Rational::new(-1, u128::MAX).unwrap(), Rational::ZERO), Ordering::Less);
        assert_eq!(compare(Rational::new(1, 2).unwrap(), Rational::new(2, 4).unwrap()), Ordering::Equal);
    }
}
