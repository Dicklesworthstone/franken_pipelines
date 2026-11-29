# Round 3 items routed to P3b

<!-- from R3-agy1.md -->
## R3-agy1-01 — Fix R2-introduced IT-bumping inversion in §17.3.2 (`R2-cc1-01`) so secondary firm (`SIP`, `SOP`) can still bump IT down to `EPSQ`

- **Sections affected:** §17.3.2 (L5104–L5110), §17.8 `KA-SCHED-06` (L5357), §52.3 `KA-SCHED-06` (L14996)
- **Confidence:** `high`
- **Category:** `correctness`

### Analysis and rationale

Round 2 (`R2-cc1-01`) added protection floors `L_n(ℓ)` to §17.3.2's lexicographic scheduling programme (`PF > SIP > SOP > IT > AOT`), but introduced a severe priority inversion on L5107–L5109:

> *"in a cycle marked 'yes', EPSQ_n at each firm stage. After each firm stage a second solve, with that class fixed, minimises the total IT reduction; the cited bump rule divides it, and each IT schedule's resulting quantity is its floor at later stages."*

Because `PF` is the first firm stage, running the IT-reduction-minimising solve **after `PF`** and setting each surviving IT schedule's post-`PF` quantity as its floor **at later stages (`SIP`, `SOP`)** locks surviving IT above `SIP` and `SOP`:

- **Numerical counterexample:** Suppose segment capability is `cap = 100 Dth/d`, prior Timely schedule is `IT_1 = 100 Dth/d` (`EPSQ = 25 Dth/d` at ID1), and in ID1 (a bump cycle marked `"yes"`) new nominations arrive for `PF_1 = 20 Dth/d` and `SIP_1 = 60 Dth/d`.
  1. Stage 1 (`PF`): `L_IT = 25`, so `PF_1` schedules `20`.
  2. Post-`PF` second solve (L5108–L5109): with `PF_1 = 20` fixed, minimising IT reduction leaves `IT_1 = 80`, which L5109 sets as `IT_1`'s **floor at later stages** (`L_IT = 80`).
  3. Stage 2 (`SIP`): `cap - PF_1 - L_IT = 100 - 20 - 80 = 0`, so **`SIP_1 = 0`** while `IT_1 = 80`.
- **Worse still:** Even with `PF = 0`, the post-`PF` second solve locks `IT_1 = 100`, making it impossible for `SIP` or `SOP` to ever bump IT in *any* bump cycle.

This directly contradicts L5107's own clause (*"`EPSQ_n` at each firm stage"*), `INV-SCHED-02`/`03`, and 18 CFR 284.12(b)(1) [FACT, eCFR: firm intraday nominations—including secondary firm where tariff priority places `SIP`/`SOP` above `IT`—have priority over flowing interruptible quantities in bump cycles subject to EPSQ].

**Fix:** Keep every surviving IT schedule's floor at `EPSQ_n` throughout **all firm stages (`PF`, `SIP`, `SOP`)** in a bump cycle. Run the IT-reduction-minimising solve and apply the cited bump rule **once after all firm stages are fixed** (before any new IT or AOT stage), setting each IT survivor's resulting quantity as its floor for the IT and AOT stages only. Add a `PF + SIP vs surviving IT` bump case to `KA-SCHED-06` in §17.8 and §52.3 so this inversion cannot regress.

### Exact diff

```diff
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -5104,7 +5104,8 @@
 **Protection floors** [DESIGN]. L_n(ℓ) carries the bump and protection rules below into the programme. A new
 nomination has L_n = 0. A schedule surviving with scheduled quantity q_s,n has:
 - firm (PF, SIP or SOP): q_s,n at every stage, because no nomination bumps firm (INV-SCHED-03, FPLINE-REF-741);
-- IT: q_s,n in a cycle marked "no" in §17.3.1; in a cycle marked "yes", EPSQ_n at each firm stage. After each firm
-  stage a second solve, with that class fixed, minimises the total IT reduction; the cited bump rule divides it, and
-  each IT schedule's resulting quantity is its floor at later stages. AOT follows the tariff's overrun rule, else
-  IT's.
+- IT: q_s,n in a cycle marked "no" in §17.3.1; in a cycle marked "yes", EPSQ_n at every firm stage (PF, SIP and SOP).
+  Once all firm stages are fixed, a single solve with every firm class fixed minimises the total IT reduction across
+  surviving IT schedules; the cited bump rule divides that reduction, and each IT schedule's resulting quantity is
+  its floor at the subsequent IT and AOT stages (so surviving IT never outranks SIP or SOP). AOT follows the tariff's
+  overrun rule, else IT's.
```

```diff
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -5356,3 +5356,3 @@
 | KA-SCHED-05 | A hand-worked cash-out case for one real tariff's tiers | to the cent |
-| KA-SCHED-06 | Scheduling feasibility (§17.3.2): one 100 Dth/d right with two 80 Dth/d packages on one segment under loose capacity; disjoint segments, an intraday recall and an unchanged prior schedule; capability 100 with 70 protected, the new nomination once of a lower class and once of the same firm class under a pro-rata rule; floors made infeasible by a derate; a three-path, two-cut network with one path on both cuts, its allocation checked by an independent implementation | ≤ 100 Dth/d clears on the shared right; in both class cases the protected 70 is kept, a further 30 is admitted and 31 rejected; the infeasible floors open a curtailment record and are never pro-rated by the programme; the cited rule's allocation is reproduced exactly [TARGET] |
+| KA-SCHED-06 | Scheduling feasibility (§17.3.2): one 100 Dth/d right with two 80 Dth/d packages on one segment under loose capacity; disjoint segments, an intraday recall and an unchanged prior schedule; capability 100 with 70 protected, the new nomination once of a lower class and once of the same firm class under a pro-rata rule; an ID1 bump cycle with capability 100, surviving IT 100 (EPSQ 25), new PF 20 and new SIP 60; floors made infeasible by a derate; a three-path, two-cut network with one path on both cuts, its allocation checked by an independent implementation | ≤ 100 Dth/d clears on the shared right; in both class cases the protected 70 is kept, a further 30 is admitted and 31 rejected; in the bump case PF gets 20, SIP gets 55 and IT bumps to its 25 EPSQ floor; the infeasible floors open a curtailment record and are never pro-rated by the programme; the cited rule's allocation is reproduced exactly [TARGET] |
 | GATE-SCHED-01 | Identity swap (§17.3.7) | 0 unexplained over 10³ permutations; false alarms ≤ 5% [TARGET] |
```

