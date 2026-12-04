//! Synthetic structural regressions, not FERC fixtures or BD-285 oracle evidence.
use fpline_xbrl::sha256::sha256_bytes;
use fpline_xbrl::taxonomy::{PinnedResource, PinnedTaxonomyPackage, TaxonomyLimits, TaxonomySet, package_manifest_sha256};
use fpline_xbrl::xbrl::{
    ContextMember, DuplicateStatus, FootnoteArcUse, FootnoteEndpoint, NumericToken,
    PeriodDateKind, UnitMeasures, XbrlDocument, XbrlError, XbrlErrorKind, XbrlLimits,
    XbrlPeriod, XbrlResource, XbrlValue, decode_xbrl, decode_xbrl_with_limits,
};
use fpline_xbrl::xml::{XmlErrorKind, XmlLimits, XmlResource};

const ENTRY: &str = "https://example.invalid/2025/entry.xsd";
const SCHEMA: &[u8] = br#"<xs:schema xmlns:xs="http://www.w3.org/2001/XMLSchema"
 xmlns:xbrli="http://www.xbrl.org/2003/instance" xmlns:link="http://www.xbrl.org/2003/linkbase" xmlns:t="urn:test" targetNamespace="urn:test">
 <xs:annotation><xs:appinfo>
 <link:roleType id="filing_role" roleURI="urn:test:role"><link:definition>Synthetic role</link:definition><link:usedOn>link:footnoteLink</link:usedOn></link:roleType>
 <link:arcroleType id="filing_arcrole" arcroleURI="urn:test:arcrole" cyclesAllowed="any"><link:definition>Synthetic relationship</link:definition><link:usedOn>link:footnoteArc</link:usedOn></link:arcroleType>
 <link:linkbase id="embedded"/>
 </xs:appinfo></xs:annotation>
 <xs:element id="amount" name="Amount" type="xbrli:monetaryItemType" substitutionGroup="xbrli:item" xbrli:periodType="duration" nillable="true"/>
 <xs:element name="Count" type="xbrli:decimalItemType" substitutionGroup="xbrli:item" xbrli:periodType="duration" nillable="true"/>
 <xs:element name="Integer" type="xbrli:integerItemType" substitutionGroup="xbrli:item" xbrli:periodType="duration" nillable="true"/>
 <xs:element name="Float" type="xbrli:doubleItemType" substitutionGroup="xbrli:item" xbrli:periodType="duration" nillable="true"/>
 <xs:element name="Note" type="xbrli:stringItemType" substitutionGroup="xbrli:item" xbrli:periodType="duration" nillable="true"/>
 <xs:element name="InstantAmount" type="xbrli:monetaryItemType" substitutionGroup="xbrli:item" xbrli:periodType="instant" nillable="true"/>
 <xs:element name="Fraction" type="xbrli:fractionItemType" substitutionGroup="xbrli:item" xbrli:periodType="duration" nillable="true"/>
 <xs:element name="Tuple" substitutionGroup="xbrli:tuple"/>
 <xs:element name="Derived" type="xbrli:decimalItemType" substitutionGroup="t:Count" xbrli:periodType="duration" nillable="true"/>
 <xs:element name="Custom" type="t:CustomType" substitutionGroup="xbrli:item" xbrli:periodType="duration" nillable="true"/>
 <xs:element name="Abstract" type="xbrli:decimalItemType" substitutionGroup="xbrli:item" xbrli:periodType="duration" abstract="true"/>
 <xs:element name="Small" type="xbrli:unsignedByteItemType" substitutionGroup="xbrli:item" xbrli:periodType="duration" nillable="true"/>
 <xs:element name="Positive" type="xbrli:positiveIntegerItemType" substitutionGroup="xbrli:item" xbrli:periodType="duration" nillable="true"/>
</xs:schema>"#;

fn with_taxonomy<T>(callback: impl FnOnce(&TaxonomySet<'_>) -> T) -> T {
    let resources = [PinnedResource { uri: ENTRY, bytes: SCHEMA, sha256: sha256_bytes(SCHEMA) }];
    let mut package = PinnedTaxonomyPackage { package_id: "synthetic-2025", version: "2025", entrypoint: ENTRY, resources: &resources, package_sha256: [0; 32] };
    package.package_sha256 = package_manifest_sha256(&package).expect("synthetic manifest");
    let taxonomy = TaxonomySet::load(&[package], TaxonomyLimits::default()).expect("synthetic taxonomy");
    callback(&taxonomy)
}

fn decode(text: &str) -> Result<XbrlDocument<'_>, XbrlError> {
    with_taxonomy(|taxonomy| decode_xbrl(text.as_bytes(), taxonomy))
}

