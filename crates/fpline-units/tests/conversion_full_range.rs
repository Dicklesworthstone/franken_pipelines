//! Regression vectors independently computed with Python Fraction by the audit agent.
use fpline_units::*;
mod support;
use support::*;

fn identity<K: Kind>(quantity: ExactQty<K>) {
    let result = convert_basis(
        &quantity,
        quantity.basis(),
        quantity.scale(),
        &exact_rule(),
        &registry(),
    )
    .unwrap();
    assert_eq!(result.quantity, quantity);
    assert!(result.receipt.rounding.is_exact());
    assert_eq!(result.receipt.rounding.remainder, [0; 4]);
}

#[test]
fn identity_conversions_preserve_signed_extrema_before_si_factors() {
    for amount in [i128::MIN, i128::MAX] {
        identity(qty::<GasVolume>(amount, 3, "BASE-US-1473-60F-DRY"));
        identity(qty::<EnergyKind>(amount, 3, "BTU-IT"));
        identity(qty::<EnergyKind>(amount, 3, "SI"));
        identity(qty::<LiquidVolume>(amount, 2, "BASE-BBL-60F-GSV"));
    }
}

fn witness<K: Kind>(
    result: &Conversion<K>,
    expected: i128,
    remainder: u64,
    denominator: u64,
    negative: bool,
) {
    assert_eq!(result.quantity.mantissa(), expected);
    assert_eq!(result.receipt.rounding.value, expected);
    assert_eq!(result.receipt.rounding.remainder, [remainder, 0, 0, 0]);
    assert_eq!(result.receipt.rounding.denominator, [denominator, 0, 0, 0]);
    assert_eq!(result.receipt.rounding.negative, negative);
}

#[test]
fn fitting_cross_basis_conversions_round_the_full_product() {
    let registry = registry();
    let m = meter();
    for sign in [1_i128, -1] {
        let amount = i128::MAX * sign;
        let energy = qty::<EnergyKind>(amount, 3, "SI");
        let dth = convert_basis(&energy, &id("BTU-IT"), 3, &rule(), &registry).unwrap();
        witness(
            &dth,
            sign * 161262726554201740277236265918553116425,
            23174935825,
            52752792631,
            sign < 0,
        );

        let volume = qty::<GasVolume>(amount, 3, "BASE-REF-14696-60F-DRY");
        let rebased = rebase_gas(
            &volume,
            &id("BASE-US-1473-60F-DRY"),
            MeasurementContext {
                meter: &m,
                period: period(),
            },
            &Compressibility::Ideal,
            3,
            &rule(),
            &registry,
        )
        .unwrap();
        witness(
            &rebased,
            sign * 169748461108965093654370442322378331145,
            6436,
            7365,
            sign < 0,
        );

        let mut heating = hv();
        heating.energy_per_volume = Rational::new(73, 100).unwrap();
        let volume = qty::<GasVolume>(amount, 3, "BASE-US-1473-60F-DRY");
        let hv_energy =
            energy_from_volume(&volume, Some(&heating), &m, period(), 3, &rule(), &registry)
                .unwrap();
        witness(
            &hv_energy,
            sign * 124203063926142539164131731712595397181,
            71,
            100,
            sign < 0,
        );

        let gross = qty::<LiquidVolume>(amount, 2, "BASE-BBL-60F-GSV");
        let sw = SedimentWaterClaim {
            id: ClaimId::parse("clm_full-range-sw").unwrap(),
            gross_basis: gross.basis().clone(),
            fraction: Rational::new(1, 200).unwrap(),
            source: source(),
        };
        let net =
            net_liquid_volume(&gross, &id("BASE-BBL-60F-NSV"), &sw, 2, &rule(), &registry).unwrap();
        witness(
            &net,
            sign * 169290477543166885573028867197304685198,
            73,
            200,
            sign < 0,
        );
    }
}

