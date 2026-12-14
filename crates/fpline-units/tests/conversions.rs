use fpline_units::*;
mod support;
use support::*;

#[test]
fn exact_inspection_and_rounded_gas_conversion_use_the_same_cited_factors() {
    let registry = registry();
    let a = id("BASE-US-1473-60F-DRY");
    let b = id("BASE-REF-14696-60F-DRY");
    let calculate = |value, from, to| calculate_basis_change(
        value, (Unit::Mcf, from), (Unit::Mcf, to), BasisOperation::IdealGasRebase, &registry,
    );
    let input = Rational::from_integer(1000);
    let ideal = calculate(input, &a, &b).unwrap();
    assert_eq!(ideal.value, oracles::oracle("KA-SUB-01").exact);
    assert_eq!(ideal.cap, EvidenceCap::ModelledUncalibrated);
    assert_eq!(calculate(ideal.value, &b, &a).unwrap().value, input);
    let rounded = rebase_gas(
        &qty::<GasVolume>(1_000_000, 3, a.as_str()), &b,
        MeasurementContext { meter: &meter(), period: period() },
        &Compressibility::Ideal, 3, &rule(), &registry,
    ).unwrap();
    assert_eq!(ideal.factors, rounded.receipt.factors);
    let inspection = inspect_registered_conversion(
        &registry, input, "Mcf", "Mcf", a.as_str(), b.as_str(), true,
    ).unwrap();
    assert_eq!(inspection.kind, KindId::GasVolume);
    assert_eq!(inspection.result, ideal.value);
    assert_eq!(inspection.multiplier, ideal.multiplier);
    assert_eq!(inspection.cap, ideal.cap);
    assert!(!inspection.assumed);
    assert_eq!(inspection.factors.len(), ideal.factors.len());
    for (actual, expected) in inspection.factors.iter().zip(&ideal.factors) {
        assert_eq!(actual.name, expected.name);
        assert_eq!(actual.value, expected.value);
        assert_eq!(actual.source, InspectionSource::Registered(expected.source.clone()));
    }
    assert_eq!(rounded.quantity.mantissa(), 1_002_314);
    for value in [i128::MIN, 0, i128::MAX] {
        let v = Rational::from_integer(value);
        assert_eq!(calculate(v, &a, &a).unwrap().value, v);
    }
    assert_eq!(calculate(Rational::from_integer(i128::MAX), &a, &b), Err(UnitError::Overflow));
    assert_eq!(calculate_basis_change(input, (Unit::Mcf, &a), (Unit::Mcf, &b),
        BasisOperation::Convert, &registry).unwrap_err().code(), Some("FPLINE-REF-180"));
}

#[test]
fn unrounded_inspection_preserves_factor_order_and_exact_reciprocals() {
    for (from, to, multiplier, id) in [
        ("h", "s", Rational::from_integer(3600), "CONST-HOUR-S"),
        ("mi", "m", Rational::new(201168, 125).unwrap(), "CONST-MILE-M"),
        ("bbl", "m3", constants::barrel_cubic_metres(), "CONST-BARREL-M3"),
    ] {
        for value in [0, 1, 123] {
            let input = Rational::from_integer(value);
            let calc = inspect_conversion(input, from, to, true).unwrap();
            assert_eq!(calc.multiplier, multiplier);
            assert_eq!(calc.result, input.checked_mul(multiplier).unwrap());
            assert_eq!(calc.assumed, from == "bbl");
            assert_eq!(calc.cap, EvidenceCap::ExactDefinition);
            assert_eq!(calc.factors.len(), 2);
            let row = constants::all().into_iter().find(|row| row.id == id).unwrap();
            assert_eq!(calc.factors[0].source, InspectionSource::Constant { id, reference: row.source });
            assert_eq!(calc.factors[1].source, InspectionSource::Definition(to));
            let reverse = inspect_conversion(calc.result, to, from, true).unwrap();
            assert_eq!(reverse.result, input);
            assert_eq!(reverse.factors[1].value.checked_mul(multiplier).unwrap(), Rational::ONE);
        }
    }
}

#[test]
fn inspection_retains_domain_refusals_and_does_not_guess_missing_bases() {
    for (a, b, why) in [
        ("Mcf", "10^3m3", Refusal::BasisMismatch),
        ("bbl", "m3", Refusal::BasisMismatch),
        ("Mcf", "Dth", Refusal::HeatingValueOrEosMismatch),
        ("GJ", "Mcf", Refusal::HeatingValueOrEosMismatch),
        ("psig", "kPa", Refusal::GaugeAbsoluteAmbiguity),
        ("psia", "kPag", Refusal::GaugeAbsoluteAmbiguity),
    ] {
        assert_eq!(inspect_conversion(Rational::ONE, a, b, false), Err(UnitError::Refused(why)));
    }
    assert_eq!(inspect_conversion(Rational::from_integer(i128::MAX), "mi", "m", false),
        Err(UnitError::Overflow));
    assert_eq!(inspect_registered_conversion(&registry(), Rational::ONE, "psig", "Pa", "", "", false),
        Err(UnitError::Refused(Refusal::GaugeAbsoluteAmbiguity)));
}

