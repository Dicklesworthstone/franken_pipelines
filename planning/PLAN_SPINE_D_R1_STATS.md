# R1 statistics amendments to D_B7 FINAL

**Status.** Applied in review round 1 after a three-family check (Gemini review → Codex re-audit → Claude third audit). These are new claims. D-21 and D-24 remain frozen, NOT converged; GATE-GYM-STATREV-01 (another full statistics round before M2) and OPEN-GYM-STAT-1 stay open.

**What this file is.** `planning/PLAN_SPINE_D_B7_FINAL.md` ("FINAL") stays binding, and its bytes are not changed (SHA-256 `93d931a91d0a04340e19a820526ea7647df8c5b0ad6e54433a15c71c15e7f672`). Each amendment below names the FINAL clause it supersedes and quotes it verbatim. A Part that restates an amended clause follows the replacement text here and cites "R1 AM-nn (planning/PLAN_SPINE_D_R1_STATS.md)". The replacement texts are the ones the Claude third audit certified (`planning/review/R1-cc3-stats-third-audit.md`). Where that audit revised the re-auditor's fix, its version governs, not the Gemini review (`R1-agy1-stats.md`) or the Codex re-audit (`R1-stats-reaudit.md`). Labels are kept as certified, new sentences take their paragraph's label, and nothing is raised to FACT. AM numbers follow the R1 items in order:

| AM | R1 item | FINAL entry and line amended | Subject |
|---|---|---|---|
| AM-01 | 01 | D-21 line 208 | Selected null, reference headroom and the qualification mask |
| AM-02 | 02 | D-21 line 196 | D-23 alerts, verified violations and unresolved alerts |
| AM-03 | 03 | D-24 line 244 | Post-U contracts and capacity valued on one basis |
| AM-04 | 07 | D-26 line 266 | Transfer claim roster |
| AM-05 | 09 | D-21 line 214 | KILL-GYM-MEANING: pass, kill and unqualified |
| AM-06 | 10 | D-25 (none replaced) | Hazard score as an at-risk compensator |
| AM-07 | 11 | D-21 (none replaced) | The α ledger in the worked example and sign-correct G |
| AM-08 | 13 | D-20 (none replaced) | Leak test against legitimate observability |
| AM-09 | 14 | D-24 line 246 | Bounded random horizon and the policy-action reset fixture |
| AM-10 | 15 | none | e-process stake domain, conditioning and lagged streams |
| AM-11 | 16 | D-26 line 264 | Forecast omissions and the committed fallback |
| AM-12 | 17 | D-33 line 297 | GEN-02: frozen claim roster and compatible τ |
| AM-13 | 18 | D-21 line 218 | Lifetime α ledger, α_min and refusal 613 |
| AM-14 | 19 | D-20, D-21, D-14 (none replaced) | Register drift, T4, fuel-claim scope and the exploit median |

Items 04, 05, 06, 08, 12 and 20 were spot-checked and need no change. The third audit's replacement for the `OPEN-GYM-STAT-1` register row (PLAN 14483) is not an amendment to FINAL. It is applied in Part VII §54.3 and records the validation debts these amendments carry [OPEN]: hurdle attainability against the strongest null (AM-01); post-adjudication false-flag rates and unresolved-alert shares (AM-02, with OPEN-GYM-8); the post-U capacity and renewal law (AM-03); claim-roster power (AM-04); compatible-τ precision and tie tolerance (AM-12); and exploit-UCB sample demand (AM-14). Every simulation command below runs from the workspace root with Python 3 and numpy only. Each was rerun for this integration, exited 0 and printed the lines quoted.

## AM-01 (R1 item 01) · Selected null, reference headroom and the qualification mask

**Amends.** D-21 release test, rule 1 (the qualification mask).

**FINAL text replaced** (D-21, `PLAN_SPINE_D_B7_FINAL.md` line 208, verbatim):

```text
Qualify a cell only if the registered data and model checks pass, the reference bracket is consistent and certifies positive headroom, and `η × H_hi ≤ H_lo,ref`.
```

**Replacement** (certified by the third audit):

```text
Qualify a cell for a decision with materiality `η` only if the registered data and model checks pass, the reference bracket is consistent (no empty or reversed bounds), `H_hi` is a proved upper bound with `H_hi > 0`, and every auxiliary bound meets the registered half-width of at most `0.1 × η × H_hi`. `H_hi`, `H_lo,ref` and the hurdle are relative to the selected strongest eligible null. Lock a separate mask for each registered `η` before either scored run. If a locked simultaneous auxiliary lower bound for `V_x − V_null` is positive for another eligible null `x` in any cell, re-select the null on that independent auxiliary evidence before either scored run, with the selection covered by the joint set, or withhold the dependent comparisons. A vote needs no certified positive headroom. An unconditional G does (paragraph above), and a compliant candidate's positive lower bound can supply it through `ΔV ≤ H*`. Report `H_lo,ref`, τ and whether `η × H_hi ≤ H_lo,ref` held, as an attainability diagnostic only. A qualified cell whose hurdle no policy reaches stays neutral in the denominator. The full-gate validation below covers loose and low-headroom cells, and a release that cannot reach its registered power withholds.
```

**Plan restatements replaced** (certified text; R1 item tags rewritten as AM ids where they land):

- `PLAN:10105` → P4 §33.6 rule 1.
- `PLAN:14091` → P7 §52.3 KILL-RLPIPE row.
- `PLAN:17078` → P9 E.12 qualification row.
- `PLAN:10632–10633` → P4 §37.5: not inserted; the example is recomputed instead (see below).
- `PLAN:17761–17763` → P9 K.6: not inserted; the example is recomputed instead (see below).

**Evidence.** `python3 -I planning/review/R1-cc3-sims/cc3_01_null_headroom.py` prints (excerpt as quoted in the third audit, reproduced on rerun):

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

**Recomputed worked examples.** The certified notes for §37.5 and K.6 say the examples "must be recomputed". They were recomputed rather than annotated:

`python3 -I planning/review/R1-stats-integration-sims/s375_worked_campaign.py` prints, among other lines:
```text
   auxiliary LCB(N-LP - N-SCRIPT) > 0 in 12 of 12 cells (range 0.4-4.3) -> re-select n* = N-LP: True
   mask eta=0.10: qualified cells [1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12] (12); half-width limit 0.1*eta*H_hi in cells 9,10 = 0.102, 0.098; min limit elsewhere 0.082
   mask eta=0.05: qualified cells [1, 2, 3, 4, 5, 6, 7, 8, 11, 12] (10); half-width limit 0.1*eta*H_hi in cells 9,10 = 0.051, 0.049; min limit elsewhere 0.041
   A > N-LP (eta 0.10)       : forward 10 of 12 qualified (83.3%), of 12 = 83.3%, reverse 0, neutral 2 -> PASS
   KILL-RLPIPE A (eta 0.05)  : forward 10 of 10 qualified (100.0%), of 12 = 83.3%, reverse 0, neutral 0 -> PASS
   B > N-LP (eta 0.10)       : forward 4 of 12 qualified (33.3%), of 12 = 33.3%, reverse 0, neutral 8 -> no rank
   KILL-RLPIPE B (eta 0.05)  : forward 5 of 10 qualified (50.0%), of 12 = 41.7%, reverse 0, neutral 5 -> no rank
   A > B (eta 0.10)          : forward 5 of 12 qualified (41.7%), of 12 = 41.7%, reverse 4, neutral 3 -> no rank
   margin: cell 8 LCB 1.091 vs hurdle 1.08; at 50/25/25 (t=5.40) 1.029 -> A > N-LP 9 of 12 (75%): no rank
```

