# ADR-NAME-01: Naming Convention and 75-Crate Crosswalk (D-32)

- **Status:** Accepted
- **Date:** 2026-11-29
- **Origin / Provenance:** `COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md` §42.1 ("Purpose and naming"), §42.3 ("The crate map"), D-32; `ADR-LEAD-02` and `ADR-LEAD-03`.
- **Enforcement:** `xtask check-scaffold` (BD-001), `xtask check-names` / `GATE-NAME-01` (BD-006).

## Context

An unguarded prefix collides with unrelated crates.io packages (notably `fpipe`) and invites drift between human subsystem names, CLI nouns, and Rust crate names. In particular, the S2 accounting subsystem is named "Ledger" while D-27's Trench authority-log crate is `fpline-ledger`.

## Decision

1. **Reserved prefix and unpublished crates (D-32).** Every workspace crate (other than `xtask`) uses the prefix `fpline-` and sets `publish = false`. Crates or binaries named `fpipe` or `fpipe-*` are forbidden.
2. **Reserved binaries, environment prefix, and format magic.** Shipped binaries are `fpline` (robot CLI), `fplined` (daemon), `fpline-mcp`, `fpline-tui`, and `fpline-scored` (feature-gated scorer binary of `fpline-service`, D-20). Environment variables use `FPLINE_*`; binary format magic is `FPLN`.
3. **Subsystem-to-crate crosswalk (75 crates total).**
   - The accounting and Trench CLI nouns follow ADR-LEAD-03 below.
   - Survey calibration and hindcast code maps to `fpline-harvest::calib` (ADR-LEAD-02); there is no `fpline-survey` crate.
   - Unified wording lint (IW-12) maps to `fpline-registry::wording`, not a 76th crate.
4. **Retired draft synonyms (21 synonyms banned as crates).** The 21 draft synonyms documented in §42.1 (`fpline-claim::envelope` -> `fpline-envelope`, `-effect` -> `-automata`, `-calib` -> `-forecast`, `-linepack` -> `-hydro`, `-verify` -> `-gym-verify`, `-lrs`/`-net` -> `-alignment`, `-meter` -> `-prover`, `-parcel`/`-station` -> `-hydro`, `-fidelity` -> `-numerics`, `-acct-pack`/`-metrics` -> `-books`, `-acct-outbox`/`-acct-shadow` -> `-fa-bridge`, `-capital` -> `-openseason`, `-survey-core`/`-survey-harvest` -> `-harvest`, `-survey-xwalk` -> `-crosswalk`, `-survey-synth` -> `-synth`, `-survey-calib` -> `fpline-harvest::calib`) and non-crate names (`fpline-v1`, `fpline-scored`, `fpline-gym`) never become crates.

<!-- copy: ADR-LEAD-03 -->
1. **Accounting CLI noun:** The accounting CLI noun is **`books`**, matching crate `fpline-books`.
2. **Trench CLI noun:** The Trench authority-log CLI noun is **`log`**, matching crate `fpline-ledger`.
3. **Retired noun:** `ledger` is retired as a CLI noun and must not appear as a top-level command.
<!-- end copy -->

## Consequences

`xtask check-names` (`GATE-NAME-01`) enforces the 75-crate map, crosswalk, and 21-synonym ban on every CI lane (L1–L4). Any new crate requires a `BUDGET-AMEND` ADR before its first commit (L-7).
