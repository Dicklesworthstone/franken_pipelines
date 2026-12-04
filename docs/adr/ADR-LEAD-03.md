# ADR-LEAD-03: CLI Nouns `books` (Accounting) and `log` (Trench); `ledger` Retired

- **Status:** Accepted
- **Date:** 2026-11-29
- **Origin / Provenance:** `planning/draft/ASSEMBLY_NOTES.md:319,329-330` ("Lead decisions on REGISTRIES.md open points (binding)", item 3); `COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md` §0.8, §42.1, §44.3.
- **Enforcement:** `xtask check-names` (BD-006), verb registry checks (§44.3).

## Context

The S2 accounting subsystem is termed "Ledger" in prose while the Trench authority-log crate is `fpline-ledger` (D-27). Exposing a CLI noun `ledger` invites operator and agent confusion between double-entry accounting books and the Trench authority log.

## Decision

<!-- owner: ADR-LEAD-03 -->
1. **Accounting CLI noun:** The accounting CLI noun is **`books`**, matching crate `fpline-books`.
2. **Trench CLI noun:** The Trench authority-log CLI noun is **`log`**, matching crate `fpline-ledger`.
3. **Retired noun:** `ledger` is retired as a CLI noun and must not appear as a top-level command.
<!-- end owner -->

## Consequences

Agents and operators address accounting queries through `fpline books ...` and Trench log inspection through `fpline log ...`, eliminating cross-plane naming collisions.
