# Review round 4: assignments

Read `REVIEW_BRIEF.md` first. The exact prompt and ground rules are unchanged. Line numbers refer to
`/Users/jemanuel/projects/franken_pipelines/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md` as it was reassembled after
round 3, at 19,544 lines.

Everyone also reads:
- Part 0 (lines 99–405), especially §0.8;
- `planning/PLAN_SPINE.md` §D and its status block;
- `planning/PLAN_SPINE_D_B7_FINAL.md`;
- the two statistics amendment files, `planning/PLAN_SPINE_D_R1_STATS.md` and `planning/PLAN_SPINE_D_R2_STATS.md`;
- Appendix H (lines 18584–18917), especially H.8.

## What round 4 is for

Round 3 was integrated partly within one model family (H.8). Codex integrated Codex's own items in P1, P2, P4, P5 and
P6, and it agreed with 82% of them, against 54% in round 2. Each Part in round 4 is therefore reviewed by the family
that did **not** integrate it in round 3. Weight your review towards:

1. **Defects introduced by round 3's integration.** Check each change you meet. Does it work as written? Does it
   agree with every other copy? Does it respect the binding sources? Is the owning section the only full statement?
   The record is in `planning/review/R3-dispositions-*.md` and `planning/review/R3-sync-report.md`.
2. **The operability chain round 3 added** (R3-cod1). The agenda → trigger → `workflow run` → continuation →
   release docket chain, and the committing actions bound to dated decisions. Can an agent actually drive each step
   from the CLI and MCP output alone?
3. **Whether the plan has reached steady state.** Are your findings structural (the design is wrong or missing) or
   marginal (wording, a pointer, a count)? Label every item `structural` or `marginal`.

A checked "no change needed" is a valid and valuable answer. Statistics rules are out of scope: D-21..D-26, D-33 and
AM-01..AM-35, as stated anywhere. They belong to the Claude statistics lane from 2026-12-04.

## Assignments

| Reviewer | Where | Read in full | Lens |
|---|---|---|---|
| `agy1` | ntm `franken_pipelines--review` pane 3 | Part I (406–1210), Part II (1211–2646), Part IV non-statistics (10048–11739), Part V (11740–13517), Part VI (13518–14746) | Cross-family review of round 3's same-family integration, plus items 1–3 above |
| `cod1` | pane 0 | Part VII (14747–15939), Part VIII (15940–17482) | Cross-family review of Gemini's round-3 integration of the gate register and beads, plus items 1 and 3; also whether every M0–M2 gate can actually close |
| `cod2` | pane 1 | The whole plan, sampled (see below) | **Planning-workflow validation loop.** This review proposes changes, but its main product is the four checks. |

**The `cod2` validation loop.**
1. **Self-containment.** Pick the 10 most obscure beads in §57: the ones with the fewest words of context, or the
   most cross-references. For each, decide whether a fresh implementing agent could implement it from the plan
   alone. If not, say what is missing.
2. **Dependencies.** Run `python3 -I planning/review/R1-sync-sims/dag_check.py planning/draft/P8_delivery_milestones_beads.md`,
   then look for orphan beads (no consumer and no milestone acceptance).
3. **Justification.** Sample 8 architectural decisions at random. Each must have a paragraph of why.
4. **Steady state.** Diff `planning/draft/.assembly-r2/` against `planning/draft/.assembly-r3/`, Part by Part.
   Classify the round-3 diff as structural or marginal, and give a verdict on whether the non-statistics plan has
   reached steady state.

Write `cod2`'s check results at the top of its file, then any ranked changes.

Write your output only to `planning/review/R4-<reviewer>.md`. The usual size is 5–25 ranked changes, and fewer is
fine. Quote original lines exactly, and grep each quote before writing it.
