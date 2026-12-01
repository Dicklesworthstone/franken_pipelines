//! Synthetic grammar and hostile-input regressions, not official FERC oracles.

use std::sync::Arc;

use fpline_xbrl::xml::{
    ExpandedName, XmlContent, XmlDocument, XmlErrorKind, XmlLimits, XmlResource,
    XML_NAMESPACE, is_ncname, parse_xml,
};

fn parse(source: &str) -> XmlDocument<'_> {
    parse_xml(source.as_bytes(), XmlLimits::default()).expect("valid synthetic XML")
}

fn refuses(source: &str, kind: XmlErrorKind) {
    let failure = parse_xml(source.as_bytes(), XmlLimits::default()).expect_err(source);
    assert_eq!(failure.kind, kind, "{source}: {failure}");
    assert!(failure.offset <= source.len());
}

fn resource(source: &str, limits: XmlLimits, expected: XmlResource) {
    let failure = parse_xml(source.as_bytes(), limits).expect_err(source);
    assert_eq!(failure.kind, XmlErrorKind::ResourceLimit(expected), "{failure}");
    assert!(failure.offset <= source.len());
}

#[test]
fn qname_prefix_independence() {
    let first = parse("<one:r xmlns:one='urn:filing' xmlns:x='urn:attribute' x:a='v'><one:f/></one:r>");
    let second = parse("<two:r xmlns:y='urn:attribute' y:a='v' xmlns:two='urn:filing'><two:f/></two:r>");
    assert_eq!(first.nodes().len(), second.nodes().len());
    for (a, b) in first.nodes().iter().zip(second.nodes()) {
        assert_eq!(a.name, b.name);
    }
    assert_eq!(first.node(0).unwrap().attributes[0].name, second.node(0).unwrap().attributes[0].name);
    assert_eq!(first.element_path(1), second.element_path(1));
    assert_eq!(first.element_path(1).as_deref(), Some("/1/1"));
}

#[test]
fn typed_member_nested_text() {
    let source = "<typedMember dimension='StationAxis'>North <station>A&amp;B <part><![CDATA[Unit <2>]]></part></station><!--ignored--><?audit ignored?> South&#x20;end</typedMember>";
    let document = parse(source);
    assert_eq!(document.text_content(document.root()).unwrap(), "North A&B Unit <2> South end");
    let root = document.node(document.root()).unwrap();
    assert_eq!(document.raw(&root.range), Some(source));
    assert_eq!(document.raw(&root.inner_range), Some("North <station>A&amp;B <part><![CDATA[Unit <2>]]></part></station><!--ignored--><?audit ignored?> South&#x20;end"));
    assert_eq!(document.text_content(1).unwrap(), "A&B Unit <2>");
    assert_eq!(document.element_path(2).as_deref(), Some("/1/1/1"));
}

#[test]
fn default_namespace_does_not_apply_to_unprefixed_attributes() {
    let document = parse("<r xmlns='urn:default' xmlns:p='urn:default' a='plain' p:a='qualified'/>");
    let root = document.node(0).unwrap();
    assert_eq!(root.name.namespace, "urn:default");
    assert_eq!(root.attribute("", "a").unwrap().value, "plain");
    assert_eq!(root.attribute("urn:default", "a").unwrap().value, "qualified");
    assert_eq!(root.attributes.len(), 2);
    assert_eq!(root.resolve_qname("Member").unwrap(), ExpandedName { namespace: "urn:default".into(), local: "Member".into() });
    assert_eq!(root.resolve_qname("p:Member").unwrap(), root.resolve_qname("Member").unwrap());
}

