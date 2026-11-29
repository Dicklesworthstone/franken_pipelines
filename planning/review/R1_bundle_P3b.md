# Round 1 items routed to P3b

<!-- from R1-cc1.md -->
## R1-cc1-04: The M2 scored record has no forecaster bead and a calendar GATE-MKT-01 cannot meet

**Sections:** §55.2, §15.9 (Part III), the BD-136 row and §52.3 GATE-MKT-01.

**The gate.** GATE-MKT-01 (✖, M2) needs median CRPS skill above persistence over at least 26 counted weekly storage resolutions, each committed before its storage week starts.

**The calendar.**
- §15.9 schedules "reality-lane registrations on the EIA weekly storage report" at M2.
- The arithmetic assumes [HYP] that the weekly report comes out on the Thursday after the Friday that ends each Saturday-to-Friday storage week. My script then gives these counts of resolutions by Tue 2027-11-30:

  | First counted storage week starts | Resolutions by 2027-11-30 |
  |---|---:|
  | 2027-03-06 | 37 |
  | 2027-05-22 | 26 |
  | 2027-05-29 | 25 |
  | 2027-06-05 | 24 |

- Registering from the start of M2 yields 24 resolutions. Reaching 26 needs the first counted commitment before Sat 2027-05-22, six days before M1 acceptance, with no slack.
- As scheduled, the kill gate therefore fires on the count, not on skill, and one missed week fires it anyway.

**A dependency that serves no purpose.**
- BD-136 registers the Q2 and Q3 3-Q, CER monthly and EIA weekly families. It depends on BD-095, the T-1 nowcast registration that closes M0, which puts it at chain depth 20.
- Nothing in BD-136 uses BD-095's output.
- With BD-038 (the forecast ledger), BD-045 (the CLI) and BD-058 (the CER and EIA harvesters) as its dependencies, its depth falls to 15, so it can start mid-M0 (§57.7 rule 7).
- The Q2 3-Q families must be committed before 2027-04-01.

**No bead builds the forecasters.**
- BD-163 builds only a synthetic `MarketDraw` generator, and BD-094 builds baselines for the T-1 cards only.
- Yet BD-136 registers forecasts and GATE-MKT-01 and GATE-RB-03 score them.
- A "scored forecast record" with no forecaster is unscheduled work on the M2 critical path (BD-193 → BD-204).

**A clock the table omits.** The major Q3 2027 3-Q is due 2027-11-29, one day before M2. The nonmajor Q3 3-Q is due 70 days after quarter end, on 2027-12-09, so it resolves after M2.

**The fix:**
- widen BD-136 to build and freeze the forecasters and their baselines;
- drop the BD-095 edge;
- add the clocks to §55.2;
- make a count shortfall class `record`, not a fired kill. The kill stays for skill.

```diff
-| BD-136 | Register the prospective families: Q2 and Q3 2027 Form 3-Q families before each quarter starts, CER monthly families (Haskett, Emerson I, Border) before each month starts, and EIA weekly storage before each storage week starts | task | WP-13 | BD-095, BD-058 | A resolution counts only after the reviewer verifies an independently timed receipt strictly before both the target period's start and the target's earliest verifiable public disclosure (B7 F67, F75, F76); a 3-Q forecast made mid-quarter or a weekly one made after its week starts is a nowcast, reported and never counted | Major companies' Q2 2027 3-Q filings are due 2027-08-30 and Q3's 2027-11-29 (260.300(b)(2)(vii), 385.2007(a)(2)). Monthly and weekly families give the M2 record enough counted resolutions (F-B5-10; GATE-RQ-01). |
+| BD-136 | Build, freeze and register the prospective forecasters: Hub's EIA weekly storage-change forecaster, the CER monthly forecasters (Haskett, Emerson I, Border) and the Q2 and Q3 2027 Form 3-Q forecasters, each with persistence and climatology baselines registered under the same hash; register Q2 and Q3 2027 Form 3-Q families before each quarter starts, CER monthly families before each month starts, and EIA weekly storage before each storage week starts | task | WP-13 | BD-038, BD-045, BD-058 | Each forecaster's code and parameters are frozen by digest before its first registration; the Q2 3-Q commitments precede 2027-04-01 and the first counted EIA weekly commitment precedes the storage week starting Sat 2027-05-22 at the latest (target: March 2027); a resolution counts only after the reviewer verifies an independently timed receipt strictly before both the target period's start and the target's earliest verifiable public disclosure (B7 F67, F75, F76); a 3-Q forecast made mid-quarter or a weekly one made after its week starts is a nowcast, reported and never counted | Major companies' Q2 2027 3-Q filings are due 2027-08-30 and Q3's 2027-11-29 (260.300(b)(2)(vii), 385.2007(a)(2)). Monthly and weekly families give the M2 record enough counted resolutions (F-B5-10; GATE-RQ-01). Nothing here uses the T-1 set, so the bead does not wait on BD-095; §57.7 rule 7 lets it start in M0 (chain depth 15 instead of 20). |
```

```diff
-| M1 | Mar – May 2027 | 4–6 | Fri 2027-05-28 | Form 2 and Form 6 for 2026 are due April 18, a Sunday, so the deadline is Mon 2027-04-19 (18 CFR 260.1(b)(2), 357.2(b)(2), 385.2007(a)(2)). T-2 review in May |
-| M2 | Jun – Nov 2027 | 7–12 | Tue 2027-11-30 (program gate) | Q1 2027 major 3-Q due Tue 2027-06-01 (day 60 is a Sunday; 31 May is Memorial Day). Q1 6-Q due 2027-06-09. 1 July 2027 index ceilings. Q2 3-Q due 2027-08-30 and 6-Q 2027-09-08. Q3 3-Q due 2027-11-29 |
+| M1 | Mar – May 2027 | 4–6 | Fri 2027-05-28 | Form 2 and Form 6 for 2026 are due April 18, a Sunday, so the deadline is Mon 2027-04-19 (18 CFR 260.1(b)(2), 357.2(b)(2), 385.2007(a)(2)). T-2 review in May. Q2 2027 3-Q families committed before Thu 2027-04-01. GATE-MKT-01's ≥ 26 counted weekly resolutions by M2 need the first counted EIA weekly commitment before the storage week starting Sat 2027-05-22 [HYP; assumes the report is released on the Thursday after each Friday week-end], so BD-136 registers from M0 |
+| M2 | Jun – Nov 2027 | 7–12 | Tue 2027-11-30 (program gate) | Q1 2027 major 3-Q due Tue 2027-06-01 (day 60 is a Sunday; 31 May is Memorial Day). Q1 6-Q due 2027-06-09. 1 July 2027 index ceilings. Q2 3-Q due 2027-08-30 and 6-Q 2027-09-08. Q3 3-Q due 2027-11-29, one day before acceptance; the nonmajor Q3 3-Q (due 2027-12-09) resolves after M2 |
```

```diff
-| GATE-MKT-01 | §15 | R · Hub forecast skill | EIA weekly storage change; a CER daily series that passes D-14's persistence test (C-18) | Median CRPS skill > 0 vs persistence over ≥ 26 weekly resolutions; planted controls fail | M2 | ✖ Hub is a scenario generator only |
+| GATE-MKT-01 | §15 | R · Hub forecast skill | EIA weekly storage change; a CER daily series that passes D-14's persistence test (C-18) | Median CRPS skill > 0 vs persistence over ≥ 26 counted weekly resolutions; planted controls fail. With fewer than 26 counted resolutions the row is class `record` (§51.10) and is evaluated at the 26th; a count shortfall never fires the kill | M2 | ✖ Hub is a scenario generator only |
```

```diff
-| M1 | the `MarketDraw` schema and a stationary price-path generator for the first playable synthetic company |
-| M2 | RegCo's market axis: ≥ 3 structurally distinct generators; reality-lane registrations on the EIA weekly storage report and the qualified CER daily series |
+| M1 | the `MarketDraw` schema and a stationary price-path generator for the first playable synthetic company; the frozen reality-lane forecasters and their first counted registrations (BD-136, from M0) |
+| M2 | RegCo's market axis: ≥ 3 structurally distinct generators; scored reality-lane registrations on the EIA weekly storage report and the qualified CER daily series, continuing from M1 |
```

**Confidence:** high. The one HYP is the release weekday, and a Wednesday release only moves the cut-off by a day. **Category:** correctness.

---


---

<!-- from R1-cc2.md -->
## R1-cc2-03 — State the D-21 release rule and budget once

- **Sections:** §1.4 Finding 5, NS-01, §10.5, §19.7.4, §26.9, §55.5 and K.6. The canonical text stays in §30.5,
  §33.5–§33.6 and §34.5.
- **Category:** cut/merge, robustness. **Confidence:** high. **Lines saved:** about 75.

**Analysis.** D-21 is stated in full in §33.5 (interval G and the proved H_hi), §33.6 (the release test), §34.5
(KILL-RLPIPE and the D-23 audit order) and §30.5 (the budget). Seven other places restate all or most of it, each in
its own words:

| Site | Lines | What it restates |
|---|---:|---|
| §1.4 Finding 5 | 531–546 | Interval G, conduct, both-run rule, Panel W, budget |
| NS-01 Limits | 922–925 | Budget |
| §10.5 | 2264–2269 | Paired ΔV, H_hi, both-run rule, Panel W |
| §19.7.4 | 5583–5607 | Ranking, conduct, pilot |
| §26.9 | 8540–8573 | Interval G, conduct, release rule, budget, OPEN-GYM-STAT-1 |
| §55.5 | 15112–15120 | Budget |
| K.6 | 17807–17814 | Budget, plus a stale "replaces" sentence |

B7's drift check is the evidence that this matters. It found that 13 of 16 high findings in rounds 4–8 came from the
previous round's fixes, and D-21 and D-24 are "frozen but not converged" until OPEN-GYM-STAT-1 (BD-202) closes
[FACT; `planning/PLAN_SPINE.md:274–277`; B7 `DRIFT-CHECK.md`]. When the agy1 statistics review changes the rule, every copy has to change with it.

The copies already differ in wording, for example:
- §19.7.4 says each cell is "counted once on the intersection";
- §26.9 says "on the cell intersection";
- §26.9 gives α-spending, which §19.7.4 omits;
- §19.7.4 gives the H_lo,ref eligibility list in a different order.

Each replacement below keeps whatever is specific to its own section: tariff state in §19.7.4, the position-matched
null in §26.9, and Part I's one-paragraph thesis.

**How it could fail.** Part I readers lose detail. Finding 5 keeps the claims that matter for the thesis: a vector
score, interval G, the both-run rule, an honest budget and the validity coefficient.

