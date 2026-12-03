#![allow(dead_code)]
use fpline_units::*;

#[path = "../fixtures/oracles.rs"]
pub mod oracles;

pub fn source() -> Source {
    Source::new(
        "BD-014 independently computed illustrative Fraction oracle",
        oracles::source_digest(),
    )
    .unwrap()
}
pub fn id(value: &str) -> BasisId {
    BasisId::parse(value).unwrap()
}
pub fn rule() -> RuleId {
    RuleId::parse("ROUND-TEST-HALF-EVEN").unwrap()
}
pub fn exact_rule() -> RuleId {
    RuleId::parse("ROUND-TEST-EXACT").unwrap()
}
pub fn meter() -> MeterId {
    fpline_core::MeterId::parse("MTR-oracle").unwrap()
}
pub fn period() -> Period {
    Period::new(0, 86400).unwrap()
}
pub fn gas(pressure: Rational, unit: PressureUnit, temp: TempAbs) -> GasBase {
    GasBase {
        pressure: PressureAbs::new(pressure, unit).unwrap(),
        temperature: temp,
        water: WaterBasis::Dry,
        source: source(),
    }
}
pub fn registry() -> Registry {
    let row = |name, unit, definition| BasisRow::new(id(name), unit, definition, source()).unwrap();
    let temp = TempAbs::fahrenheit(Rational::from_integer(60)).unwrap();
    Registry::new(
        vec![
            row(
                "BASE-US-1473-60F-DRY",
                Unit::Mcf,
                BasisDefinition::Gas(gas(
                    Rational::new(1473, 100).unwrap(),
                    PressureUnit::Psi,
                    temp,
                )),
            ),
            row(
                "BASE-REF-14696-60F-DRY",
                Unit::Mcf,
                BasisDefinition::Gas(gas(
                    Rational::new(1837, 125).unwrap(),
                    PressureUnit::Psi,
                    temp,
                )),
            ),
            row(
                "BASE-US-KPA-60F-DRY",
                Unit::Mcf,
                BasisDefinition::Gas(gas(
                    Rational::new(1473, 100)
                        .unwrap()
                        .checked_mul(constants::psi_pascals())
                        .unwrap()
                        .checked_div(Rational::from_integer(1000))
                        .unwrap(),
                    PressureUnit::Kilopascal,
                    temp,
                )),
            ),
            row(
                "BASE-CA-101325-15C",
                Unit::ThousandCubicMetres,
                BasisDefinition::Gas(gas(
                    Rational::new(101325, 1000).unwrap(),
                    PressureUnit::Kilopascal,
                    TempAbs::celsius(Rational::from_integer(15)).unwrap(),
                )),
            ),
            row(
                "BTU-IT",
                Unit::Dth,
                BasisDefinition::Energy {
                    btu: BtuDef::It,
                    joules_per_btu: constants::btu_it_joules(),
                },
            ),
            row(
                "BTU-59F",
                Unit::Mmbtu,
                BasisDefinition::Energy {
                    btu: BtuDef::F59,
                    joules_per_btu: Rational::new(105480, 100).unwrap(),
                },
            ),
            row("SI", Unit::Gigajoule, BasisDefinition::SiEnergy),
            row(
                "BASE-BBL-60F-GSV",
                Unit::Barrel,
                BasisDefinition::Liquid(LiqBasis::Gsv60F),
            ),
            row(
                "BASE-M3-60F-GSV",
                Unit::CubicMetre,
                BasisDefinition::Liquid(LiqBasis::Gsv60F),
            ),
            row(
                "BASE-BBL-60F-NSV",
                Unit::Barrel,
                BasisDefinition::Liquid(LiqBasis::Nsv60F),
            ),
            row(
                "BASE-BBL-MI-60F-GSV",
                Unit::BarrelMile,
                BasisDefinition::VolumeDistance(LiqBasis::Gsv60F),
            ),
            row(
                "BASE-DIMENSIONLESS",
                Unit::Fraction,
                BasisDefinition::Dimensionless,
            ),
            row(
                "BASE-DIMENSIONLESS",
                Unit::FractionDelta,
                BasisDefinition::Dimensionless,
            ),
            row("SI", Unit::Pascal, BasisDefinition::AbsolutePressure),
            row("SI", Unit::Kelvin, BasisDefinition::AbsoluteTemperature),
            row("SI", Unit::KelvinDelta, BasisDefinition::TemperatureDelta),
        ],
        vec![
            RoundingRule::new(rule(), RoundingMode::HalfEven, source()).unwrap(),
            RoundingRule::new(exact_rule(), RoundingMode::Exact, source()).unwrap(),
        ],
    )
    .unwrap()
}
pub fn qty<K: Kind>(mantissa: i128, scale: u8, basis: &str) -> ExactQty<K> {
    ExactQty::new(mantissa, scale, scale, scale, id(basis), &registry()).unwrap()
}
pub fn hv() -> HeatingValueClaim {
    HeatingValueClaim {
        id: ClaimId::parse("clm_hv-oracle").unwrap(),
        gas_basis: id("BASE-US-1473-60F-DRY"),
        energy_basis: id("BTU-IT"),
        meter: meter(),
        period: period(),
        water: WaterBasis::Dry,
        hv_basis: HvBasis::GrossReal,
        energy_per_volume: Rational::new(103, 100).unwrap(),
        origin: HeatingValueOrigin::Reported,
        source: source(),
    }
}

pub const ROUND_TRIP_SEED: u64 = 0x3814_0000_0000_2026;
pub const ROUND_TRIP_SAMPLES: usize = 64;