#[test]
fn terminal_energy_report_retains_distinct_source_precision() {
    let registry = registry();
    let source = ExactQty::<EnergyKind>::new(i128::MAX, 38, 17, 9, id("SI"), &registry).unwrap();
    assert_eq!(
        convert_basis(&source, &id("BTU-IT"), 3, &rule(), &registry).unwrap_err(),
        UnitError::LossyReportingScale,
    );
    let report: EnergyReport = convert_basis_for_reporting(&source, &id("BTU-IT"), 3, &rule(), &registry).unwrap();
    assert_eq!(report.mantissa(), 1613);
    assert_eq!(report.basis(), &id("BTU-IT"));
    assert_eq!(report.unit(), Unit::Dth);
    assert_eq!(report.scale(), 3);
    assert_eq!(report.receipt().target_scale, 3);
    assert_eq!(report.receipt().source_scale, 17);
    assert_eq!(report.receipt().disposition, ConversionDisposition::ReportingOnly);

    let dth = qty::<EnergyKind>(1000, 3, "BTU-IT");
    assert_eq!(
        convert_basis(&dth, &id("SI"), 0, &rule(), &registry).unwrap_err(),
        UnitError::LossyReportingScale,
    );
    let report = convert_basis_for_reporting(&dth, &id("SI"), 0, &rule(), &registry).unwrap();
    assert_eq!((report.mantissa(), report.scale(), report.unit()), (1, 0, Unit::Gigajoule));
    assert_eq!(report.receipt().source_scale, 3);
    assert_eq!(report.receipt().rounding_rule, rule());
    assert!(!report.receipt().rounding.is_exact());
    assert_eq!(report.receipt().disposition, ConversionDisposition::ReportingOnly);
}

#[test]
fn reversible_conversion_requires_representable_reverse_factors() {
    let fixture = registry();
    let basis = id("BASE-ENERGY-WIDE-RATIO");
    let row = BasisRow::new(
        basis.clone(),
        Unit::Mmbtu,
        BasisDefinition::Energy {
            btu: BtuDef::F59,
            joules_per_btu: Rational::new(1, u128::MAX - 2).unwrap(),
        },
        source(),
    )
    .unwrap();
    let rounding = exact_rule();
    let registry = Registry::new(
        fixture.bases().cloned().chain([row]),
        [fixture.rounding(&rounding).unwrap().clone()],
    )
    .unwrap();
    let zero = ExactQty::<EnergyKind>::new(0, 0, 0, 0, basis, &registry).unwrap();
    assert_eq!(
        convert_basis(&zero, &id("SI"), 0, &rounding, &registry).unwrap_err(),
        UnitError::LossyReportingScale,
    );
    let report = convert_basis_for_reporting(&zero, &id("SI"), 0, &rounding, &registry).unwrap();
    assert_eq!(report.mantissa(), 0);
    assert!(report.receipt().rounding.is_exact());
}

#[test]
fn all_factor_cancellation_precedes_multiplication_and_zero_is_exact() {
    let max = Rational::from_integer(i128::MAX);
    let inverse = Rational::new(1, i128::MAX as u128).unwrap();
    let row = |name: &str, pressure: Rational, temperature: Rational| {
        BasisRow::new(
            id(name),
            Unit::Mcf,
            BasisDefinition::Gas(GasBase {
                pressure: PressureAbs::new(pressure, PressureUnit::Pascal).unwrap(),
                temperature: TempAbs::kelvin(temperature).unwrap(),
                water: WaterBasis::Dry,
                source: source(),
            }),
            source(),
        )
        .unwrap()
    };
    let registry = Registry::new(
        [
            row("BASE-HUGE-FROM", max, max),
            row("BASE-HUGE-EQUAL", max, max),
            row("BASE-HUGE-ZERO-FROM", max, inverse),
            row("BASE-HUGE-ZERO-TO", inverse, max),
        ],
        [RoundingRule::new(rule(), RoundingMode::HalfEven, source()).unwrap()],
    )
    .unwrap();
    let m = meter();
    let q =
        ExactQty::<GasVolume>::new(i128::MAX, 3, 3, 3, id("BASE-HUGE-FROM"), &registry).unwrap();
    let result = rebase_gas(
        &q,
        &id("BASE-HUGE-EQUAL"),
        MeasurementContext {
            meter: &m,
            period: period(),
        },
        &Compressibility::Ideal,
        3,
        &rule(),
        &registry,
    )
    .unwrap();
    assert_eq!(result.quantity.mantissa(), i128::MAX);
    assert!(result.receipt.rounding.is_exact());
    let zero =
        ExactQty::<GasVolume>::new(0, 3, 3, 3, id("BASE-HUGE-ZERO-FROM"), &registry).unwrap();
    let zero = rebase_gas(
        &zero,
        &id("BASE-HUGE-ZERO-TO"),
        MeasurementContext {
            meter: &m,
            period: period(),
        },
        &Compressibility::Ideal,
        3,
        &rule(),
        &registry,
    )
    .unwrap();
    assert_eq!(zero.quantity.mantissa(), 0);
    assert!(zero.receipt.rounding.is_exact());
}
