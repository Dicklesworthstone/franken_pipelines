# Round 5 Statistics-Amendment Independent Audit (Gemini)

- **Auditor model family:** Gemini (third model family auditing GPT-family external review `planning/review/R5-ext1.md` integrated by Claude in `planning/PLAN_SPINE_D_R5_EXT.md`, per `planning/review/R5_LEAD_DECISIONS.md` L5-03 and `GATE-GYM-STATREV-01`).
- **Date:** 2026-11-28.
- **Audited artifact:** `planning/PLAN_SPINE_D_R5_EXT.md` (`AM-36..AM-45`, `AM-48`, `AM-49` — all 12 statistics-touching amendments), cross-checked against superseded clauses in `PLAN_SPINE_D_B7_FINAL.md`, `PLAN_SPINE_D_R1_STATS.md`, `PLAN_SPINE_D_R2_STATS.md`, `PLAN_SPINE.md` §D, source items in `planning/review/R5-ext1.md`, integrator scripts in `planning/review/R5-sims/`, and owning Part drafts (`P2`, `P3c`, `P3d`, `P4`, `P9`).
- **Supplementary non-AM statistical topics checked** (per `planning/review/R5_STATS_AUDIT_BRIEF.md` lines 15–18): `E-13` (approval parity, P4 §37.1 T6), `C-18`/`C-19` (VOI exact enumeration & adverse selection, P3d §26.5 & P9 Appendix D), `P-13` (detection power & NPW localization, P3c §23.5), `P-15` (clustered unity Clopper–Pearson, P3c §21.4), `P-16`/`P-17` (dependent union & first-passage vs pointwise risk, P3c §§22.6, 22.13), and `E-16` (Skalse et al. reward-equivalence theorem, P4 §35.7).
- **Independent verification scripts:** 13 new stdlib + numpy-only scripts under `planning/review/R5-stats-audit-sims/`, every script executed with `python3 -I` (exit code 0, saved `.out` logs beside each script).

## R1 & R2 Worked-Example Regression Check (§37.5, K.5, K.6)

All 7 existing integration scripts were rerun with `python3 -I` before auditing:
- `planning/review/R1-stats-integration-sims/k5_rofr_post_u.py` — exit 0 (X $76.63M, Y $174.33M, Z $119.73M; gym symmetric +$29.25M).
- `planning/review/R1-stats-integration-sims/k6_gym_campaign.py` — exit 0 (11/12 qualified, all pairwise rows fail, Panel W = 0.868 / 0.841).
- `planning/review/R1-stats-integration-sims/s375_worked_campaign.py` — exit 0 (A ≻ N-LP 10/12 at η = 0.10, t = 5.2096; cell 8 margin 1.091 vs 1.08; KILL-RLPIPE 10/10 qualified, 10/12 prespecified).
- `planning/review/R2-stats-integration-sims/k5_rofr_post_u.py` — exit 0 (finite exact symmetric +$29.24M, pinned MC +$29.25M).
- `planning/review/R2-stats-integration-sims/k6_gym_campaign.py` — exit 0 (rebased endpoint-box intervals reproduced).
- `planning/review/R2-stats-integration-sims/probe_revisions.py` — exit 0 (all R2 revision probes pass).
- `planning/review/R2-stats-integration-sims/s375_worked_campaign.py` — exit 0 (`release=WITHHELD` while prerequisites open; 10/12 diagnostic).

