# ADR-RNG-01: Deterministic Counter-Based Streams and Cryptographic PRF Separation

- **Status:** Accepted
- **Date:** 2026-11-29
- **Origin / Provenance:** `COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md` §43.4 ("Randomness"), §43.6 (`INV-SUB-25`, `PO-NUM-3`), §35.5 ("The omniscient-adversary leakage baseline"); `planning/PLAN_SPINE_D_R5_EXT.md` **AM-44** (R5-ext1 E-14, binding fragment).
- **Enforcement:** `xtask check-deps` / `deny.toml` (L-4 `rand` ban), BD-012 (`fpline-core` Philox + portable BLAKE3), `GATE-DET-01`, `GATE-GYM-SEAL-01`.

## Context

Reproducible simulation and replay require `BitwisePortable` pseudo-random streams that produce identical bits on both determinism lanes (`x86_64-unknown-linux-gnu` and `aarch64-apple-darwin`, PO-NUM-3) without depending on call order or thread scheduling. Simultaneously, sealed Hydrotest worlds require cryptographic secrecy contracts that counter-based simulation PRNGs cannot supply (AM-44).

## Decision

1. **Philox4x32-10 for reproducible streams only.** `Philox4x32-10` supplies reproducible, counter-based `BitwisePortable` streams across both determinism lanes, with **no secrecy claim**.
2. **Keyed BLAKE3 per-stream key derivation.** Derive every per-stream key using keyed BLAKE3 (`keyed` or `derive_key` mode) with a unique context string per component and version plus the logical stream identifier, for example `("meter_noise", MTR-..., gas_day)`.
3. **Call-order and sibling-stream independence.** Draws from any counter-based stream depend strictly on its derived key and explicit counter, remaining invariant to call order and to the presence or absence of other streams.
4. **Domain isolation, including after truncation.** Actual derived keys MUST be checked **after any truncation**: a hidden draw must share no Philox key, at any counter, with any stream that exposes draws or invertible outputs. Any crossing collision is refused.
5. **AM-44 absence of secrecy assurance.** `Philox4x32`'s 64-bit key width is a bounded work cap and supplies **no cryptographic security claim** (AM-44). All secret material (seed roots, nonces, seal keys, signing keys) comes from the OS CSPRNG, and every secrecy-bearing key is derived via a keyed cryptographic PRF with domain separation. Multi-target attack work accounts for the `log2(M)` discount across `M` observable keyed targets (§35.5).
6. **Direct cryptographic PRF use (§35.5).** Any draw whose future unpredictability must survive exposure of prior outputs from the same stream MUST use a keyed cryptographic PRF directly rather than a counter-based simulation PRNG.
7. **`rand` remains banned (L-4).** The `rand` crate stays unconditionally banned in every production normal and build dependency closure (`deny.toml` and `xtask check-deps`).

## Consequences

`fpline-core` (BD-012) implements pure-Rust `Philox4x32-10` verified against both Random123 known-answer vectors plus portable keyed `blake3`, and proves bit-identical outputs on L1–L4 (`GATE-DET-01`). Sealed Hydrotest worlds verify post-truncation key isolation and direct PRF secrecy under `GATE-GYM-SEAL-01`.
