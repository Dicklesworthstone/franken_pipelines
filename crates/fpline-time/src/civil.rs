//! Checked proleptic Gregorian civil dates and integer Unix-second instants.
//! No timezone or wall-clock default is consulted. Leap seconds are not Unix
//! seconds; leap-bearing TZif data is refused by the zone parser.
use crate::TimeError;
use fpline_core::{ClassifiedOutput, OutputClass};
use std::{fmt, str::FromStr};

const SECONDS_PER_DAY: i64 = 86_400;

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub struct CivilDate {
    year: i32,
    month: u8,
    day: u8,
}

impl CivilDate {
    pub fn new(year: i32, month: u8, day: u8) -> Result<Self, TimeError> {
        if !(1..=9999).contains(&year) || !(1..=12).contains(&month) {
            return Err(TimeError::Invalid("civil date year/month"));
        }
        if day == 0 || day > days_in_month(year, month) {
            return Err(TimeError::Invalid("civil date day"));
        }
        Ok(Self { year, month, day })
    }

    pub const fn year(self) -> i32 {
        self.year
    }
    pub const fn month(self) -> u8 {
        self.month
    }
    pub const fn day(self) -> u8 {
        self.day
    }

    pub fn unix_days(self) -> i64 {
        days_from_civil(self.year, self.month, self.day)
    }

    pub fn from_unix_days(days: i64) -> Result<Self, TimeError> {
        if days < days_from_civil(1, 1, 1) || days > days_from_civil(9999, 12, 31) {
            return Err(TimeError::Overflow);
        }
        let z = days + 719_468;
        let era = z.div_euclid(146_097);
        let doe = z - era * 146_097;
        let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
        let mut year = yoe + era * 400;
        let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
        let mp = (5 * doy + 2) / 153;
        let day = doy - (153 * mp + 2) / 5 + 1;
        let month = mp + if mp < 10 { 3 } else { -9 };
        year += i64::from(month <= 2);
        Self::new(year as i32, month as u8, day as u8)
    }

    pub fn checked_add_days(self, days: i64) -> Result<Self, TimeError> {
        Self::from_unix_days(
            self.unix_days()
                .checked_add(days)
                .ok_or(TimeError::Overflow)?,
        )
    }

    pub fn weekday(self) -> Weekday {
        Weekday(((self.unix_days() + 3).rem_euclid(7) + 1) as u8)
    }

    pub fn ordinal(self) -> u16 {
        (self.unix_days() - days_from_civil(self.year, 1, 1) + 1) as u16
    }

    pub fn iso_week(self) -> IsoWeek {
        let weekday = self.weekday();
        let week = (i32::from(self.ordinal()) - i32::from(weekday.iso_number()) + 10) / 7;
        let (year, week) = if week < 1 {
            (self.year - 1, iso_weeks_in_year(self.year - 1))
        } else if week > i32::from(iso_weeks_in_year(self.year)) {
            (self.year + 1, 1)
        } else {
            (self.year, week as u8)
        };
        IsoWeek {
            year,
            week,
            weekday,
        }
    }
}

impl fmt::Display for CivilDate {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:04}-{:02}-{:02}", self.year, self.month, self.day)
    }
}

