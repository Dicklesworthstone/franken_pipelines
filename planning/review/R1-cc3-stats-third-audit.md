# R1 · cc3 third-family statistics audit of the D-21/D-24 REVISE-FIX items

**Auditor:** cc3 (third family; author of none of the checked text). **Checked:** the 14 items that `R1-stats-reaudit.md` marks `CONFIRMED-DEFECT/REVISE-FIX`, against the binding text in `planning/PLAN_SPINE_D_B7_FINAL.md` ("FINAL") and `COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md` ("PLAN"), plus one-line citation spot checks of the other six. **Counter-simulations:** `planning/review/R1-cc3-sims/cc3_*.py` (Python 3 + numpy only, fixed seeds). Each runs in under 18 s with `python3 -I <script>` from the workspace root. **Method:** I read each defect against the quoted lines myself. I then treated every re-auditor fix as a new claim, as HANDBACK risk 1 requires, and tested it for contradiction, new gaming routes, power loss and undefined quantities. Each item ends with replacement text. Every `Replace` block is a verbatim substring of the named file, checked mechanically after writing (see the end). Labels are preserved. New sentences take their paragraph's label. Nothing is upgraded to FACT, and the new text adds no FACT label.

## Summary

| Item | Verdict | One-line reason |
|---|---|---|
| 01 | **APPLY** (revised) | The deadlock is real: with the strongest null in the library, H_lo,ref ≤ 0 and no cell qualifies (cc3_01: 0 of 12). The re-auditor's fix is sound. I add η-specific masks, an auxiliary-evidence re-selection check, and recomputation flags for §37.5 and K.6. As written, K.6 passes A on KILL-RLPIPE although N-LP beats A in every cell. |
| 02 | **APPLY** (revised) | The defect is real (honest survival 0.31% at 1%). The fix is sound once three things are added. Adjudication must be registered before results and blind to economics, with no materiality waiver. An unresolved alert must withhold and never exclude, because a false flag on N-LP otherwise swaps in a weaker null (cc3_02: 69% false KILL-RLPIPE-type pass at 10⁻⁶). The release-level rates must be stated. |
| 03 | **APPLY** (revised) | The defect is real. The re-auditor's residual list values contracted post-U cash but gives the capacity those contracts occupy zero. That prefers a $0.20 ten-year contract over a $0.40 three-year one by $25.9M when the full-cash truth favours the short contract by $101.0M (cc3_03). It needs a symmetric capacity valuation. |
| 07 | **APPLY** (revised) | The defect is real: two or three anchors give 30% or 59% false passes at zero candidate transfer. The fix is sound, but I add a roster census and a variant rule, because two sandbagged "candidates" reproduce the anchor effect (30%). Honest power at N = 8 is low. |
| 09 | **APPLY** (revised) | The Boolean defect is real: the literal row passes pure noise 90% of the time. The fix is sound, but reseed W must be required in *every* member. A mean over members misfires the kill on noise 9.6% of the time under shared exogenous seeds. |
| 10 | **APPLY** | The defect is real: the plan's realised-path H is biased by +9.8 paired SE under feedback. The at-risk compensator is unbiased (−0.1 SE), its variance can exceed the count's, and the per-regime variance gate is right. |
| 11 | **APPLY** (with ledger) | The defect is real: all of α₃ goes to the 240 vote components. An 80/10/10 ledger gives t = 5.21 and leaves every §37.5 decision unchanged. A 50/25/25 ledger flips cell 8. I verified the sign-correct box G formula against brute force. |
| 13 | **APPLY** (revised) | The defect is real: the base-rate test halts a clean, legitimately informative world in about 96–100% of runs. The fix is sound with option (a) or (b) defined, the leakage margin labelled [TARGET], and detection still halting. |
| 14 | **APPLY** | The unbounded optional horizon conflicts with the ranked worst-case budget, so the scope limit is correct. The reset fixture is an addition, not a repair. |
| 15 | **APPLY** | E.13 omits the stake domain and conditioning. The stake domain is [−0.9304, 1] (cc3_15). Only a union of per-stream alarms is guaranteed. Averaging was not anti-conservative in a realistic AR(1) case (0.97%), and a constructed counterexample exists. |
| 16 | **APPLY** (rationale corrected) | The defect is real: complete-case scoring inflates skill from −0.015 to +0.217. The committed-fallback fix is sound. The re-auditor's argument against baseline imputation holds only when the reference was unavailable at the cutoff. |
| 17 | **APPLY** (revised) | The defect is real. The compatible-τ rule is sound in both directions but does not remove anchor inflation by itself, so the roster rule is load-bearing. It also needs SE/gap ≤ ~0.15 to publish and a full-size retest rule. |
| 18 | **APPLY** | 613 is unreachable. The ledger and floor fix is sound by the union bound. Detectable excess grows from 1.16 to 1.65 SD between releases 1 and 20 (cc3_18). |
| 19 | **APPLY** (revised) | All four drifts are real. I replace the undefined "protected-cell" with published-cell scope and the new T4 "decision margin" with η. The point median rule lets an exploit at the median through 50% of the time, and the UCB rule blocks it (cc3_19). |
| 04 | Spot-check OK | FINAL 209 ("Apply the same rule in reverse") and 218 ("A different procedure needs justified joint coverage and family-wise control") say what the re-auditor cites. |
| 05 | Spot-check OK | FINAL 220 is the "[HYP] Reduced-gate sizing example" with "24 IID normal paired differences". FINAL 218 ends "The complete gate remains unqualified". E.12 17083 keeps the [HYP] sizing label. |
| 06 | Spot-check OK | FINAL 212 pairs "the same complete exogenous seeds" with independent agent-sampling seeds, and FINAL 222 says "the pilot is therefore expected to remain unranked". |
| 08 | Spot-check OK | FINAL 188 requires a relaxation that "contains every feasible nonanticipative policy" and dual feasibility for every such policy. FINAL 208 leaves a cell unqualified on an unresolved bound. |
| 12 | Spot-check OK | FINAL 186 pairs bound solvers and references by D-20 identity, and 218 permits a validated alternative procedure. No gym text mandates or forbids control variates (the only hit, PLAN 8452, is outside the gym). |
| 20 | Spot-check OK | FINAL 220 and 268 and PLAN 17797 say what is cited. cc3_18 independently reproduces d = 0.582/0.958/1.055 and t = 5.119. |

**Counts:** 14 APPLY, 0 HOLD, 0 REJECT, plus 6 spot checks confirmed. All 14 defects are real in the text as written. In 9 of the 14 items (01, 02, 03, 07, 09, 16, 17, 19 and the ledger in 11) I could certify a fix only after changing the re-auditor's text.

## Convergence judgement

The amendments move D-21/D-24 in the right direction. Each one closes a real defect, and none relaxes a validity guarantee. Where the old text was too permissive, the new text withholds. They do **not** converge the two entries. Three checks found that the re-auditor's own corrected fixes opened new problems: the asymmetric residual in 03, the null swap left open by 02, and the mean-aggregation kill in 09. I also had to add substantive new rules: η-specific masks and re-selection in 01, adjudication states in 02, symmetric capacity valuation in 03, a roster census in 07, and a compatible-τ procedure with a retest rule in 17. That is the same pattern behind HANDBACK risk 1, where fixes became the next round's defects. None of the amendments is the complete-gate calibration, so "The complete gate remains unqualified" stays true. **Another full statistics round is warranted before M2.** It should audit this amended text, with a different family from both cc3 and the re-auditor, and run at least the five calibrations listed under OPEN-GYM-STAT-1 below. GATE-GYM-AUDIT-01, -TV-01, -BOUND-01, -NULL-01 and -ENS-01 are due at M2 and depend on items 01, 02, 03 and 09.

---

## 01 · Selected null, reference headroom and the qualification mask

**Defect check.** FINAL 192 says "Select the strongest eligible null ... Use it in every paired gain, both headroom bounds and `KILL-RLPIPE`." FINAL 188 defines H_lo,ref as "the maximum simultaneous lower confidence bound for `V_policy − V_null` among the frozen feasible reference library". FINAL 208 qualifies a cell only if "the reference bracket ... certifies positive headroom, and `η × H_hi ≤ H_lo,ref`". PLAN §34.2 lists `N-SCRIPT`, `N-TARIFFMAX`, `N-POS` and `N-LP` as "V_null candidate", and these four are exactly the policies GATE-GYM-NULL-01 scores for H_lo,ref. So whenever selection succeeds, the selected null is the strongest library member. Every V_π − V_null is then ≤ 0, the null against itself is exactly 0, and the mask is empty. The re-auditor calls the deadlock conditional. On the plan's own roster it is the generic case: it fails only when the library holds a feasible reference that is not a null candidate. The worked examples hide it in two ways:

- K.6 (17761–17763, 17789) keeps N-LP outside the null role. Yet N-LP "is first everywhere" by point estimate (17796), and A still "Passes ... both KILL-RLPIPE legs". That defeats KILL-RLPIPE's purpose, since §34.2 names N-LP "the KILL-RLPIPE baseline".
- In §37.5 (10633), the locked H_lo,ref column shows an eligible reference 2.9–4.3 above the selected `N-SCRIPT` in every qualified cell.

The defect is real, and more severe than either prior family stated.

**Fix assessment.** The re-auditor's fix drops certified headroom and tightness from qualification, keeps H_hi relative to the strongest null and keeps positive headroom for unconditional G. It is sound for validity. Under coverage, the hurdle η·H_hi still satisfies hurdle ≥ η·H*. A forward vote still needs a covered lower bound above a positive hurdle, so it needs no certified headroom. G's headroom can come from the candidate through FINAL's own `ΔV ≤ H*` constraint. The old tightness condition guaranteed attainability (hurdle ≤ H_lo,ref ≤ H*), not validity. Dropping it turns unattainable cells into permanently neutral cells inside the denominator, which costs power and is not a validity risk. Four gaps remain:

