//! Synthetic conformance/negative cases for the published export grammar.
//! These are not independently captured official tariff oracles.
use fpline_filing::etariff::*;
use fpline_xbrl::sha256::sha256_bytes;

const EXPORT: &str = include_str!("../fuzz/corpus/etariff_xml/synthetic_export.xml");

fn field(document: &str, name: &str, value: &str) -> String {
    let start_tag = format!("<{name}>");
    let end_tag = format!("</{name}>");
    let start = document.find(&start_tag).expect("fixture field exists");
    let end = start + document[start..].find(&end_tag).expect("fixture field closes") + end_tag.len();
    let mut output = document.to_owned();
    output.replace_range(start..end, &format!("<{name}>{value}</{name}>"));
    output
}
fn record_fragment(document: &str) -> &str {
    let start = document.find("<record_data>").unwrap();
    let end = document.find("</record_data>").unwrap() + "</record_data>".len();
    &document[start..end]
}
fn duplicate_record(document: &str) -> String {
    document.replace("</record_data>", &format!("</record_data>\n{}", record_fragment(document)))
}
fn payload(document: &str, encoded: &str) -> String { field(document, "record_binary_data", encoded) }
fn error_kind(document: &str) -> EtariffErrorKind { decode_etariff(document.as_bytes()).unwrap_err().kind }

#[test]
fn real_wire_fields_decode_and_keep_source_tokens() {
    let doc = decode_etariff(EXPORT.as_bytes()).unwrap();
    assert_eq!(doc.source(), EXPORT);
    assert_eq!(doc.source_sha256(), sha256_bytes(EXPORT.as_bytes()));
    assert_eq!(doc.record_count(), 1);
    let tariff = &doc.tariffs()[0];
    assert_eq!(tariff.company_id(), Some("C001060"));
    let record = &tariff.records()[0];
    let key = tariff.record_key(record).unwrap();
    assert_eq!(key.company_id, "C001060");
    assert_eq!((key.tariff_id, key.record_id), (4, 11));
    assert_eq!((key.version.as_str(), key.option_code.as_str()), ("2.16.0", "A"));
    assert_eq!(record.field("record_current_status").unwrap().value(), Some("Suspended"));
    assert_eq!(record.field("current_effective_date").unwrap().value(), Some("2025-02-01"));
    let p = record.payload().unwrap();
    assert_eq!(p.kind(), EtariffPayloadKind::Rtf);
    assert_eq!(p.bytes(), br"{\rtf1\ansi Synthetic tariff text.}");
    assert_eq!(p.sha256(), sha256_bytes(p.bytes()));
    for f in tariff.fields().values().chain(record.fields().values()) {
        assert!(doc.raw_element(f.locator()).unwrap().starts_with('<'));
        assert!(doc.raw_token(f).is_some());
    }
}

#[test]
fn every_field_locator_rejects_altered_document_identity_or_range() {
    let doc = decode_etariff(EXPORT.as_bytes()).unwrap();
    let mut locator = doc.tariffs()[0].records()[0].locator().clone();
    locator.source_sha256[0] ^= 1;
    assert!(doc.raw_element(&locator).is_none());
    locator = doc.tariffs()[0].records()[0].locator().clone();
    locator.element_range.start += 1;
    assert!(doc.raw_element(&locator).is_none());
    locator = doc.tariffs()[0].records()[0].locator().clone();
    locator.element_path.push_str("/1");
    assert!(doc.raw_element(&locator).is_none());
}

#[test]
fn exact_filer_cid_lexical_token_kept() {
    let input = field(EXPORT, "company_id", "C00&#49;060");
    let doc = decode_etariff(input.as_bytes()).unwrap();
    let company = doc.tariffs()[0].field("company_id").unwrap();
    assert_eq!(company.value(), Some("C001060"));
    assert_eq!(doc.raw_token(company), Some("C00&#49;060"));
}

