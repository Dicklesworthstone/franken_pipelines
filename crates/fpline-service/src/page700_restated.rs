//! What a company filed for a year on Page 700, against what its next filing says
//! that year was.
//!
//! Column (c) of Page 700 repeats the year before, and a company may give other
//! figures there. `filing.ingest` stores that column under a schedule of its own,
//! so the year's own filing keeps saying what it said. The two are shown side by
//! side; nothing here decides which is right or why they differ.
use std::cmp::Reverse;
use std::collections::BTreeMap;

use fpline_core::Digest;
use fpline_core::hash::hash;
use fpline_envelope::JsonValue;
use fpline_filing::extract::{ExtractionBatch, MappedValue};
use fpline_projection::{DEFAULT_AMOUNT_SCALE, FilingFactRow, RegisteredScale};

use crate::daemon::{ServiceNode, ServiceReply, hex_bytes};
use crate::session::VerifiedSession;
use crate::stored_filings::{Args, Selection, decimal, page_of, take_page};

const COLUMN_B: &str = "700";
const COLUMN_C: &str = "700(c)";
/// Ends the account of a stored column (c) amount, after the rule that read it.
const YEAR_BEFORE: &str = ".year_before";
const COST_OF_SERVICE: &str = "9";
/// A dollar, a barrel or a barrel-mile, in millionths. Filers round to whole ones.
const ONE: u128 = 1_000_000;
const OVERFLOW: &str = "Two Page 700 amounts are too far apart to subtract.";

/// The stored lines in printed order, with the concept-map rule that reads each.
/// All of FERC's yearly maps use these names.
const LINES: [(&str, &str); 10] = [
    ("1", "f6.p700.l01.om"),
    ("2", "f6.p700.l02.depr"),
    ("3", "f6.p700.l03.afudc_depr"),
    ("4", "f6.p700.l04.def_earn_amort"),
    ("7c", "f6.p700.l07c.total_return"),
    ("8", "f6.p700.l08.income_tax"),
    (COST_OF_SERVICE, "f6.p700.l09.total_cos"),
    ("10", "f6.p700.l10.total_rev"),
    ("11", "f6.p700.l11.barrels"),
    ("12", "f6.p700.l12.barrel_miles"),
];

/// Column (c) of one filing, ready to store.
#[derive(Default)]
pub(crate) struct YearBefore {
    /// Each amount, with the filed text if it was finer than what is stored.
    pub(crate) amounts: Vec<(FilingFactRow, Option<String>)>,
    /// Lines that were filed but cannot be stored, and why. They do not stop
    /// the filing itself from being stored.
    pub(crate) unusable: Vec<(String, String)>,
}

pub(crate) fn year_before(
    batch: &ExtractionBatch<'_>,
    company: &str,
    report_year: u32,
    seq: u64,
    source: Digest,
) -> Result<YearBefore, String> {
    let stored = RegisteredScale::new("amount", DEFAULT_AMOUNT_SCALE).map_err(|e| e.to_string())?;
    let mut found = YearBefore::default();
    for rule in batch.mapping().rules() {
        let Some(cell) = batch.cell(rule.id()) else {
            continue;
        };
        let line = &rule.address().line;
        for (index, fact) in cell.facts().iter().enumerate() {
            let filed = match fact.require_usable() {
                Ok(MappedValue::Decimal(amount)) => *amount,
                Ok(_) => continue,
                Err(why) => {
                    found.unusable.push((line.clone(), why.detail.to_owned()));
                    continue;
                }
            };
            let (amount, rounded_from) = match stored.encode_exact(filed.mantissa, filed.scale) {
                Ok(_) => (filed, None),
                Err(why) => match batch.at_stated_accuracy(fact, filed, DEFAULT_AMOUNT_SCALE) {
                    Some((rounded, text)) => (rounded, Some(text.to_owned())),
                    None => {
                        found.unusable.push((line.clone(), why.to_string()));
                        continue;
                    }
                },
            };
            let account = format!("{}{YEAR_BEFORE}", rule.id());
            let identity = hash(format!("xbrl:{}:{account}:{index}", source.to_hex()).as_bytes());
            let row = FilingFactRow {
                fact_id: format!("ff_{}", &identity.to_hex()[..16]),
                context: "CELL-FIL".into(),
                seq,
                company_id: company.to_owned(),
                form_kind: "FORM-6".into(),
                report_year,
                schedule: COLUMN_C.into(),
                line_code: line.clone(),
                account,
                amount_mantissa: amount.mantissa,
                amount_scale: amount.scale,
                amount_unit: rule
                    .unit()
                    .map_or("UNIT", |unit| unit.unit.as_str())
                    .to_owned(),
                source_cas_digest: *source.as_bytes(),
                effective_utc_ns: 1_751_328_000_000_000_000,
                decision_utc_ns: 1_751_328_000_000_000_000,
            };
            found.amounts.push((row, rounded_from));
        }
    }
    Ok(found)
}

