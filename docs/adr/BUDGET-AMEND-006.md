# `BUDGET-AMEND-006`: LOC Budget Amendment for `fpline-coupon`

- **Record ID:** `BUDGET-AMEND-006`
- **Status:** `approved`
- **Date:** `2026-12-26`
- **Approved by:** the project owner's check-scope rule for BD-008, given to SagePine in chat on 2026-12-25 (UTC
  2026-12-26) and recorded on fpl-bd-008-2wz: "An ADR sets each over-cap crate's cap to today's size plus headroom,
  so the gate passes now and still catches further growth." NobleForest's question of 2026-12-26 named only the four
  crates the m0 profiles flag (BUDGET-AMEND-002 to 005). fpline-coupon was over cap then too, at the same 12,017
  lines, but no m0 profile reaches it, so it was left out. BD-003's live workspace check scans every crate and still
  fails on it (SagePine's run x950b at c64e5c57), so this record applies the same rule to it.
- **Crate:** `fpline-coupon`
- **Layer (§42.2):** `T`
- **Subsystem (§42.3):** `Coupon (KA, conformance, metamorphic)`
- **Current kLOC:** `10.0`
- **Proposed kLOC:** `15.0`
- **Raise-or-Split:** `raise`
- **Consuming beads affected:** `BD-003` (GATE-SCOPE-01 on the live workspace); `BD-008` (check-scope in the CI lanes)
- **Profiles affected:** none of `registries/build_profiles.toml`'s profiles; it is a dev-only crate, outside `m0` and
  `m0-kill-fsql`. Only BD-003's live workspace profiles (one per first-ship milestone) count it.

## Reason (§0.7 rule 3)

SagePine's central run x950b (`cargo test -p xtask`, e2e_bd_003, from a clean copy of c64e5c57) failed
`live.scope_checker_workspace_budget_oracle` on `fpline-coupon:check-scope::ceiling_exceeded`, the only crate other
than xtask that it flagged. The independent counter in `tests/e2e/bd-003-layers-scope.py` gives 12,017 non-test LOC
at 7cd7544d, 226cbc60 and 080e3ec1, which is 120.17% of 10.0 kLOC. At or over 115% the gate blocks even with an
amendment, so the governing budget itself has to change. The crate's last source change before those counts is
1e02e869 (2026-12-25).

The largest files are the shared test-harness code that every e2e driver and KA runner uses:
- `testlog/mod.rs` (1,809), `testlog/validator.rs` (1,711) and `testlog/schema.rs` (79): BD-042's
  `FMT-TESTLOG-1` writer and its V-01..V-22 validator;
- `export_fuzz.rs` (1,797), `harvest_fixture.rs` (1,463) and `mutation.rs` (1,230): BD-041's fuzz, fixture and fault
  libraries;
- `oracle.rs` (720), `metamorphic.rs` (644), `ratebase_parity.rs` (641) and `runner.rs` (550): the pinned oracle
  store, metamorphic relations, ratebase parity and the KA runner.

This is Layer T qualification code, dev-only by its contract. No banned dependency (L-4), new layer edge (L-1) or
frankensim code (§45.7) comes with this amendment.

## Raise-or-Split Decision

Raise. The test log, its validator and the fault library share one fault catalogue (`mutation::FaultLibrary`) and one
canonical digest, and every e2e driver imports them together. A split would add a boundary through them without
reducing coupling. 15.0 kLOC puts 12,017 at 80.1%, inside the 80% warning band, so the warning shows on every run.
The 1.15× block is at 17,250.

## Consuming Beads Affected

- `BD-003`: the live GATE-SCOPE-01 row for this crate goes from block_ceiling to warn, so the live workspace oracle
  sees no failure other than xtask's, which it expects.
- `BD-008`: no change to the m0 or m0-kill-fsql findings, which never included this crate.

## Ceiling and Verification Discipline

- The 1.15× hard ceiling applies to the new governing budget, 15.0 kLOC, so check-scope blocks at 17,250 LOC.
- LOC measures scope creep, never completion (A-11). Every fpline-coupon contract invariant and pinned oracle must
  still pass.
- Verification: `cargo run -p xtask -- check-budgets` through rch, and `e2e_bd_002` and `e2e_bd_003`.