#[test]
fn namespace_scope_shadowing_and_default_undeclaration() {
    let document = parse("<r xmlns='urn:outer' xmlns:p='urn:one'><p:a xmlns:p='urn:two'><b xmlns=''/></p:a><p:c/></r>");
    assert_eq!(document.node(0).unwrap().name.namespace, "urn:outer");
    assert_eq!(document.node(1).unwrap().name.namespace, "urn:two");
    assert_eq!(document.node(2).unwrap().name.namespace, "");
    assert_eq!(document.node(3).unwrap().name.namespace, "urn:one");
    assert_eq!(document.node(2).unwrap().resolve_qname("p:member").unwrap().namespace, "urn:two");
    assert_eq!(document.node(3).unwrap().resolve_qname("p:member").unwrap().namespace, "urn:one");
    assert_eq!(document.element_path(3).as_deref(), Some("/1/2"));
}

#[test]
fn unchanged_namespace_scopes_share_allocation() {
    let document = parse("<r xmlns:p='urn:one'><p:a/><p:b><p:c/></p:b></r>");
    for node in &document.nodes()[1..] {
        assert!(Arc::ptr_eq(&document.nodes()[0].namespaces, &node.namespaces));
    }
}

#[test]
fn namespace_declarations_apply_regardless_of_attribute_order() {
    let document = parse("<p:r q:a='one' xmlns:q='urn:q' xmlns:p='urn:p'/>");
    let root = document.node(0).unwrap();
    assert_eq!(root.name.namespace, "urn:p");
    assert_eq!(root.attribute("urn:q", "a").unwrap().value, "one");
}

#[test]
fn implicit_xml_prefix_and_nonfatal_reserved_prefix_family() {
    let document = parse("<r xml:lang='en' xmlns:xmlish='urn:custom'><xmlish:a/></r>");
    assert_eq!(document.node(0).unwrap().attribute(XML_NAMESPACE, "lang").unwrap().value, "en");
    assert_eq!(document.node(1).unwrap().name.namespace, "urn:custom");
    parse("<r xmlns:xml='http://www.w3.org/XML/1998/namespace'/>");
}

#[test]
fn reserved_or_unbound_namespace_bindings_are_rejected() {
    for source in [
        "<p:r/>",
        "<r p:a='1'/>",
        "<r xmlns:p=''/>",
        "<r xmlns:xml='urn:wrong'/>",
        "<r xmlns:xmlns='urn:wrong'/>",
        "<r xmlns:p='http://www.w3.org/XML/1998/namespace'/>",
        "<r xmlns='http://www.w3.org/XML/1998/namespace'/>",
        "<r xmlns:p='http://www.w3.org/2000/xmlns/'/>",
        "<r xmlns='http://www.w3.org/2000/xmlns/'/>",
        "<xmlns:r/>",
        "<r xmlns:p='urn:bad space'/>",
        "<r xmlns:p='urn:bad%xx'/>",
        "<r xmlns:p='urn:control\u{85}'/>",
        "<r xmlns:p='urn:raw-é'/>",
    ] {
        refuses(source, XmlErrorKind::InvalidNamespace);
    }
}

#[test]
fn namespace_identity_does_not_normalize_percent_escapes_or_case() {
    let document = parse("<r xmlns:a='urn:example:%7e' xmlns:b='urn:example:%7E' xmlns:c='URN:example:%7e' xmlns:d='urn:example:%C3%A9'><a:n/><b:n/><c:n/><d:n/></r>");
    assert_ne!(document.node(1).unwrap().name, document.node(2).unwrap().name);
    assert_ne!(document.node(1).unwrap().name, document.node(3).unwrap().name);
    assert_eq!(document.node(4).unwrap().name.namespace, "urn:example:%C3%A9");
}

#[test]
fn duplicate_attributes_compare_expanded_names() {
    refuses("<r a='1' a='2'/>", XmlErrorKind::MalformedXml);
    refuses("<r xmlns:p='urn:p' xmlns:p='urn:q'/>", XmlErrorKind::MalformedXml);
    refuses("<r xmlns:p='urn:same' xmlns:q='urn:same' p:a='1' q:a='2'/>", XmlErrorKind::InvalidNamespace);
    parse("<r xmlns:p='urn:one' xmlns:q='urn:two' p:a='1' q:a='2'/>");
}

