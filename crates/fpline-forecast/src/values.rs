use crate::ScoreError;
use fpline_core::CanonicalF64;

pub(crate) fn label(value: &str) -> Result<(), ScoreError> {
    if value.is_empty() || value.len() > 256
        || !value.bytes().all(|byte| byte.is_ascii_graphic())
    {
        return Err(ScoreError::Invalid("expected a bounded visible-ASCII identity"));
    }
    Ok(())
}

/// Declared sample space and coordinate unit. Identity is exact: no conversion,
/// normalization, source authentication or quantity-registry admission is implied.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct QuantitySpace {
    quantity: String,
    unit: String,
}

impl QuantitySpace {
    pub fn new(quantity: &str, unit: &str) -> Result<Self, ScoreError> {
        label(quantity)?;
        label(unit)?;
        Ok(Self { quantity: quantity.into(), unit: unit.into() })
    }
    pub fn quantity(&self) -> &str { &self.quantity }
    pub fn unit(&self) -> &str { &self.unit }
}

/// A coordinate whose declared quantity and unit travel with its finite value.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct TargetValue {
    space: QuantitySpace,
    value: CanonicalF64,
}

impl TargetValue {
    pub fn new(space: QuantitySpace, value: CanonicalF64) -> Self { Self { space, value } }
    pub fn space(&self) -> &QuantitySpace { &self.space }
    pub const fn value(&self) -> CanonicalF64 { self.value }
    pub(crate) fn raw(&self) -> f64 { self.value.get() }
    pub(crate) fn same_space(&self, other: &Self) -> Result<(), ScoreError> {
        if self.space == other.space { Ok(()) }
        else { Err(ScoreError::Incompatible("different target quantity or unit")) }
    }
}

/// A positive scale in a declared target coordinate; zero variance is a discrete
/// point mass and must be represented by an explicit atomic law instead.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct TargetScale(TargetValue);

impl TargetScale {
    pub fn new(value: TargetValue) -> Result<Self, ScoreError> {
        if value.raw() <= 0.0 { return Err(ScoreError::Invalid("scale must be positive")); }
        Ok(Self(value))
    }
    pub fn target(&self) -> &TargetValue { &self.0 }
    pub(crate) fn raw(&self) -> f64 { self.0.raw() }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Probability(CanonicalF64);

impl Probability {
    pub fn new(value: CanonicalF64) -> Result<Self, ScoreError> {
        if !(0.0..=1.0).contains(&value.get()) {
            return Err(ScoreError::Invalid("probability outside the closed unit interval"));
        }
        Ok(Self(value))
    }
    pub const fn value(self) -> CanonicalF64 { self.0 }
    pub(crate) fn raw(self) -> f64 { self.0.get() }
    pub(crate) fn interior(self) -> Result<(), ScoreError> {
        if self.raw() <= 0.0 || self.raw() >= 1.0 {
            Err(ScoreError::Invalid("probability level must lie strictly between zero and one"))
        } else { Ok(()) }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct PositiveWeight(CanonicalF64);

impl PositiveWeight {
    pub fn new(value: CanonicalF64) -> Result<Self, ScoreError> {
        if value.get() <= 0.0 {
            return Err(ScoreError::Invalid("weight must be strictly positive"));
        }
        Ok(Self(value))
    }
    pub const fn value(self) -> CanonicalF64 { self.0 }
    pub(crate) fn raw(self) -> f64 { self.0.get() }
}

/// Names the same binary event for every report in a comparison.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct EventSpace(String);

impl EventSpace {
    pub fn new(id: &str) -> Result<Self, ScoreError> {
        label(id)?;
        Ok(Self(id.into()))
    }
    pub fn id(&self) -> &str { &self.0 }
}
