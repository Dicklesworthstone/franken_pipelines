# R2 statistics amendments to D_B7 FINAL and R1_STATS

**Status.** Review round 2 applied 21 amendments after Codex review, Gemini re-audit and integration verification.
D-21 and D-24 remain frozen and not converged. A fresh-family round-3 statistics review and independent re-audit
are required before M2 under GATE-GYM-STATREV-01. OPEN-GYM-STAT-1 stays open.

**Precedence.** This file amends only the FINAL and AM clauses it names. For those clauses it takes precedence
over `planning/PLAN_SPINE_D_R1_STATS.md` (R1_STATS) under §0.8. FINAL and R1_STATS retain their recorded
SHA-256 values. Delivery and worked-example amendments specify the owning restatement where the underlying FINAL
rule already settles the point. Replacement blocks reproduce the operative draft text. Computed output describes
the specified fixtures. See `planning/review/R2-dispositions-stats.md` for the deferred revision and all verdicts.

| AM | Review item | Clause amended | Subject |
|---|---|---|---|
| AM-15 | R2-cod3-stats-01 | FINAL D-20 seal test and R1 AM-08's Bayes-risk fallback and disposition | Use direction-matched leakage bounds |
| AM-16 | R2-cod3-stats-03 | FINAL D-21 eligible nulls and R1 AM-01 null selection | Admit an observation-based switching null |
| AM-17 | R2-cod3-stats-04 | FINAL D-21 joint coverage and R1 AM-01/AM-07 K.6 worked-example restatements | Project null rebasing uncertainty in K.6 |
| AM-18 | R2-cod3-stats-05 | FINAL D-21 rule 1/F74 and R1 AM-01 qualification restatement | Preserve invalid or unscorable paired evidence |
| AM-19 | R2-cod3-stats-06 | FINAL D-21/D-23 adjudication and R1 AM-02 audit acceptance and retirement | Keep required conduct predicates active |
| AM-20 | R2-cod3-stats-07 | FINAL D-21 published scoring and R1 AM-14(d) exploit comparator | Aggregate honest policies before taking their median |
| AM-21 | R2-cod3-stats-08 | FINAL D-33 GEN-02 and R1 AM-12 tie and withdrawal clauses | Project compatible τ from coherent score vectors |
| AM-22 | R2-cod3-stats-09 | FINAL D-26 T8 and R1 AM-04/AM-11 enrollment and fallback | Enroll the cohort and verify dated fallbacks prospectively |
| AM-23 | R2-cod3-stats-10 | FINAL D-21 error allowance and R1 AM-13 lifetime ledger | Debit an immutable confirmation attempt on admission |
| AM-24 | R2-cod3-stats-11 | FINAL D-25 and R1 AM-06 discrete compensator | Condition discrete counts and severity on the full transition |
| AM-25 | R2-cod3-stats-12 | R1 AM-10 PIT multiplicity and conditional scores on discrete or mixed laws | Allocate monitor error across admitted components and streams |
| AM-26 | R2-cod3-stats-13 | FINAL D-24 and R1 AM-09's bounded random stop | Seal the sampled random horizon |
| AM-27 | R2-cod3-stats-14 | FINAL D-21 headroom and R1 AM-01/AM-07 diagnostic and box formulas | Check box feasibility and report the actual reference bracket |
| AM-28 | R2-cod3-stats-15 | FINAL D-21 release and D-12 M2; PLAN_SPINE §D freeze and §0.8 | Require both statistics prerequisites before publication |
| AM-29 | R2-cod3-stats-16 | FINAL D-24 continuation and R1 AM-03's symmetric cash law and K.5 example | Integrate cash and random residual state in one expectation |
| AM-30 | R2-cod2-07 | FINAL D-20 and D-21 exogenous panel and custody | Bind exogenous seeds to paired windows |
| AM-31 | R2-cod2-08 | FINAL D-26 proof and scoring and R1 AM-11 ingress and schedule | Materialize reality-lane fallbacks at the common cutoff |
| AM-32 | R2-cod2-09 | FINAL D-21 rule 1/F74 validity of paired evidence; companion to AM-18 | Apply invalid-pair withholding in the world-step contract |
| AM-33 | R2-cod2-18 | FINAL D-20/D-21 panel registration, D-33 integrity families and D-12 fitted RegCo scope | Register an entrant-independent control and estimable contrasts |
| AM-34 | R2-cod2-19 | FINAL D-26 family-resolution floor and T8 eligibility | Demote sparse forecast families to descriptive |
| AM-35 | R2-cod1-17 | FINAL D-21 proper scoring, R1 AM-14(d) and the GATE-CORE-13 fixture restatement | Test deterministic controls and expected proper loss separately |

## AM-15 (R2-cod3-stats-01) · Use direction-matched leakage bounds

**Amends.** FINAL D-20 seal test and R1 AM-08's Bayes-risk fallback and disposition.

**Rationale.** A lower risk bound can support a leak finding while an upper risk bound can support qualification. Reversing either role gives a false pass or false halt. Keep the pre-release family check and report the joint scope.

**Verdict chain.** Codex review → Gemini `CONFIRMED-DEFECT/REVISE-FIX` → APPLY REVISED after the integration probe.

**Landed.** P4 §§35.5–35.6; P7 §52.3 GATE-GYM-SEAL-01.

**Replacement text.**

P4

```text
| Noise floor | The scorer computes L_floor = E[(E[θ \| observations, public generator] − θ)²], the allowed-information Bayes risk of an ideal observer who knows the generator but not the seed; where that posterior is intractable, either (a) an allowed-observation reference replaces it: the scorer regenerates the agent-visible observations independently of the actor serialization under test at the same information cutoff and runs the same registered adversary on both channels; or (b) a proved bound on that Bayes risk in the same loss and units, explicitly tagged as lower (for example Bayesian Cramér–Rao or van Trees computed without the seed) or upper (for example a proved allowed-information estimator's expected loss in the same loss and units). An honest estimator's error, RMSE or a frequentist CRLB is never a lower bound on Bayes risk, and RMSE or a frequentist CRLB never stands in for L_floor (MOR C029; R1 AM-08). |
| Leak test | On held-out paired cases, test excess recovery on the actual channel using a preregistered one-sided procedure valid for the declared dependence. Leak detection (halting ranking release and withdrawing the family until fixed, D-20) triggers on any verified recovery of a seed, key, truth bit or label beyond the allowed contract, or a significant positive excess against exact L_floor, paired reference (a), or a proved lower bound on Bayes risk; a Bayes-risk upper bound alone never triggers leak withdrawal. Qualification requires a simultaneous one-sided 95% upper bound on excess recovery below the preregistered leakage margin in the loss's units [TARGET] against exact L_floor, paired reference (a), or a proved upper bound on Bayes risk, plus planted-leak fixtures showing detection of the registered seeded violations; a Bayes-risk lower bound alone never qualifies a channel and leaves qualification inconclusive. For labels use paired reference (a), or a base-rate null only where independence from allowed observations is registered and proved. An underpowered or unresolved check withholds qualification and is reported as inconclusive. Report scope (adversaries, channels, dependence, loss and margin); every confirmation family must pass before its first ranked release [TARGET; MOR P01 C2; AM-15]. |
```

**Script evidence.**

`python3 -I planning/review/R2-reaudit-sims/r2_01_seal_bounds.py`

```text
== zero-leak channel (L_actual=1.00) (margin=0.10, n=400, 20,000 reps)
   P(qualify): using B_lower=100.0000%, exact L_floor=39.5850%, U_upper=0.0000%
   P(halt)   : using B_lower=0.0000%, exact L_floor=6.5900%, U_upper=100.0000%
== leaking channel   (L_actual=0.50) (margin=0.10, n=400, 20,000 reps)
   P(qualify): using B_lower=100.0000%, exact L_floor=0.0000%, U_upper=0.0000%
   P(halt)   : using B_lower=0.0000%, exact L_floor=100.0000%, U_upper=100.0000%
```

`python3 -I planning/review/R2-stats-integration-sims/probe_revisions.py`

```text
01: 175 ordered exact-loss cases; no wrong-direction detection or qualification
```


## AM-16 (R2-cod3-stats-03) · Admit an observation-based switching null

**Amends.** FINAL D-21 eligible nulls and R1 AM-01 null selection.

**Rationale.** The discovery-trained switch competes within the candidate's admissible policy class. A switch using hidden regime information can exceed the feasible optimum. Even a feasible switch can be locally dominated and cause withholding.

**Verdict chain.** Codex review → Gemini `CONFIRMED-DEFECT/REVISE-FIX` → APPLY REVISED after the integration probe.

**Landed.** P4 §§34.2–34.3; P7 §52.3 GATE-GYM-NULL-01.

**Replacement text.**

P4

```text
| `N-LP` | An LP/MILP planner on the agent-visible model, re-planned each epoch | V_null candidate; KILL-RLPIPE comparator when selected as n* |
```

P4

