use fpline_claim::{FilingFactId, LegalFactId, ScopeId};
use fpline_prover::*;
use fpline_units::{
    BasisDefinition, BasisId, BasisRow, BtuDef, Rational as Q, Source, Unit, constants, hash,
};

fn it() -> BasisRow {
    basis("BTU-IT", BtuDef::It, constants::btu_it_joules())
}

fn basis(id: &str, btu: BtuDef, joules_per_btu: Q) -> BasisRow {
    BasisRow::new(
        BasisId::parse(id).unwrap(),
        Unit::Dth,
        BasisDefinition::Energy {
            btu,
            joules_per_btu,
        },
        Source::new("synthetic fuel basis", hash(id.as_bytes())).unwrap(),
    )
    .unwrap()
}

fn filed(name: &str, value: i128) -> Filed {
    Filed::reported(
        FilingFactId::parse(&format!("ff_{name}")).unwrap(),
        Q::from_integer(value),
        "Dth",
        &it(),
        &it(),
    )
    .unwrap()
}

fn annual() -> Annual {
    Annual {
        deliveries: Filed::Absent,
        fuel_used: filed("fuel", 95),
        lu: filed("lauf", 5),
        retained_fuel: filed("received", 92),
        retained_lauf: filed("retained", 3),
    }
}

fn clause() -> LegalFactId {
    LegalFactId::parse(&format!("lf_{}", "ab".repeat(32))).unwrap()
}

fn zone(id: &str, amount: i128, denominator: u128) -> Zone {
    Zone {
        id: ScopeId::parse(id).unwrap(),
        rate_ref: clause(),
        fraction: Q::new(1, denominator).unwrap(),
        determinant: filed(id, amount),
    }
}

fn missing(terms: Annual, slice: Slice) -> FuelRetentionLedger {
    FuelRetentionLedger::new(terms, slice, TariffBasis::MissingClause, vec![], None).unwrap()
}

#[test]
fn retained_sum_two_zones() {
    let a = zone("north", 1_000_000, 100);
    let b = zone("south", 400_000, 200);
    let x = assess(vec![a.clone(), b.clone()]).unwrap().unwrap();
    assert_eq!(x.retained, Q::from_integer(12_000));
    assert_eq!(x.determinant, Q::from_integer(1_400_000));
    assert_eq!(assess(vec![b.clone(), a.clone()]), Ok(Some(x)));
    assert_eq!(assess(vec![a.clone(), a.clone()]), Err(Error::Duplicate));
    assert_eq!(
        assess(vec![
            a,
            Zone {
                determinant: Filed::Absent,
                ..b
            }
        ]),
        Ok(None)
    );
}

#[test]
fn annual_only_missing_basis() {
    let row = missing(annual(), Slice::Month);
    assert!(row.missing_basis());
    assert_eq!(row.annual_actual, Some(Q::from_integer(100)));
    assert_eq!(row.filed_difference, Some(Q::from_integer(-5)));
    assert_eq!(
        (row.actual, row.assessment, row.tariff_difference),
        (None, None, None)
    );
}

#[test]
fn mechanism_unknown_without_clause() {
    let row = missing(annual(), Slice::Annual);
    assert_eq!(row.tariff_basis, TariffBasis::MissingClause);
    assert_eq!(row.tracker_balance, Balance::Unknown);
    assert_eq!(row.filed_retained, Some(Q::from_integer(95)));
    assert_eq!(row.assessment, None);
    let other = TariffBasis::NonInKind(clause());
    let held = FuelRetentionLedger::new(annual(), Slice::Annual, other, vec![], None).unwrap();
    assert_eq!(
        (held.tariff_basis, held.tracker_balance),
        (other, Balance::Unknown)
    );
    assert_eq!(
        FuelRetentionLedger::new(
            annual(),
            Slice::Annual,
            other,
            vec![zone("north", 100, 1)],
            None
        ),
        Err(Error::IncompatibleClause)
    );
}

#[test]
fn review_preserves_cause_and_evidence_without_legal_authority() {
    let review_sha256 = fpline_claim::SourceSha256::parse_hex(&"42".repeat(32)).unwrap();
    for name in [
        "captured",
        "non_in_kind_clause",
        "no_public_tariff",
        "ambiguous_service",
        "ceii_withheld",
        "parse_failed",
        "download_denied",
        "unsupported",
        "conflicting",
    ] {
        let reviewed = TariffBasis::Reviewed {
            review_sha256,
            disposition: ClauseReview::try_from(name).unwrap(),
        };
        let row =
            FuelRetentionLedger::new(annual(), Slice::Annual, reviewed, vec![], None).unwrap();
        assert_eq!(row.tariff_basis, reviewed);
        assert_eq!(
            row.tariff_basis.unknown_reason(),
            Some(if name == "captured" {
                "no_operative_legal_fact"
            } else {
                name
            })
        );
        assert_eq!(row.tracker_balance, Balance::Unknown);
        assert_eq!(row.filed_retained, Some(Q::from_integer(95)));
        assert_eq!((row.assessment, row.tariff_difference), (None, None));
        assert_eq!(
            FuelRetentionLedger::new(
                annual(),
                Slice::Annual,
                reviewed,
                vec![zone("north", 100, 1)],
                None
            ),
            Err(Error::IncompatibleClause)
        );
    }
    for name in ["tracker", "fixed_retention", ""] {
        assert_eq!(ClauseReview::try_from(name), Err(Error::IncompatibleClause));
    }
    assert_eq!(TariffBasis::Tracker(clause()).unknown_reason(), None);
    assert_eq!(TariffBasis::FixedRetention(clause()).unknown_reason(), None);
}

