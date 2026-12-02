//! Synthetic wire-format and revision tests. These capture pins are independent
//! of historical publisher releases and never qualify a notice vintage.
use fpline_filing::bls::{BlsError, decode_bls_months};
use fpline_regscreen::multiplier::{MonthlySet, ObservationStatus, SourcePin, SourcePinSpec};
use fpline_time::{AvailabilityTime, Instant, SupportedTime};
use fpline_units::{RuntimeId, WorldId, hash};
use fpline_xbrl::sha256::sha256_bytes;

const ID: &str = "WPUFD49207";
fn pin(raw: &[u8], vintage: &str) -> SourcePin {
    let at = Instant::from_unix_seconds(1_800_000_000);
    SourcePin::from_supplied(SourcePinSpec {
        world: WorldId::parse("shp.bls").unwrap(),
        receipt: RuntimeId::parse("rcpt_fixture").unwrap(),
        receipt_digest: hash(b"synthetic capture"),
        source_sha256: sha256_bytes(raw),
        locator: "synthetic response".into(), vintage: vintage.into(),
        publication_time: SupportedTime::at(at), available_to_decider: AvailabilityTime::at(at),
        sequence: 1,
    }).unwrap()
}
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
fn parse(raw: &str) -> Result<MonthlySet, BlsError> {
    decode_bls_months(raw.as_bytes(), &pin(raw.as_bytes(), "fixture-release-A"), ID, 2025)
}

#[test]
fn locates_exact_tokens_in_either_wrapper_without_inventing_finality() {
    for wrapped in [true, false] {
        // Include the annual average and a different seasonal series.
        let first = series("WPSFD49207", 1..=12);
        let requested = series(ID, (1..=13).rev());
        let raw = response(&format!("{first},{requested}"), wrapped);
        let set = parse(&raw).unwrap();
        assert_eq!(parse(&raw).unwrap().fingerprint(), set.fingerprint());
        let rows = &set.spec().observations;
        assert_eq!(rows.len(), 12);
        let prefix = if wrapped { "/Results/0" } else { "/Results" };
        for (i, row) in rows.iter().enumerate() {
            let month = i + 1;
            assert_eq!(usize::from(row.period.month()), month);
            assert_eq!(row.raw_token, format!("{month}.030"));
            assert_eq!(row.source.spec().locator, format!("bls.ppi.api-json@1:{prefix}/series/1/data/{}/value", 13-month));
            assert_eq!(row.source.spec().source_sha256, sha256_bytes(raw.as_bytes()));
            assert_eq!(row.status, if month == 12 { ObservationStatus::Preliminary } else { ObservationStatus::Unmarked });
        }
        let other = pin(raw.as_bytes(), "fixture-release-B");
        assert_ne!(decode_bls_months(raw.as_bytes(), &other, ID, 2025).unwrap().fingerprint(), set.fingerprint());
    }
}

#[test]
fn missing_periods_diagnostics_and_changed_source_bytes_cannot_reconstruct_a_year() {
    let full = series(ID, 1..=12);
    let raw = response(&full, false);
    let fixed = pin(raw.as_bytes(), "fixture-release-A");
    let altered = raw.replace("1.030", "1.040");
    assert_eq!(decode_bls_months(altered.as_bytes(), &fixed, ID, 2025), Err(BlsError::DigestMismatch));
    assert_eq!(parse(&response(&series("WPSFD49207", 1..=12), false)), Err(BlsError::MissingSeries));
    assert_eq!(parse(&response(&format!("{full},{full}"), false)), Err(BlsError::DuplicateSeries));
    assert!(parse(&response(&series(ID, (1..12).chain([13])), false)).is_err());
    assert!(parse(&response(&series(ID, (1..12).chain([11])), false)).is_err());
    assert_eq!(parse(&raw.replace(r#""message":[]"#, r#""message":["No Data Available"]"#)), Err(BlsError::PublisherDiagnostic));
    assert_eq!(parse(&raw.replace("REQUEST_SUCCEEDED", "REQUEST_FAILED")), Err(BlsError::PublisherDiagnostic));
    assert_eq!(parse(&raw.replace(r#""code":"P""#, r#""code":"X""#)), Err(BlsError::UnknownFootnote));
    assert!(parse(&raw.replace(r#""1.030""#, "1.030")).is_err());
}