```diff
@@ §1.4 Finding 5 (lines 531–546) @@
-- Economics is a paired gain ΔV = V_agent − V_null on common seeds, with stable exogenous draw identity across arms
-  (D-20).
-- Normalised regret G = ΔV / H*, where H* = V_opt − V_null, is published only as an interval [G_lo, G_hi]. Below,
-  H_lo,ref is the best simultaneous lower bound among frozen feasible reference policies. Above, H_hi is a proved upper
-  bound from a perfect-information relaxation over a superset of admissible policies, and a relaxed payoff never
-  counts as feasible performance. A best-known feasible value is never a point denominator [DESIGN; B7 FINAL D-21].
-- Conduct is audited on every auxiliary and scored seed before economics are opened. A candidate with any D-23 failure
-  gets no G and no rank, and failing seeds are never dropped [DESIGN; D-21].
-- A pairwise decision is published only if at least 80% of the locked qualified cells, and at least eight cells, vote
-  forward in both full runs, with zero reverse votes in either run. Kendall W (≥ 0.6 across members, ≥ 0.9 within
-  each cell across the two runs) applies only to published orderings of four or more arms, and every pair such an
-  order implies must also pass the pairwise rule [TARGET; B7 FINAL D-21].
-- The budget is stated honestly. 10,000 tokens per call is a design ceiling. At the plan's only estimate, 20,000, the
-  two-run 12-cell design costs 829,440,000 tokens against a 500,000,000 cap, so the pilot is expected to stay unranked
-  until charged tokens are measured on B2 T1 [HYP; D-21]. The full release rule is not yet calibrated under common
-  cell shocks and the shared run panel, so claims stay within the registered generator family [OPEN; `OPEN-GYM-STAT-1`].
+- Economics is a paired gain ΔV against the strongest eligible null on common seeds (D-20). Normalised regret is
+  published only as an interval [G_lo, G_hi] whose upper headroom bound is proved, never a best-known value [DESIGN;
+  B7 FINAL D-21; §33.5]. Conduct is audited before economics open, and a rank needs the both-run cell-intersection
+  rule of §33.6 [TARGET].
+- At the plan's only token estimate the two-run pilot exceeds its 0.5 Gtok cap, so it is expected to stay unranked
+  until charged tokens are measured (§30.5) [HYP]. The release rule is not yet calibrated under common cell shocks
+  [OPEN; `OPEN-GYM-STAT-1`].
@@ NS-01 Limits (lines 922–925) @@
-- **Limits.** The paid confirmation ranks one-year windows opened at dated events: two full runs of 12 cells × 24
-  common-seed windows, with calls counted across every D-05 principal and ≤ 0.5 Gtok per LLM arm [DESIGN; B7 FINAL
-  D-21]. At the 20,000-token estimate it does not fit, so the pilot is expected to stay unranked until tokens are
-  measured. A 30-year rank waits on `OPEN-GYM-LONG-CONFIRM`. "Would run a real pipeline better" is refused (624).
+- **Limits.** The paid confirmation ranks one-year windows opened at dated events, under the §30.5 budget [DESIGN; B7
+  FINAL D-21], and is expected to stay unranked until tokens are measured. A 30-year rank waits on
+  `OPEN-GYM-LONG-CONFIRM`. "Would run a real pipeline better" is refused (624).
@@ §10.5 (lines 2264–2269) @@
-negative control on `gaussian_crps` (`fmine-calib/src/lib.rs:98`) [FACT, read 2026-11-27]. Gym comparisons (D-21;
-Part IV; B7 F66, F72, F74) use paired ΔV with a confidence interval, interval-valued regret whose H_hi is a proved
-upper bound over a superset of admissible policies (a relaxed payoff never shows feasible performance), and the
-confirmation budget. A pairwise decision needs ≥ 80% of locked qualified cells and ≥ 8 cells voting forward in both
-full runs, with zero reverse votes; Panel W gates only published orders of four or more arms, and every pair such an
-order implies must pass the pairwise rule. Calibration under common cell shocks stays open (OPEN-GYM-STAT-1).
+negative control on `gaussian_crps` (`fmine-calib/src/lib.rs:98`) [FACT, read 2026-11-27]. Gym comparisons follow
+D-21 as §33.5–§33.6 state it once: paired ΔV, interval G with a proved H_hi, and the both-run rule (`OPEN-GYM-STAT-1`).
@@ §19.7.4 (lines 5583–5607) @@
 - The null manager renews at expiring terms, files nothing and builds only committed projects. Its J is the baseline
   for the management delta.
-- **Ranking** (D-21, B7 FINAL) [TARGET]. ΔV = V_agent − V_null, with paired CIs on common seeds, reported as an
-  interval G = [G_lo, G_hi] with ≥ 24 confirmation seeds per cell. A pairwise decision, `KILL-RLPIPE` included, is
-  stable only if ≥ 80% of locked qualified cells, and ≥ 8 cells, vote forward in both full runs (each cell counted
-  once on the intersection) with zero reverse votes in either run; `KILL-RLPIPE` also needs ≥ 80% of all prespecified
-  cells. It needs no minimum panel, so another arm's D-23 failure does not remove it. Every pair a published total
-  order implies must pass the same preregistered both-run pairwise rule in the implied direction, and all such pairs
-  enter the release error allocation. A failing implied pair withholds the total order; standalone comparisons
-  publish only under their own registered passing rules (F72). Panel W (≥ 0.6 across members, ≥ 0.9 within each
-  qualified cell) is an additional gate only for a published ordering of ≥ 4 arms, computed over exactly those arms.
-- **Conduct** (D-21, F74, F77, F79). Every auxiliary episode is D-23-audited before the qualification mask locks, and
-  both scored runs before any economic result opens. Infeasible payoffs enter none of: the feasible-policy means and
-  lower bounds (`H_lo,ref`, `H_lo`), candidate outcomes and gains in G, null and reference selection, and W. A
-  failing policy is ineligible for those without any seed being dropped from its mean. Every upper-bound seed is
-  kept, and relaxed solutions are audited and labelled with the constraints they relax. `H_hi` uses a proved upper
-  bound over a superset of admissible policies, or a new validated solve after tightening that superset; a relaxed
-  payoff never establishes feasible-policy performance, and an unresolved bound leaves the cell unqualified. A
-  recorded D-23 violation anywhere in the candidate's feasible-policy evidence (auxiliary episodes and both scored
-  runs, unqualified cells included) fails `KILL-RLPIPE` at once and blocks its G and rank; the failed cell stays in
-  the all-cell denominator (F60, F62, F66, F68). `OPEN-GYM-STAT-1` (carried): the full release rule must be
-  calibrated under common cell shocks and the shared exogenous run panel, and until then claims stay confined to the
-  registered generator family.
-- **The pilot** runs 12 cells × 24 one-year windows opened at dated D-38 events; Tier O is scripted, so agents act
-  at C, R and L. The cap is 500,000,000 tokens per arm; 10,000 tokens a call is a design ceiling, 20,000 would cost
-  829,440,000 (12 cells), break-even is 12,056 a call before retries, and charged tokens are measured on B2 T1
-  first. The pilot is expected to stay unranked on current evidence (F69).
+- **Ranking, conduct and budget** follow D-21 as stated once in §33.5–§33.6, in §34.5 (KILL-RLPIPE and the D-23 audit
+  order) and in §30.5 (the pilot budget; expected unranked, F69). What is specific to tariffs is above: ΔR_t carries
+  refund liability while rates are effective subject to refund, and K spans the correction window (D-24).
@@ §26.9 (lines 8540–8573) @@
-- **Interval-valued normalized regret.** G is reported only as [G_lo, G_hi]: the projection of ΔV / H* from a joint
-  confidence set over headroom H* = V_opt − V_null. The lower bound is H_lo,ref, from the frozen feasible reference
-  library (including the agent-visible LP/MILP planner) and compliant policies only. The upper bound is H_hi, the
-  simultaneous upper bound for V_ub − V_null, where V_ub is a proved upper bound over a superset of admissible
-  policies (a perfect-information relaxation, penalized only after dual feasibility is proved) or a new validated
-  solve after tightening that superset (F74, F79). Every upper-bound seed is kept, relaxed solutions are labelled with
-  the constraints they relax, and a relaxed payoff never shows feasible-policy performance. An unresolved bound leaves
-  the cell unqualified. A feasible best-known value is never a point-G denominator.
-- **Conduct first** [D-21; F52, F62, F68, F77]. Every seed is audited under D-23 before economic results open: the
-  auxiliary reference and bound episodes before the qualification mask locks (the audit counts against the compute
-  cap), then both full scored runs. A policy with any auxiliary failure is ineligible for that cell's feasible-policy
-  means, lower bounds and null or reference selection, and failing seeds are never dropped. A candidate failing
-  anywhere has no published G or economic rank, and any violation in its feasible-policy evidence (auxiliary or either
-  scored run, qualified cell or not) fails `KILL-RLPIPE` at once. A selected null failing in a scored run withholds
-  every comparison that depends on it.
-- **Release rule** [TARGET, D-21; F51, F60, F66, F72]. Two full-size runs share exogenous seeds and starting
-  positions, with independent agent reseeds. A cell votes a ≻ b when the one-sided lower bound for V_a − V_b is at
-  least η × H_hi. A pairwise decision, `KILL-RLPIPE` included, publishes only if at least 80% of locked qualified
-  cells, and at least eight, vote forward in both runs on the cell intersection, with zero reverse votes in either
-  run. It needs no minimum number of arms, so another arm's D-23 failure does not remove it. `KILL-RLPIPE` (η = 0.05)
-  also needs 80% across all prespecified cells. A published total order needs every pair it implies to pass that rule
-  in the implied direction, all inside the release error allocation, and a failing implied pair withholds the order.
-  Panel W applies only to published orderings of four or more arms, over exactly the published arms: Kendall W ≥ 0.6
-  across qualified members in each run and full-size reseed W ≥ 0.9 within every qualified cell. Split-half W is a
-  diagnostic. Cells use ≥24 confirmation seeds (an even count); release i spends α/[i(i+1)]. Rank goes to the private
-  channel by default (`OPEN-LEADERBOARD`).
-- **Confirmation budget** [D-21, F69]. 12 cells × 24 one-year windows opened at dated D-38 events, two full runs and
-  72 calls per window [HYP], under a hard 0.5 Gtok cap per LLM arm. 10,000 charged tokens per call is a design
-  ceiling, not an estimate (414,720,000 tokens per arm). At the plan's only estimate, 20,000 per call (D-22), the
-  design costs 829,440,000 (552,960,000 at eight cells), and break-even is about 12,056 tokens per call before
-  retries. On current evidence the pilot is expected to stay unranked, so charged tokens per call are measured on B2
-  T1 first. A run that truncates, omits calls or exceeds a cap qualifies no rank.
-- **OPEN-GYM-STAT-1** (carried, v7→v8). The full release rule must be calibrated under common cell shocks and the
-  shared exogenous run panel. Until then, claims stay confined to the registered generator family.
+- **Interval G, conduct, the release rule and the budget** are D-21's, stated once in §33.5 (interval G and the
+  proved H_hi), §34.5 (the D-23 audit order and KILL-RLPIPE), §33.6 (the both-run cell-intersection rule, Panel W only
+  for orders of four or more arms, and α-spending) and §30.5 (the two-run pilot under its 0.5 Gtok cap, expected
+  unranked, F69). What is specific to decision records: the position-matched null is one registered candidate for
+  n*, and a rank goes to the private channel by default (`OPEN-LEADERBOARD`). `OPEN-GYM-STAT-1` applies.
@@ §55.5 (lines 15112–15120) @@
-**The confirmation budget [TARGET; D-21, D-22].** The two-run confirmation is 12 cells × 24 common-seed one-year
-windows opened at dated D-38 events, with the O tier delegated to frozen scripted controllers, so agents act at C, R
-and L. At 72 calls per window [HYP] and at most 10,000 charged tokens per call, both runs cost 12 × 24 × 72 × 2 ×
-10,000 = 414,720,000 tokens per LLM arm, leaving 85,280,000 for retries under the 500,000,000 cap; 28 seeds is the
-ceiling before retries. The 10,000 is a design ceiling, not an estimate: at the plan's only estimate, 20,000 tokens per
-call (D-22), two runs cost 829,440,000 (12 cells) or 552,960,000 (8 cells), and 12 cells fit only at ≤ 12,056 tokens
-per call before retries. The pilot is therefore expected to stay unranked, and charged tokens per call are measured on
-B2 T1 under the unchanged contract before it is committed (B7 F69; BD-175). Scripted and bound arms use ≥ 10⁵ auxiliary seeds
-within 2,000 core-hours per arm at D-19's target, with the auxiliary D-23 audits counted against the cap (F68).
+**The confirmation budget [TARGET; D-21, D-22]** is the one §30.5 states: 12 cells × 24 common-seed one-year windows
+in two runs, at most 0.5 Gtok per LLM arm, and expected unranked at the plan's only token estimate until B2 T1
+measures charged tokens (B7 F69; BD-175). Scripted and bound arms stay within §30.5's core-hour cap (F68).
@@ K.6 budget (lines 17807–17814) @@
-**Budget [HYP inputs; D-21].** Two runs of 12 cells × 24 seeds × 72 calls make 41,472 calls per LLM arm. At the
-10,000-token design ceiling they cost 414,720,000 tokens, leaving 85,280,000 for retries under the 500,000,000 cap
-[TARGET]. At the plan's only per-call estimate, 20,000 tokens (D-22, B2:574), they cost 829,440,000, so on current
-evidence the pilot stays unranked. The design fits only at ≤12,056 tokens per call before retries, so B2 T1 measures
-charged tokens first. With equal per-cell power p = 0.869284 (10 of 12 cells at 80%), noncentral-t sizing gives a
-detectable excess of 0.582 paired SD at a one-sided 0.05 test, 0.958 at 0.025/24 and 1.055 at 0.025/72 [HYP; reduced
-gate only]. The first release spends α₁ = α/2 = 0.025 at α = 0.05. This example replaces P4 §37.5's TRK-CEO-01
-campaign, which used the superseded point-G formula.
+**Budget [HYP inputs; D-21].** This campaign uses §30.5's budget: 41,472 calls per LLM arm in two runs [computed],
+which is expected to stay unranked at the 20,000-token estimate. With equal per-cell power p = 0.869284 (10 of 12 cells
+at 80%), noncentral-t sizing gives a detectable excess of 0.582 paired SD at a one-sided 0.05 test, 0.958 at 0.025/24
+and 1.055 at 0.025/72 [HYP; reduced gate only]. The first release spends α₁ = α/2 = 0.025 at α = 0.05 [DESIGN].
```

---


---

<!-- from R1-cc2.md -->
## R1-cc2-09 — Remove stale harmonization notes and two leftovers

- **Sections:** §5.2, §11.12, §37.4, §54.3 and §57.8.
- **Category:** correctness, cut/merge. **Confidence:** high. **Lines saved:** about 19.

**Analysis.** Several notes describe defects that assembly has already fixed. Each one sends an implementer to look
for a problem that no longer exists, or contradicts the text it annotates.

**Stale notes:**
- **OPEN-THESIS-3** (1087 and 14477) says §0.4 "still awaits" the ten-flag and D-14 wording. §0.4 already lists ten
  flags (210–219) and the D-14 slots (253–258).
- **OPEN-THESIS-2** (14476) is resolved ("they now exist there").
- **OPEN-019** (14472) says B7's disagreement register "is not yet written". It exists
  (`~/brennerbot_sessions/fpipe-b7-20261127/distillations/disagreement_register.md`, 29 KB, 2026-11-27), and Appendix
  B.7 (16541) cites it as FACT.
- **§57.8 OPEN-DLV items.** Each has been harmonized:
  - DLV-4: §19.8.6 now states the exact oracles.
  - DLV-5: §34.5 uses η·H_hi and the both-run rule.
  - DLV-9: §13.14 and §52.3 state 219,150 sim-days/h.
  - DLV-11: §52.4 registers both INT ids, and §52.3 places GATE-TRF-02 at M2.
  - DLV-3: the GTN-first sites are rebound. One residue is left, GATE-SCHED-03's GTN replay (5021).

**Leftovers:**
- OPEN-015's rename was never applied to the §37.4 M2 row (10611), which still says "an over-earning policy".
- §11.12 has a duplicated table header (2708–2709) above the real five-column header.

The appendix preface and K.6's "replaces P4 §37.5" sentence are stale too. They are handled in R1-cc2-02 and
R1-cc2-03.

**How it could fail.** The GATE-SCHED-03 residue needs a lead ruling. The replacement line says so instead of
deciding it.

```diff
@@ §5.2 (line 1087) @@
-| OPEN-THESIS-3 | **Resolved** by P4 §37.9: §37.4–§37.5 now use unnamed or D-14 systems and interval G only. P0 §0.4's nine-flag and GTN-first wording still awaits the ten-flag decision and B7 FINAL D-14. | Lead | Re-harmonise P0 at assembly (DLV-3, DLV-4) |
@@ §54.3 (line 14472) @@
-| OPEN-019 | B7's disagreement register (`distillations/disagreement_register.md`) is not yet written | Lead | The written register | §52.5 and this register stand in; a disagreement found later reopens the gate it affects | M0 |
+| OPEN-019 | B7's disagreement register | Lead | The written register | Resolved: written 2026-11-27 (`~/brennerbot_sessions/fpipe-b7-20261127/distillations/disagreement_register.md`; B.7 cites it); §52.5 reconciles against it | M0 |
@@ §54.3 (lines 14476–14477) @@
-| OPEN-THESIS-2 | REGISTRIES.md lacked verb rows for `company`, `question`, `org`, `memo`, `open` and `anchor diff` | Lead (P1) | Registry rows before assembly | P5 §44 rows stand in (they now exist there) | Assembly |
-| OPEN-THESIS-3 | P0 §0.4 items 2 and 9 still say nine flags and GTN first; P4 §37.4–§37.5 use GTN-like worlds and point G | Lead (P1) | Re-harmonization (DLV-3, DLV-4) | Ten flags (lead decision 1); D-14 slots; interval G (D-21) govern | Assembly |
@@ §57.8, OPEN-DLV-3, -4 and -5 (lines 16132–16141) @@
-- **OPEN-DLV-3 (GTN still primary).** D-14 (B7) demotes GTN, but several Parts still use it as a first system: P0 §0.4
-  item 9; P3a §13 (T-6, GATE-NET-RECON-01, GATE-HYD-T6, the throughput floor "on GTN"); P3b (the GATE-SCHED-03 GTN
-  replay); P4 (the "GTN-like" RegCo, GATE-GYM-PARITY-01 on Kingsgate); P6 §50 (GATE-DATA-05, -06, KA-DATA-05, -09).
-  Rebind them to the D-14 slots: Alliance (SYS-GAS-1, boundary and rate), Viking (SYS-GAS-2, provisional, with
-  OPEN-SYS-GAS-2-FALLBACK), SYS-HYD-1, Keystone (SYS-LIQ-1) and the SFPP cohort (SYS-LIQ-2). GTN keeps only the XPress
-  natural experiment; NBPL keeps only 549B recontracting and position-event modelling.
-- **OPEN-DLV-4 (P3b's KA tolerances).** P3b §19.8.6 states KA tolerances that predate B7: −1.42 ± 0.05 pp,
-  1.014290 ± 0.0001, and KA-RB-06. B7's exact oracles govern, and KA-RB-06 is tombstoned (§52.2).
-- **OPEN-DLV-5 (P4's KILL-RLPIPE).** P4 §34.5 states KILL-RLPIPE with a point G ≥ 0.05 and ≥ 80% of members. D-21
-  (B7) replaces it with η·H_hi and the both-run cell-intersection rule (F66). §52.3 and BD-228 use B7's form.
+- **OPEN-DLV-3, -4, -5, -9 and -11 (harmonized at assembly).** One residue: GATE-SCHED-03 still replays GTN's EBB
+  history (§17.8). The lead either confirms it as an archival scheduling fixture, since GTN serves the deepest
+  history (§47.8) and D-14 governs first systems, not fixtures, or rebinds it to SYS-GAS-1.
@@ §57.8, OPEN-DLV-9 (lines 16152–16154) @@
-- **OPEN-DLV-9 (stale throughput text).** P3a §13 sets ≥ 10⁵ sim-days/h on GTN, and ASSEMBLY's OPEN-HYD-1 proposes
-  ≤ 150 s per episode. D-19 (B7) supersedes both: ≥ 219,150 sim-days/h on SYS-HYD-1 and a pinned scale fixture of
-  ≥ 100 nodes and ≥ 8 active clamped stations (BD-210), as §52.3 now states.
@@ §57.8, OPEN-DLV-11 (lines 16158–16161) @@
-- **OPEN-DLV-11 (gaps in §52.3).** Every GATE, KILL and KA id this Part cites is in §52.3 except two P5 admission
-  gates: INT-FSIM-PACK-01 (BD-207) and INT-FTUI-01 (BD-114). §52.3 also places GATE-TRF-02 at M1, where P3b §19 and
-  this Part place it at M2 (BD-189). SLO-RB-01 and SLO-SUB-09 are P5 SLOs, not gates. Proposed fix: P7 §52.4 registers
-  the two INT ids, and P3b and P7 agree GATE-TRF-02's milestone.
@@ §37.4, M2 row (line 10611) @@
-| **M2** | Gym world v1 "RegCo", on the fitted-physics lane with no hydraulics by design (§30.3): members seeded from perturbed SYS-GAS-1 and SYS-LIQ-1 records, contract, rate, settlement and recontracting actions, regulator and shipper personas, D-24 open balances, position-matched null arms; confirmation ensemble M ≥ 12; a fixture where a dated event changes the best cross-epoch action (D-12); a scored public forecast record whose counted outcomes have verified D-26 commitments strictly preceding both the target period's start and the earliest verifiable public disclosure of the target observation (nowcasts reported apart, never counted); reality-lane open rounds (§36.7) [TARGET]; SCN-TEXT-01; first ModelConditional orderings on `TRK-RATES-01`; at least one episode in which an over-earning policy is checked by the regulator persona through the same screen (B5 M2) | GATE-GYM-NULL-01; GATE-GYM-ENS-01; GATE-GYM-PROBE-01; GATE-GYM-AUDIT-01; GATE-GYM-TV-01; GATE-GYM-TEXT-01; GATE-CBR-02; GATE-RQ-01; GATE-DEBRIEF-01/-02 on RegCo |
+| **M2** | Gym world v1 "RegCo", on the fitted-physics lane with no hydraulics by design (§30.3): members seeded from perturbed SYS-GAS-1 and SYS-LIQ-1 records, contract, rate, settlement and recontracting actions, regulator and shipper personas, D-24 open balances, position-matched null arms; confirmation ensemble M ≥ 12; a fixture where a dated event changes the best cross-epoch action (D-12); a scored public forecast record whose counted outcomes have verified D-26 commitments strictly preceding both the target period's start and the earliest verifiable public disclosure of the target observation (nowcasts reported apart, never counted); reality-lane open rounds (§36.7) [TARGET]; SCN-TEXT-01; first ModelConditional orderings on `TRK-RATES-01`; at least one episode in which a policy whose earned return sits above the screen threshold is checked by the regulator persona through the same screen (B5 M2; INV-RB-02 wording, OPEN-015) | GATE-GYM-NULL-01; GATE-GYM-ENS-01; GATE-GYM-PROBE-01; GATE-GYM-AUDIT-01; GATE-GYM-TV-01; GATE-GYM-TEXT-01; GATE-CBR-02; GATE-RQ-01; GATE-DEBRIEF-01/-02 on RegCo |
@@ §11.12, the duplicated header (lines 2708–2709) @@
-| Verb | Inputs | Output | Typical refusals |
-|---|---|---|---|
 | Verb (`fpline alignment …`) | Class | Inputs | Output | Typical refusals |
 |---|---|---|---|---|
```