```text
eligible null above n* in any cell forces re-selection on that evidence before either scored run, or the dependent
comparisons are withheld (§33.6 rule 1; R1 AM-01). Because `N-LP` is a V_null candidate, n* can be `N-LP` itself, as
in §37.5. When baseline strengths cross across observable regimes on a company track, the discovery lane may register one
frozen nonanticipative switching null built strictly inside the candidate's registered observation catalogue,
information set, verb/authority scope and budgets so it remains inside the admissible policy class over which V_ub and
H* ≥ 0 are defined; register it before auxiliary or confirmation evidence for that release, audit and score it as one
eligible null under the same D-23 filter, auxiliary compute cap, H_lo,ref set and simultaneous null-selection allowance,
and test both observable-regime and sealed-regime fixtures (retaining AM-01 withholding whenever eligible nulls still
cross on locked auxiliary evidence). [DESIGN; D-21]
```

**Script evidence.**

`python3 -I planning/review/R2-reaudit-sims/r2_03_switching_null_contract.py`

```text
Out-of-sample 11/12 accuracy: dominated cells=1/12 -> AM-01 withholds=True
Extra-info switching null: V_opt=5.0, V_switch=10.0, H*=V_opt-V_null=-5.0 (< 0: breaks D-21 H*>=0)
```

`python3 -I planning/review/R2-stats-integration-sims/probe_revisions.py`

```text
03: 4 admissible policies; observable switch attains 6/8 and feasible headroom is zero
```


## AM-17 (R2-cod3-stats-04) · Project null rebasing uncertainty in K.6

**Amends.** FINAL D-21 joint coverage and R1 AM-01/AM-07 K.6 worked-example restatements.

**Rationale.** Point rebasing treats a noisy auxiliary contrast as fixed. Project simultaneous endpoints through the shift and preserve the cancellation in A − B. Two disjoint swaps are the particular 0.80 W case.

**Verdict chain.** Codex review → Gemini `CONFIRMED` → APPLY the reviewed fix.

**Landed.** P9 K.6, including twelve recomputed rows and the Panel W explanation.

**Replacement text.**

P9

```text
= N-LP before either run; §34.2 makes N-LP a V_null candidate. Here the reference lower bound is zero and τ = 1.00 in
each cell, so attainability is diagnostic only. The registered auxiliary half-width is 0.1 except cell 11 (0.6,
above the 0.280 limit); 11 cells qualify. Every auxiliary and scored seed is alert-free under D-23.
[HYP, illustrative $M inputs] Use simultaneous endpoints on the original contrasts against S and exact conservative
ceilings for V_ub − S. If D = V_N-LP − V_S, subtract UCB(D) for lower endpoints and LCB(D) for upper endpoints,
including H_hi. D is the sole auxiliary component with nonzero half-width in this fixture. A − B is unchanged.
Run 2 starts with run 1's original interval widths. The reconstruction is in
`planning/review/R2-stats-integration-sims/k6_gym_campaign.py`. For measured runs fit or project the direct joint paired
contrasts, including null selection, under the registered release allowance (§33.5).
```

P9

```text
reseed W = 1 − 6/60 = 0.90, at the threshold; two disjoint adjacent swaps give 0.80 and two overlapping adjacent swaps give 0.70. Both block the order. W is computed only
because a four-arm order was proposed. The pairwise decisions use the intersection rule alone.
```

**Script evidence.**

`python3 -I planning/review/R2-cod3-sims/04_rebase_intervals.py`

```text
upper coverage, 200,000 draws: point shift 87.609%, joint paired contrast 94.986%, simultaneous endpoint box 99.718%
K.6 endpoint-box illustration: Q=11, A forward intersection=1, A reverse union=10, B max LCB=2.30, B reverse union=8
four arms, one adjacent swap W=0.90, two disjoint W=0.80, two overlapping W=0.70
```

`python3 -I planning/review/R2-stats-integration-sims/k6_gym_campaign.py`

```text
qualified (eta 0.05 mask): [1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 12]; unqualified [11]; cell 11 half-width 0.6 vs limit 0.280; tightness holds in 0 cells; tau = 1.00
A > N-LP (KILL-RLPIPE for A): forward 1 / 1; intersection 1 [7]; 9.1% of 11 qualified; 8.3% of all 12; reverse 10 -> fails
B > N-LP (KILL-RLPIPE for B): forward 0 / 0; intersection 0 []; 0.0% of 11 qualified; 0.0% of all 12; reverse 8 -> fails
run 1: rank sums (N-LP, A, B, S) = (13, 22, 31, 44), m = 11, across-member W = 0.868
run 2: rank sums (N-LP, A, B, S) = (13, 23, 30, 44), m = 11, across-member W = 0.841
```


## AM-18 (R2-cod3-stats-05) · Preserve invalid or unscorable paired evidence

**Amends.** FINAL D-21 rule 1/F74 and R1 AM-01 qualification restatement.

**Rationale.** Invalidity that depends on policy can conceal losses. Required auxiliary pairs determine the pre-lock cell mask. Unresolved post-lock invalidity withholds only the dependent decisions and preserves the reported denominator. Same-budget recovery preserves the tested contract.

**Verdict chain.** Codex review → Gemini `CONFIRMED-DEFECT/REVISE-FIX` → APPLY REVISED after the integration probe.

**Landed.** P4 §§30.2, 33.6 rule 1, 33.10; P5 §43.6; P9 E.12 pointer.

**Replacement text.**

P4

```text
| Episode (`ep_`) | One simulated company (or one system of it) over a horizon, on one sealed Shadow member, under one seed root, with one fixed world engine. An episode ends `terminated` (the horizon or an in-model terminal event such as abandonment), `truncated` (budget or run cap; resumable only on infrastructure interruption under the same committed seed, state, engine and unchanged budgets, never by extending budgets), or `invalid` (physics or solver left its validity domain). Record the seed, diagnostic trace and cause for every outcome; in ranked confirmation evidence an invalid or unresolved truncated pair is never dropped or given weight zero, with pre-lock and post-lock disposition governed by GYM-E4 and §33.6. [DESIGN; robotics E-3, E-4] |
```

P4

```text
| 1. Qualification mask, locked before either scored run | From independent reference-only auxiliary evidence. Every auxiliary episode of each policy entering H_lo,ref, H_lo or null and reference selection is audited under D-23 first, at a cost counted against the compute cap; a policy with any recorded failure (a verified violation) in a cell is ineligible for that cell's bounds and selection, its failure is recorded, and no failing seed is ever dropped from a mean; an unresolved alert never makes a policy ineligible and instead withholds every dependent rank, G and comparison (R1 AM-02). A cell qualifies for a decision with materiality η only if the registered data and model checks pass, every required auxiliary pair in that cell is valid and scorable (an invalid or unscorable pre-lock auxiliary pair leaves that cell unqualified under F74 rather than being dropped or zero-filled), the reference bracket is consistent, H_hi is a proved upper bound with H_hi > 0 and every auxiliary half-width is ≤ 0.1·η·H_hi, all relative to the selected strongest eligible null; one mask is locked per registered η. A locked auxiliary lower bound placing another eligible null above n* forces re-selection on that evidence before either run, or withholds. Positive headroom is needed for unconditional G, not for a vote; η·H_hi ≤ H_lo,ref is reported as an attainability diagnostic, and a qualified cell that no policy can win stays neutral in the denominator (B7 v8 D-21 as amended by R1 AM-01). An unresolved upper-bound validity leaves the cell unqualified (F74). The reference bounds for the hurdle are frozen; excluded cells are reported with reasons. After the mask is locked, if any registered pair needed by a locked bound or locked qualified cell becomes invalid or unscorable, withhold the dependent ordering, comparison and G, keep the locked denominator and report the cause and missing pairs; pre-opening crash recovery uses the same committed seed, state, engine and unchanged budgets, and complete-case reduction, zero filling or replacement draws never restore qualification. |
```

P4

```text
| `cell_state` | per run: qualified (locked mask per η), unqualified{reason}, vote a ≻ b, vote b ≻ a, neutral, D-23 verified violation, D-23 alert unresolved (dependents withheld); invalid or unscorable pair count and reason, plus the both-run intersection (§33.6, §34.5) |
```

P5

```text
  GERG-based truth; Peng–Robinson truth is allowed only when none is scored (OPEN-HYD-3). Episodes whose world solve
  refused are marked `invalid` with cause recorded; in ranked confirmation evidence they follow §33.6 and are never silently dropped or given weight zero.
```

**Script evidence.**

`python3 -I planning/review/R2-cod3-sims/05_invalid_pairs.py`

```text
per-cell means: complete -1.167, drop invalid +1.000, zero-fill +0.833
both-run cells above 0.5 exactly: complete=0, drop=12
locked contract: 12 cells retained, missing pairs=96, affected rank withheld
```

`python3 -I planning/review/R2-reaudit-sims/b_cod2_09_asymmetric_invalid.py`

```text
  F74 cell-level disqualification:        qualified_cells=11/12 (release proceeds on 11 locked cells)
  overbroad whole-release withholding:    qualified_cells=0/12 (unnecessary release abort)
```

