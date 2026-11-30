//! Fuzz entrypoint and deterministic seeded fuzz-smoke runner for `fpln_codec`
//! (`registries/fuzz_targets.toml`, BD-013, GATE-SEC-01).
//!
//! Invoked both by `crates/fpline-formats/fuzz/fuzz_targets/fpln_codec.rs` (libFuzzer /
//! cargo-fuzz target) and by deterministic seeded smoke tests in `unit_and_properties.rs`
//! and `e2e_bd_013.rs`.

use fpline_core::class::{ClassifiedOutput, FieldClass, OutputClass, OutputSchema};
use fpline_core::hash::{Digest32, Hasher};

use crate::crc32c::crc32c;
use crate::dispatch::{decode_kit_dispatch_live, decode_kit_dispatch_v1_archived, encode_kit_dispatch_v3};
use crate::kit::{
    CanonReader, DEFAULT_MAX_BODY_BYTES, MAX_COLLECTION_ITEMS, decode_frame, encode_frame,
};
use crate::qty::{decode_qty, encode_qty};
use crate::testlog::{decode_testlog_line, decode_testlog_stream, encode_testlog_line, encode_testlog_stream};

/// Core fuzz target executed on every arbitrary untrusted byte slice `data`.
///
/// Invariants asserted on every input:
/// 1. Zero panics, zero OOM, bounded execution across every decoder.
/// 2. Whenever any canonical decoder accepts `data`, re-encoding the decoded value
///    must succeed and reproduce canonical bytes (and for live v3 / v1 canonical
///    records, reproduce the exact input bytes).
pub fn fuzz_fpln_codec_input(data: &[u8]) {
    // 1. CRC32C never panics on any slice.
    let _ = crc32c(data);

    // 2. Generic FPLN frame decoder + round-trip check.
    if let Ok(frame) = decode_frame(data, DEFAULT_MAX_BODY_BYTES)
        && frame.header.version >= 1
    {
        let re = encode_frame(
            frame.header.format_kind,
            frame.header.version,
            frame.body,
            DEFAULT_MAX_BODY_BYTES,
        )
        .expect("re-encoding a verified FPLN frame must succeed");
        assert_eq!(re.as_slice(), data, "FPLN frame encode(decode(x)) must equal x");
    }

    // 3. FMT-QTY-1 neutral quantity decoder + canonical round-trip check.
    if let Ok(qty) = decode_qty(data) {
        let re = encode_qty(&qty).expect("re-encoding decoded WireQty must succeed");
        assert_eq!(re.as_slice(), data, "FMT-QTY-1 encode(decode(x)) must equal x");
    }

    // 4. Test-only kit-dispatch live (N / N-1) and archived (v1) decoders.
    if let Ok(dec) = decode_kit_dispatch_live(data) {
        let re_v3 = encode_kit_dispatch_v3(&dec.record)
            .expect("re-encoding decoded kit-dispatch record at v3 must succeed");
        if dec.wire_version == 3 {
            assert_eq!(
                re_v3.as_slice(),
                data,
                "kit-dispatch v3 encode(decode(x)) must equal x"
            );
        }
        let redec = decode_kit_dispatch_live(&re_v3)
            .expect("re-decoding migrated kit-dispatch v3 record must succeed");
        assert_eq!(redec.record, dec.record);
    }
    if let Ok(arch) = decode_kit_dispatch_v1_archived(data) {
        assert_eq!(arch.wire_version, 1);
    }

    // 5. Canonical reader primitives (float, set, map) bounded failure.
    {
        let mut r = CanonReader::new(data);
        let _ = r.read_canonical_f64();
    }
    {
        let mut r = CanonReader::new(data);
        let _ = r.read_canonical_set(MAX_COLLECTION_ITEMS);
    }
    {
        let mut r = CanonReader::new(data);
        let _ = r.read_canonical_map(MAX_COLLECTION_ITEMS);
    }

    // 6. FMT-TESTLOG-1 line and stream codecs (UTF-8 inputs).
    if let Ok(s) = std::str::from_utf8(data)
        && let Ok(rec) = decode_testlog_line(s)
    {
        let re = encode_testlog_line(&rec).expect("re-encoding decoded TestlogRecord must succeed");
        assert_eq!(re.as_str(), s, "FMT-TESTLOG-1 line encode(decode(x)) must equal x");
    }
    if let Ok(stream) = decode_testlog_stream(data) {
        let re = encode_testlog_stream(&stream.records)
            .expect("re-encoding decoded TestlogStream must succeed");
        assert_eq!(re.as_slice(), data, "FMT-TESTLOG-1 stream encode(decode(x)) must equal x");
    }
}