impl FromStr for CivilDate {
    type Err = TimeError;
    fn from_str(text: &str) -> Result<Self, Self::Err> {
        let bytes = text.as_bytes();
        if bytes.len() != 10 || bytes[4] != b'-' || bytes[7] != b'-' {
            return Err(TimeError::Invalid("ISO civil date"));
        }
        fn decimal(bytes: &[u8]) -> Result<i32, TimeError> {
            bytes.iter().try_fold(0, |value, byte| {
                if !byte.is_ascii_digit() {
                    return Err(TimeError::Invalid("ISO civil date"));
                }
                Ok(value * 10 + i32::from(byte - b'0'))
            })
        }
        Self::new(
            decimal(&bytes[..4])?,
            decimal(&bytes[5..7])? as u8,
            decimal(&bytes[8..])? as u8,
        )
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub struct Weekday(u8);

impl Weekday {
    pub fn from_iso_number(number: u8) -> Result<Self, TimeError> {
        if (1..=7).contains(&number) {
            Ok(Self(number))
        } else {
            Err(TimeError::Invalid("ISO weekday"))
        }
    }
    pub const fn iso_number(self) -> u8 {
        self.0
    }
    pub const fn is_weekend(self) -> bool {
        self.0 >= 6
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct IsoWeek {
    year: i32,
    week: u8,
    weekday: Weekday,
}
impl IsoWeek {
    pub const fn year(self) -> i32 {
        self.year
    }
    pub const fn week(self) -> u8 {
        self.week
    }
    pub const fn weekday(self) -> Weekday {
        self.weekday
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub struct Month {
    year: i32,
    month: u8,
}
impl Month {
    pub fn new(year: i32, month: u8) -> Result<Self, TimeError> {
        CivilDate::new(year, month, 1)?;
        Ok(Self { year, month })
    }
    pub const fn year(self) -> i32 {
        self.year
    }
    pub const fn month(self) -> u8 {
        self.month
    }
    pub const fn start(self) -> CivilDate {
        CivilDate {
            year: self.year,
            month: self.month,
            day: 1,
        }
    }
    pub const fn end_inclusive(self) -> CivilDate {
        CivilDate {
            year: self.year,
            month: self.month,
            day: days_in_month(self.year, self.month),
        }
    }
    pub fn checked_add_months(self, months: i64) -> Result<Self, TimeError> {
        let index = (i64::from(self.year) - 1) * 12 + i64::from(self.month) - 1;
        let result = index.checked_add(months).ok_or(TimeError::Overflow)?;
        if !(0..9999 * 12).contains(&result) {
            return Err(TimeError::Overflow);
        }
        Self::new((result / 12 + 1) as i32, (result % 12 + 1) as u8)
    }
}
impl fmt::Display for Month {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:04}-{:02}", self.year, self.month)
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub struct LocalTime {
    hour: u8,
    minute: u8,
    second: u8,
}
impl LocalTime {
    pub fn new(hour: u8, minute: u8, second: u8) -> Result<Self, TimeError> {
        if hour >= 24 || minute >= 60 || second >= 60 {
            return Err(TimeError::Invalid("local time"));
        }
        Ok(Self {
            hour,
            minute,
            second,
        })
    }
    pub const fn hour(self) -> u8 {
        self.hour
    }
    pub const fn minute(self) -> u8 {
        self.minute
    }
    pub const fn second(self) -> u8 {
        self.second
    }
    pub const fn seconds_since_midnight(self) -> u32 {
        self.hour as u32 * 3600 + self.minute as u32 * 60 + self.second as u32
    }
}
impl fmt::Display for LocalTime {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:02}:{:02}:{:02}", self.hour, self.minute, self.second)
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub struct LocalDateTime {
    date: CivilDate,
    time: LocalTime,
}
impl LocalDateTime {
    pub const fn new(date: CivilDate, time: LocalTime) -> Self {
        Self { date, time }
    }
    pub const fn date(self) -> CivilDate {
        self.date
    }
    pub const fn time(self) -> LocalTime {
        self.time
    }
    pub(crate) fn naive_seconds(self) -> i64 {
        self.date.unix_days() * SECONDS_PER_DAY + i64::from(self.time.seconds_since_midnight())
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub struct Instant(i64);
impl Instant {
    pub const fn from_unix_seconds(value: i64) -> Self {
        Self(value)
    }
    pub const fn unix_seconds(self) -> i64 {
        self.0
    }
    pub fn from_utc(date: CivilDate, hour: u8, minute: u8, second: u8) -> Result<Self, TimeError> {
        let time = LocalTime::new(hour, minute, second)?;
        Ok(Self(LocalDateTime::new(date, time).naive_seconds()))
    }
    pub fn checked_add_seconds(self, seconds: i64) -> Result<Self, TimeError> {
        self.0
            .checked_add(seconds)
            .map(Self)
            .ok_or(TimeError::Overflow)
    }
    pub fn checked_seconds_since(self, earlier: Self) -> Result<i64, TimeError> {
        self.0.checked_sub(earlier.0).ok_or(TimeError::Overflow)
    }
    pub fn to_utc(self) -> Result<LocalDateTime, TimeError> {
        let date = CivilDate::from_unix_days(self.0.div_euclid(SECONDS_PER_DAY))?;
        let seconds = self.0.rem_euclid(SECONDS_PER_DAY);
        let time = LocalTime::new(
            (seconds / 3600) as u8,
            (seconds / 60 % 60) as u8,
            (seconds % 60) as u8,
        )?;
        Ok(LocalDateTime::new(date, time))
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub struct TimeInterval {
    start: Instant,
    end: Instant,
}
impl TimeInterval {
    pub fn new(start: Instant, end: Instant) -> Result<Self, TimeError> {
        if start >= end {
            return Err(TimeError::Invalid("empty or reversed half-open interval"));
        }
        // A valid interval also has a representable duration.
        end.checked_seconds_since(start)?;
        Ok(Self { start, end })
    }
    pub const fn start(self) -> Instant {
        self.start
    }
    pub const fn end(self) -> Instant {
        self.end
    }
    pub fn seconds(self) -> i64 {
        self.end.0 - self.start.0
    }
    pub fn contains(self, instant: Instant) -> bool {
        self.start <= instant && instant < self.end
    }
    pub fn contains_interval(self, other: Self) -> bool {
        self.start <= other.start && other.end <= self.end
    }
    pub fn intersection(self, other: Self) -> Option<Self> {
        let start = self.start.max(other.start);
        let end = self.end.min(other.end);
        (start < end).then_some(Self { start, end })
    }
}

pub const fn is_leap_year(year: i32) -> bool {
    year % 4 == 0 && (year % 100 != 0 || year % 400 == 0)
}

pub(crate) const fn days_in_month(year: i32, month: u8) -> u8 {
    match month {
        2 => {
            if is_leap_year(year) {
                29
            } else {
                28
            }
        }
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    }
}

pub(crate) fn days_from_civil(year: i32, month: u8, day: u8) -> i64 {
    let year = i64::from(year) - i64::from(month <= 2);
    let era = year.div_euclid(400);
    let yoe = year - era * 400;
    let month = i64::from(month) + if month > 2 { -3 } else { 9 };
    let doy = (153 * month + 2) / 5 + i64::from(day) - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

fn iso_weeks_in_year(year: i32) -> u8 {
    let jan1 = (days_from_civil(year, 1, 1) + 3).rem_euclid(7) + 1;
    if jan1 == 4 || (jan1 == 3 && is_leap_year(year)) {
        53
    } else {
        52
    }
}

macro_rules! exact {
    ($($ty:ty),+ $(,)?) => { $(
        impl ClassifiedOutput for $ty {
            const OUTPUT_CLASS: OutputClass = OutputClass::Exact;
        }
    )+ };
}
exact!(
    CivilDate,
    Month,
    Weekday,
    IsoWeek,
    LocalTime,
    LocalDateTime,
    Instant,
    TimeInterval
);
