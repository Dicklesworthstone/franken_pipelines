//! Synthetic source grammar cases. These are not independently captured eCFR
//! editions, publication evidence or KA-DATA-01 acceptance fixtures.

use fpline_filing::ecfr::{
    EcfrDivisionKind, EcfrErrorKind, EcfrLimits, EcfrResource, EcfrSource,
    decode_ecfr, decode_ecfr_with_limits,
};
use fpline_xbrl::sha256::sha256_bytes;
use fpline_xbrl::xml::{XmlErrorKind, XmlResource};

#[path = "../fuzz/fuzz_targets/ecfr_xml_driver.rs"]
mod ecfr_xml_driver;

const PART: &str = r#"<DIV5 N="284" TYPE="PART" NODE="unstable-source-key">
<HEAD>PART 284—Synthetic transport text</HEAD>
<AUTH>Authority: synthetic source credit, retained only.</AUTH>
<SOURCE>Source: a synthetic dated citation.</SOURCE>
<DIV6 N="A" TYPE="SUBPART"><HEAD>Subpart A</HEAD>
<DIV7 N="General" TYPE="SUBJGRP">
<DIV8 N="284.13" TYPE="SECTION">
<HEAD>§ 284.13 <I>Synthetic</I> reporting.</HEAD>
<P>(a) Gas &amp; oil <I>schedule</I><!-- not text -->&#xA0;records.</P>
<P>(1) First nested label.</P>
<P>(b) Another group.</P>
<P>(1) A repeated label is a distinct source paragraph.</P>
<EXTRACT><P-1>Quoted <B>text</B>.</P-1></EXTRACT>
<TABLE><ROW><ENT>Retained table cell.</ENT></ROW></TABLE>
<CITA>[Synthetic source credit.]</CITA>
</DIV8>
<DIV8 N="284.14" TYPE="SECTION"><HEAD>§ 284.14 [Reserved]</HEAD></DIV8>
</DIV7></DIV6>
<DIV9 N="Appendix A" TYPE="APPENDIX"><HEAD>Appendix A</HEAD><P>Appendix text.</P></DIV9>
</DIV5>"#;

const SECTION: &str = r#"<DIV8 N="284.13" TYPE="SECTION" hierarchy_metadata="{&quot;path&quot;:&quot;/on/_SUBSTITUTE_DATE_/title-18/section-284.13&quot;}"><HEAD>§ 284.13 Synthetic.</HEAD><P>(a) <I>First</I> &amp; second.</P></DIV8>"#;

fn source() -> EcfrSource { ecfr_xml_driver::source() }

fn decode(text: &str) -> fpline_filing::ecfr::EcfrDocument<'_> {
    decode_ecfr(text.as_bytes(), sha256_bytes(text.as_bytes()), &source()).expect("valid synthetic source")
}

fn failure(text: &str) -> fpline_filing::ecfr::EcfrError {
    decode_ecfr(text.as_bytes(), sha256_bytes(text.as_bytes()), &source()).expect_err("invalid synthetic source")
}

