#![forbid(unsafe_code)]

//! BD-265: `xtask oracle-pack check time` checks the temporal oracle pack in `fixtures/oracles/time`.
//!
//! It reads only the pack and the runner roster. It uses no fpline crate, so the clock that GATE-CORE-09 and
//! KA-SUB-04 test cannot vouch for its own oracle.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use crate::check_roster::{self, Roster};
use crate::hash::{blake3, sha256};
use crate::json::escape_str;
use crate::toml_lite::{self, Value};

type Files = BTreeMap<String, Vec<u8>>;
type Table = BTreeMap<String, Value>;

const MANIFEST: &str = "manifest.toml";
const CYCLES: &str = "cycles_oracle.toml";
const CAPTURES: &str = "captures.toml";
const GENERATION: &str = "generation.toml";
const REVIEW: &str = "review.toml";
const CIVIL: &str = "civil_1900_2200.csv";
const GAS_DAYS: &str = "chicago_gasdays_2026_2030.csv";

const ORDER: &str = "order-809";
const SOURCES: [&str; 4] = [ORDER, "tariff-shoshone", "tariff-alliance", "tariff-viking"];
const FIELDS: [&str; 5] = [
    "nominations_leave_control",
    "confirmations",
    "scheduled_quantities",
    "flow_starts",
    "it_bumping",
];

/// Cycle code, heading in the source, and the five values of plan §9.3 in `FIELDS` order.
const PLAN_9_3: [(&str, &str, [&str; 5]); 5] = [
    (
        "TIM",
        "Timely",
        ["D-1 13:00", "D-1 16:30", "D-1 17:00", "D 09:00", "none"],
    ),
    (
        "EVE",
        "Evening",
        ["D-1 18:00", "D-1 20:30", "D-1 21:00", "D 09:00", "yes"],
    ),
    (
        "ID1",
        "Intraday 1",
        ["D 10:00", "D 12:30", "D 13:00", "D 14:00", "yes_with_epsq"],
    ),
    (
        "ID2",
        "Intraday 2",
        ["D 14:30", "D 17:00", "D 17:30", "D 18:00", "yes_with_epsq"],
    ),
    (
        "ID3",
        "Intraday 3",
        ["D 19:00", "D 21:30", "D 22:00", "D 22:00", "prohibited"],
    ),
];

/// The only hosts a capture may name. No pipeline's own site is among them (D-13, OPEN-010).
const HOSTS: [&str; 4] = [
    "www.federalregister.gov",
    "etariff.ferc.gov",
    "data.iana.org",
    "salsa.debian.org",
];
const MAX_REQUESTS: i64 = 2;

/// Known-answer ids each expected-answer file serves.
const SERVES: [(&str, &[&str]); 3] = [
    (CYCLES, &["KA-CORE-01"]),
    (GAS_DAYS, &["KA-CORE-02", "KA-SUB-04"]),
    (CIVIL, &["KA-SUB-04"]),
];

#[derive(Clone, Debug, Eq, Ord, PartialEq, PartialOrd)]
struct Finding {
    check: &'static str,
    detail: String,
}

#[derive(Default)]
struct Report(Vec<Finding>);

impl Report {
    fn add(&mut self, check: &'static str, detail: impl Into<String>) {
        self.0.push(Finding {
            check,
            detail: detail.into(),
        });
    }
}

fn text<'a>(table: &'a Table, key: &str) -> &'a str {
    table.get(key).and_then(Value::as_str).unwrap_or("")
}

fn rows<'a>(table: &'a Table, key: &str) -> Vec<&'a Table> {
    table
        .get(key)
        .and_then(Value::as_array)
        .unwrap_or(&[])
        .iter()
        .filter_map(Value::as_table)
        .collect()
}

fn load_toml(files: &Files, name: &str, report: &mut Report) -> Table {
    let parsed = files
        .get(name)
        .ok_or_else(|| "file is missing".to_owned())
        .and_then(|raw| std::str::from_utf8(raw).map_err(|e| e.to_string()))
        .and_then(toml_lite::parse);
    match parsed {
        Ok(doc) if doc.root.get("schema").and_then(Value::as_i64) == Some(1) => doc.root,
        Ok(_) => {
            report.add("unreadable", format!("{name}: schema must be 1"));
            Table::new()
        }
        Err(error) => {
            report.add("unreadable", format!("{name}: {error}"));
            Table::new()
        }
    }
}