#[test]
fn ideal_inspection_cancels_before_multiplication_and_refuses_changes_in_water_basis() {
    let dry = gas(Rational::from_integer(i128::MAX), PressureUnit::Pascal,
        TempAbs::fahrenheit(Rational::from_integer(60)).unwrap());
    let wet = GasBase { water: WaterBasis::Saturated, ..dry.clone() };
    let (a, b) = (id("BASE-DRY"), id("BASE-WET"));
    let row = |name, base| BasisRow::new(name, Unit::Mcf, BasisDefinition::Gas(base), source()).unwrap();
    let registry = Registry::new([row(a.clone(), dry), row(b.clone(), wet)], []).unwrap();
    let calculate = |target| calculate_basis_change(
        Rational::ONE, (Unit::Mcf, &a), (Unit::Mcf, target), BasisOperation::IdealGasRebase, &registry,
    );
    // The volume factor times the pressure cannot fit before the reciprocal cancels it.
    let identity = calculate(&a).unwrap();
    assert_eq!(identity.factors[0].value.checked_mul(identity.factors[1].value), Err(UnitError::Overflow));
    assert_eq!(identity.multiplier, Rational::ONE);
    assert_eq!(identity.value, Rational::ONE);
    assert_eq!(calculate(&b).unwrap_err().code(), Some("FPLINE-REF-181"));
}

#[test]
fn exact_basis_calculation_checks_both_units_and_uses_the_named_btu_definition() {
    let registry = registry();
    let calculate = |from, a: &str, to, b: &str| calculate_basis_change(
        Rational::ONE, (from, &id(a)), (to, &id(b)), BasisOperation::Convert, &registry,
    );
    let it = calculate(Unit::Dth, "BTU-IT", Unit::Gigajoule, "SI").unwrap();
    let other = calculate(Unit::Mmbtu, "BTU-59F", Unit::Gigajoule, "SI").unwrap();
    assert_eq!(it.value, constants::dth_it_gigajoules());
    assert_eq!(other.value, Rational::new(2637, 2500).unwrap());
    assert_ne!(it.value, other.value);
    assert_eq!(other.cap, EvidenceCap::ExactDefinition);
    assert_eq!(other.factors.len(), 2);
    assert_eq!(other.factors[0].source, source());
    for (from, a, to, b, code) in [
        (Unit::Dth, "BTU-59F", Unit::Gigajoule, "SI", "FPLINE-REF-180"),
        (Unit::Dth, "BTU-IT", Unit::Dth, "BTU-UNKNOWN", "FPLINE-REF-184"),
        (Unit::Mcf, "BASE-US-1473-60F-DRY", Unit::Dth, "BTU-IT", "FPLINE-REF-181"),
        (Unit::Barrel, "BASE-BBL-60F-GSV", Unit::Barrel, "BASE-BBL-60F-NSV", "FPLINE-REF-180"),
    ] {
        assert_eq!(calculate(from, a, to, b).unwrap_err().code(), Some(code));
    }
}

#[test]
fn ideal_rebase_and_inverse_match_independent_oracle() {
    let registry = registry();
    let m = meter();
    let p = period();
    let quantity = qty::<GasVolume>(1_000_000, 3, "BASE-US-1473-60F-DRY");
    let converted = rebase_gas(
        &quantity,
        &id("BASE-REF-14696-60F-DRY"),
        MeasurementContext {
            meter: &m,
            period: p,
        },
        &Compressibility::Ideal,
        3,
        &rule(),
        &registry,
    )
    .unwrap();
    let oracle = oracles::oracle("KA-SUB-01");
    oracle.assert_quantity(&converted.quantity);
    assert_eq!(converted.receipt.cap, EvidenceCap::ModelledUncalibrated);
    assert!(converted.receipt.claims.is_empty());
    assert!(!converted.receipt.rounding.is_exact());
    let exact = converted
        .receipt
        .factors
        .iter()
        .try_fold(quantity.as_rational().unwrap(), |a, f| {
            a.checked_mul(f.value)
        })
        .unwrap();
    assert_eq!(exact, oracle.exact);
    assert_eq!(
        exact
            .round_scaled(oracle.scale, RoundingMode::HalfEven)
            .unwrap()
            .value,
        oracle.mantissa
    );
    let back = rebase_gas(
        &converted.quantity,
        quantity.basis(),
        MeasurementContext {
            meter: &m,
            period: p,
        },
        &Compressibility::Ideal,
        3,
        &rule(),
        &registry,
    )
    .unwrap();
    oracles::oracle("KA-SUB-01-INVERSE-ROUNDED").assert_quantity(&back.quantity);
    assert_eq!(back.quantity, quantity);
    assert_eq!(
        quantity
            .checked_add(&converted.quantity)
            .unwrap_err()
            .code(),
        Some("FPLINE-REF-180")
    );
}

