#![no_main]

//! `cargo-fuzz` harness for `fpln_codec` (BD-013, §39.12, `registries/fuzz_targets.toml`).
//!
//! Exercises the upstream `fpline-formats` decoders on arbitrary untrusted byte slices:
//! - `fpline_formats::qty::decode` (FMT-QTY-1 v1 binary codec) + canonical re-encode check;
//! - `fpline_formats::frame::decode` (FPLN header/trailer CRC32C framing, N / N-1 dispatch);
//! - `fpline_formats::decode_f64` (canonical finite binary64 rule);
//! - `fpline_formats::testlog::Record::decode_line` and `testlog::decode` (FMT-TESTLOG-1 v1).
//!
//! Run with: `cargo fuzz run fpln_codec` (from `crates/fpline-formats`).

use fpline_formats::frame::{self, VersionPolicy};
use fpline_formats::{decode_f64, encode_f64, qty, testlog};
use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    if let Ok(parts) = qty::decode(data) {
        let reencoded = qty::encode(&parts).expect("decoded QtyParts must re-encode");
        assert_eq!(reencoded.as_slice(), data);
    }

    let _ = frame::decode(data, u16::MAX, VersionPolicy::new(1, 3).unwrap(), 256);

    if data.len() >= 8 {
        let mut arr = [0u8; 8];
        arr.copy_from_slice(&data[..8]);
        if let Ok(val) = decode_f64(arr) {
            assert_eq!(encode_f64(val), Ok(arr));
        }
    }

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
});