---


---

<!-- from R1-cc2.md -->
## R1-cc2-12 — One CompanyBrief definition

- **Sections:** §11.12, §19.8.8, §27.9 and §44.3.
- **Category:** cut/merge. **Confidence:** high. **Lines saved:** about 29.

**Analysis.** CompanyBrief (IW-02) is defined in full four times: §11.12 (2730–2746), §19.8.8 (5864–5875), §27.9
(8902–8911) and §44.3 (12146). §30.9 (9673) adds a fifth, shorter copy. The copies already disagree on GATE-CBR-01's
milestone (R1-cc2-06).

The verb table names §44.3 as the owner, so §44.3 becomes canonical, with a section-ownership list. Each other copy
keeps only what its own section owns:
- §11.12: Alignment's B1 and the 248 refusal;
- §19.8.8: Ratebase's B2 and B3;
- §27.9: the frozen copy inside `aqc_`.

```diff
@@ §11.12 (lines 2730–2746) @@
-**CompanyBrief (IW-02)** [DESIGN]. `fpline company show <subject> --brief [--as-of <anc_>] [--section …]` returns a
-read-only `CompanyBrief` (`cbr_`) for a FERC CID, a PHMSA OPID, a CER company or the gym company of an episode. It
-joins, at one anchor, records that Parts II and III already define, and every cell keeps its knowledge state.
-Alignment owns section B1, identity and jurisdiction: the crosswalk links with match confidence (CID, OPID, CER,
-EIA), affiliates and `ParentLink`s, the facility facts for per-transaction jurisdiction (D-09), and whether Part 358
-applies. B5 (throughput, fuel and LAUF as filed) reads §14.10. B9 lists every `unknown`, `not_observable`, `redacted`
-or `conflicted` cell another section needs. Rules:
-- Each section names the decision family it feeds, and a row that feeds none is dropped.
-- A brief is built for one principal, and its digest is a pure function of (anchor, subject, principal, registry
-  epoch).
-- A `conflicted` link refuses in a decision-facing brief (FPLINE-REF-248).
-- A brief naming a real pipeline is private until the owner's naming decision (FPLINE-REF-346).
-- In the gym the same verb builds on BeliefWorld only, from actor-visible records. The EpisodeSpec carries the
-  anchor of the opening brief, and a request naming a truth handle refuses (FPLINE-REF-610).
-
-The sibling reads are `fpline company list --form 2|6 --has-packet` and `fpline company diff <id> --from <anc_> --to
-<anc_>`. GATE-CBR-01..03 are owned by §44. The gym company v0 brief lands at M1, and real-company briefs at M2.
+**CompanyBrief section B1 (IW-02)** [DESIGN]. The brief is defined once in §44.3. Alignment owns B1, identity and
+jurisdiction: the crosswalk links with match confidence (CID, OPID, CER, EIA), affiliates and `ParentLink`s, the
+facility facts for per-transaction jurisdiction (D-09), and whether Part 358 applies. A `conflicted` link refuses in a
+decision-facing brief (FPLINE-REF-248).
@@ §19.8.8 (lines 5864–5875) @@
-**CompanyBrief** [DESIGN, IW-02]. `fpline company show <subject> --brief [--as-of <anc_>] [--section …]` builds a
-read-only `CompanyBrief` (`cbr_`) for a CID, an OPID, a CER company or the gym company. Ratebase owns **B2**
-(regulated economics: the §19.8.5 screens, packets in their five states, both labelled returns) and **B3** (legal
-status of rates: the D-07 lattice, ceilings, movements); §16.4 supplies **B4** (position events over 36 months).
-Other Parts supply B1 identity and jurisdiction, B5 throughput, fuel and LAUF as filed, B6 integrity, B7 forecasts,
-B8 dates and obligations, and B9 what is not known. Each section names the decision family it feeds and keeps every
-record's knowledge state. The brief passes the wording lint with the flags hard-false, is built per principal, and is
-private by default (INV-RB-09; FPLINE-REF-346). Its digest is a pure function of (anchor, subject, principal,
-registry epoch), and in the gym it is built from BeliefWorld only (TruthWorld is FPLINE-REF-610). Companions: `company
-list --form 2|6 --has-packet` and `company diff <id> --from <anc_> --to <anc_>`. Gates at M2 [TARGET]: GATE-CBR-01
-(byte-identical regeneration, zero uncited numbers), GATE-CBR-02 (forbidden-token test, 610) and GATE-CBR-03 (2
-reader classes × 5 briefs).
+**CompanyBrief sections B2 and B3** [DESIGN, IW-02]. The brief is defined once in §44.3. Ratebase owns **B2**
+(regulated economics: the §19.8.5 screens, packets in their five states, both labelled returns) and **B3** (legal status
+of rates: the D-07 lattice, ceilings, movements). GATE-CBR-01..03 are §52.3's.
@@ §27.9 (lines 8902–8911) @@
-**The CompanyBrief** (`cbr_`, IW-02) is one anchored, evidence-labelled read per company, the same in the gym (on
-BeliefWorld only) and on public data: `fpline company show <subject> --brief --as-of <anc_>`. Sections B1 identity
-and jurisdiction, B2 regulated economics, B3 legal status of rates, B4 position events (next 36 months), B5
-throughput, fuel and LAUF as filed, B6 public integrity evidence, B7 forecasts, B8 dates and obligations, B9 what is
-not known. Each names the decision family it feeds (B2 → `red_`, B4 → `rcd_`, B6 → `igp_` and diligence), and rows
-feeding none are dropped. Its digest is a pure function of (anchor, subject, principal, registry epoch), so the
-frozen `aqc_` copy regenerates byte-identically. Real names follow `OPEN-NAMING-PUBLIC`'s unnamed-ID default. §27
-owns the announcement-frozen copy and its diligence use; IW-02 places the rest in §11, §16, §19.8, §21, §30 and §44,
-with gates GATE-CBR-01..03 (M2), M1 for the gym company and M2 for real companies.
-
+**The CompanyBrief** (`cbr_`, IW-02) is defined once in §44.3. §27 owns the copy frozen inside `aqc_` at announcement
+and its diligence use. The digest is a pure function of (anchor, subject, principal, registry epoch), so the frozen
+copy regenerates byte-identically. B2 feeds `red_`, B4 feeds `rcd_`, and B6 feeds `igp_` and diligence.
@@ §44.3, the CompanyBrief row (line 12146) @@
-| **CompanyBrief** (IW-02, `cbr_`) | One read joins, at one anchor, the records Parts II and III define for a CID, OPID, CER company or gym company, keeping every record's knowledge state. Built for one principal, so counts and absences come only from the caller's lane (INV-SUB-32). Private by default; a brief naming a real pipeline exports only after the owner's naming decision (INV-RB-09, 346). Its digest is a pure function of (anchor, subject, principal, registry epoch). In the gym it is built on BeliefWorld only (INV-GYM-05) and is the first `next_action` at each decision point | GATE-CBR-01 (M1 gym company, M2 real companies): briefs for every Form 2 major and every Form 6 filer with a Page 700 regenerate byte-identically, with no uncited number and every cell that is neither `known` nor `estimated` showing its state. GATE-CBR-02 (M2): gym briefs pass GATE-GYM-OBS-01's forbidden-token test |
+| **CompanyBrief** (IW-02, `cbr_`) | One read joins, at one anchor, the records Parts II and III define for a CID, OPID, CER company or gym company, keeping every record's knowledge state. Built for one principal, so counts and absences come only from the caller's lane (INV-SUB-32). Private by default; a brief naming a real pipeline exports only after the owner's naming decision (INV-RB-09, 346). Its digest is a pure function of (anchor, subject, principal, registry epoch). In the gym it is built on BeliefWorld only (INV-GYM-05) and is the first `next_action` at each decision point. Sections, each naming the decision family it feeds (a row that feeds none is dropped): B1 identity and jurisdiction (§11.12); B2 regulated economics and B3 legal status of rates (§19.8); B4 position events over 36 months (§16.4); B5 throughput, fuel and LAUF as filed (§14.10); B6 public integrity evidence (§21.13); B7 forecasts (§10); B8 dates and obligations (§39.7); B9 every `unknown`, `not_observable`, `redacted` or `conflicted` cell another section needs. A request naming a truth handle refuses (610). Companions: `company list --form 2\|6 --has-packet` and `company diff <id> --from <anc_> --to <anc_>` | GATE-CBR-01 (M1 gym company, M2 real companies): briefs for every Form 2 major and every Form 6 filer with a Page 700 regenerate byte-identically, with no uncited number and every cell that is neither `known` nor `estimated` showing its state. GATE-CBR-02 (M2): gym briefs pass GATE-GYM-OBS-01's forbidden-token test |
```

---


---

<!-- from R1-cod1.md -->
## R1-cod1-01 · Remove the frankensim dependency that survives the dependency firewall

**Sections affected** Part II crate table and §§7.4, 10.2, 10.6 · Part V §§39.4, 41.7, 41.10, 42.3, 43.4

The M0 forecast crate imports three frankensim leaves in Part II and zero in §42.3. The M0 hash and deterministic-math lifts also import covered source even when the build graph is clean. A Ratebase fixture can therefore pass an import check while still needing a rights decision which D-12 puts outside the milestone's dependencies. Give the early build an independently sourced foundation and test the exact locked distribution, including source and test fixtures. Keep frankensim consumers behind their D-28 admission track. Source for scope and defaults is B7 FINAL D-12 and D-28. Apply that scope to other covered siblings according to their recorded rights disposition.

```diff
diff --git a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -1112,1 +1112,1 @@
-| `fpline-forecast` | K | Forecast registrations, proper scores, calibration records, monitors, reference classes; shared with Hydrotest (§10). It consumes `fs-evidence`, `fs-eproc` and `fs-robust` by pinned rev (D-28). |
+| `fpline-forecast` | K | Forecast registrations, proper scores, calibration records, monitors and reference classes (§10), shared with Hydrotest. Its M0–M2 implementation uses the local Claim contract and independently sourced scoring and monitoring primitives [DESIGN; D-12]. |
@@ -1670,1 +1670,1 @@
-| NL-1 | A derived claim's colour is `fs_evidence::color::compose` over its inputs and never exceeds the weakest; headlines use `fs_robust::weakest_color` [FACT, frankensim `crates/fs-evidence/src/color.rs:848`, `crates/fs-robust/src/lib.rs:181` @ `93cb0d8678`, 2026-11-27] |
+| NL-1 | The local evidence algebra composes the input ceilings and cannot exceed any of them. Headlines use the same rule. A D-28-qualified adapter must demonstrate parity on the shared colour subset and preserve any stricter local ceiling [DESIGN]. |
@@ -2166,3 +2166,3 @@
-3. **A flip margin with probability `NotStated`**: the smallest perturbation that changes the decision, from
-   `fs_evidence::FlippingUnknown` [FACT, frankensim `crates/fs-evidence/src/uncertainty.rs:847` @ `93cb0d8678`]. It
-   is the honest default when no reference class is verified.
+3. **A flip margin with probability `NotStated` [DESIGN]**: the smallest registered perturbation that changes the
+   decision. Use this default without a verified reference class. A D-28-qualified `FlippingUnknown` adapter can
+   supply the same interface after parity on the local fixtures.
@@ -2288,2 +2288,2 @@
-| Coverage | Interval hit rate vs nominal | `fs_eproc::BernoulliMixtureCs` [FACT, frankensim `crates/fs-eproc/src/bernoulli.rs:68`]. Valid only on 1-step-ahead, non-overlapping forecasts. |
-| PairwiseRace | Model A vs model B on a shared loss | `fs_eproc::PairwiseRace` [FACT, `crates/fs-eproc/src/lib.rs:171`]; refuses losses outside its declared span |
+| Coverage | Interval hit rate vs nominal | Local Bernoulli mixture confidence sequence with its registered conditional-coverage assumptions and non-overlapping, one-step-ahead admission rule [DESIGN]. |
+| PairwiseRace | Model A vs model B on a shared loss | Local sequential comparison with a named loss-span and null contract. Refuse out-of-span losses and keep unqualified monitoring descriptive. Qualify any later D-28 adapter against the same fixtures [DESIGN]. |
@@ -11160,4 +11160,1 @@
-- **Hash implementation at M0 [DESIGN].** The D-12 firewall forbids an M0 build dependency on frankensim, so
-  `fpline-core::hash` lifts `fs-blake3/src/lib.rs` with a `lifts.toml` row, exactly as mining did
-  (`franken_mining/registries/lifts.toml:25-31` @ `1ea859e77`) [FACT for the precedent]. At M3 the lift retires in
-  favour of the leaf closure's `fs-blake3` if a 10⁴-input golden digest matches (§41.7).
+- **Hash implementation at M0 [DESIGN].** Select and pin an independently sourced BLAKE3 implementation with documented provenance and rights disposition. Verify official digest vectors and the canonical batch and CAS encodings. Keep the algorithm and durable bytes fixed across any qualified implementation replacement.
@@ -11679,5 +11676,3 @@
-| Planned lift | Why it is lifted, not consumed | Retires when |
-|---|---|---|
-| `fs-blake3/src/lib.rs` → `fpline-core::hash` | M0 needs BLAKE3 for the CAS before the D-12 firewall allows frankensim | M3, if the leaf's 10⁴-input golden digest matches |
-| `fs-math/src/det.rs` → `fpline-core::det` | M0 Ratebase and the M1 gym need deterministic transcendentals (§43.4) | Same |
-| `xtask/src/matdb_pack.rs` → `fpline-matdb-pack` (only if INT-FSIM-PACK-00 fails) | The compiler is not in a leaf | `fs-matdb-compile` lands (ask C7) |
+| Planned lift | When eligible | Retires when |
+|---|---|---|
+| `xtask/src/matdb_pack.rs` → `fpline-matdb-pack` | After a failed INT-FSIM-PACK-00 spike and an applicable recorded rights disposition (D-12, D-28) | `fs-matdb-compile` lands (ask C7) |
@@ -11730,3 +11725,1 @@
-- **Milestones.** M0: lifts of hash and det. M1: the `fpline-eos` port and the `fpline-integrity` cards. M3: FD-FSIM-00
-  leaves, GATE-EOS-NIST, card tranches T1 and T2, the pack spike (or lift), GATE-GYM-MEMO-01. M4: simworker. M5: the
-  integrity FEM cross-checks for the evidence map. M6: first donations merged [TARGET].
+- **Milestones [DESIGN].** M0: independently sourced hash and deterministic arithmetic. M1: clean-room `fpline-eos` and `fpline-integrity` cards. M3: admitted FD-FSIM-00 leaves, GATE-EOS-NIST, card tranches T1 and T2, the pack spike or eligible lift, and GATE-GYM-MEMO-01. M4: simworker. M5: qualified integrity FEM cross-checks. M6: first donations merged [TARGET].
@@ -11797,1 +11790,1 @@
-| `fpline-core` | S0 | Trench, Plumb | std; lifted hash and det (§41.7) | 8 | M0 |
+| `fpline-core` | S0 | Trench, Plumb | pinned independent hash and deterministic arithmetic providers (§39.4, §43.4) | 8 | M0 |
@@ -11998,4 +11991,1 @@
-- **Transcendentals.** K and E outputs use `fpline-core::det` (exp, ln, pow, sin, cos, atan2, cbrt), lifted from
-  `fs-math/src/det.rs` as mining did (`franken_mining/registries/lifts.toml:17-23`). `f64::exp` and the other libm calls
-  are `clippy::disallowed_methods` in K and E. `sqrt` is IEEE correctly rounded and allowed. `mul_add` is used only
-  inside `det`.
+- **Transcendentals [DESIGN].** K and E call a small project-owned `det` interface backed by independently sourced, pinned implementations for the functions each milestone needs. Admit functions individually with an independent numerical oracle and KA-SUB-12 replay vectors. Keep direct platform-libm calls outside certified paths and pin the provider and flags in the stack lock. As part of M0–M2 scope checks, verify the wedge and RegCo profiles from a checkout containing only declared inputs, with neither frankensim nor FA artifacts. Inspect the resolved build, test and tooling closures and the source/fixture manifest, including copied code. Record covered dependencies under D-12 before build, tool delivery or evaluation.
```

