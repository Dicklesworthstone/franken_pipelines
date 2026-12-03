//! Synthetic arithmetic and registry cases for the filing quantity boundary.
//! These rows do not establish an official filing map or operating capability.
use fpline_units::*;

fn id(value: &str) -> BasisId { BasisId::parse(value).unwrap() }
fn rule(value: &str) -> RuleId { RuleId::parse(value).unwrap() }
fn source(value: &str) -> Source {
    Source::new(format!("Synthetic physical-unit fixture: {value}"), hash(value.as_bytes())).unwrap()
}
fn row(name: &str, unit: Unit, definition: BasisDefinition) -> BasisRow {
    BasisRow::new(id(name), unit, definition, source(name)).unwrap()
}
fn registry() -> Registry {
    Registry::new(
        [
            row("BASE-HOURS", Unit::Hour, BasisDefinition::Duration),
            row("BASE-SECONDS", Unit::Second, BasisDefinition::Duration),
            row("BASE-HP-MECHANICAL", Unit::MechanicalHorsepower, BasisDefinition::Power),
            row("BASE-WATTS", Unit::Watt, BasisDefinition::Power),
            row("BASE-MILES-INTERNATIONAL", Unit::Mile, BasisDefinition::Length),
            row("BASE-METRES", Unit::Metre, BasisDefinition::Length),
        ],
        [
            RoundingRule::new(rule("ROUND-EXACT"), RoundingMode::Exact, source("exact rounding")).unwrap(),
            RoundingRule::new(rule("ROUND-HALF-EVEN"), RoundingMode::HalfEven, source("half-even rounding")).unwrap(),
        ],
    ).unwrap()
}

#[test]
fn physical_units_require_explicit_unambiguous_symbols() {
    for (symbol, unit, kind, name) in [
        ("h", Unit::Hour, KindId::Duration, "duration"),
        ("s", Unit::Second, KindId::Duration, "duration"),
        ("hp_mechanical", Unit::MechanicalHorsepower, KindId::Power, "power"),
        ("W", Unit::Watt, KindId::Power, "power"),
        ("mi", Unit::Mile, KindId::Length, "length"),
        ("m", Unit::Metre, KindId::Length, "length"),
    ] {
        assert_eq!(Unit::parse(symbol).unwrap(), unit);
        assert_eq!(unit.symbol(), symbol);
        assert_eq!(unit.kind(), kind);
        assert_eq!(kind.name(), name);
        assert_eq!(unit.target_scale(), 3);
    }
    for ambiguous in ["hp", "HP", "horsepower", "hp_metric", "hp_electric", "mile", "mi_survey", "calendar_hour", "d"] {
        assert_eq!(Unit::parse(ambiguous).unwrap_err().code(), Some("FPLINE-REF-184"));
    }
}

#[test]
fn basis_definitions_keep_kinds_and_si_units_distinct() {
    for (unit, definition) in [
        (Unit::Second, BasisDefinition::Duration),
        (Unit::Watt, BasisDefinition::Power),
        (Unit::Metre, BasisDefinition::Length),
    ] {
        let coherent = row("SI", unit, definition);
        assert_eq!(coherent.si_factor().unwrap(), Rational::ONE);
    }
    for (unit, definition) in [
        (Unit::Hour, BasisDefinition::Duration),
        (Unit::MechanicalHorsepower, BasisDefinition::Power),
        (Unit::Mile, BasisDefinition::Length),
    ] {
        assert_eq!(
            BasisRow::new(id("SI"), unit, definition, source("invalid SI identity")).unwrap_err().code(),
            Some("FPLINE-REF-180"),
        );
    }
    for (unit, definition) in [
        (Unit::Hour, BasisDefinition::Length),
        (Unit::Watt, BasisDefinition::Duration),
        (Unit::Metre, BasisDefinition::Power),
        (Unit::Gigajoule, BasisDefinition::Power),
        (Unit::MechanicalHorsepower, BasisDefinition::SiEnergy),
    ] {
        assert_eq!(
            BasisRow::new(id("BASE-WRONG-KIND"), unit, definition, source("wrong kind")).unwrap_err().code(),
            Some("FPLINE-REF-180"),
        );
    }
}