#[test]
fn absent_filer_is_unavailable_and_cannot_be_invented_for_a_diff() {
    let input = EXPORT.replace("    <company_id>C001060</company_id>\n", "");
    let doc = decode_etariff(input.as_bytes()).unwrap();
    assert!(doc.tariffs()[0].company_id().is_none());
    assert_eq!(diff_etariff_exports(&doc, &doc).unwrap_err().refusal_code(), Some(270));
}

#[test]
fn nil_filer_is_unavailable_and_not_copied_from_tariff_title() {
    let input = EXPORT.replace("<company_id>C001060</company_id>", "<company_id xsi:nil=\"true\"/>");
    let doc = decode_etariff(input.as_bytes()).unwrap();
    assert!(doc.tariffs()[0].company_id().is_none());
    assert!(doc.tariffs()[0].field("company_id").unwrap().is_nil());
}

#[test]
fn nil_and_blank_payload_and_text_are_distinct() {
    let nil = EXPORT.replace("<record_plain_text>Synthetic tariff text.</record_plain_text>",
        "<record_plain_text xsi:nil=\"true\"/>");
    let blank = field(EXPORT, "record_plain_text", "");
    let a = decode_etariff(nil.as_bytes()).unwrap();
    let b = decode_etariff(blank.as_bytes()).unwrap();
    assert!(a.tariffs()[0].records()[0].field("record_plain_text").unwrap().is_nil());
    assert_eq!(b.tariffs()[0].records()[0].field("record_plain_text").unwrap().value(), Some(""));
    let nil_payload = EXPORT.replace(
        &format!("<record_binary_data>{}</record_binary_data>",
            a.tariffs()[0].records()[0].field("record_binary_data").unwrap().value().unwrap()),
        "<record_binary_data xsi:nil=\"true\"/>");
    let blank_payload = payload(EXPORT, "");
    let c = decode_etariff(nil_payload.as_bytes()).unwrap();
    let d = decode_etariff(blank_payload.as_bytes()).unwrap();
    assert!(c.tariffs()[0].records()[0].payload().is_none());
    assert_eq!(d.tariffs()[0].records()[0].payload().unwrap().bytes(), &[]);
}

#[test]
fn nil_with_text_is_rejected() {
    let input = EXPORT.replace("<record_title>", "<record_title xsi:nil=\"true\">");
    assert_eq!(error_kind(&input), EtariffErrorKind::MalformedField);
}

#[test]
fn cdata_entities_comments_and_line_endings_preserve_raw_spans() {
    let input = field(EXPORT, "record_plain_text", "<![CDATA[A < B]]><!--marker-->&amp; C\r\nD");
    let doc = decode_etariff(input.as_bytes()).unwrap();
    let text = doc.tariffs()[0].records()[0].field("record_plain_text").unwrap();
    assert_eq!(text.value(), Some("A < B& C\nD"));
    assert_eq!(doc.raw_token(text), Some("<![CDATA[A < B]]><!--marker-->&amp; C\r\nD"));
}

#[test]
fn the_documented_capitalized_export_root_is_supported() {
    let input = EXPORT.replace("<document ", "<Document ").replace("</document>", "</Document>");
    assert_eq!(decode_etariff(input.as_bytes()).unwrap().record_count(), 1);
}

#[test]
fn changed_namespace_submission_schema_and_unknown_version_refuse_242() {
    for input in [
        EXPORT.replace(ETARIFF_EXPORT_NAMESPACE, "http://ferc.gov/etariff.xsd"),
        EXPORT.replace(ETARIFF_EXPORT_NAMESPACE, "https://ferc.gov/etariffExport.xsd"),
        field(EXPORT, "export_schema_version", "2"),
        field(EXPORT, "schema_version", "3"),
        EXPORT.replace("<export_schema_version>1</export_schema_version>", "<export_schema_version xsi:nil=\"true\"/>"),
    ] {
        assert_eq!(decode_etariff(input.as_bytes()).unwrap_err().refusal_code(), Some(242));
    }
}