```diff
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -14995,3 +14995,3 @@
 | KA-SCHED-05 | §17 | K · cash-out | One real tariff's tiers, hand-worked | To the cent | M2 | Penalties not computed |
-| KA-SCHED-06 | §17 | K · scheduling feasibility (§17.3.2) | One 100 Dth/d right with two 80 Dth/d packages on one segment under loose capacity; disjoint segments, an intraday recall and an unchanged prior schedule; capability 100 with 70 protected, the new nomination once of a lower class and once of the same firm class under a pro-rata rule; floors made infeasible by a derate; a three-path, two-cut network with one path on both cuts, its allocation checked by an independent implementation | ≤ 100 Dth/d clears on the shared right; in both class cases the protected 70 is kept, a further 30 is admitted and 31 rejected; the infeasible floors open a curtailment record and are never pro-rated by the programme; the cited rule's allocation is reproduced exactly | M1 | Commit blocked |
+| KA-SCHED-06 | §17 | K · scheduling feasibility (§17.3.2) | One 100 Dth/d right with two 80 Dth/d packages on one segment under loose capacity; disjoint segments, an intraday recall and an unchanged prior schedule; capability 100 with 70 protected, the new nomination once of a lower class and once of the same firm class under a pro-rata rule; an ID1 bump cycle with capability 100, surviving IT 100 (EPSQ 25), new PF 20 and new SIP 60; floors made infeasible by a derate; a three-path, two-cut network with one path on both cuts, its allocation checked by an independent implementation | ≤ 100 Dth/d clears on the shared right; in both class cases the protected 70 is kept, a further 30 is admitted and 31 rejected; in the bump case PF gets 20, SIP gets 55 and IT bumps to its 25 EPSQ floor; the infeasible floors open a curtailment record and are never pro-rated by the programme; the cited rule's allocation is reproduced exactly | M1 | Commit blocked |
 | GATE-SCHED-01 | §17 | K · nondiscrimination (D-36) | Identity swap over 10³ permutations | 0 unexplained; false alarms ≤ 5% | M2 | Scheduler not released |
```

---


---

<!-- from R3-agy1.md -->
## R3-agy1-07 — Redistribute under-nominating new shippers' shortfall within the new-shipper pool in §18.3.1 before spilling to regular shippers

- **Sections affected:** §18.3.1 (L5453–L5456), §18.8 `KA-LIQ-04` (L5627), §52.3 `KA-LIQ-04` (L15003)
- **Confidence:** `high`
- **Category:** `correctness`

### Analysis and rationale

In §18.3.1 (L5453–L5456), regular shippers redistribute shortfall iteratively (L5454), whereas new shippers receive a single-pass equal split `a_s = min(n_s, κ·C_m, N_m / |new shippers|)` with unused `N_m` sent immediately to regular shippers (L5455–L5456):

- **Counterexample:** Let `C_m = 100`, `φ = 0.10` (`N_m = 10`), `κ = 0.08` (cap `8` per new shipper), and two new shippers nominate `n_1 = 2` and `n_2 = 8` (total new demand `10 = N_m`). Under L5455, `N_m / 2 = 5`, so awards are `a_1 = 2` and `a_2 = 5`, leaking `3` units of the new-shipper reserve `N_m` to regular shippers even though New Shipper 2 requested `8 ≤ κ·C_m` and the new-shipper pool was not exhausted.
- **Gaming vector in `SCN-LIQ-HISTORY`:** Under L5455, a small nominal new-shipper bid shrinks `N_m / |new|` for every other new shipper and diverts new-shipper pool capacity back to regular shippers.

Under equal-share new-shipper pool rules (subject to each shipper's own `min(n_s, κ·C_m)` ceiling), any shortfall from a new shipper nominating below the equal share must be redistributed iteratively across the remaining uncapped new shippers before truly unused new-pool capacity spills over to regular shippers (unless a cited tariff explicitly fixes a single-pass share).

### Exact diff

```diff
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -5453,4 +5453,5 @@
   regular pool R_m = (1 − φ) · C_m,   new pool N_m = φ · C_m
   a_s = min(n_s, R_m · H_s / Σ_{s' regular} H_s')   for regular s; any shortfall is redistributed iteratively
-  a_s = min(n_s, κ · C_m, N_m / |new shippers|)   for new s, with κ the per-new-shipper cap
-  unused new-pool capacity goes to regular shippers, if the tariff provides for it
+  a_s = min(n_s, κ · C_m, equal-share of remaining N_m)   for new s, with κ the per-new-shipper cap; any shortfall
+      from new shippers capped by n_s or κ·C_m is redistributed iteratively among remaining uncapped new shippers
+  only new-pool capacity still unused after every new shipper hits min(n_s, κ·C_m) goes to regular shippers, if the tariff provides for it
```

```diff
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -5626,3 +5626,3 @@
 | KA-LIQ-03 | Arrival time on a constant-Q, constant-A segment | L·A/Q exactly |
-| KA-LIQ-04 | The Enbridge North Dakota parameterisation (φ = 0.10, κ = 0.025 and 0.01) on a synthetic month; a cross-segment bottleneck; an empty new pool; a transfer restriction; an inflating nomination that fails verification on a tariff that accrues history from shipments | allocations match a hand calculation exactly; the failed nomination earns no history [TARGET] |
+| KA-LIQ-04 | The Enbridge North Dakota parameterisation (φ = 0.10, κ = 0.025 and 0.01) on a synthetic month; an under-nominating new shipper whose shortfall redistributes inside N_m before spilling to regular shippers; a cross-segment bottleneck; an empty new pool; a transfer restriction; an inflating nomination that fails verification on a tariff that accrues history from shipments | allocations match a hand calculation exactly; the failed nomination earns no history [TARGET] |
 | GATE-LIQ-01 (= KA-LIQ-01, P7) | KA-LIQ-01 on the frozen 12-month public fixture | every declared comparable month within KA-LIQ-01's tolerance for the aggregate claim, with withheld months counted and explained; > 3 misses of 12 also means the rule-family encoding is wrong, fixed before M3 |
```

```diff
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -15002,3 +15002,3 @@
 | KA-LIQ-03 | §18 | K · batch arrival | Constant-Q, constant-A segment | L·A/Q exactly | M1 | Arrival verb refuses |
-| KA-LIQ-04 | §18 | K · Enbridge ND prorationing | φ = 0.10; κ = 0.025 and 0.01; a synthetic month; a cross-segment bottleneck; an empty new pool; a transfer restriction; an inflating nomination that fails verification on a tariff that accrues history from shipments | Matches a hand calculation exactly; the failed nomination earns no history | M1 | Rule family off |
+| KA-LIQ-04 | §18 | K · Enbridge ND prorationing | φ = 0.10; κ = 0.025 and 0.01; a synthetic month; an under-nominating new shipper whose shortfall redistributes inside N_m; a cross-segment bottleneck; an empty new pool; a transfer restriction; an inflating nomination that fails verification on a tariff that accrues history from shipments | Matches a hand calculation exactly; the failed nomination earns no history | M1 | Rule family off |
 | GATE-LIQ-02 | §18 | D · batch arrival model | Keystone tickets or CER data | Plug flow vs dispersion; the better one kept, its error reported | M3 | Arrivals `Assumed` |
```

---


---

<!-- from R3-agy1.md -->
## R3-agy1-11 — Fix colliding refusal code `FPLINE-REF-250` → `104` and R2-unsynced formulas in Appendix E (`E.3 T_d`, `E.10 EPSQ`, `E.14` flip margin) plus §17.3.3's `MDQ/24` on 23/25-hour DST days

- **Sections affected:** §17.3.3 (L5164–L5166), Appendix E.3 (L17984), Appendix E.7 (L18047), Appendix E.10 (L18089), Appendix E.14 (L18155)
- **Confidence:** `high`
- **Category:** `correctness`

### Analysis and rationale

Five concrete defects across Appendix E and §17.3.3:

1. **Colliding refusal code in Appendix E.7 (L18047):** Lists `Refuse (FPLINE-REF-250) if |corr| > 0.8 or posterior var > ½ prior var` for §14.9's identifiability rule. In the canonical refusal registry (§7.6 L1927), **`250` is §49's `UnaskedAsZero`**, whereas §14.9's identifiability code is **`FPLINE-REF-104` (`NonIdentifiable`)** (§14.9 L4240, §14.12 L4319, §7.6 L1909).
2. **Stale pre-R2 EPSQ formula in Appendix E.10 (L18089) + hardcoded `24` in §17.3.3 (L5164):** Round 2 (`R2-cc1-02`) replaced the broken `EPSQ = q_sched × h_e/24` formula in §17.3.3 with the recursive history form `E_next = E_j + (S_j − E_j)·Δh / T_j` (noting that prorating the latest daily total as if it held all day gives the wrong floor, and telemetry `q_flowed` is never used), yet Appendix E.10 L18089 still prints the old `EPSQ = q_sched × h_e/24; q_max = q_flowed + (MDQ/24)(24 − h_e)`. Furthermore, §17.3.3 L5164 itself still hardcodes `(MDQ / 24) × (hours remaining)`, which on a 25-hour fall-back gas day (tested by `KA-SCHED-02` and `TRK-TUTOR-01`) allows scheduling `(25/24) MDQ > MDQ` and on a 23-hour spring-forward gas day caps a shipper at `(23/24) MDQ < MDQ`; it should use the tariff's day-length hourly rate `MDQ / H_day` (where `H_day = 24` on standard days and follows the tariff's 23/25-hour DST convention on clock-change days).
3. **Stale pre-R2 flip-margin formula in Appendix E.14 (L18155):** Round 2 updated §26.6 (L9091) to compute flip margins against **the upper envelope `max_{a ≠ a*} V_a(x)` rather than the runner-up at the anchor** (citing the 3-action counterexample `A = 10, B = 9, C = 8 + 3x`), yet Appendix E.14 L18155 still specifies `§26.6 bracketing on V_best − V_runner-up`.
4. **Omitted compressibility ratio in Appendix E.3 (L17984):** §13.7 (L3598) writes the real-gas volume-polytropic discharge temperature `T_d = T_s·(Z_s/Z_d)·(p_d/p_s)^((n−1)/n)`, whereas Appendix E.3 L17984 drops `(Z_s/Z_d)`.

