# Review round 3: assignments

Read `REVIEW_BRIEF.md` first; the exact prompt and the ground rules are unchanged. Line numbers refer to
`/Users/jemanuel/projects/franken_pipelines/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md` as reassembled after round 2
(19,198 lines).

Everyone also reads:
- Part 0 (lines 99–403), especially §0.8, the binding sources and their precedence;
- `planning/PLAN_SPINE.md` §D and its status block;
- `planning/PLAN_SPINE_D_B7_FINAL.md`;
- `planning/PLAN_SPINE_D_R1_STATS.md` (AM-01 to AM-14);
- `planning/PLAN_SPINE_D_R2_STATS.md` (AM-15 onward);
- Appendix H (lines 18302–18574), especially H.7, the round-2 record.

## What round 3 is for

1. **Defects introduced by round 2's fixes.** Round 2 found that about 70% of the statistics defects came from round
   1's own amendments. Outside statistics, round 2 changed:
   - workflows;
   - the wall-crossing effects;
   - the key grammar;
   - the MCP clusters;
   - the valve and fuel physics;
   - firm floors;
   - RecoveryLink;
   - billing records;
   - the capital program's floor constraint;
   - reporting obligations;
   - gym commit semantics;
   - acceptance classes;
   - milestone evidence snapshots;
   - the bead graph.

   Check each change you meet. Does it work as written? Does it agree with every other copy? Does it still respect
   the binding sources?

   The per-Part record of round 2 is in:
   - `planning/review/R2-dispositions-*.md`;
   - `planning/review/R2-sync-report.md`;
   - `planning/review/R2-dispositions-stats.md`.
2. **An end-to-end operability walk.** Take one gym company and one Shadow deployment through twelve months: every
   WorkflowCard WF-01 to WF-10, the agenda, and the release docket. At each step, name the exact verb, record,
   effect, gate and refusal. Report the first point where an agent cannot proceed, or cannot tell why. That is the
   owner's goal (agents running the whole company, making more money over the long term) tested directly.
3. **Cut/merge** where it is still worthwhile.

A checked "no change needed" is a valid and valuable answer. Do not repeat an item that round 1 or round 2
integrated as proposed.

## Assignments

Claude subagents are unavailable until 2026-12-04 (usage limit). Round 3's non-statistics review therefore runs on
Codex and Gemini, and the round-3 statistics lane waits for Claude: Codex wrote the round-2 statistics review and
its integration, and Gemini wrote the revised fixes, so neither may audit that text.

| Reviewer | Where | Read in full | Lens |
|---|---|---|---|
| `agy1` | ntm `franken_pipelines--review` pane 3 | Part III §11–§28 (lines 2566–9866) | The physics, commercial, integrity, accounting, capital and filings chapters. Gemini has not reviewed these. Verify regulatory and engineering FACTs against primary sources. |
| `cod1` | pane 0 | Part I (404–1185), Part V §44 (12890–13146), Part VIII (15676–17200) | The end-to-end operability walk (item 2 above), as an agent would actually drive the CLI and MCP. |
| `cod2` | pane 2 | Part II (1186–2565), Part IV non-statistics (9867–11560), Part VI (13286–14496) | The authority core against the gym and the public-data lane. Round 2's wall-crossing effects, key grammar, commit-once world step, seed/replay sealing, and the EBB/licence posture. |
| `cod3` | pane 1 | Part VII (14497–15675), Appendices (17201–19198) except H | Gate register against owning sections after round 2; acceptance classes; risks and OPENs; Appendix E/K non-statistics formulas against the Parts. |
| `cc-stats` | Claude subagent, from 2026-12-04 | `PLAN_SPINE_D_R2_STATS.md`, `PLAN_SPINE_D_R1_STATS.md`, Part IV statistics, §52.3 gym gates, E.12–E.13, K.5–K.6 | **Statistics lane, round 3.** Simulation first, as in round 2. A Gemini or Codex re-audit follows, on items whose fix text that family did not write. |

Write your output only to `planning/review/R3-<reviewer>.md`. The usual size is 10–30 ranked changes, and fewer is
fine. Quote original lines exactly, and grep each quote before writing it.