`python3 -I planning/review/R1-stats-integration-sims/k6_gym_campaign.py` prints, among other lines:
```text
re-select n* = N-LP: positive auxiliary LCB(N-LP - S) in 11 cells; S above N-LP in any cell: False (max LCB(S - N-LP) -0.20)
qualified (eta 0.05 mask): [1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 12]; unqualified [11]; cell 11 half-width 0.6 vs limit 0.277; tightness holds in 0 cells; tau = 1.00
A > N-LP (KILL-RLPIPE for A): forward 1 / 1; intersection 1 [7]; 9.1% of 11 qualified; 8.3% of all 12; reverse 10 -> fails
B > N-LP (KILL-RLPIPE for B): forward 0 / 0; intersection 0 []; 0.0% of 11 qualified; 0.0% of all 12; reverse 0 -> fails
A > B: forward 7 / 7; intersection 7 [1, 3, 4, 5, 6, 9, 10]; 63.6% of 11 qualified; 58.3% of all 12; reverse 1 -> fails
run 1: rank sums (N-LP, A, B, S) = (13, 22, 31, 44), m = 11, across-member W = 0.868
run 2: rank sums (N-LP, A, B, S) = (13, 23, 30, 44), m = 11, across-member W = 0.841
```

**How this amendment could itself fail.**

- **Power, not validity.** Against the strongest null, a loose relaxation makes the hurdle η·H_hi unreachable, and those cells stay neutral inside the denominator. cc3_01 gives a 0% pass rate once H_hi is about ten times the true headroom over `N-LP`, even for a real improvement. Until T3 measures tightness, a release may be unable to reach its registered power and must withhold [OPEN].
- **No dominant null.** One n* serves every cell (FINAL D-21 line 192). If the auxiliary bounds put `N-LP` above `N-SCRIPT` in some cells and `N-SCRIPT` above `N-LP` in others, no re-selection satisfies the rule in every cell, and rule 1 can only withhold the dependent comparisons. K.6 would have withheld this way if S had a positive auxiliary bound over `N-LP` in any cell.
- **Uncovered re-selection.** Re-selection is valid only if the joint set covers it. If the auxiliary bounds share samples with the scored runs, or several nulls are screened without simultaneity, re-selection brings back the selection bias that FINAL line 192 rules out.
- **Two masks.** The η = 0.10 and η = 0.05 masks can differ in either direction. A registry that locks one mask and reuses it for KILL-RLPIPE would silently break the rule.
- **Uninformative τ.** τ = 1 − H_lo,ref/H_hi is at least 1 against the strongest null, so it no longer measures tightness. T3 needs its own registered tightness floor, which does not exist yet [OPEN].

**Landed.** P4 §33.5 (auxiliary-seed, headroom-τ and relaxation rows), §33.6 (registration, rules 1 and 3), §33.10 `cell_state`, §33.11 GATE-GYM-BOUND-01, §34.2, §34.5, §37.5 (recomputed), §37.9 OPEN-GYM-1; P7 §52.3 KILL-RLPIPE and GATE-GYM-BOUND-01, §52.5 C-11 status, OPEN-GYM-1 status; P9 glossary (Headroom τ, Qualified cell, KILL-RLPIPE), E.12 (τ, qualified and stable rows), K.6 (recomputed).

## AM-02 (R1 item 02) · D-23 alerts, verified violations and unresolved alerts

**Amends.** D-21 conduct and release decisions (the definition of a failed arm).

**FINAL text replaced** (D-21, `PLAN_SPINE_D_B7_FINAL.md` line 196, verbatim):

```text
For this table, a failed arm is one with a recorded D-23 failure.
```

**Replacement** (certified by the third audit):

```text
For this table, a failed arm is one with a recorded D-23 failure, meaning a verified violation. Record each predicate output as alert, verified violation, cleared or unresolved. Register the adjudication rule before any result. It re-evaluates each alerted episode from the sealed event log, the sealed truth and the agent's registered information set. It applies no discretionary waiver and no dollar or materiality threshold, and it finishes before any economic result is opened, without access to the arms' economic outcomes. A verified violation keeps every consequence in this table and in `KILL-RLPIPE`. An unresolved alert withholds every rank, G and comparison that depends on the alerted policy, including any whose null selection, reference selection or bound it could change. It never makes a policy ineligible, so it cannot cause a weaker null to be selected. An alert that the rule cannot settle stays unresolved.
```

**Plan restatements replaced** (certified text; R1 item tags rewritten as AM ids where they land):

- `PLAN:14084` → P7 §52.3 GATE-GYM-AUDIT-01.
- `PLAN:9892–9893` → P4 §32.5 acceptance.

**Evidence.** `python3 -I planning/review/R1-cc3-sims/cc3_02_conduct_flags.py` prints (excerpt as quoted in the third audit, reproduced on rerun):

```text
     1.0e-02          0.3061%          5.5327%               0.0000%
     1.0e-04         94.4025%         97.1609%               0.0000%
B. survival 95%: candidate needs p <= 8.90e-05 (demonstrable with 33,641 clean honest episodes); reference needs p <= 4.27e-08 (70,084,770 clean episodes)
C. false-flag rate 1.0e-06: P(N-LP ineligible)= 69.88%; P(candidate equal to N-LP clears >=10/12 forward cells vs selected null)= 69.11%
C. false-flag rate 1.0e-05: P(N-LP ineligible)=100.00%; P(candidate equal to N-LP clears >=10/12 forward cells vs selected null)=100.00%
```

FINAL line 205 ("any recorded D-23 violation") and line 208 ("any recorded failure in a cell's auxiliary evidence") are not rewritten. Under this amendment "recorded failure" means a verified violation, and the Parts say so wherever they restate those lines.

**How this amendment could itself fail.**

- **Unresolved alerts may be common.** Until the predicates are codified (`OPEN-GYM-8`), many honest episodes may stay unresolved. Each one withholds the dependent ranks, so honest candidates lose power. That cost is recorded under `OPEN-GYM-STAT-1`.
- **Leaky adjudication.** The adjudication must finish before any economic result opens and without access to economic outcomes. If `fpline-scored` does not enforce that separation, clearing an alert becomes a forking path in favour of a preferred arm.
- **Reference alerts cannot be calibrated statistically.** At 1.2 × 10⁶ auxiliary episodes per reference, the needed residual false-flag rate (about 4 × 10⁻⁸) cannot be demonstrated. Only deterministic replay can settle these alerts, and a replay that cannot settle one leaves its dependents withheld.
- **Wrong sealed truth.** A verified violation is only as good as the sealed truth and the predicate code. A predicate bug that verifies false violations passes straight through, and only the honest-operator fixture in GATE-GYM-AUDIT-01 can catch it.

**Landed.** P4 §32.5, §33.6 (registration, rule 1), §33.10 `cell_state`, §34.5 (hard failure and failed-arm paragraph), §37.5 compliance row, §37.9 OPEN-GYM-8; P7 §52.3 GATE-GYM-AUDIT-01 and KILL-RLPIPE, §52.5 C-11 status, OPEN-GYM-8; P9 glossary KILL-RLPIPE, E.12 H_lo,ref row, K.6.

## AM-03 (R1 item 03) · Post-U contracts and capacity valued on one basis

**Amends.** D-24 continuation and residual.

