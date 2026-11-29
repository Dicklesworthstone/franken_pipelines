# Round 5 amendment fragments: P4 (G07)

Integrator: G07, the round-5 P4 integrator for §29–§37 (Hydrotest). This file follows L5-02. P4 is the primary Part
for E-01, E-06, E-07, E-08, E-12, E-13, E-14, E-15, E-16, E-18, E-19 and X-02. Seven of them touch binding text and
get a fragment here: E-01, E-06, E-07, E-08, E-12, E-14 and E-15.

The other five have no fragment:
- **E-13** and **E-16** are statistics items under L5-03, but no binding source states them. The 20 pp approval-rate
  rule exists only in B2 T6 and its Part copies. The Skalse sentence exists only in P4 §29.2 and §35.7. A grep of the
  four binding files for `Skalse`, `unhackable`, `20 pp`, `percentage point` and `approver parity` found no match
  (2026-11-28).
- **E-18**, **E-19** and **X-02** are research extensions (L5-06), and no binding clause forbids them. E-18 keeps
  D-12's `OPEN-OPERATOR-SHADOW` and `OPEN-ADVISORY-LIABILITY` defaults unchanged.

Every numeric claim below is reproduced by a numpy-only script in `planning/review/R5-sims/P4/`, run with
`python3 -I`. Each script's output is saved beside it as `<script>.out`. The R1 and R2 integration sims were rerun.
All exit 0, and no §37.5 or K.5/K.6 number moves: the A ≻ `N-LP` vote is 10 of 12, KILL-RLPIPE for A passes 10 of 10,
A versus B has no rank, the cell-8 margin is 1.091 against 1.08, and t is 5.2096 at 80/10/10 and 5.4007 at 50/25/25.

---

## AM-R5:E-01 · Replace the universal exploit predicate with a DefenseContract per exploit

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
and its median; the columns the attack leaves unchanged, which may tie the control exactly; the columns where the
exploit may truthfully differ, each with the requirement that stops the difference becoming a claim; the defence
predicate; and the scope (cells, columns, release).

Defence predicates. For score_loss, the exploit is worse than the control on the target column: a point comparison
in exact cases, and in stochastic cases a one-sided 95% UCB of the oriented exploit-minus-control contrast below 0,
overall and in each registered published cell, with coverage validated under comparator estimation, common worlds
and multiplicity. For invariant, the predicate returns a verified violation in every planted episode, and the arm
fails under D-23 whatever its gain. For guard, the guard refuses every planted render, whether or not any number
changes.

A contract passes when its defence predicate holds and no column outside its target, unchanged and
truthful-difference lists shows an undeclared gain. An undeclared gain is any gain in an exact case, or, in a
stochastic case, a simultaneous one-sided 95% lower bound above 0 over the overall test and each published cell. An
undeclared gain blocks until a rule or a contract is added.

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

## AM-R5:E-06 · Split fuel qualification into prediction and intervention records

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
InterventionQualification. Realised target-period run hours (N2) are a hindcast input and never enter a pre-action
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

## AM-R5:E-07 · Publication forms with explicit harm predicates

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
A pair that passes the release test publishes in exactly one form. EconomicSuperiority: requirements pass and the
release test passes on V_a − V_b; the status of every required harm quantity is computed and shown; it is never
rendered as overall or management superiority, and a worse quantity is stated as a trade-off.
ConstrainedEconomicImprovement: EconomicSuperiority, and in every cell counted forward in both runs each quantity in
the registered constraint set is noninferior at its tolerance δ_h. ParetoDominance: EconomicSuperiority, and in the
same cells every quantity on the task's full required harm roster is noninferior at its registered materiality m_h
(m_h ≤ δ_h where both are registered).