fn check_manifest(files: &Files, manifest: &Table, report: &mut Report) {
    let mut pinned = BTreeSet::new();
    for row in rows(manifest, "file") {
        let path = text(row, "path");
        if !pinned.insert(path) {
            report.add("manifest", format!("{path} is listed twice"));
        }
        let Some(raw) = files.get(path) else {
            report.add("manifest", format!("{path} is pinned but not in the pack"));
            continue;
        };
        if text(row, "sha256") != sha256::hex_digest(raw)
            || text(row, "blake3") != blake3::hex_digest(raw)
        {
            report.add("digest", format!("{path} differs from its pinned digests"));
        }
        let serves: Vec<_> = row
            .get("serves")
            .and_then(Value::as_array)
            .unwrap_or(&[])
            .iter()
            .filter_map(Value::as_str)
            .collect();
        let expected = SERVES
            .iter()
            .find(|(name, _)| *name == path)
            .map_or(&[][..], |(_, ids)| ids);
        if serves != expected {
            report.add("manifest", format!("{path} must serve {expected:?}"));
        }
    }
    for path in files
        .keys()
        .filter(|path| *path != MANIFEST && !pinned.contains(path.as_str()))
    {
        report.add("manifest", format!("{path} is in the pack but not pinned"));
    }
}

fn check_captures<'a>(
    files: &Files,
    captures: &'a Table,
    report: &mut Report,
) -> BTreeMap<&'a str, &'a Table> {
    let mut by_id = BTreeMap::new();
    for row in rows(captures, "capture") {
        let id = text(row, "id");
        if id.is_empty() || by_id.insert(id, row).is_some() {
            report.add(
                "capture_id",
                format!("capture id {id:?} is empty or repeated"),
            );
        }
        let url = text(row, "url");
        let host = url
            .strip_prefix("https://")
            .and_then(|rest| rest.split('/').next())
            .unwrap_or("");
        if !HOSTS.contains(&host) {
            report.add(
                "capture_host",
                format!("{id}: {url} is not on an admitted host"),
            );
        }
        let query = url
            .split_once('?')
            .map_or("", |(_, query)| query)
            .to_ascii_lowercase();
        if query.contains("key=") || query.contains("token=") || url.contains('@') {
            report.add(
                "capture_key",
                format!("{id}: the address carries a credential"),
            );
        }
        if row.get("http_status").and_then(Value::as_i64) != Some(200) {
            report.add(
                "capture_status",
                format!("{id}: no 200 response is recorded"),
            );
        }
        if !row
            .get("requests")
            .and_then(Value::as_i64)
            .is_some_and(|n| (1..=MAX_REQUESTS).contains(&n))
        {
            report.add(
                "capture_budget",
                format!("{id}: requests must be 1 to {MAX_REQUESTS}"),
            );
        }
        if ["fetched_at", "title"]
            .iter()
            .any(|key| text(row, key).is_empty())
        {
            report.add(
                "capture_receipt",
                format!("{id}: the title or fetch time is missing"),
            );
        }
        if ["terms", "terms_url", "terms_read_at"]
            .iter()
            .any(|key| text(row, key).is_empty())
        {
            report.add(
                "capture_terms",
                format!("{id}: no terms reading is recorded"),
            );
        }
        match files.get(text(row, "file")) {
            Some(raw)
                if text(row, "sha256") == sha256::hex_digest(raw)
                    && row.get("bytes").and_then(Value::as_i64)
                        == i64::try_from(raw.len()).ok() => {}
            Some(_) => report.add(
                "source_digest",
                format!("{id}: the file is not the bytes that were captured"),
            ),
            None => report.add(
                "source_digest",
                format!("{id}: the captured file is missing"),
            ),
        }
        let (by, reviewer) = (text(row, "captured_by"), text(row, "reviewer"));
        if by.is_empty() || reviewer.is_empty() {
            report.add(
                "capture_unreviewed",
                format!("{id}: no reviewer has accepted this capture"),
            );
        } else if by == reviewer {
            report.add(
                "capture_self_review",
                format!("{id}: {by} both captured and reviewed it"),
            );
        }
    }
    for id in SOURCES.iter().filter(|id| !by_id.contains_key(*id)) {
        let why = rows(captures, "uncaptured")
            .into_iter()
            .find(|row| text(row, "id") == *id);
        let why = why.map_or("no record", |row| text(row, "reason"));
        report.add("capture_missing", format!("{id}: not captured ({why})"));
    }
    by_id
}

