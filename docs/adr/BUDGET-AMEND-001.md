# `BUDGET-AMEND-001`: LOC Budget Amendment for `xtask`

- **Record ID:** `BUDGET-AMEND-001`
- **Status:** `approved`
- **Date:** `2026-12-02`
- **Approved by:** the project owner, on 2026-12-02. The owner chose "raise to 32 kLOC" over "shrink xtask first"
  and "leave BD-003 open", each shown with its consequences.
- **Crate:** `xtask`
- **Layer (§42.2):** `T`
- **Subsystem (§42.3):** `Coupon (checks and scoped bootstrap capture)`
- **Current kLOC:** `8.0`
- **Proposed kLOC:** `32.0`
- **Raise-or-Split:** `raise`
- **Consuming beads affected:** `BD-003` (GATE-SCOPE-01 on the live workspace); `BD-002` (registry reconciliation);
  every bead that owns an xtask check: BD-001, BD-004 to BD-009, BD-011, BD-232
- **Profiles affected:** none. xtask ships in no product BuildProfile; GATE-SCOPE-01 counts it as a workspace crate.

## Reason (§0.7 rule 3)

`xtask check-scope` measured 27,674 non-test LOC in xtask at commit 9e644a2 (central run int43a, 2026-12-02), which
is 345.9% of the 8.0 kLOC target. At or above 115% the gate blocks unconditionally, so BD-003 cannot close.

The §42.3 target of 8 kLOC was set before the M0 beads assigned their checks to xtask. xtask now carries 15 check
commands, each required by an M0 bead's acceptance criteria. Here is a per-module count with `scratchpad/loc.py`,
which counts slightly more than check-scope:

| Module | LOC | Owning bead |
|---|---:|---|
| `check_deps.rs` | 4,500 | BD-004: licence allow-list, sibling rider and the M0 pair |
| `capture.rs` | 3,530 | BD-232: week-1 bootstrap capture |
| `check_security.rs` | 3,133 | BD-011: security pack, fuzz census, BD-103 receipt |
| `check_scope.rs` | 1,726 | BD-003: GATE-SCOPE-01 and closure inspection |
| `check_ci.rs` | 1,613 | BD-008: lanes, workflow and receipts |
| `rust_scan.rs` | 1,520 | shared std-only Rust lexer used by the claims, lifts and cx checks |
| `check_flags.rs` | 1,507 | BD-007 |
| `check_claims.rs` | 1,444 | BD-007 |
| `check_layers.rs` | 1,346 | BD-003: rule L-1 |
| `check_budgets.rs` | 1,257 | BD-002 |
| `check_stack_lock.rs` | 1,249 | BD-005 |
| the other 9 modules | 6,297 | BD-001, BD-006, BD-009 and shared std-only TOML, JSON and BLAKE3 code |

The growth is not a later-milestone integration. The main structural driver is the std-only rule: xtask may not
depend on crates.io parsers, so it carries its own TOML, JSON, BLAKE3 and Rust-lexing code. It adds no banned
dependency (L-4), no layer edge (L-1) and no frankensim code (§45.7).

## Raise-or-Split Decision

Raise. A split would move the same checks into a second tool crate with its own budget row. That adds a boundary
without reducing coupling, because every check shares the same registry, hash and lexer code. The shared code would
have to move into a third crate or be duplicated; neither shrinks the total.

32.0 kLOC puts today's 27,674 LOC at 86.5%, inside the 80% warning band, and leaves the 1.15× block at 36.8 kLOC.
A behaviour-preserving dedup pass is still expected. The warning stays visible on every run until xtask falls below
25.6 kLOC.

## Consuming Beads Affected

- `BD-003`: xtask's own LOC disposition on GATE-SCOPE-01 becomes a warning instead of a block. This changes only
  xtask's row: the live step still needs every other crate's contract and first-consumer evidence, which int47
  (2026-12-02) showed failing separately.
- `BD-002`: `check-budgets` reconciles budgets.toml against §42.3 cell by cell. The xtask row now differs from
  §42.3 in `kloc_target` only, and it carries `budget_amend = "BUDGET-AMEND-001"`. Support for this landed after this
  ADR in 53bea48: the checker at the ADR's own commit (9ae7db1) still rejected the changed cell. It now accepts that
  one cell only when this ADR is approved, names the same crate, states Current kLOC equal to the §42.3 value and
  Proposed kLOC equal to the registry value. The §42.3 and §42.4 goldens stay pinned to the plan text.

## Ceiling and Verification Discipline

- The 1.15× hard ceiling applies to the new governing budget, 32.0 kLOC, so check-scope blocks at 36,800 LOC.
- LOC measures scope creep, never completion (A-11). Every xtask contract invariant must still pass.
- Verification: `cargo test -p xtask` through rch, including `e2e_bd_002` and `e2e_bd_003`.
