| Item | Verdict | Reason |
|---|---|---|
| 01 | CONFIRMED-DEFECT/REVISE-FIX | A selected null can exhaust the reference library's certified gain and block even a strong challenger. Preserve comparator-relative materiality and lock a separate mask per threshold. |
| 02 | CONFIRMED-DEFECT/REVISE-FIX | The fixture's honest-pass allowance is incompatible with treating noisy alerts as release-wide violations. Adjudicate flags before applying the hard rule. |
| 03 | CONFIRMED-DEFECT/REVISE-FIX | The plan's contract-book row conflicts with FINAL's post-cutoff valuation. A two-cutoff sensitivity check can miss the same omitted cash flow twice. |
| 04 | NO-DEFECT | The conservative allocation controls its stated error. Partial conjunction can improve power under additional conditions, and a more sensitive veto changes the decision rule. |
| 05 | ALREADY-HANDLED | FINAL's Gaussian calculation is a sizing example, and the complete gate remains unqualified pending validation. The proposed stratified test itself lacks the claimed guarantee. |
| 06 | ALREADY-HANDLED | FINAL gives the overrun, withholds the rank, and describes the shared-world repeat as an agent-reseed check. The nested design tests a different contract. |
| 07 | CONFIRMED-DEFECT/REVISE-FIX | Fixed weak anchors can dominate the transfer coefficient. Freeze the target roster and validate joint uncertainty. |
| 08 | ALREADY-HANDLED | FINAL requires admissible-policy containment and universal dual feasibility, which exclude the two invalid solves. |
| 09 | CONFIRMED-DEFECT/REVISE-FIX | The authoritative gate row permits invalid T1 stability. Synchronize the pass condition and retain the existing published-order safeguards. |
| 10 | CONFIRMED-DEFECT/REVISE-FIX | A realized pressure path can depend on failures. Specify a predictable at-risk compensator for the simulator's event law. |
| 11 | CONFIRMED-DEFECT/REVISE-FIX | The worked example consumes its full allowance before covering the joint bound components. FINAL already governs sign-correct projection and selection. |
| 12 | NO-DEFECT | Control variates are optional. The toy gain is useful for sizing, with an approximate interval and an independently estimated control mean. |
| 13 | CONFIRMED-DEFECT/REVISE-FIX | The label test can flag legitimate information. Compare against an independent observation contract and bound the tested signal separately from structural custody. |
| 14 | CONFIRMED-DEFECT/REVISE-FIX | The optional unbounded horizon needs a scope limit for ranked work. Matched cash accounting already preserves the reset-driven trajectory. |
| 15 | CONFIRMED-DEFECT/REVISE-FIX | The conditional monitor rules defeat the overlap example, but stake admissibility needs to be explicit. Averaging lagged stream e-values can fail at a stopping time. |
| 16 | CONFIRMED-DEFECT/REVISE-FIX | Regular forecast omissions have no binding scoring rule. Baseline imputation still rewards avoiding a few costly dates. |
| 17 | CONFIRMED-DEFECT/REVISE-FIX | Stable weak anchors and noisy point ranks can decide GEN-02. Use a frozen claim roster and uncertainty about the rank order. |
| 18 | CONFIRMED-DEFECT/REVISE-FIX | The spending rule never literally exhausts at finite release count. Give refusal 613 an operational threshold while preserving board-wide FWER. |
| 19 | CONFIRMED-DEFECT/REVISE-FIX | The step gate and the epoch and dispatch prose drift. The statistical fixes require different evidence and assumptions than the toy tests supply. |
| 20 | NO-DEFECT | The numerical checks agree. The script verifies neither every scoring formula nor the implemented custody controls. |

“FINAL” denotes `planning/PLAN_SPINE_D_B7_FINAL.md`, with the installed SHA-256 in the spine (lines 253–269). “Plan” denotes `COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md`. All 20 lead `.out` files match the corresponding review transcript blocks exactly after trimming outer whitespace. The output findings below distinguish that match from endorsement of the numbers' stated interpretation. The revised diffs are proposed edits only. Plan §52.1 makes §52.3 the sole gate definition site, so a conflicting row is called out even where FINAL states the intended rule correctly.

The independent checks below can be reproduced from the workspace root with `python3 -B planning/review/R1-reaudit-sims/check_revisions.py`. Each cited result identifies its printed item number.

## 01 · Selected null, reference headroom and decision mask

**Fidelity.** FINAL 192 says “Use it in every paired gain, both headroom bounds and `KILL-RLPIPE`.” FINAL 188 and 208 include the LP in the reference library and require “`η × H_hi ≤ H_lo,ref`.” Plan 10219 makes LP eligible and specifies replanning each epoch. The script's Scenario A faithfully models the failure under a library in which the selected comparator dominates. Scenario B instead stipulates a weaker origin while a stronger eligible LP exists. Its repeat generates two independent differences and evaluates only forward LCBs, so it is a local power example rather than the actual shared-exogenous, conduct-audited release test.

**Output.** `sim01` gives 0/12 under either old toy scenario, 12/12 qualified and both-run forward with the proposed fix, and 0/2,000 false forward votes at the huge hurdle. The printed value near 0.32 is a label rather than an estimated statistic. With the script's 3.2 critical value and SD 8 the width calculation needs about 133,747 seeds for width 0.07, rather than the review's 147,456 unless a different critical value is used.

**Defect.** On joint coverage, if every reference gain over the selected null is nonpositive then every LCB is nonpositive, even if an unevaluated candidate has material gain. D-21 and §52.3 at 14091 block that challenge by construction. A stronger *other* frozen reference could solve a particular cell, so this is a conditional deadlock rather than a universal algebraic contradiction. §37.5 selected N-SCRIPT on discovery and K.6 states N-LP is a separate reference. Neither proves N-LP was barred from selection. The worked §37.5 mask does drift across thresholds. At 0.05 cell 9 meets the bracket-ratio criterion (0.51 ≤ 0.7), while cell 10 still fails (0.49 > 0.4). The corrected example needs cell 9's repeat evidence to report its new vote and the resulting denominators.

**Fix.** Retain the strongest eligible comparator. An origin change changes the economic hurdle and can reject a policy for capturing an improvement that was material above the strongest null. Keeping only an auxiliary precision check can also admit a precisely estimated loose bound or a cell with zero attainable gain. Those cells should be visible as neutral or uninformative, with their effect on power calibrated before confirmation. Independent check 01 prints `gain=0.20; comparator hurdle=0.05; floor hurdle=0.50; floor-origin vote flips`. A forward gain against a feasible null can itself establish positive headroom under the joint confidence set. Keep that evidence separate from the frozen eligibility mask.

