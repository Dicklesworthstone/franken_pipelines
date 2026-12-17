//! Explicit, conditional collections only. The schedule does not establish
//! an order, prove collection, select rates or change the retained calendar.
use super::super::{RateCaseKind, RateCaseState, req_date, req_str};
use super::{
    Bounds, CashComparison, JsonValue as J, Portfolio, RateCaseRecord, RefundExposureKind,
    RegHazardError, invalid, json, usd,
};
use crate::billing::{Refusal, refund::accrue_collections};
use fpline_core::hash::{Digest, hash};
use fpline_money::{Money, Rational as Q};
use fpline_time::CivilDate;
use std::collections::BTreeMap;

type Result<T> = std::result::Result<T, RegHazardError>;
type Rates = BTreeMap<(i32, u8), Q>;
type Volumes = BTreeMap<CivilDate, u64>;

#[derive(Debug, Eq, PartialEq)]
pub struct ClaimAccrual {
    pub claim_id: String,
    pub interest: Bounds,
    pub total: Bounds,
}

#[derive(Debug, Eq, PartialEq)]
pub struct PortfolioAccrual {
    pub input_digest: Digest,
    pub through: CivilDate,
    pub claims: Vec<ClaimAccrual>,
    pub interest: Bounds,
    pub total: Bounds,
    pub cash: Option<CashComparison>,
    pub first_shortfall_low: Option<CivilDate>,
    pub first_shortfall_high: Option<CivilDate>,
}

fn fields(row: &J, names: &[&str]) -> Result<()> {
    if !matches!(row, J::Object(pairs) if pairs.len() == names.len()
        && names.iter().all(|k| row.get(k).is_some()))
    {
        return Err(invalid(
            "accrual",
            &format!("expected exactly {}", names.join(", ")),
        ));
    }
    Ok(())
}

fn rows<'a>(root: &'a J, field: &'static str, limit: usize) -> Result<&'a [J]> {
    match root.get(field) {
        Some(J::Array(items)) if (1..=limit).contains(&items.len()) => Ok(items),
        _ => Err(invalid(field, &format!("expected 1 to {limit} records"))),
    }
}

fn number(row: &J, field: &'static str) -> Result<u64> {
    if let Some(J::Number(n)) = row.get(field)
        && let Ok(value) = n.parse::<u64>()
    {
        return Ok(value);
    }
    Err(invalid(field, "expected a nonnegative integer"))
}

fn quarter(day: CivilDate) -> (i32, u8) {
    (day.year(), (day.month() - 1) / 3 + 1)
}

fn rates(root: &J, first: CivilDate, through: CivilDate) -> Result<Rates> {
    let mut rates = Rates::new();
    let start = quarter(first);
    let end = quarter(through);
    for row in rows(root, "prime", 42)? {
        fields(row, &["year", "quarter", "annual_bps"])?;
        let year = number(row, "year")?;
        let q = number(row, "quarter")?;
        if !(1..=9999).contains(&year) || !(1..=4).contains(&q) {
            return Err(invalid(
                "prime",
                "use a calendar year and quarter 1 through 4",
            ));
        }
        let key = (year as i32, q as u8);
        let rate = Q::new(i128::from(number(row, "annual_bps")?), 10_000)
            .map_err(|_| invalid("annual_bps", "rate out of range"))?;
        if key < start || key > end || rates.insert(key, rate).is_some() {
            return Err(invalid("prime", "duplicate or out-of-window rate"));
        }
    }
    let count = (end.0 - start.0) * 4 + i32::from(end.1) - i32::from(start.1) + 1;
    if rates.len() != count as usize {
        return Err(invalid(
            "prime",
            "supply one annual rate per quarter from first collection through cut",
        ));
    }
    Ok(rates)
}