pub fn directed_rules() -> [(RuleId, RoundingMode); 4] {
    [
        ("ROUND-TEST-CEILING", RoundingMode::Ceiling),
        ("ROUND-TEST-FLOOR", RoundingMode::Floor),
        ("ROUND-TEST-TOWARD-ZERO", RoundingMode::TowardZero),
        ("ROUND-TEST-AWAY-FROM-ZERO", RoundingMode::AwayFromZero),
    ].map(|(id, mode)| (RuleId::parse(id).unwrap(), mode))
}

pub fn reversible_registry() -> Registry {
    let fixture = registry();
    let gas = fixture.basis::<GasVolume>(&id("BASE-US-1473-60F-DRY")).unwrap();
    let metric = BasisRow::new(
        id("BASE-US-1473-60F-DRY-METRIC"), Unit::ThousandCubicMetres,
        gas.definition().clone(), gas.source().clone(),
    ).unwrap();
    Registry::new(
        fixture.bases().cloned().chain([metric]),
        [fixture.rounding(&rule()).unwrap().clone(), fixture.rounding(&exact_rule()).unwrap().clone()]
            .into_iter()
            .chain(directed_rules().map(|(id, mode)| RoundingRule::new(id, mode, source()).unwrap())),
    ).unwrap()
}

#[derive(Debug, Default)]
pub struct RoundTripSample {
    pub pairs: usize,
    pub cases: usize,
    pub max_error: u128,
    pub refused: usize,
    allow_lossy_refusal: bool,
}
impl RoundTripSample {
    fn check<K: Kind>(
        &mut self, registry: &Registry, from: &BasisId, to: &BasisId, scales: (u8, u8),
        convert: impl Fn(&ExactQty<K>, &BasisId, u8) -> Result<Conversion<K>, UnitError>,
    ) -> Result<(), UnitError> {
        self.pairs += 1;
        let (source_scale, target_scale) = scales;
        let mut rng = ROUND_TRIP_SEED;
        for _ in 0..ROUND_TRIP_SAMPLES {
            rng = rng.wrapping_mul(6364136223846793005).wrapping_add(1);
            let amount = i128::from((rng >> 16) % 2_000_001) - 1_000_000;
            let original = ExactQty::<K>::new(
                amount, source_scale, source_scale, source_scale, from.clone(), registry,
            )?;
            let converted = match convert(&original, to, target_scale) {
                Ok(converted) => converted,
                Err(UnitError::LossyReportingScale) if self.allow_lossy_refusal => {
                    self.refused += 1;
                    continue;
                }
                Err(error) => return Err(error),
            };
            let restored = convert(&converted.quantity, from, source_scale)?.quantity;
            assert_eq!(restored.kind_and_basis(), original.kind_and_basis());
            assert_eq!((restored.scale(), restored.source_scale(), restored.reporting_scale()),
                (source_scale, source_scale, source_scale));
            let returned = convert(&restored, to, target_scale)?.quantity;
            assert_eq!(returned, converted.quantity);
            self.cases += 1;
            self.max_error = self.max_error.max(restored.mantissa().abs_diff(amount));
        }
        Ok(())
    }
}

pub fn round_trip_sample(registry: &Registry) -> Result<RoundTripSample, UnitError> {
    round_trip_sample_with_rule(registry, &rule())
}

pub fn round_trip_sample_with_rule(
    registry: &Registry,
    rounding: &RuleId,
) -> Result<RoundTripSample, UnitError> {
    let allow_lossy_refusal = matches!(
        registry.rounding(rounding)?.mode(),
        RoundingMode::Ceiling | RoundingMode::Floor | RoundingMode::TowardZero | RoundingMode::AwayFromZero,
    );
    let mut sample = RoundTripSample { allow_lossy_refusal, ..RoundTripSample::default() };
    let meter = meter();
    let context = MeasurementContext { meter: &meter, period: period() };
    let bases = |kind| {
        registry.bases().filter(move |row| row.unit().kind() == kind)
    };
    for from in bases(KindId::GasVolume) {
        for to in bases(KindId::GasVolume) {
            let scale = if from.unit() == Unit::Mcf && to.unit() == Unit::ThousandCubicMetres { 5 } else { 3 };
            sample.check(registry, from.id(), to.id(), (3, scale), |q, target, scale| {
                rebase_gas(q, target, context, &Compressibility::Ideal, scale, rounding, registry)
            })?;
            if from.unit() != to.unit() && from.definition() == to.definition() {
                sample.check::<GasVolume>(registry, from.id(), to.id(), (3, scale),
                    |q, target, scale| convert_basis(q, target, scale, rounding, registry))?;
            }
        }
    }
    for from in bases(KindId::Energy) {
        for to in bases(KindId::Energy) {
            sample.check::<EnergyKind>(registry, from.id(), to.id(), (3, 3),
                |q, target, scale| convert_basis(q, target, scale, rounding, registry))?;
        }
    }
    for from in bases(KindId::LiquidVolume) {
        for to in bases(KindId::LiquidVolume).filter(|to| from.definition() == to.definition()) {
            let scale = if from.unit() == Unit::Barrel && to.unit() == Unit::CubicMetre { 3 } else { 2 };
            sample.check::<LiquidVolume>(registry, from.id(), to.id(), (2, scale),
                |q, target, scale| convert_basis(q, target, scale, rounding, registry))?;
        }
    }
    for row in bases(KindId::VolumeDistance) {
        sample.check::<VolumeDistance>(registry, row.id(), row.id(), (2, 2),
            |q, target, scale| convert_basis(q, target, scale, rounding, registry))?;
    }
    Ok(sample)
}