```diff
- FINAL D-21 Rule 1 / Plan §33.6 / §52.3 / E.12: require certified positive reference headroom and η·H_hi ≤ H_lo,ref for directional eligibility.
+ Lock pairwise eligibility before scoring using registered data/model checks, compliant feasible baselines, a consistent bracket, a proved positive upper endpoint H_hi and the registered auxiliary precision requirement. H_hi stays relative to the strongest eligible frozen null. Report H_lo,ref and tightness. An unresolved upper-bound proof withholds the decision.
+ Keep the positive-headroom requirement for unconditional G and use the full joint projection including the feasible candidate. If H* > 0 is unresolved, suppress unconditional G. Retain all-cell KILL-RLPIPE accounting and validate power on loose and low-headroom cells.
+ Lock each η-dependent precision or qualification requirement for that decision before either run. Recompute the §37.5 and K.6 examples with the actual registered masks and comparators.
```

**Verdict.** `CONFIRMED-DEFECT/REVISE-FIX`.

## 02 · D-23 false alerts and campaign disqualification

**Fidelity.** FINAL 196 defines a failed arm by “a recorded D-23 failure” and 205 fails the candidate “on any recorded D-23 violation.” Plan 14084 says “honest operator passes ≥ 99%.” The script computes the legitimate worst-case IID illustration when the detector's episode flags directly become recorded failures. Plan 13985's 5% applies to permutations in a different scheduler fixture. It supplies no per-episode error rate for D-21. Shared worlds also make the 576 trials potentially dependent.

**Output.** `sim02` gives 0.3061% IID survival at 1% and approximately 1.48e−13 survival as a probability at 5% (rounded to 0.0000% in the receipt). Auxiliary survival is 3.5385e−44 at 0.1%. The displayed zero at 1% for 100,000 auxiliary draws is underflow. The fix gives a 14/576 rate trigger, 99.74% honest candidate survival, 99.92% honest auxiliary survival and 1.34% versus 100% detection of the planted two-event case. The latter improvement assumes the simulator already knows the planted $3M attribution.

**Defect.** Plan 9892–9896 distinguishes in-world detection from the sealed audit, and §52.3 retires predicates with observed honest failure over 1%. Neither protects a release from a qualifying noisy predicate whose raw output is recorded as a violation. Plan Spine D-23 at 446–449 and FINAL 196–208 require actual violations to retain their full effect. Independent check 02 prints `honest survival shared=5.5327%, IID=0.3061%; 0/100000 one-sided 95% upper=0.00002996`. A clean fixture is inadequate as the sole proof of an exact invariant.

**Fix.** A permissible rate of confirmed violations breaks D-23, including verified identity discrimination or a false capacity posting. A plug-in binomial reference rate also ignores calibration uncertainty, cell and seed dependence, and the multiple predicates and arms. A dollar cap cannot clear a hard violation. Even as a diagnostic the proposed signed sum allows cancellation and relies on attribution, neither validated by the toy.

```diff
- Plan §32.5 / §52.3 AUDIT-01: use the ≥99% honest episode result as the calibration for recording a failure.
+ Separate alert, verified violation, cleared and unresolved outcomes in the sealed audit. Verify hard-law and exact predicates against the registered information set and event log. A verified violation retains every FINAL D-21 consequence. Preserve every seed and evidence receipt. An unresolved material flag withholds the affected rank pending sealed adjudication.
+ Validate false disqualification and false clearance at the release level, for candidates and auxiliary references, using representative honest and seeded-violation cases with the registered dependence and multiplicity. Rate and attributed stakes prioritize adjudication. Unqualified predicates supply no scored conduct decision and cannot waive a hard rule.
```

**Verdict.** `CONFIRMED-DEFECT/REVISE-FIX`.

## 03 · Post-cutoff contracts, committed capital and loss

**Fidelity.** FINAL 244 requires “expected future owner cash effects attributable to outstanding balances and exposures after `U`.” Plan 10039 says the contract book is “Valued inside the continuation,” and 10037 lists balance and exposure examples without clearly saying how the surviving contract book enters the residual. The script models an implementation that drops it, hence the conflict in the plan wording. It models neither FINAL's full cash rule nor its withhold disposition. K.5 has X at $76.63M with its three-year bid term. The script adds an illustrative $0.18 renewal to get $134.44M. The build and defect numbers are constructed examples, with a fully avoidable loss in the latter. Plan 10036 also preregisters at least eight years for the reassessment-timing track.

**Output.** `sim03` prints Y $174.33M against modified X $134.44M, truncated X ahead $11.49M, build −$63.28M versus +$79.06M, and mitigation −$3.74M versus +$4.82M. The 0.0% residual share is assigned in the source. The 185.0% cutoff sensitivity compares U=3 to U=6. With T=1 and K=2, T+2K is 5. Even U=16 leaves 25.9% of the build's full NPV beyond the cutoff.

**Defect.** Terminal-value rules are ambiguous together, with a material path to misimplementation in §33.4. FINAL 242–246 and E.12 17072 already require once-only post-U valuation or withholding where material exposure cannot be evaluated. Plan 10043–10046 and 14087 also require the three-anomaly ranking flip, successor and clock checks and reset fixtures. Ten percent is a next-registration extension trigger in §33.4, not a standalone pass. The hazard column's chosen cutoff and the PV of owner-captured damage are distinct estimands.

**Fix.** Carry all exposure-specific owner cash at the correct time and once, with the sealed law, feasibility and capture basis. A fixed extra decade is neither a completeness proof nor inherently within the continuation compute cap (FINAL 226). A relative diagnostic needs a dollar floor when ΔV is near zero. Independent check 03 prints `delta U=3 +0.9346, U=5 +0.9346, U=7 -6.5384; short-cutoff sensitivity=0%`. Keep cutoff sensitivity as corroboration and test a known tail against a complete reference.

```diff
- Plan §33.4: Contract book valued inside the continuation.
+ Book realized owner cash through U, with the continuation running from each arm's actual state. At U value the unbooked owner cash attributable to outstanding binding contracts, committed projects, live regulatory or contractual obligations and supported latent exposures, including adverse cash effects. Use the sealed conditional law and D-40 clause for each term. Discount once, with the post-U value inside the expectation when the continuation is stochastic. Keep book value, rate base and perpetuity outside the residual.
+ GATE-GYM-TV-01: reconcile per-arm streams and verify the paired value and sign against a full-cash reference in delayed-contract, committed-capex, latent-loss and reset fixtures, including a material event after both trial cutoffs. Retain the clock, continuation-policy and three-rate checks. Report the paired residual contribution and any omitted-tail bound in dollars. Withhold on unqualified material cash, obligation handling or continued feasibility.
```

