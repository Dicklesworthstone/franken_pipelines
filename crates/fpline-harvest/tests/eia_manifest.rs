#[path = "eia_common/mod.rs"]
mod common;
use common::*;
use fpline_harvest::eia::*;
use fpline_formats::json::Value;
use fpline_time::{CivilDate, Instant};

fn parse(bytes: &[u8]) -> Result<BulkManifest, EiaError> { BulkManifest::parse(bytes, sha(bytes)) }

#[test]
fn actual_manifest_profile_selects_all_four_archives_and_retains_metadata() {
    let bytes = manifest(&["EBA", "NG", "PET", "STEO", "OTHER"]);
    let parsed = parse(&bytes).unwrap();
    assert_eq!(parsed, parse(&bytes).unwrap());
    assert_eq!(parsed.source_bytes(), bytes);
    assert_eq!(parsed.source_sha256(), sha(&bytes));
    assert_eq!(parsed.datasets().len(), 5);
    let selected = parsed.m0_archives().unwrap();
    assert_eq!(selected.iter().map(|entry| entry.id()).collect::<Vec<_>>(), M0_BULK_DATASETS);
    let gas = parsed.dataset("NG").unwrap();
    assert_eq!(gas.archive_url(), "https://www.eia.gov/opendata/bulk/NG.zip");
    assert_eq!(gas.locator(), "eia.bulk-manifest-json@1:/dataset/NG");
    assert_eq!(gas.last_updated().raw, "2026-12-03T16:13:51-05:00");
    assert_eq!(gas.last_updated().offset_seconds, -18000);
    let expected = Instant::from_utc(CivilDate::new(2026, 12, 3).unwrap(), 21, 13, 51).unwrap();
    assert_eq!(gas.last_updated().instant, expected);
    assert_eq!(gas.modified().instant, expected);
    assert_eq!(gas.metadata()["accessLevelComment"].as_str(), Some("Independent source admission still required"));
    assert_eq!(gas.metadata()["x-extra"].get("retained"), Some(&Value::String("yes".into())));
    assert!(!format!("{parsed:?}").contains("eia.gov"));
}

#[test]
fn dataset_key_permutation_preserves_descriptors_and_source_identity_is_separate() {
    let first = parse(&manifest(&["NG", "PET", "STEO", "EBA"])).unwrap();
    let second = parse(&manifest(&["EBA", "STEO", "PET", "NG"])).unwrap();
    assert_eq!(first.datasets(), second.datasets());
    assert_ne!(first.fingerprint(), second.fingerprint());
    for (id, entry) in first.datasets() {
        assert!(entry.same_archive_descriptor(second.dataset(id).unwrap()));
    }
    let changed = String::from_utf8(manifest(&["NG", "PET", "STEO", "EBA"])).unwrap()
        .replace("2026-12-03T16:13:51-05:00", "2026-12-03T16:13:52-05:00");
    let changed = parse(changed.as_bytes()).unwrap();
    assert!(!first.dataset("NG").unwrap().same_archive_descriptor(changed.dataset("NG").unwrap()));
    assert_eq!(first.dataset("NG").unwrap().modified(), changed.dataset("NG").unwrap().modified());
}

