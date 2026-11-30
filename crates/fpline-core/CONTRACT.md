# Crate Contract: `fpline-core`

- **Crate:** `fpline-core`
- **Layer (§42.2):** `S0`
- **Subsystem (§42.3):** Trench, Plumb (shared `WorldId` and `EffectDigest` value types)
- **kLOC TARGET (§42.3, §0.7 rule 3, A-11):** `8.0` *(TARGET at M6, counting non-test Rust; LOC measures scope creep, never completion)*
- **First-ship milestone (§42.3, §42.4):** `M0` *(slices: `M0`)*
- **Earliest consuming bead (§42.4 timing rule):** `BD-012`

## Purpose

`fpline-core` delivers the S0 foundational value types, content hashing, deterministic transcendentals, canonical float/reduction helpers, and determinism-class markers shared by every crate above S0:
- Typed identities and the §0.3 prefix contract (plan, pipeline domain, and runtime prefixes, area extraction, and non-renumbering tombstone resolution).
- Shared `WorldId` (§6.3 dotted canonical text form with its single parser and printer, plus canonical bytes) and `EffectDigest` value types so `fpline-claim` and `fpline-verbs` consume them from S0 without depending on K-layer `fpline-authz` (L-1).
- `core::hash`: portable pure-Rust BLAKE3 (`hash`, `keyed_hash`, `derive_key`, incremental `Hasher`, and Philox4x32-10 64-bit per-stream key derivation) wrapping crates.io `blake3 = "=1.8.8"` with `pure` and all SIMD features disabled (FD-CORE-00, L2-01, D-12).
- `core::det`: pure-Rust `BitwisePortable` transcendentals (`exp`, `ln`, `pow`, `sin`, `cos`, `atan2`, `cbrt`, plus IEEE `sqrt`) wrapping crates.io `libm = "=0.2.16"` (`default-features = false`, no `arch` intrinsics) per `ADR-SUB-01`.
- Canonical float encoding (`CanonicalF64`), fixed-order pairwise `f64` summation (PO-NUM-2), checked `i128` summation, and `OutputClass` / `DeterminismClass` markers (INV-SUB-23).

Out of scope (owned downstream): durable codecs (`fpline-formats`, BD-013), physical units and `ExactQty` (`fpline-units`, BD-014), gas-day calendars (`fpline-time`, BD-016), rendered ID/refusal registers (`fpline-registry`, BD-018), integrated M0 gate execution (BD-021), CAS Merkle trees (`fpline-object`, BD-024), `RoleRegistry`/principals (`fpline-authz`, BD-034), and Philox stream generators / sealed gym fixtures (gym-sealing beads).

## Inputs

- Byte slices (`&[u8]`), fixed 32-byte keys (`[u8; 32]`), and static or runtime domain-separation context strings for `core::hash`.
- IEEE-754 `f64` operands and slices, `i128` integer iterators, and canonical key-value maps (`BTreeMap`) for `core::det`, `core::canon`, and `core::reduce`.
- UTF-8 identifier strings and canonical byte sequences for `core::ids` and `core::world` (RFC 4648 lowercase base-32 deployment/scenario slugs, 8-hex seals, numeric PHMSA OPIDs).
- Allowed dependencies (per §42.3 allow-list and FD-CORE-00): `std`, `blake3 = "=1.8.8"` (`default-features = false`, `features = ["pure", "no_sse2", "no_sse41", "no_avx2", "no_avx512", "no_neon"]`), and `libm = "=0.2.16"` (`default-features = false`).
- No `Cx`, `Scope`, `Budget`, or `asupersync::` symbols (L-2, D-27, INV-SUB-16); no `frankensim` code (`fs-blake3`, `fs-math`) copied or linked (D-12, L2-01); no `rand`, `serde`, or upward layer dependencies (L-1, L-4).

## Outputs

