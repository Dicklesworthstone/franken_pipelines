use crate::{Rational, Refusal, Source, UnitError, constants};
use fpline_core::{CalendarId, ClaimId, ClauseId, MeterId, RuleId};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum WaterBasis {
    Dry,
    Saturated,
    AsDelivered,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum BtuDef {
    It,
    F59,
    F60,
    Thermochemical,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum HvBasis {
    GrossReal,
    GrossIdeal,
    NetReal,
    NetIdeal,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum LiqBasis {
    Gsv60F,
    Nsv60F,
    Gsv15C,
    Nsv15C,
    Observed,
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum PressureRef {
    Absolute,
    Gauge { atm: ClaimId },
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum TimeBasis {
    PhysicalDuration,
    GasDay(CalendarId),
    CalendarDay(CalendarId),
    ContractDay(ClauseId),
    BillingPeriod(RuleId),
}
impl TimeBasis {
    pub(crate) fn wire_parts(&self) -> (u8, &str) {
        match self {
            Self::PhysicalDuration => (0, ""),
            Self::GasDay(id) => (1, id.as_str()),
            Self::CalendarDay(id) => (2, id.as_str()),
            Self::ContractDay(id) => (3, id.as_str()),
            Self::BillingPeriod(id) => (4, id.as_str()),
        }
    }
    pub(crate) fn from_wire_parts(tag: u8, id: &str) -> Result<Self, UnitError> {
        let invalid = |_| UnitError::Invalid("daily time basis reference");
        match tag {
            0 if id.is_empty() => Ok(Self::PhysicalDuration),
            1 => CalendarId::parse(id).map(Self::GasDay).map_err(invalid),
            2 => CalendarId::parse(id).map(Self::CalendarDay).map_err(invalid),
            3 => ClauseId::parse(id).map(Self::ContractDay).map_err(invalid),
            4 => RuleId::parse(id).map(Self::BillingPeriod).map_err(invalid),
            _ => Err(UnitError::Invalid("daily time basis tag")),
        }
    }
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PressureUnit {
    Pascal,
    Kilopascal,
    Psi,
}
impl PressureUnit {
    pub fn pascals_per_unit(self) -> Rational {
        match self {
            Self::Pascal => Rational::ONE,
            Self::Kilopascal => Rational::from_integer(1000),
            Self::Psi => constants::psi_pascals(),
        }
    }
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct PressureAbs(Rational);
impl PressureAbs {
    pub fn new(value: Rational, unit: PressureUnit) -> Result<Self, UnitError> {
        let pascals = value.checked_mul(unit.pascals_per_unit())?;
        if !pascals.is_positive() {
            return Err(UnitError::Invalid("absolute pressure"));
        }
        Ok(Self(pascals))
    }
    pub const fn pascals(self) -> Rational {
        self.0
    }
    pub fn in_unit(self, unit: PressureUnit) -> Result<Rational, UnitError> {
        self.0.checked_div(unit.pascals_per_unit())
    }
}
/// Absolute temperatures do not implement addition.
///
/// ```compile_fail
/// use fpline_units::{TempAbs, Rational};
/// let a = TempAbs::kelvin(Rational::from_integer(273)).unwrap();
/// let _ = a + a;
/// ```
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct TempAbs(Rational);
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct TempDelta(Rational);
impl TempAbs {
    pub fn kelvin(value: Rational) -> Result<Self, UnitError> {
        if !value.is_positive() {
            return Err(UnitError::Invalid("absolute temperature"));
        }
        Ok(Self(value))
    }
    pub fn celsius(value: Rational) -> Result<Self, UnitError> {
        Self::kelvin(value.checked_add(Rational::new(27315, 100)?)?)
    }
    pub fn fahrenheit(value: Rational) -> Result<Self, UnitError> {
        Self::kelvin(
            value
                .checked_add(Rational::new(45967, 100)?)?
                .checked_mul(constants::rankine_kelvin())?,
        )
    }
    pub const fn as_kelvin(self) -> Rational {
        self.0
    }
    pub fn add_delta(self, delta: TempDelta) -> Result<Self, UnitError> {
        Self::kelvin(self.0.checked_add(delta.0)?)
    }
    pub fn difference(self, other: Self) -> Result<TempDelta, UnitError> {
        Ok(TempDelta(self.0.checked_sub(other.0)?))
    }
}
impl TempDelta {
    pub const fn kelvin(value: Rational) -> Self {
        Self(value)
    }
    pub fn fahrenheit(value: Rational) -> Result<Self, UnitError> {
        Ok(Self(value.checked_mul(constants::rankine_kelvin())?))
    }
    pub const fn as_kelvin(self) -> Rational {
        self.0
    }
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct GasBase {
    pub pressure: PressureAbs,
    pub temperature: TempAbs,
    pub water: WaterBasis,
    pub source: Source,
}

/// Half-open temporal support. Calendar interpretation belongs to fpline-time.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Period {
    start: i64,
    end: i64,
}
impl Period {
    pub fn new(start: i64, end: i64) -> Result<Self, UnitError> {
        if start >= end {
            return Err(UnitError::Invalid("period"));
        }
        Ok(Self { start, end })
    }
    pub const fn start(self) -> i64 {
        self.start
    }
    pub const fn end(self) -> i64 {
        self.end
    }
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AtmosphericClaim {
    pub id: ClaimId,
    pub meter: MeterId,
    pub period: Period,
    pub pressure: PressureAbs,
    pub source: Source,
}
/// Requires the atmospheric Claim for the same site and exact period. No
/// standard-atmosphere fallback is implicit.
pub fn gauge_to_absolute(
    gauge: Rational,
    unit: PressureUnit,
    meter: &MeterId,
    period: Period,
    atmospheric: Option<&AtmosphericClaim>,
) -> Result<PressureAbs, UnitError> {
    let atmospheric = atmospheric.ok_or(Refusal::GaugeAbsoluteAmbiguity)?;
    if &atmospheric.meter != meter || atmospheric.period != period {
        return Err(Refusal::GaugeAbsoluteAmbiguity.into());
    }
    let pascals = gauge
        .checked_mul(unit.pascals_per_unit())?
        .checked_add(atmospheric.pressure.pascals())?;
    PressureAbs::new(pascals, PressureUnit::Pascal)
}