#[test]
fn processed_part_preserves_source_hierarchy_and_exact_text() {
    let document = decode(PART);
    assert_eq!(document.source(), PART);
    assert_eq!(document.source_sha256(), sha256_bytes(PART.as_bytes()));
    assert_eq!(document.identity(), &source());
    assert_eq!(document.sections().len(), 2);
    let divisions = document.divisions();
    assert_eq!(divisions.iter().map(|d| d.kind()).collect::<Vec<_>>(), vec![
        EcfrDivisionKind::Part, EcfrDivisionKind::Subpart, EcfrDivisionKind::SubjectGroup,
        EcfrDivisionKind::Section, EcfrDivisionKind::Section, EcfrDivisionKind::Appendix,
    ]);
    assert_eq!(divisions.iter().map(|d| d.parent()).collect::<Vec<_>>(),
        vec![None, Some(0), Some(1), Some(2), Some(2), Some(0)]);
    let section = document.section("284.13").expect("exact section");
    assert_eq!(section.division(), 3);
    assert_eq!(section.heading().expect("heading").text(), "§ 284.13 Synthetic reporting.");
    assert_eq!(section.paragraphs().len(), 5);
    let paragraph = section.paragraph(1).expect("first paragraph");
    assert_eq!(paragraph.text(), "(a) Gas & oil schedule\u{a0}records.");
    let raw = r#"<P>(a) Gas &amp; oil <I>schedule</I><!-- not text -->&#xA0;records.</P>"#;
    assert_eq!(document.raw_element(paragraph.locator()), Some(raw));
    assert_eq!(document.raw_content(paragraph.locator()),
        Some("(a) Gas &amp; oil <I>schedule</I><!-- not text -->&#xA0;records."));
    assert_eq!(paragraph.raw_sha256(), sha256_bytes(raw.as_bytes()));
    assert_eq!(paragraph.text_sha256(), sha256_bytes("(a) Gas & oil schedule\u{a0}records.".as_bytes()));
    assert_eq!(section.paragraph(5).expect("extract paragraph").text(), "Quoted text.");
    assert!(document.xml().nodes().iter().any(|node| node.name.local == "TABLE"));
    assert!(document.xml().nodes().iter().any(|node| node.name.local == "AUTH"));
    assert!(document.xml().nodes().iter().any(|node| node.name.local == "CITA"));
    assert!(document.section("284.14").expect("reserved section").paragraphs().is_empty());
}

#[test]
fn standalone_section_matches_observed_processed_versioner_shape() {
    let document = decode(SECTION);
    assert_eq!(document.divisions().len(), 1);
    assert_eq!(document.divisions()[0].kind(), EcfrDivisionKind::Section);
    assert_eq!(document.divisions()[0].parent(), None);
    assert_eq!(document.section("284.13").expect("section").paragraph(1).expect("paragraph").text(),
        "(a) First & second.");
    assert!(document.source().contains("_SUBSTITUTE_DATE_"));
}