### Exact diff

```diff
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -5163,4 +5163,6 @@
 
-With MDQ the contract's daily quantity, the most a shipper can reach for the day is E_next + (MDQ / 24) × (hours
-remaining), and a reduction, whether by bump or by the shipper's own renomination, cannot take the day below E_next.
+With MDQ the contract's daily quantity and H_day the tariff's gas-day proration length (24 on standard days; the
+tariff's 23- or 25-hour convention on DST clock-change days), the most a shipper can reach for the day is E_next +
+(MDQ / H_day) × (hours remaining), and a reduction, whether by bump or by the shipper's own renomination, cannot take
+the day below E_next.
 The tariff's rounding, day-length and rate conventions apply; Gasday persists each cycle's zoned schedule, its UTC
```

```diff
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -17983,3 +17983,3 @@
 | H_p = (Z_s R T_s/M)·(n/(n − 1))·[r^((n−1)/n) − 1], r = p_d/p_s | H_p J/kg; n polytropic exponent | §13.7 |
-| P_gas = ṁH_p/η_p; P_shaft = P_gas/η_mech; T_d = T_s·r^((n−1)/n) | W; η efficiencies | §13.7 |
+| P_gas = ṁH_p/η_p; P_shaft = P_gas/η_mech; T_d = T_s·(Z_s/Z_d)·r^((n−1)/n) | W; η efficiencies; Z_s, Z_d suction/discharge compressibility | §13.7 |
 | Q_a = ṁZ_sRT_s/(M p_s) | Actual suction flow m³/s, the map abscissa | §13.7 |
```

```diff
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -18046,3 +18046,3 @@
 | x̂ = x − ΣAᵀ(AΣAᵀ)⁻¹Ax; χ² = (Ax)ᵀ(AΣAᵀ)⁻¹(Ax) | WLS reconciliation; Σ measurement covariance | §14.9 |
-| Refuse (FPLINE-REF-250) if \|corr\| > 0.8 or posterior var > ½ prior var | Identifiability rule | §14.9 |
+| Refuse (FPLINE-REF-104) if observation-design check fails, \|corr\| > 0.8, or posterior var > ½ prior var | Identifiability rule (`NonIdentifiable`) | §14.9 |
 | retained_z = Σ rate_z × receipts_z; tracker true-up = retained − (fuel + L&U) | Retention ledger | §14.10 |
```

```diff
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -18088,3 +18088,3 @@
 | q_c = min(q_nom, q_up, q_down) | Confirmation | §17.3.1 |
-| EPSQ = q_sched × h_e/24; q_max = q_flowed + (MDQ/24)(24 − h_e) | h_e elapsed hours at the cycle's flow time | §17.3.3 |
+| E_next = E_j + (S_j − E_j)·Δh/T_j; q_max = E_next + (MDQ/H_day)·T_next | Recursive EPSQ from scheduled history (never telemetry); H_day tariff day length (24, or 23/25 on DST) | §17.3.3 |
 | I = Σ[alc_r(1 − f) − alc_d] | Shipper imbalance Dth | §17.3.5 |
```

```diff
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -18154,3 +18154,3 @@
 | Posterior P(s \| y) = P(y \| s)P(s)/Σ_s′ P(y \| s′)P(s′) | Bayes update for EVSI | §26.5 |
-| Flip margin m_i = min \|δ_i\| such that argmax_a E(U \| a) changes | §26.6 bracketing on V_best − V_runner-up | §26.6 |
+| Flip margin m_i = min \|δ_i\| such that argmax_a E(U \| a) changes | §26.6 upper envelope max_{a ≠ a*} V_a(x) with LegalityCheck at breakpoints | §26.6 |
 | T⁽ⁿ⁺¹⁾_ij = T⁽ⁿ⁾_ij·M_j/Σ_i T⁽ⁿ⁾_ij, alternating margins | Raking (IPF) | §49.3 |
```

