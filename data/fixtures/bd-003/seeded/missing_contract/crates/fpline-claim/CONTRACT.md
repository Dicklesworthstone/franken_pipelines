# Crate Contract: `fpline-claim`

- **Crate:** `fpline-claim`
- **Layer (§42.2):** `K`
- **Subsystem (§42.3):** `Plumb`
- **kLOC TARGET (§42.3, §0.7 rule 3, A-11):** `14.0`
- **First-ship milestone (§42.3, §42.4):** `M0`
- **Authoring beads:** `BD-032`, `BD-033`, `BD-035`, `BD-037`
- **Earliest consuming bead (§42.4 timing rule):** `BD-034`

## Purpose

Fixture contract for `fpline-claim` exercising BD-003 GATE-SCOPE-01 layer and scope verification.

## Inputs

Typed values and registries strictly within `fpline-claim`'s §42.3 dependency allow-list.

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
