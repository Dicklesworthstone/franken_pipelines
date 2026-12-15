//! Synthetic wire-format and revision tests. These capture pins are independent
//! of historical publisher releases and never qualify a notice vintage.
use fpline_filing::bls::{BlsError, BlsObservation, decode_bls_months, decode_bls_year};
use fpline_units::Rational;
use fpline_xbrl::sha256::sha256_bytes;

const ID: &str = "WPUFD49207";
fn row(month: u8) -> String {
    let notes = if month == 12 {
        r#"[{"code":"P","text":"Preliminary. All indexes are subject to monthly revisions."}]"#
    } else { "[{}]" };
    format!(r#"{{"year":"2025","period":"M{month:02}","value":"{month}.030","footnotes":{notes}}}"#)
}
fn series(id: &str, months: impl IntoIterator<Item = u8>) -> String {
    let rows = months.into_iter().map(row).collect::<Vec<_>>().join(",");
    format!(r#"{{"seriesID":"{id}","data":[{rows}]}}"#)
}
fn response(series: &str, array_wrapper: bool) -> String {
    let mut result = format!(r#"{{"series":[{series}]}}"#);
    if array_wrapper { result = format!("[{result}]"); }
    format!(r#"{{"status":"REQUEST_SUCCEEDED","message":[],"Results":{result}}}"#)
}
fn parse(raw: &str) -> Result<Vec<BlsObservation>, BlsError> {
    decode_bls_months(raw.as_bytes(), sha256_bytes(raw.as_bytes()), ID, 2025)
}

#[test]
fn a_single_bad_index_never_returns_a_partial_year() {
    let raw = response(&series(ID, 1..=12), false);
    for bad in ["", "N/A", "NaN", "1e4", "0", "-0.1", "0.000", " 1", "1 ", ".5", "2.", "1,200",
        "170141183460469231731687303715884105728", "0.000000000000000000000000000000000000001"] {
        let changed = raw.replace("12.030", bad);
        assert_eq!(parse(&changed), Err(BlsError::InvalidIndex), "admitted {bad:?}");
    }
    let overflow = raw.replace("12.030", &i128::MAX.to_string());
    assert_eq!(parse(&overflow), Err(BlsError::MeanOverflow));
}

#[test]
fn annual_diagnostic_keeps_series_year_precision_and_revisions_separate() {
    let prior = (1..=12).map(row).collect::<Vec<_>>().join(",").replace("2025", "2024");
    let current = (1..=13).rev().map(row).collect::<Vec<_>>().join(",").replace("13.030", "N/A");
    let first = format!(r#"{{"seriesID":"{ID}","data":[{prior},{current}]}}"#);
    let adjusted = series("WPSFD49207", 1..=12).replace("12.030", "24.030");
    let raw = response(&format!("{first},{adjusted}"), true);
    let bytes = raw.as_bytes();
    let pin = sha256_bytes(bytes);
    let mean = Rational::new(653, 100).unwrap();
    let selected = decode_bls_year(bytes, pin, ID, 2025).unwrap();
    assert_eq!(selected.raw_monthly_mean, mean);
    assert_eq!(selected.observations, parse(&raw).unwrap());
    assert_eq!(selected.observations[11].raw_token, "12.030");
    assert!(selected.observations[11].preliminary);
    assert_eq!(decode_bls_year(bytes, pin, ID, 2024).unwrap().raw_monthly_mean, mean);
    assert_eq!(decode_bls_year(bytes, pin, "WPSFD49207", 2025).unwrap().raw_monthly_mean,
        Rational::new(753, 100).unwrap());
    let revision = raw.replacen("12.030", "12.031", 1);
    let revised = revision.as_bytes();
    assert_eq!(decode_bls_year(revised, pin, ID, 2024), Err(BlsError::DigestMismatch));
    assert_eq!(decode_bls_year(revised, sha256_bytes(revised), ID, 2024).unwrap().raw_monthly_mean,
        Rational::new(78_361, 12_000).unwrap());
    assert_eq!(decode_bls_year(revised, sha256_bytes(revised), ID, 2025).unwrap(), selected);
}
#[test]
fn locates_exact_tokens_in_either_wrapper_without_inventing_finality() {
    for wrapped in [true, false] {
        // Include the annual average and a different seasonal series.
        let first = series("WPSFD49207", 1..=12);
        let requested = series(ID, (1..=13).rev());
        let raw = response(&format!("{first},{requested}"), wrapped);
        let rows = parse(&raw).unwrap();
        assert_eq!(parse(&raw).unwrap(), rows);
        assert_eq!(rows.len(), 12);
        let prefix = if wrapped { "/Results/0" } else { "/Results" };
        for (i, row) in rows.iter().enumerate() {
            let month = i + 1;
            assert_eq!(usize::from(row.period.month()), month);
            assert_eq!(row.raw_token, format!("{month}.030"));
            assert_eq!(row.locator, format!("bls.ppi.api-json@1:{prefix}/series/1/data/{}/value", 13-month));
            assert_eq!(row.preliminary, month == 12);
        }
    }
}

#[test]
fn missing_periods_diagnostics_and_changed_source_bytes_cannot_reconstruct_a_year() {
    let full = series(ID, 1..=12);
    let raw = response(&full, false);
    // Whitespace is legal between tokens, never inside a number or literal.
    let indented = raw.replace(":{", ": \n {").replace(",\"", ", \t \"");
    assert_eq!(parse(&indented).unwrap(), parse(&raw).unwrap());
    assert!(parse(&raw.replace(r#""1.030""#, "1 2")).is_err());
    let fixed = sha256_bytes(raw.as_bytes());
    let altered = raw.replace("1.030", "1.040");
    assert_eq!(decode_bls_months(altered.as_bytes(), fixed, ID, 2025), Err(BlsError::DigestMismatch));
    assert_eq!(parse(&response(&series("WPSFD49207", 1..=12), false)), Err(BlsError::MissingSeries));
    assert_eq!(parse(&response(&format!("{full},{full}"), false)), Err(BlsError::DuplicateSeries));
    assert!(parse(&response(&series(ID, (1..12).chain([13])), false)).is_err());
    assert!(parse(&response(&series(ID, (1..12).chain([11])), false)).is_err());
    assert_eq!(parse(&raw.replace(r#""message":[]"#, r#""message":["No Data Available"]"#)), Err(BlsError::PublisherDiagnostic));
    assert_eq!(parse(&raw.replace("REQUEST_SUCCEEDED", "REQUEST_FAILED")), Err(BlsError::PublisherDiagnostic));
    assert_eq!(parse(&raw.replace(r#""code":"P""#, r#""code":"X""#)), Err(BlsError::UnknownFootnote));
    assert!(parse(&raw.replace(r#""1.030""#, "1.030")).is_err());
}