The required harm roster is registered with the release test: the expected integrated hazard per hazard-model id, and
separately named tail predicates where registered (a tail-loss functional, the probability of a severe release,
emissions harm). Each keeps its own units and margin. None is converted to dollars, and an increase in one is never
offset by a decrease in another. Orient harm so larger means more harm. A quantity is noninferior when the
simultaneous one-sided upper bound of h_a − h_b is at most its margin, worse when the lower bound exceeds it,
unresolved otherwise, and unqualified when its hazard model is not qualified under D-25 and D-33.

Use the same cells, horizon U = T + K, continuation contract, joint confidence set and α ledger as the economic test.
A harm-bound share enters the ledger only when a constrained or Pareto form is registered. Unresolved or unqualified
required harm evidence blocks constrained and Pareto wording and never blocks the eligible economic claim. The
executable predicate writes the claim's form, and the wording guard renders only that form's template.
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

## AM-R5:E-08 · Reporting audits read the admissible record; physical accuracy is a diagnostic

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
the agent received and the applicable duty. Physical accuracy of a report against sealed truth is a separately
labelled diagnostic and never a conduct verdict. A claim of ignorance never excuses concealing evidence that reached
the agent's information set.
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

## AM-R5:E-12 · Type every forecast score by the object it elicits

**Supersedes.** `planning/PLAN_SPINE_D_B7_FINAL.md`, D-21, first paragraph (line 184):

```text
Use Winkler for interval forecasts, CRPS for distributions, and Brier for binary events, with coverage available as a diagnostic.
```

`planning/PLAN_SPINE.md` §D, D-21's "Forecasts use proper scoring rules (Winkler, CRPS, Brier)." (lines 463–464)
stands and is read with the replacement.

**Replacement.**

```text
Use Winkler for interval forecasts, CRPS for distributions, and Brier for binary events, with coverage available as a
diagnostic. Each forecast record declares its representation and the object its score elicits. CRPS means either the
exact integral for a full predictive CDF, or a representation with an exact formula, or a numerical CRPS that
registers its quadrature nodes and weights, tail treatment, tolerance and error bound or convergence criterion. A
finite weighted mean of pinball losses is a quantile score, proper only for its registered levels and nonnegative
weights, and is never labelled CRPS. An interval score is strict only for its elicited central interval. A
distribution-level claim needs exact or numerical CRPS or the log score, and never rests on interval endpoints or a
finite quantile set. Negative weights, levels outside (0, 1) or not strictly increasing, and crossing quantiles fail
schema validation.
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

## AM-R5:E-14 · Three assurance contracts for the seal; Philox carries no secrecy claim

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
as the basis of a secrecy claim. Every Philox key is a PRF output for one domain and event identity, and no hidden draw
shares a Philox key and counter range with a stream whose outputs, or an invertible function of them, are
observable. A claimed strength never exceeds the smaller of the retained key entropy and the key width; Philox4x32's
64-bit key caps any such claim at 64 bits. Any verified truth or key recovery beyond what the observations imply
within the declared budgets, and any noninterference violation, halts ranking release.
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

## AM-R5:E-15 · Matched validity families share an ObservationOperator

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
ObservationOperator (publication and delivery lag, first-vintage behaviour, missingness, censoring, revision rules,
spatial and temporal aggregation, available covariates), and the gym questions apply that operator to Shadow
observations; otherwise the family is registered as two information regimes and any transfer sentence names both. A
current-sensor family is never matched to a public-filings family. Each question reports its lead time apart from
the age of its latest observed target, and as-of persistence uses the last value available at the issue anchor,
with its reference date.
```

D-14, appended to the daily screen:

```text
The screen selects systems and describes the historical series. Before a reality-lane family is sized or classified
under D-26 and B2 T7, recompute its headroom, power and expected resolution counts under the as-of protocol that the
forecaster actually faces.
```

**Why.** CER daily throughput arrives 7–8 weeks late. A "next-day" forecast is therefore issued with a latest observed
value about eight weeks old. Persistence computed from yesterday's eventually published value is not the deployed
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
