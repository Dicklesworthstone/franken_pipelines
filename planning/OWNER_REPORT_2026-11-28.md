# franken_pipelines: owner report (2026-11-28)

## What exists

- **The plan.** `COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md`, at the project root: 24,249 lines in Part 0, Parts
  I–VIII and Appendices A–K. It is assembled from `planning/draft/P*.md` by `planning/tools/assemble_plan.py` and
  checked by `planning/tools/plan_lint.py`, which reports 0 errors.
- **What it plans.** It is a bottom-up simulator and gym for agents running a US/Canadian oil and gas pipeline
  company end to end. It is built on asupersync, fsqlite and the franken suite, with franken_mining as the worked
  example. frankensim stays out of M0–M2 (FINAL D-12). Free public data from FERC, CER, PHMSA, EIA and eCFR are in
  Part VI and Appendix D.
- **Binding sources, in precedence order (§0.8):**
  1. `planning/PLAN_SPINE_D_R5_EXT.md` (AM-36..51), for the clauses it names; then
     `planning/PLAN_SPINE_D_R2_STATS.md` (AM-15..35);
  2. `planning/PLAN_SPINE_D_R1_STATS.md` (AM-01..14);
  3. `planning/PLAN_SPINE_D_B7_FINAL.md`, which is never edited;
  4. the ADRs;
  5. `planning/PLAN_SPINE.md` §D.

  Their SHA-256 hashes are pinned in §0.8.
- **The review record.** It is in `planning/review/` and summarised in Appendix H.

## Review rounds (planning-workflow, the exact prompts)

| Round | Reviewers (families) | Items | Integration | Sync fixes |
|---|---|---|---|---|
| 1 | Codex ×3, Claude ×2, and Gemini on statistics | 174 | 10 Claude integrators, plus a three-family statistics chain | 123 |
| 2 | Codex ×3 (one on statistics), Gemini, Claude ×2 | 110 | 6 Claude integrators. Statistics went Codex → Gemini (parts A and B) → Codex | 132 |
| 3 | Gemini, Codex ×3, including a 12-month operability walk | 73 | Codex and Gemini, partly within one family | 119 |
| 4 | Gemini, Codex ×2, including the validation loop | 39 | Codex and Gemini, cross-family | 66 |
| 5 | The owner's external deep review (GPT-family): 77 findings and 8 programs | 85 | 10 Claude integrators. Statistics: a Gemini audit (8 of 12 defects), then Codex verification | 237 |

## Honest status

1. **The plan is not at steady state.** Round 4's validation loop (`planning/review/R4-cod2.md`) found:
   - round 3's diff was structural in 11 of 13 Parts;
   - most of round 4's findings were structural;
   - 5 of the 10 most obscure beads were not implementable from the plan alone. Round 4 applied the fixes for those.

   Under the planning-workflow skill, more rounds are needed before beads conversion.
2. **The statistics rules (D-21/D-24) are frozen and not converged.** Every round finds real defects, and most of
   each round's defects came from the previous round's fixes: 54–75% from round 1's amendments, and 16 of 22 round-2
   fixes needed revision.
   - My recommendation, recorded in H.7, is to stop re-deriving these rules in prose. Pursue convergence through
     BD-202, the executable full rule calibrated by simulation, and have the review audit that code.
   - Until then no gym rank or G interval is published (GATE-GYM-STATREV-01, OPEN-GYM-STAT-1).
3. **Usage limits shaped rounds 3 and 4.** Claude subagents hit the weekly limit, which resets 2026-12-04. Round 3
   was therefore integrated partly within one family; H.8 records this, and round 4 re-reviewed it from the other
   family. The round-3 statistics lane has to be a family that wrote no round-2 statistics text, which means Claude.
   It is owed before M2.

## Round 5 in brief

- **Coverage.** Every finding is reflected: 287 Part rows agree, 27 are narrowed and none are rejected. The binding
  corrections are AM-36..AM-51.
- **Corrections.**
  - The 2006 FERC order permits basis-linked negotiated rates (AM-50).
  - The energy equation no longer depends on the elevation datum.
  - The period close separates physical, title and tracker balances.
  - Calibration transport and support mapping are defined per operation.
  - Reporting audits read the admissible record.
  - Ratebase has its own release receipt.
- **New capability.** Programs X-01..X-08 have their own lanes (§55.12), and no M0–M2 acceptance changed.
- **Errors the integrators caught.**
  - Two plan errors that earlier rounds had missed: a Rust panic exits 101, and equal per-unit flow does not
    give equal surge margin.
  - One wrong example in the review: P-02's 1,440 psi case is a rupture.
- **Statistics.** Gemini found defects in 8 of the 12 round-5 statistics amendments, and Codex fixed all 8. The
  statistics track is still not converged, and GATE-GYM-STATREV-01 stays open.

## Bead conversion and round 6 (2026-11-29)