#[test]
fn pressure_unit_reexpression_preserves_exact_rebase_factor() {
    let registry = registry();
    let m = meter();
    let a = qty::<GasVolume>(1_000_000, 3, "BASE-US-1473-60F-DRY");
    let b = qty::<GasVolume>(1_000_000, 3, "BASE-US-KPA-60F-DRY");
    let target = id("BASE-REF-14696-60F-DRY");
    let run = |q| {
        rebase_gas(
            q,
            &target,
            MeasurementContext {
                meter: &m,
                period: period(),
            },
            &Compressibility::Ideal,
            3,
            &rule(),
            &registry,
        )
        .unwrap()
    };
    let a = run(&a);
    let b = run(&b);
    assert_eq!(a.quantity, b.quantity);
    let factor = |c: &Conversion<GasVolume>| {
        c.receipt
            .factors
            .iter()
            .try_fold(Rational::ONE, |a, f| a.checked_mul(f.value))
            .unwrap()
    };
    assert_eq!(factor(&a), factor(&b));
}

fn metric_row_on_same_gas_base(from: &BasisRow) -> BasisRow {
    BasisRow::new(
        id("BASE-US-1473-60F-DRY-METRIC"),
        Unit::ThousandCubicMetres,
        from.definition().clone(),
        from.source().clone(),
    )
    .unwrap()
}

#[test]
fn same_base_gas_unit_change_needs_no_rebase_claim() {
    let quantity = qty::<GasVolume>(1_000_000, 3, "BASE-US-1473-60F-DRY");
    let metric = metric_row_on_same_gas_base(quantity.basis_row());
    let target = metric.id().clone();
    let orig_registry = registry();
    let registry = Registry::new(
        orig_registry.bases().cloned().chain([metric]),
        [orig_registry.rounding(&exact_rule()).unwrap().clone()],
    )
    .unwrap();

    let result = convert_basis(&quantity, &target, 9, &exact_rule(), &registry).unwrap();
    assert_eq!(result.quantity.basis(), &target);
    assert_eq!(result.quantity.unit(), Unit::ThousandCubicMetres);
    // 1,000 Mcf is 1,000,000 international cubic feet.
    assert_eq!(result.quantity.mantissa(), 28_316_846_592);
    assert_eq!(result.receipt.cap, EvidenceCap::ExactDefinition);
    assert!(result.receipt.claims.is_empty());
    assert!(result.receipt.rounding.is_exact());
    assert_eq!(result.receipt.factors.len(), 2);
    assert_eq!(
        convert_basis(
            &result.quantity,
            quantity.basis(),
            3,
            &exact_rule(),
            &registry
        )
        .unwrap()
        .quantity,
        quantity
    );
    assert_eq!(
        convert_basis(
            &quantity,
            &id("BASE-REF-14696-60F-DRY"),
            3,
            &exact_rule(),
            &registry
        )
        .unwrap_err()
        .code(),
        Some("FPLINE-REF-180")
    );
}

#[test]
fn same_unit_and_gas_base_cannot_move_between_basis_ids() {
    let quantity = qty::<GasVolume>(1_000_000, 3, "BASE-US-1473-60F-DRY");
    let from = quantity.basis_row();
    let target = id("BASE-US-1473-60F-DRY-OTHER");
    let alias = BasisRow::new(
        target.clone(),
        from.unit(),
        from.definition().clone(),
        from.source().clone(),
    )
    .unwrap();
    let fixtures = registry();
    let registry = Registry::new(
        [from.clone(), alias],
        [fixtures.rounding(&exact_rule()).unwrap().clone()],
    )
    .unwrap();

    let control = convert_basis(&quantity, from.id(), 3, &exact_rule(), &registry).unwrap();
    assert_eq!(control.quantity, quantity);
    let error = convert_basis(&quantity, &target, 3, &exact_rule(), &registry).unwrap_err();
    assert_eq!(error.code(), Some("FPLINE-REF-180"));
    assert_eq!(error.exit_code(), 3);
}

