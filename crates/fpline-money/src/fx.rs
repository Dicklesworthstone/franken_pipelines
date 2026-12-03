use crate::{Ccy, Money, MoneyError, Refusal, RoundingWitness, rounding};
use fpline_units::{
    ClaimId, ClassifiedOutput, DomainId, OutputClass, Rational, RoundingRule, Source, TariffId,
};
use std::{fmt, str::FromStr};

/// A Gregorian civil date, independent of clocks and time zones.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub struct FxDate {
    year: u16,
    month: u8,
    day: u8,
}
impl FromStr for FxDate {
    type Err = MoneyError;
    fn from_str(text: &str) -> Result<Self, Self::Err> {
        let b = text.as_bytes();
        if b.len() != 10
            || b[4] != b'-'
            || b[7] != b'-'
            || b.iter()
                .enumerate()
                .any(|(i, ch)| i != 4 && i != 7 && !ch.is_ascii_digit())
        {
            return Err(MoneyError::Invalid("FX date"));
        }
        let year = text[..4]
            .parse::<u16>()
            .map_err(|_| MoneyError::Invalid("FX date"))?;
        let month = text[5..7]
            .parse::<u8>()
            .map_err(|_| MoneyError::Invalid("FX date"))?;
        let day = text[8..]
            .parse::<u8>()
            .map_err(|_| MoneyError::Invalid("FX date"))?;
        let leap =
            year.is_multiple_of(4) && (!year.is_multiple_of(100) || year.is_multiple_of(400));
        let days = match month {
            1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
            4 | 6 | 9 | 11 => 30,
            2 => {
                if leap {
                    29
                } else {
                    28
                }
            }
            _ => return Err(MoneyError::Invalid("FX date")),
        };
        if year == 0 || day == 0 || day > days {
            return Err(MoneyError::Invalid("FX date"));
        }
        Ok(Self { year, month, day })
    }
}
impl fmt::Display for FxDate {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:04}-{:02}-{:02}", self.year, self.month, self.day)
    }
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct FxPair {
    pub from: Ccy,
    pub to: Ccy,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum FxRateType {
    DailyAverage,
    Spot,
    MonthlyAverage,
    Contractual,
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum FxSource {
    BankOfCanada(Source),
    FedH10(Source),
    Contract { reference: DomainId, source: Source },
    Tariff { reference: TariffId, source: Source },
}
impl FxSource {
    pub fn citation(&self) -> &Source {
        match self {
            Self::BankOfCanada(source)
            | Self::FedH10(source)
            | Self::Contract { source, .. }
            | Self::Tariff { source, .. } => source,
        }
    }
    fn validate(&self) -> Result<(), MoneyError> {
        if let Self::Contract { reference, .. } = self
            && !reference.as_str().starts_with("CTR-")
        {
            return Err(Refusal::InvalidFxClaim.into());
        }
        Ok(())
    }
}
/// A construction request. The constructor validates it before admitting an FX
/// value; registry/evidence authorities must separately admit the cited Claim.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct FxClaimSpec {
    pub id: ClaimId,
    pub pair: FxPair,
    pub rate: Rational,
    pub rate_type: FxRateType,
    pub source: FxSource,
    pub valid_date: FxDate,
    pub vintage: String,
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct FxClaim {
    spec: FxClaimSpec,
}
impl FxClaim {
    pub fn new(spec: FxClaimSpec) -> Result<Self, MoneyError> {
        if spec.pair.from == spec.pair.to
            || !spec.rate.is_positive()
            || spec.vintage.trim().is_empty()
            || spec.vintage.len() > 256
        {
            return Err(Refusal::InvalidFxClaim.into());
        }
        spec.source.validate()?;
        Ok(Self { spec })
    }
    pub fn id(&self) -> &ClaimId {
        &self.spec.id
    }
    pub const fn pair(&self) -> FxPair {
        self.spec.pair
    }
    pub const fn rate(&self) -> Rational {
        self.spec.rate
    }
    pub const fn rate_type(&self) -> FxRateType {
        self.spec.rate_type
    }
    pub fn source(&self) -> &FxSource {
        &self.spec.source
    }
    pub const fn valid_date(&self) -> FxDate {
        self.spec.valid_date
    }
    pub fn vintage(&self) -> &str {
        &self.spec.vintage
    }
}
impl ClassifiedOutput for FxClaim {
    const OUTPUT_CLASS: OutputClass = OutputClass::Exact;
}
impl ClassifiedOutput for FxDate {
    const OUTPUT_CLASS: OutputClass = OutputClass::Exact;
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct FxConversion {
    pub source_amount: Money,
    pub amount: Money,
    pub exact_major: crate::rounding::ExactMajor,
    pub claim: FxClaim,
    pub applicable_date: FxDate,
    pub rounding: RoundingWitness,
}
impl ClassifiedOutput for FxConversion {
    const OUTPUT_CLASS: OutputClass = OutputClass::Exact;
}

/// Convert only under a positive, correctly oriented Claim for this exact date.
/// A missing Claim never falls back to an identity or a market-rate guess.
pub fn convert_fx(
    amount: Money,
    target: Ccy,
    applicable_date: FxDate,
    claim: Option<&FxClaim>,
    rule: &RoundingRule,
) -> Result<FxConversion, MoneyError> {
    let claim = claim.ok_or(Refusal::MissingFxClaim)?;
    if claim.valid_date() != applicable_date {
        return Err(Refusal::FxDateMismatch.into());
    }
    if claim.pair()
        != (FxPair {
            from: amount.ccy(),
            to: target,
        })
    {
        return Err(Refusal::FxPairMismatch.into());
    }
    let settled = rounding::settle_fx(amount, target, claim.rate(), rule)?;
    Ok(FxConversion {
        source_amount: amount,
        amount: settled.amount,
        exact_major: settled.exact_major,
        claim: claim.clone(),
        applicable_date,
        rounding: settled.rounding,
    })
}
