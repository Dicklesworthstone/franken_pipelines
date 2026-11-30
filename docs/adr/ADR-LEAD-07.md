# ADR-LEAD-07: `record` as the Fifth Verb Class

- **Status:** Accepted
- **Date:** 2026-11-29
- **Origin / Provenance:** `planning/draft/ASSEMBLY_NOTES.md:319,336-338` ("Lead decisions on REGISTRIES.md open points (binding)", item 7) and `planning/draft/ASSEMBLY_NOTES.md:361,374-375` ("After P5 harmonization (lead, binding)", Verb classes); `COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md` §0.8, §44.3.
- **Enforcement:** Verb registry and authorization policy (`fpline-authz`, `fpline-cli`, `GATE-VERBS-01`), `xtask check-ci` ADR rules (BD-008).

## Context

Recording human or field observations and attestations mutates the Trench authority log without causing an external world effect. Classifying such operations as `prepare` conflates them with prepared external effects that require release tokens, while classifying them as `read` or `compute` hides their authority-log append semantics.

## Decision

1. **Five verb classes.** **`record`** is the fifth verb class; the complete set of five verb classes is:
   `read`, `compute`, `prepare`, `record`, and `admin` (Gym is a mode, not a class; release is `fpline auth mint`, an `admin` verb).
2. **Authority-log append under idempotency key.** A `record` verb appends a human or field observation or attestation to the authority log under an explicit **idempotency key**.
3. **Authorization and non-effect boundary.** A `record` verb is **not an effect on the world** and needs **no release token**, but it **does need an authenticated principal**. It is strictly distinct from prepared effects.

## Consequences

Field observations and attestations carry principal accountability and idempotent replay safety without falsely triggering external-effect release gates.
