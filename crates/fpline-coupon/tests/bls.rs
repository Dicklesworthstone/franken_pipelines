#![cfg(feature = "m0-ratebase")]
//! Synthetic wire-format and revision tests. These capture pins are independent
//! of historical publisher releases and never qualify a notice vintage.
use fpline_coupon::bls::monthly_set;
use fpline_regscreen::multiplier::{ObservationStatus, SourcePin, SourcePinSpec};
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

#[test]
fn binds_the_bytes_vintage_and_row_coordinates_to_the_monthly_input() {
    let raw = response(&series(ID, (1..=13).rev()), false);
    let bytes = raw.as_bytes();
    let first = pin(bytes, "release-A");
    let set = monthly_set(bytes, &first, ID, 2025).unwrap();
    assert_eq!(set.spec().source, first);
    for (i, row) in set.spec().observations.iter().enumerate() {
        assert_eq!(row.source.spec().source_sha256, sha256_bytes(bytes));
        assert_eq!(row.source.spec().vintage, "release-A");
        assert_eq!(row.raw_token, format!("{}.030", i + 1));
        assert_eq!(row.status, if i == 11 { ObservationStatus::Preliminary } else { ObservationStatus::Unmarked });
    }
    assert_ne!(monthly_set(bytes, &pin(bytes, "release-B"), ID, 2025).unwrap().fingerprint(), set.fingerprint());
    let altered = raw.replace("1.030", "1.040");
    assert!(monthly_set(altered.as_bytes(), &first, ID, 2025).is_err());
}

#[test]
fn one_snapshot_replays_two_years_and_checks_the_notice_fingerprints_and_cut() {
    use fpline_coupon::bls::{ReplayError, reconstruct_from_captures};
    use fpline_regscreen::multiplier::*;
    use fpline_time::{CivilDate, TimeInterval};
    use fpline_units::{ClauseId, Rational, RoundingMode};
    use fpline_units::rate_basis::{RateBasisAuthority, RateBasisAuthorityStatus, RateBasisKnowledgeCut};

    let dates = |year| Instant::from_utc(CivilDate::new(year, 7, 1).unwrap(), 0, 0, 0).unwrap();
    let rows = (1..=12).map(row).collect::<Vec<_>>().join(",");
    let all = format!("{},{}", rows.replace("2025", "2024"), rows);
    let raw = response(&format!(r#"{{"seriesID":"{ID}","data":[{all}]}}"#), false);
    let bytes = raw.as_bytes();
    let capture = pin(bytes, "fixture-release");
    let past = monthly_set(bytes, &capture, ID, 2024).unwrap();
    let recent = monthly_set(bytes, &capture, ID, 2025).unwrap();
    let notice_bytes = b"synthetic operative notice";
    let notice = pin(notice_bytes, "notice-v1");
    let rule = PinnedRounding { id: "fixture.half_even".into(), mode: RoundingMode::HalfEven, source: notice.clone() };
    let spec = NoticeBasisSpec {
        context: NoticeContext {
            world: notice.spec().world.clone(),
            cut: RateBasisKnowledgeCut { anchor: RuntimeId::parse("anc_fixture").unwrap(), sequence: 1, at_unix_seconds: 1_800_000_000 },
            index_year: 2026, notice_version: "notice-v1".into(), accession: "fixture".into(), docket: "fixture".into(),
            effective: TimeInterval::new(dates(2026), dates(2027)).unwrap(), reporting_utc_offset_seconds: 0,
            notice_source: notice.clone(), selection_source: notice.clone(),
            authority: RateBasisAuthority { fact: RuntimeId::parse("lf_fixture").unwrap(),
                clause: ClauseId::parse("CLAUSE-fixture").unwrap(), status: RateBasisAuthorityStatus::Operative },
            history: Vec::new(),
        },
        series_id: ID.into(), monthly_calendar: MonthlyCalendar::CalendarYear,
        prior_monthly_set: past.fingerprint(), recent_monthly_set: recent.fingerprint(),
        annual_precision: AnnualPrecision::RoundedMonthlyMean { decimal_places: 2, rounding: rule.clone() },
        adjustment_token: "PPI-FG − 0.55%".into(), signed_adjustment: Rational::new(-11, 2000).unwrap(),
        adjustment_source: notice.clone(), multiplier_rounding: rule,
        published_multiplier_token: "0.994500".into(), published_multiplier_source: notice,
    };
    let basis = NoticeBasis::from_supplied(spec).unwrap();
    let matched = reconstruct_from_captures(&basis, (bytes, &capture), (bytes, &capture)).unwrap();
    assert_eq!(matched.matched_published_millionths().unwrap(), 994_500);
    let revised = pin(bytes, "other-release");
    assert_eq!(reconstruct_from_captures(&basis, (bytes, &capture), (bytes, &revised)),
        Err(ReplayError::Multiplier(MultiplierError::MonthlySetMismatch)));
    let mut future = capture.spec().clone();
    future.sequence = 2;
    let later = SourcePin::from_supplied(future).unwrap();
    assert_eq!(reconstruct_from_captures(&basis, (bytes, &later), (bytes, &capture)),
        Err(ReplayError::Multiplier(MultiplierError::AvailabilityLookahead)));
}
