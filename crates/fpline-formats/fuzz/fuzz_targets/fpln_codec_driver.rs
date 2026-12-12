//! Shared pure-Rust fuzz target driver for `fpln_codec` (BD-013, §39.12, REVIEW-falsepass-7 7.4).
//!
//! Compiled and invoked directly by BOTH:
//! - `crates/fpline-formats/fuzz/fuzz_targets/fpln_codec.rs` (`cargo-fuzz` harness);
//! - `crates/fpline-formats/tests/e2e_bd_013.rs` (`bd013_probe_fuzz_smoke`).

use fpline_formats::allocation::{self, AnyAllocationRecord};
use fpline_formats::frame::{self, VersionPolicy};
use fpline_formats::trench_m1;
use fpline_formats::{canonical_set, decode_f64, encode_f64, qty, testlog};

/// Exercises all `fpline-formats` decoders and canonical ordering invariants on arbitrary
/// untrusted bytes: FMT-QTY-1, FPLN framing (N and N-1 live dispatch + canonical round-trip),
/// `canonical_set`, canonical finite `f64`, and FMT-TESTLOG-1 single-line + stream codecs.
#[forbid(unsafe_code)]
pub fn fuzz_one_input(data: &[u8]) {
    // 1. FMT-QTY-1 v1 binary codec + byte-for-byte canonical re-encode.
    if let Ok(parts) = qty::decode(data) {
        let reencoded = qty::encode(&parts).expect("decoded QtyParts must re-encode");
        assert_eq!(reencoded.as_slice(), data);
    }

    // 2. FPLN binary framing (N=3 / N-1=2 dispatch and v1 initial policy)
    //    + canonical frame::encode byte-for-byte round-trip.
    for (kind, policy) in [
        (u16::MAX, VersionPolicy::new(1, 3).unwrap()),
        (qty::KIND, VersionPolicy::initial()),
    ] {
        if let Ok(decoded) = frame::decode(data, kind, policy, 256) {
            let reencoded = frame::encode(decoded.kind, decoded.version, decoded.body, 256)
                .expect("decoded Frame must re-encode within max_body");
            assert_eq!(reencoded.as_slice(), data);
        }
    }

    // 3. Canonical order (`canonical_set`): permutation invariance and duplicate rejection.
    let chunks: Vec<&[u8]> = data.chunks(4).take(16).collect();
    let reversed: Vec<&[u8]> = chunks.iter().rev().copied().collect();
    let fwd = canonical_set(chunks, |c| c.to_vec());
    let rev = canonical_set(reversed, |c| c.to_vec());
    assert_eq!(fwd, rev, "canonical_set must be permutation-invariant");
    if let Ok(sorted) = fwd {
        assert!(
            sorted.windows(2).all(|w| w[0] < w[1]),
            "canonical_set output must be strictly increasing"
        );
    }

    // 4. Canonical little-endian binary64 decode + round-trip.
    if data.len() >= 8 {
        let mut arr = [0u8; 8];
        arr.copy_from_slice(&data[..8]);
        if let Ok(val) = decode_f64(arr) {
            assert_eq!(encode_f64(val), Ok(arr));
        }
    }

    // 5. FMT-TESTLOG-1 v1 single-line and multi-record codecs + canonical round-trip.
    if let Ok(rec) = testlog::Record::decode_line(data) {
        let reencoded = rec
            .encode_line()
            .expect("decoded testlog Record must re-encode");
        assert_eq!(reencoded.as_slice(), data);
    }

    if let Ok(recs) = testlog::decode(data) {
        let reencoded = testlog::encode(&recs).expect("decoded testlog stream must re-encode");
        assert_eq!(reencoded.as_slice(), data);
    }

    // 6. BD-816 neutral S0 allocation contract (sch_ v1/v2, ms_, alc_, curt_, bil_ credit).
    if let Ok(decoded) = allocation::decode_any(data) {
        let reencoded = match decoded {
            AnyAllocationRecord::ScheduledQuantity(d) => {
                if d.wire_version == allocation::SCH_LEGACY_VERSION {
                    d.record
                        .encode_legacy_v1()
                        .expect("decoded legacy v1 sch_ must re-encode")
                } else {
                    d.record.encode_v2().expect("decoded v2 sch_ must re-encode")
                }
            }
            AnyAllocationRecord::MeasurementVintage(m) => {
                m.encode().expect("decoded ms_ must re-encode")
            }
            AnyAllocationRecord::Allocation(a) => a.encode().expect("decoded alc_ must re-encode"),
            AnyAllocationRecord::CurtailmentEvent(c) => {
                c.encode().expect("decoded curt_ must re-encode")
            }
            AnyAllocationRecord::ServiceCreditCitation(s) => {
                s.encode().expect("decoded bil_ credit must re-encode")
            }
        };
        assert_eq!(reencoded.as_slice(), data);
    }

    // 7. BD-110 CELL-MEAS and CELL-EP N/N-1 delta codecs (v1/v2).
    if let Ok(decoded) = trench_m1::decode_any(data) {
        let reencoded = decoded
            .reencode()
            .expect("decoded trench_m1 delta must re-encode");
        assert_eq!(reencoded.as_slice(), data);
    }
}
