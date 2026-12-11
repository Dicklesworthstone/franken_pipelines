//! The published WNGSR report layout, not a synthetic week-by-region table.
use super::*;
use fpline_time::{CivilDate, LocalDateTime, LocalTime};
use fpline_units::Rational;
use std::collections::BTreeSet;

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub enum WngsrRegion {
    East, Midwest, Mountain, Pacific, SouthCentral,
    SouthCentralSalt, SouthCentralNonsalt, Lower48,
}
impl WngsrRegion {
    fn parse(raw: &str) -> Result<Self, EiaError> {
        match raw.trim_matches(' ') {
            "East" => Ok(Self::East), "Midwest" => Ok(Self::Midwest),
            "Mountain" => Ok(Self::Mountain), "Pacific" => Ok(Self::Pacific),
            "South Central" => Ok(Self::SouthCentral), "Salt" => Ok(Self::SouthCentralSalt),
            "Nonsalt" => Ok(Self::SouthCentralNonsalt), "Total" => Ok(Self::Lower48),
            _ => Err(EiaError::SchemaDrift),
        }
    }
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum WngsrUnit { BillionCubicFeet, Percent }
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum UnavailableNumber { Blank, NotAvailable, Dash }
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ReportNumber {
    Exact { value: Rational, decimal_places: u8 },
    Unavailable(UnavailableNumber),
}
impl ReportNumber {
    pub const fn exact(self) -> Option<Rational> {
        match self { Self::Exact { value, .. } => Some(value), Self::Unavailable(_) => None }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct WngsrMeasure {
    pub number: ReportNumber,
    pub unit: WngsrUnit,
    pub field: EiaField,
    /// Both companion cells are preserved. An unrecognized revision/footnote
    /// marker is never discarded or automatically treated as final data.
    pub annotations: [EiaField; 2],
    pub locator: String,
}
impl WngsrMeasure {
    pub fn unannotated_value(&self) -> Result<Option<Rational>, EiaError> {
        if self.annotations.iter().any(|field| !field.value.is_empty()) {
            return Err(EiaError::AnnotatedValue);
        }
        Ok(self.number.exact())
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct WngsrRow {
    pub region: WngsrRegion,
    pub current_stock: WngsrMeasure,
    pub previous_stock: WngsrMeasure,
    pub net_change: WngsrMeasure,
    pub implied_flow: WngsrMeasure,
    pub year_ago_stock: WngsrMeasure,
    pub year_ago_percent_change: WngsrMeasure,
    pub five_year_average_stock: WngsrMeasure,
    pub five_year_percent_change: WngsrMeasure,
    pub source_record: EiaCsvRecord,
}
impl WngsrRow {
    /// An exact diagnostic over the printed stocks; it does not replace the
    /// publisher's separately reported net change or implied flow. Rounding,
    /// reclassification and revision interpretation remain explicit upstream.
    pub fn printed_stock_change(&self) -> Result<Option<Rational>, EiaError> {
        match (self.current_stock.unannotated_value()?, self.previous_stock.unannotated_value()?) {
            (Some(current), Some(previous)) => current.checked_sub(previous)
                .map(Some).map_err(|_| EiaError::InvalidNumber),
            _ => Ok(None),
        }
    }
}

/// Source-declared local clock, not authenticated publication availability.
/// Resolve its civil time only with an explicitly admitted timezone snapshot;
/// there is deliberately no implicit EST/EDT or fixed Thursday conversion.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct WngsrRelease {
    pub reported_at: LocalDateTime,
    pub timezone_label: String,
    pub source_field: EiaField,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum WngsrRole { CurrentWeek, PreviousWeek }
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct WngsrObservation<'a> {
    pub region: WngsrRegion,
    pub week_ending: CivilDate,
    pub role: WngsrRole,
    pub working_gas: &'a WngsrMeasure,
    pub source_sha256: SourceSha256,
}

#[derive(Clone, Eq, PartialEq)]
pub struct WngsrReport {
    source: SourceSha256,
    raw: Vec<u8>,
    release: WngsrRelease,
    next_release: CivilDate,
    current_week: CivilDate,
    previous_week: CivilDate,
    year_ago: CivilDate,
    five_year_range: (i32, i32),
    rows: Vec<WngsrRow>,
    records: Vec<EiaCsvRecord>,
    digest: Digest,
}
impl fmt::Debug for WngsrReport {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("WngsrReport").finish_non_exhaustive()
    }
}
impl WngsrReport {
    /// Parse the published report profile atomically. Headers establish the
    /// column meanings; the exact eight-region roster prevents silent loss,
    /// duplicate aggregation, and interpreting historical comparisons as current
    /// working gas. Source order, every field and all byte spans are retained.
    pub fn parse(bytes: &[u8], expected_sha256: SourceSha256) -> Result<Self, EiaError> {
        check_bytes(bytes, expected_sha256)?;
        let records = csv::parse(bytes)?;
        if records.len() < 7 { return Err(EiaError::SchemaDrift); }
        if single(&records[0])? != "Energy Information Administration"
            || single(&records[1])? != "Working Gas in Underground Storage, Lower 48" {
            return Err(EiaError::SchemaDrift);
        }
        let (release, current_week) = release(&records[2])?;
        if current_week.weekday().iso_number() != 5 || release.reported_at.date() <= current_week {
            return Err(EiaError::InvalidDate);
        }
        let next_release = words_date(single(&records[3])?.strip_prefix("Next Release: ")
            .ok_or(EiaError::SchemaDrift)?)?;
        if next_release <= release.reported_at.date() { return Err(EiaError::InvalidDate); }
        slots(&records[4], &[(0, "Region"), (1, "Stocks in billion (Bcf)"),
            (13, "Historical Comparisons")])?;
        let year_header = value(&records[5], 13)?;
        let year_ago = comparison_date(year_header, current_week)?;
        let five_year_header = value(&records[5], 19)?;
        let five_year_range = five_years(five_year_header)?;
        slots(&records[5], &[(13, year_header), (19, five_year_header)])?;
        let previous_week = current_week.checked_add_days(-7).map_err(|_| EiaError::InvalidDate)?;
        short_date(value(&records[6], 1)?, current_week)?;
        short_date(value(&records[6], 4)?, previous_week)?;
        slots(&records[6], &[(1, value(&records[6], 1)?), (4, value(&records[6], 4)?),
            (7, "net change (Bcf)"), (10, "implied flow (Bcf)"), (13, "stocks (Bcf)"),
            (16, "% change"), (19, "stocks (Bcf)"), (22, "% change")])?;
        let mut regions = BTreeSet::new();
        let mut rows = Vec::with_capacity(8);
        for record in records.iter().skip(7).take(8) {
            // The source profile has eight three-column value groups, a region
            // column and one final padding cell. An inserted column refuses.
            if record.fields.len() != 26 || !record.fields[25].value.is_empty() {
                return Err(EiaError::SchemaDrift);
            }
            let region = WngsrRegion::parse(&record.fields[0].value)?;
            if !regions.insert(region) { return Err(EiaError::DuplicateRegion); }
            let bcf = |column, stock| measure(record, column, WngsrUnit::BillionCubicFeet, stock);
            rows.push(WngsrRow {
                region, current_stock: bcf(1, true)?, previous_stock: bcf(4, true)?,
                net_change: bcf(7, false)?, implied_flow: bcf(10, false)?, year_ago_stock: bcf(13, true)?,
                year_ago_percent_change: measure(record, 16, WngsrUnit::Percent, false)?,
                five_year_average_stock: bcf(19, true)?,
                five_year_percent_change: measure(record, 22, WngsrUnit::Percent, false)?,
                source_record: record.clone(),
            });
        }
        if regions.len() != 8 { return Err(EiaError::IncompleteRegions); }
        let mut note_started = false;
        for record in records.iter().skip(15) {
            let note = single(record)?;
            if note.is_empty() { continue; }
            if !note_started && !note.starts_with("Note:") { return Err(EiaError::SchemaDrift); }
            note_started = true;
        }
        Ok(Self { source: expected_sha256, raw: bytes.to_vec(), release, next_release,
            current_week, previous_week, year_ago, five_year_range, rows, records,
            digest: source_fingerprint(WNGSR_PARSER_ID, expected_sha256) })
    }
    pub const fn source_sha256(&self) -> SourceSha256 { self.source }
    pub const fn fingerprint(&self) -> Digest { self.digest }
    pub fn source_bytes(&self) -> &[u8] { &self.raw }
    pub fn release(&self) -> &WngsrRelease { &self.release }
    pub const fn next_release(&self) -> CivilDate { self.next_release }
    pub const fn current_week(&self) -> CivilDate { self.current_week }
    pub const fn previous_week(&self) -> CivilDate { self.previous_week }
    pub const fn year_ago_date(&self) -> CivilDate { self.year_ago }
    pub const fn five_year_range(&self) -> (i32, i32) { self.five_year_range }
    pub fn rows(&self) -> &[WngsrRow] { &self.rows }
    pub fn row(&self, region: WngsrRegion) -> Option<&WngsrRow> {
        self.rows.iter().find(|row| row.region == region)
    }
    pub fn source_records(&self) -> &[EiaCsvRecord] { &self.records }
    /// Current and previous stock observations stay separate from differences,
    /// implied flow and the historical comparison statistics. Salt/nonsalt are
    /// components of South Central, never additional independent regions to sum.
    pub fn stock_observations(&self) -> impl Iterator<Item = WngsrObservation<'_>> {
        self.rows.iter().flat_map(move |row| [
            WngsrObservation { region: row.region, week_ending: self.current_week,
                role: WngsrRole::CurrentWeek, working_gas: &row.current_stock, source_sha256: self.source },
            WngsrObservation { region: row.region, week_ending: self.previous_week,
                role: WngsrRole::PreviousWeek, working_gas: &row.previous_stock, source_sha256: self.source },
        ])
    }
}

fn value(record: &EiaCsvRecord, column: usize) -> Result<&str, EiaError> {
    record.fields.get(column).map(|field| field.value.as_str()).ok_or(EiaError::SchemaDrift)
}
fn single(record: &EiaCsvRecord) -> Result<&str, EiaError> {
    if record.fields.len() != 1 { return Err(EiaError::SchemaDrift); }
    value(record, 0)
}
fn slots(record: &EiaCsvRecord, expected: &[(usize, &str)]) -> Result<(), EiaError> {
    for (index, content) in expected {
        if value(record, *index)? != *content { return Err(EiaError::SchemaDrift); }
    }
    for (index, field) in record.fields.iter().enumerate() {
        if !expected.iter().any(|(slot, _)| *slot == index) && !field.value.is_empty() {
            return Err(EiaError::SchemaDrift);
        }
    }
    Ok(())
}
fn measure(record: &EiaCsvRecord, column: usize, unit: WngsrUnit, stock: bool)
    -> Result<WngsrMeasure, EiaError> {
    let field = record.fields[column].clone();
    let number = number(&field.value)?;
    if stock && number.exact().is_some_and(|n| n.numerator() < 0) { return Err(EiaError::InvalidNumber); }
    Ok(WngsrMeasure { number, unit,
        locator: format!("{WNGSR_PARSER_ID}:record={};column={};bytes={}..{}",
            record.record, column + 1, field.bytes.start, field.bytes.end),
        field, annotations: [record.fields[column + 1].clone(), record.fields[column + 2].clone()] })
}

fn number(raw: &str) -> Result<ReportNumber, EiaError> {
    let missing = match raw {
        "" => Some(UnavailableNumber::Blank), "NA" | "N/A" => Some(UnavailableNumber::NotAvailable),
        "-" | "--" => Some(UnavailableNumber::Dash), _ => None,
    };
    if let Some(missing) = missing { return Ok(ReportNumber::Unavailable(missing)); }
    if raw.len() > 128 || !raw.is_ascii() { return Err(EiaError::InvalidNumber); }
    let (negative, unsigned) = match raw.as_bytes().first() {
        Some(b'-') => (true, &raw[1..]), Some(b'+') => (false, &raw[1..]), _ => (false, raw),
    };
    let (whole, fraction) = match unsigned.split_once('.') {
        Some((whole, fraction)) if !fraction.is_empty() => (whole, fraction),
        Some(_) => return Err(EiaError::InvalidNumber), None => (unsigned, ""),
    };
    if whole.is_empty() || !fraction.bytes().all(|b| b.is_ascii_digit()) { return Err(EiaError::InvalidNumber); }
    let groups: Vec<_> = whole.split(',').collect();
    if groups.iter().any(|group| group.is_empty() || !group.bytes().all(|b| b.is_ascii_digit()))
        || (groups.len() > 1 && (groups[0].len() > 3 || groups.iter().skip(1).any(|group| group.len() != 3))) {
        return Err(EiaError::InvalidNumber);
    }
    let mut numerator = 0_i128;
    for digit in whole.bytes().filter(|b| *b != b',').chain(fraction.bytes()) {
        numerator = numerator.checked_mul(10).and_then(|n| if negative {
            n.checked_sub(i128::from(digit - b'0'))
        } else { n.checked_add(i128::from(digit - b'0')) }).ok_or(EiaError::InvalidNumber)?;
    }
    let scale = u32::try_from(fraction.len()).map_err(|_| EiaError::InvalidNumber)?;
    let denominator = 10_u128.checked_pow(scale).ok_or(EiaError::InvalidNumber)?;
    let value = Rational::new(numerator, denominator).map_err(|_| EiaError::InvalidNumber)?;
    Ok(ReportNumber::Exact { value, decimal_places: scale as u8 })
}

fn words_date(raw: &str) -> Result<CivilDate, EiaError> {
    let Some((left, year)) = raw.split_once(", ") else { return Err(EiaError::InvalidDate); };
    let Some((month, day)) = left.split_once(' ') else { return Err(EiaError::InvalidDate); };
    let month = match month {
        "January" => 1, "February" => 2, "March" => 3, "April" => 4, "May" => 5, "June" => 6,
        "July" => 7, "August" => 8, "September" => 9, "October" => 10, "November" => 11, "December" => 12,
        _ => return Err(EiaError::InvalidDate),
    };
    if year.len() != 4 || day.is_empty() || day.len() > 2
        || !year.bytes().chain(day.bytes()).all(|b| b.is_ascii_digit()) { return Err(EiaError::InvalidDate); }
    CivilDate::new(year.parse().map_err(|_| EiaError::InvalidDate)?, month,
        day.parse().map_err(|_| EiaError::InvalidDate)?).map_err(|_| EiaError::InvalidDate)
}
fn release(record: &EiaCsvRecord) -> Result<(WngsrRelease, CivilDate), EiaError> {
    let raw = single(record)?.strip_prefix("Released: ").ok_or(EiaError::SchemaDrift)?;
    let (left, week) = raw.split_once(" (eastern time) for the Week Ending ").ok_or(EiaError::SchemaDrift)?;
    let (date, clock) = left.split_once(" at ").ok_or(EiaError::InvalidTimestamp)?;
    let (clock, suffix) = clock.split_once(' ').ok_or(EiaError::InvalidTimestamp)?;
    let (hour, minute) = clock.split_once(':').ok_or(EiaError::InvalidTimestamp)?;
    if hour.is_empty() || hour.len() > 2 || minute.len() != 2
        || !hour.bytes().chain(minute.bytes()).all(|b| b.is_ascii_digit()) {
        return Err(EiaError::InvalidTimestamp);
    }
    let hour: u8 = hour.parse().map_err(|_| EiaError::InvalidTimestamp)?;
    if !(1..=12).contains(&hour) { return Err(EiaError::InvalidTimestamp); }
    let hour = match suffix { "a.m." => hour % 12, "p.m." => hour % 12 + 12,
        _ => return Err(EiaError::InvalidTimestamp) };
    let time = LocalTime::new(hour, minute.parse().map_err(|_| EiaError::InvalidTimestamp)?, 0)
        .map_err(|_| EiaError::InvalidTimestamp)?;
    Ok((WngsrRelease { reported_at: LocalDateTime::new(words_date(date)?, time),
        timezone_label: "eastern time".to_owned(), source_field: record.fields[0].clone() }, words_date(week)?))
}
fn short_date(raw: &str, expected: CivilDate) -> Result<(), EiaError> {
    let parts: Vec<_> = raw.split('-').collect();
    if parts.len() != 3 || parts[0].is_empty() || parts[0].len() > 2 || parts[2].len() != 2
        || !parts[0].bytes().chain(parts[2].bytes()).all(|b| b.is_ascii_digit()) {
        return Err(EiaError::InvalidDate);
    }
    let months = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
    if parts[0].parse::<u8>().map_err(|_| EiaError::InvalidDate)? != expected.day()
        || parts[1] != months[usize::from(expected.month() - 1)]
        || parts[2].parse::<i32>().map_err(|_| EiaError::InvalidDate)? != expected.year() % 100 {
        return Err(EiaError::InvalidDate);
    }
    Ok(())
}
fn comparison_date(raw: &str, current: CivilDate) -> Result<CivilDate, EiaError> {
    let raw = raw.strip_prefix("Year Ago (").and_then(|s| s.strip_suffix(')')).ok_or(EiaError::SchemaDrift)?;
    let parts: Vec<_> = raw.split('/').collect();
    if parts.len() != 3 || parts.iter().any(|part| part.len() != 2 || !part.bytes().all(|b| b.is_ascii_digit())) {
        return Err(EiaError::InvalidDate);
    }
    let year = current.year() - 1;
    if parts[2].parse::<i32>().map_err(|_| EiaError::InvalidDate)? != year % 100 { return Err(EiaError::InvalidDate); }
    CivilDate::new(year, parts[0].parse().map_err(|_| EiaError::InvalidDate)?,
        parts[1].parse().map_err(|_| EiaError::InvalidDate)?).map_err(|_| EiaError::InvalidDate)
}
fn five_years(raw: &str) -> Result<(i32, i32), EiaError> {
    let raw = raw.strip_prefix("5-Year (").and_then(|s| s.strip_suffix(") Average")).ok_or(EiaError::SchemaDrift)?;
    if raw.len() != 7 || raw.as_bytes()[4] != b'-'
        || !raw[..4].bytes().chain(raw[5..].bytes()).all(|b| b.is_ascii_digit()) {
        return Err(EiaError::InvalidDate);
    }
    let start: i32 = raw[..4].parse().map_err(|_| EiaError::InvalidDate)?;
    let end = start + 4;
    if start < 1 || end > 9999 || raw[5..].parse::<i32>().map_err(|_| EiaError::InvalidDate)? != end % 100 {
        return Err(EiaError::InvalidDate);
    }
    Ok((start, end))
}
