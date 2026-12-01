//! Shared XML, pinned taxonomy, and XBRL driver for BD-053.
//!
//! These tiny schemas/instances are synthetic mutation seeds, not official FERC
//! filings, approved taxonomy vintages, or independent financial oracles.

use fpline_xbrl::sha256::sha256_bytes;
use fpline_xbrl::taxonomy::{
    PinnedResource, PinnedTaxonomyPackage, TaxonomyLimits, TaxonomySet,
    package_manifest_sha256,
};
use fpline_xbrl::xbrl::{XbrlLimits, decode_xbrl_with_limits};
use fpline_xbrl::xml::{XmlLimits, parse_xml};

pub const SYNTHETIC_ENTRYPOINT: &str = "https://example.invalid/taxonomy/2025/entry.xsd";
pub const SYNTHETIC_SCHEMA: &[u8] = include_bytes!("../corpus/xbrl_form2/synthetic_schema.xsd");
#[cfg(test)]
pub const SYNTHETIC_INSTANCE: &[u8] = include_bytes!("../corpus/xbrl_form2/synthetic_instance.xml");

fn xml_limits() -> XmlLimits {
    XmlLimits {
        max_input_bytes: 256 * 1024,
        max_depth: 48,
        max_nodes: 8192,
        max_attributes: 16_384,
        max_attributes_per_element: 64,
        max_content_nodes: 16_384,
        max_text_bytes: 512 * 1024,
        max_owned_bytes: 4 * 1024 * 1024,
        max_name_bytes: 2048,
        max_namespace_entries: 16_384,
    }
}

fn taxonomy_limits() -> TaxonomyLimits {
    TaxonomyLimits {
        max_packages: 4,
        max_resources: 64,
        max_total_bytes: 1024 * 1024,
        max_resource_bytes: 256 * 1024,
        max_uri_bytes: 2048,
        max_dependencies: 4096,
        max_concepts: 4096,
        max_graph_visits: 8192,
        max_metadata_bytes: 4 * 1024 * 1024,
        xml: xml_limits(),
    }
}

pub(crate) fn xbrl_limits() -> XbrlLimits {
    XbrlLimits {
        xml: xml_limits(),
        max_contexts: 512,
        max_units: 128,
        max_facts: 4096,
        max_dimensions: 2048,
        max_footnote_links: 64,
        max_footnotes: 256,
        max_footnote_arcs: 1024,
        max_footnote_relationships: 4096,
        max_canonical_bytes: 4 * 1024 * 1024,
    }
}

fn pin<'a>(resources: &'a [PinnedResource<'a>]) -> PinnedTaxonomyPackage<'a> {
    let mut package = PinnedTaxonomyPackage {
        package_id: "synthetic-fuzz-only",
        version: "2025-test",
        entrypoint: SYNTHETIC_ENTRYPOINT,
        resources,
        package_sha256: [0; 32],
    };
    package.package_sha256 = package_manifest_sha256(&package)
        .expect("bounded synthetic package metadata is well-formed");
    package
}

#[forbid(unsafe_code)]
pub fn fuzz_one_input(data: &[u8]) {
    // XML gets every input directly, including invalid UTF-8 and declarations.
    let xml = parse_xml(data, xml_limits());
    assert_eq!(xml, parse_xml(data, xml_limits()));
    if let Ok(xml) = xml {
        assert_eq!(xml.source().as_bytes(), data);
        for node in xml.nodes() {
            assert!(xml.raw(&node.range).is_some());
            assert!(xml.raw(&node.inner_range).is_some());
        }
    }

    let resources = [PinnedResource {
        uri: SYNTHETIC_ENTRYPOINT,
        bytes: SYNTHETIC_SCHEMA,
        sha256: sha256_bytes(SYNTHETIC_SCHEMA),
    }];
    let packages = [pin(&resources)];
    let taxonomy = TaxonomySet::load(&packages, taxonomy_limits())
        .expect("the synthetic schema is a valid local pinned package");
    let first = decode_xbrl_with_limits(data, &taxonomy, xbrl_limits());
    assert_eq!(first, decode_xbrl_with_limits(data, &taxonomy, xbrl_limits()));
    if let Ok(document) = first {
        assert_eq!(document.source().as_bytes(), data);
        let digest = sha256_bytes(data);
        for fact in &document.facts {
            assert_eq!(fact.locator.document_sha256, digest);
            let raw = document.resolve_locator(&fact.locator)
                .expect("a returned locator resolves to its original element");
            assert_eq!(document.source().get(fact.locator.byte_range.clone()), Some(raw));
            if let Some(context) = fact.context_index {
                assert!(context < document.contexts.len());
            }
            if let Some(unit) = fact.unit_index {
                assert!(unit < document.units.len());
            }
        }
    }

    // The same hostile bytes also exercise schema/linkbase discovery. No URI is
    // fetched: references can only resolve inside this one-resource package.
    // Larger inputs already exercised the bounded XML/XBRL rejection paths.
    if data.len() <= taxonomy_limits().max_resource_bytes {
        let resources = [PinnedResource {
            uri: SYNTHETIC_ENTRYPOINT,
            bytes: data,
            sha256: sha256_bytes(data),
        }];
        let packages = [pin(&resources)];
        assert_eq!(
            TaxonomySet::load(&packages, taxonomy_limits()),
            TaxonomySet::load(&packages, taxonomy_limits())
        );
    }
}
