//! Validated in-memory registry rows. File loading, epoch admission and tariff
//! qualification belong to BD-017/BD-063. Constructors require explicit cited
//! rows and never guess a tariff's base from a country or unit string.
use crate::{
    BtuDef, GasBase, Kind, KindId, LiqBasis, Rational, Refusal, RoundingRule, Source, UnitError,
    constants,
};
use fpline_core::{BasisId, RuleId};
use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Unit {
    Dth,
    Mmbtu,
    Gigajoule,
    Mcf,
    ThousandCubicMetres,
    Barrel,
    CubicMetre,
    BarrelMile,
    Fraction,
    FractionDelta,
    Pascal,
    Kelvin,
    KelvinDelta,
    Hour,
    Second,
    MechanicalHorsepower,
    Watt,
    Mile,
    Metre,
    Kilogram,
    KgPerCubicMetre,
}
impl Unit {
    pub const fn kind(self) -> KindId {
        match self {
            Self::Dth | Self::Mmbtu | Self::Gigajoule => KindId::Energy,
            Self::Mcf | Self::ThousandCubicMetres => KindId::GasVolume,
            Self::Barrel | Self::CubicMetre => KindId::LiquidVolume,
            Self::BarrelMile => KindId::VolumeDistance,
            Self::Fraction => KindId::Fraction,
            Self::FractionDelta => KindId::FractionDelta,
            Self::Pascal => KindId::Pressure,
            Self::Kelvin => KindId::TempAbs,
            Self::KelvinDelta => KindId::TempDelta,
            Self::Hour | Self::Second => KindId::Duration,
            Self::MechanicalHorsepower | Self::Watt => KindId::Power,
            Self::Mile | Self::Metre => KindId::Length,
            Self::Kilogram => KindId::Mass,
            Self::KgPerCubicMetre => KindId::Density,
        }
    }
    pub const fn symbol(self) -> &'static str {
        match self {
            Self::Dth => "Dth",
            Self::Mmbtu => "MMBtu",
            Self::Gigajoule => "GJ",
            Self::Mcf => "Mcf",
            Self::ThousandCubicMetres => "10^3m3",
            Self::Barrel => "bbl",
            Self::CubicMetre => "m3",
            Self::BarrelMile => "bbl-mi",
            Self::Fraction => "fraction",
            Self::FractionDelta => "fraction_delta",
            Self::Pascal => "Pa",
            Self::Kelvin => "K",
            Self::KelvinDelta => "delta_K",
            Self::Hour => "h",
            Self::Second => "s",
            Self::MechanicalHorsepower => "hp_mechanical",
            Self::Watt => "W",
            Self::Mile => "mi",
            Self::Metre => "m",
            Self::Kilogram => "kg",
            Self::KgPerCubicMetre => "kg/m3",
        }
    }
    pub fn parse(symbol: &str) -> Result<Self, UnitError> {
        [
            Self::Dth,
            Self::Mmbtu,
            Self::Gigajoule,
            Self::Mcf,
            Self::ThousandCubicMetres,
            Self::Barrel,
            Self::CubicMetre,
            Self::BarrelMile,
            Self::Fraction,
            Self::FractionDelta,
            Self::Pascal,
            Self::Kelvin,
            Self::KelvinDelta,
            Self::Hour,
            Self::Second,
            Self::MechanicalHorsepower,
            Self::Watt,
            Self::Mile,
            Self::Metre,
            Self::Kilogram,
            Self::KgPerCubicMetre,
        ]
        .into_iter()
        .find(|unit| unit.symbol() == symbol)
        .ok_or(Refusal::UndeclaredUnit.into())
    }
    pub const fn target_scale(self) -> u8 {
        match self {
            Self::Barrel | Self::BarrelMile => 2,
            Self::Fraction | Self::FractionDelta => 9,
            _ => 3,
        }
    }
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum BasisDefinition {
    Gas(GasBase),
    Energy {
        btu: BtuDef,
        joules_per_btu: Rational,
    },
    SiEnergy,
    Liquid(LiqBasis),
    VolumeDistance(LiqBasis),
    Dimensionless,
    AbsolutePressure,
    AbsoluteTemperature,
    TemperatureDelta,
    /// Physical elapsed time, with a second as its SI unit. No calendar day.
    Duration,
    /// Physical power. Mechanical horsepower is explicitly 550 ft·lbf/s.
    Power,
    /// Physical length. The mile is exactly 5280 international feet.
    Length,
    /// Physical mass (extensive, SI base kilogram).
    Mass,
    /// Intensive density (kg/m³) at an explicitly cited liquid standard state (R5-ext1 C-07).
    Density(LiqBasis),
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct BasisRow {
    id: BasisId,
    unit: Unit,
    definition: BasisDefinition,
    source: Source,
}
impl BasisRow {
    pub fn new(
        id: BasisId,
        unit: Unit,
        definition: BasisDefinition,
        source: Source,
    ) -> Result<Self, UnitError> {
        if id.as_str().len() > fpline_formats::qty::MAX_BASIS_LEN {
            return Err(UnitError::Invalid("basis wire length"));
        }
        let identity_matches = match &definition {
            BasisDefinition::Energy { btu, .. } => {
                id.as_str().starts_with("BTU-") && (id.as_str() != "BTU-IT" || *btu == BtuDef::It)
            }
            BasisDefinition::SiEnergy => id.as_str() == "SI",
            BasisDefinition::Gas(_)
            | BasisDefinition::Liquid(_)
            | BasisDefinition::VolumeDistance(_) => id.as_str().starts_with("BASE-"),
            BasisDefinition::Duration => {
                id.as_str().starts_with("BASE-") || (id.as_str() == "SI" && unit == Unit::Second)
            }
            BasisDefinition::Power => {
                id.as_str().starts_with("BASE-") || (id.as_str() == "SI" && unit == Unit::Watt)
            }
            BasisDefinition::Length => {
                id.as_str().starts_with("BASE-") || (id.as_str() == "SI" && unit == Unit::Metre)
            }
            BasisDefinition::Mass => {
                id.as_str().starts_with("BASE-") || (id.as_str() == "SI" && unit == Unit::Kilogram)
            }
            BasisDefinition::Density(_) => id.as_str().starts_with("BASE-"),
            _ => id.as_str() == "SI" || id.as_str().starts_with("BASE-"),
        };
        if !identity_matches {
            return Err(Refusal::BasisMismatch.into());
        }
        let compatible = match (&definition, unit) {
            (BasisDefinition::Gas(_), Unit::Mcf | Unit::ThousandCubicMetres)
            | (BasisDefinition::SiEnergy, Unit::Gigajoule)
            | (BasisDefinition::Liquid(_), Unit::Barrel | Unit::CubicMetre)
            | (BasisDefinition::VolumeDistance(_), Unit::BarrelMile)
            | (BasisDefinition::Dimensionless, Unit::Fraction | Unit::FractionDelta)
            | (BasisDefinition::AbsolutePressure, Unit::Pascal)
            | (BasisDefinition::AbsoluteTemperature, Unit::Kelvin)
            | (BasisDefinition::TemperatureDelta, Unit::KelvinDelta)
            | (BasisDefinition::Duration, Unit::Hour | Unit::Second)
            | (BasisDefinition::Power, Unit::MechanicalHorsepower | Unit::Watt)
            | (BasisDefinition::Length, Unit::Mile | Unit::Metre)
            | (BasisDefinition::Mass, Unit::Kilogram)
            | (BasisDefinition::Density(_), Unit::KgPerCubicMetre) => true,
            (
                BasisDefinition::Energy {
                    btu,
                    joules_per_btu,
                },
                Unit::Dth | Unit::Mmbtu,
            ) => {
                joules_per_btu.is_positive()
                    && (*btu != BtuDef::It || *joules_per_btu == constants::btu_it_joules())
            }
            _ => false,
        };
        if !compatible {
            return Err(Refusal::BasisMismatch.into());
        }
        Ok(Self {
            id,
            unit,
            definition,
            source,
        })
    }
    pub fn id(&self) -> &BasisId {
        &self.id
    }
    pub const fn unit(&self) -> Unit {
        self.unit
    }
    pub fn definition(&self) -> &BasisDefinition {
        &self.definition
    }
    pub fn source(&self) -> &Source {
        &self.source
    }
    pub fn si_factor(&self) -> Result<Rational, UnitError> {
        Ok(match (&self.definition, self.unit) {
            (BasisDefinition::Gas(_), Unit::Mcf) => constants::mcf_cubic_metres(),
            (BasisDefinition::Gas(_), Unit::ThousandCubicMetres) => Rational::from_integer(1000),
            (BasisDefinition::Energy { joules_per_btu, .. }, _) => {
                joules_per_btu.checked_mul(Rational::from_integer(1_000_000))?
            }
            (BasisDefinition::SiEnergy, _) => Rational::from_integer(1_000_000_000),
            (BasisDefinition::Liquid(_), Unit::Barrel) => constants::barrel_cubic_metres(),
            (BasisDefinition::VolumeDistance(_), _) => {
                constants::barrel_cubic_metres().checked_mul(constants::mile_metres())?
            }
            (BasisDefinition::Duration, Unit::Hour) => constants::hour_seconds(),
            (BasisDefinition::Power, Unit::MechanicalHorsepower) => constants::mechanical_horsepower_watts(),
            (BasisDefinition::Length, Unit::Mile) => constants::mile_metres(),
            _ => Rational::ONE,
        })
    }
}
#[derive(Clone, Debug)]
pub struct Registry {
    bases: BTreeMap<(KindId, BasisId), BasisRow>,
    rounding: BTreeMap<RuleId, RoundingRule>,
}
impl Registry {
    pub fn new(
        bases: impl IntoIterator<Item = BasisRow>,
        rounding: impl IntoIterator<Item = RoundingRule>,
    ) -> Result<Self, UnitError> {
        let mut result = Self {
            bases: BTreeMap::new(),
            rounding: BTreeMap::new(),
        };
        for row in bases {
            if result
                .bases
                .insert((row.unit.kind(), row.id.clone()), row)
                .is_some()
            {
                return Err(UnitError::Invalid("duplicate basis registry row"));
            }
        }
        for rule in rounding {
            if result.rounding.insert(rule.id().clone(), rule).is_some() {
                return Err(UnitError::Invalid("duplicate rounding registry row"));
            }
        }
        Ok(result)
    }
    pub fn basis<K: Kind>(&self, id: &BasisId) -> Result<&BasisRow, UnitError> {
        self.basis_for(K::ID, id)
    }
    pub fn basis_for(&self, kind: KindId, id: &BasisId) -> Result<&BasisRow, UnitError> {
        match self.bases.get(&(kind, id.clone())) {
            Some(row) => Ok(row),
            None if self.bases.keys().any(|(_, known)| known == id) => {
                Err(Refusal::BasisMismatch.into())
            }
            None => Err(Refusal::UndeclaredUnit.into()),
        }
    }
    pub fn rounding(&self, id: &RuleId) -> Result<&RoundingRule, UnitError> {
        self.rounding.get(id).ok_or(Refusal::UndeclaredUnit.into())
    }
    pub fn bases(&self) -> impl Iterator<Item = &BasisRow> {
        self.bases.values()
    }
}