#[test]
fn root_part_can_skip_subpart_and_subject_group_levels() {
    let document = decode(r#"<DIV5 N="284" TYPE="PART"><DIV8 N="284.1" TYPE="SECTION"><P>Value.</P></DIV8></DIV5>"#);
    assert_eq!(document.section("284.1").expect("section").paragraphs().len(), 1);
    assert_eq!(document.divisions()[1].parent(), Some(0));
}

#[test]
fn original_designation_and_prefix_independent_raw_paths_survive() {
    let text = SECTION.replace("N=\"284.13\"", "N=\" § 284.13 \"");
    let document = decode(&text);
    assert_eq!(document.divisions()[0].number(), " § 284.13 ");
    assert_eq!(document.sections()[0].number(), "284.13");
    assert_eq!(document.sections()[0].paragraphs()[0].locator().element_path, "/1/2");
}

#[test]
fn exact_occurrences_never_infer_flat_paragraph_nesting() {
    let document = decode(PART);
    let section = document.section("284.13").expect("section");
    assert_eq!(section.paragraph(2).expect("first (1)").text(), "(1) First nested label.");
    assert_eq!(section.paragraph(4).expect("second (1)").text(), "(1) A repeated label is a distinct source paragraph.");
    assert_ne!(section.paragraph(2).expect("first").locator(), section.paragraph(4).expect("second").locator());
    assert!(section.paragraph(0).is_none());
    assert!(section.paragraph(6).is_none());
    assert_eq!(document.section("284.13(a)").expect_err("not an exact section").kind, EcfrErrorKind::InvalidSelector);
}

#[test]
fn duplicates_remain_visible_and_always_refuse_arbitrary_selection() {
    let text = format!(r#"<DIV5 N="284" TYPE="PART">{SECTION}{SECTION}</DIV5>"#);
    let document = decode(&text);
    assert_eq!(document.sections().len(), 2);
    let error = document.section("284.13").expect_err("duplicate identity");
    assert_eq!(error.kind, EcfrErrorKind::AmbiguousSection);
    assert_eq!(error.refusal_code(), Some(207));
    assert_ne!(document.divisions()[1].locator(), document.divisions()[2].locator());
    let changed = text.replacen("First", "Changed", 1);
    assert_eq!(decode(&changed).section("284.13").expect_err("conflicting duplicate").kind,
        EcfrErrorKind::AmbiguousSection);
    let equivalent = text.replacen("N=\"284.13\"", "N=\"§ 284.13\"", 1);
    assert_eq!(decode(&equivalent).section("284.13").expect_err("equivalent number duplicate").kind,
        EcfrErrorKind::AmbiguousSection);
}

#[test]
fn absent_sections_and_unasked_parts_do_not_gain_fallbacks() {
    let document = decode(SECTION);
    let error = document.section("284.12").expect_err("absent");
    assert_eq!(error.kind, EcfrErrorKind::MissingSection);
    assert_eq!(error.refusal_code(), Some(270));
    for selector in ["", "13", "§ 284.13", "285.13", "284.13 ", "284.13/../284.12"] {
        assert_eq!(document.section(selector).expect_err("invalid selector").kind,
            EcfrErrorKind::InvalidSelector, "{selector}");
    }
}

#[test]
fn pin_is_checked_before_interpretation_and_scope_is_explicit() {
    assert_eq!(decode_ecfr(b"not XML", [0; 32], &source()).expect_err("pin").kind,
        EcfrErrorKind::DigestMismatch);
    assert!(matches!(failure("not XML").kind, EcfrErrorKind::Xml(_)));
    assert_eq!(failure(&SECTION.replace("284.13", "285.13")).kind, EcfrErrorKind::SourceScopeMismatch);
    assert_eq!(failure(&PART.replacen("N=\"284\"", "N=\"285\"", 1)).kind, EcfrErrorKind::SourceScopeMismatch);
    for title in [0, 51, u16::MAX] {
        let source = EcfrSource { title, ..source() };
        assert_eq!(decode_ecfr(SECTION.as_bytes(), sha256_bytes(SECTION.as_bytes()), &source)
            .expect_err("invalid title").kind, EcfrErrorKind::InvalidSource);
    }
    let source = EcfrSource { part: "../284".into(), ..source() };
    assert_eq!(decode_ecfr(SECTION.as_bytes(), sha256_bytes(SECTION.as_bytes()), &source)
        .expect_err("invalid part").kind, EcfrErrorKind::InvalidSource);
}

#[test]
fn edition_is_not_guessed_from_heading_source_credit_or_metadata() {
    let before = decode(SECTION);
    let later_source = EcfrSource { edition: "2027-01-01".parse().expect("date"), ..source() };
    let later = decode_ecfr(SECTION.as_bytes(), sha256_bytes(SECTION.as_bytes()), &later_source).expect("explicit handoff");
    assert_eq!(before.source_sha256(), later.source_sha256());
    assert_eq!(before.sections(), later.sections());
    assert_ne!(before.identity(), later.identity());
    assert_eq!(later.identity().edition.to_string(), "2027-01-01");
    // This binds supplied coordinates; it does not prove bytes were available
    // on either date or infer a new legal edition from the request itself.
}

#[test]
fn locators_reject_tampering_and_other_source_documents() {
    let document = decode(SECTION);
    let locator = document.sections()[0].paragraphs()[0].locator();
    for corrupt in 0..4 {
        let mut altered = locator.clone();
        match corrupt {
            0 => altered.source_sha256[0] ^= 1,
            1 => altered.element_range.start += 1,
            2 => altered.content_range.end -= 1,
            _ => altered.element_path.push_str("/1"),
        }
        assert!(document.raw_element(&altered).is_none());
        assert!(document.raw_content(&altered).is_none());
    }
    let different = SECTION.replace("First", "Other");
    assert!(decode(&different).raw_element(locator).is_none());
}

#[test]
fn cdata_entities_line_endings_comments_and_markup_keep_distinct_raw_bytes() {
    let text = "<DIV8 N=\"284.13\" TYPE=\"SECTION\"><P>(a)\r\n<![CDATA[<x>]]> &amp; &#x41;<I>B</I><?keep data?>C</P></DIV8>";
    let document = decode(text);
    let paragraph = &document.sections()[0].paragraphs()[0];
    assert_eq!(paragraph.text(), "(a)\n<x> & ABC");
    let raw = document.raw_element(paragraph.locator()).expect("source range");
    assert!(raw.contains("\r\n"));
    assert!(raw.contains("<![CDATA[<x>]]>"));
    assert!(raw.contains("<?keep data?>"));
}

#[test]
fn unsupported_profiles_hierarchy_and_semantic_shapes_refuse() {
    for text in [
        r#"<DLPSTEXTCLASS><TEXT><BODY><DIV1 N="1" TYPE="TITLE"/></BODY></TEXT></DLPSTEXTCLASS>"#,
        r#"<ECFR><DIV5 N="284" TYPE="PART"/></ECFR>"#,
        r#"<DIV8 xmlns="urn:unknown" N="284.13" TYPE="SECTION"/>"#,
        r#"<DIV6 N="A" TYPE="SUBPART"/>"#,
    ] {
        assert_eq!(failure(text).kind, EcfrErrorKind::UnsupportedDocument);
    }
    for text in [
        r#"<DIV8 N="284.13" TYPE="PART"/>"#,
        r#"<DIV8 TYPE="SECTION"/>"#,
        r#"<DIV5 N="284" TYPE="PART">unstructured</DIV5>"#,
        r#"<DIV5 N="284" TYPE="PART"><X><DIV8 N="284.13" TYPE="SECTION"/></X></DIV5>"#,
        r#"<DIV8 N="284.13" TYPE="SECTION"><DIV6 N="A" TYPE="SUBPART"/></DIV8>"#,
        r#"<DIV8 N="284.13" TYPE="SECTION"><DIV8 N="284.14" TYPE="SECTION"/></DIV8>"#,
        r#"<DIV5 N="284" TYPE="PART"><DIV10 N="284.13" TYPE="SECTION"/></DIV5>"#,
        r#"<DIV5 N="284" TYPE="PART"><x:DIV8 xmlns:x="urn:wrong" N="284.13" TYPE="SECTION"/></DIV5>"#,
        r#"<DIV8 N="284.13" TYPE="SECTION"><HEAD>A</HEAD><HEAD>B</HEAD></DIV8>"#,
        r#"<DIV8 N="284.13" TYPE="SECTION"><P>A<P>B</P></P></DIV8>"#,
        r#"<DIV8 N="284.13" TYPE="SECTION"><x:P xmlns:x="urn:wrong">Not a source paragraph.</x:P></DIV8>"#,
    ] {
        assert_eq!(failure(text).kind, EcfrErrorKind::SchemaDrift, "{text}");
    }
}

#[test]
fn appendix_paragraphs_are_retained_without_merging_into_section_paragraphs() {
    let document = decode(r#"<DIV8 N="284.13" TYPE="SECTION"><P>Section.</P><DIV9 N="Appendix" TYPE="APPENDIX"><P>Appendix.</P></DIV9></DIV8>"#);
    assert_eq!(document.sections()[0].paragraphs().len(), 1);
    assert_eq!(document.sections()[0].paragraphs()[0].text(), "Section.");
    assert!(document.raw_element(document.divisions()[1].locator()).expect("appendix source").contains("Appendix."));
}

#[test]
fn hostile_entities_and_all_truncated_prefixes_fail_without_partial_results() {
    for text in [
        r#"<!DOCTYPE DIV8 SYSTEM "https://example.invalid/entity"><DIV8 N="284.13" TYPE="SECTION"/>"#,
        r#"<!DOCTYPE DIV8 [<!ENTITY x "content">]><DIV8 N="284.13" TYPE="SECTION"><P>&x;</P></DIV8>"#,
    ] {
        assert_eq!(failure(text).kind, EcfrErrorKind::Xml(XmlErrorKind::ForbiddenDtd));
    }
    assert_eq!(failure(r#"<DIV8 N="284.13" TYPE="SECTION"><P>&unknown;</P></DIV8>"#).kind,
        EcfrErrorKind::Xml(XmlErrorKind::UnknownEntity));
    let input = br#"<DIV8 N="284.13" TYPE="SECTION"><P>Value.</P></DIV8>"#;
    for end in 0..input.len() {
        let prefix = &input[..end];
        assert!(decode_ecfr(prefix, sha256_bytes(prefix), &source()).is_err(), "{end}");
    }
}

#[test]
fn resource_limits_apply_to_indexed_text_and_metadata() {
    let defaults = EcfrLimits::default();
    let cases = [
        (EcfrLimits { max_divisions: 0, ..defaults }, EcfrResource::Divisions),
        (EcfrLimits { max_sections: 0, ..defaults }, EcfrResource::Sections),
        (EcfrLimits { max_paragraphs: 0, ..defaults }, EcfrResource::Paragraphs),
        (EcfrLimits { max_identity_bytes: 2, ..defaults }, EcfrResource::IdentityBytes),
        (EcfrLimits { max_text_bytes: 1, ..defaults }, EcfrResource::TextBytes),
        (EcfrLimits { max_retained_bytes: 2, ..defaults }, EcfrResource::RetainedBytes),
    ];
    for (limits, resource) in cases {
        let result = decode_ecfr_with_limits(SECTION.as_bytes(), sha256_bytes(SECTION.as_bytes()), &source(), limits);
        assert_eq!(result.expect_err("bounded").kind, EcfrErrorKind::ResourceLimit(resource));
    }
    let mut limits = defaults;
    limits.xml.max_input_bytes = SECTION.len() - 1;
    assert_eq!(decode_ecfr_with_limits(SECTION.as_bytes(), [0; 32], &source(), limits).expect_err("input first").kind,
        EcfrErrorKind::Xml(XmlErrorKind::ResourceLimit(XmlResource::InputBytes)));
    let mut limits = defaults;
    limits.max_paragraphs = 4;
    assert_eq!(decode_ecfr_with_limits(PART.as_bytes(), sha256_bytes(PART.as_bytes()), &source(), limits)
        .expect_err("aggregate paragraph bound").kind, EcfrErrorKind::ResourceLimit(EcfrResource::Paragraphs));
}

#[test]
fn diagnostics_do_not_echo_untrusted_source_text() {
    let error = failure(r#"<DIV8 N="284.13" TYPE="SECTION">PRIVATE-UNTRUSTED-SOURCE</DIV8>"#);
    assert!(!error.to_string().contains("PRIVATE"));
    assert!(error.to_string().len() < 256);
}

#[test]
fn shared_fuzz_driver_reaches_real_sections_and_checks_determinism() {
    let seeds: &[&[u8]] = &[
        include_bytes!("../fuzz/corpus/ecfr_xml/synthetic_section.xml"),
        include_bytes!("../fuzz/corpus/ecfr_xml/synthetic_part.xml"),
        include_bytes!("../fuzz/corpus/ecfr_xml/forbidden_dtd.xml"),
        include_bytes!("../fuzz/corpus/ecfr_xml/wrong_hierarchy.xml"),
    ];
    for seed in &seeds[..2] {
        let document = decode_ecfr_with_limits(seed, sha256_bytes(seed), &source(), ecfr_xml_driver::limits()).expect("valid seed reaches semantics");
        assert!(!document.sections().is_empty());
        assert!(document.sections().iter().any(|section| !section.paragraphs().is_empty()));
    }
    for seed in seeds { ecfr_xml_driver::fuzz_one_input(seed); }
    let mut state = 0x63_ecf1_u64;
    for turn in 0..1024 {
        let seed = seeds[turn % seeds.len()];
        let mut data = seed.to_vec();
        state = state.wrapping_mul(6364136223846793005).wrapping_add(1);
        let index = (state as usize) % data.len();
        match turn % 3 {
            0 => data[index] ^= ((state >> 32) as u8) | 1,
            1 => data.truncate(index),
            _ => { data.insert(index, (state >> 32) as u8); },
        }
        ecfr_xml_driver::fuzz_one_input(&data);
    }
}