#[test]
fn reported_station_hours_convert_exactly_with_cited_receipts() {
    let registry = registry();
    let hours = ExactQty::<DurationKind>::new(808_100, 2, 4, 2, id("BASE-HOURS"), &registry).unwrap();
    let seconds = convert_basis(&hours, &id("BASE-SECONDS"), 0, &rule("ROUND-EXACT"), &registry).unwrap();
    assert_eq!(seconds.quantity.mantissa(), 29_091_600);
    assert_eq!(seconds.quantity.unit(), Unit::Second);
    assert_eq!(
        (seconds.quantity.scale(), seconds.quantity.source_scale(), seconds.quantity.reporting_scale()),
        (0, 4, 0),
    );
    assert!(seconds.receipt.rounding.is_exact());
    assert_eq!(seconds.receipt.cap, EvidenceCap::ExactDefinition);
    assert!(seconds.receipt.claims.is_empty());
    assert_eq!(seconds.receipt.rounding_rule, rule("ROUND-EXACT"));
    assert_eq!(seconds.receipt.rounding_source, source("exact rounding"));
    assert_eq!((seconds.receipt.source_scale, seconds.receipt.target_scale), (4, 0));
    assert_eq!(seconds.receipt.factors.len(), 2);
    assert_eq!(seconds.receipt.factors[0].value, Rational::from_integer(3600));
    assert_eq!(seconds.receipt.factors[0].source, source("BASE-HOURS"));
    assert_eq!(seconds.receipt.factors[1].value, Rational::ONE);
    assert_eq!(seconds.receipt.factors[1].source, source("BASE-SECONDS"));
    let back = convert_basis(&seconds.quantity, hours.basis(), 2, &rule("ROUND-EXACT"), &registry).unwrap();
    assert_eq!(back.quantity, hours);
}

#[test]
fn recurring_hour_values_require_the_named_rounding_law() {
    let registry = registry();
    let minute = ExactQty::<DurationKind>::new(60, 0, 0, 0, id("BASE-SECONDS"), &registry).unwrap();
    for scale in [3, 38] {
        assert_eq!(
            convert_basis(&minute, &id("BASE-HOURS"), scale, &rule("ROUND-EXACT"), &registry).unwrap_err(),
            UnitError::PrecisionLoss,
        );
    }
    let rounded = convert_basis(&minute, &id("BASE-HOURS"), 3, &rule("ROUND-HALF-EVEN"), &registry).unwrap();
    assert_eq!(rounded.quantity.mantissa(), 17);
    assert_eq!(rounded.quantity.as_rational().unwrap(), Rational::new(17, 1000).unwrap());
    assert!(!rounded.receipt.rounding.is_exact());
    assert_eq!(rounded.receipt.rounding_rule, rule("ROUND-HALF-EVEN"));
    let negative = ExactQty::<DurationKind>::new(-60, 0, 0, 0, id("BASE-SECONDS"), &registry).unwrap();
    assert_eq!(
        convert_basis(&negative, &id("BASE-HOURS"), 3, &rule("ROUND-HALF-EVEN"), &registry).unwrap().quantity.mantissa(),
        -17,
    );
}