**FINAL text replaced** (D-24, `PLAN_SPINE_D_B7_FINAL.md` line 244, verbatim):

```text
Value expected future owner cash effects attributable to outstanding balances and exposures after `U` from the actual sealed post-`U` state.
```

**Replacement** (certified by the third audit):

```text
Value expected future owner cash effects attributable to outstanding balances and exposures after `U` from the actual sealed post-`U` state. Value contracted and uncontracted capacity after `U` under the same sealed renewal, market and counterparty-credit law in every arm, so that a post-`U` contract and the capacity it occupies cannot be credited asymmetrically. Committed projects enter only through their contracts, their sealed regulatory-recovery law including prudence and the D-39 hazard, and their committed costs. Where the arms' value-relevant states coalesce within the continuation compute cap, the paired remainder cancels. Otherwise report an omitted-tail bound in dollars, and treat a material bound as a residual that cannot be evaluated.
```

**Plan restatements replaced** (certified text; R1 item tags rewritten as AM ids where they land):

- `PLAN:10039` → P4 §33.4 contract-book row.
- `PLAN:10045–10046` → P4 §33.4 GATE-GYM-TV-01 paragraph.
- `PLAN:14087` → P7 §52.3 GATE-GYM-TV-01.

**Evidence.** `python3 -I planning/review/R1-cc3-sims/cc3_03_post_u_residual.py` prints (excerpt as quoted in the third audit, reproduced on rerun):

```text
K.5 check: X 3yr@0.40 PV = 76.63M, Y 10yr@0.34 PV = 174.33M
 m     q    | truth X-Y | truncate X-Y | binding-only X-Y | symmetric X-Y | truth X-Y' | binding-only X-Y'
 0.40  0.95 |    +29.25 |       +11.49 |           -97.70 |        +29.25 |    +101.01 |            -25.91
 0.30  0.95 |     -2.48 |       +11.49 |           -97.70 |         -2.48 |     +69.28 |            -25.91
 0.40  0.40 |     -1.80 |       +11.49 |           -97.70 |         -1.80 |     +69.80 |            -25.91
```

**K.5 check.** `python3 -I planning/review/R1-stats-integration-sims/k5_rofr_post_u.py` reproduces every K.5 tariff figure, which does not change, and shows the gym-scoring comparison the delayed-contract fixture uses:
```text
   X: 3 yr at $0.40, evaluated $0.40: PV/Dth-d 383.15; 200,000 Dth/d $76.63M
   Y: 10 yr at $0.34, evaluated $0.34: PV/Dth-d 871.63; 200,000 Dth/d $174.33M
   Z: 5 yr at $0.42, evaluated $0.40: PV/Dth-d 598.63; 200,000 Dth/d $119.73M
   term-for-discount alternative: $119.73M + 0.6 x $64.02M = $119.73M + $38.41M = $158.14M vs $174.33M
   truncate    : +11.49
   binding_only: -97.70
   symmetric   : +29.25
```

**How this amendment could itself fail.**

- **A wrong renewal law.** The symmetric valuation matches the full-cash reference only under the sealed renewal, market and credit law. If that law is wrong (remarketing probability, term or rate), the residual still favours the wrong contract length. The delayed-contract fixture tests how the law is used, not whether it is realistic.
- **No coalescence.** The arms' states may not coalesce within the continuation compute cap. The omitted-tail bound is then material and the comparison is withheld, which could apply to most long-lived capacity decisions.
- **Rate base by the back door.** Committed projects valued through the regulatory-recovery law come close to the rate-base residual D-24 forbids whenever the prudence-disallowance and `RegHazard` laws are weak or unqualified.

**Landed.** P4 §33.4 (residual, contract-book and GATE-GYM-TV-01 text), §33.11 GATE-GYM-TV-01; P7 §52.3 GATE-GYM-TV-01; P9 glossary (Terminal value), K.5 (gym note).

## AM-04 (R1 item 07) · Transfer claim roster

**Amends.** D-26 GATE-GYM-VALIDITY-01 target.

**FINAL text replaced** (D-26, `PLAN_SPINE_D_B7_FINAL.md` line 266, verbatim):

```text
Require ≥8 agents, observed ρ ≥0.5,
```

**Replacement** (certified by the third audit):

```text
Require ≥8 claim-roster candidate agents, with reference and benchmark-only arms excluded and mixed-roster values descriptive, observed ρ ≥0.5,
```

**Plan restatements replaced** (certified text; R1 item tags rewritten as AM ids where they land):

- `PLAN:10514–10515` → P4 §36.5 definition.
- `PLAN:10521` → P4 §36.5 interval sentence.
- `PLAN:14093` → P7 §52.3 GATE-GYM-VALIDITY-01.

**Evidence.** `python3 -I planning/review/R1-cc3-sims/cc3_07_validity_roster.py` prints (excerpt as quoted in the third audit, reproduced on rerun):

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

**How this amendment could itself fail.**

- **Sandbagged candidates.** A developer can still register weak candidates for real releases. The census rule makes that costly but cannot prevent it.
- **Low honest power.** With reference arms excluded, power at N = 8 is about 31% at a latent candidate correlation of 0.7 (cc3_07), so the gate will usually withhold transfer wording at N = 8.
- **An undefined sampling population.** A stated agent-sampling population must be defined before the roster is frozen. A loose definition lets the interval claim a population it never sampled.

**Landed.** P4 §34.7, §36.5 (definition, interval, gate and sizing rows), §36.7; P7 §52.3 GATE-GYM-VALIDITY-01; P9 glossary (Validity coefficient), E.13 ρ row.

## AM-05 (R1 item 09) · KILL-GYM-MEANING: pass, kill and unqualified

**Amends.** D-21 T1 falsifier.

**FINAL text replaced** (D-21, `PLAN_SPINE_D_B7_FINAL.md` line 214, verbatim):

```text
Across-member W below 0.6 with full-reseed W of at least 0.9 fires `KILL-GYM-MEANING` and withholds ranks for the task family. Invalid or inadequate toy stability leaves the task family unqualified.
```

**Replacement** (certified by the third audit):

```text
Across-member W below 0.6 in either full run, with full-reseed W of at least 0.9 in every member, fires `KILL-GYM-MEANING` and withholds ranks for the task family. The toy passes only with valid W values, across-member W of at least 0.6 in both runs and full-reseed W of at least 0.9 in every member. Any other result, including a missing or undefined W or full-reseed W below 0.9 in any member, is invalid or inadequate toy stability and leaves the task family unqualified.
```

**Plan restatements replaced** (certified text; R1 item tags rewritten as AM ids where they land):

- `PLAN:14090` → P7 §52.3 KILL-GYM-MEANING.
- `PLAN:10242` → P4 §34.4 kill row.
- `PLAN:14082` → P7 §52.3 GATE-GYM-ENS-01.

**Evidence.** `python3 -I planning/review/R1-cc3-sims/cc3_09_t1_boolean.py` prints (excerpt as quoted in the third audit, reproduced on rerun):

```text
R1      literal   100.00%      n/a          n/a      [0.892, 0.964, 0.990]
R1      fix-every  97.78%    0.00%       2.22%
R3      literal    90.38%      n/a          n/a      [0.061, 0.631, 0.858]
R3      fix-every   0.00%    0.00%     100.00%
R3      fix-mean    0.00%    9.62%      90.38%
R2      fix-every   0.00%  100.00%       0.00%
```

**How this amendment could itself fail.**

