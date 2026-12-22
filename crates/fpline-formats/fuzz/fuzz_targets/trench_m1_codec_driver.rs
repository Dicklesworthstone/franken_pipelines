//! Fuzz driver for the BD-110 `CELL-MEAS` and `CELL-EP` records, v1 and v2.
//! Whatever decodes must encode back to the same bytes.

use fpline_formats::trench_m1;

#[forbid(unsafe_code)]
pub fn fuzz_one_input(data: &[u8]) {
    if let Ok(decoded) = trench_m1::decode_any(data) {
        let reencoded = decoded
            .reencode()
            .expect("decoded trench_m1 delta must re-encode");
        assert_eq!(reencoded.as_slice(), data);
    }
}
