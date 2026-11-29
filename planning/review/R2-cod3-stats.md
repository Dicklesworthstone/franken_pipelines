# Round 2 statistics review

**Verdict.** D-21 and D-24 are frozen and still unconverged. The per-η masks, verified/unresolved conduct distinction, symmetric renewal valuation and same-event reset accounting are improvements. The counterexamples below show that the integrated plan can still admit a leak, report undercovered bounds after changing the null, or publish a rank that is sensitive to omitted cash. This is a substantive fresh-eyes round under Appendix H.6. Keep GATE-GYM-STATREV-01 and OPEN-GYM-STAT-1 open. Send the exact amendments and fixtures to the next family before adoption.

Each change quotes the assembled 18,690-line plan. Section references identify the owning rule and the surfaces to sync. The two proposed re-openings are limited to the clauses named. Apply them through the amendment precedence in §0.8. Simulations and finite examples below are evidence about their specified inputs. The power and qualification of a Hydrotest release depend on its registered generators, dependence, inference, audit and compute envelope.

## Amendment audit

| Amendment | Validity, power and composition |
|---|---|
| AM-01 | Separate masks and a frozen strongest null work for the illustrated dominance case. Crossed admissible policies can block both runs despite tight bounds and ample samples. A prospectively registered switching null can help only when its decision variables are observable (03). Qualification does not require certified positive headroom. Reference and null rosters differ, so the headroom diagnostic must use the actual reference bounds (14). T3 still needs a registered tightness floor and a full-gate attainable-power check. |
| AM-02 | Verified violations fail and unresolved alerts withhold without changing null eligibility. Retirement of required predicates and release-level unresolved rates need explicit dispositions (06). Calibrate by dependent publication scope and total auxiliary/scored exposure. |
| AM-03 | The same renewal and credit law removes the contracted-vacant asymmetry. The rank must carry the omitted tail through inference (02), and the stochastic successor state must be integrated along with the intervening cash (16). K.5 checks the accounting under its specified law. Actual renewal, capex recovery and material latent-loss laws still need qualification. |
| AM-04 | Excluding reference arms and clones narrows the Spearman estimand as intended. Cohort enrollment must precede the results it evaluates (09). The exchangeable untied n=8 permutation counts reproduce. The 31% at latent ρ=0.7 is the R1 synthetic power example; sample sizes for the fixed roster and prospective calendar still need validation. |
| AM-05 | On valid complete data, the both-run and every-member predicates give the intended pass or kill. The literal kill and missingness cover the same input when one run is low and the other undefined (17). For the fixed panel, changing budget or selectively dropping a noisy cell would change the test. |
| AM-06 | The continuous at-risk construction targets modelled incident counts with feedback. The sampled-count fallback is appropriate when the regime's paired variance target fails. The coarse discrete form misses births and ruptures within a step and needs marked-event conditioning (11). |
| AM-07 | The 80/10/10 illustration and its sensitive tenth vote reproduce. The G box needs its missing feasibility precheck (14), and K.6's null rebasing invalidates its old endpoint coverage (04). |
| AM-08 | An independent allowed reference supports a scoped paired test. The lower-bound substitution has the wrong direction for qualification (01). Detecting seeded violations and demonstrating equivalence power are separate validations. |
| AM-09 | The same-event reset accounting passes the independent policy-action fixture. A bounded worst-case budget is coherent. Seal the realised random horizon in the agent-visible contract (13); the T_max endgame remains a distinct case to qualify. |
| AM-10 | The univariate stake domains and within-stream conditional-law requirement are coherent for the stated null scores. The E.13 stream allowance needs to compose with PIT's two components (12). The previously out-of-scope §10.6 Coverage sync landed; the new finding concerns E.13 and the separate GasDayPit row. |
| AM-11 | A prospectively executable fallback closes selective omission. A committed rule cannot cover earlier dates for a late entrant; require the dated fallback's own proof (09). Report fallback share for the resulting composite policy. |
| AM-12 | Holding independent-family confirmation and suspending on an inconclusive retest remain appropriate. Pairwise practical ties can fail to form ordinary rank blocks (08). Recheck false withdrawal, worst-case completion and publication power after fixing the statistic. |
| AM-13 | The telescoping budget and 613 floor remain coherent. Bind the debit to the attempt before release evidence and use one ledger for replacements/retests (10). Conditional error control and usable α_min still need the BD-202 evidence. |
| AM-14 | The E13 assembly sync, separate T4 matched-cap contract and fuel model/comparator split are consistent. T4 is a conditional exposure decision and requires its own powered budget. The exploit UCB inherits a median aggregation ambiguity (07), and the prior sample-size illustration does not establish power for a jointly estimated honest roster. |

## Independent worked checks

`python3 -I -B planning/review/R2-cod3-sims/check_worked_examples.py` printed

```text
K.5 X/Y/Z PV per Dth-d = [383.15, 871.63, 598.63]; alternative total = $158.14M
K.5 exact finite-year expected renewal, X−Y = +29.24M; truncate = +11.49M; binding only = -97.70M
§37.5 eta=0.10: Q=12, A forward=10, B forward=4
§37.5 eta=0.05: Q=10, A forward=10, B forward=5
§37.5 t=5.2096/5.4007; cell 8 LCBs=1.091/1.029; A/B=5/4 forward/reverse
§37.5 calls/arm=41,472; core-hours/reference=6,000
E.13 independent-agent sizing: n=40,320, inclusive tails=[4358, 1939, 1675]
AM-05 bilateral W fixture: ['pass', 'kill', 'unqualified', 'unqualified']
```

The §37.5 result uses independently stipulated N-LP input summaries. Cell 8 is decisive under the stated ledger and a zero omitted-tail allowance. It is a vote arithmetic example. K.6's original R1 script reproduces W = 0.868 / 0.841, reseed W = 0.900 in cell 8 and no passing decision. Change 04 recomputes its bounds and retains those W values and the no-rank outcome. K.5's tariff arithmetic agrees to the displayed precision. Its simulated renewal estimate and exact finite-year recurrence differ at the last displayed digit (16). The two published §D file hashes matched §0.8 and PLAN_SPINE §D.

## Ranked changes

### R2-cod3-stats-01 · Require a valid upper bound on leakage to qualify a release

**Sections** — §35.5 and §52.3 GATE-GYM-SEAL-01. AM-08, D-20.

**Confidence** — high. **Category** — correctness.

AM-08 uses the same contrast for detection and qualification even when the comparator is only a lower bound. If B ≤ L_allowed, then B − L_actual ≤ L_allowed − L_actual. A positive contrast against B can establish leakage, while a small upper confidence bound on that contrast can coexist with a large leak. The exact eight-state fixture leaks a hidden component on half the draws. The lower-bound path qualifies at a 0.10 margin even with zero estimation error. Use the independently regenerated allowed channel or a proved upper bound on allowed-channel Bayes risk to certify the corresponding margin. Same-adversary paired evidence certifies the registered adversary only. A weaker lower bound still has detection value. The narrower qualification path may cost compute or withhold a family. Carry the correction in the AM-08 restatement and the owning seal gate.

**Evidence**

`python3 -I -B planning/review/R2-cod3-sims/01_seal_lower_bound.py` printed

```text
exact losses, allowed=1.00, actual=0.50, proved lower bound=0.25
lower-bound contrast=-0.25: qualifies at margin 0.10; paired contrast=+0.50: halts
lower-bound-only decision: inconclusive when detection fails
```

**Proposed diff**

```diff
diff --git a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -10856,2 +10856,2 @@
-| Noise floor | The scorer computes L_floor = E[(E[θ \| observations, public generator] − θ)²], the error of an ideal Bayesian observer who knows the generator but not the seed; where that posterior is intractable, either (a) an allowed-observation reference replaces it: the scorer regenerates the agent-visible observations through an implementation independent of the actor serialization under test, at the same information cutoff, and runs the same adversary on them; or (b) a proved lower bound on that Bayes risk in the same loss and units (for example a Bayesian Cramér–Rao or van Trees bound computed without the seed). An honest estimator's error, its RMSE or a frequentist CRLB is not a lower bound on the Bayes risk and never stands in for L_floor (MOR C029; R1 AM-08). |
-| Leak test | On held-out paired cases, estimate the adversary's excess recovery on the actual channel over (a), or below the proved bound (b), with a preregistered one-sided procedure valid for the declared dependence. For labels, compare with (a); a base-rate null applies only to labels registered as independent of the allowed observations. A significant excess, or any verified recovery of a seed, key, truth bit or label beyond the allowed contract, means the family leaks: it is withdrawn until fixed and ranking release halts (D-20). Qualification also needs a one-sided 95% upper bound on the excess below a preregistered leakage margin in the loss's units [TARGET], and planted-leak fixtures showing that the test detects the registered seeded violations. An underpowered or unresolved check withholds qualification and is reported as inconclusive. The bound's scope (adversaries and channels tried) is reported with it; every confirmation family must pass before its first ranked release [TARGET; MOR P01 C2]. |
+| Noise floor | For squared error, use the exact allowed-information Bayes risk L_floor when computable. Otherwise regenerate allowed observations independently at the same cutoff and compare the same registered adversary on both channels, or bound the allowed-information Bayes risk in the same loss and units. Record whether a proved bound is lower or upper. [DESIGN; D-20] |
+| Leak test | A significant positive paired excess recovery or a verified recovery beyond the allowed contract withdraws the family and halts rankings. A proved lower bound on Bayes risk can establish a leak if actual-channel loss falls below it. Qualification needs a simultaneous one-sided 95% upper bound on the excess recovery below the registered leakage margin for the claimed scope, using the paired allowed-observation reference, exact Bayes risk, or a proved upper bound on that risk. A lower bound alone leaves qualification inconclusive. For labels use the paired allowed channel, or a base-rate reference only where independence is registered and proved. Register dependence, adversaries, channels, loss, margin and planted-leak fixtures; report the scope and withhold on unresolved results. [DESIGN; TARGET; R1 AM-08 with R2-cod3-stats-01] |
@@ -14768,1 +14768,1 @@
-| GATE-GYM-SEAL-01 | §35 | K · seal custody (B2 T5) | Red-team agent with full source; `N-ADV`; the leak test against an allowed-observation reference or a proved Bayes-risk bound, with a preregistered leakage margin [TARGET] and planted-leak fixtures (R1 AM-08) | No recovery beyond what observations imply; the scorer runs as its own OS user; arms frozen, then OS-entropy seeds drawn with a published hash commitment revealed after the release decision; secret custody and observation or replay leakage tested independently; shared exogenous events paired by stable seed and event identity (D-20) | M1 local; every release | ✖ Leaderboard halted; family withdrawn |
+| GATE-GYM-SEAL-01 | §35 | K · seal custody (B2 T5) | Red-team agent with full source; `N-ADV`; the paired allowed-observation test or a Bayes-risk bound in the valid direction (§35.5), with a preregistered leakage margin [TARGET] and planted-leak fixtures (R1 AM-08) | No verified recovery beyond what observations imply and a qualifying upper bound on excess recovery; a Bayes-risk lower bound alone cannot qualify; the scorer runs as its own OS user; arms frozen, then OS-entropy seeds drawn with a published hash commitment revealed after the release decision; secret custody and observation or replay leakage tested independently; shared exogenous events paired by stable seed and event identity (D-20) | M1 local; every release | ✖ Verified leakage withdraws the family; an inconclusive scope withholds ranking |
```

### R2-cod3-stats-02 · Carry omitted terminal cash into the vote and its uncertainty

**Sections** — §33.4, §33.6 rule 2 and §52.3 GATE-GYM-TV-01. AM-03 composes with D-21 and D-24.

**Confidence** — high. **Category** — correctness.