#[test]
fn tracker_sign_90() {
    let tracker = Tracker {
        opening_credit: Q::from_integer(10),
        separately_settled: Q::ZERO,
        true_up_posted: Some(PostedTrueUp {
            reference: ScopeId::parse("tup_42").unwrap(),
            dth: Q::from_integer(-10),
        }),
    };
    let rate = tracker
        .next_rate(Q::from_integer(100), Q::from_integer(1000))
        .unwrap();
    assert_eq!(rate, Q::new(9, 100).unwrap());
    let row = FuelRetentionLedger::new(
        annual(),
        Slice::Annual,
        TariffBasis::Tracker(clause()),
        vec![Zone {
            fraction: rate,
            ..zone("north", 1000, 1)
        }],
        Some(tracker.clone()),
    )
    .unwrap();
    assert_eq!(row.assessment.unwrap().retained, Q::from_integer(90));
    assert_eq!(row.tracker_balance, Balance::Credit(Q::ZERO));
    assert_eq!(row.true_up_posted, tracker.true_up_posted);
    let paid = Tracker {
        separately_settled: Q::from_integer(7),
        ..tracker
    };
    assert_eq!(
        paid.close(Q::from_integer(97), Q::from_integer(100)),
        Ok(Q::ZERO)
    );
}

#[test]
fn negative_lauf_flag() {
    let data = Annual {
        lu: filed("negative", -5000),
        ..annual()
    };
    assert_eq!(
        data.screen(LaufUse::AttributeCause).unwrap_err().refusal(),
        Some(104)
    );
    assert_eq!(
        data.screen(LaufUse::AdjustToBalance).unwrap_err().refusal(),
        Some(146)
    );
    let row = missing(data, Slice::Annual);
    assert_eq!(row.screen, Screen::MeasurementDominated);
    assert_eq!(row.annual.lu.amount(), Ok(Q::from_integer(-5000)));
}

#[test]
fn missing_line32_not_zero() {
    for lu in [
        Filed::Absent,
        Filed::Unmapped,
        Filed::Nil(FilingFactId::parse("ff_nil").unwrap()),
    ] {
        let row = missing(Annual { lu, ..annual() }, Slice::Annual);
        assert_eq!(row.screen, Screen::Missing);
        assert_eq!(row.annual.lu.amount().unwrap_err().refusal(), Some(250));
        assert_eq!((row.annual_actual, row.filed_difference), (None, None));
    }
    assert_eq!(
        missing(
            Annual {
                lu: filed("zero", 0),
                ..annual()
            },
            Slice::Annual
        )
        .actual,
        Some(Q::from_integer(95))
    );
}

#[test]
fn independent_filed_and_tariff_differences() {
    for n in [-400, 0, 100, 230] {
        let row = FuelRetentionLedger::new(
            Annual {
                retained_fuel: filed("new", n),
                ..annual()
            },
            Slice::Annual,
            TariffBasis::FixedRetention(clause()),
            vec![zone("north", 10001, 100)],
            None,
        )
        .unwrap();
        assert_eq!(row.filed_difference, Some(Q::from_integer(n - 97)));
        assert_eq!(row.tariff_difference, Some(Q::new(1, 100).unwrap()));
        assert_eq!(row.tracker_balance, Balance::NotApplicable);
        assert_eq!(row.annual.lu.amount(), Ok(Q::from_integer(5)));
    }
}

fn invalid(unit: &str, row: &BasisRow) -> Option<u16> {
    Filed::reported(
        FilingFactId::parse("ff_bad").unwrap(),
        Q::ONE,
        unit,
        row,
        &it(),
    )
    .unwrap_err()
    .refusal()
}

#[test]
fn unit_mismatch_refuses_184() {
    assert_eq!(invalid("unknown", &it()), Some(184));
}
#[test]
fn mcf_without_hv_refuses_181() {
    assert_eq!(invalid("Mcf", &it()), Some(181));
}
#[test]
fn btu_definition_mix_refuses_180() {
    let f59 = basis("BTU-59F", BtuDef::F59, Q::new(105480, 100).unwrap());
    assert_eq!(invalid("Dth", &f59), Some(180));
    let other = Filed::reported(
        FilingFactId::parse("ff_other").unwrap(),
        Q::ONE,
        "Dth",
        &f59,
        &f59,
    )
    .unwrap();
    let mixed = Annual {
        lu: other.clone(),
        ..annual()
    };
    assert_eq!(mixed.actual(), Err(Error::BasisMismatch));
    let z = Zone {
        determinant: other,
        ..zone("north", 10, 10)
    };
    assert_eq!(
        FuelRetentionLedger::new(
            annual(),
            Slice::Annual,
            TariffBasis::FixedRetention(clause()),
            vec![z],
            None
        ),
        Err(Error::BasisMismatch)
    );
}

#[test]
fn renaming_a_zone_cannot_double_count_its_determinant() {
    let a = zone("north", 100, 10);
    let b = Zone {
        id: ScopeId::parse("south").unwrap(),
        ..a.clone()
    };
    assert_eq!(assess(vec![a, b]), Err(Error::Duplicate));
}

#[test]
fn no_rounding_or_overflow() {
    assert_eq!(
        Filed::reported(
            FilingFactId::parse("ff_fraction").unwrap(),
            Q::new(1, 2).unwrap(),
            "Dth",
            &it(),
            &it()
        ),
        Err(Error::InvalidAmount)
    );
    assert_eq!(
        FuelRetentionLedger::new(
            Annual {
                fuel_used: filed("overflow", i128::MAX),
                ..annual()
            },
            Slice::Annual,
            TariffBasis::MissingClause,
            vec![],
            None
        ),
        Err(Error::Arithmetic)
    );
}
