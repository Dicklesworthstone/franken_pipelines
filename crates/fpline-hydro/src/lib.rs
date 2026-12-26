//! Linepack's gas hydraulics (§13): how pressure and flow settle in a pipeline network, and how they move through a day.
//!
//! [`Model::read`] takes a network written one item to a line. Then [`Model::steady`] finds where it settles,
//! [`Model::day`] runs it through its events, [`Model::capacity`] finds the most a place can take and what stops it taking
//! more, and [`Surge::read`] follows the pressure wave of a valve closing on a liquid line. [`Model::choose`] measures which
//! steps are the cheapest that work the day out accurately enough, and [`Model::daily_change`] how well a day's change in
//! stored gas is known when the inputs are only known roughly.
//!
//! The steady state and the day use the same equations: the steady state is the step with its storage and inertia terms
//! removed (INV-HYD-02). Everything is in SI units, and every public number names its unit. The numbers are a model's, not a
//! measurement's: nothing here has been calibrated against a named pipeline, so callers report them as [`EVIDENCE`]
//! (INV-HYD-05).
#![forbid(unsafe_code)]

mod capacity;
mod choice;
mod compressor;
mod friction;
mod gas;
mod linear;
mod moc;
mod model;
mod network;
mod run;
mod solve;
#[cfg(test)]
mod tests;
mod unsure;

pub use choice::{Accuracy, Choice, Way};
pub use model::{
    CapacityReport, DayReport, Event, Excursion, LinkReading, Low, Model, PlaceReading, Receipt, Snapshot, StationDay, Surge, SurgeReport,
};
pub use unsure::DailyChange;

/// The evidence class of every number this crate computes, until a named system passes GATE-HYD-CAL.
pub const EVIDENCE: &str = "ModelledUncalibrated";
/// Standard gravity, m/s².
pub(crate) const GRAVITY: f64 = 9.806_65;
/// The standard atmosphere, Pa. Every pressure here counts from a vacuum.
pub(crate) const AIR: f64 = 101_325.0;

/// Something that keeps a boundary from being met, named so that a caller can act on it.
#[derive(Clone, Debug, PartialEq)]
pub struct Binding {
    /// The place or element.
    pub at: String,
    /// What binds there.
    pub limit: String,
    /// The limit's value and the value the network manages, SI.
    pub(crate) wants: f64,
    pub(crate) gets: f64,
}

/// An element whose equations are still off by this share of the network's own pressure or flow.
#[derive(Clone, Debug, PartialEq)]
pub struct Gap {
    pub at: String,
    pub(crate) off: f64,
}

/// Why there is no answer. No variant carries a partly solved state (INV-HYD-10).
#[derive(Clone, Debug, PartialEq)]
pub enum Refused {
    /// The model itself is unusable: a line of the document, a size, a name or a connection.
    Model(String),
    /// Newton's method did not settle. The elements that are furthest off, worst first.
    NoSolution(Vec<Gap>),
    /// The equations as they stand leave one element's flow or pressure open, so Newton's method has no next step.
    Undecided(String),
    /// No steady state meets the boundary conditions.
    Infeasible(Vec<Binding>),
    /// The answer lies outside the range where these equations hold.
    OutsideValidity(String),
    /// A step longer than the method allows.
    StepTooLong(String),
    /// A station kept switching between two limits within one step.
    Chatter { station: String },
    /// The output needs evidence there isn't: an event path nobody has validated, or a run fine enough to judge by.
    Unvalidated(String),
    /// A command would take a place above its operating limit.
    AboveLimit(Binding),
}

impl Refused {
    /// The code in `registries/refusals.toml`. A bad model is a usage error and has none.
    #[must_use]
    pub fn code(&self) -> Option<u16> {
        match self {
            Self::Model(_) => None,
            Self::NoSolution(_) | Self::Undecided(_) => Some(130),
            Self::Infeasible(_) => Some(131),
            Self::OutsideValidity(_) => Some(132),
            Self::StepTooLong(_) => Some(133),
            Self::Chatter { .. } => Some(134),
            Self::Unvalidated(_) => Some(230),
            Self::AboveLimit(_) => Some(490),
        }
    }
}

impl std::fmt::Display for Refused {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Model(why) | Self::Undecided(why) | Self::OutsideValidity(why) | Self::StepTooLong(why) | Self::Unvalidated(why) => f.write_str(why),
            Self::NoSolution(worst) => {
                f.write_str("the solver did not settle")?;
                worst.iter().try_for_each(|g| write!(f, "; {} is off by {:.1e}", g.at, g.off))
            }
            Self::Infeasible(all) => {
                f.write_str("no steady flow meets these conditions")?;
                all.iter().try_for_each(|b| write!(f, "; {} at {} needs {}, and gets {}", b.limit, b.at, b.wants, b.gets))
            }
            Self::Chatter { station } => write!(f, "station {station} kept switching between its limits"),
            Self::AboveLimit(b) => write!(f, "{} at {} is {}, above its limit of {}", b.limit, b.at, b.gets, b.wants),
        }
    }
}

impl std::error::Error for Refused {}

/// Transcendentals from the pinned software library. Outside their domain they give NaN, which every solve checks for.
pub(crate) mod math {
    use fpline_core::det;

    pub(crate) fn pow(base: f64, exponent: f64) -> f64 {
        det::pow(base, exponent).unwrap_or(f64::NAN)
    }
    pub(crate) fn ln(value: f64) -> f64 {
        det::ln(value).unwrap_or(f64::NAN)
    }
}