#[test]
fn mechanical_horsepower_uses_the_complete_exact_definition() {
    let expected = Rational::new(37_284_993_579_113_511, 50_000_000_000_000).unwrap();
    assert_eq!(constants::mechanical_horsepower_watts(), expected);
    assert_eq!(
        Rational::from_integer(550)
            .checked_mul(constants::foot_metres()).unwrap()
            .checked_mul(constants::pound_kilograms()).unwrap()
            .checked_mul(constants::standard_gravity()).unwrap(),
        expected,
    );
    let registry = registry();
    let horsepower = ExactQty::<PowerKind>::new(1, 0, 0, 0, id("BASE-HP-MECHANICAL"), &registry).unwrap();
    let watts = convert_basis(&horsepower, &id("BASE-WATTS"), 14, &rule("ROUND-EXACT"), &registry).unwrap();
    assert_eq!(watts.quantity.mantissa(), 74_569_987_158_227_022);
    assert_eq!(watts.quantity.as_rational().unwrap(), expected);
    assert!(watts.receipt.rounding.is_exact());
    assert_eq!(watts.receipt.factors[0].source, source("BASE-HP-MECHANICAL"));
    assert_eq!(
        convert_basis(&watts.quantity, horsepower.basis(), 0, &rule("ROUND-EXACT"), &registry).unwrap().quantity,
        horsepower,
    );
    assert_eq!(
        convert_basis(&horsepower, &id("BASE-WATTS"), 3, &rule("ROUND-EXACT"), &registry).unwrap_err(),
        UnitError::PrecisionLoss,
    );
    assert_eq!(
        convert_basis(&horsepower, &id("BASE-WATTS"), 3, &rule("ROUND-HALF-EVEN"), &registry).unwrap().quantity.mantissa(),
        745_700,
    );
}

#[test]
fn international_mileage_keeps_fractional_source_precision() {
    let registry = registry();
    let miles = ExactQty::<LengthKind>::new(12_345, 2, 3, 2, id("BASE-MILES-INTERNATIONAL"), &registry).unwrap();
    let metres = convert_basis(&miles, &id("BASE-METRES"), 4, &rule("ROUND-EXACT"), &registry).unwrap();
    // 123.45 international miles = 198673.5168 metres exactly.
    assert_eq!(metres.quantity.mantissa(), 1_986_735_168);
    assert_eq!((metres.quantity.scale(), metres.quantity.source_scale(), metres.quantity.reporting_scale()), (4, 3, 4));
    assert_eq!(metres.receipt.factors[0].value, Rational::new(201_168, 125).unwrap());
    assert!(metres.receipt.rounding.is_exact());
    assert_eq!(
        convert_basis(&metres.quantity, miles.basis(), 2, &rule("ROUND-EXACT"), &registry).unwrap().quantity,
        miles,
    );
}

#[test]
fn typed_import_and_arithmetic_never_relabel_or_cross_bases_implicitly() {
    let registry = registry();
    assert_eq!(
        ExactQty::<DurationKind>::import(1, 0, 0, 0, "s", "BASE-HOURS", &registry).unwrap_err().code(),
        Some("FPLINE-REF-180"),
    );
    assert_eq!(
        ExactQty::<PowerKind>::import(1, 0, 0, 0, "hp", "BASE-HP-MECHANICAL", &registry).unwrap_err().code(),
        Some("FPLINE-REF-184"),
    );
    assert_eq!(
        ExactQty::<DurationKind>::new(1, 0, 0, 0, id("BASE-METRES"), &registry).unwrap_err().code(),
        Some("FPLINE-REF-180"),
    );
    fn check<K: AdditiveKind>(first: &str, second: &str, registry: &Registry) {
        let a = ExactQty::<K>::new(155, 1, 2, 1, id(first), registry).unwrap();
        let b = ExactQty::<K>::new(325, 2, 3, 2, id(first), registry).unwrap();
        let sum = a.checked_add(&b).unwrap();
        assert_eq!((sum.mantissa(), sum.scale(), sum.source_scale(), sum.reporting_scale()), (1875, 2, 3, 2));
        let other = ExactQty::<K>::new(1, 0, 0, 0, id(second), registry).unwrap();
        assert_eq!(a.checked_add(&other).unwrap_err().code(), Some("FPLINE-REF-180"));
    }
    check::<DurationKind>("BASE-HOURS", "BASE-SECONDS", &registry);
    check::<PowerKind>("BASE-HP-MECHANICAL", "BASE-WATTS", &registry);
    check::<LengthKind>("BASE-MILES-INTERNATIONAL", "BASE-METRES", &registry);
    let hours = ExactQty::<DurationKind>::new(1, 0, 0, 0, id("BASE-HOURS"), &registry).unwrap();
    let replacement = Registry::new([
        BasisRow::new(id("BASE-HOURS"), Unit::Hour, BasisDefinition::Duration, source("different cited row")).unwrap(),
    ], []).unwrap();
    let changed_source = ExactQty::<DurationKind>::new(1, 0, 0, 0, id("BASE-HOURS"), &replacement).unwrap();
    assert_eq!(hours.checked_add(&changed_source).unwrap_err().code(), Some("FPLINE-REF-180"));
    assert_eq!(
        convert_basis(&hours, &id("BASE-SECONDS"), 0, &rule("ROUND-MISSING"), &registry).unwrap_err().code(),
        Some("FPLINE-REF-184"),
    );
}

