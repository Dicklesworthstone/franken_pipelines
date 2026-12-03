//! Exact lexical values for schedule mapping (BD-055).
//!
//! Parsing never establishes a filing's authority, unit, timezone, vintage or
//! observation class. The mapper retains its source locator and original token.
//! Numeric accuracy declarations such as XBRL `decimals` are not scale factors.
use fpline_money::{Ccy, Money, MoneyError, MoneyPrecision};
use fpline_time::CivilDate;
use fpline_units::Rational;
use std::fmt;

pub const MAX_DECIMAL_BYTES: usize = 256;
pub const MAX_DURATION_BYTES: usize = 512;
pub const MAX_DATE_BYTES: usize = 4096;
pub const MAX_DATE_MEMBERS: usize = 256;
const MAX_SCALE: u8 = 38;

/// Fixed categories never echo a private or malformed source token.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum LexicalError {
    InvalidDecimal,
    InvalidDuration,
    UnsupportedDuration,
    InvalidDate,
    Precision,
    Overflow,
    FractionalMinorUnit,
    NonTerminatingDecimal,
    ResourceLimit,
}
impl fmt::Display for LexicalError {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        out.write_str(match self {
            Self::InvalidDecimal => "invalid finite decimal token",
            Self::InvalidDuration => "invalid nonnegative duration token",
            Self::UnsupportedDuration => "duration uses an unsupported calendar component",
            Self::InvalidDate => "invalid or unsupported observed date support",
            Self::Precision => "decimal scale exceeds the exact representation",
            Self::Overflow => "exact lexical arithmetic overflow",
            Self::FractionalMinorUnit => "amount is not exact in currency minor units",
            Self::NonTerminatingDecimal => "exact hours have no finite decimal representation",
            Self::ResourceLimit => "lexical input exceeds its resource bound",
        })
    }
}
impl std::error::Error for LexicalError {}

/// `mantissa * 10^-scale`. Scientific notation is expanded exactly, retaining
/// trailing fractional zeros at the exponent-adjusted source scale.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Decimal {
    pub mantissa: i128,
    pub scale: u8,
    pub source_scale: u8,
}
impl Decimal {
    fn validate(self) -> Result<(), LexicalError> {
        if self.scale > MAX_SCALE || self.source_scale > MAX_SCALE {
            return Err(LexicalError::Precision);
        }
        Ok(())
    }
    pub fn as_rational(self) -> Result<Rational, LexicalError> {
        self.validate()?;
        Rational::from_decimal(self.mantissa, self.scale).map_err(|_| LexicalError::Overflow)
    }
    /// Convert major currency units without rounding, implicit FX or loss of
    /// source encoding precision. Reporting precision remains an explicit input.
    pub fn to_money(self, currency: Ccy, reporting_scale: u8) -> Result<Money, LexicalError> {
        self.validate()?;
        if reporting_scale > MAX_SCALE { return Err(LexicalError::Precision); }
        let minor_scale = currency.minor_scale();
        let factor = 10_i128.pow(u32::from(self.scale.abs_diff(minor_scale)));
        let minor = if self.scale <= minor_scale {
            self.mantissa.checked_mul(factor).ok_or(LexicalError::Overflow)?
        } else {
            if self.mantissa % factor != 0 { return Err(LexicalError::FractionalMinorUnit); }
            self.mantissa / factor
        };
        Money::with_precision(currency, minor, MoneyPrecision {
            scale: self.scale, source_scale: self.source_scale, reporting_scale,
        }).map_err(|error| match error {
            MoneyError::Overflow => LexicalError::Overflow,
            MoneyError::PrecisionLoss => LexicalError::FractionalMinorUnit,
            _ => LexicalError::Precision,
        })
    }
}

fn trim_xml_space(raw: &str) -> &str {
    raw.trim_matches(|c| matches!(c, ' ' | '\t' | '\r' | '\n'))
}