#[test]
fn gas_conversions_refuse_an_absent_or_mismatched_source_row() {
    let qty = qty::<GasVolume>(1_000_000, 3, "BASE-US-1473-60F-DRY");
    let source_row = qty.basis_row();
    let target = metric_row_on_same_gas_base(source_row);
    let BasisDefinition::Gas(mut base) = source_row.definition().clone() else {
        panic!("gas source fixture");
    };
    base.pressure = PressureAbs::new(Rational::from_integer(15), PressureUnit::Psi).unwrap();
    let different_row = BasisRow::new(
        source_row.id().clone(),
        source_row.unit(),
        BasisDefinition::Gas(base),
        source_row.source().clone(),
    )
    .unwrap();
    let valid = registry();
    let round = valid.rounding(&rule()).unwrap();
    let energy = valid.basis::<EnergyKind>(&id("BTU-IT")).unwrap();
    let meter = meter();
    let context = MeasurementContext {
        meter: &meter,
        period: period(),
    };
    let heating = hv();
    for (source, expected) in [
        (None, "FPLINE-REF-184"),
        (Some(different_row), "FPLINE-REF-180"),
    ] {
        let registry = Registry::new(
            [target.clone(), energy.clone()].into_iter().chain(source),
            [round.clone()],
        )
        .unwrap();
        let errors = [
            convert_basis(&qty, target.id(), 3, &rule(), &registry).unwrap_err(),
            rebase_gas(
                &qty,
                target.id(),
                context,
                &Compressibility::Ideal,
                3,
                &rule(),
                &registry,
            )
            .unwrap_err(),
            energy_from_volume(
                &qty,
                Some(&heating),
                &meter,
                period(),
                3,
                &rule(),
                &registry,
            )
            .unwrap_err(),
        ];
        for error in errors {
            assert_eq!(error.code(), Some(expected));
            assert_eq!(error.exit_code(), 3);
        }
    }
}

#[test]
fn real_gas_requires_matching_qualified_eos_reference() {
    let registry = registry();
    let m = meter();
    let p = period();
    let q = qty::<GasVolume>(1_000_000, 3, "BASE-US-1473-60F-DRY");
    let target = id("BASE-REF-14696-60F-DRY");
    let mut claim = EosClaim {
        id: ClaimId::parse("clm_eos").unwrap(),
        from: q.basis().clone(),
        to: target.clone(),
        meter: m.clone(),
        period: p,
        model: EosModel::Gerg2008,
        z_from: Rational::new(999, 1000).unwrap(),
        z_to: Rational::new(998, 1000).unwrap(),
        source: source(),
    };
    let run = |c: EosClaim| {
        rebase_gas(
            &q,
            &target,
            MeasurementContext {
                meter: &m,
                period: p,
            },
            &Compressibility::Claim(Box::new(c)),
            3,
            &rule(),
            &registry,
        )
    };
    let result = run(claim.clone()).unwrap();
    assert_eq!((result.quantity.mantissa(), result.quantity.scale()), (1_001_310, 3));
    // Independent result: 1000 × (14.73 / 14.696) × (0.998 / 0.999).
    assert!(result.receipt.factors.iter().any(|f| f.name == "target compressibility" && f.value == Rational::new(998, 1000).unwrap()));
    assert!(result.receipt.factors.iter().any(|f| f.name == "inverse source compressibility" && f.value == Rational::new(1000, 999).unwrap()));
    assert_eq!(result.receipt.cap, EvidenceCap::RequiresClaimAdmission);
    assert_eq!(result.receipt.claims, vec![claim.id.clone()]);
    claim.model = EosModel::PengRobinson;
    assert_eq!(
        run(claim.clone()).unwrap_err().code(),
        Some("FPLINE-REF-181")
    );
    claim.model = EosModel::Aga8Detail;
    claim.z_from = Rational::ZERO;
    assert_eq!(
        run(claim.clone()).unwrap_err().code(),
        Some("FPLINE-REF-181")
    );
    claim.z_from = Rational::ONE;
    claim.period = Period::new(1, 86401).unwrap();
    assert_eq!(run(claim).unwrap_err().code(), Some("FPLINE-REF-181"));
}

#[test]
fn energy_definitions_convert_exactly_but_never_add_implicitly() {
    let registry = registry();
    let q = qty::<EnergyKind>(1000, 3, "BTU-IT");
    let gj = convert_basis(&q, &id("SI"), 11, &exact_rule(), &registry).unwrap();
    oracles::oracle("KA-SUB-03").assert_quantity(&gj.quantity);
    assert!(gj.receipt.rounding.is_exact());
    assert_eq!(gj.receipt.cap, EvidenceCap::ExactDefinition);
    let btu59 = qty::<EnergyKind>(1000, 3, "BTU-59F");
    // 10^6 Btu × 1054.80 J/Btu / 10^9 J/GJ = 1.0548 GJ.
    let si59 = convert_basis(&btu59, &id("SI"), 4, &exact_rule(), &registry).unwrap();
    assert_eq!((si59.quantity.mantissa(), si59.quantity.scale()), (10_548, 4));
    assert!(si59.receipt.rounding.is_exact());
    let refusal = q.checked_add(&btu59).unwrap_err();
    assert_eq!(refusal.code(), Some("FPLINE-REF-180"));
    assert_eq!(refusal.exit_code(), 3);
    assert!(!refusal.fix().is_empty());
    let alias =
        ExactQty::<EnergyKind>::import(1000, 3, 3, 3, "MMBtu", "BTU-IT", &registry).unwrap();
    assert_eq!(alias, q);
    for n in [-1_234_567, -1001, -1, 0, 1, 1001, 1_234_567] {
        let original = qty::<EnergyKind>(n, 3, "BTU-IT");
        for target in ["SI", "BTU-59F"] {
            let converted = convert_basis(&original, &id(target), 6, &rule(), &registry).unwrap();
            let back = convert_basis(&converted.quantity, original.basis(), 3, &rule(), &registry)
                .unwrap();
            assert!((back.quantity.mantissa() - n).abs() <= 1);
        }
    }
}

