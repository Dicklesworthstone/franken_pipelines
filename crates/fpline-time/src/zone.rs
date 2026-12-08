//! Byte-pinned in-memory TZif snapshots. No ambient zone, filesystem, clock or
//! network is consulted. A matching digest does not certify source signatures.
use crate::{CivilDate, Instant, LocalDateTime, LocalTime, TimeError};
use fpline_core::{
    ClassifiedOutput, Digest, OutputClass,
    hash::{self, Hasher},
};
use std::collections::{BTreeMap, BTreeSet};

const MAX_TZIF_BYTES: usize = 4 * 1024 * 1024;
const MAX_TRANSITIONS: usize = 100_000;
const MAX_ZONE_FILES: usize = 1024;

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct TzSnapshot {
    release: String,
    digest: Digest,
    files: BTreeMap<String, Digest>,
}
impl TzSnapshot {
    pub fn release(&self) -> &str {
        &self.release
    }
    /// Canonical release/zone/file-digest manifest hash.
    pub const fn digest(&self) -> Digest {
        self.digest
    }
    pub fn file_digest(&self, zone: &str) -> Option<Digest> {
        self.files.get(zone).copied()
    }
    pub fn zones(&self) -> impl Iterator<Item = &str> {
        self.files.keys().map(String::as_str)
    }
}
impl ClassifiedOutput for TzSnapshot {
    const OUTPUT_CLASS: OutputClass = OutputClass::Exact;
}

#[derive(Clone, Debug)]
pub struct ZoneFile {
    name: String,
    bytes: Vec<u8>,
    digest: Digest,
}
impl ZoneFile {
    pub fn new(
        name: impl Into<String>,
        bytes: &[u8],
        expected_digest: Digest,
    ) -> Result<Self, TimeError> {
        let name = name.into();
        validate_zone_name(&name)?;
        if bytes.len() > MAX_TZIF_BYTES {
            return Err(TimeError::Invalid("TZif byte limit"));
        }
        if hash::hash(bytes) != expected_digest {
            return Err(TimeError::SnapshotMismatch);
        }
        Ok(Self {
            name,
            bytes: bytes.to_vec(),
            digest: expected_digest,
        })
    }
    pub fn name(&self) -> &str {
        &self.name
    }
    pub const fn digest(&self) -> Digest {
        self.digest
    }
}