/// One stored filing's amounts for the year in question, in millionths.
struct Filing<'a> {
    seq: u64,
    source: [u8; 32],
    amounts: BTreeMap<&'a str, i128>,
}

/// Each company's filing stored last among `rows`. `amount_of` names the rule of a
/// row that belongs to the wanted column; other rows only show that the filing exists.
fn latest<'a>(
    rows: impl Iterator<Item = &'a FilingFactRow>,
    amount_of: impl Fn(&'a FilingFactRow) -> Option<&'a str>,
) -> Result<BTreeMap<&'a str, Filing<'a>>, String> {
    let mut filings = BTreeMap::<(&str, [u8; 32]), Filing<'_>>::new();
    for row in rows {
        let filing = filings
            .entry((row.company_id.as_str(), row.source_cas_digest))
            .or_insert_with(|| Filing {
                seq: row.seq,
                source: row.source_cas_digest,
                amounts: BTreeMap::new(),
            });
        filing.seq = filing.seq.max(row.seq);
        if let Some(rule) = amount_of(row) {
            let amount = fpline_projection::rescale_exact(
                "amount",
                row.amount_mantissa,
                row.amount_scale,
                DEFAULT_AMOUNT_SCALE,
            )
            .map_err(|error| error.to_string())?;
            filing.amounts.insert(rule, amount);
        }
    }
    let mut last = BTreeMap::<&str, Filing<'_>>::new();
    for ((company, _), filing) in filings {
        if last
            .get(company)
            .is_none_or(|kept| (filing.seq, filing.source) > (kept.seq, kept.source))
        {
            last.insert(company, filing);
        }
    }
    Ok(last)
}

/// One line that both filings give, or that only one of them does.
struct Line {
    number: &'static str,
    filed: Option<i128>,
    next: Option<i128>,
    /// Next filing less filed, when both give the line.
    change: Option<i128>,
}

impl Line {
    fn changed(&self) -> bool {
        self.change
            .is_some_and(|change| change.unsigned_abs() > ONE)
    }

    fn describe(&self) -> JsonValue {
        let unit = match self.number {
            "11" => "bbl",
            "12" => "bbl-mi",
            _ => "USD",
        };
        let amount = |v: Option<i128>| v.map_or(JsonValue::Null, |v| JsonValue::string(decimal(v)));
        JsonValue::Object(BTreeMap::from([
            ("line".into(), JsonValue::string(self.number)),
            ("unit".into(), JsonValue::string(unit)),
            ("filed".into(), amount(self.filed)),
            ("next_filing".into(), amount(self.next)),
            ("change".into(), amount(self.change)),
        ]))
    }
}

/// A company whose next filing repeats at least one line of the year.
struct Compared<'a> {
    company: &'a str,
    filed: &'a Filing<'a>,
    next: &'a Filing<'a>,
    lines: Vec<Line>,
}

