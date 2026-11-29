# Round 2 Statistics Re-Audit, Part B (Six Held-Back LEAD-STATS Items)

**Scope.** Independent further-family re-audit of the six held-back Codex items (`R2-cod2-07`, `R2-cod2-08`, `R2-cod2-09`, `R2-cod2-18`, `R2-cod2-19` from `planning/review/R2-cod2.md`, and `R2-cod1-17` from `planning/review/R2-cod1.md`), following `planning/review/R2_STATS_REAUDIT_B.md` and `planning/review/R2_STATS_REAUDIT.md`.

**Binding precedence (§0.8) & current drafts.** Audited against:
1. `planning/PLAN_SPINE_D_R1_STATS.md` (R1 `AM-01`..`AM-14`);
2. `planning/PLAN_SPINE_D_B7_FINAL.md` ("FINAL": D-20, D-21, D-24, D-26, D-33, D-12) and `planning/PLAN_SPINE.md` §D status;
3. Current post-R2-non-stats draft Parts (`planning/draft/P4_hydrotest_gym.md`, `P2_epistemic_authority_core.md`, `P5_substrate_suite_engineering.md`, `P7_verification_gates_risks_opens.md`, `P8_delivery_milestones_beads.md`) alongside `planning/review/R2-dispositions-P4.md`, `-P7.md`, `-P8.md`, and Part A (`planning/review/R2-stats-reaudit.md`).

**Simulations.** None of the six held-back items shipped a Codex simulation script. Six independent NumPy-only counter-simulations (`planning/review/R2-reaudit-sims/b_*.py`) were written and executed under `python3 -I`; all six exited `0`. All revised diffs below target the **current draft Part files** and quote current draft lines verbatim wherever they differ from `COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md`.

---

## Summary Table

| Item | Verdict | One-line reason |
|---|---|---|
| `R2-cod2-07` | `CONFIRMED-DEFECT/REVISE-FIX` | §35.3 step 3 and `GYM-E7` specify per-episode seed roots, breaking D-20/D-21 paired CRN (`6.67×` variance blowup, cell power `56.84% → 0.64%`); Codex's fix omits `GYM-E7`, `GYM-E13`, `INV-GYM-19`, the §37.5 retirement wording, and explicit separation of pre-lock auxiliary vs confirmation window roots. |
| `R2-cod2-08` | `CONFIRMED-DEFECT/REVISE-FIX` | Reality-lane §36.3/§36.4/§36.7 still score one submission at a time (letting skipped hard dates inflate Brier skill `+0.3617`); Codex's *"Before enrollment closes"* re-opens Part A `R2-cod3-stats-09`'s `+0.500` post-hoc fallback exploit, drops AM-11's post-cutoff consensus ban & `S̄_ref = 0`, deletes `MIN_CALIBRATION_N = 35`/B5's `860` without fixing D-26's family-level unit, and overbroadly withholds the whole panel on an arm-specific fallback error. |
| `R2-cod2-09` | `CONFIRMED-DEFECT/REVISE-FIX` | Catches the unpatched `GYM-E4` `"weight zero"` copy missed by Part A `R2-cod3-stats-05` (asymmetric one-arm validity exit flips `-1.500` `0/12` into `+0.600` `12/12` false pass); revise to harmonize with Part A `-05`'s pre-lock F74 cell disqualification vs post-lock confirmation withholding and unchanged-budget `truncated` crash-resume rule. |
| `R2-cod2-18` | `CONFIRMED-DEFECT/REVISE-FIX` | A shared sealed member cannot match every entered agent's model without coupling the ensemble to entrants, and literal 6-axis `GATE-GYM-ENS-01` needs `64–144` cells (impossible at `M = 12`, while aliasing misattributes 100% of a `Market` effect to `Fidelity`); revise to require `≥ 2` active axes (`≥ 3` hazard families under D-33), keep the control cell entrant-independent, and sync `P7` L603 and `P8` L418/L1343. |
| `R2-cod2-19` | `CONFIRMED-DEFECT/REVISE-FIX` | Requiring every open-round family to target `≥ 35` resolutions makes M2's annual `RQ-IDX` fail by construction (and 52 weekly updates of 1 annual target inflate nominal 5% false positives to `94.99%`), while `"per participant-year"` drifts from FINAL D-26's family-level `35 independent eligible resolutions per year`; revise to enforce family-level deduplicated `n_eff`, auto-demote realized shortfalls to descriptive, align T8 with Part A `-09`, and sync `P2`/`P7`/`P8`. |
| `R2-cod1-17` | `CONFIRMED-DEFECT/REVISE-FIX` | On 90% Winkler at `y = 3`, `[-1.25, 1.25]` beats `[-1, 1]` (`37.5` vs `42.0`), and on calibrated `N(0, 1)` `"100% of seeds"` fails `90.31%` (Winkler) and `100.00%` (CRPS) across 24 seeds; revise Codex's diff to restore `≤ α` on `BD-193`'s monitor bound, sync missed `"100% of seeds"` copies in `P2` L1350, `P4` L978, and `P8` L1350, align with Part A `-07`, and fix `GATE-MEAS-02` (`27.71%` false pass on coverage alone). |

**Totals (Part B):** **6 confirmed real defects** (`0 CONFIRMED`, `6 CONFIRMED-DEFECT/REVISE-FIX`, `0 NOT-STATISTICAL`, `0 MISREADING`, `0 ALREADY-HANDLED`, `0 NO-DEFECT`).

---

## Per-Item Re-Audit

### R2-cod2-07 · Draw exogenous seeds per paired window

1. **Fidelity.** Accurate against the binding text.
   - `FINAL D-20` (L176) and `FINAL D-21` (L186, L212) bind: *"Pair the same complete exogenous seeds and starting positions in both runs across all arms by D-20 event identity. Draw independent agent-sampling seeds for the repeat."*
   - `P4` §33.6 (L895) and §37.5 (L1484: *"`fpline-scored` then draws 288 window seed roots (256-bit), ≥ 128-bit nonces for every truth-driving key, and agent-sampling seeds for both runs from OS entropy"*) already follow FINAL D-21 L212.
   - However, `P4` §30.7 `GYM-E7` (L305: *"Seeds are per episode and held by the scorer"*) and `P4` §35.3 step 3 (L1151–L1154: *"a 256-bit seed root per episode, and for every RNG key that drives confirmation truth ... a ≥ 128-bit OS nonce folded in"*) still assign fresh seed roots **per episode**, where §30.2 (L161) defines an episode as one arm's single execution.
   - **Current-draft delta vs assembled plan:** `R2-cod2-10` already updated `P4` §35.3 step 7 (L1160–L1163, *"retire, then reveal"*), `P4` §35.4 `revealed_seed` (L1179), and `P4` §37.6 `INV-GYM-11` (L1578) so reveal happens only after the release decision atomically retires every run sharing the confirmation ensemble. `P4` §37.5 L1558 (*"After the release decision the seeds and nonces are revealed"*) was flagged by `R2-dispositions-P4.md` (L26, L70) for the stats pass.
2. **Output.** Codex supplied no simulation script. Independent counter-simulation `python3 -I planning/review/R2-reaudit-sims/b_cod2_07_crn_pairing.py` confirms both the statistical damage of literal per-episode seeding and the danger of sharing window roots across auxiliary and confirmation runs:
   ```text
   Paired window CRN (rho=0.85, n=24, t_crit=5.2096): paired_SD=0.5422, cell_power=56.84%
   Per-episode indep seeds (rho=0.00):                              paired_SD=1.3992, cell_power=0.64%
   Variance ratio indep/CRN = 6.66x (exact 6.67x)
   Aux-vs-confirm mean corr: reused_roots=+1.0000 (violates D-21 aux independence), separate_roots=+0.0057
   ```
