//! The service owner's record clock, separate from source publication evidence.
//!
//! The default is the local wall clock with `TimeEvidence`'s conservative manual
//! bound. It is not an authenticated NTP/GNSS reading, a legal effective date or
//! an independent forecast receipt. Deployments and deterministic runners can
//! supply an explicitly admitted clock through `ServiceNode::open_with_clock`.

use fpline_time::{Instant, TimeEvidence, TimeSource};

/// Trusted service configuration, never a field supplied by an RPC caller.
pub trait RecordClock: Send {
    fn observe(&self) -> Result<TimeEvidence, String>;
}

#[derive(Clone, Copy, Debug, Default)]
pub struct SystemRecordClock;

impl RecordClock for SystemRecordClock {
    fn observe(&self) -> Result<TimeEvidence, String> {
        let seconds = crate::daemon::wall_clock_seconds()?;
        TimeEvidence::new(TimeSource::Manual, Instant::from_unix_seconds(seconds), None)
            .map_err(|error| format!("local record clock: {error}"))
    }
}