- `Digest32` and `EffectDigest`: 32-byte `BitwisePortable` digests with canonical 64-char lowercase hex and `blake3:`-prefixed encodings and canonical byte round-trip.
- `WorldId` (`Sim`, `ShadowPublic`, `ShadowOperator`, `Live`), `EpisodeAlias`, `DeploymentId`, and `Opid`: `Exact` value types with one canonical `:`-free dotted parser/printer (`sim.<scenario>.<seal8>`, `shp.<dep>`, `sho.<dep>.<opid>`, `live.<dep>.<opid>`) and canonical byte codec.
- `ParsedId`, `PlanIdKind`, `DomainIdKind`, `RuntimeIdKind`, `Tombstone`, `TombstoneRegistry`, and typed S0 wrappers (`BasisId`, `MeterId`, `SegmentId`, `NodeId`, `StationId`, `PointId`, `ValveId`, `ContractId`, `SystemId`, `ClaimId`, `LegalFactId`, `EffectId`, `ReceiptId`, `TokenId`, `GateRecordId`): `Exact` parsed identity values.
- `CanonicalF64` and `Result<f64, DetError>` / `Result<f64, ReduceError>` / `Result<i128, ArithmeticError>`: `BitwisePortable` (for `det` and canonical float bytes) and `Exact` (for checked `i128` sums) outputs; no naked `f64` domain quantities cross downstream boundaries without `Claim`/`LegalFact` wrapping in higher layers (INV-CORE-13).
- `OutputClass`, `Exact`, `BitwisePortable`, `DeterministicPerIsa`, `ThreadVariant`, `DeterminismClass`, `CertifiedClass`, `BitwiseClass`, `Classified<T, C>`, `OutputSchema`, `ClassifiedOutput`: compile-time and schema-level classification markers. Every public output struct in `fpline-core` declares its `OutputSchema`.
- No CLI verbs, no operation keys, and no durable `FMT-*` file formats (BD-013 owns `FMT-*`).

## Invariants

- **L-1 / §42.2 S0 purity:** Depends only on `std` and FD-CORE-00 crates (`blake3`, `libm`); FD-CORE-00 crates are confined to `fpline-core` only.
- **L-3:** `#![forbid(unsafe_code)]` across the entire crate and zero `#![feature]` attributes.
- **L-6 / D-12 / L2-01:** Zero copied or linked `frankensim` code (`fs-blake3`, `fs-math`); zero `registries/lifts.toml` rows for hash or `det`.
- **INV-SUB-23:** Every public output field is classified via `OutputClass` / `ClassifiedOutput`; `ThreadVariant` does not implement `CertifiedClass`, returns `false` for `is_certifiable` / `is_scorable` / `is_authoritative`, and is rejected by `validate_output_schema(..., true)`.
- **INV-SUB-25 / §43.4:** `core::det` wraps pinned `libm = "=0.2.16"` (`default-features = false`), never returns NaN, preserves subnormals (no flush-to-zero), and pairs with root `clippy.toml` `disallowed-methods` prohibiting platform transcendentals, direct `libm`, and `mul_add` in K/E crates.
- **PO-NUM-2:** Pairwise `f64` summation over canonical index order produces identical bit patterns across 1, 2, and 8 worker threads and shuffled arrival order.
- **PO-NUM-3 / GATE-DET-01:** Official BLAKE3 vectors (all 3 modes) and KA-SUB-12 10,000-input `det` corpus produce bit-identical digests across `x86_64-unknown-linux-gnu` and `aarch64-apple-darwin`, debug and release.
- **§0.3 / §6.3 / §6.4:** IDs are never renumbered; tombstoned IDs parse and resolve to their tombstone; `WorldId` has exactly one parser and printer producing a single `:`-free key segment.
- **ADR-RNG-01 / AM-44:** Keyed BLAKE3 per-stream key derivation separates hidden and observable domains after truncation to Philox4x32-10's 64-bit key width (Philox itself supplies reproducibility only, never secrecy).
- **INV-SUB-33:** No secrets or non-public bytes appear in logs or fixtures. `fpline-core` participates in no async runtime protocols (pure synchronous S0 library).

## Refusals

`fpline-core` is an S0 library crate with no product verbs and therefore emits typed Rust errors rather than product `FPLINE-REF-nnn` refusal codes:
- `CoreError` aggregating `HashError`, `DetError`, `FloatCanonError`, `ReduceError`, `ArithmeticError`, `IdError`, `WorldIdError`, and `SchemaClassificationError`.
- `DetError::NanInput` / `DetError::DomainError`: returned when an input is NaN or an operation would produce NaN (e.g., `ln(-1.0)`, `pow(-2.0, 0.5)`, `sqrt(-1.0)`). Callers in K/E map these to their registered domain refusal codes; no NaN ever escapes `det`.
- `FloatCanonError::Nan` / `FloatCanonError::NegativeZero`: returned when canonical float encoding receives NaN or `-0.0`.
- `ArithmeticError::I128Overflow`: returned on checked `i128` addition/subtraction/multiplication overflow; arithmetic never wraps silently.
- `IdError` / `WorldIdError`: returned on unknown prefixes, malformed segments, uppercase/non-base32 slugs, `sc_` prefixes in sim aliases, embedded `:`, or malformed canonical bytes.
- `SchemaClassificationError`: returned on any unclassified output field or `ThreadVariant` field in an authoritative/certified schema.
- Build/CI enforcement: `clippy::disallowed_methods` fails builds in K/E crates calling platform transcendentals, direct `libm`, or `mul_add`.

## Determinism class

