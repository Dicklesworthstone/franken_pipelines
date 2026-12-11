#[path = "eia_common/mod.rs"]
mod common;
use common::*;
use fpline_harvest::eia::*;
use fpline_time::CivilDate;
use fpline_units::Rational;
use std::collections::BTreeMap;

fn parse(bytes: &[u8]) -> Result<WngsrReport, EiaError> { WngsrReport::parse(bytes, sha(bytes)) }
fn exact(n: i128, d: u128) -> Rational { Rational::new(n, d).unwrap() }

#[test]
fn real_report_profile_preserves_exact_grain_units_and_source_coordinates() {
    let bytes = csv(&report());
    let report = parse(&bytes).unwrap();
    assert_eq!(report, parse(&bytes).unwrap());
    assert_eq!(report.source_bytes(), bytes);
    assert_eq!(report.source_sha256(), sha(&bytes));
    assert_eq!(report.current_week(), CivilDate::new(2026, 11, 27).unwrap());
    assert_eq!(report.previous_week(), CivilDate::new(2026, 11, 20).unwrap());
    assert_eq!(report.year_ago_date(), CivilDate::new(2025, 11, 27).unwrap());
    assert_eq!(report.five_year_range(), (2021, 2025));
    let release = report.release();
    assert_eq!(release.reported_at.date(), CivilDate::new(2026, 12, 3).unwrap());
    assert_eq!((release.reported_at.time().hour(), release.reported_at.time().minute()), (10, 30));
    assert_eq!(release.timezone_label, "eastern time");
    let east = report.row(WngsrRegion::East).unwrap();
    assert_eq!(east.current_stock.number, ReportNumber::Exact { value: exact(2469, 2), decimal_places: 2 });
    assert_eq!(east.current_stock.unit, WngsrUnit::BillionCubicFeet);
    assert_eq!(east.current_stock.field.raw_token, "\"1,234.50\"");
    assert_eq!(east.current_stock.field.value, "1,234.50");
    assert_eq!(east.printed_stock_change().unwrap(), Some(exact(137, 4)));
    assert_eq!(east.implied_flow.unannotated_value().unwrap(), Some(exact(133, 4)));
    assert_ne!(east.net_change.number, east.implied_flow.number);
    assert_eq!(east.year_ago_percent_change.unit, WngsrUnit::Percent);
    assert_eq!(east.year_ago_percent_change.unannotated_value().unwrap(), Some(exact(469, 20)));
    assert_eq!(report.rows().len(), 8);
    assert_eq!(report.stock_observations().count(), 16);
    assert_eq!(report.stock_observations().filter(|o| o.role == WngsrRole::CurrentWeek).count(), 8);
    assert_eq!(report.row(WngsrRegion::SouthCentralSalt).unwrap().source_record.fields[0].value, "   Salt");
    for record in report.source_records() {
        assert!(record.bytes.end <= bytes.len());
        for field in &record.fields {
            assert_eq!(&bytes[field.bytes.clone()], field.raw_token.as_bytes());
        }
    }
    assert!(east.current_stock.locator.contains("record=8;column=2;bytes="));
    assert!(!format!("{report:?}").contains("1,234"));
}

#[test]
fn holiday_release_clock_and_century_boundary_are_source_driven() {
    let mut matrix = report();
    matrix[2][0] = "Released: November 25, 2026 at 12:00 p.m. (eastern time) for the Week Ending November 20, 2026".into();
    matrix[3][0] = "Next Release: December 3, 2026".into();
    matrix[5][13] = "Year Ago (11/20/25)".into();
    matrix[6][1] = "20-Nov-26".into(); matrix[6][4] = "13-Nov-26".into();
    let parsed = parse(&csv(&matrix)).unwrap();
    assert_eq!(parsed.release().reported_at.date().weekday().iso_number(), 3);
    assert_eq!(parsed.release().reported_at.time().hour(), 12);
    matrix[2][0] = "Released: January 7, 2100 at 12:00 a.m. (eastern time) for the Week Ending January 1, 2100".into();
    matrix[3][0] = "Next Release: January 14, 2100".into();
    matrix[5][13] = "Year Ago (01/01/99)".into();
    matrix[5][19] = "5-Year (2095-99) Average".into();
    matrix[6][1] = "1-Jan-00".into(); matrix[6][4] = "25-Dec-99".into();
    let parsed = parse(&csv(&matrix)).unwrap();
    assert_eq!(parsed.current_week().year(), 2100);
    assert_eq!(parsed.previous_week().year(), 2099);
    assert_eq!(parsed.year_ago_date().year(), 2099);
    assert_eq!(parsed.release().reported_at.time().hour(), 0);
    // The published comparison window is explicit source data. The parser
    // does not guess which year's window a calendar-boundary release uses.
    matrix[5][19] = "5-Year (2096-00) Average".into();
    assert_eq!(parse(&csv(&matrix)).unwrap().five_year_range(), (2096, 2100));
}

