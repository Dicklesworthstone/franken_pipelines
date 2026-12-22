//! BD-326. D-11 current quarterly customer index. The parser does not
//! execute HTTP, admit rights, sum path quantities or infer a renewal.
//! The H/D/A/P/F field order follows FERC's May 2022 electronic filing
//! manual, pp. 6–11. The flat maps are explicitly versioned separately.
//! https://www.ferc.gov/sites/default/files/2022-05/Electronic%20Filing%20Instruction%20Manual_0.pdf
use fpline_claim::{ScopeId, SourceSha256};
use fpline_core::{
    Digest,
    hash::{hash, sha256_bytes},
};
use fpline_formats::json::{Value as V, encode_sorted};
use fpline_time::{CivilDate, Instant, TimeInterval};
use std::{
    collections::{BTreeMap, BTreeSet},
    ops::Range,
};

mod layout;
mod reported;
mod route;
mod rows;
pub use layout::{Column, Delimiter, FlatMap, Layout};
pub use reported::{Mode, ReportContext, Reported, ReportedIndex, ReportedView};
pub use route::{Access, Plan, Posting, retained_card, source_card};
pub use rows::{Index, Record, RecordType, parse};

pub const SOURCE: &str = "ebb.ioc";
pub const PARSER: &str = "ebb_ioc_tsv";
pub const VERSION: &str = "1";
pub const ROW_LIMIT: usize = 65_536;
const MAX_ROW_BYTES: usize = 4096; // exact FilingFact raw token bound

/// No publisher text, URL, CID or access material in diagnostics.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Error {
    Drift,
    OutOfScope,
    Stale,
    Future,
    Unavailable,
    Replay,
    NoAccess,
    Refused(u16),
}
impl Error {
    pub(crate) fn acquisition(self) -> crate::HarvestError {
        use crate::SourceRefusal::*;
        match self.code() {
            305 => WorldMismatch,
            341 => RobotsDisallowed,
            342 => AccessControlPresent,
            343 => RestrictedClass,
            344 => GrantConditionsExceeded,
            347 => CeaseActive,
            _ => TermsUnresolved,
        }
        .into()
    }
    pub const fn code(self) -> u16 {
        match self {
            Self::Drift | Self::OutOfScope => 242,
            Self::Stale => 241,
            Self::Future => 208,
            Self::Unavailable => 340,
            Self::Replay => 614,
            Self::NoAccess => 344,
            Self::Refused(n) => n,
        }
    }
}
impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "ebb.ioc FPLINE-REF-{} ({self:?})", self.code())
    }
}
impl std::error::Error for Error {}
type Result<T> = std::result::Result<T, Error>;

/// The CID is an independently supplied eCollection/PUDL identity. The
/// eTariff filer token is checked at the service boundary, never used to
/// manufacture this mapping. Quarter end is exclusive.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct IndexScope {
    cid: ScopeId,
    quarter: CivilDate,
    period: TimeInterval,
}
impl IndexScope {
    pub fn new(cid: &str, quarter: CivilDate) -> Result<Self> {
        if cid.len() != 7
            || !cid.starts_with('C')
            || !cid.as_bytes()[1..].iter().all(u8::is_ascii_digit)
            || quarter.day() != 1
            || !matches!(quarter.month(), 1 | 4 | 7 | 10)
        {
            return Err(Error::OutOfScope);
        }
        let (year, month) = if quarter.month() == 10 {
            (quarter.year().checked_add(1).ok_or(Error::OutOfScope)?, 1)
        } else {
            (quarter.year(), quarter.month() + 3)
        };
        let end = CivilDate::new(year, month, 1).map_err(|_| Error::OutOfScope)?;
        let utc = |d| Instant::from_utc(d, 0, 0, 0).map_err(|_| Error::OutOfScope);
        Ok(Self {
            cid: ScopeId::parse(cid).map_err(|_| Error::OutOfScope)?,
            quarter,
            period: TimeInterval::new(utc(quarter)?, utc(end)?).map_err(|_| Error::OutOfScope)?,
        })
    }
    pub fn cid(&self) -> &str {
        self.cid.as_str()
    }
    pub fn quarter(&self) -> CivilDate {
        self.quarter
    }
    pub fn period(&self) -> TimeInterval {
        self.period
    }
}

fn object<const N: usize>(fields: [(&str, V); N]) -> V {
    V::Object(fields.into_iter().map(|(k, v)| (k.to_owned(), v)).collect())
}
fn encoded(v: &V) -> Result<Vec<u8>> {
    encode_sorted(v).map_err(|_| Error::Drift)
}
fn sha(raw: &[u8]) -> Result<SourceSha256> {
    SourceSha256::parse_hex(&Digest::from_bytes(sha256_bytes(raw)).to_hex())
        .map_err(|_| Error::Replay)
}
fn date(s: &str) -> Result<CivilDate> {
    let b = s.as_bytes();
    if b.len() != 10 || !b.is_ascii() {
        return Err(Error::Drift);
    }
    if b[2] == b'/' && b[5] == b'/' {
        return format!("{}-{}-{}", &s[6..], &s[..2], &s[3..5])
            .parse()
            .map_err(|_| Error::Drift);
    }
    s.parse().map_err(|_| Error::Drift)
}
