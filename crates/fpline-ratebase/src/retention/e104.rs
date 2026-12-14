//! BD-122, KA-MEAS-03. Reconcile signed, integer Dth against a separately
//! captured oracle. This measures filing arithmetic only. The receipt,
//! independent review, tariff and determinant proofs needed for qualification
//! are outside this comparator, even when all arithmetic is consistent.

use super::{
    CensusKey, Digest, FiledDth, FuelRetentionLedger, Instant, RetentionError, ScopeId,
    SourceSha256,
};
use std::collections::{BTreeMap, BTreeSet};

const CIDS: [&str; 3] = ["C000626", "C000516", "C000118"];

/// One independently derived expectation. The third fact is retained LAUF
/// only for the separately reported Alliance 2021 filing.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Expected {
    pub key: CensusKey,
    pub filing_id: ScopeId,
    pub source: SourceSha256,
    pub published: Instant,
    pub fuel_used: Digest,
    pub lauf_32: Digest,
    pub retained: Digest,
    pub expected_dth: i128,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Case {
    pub cid: &'static str,
    pub year: i32,
    /// Membership of the original claim, independent of data availability.
    pub comparable: bool,
    pub key: Option<CensusKey>,
    pub observed_dth: Option<i128>,
    pub expected_dth: Option<i128>,
    pub exact: Option<bool>,
    pub within_bound: Option<bool>,
    pub status: &'static str,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Report {
    pub cases: Vec<Case>,
    /// These three counts partition the fourteen claimed slots.
    pub matched: usize,
    pub missing: usize,
    pub mismatched: usize,
    pub arithmetic: &'static str,
}

fn evaluate(
    ledger: &FuelRetentionLedger,
    cid: &'static str,
    year: i32,
    pin: Option<&Expected>,
    limit: u128,
) -> Result<Case, RetentionError> {
    let comparable = (cid, year) != ("C000118", 2021);
    let mut case = Case {
        cid,
        year,
        comparable,
        key: pin.map(|p| p.key.clone()),
        expected_dth: pin.map(|p| p.expected_dth),
        observed_dth: None,
        exact: None,
        within_bound: None,
        status: "missing_system",
    };
    let row = if let Some(pin) = pin {
        let Some(row) = ledger.rows.get(&pin.key) else {
            return Ok(case);
        };
        if pin.source != row.filing.source
            || pin.filing_id != row.filing.filing_id
            || pin.published != row.filing.published
        {
            return Ok(Case {
                status: "filing_mismatch",
                ..case
            });
        }
        row
    } else {
        // Only a unique member can provide an unpinned observation. Never
        // choose the first of several systems or sum them opportunistically.
        let mut candidates = ledger
            .rows
            .iter()
            .filter(|(key, _)| key.cid.as_str() == cid && key.year == year);
        let Some((key, row)) = candidates.next() else {
            return Ok(case);
        };
        if candidates.next().is_some() {
            return Ok(Case {
                status: "ambiguous_system",
                ..case
            });
        }
        case.key = Some(key.clone());
        row
    };
    let filing = &row.filing;
    if filing.published > ledger.cut {
        return Err(RetentionError::AvailabilityLookahead);
    }
    if case.key.as_ref() != Some(&filing.key) || filing.total_or_default_member {
        return Err(RetentionError::SourceMismatch);
    }
    // Read the original filed operands directly. Neither the sum of both
    // retained lines nor any derived tariff residual is an E104 operand.
    let (retained, missing) = if comparable {
        (row.filed.retained_fuel, "missing_retained_fuel")
    } else {
        (row.filed.retained_lauf, "missing_retained_lauf")
    };
    let mut amounts = [0_i128; 3];
    let mut witnessed = BTreeSet::new();
    for (slot, (operand, expected_fact, missing)) in amounts.iter_mut().zip([
        (
            row.filed.fuel_used,
            pin.map(|p| p.fuel_used),
            "missing_fuel_used",
        ),
        (filing.lauf_32, pin.map(|p| p.lauf_32), "missing_lauf_32"),
        (retained, pin.map(|p| p.retained), missing),
    ]) {
        let FiledDth::Value { dth, fact } = operand else {
            return Ok(Case {
                status: missing,
                ..case
            });
        };
        super::check_fact(&mut witnessed, operand)?;
        if expected_fact.is_some_and(|id| id != fact) {
            return Ok(Case {
                status: "fact_mismatch",
                ..case
            });
        }
        if dth.denominator() != 1 {
            return Ok(Case {
                status: "non_integer_dth",
                ..case
            });
        }
        *slot = dth.numerator();
    }
    let [fuel, lauf, retained] = amounts;
    let observed = fuel
        .checked_add(lauf)
        .and_then(|used| retained.checked_sub(used))
        .ok_or(RetentionError::ArithmeticOverflow)?;
    let within = observed.unsigned_abs() <= limit;
    case.observed_dth = Some(observed);
    case.within_bound = Some(within);
    case.exact = case.expected_dth.map(|expected| expected == observed);
    case.status = match case.exact {
        None => "missing_oracle",
        Some(false) => "residual_mismatch",
        Some(true) if !comparable => "excluded_retained_lauf",
        Some(true) if !within => "outside_bound",
        Some(true) => "matched",
    };
    Ok(case)
}

