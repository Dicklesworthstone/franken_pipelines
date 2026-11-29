# Round 2 statistics integration

You integrate the round-2 statistics fixes. All paths are under `/Users/jemanuel/projects/franken_pipelines`.

## The chain so far

- **Codex reviewed:** `planning/review/R2-cod3-stats.md`, 17 items, with scripts in `planning/review/R2-cod3-sims/`.
- **Gemini re-audited:**
  - part A, `planning/review/R2-stats-reaudit.md`: 16 confirmed defects and 1 MISREADING; 10 of the 16 fixes
    revised;
  - part B, `planning/review/R2-stats-reaudit-b.md`: 6 held-back items, R2-cod2-07/-08/-09/-18/-19 and R2-cod1-17.

  Counter-simulations are in `planning/review/R2-reaudit-sims/`.
- **The Claude third-family audit was cut off** by a usage limit before it produced findings. Its partial scripts are
  in `planning/review/R2-cc-stats-sims/`. Treat them as unreviewed scratch.

You are Codex: the same family as the reviewer, and a different one from the re-auditor. Your job is therefore
cross-family verification of Gemini's revisions, not advocacy for the original fixes.

## Decision rule, per item

| Re-audit verdict | What you do |
|---|---|
| `CONFIRMED` | Apply the reviewer's fix as written. Two families agree. |
| `CONFIRMED-DEFECT/REVISE-FIX` | Run the re-audit's counter-simulation, then probe the revised fix for the failure it could create. Apply the revised fix if it holds. If you show by script that the revision is defective, do not apply it, and do not reinstate the original: mark it `LEAD-R3` with your script and result. A fix needing a third version goes to round 3, because nobody would have audited your version. |
| `MISREADING`, `NO-DEFECT` or `ALREADY-HANDLED` | Do not apply. Record the reason. |
| `NOT-STATISTICAL` (part B) | Apply as ordinary plan text, if it is sound. |

## Outputs

1. **`planning/PLAN_SPINE_D_R2_STATS.md`.** Give it the same structure as `planning/PLAN_SPINE_D_R1_STATS.md`.
   - **The header** says three things:
     - it amends only the FINAL and AM-nn clauses it names;
     - for those clauses it takes precedence over R1_STATS;
     - D-21 and D-24 stay frozen and not converged, so a round-3 statistics review is required before M2 under
       GATE-GYM-STATREV-01.
   - **An index table.**
   - **Then AM-15, AM-16 and so on,** one per applied item. Each gives the clause amended, the exact replacement
     text, the rationale, the script evidence (command and printed output), the verdict chain and where it lands,
     by § and Part.
   - **Constraints.** Do not edit PLAN_SPINE_D_R1_STATS.md or FINAL.
2. **Plan text.** Apply each AM-nn in its owning sections:
   - P4 (`planning/draft/P4_hydrotest_gym.md`);
   - P7 §52.3 (`planning/draft/P7_verification_gates_risks_opens.md`);
   - P9 Appendix E.12–E.13 and K.5–K.6 (`planning/draft/P9_appendices.md`);
   - P2 §10.6 and P5 §43.6 where the re-audit says those sections own the rule;
   - P8 bead rows only where an item names them.

   Grep every Part for other statements of each rule you change, and fix them all, or point them to the AM-nn.
   Other integrators have already edited these drafts in round 2. Their records are in
   `planning/review/R2-dispositions-*.md` and `planning/review/R2-sync-report.md`. Search by text, not line.
3. **Worked examples.** Copy `planning/review/R1-stats-integration-sims/*.py` to
   `planning/review/R2-stats-integration-sims/`, model the applied amendments, run each script with `python3 -I`,
   and make §37.5, K.5 and K.6 match the new output exactly.
4. **`planning/review/R2-dispositions-stats.md`.** One row per item, giving:
   - item;
   - re-audit verdict;
   - your decision;
   - AM id;
   - where it was applied;
   - the script.

   Then list the LEAD-R3 items, and finally a convergence note: the counts, the fix-induced rate, and what round 3
   must audit.
5. **`planning/PLAN_SPINE.md`.** Add one status paragraph: "Review round 2 statistics amendments" (AM-15…), with the
   file name, beside the round-1 paragraph. It records that D-21 and D-24 remain frozen and not converged.

## Rules

- **Lint.** Lint the whole set to 0 errors: `python3 planning/tools/plan_lint.py planning/draft/P*.md`. Also lint
  `planning/PLAN_SPINE_D_R2_STATS.md`.
- **Don't:** delete anything, run cargo, or edit FINAL or R1_STATS.
