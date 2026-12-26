# `BUDGET-AMEND-003`: LOC Budget Amendment for `fpline-ratebase`

- **Record ID:** `BUDGET-AMEND-003`
- **Status:** `approved`
- **Date:** `2026-12-26`
- **Approved by:** the project owner, on 2026-12-26, answering a question NobleForest put to them. The owner chose
  "raise budgets now" for fpline-service, fpline-harvest, fpline-ratebase and fpline-registry over "split
  fpline-service first" and "leave BD-008 blocked", each shown with its consequences.
- **Crate:** `fpline-ratebase`
- **Layer (§42.2):** `K`
- **Subsystem (§42.3):** `Tariff, Manifold (Ratebase)`
- **Current kLOC:** `8.0`
- **Proposed kLOC:** `12.0`
- **Raise-or-Split:** `raise`
- **Consuming beads affected:** `BD-008` (check-scope in the CI lanes); `BD-003` (GATE-SCOPE-01 on the live workspace)
- **Profiles affected:** `m0`, `m0-kill-fsql` (the governing budget only; no feature set changes)

## Reason (§0.7 rule 3)

`xtask check-scope --live` measured 9,831 non-test LOC at ceb1a250 (SagePine's central run on vmi1153651,
2026-12-25), 122.89% of 8.0 kLOC. At or over 115% the gate blocks even with an amendment, so the governing budget
itself has to change. The independent counter in `tests/e2e/bd-003-layers-scope.py` gives the same 9,831 at
7cd7544d.

The largest files are M0's ratebase gates and their evidence: `gate_rb05.rs` (1,007), `gate_rb01.rs` (896),
`workpaper.rs` (828), `lineage.rs` with `lineage/calculation.rs` and `lineage/encoding.rs` (1,814 together),
`kahn.rs` (665), `oracle.rs` (621) and `position_event.rs` (574). This is the M0 milestone's own crate. No banned
dependency (L-4), new layer edge (L-1) or frankensim code (§45.7) comes with this amendment.

## Raise-or-Split Decision

Raise. The gates, lineage and oracle code share the crate's ratebase types and the KA-RB oracles. A split would add
a boundary through them without reducing coupling. 12.0 kLOC puts 9,831 at 81.9%, inside the 80% warning band, so
the warning shows on every run. The 1.15× block is at 13,800.

## Consuming Beads Affected

- `BD-008`: check-scope's fpline-ratebase finding goes from block_ceiling to warn.
- `BD-003`: the live GATE-SCOPE-01 row for this crate changes the same way.

## Ceiling and Verification Discipline

- The 1.15× hard ceiling applies to the new governing budget, 12.0 kLOC, so check-scope blocks at 13,800 LOC.
- LOC measures scope creep, never completion (A-11). Every fpline-ratebase contract invariant and pinned oracle
  must still pass.
- Verification: `cargo run -p xtask -- check-budgets` and `check-scope --live --json` through rch, and
  `e2e_bd_002` and `e2e_bd_003`.
