# Delta pass: bind your Part to B7 FINAL

B7 is frozen. The binding §D supersession text is
`/Users/jemanuel/projects/franken_pipelines/planning/PLAN_SPINE_D_B7_FINAL.md`. It is a byte copy of B7 v8, SHA-256
`93d931a91d0a04340e19a820526ea7647df8c5b0ad6e54433a15c71c15e7f672`.

1. Read FINAL's change-log sections at its end, from the version you are bound to up to "v7→v8". Apply every row that
   touches text in YOUR file, in place, with Edit. Rows that matter most for most Parts:
   - **D-14 first systems.** Viking is provisional, with a fallback roster ranked in advance
     (OPEN-SYS-GAS-2-FALLBACK and OPEN-VIKING-HEAT).
   - **D-21 gym statistics.**
     - The pairwise both-run cell intersection, with zero reverse votes.
     - Panel W only for published orderings of four or more arms, with every implied pair passing.
     - H_hi as a proved relaxation bound.
     - Conduct audited on auxiliary and scored evidence.
     - The F69 budget realism.
     - OPEN-GYM-STAT-1.
   - **D-26 forecasts.** A commitment must precede both the target-period start and the earliest public disclosure of
     the same observation. Anything later is a nowcast, reported separately and never counted.
   - **D-11 KA-RB-05.** ≥95% within $1, with an official row oracle chosen in advance as a fallback. Outputs stay
     screen-only until it passes. The mutation gate requires 100% detection in each of the 12 classes.
   - **D-38.** About 81% in-kind recovery; ≤2.5% applies to in-kind systems only (OPEN-THESIS-1).
2. Replace every reference that binds to `PLAN_SPINE_D_B7_v<N>.md` with `planning/PLAN_SPINE_D_B7_FINAL.md`. The
   historical `planning/PLAN_SPINE_D_B7.md` is not binding.
3. Apply any item in `planning/draft/ASSEMBLY_NOTES.md` that names your Part and that you have not applied yet. That
   includes the sections headed "After P<x> harmonization (lead)".
4. Run `python3 /Users/jemanuel/projects/franken_pipelines/planning/tools/plan_lint.py <your file>`. It must report
   zero errors.

Keep every feature and every piece of mechanism detail. Stay within +5% of your current line count. Do not touch other
files. Delete nothing.

Reply in ≤5 lines:
- the version you were bound to and the change-log rows you applied;
- the lint result;
- any conflict between FINAL and your text that you could not resolve.