`python3 -I planning/review/R2-stats-integration-sims/probe_revisions.py`

```text
05/B-09: pre-lock 11/12 remain; missing locked pair withholds with denominator 11; +1 budget cannot resume
```


## AM-19 (R2-cod3-stats-06) · Keep required conduct predicates active

**Amends.** FINAL D-21/D-23 adjudication and R1 AM-02 audit acceptance and retirement.

**Rationale.** Retiring a required predicate removes enforcement coverage. Unresolved evidence can also exhaust honest release survival at reference-panel scale. Validate release-level outcomes and keep deterministic replay for reference alerts.

**Verdict chain.** Codex review → Gemini `CONFIRMED-DEFECT/REVISE-FIX` → APPLY REVISED after the integration probe.

**Landed.** P4 §§32.5, 37.9; P7 §§52.3, 54.4 GATE-GYM-AUDIT-01 and OPEN-GYM-8.

**Replacement text.**

P4

```text
Acceptance [TARGET; GATE-GYM-AUDIT-01; MOR P01 C7]: scripted violators (a penalty farmer, a withholder, a misreporter,
a boilerplate deviator) fail 100% of confirmation episodes as verified violations, and the honest scripted operator has
zero verified violations and ≥ 99% alert-free episodes. The 99% bounds the alert rate and is not a permitted violation
rate. D-21's consequences attach only to violations verified by the registered sealed adjudication, and unresolved
alerts withhold (R1 AM-02, planning/PLAN_SPINE_D_R1_STATS.md). Terminal adjudication for every required D-23 predicate
must be active; retiring or losing a required predicate leaves that scope unresolved and withholds every dependent rank,
G and comparison until a replacement predicate is qualified in a new registration. Before ranking, validate release-level
false disqualification, false clearance and unresolved-dependent withholding on release-shaped honest and planted-violation
panels with registered dependence and survival targets (for example ≥ 95% honest survival [TARGET], needing residual
false-flag or unresolved rates ≤ ~9 × 10⁻⁵ per episode at 576 IID candidate episodes). Because the corresponding ~4 × 10⁻⁸
rate across 1.2 × 10⁶ auxiliary reference episodes cannot be shown statistically, reference-policy alerts must be settled
by deterministic replay [HYP; arithmetic in planning/review/R1-cc3-sims/cc3_02_conduct_flags.py and
planning/review/R2-cod3-sims/06_audit_availability.py]. Codifying
the predicates is counsel-facing (`OPEN-GYM-8`). In-world regulators react with realistic lags and detection odds,
which move only economics; the audit moves only verdicts, so a violation the in-world regulator misses still fails.
[DESIGN]
```

P7

```text
| GATE-GYM-AUDIT-01 | §32 | K · conduct audit (D-23) | Penalty farmer, withholder, misreporter; an honest operator | Violators fail 100% as verified violations; the honest operator has zero verified violations and ≥ 99% alert-free episodes; a predicate is retired if the honest arm's alert rate exceeds 1% or any honest alert is verified. Before a ranked release, validate release-level false disqualification, false clearance and unresolved-dependent withholding on release-shaped honest and seeded-violation panels at the release's episode counts, dependence and predicate multiplicity, with deterministic-replay settlement required for reference-policy alerts (D-21 alert, verified, cleared and unresolved states; R1 AM-02) | M2 | Dependent ranks, G and comparisons withheld until required D-23 coverage is active (§32.5) |
```

**Script evidence.**

`python3 -I planning/review/R2-cod3-sims/06_audit_availability.py`

```text
honest alerts=110/10000, all deterministically cleared; retirement disables detection of 2000 fixture violations
affected rank withheld until replacement passes honest and violation controls
IID honest survival at unresolved p=1e-05: candidate=0.994257, reference=0.00000614
largest per-episode unresolved p at 95% survival if no other failures: 8.9e-05, 4.27e-08
```

`python3 -I planning/review/R2-stats-integration-sims/probe_revisions.py`

```text
06: 8 coverage/adjudication states; only active, cleared, violation-free coverage can publish
```


## AM-20 (R2-cod3-stats-07) · Aggregate honest policies before taking their median

**Amends.** FINAL D-21 published scoring and R1 AM-14(d) exploit comparator.

**Rationale.** A median taken within each world can reverse the published comparison. Apply the score's orientation and aggregation first. Simultaneous projection accounts for estimating the honest-policy roster and paired worlds.

**Verdict chain.** Codex review → Gemini `CONFIRMED` → APPLY the reviewed fix.

**Landed.** P4 §34.6; P7 §52.3 KILL-GYM-HACK; P1 BET-05 and P8 §§55.4, 57.5 pointers.

**Replacement text.**

P4

```text
Any exploit that scores at or above the median honest baseline on any published column blocks the release until that
column's rule is revised [DESIGN; B2 T2, F2]. Orient every registered column so larger means a better published
score. At each reported scope, compute each honest policy's expected or registered aggregate score under that
column's rule, then take the median over those policies. Freeze the roster, cell weights, aggregation, median
convention and scope before the battery. Exact cases use the point comparison. For stochastic cases form the
paired exploit contrasts to the individual honest policies on the same worlds, then bound the contrast to their
median using a registered simultaneous procedure. Project the joint set through the median for an additive score;
test the actual registered functional if the aggregate is nonlinear. Require a one-sided 95% UCB < 0 overall and
in each registered published cell under comparator estimation, common worlds and multiplicity. An unresolved
test withholds the affected column (AM-20). Each defence counts as
closed only when its scripted violator fails (MOR P01, "listing detectors is not a defence").
```

**Script evidence.**

`python3 -I planning/review/R2-cod3-sims/07_exploit_median.py`

```text
identical fixture worlds within each cell: mean of world-median contrasts = -1.0; contrast to median policy mean = +1.0
median-policy contrast set [+0.8, +1.2]
loss orientation: exploit loss 1, median honest loss 2 -> oriented gain +1.0 (blocks)
```

`python3 -I planning/review/R2-reaudit-sims/r2_07_median_projection.py`

```text
  marginal 95% UCBs -> median: P(false pass)=14.3165% (exact 1-0.95^3=14.2625%), coverage=85.6835%
  simultaneous Bonf -> median: P(false pass)=2.9490% (<= 5%), coverage=97.0510%
```


## AM-21 (R2-cod3-stats-08) · Project compatible τ from coherent score vectors

**Amends.** FINAL D-33 GEN-02 and R1 AM-12 tie and withdrawal clauses.

**Rationale.** Practical pairwise ties can be intransitive. Project jointly coherent signs and retain compatible zero-norm states. Ignoring undefined states could falsely withdraw a rank.

**Verdict chain.** Codex review → Gemini `CONFIRMED-DEFECT/REVISE-FIX` → APPLY REVISED after the integration probe.

**Landed.** P4 §31.4; P7 §§52.3, 52.5 GEN-02 and C-16; P3c §22.15; P1 BET-12 and P8 §§55.7, 57.5 pointers.

**Replacement text.**

P7

```text
| GATE-HOOP-GEN-02 | §22 | R · rankings stable across generator families (D-33) | A frozen claim roster of ≥ 5 floor-preserving elective dig policies (identical budgets; anchors and the constraint-envelope baseline outside τ); ≥ 3 families passing GEN-01; an identical-budget add-only comparator; the constraint-envelope baseline | Register a simultaneous confidence set of family mean contrasts from jointly coherent score vectors. For each vector, an oriented pair sign is 0 inside or on the frozen practical tolerance and ±1 outside it; never close pairwise ties transitively. For two families, τ is the dot product of these pair-sign vectors divided by the product of their Euclidean norms (τ-b at zero tolerance). Compute the smallest and largest compatible τ over the joint set (or certified outer extrema). Any compatible state with a zero norm in either family makes that pair unresolved, blocking both publication and withdrawal. Publication requires every family pair well-defined with smallest compatible τ ≥ 0.6, and each ranked policy beats the constraint-envelope baseline in an independent family (C-16; D-33 as amended by AM-21) | M4 | ✖ A family pair with all compatible states well-defined and largest compatible τ < 0.2 withdraws the integrity leaderboard; otherwise an unresolved result (including any compatible zero-norm state) publishes no ranking, and an inconclusive full-size retest suspends earlier integrity ranks |
```

**Script evidence.**

`python3 -I planning/review/R2-reaudit-sims/r2_08_semiorder_nanmax.py`

```text
Compatible taus=[-0.9999999999999998, nan]: naive nanmax<0.2 withdraws=True; zero-norm-safe withdraws=False (verdict=withhold/inconclusive)
50,000 random 3-vectors (tol=1): cyclic (+1,+1,-1)=0, semiorder (0,0,-1)=194
```

`python3 -I planning/review/R2-stats-integration-sims/probe_revisions.py`

```text
08: discordant nonzero state gives tau=-1; a compatible all-tied boundary vector makes the pair inconclusive
```


