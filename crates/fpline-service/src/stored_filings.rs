//! What the screens over stored annual filings share: the year, company and
//! ledger cut a request selects, the amounts stored there, and one page of rows.
use std::collections::{BTreeMap, BTreeSet};

use fpline_envelope::wire_args::{optional_bool_arg, optional_opt_str_arg};
use fpline_envelope::{ExitCode, JsonValue, json};
use fpline_ledger::ContextId;
use fpline_projection::{FilingFactRow, FilingQuery, ProjectionCut};

use crate::daemon::{ServiceNode, ServiceReply, json_u64};
use crate::session::VerifiedSession;

pub(crate) type Args = BTreeMap<String, JsonValue>;

/// Some thirty lines for each of 1,600 filings; a real year has fewer than 300.
const MAX_FACTS: u32 = 50_000;

/// The filings a request asks about, and the ledger cut to read them at.
pub(crate) struct Selection {
    pub(crate) year: u32,
    /// The last year to read, for a screen that also needs later filings.
    pub(crate) last_year: u32,
    /// `None` for every company.
    pub(crate) company: Option<String>,
    pub(crate) cut: ProjectionCut,
}

impl ServiceNode {
    pub(crate) fn stored_screen_refusal(
        &self,
        session: &VerifiedSession,
        verb: &str,
        code: u16,
        title: &str,
        why: &str,
    ) -> Box<ServiceReply> {
        let exit = if code == 201 {
            ExitCode::Usage
        } else {
            ExitCode::DomainLaw
        };
        Box::new(self.reply_refusal_for(
            Some(session),
            Some("CELL-SCR"),
            verb,
            code,
            title,
            why,
            exit,
            vec![],
        ))
    }

    pub(crate) fn stored_selection(
        &self,
        session: &VerifiedSession,
        args: &Args,
        verb: &str,
    ) -> Result<Selection, Box<ServiceReply>> {
        let usage =
            |title: &str, why: &str| self.stored_screen_refusal(session, verb, 201, title, why);
        let Some(year) = args
            .get("year")
            .and_then(json_u64)
            .and_then(|year| u32::try_from(year).ok())
            .filter(|year| (1900..=9999).contains(year))
        else {
            return Err(usage(
                "InvalidReportYear",
                "Reading stored filings requires a four-digit --year.",
            ));
        };
        let company = optional_opt_str_arg(args, "company_id")
            .map_err(|why| usage("InvalidCompanyId", why))?;
        if company.as_ref().is_some_and(|id| id.trim().is_empty()) {
            return Err(usage("InvalidCompanyId", "--cid must not be blank."));
        }
        let allow_older = optional_bool_arg(args, "allow_older_cut", false)
            .map_err(|why| usage("InvalidFlag", why))?;
        let cut = self.filing_read_cut(session, verb, args, allow_older)?;
        Ok(Selection {
            year,
            last_year: year,
            company,
            cut,
        })
    }

    /// The selected amounts of one form, checked against the filings they came from.
    pub(crate) fn stored_amounts(
        &self,
        session: &VerifiedSession,
        verb: &str,
        selection: &Selection,
        form_kind: &str,
    ) -> Result<Vec<FilingFactRow>, Box<ServiceReply>> {
        let failed = |error| Box::new(self.filing_projection_error(session, verb, &error));
        let cut = &selection.cut;
        let replay;
        let projection = if cut == self.projection.cut() {
            self.verify_filing_cut(cut).map_err(failed)?;
            &self.projection
        } else {
            replay = self.replay_filing_cut(cut.clone()).map_err(failed)?;
            &replay
        };
        let query = FilingQuery {
            form_kind: Some(form_kind.into()),
            company_id: selection.company.clone(),
            report_year_min: Some(selection.year),
            report_year_max: Some(selection.last_year),
            min_amount: None,
            max_amount: None,
            required_cut: None,
            allow_older_cut: false,
        };
        let rows = projection
            .query_filing_page(&query, 0, MAX_FACTS + 1)
            .map_err(failed)?
            .value;
        if rows.len() > MAX_FACTS as usize {
            return Err(self.stored_screen_refusal(
                session,
                verb,
                201,
                "TooManyFilings",
                "Too many amounts are stored for this year. Choose one company with --cid.",
            ));
        }
        Ok(rows)
    }

