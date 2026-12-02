//! Source-declared XBRL accuracy, independent of decimal encoding scale.
//!
//! XBRL 2.1 §§4.6.3–4.6.6 (2013 corrected errata) distinguishes signed
//! decimal places, significant digits, INF and unknown precision (zero).
//! https://www.xbrl.org/Specification/XBRL-2.1/REC-2003-12-31/XBRL-2.1-REC-2003-12-31%2Bcorrected-errata-2013-02-20.html
//! These declarations never rescale or round the as-filed number and do not
//! establish measurement accuracy or a probability distribution.
use crate::RecordError;
use crate::record::Canonical;
use fpline_money::{Ccy, Money};

pub const MAX_FILING_ACCURACY_BYTES: usize = 256;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum FilingAccuracyDeclaration {
    Decimals(i32),
    Precision(u32),
    InfiniteDecimals,
    InfinitePrecision,
}

/// A bounded, validated source attribute. The untrimmed decoded attribute
/// value is retained; the original source bytes remain bound by the FilingFact.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct FilingAccuracy {
    declaration: FilingAccuracyDeclaration,
    raw: String,
}
impl FilingAccuracy {
    pub fn from_xbrl(decimals: Option<&str>, precision: Option<&str>) -> Result<Self, RecordError> {
        let (raw, is_precision) = match (decimals, precision) {
            (Some(value), None) => (value, false),
            (None, Some(value)) => (value, true),
            _ => return Err(RecordError::Invalid("one XBRL accuracy declaration required")),
        };
        if raw.len() > MAX_FILING_ACCURACY_BYTES {
            return Err(RecordError::Invalid("filing accuracy byte bound"));
        }
        let text = raw.trim_matches(|c| matches!(c, ' ' | '\t' | '\r' | '\n'));
        let declaration = if text == "INF" {
            if is_precision { FilingAccuracyDeclaration::InfinitePrecision }
            else { FilingAccuracyDeclaration::InfiniteDecimals }
        } else {
            let digits = text.strip_prefix(['+', '-']).unwrap_or(text);
            if digits.is_empty() || !digits.bytes().all(|byte| byte.is_ascii_digit()) {
                return Err(RecordError::Invalid("filing accuracy integer"));
            }
            if is_precision {
                // XML Schema nonNegativeInteger permits a lexical negative zero.
                let number = if text.starts_with('-') && digits.bytes().all(|b| b == b'0') { 0 }
                    else { text.parse::<u32>().map_err(|_| RecordError::Invalid("filing significant-digit bound"))? };
                FilingAccuracyDeclaration::Precision(number)
            } else {
                FilingAccuracyDeclaration::Decimals(text.parse::<i32>()
                    .map_err(|_| RecordError::Invalid("filing decimal-place bound"))?)
            }
        };
        Ok(Self { declaration, raw: raw.to_owned() })
    }
    pub const fn declaration(&self) -> FilingAccuracyDeclaration { self.declaration }
    pub fn raw(&self) -> &str { &self.raw }
    pub const fn attribute(&self) -> &'static str {
        match self.declaration {
            FilingAccuracyDeclaration::Decimals(_) | FilingAccuracyDeclaration::InfiniteDecimals => "decimals",
            FilingAccuracyDeclaration::Precision(_) | FilingAccuracyDeclaration::InfinitePrecision => "precision",
        }
    }
    /// Infer decimals using integer digit counting, including i128::MIN.
    /// Zero with positive precision has infinite inferred decimals; precision
    /// zero remains unknown even when the lexical value itself is zero.
    pub fn decimal_places(&self, mantissa: i128, scale: u8) -> Result<FilingDecimalPlaces, RecordError> {
        if scale > 38 { return Err(RecordError::Invalid("filing decimal scale")); }
        Ok(match self.declaration {
            FilingAccuracyDeclaration::Decimals(value) => FilingDecimalPlaces::Finite(i64::from(value)),
            FilingAccuracyDeclaration::InfiniteDecimals | FilingAccuracyDeclaration::InfinitePrecision => FilingDecimalPlaces::Infinite,
            FilingAccuracyDeclaration::Precision(0) => FilingDecimalPlaces::Unknown,
            FilingAccuracyDeclaration::Precision(_) if mantissa == 0 => FilingDecimalPlaces::Infinite,
            FilingAccuracyDeclaration::Precision(precision) => {
                let digits = mantissa.unsigned_abs().ilog10() + 1;
                FilingDecimalPlaces::Finite(i64::from(precision) - i64::from(digits) + i64::from(scale))
            }
        })
    }
    pub(super) fn encode(&self, out: &mut Canonical) {
        out.tag(u8::from(self.attribute() == "precision"));
        out.text(&self.raw);
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum FilingDecimalPlaces { Finite(i64), Infinite, Unknown }

/// Exact lexical amount. Accuracy is a separate mandatory field on the
/// ReportedQuantity view; there is deliberately no unsigned reporting scale.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct FilingDecimal {
    pub mantissa: i128,
    pub scale: u8,
    pub source_scale: u8,
}

/// Exact currency amount and source encoding. Monetary accuracy is supplied
/// alongside this value, rather than inferred from the currency's minor unit.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct FilingMoney {
    pub currency: Ccy,
    pub minor: i128,
    pub scale: u8,
    pub source_scale: u8,
}
impl From<Money> for FilingMoney {
    fn from(value: Money) -> Self {
        Self { currency: value.ccy(), minor: value.minor(), scale: value.wire_scale(), source_scale: value.source_scale() }
    }
}