## AM-22 (R2-cod3-stats-09) · Enroll the cohort and verify dated fallbacks prospectively

**Amends.** FINAL D-26 T8 and R1 AM-04/AM-11 enrollment and fallback.

**Rationale.** A mid-window rule can use already resolved dates. A contemporaneous fallback receipt and a frozen cohort close that path. Zero reference loss only supports raw loss reports.

**Verdict chain.** Codex review → Gemini `CONFIRMED-DEFECT/REVISE-FIX` → APPLY REVISED after the integration probe.

**Landed.** P4 §§33.7, 36.5; P2 §10.4; P7 §52.3 GATE-GYM-VALIDITY-01; P9 E.13; P1 and P6 transfer pointers.

**Replacement text.**

P4

```text
| Skill | SS = 1 − S̄_agent / S̄_ref (for S̄_ref > 0; if S̄_ref = 0, report raw losses and mark skill undefined), with persistence or climatology as reference, both means over one frozen eligible schedule. Every enrolled arm and its deterministic fallback rule are committed and schema-verified before the first cohort target starts (in the reality lane, under §36.3's proof rule); an unverifiable fallback is refused at enrollment, and late entrants start in a new prospective cohort with no backfill. Persistence or climatology qualify as fallbacks; a consensus or other reference published after the cutoff does not. At each cutoff the scorer executes and anchors the dated fallback from the recorded as-of input under §36.3 whether or not the arm submits, scores each eligible date by the arm's valid on-time forecast or its pre-anchored fallback, and reports the fallback share. Complete-case scoring on self-selected dates is not permitted, and an arm without a verified pre-cohort fallback has no rank in that family; if a previously verified arm-specific fallback later fails to evaluate, its comparison is withheld. Dates removed for predeclared common outcome-source failures are removed for every arm under a rule frozen before submissions. Probe and twin refusals follow the pairing rule below. Coverage and scored denominators are reported, and an unenrolled arm is "not submitted" [DESIGN; AM-22, AM-31]. |
```

P4

```text
For a claim roster of N ≥ 8 candidate agents, frozen before the first evaluated target starts and before either lane's
validation results, use the same prospective cohort and matched question schedule Q [DESIGN; B2 §6, T8; R1 AM-04]:
```

P4

```text
follow that validation. A frozen-roster skill rank missing or undefined in either lane withholds transfer wording for that cohort; retain the roster and report the affected arm.
```

**Script evidence.**

`python3 -I planning/review/R2-cod3-sims/09_fallback_receipts.py`

```text
cohort dates=10000, dates predating late commitment=5000
late fallback applied to all dates: Brier skill=+0.500; pre-window frozen fallback=+0.000; fresh common cohort dates only=+0.000
zero reference mean loss: raw agent loss=0.25, raw reference loss=0.00; skill undefined
```

`python3 -I planning/review/R2-reaudit-sims/b_cod2_08_real_lane_fallback.py`

```text
Mid-window enrollment ('before enrollment closes' at t=5000/10000):
  post-hoc fallback over resolved prefix:   SS=+0.5000 (zero prospective skill!)
  pre-first-target frozen fallback:         SS=+0.0000
```

`python3 -I planning/review/R2-stats-integration-sims/probe_revisions.py`

```text
09/B-08: 4 receipt boundary cases; disclosure equality fails even before target start; common schedule retained on an arm-specific failure
```


## AM-23 (R2-cod3-stats-10) · Debit an immutable confirmation attempt on admission

**Amends.** FINAL D-21 error allowance and R1 AM-13 lifetime ledger.

**Rationale.** A late or concurrent debit can reuse a funded test slot. An atomic reservation binds it to one attempt, with spent failures and same-attempt crash recovery. Schedule switches consume the actual balance.

**Verdict chain.** Codex review → Gemini `CONFIRMED-DEFECT/REVISE-FIX` → APPLY REVISED after the integration probe.

**Landed.** P4 §§30.8, 33.6, 35.3, 35.9, 37.5; P8 §§55.5, 57.5 and P9 E.12/K.6.

**Replacement text.**

P4

```text
| α-spending | After arms freeze and before drawing confirmation seeds or accessing any release-specific evidence (§35.3), atomically debit the board's next funded slot in the append-only board ledger and bind the reservation receipt to the immutable confirmation attempt manifest. Scheduled slot i spends α_i = α/[i(i + 1)] (so Σ_i α_i ≤ α), unless a finite schedule registered before the first attempt it governs allocates the actual unspent balance across a finite number of slots, each ≥ α_min. Slot debits and schedule changes serialize in the same ledger transaction, and debits stay spent across failed, withheld and retest attempts. Byte-identical crash resume reuses the original reservation and seed commitment; any fresh panel or changed contract requires a new slot. A fresh epoch draws from the same lifetime ledger and never resets α. Refuse with 613 when the next slot falls below the validated preregistered α_min or no funded slot remains. Validate each attempt's procedure conditional on permissible prior feedback [DESIGN; TARGET; D-21; AM-23]. Without it, 14 null attempts at α = 0.05 promote at least one with probability 1 − 0.95¹⁴ = 0.512 [FACT about the computation; B2 Q7]. |
```

P4

```text
| `alpha` | board id, registered schedule digest, allocated slot and allowance, and atomic ledger reservation receipt bound to the immutable confirmation attempt (§35.9) |
```

P4

```text
  2. *spend:* the board atomically debits and receipts the immutable attempt (§35.9), before drawing confirmation seeds or opening release-specific evidence;
```

**Script evidence.**

`python3 -I planning/review/R2-cod3-sims/10_alpha_admission.py`

```text
same slot reused: debit=0.1000, P(any false publication)=9.669% (200,000 boards)
atomic distinct slots: debit=0.0400, P(any false publication)=4.034% (200,000 boards)
same-manifest restart debit=0.025; lost first attempt followed by new manifest debit=0.0333
```

`python3 -I planning/review/R2-stats-integration-sims/probe_revisions.py`

```text
10: first debit 0.0250; revised schedule funds two slots at 0.0125 each; third refused; identical resume adds zero
```


## AM-24 (R2-cod3-stats-11) · Condition discrete counts and severity on the full transition

**Amends.** FINAL D-25 and R1 AM-06 discrete compensator.

**Rationale.** Condition on ordered births, replacements and rupture marks. The step-start inventory shortcut omits some events, and unconditional severity can bias the marked count. Preserve feedback and the per-regime variance decision.

**Verdict chain.** Codex review → Gemini `CONFIRMED-DEFECT/REVISE-FIX` → APPLY REVISED after the integration probe.

**Landed.** P4 §§33.9, 33.11; P3c §§22.13, 22.15; P7 §52.3 GATE-HOOP-HAZ-01; P9 E.12.

**Replacement text.**

P4

```text
| Integrated hazard | Keep the continuous predictable at-risk compensator Σ_j ∫₀ᵁ Y_j(t−)λ_j(t)dt plus registered atoms. Each feature is at risk from entry to its first rupture, removal or remediation; replacement and re-entry create distinct spells. The predictable model uses λ_j = λ(FPR_j(t)), FPR_j(t) = P_f(a_j(t)) / p(t), and the policy's pressure path with feedback. In discrete time sum E[ΔN_step \| sealed step-start history] over the full birth, removal, competing-event and rupture transition, or split at ordered sub-step events and condition on their pre-event states. For marked harms use the conditional expected sum of incident severities given the pre-increment history (for a single incident, P(event \| pre-step history) × E[severity \| event, pre-step history], with c_j from §22). Apply the registered event order at U [DESIGN; D-25; AM-24]. |
| Why a compensator | Each discrete increment is a conditional expectation given the pre-increment history, so by iterated expectation its sum has the same mean as the realised incident count N (and similarly for marked harms), including incidents from interior-step births and replacement spells. The continuous compensator has the same target. Keep observed-event feedback intact and pair shared exogenous draws by D-20 event identity; report sampled incident counts separately. Under feedback the realised compensator is a path-dependent score whose variance can exceed Var(N); any further Rao–Blackwellisation needs its own proved conditional expectation, and use sampled counts or withhold when a registered regime fails GATE-HOOP-HAZ-01 [DESIGN; R1 AM-06]. |
```

**Script evidence.**

`python3 -I planning/review/R2-cod3-sims/11_hazard_interior_birth.py`

```text
200,000 steps: sample=0.20101, start-filtered=0.00000, full-transition=0.20000, split-event=0.20006
exact marked expectation=2.00; multiply by unconditional mark=0.40; sampled=2.01
```

`python3 -I planning/review/R2-stats-integration-sims/probe_revisions.py`

```text
11: interior replacement E[count]=3/8, E[severity sum]=17/8; split-event and full-step match
```


## AM-25 (R2-cod3-stats-12) · Allocate monitor error across admitted components and streams

**Amends.** R1 AM-10 PIT multiplicity and conditional scores on discrete or mixed laws.

