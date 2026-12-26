# `BUDGET-AMEND-005`: LOC Budget Amendment for `fpline-service`

- **Record ID:** `BUDGET-AMEND-005`
- **Status:** `approved`
- **Date:** `2026-12-26`
- **Approved by:** the project owner, on 2026-12-26, answering a question NobleForest put to them. The owner chose
  "raise budgets now" for fpline-service, fpline-harvest, fpline-ratebase and fpline-registry, with fpline-service
  to be split later, in M1, over "split fpline-service first" and "leave BD-008 blocked", each shown with its
  consequences.
- **Crate:** `fpline-service`
- **Layer (§42.2):** `H`
- **Subsystem (§42.3):** `Trench, Faceplate (fplined)`
- **Current kLOC:** `12.0`
- **Proposed kLOC:** `110.0`
- **Raise-or-Split:** `raise`
- **Consuming beads affected:** `BD-008` (check-scope in the CI lanes); `BD-003` (GATE-SCOPE-01 on the live workspace)
- **Profiles affected:** `m0`, `m0-kill-fsql` (the governing budget only; no feature set changes)

## Reason (§0.7 rule 3)

`xtask check-scope --live` measured 92,623 non-test LOC at ceb1a250 (SagePine's central run on vmi1153651,
2026-12-25), 771.86% of 12.0 kLOC. At or over 115% the gate blocks even with an amendment, so the governing budget
itself has to change. The independent counter in `tests/e2e/bd-003-layers-scope.py` gives 92,657 at 7cd7544d.

`fplined` carries every M0 verb the beads route through the daemon, in 246 files: the largest are
`domain_verbs.rs` (4,429), `daemon.rs` (4,087), `gate_verbs.rs` (2,245), `question_verbs.rs` (1,778),
`witness_verbs.rs` (1,617), `liquids.rs` (1,326), `meas_ep.rs` (1,323), `harvest_store.rs` (1,310),
`forecast_lifecycle.rs` (1,255) and `decision_evidence.rs` (1,236). §42.3 sizes the daemon at 12 kLOC and puts
the domain work in the R, V, E and K crates it depends on. The verbs, their storage and their wiring have landed in
the daemon itself. No banned dependency (L-4), new layer edge (L-1) or frankensim code (§45.7) comes with this
amendment.

## Raise-or-Split Decision

Raise now; split in M1. The owner kept the split as the remedy but put it after M0, whose ship date is 2027-02-26.
110.0 kLOC puts 92,657 at 84.2%, inside the 80% warning band, so the warning shows on every run until the split
lands. The 1.15× block is at 126,500. The split should bring the daemon back toward its §42.3 role and return the
budget toward 12.0 kLOC through a later amendment.

## Consuming Beads Affected

- `BD-008`: check-scope's fpline-service finding goes from block_ceiling to warn.
- `BD-003`: the live GATE-SCOPE-01 row for this crate changes the same way.
- `BD-966`: its bridge rows in fpline-service stay held to `min(budget, 12000)` (tests/e2e/bd_966.py), so that
  check does not loosen.

## Ceiling and Verification Discipline

- The 1.15× hard ceiling applies to the new governing budget, 110.0 kLOC, so check-scope blocks at 126,500 LOC.
- LOC measures scope creep, never completion (A-11). Every fpline-service contract invariant must still pass.
- Verification: `cargo run -p xtask -- check-budgets` and `check-scope --live --json` through rch, and
  `e2e_bd_002` and `e2e_bd_003`.
