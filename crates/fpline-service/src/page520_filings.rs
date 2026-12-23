//! Page 520 of the Form 2 filings already stored: does each pipeline system's gas account balance?
//!
//! `filing.ingest` stored the amounts; nothing here is typed in. Each system is
//! compared by the census rule of BD-083: receipts (line 16) against deliveries
//! plus lost and unaccounted-for gas (lines 30 and 32), within 1 Dth or a
//! millionth of the receipts. Line 32 is shown as the company filed it. It is
//! not read as a measured loss or as a plug, and a blank line is never zero.
use std::collections::{BTreeMap, BTreeSet};

use fpline_claim::{FilingDimensionValue, ScopeId, SourceSha256};
use fpline_core::hash::hash;
use fpline_envelope::JsonValue;
use fpline_projection::{DEFAULT_AMOUNT_SCALE, FilingFactRow};
use fpline_ratebase::census::{
    CensusKey, CensusRow, FiledDth, Page520Filing, ReceiptsState, compare_filing,
};
use fpline_time::Instant;
use fpline_units::Rational;

use crate::daemon::{ServiceNode, ServiceReply, hex_bytes};
use crate::session::VerifiedSession;
use crate::stored_filings::{Args, Selection, page_of, take_page};

const DTH: i128 = 1_000_000;
const TOTALS: [&str; 4] = ["16", "30", "32", "34"];

/// Millionths of a dekatherm as a plain decimal.
fn dth(millionths: i128) -> String {
    let (whole, part) = (
        millionths.unsigned_abs() / DTH.unsigned_abs(),
        millionths.unsigned_abs() % DTH.unsigned_abs(),
    );
    let sign = if millionths < 0 { "-" } else { "" };
    if part == 0 {
        return format!("{sign}{whole}");
    }
    let part = format!("{part:06}");
    format!("{sign}{whole}.{}", part.trim_end_matches('0'))
}

fn dth_json(millionths: Option<i128>) -> JsonValue {
    millionths.map_or(JsonValue::Null, |v| JsonValue::string(dth(v)))
}

fn count(n: usize) -> JsonValue {
    JsonValue::unsigned(n as u64)
}

struct Amount {
    millionths: i128,
    fact_id: String,
}

/// One pipeline system's page in one stored filing.
struct Account {
    company: String,
    source: [u8; 32],
    seq: u64,
    system: Option<String>,
    lines: BTreeMap<String, Amount>,
    /// Entries that make up line 15 or 29: the line, the filer's own label, the amount.
    items: Vec<(String, String, i128)>,
}

/// The account and what the census rule says of it.
struct Compared<'a> {
    account: &'a Account,
    row: CensusRow,
    /// Line 16 less lines 30 and 32, when all three are filed.
    gap: Option<i128>,
}

impl Account {
    fn amount(&self, line: &str) -> Option<i128> {
        self.lines.get(line).map(|amount| amount.millionths)
    }

    fn blank(&self) -> impl Iterator<Item = &'static str> {
        TOTALS
            .into_iter()
            .filter(move |line| self.amount(line).is_none())
    }

    fn compare(&self, year: u32) -> Result<Compared<'_>, String> {
        let filed = |line: &str| -> Result<FiledDth, String> {
            let Some(amount) = self.lines.get(line) else {
                return Ok(FiledDth::Absent);
            };
            Ok(FiledDth::Value {
                dth: Rational::new(amount.millionths, DTH.unsigned_abs())
                    .map_err(|error| error.to_string())?,
                fact: hash(amount.fact_id.as_bytes()),
            })
        };
        let filing = Page520Filing {
            key: CensusKey {
                cid: ScopeId::parse(&self.company).map_err(|error| error.to_string())?,
                year: i32::try_from(year).map_err(|error| error.to_string())?,
                system: FilingDimensionValue::Typed(self.system.clone().unwrap_or_default()),
            },
            filing_id: ScopeId::parse(&self.seq.to_string()).map_err(|error| error.to_string())?,
            published: Instant::from_unix_seconds(0),
            source: SourceSha256::parse_hex(&hex_bytes(&self.source))
                .map_err(|error| error.to_string())?,
            total_or_default_member: false,
            receipts_16: filed("16")?,
            deliveries_30: filed("30")?,
            lauf_32: filed("32")?,
            filed_total_34: filed("34")?,
        };
        let row = compare_filing(&filing).map_err(|error| format!("{error:?}"))?;
        let gap = match (self.amount("16"), self.amount("30"), self.amount("32")) {
            (Some(receipts), Some(deliveries), Some(lauf)) => Some(
                deliveries
                    .checked_add(lauf)
                    .and_then(|total| receipts.checked_sub(total))
                    .ok_or("the Page 520 lines do not fit in one total")?,
            ),
            _ => None,
        };
        Ok(Compared {
            account: self,
            row,
            gap,
        })
    }
}