#[derive(Clone, Debug)]
pub struct ZoneDatabase {
    snapshot: TzSnapshot,
    zones: BTreeMap<String, Zone>,
}
impl ZoneDatabase {
    /// A one-zone snapshot verified against an external BLAKE3 of the raw TZif.
    pub fn from_tzif(
        release: impl Into<String>,
        zone: impl Into<String>,
        bytes: &[u8],
        expected_file_digest: Digest,
    ) -> Result<Self, TimeError> {
        let release = release.into();
        let files = vec![ZoneFile::new(zone, bytes, expected_file_digest)?];
        let digest = Self::snapshot_digest(&release, &files)?;
        Self::from_files(release, files, digest)
    }
    pub fn snapshot_digest(release: &str, files: &[ZoneFile]) -> Result<Digest, TimeError> {
        validate_release(release)?;
        if files.is_empty() || files.len() > MAX_ZONE_FILES {
            return Err(TimeError::Invalid("timezone file count"));
        }
        let mut sorted = BTreeMap::new();
        for file in files {
            if sorted.insert(file.name.as_str(), file.digest).is_some() {
                return Err(TimeError::Invalid("duplicate timezone identity"));
            }
        }
        let mut hasher = Hasher::new();
        hasher.update(b"fpline.time.tzsnapshot/1\0");
        hasher
            .update(&(release.len() as u32).to_le_bytes())
            .update(release.as_bytes());
        hasher.update(&(sorted.len() as u32).to_le_bytes());
        for (name, digest) in sorted {
            hasher
                .update(&(name.len() as u32).to_le_bytes())
                .update(name.as_bytes());
            hasher.update(digest.as_bytes());
        }
        Ok(hasher.finalize())
    }
    pub fn from_files(
        release: impl Into<String>,
        files: Vec<ZoneFile>,
        expected_snapshot: Digest,
    ) -> Result<Self, TimeError> {
        let release = release.into();
        let digest = Self::snapshot_digest(&release, &files)?;
        if digest != expected_snapshot {
            return Err(TimeError::SnapshotMismatch);
        }
        let mut zones = BTreeMap::new();
        let mut file_digests = BTreeMap::new();
        for file in files {
            zones.insert(file.name.clone(), Zone::parse(&file.bytes)?);
            file_digests.insert(file.name, file.digest);
        }
        Ok(Self {
            snapshot: TzSnapshot {
                release,
                digest,
                files: file_digests,
            },
            zones,
        })
    }
    pub fn snapshot(&self) -> &TzSnapshot {
        &self.snapshot
    }
    pub fn offset_at(&self, zone: &str, instant: Instant) -> Result<i32, TimeError> {
        self.zone(zone)?.offset_at(instant)
    }
    /// Return whether daylight saving time (`tt_isdst == 1`, or POSIX DST window) is active at `instant`.
    pub fn is_dst_at(&self, zone: &str, instant: Instant) -> Result<bool, TimeError> {
        self.zone(zone)?.is_dst_at(instant)
    }
    pub fn local_at(&self, zone: &str, instant: Instant) -> Result<LocalDateTime, TimeError> {
        instant
            .checked_add_seconds(i64::from(self.offset_at(zone, instant)?))?
            .to_utc()
    }
    /// Gaps and folds are explicit refusals; no implicit wall-time adjustment.
    pub fn resolve_local(
        &self,
        zone: &str,
        date: CivilDate,
        hour: u8,
        minute: u8,
        second: u8,
    ) -> Result<Instant, TimeError> {
        self.resolve(
            zone,
            LocalDateTime::new(date, LocalTime::new(hour, minute, second)?),
        )
    }
    pub fn resolve(&self, zone: &str, local: LocalDateTime) -> Result<Instant, TimeError> {
        let zone = self.zone(zone)?;
        let wall = local.naive_seconds();
        let mut matches = BTreeSet::new();
        for offset in zone.offsets() {
            let candidate = Instant::from_unix_seconds(
                wall.checked_sub(i64::from(offset))
                    .ok_or(TimeError::Overflow)?,
            );
            if zone.offset_at(candidate)? == offset {
                matches.insert(candidate);
            }
        }
        match matches.len() {
            0 => Err(TimeError::NonexistentLocalTime),
            1 => matches
                .into_iter()
                .next()
                .ok_or(TimeError::NonexistentLocalTime),
            _ => Err(TimeError::AmbiguousLocalTime),
        }
    }
    fn zone(&self, name: &str) -> Result<&Zone, TimeError> {
        self.zones
            .get(name)
            .ok_or_else(|| TimeError::UnknownZone(name.to_owned()))
    }
}
fn validate_release(release: &str) -> Result<(), TimeError> {
    if release.is_empty()
        || release.len() > 128
        || !release
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-' | b'_'))
    {
        return Err(TimeError::Invalid("timezone release"));
    }
    Ok(())
}
fn validate_zone_name(name: &str) -> Result<(), TimeError> {
    if name.is_empty()
        || name.len() > 256
        || name.split('/').any(|part| {
            part.is_empty()
                || part == "."
                || part == ".."
                || !part
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-' | b'+'))
        })
    {
        return Err(TimeError::Invalid("timezone name"));
    }
    Ok(())
}