#[test]
fn xml_declaration_bom_and_misc_preserve_source() {
    let source = "\u{feff}<?xml version = '1.0' encoding='utf-8' standalone='yes'?>\r\n<!--before--><?review data?><r/><?after?>\n";
    let document = parse(source);
    assert_eq!(document.source(), source);
    assert_eq!(document.declaration().unwrap().standalone, Some(true));
    assert_eq!(document.raw(&document.declaration().unwrap().range), Some("<?xml version = '1.0' encoding='utf-8' standalone='yes'?>"));
    assert_eq!(document.prolog().len(), 3);
    assert_eq!(document.epilog().len(), 2);
    assert!(matches!(&document.prolog()[2], XmlContent::ProcessingInstruction { target, data, .. } if target == "review" && data == "data"));
    assert_eq!(document.raw(&document.node(0).unwrap().inner_range), Some(""));
}

#[test]
fn declarations_reject_wrong_order_versions_and_encodings() {
    for source in [
        " <?xml version='1.0'?><r/>",
        "<!--before--><?xml version='1.0'?><r/>",
        "<?XML version='1.0'?><r/>",
        "<?xml?><r/>",
        "<?xml encoding='UTF-8' version='1.0'?><r/>",
        "<?xml version='1.0' standalone='yes' encoding='UTF-8'?><r/>",
        "<?xml version='1.0' standalone='maybe'?><r/>",
        "<?xml version='1.0' version='1.0'?><r/>",
        "<?xml version='1.0'encoding='UTF-8'?><r/>",
        "<?xml version='1.&#48;'?><r/>",
        "<r><?xml version='1.0'?></r>",
    ] {
        refuses(source, XmlErrorKind::MalformedXml);
    }
    refuses("<?xml version='1.1'?><r/>", XmlErrorKind::UnsupportedVersion);
    refuses("<?xml version='1.0' encoding='UTF-16'?><r/>", XmlErrorKind::UnsupportedEncoding);
    assert_eq!(parse_xml(&[0xff, 0xfe, b'<', 0], XmlLimits::default()).unwrap_err().kind, XmlErrorKind::UnsupportedEncoding);
    assert_eq!(parse_xml(&[b'<', 0xff], XmlLimits::default()).unwrap_err().kind, XmlErrorKind::InvalidUtf8);
}

#[test]
fn raw_attribute_values_and_xml_whitespace_normalization() {
    let source = "<r a = 'A\tB\r\nC\rD\nE&#x9;&#xA;&#xD;&amp;&lt;&quot;&apos;'>x\r\ny\rz&#xD;</r>";
    let document = parse(source);
    let root = document.node(0).unwrap();
    let attribute = root.attribute("", "a").unwrap();
    assert_eq!(attribute.value, "A B C D E\t\n\r&<\"'");
    assert_eq!(document.raw(&attribute.value_range), Some("A\tB\r\nC\rD\nE&#x9;&#xA;&#xD;&amp;&lt;&quot;&apos;"));
    assert_eq!(document.raw(&attribute.range), Some("a = 'A\tB\r\nC\rD\nE&#x9;&#xA;&#xD;&amp;&lt;&quot;&apos;'"));
    assert_eq!(document.text_content(0).unwrap(), "x\ny\nz\r");
}

#[test]
fn comments_pi_and_cdata_have_distinct_ordered_content() {
    let source = "<r>A<!-- comment &not-an-entity; -->B<?target a &not-an-entity;\r\nb?><![CDATA[<&amp;\r\nraw>]]><c/>Z</r>";
    let document = parse(source);
    let root = document.node(0).unwrap();
    assert_eq!(document.text_content(0).unwrap(), "AB<&amp;\nraw>Z");
    assert_eq!(root.content.len(), 7);
    assert!(matches!(root.content[1], XmlContent::Comment { .. }));
    assert!(matches!(&root.content[3], XmlContent::ProcessingInstruction { target, data, .. } if target == "target" && data == "a &not-an-entity;\nb"));
    match &root.content[4] {
        XmlContent::Text { value, range, cdata } => {
            assert!(*cdata);
            assert_eq!(value, "<&amp;\nraw>");
            assert_eq!(document.raw(range), Some("<![CDATA[<&amp;\r\nraw>]]>"));
        }
        other => panic!("expected CDATA, got {other:?}"),
    }
}