impl Compared<'_> {
    fn positive(&self) -> bool {
        self.row.receipts_state == ReceiptsState::Positive
    }

    /// Accounts that do not balance come first, then those with a blank line, then the
    /// rest, and last those with no positive receipts.
    fn rank(&self) -> u8 {
        match (self.positive(), self.row.complete_receipts) {
            (true, Some(false)) => 0,
            (true, None) => 1,
            (true, Some(true)) => 2,
            (false, _) => 3,
        }
    }

    fn describe(&self) -> Args {
        let account = self.account;
        let flag = |value: Option<bool>| value.map_or(JsonValue::Null, JsonValue::Bool);
        let lines = account
            .lines
            .iter()
            .map(|(line, amount)| {
                (
                    format!("L{line}"),
                    JsonValue::string(dth(amount.millionths)),
                )
            })
            .collect();
        let items = account
            .items
            .iter()
            .map(|(line, label, amount)| {
                JsonValue::Object(BTreeMap::from([
                    ("line".into(), JsonValue::string(line)),
                    ("label".into(), JsonValue::string(label)),
                    ("dth".into(), JsonValue::string(dth(*amount))),
                ]))
            })
            .collect();
        BTreeMap::from([
            ("company_id".into(), JsonValue::string(&account.company)),
            (
                "system".into(),
                account
                    .system
                    .as_ref()
                    .map_or(JsonValue::Null, JsonValue::string),
            ),
            (
                "source_cas_digest".into(),
                JsonValue::string(hex_bytes(&account.source)),
            ),
            ("cell_fil_seq".into(), JsonValue::unsigned(account.seq)),
            ("lines_dth".into(), JsonValue::Object(lines)),
            ("items".into(), JsonValue::Array(items)),
            (
                "blank_totals".into(),
                JsonValue::Array(account.blank().map(JsonValue::string).collect()),
            ),
            (
                "receipts_less_deliveries_and_line32_dth".into(),
                dth_json(self.gap),
            ),
            ("receipts_match".into(), flag(self.row.complete_receipts)),
            ("line34_matches".into(), flag(self.row.filed_arithmetic)),
        ])
    }
}

impl ServiceNode {
    /// One company's stored Page 520 for a year or, with no `company_id`, everyone's.
    pub(crate) fn run_page520_from_filings(
        &self,
        session: &VerifiedSession,
        args: &Args,
        verb: &str,
    ) -> ServiceReply {
        self.page520_from_filings(session, args, verb)
            .unwrap_or_else(|reply| *reply)
    }

