//! Source-backed parser cases. The captured item is actual source text; all
//! capture/authority records and generated multi-form examples are synthetic.
#[path = "ecollection_common/mod.rs"]
mod common;

use common::*;
use fpline_harvest::ecollection::*;
use fpline_time::Instant;

const EXCERPT: &[u8] = include_bytes!("fixtures/ecollection/rss-2026-12-02-first-item.xml");

fn parsed(bytes: &[u8]) -> FeedSnapshot {
    FeedSnapshot::parse(bytes, capture(bytes, 1, 0, FeedScope::Current)).unwrap()
}

#[test]
fn actual_item_has_exact_timestamps_and_source_byte_locations() {
    let snapshot = parsed(EXCERPT);
    assert_eq!(snapshot, parsed(EXCERPT));
    assert!(snapshot.gaps().is_empty());
    assert_eq!(snapshot.items().len(), 1);
    let item = &snapshot.items()[0];
    assert_eq!(item.filing_id, "393407");
    assert_eq!(item.cid, "C000633");
    assert_eq!(item.form, FeedForm::Form6Q);
    assert_eq!(item.period, FeedPeriod::Quarter(3));
    assert_eq!(item.title, "Kinder Morgan Wink Pipeline LLC");
    assert_eq!(item.source_class, FeedSourceClass::Unknown);
    assert_eq!(item.publication.instant, Instant::from_unix_seconds(1_796_252_076));
    assert_eq!(item.order_time(), Some(item.publication.instant));
    assert_eq!(&EXCERPT[item.locator.bytes.clone()], item.raw_xml.as_bytes());
    assert_eq!(item.locator.record, 1);
    for descriptor in &item.files {
        let raw = std::str::from_utf8(&EXCERPT[descriptor.locator.bytes.clone()]).unwrap();
        assert!(raw.starts_with("<ferc:xbrlFile "));
        assert!(raw.contains(&descriptor.name));
        assert_eq!(descriptor.locator.record, 1);
    }
    assert_eq!(item.eligible_files().count(), 2);
    assert_eq!(item.metadata["CpaCertRequired"], "False");
    assert_eq!(item.metadata["PrivilegedAccessionNumber"], "");
    assert_eq!(item.submitted_on, "12/2/2026 5:54:36 PM");
    assert!(!format!("{snapshot:?}").contains("Kinder"));
}

#[test]
fn declared_form_profiles_keep_gas_and_electric_separate() {
    // These are declared source-schema examples, not a claim that the real
    // excerpt contains these forms or proves the planned 650-item census.
    let forms = [
        ("Form 1", FeedForm::Form1, false),
        ("Form 1-F", FeedForm::Form1F, false),
        ("Form 2", FeedForm::Form2, true),
        ("Form 2-A", FeedForm::Form2A, true),
        ("Form 3Q Gas", FeedForm::Form3QGas, true),
        ("Form 3Q Electric", FeedForm::Form3QElectric, false),
        ("Form 6", FeedForm::Form6, true),
        ("Form 6Q", FeedForm::Form6Q, true),
        ("Form 60", FeedForm::Form60, false),
        ("Form 714", FeedForm::Form714, false),
    ];
    let rows: Vec<_> = forms.iter().enumerate().map(|(index, (name, _, _))| {
        item(&(101 + index).to_string(), 1, "Accepted").replace(
            "<ferc:FormName>Form 6Q</ferc:FormName>",
            &format!("<ferc:FormName>{name}</ferc:FormName>"),
        )
    }).collect();
    let bytes = feed(&rows);
    let snapshot = parsed(&bytes);
    assert!(snapshot.gaps().is_empty());
    assert_eq!(snapshot.items().len(), forms.len());
    for (item, (name, form, targeted)) in snapshot.items().iter().zip(forms) {
        assert_eq!(item.form, form);
        assert_eq!(item.form_name, name);
        assert_eq!(item.form.downloads_in_scope(), targeted);
        assert_eq!(item.eligible_files().count(), if targeted { 2 } else { 0 });
        assert_eq!(item.source_class, FeedSourceClass::Unknown);
    }
    let ambiguous = feed(&[item("150", 1, "Accepted").replace("Form 6Q", "Form 3Q")]);
    let ambiguous = parsed(&ambiguous);
    assert!(ambiguous.items().is_empty());
    assert_eq!(ambiguous.gaps()[0].reason, FeedGapReason::UnknownForm);
}