/// Strip tags, join whitespace and decode nothing else. The captured text uses no entity in the cells read here.
fn plain(raw: &[u8]) -> Option<String> {
    let mut out = String::new();
    let mut in_tag = false;
    for c in std::str::from_utf8(raw).ok()?.chars() {
        match c {
            '<' => in_tag = true,
            '>' => in_tag = false,
            c if !in_tag => out.push(c),
            _ => {}
        }
    }
    Some(out.split_whitespace().collect::<Vec<_>>().join(" "))
}

/// The cells of each row of a GPO table fragment.
fn gpo_rows(raw: &[u8]) -> Option<Vec<Vec<String>>> {
    let source = std::str::from_utf8(raw).ok()?;
    let mut out = Vec::new();
    for row in source.split("<ROW>").skip(1) {
        let row = row.split_once("</ROW>")?.0;
        let mut cells = Vec::new();
        for cell in row.split("<ENT").skip(1) {
            let (attributes, rest) = cell.split_once('>')?;
            cells.push(if attributes.ends_with('/') {
                String::new()
            } else {
                plain(rest.split_once("</ENT>")?.0.as_bytes())?
            });
        }
        out.push(cells);
    }
    Some(out)
}

/// "2:30 PM" or "2:30 p.m." as "14:30".
fn clock(cell: &str) -> Option<String> {
    let (time, half) = cell.split_once(' ')?;
    let (hour, minute) = time.split_once(':')?;
    let (hour, minute): (u32, u32) = (hour.parse().ok()?, minute.parse().ok()?);
    if !(1..=12).contains(&hour) || minute > 59 {
        return None;
    }
    let half: String = half
        .chars()
        .filter(char::is_ascii_alphabetic)
        .collect::<String>()
        .to_ascii_lowercase();
    let hour = match half.as_str() {
        "am" => hour % 12,
        "pm" => hour % 12 + 12,
        _ => return None,
    };
    Some(format!("{hour:02}:{minute:02}"))
}

fn bumping(quoted: &str) -> Option<&'static str> {
    let quoted = quoted.to_ascii_lowercase();
    if quoted.contains("no bump") || quoted.contains("bumping is not allowed") {
        Some("prohibited")
    } else if quoted.contains("bumpable")
        || quoted.contains("bumping of interruptible service is permitted")
    {
        Some("yes")
    } else if quoted.ends_with("n/a.") {
        Some("none")
    } else {
        None
    }
}

/// Read one cycle's values, in `FIELDS` order, out of the quoted span. The last cell of a row is the revised
/// standard; a two-cell row states one value that the revision left alone.
fn read_gpo_cycle(span: &[u8], heading: &str) -> Result<[Option<String>; 5], String> {
    let table = gpo_rows(span).ok_or("the span is not a run of whole table rows")?;
    let Some((head, body)) = table.split_first() else {
        return Err("the span is empty".to_owned());
    };
    if head.len() != 1 || head[0].trim_end_matches(':') != heading {
        return Err(format!("the span does not open with the {heading} heading"));
    }
    let mut out: [Option<String>; 5] = Default::default();
    let mut day_ahead = false;
    for cells in body {
        let (Some(label), Some(value)) = (cells.first(), cells.last()) else {
            return Err("the span holds an empty row".to_owned());
        };
        let slot = if label.ends_with("Nomination Deadline") {
            day_ahead = label.contains("Day-Ahead");
            0
        } else if label == "Confirmations" {
            1
        } else if label == "Schedule Issued" {
            2
        } else if label == "Start of Gas Flow" {
            3
        } else if label == "IT Bump Rights" {
            4
        } else {
            return Err(format!("the span holds an unknown row {label:?}"));
        };
        if cells.len() != 3 && !(slot == 3 && cells.len() == 2) {
            return Err(format!("row {label:?} has {} cells", cells.len()));
        }
        let read = if slot == 4 {
            bumping(value).map(str::to_owned)
        } else {
            let day = if day_ahead && slot != 3 { "D-1" } else { "D" };
            clock(value).map(|time| format!("{day} {time}"))
        };
        if read.is_none() || out[slot].replace(read.unwrap_or_default()).is_some() {
            return Err(format!(
                "row {label:?} is repeated or its value {value:?} cannot be read"
            ));
        }
    }
    Ok(out)
}

