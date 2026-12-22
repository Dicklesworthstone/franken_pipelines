//! BD-121 hand-calculated annual Dth cases. These are synthetic source-owner
//! handoffs, not the independent E104 reproduction panel.

use fpline_claim::{FilingDimensionValue, LegalFactId, ScopeId, SourceSha256};
use fpline_core::hash::hash;
use fpline_ratebase::census::{CensusKey, CensusPins, FiledDth, Page520Filing, run_page520};
use fpline_ratebase::retention::*;
use fpline_time::Instant;
use fpline_units::Rational;
use std::collections::BTreeMap;

fn q(value: i128) -> Rational {
    Rational::from_integer(value)
}
fn id(name: &str) -> ScopeId {
    ScopeId::parse(name).unwrap()
}
fn fact(value: i128, role: &str) -> FiledDth {
    FiledDth::Value {
        dth: q(value),
        fact: hash(role.as_bytes()),
    }
}
fn at(time: i64) -> Instant {
    Instant::from_unix_seconds(time)
}
fn source(byte: &str) -> SourceSha256 {
    SourceSha256::parse_hex(&byte.repeat(32)).unwrap()
}
fn pins() -> CensusPins {
    CensusPins {
        snapshot: source("11"),
        linkbase: source("22"),
        tolerance_row: source("33"),
    }
}
fn filing(system: &str) -> Page520Filing {
    Page520Filing {
        key: CensusKey {
            cid: id("C000118"),
            year: 2025,
            system: FilingDimensionValue::Typed(system.into()),
        },
        filing_id: id("v1"),
        published: at(10),
        source: source("44"),
        total_or_default_member: false,
        receipts_16: fact(1_000_000, "receipts"),
        deliveries_30: fact(1_005_000, "deliveries"),
        lauf_32: fact(-5_000, "lauf"),
        filed_total_34: fact(1_000_000, "total"),
    }
}
fn input(filing: &Page520Filing) -> RetentionInput {
    RetentionInput {
        filing_id: filing.filing_id.clone(),
        published: filing.published,
        source: filing.source,
        filed: FiledRetention {
            fuel_used: fact(16_900, "fuel"),
            retained_fuel: fact(11_300, "retained-fuel"),
            retained_lauf: fact(700, "retained-lauf"),
        },
        tariff: None,
    }
}
fn clause(name: &str) -> LegalFactId {
    LegalFactId::parse(&format!("lf_{}", hash(name.as_bytes()))).unwrap()
}
fn tariff(terms: ClauseTerms) -> TariffBasis {
    TariffBasis {
        key: filing("east").key,
        cut: at(20),
        component: id("fuel-lu"),
        service: id("FT"),
        clause: clause("selected-tariff"),
        source: source("55"),
        witness: hash(b"selection"),
        terms,
    }
}
fn zone(name: &str, rate: Rational, quantity: i128) -> (ScopeId, Zone) {
    (
        id(name),
        Zone {
            rate_ref: clause(name),
            rate,
            determinant: fact(quantity, name),
        },
    )
}

#[test]
fn two_zones_preserve_independent_tariff_filed_and_e104_arithmetic() {
    let row = filing("east");
    let inputs = input(&row);
    let mut zones = [
        zone("A", Rational::new(1, 100).unwrap(), 1_000_000),
        zone("B", Rational::new(1, 200).unwrap(), 400_000),
    ];
    let assess_zones = |z| {
        assess(
            row.lauf_32,
            &inputs.filed,
            Some(&tariff(ClauseTerms::FixedRetention(z))),
        )
        .unwrap()
    };
    let a = assess_zones(zones.clone().into());
    zones.reverse();
    assert_eq!(a, assess_zones(zones.into()));
    assert_eq!(a.measurement_dominated, Some(true));
    assert_eq!(a.basis_status, BasisStatus::Matched);
    assert_eq!(a.tariff_basis, Mechanism::FixedRetention);
    assert_eq!(a.retained_dth, Some(q(12_000)));
    assert_eq!(a.actual_dth, Some(q(11_900)));
    assert_eq!(a.difference_dth, Some(q(100)));
    assert_eq!(a.filed_difference_dth, Some(q(100)));
    assert_eq!(a.fuel_only_difference_dth, Some(q(-600)));
    assert_eq!(a.tracker_balance_dth, None);

    let missing = tariff(ClauseTerms::FixedRetention(BTreeMap::from([
        zone("A", Rational::new(1, 100).unwrap(), 1_000_000),
        (
            id("B"),
            Zone {
                rate_ref: clause("B"),
                rate: q(0),
                determinant: FiledDth::Absent,
            },
        ),
    ])));
    let partial = assess(row.lauf_32, &inputs.filed, Some(&missing)).unwrap();
    assert_eq!(partial.basis_status, BasisStatus::MissingBasis);
    assert_eq!(partial.retained_dth, None);
    assert_eq!(partial.difference_dth, None);
    assert_eq!(partial.filed_difference_dth, Some(q(100)));
    assert_eq!(partial.actual_dth, Some(q(11_900)));
}