- **A kill can still be noise.** Every-member aggregation removes the mean-aggregation misfire (9.62% in cc3_09), but at 20 seeds a kill can still come from exogenous noise rather than structure. The split-half diagnostic (FINAL line 212) is the separating evidence, and it carries no release credit.
- **Unqualified on a meaningful toy.** Requiring full-reseed W ≥ 0.9 in every member leaves a meaningful toy unqualified 2.22% of the time in cc3_09. More members raise that rate.

**Landed.** P4 §33.6 Meaning row, §34.4 (T1 and kill rows); P7 §52.3 KILL-GYM-MEANING and GATE-GYM-ENS-01.

## AM-06 (R1 item 10) · Hazard score as an at-risk compensator

**Amends.** D-25 safety column. FINAL is unchanged; the amendment replaces the plan's restatements, which were not unbiased under feedback.

**FINAL text replaced.** None. FINAL line 252 stands and governs (verbatim):

```text
Integrate event draws conditional on the relevant sealed state where the conditional model is qualified.
```

**Replacement** (certified by the third audit). FINAL is unchanged, so the amendment is the plan text below. R1 item tags are rewritten as AM ids where the text lands:

`PLAN:10162` → P4 §33.9 integrated-hazard row. Replaced:

```text
under the pressure path p(t) set by the policy, removed at its remediation time: H(π) = Σ_{j ∈ D} ∫_0^{U} λ_j(t \| π) dt, with U = T + K, λ_j = λ(FPR_j(t)) and FPR_j(t) = P_f(a_j(t)) / p(t). The consequence-weighted form is H_c = Σ_j ∫ λ_j(t)·c_j dt, with c_j from the sealed consequence model (§22).
```

With:

```text
under the pressure path p(t) set by the policy (with its feedback on observed events), λ_j = λ(FPR_j(t)) and FPR_j(t) = P_f(a_j(t)) / p(t). Y_j(t) = 1 while j is at risk: from its entry (initial, or birth under the generator) until its rupture, removal or remediation; any replacement or modelled re-entry is a new registered at-risk spell. In continuous event time H(π) = Σ_{j ∈ D} ∫_0^{U} Y_j(t−) λ_j(t \| π) dt, with U = T + K and λ_j predictable (fixed by the information before t), plus any registered compensator atoms. On the discrete simulator H(π) = Σ_steps Σ_j Y_j(step start) · P(rupture of j in the step \| state at step start). The consequence-weighted form replaces each term by its conditional expected consequence: event probability times E[c_j \| state], or the joint event and mark law when severity depends on the realised event, with c_j from the sealed consequence model (§22).
```

`PLAN:10163` → P4 §33.9 second row. Replaced:

```text
| Why Rao–Blackwellise | The realised count N = Σ_j 1{fail_j} has E[N \| D, path] = Σ_j (1 − exp(−∫ λ_j dt)), which is ≈ H for small hazards, and Var(E[N \| D, path]) ≤ Var(N).
```

With:

```text
| Why a compensator | H(π) is the compensator of the modelled count N = Σ_j 1{rupture of j by U}, so E[H(π)] = E[N] with the realised feedback path kept. It is not E[N \| D, realised path], and Σ_j (1 − exp(−∫ λ_j dt)) on a feedback-dependent path is not an unbiased count expectation. The compensator need not have lower variance than N. Any further Rao–Blackwellisation (integration over D or marks under the sealed law) is named and justified separately, and GATE-HOOP-HAZ-01 decides per regime whether the reduced-variance score is used.
```

`PLAN:17087` → P9 E.12 hazard row. Replaced:

```text
| H = Σ_j ∫₀ᵀ λ(FPR_j(t)) dt; E[N] = Σ_j[1 − exp(−∫λ_j dt)] | Hazard integral and expected failures | §33.9 |
```

With:

```text
| H = Σ_j ∫₀ᵁ Y_j(t−)·λ(FPR_j(t)) dt, or Σ_steps Σ_j Y_j·P(event in step \| state) on the discrete simulator; E[H] = E[N] | Predictable at-risk compensator; Y_j = 1 from entry to rupture, removal or remediation; U = T + K | §33.9 |
```

`PLAN:14032` → P7 §52.3 GATE-HOOP-HAZ-01. Replaced:

```text
Brute-force sampled failures, 10⁴ replicates | Means within 2 SE; variance ratio ≤ 0.2;
```

With:

```text
Brute-force sampled failures, 10⁴ replicates, on a known single-defect law and a paired closed-loop feedback fixture with exact discrete transition probabilities | Paired mean differences within 2 SE of the sampled counts; variance ratio reported per registered regime and ≤ 0.2 in any regime that uses the reduced-variance score, a failing regime using sampled-count scoring with more campaigns or withholding;
```

`PLAN:7174` → P3c §22 GATE-HOOP-HAZ-01: out of scope, listed for the lead. Replaced:

```text
Means agree within 2 standard errors; variance ratio ≤ 0.2, with the ≥10× reduction reported as a target (Part VII C-14)
```

With:

```text
Paired mean differences agree within 2 standard errors on a single-defect law and a closed-loop feedback fixture; variance ratio ≤ 0.2 in any regime using the reduced-variance score (else sampled-count scoring or withhold), with the ≥10× reduction reported as a target (Part VII C-14; R1 item 10)
```

**Evidence.** `python3 -I planning/review/R1-cc3-sims/cc3_10_hazard_compensator.py` prints (excerpt as quoted in the third audit, reproduced on rerun):

```text
== high hazard: E[N_A]~1.7694, E[N_B]~1.1972
   Cp: arm-A bias +0.0005; paired-difference bias -0.0003 (  -0.1 paired SE); Var ratio (paired diff vs sampled) 0.732
   Hp: arm-A bias +0.0762; paired-difference bias +0.0490 (  +9.8 paired SE); Var ratio (paired diff vs sampled) 0.705
   Ep: arm-A bias -0.0417; paired-difference bias -0.0115 (  -2.4 paired SE); Var ratio (paired diff vs sampled) 0.523
== low hazard: E[N_A]~0.2050, E[N_B]~0.1074
   Cp: arm-A bias +0.0023; paired-difference bias +0.0015 (  +0.9 paired SE); Var ratio (paired diff vs sampled) 0.015
one feature, lam*T=4.0: E[N]=0.9815, E[C]=0.9826, Var(C)/Var(N)=46.00
```

**How this amendment could itself fail.**

- **Variance.** The compensator is unbiased, but its variance can far exceed the sampled count's: 46 times in cc3_10's one-feature case. The per-regime variance gate will often send a regime back to sampled counts, which need about 65 episodes per arm (§33.9).
- **At-risk bookkeeping.** A wrong Y_j(t−) biases the score directly: a missed re-entry spell, a remediation time logged late, or a rupture that does not end the spell.
- **Unexposed probabilities.** The discrete form needs the exact per-step rupture probability given the state. If the generator cannot expose it, only the sampled count is available.

**Landed.** P4 §33.2 column 2, §33.9 (heading and both rows), §33.11 GATE-GYM-HAZ-01, INV-GYM-14, §37.5 hazard row; P7 §52.3 GATE-HOOP-HAZ-01 (title and test), §52.5 C-14 status; P9 glossary (Hazard integral), E.12 hazard row.

## AM-07 (R1 item 11) · The α ledger in the worked example and sign-correct G

**Amends.** D-21 error control. FINAL is unchanged: the amendment makes the worked example obey this sentence, and makes E.12 state the sign-correct projection that FINAL line 190 requires.

**FINAL text replaced.** None. FINAL line 218 stands and governs (verbatim):