#[test]
fn builtin_and_numeric_entities_decode_once() {
    let document = parse("<r>&amp;lt; &lt;&gt;&apos;&quot; &#65;&#x1F642;&#x10FFFF;</r>");
    assert_eq!(document.text_content(0).unwrap(), "&lt; <>'\" A🙂\u{10ffff}");
    let document = parse("<r xmlns:p='urn:a&amp;b'><p:v/></r>");
    assert_eq!(document.node(1).unwrap().name.namespace, "urn:a&b");
}

#[test]
fn dtd_external_entities_and_billion_laughs_are_forbidden() {
    for source in [
        "<!DOCTYPE r><r/>",
        "<!DOCTYPE r SYSTEM 'https://attacker.invalid/evil.dtd'><r/>",
        "<!DOCTYPE r [<!ENTITY x SYSTEM 'file:///etc/passwd'>]><r>&x;</r>",
        "<!DOCTYPE r [<!ENTITY % remote SYSTEM 'https://attacker.invalid/evil.dtd'>%remote;]><r/>",
        "<!DOCTYPE lolz [<!ENTITY lol 'lol'><!ENTITY lol1 '&lol;&lol;&lol;&lol;'><!ENTITY lol2 '&lol1;&lol1;&lol1;&lol1;'>]><lolz>&lol2;</lolz>",
        "<r><!ENTITY x 'value'></r>",
    ] {
        refuses(source, XmlErrorKind::ForbiddenDtd);
    }
    refuses("<r>&custom;</r>", XmlErrorKind::UnknownEntity);
    refuses("<r a='&custom;'/>", XmlErrorKind::UnknownEntity);
    // Declaration-like strings in literals are data, not directives.
    assert_eq!(parse("<r><![CDATA[<!DOCTYPE r SYSTEM 'x'>]]></r>").text_content(0).unwrap(), "<!DOCTYPE r SYSTEM 'x'>");
}

#[test]
fn invalid_entity_spellings_and_xml_characters_fail_closed() {
    for body in [
        "&", "&amp", "&a b;", "&:x;", "&#;", "&#x;", "&#X41;", "&#-1;", "&#x-1;",
        "&#12;", "&#0;", "&#xD800;", "&#xFFFE;", "&#xFFFF;", "&#x110000;", "&#999999999999999999999;",
        "&#xG;", "&#١;", "&#x1.0;", "\u{0}", "\u{1}", "\u{b}", "\u{fffe}",
    ] {
        refuses(&format!("<r>{body}</r>"), XmlErrorKind::MalformedXml);
    }
    for body in ["&#9;", "&#10;", "&#13;", "&#x20;", "&#xD7FF;", "&#xE000;", "&#xFFFD;", "&#x10000;", "&#x10FFFF;"] {
        parse(&format!("<r>{body}</r>"));
    }
}

#[test]
fn malformed_nesting_attributes_and_root_structure_are_rejected() {
    for source in [
        "<r/><s/>", "before<r/>", "<r/>after", "<r/>\u{a0}", "&#32;<r/>",
        "<![CDATA[ ]]><r/>", "<r/><![CDATA[ ]]>", "<r></s>", "<r><s></r></s>",
        "<r a=1/>", "<r a='1'b='2'/>", "<r a='<wrong'/>", "<r / >", "<r></r extra>",
        "<r>]]></r>", "<r><!-- a--b --></r>", "<r><!-- a---></r>",
        "<r><?a:b data?></r>", "<r><?pi?data?></r>", "<r><?XML?></r>",
        "<r><!ELEMENT x EMPTY></r>",
        "<p:r xmlns:p='urn:same' xmlns:q='urn:same'></q:r>",
    ] {
        refuses(source, XmlErrorKind::MalformedXml);
    }
    for source in ["<:r/>", "<r:/>", "<a:b:c/>", "<r :a='v'/>"] {
        refuses(source, XmlErrorKind::InvalidNamespace);
    }
}