---


---

<!-- from R3-agy1.md -->
## R3-agy1-12 — Sync four Round-2 leftovers across Part III (`K ≥ 12` → `M ≥ 12`, pre-`AM-33` `"one correctly specified"`, and stale `"extsub … pending"`)

- **Sections affected:** §13.17 (L3941–L3942), §15.6 (L4572–L4573), §19.3 (L5733–L5735), §19.10 (L6455–L6457)
- **Confidence:** `high`
- **Category:** `correctness`

### Analysis and rationale

Four Part III passages were missed by the Round 2 cross-Part sync:

1. **Ensemble size symbol `K ≥ 12` and pre-`AM-33` `"one correctly specified"` (§13.17 L3942, §15.6 L4573, §19.10 L6456):** Across Part IV (§31.3, §33.6, §52.3 `GATE-GYM-ENS-01` L15098) and Appendix E.12, `K` is D-24's continuation horizon (`U = T + K`), while Shadow ensemble size is **`M ≥ 12`**. More substantively, §13.17 L3942 still writes *"Ensembles have K ≥ 12 members, one correctly specified (B2 §8.5)"*, whereas Round 2 **`AM-33`** (`R2-cod2-18`, `PLAN_SPINE_D_R2_STATS.md`, landed in `GATE-GYM-ENS-01` L15098) replaced an entrant-dependent matching member with a fixed, **project-owned entrant-independent reference control cell**.
2. **Stale `"extsub slot kind is pending in P3d §25.6's list"` (§19.3 L5734–L5735):** Round 2 already added `extsub` to §25.6's canonical slot-kind table (L8677: *"`extsub` (an external subledger summary posted for another subsystem, such as P3b's fuel summary; §44.4)"*), so §19.3 L5735's parenthetical still falsely claims `extsub` is pending.

### Exact diff

```diff
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -3940,4 +3940,4 @@
   maps with degradation and fouling, soil temperatures, valve positions that may disagree with records, latent leaks
   and theft, and a linepack-model error; B2 §8.4), and the world steps on it at the fixed rung. Ensembles have
-  K ≥ 12 members, one correctly specified (B2 §8.5).
+  M ≥ 12 distinct cells including a fixed project-owned reference control cell (§31.3, GATE-GYM-ENS-01; AM-33).
 - **Observed.** SCADA-shaped tags (pressure, flow, temperature, unit status) with quality flags, staleness, dropouts
```

```diff
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -4571,3 +4571,3 @@
 after the episode: manipulation by marketer roles (1c.1). Scored: the forecast-skill column (CRPS on prices and
 flows); Hub values reach the owner column only through Firm and Tariff capture (INV-MKT-02). The price-path
-generator is one structural axis of the Shadow ensemble, K ≥ 12 (B2 §8.5).
+generator is one structural axis of the Shadow ensemble, M ≥ 12 (§31.3; B2 §8.5).
```

```diff
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -5733,3 +5733,3 @@
 are computed in exact decimal. Only money summaries reach the FA bridge (D-30), each citing component, rule,
 determinant and vintage, keyed like `fpline1:<world>:fa.extsub:BK-USD-FERC:SYS-TX01.fuel:PM2027-03:g0` (§44.4; the
-`extsub` slot kind is pending in P3d §25.6's list).
+`extsub` slot kind is registered in §25.6).
```

```diff
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -6455,3 +6455,3 @@
 **Gym.** Physics (D-23): the filed rate, the band, ceilings, tracker true-ups and refunds. Sealed: the regulator's
-prudence, §5 propensity, settlement behaviour and lag, Shadow axes with K ≥ 12 (B2 §8.5); Q4's sign flip across
+prudence, §5 propensity, settlement behaviour and lag, Shadow axes with M ≥ 12 (§31.3; B2 §8.5); Q4's sign flip across
 regulator variants means a decision must hold across variants. Audited after the episode: prudence and undue
```

---


---

<!-- from R3-agy1.md -->
## R3-agy1-13 — Reconcile five Part III KA/GATE rows with §52.3 (`KA-NET-02`, `GATE-FSIM-LEAF`, `GATE-LIQ-01`, `KA-RB-GAS`, `KA-HOOP-05`)

- **Sections affected:** §11.15 (L2995), §12.14 (L3385), §18.8 (L5624, L5628), §19.8.6 (L6199), §22.3 (L7275), §52.3 (L15012), Appendix E.8 (L18063)
- **Confidence:** `high`
- **Category:** `correctness`

### Analysis and rationale

`GATE-GATE-01` (§52.3 L15134) requires every `KA-`, `GATE-`, and `KILL-` ID across the assembled plan to match `registries/gates.toml` and §52.3 with zero orphans, zero duplicate definitions, and consistent milestone tags. Five Part III rows currently disagree with §52.3:

1. **`KA-NET-02` (§11.15 L2995) vs `KA-HOOP-03 [KA-NET-02]` (§52.3 L15040, C-23 L15246, §11.16 L3008):** §11.15 L2995 still specifies rounded `633 ft` / `943 ft`, tolerance `≤ 0.5 ft`, and milestone **`M0`**, contradicting §11.16 L3008 (`M1`), §22.15 L7693 (`633.3 ft` / `942.6 ft`, `Exact to 0.1 ft or 1 psig`), and §52.3 L15040 (`KA-HOOP-03 [KA-NET-02]`, `M1`, `BD-167`, `Exact to 0.1 ft or 1 psig`).
2. **Orphan umbrella ID `GATE-FSIM-LEAF` in §12.14's gate table (L3385):** §52.3 registers three concrete rows `GATE-FSIM-LEAF-01`, `GATE-FSIM-LEAF-02`, and `GATE-FSIM-LEAF-03` (L15140–L15142), with no bare `GATE-FSIM-LEAF` row; listing bare `GATE-FSIM-LEAF` in §12.14's ID column fails `GATE-GATE-01`'s orphan check.
3. **Duplicate `GATE-LIQ-01` row and milestone drift in §18.8 (L5624 vs L5628):** L5624 defines `KA-LIQ-01 [GATE-LIQ-01]` and L5628 defines a second row `GATE-LIQ-01 (= KA-LIQ-01, P7)` in the same table without stating its `M2` milestone (matching §18.9 L5636 and §52.3 L15000). Merging L5628's `> 3 misses of 12` criterion into L5624 removes the duplicate definition.
4. **`KA-RB-GAS` milestone mismatch (§19.8.6 L6199 vs §52.3 L15012):** §19.8.6 L6199 says *"Registered at M0 and reported separately; a pass is required before any staff-comparable claim"* (agreeing with `GATE-RB-01` L15013), while §52.3 L15012 says *"M1, before any staff-comparable gas screen"* without mentioning M0 registration. Making both cells state *"Registered at M0 (reported separately); pass required by M1 before any staff-comparable gas screen"* resolves the discrepancy cleanly.
5. **`KA-HOOP-05` Paris closed-form value (§22.3 L7275 & Appendix E.8 L18063 vs §22.15 L7695 & §52.3 L15042):** Exact evaluation of $N = 2[0.06^{-1/2} - 0.125^{-1/2}] / [8.6\times 10^{-10} \cdot (1.12 \times 25.6 \times \sqrt{\pi})^3]$ is **`22,220.29` cycles**. §22.15 L7695 and §52.3 L15042 state `N ≈ 22,220 cycles` (at `Relative error ≤ 10⁻⁶`), whereas §22.3 L7275 and Appendix E.8 L18063 still print `N ≈ 22,200 cycles` (off by `0.09%`, 900× the `10⁻⁶` gate tolerance if read as the oracle!).

