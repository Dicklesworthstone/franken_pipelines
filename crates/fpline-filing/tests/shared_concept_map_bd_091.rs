#![forbid(unsafe_code)]

//! `INV-FILE-04` single-source-of-truth parity test (`BD-055` ingest side vs `BD-091` render side):
//! verifies `fpline_filing::mapping::ConceptMap::load` parses the exact shared file at
//! `registries/ferc_xbrl_concepts/2025-v0.toml` with identical SHA-256 digest and all 10 Page 700 rows.

use fpline_claim::FilingForm;
use fpline_filing::mapping::ConceptMap;
use fpline_xbrl::sha256::sha256_bytes;

#[test]
fn shared_map_single_source_ingest_parses_2025_v0() {
    let raw = include_str!("../../../registries/ferc_xbrl_concepts/2025-v0.toml");
    let sha = sha256_bytes(raw.as_bytes());
    let map = ConceptMap::load(raw, sha).expect("fpline-filing must parse shared 2025-v0.toml");
    assert_eq!(map.id(), "ferc-form6-p700-2025-v0");
    assert_eq!(map.pin().version, "2025-v0");
    assert_eq!(map.sha256(), sha);
    assert_eq!(map.rules().len(), 10);
    for r in map.rules() {
        assert_eq!(r.address().form, FilingForm::Form6);
        assert_eq!(r.address().page, "700");
        assert!(r.collected());
    }
    // Tampering with expected SHA-256 fails closed with FPLINE-REF-242 SchemaDrift.
    let mut wrong = sha;
    wrong[0] ^= 0xff;
    let err = ConceptMap::load(raw, wrong).unwrap_err();
    assert_eq!(err.refusal_code(), 242);
}
