//! The ceiling chain against the two worked examples FERC printed in the Federal Register.
//!
//! - FR 2024-24518 (Docket RM25-2-000), footnote 73: a $5.00 ceiling at June 30, 2021, through the
//!   four index multipliers at PPI-FG-0.21%, gives $6.13941 at June 30, 2025.
//! - FR 2025-20900, footnote 89: a $10 ceiling through the four reinstated PPI-FG+0.78% multipliers
//!   gives $12.748.
//!
//! Both footnotes are read from the Federal Register XML that BD-061's capture keeps under
//! `data/fixtures/bd-061/sources/documents/`. The bytes are checked against that capture's
//! `manifest.json` SHA-256 before anything is read, and the starting ceiling, the multipliers and the
//! printed answer all come from the footnote text.
//!
//! FERC multiplies straight through and prints the product to 5 or 3 decimals. `next` rounds each
//! index year to $0.0001. The year-by-year ceiling must therefore agree with the printed figure to
//! half a unit of the coarser of the two precisions. Separately, the exact product of the parsed
//! numbers must round to the printed figure, which shows the footnote was read correctly whatever the
//! kernel does. These are the Commission's own published examples, not BD-062's KA-RB-02 movement
//! fixtures.

use fpline_core::hash::{hash, sha256_bytes};
use fpline_money::{BasisDefinition, BasisRow, Ccy, LiqBasis, Price, Unit};
use fpline_tariff::{
    CeilingCents, CeilingOperand, CeilingRules, NoticeMultiplier, SourceIdentity,
    ceiling::{CEILING_SCALE, NOTICE_SCALE, next},
};
use fpline_units::{BasisId, KindAndBasis, Source};

const FR_2024_24518: &[u8] =
    include_bytes!("../../../data/fixtures/bd-061/sources/documents/2024-24518.xml");
const FR_2025_20900: &[u8] =
    include_bytes!("../../../data/fixtures/bd-061/sources/documents/2025-20900.xml");
/// `data/fixtures/bd-061/sources/manifest.json`, the requests for `documents/2024-24518.xml` and
/// `documents/2025-20900.xml`.
const PINS: [(&str, &[u8], &str); 2] = [
    ("2024-24518", FR_2024_24518, "6ecf9fbb4ba1c1d0ebcda7036e3dbacff64e8710b3c29c0529b2f8677d1be107"),
    ("2025-20900", FR_2025_20900, "f7b60e67bdc16fdd275f40bb7de9252082aa2d32f164d306f8eb0cdaac8a4a09"),
];

/// A decimal as written: its digits without the point, and how many follow the point.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct Written {
    mantissa: i128,
    scale: u32,
}

fn written(raw: &str) -> Written {
    let (whole, fraction) = raw.split_once('.').unwrap_or((raw, ""));
    assert!(!whole.is_empty() && whole.bytes().chain(fraction.bytes()).all(|b| b.is_ascii_digit()), "{raw}");
    Written {
        mantissa: format!("{whole}{fraction}").parse().unwrap(),
        scale: u32::try_from(fraction.len()).unwrap(),
    }
}

/// A worked example as the footnote states it.
struct Example {
    start: Written,
    multipliers: Vec<Written>,
    printed: Written,
}

