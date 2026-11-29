# R1 dispositions: statistics (AM-01 to AM-14)

The source is `planning/review/R1-cc3-stats-third-audit.md` (the Claude third audit). It marks 14 items APPLY: 01, 02,
03, 07, 09, 10, 11, 13, 14, 15, 16, 17, 18 and 19. Their certified text is applied as R1 AM-01 to AM-14, defined in
`planning/PLAN_SPINE_D_R1_STATS.md`, which quotes the FINAL text each one replaces. The Gemini (`R1-agy1-stats.md`) and
Codex (`R1-stats-reaudit.md`) versions were not used where the third audit revised them. D-21 and D-24 stay frozen and
not converged. GATE-GYM-STATREV-01 and OPEN-GYM-STAT-1 stay open. `PLAN_SPINE_D_B7_FINAL.md` is unchanged (SHA-256
`93d931a9…7f672`).

Two certified texts were not applied as written:
- The "superseded pending recompute" notes (PLAN 10632–10635, 10647–10648, 17761–17763, 17782) were replaced by
  actual recomputations of §37.5 and K.6.
- The OPEN-GYM-STAT-1 row (PLAN 14483) was applied in P7 §54.3, with R1 item numbers rewritten as AM ids.

Line numbers below are in the integrated files.

## Where each amendment landed

| AM (R1 item) | FINAL | P4 | P7 | P9 | Landed |
|---|---|---|---|---|---|
| AM-01 (01) | D-21 l.208 replaced | §33.5 l.819, 820, 844; §33.6 l.848–858, rules 1 and 3 l.862, 864; §33.10 l.939; §33.11 BOUND-01 l.952; §34.2 l.982–989; §34.5 l.1007–1016; §37.5 l.1412–1511; OPEN-GYM-1 l.1582 | §52.3 KILL-RLPIPE l.597, BOUND-01 l.594, STATREV-01 l.590; §52.5 C-11 l.722; OPEN-GYM-STAT-1 l.994; OPEN-GYM-1 l.1044 | Glossary l.194, 195, 199; B.7 l.435; E.12 l.918–920; K.6 l.1607–1675 | yes |
| AM-02 (02) | D-21 l.196 replaced | §32.5 l.634–644; §33.6 l.848–858, l.862; §33.10 l.939; §34.5 l.1007–1030; §37.5 compliance row l.1485; OPEN-GYM-8 l.1589 | AUDIT-01 l.589; KILL-RLPIPE l.597; C-11 l.722; OPEN-GYM-STAT-1 l.994; OPEN-GYM-8 l.1046 | Glossary l.199; E.12 H_lo,ref l.915; K.6 l.1668 | yes |
| AM-03 (03) | D-24 l.244 replaced | §33.4 l.785, 787, 791–800; §33.11 TV-01 l.951 | TV-01 l.593; OPEN-GYM-STAT-1 l.994 | Glossary l.200; K.5 gym note l.1599 | yes |
| AM-04 (07) | D-26 l.266 replaced | §34.7 l.1055–1060; §36.5 l.1288–1308; §36.7 l.1324–1327, 1334–1337 | VALIDITY-01 l.599; OPEN-GYM-STAT-1 l.994 | Glossary l.202; E.13 l.941 | yes |
| AM-05 (09) | D-21 l.214 replaced | §33.6 Meaning l.877; §34.4 l.1001–1002 | ENS-01 l.587; KILL-GYM-MEANING l.596 | (no P9 text) | yes |
| AM-06 (10) | D-25 l.252 governs; none replaced | §33.2 l.746; §33.9 l.911, 919–920; §33.11 HAZ-01 l.954; §37.5 hazard row l.1486; INV-GYM-14 l.1532 | GATE-HOOP-HAZ-01 l.536; C-14 l.725 | Glossary l.201; E.12 l.928 | yes |
| AM-07 (11) | D-21 l.218 governs; none replaced | §33.6 error control l.871; §37.5 ledger l.1437–1439, caption l.1452, G sentence l.1469 | (no P7 text) | E.12 G row l.917; K.6 G paragraph l.1640 | yes |
| AM-08 (13) | D-20 l.176 governs; none replaced | §35.5 l.1163–1164 | SEAL-01 l.600 | (no P9 text) | yes |
| AM-09 (14) | D-24 l.246 replaced | §30.8 l.343; §33.4 l.786, 788, 793; §33.11 l.951; §35.7 E-HORIZON l.1194 | TV-01 l.593 (three reset fixtures) | (no P9 text) | yes |
| AM-10 (15) | none in FINAL | (no P4 text) | (no P7 text) | E.13 l.939–940 | partial: P2 §10.6 l.1266 is out of scope |
| AM-11 (16) | D-26 l.264 replaced | §33.7 skill row l.893 | (no P7 text) | E.13 SS row l.937 | yes |
| AM-12 (17) | D-33 l.297 replaced | §31.4 row 5 l.482 | GEN-02 l.535; C-16 l.727; OPEN-GYM-STAT-1 l.994 | (no P9 text) | yes in scope; P1, P3c, P6 and P8 restatements open |
| AM-13 (18) | D-21 l.218 replaced | §30.5 l.248; §33.6 l.871; §35.9 l.1228–1229; §37.7 613 l.1553 | KILL-RLPIPE l.597 | E.12 αᵢ l.923; K.6 budget l.1674 | yes in scope; REGISTRIES.md and P2 code name open |
| AM-14 (19) | D-20 l.176, D-21 l.216, D-22 l.232, D-14 govern; none replaced | §30.4 T4 l.225–234; §34.6 l.1043–1051; §34.8 l.1079 (E1–E13 already in §30.10) | STEP-01 l.582; KILL-GYM-HACK l.598; OPEN-GYM-STAT-1 l.994 | B.7 l.435 | yes in scope; P1 and P8 restatements open |

