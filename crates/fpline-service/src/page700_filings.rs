//! Page 700 of the Form 6 filings already stored: do the cost lines add up to filed line 9?
//!
//! `filing.ingest` stored the amounts; nothing here is typed in. A line that a
//! company left blank is reported as blank and never counted as zero (BD-074).
//! Revenue is shown as filed. Comparing it with cost needs the rate basis and
//! stays with the `rev_cos` recipe (BD-081).
use std::collections::BTreeMap;

use fpline_cos::Page700Line;
use fpline_envelope::JsonValue;
use fpline_projection::{DEFAULT_AMOUNT_SCALE, FilingFactRow, ProjectionCut};

use crate::daemon::{ServiceNode, ServiceReply, hex_bytes};
use crate::session::VerifiedSession;
use crate::stored_filings::{Args, page_of, take_page};

const REVENUE: &str = "f6.p700.l10.total_rev";
const DOLLAR: i128 = 1_000_000;
const OVERFLOW: &str = "The Page 700 lines do not fit in one total.";

/// The concept-map rule that stores each line. All of FERC's yearly maps use these names.
const fn rule(line: Page700Line) -> &'static str {
    match line {
        Page700Line::OperatingExpense => "f6.p700.l01.om",
        Page700Line::Depreciation => "f6.p700.l02.depr",
        Page700Line::AfudcDepreciation => "f6.p700.l03.afudc_depr",
        Page700Line::DeferredEarningsAmortisation => "f6.p700.l04.def_earn_amort",
        Page700Line::Return => "f6.p700.l07c.total_return",
        Page700Line::IncomeTax => "f6.p700.l08.income_tax",
        Page700Line::FiledTotal => "f6.p700.l09.total_cos",
    }
}

/// Whole cents, half to even, and whether that was exact.
fn cents(millionths: i128) -> (i128, bool) {
    let (whole, rest) = (millionths.div_euclid(10_000), millionths.rem_euclid(10_000));
    let up = rest > 5_000 || (rest == 5_000 && whole % 2 != 0);
    (whole + i128::from(up), rest == 0)
}

fn cents_json(millionths: Option<i128>) -> JsonValue {
    millionths.map_or(JsonValue::Null, |v| {
        JsonValue::string(cents(v).0.to_string())
    })
}

/// One stored filing. Amounts are in millionths of a dollar.
struct Filing {
    company: String,
    source: [u8; 32],
    seq: u64,
    amounts: BTreeMap<String, i128>,
}

/// Lines 1 to 4, 7c and 8, and what is left after taking away filed line 9.
#[derive(Clone, Copy)]
struct Footing {
    computed: i128,
    residual: i128,
}

impl Filing {
    fn amount(&self, line: Page700Line) -> Option<i128> {
        self.amounts.get(rule(line)).copied()
    }

    fn blank_lines(&self) -> Vec<&'static str> {
        Page700Line::ALL
            .into_iter()
            .filter(|line| self.amount(*line).is_none())
            .map(Page700Line::printed_line)
            .collect()
    }

    /// `Ok(None)` when a line is blank, `Err` when the sum does not fit.
    fn footing(&self) -> Result<Option<Footing>, ()> {
        let mut computed = 0_i128;
        for line in Page700Line::COMPONENTS {
            let Some(amount) = self.amount(line) else {
                return Ok(None);
            };
            computed = computed.checked_add(amount).ok_or(())?;
        }
        let Some(filed) = self.amount(Page700Line::FiledTotal) else {
            return Ok(None);
        };
        let residual = computed.checked_sub(filed).ok_or(())?;
        Ok(Some(Footing { computed, residual }))
    }

    fn describe(&self, footing: Option<Footing>) -> Args {
        let filed = self.amount(Page700Line::FiledTotal);
        let revenue = self.amounts.get(REVENUE).copied();
        let exact = self.amounts.values().all(|amount| cents(*amount).1);
        BTreeMap::from([
            ("company_id".into(), JsonValue::string(&self.company)),
            (
                "source_cas_digest".into(),
                JsonValue::string(hex_bytes(&self.source)),
            ),
            ("cell_fil_seq".into(), JsonValue::unsigned(self.seq)),
            (
                "blank_lines".into(),
                JsonValue::Array(
                    self.blank_lines()
                        .into_iter()
                        .map(JsonValue::string)
                        .collect(),
                ),
            ),
            (
                "computed_total_cents".into(),
                cents_json(footing.map(|f| f.computed)),
            ),
            ("filed_line9_cents".into(), cents_json(filed)),
            ("filed_line10_cents".into(), cents_json(revenue)),
            (
                "residual_cents".into(),
                cents_json(footing.map(|f| f.residual)),
            ),
            (
                "within_one_dollar".into(),
                footing.map_or(JsonValue::Null, |f| JsonValue::Bool(f.within_one_dollar())),
            ),
            ("rounded_to_cents".into(), JsonValue::Bool(!exact)),
        ])
    }
}