/// Supply the registered absolute Dth limit separately from the oracle. An
/// empty or partial oracle still yields all fifteen slots in canonical order.
/// Duplicate, off-cohort or future pins are invalid input, not fallback data.
pub fn compare(
    ledger: &FuelRetentionLedger,
    pins: &[Expected],
    limit_dth: i128,
) -> Result<Report, RetentionError> {
    let limit = u128::try_from(limit_dth).map_err(|_| RetentionError::MissingEvidence)?;
    let mut indexed = BTreeMap::new();
    let mut facts = BTreeSet::new();
    for pin in pins {
        if pin.published > ledger.cut {
            return Err(RetentionError::AvailabilityLookahead);
        }
        let slot = (pin.key.cid.as_str(), pin.key.year);
        if !CIDS.contains(&slot.0)
            || !(2021..=2025).contains(&slot.1)
            || indexed.insert(slot, pin).is_some()
            || pin.source.as_bytes() == &[0; 32]
            || [pin.fuel_used, pin.lauf_32, pin.retained]
                .into_iter()
                .any(|fact| fact.as_bytes() == &[0; 32] || !facts.insert(fact))
        {
            return Err(RetentionError::SourceMismatch);
        }
    }
    let mut report = Report {
        cases: Vec::with_capacity(15),
        matched: 0,
        missing: 0,
        mismatched: 0,
        arithmetic: "incomplete",
    };
    let mut exclusion_reproduced = false;
    for cid in CIDS {
        for year in 2021..=2025 {
            let case = evaluate(ledger, cid, year, indexed.get(&(cid, year)).copied(), limit)?;
            if case.comparable {
                match (case.exact, case.within_bound) {
                    (Some(true), Some(true)) => report.matched += 1,
                    (Some(_), Some(_)) => report.mismatched += 1,
                    _ => report.missing += 1,
                }
            } else {
                exclusion_reproduced = case.exact == Some(true);
            }
            report.cases.push(case);
        }
    }
    if report.mismatched > 0 {
        report.arithmetic = "mismatch";
    } else if report.missing == 0 && exclusion_reproduced {
        report.arithmetic = "consistent";
    }
    Ok(report)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::census::{CensusPins, Page520Filing, run_page520};
    use crate::retention::{FiledRetention, RetentionInput, ledger};
    use fpline_claim::FilingDimensionValue;
    use fpline_core::hash::hash;
    use fpline_units::Rational;

    const LIMIT: i128 = 650_000;

    fn value(n: i128, fact: Digest) -> FiledDth {
        FiledDth::Value {
            dth: Rational::from_integer(n),
            fact,
        }
    }

    // Hand-calculated synthetic examples, independent of the candidate.
    fn fixture() -> (FuelRetentionLedger, Vec<Expected>) {
        let mut pins = Vec::new();
        let mut filings = Vec::new();
        let mut inputs = BTreeMap::new();
        let cut = Instant::from_unix_seconds(100);
        let source = |text: &str| SourceSha256::parse_hex(&hash(text.as_bytes()).to_hex()).unwrap();
        for cid in ["C000626", "C000516", "C000118"] {
            for year in 2021..=2025 {
                let key = CensusKey {
                    cid: ScopeId::parse(cid).unwrap(),
                    year,
                    system: FilingDimensionValue::Typed("main".into()),
                };
                let filing_id = ScopeId::parse(&format!("v-{cid}-{year}")).unwrap();
                let source = source(filing_id.as_str());
                let digest = |role: &str| hash(format!("{cid}-{year}-{role}").as_bytes());
                let excluded = cid == "C000118" && year == 2021;
                let published = Instant::from_unix_seconds(90);
                pins.push(Expected {
                    key: key.clone(),
                    filing_id: filing_id.clone(),
                    source,
                    published,
                    fuel_used: digest("used"),
                    lauf_32: digest("lauf"),
                    retained: digest(if excluded {
                        "retained_lauf"
                    } else {
                        "retained_fuel"
                    }),
                    expected_dth: if excluded { -730_000 } else { 50_000 },
                });
                filings.push(Page520Filing {
                    key: key.clone(),
                    filing_id: filing_id.clone(),
                    published,
                    source,
                    total_or_default_member: false,
                    receipts_16: FiledDth::Absent,
                    deliveries_30: FiledDth::Absent,
                    lauf_32: value(50_000, digest("lauf")),
                    filed_total_34: FiledDth::Absent,
                });
                inputs.insert(
                    key,
                    RetentionInput {
                        filing_id,
                        source,
                        published,
                        tariff: None,
                        filed: FiledRetention {
                            fuel_used: value(
                                if excluded { 12_820_000 } else { 900_000 },
                                digest("used"),
                            ),
                            retained_fuel: value(1_000_000, digest("retained_fuel")),
                            retained_lauf: value(12_140_000, digest("retained_lauf")),
                        },
                    },
                );
            }
        }
        let census = run_page520(
            &filings,
            cut,
            CensusPins {
                snapshot: source("manifest"),
                linkbase: source("links"),
                tolerance_row: source("tolerance"),
            },
        )
        .unwrap();
        (ledger(&census, &inputs).unwrap(), pins)
    }

    #[test]
    fn signed_residual_and_exclusion_survive_permutation() {
        let (ledger, mut pins) = fixture();
        let report = compare(&ledger, &pins, LIMIT).unwrap();
        assert_eq!(
            (report.matched, report.missing, report.mismatched),
            (14, 0, 0)
        );
        assert_eq!(report.arithmetic, "consistent");
        assert_eq!(report.cases.len(), 15);
        assert_eq!(report.cases[0].observed_dth, Some(50_000));
        let excluded = report.cases.iter().find(|c| !c.comparable).unwrap();
        assert_eq!((excluded.cid, excluded.year), ("C000118", 2021));
        assert_eq!(excluded.observed_dth, Some(-730_000));
        assert_eq!(excluded.within_bound, Some(false));
        assert_eq!(excluded.exact, Some(true));
        pins.reverse();
        assert_eq!(compare(&ledger, &pins, LIMIT).unwrap(), report);
        pins.retain(|p| p.key.cid.as_str() != "C000118" || p.key.year != 2021);
        let partial = compare(&ledger, &pins, LIMIT).unwrap();
        assert_eq!((partial.matched, partial.arithmetic), (14, "incomplete"));
    }

    #[test]
    fn signed_equality_and_inclusive_bound_are_independent() {
        let (mut ledger, mut pins) = fixture();
        for (observed, expected, exact, within) in [
            (650_000, 650_000, true, true),
            (650_001, 650_001, true, false),
            (-650_000, -650_000, true, true),
            (-650_001, -650_001, true, false),
            (649_999, 650_000, false, true),
            (50_000, -50_000, false, true),
        ] {
            let pin = &mut pins[0];
            pin.expected_dth = expected;
            ledger.rows.get_mut(&pin.key).unwrap().filed.retained_fuel =
                value(950_000 + observed, pin.retained);
            let report = compare(&ledger, &pins, LIMIT).unwrap();
            assert_eq!(report.cases[0].exact, Some(exact));
            assert_eq!(report.cases[0].within_bound, Some(within));
            assert_eq!(report.arithmetic == "consistent", exact && within);
        }
    }

    #[test]
    fn no_oracle_no_guessing_and_no_substitution_of_derived_amounts() {
        let (mut ledger, pins) = fixture();
        let row = ledger.rows.get_mut(&pins[0].key).unwrap();
        row.filed.retained_fuel = FiledDth::Absent;
        row.assessment.retained_dth = Some(Rational::from_integer(1_000_000));
        row.assessment.difference_dth = Some(Rational::from_integer(50_000));
        let mut second = row.clone();
        second.filing.key.system = FilingDimensionValue::Typed("second".into());
        ledger.rows.insert(second.filing.key.clone(), second);
        ledger.rows.remove(&pins[1].key);
        let unpinned = compare(&ledger, &[], LIMIT).unwrap();
        assert_eq!(
            (unpinned.matched, unpinned.missing, unpinned.arithmetic),
            (0, 14, "incomplete")
        );
        assert_eq!(unpinned.cases[0].status, "ambiguous_system");
        assert_eq!(unpinned.cases[2].status, "missing_oracle");
        let pinned = compare(&ledger, &pins, LIMIT).unwrap();
        assert_eq!((pinned.matched, pinned.missing), (12, 2));
        assert_eq!(pinned.cases[0].status, "missing_retained_fuel");
        assert_eq!(pinned.cases[0].observed_dth, None);
        assert_eq!(pinned.cases[1].status, "missing_system");
    }

    #[test]
    fn pinned_scope_and_each_operand_must_match_exactly() {
        let (mut ledger, mut pins) = fixture();
        pins[0].fuel_used = hash(b"another fact");
        pins[1].filing_id = ScopeId::parse("replacement").unwrap();
        ledger.rows.get_mut(&pins[2].key).unwrap().filed.fuel_used = FiledDth::Value {
            dth: Rational::new(1, 2).unwrap(),
            fact: pins[2].fuel_used,
        };
        let report = compare(&ledger, &pins, LIMIT).unwrap();
        assert_eq!(report.cases[0].status, "fact_mismatch");
        assert_eq!(report.cases[1].status, "filing_mismatch");
        assert_eq!(report.cases[2].status, "non_integer_dth");
        assert_eq!(report.missing, 3);
        pins.push(pins[0].clone());
        assert_eq!(
            compare(&ledger, &pins, LIMIT),
            Err(RetentionError::SourceMismatch)
        );
        pins[0].published = Instant::from_unix_seconds(101);
        assert_eq!(
            compare(&ledger, &pins, LIMIT),
            Err(RetentionError::AvailabilityLookahead)
        );
    }
}