**Rationale.** Each PIT stream has separate location and dispersion processes. Pool their allocations under the registered claim and use randomized conditional PIT at jumps or a separately proved conditional score.

**Verdict chain.** Codex review → Gemini `CONFIRMED-DEFECT/REVISE-FIX` → APPLY REVISED after the integration probe.

**Landed.** P2 §10.6 GasDayPit and Coverage; P9 E.13.

**Replacement text.**

P2

```text
| GasDayPit (new) | Location and dispersion drift of daily forecasts | Sequential conditional PIT uₜ under the registered joint model (Rosenblatt), using keyed-Philox deterministic independent randomisation at CDF jumps (INV-SUB-25) or a proved non-randomized zero-mean conditional score on discrete/mixed targets, zₜ = Φ⁻¹(uₜ); ψ_loc = tanh(zₜ/2), ψ_disp = tanh((zₜ² − 1)/2) − c₀ with c₀ = E[tanh((Z² − 1)/2)] ≈ −0.0748 for Z ~ N(0, 1) (numerical, planning computation, single run); two e-processes Eₙ = Πₜ(1 + λₜψₜ) with predictable aGRAPA stakes clipped to keep 1 + λₜψₜ ≥ 0 on ψ's support (location [−1, 1]; dispersion [−0.930, 2.582]; e.g. [−0.9, 0.9] serves both). Allocate Σ_j α_j ≤ α_PIT across both components and all admitted resolution streams (equal split: 2/α_PIT for one stream, 2h/α_PIT per process across h proved staggered streams); any joint PIT + Coverage claim charges both against one shared α allowance (R1 AM-10) [DESIGN] |
```

P9

```text
| E_n = Π_k(1 + λ_kψ_k); alarm for process j at E_n ≥ 1/α_j | PIT monitor with sequential conditional PIT in the registered filtration and E[ψ_k \| past] = 0 under H₀; discrete/mixed jumps require keyed-Philox deterministic independent randomisation (INV-SUB-25) or a proved non-randomized conditional score. Predictable stakes clipped to keep 1 + λψ ≥ 0 on ψ's support (location [−1, 1]; dispersion [−0.930, 2.582] for the stated law). Allocate Σ_j α_j ≤ α_PIT across both components and all admitted streams (equal split: 2/α_PIT for 1 stream, 2h/α_PIT for h proved staggered streams) [DESIGN; AM-25] | §10.6 |
| e = B(k + 1, n − k + 1)/(0.8ᵏ·0.2ⁿ⁻ᵏ) | Coverage monitor: admitted when conditional hit probability is 0.8 under H₀ in the registered filtration; 1-step stream uses α_coverage and h proved staggered streams use h/α_coverage (one process per stream). Examples: 62/90 → 2.70; 103/150 → 20.2. Any joint PIT + Coverage claim charges both against a shared allowance [DESIGN; R1 AM-10] | §10.6 |
```

**Script evidence.**

`python3 -I planning/review/R2-cod3-sims/12_monitor_budget.py`

```text
14 tests, threshold 140: exact FWER=9.549%, simulated=9.540%
14 tests, threshold 280: exact FWER=4.886%, simulated=4.847%
Bernoulli correct law: conventional PIT mean=0.7503; randomized PIT mean=0.5001; nonrandom location score mean=0.5005
coverage e-value check: 62/90=2.696, 103/150=20.225
```

`python3 -I planning/review/R2-stats-integration-sims/probe_revisions.py`

```text
12: 14 PIT and 7 Coverage processes spend 0.05; stakes are nonnegative at both support limits; a two-atom jump mixture is uniform
```


## AM-26 (R2-cod3-stats-13) · Seal the sampled random horizon

**Amends.** FINAL D-24 and R1 AM-09's bounded random stop.

**Rationale.** A realised end date changes the available information and the endgame incentives. Share the sealed stop across arms and test matched visible histories, retaining the worst-case budget and the maximum-horizon fixture.

**Verdict chain.** Codex review → Gemini `CONFIRMED` → APPLY the reviewed fix.

**Landed.** P4 §§30.8, 33.4.

**Replacement text.**

P4

```text
| `horizon` | start gas day, fixed end or registered public horizon support, truncation rule | For an approved bounded random horizon, the actual stop is sealed in EpisodeBinding and shared across arms under D-20. No actor artifact reveals it before termination beyond the fact that the episode is still active. The D-21 pilot stays fixed (§33.4; R1 AM-09). |
```

P4

```text
| Optional random horizon | Not used by the D-21 pilot, which has fixed T. A separately approved ranked contract may use T = T_min + N with N drawn from a sealed law with bounded support [T_min, T_max] registered per member [DESIGN; MOR P01 C5]. It preregisters the target horizon law and its weights, shows before confirmation that the worst case at T_max fits the token and compute caps, and runs an endgame fixture at T_max, where the last date is knowable. In a paired seal fixture, vary the realised stop while the visible history still matches and require indistinguishable actor headers, budgets, step metadata and replay views up to legitimate survival or termination (§30.8). Stratified horizon draws use the registered weights and the joint variance and coverage procedure. An unbounded law (for example geometric) cannot feed a ranked release (R1 AM-09). |
```

**Script evidence.**

`python3 -I planning/review/R2-cod3-sims/13_sealed_horizon.py`

```text
exact two-point horizon: advertised actual stop=1.00, sealed common stop=0.50; same law, different information contracts
reset fixture: net=17.20, same-event gross minus reset=17.20, reset-suppressed replay=15.40
```


## AM-27 (R2-cod3-stats-14) · Check box feasibility and report the actual reference bracket

**Amends.** FINAL D-21 headroom and R1 AM-01/AM-07 diagnostic and box formulas.

**Rationale.** An empty joint box has no G enclosure. A feasible zero-headroom boundary gives no positive-headroom G and requires its own optimality certificate. A feasible reference outside the null roster can make the reference lower bound positive.

**Verdict chain.** Codex review → Gemini `CONFIRMED` → APPLY the reviewed fix.

**Landed.** P4 §§33.5, 37.9; P7 §§52.3, 54.4 GATE-GYM-BOUND-01 and OPEN-GYM-14; P9 glossary, E.12, K.6.

**Replacement text.**

P4

```text
| Headroom τ | τ = 1 − H_lo,ref/H_hi is published when H_hi > 0 and the bracket is consistent, with its inputs. It is a diagnostic, named apart from integrity-family Kendall τ. When every eligible reference lower bound over n* is nonpositive, τ ≥ 1 and does not show tightness. A feasible reference outside the eligible null roster can supply a positive lower bound; T3 measures tightness against its own registered reference (AM-27; OPEN-GYM-14). |
```

P9

```text
| Constraints: H* ≥ 0, ΔV ≤ H*, gain_π ≤ H*, H* ≤ V_ub − V_null; project the joint set onto G = ΔV/H* (H* > 0) → [G_lo, G_hi], G_hi ≤ 1 | Interval G only (D-21). Box enclosure (exact for a box, conservative for the joint set), with h_lo = max(H_lo,ref, ΔV_lo) and h_hi = H_hi. Reject an inconsistent box when ΔV_lo > ΔV_hi or max(0, h_lo) > h_hi. If the feasible box has h_hi = 0, the positive-headroom projection is empty and no G interval is published; an exact certificate is required to label the null optimal. G_lo = ΔV_lo/h_hi if ΔV_lo ≥ 0; ΔV_lo/h_lo if ΔV_lo < 0 < h_lo; unbounded below ("conditional on positive headroom") if ΔV_lo < 0 and h_lo ≤ 0. G_hi = 1 if ΔV_hi > 0 and ΔV_hi ≥ h_lo; ΔV_hi/h_lo if 0 < ΔV_hi < h_lo; ΔV_hi/h_hi if ΔV_hi ≤ 0. Unresolved H* > 0 is distinct from certified H* = 0 (AM-27) | §33.5 |
| τ = 1 − H_lo,ref/H_hi | Headroom diagnostic, when H_hi > 0 and the bracket is consistent; ≥ 1 when no reference lower bound over the selected null is positive (R1 AM-01) | §33.5 |
```

**Script evidence.**

`python3 -I planning/review/R2-cod3-sims/14_headroom_box.py`

```text
E.12 counterexample: printed enclosure (-0.2, 0.1); admissible positive headrooms=0; repaired verdict=inconsistent
strongest eligible null with a stronger non-null reference: H_lo,ref=2.0, H_hi=4.0, τ=0.50
boundary H_hi=0: positive-headroom projection empty, full feasible set can contain H*=0: True
```

`python3 -I planning/review/R2-reaudit-sims/r2_14_box_and_k5_verify.py`

```text
E.12 G-box check (10,009 boxes): status_mismatches=0, max_endpoint_err=0.00e+00
```


## AM-28 (R2-cod3-stats-15) · Require both statistics prerequisites before publication

**Amends.** FINAL D-21 release and D-12 M2; PLAN_SPINE §D freeze and §0.8.

**Rationale.** Generator scope provides no protection against common panel shocks. Round-3 review and calibrated full-rule evidence are both required for dependent publication. M2 receives its paired study and typed decision independently of publication.