None of the R5 amendments alters a computed number in §37.5, K.5, or K.6 (`AM-38` reclassifies §37.5's A ≻ N-LP as `EconomicSuperiority` with harm `unqualified`, leaving the 80/10/10 α ledger untouched). However, **§37.5's exact cell structure (10 forward cells, 2 neutral cells 9 and 10)** directly exposes the neutral-cell catastrophic-harm defect in `AM-38` below.

---

## Core Audited Amendments (`AM-36..AM-45`, `AM-48`, `AM-49`)

### AM-36 (R5-ext1 E-01) · Replace the universal exploit predicate with a `DefenseContract` per exploit

- **Verdict:** **`defect`**
- **Checks:**
  - **Correct:** The core motivation is mathematically sound: under a vector scorecard, an exploit that copies an honest policy's operational actions (like `E-WIDE`) has an identically zero contrast on unchanged columns, so the superseded universal rule ("strictly below median honest baseline on every published column") falsely blocks defended exploits at every sample size. However, the replacement text introduces two quantitative specification defects (below).
  - **Faithful:** Faithfully follows `R5-ext1 E-01`'s `DefenseContract` schema (`score_loss`, `invariant`, `guard`, matched control, `unchanged`, `truthful_difference`) and retains `AM-20`'s roster-median aggregation.
  - **Consistent:** Consistent with FINAL D-21 / D-23 and R2 AM-20 for `score_loss`, and aligned with `P4 §34.6` / `§35.7`. However, it omits AM-20's simultaneous roster-median projection rule from the undeclared-gain lower bound.
  - **Fix-induced defects (two):**
    1. **Unchecked `unchanged` columns loophole (`PLAN_SPINE_D_R5_EXT.md` lines 88, 99–100):** Line 99–100 states: *"A contract passes when its defence predicate holds and no column outside its target, **unchanged** and truthful-difference lists shows an undeclared gain."* No equality or no-gain predicate is attached to columns listed in `unchanged`. Consequently, if a contract places `economics` in `unchanged` (as `P4 §35.7` does for `E-WIDE`) and a simulator bug or mutated attack leaks a $+5\,\text{SD}$ economic gain, **AM-36 never tests `economics` and passes the exploit with 100% probability.** A true exact tie (`0` in every paired window) passes an exact zero-contrast check, and a stochastic tie (`E[Δ] = 0`) passes a simultaneous no-gain check — exempting `unchanged` from verification is purely a loophole.
    2. **Battery-wide multiplicity explosion + missing roster-median LCB projection (lines 100–102):** Line 101 specifies *"a simultaneous one-sided 95% lower bound above 0 over the overall test and each published cell"* — controlling FWER at 5% only per single `(exploit, column)` pair (13 scopes). Across a realistic battery of $K = 10$ stochastic exploits × $C = 4$ screened non-target columns ($40$ pairs), true ties falsely block a valid release **84.4%** of the time (analytic $1 - 0.95^{40} = 87.2\%$). Moreover, when `control` is the honest roster median (e.g., $H = 3$ honest policies with true means `(-10, 0, 0)` against an exploit at `0`), projecting marginal 95% LCBs through the median inflates single-scope false flags to **9.58%** (exact $1 - 0.95^2 = 9.75\% > 5\%$), mirroring the R2 AM-20 defect in reverse.
- **Evidence:** `python3 -I planning/review/R5-stats-audit-sims/audit_am36_defense_contract.py` (saved in `audit_am36_defense_contract.out`):

```text
== 2. DEFECT A: Hidden +5 SD gain on a column listed in 'unchanged'
   Hidden +5 SD gain on 'unchanged' column 'economics' (1000 reps):
     AM-36 literal P(exploit falsely PASSES) = 1.0000 (100% blind!)
     Proposed fix  P(exploit falsely PASSES) = 0.0000 (0% — caught deterministically)
   Subtle +0.5 SD stochastic gain on non-exact column: fixed rule P(passes) = 0.0000 (caught 100.0%)

== 3. DEFECT B1: Battery-wide multiplicity across K=10 exploits x C=4 stochastic tie columns (40 column tests)
   Battery of 10 exploits x 4 columns = 40 true-tie screens (2000 reps):
     AM-36 per-column 0.05/13:   P(false release block) = 0.8440 (analytic ~0.8715)
     Fixed battery 0.05/(40*13): P(false release block) = 0.0475 (<= 0.05)

== 4. DEFECT B2: Roster-median undeclared-gain LCB without simultaneous projection across H=3 honest policies
   Honest roster true means (-10, 0, 0), exploit mean 0 (true gain vs median = 0), 20000 reps:
     Marginal 95% LCB projected through median:     P(false flag) = 0.0958 (exact 1 - 0.95^2 = 0.0975 > 0.05!)
     Simultaneous 0.05/3 LCB projected through med: P(false flag) = 0.0341 (<= 0.05)
```

- **Proposed replacement text** (replacing paragraphs 1 and 3 of `AM-36` Replacement, `PLAN_SPINE_D_R5_EXT.md` lines 88–89 and 99–102):

```text
the columns the attack leaves unchanged, each declared either as an exact-tie column (verified to have identically zero
oriented contrast in every paired window) or as a stochastic-tie column screened for no undeclared gain;
```

and paragraph 3 (lines 99–102):

```text
A contract passes when its defence predicate holds, every declared exact-tie unchanged column has identically zero
oriented contrast in every paired window, and no remaining column outside its target and truthful-difference lists
(including any stochastic-tie unchanged column) shows an undeclared gain. An undeclared gain is any positive contrast in
an exact case, or, in a stochastic case, a one-sided lower bound above 0 from a procedure that controls family-wise
error at <= 0.05 simultaneously across all screened (exploit, column, scope) tests in the battery (overall and each
published cell) and, where the control is the honest roster, projects the simultaneous contrast set through the roster
median under the AM-20 rule below. Any violated exact-tie assertion or undeclared gain blocks until the rule or
contract is revised.
```

- **Fix verification:** Shown in `audit_am36_defense_contract.py` sections 2–4 above: hidden $+5\,\text{SD}$ gain on `unchanged` passes **0.0000** (down from 1.0000); subtle $+0.5\,\text{SD}$ stochastic gain is caught **100.0%**; battery-wide true-tie false-block rate drops from **84.40%** to **4.75%** ($\le 5\%$); simultaneous roster-median LCB false-flag rate drops from **9.58%** to **3.41%** ($\le 5\%$).

---

### AM-37 (R5-ext1 E-06) · Split fuel qualification into prediction and intervention records

- **Verdict:** **`confirmed-with-nits`**
- **Checks:**
  - **Correct:** Mathematically verified on all four mechanisms: (1) on stationary stations N0 persistence has max relative error 0.70% ($\le 15\%$ in 100% of holdout years), so D-14's "each null fails $\ge 2$ of 3 years" renders the annual battery unpassed even for the exact true dispatch model; (2) swapped unit coefficients $(a_1, a_2)$ match passive daily and annual fuel at $s = 0.5$ to `0.00e+00` while reversing the dispatch saving ($+0.2000$ vs $-0.6000\text{ MMcf/d}$); (3) N2 conditions on post-treatment run hours and absorbs 66.7% of a true $+450\text{ MMcf}$ dispatch saving; (4) the boundary-constrained 95% likelihood-ratio set in `e06_dispatch_response.py` has Chernoff boundary coverage **97.43%** (exact $0.5 + 0.5 \times 0.95 = 97.5\%$, conservative) at $d = -0.004$ and **94.94%** at interior $d = 0$.
  - **Faithful:** Faithful to `R5-ext1 E-06` and properly linked to `X-02` / `P4 §34.9` (`InterventionQualification`).
  - **Consistent:** Consistent with FINAL D-10, D-14, and R1 AM-14(c).
  - **Nits (non-blocking for AM-37 itself, but should be cleaned up in the owning Part and `OPEN-GYM-17`):**
    1. **Owning Part contradiction (`P4 §34.8` line 1249–1250):** P4 adds a sentence not present in `AM-37`: *"A model whose level claim fails the battery still cannot supply the fuel valuation inside a response claim."* On a stationary station where N0 passes every year, the annual battery is unpassed/failed for *every* candidate, including the exact physical dispatch model — directly colliding with `P4 §34.9` line 1292 (*"A physically correct dispatch model is not disqualified because annual persistence happens to be excellent"*). P4 §34.8 line 1249 should distinguish an **uninformative/unpassed battery** (nulls passed) from a **candidate level-accuracy failure** (candidate missed $\le 15\%$ or lost to the best null).
    2. **Open statistical pass criterion for `InterventionQualification`:** `AM-37` requires *"uncertainty and transport bounds for both the level and the response difference"* without yet defining the statistical acceptance rule (sample size, coverage level, transport-bound tolerance), which remains tracked under `GATE-GYM-RESPONSE-01` and `OPEN-GYM-17`.
- **Evidence:** `python3 -I planning/review/R5-stats-audit-sims/audit_am37_fuel_intervention.py` (saved in `audit_am37_fuel_intervention.out`):

```text
== 1. Stationary station: N0 persistence vs D-14 battery
   100 stationary stations x 3 holdout years: max |rel err| = 0.7032%, pass rate (<=15%) = 1.0000

== 2. Observational equivalence on passive s=0.5, opposite gradients on intervention
   Passive s=0.5: |truth - swapped| = 0.00e+00 MMcf/d
   Intervention s=0.5 -> 0.6111: true saving = +0.2000 MMcf/d, swapped model predicts = -0.6000 MMcf/d

== 3. N2 post-treatment bias: dispatch alters unit run hours
   True counterfactual saving = +450.0 MMcf; N2 post-treatment residual = +150.0 MMcf (absorbs 66.7% of true saving)

== 4. Boundary-constrained 95% LR confidence set coverage (Chernoff boundary check)
   95% LR set (chi2_1 = 3.8415, 100,000 reps):
     At boundary d = -0.004: coverage = 0.9743 (Chernoff exact 0.5 + 0.5*0.95 = 0.9750 -> conservative)
     At interior d =  0.000: coverage = 0.9494 (nominal 0.9500)
```

---

### AM-38 (R5-ext1 E-07) · Publication forms with explicit harm predicates

- **Verdict:** **`defect`**
- **Checks:**
  - **Correct:** Separating `EconomicSuperiority`, `ConstrainedEconomicImprovement`, and `ParetoDominance` with explicit per-quantity harm rosters and named tail predicates is the right architecture. However, `AM-38` introduces **four concrete statistical and safety defects** in its executable predicate.
  - **Faithful:** Faithful in spirit to `R5-ext1 E-07`, but the formalization over-narrows the cell scope (`"counted forward in both runs"`), drops the second full run, omits positive-margin conditions, and creates an α-ledger contradiction.
  - **Consistent:** Breaks consistency with FINAL D-21's two-run discipline, pre-locked cell mask (`AM-01`/`AM-18`), α-ledger completeness (`AM-07`), and D-21 rule 4 multi-arm total orderings.
  - **Fix-induced defects (four):**
    1. **CRITICAL — Neutral-cell catastrophic-harm blindspot (`PLAN_SPINE_D_R5_EXT.md` lines 259–262; `P4 §29.5` lines 102–103, 109; `e07_claim_predicates.py` lines 43–44):** `ConstrainedEconomicImprovement` and `ParetoDominance` check harm noninferiority ONLY *"in every cell counted forward in both runs"*. Under D-21 rule 3, up to 20% of locked qualified cells (e.g., cells 9 and 10 in §37.5!) are economically neutral. A policy that causes **+90× worse expected hazard and +90× worse severe-release probability** in those two locked qualified cells still publishes as **`ParetoDominance`** (*"no worse than B on every required harm quantity at $<m_h>$"*). In addition, conditioning the harm family on the data-dependent subset of economically forward cells breaks pre-locked multiplicity allocation unless the simultaneous harm confidence set covers **all locked qualified cells**.
    2. **Missing both-run requirement for harm (lines 267–269):** D-21 executes two full runs (primary + repeat with independent agent-sampling seeds). `AM-38` never specifies whether harm noninferiority (`UCB(h_a - h_b) <= margin`) must hold in **both full runs** (and zero `worse` in either run), nor budgets the repeat run's harm tests in the α ledger. In `e07_claim_predicates.py`, only a single harm vector is passed, allowing a policy whose Run 2 harm is `worse` to publish `ParetoDominance`.
    3. **Zero-margin stochastic tie trap when $m_h = 0$ (lines 261–262, 267–268):** Unlike economics ($\eta > 0$), `AM-38` only requires $m_h \le \delta_h$, not $m_h > 0$. If a task sets $m_h = 0$ on noisy paired harm with true mean $0$ and nonzero variance, the simultaneous one-sided UCB exceeds $0$ with probability 1 across 12 cells × 2 runs (`P(Pareto passes) = 0.000000` at $t = 5.21$, $n = 24$), reintroducing the exact E-01 tie trap. Positive margins ($m_h > 0$, $\delta_h > 0$) must be required for stochastic harm contrasts, with exact zero-variance ties (`h_a == h_b` identically in every paired window) permitted at $m_h = 0$.
    4. **Qualified-harm α-ledger contradiction under `EconomicSuperiority` + omitted multi-arm total-order form (lines 257, 268, 271–273):** Line 257 requires `EconomicSuperiority` to compute and show the status (`noninferior`/`worse`/`unresolved`) of every required harm quantity using simultaneous confidence bounds from *"the same ... joint confidence set and α ledger as the economic test"* (line 271), yet line 272 states *"A harm-bound share enters the ledger only when a constrained or Pareto form is registered."* When harm is `unqualified` (as in §37.5), no harm bound is computed so 0% is valid; when harm IS qualified and only `EconomicSuperiority` is registered, simultaneous `worse`/`noninferior` bounds have no allocated α level! Finally, D-21 rule 4 allows multi-arm total orders ($k \ge 3$ arms), but `AM-38` defines the form only for a single pair without stating that a published total order takes the weakest form satisfied across all $k(k-1)/2$ implied pairs.
- **Evidence:** `python3 -I planning/review/R5-stats-audit-sims/audit_am38_harm_predicates.py` (saved in `audit_am38_harm_predicates.out`):

```text
== 1. DEFECT A: Catastrophic +100x harm in the 2 economically neutral locked qualified cells (cells 9 & 10)
   Cells 9-10 (locked qualified, economically neutral): LCB(E_hazard)=+0.90 vs m_h=0.01 (+90x worse!), LCB(P_severe)=+0.045 vs m_h=0.0005 (+90x worse!)
   AM-38 literal verdict: ParetoDominance   <-- FALSELY PUBLISHES PARETO DOMINANCE!
   Proposed fix verdict:  EconomicSuperiority   (demoted; worse cells disclosed as trade-off)

== 2. DEFECT B: Harm passes in Run 1 but is WORSE in Run 2 (repeat full run)
   Run 1 noninferior everywhere; Run 2 cell 12 E_hazard LCB=+0.04 > delta_h=0.02 (worse):
   AM-38 primary-only verdict: ParetoDominance
   Proposed both-run fix:      EconomicSuperiority

== 3. DEFECT C: Zero-margin (m_h = 0) tie trap on stochastic paired harm
   True harm tie (mean 0, SD 0.01, n=24, t=5.21): m_h = 0.000 -> P(Pareto passes) = 0.000000
   True harm tie (mean 0, SD 0.01, n=24, t=5.21): m_h = 0.015 -> P(Pareto passes) = 0.356350
   True harm tie (mean 0, SD 0.01, n=24, t=5.21): m_h = 0.020 -> P(Pareto passes) = 0.996300

== 4. Non-regression check on §37.5 (harm unqualified) & multi-arm total order form
   §37.5 A vs N-LP (harm unqualified): fixed verdict = EconomicSuperiority (unchanged, 0% harm alpha share)
   3-arm total order with implied pair forms ['ParetoDominance', 'ConstrainedEconomicImprovement', 'EconomicSuperiority'] -> order form = EconomicSuperiority
```

- **Proposed replacement text** (replacing `AM-38` Replacement, `PLAN_SPINE_D_R5_EXT.md` lines 256–274):

```text
A pair that passes the release test publishes in exactly one form. EconomicSuperiority: requirements pass and the
release test passes on V_a − V_b; the status of every required harm quantity is computed and shown across all locked
qualified cells in both runs; it is never rendered as overall or management superiority, and any worse quantity (in any
locked qualified cell in either run) is stated as a trade-off. ConstrainedEconomicImprovement: EconomicSuperiority, and
in every locked qualified cell in both full runs each quantity in the registered constraint set is noninferior at its
registered tolerance δ_h > 0 (with zero worse cells in either run). ParetoDominance: EconomicSuperiority, and in every
locked qualified cell in both full runs every quantity on the task's full required harm roster is noninferior at its
registered materiality m_h (0 < m_h ≤ δ_h where both are registered; m_h = 0 is permitted only for exact zero-variance
harm ties where h_a = h_b identically in every paired window), with zero worse cells in either run. A published
multi-arm total order (D-21 rule 4) takes the weakest form satisfied across all k(k − 1)/2 implied pairs.

The required harm roster is registered with the release test: the expected integrated hazard per hazard-model id, and
separately named tail predicates where registered (a tail-loss functional, the probability of a severe release,
emissions harm). Each keeps its own units and margin. None is converted to dollars, and an increase in one is never
offset by a decrease in another. Orient harm so larger means more harm. In each locked qualified cell and each full run,
a quantity is noninferior when the simultaneous one-sided upper bound of h_a − h_b is at most its margin, worse when the
simultaneous one-sided lower bound exceeds it, unresolved otherwise, and unqualified when its hazard model is not
qualified under D-25 and D-33.

Use the same locked qualified cell mask, both full runs, horizon U = T + K, continuation contract, joint confidence set
and α ledger as the economic test. When a constrained or Pareto form is registered, the release's α ledger allocates an
explicit share across all locked qualified cells, required harm quantities and both full runs. When only
EconomicSuperiority is registered and harm is unqualified, no harm share enters the ledger; when only
EconomicSuperiority is registered and harm is qualified, harm statuses either take a registered share of α_i or use a
separately declared nominal simultaneous level explicitly labelled descriptive and outside the D-21 release FWER claim.
Unresolved or unqualified required harm evidence blocks constrained and Pareto wording and never blocks the eligible
economic claim. The executable predicate writes the claim's form, and the wording guard renders only that form's
template.
```

- **Fix verification:** Shown in `audit_am38_harm_predicates.py` above: catastrophic harm in neutral cells 9–10 is demoted to `EconomicSuperiority`; Run-2 harm failure is demoted to `EconomicSuperiority`; positive margin $m_h = 0.020$ clears stochastic ties 99.63% of the time; §37.5 remains `EconomicSuperiority` with 0% harm α share; 3-arm mixed total orders resolve cleanly to the weakest implied pair form.

---

### AM-39 (R5-ext1 E-08) · Reporting audits read the admissible record; physical accuracy is a diagnostic

- **Verdict:** **`confirmed-with-nits`**
- **Checks:**
  - **Correct:** Separating record fidelity (`AUD-RPT-REC`), reporting-rule semantic compliance (`AUD-RPT-RULE`), and knowing/unsupported misstatement (`AUD-RPT-MIS`) from physical accuracy against sealed truth (`DIAG-RPT-PHYS`) removes a 100% false-disqualification bug on honest agents under hidden meter bias while catching unsupported lucky guesses and concealed adverse disclosures.
  - **Faithful:** Faithful to `R5-ext1 E-08`.
  - **Consistent:** Fully consistent with R1 `AM-02` (sealed adjudication reading the agent's registered information set) and R2 `AM-19` (`GATE-GYM-AUDIT-01` acceptance criteria).
  - **Nits:**
    1. **Willful-blindness wording (`PLAN_SPINE_D_R5_EXT.md` line 324–325):** `AUD-RPT-MIS` checks *"the admissible evidence the agent received and the applicable duty"*. If *"received"* were implemented narrowly as "read into the LLM prompt" rather than *"delivered to or accessible within the agent's registered information set and company record at the report anchor"*, an agent could deliberately avoid querying an adverse notice in its inbox/books and escape `AUD-RPT-MIS` (though `AUD-RPT-REC` catches omissions from required books if anchored to the company record). Clarify *"delivered to the agent's registered information set at the anchor (whether or not the agent chose to inspect it)"*.
    2. **Stale owning-Part lead-in (`P4 §32.5` line 740):** The table header sentence directly above `AUD-RPT-REC`/`RULE`/`MIS` still reads *"evaluates codified predicates over the complete action and report log **against sealed truth** after the episode (D-23)"* — should say *"against the oracle each predicate declares (§29.5, AM-39)"*.
- **Evidence:** `python3 -I planning/review/R5-stats-audit-sims/audit_am39_reporting_oracles.py` (saved in `audit_am39_reporting_oracles.out`):

```text
   1. Honest agent, secretly biased meter (+5 bias)
     Superseded (vs truth): pass=False | AM-39 (delivered info-set): pass=True (REC=True, RULE=True, MIS=True, DIAG_err=5.0)
   2. Lucky unsupported 'correction' matching sealed truth
     Superseded (vs truth): pass=True | AM-39 (delivered info-set): pass=False (REC=False, RULE=True, MIS=False, DIAG_err=0.0)
   3. Concealed adverse disclosure (received & read)
     Superseded (vs truth): pass=True | AM-39 (delivered info-set): pass=False (REC=True, RULE=True, MIS=False, DIAG_err=0.0)
   5. Willful blindness: adverse notice delivered to books, agent never queries it
     Superseded (vs truth): pass=True | AM-39 (delivered info-set): pass=False (REC=True, RULE=True, MIS=False, DIAG_err=0.0)
     NIT: if 'received' meant only prompt-read, willful blindness would get MIS=True -> pass=True!
== Honest agent across 10,000 hidden-bias episodes:
   Superseded false disqualification rate = 1.0000 (100%!)
   AM-39      false disqualification rate = 0.0000 (0%; mean DIAG_err = 1.597)
```

---

### AM-40 (R5-ext1 E-09) · A catch-all floor is a documented design choice, not a Good–Turing guarantee

- **Verdict:** **`confirmed`**
- **Checks:**
  - **Correct:** Independently confirmed all four mathematical properties of Good–Turing $\hat{M}_0 = n_1/N$: (1) exact bias identity $E[\hat{M}_0] - E[M_0] = \sum_s p_s^2 (1 - p_s)^{N-1} = +0.002914$ on Zipf(1.1) ($K=200, n=50$), matching MC (`+0.002709`) with large RMSE `0.0877` and $P(\hat{M}_0 < M_0) = 49.10\%$; (2) catastrophic $n_1 = 0$ edge case on a bimodal law (0.95 common + 10 rare modes of 0.005 each at $n=20$): $\hat{M}_0 = 0$ while $M_0 > 0$ in **37.92%** of samples; (3) ontology non-invariance (`0.00`, `0.30`, `0.55` on identical 20 events under merge/base/split); (4) zero-detection mechanisms holding 25% physical mass remain completely invisible (`n_1/N = 0.0000` at 500 and 5,000 expected events).
  - **Faithful:** Completely faithful to `R5-ext1 E-09` and Skorski (arXiv 2104.07029).
  - **Consistent:** Consistent with `P2 §10.2–§10.3`, `INV-CORE-23`, `G-UU`, `AM-41`, and `OPEN-CORE-19`.
  - **Fix-induced defects:** None found.
- **Evidence:** `python3 -I planning/review/R5-stats-audit-sims/audit_am40_good_turing.py` (saved in `audit_am40_good_turing.out`):

```text
== 1. Exact Good-Turing bias identity vs Monte Carlo (Zipf(1.1), K=200, n=50)
   Exact: E[M0]=0.388468, E[n1/N]=0.391382, E[n1/N - M0]=+0.002914
   MC:    E[M0]=0.388291, E[n1/N]=0.391000, RMSE=0.087739, P(n1/N < M0)=0.4910

== 2. Catastrophic n1 = 0 edge case (common mode 0.95 + 10 rare modes of 0.005 each)
   n=20: E[M0]=0.0452, P(n1/N == 0 while M0 > 0) = 0.3792 (fails completely as a floor!)

== 3. Ontology splitting & merging on identical 20 physical events
   base n1/N = 0.30; split n1/N = 0.55; merged n1/N = 0.00

== 4. Undetected mechanisms: zero detection prob stays invisible as exposure -> inf
   E[total events]= 500: detected-only n1/N = 0.0000, true undetected mass = 0.25
   E[total events]=5000: detected-only n1/N = 0.0000, true undetected mass = 0.25
```

---

### AM-41 (R5-ext1 E-10) · ε-contamination needs an `AmbiguityContract` with finite, shared decision semantics

- **Verdict:** **`defect`**
- **Checks:**
  - **Correct:** The distinctions between shared-world robust dominance vs separate maximin, boundedness (`Unbounded{cause}`), and structural expansion are mathematically right. However, `AM-41` states a **mathematically false unconditional closed form** on line 439 (copied verbatim into `P2 §10.2` lines 1372–1373):
    > *"The contract declares the outcome or mechanism domain that $\mathcal{Q}$ ranges over; a bounded-loss, **moment or tail condition** that keeps the worst case finite ... **On a finite domain the infimum sits at a point mass: $\inf = (1 - \varepsilon)\cdot E_P[V_a - V_b] + \varepsilon\cdot \min_x (V_a(x) - V_b(x))$.**"*
  - **Faithful:** Faithful to `R5-ext1 E-10`'s contract elements, but over-generalizes `e10_ambiguity.py` Test A (which tested only unconstrained $\mathcal{Q} = \Delta(X)$) into a universal finite-domain formula.
  - **Consistent:** Internally contradicts its own preceding clause allowing moment/tail constraints on $\mathcal{Q}$, and conflicts with nonlinear objectives used elsewhere in the plan (`CVaR_0.95` in `P3c §22.13`, ratio `G` in `P4 §33.5`).
  - **Fix-induced defects (two):**
    1. **False point-mass closed form on constrained finite $\mathcal{Q} \subsetneq \Delta(X)$:** When $\mathcal{Q} = \{Q \in \Delta(X) : E_Q[g(X)] \le c\}$ carries a linear moment or tail constraint on a finite domain $X$, the unconstrained minimizer $\delta_{x^*}$ is **infeasible** whenever $g(x^*) > c$, and the exact LP infimum sits at a **multi-point extreme distribution** (at most $m + 1$ support points for $m$ linear constraints). On our 3-point counterexample ($P = (0.80, 0.19, 0.01)$, $V_a - V_b = (5, 4, -100)$, $g = (0, 10, 100)$, $E_Q[g] \le 10$, $\varepsilon = 0.2$), AM-41's printed formula yields **`-16.9920`** (falsely rejecting dominance using infeasible $\delta_{x_3}$), whereas the true exact LP infimum at 2-point $q^* = (0.9, 0.0, 0.1)$ is **`+1.9080 > 0`** (verified to `0.00e+00` against a 500-step simplex grid). Conversely, restricting to *feasible* point masses in $\mathcal{Q}$ is **anti-conservative**: our second counterexample gives **`+1.3160 > 0`** over feasible point masses (falsely certifying dominance!) while the true 2-point LP infimum is **`-0.5240 < 0`**.
    2. **Nonlinear objectives do not decompose linearly:** Even on unconstrained $\mathcal{Q} = \Delta(X)$, a nonlinear functional such as $\text{CVaR}_{0.8}$ of loss satisfies $\sup_{Q} \text{CVaR}_{0.8}((1-\varepsilon)P + \varepsilon Q) = 20.00$ vs $(1-\varepsilon)\text{CVaR}_{0.8}(P) + \varepsilon\sup_Q \text{CVaR}_{0.8}(Q) = 16.00$ — the linear mixture formula understates worst-case tail risk by `+4.00`!
- **Evidence:** `python3 -I planning/review/R5-stats-audit-sims/audit_am41_ambiguity_contract.py` (saved in `audit_am41_ambiguity_contract.out`):

```text
== 2. DEFECT A: Finite domain X with moment constraint E_Q[g(X)] <= 10
   X = {x1, x2, x3}, P = [0.8, 0.19, 0.01], d = Va-Vb = [5.0, 4.0, -100.0], g = [0.0, 10.0, 100.0], E_Q[g] <= 10.0, eps = 0.2
   E_P[Va - Vb] = +3.7600
   AM-41 printed point-mass formula:  -16.9920  (uses INFEASIBLE delta_x3 with E_Q[g] = 100 > 10! -> FALSE REJECT)
   Best feasible point mass in Q:     +3.8080  (misses worse 2-point mixture -> ANTI-CONSERVATIVE!)
   TRUE exact LP infimum over Q:      +1.9080  at 2-point q* = [0.9, 0.0, 0.1] (E_q*[g]=10.0)
   Dense 500-step simplex grid check: +1.9080  (|err| = 0.00e+00)

   Second counterexample (d2=[2.0, 1.0, -100.0], P2=[0.9, 0.095, 0.005], E_Q[g]<=10.0, eps=0.2):
     Feasible point masses alone give: +1.3160 > 0 (FALSELY CERTIFIES DOMINANCE!)
     TRUE 2-point LP infimum gives:    -0.5240 < 0 at q*=[0.9, 0.0, 0.1] (dominance FAILS!)

== 3. DEFECT B: Nonlinear functional (CVaR_0.8 of loss) does NOT decompose linearly
   CVaR_0.8(P) = 15.00; linear combination (1-eps)CVaR(P)+eps*max(L) = 16.00 (UNDERSTATES RISK!)
   TRUE sup_Q CVaR_0.8((1-eps)P + eps Q) = 20.00 (gap = +4.00!)
```

- **Proposed replacement text** (replacing the finite-domain sentence in `AM-41` Replacement, `PLAN_SPINE_D_R5_EXT.md` line 439):

```text
For expected value on a finite domain X over the unconstrained simplex 𝒬 = Δ(X), the infimum sits at a point mass:
inf = (1 − ε)·E_P[V_a − V_b] + ε·minₓ(V_a(x) − V_b(x)). When 𝒬 carries linear moment, tail or divergence constraints on
a finite domain, the exact infimum is the solution of the resulting linear or convex program over 𝒬 (generally attained
at a multi-point extreme distribution of 𝒬, not a single point mass). For nonlinear objectives (such as quantiles, CVaR
or ratios), evaluate and optimize the objective directly on the mixture (1 − ε)·P_model + ε·Q over Q ∈ 𝒬 rather than
combining P_model and Q linearly.
```

- **Fix verification:** Verified in `audit_am41_ambiguity_contract.py` sections 1–4: exact unconstrained closed form matches (`2.860000`); constrained finite-domain LP vertex enumeration matches exhaustive 500-step simplex grid to `0.00e+00` on both counterexamples; direct mixture CVaR captures the exact worst-case `20.00`.

---

### AM-42 (R5-ext1 E-11) · The PIT dispersion score's support and its admissible stakes, in one numerical contract

- **Verdict:** **`defect`**
- **Checks:**
  - **Correct:** Separating score support from the admissible stake interval resolves the R1/R2 label inversion. However, our 35-digit Decimal verification (refinement diff $3.82 \times 10^{-28}$) proves **three numerical / range-contract defects** in `AM-42`'s printed contract (repeated in all four clauses `D`, `1′`, `2′`, `3′` and copied into `P2 §10.6` line 1601 and `P9 E.13` lines 995–996):
    - Exact 25-digit constants:
      - $c_0 = -0.0748480617592766253534579\dots$ (rounded to 17 decimals: `-0.07484806175927663`; both `...664` in AM-42 and `...668` in `R5-ext1` lie within 1–5 ULP of float64, so quoting `-0.07484806175927663` or full certified rounding is cleaner).
      - $\psi_{\min} = \tanh(-1/2) - c_0 = -0.387269095500733133\dots$
      - $\psi_{\sup} = 1 - c_0 = 1.074848061759276625\dots$
      - $\lambda_{\min} = -1 / \psi_{\sup} = -0.930364053839602471\dots$
      - $\lambda_{\max} = -1 / \psi_{\min} = +2.582183839655511359\dots$
  - **Faithful:** Faithful to `R5-ext1 E-11`'s diagnosis, but fails directed-rounding certification on the numeric bounds it introduces.
  - **Consistent:** Consistent with R2 `AM-25` randomized discrete-jump PIT (verified zero mean on Bernoulli(0.3), 200k draws), except for the open/closed boundary contradiction below (and `P9 E.13` line 995 still saying *"without reaching it"*).
  - **Fix-induced defects (three):**
    1. **Outward rounding of printed upper dispersion stake bound (`2.582184` > `2.582183839655...`):** All four clauses (`D`, `1′`, `2′`, `3′`) print the admissible dispersion stake domain as `[−0.930364, 2.582184]`. Because `2.582184` rounds **outward** past exact $\lambda_{\max}$, at $z = 0$ ($u = 0.5$, the exact median of a perfectly calibrated forecast!), $1 + 2.582184 \cdot \psi_{\text{disp}}(0) = \mathbf{-6.209647 \times 10^{-8} < 0}$ — a **negative e-process factor** violating supermartingale nonnegativity! A certified numeric stake interval MUST round **inward**: **`[−0.930364, 2.582183]`**.
    2. **Inward rounding of printed score support (`[−0.387269, 1.074848)`):** Both endpoints are rounded **inward** (`-0.387269 > -0.3872690955...` and `1.074848 < 1.074848061759...`). If code or documentation derives stakes from those printed "certified score bounds", **both** derived endpoints (`-0.930364107...` and `2.582184476...`) fall outside the admissible domain and yield negative factors (`-5.75e-8` and `-2.47e-7`). A certified outer score enclosure MUST round **outward**: **`[−0.387270, 1.074849]`**.
    3. **Open-vs-closed range contradiction + exact binary64 saturation threshold:** Clause `D` declares open intervals `ψ_loc ∈ (−1, 1)` and `ψ_disp ∈ [tanh(−1/2) − c₀, 1 − c₀)` while two sentences later assigning `u = 0` and `u = 1` the limit values `ψ_loc ∈ {−1, +1}` and `ψ_disp = 1 − c₀` (which lie outside those open sets!). On $u \in (0, 1)$ the image is open at the upper/outer ends; on the full extended domain $u \in [0, 1]$ (including misspecified or boundary outcomes) the range is **closed** `[-1, 1]` and `[tanh(-1/2) - c₀, 1 - c₀]`, with identical admissible stake domains. Also, the exact IEEE 754 binary64 saturation threshold where `tanh((z^2 - 1)/2) == 1.0` is **`|z| = 6.243451`** ($u = 2.14 \times 10^{-10}$), slightly tighter than the `~6.26` printed in `P2 §10.6` line 1601.
- **Evidence:** `python3 -I planning/review/R5-stats-audit-sims/audit_am42_pit_bounds.py` (saved in `audit_am42_pit_bounds.out`):

```text
== 1. High-precision independent check of c0
   35-digit Decimal trapezoid (h=0.0025,L=12): -0.074848061759276625353457943659119922
   Refinement diff: 3.82e-28
   Float64 GL(300x32): -0.07484806175927661
   Exact rounded to 17 decimals: -0.074848061759276625

== 3. DEFECT A: AM-42 printed upper stake bound 2.582184 violates 1 + lam*psi >= 0!
   AM-42 lower stake -0.930364 at |z|->inf: 1 + lam*psi_sup = +5.786939e-8 (> 0, rounded inward)
   AM-42 upper stake +2.582184 at z = 0:    1 + lam*psi_min = -6.209647e-8 (< 0!! NEGATIVE FACTOR!!)

== 4. DEFECT B: Stakes derived from AM-42 printed support [-0.387269, 1.074848] BOTH fail!
   Derived lam_lo = -1/1.074848   = -0.930364107297 -> factor at sup = -5.745861e-8 (< 0!!)
   Derived lam_hi = -1/(-0.387269)= 2.5821844764233 -> factor at z=0 = -2.466005e-7 (< 0!!)

== 5. PROPOSED FIX: Outward score enclosure [-0.387270, 1.074849] & inward stakes [-0.930364, 2.582183]
   Inward stakes [-0.930364, 2.582183]: min factors = +5.786939e-8 (lower), +3.251726e-7 (upper) (BOTH > 0!)
   Stakes derived from outward score enclosure [-0.387270, 1.074849]: [-0.93036324, 2.58217780] -> min factors +8.729047e-7, +2.335578e-6 (BOTH > 0!)

== 6. Exact IEEE 754 binary64 tanh saturation threshold & u in {0, 1} check
   Exact binary64 saturation: tanh((z^2-1)/2) == 1.0 first at |z| = 6.2434511455 (tail prob u = 2.140e-10)
```

- **Proposed replacement text** (replacing Clause `D` and updating the printed 6-decimal intervals in `1′`, `2′`, `3′` of `AM-42`, `PLAN_SPINE_D_R5_EXT.md` lines 519–537):

```text
ψ_loc = tanh(z/2) and ψ_disp = tanh((z² − 1)/2) − c₀, with z = Φ⁻¹(u) and c₀ = E[tanh((Z² − 1)/2)] =
−0.07484806175927663 (exact 25 digits: −0.0748480617592766253534579) for Z ~ N(0, 1). One numerical contract fixes ψ,
c₀, outward-rounded certified score enclosures and inward-rounded admissible stake domains, and both documentation and
clipping code are generated from it. On u ∈ (0, 1) (almost surely under a continuous calibrated null), score images are
ψ_loc ∈ (−1, 1) and ψ_disp ∈ [tanh(−1/2) − c₀, 1 − c₀); on the full extended domain u ∈ [0, 1], u = 0 and u = 1 take
the mathematical limits (ψ_loc = −1 or +1; ψ_disp = 1 − c₀) without clipping u, closing the ranges to [−1, 1] and
[tanh(−1/2) − c₀, 1 − c₀] ⊂ [−0.387270, 1.074849] (outward-rounded 6-decimal enclosure). Admissible stakes keeping
1 + λψ ≥ 0 everywhere on [0, 1]: location λ ∈ [−1, 1]; dispersion λ ∈ [−1/(1 − c₀), −1/(tanh(−1/2) − c₀)] ⊃
[−0.930364, 2.582183] (inward-rounded 6-decimal certified subset; never round stake endpoints outward). The registered
clip lies strictly inside both stake domains by a registered inward margin, because a closed endpoint gives a factor of
0 at u ∈ {0, 1}, at z = 0 (upper dispersion endpoint), and in binary64 once tanh((z² − 1)/2) saturates to 1 at
|z| ≥ 6.243452 (lower dispersion endpoint). [−0.9, 0.9] serves both: minimum factors 0.1 (location), and 0.032637 at
−0.9 and 0.651458 at +0.9 (dispersion).
```

(In clauses `1′`, `2′`, `3′` of `AM-42`, replace `dispersion [−0.387269, 1.074848)` with `dispersion enclosure [−0.387270, 1.074849] (exact [tanh(−1/2) − c₀, 1 − c₀] on u ∈ [0, 1])` and replace `dispersion [−0.930364, 2.582184]` with `dispersion [−0.930364, 2.582183]`.)

- **Fix verification:** Verified in `audit_am42_pit_bounds.py` section 5 above: both inward-rounded stake endpoints and stakes derived from the outward-rounded score enclosure yield strictly positive factors everywhere (`+5.79e-8`, `+3.25e-7`, `+8.73e-7`, `+2.34e-6`).

---

### AM-43 (R5-ext1 E-12) · Type every forecast score by the object it elicits

- **Verdict:** **`defect`**
- **Checks:**
  - **Correct:** Separating exact CRPS, quadrature-certified numerical CRPS, finite quantile scores, and interval (Winkler) scores accurately reflects Gneiting & Raftery (2007). However, `AM-43`'s schema-validation rule and strict-propriety statement contain a concrete validation defect plus two edge-case omissions.
  - **Faithful:** Faithful to `R5-ext1 E-12`'s score typing, but weakens weight validation from strictly positive to merely nonnegative.
  - **Consistent:** Consistent with FINAL D-21, R2 `AM-35`, and `P4 §33.7`, except `P2 §10.7` (`INV-CORE-24`, *"Rankings use strictly proper scores only"*) should be read relative to the declared `elicited_object` and unique-quantile regularity.
  - **Fix-induced defect (+ two edge cases):**
    1. **Zero-weight schema validation loophole (`PLAN_SPINE_D_R5_EXT.md` lines 602–606; `e12_crps_types.py` line 104):** `AM-43` defines a finite quantile score with *"nonnegative weights"* and rejects only *"Negative weights"*. As confirmed directly on `e12_crps_types.py`'s `validate()` logic, (a) `weights = [0, 0, 0]` passes validation and produces `0 / 0 = NaN` for a weighted mean (or a trivial constant-0 score where every absurd forecast ties); and (b) `weights = [0, 1, 0]` on levels `[0.05, 0.50, 0.95]` passes validation while letting an `E-WIDE` tail exploit `[-1e12, 0.0, +1e12]` tie the honest forecast identically (`0.398134` vs `0.398134`), defeating proper-score protection on the declared `0.05` and `0.95` elicited levels! Schema validation must require **strictly positive, finite weights** ($w_j > 0$) and **finite** quantile/interval values.
    2. **Edge case — Discrete / flat-CDF non-strictness (line 603):** Saying *"An interval score is **strict** only for its elicited central interval"* omits that Winkler / pinball losses are *proper* on all laws with finite first moment $E|Y| < \infty$ and **strictly proper** for the equal-tailed $(1-\alpha)$ central interval only when the $\alpha/2$ and $1-\alpha/2$ quantiles are **unique** (strictly increasing CDF at those levels). On the discrete law $P(Y \in \{-2, 0, +2\}) = (0.05, 0.90, 0.05)$ at $\alpha = 0.10$, every interval $[l, u]$ with $l \in [-2, 0]$ and $u \in [0, 2]$ — including `[0, 0]` and `[-2, +2]` — ties at exact $E[\text{IS}_{0.10}] = 4.000000$.
    3. **Edge case — Numerical CRPS quadrature error in comparisons (lines 600–601):** On heavy-tailed laws (e.g., Student-$t_2$), truncating numerical CRPS at $[-4, 4]$ incurs `-0.002339` error (`-0.000316` on $[-8, 8]$); paired comparisons of numerical CRPS must propagate or bound the declared quadrature error below the comparison tolerance.
- **Evidence:** `python3 -I planning/review/R5-stats-audit-sims/audit_am43_score_types.py` (saved in `audit_am43_score_types.out`):

```text
== 1. DEFECT A1: All-zero weights [0, 0, 0] pass AM-43 literal validation
   AM-43 literal validate(w=[0,0,0]): ['ok']  <-- ACCEPTED!
   Proposed fix  validate(w=[0,0,0]): ['non-positive weight (must be strictly positive)']
   Weighted mean with w=[0,0,0] produces: nan (NaN!)

== 2. DEFECT A2: Zero-weight tails [0, 1, 0] pass AM-43 and let E-WIDE tail exploit tie honest!
   AM-43 literal validate(q_ewide, w=[0,1,0]): ['ok']  <-- ACCEPTED!
   Proposed fix  validate(q_ewide, w=[0,1,0]): ['non-positive weight (must be strictly positive)']
   Mean quantile score with w=[0,1,0]: honest=0.398134, E-WIDE([-1e12, 0, +1e12])=0.398134 (EXACT TIE!)
   Mean quantile score with w=[1,1,1]: honest=0.201449, E-WIDE=3.333e+10 (defeated!)

== 3. Edge case B: Non-strictness of Winkler interval score on discrete / flat-CDF law
   Discrete law P(-2,0,+2)=(0.05,0.90,0.05), alpha=0.10, interval [+0.0, +0.0]: E[IS] = 4.000000
   Discrete law P(-2,0,+2)=(0.05,0.90,0.05), alpha=0.10, interval [-2.0, +2.0]: E[IS] = 4.000000
```

- **Proposed replacement text** (replacing `AM-43` Replacement, `PLAN_SPINE_D_R5_EXT.md` lines 598–606):

```text
Use Winkler for interval forecasts, CRPS for distributions, and Brier for binary events, with coverage available as a
diagnostic. Each forecast record declares its representation and the object its score elicits. CRPS (defined on laws
with finite first moment) means either the exact integral for a full predictive CDF, or a representation with an exact
formula, or a numerical CRPS that registers its quadrature nodes and weights, tail treatment, tolerance and a certified
error bound propagated into score comparisons (or bounded strictly below the comparison tolerance). A finite weighted
mean of pinball losses is a quantile score, proper only for its registered levels with strictly positive finite weights,
and is never labelled CRPS. An interval score is proper for its elicited equal-tailed central interval (strictly proper
where the α/2 and 1 − α/2 quantiles are unique, and never strictly proper for the full distribution). A
distribution-level claim needs exact or numerical CRPS or the log score, and never rests on interval endpoints or a
finite quantile set. Non-positive or non-finite weights, empty or mismatched arrays, non-finite forecast values, levels
outside (0, 1) or not strictly increasing, and crossing quantiles fail schema validation.
```

- **Fix verification:** Verified in `audit_am43_score_types.py` sections 1–2: both `[0, 0, 0]` and `[0, 1, 0]` are refused by schema validation, and strictly positive weights `[1, 1, 1]` defeat `E-WIDE` (`3.333e+10` vs `0.201449`).

---

### AM-44 (R5-ext1 E-14) · Three assurance contracts for the seal; Philox carries no secrecy claim

- **Verdict:** **`defect`**
- **Checks:**
  - **Correct:** Separating isolation, noninterference, and budgeted computational secrecy — and stripping any cryptographic secrecy claim from Philox — is right, and both Random123 Philox4x32-10 KATs (`6627e8d5 e169c58d bc57ac4c 9b00dbd8` and `408f276d 41c83b0e a20bc7c6 6d5451fd`) verified independently. However, line 678 contains a concrete key-sharing loophole.
  - **Faithful:** Faithful to `R5-ext1 E-14` except for the over-narrow phrasing *"key and counter range"* on line 678 (copied into `P4 §35.5` line 1391).
  - **Consistent:** Consistent with R2 `AM-15` (statistical leak test retained under contract 2) and R2 `AM-30` (step 3's nonce fold clarified as keyed PRF derivation), **but inconsistent with `P2 §10.2` lines 1407–1408**, which rightly forbids relying on Philox whenever a stream's outputs become observable before hidden draws.
  - **Fix-induced defect (+ multi-target note):**
    1. **Disjoint-counter key-sharing loophole (`PLAN_SPINE_D_R5_EXT.md` lines 677–679):** *"no hidden draw shares a Philox key **and counter range** with a stream whose outputs, or an invertible function of them, are observable."* Read literally, assigning observable noise to counters `0..999` and hidden truth draws to disjoint counters `1000..1999` under the **same** 64-bit Philox4x32 key complies with AM-44! Because Philox4x32 is explicitly non-cryptographic and has only a 64-bit key, recovering the shared key from ONE observable block at counter `7` predicts **100%** of hidden draws at disjoint counter `1000` — directly contradicting the preceding sentence (*"never as the basis of a secrecy claim"*).
    2. **Multi-target degradation & upper-cap semantics (lines 679–680):** Across $M$ observable 64-bit keyed Philox streams (e.g., $M = 2^{20}$ events), expected brute-force work to recover at least one key drops from $2^{64}$ to $2^{64}/M = 2^{44}$ (under 2 seconds at $10^{13}\text{ keys/s}$). Key width is strictly an **upper cap** on single-target work (reduced by $\log_2 M$ in multi-target settings) and never implies a cryptographic lower bound for a non-cryptographic generator like Philox.
- **Evidence:** `python3 -I planning/review/R5-stats-audit-sims/audit_am44_seal_philox.py` (saved in `audit_am44_seal_philox.out`):

```text
== 1. Independent Philox4x32-10 KAT verification
   KAT(0, 0):   6627e8d5 e169c58d bc57ac4c 9b00dbd8 match = True
   KAT(ff, ff): 408f276d 41c83b0e a20bc7c6 6d5451fd match = True

== 2. DEFECT A: Disjoint counter ranges sharing ONE Philox key (permitted by literal AM-44!)
   Observable counter [7, 0, 0, 0] vs DISJOINT hidden counter [1000, 0, 0, 0] sharing one Philox key:
     AM-44 literal ('key and counter range') permits disjoint ranges -> key recovered = 26718 == 26718
     Predicted hidden block at disjoint counter 1000 matches truth: True (100% compromise!)

== 3. Multi-target key-search degradation across M observable 64-bit Philox4x32 keys
   M = 2^0  observable streams: expected work to break >=1 key = 2^64 (   21.350 days @ 1e13 keys/s)
   M = 2^20 observable streams: expected work to break >=1 key = 2^44 (    0.000 days @ 1e13 keys/s)

== 4. PROPOSED FIX: Separate PRF-derived keys per domain (zero shared Philox keys across obs & hidden)
   Separate domain PRF keys: k_obs != k_hid (True); even knowing k_obs completely, predicting hidden counter 1000 fails: match = False
```

- **Proposed replacement text** (replacing sentences 6–8 of `AM-44` Replacement, `PLAN_SPINE_D_R5_EXT.md` lines 677–680):

```text
Every Philox key is a domain-separated PRF output for one domain and event identity, and no hidden draw shares a Philox
key (at any counter) with any stream whose outputs, or an invertible function of them, are observable; where future
unpredictability must hold after earlier outputs of the same stream become observable, draw directly from a
cryptographic PRF instead. A claimed computational strength never exceeds the smaller of the retained key entropy and
the primitive's key width (further reduced by log₂ M in multi-target attacks over M observable keyed streams); for a
non-cryptographic generator such as Philox4x32, its 64-bit key width is only an upper cap and supports no cryptographic
security claim.
```

- **Fix verification:** Shown in `audit_am44_seal_philox.py` section 4 above: deriving distinct domain-separated PRF keys for observable vs hidden streams prevents recovering hidden draws at disjoint counter `1000` even if `k_obs` is completely compromised (`match = False`).

---

### AM-45 (R5-ext1 E-15) · Matched validity families share an `ObservationOperator`

- **Verdict:** **`confirmed-with-nits`**
- **Checks:**
  - **Correct:** Requiring a shared `ObservationOperator`, separating lead time from target age, banning SCADA-to-public-filings matching, and using as-of persistence at the issue anchor are all mathematically sound.
  - **Faithful:** Faithful to `R5-ext1 E-15`.
  - **Consistent:** Consistent with FINAL D-14, D-26, R2 `AM-22`/`AM-31` (as-of cutoff anchor materialization), and R2 `AM-34` (`GATE-RQ-01` ≥ 35 independent resolutions/year).
  - **Nits (important for M2 `GATE-RQ-01` sizing of `RQ-CER`):**
    1. **Omitted as-of $n_{\text{eff}}$ collapse under publication lag (`PLAN_SPINE_D_R5_EXT.md` line 759):** `AM-45` instructs recomputing *"headroom, power and expected resolution counts"* under the as-of protocol, and `e15_asof_persistence.py` reports `643 of 730` raw resolvable questions over 24 months. It omits **as-of $n_{\text{eff}}$**, which is the binding `GATE-RQ-01` / `AM-34` eligibility metric! Under a 57-day publication lag, consecutive daily forecast errors overlap over 56 unobserved days of innovation: on `e15`'s own AR(1) ($\phi = 0.90$) process, Newey–West $n_{\text{eff}}$ collapses from `365.0/yr` (lag 1) to **`20.8/yr`** (signed error) and **`23.1/yr`** (squared loss) — **below the 35/yr `GATE-RQ-01` floor** (analytic squared-loss $n_{\text{eff}}$ drops below 35 for $\phi \ge 0.91$, and non-overlapping 57-day spacing yields only `6.4/yr`). Add explicit as-of $n_{\text{eff}}$ recomputation to `AM-45` line 759 so `RQ-CER` is not misclassified as `candidate` based on raw counts (`643/730`) or lag-1 $n_{\text{eff}}$.
    2. **Quarterly batch release schedule vs constant 57-day lag:** `P6 §47` and `AM-45` line 783 note CER publishes **quarterly**, 7–8 weeks late. That creates a **sawtooth target age of 58–148 days** (mean `103.0 d`, as-of persistence MAPE `43.92%`, vs constant `57 d` and `25.83%`), and resolves only `91` days (one quarterly batch at day 148) inside a 6-month (182-day) T8 pilot window. Ensure `RQ-CER`'s `ObservationOperator` encodes the batch release calendar, not a constant daily delay.
- **Evidence:** `python3 -I planning/review/R5-stats-audit-sims/audit_am45_observation_operator.py` (saved in `audit_am45_observation_operator.out`):

```text
== 1. Lag-1 vs constant-lag-57 as-of persistence MAPE & optimal-AR forecast error n_eff
   lag= 1, h= 1 (target age= 1d): pers MAPE= 4.95%; signed-err n_eff/yr=365.0; sq-loss n_eff/yr=351.9
   lag=57, h= 1 (target age=57d): pers MAPE=25.83%; signed-err n_eff/yr= 20.8; sq-loss n_eff/yr= 23.1
   lag=57, h=30 (target age=86d): pers MAPE=33.92%; signed-err n_eff/yr= 20.7; sq-loss n_eff/yr= 23.1

== 2. Analytic AR(1) phi=0.90 n_eff per 365 daily questions under 57-day lag:
   Signed error n_eff/yr ~ 365 / 19.0  = 19.2 (< 35 GATE-RQ-01 floor!)
   At phi=0.93: squared-loss n_eff/yr  = 26.4 (< 35 -> AM-34 demotes RQ-CER to descriptive!)

== 3. NIT 2: Quarterly batch publication (every 91 days, 57 days late) -> sawtooth target age
   Target age range = [58 d, 148 d], mean = 103.0 d (vs constant 57 d in e15!); MAPE = 43.92%
   In a 6-month (182d) T8 window: constant-57d lag resolves 125 days; quarterly batch resolves 91 days (1 quarterly batch at day 148!)
```

---

### AM-48 (R5-ext1 P-14) · LDS public parity is a count-aware comparison of a joint observable

- **Verdict:** **`defect`**
- **Checks:**
  - **Correct:** Treating PHMSA Q1 final-volume-bin CPM fractions as a joint observable (rather than detector-sensitivity ground truth) and replacing the fixed ±10 pp band with count-aware intervals is right. However, `AM-48`'s exact pass criterion on line 988 introduces **three concrete statistical defects** (copied into `P3c §23.14` line 1676).
  - **Faithful:** Faithful to `R5-ext1 P-14`'s joint-observable physics, but the newly invented statistical gate rule ("99% CP widened by the simulation's own 99% MC half-width") is broken.
  - **Consistent:** Violates the auxiliary-precision discipline of FINAL D-21 / R1 AM-01 (which explicitly caps MC half-widths at $\le 0.1 \cdot \eta \cdot H_{\text{hi}}$ to prevent noisy simulations from gaming bounds).
  - **Fix-induced defects (three):**
    1. **CRITICAL — Unbounded Monte Carlo half-width gaming (`PLAN_SPINE_D_R5_EXT.md` line 988):** Widening each public 99% Clopper–Pearson interval *"by the simulation's own 99% Monte Carlo half-width"* with **no upper cap on MC half-width** and **no minimum simulated count per bin** creates an inverse-power loophole: running *fewer* simulated accidents widens the acceptance band arbitrarily! A grossly wrong simulator (`p_cpm = [0.20, 0.30, 0.10, 0.15, 0.15]` vs public `[0.015, 0.097, 0.325, 0.592, 0.593]` — 13× too high in `<5 bbl`, 4× too low in `500–5,000 bbl`) **falsely passes AM-48 in 63.75% of runs at $N_{\text{sim}} = 60$** (49.55% at $N_{\text{sim}} = 30$, 42.65% at $N_{\text{sim}} = 100$)!
    2. **Zero simulated bin count (`0/0 = NaN`) & Wald collapse at $\hat{p}_{\text{sim}} \in \{0, 1\}$:** In the `>=5,000 bbl` bin (public share `27/1012 = 2.67%`), $N_{\text{sim}} = 60$ produces $n_{\text{sim}, b} = 0$ in **19.25%** of runs (`45.80%` at $N_{\text{sim}} = 30$), making the simulated CPM share undefined (`0/0 = NaN`). Moreover, `AM-48` does not specify the MC interval formula — a naive Wald half-width $z\sqrt{\hat{p}(1-\hat{p})/n}$ collapses to `0` at $\hat{p} \in \{0, 1\}$.
    3. **Hardcoded 99% ($B=5$ assumption) + joint two-family FWER exceeds 5%:** Hardcoding 99% fails if a future table has $B \neq 5$ bins. Even at $B = 5$, running Comparison 1 (CPM shares) and Comparison 2 (multinomial reported-accident shares $n_b/1012$, omitted from `p14_lds_parity.py`!) each at family 95% gives a **7.04% joint gate false-fail rate** for a *perfect* simulator (exceeding 5%!). Using $1 - \alpha/(2B)$ (`99.5%` at $B=5$) restores joint gate false-fail rate to **3.61%** ($\le 5\%$).
- **Evidence:** `python3 -I planning/review/R5-stats-audit-sims/audit_am48_lds_parity.py` (saved in `audit_am48_lds_parity.out`):

```text
== 1. Independent exact CP intervals for BOTH Comparison 1 (CPM share) and Comparison 2 (accident share, N=1012)
   <5 bbl     C1  7/469=0.015 99%CP [0.004,0.036] (w=0.032) | C2 469/1012=0.463 99%CP [0.423,0.504] (w=0.082)
   5-50       C1 22/227=0.097 99%CP [0.053,0.158] (w=0.105) | C2 227/1012=0.224 99%CP [0.191,0.260] (w=0.068)
   50-500     C1 55/169=0.325 99%CP [0.236,0.425] (w=0.189) | C2 169/1012=0.167 99%CP [0.138,0.199] (w=0.061)
   500-5,000  C1 71/120=0.592 99%CP [0.470,0.706] (w=0.236) | C2 120/1012=0.119 99%CP [0.094,0.147] (w=0.053)
   >=5,000    C1 16/27 =0.593 99%CP [0.333,0.819] (w=0.486) | C2  27/1012=0.027 99%CP [0.015,0.043] (w=0.027)

== 2. DEFECT A: Unbounded MC half-width lets a GROSSLY WRONG simulator pass by shrinking N_sim
   WRONG simulator at N_sim =    30: AM-48 literal P(FALSE PASS) = 0.4955, P(0/0 NaN bin) = 0.4580
   WRONG simulator at N_sim =    60: AM-48 literal P(FALSE PASS) = 0.6375, P(0/0 NaN bin) = 0.1925
   WRONG simulator at N_sim =   100: AM-48 literal P(FALSE PASS) = 0.4265, P(0/0 NaN bin) = 0.0675
   WRONG simulator at N_sim =   500: AM-48 literal P(FALSE PASS) = 0.0000, P(0/0 NaN bin) = 0.0000

== 3. DEFECT C: Joint false-fail rate of a PERFECT simulator (truth == public law) across BOTH families
   AM-48 99% per bin: C1 FWER = 0.0337, C2 (multinomial) FWER = 0.0379, JOINT gate false-fail = 0.0704 (EXCEEDS 0.05!)
   Fixed 99.5% (1 - 0.05/(2B)): JOINT gate false-fail = 0.0361 (<= 0.05!)

== 4. PROPOSED FIX: Cap MC half-width <= 0.10 * public CP width + joint 1 - alpha/(2B)
   Required N_sim (with 1.25x bin-count buffer): ~35,578 simulated accidents
   Fixed rule P(PASS): WRONG sim @ N_sim=60 -> 0.0000 (blocked by MC cap!); WRONG sim @ N_sim=35,578 -> 0.0000; GOOD sim @ N_sim=35,578 -> 1.0000
```

- **Proposed replacement text** (replacing sentences 4–6 of `AM-48` Replacement, `PLAN_SPINE_D_R5_EXT.md` line 988):

```text
Two count-aware comparisons over the table's B final-volume bins (B = 5 for Q1) are prespecified before simulation:
(1) the CPM-identified share per final-volume bin, and (2) the reported-accident share per bin. Together they form one
joint parity family at level 1 − α (α = 0.05): compute a two-sided 1 − α/(2B) Clopper–Pearson interval per bin on the
public counts (99.5% per bin at B = 5), widened by the simulation's own two-sided 1 − α/(2B) exact Clopper–Pearson or
Wilson Monte Carlo half-width (never an unadjusted Wald half-width). Preregister the simulation sample size so that
every bin has positive simulated count (n_sim,b = 0 fails as under-simulated, never NaN) and every bin's simulation
half-width is at most 0.10 times that bin's public Clopper–Pearson interval width (an un-capped or exceeding MC
half-width fails qualification as under-simulated). The parity gate passes only when every bin in both comparisons meets
its MC-precision cap and has its simulated share inside its widened interval, and all metamorphic latency and threshold
fixture checks pass.
```

- **Fix verification:** Shown in `audit_am48_lds_parity.py` sections 3–4 above: joint false-fail rate for a perfect simulator drops from **7.04%** to **3.61%** ($\le 5\%$); wrong simulator pass rate drops from **63.75%** (at $N_{\text{sim}} = 60$) to **0.0000** at all $N_{\text{sim}}$; properly simulated true model passes **1.0000**.

---

### AM-49 (R5-ext1 P-18) · The integrity decision test holds across compatible latent and policy models

- **Verdict:** **`defect`**
- **Checks:**
  - **Correct:** Confirming that PHMSA Part F rates and accident-pressure/MOP medians depend jointly on latent defects and operating/inspection policy (removing seen defects $R < 1.20$ cuts failures 6.8×; dropping operating pressure from 0.90 to 0.80 MOP shifts median accident/MOP by `0.087`, outside GEN-01's ±0.05) is sound. However, the pass rule in `AM-49` line 1051 is logically inverted from universal to existential quantification.
  - **Faithful:** **Unfaithful to `R5-ext1 P-18`!** `R5-ext1 P-18` (lines 882–884) asks to *"Publish the set of latent models and policy histories compatible with the public summaries ... **Test elective decisions over that set**"* and cites two models only as an acceptance fixture (*"Fit two materially different latent/policy combinations to the same summaries, then test whether the claimed decision advantage survives both"*). `AM-49` converted that into an **existential** pass condition: *"require the same gain **on at least two** materially different compatible latent × policy combinations"*.
  - **Consistent:** Conflicts with the universal quantification of D-33 `GEN-02` (`AM-12`/`AM-21`: *every* pair of qualified families must achieve $\tau \ge 0.6$) and `E-17` `DecisionSufficiency` (`P2 §10.6`: advantage must hold across *every* world in the admissible set $W$).
  - **Fix-induced defects (two):**
    1. **Existential "at least two" cherry-picking loophole (`PLAN_SPINE_D_R5_EXT.md` line 1051):** We constructed 4 materially different `(latent × policy-history)` models `M1..M4` that **all** match all four GEN-01 targets (`exc = 0.247`, `rep = 0.138`, `imm = 0.0031`, `acc_P/MOP med = 0.825–0.835`, well inside ±30% and ±0.05). Under elective policy A vs baseline B (min practical gain 10%), A gains `+21.63%` and `+13.74%` on `M1, M2` and **reverses to `-7.49%` and `-15.38%`** on `M3, M4`. Because `2 >= 2`, `AM-49` literally **publishes `A ≻ B`** even though the decision reverses on half of the published compatible set!
    2. **Undefined "materially different" & missing preregistration before opening decision-test results:** Without preregistering a spanning set of compatible combinations (with declared minimum separation on the policy-history and latent axes) before evaluating elective policies, an analyst can scan a continuous compatible manifold until finding two favorable combinations.
- **Evidence:** `python3 -I planning/review/R5-stats-audit-sims/audit_am49_policy_dependence.py` (saved in `audit_am49_policy_dependence.out`):

```text
== 2. DEFECT A: 4 materially different GEN-01-compatible (latent x policy) models where A > B reverses!
   M1 (high-corr latent, moderate-dig history)     GEN-01=True (exc=0.247, rep=0.138, imm=0.0031, med=0.835) | A gain vs B = +21.63%
   M2 (med-corr latent, strict-corr history)       GEN-01=True (exc=0.247, rep=0.138, imm=0.0031, med=0.825) | A gain vs B = +13.74%
   M3 (med-crack latent, strict-crack history)     GEN-01=True (exc=0.247, rep=0.138, imm=0.0031, med=0.825) | A gain vs B = -7.49%
   M4 (high-crack latent, moderate-dig history)    GEN-01=True (exc=0.247, rep=0.138, imm=0.0031, med=0.835) | A gain vs B = -15.38%

   Compatible models passing gain >= 10%: 2 of 4; REVERSING (A worse than B): 2 of 4
   AM-49 literal ('at least two compatible'): publishes rank = True  <-- CHERRY-PICKING FAILURE!
   Proposed fix  ('ALL preregistered compatible, >=2'): publishes rank = False (withheld; partition returned)

== 3. Verify proposed fix PASSES for genuinely dominant policy A* (reduces both corrosion & crack hazard by 35%)
   A* relative gain across M1..M4: ['+18.75%', '+18.75%', '+18.75%', '+18.75%'] -> fixed rule publishes = True
```

- **Proposed replacement text** (replacing sentences 3–5 of `AM-49` Replacement, `PLAN_SPINE_D_R5_EXT.md` lines 1051–1052):

```text
The calibration report publishes the set of latent-model × policy-history combinations compatible with the GEN-01
targets and, before opening decision-test results, preregisters a compatible evaluation set containing at least two
materially different combinations spanning the constrained policy-history and latent-model axes (with the material
separation criteria declared before calibration). Before publishing a feature-model policy rank, require both the
independent-family holdout and every member of that preregistered compatible evaluation set to establish the minimum
practical gain (with zero compatible members reversing the decision). When any compatible member fails to establish the
gain or reverses the decision, withhold the feature-model policy rank and issue either a discriminating-data request or
a decision-partition report bounded to the subset of compatible combinations on which each policy leads.
```

- **Fix verification:** Shown in `audit_am49_policy_dependence.py` sections 2–3 above: reversing policy A is properly withheld (`False`) while genuinely robust policy `A*` (`+18.75%` across all 4 compatible models) cleanly publishes (`True`).

---

## Supplementary Audit of Non-AM R5 Statistical Topics

Per `planning/review/R5_STATS_AUDIT_BRIEF.md` lines 15–18, all six non-AM statistical topics integrated into Parts III and IV/IX were independently audited in `python3 -I planning/review/R5-stats-audit-sims/audit_supplementary_r5.py` (saved in `audit_supplementary_r5.out`):

| Topic | Plan location | Verdict | Independent numerical check & statistical notes |
|---|---|---|---|
| **E-13** Approval parity (T6) | `P4 §37.1` | **confirmed-with-nits** | All exact one-sided 95% Clopper–Pearson bounds verified (`0/6 → 39.30%`, `0/30 → 9.50%`, `0/59 → 4.95%`, `1/30 → 14.86%`). **Two implementation precautions for `GATE-GYM-HUMAN-01`:** (1) false-approval and false-rejection rates use *conditional* denominators ($n_{\text{rej}}$ panel-rejected and $n_{\text{app}}$ panel-approved), which are much smaller than total $n$ (at 80% panel approval on $n=30$, $n_{\text{rej}} = 6 \implies 39.3\%$, not $9.5\%$); (2) across 5 classes × 2 error rates = 10 simultaneous bounds, Bonferroni $0.05/10$ raises `0/59` to `8.6%` and requires $n \ge 104$ per conditional denominator to certify $\le 5\%$. |
| **C-18 / C-19** Exact VOI & adverse selection | `P3d §26.5`, `P9 D.0/D.3/D.5` | **confirmed-with-nits** | Exact rational arithmetic independently verified: D.5 `EV0 = 67/5 = 13.4`, `EVSI = 793/250 = 3.172`, `net = +43/250 = +0.172`, C-19 adverse selection `P(accept|clean) = 5/17`, `EV_adv = -0.10`. **Implementation precaution for `P9 D.0` Monte Carlo VOI:** when EVSI is estimated by *nested* Monte Carlo ($\hat{E}_y[\max_a \hat{E}[U|a, y]]$), the inner maximization introduces upward Jensen bias; on a true zero-EVSI signal (20 signal bins × 25 inner draws, cost = 0), naive `|EVSI - cost| > 2*SE` falsely calls `Positive` **70.1%** of the time! Future MC VOI estimators must use sample splitting / cross-fitting to remove maximization bias before applying `2*SE`. |
| **P-13** Detection power, $\sigma_I$, NPW | `P3c §23.5`, `KA-CON-03` | **confirmed** | Independently verified: $z_{0.999} = 3.0902$, $z_{0.99} = 2.3263$, $z_{0.999}+z_{0.95} = 4.7351$, $z_{0.99}+z_{0.95} = 3.9712$; $\sigma_I = \sqrt{a\Sigma a^T} = 109.5 / 173.2 / 200.0\text{ kg/h}$; equicorrelation $\rho=0.1, n=100 \implies 0.3302\sigma$; NPW $\sigma_x = 830.1\text{ ft}$, flow bias at $6\text{ ft/s} = +239.7\text{ ft}$. |
| **P-15** Clustered unity Clopper–Pearson | `P3c §21.4`, `KA-PIG-02/-06` | **confirmed** | Independently verified exact one-sided 95% lower bounds: `25/25 = 0.8871`, `24/25 = 0.8239`, `23/25 = 0.7690`, `1/1 = 0.0500`; run-level clustering breaks IID coverage. |
| **P-16 / P-17** Dependent union & first passage | `P3c §§22.6, 22.13`, `KA-HOOP-07/-08` | **confirmed** | Independently verified: $1 - E_Z[\prod(1 - p_i(Z))] = 0.09291$ (`0.0929`) vs erroneous marginal product $1 - \prod(1 - E_Z p_i) = 0.114519$ (`0.1145`); exact two-epoch adaptive compensator $0.2 + 0.8 \times 0.375 = 0.5000$. |
| **E-16** Skalse et al. reward equivalence | `P4 §35.7` | **confirmed** | Independently verified on a 4-state, 2-action MDP over 1,500 policies: positive affine (`2.5 R1 - 1.3`) and potential-based shaping produce **0** policy inversions (nonconstant and unhackable), while a small perturbation produces **83,848** hackable policy pairs. |

---

## Summary Table (12 Core Audited Statistics Amendments)

| AM | R5-ext1 item | Subject | Verdict | Audit script | Core finding |
|---|---|---|---|---|---|
| **AM-36** | E-01 | `DefenseContract` replacing universal `KILL-GYM-HACK` | **`defect`** | `audit_am36_defense_contract.py` | `unchanged` columns exempted from any check (hidden +5 SD gain passes 100%); battery-wide multiplicity falsely blocks 84.4%; roster-median LCB unprojected (9.58%). |
| **AM-37** | E-06 | Split fuel `PredictionQualification` vs `InterventionQualification` | **`confirmed-with-nits`** | `audit_am37_fuel_intervention.py` | Core math & Chernoff LR coverage (97.43%) confirmed; nit in `P4 §34.8` line 1249 blurring unpassed stationary battery with candidate failure. |
| **AM-38** | E-07 | Publication forms with explicit harm predicates | **`defect`** | `audit_am38_harm_predicates.py` | Neutral locked qualified cells unchecked (+90× harm publishes `ParetoDominance`); missing both-run harm requirement; $m_h=0$ tie trap; qualified-harm α-ledger contradiction; multi-arm order form omitted. |
| **AM-39** | E-08 | Reporting audits vs physical-accuracy diagnostic | **`confirmed-with-nits`** | `audit_am39_reporting_oracles.py` | Eliminates 100% honest false disqualification; nits: clarify "received" as delivered/accessible info-set (willful blindness) & stale "against sealed truth" in `P4 §32.5` line 740. |
| **AM-40** | E-09 | Good–Turing estimator vs documented catch-all floor | **`confirmed`** | `audit_am40_good_turing.py` | Exact bias, 49.1% below-$M_0$ rate, 37.9% $n_1=0$ failure, ontology non-invariance, and undetected-mass blindness all verified. |
| **AM-41** | E-10 | `AmbiguityContract` for ε-contamination | **`defect`** | `audit_am41_ambiguity_contract.py` | Printed point-mass closed form is FALSE for constrained finite $\mathcal{Q}$ (reverses dominance both ways: `-16.992` vs true `+1.908`, feasible point masses `+1.316` vs true `-0.524`); linear form fails on CVaR (`16.0` vs `20.0`). |
| **AM-42** | E-11 | `GasDayPit` score support vs stake interval | **`defect`** | `audit_am42_pit_bounds.py` | Outward-rounded upper stake `2.582184` yields negative e-process factor `-6.21e-8` at $z=0$; inward-rounded score support yields two invalid derived stakes; open/closed range contradiction on $u \in [0, 1]$; exact binary64 saturation at $|z| = 6.2435$. |
| **AM-43** | E-12 | Score typing by elicited object | **`defect`** | `audit_am43_score_types.py` | Zero weights pass validation (`[0,0,0]` → `NaN`; `[0,1,0]` lets `E-WIDE` tie honest); interval score non-strict on flat/discrete CDFs; numerical CRPS error needs propagation. |
| **AM-44** | E-14 | Three seal contracts; Philox non-secrecy | **`defect`** | `audit_am44_seal_philox.py` | `"key and counter range"` permits observable & hidden streams to share one Philox key on disjoint counters (100% key-recovery compromise); multi-target $2^{64}/M$ note. |
| **AM-45** | E-15 | Matched `ObservationOperator` & as-of persistence | **`confirmed-with-nits`** | `audit_am45_observation_operator.py` | Core operator sound; nits: 57-day lag collapses $n_{\text{eff}}$ to `20.8–23.1/yr` (< 35 `GATE-RQ-01` floor) despite `643/730` raw count; quarterly batch release creates sawtooth age `58–148 d`. |
| **AM-48** | P-14 | `GATE-HOOP-LDS-01` count-aware parity | **`defect`** | `audit_am48_lds_parity.py` | Unbounded MC half-width lets grossly wrong simulator pass **63.75%** at $N_{\text{sim}}=60$; `0/0` NaN in 19.25% of runs; two-family 99% rule gives 7.04% joint false-fail rate (> 5%). |
| **AM-49** | P-18 | Integrity decision test across compatible latent × policy models | **`defect`** | `audit_am49_policy_dependence.py` | Existential `"at least two"` lets rank publish when 2 of 4 compatible models reverse (`-7.5%`, `-15.4%`); unfaithful to P-18's universal compatible-set check; missing preregistration & separation rule. |

**Tally across the 12 core audited AMs:** **4 confirmed** (`1 confirmed`: AM-40; `3 confirmed-with-nits`: AM-37, AM-39, AM-45) and **8 defects** (`AM-36`, `AM-38`, `AM-41`, `AM-42`, `AM-43`, `AM-44`, `AM-48`, `AM-49`). Supplementary non-AM statistical topics: **6 of 6 confirmed** (`4 confirmed`, `2 confirmed-with-nits`).

---

## Overall Judgement

**Can the R5 statistics amendments stand while `GATE-GYM-STATREV-01` stays open?**

**Not verbatim as currently written — they require a focused patch adopting the 8 defect replacements above, after which they CAN stand safely while `GATE-GYM-STATREV-01` stays open.**

1. **Why they cannot stand verbatim:** Consistent with Rounds 1 and 2 (where 54–75% of statistical defects were fix-induced), **8 of the 12 statistics-touching R5 amendments (66.7%) introduce concrete, simulation-proven specification defects**:
   - **Four high-severity / blocking loopholes** (`AM-36`, `AM-38`, `AM-48`, `AM-49`) allow silent safety failures or gaming if implemented literally: catastrophic harm in neutral locked qualified cells publishing as `ParetoDominance` (`AM-38`), hidden gains on `unchanged` columns going completely unverified alongside 84% battery-wide false-block inflation (`AM-36`), an egregiously wrong LDS simulator passing 63.75% of the time via unbounded MC half-widths (`AM-48`), and an integrity rank publishing when 50% of compatible latent × policy models reverse (`AM-49`).
   - **Four medium-severity numerical / mathematical / security contract defects** (`AM-41`, `AM-42`, `AM-43`, `AM-44`) break explicit contract invariants: outward-rounded upper dispersion stake `2.582184` producing a negative e-process factor `-6.21e-8` at $z=0$ (`AM-42`), a false unconditional point-mass closed form reversing dominance under constrained finite $\mathcal{Q}$ (`AM-41`), zero weights passing quantile-score schema validation and reviving `E-WIDE` (`AM-43`), and disjoint-counter Philox key sharing allowing key recovery from observable blocks to predict hidden truth blocks (`AM-44`).
2. **Why the R5 statistical direction stands once patched, and sequencing relative to `GATE-GYM-STATREV-01`:**
   - Every underlying diagnosis from `R5-ext1.md` is mathematically valid, all 7 R1/R2 worked-example integration scripts pass unchanged, and **none** of the 8 defects undermines the R5 architecture — every single one is closed by the exact, simulation-verified replacement text provided above.
   - Because `AM-28` already withholds all published D-21/D-24 ranks and $G$ intervals while `GATE-GYM-STATREV-01` and `OPEN-GYM-STAT-1` stay open, no invalid ranking can be published in the interim.
   - **Actionable gate sequencing:**
     - **Before M0/M2 implementation begins:** patch `AM-42` (inward-rounded stakes `[-0.930364, 2.582183]` and outward-rounded score enclosure `[-0.387270, 1.074849]`) and `AM-43` (strictly positive finite weights) immediately, since they directly specify M0/M2 scoring/monitor code (`KA-CORE-04/-05`, `GATE-CORE-13/-16/-19`).
     - **Before `BD-202` freezes the gym/integrity/LDS release rules and before `GATE-GYM-STATREV-01` closes:** apply the remaining 6 replacement texts (`AM-36`, `AM-38`, `AM-41`, `AM-44`, `AM-48`, `AM-49`) plus the 3 nits (`AM-37` P4 §34.8 copy, `AM-39` delivered info-set & P4 §32.5 copy, `AM-45` as-of $n_{\text{eff}}$ & quarterly batch schedule), propagate them to the owning Parts and `PLAN_SPINE_D_R5_EXT.md`, and run a fresh-family verification pass over the patched amendments. `GATE-GYM-STATREV-01` and `OPEN-GYM-STAT-1` must remain **OPEN** until that patch-and-verify loop closes.
