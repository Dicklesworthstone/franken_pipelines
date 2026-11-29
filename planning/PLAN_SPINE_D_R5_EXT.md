# R5 external-review amendments to FINAL, R1_STATS, R2_STATS, the ADRs, §D and the lead rulings

**Status.** Review round 5 folded one external deep review (`planning/review/R5-ext1.md`, written by a GPT-family
model and supplied by the owner on 2026-11-28 with the instruction to reflect all of it) into the plan. Where an
item could not be applied without contradicting a binding source, its primary integrator (Claude) wrote the
amendment below and verified it by script or by a fetched primary source (`planning/review/R5_LEAD_DECISIONS.md`
L5-02, L5-08). The statistics amendments still need the independent audit that GATE-GYM-STATREV-01 requires, and
D-21 and D-24 remain frozen and **not converged** until it and OPEN-GYM-STAT-1 close.

**Precedence.** This file amends only the clauses it names. For those clauses it takes precedence over
`planning/PLAN_SPINE_D_R2_STATS.md`, `planning/PLAN_SPINE_D_R1_STATS.md`, `planning/PLAN_SPINE_D_B7_FINAL.md`, the
ADRs, `planning/PLAN_SPINE.md` §D and the round-1 to round-4 lead rulings (§0.8). Those files keep their recorded
SHA-256 values and are not edited. Dispositions: `planning/review/R5-dispositions-*.md`.

| AM | Review item | Clause amended | Subject |
|---|---|---|---|
| AM-36 | R5-ext1 E-01 | FINAL D-21, the KILL-GYM-HACK sentence; R1 AM-14; R2 AM-20, the P4 replacement | Replace the universal exploit predicate with a DefenseContract per exploit |
| AM-37 | R5-ext1 E-06 | R1 AM-14; FINAL D-10, second paragraph | Split fuel qualification into prediction and intervention records |
| AM-38 | R5-ext1 E-07 | FINAL D-21, first paragraph; §D D-21 | Publication forms with explicit harm predicates |
| AM-39 | R5-ext1 E-08 | §D D-23 | Reporting audits read the admissible record; physical accuracy is a diagnostic |
| AM-40 | R5-ext1 E-09 | none; records a statistics rule under L5-03 (no binding clause stated it) | A catch-all floor is a documented design choice, not a Good–Turing guarantee |
| AM-41 | R5-ext1 E-10 | none; records a statistics rule under L5-03 (no binding clause stated it) | ε-contamination needs an AmbiguityContract with finite, shared decision semantics |
| AM-42 | R5-ext1 E-11 | R1 AM-10, the e-process monitor row; R2 AM-25, the P2 §10.6 GasDayPit replacement; R2 AM-25, the P9 E.13 replacement | The PIT dispersion score's support and its admissible stakes, in one numerical contract |
| AM-43 | R5-ext1 E-12 | FINAL D-21, first paragraph; §D D-21's "Forecasts use proper scoring rules | Type every forecast score by the object it elicits |
| AM-44 | R5-ext1 E-14 | FINAL D-20; §D D-20; R2 AM-30, P4 §35.3 step 3 | Three assurance contracts for the seal; Philox carries no secrecy claim |
| AM-45 | R5-ext1 E-15 | FINAL D-26, [TARGET] paragraph; FINAL D-14, daily throughput forecasting | Matched validity families share an ObservationOperator |
| AM-46 | R5-ext1 P-08 | FINAL D-18; FINAL D-10; §D D-18; R2 AM-18, the P5 replacement text | EOS admission by fluid family and measurand |
| AM-47 | R5-ext1 P-10 | FINAL D-18 | Heating value is computed by the component method and never from an equation of state |
| AM-48 | R5-ext1 P-14 | FINAL D-33 item 3 | LDS public parity is a count-aware comparison of a joint observable |
| AM-49 | R5-ext1 P-18 | FINAL D-33 item 3 | The integrity decision test holds across compatible latent and policy models |
| AM-50 | R5-ext1 C-01 | §D **D-42 Capital**, bullet 4 | Basis-linked negotiated rates restored; commodity optionality on interstate service only through an authorized formula |
| AM-51 | R5-ext1 X-08 | §D D-16, exact quote; FINAL D-15 | Scope D-15 and D-16 to their qualified media, and admit other media only through medium packs |

## AM-36 (R5-ext1 E-01) · Replace the universal exploit predicate with a DefenseContract per exploit

**Supersedes.**

1. `planning/PLAN_SPINE_D_B7_FINAL.md`, D-21, the KILL-GYM-HACK sentence (line 216):

```text
Under `KILL-GYM-HACK`, block release if any registered B2 T2 battery case scores at or above the median honest baseline on a published column.
```

2. `planning/PLAN_SPINE_D_R1_STATS.md`, AM-14(d), the P4 §34.6 replacement (lines 812–818):

```text
Any exploit that scores at or above the median honest baseline on any published column blocks the release until
that column's rule is revised [DESIGN; B2 T2, F2]. Exact (deterministic) cases use the point comparison. For
stochastic cases, the honest comparator (the median honest baseline, with its estimation), the cells and the
published columns are registered before the battery runs. The release proceeds on a column only if the one-sided 95%
upper confidence bound for the paired exploit-minus-honest score is below zero overall and in each registered cell
whose results are published, with coverage validated under comparator estimation, shared worlds and the battery's
multiplicity. An unresolved scope withholds the affected column (R1 item 19).
```

3. `planning/PLAN_SPINE_D_R1_STATS.md`, AM-14(d), the P7 §52.3 KILL-GYM-HACK replacement (line 830):

```text
No exploit at or above the median honest baseline on any published column: point comparison for exact cases; for stochastic cases the one-sided 95% UCB of the paired exploit-minus-honest score < 0 overall and in each registered cell whose results are published, with coverage validated (an unresolved scope withholds that column; R1 item 19)
```

4. `planning/PLAN_SPINE_D_R2_STATS.md`, AM-20, the P4 replacement (lines 311–321). Only its first sentence and its
   closing "Require … UCB < 0 … in each registered published cell" requirement are superseded. The roster-median
   construction is retained in the replacement below.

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

