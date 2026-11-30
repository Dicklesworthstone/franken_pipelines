# ADR-LEAD-04: 6xx (Gym) Refusals Exit with Code 7

- **Status:** Accepted
- **Date:** 2026-11-29
- **Origin / Provenance:** `planning/draft/ASSEMBLY_NOTES.md:319,331` ("Lead decisions on REGISTRIES.md open points (binding)", item 4); `COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md` §0.8, §44.4 (CLI exit-code mapping).
- **Enforcement:** CLI refusal exit-code mapping (`fpline-cli`, `GATE-VERBS-01`), `xtask check-ci` ADR rules (BD-008).

## Context

`REGISTRIES.md` left open which process exit code maps to 6xx (Hydrotest gym) refusals so scripts and agents can distinguish gym-policy refusals from generic validation or operational exit codes (such as exit code 3).

## Decision

1. **Dedicated exit code for 6xx refusals.** Every `6xx` (gym) refusal (`FPLINE-REF-6xx`) exits with process exit code **`7`**.
2. **No aliasing to exit code 3 or other classes.** `6xx` gym refusals must not be collapsed into exit code `3` or another refusal class's exit code.

## Consequences

Robot callers and Hydrotest harnesses reliably detect gym-class refusals by exit code `7` alongside the structured `FPLINE-REF-6xx` envelope payload.
