# Round 5 statistics-amendment audit (Gemini)

You are an independent auditor from a third model family. Round 5 folded an external review into the plan. The
review was written by a GPT-family model, and Claude integrated it. Some of the review's corrections change
statistics rules: D-21 to D-26, D-33, and the AM-01..AM-35 text. Those changes are now binding amendments in
`planning/PLAN_SPINE_D_R5_EXT.md`. Your audit is the cross-family check that `planning/review/R5_LEAD_DECISIONS.md`
L5-03 requires. All paths are under `/Users/jemanuel/projects/franken_pipelines`.

## Read

1. `planning/review/R5_LEAD_DECISIONS.md`.
2. `planning/PLAN_SPINE_D_R5_EXT.md`. Audit every AM in it that touches:
   - statistics, scoring or calibration;
   - exploit and release predicates;
   - approval-parity criteria;
   - VOI;
   - the detection-power and union-probability formulas;
   - the reward-hacking theorem.

   You may also check the others.
3. For each audited AM:
   - the clauses it supersedes, in `planning/PLAN_SPINE_D_B7_FINAL.md`, `planning/PLAN_SPINE_D_R1_STATS.md` and
     `planning/PLAN_SPINE_D_R2_STATS.md`;
   - the review item it comes from, in `planning/review/R5-ext1.md`;
   - the integrator's script under `planning/review/R5-sims/`;
   - the owning Part text, in `planning/draft/P*.md`.

## For each audited AM, decide

- **Correct.** Is the replacement mathematically correct? Use a numpy-only script of your own, run with
  `python3 -I`, under `planning/review/R5-stats-audit-sims/`. Do not rely on the integrator's script alone.
- **Faithful.** Is it faithful to the review item, without over-reach or omission?
- **Consistent.** Is it consistent with the surviving FINAL, R1 and R2 clauses that it does not supersede, and with
  the other R5 AMs?
- **Fix-induced defects.** Does it introduce a defect? Past rounds found 54–75% of statistics defects were
  introduced by the previous round's fixes, so look hardest here. Check:
  - edge cases;
  - ties;
  - discrete and mixed laws;
  - multiplicity;
  - the worked examples in §37.5, K.5 and K.6. Rerun `planning/review/R1-stats-integration-sims/*.py` and
    `planning/review/R2-stats-integration-sims/*.py`.

## Write

Write `planning/review/R5-stats-audit.md`. It has one section per audited AM:
- a verdict: `confirmed`, `confirmed-with-nits` or `defect`;
- the evidence, meaning the script path and its output;
- for a defect, the exact replacement text you propose, with a script showing it fixes the defect.

End with a summary table and an overall judgement. The question for that judgement is whether the R5 statistics
amendments can stand while GATE-GYM-STATREV-01 stays open.

## Rules

- **Write only** `planning/review/R5-stats-audit.md` and new files under `planning/review/R5-stats-audit-sims/`.
- **Edit nothing else.** In particular, do not edit `PLAN_SPINE_D_*.md` or any Part.
- **Do not:**
  - delete anything;
  - run cargo.
