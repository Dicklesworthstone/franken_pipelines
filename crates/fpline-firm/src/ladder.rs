//! BD-141. Contracted daily transport quantities at the grain of the
//! posted detail, grouped by the reported last service day. Point rows,
//! storage quantities and segment limits never enter this denominator.
//! Resolve the whole private edition through the owner before using it.
use super::*;
use fpline_units::rational::{RoundingMode, format_rational};

mod comparison;
mod ingest;
#[cfg(test)]
mod tests;

pub use comparison::{Disclosure, Explanation, ParentProvenance, ParentSelection};
pub use ingest::Builder;

const ZERO: Rational = Rational::from_integer(0);
fn sum(left: Rational, right: Rational) -> Result<Rational> {
    left.checked_add(right).map_err(|_| Error::Support)
}
fn ratio(left: Rational, right: Rational) -> Result<Rational> {
    left.checked_div(right).map_err(|_| Error::Support)
}
fn product(left: Rational, right: Rational) -> Result<Rational> {
    left.checked_mul(right).map_err(|_| Error::Support)
}
fn remaining(start: CivilDate, expiry: CivilDate) -> Result<Rational> {
    // B3 measures to the reported date, not the end-exclusive legal instant.
    let days = i128::from((expiry.unix_days() - start.unix_days()).max(0));
    Rational::new(days * 4, 1461).map_err(|_| Error::Support)
}
fn count(n: usize) -> V {
    V::Number(n.to_string())
}
fn indices(ids: &[usize]) -> V {
    V::Array(ids.iter().copied().map(count).collect())
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum RateBasis {
    Maximum,
    Discounted,
    Negotiated,
    NonNegotiated,
    Unknown,
}
impl RateBasis {
    fn name(self) -> &'static str {
        match self {
            Self::Maximum => "max_recourse",
            Self::Discounted => "discounted",
            Self::Negotiated => "negotiated",
            Self::NonNegotiated => "non_negotiated_unspecified",
            Self::Unknown => "unknown",
        }
    }
    fn negotiated(self) -> Option<bool> {
        match self {
            Self::Unknown => None,
            Self::Negotiated => Some(true),
            _ => Some(false),
        }
    }
    fn label(self) -> &'static str {
        match self {
            Self::Maximum => "maximum recourse",
            Self::Discounted => "discounted",
            Self::Negotiated => "negotiated",
            Self::NonNegotiated => "non-negotiated, unspecified basis",
            Self::Unknown => "unknown basis",
        }
    }
}

struct Path {
    contract: ContractId,
    expiry: CivilDate,
    amount: Rational,
    rate: RateBasis,
    affiliate: Option<bool>,
}
enum Outcome {
    Path(Path),
    Storage,
    MissingMdq,
    Rejected(Error),
}
struct Entry {
    right: Option<RuntimeId>,
    outcome: Outcome,
}
impl Entry {
    fn evidence(&self, ff: &FilingFactId) -> V {
        let (role, code) = match &self.outcome {
            Outcome::Path(_) => ("included", V::Null),
            Outcome::Storage => ("storage", V::Null),
            Outcome::MissingMdq => ("unknown_mdq", V::Null),
            Outcome::Rejected(Error::Orphan) => ("unknown_end", V::unsigned(151)),
            Outcome::Rejected(error) => ("rejected", V::unsigned(u64::from(error.code()))),
        };
        object([
            ("ff", text(ff)),
            (
                "cr",
                self.right.as_ref().map_or(V::Null, |r| text(r.as_str())),
            ),
            ("role", text(role)),
            ("refusal", code),
        ])
    }
}

struct Subtotal {
    mdq: Rational,
    citations: Vec<usize>,
}
impl Default for Subtotal {
    fn default() -> Self {
        Self {
            mdq: ZERO,
            citations: Vec::new(),
        }
    }
}
impl Subtotal {
    fn add(&mut self, i: usize, mdq: Rational) -> Result<()> {
        self.mdq = sum(self.mdq, mdq)?;
        self.citations.push(i);
        Ok(())
    }
}
#[derive(Default)]
struct Bucket {
    all: Subtotal,
    rates: BTreeMap<RateBasis, Subtotal>,
}
impl Bucket {
    fn add(&mut self, row: usize, rate: RateBasis, amount: Rational) -> Result<()> {
        self.all.add(row, amount)?;
        self.rates.entry(rate).or_default().add(row, amount)
    }