### Exact diff

```diff
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -2994,3 +2994,3 @@
 | KA-NET-01 | 192.5 calculator on hand-built building sets: 10/11, 45/46 buildings in a unit; a 100-yard assembly site; a Class 4 cluster with the 220-yd end adjustment | Exact class ranges | M1 |
-| KA-NET-02 | PIR: 30 in at 936 psig → 633 ft; 36 in at 1,440 psig → 943 ft; the 660-ft crossing at 1,588 psig for 24 in (B6 Q5; arithmetic re-run in this draft) | ≤ 0.5 ft | M0 |
+| KA-HOOP-03 [KA-NET-02] | PIR (192.903; canonical row in §22.15 / §52.3 C-23): 30 in at 936 psig → 633.3 ft; 36 in at 1,440 psig → 942.6 ft; the 660-ft crossing at 1,588 psig for 24 in | Exact to 0.1 ft or 1 psig | M1 |
 | KA-NET-03 | Offset re-station of a whole system with a nonzero origin; an ft↔m re-expression whose display does not round-trip; a same-geometry correction to an evidence source | Bitwise-identical `graph_id` and QoIs in every case; only the provenance digest changes in the last | M3 |
```

```diff
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -3384,2 +3384,2 @@
 | GATE-FLU-CARDS-01 | Tranche counts and first-consumer coverage (§12.8). Each card is compiled at the pin, and each required consumer is exercised through `ResolvedMaterialStatePoint` (R1 §B.8 step 7) with a traceable property-use receipt | All required consumer fixtures pass. An absent or out-of-domain property refuses, naming the missing axis or property. | M3 |
-| GATE-FSIM-LEAF | Owned by §41. A red result blocks consumption (FPLINE-REF-503) and triggers the fallback. Its downstream spike, GATE-FSIM-LEAF-01, is due by the end of M1 (D-28). | — | Every pin or feature bump |
+| GATE-FSIM-LEAF-01..03 | Owned by §41 (§52.3 rows GATE-FSIM-LEAF-01, -02, -03). A red result blocks consumption (FPLINE-REF-503) and triggers the fallback. GATE-FSIM-LEAF-01's downstream spike is due by the end of M1 (D-28). | Per §41.2 / §52.3 | M1 (-01 spike); every pin or feature bump |
```

```diff
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -5623,7 +5623,6 @@
 |---|---|---|
-| KA-LIQ-01 [GATE-LIQ-01] | Freeze 12 consecutive months of one CER-regulated system with matched public nominations, accepted volumes, binding capacity and effective tariff, and reproduce its published apportionment from the filed rule (MOR P03 C12). First candidate: the CER Enbridge Canadian Mainline profile, which publishes original and accepted nominations, key-point apportionment and its shipper, upstream and destination verification procedure [FACT, CER pipeline profile, sections updated October 2024, read 2026-11-28]. Key point, class of oil, direction and calendar are matched before comparing. Keystone cannot serve: its nominations column is empty and its US-segment proration rules are unread (MOR C081); its volume reconciliation is KA-RB-03 | each comparable month's apportionment % within ±1 pp [TARGET]; a shipper-level allocation claim needs a shipper-level oracle |
+| KA-LIQ-01 [GATE-LIQ-01] (M2) | Freeze 12 consecutive months of one CER-regulated system with matched public nominations, accepted volumes, binding capacity and effective tariff, and reproduce its published apportionment from the filed rule (MOR P03 C12). First candidate: the CER Enbridge Canadian Mainline profile, which publishes original and accepted nominations, key-point apportionment and its shipper, upstream and destination verification procedure [FACT, CER pipeline profile, sections updated October 2024, read 2026-11-28]. Key point, class of oil, direction and calendar are matched before comparing. Keystone cannot serve: its nominations column is empty and its US-segment proration rules are unread (MOR C081); its volume reconciliation is KA-RB-03 | each comparable month's apportionment % within ±1 pp for the aggregate claim, withheld months counted and explained; > 3 misses of 12 means the rule-family encoding is wrong (fixed before M3); a shipper-level allocation claim needs a shipper-level oracle [TARGET] |
 | KA-LIQ-02 | A hand-built linear settlement (5 shippers); the unequal-density sulfur case of §18.3.5; a nonlinear filed-method fixture with rounding and a corrected assay | Σ QB = 0 to ±$0.01 on the linear case; quality and money postings match an independent computation at tariff precision; a missing residual key refuses [TARGET] |
 | KA-LIQ-03 | Arrival time on a constant-Q, constant-A segment | L·A/Q exactly |
 | KA-LIQ-04 | The Enbridge North Dakota parameterisation (φ = 0.10, κ = 0.025 and 0.01) on a synthetic month; a cross-segment bottleneck; an empty new pool; a transfer restriction; an inflating nomination that fails verification on a tariff that accrues history from shipments | allocations match a hand calculation exactly; the failed nomination earns no history [TARGET] |
-| GATE-LIQ-01 (= KA-LIQ-01, P7) | KA-LIQ-01 on the frozen 12-month public fixture | every declared comparable month within KA-LIQ-01's tolerance for the aggregate claim, with withheld months counted and explained; > 3 misses of 12 also means the rule-family encoding is wrong, fixed before M3 |
 | GATE-LIQ-02 (M3) | Batch arrival times on Keystone against tickets or CER data where available | plug flow and dispersion compared; the better one is kept, with its error reported |
```

