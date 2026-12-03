//! The single exact oil-index ceiling function (BD-079/BD-089).
//!
//! A ceiling unit is one hundredth of a cent: USD 0.0001 per barrel. The
//! multiplier must be the published six-decimal notice value, supplied with its
//! source identity. Rounding occurs once, after exact multiplication. Exact
//! half-way products retain both neighboring candidates; they have no selected
//! single value. Movement applicability, dated authority, source disclosure and
//! independent qualification belong to the calling evidence boundary.

use fpline_claim::filing_calculation::{Digest, hash};
use fpline_money::{
    BasisDefinition, BasisRow, Ccy, LiqBasis, MoneyError, Price, ProductRounding,
    RoundingMode, Unit, round_decimal_product,
};
use std::{cmp::Ordering, fmt};

pub const RULES_VERSION: &str = "oil-index-ceiling-v1";
pub const ROUNDING_ID: &str = "ceiling.nearest_hundredth_cent@1";
pub const CEILING_SCALE: u8 = 4;
pub const NOTICE_SCALE: u8 = 6;
const MAX_SOURCE_REFERENCE: usize = 4096;

/// Exact arithmetic errors remain distinct from a legal screen disposition.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum CeilingError {
    Invalid(&'static str),
    CurrencyMismatch,
    BasisMismatch,
    RoundingTie,
    Arithmetic(MoneyError),
}
impl CeilingError {
    pub fn refusal_code(&self) -> Option<u16> {
        match self {
            Self::CurrencyMismatch => Some(182),
            Self::BasisMismatch => Some(180),
            Self::Arithmetic(error) => error.code()
                .and_then(|code| code.strip_prefix("FPLINE-REF-"))
                .and_then(|code| code.parse().ok()),
            Self::Invalid(_) | Self::RoundingTie => None,
        }
    }
    pub const fn exit_code(&self) -> u8 {
        match self { Self::Invalid(_) => 2, _ => 3 }
    }
}
impl fmt::Display for CeilingError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Invalid(field) => write!(f, "invalid ceiling input: {field}"),
            Self::CurrencyMismatch => f.write_str("FPLINE-REF-182: an oil ceiling requires USD"),
            Self::BasisMismatch => f.write_str("FPLINE-REF-180: the exact barrel denominator and basis must match"),
            Self::RoundingTie => f.write_str("undecidable: rounding_tie; retain both ceiling candidates"),
            Self::Arithmetic(error) => error.fmt(f),
        }
    }
}
impl std::error::Error for CeilingError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self { Self::Arithmetic(error) => Some(error), _ => None }
    }
}
impl From<MoneyError> for CeilingError {
    fn from(error: MoneyError) -> Self { Self::Arithmetic(error) }
}

/// A bounded citation and the digest of the referenced source or selected
/// evidence receipt. This is an in-process handoff, not proof of admission.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SourceIdentity {
    reference: String,
    digest: Digest,
}
impl SourceIdentity {
    pub fn new(reference: impl Into<String>, digest: Digest) -> Result<Self, CeilingError> {
        let reference = reference.into();
        if reference.trim().is_empty() || reference.len() > MAX_SOURCE_REFERENCE
            || reference.chars().any(char::is_control) {
            return Err(CeilingError::Invalid("source reference"));
        }
        nonzero(digest)?;
        Ok(Self { reference, digest })
    }
    pub fn reference(&self) -> &str { &self.reference }
    pub const fn digest(&self) -> Digest { self.digest }
}

/// Nonnegative integer hundredths of a cent per barrel, with the original
/// exact Price and full cited denominator row retained. No cent rounding is
/// permitted when constructing this type.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CeilingCents {
    units: i128,
    price: Price,
    basis: BasisRow,
}
impl CeilingCents {
    pub fn from_price(price: Price, basis: BasisRow) -> Result<Self, CeilingError> {
        if price.ccy() != Ccy::Usd { return Err(CeilingError::CurrencyMismatch); }
        if price.mantissa() < 0 { return Err(CeilingError::Invalid("negative ceiling")); }
        if price.per().kind != "liq_volume" || &price.per().basis != basis.id()
            || basis.unit() != Unit::Barrel
            || !matches!(basis.definition(), BasisDefinition::Liquid(_)) {
            return Err(CeilingError::BasisMismatch);
        }
        // A name alone cannot establish barrel rather than cubic-metre units,
        // or distinguish net, gross and observed liquid constructions.
        SourceIdentity::new(basis.source().reference(), basis.source().digest())?;
        let exact = round_decimal_product(
            price.mantissa(), price.scale(), 1, 0, CEILING_SCALE, RoundingMode::Exact,
        ).map_err(MoneyError::from)?;
        Ok(Self { units: exact.value, price, basis })
    }
    /// Count of USD 0.0001/barrel units, never currency minor units.
    pub const fn units(&self) -> i128 { self.units }
    pub fn price(&self) -> &Price { &self.price }
    pub fn basis(&self) -> &BasisRow { &self.basis }
    pub fn checked_cmp(&self, other: &Self) -> Result<Ordering, CeilingError> {
        if self.basis != other.basis { return Err(CeilingError::BasisMismatch); }
        Ok(self.units.cmp(&other.units))
    }
    fn computed(units: i128, denominator: &Self) -> Result<Self, CeilingError> {
        let price = Price::new(Ccy::Usd, units, CEILING_SCALE, denominator.price.per().clone())?;
        Self::from_price(price, denominator.basis.clone())
    }
}

