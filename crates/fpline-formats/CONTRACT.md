# Crate Contract: `fpline-formats`

- **Crate:** `fpline-formats`
- **Layer (§42.2):** `S0`
- **Subsystem (§42.3):** Trench
- **kLOC TARGET (§42.3, §0.7 rule 3, A-11):** `14.0` *(TARGET at M6, counting non-test Rust; LOC measures scope creep, never completion)*
- **First-ship milestone (§42.3, §42.4):** `M0` *(slices: `M0`)*
- **Earliest consuming bead (§42.4 timing rule):** `BD-013`

## Purpose

`fpline-formats` delivers the S0 durable binary and NDJSON codec kit shared across `franken_pipelines`:
- Pure-Rust, `#![forbid(unsafe_code)]` Castagnoli CRC32C (`crc32c`, polynomial `0x82F63B78`) verified against the RFC 3720 / iSCSI check value (`0xE3069283`) and published Appendix B.4 vectors.
- The `FPLN` binary framing kit (`kit`): 16-byte little-endian header (`magic = FPLN`, `format_kind: u16`, `version: u16`, `body_len: u32`, `body_crc32c: u32`), pre-allocation length-bound checks, canonical sorted set/map encoding and strict canonical-order decode validation, canonical float encoding delegating to `fpline-core::CanonicalF64`, and the N / N-1 live version-dispatch policy with typed archived-decoder refusal for versions N-2 and older (§39.12–§39.13).
- `FMT-QTY-1` neutral quantity wire codec (`qty`, §38.2, BDF-016): encodes signed checked `i128` mantissa, scale, `QuantityKind`, `BasisId`, source precision, declared reporting scale, and ISO 4217 currency code when applicable, with zero `f64` conversion and zero scale normalization (`1.50` and `1.500` remain distinct).
- `FMT-TESTLOG-1` neutral canonical NDJSON wire codec (`testlog`, `fpline.testlog/1`, PR2, BDF-005, §57.2): exact 24-key canonical record parsing/emission, strict version and key-order validation, tagged `seed` (`commitment` for sealed runs), rejection of deprecated top-level `seed_commitment`, and `log_digest` / `trace_digest` computation reusing `fpline-core::hash`.
- Real fuzz target harness (`crates/fpline-formats/fuzz/fuzz_targets/fpln_codec.rs`) registered as `implemented` in `registries/fuzz_targets.toml`.

Out of scope (owned downstream): domain `ExactQty` / `Qty` semantics and checked adapter (`fpline-units`, BD-014), `Money` / `Price` / FA amount mapping (`fpline-money`, BD-015), ledger/segment semantics (`fpline-ledger`, BD-023), CAS Merkle store (`fpline-object`, BD-024), anchor semantics (`BD-026`), archived-decoder custody/restore (`BD-239`), BD-042 testlog sample protocol / semantic validation / scorer custody, and GATE-SEC-01 closure (`BD-103`).

## Inputs

- Binary byte slices (`&[u8]`) framed with the 16-byte `FPLN` header and per-format body bounds, plus UTF-8 NDJSON lines and streams for `FMT-TESTLOG-1` (`fpline.testlog/1`).
- S0 typed neutral values: `WireQty`, `QuantityKind`, `CurrencyCode`, `fpline_core::BasisId`, `fpline_core::CanonicalF64`, `fpline_core::Digest32`, `TestlogRecord`, canonical maps/sets (`BTreeMap` / `BTreeSet`), and test-only `KitDispatchRecord` (for N / N-1 / N-2 dispatch testing).
- Allowed dependencies (per §42.3 allow-list and L-1): `std` and `fpline-core` only; zero external crates beyond `fpline-core`'s confined `FD-CORE-00` closure, zero `frankensim` code (`L2-01`), zero `Cx` / `asupersync` (`L-2`), and zero upward K/E/V/U/H dependencies (`L-1`).

## Outputs

