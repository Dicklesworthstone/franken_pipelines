//! `fpline-ratebase`: FERC's five-year review of the oil pipeline index, and the gas account every
//! interstate gas pipeline files (Form 2, page 520).
use crate::{Answer, Args, Stop, json};
use fpline_claim::{FilingDimensionValue, ScopeId, SourceSha256};
use fpline_core::{CanonicalF64, hash::hash};
use fpline_ratebase::census::{CensusKey, CensusPins, CensusTally, FiledDth, Page520Filing, ReceiptsState, run_page520};
use fpline_ratebase::kahn::{KahnInput, KahnRow, QuantileConvention, compute_kahn};
use fpline_time::Instant;
use fpline_units::{Rational, rational::parse_exact_decimal_rational};

fn exact(raw: &str) -> Result<Rational, Stop> {
    parse_exact_decimal_rational(raw).map_err(|()| Stop::bad(format!("not an exact decimal: {raw}")))
}

fn fields<const N: usize>(line: &str) -> Result<[&str; N], Stop> {
    let parts: Vec<_> = line.split(',').collect();
    parts.try_into().map_err(|_| Stop::bad(format!("expected {N} fields: {line}")))
}

/// "C000042" as the plain number 42, which is how the page's data files number unnamed companies.
fn plain(cid: &str) -> &str {
    cid.trim_start_matches('C').trim_start_matches('0')
}

/// Arguments: PPI-FG at the start and at the end, then one pipeline per line: its number, first-year
/// cost, last-year cost, first-year barrel-miles, last-year barrel-miles.
pub fn oil_index(mut args: Args<'_>) -> Answer {
    let (start, end) = (exact(args.text()?)?, exact(args.text()?)?);
    let refused = |e| Stop::refused(None, e);
    let mut rows = Vec::new();
    for line in args.rest() {
        let [id, cost0, cost1, miles0, miles1] = fields::<5>(line)?;
        let id: u32 = id.parse().map_err(|_| Stop::bad("bad pipeline number"))?;
        rows.push(KahnRow::new(format!("C{id:06}"), exact(cost0)?, exact(cost1)?, exact(miles0)?, exact(miles1)?).map_err(refused)?);
    }
    let input = KahnInput::new(rows, start, end, QuantileConvention::Type7).map_err(refused)?;
    let r = compute_kahn(&input).map_err(refused)?;
    let (a, s) = (r.annualized(), r.statistics());
    let n = |v: CanonicalF64| v.get().to_string();
    Ok(json::object([
        ("differential", n(r.differential_pp())),
        ("median", n(a.full_median)),
        ("mean", n(a.trimmed_mean)),
        ("weighted", n(a.weighted_trimmed_mean)),
        ("composite", n(a.mean)),
        ("ppi", n(a.ppi)),
        ("growth_median", n(s.full_median)),
        ("lower", n(r.lower_quantile().value())),
        ("upper", n(r.upper_quantile().value())),
        ("eligible", r.eligible_count().to_string()),
        ("retained", r.retained_count().to_string()),
        ("digest", json::text(&r.digest().to_hex())),
        ("rows", json::array(r.rows().iter().map(|row| {
            let g = row.growth();
            // Drawn, never compared: the kernel ranks and trims on the exact ratio.
            let x = g.numerator() as f64 / g.denominator() as f64;
            format!("[{},{x},{}]", plain(row.row().cid()), u8::from(row.retained()))
        }))),
    ]))
}

/// Arguments: the cut (Unix seconds), the source archive's SHA-256, then one filing per line: company
/// number, system number, year, filing time, and lines 16, 30, 32 and 34 (empty where nothing was filed).
pub fn gas_census(mut args: Args<'_>) -> Answer {
    let cut = Instant::from_unix_seconds(args.num()?);
    let snapshot = SourceSha256::parse_hex(args.text()?).map_err(|_| Stop::bad("bad archive hash"))?;
    let pin = |label: &str| SourceSha256::parse_hex(&hash(label.as_bytes()).to_hex()).map_err(|_| Stop::bad("bad pin"));
    let pins = CensusPins { snapshot, linkbase: pin("ferc-form-2 page 520 linkbase")?, tolerance_row: pin("max(1 Dth, 1e-6 of receipts)")? };
    let mut filings = Vec::new();
    for line in args.rest() {
        let [cid, system, year, published, l16, l30, l32, l34] = fields::<8>(line)?;
        let cid: u32 = cid.parse().map_err(|_| Stop::bad("bad company number"))?;
        let cell = |number: &str, raw: &str| -> Result<FiledDth, Stop> {
            Ok(if raw.is_empty() {
                FiledDth::Absent
            } else {
                FiledDth::Value { dth: exact(raw)?, fact: hash(format!("{line}#{number}").as_bytes()) }
            })
        };
        filings.push(Page520Filing {
            key: CensusKey {
                cid: ScopeId::parse(&format!("C{cid:06}")).map_err(|_| Stop::bad("company id"))?,
                year: year.parse().map_err(|_| Stop::bad("bad year"))?,
                system: FilingDimensionValue::Typed(format!("system {system}")),
            },
            filing_id: ScopeId::parse(&format!("f{published}")).map_err(|_| Stop::bad("filing id"))?,
            published: Instant::from_unix_seconds(published.parse().map_err(|_| Stop::bad("bad filing time"))?),
            source: snapshot,
            total_or_default_member: false,
            receipts_16: cell("16", l16)?,
            deliveries_30: cell("30", l30)?,
            lauf_32: cell("32", l32)?,
            filed_total_34: cell("34", l34)?,
        });
    }
    let result = run_page520(&filings, cut, pins).map_err(|e| Stop::refused(None, format!("{e:?}")))?;
    let whole = |v: Option<Rational>| v.map_or_else(|| "null".into(), |v| v.numerator().to_string());
    let flag = |v: Option<bool>| v.map_or("null", |v| if v { "1" } else { "0" });
    let tally = |t: &CensusTally| format!("[{},{}]", t.matched.len(), t.denominator.len());
    let rows = result.rows.iter().map(|(key, row)| {
        let f = &row.filing;
        let system = match &key.system {
            FilingDimensionValue::Typed(name) => name.trim_start_matches("system "),
            FilingDimensionValue::Explicit(_) => "0",
        };
        format!(
            "[{},{},{},{},{},{},{},{system}]",
            plain(key.cid.as_str()), key.year, whole(f.receipts_16.amount()), whole(f.deliveries_30.amount()),
            whole(f.lauf_32.amount()), flag(row.filed_arithmetic), u8::from(row.receipts_state == ReceiptsState::Positive),
        )
    });
    Ok(json::object([
        ("read", filings.len().to_string()),
        ("filed_arithmetic", tally(&result.filed_arithmetic)),
        ("complete_receipts", tally(&result.complete_receipts)),
        ("missing_line_32", result.missing_line_32.len().to_string()),
        ("rows", json::array(rows)),
    ]))
}
