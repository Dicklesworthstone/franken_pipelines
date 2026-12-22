//! BD-196 lab compiler. Always writes to stdout, never to a real operator book.
#![forbid(unsafe_code)]
mod adjustment;
mod fuel;
mod page700;
mod recovery;
mod transport;
use fpline_core::hash::hash;
use fpline_fa_bridge::{native::*, *};
use fpline_formats::testlog::{Value as V, encode_sorted_json, parse_source_json};
use fpline_money::{Ccy, Money};
use fpline_units::Rational;
use std::{
    collections::BTreeMap,
    error::Error,
    fs,
    io::{Read, Write},
};

type Result<T> = std::result::Result<T, Box<dyn Error>>;
const PART201: &str = include_str!("../../../registries/charts/ferc_part_201.toml");
const PART352: &str = include_str!("../../../registries/charts/ferc_part_352.toml");
const ENTITY: &str = "ENT-RC1";
fn obj<const N: usize>(fields: [(&str, V); N]) -> V {
    V::Object(fields.into_iter().map(|(k, v)| (k.to_owned(), v)).collect())
}

fn chart_json(chart: &ChartOfAccounts) -> Result<V> {
    use StatementSection::*;
    let mut accounts = Vec::new();
    for row in chart.iter().filter(|r| r.leaf) {
        let ty = match row.statement.ok_or("chart partition missing")? {
            Asset | ContraAsset => "Asset",
            Liability => "Liability",
            Equity => "Equity",
            Revenue | OtherIncome | InterestCredit => "Revenue",
            Expense => "Expense",
        };
        accounts.push(obj([
            ("code", V::string(&row.code)),
            ("name", V::string(&row.name)),
            (
                "normal_balance",
                V::string(match row.normal_balance {
                    NormalBalance::Debit => "debit",
                    NormalBalance::Credit => "credit",
                }),
            ),
            ("unit", V::string("USD")),
            ("type", V::string(ty)),
        ]));
    }
    Ok(obj([("accounts", V::Array(accounts))]))
}

fn operation(amount: i128, debit: &str, credit: &str, name: &str) -> PostEntry {
    let leg = |account: &str, side| PostingLine {
        entity: ENTITY.into(),
        account: account.into(),
        side,
        amount: Money::new(Ccy::Usd, amount),
        dimensions: BTreeMap::new(),
        ecfr_citation: Some(format!("18 CFR Part 201 Account {account}")),
        memo: None,
    };
    PostEntry {
        description: name.into(),
        source_workflow: None,
        lines: vec![leg(debit, Side::Debit), leg(credit, Side::Credit)],
    }
}

// Exercise the real AFUDC and group depreciation code. Each scenario is
// a separate synthetic March book with a distinct amount and world.
fn month(
    sample: u32,
    secret: &str,
    receipts: Option<&str>,
    transport: Option<&transport::Summary>,
) -> Result<Vec<OutboxDocument>> {
    synthetic_month(sample, secret, receipts, transport, "af")
}