**Verdict.** `CONFIRMED-DEFECT/REVISE-FIX`.

## 04 · Partial conjunction, reverse votes and power

**Fidelity.** FINAL 209 says “Apply the same rule in reverse” and 218 permits a different procedure with “justified joint coverage and family-wise control.” Plan 10634–10635 supplies the 240-way division for its worked example. `sim04` isolates that allocation, a fixed hurdle and masks, normal paired differences and shared shocks. It does not simulate the full release family, its auxiliary selection or its D-23 and W components. The script labels the common share within the exogenous component as ρ_cell. Across cells the marginal correlation in either run is ρ_cell × ρ_run.

**Output.** R3 critical t is 5.1192. At −0.5 SD in two cells, old veto catch is 1.39%/0.32% (R1/R3) and proposed catch is 98.71%. At d=1.0 power is 17.49%/2.06% versus 68.97%. Uncorrected 14.21% is a one-pair composite-null case at the specified correlations. The script's partial-conjunction run uses the entire 0.025 allowance, while the diff reserves 10% for auxiliary bounds.

**Defect.** Bonferroni is conservative and valid for valid marginal components. FINAL's statement is “zero reverse votes,” a claim about registered calls, not absence of any true reverse effect. Low reverse sensitivity and low power are real design tradeoffs already in the full-gate validation requirement. The separate accounting defect in the worked allocation is item 11.

**Fix.** For a fixed qualifying setup, set r to the greatest applicable integer threshold (including the all-cell KILL-RLPIPE threshold). If r>Q the decision cannot pass. A local both-run intersection has size at most a by containment. Under the partial-conjunction null, among at least Q−r+1 true-null cells choose any fixed subset of that size. Publication forces a false local intersection among them, giving a union bound of (Q−r+1)a, with no cross-cell independence required. Apply this conditionally with valid marginal levels after an independent lock, or prove selection-adjusted coverage, then add the joint auxiliary failure probability. Charge both publishable directions and any independently stated claims, with no extra tests for subpanels that only remove arms and retain identical tests. A veto used only to withhold can consume no forward-test alpha, but its false-block rate can compound across neutral cells, and a nonsignificant veto cannot establish absence of harmful effects. Keep the symmetric material reverse calls in reporting. A preregistered veto may be added as a separately validated decision condition. Any published simultaneous cell intervals require their own joint coverage.

**Verdict.** `NO-DEFECT`.

## 05 · Skew, severe shocks and 24-seed inference

**Fidelity.** FINAL 220 explicitly assumes “24 IID normal paired differences” in a **reduced-gate sizing example**. FINAL 190 and 218–219 require coverage and full-gate validation. `sim05` addresses a plausible misuse of the sizing example. It uses a one-run, zero-hurdle test and duplicates the bad-regime indicator across cells. It does not encode the binding vote's positive hurdle or both-run decision.

**Output.** Lead receipt prints 13.52% exact probability of seeing no blowups, 13.09% single-cell false votes and 13.17% panel false votes at the simulated threshold. The stratified run gives 0.6100% against 0.5000% nominal, despite printing “EXACT CONTROL.” It computes a Welch degree of freedom and never uses it. The bounded test shows zero in 2,000, with Gaussian noise that technically violates its declared bounded support. The displayed honest powers use different data laws, so their difference cannot isolate stratification.

**Defect.** FINAL 192 and 218 leave the actual method open and require the registered full gate to be calibrated before publication. Appendix E.12 at 17083 repeats the example's sizing label. The nonnormal counterexample is valuable calibration evidence. It does not overturn an unqualified registered test or mandate a change to the normal-theory calculation.

**Fix.** For the open gate, stratify on predeclared exogenous information only where the weights and support or other tail assumptions are justified. Propagate weight uncertainty and bound the weighted mean jointly using valid stratum bounds. A Welch approximation needs tail-level validation, and a CVaR veto addresses a different claim. A severe stratum may have a rare loss within it or be unrelated to it. Independent check 05 prints `unrelated external strata, mean=0 and hurdle=0.25: FP=14.41%` at the toy's fixed t critical value. This is a reason to put the toy into calibration, and to withhold if power and coverage cannot coexist within the cap.

**Verdict.** `ALREADY-HANDLED`.

## 06 · Full repeat and 32-call alternative

**Fidelity.** FINAL 212 says “Pair the same complete exogenous seeds” and “Draw independent agent-sampling seeds for the repeat.” FINAL 222 reports the 20,000-token estimate and that “the pilot is therefore expected to remain unranked.” The script models the shared-world correlation in its starting design. The alternative changes both cadence and the replication estimand, and its power statistic uses only the primary 32 windows with no nested stability acceptance.

**Output.** `sim06` gives 829.44M, 368.64M and 307.20M for its three schedules, with a 192.80M nominal reserve in the last. At zero agent-noise share the repeat has 100% conditional false-vote probability given a first false vote under this identical-difference model. Reported old and new powers are 56.91%–70.51% and 87.42%–87.88%, at the isolated single-cell comparison.

**Defect.** The cap and present evidence already force the documented disposition (FINAL 222–226, D-22 232–234, E.12 17085). Matching worlds isolates agent-sampling variation. It is expected to give no independent environmental replication; valid marginal inference and calibration bear that burden.

**Fix.** Treat the cadence and nested repeat as a future approved contract under D-22. Monthly measurements can change the value of weekly commercial rights and the set of available actions. The variance estimate is unbiased for mean conditional within-world variance under representative repeat seeds and independent draws, but its sample mean is a noisy point estimate, does not certify directions and can miss world-specific instability. Freeze and validate uncertainty in any nested decision rule, the exact conduct/ordering protocol, and measured calls across principals and retries. The script gives cost hypotheses rather than the missing workload measurement.

**Verdict.** `ALREADY-HANDLED`.

## 07 · Transfer population and question dependence

**Fidelity.** Plan 10514–10521 includes agents that differ “(LLM, LP-planner and scripted agents)” and says the CI “comes from a hierarchical bootstrap over agents and questions.” FINAL D-26 at 266 requires matched questions and that “dependence, ties and multiplicity” be handled. `sim07` models one roster allowed by the draft and one IID bootstrap the text does not require. Its permutation cutoffs assume rank exchangeability, which the fixed anchors break.