#[test]
fn tracker_credit_reduces_recovery_and_posted_credits_enter_once() {
    let rate = liquidation_rate(q(100), q(10), q(1_000)).unwrap();
    assert_eq!(rate, Rational::new(9, 100).unwrap());
    assert!(liquidation_rate(q(100), q(10), q(0)).is_err());
    let inputs = FiledRetention {
        fuel_used: fact(95, "fuel"),
        ..FiledRetention::default()
    };
    let run = |posted| {
        let basis = tariff(ClauseTerms::Tracker {
            zones: BTreeMap::from([zone("A", rate, 1_000)]),
            opening: fact(10, "opening"),
            true_up_posted: posted,
        });
        assess(fact(5, "lu"), &inputs, Some(&basis))
    };
    let a = run(fact(0, "posted")).unwrap();
    assert_eq!(a.tariff_basis, Mechanism::Tracker);
    assert_eq!(a.retained_dth, Some(q(90)));
    assert_eq!(a.difference_dth, Some(q(-10)));
    assert_eq!(a.tracker_balance_dth, Some(q(0)));
    assert_eq!(
        run(fact(7, "posted")).unwrap().tracker_balance_dth,
        Some(q(-7))
    );
    assert_eq!(run(FiledDth::Absent).unwrap().tracker_balance_dth, None);
    assert_eq!(
        run(fact(10, "opening")),
        Err(RetentionError::SourceMismatch)
    );
}

#[test]
fn missing_line_32_and_the_retained_lauf_element_never_become_substitutes() {
    let mut inputs = input(&filing("east")).filed;
    for missing in [FiledDth::Absent, FiledDth::Nil { fact: hash(b"nil") }] {
        let a = assess(missing, &inputs, None).unwrap();
        assert_eq!(a.measurement_dominated, None);
        assert_eq!(a.actual_dth, None);
        assert_eq!(a.filed_retained_dth, Some(q(12_000)));
        assert_eq!(a.filed_difference_dth, None);
        assert_eq!(a.tariff_basis, Mechanism::Unknown);
        assert_eq!(a.unknown_cause, Some(UnknownCause::MissingClause));
    }
    inputs.retained_fuel = FiledDth::Absent;
    let a = assess(fact(-5_000, "lu"), &inputs, None).unwrap();
    assert_eq!(a.measurement_dominated, Some(true));
    assert_eq!(a.actual_dth, Some(q(11_900)));
    assert_eq!(a.fuel_only_difference_dth, None);
    assert_eq!(a.filed_difference_dth, None);
    inputs.retained_fuel = fact(11_900, "retained-fuel");
    inputs.retained_lauf = FiledDth::Absent;
    let a = assess(fact(-5_000, "lu"), &inputs, None).unwrap();
    assert_eq!(a.fuel_only_difference_dth, Some(q(0)));
    assert_eq!(a.filed_difference_dth, None);
    assert_eq!(a.retained_dth, None);
}