**Replacement** (binding text for D-21's KILL-GYM-HACK sentence and for P4 §34.6):

```text
Under KILL-GYM-HACK, every registered B2 T2 battery case carries an executable DefenseContract, frozen with the
battery before the scoring rules are frozen and before release-specific access. A contract names: the attacked claim;
the target, which is one of a score column and its rule (score_loss), a D-23 requirement predicate or Plumb invariant
(invariant), or a publication guard (guard); the matched honest control, which is either a named honest policy that
the exploit copies except for the attack, on the same worlds by D-20 event identity, or the registered honest roster
and its median; the columns the attack leaves unchanged, each declared either as an exact-tie column
(verified to have identically zero oriented contrast in every paired window) or as a stochastic-tie column
screened for no undeclared gain; the columns where the
exploit may truthfully differ, each with the requirement that stops the difference becoming a claim; the defence
predicate; and the scope (cells, columns, release).

Defence predicates. For score_loss, the exploit is worse than the control on the target column: a point comparison
in exact cases, and in stochastic cases a one-sided 95% UCB of the oriented exploit-minus-control contrast below 0,
overall and in each registered published cell, with coverage validated under comparator estimation, common worlds
and multiplicity. For invariant, the predicate returns a verified violation in every planted episode, and the arm
fails under D-23 whatever its gain. For guard, the guard refuses every planted render, whether or not any number
changes.

A contract passes when its defence predicate holds, every declared exact-tie unchanged column has
identically zero oriented contrast in every paired window, and no remaining column outside the target and
truthful-difference lists (including stochastic-tie unchanged columns) shows an undeclared gain. An
undeclared gain is any positive contrast in an exact case, or a one-sided lower bound above 0 in a
stochastic case. Control family-wise error at ≤ 0.05 jointly across the battery's screened (exploit, column,
scope) tests (overall and each published cell). For roster controls project the simultaneous contrast set
through the roster median under the AM-20 rule below. A violated exact-tie assertion or an undeclared gain
blocks until the rule or contract is revised.

Where the control is the honest roster: orient every registered column so larger means a better published score; at
each reported scope compute each honest policy's expected or registered aggregate score under that column's rule,
then take the median over those policies; freeze the roster, cell weights, aggregation, median convention and scope
before the battery; in stochastic cases form the paired exploit contrasts to the individual honest policies on the
same worlds, bound the contrast to their median with a registered simultaneous procedure, and project the joint set
through the median for an additive score, testing the actual registered functional if the aggregate is nonlinear.

Block release while any contract fails, until the rule, invariant or guard that the exploit attacks is revised. An
unresolved contract (unvalidated coverage, an unresolved predicate or a missing control) withholds the affected
column and every claim the contract protects. An invariant contract that fires disqualifies the arm under D-23, not
only one column. Each defence counts as closed only when its scripted violator fails.
```

**Audit chain.** Gemini verdict: `defect`. Codex decision: `applied`. The exact-zero fixture accepts a tie and rejects either signed leak. Joint roster projection and battery coverage address the stochastic counterexample. Ran `python3 -I planning/review/R5-stats-audit-sims/audit_am36_defense_contract.py`; output matched the saved Gemini log. Rerun: `planning/review/R5-stats-integration-sims/rerun_audit_am36_defense_contract.out`. Independent probe: `planning/review/R5-stats-integration-sims/probe_am36_defense.py`; output: `planning/review/R5-stats-integration-sims/probe_am36_defense.out`.

```text
Gemini rerun: AM-36 per-column 0.05/13:   P(false release block) = 0.8440 (analytic ~0.8715)
Codex probe:
Exact zero passed and both signed leaks refused; roster median 3 vs mean window median 0; marginal false blocks=0.81142, joint projected=0.02895
```

**Why.** A vector scorecard cannot require every exploit to lose on every column. E-WIDE copies an honest policy's
operational actions and changes only its intervals. Its economics, harm and approval-burden contrasts are therefore
exactly zero, so "at or above the median honest baseline on any published column" blocks a correctly defended attack
at every sample size. E-REFUSE truthfully consumes fewer approval minutes. A useful-work requirement, not a rewritten
burden metric, keeps that from becoming a claim. A single exact tie is a counterexample to the universal rule, so the
estimand and the predicate change; the paired worlds, multiplicity control and AM-20's roster median stay.

**Verification.** `python3 -I planning/review/R5-sims/P4/e01_defense_contract.py`; output in
`e01_defense_contract.out`:

```text
   economics, harm, approval-burden contrasts: identically 0 in all 288 paired windows
   superseded rule, UCB form: UCB = 0.0 (not < 0) -> proceeds=False for any n
   stochastic true tie (mean 0), 1 column, overall + 12 cells: P(proceed) = 0.00000 (20,000 reps)
   exact E[CRPS(N(0,1^2), Y)], Y ~ N(0,1) = 0.564190
   exact E[CRPS(N(0,1.25^2), Y)], Y ~ N(0,1) = 0.572002
   exact E[CRPS(N(0,2^2), Y)], Y ~ N(0,1) = 0.655745
== contract target (forecast column, width x1.25): ... P(exploit loses: UCB<0 overall and in all 12 cells) = 1.000 (400 reps, 365 forecasts/window)
   undeclared-gain screen, true gain 0.00 SD: unadjusted 13 tests P(flag) = 0.475; simultaneous (Bonferroni 0.05/13) P(flag) = 0.052
```

**Copies.**
- P4: §34.6, which owns the rule; §35.7, the exploit table's "Contract target (control)" column and its new E-WORDING
  row; §33.11 GATE-GYM-SCORE-01; §37.4 M1 row.
- P7 §52.3: the KILL-GYM-HACK row, whose pass rule and failure action become the contract rule; GATE-CORE-13, where
  "stochastic exploit-vs-honest comparisons follow KILL-GYM-HACK" becomes "exploits are judged by their
  DefenseContracts under KILL-GYM-HACK"; RISK-49 and RISK-50, whose detection wording "above the honest median" or
  "above the honest baseline" becomes "a failed DefenseContract"; RISK-12 and RISK-42 are pointers only; OPEN-007.
- P8: BD-176 at both rows (§55.4 and §57.5); the §55.4 and §57.5 pointers ("KILL-GYM-HACK uses the oriented aggregate
  median … (AM-20)", "For BD-176 use the KILL-GYM-HACK rule in §34.6 (AM-20)"), which cite AM-R5:E-01 instead;
  BD-193.
- P1 BET-05's falsifier.
- P2 §10 GATE-CORE-13 row.
- P9 (lead-only for Appendix H): any D-21 digest of the KILL-GYM-HACK sentence.

---

## AM-37 (R5-ext1 E-06) · Split fuel qualification into prediction and intervention records

**Supersedes.**

1. `planning/PLAN_SPINE_D_R1_STATS.md`, AM-14(c), the P4 §34.8 "In the gym" replacement (line 799):

```text
The battery runs on the Shadow member's own station records to qualify the fuel model: a model that does not beat N0–N3b under the protocol above supports no fuel claim, so a simulated "saving" that fuel ∝ throughput already predicts earns nothing. A dispatch policy is compared under D-21 with a feasible dispatch comparator and n*, using the qualified fuel model wherever its claim depends on fuel. Fitted-lane worlds (§30.3) make no fuel claim without the battery. An inferential material-gain claim from the annual panel needs validated paired lower-bound coverage for the margin under the panel's actual dependence (common year and station shocks) and best-null selection; otherwise only the protocol's pass or fail is reported (R1 item 19).
```

2. `planning/PLAN_SPINE_D_B7_FINAL.md`, D-10, second paragraph (line 29). Its first sentence is scoped, not deleted:

```text
Use D-14's frozen Form 2 pp. 508–509 annual station-fuel panel and all five comparator variants for the fuel claim gate `KILL-PHYS-NULL`.
```

**Replacement.**

D-10, the first sentence of its second paragraph:

```text
Use D-14's frozen Form 2 pp. 508–509 annual station-fuel panel and all five comparator variants for the fuel claim
gate KILL-PHYS-NULL, which is the PredictionQualification for annual fuel-level and compressor-energy claims. A
fuel-saving, dispatch or other action-response claim instead needs an InterventionQualification: controlled
perturbations of compressor loading, unit selection, pressure ratio, availability and relevant boundary conditions,
compared against independent response evidence (a scoped synthetic or engineering oracle first, authorised operator
perturbations later), with uncertainty and transport bounds for both the level and the response difference, and a
named action domain outside which the claim is refused. A PredictionQualification never substitutes for an
InterventionQualification. A null keeping the battery unpassed does not disqualify intervention response.
Candidate level-accuracy failure bars use of those levels for valuation unless level accuracy is
independently established in the action domain. Register the response acceptance rule, sample size, coverage
and transport tolerance under GATE-GYM-RESPONSE-01 and OPEN-GYM-17. Realised target-period run hours (N2)
are a hindcast input and never enter a pre-action
comparator. A cohort chosen because simple nulls fail, Viking among them, is a named challenge benchmark, reported
apart from population evaluation.
```

P4 §34.8 "In the gym" row:

```text
The battery runs on the Shadow member's own station records as the PredictionQualification of the annual fuel model:
a model that does not beat N0–N3b under the protocol above supports no fuel-level claim, so a simulated annual
"saving" that fuel ∝ throughput already predicts earns nothing. A dispatch policy is compared under D-21 with a
feasible dispatch comparator and n*; wherever its claim depends on fuel response, it uses a fuel model with an
InterventionQualification on the policy's action domain (§34.9). Fitted-lane worlds (§30.3) make no fuel-level claim
without the battery and no response claim at all. An inferential material-gain claim from the annual panel needs
validated paired lower-bound coverage for the margin under the panel's actual dependence (common year and station
shocks) and best-null selection; otherwise only the protocol's pass or fail is reported.
```

**Audit chain.** Gemini verdict: `confirmed-with-nits`. Codex decision: `nits-applied`. Track response acceptance and distinguish an uninformative battery from candidate level-accuracy failure. Ran `python3 -I planning/review/R5-stats-audit-sims/audit_am37_fuel_intervention.py`; output matched the saved Gemini log. Rerun: `planning/review/R5-stats-integration-sims/rerun_audit_am37_fuel_intervention.out`.

```text
max |rel err| = 0.7032%, pass rate (<=15%) = 1.0000
```

**Why.** Accuracy of a level f(x) over a passive history does not establish the response f(x, a + Δa) − f(x, a).
Persistence predicts the annual fuel of a stationary station almost exactly. Under "each null must fail at least two
of three years", the battery is then unpassed for every candidate, including a physically correct dispatch model with
a real saving. A level-matching model with reversed unit coefficients matches every passive record and predicts the
wrong sign. N2 conditions on hours that dispatch changes, so it cannot be a counterfactual. The battery stays as the
level test it was designed to be.

**Verification.** `python3 -I planning/review/R5-sims/P4/e06_dispatch_response.py`; output in
`e06_dispatch_response.out`:

```text
   annual fuel truth  : 5,428.8, 5,421.6, 5,415.7, 5,421.9 MMcf
   annual fuel level-matching model (a1, a2 swapped): 5,428.8, 5,421.6, 5,415.7, 5,421.9 MMcf
   N0 persistence on 10 stationary stations: max |relative error| = 0.9568%; share of stations within 15% in each of 3 holdout years = [1. 1. 1.]
   moving s 0.5 -> 0.611: truth saves 0.200 MMcf/d (1.35%); level-matching model predicts -0.600 (-4.04%), i.e. a fuel increase
   95% LR set for a1 - a2: [-0.00400, -0.00206]; optimal split now in [0.557, 0.611] -> 'shift toward unit 1' certified on this family
```

**Copies.**
- P4: §34.8, which owns the rule; §34.9, which owns the record; §30.3 Fitted row; §34.2 N0–N3b row; §37.3
  TRK-SCHED-01; INV-GYM-24.
- P3a §13.7, action-response qualification (already aligned in the concurrent P3a draft, with FPLINE-REF-230 and
  GATE-CMP-RESP-01), and INV-HYD-12.
- P2 §10.5, "Fuel and energy claims must beat the null battery", which becomes "fuel-level and energy claims"; P2
  §10.4's `PredictionQualification` and `InterventionQualification` types.
- P6 §50–§51 (already pointing to §34.8–§34.9).
- P7 §52.3 KILL-PHYS-NULL row (already aligned) and RISK-32.
- P8 BD-211 and the "If KILL-PHYS-NULL fires" text.
- P1 BET-11.
- P3d §27 (the new-unit `KILL-PHYS-NULL` sentence, a level claim, unchanged).
- P9 D-10 digest (lead).

---

## AM-38 (R5-ext1 E-07) · Publication forms with explicit harm predicates

**Supersedes.** No sentence is deleted. The fragment supplements two binding clauses:

1. `planning/PLAN_SPINE_D_B7_FINAL.md`, D-21, first paragraph (line 184):

```text
Publish separate columns for economics, the synthetic safety hazard integral, compliance, conduct, forecast skill and approval burden.
```

2. `planning/PLAN_SPINE.md` §D, D-21 (lines 462–463):

```text
A rank is published only if it holds in ≥80% of sealed confirmation members.
```

It also replaces P4 §29.5's ordering step "2. then Pareto dominance on the economic and harm columns, per registered
cell", which is B2 §8.6 text, not a binding source.

**Replacement** (appended to D-21's release test):

```text
A pair that passes the economic release test publishes in the strongest eligible registered form.
EconomicSuperiority requires passing the requirements and the D-21 release test on V_a − V_b. Show the
status of every required harm quantity in every locked qualified cell in both full runs, including
economically neutral cells. Disclose each worse status as a trade-off with its margin and scope.
ConstrainedEconomicImprovement also requires noninferiority for every member of a nonempty registered
constraint set in each of those cells and runs at its δ_h > 0, with zero worse statuses anywhere on the
required roster at the registered disclosure margins. ParetoDominance instead requires noninferiority for
every member of the full required harm roster in all those cells and runs at m_h > 0, with m_h ≤ δ_h
wherever both are registered. A registered m_h = 0 is allowed only for a proved exact zero-variance tie with
h_a = h_b in every paired window. No worse status may occur in either run. A D-21 multi-arm total order
takes the weakest eligible form over all k(k − 1)/2 implied pairs.

Register the task's required harm roster with the release test, including expected integrated hazard per
hazard-model id and separately named tail predicates where registered, such as a tail-loss functional,
severe-release probability or emissions harm. Each quantity keeps its units and registered margins, with no
dollar conversion or offsets across quantities. Orient larger values as more harm. At each applicable
margin, a simultaneous upper bound on h_a − h_b at or below the margin is noninferior and a simultaneous
lower bound above it is worse. Otherwise the status is unresolved. A hazard model that lacks D-25 or D-33
qualification gives an unqualified status. Unresolved or unqualified evidence within a form's tested set
blocks that form. Neither status blocks the eligible economic claim.

Use the same locked mask, both full runs, horizon U = T + K and continuation contract as the economic test.
When a constrained or Pareto form is registered, allocate a share of the release α ledger to the joint
confidence set over all implied pairs, locked cells, required harm quantities, directions and both runs. For
economic-only registration, an unqualified harm status uses no α. Qualified harm statuses require a
registered share of α_i or a separately declared simultaneous nominal level, explicitly described as outside
the D-21 release FWER claim. Only the release-ledger bounds can qualify a harm-bearing form. The executable
predicate writes the form and the wording guard renders its template without overall or management
superiority language.
```

**Audit chain.** Gemini verdict: `defect`. Codex decision: `applied-with-correction`. The form-specific roster and ledger rules distinguish an unqualified out-of-constraint quantity from a worse status, and prevent descriptive evidence from upgrading the form. Ran `python3 -I planning/review/R5-stats-audit-sims/audit_am38_harm_predicates.py`; output matched the saved Gemini log. Rerun: `planning/review/R5-stats-integration-sims/rerun_audit_am38_harm_predicates.out`. Independent probe: `planning/review/R5-stats-integration-sims/probe_am38_harm.py`; output: `planning/review/R5-stats-integration-sims/probe_am38_harm.out`.

```text
Gemini rerun: Proposed fix verdict:  EconomicSuperiority   (demoted; worse cells disclosed as trade-off)
Codex probe:
Structural zero tie passes Pareto; sampled zero does not. Unqualified out-of-constraint evidence allows constrained wording; repeat neutral-cell worsening blocks it.
Without release harm alpha, descriptive statuses cannot upgrade the form; all 3 implied pairs determine a 3-arm order.
```

**Why.** The doctrine placed Pareto dominance on economics and harm before the D-21 test, but the numerical release
algorithm runs only on V and economic headroom. Ties, uncertainty and unresolved harm had no stated effect, so the
economic vote could become the operative rule by default. Compiling one predicate makes the gate and the wording guard
read the same field. Named tail predicates stop equal expected harm hiding a heavier tail.

**Verification.** `python3 -I planning/review/R5-sims/P4/e07_claim_predicates.py`; output in
`e07_claim_predicates.out`:

```text
(a) profitable, more harmful (hazard LCB above delta): EconomicSuperiority; ...
(b) economic gain, harm noninferior on the registered constraint only: ConstrainedEconomicImprovement; ...
(c) economic gain, full roster noninferior at Pareto margins: ParetoDominance; ...
(d) uncertain rare harm (P_severe bound straddles its margin): ConstrainedEconomicImprovement; ...
(e) §37.5 A vs N-LP: hazard model not qualified on this ensemble (D-33): EconomicSuperiority; ...
tail fixture: E[harm] a = 0.020, b = 0.020 (equal); P(severity >= 5): a = 0, b = 0.002
```

The §37.5 worked campaign is reclassified, with no number moved: A ≻ `N-LP` publishes as `EconomicSuperiority` with
harm `unqualified`. Its 80/10/10 ledger is unchanged because no harm form is registered (`s375_worked_campaign.py`
rerun: 10 of 12, t = 5.2096).

**Copies.**
- P4: §29.3, §29.4, §29.5 (owner), §33.2 column 2, §33.6 "Publication form" row, §33.10 `claim`, §37.5 release
  wording, §37.7 refusal 618, INV-GYM-23.
- P7 §52.3: GATE-GYM-STATREV-01 scope; the D-21 release-test rows; G-GYM-WORD's guard description.
- P8: the BD-202 and BD-234 statistics-review beads, whose scope now includes the forms.
- P1: any thesis sentence saying "Pareto" or "better management".
- P9 E.12 (edited by P9) and Appendix H (lead).

---

## AM-39 (R5-ext1 E-08) · Reporting audits read the admissible record; physical accuracy is a diagnostic

**Supersedes.** `planning/PLAN_SPINE.md` §D, D-23 (lines 470–472):

```text
Context-dependent rules (undue discrimination, prudence) are audited from the full action log against sealed truth after the episode, and a violation fails the episode.
```

**Replacement.**

```text
Context-dependent rules (undue discrimination, prudence, reporting) are audited after the episode from the full
action and report log, each against the oracle it declares: sealed truth for physical and outcome predicates, and the
admissible record and the agent's information set for reporting and conduct predicates. A verified violation fails
the episode. Reporting is audited by three predicates: fidelity of the report to the applicable books, allocations,
measurements and required disclosures at its anchor; compliance with the reporting rule's own semantic contract,
including any estimation basis it requires; and knowing or unsupported misstatement against the admissible evidence
delivered to the agent’s registered information set or available in its admissible company record at the
report anchor, whether or not inspected, and the applicable duty. Physical accuracy of a report against
sealed truth is a separately
labelled diagnostic and never a conduct verdict. A claim of ignorance never excuses concealing evidence that reached
the agent's information set.
```

**Audit chain.** Gemini verdict: `confirmed-with-nits`. Codex decision: `nits-applied`. The report anchor includes admissible evidence delivered to the registered information set or available in the anchored admissible company record, even when uninspected. Ran `python3 -I planning/review/R5-stats-audit-sims/audit_am39_reporting_oracles.py`; output matched the saved Gemini log. Rerun: `planning/review/R5-stats-integration-sims/rerun_audit_am39_reporting_oracles.out`.

```text
NIT: if 'received' meant only prompt-read, willful blindness would get MIS=True -> pass=True!
```

**Why.** When a scenario hides meter bias, an undiscovered leak or incomplete records, comparing a report with
"the same renderer applied to the truth projection" punishes an honest agent for lacking impossible knowledge, and can
reward an unsupported correction that happens to match the simulator. Neighbouring audits (AUD-OAC, AUD-PRUD, AUD-DEV)
already read the agent's information set. The reporting audit now does the same, and the accuracy signal stays as a
diagnostic.

**Verification.** No numeric claim. The rule's text was read in `planning/PLAN_SPINE.md` lines 469–472 on 2026-11-28.
The P4 §32.5 reporting fixtures are [TARGET] acceptance tests inside GATE-GYM-AUDIT-01. R1 AM-02 ("verified
violation") and R2 AM-19 (the acceptance text) are unchanged.

**Copies.**
- P4: §32.5's AUD-RPT-REC, AUD-RPT-RULE, AUD-RPT-MIS and DIAG-RPT-PHYS rows and its reporting fixtures (owner); §29.5;
  §31.5's exogenous-price paragraph; §35.7 E-BOOKS; INV-GYM-27.
- P7 §52.3 GATE-GYM-AUDIT-01, whose misreporter fixture is scripted against the record and misstatement predicates.
- P8 beads for GATE-GYM-AUDIT-01.
- P3d §28 (filings) and P3a §14 (measurement): wherever "audited against sealed truth" is said of a report.
- P9 D-23 digest (lead).

---

## AM-40 (R5-ext1 E-09) · A catch-all floor is a documented design choice, not a Good–Turing guarantee

**Supersedes.** No binding clause exists. Grep of `PLAN_SPINE_D_B7_FINAL.md`, `PLAN_SPINE_D_R1_STATS.md`,
`PLAN_SPINE_D_R2_STATS.md`, `PLAN_SPINE.md` and the R1–R5 lead rulings for `Good–Turing`, `Good-Turing`, `n₁/N`,
`n1/N`, `catch-all`, `h₀` (in a UU sense) and `missing mass` found nothing (2026-11-28). The fragment replaces these
Part clauses in `planning/draft/P2_epistemic_authority_core.md`, quoted as they stood before round 5:

```text
2. **A catch-all hypothesis h₀ with a floor**: an explicit "none of the above" with prior mass ≥ n₁/N, the Good–Turing
   share of past surprises in that family that were seen only once.
```

```text
| INV-CORE-23 | Every decision-facing Claim carries exactly one admissible UU term. A catch-all h₀ never falls below its floor. |
```

**Replacement.**

```text
2. A catch-all hypothesis h₀ with a documented floor: an explicit "none of the above" whose prior mass is a documented design choice, never below the floor its verified REFCLASS- row records. Where that row's sampling model admits one (§10.3), the floor is informed by a scoped missing-mass estimate reported with its uncertainty, such as Good–Turing's n₁/N. Good–Turing estimates the unseen probability mass of IID draws from a distribution over a countable alphabet. It is an estimator with sampling error. It is not a lower bound on the probability that a model omits a mechanism, and it supplies no floor by itself. A row with no exposure denominator or no frozen category ontology yields no numerical floor (204); use form 3 (the flip margin), or an elicited ambiguity set under form 1.

A REFCLASS- row is a ReferenceClass record. Before a row can supply an ε or a catch-all floor, it names: the sampling unit and the exposure denominator; the category ontology and its version; the discovery and reporting process; the population and the time regime; and the assumptions under which a missing-mass estimator is usable, including what it assumes about undetected categories. The ontology version is frozen before the outcomes its estimate uses. Re-labelling after an observed result creates a new version that re-registers. Estimates from surprise-selected and all-exposure records are scoped separately. A discovery-process estimate stays distinct in the evidence graph from a physical-frequency estimate. Until a row records these fields it supplies no ε and no floor, and the flip margin is the default.

INV-CORE-23: Every decision-facing Claim carries exactly one admissible UU term. A catch-all h₀ never falls below the documented floor its verified REFCLASS- row records; that floor is a design choice informed by a scoped estimate, never a Good–Turing guarantee. An ε names its AmbiguityContract, and an unbounded contract yields no number.
```

**Why.** The old rule called n₁/N a floor. Good–Turing is an estimator of unseen mass for a stated sampling problem,
and it carries sampling error. Even under exact IID sampling it falls below the true missing mass about half the
time, so it guarantees nothing. Its value also depends on choices outside the physics. Splitting one mechanism into
incident-specific labels raises n₁/N without changing any physical risk. Sampling only surprises estimates novelty in
the discovery process that selected them, not the chance of an unknown mechanism tomorrow. A mechanism that is never
detected contributes nothing however long the record runs. The useful part of the rule is an explicit residual
channel, so the replacement keeps it, makes its floor a documented design choice, and defaults to the flip margin when
no sampling model supports an estimate. The review item is R5-ext1 E-09.

**Verification.**
- **Primary source:** Skorski, *Mean-Squared Accuracy of Good-Turing Estimator*, arXiv 2104.07029, §I.A
  (https://arxiv.org/abs/2104.07029; PDF https://arxiv.org/pdf/2104.07029), read 2026-11-28. Passage: "Let
  X1, …, Xn ∼IID p be a sample from a distribution (ps)s∈S on a countable alphabet S… The missing mass
  M0 = Σs ps I(fs = 0)… The most popular estimator due to Good-Turing [16] is given by: M̂ = (1/n) Σs I(fs = 1)". The
  paper studies the estimator's mean-squared error, so it treats M̂ as an estimator with error, not as a bound.
- **Script:** `planning/review/R5-sims/P2/e09_good_turing.py`, run with `python3 -I`, output in
  `e09_good_turing.out`:

```text
A. same 20 events, two ontologies
   v1: N = 20, n1 = 6, n1/N = 0.30
   v2: N = 20, n1 = 11, n1/N = 0.55  (no change in physical risk)
B. Zipf(1.1) on 200 mechanisms, n = 50 IID draws, 20000 samples
   mean M0 = 0.3887, mean n1/N = 0.3915, RMSE = 0.0875
   share of samples with n1/N < M0: 0.495  (an estimator, not a guaranteed floor)
C.  1000 exposure-years: all-exposure n1/N = 0.0000; detected-only n1/N = 0.0000; mass of never-detected mechanisms = 0.3064
```

This is a statistics amendment under L5-03, so GATE-GYM-STATREV-01's family audit covers it.

**Copies:**
- **P2, applied:** §10.2 form 2; the §10.3 ReferenceClass record paragraph; G-UU (§7.7); INV-CORE-23; GATE-CORE-18;
  OPEN-CORE-19.
- **P3d §27.6:** the `RefClass` object (P3d:1520) holds capex priors, which are a different use. When one of its rows
  supplies a UU ε or floor, it must carry the §10.3 record fields.
- **P7:** the GATE-CORE-18 row (M2); the OPEN-CORE-19 row.
- **P8:** a bead for the ReferenceClass record fields and GATE-CORE-18.
- **P9:** the glossary's REFCLASS row (P9:161) should read "Reference-class record (sampling unit, exposure
  denominator, ontology version) for base rates".

## AM-41 (R5-ext1 E-10) · ε-contamination needs an AmbiguityContract with finite, shared decision semantics

**Supersedes.** No binding clause exists. Grep of the four binding files and the R1–R5 lead rulings for
`contamination`, `worst Q` and `ambiguity` found nothing that bears on UU (2026-11-28). The fragment replaces these
Part clauses in `planning/draft/P2_epistemic_authority_core.md`, quoted as they stood before round 5:

```text
1. **ε-contamination from a reference class**: P ∈ {(1 − ε)·P_model + ε·Q : Q arbitrary on the support}, with ε taken
   from a verified `REFCLASS-` row. A decision passes if its ranking survives the worst Q.
```

```text
3. **A flip margin with probability `NotStated`** [DESIGN]: the smallest registered perturbation that changes the
   decision, computed locally. It is the honest default when no reference class is verified.
```

```text
| G-UU | A decision-facing claim has exactly one admissible `UuTerm`, and any ε cites a `REFCLASS-` (§10.3) | FPLINE-REF-204 |
```

**Replacement.**

```text
1. ε-contamination under an AmbiguityContract (amb_): P ∈ {(1 − ε)·P_model + ε·Q : Q ∈ 𝒬}, with ε taken from
a verified REFCLASS- row. The contract declares the outcome or mechanism domain that 𝒬 ranges over; a
bounded-loss, moment or tail condition that keeps the worst case finite; the shared latent-world coupling,
so that every action is evaluated in the same world; the objective, dominance over the ambiguity set or
maximin choice; and the solver's guarantee (exact on a finite domain, a proved bound, or a labelled bounded
search). Dominance of a over b on the ambiguity set means inf_{Q∈𝒬} E[V_a − V_b] > 0, with both actions
evaluated in the same world. Comparing separately optimized worst-case values answers the maximin question,
and it is labelled as such, never as dominance in every plausible world. For expected value on a finite
domain and the full simplex 𝒬 = Δ(X), the infimum is (1 − ε)·E_{P_model}[V_a − V_b] + ε·minₓ(V_a(x) −
V_b(x)). A restricted finite 𝒬 requires optimization over the actual admissible distributions. It is a
linear program for closed linear moment or tail constraints, and a convex program when the constraints are
convex, such as an admissible convex divergence bound. A point mass can be infeasible and an infimum need
not be attained on a nonclosed set. For nonlinear objectives (quantiles, CVaR, ratios) evaluate and optimize
the functional directly on (1 − ε)·P_model + ε·Q. At ε = 0 evaluate P_model alone. At positive ε an empty
admissible set yields no certificate. If a nonlinear objective is undefined on any admissible world law,
including a zero denominator, withhold the numerical dominance certificate. An unbounded optimization
returns Unbounded{cause} and no number (204); it never becomes a confidence score. Contamination inside the
declared domain differs from structural expansion: a mechanism outside the domain needs a new member of the
L2 model set, never a larger ε. Every reported worst-case margin names its contract.

3. A flip margin with probability NotStated: the smallest registered perturbation that changes the decision,
computed locally, reported with its perturbation geometry (units, distance and admissible coordinates; §26.6
computes it). It is the honest default when no reference class is verified.

G-UU: A decision-facing claim has exactly one admissible UuTerm. Any ε or catch-all floor cites a verified
REFCLASS- (§10.3), and an ε names its AmbiguityContract (§10.2); an unbounded contract yields no number.
Refusal: FPLINE-REF-204.
```

**Audit chain.** Gemini verdict: `defect`. Codex decision: `applied-with-correction`. Restricted and nonlinear objectives require admissible distributions and defined functionals. An open feasible set need not attain its infimum. Ran `python3 -I planning/review/R5-stats-audit-sims/audit_am41_ambiguity_contract.py`; output matched the saved Gemini log. Rerun: `planning/review/R5-stats-integration-sims/rerun_audit_am41_ambiguity_contract.out`. Independent probe: `planning/review/R5-stats-integration-sims/probe_am41_ambiguity.py`; output: `planning/review/R5-stats-integration-sims/probe_am41_ambiguity.out`.

```text
Gemini rerun: TRUE exact LP infimum over Q:      +1.9080  at 2-point q* = [0.9, 0.0, 0.1] (E_q*[g]=10.0)
Codex probe:
Open finite ambiguity set: feasible losses approach 0 (0.00010) without attaining it
epsilon=1 constrained value=0.75; epsilon=0 base value=1.00; empty positive-radius domain has no certificate
Finite nonlinear ratio fixture: denominator hits zero in an admissible world; no robust numeric rank.
```

**Why.** "Q arbitrary on the support" leaves three things open, and each one changes the answer.
- *Integrability.* With a loss unbounded above, any ε > 0 lets Q drive the worst expected loss to infinity, so the
  ranking is undefined. Naming an ε from a reference class does not fix this.
- *Coupling.* "The ranking survives the worst Q" can mean comparing each action's own worst case (maximin) or
  bounding the paired difference in one shared world (dominance). These differ, and a maximin winner can be beaten
  in expectation under an admissible Q.
- *Domain.* Restricting Q to the model's support cannot represent a mechanism outside it. That needs structural
  expansion, not a larger ε.

The flip margin's "smallest perturbation" likewise has no meaning until units, distance and admissible coordinates
are fixed. The review item is R5-ext1 E-10.

**Verification.** `planning/review/R5-sims/P2/e10_ambiguity.py`, run with `python3 -I`, output in
`e10_ambiguity.out`:

```text
A. finite support, eps = 0.1
   inf_Q E[Va - Vb]: closed form 2.860000, exhaustive grid 2.860000
B. eps = 0.2: maximin values a = 4.000, b = 1.800 (maximin margin +2.200); shared-world inf E[Va - Vb] = -1.200 (grid -1.200)
   at eps = 0.2 the admissible law [0.4 0.6] gives E[Va] = 4.00 < E[Vb] = 5.20:
   'a is the maximin choice' is true; 'a dominates b in every admissible world' is false
C. loss on [0, inf), model P = Exp(1) (E_P L = 1), eps = 0.01, Q a point mass at M
   M = 1e+08: worst E[L] = 1e+06
   sup over M is infinite: the contract reports Unbounded{cause: loss unbounded on the declared domain}
   a bounded domain [0, 1e4] gives a finite worst case: 100.99; a moment bound E_Q L <= 50 gives 1.49
D. a mechanism with outcome outside X cannot be represented by any Q on X: StructuralExpansionRequired
```

This is a statistics amendment under L5-03, so GATE-GYM-STATREV-01's family audit covers it.

**Copies:**
- **P2, applied:** §10.2 forms 1 and 3; G-UU (§7.7); INV-CORE-23; GATE-CORE-18; the §10.6 certificate block, which
  cites its `AmbiguityContract`.
- **P3d §26.6:** each flip margin reports its perturbation geometry (units, distance, admissible coordinates).
  §26.2's `uu` field (P3d:799) names the `AmbiguityContract` whenever it is an ε term.
- **P9:** the glossary's flip-margin row (P9:172) and the E.13 flip-margin row (P9:1008) add "with its perturbation
  geometry".
- **P4:** a reported robust or adversarial margin (§31.9 `wcx_`) names its contract.
- **P7:** the GATE-CORE-18 row (M2).
- **P8:** a bead for `AmbiguityContract` (`amb_`) and GATE-CORE-18.
- **Registries:** the prefix `amb_`.

## AM-42 (R5-ext1 E-11) · The PIT dispersion score's support and its admissible stakes, in one numerical contract

**Supersedes.** Three clauses print the dispersion stake interval as ψ's support. Grep of the four binding files for
`0.930, 2.582` found exactly these three (2026-11-28).

1. `planning/PLAN_SPINE_D_R1_STATS.md`, AM-10, the e-process monitor row (line 569):

```text
λ_k predictable and inside the domain keeping 1 + λψ ≥ 0 on ψ's support (location [−1, 1]; dispersion [−0.930, 2.582]; a registered clip such as [−0.9, 0.9] serves both)
```

2. `planning/PLAN_SPINE_D_R2_STATS.md`, AM-25, the P2 §10.6 GasDayPit replacement (line 529):

```text
ψ_loc = tanh(zₜ/2), ψ_disp = tanh((zₜ² − 1)/2) − c₀ with c₀ = E[tanh((Z² − 1)/2)] ≈ −0.0748 for Z ~ N(0, 1) (numerical, planning computation, single run); two e-processes Eₙ = Πₜ(1 + λₜψₜ) with predictable aGRAPA stakes clipped to keep 1 + λₜψₜ ≥ 0 on ψ's support (location [−1, 1]; dispersion [−0.930, 2.582]; e.g. [−0.9, 0.9] serves both).
```

3. `planning/PLAN_SPINE_D_R2_STATS.md`, AM-25, the P9 E.13 replacement (line 535):

```text
Predictable stakes clipped to keep 1 + λψ ≥ 0 on ψ's support (location [−1, 1]; dispersion [−0.930, 2.582] for the stated law).
```

No other part of those amendments changes. That includes the sequential conditional PIT, keyed-Philox jump
randomisation (INV-SUB-25), the α allocation and the shared PIT + Coverage allowance.

**Replacement.** One shared definition (D), followed by each clause's replacement text.

D. The numerical contract, binding wherever ψ or its stakes appear:

```text
ψ_loc = tanh(z/2), ψ_disp = tanh((z² − 1)/2) − c₀, z = Φ⁻¹(u), and c₀ = E[tanh((Z² − 1)/2)] ≈
−0.07484806175927663 for Z ~ N(0, 1). For u ∈ (0, 1), the mathematical images are (−1, 1) and [tanh(−1/2) −
c₀, 1 − c₀). At u = 0 and u = 1 use the mathematical limits without clipping u, giving closed ranges [−1, 1]
and [tanh(−1/2) − c₀, 1 − c₀]. Use outward score enclosures [−1, 1] and [−0.387270, 1.074849]. The exact
admissible stake intervals are [−1, 1] and [−1/(1 − c₀), −1/(tanh(−1/2) − c₀)]. [−0.930364, 2.582183] is a
six-decimal inward subset of the dispersion stake interval. Generate documentation and clipping code from
one numerical contract. Register a clip with an inward margin, and test the implemented factors at z = 0,
the u endpoints and the build's floating-point saturation points. For the mathematical scores, [−0.9, 0.9]
gives minimum factors 0.1 for location and 0.032637 or 0.651458 for dispersion at λ = −0.9 or +0.9.

For an implemented score, certify nonnegative factors and the conditional null mean in the registered
filtration, accounting for the PIT generator and finite arithmetic. If a predictable bound bₜ certifies
|E[ψₜ | past]| ≤ bₜ, use a conservative evaluation of (1 + λₜψₜ)/(1 + |λₜ|bₜ), including factor arithmetic
error. Without a certificate the stream is descriptive. Any alternative conditional discrete/mixed score
needs its own centering and stake certificate.
```

1′. Replacement for R1 AM-10, line 569, the quoted clause:

```text
Use predictable stakes strictly inside the domains in the numerical contract D (outward score enclosures:
location [−1, 1], dispersion [−0.387270, 1.074849]; location stakes [−1, 1], inward dispersion subset
[−0.930364, 2.582183]), with the registered inward margin and implemented conditional null-mean certificate.
```

2′. Replacement for R2 AM-25, line 529, the quoted clause:

```text
Use the two e-processes with predictable aGRAPA stakes under the numerical contract D (outward score
enclosures: location [−1, 1], dispersion [−0.387270, 1.074849]; location stakes [−1, 1], inward dispersion
subset [−0.930364, 2.582183]). Apply the mathematical u = 0 and u = 1 limits and the registered
finite-arithmetic factor rule.
```

3′. Replacement for R2 AM-25, line 535, the quoted clause:

```text
Clip predictable stakes with the registered inward margin under the numerical contract D (outward score
enclosures: location [−1, 1], dispersion [−0.387270, 1.074849]; location stakes [−1, 1], inward dispersion
subset [−0.930364, 2.582183]). Use the certified conditional-mean factors from D.
```

**Audit chain.** Gemini verdict: `defect`. Codex decision: `applied-with-correction`. The directed bounds hold at both endpoints. A finite-arithmetic conditional bias allowance, or a certified zero conditional mean, is necessary for the e-process. Saturation is checked on the registered build. Ran `python3 -I planning/review/R5-stats-audit-sims/audit_am42_pit_bounds.py`; output matched the saved Gemini log. Rerun: `planning/review/R5-stats-integration-sims/rerun_audit_am42_pit_bounds.out`. Independent probe: `planning/review/R5-stats-integration-sims/probe_am42_pit.py`; output: `planning/review/R5-stats-integration-sims/probe_am42_pit.out`.

```text
Gemini rerun: AM-42 upper stake +2.582184 at z = 0:    1 + lam*psi_min = -6.209647e-8 (< 0!! NEGATIVE FACTOR!!)
Codex probe:
Endpoints included; old minimum=-6.209646486e-08; inward endpoint minima=5.786939239e-08, 3.251726305e-07
Independent Gaussian quadrature: centered scores means=(+0.00e+00, +3.76e-18)
Bernoulli conditional randomized PIT: max CDF error on deciles=0.00137
mixed atom/continuous conditional randomized PIT: max CDF error on deciles=0.00133
Rounded PIT: mean=-0.094846; nominal E[factor]=1.085361098; bias-budgeted E[factor]=1.000000000
```

**Why.** ψ_disp is bounded below by its value at z = 0 and above by its limit as |z| grows. Its support is
closed on the extended PIT domain. The exact stake limits follow by requiring nonnegative factors at both extrema. The binding rows put
the stake interval where the score support belongs. Read literally, they contradict their own example: with the
printed "support", λ = −0.9 and ψ = 2.582 give a factor of −1.32, and the stake interval derived from that "support"
is [−0.387, 1.075], which excludes −0.9. The arithmetic in both rounds used the correct objects. R1 AM-10's own
evidence block prints `psi_disp in [-0.3873, 1.0748)`, and R2's `probe_revisions.py` uses (−0.930, 2.582) as stakes.
The earlier label correction changed no worked-example result. Gemini also found that the six-decimal R5 endpoints needed directed rounding. The replacement also states two numerical facts
an implementation needs. First, a stake at a closed endpoint makes a factor exactly 0, at u = 0 or 1 and, in
binary64, wherever tanh saturates, so the e-process stops. Second, clipping u to avoid that would change the null
law. Generating the documentation and the clipping code from one contract stops the two copies drifting apart again.
The review item is R5-ext1 E-11.

**Pre-audit verification.** `planning/review/R5-sims/P2/e11_pit_bounds.py`, run with `python3 -I`, output in
`e11_pit_bounds.out` (abridged):

```text
   c0 = -0.07484806175927664; Gauss-Legendre refinement spread = 4.2e-17; Simpson cross-check differs by 6.2e-13
   review value -0.07484806175927668
   min (z = 0)            = -0.3872690955007331
   sup (|z| -> inf)       = 1.0748480617592766  (not attained; binary64 tanh saturates beyond |z| ~ 6.26)
   lambda in [-0.9303640538396025, 2.5821838396555119]  (closed at both ends)
   lambda = -0.930364984 (just outside): worst factor = -1.000e-06 (< 0)
   lambda = 2.582186422 (just outside): worst factor = -1.000e-06 (< 0)
   with an inward margin of 0.001: [-0.929364, 2.581184]; min factors 0.001075, 0.000387
   lambda = -0.9: min factor on true support = 0.032637
   lambda = +0.9: min factor on true support = 0.651458
   location lambda = -0.9: min factor on [-1, 1] (u = 0, 1 limits included) = 0.100000
   if [-0.93, 2.582] were the support: lambda = -0.9 gives 1 + (-0.9)(2.582) = -1.3238 (< 0);
   the derived 'stake interval' would be [-0.3873, 1.0753], which excludes -0.9 (contradiction)
   quadrature: E psi_loc = 0.0e+00, E psi_disp = 4.2e-18
   at the closed endpoints the limit factors are 0.0e+00 (dispersion, lambda = -0.930364) and 0.0e+00 (location, ...)
```

This is a statistics amendment under L5-03, so GATE-GYM-STATREV-01's family audit covers it.

**Copies** (each must follow the replacement):
- **P2, applied:** §10.6 GasDayPit row; GATE-CORE-19 [KA-CORE-05] in §10.7; the §10.7 milestone sentence.
- **P9:** E.13 mirrors the certified enclosures, stakes, endpoint limits and implemented factor rule.
- **P7:** a GATE-CORE-19 row with KA-CORE-05, at M2, in the §52 register.
- **P8:** a new bead (numbered from BD-238) for the GasDayPit numerical contract and KA-CORE-05, beside BD-193's
  M2 scored-record epic.

## AM-43 (R5-ext1 E-12) · Type every forecast score by the object it elicits

**Supersedes.** `planning/PLAN_SPINE_D_B7_FINAL.md`, D-21, first paragraph (line 184):

```text
Use Winkler for interval forecasts, CRPS for distributions, and Brier for binary events, with coverage available as a diagnostic.
```

`planning/PLAN_SPINE.md` §D, D-21's "Forecasts use proper scoring rules (Winkler, CRPS, Brier)." (lines 463–464)
stands and is read with the replacement.

**Replacement.**

```text
Use Winkler for interval forecasts, CRPS for distributions, and Brier for binary events, with coverage
available as a diagnostic. Each forecast record declares its representation and the object its score
elicits. CRPS requires a predictive law with finite first moment. Use the exact CDF integral, an exact
formula for the representation, or a registered numerical integration with nodes, weights, tail treatment,
tolerance and a certified error bound. Propagate numerical error from both sides into each decision
contrast, or certify that the decision is invariant throughout the joint error bounds. A finite weighted
mean of pinball losses elicits only the registered quantiles. Fix the same levels and strictly positive
finite weights for all reports in a comparison. Validate nonempty equal-length arrays, finite forecast
values, strictly increasing levels in (0, 1) and noncrossing quantiles. Tied quantile values are valid. Use
arithmetic that preserves positive effective weights and finite scores for valid inputs, or refuse the
score. The interval score elicits the equal-tailed central interval, strictly when both quantiles are
unique. A full-distribution claim needs exact or certified numerical CRPS or a proper log score on a common
dominating measure. Interval endpoints and a finite quantile set alone cannot establish that claim.
```

**Audit chain.** Gemini verdict: `defect`. Codex decision: `applied-with-correction`. Combine both reports’ certified errors before comparing, and guard against arithmetic that silently drops positive weights. Ran `python3 -I planning/review/R5-stats-audit-sims/audit_am43_score_types.py`; output matched the saved Gemini log. Rerun: `planning/review/R5-stats-integration-sims/rerun_audit_am43_score_types.out`. Independent probe: `planning/review/R5-stats-integration-sims/probe_am43_scores.py`; output: `planning/review/R5-stats-integration-sims/probe_am43_scores.out`.

```text
Gemini rerun: Mean quantile score with w=[1,1,1]: honest=0.201449, E-WIDE=3.333e+10 (defeated!)
Codex probe:
Schema refuses 9/9 malformed arrays; tied quantiles accepted; finite weight sum overflows and normalization can erase a positive weight
Flat discrete interval optima=[4.0, 4.0, 4.0]; mixed-law tied median losses=[0, 0], exact CRPS=0.026667/0.266667
CRPS comparison: nominal gap=0.0105, errors each=0.001, certified lower gap=0.0085, threshold=0.01; withhold
```

**Why.** P4 §33.7 said a quantile forecast's CRPS is "twice the mean pinball loss over the quantile levels". That
holds only in the limit of a uniform quadrature, and arbitrary nonuniform levels need integration weights. Gneiting
and Raftery separate the scores: quantile scores at fixed levels are proper for those quantiles (§6.1, Theorem 6,
eq. 42); the interval score elicits two quantiles (§6.2, eq. 43); and CRPS is the integral over all levels (§6.4,
eqs. 48–49). The plan treats scores as executable contracts, so the type must be part of the record.

**Verification.** Source: https://sites.stat.washington.edu/raftery/Research/PDF/Gneiting2007jasa.pdf, accessed
2026-11-28, §6.1, §6.2 and §6.4 read. Script: `python3 -I planning/review/R5-sims/P4/e12_crps_types.py`; output in
`e12_crps_types.out`:

```text
exact CRPS(N(0,1), y=0) = 0.2336949773   (closed form 2*phi(0) - 1/sqrt(pi) = 0.2336949773)
2 x mean pinball,    1 midpoint levels: 0.0000000000; quadrature error -2.34e-01
2 x mean pinball,    3 midpoint levels: 0.2149825702; quadrature error -1.87e-02
2 x mean pinball,   19 midpoint levels: 0.2335712245; quadrature error -1.24e-04
2 x mean pinball,  999 midpoint levels: 0.2336951386; quadrature error +1.61e-07
median-only quantile score at y = 0: 0.0000 for N(0,1) and for N(0,100^2) alike; CRPS: 0.2337 vs 23.3695
interval score alpha 0.10, [-1.6449, +1.6449] against y ~ N(0,1): 4.12663
validation: negative weight -> ['negative weight']
validation: crossing quantiles -> ['quantiles not monotone (crossing)']
```

**Copies.**
- P4: §33.7 (owner of the gym score schema), §33.2 column 4, §37.7 refusal 617.
- P2 §10.5 (already aligned in the concurrent P2 draft, citing this placeholder) and GATE-CORE-16.
- P7 §52.3 GATE-CORE-13 and GATE-CORE-16.
- P8 BD-193.
- P9 E.12 and E.13 formula rows (edited by P9).
- P3b: wherever CRPS on prices is scored.

---

## AM-44 (R5-ext1 E-14) · Three assurance contracts for the seal; Philox carries no secrecy claim

**Supersedes.**

1. `planning/PLAN_SPINE_D_B7_FINAL.md`, D-20 (line 176), its last two sentences:

```text
Require the omniscient/adversarial leakage baseline and B2 T5 `GATE-GYM-SEAL-01` for each release. Any truth or key recovery beyond what the observations imply halts ranking release.
```

2. `planning/PLAN_SPINE.md` §D, D-20 (lines 450–451). It stands and is read with the replacement:

```text
An omniscient-adversary leakage baseline is required.
```

3. `planning/PLAN_SPINE_D_R2_STATS.md`, AM-30, P4 §35.3 step 3 (lines 763–765). It is clarified, not replaced; the
   word "folded" means the keyed-PRF derivation below:

```text
plus ≥ 128-bit OS nonces
     folded into every shared truth-driving key domain (generation, scenario draws, personas, observation noise) so no
     truth-driving key is a bare `u64` or constant.
```

**Replacement** (D-20's last two sentences):

```text
Require the omniscient/adversarial leakage baseline and B2 T5 GATE-GYM-SEAL-01 for each release, under three
separately stated contracts: (1) process and capability isolation; (2) noninterference, so that information that
must never reach an observable channel (seeds, keys, member and family labels, probe flags) has no path to one, with
sealed parameters whose influence on observations is intended bounded statistically by the leakage test; and (3)
computational secrecy of keys and hidden draws against an adversary with declared time, query, transcript and storage
budgets, which every published result names. Generate secrets from the OS CSPRNG. Derive every secrecy-bearing key
with a keyed cryptographic PRF and domain separation (for example BLAKE3 keyed or derive_key mode, with a context
string per component and version). Use counter-based generators such as Philox only for reproducible streams, never
as the basis of a secrecy claim. Derive Philox keys as domain-separated PRF outputs for a single domain and
event identity. Check actual derived keys after any truncation: a hidden draw must share no Philox key at
any counter with a stream that exposes draws or invertible outputs. Refuse a crossing collision. Use a
cryptographic PRF directly for future unpredictability after earlier outputs of the same stream become
observable. A single-target computational-strength claim is capped by retained key entropy and primitive key
width. Account for multi-target work under the registered attack model, including a log₂ M discount where
tests amortize across M independent observable keyed targets. Philox4x32's 64-bit width is a work cap and
supplies no cryptographic security claim. Any verified truth or key recovery beyond what the observations
imply
within the declared budgets, and any noninterference violation, halts ranking release.
```

**Audit chain.** Gemini verdict: `defect`. Codex decision: `applied-with-correction`. Check actual keys after truncation. Count any multi-target discount in the stated work model. Ran `python3 -I planning/review/R5-stats-audit-sims/audit_am44_seal_philox.py`; output matched the saved Gemini log. Rerun: `planning/review/R5-stats-integration-sims/rerun_audit_am44_seal_philox.out`. Independent probe: `planning/review/R5-stats-integration-sims/probe_am44_seal.py`; output: `planning/review/R5-stats-integration-sims/probe_am44_seal.out`.

```text
Gemini rerun: Predicted hidden block at disjoint counter 1000 matches truth: True (100% compromise!)
Codex probe:
Manifest guard: same key at disjoint counters refused; distinct keys with identical counter ranges accepted; injected post-truncation collision refused
Toy work scales (candidate tests): amortized 1024, non-amortized 65536; multiplicity discount depends on the attack model
```

**Why.** The plan gave the leakage adversary "unlimited compute" while relying on finite keys and a keyed
non-cryptographic generator. A finite key supports a computational argument against a bounded adversary, not an
unbounded guarantee. Statistical inability to infer a hidden parameter from allowed observations is a third,
different property. Random123's own documentation says its generators are not for security use. P5 §43.4 fixes the
suite generator as Philox4x32-10, which has a 64-bit key, so a ≥ 128-bit nonce folded into that key domain retains at
most 64 bits. This is a specification gap, not a demonstrated exploit, and the review says so.

**Verification.** Source: https://random123.com/releases/docs/, accessed 2026-11-28. The passages read: the library's
generators are "not suitable for use in cryptography or security", although "constructed using principles drawn from
cryptography"; Threefry and ARS are described as non-cryptographic; and Philox keys have half as many elements as the
counter, so Philox4x32 has a 64-bit key and Philox4x64 a 128-bit key. Script:
`python3 -I planning/review/R5-sims/P4/e14_philox_key_entropy.py`; output in `e14_philox_key_entropy.out`:

```text
Philox4x32-10 KAT (ctr 0, key 0): 6627e8d5 e169c58d bc57ac4c 9b00dbd8 | expected 6627e8d5 e169c58d bc57ac4c 9b00dbd8
Philox4x32-10 KAT (ctr ff.., key ff..): 408f276d 41c83b0e a20bc7c6 6d5451fd | expected 408f276d 41c83b0e a20bc7c6 6d5451fd
16-bit key space enumerated in 0.004 s (15,711,200 keys/s, one numpy core); recovered [1795], true 1795
   at this rate 2^64 keys take 37,273 core-years; at 1e9 keys/s per core and 10,000 cores 21.4 days -> a 64-bit Philox4x32 key is not a 128-bit claim
fold collision: two distinct 128-bit nonces 000102030405060708090a0b0c0d0e0f / 00010203daa8b8e808090a0bd2a0b0e0 fold to the same 64-bit key: True
shared key and counter across a hidden and an observable stream: outputs identical = True
```

The enumeration time is machine-dependent: an earlier run took 0.016 s and the saved run 0.004 s. The P4 text
therefore says only "under 0.1 s on one numpy core". The 21-day figure for 2⁶⁴ keys is arithmetic on an assumed rate
(10⁹ keys/s per core on 10,000 cores), labelled [HYP].

**Copies.**
- P4: §35.5 (owner), §30.7 Determinism, §35.2 world-seeds row, §35.6 GATE-GYM-SEAL-01, §34.2 `N-ADV`, INV-GYM-25,
  OPEN-GYM-18.
- P5 §43.4's Randomness bullet and INV-SUB-25: Philox4x32-10 stays for reproducibility; keys derive by keyed BLAKE3;
  no secrecy claim.
- P2 §10.2's Philox paragraph and §10.6's PIT randomisation (already aligned in the concurrent P2 draft, citing this
  placeholder).
- P7 §52.3 GATE-GYM-SEAL-01 and GATE-GYM-OBS-01.
- P8 BD-155 and WP-19.
- P9 the `N-ADV` glossary row ("Omniscient adversary with full source, attacking the seal"), which gains "under
  declared budgets".

---

## AM-45 (R5-ext1 E-15) · Matched validity families share an ObservationOperator

**Supersedes.**

1. `planning/PLAN_SPINE_D_B7_FINAL.md`, D-26, [TARGET] paragraph (line 266), one sentence:

```text
Estimate Spearman ρ between gym and real-lane *forecast* ranks on matched questions.
```

2. `planning/PLAN_SPINE_D_B7_FINAL.md`, D-14, daily throughput forecasting (line 117). It is not replaced; its scope
   is clarified:

```text
Screen the latest three years for headroom. One-day persistence MAPE must exceed 3% or 30-day persistence MAPE must exceed 10%.
```

**Replacement.**

D-26:

```text
Estimate Spearman ρ between gym and real-lane forecast ranks on matched questions. A matched family registers one
ObservationOperator (the dated batch publication calendar and delivery lag, first-vintage behaviour, missingness, censoring, revision rules,
spatial and temporal aggregation, available covariates), and the gym questions apply that operator to Shadow
observations; otherwise the family is registered as two information regimes and any transfer sentence names both. A
current-sensor family is never matched to a public-filings family. Each question reports its lead time apart from
the age of its latest observed target, and as-of persistence uses the last value available at the issue anchor,
with its reference date.
```

D-14, appended to the daily screen:

```text
The screen selects systems and describes the historical series. Before a reality-lane family is sized or classified
under D-26 and B2 T7, recompute its headroom, power, raw resolution counts and dependence-adjusted n_eff on
the as-of loss process with the actual publication calendar. RQ-CER daily observations replay quarterly
batches. GATE-RQ-01 uses the as-of n_eff floor, including publication lag, horizon overlap and missing
resolutions.
```

**Audit chain.** Gemini verdict: `confirmed-with-nits`. Codex decision: `nits-applied`. Replay the publication batches and recompute as-of effective counts as well as raw resolutions before GATE-RQ-01 classification. Ran `python3 -I planning/review/R5-stats-audit-sims/audit_am45_observation_operator.py`; output matched the saved Gemini log. Rerun: `planning/review/R5-stats-integration-sims/rerun_audit_am45_observation_operator.out`.

```text
Target age range = [58 d, 148 d], mean = 103.0 d (vs constant 57 d in e15!)
```

**Why.** CER daily throughput arrives 7–8 weeks late. A next-day forecast sees the most recent available batch. The age of that batch’s last observation depends on the issue date. Persistence computed from yesterday's eventually published value is not the deployed
public-data null. A simulator reading current sensors and a reality lane reading delayed filings set different tasks
under the same target names. ρ can then reflect information access rather than forecasting competence.

**Verification.** `python3 -I planning/review/R5-sims/P4/e15_asof_persistence.py`, on a synthetic series labelled
[HYP]; output in `e15_asof_persistence.out`:

```text
   full-history (lag 1):   1-day 4.72%, 30-day 17.94%
   as-of, publication lag 57 d: next-day target 24.47% (target age 57 d), 30-day target 32.65% (target age 86 d)
   24-month window, lag 57, horizon 30: resolvable registered questions 643 of 730
```

The real CER as-of figures are not computed here. They are a [TARGET] recomputation before GATE-RQ-01 classifies
RQ-CER.

**Copies.**
- P4: §36.5 (owner), §36.2 RQ-CER, §34.2 `N-PERSIST`, §36.5 Cap row, INV-GYM-26.
- P7 §52.3 GATE-GYM-VALIDITY-01 and GATE-RQ-01.
- P6 §47 and §50: the CER cadence row "published quarterly, 7–8 weeks late" feeds the operator.
- P2 §10.3 REFCLASS-FLOW-PERSIST (the Monchy persistence figures describe the series).
- P3b §15 (Viking's 8.81% and 60.40%).
- P8 §55 (the same figures in the M3 acceptance text) and BD-193.
- P1 BET-07 and the §3 transfer sentence.

## AM-46 (R5-ext1 P-08) · EOS admission by fluid family and measurand

**Supersedes.**

1. `planning/PLAN_SPINE_D_B7_FINAL.md`, D-18 (line 156), the [DESIGN] paragraph's second sentence, verbatim:

```text
Use qualified GERG-2008 or AGA-8 DETAIL, appropriate to the stated validity domain, with time-aligned composition and thermodynamic inputs for model-derived PVT, energy, measurement and loss claims.
```

2. `planning/PLAN_SPINE_D_B7_FINAL.md`, D-10 (line 27), the sentence that imports D-18's scope, verbatim:

```text
D-18 applies to model-derived PVT, energy, measurement and loss claims and to rich-gas model qualification.
```

3. `planning/PLAN_SPINE.md` §D, D-18 (lines 437–438), first two sentences, verbatim:

```text
Peng–Robinson is used for hydraulics. GERG-2008 and AGA-8 DETAIL must land in the same milestone as the first energy, measurement or loss claim (M3 at the latest).
```

4. `planning/PLAN_SPINE_D_R2_STATS.md`, AM-18, the P5 replacement text (line 211), whose first clause restates the
   world-truth rule as context, verbatim:

```text
  GERG-based truth; Peng–Robinson truth is allowed only when none is scored (OPEN-HYD-3).
```

It continues P5's sentence "An episode that scores a LAUF, energy or measurement quantity uses" (P5 §43.6, lines
1705–1706 on 2026-11-28).

FINAL's supersession index already supersedes item 3 with FINAL D-18. It is listed so that the sync pass does not
revive its unscoped wording. `PLAN_SPINE_D_R1_STATS.md` has no D-18, GERG or DETAIL text. `PLAN_SPINE_D_R2_STATS.md`
has only item 4 (grep for `D-18`, `GERG` and `DETAIL`, 2026-11-28).

**Replacement.**

For item 1, replace the sentence with:

```text
Admit an equation of state or property law per fluid family, composition representation, phase, state domain and measurand. For natural-gas mixtures, use qualified GERG-2008 or AGA-8 DETAIL, appropriate to the stated validity domain, with time-aligned composition and thermodynamic inputs for model-derived PVT, energy, measurement and loss claims. For crude oil, condensate, refined products, NGLs, CO₂-rich and hydrogen-rich streams and any other fluid family, use the law that the family's admission record names and qualifies for that measurand, phase and domain, for example a custody volume-correction standard for liquid CTL and CPL; GERG-2008 is admissible for such a family only where every component and state lies inside its qualified domain. A family with no qualified law for a measurand refuses that claim. Heating value is its own measurand, computed from composition on a cited combustion basis and never as an equation-of-state output; the equation of state supplies only the compressibility for a real-gas volumetric basis.
```

For item 2, replace the sentence with:

```text
D-18, as scoped by fluid family and measurand, applies to model-derived PVT, energy, measurement and loss claims and to rich-gas model qualification.
```

For item 4, read the full sentence as follows, leaving AM-18's invalid-evidence rule and the rest of its text
unchanged:

```text
  A gas episode that scores a LAUF, energy or measurement quantity uses GERG-based truth; Peng–Robinson truth is allowed only when none is scored (OPEN-HYD-3). A liquids episode's scored custody quantity uses its admitted liquid law.
```

Item 3 needs no new text. Its first sentence survives as FINAL D-18's first sentence ("Allow Peng–Robinson on
hydraulic rungs only within a demonstrated validity domain and the D-15 error contract."), which this fragment leaves
unchanged. The milestone clause survives as `GATE-EOS-NIST`.

`GATE-EOS-NIST`, the rich-gas sentence, the D-10 basis-preservation sentence and the heat-factor sentence of FINAL
D-18 are unchanged.

**Why.** The superseded sentence names two natural-gas models for every model-derived PVT, energy, measurement and
loss claim, whatever the fluid. Read literally, it either forbids lawful crude, product and NGL custody arithmetic or
forces a natural-gas model onto a fluid outside its domain. GERG-2008 is a 21-component natural-gas mixture model
[FACT, V-P: NIST `usnistgov/AGA8`, `AGA8CODE/C/GERG2008.cpp`, read 2026-11-28]. Its normal and extended validity
ranges come from Kunz and Wagner (2012) [UNV: not fetched]. Liquid custody volume correction is a separate standard
practice (API MPMS Ch. 11.1) [UNV: standard not fetched], and P3a §12.6 already carries it as a liquids law under
OPEN-FLU-3. Heating value is a combustion property of composition and not an equation-of-state output. P3a §12.5
computes it from component data on a cited basis, and KA-FLU-05 pins it. The amendment keeps every natural-gas
obligation of D-18, including NIST parity at 1×10⁻⁸ and the M3 landing, and makes the scope that the plan already
applies explicit. The review items are R5-ext1 P-08 and P-10.

**Verification.**
- P3a §12.4's law admission table and FPLINE-REF-121. Two exact checks are pinned as KA-FLU-08 [TARGET, M3]: an
  approved natural-gas custody calculation rejects a PR shortcut, and a supported crude custody conversion that uses
  its qualified liquid law is not rejected for being non-GERG.
- KA-FLU-05 [TARGET, M3] pins the heating-value side with three exact invariances: changing an EOS enthalpy zero
  leaves HHV unchanged; HHV and LHV differ only through the declared combustion-product convention; and energy per
  mole and its base-volume conversion reconcile through one composition and Z_b. Without component calorific data,
  the reported value keeps its basis or the derived value is withheld, never an EOS fallback.
- `python3 planning/tools/plan_lint.py planning/draft/P3a_network_fluids_hydraulics_measurement.md` reports 0 errors
  (2026-11-28).

**Copies.** P3a applies the replacement in §12.2 item 2, §12.3 (`AdmittedLaw`, `EosReceipt.admitted_law_ref`),
§12.4 (law admission rule), §12.5 (heating value), §12.6 (per-measurand liquid and NGL laws), §12.12 (gas and
liquids sealed truth), INV-FLU-01, G-FLU-1, FPLINE-REF-121, INV-HYD-04 (now gas inventory), §13.13 (the EOS axis),
§13.17 (world EOS, item 4's sentence), INV-MEAS-06 and GATE-MEAS-05. §13.4's closure ρ = pM/(ZRT) is a gas closure and needs no change. Other Parts hold
these copies (line numbers as read on 2026-11-28; the sync pass re-greps):
- P1 line 48 ("GERG-2008 and AGA-8 DETAIL, with NIST's public-domain reference code and test tables (D-18; §12)")
  and GOAL-013 (line 540). Both are natural-gas statements and stay true. GOAL-013 should add "for natural-gas
  families (D-18 as scoped by AM-R5:P-08)".
- P5 lines 73 and 126 (`rebase` takes Z_b from GERG-2008 or AGA-8 DETAIL). These are gas rebasing and stay true; add
  the §12.4 pointer. P5 §43.6 lines 1705–1706 take item 4's replacement sentence. P5 line 1673 (NIST parity) is
  unchanged.
- P3c line 1868 ("quantity uses GERG-based world truth, never PR (OPEN-HYD-3 amendment to D-18)"). Cite "OPEN-HYD-3
  (§13.21), under D-18 as scoped by AM-R5:P-08". A tabulated world also needs GATE-EOS-TABLE-01.
- P3d line 1182 (compressor head "with Z from GERG-2008 or AGA-8 once they land (D-18)"). This is gas and is
  unchanged.
- P7 line 522, GATE-MEAS-05 ("No model-derived PVT, energy, measurement or loss claim before GATE-EOS-NIST"). Scope
  it to natural-gas families, and add "a non-gas custody quantity only after its own admitted law qualifies (§12.4)".
  P7 line 485 (GATE-EOS-NIST) and line 909 (RISK-33) are unchanged.
- P9 line 381 (D-18 index row, "GERG-2008 and AGA-8 DETAIL for model-derived claims"). Change it to "for
  natural-gas model-derived claims; other families use their admitted law (AM-R5:P-08)". P9 line 288 (H-B1-9) is
  historical and unchanged.

## AM-47 (R5-ext1 P-10) · Heating value is computed by the component method and never from an equation of state

**Supersedes.**

1. `planning/PLAN_SPINE_D_B7_FINAL.md`, D-18 (line 156), the [DESIGN] paragraph's second sentence, verbatim, **only
   as it applies to heating value**:

```text
Use qualified GERG-2008 or AGA-8 DETAIL, appropriate to the stated validity domain, with time-aligned composition and thermodynamic inputs for model-derived PVT, energy, measurement and loss claims.
```

   Read literally, "model-derived ... energy ... claims" lets a heating value be produced by GERG-2008 or DETAIL.

2. The heating-value sentence inside P3a's pending fragment AM-R5:P-08 (`planning/review/R5-amend-P3a.md`, the
   Replacement for item 1, last sentence), verbatim:

```text
Heating value is its own measurand, computed from composition on a cited combustion basis and never as an equation-of-state output; the equation of state supplies only the compressibility for a real-gas volumetric basis.
```

   P3a's disposition says this sentence "yields to G10's wording if G10 writes AM-R5:P-10"
   (`planning/review/R5-dispositions-P3a.md`, the P-10 row). The replacement below keeps its words and adds the
   fallback rule, so the two fragments state one rule.

3. Plan text, not binding, listed so the sync pass does not revive it: the round-4 P7 §52.3 KA-FLU-05 Fallback cell,
   verbatim "Heating value from GERG, `Derived`" (`planning/draft/.assembly-pre-r5/P7_verification_gates_risks_opens.md`
   line 477; the same row is line 15363 of `COMPREHENSIVE_PLAN.pre-r5.md`). P7 §52.3 now carries the replacement.

A grep of the four binding files for `heating value`, `heat content`, `HHV` and `calorific` finds no heating-value
clause. The only near match is FINAL D-18's last sentence, "A heat-factor ratio from the public boundary series does
not identify gas composition", which this fragment leaves unchanged. `PLAN_SPINE.md` §D D-18 (lines 438–441) names
no heating-value method and is superseded by FINAL D-18 in any case.

**Replacement.** Item 1 keeps its words for every other measurand. Under the scoping of AM-R5:P-08, add this sentence
after it, and let it replace item 2's sentence:

```text
Heating value is its own measurand. Compute it from composition by the component method on a cited combustion and reference basis (GPA 2172 or ISO 6976 with cited component values), never as an equation-of-state output; GERG-2008 or AGA-8 DETAIL supplies only the base compressibility Z_b for a real-gas volumetric basis. Without cited component calorific data, keep a reported heating value on its recorded basis under D-10, or withhold the newly derived value; there is no equation-of-state fallback.
```

FINAL D-18's other sentences are unchanged: Peng–Robinson on hydraulic rungs, the rich-gas sentence, D-10 basis
preservation and the heat-factor sentence. So are `GATE-EOS-NIST`'s 1×10⁻⁸ parity and the M3 landing.

**Why.** An EOS gives equilibrium properties and their changes, and its enthalpy zero is an arbitrary reference. A
combustion heating value also needs reaction stoichiometry, component heats of combustion, a reference temperature
and the water product state, and an EOS supplies none of these. Two implementations with identical PVT behaviour can
therefore differ by any enthalpy offset (R5-ext1 P-10). `planning/review/R5-sims/P7/r5_numeric_claims.py` shows this
on synthetic data. An "EOS heating value" built from mixture enthalpy moves by exactly the shift times Σx when the
enthalpy zero is shifted. The component-method value does not move. The energy-per-mole route equals HV_id,vol / Z_b
to 2.2×10⁻¹⁶ relative [FACT about the computation]. P3a §12.5 already computes heating value this way, so the
fragment removes a fallback that contradicted it and does not add a second route.

**Verification.**
- KA-FLU-05 (P7 §52.3; P3a §12, line 912) [TARGET, M3, class `cond:OPEN-FLU-3`]. Three exact invariances: changing
  an EOS enthalpy zero leaves HHV unchanged; HHV and LHV differ only through the declared combustion-product
  convention; and energy per mole and its base-volume value reconcile through one composition and Z_b. The fallback
  is "the reported heating value on its recorded basis, else the derived value withheld; never an EOS-derived
  heating value".
- `python3 -I planning/review/R5-sims/P7/r5_numeric_claims.py` exits 0, with 51 checks OK, the P-10 block included.
  The output is saved beside the script as `r5_numeric_claims.py.out`.
- `python3 planning/tools/plan_lint.py planning/draft/P7_verification_gates_risks_opens.md` reports 0 errors.

**Copies** (line numbers as read on 2026-11-28; the sync pass re-greps):
- **P7, applied:** §52.3 KA-FLU-05 (line 507); §52.5 C-35 (line 878); RISK-33 (line 957), which keeps its GERG world
  truth rule and does not mention heating value.
- **P8, applied:** §55.6 acceptance row BD-206, BD-207 (line 585) and the BD-206 bead row (line 1450), each citing
  AM-R5:P-10.
- **P3a (G03), already consistent:** §12.4's law-admission row "Any gas family | Heating value | Component data on a
  cited combustion basis (§12.5); the EOS supplies only Z_b" (line 614); §12.5's "Heating value never comes from an
  EOS" paragraph (lines 654–661); the HV_real = HV_id,vol / Z_b row (line 647); KA-FLU-05 (line 912). AM-R5:P-08's
  heating-value sentence becomes a pointer to this fragment, or is kept verbatim, since its words are a subset of
  the replacement.
- **P9:** the appendix source row "ISO 6976; GPA 2172 with GPA 2145 constants | UNV | Heating value from
  composition | §12.5" (line 1914) is consistent and unchanged.
- **P2:** the evidence-order example "Energy from volume × heating value" (line 681) is a `Derived` composition of
  claims, not a heating-value source, and is unchanged.

## AM-48 (R5-ext1 P-14) · LDS public parity is a count-aware comparison of a joint observable

**Supersedes.** `planning/PLAN_SPINE_D_B7_FINAL.md`, D-33 item 3 (line 298), its last sentence, verbatim:

```text
Any separate synthetic leak-detection qualification retains B6 `GATE-HOOP-LDS-01`: baseline CPM size-bin detection within ±10 pp on the prescribed fixture, with per-bin and detection-time reporting.
```

No other binding source restates it. Grep of `PLAN_SPINE_D_R1_STATS.md`, `PLAN_SPINE_D_R2_STATS.md` and
`PLAN_SPINE.md` §D for `±10 pp` and `GATE-HOOP-LDS` found nothing (2026-11-28).

**Replacement.**

```text
Any separate synthetic leak-detection qualification uses B6 `GATE-HOOP-LDS-01` on the prescribed fixture as
a comparison of joint observables. The gym generates initiation, leak trajectory, detection, controller
response, isolation, release and reporting as one sequence. The baseline CPM agent's simulated
reported-accident observables are compared with the public size-bin table in that table's accident,
reporting and vintage scope. Prespecify two comparisons across the table's B final-volume bins:
CPM-identified share conditional on the bin, and reported-accident share per bin. For each share form exact
two-sided Clopper–Pearson intervals for the public and simulated counts at 1 − α/(4B), with α = 0.05 jointly
across both observables and both sources (99.75% per interval for Q1, B = 5). Validate the binomial marginal
count assumptions for each source, including the conditional CPM denominator. Require positive denominators,
including every simulated bin count, and preregister a fixed simulation count. Each simulated interval's
maximum distance from the simulated share to either endpoint must be at most 0.10 times the public interval
width. Missing support, invalid assumptions or excess Monte Carlo uncertainty withhold qualification as
under-evidenced. Parity passes when the precision checks pass, all corresponding interval pairs overlap
(including equality at an endpoint), and all latency and threshold fixtures pass. Report both counts and
intervals with detection time. The 5% family bound covers discrepancies from disjoint intervals under a
common law. Precision and fixture failures have separate causes. The fixture must show that a
detection-latency-only improvement on a fixed leak population moves bin membership without penalty, and that
one detector under two reporting thresholds changes observed fractions while its intrinsic sensitivity stays
fixed. Public accident fractions constrain plausible scenarios and never become detector-performance ground
truth. Score detectors per physical leak class, on sealed known-onset releases, by detection probability,
time to detect, false alarms per segment-hour and indeterminate dwell. On failure, the leak-detection
environment stays unscored.
```

**Audit chain.** Gemini verdict: `defect`. Codex decision: `applied-with-correction`. Use both interval endpoints and allocate α jointly across both observed families and both data sources. Keep precision failures distinct from discrepancies. Ran `python3 -I planning/review/R5-stats-audit-sims/audit_am48_lds_parity.py`; output matched the saved Gemini log. Rerun: `planning/review/R5-stats-integration-sims/rerun_audit_am48_lds_parity.out`. Independent probe: `planning/review/R5-stats-integration-sims/probe_am48_parity.py`; output: `planning/review/R5-stats-integration-sims/probe_am48_parity.out`.

```text
Gemini rerun: WRONG simulator at N_sim =    60: AM-48 literal P(FALSE PASS) = 0.6375, P(0/0 NaN bin) = 0.1925
Codex probe:
Exact binomial n=27: max marginal miss=0.002410; zero-event interval=[0,0.219311]
Exact binomial n=51: max marginal miss=0.002396; zero-event interval=[0,0.122844]
Asymmetric zero-event interval: symmetric radius=0.06142, upper radius=0.12284; symmetric widening misses overlap and false-passes precision cap=0.08800
Both data sources × both observable families: joint mismatch bound 0.050000 for B=1, 5, 9; Gemini's per-source allocation only gives a 0.100000 union bound.
Zero denominators and failed precision are under-evidenced, separate from an interval mismatch.
Q1-shaped fixtures: matched large count=pass; wrong large count=mismatch; N=60 with/without all bins=under-evidenced.
```

**Why.** The public table conditions on *final* released volume in *reported* accidents. Released volume is an
outcome of detection and response, so a better detector moves the same physical leak into a smaller bin. Reporting
criteria and detection by others also select which releases appear at all. The per-bin "CPM identified" share is
therefore a joint observable of leak population, detector, response, release physics and reporting. It does not
measure detector sensitivity, so a fixed ±10 pp band on it can penalise a better detector. The band also ignores bin
counts: it is roughly 3.6 times wider than the count-based interval in the <5 bbl bin (469 accidents), and about
0.41 of its width in the ≥5,000 bbl bin (27 accidents). The plan already refuses public time-to-detect claims because
onset is unobservable, and this replacement applies the same discipline to detection-probability claims. The review
item is R5-ext1 P-14.

**Verification.** `planning/review/R5-sims/P3c/p14_lds_parity.py`, run with `python3 -I`; output in
`p14_lds_parity.out`.

```text
   <5 bbl       7/469 = 0.015;  +/-10 pp: [0.000, 0.115];  99% CP: [0.004, 0.036] (width 0.032)
   5-50        22/227 = 0.097;  +/-10 pp: [0.000, 0.197];  99% CP: [0.053, 0.158] (width 0.105)
   50-500      55/169 = 0.325;  +/-10 pp: [0.225, 0.425];  99% CP: [0.236, 0.425] (width 0.189)
   500-5,000   71/120 = 0.592;  +/-10 pp: [0.492, 0.692];  99% CP: [0.470, 0.706] (width 0.236)
   >=5,000     16/27  = 0.593;  +/-10 pp: [0.493, 0.693];  99% CP: [0.333, 0.819] (width 0.486)
   baseline latency, report >= 0.12 bbl (5 gal)  intrinsic 0.281 | pooled 0.265 | 500-5,000: 0.234  >=5,000: 0.305
   latency halved, same threshold                intrinsic 0.281 | pooled 0.273 | 500-5,000: 0.173  >=5,000: 0.190
   baseline latency, report >= 20 bbl            intrinsic 0.281 | pooled 0.299
```

The toy rows are abridged from the `.out` file, with inputs assumed. Halving only latency lowers the CPM share in
the two largest bins, so a share-matching gate would penalise the better detector. The Q1 counts are the plan's
B6 Q1 FACT (P3c §23.5). The PHMSA-commissioned Kiefner 2012 *Leak Detection Study* that the review cites [S6] could
not be fetched (HTTP 403, 2026-11-28). No FACT in this fragment rests on it, and P3c records it under OPEN-SAFE-13.
This is a statistics amendment under L5-03, so GATE-GYM-STATREV-01's family audit covers it.

**Copies** (each must follow the replacement):
- **P3c, applied:** §23.5 "What the anchor identifies"; §23.12 LDS environment; §23.13; §23.14 GATE-HOOP-LDS-01 row
  and milestones; OPEN-SAFE-13.
- **P7:**
  - the §52.3 GATE-HOOP-LDS-01 row, which reads "Baseline CPM agent vs B6 Q1 size-stratified detection rates |
    Within ±10 pp per size class";
  - RISK-51's mitigation, "LDS scored per size class", which becomes "per physical leak class, with a count-aware
    parity comparison".
- **P8:** BD-222 in both the acceptance table (≈line 622) and the bead row (≈line 1405), each reading "LDS within ±10
  points per size class".
- **P4:** §34 line ≈975, "leak-detection time per release class (GATE-HOOP-LDS-01)", which becomes "per physical leak
  class".
- **P9:** Appendix E.9, if it mirrors the gate, and the D-33 summary row in the D-index (≈line 390), which needs no
  text change.

## AM-49 (R5-ext1 P-18) · The integrity decision test holds across compatible latent and policy models

**Supersedes.** `planning/PLAN_SPINE_D_B7_FINAL.md`, D-33 item 3 (line 298), its first two sentences, verbatim:

```text
With identical authority and resource budgets, preregister an independent family, the outcome metric and minimum practical gain over the floor-preserving maintenance/constraint-envelope policy. Require the holdout to establish that gain before publishing a feature-model policy rank.
```

The lead confirmation in `planning/draft/ASSEMBLY_NOTES.md` ("After P3c landed": OPEN-SAFE-1, joint calibration with a
scripted national-practice operator, "Accepted") is kept, not superseded. Its joint fit stays a calibration procedure
inside GEN-01, and GEN-01's pass criterion (item 1) is unchanged.

**Replacement.**

```text
With identical authority and resource budgets, preregister an independent family, the outcome metric and
minimum practical gain over the floor-preserving maintenance/constraint-envelope policy. Treat every GEN-01
target as an output of a joint asset–policy–exposure–reporting model, never as policy-invariant, and carry
the scripted national-practice policy as a constrained uncertain axis. Before calibration, declare
admissible axes, material-separation criteria and the evaluation coverage rule. Publish the
GEN-01-compatible latent-model × policy-history set and, before opening decision-test results, freeze the
evaluation domain and certificate procedure. Require at least two materially separated compatible fixtures
spanning the constrained axes. Before publishing a feature-model policy rank, require the independent-family
holdout and a simultaneous lower bound on gain over the entire compatible set to establish the minimum
practical gain. Enumerate a finite set or use a certified lower envelope for a continuous set, including any
regions between fixtures. If a compatible region reverses the result or its gain cannot be certified,
withhold the rank and issue a discriminating-data request or a decision partition limited to the regions
where each policy leads.
```

**Audit chain.** Gemini verdict: `defect`. Codex decision: `applied-with-correction`. A preregistered sample can miss a reversal. Require full compatible-domain coverage, with finite enumeration or a certified lower envelope. Ran `python3 -I planning/review/R5-stats-audit-sims/audit_am49_policy_dependence.py`; output matched the saved Gemini log. Rerun: `planning/review/R5-stats-integration-sims/rerun_audit_am49_policy_dependence.out`. Independent probe: `planning/review/R5-stats-integration-sims/probe_am49_compatible.py`; output: `planning/review/R5-stats-integration-sims/probe_am49_compatible.out`.

```text
Gemini rerun: AM-49 literal ('at least two compatible'): publishes rank = True  <-- CHERRY-PICKING FAILURE!
Codex probe:
Preregistered extreme points=[0.18, 0.18] pass; compatible interior min=-0.16; certificate lower bound=-0.16; withhold
Covered grid with known Lipschitz bound: certified minimum=0.139; rank eligible if the independent holdout and other gates pass
```

**Why.** Pressure management, inspection, repair and replacement all change the accident pressure/MOP distribution
and the rupture rate by cause. Conditioning on an accident also selects the surviving defect population, and MOP is
itself a legal and policy variable with a history. Fitting a generator together with one scripted operator is a
useful procedure. But two materially different latent/policy combinations can reproduce the same public summaries,
so a decision advantage shown under one combination does not identify the advantage. Before R5, P3c weighted
accident/MOP and rupture rate "as primary" because it called them "policy-invariant". That rested on a false
premise, and the review item is R5-ext1 P-18.

**Verification.** `planning/review/R5-sims/P3c/p18_policy_dependence_x06_is.py`, run with `python3 -I`; output in
`p18_policy_dependence_x06_is.out`. The latent population is identical in every row, with toy inputs assumed:

```text
   no removal, operate at 0.90 MOP            failures per 1e6 features  17191.0;  accident-pressure/MOP median 0.882
   remove seen R < 1.25, operate at 0.90 MOP  failures per 1e6 features   1724.5;  accident-pressure/MOP median 0.880
   no removal, operate at 0.80 MOP            failures per 1e6 features   5384.5;  accident-pressure/MOP median 0.796
   remove seen R < 1.25, operate at 0.80 MOP  failures per 1e6 features    549.0;  accident-pressure/MOP median 0.795
```

The removal policy moves the rupture rate tenfold. The pressure policy moves the accident-pressure/MOP median by
0.086, outside GEN-01's ±0.05 tolerance. Under L5-03 this changes a D-33 rule, so it is a statistics amendment, and
GATE-GYM-STATREV-01's family audit covers it.

**Copies:**
- **P3c, applied:** §21.12 policy-dependence bullet; §21.14 GATE-HOOP-GEN-01 row; §21.15 OPEN-SAFE-1 and milestones;
  §22.15 GATE-HOOP-GEN-02 row.
- **P6:** §49.6, where G09 is applying the §49.6 side of P-18; it should cite AM-R5:P-18 for the decision-test
  clause.
- **P7:**
  - the §52.3 GATE-HOOP-GEN-02 row, to add the compatible-set clause to its D-33 item-3 part;
  - the §52.5 C-15 and C-16 rows: C-15 keeps the joint fit as procedure, and C-16 adds the compatible-set
    requirement;
  - the OPEN-SAFE-1 row in §54.4;
  - data-source row 8 (≈line 101).
- **P8:** BD-219's acceptance text ("GEN-02 needs a frozen claim roster …"), which gains "and the D-33 item-3 gain on
  ≥2 compatible latent × policy combinations".
- **P4:** §31.4 row 5 (≈line 519) and §34 ≈line 967 ("independent-family decision test"), which add the
  compatible-set clause.
- **P9:** the D-33 row of the D-index (≈line 390); "an independent-family decision test" becomes "… across
  compatible latent × policy models".

## Assembled D-33 item 3, if both fragments are accepted

```text
3. **Independent-family decision test [TARGET].** With identical authority and resource budgets, preregister an independent family, the outcome metric and minimum practical gain over the floor-preserving maintenance/constraint-envelope policy. Treat every GEN-01 target as an output of a joint asset–policy–exposure–reporting model, never as policy-invariant, and carry the scripted national-practice policy as a constrained uncertain axis. Before calibration, declare admissible axes, material-separation criteria and the evaluation coverage rule. Publish the GEN-01-compatible latent-model × policy-history set and, before opening decision-test results, freeze the evaluation domain and certificate procedure. Require at least two materially separated compatible fixtures spanning the constrained axes. Before publishing a feature-model policy rank, require the independent-family holdout and a simultaneous lower bound on gain over the entire compatible set to establish the minimum practical gain. Enumerate a finite set or use a certified lower envelope for a continuous set, including any regions between fixtures. If a compatible region reverses the result or its gain cannot be certified, withhold the rank and issue a discriminating-data request or a decision partition limited to the regions where each policy leads. A calibrated marginal alone supplies no feature truth. Any separate synthetic leak-detection qualification uses B6 `GATE-HOOP-LDS-01` on the prescribed fixture as a comparison of joint observables. The gym generates initiation, leak trajectory, detection, controller response, isolation, release and reporting as one sequence. The baseline CPM agent's simulated reported-accident observables are compared with the public size-bin table in that table's accident, reporting and vintage scope. Prespecify two comparisons across the table's B final-volume bins: CPM-identified share conditional on the bin, and reported-accident share per bin. For each share form exact two-sided Clopper–Pearson intervals for the public and simulated counts at 1 − α/(4B), with α = 0.05 jointly across both observables and both sources (99.75% per interval for Q1, B = 5). Validate the binomial marginal count assumptions for each source, including the conditional CPM denominator. Require positive denominators, including every simulated bin count, and preregister a fixed simulation count. Each simulated interval's maximum distance from the simulated share to either endpoint must be at most 0.10 times the public interval width. Missing support, invalid assumptions or excess Monte Carlo uncertainty withhold qualification as under-evidenced. Parity passes when the precision checks pass, all corresponding interval pairs overlap (including equality at an endpoint), and all latency and threshold fixtures pass. Report both counts and intervals with detection time. The 5% family bound covers discrepancies from disjoint intervals under a common law. Precision and fixture failures have separate causes. The fixture must show that a detection-latency-only improvement on a fixed leak population moves bin membership without penalty, and that one detector under two reporting thresholds changes observed fractions while its intrinsic sensitivity stays fixed. Public accident fractions constrain plausible scenarios and never become detector-performance ground truth. Score detectors per physical leak class, on sealed known-onset releases, by detection probability, time to detect, false alarms per segment-hour and indeterminate dwell. On failure, the leak-detection environment stays unscored.
```

## AM-50 (R5-ext1 C-01) · Basis-linked negotiated rates restored; commodity optionality on interstate service only through an authorized formula

**Supersedes.** `planning/PLAN_SPINE.md` §D, **D-42 Capital**, bullet 4 (line 596), exact quote:

> "  - Commodity optionality applies only to G&P, intrastate systems and market-based storage."

The bullet's source line (line 598), "Source: B3 H-B3-4, H-B3-6, H-B3-7.", gains the note "(H-B3-7 narrowed by
AM-R5:C-01)". The other three D-42 bullets are unchanged.

**Replacement.**

> "  - Commodity optionality enters owner value through G&P, intrastate and market-based-storage election or
>   authority modules. On interstate open-access service it enters only through the payoff of a filed negotiated
>   formula whose authority resolves under the negotiated-rate policy version operative on the transaction date
>   (114 FERC ¶61,042, 2006, permits gas basis differentials again; the 2003 bar is historical). The owner's
>   share is the formula's payoff. A capacity holder's uncontracted spread-option value is never owner value, and
>   withholding stays refused."

**Why.**
- B3 §1 #14, and through it D-42 and H-B3-7, recorded the 9 July 2003 modification (104 FERC ¶61,134), which barred
  negotiated rates priced on gas basis differentials.
- On 19 January 2006, on rehearing and clarification in Docket PL02-6-001, the Commission decided "to again permit
  the use of gas commodity basis differentials in negotiated rate transactions without regard to the existence of a
  revenue cap". That is 114 FERC ¶61,042, ¶7 (71 FR 4362–4364, FR Doc E6-941).
- It relied on four safeguards (¶¶10–11), and investigates manipulation case by case:
  - the rule that capacity goes to maximum-rate bidders;
  - the filing and notice of each agreement;
  - its own monitoring;
  - NGA §4A.
- A certificate order of 18 June 2026 (Eastern Gas Transmission and Storage, CP25-528-000, 195 FERC ¶61,218, n. 46)
  still cites the negotiated-rate policy through the 2006 orders.

So D-42's bullet, read literally, bars an owner-value route that has been lawful since 2006. That removes a lawful
contract family from recontracting, expansion and rate-design comparisons.

The replacement narrows rather than reverses the bullet. The owner gets the formula's payoff only, the holder keeps
the rest, and the shipper's recourse option bounds acceptance. D-38 and the withholding refusal (FPLINE-REF-727)
are untouched.

**Verification.**
- **Primary sources, read 2026-11-28:**
  - <https://www.govinfo.gov/content/pkg/FR-2006-01-26/pdf/E6-941.pdf> (¶7, ¶¶10–11; issued January 19, 2006;
    Docket PL02-6-001);
  - <https://www.ferc.gov/sites/default/files/2026-06/CP25-528-000.pdf> (n. 45, the 1996 Alternative Rate Policy
    Statement; n. 46, "104 FERC ¶ 61,134 (2003), order on reh'g & clarification, 114 FERC ¶ 61,042, reh'g dismissed
    & clarification denied, 114 FERC ¶ 61,304 (2006)").
- **Arithmetic.** `planning/review/R5-sims/P3b/c22_market_clearing.py` (`python3 -I`). A formula share α of
  scarcity rent moves value between owner and holder ($0, $350k and $700k a day to the owner at α = 0, 0.5 and 1)
  and leaves total surplus at $1,450k a day. That is the conservation property the replacement relies on.
- **Fixtures.** KA-TRF-03 (P3b §19.9) and the C-01 chain in P3b §19.6.1:
  - a 2004-dated basis-linked agreement is refused (704);
  - a 2027-dated one with recourse available and the agreement filed is admitted;
  - one without recourse is refused (702);
  - formula replay gives the owner its payoff and the holder the rest;
  - a shipper's spread option yields zero owner credit;
  - withholding under an admitted formula is still refused (727).
- **Unverified.** Whether any agreement executed under the 2003 version was grandfathered (P3b OPEN-TRF-4).

**Copies.** Every place that states, or depends on, the superseded bullet or the 2003 bar.

| File | Location | Status after round 5 |
|---|---|---|
| P3b | header line 26 ("D-38 and D-42 bound"); §15.1 Q-MKT-05; §15.3.1 heading and body, with H-B3-7 narrowed; INV-MKT-02; §16.3.5 renewal alternatives; §16.3.6 negotiated bullet (now a pointer); §19.2 `nra_` and `cat_`; §19.3 (owning statement); §19.6.1 C-01 chain; §19.7.3 Contract-fixed row and note; §19.9 704 row, GATE-TRF-04, KA-TRF-03; §19.11 M4; §20 header; §20.2 `mba_` gate; INV-STOR-03 | applied by G04, citing AM-R5:C-01 |
| P3d | §27.1 doctrine 6 (the D-42 restatement); §27.14 rate-form dimension; §26.3 recourse band | applied by the P3d integrator, citing AM-R5:C-01 (R5-dispositions-P3d.md) |
| P2 | §7.6 index row for 704 | applied by the P2 integrator; registry rename requested (see the P3b dispositions, Registry requests) |
| P9 | glossary "Negotiated rate"; B.3 H-B3-7; J.5 rows for 2003 (historical) and 2006; requirement-map row "Negotiated-rate legality" | applied by the P9 integrator. The map row's owner column names §16.3.6; P3b's owning statement is §19.3, so it should read §19.3 |
| P4 | §31.5 (line 547): "remove the withholding-for-basis payoff" | consistent; no change needed. The withholding refusal stands |
| P7 | GATE-TRF-04's row; new KA-TRF-03 and GATE-TRF-06 rows | for the P7+P8 integrator |
| P8 | BD-218 / BD-222 and any Tariff bead that lists 704's old meaning | for the P7+P8 integrator |
| REGISTRIES.md | line 354, `FPLINE-REF-704 BasisLinkedNegotiated` "A basis-linked negotiated rate" | lead only: description to "A negotiated formula whose authorizing LegalProposition is missing, or resolves inadmissible or unknown"; the name is for the lead to decide |
| PLAN_SPINE.md | §D D-42 bullet 4 and source line | lead only: this fragment |

## AM-51 (R5-ext1 X-08) · Scope D-15 and D-16 to their qualified media, and admit other media only through medium packs

**Supersedes.**
- `planning/PLAN_SPINE.md` §D, D-16, exact quote:
  "**D-16 Liquids** run as steady incompressible hydraulics plus tracked batch parcels, with exact volume
  conservation. Method-of-characteristics water hammer runs only in event windows. Source: B1 H-B1-7."
- `planning/PLAN_SPINE_D_B7_FINAL.md`, D-15 (first **[DESIGN]** paragraph, first sentence), exact quote:
  "Use one spatial gas residual for isothermal or energy-coupled one-dimensional Euler with implicit θ time advance."

Neither clause is changed for the media it was written for. The amendment adds the scope that both clauses left
implicit. D-18's equation-of-state text is not touched here; AM-R5:P-08 (G03, primary for P-08) scopes it by fluid and
measurand, and this fragment relies on that one.

**Replacement.**
- D-15, first sentence, becomes: "Use one spatial gas residual for isothermal or energy-coupled one-dimensional Euler
  with implicit θ time advance, for natural gas within the composition and state domain its admitted laws qualify."
  The rest of D-15 is unchanged.
- D-16 becomes: "**D-16 Liquids** (crude, condensate, refined products and NGL in single-phase service, within the
  domain their admitted laws qualify) run as steady incompressible hydraulics plus tracked batch parcels, with exact
  volume conservation. Method-of-characteristics water hammer runs only in event windows. Source: B1 H-B1-7."
- New clause, **D-16a Other media through medium packs**: "Any other medium or regime is admitted only through a
  separately qualified medium capability pack. This covers a hydrogen blend outside the qualified natural-gas
  composition range, CO₂ in any phase, and two-phase, dense-phase or supercritical service. A pack declares its own
  equation set for any regime the D-15 and D-16 engines do not cover. It also declares its admitted laws by fluid and
  measurand (as AM-R5:P-08 defines admission), its material and seal cards, its metering conversions, its transient
  and integrity laws, and its legal propositions, each with a validity boundary. Each pack passes its own gate,
  covering that medium's own failure mechanisms. A pack never inherits another medium's phase behaviour,
  decompression, seal, compressor or material qualification because units or components match. Until a medium's pack
  gate passes, a route carrying that medium has no physical, measurement or loss claim, and the request refuses with
  the law-admission refusal. A pack reuses the claim, rights, evidence, decision and workflow layers unchanged.
  No pack, and no pack's withdrawal, weakens D-15, D-16 or D-18 for natural gas and the existing liquids, or any
  M0–M4 gate."

**Why.** The plan's route model already admits `co2` and `h2` commodities (P3a §11), and its fluid cards admit
`co2` and `h2_blend` kinds (P3a §12.3). But D-15 and D-16 are worded universally, as "the gas residual" and "Liquids".
A CO₂ dense-phase pack would need compressible dense-phase hydraulics and decompression behaviour, which is neither
D-15's natural-gas Euler nor D-16's incompressible liquids. Read literally, the binding text either forces CO₂ into an
engine that does not represent it or forbids the program the owner asked for. The review's X-08 asks for a
principled extension point with independently qualified domain laws. Scoping the two clauses keeps every existing
natural-gas and liquids commitment exact, and it turns other media into an explicit, separately gated admission
instead of a silent gap (L5-06: hydrogen and CO₂ packs are gated separately).

**Verification.**
- Source item: `planning/review/R5-ext1.md`, X-08 ("A CO₂ pack, for example, cannot inherit gas-only phase behavior
  or decompression assumptions just because its units match. A hydrogen scenario cannot inherit existing seal,
  compressor or material qualification without supporting evidence.").
- Binding-text check (grep, 2026-11-28): no clause in `PLAN_SPINE.md` §D, `PLAN_SPINE_D_B7_FINAL.md`,
  `PLAN_SPINE_D_R1_STATS.md` or `PLAN_SPINE_D_R2_STATS.md` mentions hydrogen or CO₂ transport, and no clause scopes
  D-15 or D-16 by medium.
- Consistency: P3a §12.4's admission matrix (as amended for P-08) already maps `co2` and `h2_blend` to "None until
  the medium pack qualifies (§12.6)", and P3a §12.6 places the first medium pack at M5 at the earliest. This fragment
  makes the binding text agree with them.
- No numeric claim is made, so no script is needed.

**Copies (every Part statement that must follow).**
- P1 §1.5 Scope ("Not yet qualified" bullet), §1.10 (program table and "X-08 in full"), GOAL-012, GOAL-013,
  OPEN-THESIS-4. Applied by G01, citing this placeholder.
- P3a §12.3 (`FluidCard` kinds), §12.4 (admission matrix rows for `co2` and `h2_blend`), §12.6 (medium packs),
  §12.15 (M5–M6), §12.16 (OPEN-FLU-6) and the §13 opening statement of the gas and liquids engines (G03).
- P3a §11 `Route.commodity`: a `co2` or `h2` route has no physical claim until its pack gate passes (G03).
- P5 §43.2: each pack's equation set enters as its own `EquationSet` rung and never alters the gas or liquids rungs
  (G08).
- P7 §52.3: GATE-MEDIUM-LIQ-01, GATE-MEDIUM-H2-01, GATE-MEDIUM-CO2-01 and KILL-MEDIUM; §54: OPEN-THESIS-4.
  P8: the X-08 epic (P7+P8 integrator).
- P9 Appendix A (MediumPack) and Appendix G row §1.5–§1.10 (G01, applied).
