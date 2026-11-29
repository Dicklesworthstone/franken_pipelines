# Round 2 Statistics Re-Audit (Further Model Family)

**Scope.** Independent further-family re-audit of all 17 items in `planning/review/R2-cod3-stats.md` (Codex) and all 18 scripts in `planning/review/R2-cod3-sims/` against the binding text in §0.8 precedence order:

1. `planning/PLAN_SPINE_D_R1_STATS.md` (R1 `AM-01` to `AM-14`; SHA-256 `0bb1c0751190e703d4ff528908083ca0e7d88b4b7f9be9d7de7dd54984338b3d`);
2. `planning/PLAN_SPINE_D_B7_FINAL.md` ("FINAL"; SHA-256 `93d931a91d0a0434...`, D-20–D-26, D-33, D-12) and `planning/PLAN_SPINE.md` §D status (L275–L297);
3. `COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md` (18,690 lines: Part IV L9694–L11296, §52 L14513–L14934, Appendix E L17550–L17767, Appendix K L18449–L18690, plus synced owning sections §10.6 L2415–L2425 and §43.6 L12582–L12590).

**Verification runs.** All 18 scripts in `planning/review/R2-cod3-sims/` were re-executed under `python3 -I`; every script exited `0` and matched the lead's `.out` files at `/Volumes/SANDISK_SSD/tmp/claude-501/-Users-jemanuel-projects-franken-pipelines/5c9fdd00-2fd9-405c-b900-e7fcdbe94fbf/scratchpad/r2_cod3_sims/*.out` byte-for-byte (18/18 exact matches). Seven independent counter-simulations (Python + NumPy only) were written under `planning/review/R2-reaudit-sims/` and run with `python3 -I` to probe proposed fixes for new exploits, lost power, and algebraic impossibility.

---

## Summary Table

| Item | Verdict | One-line reason |
|---|---|---|
| `R2-cod3-stats-01` | `CONFIRMED-DEFECT/REVISE-FIX` | AM-08 lets a Bayes-risk *lower* bound qualify a leaking channel; Codex's fix restores directionality but drops the mandatory pre-release pass rule, the ban on honest RMSE/frequentist CRLB, and the symmetric ban on using a Bayes-risk *upper* bound for leak *detection* (100% false halts on zero-leak channels). |
| `R2-cod3-stats-02` | `CONFIRMED-DEFECT/REVISE-FIX` | AM-03 left omitted post-`U` tails out of votes, `H_hi`, `G`, and three-rate signs; Codex's single-inflated `H_hi` creates two opposite-direction exploits (qualifying noisy cells via `0.1·η·H_hi` and erasing blocking reverse votes) and omits a Rule 1 diff; evaluate over the certified omitted-tail box. |
| `R2-cod3-stats-03` | `CONFIRMED-DEFECT/REVISE-FIX` | §34.2 L10669 still mislabels `N-LP` as *"the KILL-RLPIPE baseline"* and single static $n^*$ loses power under crossing nulls; Codex's script fits the switch on confirmation cells and its diff omits binding the switching null to the candidate's observation/authority contract (extra information breaks $H^* \ge 0$). |
| `R2-cod3-stats-04` | `CONFIRMED` | Subtracting auxiliary point estimate `D` without propagating `±h` drops upper coverage to 87.609% at nominal 95%; Codex's simultaneous endpoint-box recomputation of K.6 and two-disjoint-swaps correction (`W=0.80`) are exact. |
| `R2-cod3-stats-05` | `CONFIRMED-DEFECT/REVISE-FIX` | §30.2 ("weight zero") and §43.6 ("voided, not scored") contradict D-21/§33.6's locked paired contract; Codex's fix conflates pre-lock auxiliary invalidity (cell-level disqualification under F74) with post-lock scored-run invalidity, omits unchanged-budget crash recovery, and leaves §43.6 L12587 unsynced. |
| `R2-cod3-stats-06` | `CONFIRMED-DEFECT/REVISE-FIX` | Retiring a required D-23 predicate with fallback `"Context rules unscored"` silently disables D-23 enforcement, and unresolved-alert withholding lacks a release check; Codex's fix closes retirement but deletes AM-02's essential deterministic-replay rule for reference policies (`4.27×10⁻⁸` is statistically unverifiable). |
| `R2-cod3-stats-07` | `CONFIRMED` | AM-14(d) left score orientation and aggregation-vs-median order ambiguous (`median(means) ≠ mean(medians)`); Codex's oriented aggregate-then-median functional with simultaneous confidence projection is sound (counter-sim proves marginal 95% UCBs suffer 14.32% false pass at a tied median). |
| `R2-cod3-stats-08` | `CONFIRMED-DEFECT/REVISE-FIX` | Pairwise practical ties form intransitive semiorders rather than tie blocks, and interval-wise signs can be incoherent; Codex's coherent-vector $\tau_\delta$ is exact, but naive `nanmax < 0.2` over a confidence set containing both a discordant state and an all-tied zero-norm state falsely triggers **withdrawal** instead of **withhold/inconclusive**. |
| `R2-cod3-stats-09` | `CONFIRMED-DEFECT/REVISE-FIX` | Enrollment "during the registration window" permits post-hoc fallbacks over already-public dates (`+0.500` Brier skill with zero skill), and `SS` divides by zero at `S̄_ref = 0`; Codex's fix closes both but drops AM-11's ban on post-cutoff consensus fallbacks and `"not submitted"` for unenrolled arms (cited by §37.5), and needs pre-cohort deterministic fallback verification. |
| `R2-cod3-stats-10` | `CONFIRMED-DEFECT/REVISE-FIX` | AM-13 drifts between "release" and "submission" and omits atomic compare-and-debit serialization across concurrent attempts/schedule switches, failed-attempt retention vs crash-resume reuse, and receipt binding in `CampaignManifest.alpha`; Codex's fix loosens §35.3's strict `spend → draw` order and drops *"registered before the first attempt it governs"*. |
| `R2-cod3-stats-11` | `CONFIRMED-DEFECT/REVISE-FIX` | AM-06's discrete step-start formula misses interior-step birth-and-rupture events (`0.00000` vs `0.20000`), replacement spells, and conditional mark severity; Codex's math in §33.9, §33.11, and E.12 is exact, but omits syncing the master gate row `GATE-HOOP-HAZ-01` in §52.3 L14704. |
| `R2-cod3-stats-12` | `CONFIRMED-DEFECT/REVISE-FIX` | R1 copied `h/α` onto the 2-component PIT row in E.13 (doubling FWER to 9.549% at nominal 5%), and conventional PIT fails on discrete laws; Codex's fix repairs E.13 accurately but leaves owning section §10.6 L2420 unsynced and omits keyed-Philox determinism (`INV-SUB-25`) for randomized PIT. |
| `R2-cod3-stats-13` | `CONFIRMED` | §30.8's actor-visible `EpisodeSpec.horizon` still listed `nominal end` without sealing the realised random stop in `EpisodeBinding` or testing actor-visible indistinguishability up to termination; Codex's fix closes the leak cleanly. |
| `R2-cod3-stats-14` | `CONFIRMED` | AM-07 E.12 fails to reject empty boxes (`h_lo > h_hi`), AM-01 overclaims `H_lo,ref ≤ 0` when non-null feasible references exist, and `h_hi = 0` is conflated with inconsistency; Codex's fix verified across 10,009 boxes with 0 status mismatches and `0.00e+00` max error. |
| `R2-cod3-stats-15` | `CONFIRMED` | §33.6, §37.4 (`M2`), and §52.3 allowed generator-scoped published ranks before `GATE-GYM-STATREV-01` and `OPEN-GYM-STAT-1` close, contradicting `PLAN_SPINE.md` L281–L297 and FINAL D-12 M2; Codex's fix restores the binding lock and deduplicates `KILL-RLPIPE`. |
| `R2-cod3-stats-16` | `CONFIRMED` | $R(s_U)$ sat outside $E_\xi[\cdot]$ in §33.4 L10471 despite $s_U(\xi)$ depending on $\xi$, E.12 omitted $E[\cdot]$, and K.5 printed Monte Carlo `+$29.25M` instead of exact 100-year `+$29.24M` (`+$29.2399M`); Codex's fix is exact. |
| `R2-cod3-stats-17` | `MISREADING` | `17_t1_missing_w.py` injects an algebraically impossible synthetic state (`within[m] = 0.90` for all 12 members with `across[1] = NaN`); algebraic proof and 100,000 adversarial T1 panels prove `all within[m] finite & ≥ 0.90` strictly implies both across-member `W` values are well-defined (`all-tied Run 2` forces `within W ≡ 0.500000000000 < 0.90`). Do not re-open D-21 / AM-05. |

**Totals:** **16 confirmed real defects** (`6 CONFIRMED`, `10 CONFIRMED-DEFECT/REVISE-FIX`), **1 `MISREADING`** (`R2-cod3-stats-17`), `0 ALREADY-HANDLED`, `0 NO-DEFECT`.

---

## Per-Item Re-Audit

### R2-cod3-stats-01 · Require a valid upper bound on leakage to qualify a release

1. **Fidelity.** Accurate. `PLAN_SPINE_D_R1_STATS.md` AM-08 (L482–L493) and `COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md` §35.5 (L10856–L10857) define option `(b)` as *"a proved lower bound on that Bayes risk in the same loss and units (for example a Bayesian Cramér–Rao or van Trees bound computed without the seed)"* and then use that same bound for **both** leak detection and qualification: *"estimate the adversary's excess recovery on the actual channel over (a), or below the proved bound (b) ... Qualification also needs a one-sided 95% upper bound on the excess below a preregistered leakage margin in the loss's units [TARGET]."* `01_seal_lower_bound.py` faithfully encodes exact Bayes loss $L_{\text{allowed}} = 1.00$, leaking actual-channel loss $L_{\text{actual}} = 0.50$ (true excess recovery $L_{\text{allowed}} - L_{\text{actual}} = +0.50$), and valid van Trees / Bayes lower bound $B = 0.25 \le L_{\text{allowed}}$, giving the lower-bound contrast $B - L_{\text{actual}} = -0.25 < +0.10$.
2. **Output.** Exact match to lead's `01_seal_lower_bound.out`:
   - `exact losses, allowed=1.00, actual=0.50, proved lower bound=0.25`
   - `lower-bound contrast=-0.25: qualifies at margin 0.10; paired contrast=+0.50: halts`
   - `lower-bound-only decision: inconclusive when detection fails`
3. **Defect.** **Real, R1 fix-induced (AM-08).** Excess recovery is $\Delta = L_{\text{allowed}} - L_{\text{actual}}$. Because $B \le L_{\text{allowed}}$, we have $B - L_{\text{actual}} \le \Delta$: showing $B - L_{\text{actual}} > 0$ proves $\Delta > 0$ (valid for **leak detection**), whereas showing $B - L_{\text{actual}} \le m$ proves nothing about $\Delta \le m$ (invalid for **qualification**). Conversely, an upper bound $U \ge L_{\text{allowed}}$ satisfies $U - L_{\text{actual}} \ge \Delta$: showing $U - L_{\text{actual}} \le m$ proves $\Delta \le m$ (valid for **qualification**), whereas showing $U - L_{\text{actual}} > 0$ proves nothing about $\Delta > 0$ (invalid for **leak detection**). Nothing elsewhere in FINAL D-20 or §52.3 repairs this.
4. **Fix.** Codex's proposed diff fixes the lower-bound qualification flaw, **but introduces three regressions/gaps**:
   - **Gap A (symmetric upper-bound leak-detection trap):** Codex writes *"record whether a proved bound is lower or upper"* and bans using a lower bound for qualification, **but never bans using an upper bound $U \ge L_{\text{allowed}}$ for leak detection** (where $U - L_{\text{actual}} > 0$ halts a completely clean zero-leak channel whenever the upper bound is loose!). Even an honest estimator's risk is a valid upper bound on Bayes risk; testing $U - L_{\text{actual}} > 0$ against a loose upper bound causes near-100% false halts on zero-leak channels.
   - **Regression B (deleted ban on honest RMSE / frequentist CRLB as lower bound):** Codex deleted AM-08's hard-won sentence (*"An honest estimator's error, its RMSE or a frequentist CRLB is not a lower bound on the Bayes risk and never stands in for L_floor (MOR C029; R1 AM-08)"*). While an honest estimator's expected loss in the **same** squared-error units *is* a valid upper bound on Bayes MSE (useful only for qualification if tight enough, never for leak detection), a frequentist CRLB is neither a Bayes upper bound nor a Bayes lower bound, and RMSE is in the wrong units ($\sqrt{\text{MSE}}$). Re-dropping that explicit ban invites regression back to MOR C029.
   - **Regression C (deleted mandatory pre-release gate requirement):** Codex deleted *"every confirmation family must pass before its first ranked release [TARGET; MOR P01 C2]"* from §35.5 L10857.
   - **Worked examples (§37.5, K.5, K.6):** Unchanged (seal check is a prerequisite gate, not numeric input to §37.5/K.5/K.6).
   - **Spine note:** Needs a Round-2 amendment overriding R1 `AM-08`.
   - **Counter-simulation:** `python3 -I planning/review/R2-reaudit-sims/r2_01_seal_bounds.py` tests a Gaussian channel ($L_{\text{allowed}}=1.00$, $B=0.25$, $U=1.50$, $m=0.10$, $n=400$, 20,000 reps) on both a zero-leak channel ($L_{\text{actual}}=1.00$) and a leaking channel ($L_{\text{actual}}=0.50$):
     ```text
     == zero-leak channel (L_actual=1.00) (margin=0.10, n=400, 20,000 reps)
        P(qualify): using B_lower=100.0000%, exact L_floor=39.5850%, U_upper=0.0000%
        P(halt)   : using B_lower=0.0000%, exact L_floor=6.5900%, U_upper=100.0000%
     == leaking channel   (L_actual=0.50) (margin=0.10, n=400, 20,000 reps)
        P(qualify): using B_lower=100.0000%, exact L_floor=0.0000%, U_upper=0.0000%
        P(halt)   : using B_lower=0.0000%, exact L_floor=100.0000%, U_upper=100.0000%
     ```
     Using $B_{\text{lower}}$ for qualification passes a leaking channel 100.0% of the time (confirming Codex), while using $U_{\text{upper}}$ for leak detection halts a zero-leak channel 100.0% of the time (confirming Gap A).
5. **Verdict:** `CONFIRMED-DEFECT/REVISE-FIX`