/// A ceiling seed and its own source. A prior filed rate must not be relabelled
/// as this operand merely because it shares the movement's grain.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CeilingOperand {
    amount: CeilingCents,
    source: SourceIdentity,
}
impl CeilingOperand {
    pub const fn new(amount: CeilingCents, source: SourceIdentity) -> Self { Self { amount, source } }
    pub fn amount(&self) -> &CeilingCents { &self.amount }
    pub fn source(&self) -> &SourceIdentity { &self.source }
}

/// The published notice decimal. An unrounded reconstruction or differently
/// declared precision cannot enter through this type's constructor.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct NoticeMultiplier {
    mantissa: i128,
    source: SourceIdentity,
}
impl NoticeMultiplier {
    pub fn from_decimal(mantissa: i128, scale: u8, source: SourceIdentity) -> Result<Self, CeilingError> {
        if scale != NOTICE_SCALE { return Err(CeilingError::Invalid("notice multiplier must declare six decimals")); }
        if mantissa < 0 { return Err(CeilingError::Invalid("negative notice multiplier")); }
        Ok(Self { mantissa, source })
    }
    pub const fn mantissa(&self) -> i128 { self.mantissa }
    pub const fn scale(&self) -> u8 { NOTICE_SCALE }
    pub fn source(&self) -> &SourceIdentity { &self.source }
}

/// Only this implemented rules version is constructible. The digest binds the
/// actual kernel source bytes; it is not an executable or oracle attestation.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CeilingRules {
    fn_digest: Digest,
}
impl CeilingRules {
    pub fn v1() -> Self { Self { fn_digest: hash(include_bytes!("ceiling.rs")) } }
    pub fn new(rules_version: &str, rounding_id: &str) -> Result<Self, CeilingError> {
        if rules_version != RULES_VERSION { return Err(CeilingError::Invalid("unsupported ceiling rules version")); }
        if rounding_id != ROUNDING_ID { return Err(CeilingError::Invalid("unsupported ceiling rounding id")); }
        Ok(Self::v1())
    }
    pub const fn rules_version(&self) -> &'static str { RULES_VERSION }
    pub const fn rounding_id(&self) -> &'static str { ROUNDING_ID }
    pub const fn fn_digest(&self) -> Digest { self.fn_digest }
}

/// Both named nearest-rounding evaluations retain the original exact
/// truncation fraction in hundredth-cent units. Their values differ only at an
/// exact half. No wide unrounded product is narrowed to a Price or i128.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct CeilingRoundingWitness {
    pub half_down: ProductRounding,
    pub half_up: ProductRounding,
}

/// Arithmetic result, with all operands and source identities. These public
/// getters are for callers already holding the supplied inputs. A named or
/// restricted movement result must apply its retained disclosure guard.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CeilingOutcome {
    prior: CeilingOperand,
    multiplier: NoticeMultiplier,
    rules: CeilingRules,
    lower: CeilingCents,
    upper: CeilingCents,
    rounding: CeilingRoundingWitness,
    fingerprint: Digest,
}
impl CeilingOutcome {
    pub fn prior(&self) -> &CeilingOperand { &self.prior }
    pub fn multiplier(&self) -> &NoticeMultiplier { &self.multiplier }
    pub fn rules(&self) -> &CeilingRules { &self.rules }
    pub fn lower(&self) -> &CeilingCents { &self.lower }
    pub fn upper(&self) -> &CeilingCents { &self.upper }
    pub const fn rounding_tie(&self) -> bool { self.lower.units != self.upper.units }
    pub fn single_value(&self) -> Result<&CeilingCents, CeilingError> {
        if self.rounding_tie() { Err(CeilingError::RoundingTie) } else { Ok(&self.lower) }
    }
    pub const fn rounding_witness(&self) -> &CeilingRoundingWitness { &self.rounding }
    pub const fn fingerprint(&self) -> Digest { self.fingerprint }

