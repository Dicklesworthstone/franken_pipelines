//! Independent source-bound parser and disclosure regressions. The captured
//! excerpt is real source text; all surrounding authority metadata is synthetic.
#[path = "ecollection_common/mod.rs"]
mod common;

use common::*;
use fpline_claim::{RightsManifest, SourceRights};
use fpline_core::hash::hash;
use fpline_harvest::ecollection::*;
use fpline_time::Instant;
use std::collections::BTreeSet;

const EXCERPT: &[u8] = include_bytes!("fixtures/ecollection/rss-2026-12-02-first-item.xml");

fn parsed(bytes: &[u8]) -> FeedSnapshot {
    FeedSnapshot::parse(bytes, capture(bytes, 1, 0, FeedScope::Current)).unwrap()
}

fn without_descriptors(xml: &str) -> String {
    let mut output = xml.to_owned();
    while let Some(start) = output.find("<ferc:xbrlFile ") {
        let end = start + output[start..].find("/>").unwrap() + 2;
        output.replace_range(start..end, "");
    }
    output
}

#[test]
fn actual_source_excerpt_preserves_publication_descriptors_and_unknown_source_class() {
    let snapshot = parsed(EXCERPT);
    assert!(snapshot.gaps().is_empty());
    assert_eq!(snapshot.items().len(), 1);
    let item = &snapshot.items()[0];
    assert_eq!(item.filing_id, "393407");
    assert_eq!(item.cid, "C000633");
    assert_eq!(item.form, FeedForm::Form6Q);
    assert_eq!(item.period, FeedPeriod::Quarter(3));
    assert_eq!(item.year, 2026);
    assert_eq!(item.status, "Accepted");
    assert_eq!(item.source_class, FeedSourceClass::Unknown);
    let published = Instant::from_unix_seconds(1_796_252_076);
    assert_eq!(item.publication.instant, published);
    assert_eq!(item.updated.instant, published);
    assert_eq!(item.publication.raw, "Wed, 02 Dec 2026 17:54:36 -0500");
    assert_eq!(item.updated.raw, "2026-12-02T17:54:36-05:00");
    assert_eq!(item.order_time(), Some(published));
    assert_ne!(snapshot.capture().retrieved_at, published);
    assert_eq!(item.files.len(), 2);
    assert_eq!(
        item.files[0].url,
        "https://ecollection.ferc.gov/api/DownloadDocument/497388/1?filename=393407-C000633-Form_6Q-2026-Q3.xbrl",
    );
    assert_eq!(item.files[0].availability, "Public");
    assert_eq!(
        EXCERPT.get(item.locator.bytes.clone()),
        Some(item.raw_xml.as_bytes()),
    );
}

#[test]
fn display_html_neither_authorizes_nor_replaces_official_download_descriptors() {
    let xml = std::str::from_utf8(EXCERPT).unwrap();
    // The source description uses this differently cased host. Its HTML link
    // is intentionally poisoned while the actual machine descriptors stay put.
    let poisoned = xml.replace(
        "https://eCollection.ferc.gov/api/DownloadDocument/",
        "https://unrelated.invalid/download/",
    );
    let clean = parsed(EXCERPT);
    let changed = parsed(poisoned.as_bytes());
    assert_eq!(changed.items().len(), 1);
    assert_eq!(
        changed.items()[0].files.iter().map(|f| &f.url).collect::<Vec<_>>(),
        clean.items()[0].files.iter().map(|f| &f.url).collect::<Vec<_>>(),
    );
    let missing = without_descriptors(xml);
    let result = parsed(missing.as_bytes());
    assert!(result.items().is_empty());
    assert_eq!(result.gaps().len(), 1, "HTML links cannot silently fill the item gap");
}

#[test]
fn missing_cid_and_duplicate_identifier_are_explicit_gaps_between_usable_rows() {
    let missing = item("102", 2, "Accepted").replace("<ferc:CID>C000001</ferc:CID>", "");
    let duplicate = item("103", 3, "Accepted").replace(
        "<ferc:FilingID>103</ferc:FilingID>",
        "<ferc:FilingID>103</ferc:FilingID><ferc:FilingID>999</ferc:FilingID>",
    );
    let bytes = feed(&[item("104", 4, "Accepted"), duplicate, missing, item("101", 1, "Accepted")]);
    let snapshot = parsed(&bytes);
    assert_eq!(
        snapshot.items().iter().map(|i| i.filing_id.as_str()).collect::<BTreeSet<_>>(),
        BTreeSet::from(["101", "104"]),
    );
    assert_eq!(snapshot.gaps().len(), 2);
    assert_eq!(snapshot.source_order().len(), 4);
    for gap in snapshot.gaps() {
        assert!(bytes.get(gap.locator.bytes.clone()).is_some());
    }
}

