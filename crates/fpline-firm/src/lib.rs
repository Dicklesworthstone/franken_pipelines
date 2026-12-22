//! BD-138. Dated evidence of commercial rights, separate from deliverability.
//!
//! The source owner admits concrete filing acts, rows and cuts. This kernel
//! has no I/O, clock, implicit authority lookup or model-based imputation.
//! Construction retains every row. Projection rechecks the complete grant.
#![forbid(unsafe_code)]
use fpline_claim::{
    DisclosureForm, DisclosureVenue, Existence, FilingAdmission, FilingFact, FilingFactId,
    FilingFactView, FilingForm, FilingPeriod, FilingRespondent, FilingVintage, GuardedOutput,
    Issuer, Label, LegalChange, LegalFact, LegalFactId, LegalFactSpec, LegalInstrument, LegalKind,
    LegalPayload, LegalStatus, LegalView, Projected, QueryCut, Recipient, RecordInputId,
    RecordProvenance, Restriction, ScopeId, SourceRestrictions, SourceSha256, ViewContext, guard,
};
use fpline_core::{
    ClauseId, ContractId, Digest, PointId, RuntimeId, WorldId, hash::hash, ids::SegmentId,
};
use fpline_formats::json::{Value as V, encode_sorted};
use fpline_time::{CivilDate, Instant, LegalTime, Month, TimeInterval};
use fpline_units::{Rational, TimeBasis, rational::parse_exact_decimal_rational};
use std::collections::{BTreeMap, BTreeSet};

pub mod algebra;
mod book;
mod calendar;
mod evidence;
mod joins;
pub mod ladder;
mod screen;
mod terms;
#[cfg(test)]
mod tests;
mod tranche;
pub use book::*;
pub use calendar::*;
pub use evidence::*;
pub use joins::*;
pub use screen::*;
pub use terms::*;
pub use tranche::*;

/// Reasons never embed a name, a quantity, the source token or the object id.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Error {
    Support,
    Oversubscribed,
    Supersession,
    Orphan,
    Basis,
    DayBoundary,
    Unavailable,
    OutsideEnvelope,
    Future,
    Vintage,
    Authority,
    Stale,
    Schema,
    World,
    Terms,
    Robots,
    Wall,
    Grant,
    Cease,
    Quarantine,
    KeyConflict,
    Replay,
    /// A release rate above the maximum where the cap applies.
    AboveCap,
    NotHighestBid,
    /// A biddable release awarded, or an exempt one left, without its posting.
    Unposted,
    /// The 28 days after a release that used the 31-day exemption.
    Hiatus,
    RofrRefused,
    RofrIneligible,
    SegmentationRefused,
    Withholding,
    Grammar,
    BeforeCertificate,
    BelowEpsq,
}
impl Error {
    pub const fn code(self) -> u16 {
        match self {
            Self::Support => 103,
            Self::Oversubscribed => 106,
            Self::Supersession => 108,
            Self::Orphan => 151,
            Self::Basis => 180,
            Self::DayBoundary => 186,
            Self::Unavailable => 201,
            Self::OutsideEnvelope => 203,
            Self::Future => 208,
            Self::Vintage => 221,
            Self::Authority => 222,
            Self::Stale => 241,
            Self::Schema => 242,
            Self::World => 305,
            Self::Terms => 340,
            Self::Robots => 341,
            Self::Wall => 342,
            Self::Grant => 344,
            Self::Cease => 347,
            Self::Quarantine => 483,
            Self::KeyConflict => 560,
            Self::Replay => 614,
            Self::AboveCap => 720,
            Self::NotHighestBid => 721,
            Self::Unposted => 722,
            Self::Hiatus => 723,
            Self::RofrRefused => 724,
            Self::RofrIneligible => 725,
            Self::SegmentationRefused => 726,
            Self::Withholding => 727,
            Self::Grammar => 729,
            Self::BeforeCertificate => 730,
            Self::BelowEpsq => 742,
        }
    }
}
impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "firm FPLINE-REF-{} ({self:?})", self.code())
    }
}
impl std::error::Error for Error {}
pub type Result<T> = std::result::Result<T, Error>;

fn object<const N: usize>(pairs: [(&str, V); N]) -> V {
    V::Object(pairs.into_iter().map(|(k, v)| (k.to_owned(), v)).collect())
}
fn bytes(v: &V) -> Result<Vec<u8>> {
    encode_sorted(v).map_err(|_| Error::Replay)
}
fn pin(v: &V) -> Result<Digest> {
    Ok(hash(&bytes(v)?))
}
fn text(s: impl ToString) -> V {
    V::string(s.to_string())
}
fn unknown() -> V {
    object([("state", text("unknown"))])
}
fn opt<T>(v: Option<T>, f: impl FnOnce(T) -> V) -> V {
    v.map_or_else(unknown, f)
}
fn id(s: &str) -> Result<ScopeId> {
    ScopeId::parse(s).map_err(|_| Error::Schema)
}
fn instant(v: Instant) -> V {
    V::Number(v.unix_seconds().to_string())
}
fn date_instant(d: CivilDate) -> Result<Instant> {
    Instant::from_utc(d, 0, 0, 0).map_err(|_| Error::Support)
}
fn nonzero(d: Digest) -> Result<()> {
    if d.as_bytes().iter().all(|v| *v == 0) {
        Err(Error::Replay)
    } else {
        Ok(())
    }
}
fn add_months(date: CivilDate, n: i64) -> Result<CivilDate> {
    let m = Month::new(date.year(), date.month())
        .and_then(|m| m.checked_add_months(n))
        .map_err(|_| Error::Support)?;
    (1..=date.day())
        .rev()
        .find_map(|d| CivilDate::new(m.year(), m.month(), d).ok())
        .ok_or(Error::Support)
}
fn period(start: CivilDate, end: CivilDate) -> Result<TimeInterval> {
    TimeInterval::new(date_instant(start)?, date_instant(end)?).map_err(|_| Error::Support)
}
fn decimal(s: &str) -> Result<Rational> {
    let (whole, fraction) = s.split_once('.').map_or((s, None), |(a, b)| (a, Some(b)));
    if s.len() > 64
        || whole.is_empty()
        || !whole.bytes().all(|c| c.is_ascii_digit())
        || fraction.is_some_and(|f| f.is_empty() || !f.bytes().all(|c| c.is_ascii_digit()))
    {
        return Err(Error::Support);
    }
    parse_exact_decimal_rational(s).map_err(|_| Error::Support)
}
fn number(r: Rational) -> V {
    object([
        ("numerator", text(r.numerator())),
        ("denominator", text(r.denominator())),
    ])
}
fn check_name(s: &str) -> Result<()> {
    if s.is_empty() || s.trim() != s || s.len() > 512 || s.chars().any(char::is_control) {
        Err(Error::Schema)
    } else {
        Ok(())
    }
}
fn cut_value(c: &QueryCut) -> V {
    object([
        ("anchor", text(c.anchor().as_str())),
        ("sequence", V::unsigned(c.sequence())),
        ("at", instant(c.at())),
    ])
}
fn check_cut(admitted: &QueryCut, requested: &QueryCut) -> Result<()> {
    if admitted.at() > requested.at() || admitted.sequence() > requested.sequence() {
        return Err(Error::Future);
    }
    if admitted.sequence() == requested.sequence() && admitted.anchor() != requested.anchor() {
        return Err(Error::Replay);
    }
    Ok(())
}