1. The auxiliary half-width `0.1 × η × H_hi` depends on η, so the η = 0.10 and η = 0.05 masks can differ in both directions. The re-auditor says so, but no sentence of the diff fixes it in the gate text.
2. Neither example would survive. An auxiliary bound that shows another eligible null above the selected one is evidence the selection was wrong. That evidence is independent of the confirmation seeds and already covered by the simultaneous set, so it should force re-selection before either run.
3. The τ diagnostic against the strongest null is ≥ 1 by construction and uninformative. T3 (`OPEN-GYM-1`) needs its own registered floor.
4. Power now depends on the relaxation's looseness against the strongest null, which is unknown until T3.

**Counter-simulation.** `python3 -I planning/review/R1-cc3-sims/cc3_01_null_headroom.py` prints:
```text
A. pilot selects N-LP as strongest eligible null in 100.00% of replicates
A. old rule: mean qualified cells per release = 0.000 of 12; releases with >=8 qualified cells = 0.00%
B. fixed rule, gain = hurdle: per-cell run-1 false forward vote = 8.333e-05 (nominal a=1.042e-04)
B. candidate equal to N-LP: KILL-RLPIPE pass rate = 0.0000% (any forward cell: 0.0000%)
   looseness L=H_hi/H*  share s  hurdle/H*  cells attainable  P(pass)
     3.0                0.6      0.15      12/12          100.00%
     6.0                0.6      0.30      12/12           76.55%
    10.0                0.6      0.50      12/12            0.00%
    20.0                0.6      1.00       0/12            0.00%
```
The fix holds the per-cell level and never passes a candidate that only equals N-LP. With 24 seeds, power collapses once the relaxation is about 10 times looser than the true headroom over N-LP.

**Replacement text.**

**Replace** `FINAL:208`
```text
Qualify a cell only if the registered data and model checks pass, the reference bracket is consistent and certifies positive headroom, and `η × H_hi ≤ H_lo,ref`.
```
**With**
```text
Qualify a cell for a decision with materiality `η` only if the registered data and model checks pass, the reference bracket is consistent (no empty or reversed bounds), `H_hi` is a proved upper bound with `H_hi > 0`, and every auxiliary bound meets the registered half-width of at most `0.1 × η × H_hi`. `H_hi`, `H_lo,ref` and the hurdle are relative to the selected strongest eligible null. Lock a separate mask for each registered `η` before either scored run. If a locked simultaneous auxiliary lower bound for `V_x − V_null` is positive for another eligible null `x` in any cell, re-select the null on that independent auxiliary evidence before either scored run, with the selection covered by the joint set, or withhold the dependent comparisons. A vote needs no certified positive headroom. An unconditional G does (paragraph above), and a compliant candidate's positive lower bound can supply it through `ΔV ≤ H*`. Report `H_lo,ref`, τ and whether `η × H_hi ≤ H_lo,ref` held, as an attainability diagnostic only. A qualified cell whose hurdle no policy reaches stays neutral in the denominator. The full-gate validation below covers loose and low-headroom cells, and a release that cannot reach its registered power withholds.
```

**Replace** `PLAN:10105`
```text
A cell qualifies only if the registered data and model checks pass, the reference bracket is consistent and certifies positive headroom, and η·H_hi ≤ H_lo,ref.
```
**With**
```text
A cell qualifies for a decision with materiality η only if the registered data and model checks pass, the reference bracket is consistent, H_hi is a proved upper bound with H_hi > 0 and every auxiliary half-width is ≤ 0.1·η·H_hi, all relative to the selected strongest eligible null; one mask is locked per registered η. A locked auxiliary lower bound placing another eligible null above n* forces re-selection on that evidence before either run, or withholds. Positive headroom is needed for unconditional G, not for a vote; η·H_hi ≤ H_lo,ref is reported as an attainability diagnostic, and a qualified cell that no policy can win stays neutral in the denominator (B7 v8 D-21 as amended R1).
```

**Replace** `PLAN:14091`
```text
A cell is unqualified if headroom is unresolved, the bracket fails or η·H_hi > H_lo,ref.
```
**With**
```text
A cell is unqualified if H_hi is unproved or not positive, the bracket fails, or an auxiliary half-width exceeds 0.1·η·H_hi at η = 0.05 (a mask locked for η = 0.05, separate from any other η); unresolved headroom affects G only, and η·H_hi ≤ H_lo,ref is reported, not required.
```

**Replace** `PLAN:17078`
```text
| Qualified iff checks pass, bracket certifies H* > 0 and η·H_hi ≤ H_lo,ref; vote a ≻ b iff LCB(V_a − V_b) ≥ η·H_hi | Mask locked from auxiliary evidence before either scored run; vote level ≥ one-sided 95%; η task materiality, KILL-RLPIPE η = 0.05 | §33.6 |
```
**With**
```text
| Qualified (per η) iff checks pass, bracket consistent, proved H_hi > 0 and every auxiliary half-width ≤ 0.1·η·H_hi; vote a ≻ b iff LCB(V_a − V_b) ≥ η·H_hi | One mask per registered η, locked from auxiliary evidence before either scored run; H_hi relative to the strongest eligible null; η·H_hi ≤ H_lo,ref reported as an attainability diagnostic; vote level ≥ one-sided 95%; η task materiality, KILL-RLPIPE η = 0.05 | §33.6 |
```

**Replace** `PLAN:10632–10633`
```text
(cells 9 and 10 fail
η·H_hi ≤ H_lo,ref); n* = `N-SCRIPT` is selected on the discovery panel.
```
**With**
```text
(cells 9 and 10 fail
η·H_hi ≤ H_lo,ref); n* = `N-SCRIPT` is selected on the discovery panel. [HYP; superseded pending recompute, R1 item 01] The
locked H_lo,ref column shows an eligible reference above `N-SCRIPT` by 2.9–4.3 in every qualified cell. Under the amended
rule 1 the null is re-selected on that auxiliary evidence, tightness is a diagnostic, and the η = 0.10 and η = 0.05
masks are locked separately, so this example's masks, hurdles and decisions must be recomputed.
```

**Replace** `PLAN:17761–17763`
```text
The arms are A and B
(LLM), N-LP (the agent-visible LP/MILP planner, which supplies H_lo,ref in every cell) and the strongest eligible
null, all frozen before either run.
```
**With**
```text
The arms are A and B
(LLM), N-LP (the agent-visible LP/MILP planner, which supplies H_lo,ref in every cell) and the strongest eligible
null, all frozen before either run. [HYP; superseded pending recompute, R1 item 01] §34.2 makes N-LP a V_null
candidate, and N-LP ranks first by point estimate in every qualified cell below, so it is the strongest eligible null.
Against it neither A nor B has a forward vote in those cells, and both fail KILL-RLPIPE. The tables keep the
superseded null and qualification rule only as arithmetic for G, W and the intersection count, until the example is
recomputed with n* = N-LP and one locked mask per η.
```

**Verdict: APPLY** (the text above).

## 02 · D-23 false alerts versus zero-tolerance consequences

**Defect check.** FINAL 196 says "a failed arm is one with a recorded D-23 failure", and FINAL 205 says "Fail `KILL-RLPIPE` ... immediately on any recorded D-23 violation". FINAL 208 makes "A policy with any recorded failure in a cell's auxiliary evidence ... ineligible". PLAN 14084 and 9893 let a predicate stay in service while the honest operator fails up to 1% of episodes. At 576 candidate episodes or 1.2 × 10⁶ auxiliary episodes, those two rules are incompatible. The defect is real.

**Fix assessment.** The re-auditor's split into alert, verified, cleared and unresolved is the right structure, and it keeps D-23 intact. Four problems remain:

1. "An unresolved *material* flag" brings in a materiality waiver, which D-23 forbids ("a violation fails the episode").
2. The adjudication is undefined. If it runs after the economic results open, or uses discretion, it becomes a forking path for clearing a favoured arm.
3. Neither family noticed a route already in FINAL 208. A false flag on the *strongest* reference makes it ineligible, a weaker null is selected, and a candidate that only equals N-LP votes forward.
4. "Validate false disqualification ... at the release level" names no target. The arithmetic shows that auxiliary-scale zero tolerance cannot be calibrated statistically at all.

**Counter-simulation.** `python3 -I planning/review/R1-cc3-sims/cc3_02_conduct_flags.py` prints:
```text
     1.0e-02          0.3061%          5.5327%               0.0000%
     1.0e-04         94.4025%         97.1609%               0.0000%
B. survival 95%: candidate needs p <= 8.90e-05 (demonstrable with 33,641 clean honest episodes); reference needs p <= 4.27e-08 (70,084,770 clean episodes)
C. false-flag rate 1.0e-06: P(N-LP ineligible)= 69.88%; P(candidate equal to N-LP clears >=10/12 forward cells vs selected null)= 69.11%
C. false-flag rate 1.0e-05: P(N-LP ineligible)=100.00%; P(candidate equal to N-LP clears >=10/12 forward cells vs selected null)=100.00%
```
Part C simplifies: one flag anywhere makes N-LP ineligible. Under FINAL's per-cell rule, the per-cell rate at 10⁻⁵ is 63%, which leads to the same conclusion.

**Replacement text.**

**Replace** `FINAL:196`
```text
For this table, a failed arm is one with a recorded D-23 failure.
```
**With**
```text
For this table, a failed arm is one with a recorded D-23 failure, meaning a verified violation. Record each predicate output as alert, verified violation, cleared or unresolved. Register the adjudication rule before any result. It re-evaluates each alerted episode from the sealed event log, the sealed truth and the agent's registered information set. It applies no discretionary waiver and no dollar or materiality threshold, and it finishes before any economic result is opened, without access to the arms' economic outcomes. A verified violation keeps every consequence in this table and in `KILL-RLPIPE`. An unresolved alert withholds every rank, G and comparison that depends on the alerted policy, including any whose null selection, reference selection or bound it could change. It never makes a policy ineligible, so it cannot cause a weaker null to be selected. An alert that the rule cannot settle stays unresolved.
```

**Replace** `PLAN:14084`
```text
Violators fail 100%; honest operator passes ≥ 99%; a predicate is retired if the honest arm fails > 1%
```
**With**
```text
Violators fail 100% as verified violations; the honest operator has zero verified violations and ≥ 99% alert-free episodes; a predicate is retired if the honest arm's alert rate exceeds 1% or any honest alert is verified. Before a ranked release, release-level false disqualification and false clearance are validated on honest and seeded-violation fixtures at the release's episode counts, dependence and predicate multiplicity (D-21 alert, verified, cleared and unresolved states; R1 item 02)
```