#[test]
fn an_incomplete_catalogue_is_not_returned_as_a_complete_archive_plan() {
    let partial = parse(&manifest(&["NG", "PET", "EBA"])).unwrap();
    assert_eq!(partial.m0_archives().unwrap_err(), EiaError::MissingDataset);
    assert!(partial.dataset("STEO").is_none());
    assert_eq!(parse(br#"{"dataset":{}}"#).unwrap_err(), EiaError::MissingDataset);
    assert_eq!(parse(br#"{"dataset":[]}"#).unwrap_err(), EiaError::SchemaDrift);
    assert_eq!(parse(br#"{"datasets":{}}"#).unwrap_err(), EiaError::SchemaDrift);
    let bytes = manifest(&["NG"]);
    assert!(parse(&bytes[..bytes.len()-1]).is_err());
}

#[test]
fn duplicate_keys_and_conflicting_identity_fields_refuse_before_selection() {
    let duplicate = format!("{{\"dataset\":{{{},{}}}}}", dataset("NG"), dataset("NG"));
    assert_eq!(parse(duplicate.as_bytes()).unwrap_err(), EiaError::DuplicateDataset);
    let duplicate_escape = duplicate.replacen("\"NG\":", "\"\\u004eG\":", 1);
    assert_eq!(parse(duplicate_escape.as_bytes()).unwrap_err(), EiaError::DuplicateDataset);
    let bytes = String::from_utf8(manifest(&["NG"])).unwrap();
    let duplicate_field = bytes.replace("\"identifier\":\"NG\"", "\"identifier\":\"NG\",\"identifier\":\"PET\"");
    assert_eq!(parse(duplicate_field.as_bytes()).unwrap_err(), EiaError::DuplicateDataset);
    for (before, after) in [("\"identifier\":\"NG\"", "\"identifier\":\"PET\""),
        ("\"data_set\":\"NG\"", "\"data_set\":\"PET\""),
        ("\"title\":\"Synthetic NG\"", "\"title\":null"),
        ("\"name\":\"Synthetic NG\"", "\"name\":\"\"")] {
        assert_eq!(parse(bytes.replace(before, after).as_bytes()).unwrap_err(), EiaError::SchemaDrift);
    }
}

#[test]
fn archive_descriptors_refuse_path_host_and_dataset_substitutions() {
    let bytes = String::from_utf8(manifest(&["NG"])).unwrap();
    for replacement in [
        "http://www.eia.gov/opendata/bulk/NG.zip",
        "https://www.eia.gov.evil.invalid/opendata/bulk/NG.zip",
        "https://reader@www.eia.gov/opendata/bulk/NG.zip",
        "https://www.eia.gov:443/opendata/bulk/NG.zip",
        "https://www.eia.gov/opendata/bulk/../NG.zip",
        "https://www.eia.gov/opendata/bulk/%2e%2e/NG.zip",
        "https://www.eia.gov/opendata/bulk/sub/NG.zip",
        "https://www.eia.gov/opendata/bulk/NG.zip?secret=key",
        "https://www.eia.gov/opendata/bulk/NG.zip#fragment",
        "https://www.eia.gov/opendata/bulk/PET.zip",
    ] {
        let altered = bytes.replace("https://www.eia.gov/opendata/bulk/NG.zip", replacement);
        assert_eq!(parse(altered.as_bytes()).unwrap_err(), EiaError::UnsafeArchiveUrl, "{replacement}");
    }
    // JSON slash escaping changes bytes, not the checked decoded endpoint.
    let escaped = bytes.replace("https://www.eia.gov/opendata/bulk/NG.zip",
        "https:\\/\\/www.eia.gov\\/opendata\\/bulk\\/NG.zip");
    assert_eq!(parse(escaped.as_bytes()).unwrap().dataset("NG").unwrap().archive_url(),
        "https://www.eia.gov/opendata/bulk/NG.zip");
}

#[test]
fn explicit_timestamp_offsets_cross_year_boundaries_without_host_timezone() {
    let timestamp = EiaTimestamp::parse("2027-01-01T00:15:00+02:30").unwrap();
    let expected = Instant::from_utc(CivilDate::new(2026, 12, 31).unwrap(), 21, 45, 0).unwrap();
    assert_eq!(timestamp.instant, expected);
    assert_eq!(timestamp.offset_seconds, 9000);
    for raw in ["2026-12-03T16:13:51", "2026-12-03T16:13:51-00:00", "2026-12-03T16:13:51.1Z",
        "2026-12-03T24:00:00Z", "2026-12-03T16:60:00Z", "2026-12-03T16:13:60Z",
        "2026-02-29T16:13:51Z", "2026-12-03T16:13:51+24:00", "2026-12-03T16:13:51+01:60",
        "2026-12-03T16:13:51 EST", "0001-01-01T00:00:00+01:00", "２０２６-12-03T16:13:51Z"] {
        assert_eq!(EiaTimestamp::parse(raw).unwrap_err(), EiaError::InvalidTimestamp, "{raw}");
    }
    assert!(EiaTimestamp::parse("2028-02-29T16:13:51Z").is_ok());
}

#[test]
fn pinned_bytes_limits_and_malformed_json_never_produce_partial_descriptors() {
    let bytes = manifest(&["NG"]);
    let mut changed = bytes.clone(); changed[0] = b'[';
    assert_eq!(BulkManifest::parse(&changed, sha(&bytes)).unwrap_err(), EiaError::DigestMismatch);
    for malformed in [b"{".as_slice(), b"\xff", b"{\"dataset\":{}} trailing", b"{\"dataset\":{\"NG\":NaN}}"] {
        assert_eq!(parse(malformed).unwrap_err(), EiaError::InvalidJson);
    }
    let oversized = vec![b' '; MAX_EIA_BYTES + 1];
    assert_eq!(parse(&oversized).unwrap_err(), EiaError::Limit);
}
