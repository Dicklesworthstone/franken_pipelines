# Crate Contract: `fpline-core` (BD-002 Filled Contract Fixture)

> Illustrative filled ten-section `CONTRACT.md` fixture for BD-002 (`data/fixtures/bd-002/contract-filled.md`).
> This fixture exercises the §0.2 contract validator and is not an active crate implementation (`fpline-core` remains `planned` until BD-012).

- **Crate:** `fpline-core`
- **Layer (§42.2):** `S0`
- **Subsystem (§42.3):** `Trench, Plumb (shared WorldId and EffectDigest value types)`
- **kLOC TARGET (§42.3):** `8.0` *(TARGET at M6; LOC never shows completion per A-11)*
- **First-ship milestone (§42.3):** `M0`
- **Earliest consuming bead (§42.4):** `BD-012` (`fpl-bd-012-odd`)

## Purpose

`fpline-core` is the S0 substrate crate owning stable identifier types and prefixes (§0.3), shared `WorldId` and `EffectDigest` value types (so `fpline-claim` never imports `fpline-authz`), portable BLAKE3 hashing (`core::hash`), and deterministic elementary math (`core::det`). It serves every higher layer (`S0`, `R`, `K`, `E`, `V`, `H`, `U`, `T`) with zero upward dependencies. Out of scope: durable framing codecs (`fpline-formats`), units (`fpline-units`), money (`fpline-money`), and principal authorization rules (`fpline-authz`).

## Inputs

- Byte slices for portable BLAKE3 hashing, keyed hashing, and context-bound key derivation (`core::hash`).
- Canonical prefix-qualified UTF-8 identifier strings (`anc_`, `clm_`, `cert_`, `gtr_`, `odr_`, `wld_`, etc. per §0.3) and fixed-width 32-byte digest arrays (`WorldId`, `EffectDigest`).
- Finite IEEE-754 `f64` operands for deterministic elementary functions (`core::det`), rejecting `NaN` and canonicalizing `-0.0` at encoding boundaries (§43.4).
- Allowed dependencies (§42.3): `std`, crates.io `blake3` (built portable pure Rust), and `libm` if chosen by BD-012's ADR-SUB (FD-CORE-00, §41.7).

## Outputs

- Typed value objects (`WorldId`, `EffectDigest`, `Digest32`, and prefix-checked identifier newtypes) that carry explicit type identity rather than bare strings or raw byte arrays; higher crates wrap measurements in `Claim` or `LegalFact` (§8) with evidence class, knowledge state, calibration flag, and unknown-unknowns term.
- Deterministic 32-byte BLAKE3 digests formatted as `blake3:<64 lowercase hex>` for CAS, authority log anchors, and `FMT-TESTLOG-1` records.
- No direct robot CLI verbs; errors map cleanly to typed `FMT-ENV-1` refusals when surfaced through `fpline-verbs` and `fpline-cli` (exit codes `0` or `2..=9`).

## Invariants

- **Layer purity (L-1, L-2):** S0 crate with zero `Cx`, zero async runtime, and zero `frankensim` code (`L2-01`, `D-12`).
- **Safety (L-3):** `#![forbid(unsafe_code)]`, zero `#![feature]` attributes, portable pure-Rust hashing without target-specific SIMD divergence.
- **Canonical digest identity (INV-SUB-01):** identical input bytes yield bit-identical BLAKE3 digests across `x86_64-linux` and `aarch64-darwin`, debug and release.
- **Secret hygiene (INV-SUB-33):** `Debug`/`Display` implementations never print key material or sealed-seed bytes.
- **Protocol coverage:** `fpline-core` is a pure synchronous value library; `fpline-runtime` and `fpline-ledger` exercise `LabRuntime` cancellation, crash, partition, and replay over `WorldId` and `EffectDigest` anchors.

## Refusals

- Invalid or malformed identifier prefixes, non-hex digests, or non-canonical `-0.0`/`NaN` inputs return typed errors mapped by callers to registered `FPLINE-REF-nnn` refusal codes (§7.6); no silent coercion or default digest is ever substituted.
- `fpline-core` defines no ad-hoc refusal codes outside `registries/refusals.toml`.

## Determinism class

- `Exact` for identifier parsing/formatting and `core::hash` (portable pure-Rust BLAKE3).
- `BitwisePortable` for `core::det` elementary functions, verified bit for bit across BD-008's `x86_64-linux` and `aarch64-darwin` debug and release lanes (PO-NUM-3, §43.1).
- Zero `ThreadVariant` outputs (INV-SUB-23).

## Evidence class of outputs

- `fpline-core` emits pure structural primitives and cryptographic digests; it assigns no domain empirical evidence class on its own and never launders a target or hypothesis into a `FACT` or `LegalFact`.
- Downstream crates (`fpline-claim`, `fpline-filing`, `fpline-cos`) attach `EvidenceClass`, knowledge state, calibration flags, and unknown-unknowns terms to claims built over `fpline-core` identifiers and digests.

## Validity domain

- Supported targets: `x86_64-linux` and `aarch64-darwin` under toolchain `nightly-2026-08-31` (FD-RUST-00).
- `core::det` validity domain covers finite IEEE-754 inputs within each elementary function's documented mathematical domain; out-of-domain inputs fail explicitly rather than silently propagating `NaN`.
- Explicit no-claim boundary: `fpline-core` proves byte-level hash identity and bitwise deterministic math only; it makes no authorization, persistence, or physical-model claim.

## Oracles

- Official BLAKE3 reference `test_vectors.json` (`hash`, `keyed_hash`, and `derive_key` modes), pinned by digest and never regenerated from candidate code (§51.3).
- `KA-SUB-12` (`GATE-DET-01`): 10,000-input `core::det` golden digest compared bit for bit across `x86_64-linux` and `aarch64-darwin` lanes, recording measured digests rather than targets.
- Companion `tests/e2e/` script emitting `fpline.testlog/1` NDJSON records stored in CAS and cited by digest in `GATE-DET-01`.

## Known gaps

- This file is a pinned fixture for BD-002 contract-validator testing; the live `crates/fpline-core/CONTRACT.md` is authored when BD-012 activates `fpline-core`.
- M3 evaluation of `fs-blake3` or `fs-math::det` remains gated on OPEN-FSIM-LICENSE and an ADR with 10,000-input golden equivalence (`L2-01`).
