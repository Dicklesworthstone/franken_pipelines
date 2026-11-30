# Architecture Decision Records (`docs/adr/`)

Durable architecture decisions for `franken_pipelines` (BD-008, Plan §0.8).

## Precedence (§0.8)

1. Binding plan fragments (`PLAN_SPINE_D_R5_EXT.md` > `R2_STATS` > `R1_STATS` > `B7 FINAL`) win for the exact clauses they amend.
2. Accepted ADRs in `docs/adr/` amend `planning/PLAN_SPINE.md` §D where not superseded by a binding fragment. **An ADR records a ruling and never outranks a binding fragment.**
3. `planning/PLAN_SPINE.md` §D governs remaining baseline decisions.
4. Plan Parts and registries follow. Delivery records live in `docs/delivery/`, never in the plan (§0.7 rule 1).

## Accepted ADRs (M0 Baseline)

| ADR | Title | Provenance |
|---|---|---|
| [ADR-NAME-01](ADR-NAME-01.md) | Naming Convention and 75-Crate Crosswalk (D-32) | Plan §42.1, §42.3, D-32 |
| [ADR-RNG-01](ADR-RNG-01.md) | Deterministic Counter-Based Streams and PRF Secrecy Separation | Plan §43.4, §35.5, AM-44 (`PLAN_SPINE_D_R5_EXT.md`) |
| [ADR-LEAD-01](ADR-LEAD-01.md) | Ten D-02 Hard-False Flags and Canonical `return_to_service` | `planning/draft/ASSEMBLY_NOTES.md:319-326` |
| [ADR-LEAD-02](ADR-LEAD-02.md) | Survey Calibration in `fpline-harvest::calib` | `planning/draft/ASSEMBLY_NOTES.md:319-328,361-364` |
| [ADR-LEAD-03](ADR-LEAD-03.md) | CLI Nouns `books` (Accounting) and `log` (Trench); `ledger` Retired | `planning/draft/ASSEMBLY_NOTES.md:319,329-330` |
| [ADR-LEAD-04](ADR-LEAD-04.md) | 6xx (Gym) Refusals Exit with Code 7 | `planning/draft/ASSEMBLY_NOTES.md:319,331` |
| [ADR-LEAD-05](ADR-LEAD-05.md) | Gym-Only Verbs Outside Gym Refuse with `FPLINE-REF-305` | `planning/draft/ASSEMBLY_NOTES.md:319,332` |
| [ADR-LEAD-06](ADR-LEAD-06.md) | Single Packet Verb `fpline packet prepare --kind` | `planning/draft/ASSEMBLY_NOTES.md:319,333-335` |
| [ADR-LEAD-07](ADR-LEAD-07.md) | `record` as the Fifth Verb Class | `planning/draft/ASSEMBLY_NOTES.md:319,336-338,374-375` |
| [ADR-LEAD-08](ADR-LEAD-08.md) | Lane-Scoped Anchor Rendering (FMT-ANCHOR-1) | `planning/review/R9_LEAD_DECISIONS.md:40-45` (L9-03) |

## Proposed ADRs (Pending Approval)

| ADR | Title | Status | Approver |
|---|---|---|---|
| [ADR-SUB-01](ADR-SUB-01.md) | Selection of Pure-Rust `libm = "=0.2.16"` (`det`) and Portable `blake3 = "=1.8.8"` (`FD-CORE-00`) | Accepted (lead approval 2026-11-30) | Lead (PeachKite) |

## Templates

- [BUDGET-AMEND-template.md](BUDGET-AMEND-template.md) — Required template for LOC or crate-map amendments (L-7, BD-003).