#[test]
fn missing_values_and_annotations_remain_visible_without_backfill_or_coercion() {
    for (token, missing) in [("", UnavailableNumber::Blank), ("NA", UnavailableNumber::NotAvailable),
        ("N/A", UnavailableNumber::NotAvailable), ("--", UnavailableNumber::Dash)] {
        let mut matrix = report(); matrix[7][1] = token.into();
        let parsed = parse(&csv(&matrix)).unwrap();
        let east = parsed.row(WngsrRegion::East).unwrap();
        assert_eq!(east.current_stock.number, ReportNumber::Unavailable(missing));
        assert_eq!(east.current_stock.unannotated_value().unwrap(), None);
        assert_eq!(east.printed_stock_change().unwrap(), None);
        assert_eq!(east.previous_stock.unannotated_value().unwrap(), Some(exact(4801, 4)));
    }
    let mut matrix = report(); matrix[7][2] = "R".into();
    matrix[7][3] = "Uninterpreted source note, with \"quote\"\r\ncontinuation".into();
    let parsed = parse(&csv(&matrix)).unwrap();
    let east = parsed.row(WngsrRegion::East).unwrap();
    assert_eq!(east.current_stock.annotations[0].value, "R");
    assert!(east.current_stock.annotations[1].value.contains("\r\n"));
    assert_eq!(east.current_stock.unannotated_value(), Err(EiaError::AnnotatedValue));
    assert_eq!(east.printed_stock_change(), Err(EiaError::AnnotatedValue));
}

#[test]
fn row_order_and_line_endings_preserve_observations_but_not_source_identity() {
    fn values(parsed: &WngsrReport) -> BTreeMap<(WngsrRegion, CivilDate), ReportNumber> {
        parsed.stock_observations().map(|o| ((o.region, o.week_ending), o.working_gas.number)).collect()
    }
    let original = parse(&csv(&report())).unwrap();
    let mut matrix = report(); matrix[7..15].reverse();
    let reordered = parse(&csv(&matrix)).unwrap();
    assert_eq!(values(&original), values(&reordered));
    assert_ne!(original.fingerprint(), reordered.fingerprint());
    let lf = String::from_utf8(csv(&report())).unwrap().replace("\r\n", "\n");
    let mut bom = vec![0xef, 0xbb, 0xbf]; bom.extend_from_slice(lf.as_bytes());
    let parsed = parse(&bom).unwrap();
    assert_eq!(values(&original), values(&parsed));
    assert_eq!(parsed.source_records()[0].fields[0].bytes.start, 3);
}

#[test]
fn duplicate_missing_and_unknown_regions_refuse_atomically() {
    let mut duplicate = report(); duplicate[8][0] = "East".into();
    assert_eq!(parse(&csv(&duplicate)).unwrap_err(), EiaError::DuplicateRegion);
    let mut unknown = report(); unknown[8][0] = "Other region".into();
    assert_eq!(parse(&csv(&unknown)).unwrap_err(), EiaError::SchemaDrift);
    let missing = csv(&report()[..14]);
    assert_eq!(parse(&missing).unwrap_err(), EiaError::IncompleteRegions);
    let headers_only = csv(&report()[..7]);
    assert_eq!(parse(&headers_only).unwrap_err(), EiaError::IncompleteRegions);
}

