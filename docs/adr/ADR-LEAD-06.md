# ADR-LEAD-06: Single Packet Verb `fpline packet prepare --kind`

- **Status:** Accepted
- **Date:** 2026-11-29
- **Origin / Provenance:** `planning/draft/ASSEMBLY_NOTES.md:319,333-335` ("Lead decisions on REGISTRIES.md open points (binding)", item 6; see also line 343); `COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md` §0.8, §44.3.
- **Enforcement:** Verb registry and CLI router (`fpline-cli`, `GATE-VERBS-01`), `xtask check-ci` ADR rules (BD-008).

## Context

Earlier draft parts defined separate domain-prefixed packet preparation verbs (`ratebase packet prepare`, `manifold packet prepare`), fragmenting the Packet plane across multiple CLI nouns.

## Decision

1. **One packet verb, no aliases.** Packet preparation has exactly one CLI verb:
   `fpline packet prepare --kind <ratebase|decision|integrity|…>`
   belonging to verb class **`prepare`**, under top-level noun **`packet`** matching the Packet plane, with **no aliases**.
2. **Remapped legacy verbs.** `ratebase packet prepare` and `manifold packet prepare` are remapped to `fpline packet prepare --kind <...>` and must not exist as separate commands or aliases.

## Consequences

Every packet-preparation flow passes through one uniform `prepare`-class verb and one schema surface regardless of domain kind.