// Choose the source slot before sealing. Never rename a retained document.
fn synthetic_month(
    sample: u32,
    secret: &str,
    receipts: Option<&str>,
    transport: Option<&transport::Summary>,
    construction_slot: &str,
) -> Result<Vec<OutboxDocument>> {
    let x = i128::from(sample);
    let plant = 1_000_000_000 + x * 100_000;
    let dep = compute_monthly_depreciation(plant, plant, Rational::new(3, 100)?)?;
    let af = compute_afudc(&AfudcInput {
        average_cwip_cents: 10_000_000_000 + x * 100_000,
        ready_for_service_cents: 0,
        short_term_debt_cents: 2_000_000_000,
        short_term_rate: Rational::new(5, 100)?,
        long_term_debt_cents: 60_000_000_000,
        long_term_rate: Rational::new(55, 1000)?,
        common_equity_cents: 40_000_000_000,
        common_equity_rate: Rational::new(12, 100)?,
        preferred_stock_cents: 0,
        preferred_rate: Rational::new(0, 1)?,
        expansion_state: ExpansionState::Active,
        months_since_milestone: 1,
        cessation_window_months: 6,
    })?;
    let receipt = |amount| operation(amount, "131", "489.2", "Transportation receipts");
    let mut revenue = receipt(125_000_000 + x * 123);
    if let Some(s) = transport {
        if receipts.is_some() || sample != 0 {
            return Err("expected one March transport source".into());
        }
        revenue = receipt(i128::from(s.cents));
    } else if let Some(list) = receipts {
        let mut lines = Vec::new();
        for field in list.split(',') {
            let amount: i128 = field.parse()?;
            if lines.len() >= 128
                || !(1..=1_000_000_000_000).contains(&amount)
                || field != amount.to_string()
            {
                return Err("expected 1..64 positive transportation receipts in cents".into());
            }
            lines.extend(receipt(amount).lines);
        }
        revenue.lines = lines;
    }
    let entries = [
        ("rev", revenue),
        (
            "om",
            operation(
                37_500_000 + x * 47,
                "853",
                "131",
                "Compressor operating cost",
            ),
        ),
        (
            "dep",
            build_depreciation_entry(ENTITY, "403", dep.minor(), "Group depreciation")?,
        ),
        (
            construction_slot,
            build_afudc_post_entry(ENTITY, "P1", "Construction financing", &af)?
                .ok_or("empty AFUDC")?,
        ),
    ];
    let mut log = OutboxLog::new(secret)?;
    for (slot, entry) in entries {
        let mut source = format!("fpline.synthetic.march.v1/{sample}/{slot}");
        if let ("rev", Some(list)) = (slot, receipts) {
            source.push('/');
            source.push_str(&hash(list.as_bytes()).to_hex());
        }
        let workpaper_digest = if let ("rev", Some(s)) = (slot, transport) {
            source = s.marker();
            format!("blake3:{}", s.root)
        } else {
            format!("blake3:{}", hash(source.as_bytes()).to_hex())
        };
        let key = OutboxKey::parse(&format!(
            "fpline1:sim.w7kq2ma.{sample:08x}:fa.{slot}:RC:{ENTITY}.A:PM2026-03:g0"
        ))?;
        let doc = OutboxDocument::seal(
            OutboxBody {
                key,
                principal_scope: "operator".into(),
                preparer: "fixture".into(),
                effective_date: parse_civil_date_strict("2026-03-31")?,
                entry_class: EntryClass::Original,
                evidence_refs: vec![source],
                entry: Some(entry),
                workpaper: Some(WorkpaperBinding {
                    workpaper_digest: workpaper_digest.clone(),
                    expected_predecessor: "genesis".into(),
                    compat_version: "1".into(),
                }),
            },
            secret,
        )?;
        log.append_bound(doc, &workpaper_digest, "genesis")?;
    }
    Ok(log.documents().to_vec())
}

fn packet(
    docs: &[OutboxDocument],
    secret: &str,
    dest: &Destination,
    chart: &ChartOfAccounts,
) -> Result<V> {
    packet_with_source(docs, secret, dest, chart, None)
}

fn packet_with_source(
    docs: &[OutboxDocument],
    secret: &str,
    dest: &Destination,
    chart: &ChartOfAccounts,
    source: Option<&transport::Summary>,
) -> Result<V> {
    let period = docs.first().ok_or("empty input")?.body.key.period();
    let (fold, mut requests) =
        compile_month(docs, secret, chart, &period, PeriodStatus::Open, dest)?;
    transport::bind(docs, &mut requests, source)?;
    let mut rows = Vec::new();
    for req in requests {
        let digest = req.dispatch_digest()?;
        rows.push(obj([
            ("entry", V::string(req.expected_vid)),
            ("detail", req.detail),
            ("intent", req.intent),
            ("source", V::string(req.outbox_digest)),
            ("dispatch", V::string(digest)),
        ]));
    }
    fold_packet(docs, fold, rows)
}

fn signed_documents(docs: &[OutboxDocument]) -> Result<Vec<V>> {
    docs.iter()
        .map(|doc| -> Result<V> { Ok(parse_source_json(&doc.encode_json()?)?) })
        .collect()
}

