# Round 1 statistics re-audit (a further family)

HANDBACK risk 1 and its live thread: the D-21/D-24 fixes from the out-of-family statistics review are new claims,
and a further family re-audits them before any is applied. You are that further family. You did not write the
review and you did not write D-21 or D-24.

## Inputs
- **The review:** `planning/review/R1-agy1-stats.md`, 20 items.
- **Its scripts:** `planning/review/R1-agy1-sims/sim01…sim20`.
- **The lead's runs of every script:**
  `/Volumes/SANDISK_SSD/tmp/claude-501/-Users-jemanuel-projects-franken-pipelines/5c9fdd00-2fd9-405c-b900-e7fcdbe94fbf/scratchpad/agy_sims/*.out`.
  All exited 0.
- **The binding text:** `planning/PLAN_SPINE_D_B7_FINAL.md`, D-21 at lines 182–237 and D-24 from line 238. D-22,
  D-23, D-25, D-26 and D-33 are there too.
- **The plan:** `COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md`. Part IV is lines 9266–10796, §52 is 13844–14255,
  Appendix E is 16897–17114 and Appendix K is from 17638.

## For each item, answer five questions
1. **Fidelity.** Does the script encode the rule as the plan and FINAL actually state it? Quote the plan or FINAL
   line it models. A script that tests a misreading is the most important thing to catch.
2. **Output.** Does the lead's `.out` file show the numbers the review claims?
3. **Defect.** Is the defect real in the binding text as written? Or is it already handled elsewhere: in a clause
   the reviewer missed, another D entry, a §52 gate or an Appendix E definition? Cite where.
4. **Fix.** Is the proposed fix valid? Does it break another rule, open a new exploit, lose power somewhere the
   plan needs it, or contradict another D entry? Where it matters, write your own small counter-simulation (Python,
   numpy only) in `planning/review/R1-reaudit-sims/`, and give its command and printed result.
5. **Verdict.** One of:
   - `CONFIRMED`: the defect is real and the fix is sound as proposed;
   - `CONFIRMED-DEFECT/REVISE-FIX`: the defect is real; give your corrected fix as a diff;
   - `MISREADING`: the script or analysis does not model the binding text;
   - `ALREADY-HANDLED`: cite where;
   - `NO-DEFECT`.

## Output
Write ONLY `planning/review/R1-stats-reaudit.md`, plus scripts in `planning/review/R1-reaudit-sims/`.

Start the file with a summary table: item, verdict, one-line reason. Then give the detail per item.

Be adversarial toward the review and toward D-21/D-24 alike; a checked `NO-DEFECT` is a valid answer. Edit no other
file, delete nothing, never run cargo.