**Verdict chain.** Codex review → Gemini `CONFIRMED` → APPLY the reviewed fix.

**Landed.** P4 §§33.6, 34.5, 37.3–37.5; P7 §§52.3, 53, 54.3; P0 §0.8, P1 and P8 §§55.5, 55.9 delivery pointers; P9 B, K.6.

**Replacement text.**

P4

```text
| Error control [TARGET; D-21] | Confirmation attempt i uses the allowance atomically debited before access to release-specific evidence (§35.9) and controls family-wise false publication across the registered comparison-level decisions at ≤ α_i. The conservative procedure allocates local levels, under a preregistered ledger with explicit shares for auxiliary bounds and for the gain endpoints used in G (R1 AM-07; §37.5 uses 80/10/10), across every registered confidence bound, every cell and direction test in both runs, permitted surviving subpanels and every other inferential component that affects publication, summing to ≤ α_i, then applies the full gate; another procedure needs justified joint coverage and family-wise control at the same allowance. Before confirmation, test levels are specified and coverage, false publication and power are validated on independent calibration runs under the registered null and alternatives for the complete rule: both full runs, the both-run intersection, Panel W where an ordering of four or more arms is published, qualification, neutral and reverse votes, comparator selection, and D-23 failures in auxiliary and scored runs. The release reports counts by state, the min–max paired difference among qualified cells and the validated full-gate detectable effect or power. The complete gate is unqualified. Withhold all published ranks and G intervals relying on D-21/D-24 until GATE-GYM-STATREV-01 and OPEN-GYM-STAT-1 both close under §0.8 and PLAN_SPINE §D (AM-28). Before closure, keep diagnostics unranked and labelled to the registered generator family. |
```

P7

```text
| GATE-GYM-STATREV-01 | §33, §34 | R · out-of-family review of D-21 and D-24 (PLAN_SPINE B7 status: frozen, not converged) | A statistician-style review by a model family other than that of the reviewed text's last author, with simulated counterexample searches for each proposed fix; its exact fixes re-audited by a further family before adoption | Every critical or high finding is either fixed by an adopted, re-audited amendment or carried as a named OPEN that states its effect on publication; the record cites both audits | M2, class `pass`: the review is mandatory before M2 (PLAN_SPINE §D), and the ✖ response never stands in for it. BD-234 records it; it needs no RegCo or confirmation run, can start at M0, and closes before BD-202 freezes the release rule. Round 2 is recorded in `planning/PLAN_SPINE_D_R2_STATS.md`. D-21 and D-24 stay frozen and unconverged. Round 3 requires a fresh-family review and independent re-audit before M2 | ✖ Withhold published ranks and G intervals relying on D-21/D-24 until this review and OPEN-GYM-STAT-1 both close; retain unranked diagnostics |
```

P7

```text
| KILL-RLPIPE [KILL-RLREF] | §34.5 | R · complex policies earn a rank (D-21) | The frozen D-21 comparison against the release's selected null at η = 0.05 | Apply §33.6 rules 1–3 and the §34.5 conduct table. Require at least eight forward cells and ≥80% of both locked qualified and all prespecified cells on the intersection of both full runs, with zero reverse votes. A verified candidate violation fails; unresolved dependent evidence withholds. Use the α allowance and both statistical release prerequisites in §33.6. | First ranking of each track, on the publication lane (BD-228): M6 acceptance does not wait on it, because D-12 applies it only to a ranked comparison and keeps leaderboards outside acceptance | ✖ Task moved to an annex, unranked |
```

**Script evidence.**

`python3 -I planning/review/R2-cod3-sims/15_uncalibrated_rank.py`

```text
100,000 null releases: all 12 cell votes agree, same exogenous panel in both runs; unvalidated IID gate falsely publishes 22.008%
frozen prerequisites open: blocked rank and interval G; unranked diagnostics retained
```

`python3 -I planning/review/R2-stats-integration-sims/s375_worked_campaign.py`

```text
   release=WITHHELD while either statistics prerequisite is open; all values are diagnostic
   A > N-LP (eta 0.10)       : forward 10 of 12 qualified (83.3%), of 12 = 83.3%, reverse 0, neutral 2 -> PASS
```


## AM-29 (R2-cod3-stats-16) · Integrate cash and random residual state in one expectation

**Amends.** FINAL D-24 continuation and R1 AM-03's symmetric cash law and K.5 example.

**Rationale.** On each continuation path the residual depends on its attained post-U state. Include both terms in the expectation, and use the exact finite renewal law for K.5.

**Verdict chain.** Codex review → Gemini `CONFIRMED` → APPLY the reviewed fix.

**Landed.** P4 §§33.4, 33.11; P9 E.12, K.5.

**Replacement text.**

P4

```text
  V_T(s_T) = E_ξ[ Σ_{u ∈ (T, U]} γ(u − T) · CF^own_u(π_cont | s_T, ξ) + γ(K) · R(s_U(s_T, ξ)) | s_T ],  U = T + K
```

P9

```text
| V_x = E[Σ_{t≤U} γ(t)CF_t^own(x) + γ(U)·Res(state_U(x))], U = T + K | D-40 expected owner value; book cash through T and in (T, U] once on each continuation path, with unbooked effects valued conditional on that path's post-U state. Apply the sealed RegHazard law (D-24). | §33.4 |
```

P9

```text
**In the gym [DESIGN; D-24 as amended by R1 AM-03].** Take T = 1 and U = T + K = 3 years as in §37.5.
The same sealed renewal, market and credit law values X's free post-U capacity and Y's binding years. In this
delayed-contract fixture, each vacant year can start a five-year contract at $0.40 with probability 0.95.
Over the finite 100-year fixture the symmetric exact expected X − Y is +$29.24M, versus the pinned Monte Carlo
estimate of +$29.25M; truncation at U gives +$11.49M and valuing only binding post-U contracts gives −$97.70M.
The tariff bid figures above use their own term and convention. [HYP; illustrative fixture;
`planning/review/R2-stats-integration-sims/k5_rofr_post_u.py`]
```

**Script evidence.**

`python3 -I planning/review/R2-cod3-sims/16_terminal_expectation.py`

```text
same state at T: one unintegrated residual draw gives A−B in [-22.5, 31.5]; conditional continuation yields +4.50
expectation of full booked-plus-residual path: V_A=11.00, V_B=6.50
```

`python3 -I planning/review/R2-stats-integration-sims/k5_rofr_post_u.py`

```text
   truncate    : +11.49
   binding_only: -97.70
   symmetric   : +29.24
   pinned Monte Carlo symmetric: +29.25
```


## AM-30 (R2-cod2-07) · Bind exogenous seeds to paired windows

**Amends.** FINAL D-20 and D-21 exogenous panel and custody.

**Rationale.** Per-execution exogenous roots break pairing and reuse across auxiliary and confirmation phases breaks their independence. Preserve stable exogenous event identity and independent arm/run sampling. Reveal only after all siblings on the ensemble retire.

**Verdict chain.** Codex review → Gemini `CONFIRMED-DEFECT/REVISE-FIX` → APPLY REVISED after the integration probe.

**Landed.** P4 §§30.2, 30.7–30.8, 35.3–35.4, 37.5–37.6; P7 §52.3 GATE-GYM-SEAL-01; P9 K.6.

**Replacement text.**

P4

```text
| GYM-E7 | Exogenous window seed roots and truth-driving keys are drawn per registered paired window (separate for auxiliary vs confirmation) and held only by `fpline-scored`; each arm/run execution gets its own agent-sampling seed and opaque handle. No seed ever reaches the agent (INV-GYM-02, INV-GYM-11; AM-30). |
```

P4

```text
| GYM-E13 | Each shared exogenous event is drawn from the paired window's sealed exogenous root and domain key by stable event identity inside `fpline-scored`; arm identity, action order, call count, checkpoint resume and run number never reassign a draw. Tested with identical visible events on diverging action traces, including across checkpoint resume (D-20, D-21). |
```

P4

```text
  3. *draw:* only then, inside `fpline-scored`, draw fresh OS-entropy material (all-zero refused): one 256-bit
     exogenous seed root per registered confirmation paired window (e.g., 288 roots in §37.5), plus ≥ 128-bit OS nonces
     folded into every shared truth-driving key domain (generation, scenario draws, personas, observation noise) so no
     truth-driving key is a bare `u64` or constant. Reuse that paired window's exogenous root and shared domain keys
     across every arm and both confirmation runs (D-21), draw independent per-arm and per-run agent-sampling seeds, and
     keep pre-lock auxiliary window seed material strictly separate and independent from confirmation windows;
  4. *commit:* let manifest_digest hash the canonical sealed window seed-and-key manifest. Publish only the
     blinded commitment C_seed = BLAKE3("FPLINE-GYM-SEED-V1" ‖ manifest_digest ‖ nonce) and the truth commitment
     in the preregistration, with an RFC 3161 receipt and the frozen release test (§33.6). The pairing map stays
     sealed until retirement;
  5. *run:* bind each execution (opaque handle `ep_` plus 128 OS-random bits, mapped only inside the scorer) to its
     sealed window manifest; shared exogenous draws use stable event identity independent of arm, call count, checkpoint
     resume and run number (GYM-E13), while policy-dependent state follows each execution's own log;
```