#[test]
fn hv_is_a_matching_claim_and_conventions_remain_explicit() {
    let registry = registry();
    let m = meter();
    let p = period();
    let v = qty::<GasVolume>(1_000_000, 3, "BASE-US-1473-60F-DRY");
    let mut heating = hv();
    let run =
        |h: Option<&HeatingValueClaim>| energy_from_volume(&v, h, &m, p, 3, &rule(), &registry);
    let energy = run(Some(&heating)).unwrap();
    oracles::oracle("HV-MATCHING-BASE").assert_quantity(&energy.quantity);
    assert_eq!(energy.receipt.cap, EvidenceCap::RequiresClaimAdmission);
    assert_eq!(energy.receipt.claims, vec![heating.id.clone()]);
    assert_eq!(
        energy.receipt.heating_value.as_ref(),
        Some(&HeatingValueProvenance {
            claim: heating.id.clone(),
            hv_basis: HvBasis::GrossReal,
            origin: HeatingValueOrigin::Reported,
            source: heating.source.clone(),
        })
    );
    assert_eq!(run(None).unwrap_err().code(), Some("FPLINE-REF-181"));
    heating.water = WaterBasis::Saturated;
    assert_eq!(
        run(Some(&heating)).unwrap_err().code(),
        Some("FPLINE-REF-181")
    );
    heating = hv();
    heating.gas_basis = id("BASE-REF-14696-60F-DRY");
    assert_eq!(
        run(Some(&heating)).unwrap_err().code(),
        Some("FPLINE-REF-181")
    );
    heating = hv();
    heating.meter = MeterId::parse("MTR-other").unwrap();
    assert_eq!(
        run(Some(&heating)).unwrap_err().code(),
        Some("FPLINE-REF-181")
    );
    heating = hv();
    heating.energy_per_volume = heating
        .energy_per_volume
        .checked_mul(Rational::from_integer(2))
        .unwrap();
    assert_eq!(
        run(Some(&heating)).unwrap().quantity.mantissa(),
        2 * energy.quantity.mantissa()
    );
    assert_eq!(v.basis(), &id("BASE-US-1473-60F-DRY"));

    let mut component = hv();
    component.hv_basis = HvBasis::NetIdeal;
    component.origin = HeatingValueOrigin::Iso6976;
    component.source =
        Source::new("test component-method source", hash(b"HV source fixture")).unwrap();
    let result = run(Some(&component)).unwrap();
    assert_eq!(result.quantity, energy.quantity);
    assert_eq!(
        result.receipt.heating_value,
        Some(HeatingValueProvenance {
            claim: component.id,
            hv_basis: HvBasis::NetIdeal,
            origin: HeatingValueOrigin::Iso6976,
            source: component.source,
        })
    );

    let ca = qty::<GasVolume>(1000, 3, "BASE-CA-101325-15C");
    for (coefficient, expected) in [
        (Rational::new(3780, 100).unwrap(), 37_800),
        (Rational::new(37500, 1000).unwrap(), 37_500),
    ] {
        let convention = HeatingValueClaim {
            id: ClaimId::parse("clm_reporting-convention").unwrap(),
            gas_basis: ca.basis().clone(),
            energy_basis: id("SI"),
            meter: m.clone(),
            period: p,
            water: WaterBasis::Dry,
            hv_basis: HvBasis::GrossReal,
            energy_per_volume: coefficient,
            origin: HeatingValueOrigin::ReportingConvention,
            source: source(),
        };
        let result =
            energy_from_volume(&ca, Some(&convention), &m, p, 3, &rule(), &registry).unwrap();
        assert_eq!((result.quantity.mantissa(), result.quantity.scale()), (expected, 3));
        assert_eq!(result.receipt.factors, vec![Factor {
            name: "heating value Claim", value: coefficient, source: convention.source.clone(),
        }]);
        assert_eq!(result.receipt.cap, EvidenceCap::RequiresClaimAdmission);
        assert_eq!(result.receipt.claims, vec![convention.id.clone()]);
        assert_eq!(
            result.receipt.heating_value,
            Some(HeatingValueProvenance {
                claim: convention.id,
                hv_basis: HvBasis::GrossReal,
                origin: HeatingValueOrigin::ReportingConvention,
                source: convention.source,
            })
        );
    }
}