    /// Versioned arithmetic receipt bytes, not a registered persistent `oic_`
    /// record. Declared scales, source identities, full basis and rules enter
    /// the identity even when two inputs have the same numerical value.
    pub fn canonical_bytes(&self) -> Vec<u8> {
        let mut out = Encoder::new(b"fpline.oil-index-ceiling/1\0");
        out.text(self.rules.rules_version()); out.text(self.rules.rounding_id());
        out.digest(self.rules.fn_digest());
        out.ceiling(&self.prior.amount); out.source(&self.prior.source);
        out.i128(self.multiplier.mantissa); out.byte(self.multiplier.scale());
        out.source(&self.multiplier.source);
        out.ceiling(&self.lower); out.ceiling(&self.upper);
        out.byte(u8::from(self.rounding_tie()));
        out.rounding(&self.rounding.half_down); out.rounding(&self.rounding.half_up);
        out.0
    }
}

/// Compute one index-year step at the published notice precision. This is the
/// only ceiling formula; per-year rounding must not be replaced by multiplying
/// several notice factors and rounding once at the end.
pub fn next(
    prior: &CeilingOperand, multiplier: &NoticeMultiplier, rules: &CeilingRules,
) -> Result<CeilingOutcome, CeilingError> {
    let evaluate = |mode| round_decimal_product(
        prior.amount.units, CEILING_SCALE,
        multiplier.mantissa, NOTICE_SCALE, CEILING_SCALE, mode,
    ).map_err(MoneyError::from).map_err(CeilingError::from);
    let half_down = evaluate(RoundingMode::HalfDown)?;
    let half_up = evaluate(RoundingMode::HalfUp)?;
    let lower = CeilingCents::computed(half_down.value, &prior.amount)?;
    let upper = CeilingCents::computed(half_up.value, &prior.amount)?;
    let mut result = CeilingOutcome {
        prior: prior.clone(), multiplier: multiplier.clone(), rules: rules.clone(),
        lower, upper, rounding: CeilingRoundingWitness { half_down, half_up },
        fingerprint: Digest::from_bytes([0; 32]),
    };
    result.fingerprint = hash(&result.canonical_bytes());
    Ok(result)
}

fn nonzero(digest: Digest) -> Result<(), CeilingError> {
    if digest.as_bytes().iter().all(|byte| *byte == 0) {
        Err(CeilingError::Invalid("zero source digest"))
    } else { Ok(()) }
}

struct Encoder(Vec<u8>);
impl Encoder {
    fn new(domain: &[u8]) -> Self { Self(domain.to_vec()) }
    fn byte(&mut self, value: u8) { self.0.push(value); }
    fn u64(&mut self, value: u64) { self.0.extend_from_slice(&value.to_le_bytes()); }
    fn i128(&mut self, value: i128) { self.0.extend_from_slice(&value.to_le_bytes()); }
    fn text(&mut self, value: &str) {
        self.u64(u64::try_from(value.len()).expect("bounded source text"));
        self.0.extend_from_slice(value.as_bytes());
    }
    fn digest(&mut self, value: Digest) { self.0.extend_from_slice(value.as_bytes()); }
    fn source(&mut self, source: &SourceIdentity) {
        self.text(source.reference()); self.digest(source.digest());
    }
    fn ceiling(&mut self, ceiling: &CeilingCents) {
        self.i128(ceiling.units);
        self.text(ceiling.price.ccy().code()); self.i128(ceiling.price.mantissa());
        self.byte(ceiling.price.scale()); self.text(ceiling.price.per().kind);
        self.text(ceiling.price.per().basis.as_str());
        self.text(ceiling.basis.id().as_str()); self.text(ceiling.basis.unit().symbol());
        // Every constructible ceiling has a Liquid definition. Retaining the
        // entire physical definition prevents a shared name from erasing a
        // net/gross or temperature-basis difference.
        match ceiling.basis.definition() {
            BasisDefinition::Liquid(basis) => self.byte(match basis {
                LiqBasis::Gsv60F => 0, LiqBasis::Nsv60F => 1,
                LiqBasis::Gsv15C => 2, LiqBasis::Nsv15C => 3, LiqBasis::Observed => 4,
            }),
            _ => unreachable!("validated liquid ceiling denominator"),
        }
        self.text(ceiling.basis.source().reference()); self.digest(ceiling.basis.source().digest());
    }
    fn rounding(&mut self, rounding: &ProductRounding) {
        self.i128(rounding.value);
        for limb in rounding.remainder { self.u64(limb); }
        for limb in rounding.denominator { self.u64(limb); }
        self.byte(u8::from(rounding.negative));
    }
}