    /// What the filer typed for each open dimension of a stored amount, by fact
    /// and axis. The ledger record keeps it beside the amount.
    pub(crate) fn stored_members(
        &self,
        rows: &[FilingFactRow],
    ) -> BTreeMap<String, BTreeMap<String, String>> {
        let batches: BTreeSet<u64> = rows.iter().map(|row| row.seq).collect();
        let mut found = BTreeMap::new();
        for batch in self.ledger.batches_for(ContextId::CellFil) {
            if !batches.contains(&batch.seq) {
                continue;
            }
            for delta in batch.deltas.iter().filter(|d| d.kind == "filing.fact") {
                let Ok(JsonValue::Object(record)) = json::parse(&delta.payload) else {
                    continue;
                };
                if let Some(JsonValue::Object(members)) = record.get("members") {
                    let text = members
                        .iter()
                        .filter_map(|(axis, text)| Some((axis.clone(), text.as_str()?.to_owned())))
                        .collect();
                    found.insert(delta.subject.clone(), text);
                }
            }
        }
        found
    }
}

/// The ledger's record of one stored amount.
pub(crate) fn fact_record(row: &FilingFactRow) -> Args {
    BTreeMap::from([
        ("fact_id".into(), JsonValue::string(&row.fact_id)),
        ("company_id".into(), JsonValue::string(&row.company_id)),
        ("form_kind".into(), JsonValue::string(&row.form_kind)),
        (
            "report_year".into(),
            JsonValue::unsigned(u64::from(row.report_year)),
        ),
        ("schedule".into(), JsonValue::string(&row.schedule)),
        ("line_code".into(), JsonValue::string(&row.line_code)),
        ("account".into(), JsonValue::string(&row.account)),
        (
            "amount_mantissa".into(),
            JsonValue::string(row.amount_mantissa.to_string()),
        ),
        (
            "amount_scale".into(),
            JsonValue::unsigned(u64::from(row.amount_scale)),
        ),
        ("amount_unit".into(), JsonValue::string(&row.amount_unit)),
    ])
}

/// An amount in millionths as a plain decimal.
pub(crate) fn decimal(millionths: i128) -> String {
    let size = millionths.unsigned_abs();
    let (whole, part) = (size / 1_000_000, size % 1_000_000);
    let sign = if millionths < 0 { "-" } else { "" };
    if part == 0 {
        return format!("{sign}{whole}");
    }
    let part = format!("{part:06}");
    format!("{sign}{whole}.{}", part.trim_end_matches('0'))
}

/// `--limit` and `--row-offset`, or why they cannot be used.
pub(crate) fn page_of(args: &Args) -> Result<(u64, u64), (&'static str, &'static str)> {
    let whole = |key: &str, default: u64| match args.get(key) {
        None | Some(JsonValue::Null) => Some(default),
        Some(value) => json_u64(value),
    };
    let Some(limit @ 1..=100) = whole("limit", 50) else {
        return Err(("InvalidLimit", "--limit must be from 1 to 100."));
    };
    let Some(offset) = whole("row_offset", 0) else {
        return Err(("InvalidOffset", "--row-offset must be a whole number."));
    };
    let pinned = args
        .get("as_of")
        .is_some_and(|value| !matches!(value, JsonValue::Null));
    if offset > 0 && !pinned {
        return Err((
            "InvalidOffset",
            "To continue a list, repeat the first reply's anchor with --as-of.",
        ));
    }
    Ok((limit, offset))
}

/// One page of `rows`, and where the next one starts.
pub(crate) fn take_page(
    rows: impl ExactSizeIterator<Item = JsonValue>,
    (limit, offset): (u64, u64),
) -> [(String, JsonValue); 2] {
    let total = rows.len() as u64;
    let page: Vec<_> = rows
        .skip(usize::try_from(offset).unwrap_or(usize::MAX))
        .take(usize::try_from(limit).unwrap_or(100))
        .collect();
    let next = offset.saturating_add(page.len() as u64);
    let next = if next < total {
        JsonValue::unsigned(next)
    } else {
        JsonValue::Null
    };
    [
        ("rows".into(), JsonValue::Array(page)),
        ("next_offset".into(), next),
    ]
}