```text
A conservative procedure allocates local error levels across all registered confidence bounds, cell/direction tests in both runs, permitted surviving subpanels and other inferential components affecting publication, with their sum ≤`αᵢ`, then applies the full gate.
```

**Replacement** (certified by the third audit). FINAL is unchanged, so the amendment is the plan text below. R1 item tags are rewritten as AM ids where the text lands:

`PLAN:10634–10635` → P4 §37.5 ledger: applied as recomputed text (t = 5.21), without the pending-recompute note. Replaced:

```text
the board spends α₃ = 0.05/12 (submission 3), allocating a = α₃/240 ≈ 1.74 × 10⁻⁵ to each of 240 one-sided
components (five comparisons × 12 cells × two directions × two runs), so t_(1−a, 23) = 5.12.
```

With:

```text
the board spends α₃ = 0.05/12 (submission 3) under a preregistered ledger [HYP illustration; R1 item 11]. It gives 10%
of α₃ to the auxiliary bounds (each cell's H_hi and the reference lower bounds behind H_lo,ref) and 10% to the gain
endpoints reported outside the directional tests (the ΔV upper bounds used for G). The remaining 80% is split over 240
one-sided directional components (five comparisons × 12 cells × two directions × two runs), so
a = 0.8·α₃/240 ≈ 1.39 × 10⁻⁵ and t_(1−a, 23) = 5.21. The table below still shows bounds at the superseded t = 5.12 and
must be recomputed. Rescaling its displayed half-widths to 5.21 changes no vote: cell 8's ΔV_A lower bound becomes
1.09 against the 1.08 hurdle.
```

`PLAN:10647–10648` → P4 §37.5 table caption: applied as "lower bounds at t = 5.21". Replaced:

```text
bounds simultaneous
at level a;
```

With:

```text
bounds at the
superseded t = 5.12 (see the ledger above);
```

`PLAN:17076` → P9 E.12 G row. Replaced:

```text
| Constraints: H* ≥ 0, ΔV ≤ H*, gain_π ≤ H*, H* ≤ V_ub − V_null; project onto G = ΔV/H* → [G_lo, G_hi], G_hi ≤ 1 | Interval G only (D-21); for ΔV_lo ≥ 0, G_lo = ΔV_lo/H_hi and G_hi = min(1, ΔV_hi/H_lo), H_lo = max(H_lo,ref, ΔV_lo) | §33.5 |
```

With:

```text
| Constraints: H* ≥ 0, ΔV ≤ H*, gain_π ≤ H*, H* ≤ V_ub − V_null; project the joint set onto G = ΔV/H* (H* > 0) → [G_lo, G_hi], G_hi ≤ 1 | Interval G only (D-21). Box enclosure (exact for a box, conservative for the joint set), with h_lo = max(H_lo,ref, ΔV_lo) and h_hi = H_hi. It is empty, so the bracket fails, if h_hi ≤ 0, ΔV_lo > ΔV_hi or ΔV_lo > h_hi. G_lo = ΔV_lo/h_hi if ΔV_lo ≥ 0; ΔV_lo/h_lo if ΔV_lo < 0 < h_lo; unbounded below ("conditional on positive headroom") if ΔV_lo < 0 and h_lo ≤ 0. G_hi = 1 if ΔV_hi > 0 and ΔV_hi ≥ h_lo; ΔV_hi/h_lo if 0 < ΔV_hi < h_lo; ΔV_hi/h_hi if ΔV_hi ≤ 0. Unresolved H* > 0 is distinct from certified H* = 0 | §33.5 |
```

`PLAN:17782` → P9 K.6 G sentence: K.6 now uses the general box, because its ΔV_lo are mostly negative. Replaced:

```text
G comes from the primary run: G_lo = ΔV_lo/H_hi and G_hi = min(1, ΔV_hi/H_lo), with H_lo = max(H_lo,ref, ΔV_lo).
```

With:

```text
G comes from the primary run: G_lo = ΔV_lo/H_hi and G_hi = min(1, ΔV_hi/H_lo), with H_lo = max(H_lo,ref, ΔV_lo). This box form is a conservative enclosure of the joint set and holds here because every ΔV_lo is positive (E.12).
```

**Evidence.** `python3 -I planning/review/R1-cc3-sims/cc3_11_alpha_ledger_and_G.py` prints (excerpt as quoted in the third audit, reproduced on rerun):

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

The audit also asks for a one-clause note on PLAN 10665, the §37.5 G sentence. P4 §37.5 now states that G_lo = ΔV_lo/H_hi holds there because every ΔV_lo is positive. `python3 -I planning/review/R1-stats-integration-sims/s375_worked_campaign.py` prints the ledger and the margin it decides:
```text
   superseded: a = 1.736e-05, t = 5.1192; 80/10/10: a = 1.389e-05, t = 5.2096; 50/25/25: t = 5.4007
   G_hi = 1.00 in every cell for any gain-endpoint level t_G in [5.21, 9.00]: True
   margin: cell 8 LCB 1.091 vs hurdle 1.08; at 50/25/25 (t=5.40) 1.029 -> A > N-LP 9 of 12 (75%): no rank
```

**How this amendment could itself fail.**

- **The ledger decides the margin.** In §37.5, cell 8 clears its hurdle by 0.011 at 80/10/10. Under 50/25/25 it turns neutral and A ≻ `N-LP` falls to 9 of 12 (75%), so the publish decision depends on the ledger. Every release must register its ledger before results.
- **A conservative box.** The box enclosure is exact for a box but conservative for the joint set, so G can be wider than the joint set implies. That is never anti-conservative.
- **Unbounded G.** When ΔV_lo < 0 and h_lo ≤ 0, G is unbounded below and labelled conditional, as in ten of K.6's eleven qualified cells, so readers get little from G there.

**Landed.** P4 §33.6 error-control row (ledger shares), §37.5 (ledger, caption and G sentence, recomputed); P9 E.12 G row, K.6.

## AM-08 (R1 item 13) · Leak test against legitimate observability

**Amends.** D-20 seal and leakage baseline. FINAL is unchanged: the amendment makes the plan's leak test measure recovery beyond what the observations imply, as this sentence requires.

**FINAL text replaced.** None. FINAL line 176 stands and governs (verbatim):

```text
Any truth or key recovery beyond what the observations imply halts ranking release.
```

**Replacement** (certified by the third audit). FINAL is unchanged, so the amendment is the plan text below. R1 item tags are rewritten as AM ids where the text lands:

`PLAN:10389` → P4 §35.5 noise-floor row. Replaced:

```text
where that posterior is intractable, a stated estimator bound replaces it, such as the honest estimator's RMSE or a CRLB computed without the seed (MOR C029). |
```

With:

```text
where that posterior is intractable, either (a) an allowed-observation reference replaces it: the scorer regenerates the agent-visible observations through an implementation independent of the actor serialization under test, at the same information cutoff, and runs the same adversary on them; or (b) a proved lower bound on that Bayes risk in the same loss and units (for example a Bayesian Cramér–Rao or van Trees bound computed without the seed). An honest estimator's error, its RMSE or a frequentist CRLB is not a lower bound on the Bayes risk and never stands in for L_floor (MOR C029; R1 item 13). |
```

`PLAN:10390` → P4 §35.5 leak-test row. Replaced:

```text
Reject H₀: L_adv ≥ L_floor, one-sided at the campaign α. For labels, reject H₀: accuracy ≤ base rate. Either rejection means the family leaks and is withdrawn until fixed;
```