fn wrap(body: &str) -> String {
    format!(r#"<xbrli:xbrl xmlns:xbrli="http://www.xbrl.org/2003/instance"
 xmlns:link="http://www.xbrl.org/2003/linkbase" xmlns:xlink="http://www.w3.org/1999/xlink"
 xmlns:xsi="http://www.w3.org/2001/XMLSchema-instance" xmlns:xbrldi="http://xbrl.org/2006/xbrldi"
 xmlns:iso="http://www.xbrl.org/2003/iso4217" xmlns:t="urn:test" xmlns:h="http://www.w3.org/1999/xhtml">
 <link:schemaRef xlink:type="simple" xlink:href="{ENTRY}"/>{body}</xbrli:xbrl>"#)
}

fn context(id: &str, period: &str, segment: &str, scenario: &str) -> String {
    format!(r#"<xbrli:context id="{id}"><xbrli:entity><xbrli:identifier scheme="urn:synthetic:entity">C001060</xbrli:identifier>{segment}</xbrli:entity><xbrli:period>{period}</xbrli:period>{scenario}</xbrli:context>"#)
}

fn duration(id: &str) -> String {
    context(id, "<xbrli:startDate>2025-01-01</xbrli:startDate><xbrli:endDate>2025-12-31</xbrli:endDate>", "", "")
}

fn unit() -> &'static str {
    r#"<xbrli:unit id="usd"><xbrli:measure>iso:USD</xbrli:measure></xbrli:unit>"#
}

fn basic(facts: &str) -> String { wrap(&format!("{}{unit}{facts}", duration("c"), unit = unit())) }

#[test]
fn qname_prefix_independence() {
    let first = basic(r#"<t:Amount id="f1" contextRef="c" unitRef="usd" decimals="INF">001.20</t:Amount>"#);
    let second = first.replace("xmlns:t=", "xmlns:alternate=").replace("t:Amount", "alternate:Amount")
        .replace("xmlns:iso=", "xmlns:currency=").replace("iso:USD", "currency:USD")
        .replace(r#"contextRef="c" unitRef="usd" decimals="INF""#, r#"decimals="INF" unitRef="usd" contextRef="c""#);
    let a = decode(&first).unwrap();
    let b = decode(&second).unwrap();
    assert_eq!(a.facts[0].concept, b.facts[0].concept);
    assert_eq!(a.facts[0].value, b.facts[0].value);
    assert_eq!(a.units[0].measures, b.units[0].measures);
    assert_eq!(a.facts[0].raw_lexical_token, "001.20");
    assert_ne!(a.document_sha256(), b.document_sha256());
}

#[test]
fn typed_member_nested_text() {
    let segment = r#"<xbrli:segment><xbrldi:typedMember dimension="t:StationAxis"><t:Station id="free text, not an ID">North <t:Site>A &amp; B</t:Site><![CDATA[ / West]]></t:Station></xbrldi:typedMember></xbrli:segment>"#;
    let scenario = r#"<xbrli:scenario><xbrldi:explicitMember dimension="t:ScopeAxis">t:TotalMember</xbrldi:explicitMember><t:Other code="kept">source metadata</t:Other></xbrli:scenario>"#;
    let source = wrap(&format!("{}{}<t:Amount contextRef=\"c\" unitRef=\"usd\" decimals=\"0\">42</t:Amount>",
        context("c", "<xbrli:startDate>2025-01-01</xbrli:startDate><xbrli:endDate>2025-12-31</xbrli:endDate>", segment, scenario), unit()));
    let document = decode(&source).unwrap();
    let decoded = &document.contexts[0];
    let ContextMember::Typed { dimension, domain, fragment, .. } = &decoded.segment.as_ref().unwrap().members[0] else { panic!("typed member missing") };
    assert_eq!(dimension.namespace, "urn:test");
    assert_eq!(dimension.local, "StationAxis");
    assert_eq!(domain.local, "Station");
    assert_eq!(fragment.text, "North A & B / West");
    assert!(fragment.raw_xml.contains("<![CDATA[ / West]]>"));
    assert_eq!(document.resolve_locator(&fragment.locator), Some(fragment.raw_xml));
    let members = &decoded.scenario.as_ref().unwrap().members;
    assert!(matches!(&members[0], ContextMember::Explicit { member, .. } if member.local == "TotalMember"));
    assert!(matches!(&members[1], ContextMember::Other(fragment) if fragment.text == "source metadata"));
}

#[test]
fn instant_vs_duration_and_forever() {
    let source = wrap(&format!("{}{}{}{}{}",
        duration("d"), context("i", "<xbrli:instant>2025-12-31T23:59:59.125Z</xbrli:instant>", "", ""),
        context("forever", "<xbrli:forever/>", "", ""), unit(),
        r#"<t:Amount contextRef="d" unitRef="usd" decimals="0">10</t:Amount><t:InstantAmount contextRef="i" unitRef="usd" decimals="0">20</t:InstantAmount><t:Note contextRef="forever">standing disclosure</t:Note>"#));
    let doc = decode(&source).unwrap();
    assert!(matches!(&doc.contexts[0].period, XbrlPeriod::Duration { start, end } if start.lexical == "2025-01-01" && end.lexical == "2025-12-31"));
    assert!(matches!(&doc.contexts[1].period, XbrlPeriod::Instant(date) if date.kind == PeriodDateKind::DateTime && date.lexical == "2025-12-31T23:59:59.125Z"));
    assert_eq!(doc.contexts[2].period, XbrlPeriod::Forever);
    assert_eq!(doc.facts[2].context_index, Some(2));
}

#[test]
fn nil_vs_zero_vs_absent() {
    let source = basic(r#"<t:Amount id="nil" contextRef="c" unitRef="usd" xsi:nil="true"/><t:Count id="zero" contextRef="c" unitRef="usd" decimals="0">0</t:Count>"#);
    let doc = decode(&source).unwrap();
    assert_eq!(doc.facts.len(), 2);
    assert_eq!(doc.facts[0].value, XbrlValue::Nil);
    assert_eq!(doc.facts[0].raw_lexical_token, "");
    assert_eq!(doc.facts[0].nil_lexical.as_deref(), Some("true"));
    assert_eq!(doc.facts[1].value, XbrlValue::Numeric(NumericToken::Finite { negative: false, coefficient: "0".to_owned(), exponent: 0 }));
    assert!(!doc.facts[1].nil);
    assert!(!doc.facts.iter().any(|fact| fact.concept.local == "Note"));
}

#[test]
fn numeric_blanks_retain_exact_lexical_bytes_and_source_locators() {
    for concept in ["Amount", "Count", "Integer", "Float"] {
        for token in ["", " \t\r\n", "&#32;", "&#x9;&#xD;&#xA;", "<![CDATA[ \t\r\n]]>"] {
            let element = format!(r#"<t:{concept} contextRef="c" unitRef="usd" decimals="INF">{token}</t:{concept}>"#);
            let source = basic(&element);
            let doc = decode(&source).unwrap();
            assert_eq!(doc.facts.len(), 1);
            let fact = &doc.facts[0];
            assert_eq!(fact.value, XbrlValue::BlankNumeric);
            assert!(!fact.nil);
            assert_eq!(fact.raw_lexical_token, token);
            assert!(fact.text.bytes().all(|byte| matches!(byte, b' ' | b'\t' | b'\r' | b'\n')));
            assert_eq!(fact.context_index, Some(0));
            assert_eq!(fact.unit_index, Some(0));
            assert_eq!(fact.decimals.as_deref(), Some("INF"));
            assert_eq!(doc.resolve_locator(&fact.locator), Some(element.as_str()));
            assert_eq!(doc.document_sha256(), sha256_bytes(source.as_bytes()));
            assert_eq!(doc, decode(&source).unwrap());
        }
        let source = basic(&format!(r#"<t:{concept} contextRef="c" unitRef="usd" decimals="0"/>"#));
        let doc = decode(&source).unwrap();
        assert_eq!(doc.facts[0].value, XbrlValue::BlankNumeric);
        assert_eq!(doc.facts[0].raw_lexical_token, "");
    }
}

#[test]
fn numeric_blanks_cannot_bypass_context_unit_accuracy_or_content_rules() {
    for (fact, expected) in [
        (r#"<t:Amount unitRef="usd" decimals="0"/>"#, XbrlErrorKind::UnknownContext),
        (r#"<t:Amount contextRef="missing" unitRef="usd" decimals="0"/>"#, XbrlErrorKind::UnknownContext),
        (r#"<t:Amount contextRef="c" decimals="0"/>"#, XbrlErrorKind::InvalidFact),
        (r#"<t:Amount contextRef="c" unitRef="missing" decimals="0"/>"#, XbrlErrorKind::UnknownUnit),
        (r#"<t:Amount contextRef="c" unitRef="usd"/>"#, XbrlErrorKind::InvalidFact),
        (r#"<t:Amount contextRef="c" unitRef="usd" decimals=""/>"#, XbrlErrorKind::InvalidFact),
        (r#"<t:Amount contextRef="c" unitRef="usd" decimals="0" precision="1"/>"#, XbrlErrorKind::InvalidFact),
        (r#"<t:Amount contextRef="c" unitRef="usd" xsi:nil="true"> </t:Amount>"#, XbrlErrorKind::InvalidFact),
        (r#"<t:InstantAmount contextRef="c" unitRef="usd" decimals="0"/>"#, XbrlErrorKind::InvalidFact),
        (r#"<t:Amount contextRef="c" unitRef="usd" decimals="0"><t:Note/></t:Amount>"#, XbrlErrorKind::UnsupportedFact),
        (r#"<t:Fraction contextRef="c" unitRef="usd"/>"#, XbrlErrorKind::InvalidFact),
        (r#"<t:Fraction contextRef="c" unitRef="usd"><xbrli:numerator> </xbrli:numerator><xbrli:denominator>1</xbrli:denominator></t:Fraction>"#, XbrlErrorKind::InvalidFact),
    ] {
        assert_eq!(decode(&basic(fact)).unwrap_err().kind, expected, "{fact}");
    }
}

#[test]
fn malformed_or_nonfinite_numeric_tokens_never_become_blank_observations() {
    for concept in ["Amount", "Count", "Integer", "Float"] {
        for token in ["not-a-number", "+", "-", ".", "1 2", "1..2", "&#160;", "&#x200B;"] {
            let source = basic(&format!(r#"<t:{concept} contextRef="c" unitRef="usd" decimals="INF">{token}</t:{concept}>"#));
            assert_eq!(decode(&source).unwrap_err().kind, XbrlErrorKind::InvalidFact, "{concept}: {token}");
        }
    }
    for concept in ["Amount", "Count", "Integer"] {
        for token in ["INF", "-INF", "NaN", "1e2"] {
            let source = basic(&format!(r#"<t:{concept} contextRef="c" unitRef="usd" decimals="INF">{token}</t:{concept}>"#));
            assert_eq!(decode(&source).unwrap_err().kind, XbrlErrorKind::InvalidFact, "{concept}: {token}");
        }
    }
    for (token, expected) in [
        ("INF", NumericToken::PositiveInfinity),
        ("-INF", NumericToken::NegativeInfinity),
        ("NaN", NumericToken::NaN),
    ] {
        let source = basic(&format!(r#"<t:Float contextRef="c" unitRef="usd" decimals="INF">{token}</t:Float>"#));
        assert_eq!(decode(&source).unwrap().facts[0].value, XbrlValue::Numeric(expected));
    }
    for (concept, token) in [("Integer", "1.0"), ("Float", "1e")] {
        let source = basic(&format!(r#"<t:{concept} contextRef="c" unitRef="usd" decimals="INF">{token}</t:{concept}>"#));
        assert_eq!(decode(&source).unwrap_err().kind, XbrlErrorKind::InvalidFact);
    }
}

#[test]
fn duplicate_blank_observations_remain_distinct_from_nil_and_numeric_zero() {
    for (second, expected) in [
        (r#"<t:Amount contextRef="c" unitRef="usd" decimals="INF"/>"#, DuplicateStatus::Identical),
        (r#"<t:Amount contextRef="c" unitRef="usd" decimals="INF">&#32;</t:Amount>"#, DuplicateStatus::Identical),
        (r#"<t:Amount contextRef="c" unitRef="usd" xsi:nil="true"/>"#, DuplicateStatus::Conflicting),
        (r#"<t:Amount contextRef="c" unitRef="usd" decimals="INF">0</t:Amount>"#, DuplicateStatus::RequiresAnalysis),
    ] {
        let source = basic(&format!(r#"<t:Amount contextRef="c" unitRef="usd" decimals="INF"/>{second}"#));
        let doc = decode(&source).unwrap();
        assert_eq!(doc.facts.len(), 2);
        assert_eq!(doc.facts[0].value, XbrlValue::BlankNumeric);
        assert_ne!(doc.facts[0].locator, doc.facts[1].locator);
        assert_eq!(doc.resolve_locator(&doc.facts[1].locator), Some(second));
        assert_eq!(doc.duplicate_groups.len(), 1);
        assert_eq!(doc.duplicate_groups[0].fact_indices, vec![0, 1]);
        assert_eq!(doc.duplicate_groups[0].status, expected);
    }
}

#[test]
fn decimals_inf_and_negative_and_zero_precision() {
    let source = basic(r#"<t:Amount contextRef="c" unitRef="usd" decimals="INF">12.5000</t:Amount><t:Amount contextRef="c" unitRef="usd" decimals="-3">12000</t:Amount><t:Amount contextRef="c" unitRef="usd" precision="0">12</t:Amount>"#);
    let doc = decode(&source).unwrap();
    assert_eq!(doc.facts[0].decimals.as_deref(), Some("INF"));
    assert_eq!(doc.facts[1].decimals.as_deref(), Some("-3"));
    assert_eq!(doc.facts[2].precision.as_deref(), Some("0"));
    assert_eq!(doc.facts[0].value, XbrlValue::Numeric(NumericToken::Finite { negative: false, coefficient: "125".to_owned(), exponent: -1 }));
    assert_eq!(doc.duplicate_groups[0].status, DuplicateStatus::RequiresAnalysis);
}

#[test]
fn numeric_tokens_are_exact_and_never_binary_floating_point() {
    let source = basic(r#"<t:Amount contextRef="c" unitRef="usd" decimals="INF">+123456789012345678901234567890.00100</t:Amount><t:Float contextRef="c" unitRef="usd" decimals="INF">-1.2300e+25</t:Float><t:Float contextRef="c" unitRef="usd" decimals="INF">INF</t:Float><t:Float contextRef="c" unitRef="usd" decimals="INF">NaN</t:Float>"#);
    let doc = decode(&source).unwrap();
    assert_eq!(doc.facts[0].value, XbrlValue::Numeric(NumericToken::Finite { negative: false, coefficient: "123456789012345678901234567890001".to_owned(), exponent: -3 }));
    assert_eq!(doc.facts[1].value, XbrlValue::Numeric(NumericToken::Finite { negative: true, coefficient: "123".to_owned(), exponent: 23 }));
    assert_eq!(doc.facts[2].value, XbrlValue::Numeric(NumericToken::PositiveInfinity));
    assert_eq!(doc.facts[3].value, XbrlValue::Numeric(NumericToken::NaN));
}

#[test]
fn numeric_nil_and_nonnumeric_attribute_rules() {
    for fact in [
        r#"<t:Amount contextRef="c" xsi:nil="true"/>"#,
        r#"<t:Amount contextRef="c" unitRef="usd" decimals="0" xsi:nil="true"/>"#,
        r#"<t:Amount contextRef="c" unitRef="usd" xsi:nil="true"> </t:Amount>"#,
        r#"<t:Amount contextRef="c" unitRef="usd">1</t:Amount>"#,
        r#"<t:Note contextRef="c" unitRef="usd">text</t:Note>"#,
        r#"<t:Note contextRef="c" decimals="0">text</t:Note>"#,
        r#"<t:Amount contextRef="c" unitRef="usd" precision="-1">1</t:Amount>"#,
        r#"<t:Amount contextRef="c" unitRef="usd" decimals="0" precision="1">1</t:Amount>"#,
        r#"<t:Amount contextRef="c" unitRef="usd" decimals="0">NaN</t:Amount>"#,
    ] {
        assert!(matches!(decode(&basic(fact)).unwrap_err().kind, XbrlErrorKind::InvalidFact), "{fact}");
    }
}

#[test]
fn unit_divide_preserves_all_measures() {
    let source = wrap(&format!(r#"{}<xbrli:unit id="ratio"><xbrli:divide><xbrli:unitNumerator><xbrli:measure>iso:USD</xbrli:measure><xbrli:measure>t:Distance</xbrli:measure></xbrli:unitNumerator><xbrli:unitDenominator><xbrli:measure>t:Volume</xbrli:measure></xbrli:unitDenominator></xbrli:divide></xbrli:unit><t:Count contextRef="c" unitRef="ratio" decimals="2">1.25</t:Count>"#, duration("c")));
    let doc = decode(&source).unwrap();
    let UnitMeasures::Divide { numerator, denominator } = &doc.units[0].measures else { panic!("divide lost") };
    assert_eq!(numerator.len(), 2);
    assert_eq!(numerator[0].local, "USD");
    assert_eq!(numerator[1].local, "Distance");
    assert_eq!(denominator[0].local, "Volume");
    assert_eq!(doc.facts[0].unit_index, Some(0));
    assert!(matches!(decode(&source.replace("t:Volume", "iso:USD")).unwrap_err().kind, XbrlErrorKind::InvalidUnit));
}

#[test]
fn footnote_link_retains_markup_labels_arcs_and_source_locators() {
    let source = basic(r##"<t:Amount id="f1" contextRef="c" unitRef="usd" decimals="0">17</t:Amount>
 <link:footnoteLink xlink:type="extended" xlink:role="urn:test:role">
 <link:loc xlink:type="locator" xlink:label="fact" xlink:href="#f1"/>
 <link:footnote xlink:type="resource" xlink:label="note" xml:lang="en">Ownership <h:b>25%</h:b> &amp; shared.</link:footnote>
 <link:footnoteArc xlink:type="arc" xlink:from="fact" xlink:to="note" xlink:arcrole="http://www.xbrl.org/2003/arcrole/fact-footnote" order="1.50" priority="-1" use="prohibited"/>
 </link:footnoteLink>"##);
    let doc = decode(&source).unwrap();
    let link = &doc.footnote_links[0];
    assert_eq!(link.footnotes[0].text, "Ownership 25% & shared.");
    assert!(link.footnotes[0].raw_inner_xml.contains("<h:b>25%</h:b>"));
    assert_eq!(link.locators[0].fact_index, 0);
    assert_eq!(link.relationships[0].from, FootnoteEndpoint::Fact(0));
    assert_eq!(link.relationships[0].to, FootnoteEndpoint::Footnote(0));
    assert_eq!(link.arcs[0].use_, FootnoteArcUse::Prohibited);
    assert_eq!(link.arcs[0].priority.as_deref(), Some("-1"));
    assert_eq!(link.arcs[0].order.as_deref(), Some("1.50"));
    assert!(doc.resolve_locator(&link.footnotes[0].locator).unwrap().starts_with("<link:footnote "));
}

#[test]
fn repeated_xlink_labels_expand_without_losing_facts() {
    let source = basic(r##"<t:Amount id="f1" contextRef="c" unitRef="usd" decimals="0">1</t:Amount><t:Amount id="f2" contextRef="c" unitRef="usd" decimals="0">2</t:Amount>
 <link:footnoteLink xlink:type="extended"><link:loc xlink:type="locator" xlink:label="facts" xlink:href="#f1"/><link:loc xlink:type="locator" xlink:label="facts" xlink:href="#f2"/>
 <link:footnote xlink:type="resource" xlink:label="notes" xml:lang="en">A</link:footnote><link:footnote xlink:type="resource" xlink:label="notes" xml:lang="en">B</link:footnote>
 <link:footnoteArc xlink:type="arc" xlink:from="facts" xlink:to="notes" xlink:arcrole="http://www.xbrl.org/2003/arcrole/fact-footnote"/></link:footnoteLink>"##);
    assert_eq!(decode(&source).unwrap().footnote_links[0].relationships.len(), 4);
    let limits = XbrlLimits { max_footnote_relationships: 3, ..XbrlLimits::default() };
    let refusal = with_taxonomy(|taxonomy| decode_xbrl_with_limits(source.as_bytes(), taxonomy, limits)).unwrap_err();
    assert_eq!(refusal.kind, XbrlErrorKind::ResourceLimit(XbrlResource::FootnoteRelationships));
}

#[test]
fn dangling_and_external_footnote_locators_refuse() {
    for href in ["#missing", "https://example.invalid/elsewhere.xml#f1", "#xpointer(id('f1'))"] {
        let source = basic(&format!(r#"<t:Amount id="f1" contextRef="c" unitRef="usd" decimals="0">1</t:Amount><link:footnoteLink xlink:type="extended"><link:loc xlink:type="locator" xlink:label="f" xlink:href="{href}"/></link:footnoteLink>"#));
        assert!(matches!(decode(&source).unwrap_err().kind, XbrlErrorKind::InvalidFootnote | XbrlErrorKind::UnsupportedReference));
    }
}

#[test]
fn duplicates_survive_and_exact_conflicts_are_flagged() {
    let source = basic(r#"<t:Amount id="a" contextRef="c" unitRef="usd" decimals="INF">1.0</t:Amount><t:Amount id="b" contextRef="c" unitRef="usd" decimals="INF">+001</t:Amount><t:Amount id="conflict" contextRef="c" unitRef="usd" decimals="INF">2</t:Amount>"#);
    let doc = decode(&source).unwrap();
    assert_eq!(doc.facts.len(), 3);
    assert_eq!(doc.duplicate_groups[0].fact_indices, vec![0, 1, 2]);
    assert_eq!(doc.duplicate_groups[0].status, DuplicateStatus::Conflicting);
    assert_ne!(doc.facts[0].locator, doc.facts[1].locator);
    assert_eq!(doc.facts[0].raw_lexical_token, "1.0");
    assert_eq!(doc.facts[1].raw_lexical_token, "+001");
    let identical = source.replace(r#"<t:Amount id="conflict" contextRef="c" unitRef="usd" decimals="INF">2</t:Amount>"#, "");
    assert_eq!(decode(&identical).unwrap().duplicate_groups[0].status, DuplicateStatus::Identical);
}

#[test]
fn duplicate_context_ids_are_not_required_for_equivalent_aspects() {
    let source = wrap(&format!(r#"{}{}{}<xbrli:unit id="dollars"><xbrli:measure>iso:USD</xbrli:measure></xbrli:unit><t:Amount contextRef="a" unitRef="usd" decimals="INF">1</t:Amount><t:Amount contextRef="b" unitRef="dollars" decimals="INF">1.0</t:Amount>"#,
        duration("a"), context("b", "<xbrli:startDate>2025-01-01T00:00:00</xbrli:startDate><xbrli:endDate>2026-01-01T00:00:00</xbrli:endDate>", "", ""), unit()));
    let doc = decode(&source).unwrap();
    assert_eq!(doc.duplicate_groups.len(), 1);
    assert_eq!(doc.duplicate_groups[0].status, DuplicateStatus::Identical);
}

#[test]
fn numeric_duplicates_ignore_language_but_text_facts_keep_it() {
    let numeric = basic(r#"<t:Amount contextRef="c" unitRef="usd" decimals="INF" xml:lang="en">10</t:Amount><t:Amount contextRef="c" unitRef="usd" decimals="INF" xml:lang="fr">11</t:Amount>"#);
    let doc = decode(&numeric).unwrap();
    assert_eq!(doc.duplicate_groups.len(), 1);
    assert_eq!(doc.duplicate_groups[0].fact_indices, vec![0, 1]);
    assert_eq!(doc.duplicate_groups[0].status, DuplicateStatus::Conflicting);
    assert_ne!(doc.facts[0].locator, doc.facts[1].locator);
    assert_eq!(doc.facts[0].language.as_deref(), Some("en"));
    assert_eq!(doc.facts[1].language.as_deref(), Some("fr"));
    // Language remains an aspect of non-numeric facts.
    let text = basic(r#"<t:Note contextRef="c" xml:lang="en">a</t:Note><t:Note contextRef="c" xml:lang="fr">b</t:Note>"#);
    assert!(decode(&text).unwrap().duplicate_groups.is_empty());
}

#[test]
fn dimension_member_order_does_not_hide_a_duplicate_context() {
    let a1 = r#"<xbrldi:explicitMember dimension="t:AxisA">t:A1</xbrldi:explicitMember>"#;
    let b1 = r#"<xbrldi:explicitMember dimension="t:AxisB">t:B1</xbrldi:explicitMember>"#;
    let b2 = r#"<xbrldi:explicitMember dimension="t:AxisB">t:B2</xbrldi:explicitMember>"#;
    let other = r#"<t:Other code="kept">opaque</t:Other>"#;
    let context_for = |id: &str, members: String| context(id, "<xbrli:forever/>", &format!("<xbrli:segment>{members}</xbrli:segment>"), "");
    let pair = |first: String, second: String| wrap(&format!(
        "{}{}{}<t:Amount contextRef=\"a\" unitRef=\"usd\" decimals=\"INF\">1</t:Amount><t:Amount contextRef=\"b\" unitRef=\"usd\" decimals=\"INF\">2</t:Amount>",
        context_for("a", first), context_for("b", second), unit()));
    // Same axis/member set in swapped source order: one conflicting group, raw XML kept.
    let swapped = pair(format!("{a1}{b1}"), format!("{b1}{a1}"));
    let doc = decode(&swapped).unwrap();
    assert_eq!(doc.duplicate_groups.len(), 1);
    assert_eq!(doc.duplicate_groups[0].status, DuplicateStatus::Conflicting);
    assert_ne!(doc.contexts[0].segment.as_ref().unwrap().raw_xml, doc.contexts[1].segment.as_ref().unwrap().raw_xml);
    // A different member is never merged, in either order.
    assert!(decode(&pair(format!("{a1}{b1}"), format!("{b2}{a1}"))).unwrap().duplicate_groups.is_empty());
    // Opaque extension content keeps the container in source order.
    assert!(decode(&pair(format!("{a1}{other}{b1}"), format!("{b1}{other}{a1}"))).unwrap().duplicate_groups.is_empty());
    assert_eq!(decode(&pair(format!("{a1}{other}{b1}"), format!("{a1}{other}{b1}"))).unwrap().duplicate_groups.len(), 1);
}

#[test]
fn builtin_integer_subtypes_enforce_their_value_space() {
    for (concept, value, valid) in [
        ("Small", "0", true), ("Small", "255", true), ("Small", "256", false), ("Small", "-1", false), ("Small", "2560", false),
        ("Positive", "1", true), ("Positive", "100", true), ("Positive", "0", false), ("Positive", "-0", false), ("Positive", "-5", false),
        ("Integer", "-123456789012345678901234567890123456789012345", true),
    ] {
        let source = basic(&format!(r#"<t:{concept} contextRef="c" unitRef="usd" decimals="INF">{value}</t:{concept}>"#));
        let result = decode(&source);
        if valid { assert!(result.is_ok(), "{concept} {value} must decode"); }
        else { assert_eq!(result.unwrap_err().kind, XbrlErrorKind::InvalidFact, "{concept} {value} must be refused"); }
    }
}

#[test]
fn different_station_members_are_not_duplicate_contexts() {
    let context_for = |id: &str, station: &str| context(id, "<xbrli:forever/>", &format!("<xbrli:segment><xbrldi:typedMember dimension=\"t:StationAxis\"><t:Station>{station}</t:Station></xbrldi:typedMember></xbrli:segment>"), "");
    let source = wrap(&format!("{}{}{}<t:Amount contextRef=\"a\" unitRef=\"usd\" decimals=\"INF\">1</t:Amount><t:Amount contextRef=\"b\" unitRef=\"usd\" decimals=\"INF\">2</t:Amount>", context_for("a", "North"), context_for("b", "South"), unit()));
    assert!(decode(&source).unwrap().duplicate_groups.is_empty());
}

#[test]
fn cdata_splitting_does_not_hide_a_typed_context_duplicate() {
    let station_context = |id: &str, station: &str| context(id, "<xbrli:forever/>", &format!("<xbrli:segment><xbrldi:typedMember dimension=\"t:StationAxis\"><t:Station>{station}</t:Station></xbrldi:typedMember></xbrli:segment>"), "");
    let source = wrap(&format!("{}{}{}<t:Amount contextRef=\"a\" unitRef=\"usd\" decimals=\"INF\">1</t:Amount><t:Amount contextRef=\"b\" unitRef=\"usd\" decimals=\"INF\">2</t:Amount>", station_context("a", "NorthStation"), station_context("b", "North<![CDATA[Station]]>"), unit()));
    let doc = decode(&source).unwrap();
    assert_eq!(doc.duplicate_groups.len(), 1);
    assert_eq!(doc.duplicate_groups[0].status, DuplicateStatus::Conflicting);
    assert_ne!(doc.contexts[0].segment.as_ref().unwrap().raw_xml, doc.contexts[1].segment.as_ref().unwrap().raw_xml);
}

#[test]
fn opaque_typed_qname_values_keep_different_namespace_bindings_distinct() {
    let typed_context = |id: &str, namespace: &str| context(id, "<xbrli:forever/>", &format!("<xbrli:segment><xbrldi:typedMember dimension=\"t:StationAxis\"><t:Station xmlns:m=\"{namespace}\">m:North</t:Station></xbrldi:typedMember></xbrli:segment>"), "");
    let source = wrap(&format!("{}{}{}<t:Amount contextRef=\"a\" unitRef=\"usd\" decimals=\"INF\">1</t:Amount><t:Amount contextRef=\"b\" unitRef=\"usd\" decimals=\"INF\">2</t:Amount>", typed_context("a", "urn:operator-a"), typed_context("b", "urn:operator-b"), unit()));
    let doc = decode(&source).unwrap();
    assert!(doc.duplicate_groups.is_empty());
    for decoded in &doc.contexts {
        assert!(matches!(&decoded.segment.as_ref().unwrap().members[0], ContextMember::Typed { fragment, .. } if fragment.text == "m:North"));
    }
}

#[test]
fn tuples_preserve_parentage_without_concatenating_child_values() {
    let source = basic(r#"<t:Tuple id="parent"><t:Amount contextRef="c" unitRef="usd" decimals="0">1</t:Amount><t:Tuple><t:Note contextRef="c">child</t:Note></t:Tuple></t:Tuple><t:Derived contextRef="c" unitRef="usd" decimals="0">7</t:Derived>"#);
    let doc = decode(&source).unwrap();
    assert_eq!(doc.facts.len(), 5);
    assert_eq!(doc.facts[0].value, XbrlValue::Tuple { children: vec![1, 2] });
    assert_eq!(doc.facts[0].text, "");
    assert_eq!(doc.facts[0].context_index, None);
    assert_eq!(doc.facts[1].parent_tuple, Some(0));
    assert_eq!(doc.facts[2].value, XbrlValue::Tuple { children: vec![3] });
    assert_eq!(doc.facts[3].parent_tuple, Some(2));
    assert_eq!(doc.facts[3].text, "child");
    assert_eq!(doc.facts[4].concept.local, "Derived");
}

#[test]
fn fraction_preserves_exact_numerator_and_denominator() {
    let source = basic(r#"<t:Fraction contextRef="c" unitRef="usd"><xbrli:numerator>-1.25</xbrli:numerator><xbrli:denominator>2.50</xbrli:denominator></t:Fraction>"#);
    let doc = decode(&source).unwrap();
    assert_eq!(doc.facts[0].value, XbrlValue::Fraction { numerator: NumericToken::Finite { negative: true, coefficient: "125".to_owned(), exponent: -2 }, denominator: NumericToken::Finite { negative: false, coefficient: "25".to_owned(), exponent: -1 } });
    assert!(doc.facts[0].raw_lexical_token.contains("<xbrli:numerator>-1.25"));
    for invalid in [source.replace("<t:Fraction ", "<t:Fraction decimals=\"2\" "), source.replace("2.50", "0")] {
        assert!(matches!(decode(&invalid).unwrap_err().kind, XbrlErrorKind::InvalidFact));
    }
}

#[test]
fn raw_token_and_every_locator_resolve_exact_source_bytes() {
    let source = basic(r#"<t:Note id="text" contextRef="c">  A &amp; B<![CDATA[ <raw> ]]><!-- kept -->tail  </t:Note>"#);
    let doc = decode(&source).unwrap();
    assert_eq!(doc.document_sha256(), sha256_bytes(source.as_bytes()));
    assert_eq!(doc.facts[0].text, "  A & B <raw> tail  ");
    assert_eq!(doc.facts[0].raw_lexical_token, "  A &amp; B<![CDATA[ <raw> ]]><!-- kept -->tail  ");
    for locator in doc.facts.iter().map(|fact| &fact.locator).chain(doc.contexts.iter().map(|context| &context.locator)).chain(doc.units.iter().map(|unit| &unit.locator)) {
        assert_eq!(doc.resolve_locator(locator), Some(&source[locator.byte_range.clone()]));
        assert!(locator.element_path.starts_with("/1/"));
    }
    let mut altered = doc.facts[0].locator.clone();
    altered.document_sha256[0] ^= 1;
    assert_eq!(doc.resolve_locator(&altered), None);
    let mut altered = doc.facts[0].locator.clone();
    altered.byte_range.start += 1;
    assert_eq!(doc.resolve_locator(&altered), None);
    let mut altered = doc.facts[0].locator.clone();
    altered.element_path.push_str("/1");
    assert_eq!(doc.resolve_locator(&altered), None);
    let mut altered = doc.facts[0].locator.clone();
    altered.node_index = doc.xml().root();
    assert_eq!(doc.resolve_locator(&altered), None);
}

#[test]
fn decode_is_deterministic_in_process_without_claiming_fresh_process_replay() {
    let source = basic(r#"<t:Amount contextRef="c" unitRef="usd" decimals="0">42</t:Amount>"#);
    assert_eq!(decode(&source).unwrap(), decode(&source).unwrap());
}

#[test]
fn unknown_taxonomy_and_missing_schema_ref_fail_closed() {
    let source = basic(r#"<t:Amount contextRef="c" unitRef="usd" decimals="0">42</t:Amount>"#);
    assert!(matches!(decode(&source.replace(ENTRY, "https://example.invalid/2026/entry.xsd")).unwrap_err().kind, XbrlErrorKind::UnknownTaxonomy(_)));
    let missing = source.replace(&format!(r#"<link:schemaRef xlink:type="simple" xlink:href="{ENTRY}"/>"#), "");
    assert_eq!(decode(&missing).unwrap_err().kind, XbrlErrorKind::MissingSchemaRef);
    let empty = TaxonomySet::empty();
    assert!(matches!(decode_xbrl(source.as_bytes(), &empty).unwrap_err().kind, XbrlErrorKind::UnknownTaxonomy(_)));
}

#[test]
fn xml_base_resolves_only_the_exact_pinned_entrypoint() {
    let source = basic(r#"<t:Amount contextRef="c" unitRef="usd" decimals="0">42</t:Amount>"#)
        .replace("<xbrli:xbrl ", r#"<xbrli:xbrl xml:base="https://example.invalid/2025/" "#)
        .replace(&format!(r#"xlink:href="{ENTRY}""#), r#"xlink:href="entry.xsd""#);
    let doc = decode(&source).unwrap();
    assert_eq!(doc.schema_refs[0].href, "entry.xsd");
    assert_eq!(doc.schema_refs[0].resolved_href, ENTRY);
    assert!(matches!(decode(&source.replace("2025/", "2026/")).unwrap_err().kind, XbrlErrorKind::UnknownTaxonomy(_)));
}

#[test]
fn schema_refs_cannot_appear_after_facts_or_contexts() {
    let reference = format!(r#"<link:schemaRef xlink:type="simple" xlink:href="{ENTRY}"/>"#);
    let source = basic(r#"<t:Note contextRef="c">A</t:Note>"#).replace("</xbrli:xbrl>", &format!("{reference}</xbrli:xbrl>"));
    assert_eq!(decode(&source).unwrap_err().kind, XbrlErrorKind::InvalidStructure);
}

#[test]
fn instance_references_resolve_pinned_fragment_kind_and_role_uri() {
    let references = format!(r##"<link:linkbaseRef xlink:type="simple" xlink:href="{ENTRY}#embedded" xlink:arcrole="http://www.w3.org/1999/xlink/properties/linkbase"/><link:roleRef xlink:type="simple" xlink:href="{ENTRY}#filing_role" roleURI="urn:test:role"/><link:arcroleRef xlink:type="simple" xlink:href="{ENTRY}#filing_arcrole" arcroleURI="urn:test:arcrole"/>"##);
    let source = wrap(&references);
    assert_eq!(decode(&source).unwrap().references.len(), 3);
    for invalid in [
        source.replace("#filing_role", "#missing"),
        source.replace("#filing_role", "#amount"),
        source.replace("#filing_role", "#filing_role#other"),
        source.replace("#embedded", ""),
        source.replace("#embedded", "#amount"),
        source.replace("roleURI=\"urn:test:role\"", "roleURI=\"urn:test:different\""),
        source.replace("#filing_arcrole", "#filing_role"),
    ] {
        assert_eq!(decode(&invalid).unwrap_err().kind, XbrlErrorKind::UnsupportedReference);
    }
}

#[test]
fn active_schema_refs_cannot_bind_one_uri_to_different_pinned_bytes() {
    let second_entry = "https://example.invalid/2026/entry.xsd";
    let shared_uri = "https://example.invalid/shared.xsd";
    let base = std::str::from_utf8(SCHEMA).unwrap();
    let schema = base.replacen("<xs:annotation>", &format!(r#"<xs:import namespace="urn:shared" schemaLocation="{shared_uri}"/><xs:annotation>"#), 1);
    let first_shared = br#"<xs:schema xmlns:xs="http://www.w3.org/2001/XMLSchema" targetNamespace="urn:shared"><xs:simpleType name="OnlyType"><xs:restriction base="xs:string"><xs:minLength value="1"/></xs:restriction></xs:simpleType></xs:schema>"#;
    let second_shared = std::str::from_utf8(first_shared).unwrap().replace("value=\"1\"", "value=\"2\"");
    let first_resources = [
        PinnedResource { uri: ENTRY, bytes: schema.as_bytes(), sha256: sha256_bytes(schema.as_bytes()) },
        PinnedResource { uri: shared_uri, bytes: first_shared, sha256: sha256_bytes(first_shared) },
    ];
    let second_resources = [
        PinnedResource { uri: second_entry, bytes: schema.as_bytes(), sha256: sha256_bytes(schema.as_bytes()) },
        PinnedResource { uri: shared_uri, bytes: second_shared.as_bytes(), sha256: sha256_bytes(second_shared.as_bytes()) },
    ];
    let mut first = PinnedTaxonomyPackage { package_id: "synthetic-first", version: "2025", entrypoint: ENTRY, resources: &first_resources, package_sha256: [0; 32] };
    let mut second = PinnedTaxonomyPackage { package_id: "synthetic-second", version: "2026", entrypoint: second_entry, resources: &second_resources, package_sha256: [0; 32] };
    first.package_sha256 = package_manifest_sha256(&first).unwrap();
    second.package_sha256 = package_manifest_sha256(&second).unwrap();
    let taxonomy = TaxonomySet::load(&[first, second], TaxonomyLimits::default()).unwrap();
    // The changed resource has no global fact element: concept equality alone
    // cannot detect the conflicting custom-type definition in this active DTS.
    let source = wrap(&format!(r#"<link:schemaRef xlink:type="simple" xlink:href="{second_entry}"/>"#));
    assert!(matches!(decode_xbrl(source.as_bytes(), &taxonomy).unwrap_err().kind, XbrlErrorKind::UnknownTaxonomy(_)));
    assert!(decode_xbrl(wrap("").as_bytes(), &taxonomy).is_ok());
}

#[test]
fn installing_a_later_synthetic_vintage_cannot_change_historical_decoding() {
    let later_entry = "https://example.invalid/2026/entry.xsd";
    let later_schema = std::str::from_utf8(SCHEMA).unwrap().replace("Synthetic role", "Synthetic later-vintage role");
    let historical_resources = [PinnedResource { uri: ENTRY, bytes: SCHEMA, sha256: sha256_bytes(SCHEMA) }];
    let later_resources = [PinnedResource { uri: later_entry, bytes: later_schema.as_bytes(), sha256: sha256_bytes(later_schema.as_bytes()) }];
    let mut historical = PinnedTaxonomyPackage { package_id: "synthetic-2025", version: "2025", entrypoint: ENTRY, resources: &historical_resources, package_sha256: [0; 32] };
    let mut later = PinnedTaxonomyPackage { package_id: "synthetic-2026", version: "2026", entrypoint: later_entry, resources: &later_resources, package_sha256: [0; 32] };
    historical.package_sha256 = package_manifest_sha256(&historical).unwrap();
    later.package_sha256 = package_manifest_sha256(&later).unwrap();
    let initial = TaxonomySet::load(&[historical], TaxonomyLimits::default()).unwrap();
    let expanded = TaxonomySet::load(&[historical, later], TaxonomyLimits::default()).unwrap();
    let historical_source = basic(r#"<t:Amount contextRef="c" unitRef="usd" decimals="INF">42</t:Amount>"#);
    let before = decode_xbrl(historical_source.as_bytes(), &initial).unwrap();
    let after = decode_xbrl(historical_source.as_bytes(), &expanded).unwrap();
    assert_eq!(before, after);
    let later_source = historical_source.replace(ENTRY, later_entry);
    let decoded_later = decode_xbrl(later_source.as_bytes(), &expanded).unwrap();
    assert_eq!(decoded_later.schema_refs[0].version, "2026");
    assert_ne!(before.schema_refs[0].package_sha256, decoded_later.schema_refs[0].package_sha256);
    assert_ne!(before.schema_refs[0].entrypoint_sha256, decoded_later.schema_refs[0].entrypoint_sha256);
    assert!(matches!(decode_xbrl(later_source.as_bytes(), &initial).unwrap_err().kind, XbrlErrorKind::UnknownTaxonomy(_)));
}

#[test]
fn unknown_context_unit_and_concept_are_typed_errors() {
    for (fact, expected) in [
        (r#"<t:Amount contextRef="unknown" unitRef="usd" decimals="0">1</t:Amount>"#, XbrlErrorKind::UnknownContext),
        (r#"<t:Amount contextRef="c" unitRef="unknown" decimals="0">1</t:Amount>"#, XbrlErrorKind::UnknownUnit),
        (r#"<t:Unregistered contextRef="c">1</t:Unregistered>"#, XbrlErrorKind::UnknownConcept),
    ] { assert_eq!(decode(&basic(fact)).unwrap_err().kind, expected); }
}

#[test]
fn unsupported_context_shapes_dates_and_dimension_repetition_refuse() {
    for period in [
        "<xbrli:instant>2025-02-29</xbrli:instant>",
        "<xbrli:instant>+2025-01-01</xbrli:instant>",
        "<xbrli:instant>+2025-01-01T00:00:00</xbrli:instant>",
        "<xbrli:instant>2025-01-01T24:01:00</xbrli:instant>",
        "<xbrli:instant>2025-01-01T00:00:00+14:01</xbrli:instant>",
        "<xbrli:startDate>2025-01-02</xbrli:startDate><xbrli:endDate>2025-01-01</xbrli:endDate>",
        "<xbrli:startDate>2025-01-01T00:00:00Z</xbrli:startDate><xbrli:endDate>2025-01-01T01:00:00</xbrli:endDate>",
        "<xbrli:forever/><xbrli:instant>2025-01-01</xbrli:instant>",
    ] {
        let source = wrap(&context("c", period, "", ""));
        assert!(matches!(decode(&source).unwrap_err().kind, XbrlErrorKind::UnsupportedContext), "{period}");
    }
    let repeated = context("c", "<xbrli:forever/>", r#"<xbrli:segment><xbrldi:explicitMember dimension="t:Axis">t:A</xbrldi:explicitMember></xbrli:segment>"#,
        r#"<xbrli:scenario><xbrldi:explicitMember dimension="t:Axis">t:B</xbrldi:explicitMember></xbrli:scenario>"#);
    assert_eq!(decode(&wrap(&repeated)).unwrap_err().kind, XbrlErrorKind::InvalidContext);
    let bad_typed = context("c", "<xbrli:forever/>", r#"<xbrli:segment><xbrldi:typedMember dimension="t:Axis"><t:A/><t:B/></xbrldi:typedMember></xbrli:segment>"#, "");
    assert_eq!(decode(&wrap(&bad_typed)).unwrap_err().kind, XbrlErrorKind::UnsupportedContext);
}

#[test]
fn context_period_type_and_xsi_type_cannot_be_reinterpreted() {
    let wrong_period = basic(r#"<t:InstantAmount contextRef="c" unitRef="usd" decimals="0">1</t:InstantAmount>"#);
    assert_eq!(decode(&wrong_period).unwrap_err().kind, XbrlErrorKind::InvalidFact);
    let overridden = basic(r#"<t:Amount contextRef="c" unitRef="usd" decimals="0" xsi:type="xbrli:stringItemType">1</t:Amount>"#);
    assert_eq!(decode(&overridden).unwrap_err().kind, XbrlErrorKind::UnsupportedFact);
    let custom = basic(r#"<t:Custom contextRef="c">001-unknown-custom-value</t:Custom>"#);
    let doc = decode(&custom).unwrap();
    assert_eq!(doc.facts[0].value, XbrlValue::UnvalidatedSimple);
    assert_eq!(doc.facts[0].raw_lexical_token, "001-unknown-custom-value");
    let custom_blank = basic(r#"<t:Custom contextRef="c">&#32;</t:Custom>"#);
    let doc = decode(&custom_blank).unwrap();
    assert_eq!(doc.facts[0].value, XbrlValue::UnvalidatedSimple);
    assert_eq!(doc.facts[0].raw_lexical_token, "&#32;");
}

#[test]
fn duplicate_xbrl_ids_fail_before_reference_resolution() {
    let source = basic(r#"<t:Amount id="c" contextRef="c" unitRef="usd" decimals="0">1</t:Amount>"#);
    assert_eq!(decode(&source).unwrap_err().kind, XbrlErrorKind::DuplicateId);
}

#[test]
fn malformed_xml_external_entities_and_expansion_attacks_refuse() {
    let malformed = "<xbrli:xbrl>";
    assert!(matches!(decode(malformed).unwrap_err().kind, XbrlErrorKind::MalformedXml(_)));
    for declaration in [
        r#"<!DOCTYPE xbrl SYSTEM "file:///etc/passwd">"#,
        r#"<!DOCTYPE xbrl [<!ENTITY x SYSTEM "https://example.invalid/secret">]>"#,
        r#"<!DOCTYPE xbrl [<!ENTITY a "ha"><!ENTITY b "&a;&a;&a;&a;"><!ENTITY c "&b;&b;&b;&b;">]>"#,
    ] {
        let source = format!("{declaration}{}", basic(""));
        assert!(matches!(decode(&source).unwrap_err().kind, XbrlErrorKind::MalformedXml(error) if error.kind == XmlErrorKind::ForbiddenDtd));
    }
}

#[test]
fn input_depth_and_semantic_limits_refuse_without_partial_document() {
    let source = basic(r#"<t:Amount contextRef="c" unitRef="usd" decimals="0">1</t:Amount>"#);
    for (resource, mutate) in [
        (XbrlResource::Facts, 0), (XbrlResource::Contexts, 1), (XbrlResource::Units, 2), (XbrlResource::CanonicalBytes, 3),
    ] {
        let limits = match mutate {
            0 => XbrlLimits { max_facts: 0, ..XbrlLimits::default() },
            1 => XbrlLimits { max_contexts: 0, ..XbrlLimits::default() },
            2 => XbrlLimits { max_units: 0, ..XbrlLimits::default() },
            _ => XbrlLimits { max_canonical_bytes: 0, ..XbrlLimits::default() },
        };
        let error = with_taxonomy(|taxonomy| decode_xbrl_with_limits(source.as_bytes(), taxonomy, limits)).unwrap_err();
        assert_eq!(error.kind, XbrlErrorKind::ResourceLimit(resource));
    }
    let limits = XbrlLimits { xml: XmlLimits { max_input_bytes: source.len() - 1, ..XmlLimits::default() }, ..XbrlLimits::default() };
    let error = with_taxonomy(|taxonomy| decode_xbrl_with_limits(source.as_bytes(), taxonomy, limits)).unwrap_err();
    assert!(matches!(error.kind, XbrlErrorKind::MalformedXml(error) if error.kind == XmlErrorKind::ResourceLimit(XmlResource::InputBytes)));
    let limits = XbrlLimits { xml: XmlLimits { max_depth: 2, ..XmlLimits::default() }, ..XbrlLimits::default() };
    assert!(matches!(with_taxonomy(|taxonomy| decode_xbrl_with_limits(source.as_bytes(), taxonomy, limits)).unwrap_err().kind,
        XbrlErrorKind::MalformedXml(error) if error.kind == XmlErrorKind::ResourceLimit(XmlResource::Depth)));
}

#[test]
fn inherited_language_amplification_is_bounded_before_fact_copies() {
    let language = "a".repeat(4096);
    let facts = r#"<t:Note contextRef="c">a</t:Note>"#.repeat(100);
    let source = basic(&facts).replace("<xbrli:xbrl ", &format!("<xbrli:xbrl xml:lang=\"{language}\" "));
    let limits = XbrlLimits { max_canonical_bytes: 100_000, ..XbrlLimits::default() };
    let error = with_taxonomy(|taxonomy| decode_xbrl_with_limits(source.as_bytes(), taxonomy, limits)).unwrap_err();
    assert_eq!(error.kind, XbrlErrorKind::ResourceLimit(XbrlResource::CanonicalBytes));
}

#[test]
fn repeated_qname_namespace_expansion_has_a_cumulative_budget() {
    let namespace = format!("urn:long:{}", "a".repeat(4096));
    let measures = "<xbrli:measure>long:m</xbrli:measure>".repeat(100);
    let source = wrap(&format!(r#"<xbrli:unit id="u">{measures}</xbrli:unit>"#))
        .replace("<xbrli:xbrl ", &format!("<xbrli:xbrl xmlns:long=\"{namespace}\" "));
    let limits = XbrlLimits { max_canonical_bytes: 100_000, ..XbrlLimits::default() };
    assert_eq!(with_taxonomy(|taxonomy| decode_xbrl_with_limits(source.as_bytes(), taxonomy, limits)).unwrap_err().kind,
        XbrlErrorKind::ResourceLimit(XbrlResource::CanonicalBytes));
}
