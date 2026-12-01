# Crate Contract: `fpline-projection`

- **Crate:** `fpline-projection`
- **Layer (§42.2):** `R`
- **Subsystem (§42.3):** `Trench`
- **kLOC TARGET (§42.3, §0.7 rule 3, A-11):** `10.0`
- **First-ship milestone (§42.3, §42.4):** `M0`
- **Authoring bead:** `BD-025`
- **Earliest consuming bead (§42.4 timing rule):** `BD-031`

## Purpose

Fixture contract for `fpline-projection` exercising BD-003 GATE-SCOPE-01 layer and scope verification.

## Inputs

Typed values and registries strictly within `fpline-projection`'s §42.3 dependency allow-list.

## Outputs

Typed `Claim`, value, or protocol objects conforming to §0.2 and §42.2 boundaries.

## Invariants

Enforces `#![forbid(unsafe_code)]` (L-3), layer discipline (L-1), and deterministic execution.

## Refusals

Returns typed refusal values or CI diagnostics; never emits unregistered codes.

## Determinism class

`Exact` across `x86_64-linux` and `aarch64-darwin` debug and release builds.

## Evidence class of outputs

Deterministic fixture verification artifact; never promotes `TARGET` values to `FACT`.

## Validity domain

M0 isolated `BuildProfile` closures (`m0`, `m0-kill-fsql`).

## Oracles

Pinned BD-003 fixtures in `data/fixtures/bd-003/` verified by BLAKE3 digest.

## Known gaps

Fixture crate for BD-003 static CI check testing; full domain logic lands in downstream beads.
