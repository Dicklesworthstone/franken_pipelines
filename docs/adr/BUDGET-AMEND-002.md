# `BUDGET-AMEND-002`: LOC Budget Amendment for `fpline-registry`

- **Record ID:** `BUDGET-AMEND-002`
- **Status:** `approved`
- **Date:** `2026-12-26`
- **Approved by:** the project owner, on 2026-12-26, answering a question NobleForest put to them. The owner chose
  "raise budgets now" for fpline-service, fpline-harvest, fpline-ratebase and fpline-registry over "split
  fpline-service first" and "leave BD-008 blocked", each shown with its consequences.
- **Crate:** `fpline-registry`
- **Layer (§42.2):** `S0`
- **Subsystem (§42.3):** `Faceplate, Coupon; shared production gate catalogue and evaluator (§51.10)`
- **Current kLOC:** `6.0`
- **Proposed kLOC:** `8.0`
- **Raise-or-Split:** `raise`
- **Consuming beads affected:** `BD-008` (check-scope in the CI lanes); `BD-003` (GATE-SCOPE-01 on the live workspace)
- **Profiles affected:** `m0`, `m0-kill-fsql` (the governing budget only; no feature set changes)

## Reason (§0.7 rule 3)

`xtask check-scope --live` measured 6,565 non-test LOC at ceb1a250 (SagePine's central run on vmi1153651,
2026-12-25), 109.42% of 6.0 kLOC. Over 100% with no approved amendment fails (§0.7 rule 3), and BD-008's lane
runs check-scope before anything else. The independent counter in `tests/e2e/bd-003-layers-scope.py` gives the
same 6,565 at 7cd7544d.

The largest files are `canonical.rs` (1,446, canonical encoding of the registries), `gate_eval.rs` (1,328, the
shared gate evaluator of §51.10), `schema.rs` (1,084) and `wording.rs` (673). They hold the shared gate catalogue
the plan gives this crate. No banned dependency (L-4), new layer edge (L-1) or frankensim code (§45.7) comes with
this amendment.

## Raise-or-Split Decision

Raise. 8.0 kLOC puts 6,565 at 82.1%, inside the 80% warning band, so the warning shows on every run. The 1.15×
block is at 9,200.

## Consuming Beads Affected

- `BD-008`: check-scope's fpline-registry finding goes from fail_no_adr to warn. The other check-scope findings
  are settled by BUDGET-AMEND-003 to 005.
- `BD-003`: the live GATE-SCOPE-01 row for this crate changes the same way.

## Ceiling and Verification Discipline

- The 1.15× hard ceiling applies to the new governing budget, 8.0 kLOC, so check-scope blocks at 9,200 LOC.
- LOC measures scope creep, never completion (A-11). Every fpline-registry contract invariant must still pass.
- Verification: `cargo run -p xtask -- check-budgets` and `check-scope --live --json` through rch, and
  `e2e_bd_002` and `e2e_bd_003`.