fn hex(bytes: [u8; 32]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// The text of footnote `n`: the `<FTNT>` block that opens with `<SU>n</SU>`, tags removed and spaces
/// collapsed. The in-text reference mark uses the same element, so the block is chosen by position.
fn footnote(xml: &[u8], n: u32) -> String {
    let text = std::str::from_utf8(xml).unwrap();
    let mark = format!("<SU>{n}</SU>");
    let blocks: Vec<&str> = text
        .split("<FTNT>")
        .skip(1)
        .map(|block| &block[..block.find("</FTNT>").unwrap()])
        .filter(|block| block.trim_start().trim_start_matches("<P>").trim_start().starts_with(&mark))
        .collect();
    assert_eq!(blocks.len(), 1, "footnote {n}");
    let mut plain = String::new();
    let mut in_tag = false;
    for c in blocks[0].chars() {
        match c {
            '<' => in_tag = true,
            '>' => {
                in_tag = false;
                plain.push(' ');
            }
            _ if !in_tag => plain.push(c),
            _ => {}
        }
    }
    plain.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// The printed answer follows "would be $"; the arithmetic is the first parenthesised group after it.
fn example(note: &str) -> Example {
    let after = &note[note.find("would be $").expect("a stated ceiling") + "would be $".len()..];
    let printed = written(after.split(' ').next().unwrap());
    let open = after.find('(').expect("the stated arithmetic");
    let mut depth = 0;
    let close = after[open..]
        .char_indices()
        .find_map(|(i, c)| {
            depth += match c {
                '(' => 1,
                ')' => -1,
                _ => 0,
            };
            (depth == 0).then_some(open + i)
        })
        .unwrap();
    let arithmetic = &after[open..=close];
    let (left, right) = arithmetic.split_once('=').unwrap_or((arithmetic, ""));
    let numbers = |s: &str| -> Vec<Written> {
        s.split(|c: char| !(c.is_ascii_digit() || c == '.'))
            .map(|t| t.trim_matches('.'))
            .filter(|t| !t.is_empty())
            .map(written)
            .collect()
    };
    let mut left = numbers(left);
    let start = left.remove(0);
    // Footnote 89 repeats its answer after "="; it must be the one stated in the prose.
    for restated in numbers(right) {
        assert_eq!(restated, printed, "{note}");
    }
    Example { start, multipliers: left, printed }
}

fn source(name: &str) -> SourceIdentity {
    SourceIdentity::new(name, hash(name.as_bytes())).unwrap()
}

fn barrel() -> BasisRow {
    let citation = "test:barrel-basis";
    BasisRow::new(
        BasisId::new("BASE-BBL-60F-GSV").unwrap(),
        Unit::Barrel,
        BasisDefinition::Liquid(LiqBasis::Gsv60F),
        Source::new(citation, hash(citation.as_bytes())).unwrap(),
    )
    .unwrap()
}

/// One index year at a time, as `next` computes it, in USD 0.0001 per barrel.
fn year_by_year(start_units: i128, multipliers: &[Written]) -> i128 {
    multipliers.iter().fold(start_units, |units, m| {
        assert_eq!(m.scale, u32::from(NOTICE_SCALE), "a notice multiplier has six decimals");
        let row = barrel();
        let price = Price::new(Ccy::Usd, units, CEILING_SCALE, KindAndBasis {
            kind: "liq_volume",
            basis: row.id().clone(),
        })
        .unwrap();
        let prior = CeilingOperand::new(CeilingCents::from_price(price, row).unwrap(), source("test:prior"));
        let notice = NoticeMultiplier::from_decimal(m.mantissa, NOTICE_SCALE, source("test:notice")).unwrap();
        let out = next(&prior, &notice, &CeilingRules::v1()).unwrap();
        assert!(!out.rounding_tie(), "no year of these chains falls on a rounding tie");
        out.single_value().unwrap().units()
    })
}

fn pow10(n: u32) -> i128 {
    10_i128.pow(n)
}

/// `value / 10^from`, rounded half up to `to` decimals; refuses a tie, where the convention would matter.
fn round(value: i128, from: u32, to: u32) -> i128 {
    let unit = pow10(from - to);
    let (whole, rest) = (value / unit, value % unit);
    assert_ne!(rest * 2, unit, "a tie at the printed precision");
    whole + i128::from(rest * 2 > unit)
}

#[test]
fn the_captured_notices_are_the_bytes_the_capture_pinned() {
    for (name, bytes, pin) in PINS {
        assert_eq!(hex(sha256_bytes(bytes)), pin, "FR {name}");
    }
}

#[test]
fn the_ceiling_chain_matches_both_worked_examples_ferc_printed() {
    assert_eq!((CEILING_SCALE, NOTICE_SCALE), (4, 6));
    for (name, bytes, n, expected_start, expected_printed) in [
        ("2024-24518", FR_2024_24518, 73, (500, 2), (613_941, 5)),
        ("2025-20900", FR_2025_20900, 89, (10, 0), (12_748, 3)),
    ] {
        let example = example(&footnote(bytes, n));
        // Reading the footnote is itself under test: the starting ceiling and printed answer are
        // checked against the figures in its prose, and there are four index years.
        assert_eq!((example.start.mantissa, example.start.scale), (expected_start.0, expected_start.1), "FR {name}");
        assert_eq!((example.printed.mantissa, example.printed.scale), (expected_printed.0, expected_printed.1), "FR {name}");
        assert_eq!(example.multipliers.len(), 4, "FR {name}: July 2021 to June 2025");

        // The footnote's own arithmetic: the exact product rounds to the printed answer.
        let scale = example.start.scale + 6 * 4;
        let product = example.multipliers.iter().fold(example.start.mantissa, |p, m| p * m.mantissa);
        assert_eq!(round(product, scale, example.printed.scale), example.printed.mantissa, "FR {name}");

        // The product's year-by-year ceiling, against the printed answer, both at 5 decimals.
        let start_units = example.start.mantissa * pow10(4 - example.start.scale);
        let ceiling = year_by_year(start_units, &example.multipliers);
        let coarser = example.printed.scale.min(4);
        let half_unit = pow10(5 - coarser) / 2;
        let printed_at_5 = example.printed.mantissa * pow10(5 - example.printed.scale);
        assert!(
            (ceiling * 10 - printed_at_5).abs() <= half_unit,
            "FR {name}: ceiling {ceiling} (USD 0.0001) against the printed {printed_at_5} (USD 0.00001)"
        );
    }
}
