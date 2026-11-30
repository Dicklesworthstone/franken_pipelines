//! Evidence clocks remain distinct. Availability is a supported interval, never
//! a statutory posting deadline. These predicates do not replace authority-cut,
//! recipient, lane or observation-policy checks owned by BD-026.
use crate::{
    CivilDate, Instant, LocalDateTime, LocalTime, Month, TimeError, TimeInterval, TzSnapshot,
    ZoneDatabase,
};
use fpline_core::{ClassifiedOutput, Digest, OutputClass, RuleId};

/// A closed uncertainty interval for an event time; distinct from half-open
/// physical support. A point event is represented by equal endpoints.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct SupportedTime {
    earliest: Instant,
    latest: Instant,
}
impl SupportedTime {
    pub fn new(earliest: Instant, latest: Instant) -> Result<Self, TimeError> {
        if earliest > latest {
            return Err(TimeError::Invalid("supported time order"));
        }
        latest.checked_seconds_since(earliest)?;
        Ok(Self { earliest, latest })
    }
    pub const fn at(instant: Instant) -> Self {
        Self {
            earliest: instant,
            latest: instant,
        }
    }
    pub const fn earliest(self) -> Instant {
        self.earliest
    }
    pub const fn latest(self) -> Instant {
        self.latest
    }
    pub fn available_by(self, cut: Instant) -> bool {
        self.latest <= cut
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum AvailabilityTime {
    Supported(SupportedTime),
    Unknown,
}
impl AvailabilityTime {
    pub const fn at(instant: Instant) -> Self {
        Self::Supported(SupportedTime::at(instant))
    }
    pub fn available_by(self, cut: Instant) -> bool {
        match self {
            Self::Supported(time) => time.available_by(cut),
            Self::Unknown => false,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum TimeSource {
    Gnss,
    Ntp,
    DeviceRtc,
    Filing,
    Manual,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct TimeEvidence {
    source: TimeSource,
    observed_at: Instant,
    offset_bound: u64,
    supported: SupportedTime,
}
impl TimeEvidence {
    pub fn new(
        source: TimeSource,
        observed_at: Instant,
        offset_bound: Option<u64>,
    ) -> Result<Self, TimeError> {
        let offset_bound = match (source, offset_bound) {
            (TimeSource::Manual, None) => 60,
            (_, Some(bound)) => bound,
            (_, None) => return Err(TimeError::Invalid("missing clock offset bound")),
        };
        let signed = i64::try_from(offset_bound).map_err(|_| TimeError::Overflow)?;
        let supported = SupportedTime::new(
            observed_at.checked_add_seconds(-signed)?,
            observed_at.checked_add_seconds(signed)?,
        )?;
        Ok(Self {
            source,
            observed_at,
            offset_bound,
            supported,
        })
    }
    pub const fn source(self) -> TimeSource {
        self.source
    }
    pub const fn observed_at(self) -> Instant {
        self.observed_at
    }
    pub const fn offset_bound(self) -> u64 {
        self.offset_bound
    }
    pub const fn supported(self) -> SupportedTime {
        self.supported
    }
}

/// All four clocks must be provided, including an explicit Unknown when
/// availability cannot be established.
///
/// ```compile_fail
/// use fpline_time::{QuadTemporalStamp, TimeInterval, SupportedTime, TimeEvidence};
/// fn missing_availability(p: TimeInterval, c: SupportedTime, r: TimeEvidence) {
///     let _ = QuadTemporalStamp::new(p, c, r);
/// }
/// ```
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct QuadTemporalStamp {
    physical_valid_time: TimeInterval,
    collection_time: SupportedTime,
    availability_time: AvailabilityTime,
    record_time: TimeEvidence,
}
impl QuadTemporalStamp {
    pub const fn new(
        physical_valid_time: TimeInterval,
        collection_time: SupportedTime,
        availability_time: AvailabilityTime,
        record_time: TimeEvidence,
    ) -> Self {
        Self {
            physical_valid_time,
            collection_time,
            availability_time,
            record_time,
        }
    }
    pub const fn physical_valid_time(self) -> TimeInterval {
        self.physical_valid_time
    }
    pub const fn collection_time(self) -> SupportedTime {
        self.collection_time
    }
    pub const fn availability_time(self) -> AvailabilityTime {
        self.availability_time
    }
    pub const fn record_time(self) -> TimeEvidence {
        self.record_time
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct LegalTime {
    act_time: SupportedTime,
    effective: TimeInterval,
    publication_time: AvailabilityTime,
    record_time: TimeEvidence,
}
impl LegalTime {
    /// Retroactive effective periods are valid: no ordering of effective.from
    /// relative to the act/publication clocks is inferred.
    pub const fn new(
        act_time: SupportedTime,
        effective: TimeInterval,
        publication_time: AvailabilityTime,
        record_time: TimeEvidence,
    ) -> Self {
        Self {
            act_time,
            effective,
            publication_time,
            record_time,
        }
    }
    pub const fn act_time(self) -> SupportedTime {
        self.act_time
    }
    pub const fn effective(self) -> TimeInterval {
        self.effective
    }
    pub const fn publication_time(self) -> AvailabilityTime {
        self.publication_time
    }
    pub const fn record_time(self) -> TimeEvidence {
        self.record_time
    }
}

/// Supplied by the owning authority-cut lookup, not inferred from wall time.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum CutMembership {
    Included,
    Excluded,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct DecisionTimeFilter {
    decided_at: Instant,
}
impl DecisionTimeFilter {
    pub const fn new(decided_at: Instant) -> Self {
        Self { decided_at }
    }
    pub const fn decided_at(self) -> Instant {
        self.decided_at
    }
    pub fn allows(self, stamp: &QuadTemporalStamp, membership: CutMembership) -> bool {
        membership == CutMembership::Included
            && stamp.availability_time.available_by(self.decided_at)
    }
    pub fn legal_visible(self, time: &LegalTime, membership: CutMembership) -> bool {
        membership == CutMembership::Included && time.publication_time.available_by(self.decided_at)
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct EffectiveTimeFilter {
    effective_at: Instant,
    known_at: DecisionTimeFilter,
}
impl EffectiveTimeFilter {
    pub const fn new(effective_at: Instant, known_at: Instant) -> Self {
        Self {
            effective_at,
            known_at: DecisionTimeFilter::new(known_at),
        }
    }
    pub fn allows(self, time: &LegalTime, membership: CutMembership) -> bool {
        self.known_at.legal_visible(time, membership) && time.effective.contains(self.effective_at)
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub struct ProductionMonth(Month);
impl ProductionMonth {
    pub const fn new(month: Month) -> Self {
        Self(month)
    }
    pub const fn month(self) -> Month {
        self.0
    }
}

/// A civil accounting interval with its governing rule, never a gas-day span.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AccountingPeriod {
    from: CivilDate,
    to_exclusive: CivilDate,
    rule: RuleId,
    source_digest: Digest,
}
impl AccountingPeriod {
    pub fn new(
        from: CivilDate,
        to_exclusive: CivilDate,
        rule: RuleId,
        source_digest: Digest,
    ) -> Result<Self, TimeError> {
        if from >= to_exclusive {
            return Err(TimeError::Invalid("accounting period order"));
        }
        Ok(Self {
            from,
            to_exclusive,
            rule,
            source_digest,
        })
    }
    pub const fn from(&self) -> CivilDate {
        self.from
    }
    pub const fn to_exclusive(&self) -> CivilDate {
        self.to_exclusive
    }
    pub fn rule(&self) -> &RuleId {
        &self.rule
    }
    pub const fn source_digest(&self) -> Digest {
        self.source_digest
    }
    pub fn civil_days(&self) -> i64 {
        self.to_exclusive.unix_days() - self.from.unix_days()
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum ClockDeclaration {
    Utc,
    Cct,
    Zone(String),
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ImportedTimestamp {
    clock: ClockDeclaration,
    local: LocalDateTime,
    instant: Instant,
    snapshot: Option<TzSnapshot>,
}
impl ImportedTimestamp {
    pub fn resolve(
        clock: Option<ClockDeclaration>,
        date: CivilDate,
        time: LocalTime,
        zones: &ZoneDatabase,
    ) -> Result<Self, TimeError> {
        let clock = clock.ok_or(TimeError::UndeclaredClock)?;
        let local = LocalDateTime::new(date, time);
        let (instant, snapshot) = match &clock {
            ClockDeclaration::Utc => (
                Instant::from_utc(date, time.hour(), time.minute(), time.second())?,
                None,
            ),
            ClockDeclaration::Cct => (
                zones.resolve("America/Chicago", local)?,
                Some(zones.snapshot().clone()),
            ),
            ClockDeclaration::Zone(zone) => {
                (zones.resolve(zone, local)?, Some(zones.snapshot().clone()))
            }
        };
        Ok(Self {
            clock,
            local,
            instant,
            snapshot,
        })
    }
    pub fn clock(&self) -> &ClockDeclaration {
        &self.clock
    }
    pub const fn local(&self) -> LocalDateTime {
        self.local
    }
    pub const fn instant(&self) -> Instant {
        self.instant
    }
    pub fn snapshot(&self) -> Option<&TzSnapshot> {
        self.snapshot.as_ref()
    }
}

/// The runtime supplies the TIME capability. This crate never implements a
/// system-clock provider or acquires a capability itself.
pub trait TimeCapability {
    fn read_time(&self) -> Result<TimeEvidence, TimeError>;
}

/// A clock is usable only with an explicitly supplied TIME provider.
///
/// ```compile_fail
/// use fpline_time::Clock;
/// let _ = Clock::now();
/// ```
pub struct Clock<'a, C: TimeCapability> {
    capability: &'a C,
}
impl<'a, C: TimeCapability> Clock<'a, C> {
    pub const fn new(capability: &'a C) -> Self {
        Self { capability }
    }
    pub fn now(&self) -> Result<TimeEvidence, TimeError> {
        self.capability.read_time()
    }
}

macro_rules! exact {
    ($($ty:ty),+ $(,)?) => { $(impl ClassifiedOutput for $ty { const OUTPUT_CLASS: OutputClass = OutputClass::Exact; })+ };
}
exact!(
    SupportedTime,
    AvailabilityTime,
    TimeSource,
    TimeEvidence,
    QuadTemporalStamp,
    LegalTime,
    CutMembership,
    DecisionTimeFilter,
    EffectiveTimeFilter,
    ProductionMonth,
    AccountingPeriod,
    ClockDeclaration,
    ImportedTimestamp
);
