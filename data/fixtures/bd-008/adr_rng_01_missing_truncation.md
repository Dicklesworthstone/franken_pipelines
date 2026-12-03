# ADR-RNG-01: Deterministic Counter-Based Streams (NEGATIVE FIXTURE: missing post-derivation isolation clause)

- **Status:** Accepted
- **Date:** 2026-11-29
- **Origin / Provenance:** `COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md` §43.4, §35.5; AM-44.

## Decision

1. `Philox4x32-10` supplies reproducible counter-based streams with no secrecy claim.
2. Per-stream keys are derived with keyed BLAKE3 (`derive_key`) using a context string per component and version plus logical stream id.
3. Draws stay independent of call order and sibling streams.
4. AM-44: Philox4x32's 64-bit key width supplies no cryptographic security claim; secrets come from OS CSPRNG with keyed cryptographic PRF.
5. Direct cryptographic PRF use (§35.5) when future unpredictability must survive prior output exposure.
6. `rand` stays banned (L-4).