/// Return the bytes at `key` in the capture, if they match the row's pinned digest.
fn quoted<'a>(raw: &'a [u8], row: &Table, key: &str, digest: &str) -> Option<&'a [u8]> {
    let [start, end] = row.get(key)?.as_array()? else {
        return None;
    };
    let range = usize::try_from(start.as_i64()?).ok()?..usize::try_from(end.as_i64()?).ok()?;
    raw.get(range)
        .filter(|span| !span.is_empty() && sha256::hex_digest(span) == text(row, digest))
}

fn check_cycles(
    files: &Files,
    captures: &BTreeMap<&str, &Table>,
    cycles: &Table,
    review: &Table,
    report: &mut Report,
) {
    let mut seen: BTreeMap<(&str, &str), [&str; 5]> = BTreeMap::new();
    if text(cycles, "zone") != "America/Chicago" {
        report.add("cycle_zone", "cycle times must be in America/Chicago");
    }
    for row in rows(cycles, "row") {
        let (source, cycle) = (text(row, "source_id"), text(row, "cycle"));
        let name = format!("{source} {cycle}");
        let Some((_, heading, _)) = PLAN_9_3.iter().find(|(code, ..)| *code == cycle) else {
            report.add("cycle_rows_complete", format!("{name}: unknown cycle"));
            continue;
        };
        let values = FIELDS.map(|field| text(row, field));
        if !SOURCES.contains(&source) || seen.insert((source, cycle), values).is_some() {
            report.add(
                "cycle_rows_complete",
                format!("{name}: unknown source or repeated row"),
            );
            continue;
        }
        if !["none", "yes", "yes_with_epsq", "prohibited"].contains(&values[4]) {
            report.add(
                "bumping_enum",
                format!("{name}: unknown bumping value {:?}", values[4]),
            );
        }
        if text(row, "locator").is_empty() {
            report.add("span_hash_matches", format!("{name}: no locator"));
        }
        let Some(capture) = captures.get(source) else {
            report.add(
                "span_hash_matches",
                format!("{name}: its source was not captured"),
            );
            continue;
        };
        let raw = files
            .get(text(capture, "file"))
            .map_or(&[][..], Vec::as_slice);
        let Some(span) = quoted(raw, row, "span", "span_sha256") else {
            report.add(
                "span_hash_matches",
                format!("{name}: the quoted span is not in the captured bytes"),
            );
            continue;
        };
        if text(capture, "reader") != "gpo-table" {
            report.add(
                "value_in_span",
                format!("{name}: no reader for {:?}", text(capture, "reader")),
            );
            continue;
        }
        let mut read = match read_gpo_cycle(span, heading) {
            Ok(read) => read,
            Err(error) => {
                report.add("value_in_span", format!("{name}: {error}"));
                continue;
            }
        };
        if read[4].is_none() {
            // The row's span does not state bumping, so the cell quotes another passage that names the cycle.
            match quoted(raw, row, "it_bumping_span", "it_bumping_sha256").and_then(plain) {
                Some(passage)
                    if passage.contains(heading) && !text(row, "it_bumping_locator").is_empty() =>
                {
                    read[4] = bumping(&passage).map(str::to_owned);
                }
                _ => report.add(
                    "span_hash_matches",
                    format!("{name}: no passage states it_bumping"),
                ),
            }
        }
        for ((field, value), read) in FIELDS.iter().zip(values).zip(&read) {
            if read.as_deref() != Some(value) {
                let read = read.as_deref().unwrap_or("nothing readable");
                report.add(
                    "value_in_span",
                    format!("{name} {field}: pack says {value}, the quoted text says {read}"),
                );
            }
        }
    }
    for source in SOURCES {
        let missing: Vec<_> = PLAN_9_3
            .iter()
            .map(|(code, ..)| *code)
            .filter(|code| !seen.contains_key(&(source, *code)))
            .collect();
        if !missing.is_empty() {
            report.add(
                "cycle_rows_complete",
                format!("{source}: no row for {}", missing.join(", ")),
            );
        }
    }
    check_plan_answers(&seen, review, report);
    check_differences(&seen, cycles, report);
}

