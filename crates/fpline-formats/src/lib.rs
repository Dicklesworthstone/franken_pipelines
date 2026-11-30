#![forbid(unsafe_code)]

//! `fpline-formats` — S0 durable binary and NDJSON codec kit for `franken_pipelines` (BD-013).
//!
//! Depends solely on `fpline-core` (§42.3, L-1) and ships with `#![forbid(unsafe_code)]` (L-3):
//! - [`crc32c`]: pure-Rust Castagnoli CRC32C (`0x82F63B78`, RFC 3720 check `0xE3069283`).
//! - [`kit`]: `FPLN` 16-byte little-endian header, bounded pre-allocation framing,
//!   canonical sorted sets/maps, canonical floats (delegating to `fpline-core::CanonicalF64`),
//!   §39.12 durable format registry, and N / N-1 version dispatch.
//! - [`qty`]: `FMT-QTY-1` neutral signed `i128` quantity and ISO 4217 money wire codec (§38.2).
//! - [`testlog`]: `FMT-TESTLOG-1` (`fpline.testlog/1`) neutral canonical NDJSON wire codec (§57.2).
//! - [`dispatch`]: test-only `kit-dispatch` fixture codec proving N / N-1 migration and N-2
//!   `ArchivedDecoderRequired` without fabricating a fictitious v0 for v1 formats.
//! - [`fuzz_target`]: shared `fpln_codec` fuzz entrypoint and deterministic seeded smoke runner.

pub mod crc32c;
pub mod dispatch;
pub mod error;
pub mod fuzz_target;
pub mod kit;
pub mod qty;
pub mod testlog;

use fpline_core::class::{ClassifiedOutput, OutputSchema};

pub use crc32c::{CRC32C_CHECK_VALUE, CRC32C_POLY_REVERSED, Crc32c, Crc32cHasher, crc32c};
pub use dispatch::{
    DecodedKitDispatch, KIT_DISPATCH_POLICY, KitDispatchRecord, MAX_KIT_DISPATCH_BODY_BYTES,
    decode_kit_dispatch_live, decode_kit_dispatch_v1_archived, encode_kit_dispatch_v1,
    encode_kit_dispatch_v2, encode_kit_dispatch_v3,
};
pub use error::FormatError;
pub use fuzz_target::{FuzzSmokeReport, fuzz_fpln_codec_input, run_fuzz_smoke};
pub use kit::{
    CanonReader, CanonWriter, DEFAULT_MAX_BODY_BYTES, DURABLE_FORMATS, DispatchVersion,
    DurableFormat, FPLN_MAGIC, FrameHeader, FrameRef, HEADER_LEN, MAX_COLLECTION_ITEMS,
    MAX_FIELD_BYTES, TEST_DISPATCH_KIND_TAG, VersionPolicy, decode_frame, decode_frame_for_kind,
    encode_frame,
};
pub use qty::{
    CurrencyCode, FMT_QTY_1_POLICY, FMT_QTY_1_VERSION, MAX_DECIMAL_SCALE, MAX_QTY_BASIS_BYTES,
    MAX_QTY_BODY_BYTES, QuantityKind, WireQty, decode_qty, encode_qty,
};
pub use testlog::{
    CANONICAL_TESTLOG_KEYS, FMT_TESTLOG_1_POLICY, FMT_TESTLOG_1_SCHEMA, FMT_TESTLOG_1_VERSION,
    JsonValue, MAX_TESTLOG_LINE_BYTES, SeedTag, TestlogRecord, TestlogStream, VALID_SEED_KINDS,
    decode_testlog_line, decode_testlog_stream, encode_testlog_line, encode_testlog_stream,
};

/// Returns the [`OutputSchema`] of every public output type exported by `fpline-formats`
/// for INV-SUB-23 classification verification.
#[must_use]
pub fn all_formats_output_schemas() -> Vec<OutputSchema> {
    vec![
        Crc32c::output_schema(),
        FrameHeader::output_schema(),
        CurrencyCode::output_schema(),
        WireQty::output_schema(),
        KitDispatchRecord::output_schema(),
        DecodedKitDispatch::output_schema(),
        TestlogRecord::output_schema(),
        TestlogStream::output_schema(),
        FuzzSmokeReport::output_schema(),
    ]
}