#[test]
fn missing_field_and_unknown_field_cannot_be_silently_dropped() {
    for input in [
        EXPORT.replace("<record_current_status>Suspended</record_current_status>", ""),
        EXPORT.replace("</record_data>", "<invented_status>Effective</invented_status></record_data>"),
        EXPORT.replace("record_current_status", "record_new_status"),
    ] { assert_eq!(error_kind(&input), EtariffErrorKind::SchemaDrift); }
}

#[test]
fn duplicate_field_and_out_of_order_header_refuse() {
    let duplicate = EXPORT.replace("</record_id>", "</record_id><record_id>12</record_id>");
    assert_eq!(error_kind(&duplicate), EtariffErrorKind::SchemaDrift);
    let swapped = EXPORT.replace("    <tariff_id>4</tariff_id>\n    <tariff_title>Synthetic tariff</tariff_title>",
        "    <tariff_title>Synthetic tariff</tariff_title>\n    <tariff_id>4</tariff_id>");
    assert_eq!(error_kind(&swapped), EtariffErrorKind::SchemaDrift);
}

#[test]
fn nested_xml_is_not_accepted_as_a_string_field() {
    assert_eq!(error_kind(&field(EXPORT, "record_plain_text", "<b>not escaped</b>")),
        EtariffErrorKind::MalformedField);
}

#[test]
fn wrong_attribute_or_foreign_namespace_is_not_ignored() {
    let attr = EXPORT.replace("<record_title>", "<record_title invented=\"true\">");
    assert_eq!(error_kind(&attr), EtariffErrorKind::SchemaDrift);
    let namespace = EXPORT.replace("<record_title>", "<record_title xmlns=\"urn:other\">");
    assert_eq!(error_kind(&namespace), EtariffErrorKind::SchemaDrift);
}

#[test]
fn namespaces_are_expanded_and_schema_locations_are_inert() {
    let input = EXPORT.replace("<document ", "<e:document xmlns:e=\"http://ferc.gov/etariffExport.xsd\" xsi:schemaLocation=\"http://ferc.gov/etariffExport.xsd https://invalid.example/never-fetch.xsd\" ")
        .replace("</document>", "</e:document>");
    assert_eq!(decode_etariff(input.as_bytes()).unwrap().record_count(), 1);
}

#[test]
fn malformed_dates_and_integers_have_typed_errors() {
    for (name, value) in [
        ("proposed_effective_date", "2025-02-29"),
        ("current_effective_date", "2024-02-29+14:01"),
        ("ferc_order_date", "yesterday"),
        ("record_id", "1.0"), ("record_id", ""),
        ("record_id", "170141183460469231731687303715884105728"),
        ("tariff_export_date", "2025-02-03T24:01Z"),
        ("tariff_export_date", "2025-02-03T20:20.5Z"),
        ("tariff_export_date", "2025-02-03T20:20:60Z"),
    ] { assert_eq!(error_kind(&field(EXPORT, name, value)), EtariffErrorKind::MalformedField, "{name} {value}"); }
}

#[test]
fn exact_dates_and_timestamp_lexemes_are_retained_without_publication_inference() {
    for value in ["2025-02-03T20:20Z", "2025-02-03T20:20:01.123456789-05:00", "2025-02-03T24:00:00Z"] {
        let input = field(EXPORT, "tariff_export_date", value);
        let doc = decode_etariff(input.as_bytes()).unwrap();
        assert_eq!(doc.tariffs()[0].field("tariff_export_date").unwrap().value(), Some(value));
    }
    let input = field(EXPORT, "current_effective_date", "9998-12-31");
    assert_eq!(decode_etariff(input.as_bytes()).unwrap().tariffs()[0].records()[0]
        .field("current_effective_date").unwrap().value(), Some("9998-12-31"));
}