#[derive(Clone, Debug)]
struct Zone {
    transitions: Vec<(i64, u8)>,
    types: Vec<(i32, bool)>,
    future: Option<PosixRule>,
}
impl Zone {
    fn parse(bytes: &[u8]) -> Result<Self, TimeError> {
        if bytes.len() > MAX_TZIF_BYTES {
            return Err(TimeError::Invalid("TZif byte limit"));
        }
        let mut reader = Reader { bytes, pos: 0 };
        let first = Header::read(&mut reader)?;
        if !matches!(first.version, b'2' | b'3') {
            return Err(TimeError::UnsupportedZone("TZif version (requires 2 or 3)"));
        }
        // Validate both blocks, with checked bounds before allocating.
        let _compatibility = Self::read_block(&mut reader, &first, 4)?;
        let second = Header::read(&mut reader)?;
        if second.version != first.version {
            return Err(TimeError::Invalid("mismatched TZif block versions"));
        }
        let mut zone = Self::read_block(&mut reader, &second, 8)?;
        let tail = reader.take(bytes.len() - reader.pos)?;
        if tail.len() < 2 || tail[0] != b'\n' || tail[tail.len() - 1] != b'\n' {
            return Err(TimeError::Invalid("TZif footer framing"));
        }
        let footer = &tail[1..tail.len() - 1];
        if footer.contains(&b'\n') || footer.len() > 1024 {
            return Err(TimeError::Invalid("TZif footer"));
        }
        if !footer.is_empty() {
            let text =
                std::str::from_utf8(footer).map_err(|_| TimeError::Invalid("TZif footer UTF-8"))?;
            let future = PosixRule::parse(text, first.version)?;
            if let Some(&(last, index)) = zone.transitions.last()
                && future.type_at(Instant::from_unix_seconds(last))?
                    != zone.types[usize::from(index)]
            {
                return Err(TimeError::Invalid("TZif footer transition continuity"));
            }
            zone.future = Some(future);
        }
        Ok(zone)
    }
    fn read_block(
        reader: &mut Reader<'_>,
        header: &Header,
        width: usize,
    ) -> Result<Self, TimeError> {
        if header.block_len(width)? > reader.bytes.len() - reader.pos {
            return Err(TimeError::Invalid("truncated TZif block"));
        }
        let mut times = Vec::with_capacity(header.time_count);
        for _ in 0..header.time_count {
            let time = if width == 4 {
                i64::from(reader.i32()?)
            } else {
                reader.i64()?
            };
            if times.last().is_some_and(|last| *last >= time) {
                return Err(TimeError::Invalid("unordered TZif transitions"));
            }
            times.push(time);
        }
        let indices = reader.take(header.time_count)?;
        if indices
            .iter()
            .any(|index| usize::from(*index) >= header.type_count)
        {
            return Err(TimeError::Invalid("TZif transition type index"));
        }
        let mut types = Vec::with_capacity(header.type_count);
        let mut abbreviation_indices = Vec::with_capacity(header.type_count);
        for _ in 0..header.type_count {
            let offset = reader.i32()?;
            if !(-89_999..=93_599).contains(&offset) {
                return Err(TimeError::Invalid("TZif UTC offset"));
            }
            let dst_flag = reader.byte()?;
            if dst_flag > 1 {
                return Err(TimeError::Invalid("TZif daylight indicator"));
            }
            abbreviation_indices.push(usize::from(reader.byte()?));
            types.push((offset, dst_flag == 1));
        }
        let abbreviations = reader.take(header.char_count)?;
        if abbreviations
            .iter()
            .any(|b| *b != 0 && !(0x20..=0x7e).contains(b))
        {
            return Err(TimeError::Invalid("TZif abbreviation bytes"));
        }
        for index in abbreviation_indices {
            if index >= abbreviations.len() || !abbreviations[index..].contains(&0) {
                return Err(TimeError::Invalid("TZif abbreviation index/terminator"));
            }
        }
        let standard = reader.take(header.standard_count)?;
        let utc = reader.take(header.utc_count)?;
        if standard.iter().chain(utc).any(|value| *value > 1) {
            return Err(TimeError::Invalid("TZif standard/UTC indicators"));
        }
        for (index, &indicator) in utc.iter().enumerate() {
            if indicator == 1 && standard.get(index).copied().unwrap_or(0) != 1 {
                return Err(TimeError::Invalid(
                    "TZif UTC indicator without standard indicator",
                ));
            }
        }
        Ok(Self {
            transitions: times.into_iter().zip(indices.iter().copied()).collect(),
            types,
            future: None,
        })
    }
    fn type_at(&self, instant: Instant) -> Result<(i32, bool), TimeError> {
        let seconds = instant.unix_seconds();
        if self.transitions.last().is_none_or(|last| seconds > last.0) {
            if let Some(future) = &self.future {
                return future.type_at(instant);
            }
            if !self.transitions.is_empty() {
                return Err(TimeError::UnsupportedZone(
                    "instant after last transition without a future rule",
                ));
            }
        }
        let count = self.transitions.partition_point(|row| row.0 <= seconds);
        let index = if count == 0 {
            0
        } else {
            usize::from(self.transitions[count - 1].1)
        };
        Ok(self.types[index])
    }
    fn offset_at(&self, instant: Instant) -> Result<i32, TimeError> {
        Ok(self.type_at(instant)?.0)
    }
    fn is_dst_at(&self, instant: Instant) -> Result<bool, TimeError> {
        Ok(self.type_at(instant)?.1)
    }
    fn offsets(&self) -> BTreeSet<i32> {
        let mut offsets: BTreeSet<_> = self.types.iter().map(|&(off, _)| off).collect();
        if let Some(future) = &self.future {
            offsets.insert(future.standard);
            if let Some(daylight) = &future.daylight {
                offsets.insert(daylight.offset);
            }
        }
        offsets
    }
}
struct Header {
    version: u8,
    utc_count: usize,
    standard_count: usize,
    time_count: usize,
    type_count: usize,
    char_count: usize,
}
impl Header {
    fn read(reader: &mut Reader<'_>) -> Result<Self, TimeError> {
        if reader.take(4)? != b"TZif" {
            return Err(TimeError::Invalid("TZif magic"));
        }
        let version = reader.byte()?;
        if reader.take(15)?.iter().any(|byte| *byte != 0) {
            return Err(TimeError::Invalid("TZif reserved bytes"));
        }
        let utc_count = reader.u32()? as usize;
        let standard_count = reader.u32()? as usize;
        let leap_count = reader.u32()?;
        let time_count = reader.u32()? as usize;
        let type_count = reader.u32()? as usize;
        let char_count = reader.u32()? as usize;
        if leap_count != 0 {
            return Err(TimeError::UnsupportedZone("leap-second time scale"));
        }
        if time_count > MAX_TRANSITIONS
            || !(1..=256).contains(&type_count)
            || !(1..=65_536).contains(&char_count)
            || ![0, type_count].contains(&utc_count)
            || ![0, type_count].contains(&standard_count)
        {
            return Err(TimeError::Invalid("TZif counts"));
        }
        Ok(Self {
            version,
            utc_count,
            standard_count,
            time_count,
            type_count,
            char_count,
        })
    }
    fn block_len(&self, width: usize) -> Result<usize, TimeError> {
        self.time_count
            .checked_mul(width + 1)
            .and_then(|n| n.checked_add(self.type_count.checked_mul(6)?))
            .and_then(|n| n.checked_add(self.char_count))
            .and_then(|n| n.checked_add(self.standard_count))
            .and_then(|n| n.checked_add(self.utc_count))
            .ok_or(TimeError::Overflow)
    }
}
struct Reader<'a> {
    bytes: &'a [u8],
    pos: usize,
}
impl<'a> Reader<'a> {
    fn take(&mut self, count: usize) -> Result<&'a [u8], TimeError> {
        let end = self.pos.checked_add(count).ok_or(TimeError::Overflow)?;
        let bytes = self
            .bytes
            .get(self.pos..end)
            .ok_or(TimeError::Invalid("truncated TZif"))?;
        self.pos = end;
        Ok(bytes)
    }
    fn byte(&mut self) -> Result<u8, TimeError> {
        Ok(self.take(1)?[0])
    }
    fn u32(&mut self) -> Result<u32, TimeError> {
        let b = self.take(4)?;
        Ok(u32::from_be_bytes([b[0], b[1], b[2], b[3]]))
    }
    fn i32(&mut self) -> Result<i32, TimeError> {
        let b = self.take(4)?;
        Ok(i32::from_be_bytes([b[0], b[1], b[2], b[3]]))
    }
    fn i64(&mut self) -> Result<i64, TimeError> {
        let b = self.take(8)?;
        Ok(i64::from_be_bytes([
            b[0], b[1], b[2], b[3], b[4], b[5], b[6], b[7],
        ]))
    }
}

