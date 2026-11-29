# Round 5 amendment fragments: P8 (G10)

Integrator: G10, the round-5 integrator for P7 (§51–§54) and P8 (§55–§57). Under L5-02 a fragment is written only
where a P8-primary item cannot be applied without contradicting binding text. Binding text here means
`planning/PLAN_SPINE_D_B7_FINAL.md`, `planning/PLAN_SPINE_D_R1_STATS.md`, `planning/PLAN_SPINE_D_R2_STATS.md`, an ADR,
`planning/PLAN_SPINE.md` §D and the round 1–4 lead rulings (§0.8 precedence). All greps below were run on 2026-11-28.

**No fragment is written for P8.** P8 is primary for A-06 under `R5_ROUTING.md` (the P5 integrator records the same
routing in `R5-dispositions-P5.md`) and carries the delivery side of C-20 and of the programs (L5-06). None of them
contradicts a binding clause:

| Item | Binding clause checked | Result |
|---|---|---|
| A-06 BD-023's truncation instruction | A grep of the four binding files for `truncat` finds four matches, and none is about the authority log. FINAL D-21 (line 222): "A run requiring truncation, omitted calls, an unfinished repeat or spending above the cap cannot qualify a rank". R1 lines 168 and 180: a "truncate" value-estimator column. R2 line 572: an episode horizon's "truncation rule". R2 line 711: "truncation at U gives +$11.49M". The single-writer decision, PLAN_SPINE §D D-29, says nothing on repair | No conflict. The superseded text is plan text only: P8 BD-023's acceptance in the round-4 draft, "verification truncates to the last verified record". P5 §39.11 F2 owns the three dispositions. BD-023 now cites them, and its verifier never mutates the source. C-38 in P7 §52.5 records the conflict. |
| C-20 independent Ratebase release closure (P8 side) | FINAL D-12, M0 bullet (line 85), verbatim: "Acceptance requires both KA-RB-01 replays, KA-RB-02, KA-RB-03, KA-RB-04 and the blocking D-11 mutation gate on M0-ingested inputs." FINAL D-12 (line 66): "This program's M0–M2 acceptance has no dependency on frankensim integration, FA integration, an EBB operational archive or confidential operator data." FINAL D-30 (line 284): "By M1, produce an internal money-only outbox/adapter from approved domain workpapers. An early adapter is optional behind the D-12 firewall." PLAN_SPINE §D D-30 (line 509), "From M0 a money-only shadow executor of the FA outbox runs", is superseded: FINAL's supersession index lists D-30 | No conflict. FINAL names no FA check in M0 acceptance and makes the adapter optional before M1. Moving BD-090 (KA-FA-01, -02, -04) from BD-107's closure to BD-184's applies FINAL, and so does adding BD-240 (GATE-RB-05) with a closure free of Ledger, shadow-executor, FA and gym beads. This relocates the checks to M1. It does not weaken M0: the shadow executor is still built in M0 and reported there if built, and FINAL's M0 list is unchanged. |
| Programs X-01 to X-08, E-17, E-18, E-19, P-23, P-24 (delivery side) | FINAL D-12's M0–M6 bullets and the firewall sentence above; FINAL D-12 (line 68): "No M0–M5 acceptance waits on an owner decision." A grep of the four binding files for `program lane`, `frontier` and `post-M6` finds no match | No conflict. Every program bead is in WP-31 and outside every GATE-DLV closure (§55.12; `planning/review/R5-sims/P7/closure_checks.py`). No milestone bullet in FINAL D-12 gains or loses a condition. Hydrogen, CO₂, operator-hosted packs and rare-event severity each have their own gate and bead (BD-259, BD-260, BD-251, BD-253). |

**Grep evidence for the copies that were changed.** BD-023's old acceptance appeared only in P8. `R5-dispositions-P5.md`
quotes it from P8 line 1031 of the round-4 draft. P7's C-38 quotes it as the conflict. After the edit, a grep of P7
and P8 for `truncat` finds no log-repair instruction. The remaining matches are P8 line 457 (D-21's token
truncation), P7 lines 151, 782 and 790 (truncated raw objects, a truncated EBB response and an interval-censored
panel), P7 line 881 (C-38 itself) and the D-21 token-envelope rows (P7 lines 971, 1042 and 1132).

**Checks.**
- `python3 -I planning/review/R1-sync-sims/dag_check.py planning/draft/P8_delivery_milestones_beads.md`: 260 beads;
  688 row edges, 745 with rule 9's 57 import edges; Kahn consumes 260 of 260 with and without rule 9; no cycles; the
  only root is BD-001; the longest chain is 44; BD-107's depth is 22. The closures of BD-107 (104), BD-184 (181) and
  BD-204 (203) contain no WP-06, WP-18 or WP-28 bead, no BD-056, BD-067 or BD-170 and no M3+ bead. Saved as
  `planning/review/R5-sims/P7/dag_check_P8.out`.
- `python3 -I planning/review/R5-sims/P7/closure_checks.py planning/draft/P8_delivery_milestones_beads.md`: BD-240's
  closure has 68 beads and no BD-090, BD-142 or WP-17/18/19 bead. BD-090 is outside BD-107 and inside BD-184. None of
  the 17 WP-31 beads is in any GATE-DLV closure.
- `python3 -I planning/review/R5-sims/P7/package_graph.py planning/draft/P8_delivery_milestones_beads.md`: 58
  (package, milestone) slices and 165 cross-package edges (WP-30 excluded); acyclic; no slice depends on WP-31.
- `python3 planning/tools/plan_lint.py planning/draft/P8_delivery_milestones_beads.md`: 0 errors.
