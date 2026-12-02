//! Shared real decoder path. Seeds are synthetic grammar cases; computing the
//! expected hash here admits fuzz input for parsing, not production evidence.
use fpline_filing::ecfr::{EcfrErrorKind, EcfrLimits, EcfrSource, decode_ecfr_with_limits};
use fpline_xbrl::sha256::sha256_bytes;
use fpline_xbrl::xml::XmlLimits;

pub(crate) fn source() -> EcfrSource {
    EcfrSource { title: 18, part: "284".into(), edition: "2026-11-25".parse().expect("valid fixed date") }
}

pub(crate) fn limits() -> EcfrLimits {
    EcfrLimits {
        xml: XmlLimits {
            max_input_bytes: 256 * 1024, max_depth: 16, max_nodes: 4096,
            max_attributes: 16_384, max_attributes_per_element: 32,
            max_content_nodes: 16_384, max_text_bytes: 1024 * 1024,
            max_owned_bytes: 2 * 1024 * 1024, max_name_bytes: 1024,
            max_namespace_entries: 16_384,
        },
        max_divisions: 1024, max_sections: 512, max_paragraphs: 2048,
        max_identity_bytes: 512, max_text_bytes: 128 * 1024, max_retained_bytes: 1024 * 1024,
    }
}

pub(crate) fn fuzz_one_input(data: &[u8]) {
    if data.len() > 256 * 1024 { return; }
    let pin = sha256_bytes(data);
    let first = decode_ecfr_with_limits(data, pin, &source(), limits());
    let second = decode_ecfr_with_limits(data, pin, &source(), limits());
    assert_eq!(first, second, "eCFR decode must be deterministic");
    if let Ok(document) = first {
        assert_eq!(document.source().as_bytes(), data);
        assert_eq!(document.source_sha256(), pin);
        for division in document.divisions() {
            assert!(document.raw_element(division.locator()).is_some());
            assert!(document.raw_content(division.locator()).is_some());
        }
        for section in document.sections() {
            match document.section(section.number()) {
                Ok(found) => assert_eq!(found, section),
                Err(error) => assert_eq!(error.kind, EcfrErrorKind::AmbiguousSection),
            }
            for text in section.heading().into_iter().chain(section.paragraphs()) {
                let raw = document.raw_element(text.locator()).expect("valid source locator");
                assert_eq!(sha256_bytes(raw.as_bytes()), text.raw_sha256());
                assert_eq!(sha256_bytes(text.text().as_bytes()), text.text_sha256());
            }
        }
    }
}