/// Parse a finite ASCII decimal, optionally with `e`/`E` exponent and sign.
/// Leading/trailing XML whitespace is accepted; grouping separators, NaN,
/// infinities, internal whitespace and non-ASCII digits are refused.
pub fn parse_decimal(raw: &str) -> Result<Decimal, LexicalError> {
    if raw.len() > MAX_DECIMAL_BYTES { return Err(LexicalError::ResourceLimit); }
    let bytes = trim_xml_space(raw).as_bytes();
    let mut at = 0;
    let negative = match bytes.first() {
        Some(b'-') => { at += 1; true },
        Some(b'+') => { at += 1; false },
        _ => false,
    };
    let mut coefficient = 0_i128;
    let mut digits = 0;
    let mut fractional = 0_i32;
    let mut point = false;
    while let Some(&byte) = bytes.get(at) {
        if byte.is_ascii_digit() {
            // Accumulate negatively so the full i128::MIN domain is supported.
            coefficient = coefficient.checked_mul(10)
                .and_then(|value| value.checked_sub(i128::from(byte - b'0')))
                .ok_or(LexicalError::Overflow)?;
            digits += 1;
            if point { fractional += 1; }
            at += 1;
        } else if byte == b'.' && !point {
            point = true; at += 1;
        } else { break; }
    }
    if digits == 0 { return Err(LexicalError::InvalidDecimal); }
    let mut exponent = 0_i32;
    if matches!(bytes.get(at), Some(b'e' | b'E')) {
        at += 1;
        let exponent_negative = match bytes.get(at) {
            Some(b'-') => { at += 1; true },
            Some(b'+') => { at += 1; false },
            _ => false,
        };
        let start = at;
        while let Some(&byte) = bytes.get(at) {
            if !byte.is_ascii_digit() { break; }
            exponent = exponent.checked_mul(10)
                .and_then(|value| value.checked_add(i32::from(byte - b'0')))
                .ok_or(LexicalError::Overflow)?;
            at += 1;
        }
        if at == start { return Err(LexicalError::InvalidDecimal); }
        if exponent_negative { exponent = -exponent; }
    }
    if at != bytes.len() { return Err(LexicalError::InvalidDecimal); }
    let mut mantissa = if negative { coefficient }
        else { coefficient.checked_neg().ok_or(LexicalError::Overflow)? };
    let effective_scale = fractional.checked_sub(exponent).ok_or(LexicalError::Overflow)?;
    let scale = if effective_scale < 0 {
        let places = effective_scale.unsigned_abs();
        if mantissa != 0 {
            if places > u32::from(MAX_SCALE) { return Err(LexicalError::Overflow); }
            mantissa = mantissa.checked_mul(10_i128.pow(places)).ok_or(LexicalError::Overflow)?;
        }
        0
    } else {
        if effective_scale > i32::from(MAX_SCALE) { return Err(LexicalError::Precision); }
        effective_scale as u8
    };
    Ok(Decimal { mantissa, scale, source_scale: scale })
}

/// A duration's exact elapsed hours and original spelling, before quantity or
/// schedule admission. No civil months, years or timezones are inferred.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ParsedDuration {
    raw_token: String,
    hours: Rational,
}
impl ParsedDuration {
    pub fn raw_token(&self) -> &str { &self.raw_token }
    pub const fn hours(&self) -> Rational { self.hours }
    /// Return minimal finite decimal hours. This transformed representation does
    /// not claim the original duration's accuracy; its exact spelling is retained.
    pub fn decimal_hours(&self) -> Result<Decimal, LexicalError> { finite_decimal(self.hours) }
}