#[test]
fn source_status_and_change_type_are_never_upgraded_to_effective_authority() {
    let input = field(&field(EXPORT, "record_current_status", "A future staff status"), "record_change_type", "WITHDRAW");
    let doc = decode_etariff(input.as_bytes()).unwrap();
    let record = &doc.tariffs()[0].records()[0];
    assert_eq!(record.field("record_current_status").unwrap().value(), Some("A future staff status"));
    assert_eq!(record.field("ferc_action_status").unwrap().value(), Some("Suspended"));
    assert_eq!(record.field("record_change_type").unwrap().value(), Some("WITHDRAW"));
}

#[test]
fn payload_hash_is_of_decoded_exact_bytes() {
    for (encoded, bytes) in [("YQ==", &b"a"[..]), ("YWI=", &b"ab"[..]), ("YWJj", &b"abc"[..]), (" Y W\r\nJj\t", &b"abc"[..])] {
        let input = payload(EXPORT, encoded);
        let doc = decode_etariff(input.as_bytes()).unwrap();
        let p = doc.tariffs()[0].records()[0].payload().unwrap();
        assert_eq!(p.bytes(), bytes);
        assert_eq!(p.sha256(), sha256_bytes(bytes));
        assert_eq!(p.kind(), EtariffPayloadKind::Opaque);
    }
}

#[test]
fn bad_base64_padding_unused_bits_and_alphabet_refuse() {
    for encoded in ["YQ=", "Y===", "YQ==AAAA", "YR==", "YWJ=", "YW-J", "YWJj=", "====", "YQ==\u{a0}"] {
        assert_eq!(error_kind(&payload(EXPORT, encoded)), EtariffErrorKind::InvalidBase64, "{encoded:?}");
    }
}

#[test]
fn pdf_signature_is_preserved_without_asserting_document_validation() {
    let input = payload(EXPORT, "JVBERi0xLjcKc3ludGhldGlj");
    let doc = decode_etariff(input.as_bytes()).unwrap();
    let p = doc.tariffs()[0].records()[0].payload().unwrap();
    assert_eq!(p.bytes(), b"%PDF-1.7\nsynthetic");
    assert_eq!(p.kind(), EtariffPayloadKind::PdfSignature);
}

#[test]
fn rtf_group_escapes_hex_and_binary_spans_are_supported() {
    for encoded in [
        "e1xydGYxIHRleHQgXHsgYnJhY2UgXH0gXFwgc2xhc2h9",
        "e1xydGYxXGJpbjQge1x9fSB0YWlsfQ==", "e1xydGYxXCc0MX0=",
    ] {
        let input = payload(EXPORT, encoded);
        let doc = decode_etariff(input.as_bytes()).unwrap();
        assert_eq!(doc.tariffs()[0].records()[0].payload().unwrap().kind(), EtariffPayloadKind::Rtf);
    }
}

#[test]
fn unterminated_rtf_bad_hex_binary_lengths_and_trailing_data_refuse() {
    assert_eq!(error_kind(include_str!("../fuzz/corpus/etariff_xml/unterminated_rtf.xml")), EtariffErrorKind::InvalidRtf);
    for encoded in ["e1xydGYxXGJpbjk5IHh9", "e1xydGYxXGJpbi0xIHh9", "e1xydGYxXGJpbiB4fQ==",
        "e1xydGYxXCdHR30=", "e1xydGYxIHRleHR9anVuaw=="] {
        assert_eq!(error_kind(&payload(EXPORT, encoded)), EtariffErrorKind::InvalidRtf);
    }
}