- Canonical `FPLN`-framed `Vec<u8>` records (`BitwisePortable`) and decoded typed records (`WireQty`, `FrameRef`, `KitDispatchRecord`, `TestlogRecord`, `TestlogStream`) classified as `Exact` or `BitwisePortable` via `fpline_core::ClassifiedOutput` (INV-SUB-23).
- `Crc32c` 32-bit checksums (`Exact`) and `fpline_core::Digest32` `log_digest` / `trace_digest` values (`BitwisePortable`).
- Golden fixture bundles under `fixtures/golden/formats/` (`fmt-qty-1/v1/`, `kit-dispatch/v1..v3/`, `fmt-testlog-1/v1/`) with SHA-256 and BLAKE3 manifests.
- No CLI verbs, no MCP verbs, no operation keys, and no product `FPLINE-REF-*` refusal codes (services above S0 map typed `FormatError` variants to domain refusal codes).

## Invariants

- **L-1 / §42.2 S0 purity:** Depends solely on `std` and `fpline-core`; zero upward or sibling-unauthorized dependencies.
- **L-3:** `#![forbid(unsafe_code)]` across the entire crate and fuzz harness; zero `#![feature]` attributes.
- **L2-01 / D-12:** Zero copied or linked `frankensim` bytes; zero `registries/lifts.toml` rows.
- **D-29 / Canonical determinism:** Equal values produce byte-identical wire output across `x86_64-unknown-linux-gnu` and `aarch64-apple-darwin`, debug and release; unordered maps/sets serialize in strict ascending canonical byte order and decoders reject non-canonical order or duplicate keys.
- **Bounded failure before allocation:** Any declared length exceeding the format bound returns `FormatError::LengthExceedsBound` before allocating buffers of that size; a corrupt or unknown format never decodes as empty authority.
- **Zero float drift in `FMT-QTY-1`:** `WireQty` stores exact signed `i128` mantissa, scale, source precision, and reporting scale without converting through `f64` or normalizing scales (`1.50` != `1.500`).
- **Canonical float rejection (§43.4):** Binary float helpers delegate to `fpline_core::CanonicalF64`, rejecting `NaN` and `-0.0` while preserving `+0.0` and subnormals.
- **Version rule (§39.12–§39.13):** Live readers accept N and N-1 (when shipped), never fabricate a v0 predecessor at v1, refuse N-2 and older with `FormatError::ArchivedDecoderRequired`, and refuse version 0 or N+1 with `FormatError::UnsupportedVersion`.
- **INV-SUB-23:** Every public output struct implements `ClassifiedOutput` with zero unclassified fields and zero `ThreadVariant` fields.
- **INV-SUB-33:** Logs and fixtures carry zero secrets or raw sealed seed bytes (sealed `FMT-TESTLOG-1` records carry `seed.kind = "commitment"` with published commitments only).

## Refusals

`fpline-formats` is an S0 codec library with no product verbs and returns typed `FormatError` variants (never `FPLINE-REF-*` product refusal codes):
- `FormatError::BadMagic` — header prefix is not `FPLN`.
- `FormatError::Truncated` — fewer bytes than header or declared `body_len`.
- `FormatError::TrailingBytes` — unconsumed bytes after frame end or inner body end.
- `FormatError::LengthExceedsBound` — declared frame or field length exceeds per-format maximum (checked prior to allocation).
- `FormatError::CrcMismatch` — recomputed CRC32C disagrees with header checksum.
- `FormatError::FormatKindMismatch` / `FormatError::UnknownFormatKind` — unexpected or unregistered format tag.
- `FormatError::UnsupportedVersion` — version 0 or version greater than live current version N.
- `FormatError::ArchivedDecoderRequired` — version older than N-1 (`version <= N - 2` for `N >= 3`), requiring an archived §39.13 decoder binary.
- `FormatError::NonCanonicalOrder` / `FormatError::DuplicateKey` / `FormatError::NonCanonicalEncoding` — set/map keys out of strict ascending byte order, duplicate keys, or non-canonical JSON/NDJSON formatting.
- `FormatError::InvalidFloat` — `NaN` or `-0.0` passed to or decoded from a canonical float field.
- `FormatError::InvalidUtf8` / `FormatError::InvalidTag` / `FormatError::InvalidScale` / `FormatError::InvalidCurrency` / `FormatError::InvalidBasis` / `FormatError::MissingField` / `FormatError::ForbiddenField` / `FormatError::DigestMismatch` / `FormatError::MalformedPayload` — structural wire-field rejections.

## Determinism class

