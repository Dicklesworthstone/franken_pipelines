use fpline_units::*;
use std::path::PathBuf;
mod support;
use support::*;
fn golden(name: &str) -> Vec<u8> {
    std::fs::read(
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/golden/formats/fmt-qty-1/v1")
            .join(name),
    )
    .unwrap()
}
#[test]
fn typed_adapters_preserve_neutral_golden_bytes_and_all_scales() {
    let registry = registry();
    let energy = ExactQty::<EnergyKind>::decode(&golden("dth.bin"), &registry).unwrap();
    assert_eq!(energy.encode().unwrap(), golden("dth.bin"));
    let gas = ExactQty::<GasVolume>::decode(&golden("mcf.bin"), &registry).unwrap();
    assert_eq!(
        (gas.scale(), gas.source_scale(), gas.reporting_scale()),
        (3, 6, 3)
    );
    assert_eq!(gas.encode().unwrap(), golden("mcf.bin"));
    let oil = ExactQty::<LiquidVolume>::decode(&golden("bbl.bin"), &registry).unwrap();
    assert_eq!(
        (oil.scale(), oil.source_scale(), oil.reporting_scale()),
        (2, 4, 2)
    );
    assert_eq!(oil.encode().unwrap(), golden("bbl.bin"));
    for name in [
        "min.bin",
        "max.bin",
        "negative.bin",
        "precision2.bin",
        "precision3.bin",
    ] {
        let bytes = golden(name);
        let qty = ExactQty::<EnergyKind>::decode(&bytes, &registry).unwrap();
        assert_eq!(qty.encode().unwrap(), bytes);
    }
}

#[test]
fn structurally_valid_wire_still_requires_semantic_admission() {
    let registry = registry();
    assert_eq!(
        ExactQty::<GasVolume>::decode(&golden("dth.bin"), &registry)
            .unwrap_err()
            .code(),
        Some("FPLINE-REF-180")
    );
    let mut parts = fpline_formats::qty::decode(&golden("dth.bin")).unwrap();
    parts.basis = "BASE-UNKNOWN".into();
    assert_eq!(
        ExactQty::<EnergyKind>::from_parts(parts.clone(), &registry)
            .unwrap_err()
            .code(),
        Some("FPLINE-REF-184")
    );
    parts.basis = "BASE-US-1473-60F-DRY".into();
    assert_eq!(
        ExactQty::<EnergyKind>::from_parts(parts.clone(), &registry)
            .unwrap_err()
            .code(),
        Some("FPLINE-REF-180")
    );
    parts.basis = "BTU-IT".into();
    parts.currency = Some("USD".into());
    assert_eq!(
        ExactQty::<EnergyKind>::from_parts(parts, &registry)
            .unwrap_err()
            .code(),
        Some("FPLINE-REF-180")
    );
    // The neutral fixture deliberately uses an identity outside the typed BASE/BTU/SI grammar.
    assert_eq!(
        ExactQty::<FractionKind>::decode(&golden("fraction.bin"), &registry)
            .unwrap_err()
            .code(),
        Some("FPLINE-REF-184")
    );
    assert_eq!(
        ExactQty::<EnergyKind>::import(1, 3, 3, 3, "invented", "BTU-IT", &registry)
            .unwrap_err()
            .code(),
        Some("FPLINE-REF-184")
    );
    assert_eq!(
        ExactQty::<EnergyKind>::import(1, 3, 3, 3, "Dth", "BASE-missing", &registry)
            .unwrap_err()
            .code(),
        Some("FPLINE-REF-184")
    );
}

#[test]
fn exact_and_engine_values_enforce_domains() {
    let registry = registry();
    let dim = id("BASE-DIMENSIONLESS");
    let si = id("SI");
    assert!(ExactQty::<FractionKind>::new(101, 2, 2, 2, dim.clone(), &registry).is_err());
    assert!(ExactQty::<FractionKind>::new(-1, 2, 2, 2, dim.clone(), &registry).is_err());
    assert!(ExactQty::<FractionDeltaKind>::new(-5, 4, 4, 4, dim.clone(), &registry).is_ok());
    assert!(Qty::<FractionKind>::new(1.01, dim.clone(), &registry).is_err());
    assert!(
        Qty::<FractionKind, Rational>::new(Rational::new(101, 100).unwrap(), dim, &registry)
            .is_err()
    );
    assert!(Qty::<PressureKind>::new(0.0, si.clone(), &registry).is_err());
    assert!(
        Qty::<TempAbsKind, Rational>::new(Rational::from_integer(-1), si.clone(), &registry)
            .is_err()
    );
    assert!(ExactQty::<TempAbsKind>::new(0, 2, 2, 2, si, &registry).is_err());
    for value in [f64::NAN, f64::INFINITY, -0.0] {
        assert!(Qty::<EnergyKind>::new(value, id("BTU-IT"), &registry).is_err());
    }
    assert!(ExactQty::<EnergyKind>::new(1, 39, 3, 3, id("BTU-IT"), &registry).is_err());
    let valid =
        ExactQty::<FractionKind>::new(12_000_000, 9, 2, 9, id("BASE-DIMENSIONLESS"), &registry)
            .unwrap();
    assert_eq!(
        ExactQty::<FractionKind>::decode(&valid.encode().unwrap(), &registry).unwrap(),
        valid
    );
}