/// Nonnegative ISO-8601 day/hour/minute/second subset. Components are ordered
/// and unique; a fractional component must be the last component. Weeks, months,
/// years, signed durations and decimal commas are unsupported rather than guessed.
pub fn parse_duration(raw: &str) -> Result<ParsedDuration, LexicalError> {
    if raw.len() > MAX_DURATION_BYTES { return Err(LexicalError::ResourceLimit); }
    let text = trim_xml_space(raw);
    let bytes = text.as_bytes();
    if bytes.first() != Some(&b'P') { return Err(LexicalError::InvalidDuration); }
    let mut at = 1;
    let mut in_time = false;
    let mut rank = 0;
    let mut fractional = false;
    let mut hours = Rational::ZERO;
    while at < bytes.len() {
        if bytes[at] == b'T' {
            if in_time || at + 1 == bytes.len() { return Err(LexicalError::InvalidDuration); }
            in_time = true; at += 1; continue;
        }
        if fractional { return Err(LexicalError::InvalidDuration); }
        let start = at;
        while bytes.get(at).is_some_and(|b| b.is_ascii_digit() || *b == b'.') { at += 1; }
        if at == start || !bytes[start].is_ascii_digit() || bytes[at - 1] == b'.' {
            return Err(LexicalError::InvalidDuration);
        }
        let number = parse_decimal(&text[start..at]).map_err(|error| match error {
            LexicalError::InvalidDecimal => LexicalError::InvalidDuration, other => other,
        })?;
        let (next_rank, factor) = match bytes.get(at) {
            Some(b'D') if !in_time => (1, Rational::from_integer(24)),
            Some(b'H') if in_time => (2, Rational::ONE),
            Some(b'M') if in_time => (3, Rational::new(1, 60).map_err(|_| LexicalError::Overflow)?),
            Some(b'S') if in_time => (4, Rational::new(1, 3600).map_err(|_| LexicalError::Overflow)?),
            Some(b'Y' | b'W') => return Err(LexicalError::UnsupportedDuration),
            Some(b'M') if !in_time => return Err(LexicalError::UnsupportedDuration),
            _ => return Err(LexicalError::InvalidDuration),
        };
        if next_rank <= rank { return Err(LexicalError::InvalidDuration); }
        hours = hours.checked_add(number.as_rational()?.checked_mul(factor)
            .map_err(|_| LexicalError::Overflow)?).map_err(|_| LexicalError::Overflow)?;
        rank = next_rank;
        fractional = text[start..at].contains('.');
        at += 1;
    }
    if rank == 0 { return Err(LexicalError::InvalidDuration); }
    Ok(ParsedDuration { raw_token: raw.to_owned(), hours })
}

/// Exact finite decimal hours, suitable for a mapped duration value. A duration
/// such as `PT1M` is retained by `parse_duration` but refused here rather than rounded.
pub fn parse_duration_hours(raw: &str) -> Result<Decimal, LexicalError> {
    parse_duration(raw)?.decimal_hours()
}

fn finite_decimal(value: Rational) -> Result<Decimal, LexicalError> {
    let mut denominator = value.denominator();
    let mut twos = 0_u8;
    let mut fives = 0_u8;
    while denominator.is_multiple_of(2) { denominator /= 2; twos += 1; }
    while denominator.is_multiple_of(5) { denominator /= 5; fives += 1; }
    if denominator != 1 { return Err(LexicalError::NonTerminatingDecimal); }
    let scale = twos.max(fives);
    if scale > MAX_SCALE { return Err(LexicalError::Precision); }
    let factor = 10_u128.pow(u32::from(scale)) / value.denominator();
    let magnitude = value.numerator().unsigned_abs().checked_mul(factor).ok_or(LexicalError::Overflow)?;
    let mantissa = if value.numerator() < 0 && magnitude == 1_u128 << 127 { i128::MIN }
        else {
            let amount = i128::try_from(magnitude).map_err(|_| LexicalError::Overflow)?;
            if value.numerator() < 0 { -amount } else { amount }
        };
    Ok(Decimal { mantissa, scale, source_scale: scale })
}