#[test]
fn unicode_ncname_rules_and_qname_values_are_checked() {
    let document = parse("<根 xmlns:前='urn:unicode'><前:名 _a='1'/></根>");
    assert_eq!(document.node(1).unwrap().name.local, "名");
    assert_eq!(document.node(0).unwrap().resolve_qname("前:成员").unwrap().namespace, "urn:unicode");
    for name in ["", "1name", " name", "name ", "a:b", "a b", "\u{300}name", "\u{37e}", "\u{f0000}"] {
        assert!(!is_ncname(name), "{name:?}");
    }
    for name in ["_name", "名字", "n\u{300}", "n\u{b7}", "\u{10000}", "\u{effff}"] {
        assert!(is_ncname(name), "{name:?}");
    }
    for name in ["", "1name", " 前:名", "前:名 ", "前:", ":名", "a:b:c", "missing:member"] {
        assert_eq!(document.node(0).unwrap().resolve_qname(name).unwrap_err().kind, XmlErrorKind::InvalidNamespace, "{name}");
    }
}

#[test]
fn locators_resolve_distinct_siblings_and_exact_bytes() {
    let source = "<r>before<a>1</a><!--x--><a>1</a><b><a>2</a></b></r>";
    let document = parse(source);
    let paths: Vec<_> = (0..document.nodes().len()).map(|id| document.element_path(id).unwrap()).collect();
    assert_eq!(paths, ["/1", "/1/1", "/1/2", "/1/3", "/1/3/1"]);
    let first = document.node(1).unwrap();
    let second = document.node(2).unwrap();
    assert_eq!(document.raw(&first.range), Some("<a>1</a>"));
    assert_eq!(document.raw(&second.range), Some("<a>1</a>"));
    assert_ne!(first.range, second.range);
    assert_eq!(document.node(4).unwrap().parent, Some(3));
}

#[test]
fn all_truncated_prefixes_are_errors_with_in_bounds_offsets() {
    let source = "<r a='é&amp;'><a/>text<![CDATA[more]]><!-- c --><?pi x?></r>";
    for end in 0..source.len() {
        let failure = parse_xml(&source.as_bytes()[..end], XmlLimits::default()).expect_err("proper prefix cannot complete the root");
        assert!(failure.offset <= end, "end={end}, {failure}");
    }
    parse(source);
}

#[test]
fn bad_accessor_indices_and_utf8_ranges_never_panic() {
    let document = parse("<r>é</r>");
    assert!(document.node(usize::MAX).is_none());
    assert!(document.element_path(usize::MAX).is_none());
    assert!(document.text_content(usize::MAX).is_err());
    assert!(document.raw(&(4..5)).is_none());
    assert!(document.raw(&std::ops::Range { start: 8, end: 1 }).is_none());
    assert!(document.raw(&(0..usize::MAX)).is_none());
}

#[test]
fn byte_and_depth_limits_include_root_and_self_closing_nodes() {
    resource("<r/>", XmlLimits { max_input_bytes: 3, ..XmlLimits::default() }, XmlResource::InputBytes);
    resource("<r/>", XmlLimits { max_depth: 0, ..XmlLimits::default() }, XmlResource::Depth);
    resource("<r><a/></r>", XmlLimits { max_depth: 1, ..XmlLimits::default() }, XmlResource::Depth);
    parse_xml(b"<r><a/></r>", XmlLimits { max_depth: 2, ..XmlLimits::default() }).unwrap();
    let source = format!("{}{}", "<r>".repeat(1000), "</r>".repeat(1000));
    resource(&source, XmlLimits::default(), XmlResource::Depth);
}