#[test]
fn each_parse_limit_refuses_before_silent_truncation() {
    for (limits, resource) in [
        (EtariffLimits { max_tariffs: 0, ..EtariffLimits::default() }, EtariffResource::Tariffs),
        (EtariffLimits { max_records: 0, ..EtariffLimits::default() }, EtariffResource::Records),
        (EtariffLimits { max_metadata_bytes: 1, ..EtariffLimits::default() }, EtariffResource::MetadataBytes),
        (EtariffLimits { max_field_bytes: 1, ..EtariffLimits::default() }, EtariffResource::FieldBytes),
        (EtariffLimits { max_retained_bytes: 1, ..EtariffLimits::default() }, EtariffResource::RetainedBytes),
        (EtariffLimits { max_payload_bytes: 1, ..EtariffLimits::default() }, EtariffResource::PayloadBytes),
        (EtariffLimits { max_total_payload_bytes: 1, ..EtariffLimits::default() }, EtariffResource::TotalPayloadBytes),
        (EtariffLimits { max_rtf_depth: 0, ..EtariffLimits::default() }, EtariffResource::RtfDepth),
    ] {
        assert_eq!(decode_etariff_with_limits(EXPORT.as_bytes(), limits).unwrap_err().kind,
            EtariffErrorKind::ResourceLimit(resource));
    }
}

#[test]
fn exact_padded_payload_limit_and_aggregate_limit_work() {
    let input = payload(EXPORT, "YQ==");
    let limits = EtariffLimits { max_payload_bytes: 1, max_total_payload_bytes: 1, ..EtariffLimits::default() };
    assert_eq!(decode_etariff_with_limits(input.as_bytes(), limits).unwrap().record_count(), 1);
    let two = duplicate_record(&input);
    assert_eq!(decode_etariff_with_limits(two.as_bytes(), limits).unwrap_err().kind,
        EtariffErrorKind::ResourceLimit(EtariffResource::TotalPayloadBytes));
}

#[test]
fn dtd_entity_and_truncated_xml_are_typed_refusals() {
    for input in [
        include_str!("../fuzz/corpus/etariff_xml/forbidden_dtd.xml").to_owned(),
        field(EXPORT, "record_plain_text", "&unregistered;"),
        EXPORT[..EXPORT.len() - 10].to_owned(),
    ] { assert!(matches!(error_kind(&input), EtariffErrorKind::Xml(_))); }
}

#[test]
fn weekly_repeat_bytes_and_changed_export_time_do_not_invent_versions() {
    let input = field(EXPORT, "tariff_export_date", "2025-02-10T20:20Z");
    let a = decode_etariff(EXPORT.as_bytes()).unwrap();
    let b = decode_etariff(input.as_bytes()).unwrap();
    assert!(diff_etariff_exports(&a, &a).unwrap().is_empty());
    assert!(diff_etariff_exports(&a, &b).unwrap().is_empty());
    assert_ne!(a.source_sha256(), b.source_sha256());
}

#[test]
fn new_version_retains_old_version_and_does_not_infer_supersession() {
    let version = field(EXPORT, "record_version_num", "2.16.1");
    let input = EXPORT.replace("</record_data>", &format!("</record_data>\n{}", record_fragment(&version)));
    let a = decode_etariff(EXPORT.as_bytes()).unwrap();
    let b = decode_etariff(input.as_bytes()).unwrap();
    let delta = diff_etariff_exports(&a, &b).unwrap();
    assert_eq!(delta.len(), 1);
    match &delta[0] {
        EtariffChange::Added { key, .. } => assert_eq!(key.version, "2.16.1"),
        other => panic!("unexpected delta: {other:?}"),
    }
    assert_eq!(b.record_count(), 2);
    assert_eq!(a.tariffs()[0].records()[0].field("record_version_num").unwrap().value(), Some("2.16.0"));
}

#[test]
fn record_reordering_is_not_a_change() {
    let second = field(EXPORT, "record_id", "12");
    let left = EXPORT.replace(record_fragment(EXPORT), &format!("{}{}", record_fragment(EXPORT), record_fragment(&second)));
    let right = EXPORT.replace(record_fragment(EXPORT), &format!("{}{}", record_fragment(&second), record_fragment(EXPORT)));
    let a = decode_etariff(left.as_bytes()).unwrap();
    let b = decode_etariff(right.as_bytes()).unwrap();
    assert!(diff_etariff_exports(&a, &b).unwrap().is_empty());
}

