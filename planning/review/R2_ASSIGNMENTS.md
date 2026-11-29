# Review round 2: assignments

Read `REVIEW_BRIEF.md` first; the exact prompt and the ground rules are unchanged. Line numbers refer to
`/Users/jemanuel/projects/franken_pipelines/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md`. That is now 18,690 lines,
reassembled on 2026-11-28 after round 1.

Everyone also reads:
- Part 0 (lines 99–395), especially the new §0.8 "Binding sources and precedence";
- `planning/PLAN_SPINE.md` §D and its status block;
- `planning/PLAN_SPINE_D_B7_FINAL.md`;
- `planning/PLAN_SPINE_D_R1_STATS.md`, the round-1 statistics amendments AM-01 to AM-14, which amend the FINAL
  clauses they name;
- Appendix H (lines 17911–18448), the round-1 fold-in. It covers what was accepted, rejected and deferred, and
  which lead rulings were withdrawn.

## What round 2 is for

Round 1 changed the plan structurally. The lesson from B7 and from round 1's statistics chain is that fixes
introduce defects: in B7, 13 of 16 highs came from the previous round's fixes. So weight your review towards:
1. **Defects that round 1's integration introduced.** These include:
   - text that now contradicts another Part or a binding source;
   - a new mechanism that does not work as written;
   - a pointer to a section that no longer says what is claimed.

   The per-Part record is in `planning/review/R1-dispositions-*.md` and `planning/review/R1-sync-report.md`. Items
   marked `somewhat` say what was left out. Say so if what was left out mattered.
2. **Structural gaps that remain** for the owner's goal: agents running an entire pipeline company end to end,
   making more money over the long term.
3. **Cut/merge**, where it is still worthwhile.

A checked "no change needed" is a valid answer and is valuable here. Do not repeat a round-1 item that was
integrated as proposed.

## Assignments

Each family reviews Parts it did not review in round 1.

| Reviewer | Where | Read in full | Lens |
|---|---|---|---|
| `cod1` | ntm `franken_pipelines--review` pane 0 | Part VII (14168–15328), Part VIII (15329–16812), Appendices (16813–18690) | The verification doctrine and the new acceptance classes (§51.10); the gate register against its owning sections; risks and OPENs; delivery sequencing; the 233-bead DAG and the seven gates that have no bead (OPEN-DLV-12); whether M0–M2 can actually close |
| `cod2` | pane 1 | Part I (396–1150), Part IV (9694–11296) except §33's statistics | Thesis, bets, WorkflowCards WF-01..09 (§5.3) and the North-Star scenarios; the gym's doctrine, episodes, ensembles, observation/action/authority, null arms, custody and the reality lane, as an agent-training and evaluation environment |
| `cod3-stats` | pane 2 | `planning/PLAN_SPINE_D_R1_STATS.md` in full; Part IV §29–§37 statistics; the §52.3 gym gates; Appendix E.12–E.13; Appendix K.5–K.6 | **Statistics lane, round 2.** Claude's third-family audit wrote most of the final amendment text, so you are not its author. Check AM-01..14 as new claims. Is each valid, powered and non-gameable? Does it compose with the others and with the unamended FINAL text? Are the recomputed worked examples right? **Simulation first:** every defect claim and every proposed fix ships with a numpy-only script in `planning/review/R2-cod3-sims/`, with its command and printed result. A Gemini re-audit follows. Give your verdict on whether D-21/D-24 are now converging |
| `agy1` | pane 3 | Part II (1151–2489), Part V (11297–12957) | The authority core and the agent surface: planes, effects, the release transaction, walls and labels, the Claim/LegalFact split, the §44.3 verb registry (now with `workflow`, `company agenda show` and `effect list --awaiting-release`), MCP/TUI parity, Trench anchors, crash boundaries and the performance budgets |
| `cc1` | Claude subagent | Part III §11–§19 (2490–6343) | Physics and commercial: Alignment, Assay, Linepack, Prover, Hub, Firm, Gasday, Batch and Tariff, including RecoveryLink (§19.7.3), the scheduling fixes and the tracker fix |
| `cc2` | Claude subagent | Part III §20–§28 (6344–9693), Part VI (12958–14167) | Storage, integrity, risk, control room, emissions, accounting, decisions, capital and filings; the public-data lane, licences, EBB posture and harvest |

The output goes to `planning/review/R2-<reviewer>.md` only. The usual size is 10–30 ranked changes; fewer is
fine if the Parts are sound. Quote original lines exactly, and check each quote with grep before writing it.
