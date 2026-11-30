#![allow(dead_code)]
use fpline_units::*;
pub fn source() -> Source {
    Source::new(
        "BD-014 independently computed illustrative Fraction oracle",
        fpline_core::hash::hash(include_bytes!("../fixtures/independent-oracles.json")),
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
