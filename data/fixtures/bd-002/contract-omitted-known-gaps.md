# Crate Contract: `fpline-core` (BD-002 Omitted-Section Mutation Fixture)

> Negative mutation fixture derived from `data/fixtures/bd-002/contract-filled.md` with the `## Known gaps` section removed.
> The §0.2 contract validator MUST reject this file and explicitly name `"known gaps"`.

- **Crate:** `fpline-core`
- **Layer (§42.2):** `S0`

## Purpose

Minimal valid purpose section for the omitted-section negative fixture.

## Inputs

Byte slices and canonical prefix-qualified identifier strings.

## Outputs

Typed `WorldId`, `EffectDigest`, and `Digest32` outputs; higher layers wrap values in `Claim` or `LegalFact`.

## Invariants

`#![forbid(unsafe_code)]`; S0 layer purity; deterministic digests across supported lanes.

## Refusals

Malformed identifiers map to registered `FPLINE-REF-nnn` refusal codes at the boundary.

## Determinism class

`Exact` for hashing and identifiers; `BitwisePortable` for `core::det`.

## Evidence class of outputs

Structural primitives only; downstream domain crates attach `EvidenceClass` and calibration flags.

## Validity domain

`x86_64-linux` and `aarch64-darwin` under `nightly-2026-08-31`; finite IEEE-754 operands.

## Oracles

Official BLAKE3 reference test vectors and `KA-SUB-12` 10,000-input golden digest.
