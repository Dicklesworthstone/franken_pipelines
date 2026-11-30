//! Source-bound business days, filing dates and liquids nomination months.
//!
//! Calendars are supplied data, never jurisdiction defaults. Every date examined
//! must have an applicable edition, and receipts retain all editions used.
use crate::{CivilDate, Instant, Month, TimeError, TzSnapshot, ZoneDatabase};
use fpline_core::{CalendarId, Digest, hash};
use std::{collections::BTreeSet, fmt};

const MAX_CALENDARS: usize = 1024;
const MAX_HOLIDAYS: usize = 200_000;
const MAX_SEARCH_DAYS: u32 = 366_000;

#[derive(Clone, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub struct CalendarSource {
    reference: String,
    digest: Digest,
}
impl CalendarSource {
    pub fn new(reference: impl Into<String>, digest: Digest) -> Result<Self, CalendarError> {
        let reference = reference.into();
        validate_text(&reference, "source.reference")?;
        Ok(Self { reference, digest })
    }
    pub fn reference(&self) -> &str {
        &self.reference
    }
    pub const fn digest(&self) -> Digest {
        self.digest
    }
}

#[derive(Clone, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub struct CalendarScope {
    jurisdiction: String,
    authority: String,
    rule: String,
}
impl CalendarScope {
    pub fn new(
        jurisdiction: impl Into<String>,
        authority: impl Into<String>,
        rule: impl Into<String>,
    ) -> Result<Self, CalendarError> {
        let value = Self {
            jurisdiction: jurisdiction.into(),
            authority: authority.into(),
            rule: rule.into(),
        };
        validate_text(&value.jurisdiction, "scope.jurisdiction")?;
        validate_text(&value.authority, "scope.authority")?;
        validate_text(&value.rule, "scope.rule")?;
        Ok(value)
    }
    pub fn jurisdiction(&self) -> &str {
        &self.jurisdiction
    }
    pub fn authority(&self) -> &str {
        &self.authority
    }
    pub fn rule(&self) -> &str {
        &self.rule
    }
}

/// A half-open civil-date validity interval.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct DateRange {
    from: CivilDate,
    to: CivilDate,
}
impl DateRange {
    pub fn new(from: CivilDate, to: CivilDate) -> Result<Self, CalendarError> {
        if from >= to {
            return Err(CalendarError::Invalid("effective interval"));
        }
        Ok(Self { from, to })
    }
    pub const fn from(&self) -> CivilDate {
        self.from
    }
    pub const fn to(&self) -> CivilDate {
        self.to
    }
    pub fn contains(&self, date: CivilDate) -> bool {
        self.from <= date && date < self.to
    }
    fn overlaps(self, other: Self) -> bool {
        self.from < other.to && other.from < self.to
    }
}