#[test]
fn explicit_zone_offsets_resolve_calendar_boundaries_without_using_submitted_on() {
    let xml = std::str::from_utf8(EXCERPT).unwrap()
        .replace("Wed, 02 Dec 2026 17:54:36 -0500", "Thu, 03 Dec 2026 00:30:00 +0200")
        .replace("2026-12-02T17:54:36-05:00", "2026-12-02T22:30:00Z");
    let snapshot = parsed(xml.as_bytes());
    assert!(snapshot.gaps().is_empty());
    let row = &snapshot.items()[0];
    assert_eq!(row.publication.instant, Instant::from_unix_seconds(1_796_250_600));
    assert_eq!(row.order_time(), Some(row.publication.instant));
    assert_eq!(row.submitted_on, "12/2/2026 5:54:36 PM");

    for (before, after) in [
        ("Wed, 02 Dec 2026 17:54:36 -0500", "Tue, 02 Dec 2026 17:54:36 -0500"),
        ("Wed, 02 Dec 2026 17:54:36 -0500", "Wed, 02 Dec 2026 17:54:36 -0000"),
        ("2026-12-02T17:54:36-05:00", "2026-12-02T17:54:36-00:00"),
        ("2026-12-02T17:54:36-05:00", "2026-12-02T17:54:36.1-05:00"),
    ] {
        let xml = std::str::from_utf8(EXCERPT).unwrap().replace(before, after);
        let snapshot = parsed(xml.as_bytes());
        assert!(snapshot.items().is_empty());
        assert_eq!(snapshot.gaps()[0].reason, FeedGapReason::InvalidTimestamp);
    }
}

#[test]
fn official_download_profile_rejects_authority_path_and_filename_substitution() {
    let xml = std::str::from_utf8(EXCERPT).unwrap();
    for (before, after) in [
        ("https://ecollection.ferc.gov/api/DownloadDocument/", "http://ecollection.ferc.gov/api/DownloadDocument/"),
        ("https://ecollection.ferc.gov/api/DownloadDocument/", "https://ecollection.ferc.gov.evil.invalid/api/DownloadDocument/"),
        ("https://ecollection.ferc.gov/api/DownloadDocument/", "https://reader@ecollection.ferc.gov/api/DownloadDocument/"),
        ("https://ecollection.ferc.gov/api/DownloadDocument/", "https://ecollection.ferc.gov:443/api/DownloadDocument/"),
        ("/api/DownloadDocument/497388/1?", "/api/DownloadDocument/../497388/1?"),
        ("/api/DownloadDocument/497388/1?", "/api/DownloadDocument/497388/3?"),
        ("?filename=393407-C000633-Form_6Q-2026-Q3.xbrl", "?filename=other.xbrl"),
        ("?filename=393407-C000633-Form_6Q-2026-Q3.xbrl", "?filename=%252e%252e%252fsecret"),
        ("?filename=393407-C000633-Form_6Q-2026-Q3.xbrl", "?filename=393407-C000633-Form_6Q-2026-Q3.xbrl&amp;redirect=elsewhere"),
    ] {
        let altered = xml.replace(before, after);
        let snapshot = parsed(altered.as_bytes());
        assert!(snapshot.items().is_empty(), "unsafe descriptor was admitted");
        assert_eq!(snapshot.gaps().len(), 1);
        assert_eq!(snapshot.gaps()[0].reason, FeedGapReason::UnsafeDownloadUrl);
    }
}

#[test]
fn capture_identity_binds_scope_and_admission_independently_of_inventory() {
    let original = capture(EXCERPT, 1, 0, FeedScope::Current);
    let first = FeedSnapshot::parse(EXCERPT, original.clone()).unwrap();
    let mut changes = Vec::new();
    let mut changed = original.clone();
    changed.retrieved_at = at(1);
    changes.push(changed);
    let mut changed = original.clone();
    changed.admission.sequence = 2;
    changes.push(changed);
    let mut changed = original;
    changed.feed_scope = FeedScope::Month { year: 2026, month: 12 };
    changes.push(changed);
    for changed in changes {
        let parsed = FeedSnapshot::parse(EXCERPT, changed).unwrap();
        assert_eq!(parsed.inventory_digest(), first.inventory_digest());
        assert_ne!(parsed.fingerprint(), first.fingerprint());
    }
    let invalid = capture(EXCERPT, 1, 0, FeedScope::Month { year: 2026, month: 13 });
    assert_eq!(FeedSnapshot::parse(EXCERPT, invalid).unwrap_err(), FeedError::InvalidCapture);
}

#[test]
fn whole_xml_or_root_schema_errors_never_produce_partial_inventory() {
    let truncated = &EXCERPT[..EXCERPT.len() - 5];
    assert_eq!(
        FeedSnapshot::parse(truncated, capture(truncated, 1, 0, FeedScope::Current)).unwrap_err(),
        FeedError::InvalidXml,
    );
    let changed = std::str::from_utf8(EXCERPT).unwrap().replace("version=\"2.0\"", "version=\"9.0\"");
    assert_eq!(
        FeedSnapshot::parse(changed.as_bytes(), capture(changed.as_bytes(), 1, 0, FeedScope::Current)).unwrap_err(),
        FeedError::SchemaDrift,
    );
}