    fn page520_from_filings(
        &self,
        session: &VerifiedSession,
        args: &Args,
        verb: &str,
    ) -> Result<ServiceReply, Box<ServiceReply>> {
        let selection = self.stored_selection(session, args, verb)?;
        let at_cut =
            |reply: Box<ServiceReply>| Box::new(self.filing_reply_at_cut(*reply, &selection.cut));
        let rows = self
            .stored_amounts(session, verb, &selection, "FORM-2")
            .map_err(at_cut)?;
        let unreadable = |why: String| {
            at_cut(self.stored_screen_refusal(session, verb, 101, "UnreadableAmount", &why))
        };
        let accounts = accounts(&rows, &self.stored_members(&rows)).map_err(unreadable)?;

        // A company that filed again counts once, by the filing stored last.
        // Its systems stay together, whichever batches stored them.
        let mut latest = BTreeMap::<&str, (u64, [u8; 32])>::new();
        for account in &accounts {
            let kept = latest.entry(&account.company).or_default();
            *kept = (*kept).max((account.seq, account.source));
        }
        let mut compared = Vec::with_capacity(accounts.len());
        for account in &accounts {
            if latest[account.company.as_str()].1 == account.source {
                compared.push(account.compare(selection.year).map_err(unreadable)?);
            }
        }
        compared.sort_by_key(|c| {
            let size = c.gap.map_or(0, i128::unsigned_abs);
            (c.rank(), std::cmp::Reverse(size))
        });
        let filings: BTreeSet<_> = accounts.iter().map(|a| (&a.company, a.source)).collect();

        let mut data = page520_header(selection.year);
        data.insert("filings".into(), count(filings.len()));
        let human = if let Some(company) = &selection.company {
            if compared.is_empty() {
                return Err(at_cut(self.stored_screen_refusal(
                    session,
                    verb,
                    270,
                    "NoStoredPage520",
                    &format!(
                        "No Page 520 amounts are stored for {company} in {}. \
                         Add the filing with fpline filing ingest.",
                        selection.year
                    ),
                )));
            }
            let systems = compared.iter().map(|c| JsonValue::Object(c.describe()));
            data.insert("company_id".into(), JsonValue::string(company));
            data.insert("accounts".into(), JsonValue::Array(systems.collect()));
            one_company_text(company, &selection, &compared)
        } else {
            let page = page_of(args).map_err(|(title, why)| {
                at_cut(self.stored_screen_refusal(session, verb, 201, title, why))
            })?;
            data.extend(year_totals(latest.len(), &compared));
            data.extend(take_page(
                compared.iter().map(|c| JsonValue::Object(c.describe())),
                page,
            ));
            whole_year_text(latest.len(), &selection, &compared)
        };
        Ok(self.reply_ok(verb, Some(selection.cut.anchor_id.clone()), data, human))
    }
}

/// Collect stored rows into accounts, one for each company, source document and system.
fn accounts(
    rows: &[FilingFactRow],
    members: &BTreeMap<String, BTreeMap<String, String>>,
) -> Result<Vec<Account>, String> {
    let mut found = BTreeMap::<(&str, [u8; 32], Option<&str>), Account>::new();
    for row in rows
        .iter()
        .filter(|row| row.schedule == "520" && row.account.starts_with("f2.p520."))
        .filter(|row| row.amount_unit == "Dth")
    {
        let typed = members.get(&row.fact_id);
        let system = typed
            .and_then(|axes| axes.get("SystemNameAxis"))
            .map(String::as_str);
        let account = found
            .entry((row.company_id.as_str(), row.source_cas_digest, system))
            .or_insert_with(|| Account {
                company: row.company_id.clone(),
                source: row.source_cas_digest,
                seq: 0,
                system: system.map(str::to_owned),
                lines: BTreeMap::new(),
                items: Vec::new(),
            });
        account.seq = account.seq.max(row.seq);
        let millionths = fpline_projection::rescale_exact(
            "amount",
            row.amount_mantissa,
            row.amount_scale,
            DEFAULT_AMOUNT_SCALE,
        )
        .map_err(|error| error.to_string())?;
        if let Some(line) = row.line_code.strip_suffix(".n") {
            let label = typed
                .into_iter()
                .flatten()
                .find(|(axis, _)| *axis != "SystemNameAxis")
                .map_or("", |(_, label)| label.as_str());
            account
                .items
                .push((line.to_owned(), label.to_owned(), millionths));
        } else {
            let amount = Amount {
                millionths,
                fact_id: row.fact_id.clone(),
            };
            if account
                .lines
                .insert(row.line_code.clone(), amount)
                .is_some()
            {
                return Err(format!(
                    "{} has two amounts for Page 520 line {} of one system",
                    row.company_id, row.line_code
                ));
            }
        }
    }
    let mut accounts: Vec<_> = found.into_values().collect();
    for account in &mut accounts {
        account.items.sort();
    }
    Ok(accounts)
}

