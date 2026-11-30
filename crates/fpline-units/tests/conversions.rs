use fpline_units::*;
mod support;
use support::*;
mod oracles {
    include!("fixtures/oracles.rs");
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
    assert_eq!(
        converted.quantity.mantissa(),
        oracles::oracle("KA-SUB-01").mantissa
    );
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
    let oracle = oracles::oracle("KA-SUB-01");
    assert_eq!(
        exact,
        Rational::new(oracle.numerator, oracle.denominator).unwrap()
    );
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
    assert_eq!(
        back.quantity.mantissa(),
        oracles::oracle("KA-SUB-01-INVERSE-ROUNDED").mantissa
    );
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
    assert_eq!(
        gj.quantity.mantissa(),
        oracles::oracle("KA-SUB-03").mantissa
    );
    assert!(gj.receipt.rounding.is_exact());
    assert_eq!(gj.receipt.cap, EvidenceCap::ExactDefinition);
    let btu59 = qty::<EnergyKind>(1000, 3, "BTU-59F");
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
    assert_eq!(
        energy.quantity.mantissa(),
        oracles::oracle("HV-MATCHING-BASE").mantissa
    );
    assert_eq!(energy.receipt.cap, EvidenceCap::RequiresClaimAdmission);
    assert_eq!(energy.receipt.claims, vec![heating.id.clone()]);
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

    let ca = qty::<GasVolume>(1000, 3, "BASE-CA-101325-15C");
    for coefficient in [
        Rational::new(3780, 100).unwrap(),
        Rational::new(37500, 1000).unwrap(),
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
        assert_eq!(result.receipt.cap, EvidenceCap::RequiresClaimAdmission);
        assert_eq!(result.receipt.claims, vec![convention.id]);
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
    assert_eq!(
        net.quantity.mantissa(),
        oracles::oracle("GSV-TO-NSV").mantissa
    );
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
    assert_eq!(
        metric.quantity.mantissa(),
        oracles::oracle("KA-SUB-05").mantissa
    );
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
        assert_eq!(total.quantity().mantissa(), oracles::oracle(name).mantissa);
        assert_eq!(total.time_basis(), daily.time_basis());
        let bytes = total.quantity().encode().unwrap();
        assert_eq!(
            ExactQty::<LiquidVolume>::decode(&bytes, &registry()).unwrap(),
            *total.quantity()
        );
    }
    assert!(physical.calendar_total(28).is_err());
}

#[test]
fn illustrative_lauf_case_refuses_mixed_bases() {
    let receipts = qty::<GasVolume>(2_000_000_000, 3, "BASE-US-1473-60F-DRY");
    let deliveries = qty::<GasVolume>(2_000_000_000, 3, "BASE-REF-14696-60F-DRY");
    assert_eq!(
        receipts.checked_sub(&deliveries).unwrap_err().code(),
        Some("FPLINE-REF-180")
    );
}
