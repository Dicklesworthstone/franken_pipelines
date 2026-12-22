//! BD-139. The capacity-right algebra of plan section 16.3: entitlements on a
//! declared time basis, release trees, and pure operations that check rights
//! conservation before they return a new state.
//!
//! No operation reads a clock, a store or an unstated authority. A refused
//! operation returns no state, so the caller's state is unchanged. Quantities
//! are exact rationals; nothing here rounds.
use super::*;
use fpline_core::CalendarId;
use fpline_tariff::SourceIdentity;
use fpline_time::{Cycle, CycleSchedule, GasDay, GasDayCalendar, TimeError, ZoneDatabase};
use fpline_units::rational::cmp_rational;
use std::cmp::Ordering;

mod basis;
mod offer;
mod renewal;
mod steps;
mod tree;
pub use basis::*;
pub use offer::*;
pub use renewal::*;
pub use steps::*;
pub use tree::*;

/// An exact quantity, rate or fraction.
pub type Q = Rational;

fn less(a: Q, b: Q) -> bool {
    cmp_rational(a, b) == Ordering::Less
}
fn smaller(a: Q, b: Q) -> Q {
    if less(b, a) { b } else { a }
}
fn larger(a: Q, b: Q) -> Q {
    if less(a, b) { b } else { a }
}
fn plus(a: Q, b: Q) -> Result<Q> {
    a.checked_add(b).map_err(|_| Error::Support)
}
fn minus(a: Q, b: Q) -> Result<Q> {
    a.checked_sub(b).map_err(|_| Error::Support)
}
fn times(a: Q, b: Q) -> Result<Q> {
    a.checked_mul(b).map_err(|_| Error::Support)
}
fn ratio(a: Q, b: Q) -> Result<Q> {
    a.checked_div(b).map_err(|_| Error::Support)
}
fn whole(n: i64) -> Q {
    Q::from_integer(i128::from(n))
}
fn span(start: Instant, end: Instant) -> Result<TimeInterval> {
    TimeInterval::new(start, end).map_err(|_| Error::Support)
}
fn clock(e: TimeError) -> Error {
    match e {
        TimeError::GasDayBoundaryMismatch => Error::DayBoundary,
        TimeError::SnapshotMismatch => Error::Replay,
        _ => Error::Support,
    }
}