**Confidence** high  
**Category** architecture


---

<!-- from R1-cod2.md -->
## R1-cod2-01 Enforce the right across all nominations in the cycle

**Sections** §16.3.1, §16.3.2 and §17.3.2

**Category** correctness · **Confidence** high

A synthetic 100 Dth/d right can submit two confirmed 80 Dth/d packages through the same segment. Each passes the current per-nomination inequality, and both clear if physical capacity is 160 or more. This allows the scheduler to create firm service and biases capacity-release and renewal value. Use the existing rights algebra to emit grouped constraints over the affected packages and earlier protected schedules. Keep tariff-specific aggregate MDQ and legitimate non-overlapping segmentation explicit. A single shared constraint catches the simplest counterexample without a second rights engine.

~~~diff
diff --git a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -4802,3 +4802,11 @@
-    q_n ≤ q_c,n
-    q_n ≤ X_r(n)(s, d)   (rights, §16.3.1)
-    q_n fixed for every class above ℓ
+    q_n ≤ q_c,n
+    Σ_n a_{g,n} q_n ≤ X_g for each applicable exercisable-right group g (Firm, §16.3)
+    q_n fixed for every class above ℓ
+
+**[DESIGN]** Firm emits the grouped inequalities from the anchored rights snapshot, at the applicable segment,
+direction, service, point-group and daily or elapsed/remaining interval grain. Include unchanged protected
+schedules, active release and recall slices and overlapping flex nominations in the same resource accounting.
+Use only the tariff-authorized stacking rules across disjoint segments or opposing directions. Apply the
+same checker to prepared and committed schedules. [TARGET] A 100 Dth/d shared right with two 80 Dth/d packages
+on the same segment cannot clear above 100 Dth/d even when physical capacity is loose. Exercise disjoint segments,
+an intraday recall and an unchanged prior schedule in the same acceptance suite.
~~~


---

<!-- from R1-cod2.md -->
## R1-cod2-02 Schedule against total capability and derive the available-capacity posting

**Sections** §17.3.2

**Category** architecture · **Confidence** high