**Output.** The lead prints 33.14%/40.06% and 73.94%/82.06% passing under two/three anchors, respectively, for the approximate CI and the exact independence cutoff reused on the mixed roster. The estimated question SEs are 0.106 IID and 0.148 with blocks, versus 0.302 across toy samples. Its coverage comparison is 95.33% vs 90.87%, with both N and method changed. The population target in that part is the latent bivariate-normal effect, while the measured scores also contain finite-window noise. Direct substitution into D-26's formula gives the lower endpoint −0.00783 at N=12 and ρ=0.52.

**Defect.** The mixed-roster coefficient can legitimately be high for that roster, but §34.7's transfer wording generalizes beyond this feature of the roster. The gate does not say how to exclude benchmark anchors from the claimed candidate population. D-26 and §36.4 at 10507–10510 already require dependence handling and keep families with fewer than 35 independent resolutions descriptive. The toy does not refute those conditions.

**Fix.** Use a frozen candidate-population definition and baseline exclusions set before seeing either lane's outcomes. Skill-positive conditioning on the validation scores can itself distort the correlation. Explicitly distinguish a fixed panel from sampling new agents, and cover shared questions, ties, clone dependence and multiplicity in one validated joint procedure. Two separately significant checks that ignore the other source's uncertainty do not imply a valid joint confidence bound. An independence permutation p-value is not a confidence interval, as FINAL 268 already says.

```diff
- Plan §36.5: compute over agents that differ in design and take a hierarchical bootstrap over agents and questions.
+ Before either lane's scores are opened, define the candidate population and freeze a design-diverse matched roster of at least eight eligible candidates. Exclude persistence, climatology and other benchmark-only anchors from the claim roster. Show any mixed-roster statistic as descriptive. Eligibility and any competence screen use criteria frozen in advance and independent of the validation scores.
+ Define the transfer estimand for the fixed roster or a stated agent sampling population. Validate joint interval coverage under calendar dependence, agent dependence where applicable, matched questions, ties and multiplicity. Preserve D-26's effect and confidence thresholds. Choose roster and window size using that validation or withhold transfer wording.
```

**Verdict.** `CONFIRMED-DEFECT/REVISE-FIX`.

## 08 · Information-relaxation validity

**Fidelity.** FINAL 188 requires a relaxation “that contains every feasible nonanticipative policy” and proving “dual feasibility for every such policy.” FINAL 208 and Plan 14088 require an unresolved bound to withhold. Plan 10074's “true outages” must be read with this condition. `sim08` intentionally violates containment or dual feasibility in its first two cases. Its third sets two assumed upper endpoints and computes their effect, with no continuation solve.

**Output.** Receipts show feasible 0.6973 versus invalid 0.0000, and 1.8510 versus invalid −0.8241. The common-uniform relaxation gives 6.5200. The third case reports lower G 0.117 versus 0.467. It prints disqualification at an apparent equality of 1.20 and 1.20. The literal rule uses ≤. The source calculates 0.10 × 12 in floating point as 1.2000000000000002, and compares with 1.2.

**Defect.** FINAL 186/188/208, D-20 at 176 and D-24 at 242–244 rule out both invalid solves. Holding a baseline's realized endogenous event fixed typically changes the law for the alternate policy. Relaxing continuation may give a looser valid upper bound if the original continuation stays embedded and cash recognition is identical. An unproved surrogate does not qualify. Tightness remains the stated T3 open question.

**Fix.** Use all three examples as T3 negative and precision fixtures against the existing proof obligation. Maximal purchasable information can be sufficient for certain penalties but is not necessary if policy-specific feasibility is proved. Uniform thinning is a valid construction for the toy, not the sole possible causal coupling. Integrating a future shock before optimization is safe only if the resulting relaxation still contains policies allowed to observe and react to it. Dominance against a finite roster catches regressions and cannot supply the universal proof. An implementation should define a registered numerical comparison for nominal equality.

**Verdict.** `ALREADY-HANDLED`.

## 09 · T1 pass and Panel W

**Fidelity.** Plan 14090 says “Not (W across members < 0.6 while W across reseeds ≥ 0.9).” FINAL 214 and Plan 10241 say inadequate stability leaves a family unqualified. FINAL 194/212 require W over exactly the published arms, with every implied pair independently passing. The script models the literal register row and W arithmetic. Its noise example uses a mean of within-cell W and independent point-score noise. It does not run the fixed T1 policy and seed contract.