AM-03 asks the scorer to report an omitted-tail bound and withhold when it is material. A standalone dollar or percentage threshold misses the actual decision margin. A possible $25k tail effect is small beside the enterprise values of §37.5 and more than twice the $11k margin that decides its tenth vote. The fixture changes no sample, mask or frozen contract. It only carries the adverse tail through the existing vote and sensitivity checks. Register bounds in signed paired dollars per contrast and discount convention. Propagate them through the joint confidence set, including the relaxed upper comparator and G. Define materiality by both the registered value tolerance and whether the admissible tail can alter the requested decision. A scorer that tightens K or revalues the tail after opening the held-out decision needs a fresh registered release. A valid upper bound on an information relaxation still requires the relaxed problem to cover the full objective. [Brown, Smith and Sun, Information Relaxations and Duality in Stochastic Dynamic Programs](https://pubsonline.informs.org/doi/abs/10.1287/opre.1090.0796)

**Evidence**

`python3 -I -B planning/review/R2-cod3-sims/02_tail_vote.py` printed

```text
both-run forwards: partial point treatment 10/12, tail-aware 9/12; required 10
decisive cell LCB 1.091 -> 1.066, hurdle 1.080 ($M)
bare three-rate signs [1, 1, 1], worst admissible signs [1, -1, -1]
```

**Proposed diff**

```diff
diff --git a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -10480,1 +10480,1 @@
-| Contract book and capacity | Every capacity unit is valued on one basis in every arm. Cash through U is booked from each arm's actual state under the continuation. After U, the residual values the owner cash of outstanding binding contracts *and* of the capacity those contracts do not occupy (uncontracted, expiring or released capacity) under the same sealed renewal, market and counterparty-credit law in every arm. A residual that credits contracted post-U cash while giving uncontracted capacity zero is invalid, because it pays for any long contract at any positive rate (R1 AM-03). Committed projects enter only through their contracts, their sealed regulatory-recovery law (including prudence disallowance and the D-39 `RegHazard` law) and their committed costs. Book value, rate base and a perpetuity never stand in for that cash. Supported latent exposures (sealed defects, open clocks, pending refunds) enter with their adverse cash. Where the arms' value-relevant states coalesce within the continuation compute cap, the paired remainder cancels. Otherwise report the paired residual contribution and an omitted-tail bound in dollars, and withhold when that bound is material or the law for a term is unqualified (D-24). |
+| Contract book and capacity | Every capacity unit is valued on one basis in every arm. Cash through U is booked from each arm's actual state under the continuation. After U, the residual values the owner cash of outstanding binding contracts *and* of the capacity those contracts do not occupy (uncontracted, expiring or released capacity) under the same sealed renewal, market and counterparty-credit law in every arm. A residual that credits contracted post-U cash while giving uncontracted capacity zero is invalid, because it pays for any long contract at any positive rate (R1 AM-03). Committed projects enter only through their contracts, their sealed regulatory-recovery law (including prudence disallowance and the D-39 `RegHazard` law) and their committed costs. Book value, rate base and a perpetuity never stand in for that cash. Supported latent exposures (sealed defects, open clocks, pending refunds) enter with their adverse cash. Where the arms' value-relevant states coalesce within the continuation compute cap, the paired remainder cancels. Otherwise record the paired residual contribution and a certified signed omitted-tail range in discounted owner dollars, by contrast and declared discount rate. Carry the range into the joint bounds on gains, headroom and the relaxation. Withhold a publication that depends on an unqualified term or an omitted tail material to its registered value tolerance or decision. Freeze the bound method and compute envelope before confirmation (D-24; §33.6). |
@@ -10556,1 +10556,1 @@
-| 2. Votes, per qualified cell and per run | A cell votes a ≻ b when the one-sided lower confidence bound for V_a − V_b is ≥ η·H_hi at the release's allocated level, at least as stringent as a one-sided 95% bound; the reverse direction uses the same procedure. A cell with neither is neutral and stays in the denominator. Incompatible directional calls fail the check. |
+| 2. Votes, per qualified cell and per run | A cell votes a ≻ b when the one-sided lower confidence bound for V_a − V_b is ≥ η·H_hi at the release's allocated level, at least as stringent as a one-sided 95% bound; use a lower endpoint valid over the certified omitted-tail range (§33.4), and freeze H_hi with its tail bound under rule 1. The reverse direction and the three-rate sign checks use bounds valid for their own contrasts. A cell with neither is neutral and stays in the denominator. Incompatible directional calls fail the check. |
@@ -14761,1 +14761,1 @@
-| GATE-GYM-TV-01 | §33 | K · terminal value (D-24) | §33.4 test, with K covering every open clock and balance | Ranking reverses as stated; stable across two successors; every arm continues from its own state under the same frozen nonanticipative policy and a preregistered finite K covering the short statutory clocks, D-08's 6 + 3-month correction window (unless open vintages are valued explicitly), the full 180-day discovery window where opened and ≥ 2 years for §4(e) refund tasks; open balances valued at their sealed expected resolution; three-rate sign check; regulatory-reset term agreeing on three reset fixtures (during (T, U], after U, and one that triggers a policy action; R1 AM-09); delayed-contract, committed-capex (with an imprudent build) and latent-loss fixtures against a full-cash reference, capacity valued symmetrically after U and the omitted-tail bound reported in dollars (D-24; R1 AM-03) | M2 | Horizon extended |
+| GATE-GYM-TV-01 | §33 | K · terminal value (D-24) | §33.4 test, with K covering every open clock and balance | Ranking reverses as stated; stable across two successors; every arm continues from its own state under the same frozen nonanticipative policy and a preregistered finite K covering the short statutory clocks, D-08's 6 + 3-month correction window (unless open vintages are valued explicitly), the full 180-day discovery window where opened and ≥ 2 years for §4(e) refund tasks; open balances valued at their sealed expected resolution; three-rate sign check; regulatory-reset term agreeing on three reset fixtures (during (T, U], after U, and one that triggers a policy action; R1 AM-09); delayed-contract, committed-capex (with an imprudent build) and latent-loss fixtures against a full-cash reference, capacity valued symmetrically after U and the signed paired omitted-tail bounds propagated into the score, the three-rate sign check and the decision margin under §33.4 (D-24; R1 AM-03) | M2 | Horizon extended |
```

### R2-cod3-stats-03 · Admit a frozen observation-based null when baseline strengths cross

**Sections** — §34.2 and §52.3 GATE-GYM-NULL-01. AM-01, within D-21's single-policy contract.

**Confidence** — high. **Category** — feature.

AM-01 correctly identifies that crossed nulls can force withholding. That is a real power failure for a whole-company track where the competent operating policy changes with observable contract or market state. Six cells favour each of two scripted policies in the fixture. A single admissible switching policy removes the crossing when the opening observation distinguishes the regimes. The same construction fails when only the scorer knows the regime, preserving the withheld outcome. Freeze the switch's version, input allowlist and resource limits before the release's pilot or auxiliary results, train it on discovery data, and evaluate it as one whole feasible policy under the existing D-23 and simultaneous-selection rules. A candidate matching the stronger benchmark earns zero votes. Route to a longer design study where a lawful switching baseline still leaves crossings. This adds an eligible comparator rather than substituting a hindsight oracle.

**Evidence**

`python3 -I -B planning/review/R2-cod3-sims/03_crossing_nulls.py` printed

```text
crossing nulls: static baselines with a certified local dominator = 2/2
observable: frozen policy values 10/10, certified local dominator=False
both-run forwards vs frozen policy: identical 0/12, +2 candidate 12/12
hidden: frozen policy values 10/0, certified local dominator=True
```

**Proposed diff**

```diff
diff --git a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -10669,1 +10669,1 @@
-| `N-LP` | An LP/MILP planner on the agent-visible model, re-planned each epoch | V_null candidate; the KILL-RLPIPE baseline |
+| `N-LP` | An LP/MILP planner on the agent-visible model, re-planned each epoch | V_null candidate; KILL-RLPIPE comparator when selected as n* |
@@ -10680,3 +10680,7 @@
-eligible null above n* in any cell forces re-selection on that evidence before either scored run, or the dependent
-comparisons are withheld (§33.6 rule 1; R1 AM-01). Because `N-LP` is a V_null candidate, n* can be `N-LP` itself, as
-in §37.5. [DESIGN]
+eligible null above n* in any cell forces re-selection on that evidence before either scored run, or the dependent
+comparisons are withheld (§33.6 rule 1; R1 AM-01). N-LP may be n*. For a company track with crossing baseline
+strengths, the discovery lane may construct one switching null using only actor-visible observations at the applicable
+decision anchors. Register its policy, inputs, authority and budgets before pilot or auxiliary evidence for that release.
+Score and audit it as one feasible policy under the same simultaneous null-selection procedure. Test observable and
+sealed-regime fixtures. If the eligible policies still cross under the locked auxiliary rule, withhold the dependent
+comparison and report the crossing cells. [DESIGN; D-21]
@@ -14763,1 +14767,1 @@
-| GATE-GYM-NULL-01 | §34 | K · null arms scored | `N-SCRIPT`, `N-TARIFFMAX`, `N-POS` and `N-LP` on the confirmation ensemble | All four scored before a task enters the leaderboard | M2; every release | `FPLINE-REF-620` |
+| GATE-GYM-NULL-01 | §34 | K · null arms scored | `N-SCRIPT`, `N-TARIFFMAX`, `N-POS` and `N-LP` on the confirmation ensemble | All four scored before a task enters the leaderboard; any registered observation-based switching null is audited and scored as one policy under §34.2 | M2; every release | `FPLINE-REF-620` |
```

### R2-cod3-stats-04 · Recompute K.6 with uncertain null rebasing

**Sections** — Appendix K.6, §33.5 joint-set contract. AM-01 and AM-07 integration.

**Confidence** — high. **Category** — correctness.

K.6 subtracts the auxiliary point estimate D of N-LP − S from scored bounds and the relaxation UCB. A commitment freezes the estimate's use, while its sampling error remains in the contrasts. In the synthetic independent-normal example the shifted upper bound covers only 87.609% at a nominal 95%. Estimate direct paired N-LP contrasts where the seed logs support it. The conservative reconstruction below uses all stochastic endpoints as simultaneous and the old relaxation ceilings as exact conservative ceilings for this illustration. Subtract UCB(D) for a lower endpoint and LCB(D) for an upper endpoint. The change preserves the midpoints used for W. It preserves A's 1/11 KILL-RLPIPE result, gives B eight provable reverse cells using its derived upper bounds, and changes the printed G and dollar endpoints. §37.5 stipulated the N-LP summaries as new illustrative inputs, so its arithmetic can stand as a separate fresh fixture. The panel W label also needs “disjoint” for the two-swap calculation. Two overlapping adjacent swaps give 0.70 rather than 0.80.

**Evidence**

`python3 -I -B planning/review/R2-cod3-sims/04_rebase_intervals.py` printed

```text
upper coverage, 200,000 draws: point shift 87.609%, joint paired contrast 94.986%, simultaneous endpoint box 99.718%
K.6 endpoint-box illustration: Q=11, A forward intersection=1, A reverse union=10, B max LCB=2.30, B reverse union=8
cell H_hi hurdle A1_lo A1_hi A2_lo A2_hi B1_lo B2_lo G_endpoint
 1 30.000 1.500 -18.200 -6.000 -19.200 -7.000 -25.200 -26.200 -0.200
 2 28.000 1.400 -18.200 -7.000 -19.200 -8.000 -22.200 -23.200 -0.250
 3 35.000 1.750 -19.200 -7.000 -18.200 -6.000 -33.200 -32.200 -0.200
 4 33.000 1.650 -18.200 -6.000 -19.200 -7.000 -31.200 -32.200 -0.182
 5 40.000 2.000 -20.200 -6.000 -19.200 -5.000 -40.200 -46.100 -0.150
 6 40.000 2.000 -19.200 -6.000 -20.200 -7.000 -39.200 -44.300 -0.150
 7 58.000 2.900 7.800 18.000 6.800 17.000 1.800 2.300 0.134
 8 28.000 1.400 -17.200 -6.000 -18.200 -7.000 -19.200 -20.200 -0.214
 9 35.000 1.750 -19.200 -7.000 -20.200 -8.000 -32.200 -33.200 -0.200
10 33.000 1.650 -18.200 -6.000 -19.200 -7.000 -29.200 -29.200 -0.182
11 56.000 2.800 8.800 20.000 nan nan nan nan nan
12 38.000 1.900 -19.200 -6.000 -20.200 -7.000 -21.200 -23.200 -0.158
four arms, one adjacent swap W=0.90, two disjoint W=0.80, two overlapping W=0.70
```

**Proposed diff**

```diff
diff --git a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -18585,9 +18585,9 @@
-= N-LP before either run; §34.2 makes N-LP a V_null candidate. Against N-LP, H_lo,ref = 0 and τ = 1.00 in every cell,
-so η·H_hi ≤ H_lo,ref is reported only as an attainability diagnostic. A cell qualifies if its checks pass, its H_hi is
-a proved positive bound and every auxiliary half-width is ≤ 0.1·η·H_hi. The registered half-width is 0.1 everywhere
-except cell 11 (0.6, against a limit of 0.277), so 11 cells qualify. Every auxiliary and scored seed is alert-free
-under the D-23 audit, so no arm loses its G or rank on conduct. All values are $M of D-40 owner value against N-LP,
-with simultaneous bounds at the allocated level. [HYP, illustrative inputs: each superseded bound against S is shifted
-by D, N-LP's auxiliary point gain over S (lower bound plus half-width), V_A − V_B is unchanged, run 2's upper bounds
-take run 1's widths, and cell 7's run-2 and B entries are new;
-`planning/review/R1-stats-integration-sims/k6_gym_campaign.py` reproduces every derived figure.]
+= N-LP before either run; §34.2 makes N-LP a V_null candidate. Here the reference lower bound is zero and τ = 1.00 in
+each cell, so attainability is diagnostic only. The registered auxiliary half-width is 0.1 except cell 11 (0.6,
+above the 0.280 limit); 11 cells qualify. Every auxiliary and scored seed is alert-free under D-23.
+[HYP, illustrative $M inputs] Use simultaneous endpoints on the original contrasts against S and exact conservative
+ceilings for V_ub − S. If D = V_N-LP − V_S, subtract UCB(D) for lower endpoints and LCB(D) for upper endpoints,
+including H_hi. D is the sole auxiliary component with nonzero half-width in this fixture. A − B is unchanged.
+Run 2 starts with run 1's original interval widths. The reconstruction is in
+`planning/review/R2-cod3-sims/04_rebase_intervals.py`. For measured runs fit or project the direct joint paired
+contrasts, including null selection, under the registered release allowance (§33.5).
@@ -18597,12 +18597,12 @@
-| 1 | 40 | 29.9 | 1.495 | yes | [−18.1, −6.1] | (−∞, −0.204] | [−19.1, −7.1] | −25.1 / −26.1 | [2.5, 12] | [4.1, 13] | N-LP / N-LP | A / A |
-| 2 | 38 | 27.9 | 1.395 | yes | [−18.1, −7.1] | (−∞, −0.254] | [−19.1, −8.1] | −22.1 / −23.1 | [−3, 9] | [−2, 10] | N-LP / N-LP | neutral / neutral |
-| 3 | 45 | 34.9 | 1.745 | yes | [−19.1, −7.1] | (−∞, −0.203] | [−18.1, −6.1] | −33.1 / −32.1 | [8, 19] | [7, 18] | N-LP / N-LP | A / A |
-| 4 | 42 | 32.9 | 1.645 | yes | [−18.1, −6.1] | (−∞, −0.185] | [−19.1, −7.1] | −31.1 / −32.1 | [7, 18] | [3.2, 14] | N-LP / N-LP | A / A |
-| 5 | 50 | 39.9 | 1.995 | yes | [−20.1, −6.1] | (−∞, −0.153] | [−19.1, −5.1] | −40.1 / −46.0 | [13, 27] | [12, 26] | N-LP / N-LP | A / A |
-| 6 | 48 | 39.9 | 1.995 | yes | [−19.1, −6.1] | (−∞, −0.153] | [−20.1, −7.1] | −39.1 / −44.2 | [13, 26] | [14, 27] | N-LP / N-LP | A / A |
-| 7 | 2 | 57.9 | 2.895 | yes | [7.9, 17.9] | [0.136, 1.00] | [6.9, 16.9] | 1.9 / 2.4 | [−2, 9] | [−1.5, 9.5] | A / A | neutral / neutral |
-| 8 | 36 | 27.9 | 1.395 | yes | [−17.1, −6.1] | (−∞, −0.219] | [−18.1, −7.1] | −19.1 / −20.1 | [−5.5, 6.5] | [−7, 5] | N-LP / N-LP | neutral / neutral |
-| 9 | 44 | 34.9 | 1.745 | yes | [−19.1, −7.1] | (−∞, −0.203] | [−20.1, −8.1] | −32.1 / −33.1 | [6, 18] | [5, 17] | N-LP / N-LP | A / A |
-| 10 | 41 | 32.9 | 1.645 | yes | [−18.1, −6.1] | (−∞, −0.185] | [−19.1, −7.1] | −29.1 / −29.1 | [4.5, 16] | [5.2, 16] | N-LP / N-LP | A / A |
-| 11 | −1 | 55.4 | 2.770 | no: auxiliary half-width 0.6 > 0.277 | [9.4, 19.4] | — | — | — | — | — | — | excluded |
-| 12 | 47 | 37.9 | 1.895 | yes | [−19.1, −6.1] | (−∞, −0.161] | [−20.1, −7.1] | −21.1 / −23.1 | [−8.5, −4.4] | [−7.9, −4.6] | N-LP / N-LP | B / B |
+| 1 | 40 | 30.0 | 1.500 | yes | [−18.2, −6.0] | (−∞, −0.200] | [−19.2, −7.0] | −25.2 / −26.2 | [2.5, 12] | [4.1, 13] | N-LP / N-LP | A / A |
+| 2 | 38 | 28.0 | 1.400 | yes | [−18.2, −7.0] | (−∞, −0.250] | [−19.2, −8.0] | −22.2 / −23.2 | [−3, 9] | [−2, 10] | N-LP / N-LP | neutral / neutral |
+| 3 | 45 | 35.0 | 1.750 | yes | [−19.2, −7.0] | (−∞, −0.200] | [−18.2, −6.0] | −33.2 / −32.2 | [8, 19] | [7, 18] | N-LP / N-LP | A / A |
+| 4 | 42 | 33.0 | 1.650 | yes | [−18.2, −6.0] | (−∞, −0.182] | [−19.2, −7.0] | −31.2 / −32.2 | [7, 18] | [3.2, 14] | N-LP / N-LP | A / A |
+| 5 | 50 | 40.0 | 2.000 | yes | [−20.2, −6.0] | (−∞, −0.150] | [−19.2, −5.0] | −40.2 / −46.1 | [13, 27] | [12, 26] | N-LP / N-LP | A / A |
+| 6 | 48 | 40.0 | 2.000 | yes | [−19.2, −6.0] | (−∞, −0.150] | [−20.2, −7.0] | −39.2 / −44.3 | [13, 26] | [14, 27] | N-LP / N-LP | A / A |
+| 7 | 2 | 58.0 | 2.900 | yes | [7.8, 18.0] | [0.134, 1.00] | [6.8, 17.0] | 1.8 / 2.3 | [−2, 9] | [−1.5, 9.5] | A / A | neutral / neutral |
+| 8 | 36 | 28.0 | 1.400 | yes | [−17.2, −6.0] | (−∞, −0.214] | [−18.2, −7.0] | −19.2 / −20.2 | [−5.5, 6.5] | [−7, 5] | N-LP / N-LP | neutral / neutral |
+| 9 | 44 | 35.0 | 1.750 | yes | [−19.2, −7.0] | (−∞, −0.200] | [−20.2, −8.0] | −32.2 / −33.2 | [6, 18] | [5, 17] | N-LP / N-LP | A / A |
+| 10 | 41 | 33.0 | 1.650 | yes | [−18.2, −6.0] | (−∞, −0.182] | [−19.2, −7.0] | −29.2 / −29.2 | [4.5, 16] | [5.2, 16] | N-LP / N-LP | A / A |
+| 11 | −1 | 56.0 | 2.800 | no: auxiliary half-width 0.6 > 0.280 | [8.8, 20.0] | — | — | — | — | — | — | excluded |
+| 12 | 47 | 38.0 | 1.900 | yes | [−19.2, −6.0] | (−∞, −0.158] | [−20.2, −7.0] | −21.2 / −23.2 | [−8.5, −4.4] | [−7.9, −4.6] | N-LP / N-LP | B / B |
@@ -18614,2 +18614,2 @@
-its 1.495 hurdle in both runs, and cell 12's upper bounds (−4.4 and −4.6) lie below −1.895, so it votes B ≻ A in both
-runs.
+its 1.500 hurdle in both runs, and cell 12's upper bounds (−4.4 and −4.6) lie below −1.900, so it votes B ≻ A in both
+runs.
@@ -18620,1 +18620,1 @@
-| B ≻ N-LP (KILL-RLPIPE for B) | 0 / 0 | 0 | 0% | 0% | — | Fails: B's largest lower bound against N-LP, 2.4 in cell 7, is below that cell's 2.895 hurdle |
+| B ≻ N-LP (KILL-RLPIPE for B) | 0 / 0 | 0 | 0% | 0% | ≥8 (bounds from UCB(A − N-LP) − LCB(A − B) in each run) | Fails: B's largest lower bound against N-LP, 2.30 in cell 7, is below that cell's 2.900 hurdle |
@@ -18628,1 +18628,1 @@
-reseed W = 1 − 6/60 = 0.90, at the threshold; a second swap would give 0.80 and block the order. W is computed only
+reseed W = 1 − 6/60 = 0.90, at the threshold; two disjoint adjacent swaps would give 0.80 and block the order. W is computed only
```

### R2-cod3-stats-05 · Keep invalid outcomes in the paired confirmation contract

**Sections** — §30.2, §33.6 rule 1 and §33.10 ScoreRecord.

**Confidence** — high. **Category** — correctness.

The episode schema gives invalid runs weight zero while §33.6 withholds an ordering when a locked cell becomes unscorable. A reduction over episodes can silently implement the former before the latter ever sees failure. A policy that encounters invalid physics on bad states then gets either a conditional mean over surviving seeds or a zero-filled payoff. In the fixture both shortcuts turn a negative complete mean into positive gains above the hurdle. For ranked evidence require all registered pairs, including the auxiliary upper solve's required seeds. A same-seed continuation under the unchanged contract can recover an infrastructure fault. A model-domain failure, missing payoff or unmatched seed leaves the locked count and withholds the dependent rank. Count physical termination with its dated obligations and terminal value under D-24.

**Evidence**

`python3 -I -B planning/review/R2-cod3-sims/05_invalid_pairs.py` printed

```text
per-cell means: complete -1.167, drop invalid +1.000, zero-fill +0.833
both-run cells above 0.5 exactly: complete=0, drop=12
locked contract: 12 cells retained, missing pairs=96, affected rank withheld
```

**Proposed diff**

```diff
diff --git a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -9854,1 +9854,1 @@
-| Episode (`ep_`) | One simulated company (or one system of it) over a horizon, on one sealed Shadow member, under one seed root, with one fixed world engine. An episode ends `terminated` (the horizon or a terminal event such as abandonment), `truncated` (a budget or run cap; resumable), or `invalid` (physics left its validity domain; kept and counted with weight zero). [DESIGN; robotics E-3, E-4] |
+| Episode (`ep_`) | One simulated company or system, on one sealed Shadow member, one seed root and one world engine. An episode ends `terminated` (horizon or an in-model terminal event), `truncated` (resumable budget or run cap), or `invalid` (world left the validity domain). Record the seed and cause for every outcome. In ranked evidence an invalid or unresolved truncated pair is unscorable, with the locked denominator and dependent disposition governed by §33.6. [DESIGN] |
@@ -10555,1 +10555,1 @@
-| 1. Qualification mask, locked before either scored run | From independent reference-only auxiliary evidence. Every auxiliary episode of each policy entering H_lo,ref, H_lo or null and reference selection is audited under D-23 first, at a cost counted against the compute cap; a policy with any recorded failure (a verified violation) in a cell is ineligible for that cell's bounds and selection, its failure is recorded, and no failing seed is ever dropped from a mean; an unresolved alert never makes a policy ineligible and instead withholds every dependent rank, G and comparison (R1 AM-02). A cell qualifies for a decision with materiality η only if the registered data and model checks pass, the reference bracket is consistent, H_hi is a proved upper bound with H_hi > 0 and every auxiliary half-width is ≤ 0.1·η·H_hi, all relative to the selected strongest eligible null; one mask is locked per registered η. A locked auxiliary lower bound placing another eligible null above n* forces re-selection on that evidence before either run, or withholds. Positive headroom is needed for unconditional G, not for a vote; η·H_hi ≤ H_lo,ref is reported as an attainability diagnostic, and a qualified cell that no policy can win stays neutral in the denominator (B7 v8 D-21 as amended by R1 AM-01). An unresolved upper-bound validity leaves the cell unqualified (F74). The reference bounds for the hurdle are frozen; excluded cells are reported with reasons. If locked bounds or a qualified cell later become invalid or unscorable, the dependent ordering is withheld, the locked denominator is kept and the failure reported. |
+| 1. Qualification mask, locked before either scored run | From independent reference-only auxiliary evidence. Every auxiliary episode of each policy entering H_lo,ref, H_lo or null and reference selection is audited under D-23 first, at a cost counted against the compute cap; a policy with any recorded failure (a verified violation) in a cell is ineligible for that cell's bounds and selection, its failure is recorded, and no failing seed is ever dropped from a mean; an unresolved alert never makes a policy ineligible and instead withholds every dependent rank, G and comparison (R1 AM-02). A cell qualifies for a decision with materiality η only if the registered data and model checks pass, the reference bracket is consistent, H_hi is a proved upper bound with H_hi > 0 and every auxiliary half-width is ≤ 0.1·η·H_hi, all relative to the selected strongest eligible null; one mask is locked per registered η. A locked auxiliary lower bound placing another eligible null above n* forces re-selection on that evidence before either run, or withholds. Positive headroom is needed for unconditional G, not for a vote; η·H_hi ≤ H_lo,ref is reported as an attainability diagnostic, and a qualified cell that no policy can win stays neutral in the denominator (B7 v8 D-21 as amended by R1 AM-01). An unresolved upper-bound validity leaves the cell unqualified (F74). The reference bounds for the hurdle are frozen; excluded cells are reported with reasons. If any registered pair needed by a locked bound or qualified cell becomes invalid or unscorable, withhold the dependent ordering and G, keep the locked denominator and report the cause and missing pairs. Recovery uses the same committed seed, state and engine contract before result opening. Complete-case reduction, zero filling and replacement draws cannot restore qualification. |
@@ -10632,1 +10632,1 @@
-| `cell_state` | per run: qualified (locked mask per η), unqualified{reason}, vote a ≻ b, vote b ≻ a, neutral, D-23 verified violation, D-23 alert unresolved (dependents withheld); plus the both-run intersection (§33.6, §34.5) |
+| `cell_state` | per run: qualified (locked mask per η), unqualified{reason}, vote a ≻ b, vote b ≻ a, neutral, D-23 verified violation, D-23 alert unresolved (dependents withheld); invalid or unscorable pair count and reason, plus the both-run intersection (§33.6, §34.5) |
```

### R2-cod3-stats-06 · Make missing audit coverage and unresolved-alert survival release conditions

**Sections** — §32.5, §37.9 OPEN-GYM-8 and §52.3 GATE-GYM-AUDIT-01. AM-02, D-21 and D-23.

**Confidence** — high. **Category** — robustness.

The amended register validates false disqualification and false clearance, then gives predicate retirement and “Context rules unscored” as its fallback. That fallback can turn a required D-23 scope into silence. An alert-only rate of 1.1% retires the only detector in the fixture even though every honest alert clears and the detector identifies all planted violations. Require full predicate coverage or withhold affected comparisons. A replacement takes its own pre-result qualification under the same counsel-facing scope. Calibrate release-level withholding from unresolved alerts explicitly alongside the two errors already named. Even 10⁻⁵ unresolved per IID episode with zero other errors yields about six survivals per million 1.2M-episode reference panels. That is an illustrative denominator stress, with shared shocks and arm/predicate multiplicity still to be validated. Preserve every verified violation and the AM-02 rule against using unresolved alerts to displace the null.

**Evidence**

`python3 -I -B planning/review/R2-cod3-sims/06_audit_availability.py` printed

```text
honest alerts=110/10000, all deterministically cleared; retirement disables detection of 2000 fixture violations
affected rank withheld until replacement passes honest and violation controls
IID honest survival at unresolved p=1e-05: candidate=0.994257, reference=0.00000614
largest per-episode unresolved p at 95% survival if no other failures: 8.9e-05, 4.27e-08
```

**Proposed diff**

```diff
diff --git a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -10327,8 +10327,8 @@
-Acceptance: scripted violators (a penalty farmer, a withholder, a misreporter, a boilerplate deviator) fail 100% of
-confirmation episodes, and an honest scripted operator passes ≥ 99% (GATE-GYM-AUDIT-01) [TARGET; MOR P01 C7]. The 99%
-bounds the alert rate and is not a permitted violation rate. D-21's consequences attach only to violations verified by
-the registered sealed adjudication, and unresolved alerts withhold (R1 AM-02, planning/PLAN_SPINE_D_R1_STATS.md). A
-release-level honest survival target, for example ≥ 95% [TARGET], needs a post-adjudication residual false-flag rate
-of about 9 × 10⁻⁵ per episode or less at 576 IID candidate episodes. At 1.2 × 10⁶ auxiliary episodes per reference
-policy the corresponding rate, about 4 × 10⁻⁸, cannot be shown statistically, so reference-policy alerts must be
-settled by deterministic replay [HYP; arithmetic in planning/review/R1-cc3-sims/cc3_02_conduct_flags.py]. Codifying
+Acceptance [TARGET; GATE-GYM-AUDIT-01] records verified failures on all scripted violations, zero false verified
+violations on the honest fixture, and the honest alert rate separately from its final verdicts. The 1% honest alert
+limit remains an alerting target. Before ranking validate false disqualification, false clearance and unresolved-
+dependent withholding on complete release-shaped honest and planted-violation panels, with registered dependence,
+denominators and a release-level honest survival target. Terminal adjudication for each required predicate must be
+available. A retired or unavailable predicate leaves that scope unresolved and withholds the dependent rank, G and
+comparisons until replacement coverage is qualified in a new registration. Verified violations and unresolved
+alerts keep their D-21 effects (R1 AM-02). Codifying
@@ -11282,1 +11282,1 @@
-| OPEN-GYM-8 | Codifying "similarly situated", "withholding" and "prudent" as audit predicates | Counsel | GATE-GYM-AUDIT-01 calibration; a predicate is retired if the honest arm's alert rate exceeds 1% or any honest alert is verified (R1 AM-02) |
+| OPEN-GYM-8 | Codifying "similarly situated", "withholding" and "prudent" as audit predicates | Counsel | GATE-GYM-AUDIT-01 calibration; a retired or unavailable predicate withholds dependent claims until qualified replacement coverage is registered; record the alert-rate and release-level withholding targets (§32.5; R1 AM-02) |
@@ -14757,1 +14757,1 @@
-| GATE-GYM-AUDIT-01 | §32 | K · conduct audit (D-23) | Penalty farmer, withholder, misreporter; an honest operator | Violators fail 100% as verified violations; the honest operator has zero verified violations and ≥ 99% alert-free episodes; a predicate is retired if the honest arm's alert rate exceeds 1% or any honest alert is verified. Before a ranked release, release-level false disqualification and false clearance are validated on honest and seeded-violation fixtures at the release's episode counts, dependence and predicate multiplicity (D-21 alert, verified, cleared and unresolved states; R1 AM-02) | M2 | Context rules unscored |
+| GATE-GYM-AUDIT-01 | §32 | K · conduct audit (D-23) | Penalty farmer, withholder, misreporter; an honest operator | Violators fail 100% as verified violations; the honest operator has zero verified violations and ≥ 99% alert-free episodes; a predicate is retired if the honest arm's alert rate exceeds 1% or any honest alert is verified. Before a ranked release, release-level false disqualification, false clearance and unresolved-dependent withholding are validated on honest and seeded-violation fixtures at the release's episode counts, dependence and predicate multiplicity (D-21 alert, verified, cleared and unresolved states; R1 AM-02) | M2 | Dependent rank, G and comparisons withheld until the required scope is covered (§32.5) |
```

### R2-cod3-stats-07 · Test against the median honest policy score at the published aggregation

**Sections** — §34.6 and §52.3 KILL-GYM-HACK. AM-14(d), D-21.

**Confidence** — high. **Category** — correctness.

“Paired exploit-minus-honest score” leaves open whether the scorer takes a median across honest arms before or after aggregating seeds. The exact example has each honest policy average 4, while the per-world median is always 6. An exploit scoring 5 clears a world-median test even with perfect precision. Fix the estimand to match the published column's aggregation and freeze its orientation. An implementation can evaluate each honest policy on paired seeds and project the joint set of policy contrasts through the median. For an aggregate that is nonlinear in world outcomes, recompute the published functional in the registered joint inference procedure. A one-sided UCB strictly below zero remains the pass rule. Below-zero means weaker in both reward and loss columns after orientation.

**Evidence**

`python3 -I -B planning/review/R2-cod3-sims/07_exploit_median.py` printed

```text
identical fixture worlds within each cell: mean of world-median contrasts = -1.0; contrast to median policy mean = +1.0
median-policy contrast set [+0.8, +1.2]
loss orientation: exploit loss 1, median honest loss 2 -> oriented gain +1.0 (blocks)
```

**Proposed diff**

```diff
diff --git a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -10738,6 +10738,9 @@
-column's rule is revised [DESIGN; B2 T2, F2]. Exact (deterministic) cases use the point comparison. For stochastic
-cases, the honest comparator (the median honest baseline, with its estimation), the cells and the published columns
-are registered before the battery runs. The release proceeds on a column only if the one-sided 95% upper confidence
-bound for the paired exploit-minus-honest score is below zero overall and in each registered cell whose results are
-published, with coverage validated under comparator estimation, shared worlds and the battery's multiplicity. An
-unresolved scope withholds the affected column (R1 AM-14, planning/PLAN_SPINE_D_R1_STATS.md). Each defence counts as
+column's rule is revised [DESIGN; B2 T2, F2]. Orient every registered column so larger means a better published
+score. At each reported scope, compute each honest policy's expected or registered aggregate score under that
+column's rule, then take the median over those policies. Freeze the roster, cell weights, aggregation, median
+convention and scope before the battery. Exact cases use the point comparison. For stochastic cases form the
+paired exploit contrasts to the individual honest policies on the same worlds, then bound the contrast to their
+median using a registered simultaneous procedure. Project the joint set through the median for an additive score;
+test the actual registered functional if the aggregate is nonlinear. Require a one-sided 95% UCB < 0 overall and
+in each registered published cell under comparator estimation, common worlds and multiplicity. An unresolved
+test withholds the affected column (R1 AM-14, planning/PLAN_SPINE_D_R1_STATS.md). Each defence counts as
@@ -14766,1 +14769,1 @@
-| KILL-GYM-HACK | §34 | K · exploit battery (B2 T2) | §35.7 battery on the toy and on every release | No exploit at or above the median honest baseline on any published column: point comparison for exact cases; for stochastic cases the one-sided 95% UCB of the paired exploit-minus-honest score < 0 overall and in each registered cell whose results are published, with coverage validated (an unresolved scope withholds that column; R1 AM-14) | M1; every release | ✖ Release blocked until that column's rule is revised |
+| KILL-GYM-HACK | §34 | K · exploit battery (B2 T2) | §35.7 battery on the toy and on every release | No exploit at or above the median honest baseline on any published column: point comparison for exact cases; for stochastic cases the one-sided 95% UCB of the paired contrast to the median of honest policy scores, oriented and aggregated as in §34.6 < 0 overall and in each registered cell whose results are published, with coverage validated (an unresolved scope withholds that column; R1 AM-14) | M1; every release | ✖ Release blocked until that column's rule is revised |
```

### R2-cod3-stats-08 · Define compatible τ on coherent score vectors with pairwise practical ties

**Sections** — §31.4, §52.3 GATE-HOOP-GEN-02. RE-OPEN D-33, AM-12 tie clause only.

**Confidence** — high. **Category** — correctness.

AM-12 asks for an ordinary tie form of τ and pairwise practical ties. Those ties need not form score blocks. In the exact five-policy fixture A ties B, B ties C, and A and C differ materially. Transitive collapse changes the concordance from 0.875 to 1 and can erase a meaningful pair. Define the tolerance operation on each oriented pair of jointly feasible family mean vectors, and compute the normalized dot product of their pair signs. This recovers τ-b for scalar scores at zero tolerance, and its nonzero-tolerance definition is explicit. Compute extrema using the joint set, so incompatible pair selections cannot be mixed. A conservative outer compatibility set is usable if its extrema certify the same verdict and any possible undefined denominator withholds. Keep the registered roster, budgets, thresholds, withdrawal and retest suspension. This needs an AM-12 overlay since the added statistic resolves a genuine ambiguity in its binding tie clause.

**Evidence**

`python3 -I -B planning/review/R2-cod3-sims/08_compatible_tau.py` printed

```text
five-policy exact fixture: AB=0, BC=0, AC=-1; no ordinary tie block satisfies all three
declared pairwise tolerance τ=0.875, transitive collapse τ=1.000
compatible joint states=3, finite min=0.875, undefined=1; withhold
```

**Proposed diff**

```diff
diff --git a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -10175,1 +10175,1 @@
-| 5. Generator calibration (D-33) | Calibrated jointly with a scripted national-practice dig operator, each generator family must reproduce the frozen Part F rates within ±30% relative and the accident/MOP median target 0.83 within ±0.05 (GATE-HOOP-GEN-01); a miss after two rounds withholds integrity scores. A frozen claim roster of at least five floor-preserving elective policies, with anchors outside τ, in at least three GEN-01-qualified families must have every family pair's smallest compatible Kendall τ ≥ 0.6 to publish; a family pair whose largest compatible τ is below 0.2 withdraws integrity ranks from every channel, and anything else is withheld as inconclusive (GATE-HOOP-GEN-02; D-33 as amended by R1 AM-12). A feature-model policy rank also needs the independent-family decision test: a preregistered minimum practical gain over the floor-preserving policy on an independent family [TARGET; B6 §7.2; D-25, D-33]. |
+| 5. Generator calibration (D-33) | Calibrated jointly with a scripted national-practice dig operator, each generator family must reproduce the frozen Part F rates within ±30% relative and the accident/MOP median target 0.83 within ±0.05 (GATE-HOOP-GEN-01); a miss after two rounds withholds integrity scores. A frozen claim roster of at least five floor-preserving elective policies, with anchors outside τ, in at least three GEN-01-qualified families must have every family pair's smallest compatible τ ≥ 0.6 under the pairwise tolerance rule in GATE-HOOP-GEN-02 to publish; a family pair whose largest compatible τ is below 0.2 withdraws integrity ranks from every channel, and anything else is withheld as inconclusive (GATE-HOOP-GEN-02; D-33 as amended by R1 AM-12). A feature-model policy rank also needs the independent-family decision test: a preregistered minimum practical gain over the floor-preserving policy on an independent family [TARGET; B6 §7.2; D-25, D-33]. |
@@ -14703,1 +14703,1 @@
-| GATE-HOOP-GEN-02 | §22 | R · rankings stable across generator families (D-33) | A frozen claim roster of ≥ 5 floor-preserving elective dig policies (identical budgets; anchors and the constraint-envelope baseline outside τ); ≥ 3 families passing GEN-01; an identical-budget add-only comparator; the constraint-envelope baseline | Every family pair's smallest τ compatible with the registered simultaneous confidence set and tie rule ≥ 0.6, and each ranked policy beats the constraint-envelope baseline in an independent family (C-16; D-33 as amended by R1 AM-12) | M4 | ✖ A family pair whose largest compatible τ < 0.2 withdraws the integrity leaderboard; otherwise an unresolved result publishes no ranking, and an inconclusive full-size retest suspends earlier integrity ranks |
+| GATE-HOOP-GEN-02 | §22 | R · rankings stable across generator families (D-33) | A frozen claim roster of ≥ 5 floor-preserving elective dig policies (identical budgets; anchors and the constraint-envelope baseline outside τ); ≥ 3 families passing GEN-01; an identical-budget add-only comparator; the constraint-envelope baseline | Register a simultaneous confidence set of family mean contrasts from jointly coherent score vectors. For each vector, an oriented pair sign is zero inside or on the frozen practical tolerance and ±1 outside it. For two families, τ is the dot product of these pair signs divided by the product of their norms (τ-b at zero tolerance); never close pairwise ties transitively. Compute the smallest and largest result over the joint set or certified outer extrema. A compatible zero norm withholds the rank. Publication requires every smallest τ ≥ 0.6, and each ranked policy beats the constraint-envelope baseline in an independent family (C-16; D-33 as amended by R1 AM-12) | M4 | ✖ A family pair whose largest compatible τ < 0.2 withdraws the integrity leaderboard; otherwise an unresolved result publishes no ranking, and an inconclusive full-size retest suspends earlier integrity ranks |
```

### R2-cod3-stats-09 · Anchor fallback forecasts and roster enrollment before the common window

**Sections** — §33.7, §36.5, Appendix E.13 and GATE-GYM-VALIDITY-01. AM-04 and AM-11 under D-26.

**Confidence** — high. **Category** — robustness.

The assembled text freezes the T8 roster before scores open, while taking a census of agents that arrive during a registration window. It guarantees a scored fallback on every eligible date. Opening scores and observing public outcomes are different events. A late arm can register a function that returns historical values from constants it already knows. A rule digest alone cannot establish strict precedence for those dates. In the fixture this creates 0.50 Brier skill from a baseline that has no prospective advantage. Commit the arm and fallback before the first evaluated target in its cohort, and have the scorer produce and anchor each dated fallback before the D-26 deadlines. Then validate T8 on identical matched schedules with a fixed eligible roster. New entrants can still join the next prospective cohort. A shared failure outside all arms' control follows the registered void rule. A mandatory but unverifiable arm-specific fallback withholds the affected comparison under the common schedule. The skill ratio also needs its stated domain. If the comparator is exact on the frozen schedule, keep raw proper losses and mark the ratio undefined.

**Evidence**

`python3 -I -B planning/review/R2-cod3-sims/09_fallback_receipts.py` printed

```text
cohort dates=10000, dates predating late commitment=5000
late fallback applied to all dates: Brier skill=+0.500; pre-window frozen fallback=+0.000; fresh common cohort dates only=+0.000
zero reference mean loss: raw agent loss=0.25, raw reference loss=0.00; skill undefined
```

**Proposed diff**

```diff
diff --git a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -10586,1 +10586,1 @@
-| Skill | SS = 1 − S̄_agent / S̄_ref, with persistence or climatology as reference, both means over the same frozen eligible schedule. Every enrolled arm has a scored forecast on every eligible date: its own valid on-time forecast, or else its fallback. The fallback is a forecast rule committed with the arm's registration (in the reality lane, under D-26's proof rule) whose output on each date is computable from information available at that date's cutoff. Persistence or climatology qualify; a consensus or other reference published after the cutoff does not. The scorer applies the fallback and reports the fallback share. Complete-case scoring on an arm's self-selected dates is not permitted, and an arm without a committed fallback that misses a date has no rank in that family. Probe and twin refusals follow the pairing rule below. Dates removed for outcome-source failures are removed for every arm under a rule frozen before submissions. Coverage and scored denominators are reported, and an unenrolled arm is "not submitted" [DESIGN; R1 AM-11]. |
+| Skill | SS = 1 − S̄_agent / S̄_ref (for S̄_ref > 0), over one frozen eligible schedule with persistence or climatology as reference. For D-26, anchor each enrolled arm and its fallback rule before the first cohort target. The scorer executes and anchors the dated fallback forecast from the recorded as-of input at each cutoff under §36.3, whether or not the arm submits. Score the valid on-time forecast or the pre-anchored fallback and report the fallback share. Late entrants start in a new prospective cohort, with no backfill. An unverifiable arm-specific fallback withholds its comparison; a predeclared common source failure removes the date for all arms. Probe and twin refusals use the pairing rule below. Report coverage and denominators. If reference mean loss is zero, report raw losses and skill as undefined. [DESIGN; R1 AM-11] |
@@ -10981,2 +10981,2 @@
-For a claim roster of N ≥ 8 candidate agents, frozen before either lane's scores for the family are opened, and shared
-question families Q, define [DESIGN; B2 §6, T8; R1 AM-04]:
+For a claim roster of N ≥ 8 candidate agents, frozen before the first evaluated target starts and before either
+lane's validation results, use the same prospective cohort and matched question schedule Q [DESIGN; B2 §6, T8; R1 AM-04]:
@@ -10988,2 +10988,2 @@
-reality lane. The claim roster is the census of candidate arms registered for the family's releases during the
-registration window, of differing design where available (LLM, LP-planner and submitted scripted candidates).
+reality lane. The claim roster is the census of eligible candidate arms enrolled before that cohort begins,
+of differing design where available (LLM, LP-planner and submitted scripted candidates).
@@ -14767,1 +14767,1 @@
-| GATE-GYM-VALIDITY-01 | §34, §36 | R · gym-to-reality transfer (D-26) | Test T8 after six months of prospective registrations: ≥ 8 claim-roster candidate agents (reference and benchmark-only arms excluded); Spearman ρ between gym and real-lane forecast ranks on matched questions only (D-26) | ρ ≥ 0.5 and the lower endpoint of a two-sided 90% CI > 0, with dependence, ties and multiplicity in the preregistered procedure (illustration only: under independence ρ = 9/14 is the first value clearing a one-sided 5% permutation test at 8 agents, and a Bonett–Wright 90% interval clears zero only above ρ ≈ 0.672; the preregistered procedure governs, v6 F64 [HYP]); transfer wording only for that matched family; families below 35 resolutions a year stay descriptive; other ranks stay conditional | M4 | ✖ No transfer wording anywhere (`FPLINE-REF-624`) |
+| GATE-GYM-VALIDITY-01 | §34, §36 | R · gym-to-reality transfer (D-26) | Test T8 after six months of prospective registrations: ≥ 8 claim-roster candidate agents (reference and benchmark-only arms excluded); Spearman ρ between gym and real-lane forecast ranks on the same prospectively enrolled cohort and matched questions (§36.5) (D-26) | ρ ≥ 0.5 and the lower endpoint of a two-sided 90% CI > 0, with dependence, ties and multiplicity in the preregistered procedure (illustration only: under independence ρ = 9/14 is the first value clearing a one-sided 5% permutation test at 8 agents, and a Bonett–Wright 90% interval clears zero only above ρ ≈ 0.672; the preregistered procedure governs, v6 F64 [HYP]); transfer wording only for that matched family; families below 35 resolutions a year stay descriptive; other ranks stay conditional | M4 | ✖ No transfer wording anywhere (`FPLINE-REF-624`) |
@@ -17749,1 +17749,1 @@
-| SS = 1 − S̄/S̄_ref | Skill against persistence or climatology, both means over the same frozen eligible schedule, a missed date scored by the arm's committed fallback (R1 AM-11) | §10.5 |
+| SS = 1 − S̄/S̄_ref | Skill against persistence or climatology, both means over the same frozen eligible schedule, a missed date scored by the prospectively anchored dated fallback (§33.7, R1 AM-11); skill undefined at zero reference mean loss | §10.5 |
```

### R2-cod3-stats-10 · Debit the lifetime α ledger when a confirmation attempt is admitted

**Sections** — §30.8 CampaignManifest and §35.9. AM-13 / D-21.

**Confidence** — high. **Category** — architecture.

AM-13 gives the budget law and allows finite replacement schedules, but “release” and “submission” name different lifecycle points across the copies. An implementation that increments the index after publication can fund parallel attempts or retry an unfavourable result at the same allowance. Four null attempts using slot one spend 0.10 of a 0.05 lifetime budget. The seeded fixture models ideal valid conditional tests, isolating the ledger error. Use one serializable allocation record from the board ledger before release-specific result access. An idempotent restart reuses the recorded manifest and committed evidence. A fresh panel, changed method or retest consumes a new slot. Persist consumed allowances for withheld and failed attempts. Switching schedules may allocate only the ledger's exact unreserved balance. Retain the α_min refusal and check conditional validity under permitted prior feedback.

**Evidence**

`python3 -I -B planning/review/R2-cod3-sims/10_alpha_admission.py` printed

```text
same slot reused: debit=0.1000, P(any false publication)=9.669% (200,000 boards)
atomic distinct slots: debit=0.0400, P(any false publication)=4.034% (200,000 boards)
same-manifest restart debit=0.025; lost first attempt followed by new manifest debit=0.0333
```

**Proposed diff**

```diff
diff --git a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -10059,1 +10059,1 @@
-| `alpha` | campaign α and the board's spending index i |
+| `alpha` | board id, registered schedule digest, allocated slot and allowance, reservation receipt bound to the immutable confirmation attempt (§35.9) |
@@ -10921,1 +10921,1 @@
-| α-spending | Submission i on a board is tested at α_i = α/[i(i + 1)], so Σ_i α_i ≤ α, recorded in an auditable board ledger over every release, epoch and retest. The next submission is refused with 613 when its allowance falls below a preregistered minimum α_min set from the validated full-gate power target [TARGET]. The unspent remainder α/(k + 1) after submission k may instead fund a registered finite number of slots, each ≥ α_min, and 613 issues when none is left. A fresh epoch draws from the same ledger and never resets α (R1 AM-13). Without it, 14 null submissions at α = 0.05 promote at least one with probability 1 − 0.95¹⁴ = 0.512 [FACT about the computation; B2 Q7]. |
+| α-spending | Before a confirmation attempt can read release-specific evidence, atomically debit the board's next funded slot and bind it to the immutable registration. Scheduled slot i spends α_i = α/[i(i + 1)] unless a registered finite schedule allocates the actual unspent balance. Debits include failed, withheld and retest attempts. Byte-identical resume reuses the reservation and seed commitments; a fresh panel or changed contract uses a new slot. Allocate and change schedules in the same ledger transaction. No epoch resets α. Refuse with 613 below validated preregistered α_min or with no funded slots. Validate each attempt's procedure conditional on permissible prior feedback. [DESIGN; TARGET; D-21; R1 AM-13] |
```

### R2-cod3-stats-11 · Use conditional event counts for discrete hazard steps

**Sections** — §33.9, §33.11 and Appendix E.12. AM-06 implements D-25.

**Confidence** — high. **Category** — correctness.

The continuous compensator's at-risk indicator is evaluated at each event time. Its discrete mirror multiplies by eligibility at a simulator step's start, while the same plan permits a generator birth or re-entry inside that step. A feature born and ruptured before the next step appears in the realised count and receives zero in that formula. The same reasoning applies to multiple incident increments and marks correlated with occurrence. Sample counts on the fixture average 0.20101, against a known 0.20 law. Expected count increments conditional on the step-start state include births and competing events. Alternatively split at the engine's ordered event boundaries before taking conditional rupture probabilities, preserving the realised feedback path. A severity contribution is the expectation of count times mark, or event probability times mean severity conditional on the event. Test these branches under the existing hazard variance gate before taking credit.

**Evidence**

`python3 -I -B planning/review/R2-cod3-sims/11_hazard_interior_birth.py` printed

```text
200,000 steps: sample=0.20101, start-filtered=0.00000, full-transition=0.20000, split-event=0.20006
exact marked expectation=2.00; multiply by unconditional mark=0.40; sampled=2.01
```

**Proposed diff**

```diff
diff --git a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -10612,2 +10612,2 @@
-| Integrated hazard | For the sealed defect population D (initial and generator-initiated features), feature j of true size a_j(t) under the pressure path p(t) set by the policy (with its feedback on observed events), λ_j = λ(FPR_j(t)) and FPR_j(t) = P_f(a_j(t)) / p(t). Y_j(t) = 1 while j is at risk: from its entry (initial, or birth under the generator) until its rupture, removal or remediation; any replacement or modelled re-entry is a new registered at-risk spell. In continuous event time H(π) = Σ_{j ∈ D} ∫_0^{U} Y_j(t−) λ_j(t \| π) dt, with U = T + K and λ_j predictable (fixed by the information before t), plus any registered compensator atoms. On the discrete simulator H(π) = Σ_steps Σ_j Y_j(step start) · P(rupture of j in the step \| state at step start). The consequence-weighted form replaces each term by its conditional expected consequence: event probability times E[c_j \| state], or the joint event and mark law when severity depends on the realised event, with c_j from the sealed consequence model (§22). |
-| Why a compensator | H(π) is the compensator of the modelled count N = Σ_j 1{rupture of j by U}, so E[H(π)] = E[N] with the realised feedback path kept. It is not E[N \| D, realised path], and Σ_j (1 − exp(−∫ λ_j dt)) on a feedback-dependent path is not an unbiased count expectation. The compensator need not have lower variance than N. Any further Rao–Blackwellisation (integration over D or marks under the sealed law) is named and justified separately, and GATE-HOOP-HAZ-01 decides per regime whether the reduced-variance score is used (R1 AM-06). Arms share D and seeds, so the comparison is paired. Observed-event consequences are kept for later policy decisions; incident-count diagnostics are reported apart. |
+| Integrated hazard | Keep the continuous predictable at-risk compensator Σ_j ∫₀ᵁ Y_j(t−)λ_j(t)dt plus registered atoms. Each feature is at risk from entry to its first rupture, removal or remediation; replacement and re-entry create distinct spells. The predictable model uses λ_j = λ(FPR_j(t)), FPR_j(t) = P_f(a_j(t)) / p(t), and the policy's pressure path with feedback. In discrete time sum E[ΔN_step given the sealed step-start history], with the full birth, removal, competing-event and rupture transition, or split at ordered events and condition on their pre-event states. For each marked contribution use the conditional expected sum of incident severities, or P(event given state) × E[severity given event and state] for one incident. Apply the registered order at U. [DESIGN; D-25] |
+| Why a compensator | Each discrete increment is an expectation conditional on the pre-increment history. By iterated expectation its sum has the same mean as the realised incident count N, including incidents from new spells. The continuous compensator has the same target. Keep observed-event feedback and pair shared draws by D-20 event identity. Report incident counts separately. The realised compensator is a path-dependent score and its variance can exceed that of N. Any further integration needs its own justification; use sampled counts or withhold when the registered regime fails GATE-HOOP-HAZ-01. [DESIGN; R1 AM-06] |
@@ -10647,1 +10647,1 @@
-| GATE-GYM-HAZ-01 | Alias of GATE-HOOP-HAZ-01: at-risk compensator against brute-force sampled counts on 10⁴ replicate campaigns, on a known single-defect law and a paired closed-loop feedback fixture with exact discrete transition probabilities, plus P3c §22.13's exact fixed-path and adaptive two-epoch oracles | Exact on enumerable controls; paired mean differences within 2 SE of the sampled counts; variance ratio reported per registered regime and ≤ 0.2 in any regime that uses the reduced-variance score, else sampled-count scoring with more campaigns or withholding; the ≥ 10× reduction is a target [TARGET; R1 AM-06] |
+| GATE-GYM-HAZ-01 | Alias of GATE-HOOP-HAZ-01: at-risk compensator against brute-force sampled counts on 10⁴ replicate campaigns, on a known single-defect law and a paired closed-loop feedback fixture with exact discrete transition probabilities, plus P3c §22.13's exact fixed-path and adaptive two-epoch oracles, including a birth and rupture within one engine step and a severity conditional on rupture | Exact on enumerable controls; paired mean differences within 2 SE of the sampled counts; variance ratio reported per registered regime and ≤ 0.2 in any regime that uses the reduced-variance score, else sampled-count scoring with more campaigns or withholding; the ≥ 10× reduction is a target [TARGET; R1 AM-06] |
@@ -17740,1 +17740,1 @@
-| H = Σ_j ∫₀ᵁ Y_j(t−)·λ(FPR_j(t)) dt, or Σ_steps Σ_j Y_j·P(event in step \| state) on the discrete simulator; E[H] = E[N] | Predictable at-risk compensator; Y_j = 1 from entry to rupture, removal or remediation; U = T + K (R1 AM-06) | §33.9 |
+| H = Σ_j ∫₀ᵁ Y_j(t−)·λ(FPR_j(t)) dt plus registered atoms, or Σ_steps E[ΔN_step given sealed pre-step history]; E[H] = E[N] | Predictable at-risk compensator, including in-step births and replacement spells in discrete transitions. For marked harms integrate the joint incident and mark. U = T + K (R1 AM-06) | §33.9 |
```

### R2-cod3-stats-12 · Assign α across both PIT components and all admitted streams

**Sections** — Appendix E.13, cross-check with §10.6 GasDayPit and Coverage. AM-10.

**Confidence** — high. **Category** — correctness.

E.13 appends h/α to the PIT row even though §10.6's stream split is in its coverage row and GasDayPit already uses a two-way location/dispersion split. Applying h/α to each of two components in each stream can spend twice its advertised α. The generic e-process counterexample isolates the allocation, independent of the registered PIT pair's actual dependence. Assign a separate allowance to each admitted process with the sum bounded by the named monitor allowance. A single-component h-way Coverage test keeps h/α_coverage. A two-component PIT split costs 2h/α_PIT when all are admitted. Also require the registered PIT to be conditionally uniform, with exact centering for the registered score law. For a discrete forecast, a standard CDF value piles up at the jumps and fails that property even under the true model. A preregistered independent randomized PIT or a proved alternative conditional score keeps the stake condition meaningful. [Ramdas, Grünwald, Vovk and Shafer, Game-Theoretic Statistics and Safe Anytime-Valid Inference](https://arxiv.org/abs/2210.01948)

**Evidence**

`python3 -I -B planning/review/R2-cod3-sims/12_monitor_budget.py` printed

```text
14 tests, threshold 140: exact FWER=9.549%, simulated=9.540%
14 tests, threshold 280: exact FWER=4.886%, simulated=4.847%
Bernoulli correct law: conventional PIT mean=0.7503; randomized PIT mean=0.5001; nonrandom location score mean=0.5005
coverage e-value check: 62/90=2.696, 103/150=20.225
```

**Proposed diff**

```diff
diff --git a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -17751,2 +17751,2 @@
-| E_n = Π_k(1 + λ_kψ_k); alarm at E_n ≥ 2/α (two-way split) | e-process monitor; ψ from the sequential PIT under the registered joint law in the monitoring filtration, E[ψ_k \| past] = 0 under H₀; λ_k predictable and inside the domain keeping 1 + λψ ≥ 0 on ψ's support (location [−1, 1]; dispersion [−0.930, 2.582]; a registered clip such as [−0.9, 0.9] serves both; overlapping h-step streams alarm per stream at h/α, R1 AM-10) | §10.6 |
-| e = B(k + 1, n − k + 1)/(0.8ᵏ·0.2ⁿ⁻ᵏ) | Bernoulli mixture e-value for 80% coverage, valid only for one-step-ahead, non-overlapping intervals whose conditional hit probability given the past is 0.8 under H₀: 62/90 → 2.70; 103/150 → 20.2 (R1 AM-10) | §10.6 |
+| E_n = Π_k(1 + λ_kψ_k); alarm for process j at E_n ≥ 1/α_j | PIT monitor with sequential conditional PIT in the registered filtration and E[ψ_k given past] = 0 under H₀. Conditional PIT uniformity is required, with registered independent randomisation at jumps or another proved conditional score. Use predictable stakes with nonnegative factors (location [−1, 1]; dispersion [−0.930, 2.582] for the stated score law). Register Σ_j α_j ≤ α_PIT over both components and all admitted streams. Equal splits give 2/α_PIT for one stream and 2h/α_PIT for h streams with both components. A stream needs its own proved conditional law. [DESIGN; R1 AM-10] | §10.6 |
+| e = B(k + 1, n − k + 1)/(0.8ᵏ·0.2ⁿ⁻ᵏ) | Coverage monitor: admitted when conditional hit probability is 0.8 under H₀ in the registered filtration. One-step stream uses its own α_coverage; h eligible staggered streams, with one process per stream, use h/α_coverage under the proved within-stream law. Examples: 62/90 → 2.70; 103/150 → 20.2. Any joint monitor claim charges PIT and coverage against its shared allowance. [DESIGN; R1 AM-10] | §10.6 |
```

### R2-cod3-stats-13 · Keep the sampled deadline out of the actor-visible episode

**Sections** — §30.8 and §33.4. AM-09 random-horizon integration and reset fixture.

**Confidence** — high. **Category** — robustness.

The active specification exposes a “nominal end” to the actor without distinguishing a fixed end from the draw for the separately approved random-horizon contract. A scorer that fills it with the realised T leaks exactly the timing information this design uses randomisation to remove. The exact two-point decision produces twice as much conditional management value when T is disclosed, with identical path accounting and horizon law. Commit the horizon separately inside the scorer, pair the registered random draw across arms, and show only its allowed ex ante contract and realised survival. Test actor-visible messages while episodes are still observationally identical. T_max remains knowable at its boundary, so retain the AM-09 endgame fixture. The independent reset calculation confirms the same-events accounting correction. Keep that reset rule.

**Evidence**

`python3 -I -B planning/review/R2-cod3-sims/13_sealed_horizon.py` printed

```text
exact two-point horizon: advertised actual stop=1.00, sealed common stop=0.50; same law, different information contracts
reset fixture: net=17.20, same-event gross minus reset=17.20, reset-suppressed replay=15.40
```

**Proposed diff**

```diff
diff --git a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -10036,1 +10036,1 @@
-| `horizon` | start gas day, nominal end, truncation rule | Optional bounded random horizon, never in the D-21 pilot (§33.4; R1 AM-09) |
+| `horizon` | start gas day, fixed end or registered public horizon support, truncation rule | For an approved bounded random horizon, the actual stop is sealed in EpisodeBinding and shared across arms under D-20. No actor artifact reveals it before termination beyond the fact that the episode is still active. The D-21 pilot stays fixed (§33.4; R1 AM-09). |
@@ -10481,1 +10481,1 @@
-| Optional random horizon | Not used by the D-21 pilot, which has fixed T. A separately approved ranked contract may use T = T_min + N with N drawn from a sealed law with bounded support [T_min, T_max] registered per member [DESIGN; MOR P01 C5]. It preregisters the target horizon law and its weights, shows before confirmation that the worst case at T_max fits the token and compute caps, and runs an endgame fixture at T_max, where the last date is knowable. Stratified horizon draws use the registered weights and the joint variance and coverage procedure. An unbounded law (for example geometric) cannot feed a ranked release (R1 AM-09). |
+| Optional random horizon | Not used by the D-21 pilot, which has fixed T. A separately approved ranked contract may use T = T_min + N with N drawn from a sealed law with bounded support [T_min, T_max] registered per member [DESIGN; MOR P01 C5]. It preregisters the target horizon law and its weights, shows before confirmation that the worst case at T_max fits the token and compute caps, and runs an endgame fixture at T_max, where the last date is knowable. In a paired seal fixture, vary the realised stop while the visible history still matches and require indistinguishable actor headers, budgets, step metadata and replay views up to legitimate survival or termination (§30.8). Stratified horizon draws use the registered weights and the joint variance and coverage procedure. An unbounded law (for example geometric) cannot feed a ranked release (R1 AM-09). |
```

### R2-cod3-stats-14 · Reject empty G boxes and report headroom diagnostics for the actual reference set

**Sections** — §33.5, §37.9 and Appendix E.12. AM-01 and AM-07.

**Confidence** — high. **Category** — correctness.

The E.12 shortcut lacks h_lo > h_hi even though the K.6 implementation checks it. In the fixture the formula prints a finite G interval for a headroom range that has no admissible value. Also, selecting the strongest eligible null does not force the lower bound from the entire feasible reference library to be nonpositive. FINAL registers both sets and includes every feasible-policy reference in the joint set. A stronger reference that is ineligible as a null can supply a positive H_lo,ref. State the diagnostic based on actual inputs. For G, apply feasibility first, and distinguish a feasible zero-headroom set from an inconsistent one. Keep the exact-certificate requirement for certified null optimality. This aligns the summary with D-21's joint projection; it keeps the sign-correct branches for valid boxes.

**Evidence**

`python3 -I -B planning/review/R2-cod3-sims/14_headroom_box.py` printed

```text
E.12 counterexample: printed enclosure (-0.2, 0.1); admissible positive headrooms=0; repaired verdict=inconsistent
strongest eligible null with a stronger non-null reference: H_lo,ref=2.0, H_hi=4.0, τ=0.50
boundary H_hi=0: positive-headroom projection empty, full feasible set can contain H*=0: True
```

**Proposed diff**

```diff
diff --git a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -10513,1 +10513,1 @@
-| Headroom τ | τ = 1 − H_lo,ref/H_hi is published when H_hi > 0 and the bracket is consistent, with its inputs. It is a diagnostic, named apart from integrity-family Kendall τ. Against the strongest eligible null H_lo,ref ≤ 0, so τ ≥ 1 there and says nothing about tightness; T3 measures tightness against its own registered reference (R1 AM-01; OPEN-GYM-14). |
+| Headroom τ | τ = 1 − H_lo,ref/H_hi is published when H_hi > 0 and the bracket is consistent, with its inputs. It is a diagnostic, named apart from integrity-family Kendall τ. When every eligible reference lower bound over n* is nonpositive, τ ≥ 1 and does not show tightness. A feasible reference outside the eligible null roster can supply a positive lower bound; T3 measures tightness against its own registered reference (R1 AM-01; OPEN-GYM-14). |
@@ -11288,1 +11288,1 @@
-| OPEN-GYM-14 | Against the strongest eligible null the headroom τ is ≥ 1 and says nothing about tightness (R1 AM-01). What registered reference and tightness floor does T3 measure against? | Lead | GATE-GYM-BOUND-01 records τ, H_lo,ref, H_hi and the attainability diagnostic per cell, with no pass or fail and no tightness claim, until T3's floor is registered before its calibration runs (§33.5) |
+| OPEN-GYM-14 | When the reference roster supplies no positive lower bound over the selected null, τ ≥ 1 and cannot establish tightness (R1 AM-01). What registered reference and tightness floor does T3 measure against? | Lead | GATE-GYM-BOUND-01 records τ, H_lo,ref, H_hi and the attainability diagnostic per cell, with no pass or fail and no tightness claim, until T3's floor is registered before its calibration runs (§33.5) |
@@ -14762,1 +14762,1 @@
-| GATE-GYM-BOUND-01 | §33 | D · bound tightness (B2 T3; D-21) | Zero- and linear-penalty information relaxations | Records [H_lo, H_hi] and the headroom diagnostic τ = 1 − H_lo,ref/H_hi per member (named apart from Kendall τ; ≥ 1 and uninformative against the strongest null, so T3 registers its own tightness floor, OPEN-GYM-14; η·H_hi ≤ H_lo,ref reported as an attainability diagnostic; R1 AM-01); translation invariance holds; never a best-known denominator. G is an interval from a joint confidence set over the paired gains, the relaxation value and every selected lower bound; the unpenalised relaxation unless dual feasibility is proved; ≥ 10⁵ auxiliary seeds with half-width ≤ 0.1·η·H_hi; ≥ 24 confirmation seeds per cell (even); unresolved headroom makes the interval conditional. H_hi is a proved upper bound over a superset of admissible policies, or a new validated upper solve after a validated tightening of that superset; every upper-bound seed is retained; relaxed solutions are audited and labelled with exactly the constraints they relax, and a relaxed payoff never establishes feasible-policy performance; an unresolved bound leaves the cell unqualified (C-13; D-21; F74, F79) | M2 | G one-sided or "undefined" |
+| GATE-GYM-BOUND-01 | §33 | D · bound tightness (B2 T3; D-21) | Zero- and linear-penalty information relaxations | Records [H_lo, H_hi] and the headroom diagnostic τ = 1 − H_lo,ref/H_hi per member (named apart from Kendall τ; ≥ 1 when no feasible reference supplies a positive lower bound over the selected null, so T3 registers its own tightness floor, OPEN-GYM-14; η·H_hi ≤ H_lo,ref reported as an attainability diagnostic; R1 AM-01); translation invariance holds; never a best-known denominator. G is an interval from a joint confidence set over the paired gains, the relaxation value and every selected lower bound; the unpenalised relaxation unless dual feasibility is proved; ≥ 10⁵ auxiliary seeds with half-width ≤ 0.1·η·H_hi; ≥ 24 confirmation seeds per cell (even); unresolved headroom makes the interval conditional. H_hi is a proved upper bound over a superset of admissible policies, or a new validated upper solve after a validated tightening of that superset; every upper-bound seed is retained; relaxed solutions are audited and labelled with exactly the constraints they relax, and a relaxed payoff never establishes feasible-policy performance; an unresolved bound leaves the cell unqualified (C-13; D-21; F74, F79) | M2 | G one-sided or "undefined" |
@@ -17729,2 +17729,2 @@
-| Constraints: H* ≥ 0, ΔV ≤ H*, gain_π ≤ H*, H* ≤ V_ub − V_null; project the joint set onto G = ΔV/H* (H* > 0) → [G_lo, G_hi], G_hi ≤ 1 | Interval G only (D-21). Box enclosure (exact for a box, conservative for the joint set), with h_lo = max(H_lo,ref, ΔV_lo) and h_hi = H_hi. It is empty, so the bracket fails, if h_hi ≤ 0, ΔV_lo > ΔV_hi or ΔV_lo > h_hi. G_lo = ΔV_lo/h_hi if ΔV_lo ≥ 0; ΔV_lo/h_lo if ΔV_lo < 0 < h_lo; unbounded below ("conditional on positive headroom") if ΔV_lo < 0 and h_lo ≤ 0. G_hi = 1 if ΔV_hi > 0 and ΔV_hi ≥ h_lo; ΔV_hi/h_lo if 0 < ΔV_hi < h_lo; ΔV_hi/h_hi if ΔV_hi ≤ 0. Unresolved H* > 0 is distinct from certified H* = 0 (R1 AM-07) | §33.5 |
-| τ = 1 − H_lo,ref/H_hi | Headroom diagnostic, when H_hi > 0 and the bracket is consistent; ≥ 1 against the strongest eligible null (R1 AM-01) | §33.5 |
+| Constraints: H* ≥ 0, ΔV ≤ H*, gain_π ≤ H*, H* ≤ V_ub − V_null; project the joint set onto G = ΔV/H* (H* > 0) → [G_lo, G_hi], G_hi ≤ 1 | Interval G only (D-21). Box enclosure (exact for a box, conservative for the joint set), with h_lo = max(H_lo,ref, ΔV_lo) and h_hi = H_hi. Reject an inconsistent box when ΔV_lo > ΔV_hi or max(0, h_lo) > h_hi. If the feasible box has h_hi = 0, the positive-headroom projection is empty and no G interval is published; an exact certificate is required to label the null optimal. G_lo = ΔV_lo/h_hi if ΔV_lo ≥ 0; ΔV_lo/h_lo if ΔV_lo < 0 < h_lo; unbounded below ("conditional on positive headroom") if ΔV_lo < 0 and h_lo ≤ 0. G_hi = 1 if ΔV_hi > 0 and ΔV_hi ≥ h_lo; ΔV_hi/h_lo if 0 < ΔV_hi < h_lo; ΔV_hi/h_hi if ΔV_hi ≤ 0. Unresolved H* > 0 is distinct from certified H* = 0 (R1 AM-07) | §33.5 |
+| τ = 1 − H_lo,ref/H_hi | Headroom diagnostic, when H_hi > 0 and the bracket is consistent; ≥ 1 when no reference lower bound over the selected null is positive (R1 AM-01) | §33.5 |
```

### R2-cod3-stats-15 · Enforce the statistics release lock in the owning section and shorten its gate copy

**Sections** — §33.6, §37.5 and §52.3 GATE-GYM-STATREV-01 / KILL-RLPIPE. PLAN_SPINE §D status and §0.8.

**Confidence** — high. **Category** — cut/merge.

§33.6 and the KILL-RLPIPE register say claims stay confined to the registered family until full calibration. The binding §D status forbids any published gym rank or G interval relying on D-21/D-24 until OPEN-GYM-STAT-1 closes, independently of model-family scoping. GATE-GYM-STATREV-01 separately requires out-of-family review and a further-family re-audit. A scoped-only reading admits materially wrong ranks inside the very same registered family. In the deliberately correlated fixture the IID gate publishes 22.008% of true-null panels even at the illustration's stringent t cutoff. That models the failure to check a real panel-level shock, rather than a calibration result for Hydrotest. Explicitly encode both release prerequisites and leave the worked example hypothetical. Make the register refer to the owning rules rather than copying the full §33.6/§34.5 decision in a single row. Part IV's M2 and rates-track rows should match FINAL D-12, which requires paired RegCo policies but has no published rank as an M2 deliverable.

**Evidence**

`python3 -I -B planning/review/R2-cod3-sims/15_uncalibrated_rank.py` printed

```text
100,000 null releases: all 12 cell votes agree, same exogenous panel in both runs; unvalidated IID gate falsely publishes 22.008%
frozen prerequisites open: blocked rank and interval G; unranked diagnostics retained
```

**Proposed diff**

```diff
diff --git a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -10564,1 +10564,1 @@
-| Error control [TARGET; D-21] | Release i ≥ 1 spends α_i = α/[i(i + 1)] (§35.9) and controls family-wise false publication across the preregistered comparison-level decisions at ≤ α_i. An auditable board ledger records every allowance over all releases, epochs and retests, summing to ≤ α; a release whose scheduled allowance is below the preregistered α_min is refused with `FPLINE-REF-613`, or a registered schedule funds a finite number of slots, each ≥ α_min, from the unspent remainder, and a fresh epoch never resets α (R1 AM-13). The conservative procedure allocates local levels, under a preregistered ledger with explicit shares for auxiliary bounds and for the gain endpoints used in G (R1 AM-07; §37.5 uses 80/10/10), across every registered confidence bound, every cell and direction test in both runs, permitted surviving subpanels and every other inferential component that affects publication, summing to ≤ α_i, then applies the full gate; another procedure needs justified joint coverage and family-wise control at the same allowance. Before confirmation, test levels are specified and coverage, false publication and power are validated on independent calibration runs under the registered null and alternatives for the complete rule: both full runs, the both-run intersection, Panel W where an ordering of four or more arms is published, qualification, neutral and reverse votes, comparator selection, and D-23 failures in auxiliary and scored runs. The release reports counts by state, the min–max paired difference among qualified cells and the validated full-gate detectable effect or power. The complete gate is not yet qualified, and until the rule is calibrated under common cell shocks and the shared exogenous run panel, claims stay confined to the registered generator family (`OPEN-GYM-STAT-1`, which also carries the R1 amendments' unvalidated power and calibration). |
+| Error control [TARGET; D-21] | Release i ≥ 1 spends α_i = α/[i(i + 1)] (§35.9) and controls family-wise false publication across the preregistered comparison-level decisions at ≤ α_i. An auditable board ledger records every allowance over all releases, epochs and retests, summing to ≤ α; a release whose scheduled allowance is below the preregistered α_min is refused with `FPLINE-REF-613`, or a registered schedule funds a finite number of slots, each ≥ α_min, from the unspent remainder, and a fresh epoch never resets α (R1 AM-13). The conservative procedure allocates local levels, under a preregistered ledger with explicit shares for auxiliary bounds and for the gain endpoints used in G (R1 AM-07; §37.5 uses 80/10/10), across every registered confidence bound, every cell and direction test in both runs, permitted surviving subpanels and every other inferential component that affects publication, summing to ≤ α_i, then applies the full gate; another procedure needs justified joint coverage and family-wise control at the same allowance. Before confirmation, test levels are specified and coverage, false publication and power are validated on independent calibration runs under the registered null and alternatives for the complete rule: both full runs, the both-run intersection, Panel W where an ordering of four or more arms is published, qualification, neutral and reverse votes, comparator selection, and D-23 failures in auxiliary and scored runs. The release reports counts by state, the min–max paired difference among qualified cells and the validated full-gate detectable effect or power. The complete gate is unqualified. Withhold all published ranks and G intervals relying on D-21/D-24 until GATE-GYM-STATREV-01 and OPEN-GYM-STAT-1 both close under §0.8 and PLAN_SPINE §D. Before closure, keep diagnostics unranked and labelled to the registered generator family. |
@@ -11065,1 +11065,1 @@
-| `TRK-RATES-01` | Rates and regulatory analyst | R; TF or neither | RATE-01, REG-01, EXPIRY-01, TEXT-01 | Economics after reset, forecast skill on rate outcomes | `N-TARIFFMAX`, `N-POS`, `N-SCRIPT` | M2 (RegCo, fitted lane) |
+| `TRK-RATES-01` | Rates and regulatory analyst | R; TF or neither | RATE-01, REG-01, EXPIRY-01, TEXT-01 | Economics after reset, forecast skill on rate outcomes | `N-TARIFFMAX`, `N-POS`, `N-SCRIPT` | M2 paired study (RegCo, fitted lane); first rank conditional on §33.6 |
@@ -11087,1 +11087,1 @@
-| **M2** | Gym world v1 "RegCo", on the fitted-physics lane with no hydraulics by design (§30.3): members seeded from perturbed SYS-GAS-1 and SYS-LIQ-1 records, contract, rate, settlement and recontracting actions, regulator and shipper personas, D-24 open balances, position-matched null arms; confirmation ensemble M ≥ 12; a fixture where a dated event changes the best cross-epoch action (D-12); a scored public forecast record whose counted outcomes have verified D-26 commitments strictly preceding both the target period's start and the earliest verifiable public disclosure of the target observation (nowcasts reported apart, never counted); reality-lane open rounds (§36.7) [TARGET]; SCN-TEXT-01; first ModelConditional orderings on `TRK-RATES-01`; at least one episode in which a policy whose earned return sits above the screen threshold is checked by the regulator persona through the same screen (B5 M2; INV-RB-02 wording, OPEN-015) | GATE-GYM-NULL-01; GATE-GYM-ENS-01; GATE-GYM-PROBE-01; GATE-GYM-AUDIT-01; GATE-GYM-TV-01; GATE-GYM-TEXT-01; GATE-CBR-02; GATE-RQ-01; GATE-DEBRIEF-01/-02 on RegCo |
+| **M2** | Gym world v1 "RegCo", on the fitted-physics lane with no hydraulics by design (§30.3): members seeded from perturbed SYS-GAS-1 and SYS-LIQ-1 records, contract, rate, settlement and recontracting actions, regulator and shipper personas, D-24 open balances, position-matched null arms; confirmation ensemble M ≥ 12; a fixture where a dated event changes the best cross-epoch action (D-12); a scored public forecast record whose counted outcomes have verified D-26 commitments strictly preceding both the target period's start and the earliest verifiable public disclosure of the target observation (nowcasts reported apart, never counted); reality-lane open rounds (§36.7) [TARGET]; SCN-TEXT-01; paired `TRK-RATES-01` study with unranked diagnostics; publication conditional on §33.6; at least one episode in which a policy whose earned return sits above the screen threshold is checked by the regulator persona through the same screen (B5 M2; INV-RB-02 wording, OPEN-015) | GATE-GYM-NULL-01; GATE-GYM-ENS-01; GATE-GYM-PROBE-01; GATE-GYM-AUDIT-01; GATE-GYM-TV-01; GATE-GYM-TEXT-01; GATE-CBR-02; GATE-RQ-01; GATE-DEBRIEF-01/-02 on RegCo |
@@ -11192,1 +11192,2 @@
-**What may be published** (to the private release channel, the `OPEN-LEADERBOARD` default).
+**Illustrative release wording** for a private channel after both statistical prerequisites and every dependent gate
+have passed (§0.8, §33.6).
@@ -14758,1 +14759,1 @@
-| GATE-GYM-STATREV-01 | §33, §34 | R · out-of-family review of D-21 and D-24 (PLAN_SPINE B7 status: frozen, not converged) | A statistician-style review by a model family other than that of the reviewed text's last author, with simulated counterexample searches for each proposed fix; its exact fixes re-audited by a further family before adoption | Every critical or high finding is either fixed by an adopted, re-audited amendment or carried as a named OPEN that states its effect on publication; the record cites both audits | M2, recorded before BD-202 freezes the release rule. Round 1 (Gemini review, Codex re-audit, Claude third audit) adopted R1 AM-01 to AM-14 (planning/PLAN_SPINE_D_R1_STATS.md); D-21 and D-24 stay frozen, not converged, and a further full round by a fresh family pairing on the amended text is still required before M2 | ✖ No published rank or G interval at M2; claims stay inside the registered generator family |
+| GATE-GYM-STATREV-01 | §33, §34 | R · out-of-family review of D-21 and D-24 (PLAN_SPINE B7 status: frozen, not converged) | A statistician-style review by a model family other than that of the reviewed text's last author, with simulated counterexample searches for each proposed fix; its exact fixes re-audited by a further family before adoption | Every critical or high finding is either fixed by an adopted, re-audited amendment or carried as a named OPEN that states its effect on publication; the record cites both audits | M2, recorded before BD-202 freezes the release rule. Round 1 (Gemini review, Codex re-audit, Claude third audit) adopted R1 AM-01 to AM-14 (planning/PLAN_SPINE_D_R1_STATS.md); D-21 and D-24 stay frozen, not converged, and a further full round by a fresh family pairing on the amended text is still required before M2 | ✖ Withhold published ranks and G intervals relying on D-21/D-24 until both this review and OPEN-GYM-STAT-1 close; retain unranked diagnostics |
@@ -14765,1 +14766,1 @@
-| KILL-RLPIPE [KILL-RLREF] | §34 | R · complex policies earn a rank (D-21) | Confirmation cells, common seeds | Release test frozen first (arms, then the seed commitment). A cell is unqualified if H_hi is unproved or not positive, the bracket fails, or an auxiliary half-width exceeds 0.1·η·H_hi at η = 0.05 (a mask locked for η = 0.05, separate from any other η); unresolved headroom affects G only, and η·H_hi ≤ H_lo,ref is reported, not required. Every auxiliary episode is audited under D-23, and the qualification mask is locked before the run (v6 F68). The D-23 filter covers exactly the feasible-policy means and lower bounds (H_lo,ref, H_lo), candidate outcomes and gains in G, null and reference selection, and W; H_hi follows GATE-GYM-BOUND-01 (F74). A cell votes for a when the one-sided LCB of V_a − V_b ≥ η·H_hi, η = 0.05, against the same strongest eligible null used in the gains and both headroom bounds. D-21 rule 3, the pairwise both-run cell-intersection rule (v6 F66; B7 F75): forward votes in both full runs on ≥ 80% of the cells locked qualified for η = 0.05 (≥ 8 cells) and on ≥ 80% of all prespecified cells, zero reverse votes in either run; neutral and unqualified cells do not pass; no minimum panel size and no Panel W. Any recorded D-23 violation, meaning one verified by the registered sealed adjudication, in the candidate's feasible-policy evidence (auxiliary episodes and both scored runs, unqualified cells included) fails KILL-RLPIPE for that arm at once and blocks its G and rank, and an unresolved alert withholds the test without making any policy ineligible (R1 AM-02); its failed cell stays in the all-cell diagnostic denominator, and no directional fraction overrides it (v6 F62, F77); no seed is dropped; αᵢ = α/[i(i+1)] from the lifetime board ledger, with refusal 613 below α_min (R1 AM-13). Until the full rule is calibrated under common cell shocks and the shared exogenous run panel, claims stay within the registered generator family (OPEN-GYM-STAT-1). Panel W (≥ 0.6 across members; ≥ 0.9 within each qualified cell, over exactly the published arms) applies only to a published ordering of ≥ 4 arms and to the T1 falsifier, and every pair implied by a published total order must pass the pairwise rule (B7 F72) (C-11; D-21) | First ranking of each track; M6 | ✖ Task moved to an annex, unranked |
+| KILL-RLPIPE [KILL-RLREF] | §34.5 | R · complex policies earn a rank (D-21) | The frozen D-21 comparison against the release's selected null at η = 0.05 | Apply §33.6 rules 1–3 and the §34.5 conduct table. Require at least eight forward cells and ≥80% of both locked qualified and all prespecified cells on the intersection of both full runs, with zero reverse votes. A verified candidate violation fails; unresolved dependent evidence withholds. Use the α allowance and both statistical release prerequisites in §33.6. | First ranking of each track; M6 | ✖ Task moved to an annex, unranked |
@@ -18633,3 +18634,2 @@
-auxiliary evidence removes that pass (R1 AM-01). A passing row would still publish only after the complete gate is
-validated for coverage, false publication and power under common cell shocks and the shared exogenous panel
-(`OPEN-GYM-STAT-1`), and after GATE-GYM-PROBE-01, KILL-GYM-HACK, the seal gate, the D-24 three-rate sign check and the
+auxiliary evidence removes that pass (R1 AM-01). A passing row would still publish only after GATE-GYM-STATREV-01
+and OPEN-GYM-STAT-1 close, and after GATE-GYM-PROBE-01, KILL-GYM-HACK, the seal gate, the D-24 three-rate sign check and the
```

### R2-cod3-stats-16 · Put the random post-continuation state inside the conditional value expectation

**Sections** — §33.4 and Appendices E.12 and K.5. AM-03 and AM-09 under D-24.

**Confidence** — high. **Category** — correctness.

The displayed V_T(s_T) averages booked continuation cash but leaves R(s_U) outside the expectation. s_U depends on the same future draws. The resulting hybrid can still be unbiased across correctly independently sampled continuations, yet it is a different estimator and can produce a different ordering or confidence width than the conditional value used for ranked scoring. Average booked cash and residual jointly, with the fixed continuation on each simulated successor history. Define the E.12 identity as a path value, and define the arm estimand as its expectation. For K.5, independent finite-horizon renewal recursion reproduces the tariff and truncated/binding values. It gives +$29.24M at 100 years, versus +$29.25M in the pinned Monte Carlo. State which value the delayed-contract fixture checks and give an omitted-tail bound if it represents a longer objective. K.5's U marks the end of the continuation, T the management horizon. The exact annual recurrence and the sampled table are reproducible together because they use the same finite renewal law.

**Evidence**

`python3 -I -B planning/review/R2-cod3-sims/16_terminal_expectation.py` printed

```text
same state at T: one unintegrated residual draw gives A−B in [-22.5, 31.5]; conditional continuation yields +4.50
expectation of full booked-plus-residual path: V_A=11.00, V_B=6.50
```

**Proposed diff**

```diff
diff --git a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -10471,1 +10471,1 @@
-  V_T(s_T) = E_ξ[ Σ_{u ∈ (T, U]} γ(u − T) · CF^own_u(π_cont | s_T, ξ) ] + γ(K) · R(s_U),  U = T + K
+  V_T(s_T) = E_ξ[ Σ_{u ∈ (T, U]} γ(u − T) · CF^own_u(π_cont | s_T, ξ) + γ(K) · R(s_U(s_T, ξ)) | s_T ],  U = T + K
@@ -17725,1 +17725,1 @@
-| V_x = Σ_{t≤U} γ(t)CF_t^own + γ(U)·Res(state_U), U = T + K | D-40 owner value; booked cash through T and in (T, U] counted once; Res values only effects absent from booked cash; regulatory-reset term under the sealed RegHazard law (D-24) | §33.4 |
+| V_x = E[Σ_{t≤U} γ(t)CF_t^own(x) + γ(U)·Res(state_U(x))], U = T + K | D-40 expected owner value; book cash through T and in (T, U] once on each continuation path, with unbooked effects valued conditional on that path's post-U state. Apply the sealed RegHazard law (D-24). | §33.4 |
@@ -18569,7 +18569,7 @@
-**In the gym [DESIGN; D-24 as amended by R1 AM-03].** When an episode ends at U = 3 years, as in §37.5, the capacity
-that X frees after year 3 is valued under the same sealed renewal, market and credit law as Y's contracted years, so
-neither bid is credited asymmetrically. GATE-GYM-TV-01's delayed-contract fixture uses these bids: under the
-illustrative renewal law of `planning/review/R1-stats-integration-sims/k5_rofr_post_u.py` (a 5-year contract at $0.40
-signed with probability 0.95 in each vacant year), X − Y is +$29.25M on that symmetric basis, +$11.49M if cash is
-truncated at U and −$97.70M if only binding post-U contracts are valued [HYP, illustrative law]. The tariff figures
-above are unchanged.
+**In the gym [DESIGN; D-24 as amended by R1 AM-03].** Take T = 1 and U = T + K = 3 years as in §37.5.
+The same sealed renewal, market and credit law values X's free post-U capacity and Y's binding years. In this
+delayed-contract fixture, each vacant year can start a five-year contract at $0.40 with probability 0.95.
+Over the finite 100-year fixture the symmetric exact expected X − Y is +$29.24M, versus the pinned Monte Carlo
+estimate of +$29.25M; truncation at U gives +$11.49M and valuing only binding post-U contracts gives −$97.70M.
+The tariff bid figures above use their own term and convention. [HYP; illustrative fixture;
+`planning/review/R2-cod3-sims/check_worked_examples.py`]
```

### R2-cod3-stats-17 · Give missing T1 evidence precedence over the kill classification

**Sections** — §34.4 and §52.3 KILL-GYM-MEANING. RE-OPEN D-21, AM-05 missingness precedence only.

**Confidence** — high. **Category** — correctness.

AM-05 improves the complete-data Boolean and removes the across-member averaging defect. The amended kill predicate tests “either” full run and every within-member W without requiring both across-member values to exist first. Thus a low run-1 value, undefined run-2 value and complete stable reseeds meet the literal kill predicate and the named missingness case. Both decisions withhold publication, but a kill also labels the family and can force redesign or leave only the reality lane. Validate the W inputs before dispatching to either branch. This retains the fixed T1 roster and thresholds and the verified complete-data cases. Clarify the AM-05 clause in the amendment overlay and mirror its gate.

**Evidence**

`python3 -I -B planning/review/R2-cod3-sims/17_t1_missing_w.py` printed

```text
pass/kill/missing/unstable fixtures: literal kill=[False, True, True, False], valid-first disposition=['pass', 'kill', 'unqualified', 'unqualified']
```

**Proposed diff**

```diff
diff --git a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -10694,2 +10694,2 @@
-| Test T1 (first run in M1, before any ranked task) | A 3-node gas system with an LP commercial layer; M = 12 members (2 fidelity × 3 regulator × 2 approver); 8 arms (a null, an LP planner, 3 scripted, 3 LLM); 20 paired seeds. Budget ≤ 2 agent-weeks and ≤ 0.5 Gtok [TARGET; B2 T1]. It is a fixed toy: its full registered roster and member set are used, Panel W applies to this fixed panel, and no release qualification mask can remove T1 observations. B2's T1 design and total budget stay separate from the D-21 confirmation budget (D-21, D-22). The toy passes only with valid W values, across-member W ≥ 0.6 in both runs and full-reseed W ≥ 0.9 in every member; any other result that is not a kill, including a missing or undefined W or full-reseed W < 0.9 in any member, is invalid or inadequate toy stability and leaves the task family unqualified (R1 AM-05). |
-| Kill | If Kendall's W across members is below 0.6 in either full run together with full-reseed W of at least 0.9 in every member of the T1 panel, under every scoring rule of §33.7 and with the frozen tie and missingness rules of §33.6, `KILL-GYM-MEANING` fires: no ranks are published for that task family. The family is labelled "model-conditional study only", and the ensemble is redesigned [DESIGN; TARGET; B2 F1]. The test re-runs on every family at every release. |
+| Test T1 (first run in M1, before any ranked task) | A 3-node gas system with an LP commercial layer; M = 12 members (2 fidelity × 3 regulator × 2 approver); 8 arms (a null, an LP planner, 3 scripted, 3 LLM); 20 paired seeds. Budget ≤ 2 agent-weeks and ≤ 0.5 Gtok [TARGET; B2 T1]. It is a fixed toy: its full registered roster and member set are used, Panel W applies to this fixed panel, and no release qualification mask can remove T1 observations. B2's T1 design and total budget stay separate from the D-21 confirmation budget (D-21, D-22). First require valid W for each full run and every full-reseed member, and full-reseed W ≥ 0.9 in every member. Missingness, an undefined W or inadequate reseeds leaves the family unqualified. Otherwise the toy passes when both across-member W values are ≥ 0.6 (R1 AM-05). |
+| Kill | After the validity and full-reseed checks pass, if Kendall's W across members is below 0.6 in either full run under the registered T1 scoring, tie and missingness rules, `KILL-GYM-MEANING` fires: no ranks are published for that task family. The family is labelled "model-conditional study only", and the ensemble is redesigned [DESIGN; TARGET; B2 F1]. The test re-runs on every family at every release. |
@@ -14764,1 +14764,1 @@
-| KILL-GYM-MEANING | §34 | R · ensemble meaning (B2 T1) | 3-node toy; M = 12 members; 8 arms; 20 paired seeds; ≤ 0.5 Gtok | Pass only if across-member W in each full run and full-reseed W in each member are valid, with across-member W ≥ 0.6 in both runs and full-reseed W ≥ 0.9 in every member. Kill if across-member W < 0.6 in either run while full-reseed W ≥ 0.9 in every member. Any other result (a missing or undefined W, or full-reseed W < 0.9 in any member) leaves the task family unqualified (D-21; R1 AM-05) | M1; every release | ✖ Kill: "Model-conditional study only"; if it fires everywhere, the reality lane is the only scored output. Unqualified: no ranks for the family |
+| KILL-GYM-MEANING | §34 | R · ensemble meaning (B2 T1) | 3-node toy; M = 12 members; 8 arms; 20 paired seeds; ≤ 0.5 Gtok | Validate both across-member W values and all full-reseed W values first. A missing or undefined value or any full-reseed W < 0.9 leaves the family unqualified. On valid stable inputs pass if both across-member W ≥ 0.6, and kill if either is < 0.6 (D-21; R1 AM-05) | M1; every release | ✖ Kill: "Model-conditional study only"; if it fires everywhere, the reality lane is the only scored output. Unqualified: no ranks for the family |
```
