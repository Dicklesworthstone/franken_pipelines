use fpline_units::Rational;
use crate::StampError;
use super::model::bad;

/// Parse nonnegative ISO-8601 day/time operating durations exactly as hours.
/// Calendar months/years and weeks are refused: none has a fixed hour length.
/// A fractional component is accepted only in the final position.
pub fn parse_operating_duration(raw: &str) -> Result<Rational, StampError> {
    if raw.len() > 256 || !raw.is_ascii() { return Err(bad("invalid or oversized operating duration")); }
    let text = raw.trim_matches([' ', '\t', '\r', '\n']);
    let bytes = text.as_bytes();
    if bytes.first() != Some(&b'P') { return Err(bad("operating duration must begin with P")); }
    let mut at = 1;
    let mut in_time = false;
    let mut rank = 0;
    let mut fractional = false;
    let mut hours = Rational::ZERO;
    while at < bytes.len() {
        if bytes[at] == b'T' {
            if in_time || at + 1 == bytes.len() || fractional { return Err(bad("invalid duration time separator")); }
            in_time = true; at += 1; continue;
        }
        if fractional { return Err(bad("only the final duration component may be fractional")); }
        let start = at;
        while bytes.get(at).is_some_and(|byte| byte.is_ascii_digit() || *byte == b'.') { at += 1; }
        let number = decimal(&text[start..at])?;
        let (next_rank, factor) = match bytes.get(at) {
            Some(b'D') if !in_time => (1, Rational::from_integer(24)),
            Some(b'H') if in_time => (2, Rational::ONE),
            Some(b'M') if in_time => (3, Rational::new(1, 60).map_err(arithmetic)?),
            Some(b'S') if in_time => (4, Rational::new(1, 3600).map_err(arithmetic)?),
            _ => return Err(bad("duration requires ordered day, hour, minute or second components")),
        };
        if next_rank <= rank { return Err(bad("repeated or unordered duration component")); }
        hours = hours.checked_add(number.checked_mul(factor).map_err(arithmetic)?).map_err(arithmetic)?;
        fractional = text[start..at].contains('.'); rank = next_rank; at += 1;
    }
    if rank == 0 { return Err(bad("empty operating duration")); }
    Ok(hours)
}

/// Canonical exact ISO-8601 duration. Integral hours use `PT<n>H`; otherwise
/// exact finite seconds use `PT<n>S`, avoiding any conversion through floating point.
pub fn format_operating_duration(hours: Rational) -> Result<String, StampError> {
    if hours.numerator() < 0 { return Err(bad("negative operating duration")); }
    if hours.denominator() == 1 { return Ok(format!("PT{}H", hours.numerator())); }
    let seconds = hours.checked_mul(Rational::from_integer(3600)).map_err(arithmetic)?;
    let mut denominator = seconds.denominator();
    let (mut twos, mut fives) = (0u8, 0u8);
    while denominator.is_multiple_of(2) { denominator /= 2; twos += 1; }
    while denominator.is_multiple_of(5) { denominator /= 5; fives += 1; }
    let scale = twos.max(fives);
    if denominator != 1 || scale > 38 { return Err(bad("duration seconds have no bounded exact decimal")); }
    let integer = seconds.round_scaled(scale, fpline_units::RoundingMode::Exact).map_err(arithmetic)?.value;
    Ok(format!("PT{}S", display_decimal(integer, scale)))
}

fn decimal(text: &str) -> Result<Rational, StampError> {
    if text.is_empty() || !text.as_bytes()[0].is_ascii_digit() || !text.as_bytes()[text.len() - 1].is_ascii_digit() {
        return Err(bad("invalid decimal duration component"));
    }
    let mut magnitude = 0i128;
    let mut scale = 0u8;
    let mut fractional = false;
    for byte in text.bytes() {
        if byte == b'.' && !fractional { fractional = true; continue; }
        if !byte.is_ascii_digit() { return Err(bad("invalid decimal duration component")); }
        magnitude = magnitude.checked_mul(10).and_then(|v| v.checked_add(i128::from(byte - b'0')))
            .ok_or_else(|| bad("duration arithmetic overflow"))?;
        if fractional { scale = scale.checked_add(1).filter(|v| *v <= 38).ok_or_else(|| bad("duration precision exceeds 38 places"))?; }
    }
    Rational::from_decimal(magnitude, scale).map_err(arithmetic)
}

pub(super) fn display_decimal(value: i128, scale: u8) -> String {
    let digits = value.unsigned_abs().to_string();
    let sign = if value < 0 { "-" } else { "" };
    let width = usize::from(scale);
    if width == 0 { return format!("{sign}{digits}"); }
    if digits.len() > width {
        let split = digits.len() - width;
        format!("{sign}{}.{}", &digits[..split], &digits[split..])
    } else {
        format!("{sign}0.{}{digits}", "0".repeat(width - digits.len()))
    }
}
pub(super) fn arithmetic(_: fpline_units::UnitError) -> StampError {
    bad("Form 2 exact arithmetic overflow, unsupported precision or rounding loss")
}
