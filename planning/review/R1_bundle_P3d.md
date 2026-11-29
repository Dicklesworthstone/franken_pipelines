# Round 1 items routed to P3d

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
## R1-cc2-04 — RecoveryLink: integrity spend timing to rate recovery (D-39 item 7)

- **Sections:** §19.7.3, §26.3 (the `igp_` row), D.7 and §52.3.
- **Category:** feature. **Confidence:** medium.

**Analysis.** D-39 orders the commercial objects, and item 7 is "the link from integrity-spend timing to rate
recovery". D-12 M4 includes "rate recovery and capital allocation", and §55.7 repeats it. Yet the plan holds this link
only as:
- a free-text field "recovery path (base rates, PL15-1 tracker, at risk)" in the §26.3 `igp_` row;
- a sentence in D.7;
- one mention in §20.2 (line 6081).

Nothing in the plan computes regulatory lag, the accounting class of a spend, or the prudence risk. This is one of the
few levers where the owner keeps the money after D-38. §29.3 records B2 Q4's planning quickie: $1 of capex admitted
to rate base is worth +4.6 to +13.8 ¢ at a 50–150 bp spread, but costs about 24.9 ¢ under 3 years of lag and 30 ¢
under a 30% disallowance risk [FACT about the computation]. §37.5's axis attribution shows the sign depends on the
regulator. An agent that is to manage integrity capital needs that arithmetic as a record. It cannot be left as a
field.

The link is also where the worst exploit would live: timing floor work to suit recovery. The rules make KILL-HOOP-1
cover every `rcl_`-bearing alternative, so recovery timing can never move a floor action.

**How it could fail.** The prudence interval may never calibrate, because there are few public disallowance cases.
That is why it stays `Elicited` and the gate is K-type: it checks the arithmetic, not a forecast.

```diff
@@ §19.7.3, after the CaptureAttribution table (before line 5569) @@
 | Pass-through | 0 | none | penalties (§17.3.6); release credits; refunds |
 
+**RecoveryLink (`rcl_`; D-39 item 7)** [DESIGN]. Every integrity or sustaining spend line in an `igp_` or `cpg_`
+alternative carries one `RecoveryLink` with five fields:
+1. Its accounting class, capitalized or expensed (§25).
+2. Its recovery path:
+   - base rates at the next §4 filing;
+   - a tracker or surcharge, where the tariff has one, under the PL15-1 policy (J.5);
+   - a negotiated or market-based rate;
+   - or at risk.
+3. The expected date of the reset that would recover it, from `RegHazard` (`rhz_`, which carries the moratorium
+   state).
+4. The regulatory-lag present value: the spend minus the present value of the recovered revenue requirement, at
+   D-24's provisional rate with the three-rate sign check.
+5. A prudence-disallowance interval, `Elicited` until calibrated.
+
+Its value enters D-40's objective through CaptureAttribution, never as a term of its own. Three rules bind it:
+- Recovery timing never moves, defers or downranks a floor action (D-03). An alternative that gains only by deferring
+  floor work refuses with 402, and KILL-HOOP-1 covers every `rcl_`-bearing alternative.
+- Added integrity work earns only what its recovery path pays, after lag and prudence. Gold-plating pays only as far as
+  the sealed regulator persona's prudence review allows (B2 Q4; §37.5's axis attribution).
+- In the gym, the regulator's prudence and lag are already sealed Shadow axes (§19.10). Tracker approval joins
+  them, and the agent never reads any of them.
+
+GATE-TRF-05 (M4) tests it.
+
@@ §26.3, the `igp_` row (line 8410) @@
-| `IntegrityProgram` (`igp_`) | Assessment cycle; ILI results; regulatory clock | Floor plus added digs, inspections or pressure reductions; accelerated replacement | floor actions from the operator's procedure inputs (D-03); recovery path (base rates, PL15-1 tracker, at risk) | ILI before a dig program | Floor-only |
+| `IntegrityProgram` (`igp_`) | Assessment cycle; ILI results; regulatory clock | Floor plus added digs, inspections or pressure reductions; accelerated replacement | floor actions from the operator's procedure inputs (D-03); `rcl_` RecoveryLink per spend line (accounting class, recovery path, lag PV, prudence interval; §19.7.3) | ILI before a dig program | Floor-only |
@@ D.7 (line 16841) @@
-recovery path (base rates, a PL15-1 tracker, or at risk) is a field of the record.
+recovery path (base rates, a PL15-1 tracker, or at risk) is the spend line's `RecoveryLink` (`rcl_`, §19.7.3), with its lag PV and prudence interval.
@@ §52.3, after GATE-TRF-04 (line 14007) @@
 | GATE-TRF-04 [GATE-TRF-LEGAL] | §19 | K · legality as refusals (D-23) | ≥ 10 unlawful strategies (B3 §7) | Each refused with a typed 7xx reason; none in any scored episode | M2 | Family not scored |
+| GATE-TRF-05 | §19 | K · integrity spend to rate recovery (D-39 item 7) | A fixture of ≥ 10 hand-computed spend lines across the base-rate, tracker, negotiated-rate and at-risk paths | Lag PV and refund interest exact to the cent; KILL-HOOP-1 passes on every `rcl_`-bearing `igp_` alternative [TARGET] | M4 | `rcl_` values shown as `screen-only` |
```

---


---

<!-- from R1-cc2.md -->
## R1-cc2-08 — Per-section OPEN subsections become id pointers; §54.4 lists only open rows

- **Sections:** the OPEN subsections listed below, §54.1, §54.4 and the §44.3 `open list` row.
- **Category:** cut/merge. **Confidence:** medium-high. **Lines saved:** about 230.

**Analysis.** Every OPEN item is recorded twice: once in prose in its section's OPEN subsection, and once as a row in
§54.4. §54.4 has 131 rows: 72 open, 31 resolved and 28 aliases [FACT about the count; a script over §54.4]. The
prose copies drift: for example, §28.11's OPEN-FILE-2 and §54.4's row word the same item differently.