/// Order No. 809's rows must equal plan §9.3, unless someone other than the transcriber has ruled on the cell.
fn check_plan_answers(
    seen: &BTreeMap<(&str, &str), [&str; 5]>,
    review: &Table,
    report: &mut Report,
) {
    for (code, _, plan) in &PLAN_9_3 {
        let Some(values) = seen.get(&(ORDER, *code)) else {
            continue;
        };
        for ((field, value), plan) in FIELDS.iter().zip(values).zip(plan) {
            let ruled = rows(review, "disputed").into_iter().any(|row| {
                text(row, "source_id") == ORDER
                    && text(row, "cycle") == *code
                    && text(row, "field") == *field
                    && text(row, "pack_value") == *value
                    && text(row, "plan_value") == *plan
                    && !text(row, "ruling").is_empty()
                    && !["", text(review, "transcriber")].contains(&text(row, "ruled_by"))
            });
            if value != plan && !ruled {
                report.add(
                    "plan_answer",
                    format!("{code} {field}: the order gives {value}, plan 9.3 gives {plan}"),
                );
            }
        }
    }
}

/// Every cell where a tariff differs from Order No. 809 must be listed, and nothing else may be.
fn check_differences(
    seen: &BTreeMap<(&str, &str), [&str; 5]>,
    cycles: &Table,
    report: &mut Report,
) {
    let mut actual = BTreeSet::new();
    for ((source, cycle), values) in seen.iter().filter(|((source, _), _)| *source != ORDER) {
        let Some(order) = seen.get(&(ORDER, *cycle)) else {
            continue;
        };
        for ((field, tariff), order) in FIELDS.iter().zip(values).zip(order) {
            if tariff != order {
                actual.insert([*source, *cycle, *field, *order, *tariff]);
            }
        }
    }
    let listed: BTreeSet<_> = rows(cycles, "difference")
        .into_iter()
        .map(|row| ["source_id", "cycle", "field", "order_809", "tariff"].map(|key| text(row, key)))
        .collect();
    for cell in actual.symmetric_difference(&listed) {
        let state = if listed.contains(cell) {
            "is listed but is not one"
        } else {
            "is not listed"
        };
        report.add(
            "difference",
            format!(
                "{}: this difference from Order No. 809 {state}",
                cell.join(" ")
            ),
        );
    }
}

const fn leap(year: i64) -> bool {
    year % 4 == 0 && (year % 100 != 0 || year % 400 == 0)
}

const fn month_days(year: i64, month: i64) -> i64 {
    match month {
        2 if leap(year) => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    }
}

const fn year_days(year: i64) -> i64 {
    if leap(year) { 366 } else { 365 }
}

/// One expected civil row, without its offset.
struct Civil {
    year: i64,
    month: i64,
    day: i64,
    weekday: i64,
    unix_day: i64,
    line: String,
}

/// Every date from 1900-01-01 to 2200-12-31, counted forward one day at a time.
fn civil_days() -> Vec<Civil> {
    let mut out = Vec::with_capacity(109_938);
    let (mut unix_day, mut weekday) = (-25_567, 1); // 1900-01-01 was a Monday.
    for year in 1900..=2200 {
        let mut ordinal = 0;
        for month in 1..=12 {
            for day in 1..=month_days(year, month) {
                ordinal += 1;
                // An ISO week belongs to the year that holds its Thursday.
                let thursday = ordinal + 4 - weekday;
                let (iso_year, thursday) = if thursday < 1 {
                    (year - 1, thursday + year_days(year - 1))
                } else if thursday > year_days(year) {
                    (year + 1, thursday - year_days(year))
                } else {
                    (year, thursday)
                };
                let week = (thursday - 1) / 7 + 1;
                let line = format!(
                    "{year:04}-{month:02}-{day:02},{unix_day},{iso_year},{week},{weekday},"
                );
                out.push(Civil {
                    year,
                    month,
                    day,
                    weekday,
                    unix_day,
                    line,
                });
                unix_day += 1;
                weekday = weekday % 7 + 1;
            }
        }
    }
    out
}

