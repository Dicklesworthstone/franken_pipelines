//! Deterministic civil, gas-day, commercial and evidence clocks (BD-016).
//!
//! All calendar calculations consume explicit, pinned data. Host wall time is
//! accessible only through a caller-supplied TIME capability; this crate never
//! reads a system clock or an ambient timezone. Syntax/digest checks do not imply
//! tariff, legal-edition, registry or independent-oracle qualification.
#![forbid(unsafe_code)]

pub mod business;
pub mod chicago;
mod civil;
mod error;
mod gasday;
mod stamp;
mod zone;

pub use civil::{
    CivilDate, Instant, IsoWeek, LocalDateTime, LocalTime, Month, TimeInterval, Weekday,
    is_leap_year,
};
pub use error::TimeError;
pub use gasday::{
    Bumping, CalendarEvidence, CalendarOrigin, Cycle, CycleMoment, CycleRegistry, CycleRule,
    CycleSchedule, GasDay, GasDayCalendar,
};
pub use stamp::{
    AccountingPeriod, AvailabilityTime, Clock, ClockDeclaration, CutMembership, DecisionTimeFilter,
    EffectiveTimeFilter, ImportedTimestamp, LegalTime, ProductionMonth, QuadTemporalStamp,
    SupportedTime, TimeCapability, TimeEvidence, TimeSource,
};
pub use zone::{TzSnapshot, ZoneDatabase, ZoneFile};