fn fold_packet(docs: &[OutboxDocument], fold: ShadowFold, rows: Vec<V>) -> Result<V> {
    let balances = fold
        .trial_balance
        .iter()
        .map(|(k, v)| {
            obj([
                ("entity", V::string(&k.entity)),
                ("code", V::string(&k.account)),
                ("currency", V::string(&k.currency)),
                ("debits", V::string(v.debit_minor.to_string())),
                ("credits", V::string(v.credit_minor.to_string())),
            ])
        })
        .collect();
    let register = fold
        .register
        .iter()
        .map(|r| {
            obj([
                ("key", V::string(&r.key)),
                ("entity", V::string(&r.entity)),
                ("account", V::string(&r.account)),
                ("side", V::string(r.side.as_str())),
                ("currency", V::string(&r.currency)),
                ("minor", V::string(r.minor.to_string())),
                (
                    "dimensions",
                    V::Object(
                        r.dimensions
                            .iter()
                            .map(|(k, v)| (k.clone(), V::string(v)))
                            .collect(),
                    ),
                ),
            ])
        })
        .collect();
    Ok(obj([
        ("requests", V::Array(rows)),
        ("shadow", V::Array(balances)),
        ("register", V::Array(register)),
        ("outbox", V::Array(signed_documents(docs)?)),
        ("basis_state", V::string(fold.basis_state().as_str())),
        ("fold_digest", V::string(fold.fold_digest)),
        ("chart_digest", V::string(fold.chart_digest)),
    ]))
}

fn signing_input(mut input: impl Read) -> Result<String> {
    let mut secret = String::new();
    input.by_ref().take(4097).read_to_string(&mut secret)?;
    if secret.len() > 4096 || secret.trim().is_empty() {
        return Err("supply the outbox signing secret on stdin".into());
    }
    secret.truncate(secret.trim_end_matches(['\r', '\n']).len());
    Ok(secret)
}