/// Civil dates are retained without inventing an instant, timezone, gap-filling
/// observation or a contiguous range for a list of separate reported dates.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum DateSupport {
    Single(CivilDate),
    /// Original listed order, including repeated dates, is retained.
    List(Vec<CivilDate>),
    InclusiveRange { start: CivilDate, end: CivilDate },
}
impl DateSupport {
    pub fn contains(&self, date: CivilDate) -> bool {
        match self {
            Self::Single(value) => *value == date,
            Self::List(values) => values.contains(&date),
            Self::InclusiveRange { start, end } => *start <= date && date <= *end,
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PeakDates { raw_token: String, support: DateSupport }
impl PeakDates {
    pub fn raw_token(&self) -> &str { &self.raw_token }
    pub fn support(&self) -> &DateSupport { &self.support }
    pub fn into_support(self) -> DateSupport { self.support }
}

/// Supported p.518 spellings are full English month dates, US `M/D/YYYY` dates,
/// ISO civil dates, comma-separated lists, and ranges separated by ` - ` or an
/// en dash. A range may state its common year only on the right; the parser never
/// infers a different year to make a reversed range chronological.
pub fn parse_peak_dates(raw: &str) -> Result<PeakDates, LexicalError> {
    if raw.len() > MAX_DATE_BYTES { return Err(LexicalError::ResourceLimit); }
    let text = trim_xml_space(raw);
    if text.is_empty() { return Err(LexicalError::InvalidDate); }
    let support = if let Ok(date) = single_date(text) {
        DateSupport::Single(date)
    } else if let Some((left, right)) = text.split_once(" - ").or_else(|| text.split_once('–')) {
        let end = single_date(trim_xml_space(right))?;
        let left = trim_xml_space(left);
        let start = single_date(left).or_else(|_| english_without_year(left, end.year()))?;
        if start > end { return Err(LexicalError::InvalidDate); }
        DateSupport::InclusiveRange { start, end }
    } else {
        let mut parts = text.split(',');
        let mut dates = Vec::new();
        while let Some(part) = parts.next() {
            if dates.len() == MAX_DATE_MEMBERS { return Err(LexicalError::ResourceLimit); }
            let part = trim_xml_space(part);
            let date = match single_date(part) {
                Ok(date) => date,
                Err(_) => {
                    let year = parts.next().ok_or(LexicalError::InvalidDate)?;
                    let year = four_digit_year(trim_xml_space(year))?;
                    english_without_year(part, year)?
                },
            };
            dates.push(date);
        }
        if dates.len() < 2 { return Err(LexicalError::InvalidDate); }
        DateSupport::List(dates)
    };
    Ok(PeakDates { raw_token: raw.to_owned(), support })
}

fn number(text: &str, max_digits: usize) -> Result<u32, LexicalError> {
    if text.is_empty() || text.len() > max_digits || !text.bytes().all(|b| b.is_ascii_digit()) {
        return Err(LexicalError::InvalidDate);
    }
    text.bytes().try_fold(0_u32, |value, byte| value.checked_mul(10)
        .and_then(|value| value.checked_add(u32::from(byte - b'0'))).ok_or(LexicalError::InvalidDate))
}
fn four_digit_year(text: &str) -> Result<i32, LexicalError> {
    if text.len() != 4 { return Err(LexicalError::InvalidDate); }
    Ok(number(text, 4)? as i32)
}
fn month(text: &str) -> Result<u8, LexicalError> {
    const MONTHS: [&str; 12] = ["January", "February", "March", "April", "May", "June",
        "July", "August", "September", "October", "November", "December"];
    MONTHS.iter().position(|month| text.eq_ignore_ascii_case(month))
        .map(|index| (index + 1) as u8).ok_or(LexicalError::InvalidDate)
}
fn civil(year: i32, month: u32, day: u32) -> Result<CivilDate, LexicalError> {
    let month = u8::try_from(month).map_err(|_| LexicalError::InvalidDate)?;
    let day = u8::try_from(day).map_err(|_| LexicalError::InvalidDate)?;
    CivilDate::new(year, month, day).map_err(|_| LexicalError::InvalidDate)
}
fn english_without_year(text: &str, year: i32) -> Result<CivilDate, LexicalError> {
    let mut words = text.split_ascii_whitespace();
    let month = month(words.next().ok_or(LexicalError::InvalidDate)?)?;
    let day = words.next().ok_or(LexicalError::InvalidDate)?;
    if words.next().is_some() { return Err(LexicalError::InvalidDate); }
    civil(year, u32::from(month), number(day.strip_suffix(',').unwrap_or(day), 2)?)
}
fn single_date(text: &str) -> Result<CivilDate, LexicalError> {
    if text.len() == 10 && text.as_bytes().get(4) == Some(&b'-') {
        return text.parse().map_err(|_| LexicalError::InvalidDate);
    }
    if text.contains('/') {
        let mut parts = text.split('/');
        let month = number(parts.next().ok_or(LexicalError::InvalidDate)?, 2)?;
        let day = number(parts.next().ok_or(LexicalError::InvalidDate)?, 2)?;
        let year = four_digit_year(parts.next().ok_or(LexicalError::InvalidDate)?)?;
        if parts.next().is_some() { return Err(LexicalError::InvalidDate); }
        return civil(year, month, day);
    }
    let mut words = text.split_ascii_whitespace();
    let month = month(words.next().ok_or(LexicalError::InvalidDate)?)?;
    let day = words.next().ok_or(LexicalError::InvalidDate)?;
    let year = four_digit_year(words.next().ok_or(LexicalError::InvalidDate)?)?;
    if words.next().is_some() { return Err(LexicalError::InvalidDate); }
    civil(year, u32::from(month), number(day.strip_suffix(',').unwrap_or(day), 2)?)
}