`open.toml` (IW-11) is the registry, and `fpline open show` serves the history. The plan needs one rendered list of
open rows (R1-cc2-06), plus a one-line pointer in each section.

Resolved items whose resolution text carries design have to move into the section body before their row goes. The
clearest case is OPEN-HYD-3, whose resolution specifies the tabulated GERG world EOS. A design must not live only in
an OPEN record. §5.2 and §57.8 are handled in R1-cc2-09.

| Subsection | Lines | Lines now | Lines after |
|---|---|---:|---:|
| §10.8 | 2339–2360 | 22 | 3 |
| §11.17 | 2827–2838 | 12 | 2 |
| §12.16 | 3193–3208 | 16 | 2 |
| §13.21 (move OPEN-HYD-3's EOS design into §13 first) | 3782–3802 | 21 | 8 |
| §14.18 | 4129–4144 | 16 | 2 |
| §15.10, §16.11, §17.10, §18.10 | 4338–4344, 4700–4710, 5033–5045, 5272–5279 | 39 | 8 |
| §19.8.11 | 5924–5934 | 11 | 2 |
| §25.16, §26.14, §27.14, §28.11 | 8308–8325, 8669–8679, 9010–9022, 9255–9265 | 53 | 8 |
| §37.9 | 10772–10796 | 25 | 3 |
| §54.4, resolved and alias rows | 14489–14629 | 59 | 0 |
| **Total** | | **≈ 274** | **≈ 38** |

The total saving is about 236 lines. With a margin for design text that has to move into section bodies, I claim
about 230. The other mixed subsections (§6.13, §21.15–§24.8, §38.11, §46.14, §50.9, §51.11) keep their tests and
milestones; only their OPEN bullets become pointers.

**How it could fail.** A section reader loses the question text. `fpline open list --section` serves it in one call,
and the rendered §54.4 keeps it in the plan.

```diff
@@ §28.11, the example; every subsection in the table gets the same shape (lines 9255–9263) @@
-### 28.11 OPEN items
-
-- **OPEN-FILE-1.** Canadian filings (CER financial surveillance and toll filings) are not mapped; they enter when a
-  Canadian system is in scope.
-- **OPEN-FILE-2.** PHMSA F 7100.2-1 and F 7000-1.1 part letters must be read from the data dictionaries before
-  GATE-FILE-03.
-- **OPEN-FILE-3.** The final status of the GHGRP rescission and the Subpart W suspension proposal (IW-08 watch).
-- **OPEN-FILE-4.** Naming real pipelines in investor-channel outputs is `OPEN-NAMING-PUBLIC` (owner, §D-I); the
-  default is stable unnamed IDs, with the named internal packet as the record of acceptance (D-12).
+### 28.11 OPEN items
+
+Open: OPEN-FILE-1 to OPEN-FILE-4, as §54.4 states them (`fpline open list --section 28`).
@@ §54.4, resolved and alias rows; examples (lines 14489, 14490, 14492) @@
-| OPEN-CORE-1 | Against D-01: many effect families have no 49 CFR "qualified individual" | Lead | ADR to D-01 | The role the operator's RoleRegistry names (§6.6) | M1 | Resolved (lead): accepted |
-| OPEN-CORE-2 | Does Part 358 bind AI agent principals? | Counsel | OPEN-011 | As OPEN-011 | — | → OPEN-011 |
 | OPEN-CORE-3 | Which regulation anchors `custody_transfer_certified`? | §14 | A primary measurement rule, read | Flag kept false (D-02) | M1 | Open |
-| OPEN-CORE-4 | Should `tariff_effectiveness_claim` be a tenth hard-false flag? | Lead | ADR to D-02 | — | Assembly | Resolved (lead decision 1): yes, the tenth flag; one spelling `return_to_service` |
@@ §54.1, the reading notes (line 14434) @@
-with the resolution. Those rows stay in the register, because the closing record cites them (§54.5).
+with the resolution. Those rows stay in `open.toml`, because the closing record cites them (§54.5); §54.4 renders only open rows, `fpline open show <OPEN-id>` serves the rest, and each section's OPEN subsection is a one-line pointer.
@@ §44.3, `open list` (line 12135) @@
-| `fpline open list [--owner] [--blocking M]`; `open show <OPEN-id>` | read | none | GSL | §54 (IW-11) | M0 |
+| `fpline open list [--owner] [--blocking M] [--section <n>] [--status open\|resolved\|alias]`; `open show <OPEN-id>` | read | none | GSL | §54 (IW-11) | M0 |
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
## R1-cc2-10 — Stamp's filing register gains rate, certificate and tariff filings

- **Sections:** §28.2.
- **Category:** feature. **Confidence:** medium.

**Analysis.** §28.2 lists only periodic reports: the FERC forms, PHMSA, EIA, Subpart W and the SEC. The filings that
move owner money at D-38's position events have no renderer:
- the NGA §4 rate-filing package (WF-02);
- the §7(c) certificate application (WF-05) and the §7(b) abandonment application (WF-09);
- tariff and compliance filings, including the oil index filing.

The plan already models their substance:
- §19.5 covers the test period, 154.303 [V-eCFR];
- `red_`, `oss_`, `fid_` and `abn_` record the decisions;
- the 157.18 exhibits appear in `abn_`;
- 342.3 indexing is covered.

`fpline tariff ratecase prepare` (§19.10) prepares the `red_` decision (file, settle or stay), not the filing.
So the gap is the draft that a human filer would release, and the `dsa_` difference that BET-13 measures. Stamp keeps
its doctrine: it never files, and `filing_claim` and `tariff_effectiveness_claim` stay hard-false.

The rule citations I could not fetch are labelled [UNV], and GATE-REG-01 verifies their editions before any renderer
ships. Two items belong in that check:
- the 154.312 and 154.313 statement sets;
- the notice period before a proposed effective date, which I believe is 30 days [UNV].

**How it could fail.** A rate-case package is large. The M4 scope is the statements that the CosShadow and rate design
already compute, with every other statement listed as a gap, never plugged (§28.1 rule 4).

```diff
@@ §28.2, after the SEC row (line 9067) @@
 | SEC 10-K, 10-Q, 8-K | Exchange Act; non-GAAP under 17 CFR 244.100 (Regulation G) | Listed parents | per SEC rules | Ledger metrics; Dealroom |
+| NGA §4 rate-filing package | 18 CFR Part 154: the test period of 154.303 [V-eCFR] and the statements and schedules of 154.312 and 154.313 [UNV, not fetched; GATE-REG-01 verifies before release] | The pipeline, for a general rate change (§19.5) | When filed; the notice period before the proposed effective date [UNV] | Tariff `cos()` and rate design; Ledger; Firm billing determinants; Prover |
+| NGA §7(c) and §7(b) applications | 18 CFR Part 157, Subpart A, with the 157.14 exhibits for certificates and the 157.18 exhibits for abandonment [UNV for 157.14, not fetched] | The pipeline, for new facilities or service (§27), or for abandonment (§27.7) | When filed | Openseason `oss_`, `fid_`; Dealroom `abn_`; Alignment; Linepack capacity runs |
+| Tariff and compliance filings (eTariff) | 18 CFR Part 154 for gas and Part 341 for oil [UNV, not fetched]; index changes under 342.3 | The pipeline or carrier, for tariff changes, compliance with an order, and index changes | As the order or rule requires; the index filing before 1 July | Tariff (§19); Ratebase (§19.8) |
@@ §28.2, after the Form 549B paragraph (lines 9069–9074) @@
 segments until reporting year 2034 was not found final. [DESIGN] The renderer is version-gated by reporting year,
 the proposal sits on the IW-08 pending-rule watch, and methane reconciliation stays in the gym (D-34).
+
+[DESIGN] The three rows above are drafted for WF-02, WF-05 and WF-09 (§5.3) from M4 (D-12: rate recovery and capital
+allocation). Each draft lists the statements it cannot fill as gaps and carries `filing_claim` and
+`tariff_effectiveness_claim` false.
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

<!-- from R1-cc2.md -->
## R1-cc2-16 — Interest rates in the capital scenario index

- **Sections:** §27.8.
- **Category:** feature. **Confidence:** medium-low.

**Analysis.** The §27.8 scenario index draws prices, basin activity, demand pull, inflation, execution, regime chains
and weather. It does not draw interest rates. Since PL19-4, FERC sets pipeline ROE with equal weight on DCF and CAPM
(§19.5, line 5418) [FACT V-S], and CAPM moves with the risk-free rate. So rates feed several places:
- the allowed return, which is the covariate (ROE_earned − ROE_allowed)₊ in §19.7.2's RegHazard;
- the cost of service;
- refinancing cost against the hard leverage covenant;
- D-24's discount-rate sensitivity.

A 30-year capital program that holds rates fixed misprices both §5 exposure and the debt line in `cpg_`. This adds one
axis. It adds no record and no new decision family, so D-41 is respected.

**How it could fail.** The rate path could make RegHazard look calibrated when it is not. ROE_allowed stays an
interval, labelled as RegHazard's outputs are, until GATE-TRF-02 passes.

```diff
@@ §27.8, the scenario index (lines 8883–8885) @@
-[TARGET, after MP §23.3]. The **scenario index** draws jointly Henry Hub and basis by hub, NGL and crude prices,
-producer activity by basin, demand pull (LNG and power), steel and labour inflation, execution, regime chains and
-weather, because a freeze-off hits receipts and demand together, which marginals miss (R4 §7.10). **Stability under
+[TARGET, after MP §23.3]. The **scenario index** draws jointly Henry Hub and basis by hub, NGL and crude prices,
+producer activity by basin, demand pull (LNG and power), steel and labour inflation, interest rates (the risk-free
+rate and credit spreads, which move ROE_allowed through PL19-4's CAPM leg, refinancing cost and D-24's rate
+sensitivity), execution, regime chains and weather, because a freeze-off hits receipts and demand together, which
+marginals miss (R4 §7.10). **Stability under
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

<!-- from R1-cod3.md -->
## R1-cod3-03 — Reconcile ambiguous FA commits before retry or fallback

**Sections** §§25.5.1, 25.5.3–25.5.4, §25.10. **Confidence** high. **Category** robustness.

FA entry identity explicitly scopes by book and principal. Identical payload bytes and keys therefore cannot make an operator's fallback safe if the fallback resolves to another principal or book. A timeout also cannot distinguish failed commit, committed-with-lost-response, or commit still in flight. Query the original identity at an authoritative coordinate under the writer fence and verify its digest. Exercise the lost-response case after durable commit, which the current kill-between-dry-run-and-commit test can miss. [Plan §§25.2 row 12 and 25.5.3]

```diff
@@ -8006,3 +8006,4 @@
-2–8. If `fad` is unavailable, an operator or scheduled job feeds the same outbox files to `fa post --intent …
---dry-run` and `fa commit --plan …`; identical bytes and keys mean switching cannot double-post. Agents reach FA
-only through `fa-mcp` on drafts, never through the bridge on trunk. FA is pinned by FA revision, the BLAKE3 of the
+2–8. **[DESIGN]** Before dispatch pin the FA instance, book, principal scope, intent digest, idempotency key and
+expected entry identity in a durable bridge receipt. Fallback uses that same destination and principal scope
+under the writer lease. An unresolved original dispatch fences the slot across both paths. Agents reach FA
+only through `fa-mcp` on drafts, never through the bridge on trunk. FA is pinned by FA revision, the BLAKE3 of the
@@ -8021,1 +8022,1 @@
-            │ timeout     ─▶ Indeterminate ─reconcile by key─▶ Committed | Planned
+            │ lost outcome ─▶ Indeterminate ─writer-fenced reconciliation─▶ Committed | Planned | Indeterminate
@@ -8058,1 +8059,1 @@
-| FA-ACC-PL-17 | Differential: shadow folds against FA folds on the same outbox, over 50 sampled episodes | Every register equal to the cent |
+| FA-ACC-PL-17 | Differential: shadow folds against FA folds on the same outbox, over 50 sampled episodes. Inject lost replies after durable commit, concurrent recovery, a late commit after timeout and a fallback principal mismatch | Every register equal to the cent. Reconcile the exact identity and digest to the durable entry and certificate. Replan only after proving absence with the previous writer fenced. Other outcomes remain Indeterminate or conflict. Exactly one authorized commit across both paths |
@@ -8211,1 +8212,1 @@
-| INV-FA-04 | Outbox bytes are identical on the shadow, bridge and fallback paths; switching paths cannot double-post. |
+| INV-FA-04 | The shadow, bridge and fallback use identical outbox bytes. Every real dispatch and reconciliation binds the original FA instance, book, principal scope, key and digest. A distinct scope or unresolved in-flight commit cannot release a second posting. |
```


---

<!-- from R1-cod3.md -->
## R1-cod3-06 — Make capital recovery actions share the same information

**Sections** §§27.8, 27.10, 27.12–27.13. **Confidence** high. **Category** correctness.

“Recourse per scenario” can give the manager knowledge of which permit or cost shock is coming. In a symmetric two-demand-state fixture, early commitment to either of two projects yields zero expected value if the matched payoff is +10 and the other is −10. An unrestricted leaf solve prints +10 by choosing the matching project every time. That solve is a relaxation, not a program value. The current CVaR line also switches between value and loss without fixing the direction, and a discrete portfolio can move discontinuously when a KPI floor changes. Publish finite re-solves or explicitly labeled relaxation prices.

```diff
@@ -8879,5 +8879,8 @@
-**Optimization.** Maximize E[ΔPV_owner,after-reset per unit] subject to budget, a liquidity floor, the leverage
-covenant (hard, because breaching it is a real harm), a coverage floor, stage-gate recourse per scenario, and
-CVaR_α(ΔPV) ≥ τ via Rockafellar–Uryasev: CVaR_α = min_η {η + (1/((1 − α)·S))·Σ_s max(0, L_s − η)} over S scenarios
-with losses L_s. The solver is a MILP to ≤0.5% gap, with a greedy-plus-Lagrangian fallback that reports its gap
-[TARGET, after MP §23.3]. The **scenario index** draws jointly Henry Hub and basis by hub, NGL and crude prices,
+**Optimization [DESIGN].** Maximize E[ΔPV_owner,after-reset per unit] under mandatory floor actions, dated cash
+and financing availability, liquidity and legal covenants. Index each stage decision by observable history and
+state available at that stage. Scenarios with the same information history share a decision until an observation
+distinguishes them. Put the upper-tail constraint on losses L_s = −ΔPV_s with normalized scenario weights w_s:
+η + Σ_s w_s·z_s/(1−α) ≤ loss_budget, z_s ≥ L_s−η, z_s ≥ 0. Test the sign and unequal-weight tail by enumeration.
+Target a certified ≤0.5% MILP gap. A time-limited or greedy fallback may show a feasible incumbent and a separately
+certified bound where available. An unrestricted leaf solve is labeled a perfect-information relaxation.
+The **scenario index** draws jointly Henry Hub and basis by hub, NGL and crude prices,
@@ -8888,2 +8891,3 @@
-published duals, so a board reads "holding coverage ≥ 1.2× costs $Y of E[PV]"; a Goodhart alarm fires when a KPI's
-shadow price exceeds 5% of program E[PV] [TARGET, after MP §23.6]. ROIC and return on rate base penalize
+published sensitivity re-solves at named KPI levels, so a board sees changes in feasible project selection,
+objective and gap. Any convex-relaxation dual carries its relaxation label. Trigger the KPI review on a measured
+finite objective loss above 5% of program E[PV] [TARGET, after MP §23.6]. ROIC and return on rate base penalize
@@ -8940,1 +8944,1 @@
-| `CapitalProgram` (`cpg_`) | candidates, budget, floors, covenants, CVaR constraint, KPI duals, selection frequency | `fpline-openseason` |
+| `CapitalProgram` (`cpg_`) | candidates, scenario information sets, dated budgets, floors, covenants, loss CVaR, KPI sensitivities, selection frequency | `fpline-openseason` |
@@ -8975,1 +8979,1 @@
-`openseason program run` (portfolio, KPI duals, selection frequency), `fpline dealroom case register` (prepare;
+`openseason program run` (portfolio, feasible incumbent, bound, KPI sensitivities, selection frequency), `fpline dealroom case register` (prepare;
@@ -8999,1 +9003,1 @@
-| KA-CAPX-03 | Brute-force parity of the program on ≤20 binaries | exact | M4 |
+| KA-CAPX-03 | Brute-force parity on ≤20 binaries, including two leaves sharing a pre-signal decision, mandatory spend, and a discrete KPI sensitivity jump | Exact feasible value and actions. Perfect-information substitution fails the fixture | M4 |
```


---

<!-- from R1-cod3.md -->
## R1-cod3-08 — Value information using executable, delayed follow-up

**Sections** §§26.5, 26.13. **Confidence** high. **Category** changed-feature.

The maximum of noisy inner averages inflates EVSI. Under a null signal and two equal actions with estimates independently ±1, their estimated maximum averages +0.5 even though the best decision under either signal is worth zero. Cross-fitting action selection and payoff removes that source of optimism for the selected policy, though a poorly learned policy can still understate the attainable benefit. A binding open season also changes commercial positions. The example remains a known answer if interpreted as a pure signal. A real staged policy needs to price the commitments it creates and the options lost during delay.

```diff
@@ -8451,5 +8451,7 @@
-U is owner-captured PV after the expected reset, computed term by term from the `cat_` attributions. The estimator
-runs nested Monte Carlo with common random numbers and control variates, reports its Monte Carlo standard error, and
-reports `VoiStatus ∈ {Positive, Negative, Indeterminate{se}}`, where `Indeterminate` means the sign of net VOI (VOI
-− cost − delay value) is unresolved at 2·SE. Closed forms (local, or `fs-voi` once qualified under D-28) are used
-only on Gaussian sub-problems, labelled.
+U is owner-captured PV after the expected reset from `cat_` attributions. The displayed formula is for a pure
+signal with unchanged feasible actions and timing. For a staged option, model the signal likelihood, arrival
+time, fees, any contractual commitments and the lawful alternatives then still available. Compare deployable
+policies from the same anchor, using exact enumeration where feasible. In simulation choose follow-up actions
+on training draws and estimate paired payoffs on independent evaluation draws with common exogenous events.
+Report net value, paired SE, and a selection/optimization gap or upper bound when claiming optimal EVSI.
+Use Indeterminate when the qualified bounds straddle zero or a material transition is unsupported.
@@ -8461,5 +8463,4 @@
-**Two checks run first.** (1) *Zero-VOI:* if no test outcome can flip the decision, VOI = 0 and the engine says "no
-test result changes the choice"; an open season's EVSI is zero when a foundation shipper already anchors the project
-(B3 §8.3). (2) *Capture:* information that only moves shipper value has zero owner VOI. On a pipeline with a fuel and
-LAUF tracker a check meter's owner VOI is about zero, because the tracker passes the bias to shippers (B3 §1 #2,
-#25); its system VOI goes in the system column.
+**Two checks run first [DESIGN].** Establish zero gross information value only if a common action is optimal
+for all supported signals and its payoff, availability and timing convention are unchanged. For an anchored
+project, include sizing, term and phase choices before applying this test. Allocate owner and shipper effects
+using each tariff's actual retention, timing and true-up terms. Omit unsupported capture from owner value.
@@ -8474,1 +8475,1 @@
-0.45 × 150 = $31.5M, so the default is to build; EVPI = $67.5M. A binding season reveals demand with 90% accuracy
+0.45 × 150 = $31.5M, so the default is to build; EVPI = $67.5M. An illustrative pure signal reveals demand with 90% accuracy
@@ -8658,1 +8659,1 @@
-| GATE-DEC-02 | The MC VOI estimator recovers the closed-form EVSI of K discrete problems: χ² test of the K standardized deviations of 100-seed means at α = 0.01 (a per-seed 2·SE rule would pass an unbiased estimator with probability 0.0095, MP §22.7) | pass | M1 |
+| GATE-DEC-02 | Enumerable discrete cases include a null signal with near ties, asymmetric test error, and a response arriving after an alternative expires | Recover the oracle within preregistered error bounds. An optimistic in-sample maximum and an infeasible deferred action both fail | M1 |
```


---

<!-- from R1-cod3.md -->
## R1-cod3-10 — Test filing semantics with an independent reader

**Sections** §§28.3, 28.6, 28.9–28.10. **Confidence** high. **Category** robustness.

A shared concept map is good implementation reuse and a weak oracle. Suppose the map collapses two typed station members into the same display label or drops one nil fact. Ingest and render can agree on the damaged representation. Keep the round trip as a diagnostic and qualify against independently extracted facts plus the applicable FERC packages and validation rules. Make the agent's external artifact the watermarked review draft. Keep machine instances in local validation or simulation so an export cannot shed the draft context. [FERC eForms Refresh, Taxonomy History and local test tooling](https://www.ferc.gov/filing-forms/eforms-refresh)

```diff
@@ -9161,4 +9161,5 @@
-(form, page, line, column) to an XBRL element with its context dimensions. Survey's ingest uses it to turn filings
-into FilingFacts; Stamp uses it to turn drafts into XBRL instances. A round trip is then a test: filing →
-FilingFacts → render → XBRL must reproduce the filed facts exactly (GATE-FILE-01). Separate ingest and render maps
-were rejected because they would drift silently with each annual taxonomy change. A new taxonomy fails closed:
+(form, page, line, column) to an XBRL element with its context dimensions. Use it for Survey ingest and Stamp's
+local validation and gym instances. Pin applicable taxonomy, presentation, rendering and validation packages
+per form, period and submission. Reconcile each path to an independently extracted oracle with raw concept,
+entity, period, complete axis membership, unit, decimals, nil and footnote relations. Preserve source duplicates
+with their original locators and handle conflicts explicitly. A new taxonomy fails closed:
@@ -9222,1 +9223,1 @@
-FilingFacts), `stamp xbrl run` (a validated instance), `stamp act register` (a `dsa_`; admin, the human filer's verb
+FilingFacts), `stamp xbrl run` (local validation result or a gym-only instance), `stamp act register` (a `dsa_`; admin, the human filer's verb
@@ -9240,1 +9241,1 @@
-| GATE-FILE-01 | XBRL round trip for 20 Form 2 and 20 Form 6 filings | exact | M1 |
+| GATE-FILE-01 | Independent fact census and applicable offline FERC validation for the frozen 20 Form 2 and 20 Form 6 filings, including typed-axis, decimals, nil, duplicate and footnote fixtures | Exact fact census. Report validator discrepancies and require detection of mutations shared by ingest and render. Retain round-trip replay as a diagnostic | M1 |
```


---

<!-- from R1-cod3.md -->
## R1-cod3-11 — Qualify RegCo filings without a dependency on FA

**Sections** §§25.1, 25.14, 28.9–28.10. **Confidence** high. **Category** correctness.

KA-FA-05 and GATE-FILE-02 pair the M2 filing exercise with a certified trial balance, although D-12 and D-30 separate RegCo from FA integration. Moreover, a renderer can faithfully reproduce an erroneous trial balance derived by the same candidate. A frozen D-24 event fixture with independently expected lines tests the actual work at M2, including amendments. A paired FA check remains appropriate at the optional integration boundary.

```diff
@@ -8289,1 +8289,1 @@
-| KA-FA-05 | A synthetic company's Form 2 balance sheet and income pages tie to its trial balance | The trial balance itself | M2 |
+| KA-FA-05 | RegCo Form 2 balance sheet and income pages reconcile to the frozen approved domain close and money-only workpapers | Independent expected lines and balances on a synthetic event fixture with a correction | M2, FA-independent |
@@ -9229,1 +9229,2 @@
-and approval burden. A filing that contradicts the certified books is a compliance failure, not a fine (D-23).
+and approval burden. A filing that contradicts the approved simulated close is a compliance failure (D-23).
+FA posting and certification are tested separately when INT-FA-PL-001 qualifies.
@@ -9241,1 +9242,1 @@
-| GATE-FILE-02 | A gym company's Form 2 draft ties to its certified trial balance (KA-FA-05) and passes the year's edit checks | 0 unlisted failures | M2 |
+| GATE-FILE-02 | A RegCo Form 2 draft ties to KA-FA-05's independently expected domain-close lines and passes the year's edit checks. Carry the applicable draft watermark and basis state | Exact lines and 0 unlisted failures | M2 |
```


---

<!-- from R1-cod3.md -->
## R1-cod3-14 — Compile a narrow money adapter and admit the full posting workload

**Sections** §§25.4–25.6, 25.10. **Confidence** high. **Category** architecture.

D-30 limits the production bridge to supported money `PostEntry` classes. Reimplementing invoice, accrual, replace, reclass and period state upstream expands the parity surface before FA is required. The count model also assumes a single book and exactly one posting per slot. Overflow, multiple entities, corrections, and reversals break that assumption. Compile deterministic supported money summaries once from the domain close and admit the complete, counted workload. Keep lifecycle verbs in domain history and use the bridge only for qualified journal effects.

```diff
@@ -7987,8 +7987,6 @@
-[DESIGN] The shadow executor implements exactly the subset of FA intents the outbox uses: `PostEntry`, `PostBatch`,
-`Accrue` with an amount input, `Reverse`, `Replace`, `Reclass`, `RecordInvoice`, `RecordBill`, the period controls
-(open, soft-close, close) and trial-balance and register folds. It enforces FA's laws: balance per unit (USD only)
-and per legal entity; leaf-only posting and required dimensions; the period-law matrix (Original refused into
-Closed; Adjusting into Closed needs one approval; R5 §B.6); and derived identity (a duplicate key is a no-op, a
-reused key with different bytes is refused). It is the fast-mode book behind agent observations and the M1–M2 book
-of every synthetic company, and never authoritative: every fold carries `basis_state = ShadowUncertified`. It is
-never a score source (INV-FA-10).
+[DESIGN, D-30] The shadow folds the same supported money `PostEntry` subset compiled by the real bridge.
+Keep open items, estimate changes, reversals, replacement and close policy in Trench's dated domain workpapers.
+The §25.4 intent names describe upstream workflow candidates. Compile their supported journal consequences to
+the qualified posting subset and emit a mapping/refusal record for unsupported operations. Validate balance per
+unit and entity, account/dimension rules, approval and period predicates, and exact idempotency. Agent-visible
+fast folds carry `basis_state = ShadowUncertified`. Owner value comes from sealed domain state (INV-FA-10).
@@ -8096,2 +8094,5 @@
-review readable. Overflow splits deterministically by `cost_center`, then by `product`. A batch whose detail does not
-fold to its summary is refused (FA-INV-12; FPLINE-REF-513).
+review readable. Precompute the stable split manifest and count all child entries, cumulative periods, books, entities,
+bases and correction/reversal reserves against the per-episode cap. Reserve whole posting groups before dispatch.
+Report any partial group as incomplete until its original children reconcile, and withhold the close certificate.
+A batch whose detail does not fold to its summary is refused (FA-INV-12; FPLINE-REF-513). Exercise a multi-book
+episode whose nominal slots fit but whose split and correction workload exceeds the cap.
@@ -8101,4 +8102,4 @@
-Measurement stays open for 6 + 3 months (D-08), so a prior-period adjustment posts as `Replace` in an open period or
-as `Adjusting` with reason `EstimateChange` into a closed one (one approval under FA's period law), never mutating a
-closed month. F-12 is absent, so certified episodes use no TimeEvidence-driven features; the pack mints each
-reversal as its own slot.
+Measurement stays open for 6 + 3 months (D-08). Each approved correction creates a new domain workpaper and
+dedicated slot. Compile reversal and replacement legs for an open period or a supported Adjusting delta for a
+closed period under its approval and effective-date rule. Preserve prior receipts. Keep unsupported corrections
+in the domain ledger with a mapping status. No certified episode uses TimeEvidence-driven features.
@@ -8216,1 +8217,1 @@
-| INV-FA-09 | Closed periods are never mutated; corrections post as `Replace` (open) or `Adjusting EstimateChange` (closed). |
+| INV-FA-09 | An original receipt remains immutable. Each correction compiles a new supported money intent under the applicable period and approval rule, or records the unsupported mapping |
```


---

<!-- from R1-cod3.md -->
## R1-cod3-21 — Track parallel approvals and split project economics from authority

**Sections** §§27.2–27.6, 27.9. **Confidence** high. **Category** architecture.

A single listed stage can hide an unresolved judicial stay, a pending condition and an authorization for a different work package. Finance sanction can also precede permission to commence site work. Represent independent statuses and dated scope, then compute which actions they jointly permit. Otherwise FID assumptions can spend money earlier than intended or count capacity rights before conditions are satisfied. Keep probability models separate from legal facts. [18 CFR §157.20, T18 as displayed 2026-11-25](https://www.ecfr.gov/current/title-18/chapter-I/subchapter-E/part-157/subpart-A/section-157.20)

```diff
@@ -8738,1 +8738,2 @@
-| FID and construction (most capex) | overrun draw | stop and write off | — |
+| FID | dated conditional financing and sanction decision | defer, resize or approve scoped spend | financing conditions and expiry |
+| Construction (most capex) | overrun draw after authorized work starts | stop and write off | condition-specific authorizations and deadlines |
@@ -8809,1 +8810,6 @@
-**Parallel permits** gate `AuthorizedToProceed`, each a sub-chain with its own clock:
+**Parallel permits [DESIGN].** Store certificate status and acceptance, work-package authorization,
+permit conditions and expiry, litigation/stay status, financing approval and actual service start separately.
+Derive action eligibility from their effective intersection with source order and scope. A stay or outstanding
+condition can block a work package after sanction. Shared calendar or litigation shocks can correlate permit
+paths. Keep unresolved states visible to the sponsor. Test a partial authorization, a subsequent stay, and
+independent progress of an unaffected phase. Each sub-chain carries its own clock:
```


---

<!-- from R1-cod3.md -->
## R1-cod3-23 — Carry condition reporting before an incident exists

**Sections** §23.9, §§28.2, 28.5. **Confidence** high. **Category** feature.

The field-to-disclosure workflow covers release incidents and integrity notices. It needs a separate safety-related-condition path. These duties can arise from condition evidence even if no incident has happened. Their own discovery/determination times and documented exceptions matter. Reuse the existing obligation calendar, scoped three-valued predicates, evidence workpaper and human draft release. [49 CFR §§191.23](https://www.ecfr.gov/current/title-49/subtitle-B/chapter-I/subchapter-D/part-191/section-191.23), [191.25](https://www.ecfr.gov/current/title-49/subtitle-B/chapter-I/subchapter-D/part-191/section-191.25), [195.55](https://www.ecfr.gov/current/title-49/subtitle-B/chapter-I/subchapter-D/part-195/subpart-B/section-195.55) and [195.56](https://www.ecfr.gov/current/title-49/subtitle-B/chapter-I/subchapter-D/part-195/subpart-B/section-195.56), T49@2026-11-12.

```diff
@@ -7421,1 +7421,7 @@
-### 23.9 Reportable incidents and accidents
+### 23.9 Reportable incidents, accidents and safety-related conditions
+
+**Safety-related condition workflow [DESIGN].** Add dated regime rows for the distinct conditions and
+exceptions in §§191.23/.25 and §§195.55/.56, T49@2026-11-12. From attested field or operating observations,
+preserve discovery, determination, action and exception evidence as separate events. Route to the §28
+calendar and a draft packet for the responsible human. Exercise a reportable condition without a release
+and a later incident, verifying both clocks and any applicable exception without double-counting.
@@ -9064,1 +9070,2 @@
-| PHMSA F 7100.4-1 | 191.17(c) | Underground storage operators | March 15 | Cushion (§20) |
+| PHMSA F 7100.4-1 | 191.17(c) | Underground storage operators | March 15 | Cushion (§20) |
+| PHMSA safety-related condition report | 49 CFR 191.23/.25 and 195.55/.56, T49@2026-11-12 | Operator and condition scope from the dated rule | Separate discovery/determination calendar in §23.9 | Alignment, Girth, Hoop and Tailboard |
```


---

<!-- from R1-cod3.md -->
## R1-cod3-26 — Decompose changes at the contract grain

**Sections** §§25.7, 25.14. **Confidence** high. **Category** correctness.

Applying one logarithmic mean to a total and an average rate/quantity can misattribute a portfolio mix shift. In a synthetic two-contract factorization, rates stay at 1 and 2, volumes swap from (2,1) to (1,2), and revenue rises from 4 to 5 with total volume unchanged. A correct bridge isolates contract-volume/mix effects and reports zero rate effect. The existing single-contract fixture never distinguishes the formulas.

```diff
@@ -8149,6 +8149,7 @@
-Σ_c r_c · Q_c · d_c over contracts c (rate, MDQ, days). The log-mean Divisia index assigns each factor f the effect
-
-  E_f = L(R₁, R₀) · ln(f₁ / f₀),   L(x, y) = (x − y) / (ln x − ln y)
-
-which sums exactly to R₁ − R₀ and does not depend on the order of factors. Additive lines (usage, IT, cashouts) are
-split pro rata within their own effect. Example [ILLUS]: r 0.40 → 0.42 $/Dth-d, MDQ 2.0 → 1.9 MDth/d, 365 days.
+Σ_c r_c · Q_c · d_c over contracts c (rate, MDQ, days). For each continuing contract compute
+
+  E_f = Σ_c L(R_c,1, R_c,0) · ln(f_c,1 / f_c,0),   L(x, y) = (x − y) / (ln x − ln y), with L(x, x) = x.
+
+Report entries, expiries and signed non-multiplicative amounts in additive lines, with the matched basis and
+identity version pinned. Sum across contracts and reconcile any display rounding explicitly. Example [ILLUS]:
+r 0.40 → 0.42 $/Dth-d, MDQ 2.0 → 1.9 MDth/d, 365 days.
@@ -8288,1 +8289,1 @@
-| KA-FA-04 | LMDI bridge closes exactly (the §25.7 example) | Closed form | M0 |
+| KA-FA-04 | LMDI exact closure on the §25.7 example plus a two-contract mix shift at fixed rates, a same-revenue case and an expiry | Independent per-contract closed form and additive checks | M0 |
```


---

<!-- from R1-cod3.md -->
## R1-cod3-27 — Consolidate release and Page 700 gate definitions

**Sections** §§19.8, 26.8–26.9, 28.4, 28.10, Part IV. **Confidence** high. **Category** cut/merge.

§26.9 embeds 34 lines of confirmation machinery that are already governed by D-21 and Part IV. §28.4 also repeats the 12-line Page 700 oracle and production history that D-11 and Ratebase own. These copies can drift into competing acceptance criteria. Remove the 46 duplicated lines in these two locations, retain the local consumer contracts, and resolve the thresholds and gate receipts through their canonical owners. The Stamp renderer's KA-FILE-01 is a separate test that consumes the applicable official row oracle.

```diff
@@ -8540,34 +8540,4 @@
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
+- **Rank release [DESIGN].** Part IV and B7 FINAL D-21 own the registered null, paired bounds, conduct audit,
+  cell and panel tests, budget, and release decision. Read the corresponding qualification receipt. In this
+  view show paired delta, interval G and withheld reasons only as that receipt permits. Carry OPEN-GYM-STAT-1's
+  hold and the D-12 release channel policy.
@@ -9113,12 +9083,4 @@
-**Page 700** [FACT V-P, B3 §1 #5]. COS = O&M + depreciation + AFUDC depreciation + amortization of deferred earnings +
-return + income tax allowance (Order 783 App. B: lines 1–4, total return 7c, tax allowance 8, COS 9). B3 reported
-closure to $1 on 38 of 44 complete records and within 0.1% on 43 of 44 (planning quickie, single run); these are
-historical counts pending exact replay (D-11). KA-RB-05 seeks B3's original dataset 45 export and replays it row by
-row. If that export is unrecoverable, the status is `oracle-unrecoverable` and KA-RB-05/official applies, frozen
-before any residual is opened: at least 44 complete official filer-year filings, a fixture built without production
-parser or calculation code, signed lines 1–4 + 7c + 8 − 9, ≤$1 and ≤0.1% of absolute filed COS. Production
-qualification is GATE-TRF-COS: at least 95% of complete records within $1 on the declared cohort, with both
-denominators and the missing fields published (F55, F61). [HYP, F71] An unarchived staging probe of PUDL `ferc6_xbrl`
-reported 141 of 176 (80.11%), 135 of 171 (78.95%) and 145 of 169 (85.80%) complete CID-years within $1 for 2023–2025,
-all below 95%; it counts only as an unarchived probe until rerun with a saved script. Until the row oracle and
-GATE-TRF-COS pass, every CosShadow-based Page 700 figure Stamp renders is `screen-only` and carries the gate status.
+**Page 700 [DESIGN].** Use D-11 and §19.8 for the signed cost-of-service identity, source-lineage
+and production qualification. Stamp consumes the applicable KA-RB-05 oracle and GATE-TRF-COS receipts, and
+applies its separate KA-FILE-01 renderer test. Until both prerequisite gates pass, render the dependent
+figures as `screen-only` with gate status.
```


---

<!-- from R1-cod3.md -->
## R1-cod3-28 — Add Canadian project conditions to the dated diligence lane

**Sections** §§27.5, 27.9, 46.11. **Confidence** high. **Category** feature.

The Canada catalog has throughput, tolls, incidents and general REGDOCS, but no structured route from a condition to its controlling instrument or reported status. CER publishes that data and identifies the original instrument as authoritative. A small comparison on one in-scope project tests the permit-chain representation and improves diligence without extrapolating PHMSA findings to Canadian operators. [CER Compliance with conditions](https://cer-rec.gc.ca/en/safety-environment/compliance-enforcement/compliance-with-conditions/)

```diff
@@ -8912,1 +8912,3 @@
-**The diligence twin** [DESIGN, B5 §8.5 M4] is an outside-in twin of the target from public data only. Its gap list
+**The diligence twin** [DESIGN, B5 §8.5 M4] is an outside-in twin of the target from public data only. For an
+in-scope Canadian case, freeze a CER condition table and tie its status and scope to the instrument in REGDOCS.
+Report any conflict or missing authority before valuing the related approval. Its gap list
@@ -12630,1 +12632,2 @@
-| REGDOCS | CER | apps.cer-rec.gc.ca/REGDOCS | Filings; stable `/Item/View/{id}` URLs; no API | Document | Days | PDF | L1 for CER-authored; filer content per filing | manual | §27, §28 | V-P (200) |
+| REGDOCS | CER | apps.cer-rec.gc.ca/REGDOCS | Filings; stable `/Item/View/{id}` URLs; no API | Document | Days | PDF | L1 for CER-authored; filer content per filing | manual | §27, §28 | V-P (200) |
+| Project condition status | CER | cer-rec.gc.ca/en/safety-environment/compliance-enforcement/compliance-with-conditions/ | Condition text and issuer status, joined by instrument number to REGDOCS. Original document controls divergences [FACT, CER conditions page, read 2026-11-28] | Instrument × condition | Daily per CER | CSV | Verify dataset grant under §47.5 | bulk after source qualification | §27.5/.9 diligence and §28 calendar comparison | V-P (documentation); first CSV fixture pending |
```


---

<!-- from R1-cod3.md -->
## R1-cod3-31 — Compute flips against all feasible alternatives

**Sections** §§26.4, 26.6–26.7, 26.13. **Confidence** high. **Category** correctness.

The current runner-up at the anchor can be the wrong competitor for a one-variable sensitivity. If A=10, B=9 and C=8+3x at x=0, C overtakes A at 2/3 while A and B never cross. Ranking can also change at a legal or contractual breakpoint without any continuous zero. Search a documented domain against the full feasible upper envelope and distinguish an evidenced no-flip interval from an unproven search.

```diff
@@ -8483,4 +8483,5 @@
-[DESIGN, after MP §22.5] For each material input xᵢ, holding the others at their scenario values, the **flip margin**
-mᵢ is the smallest change that changes the top alternative, found by bracketing root search on V_best(x) −
-V_runner-up(x) and reported with units and direction. The **flip probability** is P(xᵢ crosses the threshold) under
-its posterior or registered forecast. **Two-way flips** are gridded for the top input pair. The **UU margin** reads
+[DESIGN, after MP §22.5] For each material input, compare the anchored choice with every competitor across its
+declared domain and rerun LegalityCheck at applicable breakpoints. Return the nearest change in each direction
+with the replacing action, evidence and whether a feasibility boundary, a jump or a continuous crossing caused it.
+Compute flip probability over the qualified switched regions. Return a bounded search result where global coverage
+is unproved. Test a third-ranked action that overtakes first and a discontinuous permit expiry. The **UU margin** reads
```