#[derive(Clone, Debug)]
struct PosixRule {
    standard: i32,
    daylight: Option<Daylight>,
}
#[derive(Clone, Debug)]
struct Daylight {
    offset: i32,
    start: MonthRule,
    end: MonthRule,
}
#[derive(Clone, Copy, Debug)]
struct MonthRule {
    month: u8,
    week: u8,
    weekday: u8,
    seconds: i32,
}
impl PosixRule {
    fn parse(text: &str, version: u8) -> Result<Self, TimeError> {
        let mut parser = PosixParser {
            bytes: text.as_bytes(),
            pos: 0,
            version,
        };
        parser.name()?;
        let standard = -parser.hms(24, true)?;
        if standard.unsigned_abs() > 86_400 {
            return Err(TimeError::Invalid("POSIX UTC offset"));
        }
        if parser.done() {
            return Ok(Self {
                standard,
                daylight: None,
            });
        }
        parser.name()?;
        let offset = if parser.peek() == Some(b',') {
            standard.checked_add(3600).ok_or(TimeError::Overflow)?
        } else {
            -parser.hms(24, true)?
        };
        if !(-89_999..=93_599).contains(&offset) {
            return Err(TimeError::Invalid("POSIX daylight offset"));
        }
        parser.expect(b',')?;
        let start = parser.month_rule()?;
        parser.expect(b',')?;
        let end = parser.month_rule()?;
        if !parser.done() {
            return Err(TimeError::UnsupportedZone(
                "POSIX rule suffix or trailing data",
            ));
        }
        if start.month == end.month
            && start.week == end.week
            && start.weekday == end.weekday
            && start.seconds == end.seconds
        {
            return Err(TimeError::Invalid("coincident POSIX transition rules"));
        }
        // Check a full 400-year Gregorian cycle (incl. adjacent years for TZif3 extended hours
        // -167..=167 and 4-occurrence months where week 5 collapses onto week 4).
        for y in 2000..2400 {
            let s_utc = start.utc_seconds(y, standard)?;
            for y2 in y - 1..=y + 1 {
                if s_utc == end.utc_seconds(y2, offset)? {
                    return Err(TimeError::Invalid("coincident POSIX transition rules"));
                }
            }
        }
        Ok(Self {
            standard,
            daylight: Some(Daylight { offset, start, end }),
        })
    }
    fn type_at(&self, instant: Instant) -> Result<(i32, bool), TimeError> {
        let Some(daylight) = &self.daylight else {
            return Ok((self.standard, false));
        };
        let year = instant.to_utc()?.date().year();
        // Adjacent years handle southern hemispheres, signed transition hours
        // and events whose UTC day lies across the civil-year boundary.
        let mut latest: Option<(i64, i32, bool)> = None;
        for candidate_year in year - 2..=year + 1 {
            for (rule, before, after, is_dst) in [
                (daylight.start, self.standard, daylight.offset, true),
                (daylight.end, daylight.offset, self.standard, false),
            ] {
                let event = rule.utc_seconds(candidate_year, before)?;
                if event <= instant.unix_seconds() {
                    if latest.is_some_and(|prior| event == prior.0) {
                        return Err(TimeError::Invalid("coincident POSIX transition rules"));
                    }
                    if latest.is_none_or(|prior| event > prior.0) {
                        latest = Some((event, after, is_dst));
                    }
                }
            }
        }
        latest
            .map(|(_, offset, is_dst)| (offset, is_dst))
            .ok_or(TimeError::Invalid("POSIX event range"))
    }
}
impl MonthRule {
    fn utc_seconds(self, year: i32, prior_offset: i32) -> Result<i64, TimeError> {
        let first = crate::civil::days_from_civil(year, self.month, 1);
        let weekday = (first + 4).rem_euclid(7);
        let mut day =
            1 + (i64::from(self.weekday) - weekday).rem_euclid(7) + 7 * (i64::from(self.week) - 1);
        if day > i64::from(crate::civil::days_in_month(year, self.month)) {
            day -= 7;
        }
        (first + day - 1)
            .checked_mul(86_400)
            .and_then(|n| n.checked_add(i64::from(self.seconds)))
            .and_then(|n| n.checked_sub(i64::from(prior_offset)))
            .ok_or(TimeError::Overflow)
    }
}
struct PosixParser<'a> {
    bytes: &'a [u8],
    pos: usize,
    version: u8,
}
impl PosixParser<'_> {
    fn done(&self) -> bool {
        self.pos == self.bytes.len()
    }
    fn peek(&self) -> Option<u8> {
        self.bytes.get(self.pos).copied()
    }
    fn expect(&mut self, byte: u8) -> Result<(), TimeError> {
        if self.peek() != Some(byte) {
            return Err(TimeError::Invalid("POSIX timezone syntax"));
        }
        self.pos += 1;
        Ok(())
    }
    fn number(&mut self) -> Result<i32, TimeError> {
        let start = self.pos;
        let mut value = 0_i32;
        while let Some(byte) = self.peek().filter(u8::is_ascii_digit) {
            value = value
                .checked_mul(10)
                .and_then(|n| n.checked_add(i32::from(byte - b'0')))
                .ok_or(TimeError::Overflow)?;
            self.pos += 1;
        }
        if self.pos == start {
            return Err(TimeError::Invalid("POSIX decimal number"));
        }
        Ok(value)
    }
    fn name(&mut self) -> Result<(), TimeError> {
        if self.peek() == Some(b'<') {
            self.pos += 1;
            let start = self.pos;
            while self
                .peek()
                .is_some_and(|b| b.is_ascii_alphanumeric() || matches!(b, b'+' | b'-'))
            {
                self.pos += 1;
            }
            if self.pos - start < 3 {
                return Err(TimeError::Invalid("POSIX abbreviation"));
            }
            self.expect(b'>')
        } else {
            let start = self.pos;
            while self.peek().is_some_and(|b| b.is_ascii_alphabetic()) {
                self.pos += 1;
            }
            if self.pos - start < 3 {
                return Err(TimeError::Invalid("POSIX abbreviation"));
            }
            Ok(())
        }
    }
    fn hms(&mut self, max_hours: i32, signed: bool) -> Result<i32, TimeError> {
        let sign = match self.peek() {
            Some(b'-') if signed => {
                self.pos += 1;
                -1
            }
            Some(b'+') if signed => {
                self.pos += 1;
                1
            }
            _ => 1,
        };
        let hours = self.number()?;
        let minutes = if self.peek() == Some(b':') {
            self.pos += 1;
            self.number()?
        } else {
            0
        };
        let seconds = if self.peek() == Some(b':') {
            self.pos += 1;
            self.number()?
        } else {
            0
        };
        if hours > max_hours || minutes > 59 || seconds > 59 {
            return Err(TimeError::Invalid("POSIX clock range"));
        }
        Ok(sign * (hours * 3600 + minutes * 60 + seconds))
    }
    fn month_rule(&mut self) -> Result<MonthRule, TimeError> {
        if self.peek() != Some(b'M') {
            return Err(TimeError::UnsupportedZone(
                "POSIX transition rule other than M.m.w",
            ));
        }
        self.pos += 1;
        let month = self.number()?;
        self.expect(b'.')?;
        let week = self.number()?;
        self.expect(b'.')?;
        let weekday = self.number()?;
        if !(1..=12).contains(&month) || !(1..=5).contains(&week) || !(0..=6).contains(&weekday) {
            return Err(TimeError::Invalid("POSIX month/week/weekday"));
        }
        let seconds = if self.peek() == Some(b'/') {
            self.pos += 1;
            self.hms(
                if self.version == b'3' { 167 } else { 24 },
                self.version == b'3',
            )?
        } else {
            7200
        };
        Ok(MonthRule {
            month: month as u8,
            week: week as u8,
            weekday: weekday as u8,
            seconds,
        })
    }
}
