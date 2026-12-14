//! Source-linked calendars and commercial gas coordinates. Supplied review
//! evidence is retained; registry/evidence admission belongs to BD-017.
use crate::{CivilDate, Instant, LocalTime, TimeError, TimeInterval, TzSnapshot, ZoneDatabase};
use fpline_core::{CalendarId, ClassifiedOutput, Digest, OutputClass, TariffId};
use std::collections::BTreeMap;

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum CalendarOrigin {
    Synthetic,
    ReviewedTariff {
        tariff: TariffId,
        review_digest: Digest,
    },
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CalendarEvidence {
    reference: String,
    source_digest: Digest,
    origin: CalendarOrigin,
}
impl CalendarEvidence {
    pub fn synthetic(label: impl Into<String>, source_digest: Digest) -> Result<Self, TimeError> {
        Self::new(label.into(), source_digest, CalendarOrigin::Synthetic)
    }
    pub fn reviewed_tariff(
        tariff: TariffId,
        reference: impl Into<String>,
        source_digest: Digest,
        review_digest: Digest,
    ) -> Result<Self, TimeError> {
        Self::new(
            reference.into(),
            source_digest,
            CalendarOrigin::ReviewedTariff {
                tariff,
                review_digest,
            },
        )
    }
    fn new(
        reference: String,
        source_digest: Digest,
        origin: CalendarOrigin,
    ) -> Result<Self, TimeError> {
        if reference.trim().is_empty()
            || reference.len() > 4096
            || reference.chars().any(char::is_control)
        {
            return Err(TimeError::Invalid("calendar evidence reference"));
        }
        Ok(Self {
            reference,
            source_digest,
            origin,
        })
    }
    pub fn reference(&self) -> &str {
        &self.reference
    }
    pub const fn source_digest(&self) -> Digest {
        self.source_digest
    }
    pub fn origin(&self) -> &CalendarOrigin {
        &self.origin
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct GasDayCalendar {
    id: CalendarId,
    zone: String,
    start: LocalTime,
    snapshot: Digest,
    evidence: CalendarEvidence,
}
impl GasDayCalendar {
    pub fn new(
        id: CalendarId,
        zone: impl Into<String>,
        start: LocalTime,
        snapshot: &TzSnapshot,
        evidence: CalendarEvidence,
    ) -> Result<Self, TimeError> {
        let zone = zone.into();
        if snapshot.file_digest(&zone).is_none() {
            return Err(TimeError::UnknownZone(zone));
        }
        Ok(Self {
            id,
            zone,
            start,
            snapshot: snapshot.digest(),
            evidence,
        })
    }
    pub fn id(&self) -> &CalendarId {
        &self.id
    }
    pub fn zone(&self) -> &str {
        &self.zone
    }
    pub const fn local_start(&self) -> LocalTime {
        self.start
    }
    pub const fn snapshot_digest(&self) -> Digest {
        self.snapshot
    }
    pub fn evidence(&self) -> &CalendarEvidence {
        &self.evidence
    }
    pub fn day(&self, date: CivilDate, zones: &ZoneDatabase) -> Result<GasDay, TimeError> {
        if self.snapshot != zones.snapshot().digest() {
            return Err(TimeError::SnapshotMismatch);
        }
        let start = zones.resolve_local(
            &self.zone,
            date,
            self.start.hour(),
            self.start.minute(),
            self.start.second(),
        )?;
        let end = zones.resolve_local(
            &self.zone,
            date.checked_add_days(1)?,
            self.start.hour(),
            self.start.minute(),
            self.start.second(),
        )?;
        Ok(GasDay {
            calendar: self.clone(),
            date,
            span: TimeInterval::new(start, end)?,
            snapshot: zones.snapshot().clone(),
        })
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct GasDay {
    calendar: GasDayCalendar,
    date: CivilDate,
    span: TimeInterval,
    snapshot: TzSnapshot,
}
impl GasDay {
    pub fn calendar(&self) -> &GasDayCalendar {
        &self.calendar
    }
    pub const fn date(&self) -> CivilDate {
        self.date
    }
    pub const fn span(&self) -> TimeInterval {
        self.span
    }
    pub fn snapshot(&self) -> &TzSnapshot {
        &self.snapshot
    }
    pub fn duration_seconds(&self) -> i64 {
        self.span.seconds()
    }
    /// NAESB/CCT yields 23, 24 or 25. Nonintegral hours in another registered
    /// zone are refused here; the exact seconds remain available.
    pub fn hours(&self) -> Result<u8, TimeError> {
        let seconds = self.duration_seconds();
        if seconds % 3600 != 0 {
            return Err(TimeError::SupportMismatch);
        }
        u8::try_from(seconds / 3600).map_err(|_| TimeError::SupportMismatch)
    }
    pub fn instant(&self, elapsed_hour: u8) -> Result<Instant, TimeError> {
        let seconds = i64::from(elapsed_hour) * 3600;
        if seconds > self.duration_seconds() {
            return Err(TimeError::SupportMismatch);
        }
        self.span.start().checked_add_seconds(seconds)
    }
    pub fn require_hour_divisor(&self, hours: u8) -> Result<(), TimeError> {
        if hours == self.hours()? {
            Ok(())
        } else {
            Err(TimeError::SupportMismatch)
        }
    }
    pub fn require_span(&self, span: TimeInterval) -> Result<(), TimeError> {
        if span == self.span {
            Ok(())
        } else {
            Err(TimeError::GasDayBoundaryMismatch)
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub enum Cycle {
    Timely,
    Evening,
    Intraday1,
    Intraday2,
    Intraday3,
}
impl Cycle {
    pub const ALL: [Self; 5] = [
        Self::Timely,
        Self::Evening,
        Self::Intraday1,
        Self::Intraday2,
        Self::Intraday3,
    ];
    pub const fn code(self) -> &'static str {
        match self {
            Self::Timely => "TIM",
            Self::Evening => "EVE",
            Self::Intraday1 => "ID1",
            Self::Intraday2 => "ID2",
            Self::Intraday3 => "ID3",
        }
    }
    pub fn parse(code: &str) -> Result<Self, TimeError> {
        Self::ALL
            .into_iter()
            .find(|cycle| cycle.code() == code)
            .ok_or(TimeError::Invalid("cycle code"))
    }
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Bumping {
    None,
    Allowed,
    WithEpsq,
    Forbidden,
}
impl Bumping {
    pub const fn code(self) -> &'static str {
        match self {
            Self::None => "none",
            Self::Allowed => "allowed",
            Self::WithEpsq => "with_epsq",
            Self::Forbidden => "forbidden",
        }
    }
}
#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub struct CycleMoment {
    day_offset: i8,
    time: LocalTime,
}
impl CycleMoment {
    pub fn new(day_offset: i8, time: LocalTime) -> Result<Self, TimeError> {
        if !(-1..=1).contains(&day_offset) {
            return Err(TimeError::Invalid("cycle day offset"));
        }
        Ok(Self { day_offset, time })
    }
    pub const fn day_offset(self) -> i8 {
        self.day_offset
    }
    pub const fn local_time(self) -> LocalTime {
        self.time
    }
    fn resolve(self, day: &GasDay, zones: &ZoneDatabase) -> Result<Instant, TimeError> {
        zones.resolve_local(
            day.calendar.zone(),
            day.date.checked_add_days(i64::from(self.day_offset))?,
            self.time.hour(),
            self.time.minute(),
            self.time.second(),
        )
    }
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CycleRule {
    cycle: Cycle,
    nominations: CycleMoment,
    confirmations: CycleMoment,
    scheduled: CycleMoment,
    flow_start: CycleMoment,
    bumping: Bumping,
}
impl CycleRule {
    pub fn new(
        cycle: Cycle,
        nominations: CycleMoment,
        confirmations: CycleMoment,
        scheduled: CycleMoment,
        flow_start: CycleMoment,
        bumping: Bumping,
    ) -> Result<Self, TimeError> {
        if !(nominations < confirmations && confirmations < scheduled && scheduled <= flow_start) {
            return Err(TimeError::Invalid("cycle event order"));
        }
        Ok(Self {
            cycle,
            nominations,
            confirmations,
            scheduled,
            flow_start,
            bumping,
        })
    }
    pub const fn cycle(&self) -> Cycle {
        self.cycle
    }
    pub const fn nominations(&self) -> CycleMoment {
        self.nominations
    }
    pub const fn confirmations(&self) -> CycleMoment {
        self.confirmations
    }
    pub const fn scheduled(&self) -> CycleMoment {
        self.scheduled
    }
    pub const fn flow_start(&self) -> CycleMoment {
        self.flow_start
    }
    pub const fn bumping(&self) -> Bumping {
        self.bumping
    }
}
#[derive(Clone, Debug)]
pub struct CycleRegistry {
    calendar: GasDayCalendar,
    rows: BTreeMap<Cycle, CycleRule>,
    evidence: CalendarEvidence,
}
impl CycleRegistry {
    pub fn new(
        calendar: &GasDayCalendar,
        rows: Vec<CycleRule>,
        evidence: CalendarEvidence,
    ) -> Result<Self, TimeError> {
        let mut map = BTreeMap::new();
        for row in rows {
            if map.insert(row.cycle, row).is_some() {
                return Err(TimeError::Invalid("duplicate cycle"));
            }
        }
        if map.len() != 5 {
            return Err(TimeError::Invalid("incomplete five-cycle table"));
        }
        Ok(Self {
            calendar: calendar.clone(),
            rows: map,
            evidence,
        })
    }
    /// BD-016's stipulated table. This does not claim that its source orders or
    /// tariff captures have passed independent qualification.
    pub fn naesb(calendar: &GasDayCalendar, evidence: CalendarEvidence) -> Result<Self, TimeError> {
        Self::new(calendar, Self::naesb_rows(calendar)?, evidence)
    }

    /// The source digest identifies the stipulated local clock table only.
    /// Neither the timezone file nor a reviewed tariff supplies these rules.
    pub fn naesb_reference(calendar: &GasDayCalendar) -> Result<Self, TimeError> {
        let rows = Self::naesb_rows(calendar)?;
        let mut bytes = b"fpline.naesb-reference/1\0".to_vec();
        for row in &rows {
            bytes.extend_from_slice(row.cycle.code().as_bytes());
            for moment in [row.nominations, row.confirmations, row.scheduled, row.flow_start] {
                bytes.extend_from_slice(&moment.day_offset().to_le_bytes());
                bytes.extend_from_slice(&moment.local_time().seconds_since_midnight().to_le_bytes());
            }
            bytes.extend_from_slice(row.bumping.code().as_bytes());
            bytes.push(0);
        }
        let evidence = CalendarEvidence::synthetic(
            "BD-016 stipulated five-cycle CCT reference",
            fpline_core::hash::hash(&bytes),
        )?;
        Self::new(calendar, rows, evidence)
    }

    fn naesb_rows(calendar: &GasDayCalendar) -> Result<Vec<CycleRule>, TimeError> {
        if calendar.zone() != "America/Chicago"
            || calendar.local_start() != LocalTime::new(9, 0, 0)?
        {
            return Err(TimeError::SupportMismatch);
        }
        fn at(day: i8, hour: u8, minute: u8) -> Result<CycleMoment, TimeError> {
            CycleMoment::new(day, LocalTime::new(hour, minute, 0)?)
        }
        Ok(vec![
            CycleRule::new(
                Cycle::Timely,
                at(-1, 13, 0)?,
                at(-1, 16, 30)?,
                at(-1, 17, 0)?,
                at(0, 9, 0)?,
                Bumping::None,
            )?,
            CycleRule::new(
                Cycle::Evening,
                at(-1, 18, 0)?,
                at(-1, 20, 30)?,
                at(-1, 21, 0)?,
                at(0, 9, 0)?,
                Bumping::Allowed,
            )?,
            CycleRule::new(
                Cycle::Intraday1,
                at(0, 10, 0)?,
                at(0, 12, 30)?,
                at(0, 13, 0)?,
                at(0, 14, 0)?,
                Bumping::WithEpsq,
            )?,
            CycleRule::new(
                Cycle::Intraday2,
                at(0, 14, 30)?,
                at(0, 17, 0)?,
                at(0, 17, 30)?,
                at(0, 18, 0)?,
                Bumping::WithEpsq,
            )?,
            CycleRule::new(
                Cycle::Intraday3,
                at(0, 19, 0)?,
                at(0, 21, 30)?,
                at(0, 22, 0)?,
                at(0, 22, 0)?,
                Bumping::Forbidden,
            )?,
        ])
    }
    pub fn evidence(&self) -> &CalendarEvidence {
        &self.evidence
    }
    pub fn rows(&self) -> impl Iterator<Item = &CycleRule> {
        self.rows.values()
    }
    pub fn schedule(
        &self,
        day: &GasDay,
        cycle: Cycle,
        zones: &ZoneDatabase,
    ) -> Result<CycleSchedule, TimeError> {
        if day.calendar != self.calendar {
            return Err(TimeError::SupportMismatch);
        }
        if zones.snapshot() != day.snapshot() {
            return Err(TimeError::SnapshotMismatch);
        }
        let row = self
            .rows
            .get(&cycle)
            .ok_or(TimeError::Invalid("missing cycle"))?;
        let nominations = row.nominations.resolve(day, zones)?;
        let confirmations = row.confirmations.resolve(day, zones)?;
        let scheduled = row.scheduled.resolve(day, zones)?;
        let flow_start = row.flow_start.resolve(day, zones)?;
        if !(nominations < confirmations && confirmations < scheduled && scheduled <= flow_start) {
            return Err(TimeError::Invalid("cycle UTC event order"));
        }
        if !day.span.contains(flow_start) {
            return Err(TimeError::SupportMismatch);
        }
        Ok(CycleSchedule {
            day: day.clone(),
            cycle,
            nominations,
            confirmations,
            scheduled,
            flow_start,
            bumping: row.bumping,
            evidence: self.evidence.clone(),
        })
    }
    pub fn elapsed_hours(
        &self,
        day: &GasDay,
        cycle: Cycle,
        zones: &ZoneDatabase,
    ) -> Result<u8, TimeError> {
        self.schedule(day, cycle, zones)?.elapsed_hours()
    }
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CycleSchedule {
    day: GasDay,
    cycle: Cycle,
    nominations: Instant,
    confirmations: Instant,
    scheduled: Instant,
    flow_start: Instant,
    bumping: Bumping,
    evidence: CalendarEvidence,
}
impl CycleSchedule {
    pub fn day(&self) -> &GasDay {
        &self.day
    }
    pub const fn cycle(&self) -> Cycle {
        self.cycle
    }
    pub const fn nominations(&self) -> Instant {
        self.nominations
    }
    pub const fn confirmations(&self) -> Instant {
        self.confirmations
    }
    pub const fn scheduled(&self) -> Instant {
        self.scheduled
    }
    pub const fn flow_start(&self) -> Instant {
        self.flow_start
    }
    pub const fn bumping(&self) -> Bumping {
        self.bumping
    }
    pub fn evidence(&self) -> &CalendarEvidence {
        &self.evidence
    }
    pub fn elapsed_hours(&self) -> Result<u8, TimeError> {
        let seconds = self
            .flow_start
            .checked_seconds_since(self.day.span.start())?;
        if seconds % 3600 != 0 {
            return Err(TimeError::SupportMismatch);
        }
        u8::try_from(seconds / 3600).map_err(|_| TimeError::SupportMismatch)
    }
}
macro_rules! exact {
    ($($ty:ty),+ $(,)?) => { $(impl ClassifiedOutput for $ty { const OUTPUT_CLASS: OutputClass = OutputClass::Exact; })+ };
}
exact!(
    CalendarEvidence,
    CalendarOrigin,
    GasDayCalendar,
    GasDay,
    Cycle,
    Bumping,
    CycleMoment,
    CycleRule,
    CycleSchedule
);
