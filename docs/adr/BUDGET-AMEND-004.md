# `BUDGET-AMEND-004`: LOC Budget Amendment for `fpline-harvest`

- **Record ID:** `BUDGET-AMEND-004`
- **Status:** `approved`
- **Date:** `2026-12-26`
- **Approved by:** the project owner, on 2026-12-26, answering a question NobleForest put to them. The owner chose
  "raise budgets now" for fpline-service, fpline-harvest, fpline-ratebase and fpline-registry over "split
  fpline-service first" and "leave BD-008 blocked", each shown with its consequences.
- **Crate:** `fpline-harvest`
- **Layer (§42.2):** `V`
- **Subsystem (§42.3):** `Survey (sans-I/O harvesters)`
- **Current kLOC:** `16.0`
- **Proposed kLOC:** `24.0`
- **Raise-or-Split:** `raise`
- **Consuming beads affected:** `BD-008` (check-scope in the CI lanes); `BD-003` (GATE-SCOPE-01 on the live workspace)
- **Profiles affected:** `m0`, `m0-kill-fsql` (the governing budget only; no feature set changes)

## Reason (§0.7 rule 3)

`xtask check-scope --live` measured 20,202 non-test LOC at ceb1a250 (SagePine's central run on vmi1153651,
2026-12-25), 126.26% of 16.0 kLOC. At or over 115% the gate blocks even with an amendment, so the governing budget
itself has to change. The independent counter in `tests/e2e/bd-003-layers-scope.py` gives the same 20,202 at
7cd7544d.

The crate holds one sans-I/O harvester per public source, each with its own response grammar and history: the
largest files are `vintage.rs` (1,407), `pudl.rs` (1,274), `ecollection/history.rs` (925), `data_api.rs` (888),
`response.rs` (850) and `catalog.rs` (701), with the CER history modules beside them. No banned dependency (L-4),
new layer edge (L-1) or frankensim code (§45.7) comes with this amendment.

## Raise-or-Split Decision

Raise. The harvesters share the plan, response and catalogue code, so splitting by source would duplicate it or add
a crate for it. 24.0 kLOC puts 20,202 at 84.2%, inside the 80% warning band, so the warning shows on every run. The
1.15× block is at 27,600.

## Consuming Beads Affected

- `BD-008`: check-scope's fpline-harvest finding goes from block_ceiling to warn.
- `BD-003`: the live GATE-SCOPE-01 row for this crate changes the same way.

## Ceiling and Verification Discipline

- The 1.15× hard ceiling applies to the new governing budget, 24.0 kLOC, so check-scope blocks at 27,600 LOC.
- LOC measures scope creep, never completion (A-11). Every fpline-harvest contract invariant must still pass.
- Verification: `cargo run -p xtask -- check-budgets` and `check-scope --live --json` through rch, and
  `e2e_bd_002` and `e2e_bd_003`.
