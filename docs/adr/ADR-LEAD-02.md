# ADR-LEAD-02: Survey Calibration Lives in `fpline-harvest::calib`

- **Status:** Accepted (amended after P5 harmonization)
- **Date:** 2026-11-29
- **Origin / Provenance:**
  1. Initial lead ruling: `planning/draft/ASSEMBLY_NOTES.md:319,327-328` ("Lead decisions on REGISTRIES.md open points (binding)", item 2).
  2. Binding post-P5 harmonization amendment: `planning/draft/ASSEMBLY_NOTES.md:361-364` ("After P5 harmonization (lead, binding)", Survey calibration).
  3. Harmonized plan location: `COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md` §0.8, §42.1, §42.3.
- **Enforcement:** `xtask check-names` (BD-006), `xtask check-layers` (BD-003).

## Context

Draft P6 referenced a `fpline-survey-calib` crate. Lead decision 2 (`planning/draft/ASSEMBLY_NOTES.md:327-328`) initially mapped `fpline-survey-calib` to `fpline-survey` as its `calib` module (rather than `fpline-filing`) so calibration and hindcast sets stayed with Survey (Part VI). During P5 workspace harmonization, the crate map was consolidated to 75 crates with `fpline-harvest` as the Survey core crate and no separate `fpline-survey` crate.

## Decision

1. **There is no `fpline-survey` crate.** Lead decision 2 (`ASSEMBLY_NOTES.md:327-328`) is amended by the post-P5 binding ruling (`ASSEMBLY_NOTES.md:363-364`).
2. **Canonical module ownership.** Survey calibration and hindcast code resides in the `calib` module of `fpline-harvest`: **`fpline-harvest::calib`**.
3. **Retired synonyms.** Neither `fpline-survey` nor `fpline-survey-calib` may be created as workspace crates.

## Consequences

`xtask check-names` enforces `fpline-survey-calib -> fpline-harvest::calib` in the 21-synonym ban and keeps the workspace crate count at 75.
