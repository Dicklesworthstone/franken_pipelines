#![no_main]

//! `cargo-fuzz` harness for `fpln_codec` (BD-013, §39.12, `registries/fuzz_targets.toml`).
//!
//! Delegates directly to the shared `fpln_codec_driver::fuzz_one_input` entrypoint also
//! compiled and exercised by `crates/fpline-formats/tests/e2e_bd_013.rs` (REVIEW-falsepass-7 7.4).
//!
//! Run with: `cargo fuzz run fpln_codec` (from `crates/fpline-formats`).

mod fpln_codec_driver;

use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    fpln_codec_driver::fuzz_one_input(data);
});