fn fixture_volume_to_energy(
    heating: &HeatingValueClaim,
) -> Result<Conversion<EnergyKind>, UnitError> {
    let volume = qty::<GasVolume>(1_000_000, 3, "BASE-US-1473-60F-DRY");
    energy_from_volume(
        &volume,
        Some(heating),
        &meter(),
        period(),
        3,
        &rule(),
        &registry(),
    )
}

#[test]
fn heating_value_wrong_period_refuses_with_matching_basis_and_meter() {
    let mut heating = hv();
    fixture_volume_to_energy(&heating).unwrap();
    heating.period = Period::new(1, 86_401).unwrap();
    let error = fixture_volume_to_energy(&heating).unwrap_err();
    assert_eq!(error.code(), Some("FPLINE-REF-181"));
    assert_eq!(error.exit_code(), 3);
    assert!(!error.fix().is_empty());
}

#[test]
fn nonpositive_heating_value_refuses_with_matching_period() {
    let mut heating = hv();
    fixture_volume_to_energy(&heating).unwrap();
    for coefficient in [Rational::ZERO, Rational::from_integer(-1)] {
        heating.energy_per_volume = coefficient;
        let error = fixture_volume_to_energy(&heating).unwrap_err();
        assert_eq!(error.code(), Some("FPLINE-REF-181"));
        assert_eq!(error.exit_code(), 3);
        assert!(!error.fix().is_empty());
    }
}

#[test]
fn gsv_to_nsv_needs_fraction_claim_and_keeps_volume_definition() {
    let registry = registry();
    let gross = qty::<LiquidVolume>(1_000_000, 2, "BASE-BBL-60F-GSV");
    let claim = SedimentWaterClaim {
        id: ClaimId::parse("clm_sw").unwrap(),
        gross_basis: gross.basis().clone(),
        fraction: Rational::new(5, 1000).unwrap(),
        source: source(),
    };
    let net = net_liquid_volume(
        &gross,
        &id("BASE-BBL-60F-NSV"),
        &claim,
        2,
        &rule(),
        &registry,
    )
    .unwrap();
    oracles::oracle("GSV-TO-NSV").assert_quantity(&net.quantity);
    assert_eq!(
        gross.checked_add(&net.quantity).unwrap_err().code(),
        Some("FPLINE-REF-180")
    );
    assert_eq!(
        convert_basis(&gross, net.quantity.basis(), 2, &rule(), &registry)
            .unwrap_err()
            .code(),
        Some("FPLINE-REF-180")
    );
    let one = qty::<LiquidVolume>(100, 2, "BASE-BBL-60F-GSV");
    let metric = convert_basis(&one, &id("BASE-M3-60F-GSV"), 12, &exact_rule(), &registry).unwrap();
    oracles::oracle("KA-SUB-05").assert_quantity(&metric.quantity);
    assert_eq!(
        convert_basis(&metric.quantity, one.basis(), 2, &exact_rule(), &registry)
            .unwrap()
            .quantity,
        one
    );
    let mut bad = claim;
    bad.fraction = Rational::new(101, 100).unwrap();
    assert!(
        net_liquid_volume(&gross, &id("BASE-BBL-60F-NSV"), &bad, 2, &rule(), &registry).is_err()
    );
}

#[test]
fn net_liquid_volume_requires_the_registered_gross_row_and_unit() {
    let fixtures = registry();
    let gross = qty::<LiquidVolume>(1_000_000, 2, "BASE-BBL-60F-GSV");
    let from = gross.basis_row();
    let target = fixtures
        .basis::<LiquidVolume>(&id("BASE-BBL-60F-NSV"))
        .unwrap();
    let round = fixtures.rounding(&exact_rule()).unwrap();
    let claim = SedimentWaterClaim {
        id: ClaimId::parse("clm_sw").unwrap(),
        gross_basis: from.id().clone(),
        fraction: Rational::new(5, 1000).unwrap(),
        source: source(),
    };
    let different_unit = BasisRow::new(
        from.id().clone(),
        Unit::CubicMetre,
        from.definition().clone(),
        from.source().clone(),
    )
    .unwrap();
    let convert = |registered_gross| {
        let registry = Registry::new(
            std::iter::once(target.clone()).chain(registered_gross),
            [round.clone()],
        )
        .unwrap();
        net_liquid_volume(&gross, target.id(), &claim, 2, &exact_rule(), &registry)
    };

    let control = convert(Some(from.clone())).unwrap();
    oracles::oracle("GSV-TO-NSV").assert_quantity(&control.quantity);
    assert_eq!(control.receipt.cap, EvidenceCap::RequiresClaimAdmission);
    for (registered_gross, expected) in [
        (None, "FPLINE-REF-184"),
        (Some(different_unit), "FPLINE-REF-180"),
    ] {
        let error = convert(registered_gross).unwrap_err();
        assert_eq!(error.code(), Some(expected));
        assert_eq!(error.exit_code(), 3);
    }
}

