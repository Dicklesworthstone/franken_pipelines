#![no_main]
#![forbid(unsafe_code)]

//! Registered GATE-SEC-01 fuzz target `fpln_codec` for `fpline-formats` (BD-013).
//!
//! Exercises every `fpline-formats` binary and NDJSON decoder (`FPLN` framing,
//! Castagnoli CRC32C, `FMT-QTY-1`, `kit-dispatch` N / N-1 / archived v1,
//! canonical sets/maps/floats, and `FMT-TESTLOG-1`) with bounded pre-allocation
//! failure guarantees and canonical `encode(decode(x)) == x` round-trip assertions.
//!
//! Usage with `cargo-fuzz` (external 24h campaign host):
//!   `cargo fuzz run fpln_codec -- -max_total_time=86400`
//!
//! Deterministic seeded smoke execution in CI / `cargo test`:
//!   invokes the exact same `fpline_formats::fuzz_fpln_codec_input` entrypoint
//!   via `fpline_formats::run_fuzz_smoke`.

libfuzzer_sys::fuzz_target!(|data: &[u8]| {
    fpline_formats::fuzz_fpln_codec_input(data);
});