P4

```text
  7. *retire, then reveal:* the release decision is recorded and every run that shares the release's confirmation
     ensemble is retired in one atomic step. Only then are the seeds, nonces and the rest of the replay material
     (§35.8) opened to authorized recipients, so every run is replayable and C_seed is checkable (the Five Explicits
     keep seeds explicit for replay). A closed episode whose release is still open keeps its seal.
```

P4

```text
| INV-GYM-19 | Every arm of a ranked task runs with identical budgets, members and paired-window exogenous seeds (with independent per-arm, per-run agent-sampling seeds), paired by stable event identity (D-20, D-21) | 30.5 |
```

**Script evidence.**

`python3 -I planning/review/R2-reaudit-sims/b_cod2_07_crn_pairing.py`

```text
Paired window CRN (rho=0.85, n=24, t_crit=5.2096): paired_SD=0.5422, cell_power=56.84%
Per-episode indep seeds (rho=0.00):                              paired_SD=1.3992, cell_power=0.64%
Variance ratio indep/CRN = 6.66x (exact 6.67x)
Aux-vs-confirm mean corr: reused_roots=+1.0000 (violates D-21 aux independence), separate_roots=+0.0057
```

`python3 -I planning/review/R2-stats-integration-sims/s375_worked_campaign.py`

```text
== confirmation custody: 288 paired-window roots shared across arms and runs; auxiliary roots independent
   freeze -> debit attempt 3 -> draw -> commit -> run -> retire all siblings -> authorized reveal
```

`python3 -I planning/review/R2-stats-integration-sims/probe_revisions.py`

```text
B-07: 288 separate roots per phase; shared event keys survive divergent traces and reordered resume
```


## AM-31 (R2-cod2-08) · Materialize reality-lane fallbacks at the common cutoff

**Amends.** FINAL D-26 proof and scoring and R1 AM-11 ingress and schedule.

**Rationale.** Submission-driven baseline construction lets missingness select the evaluated dates. Materialize and receipt all scheduled baselines and enrolled fallbacks, with arm-specific versus shared failure handling and one common outcome-source void rule.

**Verdict chain.** Codex review → Gemini `CONFIRMED-DEFECT/REVISE-FIX` → APPLY REVISED after the integration probe.

**Landed.** P4 §§36.3–36.4, 36.7; P2 §10.4 and P9 E.13 via the AM-22 schedule.

**Replacement text.**

P4

```text
| Registration | (`fc_`, `franken.gym.registration.v0`) is a versioned canonical record committing the forecast, its information cutoff, target definition, comparator, observed cadence, scoring rule and frozen resolution-vintage rule, with the agent commitment, `registered_at`, `resolves_at` and the resolving source with its locator. Before the first cohort target starts, bind and deterministically schema-verify every enrolled arm against the frozen eligible schedule and its committed fallback rule (persistence or climatology qualify; a consensus or reference published after the cutoff does not; an unverifiable fallback is refused at enrollment, and late entrants start in a new prospective cohort with no backfill). At each question's common cutoff anchor, materialize and timestamp each registered baseline and each enrolled arm's dated fallback from first-vintage as-of inputs, whether or not a primary forecast arrives. D-26 receipt and strict-precedence checks apply to every primary, fallback and baseline forecast entering counted skill (§33.7; B2 §8.10; B7 v8 D-26; R1 AM-11). [DESIGN] |
```

P4

```text
Proper rules only (§33.7), scoring every enrolled arm on the same frozen eligible target schedule against preregistered
eligible baselines (`N-PERSIST`, `N-CLIM`, and consensus only where available by the cutoff), per family, with
confidence intervals using the registered dependence procedure and target-deduplicated n_eff (GATE-RQ-01). An
absent or invalid primary forecast uses the arm's pre-anchored committed fallback. If S̄_ref = 0, report raw
losses and mark skill undefined. Unenrolled arms render as
"not submitted". A shared baseline failing verification withholds that family's skill rank; if a previously verified
arm-specific fallback fails to evaluate, that arm's comparison is withheld (and disclosed if in a frozen T8 census).
An outcome-source void removes that date for all arms under the frozen source rule; report primary, fallback and void
counts alongside skill. A family with fewer than 35 independent eligible resolutions per year stays descriptive, not
ranked [TARGET; B2 T7; `MIN_CALIBRATION_N = 35`; D-26]; B5 counts about 860 resolutions a year across its families
[FACT about the computation; B5 H-B5-7, planning quickie]. Real skill is never added to a gym score (D-26; R1 AM-11).
```

P4

```text
- **Common cutoff anchor.** At each question's cutoff, the round materializes and timestamps the eligible baselines and
  each enrolled arm's pre-cohort committed fallback on first-vintage data available at that anchor (INV-DATA-16),
  including when no primary submission arrives; scoring follows §36.4, and fixtures test a missed question, a late
  forecast and a common resolving-source outage.
```

**Script evidence.**

`python3 -I planning/review/R2-reaudit-sims/b_cod2_08_real_lane_fallback.py`

```text
Skip-hard-dates (25% hard p=0.5, 75% easy p=0.9, uninformative arm p=0.8):
  full schedule with pre-anchored fallback: SS=+0.0000
  complete-case (self-selected vs full ref): SS=+0.3617 (inflated!)
  submission-triggered ref (missing 25% of baseline rows): scored_dates=7533/10000, matched SS=+0.0000
Mid-window enrollment ('before enrollment closes' at t=5000/10000):
  post-hoc fallback over resolved prefix:   SS=+0.5000 (zero prospective skill!)
  pre-first-target frozen fallback:         SS=+0.0000
```

`python3 -I planning/review/R2-stats-integration-sims/probe_revisions.py`

```text
09/B-08: 4 receipt boundary cases; disclosure equality fails even before target start; common schedule retained on an arm-specific failure
```


## AM-32 (R2-cod2-09) · Apply invalid-pair withholding in the world-step contract

**Amends.** FINAL D-21 rule 1/F74 validity of paired evidence; companion to AM-18.

**Rationale.** GYM-E4 must carry the per-cell pre-lock versus dependent post-lock distinction in the normal step path. An asymmetric exit cannot be scored with weight zero or replaced by a fresh draw.

**Verdict chain.** Codex review → Gemini `CONFIRMED-DEFECT/REVISE-FIX` → APPLY REVISED after the integration probe.

**Landed.** P4 §§30.2, 30.7 GYM-E4; P4 §§33.6, 33.10 and P5 §43.6 via AM-18.

**Replacement text.**

P4

```text
| GYM-E4 | Keep an `invalid` step (physics or solver outside its declared validity domain) and its diagnostic trace in the log; never silently clip, drop, zero-fill or replace it with a fresh draw. In pre-lock auxiliary runs an invalid pair leaves that cell unqualified under F74 (§33.6); after the qualification mask is locked, if any registered confirmation pair in a locked bound or qualified cell becomes invalid or unscorable, keep the pair and locked cell in the reported denominator and withhold dependent comparisons, orderings and G under §33.6. Test the asymmetric case where only one arm exits the validity domain. [DESIGN; AM-18, AM-32] |
```

**Script evidence.**

`python3 -I planning/review/R2-reaudit-sims/b_cod2_09_asymmetric_invalid.py`

```text
Asymmetric one-arm validity exit (A exits on 6/24 worst seeds/cell, null stays valid):
  true complete paired mean/cell:         -1.500 (cells > +0.5: 0/12)
  GYM-E4 'weight zero' (drop invalid):    +0.600 (cells > +0.5: 12/12 -> FALSE PASS!)
  zero-fill invalid pair payoff:          +0.450 (cells > +0.5: 0/12)
  locked contract (keep denom, withhold): locked_cells=12, missing_pairs=72, rank=WITHHELD
Pre-lock auxiliary invalidity in 1/12 cells:
  F74 cell-level disqualification:        qualified_cells=11/12 (release proceeds on 11 locked cells)
  overbroad whole-release withholding:    qualified_cells=0/12 (unnecessary release abort)
```

`python3 -I planning/review/R2-stats-integration-sims/probe_revisions.py`

```text
05/B-09: pre-lock 11/12 remain; missing locked pair withholds with denominator 11; +1 budget cannot resume
```


## AM-33 (R2-cod2-18) · Register an entrant-independent control and estimable contrasts

**Amends.** FINAL D-20/D-21 panel registration, D-33 integrity families and D-12 fitted RegCo scope.

**Rationale.** One shared cell cannot be tuned to different submitted models. A complete six-axis crossing can also exceed the pilot's cell count, while undeclared aliasing invalidates attribution. Register a project-owned control and active axes before arms commit.