- Primary classes: **`Exact`** (`Crc32c`, `WireQty`, `QuantityKind`, `CurrencyCode`, `FrameHeader`, `KitDispatchRecord`, `TestlogRecord` structural fields) and **`BitwisePortable`** (encoded canonical `FPLN` wire bytes, canonical `CanonicalF64` wire bytes, canonical `FMT-TESTLOG-1` NDJSON bytes, and `fpline-core::Digest32` digests).
- All outputs are bit-identical across `x86_64-unknown-linux-gnu` and `aarch64-apple-darwin`, debug and release (`PO-NUM-3`).

## Evidence class of outputs

- `fpline-formats` produces neutral structural wire values, canonical bytes, checksums, and digests — never domain `Claim` or `LegalFact` objects.
- Downstream crates (`fpline-units`, `fpline-money`, `fpline-ledger`, `fpline-object`, `fpline-registry`, and `BD-042`) attach domain semantics, lineage, `EvidenceClass`, and `ROUND-*` rule receipts when wrapping or persisting `fpline-formats` records.

## Validity domain

- Little-endian canonical wire encoding on 64-bit targets (`x86_64-unknown-linux-gnu`, `aarch64-apple-darwin`) under pinned `FD-RUST-00` (`nightly-2026-08-31`).
- `FMT-QTY-1` v1: full `i128::MIN..=i128::MAX` signed mantissa, scales `0..=38`, valid UTF-8 `BasisId`, and 3-uppercase-ASCII ISO 4217 currency codes (required for `Money`, forbidden for non-monetary physical kinds).
- `FPLN` frame bounds: `DEFAULT_MAX_RECORD_BYTES = 16 MiB`; `MAX_QTY_BODY_BYTES = 1024`; `MAX_TESTLOG_LINE_BYTES = 1 MiB`.
- `FMT-TESTLOG-1` v1: canonical 24-key UTF-8 NDJSON (`fpline.testlog/1`) without BOM, trailing LF on streams, key-sorted `inputs`, matching `blake3:` `inputs_digest`, and single tagged top-level `seed` object.

## Oracles

- Official RFC 3720 / iSCSI CRC32C check value (`123456789` -> `0xE3069283`), all four RFC 3720 Appendix B.4 test vectors, and the 48-byte iSCSI Read(10) PDU vector (`0xD9963A56`), cross-checked against an independent Python reference implementation in `tests/e2e/bd-013-formats-codec.sh`.
- Independently generated `FMT-QTY-1` v1 goldens (`fixtures/golden/formats/fmt-qty-1/v1/`), covering target scales (`10^-3` Dth, `10^-3` Mcf, `10^-2` bbl, `10^-9` fraction), `1.50` vs `1.500` scale distinction, negative small Dth, USD/CAD money, and `i128` extremes, pinned by SHA-256 and BLAKE3.
- Independently generated `kit-dispatch` v1/v2/v3 goldens (`fixtures/golden/formats/kit-dispatch/`) proving N, N-1 migration, and N-2 `ArchivedDecoderRequired` without fabricating a fictitious `FMT-QTY-1` v0.
- Pinned `FMT-TESTLOG-1` v1 canonical sample stream (`fixtures/golden/formats/fmt-testlog-1/v1/sample_run.ndjson`) with sealed `seed.kind = "commitment"` record, shared for downstream BD-042 validator replay.
- Seeded deterministic fuzz smoke exercising `crates/fpline-formats/fuzz/fuzz_targets/fpln_codec.rs` across malformed/mutated inputs, plus `tests/e2e/bd-013-formats-codec.sh` wrapped by `crates/fpline-formats/tests/e2e_bd_013.rs`.

## Known gaps

- **24-hour codec fuzz campaign (AC2):** The real fuzz harness is implemented and registered in `registries/fuzz_targets.toml`, and a seeded deterministic fuzz smoke runs in tests/e2e, but the full 24-hour continuous fuzz soak cannot run inside a single agent turn and remains pending external campaign execution (recorded honestly as `inputs_executed = 0` / not run).
- **Cross-lane `aarch64-apple-darwin` parity (L3/L4):** Local `rch` workers execute `x86_64-unknown-linux-gnu` only; darwin lane byte parity is verified when BD-008 CI lanes L3 and L4 run.
- **Downstream checked adapters and semantics:** `ExactQty` / `Money` checked adapters (`BD-014`, `BD-015`), KA-SUB-08 (`BD-021`), archived-decoder custody (`BD-239`), and full BD-042 semantic testlog qualification remain owned by their respective downstream beads.
