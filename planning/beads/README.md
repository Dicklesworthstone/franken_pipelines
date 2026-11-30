# Beads: from the plan's §57 to polished work orders

The owner directed the conversion on 2026-11-28; Appendix H.11 records it. The beads live in `.beads/` at the
project root, with prefix `fpl`.
- **Changing beads.** Use only `br`.
- **Reading the graph.** Use `bv --robot-*`. Never run bare `bv`.
- **Git.** `br` never runs git. This project is not a git repository.

## Pipeline

| Step | Tool or brief | Output |
|---|---|---|
| Import §57 (BD-001..BD-263, 754 edges including rule 9) | `planning/tools/beads_import.py` | `BD_TO_BR.json`, `import_log.jsonl`, snapshot `issues-import` |
| Batch by WP group | `planning/tools/beads_batches.py` | `batches/B01..B10.md` |
| Enrich each bead into a self-contained 10-section work order | `ENRICH_BRIEF.md` | `enrich/Bnn/`, `enrich/Bnn-proposals.md`, snapshot `issues-enriched` |
| Polish rounds PR1..PRn | `POLISH_BRIEF.md` | `polish/PR<n>/Bnn/`, `Bnn-notes.md`, `Bnn-created.jsonl`, snapshot `issues-pr<n>` |
| Lead integration after each round (cross-batch edges, priorities, splits) | the lead | `polish/PR<n>/LEAD.md` |
| Quality gate | `planning/tools/beads_check.py` | `checks/check-<tag>.json` |
| Steady-state measure | `planning/tools/beads_diff.py diff <a> <b>` | printed summary, recorded in `polish/PR<n>/LEAD.md` |

## Round schedule

Workers alternate model families, and each worker gets a batch it did not write in the previous step, so it reads
with fresh eyes.

| Round | Families | Focus |
|---|---|---|
| Enrichment | Codex ×3 and Gemini (B01, B02, B03, B10); Claude ×6 (B04..B09) | Self-contained bodies; proposals only |
| PR1 | Claude, rotated batches | Apply proposals and checker fixes; standard polish; test beads |
| PR2 | Codex ×3 and Gemini, rotated | Cross-family polish |
| PR3 | Claude, rotated | Standard polish; whole-graph review with `bv` (insights, suggest, alerts, priority, plan) |
| PR4 and later | Alternating | Until steady state |

**Steady state** is two consecutive rounds that meet all three conditions:
- every batch verdict is `marginal` or `none`;
- `beads_diff` shows no new beads and no edges added, apart from lead fixes;
- the median text change is under 2%.

## Precedence

The plan, with the §0.8 binding files, is the ground truth for facts, numbers and ids. Beads govern how the work is
decomposed and tested. If a polish round finds a plan defect, it is recorded in that round's notes. The lead routes
it into the plan's next review round, as H.11 says, and never edits it silently into a bead alone.

## Round record

The snapshots behind these numbers are in `snapshots/`. They stay local: at about 7 MB each they are git-ignored,
and `beads_diff.py snapshot <tag>` recreates one from the live graph. `beads_diff.py` measures each round against
the previous snapshot.

| Round | Families (batches) | Beads | Edges added and removed | Median text change | Changed over 10% | Words | Batch verdicts |
|---|---|---|---|---|---|---|---|
| Import | — | 263 | 754 total | — | — | 48.7k | — |
| Enrichment | Codex, Gemini, Claude (Codex finished four stopped Claude batches) | 263 | +0 / −0 | (rewrite) | 263 | ≈400k | — |
| PR1 | Claude (B01–04, B09, B10), Codex (B05, B07, B08), Gemini (B06) | 328 (+65) | +463 / −0; the lead added +12 | 60% | 185 | 828k | all 10 material |
| Round 6 | Plan round fed by PR1: 188 defects, 55 M, 115 R, 18 N | — | — | — | — | — | — |
| PR2 | Codex (B01–04, B06, B08–10), Gemini (B05, B07); Claude was out of quota until Dec 5 | 355 (+27) | +175 / −0 | 6.9% | 88 | 938k | all 10 material, mostly from carrying round-6 actions |

B08's PR1 and PR2 were both done by Codex, so PR3 routes B08 to a different family.
| Round 7 | Plan round fed by PR2: 36 defects, 12 M, 5 R, 19 N; rulings L7-01 to L7-05 | — | — | — | — | — | — |
| PR3 | Codex (B01–05, B07, B09, B10; fresh sessions), Gemini (B06, B08, and a read-only whole-graph review) | 357 (+2, both required by round 7's rulings) | +17 / −0 | 0.0% (mean 0.9%) | 3 | 953k | all 10 self-reported material; 103 beads changed, almost all small corrections |

Codex reached 3% of its weekly quota at the end of PR3. Claude agents became available again on 2026-11-29 and do PR3's
lead integration and PR4, a cross-model round, since Claude last polished these beads in PR1.
| Round 8 | Plan round fed by PR3: 18 defects, 5 M, 1 R, 12 N; rulings L8-01 to L8-07 (L8-07 brought the registry to 272 codes) | — | — | — | — | — | — |
| PR4 | Claude (B01–B08; B09 resumed after a quota stop), Gemini (B10; B09 stopped at Gemini's quota before any edit) | 358 (+1) | +68 / −0 | 1.9% (mean 2.4%) | 6 | 997k | all 10 material. This cross-model round found real correctness defects (known answers, gate classes, statistics wording, closure staging) and about 100 plan defects |

Gemini reached its quota on 2026-11-29; it resets in about four days. PR4's lead integration and later rounds run on
Claude, in fresh sessions per batch.
| Round 9 | Plan round fed by PR4: 82 defects, 31 M, 21 R in 11 groups, 30 N; rulings L9-01 to L9-07 | — | — | — | — | — | — |
| PR5 (targeted) | Five Claude workers, stopped early to save tokens (34 beads edited), then one agent applying the round-9 bead actions: 59 applied, 25 already applied, 5 declined | 361 (+3) | +27 / −0 | 0.0% | 0 | — | not a full review round; 109 beads changed. The lead then applied a read-only B04 review to 14 beads |
| PR6 | Codex (all 10, fresh session per batch; agy hit its quota after two minutes and its three batches moved to Codex) | 362 (+1) | +15 / −1 (the lead removed one redundant edge) | 0.6% (mean 1.4%) | 2 | — | all 10 material: precision, thresholds, gate classes, test and log contracts |
| Round 10 | Plan round fed by PR6: 51 defects, 25 M, 8 R, 18 N; rulings L10-01 to L10-11, which allocate six stage keys | — | — | — | — | — | — |

After PR5, polishing paused at the owner's request to save tokens. It resumed with PR6 on Codex. Steady state is not met: PR4 and PR6, the last full rounds, were material in all ten batches.