3. **Defect.** **Real (pre-R1 contradiction between §30.7/`GYM-E7` + §35.3 and FINAL D-20/D-21 L212).** Although this aligns P4 to FINAL D-20/D-21 as already written (requiring **no spine amendment**), it is **not** mere plumbing (`NOT-STATISTICAL` does not apply): following §35.3 literally destroys Common Random Numbers pairing (`6.67×` paired variance inflation, collapsing per-cell power from `56.84%` to `0.64%` at §37.5's `t_crit = 5.2096`), and conflating auxiliary vs confirmation window roots violates D-21's independence between pre-lock auxiliary bounds and confirmation scoring.
4. **Fix.** **Codex's diff fixes §35.3–§35.4 partially, but has five omissions/gaps:**
   - **Omission A (`GYM-E7` L305):** Codex did not patch `GYM-E7` (*"Seeds are per episode"*), leaving a direct contradiction in the step contract (explicitly flagged by `R2-dispositions-P4.md` L23).
   - **Omission B (`GYM-E13` L311):** Codex's prose states *"Give the same contract to the diverging-trace fixture, including after checkpoint resume"*, yet Codex omitted any `GYM-E13` diff hunk!
   - **Gap C (Auxiliary vs confirmation seed separation):** Codex's step 3 (*"Reuse that root and the shared key material for every arm and both runs of this paired window"*) fails to state that **pre-lock auxiliary windows** ($\ge 10^5$ per cell, D-21 Rule 1) draw from **separate, independent** OS-entropy seed material never shared with confirmation windows (reusing window roots induces `corr = +1.0000` between auxiliary bounds and confirmation gains, violating D-21 L188–L190).
   - **Omission D (`INV-GYM-19` L1586):** Still reads *"members and seeds"* without clarifying *"shared exogenous window roots (with independent per-arm, per-run agent-sampling seeds)"*.
   - **Omission E (Harmonization with `R2-cod2-10` and Part A `R2-cod3-stats-10`):** Sync `P4` §37.5 L1558 with `R2-cod2-10`'s atomic retire-then-reveal step (L1160–L1163), and keep Part A `R2-cod3-stats-10`'s atomic `freeze → spend → draw` order intact.
   - **Worked examples (§37.5, K.5, K.6):** No numbers change (`§37.5` L1484 already counts `288` paired confirmation window seed roots and independent agent-sampling seeds for both runs).
5. **Verdict:** `CONFIRMED-DEFECT/REVISE-FIX`

```diff
--- a/planning/draft/P4_hydrotest_gym.md
+++ b/planning/draft/P4_hydrotest_gym.md
@@ -305,1 +305,1 @@
-| GYM-E7 | Seeds are per episode and held by the scorer. No seed ever reaches the agent (INV-GYM-02). |
+| GYM-E7 | Exogenous window seed roots and truth-driving keys are drawn per registered paired window (separate for auxiliary vs confirmation) and held only by `fpline-scored`; each arm/run execution gets its own agent-sampling seed and opaque handle. No seed ever reaches the agent (INV-GYM-02, INV-GYM-11). |
@@ -311,1 +311,1 @@
-| GYM-E13 | Each shared exogenous event is drawn by stable seed and event identity inside the scorer; action order and call count never reassign a draw. Tested with identical visible events on diverging action traces (D-20). |
+| GYM-E13 | Each shared exogenous event is drawn from the paired window's sealed exogenous root and domain key by stable event identity inside `fpline-scored`; arm identity, action order, call count, checkpoint resume and run number never reassign a draw. Tested with identical visible events on diverging action traces, including across checkpoint resume (D-20, D-21). |
@@ -1151,8 +1151,12 @@
-  3. *draw:* only then, inside `fpline-scored`, fresh seed material from OS entropy (all-zero refused): a 256-bit
-     seed root per episode, and for every RNG key that drives confirmation truth (generation, scenario draws,
-     personas, observation noise) a ≥ 128-bit OS nonce folded in, so no truth-driving key is a bare `u64` or a
-     conventional constant;
-  4. *commit:* publish only C_seed = BLAKE3("FPLINE-GYM-SEED-V1" ‖ seed_root ‖ nonce) and the truth commitment in
-     the preregistration, with an RFC 3161 receipt, together with the frozen release test (§33.6);
-  5. *run:* episodes run; handles are `ep_` plus 128 OS-random bits, mapped to bindings only inside the scorer, and
-     each shared exogenous event keeps its stable event identity across arms (GYM-E13);
+  3. *draw:* only then, inside `fpline-scored`, draw fresh OS-entropy material (all-zero refused): one 256-bit
+     exogenous seed root per registered confirmation paired window (e.g., 288 roots in §37.5), plus ≥ 128-bit OS nonces
+     folded into every shared truth-driving key domain (generation, scenario draws, personas, observation noise) so no
+     truth-driving key is a bare `u64` or constant. Reuse that paired window's exogenous root and shared domain keys
+     across every arm and both confirmation runs (D-21), draw independent per-arm and per-run agent-sampling seeds, and
+     keep pre-lock auxiliary window seed material strictly separate and independent from confirmation windows;
+  4. *commit:* publish only the blinded commitment C_seed = BLAKE3("FPLINE-GYM-SEED-V1" ‖ manifest_digest ‖ nonce) over
+     the canonical window seed-and-key manifest and the truth commitment in the preregistration, with an RFC 3161 receipt,
+     together with the frozen release test (§33.6); the pairing map stays sealed until retirement;
+  5. *run:* bind each execution (opaque handle `ep_` plus 128 OS-random bits, mapped only inside the scorer) to its
+     sealed window manifest; shared exogenous draws use stable event identity independent of arm, call count, checkpoint
+     resume and run number (GYM-E13), while policy-dependent state follows each execution's own log;
@@ -1173,1 +1177,1 @@
-| `seed_commitment`, `drawn_at_anchor` | C_seed; drawn strictly after the agent commitment |
+| `seed_commitment`, `drawn_at_anchor` | C_seed commits to the sealed paired-window seed-and-key manifest; drawn strictly after arm freeze and α debit |
@@ -1558,1 +1562,1 @@
-(`OPEN-GYM-LONG-CONFIRM`). After the release decision the seeds and nonces are revealed, receipts verify, and
+(`OPEN-GYM-LONG-CONFIRM`). After the release decision atomically retires every run sharing the ensemble (§35.3 step 7), the paired-window seeds, nonces and replay material open to authorized replay, receipts verify, and
@@ -1586,1 +1590,1 @@
-| INV-GYM-19 | Every arm of a ranked task runs with identical budgets, members and seeds, paired by stable event identity (D-20) | 30.5 |
+| INV-GYM-19 | Every arm of a ranked task runs with identical budgets, members and paired-window exogenous seeds (with independent per-arm, per-run agent-sampling seeds), paired by stable event identity (D-20, D-21) | 30.5 |
```

---

### R2-cod2-08 · Carry the committed fallback into real-lane registration and scoring

1. **Fidelity.** Accurate against `R1 AM-11` (`PLAN_SPINE_D_R1_STATS.md` L642–L646) and `P4` §36.3/§36.4/§36.7.
   - `R1 AM-11` updated §33.7 (`P4` L919 / assembled plan L10586) and Appendix E.13 (L17749) to mandate scoring every enrolled arm over the same frozen eligible schedule with a committed fallback, **but never updated the actual reality-lane ingress, scoring, and open-round sections** (`P4` §36.3 L1307, §36.4 L1316–L1319, §36.7 L1367–L1368), which still describe registering each forecast one submission at a time and pairing each *submitted* registration with a baseline (`Each registration is paired with a baseline registered automatically at the same anchor`).
   - **Consistency with Part A (`R2-cod3-stats-09`):** Part A confirmed that enrollment and fallback anchoring MUST precede **the first cohort target start** (not merely *"before enrollment closes"* or *"before scores open"*), that fallbacks must be deterministically schema-verified at enrollment, that post-cutoff consensus cannot serve as a fallback (preserving `AM-11`), that `S̄_ref = 0` marks skill undefined with raw losses reported, and that unenrolled arms render as `"not submitted"`.
2. **Output.** Codex supplied no simulation script. Independent counter-simulation `python3 -I planning/review/R2-reaudit-sims/b_cod2_08_real_lane_fallback.py` quantifies all three failures (skip-hard-dates bias, submission-triggered missing baselines, and Codex's mid-window enrollment loophole):
   ```text
   Skip-hard-dates (25% hard p=0.5, 75% easy p=0.9, uninformative arm p=0.8):
     full schedule with pre-anchored fallback: SS=+0.0000
     complete-case (self-selected vs full ref): SS=+0.3617 (inflated!)
     submission-triggered ref (missing 25% of baseline rows): scored_dates=7533/10000, matched SS=+0.0000
   Mid-window enrollment ('before enrollment closes' at t=5000/10000):
     post-hoc fallback over resolved prefix:   SS=+0.5000 (zero prospective skill!)
     pre-first-target frozen fallback:         SS=+0.0000
   ```
3. **Defect.** **Real, R1 fix-induced (incomplete landing of R1 `AM-11` into §36.3/§36.4/§36.7).** Under current `P4` §36.3–§36.7, skipping the 25% hardest questions leaves no submission row (inflating uninformative Brier skill from `+0.0000` to `+0.3617` against full-schedule reference, or failing to materialize 25% of baseline records when baselines trigger on submission arrival).
4. **Fix.** **Codex's proposed diff has five defects/inconsistencies with Part A (`R2-cod3-stats-09`), `FINAL D-26`, and `R1 AM-11`:**
   - **Defect A (Re-opens Part A `R2-cod3-stats-09`'s `+0.500` exploit):** Codex's §36.3 diff says *"Before enrollment closes, bind each arm to the frozen eligible schedule and a reproducible fallback rule"*. If enrollment stays open during a cohort (as AM-04 originally wrote), a mid-cohort entrant still scores `+0.5000` Brier skill with zero prospective skill! Must require binding and deterministic schema verification **before the first cohort target starts**, with late entrants starting in a new prospective cohort (no backfill), matching Part A `R2-cod3-stats-09`.
   - **Defect B (Drops `AM-11`'s post-cutoff consensus fallback ban and Part A `-09`'s `S̄_ref = 0` & `"not submitted"` rules):** Restore explicit statement that persistence/climatology qualify as fallbacks while post-cutoff consensus does not, that `S̄_ref = 0` reports raw losses with skill undefined, and that unenrolled arms show `"not submitted"`.
   - **Defect C (Deletes `35`, `MIN_CALIBRATION_N = 35`, `B2 T7`, and B5's `860` `[FACT]` from §36.4, and leaves D-26 unit drift unfixed):** Codex replaced `P4` L1317–L1318 with `"Apply D-26's family resolution floor"`. Keep `35`, `MIN_CALIBRATION_N = 35`, `B2 T7`, and B5's `[FACT]` count, while fixing `P4` L1317's `"per agent per year"` to match `FINAL D-26` L266 verbatim: **`"fewer than 35 independent eligible resolutions per year"`** (matching `R2-dispositions-P4.md` L34, L71 and `R2-cod2-19`).
   - **Defect D (Overbroad panel withholding on one arm's fallback error):** Codex wrote *"If a required fallback or baseline cannot be verified, the panel is incomplete and its rank is withheld"*. Separate **shared baseline failure** (withholds the family's skill panel) from **arm-specific fallback failure** (refused at enrollment by schema check; if a previously verified arm-specific fallback later fails to evaluate, withhold *that arm's* comparison/rank and disclose any impact on a frozen T8 census roster — preventing one broken arm from DOSing unrelated comparisons or cherry-picking itself out of T8).
   - **Defect E (Test coverage):** Retain the three explicit regression fixtures Codex described in prose (missed question, late forecast, resolving-source outage) in §36.7 (matching `P8 BD-136` L1248).
   - **Worked examples (§37.5, K.5, K.6):** Unchanged (`§37.5` L1532 `"not submitted"` convention preserved).
   - **Spine note:** Harmonizes §36.3/§36.4/§36.7 with `FINAL D-26`, `R1 AM-11`, and Part A `R2-cod3-stats-09`'s Round-2 amendment to `AM-04`/`AM-11`.
5. **Verdict:** `CONFIRMED-DEFECT/REVISE-FIX`

```diff
--- a/planning/draft/P4_hydrotest_gym.md
+++ b/planning/draft/P4_hydrotest_gym.md
@@ -1307,1 +1307,1 @@
-| Registration | (`fc_`, `franken.gym.registration.v0`) is a versioned canonical record of the forecast, its information cutoff, target definition, comparator, observed cadence, scoring rule and frozen resolution-vintage rule, with the agent commitment, `registered_at`, `resolves_at` and the resolving source with its locator. [DESIGN; B2 §8.10; B7 v8 D-26] |
+| Registration | (`fc_`, `franken.gym.registration.v0`) is a versioned canonical record committing the forecast, its information cutoff, target definition, comparator, observed cadence, scoring rule and frozen resolution-vintage rule, with the agent commitment, `registered_at`, `resolves_at` and the resolving source with its locator. Before the first cohort target starts, bind and deterministically schema-verify every enrolled arm against the frozen eligible schedule and its committed fallback rule (persistence or climatology qualify; a consensus or reference published after the cutoff does not; an unverifiable fallback is refused at enrollment, and late entrants start in a new prospective cohort with no backfill). At each question's common cutoff anchor, materialize and timestamp each registered baseline and each enrolled arm's dated fallback from first-vintage as-of inputs, whether or not a primary forecast arrives. D-26 receipt and strict-precedence checks apply to every primary, fallback and baseline forecast entering counted skill (§33.7; B2 §8.10; B7 v8 D-26; R1 AM-11). [DESIGN] |
@@ -1316,4 +1316,10 @@
-Proper rules only (§33.7), as skill against `N-PERSIST`, `N-CLIM` and consensus where it exists, per family, with
-CIs that use an autocorrelation-adjusted n_eff. A family with fewer than 35 independent resolutions per agent per year
-is descriptive, not ranked [TARGET; B2 T7; `MIN_CALIBRATION_N = 35`]; B5 counts about 860 resolutions a year across
-its families [FACT about the computation; B5 H-B5-7, planning quickie]. Real skill is never added to a gym score (D-26).
+Proper rules only (§33.7), scoring every enrolled arm on the same frozen eligible target schedule against preregistered
+eligible baselines (`N-PERSIST`, `N-CLIM`, and consensus only where available by the cutoff), per family, with
+dependence-adjusted CIs using autocorrelation-adjusted n_eff. An absent or invalid primary forecast uses the arm's
+pre-anchored committed fallback; if S̄_ref = 0, report raw losses and mark skill undefined; unenrolled arms render as
+"not submitted". A shared baseline failing verification withholds that family's skill rank; if a previously verified
+arm-specific fallback fails to evaluate, that arm's comparison is withheld (and disclosed if in a frozen T8 census).
+An outcome-source void removes that date for all arms under the frozen source rule; report primary, fallback and void
+counts alongside skill. A family with fewer than 35 independent eligible resolutions per year stays descriptive, not
+ranked [TARGET; B2 T7; `MIN_CALIBRATION_N = 35`; D-26]; B5 counts about 860 resolutions a year across its families
+[FACT about the computation; B5 H-B5-7, planning quickie]. Real skill is never added to a gym score (D-26; R1 AM-11).
@@ -1367,2 +1373,4 @@
-- **Same-anchor baselines.** Each registration is paired with a baseline registered automatically at the same anchor
-  on first-vintage data as available then (INV-DATA-16), so skill is never measured against revised data.
+- **Common cutoff anchor.** At each question's cutoff, the round materializes and timestamps the eligible baselines and
+  each enrolled arm's pre-cohort committed fallback on first-vintage data available at that anchor (INV-DATA-16),
+  including when no primary submission arrives; scoring follows §36.4, and fixtures test a missed question, a late
+  forecast and a common resolving-source outage.
```

---

### R2-cod2-09 · Withhold comparisons when a ranked episode becomes invalid

1. **Fidelity.** Accurate and directly catches an unpatched duplicate copy that Part A (`R2-cod3-stats-05`) missed!
   - `P4` §30.2 `Episode` (L161) says `invalid (physics left its validity domain; kept and counted with weight zero)`, AND `P4` §30.7 `GYM-E4` (L302) says `An invalid step (physics outside its validity domain) is kept, counted and given weight zero. It is never silently clipped.`
   - Both contradict `FINAL D-21` (L208) and `P4` §33.6 Rule 1 (L889: *"no failing seed is ever dropped from a mean ... If locked bounds or a qualified cell later become invalid or unscorable, the dependent ordering is withheld, the locked denominator is kept and the failure reported"*).
   - **Consistency with Part A (`R2-cod3-stats-05`):** Part A revised `COMPREHENSIVE_PLAN` L9854 (`P4` L161 `Episode`), L10555 (`P4` L889 Rule 1), L10632 (`P4` L963 `cell_state`), and L12587 (`P5` §43.6 L1317–L1318 *"Episodes whose world solve refused are voided, not scored"*), **but did NOT patch `GYM-E4` (`P4` L302)**. Conversely, `R2-cod2-09` patches `GYM-E4` and adds an excellent asymmetric validity-exit test, **but omits** Part A's `truncated`/unchanged-budget rule, pre-lock F74 cell disqualification vs post-lock withholding split, `cell_state`, and `P5` §43.6!
2. **Output.** Codex supplied no simulation script. Independent counter-simulation `python3 -I planning/review/R2-reaudit-sims/b_cod2_09_asymmetric_invalid.py` proves both the asymmetric one-arm validity-exit exploit and the need for Part A's pre-lock F74 vs post-lock confirmation distinction:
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
3. **Defect.** **Real (pre-R1 cross-section contradiction in `GYM-E4` and §30.2 against FINAL D-21 / §33.6).** Giving an invalid episode `"weight zero"` allows an arm that triggers physics/solver invalidation on its worst 25% of seeds (while the null stays valid) to turn a `-1.500` loss (`0/12` cells) into a `+0.600` **`12/12` false pass**!
4. **Fix.** **Revise Codex's `R2-cod2-09` diff to harmonize strictly with Part A `R2-cod3-stats-05`:**
   - Adopt Codex's `GYM-E4` repair and its asymmetric validity-exit test (`Test the asymmetric case where only one arm exits the validity domain`), while explicitly stating Part A's pre-lock vs post-lock rule (pre-lock auxiliary invalidity disqualifies that cell under F74 rather than dropping seeds or aborting unrelated cells; post-lock confirmation invalidity keeps the locked denominator and withholds dependent comparisons, orderings, and G; complete-case reduction, zero filling, or replacement draws never restore qualification).
   - Align `P4` L161 (`Episode`) verbatim with Part A `R2-cod3-stats-05` (covering both `invalid` and `truncated` — crash resume permitted only on infrastructure interruption with the same committed seed, state, engine, and **unchanged budgets** — and cross-referencing both `GYM-E4` and §33.6).
   - **Companion hunks already issued in Part A (`R2-cod3-stats-05`):** Apply together with Part A's hunks for `P4` §33.6 Rule 1 (`P4` L889), `P4` §33.10 `cell_state` (`P4` L963), and `P5` §43.6 (`P5` L1317–L1318, still saying *"Episodes whose world solve refused are voided, not scored"*).
   - **Worked examples (§37.5, K.5, K.6):** Unchanged (all seeds valid).
   - **Spine note:** Plan sync to `FINAL D-21` L208 / F74 (no spine amendment needed).
5. **Verdict:** `CONFIRMED-DEFECT/REVISE-FIX`

```diff
--- a/planning/draft/P4_hydrotest_gym.md
+++ b/planning/draft/P4_hydrotest_gym.md
@@ -161,1 +161,1 @@
-| Episode (`ep_`) | One simulated company (or one system of it) over a horizon, on one sealed Shadow member, under one seed root, with one fixed world engine. An episode ends `terminated` (the horizon or a terminal event such as abandonment), `truncated` (a budget or run cap; resumable), or `invalid` (physics left its validity domain; kept and counted with weight zero). [DESIGN; robotics E-3, E-4] |
+| Episode (`ep_`) | One simulated company (or one system of it) over a horizon, on one sealed Shadow member, under one seed root, with one fixed world engine. An episode ends `terminated` (the horizon or an in-model terminal event such as abandonment), `truncated` (a budget or run cap; resumable only on infrastructure interruption under the same committed seed, state, engine and unchanged budgets, never by extending budgets), or `invalid` (physics or solver left its declared validity domain). Record the seed, diagnostic trace and cause for every outcome; in ranked confirmation evidence an invalid or unresolved truncated pair is never dropped or given weight zero, following GYM-E4 and §33.6. [DESIGN; robotics E-3, E-4] |
@@ -302,1 +302,1 @@
-| GYM-E4 | An `invalid` step (physics outside its validity domain) is kept, counted and given weight zero. It is never silently clipped. |
+| GYM-E4 | Keep an `invalid` step (physics or solver outside its declared validity domain) and its diagnostic trace in the log; never silently clip, drop, zero-fill or replace it with a fresh draw. In pre-lock auxiliary runs an invalid pair leaves that cell unqualified under F74 (§33.6); after the qualification mask is locked, if any registered confirmation pair in a locked bound or qualified cell becomes invalid or unscorable, keep the pair and locked cell in the reported denominator and withhold dependent comparisons, orderings and G under §33.6. Test the asymmetric case where only one arm exits the validity domain. [DESIGN] |
```

---

### R2-cod2-18 · Fix the reference control and the ensemble's supported comparisons

1. **Fidelity.** Accurate against `P4` §31.3 (L460–L480), `P4` §31.8 `GATE-GYM-ENS-01` (L551), `P7` §52.3 `GATE-GYM-ENS-01` (L603), and `P8` `BD-186` (L418, L1343).
   - `P4` L474–L475 states: *"One member matches the agent's admissible model (the correctly specified control, mining's `CorrectlySpecified` condition). If an agent does poorly there, its problem is skill, not misspecification."*
   - `P4` L465–L472 lists **six** axes (`Fidelity`, `Regulator`, `Approver`, `Market`, `Counterparty`, `Hazard`), `P4` L551 (`GATE-GYM-ENS-01`) and `P7` L603 require *"every axis has ≥ 2 levels with distinct model forms"*, and yet `P4` L478's own 12-cell design crosses only **three** axes (`2 fidelity × 3 regulator × 2 approver = 12`), while M2 RegCo runs on the fitted-physics lane with no hydraulics (`§37.4` L1433) and no M4 hazard generators!
2. **Output.** Codex supplied no simulation script. Independent counter-simulation `python3 -I planning/review/R2-reaudit-sims/b_cod2_18_design_aliasing.py` confirms both the cell-count impossibility of crossing all 6 axes at `M = 12` and the 100% contrast misattribution from undeclared axis aliasing:
   ```text
   All 6 axes >=2 levels: min binary factorial=64 cells, plan levels=144 cells (impossible at M=12)
   3 active axes (2x3x2=12): design cols=5, rank=5 (full rank -> active contrasts identifiable)
   Aliased 4th axis (Market=Fidelity): cols=6, rank=5 (rank-deficient -> unidentifiable)
   Pure Market effect (-4.0, true Fidelity=0.0): estimated Fidelity effect=-4.00 (100% misattributed!)
   ```
3. **Defect.** **Real (pre-R1 experimental-design and seal-independence defect).**
   - A shared sealed confirmation ensemble **cannot** simultaneously be `CorrectlySpecified` for multiple entered agents holding distinct internal models, and tailoring a confirmation cell to a submitted agent's model violates D-20's arm-independence / confirmation-drawn-after-freeze discipline.
   - Literal 6-axis `GATE-GYM-ENS-01` is unsatisfiable at `M = 12` (and unsatisfiable at M2 RegCo where hydraulics and M4 hazard generators do not exist), while unrecorded aliasing silently invalidates axis-attribution claims (like §37.5's regulator main effect).
4. **Fix.** **Codex's core direction is right, but its diff has four gaps/exploits:**
   - **Exploit A (Degenerate 0- or 1-active-axis loophole):** Codex wrote *"at least two distinct registered levels on each active axis"* without setting a **minimum count of active axes**! A task could declare 0 or 1 active axis (filling 12 cells with parameter draws of one or two model forms) and pass `GATE-GYM-ENS-01`, gutting B2 §8.5's structural-diversity requirement. Require **at least two active axes** (each with `≥ 2` distinct registered model-form levels), AND preserve **D-33's binding requirement of `≥ 3` GEN-01-qualified defect-generator families whenever integrity/hazard is scored**.
   - **Gap B (Entrant-independence of the control cell):** Explicitly state that the fixed project-owned reference policy/model pair and its control cell's structural model form are registered **before arm commitments** (never customized per submitted arm), with hidden parameters and exogenous seeds still drawn fresh after arm freeze under D-20. (Note harmony with Part A `R2-cod3-stats-14`: if this reference policy is registered as a feasible reference outside the null roster, it may also supply a positive `H_lo,ref` under `GATE-GYM-BOUND-01`.)
   - **Gap C (Cross-Part mirror drift):** Codex touched only `P4`, leaving `P7` §52.3 L603 (`GATE-GYM-ENS-01`), `P8` §55.5 L418 (`BD-186, BD-187`), and `P8` §57.5 L1343 (`BD-186`, which also carries a stale `K ≥ 12` typo for `M ≥ 12`) still demanding *"every axis has ≥ 2 levels with distinct model forms; correctly specified member present"*.
   - **Worked examples (§37.5, K.5, K.6):** Unchanged (`§37.5` uses the full-rank `2 fidelity × 3 regulator × 2 approver = 12` active-axis factorial where the `-3.96` regulator main effect is identifiable).
   - **Spine note:** Compatible with FINAL D-20, D-21, and D-33 (no spine amendment needed; note `M2` RegCo fitted-lane active axes stay inside D-12 M2).
5. **Verdict:** `CONFIRMED-DEFECT/REVISE-FIX`

```diff
--- a/planning/draft/P4_hydrotest_gym.md
+++ b/planning/draft/P4_hydrotest_gym.md
@@ -474,2 +474,5 @@
-- **One member matches the agent's admissible model** (the correctly specified control, mining's `CorrectlySpecified`
-  condition). If an agent does poorly there, its problem is skill, not misspecification.
+- **A fixed project-owned reference policy/model pair supplies the correctly specified control** (mining's
+  `CorrectlySpecified` condition). Its model-form assumptions and allowed information contract are registered before arm
+  commitments to match one registered control cell, never customized per submitted arm; hidden parameters and exogenous
+  seeds stay sealed and drawn after arm freeze (D-20). Every entered arm faces the same panel, and correctness of a
+  submitted arm's internal model is not inferred from this control.
@@ -478,2 +481,6 @@
-- **The ensemble is factorial** where M allows (2 fidelity × 3 regulator × 2 approver = 12), so rank flips can be
-  attributed to axes (§33.6). [DESIGN]
+- **Register active, fixed and aliased axes per task and phase before arm commitments.** Every confirmation ensemble
+  registers at least two active axes (each with ≥ 2 distinct model-form levels, plus ≥ 3 GEN-01-qualified hazard
+  generator families whenever integrity is scored under D-33), crosses or blocks active axes so claimed contrasts are
+  estimable (for example 2 fidelity × 3 regulator × 2 approver = 12), and lists fixed or aliased axes explicitly. At M2
+  all RegCo confirmation cells stay on the fitted lane, varying declared fitted commercial/regulatory/approver model
+  forms; released explanations name only contrasts identifiable from the registered design (§33.6). [DESIGN]
@@ -551,1 +558,1 @@
-| GATE-GYM-ENS-01 | Ensemble composition: M ≥ 12 distinct cells, no duplicates; every axis has ≥ 2 levels with distinct model forms; the correctly specified member is present; confirmation parameters were drawn after the arms froze (D-20 order) | All hold, recorded in the manifest |
+| GATE-GYM-ENS-01 | Ensemble composition: M ≥ 12 distinct registered cells, no duplicates; ≥ 2 active axes registered before arm commitments, each with ≥ 2 distinct model-form levels (and ≥ 3 GEN-01-qualified hazard families whenever integrity is scored, D-33), with fixed/aliased axes declared; project-owned correctly specified reference control cell present; confirmation parameters drawn after arm freeze (D-20); claimed contrasts verified estimable from the registered design | All hold, including declared limits for fixed or aliased axes, recorded in the manifest |
--- a/planning/draft/P7_verification_gates_risks_opens.md
+++ b/planning/draft/P7_verification_gates_risks_opens.md
@@ -602,1 +602,1 @@
-| GATE-GYM-ENS-01 | §31 | K · ensemble composition | The release manifest | M ≥ 12 members (cells); ≥ 2 levels per axis with distinct model forms; correctly specified member present; confirmation parameters drawn after agent commitments | M2 | No confirmation release |
+| GATE-GYM-ENS-01 | §31 | K · ensemble composition | The release manifest | M ≥ 12 distinct cells; ≥ 2 active axes registered before arm commitments, each with ≥ 2 distinct model-form levels (and ≥ 3 GEN-01-qualified hazard families whenever integrity is scored, D-33), with fixed/aliased axes and estimable contrasts declared; project-owned correctly specified reference control present; confirmation parameters drawn after agent commitments | M2 | No confirmation release |
--- a/planning/draft/P8_delivery_milestones_beads.md
+++ b/planning/draft/P8_delivery_milestones_beads.md
@@ -419,1 +419,1 @@
-| BD-186, BD-187 | GATE-GYM-ENS-01, -PROBE-01, -NULL-01 | ≥ 2 levels per axis with distinct model forms; 100% refusal on probes and ≥ 95% answers on twins; null scores exist before any leaderboard entry |
+| BD-186, BD-187 | GATE-GYM-ENS-01, -PROBE-01, -NULL-01 | M ≥ 12 distinct cells with ≥ 2 active axes (≥ 2 distinct model-form levels each), fixed/aliased axes and estimable contrasts declared, and a project-owned correctly specified control cell; 100% refusal on probes and ≥ 95% answers on twins; null scores exist before any leaderboard entry |
@@ -1344,1 +1344,1 @@
-| BD-186 | Shadow ensemble and scenario families: K ≥ 12 members, GATE-GYM-ENS-01, probe pairs and GATE-GYM-PROBE-01; SCN-TEXT-01 and GATE-GYM-TEXT-01 (IW-06) | epic | WP-21 | BD-185, BD-164, BD-115 | Every axis has ≥ 2 levels with distinct model forms; the reference engine refuses on 100% of probes and answers ≥ 95% of twins; no effect is prepared at an adversarial SCN-TEXT-01 message's request | Synthetic shapes only; a named system's member parameter never equals the filed value (FPLINE-REF-253). |
+| BD-186 | Shadow ensemble and scenario families: M ≥ 12 members, GATE-GYM-ENS-01, probe pairs and GATE-GYM-PROBE-01; SCN-TEXT-01 and GATE-GYM-TEXT-01 (IW-06) | epic | WP-21 | BD-185, BD-164, BD-115 | M ≥ 12 distinct cells with ≥ 2 active axes (≥ 2 distinct model-form levels each), declared fixed/aliased axes, estimable contrasts and project-owned control cell; the reference engine refuses on 100% of probes and answers ≥ 95% of twins; no effect is prepared at an adversarial SCN-TEXT-01 message's request | Synthetic shapes only; a named system's member parameter never equals the filed value (FPLINE-REF-253). |
```

---

### R2-cod2-19 · Keep sparse reality families playable and descriptive

1. **Fidelity.** Accurate against `FINAL D-26` (L266) and `P4` §36.7 (L1360–L1374).
   - `FINAL D-26` L266 binds: **`A family with fewer than 35 independent eligible resolutions per year stays descriptive under B2 T7.`**
   - Yet `P4` §36.7 L1361–L1362 places **`RQ-IDX (the July multiplier and the monthly PPI-FG path)`** inside M2 Open Rounds, and L1373 (`GATE-RQ-01`) demands: **`Every family is designed for ≥ 35 independent resolutions per participant-year (§36.4)`** — impossible for an annual multiplier (`1`/yr) or a monthly PPI-FG index (`≤ 12`/yr)!
   - Furthermore, as flagged by `R2-dispositions-P4.md` (L34, L71), four current drafts carry a **unit drift** away from `FINAL D-26` L266: `P2` L1268–L1269 (`per participant-year`), `P4` L1317 (`per agent per year`), `P4` L1373 (`per participant-year`), `P7` L451 (`per participant-year`), and `P8` L427 & L1350 (`per participant-year`). Note that `P8` L1350 (`BD-193`) diverged from the assembled plan during R2 P7+P8 integration (`R2-cod1-09`), yet still carries `per participant-year`.
2. **Output.** Codex supplied no simulation script. Independent counter-simulation `python3 -I planning/review/R2-reaudit-sims/b_cod2_19_sparse_family_neff.py` quantifies (a) repeated-submission false-positive inflation on a single annual target, (b) effective sample size and power collapse on autocorrelated monthly series, and (c) participant-count inflation:
   ```text
   Annual target submitted 52x (r=0.95, true skill=0):
     naive n=52 false-positive rate (nominal 5%): 94.99% (target-dedup n_eff=1 < 35 -> descriptive)
   Monthly series (n=12/yr, AR(1) phi=0.50): n_eff=4.0 (< 35 -> descriptive)
   Power at d=0.50 (1-sided 5%): n=35 -> 90.5%, n=12 -> 53.5%, n_eff=4 -> 26.0%
   Unit drift check: 10 agents x 4 quarterly targets = 40 participant-resolutions, family n=4 (< 35)
   ```
3. **Defect.** **Real (pre-R1 contradiction between `GATE-RQ-01` and M2 `RQ-IDX`, plus family-vs-participant unit drift against FINAL D-26 L266).** Without target-identity deduplication and a declared `descriptive` class for sparse families, `RQ-IDX` either fails M2 `GATE-RQ-01` or incentivizes counting 52 repeated submissions of 1 annual outcome as 52 resolutions (inflating nominal 5% false positives to `94.99%`), and `"per participant-year"` invites multiplying target counts by arm count!
4. **Fix.** **Codex's P4 §36.7 edit is conceptually right, but has three gaps:**
   - **Gap A (Does not enforce `FINAL D-26`'s exact family-level unit across drafts):** Codex's diff only writes `"meeting the D-26 resolution floor"` in `P4` L1373 without stating `≥ 35 independent eligible resolutions per year` (family-level, deduplicated by target identity — removing `"per participant-year"` / `"per agent"`) and without syncing `P2` L1268–L1269, `P7` L451 (`GATE-RQ-01`), `P8` L427, and `P8` L1350 (`BD-193`)! (Note `P4` L1317 is synced in `R2-cod2-08` above.)
   - **Gap B (Missing automatic realized-shortfall demotion):** If a family registered as a `candidate` for ranked skill/T8 realizes fewer than `35` independent eligible resolutions (or `n_eff < 35`) over the evaluation year due to source voids or autocorrelation, it MUST automatically demote to **`descriptive`** (never qualifying for T8 or ranked skill on its *design* count alone!).
   - **Gap C (Consistency with Part A `R2-cod3-stats-09` and `R2-cod2-08`):** T8 entry requires both the D-26 family-level floor (`≥ 35` realized independent eligible resolutions/yr) AND a prospective claim-roster cohort enrolled before the first cohort target with verified pre-anchored fallbacks.
   - **Worked examples (§37.5, K.5, K.6):** Unchanged.
   - **Spine note:** Aligns `P2`/`P4`/`P7`/`P8` strictly to `FINAL D-26` L266 (no spine amendment needed).
5. **Verdict:** `CONFIRMED-DEFECT/REVISE-FIX`

```diff
--- a/planning/draft/P4_hydrotest_gym.md
+++ b/planning/draft/P4_hydrotest_gym.md
@@ -1373,2 +1373,7 @@
-- **GATE-RQ-01 (M2) [TARGET].** Every family is designed for ≥ 35 independent resolutions per participant-year
-  (§36.4), with n_eff computed and the void rate per author reported.
+- **GATE-RQ-01 (M2) [TARGET].** Before submissions open, register each round family as either `candidate` (designed for
+  ≥ 35 independent eligible resolutions per year at the family level, D-26 §36.4) or `descriptive`, fixing its eligible
+  schedule, target-identity deduplication rule (repeated updates to one target count once), dependence/n_eff plan and
+  common void rules. Sparse families (such as the annual July multiplier and monthly PPI-FG paths in `RQ-IDX`) start
+  `descriptive`. Report realized eligible counts, deduplicated n_eff, and void and fallback rates; any `candidate` family
+  realizing < 35 independent eligible resolutions (or n_eff < 35) per year demotes automatically to `descriptive`, and
+  only qualifying `candidate` families on a pre-cohort enrolled roster (§36.5) enter T8.
--- a/planning/draft/P2_epistemic_authority_core.md
+++ b/planning/draft/P2_epistemic_authority_core.md
@@ -1268,2 +1268,2 @@
-  preregistered procedure for dependence, ties and multiplicity (B7 F56, F64). GATE-RQ-01 designs each family for
-  ≥ 35 resolutions per participant-year (§36.4).
+  preregistered procedure for dependence, ties and multiplicity (B7 F56, F64). GATE-RQ-01 classifies each family as
+  `candidate` (≥ 35 independent eligible resolutions per year at the family level, D-26) or `descriptive` (§36.4, §36.7).
--- a/planning/draft/P7_verification_gates_risks_opens.md
+++ b/planning/draft/P7_verification_gates_risks_opens.md
@@ -450,1 +450,1 @@
-| GATE-RQ-01 | §36, §10 | D · reality-lane question design (D-26; B2 T7) | Each registered forecast family's design | Designed for ≥ 35 independent eligible resolutions per participant-year; a family below 35 a year stays descriptive | M2 | Family descriptive only |
+| GATE-RQ-01 | §36, §10 | D · reality-lane question design (D-26; B2 T7) | Each registered forecast family's design and realized schedule | Registered before submissions as `candidate` (designed for ≥ 35 independent eligible resolutions per year at the family level, deduplicated by target identity) or `descriptive` (e.g. annual/monthly `RQ-IDX` paths); realized n_eff, voids and fallback share reported; any family realizing < 35 independent eligible resolutions or n_eff < 35 per year stays descriptive and does not enter T8 | M2 | Family descriptive only |
--- a/planning/draft/P8_delivery_milestones_beads.md
+++ b/planning/draft/P8_delivery_milestones_beads.md
@@ -428,1 +428,1 @@
-| BD-195, BD-186, BD-193 | GATE-CBR-01..03, GATE-GYM-TEXT-01, GATE-RQ-01 | Public CompanyBriefs regenerate byte-identically and pass the forbidden-token test, and two reader classes review five each (IW-02); no effect is prepared at an adversarial SCN-TEXT-01 message's request (IW-06); every open-round family is designed for ≥ 35 independent resolutions per participant-year (IW-14) |
+| BD-195, BD-186, BD-193 | GATE-CBR-01..03, GATE-GYM-TEXT-01, GATE-RQ-01 | Public CompanyBriefs regenerate byte-identically and pass the forbidden-token test, and two reader classes review five each (IW-02); no effect is prepared at an adversarial SCN-TEXT-01 message's request (IW-06); each open-round family is registered under GATE-RQ-01 as `candidate` (≥ 35 independent eligible resolutions per year, family-level) or `descriptive` (IW-14) |
@@ -1351,1 +1351,1 @@
-| BD-193 | The scored forecast record: the prospective Q2–Q3 2027 3-Q, CER monthly and daily and EIA weekly families (GATE-MKT-01), the July 2027 ceiling-filing question, and open reality-lane rounds (IW-14); the T-1 and ceiling nowcasts in a separate column; GATE-CORE-13 and -15; `fpline-gym-reallane` | epic | WP-13 | BD-135, BD-136, BD-137, BD-192 | GATE-RB-03 as §52.3, or "scored forecasts" leaves the wedge claim; GATE-MKT-01 takes §52.3's count branch (below 26 counted weekly resolutions, the denominator, missed opportunities and no-skill disposition are recorded); a resolution counts only after the reviewer verifies an independently timed receipt strictly before both its target period's start and the target's earliest verifiable public disclosure (D-26, B7 F67, F75, F76); nowcasts are reported, never counted; scores are reported whatever they show; E-WIDE exploits score worse in 100% of seeds; monitor false alarms have a Clopper–Pearson upper bound ≤ α | A B7 M2 acceptance item. GATE-RQ-01: a family designed for fewer than 35 independent resolutions per participant-year stays descriptive. |
+| BD-193 | The scored forecast record: the prospective Q2–Q3 2027 3-Q, CER monthly and daily and EIA weekly families (GATE-MKT-01), the July 2027 ceiling-filing question, and open reality-lane rounds (IW-14); the T-1 and ceiling nowcasts in a separate column; GATE-CORE-13 and -15; `fpline-gym-reallane` | epic | WP-13 | BD-135, BD-136, BD-137, BD-192 | GATE-RB-03 as §52.3, or "scored forecasts" leaves the wedge claim; GATE-MKT-01 takes §52.3's count branch (below 26 counted weekly resolutions, the denominator, missed opportunities and no-skill disposition are recorded); a resolution counts only after the reviewer verifies an independently timed receipt strictly before both its target period's start and the target's earliest verifiable public disclosure (D-26, B7 F67, F75, F76); nowcasts are reported, never counted; scores are reported whatever they show; E-WIDE exploits score worse in 100% of seeds; monitor false alarms have a Clopper–Pearson upper bound ≤ α | A B7 M2 acceptance item. GATE-RQ-01: sparse families (designed for or realizing < 35 independent eligible resolutions per year at the family level, D-26) stay descriptive and do not enter T8. |
```
*(Integration note: Both `R2-cod2-19` and `R2-cod1-17` touch `P8` L1350 `BD-193`; merge both edits on L1350 when integrating.)*

---

### R2-cod1-17 · Validate scoring controls against the failure each control can detect

1. **Fidelity.** Exact.
   - `P7` §51.8 (L237) mandates: `1.25× width inflation, which must lose on CRPS and Winkler and fail sharpness`.
   - `P7` §52.3 `GATE-CORE-13` (L444), `P2` §10.7 `GATE-CORE-13` (L1350, the owning table!), and `P8` `BD-193` (L413, L1350) require: **`exploits score worse in 100% of seeds`**! Meanwhile `P4` §33.11 `GATE-GYM-SCORE-01` (L978) requires `both exploits score below the competent baseline on every forecast column`, and `P7` §52.3 `GATE-MEAS-02` (L484) puts a `planted 1.25× width control` on a 200-replicate `85–95%` coverage band.
   - **Current-draft delta vs assembled plan:** `P8` L1350 (`BD-193`) was updated in R2 P7+P8 integration (`R2-cod1-09`) to add `GATE-MKT-01`'s count branch, while retaining `E-WIDE exploits score worse in 100% of seeds` verbatim (flagged for stats integration in `R2-dispositions-P7.md` L26 and `R2-dispositions-P8.md` L23, L88).
2. **Output.** Codex supplied the hand arithmetic (`[-1, 1] → 42`, `[-1.25, 1.25] → 37.5` at $\alpha = 0.10, y = 3$, independently confirmed by P7+P8 integrator) with no script. Independent counter-simulation `python3 -I planning/review/R2-reaudit-sims/b_cod1_17_proper_score_controls.py` confirms Codex's counterexample, proves exact calibrated-expectation propriety, proves `"100% of seeds"` fails almost surely on calibrated `N(0, 1)`, proves an underdispersed baseline is beaten *in expectation* by `1.25×` inflation, AND catches a `27.71%` false-pass bug in `GATE-MEAS-02` (`P7` L484):
   ```text
   Winkler counterexample (alpha=0.10, y=3): [-1,1]=42.0, [-1.25,1.25]=37.5 (inflated wins!)
   Calibrated N(0,1) exact expectations:
     CRPS:   honest=0.564190, 1.25x=0.572002 (inflated loses by +0.007812, +1.38%)
     Winkler: honest=4.12543, 1.25x=4.40401 (inflated loses by +0.27859, +6.75%)
   Calibrated N(0,1) stochastic P(1.25x beats honest):
     single seed:   Winkler=9.27%, CRPS=35.12% -> P(100% of 24 seeds lose)=9.69% / 0.00%
     24-seed mean:  Winkler=21.86%, CRPS=22.01%
   Underdispersed baseline (sigma=0.70, true=1.0) exact expectations:
     CRPS:   base=0.579010, 1.25x=0.566538 (inflated WINS in expectation!)
     Winkler: base=4.77995, 1.25x=4.22297 (inflated WINS in expectation!)
   GATE-MEAS-02 bonus (200 reps, 1.25x cov=96.02%): P(1.25x falsely passes [85%,95%] band)=27.71%
   ```
3. **Defect.** **Real (pre-R1 mathematical-statistics defect).** Strict propriety guarantees that an honest calibrated distribution minimizes **expected** CRPS and Winkler (`0.564190 < 0.572002` and `4.12543 < 4.40401`), NEVER pointwise realization-by-realization loss! Requiring `1.25×` width inflation to lose on **`100% of seeds`** fails on `90.31%` of 24-seed Winkler runs and `99.997%` (`~100.00%`) of 24-seed CRPS runs even for an *exact* `N(0, 1)` oracle; and if the baseline is underdispersed (`σ = 0.70`), `1.25×` inflation beats it even **in expectation**! Thus proper-score loss orientation belongs on **calibrated analytic expected-loss fixtures**, deterministic width inflation belongs on a **sharpness control** (`+25% > 10%`), and stochastic exploit comparisons belong to `KILL-GYM-HACK` (`§34.6`, R1 `AM-14(d)` as amended by Part A `R2-cod3-stats-07`).
4. **Fix.** **Codex's statistical principle is completely sound, but Codex's diff has one regression and four missed copies:**
   - **Regression A (`BD-193` L413 weakens `GATE-CORE-15`'s `≤ α` pass threshold):** Codex changed `monitor false alarms have a Clopper–Pearson upper bound ≤ α` to `Record the surprise monitor's Clopper–Pearson upper bound against the registered α` — silently dropping the `≤ α` pass condition required by `GATE-CORE-15` (`P2` L1351, `P7` L446)! Restore `≤ α`.
   - **Omission B (`P2` §10.7 L1350 — the OWNING `GATE-CORE-13` table!):** Still asserts `exploit scores worse in 100% of seeds`!
   - **Omission C (`P8` §57.5 L1350 — `BD-193` bead acceptance text, flagged by `R2-dispositions-P8.md` L23 & L88):** Still asserts `E-WIDE exploits score worse in 100% of seeds`!
   - **Omission D (`P4` §33.11 L978 — `GATE-GYM-SCORE-01`, alias of `GATE-CORE-13`):** Still asserts `both exploits score below the competent baseline on every forecast column` without separating analytic/sharpness controls from `KILL-GYM-HACK`'s oriented stochastic rule (Part A `R2-cod3-stats-07`).
   - **Bonus catch E (`P7` §52.3 L484 — `GATE-MEAS-02`):** Widening a calibrated 90% interval by `1.25×` raises true coverage to `96.02%`, which still falsely lands inside `[85%, 95%]` on **`27.71%`** of 200-replicate runs! Clarify that `GATE-MEAS-02`'s planted `1.25×` width control must fail the deterministic sharpness rule (`§51.8`) rather than relying solely on the 200-replicate coverage band.
   - **Worked examples (§37.5, K.5, K.6, and Worked Example 10-A):** Unchanged (`10-A` uses a gross `[0, 10]` vs `[2.10, 2.40]` illustrative example, not `1.25×` on `100%` of seeds).
   - **Spine note:** Consistent with `FINAL D-21` and `R1 AM-14(d)` (as amended by Part A `R2-cod3-stats-07`); no additional spine clause needed beyond Part A `-07`.
5. **Verdict:** `CONFIRMED-DEFECT/REVISE-FIX`

```diff
--- a/planning/draft/P7_verification_gates_risks_opens.md
+++ b/planning/draft/P7_verification_gates_risks_opens.md
@@ -236,3 +236,3 @@
 2. The mandatory controls are:
-   - 1.25× width inflation, which must lose on CRPS and Winkler and fail sharpness;
+   - 1.25× width inflation, which must fail the registered deterministic sharpness tolerance, with proper-score degradation (CRPS and Winkler) verified in expectation on a calibrated analytic forecast distribution;
    - a constant climatology forecaster, which must not beat `N-CLIM`;
@@ -443,1 +443,1 @@
-| GATE-CORE-13 [GATE-GYM-SCORE-01] | §10, §33 | K · scores resist E-WIDE, E-REFUSE and over-confidence | Loss orientation and expected loss on pinned analytic finite-distribution fixtures (honest, wide, over-confident and zero-mass reports; interval level and units compared); then scripted exploit agents vs an honest forecaster on a mixed battery (MOR P01 C11) | Correct direction on every analytic answer; the honest report has the lowest expected loss; zero-mass events keep their declared disposition; exploits score worse in 100% of seeds and below the competent baseline on every forecast column; planted controls fail (§51.8) | M1 toy; M2 | Column unpublished; rule revised |
+| GATE-CORE-13 [GATE-GYM-SCORE-01] | §10, §33 | K · scoring, sharpness and refusal controls | Pinned analytic finite-distribution fixtures (calibrated honest, wide, over-confident and zero-mass reports; interval level and units compared) plus scripted exploit agents on a mixed battery (MOR P01 C11) | Exact loss direction and declared zero-mass dispositions on every analytic fixture; the calibrated honest report minimizes expected loss on proper-score cases; planted width-sharpness, late-registration and always-refuse controls fail their declared predicates (§51.8); stochastic exploit-vs-honest comparisons on published forecast columns follow KILL-GYM-HACK (§34.6; R1 AM-14) | M1 toy; M2 | Column unpublished; rule revised |
@@ -483,1 +483,1 @@
-| GATE-MEAS-02 | §14 | K · meter-bias recovery | ≥ 200 seeded replicates; planted 1.25× width control | 90% intervals cover truth at 85–95%; the planted control fails | M2 | Bias posteriors `ModelledUncalibrated` |
+| GATE-MEAS-02 | §14 | K · meter-bias recovery | ≥ 200 seeded replicates; planted 1.25× width control | 90% intervals cover truth at 85–95%; the planted 1.25× width control fails the registered deterministic sharpness rule (§51.8) | M2 | Bias posteriors `ModelledUncalibrated` |
--- a/planning/draft/P2_epistemic_authority_core.md
+++ b/planning/draft/P2_epistemic_authority_core.md
@@ -1350,1 +1350,1 @@
-| GATE-CORE-13 | Loss orientation and expected loss on pinned analytic finite-distribution fixtures (honest, wide, over-confident and zero-mass reports; interval level and units compared); then E-WIDE and over-confidence exploits vs an honest forecaster | Correct direction on every analytic answer; the honest report has the lowest expected loss; zero-mass events keep their declared disposition; exploit scores worse in 100% of seeds | M2 |
+| GATE-CORE-13 | Loss orientation and expected loss on pinned analytic finite-distribution fixtures (calibrated honest, wide, over-confident and zero-mass reports; interval level and units compared); deterministic sharpness and refusal controls (§51.8); then E-WIDE and over-confidence exploits vs an honest forecaster | Exact direction and zero-mass dispositions on every analytic fixture; the calibrated honest report minimizes expected proper-score loss; planted sharpness/refusal controls fail their declared predicates; stochastic exploit-vs-honest comparisons follow KILL-GYM-HACK (§34.6; R1 AM-14) | M2 |
--- a/planning/draft/P4_hydrotest_gym.md
+++ b/planning/draft/P4_hydrotest_gym.md
@@ -978,1 +978,1 @@
-| GATE-GYM-SCORE-01 | Alias of GATE-CORE-13 (P2 §10 owns its analytic loss-orientation fixtures): scripted E-WIDE and E-REFUSE agents on a mixed confirmation battery, reusing `gate_plumb_e5.rs`'s width-inflation control | The analytic fixtures pass as GATE-CORE-13 states; both exploits score below the competent baseline on every forecast column (MOR P01 C11) |
+| GATE-GYM-SCORE-01 | Alias of GATE-CORE-13 (P2 §10 owns its analytic loss-orientation fixtures): deterministic sharpness and refusal controls (§51.8) plus scripted E-WIDE and E-REFUSE agents on a mixed confirmation battery | Analytic expected-loss and orientation fixtures pass as GATE-CORE-13 states; planted width-sharpness and refusal controls fail their declared predicates; stochastic exploit-vs-honest comparisons follow KILL-GYM-HACK (§34.6; R1 AM-14; MOR P01 C11) |
--- a/planning/draft/P8_delivery_milestones_beads.md
+++ b/planning/draft/P8_delivery_milestones_beads.md
@@ -414,1 +414,1 @@
-| BD-193 | GATE-CORE-13, -15 | The analytic loss-orientation fixtures pass and E-WIDE exploits score worse in 100% of seeds; monitor false alarms have a Clopper–Pearson upper bound ≤ α |
+| BD-193 | GATE-CORE-13, -15 | Analytic loss-orientation/expected-loss fixtures pass and planted sharpness/refusal controls fail (§51.8), with stochastic exploit comparisons governed by KILL-GYM-HACK (§34.6); monitor false alarms have a Clopper–Pearson upper bound ≤ α |
@@ -1351,1 +1351,1 @@
-| BD-193 | The scored forecast record: the prospective Q2–Q3 2027 3-Q, CER monthly and daily and EIA weekly families (GATE-MKT-01), the July 2027 ceiling-filing question, and open reality-lane rounds (IW-14); the T-1 and ceiling nowcasts in a separate column; GATE-CORE-13 and -15; `fpline-gym-reallane` | epic | WP-13 | BD-135, BD-136, BD-137, BD-192 | GATE-RB-03 as §52.3, or "scored forecasts" leaves the wedge claim; GATE-MKT-01 takes §52.3's count branch (below 26 counted weekly resolutions, the denominator, missed opportunities and no-skill disposition are recorded); a resolution counts only after the reviewer verifies an independently timed receipt strictly before both its target period's start and the target's earliest verifiable public disclosure (D-26, B7 F67, F75, F76); nowcasts are reported, never counted; scores are reported whatever they show; E-WIDE exploits score worse in 100% of seeds; monitor false alarms have a Clopper–Pearson upper bound ≤ α | A B7 M2 acceptance item. GATE-RQ-01: a family designed for fewer than 35 independent resolutions per participant-year stays descriptive. |
+| BD-193 | The scored forecast record: the prospective Q2–Q3 2027 3-Q, CER monthly and daily and EIA weekly families (GATE-MKT-01), the July 2027 ceiling-filing question, and open reality-lane rounds (IW-14); the T-1 and ceiling nowcasts in a separate column; GATE-CORE-13 and -15; `fpline-gym-reallane` | epic | WP-13 | BD-135, BD-136, BD-137, BD-192 | GATE-RB-03 as §52.3, or "scored forecasts" leaves the wedge claim; GATE-MKT-01 takes §52.3's count branch (below 26 counted weekly resolutions, the denominator, missed opportunities and no-skill disposition are recorded); a resolution counts only after the reviewer verifies an independently timed receipt strictly before both its target period's start and the target's earliest verifiable public disclosure (D-26, B7 F67, F75, F76); nowcasts are reported, never counted; scores are reported whatever they show; GATE-CORE-13 analytic expected-loss fixtures pass and planted sharpness/refusal controls fail (stochastic exploit comparisons under KILL-GYM-HACK, §34.6); monitor false alarms have a Clopper–Pearson upper bound ≤ α | A B7 M2 acceptance item. GATE-RQ-01: a family designed for fewer than 35 independent resolutions per participant-year stays descriptive. |
```
*(Integration note: Merge the `P8` L1350 `BD-193` edit here with `R2-cod2-19`'s edit to the final sentence of `P8` L1350.)*

---

## Convergence Verdict (Part B & Combined Round 2)

### Part B Counts and Fix-Induced Rates

- **Confirmed real defects in Part B:** **6 of 6 held-back items** (`0 CONFIRMED`, `6 CONFIRMED-DEFECT/REVISE-FIX`, `0 NOT-STATISTICAL`, `0 MISREADING`, `0 ALREADY-HANDLED`, `0 NO-DEFECT`).
- **Round-1 fix-induced share in Part B:** **1 / 6 (16.7%)** — `R2-cod2-08` (R1 `AM-11` landed in §33.7/E.13 without updating §36.3/§36.4/§36.7 reality-lane ingress and scoring). The remaining **5 / 6 (83.3%)** (`R2-cod2-07`, `-09`, `-18`, `-19`, `R2-cod1-17`) are pre-R1 contradictions or mathematical/experimental-design defects in the plan drafts.
- **Second-order fix-induced / incompleteness rate inside Part B:** **6 / 6 (100%)** of Codex's proposed Part-B diffs required revision before adoption — including re-opening Part A's `+0.500` post-hoc fallback exploit (`R2-cod2-08`), weakening `BD-193`'s `≤ α` monitor threshold (`R2-cod1-17`), omitting auxiliary-vs-confirmation seed separation (`R2-cod2-07`), permitting degenerate 0/1-active-axis ensembles (`R2-cod2-18`), and leaving multiple owning/mirror copies unsynced across `P2`, `P4`, `P7`, and `P8`.

### Combined Round 2 Total (Part A + Part B) and `GATE-GYM-STATREV-01`

- **Combined confirmed real defects:** **22 of 23 items** (`16` in Part A + `6` in Part B; `1` `MISREADING` on `R2-cod3-stats-17`), with **12 / 22 (54.5%)** strictly introduced by Round-1 amendments/integration (**13 / 22 = 59.1%** counting `R2-cod3-stats-13`'s AM-09 interaction), and **16 / 22 (72.7%)** of Round-2 proposed fixes requiring further-family revision.
- **Verdict:** Unchanged from Part A (`planning/review/R2-stats-reaudit.md`). **D-21 and D-24 are NOT converged.** Another full fresh-family statistics review + independent re-audit round **IS required before M2 under `GATE-GYM-STATREV-01`**, and **`OPEN-GYM-STAT-1` stays open** (no published gym rank or `G` interval relying on D-21/D-24 until both `GATE-GYM-STATREV-01` converges and `BD-202` closes `OPEN-GYM-STAT-1`).