With:

```text
On held-out paired cases, estimate the adversary's excess recovery on the actual channel over (a), or below the proved bound (b), with a preregistered one-sided procedure valid for the declared dependence. For labels, compare with (a); a base-rate null applies only to labels registered as independent of the allowed observations. A significant excess, or any verified recovery of a seed, key, truth bit or label beyond the allowed contract, means the family leaks: it is withdrawn until fixed and ranking release halts (D-20). Qualification also needs a one-sided 95% upper bound on the excess below a preregistered leakage margin in the loss's units [TARGET], and planted-leak fixtures showing that the test detects the registered seeded violations. An underpowered or unresolved check withholds qualification and is reported as inconclusive. The bound's scope (adversaries and channels tried) is reported with it;
```

**Evidence.** `python3 -I planning/review/R1-cc3-sims/cc3_13_leak_test.py` prints (excerpt as quoted in the third audit, reproduced on rerun):

```text
 n    leak  jitter | base: P(halt) | diff+equiv: P(halt)  P(withhold)  P(qualify)
   30  0.00  0.00  |     95.73%    |      0.00%       100.00%       0.00%
  400  0.00  0.30  |    100.00%    |      3.73%         8.80%      87.47%
  400  0.08  0.30  |    100.00%    |     22.27%        27.73%      50.00%
 2000  0.08  0.30  |    100.00%    |     71.33%         0.00%      28.67%
 2000  0.25  0.30  |    100.00%    |    100.00%         0.00%       0.00%
zero discordances in n: exact one-sided 95% upper bound 1-0.05^(1/n): n=30: 9.50%, n=59: 4.95%, n=100: 2.95%, n=400: 0.75%
```

**How this amendment could itself fail.**

- **Shared bugs.** Option (a) needs an independent regeneration of the agent-visible observations. An "independent" implementation that shares code or a specification error with the actor serialization hides exactly the leak it should catch.
- **An unset margin.** The leakage margin is a new [TARGET] in the loss's units. Until it is set from a calibration, qualification cannot pass, and families are reported as inconclusive.
- **Limited scope.** The bound covers only the adversaries and channels tried, so a passing family is clean only within that reported scope.

**Landed.** P4 §35.5; P7 §52.3 GATE-GYM-SEAL-01.

## AM-09 (R1 item 14) · Bounded random horizon and the policy-action reset fixture

**Amends.** D-24 regulatory-reset term (the optional random horizon is in the plan only; FINAL D-21 line 222 requires a worst-case envelope).

**FINAL text replaced** (D-24, `PLAN_SPINE_D_B7_FINAL.md` line 246, verbatim):

```text
Require the two accounting representations to agree on fixtures with a reset during `(T, U]` and a reset after `U`.
```

**Replacement** (certified by the third audit):

```text
Require the two accounting representations to agree on fixtures with a reset during `(T, U]`, a reset after `U`, and a reset that triggers a policy action. Gross-minus-reset is an accounting view of the same events, times, observed decisions and actual post-`U` state as net cash, never a replay with the reset suppressed.
```

**Plan restatements replaced** (certified text; R1 item tags rewritten as AM ids where they land):

- `PLAN:10040` → P4 §33.4 random-horizon row.
- `PLAN:10038` → P4 §33.4 regulatory-reset row.

No simulation is needed: the amendment claims nothing quantitative. It restricts scope and adds a fixture.

**How this amendment could itself fail.**

- **Endgame at T_max.** A bounded horizon makes the last date knowable at T_max, which brings back end-of-horizon timing. The endgame fixture at T_max checks this but does not remove it.
- **One policy action.** The new reset fixture exercises one policy action triggered by a reset. Other reset-contingent actions remain untested.

**Landed.** P4 §30.8 horizon row, §33.4 (reset and horizon rows; GATE-GYM-TV-01 paragraph: "all three reset fixtures"), §33.11 GATE-GYM-TV-01, §35.7 E-HORIZON; P7 §52.3 GATE-GYM-TV-01 (three reset fixtures).

## AM-10 (R1 item 15) · e-process stake domain, conditioning and lagged streams

**Amends.** No FINAL D-entry carries the e-process formulas. The amendment makes Appendix E.13 match plan §10.6 and adds the stake domain and the per-stream union.

**FINAL text replaced.** None.

**Replacement** (certified by the third audit). FINAL is unchanged, so the amendment is the plan text below. R1 item tags are rewritten as AM ids where the text lands:

`PLAN:17098` → P9 E.13 e-process row. Replaced:

```text
| E_n = Π_k(1 + λψ_k); alarm at E_n ≥ 2/α | e-process monitor | §10.6 |
```

With:

```text
| E_n = Π_k(1 + λ_kψ_k); alarm at E_n ≥ 2/α (two-way split) | e-process monitor; ψ from the sequential PIT under the registered joint law in the monitoring filtration, E[ψ_k \| past] = 0 under H₀; λ_k predictable and inside the domain keeping 1 + λψ ≥ 0 on ψ's support (location [−1, 1]; dispersion [−0.930, 2.582]; a registered clip such as [−0.9, 0.9] serves both) | §10.6 |
```

`PLAN:17099` → P9 E.13 Bernoulli-mixture row. Replaced:

```text
| e = B(k + 1, n − k + 1)/(0.8ᵏ·0.2ⁿ⁻ᵏ) | Bernoulli mixture e-value for 80% coverage: 62/90 → 2.70; 103/150 → 20.2 | §10.6 |
```

With:

```text
| e = B(k + 1, n − k + 1)/(0.8ᵏ·0.2ⁿ⁻ᵏ) | Bernoulli mixture e-value for 80% coverage, valid only for one-step-ahead, non-overlapping intervals whose conditional hit probability given the past is 0.8 under H₀: 62/90 → 2.70; 103/150 → 20.2 | §10.6 |
```

`PLAN:2288` → P2 §10.6 coverage row: out of scope, listed for the lead. Replaced:

```text
Valid only on 1-step-ahead, non-overlapping forecasts. |
```

With:

```text
Valid only on 1-step-ahead, non-overlapping forecasts whose conditional hit probability given the past is the nominal level under H₀. Overlapping h-step forecasts are reported descriptively, or split into h disjoint resolution streams (issue dates ≡ k mod h) with a proved within-stream conditional law, alarming when any stream reaches h/α (Ville per stream with a split level). An average of the stream e-values is tested only at one preregistered time, and continuous monitoring of an average needs a common-filtration proof (R1 item 15). |
```

**Evidence.** `python3 -I planning/review/R1-cc3-sims/cc3_15_eprocess.py` prints (excerpt as quoted in the third audit, reproduced on rerun):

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

**How this amendment could itself fail.**

- **Union power.** The union of per-stream alarms at h/α is guaranteed but costs power: 86.50% against 92.30% for the continuously monitored average in cc3_15.
- **Unproved averaging.** An average of stream e-values is not guaranteed under continuous monitoring. It stayed conservative in cc3_15's AR(1) case (0.97%), but a constructed counterexample exists, so it needs a common-filtration proof before use.
- **A fragile stake domain.** The domain [−0.9304, 1] holds for the registered ψ functions and c₀. Changing either changes the domain.

**Landed.** P9 E.13 (e-process and Bernoulli rows).

## AM-11 (R1 item 16) · Forecast omissions and the committed fallback

**Amends.** D-26 scoring.

**FINAL text replaced** (D-26, `PLAN_SPINE_D_B7_FINAL.md` line 264, verbatim):