#[test]
fn daily_quantities_keep_time_basis_and_distinguish_guards() {
    let q = qty::<LiquidVolume>(58_500_000, 2, "BASE-BBL-60F-GSV");
    let calendar = CalendarId::parse("CAL-oracle").unwrap();
    let daily = DailyQty::new(q.clone(), TimeBasis::CalendarDay(calendar.clone()));
    let gas = DailyQty::new(q.clone(), TimeBasis::GasDay(calendar));
    let physical = DailyQty::new(q, TimeBasis::PhysicalDuration);
    assert_eq!(
        gas.checked_add(&physical).unwrap_err().code(),
        Some("FPLINE-REF-180")
    );
    assert_eq!(
        gas.checked_add(&daily).unwrap_err().code(),
        Some("FPLINE-REF-180")
    );
    assert_eq!(
        gas.require_support(daily.time_basis()).unwrap_err().code(),
        Some("FPLINE-REF-186")
    );
    for (days, name) in [(28, "OIL-CALENDAR-FEB-2027"), (31, "OIL-CALENDAR-MAR-2027")] {
        let total = daily.calendar_total(days).unwrap();
        oracles::oracle(name).assert_quantity(total.quantity());
        assert_eq!(total.time_basis(), daily.time_basis());
        let bytes = total.encode().unwrap();
        assert_eq!(
            DailyQty::<LiquidVolume>::decode(&bytes, &registry()).unwrap(),
            total
        );
    }
    assert!(physical.calendar_total(28).is_err());
}

#[test]
fn illustrative_lauf_case_refuses_mixed_bases() {
    let receipts = qty::<GasVolume>(2_000_000_000, 3, "BASE-US-1473-60F-DRY");
    let deliveries = qty::<GasVolume>(2_000_000_000, 3, "BASE-REF-14696-60F-DRY");
    let energy = energy_from_volume(&receipts, Some(&hv()), &meter(), period(), 3, &rule(), &registry()).unwrap();
    assert_eq!((energy.quantity.mantissa(), energy.quantity.scale()), (2_060_000_000, 3));
    assert_eq!(energy.receipt.factors[0].value, Rational::new(103, 100).unwrap());
    assert_eq!(
        receipts.checked_sub(&deliveries).unwrap_err().code(),
        Some("FPLINE-REF-180")
    );
}

#[test]
fn sanctioned_pairs_round_trip_at_fixed_seed() {
    let sample = round_trip_sample(&reversible_registry()).unwrap();
    assert_eq!((sample.pairs, sample.cases), (44, 44 * ROUND_TRIP_SAMPLES));
    assert_eq!(sample.refused, 0);
    assert!(sample.max_error <= 1, "{sample:?}");
}

#[test]
fn directed_rules_refuse_unstable_reverse_and_preserve_admitted_pairs() {
    let registry = reversible_registry();
    for (rounding, _) in directed_rules() {
        let sample = round_trip_sample_with_rule(&registry, &rounding).unwrap();
        assert_eq!(
            (sample.pairs, sample.cases, sample.refused, sample.max_error),
            (44, 14 * ROUND_TRIP_SAMPLES, 30 * ROUND_TRIP_SAMPLES, 0),
            "{rounding}",
        );
    }
    let volume = qty::<LiquidVolume>(100, 2, "BASE-M3-60F-GSV");
    let barrels = id("BASE-BBL-60F-GSV");
    let (ceiling, _) = directed_rules()[0].clone();
    assert_eq!(
        convert_basis(&volume, &barrels, 2, &ceiling, &registry).unwrap_err(),
        UnitError::LossyReportingScale,
    );
    let converted = convert_basis(&volume, &barrels, 2, &rule(), &registry).unwrap();
    assert_eq!(converted.quantity.mantissa(), 629);
    let reversed = convert_basis(&converted.quantity, volume.basis(), 2, &rule(), &registry).unwrap();
    assert_eq!(reversed.quantity, volume);

    let volume = qty::<LiquidVolume>(62_499_999_999, 0, "BASE-BBL-60F-GSV");
    let cubic_metres = id("BASE-M3-60F-GSV");
    let converted = convert_basis(&volume, &cubic_metres, 0, &ceiling, &registry).unwrap();
    assert_eq!(converted.quantity.mantissa(), 9_936_705_933);
    assert!(!converted.receipt.rounding.is_exact());
    let reversed = convert_basis(&converted.quantity, volume.basis(), 0, &ceiling, &registry).unwrap();
    assert_eq!(reversed.quantity.mantissa(), volume.mantissa() + 1);
    assert!(reversed.receipt.rounding.is_exact());
}