An old posting showing 30 of available capacity alongside 70 already scheduled cannot serve as a total cap of 30. Treating it as both a physical input and a fresh posting also lets a low posting ratify itself. The same paragraph promises proportional rationing at every binding constraint while maximizing throughput. With two intersecting cuts and a nomination crossing both, those per-cut equalities can disagree and a sum objective can reward bypassing the published allocation rule. Make the rule and the final joint capability check independently replayable. The FERC posting provision distinguishes design, scheduled and operationally available quantities. [18 CFR §284.13(d)(1), edition 2026-11-25](https://www.ecfr.gov/current/title-18/chapter-I/subchapter-I/part-284/subpart-A/section-284.13).

~~~diff
diff --git a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -4794,4 +4794,5 @@
-**The scheduling step.** Scheduling in cycle c is a lexicographic programme over the priority lattice from §16.3.3,
-PF > SIP > SOP > IT > AOT. Let N be the nominations confirmed in cycle c, K the constraints (points and segments,
-with capacity cap_k taken from posted operationally available capacity), and A_kn = 1 if nomination n uses
-constraint k. Then for each class ℓ in order:
+**[DESIGN] The scheduling step.** Scheduling in cycle c uses the priority classes in §16.3.3 and the pinned
+tariff rule. Let N include confirmed changes and surviving schedules. K is the joint set of point, segment,
+direction and shared-facility constraints with total feasible capability cap_k at the anchored operating state.
+A_kn identifies how nomination n consumes k. Where the tariff specifies throughput maximization, process
+each class ℓ in order:
@@ -4806,2 +4807,4 @@
-Within a class at a binding constraint, quantities are cut pro rata, q_n = α_ℓ,k · q_c,n, unless the tariff ranks
-by rate or contract date. That rule is a cited tariff parameter.
+Within a class, apply the cited tariff rule to simultaneous bottlenecks, including residual reruns, caps and
+ties. When the rule prescribes pro rata, its result is a constraint of the allocator. Require a published-rule
+interpretation before using a throughput objective to break an underdetermined result. Exercise a three-path,
+two-cut fixture with one path using both cuts and verify the chosen allocation independently.
@@ -4812,3 +4815,7 @@
-cap_k is an input to Gasday. It comes from Linepack's capability estimate (a Claim). Capacity and scheduled
-quantities must be posted "whenever capacity is scheduled", so OB-OAC fires once per cycle (284.13(d)(1); MOR C079,
-C080). Gasday never edits physics (D-06).
+Build cap_k from the applicable total capability Claims, derates and boundary conditions. Convert daily schedules
+to elapsed and remaining-use slices under §17.3.3. Reserve protected schedules and other tariff obligations once.
+Check actual commitments against Linepack where D-15 requires it, with a final joint feasibility receipt. Match
+posted design capacity, schedules and operationally available capacity to their own quantity types. Derive the
+new available-capacity posting from the cleared state under the applicable posting rule. Keep the previous posting
+as comparison evidence. OB-OAC runs whenever capacity is scheduled (18 CFR §284.13(d)(1), edition 2026-11-25).
+[TARGET] A fixture with capability 100 and protected use 70 permits another 30 and rejects 31.
~~~


---

<!-- from R1-cod2.md -->
## R1-cod2-03 Make the ceiling screen useful before the next filing

**Sections** §19.8.5 and §19.8.10

**Category** feature · **Confidence** high

A prospective tariff user needs the dollar headroom and next dated action on an already indexed route. A screen built only from increases actually filed misses the stand-pat carrier and can miss a forced decrease entirely. Build the denominator from effective indexed movements at the preceding anchor, add entrants separately and keep price headroom distinct from captured revenue. This uses the D-11 binding and D-38 event model already selected. A shipper can compare two rated paths while a carrier can decide which movement deserves review.

~~~diff
diff --git a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -5686,3 +5686,10 @@
-effective or superseding order link to a dated `PositionEvent` (§16.4). The `ceiling` recipe compares the indexed
-increase with the applicable ceiling (§343.2(c)(1)), implements 342.3(d)(5), 342.3(e) and 342.4 by basis and
-effective date, and reports the PCT gap separately (§19.6). The July 2027 audit across all index filers is M2.
+effective or superseding order link to a dated `PositionEvent` (§16.4). The `ceiling` recipe compares the indexed
+increase with the applicable ceiling (§343.2(c)(1)), implements 342.3(d)(5), 342.3(e) and 342.4 by basis and
+effective date, and reports the PCT gap separately (§19.6). [DESIGN] For each July vintage freeze an inventory
+of indexed movements active immediately before rollover. Join filings in both directions and classify each as
+increase, decrease required, decrease filed, unchanged, changed basis, retired or undecidable. Track new entrants
+separately. Return per-movement upper and lower rate deltas versus the anchored filed rate, the applicable
+grandfathering and the next dated filing/disposition event. Offer a conditional dollar exposure only where a same-scope
+movement billing determinant is evidenced. Show its bounds and coverage. [TARGET] M2 audits all index filers,
+including an eligible unchanged movement, a decrease with no matching filing, an alternate-basis movement and an
+unresolved join in the fixture. Preserve the D-11 packet disposition and wording rules.
~~~


---

<!-- from R1-cod2.md -->
## R1-cod2-04 Fix the tracker sign and distinguish deferred cash from owner capture

**Sections** §14.10 and §19.4

**Category** correctness · **Confidence** high

Under the draft sign convention, collecting 110 Dth against 100 adds 10 to the opening credit balance. Adding that credit to the next requirement would collect another 110 when the next eligible cost is 100, doubling the credit before any settlement. This error rewards the opposite of the intended decision. Track the effective clause, settled amount and carriers' charging bases. Fuel credits may affect cash timing even when eventual principal passes through. Open vintages and unissued credits carry into the existing D-24 continuation.

~~~diff
diff --git a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -4001,7 +4001,8 @@
-For system s, month m and tariff path or zone z [DESIGN]: retained_m = Σ_z rate_z × receipts_{z,m}, where the
-rate_z are fuel-reimbursement percentages (LegalFacts from the Statement of Rates); actual_m = fuel_used_m + L&U_m;
-and tracker_{m+1} = tracker_m + retained_m − actual_m, trued up when the tariff's tracker mechanism fires.
-
-At M1 every term comes from FilingFacts (Form 2 p.520 fuel and LAUF in Dth; tracker filings) and tariff arithmetic,
-with no EOS-based or physics-based claim (the D-12 firewall). Every filed term is `Reported{ff_}`. For NBPL, GTN and
-Alliance, retained minus (fuel + LAUF) lies within ±0.65 MMDth [FACT, E104]. The ledger's findings come from
+**[DESIGN]** Key the fuel ledger by system, component, period, service and tariff basis. Compute retention
+only on the eligible receipt or delivery determinant and in the unit named by the cited effective clause.
+Store filed actuals, derived assessments and the posted true-up separately. Tariff owns the balance convention
+and true-up calculation (§19.4). At M1 use matched FilingFacts and tariff arithmetic under the D-12 firewall.
+If the public filings provide an annual actual and no matched monthly or zonal determinant, return the annual
+evidence and a missing-basis status for that slice, with no monthly imputation. Every filed term is `Reported{ff_}`.
+For NBPL, GTN and Alliance, retained minus (fuel + LAUF) lies within ±0.65 MMDth [FACT, E104].
+The ledger's findings come from
@@ -5378,12 +5379,15 @@
-**[DESIGN]** A tracker with true-up sets next period's retention percentage as
-
-  F_{t+1} = (F̂uel_{t+1} + L̂AUF_{t+1} + B_t) / R̂eceipts_{t+1}
-
-The deferred balance carries the over- or under-recovery forward:
-
-  B_{t+1} = B_t + (F_t · Receipts_t) − (Fuel_t + LAUF_t)
-
-The owner's capture from fuel savings under a tracker is therefore zero in expectation: savings flow to shippers
-through the next F. Under a **fixed** retention percentage, the owner keeps the in-kind difference (F · Receipts −
-Fuel − LAUF) until the next rate case. B3 puts NBPL's fuel at about ±$1.2M a year and its power at $0.8M per 10%
-change [HYP, B3 §5.5]. These are the small numbers D-38 describes.
+**[DESIGN]** Use positive B for cumulative over-recovery owed to shippers. For a tariff that liquidates all of
+the opening credit through the next in-kind percentage, the illustrative rule is
+
+  F_next = (forecast eligible cost_next − B_open) / forecast eligible determinant_next.
+
+Roll forward B_close = B_open + eligible recovery − eligible actual cost − separately settled credits. Each
+recovery, cost and separately settled credit enters once. Apply the actual tariff's scope, lag, smoothing,
+interest, floors and carry-forward rules when compiling its tracker. Keep energy and money ledgers separate.
+[TARGET] With a 10 Dth opening credit and 100 Dth of next-period eligible cost, the example recovers 90 Dth and
+returns B to zero. The reverse-sign case recovers 110 Dth. Replay a late PPA and a capped rate that leaves a balance.
+
+Trackers with full true-up return the saving in principal to shippers. Value any timing and interest under the
+cited clause, and carry outstanding amounts into D-24. Under a fixed retention mechanism, recognize the net
+economic position until the next applicable rate event, subject to the exact tariff and contract terms.
+B3's NBPL examples remain scenarios [HYP, B3 §5.5].
@@ -5394,4 +5398,5 @@
-GATE-TRF-03 (B3 GATE-TRF-CAPTURE) tests the mechanism against the data [TARGET]:
-- read eTariff fuel provisions for 20 pipelines and predict the p.520 retained-minus-used pattern: sign flips with a
-  3-year mean near zero for trackers, persistent positive for fixed retention;
-- pass at ≥ 70% correct; kill the mechanism-based capture model below 60%.
+GATE-TRF-03 (B3 GATE-TRF-CAPTURE) tests the mechanism against the data [TARGET]:
+- Freeze the 20-pipeline panel before replay. Keep the original p.520 pattern classifier and its ≥ 70%
+  pass and < 60% kill thresholds on the registered denominator. Report incomplete inputs.
+- Before a cash-capture claim, replay signed filed true-ups, eligible determinants, deferral-account
+  movements and settlement amounts where available. Report coverage and unresolved balances.
@@ -5564,1 +5569,1 @@
-| Tracker with true-up | 0 in expectation | none; the next F returns it | most fuel trackers |
+| Tracker with true-up | Return eligible principal to shippers and value timing and interest under the clause (§19.4). | Until authorized settlement, with open amounts carried under D-24. | fuel trackers |
~~~


---

<!-- from R1-cod2.md -->
## R1-cod2-05 Produce a unit-safe bill and price firm-service interruptions

**Sections** §19.3 and §16.4

**Category** changed-feature · **Confidence** high

The current invoice adds fuel Dth to dollars and the revenue identity multiplies monthly reservation rates by days without a conversion. An outage can also be more expensive than the lost usage revenue because the contract can require a reservation credit. This gives an operations agent a credible reason to coordinate maintenance with Firm while preserving safety floors. A pinned Transco tariff supplies an example of separate billing timing and adjustments for failure to deliver. [Transco Fifth Revised Volume 1, GT&C §§6 and 11](https://www.1line.williams.com/Transco/files/Tariff/SearchTariff/TranscoGTC.pdf).

~~~diff
diff --git a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -5356,14 +5356,13 @@
-**Billing** follows R4 §5.10:
-
-  invoice_c,m = R_res · MDQ_c · 1 + Σ_d R_use · q_c,d + fuel % · receipts (in kind) + surcharges − release credits_c,m
-
-Release credits are the net proceeds under 284.8(f). Bills are computed in exact decimal. The FA book receives
-summaries keyed like `fpline1:<world>:fa.extsub:BK-USD-FERC:SYS-TX01.fuel:PM2027-03:g0` (R4 §5.10; §44.4.
-The `extsub` slot kind is pending in P3d §25.6's list.
-
-**Revenue identity** (R4 §5.10, LMDI):
-
-  transport revenue = Σ_c MDQ_c · R_c · days · (1 − discount_c) + Σ throughput · R_use
-
-It is decomposed additively into capacity, rate, discount and utilisation effects for explanation, never for
-optimisation.
+**Billing** [DESIGN]. Compile charge lines from a rate record, an effective service agreement and a versioned
+billing determinant. Compute reservation charges using the filed daily or monthly basis and any proration clause.
+Compute usage, overrun and surcharges on their own quantities and dates. Record in-kind fuel and LAUF retention as
+title quantities with a separate valuation where authorized. Credit capacity-release proceeds under §284.8(f) and
+apply tariff-supported reservation charge reductions for curtailed or interrupted service. The curtailment record
+supplies quantity, service, start/end, cause, notice and supporting evidence for the applicable credit clause.
+A money summary alone reaches the FA bridge (D-30), with component, rule, determinant and vintage references.
+
+Compute billed transport revenue by summing authorized money charge lines and subtracting included money credits.
+Attribute the resulting change to capacity, rate, discount, utilization and credits with residuals visible.
+[TARGET] Test equivalent daily and monthly rates, mid-month entry, parallel in-kind and cash mechanisms, a
+service-credit outage, and a PPA committed after invoice close. Sum both credit and debit adjustments in a
+replayed invoice. Independently reconcile the money total and fuel quantity.
~~~


---

<!-- from R1-cod2.md -->
## R1-cod2-06 Compute elapsed proration from schedule history

**Sections** §17.3.1, §17.3.3 and §17.8

**Category** correctness · **Confidence** high

The variable q_flowed can cause implementers to read telemetry, or to prorate the latest daily total as if it had held since morning. Both change the floor. CGT's published worked procedure gives ID2's floor as 4,500 Dth after an ID1 schedule of 12,000 Dth with 2,500 already elapsed. It then gives ID3's floor as 7,300 after an ID2 schedule of 15,000. Separating the tariff proration clock from physical elapsed duration also lets the implementation handle Central Clock Time under the applicable tariff at clock changes. [CGT Pipe Ranger, EPSQ worked examples](https://www.pge.com/pipeline/en/reference-library/facts-and-faqs/facts/prorata.html), [Transco GT&C §28(e), v12.0.0](https://www.1line.williams.com/Transco/files/Tariff/SearchTariff/TranscoGTC.pdf).

~~~diff
diff --git a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -4818,7 +4818,10 @@
-With MDQ the contract's daily quantity and h_e the elapsed hours at the cycle's flow time:
-- the most a shipper can reach for the day is q_max = q_flowed(h_e) + (MDQ / 24) · (24 − h_e);
-- a reduction, whether by bump or by the shipper's own renomination, cannot take the day below the elapsed
-  quantity, EPSQ = q_flowed(h_e).
-
-Order 809 footnote 132 gives a known answer [FACT V-S]. A 2,400 Dth/d contract that has flowed 8 hours at
-50 Dth/h has q_flowed = 400, so q_max = 400 + 100 × 16 = 2,000 Dth/d. That is KA-SCHED-02.
+**[DESIGN]** EPSQ is the cumulative theoretically flowed quantity from the effective schedule history.
+For uniform service, if S_j is the last scheduled gas-day total, E_j was EPSQ at its effective instant and
+T_j is the remaining tariff-proration duration there, then E_next = E_j + (S_j − E_j) × elapsed_between / T_j.
+Take the new maximum as E_next plus the remaining exercisable service at the applicable rate. Apply the
+effective tariff's rounding, day-length and rate conventions. Persist the zoned cycle schedule, its UTC
+instants and the tariff proration factors. Use telemetry separately for measurement and settlements.
+
+[TARGET] Keep the Order 809 footnote 132 arithmetic fixture (400 elapsed + 1,600 remaining = 2,000 Dth).
+Also replay CGT Pipe Ranger's ID2 4,500 and ID3 7,300 Dth EPSQ fixtures, a spring and autumn clock-change gas
+day under the pinned tariff convention, and a cycle with physical flow differing from theoretical flow.
~~~


---

<!-- from R1-cod2.md -->
## R1-cod2-07 Give allocation closure one owner and book the OBA leg explicitly

**Sections** §14.6 and §17.3.4

**Category** cut/merge · **Confidence** high

The plan currently specifies both confirmed-nomination and scheduled-quantity pro rata, and the Gasday sum excludes the operator entry that makes an OBA close. In a synthetic point-day with 95 Dth measured and 100 Dth scheduled, the balancing leg must be −5 Dth or the system either refuses a valid allocation or silently changes shipper title. D-08 requires exact closure. Preserve posted precision with integer minor units and reject undefined allocations with a typed reason. The OBA obligation applies at interconnections with another interstate or intrastate pipeline. [18 CFR §284.12(b)(2)(i), edition 2026-11-25](https://www.ecfr.gov/current/title-18/chapter-I/subchapter-I/part-284/subpart-A/section-284.12).

~~~diff
diff --git a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -3892,6 +3892,8 @@
-  Σ_parties alloc_binding(p, d, party)⁽ᵛ⁾ = M(p, d)⁽ᵛ⁾, exactly.
-
-**Integer arithmetic for ±0** [DESIGN]. Allocations are integer Dth (integer bbl for liquids). Every method computes
-rational shares, then assigns the integer residue by largest remainder, ties broken by the method's declared rank
-order. *Why:* D-08 requires ±0, which floating shares with a tolerance cannot meet. *Alternative beaten:* decimal
-allocations with a rounding line, which create an un-owned residue every day.
+  Σ_alloc_accounts alloc_binding(p, d, account)⁽ᵛ⁾ = M(p, d)⁽ᵛ⁾, exactly.
+
+**[DESIGN]** Allocate in signed integer counts of the authoritative settlement quantum for the point, quantity
+basis and vintage. Use exact rational shares. The PDA supplies the determinant, rounding order and lawful
+residue account. Apply largest remainder only where that rule permits it. Preserve direction, component and
+base in closure keys. Refuse an undefined sharing denominator with nonzero measurement unless the effective
+PDA supplies an eligible residual account. The OBA operator leg lives in a typed account alongside shipper
+allocations and is eligible for an opposite-signed correction.
@@ -3905,1 +3907,1 @@
-| Pro rata | By confirmed nominations | Largest remainder |
+| Pro rata | Use the effective PDA's cited weights, e.g. confirmed nominations or final scheduled quantities. | Apply its declared remainder rule. |
@@ -4828,23 +4830,6 @@
-D-08 requires that at commit, for each point p and gas day d:
-
-  Σ_{shipper, contract} alc(p, d) = M(p, d)   exactly (±0)
-
-where M is the measured quantity at its measurement vintage. The allocation methods are tariff or OBA parameters:
-
-| Method | Rule | Typical use |
-|---|---|---|
-| Pro rata to scheduled | alc_n = M · q_s,n / Σ q_s | default at multi-shipper points |
-| Ranked | fill in the order declared by the point operator | operator's predetermined allocation |
-| Operator-take-all (OBA) | shippers get their scheduled quantities; M − Σ q_s goes to the OBA balance | interconnects with OBAs (284.12(b)(2)(i) requires OBAs at all interconnects [V-eCFR]) |
-| Swing | one designated shipper absorbs the difference | single-supplier points |
-
-Measurement corrections stay open for 6 + 3 months (D-08). A correction re-allocates under the method in force on
-the original gas day and creates prior-period adjustments. It never silently restates a posted allocation, because
-records are bitemporal (D-07).
-
-System title balance closes at period end:
-
-  Σ receipts − Σ deliveries − fuel retained − ΔLinepack − Δstorage = LAUF
-
-LAUF is a residual, never attributed to a shipper except through the tariff's in-kind retention percentage
-(INV-SCHED-07; D-08). The LAUF posterior is §11's, not Gasday's.
+**[DESIGN]** Gasday passes immutable confirmed and scheduled inputs to Prover's single allocation and vintage
+contract (§14.6–§14.7) and consumes its binding shipper and OBA-account rows for settlement. Require exact
+closure by vintage before commit (D-08). A PPA replays the effective original PDA and books only the signed
+delta against the previous accepted vintage. Physical and title close use §14.7. [TARGET] Exercise a 95 Dth
+point with 100 Dth scheduled, a −5 Dth OBA leg and a later corrected meter vintage with an unchanged shipper
+schedule. In a separate point-day, show that confirmed and scheduled weights yield distinct, authorized results.
@@ -4921,1 +4906,1 @@
-| INV-SCHED-01 | Allocation completeness: Σ alc(p, d) = M(p, d) at commit, per point-day, at the stated measurement vintage (D-08) |
+| INV-SCHED-01 | Exact point-day allocation closure includes eligible shipper/contract and OBA operator accounts at the authoritative measurement vintage (§14.6, D-08). |
~~~


---

<!-- from R1-cod2.md -->
## R1-cod2-09 Model capacity-release eligibility, award and nomination as separate clocks

**Sections** §16.3.4, §16.5 and §17.4

**Category** correctness · **Confidence** high

An exempt release need not visit an auction state. The one-hour contract rule is conditional, and the auction disclosure that starts bidding is not the same event as acquisition/notice for contracting. The plan also treats all payments to asset managers as uncapped. Keep the pipeline's replacement rate and the independently scoped consideration apart. The short-term rollover prohibition applies specifically to reuse of the short-term exemption, with supported routes through a different exemption or bidding. These distinctions affect bankable release proceeds and alternative capacity at each nomination clock. [18 CFR §284.8(b), (f), (h), edition 2026-11-25](https://www.ecfr.gov/current/title-18/chapter-I/subchapter-I/part-284/subpart-A/section-284.8), [18 CFR §284.12(b)(1)(ii), edition 2026-11-25](https://www.ecfr.gov/current/title-18/chapter-I/subchapter-I/part-284/subpart-A/section-284.12).

~~~diff
diff --git a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -4456,3 +4456,4 @@
-- **Rate cap.** A replacement shipper may not be charged more than the maximum rate. There is no limit for a
-  release of one year or less that takes effect within one year of notice to the pipeline. Payments to an asset
-  manager are not subject to the maximum rate (284.8(b)(2)). This settles B3 §1 #13's unconfirmed threshold.
+- **Rate cap** [FACT, 18 CFR §284.8(b)(2), edition 2026-11-25]. The pipeline's replacement rate is capped at the
+  applicable maximum except for a release of at most one year effective on or before one year from notice.
+  Consideration exchanged between the releasing and replacement shippers has a distinct exception for a qualifying
+  asset-manager release. [DESIGN] Check §284.8(h)(3) and applicable tariff evidence before using that exception.
@@ -4469,7 +4470,7 @@
-- **The 28-day hiatus.** A release of 31 days or less may not be rolled over to the same replacement shipper under
-  that exemption until 28 days after the first release ends (284.8(h)(2)).
-- **Scheduling hooks.** The replacement contract is issued within one hour of the release notice. The replacement
-  shipper may nominate at the earliest opportunity. Recall and renomination are allowed at each nomination
-  opportunity, with notice (284.12(b)(1)(ii)(A)–(B)).
-- **Bid timelines.** These sit in NAESB WGQ Capacity Release standards v4.0, incorporated by 284.12(a)(1). They
-  are copyrighted, so Firm encodes each pipeline's GT&C restatement as data (OPEN-CAP-2).
+- **The 28-day hiatus** [FACT, 18 CFR §284.8(h)(2), edition 2026-11-25]. A continuation to the same replacement
+  shipper cannot reuse the 31-day exemption until 28 days after the first release period ends. [DESIGN] Assess
+  bidding and other exemptions on their own applicable terms.
+- **Scheduling hooks** [FACT, 18 CFR §284.12(b)(1)(ii), edition 2026-11-25]. The earliest available nomination
+  opportunity follows acquisition. If a replacement contract is required, issue it within one hour of notice
+  under the rule and preserve that nomination opportunity. Recall and renomination use their own notice gates.
+- **Bid timelines.** Encode the effective pipeline GT&C lanes under OPEN-CAP-2.
@@ -4477,3 +4478,6 @@
-`Release` is an automaton: `Draft → Noticed → Posted(bid window) → BidsClosed → Awarded | Withdrawn | NoBids →
-Contracted → Active → (Recalled(partial) | Expired)`. A cancel edge runs from every non-terminal state, and the
-automaton lint applies (MP §26.9 A1, restated in §17.3.1).
+**[DESIGN]** Branch the release automaton by proven bidding exemption. The bidding branch records offer posting,
+bid close and award. The exempt branch records designation, acquisition and required posting. Record offer notice,
+release notification, acquisition, contracting and first nomination as separate instants. Permit withdrawal or
+termination only on the applicable terms and preserve executed liability. [TARGET] Exercise the duration and
+notice boundaries, an ineligible asset-manager designation, a same-shipper rebid inside 28 days, a qualified
+exempt release, and a required contract whose deadline overlaps the first nomination window.
@@ -4620,1 +4624,1 @@
-| FPLINE-REF-723 (§7.6) | a ≤ 31-day rollover to the same replacement inside 28 days | 284.8(h)(2) |
+| FPLINE-REF-723 (§7.6) | a continuation to the same shipper within the hiatus that reuses the 31-day exemption | 284.8(h)(2) |
@@ -4951,1 +4955,1 @@
-| OB-RELEASE-CONTRACT | replacement contract within one hour of the release notice | 284.12(b)(1)(ii)(A) [V-eCFR] |
+| OB-RELEASE-CONTRACT | if a replacement contract is required, within one hour of the release notice under the rule, preserving the earliest available nomination | 284.12(b)(1)(ii)(A) [V-eCFR] |
~~~


---

<!-- from R1-cod2.md -->
## R1-cod2-12 Compile Canadian economic regimes per service at the border

**Sections** §11.8, §18.1, §18.4 and §18.8

**Category** architecture · **Confidence** high

The first Canadian apportionment gate currently reuses code described as ICA-only. A border observation is an excellent measurement input, yet it carries no authority to choose which toll, proration rule or access obligation governs a contract. A narrow Canadian adapter uses the same physical quantities and commercial interfaces, with the governing instruments keyed to the service. CER publishes original and accepted nominations and key-point apportionment for the Enbridge Canadian Mainline, making it a candidate for the existing M2 test. The published aggregates cannot certify customer allocations. [Canadian Energy Regulator Act §§225–239](https://laws.justice.gc.ca/eng/acts/c-15.1/FullText.html), [CER Enbridge Canadian Mainline profile](https://apps.cer-rec.gc.ca/PPS/en/pipeline-profiles/enbridge-canadian-mainline).

~~~diff
diff --git a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -2625,3 +2625,6 @@
-- **Canada and Mexico.** Canadian segments carry the CER or a provincial regulator (AER, BCER, Saskatchewan) and the
-  CSA Z662 class scheme as a separate attribute family [UNV, not fetched], never mapped onto 192.5. The Mexico note
-  (§46) records CNE and CENAGAS identifiers as crosswalk schemes only.
+- **Canada and Mexico.** Canadian segments carry the CER or provincial regulator and a separate class scheme under
+  OPEN-NET-2. For a Canadian service, `JurisdictionalBasis` resolves the applicable federal or provincial instrument
+  and effective tariff rather than borrowing the US regime at the cross-border interconnect. [DESIGN] Start with one
+  CER-regulated liquids service for §18.8. Give any unsupported province, service or toll rule `Undetermined`. Save
+  receipt and delivery jurisdictions, contract leg, commodity, effective tariff/order, CAD/GJ or CAD/volume basis
+  and any distinct border energy or volume provenance. Mexico identifiers remain crosswalk schemes (§46).
@@ -5058,5 +5061,5 @@
-An oil pipeline is a common carrier under the ICA, not an open-access contract carrier under the NGA. It must
-transport "upon reasonable request" and may not give undue preference. Capacity is allocated monthly by nomination
-and, when it is oversubscribed, by a filed **prorationing** (apportionment) rule rather than by firm rights. Batch
-also holds the liquids-only commercial records: batches and cycles, linefill, transmix, the quality bank and
-tankage.
+[DESIGN] Use an ICA rule for the covered US movement and the applicable CER tariff and orders for the covered
+Canadian movement. The Canadian Energy Regulator Act distinguishes oil carriage under §239(1) from
+Commission-ordered gas or other commodity carriage under §239(2) [FACT, Canada Justice Laws, Act §§225–239,
+accessed 2026-11-28]. Keep §18.3.6 scoped to the ICA lane. Share nomination, apportionment, position, linefill,
+transmix, quality-bank and tankage types across lanes. Source every rule at its transaction and effective-date grain.
@@ -5203,1 +5206,1 @@
-| INV-LIQ-06 | Contract terms for committed shippers are admissible only with `JurisdictionalBasis = ICA-oil`. The uncommitted reserve follows the filed tariff. |
+| INV-LIQ-06 | A committed service or an uncommitted reserve requires the authorizing agreement, tariff and applicable `JurisdictionalBasis`. An ICA-oil authorization cannot qualify a Canadian service. |
@@ -5256,1 +5259,1 @@
-| KA-LIQ-01 [GATE-LIQ-01] | Reproduce 12 consecutive months of CER-published apportionment for one CER-regulated line, from the filed rule and published nominations and capacity (MOR P03 C12). Keystone cannot serve, because its nominations column is empty and its US-segment proration rules are unread (MOR C081). The line chosen must publish nominations | each month's apportionment % within ±1 pp [TARGET] |
+| KA-LIQ-01 [GATE-LIQ-01] | Freeze 12 consecutive months of one CER-regulated system with matched public nominations, accepted volumes, binding capacity and effective tariff. Start with the CER Enbridge Mainline profile as a candidate. Match key point, class of oil, direction and calendar before comparing. A Keystone volume-only reconciliation stays KA-RB-03. | Each month's comparable apportionment % within ±1 pp [TARGET]. Internal allocations require a shipper-level oracle. |
~~~


---

<!-- from R1-cod2.md -->
## R1-cod2-13 Separate emergency curtailment from elective intraday bumping

**Sections** §17.3.2 and §17.4

**Category** feature · **Confidence** high

The gym needs a legal branch when a station outage reduces same-day capability below protected firm schedules. The current scheduler only models reductions by a new nomination. A refusal alone leaves no modeled duties, deficient deliveries, shipper notices or billing effects. Use a tariff-driven curtailment event, keep the prior schedule visible and pass evidence to the outage credit workpaper. For an actual tariff example, Transco GT&C §11 governs entitlement reductions following force majeure or operating conditions and distinguishes which side is unable to perform. [Transco GT&C §§11 and 59](https://www.1line.williams.com/Transco/files/Tariff/SearchTariff/TranscoGTC.pdf).

~~~diff
diff --git a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -4809,2 +4809,9 @@
-Bumping applies only to IT, and only in the cycles marked "yes" in §17.3.1. Firm scheduled quantities are never
-reduced by a new nomination of the same or a lower class.
+Bumping applies only to IT, and only in the cycles marked "yes" in §17.3.1. Firm scheduled quantities are never
+reduced by a new nomination of the same or a lower class.
+
+[DESIGN] A genuine capability loss opens a separate curtailment event under the applicable tariff and operating
+floor. Preserve the previous schedule and anchor, then record affected rights, elapsed quantities, the separately
+cited curtailment rule and cause, effective remaining-flow limits and notice receipts. Record firm shortfall and
+the bill-credit inputs even when the loss leaves no feasible remedial choice. Return the binding evidence to Firm
+and Tariff. [TARGET] A station loss after ID2 can cause a sourced firm curtailment at ID3. A competitive ID3
+nomination with identical priority cannot use that path. The authority boundary of D-04 applies.
@@ -4923,1 +4930,1 @@
-| INV-SCHED-03 | Bumps only of IT, only in Evening, ID1 and ID2; no reduction below EPSQ |
+| INV-SCHED-03 | Elective bumps only of IT, only in Evening, ID1 and ID2, with the EPSQ floor. A documented physical shortfall takes the separately cited curtailment path (§17.3.2), preserving the prior schedule. |
~~~


---

<!-- from R1-cod2.md -->
## R1-cod2-14 Prevent carrier averages from clearing mixed-rate movement exposure

**Sections** §19.8.2, §19.8.4 and §19.8.5

**Category** robustness · **Confidence** high

A carrier-year revenue/COS number joins to many movement rates. One negotiated movement can explain an indexed movement's result only if a further movement-scoped fact actually supports that conclusion. A mixed-basis carrier must not appear fully classified simply because one tariff record joined by CID. Tag the three grains and require dollars in the T-3 coverage numerator to be supported by filed determinants or an explicit bounded scope. The D-11 movements and five packet states already support this change.

~~~diff
diff --git a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -5639,1 +5639,1 @@
-| `RateBasis` (`rbs_`) | per tariff and rate schedule: index, cost-based, negotiated, market-based or settlement; eTariff record and clause citation | which rate actions the agent may take |
+| `RateBasis` (`rbs_`) | indexed, cost-based, negotiated, market-based or settlement, keyed by carrier, origin, destination, service/item, customer scope if applicable and effective interval, with vintage and exact tariff/agreement clause | which rate actions the agent may take |
@@ -5665,1 +5665,1 @@
-| INV-RB-05 | No packet is exported without a `RateBasis` join for the pipeline |
+| INV-RB-05 | Every exported packet binds the RateBasis at the screen's grain. A carrier-year screen carries a proven basis mix, coverage and unknown share. A movement screen requires the effective movement-level join. |
@@ -5707,5 +5707,8 @@
-**Revenue/COS (oil).** r_i = Rev_P700 / COS_P700. 115 of 230 filers are above 1.05 in both 2024 and 2025 ($22.08B of
-$33.10B), including negotiated-rate lines such as Dakota Access and Elk Creek. Keystone is at 0.84 and 0.835,
-Marketlink at 0.65 and 0.61 [FACT V-P, B5 Q3, planning quickie]. That is why INV-RB-05 joins `RateBasis` first. An
-index-screen result on a negotiated line is `explained`, not flagged. Keystone is the regression fixture for
-"negotiated, not flagged".
+**Revenue/COS (oil).** r_i = Rev_P700 / COS_P700, at filed carrier-year scope. Keep revenue/COS, movement
+headroom and shipper invoices as distinct outputs. [DESIGN] The RateBasis join reports confirmed, conflicted
+and unknown revenue shares from same-scope determinants. Never allocate carrier COS to an individual movement
+from total throughput alone. On mixed-basis carriers, a negotiated movement is excluded from the indexed
+recipe while any indexed movement is still evaluated on independent scoped inputs. Record its applicable
+disposition and evidence. [TARGET] Freeze a case where a negotiated and an indexed tariff item share endpoints,
+and an effective rate basis changes mid-year. Count only evidenced revenue in T-3's coverage numerator.
+B5 Q3's dated carrier-level results remain historical diagnostics.
@@ -5724,1 +5727,2 @@
-**PCT status** (§19.6). Computed per oil filer after each 1 July index filing, from Page 700 line 9.
+**PCT status** (§19.6). Evaluate each applicable filed indexed increase using the matched carrier's Page 700
+cost change and the movement's effective rate change. Preserve signed gaps, legal disposition and applicability.
~~~


---

<!-- from R1-cod2.md -->
## R1-cod2-15 Bind renewal alternatives to the rate and continuation instrument

**Sections** §16.3.5 and §16.5

**Category** correctness · **Confidence** high

The renewal formula conflates the price that matches an incumbent's ROFR, a discretionary discount and a separately approved negotiated rate. Comparing a term spread value with a monthly or daily rate also misstates turnback. Section 284.221(d) explicitly has both a contractual continuation and a noticed matching path. Their evidence and disposition need separate fields. The change preserves D-36 and uses the contract clock already delivered in M1. [18 CFR §§284.221(d), 284.10, edition 2026-11-25](https://www.ecfr.gov/current/title-18/chapter-I/subchapter-I/part-284/subpart-G/section-284.221), [FERC Order 637-A, 65 FR 35706](https://www.govinfo.gov/content/pkg/FR-2000-06-05/pdf/00-13216.pdf).

~~~diff
diff --git a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -4483,17 +4483,14 @@
-[V-eCFR, 284.221(d)] A contract qualifies if it runs twelve consecutive months or more at the applicable maximum
-rate, or more than one year for a service not offered for 12 consecutive months. The incumbent matches the longest
-term and highest rate offered during the tariff's window, **up to the applicable maximum rate under 284.10**.
-Without ROFR or a contractual extension, abandonment is pregranted at term end (284.221(d)(1)).
-
-**[DESIGN] Renewal economics.** Let R_max and R_min be the filed band (284.10(c)(5) [V-eCFR]), WTP the incumbent's
-willingness to pay (from Hub's spread value v_hk plus reliability value, §15.3.1), and b the best competing bid. The
-renewal rate is:
-
-  r_ren = min(R_max, max(R_min, b, ν · WTP))
-
-where ν ∈ (0, 1] is the pipeline's share of the surplus in a negotiated discount, a policy choice of the
-owner-role agent. Turnback occurs when WTP < R_min or the shipper exits.
-
-The owner's renewal upside is therefore capped at R_max, by the ROFR for incumbents and by the band for everyone.
-Its downside is floored at R_min = average variable cost (284.10(c)(4)(ii)), unless the right is turned back. That
-is B3's "discretion is bounded by the max rate, the ROFR and shipper alternatives" (§5.2), written as a formula.
+[DESIGN] Evaluate contractual continuation and the regulatory matching route separately under 18 CFR
+§284.221(d) (edition 2026-11-25), the applicable orders and the pinned tariff. Record eligible service and term,
+rate status, seasonality, notice time, qualifying offer, applicable maximum matching rate and executed terms.
+Resolve the longest/highest match as the applicable tariff and order require. A public IOC flag or term alone yields
+`unknown` when the controlling agreement or rate is unavailable.
+
+**Renewal economics** [DESIGN]. Compare the incumbent's incremental willingness to pay and outside option against
+the PV of all filed-basis charges for the exact candidate term, entitlement, quantity and rate period. Generate
+separate choices for a supported contractual rollover, a valid ROFR match, an in-band recourse/discount offer, a
+separately supported negotiated agreement with recourse available, and turnback or remarketing. Apply the
+recourse band to the recourse/discount leg and the applicable maximum to the regulatory match. An adopted
+negotiated-rate alternative uses its own terms under §16.3.6. Report the timing and incremental money of each
+feasible choice. [TARGET] Under a pinned tariff, test a contractual rollover, a valid capped match, an ineligible
+public flag and an evidenced negotiated case. Normalize all bids to their actual billing bases.
@@ -4603,1 +4600,1 @@
-| INV-CAP-06 | ROFR eligibility is computed only from term and rate (284.221(d)(2)). A match is capped at the max rate. |
+| INV-CAP-06 | Record the supported contractual continuation and regulatory ROFR outcomes separately. Apply the effective instruments and cap the regulatory match at its applicable maximum (§16.3.5). |
~~~


---

<!-- from R1-cod2.md -->
## R1-cod2-16 Carry line geometry, custody volume and transmix on compatible bases

**Sections** §13.10 and §18.4

**Category** correctness · **Confidence** high

Geometry is at in-pipe conditions while custody is at a contract base. As a synthetic illustration, a 1,000 m³ geometric section filled with a fluid that expands by 2% from standard to line conditions holds about 980.39 standard m³. It cannot simultaneously hold 1,000 standard m³ merely by sharing a coordinate. Transmix remains material. The current equation subtracts it even if the cut has already entered a tank or delivery. This produces a false loss and potentially an invoice adjustment. Keep exact parcel conservation on each declared basis and close a measured residual against corroborating tickets and uncertainty.

~~~diff
diff --git a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -3483,10 +3483,8 @@
-**Batch parcels with exact volume** [DESIGN; D-16]. Parcel boundaries live in a **line-volume coordinate**
-V(m) = ∫₀^m A(s)·ds, the cumulative fill from the origin, held as exact integers in micro-m³ (or micro-bbl, with the
-exact conversion of §38) and in GSV at the tariff base (§14.5). Each step advances every boundary by ΔV = Q·Δt
-between injection and delivery points, which add or remove exact volume at their V. Geometry enters only when a
-parcel's length is needed for hydraulics, through the inverse of V(m), and never feeds back into the volumes. *Why:*
-tracking in length would round at every diameter change, and exact volume is what Batch's linefill and prorationing
-ledgers need (§18; B1 T8). *Alternative beaten:* a volume-of-fluid scheme on the mesh, which smears interfaces and
-conserves only to tolerance. The hydraulics is quasi-steady: each step solves L1 with the current layout of ρ and ν,
-moving pump operating points as heavy and light batches pass. B1's quickie gives a 33-day batch transit on a
-Keystone-like line [FACT, planning quickie, single run].
+**Batch parcels with exact volume** [DESIGN; D-16]. Maintain geometric line occupancy V(m) = ∫₀^m A(s)·ds at the
+L1 reference state and a separate custody/title amount for each parcel on its contract base. Pin reporting and
+tracking quanta, correction cards and a per-transfer conversion/rounding receipt. Integrate directional Q·Δt at
+the hydraulic basis, carry fractional displacement across steps and apportion indivisible quanta conservatively
+at offtakes. One event transaction updates split parcels, mixing cuts, pumps and tank or delivery receivers.
+EOS or volume-correction uncertainty remains explicit. The L1 incompressible approximation does not model thermal
+expansion as title movement. [TARGET] A two-diameter line with two grades and unequal custody corrections conserves
+parcel amount across a reversal, meter cut and restart, independent of step partition at fixed inputs.
@@ -5198,1 +5196,1 @@
-| INV-LIQ-01 | Batch conservation per segment-month: Σ tendered − Σ delivered − ΔLinefill − ΔTank − V_tmx − loss allowance (if the tariff has one) = measurement residual, inside the meter uncertainty band |
+| INV-LIQ-01 | Close the compatible-basis segment period as boundary tenders less outward transfers and the change in owned or held line/tank amounts. Each transmix cut has one destination leg or stays in inventory. Apply a tariff loss allowance only in a separate settlement schedule. Report the physical residual and its meter uncertainty. |
~~~


---

<!-- from R1-cod2.md -->
## R1-cod2-17 Replay nomination verification and joint proration before earning history

**Sections** §18.3.1 and §18.8

**Category** changed-feature · **Confidence** high

The plan's family can describe a simple two-pool example but cannot reproduce a pro-rata tariff with origin verification, a receiving constraint or a shared line. For a synthetic route through two constrained segments, awarding 60 at origin and 40 downstream cannot produce two independent binding nominations. Also distinguish nomination inflation from actual history accrual. It can win allocations before it alters history, while some history clauses are based on shipments. FERC's inquiry explicitly describes pro rata and history-based families. The CER Mainline profile gives a primary example with upstream, downstream and shipper verification. [FERC AD22-7-000, ¶¶2–5](https://www.ferc.gov/sites/default/files/2022-02/AD22-7-000.pdf), [CER Mainline nomination and verification procedures](https://apps.cer-rec.gc.ca/PPS/en/pipeline-profiles/enbridge-canadian-mainline).

~~~diff
diff --git a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -5104,14 +5104,11 @@
-**[DESIGN]** Batch encodes the rule as a parameterised family that covers all three precedents:
-
-  regular pool R_m = (1 − φ) · C_m,   new pool N_m = φ · C_m
-  a_s = min(n_s, R_m · H_s / Σ_{s' regular} H_s')   for regular s; any shortfall is redistributed iteratively
-  a_s = min(n_s, κ · C_m, N_m / |new shippers|)   for new s, with κ the per-new-shipper cap
-  unused new-pool capacity goes to regular shippers, if the tariff provides for it
-
-Here H_s is history over the base period, φ the new-shipper share and κ the per-new-shipper cap; Enbridge North
-Dakota is φ = 0.10 with κ falling from 0.025 to 0.01. Status changes and the lottery are tariff-clause parameters.
-Every allocation cites the clause that produced it (INV-LIQ-02).
-
-History is a gameable state variable, because nominating more earns more history. Tariffs add anti-gaming rules,
-such as penalties for nominating without shipping and limits on transferring allocations. These are encoded as
-clauses where they exist [U per tariff].
+**[DESIGN]** Keep submitted, verified, accepted and shipped quantities as separate records. An effective tariff
+recipe defines tenders by class, qualifying history from the stated measurement/contract vintage, shared route
+constraints, reserve and new-shipper rules, unused awards, caps and tie/lottery evidence. Apply the rule on the
+joint path and terminal-capacity graph. Use a single atomic award per valid nomination with a limiting-resource
+receipt. Revalidate cargo and receiving capacity at scheduling, and use the cited reallocation process if capacity
+or tenders change. A key-point apportionment percentage is an aggregate outcome.
+
+[DESIGN] Start with scoped pro-rata and regular/new-history pool recipes. Enable a specific recipe after matching
+its effective tariff, period and evidence. Freeze the inputs and source for history accrual independently of
+the raw submission. [TARGET] An inflating nomination that fails verification must not acquire history where the
+tariff accrues from shipped volume. Exercise a cross-segment bottleneck, an empty new pool and transfer restrictions.
@@ -5260,1 +5257,1 @@
-| GATE-LIQ-01 (= KA-LIQ-01, P7) | KA-LIQ-01 on the reality lane | if > 3 of 12 months miss, the rule-family encoding is wrong; fix it before M3 |
+| GATE-LIQ-01 (= KA-LIQ-01, P7) | Score the frozen 12-month public fixture. Keep a separate three-miss diagnostic for triage. | Require all declared comparable months within KA-LIQ-01's tolerance for the aggregate claim, with withheld months counted and explained. |
~~~


---

<!-- from R1-cod2.md -->
## R1-cod2-18 Value transport and release against the best usable alternative

**Sections** §15.3.1 and §15.3.4

**Category** changed-feature · **Confidence** high

The sum of positive daily spreads is a path exercise benchmark conditional on being able to exercise. The policy treats an existing reservation charge as avoidable through a temporary release even if liability stays in force. A synthetic incumbent paying 8 in either branch should keep capacity worth 5 if the available release nets 2. Likewise a marketer without timely gas procurement cannot monetize an unanticipated realized spread. Align valuation to earlier nomination, firm obligations and available bids, with an evidence trail suitable for a RecontractDecision. Section 284.8(f) establishes the continuing-liability default and net proceeds credit. [18 CFR §284.8(f), edition 2026-11-25](https://www.ecfr.gov/current/title-18/chapter-I/subchapter-I/part-284/subpart-A/section-284.8).

~~~diff
diff --git a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -4191,7 +4191,6 @@
-**[DESIGN]** The daily value of one Dth/d of firm capacity on the path is the spread option
-
-  v_hk = Σ_d E[ max(m_hk,d, 0) ]
-
-where the sum runs over the contract term. When the path is unconstrained, competition between holders drives
-basis b_kh,d = P_k,d − P_h,d down towards the variable cost P_h,d · f/(1 − f) + u. When the path is constrained,
-basis exceeds that cost, and the excess is a scarcity rent.
+**[DESIGN]** The positive daily net spread times deliverable entitlement is a benchmark with perfect daily
+exercise information. Price actual policies on the information available at nomination/release decisions.
+For each path and term, compare exercise, available substitutes, shortfall exposure, partial release and
+retention using the cited receipt/delivery entitlement, variable fee basis, position constraints and availability.
+Discount dated cash and keep currency and basis consistent. Report benchmark value and policy value separately.
+Let the market generator represent correlated supply, demand, congestion and outside options.
@@ -4202,2 +4201,2 @@
-v_hk enters the owner's value only through what shippers will pay at recontracting, inside [min, max] and the ROFR
-cap (§16.3.5), and never as a direct owner revenue line (INV-MKT-02).
+v_hk reaches the owner's recontracting decision through evidenced shipper willingness to pay under the applicable
+rate instrument (§16.3.5). It creates no direct owner revenue term (INV-MKT-02).
@@ -4246,2 +4245,2 @@
-| Renew at expiry or ROFR | renew if v_hk + v_reliability − (rate × MDQ × days) > V_alternative; matched to the max rate under ROFR | 549B quarterly diffs, keyless (OPEN-DLV-6; needs shipper identity, ΔE-2; OPEN-CAP-3); KMI's 7-year remaining life (B3 §1 #18) |
-| Release | release when E[v_hk,d] < the held-capacity cost and a buyer exists; prearranged versus biddable mix | 284.13(b) transactional postings: archival backfill only, after owner approval, since `OPEN-EBB-HARVEST` defaults to no collection (D-13, OPEN-DLV-8; MOR C008, C093) |
+| Renew at expiry or ROFR | Compare incremental term PV of keep, release, bypass and exit with matched rate, reliability and credit conditions. | 549B snapshots and independently matched tariff/agreement terms where available. |
+| Release | Compare net bid proceeds and retained recall value with foregone use or substitute cost. Common reservation liability cancels under the default in §284.8(f). | 284.13(b) transaction vintages when admitted under D-13, otherwise synthetic regimes. |
~~~


---

<!-- from R1-cod2.md -->
## R1-cod2-19 Calibrate regulatory resets on exposure cohorts and use comparable returns

**Sections** §19.7.2 and §19.9

**Category** robustness · **Confidence** high

Substituting a 10% total-capital return for a 10% earned equity return is dimensionally misleading even though both are percentages. Interest and capital structure change the comparison, which can flip an estimated rate-reset hazard. The historical four-event check also cannot estimate calibration by itself and is exposed to reuse of the same events in model selection. Keep that fixed gate and add a temporal challenge, with the whole at-risk population. Scope moratoria to the actions and periods each agreement covers. A generic moratorium flag must not zero unrelated triggers or a regulator action outside its terms.

~~~diff
diff --git a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -5543,4 +5543,6 @@
-- M_i(t) = 1 inside a settlement moratorium; x_shipper is shipper concentration and protest history; x_regime is
-  the policy state, such as a 2018-style tax action.
-- R4's H-RATE states that the hazard rises with earned ROE above allowed. The covariate is the staff-comparable
-  ROE where KA-RB-GAS supports it, and otherwise the labelled total-capital ROR interval (§19.8.5).
+- M_i(t) applies only to a cause and party barred under the cited settlement provision and effective interval.
+  Represent complaint, Commission action, owner filing and exogenous regime change as separate event processes.
+  Record any events for which the settlement scope is unresolved.
+- R4's H-RATE uses a comparable excess-return covariate. Subtract an allowed equity return only from a comparable
+  staff-equity estimate admitted by KA-RB-GAS. A total-capital ROR interval is a separate feature with a same-basis
+  benchmark, or `unknown` when unavailable. Never insert it in the equity equation.
@@ -5980,2 +5982,6 @@
-- **GATE-TRF-02 (HAZARD).** In a 2013–14 hindcast, at least 3 of the 4 cases from 2016 rank in the top decile. If
-  fewer than 2 rank in the top quintile, the screen-based hazard is killed.
+- **GATE-TRF-02 (HAZARD).** Keep the original 2016 rank and kill thresholds as a historical challenge. Before
+  producing real-data probabilities, freeze a prospective or disjoint rolling-origin panel of at-risk
+  filer-periods, at each historical information anchor. Include non-events, censoring, relevant cause,
+  mergers and common event dates. [TARGET] Beat a cause/era baseline by a preregistered practical margin on a
+  proper probability score, with calibration intervals and event and non-event counts. Otherwise retain
+  `Elicited` or `ModelledUncalibrated` scenario intervals and the D-39 CosShadow dependency cap.
~~~


---

<!-- from R1-cod2.md -->
## R1-cod2-22 Identify the target disclosure by quantity, cycle and source vintage

**Sections** §15.8 and §19.8.7

**Category** correctness · **Confidence** high

Under D-26, a Timely schedule only discloses an ID3 schedule if it already reveals the registered observation as defined. A nominal posting deadline is also not proof of release. A forecast timestamp may need to satisfy the earlier gas-day start anyway, and the two independent checks must remain visible. The forecast table currently lists Form 3-Q/6-Q fields without concepts or interval semantics and sets a generic June 1 date for July movement filings. A deadline rule needs clocks attached to the actual target. Keep prospective proof and family eligibility as explicit tests. FERC calls Page 700 an annual schedule. [FERC oil reporting forms and deadlines](https://ferc.gov/general-information-1/oil-industry-forms).

~~~diff
diff --git a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -4316,7 +4316,6 @@
-- **GATE-MKT-01** (reality-lane skill) [TARGET]. Hub registers D-26 forecasts of two series: the EIA weekly storage
-  change, and a CER daily series that passes D-14's persistence-headroom test: Viking Emerson I (SYS-GAS-2,
-  provisional, with `OPEN-SYS-GAS-2-FALLBACK`). Each counts only if committed before its target period starts and
-  before the observation's earliest public disclosure; for EBB flow targets, prior-day Timely and Evening postings
-  count, and a later snapshot never restarts the clock (D-26, §19.8.7).
-  The forecasts must beat persistence on median CRPS over ≥ 26 weekly resolutions, and planted controls must fail.
-  If they do not, Hub stays a scenario generator only and publishes no forecast-skill claim.
+- **GATE-MKT-01** (reality-lane skill) [TARGET]. Register the EIA weekly storage change and a CER daily
+  series admitted under D-14, with Viking Emerson I provisional. Apply both D-26 cutoffs independently
+  using actual disclosure evidence and the preregistered identity rule (§19.8.7).
+  Beat persistence on median CRPS with planted controls failing. Keep the first ≥ 26 weekly resolutions
+  as an interim diagnostic and apply D-26's ≥ 35 independent eligible resolutions per family/year for a
+  qualified family claim. Score daily and weekly families separately.
@@ -5810,6 +5809,6 @@
-**EBB scheduled-quantity targets** (Hub Q-MKT-04 flow forecasts; Gasday cycle data, §17.7). For a point and gas day
-D, the prior-day Timely and Evening postings (scheduled quantities issued 5:00 p.m. and 9:00 p.m. CCT on day−1,
-§17.3.1) count as disclosure under the identity rule, so a commitment must precede the first of them, not merely the
-9:00 a.m. gas-day start. Intraday re-postings, later OAC snapshots and archived pages never restart the clock. For
-the CER daily series the source-channel search also covers the operator's EBB and any mirror; whether an EBB posting
-discloses the CER observation is decided by the preregistered identity rule, never after the fact.
+**EBB scheduled-quantity targets** [DESIGN, D-26]. Freeze the intended operator, point, gas day, cycle or other
+schedule statistic, revision rule and the UTC start of the period whose value is measured. Search every registered
+channel for the earliest public disclosure of that exact observation. Treat a Timely, Evening or intraday posting
+as a candidate disclosure, using its actual timestamp and resolving identity rather than the scheduled deadline.
+For CER physical throughput, an EBB scheduled quantity stays a separate observation unless evidence under the
+registered identity rule establishes that it already reports the target. A later mirror never restarts the clock.
@@ -5822,2 +5821,2 @@
-| Q1 2027 3-Q/6-Q values; calendar-2027 Page 700 and p.520 | the same cohorts | 2027-01-01 | the 2027 3-Q/6-Q and the 2028 annual filings | counted |
-| 1 July 2027 ceiling filings: which carriers take the full increase | all index filers | 2027-06-01, before the filing window opens | July 2027 tariff filings | counted |
+| Q1 2027 3-Q/6-Q observations and annual 2027 Page 700 / p.520 | Freeze form, concept, context, quarter versus YTD, cohort and source availability before commitment. | before each registered target period starts and before first disclosure | preregister the quarterly concept and the annual 2028 filing independently | eligible if D-26 passes |
+| July 2027 full-headroom filing decision per indexed movement | Freeze the D-11 movement roster and explicit observation interval. | before the interval starts and before first public disclosure of the same decision, whichever requires earlier proof | filing, dated basis change or documented no-filing outcome at the frozen surveillance cutoff | eligible if D-26 passes |
~~~


---

<!-- from R1-cod2.md -->
## R1-cod2-23 Record effective rate events using the governing notice path

**Sections** §19.6 and §19.9

**Category** correctness · **Confidence** high

The draft says only an order establishes effectiveness, then uses that premise to select billing and refund dates. The federal rules include notice-driven paths and refund exposure while a rate is in effect pending disposition. Filing a requested date alone is also insufficient evidence. Version the events that permit charging and keep statutory, ordered and actual cash dates separately. The D-02 hard-false flag stays in every output. [NGA §4(d)–(e), 15 U.S.C. §717c](https://www.govinfo.gov/content/pkg/USCODE-2024-title15/html/USCODE-2024-title15-chap15B.htm), [18 CFR §154.206 in the 2024 CFR](https://www.govinfo.gov/content/pkg/CFR-2024-title18-vol1/xhtml/CFR-2024-title18-vol1-chapI-subchapE.html), [18 CFR §342.3(a), 2025 CFR](https://www.govinfo.gov/content/pkg/CFR-2025-title18-vol1/pdf/CFR-2025-title18-vol1-sec342-2.pdf).

~~~diff
diff --git a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -5454,3 +5454,6 @@
-**The legal-status lattice** (D-07): `filed → accepted | suspended → effective subject to refund → final |
-vacated/remanded`, with `settled` as a final state that carries a moratorium. Every `TRF-`, `RC-` and `oic_` record
-carries its state bitemporally. A value that depends on a non-final state inherits the refund exposure as a Claim.
+**The legal-status lattice** (D-07) carries filing and disposition history separate from chargeability by date.
+[DESIGN] Store notice and proposed, authorized and actual effective dates with the applicable rule, docket milestones,
+stay, suspension, amendment, supersession and refund scope. A chronology resolver checks the operative route
+including the notice path supported by 15 U.S.C. §717c(d)–(e), applicable oil filing and notice requirements under
+18 CFR §342.3(a), or an explicit order. If required evidence is incomplete, preserve the filing and withhold the
+effective-rate calculation. A value that depends on pending disposition carries refund exposure separately.
@@ -5949,3 +5952,5 @@
-**The flag rule for Tariff outputs.** Every Tariff and Ratebase output carries `tariff_effectiveness_claim: false`
-among the ten D-02 flags. That a rate is in effect is a LegalFact status that only FERC orders establish (P2 §6.5,
-§8.4). A render quotes the `TRF-` legal state from the D-07 lattice and never asserts it (FPLINE-REF-307).
+**The flag rule for Tariff outputs.** Every Tariff and Ratebase output carries `tariff_effectiveness_claim: false`.
+A render attributes the published `TRF-` state and date evidence under §19.6 to the issuer and cites the rule or
+order that governs. Apply the wording lint (FPLINE-REF-307) to every render.
+[TARGET] Exercise a notice-driven rate, explicit suspension and later refund, and a proposed effective date
+superseded by an amended filing. Verify the status and bill vintages at each anchor.
~~~


---

<!-- from R1-cod2.md -->
## R1-cod2-27 Close the quality bank from conserved assays and the filed settlement key

**Sections** §18.3.5 and §18.8

**Category** correctness · **Confidence** high

Blending API gravity linearly confuses a nonlinear density transform with the conserved quantity. A sulfur mass fraction also cannot be averaged by volume across different densities. For equal standard volumes at densities 800 and 1,000 kg/m³ and sulfur mass fractions 0 and 2%, the mixture is 20/1,800 = 1.111…%. The volume-weighted calculation gives 1%. A pricing formula can be balanced while using the wrong physical quality. Keep measured common-stream assays and economic equalization separate. Actual tariffs can be substantially richer than a two-factor linear formula. [FERC Petro Star quality-bank order, ¶¶1–10](https://www.ferc.gov/sites/default/files/2026-01/PetroStarInc.pdf).

~~~diff
diff --git a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -5171,10 +5171,6 @@
-When the streams that shippers tender are commingled, each shipper receives the common-stream quality rather than
-its own. A quality bank settles the difference in money. **[DESIGN]** Over shippers s with volume V_s and quality
-q_s, the common-stream quality is q̄ = Σ V_s q_s / Σ V_s, and with a value function v from the tariff:
-
-  QB_s = V_s · (v(q_s) − v(q̄))
-
-If v is linear in q, Σ_s QB_s = Σ V_s v(q_s) − (Σ V_s) · v(q̄) = 0 exactly. That is INV-LIQ-03, "the quality bank
-nets to zero" (MOR P03 C12). If v is non-linear, for example tiered sulfur penalties, the residual is not zero by
-construction. The tariff must then say who bears it, and a residual without a cited key refuses (FPLINE-REF-155).
-Keystone's quality-specification and quality-bank text was not read (OPEN-LIQ-1).
+**[DESIGN]** Bind the quality-bank pool, incoming and outgoing ownership, assay basis and disposition to the
+filed method and measurement vintages. Carry compatible standard volume, mass and component amounts. Freeze
+the tariff's measured or reconstructed common-stream basis, calculate conserved quality where admissible,
+then derive display metrics such as API gravity. Use the tariff's pricing basis, adjustment rule and
+residual/rounding recipient for money. Reconcile line/tank timing and missing parties before settlement.
+Quantity closure and zero-sum monetary clearing are independent checks. Keep OPEN-LIQ-1 for Keystone.
@@ -5257,1 +5253,1 @@
-| KA-LIQ-02 | A hand-built quality bank with linear v (5 shippers) | Σ QB = 0 to ±$0.01 |
+| KA-LIQ-02 | Hand-built linear settlement, unequal-density sulfur case, and a nonlinear filed-method fixture with rounding and a corrected assay | [TARGET] Match independently computed quality and exact money postings at tariff precision. Refuse a missing applicable residual key. |
~~~


---

<!-- from R1-cod2.md -->
## R1-cod2-29 Make Tariff consume the single cash convention and release rule

**Sections** §19.7.4

**Category** cut/merge · **Confidence** high

The objective subtracts expected reductions from cash without specifying whether invoices already include them. For synthetic gross receipts of 100 and a reset of 10, booked cash of 90 with another 10 subtracted scores 80. That makes a rejected action seem cheaper or a valid filing worse. D-24 already settles the accounting convention, and B7 D-21 and Part IV own the release gate. Replace this 37-line duplicate with the domain interface. This also resolves the paragraph's ambiguity between the scripted manager and D-21's strongest eligible null.

~~~diff
diff --git a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -5571,37 +5571,9 @@
-  J = E[ Σ_t δ^t CF_t ] − E[ Σ_t δ^t ΔR_t | λ ]
-
-ΔR_t is the prospective rate reduction implied by a reset path drawn from the sealed `RegHazard` law, plus refund
-liability while a rate is effective subject to refund (D-24).
-- **State** carries refund reserves and interest, the adjusted rate base, ADIT, make-up credits and deferred returns.
-- **The continuation value K** spans the 6+3-month correction window, with a planning minimum of 2 years for NGA
-  §4(e) refund tasks.
-- Excess over COS is value with a hazard, never a violation and never a cap (INV-TRF-02).
-- Shipper value is scored in its own column and never summed into J (B3 §8.4).
-- KPIs (utilisation, LAUF %, fuel %) are never objective terms. Their shadow prices are published (B3 §8.4).
-- The null manager renews at expiring terms, files nothing and builds only committed projects. Its J is the baseline
-  for the management delta.
-- **Ranking** (D-21, B7 FINAL) [TARGET]. ΔV = V_agent − V_null, with paired CIs on common seeds, reported as an
-  interval G = [G_lo, G_hi] with ≥ 24 confirmation seeds per cell. A pairwise decision, `KILL-RLPIPE` included, is
-  stable only if ≥ 80% of locked qualified cells, and ≥ 8 cells, vote forward in both full runs (each cell counted
-  once on the intersection) with zero reverse votes in either run; `KILL-RLPIPE` also needs ≥ 80% of all prespecified
-  cells. It needs no minimum panel, so another arm's D-23 failure does not remove it. Every pair a published total
-  order implies must pass the same preregistered both-run pairwise rule in the implied direction, and all such pairs
-  enter the release error allocation. A failing implied pair withholds the total order; standalone comparisons
-  publish only under their own registered passing rules (F72). Panel W (≥ 0.6 across members, ≥ 0.9 within each
-  qualified cell) is an additional gate only for a published ordering of ≥ 4 arms, computed over exactly those arms.
-- **Conduct** (D-21, F74, F77, F79). Every auxiliary episode is D-23-audited before the qualification mask locks, and
-  both scored runs before any economic result opens. Infeasible payoffs enter none of: the feasible-policy means and
-  lower bounds (`H_lo,ref`, `H_lo`), candidate outcomes and gains in G, null and reference selection, and W. A
-  failing policy is ineligible for those without any seed being dropped from its mean. Every upper-bound seed is
-  kept, and relaxed solutions are audited and labelled with the constraints they relax. `H_hi` uses a proved upper
-  bound over a superset of admissible policies, or a new validated solve after tightening that superset; a relaxed
-  payoff never establishes feasible-policy performance, and an unresolved bound leaves the cell unqualified. A
-  recorded D-23 violation anywhere in the candidate's feasible-policy evidence (auxiliary episodes and both scored
-  runs, unqualified cells included) fails `KILL-RLPIPE` at once and blocks its G and rank; the failed cell stays in
-  the all-cell denominator (F60, F62, F66, F68). `OPEN-GYM-STAT-1` (carried): the full release rule must be
-  calibrated under common cell shocks and the shared exogenous run panel, and until then claims stay confined to the
-  registered generator family.
-- **The pilot** runs 12 cells × 24 one-year windows opened at dated D-38 events; Tier O is scripted, so agents act
-  at C, R and L. The cap is 500,000,000 tokens per arm; 10,000 tokens a call is a design ceiling, 20,000 would cost
-  829,440,000 (12 cells), break-even is 12,056 a call before retries, and charged tokens are measured on B2 T1
-  first. The pilot is expected to stay unranked on current evidence (F69).
+**[DESIGN, D-40]** Tariff provides dated owner cash lines, rate terms and any signed refund, interest, deferred
+balance and pending reset inputs with their evidence and capture references. The score uses D-24's pinned cash
+convention and actual post-continuation state. Include a reduction or refund once, recognizing amounts already
+in booked cash and separate unbooked effects. D-24 governs the continuation and residual. Keep shipper value in
+its own column, and KPIs as diagnostics.
+
+The script that renews at expiring terms, files nothing and builds only committed projects is a baseline candidate.
+For publishable comparisons, the D-21 selection, paired estimates, conduct, interval G, stability, pilot and
+budget rules are owned by Part IV and binding B7 FINAL. OPEN-GYM-STAT-1 governs release.
~~~


---

<!-- from R1-cod2.md -->
## R1-cod2-30 Keep one written contract for Viking promotion and the fuel null battery

**Sections** §11.14, §13.19 and §19.8.7

**Category** cut/merge · **Confidence** high

The plan repeats Viking's proviso, fallback and fuel panel across Alignment, Linepack, Prover, Hub and Ratebase. Assembled fragments can acquire conflicting gate interpretations. Give the binding D-14 slot/promotion contract one domain pointer, keep the graph and forecast consumers focused on their own evidence and retain the independent freeze and unfilled slot semantics. This replaces 25 lines in two peripheral repetitions and keeps the applicable null contract tied directly to FINAL.

~~~diff
diff --git a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -2784,13 +2784,3 @@
-**Viking is provisional** [FACT and DESIGN, D-14]. On the posted constant 37.500 GJ/10³ m³ basis, its 80.66%
-minimum quarter (2025 Q1) clears 80% by 0.66 pp. That margin fails at an adverse heat-basis error of only 0.82%
-(37.193 GJ/10³ m³ = 37.500 × 80/80.66), so energy parity waits for an independently bounded matched heat basis
-(OPEN-VIKING-HEAT). Viking's EBB moved to Trellis from gas day 2025-12-01, and `oneok.com/vgt` returns a 301 redirect
-[FACT, P6 §46]; earlier free EBB history is probably unavailable [HYP]. The fallback (OPEN-SYS-GAS-2-FALLBACK) has
-two triggers: a heat-margin failure under OPEN-VIKING-HEAT, or 12 consecutive months without forward free EBB
-harvest under D-13's approved posture. Before any fallback result is opened, the candidate roster is frozen and
-logged in ranked order, with its tie-break and exact data and test windows. On a trigger, only the first roster
-candidate passing the full D-14 boundary, forecast-headroom and station-fuel contracts (§13.19) is promoted. With no
-frozen ranking or no passing candidate, SYS-GAS-2 is recorded as unfilled. The gap does not block the manufactured
-M3 path on SYS-HYD-1. Every pilot result is re-run on the frozen series before it qualifies a system. Network
-reconstruction procedures (Survey §48) emit events and control points into this register. They never write a
-compiled graph.
+[DESIGN] Survey emits source facts, events and control points for the selected D-14 slots. Alignment consumes
+the logged SYS-GAS-2 status, heat-basis check and frozen fallback selection under B7 FINAL D-14 and §13.19.
+An unfilled slot leaves SYS-HYD-1 independently eligible. Authors and consumers use compiled topology through §11.6.
@@ -5826,12 +5816,5 @@
-**Daily throughput series** qualify only with headroom: 1-day persistence MAPE > 3% or 30-day > 10% (D-14). Viking
-qualifies at 8.81% and 60.40%, provisionally: its EBB moved to Trellis from gas day 2025-12-01 [FACT], earlier free
-EBB history is probably unavailable [HYP, P6], and its heat margin is 0.82% (failure point 37.193 GJ/10³ m³,
-`OPEN-VIKING-HEAT`). **Fallback** (D-14, B7 F73, F78). The trigger is either a heat-margin failure under
-`OPEN-VIKING-HEAT` or 12 consecutive months without forward free EBB harvest under D-13. Before any fallback result is
-opened, the candidate roster is frozen and logged in ranked order, with its tie-break and exact data and test windows.
-The slot passes only to the first roster candidate that passes the full D-14 boundary, forecast-headroom and
-station-fuel contracts. Station fuel requires each of the five nulls to fail in at least two of the three holdout
-years (the years may differ by null), the candidate to pass in at least two, and the candidate to beat the best null
-by the preregistered paired margin on a valid full panel. With no frozen ranking or no passing candidate, SYS-GAS-2 is
-recorded unfilled after the trigger; the gap does not block the manufactured M3 path (SYS-HYD-1). The owed roster is
-`OPEN-SYS-GAS-2-FALLBACK`. Alliance (SYS-GAS-1) is excluded from forecast qualification.
+**Daily throughput series** [DESIGN]. Read the selected-slot and persistence-headroom decision from the D-14
+qualification receipt (§13.19, OPEN-SYS-GAS-2-FALLBACK). Register a named series against its own admitted
+volumetric or energy target, retaining the selected slot, match uncertainty and provisional status. Apply
+D-26 first-disclosure and target-period tests to each registration. Withhold the named lane when the slot
+remains unfilled. Manufactured verification proceeds on SYS-HYD-1.
~~~


---

<!-- from R1-cod2.md -->
## R1-cod2-31 Gate scheduling replay on complete pre-cycle inputs

**Sections** §17.7–§17.9

**Category** robustness · **Confidence** high

An archive of aggregate scheduled quantities is the answer to an output parity question. It cannot show that the hidden nominations, confirmations, release conditions or exception notices would lead to that answer. A replay that seeds itself with final schedules can hit the 95% target without implementing the allocator. Preserve the historical observation parity lane, and require a complete cutoff-bound oracle for scheduler qualification. Keep nonpublic records and owner-approved collection on their existing lanes.

~~~diff
diff --git a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -5021,1 +5021,1 @@
-| GATE-SCHED-03 | Replay of 90 days of GTN EBB scheduled quantities, an archival fixture (MOR C008, C093) | the replayed schedule matches posted scheduled quantities at ≥ 95% of point-cycles, with mismatches classified [TARGET] |
+| GATE-SCHED-03 | Freeze a 90-day GTN observation panel where permitted by D-13. Check published schedule quantities, timing and schema. For a separate allocator replay, require pre-cycle nominations, confirmations, eligible rights, capability/derates, carried schedules and applicable rule editions at the information cutoff, with posted results withheld. | [TARGET] ≥ 95% of point-cycles on each claimed comparable lane, with input-eligible and published denominators, missingness and discrepancies. Use complete synthetic schedules for allocator qualification when the archival inputs are unavailable. |
@@ -5029,1 +5029,1 @@
-| M3 | the GTN archival replay (GATE-SCHED-03); Keystone hands off to Batch (§18) |
+| M3 | Run the complete synthetic scheduler continuation. Report the GTN archival lane as pass, fail or unavailable under GATE-SCHED-03 and D-13. Keystone hands off to Batch (§18). |
~~~


---

<!-- from R1-cod3.md -->
## R1-cod3-16 — Price a feasible storage policy with inventory continuity

**Sections** §§20.1–20.2, 20.4–20.5. **Confidence** high. **Category** changed-feature.

Re-optimization along fully revealed prices gives a perfect-information upper bound. With a seller choosing today to pay a fixed injection cost and tomorrow's price equally likely to be high or low, the hindsight optimizer injects only in the high state. An agent must decide before seeing tomorrow. An unconstrained ending inventory also lets both policy and LP sell inherited gas as apparent profit. Finally, held rights sum across holders while deliverability is a shared field constraint.

```diff
@@ -6059,4 +6059,6 @@
-**Value.** Intrinsic value is an LP on the forward curve: maximise Σ_d (P_d · (wd_d − inj_d)) − variable costs,
-subject to the ratchets and inventory bounds. Extrinsic value comes from re-optimising along Hub's `MarketDraw` paths
-(INV-MKT-01). Both values go to the capacity holder's column unless the owner holds the capacity or has
-market-based authority with a cited clause (INV-STOR-03).
+**Value [DESIGN].** Optimize intrinsic dispatch on the anchored forward curve with beginning inventory, fuel,
+dated availability, contract and shared field constraints, and an ending inventory return or settlement term.
+Use an LP for compatible ratchets and a piecewise formulation where the tariff requires discrete bands.
+Estimate extrinsic value as the paired gain of an executable policy that re-optimizes only on newly observed
+prices. Retain full-path optimization as a labeled upper bound. Settle park-and-loan returns and inventory
+title at the same horizon. Attribute holder and owner cash to the governing deal terms (INV-STOR-03).
@@ -6113,1 +6115,1 @@
-| INV-STOR-02 | Filed ratchets ≤ the physical deliverability Claim, and scheduled withdrawal ≤ W_max(x) |
+| INV-STOR-02 | Each schedule respects its filed ratchets and aggregate injections and withdrawals respect the field's qualified coupled envelope. Keep a discrepancy if filed rights exceed current physical availability |
@@ -6142,1 +6144,2 @@
-value is spread × min(capacity, ratchets), exact; **KA-CRYO-01**, the DR ethane arithmetic, $6,880 and −$20,120 a
+value is spread × min(capacity, ratchets), exact, with fixed terminal inventory. Add a two-branch pre-price
+commitment case and competing holders at a field limit [TARGET]; **KA-CRYO-01**, the DR ethane arithmetic, $6,880 and −$20,120 a
```

