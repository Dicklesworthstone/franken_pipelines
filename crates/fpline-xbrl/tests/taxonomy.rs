//! Synthetic loader regressions, not the independently pinned FERC acceptance
//! fixtures owned by BD-285. No test here confers official filing authority.

use fpline_xbrl::sha256::sha256_bytes;
use fpline_xbrl::taxonomy::{
    Balance, DependencyKind, PeriodType, PinnedResource, PinnedTaxonomyPackage,
    TaxonomyDocumentKind, TaxonomyError, TaxonomyLimits, TaxonomyResource,
    TaxonomySet, UnknownTaxonomyReason, package_manifest_sha256, resolve_uri,
};
use fpline_xbrl::xml::{ExpandedName, XmlErrorKind};

const EMPTY: &[u8] = br#"<xs:schema xmlns:xs="http://www.w3.org/2001/XMLSchema"/>"#;
const ENTRY: &str = "https://example.test/2026/entry.xsd";

fn pin<'a>(uri: &'a str, bytes: &'a [u8]) -> PinnedResource<'a> {
    PinnedResource { uri, bytes, sha256: sha256_bytes(bytes) }
}

fn package<'a>(version: &'a str, entrypoint: &'a str, resources: &'a [PinnedResource<'a>]) -> PinnedTaxonomyPackage<'a> {
    let mut result = PinnedTaxonomyPackage {
        package_id: "synthetic/form2", version, entrypoint, resources, package_sha256: [0; 32],
    };
    result.package_sha256 = package_manifest_sha256(&result).expect("valid synthetic manifest");
    result
}

fn schema(namespace: &str, body: &str) -> String {
    format!(r#"<xs:schema xmlns:xs="http://www.w3.org/2001/XMLSchema"
      xmlns:link="http://www.xbrl.org/2003/linkbase" xmlns:xlink="http://www.w3.org/1999/xlink"
      xmlns:xbrli="http://www.xbrl.org/2003/instance" xmlns:dim="http://xbrl.org/2005/xbrldt"
      xmlns:t="{namespace}" targetNamespace="{namespace}">{body}</xs:schema>"#)
}

fn name(namespace: &str, local: &str) -> ExpandedName {
    ExpandedName { namespace: namespace.to_owned(), local: local.to_owned() }
}

fn hex(text: &str) -> [u8; 32] {
    let mut result = [0; 32];
    for (index, pair) in text.as_bytes().as_chunks::<2>().0.iter().enumerate() {
        result[index] = u8::from_str_radix(std::str::from_utf8(pair).expect("ASCII"), 16).expect("hex");
    }
    result
}

#[test]
fn independent_manifest_digest_uses_framed_owner_pins() {
    // Computed independently with Python hashlib and documented binary framing.
    let resources = [PinnedResource {
        uri: ENTRY, bytes: EMPTY,
        sha256: hex("d842a40bcc01ca25f96365f31c5385cd99397fb0d9938e7f81bb8d7959653e7e"),
    }];
    let package = package("2026-04-01", ENTRY, &resources);
    assert_eq!(package.package_sha256, hex("204ba42b6a1f2a98dc5c27ecb4b0f7a5c649f6601f1261c9ec4fcc78795e6acc"));
    let set = TaxonomySet::load(&[package], TaxonomyLimits::default()).expect("verified bytes");
    assert_eq!(set.resolve(ENTRY).expect("exact entry").entrypoint_sha256, resources[0].sha256);
}

#[test]
fn a_later_vintage_does_not_replace_historical_resource_bytes() {
    let old_uri = "https://example.test/2025-01-01/entry.xsd";
    let shared_uri = "https://example.test/shared.xsd";
    let entry = schema("urn:ferc", r#"<xs:include schemaLocation="https://example.test/shared.xsd"/>"#);
    let old_shared = schema("urn:ferc", r#"<xs:element name="OldValue" id="old" type="xs:decimal"/>"#);
    let new_shared = schema("urn:ferc", r#"<xs:element name="NewValue" id="new" type="xs:decimal"/>"#);
    let old_resources = [pin(old_uri, entry.as_bytes()), pin(shared_uri, old_shared.as_bytes())];
    let new_resources = [pin(ENTRY, entry.as_bytes()), pin(shared_uri, new_shared.as_bytes())];
    let old = package("2025-01-01", old_uri, &old_resources);
    let new = package("2026-04-01", ENTRY, &new_resources);
    let before = TaxonomySet::load(&[old], TaxonomyLimits::default()).expect("old vintage");
    let after = TaxonomySet::load(&[new, old], TaxonomyLimits::default()).expect("both vintages");
    assert_eq!(before.resolve(old_uri), after.resolve(old_uri));
    let historic = after.resolve(old_uri).expect("historic");
    let current = after.resolve(ENTRY).expect("current");
    assert_eq!(historic.resource(shared_uri).expect("historic shared").bytes, old_shared.as_bytes());
    assert_eq!(current.resource(shared_uri).expect("current shared").bytes, new_shared.as_bytes());
    assert!(historic.concept(&name("urn:ferc", "OldValue")).is_some());
    assert!(historic.concept(&name("urn:ferc", "NewValue")).is_none());
    assert_ne!(historic.package_sha256, current.package_sha256);
}

#[test]
fn schema_ref_must_match_the_declared_entrypoint_exactly() {
    let resources = [pin(ENTRY, EMPTY)];
    let set = TaxonomySet::load(&[package("2026-04-01", ENTRY, &resources)], TaxonomyLimits::default()).expect("set");
    for unknown in ["", "entry.xsd", "https://example.test/latest/entry.xsd",
        "https://example.test/2026/./entry.xsd", "https://example.test/2026/entry.xsd#", "https://EXAMPLE.test/2026/entry.xsd"] {
        assert!(matches!(set.resolve(unknown), Err(TaxonomyError::UnknownTaxonomy {
            reason: UnknownTaxonomyReason::UnregisteredEntrypoint, ..
        })), "{unknown}");
    }
}

#[test]
fn the_frozen_census_linkbase_is_retained_but_never_an_entrypoint_fallback() {
    let oracle_uri = "https://example.test/2025-04-01/page520-calculation.xml";
    let oracle = br#"<link:linkbase xmlns:link="http://www.xbrl.org/2003/linkbase"/>"#;
    let resources = [pin(ENTRY, EMPTY), pin(oracle_uri, oracle)];
    let set = TaxonomySet::load(&[package("2026-04-01", ENTRY, &resources)], TaxonomyLimits::default()).expect("set");
    let loaded = set.resolve(ENTRY).expect("2026 entry");
    let retained = loaded.pins.iter().find(|pin| pin.uri == oracle_uri).expect("retained oracle pin");
    assert_eq!(retained.bytes, oracle);
    assert_eq!(retained.sha256, sha256_bytes(oracle));
    assert!(!loaded.contains_resource(oracle_uri));
    assert!(matches!(set.resolve(oracle_uri), Err(TaxonomyError::UnknownTaxonomy { .. })));
    assert!(matches!(set.resolve("https://example.test/2021/entry.xsd"), Err(TaxonomyError::UnknownTaxonomy { .. })));
}

#[test]
fn manifest_digest_mismatch_cannot_be_relabelled_as_a_new_vintage() {
    let resources = [pin(ENTRY, EMPTY)];
    let mut package = package("2026-04-01", ENTRY, &resources);
    package.version = "2027-04-01";
    assert!(matches!(TaxonomySet::load(&[package], TaxonomyLimits::default()), Err(TaxonomyError::UnknownTaxonomy {
        reason: UnknownTaxonomyReason::PackageManifestDigest, ..
    })));
}

#[test]
fn a_changed_entrypoint_hash_is_unknown_taxonomy() {
    let mut resource = pin(ENTRY, EMPTY);
    resource.bytes = b"changed source";
    let resources = [resource];
    let package = package("2026-04-01", ENTRY, &resources);
    assert!(matches!(TaxonomySet::load(&[package], TaxonomyLimits::default()), Err(TaxonomyError::UnknownTaxonomy {
        reason: UnknownTaxonomyReason::ResourceDigest, resource: Some(0),
    })));
}

#[test]
fn hashes_of_unreachable_admitted_resources_are_also_checked() {
    let resources = [pin(ENTRY, EMPTY), PinnedResource {
        uri: "https://example.test/frozen.xml", bytes: b"changed", sha256: sha256_bytes(b"owner-pinned bytes"),
    }];
    assert!(matches!(TaxonomySet::load(&[package("2026-04-01", ENTRY, &resources)], TaxonomyLimits::default()),
        Err(TaxonomyError::UnknownTaxonomy { reason: UnknownTaxonomyReason::ResourceDigest, resource: Some(1) })));
}

#[test]
fn a_declared_entrypoint_must_itself_be_pinned() {
    let resources = [pin("https://example.test/other.xsd", EMPTY)];
    let package = PinnedTaxonomyPackage {
        package_id: "synthetic/form2", version: "2026-04-01", entrypoint: ENTRY, resources: &resources, package_sha256: [0; 32],
    };
    assert!(matches!(TaxonomySet::load(&[package], TaxonomyLimits::default()), Err(TaxonomyError::UnknownTaxonomy {
        reason: UnknownTaxonomyReason::MissingDeclaredEntrypoint, ..
    })));
}

#[test]
fn duplicate_entrypoints_and_resource_uris_are_rejected() {
    let resources = [pin(ENTRY, EMPTY)];
    let package = package("2026-04-01", ENTRY, &resources);
    assert!(matches!(TaxonomySet::load(&[package, package], TaxonomyLimits::default()), Err(TaxonomyError::DuplicateEntrypoint)));
    let repeated = [resources[0], resources[0]];
    let mut duplicate = package;
    duplicate.resources = &repeated;
    assert!(matches!(package_manifest_sha256(&duplicate), Err(TaxonomyError::InvalidPackage { .. })));
}

#[test]
fn another_vintage_cannot_supply_an_unpinned_dependency() {
    let body = schema("urn:ferc", r#"<xs:include schemaLocation="https://example.test/shared.xsd"/>"#);
    let old_resources = [pin(ENTRY, body.as_bytes())];
    let later_resources = [pin("https://example.test/shared.xsd", EMPTY)];
    let old = package("2026-04-01", ENTRY, &old_resources);
    let later = package("2027-04-01", "https://example.test/shared.xsd", &later_resources);
    assert!(matches!(TaxonomySet::load(&[later, old], TaxonomyLimits::default()), Err(TaxonomyError::MissingResource { .. })));
}

#[test]
fn follows_imports_includes_linkbases_and_back_references_without_duplicating_concepts() {
    let entry = schema("urn:ferc", r#"
      <xs:include schemaLocation="shared.xsd"/>
      <xs:import namespace="urn:types" schemaLocation="types.xsd"/>
      <xs:annotation><xs:appinfo><link:linkbaseRef xlink:type="simple" xlink:href="calc.xml"/></xs:appinfo></xs:annotation>
      <xs:element name="Revenue" id="Revenue" type="xs:decimal"/>
    "#);
    let shared = schema("urn:ferc", r#"<xs:include schemaLocation="entry.xsd"/><xs:element name="Cost" id="Cost"/>"#);
    let types = schema("urn:types", r#"<xs:element name="Text" type="xs:string"/>"#);
    let linkbase = br##"<link:linkbase xmlns:link="http://www.xbrl.org/2003/linkbase" xmlns:xlink="http://www.w3.org/1999/xlink">
      <link:calculationLink xlink:type="extended" xlink:role="urn:page:520">
        <link:loc xlink:type="locator" xlink:href="entry.xsd#Revenue" xlink:label="revenue"/>
        <link:loc xlink:type="locator" xlink:href="shared.xsd#Cost" xlink:label="cost"/>
        <link:calculationArc xlink:type="arc" xlink:from="revenue" xlink:to="cost" weight="-1"/>
      </link:calculationLink></link:linkbase>"##;
    let resources = [pin(ENTRY, entry.as_bytes()), pin("https://example.test/2026/shared.xsd", shared.as_bytes()),
        pin("https://example.test/2026/types.xsd", types.as_bytes()), pin("https://example.test/2026/calc.xml", linkbase)];
    let set = TaxonomySet::load(&[package("2026-04-01", ENTRY, &resources)], TaxonomyLimits::default()).expect("complete local graph");
    let loaded = set.resolve(ENTRY).expect("entry");
    assert_eq!(loaded.resources.len(), 4);
    assert_eq!(loaded.concepts.len(), 3);
    assert_eq!(loaded.dependencies.len(), 6);
    assert!(loaded.dependencies.iter().any(|edge| edge.kind == DependencyKind::Import));
    assert_eq!(loaded.dependencies.iter().filter(|edge| edge.kind == DependencyKind::Locator).count(), 2);
    let calculation = loaded.resource("https://example.test/2026/calc.xml").expect("actual linkbase");
    assert_eq!(calculation.bytes, linkbase);
    assert_eq!(calculation.kind, TaxonomyDocumentKind::Linkbase);
    assert!(calculation.linkbases.iter().any(|section| section.role.as_deref() == Some("urn:page:520")));
}

#[test]
fn namespace_qnames_and_concept_declaration_source_are_preserved() {
    let entry = schema("urn:ferc", r#"<xs:element name="RateBase" id="ratebase" type="xbrli:monetaryItemType"
      substitutionGroup="xbrli:item" xbrli:periodType="instant" xbrli:balance="debit" abstract="false" nillable="1"/>"#);
    let resources = [pin(ENTRY, entry.as_bytes())];
    let set = TaxonomySet::load(&[package("2026-04-01", ENTRY, &resources)], TaxonomyLimits::default()).expect("declaration");
    let concept = set.resolve(ENTRY).expect("entry").concept(&name("urn:ferc", "RateBase")).expect("concept");
    assert_eq!(concept.type_name, Some(name("http://www.xbrl.org/2003/instance", "monetaryItemType")));
    assert_eq!(concept.substitution_group, Some(name("http://www.xbrl.org/2003/instance", "item")));
    assert_eq!(concept.period_type, Some(PeriodType::Instant));
    assert_eq!(concept.balance, Some(Balance::Debit));
    assert!(!concept.abstract_);
    assert!(concept.nillable);
    assert_eq!(concept.id.as_deref(), Some("ratebase"));
    assert_eq!(concept.source_uri, ENTRY);
    assert_eq!(concept.element_path, "/1/1");
    assert!(entry[concept.range.clone()].starts_with("<xs:element"));
}

#[test]
fn chameleon_include_adopts_namespace_and_local_type_reference() {
    let entry = schema("urn:ferc", r#"<xs:include schemaLocation="common.xsd"/>"#);
    let common = br#"<xs:schema xmlns:xs="http://www.w3.org/2001/XMLSchema"><xs:element name="Adopted" type="LocalType"/></xs:schema>"#;
    let resources = [pin(ENTRY, entry.as_bytes()), pin("https://example.test/2026/common.xsd", common)];
    let set = TaxonomySet::load(&[package("2026-04-01", ENTRY, &resources)], TaxonomyLimits::default()).expect("chameleon include");
    let loaded = set.resolve(ENTRY).expect("entry");
    let concept = loaded.concept(&name("urn:ferc", "Adopted")).expect("adopted QName");
    assert_eq!(concept.type_name, Some(name("urn:ferc", "LocalType")));
    assert!(loaded.concept(&name("", "Adopted")).is_none());
    let document = loaded.resource("https://example.test/2026/common.xsd").expect("included bytes");
    assert_eq!(document.target_namespace, None);
    assert_eq!(document.effective_namespaces, ["urn:ferc"]);
}

#[test]
fn one_chameleon_document_can_be_adopted_by_two_namespaces() {
    let entry = schema("urn:entry", r#"<xs:import namespace="urn:a" schemaLocation="a.xsd"/><xs:import namespace="urn:b" schemaLocation="b.xsd"/>"#);
    let a = schema("urn:a", r#"<xs:include schemaLocation="shared.xsd"/>"#);
    let b = schema("urn:b", r#"<xs:include schemaLocation="shared.xsd"/>"#);
    let shared = br#"<xs:schema xmlns:xs="http://www.w3.org/2001/XMLSchema"><xs:element name="Shared"/></xs:schema>"#;
    let resources = [pin(ENTRY, entry.as_bytes()), pin("https://example.test/2026/a.xsd", a.as_bytes()),
        pin("https://example.test/2026/b.xsd", b.as_bytes()), pin("https://example.test/2026/shared.xsd", shared)];
    let set = TaxonomySet::load(&[package("2026-04-01", ENTRY, &resources)], TaxonomyLimits::default()).expect("two include contexts");
    let loaded = set.resolve(ENTRY).expect("entry");
    assert_eq!(loaded.concepts.len(), 2);
    assert!(loaded.concept(&name("urn:a", "Shared")).is_some());
    assert!(loaded.concept(&name("urn:b", "Shared")).is_some());
    assert_eq!(loaded.resource("https://example.test/2026/shared.xsd").expect("shared").effective_namespaces, ["urn:a", "urn:b"]);
}

#[test]
fn locator_discovery_cannot_create_a_false_chameleon_namespace() {
    let entry = schema("urn:ferc", r#"<xs:annotation><xs:appinfo>
      <link:linkbaseRef xlink:type="simple" xlink:href="links.xml"/>
      </xs:appinfo></xs:annotation><xs:include schemaLocation="container.xsd"/>"#);
    let container = schema("urn:ferc", r#"<xs:include schemaLocation="shared.xsd"/>"#);
    let shared = br#"<xs:schema xmlns:xs="http://www.w3.org/2001/XMLSchema"><xs:element name="Shared" id="shared"/></xs:schema>"#;
    let linkbase = br##"<link:linkbase xmlns:link="http://www.xbrl.org/2003/linkbase" xmlns:xlink="http://www.w3.org/1999/xlink">
      <link:presentationLink xlink:type="extended" xlink:role="urn:test"><link:loc xlink:type="locator"
      xlink:href="shared.xsd#shared" xlink:label="shared"/></link:presentationLink></link:linkbase>"##;
    let resources = [pin(ENTRY, entry.as_bytes()), pin("https://example.test/2026/container.xsd", container.as_bytes()),
        pin("https://example.test/2026/shared.xsd", shared), pin("https://example.test/2026/links.xml", linkbase)];
    let set = TaxonomySet::load(&[package("2026-04-01", ENTRY, &resources)], TaxonomyLimits::default()).expect("deferred namespace adoption");
    let loaded = set.resolve(ENTRY).expect("entry");
    assert_eq!(loaded.concepts.len(), 1);
    assert!(loaded.concept(&name("urn:ferc", "Shared")).is_some());
    assert!(loaded.concept(&name("", "Shared")).is_none());
}

#[test]
fn import_or_include_namespace_mismatch_is_not_silently_rebound() {
    for declaration in [r#"<xs:import namespace="urn:expected" schemaLocation="other.xsd"/>"#,
        r#"<xs:include schemaLocation="other.xsd"/>"#] {
        let entry = schema("urn:entry", declaration);
        let other = schema("urn:wrong", "");
        let resources = [pin(ENTRY, entry.as_bytes()), pin("https://example.test/2026/other.xsd", other.as_bytes())];
        assert!(matches!(TaxonomySet::load(&[package("2026-04-01", ENTRY, &resources)], TaxonomyLimits::default()),
            Err(TaxonomyError::NamespaceMismatch { .. })));
    }
}

#[test]
fn distinct_duplicate_global_declarations_fail_closed() {
    let entry = schema("urn:ferc", r#"<xs:include schemaLocation="other.xsd"/><xs:element name="Repeated"/>"#);
    let other = schema("urn:ferc", r#"<xs:element name="Repeated"/>"#);
    let resources = [pin(ENTRY, entry.as_bytes()), pin("https://example.test/2026/other.xsd", other.as_bytes())];
    assert!(matches!(TaxonomySet::load(&[package("2026-04-01", ENTRY, &resources)], TaxonomyLimits::default()),
        Err(TaxonomyError::DuplicateConcept { .. })));
}

#[test]
fn repeated_import_of_the_same_document_retains_edges_but_not_duplicate_concepts() {
    let entry = schema("urn:entry", r#"<xs:import namespace="urn:common" schemaLocation="common.xsd"/><xs:import namespace="urn:common" schemaLocation="common.xsd"/>"#);
    let common = schema("urn:common", r#"<xs:element name="Once"/>"#);
    let resources = [pin(ENTRY, entry.as_bytes()), pin("https://example.test/2026/common.xsd", common.as_bytes())];
    let set = TaxonomySet::load(&[package("2026-04-01", ENTRY, &resources)], TaxonomyLimits::default()).expect("shared import");
    let loaded = set.resolve(ENTRY).expect("entry");
    assert_eq!(loaded.dependencies.len(), 2);
    assert_eq!(loaded.concepts.len(), 1);
}

#[test]
fn nested_xml_base_resolves_against_the_pinned_source_document() {
    let entry = br#"<xs:schema xmlns:xs="http://www.w3.org/2001/XMLSchema"
      xmlns:link="http://www.xbrl.org/2003/linkbase" xmlns:xlink="http://www.w3.org/1999/xlink"
      xml:base="../shared/" targetNamespace="urn:entry">
      <xs:annotation><xs:appinfo xml:base="links/"><link:linkbaseRef xlink:type="simple" xlink:href="calc.xml"/></xs:appinfo></xs:annotation>
    </xs:schema>"#;
    let linkbase = br#"<link:linkbase xmlns:link="http://www.xbrl.org/2003/linkbase"/>"#;
    let target = "https://example.test/shared/links/calc.xml";
    let resources = [pin(ENTRY, entry), pin(target, linkbase)];
    let set = TaxonomySet::load(&[package("2026-04-01", ENTRY, &resources)], TaxonomyLimits::default()).expect("xml:base graph");
    let loaded = set.resolve(ENTRY).expect("entry");
    assert!(loaded.contains_resource(target));
    assert_eq!(loaded.dependencies[0].reference, "calc.xml");
    assert_eq!(loaded.dependencies[0].target_uri, target);
}

#[test]
fn inline_linkbases_keep_original_byte_ranges_and_local_locators() {
    let inline = r##"<link:presentationLink xlink:type="extended" xlink:role="urn:inline"><link:loc xlink:type="locator" xlink:href="#Item" xlink:label="item"/></link:presentationLink>"##;
    let entry = schema("urn:ferc", &format!(r#"<xs:annotation><xs:appinfo>{inline}</xs:appinfo></xs:annotation><xs:element name="Item" id="Item"/>"#));
    let resources = [pin(ENTRY, entry.as_bytes())];
    let set = TaxonomySet::load(&[package("2026-04-01", ENTRY, &resources)], TaxonomyLimits::default()).expect("inline linkbase");
    let loaded = set.resolve(ENTRY).expect("entry");
    let doc = loaded.resource(ENTRY).expect("source");
    assert_eq!(doc.linkbases.len(), 1);
    assert_eq!(&doc.bytes[doc.linkbases[0].range.clone()], inline.as_bytes());
    assert_eq!(loaded.dependencies[0].fragment.as_deref(), Some("Item"));
    assert_eq!(loaded.dependencies[0].target_uri, ENTRY);
}

#[test]
fn schema_documentation_examples_do_not_create_dependencies() {
    let entry = schema("urn:ferc", r#"<xs:annotation><xs:documentation>
      <link:linkbaseRef xlink:type="simple" xlink:href="unavailable-example.xml"/>
      </xs:documentation></xs:annotation>"#);
    let resources = [pin(ENTRY, entry.as_bytes())];
    let set = TaxonomySet::load(&[package("2026-04-01", ENTRY, &resources)], TaxonomyLimits::default()).expect("documentation only");
    assert!(set.resolve(ENTRY).expect("entry").dependencies.is_empty());
}

#[test]
fn role_and_arcrole_references_target_actual_pinned_declarations() {
    let entry = schema("urn:ferc", r##"<xs:annotation><xs:appinfo>
      <link:roleType id="role" roleURI="urn:role"/>
      <link:arcroleType id="arcrole" arcroleURI="urn:arcrole" cyclesAllowed="any"/>
      <link:linkbase><link:roleRef xlink:type="simple" xlink:href="#role" roleURI="urn:role"/>
      <link:arcroleRef xlink:type="simple" xlink:href="#arcrole" arcroleURI="urn:arcrole"/></link:linkbase>
      </xs:appinfo></xs:annotation>"##);
    let resources = [pin(ENTRY, entry.as_bytes())];
    let set = TaxonomySet::load(&[package("2026-04-01", ENTRY, &resources)], TaxonomyLimits::default()).expect("local role declarations");
    assert_eq!(set.resolve(ENTRY).expect("entry").dependencies.len(), 2);
}

#[test]
fn instance_reference_helper_resolves_retained_ids_without_reparsing() {
    let entry = schema("urn:ferc", r#"<xs:annotation><xs:appinfo>
      <link:roleType id="report" roleURI="urn:report"/>
      <link:arcroleType id="relates" arcroleURI="urn:relates" cyclesAllowed="any"/>
      <link:linkbase id="inline"/>
      </xs:appinfo></xs:annotation><xs:element name="Value" id="value"/>"#);
    let resources = [pin(ENTRY, entry.as_bytes())];
    let set = TaxonomySet::load(&[package("2026-04-01", ENTRY, &resources)], TaxonomyLimits::default()).expect("retained target index");
    let loaded = set.resolve(ENTRY).expect("entry");
    for (fragment, kind, role) in [
        ("report", DependencyKind::RoleRef, Some("urn:report")),
        ("relates", DependencyKind::ArcroleRef, Some("urn:relates")),
        ("inline", DependencyKind::LinkbaseRef, None),
        ("value", DependencyKind::TypedDomainRef, None),
    ] {
        let target = loaded.validate_reference(&format!("{ENTRY}#{fragment}"), kind, role).expect("verified target");
        assert_eq!(target.uri, ENTRY);
        assert_eq!(target.sha256, sha256_bytes(entry.as_bytes()));
        assert_eq!(target.bytes, entry.as_bytes());
    }
}

#[test]
fn instance_reference_helper_refuses_missing_wrong_kind_and_wrong_role_targets() {
    let entry = schema("urn:ferc", r#"<xs:annotation><xs:appinfo>
      <link:roleType id="report" roleURI="urn:report"/>
      <link:arcroleType id="relates" arcroleURI="urn:relates" cyclesAllowed="any"/>
      </xs:appinfo></xs:annotation><xs:element name="Value" id="value"/>"#);
    let resources = [pin(ENTRY, entry.as_bytes())];
    let set = TaxonomySet::load(&[package("2026-04-01", ENTRY, &resources)], TaxonomyLimits::default()).expect("taxonomy");
    let loaded = set.resolve(ENTRY).expect("entry");
    for (fragment, kind, role) in [
        ("missing", DependencyKind::RoleRef, Some("urn:report")),
        ("value", DependencyKind::RoleRef, Some("urn:report")),
        ("report", DependencyKind::ArcroleRef, Some("urn:report")),
        ("report", DependencyKind::RoleRef, Some("urn:wrong")),
        ("report", DependencyKind::RoleRef, None),
        ("relates", DependencyKind::ArcroleRef, Some("urn:wrong")),
        ("value", DependencyKind::LinkbaseRef, None),
    ] {
        assert!(matches!(loaded.validate_reference(&format!("{ENTRY}#{fragment}"), kind, role),
            Err(TaxonomyError::InvalidLinkbase { .. })), "{fragment} {kind:?}");
    }
    assert!(matches!(loaded.validate_reference(ENTRY, DependencyKind::LinkbaseRef, None), Err(TaxonomyError::InvalidLinkbase { .. })));
    assert!(matches!(loaded.validate_reference(ENTRY, DependencyKind::RoleRef, Some("urn:report")), Err(TaxonomyError::InvalidLinkbase { .. })));
}

#[test]
fn reference_helper_checks_uri_syntax_and_exact_discovered_membership() {
    let extra_uri = "https://example.test/frozen.xml";
    let extra = br#"<link:linkbase xmlns:link="http://www.xbrl.org/2003/linkbase"/>"#;
    let resources = [pin(ENTRY, EMPTY), pin(extra_uri, extra)];
    let set = TaxonomySet::load(&[package("2026-04-01", ENTRY, &resources)], TaxonomyLimits::default()).expect("taxonomy");
    let loaded = set.resolve(ENTRY).expect("entry");
    assert!(matches!(loaded.validate_reference(&format!("{ENTRY}#a#b"), DependencyKind::RoleRef, Some("urn:role")),
        Err(TaxonomyError::InvalidUri { .. })));
    for uri in [extra_uri, "https://example.test/unpinned.xml"] {
        assert!(matches!(loaded.validate_reference(uri, DependencyKind::LinkbaseRef, None), Err(TaxonomyError::UnknownTaxonomy {
            reason: UnknownTaxonomyReason::UnregisteredResource, ..
        })));
    }
}

#[test]
fn graph_role_uri_mismatch_uses_the_same_target_validation_as_instances() {
    let entry = schema("urn:ferc", r##"<xs:annotation><xs:appinfo>
      <link:roleType id="report" roleURI="urn:report"/>
      <link:linkbase><link:roleRef xlink:type="simple" xlink:href="#report" roleURI="urn:wrong"/></link:linkbase>
      </xs:appinfo></xs:annotation>"##);
    let resources = [pin(ENTRY, entry.as_bytes())];
    assert!(matches!(TaxonomySet::load(&[package("2026-04-01", ENTRY, &resources)], TaxonomyLimits::default()),
        Err(TaxonomyError::InvalidLinkbase { detail: "role reference URI disagrees with its declaration", .. })));
}

#[test]
fn a_quoted_role_type_in_documentation_is_not_a_role_declaration() {
    let entry = schema("urn:ferc", r#"<xs:annotation><xs:documentation>
      <link:roleType id="example" roleURI="urn:example"/>
      </xs:documentation></xs:annotation>"#);
    let resources = [pin(ENTRY, entry.as_bytes())];
    let set = TaxonomySet::load(&[package("2026-04-01", ENTRY, &resources)], TaxonomyLimits::default()).expect("documentation preserved");
    assert!(matches!(set.resolve(ENTRY).expect("entry").validate_reference(&format!("{ENTRY}#example"), DependencyKind::RoleRef, Some("urn:example")),
        Err(TaxonomyError::InvalidLinkbase { .. })));
}

#[test]
fn missing_fragment_or_wrong_role_target_is_a_typed_refusal() {
    for href in ["#missing", "#Item"] {
        let entry = schema("urn:ferc", &format!(r#"<xs:annotation><xs:appinfo><link:linkbase>
          <link:roleRef xlink:type="simple" xlink:href="{href}" roleURI="urn:role"/>
          </link:linkbase></xs:appinfo></xs:annotation><xs:element name="Item" id="Item"/>"#));
        let resources = [pin(ENTRY, entry.as_bytes())];
        assert!(matches!(TaxonomySet::load(&[package("2026-04-01", ENTRY, &resources)], TaxonomyLimits::default()),
            Err(TaxonomyError::InvalidLinkbase { .. })));
    }
}

#[test]
fn a_typed_dimension_domain_reference_is_resolved_and_retained() {
    let entry = schema("urn:ferc", r##"<xs:element name="StationDomain" id="domain" type="xs:string"/>
      <xs:element name="StationAxis" dim:typedDomainRef="#domain"/>"##);
    let resources = [pin(ENTRY, entry.as_bytes())];
    let set = TaxonomySet::load(&[package("2026-04-01", ENTRY, &resources)], TaxonomyLimits::default()).expect("typed dimension");
    let loaded = set.resolve(ENTRY).expect("entry");
    assert_eq!(loaded.dependencies[0].kind, DependencyKind::TypedDomainRef);
    assert_eq!(loaded.concept(&name("urn:ferc", "StationAxis")).expect("axis").typed_domain_ref.as_deref(), Some("#domain"));
}

#[test]
fn unsupported_schema_component_replacement_and_unlocated_imports_refuse() {
    for body in [r#"<xs:redefine schemaLocation="other.xsd"/>"#, r#"<xs:override schemaLocation="other.xsd"/>"#,
        r#"<xs:import namespace="urn:unlocated"/>"#] {
        let entry = schema("urn:ferc", body);
        let resources = [pin(ENTRY, entry.as_bytes())];
        assert!(matches!(TaxonomySet::load(&[package("2026-04-01", ENTRY, &resources)], TaxonomyLimits::default()),
            Err(TaxonomyError::UnsupportedSchema { .. })));
    }
}

#[test]
fn malformed_xml_and_dtds_never_enter_the_local_graph() {
    let malformed = [
        b"<xs:schema".as_slice(),
        br#"<!DOCTYPE schema [<!ENTITY x SYSTEM "file:///private">]><schema>&x;</schema>"#.as_slice(),
    ];
    for bytes in malformed {
        let resources = [pin(ENTRY, bytes)];
        assert!(matches!(TaxonomySet::load(&[package("2026-04-01", ENTRY, &resources)], TaxonomyLimits::default()),
            Err(TaxonomyError::MalformedXml { .. })));
    }
    let resources = [pin(ENTRY, malformed[1])];
    let error = TaxonomySet::load(&[package("2026-04-01", ENTRY, &resources)], TaxonomyLimits::default()).expect_err("DTD refused");
    assert!(matches!(error, TaxonomyError::MalformedXml { error, .. } if error.kind == XmlErrorKind::ForbiddenDtd));
}

#[test]
fn a_linkbase_cannot_be_registered_as_a_schema_entrypoint() {
    let resources = [pin(ENTRY, br#"<link:linkbase xmlns:link="http://www.xbrl.org/2003/linkbase"/>"#)];
    assert!(matches!(TaxonomySet::load(&[package("2026-04-01", ENTRY, &resources)], TaxonomyLimits::default()),
        Err(TaxonomyError::NamespaceMismatch { .. })));
}

#[test]
fn invalid_concept_values_cannot_be_silently_coerced() {
    for body in [r#"<xs:element name="Value" abstract="yes"/>"#,
        r#"<xs:element name="Value" xbrli:periodType="snapshot"/>"#,
        r#"<xs:element name="Value" xbrli:balance="neutral"/>"#,
        r#"<xs:element name="bad:name"/>"#] {
        let entry = schema("urn:ferc", body);
        let resources = [pin(ENTRY, entry.as_bytes())];
        assert!(matches!(TaxonomySet::load(&[package("2026-04-01", ENTRY, &resources)], TaxonomyLimits::default()),
            Err(TaxonomyError::InvalidSchema { .. })));
    }
}

#[test]
fn manifest_order_is_irrelevant_but_boundaries_and_identity_are_not() {
    let first = [pin(ENTRY, EMPTY), pin("https://example.test/unreferenced.txt", b"pin me")];
    let second = [first[1], first[0]];
    let a = package("2026-04-01", ENTRY, &first);
    let b = package("2026-04-01", ENTRY, &second);
    assert_eq!(a.package_sha256, b.package_sha256);
    assert_eq!(TaxonomySet::load(&[a], TaxonomyLimits::default()), TaxonomySet::load(&[b], TaxonomyLimits::default()));
    let mut left = a;
    left.package_id = "ab";
    left.version = "c";
    let mut right = a;
    right.package_id = "a";
    right.version = "bc";
    assert_ne!(package_manifest_sha256(&left), package_manifest_sha256(&right));
}

#[test]
fn graph_and_input_limits_apply_before_unbounded_traversal() {
    let entry = schema("urn:ferc", r#"<xs:include schemaLocation="entry.xsd"/><xs:element name="Value"/>"#);
    let resources = [pin(ENTRY, entry.as_bytes())];
    let package = package("2026-04-01", ENTRY, &resources);
    let cases = [
        (TaxonomyLimits { max_packages: 0, ..TaxonomyLimits::default() }, TaxonomyResource::Packages),
        (TaxonomyLimits { max_resources: 0, ..TaxonomyLimits::default() }, TaxonomyResource::Resources),
        (TaxonomyLimits { max_total_bytes: 1, ..TaxonomyLimits::default() }, TaxonomyResource::TotalBytes),
        (TaxonomyLimits { max_resource_bytes: 1, ..TaxonomyLimits::default() }, TaxonomyResource::ResourceBytes),
        (TaxonomyLimits { max_dependencies: 0, ..TaxonomyLimits::default() }, TaxonomyResource::Dependencies),
        (TaxonomyLimits { max_concepts: 0, ..TaxonomyLimits::default() }, TaxonomyResource::Concepts),
        (TaxonomyLimits { max_graph_visits: 1, ..TaxonomyLimits::default() }, TaxonomyResource::GraphVisits),
        (TaxonomyLimits { max_metadata_bytes: 1, ..TaxonomyLimits::default() }, TaxonomyResource::MetadataBytes),
    ];
    for (limits, resource) in cases {
        assert_eq!(TaxonomySet::load(&[package], limits), Err(TaxonomyError::ResourceLimit(resource)));
    }
}

#[test]
fn limits_are_shared_across_packages_not_reset_per_vintage() {
    let a_uri = "https://example.test/a.xsd";
    let b_uri = "https://example.test/b.xsd";
    let a = [pin(a_uri, EMPTY)];
    let b = [pin(b_uri, EMPTY)];
    let limits = TaxonomyLimits { max_resources: 1, ..TaxonomyLimits::default() };
    assert_eq!(TaxonomySet::load(&[package("a", a_uri, &a), package("b", b_uri, &b)], limits),
        Err(TaxonomyError::ResourceLimit(TaxonomyResource::Resources)));
}

#[test]
fn relative_local_names_resolve_without_filesystem_access() {
    let entry = schema("urn:ferc", r#"<xs:include schemaLocation="../shared.xsd"/>"#);
    let shared = schema("urn:ferc", r#"<xs:element name="Shared"/>"#);
    let resources = [pin("2026/entry.xsd", entry.as_bytes()), pin("shared.xsd", shared.as_bytes())];
    let set = TaxonomySet::load(&[package("2026-04-01", "2026/entry.xsd", &resources)], TaxonomyLimits::default()).expect("local identifiers");
    assert!(set.resolve("2026/entry.xsd").expect("entry").contains_resource("shared.xsd"));
}

#[test]
fn rfc3986_reference_resolution_preserves_queries_and_fragments() {
    // RFC 3986 sections 5.4.1 and 5.4.2; these are format examples, not sources.
    let base = "http://a/b/c/d;p?q";
    for (reference, expected) in [
        ("g:h", "g:h"), ("g", "http://a/b/c/g"), ("./g", "http://a/b/c/g"),
        ("g/", "http://a/b/c/g/"), ("/g", "http://a/g"), ("//g", "http://g"),
        ("?y", "http://a/b/c/d;p?y"), ("g?y", "http://a/b/c/g?y"),
        ("#s", "http://a/b/c/d;p?q#s"), ("g#s", "http://a/b/c/g#s"),
        ("g?y#s", "http://a/b/c/g?y#s"), (";x", "http://a/b/c/;x"),
        ("g;x", "http://a/b/c/g;x"), ("g;x?y#s", "http://a/b/c/g;x?y#s"),
        ("", "http://a/b/c/d;p?q"), (".", "http://a/b/c/"), ("./", "http://a/b/c/"),
        ("..", "http://a/b/"), ("../", "http://a/b/"), ("../g", "http://a/b/g"),
        ("../..", "http://a/"), ("../../", "http://a/"), ("../../g", "http://a/g"),
        ("../../../g", "http://a/g"), ("../../../../g", "http://a/g"),
        ("/./g", "http://a/g"), ("/../g", "http://a/g"), ("g.", "http://a/b/c/g."),
        (".g", "http://a/b/c/.g"), ("g..", "http://a/b/c/g.."), ("..g", "http://a/b/c/..g"),
        ("./../g", "http://a/b/g"), ("./g/.", "http://a/b/c/g/"),
        ("g/./h", "http://a/b/c/g/h"), ("g/../h", "http://a/b/c/h"),
        ("g;x=1/./y", "http://a/b/c/g;x=1/y"), ("g;x=1/../y", "http://a/b/c/y"),
        ("g?y/./x", "http://a/b/c/g?y/./x"), ("g?y/../x", "http://a/b/c/g?y/../x"),
        ("g#s/./x", "http://a/b/c/g#s/./x"), ("g#s/../x", "http://a/b/c/g#s/../x"),
        ("http:g", "http:g"),
    ] {
        assert_eq!(resolve_uri(base, reference).expect("valid reference"), expected, "{reference}");
    }
    assert_eq!(resolve_uri("http://a", "g").expect("empty authority path"), "http://a/g");
    assert_eq!(resolve_uri("http://a/b?old#fragment", "?").expect("empty query"), "http://a/b?");
}

#[test]
fn uri_resolution_never_percent_decodes_or_accepts_ambiguous_input() {
    assert_eq!(resolve_uri("https://example.test/a/", "%2e%2e/entry.xsd").expect("opaque escape"),
        "https://example.test/a/%2e%2e/entry.xsd");
    for reference in ["has space.xsd", "back\\slash", "%", "%0", "%XY", "1bad:scheme", "a#b#c", "é.xsd",
        "bad[segment]", "?query[0]", "#fragment[0]", "http://[not-ip]/", "http://[::1/", "http://[:::1]/",
        "http://[1:2:3:4:5:6:7:8:9]/", "http://[::ffff:999.1.2.3]/", "http://host:non-port/"] {
        assert!(matches!(resolve_uri(ENTRY, reference), Err(TaxonomyError::InvalidUri { .. })), "{reference}");
    }
    assert_eq!(resolve_uri("http://[::1]:8080/a/", "b").expect("IPv6 literal"), "http://[::1]:8080/a/b");
    assert_eq!(resolve_uri("http://[::ffff:192.0.2.1]/", "b").expect("embedded IPv4 literal"), "http://[::ffff:192.0.2.1]/b");
}

#[test]
fn empty_sets_and_identical_reloads_are_deterministic() {
    assert_eq!(TaxonomySet::empty(), TaxonomySet::load(&[], TaxonomyLimits::default()).expect("empty set"));
    let resources = [pin(ENTRY, EMPTY)];
    let package = package("2026-04-01", ENTRY, &resources);
    assert_eq!(TaxonomySet::load(&[package], TaxonomyLimits::default()), TaxonomySet::load(&[package], TaxonomyLimits::default()));
}
