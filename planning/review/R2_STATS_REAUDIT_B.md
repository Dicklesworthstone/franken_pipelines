# Round 2 statistics re-audit, part B: six held-back items

Do the same job as `planning/review/R2_STATS_REAUDIT.md`: the same inputs, the same five questions per item, the
same verdict set and the same simulation-first rule. This time the job covers six items that integrators held back
as statistics changes (LEAD-STATS). Codex wrote all six, and no other family has checked them yet.

| Item | Source | Integrator's note |
|---|---|---|
| R2-cod2-07 | `planning/review/R2-cod2.md` | Draw exogenous seeds per paired window |
| R2-cod2-08 | same | Carry the committed fallback into real-lane registration and scoring. It overlaps AM-11 and R2-cod3-stats-09 (fallback anchoring), so check consistency with your own part-A verdict on -09 |
| R2-cod2-09 | same | Withhold comparisons when a ranked episode becomes invalid. It overlaps R2-cod3-stats-05 (invalid pairs), so check consistency with your part-A verdict |
| R2-cod2-18 | same | Fix the reference control and the ensemble's supported comparisons |
| R2-cod2-19 | same | Keep sparse reality families playable and descriptive |
| R2-cod1-17 | `planning/review/R2-cod1.md` | Validate scoring controls against the failure each control can detect. The P7+P8 integrator checked its counterexample: a 1.25×-wider interval scores better (37.5 vs 42), so the width control as written cannot detect inflation |

Where a Codex item has no script, write your own under `planning/review/R2-reaudit-sims/` (named `b_<item>.py`)
whenever the item changes a statistical rule. An item that changes no statistical rule may get the verdict
`NOT-STATISTICAL` (meaning plumbing only). Say why, and the integrator will apply it as ordinary text.

The draft Parts have changed since the assembled plan was built. The integrators' records are
`planning/review/R2-dispositions-P4.md`, `-P7.md` and `-P8.md`, and the current text is in
`planning/draft/P4_hydrotest_gym.md`, `P7_…` and `P8_…`. Quote the current draft wherever it differs from the
assembled plan.

**Output.** Write only `planning/review/R2-stats-reaudit-b.md`, plus scripts. Start it with a summary table.
Delete nothing; never run cargo.
