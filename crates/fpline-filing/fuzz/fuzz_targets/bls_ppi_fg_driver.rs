//! Shared real decoder path for BLS PPI-FG monthly responses. Seeds are synthetic
//! response shapes; the pin is computed from the fuzz input, so this admits bytes for
//! parsing only and is never production evidence.
use fpline_filing::bls::{BlsError, decode_bls_months};
use fpline_xbrl::sha256::sha256_bytes;

/// The series every seed carries. Inputs naming other series exercise the
/// not-found and wrong-series paths.
pub(crate) const SERIES: &str = "WPUFD4131";

pub(crate) fn fuzz_one_input(data: &[u8]) {
    if data.len() > 1024 * 1024 { return; }
    let pin = sha256_bytes(data);
    for (series, year) in [SERIES, "WPUFD49207", "WPSFD49207"].into_iter()
        .flat_map(|id| [(id, 2024), (id, 2025)]) {
        let first = decode_bls_months(data, pin, series, year);
        let second = decode_bls_months(data, pin, series, year);
        assert_eq!(first, second, "BLS decode must be deterministic");
        if let Ok(months) = &first {
            assert_eq!(months.len(), 12);
            for (i, observation) in months.iter().enumerate() {
                assert_eq!(observation.period.year(), year);
                assert_eq!(usize::from(observation.period.month()), i + 1);
                assert!(!observation.raw_token.is_empty(), "an admitted observation keeps its raw token");
                assert!(observation.raw_token.bytes().any(|b| matches!(b, b'1'..=b'9')));
            }
        }
    }
    // A pin that does not match the bytes must be refused before any parsing. Inputs above
    // are capped at the decoder's own 1 MiB bound, so the size refusal cannot pre-empt this.
    let mut wrong = pin;
    wrong[0] ^= 1;
    match decode_bls_months(data, wrong, SERIES, 2025) {
        Err(BlsError::DigestMismatch) => {}
        other => panic!("a mismatched pin must refuse before parsing, got {other:?}"),
    }
}
