//! KA-DATA-10. Offline, deterministic Historical OAC replay. The page contract
//! is an explicit owner export. Its digest authenticates those exact bytes, not
//! an unstated publisher schema, live permission, or operational admission.
use super::BACKFILL_LIMIT;
use crate::archive_monitor::valid_decision_ref;
use fpline_core::{
    Digest,
    hash::{Hasher, hash, sha256_bytes},
};
use fpline_formats::json::{self, Value};
use fpline_registry::open_queue::parse_iso_timestamp_unix_secs;
use fpline_time::CivilDate;
use std::collections::{BTreeMap, BTreeSet};

type Checked<T> = Result<T, &'static str>;
pub const PARSER: &str = "gtn.historical-oac.export/1";
pub const MAX_DAYS: i64 = 36_600;
pub const MAX_PAGES: usize = 65_536;
pub const MAX_ROWS: usize = 16_384;
pub const TSP: &str = "006912885";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExpectedDay {
    pub locations: BTreeSet<String>,
    pub cycles: BTreeSet<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Window {
    pub first: CivilDate,
    pub last: CivilDate,
}
impl Window {
    pub fn days(self) -> Checked<u64> {
        let days = self.last.unix_days() - self.first.unix_days() + 1;
        if !(1..=MAX_DAYS).contains(&days) {
            return Err("invalid archive interval");
        }
        Ok(days as u64)
    }
    pub fn contains(self, date: CivilDate) -> bool {
        self.first <= date && date <= self.last
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Capture {
    pub request: Digest,
    pub batch: Digest,
    pub window: Window,
    pub offset: u32,
    pub requested_at: i64,
    pub observed_at: i64,
    pub status: u16,
    pub admitted: bool,
    pub sha256: Digest,
    pub body: String,
}

/// The two clocks are recorded observations at the original anchor.
/// Replaying this declaration confers no power to harvest or re-admit.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct History {
    pub scope: Window,
    pub expected: BTreeMap<CivilDate, ExpectedDay>,
    pub at: i64,
    pub odr: String,
    pub valid_from: i64,
    pub revoked_at: Option<i64>,
    pub captures: Vec<Capture>,
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct Posting {
    pub gas_day: CivilDate,
    pub location: String,
    pub cycle: String,
    pub published: String,
}

/// Exact integer tokens in posted MMBtu. No assumed BTU basis, conversion,
/// netting or ability to return a schedule as a meter reading.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ReportedMmbtu(pub i64);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ScheduledMmbtu(pub i64);

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Reported {
    pub design: ReportedMmbtu,
    pub operating: ReportedMmbtu,
    pub oac: ReportedMmbtu,
    pub scheduled: ScheduledMmbtu,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LocatedPosting {
    pub values: Reported,
    pub sha256: Digest,
    /// Zero-based JSON array index under /rows, before any canonical sort.
    pub row: u32,
    pub observed_at: i64,
    pub request: Digest,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Availability {
    Served,
    Empty,
    Incomplete,
    Unknown,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Interval {
    pub window: Window,
    pub state: Availability,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PageGap {
    pub batch: Digest,
    pub window: Window,
    pub next_offset: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Probe {
    pub intervals: Vec<Interval>,
    pub first: Option<CivilDate>,
    pub last: Option<CivilDate>,
    /// Most recent receipt in a complete served batch, including verified
    /// retries. Original posting provenance still binds the earliest copy.
    pub last_success_at: Option<i64>,
    pub holes: Vec<CivilDate>,
    pub empty_hashes: BTreeMap<CivilDate, Digest>,
    pub gaps: Vec<PageGap>,
    pub facts: BTreeMap<Posting, LocatedPosting>,
    pub requests: u64,
    pub bytes: u64,
    pub denied_requests: u64,
    pub denied_admissions: u64,
    pub unsupported: u64,
    pub range_matches: u64,
    pub range_mismatches: u64,
    pub measured_days: u64,
    pub minimum_requests: u64,
    pub minimum_backfill_days: u64,
    pub checkpoint: Digest,
}

/// Distribution rights are independent of the publisher's minimum retention.
/// This planner can signal eligibility for review, never operational use.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CatalogueCoverage {
    Purchasable { catalogue: Digest },
    IndependentlyArchived { holder: Digest },
    Absent { evidence: Digest },
    Unknown,
}
pub fn catalogue_at(
    day: CivilDate,
    window: Window,
    claim: CatalogueCoverage,
) -> Checked<CatalogueCoverage> {
    window.days()?;
    match &claim {
        CatalogueCoverage::Purchasable { catalogue: d }
        | CatalogueCoverage::IndependentlyArchived { holder: d }
        | CatalogueCoverage::Absent { evidence: d }
            if !crate::nonzero(*d) =>
        {
            return Err("missing catalogue witness");
        }
        _ => {}
    }
    Ok(if window.contains(day) {
        claim
    } else {
        CatalogueCoverage::Unknown
    })
}

fn text<'a>(v: &'a Value, k: &str) -> Checked<&'a str> {
    if let Some(Value::String(s)) = v.get(k) {
        return Ok(s);
    }
    Err("missing OAC text field")
}
fn number(v: &Value, k: &str) -> Checked<i64> {
    if let Some(Value::Number(s)) = v.get(k)
        && let Ok(n) = s.parse::<i64>()
        && n.to_string() == *s
    {
        return Ok(n);
    }
    Err("expected exact integer token")
}
fn token(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 64
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.'))
}
type Facts = BTreeMap<Posting, LocatedPosting>;
fn parse_page(page: &Capture) -> Checked<(u32, Facts)> {
    let v = json::parse(page.body.as_bytes()).map_err(|_| "malformed OAC page")?;
    if !matches!(&v,Value::Object(fields) if fields.len()==3) || text(&v, "unit")? != "MMBtu" {
        return Err("expected OAC envelope with MMBtu units");
    }
    let total = u32::try_from(number(&v, "total")?).map_err(|_| "bad page total")?;
    let Some(Value::Array(rows)) = v.get("rows") else {
        return Err("expected page rows");
    };
    if rows.len() > MAX_ROWS
        || total as usize > MAX_ROWS
        || page.offset as u64 + rows.len() as u64 > total as u64
    {
        return Err("invalid page bounds");
    }
    let mut facts = Facts::new();
    for (index, row) in rows.iter().enumerate() {
        if !matches!(row,Value::Object(fields) if fields.len()==9) || text(row, "tsp")? != TSP {
            return Err("invalid GTN row or TSP");
        }
        let gas_day = text(row, "gas_day")?
            .parse()
            .map_err(|_| "invalid gas day")?;
        let location = text(row, "location")?;
        let cycle = text(row, "cycle")?;
        let published = text(row, "posted_at")?;
        if !page.window.contains(gas_day)
            || !token(location)
            || !token(cycle)
            || published.len() != 20
            || parse_iso_timestamp_unix_secs(published).map_err(|_| "invalid posting vintage")?
                > page.observed_at
        {
            return Err("row outside capture or invalid vintage");
        }
        let key = Posting {
            gas_day,
            location: location.into(),
            cycle: cycle.into(),
            published: published.into(),
        };
        let values = Reported {
            design: ReportedMmbtu(number(row, "design")?),
            operating: ReportedMmbtu(number(row, "operating")?),
            scheduled: ScheduledMmbtu(number(row, "scheduled")?),
            oac: ReportedMmbtu(number(row, "oac")?),
        };
        let fact = LocatedPosting {
            values,
            sha256: page.sha256,
            row: index as u32,
            observed_at: page.observed_at,
            request: page.request,
        };
        if facts.insert(key, fact).is_some() {
            return Err("duplicate page posting");
        }
    }
    Ok((total, facts))
}

#[derive(Default)]
struct Batch<'a> {
    pages: BTreeMap<u32, &'a Capture>,
    total: Option<u32>,
    facts: Facts,
    latest: Option<i64>,
}
impl<'a> Batch<'a> {
    fn add(&mut self, page: &'a Capture) -> Checked<()> {
        self.latest = self.latest.max(Some(page.observed_at));
        if let Some(old) = self.pages.insert(page.offset, page) {
            if old.body != page.body {
                return Err("conflicting page retry");
            }
            if (old.observed_at, old.request) < (page.observed_at, page.request) {
                self.pages.insert(page.offset, old);
            }
            return Ok(());
        }
        let (total, _) = parse_page(page)?;
        if self.total.replace(total).is_some_and(|n| n != total) {
            return Err("inconsistent page totals");
        }
        Ok(())
    }
    fn reconcile(&mut self) -> Checked<Option<u32>> {
        let mut cursor = 0;
        for (&offset, page) in &self.pages {
            if offset > cursor {
                return Ok(Some(cursor));
            }
            if offset < cursor {
                return Err("overlapping OAC pages");
            }
            let (_, facts) = parse_page(page)?;
            for (key, fact) in facts {
                if self.facts.insert(key, fact).is_some() {
                    return Err("duplicate posting across pages");
                }
                cursor += 1;
            }
        }
        Ok((self.total != Some(cursor)).then_some(cursor))
    }
}

fn shape_matches(facts: &Facts, expected: &ExpectedDay) -> bool {
    let mut seen = BTreeSet::new();
    facts.keys().all(|key| {
        expected.locations.contains(&key.location)
            && expected.cycles.contains(&key.cycle)
            && seen.insert((&key.location, &key.cycle))
    }) && seen.len() == expected.locations.len() * expected.cycles.len()
}

fn equal_union(first: &Facts, second: &Facts, range: &Facts) -> bool {
    first.len() + second.len() == range.len()
        && first
            .iter()
            .chain(second)
            .all(|(k, v)| range.get(k).is_some_and(|r| r.values == v.values))
}

fn update_day(h: &mut Hasher, day: CivilDate) {
    h.update(&day.unix_days().to_le_bytes());
}
fn update_text(h: &mut Hasher, text: &str) {
    h.update(hash(text.as_bytes()).as_bytes());
}

/// Rebuild a checkpoint from the immutable capture set. Delivery order and
/// repeated delivery of a request never affect facts, costs or the digest.
/// A retry with its own request identity costs one request even if bytes match.
pub fn replay_history(input: &History) -> Checked<Probe> {
    let days = input.scope.days()?;
    if input.at < 0
        || input.valid_from < 0
        || input.revoked_at.is_some_and(|t| t < input.valid_from)
        || input.scope.last.unix_days() > input.at.div_euclid(86400)
        || input.captures.len() > MAX_PAGES
        || input.expected.len() > days as usize
    {
        return Err("invalid archive scope or cut");
    }
    let mut h = Hasher::new();
    h.update(b"fpline.gtn.checkpoint/1\0");
    update_text(&mut h, PARSER);
    update_day(&mut h, input.scope.first);
    update_day(&mut h, input.scope.last);
    update_text(&mut h, &input.odr);
    for t in [input.at, input.valid_from, input.revoked_at.unwrap_or(-1)] {
        h.update(&t.to_le_bytes());
    }
    h.update(&(input.expected.len() as u64).to_le_bytes());
    for (day, shape) in &input.expected {
        if !input.scope.contains(*day)
            || shape.locations.is_empty()
            || shape.cycles.is_empty()
            || shape.locations.len().saturating_mul(shape.cycles.len()) > MAX_ROWS
        {
            return Err("invalid independent day shape");
        }
        update_day(&mut h, *day);
        for names in [&shape.locations, &shape.cycles] {
            h.update(&(names.len() as u64).to_le_bytes());
            for name in names {
                if !token(name) {
                    return Err("invalid location or cycle");
                }
                update_text(&mut h, name);
            }
        }
    }
    let mut distinct = BTreeMap::new();
    for page in &input.captures {
        if !crate::nonzero(page.request)
            || !crate::nonzero(page.batch)
            || page.window.days()? > 2
            || !input.scope.contains(page.window.first)
            || !input.scope.contains(page.window.last)
            || page.requested_at < 0
            || page.requested_at > page.observed_at
            || page.observed_at > input.at
            || page.body.len() > json::MAX_BYTES
            || !(100..=599).contains(&page.status)
            || sha256_bytes(page.body.as_bytes()) != *page.sha256.as_bytes()
        {
            return Err("invalid capture time, window, status or SHA-256");
        }
        if distinct
            .insert(page.request, page)
            .is_some_and(|old| old != page)
        {
            return Err("conflicting archive request identity");
        }
    }
    let requests = distinct.len() as u64;
    let mut bytes = 0;
    let mut denied_requests = 0;
    let mut denied_admissions = 0;
    let mut unsupported = 0;
    let mut batches: BTreeMap<Digest, (Window, Batch<'_>)> = BTreeMap::new();
    let mut incomplete = BTreeSet::new();
    let approved = |t: i64| {
        valid_decision_ref(&input.odr)
            && t >= input.valid_from
            && input.revoked_at.is_none_or(|r| t < r)
    };
    for page in distinct.into_values() {
        bytes += page.body.len() as u64;
        h.update(page.request.as_bytes());
        h.update(page.batch.as_bytes());
        update_day(&mut h, page.window.first);
        update_day(&mut h, page.window.last);
        h.update(&page.offset.to_le_bytes());
        h.update(&page.status.to_le_bytes());
        h.update(&page.requested_at.to_le_bytes());
        h.update(&page.observed_at.to_le_bytes());
        h.update(&[u8::from(page.admitted)]);
        h.update(page.sha256.as_bytes());
        if !approved(page.requested_at) {
            denied_requests += 1;
        }
        if !page.admitted || !approved(page.observed_at) || !approved(page.requested_at) {
            denied_admissions += 1;
            continue;
        }
        if page.status != 200 {
            // A 304 alone is not evidence that a previously validated page
            // covers this request. No implicit reuse of a cached response.
            unsupported += 1;
            if page.window.first == page.window.last {
                incomplete.insert(page.window.first);
            }
            continue;
        }
        let (w, b) = batches
            .entry(page.batch)
            .or_insert_with(|| (page.window, Batch::default()));
        if *w != page.window {
            return Err("batch reused for a different window");
        }
        b.add(page)?;
    }
    let mut singles = BTreeMap::<CivilDate, Facts>::new();
    let mut ranges = vec![];
    let mut empty_hashes = BTreeMap::new();
    let mut gaps = vec![];
    let mut range_mismatches = 0;
    let mut last_success_at = None;
    for (batch, (window, mut b)) in batches {
        let day = window.first;
        if let Some(next_offset) = b.reconcile()? {
            gaps.push(PageGap {
                batch,
                window,
                next_offset,
            });
            if day == window.last {
                incomplete.insert(day);
            } else {
                range_mismatches += 1;
            }
            continue;
        }
        if day != window.last {
            ranges.push((window, b.facts, b.latest));
            continue;
        }
        if b.facts.is_empty() {
            let page = b.pages.get(&0).ok_or("missing bounding empty page")?;
            empty_hashes.insert(day, page.sha256);
            continue;
        }
        if !input
            .expected
            .get(&day)
            .is_some_and(|s| shape_matches(&b.facts, s))
        {
            incomplete.insert(day);
            continue;
        }
        last_success_at = last_success_at.max(b.latest);
        let prior = singles.entry(day).or_default();
        for (key, fact) in b.facts {
            if let Some(old) = prior.get(&key) {
                if old.values != fact.values {
                    return Err("different quantities for the same posting vintage");
                }
                if (old.observed_at, old.request) <= (fact.observed_at, fact.request) {
                    continue;
                }
            }
            prior.insert(key, fact);
        }
    }
    let mut range_matches = 0;
    for (window, facts, latest) in ranges {
        match (singles.get(&window.first), singles.get(&window.last)) {
            (Some(first), Some(second)) if equal_union(first, second, &facts) => {
                range_matches += 1;
                last_success_at = last_success_at.max(latest);
            }
            _ => range_mismatches += 1,
        }
    }
    let first = singles.keys().next().copied();
    let last = singles.keys().next_back().copied();
    let mut intervals = Vec::<Interval>::new();
    let mut holes = vec![];
    for n in 0..days {
        let day = input
            .scope
            .first
            .checked_add_days(n as i64)
            .map_err(|_| "invalid day")?;
        let state = if singles.contains_key(&day) {
            Availability::Served
        } else if incomplete.contains(&day) {
            Availability::Incomplete
        } else if empty_hashes.contains_key(&day) {
            Availability::Empty
        } else {
            Availability::Unknown
        };
        if matches!(state, Availability::Empty | Availability::Incomplete)
            && first.is_some_and(|f| f < day)
            && last.is_some_and(|l| l > day)
        {
            holes.push(day);
        }
        if let Some(interval) = intervals.last_mut()
            && interval.state == state
        {
            interval.window.last = day;
        } else {
            intervals.push(Interval {
                window: Window {
                    first: day,
                    last: day,
                },
                state,
            });
        }
    }
    // A successful two-day comparison cannot establish 30-day support.
    let measured_days = if range_matches > 0
        && range_mismatches == 0
        && unsupported == 0
        && denied_admissions == 0
        && gaps.is_empty()
        && incomplete.is_empty()
    {
        2
    } else {
        1
    };
    let minimum_requests = days.div_ceil(measured_days);
    Ok(Probe {
        intervals,
        first,
        last,
        last_success_at,
        holes,
        empty_hashes,
        gaps,
        facts: singles.into_values().flatten().collect(),
        requests,
        bytes,
        denied_requests,
        denied_admissions,
        unsupported,
        range_matches,
        range_mismatches,
        measured_days,
        minimum_requests,
        minimum_backfill_days: minimum_requests.div_ceil(u64::from(BACKFILL_LIMIT)),
        checkpoint: h.finalize(),
    })
}