fn volumes(root: &J, through: CivilDate) -> Result<BTreeMap<String, Volumes>> {
    let mut claims = BTreeMap::new();
    let mut budget = 100_000;
    for row in rows(root, "collections", 4096)? {
        fields(row, &["claim_id", "from", "through", "daily_dth"])?;
        let id = req_str(row, "claim_id")?;
        let mut day = req_date(row, "from")?;
        let end = req_date(row, "through")?;
        let dth = number(row, "daily_dth")?;
        let span = through.unix_days() - day.unix_days() + 1;
        if dth == 0 || day > end || end > through || span > 3660 {
            return Err(invalid(
                "collections",
                "use positive daily Dth in ordered intervals within 3660 days ending at the cut",
            ));
        }
        let days = claims.entry(id).or_insert_with(Volumes::new);
        // Bound the number of accrual days, including gaps after collections.
        let previous = days
            .first_key_value()
            .map_or(0, |(first, _)| through.unix_days() - first.unix_days() + 1);
        budget -= (span - previous).max(0);
        if budget < 0 {
            return Err(invalid("collections", "exceeds 100000 claim-days"));
        }
        loop {
            if days.insert(day, dth).is_some() {
                return Err(invalid(
                    "collections",
                    "overlapping collection days for the same claim",
                ));
            }
            if day == end {
                break;
            }
            day = day
                .checked_add_days(1)
                .map_err(|_| invalid("collections", "invalid day"))?;
        }
    }
    Ok(claims)
}

fn validate_days(
    case: &RateCaseRecord,
    days: &Volumes,
    through: CivilDate,
    dth: u64,
) -> Result<()> {
    if matches!(
        case.kind,
        RateCaseKind::OilIndex | RateCaseKind::OilCostOfService
    ) {
        return Err(invalid(
            "kind",
            "the gas refund interest illustration cannot price oil proceedings",
        ));
    }
    let billed = days.values().try_fold(0u64, |sum, &v| sum.checked_add(v));
    if billed != Some(dth) || dth == 0 {
        return Err(invalid(
            "daily_dth",
            &format!("reconcile total Dth to {} for {}", dth, case.case_id),
        ));
    }
    // A last-match lookup would silently accept competing states. Count the
    // effective rows known at the cut, independent of calendar input order.
    for &day in days.keys() {
        let mut active = case.states.iter().filter(|s| {
            s.known_at <= through
                && s.effective_from <= day
                && s.effective_to.is_none_or(|end| day < end)
        });
        if !matches!(
            active.next().map(|s| &s.state),
            Some(RateCaseState::EffectiveSubjectToRefund)
        ) || active.next().is_some()
        {
            return Err(invalid(
                "collections",
                &format!(
                    "{} needs one effective_subject_to_refund state on {day} known by {through}",
                    case.case_id
                ),
            ));
        }
    }
    Ok(())
}

fn overflow() -> RegHazardError {
    invalid(
        "accrual",
        "amount or compounded fraction exceeds exact arithmetic range",
    )
}

#[derive(Default)]
struct Endpoint {
    daily: BTreeMap<CivilDate, i128>,
}

impl Endpoint {
    fn add(
        &mut self,
        principal: Money,
        dth: u64,
        days: &Volumes,
        rates: &Rates,
        cut: CivilDate,
    ) -> Result<Money> {
        // Derive the spread from the existing floored endpoint. The total
        // billed volume was reconciled before allocating cents to days.
        let spread = principal.minor() / i128::from(dth);
        let collections = days
            .iter()
            .map(|(&day, &qty)| (day, Q::from_integer(spread * i128::from(qty))))
            .collect();
        let (allocated, total) = accrue_collections(&collections, rates, cut, |date, amount| {
            let sum = self.daily.entry(date).or_default();
            *sum = sum.checked_add(amount.minor()).ok_or(Refusal(103))?;
            Ok(())
        })
        .map_err(|_| overflow())?;
        if allocated != principal {
            return Err(invalid(
                "collections",
                "daily principal differs from the claim",
            ));
        }
        Ok(total)
    }