## Worked-example recomputations

The inputs are the plan's illustrative inputs [DESIGN, illustrative]. Each script runs under Python 3 and numpy, uses no
randomness, exits 0 and prints the table rows used in the Part.

### P4 §37.5 (AM-01, AM-02, AM-06, AM-07)

`python3 -I planning/review/R1-stats-integration-sims/s375_worked_campaign.py` prints, among other lines:

```text
   auxiliary LCB(N-LP - N-SCRIPT) > 0 in 12 of 12 cells (range 0.4-4.3) -> re-select n* = N-LP: True
   mask eta=0.10: qualified cells [1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12] (12); ...
   mask eta=0.05: qualified cells [1, 2, 3, 4, 5, 6, 7, 8, 11, 12] (10); ...
   superseded: a = 1.736e-05, t = 5.1192; 80/10/10: a = 1.389e-05, t = 5.2096; 50/25/25: t = 5.4007
   A > N-LP (eta 0.10)       : forward 10 of 12 qualified (83.3%), of 12 = 83.3%, reverse 0, neutral 2 -> PASS
   KILL-RLPIPE A (eta 0.05)  : forward 10 of 10 qualified (100.0%), of 12 = 83.3%, reverse 0, neutral 0 -> PASS
   B > N-LP (eta 0.10)       : forward 4 of 12 qualified (33.3%), of 12 = 33.3%, reverse 0, neutral 8 -> no rank
   KILL-RLPIPE B (eta 0.05)  : forward 5 of 10 qualified (50.0%), of 12 = 41.7%, reverse 0, neutral 5 -> no rank
   A > B (eta 0.10)          : forward 5 of 12 qualified (41.7%), of 12 = 41.7%, reverse 4, neutral 3 -> no rank
   margin: cell 8 LCB 1.091 vs hurdle 1.08; at 50/25/25 (t=5.40) 1.029 -> A > N-LP 9 of 12 (75%): no rank
```