- Primary class: **`BitwisePortable`** (`core::hash`, `core::det`, `core::canon`, `core::reduce::pairwise_sum_*`, `EffectDigest`) and **`Exact`** (`core::ids`, `core::world`, `core::reduce::checked_*_i128`, `core::class`).
- Every output across `fpline-core` is either `Exact` or `BitwisePortable` and compared bit for bit across BD-008's L1–L4 lanes (`x86_64-unknown-linux-gnu` and `aarch64-apple-darwin`, debug and release).
- Seed provenance: deterministic fixtures (`KA-SUB-12` corpus and property tests) use fixed explicit seeds and keyed BLAKE3 derivation (`ADR-RNG-01`), with no `rand` dependency and no sealed scorer secrets.

## Evidence class of outputs

- `fpline-core` produces structural primitives (`Exact` and `BitwisePortable` values, digests, parsed IDs, and deterministic math evaluations), not domain `Claim` or `LegalFact` objects.
- Downstream domain crates (`fpline-claim`, `fpline-units`, `fpline-filing`, etc.) attach `EvidenceClass`, knowledge state, calibration flags, and `TransformContract` provenance when wrapping `fpline-core` primitives.
- `fpline-core` performs no promotion of `TARGET`, `HYP`, or `OPEN` assumptions into `FACT` or `LegalFact`, and enforces compile-time and schema-level exclusion of `ThreadVariant` from certified, scored, or authoritative surfaces.

## Validity domain

- Supported targets: `x86_64-unknown-linux-gnu` (L1 debug, L2 release) and `aarch64-apple-darwin` (L3 debug, L4 release) under pinned `FD-RUST-00` (`nightly-2026-08-31`), without `-ffast-math` equivalents, without x87, and with IEEE-754 subnormals preserved (no flush-to-zero).
- `core::det`: all finite IEEE-754 `f64` operands (including subnormals down to `5e-324`) within each function's real-valued domain; NaN inputs and NaN-producing domain violations return typed `Err(DetError)`.
- `core::canon`: all non-NaN, non-`-0.0` `f64` values (preserving `+0.0` and subnormals).
- `core::reduce::checked_*_i128`: full `i128` range with explicit overflow error on wrap.
- `core::world`: ASCII dotted §6.3 world strings using RFC 4648 lowercase base-32 (`[a-z2-7]`) slugs, 8-lowercase-hex seals, and non-zero numeric PHMSA OPIDs.

## Oracles

- Official BLAKE3 `test_vectors.json` from `BLAKE3-team/BLAKE3` tag `1.8.8` (all 35 cases, input lengths `0..=102400`, all 3 modes: `hash`, `keyed_hash`, `derive_key`), pinned by SHA-256 (`dcb91ea8accc77e6d6e632af7cdc1a99a9f3ae78cf648da595c7d064db32f624`).
- `KA-SUB-12`: pinned 10,000-input `det` corpus (`fixtures/golden/det/ka-sub-12/inputs.bin` + `manifest.toml`) covering all 7 transcendental functions (`exp`, `ln`, `pow`, `sin`, `cos`, `atan2`, `cbrt`), exact bit-pattern checks on exact points and domain edges, and cross-lane bit-identical output digest verification.
- Shared §6.3 `WorldId` golden corpus (`data/fixtures/bd-012/world_id_corpus.toml`) covering all four variants and malformed strings.
- `clippy-driver` compile-fail fixtures (`data/fixtures/bd-012/compile_fail/`) against root `clippy.toml`, plus positive control (`f64::sqrt` and `fpline_core::det::exp`).
- `tests/e2e/bd-012-core-determinism.sh` wrapped by `crates/fpline-core/tests/e2e_bd_012.rs`, emitting validated FMT-TESTLOG-1 (`fpline.testlog/1`) logs.

## Known gaps

- Cross-lane `aarch64-apple-darwin` (L3/L4) execution of BLAKE3 vectors and `KA-SUB-12` is deferred to GitHub Actions CI (`BD-008` workflow); local `rch` workers validate `x86_64-unknown-linux-gnu` (L1/L2) only.
- `ADR-SUB-01` (`libm = "=0.2.16"` selection for `core::det`) is recorded with status `Proposed / Pending Approval` until owner/lead sign-off.
- The rendered full ID register (`registries/ids.toml`) and full tombstone catalog are owned by `BD-018`; `fpline-core` ships the structural parser, prefix catalog, and extensible `TombstoneRegistry` seeded with `FPLINE-REF-381 -> FPLINE-REF-301`.
- Integrated `GATE-DET-01` + `GATE-UNITS-01` execution is owned by `BD-021`; M3 solver-scope `GATE-DET-01` and `OPEN-SUB-11` tolerance rows are owned by `BD-205`.