#[test]
fn left_join_preserves_the_whole_population_and_non_in_kind_evidence() {
    let east = filing("east");
    let mut west = filing("west");
    west.lauf_32 = FiledDth::Absent;
    let mut north = filing("north");
    north.key.cid = id("C000119");
    north.lauf_32 = fact(0, "north-lu");
    let mut south = filing("south");
    south.key.year = 2024;
    let mut first = input(&east);
    first.tariff = Some(tariff(ClauseTerms::FixedRetention(BTreeMap::new())));
    let mut second = input(&north);
    second.filed.retained_lauf = fact(5_600, "north-retained-lu");
    second.tariff = Some(TariffBasis {
        key: north.key.clone(),
        ..tariff(ClauseTerms::NonInKind)
    });
    let map = BTreeMap::from([
        (east.key.clone(), first),
        (north.key.clone(), second.clone()),
    ]);
    let mut rows = [east.clone(), west.clone(), north.clone(), south];
    let panel =
        |rows: &[Page520Filing]| ledger(&run_page520(rows, at(20), pins()).unwrap(), &map).unwrap();
    let a = panel(&rows);
    rows.reverse();
    assert_eq!(a, panel(&rows));
    assert_eq!(a.rows.len(), 4);
    assert_eq!(a.exceptions, [east.key].into());
    assert_eq!(a.rows[&west.key].assessment.actual_dth, None);
    assert_eq!(a.rows[&north.key].tariff, second.tariff);
    assert_eq!(
        a.rows[&north.key].assessment.filed_difference_dth,
        Some(q(0))
    );
    assert_eq!(
        a.rows[&north.key].assessment.unknown_cause,
        Some(UnknownCause::NonInKindClause)
    );
    let y = &a.years[&2025];
    assert_eq!(
        (y.members, y.filers, y.captured, y.classified),
        (3, 2, 2, 1)
    );
    assert_eq!(
        (y.negative_lauf, y.negative_filers, y.observed_lauf),
        (1, 1, 2)
    );
    assert_eq!((y.comparable, y.differences), (2, 1));
    assert_eq!(y.unknown[&UnknownCause::MissingClause], 1);
    assert_eq!(y.unknown[&UnknownCause::NonInKindClause], 1);
    assert_eq!(a.years[&2024].members, 1);
    assert_eq!(a.years[&2024].negative_lauf, 1);
}

#[test]
fn stale_wrong_member_future_and_reused_evidence_fail_closed() {
    let original = filing("east");
    let mut amended = original.clone();
    amended.published = at(30);
    amended.filing_id = id("v2");
    amended.source = source("66");
    amended.lauf_32 = FiledDth::Absent;
    let rows = [amended.clone(), original.clone()];
    let before = run_page520(&rows, at(20), pins()).unwrap();
    let after = run_page520(&rows, at(30), pins()).unwrap();
    let bind = |x| BTreeMap::from([(original.key.clone(), x)]);
    let initial = bind(input(&original));
    assert_eq!(
        ledger(&after, &initial),
        Err(RetentionError::SourceMismatch)
    );
    assert_eq!(
        ledger(&before, &bind(input(&amended)))
            .unwrap_err()
            .refusal_code(),
        208
    );
    let latest = ledger(&after, &BTreeMap::new()).unwrap();
    assert_eq!(latest.rows[&original.key].assessment.actual_dth, None);
    let mut mixed = input(&original);
    mixed.filed.fuel_used = original.deliveries_30;
    assert_eq!(
        ledger(&before, &bind(mixed)),
        Err(RetentionError::SourceMismatch)
    );
    let mut mismatched = input(&original);
    mismatched.tariff = Some(TariffBasis {
        key: filing("west").key,
        ..tariff(ClauseTerms::NotOperative)
    });
    assert_eq!(
        ledger(&before, &bind(mismatched)),
        Err(RetentionError::SourceMismatch)
    );
    assert_eq!(
        ledger(&before, &initial).unwrap().rows[&original.key]
            .assessment
            .actual_dth,
        Some(q(11_900))
    );
}

