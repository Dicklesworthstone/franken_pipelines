# Round 5 statistics-audit integration

You integrate Gemini's audit of the round-5 statistics amendments. All paths are under
`/Users/jemanuel/projects/franken_pipelines`.

## The chain so far

- **The external review.** A GPT-family model wrote `planning/review/R5-ext1.md`. The owner instructed that all of
  it be reflected (`planning/review/R5_LEAD_DECISIONS.md`).
- **Claude integrated it.** Claude wrote the statistics amendments AM-36..AM-45, AM-48 and AM-49 in
  `planning/PLAN_SPINE_D_R5_EXT.md`, and applied them in the Parts: P2, P3c, P4, P7 and P9. Its scripts are in
  `planning/review/R5-sims/`.
- **Gemini audited those 12 amendments** (`planning/review/R5-stats-audit.md`, scripts in
  `planning/review/R5-stats-audit-sims/`):
  - **8 defects:** AM-36, AM-38, AM-41, AM-42, AM-43, AM-44, AM-48 and AM-49. Each comes with exact replacement text
    and a script.
  - **3 confirmed-with-nits:** AM-37, AM-39 and AM-45.
  - **1 confirmed:** AM-40.
- **A Codex sync pass** has made every Part consistent with the pre-audit AM text
  (`planning/review/R5-sync-report.md`).

You are Codex. You wrote none of the round-5 statistics text, and you are a different family from the auditor.
Your job is cross-family verification of Gemini's revisions. It is not advocacy for the original amendments.

## Decision rule, per audited AM

| Audit verdict | What you do |
|---|---|
| `defect` | Run Gemini's counter-simulation and confirm the defect. Probe Gemini's replacement text for the failure it could create: edge cases, ties, discrete and mixed laws, multiplicity, rounding, and interaction with the other AMs. Apply the replacement if it holds; you may make a minimal correction you prove by script. If you show by script that the replacement itself is defective and cannot be minimally fixed, do not apply it and do not keep the defective original. Mark the AM `LEAD-R6`, with your evidence, and make the plan text state the rule as unresolved and gated. |
| `confirmed-with-nits` | Apply the nits, which are copy fixes in the owning Parts. |
| `confirmed` | No change. Record it. |

The audit's sequencing note asks for AM-42 and AM-43 first, because they specify M0/M2 code. This round applies
all of them.

## Outputs

1. **`planning/PLAN_SPINE_D_R5_EXT.md`.** Edit, in place, only the AM sections you change (AM-36..AM-49). For each
   one:
   - keep its number;
   - replace its "Replacement" text;
   - add an "Audit chain" paragraph: Gemini's verdict, your verification, the script paths and their printed
     output.
   - Update the index table's subject column only if the subject changed.
   - Do not edit `PLAN_SPINE_D_B7_FINAL.md`, R1_STATS, R2_STATS or `planning/PLAN_SPINE.md`.
2. **Plan text.** Apply each revised AM in its owning sections, and update every copy. Grep all
   `planning/draft/P*.md` by text, because line numbers moved in round 5. The likely owners are:
   - P4 §29.5, §32.5, §33.6–§33.7, §34.6, §34.8 and §35.3–§35.5;
   - P2 §10.2 and §10.6;
   - P3c §21.12, §22.6, §23.5 and §23.12;
   - P7 §52.3 KILL-GYM-HACK, GATE-HOOP-LDS-01, GATE-CORE-13/-16/-19 and KA-CORE-04/-05;
   - P9 E.12–E.13 and K.5–K.6.

   Leave Appendix H alone; it is lead-only.
3. **Worked examples.** Rerun `planning/review/R1-stats-integration-sims/*.py` and
   `planning/review/R2-stats-integration-sims/*.py` with `python3 -I`. They must still pass. If a revised AM changes
   a computed or classified result in §37.5, K.5 or K.6 (AM-38 reclassifies §37.5's A ≻ N-LP, for example), update
   the plan text to match.
4. **`planning/review/R5-dispositions-stats.md`.** One row per audited AM, with these columns:
   - AM;
   - audit verdict;
   - your decision (`applied`, `applied-with-correction`, `nits-applied`, `no-change` or `LEAD-R6`);
   - your script evidence;
   - where it was applied, by § and Part.

   Then add the list of every copy changed.
5. **Lint.** `python3 planning/tools/plan_lint.py planning/draft/P*.md` must report 0 errors.

## Rules

- **Write only:**
  - `planning/PLAN_SPINE_D_R5_EXT.md`;
  - `planning/draft/P*.md`;
  - `planning/review/R5-dispositions-stats.md`;
  - new files under `planning/review/R5-stats-integration-sims/`.
- **Scripts.** Use numpy only, run with `python3 -I`. Save each printed output beside its script as a `.out` file.
- **Do not:**
  - delete anything;
  - run cargo.
- **Reply.** When done, reply in one line:
  `DONE R5-stats-integrate <applied> <corrected> <nits> <LEAD-R6>`.