#[test]
fn lossy_gas_reporting_scale_refuses() {
    let registry = reversible_registry();
    let m = meter();
    let from = qty::<GasVolume>(1000, 3, "BASE-US-1473-60F-DRY");
    let to = id("BASE-US-1473-60F-DRY-METRIC");
    let error = convert_basis(&from, &to, 3, &rule(), &registry).unwrap_err();
    assert_eq!(error, UnitError::LossyReportingScale);
    let wrongly_rounded = Rational::new(28, 1000).unwrap();
    let inverse = wrongly_rounded.checked_div(Rational::new(28_316_846_592, 1_000_000_000_000).unwrap()).unwrap();
    assert_eq!(inverse.round_scaled(3, RoundingMode::HalfEven).unwrap().value, 989);
    for scale in [5, 9] {
        let good = convert_basis(&from, &to, scale, &rule(), &registry).unwrap();
        let back = convert_basis(&good.quantity, from.basis(), 3, &rule(), &registry).unwrap();
        assert_eq!(back.quantity, from);
    }
    assert_eq!(rebase_gas(&from, &to, MeasurementContext { meter: &m, period: period() },
        &Compressibility::Ideal, 3, &rule(), &registry).unwrap_err(), UnitError::LossyReportingScale);
}

#[test]
fn rebase_two_legs_compose_the_same_exact_factor_as_direct() {
    let registry = registry();
    let m = meter();
    let context = MeasurementContext { meter: &m, period: period() };
    let a = qty::<GasVolume>(1_000_000, 3, "BASE-US-1473-60F-DRY");
    let b = qty::<GasVolume>(1_000_000, 3, "BASE-REF-14696-60F-DRY");
    let c = id("BASE-CA-101325-15C");
    let factor = |q: &ExactQty<GasVolume>, to: &BasisId| {
        rebase_gas(q, to, context, &Compressibility::Ideal, 9, &rule(), &registry)
            .unwrap().receipt.factors.iter().try_fold(Rational::ONE, |product, f| product.checked_mul(f.value))
            .unwrap()
    };
    let ab = factor(&a, b.basis());
    assert_eq!(ab, Rational::new(7365, 7348).unwrap());
    assert_eq!(ab.checked_mul(factor(&b, &c)).unwrap(), factor(&a, &c));
}

#[test]
fn hourly_energy_multiplies_each_claim_and_rounds_only_the_sum() {
    let registry = registry();
    let meter = meter();
    let first_period = Period::new(0, 3600).unwrap();
    let second_period = Period::new(3600, 7200).unwrap();
    let whole = Period::new(0, 7200).unwrap();
    let first_volume = qty::<GasVolume>(1, 0, "BASE-US-1473-60F-DRY");
    let second_volume = qty::<GasVolume>(2, 0, "BASE-US-1473-60F-DRY");
    let mut first = hv();
    first.period = first_period;
    first.energy_per_volume = Rational::new(1004, 1000).unwrap();
    let mut second = hv();
    second.id = ClaimId::parse("clm_hv-second-hour").unwrap();
    second.period = second_period;
    second.energy_per_volume = Rational::new(1002, 1000).unwrap();
    let hour = |volume, period, heating| HourlyHeating { volume, period, heating };
    let one = hour(&first_volume, first_period, &first);
    let two = hour(&second_volume, second_period, &second);
    let run = |hours: &[HourlyHeating<'_>]| energy_from_hourly_volumes(hours,
        MeasurementContext { meter: &meter, period: whole }, 2, &rule(), &registry);
    let total = run(&[one, two]).unwrap();
    // 1 × 1.004 + 2 × 1.002 = 3.008 Dth. Separately rounded terms sum to 3.00.
    assert_eq!((total.quantity.mantissa(), total.quantity.scale()), (301, 2));
    assert_eq!(total.terms[0].exact_energy, Rational::new(1004, 1000).unwrap());
    assert_eq!(total.terms[1].exact_energy, Rational::new(2004, 1000).unwrap());
    assert_eq!(total.terms[0].heating_value.claim, first.id);
    assert_eq!(total.terms[1].heating_value.claim, second.id);
    assert_eq!(total.cap, EvidenceCap::RequiresClaimAdmission);
    assert_eq!(total.rule.id(), &rule());
    assert!(!total.rounding.is_exact());
    assert_eq!(run(&[two, one]).unwrap_err().code(), Some("FPLINE-REF-103"));
    assert_eq!(run(&[one]).unwrap_err().code(), Some("FPLINE-REF-103"));
    let wrong = HeatingValueClaim { meter: MeterId::parse("MTR-unrelated").unwrap(), ..second.clone() };
    assert_eq!(run(&[one, hour(&second_volume, second_period, &wrong)]).unwrap_err().code(),
        Some("FPLINE-REF-181"));
}
