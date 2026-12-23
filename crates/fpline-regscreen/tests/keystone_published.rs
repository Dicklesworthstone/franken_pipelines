//! BD-080: KA-RB-03 arithmetic over the numbers CER and Keystone actually published.
//!
//! The CER rows are a byte-exact excerpt of the live Keystone CSV. The Form 6
//! line 11 values were read by script from FERC's archived filings.
//! `fixtures/keystone/README.md` gives the provenance of both. The source pin is
//! synthetic, so this checks the arithmetic on real numbers. It is not the
//! KA-RB-03 gate run, which must use captures the daemon admitted.
//!
//! The expected cubic metres and residuals were computed separately with exact
//! rational arithmetic (Python `fractions`) over the same bytes and constant.
use fpline_regscreen::{keystone::*, multiplier::{SourcePin, SourcePinSpec}};
use fpline_time::{AvailabilityTime, Instant, Month, SupportedTime};
use fpline_units::{Rational, RuntimeId, WorldId, hash};

const EXCERPT: &[u8] = include_bytes!("fixtures/keystone/keystone-2020-2025-excerpt.csv");
const EXCERPT_BLAKE3: &str = "c99b883076435d95c119ac6c21ab7a4ed20618398a1003d92206eee85f33adb7";
const FORM6: &str = include_str!("fixtures/keystone/form6-line11.json");
/// CER restates this name on every row back to 2020 (see BD-080).
const COMPANY: &str = "South Bow GP (Canada) Ltd.";

/// Year, Form 6 line 11 barrels as filed, CER heavy+light cubic metres, exact signed residual.
const YEARS: [(i32, i128, i128, (i128, u128)); 6] = [
    (2020, 206_756_559, 32_821_440, (-1_046_375_500_654_849, 684_826_375_500_654_849)),
    (2021, 220_029_390, 34_962_190, (-123_047_004_737_087, 218_636_734_504_737_087)),
    (2022, 212_391_303, 33_759_210, (-173_098_545_900_233, 703_489_973_545_900_233)),
    (2023, 217_092_645, 34_597_130, (1_026_970_283_567_443, 431_437_154_716_432_557)),
    (2024, 229_108_209, 36_306_850, (-7_402_774_669_303_997, 2_276_580_899_669_303_997)),
    (2025, 213_192_975, 33_953_480, (13_296_728_885_743, 7_703_403_271_114_257)),
];

fn pin() -> SourcePin {
    let at = Instant::from_unix_seconds(100);
    SourcePin::from_supplied(SourcePinSpec {
        world: WorldId::parse("shp.keystone").unwrap(),
        receipt: RuntimeId::parse("rcpt_keystone").unwrap(), receipt_digest: hash(b"synthetic receipt"),
        source_sha256: [12; 32], locator: "CER Keystone excerpt, synthetic pin".into(), vintage: "v1".into(),
        publication_time: SupportedTime::at(at), available_to_decider: AvailabilityTime::at(at), sequence: 1,
    }).unwrap()
}

/// Splits one CSV record. The excerpt quotes only the key point and has no escaped quotes.
fn fields(line: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let mut rest = line;
    loop {
        if let Some(quoted) = rest.strip_prefix('"') {
            let end = quoted.find('"').expect("closing quote");
            out.push(&quoted[..end]);
            rest = &quoted[end + 1..];
        } else {
            let end = rest.find(',').unwrap_or(rest.len());
            out.push(&rest[..end]);
            rest = &rest[end..];
        }
        match rest.strip_prefix(',') {
            Some(next) => rest = next,
            None => return out,
        }
    }
}

