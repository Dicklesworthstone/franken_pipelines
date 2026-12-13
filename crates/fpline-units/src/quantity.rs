use crate::{
    AdditiveKind, BasisRow, Kind, KindId, Period, ProductRounding, Rational, Refusal, Registry,
    RoundedInteger, RoundingRule, TimeBasis, Unit, UnitError,
};
use fpline_core::{BasisId, CanonicalF64, ClassifiedOutput, OutputClass, RuleId};
use fpline_formats::QtyParts;
use std::marker::PhantomData;

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct KindAndBasis {
    pub kind: &'static str,
    pub basis: BasisId,
}

/// A checked decimal keeps amount scale and source/reporting precision separate.
/// Different kinds never share an arithmetic method.
///
/// ```compile_fail
/// use fpline_units::{ExactQty, FractionKind, FractionDeltaKind};
/// fn mix(a: ExactQty<FractionKind>, b: ExactQty<FractionDeltaKind>) { a.checked_add(&b); }
/// ```
/// ```compile_fail
/// use fpline_units::{ExactQty, LiquidVolume, VolumeDistance};
/// fn mix(a: ExactQty<LiquidVolume>, b: ExactQty<VolumeDistance>) { a.checked_add(&b); }
/// ```
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ExactQty<K: Kind> {
    mantissa: i128,
    scale: u8,
    source_scale: u8,
    reporting_scale: u8,
    row: BasisRow,
    marker: PhantomData<K>,
}
impl<K: Kind> ClassifiedOutput for ExactQty<K> {
    const OUTPUT_CLASS: OutputClass = OutputClass::Exact;
}
impl<K: Kind> ExactQty<K> {
    pub fn new(
        mantissa: i128,
        scale: u8,
        source_scale: u8,
        reporting_scale: u8,
        basis: BasisId,
        registry: &Registry,
    ) -> Result<Self, UnitError> {
        Self::from_row(
            mantissa,
            scale,
            source_scale,
            reporting_scale,
            registry.basis::<K>(&basis)?.clone(),
        )
    }
    pub(crate) fn from_row(
        mantissa: i128,
        scale: u8,
        source_scale: u8,
        reporting_scale: u8,
        row: BasisRow,
    ) -> Result<Self, UnitError> {
        if row.unit().kind() != K::ID {
            return Err(Refusal::BasisMismatch.into());
        }
        if [scale, source_scale, reporting_scale]
            .into_iter()
            .any(|s| s > 38)
        {
            return Err(UnitError::Invalid("quantity scale"));
        }
        let value = Rational::from_decimal(mantissa, scale)?;
        if K::ID == KindId::Fraction
            && (mantissa < 0 || value.numerator().unsigned_abs() > value.denominator())
        {
            return Err(UnitError::Invalid("fraction outside [0,1]"));
        }
        if matches!(K::ID, KindId::Pressure | KindId::TempAbs | KindId::Density) && mantissa <= 0 {
            return Err(UnitError::Invalid("positive absolute quantity"));
        }
        Ok(Self {
            mantissa,
            scale,
            source_scale,
            reporting_scale,
            row,
            marker: PhantomData,
        })
    }
    pub fn import(
        mantissa: i128,
        scale: u8,
        source_scale: u8,
        reporting_scale: u8,
        unit: &str,
        basis: &str,
        registry: &Registry,
    ) -> Result<Self, UnitError> {
        let unit = Unit::parse(unit)?;
        let basis = BasisId::parse(basis).map_err(|_| Refusal::UndeclaredUnit)?;
        let row = registry.basis::<K>(&basis)?;
        if row.unit() != unit
            && !matches!(
                (row.unit(), unit),
                (Unit::Dth, Unit::Mmbtu) | (Unit::Mmbtu, Unit::Dth)
            )
        {
            return Err(Refusal::BasisMismatch.into());
        }
        Self::new(
            mantissa,
            scale,
            source_scale,
            reporting_scale,
            basis,
            registry,
        )
    }
    pub const fn mantissa(&self) -> i128 {
        self.mantissa
    }
    pub const fn scale(&self) -> u8 {
        self.scale
    }
    pub const fn source_scale(&self) -> u8 {
        self.source_scale
    }
    pub const fn reporting_scale(&self) -> u8 {
        self.reporting_scale
    }
    pub fn basis(&self) -> &BasisId {
        self.row.id()
    }
    pub const fn unit(&self) -> Unit {
        self.row.unit()
    }
    pub fn basis_row(&self) -> &BasisRow {
        &self.row
    }
    pub fn kind_and_basis(&self) -> KindAndBasis {
        KindAndBasis {
            kind: K::ID.name(),
            basis: self.basis().clone(),
        }
    }
    pub fn as_rational(&self) -> Result<Rational, UnitError> {
        Rational::from_decimal(self.mantissa, self.scale)
    }
    pub fn to_parts(&self) -> QtyParts {
        QtyParts {
            mantissa: self.mantissa,
            scale: self.scale,
            kind: K::ID.name().to_owned(),
            basis: self.basis().as_str().to_owned(),
            source_scale: self.source_scale,
            reporting_scale: self.reporting_scale,
            currency: None,
        }
    }
    pub fn from_parts(parts: QtyParts, registry: &Registry) -> Result<Self, UnitError> {
        parts.validate()?;
        if parts.kind != K::ID.name() || parts.currency.is_some() {
            return Err(Refusal::BasisMismatch.into());
        }
        let basis = BasisId::parse(&parts.basis).map_err(|_| Refusal::UndeclaredUnit)?;
        Self::new(
            parts.mantissa,
            parts.scale,
            parts.source_scale,
            parts.reporting_scale,
            basis,
            registry,
        )
    }
    pub fn encode(&self) -> Result<Vec<u8>, UnitError> {
        Ok(fpline_formats::qty::encode(&self.to_parts())?)
    }
    pub fn decode(bytes: &[u8], registry: &Registry) -> Result<Self, UnitError> {
        Self::from_parts(fpline_formats::qty::decode(bytes)?, registry)
    }
    /// Explicitly quantize once under the named rule. Source precision is retained.
    pub fn quantize(
        &self,
        scale: u8,
        rule: &RoundingRule,
    ) -> Result<(Self, RoundedInteger), UnitError> {
        let rounded = self.as_rational()?.round_scaled(scale, rule.mode())?;
        Ok((
            Self::from_row(
                rounded.value,
                scale,
                self.source_scale,
                scale,
                self.row.clone(),
            )?,
            rounded,
        ))
    }
    pub(crate) fn same_basis(&self, other: &Self) -> Result<(), UnitError> {
        if self.row != other.row {
            return Err(Refusal::BasisMismatch.into());
        }
        Ok(())
    }
}
impl<K: AdditiveKind> ExactQty<K> {
    pub fn checked_add(&self, other: &Self) -> Result<Self, UnitError> {
        self.combine(other, false)
    }
    pub fn checked_sub(&self, other: &Self) -> Result<Self, UnitError> {
        self.combine(other, true)
    }
    fn combine(&self, other: &Self, subtract: bool) -> Result<Self, UnitError> {
        self.same_basis(other)?;
        let scale = self.scale.max(other.scale);
        let a = self
            .as_rational()?
            .round_scaled(scale, crate::RoundingMode::Exact)?
            .value;
        let b = other
            .as_rational()?
            .round_scaled(scale, crate::RoundingMode::Exact)?
            .value;
        let mantissa = if subtract {
            a.checked_sub(b)
        } else {
            a.checked_add(b)
        }
        .ok_or(UnitError::Overflow)?;
        Self::from_row(
            mantissa,
            scale,
            self.source_scale.max(other.source_scale),
            self.reporting_scale.max(other.reporting_scale),
            self.row.clone(),
        )
    }
}