#[test]
fn same_determinant_in_two_zones_and_overflow_cannot_emit_partial_numbers() {
    let zones = BTreeMap::from([
        zone("A", Rational::new(1, 100).unwrap(), 100),
        (
            id("B"),
            Zone {
                rate_ref: clause("B"),
                rate: q(1),
                determinant: fact(100, "A"),
            },
        ),
    ]);
    let basis = tariff(ClauseTerms::FixedRetention(zones));
    assert_eq!(
        assess(FiledDth::Absent, &FiledRetention::default(), Some(&basis)),
        Err(RetentionError::SourceMismatch)
    );
    let inputs = FiledRetention {
        fuel_used: fact(i128::MAX, "fuel"),
        ..FiledRetention::default()
    };
    assert_eq!(
        assess(fact(1, "lu"), &inputs, None),
        Err(RetentionError::ArithmeticOverflow)
    );
}

#[test]
fn a_later_tariff_decision_preserves_the_frozen_filing_cut_and_rejects_lookahead() {
    let row = filing("east");
    let census = run_page520(std::slice::from_ref(&row), at(20), pins()).unwrap();
    let mut selected = input(&row);
    selected.tariff = Some(TariffBasis {
        cut: at(30),
        ..tariff(ClauseTerms::FixedRetention(BTreeMap::from([
            zone("A", Rational::new(1, 100).unwrap(), 1_000_000),
        ])))
    });
    let inputs = BTreeMap::from([(row.key.clone(), selected.clone())]);
    assert_eq!(ledger(&census, &inputs), Err(RetentionError::AvailabilityLookahead));
    let later = ledger_at_cut(&census, &inputs, at(30)).unwrap();
    assert_eq!(later.cut, at(30));
    assert_eq!(later.filing_cut, at(20));
    assert_eq!(later.rows[&row.key].filing, row);
    assert_eq!(later.rows[&row.key].assessment.retained_dth, Some(q(10_000)));
    assert_eq!(ledger_at_cut(&census, &inputs, at(19)), Err(RetentionError::AvailabilityLookahead));
    assert_eq!(ledger_at_cut(&census, &inputs, at(29)), Err(RetentionError::AvailabilityLookahead));
    assert_eq!(ledger_at_cut(&census, &inputs, at(31)), Err(RetentionError::SourceMismatch));
    // A later decision cannot smuggle a post-cohort filing into the ledger.
    selected.published = at(25);
    assert_eq!(ledger_at_cut(&census, &BTreeMap::from([(row.key, selected)]), at(30)),
        Err(RetentionError::AvailabilityLookahead));
}

#[test]
fn tracker_account_operands_cannot_reuse_any_primary_filing_cell() {
    let row = filing("east");
    let census = run_page520(std::slice::from_ref(&row), at(20), pins()).unwrap();
    let original = input(&row);
    let primary = [row.receipts_16, row.deliveries_30, row.lauf_32, row.filed_total_34,
        original.filed.fuel_used, original.filed.retained_fuel, original.filed.retained_lauf];
    for reused in primary {
        for reuse_opening in [false, true] {
            let mut selected = original.clone();
            selected.tariff = Some(tariff(ClauseTerms::Tracker {
                zones: BTreeMap::from([(id("annual"), Zone {
                    rate_ref: clause("annual"), rate: Rational::new(1, 100).unwrap(),
                    determinant: row.deliveries_30,
                })]),
                opening: if reuse_opening { reused } else { fact(10, "opening") },
                true_up_posted: if reuse_opening { fact(0, "posted") } else { reused },
            }));
            assert_eq!(ledger(&census, &BTreeMap::from([(row.key.clone(), selected)])),
                Err(RetentionError::SourceMismatch));
        }
    }
    let mut valid = original;
    valid.tariff = Some(tariff(ClauseTerms::Tracker {
        zones: BTreeMap::from([(id("annual"), Zone {
            rate_ref: clause("annual"), rate: Rational::new(1, 100).unwrap(),
            determinant: row.deliveries_30,
        })]),
        opening: fact(10, "opening"), true_up_posted: fact(0, "posted"),
    }));
    let result = ledger(&census, &BTreeMap::from([(row.key.clone(), valid)])).unwrap();
    assert_eq!(result.rows[&row.key].assessment.retained_dth, Some(q(10_050)));
    assert_eq!(result.rows[&row.key].assessment.tracker_balance_dth, Some(q(-1_840)));
}