#[test]
fn changed_headers_shifted_columns_and_inconsistent_dates_refuse() {
    for (row, column, value) in [(4, 1, "Stocks in million (MMcf)"), (4, 2, "unexpected column"),
        (6, 7, "withdrawals (Bcf)"), (6, 1, "28-Nov-26"), (6, 4, "19-Nov-26"),
        (5, 13, "Year Ago (11/27/24)"), (5, 19, "5-Year (2020-25) Average")] {
        let mut matrix = report(); matrix[row][column] = value.into();
        assert!(matches!(parse(&csv(&matrix)), Err(EiaError::SchemaDrift | EiaError::InvalidDate)));
    }
    let mut matrix = report(); matrix[7].insert(1, String::new());
    assert_eq!(parse(&csv(&matrix)).unwrap_err(), EiaError::SchemaDrift);
    let mut matrix = report(); matrix[14][25] = "unmapped value".into();
    assert_eq!(parse(&csv(&matrix)).unwrap_err(), EiaError::SchemaDrift);
    let mut matrix = report(); matrix.push(vec!["Unexpected extra data table".into(), "42".into()]);
    assert_eq!(parse(&csv(&matrix)).unwrap_err(), EiaError::SchemaDrift);
}

#[test]
fn unsupported_or_impossible_release_clocks_refuse_without_zone_guessing() {
    for (old, new) in [("10:30 a.m.", "13:30 p.m."), ("10:30 a.m.", "10:60 a.m."),
        ("10:30 a.m.", "10:30 EST"), ("(eastern time)", "(UTC)"),
        ("December 3, 2026 at", "November 26, 2026 at"),
        ("for the Week Ending November 27", "for the Week Ending November 26")] {
        let mut matrix = report(); matrix[2][0] = matrix[2][0].replace(old, new);
        assert!(parse(&csv(&matrix)).is_err(), "{new}");
    }
    let mut matrix = report(); matrix[3][0] = "Next Release: December 2, 2026".into();
    assert_eq!(parse(&csv(&matrix)).unwrap_err(), EiaError::InvalidDate);
}

#[test]
fn exact_numeric_parser_rejects_bad_grouping_signs_floats_and_overflow() {
    for token in ["1,23", "12,34,567", "1234,567", "1,,234", "-1", "1.2.3", "NaN",
        "inf", "1e3", " 100", "100 ", "1.", "+", "١٢٣", "170141183460469231731687303715884105728"] {
        let mut matrix = report(); matrix[7][1] = token.into();
        assert_eq!(parse(&csv(&matrix)).unwrap_err(), EiaError::InvalidNumber, "{token}");
    }
    let mut matrix = report(); matrix[7][7] = "-1,234.50".into(); matrix[7][1] = "+0.00".into();
    let parsed = parse(&csv(&matrix)).unwrap();
    let east = parsed.row(WngsrRegion::East).unwrap();
    assert_eq!(east.net_change.unannotated_value().unwrap(), Some(exact(-2469, 2)));
    assert_eq!(east.current_stock.number, ReportNumber::Exact { value: Rational::ZERO, decimal_places: 2 });
}

#[test]
fn digest_and_csv_framing_fail_before_any_partial_report() {
    let bytes = csv(&report());
    let mut changed = bytes.clone(); changed[0] = b'X';
    assert_eq!(WngsrReport::parse(&changed, sha(&bytes)).unwrap_err(), EiaError::DigestMismatch);
    for malformed in [b"\xff".as_slice(), b"\"unterminated", b"a\0b", b"a\r", b"\"a\"unexpected"] {
        assert_eq!(parse(malformed).unwrap_err(), EiaError::InvalidCsv);
    }
    let oversized = vec![b'x'; MAX_EIA_BYTES + 1];
    assert_eq!(parse(&oversized).unwrap_err(), EiaError::Limit);
    let mut matrix = report(); matrix[7][3] = "x".repeat(MAX_EIA_FIELD_BYTES + 1);
    assert_eq!(parse(&csv(&matrix)).unwrap_err(), EiaError::Limit);
}