    fn value(&self, year: i32) -> V {
        let rates = self
            .rates
            .iter()
            .map(|(rate, part)| {
                object([
                    ("basis", text(rate.name())),
                    ("path_mdq", number(part.mdq)),
                    ("citations", indices(&part.citations)),
                ])
            })
            .collect();
        object([
            ("year", V::Number(year.to_string())),
            ("path_mdq", number(self.all.mdq)),
            ("citations", indices(&self.all.citations)),
            ("rates", V::Array(rates)),
        ])
    }
}

#[derive(Clone, Copy)]
struct Flags {
    yes: Rational,
    unknown: Rational,
}
impl Flags {
    const EMPTY: Self = Self {
        yes: ZERO,
        unknown: ZERO,
    };
    fn add(&mut self, flag: Option<bool>, mdq: Rational) -> Result<()> {
        match flag {
            Some(true) => self.yes = sum(self.yes, mdq)?,
            None => self.unknown = sum(self.unknown, mdq)?,
            Some(false) => (),
        }
        Ok(())
    }
    fn value(self, total: Rational) -> Result<V> {
        let share = if self.unknown == ZERO {
            number(ratio(self.yes, total)?)
        } else {
            V::Null
        };
        Ok(object([
            ("yes_path_mdq", number(self.yes)),
            ("unknown_path_mdq", number(self.unknown)),
            ("share", share),
        ]))
    }
    fn percent(self, total: Rational) -> Result<String> {
        if self.unknown != ZERO {
            return Ok(format!(
                "unknown ({} unclassified)",
                format_rational(self.unknown)
            ));
        }
        let share = ratio(self.yes, total)?;
        Ok(share
            .round_scaled(4, RoundingMode::HalfEven)
            .map(|n| format!("{}.{:02}%", n.value / 100, n.value % 100))
            .unwrap_or_else(|_| format_rational(share)))
    }
}

struct Totals {
    mdq: Rational,
    weighted_years: Rational,
    negotiated: Flags,
    affiliate: Flags,
}
impl Totals {
    fn new() -> Self {
        Self {
            mdq: ZERO,
            weighted_years: ZERO,
            negotiated: Flags::EMPTY,
            affiliate: Flags::EMPTY,
        }
    }
    fn add(
        &mut self,
        mdq: Rational,
        years: Rational,
        rate: RateBasis,
        affiliate: Option<bool>,
    ) -> Result<()> {
        if mdq.numerator() < 0 || years.numerator() < 0 {
            return Err(Error::Support);
        }
        self.mdq = sum(self.mdq, mdq)?;
        self.weighted_years = sum(self.weighted_years, product(mdq, years)?)?;
        self.negotiated.add(rate.negotiated(), mdq)?;
        self.affiliate.add(affiliate, mdq)
    }
    fn warcl(&self) -> Result<Rational> {
        if !self.mdq.is_positive() {
            return Err(Error::Unavailable);
        }
        ratio(self.weighted_years, self.mdq)
    }
}