#[test]
fn same_version_status_change_retains_both_source_witnesses() {
    let input = field(EXPORT, "record_current_status", "Accepted");
    let a = decode_etariff(EXPORT.as_bytes()).unwrap();
    let b = decode_etariff(input.as_bytes()).unwrap();
    let delta = diff_etariff_exports(&a, &b).unwrap();
    assert_eq!(delta.len(), 1);
    match &delta[0] {
        EtariffChange::Changed { before, after, .. } => {
            assert_eq!(before.source_sha256, a.source_sha256());
            assert_eq!(after.source_sha256, b.source_sha256());
            assert_ne!(before.content_sha256, after.content_sha256);
        }
        other => panic!("unexpected delta: {other:?}"),
    }
}

#[test]
fn missing_from_export_is_explicit_absence_without_withdrawal() {
    let input = EXPORT.replace(record_fragment(EXPORT), "");
    let a = decode_etariff(EXPORT.as_bytes()).unwrap();
    let b = decode_etariff(input.as_bytes()).unwrap();
    assert!(matches!(&diff_etariff_exports(&a, &b).unwrap()[..], [EtariffChange::AbsentFromExport { .. }]));
    assert_eq!(a.record_count(), 1);
}

#[test]
fn duplicate_identity_retains_occurrences_but_refuses_use_as_unique() {
    let input = duplicate_record(EXPORT);
    let doc = decode_etariff(input.as_bytes()).unwrap();
    assert_eq!(doc.record_count(), 2);
    assert_ne!(doc.tariffs()[0].records()[0].locator(), doc.tariffs()[0].records()[1].locator());
    assert_eq!(diff_etariff_exports(&doc, &doc).unwrap_err().refusal_code(), Some(207));
}

#[test]
fn option_sets_are_distinct_and_records_cannot_borrow_a_different_company() {
    let alternate = field(EXPORT, "option_code", "B");
    let input = EXPORT.replace("</record_data>", &format!("</record_data>{}", record_fragment(&alternate)));
    let doc = decode_etariff(input.as_bytes()).unwrap();
    assert!(diff_etariff_exports(&doc, &doc).unwrap().is_empty());
    let other = decode_etariff(EXPORT.as_bytes()).unwrap();
    assert_eq!(doc.tariffs()[0].record_key(&other.tariffs()[0].records()[0]).unwrap_err().kind,
        EtariffErrorKind::MissingIdentity);
}

#[test]
fn identical_input_has_identical_success_or_failure() {
    for input in [EXPORT, "<bad", "", include_str!("../fuzz/corpus/etariff_xml/unterminated_rtf.xml")] {
        assert_eq!(decode_etariff(input.as_bytes()), decode_etariff(input.as_bytes()));
    }
}

#[path = "../fuzz/fuzz_targets/etariff_xml_driver.rs"]
mod fuzz_driver;

#[test]
fn retained_fuzz_seeds_use_the_real_decoder_path() {
    for input in [EXPORT, include_str!("../fuzz/corpus/etariff_xml/forbidden_dtd.xml"),
        include_str!("../fuzz/corpus/etariff_xml/unterminated_rtf.xml")] {
        fuzz_driver::fuzz_one_input(input.as_bytes());
    }
}

#[test]
fn retained_export_reaches_success_under_fuzz_limits() {
    let parsed = decode_etariff_with_limits(EXPORT.as_bytes(), fuzz_driver::limits()).unwrap();
    assert_eq!(parsed.record_count(), 1);
    assert_eq!(parsed.tariffs()[0].records()[0].payload().unwrap().kind(), EtariffPayloadKind::Rtf);
}