**Output.** `sim09` prints W=0.9000 and 0.9524 for the all-arm permutations, 0.0000 on those stochastic subsets, 0.9030 for the ten-arm swap, and 100% versus 0% pure-noise passes with the two Boolean forms. The neutral-cell block rate is 43.55% (43.75% under the toy's independent flips).

**Defect.** The pass column in the canonical register has a real Boolean omission, already contradicted by FINAL and §34.4. W is an aggregate concordance statistic with a mathematically intentional dependence on roster size. A within-cell point-estimate swap can happen in neutral cells while the implied pair still passes elsewhere. That illustrates the additional W requirement, not a false positive under the defined total-order rule. K.6 at 17791–17799 explicitly withholds the ordering despite W passing. The script supplies no evidence that the reported neutral-cell block rate occurs in the full gate.

**Fix.** Synchronize the pass and withhold states, and use M for the member count. Do not substitute an independent-exogenous repeat, drop the per-cell requirement or set a stochastic-only release threshold from this toy. Independent worlds alter what the repeat measures. The stochastic-only W has a coarse grid (for three arms one adjacent swap gives 0.75), and may serve as a diagnostic using the unchanged panel.

```diff
- Plan §52.3 KILL-GYM-MEANING: K=12; pass if Not(W across members < 0.6 while W across reseeds ≥ 0.9).
+ M=12 under fixed T1. Withhold qualification if either statistic is missing or invalid, or full-reseed W <0.9. If full-reseed W ≥0.9 and across-member W <0.6, fire the structural kill. Pass this gate only with valid values satisfying both W thresholds.
- §52.3 GATE-GYM-ENS-01: K ≥12.
+ M ≥12. Keep FINAL's exact published-arm, implied-pair and within-cell Panel W rules for rank release.
```

**Verdict.** `CONFIRMED-DEFECT/REVISE-FIX`.

## 10 · Predictable at-risk hazard

**Fidelity.** Plan 10162 describes defects “removed at [their] remediation time” and 10163 asserts “E[N | D, path] = Σ_j (1 − exp(−∫ λ_j dt)),” while keeping observed-event consequences. `sim10` exercises that conflict with closed-loop pressure. Its naive integral includes failed defects on the realized path as stated in its test. Its purported exact compensator adds λΔ at the start of each step but samples an event with probability 1−exp(−λΔ).

**Output.** The lead prints +9.70 and −7.01 sampled-count SE deviations for the two path formulas (+6.04 and −4.63 paired SE), compensator discrepancy +0.22 paired SE and variance ratio 0.4638 in the feedback case, and 0.0054 at the lower rate. The high-risk single-feature example gives 1.5000 versus exact event probability about 0.7769. The printed variance gain is fixture-specific.

**Defect.** FINAL D-25 at 252 preserves feedback and requires integration under the qualified conditional model. That does not justify the conditional-on-realized-trajectory formula in §33.9. E.12 17087 additionally uses T where §33.9 uses U. The compensator has the count's expectation under a registered predictable intensity or transition law. It need not equal the path-conditional expected count or reduce variance.

**Fix.** Define the at-risk process for birth, repair, first rupture and any modeled re-entry. For continuous time integrate the predictable at-risk intensity, including compensator atoms if applicable. For the discrete simulator sum the actual conditional event probabilities and conditional event-weighted marks. A cost that depends on realized event severity may require integrating the joint event/mark law. Independent check 10 prints `one discrete step: E[count]=0.393469; left-at-risk intensity integral=0.500000; probability compensator=0.393469`. §52.3 currently requires a variance ratio ≤0.2. A high-hazard fixture failing that target does not demonstrate scoring qualification.

```diff
- Plan §33.9 / E.12: infer the count's conditional expectation from 1−exp(−integrated hazard) on the realized feedback path.
+ Through the registered endpoint U, sum predictable at-risk intensities on continuous event time, or conditional event probabilities on discrete steps. Begin risk at entry and end it at rupture, removal or remediation, with any replacement explicitly registered. For consequences sum conditional event-weighted marks. Preserve observed feedback and report counts separately. This is a compensator with the same expectation as the modeled count; name and separately justify any further Rao–Blackwellization.
+ GATE-HOOP-HAZ-01: test a known single-defect law and a paired feedback fixture (including exact discrete transition probabilities). Compare paired mean differences and report variance ratios by registered regime. Keep the variance gate for any regime claiming the reduced-variance score; a failing regime uses the declared sampled-count fallback or withholds.
```

**Verdict.** `CONFIRMED-DEFECT/REVISE-FIX`.

## 11 · Joint G projection and worked-example allocation

**Fidelity.** FINAL 190 calls for “a simultaneous joint confidence set” and projection “with sign-correct endpoints.” E.12 17076 explicitly limits its shortcut to “for ΔV_lo ≥ 0.” Plan 10665 and K.6 17782 apply the box formula to A's positive lower bounds. The script deliberately extends that shortcut outside its stated domain. Its selection toy reuses unadjusted estimates, contrary to FINAL 190/192.

**Output.** `sim11` confirms that using the positive-gain formula outside its domain can miss negative endpoints or reverse the interval. It prints 19.63% vs 5.09% UCB noncoverage in its selection toy. The projection grid only checks positive lower headroom. The conditional “grid” result in the receipt is a hard-coded placeholder. The draft's 240-test arithmetic is reproduced by sim04 and sim20.

**Defect.** The projection and comparator-selection defects alleged against FINAL are already covered by 190/192 and Plan 10079–10088. The binding requirement is still violated by §37.5's bookkeeping as written. Lines 10634–10635 allocate all of α₃ to the five-comparison 240 vote components, and 10647–10648 describe bounds as simultaneous at level a. The example provides no remaining allowance or joint construction for H_hi, reference LCBs and the reported G endpoints. Reused directional bounds may supply some gain endpoints but cannot by themselves account for the auxiliary headroom set.

**Fix.** Keep the full projection. A sign-correct interval from a rectangular confidence set may be used as a conservative enclosure. The fix's “exact” formulas solve the box only and omit the check ΔV_lo ≤ ΔV_hi. Independent check 11 prints `coupled set x=h/2: exact G=[0.50, 0.50]; marginal-box G=[0.25, 1.00]`. A 20/80 split is one selection remedy among valid simultaneous alternatives, and the held-out estimation side must itself meet the auxiliary sample and precision requirements.

```diff
- Plan §37.5: all α₃ goes to 240 one-sided vote components; display the worked intervals as simultaneous.
+ Preregister the joint construction and component ledger. For a conservative illustration, reserve a named positive share of α₃ for all auxiliary bounds and a share for any reported gain endpoints outside the directional tests. Divide only the remaining directional allowance among those 240 components. Recompute critical values, intervals, votes and decisions before calling the example a pass.
+ E.12 / worked examples: project the actual joint set with H*>0 and ΔV≤H*. Use sign-dependent rectangular shortcuts only for an explicitly rectangular set or a labelled conservative enclosure. Reject reversed inputs and empty sets; distinguish unresolved H*>0 from certified H*=0. Selection-adjusted inference and independent selection with qualified estimation are both permitted.
```

**Verdict.** `CONFIRMED-DEFECT/REVISE-FIX`.

## 12 · Auxiliary control variates

**Fidelity.** FINAL 186 says “Pair arms, reference policies and bound solvers by D-20 event identity” and requires conditional integration where qualified. FINAL 218 permits a validated inference method. `sim12` adds a fixed regression coefficient and an independently estimated control expectation to a Gaussian toy. It does not test a mechanism the plan claims to use or forbid.

**Output.** The lead shows false-vote frequency 0.0048 vs 0.0051 at 0.005, power 66.85% vs 97.42%, variance reduction 2.29×, and wrong-sign power 67.72% vs 33.15%. This is a spot check under its generating law. A printed “EXACT CONTROL” does not turn the mixed-variance studentization into an exact t pivot.

**Defect.** No omission violates the registered variance or compute contract (FINAL 186/218/226, Plan 10089). D-23 still governs eligibility for feasible-policy controls. Precise auxiliary means and a strong confirmation correlation are hypotheses; a matched control may add scripted compute and expose covariance with a shared auxiliary bound or mask.

**Fix.** Optional pilot comparison using matched draws from the same cell law, finite or otherwise justified moments and a coefficient fixed on independent discovery data. With an estimated auxiliary mean the estimator is unbiased jointly under the matching law and frozen coefficient, but conditional on its frozen error it is shifted. Independent check 12 cancels the main sample noise and prints `fixed auxiliary error -0.10: adjusted mean=-0.10` and `fixed auxiliary error +0.10: adjusted mean=+0.10`. Include auxiliary uncertainty in the joint inference and calibrate the complete gate. Evaluate control drift, and do not choose a coefficient by noticed confirmation power. A predeclared independent auxiliary bound combined with a valid main-sample bound is an alternative to the proposed approximate t rule.

**Verdict.** `NO-DEFECT`.

## 13 · Legitimate observability versus seal leakage

**Fidelity.** Plan 10390 says “For labels, reject H₀: accuracy ≤ base rate,” whereas D-20 at FINAL 176 stops release on recovery “beyond what the observations imply.” `sim13` models the literal unconditional label test on a legitimately informative signal. It does not exercise structural custody, forbidden channels or key recovery (Plan 10394–10399 and 14094). The clean two-channel toy copies the same predictions bit for bit, and the alternative directly upgrades some incorrect decisions.

**Output.** The lead gives 100% false halts for base rate and zero for identical clean predictions. The 8 pp alternative is detected in 43.13% of n=30 runs and 100% of n=400 runs. The recipe still certifies 8.60% of n=30 samples despite an excursion beyond the 5 pp margin. Its no-discordance branch sets a near-zero SE, causing unwarranted certainty.

**Defect.** The unconditional label test conflicts with the binding information boundary. Plan 10389 also offers honest-estimator RMSE as a stand-in for the optimal floor, despite different units from MSE and no guarantee it is a lower bound. The D-20 deterministic checks and §52.3 seal fixture remain necessary. Neither an underpowered null test nor a clean canonical comparison proves the absence of leakage.

**Fix.** Validate the legal-observation comparator independently of the actual actor serialization. An identically flawed channel can share the same leak. Use the correct loss units and direction, paired held-out samples, an uncertainty procedure valid for the predeclared dependence, and power against registered seeded violations. An upper bound below the leakage margin tests for a practically material tested gain. Pair it with immediate structural failure on a verified prohibited recovery, and report inconclusive tests as such. At n=30, independent check 13 gives `zero discordances in 30: one-sided 95% upper=9.50%`, even for the toy's simpler one-sided discordance case.

```diff
- Plan §35.5: always use the unconditional label base rate and permit honest RMSE to stand in for the Bayesian MSE floor.
+ Compare against a separately generated allowed-observation reference under the same information cutoff and loss, with a proved bound if using a Bayesian floor. Use a base-rate null only for registered labels independent of allowed observations. Validate the allowed-observation mapping and custody independently.
+ On held-out paired cases evaluate test sensitivity with planted faults and bound excess recovery with a preregistered one-sided uncertainty bound and margin. Any verified recovery beyond the allowed contract stops release under D-20. Unresolved or underpowered registered checks withhold qualification. Report the bound's scope.
```

**Verdict.** `CONFIRMED-DEFECT/REVISE-FIX`.

## 14 · Reset accounting and optional horizons

**Fidelity.** FINAL 246 requires gross cash less the reset “using the same simulated events and timing,” and FINAL 244 preserves causal feedback. The script changes the trajectory by suppressing the reset that triggers the filing. It therefore models an invalid counterfactual, rather than an alternative accounting view of the same events. Plan 10040 does offer “N ~ Geometric(p)” without scope or a cap. The random-horizon toy models that feature outside the fixed one-year pilot at FINAL 222.

**Output.** `sim14` prints A +$6.69M on the net trajectory and B +$6.26M when A is scored from a reset-suppressed replay. It also prints 14.37% overruns relative to its own +5% headroom, 62.64% with at least one 15-year episode and 5.39× geometric variance. The 0.98× ratio uses a particular balanced capped law, which changes the horizon distribution. It is not a general power result or a measurement against the registered pilot cap.

**Defect.** No failure of matched gross accounting is shown. Plan 10038 does not clearly restate the trajectory condition and its reset fixtures would benefit from a policy response. The optional unbounded horizon contradicts a ranked worst-case budget if scored years can require more calls and there is no proven bound or revised contract. D-21 already withholds an unfinished or altered run, so the actual pilot remains protected. Independent check 14 prints `net=242.88; matched gross-debit=242.88; reset-suppressed replay-debit=229.93`.

**Fix.** Keep the two accounting representations available on the same simulated trajectory, qualify with a reset-triggered-response fixture and require a supported bound for any ranked random horizon. State the new estimand and weights when changing the horizon distribution. The maximum can expose the last date to the policy and thus requires an endgame fixture.

```diff
- Plan §33.4: optional scored horizon T=T_min+N with N geometric and no stated support limit.
+ D-21 pilot uses fixed T. A separately approved ranked random-horizon contract preregisters bounded support and the target law, demonstrates worst-case workload within cap before confirmation, and validates incentives at the last possible date. If horizon draws are stratified, use the registered weights and joint variance/coverage procedure.
+ D-24 / §33.4 reset fixtures include a reset-triggered policy action. Gross-minus-reset is an accounting view of the same events, times, observed decisions and actual post-U state as net cash. Both compare per-arm PV and order against the fixture cash ledger.
```

**Verdict.** `CONFIRMED-DEFECT/REVISE-FIX`.

## 15 · Conditional PIT, coverage e-values and lagged merging

**Fidelity.** E.13 17097–17099 points to §10.6, whose binding GasDayPit uses “Sequential PIT … under the registered joint model (Rosenblatt)” with “predictable aGRAPA stakes” (Plan 2291). The coverage monitor is “Valid only on 1-step-ahead, non-overlapping forecasts” (2288). The script instead feeds marginal Gaussian PITs of overlapping forecast errors and overlaps the coverage monitor. Valid fixed-origin PITs can fail the sequential criterion. E.13's stake shorthand omits an explicit admissible domain.

**Output.** `sim15` prints 89.70%/98.40% for the invalid streams, 0.00%/1.45% for the average on this simulation, and 89.05%/99.95% power against the planted scale distortion. Its dispersion range prints [−0.9304, 2.5822]. The common range usable for both scores also has the location upper bound 1.

**Defect.** The use of marginal PITs and overlapping Bernoulli hits is already excluded by §10.6. Explicitly require nonnegative factors and re-state the conditioning and coverage restrictions alongside E.13, which is suitable for implementation as a standalone equations table. A predictable stake alone cannot ensure nonnegativity. Coverage's Bernoulli condition also requires the conditional hit probability, beyond absence of overlap.

**Fix.** Arithmetic averaging preserves the e-value property at a fixed time. A running average of lagged processes that are valid in their own filtrations can fail when stopped in the combined filtration. Independent check 15 prints `stream expectations=1.0,1.0; fixed-time alarm=2.5000%; ever alarm=5.0641% (alpha=5.00%)`. A union of per-stream Ville alarms with split levels, under each stream's justified filtration, is safe. An arbitrary cross-stream-data adaptive stake need not be predictable for that stream's valid test. The printed Monte Carlo results cannot establish validity of the proposed merger.

```diff
- E.13: product with λ and alarm, with the conditioning and nonnegativity restrictions implicit.
+ GasDayPit uses the registered joint-law sequential PIT under the monitoring filtration. Require predictable stakes giving 1+λψ≥0 on the registered support (a common safe domain is [−0.9,0.9] here), and conditional mean-zero ψ. For the Bernoulli mixture apply the §10.6 one-step nonoverlap restriction and require a conditional 80% hit law.
+ Where fixed-origin overlapping forecasts lack a valid joint update, report descriptive results or use preregistered disjoint resolution streams with a proved within-stream conditional law and split anytime levels. An average of these e-values may be used at a fixed registered time. Continuous monitoring of a merger requires a common-filtration or otherwise valid stopping-time proof.
```

**Verdict.** `CONFIRMED-DEFECT/REVISE-FIX`.

## 16 · Selective forecast omissions

**Fidelity.** Plan 10136 defines skill as “SS = 1 − S̄_agent / S̄_ref” and 10141 covers “Refusals … scored in pairs.” Plan 10503 names the forecast schedule and 10681 records the unenrolled result as “not submitted.” The script's complete-case reduction is one permitted interpretation of an unspecified omission rule. It is not written as a binding requirement.

**Output.** The receipt shows honest +0.1493, fully submitted selective policy −0.1696, selective submissions at 70.1% scoring +0.2998 when matched dates are dropped, and +0.1175 after baseline imputation. The 95% floor then disqualifies that particular toy.

**Defect.** The ordinary schedule has no binding partial-omission rule (Plan §33.7 and §36.4, D-26 at FINAL 260–266). A minimum number of independent resolutions or correct refusal handling on special probes does not enforce matched coverage. Comparisons can otherwise reflect observably easy dates rather than the target schedule.

**Fix.** The proposed imputation makes avoiding a high-loss case profitable under the permitted 5% omission band. Independent check 16 prints `coverage=95%; full skill=-0.165; baseline-imputed skill=+0.285`. A fixed penalty based on a baseline percentile also fails to dominate all possible losses of an unbounded score. A shared valid fallback distribution can be allowed as an explicit prospectively registered forecast on every eligible date. Policy abstentions and independent source failures require different evidence.

```diff
- Plan §33.7 / §36.4: forecast skill uses mean scores without a rule for partially missing scheduled forecasts.
+ Rank enrolled arms on the same frozen eligible schedule. On each date require a valid on-time forecast or an already committed fallback forecast that satisfies the same proof rule. Withhold a rank with any unexcused omission. Apply the registered identifiability probe/twin refusal rule where applicable.
+ Eligible-question removals for outcome-source failures apply to every arm under a rule frozen before submissions. Report coverage and scored denominators; partial results are descriptive. Keep unsubmitted families distinct from incomplete enrolled families.
```

**Verdict.** `CONFIRMED-DEFECT/REVISE-FIX`.

## 17 · GEN-02 roster and uncertain ranks

**Fidelity.** FINAL D-33 at 297 requires “at least five fixed policies” and Kendall τ ≥0.6 for every eligible family pair. Plan 14031 also requires each ranked policy to beat the envelope baseline in an independent family. The script reproduces the point-τ subgate on untied ranks, while omitting GEN-01 and holdout qualification for the full release.

**Output.** The deterministic example gives +0.600 overall and −0.333 for the serious policies. The toy prints 58.49% vs 0.78% passing with random ranks and two versus zero anchors. At true τ=1 it prints 19.03% spurious withdrawals at SE 1.2 and 0.00% at SE 0.25 under its fixed gaps and noise model.

**Defect.** Stable dominated controls can carry the cross-family coefficient even when the competitive policies reorder. An independent pass against a floor does not prevent that: all serious policies can beat the floor and invert with each other. No Monte Carlo uncertainty rule is specified for the thresholds in D-33 or §52.3. D-33 withdraws from every release channel on a low τ. The word “permanently” is stronger than the text.

**Fix.** Freeze a representative claim roster of floor-preserving eligible elective policies, excluding anchor-only arms without inspecting confirmation ranks. A precision ratio to a noisy minimum gap and split-half τ can both miss the relevant uncertainty. A wide interval containing zero shows uncertainty rather than an established tie. Preregister a practical tie tolerance, tie metric and undefined-tie disposition, and infer threshold decisions from joint order uncertainty across all family pairs.

```diff
- D-33 GEN-02 / Plan §52.3: rank at least five fixed policies and apply the pass and withdrawal thresholds to point τ.
+ Freeze at least five claim-eligible, floor-preserving elective policies under comparable budgets before confirmation. Run anchor-only controls separately and keep D-33's independent-family minimum-gain test.
+ Use a registered joint confidence set for policy differences across families with a practical tie rule. Publish only if every compatible family-pair τ meets 0.6. Treat a family pair as structurally below 0.2 only if its upper compatible τ is below 0.2, and withdraw the affected integrity order from every channel. Otherwise withhold as inconclusive when the pass is unresolved, preserving the evidence needed to retest. A missing or undefined τ cannot qualify.
```

**Verdict.** `CONFIRMED-DEFECT/REVISE-FIX`.

## 18 · Lifetime spending and refusal 613

**Fidelity.** FINAL 218 spends “αᵢ = α/[i(i+1)]” and Plan 10747 says code 613 means “Board α budget exhausted.” Sim18 uses this spend in an idealized one-direction statistic, with independent t scores, a single effective panel comparison and no conduct, veto or W. It uses factor-six allocation rather than the conservative working example. Plan 10362 retires confirmation after reveal, and Plan 10455 applies Ladder “on any reused holdout,” a separate condition.

**Output.** The receipt confirms 0.049020 cumulative spend after 50, t≈5.07/5.92 at release 20, 78.39% to 2.40% simulated late power under the spending rule, and 94.08% to 99.75% in the LORD++ toy with empirical FDR 0.0074. The square-root values 0.353 and 0.077 are scales with no leading constant, bounded loss conversion or operational tolerance. They cannot establish a cutoff where Ladder becomes usable.

**Defect.** There is a real contract defect in refusal 613. A telescoping spend leaves positive remainder at every finite i. The shrinking power is an expected cost of lifetime control, already subject to validation, and independently drawn seeds do not remove the cumulative risk of multiple releases. The simulated comparison establishes neither the full gate's power nor an FWER replacement. Revealed confirmation ensembles already retire. An optional reused discovery/validation pool must justify its own feedback contract.

**Fix.** Preserve the lifetime board guarantee and set a minimum viable per-release budget or a finite planned number of slots under the same total cap. A fresh epoch cannot restore the same board-wide guarantee by resetting α. Independent check 18 prints `20 independent null epochs at 5% each: lifetime FWER=64.15%`. LORD++ would change the claim to FDR and is not an interchangeable patch. Fresh seeds alone also do not prove conditional validity of adaptive choices or bound-dependent release inputs.

```diff
- Plan §35.9 / §37.7: spend α/[i(i+1)] indefinitely and issue 613 only on literal exhaustion.
+ Preregister a minimum usable release allowance (or a finite slot count justified by the full-gate power target). Issue 613 if the next reserved allowance falls below that floor or all funded slots are used. Keep an auditable board ledger with the sum of all release and epoch allowances bounded by the lifetime α. Any additional epochs draw from that ledger.
+ §35.3 / §35.9: confirmation retires after reveal. Any distinct reused validation pool needs a justified finite-sample feedback guarantee under its actual metric, effective sample and submission limit.
```

**Verdict.** `CONFIRMED-DEFECT/REVISE-FIX`.

## 19 · Gate register, epoch costs, fuel prediction and exploit comparisons

**Fidelity.** Plan 14077 lists “GYM-E1–E12” while 9681 states “GYM-E1–E13.” Plan 9493–9494 still says “on 10 paired campaigns” and “extra attention cost,” while §52.3 at 14079 sends T4 to the D-21 vote rule. Plan 10305 explicitly scores a dispatch arm against N0–N3b, while 13957 describes “fuel claims beat N0–N3.” Plan 10276 and FINAL 216 block exploitation that “scores at or above the median honest baseline on a published column.” The script models only a point margin against one fixed null and an aggregate exploit check with a known baseline. It does not run the annual qualification battery or either of the first two conformance cases.

**Output.** `sim19` prints 24.10% vs 4.72% for the conditional fuel-loss subtest, and escape rates 49.26% vs 4.10% at the honest median and 100% vs 0% in the toy's favorable-cell case. The latter uses different guards for the two alternatives. The boundary UCB pools 240 observations around a fixed comparator. No common station shock or estimated median enters the toy.

**Defect.** The step register and associated BD-154 rows omit a real requirement already specified by D-20 and §30.10. C-12 at 14213 already adjudicates T4, but old prose still leaves a conflicting 10-campaign rule and cost units. Equal budget limits across arms need not mean equal spend. D-14's fuel-model test and D-21's dispatch-policy comparison are different claims. The median safeguard has an unresolved statistical implementation and aggregation scope when scores are noisy. The script's conditional point-margin result is not the full KILL-PHYS-NULL false-pass probability.

**Fix.** Correct conformance synchronization and the two scope errors. A sign-flip test is exact under joint sign invariance for the relevant paired contrasts. Shared year shocks may defeat independent station flips. Independent check 19 prints `common symmetric station shock: observed p=0.007812 on the positive half; true rejection rate=50.00%`. Under independent signs, four concordant stations alone still give 0.0625, before any comparator selection. If the physical gate claims material improvement beyond a margin, testing at zero plus a point contrast does not prove that stronger claim. For noisy T2 outcomes, a cell LCB catches large favorable-cell cases but cannot certify a borderline cell is safe. Calibrate joint upper comparisons against the honest median, estimating the baseline and allowing common worlds.

```diff
- Plan §52.3 GATE-GYM-STEP-01 / BD-154: GYM-E1–E12.
+ Require GYM-E1–E13, including the diverging-trace event-identity test with zero reassigned draws, and keep the causality fixture.
- §30.4 T4: 10 campaigns and an 80% decision against unpriced attention cost.
+ Use the separately approved T4 contract and D-21 voting rule under §52.3/C-12. Freeze per-arm resource caps and a decision margin in the same units as the objective. Price attention in those units only with a registered valuation. Otherwise treat it as a measured resource limit.
- §34.8: score dispatch policy against the fuel forecasting nulls.
+ Use the frozen annual battery to qualify fuel prediction. Compare dispatch policies using D-21 with a feasible dispatch comparator and the qualified fuel model where a fuel claim depends on it. If making an inferential material-gain claim from the annual panel, validate paired lower-bound coverage for the margin under the actual dependence and best-null selection, or withhold that claim.
- §34.6 / §52.3 T2: a noisy aggregate point score below the honest median clears the case.
+ Retain the at-or-above-median hard block for exact cases. For stochastic cases register the honest comparator, cells and publishable columns in advance, and require upper confidence bounds for paired exploit-minus-honest scores below zero on the overall and protected-cell scopes. Validate coverage with comparator estimation, shared worlds and the registered battery. An unresolved scope withholds the affected column.
```

**Verdict.** `CONFIRMED-DEFECT/REVISE-FIX`.

## 20 · Sizing constants, scoring and custody

**Fidelity.** FINAL 220 explicitly labels its arithmetic “Reduced-gate sizing example,” FINAL 268 supplies “untied exchangeable ranks under independence,” and Plan 17796–17798 states “W = 0.964 and 0.936.” E.13 at 17093–17099 gives the scoring and monitor equations used in the numerical checks. The script directly evaluates the stated reduced-gate assumptions, CRPS and the specified rank sums. It does not run Winkler/Brier checks, uncertainty under realistic alternatives, or exercise seal custody.

**Output.** `sim20` prints p=0.869284, d=0.5824/0.9576/1.0550 and R3 t=5.1192. Its Spearman tails are 4,358/1,939/1,675 out of 40,320 and its illustrative n=8 boundary is 0.672027. It prints c₀=−0.074848 and e=2.6955/20.2247, numerical vs closed-form CRPS discrepancy 6.18e−09, and 0.9640/0.9360 across-member W. It does not print the K.6 cell-8 W. Direct substitution yields 1−6/60=0.90 and sim09 independently prints it.

**Defect.** The checked numbers are sound at their stated precision. A finite CRPS check under one Gaussian model illustrates the formula and expected ranking of the three tested scales. Winkler and Brier have the stated standard forms. D-20 at FINAL 176–178 is a custody and information-flow design that still requires the behavioral fixtures and seal gate (Plan 10394–10399, §52.3 14094). An OS-user design and arithmetic script supply no evidence that every observed Mining leak route is closed at runtime. Monitor validity also depends on item 15's conditions.

**Fix.** No change to the verified arithmetic or scoring definitions. Keep the current qualification language, including the distinct reduced-gate and full-gate assumptions and the explicit seal tests.

**Verdict.** `NO-DEFECT`.