/// A private derived view of one snapshot. No permission is carried forward
/// to a later read, export, scoring run or acquisition.
pub struct Ladder {
    scope: FilingScope,
    snapshot: Digest,
    source: SourceSha256,
    original: bool,
    complete: bool,
    path_mdq: Rational,
    unit: PostedUnit,
    rows: usize,
    warcl: Rational,
    breakdown: String,
    report: V,
}
impl Ladder {
    fn calculate(
        scope: FilingScope,
        snapshot: Digest,
        source: SourceSha256,
        vintage: &str,
        basis: (PostedUnit, ClauseId),
        entries: BTreeMap<FilingFactId, Entry>,
    ) -> Result<Self> {
        let mut totals = Totals::new();
        let mut buckets = BTreeMap::<i32, Bucket>::new();
        let mut contracts = BTreeSet::new();
        let mut evidence = Vec::with_capacity(entries.len());
        let mut included = Vec::new();
        let mut unknown_end = Vec::new();
        let mut complete = true;
        for (ff, entry) in entries {
            let i = evidence.len();
            evidence.push(entry.evidence(&ff));
            match entry.outcome {
                Outcome::Path(path) => {
                    let years = remaining(scope.quarter, path.expiry)?;
                    totals.add(path.amount, years, path.rate, path.affiliate)?;
                    buckets.entry(path.expiry.year()).or_default().add(
                        i,
                        path.rate,
                        path.amount,
                    )?;
                    contracts.insert(path.contract);
                    included.push(i);
                }
                Outcome::Storage => (),
                Outcome::Rejected(Error::Orphan) => {
                    unknown_end.push(i);
                    complete = false;
                }
                Outcome::MissingMdq | Outcome::Rejected(_) => complete = false,
            }
        }
        let warcl = totals.warcl()?;
        let mut breakdown = format!(
            "Contracts {} • {} negotiated • {} affiliate • Unknown end dates {}",
            contracts.len(),
            totals.negotiated.percent(totals.mdq)?,
            totals.affiliate.percent(totals.mdq)?,
            unknown_end.len(),
        );
        for (year, bucket) in &buckets {
            let rates = bucket
                .rates
                .iter()
                .map(|(rate, part)| format!("{} {}", format_rational(part.mdq), rate.label()))
                .collect::<Vec<_>>()
                .join(", ");
            breakdown.push_str(&format!(
                "\n{year}  {} {}/d  ({rates})",
                format_rational(bucket.all.mdq),
                basis.0.name()
            ));
        }
        let totals_value = object([
            ("citations", indices(&included)),
            ("contracts", count(contracts.len())),
            ("path_rows", count(included.len())),
            ("path_mdq", number(totals.mdq)),
            ("warcl_years", number(warcl)),
            ("negotiated", totals.negotiated.value(totals.mdq)?),
            ("affiliate", totals.affiliate.value(totals.mdq)?),
        ]);
        let by_expiry = buckets
            .iter()
            .map(|(&year, bucket)| bucket.value(year))
            .collect();
        let report = object([
            ("schema", text("fpline.firm-path-ladder/1")),
            ("grain", text("posted_transport_path_rows")),
            ("snapshot", text(snapshot)),
            ("system", text(scope.system.as_str())),
            ("cid", text(scope.entity())),
            ("as_of", text(scope.quarter)),
            ("vintage", text(vintage)),
            ("source_sha256", text(source.to_hex())),
            ("unit", text(format!("{}/d", basis.0.name()))),
            ("contract_day", text(basis.1.as_str())),
            ("day_count", text("Actual/365.25")),
            ("totals", totals_value),
            ("by_expiry", V::Array(by_expiry)),
            ("evidence", V::Array(evidence)),
            (
                "unknown_end",
                object([
                    ("count", count(unknown_end.len())),
                    ("citations", indices(&unknown_end)),
                ]),
            ),
            ("complete", V::Bool(complete)),
        ]);
        Ok(Self {
            scope,
            snapshot,
            source,
            original: vintage == "original",
            complete,
            path_mdq: totals.mdq,
            unit: basis.0,
            rows: included.len(),
            warcl,
            breakdown,
            report,
        })
    }
    pub fn source_sha256(&self) -> SourceSha256 {
        self.source
    }
    pub fn original(&self) -> bool {
        self.original
    }
    pub fn value(&self) -> &V {
        &self.report
    }

    /// G-CAP-LADDER requires a directed design filing and the same
    /// book edition. Summing path subtotals here would double-count
    /// repeated rows and include paths off the segment.
    pub fn screen_segment(
        &self,
        book: &Book,
        limit: &DesignLimit,
        cut: &QueryCut,
        vintage: Option<Vintage>,
        view: &ViewContext<'_>,
    ) -> Result<SegmentScreen> {
        let rights = book.selected(cut, vintage, view)?;
        let first = rights.values().next().ok_or(Error::Unavailable)?;
        let digest = book::snapshot_digest(
            &first.scope,
            &first.known,
            rights.values().map(|r| (&r.id, r.legal.id())),
        )?;
        if digest != self.snapshot {
            return Err(Error::Vintage);
        }
        let mut screen = book.screen(Measure::SegmentEntitlement, limit, cut, vintage, view)?;
        if !self.complete && screen.exceeds == Some(false) {
            screen.exceeds = None;
        }
        Ok(screen)
    }

    pub fn summary(&self, comparison: &V) -> String {
        let years = self
            .warcl
            .round_scaled(2, RoundingMode::HalfEven)
            .map(|n| format!("{}.{:02}", n.value / 100, n.value % 100))
            .unwrap_or_else(|_| format_rational(self.warcl));
        let state = match comparison.get("reason").and_then(V::as_str) {
            Some("entity_scope") => "undecidable, different entity coverage",
            Some("reporting_period") => "undecidable, different dates",
            Some("weighting") => "undecidable, different weighting",
            Some("incomplete_ladder") => "undecidable, incomplete ladder",
            Some("aligned") => "aligned",
            _ => "unavailable",
        };
        let coverage = if self.complete { "" } else { " (partial)" };
        format!(
            "{} on {}{coverage} • {} posted path rows • {} {}/d contracted path MDQ • {years} years weighted remaining term\n{}\nParent comparison {state}. Use --json for exact fractions and filing citations.",
            self.scope.entity(),
            self.scope.quarter,
            self.rows,
            format_rational(self.path_mdq),
            self.unit.name(),
            self.breakdown
        )
    }
}
