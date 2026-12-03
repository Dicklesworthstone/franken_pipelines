//! Retry-After delta-seconds and HTTP dates without locale or ambient time.
//! HTTP-date accepts IMF-fixdate plus the two obsolete forms required of
//! recipients by RFC 9110 section 5.6.7. Invalid headers fail closed.
use super::{GovernorError, add};
use fpline_time::{CivilDate, Instant};

pub fn retry_after_deadline(value: &str, now: Instant) -> Result<Instant, GovernorError> {
    let value = field(value)?;
    if !value.is_empty() && value.bytes().all(|c| c.is_ascii_digit()) {
        let seconds = value
            .parse::<u64>()
            .map_err(|_| GovernorError::InvalidRetryAfter)?;
        return add(now, seconds);
    }
    http_date(value, now).map(|at| at.max(now))
}

fn field(value: &str) -> Result<&str, GovernorError> {
    if value.len() > 128
        || !value.is_ascii()
        || value.bytes().any(|c| c < b' ' && c != b'\t' || c == 127)
    {
        return Err(GovernorError::InvalidRetryAfter);
    }
    Ok(value.trim_matches([' ', '\t']))
}

/// The unclamped date is necessary when comparing modification validators.
/// `now` only resolves the century of the obsolete two-digit-year form.
pub(crate) fn http_date(value: &str, now: Instant) -> Result<Instant, GovernorError> {
    let value = field(value)?;
    let words: Vec<_> = value.split_ascii_whitespace().collect();
    let (weekday, day, month, year, clock) = match words.as_slice() {
        [weekday, day, month, year, clock, "GMT"] => {
            let weekday = weekday
                .strip_suffix(',')
                .ok_or(GovernorError::InvalidRetryAfter)?;
            (
                weekday,
                number(day)?,
                month_number(month)?,
                number(year)?,
                *clock,
            )
        }
        [weekday, date, clock, "GMT"] => {
            let weekday = weekday
                .strip_suffix(',')
                .ok_or(GovernorError::InvalidRetryAfter)?;
            let fields: Vec<_> = date.split('-').collect();
            let [day, month, year] = fields.as_slice() else {
                return Err(GovernorError::InvalidRetryAfter);
            };
            if year.len() != 2 {
                return Err(GovernorError::InvalidRetryAfter);
            }
            let current_year = now
                .to_utc()
                .map_err(|_| GovernorError::InvalidRetryAfter)?
                .date()
                .year();
            let mut year = current_year.div_euclid(100) * 100 + number(year)?;
            if year > current_year + 50 {
                year -= 100;
            }
            (weekday, number(day)?, month_number(month)?, year, *clock)
        }
        [weekday, month, day, clock, year] => (
            *weekday,
            number(day)?,
            month_number(month)?,
            number(year)?,
            *clock,
        ),
        _ => return Err(GovernorError::InvalidRetryAfter),
    };
    let day = u8::try_from(day).map_err(|_| GovernorError::InvalidRetryAfter)?;
    let date = CivilDate::new(year, month, day).map_err(|_| GovernorError::InvalidRetryAfter)?;
    if weekday_number(weekday)? != date.weekday().iso_number() {
        return Err(GovernorError::InvalidRetryAfter);
    }
    let clock_bytes = clock.as_bytes();
    if clock_bytes.len() != 8 || clock_bytes[2] != b':' || clock_bytes[5] != b':' {
        return Err(GovernorError::InvalidRetryAfter);
    }
    let hour = u8::try_from(number(&clock[..2])?).map_err(|_| GovernorError::InvalidRetryAfter)?;
    let minute =
        u8::try_from(number(&clock[3..5])?).map_err(|_| GovernorError::InvalidRetryAfter)?;
    let second =
        u8::try_from(number(&clock[6..])?).map_err(|_| GovernorError::InvalidRetryAfter)?;
    let at = Instant::from_utc(date, hour, minute, second)
        .map_err(|_| GovernorError::InvalidRetryAfter)?;
    Ok(at)
}
fn number(value: &str) -> Result<i32, GovernorError> {
    if value.is_empty() || !value.bytes().all(|c| c.is_ascii_digit()) {
        return Err(GovernorError::InvalidRetryAfter);
    }
    value.parse().map_err(|_| GovernorError::InvalidRetryAfter)
}
fn month_number(value: &str) -> Result<u8, GovernorError> {
    match value {
        "Jan" => Ok(1),
        "Feb" => Ok(2),
        "Mar" => Ok(3),
        "Apr" => Ok(4),
        "May" => Ok(5),
        "Jun" => Ok(6),
        "Jul" => Ok(7),
        "Aug" => Ok(8),
        "Sep" => Ok(9),
        "Oct" => Ok(10),
        "Nov" => Ok(11),
        "Dec" => Ok(12),
        _ => Err(GovernorError::InvalidRetryAfter),
    }
}
fn weekday_number(value: &str) -> Result<u8, GovernorError> {
    match value {
        "Mon" | "Monday" => Ok(1),
        "Tue" | "Tuesday" => Ok(2),
        "Wed" | "Wednesday" => Ok(3),
        "Thu" | "Thursday" => Ok(4),
        "Fri" | "Friday" => Ok(5),
        "Sat" | "Saturday" => Ok(6),
        "Sun" | "Sunday" => Ok(7),
        _ => Err(GovernorError::InvalidRetryAfter),
    }
}