fn run(args: &[String], input: impl Read) -> Result<V> {
    let chart = ChartOfAccounts::from_toml(PART201)?;
    match args {
        [op] if op == "fuel-activity" => fuel::compile(input),
        [op, before, after] if op == "transport-revision" => {
            let old = transport::Summary::read(before)?;
            let new = transport::Summary::read(after)?;
            if old.root == new.root {
                return Err("no transportation revision".into());
            }
            Ok(obj([("original",old.commitment()?),("revised",new.commitment()?)]))
        }
        [op, before, after, approval, proposal, paper] if op == "transport-adjustment" => {
            adjustment::revenue(&chart, &transport::Summary::read(before)?,
                &transport::Summary::read(after)?, [approval,proposal,paper], &signing_input(input)?)
        }
        [op, key, cents, approval, proposal, paper] if op == "adjustment" => adjustment::compile(
            &chart,
            key,
            cents.parse()?,
            approval,
            proposal,
            paper,
            &signing_input(input)?,
        ),
        [op, seed] if op == "recovery" => recovery::schedule(seed.parse()?),
        [op, book_id, year] if op == "page700" => {
            let dest = destination(book_id, "RC", "operator")?;
            page700::compile(&dest, year.parse()?, &signing_input(input)?)
        }
        [op, part] if op == "chart" => match part.as_str() {
            "201" => chart_json(&chart),
            "352" => chart_json(&ChartOfAccounts::from_toml(PART352)?),
            _ => Err("unknown chart".into()),
        },
        [op, sample] if op == "close-outbox" => {
            let secret = signing_input(input)?;
            let docs = synthetic_month(sample.parse()?, &secret, None, None, "close-afudc")?;
            Ok(V::Array(signed_documents(&docs)?))
        }
        [op, book_id, sample, rest @ ..] if op == "month" && rest.len() <= 1 => {
            let dest = destination(book_id, "RC", "operator")?;
            let secret = signing_input(input)?;
            let docs = month(sample.parse()?, &secret, rest.first().map(String::as_str), None)?;
            packet(&docs, &secret, &dest, &chart)
        }
        [op, id, file] if op == "month-transport" => {
            let source = transport::Summary::read(file)?;
            let dest = destination(id, "RC", "operator")?;
            let secret = signing_input(input)?;
            let docs = month(0, &secret, None, Some(&source))?;
            packet_with_source(&docs, &secret, &dest, &chart, Some(&source))
        }
        [op, id, book, operator, files @ ..]
            if matches!(op.as_str(), "compile" | "compile-oil" | "compile-transport") && !files.is_empty() =>
        {
            let (source, files) = if op == "compile-transport" {
                let [file, docs @ ..] = files else {
                    return Err("missing transportation source".into());
                };
                if docs.len() != 4 {
                    return Err("expected four signed March flows".into());
                }
                (Some(transport::Summary::read(file)?), docs)
            } else {
                (None, files)
            };
            let chart = if op == "compile-oil" {
                page700::chart()?
            } else {
                chart
            };
            let dest = destination(id, book, operator)?;
            let secret = signing_input(input)?;
            let mut log = OutboxLog::new(secret.as_str())?;
            let mut remaining = fpline_formats::testlog::MAX_RECORD_BYTES;
            for f in files {
                let mut buf = Vec::new();
                fs::File::open(f)?
                    .take(remaining as u64 + 1)
                    .read_to_end(&mut buf)?;
                remaining = remaining
                    .checked_sub(buf.len())
                    .ok_or("oversize outbox set")?;
                log.append_json_bytes(&buf)?;
            }
            packet_with_source(log.documents(), &secret, &dest, &chart, source.as_ref())
        }
        _ => Err(concat!(
            "expected chart 201|352, fuel-activity, month BOOK_ID SAMPLE [RECEIPTS_CSV], page700 BOOK_ID YEAR, recovery SEED, ",
            "adjustment KEY CENTS APPROVAL PROPOSAL WORKPAPER, ",
            "transport-revision BEFORE AFTER, transport-adjustment BEFORE AFTER APPROVAL PROPOSAL WORKPAPER, ",
            "close-outbox SAMPLE, month-transport BOOK_ID SOURCE, compile-transport BOOK_ID BOOK PRINCIPAL SOURCE OUTBOX..., ",
            "or compile|compile-oil BOOK_ID BOOK PRINCIPAL OUTBOX..."
        )
        .into()),
    }
}
fn destination(id: &str, book: &str, principal: &str) -> Result<Destination> {
    if id.len() != 32 || !id.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err("expected FA book ID".into());
    }
    Ok(Destination {
        book: book.into(),
        book_id: u128::from_str_radix(id, 16)?.to_be_bytes(),
        principal_scope: principal.into(),
        principal_vid: named_principal(principal)?,
    })
}
/// Run the isolated fixture compiler. The integration carrier and the
/// operator example use identical argument, stdin and stdout handling.
pub fn run_compiler() -> Result<()> {
    let result = run(
        &std::env::args().skip(1).collect::<Vec<_>>(),
        std::io::stdin().lock(),
    )?;
    std::io::stdout().write_all(&encode_sorted_json(&result)?)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn signed_march_and_fifty_samples() {
        let mut folds = std::collections::BTreeSet::new();
        for i in 0..50 {
            let p = run(
                &["month".into(), "01".repeat(16), i.to_string()],
                &b"test-only\n"[..],
            )
            .unwrap();
            assert_eq!(
                p.get("basis_state").unwrap().as_str(),
                Some("ShadowUncertified")
            );
            assert!(folds.insert(p.get("fold_digest").unwrap().as_str().unwrap().to_owned()));
            let Some(V::Array(rows)) = p.get("requests") else {
                panic!("missing requests")
            };
            assert_eq!(rows.len(), 4);
        }
    }

    #[test]
    fn repeated_receipts_keep_distinct_signed_lines() -> Result<()> {
        let compile = |list: &str| {
            run(
                &["month".into(), "01".repeat(16), "0".into(), list.into()],
                &b"test-only\n"[..],
            )
        };
        let packet = compile("123,123,456")?;
        let Some(V::Array(rows)) = packet.get("register") else {
            return Err("no signed register".into());
        };
        let values = rows
            .iter()
            .filter(|v| {
                v.get("account").and_then(V::as_str) == Some("131")
                    && v.get("side").and_then(V::as_str) == Some("debit")
            })
            .map(|v| v.get("minor").and_then(V::as_str))
            .collect::<Vec<_>>();
        assert_eq!(values, [Some("123"), Some("123"), Some("456")]);
        let Some(V::Array(trial)) = packet.get("shadow") else {
            return Err("no trial balance".into());
        };
        assert!(
            trial
                .iter()
                .any(|v| v.get("code").and_then(V::as_str) == Some("489.2")
                    && v.get("credits").and_then(V::as_str) == Some("702"))
        );
        assert!(compile(&["1"; 64].join(",")).is_ok());
        assert!(compile(&["1"; 65].join(",")).is_err());
        for wrong in ["", "1,", "0", "1.2", "-10", "01", "1000000000001"] {
            assert!(compile(wrong).is_err());
        }
        Ok(())
    }

    #[test]
    fn reject_overlong_or_missing_signing_input() {
        assert!(signing_input(&b" \n"[..]).is_err());
        assert!(signing_input(&[b'x'; 4097][..]).is_err());
        assert_eq!(signing_input(&b" a \r\n"[..]).unwrap(), " a ");
    }
}