mod sealed {
    pub trait Repr {}
}
pub trait Repr: sealed::Repr + Clone {
    fn validate(&self, kind: KindId) -> Result<(), UnitError>;
}
impl sealed::Repr for f64 {}
impl Repr for f64 {
    fn validate(&self, kind: KindId) -> Result<(), UnitError> {
        CanonicalF64::new(*self).map_err(|_| UnitError::Invalid("noncanonical engine value"))?;
        if kind == KindId::Fraction && !(0.0..=1.0).contains(self) {
            return Err(UnitError::Invalid("fraction outside [0,1]"));
        }
        if matches!(kind, KindId::Pressure | KindId::TempAbs | KindId::Density) && *self <= 0.0 {
            return Err(UnitError::Invalid("positive absolute quantity"));
        }
        Ok(())
    }
}
impl sealed::Repr for Rational {}
impl Repr for Rational {
    fn validate(&self, kind: KindId) -> Result<(), UnitError> {
        if kind == KindId::Fraction
            && (self.numerator() < 0 || self.numerator().unsigned_abs() > self.denominator())
        {
            return Err(UnitError::Invalid("fraction outside [0,1]"));
        }
        if matches!(kind, KindId::Pressure | KindId::TempAbs | KindId::Density) && !self.is_positive() {
            return Err(UnitError::Invalid("positive absolute quantity"));
        }
        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Qty<K: Kind, R: Repr = f64> {
    value: R,
    row: BasisRow,
    marker: PhantomData<K>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct EngineCrossing<K: Kind> {
    pub quantity: ExactQty<K>,
    pub rule: RoundingRule,
    pub rounding: ProductRounding,
}

impl<K: Kind> Qty<K, f64> {
    /// Cross from the exact IEEE 754 value under an explicitly cited rule.
    /// The caller declares source precision independently from the binary value.
    pub fn to_exact(
        &self, source_scale: u8, target_scale: u8, rounding: &RuleId, registry: &Registry,
    ) -> Result<EngineCrossing<K>, UnitError> {
        let row = registry.basis::<K>(self.basis())?;
        if row != &self.row {
            return Err(Refusal::BasisMismatch.into());
        }
        crate::rational::decimal_factor(source_scale)?;
        let rule = registry.rounding(rounding)?;
        let rounded = crate::rational::round_engine_f64(self.value, target_scale, rule.mode())?;
        Ok(EngineCrossing {
            quantity: ExactQty::from_row(rounded.value, target_scale, source_scale, target_scale, row.clone())?,
            rule: rule.clone(),
            rounding: rounded,
        })
    }
}

impl<K: Kind, R: Repr> Qty<K, R> {
    pub fn new(value: R, basis: BasisId, registry: &Registry) -> Result<Self, UnitError> {
        value.validate(K::ID)?;
        Ok(Self {
            value,
            row: registry.basis::<K>(&basis)?.clone(),
            marker: PhantomData,
        })
    }
    pub fn value(&self) -> &R {
        &self.value
    }
    pub fn basis(&self) -> &BasisId {
        self.row.id()
    }
    pub fn kind_and_basis(&self) -> KindAndBasis {
        KindAndBasis {
            kind: K::ID.name(),
            basis: self.basis().clone(),
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct DailyQty<K: Kind> {
    quantity: ExactQty<K>,
    time_basis: TimeBasis,
}
impl<K: Kind> DailyQty<K> {
    pub fn new(quantity: ExactQty<K>, time_basis: TimeBasis) -> Self {
        Self {
            quantity,
            time_basis,
        }
    }
    pub fn quantity(&self) -> &ExactQty<K> {
        &self.quantity
    }
    pub fn time_basis(&self) -> &TimeBasis {
        &self.time_basis
    }
    pub fn require_support(&self, expected: &TimeBasis) -> Result<(), UnitError> {
        if &self.time_basis != expected {
            return Err(Refusal::GasDayBoundaryMismatch.into());
        }
        Ok(())
    }

    /// Validate resolved support against the governing daily boundary.
    pub fn require_boundary(&self, expected: &TimeBasis, actual: Period, governing: Period) -> Result<(), UnitError> {
        self.require_support(expected)?;
        if actual != governing {
            return Err(Refusal::GasDayBoundaryMismatch.into());
        }
        Ok(())
    }

    pub fn compare_support(&self, other: &Self, actual: Period, other_period: Period) -> Result<(), UnitError> {
        if self.time_basis != other.time_basis || actual != other_period {
            return Err(Refusal::SupportMismatch.into());
        }
        Ok(())
    }

    /// Daily framing preserves the time basis alongside canonical FMT-QTY-1.
    pub fn encode(&self) -> Result<Vec<u8>, UnitError> {
        let (tag, id) = self.time_basis.wire_parts();
        let len = u16::try_from(id.len()).map_err(|_| UnitError::Invalid("daily time basis length"))?;
        let mut bytes = b"DAY\x01".to_vec();
        bytes.push(tag);
        bytes.extend(len.to_le_bytes());
        bytes.extend(id.as_bytes());
        bytes.extend(self.quantity.encode()?);
        Ok(bytes)
    }

    pub fn decode(bytes: &[u8], registry: &Registry) -> Result<Self, UnitError> {
        let invalid = UnitError::Invalid("daily quantity framing");
        let Some([b'D', b'A', b'Y', 1, tag, lo, hi]) = bytes.get(..7) else {
            return Err(invalid);
        };
        let end = 7 + usize::from(u16::from_le_bytes([*lo, *hi]));
        let raw_id = bytes.get(7..end).ok_or(invalid.clone())?;
        let id = std::str::from_utf8(raw_id).map_err(|_| invalid)?;
        let time_basis = TimeBasis::from_wire_parts(*tag, id)?;
        let quantity = ExactQty::decode(&bytes[end..], registry)?;
        Ok(Self::new(quantity, time_basis))
    }
}
impl<K: AdditiveKind> DailyQty<K> {
    pub fn checked_add(&self, other: &Self) -> Result<Self, UnitError> {
        if self.time_basis != other.time_basis {
            return Err(Refusal::BasisMismatch.into());
        }
        Ok(Self::new(
            self.quantity.checked_add(&other.quantity)?,
            self.time_basis.clone(),
        ))
    }
    /// Multiply a declared calendar-day statistic by an externally resolved
    /// calendar day count. This does not invent a gas-day duration or profile.
    pub fn calendar_total(&self, days: u32) -> Result<Self, UnitError> {
        if !matches!(self.time_basis, TimeBasis::CalendarDay(_)) || days == 0 {
            return Err(Refusal::GasDayBoundaryMismatch.into());
        }
        let q = &self.quantity;
        let mantissa = q
            .mantissa
            .checked_mul(i128::from(days))
            .ok_or(UnitError::Overflow)?;
        Ok(Self::new(
            ExactQty::from_row(
                mantissa,
                q.scale,
                q.source_scale,
                q.reporting_scale,
                q.row.clone(),
            )?,
            self.time_basis.clone(),
        ))
    }
}