#[test]
fn checked_engine_crossing_uses_binary_value_and_cites_single_rounding() {
    let registry = registry();
    for (value, expected) in [(0.125, 12), (-0.125, -12), (0.375, 38)] {
        let input = Qty::<EnergyKind>::new(value, id("BTU-IT"), &registry).unwrap();
        let crossing = input.to_exact(3, 2, &rule(), &registry).unwrap();
        assert_eq!((crossing.quantity.mantissa(), crossing.quantity.scale(),
            crossing.quantity.source_scale(), crossing.quantity.reporting_scale()), (expected, 2, 3, 2));
        assert_eq!(crossing.rule, *registry.rounding(&rule()).unwrap());
        assert_eq!(crossing.rounding.remainder, [1, 0, 0, 0]);
        assert_eq!(crossing.rounding.denominator, [2, 0, 0, 0]);
        assert_eq!(crossing.rounding.negative, value < 0.0);
    }
    let tenth = Qty::<EnergyKind>::new(0.1, id("BTU-IT"), &registry).unwrap();
    assert_eq!(tenth.to_exact(1, 1, &exact_rule(), &registry).unwrap_err(), UnitError::PrecisionLoss);
    assert_eq!(tenth.to_exact(1, 1, &rule(), &registry).unwrap().quantity.mantissa(), 1);
    for value in [f64::MAX, f64::MIN_POSITIVE] {
        let input = Qty::<EnergyKind>::new(value, id("BTU-IT"), &registry).unwrap();
        assert_eq!(input.to_exact(1, 1, &rule(), &registry).unwrap_err(), UnitError::Overflow);
    }
    let bound = i128::MIN as f64; // Exactly -2^127 in binary64.
    let signed = Qty::<EnergyKind>::new(bound, id("BTU-IT"), &registry).unwrap();
    assert_eq!(signed.to_exact(0, 0, &exact_rule(), &registry).unwrap().quantity.mantissa(), i128::MIN);
    let unknown = RuleId::parse("ROUND-UNKNOWN").unwrap();
    assert_eq!(tenth.to_exact(1, 1, &unknown, &registry).unwrap_err().code(), Some("FPLINE-REF-184"));
}

#[test]
fn daily_wire_rebuilds_time_basis_and_signed_quantity_metadata() {
    let registry = registry();
    let quantity = ExactQty::<LiquidVolume>::new(-15, 2, 6, 3, id("BASE-BBL-60F-GSV"), &registry).unwrap();
    let calendar = CalendarId::parse("CAL-wire").unwrap();
    for basis in [
        TimeBasis::PhysicalDuration,
        TimeBasis::GasDay(calendar.clone()),
        TimeBasis::CalendarDay(calendar),
        TimeBasis::ContractDay(ClauseId::parse("CLAUSE-wire").unwrap()),
        TimeBasis::BillingPeriod(RuleId::parse("RULE-billing-wire").unwrap()),
    ] {
        let expected = DailyQty::new(quantity.clone(), basis);
        let bytes = expected.encode().unwrap();
        let rebuilt = DailyQty::<LiquidVolume>::decode(&bytes, &registry).unwrap();
        assert_eq!(rebuilt, expected);
        assert_eq!(rebuilt.encode().unwrap(), bytes);
        let mut invalid = bytes.clone();
        invalid[4] = 255;
        assert!(DailyQty::<LiquidVolume>::decode(&invalid, &registry).is_err());
        for end in 0..bytes.len() {
            assert!(DailyQty::<LiquidVolume>::decode(&bytes[..end], &registry).is_err());
        }
    }
}

#[test]
fn registry_rejects_duplicate_uncited_or_incompatible_rows() {
    let a = BasisRow::new(
        id("BTU-IT"),
        Unit::Dth,
        BasisDefinition::Energy {
            btu: BtuDef::It,
            joules_per_btu: constants::btu_it_joules(),
        },
        source(),
    )
    .unwrap();
    assert!(Registry::new(vec![a.clone(), a], vec![]).is_err());
    assert!(
        BasisRow::new(
            id("BTU-IT"),
            Unit::Mcf,
            BasisDefinition::Energy {
                btu: BtuDef::It,
                joules_per_btu: constants::btu_it_joules()
            },
            source()
        )
        .is_err()
    );
    assert!(
        BasisRow::new(
            id("BTU-IT"),
            Unit::Dth,
            BasisDefinition::Energy {
                btu: BtuDef::F59,
                joules_per_btu: Rational::from_integer(1055)
            },
            source()
        )
        .is_err()
    );
    assert!(Source::new(" ", fpline_core::hash::hash(b"unused")).is_err());
    assert!(
        RoundingRule::new(
            RuleId::parse("RULE-not-rounding").unwrap(),
            RoundingMode::HalfEven,
            source()
        )
        .is_err()
    );
    assert_eq!(
        registry()
            .rounding(&RuleId::parse("ROUND-unregistered").unwrap())
            .unwrap_err()
            .code(),
        Some("FPLINE-REF-184")
    );
}
