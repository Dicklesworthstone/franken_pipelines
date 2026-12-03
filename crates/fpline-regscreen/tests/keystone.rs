//! Synthetic boundary tests. Official CER and Form 6 pins are separate inputs.
use fpline_regscreen::{keystone::*, multiplier::{SourcePin, SourcePinSpec}};
use fpline_time::{AvailabilityTime, Instant, Month, SupportedTime};
use fpline_units::{Rational, RuntimeId, WorldId, hash};

fn fixture(year: i32) -> (SourcePin, Vec<CerFlow>) {
    let at = Instant::from_unix_seconds(100);
    let source = SourcePin::from_supplied(SourcePinSpec {
        world: WorldId::parse("shp.keystone").unwrap(),
        receipt: RuntimeId::parse("rcpt_keystone").unwrap(), receipt_digest: hash(b"synthetic receipt"),
        source_sha256: [12; 32], locator: "synthetic CER data file".into(), vintage: "v1".into(),
        publication_time: SupportedTime::at(at), available_to_decider: AvailabilityTime::at(at), sequence: 1,
    }).unwrap();
    let mut rows = Vec::new();
    for month in 1..=12 {
        for product in [Product::Light, Product::Heavy] {
            rows.push(CerFlow {
                source: source.fingerprint(), record: rows.len() as u64 + 1,
                period: Month::new(year, month).unwrap(), product, company: "synthetic company".into(),
                point: HASKETT.into(), trade_type: "Export".into(), direction: BorderDirection::IntoUnitedStates,
                unit: FlowUnit::ThousandCubicMetresPerDay,
                daily_token: if product == Product::Light { "0" } else { "1.0" }.into(),
            });
        }
    }
    (source, rows)
}

#[test]
fn leap_calendar_exact_basis_and_physical_reexpression() {
    for (year, days, feb) in [(2020, 366, 29), (2021, 365, 28)] {
        let (source, mut rows) = fixture(year);
        let volume = compare_volumes(year, "synthetic company", &source, &rows, Rational::ONE).unwrap();
        assert_eq!(volume.cubic_metres, Rational::from_integer(days * 1000));
        assert_eq!(volume.rows[2].calendar_days, feb);
        assert_eq!(volume.cubic_metres_per_barrel, Rational::from_decimal(158_987_294_928, 12).unwrap());
        assert_eq!(volume.cer_barrels.checked_mul(volume.cubic_metres_per_barrel).unwrap(), volume.cubic_metres);
        rows.reverse();
        assert_eq!(compare_volumes(year, "synthetic company", &source, &rows, Rational::ONE).unwrap(), volume);
        for row in &mut rows {
            row.unit = FlowUnit::CubicMetresPerDay;
            if row.product == Product::Heavy { row.daily_token = "1000".into(); }
        }
        assert_eq!(compare_volumes(year, "synthetic company", &source, &rows, Rational::ONE).unwrap().cer_barrels,
            volume.cer_barrels);
    }
}

#[test]
fn exact_tolerance_retains_both_signs_and_includes_equality() {
    let (source, rows) = fixture(2024);
    let compare = |filed| compare_volumes(2024, "synthetic company", &source, &rows, filed).unwrap();
    let barrels = compare(Rational::ONE).cer_barrels;
    for (millionths, pass) in [(989_999, false), (990_000, true), (1_000_000, true),
        (1_010_000, true), (1_010_001, false)] {
        let ratio = Rational::new(millionths, 1_000_000).unwrap();
        let result = compare(barrels.checked_div(ratio).unwrap());
        assert_eq!(result.signed_relative_residual, ratio.checked_sub(Rational::ONE).unwrap());
        assert_eq!(result.within_one_percent, pass);
    }
}

#[test]
fn mixed_coordinates_missing_or_padded_panels_cannot_pass() {
    let (source, rows) = fixture(2024);
    let reject = |rows: &[CerFlow]| compare_volumes(2024, "synthetic company", &source, rows, Rational::ONE).unwrap_err();
    assert_eq!(reject(&rows[1..]), KeystoneError::Incomplete);
    let mut duplicate = rows.clone(); duplicate[1].product = duplicate[0].product;
    assert_eq!(reject(&duplicate), KeystoneError::Duplicate);
    let mut duplicate = rows.clone(); duplicate[1].record = duplicate[0].record;
    assert_eq!(reject(&duplicate), KeystoneError::Duplicate);
    for change in 0..6 {
        let mut panel = rows.clone();
        match change {
            0 => panel[0].source = hash(b"another source vintage"),
            1 => panel[0].company = "different company".into(),
            2 => panel[0].point = "different key point".into(),
            3 => panel[0].trade_type = "Import".into(),
            4 => panel[0].direction = BorderDirection::IntoCanada,
            _ => panel[0].period = Month::new(2023, 1).unwrap(),
        }
        assert_eq!(reject(&panel), KeystoneError::SourceMismatch);
    }
}