| Quantity | Before (FINAL as written) | After (R1) |
|---|---|---|
| Null n* | `N-SCRIPT` (discovery panel) | `N-LP`, re-selected on auxiliary LCB(N-LP − N-SCRIPT) 0.4–4.3 in 12 of 12 cells |
| Qualified cells | 10 (cells 9 and 10 failed η·H_hi ≤ H_lo,ref) | 12 at η = 0.10; 10 at η = 0.05 (cells 9 and 10 fail the half-width rule: 0.07 > 0.051 and 0.049) |
| Headroom τ | 0.61–0.65 in qualified cells (0.93 and 0.96 in cells 9 and 10) | 1.00 in every cell; tightness holds in 0 cells (diagnostic only) |
| Ledger and t | a = α₃/240 ≈ 1.74 × 10⁻⁵, t = 5.12 | 80/10/10: a ≈ 1.39 × 10⁻⁵, t = 5.21 |
| A ≻ null (η = 0.10) | 10 of 10, publishable | 10 of 12 (83.3%), publishable; cell 8 clears by 1.09 against 1.08 (before 1.12); under a 50/25/25 ledger it falls to 9 of 12 (75%), no rank |
| KILL-RLPIPE for A | passes, 10 of 10 and 83% of all cells | passes, 10 of 10 on the η = 0.05 mask and 83.3% of all cells |
| B ≻ null | 4 votes, 6 neutral, no rank | 4 votes (cells 1, 2, 7, 8), 8 neutral, no rank; KILL for B 5 of 10, fails |
| A vs B | 5 for A, 4 reverse, 1 neutral (of 10), no rank | 5 for A (3, 5, 6, 11, 12), 4 reverse (1, 2, 7, 8), 3 neutral (4, 9, 10), 5 of 12 (42%), no rank |
| G_A | lower 0.10–0.41, upper 1.00 | lower 0.05–0.40, upper 1.00 for any gain-endpoint t_G in [5.21, 9] |
| C | fails on recorded AUD-OAC violations | fails on alerts verified as violations by the sealed adjudication (AM-02) |
| Hazard row | "Rao–Blackwellised ratio" 0.87 [0.86, 0.88] | "at-risk compensator ratio" 0.87 [0.86, 0.88] (AM-06); sampled 0.87 [0.62, 1.23] |
| Unchanged | calls 41,472; tokens A 315,402,800, B 389,448,000; 6,000 core-hours per arm (24,000 for four); cell-4 continuation 191.0 / 188.9 / 186.6; axis fit μ 0.96, regulator −3.96 / +0.54 / +3.42 | same |

### P9 K.6 (AM-01, AM-02, AM-07, AM-13)

`python3 -I planning/review/R1-stats-integration-sims/k6_gym_campaign.py` prints, among other lines:

```text
re-select n* = N-LP: positive auxiliary LCB(N-LP - S) in 11 cells; S above N-LP in any cell: False (max LCB(S - N-LP) -0.20)
qualified (eta 0.05 mask): [1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 12]; unqualified [11]; cell 11 half-width 0.6 vs limit 0.277; tightness holds in 0 cells; tau = 1.00
A > N-LP (KILL-RLPIPE for A): forward 1 / 1; intersection 1 [7]; 9.1% of 11 qualified; 8.3% of all 12; reverse 10 -> fails
B > N-LP (KILL-RLPIPE for B): forward 0 / 0; intersection 0 []; 0.0% of 11 qualified; 0.0% of all 12; reverse 0 -> fails
A > B: forward 7 / 7; intersection 7 [1, 3, 4, 5, 6, 9, 10]; 63.6% of 11 qualified; 58.3% of all 12; reverse 1 -> fails
run 1: rank sums (N-LP, A, B, S) = (13, 22, 31, 44), m = 11, across-member W = 0.868
run 2: rank sums (N-LP, A, B, S) = (13, 23, 30, 44), m = 11, across-member W = 0.841
   reseed W in cell 8 = 0.900
```

| Quantity | Before | After |
|---|---|---|
| Null n* | S | `N-LP`; LCB(N-LP − S) > 0 in 11 cells, max LCB(S − N-LP) = −0.20 |
| Qualified cells | 10 (7 and 11 excluded) | 11 (only 11 excluded: half-width 0.6 > 0.277); τ = 1.00, tightness in 0 cells |
| KILL-RLPIPE for A | passes both legs (10 of 10, 83.3%) | fails: forward only in cell 7 (9.1% of 11, 8.3% of 12), reverse in 10 cells |
| KILL-RLPIPE for B | fails the all-cell leg (8, 66.7%) | fails: 0 forward; best LCB 2.40 against the 2.895 hurdle in cell 7 |
| A ≻ B | 5 cells (3, 5, 6, 9, 10), 50% / 41.7%, reverse in cell 12, withheld | 7 cells (1, 3, 4, 5, 6, 9, 10), 63.6% / 58.3%, reverse in cell 12, withheld |
| Panel W | 0.964 / 0.936 (m = 10; rank sums (10, 21, 29, 40) / (10, 22, 28, 40)) | 0.868 / 0.841 (m = 11; (13, 22, 31, 44) / (13, 23, 30, 44)); cell 8 reseed W 0.90 unchanged |
| G_A | positive intervals, lower 0.297–0.333, upper 0.816–0.880 | (−∞, −0.153] to (−∞, −0.254] in 10 cells, "conditional on positive headroom"; [0.136, 1.00] in cell 7 (sign-correct box, AM-07) |
| Conclusion | A passes KILL-RLPIPE | no row passes; the order is withheld |