impl Footing {
    fn within_one_dollar(self) -> bool {
        self.residual.unsigned_abs() <= DOLLAR.unsigned_abs()
    }
}

/// Collect stored rows into filings, one for each company and source document.
fn filings(rows: &[FilingFactRow]) -> Result<Vec<Filing>, String> {
    let mut found = BTreeMap::<(&str, [u8; 32]), Filing>::new();
    for row in rows
        .iter()
        .filter(|row| row.schedule == "700" && row.account.starts_with("f6.p700."))
    {
        let filing = found
            .entry((row.company_id.as_str(), row.source_cas_digest))
            .or_insert_with(|| Filing {
                company: row.company_id.clone(),
                source: row.source_cas_digest,
                seq: row.seq,
                amounts: BTreeMap::new(),
            });
        filing.seq = filing.seq.max(row.seq);
        if row.amount_unit == "USD" {
            let amount = fpline_projection::rescale_exact(
                "amount",
                row.amount_mantissa,
                row.amount_scale,
                DEFAULT_AMOUNT_SCALE,
            )
            .map_err(|error| error.to_string())?;
            filing.amounts.insert(row.account.clone(), amount);
        }
    }
    Ok(found.into_values().collect())
}

impl ServiceNode {
    /// One company's stored Page 700 for a year or, with no `company_id`, everyone's.
    pub(crate) fn run_page700_from_filings(
        &self,
        session: &VerifiedSession,
        args: &Args,
        verb: &str,
    ) -> ServiceReply {
        self.page700_from_filings(session, args, verb)
            .unwrap_or_else(|reply| *reply)
    }

    fn page700_from_filings(
        &self,
        session: &VerifiedSession,
        args: &Args,
        verb: &str,
    ) -> Result<ServiceReply, Box<ServiceReply>> {
        let selection = self.stored_selection(session, args, verb)?;
        let (cut, year) = (&selection.cut, selection.year);
        let at_cut = |reply: Box<ServiceReply>| Box::new(self.filing_reply_at_cut(*reply, cut));
        let rows = self
            .stored_amounts(session, verb, &selection, "FORM-6")
            .map_err(at_cut)?;
        let found = filings(&rows).map_err(|why| {
            at_cut(self.stored_screen_refusal(session, verb, 101, "UnreadableAmount", &why))
        })?;
        if let Some(company) = &selection.company {
            self.one_company(session, verb, cut, company, year, &found)
        } else {
            self.whole_year(session, args, verb, cut, year, &found)
                .map_err(at_cut)
        }
    }

    fn one_company(
        &self,
        session: &VerifiedSession,
        verb: &str,
        cut: &ProjectionCut,
        company: &str,
        year: u32,
        found: &[Filing],
    ) -> Result<ServiceReply, Box<ServiceReply>> {
        let refuse = |code: u16, title: &str, why: &str| {
            let reply = self.stored_screen_refusal(session, verb, code, title, why);
            Box::new(self.filing_reply_at_cut(*reply, cut))
        };
        let Some(filing) = found
            .iter()
            .max_by_key(|filing| (filing.seq, filing.source))
        else {
            return Err(refuse(
                270,
                "NoStoredPage700",
                &format!(
                    "No Page 700 amounts are stored for {company} in {year}. \
                     Add the filing with fpline filing ingest."
                ),
            ));
        };
        let overflow = |()| refuse(180, "ArithmeticOverflow", OVERFLOW);
        let Some(footing) = filing.footing().map_err(overflow)? else {
            let mut data = filing.describe(None);
            data.insert("recipe".into(), JsonValue::string("page700"));
            data.insert("report_year".into(), JsonValue::unsigned(u64::from(year)));
            let refusal = refuse(
                270,
                "IncompletePage700",
                &format!(
                    "The stored filing for {company} in {year} leaves Page 700 line {} blank. \
                     A blank line is not read as zero.",
                    filing.blank_lines().join(", ")
                ),
            );
            return Err(Box::new(Self::screen_refusal_with_data(
                verb, *refusal, data,
            )));
        };
        let mut others = Vec::new();
        for other in found.iter().filter(|other| other.source != filing.source) {
            others.push(JsonValue::Object(
                other.describe(other.footing().map_err(overflow)?),
            ));
        }
        let components = Page700Line::COMPONENTS
            .into_iter()
            .map(|line| {
                (
                    format!("L{}", line.printed_line()),
                    cents_json(filing.amount(line)),
                )
            })
            .collect();
        let mut data = filing.describe(Some(footing));
        data.extend(Self::page700_header(year));
        data.insert("components_cents".into(), JsonValue::Object(components));
        data.insert("other_stored_filings".into(), JsonValue::Array(others));
        let human = format!(
            "{company} {year}: Page 700 lines 1-4, 7c and 8 less filed line 9 is {} cents",
            cents(footing.residual).0
        );
        Ok(self.reply_ok(verb, Some(cut.anchor_id.clone()), data, human))
    }