#[test]
fn official_prefix_with_a_different_namespace_cannot_supply_filing_identity() {
    let bytes = feed(&[item("101", 1, "Accepted").replace(
        "xmlns:ferc=\"https://ferc.gov\"",
        "xmlns:ferc=\"https://unrelated.invalid\"",
    )]);
    match FeedSnapshot::parse(&bytes, capture(&bytes, 1, 0, FeedScope::Current)) {
        Err(_) => {}
        Ok(snapshot) => {
            assert!(snapshot.items().is_empty());
            assert_eq!(snapshot.gaps().len(), 1);
        }
    }
}

#[test]
fn conflicting_publication_clocks_are_preserved_without_invented_source_order() {
    let xml = std::str::from_utf8(EXCERPT).unwrap().replace(
        "<a10:updated>2026-12-02T17:54:36-05:00</a10:updated>",
        "<a10:updated>2026-12-02T17:55:36-05:00</a10:updated>",
    );
    let snapshot = parsed(xml.as_bytes());
    assert_eq!(snapshot.items().len(), 1);
    let item = &snapshot.items()[0];
    assert_eq!(item.publication.instant, Instant::from_unix_seconds(1_796_252_076));
    assert_eq!(item.updated.instant, Instant::from_unix_seconds(1_796_252_136));
    assert_eq!(item.order_time(), None);
    assert_eq!(snapshot.capture().retrieved_at, at(0));
}

#[test]
fn source_order_and_repeated_pages_do_not_change_the_semantic_inventory() {
    let a = item("101", 1, "Accepted");
    let b = item("102", 2, "Accepted");
    let first = snapshot(&[b.clone(), a.clone()], 1, 0, FeedScope::Current);
    let permuted = snapshot(&[a.clone(), b.clone()], 1, 0, FeedScope::Current);
    let repeated = snapshot(&[b.clone(), a.clone(), b, a], 1, 0, FeedScope::Current);
    assert_eq!(first.inventory_digest(), permuted.inventory_digest());
    assert_eq!(first.inventory_digest(), repeated.inventory_digest());
    assert_ne!(first.fingerprint(), permuted.fingerprint());
    assert_eq!(first.source_order().len(), 2);
    assert_eq!(repeated.source_order().len(), 4);
}

#[test]
fn source_hash_and_actual_raw_rights_are_required_before_parsing() {
    let mut bad_hash = capture(EXCERPT, 1, 0, FeedScope::Current);
    bad_hash.source_sha256 = sha(b"another synthetic feed");
    assert!(FeedSnapshot::parse(EXCERPT, bad_hash).is_err());

    let mut wrong_right = capture(EXCERPT, 1, 0, FeedScope::Current);
    wrong_right.admission.restrictions.rights = RightsManifest::new([SourceRights {
        source: hash(b"unrelated raw source"),
        terms: hash(b"synthetic eCollection fixture terms"),
    }]).unwrap();
    assert!(FeedSnapshot::parse(EXCERPT, wrong_right).is_err());

    let mut zero_terms = capture(EXCERPT, 1, 0, FeedScope::Current);
    zero_terms.admission.restrictions.rights = RightsManifest::new([SourceRights {
        source: fpline_core::Digest::from_bytes(*sha(EXCERPT).as_bytes()),
        terms: fpline_core::Digest::from_bytes([0; 32]),
    }]).unwrap();
    assert!(FeedSnapshot::parse(EXCERPT, zero_terms).is_err());
}

#[test]
fn bounded_xml_parser_refuses_doctypes_and_oversized_input() {
    let xml = std::str::from_utf8(EXCERPT).unwrap().replace(
        "<rss ",
        "<!DOCTYPE rss [<!ENTITY external SYSTEM \"file:///unavailable-synthetic-fixture\">]><rss ",
    );
    assert!(FeedSnapshot::parse(
        xml.as_bytes(), capture(xml.as_bytes(), 1, 0, FeedScope::Current)
    ).is_err());
    let oversized = vec![b' '; MAX_FEED_BYTES + 1];
    assert!(FeedSnapshot::parse(
        &oversized, capture(&oversized, 1, 0, FeedScope::Current)
    ).is_err());
}