fn check_tables(files: &Files, report: &mut Report) {
    let lines = |name: &str| {
        files
            .get(name)
            .and_then(|raw| std::str::from_utf8(raw).ok())
            .unwrap_or("")
    };
    let days = civil_days();
    let mut civil = lines(CIVIL).lines();
    if civil.next() != Some("date,unix_day,iso_year,iso_week,iso_weekday,offset_seconds_at_0900") {
        report.add("civil_range", format!("{CIVIL}: wrong header"));
    }
    let given: Vec<_> = civil.collect();
    if given.len() != days.len() {
        report.add(
            "civil_range",
            format!("{CIVIL}: {} rows, expected {}", given.len(), days.len()),
        );
        return;
    }
    let mut offsets = Vec::with_capacity(days.len());
    for (line, day) in given.iter().zip(&days) {
        // Chicago has been five or six hours behind UTC throughout these years.
        let offset = line
            .strip_prefix(&day.line)
            .and_then(|offset| offset.parse::<i64>().ok());
        match offset.filter(|offset| [-21_600, -18_000].contains(offset)) {
            Some(offset) => offsets.push(offset),
            None => {
                report.add(
                    "civil_range",
                    format!("{CIVIL}: {line:?} is not the row for {}", day.line),
                );
                return;
            }
        }
    }
    let nine_am = |at: usize| days[at].unix_day * 86_400 + 32_400 - offsets[at];
    let mut from_civil = Vec::new();
    for (at, day) in days
        .iter()
        .enumerate()
        .filter(|(_, day)| (2026..=2030).contains(&day.year))
    {
        let (start, end) = (nine_am(at), nine_am(at + 1));
        let hours = (end - start) / 3_600;
        // The Saturday before the second Sunday of March, and before the first Sunday of November.
        let expected = match (day.month, day.weekday, day.day) {
            (3, 6, 7..=13) => 23,
            (10, 6, 31) | (11, 6, 1..=6) => 25,
            _ => 24,
        };
        let date = &day.line[..10];
        if hours != expected {
            report.add(
                "gasday_rows",
                format!("{date}: {hours} hours, but the current US rule gives {expected}"),
            );
        }
        if hours != 24 {
            from_civil.push(format!("{date},{start},{end},{hours}"));
        }
    }
    let mut gas = lines(GAS_DAYS).lines();
    if gas.next() != Some("date,start_unix_seconds,end_unix_seconds,hours")
        || !gas.eq(from_civil.iter().map(String::as_str))
    {
        report.add(
            "gasday_rows",
            format!("{GAS_DAYS} does not follow from {CIVIL}"),
        );
    }
}

fn check_generation(generation: &Table, manifest: &Table, report: &mut Report) {
    let tool = text(generation, "tool");
    if tool != "iana-zdump" {
        report.add(
            "independence",
            format!("the clock tables must come from IANA's zdump, not {tool:?}"),
        );
    }
    let release = text(manifest, "tzdata_release");
    if release.is_empty() || text(generation, "release") != release {
        report.add(
            "tz_release",
            "the manifest and the generation record must name one tz release",
        );
    }
    if generation
        .get("runs")
        .and_then(Value::as_i64)
        .is_none_or(|runs| runs < 2)
    {
        report.add("generation", "two generation runs must be recorded");
    }
}

fn check_review(review: &Table, roster: &Roster, report: &mut Report) {
    let roles =
        ["transcriber", "reviewer", "bd016_implementer"].map(|role| (role, text(review, role)));
    let admitted = check_roster::evaluate_roster(roster).verdicts;
    for (at, (role, runner)) in roles.iter().enumerate() {
        if runner.is_empty() {
            report.add("review_pending", format!("{role} is not recorded"));
        } else if !admitted
            .get(*runner)
            .is_some_and(check_roster::RunnerVerdict::is_admitted)
        {
            report.add(
                "review_roster",
                format!("{role} {runner} is not an admitted runner"),
            );
        }
        for (other, _) in roles[at + 1..]
            .iter()
            .filter(|(_, other)| !runner.is_empty() && other == runner)
        {
            report.add(
                "self_review",
                format!("{role} and {other} are both {runner}"),
            );
        }
    }
    if text(review, "status") != "accepted" || text(review, "reviewed_at").is_empty() {
        report.add("review_pending", "the review is not accepted");
    }
}