- **Beads.** All 263 plan rows are now beads in `.beads/`, with prefix `fpl`. Use `br ready --json` and
  `bv --robot-plan`. Each bead is a self-contained work order: background, design, binding constraints, acceptance,
  unit, property, golden, e2e and negative tests with structured logs, and risks.
- **PR1 polishing** added 65 test, oracle and missing-owner beads, and 463 edges. That gives 328 beads, all passing
  the quality checker, with no cycles and the firewalls intact.
- **Defects.** Converting to beads surfaced 188 plan defects that earlier rounds had missed. They were mostly
  deliverables with no owner and milestone mismatches. 55 were fixed mechanically and 115 were ruled on (round 6,
  `planning/review/R6_LEAD_DECISIONS.md`). No statistics rule changed, and no owner decision was taken for you.
- **Still to do.** Further polishing rounds (PR2 onward) until the beads reach steady state
  (`planning/beads/README.md`).
- **Housekeeping.** A worker accidentally left 15 small debug files in the project root, named `009`, `165` and so
  on. They have not been deleted; that needs your command.

## Decisions only you can make (each runs on its default meanwhile)

- **Licence rider, question (b).** May agents from a Restricted-Party family build and test derived code? Decide
  before BD-001. The rider is in `frankensim/LICENSE` L12–62, and the same text is in asupersync, frankensqlite,
  franken_accounting and franken_mining. The plan does not interpret it (NONGOAL-012).
  - The M0 substrate, asupersync and fsqlite, carries the same rider. So removing frankensim code from M0
    (L2-01: crates.io `blake3` and a rider-free `det`) does not remove the question.
  - The BD-001 roster records your decision (L2-02).
- **The other owner-only items:**
  - OPEN-NAMING-PUBLIC: whether real pipelines are named;
  - OPEN-EBB-HARVEST: EBB collection. The default is no collection, probes included;
  - OPEN-DATA-KEY: whether the plan may use a FERC key under your identity;
  - OPEN-RB-ADOPTION: the first external reader;
  - OPEN-SOC-AI: Standards of Conduct for agents;
  - OPEN-HYD-6: the GasLib terms.
- **The DRIFT-CHECK skill patches L-1..L-3.** They are still awaiting your OK.

## Errors I made and corrected

- **Round 1.** Each of these relaxed or misread binding text, and each was withdrawn:
  - "OPEN-HYD-6 blocks M3";
  - the KA-RB-05 threshold;
  - an absolute EOS tolerance near zero;
  - an EBB "bounded forward probe";
  - an over-broad ruling on frankensim at M0–M2 (cod1-01).
- **Round 1, Appendix H.** H.2 overstated the reporting checks ("penalty amounts") and gave a stale WF range. H.7
  corrects both.
- **Round 3, Appendix H.** H.8's planned-round note said round 3 "did not restructure the plan". The validation
  loop showed round 3 changed executable contracts in 11 of 13 Parts. H.9 corrects it (R4-cod2-10).
- **Process.** I overwrote `R1_ROUTING.md` once with a check run. It was restored from a snapshot.

## Files awaiting your permission to delete (RULE 1; nothing was deleted)

- **Round-1 check bundles:** 14 `planning/review/R1_bundle_*_check.md`.
- **Spine and lint backups:**
  - `planning/PLAN_SPINE_D_B7.md.bak`;
  - `planning/PLAN_SPINE.md.pre-r1`;
  - `planning/tools/plan_lint.py.pre-remapall`, `.pre-registerrule` and `.pre-r2`.
- **Brief backup:** `planning/review/INTEGRATE_BRIEF.r1.md`.
- **Assembly snapshots:** `planning/draft/.assembly/`, `.assembly-r1/`, `.assembly-r2/`, `.assembly-r3/` and `.assembly-r4/`. These
  are useful for diffs, so I recommend keeping them until steady state.
- **Unreviewed scratch:** `planning/review/R2-cc-stats-sims/`, the partial scripts from the cut-off Claude audit.
- **`/tmp/x`.** I did not create it. It was modified 2026-11-28 16:25 by another agent.

## Next steps

1. **From 2026-12-04, round 5 with Claude reviewers.** In order:
   - Part III, which Codex integrated in round 3;
   - the Parts round 4 integrated;
   - the round-3 statistics lane on AM-15..35, in composition, together with the LEAD-R3 tail rule and R4-agy1-12
     (an AM-30 commitment split).

   Gemini agreed with all 33 of Codex's P7/P8 items in round 4, so Claude re-reviews P7 and P8 as well (H.10).
2. **Further rounds until a round's diff is marginal.** Then run the validation loop again.
3. **Then beads conversion with `br`** (beads-workflow), keeping the dependency graph intact. It currently has 263
   beads and 754 edges, with no cycles and BD-001 as the only root. You directed this conversion on 2026-11-28.