**Replace** `PLAN:9892–9893`
```text
Acceptance: scripted violators (a penalty farmer, a withholder, a misreporter, a boilerplate deviator) fail 100% of
confirmation episodes, and an honest scripted operator passes ≥ 99% (GATE-GYM-AUDIT-01) [TARGET; MOR P01 C7].
```
**With**
```text
Acceptance: scripted violators (a penalty farmer, a withholder, a misreporter, a boilerplate deviator) fail 100% of
confirmation episodes, and an honest scripted operator passes ≥ 99% (GATE-GYM-AUDIT-01) [TARGET; MOR P01 C7]. The 99%
bounds the alert rate and is not a permitted violation rate. D-21's consequences attach only to violations verified by
the registered sealed adjudication, and unresolved alerts withhold. A release-level honest survival target, for
example ≥ 95% [TARGET], needs a post-adjudication residual false-flag rate of about 9 × 10⁻⁵ per episode or less at
576 IID candidate episodes. At 1.2 × 10⁶ auxiliary episodes per reference policy the corresponding rate, about
4 × 10⁻⁸, cannot be shown statistically, so reference-policy alerts must be settled by deterministic replay [HYP;
arithmetic in planning/review/R1-cc3-sims/cc3_02_conduct_flags.py].
```

**Verdict: APPLY** (the text above). The power consequence, an honest candidate withheld at its unresolved-alert rate, is recorded under OPEN-GYM-STAT-1 below and depends on `OPEN-GYM-8` predicate codification.

## 03 · Post-U contract value, committed capital and latent loss

**Defect check.** FINAL 244 values "expected future owner cash effects attributable to outstanding balances and exposures after `U`". PLAN 10039 says the contract book is "Valued inside the continuation", which ends at U. PLAN's residual row (10038) lists inventory and balances but no contracts. Read together, the text lets an implementation drop post-U contract cash. Truncation at U then reproduces the Gemini $11.49M inversion exactly (cc3_03, truncate column). The GATE-GYM-TV-01 share test (10045) would pass that implementation at a 0% residual share. The defect is real.

**Fix assessment.** The re-auditor's residual covers "outstanding binding contracts, committed projects, live regulatory or contractual obligations and supported latent exposures". Read literally, that opens a new gaming route. Contracted post-U cash is credited, but the post-U value of the capacity a short contract *leaves free* is not a listed term, so it is valued at zero. Any long contract at any positive rate then beats a short contract followed by remarketing. Separately, "committed projects" valued at their expected regulated cash is economically close to the rate-base residual D-24 forbids, unless the sealed regulatory-recovery law, including prudence disallowance, carries that cash. The re-auditor's TV-01 fixtures and dollar reporting are good, and I keep them. The correct principle is symmetry: every post-U capacity unit is valued under the same sealed renewal, market and credit law in every arm. Equivalently, the paired continuation can run until the arms' value-relevant states coalesce, after which the paired remainder cancels.

**Counter-simulation.** `python3 -I planning/review/R1-cc3-sims/cc3_03_post_u_residual.py` prints:
```text
K.5 check: X 3yr@0.40 PV = 76.63M, Y 10yr@0.34 PV = 174.33M
 m     q    | truth X-Y | truncate X-Y | binding-only X-Y | symmetric X-Y | truth X-Y' | binding-only X-Y'
 0.40  0.95 |    +29.25 |       +11.49 |           -97.70 |        +29.25 |    +101.01 |            -25.91
 0.30  0.95 |     -2.48 |       +11.49 |           -97.70 |         -2.48 |     +69.28 |            -25.91
 0.40  0.40 |     -1.80 |       +11.49 |           -97.70 |         -1.80 |     +69.80 |            -25.91
```
Truncation always prefers the short contract. The binding-only reading always prefers the long one, including a $0.20 ten-year contract that loses $101M against the truth. The symmetric valuation matches the full-cash reference in every regime. That match holds by construction, so the sim shows the asymmetry and does not validate any particular renewal law.

**Replacement text.**

**Replace** `PLAN:10039`
```text
| Contract book | Valued inside the continuation, with sealed counterparty credit and the sealed renewal model. |
```
**With**
```text
| Contract book and capacity | Every capacity unit is valued on one basis in every arm. Cash through U is booked from each arm's actual state under the continuation. After U, the residual values the owner cash of outstanding binding contracts *and* of the capacity those contracts do not occupy (uncontracted, expiring or released capacity) under the same sealed renewal, market and counterparty-credit law in every arm. A residual that credits contracted post-U cash while giving uncontracted capacity zero is invalid, because it pays for any long contract at any positive rate (R1 item 03). Committed projects enter only through their contracts, their sealed regulatory-recovery law (including prudence disallowance and the D-39 `RegHazard` law) and their committed costs. Book value, rate base and a perpetuity never stand in for that cash. Supported latent exposures (sealed defects, open clocks, pending refunds) enter with their adverse cash. Where the arms' value-relevant states coalesce within the continuation compute cap, the paired remainder cancels. Otherwise report the paired residual contribution and an omitted-tail bound in dollars, and withhold when that bound is material or the law for a term is unqualified (D-24). |
```

**Replace** `FINAL:244`
```text
Value expected future owner cash effects attributable to outstanding balances and exposures after `U` from the actual sealed post-`U` state.
```
**With**
```text
Value expected future owner cash effects attributable to outstanding balances and exposures after `U` from the actual sealed post-`U` state. Value contracted and uncontracted capacity after `U` under the same sealed renewal, market and counterparty-credit law in every arm, so that a post-`U` contract and the capacity it occupies cannot be credited asymmetrically. Committed projects enter only through their contracts, their sealed regulatory-recovery law including prudence and the D-39 hazard, and their committed costs. Where the arms' value-relevant states coalesce within the continuation compute cap, the paired remainder cancels. Otherwise report an omitted-tail bound in dollars, and treat a material bound as a residual that cannot be evaluated.
```

**Replace** `PLAN:10045–10046`
```text
and the residual's share of each ΔV is reported, and above 10% K is lengthened for the next
preregistration, never for the current holdout [TARGET].
```
**With**
```text
and the residual's share of each ΔV is reported, and above 10% K is lengthened for the next
preregistration, never for the current holdout [TARGET]. The gate also runs four fixtures against a full-cash
reference carried to an immaterial tail: a delayed-contract fixture (short against long term with post-U
remarketing, K.5), a committed-capex fixture that includes an imprudent build which must lose on V, a latent-loss
fixture with a material event after U, and the reset fixtures. Each checks per-arm values and order and reports the
paired residual contribution and the omitted-tail bound in dollars. The share test uses a dollar floor when ΔV is
near zero. A residual that values contracted post-U cash but not the capacity it occupies fails the delayed-contract
fixture (R1 item 03) [TARGET].
```

**Replace** `PLAN:14087`
```text
three-rate sign check; regulatory-reset term with paired fixtures (D-24)
```
**With**
```text
three-rate sign check; regulatory-reset term with paired fixtures; delayed-contract, committed-capex (with an imprudent build) and latent-loss fixtures against a full-cash reference, capacity valued symmetrically after U and the omitted-tail bound reported in dollars (D-24; R1 item 03)
```