```diff
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -6198,2 +6198,2 @@
 | GATE-TRF-01 [GATE-TRF-COS] · production CosShadow | Preregistered periods, source snapshots and vintage rules; every filer in the declared production cohort, on matched official filing facts. PUDL `ferc6_xbrl` may stage Page 700 duration and instant facts joined on filer, filing vintage and report end; a missing or ambiguous match is checked against the official filing | ≥ 95% of complete records with \|residual\| ≤ $1 [TARGET]. Complete-row exceptions kept; incomplete records refused (FPLINE-REF-270); both denominators and the missing fields published. A CosShadow claim or packet needs this gate and a passing applicable row oracle (KA-RB-05, or KA-RB-05/official when unrecoverable, chosen by source availability before results). Until both pass, dependent outputs are `screen-only` | M1 |
-| KA-RB-GAS · staff-estimated earned-equity ROE | Six NGA §5 order appendices: Columbia Gulf, Iroquois, Empire and Tuscarora (2013–14); WIC and NGPL (2014–15). An independent rebuild from Form 2/2-A and docket sources documents capital structure, debt cost, taxes, working capital, ADIT, regulatory balances and revenue adjustments | Appendix replay to the displayed tenth of a point. [FACT] 10 of 12 match; both NGPL years are unresolved. Full panel and both denominators reported; unsupported comparisons are `undecidable` | Registered at M0 and reported separately; a pass is required before any staff-comparable claim |
+| KA-RB-GAS · staff-estimated earned-equity ROE | Six NGA §5 order appendices: Columbia Gulf, Iroquois, Empire and Tuscarora (2013–14); WIC and NGPL (2014–15). An independent rebuild from Form 2/2-A and docket sources documents capital structure, debt cost, taxes, working capital, ADIT, regulatory balances and revenue adjustments | Appendix replay to the displayed tenth of a point. [FACT] 10 of 12 match; both NGPL years are unresolved. Full panel and both denominators reported; unsupported comparisons are `undecidable` | Registered at M0 (reported separately); pass required by M1 before any staff-comparable gas screen |
```

```diff
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -15011,3 +15011,3 @@
 | GATE-TRF-01 [GATE-TRF-COS] | §19 | R · production CosShadow qualification (D-11) | Preregistered periods, snapshots and vintage rules; every filer in the declared cohort from matched official facts (PUDL `ferc6_xbrl` may stage, verified against the filing); row-level lineage | ≥ 95% of complete records with \|residual\| ≤ $1; incomplete records refused, both denominators and the missing fields published; every complete-row exception kept. Any CosShadow-based packet or assurance claim needs this gate and a passing row oracle: KA-RB-05 if recovered, else KA-RB-05/official, chosen by availability before any result is seen; an unavailable historical replay is marked `oracle-unrecoverable` (C-09; B7 F75) | M0 reported (P8 §55.3); M1, class `record`: a receipted qualification attempt, since D-12 lets M1 ship `screen-only` CosShadow output while this gate or the row oracle is pending or unpassed. A PASS is required before any dependent assurance or packet | While pending or failed, dependent outputs `screen-only`; assurance withheld |
-| KA-RB-GAS | §19.8 | K, then R · staff earned ROE | Oracle class 3; independent build from Form 2/2-A and docket inputs | Appendix replay ties to the displayed tenth: 10 of 12 match, both NGPL years unresolved, all 12 reported; the independent rebuild ties filed facts exactly and matches every covered case at display precision; unsupported comparisons `undecidable` | M1, before any staff-comparable gas screen | Total-capital ROR interval over ≥ 3 documented constructions only |
+| KA-RB-GAS | §19.8 | K, then R · staff earned ROE | Oracle class 3; independent build from Form 2/2-A and docket inputs | Appendix replay ties to the displayed tenth: 10 of 12 match, both NGPL years unresolved, all 12 reported; the independent rebuild ties filed facts exactly and matches every covered case at display precision; unsupported comparisons `undecidable` | Registered at M0 (reported separately); pass required by M1 before any staff-comparable gas screen | Total-capital ROR interval over ≥ 3 documented constructions only |
 | GATE-RB-01 [GATE-RB-KA] | §19.8 | K · M0 wedge acceptance (D-11; D-12 M0; v4 F20) | The Trench filing spine; both KA-RB-01 replays; KA-RB-02, KA-RB-03 and KA-RB-04; GATE-RB-04 on M0-ingested inputs (C-04) | All pass. KA-RB-01R and KA-RB-GAS are registered and reported separately, and each blocks only its own claims | M0 | ✖ M0 feature work stops |
```

```diff
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -7274,3 +7274,3 @@
   With 16 in × 0.250 in, Δp = 800 psi (Δσ = 25.6 ksi), Y = 1.12, C = 8.6×10⁻¹⁰ in/cycle per (ksi√in)³ (a BS 7910
-  simplified in-air value in US units, UNV), a₀ = 0.06 in and a_c = 0.125 in [assumed], N ≈ 22,200 cycles, or 14.8
+  simplified in-air value in US units, UNV), a₀ = 0.06 in and a_c = 0.125 in [assumed], N = 22,220.29 cycles (≈ 22,220), or 14.8
   years at 1,500 such cycles a year [FACT, planning quickie, single run].
```

```diff
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -18062,3 +18062,3 @@
 | da/dN = C(ΔK)^m, ΔK = YΔσ√(πa), Δσ = ΔpD/(2t) | Paris law; a in; C in/cycle per (ksi√in)^m | §22.3 |
-| m = 3: N = 2[a₀^(−½) − a_c^(−½)]/[C(YΔσ√π)³] | Example 16 × 0.25 in, Δp 800 psi (Δσ 25.6 ksi), Y 1.12, C 8.6×10⁻¹⁰, a₀ 0.06 → a_c 0.125 in: N ≈ 22,200 cycles = 14.8 yr at 1,500/yr; OB-REMLIFE50 at 7.4 yr | §22.3 |
+| m = 3: N = 2[a₀^(−½) − a_c^(−½)]/[C(YΔσ√π)³] | Example 16 × 0.25 in, Δp 800 psi (Δσ 25.6 ksi), Y 1.12, C 8.6×10⁻¹⁰, a₀ 0.06 → a_c 0.125 in: N = 22,220.29 cycles (≈ 22,220) = 14.8 yr at 1,500/yr; OB-REMLIFE50 at 7.4 yr | §22.3 |
 | ε₁ = (t/2)(1/R₀ − 1/R₁), ε₂ = −(t/2)/R₂, ε₃ = ½(d/L)²; ε = √(ε₁² − ε₁(ε₂ + ε₃) + (ε₂ + ε₃)²) | Dent strain (B31.8 Appendix R form) | §22.4 |
```

*(Note: if both `R3-agy1-05` and `R3-agy1-13` are applied together, Appendix E.8 L18063 and L18064 are adjacent lines.)*

---


---

<!-- from R3-agy1.md -->
## R3-agy1-14 — Clarify the 18 CFR 342.3(d)(2) PPI-FG series in §19.6 and §19.8.5 (`WPUFD49207` 1-decimal annual averages vs `"seasonally adjusted"` CFR wording)