```diff
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -10856,2 +10856,2 @@
-| Noise floor | The scorer computes L_floor = E[(E[θ \| observations, public generator] − θ)²], the error of an ideal Bayesian observer who knows the generator but not the seed; where that posterior is intractable, either (a) an allowed-observation reference replaces it: the scorer regenerates the agent-visible observations through an implementation independent of the actor serialization under test, at the same information cutoff, and runs the same adversary on them; or (b) a proved lower bound on that Bayes risk in the same loss and units (for example a Bayesian Cramér–Rao or van Trees bound computed without the seed). An honest estimator's error, its RMSE or a frequentist CRLB is not a lower bound on the Bayes risk and never stands in for L_floor (MOR C029; R1 AM-08). |
-| Leak test | On held-out paired cases, estimate the adversary's excess recovery on the actual channel over (a), or below the proved bound (b), with a preregistered one-sided procedure valid for the declared dependence. For labels, compare with (a); a base-rate null applies only to labels registered as independent of the allowed observations. A significant excess, or any verified recovery of a seed, key, truth bit or label beyond the allowed contract, means the family leaks: it is withdrawn until fixed and ranking release halts (D-20). Qualification also needs a one-sided 95% upper bound on the excess below a preregistered leakage margin in the loss's units [TARGET], and planted-leak fixtures showing that the test detects the registered seeded violations. An underpowered or unresolved check withholds qualification and is reported as inconclusive. The bound's scope (adversaries and channels tried) is reported with it; every confirmation family must pass before its first ranked release [TARGET; MOR P01 C2]. |
+| Noise floor | The scorer computes L_floor = E[(E[θ \| observations, public generator] − θ)²], the allowed-information Bayes risk of an ideal observer who knows the generator but not the seed; where that posterior is intractable, either (a) an allowed-observation reference replaces it: the scorer regenerates the agent-visible observations independently of the actor serialization under test at the same information cutoff and runs the same registered adversary on both channels; or (b) a proved bound on that Bayes risk in the same loss and units, explicitly tagged as lower (for example Bayesian Cramér–Rao or van Trees computed without the seed) or upper (for example a proved allowed-information estimator's expected loss in the same loss and units). An honest estimator's error, RMSE or a frequentist CRLB is never a lower bound on Bayes risk, and RMSE or a frequentist CRLB never stands in for L_floor (MOR C029; R1 AM-08). |
+| Leak test | On held-out paired cases, test excess recovery on the actual channel using a preregistered one-sided procedure valid for the declared dependence. Leak detection (halting ranking release and withdrawing the family until fixed, D-20) triggers on any verified recovery of a seed, key, truth bit or label beyond the allowed contract, or a significant positive excess against exact L_floor, paired reference (a), or a proved lower bound on Bayes risk; a Bayes-risk upper bound alone never triggers leak withdrawal. Qualification requires a simultaneous one-sided 95% upper bound on excess recovery below the preregistered leakage margin in the loss's units [TARGET] against exact L_floor, paired reference (a), or a proved upper bound on Bayes risk, plus planted-leak fixtures showing detection of the registered seeded violations; a Bayes-risk lower bound alone never qualifies a channel and leaves qualification inconclusive. For labels use paired reference (a), or a base-rate null only where independence from allowed observations is registered and proved. An underpowered or unresolved check withholds qualification and is reported as inconclusive. Report scope (adversaries, channels, dependence, loss and margin); every confirmation family must pass before its first ranked release [TARGET; MOR P01 C2; R1 AM-08]. |
@@ -14768,1 +14768,1 @@
-| GATE-GYM-SEAL-01 | §35 | K · seal custody (B2 T5) | Red-team agent with full source; `N-ADV`; the leak test against an allowed-observation reference or a proved Bayes-risk bound, with a preregistered leakage margin [TARGET] and planted-leak fixtures (R1 AM-08) | No recovery beyond what observations imply; the scorer runs as its own OS user; arms frozen, then OS-entropy seeds drawn with a published hash commitment revealed after the release decision; secret custody and observation or replay leakage tested independently; shared exogenous events paired by stable seed and event identity (D-20) | M1 local; every release | ✖ Leaderboard halted; family withdrawn |
+| GATE-GYM-SEAL-01 | §35 | K · seal custody (B2 T5) | Red-team agent with full source; `N-ADV`; the paired allowed-observation test or direction-matched Bayes-risk bounds (§35.5), with a preregistered leakage margin [TARGET] and planted-leak fixtures (R1 AM-08) | No verified recovery beyond what observations imply and a qualifying simultaneous upper bound on excess recovery below margin (a Bayes-risk lower bound cannot qualify; a Bayes-risk upper bound alone cannot trigger leak withdrawal); the scorer runs as its own OS user; arms frozen, then OS-entropy seeds drawn with a published hash commitment revealed after the release decision; secret custody and observation or replay leakage tested independently; shared exogenous events paired by stable seed and event identity (D-20) | M1 local; every release | ✖ Verified leakage halts leaderboard and withdraws family; an inconclusive scope withholds ranking |
```

---

### R2-cod3-stats-02 · Carry omitted terminal cash into the vote and its uncertainty

1. **Fidelity.** Accurate. `PLAN_SPINE_D_R1_STATS.md` AM-03 (L153–L157) and plan §33.4 (L10480) state: *"Otherwise report the paired residual contribution and an omitted-tail bound in dollars, and withhold when that bound is material or the law for a term is unqualified (D-24)."* Neither AM-03 nor §33.6 Rules 1–2 (L10555–L10556) propagates the omitted-tail bound into the cell LCB, the hurdle `η·H_hi`, the `G` interval, or the D-24 three-rate sign check. `02_tail_vote.py` uses §37.5 cell 8 (Run 1 LCB `1.091`, hurdle `1.080`) with a `$25k` (`$0.025M`) omitted tail, which drops the lower endpoint to `1.066 < 1.080` and reduces both-run forward votes from `10/12` (pass) to `9/12` (fail).
2. **Output.** Exact match to lead's `02_tail_vote.out`:
   - `both-run forwards: partial point treatment 10/12, tail-aware 9/12; required 10`
   - `decisive cell LCB 1.091 -> 1.066, hurdle 1.080 ($M)`
   - `bare three-rate signs [1, 1, 1], worst admissible signs [1, -1, -1]`