    fn whole_year(
        &self,
        session: &VerifiedSession,
        args: &Args,
        verb: &str,
        cut: &ProjectionCut,
        year: u32,
        found: &[Filing],
    ) -> Result<ServiceReply, Box<ServiceReply>> {
        let page = page_of(args)
            .map_err(|(title, why)| self.stored_screen_refusal(session, verb, 201, title, why))?;
        // A company that filed again counts once, by the filing stored last.
        let mut latest = BTreeMap::<&str, &Filing>::new();
        for filing in found {
            let kept = latest.entry(&filing.company).or_insert(filing);
            if (filing.seq, filing.source) > (kept.seq, kept.source) {
                *kept = filing;
            }
        }
        let (mut complete, mut within) = (0_u64, 0_u64);
        let mut blank = BTreeMap::<&str, u64>::new();
        let mut rows = Vec::with_capacity(latest.len());
        for filing in latest.values() {
            let footing = filing.footing().map_err(|()| {
                self.stored_screen_refusal(session, verb, 180, "ArithmeticOverflow", OVERFLOW)
            })?;
            for line in filing.blank_lines() {
                *blank.entry(line).or_default() += 1;
            }
            // Those that do not add up come first, largest difference first; then the incomplete.
            let rank = match footing {
                Some(f) if f.within_one_dollar() => 2_u8,
                Some(_) => 0,
                None => 1,
            };
            complete += u64::from(footing.is_some());
            within += u64::from(rank == 2);
            let size = footing.map_or(0, |f| f.residual.unsigned_abs());
            rows.push((rank, std::cmp::Reverse(size), filing, footing));
        }
        rows.sort_by_key(|(rank, size, ..)| (*rank, *size));
        let total = rows.len() as u64;
        let mut data = Self::page700_header(year);
        data.extend([
            ("companies".into(), JsonValue::unsigned(total)),
            ("filings".into(), JsonValue::unsigned(found.len() as u64)),
            ("complete".into(), JsonValue::unsigned(complete)),
            (
                "complete_within_one_dollar".into(),
                JsonValue::unsigned(within),
            ),
            (
                "blank_line_counts".into(),
                JsonValue::Object(
                    blank
                        .into_iter()
                        .map(|(line, count)| (format!("L{line}"), JsonValue::unsigned(count)))
                        .collect(),
                ),
            ),
        ]);
        data.extend(take_page(
            rows.iter()
                .map(|(_, _, filing, footing)| JsonValue::Object(filing.describe(*footing))),
            page,
        ));
        let human = format!(
            "Page 700 for {year}: {total} companies with stored amounts, {complete} complete, \
             {within} of those add up to filed line 9 within $1"
        );
        Ok(self.reply_ok(verb, Some(cut.anchor_id.clone()), data, human))
    }

    fn page700_header(year: u32) -> Args {
        BTreeMap::from([
            ("recipe".into(), JsonValue::string("page700")),
            (
                "engine".into(),
                JsonValue::string("fpline-cos::Page700Line+stored filings"),
            ),
            ("status".into(), JsonValue::string("screen-only")),
            ("currency".into(), JsonValue::string("USD")),
            ("report_year".into(), JsonValue::unsigned(u64::from(year))),
        ])
    }
}

#[cfg(test)]
mod tests {
    use super::cents;

    #[test]
    fn cents_round_half_to_even_and_say_when_they_did() {
        for (millionths, expected) in [
            (0, (0, true)),
            (10_000, (1, true)),
            (-10_000, (-1, true)),
            (5_000, (0, false)),
            (15_000, (2, false)),
            (-5_000, (0, false)),
            (-15_000, (-2, false)),
            (-4_999, (0, false)),
            (-5_001, (-1, false)),
        ] {
            assert_eq!(cents(millionths), expected, "{millionths}");
        }
    }
}
