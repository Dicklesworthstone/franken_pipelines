//! Conditional principal for a single supplied rate-calendar snapshot.
//! Interest requires an explicit pinned schedule. No legal determination,
//! probability weighting or balance posting.
mod accrual;
use super::{JsonValue, RateCaseRecord, RefundExposureKind, RegHazardError, json, parse_calendar};
pub use accrual::{ClaimAccrual, PortfolioAccrual};
use fpline_core::hash::{Digest, hash};
use fpline_money::{Ccy, Money};
use std::collections::{BTreeMap, BTreeSet};

fn invalid(field: &'static str, detail: &str) -> RegHazardError {
    RegHazardError::InvalidInput {
        field,
        detail: detail.into(),
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Bounds {
    pub low: Money,
    pub high: Money,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct CashComparison {
    /// Reserve less exposure. The low end uses the HIGH exposure scenario.
    pub headroom: Bounds,
    pub shortfall: Bounds,
}

#[derive(Debug)]
pub struct Portfolio {
    pub snapshot: String,
    pub calendar_digest: Digest,
    pub input_digest: Digest,
    pub calendar_cases: usize,
    pub cases: Vec<RateCaseRecord>,
    pub quantified: usize,
    pub prospective_only: usize,
    pub withheld: usize,
    pub supported: Bounds,
    pub reserve: Option<Money>,
}

impl Portfolio {
    pub fn total(&self) -> Option<Bounds> {
        (self.withheld == 0).then_some(self.supported)
    }

    pub fn cash_comparison(&self) -> Option<CashComparison> {
        Some(self.total()?.compare(self.reserve?))
    }
}

impl Bounds {
    fn compare(self, reserve: Money) -> CashComparison {
        let cash = reserve.minor();
        // Both operands are nonnegative and fit i128, as does their difference.
        let low = cash - self.high.minor();
        let high = cash - self.low.minor();
        CashComparison {
            headroom: Bounds {
                low: usd(low),
                high: usd(high),
            },
            shortfall: Bounds {
                low: usd((-high).max(0)),
                high: usd((-low).max(0)),
            },
        }
    }
}

fn usd(cents: i128) -> Money {
    Money::new(Ccy::Usd, cents)
}

impl RefundExposureKind {
    pub fn principal_bounds(&self) -> Option<Bounds> {
        let (low, high) = match self {
            Self::SubjectToRefundRange {
                exposure_low_cents,
                exposure_high_cents,
                ..
            } => (*exposure_low_cents, *exposure_high_cents),
            Self::ProspectiveOnly { .. } => (0, 0),
            Self::Withheld { .. } => return None,
        };
        Some(Bounds {
            low: usd(low),
            high: usd(high),
        })
    }

    /// Reduction in the high principal scenario if the assumed final rate
    /// rises by one cent/Dth. The zero floor caps the change at principal.
    pub fn high_reduction_for_one_cent(&self) -> Option<Money> {
        match self {
            Self::SubjectToRefundRange {
                exposure_high_cents,
                billing_determinants_dth,
                ..
            } => Some(usd(
                (*exposure_high_cents).min(i128::from(*billing_determinants_dth))
            )),
            Self::ProspectiveOnly { .. } => Some(usd(0)),
            Self::Withheld { .. } => None,
        }
    }
}

fn reserve(value: &str) -> Result<Money, RegHazardError> {
    let bad = || {
        invalid(
            "reserve_usd",
            "use a nonnegative USD amount such as 8000000.00 with at most two decimal places",
        )
    };
    let (whole, fraction) = match value.split_once('.') {
        Some((whole, frac)) if matches!(frac.len(), 1 | 2) => (whole, frac),
        Some(_) => return Err(bad()),
        None => (value, ""),
    };
    if whole.is_empty()
        || (whole.starts_with('0') && whole.len() > 1)
        || !value.is_ascii()
        || !whole
            .bytes()
            .chain(fraction.bytes())
            .all(|b| b.is_ascii_digit())
    {
        return Err(bad());
    }
    let cents = format!("{whole}{fraction:0<2}")
        .parse::<i128>()
        .map_err(|_| bad())?;
    Ok(usd(cents))
}

fn valid_cid(cid: &str) -> bool {
    cid.len() == 7 && cid.starts_with('C') && cid[1..].bytes().all(|b| b.is_ascii_digit())
}

fn identifier(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= 128
        && value
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"_.:/-".contains(&b))
}

fn snapshot_id(value: &str) -> bool {
    value
        .strip_prefix("anc_")
        .and_then(|n| n.parse::<u64>().ok())
        .is_some_and(|n| n > 0 && value == format!("anc_{n:016}"))
}

// A complaint can link two dockets even though it adds zero principal.
// Connect via both lineage and docket aliases before counting priced claims.
fn check_overlap(cases: &[RateCaseRecord]) -> Result<(), RegHazardError> {
    let mut prior = BTreeMap::new();
    let mut edges = vec![Vec::new(); cases.len()];
    for (i, case) in cases.iter().enumerate() {
        let aliases = std::iter::once((true, &case.lineage_id))
            .chain(std::iter::once((false, &case.docket)))
            .chain(case.consolidated_dockets.iter().map(|d| (false, d)));
        for (lineage, name) in aliases {
            if !identifier(name) {
                return Err(invalid("docket", "invalid lineage or docket identifier"));
            }
            if let Some(j) = prior.insert((lineage, name.to_ascii_uppercase()), i) {
                edges[i].push(j);
                edges[j].push(i);
            }
        }
    }
    let mut visited = vec![false; cases.len()];
    for start in 0..cases.len() {
        let mut stack = vec![start];
        let mut priced = false;
        while let Some(i) = stack.pop() {
            if std::mem::replace(&mut visited[i], true) {
                continue;
            }
            if matches!(
                cases[i].exposure.as_ref().map(|e| &e.kind),
                Some(RefundExposureKind::SubjectToRefundRange { .. })
            ) {
                if priced {
                    return Err(invalid(
                        "lineage_id",
                        "multiple priced claims share a proceeding or consolidated docket. Reconcile the overlap before adding principal",
                    ));
                }
                priced = true;
            }
            stack.extend(edges[i].iter().copied());
        }
    }
    Ok(())
}

fn rank(case: &RateCaseRecord) -> (u8, std::cmp::Reverse<i128>, &str) {
    let (group, high) = match case.exposure.as_ref().map(|e| &e.kind) {
        Some(RefundExposureKind::SubjectToRefundRange {
            exposure_high_cents,
            ..
        }) => (0, *exposure_high_cents),
        Some(RefundExposureKind::ProspectiveOnly { .. }) => (1, 0),
        _ => (2, 0),
    };
    (group, std::cmp::Reverse(high), &case.case_id)
}

/// Interpret only the declared claims of the supplied calendar. The source
/// anchor is a caller label, never proof of admission to the service ledger.
pub fn from_json(
    bytes: &[u8],
    cid: Option<&str>,
    cash: Option<&str>,
) -> Result<Portfolio, RegHazardError> {
    if cid.is_some_and(|id| !valid_cid(id)) {
        return Err(invalid("company_id", "use C followed by six digits"));
    }
    let reserve = cash.map(reserve).transpose()?;
    let root = json::parse(bytes).map_err(|_| invalid("calendar_json", "invalid calendar JSON"))?;
    if root.get("schema").and_then(JsonValue::as_str) != Some("fpline.reghazard.calendar/1")
        || root
            .get("coverage")
            .is_some_and(|v| !matches!(v, JsonValue::Array(_)))
        || root
            .get("currency")
            .is_some_and(|v| v.as_str() != Some("USD"))
    {
        return Err(invalid(
            "schema",
            "supply an explicit fpline.reghazard.calendar/1 USD snapshot",
        ));
    }
    let calendar = parse_calendar(&root)?;
    let calendar_digest = calendar.canonical_digest();
    let calendar_cases = calendar.cases.len();
    let mut ids = BTreeSet::new();
    for case in calendar.cases() {
        let claim = case
            .exposure
            .as_ref()
            .ok_or_else(|| invalid("exposure", "missing claim"))?;
        if !valid_cid(&case.pipeline_cid)
            || !identifier(&case.system_key)
            || !identifier(&case.case_id)
            || !identifier(&case.legal_fact_id)
            || !identifier(&claim.claim_id)
            || claim.claim_id == "rfd_"
            || !ids.insert(&claim.claim_id)
            || !snapshot_id(&claim.anchor_id)
            || claim.legal_status.trim().is_empty()
        {
            return Err(invalid(
                "exposure",
                "invalid case, company, status, anchor or duplicate claim identity",
            ));
        }
    }
    let mut cases: Vec<_> = calendar
        .cases
        .into_values()
        .filter(|c| cid.is_none_or(|id| id == c.pipeline_cid))
        .collect();
    if cases.is_empty() || cases.len() > 256 {
        return Err(invalid(
            "cases",
            "select between 1 and 256 cases. Check the CID or supply a smaller calendar",
        ));
    }
    check_overlap(&cases)?;
    let snapshot = cases[0]
        .exposure
        .as_ref()
        .ok_or_else(|| invalid("exposure", "missing claim"))?
        .anchor_id
        .clone();
    let mut supported = Bounds {
        low: usd(0),
        high: usd(0),
    };
    let (mut quantified, mut prospective_only, mut withheld) = (0, 0, 0);
    for case in &cases {
        let claim = case
            .exposure
            .as_ref()
            .ok_or_else(|| invalid("exposure", "missing claim"))?;
        if claim.anchor_id != snapshot {
            return Err(invalid(
                "anchor_id",
                "selected claims do not share a single snapshot",
            ));
        }
        match &claim.kind {
            RefundExposureKind::SubjectToRefundRange {
                exposure_low_cents,
                exposure_high_cents,
                ..
            } => {
                let overflow = |_| {
                    invalid(
                        "exposure",
                        "portfolio principal exceeds the supported USD range",
                    )
                };
                supported.low = supported
                    .low
                    .checked_add(usd(*exposure_low_cents))
                    .map_err(overflow)?;
                supported.high = supported
                    .high
                    .checked_add(usd(*exposure_high_cents))
                    .map_err(overflow)?;
                quantified += 1;
            }
            RefundExposureKind::ProspectiveOnly { .. } => prospective_only += 1,
            RefundExposureKind::Withheld { reason } if !reason.trim().is_empty() => withheld += 1,
            RefundExposureKind::Withheld { .. } => {
                return Err(invalid("reason", "withheld claim needs a reason"));
            }
        }
    }
    cases.sort_by(|a, b| rank(a).cmp(&rank(b)));
    Ok(Portfolio {
        snapshot,
        calendar_digest,
        input_digest: hash(bytes),
        calendar_cases,
        cases,
        quantified,
        prospective_only,
        withheld,
        supported,
        reserve,
    })
}