#[test]
fn node_attribute_and_content_limits_are_enforced() {
    resource("<r><a/></r>", XmlLimits { max_nodes: 1, ..XmlLimits::default() }, XmlResource::Nodes);
    resource("<r a='1' xmlns:p='urn:p'/>", XmlLimits { max_attributes_per_element: 1, ..XmlLimits::default() }, XmlResource::AttributesPerElement);
    resource("<r a='1'><b a='2'/></r>", XmlLimits { max_attributes: 1, ..XmlLimits::default() }, XmlResource::Attributes);
    resource("<r>a<!--x-->b</r>", XmlLimits { max_content_nodes: 2, ..XmlLimits::default() }, XmlResource::ContentNodes);
    resource("<r><a/></r>", XmlLimits { max_content_nodes: 0, ..XmlLimits::default() }, XmlResource::ContentNodes);
}

#[test]
fn decoded_text_budget_counts_entities_attributes_and_pi_data() {
    resource("<r>&#x1F642;</r>", XmlLimits { max_text_bytes: 3, ..XmlLimits::default() }, XmlResource::TextBytes);
    let document = parse_xml(b"<r>&#x1F642;</r>", XmlLimits { max_text_bytes: 4, ..XmlLimits::default() }).unwrap();
    assert_eq!(document.text_content(0).unwrap(), "🙂");
    resource("<r a='ab'>cd</r>", XmlLimits { max_text_bytes: 3, ..XmlLimits::default() }, XmlResource::TextBytes);
    resource("<r><?pi abc?></r>", XmlLimits { max_text_bytes: 2, ..XmlLimits::default() }, XmlResource::TextBytes);
}

#[test]
fn owned_byte_and_name_budgets_prevent_large_name_amplification() {
    resource("<r/>", XmlLimits { max_owned_bytes: 0, ..XmlLimits::default() }, XmlResource::OwnedBytes);
    resource("<long/>", XmlLimits { max_name_bytes: 3, ..XmlLimits::default() }, XmlResource::NameBytes);
    let document = parse_xml(b"<r/>", XmlLimits { max_name_bytes: 3, ..XmlLimits::default() }).unwrap();
    assert_eq!(document.node(0).unwrap().resolve_qname("long").unwrap_err().kind, XmlErrorKind::ResourceLimit(XmlResource::NameBytes));
    let source = format!("<p:r xmlns:p='{}'>{}</p:r>", "x".repeat(400), "<p:a/>".repeat(100));
    resource(&source, XmlLimits { max_owned_bytes: 5000, ..XmlLimits::default() }, XmlResource::OwnedBytes);
}

#[test]
fn namespace_budget_counts_scope_copies_before_allocation() {
    resource("<r/>", XmlLimits { max_namespace_entries: 0, ..XmlLimits::default() }, XmlResource::NamespaceEntries);
    // The base scope, its root copy and the root binding consume three entries.
    // An unchanged child scope shares that map and does not consume more.
    parse_xml(b"<r xmlns:p='urn:a'><p:a/><p:b/></r>", XmlLimits { max_namespace_entries: 3, ..XmlLimits::default() }).unwrap();
    resource("<r xmlns:p='urn:a'><a xmlns:p='urn:b'/></r>", XmlLimits { max_namespace_entries: 4, ..XmlLimits::default() }, XmlResource::NamespaceEntries);
    let source = format!("<r xmlns:p='urn:a'>{}</r>", "<a xmlns:p='urn:b'/>".repeat(100));
    resource(&source, XmlLimits { max_namespace_entries: 30, ..XmlLimits::default() }, XmlResource::NamespaceEntries);
}

#[test]
fn same_bytes_and_limits_produce_identical_tree() {
    let source = "<?xml version='1.0'?><r xmlns:p='urn:example' p:a='&#49;'><p:x>A&amp;B</p:x><p:x xsi='nil'/></r>";
    assert_eq!(parse(source), parse(source));
}
