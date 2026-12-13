use std::fmt::Debug;
mod sealed {
    pub trait Sealed {}
}
#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub enum KindId {
    GasVolume,
    Energy,
    LiquidVolume,
    VolumeDistance,
    Fraction,
    FractionDelta,
    Pressure,
    TempAbs,
    TempDelta,
    Duration,
    Power,
    Length,
    Mass,
    Density,
}
impl KindId {
    pub const fn name(self) -> &'static str {
        match self {
            Self::GasVolume => "std_gas_volume",
            Self::Energy => "energy",
            Self::LiquidVolume => "liq_volume",
            Self::VolumeDistance => "volume_distance",
            Self::Fraction => "fraction",
            Self::FractionDelta => "fraction_delta",
            Self::Pressure => "pressure",
            Self::TempAbs => "temperature_absolute",
            Self::TempDelta => "temperature_delta",
            Self::Duration => "duration",
            Self::Power => "power",
            Self::Length => "length",
            Self::Mass => "mass",
            Self::Density => "density",
        }
    }
}
pub trait Kind: sealed::Sealed + Clone + Copy + Debug + Eq {
    const ID: KindId;
}
pub trait AdditiveKind: Kind {}
macro_rules! kind {
    ($name:ident, $id:ident) => {
        #[derive(Clone, Copy, Debug, Eq, PartialEq)]
        pub struct $name;
        impl sealed::Sealed for $name {}
        impl Kind for $name {
            const ID: KindId = KindId::$id;
        }
    };
}
kind!(GasVolume, GasVolume);
kind!(EnergyKind, Energy);
kind!(LiquidVolume, LiquidVolume);
kind!(VolumeDistance, VolumeDistance);
kind!(FractionKind, Fraction);
kind!(FractionDeltaKind, FractionDelta);
kind!(PressureKind, Pressure);
kind!(TempAbsKind, TempAbs);
kind!(TempDeltaKind, TempDelta);
// Physical scalar kinds do not establish a reporting period, aggregation
// scope, operational availability or calendar convention.
kind!(DurationKind, Duration);
kind!(PowerKind, Power);
kind!(LengthKind, Length);
kind!(MassKind, Mass);
// Intensive fluid density at an explicitly cited standard state.
// Intentionally does NOT implement `AdditiveKind`: averaging densities
// directly is physically invalid (R5-ext1 C-07).
kind!(DensityKind, Density);
impl AdditiveKind for GasVolume {}
impl AdditiveKind for EnergyKind {}
impl AdditiveKind for LiquidVolume {}
impl AdditiveKind for VolumeDistance {}
impl AdditiveKind for FractionKind {}
impl AdditiveKind for FractionDeltaKind {}
impl AdditiveKind for TempDeltaKind {}
impl AdditiveKind for DurationKind {}
impl AdditiveKind for PowerKind {}
impl AdditiveKind for LengthKind {}
impl AdditiveKind for MassKind {}