#[test]
fn new_quantity_wire_values_keep_exact_amount_and_metadata() {
    let registry = registry();
    fn check<K: Kind>(basis: &str, kind: &str, registry: &Registry) {
        for (mantissa, scale, source_scale, reporting_scale) in [
            (i128::MIN, 0, 38, 0), (i128::MAX, 38, 0, 38), (80_810, 1, 4, 0),
        ] {
            let value = ExactQty::<K>::new(mantissa, scale, source_scale, reporting_scale, id(basis), registry).unwrap();
            let bytes = value.encode().unwrap();
            assert_eq!(ExactQty::<K>::decode(&bytes, registry).unwrap(), value);
            assert_eq!(formats::qty::decode(&bytes).unwrap(), formats::qty::QtyParts {
                mantissa, scale, source_scale, reporting_scale,
                kind: kind.into(), basis: basis.into(), currency: None,
            });
        }
    }
    check::<DurationKind>("BASE-HOURS", "duration", &registry);
    check::<DurationKind>("BASE-SECONDS", "duration", &registry);
    check::<PowerKind>("BASE-HP-MECHANICAL", "power", &registry);
    check::<PowerKind>("BASE-WATTS", "power", &registry);
    check::<LengthKind>("BASE-MILES-INTERNATIONAL", "length", &registry);
    check::<LengthKind>("BASE-METRES", "length", &registry);
    let power = ExactQty::<PowerKind>::new(1, 0, 0, 0, id("BASE-WATTS"), &registry).unwrap();
    assert_eq!(
        ExactQty::<LengthKind>::decode(&power.encode().unwrap(), &registry).unwrap_err().code(),
        Some("FPLINE-REF-180"),
    );
}

#[test]
fn full_range_conversion_preserves_identity_and_refuses_real_overflow() {
    let registry = registry();
    let maximum = ExactQty::<DurationKind>::new(i128::MAX, 0, 0, 0, id("BASE-HOURS"), &registry).unwrap();
    assert_eq!(
        convert_basis(&maximum, maximum.basis(), 0, &rule("ROUND-EXACT"), &registry).unwrap().quantity,
        maximum,
    );
    assert_eq!(
        convert_basis(&maximum, &id("BASE-SECONDS"), 0, &rule("ROUND-EXACT"), &registry).unwrap_err(),
        UnitError::Overflow,
    );
    let huge_power = ExactQty::<PowerKind>::new(i128::MAX, 0, 0, 0, id("BASE-HP-MECHANICAL"), &registry).unwrap();
    // The source/target SI factors cancel before multiplying the full amount.
    assert_eq!(
        convert_basis(&huge_power, huge_power.basis(), 0, &rule("ROUND-EXACT"), &registry).unwrap().quantity,
        huge_power,
    );
}