/// Deterministic summary of a bounded seeded fuzz-smoke run (`Exact` / `BitwisePortable`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FuzzSmokeReport {
    pub seed: u64,
    pub inputs_executed: u64,
    pub crashes: u64,
    pub corpus_digest: Digest32,
}

impl ClassifiedOutput for FuzzSmokeReport {
    fn output_schema() -> OutputSchema {
        OutputSchema {
            type_name: "fpline_formats::fuzz_target::FuzzSmokeReport",
            authoritative: true,
            fields: vec![
                FieldClass::classified("seed", OutputClass::Exact),
                FieldClass::classified("inputs_executed", OutputClass::Exact),
                FieldClass::classified("crashes", OutputClass::Exact),
                FieldClass::classified("corpus_digest", OutputClass::BitwisePortable),
            ],
        }
    }
}

struct SplitMix64(u64);
impl SplitMix64 {
    fn next_u64(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }
}

/// Executes a deterministic seeded mutation + random fuzz-smoke sweep over `seed_corpus`
/// for `iterations` inputs, returning the corpus digest and zero-crash count.
#[must_use]
pub fn run_fuzz_smoke(seed: u64, seed_corpus: &[&[u8]], iterations: u64) -> FuzzSmokeReport {
    let mut corpus_hasher = Hasher::new();
    for item in seed_corpus {
        corpus_hasher.update(&(item.len() as u64).to_le_bytes());
        corpus_hasher.update(item);
        fuzz_fpln_codec_input(item);
    }

    let mut rng = SplitMix64(seed);
    let mut buf = Vec::with_capacity(512);
    for i in 0..iterations {
        buf.clear();
        if !seed_corpus.is_empty() && (i % 3) != 2 {
            let base = seed_corpus[(rng.next_u64() as usize) % seed_corpus.len()];
            buf.extend_from_slice(base);
            let mode = rng.next_u64() % 6;
            match mode {
                // Single bit flip
                0 if !buf.is_empty() => {
                    let pos = (rng.next_u64() as usize) % buf.len();
                    let bit = 1u8 << ((rng.next_u64() as u8) & 7);
                    buf[pos] ^= bit;
                }
                // Truncation
                1 if !buf.is_empty() => {
                    let new_len = (rng.next_u64() as usize) % buf.len();
                    buf.truncate(new_len);
                }
                // Oversized length injection at header bytes 8..12
                2 if buf.len() >= 12 => {
                    buf[8..12].copy_from_slice(&0xFFFF_FFFEu32.to_le_bytes());
                }
                // Version mutation at header bytes 6..8
                3 if buf.len() >= 8 => {
                    let v = (rng.next_u64() % 6) as u16;
                    buf[6..8].copy_from_slice(&v.to_le_bytes());
                }
                // Trailing byte append
                4 => {
                    buf.push((rng.next_u64() & 0xFF) as u8);
                }
                // Random byte overwrite
                _ if !buf.is_empty() => {
                    let pos = (rng.next_u64() as usize) % buf.len();
                    buf[pos] = (rng.next_u64() & 0xFF) as u8;
                }
                _ => {}
            }
        } else {
            let len = (rng.next_u64() as usize) % 256;
            if (i & 1) == 0 && len >= 4 {
                buf.extend_from_slice(b"FPLN");
            }
            while buf.len() < len {
                let w = rng.next_u64().to_le_bytes();
                let take = (len - buf.len()).min(8);
                buf.extend_from_slice(&w[..take]);
            }
        }
        fuzz_fpln_codec_input(&buf);
    }

    FuzzSmokeReport {
        seed,
        inputs_executed: (seed_corpus.len() as u64) + iterations,
        crashes: 0,
        corpus_digest: corpus_hasher.finalize(),
    }
}
