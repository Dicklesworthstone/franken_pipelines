//! Synthetic M1 workpapers. No journal, posting authority or FA dependency.
#![forbid(unsafe_code)]

use fpline_claim::ScopeId;
use fpline_core::Digest;
use fpline_money::{Rational, RoundingMode, UsdMoney};
use fpline_time::Month;
use std::collections::BTreeSet;

pub mod accruals;
pub mod basis;
pub mod close;
pub mod metrics;
pub mod refund;
pub mod tax;
pub mod transport;
pub const BOOKS: &str = include_str!("../../../registries/books.toml");
pub const BASIS: &str = "ShadowUncertified";
pub const MAX_SLOTS: usize = 20;
pub type Result<T> = std::result::Result<T, Error>;

#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum Error {
    Invalid(&'static str),
    Arithmetic,
    UnnamedDefinition,
    MixedBasis,
    MetricGap,
    CapexClassMissing,
    EntryBudgetExceeded,
    UnreasonedBridge,
}
impl Error {
    pub fn code(self) -> Option<u16> {
        match self {
            Self::UnreasonedBridge => Some(514),
            Self::EntryBudgetExceeded => Some(516),
            Self::MetricGap => Some(520),
            Self::CapexClassMissing => Some(521),
            _ => None,
        }
    }
}
fn rate(bps: u16) -> Result<Rational> {
    if bps > 10000 {
        return Err(Error::Invalid("rate exceeds one"));
    }
    Rational::new(bps.into(), 10000).map_err(|_| Error::Arithmetic)
}
fn scale(cents: i128, fraction: Rational) -> Result<i128> {
    Rational::from_integer(cents)
        .checked_mul(fraction)
        .and_then(|r| r.round(RoundingMode::HalfEven))
        .map(|r| r.value)
        .map_err(|_| Error::Arithmetic)
}

/// Small, versioned registries deliberately accept only flat quoted strings.
fn entries(input: &'static str) -> impl Iterator<Item = Result<(&'static str, &'static str)>> {
    input
        .lines()
        .map(str::trim)
        .filter(|s| !s.is_empty() && !s.starts_with('#'))
        .map(|s| {
            let (k, v) = s.split_once(" = ").ok_or(Error::Invalid("registry line"))?;
            let value = v
                .strip_prefix('"')
                .and_then(|v| v.strip_suffix('"'))
                .filter(|v| !v.contains('"') && !v.is_empty())
                .ok_or(Error::Invalid("registry value"))?;
            Ok((k, value))
        })
}

#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct Book {
    pub id: &'static str,
    pub respondent: &'static str,
    pub entity: &'static str,
    pub system: &'static str,
    pub part: &'static str,
}

pub fn books() -> Result<Vec<Book>> {
    let mut ids = BTreeSet::new();
    let mut mappings = BTreeSet::new();
    let mut result = vec![];
    for row in entries(BOOKS) {
        let (id, v) = row?;
        let mut parts = v.split('|');
        let (Some(respondent), Some(entity), Some(system), Some("FERC"), Some(part), None) = (
            parts.next(),
            parts.next(),
            parts.next(),
            parts.next(),
            parts.next(),
            parts.next(),
        ) else {
            return Err(Error::Invalid("book mapping"));
        };
        if !id.starts_with("bk_")
            || !matches!(part, "201" | "352")
            || !ids.insert(id)
            || !mappings.insert((respondent, entity))
            || [id, respondent, entity, system]
                .iter()
                .any(|s| ScopeId::parse(s).is_err())
        {
            return Err(Error::Invalid("ambiguous book"));
        }
        result.push(Book {
            id,
            respondent,
            entity,
            system,
            part,
        });
    }
    Ok(result)
}

/// Source locators and approval refer to the same immutable input row.
/// Corrections name the digest of the workpaper being replaced.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct Workpaper {
    pub locator: ScopeId,
    pub policy: ScopeId,
    pub approval: ScopeId,
    pub ledger: Digest,
    pub book: Book,
    pub period: Month,
    pub source_digest: Digest,
    pub generation: u64,
    pub replaces: Option<Digest>,
}
impl Workpaper {
    fn check_identity(&self) -> Result<()> {
        let named = |id: &ScopeId, prefix| {
            id.as_str()
                .strip_prefix(prefix)
                .is_some_and(|s| !s.is_empty())
        };
        if !named(&self.locator, "wkp_")
            || !named(&self.policy, "pol_")
            || !books()?.contains(&self.book)
            || self.ledger.as_bytes() == &[0; 32]
            || self.source_digest.as_bytes() == &[0; 32]
            || (self.generation == 0) != self.replaces.is_none()
            || self
                .replaces
                .is_some_and(|r| r == self.source_digest || r.as_bytes() == &[0; 32])
        {
            return Err(Error::Invalid("workpaper identity"));
        }
        Ok(())
    }

    pub fn check(&self, previous: Option<&Workpaper>) -> Result<()> {
        self.check_identity()?;
        if let Some(old) = previous {
            old.check_identity()?;
        }
        match previous {
            None if self.generation == 0 && self.replaces.is_none() => Ok(()),
            Some(old)
                if old.period == self.period
                    && old.book == self.book
                    && old.generation.checked_add(1) == Some(self.generation)
                    && self.replaces == Some(old.source_digest)
                    && self.locator != old.locator
                    && self.ledger != old.ledger
                    && self.approval != old.approval
                    && self.source_digest != old.source_digest =>
            {
                Ok(())
            }
            _ => Err(Error::Invalid("stale workpaper or correction")),
        }
    }
}

pub fn check_budget(entries: usize) -> Result<()> {
    if entries > MAX_SLOTS {
        Err(Error::EntryBudgetExceeded)
    } else {
        Ok(())
    }
}

/// Require a named, exactly reconciling reason for each cross-basis difference.
pub fn reconcile(ferc: UsdMoney, gaap: UsdMoney, reasons: &[(ScopeId, UsdMoney)]) -> Result<()> {
    let mut seen = BTreeSet::new();
    let mut total = ferc.minor();
    for (name, adjustment) in reasons {
        if !seen.insert(name) {
            return Err(Error::UnreasonedBridge);
        }
        total = total
            .checked_add(adjustment.minor())
            .ok_or(Error::Arithmetic)?;
    }
    if total == gaap.minor() {
        Ok(())
    } else {
        Err(Error::UnreasonedBridge)
    }
}
