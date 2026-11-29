# Round 2 cross-Part sync pass

All 12 Part integrators have finished. Each applied only its own side of a cross-Part item and listed what other
Parts need. This pass applies those lists so that every copy of a rule agrees. It adds no features and reopens no
decisions. All paths are under `/Users/jemanuel/projects/franken_pipelines`.

## The sources of truth, in precedence order (§0.8 of `planning/draft/P0_document_control.md`)

1. `planning/PLAN_SPINE_D_R1_STATS.md`, for the clauses it names.
2. `planning/PLAN_SPINE_D_B7_FINAL.md`.
3. The ADRs, and the lead rulings in `planning/review/R2_LEAD_DECISIONS.md` (L2-01..L2-06),
   `planning/review/R1_LEAD_DECISIONS.md` and the round-1/round-2 entries of `planning/draft/ASSEMBLY_NOTES.md`.
4. `planning/PLAN_SPINE.md` §D.
5. The owning section in the Parts, where a gate, code, verb, OPEN or record is defined.
6. The registers:
   - §52.3 gates (P7);
   - §54 OPENs (P7);
   - §7.6 codes (P2);
   - §44.3 verbs (P5);
   - §42 crates (P5);
   - Appendix A glossary (P9).

## Work list

1. **Cross-Part notes.** Read the "Cross-Part notes" section of every `planning/review/R2-dispositions-*.md` file:
   P1, P2, P3a, P3b, P3c, P3d, P4, P5, P6 and P9. Apply each note to its target Part, after checking it against
   the owning section. Notes addressed to "the lead" or about Appendix H are not yours (L2-05); list them in the
   report. Some notes ask P7 or P8 for changes that the P7+P8 integrator may already have made. Check the current
   text first. The known open ones are:
   - **Acceptance class `cond:OPEN-EBB-HARVEST`.** GATE-DATA-05, KA-DATA-05 and KA-DATA-09 need it, and KA-DATA-05's
     input should read "30 days from an approved backfill" (P6).
   - **GATE-HOOP-GEN-01** should cite D-33 GEN-01, not D-25 (P3c, P6).
   - **BD-165** should poll every part in `reg_citations.toml` and fail GATE-REG-01 on an unpinned part (P6, P3c).
   - **BD-126 scope and acceptance** gain KA-TRF-01/02 and the `bil_`/`tup_` records (P3b).
   - **KA-HYD-05's test text** widens to cover compressor head, shaft power and LHV/HHV fuel (P3a).
   - **KA-CAPX-03** gains its fixture and its `infeasible{floor}` pass clause, and GATE-CAPX-01 becomes M4 (P3d).
   - **Bead homes** for the new OB reporting-clock rows (P3c).
   - **P9 Appendix E** valve and fuel figures should match P3a §13.7–§13.8.
   - **P3d §26.3's RecoveryLink copy** should match P3b §19.7.3 (P3b).
   - **The P5 rows** the P1, P2 and P4 notes ask for, such as the `workflow status` read and the `shp.<dep>` key
     forms.
2. **Registry requests.** Collect every "Registry requests" section in the same files. For each new id, check that
   it collides with no existing id and that it has a register row in the right register. That includes:
   - codes, verbs, gates and OPENs;
   - OB ids such as OB-NRC-48H, OB-INCIDENT-RPT, OB-INCIDENT-SUPP, OB-SRC-5WD and OB-SRC-MAOP-5CD;
   - record prefixes such as `bil_` and `tup_`;
   - KA-TRF-01/02;
   - the retirement of refusal code 381 (P2/P5), which becomes a tombstone in §7.6 and is never reused.

   Add any row that is missing. Where two Parts chose different ids for the same thing, keep one and point the other
   to it. Records go in P0 §0.3's prefix table. Also list the S3 or REGISTRIES rows the lead must add outside
   `planning/draft/P*.md`.
3. **The verb grammar.** Every verb that round 2 added or renamed must have a §44.3 row with its class, and its
   words must come from the closed verb list:
   - `workflow status`;
   - `tariff bill prepare`;
   - `tariff true-up prepare`;
   - any others.

   Check the noun and sub-noun forms against the §44.3 grammar. A new verb word needs an ADR. If one appears, flag
   it rather than adding it.
4. **Lead rulings, re-checked everywhere.** Grep all Parts for each of these and fix any copy that disagrees:
   - **L2-01.** M0–M2 have no frankensim code. Hashing is crates.io `blake3`, and det is a pinned `libm` or in-house
     code. OPEN-FSIM-LICENSE question (b) is decided before BD-001. No text claims M0 is free of the rider.
   - **L2-02.** No eligibility rule is stated in the plan.
   - **L2-03.** `igp_`, `abn_`, REFCLASS-GP-01, `aqc_` and `fpline-dealroom` are at M4. The Subpart W and EIA
     renderers are at M6.
   - **The round-1 rulings** in `planning/review/R1_SYNC_BRIEF.md` §Checks 2: GasLib, EOS relative-only, EBB no
     collection with probes included, the 2027-05-01 forecast, run stop semantics, 206/404 and KA-RB-05.
   - **The withdrawn stop rule** "stops before any `prepare` step" must appear nowhere.
   - **WorkflowCards** now run WF-01..WF-10. Fix any copy outside Appendix H that says WF-01..09.
5. **Counts and the DAG.**
   - Rerun `python3 -I planning/review/R1-sync-sims/dag_check.py`. Use
     `planning/review/R2-integration-sims/dag_check.py` instead if that copy exists.
   - Report the beads, edges, cycles, roots and longest chain, and make §57.6 match.
   - Recheck that the §52.6 register counts, the §42.3 crate first-ship counts and the §54 OPEN counts match their
     tables.

## Out of scope

- **Statistics text.** That means the D-21..D-26 and D-33 rules and any AM-nn text, as stated in P4, P7, P9
  (Appendix E.12–E.13, K.5–K.6), P2 §10.6 and P5 §43.6. Leave it alone: a separate statistics integration follows
  this pass. Do not touch any item marked LEAD-STATS.
- **Appendix H.** Leave it alone (L2-05).

## Rules

- **Edit.** Edit only `planning/draft/P*.md` files.
- **Report.** Write `planning/review/R2-sync-report.md` with:
  - one row per fix: id, file and lines, before → after, and source of truth;
  - the registry allocations;
  - the requests for the lead;
  - the DAG output;
  - anything you could not resolve.
- **Lint.** Lint the whole set to 0 errors: `python3 planning/tools/plan_lint.py planning/draft/P*.md`.
- **Do not:**
  - delete anything;
  - run cargo;
  - edit `PLAN_SPINE_D_B7_FINAL.md`, `PLAN_SPINE_D_R1_STATS.md` or `planning/PLAN_SPINE.md`.