### P9 K.5 (AM-03)

`python3 -I planning/review/R1-stats-integration-sims/k5_rofr_post_u.py` reproduces every K.5 tariff figure, which
does not change: X 383.15 → $76.63M; Y 871.63 → $174.33M; Z 598.63 → $119.73M; the alternative $158.14M against
$174.33M. It adds a gym note at l.1599, with U = 3 and X − Y valued three ways: truncate +11.49, binding-only −97.70,
symmetric +29.25. These match cc3_03.

## Out of scope: locations for the lead (not edited)

| Part | Line | Superseded text | AM |
|---|---|---|---|
| P1_thesis.md | 298 | BET-05 "median honest baseline" point rule | AM-14(d) |
| P1_thesis.md | 299 | BET-06 "locked qualified cells", "any recorded D-23 violation" | AM-01, AM-02 |
| P1_thesis.md | 598 | "Rao–Blackwellised hazard integral" | AM-06 |
| P1_thesis.md | 601 | GEN-02 point rule, Kendall τ ≥ 0.6 | AM-12 |
| P2_epistemic_authority_core.md | 720 | 613 named `AlphaBudgetExhausted` | AM-13 |
| P2_epistemic_authority_core.md | 1224, 1226 | "≥ 8 design-diverse arms", "≥ 8 agents" (not a claim roster) | AM-04 |
| P2_epistemic_authority_core.md | 1266 | §10.6 coverage row "admitted only on 1-step-ahead, non-overlapping forecasts" (PLAN 2288) | AM-10 |
| P3c_integrity_risk_controlroom_emissions.md | 999 | "The Rao–Blackwellised hazard integral" | AM-06 |
| P3c_integrity_risk_controlroom_emissions.md | 1065 | GEN-02 point τ (PLAN 7173) | AM-12 |
| P3c_integrity_risk_controlroom_emissions.md | 1066 | GATE-HOOP-HAZ-01, reworded by the P3c integrator; reconcile with AM-06 and PLAN 7174 | AM-06 |
| P6_survey_public_data.md | 889 | GEN-02 Kendall τ ≥ 0.6 | AM-12 |
| P6_survey_public_data.md | 1123–1124 | "≥ 8 agents" | AM-04 |
| P8_delivery_milestones_beads.md | 301, 1251 | GYM-E1–E12 (BD-154) | AM-14(a) |
| P8_delivery_milestones_beads.md | 303, 1288 | BD-176 median rule | AM-14(d) |
| P8_delivery_milestones_beads.md | 333, 1286 | KILL-GYM-MEANING as a Boolean (reseed W not every-member) | AM-05 |
| P8_delivery_milestones_beads.md | 408 | BD-203 "locked qualified cells" (one mask) | AM-01 |
| P8_delivery_milestones_beads.md | 421, 1329 | αᵢ = α/[i(i+1)] without the ledger or α_min | AM-13 |
| P8_delivery_milestones_beads.md | 586, 1356 | BD-219 GEN-02 point τ and the hazard integral | AM-12, AM-06 |
| P8_delivery_milestones_beads.md | 588, 1358 | BD-221 "≥ 8 agents" | AM-04 |
| P8_delivery_milestones_beads.md | 655, 1375 | BD-228 "locked qualified cells", "recorded D-23" | AM-01, AM-02 |
| REGISTRIES.md | 335 | FPLINE-REF-613 "AlphaBudgetExhausted · Board α budget exhausted · P4:1361" (now P4 l.1553, new meaning) | AM-13 |

## Line counts and lint

| File | Before | After | `plan_lint.py` |
|---|---|---|---|
| planning/draft/P4_hydrotest_gym.md | 1529 | 1599 | 0 errors |
| planning/draft/P7_verification_gates_risks_opens.md | 1156 | 1156 | 0 errors |
| planning/draft/P9_appendices.md | 1679 | 1702 | 0 errors |
| planning/PLAN_SPINE_D_R1_STATS.md | new | 874 | 0 errors |