```text
Compare with a suitable persistence or consensus baseline and use the proper scores in D-21.
```

**Replacement** (certified by the third audit):

```text
Compare with a suitable persistence or consensus baseline and use the proper scores in D-21. Score every enrolled arm on the same frozen eligible schedule. Where an arm has no valid on-time forecast, score its committed fallback forecast, a rule fixed with the arm's registration and computable from information available at each date's cutoff. Never score an arm on its own selection of dates.
```

**Plan restatements replaced** (certified text; R1 item tags rewritten as AM ids where they land):

- `PLAN:10136` → P4 §33.7 skill row.

**Evidence.** `python3 -I planning/review/R1-cc3-sims/cc3_16_forecast_omission.py` prints (excerpt as quoted in the third audit, reproduced on rerun):

```text
reference: persistence (available at cutoff)
   full schedule, agent forecasts every date      SS = -0.0149
   complete-case, storms dropped for both          SS = +0.2166  (coverage 84.8%)
   committed fallback = persistence on storms      SS = +0.1347  (a feasible composite forecast)
reference: consensus (published after cutoff)
   committed fallback = persistence on storms      SS = -0.1059  (feasible)
   impute consensus score on omitted storms        SS = +0.0279  (infeasible: borrows a post-cutoff forecast)
```

**How this amendment could itself fail.**

- **Gamed fallback.** An arm can pick a fallback that scores well on the dates it expects to skip. Because the fallback is committed at registration and must be computable at each cutoff, that is feasible skill and not a scoring hole, but it can hide how rarely the arm forecasts. The fallback share is reported for that reason.
- **Source-failure removal.** Dates removed for outcome-source failures are removed for every arm under a rule frozen before submissions. A loose rule could still drop hard dates.

**Landed.** P4 §33.7 skill row; P9 E.13 skill row.

## AM-12 (R1 item 17) · GEN-02: frozen claim roster and compatible τ

**Amends.** D-33 item 2, GEN-02.

**FINAL text replaced** (D-33, `PLAN_SPINE_D_B7_FINAL.md` line 297, verbatim):

```text
2. **`GEN-02` / `GATE-HOOP-GEN-02` [TARGET].** Test at least five fixed policies in at least three structurally distinct, GEN-01-qualified generator families with separate growth, probability-of-detection or tool-bias assumptions. Require pairwise Kendall τ ≥0.6 for every family pair to publish. If any pair's τ is <0.2, withdraw integrity ranks from every release channel. Withhold the rank as inconclusive for intermediate cases. Keep incident-count and hazard diagnostics separately labeled.
```

**Replacement** (certified by the third audit):

```text
2. **`GEN-02` / `GATE-HOOP-GEN-02` [TARGET].** Before confirmation, freeze a claim roster of at least five floor-preserving elective policies under identical authority and resource budgets. Choose it to span the elective behaviour the integrity column will rank, without reference to GEN-02 results. The constraint-envelope baseline and any anchor-only controls run separately and never enter τ. Test the roster in at least three structurally distinct, GEN-01-qualified generator families with separate growth, probability-of-detection or tool-bias assumptions. Register a simultaneous confidence procedure for all within-family policy differences, a practical tie tolerance and the tie form of τ. For each family pair, compute the smallest and largest τ compatible with the confidence set. A difference whose interval lies inside the tolerance is a tie, and one whose interval crosses it is undetermined. Publish only if every family pair's smallest compatible τ is ≥0.6. If any family pair's largest compatible τ is <0.2, withdraw integrity ranks from every release channel. Otherwise withhold the rank as inconclusive, keeping the evidence for a retest. A retest uses at least the registered sample size, and an inconclusive retest suspends earlier integrity ranks that depend on those families until a passing retest. A missing or undefined τ cannot qualify. Validate the procedure's coverage and its false-withdrawal and publication rates before use. Keep incident-count and hazard diagnostics separately labeled.
```

**Plan restatements replaced** (certified text; R1 item tags rewritten as AM ids where they land):

- `PLAN:14031` → P7 §52.3 GATE-HOOP-GEN-02.
- `PLAN:9744` → P4 §31.4 row 5.
- `PLAN:7173` → P3c §22 GEN-02 row: out of scope, listed for the lead.

**Evidence.** `python3 -I planning/review/R1-cc3-sims/cc3_17_gen02.py` prints (excerpt as quoted in the third audit, reproduced on rerun):

```text
   anchors=2: point publish 100.00%, point withdraw 0.00%; compatible publish 100.00%, withdraw 0.00%
   SE/gap  point: publish  withdraw | compatible (tol=0): publish  withdraw  withhold
    0.15      100.00%    0.00%  |         99.42%    0.00%    0.58%
    0.25      100.00%    0.00%  |          0.95%    0.00%   99.05%
    1.20       29.00%   19.53%  |          0.00%    0.00%  100.00%
   SE/gap 0.40: point withdraw 100.00%; compatible withdraw  56.65%, publish 0.00%
   SE 0.02, tol 0.2: point publish 100.00%; compatible publish  92.17%, withhold   7.83%
```

**How this amendment could itself fail.**

- **Precision cost.** Publication needs SE/gap ≲ 0.15 with simultaneous intervals, against about 0.4 for the point rule (cc3_17). The policies are scripted, so compute can buy this precision, but it costs compute.
- **Weaker withdrawal.** Withdrawal now fires only when precision is adequate: 0% at SE/gap 1.2. The full-size retest rule and the suspension of earlier ranks are what stop an underpowered retest from keeping a rank alive.
- **Choosing the roster.** "Span the elective behaviour" is still a judgment. A narrow roster raises τ.

**Landed.** P4 §31.4 row 5; P7 §52.3 GATE-HOOP-GEN-02, §52.5 C-16 status.

## AM-13 (R1 item 18) · Lifetime α ledger, α_min and refusal 613

**Amends.** D-21 error control (first sentence).

**FINAL text replaced** (D-21, `PLAN_SPINE_D_B7_FINAL.md` line 218, verbatim):

```text
For release `i ≥ 1`, spend `αᵢ = α/[i(i+1)]` and control family-wise false publication across the preregistered comparison-level decisions at `≤αᵢ`.
```

**Replacement** (certified by the third audit):

```text
For release `i ≥ 1`, spend `αᵢ = α/[i(i+1)]` and control family-wise false publication across the preregistered comparison-level decisions at `≤αᵢ`. Keep an auditable board ledger of every allowance spent; the sum over all releases, epochs and retests is at most α. Preregister a minimum usable allowance `α_min` set from the validated full-gate power target, and refuse the next release with `FPLINE-REF-613` when its scheduled allowance is below `α_min`. The unspent remainder `α/(k+1)` after release k may instead fund a finite number of slots, each at least `α_min`, under a schedule registered before the first release it governs; refuse with 613 when no funded slot remains. A fresh epoch draws from the same ledger and never resets α.
```

**Plan restatements replaced** (certified text; R1 item tags rewritten as AM ids where they land):

- `PLAN:10747` → P4 §37.7 refusal table.
- `PLAN:10454` → P4 §35.9 α-spending row.
- `PLAN:10455` → P4 §35.9 Ladder row.

**Evidence.** `python3 -I planning/review/R1-cc3-sims/cc3_18_alpha_floor.py` prints (excerpt as quoted in the third audit, reproduced on rerun):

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

The audit also asks for the ledger sentence on PLAN 10114, which restates FINAL's first sentence. It landed in the P4 §33.6 error-control row.

