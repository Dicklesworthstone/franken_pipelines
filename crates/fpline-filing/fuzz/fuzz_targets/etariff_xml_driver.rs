//! The fuzz target and integration test exercise exactly the same parser path.
//! Retained seeds are synthetic grammar cases, not independent FERC captures.
use fpline_filing::etariff::{EtariffErrorKind, EtariffLimits, decode_etariff_with_limits, diff_etariff_exports};
use fpline_xbrl::xml::XmlLimits;

pub(crate) fn limits() -> EtariffLimits {
    EtariffLimits {
        xml: XmlLimits {
            max_input_bytes: 256 * 1024, max_depth: 16, max_nodes: 4096,
            max_attributes: 16_384, max_attributes_per_element: 32,
            max_content_nodes: 16_384, max_text_bytes: 1024 * 1024,
            max_owned_bytes: 2 * 1024 * 1024, max_name_bytes: 1024,
            max_namespace_entries: 16_384,
        },
        max_tariffs: 16, max_records: 512, max_metadata_bytes: 1024,
        max_field_bytes: 128 * 1024, max_retained_bytes: 1024 * 1024,
        max_payload_bytes: 128 * 1024, max_total_payload_bytes: 256 * 1024,
        max_rtf_depth: 32,
    }
}

pub(crate) fn fuzz_one_input(data: &[u8]) {
    if data.len() > 256 * 1024 { return; }
    let first = decode_etariff_with_limits(data, limits());
    let second = decode_etariff_with_limits(data, limits());
    assert_eq!(first, second, "eTariff parsing must be deterministic");
    if let Ok(document) = first {
        assert_eq!(document.source().as_bytes(), data);
        for tariff in document.tariffs() {
            assert!(document.raw_element(tariff.locator()).is_some());
            for field in tariff.fields().values() {
                assert!(document.raw_element(field.locator()).is_some());
                assert!(document.raw_token(field).is_some());
                assert_eq!(field.locator().source_sha256, document.source_sha256());
            }
            for record in tariff.records() {
                assert!(document.raw_element(record.locator()).is_some());
                for field in record.fields().values() {
                    assert!(document.raw_element(field.locator()).is_some());
                    assert!(document.raw_token(field).is_some());
                    assert_eq!(field.locator().source_sha256, document.source_sha256());
                }
            }
        }
        match diff_etariff_exports(&document, &document) {
            Ok(changes) => assert!(changes.is_empty()),
            Err(error) => assert!(matches!(error.kind,
                EtariffErrorKind::MissingIdentity | EtariffErrorKind::DuplicateIdentity)),
        }
    }
}
