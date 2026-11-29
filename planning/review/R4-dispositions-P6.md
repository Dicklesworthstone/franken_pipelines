# Round 4 dispositions: Part VI (P6_survey_public_data.md)

Integrator: P6+P7+P8+P9 (single owner of the gate register and beads, L3-02; Gemini family). Line numbers are those of
`planning/draft/P6_survey_public_data.md` after this pass. Every cross-Part copy in Parts VI, VII and VIII was
synchronized in the same pass (`R4-dispositions-P7.md`, `R4-dispositions-P8.md`).

**L3-04 same-family check:** `R4_bundle_P6.md` contains zero `R4-agy1-*` (same-family) items (`R4-cod2-08` is Codex
family).

**L3-01 statistics check:** Zero `LEAD-STATS` items (`R4-cod2-08` touches no D-21..D-26, D-33 or AM-01..AM-35 rule).

## Dispositions table (1 item)

| Item | Verdict | What changed (§, lines) | Reason |
|---|---|---|---|
| R4-cod2-08 | agree | §47.12 `GATE-DATA-04` (l. 644): replaced the duplicated monitor threshold prose with a concise pointer to §52.3 (`EBB archive health monitor and fault fixtures as defined in §52.3 \| Monitor only (D-13) \| Week 1 after approval`). Copies synchronized: P7 §52.3 `GATE-DATA-04` (l. 696) and P8 `BD-071` (l. 1120). | Removes duplicate-definition drift (C-32), moves `RetentionProbe` age ≤ 35 days and fault/pending reporting into the canonical §52.3 row, and connects `BD-103`'s optional EBB HTML parser fuzz smoke cleanly to `BD-071` under FINAL D-12 and D-13. |

## Summary by agreement level

- **Wholeheartedly agree (1):** `R4-cod2-08`.
- **Somewhat agree (0):** None.
- **Disagree (0):** None.
- **LEAD (0):** None.

## Copies of P7/P8-bundle items synchronized here

- `R4-cod1-11` (`GATE-DATA-03`): §47.12 `GATE-DATA-03` (l. 640) updated to include the interrupted `BD-232` bootstrap
  handoff preserving cursor, original request times and residual host budget with one active requester per feed,
  matching P7 §52.3 `GATE-DATA-03` (l. 692) and P8 `BD-050`/`BD-232` (l. 1078–1079).

## Registry requests

- None minted by P6 (see `R4-dispositions-P7.md` and `R4-dispositions-P8.md` for `BD-236` and `BD-237`).

## Cross-Part notes

- **P7 & P8:** `R4-cod2-08` (`§52.3 GATE-DATA-04`, `BD-071`) and `R4-cod1-11` (`§52.3 GATE-DATA-03`, `§56.4`,
  `BD-050`, `BD-232`) synchronized in the same pass.
- **P9:** Appendix H was not edited (L3-03).

## Lines before → after

1,227 → 1,227 (+0, +0.00%; limit +8% = 1,325).
Lint: `python3 planning/tools/plan_lint.py planning/draft/P6_survey_public_data.md` → **0 errors**, 161 warnings (160
`XREF-NOT-IN-SET` expected on single-file lint + 1 `NUM-UNLABELLED` summary; full-set `P*.md` lint gives **0 errors**,
0 `XREF-BROKEN`).
