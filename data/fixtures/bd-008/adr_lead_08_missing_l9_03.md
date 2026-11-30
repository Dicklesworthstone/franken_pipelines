# ADR-LEAD-08: Lane-Scoped Anchor Rendering (NEGATIVE FIXTURE: missing R9_LEAD_DECISIONS L9-03)

- **Status:** Accepted
- **Date:** 2026-11-29
- **Origin / Provenance:** `planning/draft/ASSEMBLY_NOTES.md` (wrong provenance; missing R9_LEAD_DECISIONS L9-03).

## Decision

1. Served envelope renders `FMT-ANCHOR-1` `(seq, digest)` heads only for contexts the caller's lane may read; `CELL-QUAR` and `CELL-AUD` carry an opaque per-lane commitment; full anchor stays in the authority log.
2. Storage, sequence numbering, and `INV-SUB-32` are unchanged; N and N-1 readers; BD-026 (`fpl-bd-026-r6j`).
