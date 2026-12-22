//! Retained real implementation sources, exercised with synthetic report bytes.
//! These tests do not constitute live source or first-disclosure qualification.
mod eia_common;
use eia_common::{csv, report, sha};
use fpline_core::{Digest, hash::sha256_bytes};
use fpline_harvest::eia::*;

#[test]
fn archived_implementations_are_exact_known_git_source_blobs() {
    // SHA-256 independently computed from the four real Git blobs in each
    // source_commit(), not from a hoped-for parser identity or a new rewrite.
    let archives: [([&[u8]; 4], [&str; 4]); 2] = [
        ([include_bytes!("../src/eia/parser_v1/mod.rs"), include_bytes!("../src/eia/parser_v1/csv.rs"),
            include_bytes!("../src/eia/parser_v1/wngsr.rs"), include_bytes!("../src/eia/parser_v1/manifest.rs")],
            ["0c00ddeb78f41955c5758588544f1073b3edc674c54ffcdbed49d49c0bd04aac",
                "f2ce692b1fe02658ffc96ffdb8118ab7760e522c343e20322ed14b26771871d4",
                "3ed5de8418bf11ddbb09d742d6bd5a592342b208eb16441b8ba616e731b1d3b3",
                "0b1c419f8dd055fd29056b059e32f6b2412239ef74a37f3c756bd14efaf1934a"]),
        ([include_bytes!("../src/eia/parser_v2/mod.rs"), include_bytes!("../src/eia/parser_v2/csv.rs"),
            include_bytes!("../src/eia/parser_v2/wngsr.rs"), include_bytes!("../src/eia/parser_v2/manifest.rs")],
            ["9849fc577cc96beaa93c46fb1f57edd3e2119e3b2ea72182f2d607c9e6f13401",
                "f2ce692b1fe02658ffc96ffdb8118ab7760e522c343e20322ed14b26771871d4",
                "3ed5de8418bf11ddbb09d742d6bd5a592342b208eb16441b8ba616e731b1d3b3",
                "0b1c419f8dd055fd29056b059e32f6b2412239ef74a37f3c756bd14efaf1934a"]),
    ];
    for (sources, expected) in archives {
        for (bytes, sha256) in sources.into_iter().zip(expected) {
            assert_eq!(Digest::from_bytes(sha256_bytes(bytes)).to_hex(), sha256);
        }
    }
    assert_ne!(EiaParserVersion::V1.fingerprint(), EiaParserVersion::V2.fingerprint());
    assert_eq!(parser_fingerprint(), EiaParserVersion::V2.fingerprint());
    for version in EiaParserVersion::SUPPORTED {
        assert_eq!(EiaParserVersion::from_fingerprint(version.fingerprint()), Some(version));
    }
    assert_eq!(EiaParserVersion::from_fingerprint(Digest::from_bytes([0; 32])), None);
    assert_eq!(EiaParserVersion::from_fingerprint(Digest::from_bytes([97; 32])), None);
}

#[test]
fn both_real_parsers_retain_every_number_annotation_token_and_coordinate() {
    let mut rows = report();
    rows[7][2] = "r".into(); rows[7][3] = "(1)".into();
    rows[8][1] = "NA".into(); rows[9][7] = "-".into(); rows[10][10] = String::new();
    rows[11][7] = "-12.50".into();
    let bytes = csv(&rows);
    let old = WngsrReport::parse_with_parser(&bytes, sha(&bytes), EiaParserVersion::V1).unwrap();
    let current = WngsrReport::parse(&bytes, sha(&bytes)).unwrap();
    assert_eq!(old.parser_version(), EiaParserVersion::V1);
    assert_eq!(current.parser_version(), EiaParserVersion::CURRENT);
    assert_ne!(old.fingerprint(), current.fingerprint());
    assert_eq!(old.source_sha256(), current.source_sha256());
    assert_eq!(old.source_bytes(), bytes);
    assert_eq!(old.source_bytes(), current.source_bytes());
    assert_eq!(old.release(), current.release());
    assert_eq!(old.next_release(), current.next_release());
    assert_eq!(old.current_week(), current.current_week());
    assert_eq!(old.previous_week(), current.previous_week());
    assert_eq!(old.year_ago_date(), current.year_ago_date());
    assert_eq!(old.five_year_range(), current.five_year_range());
    assert_eq!(old.rows(), current.rows());
    assert_eq!(old.source_records(), current.source_records());
    assert_eq!(old.stock_observations().collect::<Vec<_>>(), current.stock_observations().collect::<Vec<_>>());
    assert_eq!(old.row(WngsrRegion::East).unwrap().current_stock.unannotated_value(), Err(EiaError::AnnotatedValue));
}

#[test]
fn snapshot_replay_preserves_original_parser_identity_without_relaxing_source_pins() {
    let bytes = csv(&report());
    let capture = eia_common::history::capture(&bytes, 1, 10);
    let old = WngsrSnapshot::parse_with_parser(&bytes, capture.clone(), EiaParserVersion::V1).unwrap();
    let current = WngsrSnapshot::parse(&bytes, capture.clone()).unwrap();
    assert_ne!(old.fingerprint(), current.fingerprint());
    assert_eq!(old.capture(), current.capture());
    assert_eq!(old.material_sources(), current.material_sources());
    assert_eq!(old, WngsrSnapshot::parse_with_parser(&bytes, capture.clone(), EiaParserVersion::V1).unwrap());
    let mut changed = report(); changed[7][1] = "777".into();
    let changed = csv(&changed);
    for parser in EiaParserVersion::SUPPORTED {
        let error = WngsrSnapshot::parse_with_parser(&changed, capture.clone(), parser).unwrap_err();
        assert_eq!(error.refusal_code(), Some(247));
        let mut drift = report(); drift[6][7] = "some other quantity".into();
        let drift = csv(&drift);
        assert_eq!(WngsrReport::parse_with_parser(&drift, sha(&drift), parser).unwrap_err(), EiaError::SchemaDrift);
    }
}
