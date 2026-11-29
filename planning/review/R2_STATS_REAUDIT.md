# Round 2 statistics re-audit (a further family)

The round-2 statistics review is new claims (HANDBACK risk 1; GATE-GYM-STATREV-01). A further family re-audits
every proposed fix before any is applied. You are that further family. You did not write the round-2 review. The
amendments it audits, AM-01 to AM-14, were finalised by a Claude third-family audit in round 1.

## Inputs
- **The review:** `planning/review/R2-cod3-stats.md`, 17 items, by Codex.
- **Its scripts:** `planning/review/R2-cod3-sims/01…17_*.py` and `check_worked_examples.py`.
- **The lead's runs of every script:**
  `/Volumes/SANDISK_SSD/tmp/claude-501/-Users-jemanuel-projects-franken-pipelines/5c9fdd00-2fd9-405c-b900-e7fcdbe94fbf/scratchpad/r2_cod3_sims/*.out`.
  All exited 0.
- **The binding text, in precedence order (§0.8):**
  1. `planning/PLAN_SPINE_D_R1_STATS.md`, AM-01 to AM-14. It amends only the FINAL clauses it names.
  2. `planning/PLAN_SPINE_D_B7_FINAL.md`: D-21 at lines 182–237, D-24 from line 238, plus D-22, D-23, D-25,
     D-26 and D-33.
- **The plan:** `COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md`, 18,690 lines. Read these ranges:
  - Part IV, lines 9694–11296;
  - §52, lines 14513–14934;
  - Appendix E, lines 17550–17767;
  - Appendix K, from line 18449, where K.5 and K.6 are.
- **The round-1 chain, for context:**
  - `planning/review/R1-agy1-stats.md`;
  - `R1-stats-reaudit.md`;
  - `R1-cc3-stats-third-audit.md`;
  - `R1-dispositions-stats.md`;
  - the recomputed worked examples in `planning/review/R1-stats-integration-sims/`.

## For each item, answer five questions
1. **Fidelity.** Does the script encode the rule as the binding text actually states it? Quote the AM-nn, FINAL
   or plan line it models. A script that tests a misreading is the most important thing to catch.
2. **Output.** Does the lead's `.out` file show the numbers the review claims?
3. **Defect.** Is the defect real in the binding text as written? Or is it already handled elsewhere? That could be
   another AM-nn, a FINAL clause the reviewer missed, a §52 gate or an Appendix E definition. Cite where.
4. **Fix.** Is the proposed fix valid?
   - Does it break another AM-nn or D entry?
   - Does it open a new exploit?
   - Does it lose power somewhere the plan needs it?
   - Does it change the recomputed worked examples (§37.5, K.5, K.6)? If so, rerun
     `planning/review/R1-stats-integration-sims/*.py` with the fix modelled, and give the new numbers.

   Where it matters, write your own small counter-simulation (Python, numpy only) in
   `planning/review/R2-reaudit-sims/`, and give its command and printed result. In round 1, three of the revised
   fixes themselves introduced defects, so probe each fix for the failure it could create, not only the one it
   cures.
5. **Verdict.** One of:
   - `CONFIRMED`: the defect is real and the fix is sound as proposed;
   - `CONFIRMED-DEFECT/REVISE-FIX`: the defect is real; give your corrected fix as a diff;
   - `MISREADING`: the script or analysis does not model the binding text;
   - `ALREADY-HANDLED`: cite where;
   - `NO-DEFECT`.

## Convergence verdict
End the file with your verdict on D-21/D-24 convergence. Count the items that are real defects in the amended
text. Of those, count the ones the round-1 amendments introduced; that is the fix-induced rate. Then say whether
another statistics round is needed before M2, under GATE-GYM-STATREV-01.

## Output
Write ONLY `planning/review/R2-stats-reaudit.md`, plus scripts in `planning/review/R2-reaudit-sims/`.

Start the file with a summary table: item, verdict, one-line reason. Then give the detail per item.

Be adversarial toward the review and toward the amendments alike; a checked `NO-DEFECT` is a valid answer. Edit no
other file, delete nothing, never run cargo.