/// The heavy and light rows keyed by year, and the number of `total` rows seen.
fn published(source: &SourcePin) -> (Vec<(i32, CerFlow)>, usize) {
    let text = std::str::from_utf8(EXCERPT).unwrap().strip_prefix('\u{feff}').expect("published BOM");
    let mut lines = text.split("\r\n");
    let header = fields(lines.next().unwrap());
    let col = |name: &str| header.iter().position(|h| *h == name).expect("published column");
    let (year, month, company, pipeline, point) =
        (col("Year"), col("Month"), col("Company"), col("Pipeline"), col("Key Point"));
    let (direction, trade, product, throughput) =
        (col("Direction Of Flow"), col("Trade Type"), col("Product"), col("Throughput (1000 m3/d)"));
    let mut rows = Vec::new();
    let mut totals = 0;
    for (index, line) in lines.enumerate() {
        if line.is_empty() { continue; }
        let f = fields(line);
        assert_eq!(f.len(), header.len());
        if f[product] == "total" {
            assert!(f[throughput].is_empty(), "a published total row carries no throughput");
            totals += 1;
            continue;
        }
        let kind = [("domestic heavy", Product::Heavy), ("domestic light", Product::Light)]
            .into_iter().find(|(name, _)| *name == f[product]).map(|(_, kind)| kind)
            .expect("only heavy, light and total rows are published");
        assert_eq!((f[company], f[pipeline], f[point], f[direction], f[trade]),
            (COMPANY, "Keystone pipeline", HASKETT, "south", "export"));
        let y: i32 = f[year].parse().unwrap();
        rows.push((y, CerFlow {
            source: source.fingerprint(), record: index as u64 + 1,
            period: Month::new(y, f[month].parse().unwrap()).unwrap(), product: kind,
            company: f[company].into(), point: f[point].into(),
            // The typed flow carries regscreen's normalized trade and direction, as the
            // service resolver sets them after matching the published key exactly.
            trade_type: "Export".into(), direction: BorderDirection::IntoUnitedStates,
            unit: FlowUnit::ThousandCubicMetresPerDay, daily_token: f[throughput].into(),
        }));
    }
    (rows, totals)
}

fn year_rows(rows: &[(i32, CerFlow)], year: i32) -> Vec<CerFlow> {
    rows.iter().filter(|(y, _)| *y == year).map(|(_, row)| row.clone()).collect()
}

#[test]
fn published_keystone_panel_reconciles_with_form_6_line_11_in_every_year() {
    assert_eq!(hash(EXCERPT).to_hex(), EXCERPT_BLAKE3);
    let source = pin();
    let (rows, totals) = published(&source);
    assert_eq!((rows.len(), totals), (144, 72));
    for (year, filed, cubic_metres, (numerator, denominator)) in YEARS {
        assert!(FORM6.contains(&format!("\"year\": {year},\n   \"value\": \"{filed}\"")),
            "{year} filed value must match fixtures/keystone/form6-line11.json");
        let volume = compare_volumes(year, COMPANY, &source, &year_rows(&rows, year), Rational::from_integer(filed))
            .unwrap();
        assert_eq!(volume.rows.len(), 24);
        assert_eq!(volume.cubic_metres, Rational::from_integer(cubic_metres));
        assert_eq!(volume.cer_barrels.checked_mul(volume.cubic_metres_per_barrel).unwrap(), volume.cubic_metres);
        assert_eq!(volume.signed_relative_residual, Rational::new(numerator, denominator).unwrap());
        assert!(volume.within_one_percent, "{year} must reconcile within 1%");
    }
}

#[test]
fn a_one_year_misalignment_falls_outside_the_band_in_every_pairing() {
    let source = pin();
    let (rows, _) = published(&source);
    let mut pairings = 0;
    for (year, _, _, _) in YEARS {
        for (other, filed, _, _) in YEARS.into_iter().filter(|(other, ..)| other.abs_diff(year) == 1) {
            let volume = compare_volumes(year, COMPANY, &source, &year_rows(&rows, year), Rational::from_integer(filed))
                .unwrap();
            assert!(!volume.within_one_percent, "CER {year} against Form 6 {other} must not reconcile");
            pairings += 1;
        }
    }
    assert_eq!(pairings, 10);
}
