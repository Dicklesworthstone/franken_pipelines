# ADR-LEAD-08: Lane-Scoped Anchor Rendering (`FMT-ANCHOR-1`)

- **Status:** Accepted
- **Date:** 2026-11-29
- **Origin / Provenance:** `planning/review/R9_LEAD_DECISIONS.md:40-45` (**L9-03**, group G, BDF9-42 — cited in place of `ASSEMBLY_NOTES.md` per P0 §0.8 and P8 §57.3 BD-008 ADR-set note); `COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md` §0.8, §39.8, §39.12.
- **Enforcement:** Served envelope anchor projection in BD-026 (`fpl-bd-026-r6j`), `xtask check-ci` ADR rules (BD-008).

## Context

`FMT-ANCHOR-1` records `(seq, digest)` heads across authority-log contexts. Returning unmasked sequence numbers and digests for contexts outside a caller's lane leaks cross-lane state transitions through the served envelope, especially for contexts shared across lanes (`CELL-QUAR`, `CELL-AUD`).

## Decision

1. **Lane-scoped anchor rendering.** The served envelope renders `FMT-ANCHOR-1`'s `(seq, digest)` heads **only for the contexts the caller's lane may read**.
2. **Opaque per-lane commitment for shared contexts.** Any context shared across lanes (specifically `CELL-QUAR` and `CELL-AUD`) carries an **opaque per-lane commitment** in the served envelope. The full anchor remains in the authority log for authorized replay.
3. **Storage and invariant preservation.** Authority-log storage, sequence numbering, and **`INV-SUB-32`** are completely unchanged.
4. **Versioned served form.** The served form is versioned with **N and N−1 readers** (§39.12) and implemented by **BD-026** (`fpl-bd-026-r6j`).

## Consequences

Callers cannot observe out-of-lane head progression or shared-context cross-lane correlation via served envelopes, while authorized replay retains the complete `FMT-ANCHOR-1` record from the authority log.