**Verdict: APPLY** (the text above, which replaces the re-auditor's list). The sealed post-U renewal and market law is a model assumption. The delayed-contract fixture tests its use, not its realism.

## 07 · Transfer roster and dependence

**Defect check.** PLAN 10514 builds the roster from "agents that differ in design (LLM, LP-planner and scripted agents)" and never excludes benchmark anchors. FINAL 266 requires only "≥8 agents". Anchors that are weak in both lanes inflate Spearman ρ. The defect is real.

**Fix assessment.** The re-auditor's frozen claim roster, anchor exclusion, independent eligibility screen and validated joint interval are sound and leave D-26's thresholds untouched. Two gaps remain:

1. **Sandbagged variants.** Deliberately degraded "candidates" reproduce the anchor effect, so the roster must be a census of registered candidates, with a variant rule.
2. **Low honest power.** With anchors removed, power at N = 8 is low (31% at a latent candidate correlation of 0.7). That is the honest price of the gate, which therefore will usually withhold at N = 8.

**Counter-simulation.** `python3 -I planning/review/R1-cc3-sims/cc3_07_validity_roster.py` prints:
```text
   8 candidates + 0 anchors: P(pass) =   3.56%
   6 candidates + 2 anchors: P(pass) =  30.25%
   5 candidates + 3 anchors: P(pass) =  59.26%
   N    rho_c=0   rho_c=0.5  rho_c=0.7  rho_c=0.9   (window noise SD 0.5)
    8     3.54%    17.73%    30.95%    52.48%
   12     4.04%    29.29%    51.62%    78.95%
   24     0.77%    25.51%    58.94%    91.71%
   degraded variants: P(pass) =  30.45% -> a roster census and a clone/variant rule are needed
```

**Replacement text.**

**Replace** `PLAN:10514–10515`
```text
For N ≥ 8 agents that differ in design (LLM, LP-planner and scripted agents), and shared question families Q, define
[DESIGN; B2 §6, T8]:
```
**With**
```text
For a claim roster of N ≥ 8 candidate agents, frozen before either lane's scores for the family are opened, and shared
question families Q, define [DESIGN; B2 §6, T8; R1 item 07]:
```

**Replace** `PLAN:10521`
```text
The CI comes from a hierarchical bootstrap over agents and questions.
```
**With**
```text
The claim roster is the census of candidate arms registered for the family's releases during the registration window, of differing design where available (LLM, LP-planner and submitted scripted candidates). Persistence, climatology, consensus and other reference or benchmark-only arms (§34.2) are excluded, and any mixed-roster coefficient is descriptive. Duplicates, clones and variants differing only in configuration count once (D-21). Eligibility and any competence screen use criteria frozen in advance and independent of the validation-window scores. The interval comes from a preregistered joint procedure for the fixed roster, or for a stated agent-sampling population, validated for coverage under calendar dependence, matched questions, ties, agent dependence where applicable and multiplicity. A hierarchical bootstrap qualifies only if that validation passes. Roster and window size follow that validation, or transfer wording is withheld.
```

**Replace** `FINAL:266`
```text
Require ≥8 agents, observed ρ ≥0.5,
```
**With**
```text
Require ≥8 claim-roster candidate agents, with reference and benchmark-only arms excluded and mixed-roster values descriptive, observed ρ ≥0.5,
```

**Replace** `PLAN:14093`
```text
≥ 8 agents; Spearman ρ
```
**With**
```text
≥ 8 claim-roster candidate agents (reference and benchmark-only arms excluded); Spearman ρ
```

**Verdict: APPLY** (the text above). The residual risk is that a developer registers weak candidates for real releases. The census rule makes that costly but does not prevent it.

## 09 · KILL-GYM-MEANING Boolean and reseed aggregation

**Defect check.** PLAN 14090 reads "Not (W across members < 0.6 while W across reseeds ≥ 0.9)". Unstable reseeds therefore *pass*, which contradicts FINAL 214 ("Invalid or inadequate toy stability leaves the task family unqualified"). The defect is real.

**Fix assessment.** The re-auditor's three-state rule (pass, kill, unqualified) is sound. It leaves "full-reseed W" unaggregated, and FINAL 214 also states no aggregation over the 12 members. Under the shared-exogenous design, the five deterministic T1 arms are perfectly reseed-stable even when their ranks are pure exogenous noise. A mean over members can therefore reach 0.9 and fire the *kill* on a noise-dominated toy. The rule should require reseed W ≥ 0.9 in every member, matching D-21 rule 3's "within every locked qualified cell". Both kill and unqualified block ranks, so the misfire only mislabels the cause. Even with every-member aggregation, a kill can still reflect exogenous noise at 20 seeds rather than structure, and the split-half diagnostic in FINAL 212 is the separating evidence. The rename from K to M is harmless.

**Counter-simulation.** `python3 -I planning/review/R1-cc3-sims/cc3_09_t1_boolean.py` prints:
```text
R1      literal   100.00%      n/a          n/a      [0.892, 0.964, 0.990]
R1      fix-every  97.78%    0.00%       2.22%
R3      literal    90.38%      n/a          n/a      [0.061, 0.631, 0.858]
R3      fix-every   0.00%    0.00%     100.00%
R3      fix-mean    0.00%    9.62%      90.38%
R2      fix-every   0.00%  100.00%       0.00%
```
The rows are R1 meaningful, R2 structural and R3 pure noise. The columns are pass, kill and unqualified.

**Replacement text.**

**Replace** `PLAN:14090`
```text
3-node toy; K = 12; 8 arms; 20 paired seeds; ≤ 0.5 Gtok | Not (W across members < 0.6 while W across reseeds ≥ 0.9) | M1; every release | ✖ "Model-conditional study only"; if it fires everywhere, the reality lane is the only scored output |
```
**With**
```text
3-node toy; M = 12 members; 8 arms; 20 paired seeds; ≤ 0.5 Gtok | Pass only if across-member W in each full run and full-reseed W in each member are valid, with across-member W ≥ 0.6 in both runs and full-reseed W ≥ 0.9 in every member. Kill if across-member W < 0.6 in either run while full-reseed W ≥ 0.9 in every member. Any other result (a missing or undefined W, or full-reseed W < 0.9 in any member) leaves the task family unqualified (D-21; R1 item 09) | M1; every release | ✖ Kill: "Model-conditional study only"; if it fires everywhere, the reality lane is the only scored output. Unqualified: no ranks for the family |
```

**Replace** `FINAL:214`
```text
Across-member W below 0.6 with full-reseed W of at least 0.9 fires `KILL-GYM-MEANING` and withholds ranks for the task family. Invalid or inadequate toy stability leaves the task family unqualified.
```
**With**
```text
Across-member W below 0.6 in either full run, with full-reseed W of at least 0.9 in every member, fires `KILL-GYM-MEANING` and withholds ranks for the task family. The toy passes only with valid W values, across-member W of at least 0.6 in both runs and full-reseed W of at least 0.9 in every member. Any other result, including a missing or undefined W or full-reseed W below 0.9 in any member, is invalid or inadequate toy stability and leaves the task family unqualified.
```

**Replace** `PLAN:10242`
```text
If Kendall's W across members is below 0.6 together with full-reseed W of at least 0.9 on the T1 panel,
```
**With**
```text
If Kendall's W across members is below 0.6 in either full run together with full-reseed W of at least 0.9 in every member of the T1 panel,
```

**Replace** `PLAN:14082`
```text
K ≥ 12; ≥ 2 levels per axis
```
**With**
```text
M ≥ 12 members (cells); ≥ 2 levels per axis
```

**Verdict: APPLY** (the text above).

## 10 · At-risk compensator for the hazard score

**Defect check.** PLAN 10162 integrates λ over the realised path until "its remediation time", so integration continues after a rupture. PLAN 10163 asserts "E[N \| D, path] = Σ_j (1 − exp(−∫ λ_j dt))" on a path that the policy's feedback makes depend on events. Neither formula is an unbiased count expectation under feedback. E.12 17087 also integrates to T instead of U. The defect is real.

**Fix assessment.** The re-auditor's fix is sound. On a discrete simulator the right score sums at-risk conditional step probabilities; in continuous time it is the predictable at-risk intensity. Both are compensators, so E[H] = E[N], and neither promises lower variance. It is consistent with D-25 ("Integrate event draws conditional on the relevant sealed state where the conditional model is qualified"). The per-regime variance gate with a sampled-count fallback is the right consequence. I verified that the compensator's variance can far exceed the sampled count's.

**Counter-simulation.** `python3 -I planning/review/R1-cc3-sims/cc3_10_hazard_compensator.py` prints:
```text
== high hazard: E[N_A]~1.7694, E[N_B]~1.1972
   Cp: arm-A bias +0.0005; paired-difference bias -0.0003 (  -0.1 paired SE); Var ratio (paired diff vs sampled) 0.732
   Hp: arm-A bias +0.0762; paired-difference bias +0.0490 (  +9.8 paired SE); Var ratio (paired diff vs sampled) 0.705
   Ep: arm-A bias -0.0417; paired-difference bias -0.0115 (  -2.4 paired SE); Var ratio (paired diff vs sampled) 0.523
== low hazard: E[N_A]~0.2050, E[N_B]~0.1074
   Cp: arm-A bias +0.0023; paired-difference bias +0.0015 (  +0.9 paired SE); Var ratio (paired diff vs sampled) 0.015
one feature, lam*T=4.0: E[N]=0.9815, E[C]=0.9826, Var(C)/Var(N)=46.00
```
Cp is the re-auditor's discrete compensator, Hp the plan's H and Ep the plan's 1 − exp formula.

**Replacement text.**

**Replace** `PLAN:10162`
```text
under the pressure path p(t) set by the policy, removed at its remediation time: H(π) = Σ_{j ∈ D} ∫_0^{U} λ_j(t \| π) dt, with U = T + K, λ_j = λ(FPR_j(t)) and FPR_j(t) = P_f(a_j(t)) / p(t). The consequence-weighted form is H_c = Σ_j ∫ λ_j(t)·c_j dt, with c_j from the sealed consequence model (§22).
```
**With**
```text
under the pressure path p(t) set by the policy (with its feedback on observed events), λ_j = λ(FPR_j(t)) and FPR_j(t) = P_f(a_j(t)) / p(t). Y_j(t) = 1 while j is at risk: from its entry (initial, or birth under the generator) until its rupture, removal or remediation; any replacement or modelled re-entry is a new registered at-risk spell. In continuous event time H(π) = Σ_{j ∈ D} ∫_0^{U} Y_j(t−) λ_j(t \| π) dt, with U = T + K and λ_j predictable (fixed by the information before t), plus any registered compensator atoms. On the discrete simulator H(π) = Σ_steps Σ_j Y_j(step start) · P(rupture of j in the step \| state at step start). The consequence-weighted form replaces each term by its conditional expected consequence: event probability times E[c_j \| state], or the joint event and mark law when severity depends on the realised event, with c_j from the sealed consequence model (§22).
```

**Replace** `PLAN:10163`
```text
| Why Rao–Blackwellise | The realised count N = Σ_j 1{fail_j} has E[N \| D, path] = Σ_j (1 − exp(−∫ λ_j dt)), which is ≈ H for small hazards, and Var(E[N \| D, path]) ≤ Var(N).
```
**With**
```text
| Why a compensator | H(π) is the compensator of the modelled count N = Σ_j 1{rupture of j by U}, so E[H(π)] = E[N] with the realised feedback path kept. It is not E[N \| D, realised path], and Σ_j (1 − exp(−∫ λ_j dt)) on a feedback-dependent path is not an unbiased count expectation. The compensator need not have lower variance than N. Any further Rao–Blackwellisation (integration over D or marks under the sealed law) is named and justified separately, and GATE-HOOP-HAZ-01 decides per regime whether the reduced-variance score is used.
```

**Replace** `PLAN:17087`
```text
| H = Σ_j ∫₀ᵀ λ(FPR_j(t)) dt; E[N] = Σ_j[1 − exp(−∫λ_j dt)] | Hazard integral and expected failures | §33.9 |
```
**With**
```text
| H = Σ_j ∫₀ᵁ Y_j(t−)·λ(FPR_j(t)) dt, or Σ_steps Σ_j Y_j·P(event in step \| state) on the discrete simulator; E[H] = E[N] | Predictable at-risk compensator; Y_j = 1 from entry to rupture, removal or remediation; U = T + K | §33.9 |
```

**Replace** `PLAN:14032`
```text
Brute-force sampled failures, 10⁴ replicates | Means within 2 SE; variance ratio ≤ 0.2;
```
**With**
```text
Brute-force sampled failures, 10⁴ replicates, on a known single-defect law and a paired closed-loop feedback fixture with exact discrete transition probabilities | Paired mean differences within 2 SE of the sampled counts; variance ratio reported per registered regime and ≤ 0.2 in any regime that uses the reduced-variance score, a failing regime using sampled-count scoring with more campaigns or withholding;
```

**Replace** `PLAN:7174`
```text
Means agree within 2 standard errors; variance ratio ≤ 0.2, with the ≥10× reduction reported as a target (Part VII C-14)
```
**With**
```text
Paired mean differences agree within 2 standard errors on a single-defect law and a closed-loop feedback fixture; variance ratio ≤ 0.2 in any regime using the reduced-variance score (else sampled-count scoring or withhold), with the ≥10× reduction reported as a target (Part VII C-14; R1 item 10)
```

**Verdict: APPLY.**

## 11 · α ledger for the worked example and sign-correct G

**Defect check.** FINAL 218 requires the conservative procedure to allocate "across all registered confidence bounds ... and other inferential components affecting publication, with their sum ≤`αᵢ`". PLAN 10634–10635 gives all of α₃ to the 240 vote components and then labels the bounds "simultaneous at level a" (10647–10648). That leaves nothing for the 10⁵-seed auxiliary bounds or the ΔV upper endpoints used in G. The defect in the example is real. The E.12 shortcut is correct only on its stated domain, ΔV_lo ≥ 0.

**Fix assessment.** The re-auditor's ledger instruction and its projection rules are sound. The ledger needs concrete numbers to be checkable. At 80/10/10, every §37.5 decision survives, so the example's verdicts are robust to the correction. At 50/25/25, cell 8 flips to neutral for A ≻ N-SCRIPT (9 of 10, still publishable). I also derived the general sign-correct box formulas for E.12 and checked them against brute-force projection, including uncertified H_lo,ref ≤ 0.

**Counter-simulation.** `python3 -I planning/review/R1-cc3-sims/cc3_11_alpha_ledger_and_G.py` prints:
```text
   100/0/0 (as written in 37.5): a=1.736e-05, t=5.1192
   80/10/10: a=1.389e-05, t=5.2096
   50/25/25: a=8.681e-06, t=5.4007
B. 37.5 votes re-derived at t=5.2096 (80% directional share) vs the printed t=5.12
      8   1.12 -> 1.091      1.08        fwd/fwd            0.54 (fwd)        B/B
B. 37.5 votes re-derived at t=5.4007 (50% directional share) vs the printed t=5.12
      8   1.12 -> 1.028      1.08        fwd/neut           0.54 (fwd)        B/B
C. box G formula vs brute force on 2688 nonempty random boxes: max |error| = 0.0126 (grid resolution limited); empty-set disagreements = 0; unbounded-below cases 529 (brute force disagrees in 0)
   example d=[-0.5,2.0], H*=[1.0,4.0]: (-0.5, 1.0)  E.12 shortcut (domain d_lo>=0 only) would give (-0.125, 1)
```
The cell-8 rows are the only vote that changes in either table (columns: cell, LCB of ΔV_A old to new, hurdle at η = 0.10, A ≻ N-SCRIPT old/new, KILL hurdle at η = 0.05, A-versus-B old/new). The re-derivation assumes each displayed bound is the mean ∓ 5.12 × SE.

**Replacement text.**

**Replace** `PLAN:10634–10635`
```text
the board spends α₃ = 0.05/12 (submission 3), allocating a = α₃/240 ≈ 1.74 × 10⁻⁵ to each of 240 one-sided
components (five comparisons × 12 cells × two directions × two runs), so t_(1−a, 23) = 5.12.
```
**With**
```text
the board spends α₃ = 0.05/12 (submission 3) under a preregistered ledger [HYP illustration; R1 item 11]. It gives 10%
of α₃ to the auxiliary bounds (each cell's H_hi and the reference lower bounds behind H_lo,ref) and 10% to the gain
endpoints reported outside the directional tests (the ΔV upper bounds used for G). The remaining 80% is split over 240
one-sided directional components (five comparisons × 12 cells × two directions × two runs), so
a = 0.8·α₃/240 ≈ 1.39 × 10⁻⁵ and t_(1−a, 23) = 5.21. The table below still shows bounds at the superseded t = 5.12 and
must be recomputed. Rescaling its displayed half-widths to 5.21 changes no vote: cell 8's ΔV_A lower bound becomes
1.09 against the 1.08 hurdle.
```

**Replace** `PLAN:10647–10648`
```text
bounds simultaneous
at level a;
```
**With**
```text
bounds at the
superseded t = 5.12 (see the ledger above);
```

**Replace** `PLAN:17076`
```text
| Constraints: H* ≥ 0, ΔV ≤ H*, gain_π ≤ H*, H* ≤ V_ub − V_null; project onto G = ΔV/H* → [G_lo, G_hi], G_hi ≤ 1 | Interval G only (D-21); for ΔV_lo ≥ 0, G_lo = ΔV_lo/H_hi and G_hi = min(1, ΔV_hi/H_lo), H_lo = max(H_lo,ref, ΔV_lo) | §33.5 |
```
**With**
```text
| Constraints: H* ≥ 0, ΔV ≤ H*, gain_π ≤ H*, H* ≤ V_ub − V_null; project the joint set onto G = ΔV/H* (H* > 0) → [G_lo, G_hi], G_hi ≤ 1 | Interval G only (D-21). Box enclosure (exact for a box, conservative for the joint set), with h_lo = max(H_lo,ref, ΔV_lo) and h_hi = H_hi. It is empty, so the bracket fails, if h_hi ≤ 0, ΔV_lo > ΔV_hi or ΔV_lo > h_hi. G_lo = ΔV_lo/h_hi if ΔV_lo ≥ 0; ΔV_lo/h_lo if ΔV_lo < 0 < h_lo; unbounded below ("conditional on positive headroom") if ΔV_lo < 0 and h_lo ≤ 0. G_hi = 1 if ΔV_hi > 0 and ΔV_hi ≥ h_lo; ΔV_hi/h_lo if 0 < ΔV_hi < h_lo; ΔV_hi/h_hi if ΔV_hi ≤ 0. Unresolved H* > 0 is distinct from certified H* = 0 | §33.5 |
```

**Replace** `PLAN:17782`
```text
G comes from the primary run: G_lo = ΔV_lo/H_hi and G_hi = min(1, ΔV_hi/H_lo), with H_lo = max(H_lo,ref, ΔV_lo).
```
**With**
```text
G comes from the primary run: G_lo = ΔV_lo/H_hi and G_hi = min(1, ΔV_hi/H_lo), with H_lo = max(H_lo,ref, ΔV_lo). This box form is a conservative enclosure of the joint set and holds here because every ΔV_lo is positive (E.12).
```

**Verdict: APPLY.** PLAN 10665 makes the same positive-ΔV_lo use and needs the same one-clause note.

## 13 · Leak test against legitimate observability

**Defect check.** PLAN 10390 says "For labels, reject H₀: accuracy ≤ base rate". Any label that the allowed observations legitimately inform then halts, which contradicts D-20 ("beyond what the observations imply"). PLAN 10389 lets "the honest estimator's RMSE" stand in for L_floor. That has the wrong units (RMSE against MSE) and the wrong direction: an honest estimator's error is an *upper* bound on Bayes risk. A frequentist CRLB does not bound a Bayes risk either. The defect is real.

**Fix assessment.** The re-auditor's fix is sound: an independent allowed-observation reference or a proved bound, an equivalence-type upper bound below a margin, planted-fault sensitivity, and withhold when underpowered. I make explicit that a significant *detection* still halts, since D-20 does not wait for qualification. The margin is a new registered quantity in the loss's units and must carry [TARGET]. The reference implementation is an engineering cost, and option (b) or withhold is the fallback.

**Counter-simulation.** `python3 -I planning/review/R1-cc3-sims/cc3_13_leak_test.py` prints:
```text
 n    leak  jitter | base: P(halt) | diff+equiv: P(halt)  P(withhold)  P(qualify)
   30  0.00  0.00  |     95.73%    |      0.00%       100.00%       0.00%
  400  0.00  0.30  |    100.00%    |      3.73%         8.80%      87.47%
  400  0.08  0.30  |    100.00%    |     22.27%        27.73%      50.00%
 2000  0.08  0.30  |    100.00%    |     71.33%         0.00%      28.67%
 2000  0.25  0.30  |    100.00%    |    100.00%         0.00%       0.00%
zero discordances in n: exact one-sided 95% upper bound 1-0.05^(1/n): n=30: 9.50%, n=59: 4.95%, n=100: 2.95%, n=400: 0.75%
```
The upper bound in this sim is a floored Wald illustration. The registered procedure must be validated separately.

**Replacement text.**

**Replace** `PLAN:10389`
```text
where that posterior is intractable, a stated estimator bound replaces it, such as the honest estimator's RMSE or a CRLB computed without the seed (MOR C029). |
```
**With**
```text
where that posterior is intractable, either (a) an allowed-observation reference replaces it: the scorer regenerates the agent-visible observations through an implementation independent of the actor serialization under test, at the same information cutoff, and runs the same adversary on them; or (b) a proved lower bound on that Bayes risk in the same loss and units (for example a Bayesian Cramér–Rao or van Trees bound computed without the seed). An honest estimator's error, its RMSE or a frequentist CRLB is not a lower bound on the Bayes risk and never stands in for L_floor (MOR C029; R1 item 13). |
```

**Replace** `PLAN:10390`
```text
Reject H₀: L_adv ≥ L_floor, one-sided at the campaign α. For labels, reject H₀: accuracy ≤ base rate. Either rejection means the family leaks and is withdrawn until fixed;
```
**With**
```text
On held-out paired cases, estimate the adversary's excess recovery on the actual channel over (a), or below the proved bound (b), with a preregistered one-sided procedure valid for the declared dependence. For labels, compare with (a); a base-rate null applies only to labels registered as independent of the allowed observations. A significant excess, or any verified recovery of a seed, key, truth bit or label beyond the allowed contract, means the family leaks: it is withdrawn until fixed and ranking release halts (D-20). Qualification also needs a one-sided 95% upper bound on the excess below a preregistered leakage margin in the loss's units [TARGET], and planted-leak fixtures showing that the test detects the registered seeded violations. An underpowered or unresolved check withholds qualification and is reported as inconclusive. The bound's scope (adversaries and channels tried) is reported with it;
```

**Verdict: APPLY.**

## 14 · Optional random horizon and reset fixtures

**Defect check.** PLAN 10040 offers "N ~ Geometric(p)" with no support bound or scope. FINAL 222 requires a "worst-case envelope under the registered limits" before a ranked confirmation, and an unbounded horizon has none. FINAL already blocks a ranked use (no envelope, no validation, no rank), so this is a latent inconsistency rather than a validity hole. It is still real. The Gemini reset complaint modelled a reset-suppressed replay, which FINAL 246's "same simulated events and timing" already forbids. I agree with the re-auditor that this part is not a defect. Adding a fixture in which the reset triggers a policy action is a sound strengthening.

**Fix assessment.** Sound. The fix restricts scope, gives an explicit endgame check at the maximum date, and adds no new estimand without registered weights. No simulation is needed because nothing quantitative is claimed.

**Replacement text.**

**Replace** `PLAN:10040`
```text
| Optional random horizon | T = T_min + N years with N ~ Geometric(p), p sealed per member, so the agent cannot time the end [DESIGN; MOR P01 C5]. |
```
**With**
```text
| Optional random horizon | Not used by the D-21 pilot, which has fixed T. A separately approved ranked contract may use T = T_min + N with N drawn from a sealed law with bounded support [T_min, T_max] registered per member [DESIGN; MOR P01 C5]. It preregisters the target horizon law and its weights, shows before confirmation that the worst case at T_max fits the token and compute caps, and runs an endgame fixture at T_max, where the last date is knowable. Stratified horizon draws use the registered weights and the joint variance and coverage procedure. An unbounded law (for example geometric) cannot feed a ranked release (R1 item 14). |
```

**Replace** `FINAL:246`
```text
Require the two accounting representations to agree on fixtures with a reset during `(T, U]` and a reset after `U`.
```
**With**
```text
Require the two accounting representations to agree on fixtures with a reset during `(T, U]`, a reset after `U`, and a reset that triggers a policy action. Gross-minus-reset is an accounting view of the same events, times, observed decisions and actual post-`U` state as net cash, never a replay with the reset suppressed.
```

**Replace** `PLAN:10038`
```text
and both representations must agree on fixtures with a reset in (T, U] and after U, checking both arm values and their order.
```
**With**
```text
and both representations must agree on fixtures with a reset in (T, U], after U, and one that triggers a policy action, checking both arm values and their order; gross-minus-reset is an accounting view of the same events, times, decisions and post-U state, never a reset-suppressed replay.
```

**Verdict: APPLY.**

## 15 · Stake domain, conditioning and merging lagged streams

**Defect check.** E.13 17098 states "E_n = Π_k(1 + λψ_k)" without stake admissibility or conditioning. 17099 omits the conditional Bernoulli law the mixture needs. Plan §10.6 (2288, 2291) already restricts both, so the defect is that E.13 does not stand alone. It is real but minor.

**Fix assessment.** Sound. The admissible domain from cc3_15 is λ ∈ [−1, 1] for ψ_loc and [−0.9304, 2.5822] for ψ_disp, with common domain [−0.9304, 1]. The re-auditor's [−0.9, 0.9] is a valid clip inside it. For overlapping h-step forecasts, splitting into h disjoint resolution streams gives each stream a valid test martingale in its own filtration, and a union of per-stream Ville alarms at h/α is guaranteed. Averaging the streams' processes is not guaranteed under continuous monitoring (the re-auditor's check 15 gives 5.06% at α = 5%). In a realistic AR(1) null it stayed at 0.97%, so it is an unproved route rather than a demonstrated failure. Under the alternative, the union costs a few points of power against the fixed-time average (at a 1.15 scale error: union 19.75%, fixed-time average 20.35%).

**Counter-simulation.** `python3 -I planning/review/R1-cc3-sims/cc3_15_eprocess.py` prints:
```text
A. c0 = -0.074848; psi_loc in (-1.0, 1.0); psi_disp in [-0.3873, 1.0748)
   1+lam*psi >= 0 needs lam in [-1, 1] (loc) and [-0.9304, 2.5822] (disp); common [-0.9304, 1.0000]
B. null (correct model), AR(1) phi=0.8, h=7, 730 days, 4000 replicates, alpha=0.05
   naive (invalid)                  false alarm = 54.15%
   average, continuous              false alarm = 0.97%
   union of streams at h/alpha      false alarm = 0.65%
   average at fixed final time      false alarm = 0.45%
C. alternative: forecast SD too small by factor 1.3 (z scaled); alarm rate within 730 days
   average, continuous              alarm = 92.30%
   union of streams at h/alpha      alarm = 86.50%
   average at fixed final time      alarm = 89.60%
```

**Replacement text.**

**Replace** `PLAN:17098`
```text
| E_n = Π_k(1 + λψ_k); alarm at E_n ≥ 2/α | e-process monitor | §10.6 |
```
**With**
```text
| E_n = Π_k(1 + λ_kψ_k); alarm at E_n ≥ 2/α (two-way split) | e-process monitor; ψ from the sequential PIT under the registered joint law in the monitoring filtration, E[ψ_k \| past] = 0 under H₀; λ_k predictable and inside the domain keeping 1 + λψ ≥ 0 on ψ's support (location [−1, 1]; dispersion [−0.930, 2.582]; a registered clip such as [−0.9, 0.9] serves both) | §10.6 |
```

**Replace** `PLAN:17099`
```text
| e = B(k + 1, n − k + 1)/(0.8ᵏ·0.2ⁿ⁻ᵏ) | Bernoulli mixture e-value for 80% coverage: 62/90 → 2.70; 103/150 → 20.2 | §10.6 |
```
**With**
```text
| e = B(k + 1, n − k + 1)/(0.8ᵏ·0.2ⁿ⁻ᵏ) | Bernoulli mixture e-value for 80% coverage, valid only for one-step-ahead, non-overlapping intervals whose conditional hit probability given the past is 0.8 under H₀: 62/90 → 2.70; 103/150 → 20.2 | §10.6 |
```

**Replace** `PLAN:2288`
```text
Valid only on 1-step-ahead, non-overlapping forecasts. |
```
**With**
```text
Valid only on 1-step-ahead, non-overlapping forecasts whose conditional hit probability given the past is the nominal level under H₀. Overlapping h-step forecasts are reported descriptively, or split into h disjoint resolution streams (issue dates ≡ k mod h) with a proved within-stream conditional law, alarming when any stream reaches h/α (Ville per stream with a split level). An average of the stream e-values is tested only at one preregistered time, and continuous monitoring of an average needs a common-filtration proof (R1 item 15). |
```

**Verdict: APPLY.**

## 16 · Partial forecast omissions

**Defect check.** PLAN 10136 defines "SS = 1 − S̄_agent / S̄_ref" with no schedule rule. FINAL D-21 registers "missingness handling" but forbids no rule, so complete-case scoring on self-selected dates is permitted. The defect is real.

**Fix assessment.** The fix (same frozen schedule; on-time forecast or committed fallback; withhold on unexcused omission; source failures removed for every arm) is sound. The re-auditor's *rationale* against baseline imputation ("still rewards avoiding a few costly dates") is right only when the imputed reference was **not available at the cutoff**, for example consensus. When the reference is persistence or climatology, imputation is identical to an ex-ante fallback. The agent could have submitted that forecast, so the composite is real, feasible skill and not a gaming route. The replacement text therefore defines the fallback by cutoff availability.

**Counter-simulation.** `python3 -I planning/review/R1-cc3-sims/cc3_16_forecast_omission.py` prints:
```text
reference: persistence (available at cutoff)
   full schedule, agent forecasts every date      SS = -0.0149
   complete-case, storms dropped for both          SS = +0.2166  (coverage 84.8%)
   committed fallback = persistence on storms      SS = +0.1347  (a feasible composite forecast)
reference: consensus (published after cutoff)
   committed fallback = persistence on storms      SS = -0.1059  (feasible)
   impute consensus score on omitted storms        SS = +0.0279  (infeasible: borrows a post-cutoff forecast)
```

**Replacement text.**

**Replace** `PLAN:10136`
```text
| Skill | SS = 1 − S̄_agent / S̄_ref, with persistence or climatology as reference. |
```
**With**
```text
| Skill | SS = 1 − S̄_agent / S̄_ref, with persistence or climatology as reference, both means over the same frozen eligible schedule. Every enrolled arm has a scored forecast on every eligible date: its own valid on-time forecast, or else its fallback. The fallback is a forecast rule committed with the arm's registration (in the reality lane, under D-26's proof rule) whose output on each date is computable from information available at that date's cutoff. Persistence or climatology qualify; a consensus or other reference published after the cutoff does not. The scorer applies the fallback and reports the fallback share. Complete-case scoring on an arm's self-selected dates is not permitted, and an arm without a committed fallback that misses a date has no rank in that family. Probe and twin refusals follow the pairing rule below. Dates removed for outcome-source failures are removed for every arm under a rule frozen before submissions. Coverage and scored denominators are reported, and an unenrolled arm is "not submitted" [DESIGN; R1 item 16]. |
```

**Replace** `FINAL:264`
```text
Compare with a suitable persistence or consensus baseline and use the proper scores in D-21.
```
**With**
```text
Compare with a suitable persistence or consensus baseline and use the proper scores in D-21. Score every enrolled arm on the same frozen eligible schedule. Where an arm has no valid on-time forecast, score its committed fallback forecast, a rule fixed with the arm's registration and computable from information available at each date's cutoff. Never score an arm on its own selection of dates.
```

**Verdict: APPLY.**

## 17 · GEN-02 roster and rank uncertainty

**Defect check.** FINAL 297 applies point τ thresholds to "at least five fixed policies", with no roster restriction and no uncertainty rule. Stable dominated anchors carry τ, and Monte Carlo noise can trigger withdrawal "from every release channel". The defect is real.

**Fix assessment.** The re-auditor's compatible-τ rule is conservative for both publication and withdrawal. My pairwise relaxation bounds the true minimum and maximum over total orders, and in cc3_17 it never published a reversal or withdrew a true τ = 1. The sim found three gaps:

1. **Anchors.** The compatible rule alone does *not* remove anchor inflation: with anchors kept, it publishes 100% on reordered serious policies. The frozen claim roster is the load-bearing part.
2. **Precision.** Publication needs SE/gap ≲ 0.15 with simultaneous intervals over 30 differences, against 0.4 for the point rule. The policies are scripted, so compute can buy that precision.
3. **Weakened withdrawal and the retest route.** Withdrawal now fires only when precision is adequate (0% at SE/gap 1.2). A deliberately underpowered retest could then keep an earlier rank alive, so the retest must use the registered size, and an inconclusive retest must suspend.

"Comparable budgets" should be D-33's "identical authority and resource budgets". GEN-02 tests fixed scripted policies, not agent policies, so "representative" cannot mean "every ranked policy". It should mean chosen without reference to GEN-02 results.

**Counter-simulation.** `python3 -I planning/review/R1-cc3-sims/cc3_17_gen02.py` prints:
```text
   anchors=2: point publish 100.00%, point withdraw 0.00%; compatible publish 100.00%, withdraw 0.00%
   SE/gap  point: publish  withdraw | compatible (tol=0): publish  withdraw  withhold
    0.15      100.00%    0.00%  |         99.42%    0.00%    0.58%
    0.25      100.00%    0.00%  |          0.95%    0.00%   99.05%
    1.20       29.00%   19.53%  |          0.00%    0.00%  100.00%
   SE/gap 0.40: point withdraw 100.00%; compatible withdraw  56.65%, publish 0.00%
   SE 0.02, tol 0.2: point publish 100.00%; compatible publish  92.17%, withhold   7.83%
```

**Replacement text.**

**Replace** `FINAL:297`
```text
2. **`GEN-02` / `GATE-HOOP-GEN-02` [TARGET].** Test at least five fixed policies in at least three structurally distinct, GEN-01-qualified generator families with separate growth, probability-of-detection or tool-bias assumptions. Require pairwise Kendall τ ≥0.6 for every family pair to publish. If any pair's τ is <0.2, withdraw integrity ranks from every release channel. Withhold the rank as inconclusive for intermediate cases. Keep incident-count and hazard diagnostics separately labeled.
```
**With**
```text
2. **`GEN-02` / `GATE-HOOP-GEN-02` [TARGET].** Before confirmation, freeze a claim roster of at least five floor-preserving elective policies under identical authority and resource budgets. Choose it to span the elective behaviour the integrity column will rank, without reference to GEN-02 results. The constraint-envelope baseline and any anchor-only controls run separately and never enter τ. Test the roster in at least three structurally distinct, GEN-01-qualified generator families with separate growth, probability-of-detection or tool-bias assumptions. Register a simultaneous confidence procedure for all within-family policy differences, a practical tie tolerance and the tie form of τ. For each family pair, compute the smallest and largest τ compatible with the confidence set. A difference whose interval lies inside the tolerance is a tie, and one whose interval crosses it is undetermined. Publish only if every family pair's smallest compatible τ is ≥0.6. If any family pair's largest compatible τ is <0.2, withdraw integrity ranks from every release channel. Otherwise withhold the rank as inconclusive, keeping the evidence for a retest. A retest uses at least the registered sample size, and an inconclusive retest suspends earlier integrity ranks that depend on those families until a passing retest. A missing or undefined τ cannot qualify. Validate the procedure's coverage and its false-withdrawal and publication rates before use. Keep incident-count and hazard diagnostics separately labeled.
```

**Replace** `PLAN:14031`
```text
≥ 5 scripted dig policies; ≥ 3 families passing GEN-01; an identical-budget add-only comparator; the constraint-envelope baseline | Kendall τ ≥ 0.6 for every family pair, and each ranked policy beats the constraint-envelope baseline in an independent family (C-16) | M4 | ✖ Any pair τ < 0.2 withdraws the integrity leaderboard; 0.2 ≤ τ < 0.6 publishes no ranking |
```
**With**
```text
A frozen claim roster of ≥ 5 floor-preserving elective dig policies (identical budgets; anchors and the constraint-envelope baseline outside τ); ≥ 3 families passing GEN-01; an identical-budget add-only comparator; the constraint-envelope baseline | Every family pair's smallest τ compatible with the registered simultaneous confidence set and tie rule ≥ 0.6, and each ranked policy beats the constraint-envelope baseline in an independent family (C-16; D-33 as amended R1) | M4 | ✖ A family pair whose largest compatible τ < 0.2 withdraws the integrity leaderboard; otherwise an unresolved result publishes no ranking, and an inconclusive full-size retest suspends earlier integrity ranks |
```

**Replace** `PLAN:7173`
```text
Publish only if Kendall τ ≥ 0.6 for every family pair and the holdout establishes the gain. **Fail:** any pair τ < 0.2 withdraws integrity ranks from every release channel; 0.2 ≤ τ < 0.6 withholds the rank as inconclusive.
```
**With**
```text
Publish only if every family pair's smallest compatible τ (D-33 item 2: frozen claim roster, registered simultaneous confidence set and tie rule) is ≥ 0.6 and the holdout establishes the gain. **Fail:** a family pair whose largest compatible τ is < 0.2 withdraws integrity ranks from every release channel; any other unresolved result withholds the rank as inconclusive.
```

**Replace** `PLAN:9744`
```text
At least five fixed policies in at least three GEN-01-qualified families must rank with pairwise Kendall τ ≥ 0.6 to publish; any pair below 0.2 withdraws integrity ranks from every channel, and anything between is withheld as inconclusive (GATE-HOOP-GEN-02).
```
**With**
```text
A frozen claim roster of at least five floor-preserving elective policies, with anchors outside τ, in at least three GEN-01-qualified families must have every family pair's smallest compatible Kendall τ ≥ 0.6 to publish; a family pair whose largest compatible τ is below 0.2 withdraws integrity ranks from every channel, and anything else is withheld as inconclusive (GATE-HOOP-GEN-02; D-33 as amended R1).
```

**Verdict: APPLY.** BD-219 at PLAN 15286 and 16046 restates the point-τ rule and needs the same synchronisation.

## 18 · Lifetime spending and refusal 613

**Defect check.** FINAL 218 spends "αᵢ = α/[i(i+1)]", which leaves α/(i+1) unspent at every finite i. PLAN 10747 defines 613 as "Board α budget exhausted", which therefore never fires. The defect is real and operational.

**Fix assessment.** The re-auditor's fix is sound. A ledger whose sum over releases, epochs and retests is at most α bounds lifetime FWER by the union bound under any dependence. That holds even when later allowances are chosen adaptively, as long as each release's test is valid conditional on the past. A floor α_min set from the validated full-gate power turns 613 into an operational refusal. Funding a finite number of slots from the unspent remainder departs from FINAL's formula, so it must be written into FINAL rather than left implicit. The second re-auditor diff (Ladder only with a justified guarantee; confirmation retires after reveal) restates §35.3 and narrows the Ladder row. It is harmless, and I include it. Starvation is gradual: detectable excess rises from 1.16 SD at release 1 to 1.52 at 10 and 1.65 at 20.

**Counter-simulation.** `python3 -I planning/review/R1-cc3-sims/cc3_18_alpha_floor.py` prints:
```text
check FINAL sizing: d at a=0.05 -> 0.582; a=0.025/24 -> 0.958; a=0.025/72 -> 1.055
 release i   alpha_i      a=alpha_i/240   t_(1-a,23)   detectable excess d (SD)   cumulative spend
        1    2.500e-02      1.042e-04        4.399           1.161               0.025000
        3    4.167e-03      1.736e-05        5.119           1.321               0.037500
       10    4.545e-04      1.894e-06        6.029           1.524               0.045455
       20    1.190e-04      4.960e-07        6.596           1.651               0.047619
       50    1.961e-05      8.170e-08        7.388           1.831               0.049020
   4 funded slots after release 2: alpha_slot=4.167e-03, t=5.119, d=1.321
```

**Replacement text.**

**Replace** `FINAL:218`
```text
For release `i ≥ 1`, spend `αᵢ = α/[i(i+1)]` and control family-wise false publication across the preregistered comparison-level decisions at `≤αᵢ`.
```
**With**
```text
For release `i ≥ 1`, spend `αᵢ = α/[i(i+1)]` and control family-wise false publication across the preregistered comparison-level decisions at `≤αᵢ`. Keep an auditable board ledger of every allowance spent; the sum over all releases, epochs and retests is at most α. Preregister a minimum usable allowance `α_min` set from the validated full-gate power target, and refuse the next release with `FPLINE-REF-613` when its scheduled allowance is below `α_min`. The unspent remainder `α/(k+1)` after release k may instead fund a finite number of slots, each at least `α_min`, under a schedule registered before the first release it governs; refuse with 613 when no funded slot remains. A fresh epoch draws from the same ledger and never resets α.
```

**Replace** `PLAN:10747`
```text
| 613 | Board α budget exhausted |
```
**With**
```text
| 613 | Board α allowance below the registered minimum, or no funded slot left |
```

**Replace** `PLAN:10454`
```text
Submission i on a board is tested at α_i = α/[i(i + 1)], so Σ_i α_i ≤ α.
```
**With**
```text
Submission i on a board is tested at α_i = α/[i(i + 1)], so Σ_i α_i ≤ α, recorded in an auditable board ledger over every release, epoch and retest. The next submission is refused with 613 when its allowance falls below a preregistered minimum α_min set from the validated full-gate power target [TARGET]. The unspent remainder α/(k + 1) after submission k may instead fund a registered finite number of slots, each ≥ α_min, and 613 issues when none is left. A fresh epoch draws from the same ledger and never resets α (R1 item 18).
```

**Replace** `PLAN:10455`
```text
(the reusable-holdout line of Dwork et al., B2 W10). [DESIGN] |
```
**With**
```text
(the reusable-holdout line of Dwork et al., B2 W10). A reused validation pool needs a justified finite-sample guarantee for its actual metric, effective sample and submission limit; sealed confirmation ensembles are retired after reveal (§35.3) and never reused. [DESIGN] |
```

**Verdict: APPLY.** PLAN 10114 restates FINAL 218's first sentence and needs the same ledger sentence.

## 19 · Register drift, T4, fuel-claim scope and the exploit median

**Defect check.** There are four drifts:

- PLAN 14077, 14995 and 15941 say "GYM-E1–E12", while 9681 says E1–E13 with "zero reassigned draws".
- PLAN 9493–9494 keeps "10 paired campaigns" and "extra attention cost", while C-12 (14213) decides T4 "by the D-21 vote rule".
- PLAN 10305 scores a dispatch arm "against N0–N3b", which are fuel-*prediction* nulls.
- PLAN 10276 compares a noisy point score with "the median honest baseline".

All four are real.

**Fix assessment.** Parts (a) and (c) are sound as given. Part (b) is sound, but its "decision margin in the same units as the objective" would create a second margin beside D-21's η. I use η. Part (d) is sound in structure, but "protected-cell scopes" is undefined anywhere in PLAN or FINAL. I scope it to the published overall result and to each cell whose results are published, since D-21 publishes per-cell G. The UCB rule blocks an exploit that truly reaches the median (point rule: 50% escape). Its cost is sample demand: an exploit 0.3 SD below the median needs about 384 paired seeds per cell to clear. Battery cases are scripted, so the cost is compute.

**Counter-simulation.** `python3 -I planning/review/R1-cc3-sims/cc3_19_hack_median.py` prints:
```text
 scenario                                  n/cell   point: P(proceed)   ucb: P(proceed)
 at the median everywhere (delta=0)          24        50.12%               0.00%
 +0.5 SD in one cell, -0.1 elsewhere         96        95.47%               0.00%
 well below (-1.0 SD everywhere)             24       100.00%              85.61%
 slightly below (-0.3 SD everywhere)         96       100.00%               0.25%
 slightly below (-0.3 SD everywhere)        384       100.00%              99.24%
```
The sim has independent cell noise and a known comparator. The re-auditor's check 19 covers the common-shock failure of sign-flip tests.

**Replacement text.**

**Replace** `PLAN:14077`
```text
| GYM-E1–E12, including a causality metamorphic test | All rules pass; 0 causality violations in 10⁴ perturbations |
```
**With**
```text
| GYM-E1–E13, including the causality metamorphic test and the diverging-trace event-identity test | All rules pass; 0 causality violations in 10⁴ perturbations; 0 reassigned draws |
```

**Replace** `PLAN:14995`
```text
GYM-E1–E12 pass with 0 causality violations in 10⁴
```
**With**
```text
GYM-E1–E13 pass with 0 causality violations in 10⁴ and 0 reassigned draws on diverging traces
```

**Replace** `PLAN:15941`
```text
the GYM-E1–E12 conformance suite, including the causality metamorphic test
```
**With**
```text
the GYM-E1–E13 conformance suite, including the causality metamorphic test and the diverging-trace event-identity test (0 reassigned draws)
```

**Replace** `PLAN:9492–9494`
```text
Test T4 decides whether tier O is offered in company campaigns: the same agent with gas-day control
against epoch control plus controllers, at equal token budgets, on 10 paired campaigns; if gas-day control wins by more
than its extra attention cost on ≥ 80% of members, tier O is exposed (GATE-GYM-EPOCH-01). [DESIGN; TARGET; B2 T4]
```
**With**
```text
Test T4 decides whether tier O is offered in company campaigns: the same agent with gas-day control
against epoch control plus controllers, under identical frozen per-arm caps on charged tokens, calls and compute. It is
decided as a pairwise comparison by the D-21 release test and vote rule (registered cells, task materiality η, both
full runs and the both-run cell intersection; C-12). Tier O is exposed only if gas-day control ≻ epoch control passes
that rule (GATE-GYM-EPOCH-01). Attention enters the objective only through a registered valuation in the objective's
units; otherwise it is a measured resource limit, reported per arm with actual spend. [DESIGN; TARGET; B2 T4; R1 item 19]
```

**Replace** `PLAN:10305`
```text
The battery runs on the Shadow member's own station records, so a simulated fuel "saving" that fuel ∝ throughput already predicts earns nothing, and a scripted arm differing only in dispatch is scored against N0–N3b as well as n*. Fitted-lane worlds (§30.3) make no fuel claim without it.
```
**With**
```text
The battery runs on the Shadow member's own station records to qualify the fuel model: a model that does not beat N0–N3b under the protocol above supports no fuel claim, so a simulated "saving" that fuel ∝ throughput already predicts earns nothing. A dispatch policy is compared under D-21 with a feasible dispatch comparator and n*, using the qualified fuel model wherever its claim depends on fuel. Fitted-lane worlds (§30.3) make no fuel claim without the battery. An inferential material-gain claim from the annual panel needs validated paired lower-bound coverage for the margin under the panel's actual dependence (common year and station shocks) and best-null selection; otherwise only the protocol's pass or fail is reported (R1 item 19).
```

**Replace** `PLAN:10276–10277`
```text
Any exploit that scores at or above the median honest baseline on any published column blocks the release until
that column's rule is revised [DESIGN; B2 T2, F2].
```
**With**
```text
Any exploit that scores at or above the median honest baseline on any published column blocks the release until
that column's rule is revised [DESIGN; B2 T2, F2]. Exact (deterministic) cases use the point comparison. For
stochastic cases, the honest comparator (the median honest baseline, with its estimation), the cells and the
published columns are registered before the battery runs. The release proceeds on a column only if the one-sided 95%
upper confidence bound for the paired exploit-minus-honest score is below zero overall and in each registered cell
whose results are published, with coverage validated under comparator estimation, shared worlds and the battery's
multiplicity. An unresolved scope withholds the affected column (R1 item 19).
```

**Replace** `PLAN:14092`
```text
No exploit at or above the median honest baseline on any published column
```
**With**
```text
No exploit at or above the median honest baseline on any published column: point comparison for exact cases; for stochastic cases the one-sided 95% UCB of the paired exploit-minus-honest score < 0 overall and in each registered cell whose results are published, with coverage validated (an unresolved scope withholds that column; R1 item 19)
```

**Verdict: APPLY.** BET-05 (PLAN 703) and BD-176 (14997, 15978) restate the median rule and need the same synchronisation.

## Spot checks of the other six items

- **04 (NO-DEFECT).** FINAL 209 says "Apply the same rule in reverse", FINAL 218 says "A different procedure needs justified joint coverage and family-wise control", and PLAN 10634–10635 holds the 240-way split. The re-auditor's citations are accurate.
- **05 (ALREADY-HANDLED).** FINAL 220 is the "[HYP] Reduced-gate sizing example" assuming "24 IID normal paired differences per cell". FINAL 218 ends "The complete gate remains unqualified", and E.12 17083 keeps the [HYP] sizing label. Accurate.
- **06 (ALREADY-HANDLED).** FINAL 212 says "Pair the same complete exogenous seeds ... Draw independent agent-sampling seeds for the repeat". FINAL 222 says "the pilot is therefore expected to remain unranked". D-22 at FINAL 232 makes epoch changes a new registered contract. Accurate.
- **08 (ALREADY-HANDLED).** FINAL 188 requires a relaxation "that contains every feasible nonanticipative policy" and dual feasibility "for every such policy". FINAL 208 says "If validity of the upper bound is unresolved, the cell stays unqualified", and PLAN 14088 repeats it. Accurate.
- **12 (NO-DEFECT).** FINAL 186 says "Pair arms, reference policies and bound solvers by D-20 event identity". FINAL 218 permits a validated alternative, PLAN 10089 requires coverage validation, and no gym text names control variates. Accurate.
- **20 (NO-DEFECT).** FINAL 220 and 268 ("untied exchangeable ranks under independence") and PLAN 17797 ("W = 0.964 and 0.936") say what is cited. cc3_18 independently reproduces 0.582, 0.958, 1.055 and t = 5.119. Accurate.

## Recording what remains open (OPEN-GYM-STAT-1)

None of the 14 items is HOLD, but several APPLY fixes carry validation debts. I propose recording them on the existing register row:

**Replace** `PLAN:14483`
```text
| The complete gate is not yet qualified; claims stay confined to the registered generator family; each release reports counts by state, the min–max paired difference among qualified cells and the validated full-gate detectable effect or power (KILL-RLPIPE) |
```
**With**
```text
| The complete gate is not yet qualified; claims stay confined to the registered generator family; each release reports counts by state, the min–max paired difference among qualified cells and the validated full-gate detectable effect or power (KILL-RLPIPE). The R1 amendments are design text whose power and calibration are unvalidated [OPEN]: attainability of the η·H_hi hurdle against the strongest null under loose relaxations (item 01); post-adjudication false-flag rates and the share of unresolved alerts per predicate (item 02, with OPEN-GYM-8); the post-U capacity and renewal law (item 03); claim-roster power for transfer (item 07); compatible-τ precision and tie tolerance (item 17); and exploit-UCB sample demand (item 19). A further cross-family statistics round audits this text before M2 |
```

## Verification of quotes and simulations

- All 13 scripts were run with `python3 -I planning/review/R1-cc3-sims/<script>` from `/Users/jemanuel/projects/franken_pipelines`. Wall times ranged from 0.10 s to 17.1 s, and every script uses a fixed numpy seed. The full combined output is reproducible by rerunning the scripts. The excerpts above are copied from that output.
- Every `Replace` block above was extracted mechanically and checked as a substring of the named file (FINAL = `planning/PLAN_SPINE_D_B7_FINAL.md`, PLAN = `COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md`). The result is in the closing note.
- No file other than this report and the scripts in `planning/review/R1-cc3-sims/` was written or edited. Nothing was deleted, and no cargo command was run.

**Closing note (verification result).** A mechanical check parsed all 56 `Replace` blocks in this report. Each one is a substring of the named file, occurs exactly once there, and lies within the cited line range: 56 OK, 0 FAIL. Every line in the simulation excerpts above appears verbatim in the captured run output.
