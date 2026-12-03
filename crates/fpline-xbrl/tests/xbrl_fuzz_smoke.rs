//! Synthetic driver wiring, never an official FERC oracle or fuzz-run receipt.

#[path = "../fuzz/fuzz_targets/xbrl_form2_driver.rs"]
mod driver;

use fpline_xbrl::sha256::sha256_bytes;
use fpline_xbrl::taxonomy::{
    PinnedResource, PinnedTaxonomyPackage, TaxonomyLimits, TaxonomySet,
    package_manifest_sha256,
};
use fpline_xbrl::xbrl::decode_xbrl_with_limits;

#[test]
fn synthetic_seed_reaches_real_context_unit_and_fact_decoding() {
    let resources = [PinnedResource {
        uri: driver::SYNTHETIC_ENTRYPOINT,
        bytes: driver::SYNTHETIC_SCHEMA,
        sha256: sha256_bytes(driver::SYNTHETIC_SCHEMA),
    }];
    let mut package = PinnedTaxonomyPackage {
        package_id: "synthetic-fuzz-only",
        version: "2025-test",
        entrypoint: driver::SYNTHETIC_ENTRYPOINT,
        resources: &resources,
        package_sha256: [0; 32],
    };
    package.package_sha256 = package_manifest_sha256(&package).unwrap();
    let packages = [package];
    let taxonomy = TaxonomySet::load(&packages, TaxonomyLimits::default()).unwrap();
    let document = decode_xbrl_with_limits(
        driver::SYNTHETIC_INSTANCE, &taxonomy, driver::xbrl_limits(),
    ).unwrap();
    assert_eq!(document.contexts.len(), 1);
    assert_eq!(document.units.len(), 1);
    assert_eq!(document.facts.len(), 2);
    assert_eq!(document.footnote_links.len(), 1);
    assert_eq!(document.footnote_links[0].relationships.len(), 1);
    assert_eq!(document.facts[0].raw_lexical_token, "123.00");
    assert_eq!(document.facts[1].raw_lexical_token, "A &amp; B");
    driver::fuzz_one_input(driver::SYNTHETIC_INSTANCE);
    driver::fuzz_one_input(driver::SYNTHETIC_SCHEMA);
}

#[test]
fn shared_driver_exercises_truncation_mutation_and_hostile_xml() {
    // These deterministic mutations only check the harness wiring. They do not
    // stand in for BD-103's separately seeded million-input parser campaign.
    for source in [driver::SYNTHETIC_INSTANCE, driver::SYNTHETIC_SCHEMA] {
        for end in 0..source.len() {
            driver::fuzz_one_input(&source[..end]);
        }
        let mut mutated = source.to_vec();
        for index in 0..source.len() {
            mutated[index] ^= 0xa5;
            driver::fuzz_one_input(&mutated);
            mutated[index] = source[index];
        }
    }
    for bytes in [
        b"<!DOCTYPE x SYSTEM 'file:///etc/passwd'><x/>".as_slice(),
        b"<!DOCTYPE x [<!ENTITY a 'a'><!ENTITY b '&a;&a;'>]><x>&b;</x>".as_slice(),
        b"<x xmlns:a='urn:same' xmlns:b='urn:same' a:id='1' b:id='2'/>".as_slice(),
        b"<x>&#x110000;</x>".as_slice(),
        b"\xff\xfe<x/>".as_slice(),
    ] {
        driver::fuzz_one_input(bytes);
    }
    driver::fuzz_one_input(&vec![b' '; 256 * 1024 + 1]);
}