fn check_pack(files: &Files, roster: &Roster) -> Vec<Finding> {
    let mut report = Report::default();
    let [manifest, captures, cycles, generation, review] =
        [MANIFEST, CAPTURES, CYCLES, GENERATION, REVIEW]
            .map(|name| load_toml(files, name, &mut report));
    check_manifest(files, &manifest, &mut report);
    let by_id = check_captures(files, &captures, &mut report);
    check_cycles(files, &by_id, &cycles, &review, &mut report);
    check_tables(files, &mut report);
    check_generation(&generation, &manifest, &mut report);
    check_review(&review, roster, &mut report);
    report.0.sort();
    report.0
}

fn read_files(root: &Path, dir: &Path, files: &mut Files) -> Result<(), String> {
    let show = |path: &Path, error: std::io::Error| format!("{}: {error}", path.display());
    for entry in fs::read_dir(dir).map_err(|e| show(dir, e))? {
        let entry = entry.map_err(|e| show(dir, e))?;
        let path = entry.path();
        let kind = entry.file_type().map_err(|e| show(&path, e))?;
        if kind.is_dir() {
            if entry.file_name() != "__pycache__" {
                read_files(root, &path, files)?;
            }
        } else if kind.is_file() {
            let name = path
                .strip_prefix(root)
                .ok()
                .and_then(Path::to_str)
                .ok_or("a file name is not UTF-8")?;
            files.insert(
                name.to_owned(),
                fs::read(&path).map_err(|e| show(&path, e))?,
            );
        } else {
            return Err(format!(
                "{} is neither a file nor a directory",
                path.display()
            ));
        }
    }
    Ok(())
}

fn load(pack: &Path, roster: &Path) -> Result<(Files, Roster), String> {
    let mut files = Files::new();
    read_files(pack, pack, &mut files)?;
    let raw = fs::read_to_string(roster).map_err(|e| format!("{}: {e}", roster.display()))?;
    Ok((
        files,
        check_roster::parse_roster_str(&raw, &roster.display().to_string())?,
    ))
}

pub fn run(args: &[String]) -> ExitCode {
    const USAGE: &str = "Usage: xtask oracle-pack check time [--pack DIR] [--roster FILE] [--json]";
    let mut pack = PathBuf::from("fixtures/oracles/time");
    let mut roster = PathBuf::from("docs/delivery/roster.toml");
    let mut json = false;
    let mut rest = args.iter().map(String::as_str);
    if rest.next() != Some("check") || rest.next() != Some("time") {
        eprintln!("{USAGE}");
        return ExitCode::from(2);
    }
    while let Some(arg) = rest.next() {
        match arg {
            "--json" => json = true,
            "--pack" | "--roster" => {
                let Some(value) = rest.next() else {
                    eprintln!("oracle-pack: {arg} needs a value");
                    return ExitCode::from(2);
                };
                *(if arg == "--pack" {
                    &mut pack
                } else {
                    &mut roster
                }) = PathBuf::from(value);
            }
            _ => {
                eprintln!("oracle-pack: unknown argument `{arg}`\n{USAGE}");
                return ExitCode::from(2);
            }
        }
    }
    let (files, roster) = match load(&pack, &roster) {
        Ok(loaded) => loaded,
        Err(error) => {
            eprintln!("oracle-pack: {error}");
            return ExitCode::from(2);
        }
    };
    let findings = check_pack(&files, &roster);
    if json {
        let list: Vec<_> = findings
            .iter()
            .map(|f| {
                format!(
                    "{{\"check\":{},\"detail\":{}}}",
                    escape_str(f.check),
                    escape_str(&f.detail)
                )
            })
            .collect();
        println!(
            "{{\"findings\":[{}],\"ok\":{},\"pack\":\"time\"}}",
            list.join(","),
            findings.is_empty()
        );
    } else {
        for finding in &findings {
            eprintln!("  [{}] {}", finding.check, finding.detail);
        }
        println!(
            "oracle-pack time: {} ({} findings)",
            if findings.is_empty() { "OK" } else { "FAILED" },
            findings.len()
        );
    }
    if findings.is_empty() {
        ExitCode::SUCCESS
    } else {
        ExitCode::from(1)
    }
}

#[cfg(test)]
mod tests;