impl<'a> Compared<'a> {
    /// `Ok(None)` when the two filings have no line in common.
    fn new(
        company: &'a str,
        filed: &'a Filing<'a>,
        next: &'a Filing<'a>,
    ) -> Result<Option<Self>, ()> {
        let mut lines = Vec::with_capacity(LINES.len());
        for (number, rule) in LINES {
            let (before, after) = (filed.amounts.get(rule), next.amounts.get(rule));
            let change = match (before, after) {
                (None, None) => continue,
                (Some(before), Some(after)) => Some(after.checked_sub(*before).ok_or(())?),
                _ => None,
            };
            lines.push(Line {
                number,
                filed: before.copied(),
                next: after.copied(),
                change,
            });
        }
        let comparable = lines.iter().any(|line| line.change.is_some());
        Ok(comparable.then_some(Self {
            company,
            filed,
            next,
            lines,
        }))
    }

    fn changed(&self) -> impl Iterator<Item = &Line> {
        self.lines.iter().filter(|line| line.changed())
    }

    /// Largest change in cost of service first, then the largest in any dollar line.
    fn rank(&self) -> Reverse<(u128, u128)> {
        let size = |line: &Line| line.change.map_or(0, i128::unsigned_abs);
        let cost = self
            .changed()
            .find(|line| line.number == COST_OF_SERVICE)
            .map_or(0, size);
        let dollars = self
            .changed()
            .filter(|line| !matches!(line.number, "11" | "12"))
            .map(size)
            .max();
        Reverse((cost, dollars.unwrap_or(0)))
    }

    fn describe<'l>(&self, lines: impl Iterator<Item = &'l Line>) -> Args {
        let filing = |filing: &Filing<'_>| {
            JsonValue::Object(BTreeMap::from([
                (
                    "source_cas_digest".into(),
                    JsonValue::string(hex_bytes(&filing.source)),
                ),
                ("cell_fil_seq".into(), JsonValue::unsigned(filing.seq)),
            ]))
        };
        BTreeMap::from([
            ("company_id".into(), JsonValue::string(self.company)),
            ("filed_in".into(), filing(self.filed)),
            ("next_filing_in".into(), filing(self.next)),
            (
                "lines".into(),
                JsonValue::Array(lines.map(Line::describe).collect()),
            ),
        ])
    }
}

fn count(n: usize) -> JsonValue {
    JsonValue::unsigned(n as u64)
}

fn header(year: u32) -> Args {
    BTreeMap::from([
        ("recipe".into(), JsonValue::string("page700_restated")),
        (
            "engine".into(),
            JsonValue::string("Page 700 columns (b) and (c)+stored filings"),
        ),
        ("status".into(), JsonValue::string("screen-only")),
        ("report_year".into(), JsonValue::unsigned(u64::from(year))),
        (
            "next_report_year".into(),
            JsonValue::unsigned(u64::from(year) + 1),
        ),
    ])
}

impl ServiceNode {
    /// One company's year against its next filing or, with no `company_id`, everyone's.
    pub(crate) fn run_page700_restated(
        &self,
        session: &VerifiedSession,
        args: &Args,
        verb: &str,
    ) -> ServiceReply {
        self.page700_restated(session, args, verb)
            .unwrap_or_else(|reply| *reply)
    }

