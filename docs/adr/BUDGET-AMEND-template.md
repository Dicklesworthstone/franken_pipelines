# `BUDGET-AMEND-NNN`: LOC Budget Amendment for `<crate-name>`

> Canonical template for LOC budget amendments (§0.3, §0.7 rule 3, §42.2 rule L-7, §42.4, BD-003).
> Every `kloc_target` in `registries/budgets.toml` is a **TARGET**, never a completion metric (A-11).
> At **100%** of the governing budget, a reasoned `BUDGET-AMEND-` ADR is required to raise the budget or split the crate.
> At or above **115% (1.15×)** of the governing budget, CI blocks unconditionally — including exact 115% and even when a `BUDGET-AMEND-` ADR is present (PR2).
> Under rule **L-7**, any crate whose name or subsystem is not in `registries/budgets.toml` requires a `BUDGET-AMEND-` ADR before its first commit.

- **Record ID:** `BUDGET-AMEND-NNN`
- **Status:** `proposed` *(one of: `proposed`, `approved`, `superseded`, `rejected`)*
- **Date:** `YYYY-MM-DD`
- **Crate:** `<fpline-... | xtask>`
- **Layer (§42.2):** `<S0 | R | K | E | V | H | U | T | satellite>`
- **Subsystem (§42.3):** `<S2 subsystem(s)>`
- **Current kLOC:** `<N.0>` *(current governing `kloc_target` in `registries/budgets.toml`, non-test Rust)*
- **Proposed kLOC:** `<M.0>` *(proposed governing `kloc_target`; for a split, list each resulting crate's target below)*
- **Raise-or-Split:** `<raise | split>`
- **Consuming beads affected:** `<BD-nnn, BD-mmm>` *(earliest consuming bead and all downstream beads consuming this crate or feature)*
- **Profiles affected:** `<m0, m0-kill-fsql, ...>`

## Reason (§0.7 rule 3)

State the concrete technical reason the current target is insufficient or why a new crate/subsystem is required:
- Cite the exact contract obligations, regulatory/physical specifications, or pinned known-answer oracles driving the non-test Rust LOC.
- Confirm that the growth is not speculative abstraction, duplicated parsing/crypto code, or unscheduled later-milestone integration (RISK-59; FTX overrun precedent, R2 §6).
- Confirm that no banned dependency (L-4), unauthorized layer edge (L-1), or forbidden `frankensim` code in M0–M2 (§45.7) is introduced.

## Raise-or-Split Decision

Document the chosen path (`raise` or `split`):
- **If `raise`:** justify why the crate's single responsibility (§0.2 `CONTRACT.md`) remains cohesive and why splitting would add artificial boundary overhead without reducing coupling.
- **If `split`:** name each resulting crate, its §42.2 layer, its §42.3 `main_deps`, its `kloc_target`, its first-ship milestone, and confirm that every resulting crate carries a ten-section `CONTRACT.md` (L-5) and `registries/budgets.toml` row (L-7).

## Consuming Beads Affected

List every bead affected by this amendment (including the earliest consuming bead under the §42.4 timing rule) and state whether any `BuildProfile` feature set (`registries/build_profiles.toml`) or acceptance slice changes:
- `<BD-nnn>`: `<impact and verification plan>`

## Ceiling and Verification Discipline

- **1.15× hard ceiling (§42.4, §57.7 rule 4, PR2):** `xtask check-scope` blocks CI at `measured_loc >= 1.15 * governing_budget_loc` (exact equality included), even when this ADR is attached. An approved amendment may update the governing budget in `registries/budgets.toml`, after which the 1.15× ceiling applies to the new governing budget.
- **Completion discipline (A-11):** LOC measures scope creep, never quality and never completion. Every contract invariant and pinned oracle in the crate's `CONTRACT.md` must still pass.
- **Verification commands:**
  - `cargo run -p xtask -- check-budgets`
  - `cargo run -p xtask -- check-layers --profile <profile>`
  - `cargo run -p xtask -- check-scope --profile <profile> --json`