    fn first_shortfall(&self, reserve: Option<Money>) -> Option<CivilDate> {
        let cash = reserve?.minor();
        self.daily
            .iter()
            .find_map(|(&day, &total)| (total > cash).then_some(day))
    }
}

impl Portfolio {
    /// Price all selected quantified claims together or refuse the scenario.
    pub fn accrue(&self, input: &[u8]) -> Result<PortfolioAccrual> {
        let principal = self
            .total()
            .filter(|_| self.quantified > 0)
            .ok_or_else(|| {
                invalid(
                    "accrual",
                    "select a complete portfolio with quantified claims",
                )
            })?;
        let root = json::parse(input).map_err(|_| invalid("accrual", "invalid schedule JSON"))?;
        fields(
            &root,
            &[
                "schema",
                "calendar_input_digest",
                "through",
                "prime",
                "collections",
            ],
        )?;
        if req_str(&root, "schema")? != "fpline.refund.accrual/1" {
            return Err(invalid("schema", "expected fpline.refund.accrual/1"));
        }
        if req_str(&root, "calendar_input_digest")? != self.input_digest.to_hex() {
            return Err(invalid(
                "calendar_input_digest",
                "pin the input_digest of these exact calendar bytes",
            ));
        }
        let through = req_date(&root, "through")?;
        let mut schedules = volumes(&root, through)?;
        let first = schedules
            .values()
            .filter_map(|days| days.keys().next())
            .min()
            .ok_or_else(|| invalid("collections", "no collections"))?;
        let prime = rates(&root, *first, through)?;
        let mut claims = Vec::new();
        let (mut low, mut high) = (Endpoint::default(), Endpoint::default());
        for case in &self.cases {
            let claim = case
                .exposure
                .as_ref()
                .ok_or_else(|| invalid("exposure", "missing claim"))?;
            let RefundExposureKind::SubjectToRefundRange {
                billing_determinants_dth: dth,
                ..
            } = &claim.kind
            else {
                continue;
            };
            let days = schedules.remove(&claim.claim_id).ok_or_else(|| {
                invalid("collections", &format!("missing claim {}", claim.claim_id))
            })?;
            validate_days(case, &days, through, *dth)?;
            let bounds = claim
                .kind
                .principal_bounds()
                .ok_or_else(|| invalid("exposure", "missing principal"))?;
            let lo = low.add(bounds.low, *dth, &days, &prime, through)?;
            let hi = high.add(bounds.high, *dth, &days, &prime, through)?;
            claims.push(ClaimAccrual {
                claim_id: claim.claim_id.clone(),
                interest: Bounds {
                    low: lo.checked_sub(bounds.low).map_err(|_| overflow())?,
                    high: hi.checked_sub(bounds.high).map_err(|_| overflow())?,
                },
                total: Bounds { low: lo, high: hi },
            });
        }
        if !schedules.is_empty() {
            return Err(invalid(
                "collections",
                "include only quantified claims in the selected portfolio",
            ));
        }
        let total = Bounds {
            low: usd(*low.daily.get(&through).ok_or_else(overflow)?),
            high: usd(*high.daily.get(&through).ok_or_else(overflow)?),
        };
        Ok(PortfolioAccrual {
            input_digest: hash(
                &json::encode_sorted(&root)
                    .map_err(|_| invalid("accrual", "cannot encode schedule"))?,
            ),
            through,
            claims,
            total,
            interest: Bounds {
                low: total
                    .low
                    .checked_sub(principal.low)
                    .map_err(|_| overflow())?,
                high: total
                    .high
                    .checked_sub(principal.high)
                    .map_err(|_| overflow())?,
            },
            cash: self.reserve.map(|reserve| total.compare(reserve)),
            first_shortfall_low: low.first_shortfall(self.reserve),
            first_shortfall_high: high.first_shortfall(self.reserve),
        })
    }
}