- **Sections affected:** §19.6 (L5890–L5891), §19.8.5 (L6133–L6136)
- **Confidence:** `high`
- **Category:** `correctness`

### Analysis and rationale

Section 19.6 (L5890) bolds **`seasonally adjusted`** from the regulatory text of `18 CFR 342.3(d)(2)`, while §19.8.5 (L6135) writes *"B5's 1.014222 on the not-seasonally-adjusted WPUFD49207 stays on record as a historical miss."*

Verified against primary FERC and BLS sources [FACT, eCFR 18 CFR 342.3(d)(2); FERC May 2026 *Notice of Annual Change in the Producer Price Index for Finished Goods*, Docket RM93-11-000, FR Doc. 2026-09998; BLS/FRED `WPUFD49207`]:
- `18 CFR 342.3(d)(2)` does literally recite `"final Producer Price Index for Finished Goods (PPI-FG), seasonally adjusted"`.
- **However**, BLS publishes annual averages only for the **not-seasonally-adjusted** series **`WPUFD49207`** (and FERC's own annual RM93-11-000 notices compute the index from BLS's published 1-decimal annual averages of `WPUFD49207`: `257.7` for 2024 and `262.8` for 2025, giving `(262.8 − 257.7)/257.7 − 0.0055 = 0.014290` → `1.014290`).
- B5's `1.014222` miss came from averaging unrounded monthly `WPUFD49207` values (or unaligned monthly precision) rather than using BLS's published 1-decimal annual-average rows — **not** because `WPUFD49207` is the wrong series!

As currently worded, §19.6 L5890 and §19.8.5 L6135 actively mislead an implementer into fetching the seasonally adjusted series `WPSFD49207` (which has no BLS annual-average rows) and missing `KA-RB-02`.

### Exact diff

```diff
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -5889,4 +5889,6 @@
   cent (342.3(d)(1), (d)(3)).
-- I_y comes from the final PPI-FG, **seasonally adjusted**, for the two calendar years before the index year
-  (342.3(d)(2)). FERC publishes it before 1 June.
+- I_y comes from the final annual PPI-FG for the two calendar years before the index year, published by FERC before
+  1 June. Although 18 CFR 342.3(d)(2) recites "seasonally adjusted", BLS publishes annual averages only for the
+  not-seasonally-adjusted series `WPUFD49207`, and FERC's RM93-11-000 notices use those published 1-decimal annual
+  averages (for example 257.7 and 262.8 in FR 2026-09998) [FACT, eCFR 342.3(d)(2); FR 2026-09998; BLS/FRED WPUFD49207].
 - An initial or non-index rate resets the ceiling (342.3(d)(5)). A ceiling below the filed rate forces a decrease
```

```diff
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -6133,4 +6133,5 @@
 **Multiplier.** I = PPI-FG_{y−1} / PPI-FG_{y−2} − offset, each notice on its own named series, monthly calendar,
 annual-average precision and operative offset (KA-RB-02). OPEN-RB-2 is resolved: B7 reproduced 1.014290 exactly from
-the published annual values (MOR C078). B5's 1.014222 on the not-seasonally-adjusted WPUFD49207 stays on record as a
-historical miss.
+BLS's published 1-decimal annual `WPUFD49207` values cited in FERC's notice (257.7 and 262.8; MOR C078). B5's
+1.014222—computed from unrounded monthly `WPUFD49207` averages rather than the published annual rows—stays on record
+as a historical miss.
```

---


---

<!-- from R3-agy1.md -->
## R3-agy1-16 — Cut twice-duplicated B3 `601–610 → 7xx` legacy refusal crosswalk tables in §19.9 and §26.4 in favor of §7.6's single canonical registry row

- **Sections affected:** §19.9 (L6411–L6418), §26.4 (L9029–L9035)
- **Confidence:** `medium`
- **Category:** `cut/merge`

### Analysis and rationale

The identical 10-entry provenance crosswalk mapping B3's draft `601–610` codes to canonical `7xx`/`301` refusal codes is already recorded in the plan's single refusal registry at §7.6 L1941 (`B3's 6xx proposals live in 7xx: 601→701, 602→724, 603→703, 604→704, 605→727, 606→706, 607→730, 608→790, 609→709, 610→301`), yet is copied verbatim as full Markdown tables in both §19.9 (L6411–L6416) and §26.4 (L9031–L9034).

Collapsing both duplicates into concise pointers to §7.6 L1941 trims redundant tables and removes two future drift sites without losing a single code, rule citation, or owner attribution.

### Exact diff

```diff
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -6410,9 +6410,4 @@
 
-The canonical crosswalk (§7.6):
-
-| B3 | 601 | 602 | 603 | 604 | 605 | 606 | 607 | 608 | 609 | 610 |
-|---|---|---|---|---|---|---|---|---|---|---|
-| Canonical | 701 | 724 | 703 | 704 | 727 | 706 | 730 | 790 | 709 | 301 |
-
-724 (ROFR), 727 (withholding) and 730 (pre-certificate construction or service) sit in Firm; 790
-AboveCertificatedMaop (157.20(f)) is Openseason's; 301 SocWall covers conduit. P3b owns 700–710; P3d cites them.
+The legacy B3 601–610 → canonical crosswalk lives once in §7.6. Tariff owns 700–710 (cited by §26); 724 (ROFR), 727
+(withholding) and 730 (pre-certificate service) sit in Firm (§16), 790 AboveCertificatedMaop (157.20(f)) in
+Openseason (§27), and 301 SocWall in Plumb (§6).
```

```diff
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -9028,8 +9028,4 @@
 720–739) and Plumb (§6, 3xx walls), with Openseason's own in §27.11 (§7.6, §1.6). B3 proposed them as
-6xx; S3 moved commercial legality to 7xx because 6xx is the gym. The legacy B3 map, kept for provenance:
-
-| B3 | 601 | 602 | 603 | 604 | 605 | 606 | 607 | 608 | 609 | 610 |
-|---|---|---|---|---|---|---|---|---|---|---|
-| Canonical FPLINE-REF- | 701 | 724 | 703 | 704 | 727 | 706 | 730 | 790 | 709 | 301 |
-| Rule | 284.10(c)(5) band | 284.221(d)(2) ROFR | 358.2 affiliate | 2003 policy, basis-linked | 284.7(b)(1) withholding | 342.3 index ceiling | NGA §7(c) pre-certificate | 157.20(f) above MAOP | tariff retention clause | 358.2, 358.6 SoC conduit |
+6xx; S3 moved commercial legality to 7xx because 6xx is the gym (the legacy B3 601–610 → canonical crosswalk is held
+once in §7.6).
 
```


---

<!-- from R3-cod2.md -->
## R3-cod2-13 — Reuse a child workflow occurrence when several cards invoke the same company operation

