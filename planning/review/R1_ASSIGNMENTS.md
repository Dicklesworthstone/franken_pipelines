# Review round 1: assignments

Read `REVIEW_BRIEF.md` first. It holds the exact prompt and the ground rules. Line numbers refer to
`/Users/jemanuel/projects/franken_pipelines/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md` (17,860 lines, assembled
2026-11-28). Everyone also reads:
- Part 0, lines 98–372;
- `planning/PLAN_SPINE.md` §D;
- `planning/PLAN_SPINE_D_B7_FINAL.md`, the binding supersession of §D.

Quote original lines exactly in your `-` lines, so the integrator can find them. Your output goes in
`planning/review/R1-<reviewer>.md` and nowhere else.

| Reviewer | Where | Read in full | Lens: what a better plan would change here |
|---|---|---|---|
| `cod1` | ntm `franken_pipelines--review` pane 0 | Part I (373–1096), Part II (1097–2360), Part V (10797–12354) | Architecture and the agent surface: whether an AI agent can actually run a whole pipeline company end to end through this verb registry, envelope, authority planes, MCP/TUI and org/memo model; what is missing, over-built or mis-sequenced; crate boundaries; performance budgets |
| `cod2` | pane 1 | Part III §11–§19 (2361–6022) | The physical and commercial core (Alignment, Assay/frankensim materials, Linepack hydraulics, Prover measurement, Hub, Firm, Gasday, Batch, Tariff): correctness against US/Canadian practice, missing mechanisms that move money, the Ratebase wedge, and the sim fidelity ladder |
| `cod3` | pane 2 | Part III §20–§28 (6023–9265), Part VI (12355–13508) | Integrity, risk, control room, emissions, accounting through franken_accounting, decisions/VOI, capital and M&A, filings; and the public-data lane (FERC, PHMSA, EIA, CER, state sources): coverage gaps, licence traps, harvest robustness |
| `agy1-stats` | pane 3 | FINAL D-21 (lines 182–237) and D-24 (238 to the next `##`); Part IV (9266–10796); the gym gate rows of §52 (13844–14255); Appendix E (16897–17114) and Appendix K.6 (from 17638) | **The out-of-family statistics review** that HANDBACK "Live threads" requires before M2 (OPEN-GYM-STAT-1, BD-202). Test whether paired ΔV, interval-only G, the proved H_hi relaxation bound, the both-run cell-intersection rule, Panel W for ≥4 arms with all implied pairs passing, the conduct audit, the 0.5 Gtok budget and the D-24 terminal-value/obligation rules are valid, powered and non-gameable. **Simulation first:** every proposed fix ships with a small simulated counterexample search (Python, numpy only) that shows the defect and that the fix removes it. Put scripts in `planning/review/R1-agy1-sims/` and give each one's command and printed result in your file. A fix is a new claim: say how it could itself fail |
| `cc1` | Claude subagent | Part VII (13509–14682), Part VIII (14683–16163), Appendices (16164–17860) | Verification doctrine, gates, risks and opens; delivery sequencing; the 231-bead DAG; the first 90 days; self-containment (could a fresh implementer start from Part VIII alone?) |
| `cc2` | Claude subagent | The TOC (1–97), Part 0 and Part I in full, then every Part's opening section and summary tables; use grep for restatements | **Cut/merge and owner fit.** Where the plan says the same thing twice; which sections to merge or move to appendices, each with line counts; whether the 17.9k lines serve "agents manage entire pipeline companies end to end autonomously and unlock massive performance improvements", and which missing workflows would matter most |

Expected size: 15–40 ranked changes per reviewer. A checked "this section needs no change" is a valid line item.
Round 1 closes when all six files exist.
