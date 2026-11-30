# ADR-LEAD-05: Gym-Only Verbs Outside Gym Refuse with `FPLINE-REF-305`

- **Status:** Accepted
- **Date:** 2026-11-29
- **Origin / Provenance:** `planning/draft/ASSEMBLY_NOTES.md:319,332` ("Lead decisions on REGISTRIES.md open points (binding)", item 5); `COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md` §0.8, §44.3–§44.4.
- **Enforcement:** `fpline-cli` / `fpline-authz` world-mode gate, `GATE-VERBS-01`, `xtask check-ci` ADR rules (BD-008).

## Context

`REGISTRIES.md` left open whether invoking a gym-only verb outside a Hydrotest gym world should allocate a dedicated refusal code or reuse the existing world-mismatch refusal code.

## Decision

1. **Canonical refusal code.** Invoking a gym-only verb outside Gym refuses with **`FPLINE-REF-305`** (`WorldMismatch`, reason `"mode not permitted"`).
2. **No dedicated gym-only code.** No separate or dedicated refusal code is allocated for gym-only verbs invoked outside Gym.

## Consequences

All world-mode violations share the canonical `FPLINE-REF-305` (`WorldMismatch`) contract, preventing refusal-code proliferation across world boundaries.
