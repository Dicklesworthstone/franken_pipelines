# Round 1 cross-Part sync pass

Every Part has been integrated separately, so the copies of one rule can now disagree. This pass makes them agree,
without adding features or reopening decisions.

## The sources of truth, in precedence order (§0.8)

1. `planning/PLAN_SPINE_D_R1_STATS.md`, for the FINAL clauses it names.
2. `planning/PLAN_SPINE_D_B7_FINAL.md`.
3. `planning/PLAN_SPINE.md` §D.
4. The owning section in the Parts. This is where a gate, code, verb or OPEN is defined.
5. The registers:
   - §52.3 gates (P7);
   - §54 OPENs (P7);
   - §7.6 codes (P2);
   - §44.3 verbs (P5);
   - §42 crates (P5);
   - Appendix A glossary (P9).

## Checks

1. **Gates.** For every GATE-/KILL-/KA-/INT- id, compare the owning section's statement with its §52.3 register row
   and with every Part VIII bead or milestone row that states its pass rule. The owning section governs unless a
   higher source says otherwise. Fix the register row and the P8 restatements, so that thresholds, fixtures,
   milestone and acceptance class agree.

   The integrators flagged these known drifts:
   - P3a vs P7: GATE-PHYS-VER, KA-HYD-*, the card gates and KA-FLU-01.
   - P3d vs P7/P8: seven gate rows (see `R1-dispositions-P3d.md`).
   - P3c vs P7: the §22 floor and KILL-HOOP-1, the §23.9 reporting gates and the §22.13 hazard gate.
   - P6 vs P7: the gate rows named in `R1-dispositions-P6.md`.
2. **Lead rulings that must hold everywhere.** Grep for each of these and fix any copy that disagrees:
   - **GasLib.** OPEN-HYD-6 gates the GasLib cases only, and M3 does not wait on it.
   - **EOS.** FINAL D-18 requires relative error ≤ 1×10⁻⁸ at every published nonzero point, with exact zeros
     checked explicitly. There is no absolute pass criterion.
   - **EBB.** The posture is no collection, probes included, until OPEN-EBB-HARVEST is approved.
   - **The 1 July 2027 ceiling forecast.** It is registered by 2027-05-01 (18 CFR 341.2(b), D-26).
   - **`question run` and `workflow run`.** They stop at the first `prepare` or `record` step and never run
     `admin`.
   - **Verb words.** These come from the closed §44.3 list:
     - `company agenda show`;
     - `effect list --awaiting-release`;
     - `survey roster register`;
     - `workflow list|show|run`.
   - **Superseded editions.** 206 is the code for superseded-edition use. 404 means a stale instrument, record or
     point value.
   - **KA-RB-05.** It is the historical row replay, with an official row-oracle fallback. ≥ 95% within $1 is
     GATE-TRF-COS.
3. **Registry requests.** Collect every "Registry requests" section in `planning/review/R1-dispositions-*.md`.
   For each new id, check that it collides with no existing id and that it has a register row: §52.3, §54, §7.6,
   §44.3, the S3 prefix table in `planning/PLAN_SPINE.md`, or Appendix A. Add any row that is missing. Where two
   Parts proposed different numbers for the same thing, keep one and point the other to it.
4. **The bead DAG.** After the P8 changes, rerun the acyclicity check. Use a stdlib Python script that parses
   §57's bead table and edge list. Report the beads, edges, cycles, roots and the longest chain.

## Rules

- **Edit.** Edit only the Part files under `planning/draft/` and write the report
  `planning/review/R1-sync-report.md`. The report has one row per fix: id, files and lines, before → after, and the
  source of truth.
- **Scope.** No new features. Never edit PLAN_SPINE_D_B7_FINAL.md or PLAN_SPINE_D_R1_STATS.md. Delete nothing.
  Never run cargo.
- **Lint.** Lint the whole set to 0 errors: `python3 planning/tools/plan_lint.py planning/draft/P*.md`.

## Statistics amendments still to propagate

From the statistics integrator's report. These places outside P4, P7 and P9 still restate pre-amendment D-21 to D-26
or D-33 text. Make each one agree with `planning/PLAN_SPINE_D_R1_STATS.md`, or replace it with a pointer to
§30.5 or to the AM-nn it concerns:
- P1:298, 299, 598, 601;
- P2:720, 1224, 1226, 1266 (P2 §10.6 belongs to AM-10);
- P3c:999, 1065, 1066 (§22.13 hazard: reconcile with AM-10, the at-risk compensator);
- P6:889, 1123–1124;
- P8:301/1251, 303/1288, 333/1286, 408, 421/1329, 586/1356, 588/1358, 655/1375;
- `planning/draft/REGISTRIES.md:335`, where 613 is still named AlphaBudgetExhausted. Match §7.6 and AM-18.

The line numbers are from the integrator's run; find the text by searching. Also:
- **GATE-CEO-PLAY-01** (R1-cc2-11, lead-accepted) has no §52.3 register row. Add one from P4's owning text.
- **The T3 headroom floor.** AM-01 makes the headroom-τ tightness diagnostic uninformative against the strongest
  null, so T3 needs its own registered floor. Make sure an OPEN id for it exists in §54. Propose one under
  "Registry requests" in your report if none exists.