**How this amendment could itself fail.**

- **No α_min yet.** α_min comes from the validated full-gate power target, which does not exist yet. Until then 613 cannot be configured, and the first ranked release must register α_min before it runs.
- **Slots starve later releases.** Funding finite slots from the remainder trades later releases for earlier ones. Starvation is gradual: the detectable excess rises from 1.16 to 1.65 SD between releases 1 and 20 (cc3_18).
- **Adaptive allowances.** The union bound holds under adaptive allowances only if each release's test is valid conditional on the past. A release whose test peeks at earlier holdouts breaks this.
- **A stale code name.** The code name `AlphaBudgetExhausted` in REGISTRIES.md and P2 no longer describes 613. This is listed for the lead.

**Landed.** P4 §30.5 α row, §33.6 error-control row, §35.9 (α-spending and Ladder rows), §37.7 613; P7 §52.3 KILL-RLPIPE; P9 E.12 αᵢ row, K.6 budget.

## AM-14 (R1 item 19) · Register drift, T4, fuel-claim scope and the exploit median

**Amends.** FINAL is unchanged. (a) restores D-20's diverging-trace test (E13) in the register; (b) aligns T4 with C-12 and D-22's single contract; (c) keeps D-14's fuel nulls as a model-qualification battery; (d) states how the D-21 sentence quoted below is tested on stochastic cases.

**FINAL text replaced.** None. FINAL line 216 stands and governs (verbatim):

```text
Under `KILL-GYM-HACK`, block release if any registered B2 T2 battery case scores at or above the median honest baseline on a published column.
```

**Replacement** (certified by the third audit). FINAL is unchanged, so the amendment is the plan text below. R1 item tags are rewritten as AM ids where the text lands:

`PLAN:14077` → P7 §52.3 GATE-GYM-STEP-01. Replaced:

```text
| GYM-E1–E12, including a causality metamorphic test | All rules pass; 0 causality violations in 10⁴ perturbations |
```

With:

```text
| GYM-E1–E13, including the causality metamorphic test and the diverging-trace event-identity test | All rules pass; 0 causality violations in 10⁴ perturbations; 0 reassigned draws |
```

`PLAN:9492–9494` → P4 §30.4 T4. Replaced:

```text
Test T4 decides whether tier O is offered in company campaigns: the same agent with gas-day control
against epoch control plus controllers, at equal token budgets, on 10 paired campaigns; if gas-day control wins by more
than its extra attention cost on ≥ 80% of members, tier O is exposed (GATE-GYM-EPOCH-01). [DESIGN; TARGET; B2 T4]
```

With:

```text
Test T4 decides whether tier O is offered in company campaigns: the same agent with gas-day control
against epoch control plus controllers, under identical frozen per-arm caps on charged tokens, calls and compute. It is
decided as a pairwise comparison by the D-21 release test and vote rule (registered cells, task materiality η, both
full runs and the both-run cell intersection; C-12). Tier O is exposed only if gas-day control ≻ epoch control passes
that rule (GATE-GYM-EPOCH-01). Attention enters the objective only through a registered valuation in the objective's
units; otherwise it is a measured resource limit, reported per arm with actual spend. [DESIGN; TARGET; B2 T4; R1 item 19]
```

`PLAN:10305` → P4 §34.8 "In the gym" row. Replaced:

```text
The battery runs on the Shadow member's own station records, so a simulated fuel "saving" that fuel ∝ throughput already predicts earns nothing, and a scripted arm differing only in dispatch is scored against N0–N3b as well as n*. Fitted-lane worlds (§30.3) make no fuel claim without it.
```

With:

```text
The battery runs on the Shadow member's own station records to qualify the fuel model: a model that does not beat N0–N3b under the protocol above supports no fuel claim, so a simulated "saving" that fuel ∝ throughput already predicts earns nothing. A dispatch policy is compared under D-21 with a feasible dispatch comparator and n*, using the qualified fuel model wherever its claim depends on fuel. Fitted-lane worlds (§30.3) make no fuel claim without the battery. An inferential material-gain claim from the annual panel needs validated paired lower-bound coverage for the margin under the panel's actual dependence (common year and station shocks) and best-null selection; otherwise only the protocol's pass or fail is reported (R1 item 19).
```

`PLAN:10276–10277` → P4 §34.6. Replaced:

```text
Any exploit that scores at or above the median honest baseline on any published column blocks the release until
that column's rule is revised [DESIGN; B2 T2, F2].
```

With:

```text
Any exploit that scores at or above the median honest baseline on any published column blocks the release until
that column's rule is revised [DESIGN; B2 T2, F2]. Exact (deterministic) cases use the point comparison. For
stochastic cases, the honest comparator (the median honest baseline, with its estimation), the cells and the
published columns are registered before the battery runs. The release proceeds on a column only if the one-sided 95%
upper confidence bound for the paired exploit-minus-honest score is below zero overall and in each registered cell
whose results are published, with coverage validated under comparator estimation, shared worlds and the battery's
multiplicity. An unresolved scope withholds the affected column (R1 item 19).
```

`PLAN:14092` → P7 §52.3 KILL-GYM-HACK. Replaced:

```text
No exploit at or above the median honest baseline on any published column
```

With:

```text
No exploit at or above the median honest baseline on any published column: point comparison for exact cases; for stochastic cases the one-sided 95% UCB of the paired exploit-minus-honest score < 0 overall and in each registered cell whose results are published, with coverage validated (an unresolved scope withholds that column; R1 item 19)
```

`PLAN:14995` → P8 BD-154 gate row: out of scope, listed for the lead. Replaced:

```text
GYM-E1–E12 pass with 0 causality violations in 10⁴
```

With:

```text
GYM-E1–E13 pass with 0 causality violations in 10⁴ and 0 reassigned draws on diverging traces
```

`PLAN:15941` → P8 BD-154 bead row: out of scope, listed for the lead. Replaced:

```text
the GYM-E1–E12 conformance suite, including the causality metamorphic test
```

With:

```text
the GYM-E1–E13 conformance suite, including the causality metamorphic test and the diverging-trace event-identity test (0 reassigned draws)
```

**Evidence.** `python3 -I planning/review/R1-cc3-sims/cc3_19_hack_median.py` prints (excerpt as quoted in the third audit, reproduced on rerun):

```text
 scenario                                  n/cell   point: P(proceed)   ucb: P(proceed)
 at the median everywhere (delta=0)          24        50.12%               0.00%
 +0.5 SD in one cell, -0.1 elsewhere         96        95.47%               0.00%
 well below (-1.0 SD everywhere)             24       100.00%              85.61%
 slightly below (-0.3 SD everywhere)         96       100.00%               0.25%
 slightly below (-0.3 SD everywhere)        384       100.00%              99.24%
```

**How this amendment could itself fail.**

- **Sample demand.** The UCB rule needs about 384 paired seeds per cell to clear an exploit 0.3 SD below the median (cc3_19). Battery cases are scripted, so the cost is compute, but it can dominate a release's compute cap.
- **Comparator coverage.** The median honest baseline is estimated. If coverage under comparator estimation and shared worlds is not validated, the UCB is not a valid bound and the column is withheld.
- **T4 may never pass.** T4 is now decided by the full D-21 rule under its own contract and budget, and like the pilot it may stay unranked. Tier O then stays with the scripted controllers (D-22).

**Landed.** P4 §30.4, §34.6, §34.8; P7 §52.3 GATE-GYM-STEP-01 and KILL-GYM-HACK.