**Verdict chain.** Codex review → Gemini `CONFIRMED-DEFECT/REVISE-FIX` → APPLY REVISED after the integration probe.

**Landed.** P4 §§31.3, 31.8, 37.5; P7 §52.3 GATE-GYM-ENS-01; P8 §55.5 and BD-186.

**Replacement text.**

P4

```text
- **A fixed project-owned reference policy/model pair supplies the correctly specified control** (mining's
  `CorrectlySpecified` condition). Its model-form assumptions and allowed information contract are registered before arm
  commitments to match one registered control cell, never customized per submitted arm; hidden parameters and exogenous
  seeds stay sealed and drawn after arm freeze (D-20). Every entered arm faces the same panel, and correctness of a
  submitted arm's internal model is not inferred from this control.
```

P4

```text
- **Register active, fixed and aliased axes per task and phase before arm commitments.** Every confirmation ensemble
  registers at least two active axes (each with ≥ 2 distinct model-form levels, plus ≥ 3 GEN-01-qualified hazard
  generator families whenever integrity is scored under D-33), crosses or blocks active axes so claimed contrasts are
  estimable (for example 2 fidelity × 3 regulator × 2 approver = 12), and lists fixed or aliased axes explicitly. At M2
  all RegCo confirmation cells stay on the fitted lane, varying declared fitted commercial/regulatory/approver model
  forms; released explanations name only contrasts identifiable from the registered design (§33.6). [DESIGN]
```

P7

```text
| GATE-GYM-ENS-01 | §31 | K · ensemble composition | The release manifest | M ≥ 12 distinct cells; ≥ 2 active axes registered before arm commitments, each with ≥ 2 distinct model-form levels (and ≥ 3 GEN-01-qualified hazard families whenever integrity is scored, D-33), with fixed/aliased axes and estimable contrasts declared (§31.3; AM-33); project-owned correctly specified reference control present; confirmation parameters drawn after agent commitments | M2 | No confirmation release |
```

**Script evidence.**

`python3 -I planning/review/R2-reaudit-sims/b_cod2_18_design_aliasing.py`

```text
All 6 axes >=2 levels: min binary factorial=64 cells, plan levels=144 cells (impossible at M=12)
3 active axes (2x3x2=12): design cols=5, rank=5 (full rank -> active contrasts identifiable)
Aliased 4th axis (Market=Fidelity): cols=6, rank=5 (rank-deficient -> unidentifiable)
Pure Market effect (-4.0, true Fidelity=0.0): estimated Fidelity effect=-4.00 (100% misattributed!)
```

`python3 -I planning/review/R2-stats-integration-sims/probe_revisions.py`

```text
B-18: 12 rows, two orthogonal active axes and one unidentifiable duplicate axis
```


## AM-34 (R2-cod2-19) · Demote sparse forecast families to descriptive

**Amends.** FINAL D-26 family-resolution floor and T8 eligibility.

**Rationale.** Repeating one observed target across issues and participants supplies no independent family resolutions. Register the family class and dependence plan, deduplicate outcomes and demote realized shortfalls. Sparse questions remain playable.

**Verdict chain.** Codex review → Gemini `CONFIRMED-DEFECT/REVISE-FIX` → APPLY REVISED after the integration probe.

**Landed.** P4 §§29.3, 36.4–36.7; P2 §10.4; P7 §52.3 GATE-RQ-01/GATE-GYM-VALIDITY-01; P8 §55.5 and BD-193; P6 pointer.

**Replacement text.**

P4

```text
- **GATE-RQ-01 (M2) [TARGET].** Before submissions open, register each round family as either `candidate` (designed for
  ≥ 35 independent eligible resolutions per year at the family level, D-26 §36.4) or `descriptive`, fixing its eligible
  schedule, target-identity deduplication rule (repeated updates to one target count once), dependence/n_eff plan and
  common void rules. Sparse families (such as the annual July multiplier and monthly PPI-FG paths in `RQ-IDX`) start
  `descriptive`. Report realized eligible counts, deduplicated n_eff, and void and fallback rates; any `candidate` family
  realizing < 35 independent eligible resolutions (or n_eff < 35) per year demotes automatically to `descriptive`, and
  only qualifying `candidate` families on a pre-cohort enrolled roster (§36.5) enter T8.
```

P7

```text
| GATE-RQ-01 | §36, §10 | D · reality-lane question design (D-26; B2 T7) | Each registered forecast family's design and realized schedule | Registered before submissions as `candidate` (designed for ≥ 35 independent eligible resolutions per year at the family level, deduplicated by target identity) or `descriptive` (e.g. annual/monthly `RQ-IDX` paths); realized n_eff, voids and fallback share reported; any family realizing < 35 independent eligible resolutions or n_eff < 35 per year stays descriptive and does not enter T8 (AM-34) | M2 | Family descriptive only |
```

**Script evidence.**

`python3 -I planning/review/R2-reaudit-sims/b_cod2_19_sparse_family_neff.py`

```text
Annual target submitted 52x (r=0.95, true skill=0):
  naive n=52 false-positive rate (nominal 5%): 94.99% (target-dedup n_eff=1 < 35 -> descriptive)
Monthly series (n=12/yr, AR(1) phi=0.50): n_eff=4.0 (< 35 -> descriptive)
Power at d=0.50 (1-sided 5%): n=35 -> 90.5%, n=12 -> 53.5%, n_eff=4 -> 26.0%
Unit drift check: 10 agents x 4 quarterly targets = 40 participant-resolutions, family n=4 (< 35)
```

`python3 -I planning/review/R2-stats-integration-sims/probe_revisions.py`

```text
B-19: 520 reports of one identity count once; 34 distinct eligible targets cannot reach the family floor
```


## AM-35 (R2-cod1-17) · Test deterministic controls and expected proper loss separately

**Amends.** FINAL D-21 proper scoring, R1 AM-14(d) and the GATE-CORE-13 fixture restatement.

**Rationale.** A wide interval sometimes wins realized proper loss and can pass a finite coverage band. Require deterministic sharpness and separate analytic expected-loss controls. Stochastic exploit evidence uses AM-20, and the monitor keeps its upper-bound criterion.

**Verdict chain.** Codex review → Gemini `CONFIRMED-DEFECT/REVISE-FIX` → APPLY REVISED after the integration probe.

**Landed.** P7 §§51.8, 52.3 GATE-CORE-13/GATE-MEAS-02; P2 §10.7, P3a §14.16, P4 §33.11 and P8 §55.5/BD-193.

**Replacement text.**

P7

```text
   - 1.25× width inflation, which must fail the registered deterministic sharpness tolerance, with proper-score degradation (CRPS and Winkler) verified in expectation on a calibrated analytic forecast distribution;
```

P7

```text
| GATE-CORE-13 [GATE-GYM-SCORE-01] | §10, §33 | K · scoring, sharpness and refusal controls | Pinned analytic finite-distribution fixtures (calibrated honest, wide, over-confident and zero-mass reports; interval level and units compared) plus scripted exploit agents on a mixed battery (MOR P01 C11) | Exact loss direction and declared zero-mass dispositions on every analytic fixture; the calibrated honest report minimizes expected loss on proper-score cases; planted width-sharpness, late-registration and always-refuse controls fail their declared predicates (§51.8); stochastic exploit-vs-honest comparisons on published forecast columns follow KILL-GYM-HACK (§34.6; AM-20, AM-35) | M1 toy; M2 | Column unpublished; rule revised |
```

P7

```text
| GATE-MEAS-02 | §14 | K · meter-bias recovery | ≥ 200 seeded replicates; planted 1.25× width control | 90% intervals cover truth at 85–95%; the planted 1.25× width control fails the registered deterministic sharpness rule (§51.8) | M2 | Bias posteriors `ModelledUncalibrated` |
```

P8

```text
| BD-193 | GATE-CORE-13, -15 | Analytic loss-orientation/expected-loss fixtures pass and planted sharpness/refusal controls fail (§51.8), with stochastic exploit comparisons governed by KILL-GYM-HACK (§34.6); monitor false alarms have a Clopper–Pearson upper bound ≤ α |
```

**Script evidence.**

`python3 -I planning/review/R2-reaudit-sims/b_cod1_17_proper_score_controls.py`

```text
Winkler counterexample (alpha=0.10, y=3): [-1,1]=42.0, [-1.25,1.25]=37.5 (inflated wins!)
  CRPS:   honest=0.564190, 1.25x=0.572002 (inflated loses by +0.007812, +1.38%)
  CRPS:   base=0.579010, 1.25x=0.566538 (inflated WINS in expectation!)
GATE-MEAS-02 bonus (200 reps, 1.25x cov=96.02%): P(1.25x falsely passes [85%,95%] band)=27.71%
```

`python3 -I planning/review/R2-stats-integration-sims/probe_revisions.py`

```text
B-17: width 1.25 exceeds fixture tolerance 1.20; monitor UCB 0.06 fails alpha 0.05; honest Brier wins by 1/16 in expectation
```