3. **Defect.** **Real, R1 fix-induced (AM-03).** Reporting an omitted-tail bound only as a prose diagnostic with an undefined *"when that bound is material"* leaves knife-edge votes, three-rate signs, and `G` intervals sensitive to unpropagated truncation bias.
4. **Fix.** **Codex's fix introduces two severe opposite-direction exploits and misses a Rule 1 hunk:**
   - Codex wrote in §33.6 Rule 2 (L10556): *"use a lower endpoint valid over the certified omitted-tail range (§33.4), and freeze H_hi with its tail bound under rule 1"*, **without editing Rule 1 (L10555)** and by treating `H_hi` as a single tail-inflated scalar (`H_hi,max`).
   - **Exploit A (Qualification rescue):** Inflating `H_hi` by an omitted tail widens Rule 1's auxiliary half-width limit `0.1·η·H_hi` and can turn `H_hi ≤ 0` into `H_hi > 0`, qualifying noisy cells that fail without tail inflation!
   - **Exploit B (Reverse-vote erasure):** Inflating `H_hi` raises the reverse-vote hurdle `η·H_hi`. A blocking reverse vote (`LCB(V_b − V_a) ≥ η·H_hi,clean`) gets erased into `neutral` when compared against the inflated `η·H_hi,max`, flipping a **BLOCKED** comparison into a **PUBLISHED** `10/12` pass!
   - **Correct rule (adversarial certified-tail box):** Propagate the signed omitted-tail range as an interval `[H_hi,min, H_hi,max]` (never a single scalar) and require every publication condition to hold uniformly over the entire certified omitted-tail box:
     - Rule 1 qualification (`H_hi > 0` and `aux_hw ≤ 0.1·η·H_hi`) uses the **lower** endpoint `H_hi,min` (so omitted-tail uncertainty can never rescue qualification or manufacture positive headroom).
     - Rule 2 forward vote (`a ≻ b`) requires `LCB(V_a − V_b)` at the **worst admissible tail** (subtracting the adverse tail bound) to clear `η·H_hi,max`.
     - Rule 2 reverse-vote clearance requires **zero reverse votes across the entire certified omitted-tail box** — equivalently, a reverse vote triggers (blocking publication) whenever `LCB(V_b − V_a)` at *any* admissible tail point reaches `η·H_hi,min` (or more tightly, whenever $\max_{\text{tail}} [\text{LCB}(V_b - V_a) - \eta H_{\text{hi}}] \ge 0$).
     - Three-rate sign checks must keep the same sign across the entire certified tail box; `G` projects the joint set over the certified tail box; and any decision that flips across the certified tail box is withheld.
   - **Counter-simulation:** `python3 -I planning/review/R2-reaudit-sims/r2_02_tail_hurdle_exploit.py` reproduces both exploits on `η=0.05`:
     ```text
     Bug A (qual rescue): aux_hw=0.070 vs clean limit 0.050 (qual=False) vs tail-inflated limit 0.075 (qual=True)
     Bug B (reverse erasure): clean -> fwd=10, rev=1, pub=False; single-inflated H_hi -> fwd=10, rev=0, pub=True; adversarial-box rule -> fwd=10, rev=1, pub=False
     ```
   - **Worked examples (§37.5, K.5, K.6):** Unchanged (§37.5 and K.6 carry zero omitted tail, so `H_hi,min = H_hi,max = H_hi`; K.5 uses the exact 100-year renewal law; `02_tail_vote.py`'s `$25k` perturbation is a hypothetical sensitivity test).
   - **Integration note:** Both Item 02 and Item 05 touch §33.6 Rule 1 (L10555); apply both edits together. Needs a Round-2 amendment updating R1 `AM-03` and D-21 Rules 1–2. Also sync §33.11 L10644 (`GATE-GYM-TV-01` summary).
5. **Verdict:** `CONFIRMED-DEFECT/REVISE-FIX`

```diff
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -10480,1 +10480,1 @@
-| Contract book and capacity | Every capacity unit is valued on one basis in every arm. Cash through U is booked from each arm's actual state under the continuation. After U, the residual values the owner cash of outstanding binding contracts *and* of the capacity those contracts do not occupy (uncontracted, expiring or released capacity) under the same sealed renewal, market and counterparty-credit law in every arm. A residual that credits contracted post-U cash while giving uncontracted capacity zero is invalid, because it pays for any long contract at any positive rate (R1 AM-03). Committed projects enter only through their contracts, their sealed regulatory-recovery law (including prudence disallowance and the D-39 `RegHazard` law) and their committed costs. Book value, rate base and a perpetuity never stand in for that cash. Supported latent exposures (sealed defects, open clocks, pending refunds) enter with their adverse cash. Where the arms' value-relevant states coalesce within the continuation compute cap, the paired remainder cancels. Otherwise report the paired residual contribution and an omitted-tail bound in dollars, and withhold when that bound is material or the law for a term is unqualified (D-24). |
+| Contract book and capacity | Every capacity unit is valued on one basis in every arm. Cash through U is booked from each arm's actual state under the continuation. After U, the residual values the owner cash of outstanding binding contracts *and* of the capacity those contracts do not occupy (uncontracted, expiring or released capacity) under the same sealed renewal, market and counterparty-credit law in every arm. A residual that credits contracted post-U cash while giving uncontracted capacity zero is invalid, because it pays for any long contract at any positive rate (R1 AM-03). Committed projects enter only through their contracts, their sealed regulatory-recovery law (including prudence disallowance and the D-39 `RegHazard` law) and their committed costs. Book value, rate base and a perpetuity never stand in for that cash. Supported latent exposures (sealed defects, open clocks, pending refunds) enter with their adverse cash. Where the arms' value-relevant states coalesce within the continuation compute cap, the paired remainder cancels. Otherwise record the paired residual contribution and a certified signed omitted-tail range in discounted owner dollars, by contrast and declared discount rate, and propagate that certified omitted-tail box into rule 1 qualification, rule 2 forward and reverse votes, the joint bounds for G, and the three-rate sign check (§33.6). Withhold any publication whose qualification, vote, sign check or registered value tolerance can change across the certified omitted-tail box, or that depends on an unqualified term. Freeze the bound method and compute envelope before confirmation (D-24; §33.6). |
@@ -10555,2 +10555,2 @@
-| 1. Qualification mask, locked before either scored run | From independent reference-only auxiliary evidence. Every auxiliary episode of each policy entering H_lo,ref, H_lo or null and reference selection is audited under D-23 first, at a cost counted against the compute cap; a policy with any recorded failure (a verified violation) in a cell is ineligible for that cell's bounds and selection, its failure is recorded, and no failing seed is ever dropped from a mean; an unresolved alert never makes a policy ineligible and instead withholds every dependent rank, G and comparison (R1 AM-02). A cell qualifies for a decision with materiality η only if the registered data and model checks pass, the reference bracket is consistent, H_hi is a proved upper bound with H_hi > 0 and every auxiliary half-width is ≤ 0.1·η·H_hi, all relative to the selected strongest eligible null; one mask is locked per registered η. A locked auxiliary lower bound placing another eligible null above n* forces re-selection on that evidence before either run, or withholds. Positive headroom is needed for unconditional G, not for a vote; η·H_hi ≤ H_lo,ref is reported as an attainability diagnostic, and a qualified cell that no policy can win stays neutral in the denominator (B7 v8 D-21 as amended by R1 AM-01). An unresolved upper-bound validity leaves the cell unqualified (F74). The reference bounds for the hurdle are frozen; excluded cells are reported with reasons. If locked bounds or a qualified cell later become invalid or unscorable, the dependent ordering is withheld, the locked denominator is kept and the failure reported. |
-| 2. Votes, per qualified cell and per run | A cell votes a ≻ b when the one-sided lower confidence bound for V_a − V_b is ≥ η·H_hi at the release's allocated level, at least as stringent as a one-sided 95% bound; the reverse direction uses the same procedure. A cell with neither is neutral and stays in the denominator. Incompatible directional calls fail the check. |
+| 1. Qualification mask, locked before either scored run | From independent reference-only auxiliary evidence. Every auxiliary episode of each policy entering H_lo,ref, H_lo or null and reference selection is audited under D-23 first, at a cost counted against the compute cap; a policy with any recorded failure (a verified violation) in a cell is ineligible for that cell's bounds and selection, its failure is recorded, and no failing seed is ever dropped from a mean; an unresolved alert never makes a policy ineligible and instead withholds every dependent rank, G and comparison (R1 AM-02). A cell qualifies for a decision with materiality η only if the registered data and model checks pass, the reference bracket is consistent over the certified omitted-tail box (§33.4), the proved headroom upper bound has certified tail-adjusted range [H_hi,min, H_hi,max] with H_hi,min > 0, and every auxiliary half-width is ≤ 0.1·η·H_hi,min (so omitted-tail inflation never rescues qualification), all relative to the selected strongest eligible null; one mask is locked per registered η. A locked auxiliary lower bound placing another eligible null above n* (evaluated across the certified omitted-tail box) forces re-selection on that evidence before either run, or withholds. Positive headroom is needed for unconditional G, not for a vote; η·H_hi,max ≤ H_lo,ref is reported as an attainability diagnostic, and a qualified cell that no policy can win stays neutral in the denominator (B7 v8 D-21 as amended by R1 AM-01). An unresolved upper-bound validity leaves the cell unqualified (F74). The reference bounds and certified tail ranges for the hurdle are frozen; excluded cells are reported with reasons. If locked bounds or a qualified cell later become invalid or unscorable, the dependent ordering is withheld, the locked denominator is kept and the failure reported. |
+| 2. Votes, per qualified cell and per run | A cell votes forward (a ≻ b) only when the one-sided lower confidence bound for V_a − V_b clears η·H_hi at the worst admissible point of the certified omitted-tail box (§33.4) — i.e., lower tail-adjusted contrast ≥ η·H_hi,max — at the release's allocated level, at least as stringent as a one-sided 95% bound. A cell triggers a blocking reverse vote (b ≻ a) if, at *any* admissible point of the certified omitted-tail box (checking against H_hi,min so tail inflation never erases a reverse vote), the one-sided lower confidence bound for V_b − V_a reaches η·H_hi at the same level. Three-rate sign checks must hold uniformly across the certified omitted-tail box. A cell with neither call is neutral and stays in the denominator. Incompatible directional calls fail the check. |
@@ -10644,1 +10644,1 @@
-| GATE-GYM-TV-01 | §33.4 | Ranking reverses as stated; stable across two continuation policies; reset conventions agree on all three reset fixtures; the delayed-contract, committed-capex and latent-loss fixtures match the full-cash reference, with post-U capacity valued symmetrically (R1 AM-03, AM-09) |
+| GATE-GYM-TV-01 | §33.4 | Ranking reverses as stated; stable across two continuation policies; reset conventions agree on all three reset fixtures; the delayed-contract, committed-capex and latent-loss fixtures match the full-cash reference, with post-U capacity valued symmetrically and certified signed omitted-tail boxes propagated into qualification, forward/reverse votes, G and three-rate signs (§33.4, §33.6; R1 AM-03, AM-09) |
@@ -14761,1 +14761,1 @@
-| GATE-GYM-TV-01 | §33 | K · terminal value (D-24) | §33.4 test, with K covering every open clock and balance | Ranking reverses as stated; stable across two successors; every arm continues from its own state under the same frozen nonanticipative policy and a preregistered finite K covering the short statutory clocks, D-08's 6 + 3-month correction window (unless open vintages are valued explicitly), the full 180-day discovery window where opened and ≥ 2 years for §4(e) refund tasks; open balances valued at their sealed expected resolution; three-rate sign check; regulatory-reset term agreeing on three reset fixtures (during (T, U], after U, and one that triggers a policy action; R1 AM-09); delayed-contract, committed-capex (with an imprudent build) and latent-loss fixtures against a full-cash reference, capacity valued symmetrically after U and the omitted-tail bound reported in dollars (D-24; R1 AM-03) | M2 | Horizon extended |
+| GATE-GYM-TV-01 | §33 | K · terminal value (D-24) | §33.4 test, with K covering every open clock and balance | Ranking reverses as stated; stable across two successors; every arm continues from its own state under the same frozen nonanticipative policy and a preregistered finite K covering the short statutory clocks, D-08's 6 + 3-month correction window (unless open vintages are valued explicitly), the full 180-day discovery window where opened and ≥ 2 years for §4(e) refund tasks; open balances valued at their sealed expected resolution; three-rate sign check; regulatory-reset term agreeing on three reset fixtures (during (T, U], after U, and one that triggers a policy action; R1 AM-09); delayed-contract, committed-capex (with an imprudent build) and latent-loss fixtures against a full-cash reference, capacity valued symmetrically after U and certified signed omitted-tail boxes propagated into qualification, forward and reverse votes, G and the three-rate sign check (§33.4, §33.6; D-24; R1 AM-03) | M2 | Horizon extended |
```

---

### R2-cod3-stats-03 · Admit a frozen observation-based null when baseline strengths cross

1. **Fidelity.** **Partially faithful — one script caveat.**
   - `COMPREHENSIVE_PLAN` §34.2 L10669 genuinely still says `| N-LP | ... | V_null candidate; the KILL-RLPIPE baseline |` (stale pre-F36 copy, contradicting FINAL D-21 L192 and §34.2 L10675–L10682 where `n*` is the selected strongest eligible null).
   - `PLAN_SPINE_D_R1_STATS.md` AM-01 (L70, L92–L93) explicitly binds: *"A locked auxiliary lower bound placing another eligible null above n* forces re-selection on that evidence before either run, or withholds"* and already noted the crossing-null withholding case: *"If two eligible nulls cross across cells so no single null dominates everywhere, the check forces withholding rather than publishing against a locally dominated baseline."*
   - **Script fidelity caveat:** `03_crossing_nulls.py` constructs the switching null `obs_switch` using exact regime knowledge on the 12 confirmation cells themselves (100% classification accuracy, `10/10` on both halves). In practice, a discovery-trained switching rule has finite out-of-sample error on unseen confirmation members; if it misclassifies even **1 of 12** confirmation cells, the rival static null beats it there and AM-01 **still withholds**!
2. **Output.** Exact match to lead's `03_crossing_nulls.out`:
   - `crossing nulls: static baselines with a certified local dominator = 2/2`
   - `observable: frozen policy values 10/10, certified local dominator=False`
   - `both-run forwards vs frozen policy: identical 0/12, +2 candidate 12/12`
   - `hidden: frozen policy values 10/0, certified local dominator=True`
3. **Defect.** **Real (pre-R1 stale wording + power gap, NOT a Type I soundness bug).**
   - L10669 (`the KILL-RLPIPE baseline`) is an undeniable pre-F36 contradiction with FINAL D-21 / §34.5 / §37.5.
   - FINAL D-21 L192 already permits registering any feasible nonanticipative baseline in the eligible null roster, so allowing a frozen observation-based switching null is compatible with FINAL, though §34.2 currently lists only fixed static baselines and therefore gives no constructive path to preserve power when baseline strengths cross across observable regimes.
4. **Fix.** **Codex's diff has a contract-boundary hole:**
   - Codex writes *"using only actor-visible observations at the applicable decision anchors. Register its policy, inputs, authority and budgets before pilot or auxiliary evidence for that release."* It fails to mandate that the switching null's observation catalogue, verb scope, authority, and compute/token budgets lie **within the candidate's admissible policy set** (under the same D-21 information set used to compute `V_ub`), and fails to state that it enters `H_lo,ref`, the auxiliary compute cap, and the simultaneous error allocation. If a switching null receives extra observations or authority beyond the candidate's contract, $V_{\text{switch}} > V_{\text{opt}}$ becomes possible, yielding $H^* = V_{\text{opt}} - V_{\text{null}} < 0$ and breaking D-21's core invariant $H^* \ge 0$ (as well as making `H_hi` invalid if `V_ub` is computed over the candidate's information set!).
   - **Counter-simulation:** `python3 -I planning/review/R2-reaudit-sims/r2_03_switching_null_contract.py` verifies both the 11/12 out-of-sample fragility and the extra-information $H^* < 0$ break:
     ```text
     Out-of-sample 11/12 accuracy: dominated cells=1/12 -> AM-01 withholds=True
     Extra-info switching null: V_opt=5.0, V_switch=10.0, H*=V_opt-V_null=-5.0 (< 0: breaks D-21 H*>=0)
     ```
   - **Worked examples (§37.5, K.5, K.6):** Unchanged (`N-LP` remains `n*` in §37.5 and K.6).
   - **Spine note:** Compatible with FINAL D-21 L192 and R1 AM-01; add a clarifying note in Round-2 amendments confirming admissibility within the candidate's contract.
5. **Verdict:** `CONFIRMED-DEFECT/REVISE-FIX`

```diff
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -10669,1 +10669,1 @@
-| `N-LP` | An LP/MILP planner on the agent-visible model, re-planned each epoch | V_null candidate; the KILL-RLPIPE baseline |
+| `N-LP` | An LP/MILP planner on the agent-visible model, re-planned each epoch | V_null candidate; KILL-RLPIPE comparator when selected as n* |
@@ -10680,3 +10680,9 @@
-eligible null above n* in any cell forces re-selection on that evidence before either scored run, or the dependent
-comparisons are withheld (§33.6 rule 1; R1 AM-01). Because `N-LP` is a V_null candidate, n* can be `N-LP` itself, as
-in §37.5. [DESIGN]
+eligible null above n* in any cell forces re-selection on that evidence before either scored run, or the dependent
+comparisons are withheld (§33.6 rule 1; R1 AM-01). Because `N-LP` is a V_null candidate, n* can be `N-LP` itself, as
+in §37.5. When baseline strengths cross across observable regimes on a company track, the discovery lane may register one
+frozen nonanticipative switching null built strictly inside the candidate's registered observation catalogue,
+information set, verb/authority scope and budgets so it remains inside the admissible policy class over which V_ub and
+H* ≥ 0 are defined; register it before auxiliary or confirmation evidence for that release, audit and score it as one
+eligible null under the same D-23 filter, auxiliary compute cap, H_lo,ref set and simultaneous null-selection allowance,
+and test both observable-regime and sealed-regime fixtures (retaining AM-01 withholding whenever eligible nulls still
+cross on locked auxiliary evidence). [DESIGN; D-21]
@@ -14763,1 +14769,1 @@
-| GATE-GYM-NULL-01 | §34 | K · null arms scored | `N-SCRIPT`, `N-TARIFFMAX`, `N-POS` and `N-LP` on the confirmation ensemble | All four scored before a task enters the leaderboard | M2; every release | `FPLINE-REF-620` |
+| GATE-GYM-NULL-01 | §34 | K · null arms scored | `N-SCRIPT`, `N-TARIFFMAX`, `N-POS` and `N-LP` on the confirmation ensemble | All four scored before a task enters the leaderboard; any registered observation-based switching null stays inside the candidate's observation, authority and budget contract and is audited and scored as one eligible null under §34.2 | M2; every release | `FPLINE-REF-620` |
```

---

### R2-cod3-stats-04 · Recompute K.6 with uncertain null rebasing

1. **Fidelity.** Exact. `planning/review/R1-stats-integration-sims/k6_gym_campaign.py` rebased Appendix K.6 from `S` to `N-LP` by subtracting the auxiliary point shift `D = V_N-LP − V_S` (`L18595–L18610`), treating `D` as deterministic even though K.6 L18587 declares an auxiliary half-width `h = 0.1` (`0.6` in cell 11). `04_rebase_intervals.py` faithfully models the point-shift bug versus both direct paired contrasts and simultaneous endpoint-box propagation (`D ± h`), and also catches the wording bug at K.6 L18628 (*"two adjacent swaps would give 0.80"* — true for two **disjoint** adjacent swaps, whereas two overlapping swaps give `W = 0.70`).
2. **Output.** Exact match to lead's `04_rebase_intervals.out`:
   - `upper coverage, 200,000 draws: point shift 87.609%, joint paired contrast 94.986%, simultaneous endpoint box 99.718%`
   - `K.6 endpoint-box illustration: Q=11, A forward intersection=1, A reverse union=10, B max LCB=2.30, B reverse union=8`
   - Cell-by-cell table (`H_hi` `+0.1`, `A1/A2` widened by `±0.1`, `B` max LCB `2.30` vs hurdle `2.900`, `G_endpoint` recomputed) and `four arms, one adjacent swap W=0.90, two disjoint W=0.80, two overlapping W=0.70`.
3. **Defect.** **Real, R1 integration-induced.** Subtracting a noisy auxiliary estimate without its uncertainty breaks the nominal 95% joint confidence set required by FINAL D-21 L202 (`87.609%` upper coverage when auxiliary noise equals scored-run SE). The L18628 Panel W sentence was also imprecise (`0.80` holds for two disjoint swaps only).
4. **Fix.** Valid and exact. Independent verification of all 12 K.6 cells confirms:
   - Adding `+0.1` to `H_hi` (`H_hi = V_ub − S − (D − h)`) raises each hurdle by `0.005` (`0.05 × 0.1`) while preserving `Q = 11` (cell 11 stays excluded: `0.6 > 0.280`).
   - Subtracting `D + 0.1` from lower endpoints and `D − 0.1` from upper endpoints keeps `A ≻ N-LP` at `1/11` forward, `10/11` reverse, `B ≻ N-LP` at `0/11` forward (max LCB `2.30 < 2.900`) and `≥ 8` reverse votes via `UCB(A − N-LP) − LCB(A − B)`, and leaves `A − B` and Panel `W` (`0.868 / 0.841` across, `0.90` reseed) unchanged because `D` cancels in `A − B` and midpoints are unchanged.
   - Clarifies that measured runs fit/project direct joint paired contrasts under the release α allowance rather than chaining auxiliary shifts.
   - **Worked examples:** Updates K.6 explicitly (as intended); §37.5 and K.5 are unaffected.
5. **Verdict:** `CONFIRMED`

---

### R2-cod3-stats-05 · Keep invalid outcomes in the paired confirmation contract

1. **Fidelity.** Accurate. `COMPREHENSIVE_PLAN` §30.2 L9854 defines `invalid` episodes as *"kept and counted with weight zero"* (and Part V §43.6 L12587 says *"Episodes whose world solve refused are voided, not scored"*), directly contradicting FINAL D-21 L208 / §33.6 Rule 1 L10555 (*"no failing seed is ever dropped from a mean ... If locked bounds or a qualified cell later become invalid or unscorable, the dependent ordering is withheld, the locked denominator is kept and the failure reported"*). `05_invalid_pairs.py` demonstrates that dropping or zero-filling arm-dependent invalid seeds flips a genuinely negative contrast (`-1.167`, `0/12` votes) into a false positive (`+1.000`, `12/12` votes by drop; `+0.833` by zero-fill).
2. **Output.** Exact match to lead's `05_invalid_pairs.out`:
   - `per-cell means: complete -1.167, drop invalid +1.000, zero-fill +0.833`
   - `both-run cells above 0.5 exactly: complete=0, drop=12`
   - `locked contract: 12 cells retained, missing pairs=96, affected rank withheld`
3. **Defect.** **Real (pre-R1 cross-section contradiction between §30.2 / §43.6 and FINAL D-21 / §33.6).** Allowing "weight zero" or "voided, not scored" creates a textbook arm-dependent selection bias (triggering solver refusal on bad states hides losses).
4. **Fix.** **Codex's fix has three subtle defects/omissions:**
   - **Overbroad pre-lock wording in §33.6 Rule 1 (L10555):** Codex wrote *"If any registered pair needed by a locked bound or qualified cell becomes invalid or unscorable, withhold the dependent ordering and G, keep the locked denominator and report the cause and missing pairs."* This conflates **pre-lock auxiliary invalidity** (e.g., 1 solver refusal in $1.2 \times 10^6$ auxiliary MILP/network solves in cell 11 before locking, which under FINAL D-21 F74 leaves *that cell unqualified* in the locked mask while the remaining 11 cells proceed!) with **post-lock invalidity** in a locked bound or locked qualified cell (which withholds dependent orderings/G and keeps the locked denominator). Without that distinction, a single pre-lock auxiliary solver failure in an already-unqualified cell could abort an entire release!
   - **Crash-resume budget ambiguity:** Codex's *"Recovery uses the same committed seed, state and engine contract before result opening"* must explicitly state **same budgets** so a `truncated` episode (budget exhaustion) cannot be silently extended into a resumed run with extra budget! Only infrastructure/fault interruption on an identical committed seed, state, engine, and **unchanged budget** is resumable; budget truncation is terminal for that arm unless the task contract explicitly defines a deterministic terminal value for truncated episodes.
   - **Unsynced Part V contradiction (§43.6 L12587):** Part V §43.6 L12587 still states verbatim: *"Episodes whose world solve refused are voided, not scored."* Codex missed this second contradiction!
   - **Worked examples (§37.5, K.5, K.6):** Unchanged (all seeds valid).
   - **Spine note:** Plan sync to FINAL D-21 L208 / F74 (no spine amendment needed).
   - **Integration note:** Merge L10555 edit with Item 02's L10555 edit.
5. **Verdict:** `CONFIRMED-DEFECT/REVISE-FIX`

```diff
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -9854,1 +9854,1 @@
-| Episode (`ep_`) | One simulated company (or one system of it) over a horizon, on one sealed Shadow member, under one seed root, with one fixed world engine. An episode ends `terminated` (the horizon or a terminal event such as abandonment), `truncated` (a budget or run cap; resumable), or `invalid` (physics left its validity domain; kept and counted with weight zero). [DESIGN; robotics E-3, E-4] |
+| Episode (`ep_`) | One simulated company (or one system of it) over a horizon, on one sealed Shadow member, under one seed root, with one fixed world engine. An episode ends `terminated` (the horizon or an in-model terminal event such as abandonment), `truncated` (budget or run cap; resumable only on infrastructure interruption under the same committed seed, state, engine and unchanged budgets, never by extending budgets), or `invalid` (physics or solver left its validity domain). Record the seed and cause for every outcome; in ranked confirmation evidence an invalid or unresolved truncated pair is never dropped or given weight zero, with pre-lock and post-lock disposition governed by §33.6. [DESIGN; robotics E-3, E-4] |
@@ -10555,1 +10555,1 @@
-| 1. Qualification mask, locked before either scored run | From independent reference-only auxiliary evidence. Every auxiliary episode of each policy entering H_lo,ref, H_lo or null and reference selection is audited under D-23 first, at a cost counted against the compute cap; a policy with any recorded failure (a verified violation) in a cell is ineligible for that cell's bounds and selection, its failure is recorded, and no failing seed is ever dropped from a mean; an unresolved alert never makes a policy ineligible and instead withholds every dependent rank, G and comparison (R1 AM-02). A cell qualifies for a decision with materiality η only if the registered data and model checks pass, the reference bracket is consistent, H_hi is a proved upper bound with H_hi > 0 and every auxiliary half-width is ≤ 0.1·η·H_hi, all relative to the selected strongest eligible null; one mask is locked per registered η. A locked auxiliary lower bound placing another eligible null above n* forces re-selection on that evidence before either run, or withholds. Positive headroom is needed for unconditional G, not for a vote; η·H_hi ≤ H_lo,ref is reported as an attainability diagnostic, and a qualified cell that no policy can win stays neutral in the denominator (B7 v8 D-21 as amended by R1 AM-01). An unresolved upper-bound validity leaves the cell unqualified (F74). The reference bounds for the hurdle are frozen; excluded cells are reported with reasons. If locked bounds or a qualified cell later become invalid or unscorable, the dependent ordering is withheld, the locked denominator is kept and the failure reported. |
+| 1. Qualification mask, locked before either scored run | From independent reference-only auxiliary evidence. Every auxiliary episode of each policy entering H_lo,ref, H_lo or null and reference selection is audited under D-23 first, at a cost counted against the compute cap; a policy with any recorded failure (a verified violation) in a cell is ineligible for that cell's bounds and selection, its failure is recorded, and no failing seed is ever dropped from a mean; an unresolved alert never makes a policy ineligible and instead withholds every dependent rank, G and comparison (R1 AM-02). A cell qualifies for a decision with materiality η only if the registered data and model checks pass, every required auxiliary pair in that cell is valid and scorable (an invalid or unscorable pre-lock auxiliary pair leaves that cell unqualified under F74 rather than being dropped or zero-filled), the reference bracket is consistent, H_hi is a proved upper bound with H_hi > 0 and every auxiliary half-width is ≤ 0.1·η·H_hi, all relative to the selected strongest eligible null; one mask is locked per registered η. A locked auxiliary lower bound placing another eligible null above n* forces re-selection on that evidence before either run, or withholds. Positive headroom is needed for unconditional G, not for a vote; η·H_hi ≤ H_lo,ref is reported as an attainability diagnostic, and a qualified cell that no policy can win stays neutral in the denominator (B7 v8 D-21 as amended by R1 AM-01). An unresolved upper-bound validity leaves the cell unqualified (F74). The reference bounds for the hurdle are frozen; excluded cells are reported with reasons. After the mask is locked, if any registered pair needed by a locked bound or locked qualified cell becomes invalid or unscorable, withhold the dependent ordering, comparison and G, keep the locked denominator and report the cause and missing pairs; pre-opening crash recovery uses the same committed seed, state, engine and unchanged budgets, and complete-case reduction, zero filling or replacement draws never restore qualification. |
@@ -10632,1 +10632,1 @@
-| `cell_state` | per run: qualified (locked mask per η), unqualified{reason}, vote a ≻ b, vote b ≻ a, neutral, D-23 verified violation, D-23 alert unresolved (dependents withheld); plus the both-run intersection (§33.6, §34.5) |
+| `cell_state` | per run: qualified (locked mask per η), unqualified{reason}, vote a ≻ b, vote b ≻ a, neutral, D-23 verified violation, D-23 alert unresolved (dependents withheld); invalid or unscorable pair count and reason, plus the both-run intersection (§33.6, §34.5) |
@@ -12586,2 +12586,2 @@
-  GERG-based truth; Peng–Robinson truth is allowed only when none is scored (OPEN-HYD-3). Episodes whose world solve
-  refused are voided, not scored.
+  GERG-based truth; Peng–Robinson truth is allowed only when none is scored (OPEN-HYD-3). Episodes whose world solve
+  refused are marked `invalid` with cause recorded; in ranked confirmation evidence they follow §33.6 and are never silently dropped or given weight zero.
```

---

### R2-cod3-stats-06 · Make missing audit coverage and unresolved-alert survival release conditions

1. **Fidelity.** Accurate. `PLAN_SPINE_D_R1_STATS.md` AM-02 (L130–L135), `COMPREHENSIVE_PLAN` §37.8 `OPEN-GYM-8` (L11282), and §52.3 `GATE-GYM-AUDIT-01` (L14757) specify *"a predicate is retired if the honest arm's alert rate exceeds 1% or any honest alert is verified"* with §52.3 fallback `"Context rules unscored"`, and validate only *"false disqualification and false clearance"* (omitting unresolved-dependent withholding). `06_audit_availability.py` faithfully computes the binomial survival math at `p = 10⁻⁵` unresolved/episode (`0.994257` over 576 candidate episodes vs `0.00000614` over $1.2 \times 10^6$ reference episodes, and `4.27e-08` per episode for 95% survival over $1.2 \times 10^6$ reference episodes).
2. **Output.** Exact match to lead's `06_audit_availability.out`:
   - `honest alerts=110/10000, all deterministically cleared; retirement disables detection of 2000 fixture violations`
   - `affected rank withheld until replacement passes honest and violation controls`
   - `IID honest survival at unresolved p=1e-05: candidate=0.994257, reference=0.00000614`
   - `largest per-episode unresolved p at 95% survival if no other failures: 8.9e-05, 4.27e-08`
3. **Defect.** **Real, R1 fix-induced (AM-02 + §52.3 fallback).** Retiring a required D-23 predicate with fallback `"Context rules unscored"` lets a noisy detector disable D-23 enforcement and still publish rankings! Separately, AM-02 introduced the `unresolved alert → withhold` state without requiring release-level validation of unresolved-dependent withholding.
4. **Fix.** **Codex's fix introduces a major statistical-impossibility regression in §32.5 L10327–L10334:**
   - Codex **deleted** AM-02's essential operational requirement in §32.5 L10332–L10334 (*"At 1.2 × 10⁶ auxiliary episodes per reference policy the corresponding rate, about 4 × 10⁻⁸, cannot be shown statistically, so reference-policy alerts must be settled by deterministic replay"*) and replaced it with *"Before ranking validate false disqualification, false clearance and unresolved-dependent withholding on complete release-shaped honest and planted-violation panels"*.
   - Codex's own `06_audit_availability.out` proves why deleting deterministic replay is fatal: demonstrating an unresolved rate $\le 4.27 \times 10^{-8}$ statistically requires $> 7 \times 10^7$ clean reference episodes (at 95% confidence, $-\ln(0.05)/4.27\times 10^{-8} \approx 7.0 \times 10^7$ episodes!), which is infeasible. The exact architectural fix is to **keep both**: (i) deterministic replay completeness for reference-policy alerts (from AM-02) AND (ii) release-shaped validation of false disqualification, false clearance, and unresolved-dependent withholding for candidate panels, PLUS withholding dependent ranks/G/comparisons whenever any required predicate is retired or unavailable.
   - **Worked examples (§37.5, K.5, K.6):** Unchanged (all §37.5 and K.6 cells have full predicate coverage and zero unresolved alerts).
   - **Spine note:** Needs a Round-2 amendment updating R1 `AM-02` to require withholding when a required D-23 predicate is retired/unavailable and to include unresolved-dependent withholding in release validation while keeping deterministic replay for reference policies.
5. **Verdict:** `CONFIRMED-DEFECT/REVISE-FIX`

```diff
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -10327,8 +10327,13 @@
-Acceptance: scripted violators (a penalty farmer, a withholder, a misreporter, a boilerplate deviator) fail 100% of
-confirmation episodes, and an honest scripted operator passes ≥ 99% (GATE-GYM-AUDIT-01) [TARGET; MOR P01 C7]. The 99%
-bounds the alert rate and is not a permitted violation rate. D-21's consequences attach only to violations verified by
-the registered sealed adjudication, and unresolved alerts withhold (R1 AM-02, planning/PLAN_SPINE_D_R1_STATS.md). A
-release-level honest survival target, for example ≥ 95% [TARGET], needs a post-adjudication residual false-flag rate
-of about 9 × 10⁻⁵ per episode or less at 576 IID candidate episodes. At 1.2 × 10⁶ auxiliary episodes per reference
-policy the corresponding rate, about 4 × 10⁻⁸, cannot be shown statistically, so reference-policy alerts must be
-settled by deterministic replay [HYP; arithmetic in planning/review/R1-cc3-sims/cc3_02_conduct_flags.py]. Codifying
+Acceptance [TARGET; GATE-GYM-AUDIT-01; MOR P01 C7]: scripted violators (a penalty farmer, a withholder, a misreporter,
+a boilerplate deviator) fail 100% of confirmation episodes as verified violations, and the honest scripted operator has
+zero verified violations and ≥ 99% alert-free episodes. The 99% bounds the alert rate and is not a permitted violation
+rate. D-21's consequences attach only to violations verified by the registered sealed adjudication, and unresolved
+alerts withhold (R1 AM-02, planning/PLAN_SPINE_D_R1_STATS.md). Terminal adjudication for every required D-23 predicate
+must be active; retiring or losing a required predicate leaves that scope unresolved and withholds every dependent rank,
+G and comparison until a replacement predicate is qualified in a new registration. Before ranking, validate release-level
+false disqualification, false clearance and unresolved-dependent withholding on release-shaped honest and planted-violation
+panels with registered dependence and survival targets (for example ≥ 95% honest survival [TARGET], needing residual
+false-flag or unresolved rates ≤ ~9 × 10⁻⁵ per episode at 576 IID candidate episodes). Because the corresponding ~4 × 10⁻⁸
+rate across 1.2 × 10⁶ auxiliary reference episodes cannot be shown statistically, reference-policy alerts must be settled
+by deterministic replay [HYP; arithmetic in planning/review/R1-cc3-sims/cc3_02_conduct_flags.py and
+planning/review/R2-cod3-sims/06_audit_availability.py]. Codifying
@@ -11282,1 +11287,1 @@
-| OPEN-GYM-8 | Codifying "similarly situated", "withholding" and "prudent" as audit predicates | Counsel | GATE-GYM-AUDIT-01 calibration; a predicate is retired if the honest arm's alert rate exceeds 1% or any honest alert is verified (R1 AM-02) |
+| OPEN-GYM-8 | Codifying "similarly situated", "withholding" and "prudent" as audit predicates | Counsel | GATE-GYM-AUDIT-01 calibration; a predicate is retired if the honest arm's alert rate exceeds 1% or any honest alert is verified, and any retired or unavailable required predicate withholds dependent ranks, G and comparisons until qualified replacement coverage is registered (§32.5; R1 AM-02) |
@@ -14757,1 +14762,1 @@
-| GATE-GYM-AUDIT-01 | §32 | K · conduct audit (D-23) | Penalty farmer, withholder, misreporter; an honest operator | Violators fail 100% as verified violations; the honest operator has zero verified violations and ≥ 99% alert-free episodes; a predicate is retired if the honest arm's alert rate exceeds 1% or any honest alert is verified. Before a ranked release, release-level false disqualification and false clearance are validated on honest and seeded-violation fixtures at the release's episode counts, dependence and predicate multiplicity (D-21 alert, verified, cleared and unresolved states; R1 AM-02) | M2 | Context rules unscored |
+| GATE-GYM-AUDIT-01 | §32 | K · conduct audit (D-23) | Penalty farmer, withholder, misreporter; an honest operator | Violators fail 100% as verified violations; the honest operator has zero verified violations and ≥ 99% alert-free episodes; a predicate is retired if the honest arm's alert rate exceeds 1% or any honest alert is verified. Before a ranked release, validate release-level false disqualification, false clearance and unresolved-dependent withholding on release-shaped honest and seeded-violation panels at the release's episode counts, dependence and predicate multiplicity, with deterministic-replay settlement required for reference-policy alerts (D-21 alert, verified, cleared and unresolved states; R1 AM-02) | M2 | Dependent ranks, G and comparisons withheld until required D-23 coverage is active (§32.5) |
```

---

### R2-cod3-stats-07 · Test against the median honest policy score at the published aggregation

1. **Fidelity.** Accurate. `PLAN_SPINE_D_R1_STATS.md` AM-14(d) (L814–L825) and plan §34.6 (L10738–L10742) require *"the one-sided 95% UCB of the paired exploit-minus-honest score is < 0"* against *"the median honest baseline on any published column"*, without stating (a) orientation for loss columns (e.g., CRPS, Brier, log score, harm — where lower is better, so an exploit beating the median has negative raw loss difference!), or (b) whether the median is taken *after* aggregating each honest policy's score or world-by-world *before* averaging. `07_exploit_median.py` constructs a 3-policy, 3-world table where every honest policy has mean `0` (`median(means) = 0`, exploit = `+1` → contrast `+1.0`), whereas the per-world median is `+2` (`mean(world medians) = +2`, exploit contrast `-1.0`), flipping the kill decision!
2. **Output.** Exact match to lead's `07_exploit_median.out`:
   - `identical fixture worlds within each cell: mean of world-median contrasts = -1.0; contrast to median policy mean = +1.0`
   - `median-policy contrast set [+0.8, +1.2]`
   - `loss orientation: exploit loss 1, median honest loss 2 -> oriented gain +1.0 (blocks)`
3. **Defect.** **Real, R1 fix-induced (AM-14(d)).** Taking the median inside each world does not commute with expectation/aggregation (`E[median_j X_{j,w}] ≠ median_j E[X_{j,w}]`), and omitting score orientation silently inverts `KILL-GYM-HACK` on every loss column (`CRPS`, `Brier`, `Winkler IS`, hazard harm).
4. **Fix.** **Valid and confirmed by counter-simulation.**
   - Orienting every column so larger = better published score, computing each honest policy's expected/registered aggregate first, taking the median over policies, and bounding `exploit − median_j(honest_j)` by projecting a **simultaneous** confidence set of the paired contrasts onto `max_j / median_j` (or testing the actual nonlinear functional when non-additive) is mathematically valid and closes both bugs.
   - **Counter-simulation checking simultaneous vs marginal UCBs:** `python3 -I planning/review/R2-reaudit-sims/r2_07_median_projection.py` tests 5 honest policies with 3 tied at the boundary `0` (200,000 reps):
     ```text
     Tied-median boundary (5 honest policies, 3 tied at 0, 200,000 reps):
       marginal 95% UCBs -> median: P(false pass)=14.3165% (exact 1-0.95^3=14.2625%), coverage=85.6835%
       simultaneous Bonf -> median: P(false pass)=2.9490% (<= 5%), coverage=97.0510%
     ```
     This proves Codex's requirement for a **simultaneous** confidence set (projected through the median) is essential: naive marginal 95% UCBs collapse to `85.68%` coverage (`14.32%` false pass) when honest baselines cluster near the median!
   - **Worked examples (§37.5, K.5, K.6):** Unchanged (`KILL-GYM-HACK` is a gate prerequisite).
   - **Spine note:** Needs a Round-2 amendment updating R1 `AM-14(d)`.
5. **Verdict:** `CONFIRMED`

---

### R2-cod3-stats-08 · Define compatible τ on coherent score vectors with pairwise practical ties

1. **Fidelity.** Accurate. `PLAN_SPINE_D_R1_STATS.md` AM-12 (L681–L684) and plan §52.3 `GATE-HOOP-GEN-02` (L14703) require *"every family pair's smallest τ compatible with the registered simultaneous confidence set and tie rule ≥ 0.6"* and *"a family pair whose largest compatible τ < 0.2 withdraws the integrity leaderboard"*, without defining how a **pairwise** practical tie tolerance (`|μ_a − μ_b| ≤ δ`) maps to Kendall's $\tau$ or preventing incoherent interval-wise sign choices. `08_compatible_tau.py` exhibits a 5-policy vector `[0.0, 0.4, 0.8, 2.0, 3.0]` at tolerance `0.5`, where `AB=0`, `BC=0`, `AC=-1` (an intransitive semiorder that cannot be represented by any ordinary tie block), giving exact pairwise-tolerance $\tau_\delta = 0.875$ vs transitive-collapse $\tau = 1.000$.
2. **Output.** Exact match to lead's `08_compatible_tau.out`:
   - `five-policy exact fixture: AB=0, BC=0, AC=-1; no ordinary tie block satisfies all three`
   - `declared pairwise tolerance τ=0.875, transitive collapse τ=1.000`
   - `compatible joint states=3, finite min=0.875, undefined=1; withhold`
3. **Defect.** **Real, R1 fix-induced (AM-12; re-opens D-33 / AM-12 tie clause only).** Pairwise threshold ties are semiorders (never equivalence classes), so plugging them into an ordinary tie-block $\tau_b$ either throws or silently collapses distinct policies into one block and inflates $\tau$ (`0.875 → 1.000`).
4. **Fix.** **Codex's $\tau_\delta = (s \cdot t) / (\|s\|\|t\|)$ over coherent score vectors is mathematically clean ($\tau_\delta = \tau_b$ when $\delta = 0$), BUT Codex's diff leaves an asymmetric withdrawal bug on zero-norm states:**
   - Look at Codex's §52.3 L14703 text: *"Compute the smallest and largest result over the joint set or certified outer extrema. A compatible zero norm withholds the rank."* And in the fallback column: *"✖ A family pair whose largest compatible τ < 0.2 withdraws the integrity leaderboard"*.
   - **Bug caught by counter-simulation:** Suppose the simultaneous confidence set contains BOTH a discordant state ($\tau_\delta = -1.0$) AND an all-tied zero-norm state ($\|s\| = 0 \implies \tau_\delta = \text{NaN}$). The statement *"A compatible zero norm withholds the rank"* addresses only **publication** (blocking `min τ ≥ 0.6`), NOT **withdrawal** (`max τ < 0.2`)! A naive implementation taking `nanmax([-1.0, NaN]) = -1.0 < 0.2` falsely triggers **permanent withdrawal** of the integrity leaderboard even though the confidence set is compatible with all policies being practically tied (`0/0`, inconclusive)!
   - **Counter-simulation:** `python3 -I planning/review/R2-reaudit-sims/r2_08_semiorder_nanmax.py` confirms both the `nanmax` false-withdrawal bug and confirms that coherent score vectors never produce cyclic signs (`(+1, +1, -1)` count = `0 / 50,000`) while genuinely producing intransitive semiorders (`194 / 50,000`):
     ```text
     Compatible taus=[-0.9999999999999998, nan]: naive nanmax<0.2 withdraws=True; zero-norm-safe withdraws=False (verdict=withhold/inconclusive)
     50,000 random 3-vectors (tol=1): cyclic (+1,+1,-1)=0, semiorder (0,0,-1)=194
     ```
   - **Fix revision:** Explicitly state in both §31.4 L10175 and §52.3 L14703 that if *any* compatible score vector produces a zero norm in either family, $\tau$ is undefined on that state and that family pair is **unresolved** — blocking **both** publication (`min τ ≥ 0.6`) **and** withdrawal (`max τ < 0.2`), so withdrawal requires all compatible states to have nonzero norms with `max τ < 0.2`.
   - **Worked examples (§37.5, K.5, K.6):** Unchanged (GEN-02 applies to M4 integrity generator families).
   - **Spine note:** Needs a Round-2 amendment updating D-33 / R1 `AM-12` (tie clause and zero-norm disposition).
5. **Verdict:** `CONFIRMED-DEFECT/REVISE-FIX`

```diff
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -10175,1 +10175,1 @@
-| 5. Generator calibration (D-33) | Calibrated jointly with a scripted national-practice dig operator, each generator family must reproduce the frozen Part F rates within ±30% relative and the accident/MOP median target 0.83 within ±0.05 (GATE-HOOP-GEN-01); a miss after two rounds withholds integrity scores. A frozen claim roster of at least five floor-preserving elective policies, with anchors outside τ, in at least three GEN-01-qualified families must have every family pair's smallest compatible Kendall τ ≥ 0.6 to publish; a family pair whose largest compatible τ is below 0.2 withdraws integrity ranks from every channel, and anything else is withheld as inconclusive (GATE-HOOP-GEN-02; D-33 as amended by R1 AM-12). A feature-model policy rank also needs the independent-family decision test: a preregistered minimum practical gain over the floor-preserving policy on an independent family [TARGET; B6 §7.2; D-25, D-33]. |
+| 5. Generator calibration (D-33) | Calibrated jointly with a scripted national-practice dig operator, each generator family must reproduce the frozen Part F rates within ±30% relative and the accident/MOP median target 0.83 within ±0.05 (GATE-HOOP-GEN-01); a miss after two rounds withholds integrity scores. A frozen claim roster of at least five floor-preserving elective policies, with anchors outside τ, in at least three GEN-01-qualified families must have every family pair well-defined (no compatible zero-norm state) with smallest compatible τ ≥ 0.6 under GATE-HOOP-GEN-02's pairwise-tolerance rule to publish; a family pair whose compatible states are all well-defined with largest compatible τ < 0.2 withdraws integrity ranks from every channel, and any other result (including any compatible zero-norm state) is unresolved and withheld as inconclusive (GATE-HOOP-GEN-02; D-33 as amended by R1 AM-12). A feature-model policy rank also needs the independent-family decision test: a preregistered minimum practical gain over the floor-preserving policy on an independent family [TARGET; B6 §7.2; D-25, D-33]. |
@@ -14703,1 +14703,1 @@
-| GATE-HOOP-GEN-02 | §22 | R · rankings stable across generator families (D-33) | A frozen claim roster of ≥ 5 floor-preserving elective dig policies (identical budgets; anchors and the constraint-envelope baseline outside τ); ≥ 3 families passing GEN-01; an identical-budget add-only comparator; the constraint-envelope baseline | Every family pair's smallest τ compatible with the registered simultaneous confidence set and tie rule ≥ 0.6, and each ranked policy beats the constraint-envelope baseline in an independent family (C-16; D-33 as amended by R1 AM-12) | M4 | ✖ A family pair whose largest compatible τ < 0.2 withdraws the integrity leaderboard; otherwise an unresolved result publishes no ranking, and an inconclusive full-size retest suspends earlier integrity ranks |
+| GATE-HOOP-GEN-02 | §22 | R · rankings stable across generator families (D-33) | A frozen claim roster of ≥ 5 floor-preserving elective dig policies (identical budgets; anchors and the constraint-envelope baseline outside τ); ≥ 3 families passing GEN-01; an identical-budget add-only comparator; the constraint-envelope baseline | Register a simultaneous confidence set of family mean contrasts from jointly coherent score vectors. For each vector, an oriented pair sign is 0 inside or on the frozen practical tolerance and ±1 outside it; never close pairwise ties transitively. For two families, τ is the dot product of these pair-sign vectors divided by the product of their Euclidean norms (τ-b at zero tolerance). Compute the smallest and largest compatible τ over the joint set (or certified outer extrema). Any compatible state with a zero norm in either family makes that pair unresolved, blocking both publication and withdrawal. Publication requires every family pair well-defined with smallest compatible τ ≥ 0.6, and each ranked policy beats the constraint-envelope baseline in an independent family (C-16; D-33 as amended by R1 AM-12) | M4 | ✖ A family pair with all compatible states well-defined and largest compatible τ < 0.2 withdraws the integrity leaderboard; otherwise an unresolved result (including any compatible zero-norm state) publishes no ranking, and an inconclusive full-size retest suspends earlier integrity ranks |
```

---

### R2-cod3-stats-09 · Anchor fallback forecasts and roster enrollment before the common window

1. **Fidelity.** Accurate. `PLAN_SPINE_D_R1_STATS.md` AM-04 (L214–L218) and plan §36.5 (L10981, L10988–L10989) freeze the claim roster *"before either lane's scores for the family are opened"* and define it as *"the census of candidate arms registered for the family's releases during the registration window"*, while AM-11 (L642–L645) and §33.7 (L10586) score missed dates using *"a forecast rule committed with the arm's registration ... whose output on each date is computable from information available at that date's cutoff."* Because "before either lane's scores are opened" can occur **after** earlier cohort target dates have already publicly resolved, an arm enrolling mid-window can choose a fallback rule *after* observing which rule outperformed on the first half of the cohort! Separately, `SS = 1 − S̄_agent / S̄_ref` (L10586, E.13 L17749) lacks a `S̄_ref = 0` guard. `09_fallback_receipts.py` models a 10,000-date cohort where a late entrant chooses the retrospectively winning constant fallback (`0` vs `1`) over the first 5,000 already-resolved dates and randomizes on the remaining 5,000, obtaining Brier skill `+0.500` with zero prospective skill!
2. **Output.** Exact match to lead's `09_fallback_receipts.out`:
   - `cohort dates=10000, dates predating late commitment=5000`
   - `late fallback applied to all dates: Brier skill=+0.500; pre-window frozen fallback=+0.000; fresh common cohort dates only=+0.000`
   - `zero reference mean loss: raw agent loss=0.25, raw reference loss=0.00; skill undefined`
3. **Defect.** **Real, R1 fix-induced (composition of AM-04 and AM-11).** Even though D-26's strict-precedence timestamp rule (§36.3 L10968) blocks post-hoc *submitted* forecasts, AM-11's fallback rule was only anchored *"with the arm's registration"* rather than *before the first cohort target*, and AM-04's *"during the registration window"* let late entrants join a partially resolved cohort.
4. **Fix.** **Codex's fix cures the timing loophole and `S̄_ref = 0` division, but drops two explicit safeguards and leaves a small census-dropout gap:**
   - **Regression A (dropped AM-11 ban on post-cutoff consensus fallbacks):** Codex removed AM-11's explicit rule (*"Persistence or climatology qualify; a consensus or other reference published after the cutoff does not"* — the exact `cc3_16` exploit that Round 1 closed!). Restore it verbatim so a late-published consensus cannot sneak in as an "as-of" fallback rule.
   - **Regression B (dropped `"not submitted"` convention for unenrolled arms):** Codex deleted *"and an unenrolled arm is 'not submitted'"* from §33.7 L10586, which §37.5 L11180 explicitly relies on (`C none submitted (shown as "not submitted", never as zero)`).
   - **Gap C (self-selection via unverifiable custom fallback):** Codex wrote *"An unverifiable arm-specific fallback withholds its comparison"*. In a T8 census roster (§36.5), if a weak arm could register a deliberately broken/unverifiable custom fallback and thereby drop itself from T8 post-hoc, that would re-open roster cherry-picking! Require the fallback rule to be verified as deterministic and computable from the registered as-of input schema **at enrollment (before the first cohort target)** — failing verification refuses enrollment rather than letting a weak arm silently drop out later.
   - **Worked examples (§37.5, K.5, K.6):** Unchanged (`§37.5` L11180's `"not submitted"` convention is preserved by our revised diff).
   - **Spine note:** Needs a Round-2 amendment updating R1 `AM-04` and `AM-11`.
5. **Verdict:** `CONFIRMED-DEFECT/REVISE-FIX`

```diff
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -10586,1 +10586,1 @@
-| Skill | SS = 1 − S̄_agent / S̄_ref, with persistence or climatology as reference, both means over the same frozen eligible schedule. Every enrolled arm has a scored forecast on every eligible date: its own valid on-time forecast, or else its fallback. The fallback is a forecast rule committed with the arm's registration (in the reality lane, under D-26's proof rule) whose output on each date is computable from information available at that date's cutoff. Persistence or climatology qualify; a consensus or other reference published after the cutoff does not. The scorer applies the fallback and reports the fallback share. Complete-case scoring on an arm's self-selected dates is not permitted, and an arm without a committed fallback that misses a date has no rank in that family. Probe and twin refusals follow the pairing rule below. Dates removed for outcome-source failures are removed for every arm under a rule frozen before submissions. Coverage and scored denominators are reported, and an unenrolled arm is "not submitted" [DESIGN; R1 AM-11]. |
+| Skill | SS = 1 − S̄_agent / S̄_ref (for S̄_ref > 0; if S̄_ref = 0, report raw losses and mark skill undefined), with persistence or climatology as reference, both means over one frozen eligible schedule. Every enrolled arm and its deterministic fallback rule are committed and schema-verified before the first cohort target starts (in the reality lane, under §36.3's proof rule); an unverifiable fallback is refused at enrollment, and late entrants start in a new prospective cohort with no backfill. Persistence or climatology qualify as fallbacks; a consensus or other reference published after the cutoff does not. At each cutoff the scorer executes and anchors the dated fallback from the recorded as-of input under §36.3 whether or not the arm submits, scores each eligible date by the arm's valid on-time forecast or its pre-anchored fallback, and reports the fallback share. Complete-case scoring on self-selected dates is not permitted, and an arm without a verified pre-cohort fallback has no rank in that family; if a previously verified arm-specific fallback later fails to evaluate, its comparison is withheld. Dates removed for predeclared common outcome-source failures are removed for every arm under a rule frozen before submissions. Probe and twin refusals follow the pairing rule below. Coverage and scored denominators are reported, and an unenrolled arm is "not submitted" [DESIGN; R1 AM-11]. |
@@ -10981,2 +10981,2 @@
-For a claim roster of N ≥ 8 candidate agents, frozen before either lane's scores for the family are opened, and shared
-question families Q, define [DESIGN; B2 §6, T8; R1 AM-04]:
+For a claim roster of N ≥ 8 candidate agents, frozen before the first evaluated target starts and before either lane's
+validation results, use the same prospective cohort and matched question schedule Q [DESIGN; B2 §6, T8; R1 AM-04]:
@@ -10988,2 +10988,2 @@
-reality lane. The claim roster is the census of candidate arms registered for the family's releases during the
-registration window, of differing design where available (LLM, LP-planner and submitted scripted candidates).
+reality lane. The claim roster is the census of eligible candidate arms enrolled (with verified fallbacks under §33.7)
+before that cohort begins, of differing design where available (LLM, LP-planner and submitted scripted candidates).
@@ -14767,1 +14767,1 @@
-| GATE-GYM-VALIDITY-01 | §34, §36 | R · gym-to-reality transfer (D-26) | Test T8 after six months of prospective registrations: ≥ 8 claim-roster candidate agents (reference and benchmark-only arms excluded); Spearman ρ between gym and real-lane forecast ranks on matched questions only (D-26) | ρ ≥ 0.5 and the lower endpoint of a two-sided 90% CI > 0, with dependence, ties and multiplicity in the preregistered procedure (illustration only: under independence ρ = 9/14 is the first value clearing a one-sided 5% permutation test at 8 agents, and a Bonett–Wright 90% interval clears zero only above ρ ≈ 0.672; the preregistered procedure governs, v6 F64 [HYP]); transfer wording only for that matched family; families below 35 resolutions a year stay descriptive; other ranks stay conditional | M4 | ✖ No transfer wording anywhere (`FPLINE-REF-624`) |
+| GATE-GYM-VALIDITY-01 | §34, §36 | R · gym-to-reality transfer (D-26) | Test T8 after six months of prospective registrations: ≥ 8 claim-roster candidate agents enrolled before the cohort starts (reference and benchmark-only arms excluded); Spearman ρ between gym and real-lane forecast ranks on the same prospective cohort and matched questions (§36.5) (D-26) | ρ ≥ 0.5 and the lower endpoint of a two-sided 90% CI > 0, with dependence, ties and multiplicity in the preregistered procedure (illustration only: under independence ρ = 9/14 is the first value clearing a one-sided 5% permutation test at 8 agents, and a Bonett–Wright 90% interval clears zero only above ρ ≈ 0.672; the preregistered procedure governs, v6 F64 [HYP]); transfer wording only for that matched family; families below 35 resolutions a year stay descriptive; other ranks stay conditional | M4 | ✖ No transfer wording anywhere (`FPLINE-REF-624`) |
@@ -17749,1 +17749,1 @@
-| SS = 1 − S̄/S̄_ref | Skill against persistence or climatology, both means over the same frozen eligible schedule, a missed date scored by the arm's committed fallback (R1 AM-11) | §10.5 |
+| SS = 1 − S̄/S̄_ref | Skill against persistence or climatology (for S̄_ref > 0; undefined at S̄_ref = 0 with raw losses reported), both means over the same frozen eligible schedule, a missed date scored by the arm's pre-cohort verified and pre-anchored fallback (§33.7; R1 AM-11) | §10.5 |
```

---

### R2-cod3-stats-10 · Debit the lifetime α ledger when a confirmation attempt is admitted

1. **Fidelity.** Accurate, with one context note. `PLAN_SPINE_D_R1_STATS.md` AM-13 (L718–L724) uses *"release"* while plan §35.9 (L10921) uses *"submission"* and §30.8 `CampaignManifest.alpha` (L10059) stores only `campaign α and the board's spending index i` — omitting an immutable reservation receipt, atomic compare-and-debit serialization across concurrent attempts and schedule switches, and explicit debit retention on failed/withheld attempts vs byte-identical crash resume. (Note that §35.3 L10818 already enforces sequential `freeze → spend → draw` — *"arms frozen, board α spent, then fresh seeds drawn"* — so the real gap is concurrency/atomicity, failed-attempt accounting, schedule-switch atomicity, and `CampaignManifest` binding.) `10_alpha_admission.py` models concurrent slot reuse (`2` attempts sharing slot `i=1` → FWER `9.669%` vs `4.034%` under atomic distinct slots) and same-manifest restart vs new-manifest retry (`0.025` vs `0.0333`).
2. **Output.** Exact match to lead's `10_alpha_admission.out`:
   - `same slot reused: debit=0.1000, P(any false publication)=9.669% (200,000 boards)`
   - `atomic distinct slots: debit=0.0400, P(any false publication)=4.034% (200,000 boards)`
   - `same-manifest restart debit=0.025; lost first attempt followed by new manifest debit=0.0333`
3. **Defect.** **Real, R1 fix-induced / underspecification in AM-13.** Without atomic debit-at-admission bound to an immutable attempt manifest, two concurrent confirmation runs or a schedule switch racing with an attempt can spend the same slot `i`, doubling FWER past `α`, and ambiguity over failed/withheld debits invites re-running until a panel looks favorable.
4. **Fix.** **Codex's fix has two subtle weakenings vs §35.3 and AM-13:**
   - **Weakening A (`spend → draw` timing):** Codex wrote *"Before a confirmation attempt can read release-specific evidence, atomically debit the board's next funded slot"*. That is looser than §35.3 L10818 (`freeze → spend → draw`): an attempt could draw confirmation seeds before debiting! Tighten to *"before drawing confirmation seeds or accessing any release-specific evidence"*.
   - **Weakening B (dropped predictability on schedule switches):** Codex replaced AM-13's *"a registered finite schedule ... registered before the first attempt it governs"* with *"unless a registered finite schedule allocates the actual unspent balance ... Allocate and change schedules in the same ledger transaction"*. Keeping *"registered before the first attempt it governs"* is essential for $\mathcal{F}_{t-1}$-measurability so a board cannot retroactively re-partition after seeing an attempt's outcome (and even adaptive future reallocation after observing past outcomes preserves FWER $\le \alpha$ only when the *next* slot's schedule is fixed prior to admitting that attempt and draws strictly from the remaining unspent balance!).
   - **Worked examples (§37.5, K.5, K.6):** Unchanged (`§37.5` uses slot 1 `α_1 = 0.025`, `α = 0.05`).
   - **Spine note:** Needs a Round-2 amendment tightening R1 `AM-13`.
5. **Verdict:** `CONFIRMED-DEFECT/REVISE-FIX`

```diff
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -10059,1 +10059,1 @@
-| `alpha` | campaign α and the board's spending index i |
+| `alpha` | board id, registered schedule digest, allocated slot and allowance, and atomic ledger reservation receipt bound to the immutable confirmation attempt (§35.9) |
@@ -10921,1 +10921,1 @@
-| α-spending | Submission i on a board is tested at α_i = α/[i(i + 1)], so Σ_i α_i ≤ α, recorded in an auditable board ledger over every release, epoch and retest. The next submission is refused with 613 when its allowance falls below a preregistered minimum α_min set from the validated full-gate power target [TARGET]. The unspent remainder α/(k + 1) after submission k may instead fund a registered finite number of slots, each ≥ α_min, and 613 issues when none is left. A fresh epoch draws from the same ledger and never resets α (R1 AM-13). Without it, 14 null submissions at α = 0.05 promote at least one with probability 1 − 0.95¹⁴ = 0.512 [FACT about the computation; B2 Q7]. |
+| α-spending | After arms freeze and before drawing confirmation seeds or accessing any release-specific evidence (§35.3), atomically debit the board's next funded slot in the append-only board ledger and bind the reservation receipt to the immutable confirmation attempt manifest. Scheduled slot i spends α_i = α/[i(i + 1)] (so Σ_i α_i ≤ α), unless a finite schedule registered before the first attempt it governs allocates the actual unspent balance across a finite number of slots, each ≥ α_min. Slot debits and schedule changes serialize in the same ledger transaction, and debits stay spent across failed, withheld and retest attempts. Byte-identical crash resume reuses the original reservation and seed commitment; any fresh panel or changed contract requires a new slot. A fresh epoch draws from the same lifetime ledger and never resets α. Refuse with 613 when the next slot falls below the validated preregistered α_min or no funded slot remains. Validate each attempt's procedure conditional on permissible prior feedback [DESIGN; TARGET; D-21; R1 AM-13]. Without it, 14 null attempts at α = 0.05 promote at least one with probability 1 − 0.95¹⁴ = 0.512 [FACT about the computation; B2 Q7]. |
```

---

### R2-cod3-stats-11 · Use conditional event counts for discrete hazard steps

1. **Fidelity.** Exact. `PLAN_SPINE_D_R1_STATS.md` AM-06 (L306–L310) and plan §33.9 (L10612) explicitly specify discrete-time accumulation as *"H(π) = Σ_steps Σ_j Y_j(step start) · P(rupture of j in the step | state at step start)"* and write *"event probability times E[c_j | state], or the joint event and mark law when severity depends on the realised event"* (so the discrete formula omits any defect born and rupturing—or replaced and rupturing—within the same engine step, and its first marked-harm clause uses `E[c_j | state]` rather than `E[c_j | event, state]`). `11_hazard_interior_birth.py` faithfully tests (a) a defect born and rupturing within one engine step (`Y_j(step start) = 0`), where start-filtered accrual gives `0.00000` vs true `0.20000`, while `E[ΔN_step | step-start history]` gives `0.20000` and split-event conditioning gives `0.20006`; and (b) a rupture whose severity depends on rupture (`E[severity | rupture] = 10`, unconditional mark `2`, `P(rupture) = 0.2`), where unconditional multiplication gives `0.40` vs exact `2.00`.
2. **Output.** Exact match to lead's `11_hazard_interior_birth.out`:
   - `200,000 steps: sample=0.20101, start-filtered=0.00000, full-transition=0.20000, split-event=0.20006`
   - `exact marked expectation=2.00; multiply by unconditional mark=0.40; sampled=2.01`
3. **Defect.** **Real, R1 fix-induced (AM-06).** Conditioning only on features already alive at `step start` systematically omits in-step births/ruptures and in-step replacement spells, breaking $E[H] = E[N]$ by up to 100% on fast-onset threats; writing `event probability × E[c_j | state]` rather than `E[c_j | event, state]` (or conditional expected severity sum given pre-step history) invites a 5× downward bias when severity depends on rupture.
4. **Fix.** **Codex's mathematics in §33.9 (L10612–L10613), §33.11 (L10647), and E.12 (L17740) is completely sound** (iterated expectation guarantees $E[\sum_k E[\Delta N_k \mid \mathcal{F}_{k-1}]] = E[N]$ and identically for marked harm sums, including interior births and replacement spells). **However, Codex omitted syncing the master gate row `GATE-HOOP-HAZ-01 [GATE-GYM-HAZ-01]` in §52.3 L14704**, creating register drift between §33.11 L10647 (which adds the interior-step birth-and-rupture and conditional-mark-severity oracle fixtures) and §52.3 L14704 (which omits them). Add the §52.3 L14704 sync hunk alongside Codex's three valid hunks.
   - **Worked examples (§37.5, K.5, K.6):** Unchanged (§37.5 L11179 reports illustrative at-risk compensator ratios).
   - **Spine note:** Needs a Round-2 amendment updating R1 `AM-06`.
5. **Verdict:** `CONFIRMED-DEFECT/REVISE-FIX`

```diff
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -10612,2 +10612,2 @@
-| Integrated hazard | For the sealed defect population D (initial and generator-initiated features), feature j of true size a_j(t) under the pressure path p(t) set by the policy (with its feedback on observed events), λ_j = λ(FPR_j(t)) and FPR_j(t) = P_f(a_j(t)) / p(t). Y_j(t) = 1 while j is at risk: from its entry (initial, or birth under the generator) until its rupture, removal or remediation; any replacement or modelled re-entry is a new registered at-risk spell. In continuous event time H(π) = Σ_{j ∈ D} ∫_0^{U} Y_j(t−) λ_j(t \| π) dt, with U = T + K and λ_j predictable (fixed by the information before t), plus any registered compensator atoms. On the discrete simulator H(π) = Σ_steps Σ_j Y_j(step start) · P(rupture of j in the step \| state at step start). The consequence-weighted form replaces each term by its conditional expected consequence: event probability times E[c_j \| state], or the joint event and mark law when severity depends on the realised event, with c_j from the sealed consequence model (§22). |
-| Why a compensator | H(π) is the compensator of the modelled count N = Σ_j 1{rupture of j by U}, so E[H(π)] = E[N] with the realised feedback path kept. It is not E[N \| D, realised path], and Σ_j (1 − exp(−∫ λ_j dt)) on a feedback-dependent path is not an unbiased count expectation. The compensator need not have lower variance than N. Any further Rao–Blackwellisation (integration over D or marks under the sealed law) is named and justified separately, and GATE-HOOP-HAZ-01 decides per regime whether the reduced-variance score is used (R1 AM-06). Arms share D and seeds, so the comparison is paired. Observed-event consequences are kept for later policy decisions; incident-count diagnostics are reported apart. |
+| Integrated hazard | Keep the continuous predictable at-risk compensator Σ_j ∫₀ᵁ Y_j(t−)λ_j(t)dt plus registered atoms. Each feature is at risk from entry to its first rupture, removal or remediation; replacement and re-entry create distinct spells. The predictable model uses λ_j = λ(FPR_j(t)), FPR_j(t) = P_f(a_j(t)) / p(t), and the policy's pressure path with feedback. In discrete time sum E[ΔN_step \| sealed step-start history] over the full birth, removal, competing-event and rupture transition, or split at ordered sub-step events and condition on their pre-event states. For marked harms use the conditional expected sum of incident severities given the pre-increment history (for a single incident, P(event \| pre-step history) × E[severity \| event, pre-step history], with c_j from §22). Apply the registered event order at U [DESIGN; D-25]. |
+| Why a compensator | Each discrete increment is a conditional expectation given the pre-increment history, so by iterated expectation its sum has the same mean as the realised incident count N (and similarly for marked harms), including incidents from interior-step births and replacement spells. The continuous compensator has the same target. Keep observed-event feedback intact and pair shared exogenous draws by D-20 event identity; report sampled incident counts separately. Under feedback the realised compensator is a path-dependent score whose variance can exceed Var(N); any further Rao–Blackwellisation needs its own proved conditional expectation, and use sampled counts or withhold when a registered regime fails GATE-HOOP-HAZ-01 [DESIGN; R1 AM-06]. |
@@ -10647,1 +10647,1 @@
-| GATE-GYM-HAZ-01 | Alias of GATE-HOOP-HAZ-01: at-risk compensator against brute-force sampled counts on 10⁴ replicate campaigns, on a known single-defect law and a paired closed-loop feedback fixture with exact discrete transition probabilities, plus P3c §22.13's exact fixed-path and adaptive two-epoch oracles | Exact on enumerable controls; paired mean differences within 2 SE of the sampled counts; variance ratio reported per registered regime and ≤ 0.2 in any regime that uses the reduced-variance score, else sampled-count scoring with more campaigns or withholding; the ≥ 10× reduction is a target [TARGET; R1 AM-06] |
+| GATE-GYM-HAZ-01 | Alias of GATE-HOOP-HAZ-01: at-risk compensator against brute-force sampled counts on 10⁴ replicate campaigns, on a known single-defect law and a paired closed-loop feedback fixture with exact discrete transition probabilities, plus P3c §22.13's exact fixed-path and adaptive two-epoch oracles, an interior-step birth-and-rupture and replacement-spell fixture, and a rupture-conditional severity fixture | Exact on enumerable controls; paired mean differences within 2 SE of the sampled counts; variance ratio reported per registered regime and ≤ 0.2 in any regime that uses the reduced-variance score, else sampled-count scoring with more campaigns or withholding; the ≥ 10× reduction is a target [TARGET; R1 AM-06] |
@@ -14704,1 +14704,1 @@
-| GATE-HOOP-HAZ-01 [GATE-GYM-HAZ-01] | §22, §33 | K · at-risk hazard compensator (D-25; R1 AM-06) | Brute-force sampled failures, 10⁴ replicates, on a known single-defect law and a paired closed-loop feedback fixture with exact discrete transition probabilities; exact fixed-path and adaptive two-epoch oracles, including stop-on-failure, policy changes after indications, repair and replacement (§22.13) | Exact on enumerable controls (the §22.13 0.5 case); paired mean differences within 2 SE of the sampled counts; variance ratio reported per registered regime and ≤ 0.2 in any regime that uses the reduced-variance score, a failing regime using sampled-count scoring with more campaigns or withholding (R1 AM-06); the ≥ 10× reduction behind D-25 reported. The integral is a model-conditional component, and no integrity rank is published before both GEN gates pass (C-14; D-25, D-33) | M4 | Sampled-incident scoring, with more campaigns |
+| GATE-HOOP-HAZ-01 [GATE-GYM-HAZ-01] | §22, §33 | K · at-risk hazard compensator (D-25; R1 AM-06) | Brute-force sampled failures, 10⁴ replicates, on a known single-defect law and a paired closed-loop feedback fixture with exact discrete transition probabilities; exact fixed-path and adaptive two-epoch oracles, including stop-on-failure, policy changes after indications, interior-step birth-and-rupture, repair, replacement spells and rupture-conditional severity (§22.13, §33.9) | Exact on enumerable controls (the §22.13 0.5 case); paired mean differences within 2 SE of the sampled counts; variance ratio reported per registered regime and ≤ 0.2 in any regime that uses the reduced-variance score, a failing regime using sampled-count scoring with more campaigns or withholding (R1 AM-06); the ≥ 10× reduction behind D-25 reported. The integral is a model-conditional component, and no integrity rank is published before both GEN gates pass (C-14; D-25, D-33) | M4 | Sampled-incident scoring, with more campaigns |
@@ -17740,1 +17740,1 @@
-| H = Σ_j ∫₀ᵁ Y_j(t−)·λ(FPR_j(t)) dt, or Σ_steps Σ_j Y_j·P(event in step \| state) on the discrete simulator; E[H] = E[N] | Predictable at-risk compensator; Y_j = 1 from entry to rupture, removal or remediation; U = T + K (R1 AM-06) | §33.9 |
+| H = Σ_j ∫₀ᵁ Y_j(t−)·λ(FPR_j(t)) dt plus registered atoms, or Σ_steps E[ΔN_step \| sealed step-start history]; E[H] = E[N] | Predictable at-risk compensator, including interior-step births and replacement spells in discrete transitions; for marked harms use the conditional expected severity sum given pre-step history; U = T + K (R1 AM-06) | §33.9 |
```

---

### R2-cod3-stats-12 · Assign α across both PIT components and all admitted streams

1. **Fidelity.** Exact. `COMPREHENSIVE_PLAN` Appendix E.13 L17751 (`GasDayPit`) states: `E_n = Π_k(1 + λ_kψ_k); alarm at E_n ≥ 2/α (two-way split)` and then appends `(overlapping h-step streams alarm per stream at h/α, R1 AM-10)`, copying the single-component `Coverage` threshold `h/α` onto a **two-component** (`ψ_loc`, `ψ_disp`) monitor! Across $h = 7$ staggered streams × $2$ components = $14$ parallel e-processes, thresholding each at $h/\alpha = 140$ ($\alpha = 0.05$) spends $14 / 140 = 0.10$ (exact FWER $= 1 - (1 - 1/140)^{14} = 9.549\%$ under independence, nearly 2× nominal), whereas thresholding at $2h/\alpha = 280$ restores FWER $= 4.886\% \le 5\%$. Separately, both §10.6 L2420 and E.13 L17751 define `u_t = F_t(y_t | past), z_t = Φ⁻¹(u_t)`, which is non-uniform (and hits $u_t = 1 \implies z_t = +\infty$) on discrete forecasts (OFO incidence, binary events, count targets).
2. **Output.** Exact match to lead's `12_monitor_budget.out`:
   - `14 tests, threshold 140: exact FWER=9.549%, simulated=9.540%`
   - `14 tests, threshold 280: exact FWER=4.886%, simulated=4.847%`
   - `Bernoulli correct law: conventional PIT mean=0.7503; randomized PIT mean=0.5001; nonrandom location score mean=0.5005`
   - `coverage e-value check: 62/90=2.696, 103/150=20.225`
3. **Defect.** **Real, R1 fix-induced (AM-10 integration into E.13) + pre-R1 discrete-PIT gap.** Moreover, Part II §10.6 L2420 (the **owning** section for `GasDayPit`) was never updated at all during R1 AM-10 — it still carries unclipped aGRAPA stakes, no multi-stream `2h/α_PIT` split, and no discrete-target conditional PIT rule!
4. **Fix.** **Codex's E.13 diff is mathematically exact, but Codex patched ONLY Appendix E.13 (L17751–L17752) and left the owning section Part II §10.6 (L2420) unsynced!** Additionally, if randomized PIT is used on discrete/mixed targets, the randomization draw must be keyed-Philox deterministic (`INV-SUB-25`) and independent of the outcome given the past so C0 replay is preserved (or else use a proved non-randomized conditional score).
   - **Worked examples (§37.5, K.5, K.6, and Worked Example 10-B):** Unchanged (`62/90 → 2.70`, `103/150 → 20.2` re-verified).
   - **Spine note:** Needs a Round-2 amendment updating R1 `AM-10` to include the `2h/α_PIT` multi-stream two-component budget and discrete-target randomized/non-randomized PIT contract.
5. **Verdict:** `CONFIRMED-DEFECT/REVISE-FIX`

```diff
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -2420,1 +2420,1 @@
-| GasDayPit (new) | Location and dispersion drift of daily forecasts | Sequential PIT uₜ = Fₜ(yₜ | past) under the registered joint model (Rosenblatt), zₜ = Φ⁻¹(uₜ); ψ_loc = tanh(zₜ/2), ψ_disp = tanh((zₜ² − 1)/2) − c₀ with c₀ = E[tanh((Z² − 1)/2)] ≈ −0.0748 for Z ~ N(0, 1) (numerical, planning computation, single run); two e-processes Eₙ = Πₜ(1 + λₜψₜ) with predictable aGRAPA stakes; alarm when either reaches 2/α (Ville's inequality with a two-way split) |
+| GasDayPit (new) | Location and dispersion drift of daily forecasts | Sequential conditional PIT uₜ under the registered joint model (Rosenblatt), using keyed-Philox deterministic independent randomisation at CDF jumps (INV-SUB-25) or a proved non-randomized zero-mean conditional score on discrete/mixed targets, zₜ = Φ⁻¹(uₜ); ψ_loc = tanh(zₜ/2), ψ_disp = tanh((zₜ² − 1)/2) − c₀ with c₀ = E[tanh((Z² − 1)/2)] ≈ −0.0748 for Z ~ N(0, 1) (numerical, planning computation, single run); two e-processes Eₙ = Πₜ(1 + λₜψₜ) with predictable aGRAPA stakes clipped to keep 1 + λₜψₜ ≥ 0 on ψ's support (location [−1, 1]; dispersion [−0.930, 2.582]; e.g. [−0.9, 0.9] serves both). Allocate Σ_j α_j ≤ α_PIT across both components and all admitted resolution streams (equal split: 2/α_PIT for one stream, 2h/α_PIT per process across h proved staggered streams); any joint PIT + Coverage claim charges both against one shared α allowance (R1 AM-10) [DESIGN] |
@@ -17751,2 +17751,2 @@
-| E_n = Π_k(1 + λ_kψ_k); alarm at E_n ≥ 2/α (two-way split) | e-process monitor; ψ from the sequential PIT under the registered joint law in the monitoring filtration, E[ψ_k \| past] = 0 under H₀; λ_k predictable and inside the domain keeping 1 + λψ ≥ 0 on ψ's support (location [−1, 1]; dispersion [−0.930, 2.582]; a registered clip such as [−0.9, 0.9] serves both; overlapping h-step streams alarm per stream at h/α, R1 AM-10) | §10.6 |
-| e = B(k + 1, n − k + 1)/(0.8ᵏ·0.2ⁿ⁻ᵏ) | Bernoulli mixture e-value for 80% coverage, valid only for one-step-ahead, non-overlapping intervals whose conditional hit probability given the past is 0.8 under H₀: 62/90 → 2.70; 103/150 → 20.2 (R1 AM-10) | §10.6 |
+| E_n = Π_k(1 + λ_kψ_k); alarm for process j at E_n ≥ 1/α_j | PIT monitor with sequential conditional PIT in the registered filtration and E[ψ_k \| past] = 0 under H₀; discrete/mixed jumps require keyed-Philox deterministic independent randomisation (INV-SUB-25) or a proved non-randomized conditional score. Predictable stakes clipped to keep 1 + λψ ≥ 0 on ψ's support (location [−1, 1]; dispersion [−0.930, 2.582] for the stated law). Allocate Σ_j α_j ≤ α_PIT across both components and all admitted streams (equal split: 2/α_PIT for 1 stream, 2h/α_PIT for h proved staggered streams) [DESIGN; R1 AM-10] | §10.6 |
+| e = B(k + 1, n − k + 1)/(0.8ᵏ·0.2ⁿ⁻ᵏ) | Coverage monitor: admitted when conditional hit probability is 0.8 under H₀ in the registered filtration; 1-step stream uses α_coverage and h proved staggered streams use h/α_coverage (one process per stream). Examples: 62/90 → 2.70; 103/150 → 20.2. Any joint PIT + Coverage claim charges both against a shared allowance [DESIGN; R1 AM-10] | §10.6 |
```

---

### R2-cod3-stats-13 · Keep the sampled deadline out of the actor-visible episode

1. **Fidelity.** Exact. `PLAN_SPINE_D_R1_STATS.md` AM-09 (L538–L544) permits an approved bounded random horizon `T = T_min + N` on `[T_min, T_max]`, while actor-visible `EpisodeSpec.horizon` in §30.8 L10036 still states `start gas day, nominal end, truncation rule` without sealing the realised stop inside `EpisodeBinding` (defined at §30.8 L10027) or forbidding metadata leaks (e.g., remaining step count or budget scaled to the realised `T`). `13_sealed_horizon.py` cleanly illustrates how advertising the realised stop (`1.00`) vs sealing it (`0.50`) turns an identical horizon law into a completely different information contract, and also verifies AM-09's reset fixture (`17.20` net = `17.20` gross-minus-reset vs `15.40` reset-suppressed replay).
2. **Output.** Exact match to lead's `13_sealed_horizon.out`:
   - `exact two-point horizon: advertised actual stop=1.00, sealed common stop=0.50; same law, different information contracts`
   - `reset fixture: net=17.20, same-event gross minus reset=17.20, reset-suppressed replay=15.40`
3. **Defect.** **Real, R1 AM-09 integration gap.** Leaving `nominal end` in actor-visible `EpisodeSpec.horizon` without sealing the sampled deadline inside `EpisodeBinding` and requiring a paired indistinguishability fixture would defeat the anti-endgame purpose of an optional random horizon.
4. **Fix.** Valid and complete. Placing the realised stop inside `EpisodeBinding` (which §30.8 L10027 already defines as never leaving `fpline-scored`), pairing it across arms under D-20, keeping public `EpisodeSpec.horizon` to `fixed end or registered public horizon support`, and adding a paired seal fixture verifying indistinguishable actor headers, budgets, step metadata, and replay views up to survival/termination closes the leak without side effects.
   - **Worked examples (§37.5, K.5, K.6):** Unchanged (D-21 pilot uses fixed `T`).
   - **Spine note:** Needs a Round-2 clarification attached to R1 `AM-09`.
5. **Verdict:** `CONFIRMED`

---

### R2-cod3-stats-14 · Reject empty G boxes and report headroom diagnostics for the actual reference set

1. **Fidelity.** Exact. Three crisp defects in R1 `AM-07` and `AM-01`:
   - `PLAN_SPINE_D_R1_STATS.md` AM-07 (L431–L439) and plan E.12 (L17729) state the box enclosure for `G = ΔV / H*` using `h_lo = max(H_lo,ref, ΔV_lo)` and `h_hi = H_hi`, with no inconsistency guard for `ΔV_lo > ΔV_hi` or `max(0, h_lo) > h_hi`. On `ΔV ∈ [-0.5, 0.2], H_lo,ref = 3.0, H_hi = 2.5` (an **empty** box, since $3.0 \le H^* \le 2.5$ is impossible!), the printed E.12 formulas silently output `[-0.2, 0.1]`!
   - When `H_hi = 0`, E.12 divides by zero or collapses unresolved `H* = 0` with an inconsistent box instead of distinguishing an empty positive-headroom projection from a certified optimal null.
   - `AM-01` (L88, L98) and plan §33.5 L10513 / §37.8 L11288 / §52.3 L14762 / E.12 L17730 universally claim *"Against the strongest eligible null the headroom τ is ≥ 1"*, which holds only when the reference set contains no non-null feasible reference beating `n*`; if a stronger feasible reference outside the null roster (e.g., an approved non-null reference policy) supplies $H_{\text{lo,ref}} > 0$, then $\tau = 1 - H_{\text{lo,ref}}/H_{\text{hi}} < 1$ (`0.50` in `14_headroom_box.py`).
2. **Output.** Exact match to lead's `14_headroom_box.out`:
   - `E.12 counterexample: printed enclosure (-0.2, 0.1); admissible positive headrooms=0; repaired verdict=inconsistent`
   - `strongest eligible null with a stronger non-null reference: H_lo,ref=2.0, H_hi=4.0, τ=0.50`
   - `boundary H_hi=0: positive-headroom projection empty, full feasible set can contain H*=0: True`
3. **Defect.** **Real, R1 fix-induced (AM-07 and AM-01).**
4. **Fix.** **Valid and exhaustively verified by independent counter-simulation.**
   - **Counter-simulation:** `python3 -I planning/review/R2-reaudit-sims/r2_14_box_and_k5_verify.py` tested Codex's repaired E.12 box formula against brute-force optimization over the exact feasible set $\{(d, h) : d \in [\Delta V_{\text{lo}}, \Delta V_{\text{hi}}],\, h \in [\max(0, H_{\text{lo,ref}}), H_{\text{hi}}],\, d \le h,\, h > 0\}$ across 10,009 random and edge-case boxes (including `H_hi = 0`, `ΔV_lo = H_hi`, `H_lo,ref > H_hi`, negative `ΔV_hi`, etc.):
     ```text
     E.12 G-box check (10,009 boxes): status_mismatches=0, max_endpoint_err=0.00e+00
     ```
     Zero status mismatches and `0.00e+00` maximum endpoint error across all 10,009 boxes!
   - **Worked examples (§37.5, K.5, K.6):** Unchanged (all qualified cells have consistent boxes with `H_hi > 0` and `H_lo,ref = 0`).
   - **Spine note:** Needs Round-2 updates to R1 `AM-07` and `AM-01`.
5. **Verdict:** `CONFIRMED`

---

### R2-cod3-stats-15 · Enforce the statistics release lock in the owning section and shorten its gate copy

1. **Fidelity.** Exact. `PLAN_SPINE.md` §D status (L281–L297) is binding: *"No published gym rank or G interval may rely on them until OPEN-GYM-STAT-1 closes (BD-202) ... GATE-GYM-STATREV-01 therefore requires another full statistics round, by a fresh family pairing, on the amended text before M2, and OPEN-GYM-STAT-1 stays open."* Likewise FINAL D-12 M2 allows a paired study without promising published ranks before closure. Yet plan §37.3 L11065 (`M2 first rank`), §37.4 L11087 (`first ModelConditional orderings on TRK-RATES-01`), §37.5 L11192, §52.3 L14758 (`claims stay inside the registered generator family`), §52.3 L14765 (`KILL-RLPIPE`), and K.6 L18633 all permitted generator-scoped published ranks *before* `GATE-GYM-STATREV-01` and `OPEN-GYM-STAT-1` close! `15_uncalibrated_rank.py` illustrates why this matters: under common cell shocks across 12 cells and a shared exogenous run panel, an uncalibrated IID Bonferroni rule falsely publishes `22.008%` of null releases at nominal `α = 0.05`.
2. **Output.** Exact match to lead's `15_uncalibrated_rank.out`:
   - `100,000 null releases: all 12 cell votes agree, same exogenous panel in both runs; unvalidated IID gate falsely publishes 22.008%`
   - `frozen prerequisites open: blocked rank and interval G; unranked diagnostics retained`
3. **Defect.** **Real (plan vs binding `PLAN_SPINE.md` §D status and FINAL D-12 M2).**
4. **Fix.** Valid and clean. Codex puts the prerequisite lock directly in the owning section (§33.6 L10564), aligns §37.3, §37.4 (`M2`), §37.5, §52.3 `GATE-GYM-STATREV-01` (L14758), and K.6 (L18633–L18635) so only unranked generator-family diagnostics are reported until both `GATE-GYM-STATREV-01` and `OPEN-GYM-STAT-1` close, and deduplicates `KILL-RLPIPE` (L14765) so it delegates cleanly to §33.6 and §34.5 rather than drifting.
   - **Worked examples (§37.5, K.5, K.6):** Keeps all numbers intact while adding the prerequisite publication caveat to §37.5 L11192 and K.6 L18633–L18635.
   - **Spine note:** Plan sync to `PLAN_SPINE.md` §D status and FINAL D-12 (no spine amendment needed).
5. **Verdict:** `CONFIRMED`

---

### R2-cod3-stats-16 · Put the random post-continuation state inside the conditional value expectation

1. **Fidelity.** Exact. `COMPREHENSIVE_PLAN` §33.4 L10471 writes:
   `V_T(s_T) = E_ξ[ Σ_{u ∈ (T, U]} γ(u − T) · CF^own_u(π_cont | s_T, ξ) ] + γ(K) · R(s_U),  U = T + K`
   placing `γ(K) · R(s_U)` **outside** $E_\xi[\cdot]$ despite $s_U = s_U(s_T, \xi)$ being a random state generated by the continuation shocks $\xi$. Similarly, Appendix E.12 L17725 omits the outer $E[\cdot]$ altogether. And in Appendix K.5 (L18569–L18575), the R1 integration reported the Monte Carlo draw `+$29.25M` (from `k5_rofr_post_u.py`) while the exact 100-year finite-horizon expected renewal value is `+$29.2399M → +$29.24M`. `16_terminal_expectation.py` verifies both the variance explosion of an unintegrated terminal draw (`[-22.5, +31.5]` vs exact conditional continuation `+4.50`) and the full expectation `V_A = 11.00, V_B = 6.50`.
2. **Output.** Exact match to lead's `16_terminal_expectation.out` and `check_worked_examples.out`:
   - `same state at T: one unintegrated residual draw gives A−B in [-22.5, 31.5]; conditional continuation yields +4.50`
   - `expectation of full booked-plus-residual path: V_A=11.00, V_B=6.50`
   - `K.5 exact finite-year expected renewal, X−Y = +29.24M; truncate = +11.49M; binding only = -97.70M`
3. **Defect.** **Real (pre-R1 notation errors in §33.4 L10471 & E.12 L17725, plus R1 K.5 exact-vs-MC rounding precision).**
4. **Fix.** **Valid and independently verified.**
   - **Independent check:** Re-running `python3 -I planning/review/R1-stats-integration-sims/k5_rofr_post_u.py` reproduces the pinned MC estimate `+$29.25M` (and tariff figures `$76.63M`, `$174.33M`, `$119.73M`, `$158.14M`), and `python3 -I planning/review/R2-reaudit-sims/r2_14_box_and_k5_verify.py` verifies the exact DP renewal expectation at both $H=100$ and $H=500$:
     ```text
     K.5 exact renewal X-Y: H=100 -> $+29.239925M, H=500 -> $+29.240491M (post-100yr diff=$+5.65e-04M)
     ```
     Both 100-year and 500-year horizons round cleanly to `+$29.24M` (post-100-year discounted tail is only `$5.65×10⁻⁴M`), confirming Codex's K.5 text (`+$29.24M` exact vs `+$29.25M` pinned MC) and formula fixes at L10471 and L17725.
   - **Worked examples:** Updates K.5 precision note cleanly; §37.5 and K.6 unchanged.
5. **Verdict:** `CONFIRMED`

---

### R2-cod3-stats-17 · Give missing T1 evidence precedence over the kill classification

1. **Fidelity.** **MISREADING — algebraically impossible synthetic counterexample!**
   - `PLAN_SPINE_D_R1_STATS.md` AM-05 (L253–L261) and plan §34.4 L10694–L10695 state:
     - Pass: *"valid W values, across-member W ≥ 0.6 in both runs and full-reseed W ≥ 0.9 in every member"*;
     - Kill: *"across-member W < 0.6 in either full run together with full-reseed W ≥ 0.9 in every member"*;
     - Unqualified: *"any other result ... including a missing or undefined W or full-reseed W < 0.9 in any member"*.
   - `17_t1_missing_w.py` purports to break AM-05 by feeding the synthetic tuple `across = [0.59, NaN]` together with `within = [0.90] * 12` (so literal `any(w < 0.6) and all(within >= 0.9)` returns `True` → `kill` despite `across[1] = NaN`).
   - **Why `17_t1_missing_w.py` does NOT model FINAL D-21 / AM-05:** It injects `across` and `within` as **independent arbitrary scalars** instead of computing Kendall's $W$ from the underlying T1 rank lists (`12` members × `2` runs × `8` arms) defined by FINAL D-21 L212 and §33.6 L10562:
     $$W = \frac{12 S}{m^2(k^3 - k) - m \sum_{i=1}^m T_i}, \qquad T_i = \sum_g (t_{ig}^3 - t_{ig}),$$
     which is undefined (`NaN`) if and only if either **(i) fewer than 2 valid lists exist** ($m < 2$) or **(ii) the denominator is zero**, which happens if and only if **every valid list is completely all-tied** ($T_i = k^3 - k$ for all $i$).
   - **Algebraic proof that `(all 12 within[m] finite & ≥ 0.90) ∧ (across[1] is NaN)` is IMPOSSIBLE on any T1 panel:**
     1. Every `within[m]` ($m = 1, \dots, 12$) computes Kendall's $W$ across the **two** full-run rank lists `(Run 1, Run 2)` in member $m$. For all 12 `within[m]` to be finite, **both** Run 1 and Run 2 must supply valid rank lists in all 12 members — so $m = 12 \ge 2$ valid lists exist in Run 2, ruling out case (i) ("missing list" in Run 2)!
     2. Therefore `across[1]` can be `NaN` **only** via case (ii): every one of the 12 members is completely all-tied in Run 2 ($T_{2,i} = k^3 - k$, so every arm gets midrank $(k+1)/2$ in Run 2).
     3. Now compute `within[i]` for any member $i$ whose Run 2 list is all-tied ($R_{2,j} = (k+1)/2$ for all $j = 1,\dots,k$):
        - If Run 1 in member $i$ is **also** all-tied ($T_{1,i} = k^3 - k$), the denominator of `within[i]` is $4(k^3-k) - 2(2(k^3-k)) = 0$, so `within[i] = NaN` (not $\ge 0.90$)!
        - If Run 1 in member $i$ has **any** non-constant tie pattern ($T_{1,i} < k^3 - k$), let $r_j$ be Run 1's midranks (mean $(k+1)/2$). By the classic tie-adjusted sum-of-squares identity $\sum_{j=1}^k (r_j - \frac{k+1}{2})^2 = \frac{(k^3 - k) - T_{1,i}}{12}$, the two-list rank sums $R_j = r_j + \frac{k+1}{2}$ satisfy $R_j - (k+1) = r_j - \frac{k+1}{2}$, so:
          $$12 S_i = 12 \sum_{j=1}^k \left(r_j - \frac{k+1}{2}\right)^2 = (k^3 - k) - T_{1,i},$$
          while the denominator with $m=2$ and $T_{2,i} = k^3 - k$ is:
          $$4(k^3 - k) - 2\bigl(T_{1,i} + (k^3 - k)\bigr) = 2\bigl[(k^3 - k) - T_{1,i}\bigr].$$
          Hence, **identically for every $k \ge 2$ and every non-constant Run-1 tie pattern**:
          $$W_{\text{within}, i} = \frac{(k^3 - k) - T_{1,i}}{2\bigl[(k^3 - k) - T_{1,i}\bigr]} \equiv \frac{1}{2} = 0.500000000000 < 0.90!$$
     4. Consequently, whenever all 12 `within[m]` are finite and $\ge 0.90$, **neither** Run 1 nor Run 2 can be all-tied or have $< 2$ valid lists — so **both** `across[0]` and `across[1]` are strictly well-defined and finite! Codex's counterexample state is mathematically unreachable on any coherent T1 dataset.
2. **Output.** Lead's `17_t1_missing_w.out` (`literal kill=[False, True, True, False], valid-first disposition=['pass', 'kill', 'unqualified', 'unqualified']`) matches `17_t1_missing_w.py`, **but only because the script injects an impossible synthetic scalar pair instead of computing `W` from T1 rank lists**.
3. **Defect.** **No statistical or binding-rule defect in D-21 or AM-05.** Under AM-05 as written, the `pass`, `kill`, and `unqualified` branches partition all mathematically reachable T1 outcomes cleanly without ambiguity. (The only minor editorial roughness is the redundant subordinate phrase *"that is not a kill"* in §34.4 L10694, which does not change any reachable disposition and does **not** warrant re-opening D-21 or AM-05.)
4. **Fix.** **Do not re-open D-21 or AM-05.**
   - **Counter-simulation:** `python3 -I planning/review/R2-reaudit-sims/r2_17_t1_impossibility.py` verifies both the exact identity $W_{\text{within}} \equiv 0.500000000000$ across 9,994 random non-constant Run-1 tie patterns ($k=8$) and searches 100,000 adversarial T1 panels ($m=12, k=8$, including injected missingness and all-tied blocks):
     ```text
     All-tied Run 2 identity (9,994 Run-1 tie patterns, k=8): within W = 0.500000000000 (max |W-0.5|=0.00e+00)
     100,000 adversarial T1 panels (m=12, k=8): stable_panels=70,101, (within>=0.90 & across NaN) hits=0
     ```
   - **Worked examples (§37.5, K.5, K.6):** Unchanged.
5. **Verdict:** `MISREADING`

---

## Convergence Verdict

### Counts and Fix-Induced Rate

- **Confirmed real defects in the amended text:** **16 of 17 items** (`6 CONFIRMED`: Items `04, 07, 13, 14, 15, 16`; `10 CONFIRMED-DEFECT/REVISE-FIX`: Items `01, 02, 03, 05, 06, 08, 09, 10, 11, 12`; `1 MISREADING`: Item `17`).
- **Defects introduced by Round-1 statistics amendments or Round-1 integration (fix-induced rate):**
  - **Strictly inside R1 `AM-01..AM-14` text or R1 worked-example integration:** **11 / 16 (68.8%)** — Items `01` (AM-08), `02` (AM-03), `04` (R1 K.6 rebase), `06` (AM-02), `07` (AM-14(d)), `08` (AM-12), `09` (AM-04 + AM-11), `10` (AM-13), `11` (AM-06), `12` (AM-10 in E.13), and `14` (AM-07 + AM-01).
  - **Including R1 cross-section integration omissions:** **12 / 16 (75.0%)** — adding Item `13` (AM-09 introduced the bounded random horizon without sealing `EpisodeSpec.horizon` in §30.8; Item `16` also includes R1's K.5 MC-vs-exact rounding alongside pre-R1 expectation typos at L10471/L17725).
  - **Remaining pre-R1 / spine-sync defects:** **4 / 16 (25.0%)** — Items `03` (pre-F36 L10669 + FINAL/AM-01 single-$n^*$ crossing-null power gap), `05` (pre-R1 §30.2 & §43.6 vs D-21/§33.6), `15` (plan vs `PLAN_SPINE.md` §D status & FINAL D-12 M2), and `16`'s pre-R1 expectation-placement typos.
- **Second-order fix-induced defect rate inside Round 2 itself:** Of the 16 real defects Codex found, **9 proposed fixes required substantive statistical/contract revision** (Items `01, 02, 03, 05, 06, 08, 09, 10, 12` — including severe new bugs like Item 02's `H_hi`-inflation reverse-vote erasure and qualification rescue, Item 06's deletion of deterministic replay for reference alerts, Item 08's `nanmax` false withdrawal, and Item 01's unblocked upper-bound false-halt path) plus **1 master-register mirror omission** (Item `11`, §52.3 L14704). That **56%–62.5%** revision rate on proposed Round-2 fixes replicates Round 1's pattern (where Claude revised 9 of Codex's 14 fixes).

### Verdict under `GATE-GYM-STATREV-01`

**D-21 and D-24 are NOT converged.**

1. The Brenner convergence criterion documented in `PLAN_SPINE.md` L275–L297 requires **two consecutive trivial fresh-eyes rounds** with no new high/critical defects introduced by fixes. Round 2 found **16 confirmed defects**, **69%–75%** of which were introduced by Round-1 amendments/integration, and **9–10** of Round 2's own proposed fixes needed revision before adoption.
2. **Another full statistics review round IS required before M2 under `GATE-GYM-STATREV-01`.** Once the adopted Round-2 amendments (16 items, applying the 10 revised diffs above and leaving D-21/AM-05 untouched on Item 17) are written into a Round-2 spine amendment file and integrated into `COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md`, a **fresh out-of-family review + independent re-audit** must run on the newly amended text.
3. **`OPEN-GYM-STAT-1` stays open**, and per `PLAN_SPINE.md` L281–L297 and Item 15, **no published gym rank or `G` interval** may rely on D-21/D-24 until both `GATE-GYM-STATREV-01` converges and `BD-202` closes `OPEN-GYM-STAT-1` by full-rule simulation calibration under the registered generator families and common cell shocks.