/// Callers must name the exact jurisdiction, authority, rule and zone.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CalendarRequest {
    id: CalendarId,
    scope: CalendarScope,
    zone: String,
}
impl CalendarRequest {
    pub fn new(
        id: CalendarId,
        scope: CalendarScope,
        zone: impl Into<String>,
    ) -> Result<Self, CalendarError> {
        let zone = zone.into();
        validate_text(&zone, "zone")?;
        Ok(Self { id, scope, zone })
    }
    pub fn id(&self) -> &CalendarId {
        &self.id
    }
    pub fn scope(&self) -> &CalendarScope {
        &self.scope
    }
    pub fn zone(&self) -> &str {
        &self.zone
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum HolidayObservance {
    /// Every observed closure is explicitly present in the supplied list.
    ListedDates,
    /// Saturday holidays are observed Friday, Sunday holidays Monday.
    NearestWeekday,
    /// Saturday and Sunday holidays are observed on the following Monday.
    FollowingMonday,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum RollConvention {
    Following,
    Preceding,
    Unadjusted,
}

#[derive(Clone, Debug)]
pub struct BusinessCalendarSpec {
    pub request: CalendarRequest,
    pub epoch: u64,
    pub effective: DateRange,
    /// ISO weekday numbers, Monday=1 through Sunday=7.
    pub weekend: Vec<u8>,
    pub holidays: Vec<CivilDate>,
    pub observance: HolidayObservance,
    pub roll: RollConvention,
    pub sources: Vec<CalendarSource>,
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct BusinessDayCalendar {
    request: CalendarRequest,
    epoch: u64,
    effective: DateRange,
    weekend_mask: u8,
    holidays: BTreeSet<CivilDate>,
    closures: BTreeSet<CivilDate>,
    observance: HolidayObservance,
    roll: RollConvention,
    sources: Vec<CalendarSource>,
    digest: Digest,
}
impl BusinessDayCalendar {
    pub fn new(mut spec: BusinessCalendarSpec) -> Result<Self, CalendarError> {
        if spec.holidays.len() > MAX_HOLIDAYS {
            return Err(CalendarError::Invalid("holiday count"));
        }
        let mut weekend_mask = 0u8;
        for day in spec.weekend {
            if !(1..=7).contains(&day) || weekend_mask & (1 << (day - 1)) != 0 {
                return Err(CalendarError::Invalid("weekend"));
            }
            weekend_mask |= 1 << (day - 1);
        }
        if weekend_mask == 0x7f {
            return Err(CalendarError::Invalid("calendar has no working weekdays"));
        }
        normalize_sources(&mut spec.sources)?;
        let mut holidays = BTreeSet::new();
        let mut closures = BTreeSet::new();
        for date in spec.holidays {
            if !holidays.insert(date) {
                return Err(CalendarError::Invalid("duplicate holiday"));
            }
            closures.insert(date);
            let shift = match (spec.observance, date.weekday().iso_number()) {
                (HolidayObservance::NearestWeekday, 6) => -1,
                (HolidayObservance::NearestWeekday, 7)
                | (HolidayObservance::FollowingMonday, 7) => 1,
                (HolidayObservance::FollowingMonday, 6) => 2,
                _ => 0,
            };
            closures.insert(date.checked_add_days(shift)?);
        }
        let mut bytes = b"fpline.business-calendar/1\0".to_vec();
        encode_request(&mut bytes, &spec.request);
        bytes.extend_from_slice(&spec.epoch.to_le_bytes());
        encode_range(&mut bytes, spec.effective);
        bytes.extend_from_slice(&[weekend_mask, spec.observance as u8, spec.roll as u8]);
        bytes.extend_from_slice(&(holidays.len() as u64).to_le_bytes());
        for date in &holidays {
            bytes.extend_from_slice(&date.unix_days().to_le_bytes());
        }
        encode_sources(&mut bytes, &spec.sources);
        Ok(Self {
            request: spec.request,
            epoch: spec.epoch,
            effective: spec.effective,
            weekend_mask,
            holidays,
            closures,
            observance: spec.observance,
            roll: spec.roll,
            sources: spec.sources,
            digest: hash::hash(&bytes),
        })
    }
    pub fn request(&self) -> &CalendarRequest {
        &self.request
    }
    pub const fn epoch(&self) -> u64 {
        self.epoch
    }
    pub const fn effective(&self) -> DateRange {
        self.effective
    }
    pub const fn digest(&self) -> Digest {
        self.digest
    }
    pub const fn roll_convention(&self) -> RollConvention {
        self.roll
    }
    pub fn sources(&self) -> &[CalendarSource] {
        &self.sources
    }
    pub fn holidays(&self) -> &BTreeSet<CivilDate> {
        &self.holidays
    }
    pub const fn observance(&self) -> HolidayObservance {
        self.observance
    }
    fn open(&self, date: CivilDate) -> bool {
        self.weekend_mask & (1 << (date.weekday().iso_number() - 1)) == 0
            && !self.closures.contains(&date)
    }
    fn receipt(&self) -> CalendarReceipt {
        CalendarReceipt {
            request: self.request.clone(),
            epoch: self.epoch,
            effective: self.effective,
            digest: self.digest,
            sources: self.sources.clone(),
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CalendarReceipt {
    request: CalendarRequest,
    epoch: u64,
    effective: DateRange,
    digest: Digest,
    sources: Vec<CalendarSource>,
}
impl CalendarReceipt {
    pub fn request(&self) -> &CalendarRequest {
        &self.request
    }
    pub const fn epoch(&self) -> u64 {
        self.epoch
    }
    pub const fn effective(&self) -> DateRange {
        self.effective
    }
    pub const fn digest(&self) -> Digest {
        self.digest
    }
    pub fn sources(&self) -> &[CalendarSource] {
        &self.sources
    }
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct BusinessDate {
    nominal: CivilDate,
    date: CivilDate,
    calendars: Vec<CalendarReceipt>,
}
impl BusinessDate {
    pub const fn nominal(&self) -> CivilDate {
        self.nominal
    }
    pub const fn date(&self) -> CivilDate {
        self.date
    }
    pub fn calendars(&self) -> &[CalendarReceipt] {
        &self.calendars
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum CalendarUnavailableCause {
    Missing,
    WrongScope,
    WrongZone,
    OutsideEffectiveInterval,
    ChangedRollConvention,
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CalendarUnavailable {
    request: CalendarRequest,
    at: CivilDate,
    cause: CalendarUnavailableCause,
    sources: Vec<CalendarSource>,
}
impl CalendarUnavailable {
    pub const fn reason(&self) -> &'static str {
        "missing_business_day_calendar"
    }
    pub fn request(&self) -> &CalendarRequest {
        &self.request
    }
    pub const fn at(&self) -> CivilDate {
        self.at
    }
    pub const fn cause(&self) -> CalendarUnavailableCause {
        self.cause
    }
    pub fn sources(&self) -> &[CalendarSource] {
        &self.sources
    }
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum CalendarError {
    Invalid(&'static str),
    Unavailable(Box<CalendarUnavailable>),
    SearchLimitExceeded,
    Time(TimeError),
}
impl fmt::Display for CalendarError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Invalid(field) => write!(f, "invalid calendar field: {field}"),
            Self::Unavailable(value) => write!(
                f,
                "unavailable{{{}}}: {} at {} ({:?})",
                value.reason(),
                value.request.id.as_str(),
                value.at,
                value.cause
            ),
            Self::SearchLimitExceeded => {
                f.write_str("business-day search exceeds its explicit day budget")
            }
            Self::Time(error) => error.fmt(f),
        }
    }
}
impl std::error::Error for CalendarError {}
impl From<TimeError> for CalendarError {
    fn from(value: TimeError) -> Self {
        Self::Time(value)
    }
}

/// Version-aware selection with no extrapolation across a missing edition.
#[derive(Clone, Debug)]
pub struct BusinessCalendarRegistry {
    rows: Vec<BusinessDayCalendar>,
}
impl BusinessCalendarRegistry {
    pub fn new(rows: Vec<BusinessDayCalendar>) -> Result<Self, CalendarError> {
        if rows.len() > MAX_CALENDARS {
            return Err(CalendarError::Invalid("calendar count"));
        }
        for (index, row) in rows.iter().enumerate() {
            for other in &rows[..index] {
                if row.request.id == other.request.id && row.epoch == other.epoch {
                    return Err(CalendarError::Invalid("duplicate calendar epoch"));
                }
                if row.request == other.request && row.effective.overlaps(other.effective) {
                    return Err(CalendarError::Invalid("overlapping calendar editions"));
                }
            }
        }
        Ok(Self { rows })
    }
    pub fn select(
        &self,
        request: &CalendarRequest,
        at: CivilDate,
    ) -> Result<&BusinessDayCalendar, CalendarError> {
        let mut cause = CalendarUnavailableCause::Missing;
        let mut sources = Vec::new();
        for row in &self.rows {
            if row.request.id != request.id {
                continue;
            }
            if cause == CalendarUnavailableCause::Missing {
                cause = CalendarUnavailableCause::WrongScope;
            }
            if row.request.scope != request.scope {
                continue;
            }
            if cause == CalendarUnavailableCause::WrongScope {
                cause = CalendarUnavailableCause::WrongZone;
            }
            if row.request.zone != request.zone {
                continue;
            }
            cause = CalendarUnavailableCause::OutsideEffectiveInterval;
            sources.extend(row.sources.iter().cloned());
            if row.effective.contains(at) {
                return Ok(row);
            }
        }
        sources.sort();
        sources.dedup();
        Err(CalendarError::Unavailable(Box::new(CalendarUnavailable {
            request: request.clone(),
            at,
            cause,
            sources,
        })))
    }
    pub fn is_business_day(
        &self,
        request: &CalendarRequest,
        at: CivilDate,
    ) -> Result<bool, CalendarError> {
        Ok(self.select(request, at)?.open(at))
    }
    /// Apply the governing row's stored convention, inclusively.
    pub fn roll(
        &self,
        request: &CalendarRequest,
        nominal: CivilDate,
    ) -> Result<BusinessDate, CalendarError> {
        self.search(request, nominal, self.select(request, nominal)?.roll, true)
    }
    /// First open date on or after `date`.
    pub fn next_business_day(
        &self,
        request: &CalendarRequest,
        date: CivilDate,
    ) -> Result<BusinessDate, CalendarError> {
        self.search(request, date, RollConvention::Following, false)
    }
    /// First open date on or before `date`.
    pub fn preceding_business_day(
        &self,
        request: &CalendarRequest,
        date: CivilDate,
    ) -> Result<BusinessDate, CalendarError> {
        self.search(request, date, RollConvention::Preceding, false)
    }
    fn search(
        &self,
        request: &CalendarRequest,
        nominal: CivilDate,
        convention: RollConvention,
        enforce_stored: bool,
    ) -> Result<BusinessDate, CalendarError> {
        let mut at = nominal;
        let mut calendars = Vec::new();
        for _ in 0..MAX_SEARCH_DAYS {
            let row = self.select(request, at)?;
            if enforce_stored && row.roll != convention {
                return Err(CalendarError::Unavailable(Box::new(CalendarUnavailable {
                    request: request.clone(),
                    at,
                    cause: CalendarUnavailableCause::ChangedRollConvention,
                    sources: row.sources.clone(),
                })));
            }
            push_receipt(&mut calendars, row);
            if convention == RollConvention::Unadjusted || row.open(at) {
                return Ok(BusinessDate {
                    nominal,
                    date: at,
                    calendars,
                });
            }
            at = at.checked_add_days(if convention == RollConvention::Preceding {
                -1
            } else {
                1
            })?;
        }
        Err(CalendarError::SearchLimitExceeded)
    }
    /// Count open days strictly after/before the start. Zero preserves the start
    /// after checking coverage, even if that date is not a business day.
    pub fn add_business_days(
        &self,
        request: &CalendarRequest,
        start: CivilDate,
        count: i32,
    ) -> Result<BusinessDate, CalendarError> {
        if count.unsigned_abs() > MAX_SEARCH_DAYS {
            return Err(CalendarError::SearchLimitExceeded);
        }
        let mut at = start;
        let mut calendars = Vec::new();
        push_receipt(&mut calendars, self.select(request, start)?);
        let mut remaining = count.unsigned_abs();
        for _ in 0..MAX_SEARCH_DAYS {
            if remaining == 0 {
                return Ok(BusinessDate {
                    nominal: start,
                    date: at,
                    calendars,
                });
            }
            at = at.checked_add_days(if count < 0 { -1 } else { 1 })?;
            let row = self.select(request, at)?;
            push_receipt(&mut calendars, row);
            if row.open(at) {
                remaining -= 1;
            }
        }
        if remaining == 0 {
            return Ok(BusinessDate {
                nominal: start,
                date: at,
                calendars,
            });
        }
        Err(CalendarError::SearchLimitExceeded)
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum FilingForm {
    Form2,
    Form6,
    Form3QMajor,
    Form3QNonmajor,
    Form6Q,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Quarter {
    year: i32,
    number: u8,
}
impl Quarter {
    pub fn new(year: i32, number: u8) -> Result<Self, CalendarError> {
        if !(1..=4).contains(&number) {
            return Err(CalendarError::Invalid("quarter"));
        }
        Month::new(year, number * 3)?;
        Ok(Self { year, number })
    }
    pub const fn year(&self) -> i32 {
        self.year
    }
    pub const fn number(&self) -> u8 {
        self.number
    }
    pub fn end(&self) -> Result<CivilDate, CalendarError> {
        Ok(Month::new(self.year, self.number * 3)?.end_inclusive())
    }
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum FilingPeriod {
    Year(i32),
    Quarter(Quarter),
}

/// Stipulated BD-016 arithmetic, with a supplied legal edition and sources.
/// Constructing this value is not BD-066 admission of the legal evidence.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct FilingCalendar {
    form: FilingForm,
    edition: String,
    effective: DateRange,
    calendar: CalendarRequest,
    sources: Vec<CalendarSource>,
    digest: Digest,
}
impl FilingCalendar {
    pub fn new(
        form: FilingForm,
        edition: impl Into<String>,
        effective: DateRange,
        calendar: CalendarRequest,
        mut sources: Vec<CalendarSource>,
    ) -> Result<Self, CalendarError> {
        let edition = edition.into();
        validate_text(&edition, "filing.edition")?;
        normalize_sources(&mut sources)?;
        let mut bytes = b"fpline.filing-calendar/1\0".to_vec();
        bytes.push(form as u8);
        encode_text(&mut bytes, &edition);
        encode_range(&mut bytes, effective);
        encode_request(&mut bytes, &calendar);
        encode_sources(&mut bytes, &sources);
        Ok(Self {
            form,
            edition,
            effective,
            calendar,
            sources,
            digest: hash::hash(&bytes),
        })
    }
    pub fn deadline(
        &self,
        period: FilingPeriod,
        calendars: &BusinessCalendarRegistry,
    ) -> Result<FilingDeadline, CalendarError> {
        let nominal = match (self.form, period) {
            (FilingForm::Form2 | FilingForm::Form6, FilingPeriod::Year(year)) => {
                CivilDate::new(year, 12, 31)?;
                CivilDate::new(year.checked_add(1).ok_or(TimeError::Overflow)?, 4, 18)?
            }
            (FilingForm::Form3QMajor, FilingPeriod::Quarter(quarter)) => {
                quarter.end()?.checked_add_days(60)?
            }
            (FilingForm::Form3QNonmajor | FilingForm::Form6Q, FilingPeriod::Quarter(quarter)) => {
                quarter.end()?.checked_add_days(70)?
            }
            _ => return Err(CalendarError::Invalid("filing period does not match form")),
        };
        if !self.effective.contains(nominal) {
            return Err(rule_unavailable(&self.calendar, nominal, &self.sources));
        }
        if calendars.select(&self.calendar, nominal)?.roll != RollConvention::Following {
            return Err(CalendarError::Invalid("filing requires following roll"));
        }
        let adjusted = calendars.roll(&self.calendar, nominal)?;
        if !self.effective.contains(adjusted.date) {
            return Err(rule_unavailable(
                &self.calendar,
                adjusted.date,
                &self.sources,
            ));
        }
        Ok(FilingDeadline {
            period,
            adjusted,
            rule: self.clone(),
        })
    }
    pub const fn form(&self) -> FilingForm {
        self.form
    }
    pub fn edition(&self) -> &str {
        &self.edition
    }
    pub const fn effective(&self) -> DateRange {
        self.effective
    }
    pub fn calendar(&self) -> &CalendarRequest {
        &self.calendar
    }
    pub fn sources(&self) -> &[CalendarSource] {
        &self.sources
    }
    pub const fn digest(&self) -> Digest {
        self.digest
    }
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct FilingDeadline {
    period: FilingPeriod,
    adjusted: BusinessDate,
    rule: FilingCalendar,
}
impl FilingDeadline {
    pub const fn period(&self) -> FilingPeriod {
        self.period
    }
    pub fn adjusted(&self) -> &BusinessDate {
        &self.adjusted
    }
    pub fn rule(&self) -> &FilingCalendar {
        &self.rule
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct LocalDeadline {
    hour: u8,
    minute: u8,
    second: u8,
}
impl LocalDeadline {
    pub fn new(hour: u8, minute: u8, second: u8) -> Result<Self, CalendarError> {
        if hour > 23 || minute > 59 || second > 59 {
            return Err(CalendarError::Invalid("local deadline"));
        }
        Ok(Self {
            hour,
            minute,
            second,
        })
    }
    pub const fn hour(&self) -> u8 {
        self.hour
    }
    pub const fn minute(&self) -> u8 {
        self.minute
    }
    pub const fn second(&self) -> u8 {
        self.second
    }
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct NominationRule {
    id: String,
    effective: DateRange,
    months_before: u8,
    day: u8,
    local_time: LocalDeadline,
    calendar: CalendarRequest,
    sources: Vec<CalendarSource>,
    digest: Digest,
}
impl NominationRule {
    pub fn new(
        id: impl Into<String>,
        effective: DateRange,
        months_before: u8,
        day: u8,
        local_time: LocalDeadline,
        calendar: CalendarRequest,
        mut sources: Vec<CalendarSource>,
    ) -> Result<Self, CalendarError> {
        let id = id.into();
        validate_text(&id, "nomination rule")?;
        if months_before == 0 || !(1..=31).contains(&day) {
            return Err(CalendarError::Invalid("nomination month/day"));
        }
        normalize_sources(&mut sources)?;
        let mut bytes = b"fpline.nomination-rule/1\0".to_vec();
        encode_text(&mut bytes, &id);
        encode_range(&mut bytes, effective);
        bytes.extend_from_slice(&[
            months_before,
            day,
            local_time.hour,
            local_time.minute,
            local_time.second,
        ]);
        encode_request(&mut bytes, &calendar);
        encode_sources(&mut bytes, &sources);
        Ok(Self {
            id,
            effective,
            months_before,
            day,
            local_time,
            calendar,
            sources,
            digest: hash::hash(&bytes),
        })
    }
    pub fn id(&self) -> &str {
        &self.id
    }
    pub const fn effective(&self) -> DateRange {
        self.effective
    }
    pub fn calendar(&self) -> &CalendarRequest {
        &self.calendar
    }
    pub fn sources(&self) -> &[CalendarSource] {
        &self.sources
    }
    pub const fn digest(&self) -> Digest {
        self.digest
    }
    pub fn for_month(
        &self,
        month: Month,
        calendars: &BusinessCalendarRegistry,
        zones: &ZoneDatabase,
    ) -> Result<NominationMonth, CalendarError> {
        let prior = month.checked_add_months(-i64::from(self.months_before))?;
        let nominal = CivilDate::new(prior.year(), prior.month(), self.day)?;
        if !self.effective.contains(nominal) {
            return Err(rule_unavailable(&self.calendar, nominal, &self.sources));
        }
        let adjusted = calendars.roll(&self.calendar, nominal)?;
        if !self.effective.contains(adjusted.date) {
            return Err(rule_unavailable(
                &self.calendar,
                adjusted.date,
                &self.sources,
            ));
        }
        let due = zones.resolve_local(
            self.calendar.zone(),
            adjusted.date,
            self.local_time.hour,
            self.local_time.minute,
            self.local_time.second,
        )?;
        Ok(NominationMonth {
            month,
            due,
            local_tz: self.calendar.zone.clone(),
            adjusted,
            rule: self.clone(),
            snapshot: zones.snapshot().clone(),
        })
    }
}
/// A liquids coordinate has no gas-cycle field or conversion.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct NominationMonth {
    month: Month,
    due: Instant,
    local_tz: String,
    adjusted: BusinessDate,
    rule: NominationRule,
    snapshot: TzSnapshot,
}
impl NominationMonth {
    pub const fn month(&self) -> Month {
        self.month
    }
    pub const fn due(&self) -> Instant {
        self.due
    }
    pub fn local_tz(&self) -> &str {
        &self.local_tz
    }
    pub fn adjusted(&self) -> &BusinessDate {
        &self.adjusted
    }
    pub fn rule(&self) -> &NominationRule {
        &self.rule
    }
    pub fn snapshot(&self) -> &TzSnapshot {
        &self.snapshot
    }
}

fn validate_text(value: &str, field: &'static str) -> Result<(), CalendarError> {
    if value.is_empty()
        || value.len() > 4096
        || value.trim() != value
        || value.chars().any(char::is_control)
    {
        return Err(CalendarError::Invalid(field));
    }
    Ok(())
}
fn normalize_sources(sources: &mut [CalendarSource]) -> Result<(), CalendarError> {
    if sources.is_empty() || sources.len() > 1024 {
        return Err(CalendarError::Invalid("sources"));
    }
    sources.sort();
    if sources.windows(2).any(|pair| pair[0] == pair[1]) {
        return Err(CalendarError::Invalid("duplicate source"));
    }
    Ok(())
}
fn push_receipt(receipts: &mut Vec<CalendarReceipt>, calendar: &BusinessDayCalendar) {
    if !receipts.iter().any(|row| row.digest == calendar.digest) {
        receipts.push(calendar.receipt());
    }
}
fn encode_text(bytes: &mut Vec<u8>, value: &str) {
    bytes.extend_from_slice(&(value.len() as u64).to_le_bytes());
    bytes.extend_from_slice(value.as_bytes());
}
fn encode_request(bytes: &mut Vec<u8>, request: &CalendarRequest) {
    for value in [
        request.id.as_str(),
        &request.scope.jurisdiction,
        &request.scope.authority,
        &request.scope.rule,
        &request.zone,
    ] {
        encode_text(bytes, value);
    }
}
fn encode_range(bytes: &mut Vec<u8>, range: DateRange) {
    bytes.extend_from_slice(&range.from.unix_days().to_le_bytes());
    bytes.extend_from_slice(&range.to.unix_days().to_le_bytes());
}
fn encode_sources(bytes: &mut Vec<u8>, sources: &[CalendarSource]) {
    bytes.extend_from_slice(&(sources.len() as u64).to_le_bytes());
    for source in sources {
        encode_text(bytes, &source.reference);
        bytes.extend_from_slice(source.digest.as_bytes());
    }
}

/// A decoded quantity can carry exactly one commercial support. Importers must
/// reject missing gas cycles and conflicting gas/liquids fields.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum CommercialCoordinate {
    Gas {
        day: crate::GasDay,
        cycle: crate::Cycle,
    },
    Liquids(NominationMonth),
}
impl CommercialCoordinate {
    pub fn from_parts(
        day: Option<crate::GasDay>,
        cycle: Option<crate::Cycle>,
        month: Option<NominationMonth>,
    ) -> Result<Self, TimeError> {
        match (day, cycle, month) {
            (Some(day), Some(cycle), None) => Ok(Self::Gas { day, cycle }),
            (None, None, Some(month)) => Ok(Self::Liquids(month)),
            _ => Err(TimeError::SupportMismatch),
        }
    }
}
fn rule_unavailable(
    request: &CalendarRequest,
    at: CivilDate,
    sources: &[CalendarSource],
) -> CalendarError {
    CalendarError::Unavailable(Box::new(CalendarUnavailable {
        request: request.clone(),
        at,
        cause: CalendarUnavailableCause::OutsideEffectiveInterval,
        sources: sources.to_vec(),
    }))
}