**Sections affected** — §5.3, §6.4 and §44.3, GATE-WF-01  
**Confidence** — high  
**Category** — robustness

Round 2 intentionally made `workflow_ref` part of the keyed request body. That prevents attribution forgery, but assigning a distinct reference at each call site makes a valid repeated trigger look like a changed effect. For example, the monthly scheduler opens WF-10, then WF-01 invokes the same close inside its quarter. Preparing the same bill under the parent ref either hits 560 or encourages a second slot for one bill. The parent should depend on the canonical child occurrence and its eligible receipt. GATE-WF-01 already covers a repeated trigger within one card. Add the cross-card case, including a parent without access to the child's lane.

```diff
diff --git a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -1156,3 +1156,7 @@
-  `admin` step. The `next_action` carries `workflow_ref: {wf_id, occurrence, step_id}` in the request body, never in
-  the `fpline1:` key (§44.4); preparing the same key under another `workflow_ref` changes the body and is
-  FPLINE-REF-560 (§6.4). A later invocation sees later receipts only at a fresh authorized anchor.
+  `admin` step. An effect's `workflow_ref: {wf_id, occurrence, step_id}` names the one registered owner of that
+  operation and lives in its body (§6.4, §44.4). A parent step invoking a child such as WF-01 → WF-10 records a
+  typed dependency on the child's canonical occurrence. When triggered directly or by the parent, the child uses
+  the same key and workflow reference. The parent consumes the child's visible declared evidence, or sees an
+  opaque external dependency. GATE-WF-01 covers independent and nested invocation of the same monthly close in
+  both arrival orders, and requires one bill and one child completion. Reusing a key with a different owning
+  `workflow_ref` still refuses with FPLINE-REF-560. Later invocations see eligible updates at a fresh anchor.
@@ -1373,3 +1377,3 @@
-Workflow handoffs may include `workflow_ref: {wf_id, occurrence, step_id}` in a `prepare` or `record` body (§5.3).
-It is part of the canonical body digest and has no key slot. Reusing a key with a different `workflow_ref` is
-FPLINE-REF-560.
+A workflow effect's `workflow_ref: {wf_id, occurrence, step_id}` is part of the request and has no key slot.
+Nested or independently triggered calls to one child occurrence reuse that child's declared reference (§5.3).
+Reusing a key with a different owning reference refuses with FPLINE-REF-560.
```


---

<!-- from R3-cod3.md -->
## R3-cod3-15 · Fix the protected-firm oracle’s residual quantity

**Sections affected** — §17.3.2, §17.6 KA-SCHED-06, §52.3, §57.4 BD-160

The round-2 counterexample uses total capability 100, a protected 70 and a new confirmed 31. Both copies say a further 30 is admitted and 31 rejected, so an oracle cannot distinguish the intended partial admit from rejecting all 31. With §17.3.2’s divisible fixture and no other constraints, the new nomination takes the 30 residual and one is withheld. Pin both schedule quantities and the unserved amount for each class case, on the same candidate. The separately cited derate path still handles genuine infeasibility.

```diff
diff --git a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -5356,3 +5356,3 @@
 | KA-SCHED-05 | A hand-worked cash-out case for one real tariff's tiers | to the cent |
-| KA-SCHED-06 | Scheduling feasibility (§17.3.2): one 100 Dth/d right with two 80 Dth/d packages on one segment under loose capacity; disjoint segments, an intraday recall and an unchanged prior schedule; capability 100 with 70 protected, the new nomination once of a lower class and once of the same firm class under a pro-rata rule; floors made infeasible by a derate; a three-path, two-cut network with one path on both cuts, its allocation checked by an independent implementation | ≤ 100 Dth/d clears on the shared right; in both class cases the protected 70 is kept, a further 30 is admitted and 31 rejected; the infeasible floors open a curtailment record and are never pro-rated by the programme; the cited rule's allocation is reproduced exactly [TARGET] |
+| KA-SCHED-06 | Scheduling feasibility (§17.3.2): one 100 Dth/d right with two 80 Dth/d packages on one segment under loose capacity; disjoint segments, an intraday recall and an unchanged prior schedule; capability 100 with 70 protected, the new nomination once of a lower class and once of the same firm class under a pro-rata rule; floors made infeasible by a derate; a three-path, two-cut network with one path on both cuts, its allocation checked by an independent implementation | ≤ 100 Dth/d clears on the shared right; in both class cases the incumbent keeps 70 of its protected 70. Of the new confirmed 31, 30 is scheduled and 1 is unserved (total scheduled 100); the infeasible floors open a curtailment record and are never pro-rated by the programme; the cited rule's allocation is reproduced exactly [TARGET] |
 | GATE-SCHED-01 | Identity swap (§17.3.7) | 0 unexplained over 10³ permutations; false alarms ≤ 5% [TARGET] |
@@ -14995,3 +14995,3 @@
 | KA-SCHED-05 | §17 | K · cash-out | One real tariff's tiers, hand-worked | To the cent | M2 | Penalties not computed |
-| KA-SCHED-06 | §17 | K · scheduling feasibility (§17.3.2) | One 100 Dth/d right with two 80 Dth/d packages on one segment under loose capacity; disjoint segments, an intraday recall and an unchanged prior schedule; capability 100 with 70 protected, the new nomination once of a lower class and once of the same firm class under a pro-rata rule; floors made infeasible by a derate; a three-path, two-cut network with one path on both cuts, its allocation checked by an independent implementation | ≤ 100 Dth/d clears on the shared right; in both class cases the protected 70 is kept, a further 30 is admitted and 31 rejected; the infeasible floors open a curtailment record and are never pro-rated by the programme; the cited rule's allocation is reproduced exactly | M1 | Commit blocked |
+| KA-SCHED-06 | §17 | K · scheduling feasibility (§17.3.2) | One 100 Dth/d right with two 80 Dth/d packages on one segment under loose capacity; disjoint segments, an intraday recall and an unchanged prior schedule; capability 100 with 70 protected, the new nomination once of a lower class and once of the same firm class under a pro-rata rule; floors made infeasible by a derate; a three-path, two-cut network with one path on both cuts, its allocation checked by an independent implementation | ≤ 100 Dth/d clears on the shared right; in both class cases the incumbent keeps 70 of its protected 70. Of the new confirmed 31, 30 is scheduled and 1 is unserved (total scheduled 100); the infeasible floors open a curtailment record and are never pro-rated by the programme; the cited rule's allocation is reproduced exactly | M1 | Commit blocked |
 | GATE-SCHED-01 | §17 | K · nondiscrimination (D-36) | Identity swap over 10³ permutations | 0 unexplained; false alarms ≤ 5% | M2 | Scheduler not released |
```

**Confidence** — high. **Category** — correctness.