fn page520_header(year: u32) -> Args {
    BTreeMap::from([
        ("recipe".into(), JsonValue::string("page520")),
        (
            "engine".into(),
            JsonValue::string("fpline-ratebase::census+stored filings"),
        ),
        ("status".into(), JsonValue::string("screen-only")),
        ("unit".into(), JsonValue::string("Dth")),
        ("report_year".into(), JsonValue::unsigned(u64::from(year))),
    ])
}

fn year_totals(companies: usize, compared: &[Compared<'_>]) -> Args {
    let positive: Vec<_> = compared.iter().filter(|c| c.positive()).collect();
    let tally = |of: fn(&CensusRow) -> Option<bool>| {
        let known: Vec<bool> = positive.iter().filter_map(|c| of(&c.row)).collect();
        JsonValue::Object(BTreeMap::from([
            (
                "matched".into(),
                count(known.iter().filter(|matched| **matched).count()),
            ),
            ("denominator".into(), count(known.len())),
        ]))
    };
    let mut blank = BTreeMap::<&str, u64>::new();
    for line in positive.iter().flat_map(|c| c.account.blank()) {
        *blank.entry(line).or_default() += 1;
    }
    let blank = blank
        .into_iter()
        .map(|(line, n)| (format!("L{line}"), JsonValue::unsigned(n)))
        .collect();
    BTreeMap::from([
        ("companies".into(), count(companies)),
        ("systems".into(), count(compared.len())),
        ("with_positive_receipts".into(), count(positive.len())),
        ("receipts_match".into(), tally(|row| row.complete_receipts)),
        ("line34_matches".into(), tally(|row| row.filed_arithmetic)),
        ("blank_total_counts".into(), JsonValue::Object(blank)),
    ])
}

fn one_company_text(company: &str, selection: &Selection, compared: &[Compared<'_>]) -> String {
    let systems = compared.iter().map(|c| {
        let name = c.account.system.as_deref().unwrap_or("unnamed system");
        match c.gap {
            Some(gap) => format!(
                "{name}: receipts less deliveries and line 32 are {} Dth",
                dth(gap)
            ),
            None => format!(
                "{name}: line {} is blank",
                c.account.blank().collect::<Vec<_>>().join(", ")
            ),
        }
    });
    let systems: Vec<_> = systems.collect();
    format!(
        "{company} {} Page 520. {}",
        selection.year,
        systems.join("; ")
    )
}

fn whole_year_text(companies: usize, selection: &Selection, compared: &[Compared<'_>]) -> String {
    let complete = || compared.iter().filter_map(|c| c.row.complete_receipts);
    format!(
        "Page 520 for {}: {companies} companies and {} systems with stored amounts; receipts match \
         deliveries plus line 32 for {} of the {} that give all three",
        selection.year,
        compared.len(),
        complete().filter(|matched| *matched).count(),
        complete().count()
    )
}

#[cfg(test)]
mod tests {
    use super::dth;

    #[test]
    fn a_dekatherm_amount_keeps_its_sign_and_its_filed_decimals() {
        for (millionths, text) in [
            (0, "0"),
            (1_000_000, "1"),
            (-30_893_000_000, "-30893"),
            (500_000, "0.5"),
            (-1, "-0.000001"),
            (12_340_000, "12.34"),
        ] {
            assert_eq!(dth(millionths), text);
        }
    }
}