    fn page700_restated(
        &self,
        session: &VerifiedSession,
        args: &Args,
        verb: &str,
    ) -> Result<ServiceReply, Box<ServiceReply>> {
        let mut selection = self.stored_selection(session, args, verb)?;
        let year = selection.year;
        selection.last_year = year + 1;
        let refuse = |code: u16, title: &str, why: &str| {
            let reply = self.stored_screen_refusal(session, verb, code, title, why);
            Box::new(self.filing_reply_at_cut(*reply, &selection.cut))
        };
        let rows = self
            .stored_amounts(session, verb, &selection, "FORM-6")
            .map_err(|reply| Box::new(self.filing_reply_at_cut(*reply, &selection.cut)))?;
        let unreadable = |why: String| refuse(101, "UnreadableAmount", &why);
        let filed = latest(
            rows.iter()
                .filter(|row| row.report_year == year && row.schedule == COLUMN_B),
            |row| Some(row.account.as_str()),
        )
        .map_err(unreadable)?;
        let next = latest(
            rows.iter().filter(|row| {
                row.report_year == year + 1 && [COLUMN_B, COLUMN_C].contains(&row.schedule.as_str())
            }),
            |row| {
                let rule = row.account.strip_suffix(YEAR_BEFORE)?;
                (row.schedule == COLUMN_C).then_some(rule)
            },
        )
        .map_err(unreadable)?;
        let mut compared = Vec::with_capacity(filed.len());
        for (company, filing) in &filed {
            if let Some(after) = next.get(company) {
                compared.extend(
                    Compared::new(company, filing, after)
                        .map_err(|()| refuse(180, "ArithmeticOverflow", OVERFLOW))?,
                );
            }
        }
        if let Some(company) = &selection.company {
            let Some(only) = compared.first() else {
                let company = company.as_str();
                let (title, why) = if !filed.contains_key(company) {
                    (
                        "NoStoredPage700",
                        format!("No Page 700 amounts are stored for {company} in {year}."),
                    )
                } else if !next.contains_key(company) {
                    (
                        "NoNextFiling",
                        format!(
                            "No Page 700 filing by {company} for {} is stored, so there is nothing to compare {year} with.",
                            year + 1
                        ),
                    )
                } else {
                    (
                        "YearNotRepeated",
                        format!(
                            "The filing by {company} for {} gives no Page 700 line for {year} that the {year} filing also gave.",
                            year + 1
                        ),
                    )
                };
                return Err(refuse(270, title, &why));
            };
            return Ok(self.one_restated(verb, &selection, only));
        }
        let page = page_of(args).map_err(|(title, why)| refuse(201, title, why))?;
        let waiting = filed.keys().filter(|company| !next.contains_key(*company));
        Ok(self.every_restated(
            verb,
            &selection,
            filed.len(),
            waiting.count(),
            compared,
            page,
        ))
    }

    fn one_restated(&self, verb: &str, selection: &Selection, only: &Compared<'_>) -> ServiceReply {
        let changed = only.changed().count();
        let mut data = header(selection.year);
        data.extend(only.describe(only.lines.iter()));
        data.insert("changed_lines".into(), count(changed));
        let mut human = format!(
            "{} {}: the {} filing changes {changed} of {} Page 700 lines",
            only.company,
            selection.year,
            selection.last_year,
            only.lines.len()
        );
        for line in only.changed() {
            if let (Some(filed), Some(next)) = (line.filed, line.next) {
                human += &format!(
                    "\n  line {}: {} -> {}",
                    line.number,
                    decimal(filed),
                    decimal(next)
                );
            }
        }
        self.reply_ok(verb, Some(selection.cut.anchor_id.clone()), data, human)
    }

    fn every_restated(
        &self,
        verb: &str,
        selection: &Selection,
        companies: usize,
        without_next: usize,
        mut compared: Vec<Compared<'_>>,
        page: (u64, u64),
    ) -> ServiceReply {
        let both = compared.len();
        let by_line = LINES.into_iter().map(|(number, _)| {
            let given: Vec<&Line> = compared
                .iter()
                .flat_map(|company| &company.lines)
                .filter(|line| line.number == number && line.change.is_some())
                .collect();
            let changed = given.iter().filter(|line| line.changed()).count();
            let tally = [("compared", given.len()), ("changed", changed)]
                .map(|(name, n)| (name.to_owned(), count(n)));
            (
                format!("L{number}"),
                JsonValue::Object(BTreeMap::from(tally)),
            )
        });
        let by_line = JsonValue::Object(by_line.collect());
        compared.retain(|company| company.changed().next().is_some());
        compared.sort_by_key(Compared::rank);
        let mut data = header(selection.year);
        data.extend([
            ("companies".into(), count(companies)),
            ("without_next_filing".into(), count(without_next)),
            ("compared".into(), count(both)),
            ("changed".into(), count(compared.len())),
            ("line_counts".into(), by_line),
        ]);
        data.extend(take_page(
            compared
                .iter()
                .map(|company| JsonValue::Object(company.describe(company.changed()))),
            page,
        ));
        let human = format!(
            "Page 700 for {}: {both} of {companies} companies can be compared with their {} filing; \
             {} changed a line by more than one dollar, barrel or barrel-mile",
            selection.year,
            selection.last_year,
            compared.len()
        );
        self.reply_ok(verb, Some(selection.cut.anchor_id.clone()), data, human)
    }
}
