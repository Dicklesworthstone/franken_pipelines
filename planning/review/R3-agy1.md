# Round 3 Plan Review — `agy1` (Part III §11–§28, Engineering / Commercial / Integrity / Accounting / Filings)

- **Reviewer:** `agy1` (Gemini)
- **Scope read in full:** `COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md` Part III §11–§28 (L2566–L9866), plus Part 0 (L99–L403), `planning/PLAN_SPINE.md` §D + status block, `planning/PLAN_SPINE_D_R2_STATS.md`, Appendix E (L17941–L18158), Appendix H (L18302–L18574), §7.6, §39.7, §44.3–§44.4, §52.3, and the Round 2 disposition/sync records (`R2-dispositions-P3a..P3d.md`, `R2-sync-report.md`).
- **Scope boundary:** Does not re-audit D-21/D-24/R2 statistics (`cc-stats` lane); only flags Part III leftovers contradicting `PLAN_SPINE_D_R2_STATS.md` (`AM-33`) or Part IV/Appendix E.
- **Changes proposed:** 16, ranked by expected value. Every engineering/financial equation was checked numerically in Python and every regulatory/standard `FACT` was verified against primary sources (eCFR Title 18 / Title 49 / Title 40, FERC orders/notices, IEC 60534-2-1 / Fisher Catalog 12, DNV-RP-F101, ASME B31.8 Appendix R, EPA Subpart W).

---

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

## R3-agy1-02 — Fix R2-introduced control-valve expansion factor `Y` bug in §13.8 (`R2-cc1-04`) and sync Appendix E.3 (`x_TP` in `Y`)

- **Sections affected:** §13.8 (L3647), Appendix E.3 (L17990)
- **Confidence:** `high`
- **Category:** `correctness`

### Analysis and rationale

Round 2 (`R2-cc1-04`) updated §13.8's gas control-valve sizing formula to cap $x = \Delta p / p_1$ at $F_\gamma x_{TP}$ when attached fittings (reducers/expanders) are present, but left $x_T$ (rather than $x_{TP}$) in the expansion factor $Y$:

> *"x = Δp/p₁, capped at F_γ·x_T (F_γ·x_TP with attached fittings) in both Y and √x (choked flow); Y = 1 − x/(3·F_γ·x_T), so Y ≥ 0.667"*

Under IEC 60534-2-1 / ANSI/ISA-75.01.01 and Fisher *Control Valve Handbook* / Catalog 12 §2 [FACT, Emerson Fisher *Control Valve Handbook* & IEC 60534-2-1], when attached fittings are present, $x_{TP}$ replaces $x_T$ in **both** the critical drop ratio limit ($x_{\text{choked}} = F_\gamma x_{TP}$) **and** the denominator of the expansion factor:
$$Y = 1 - \frac{x}{3 F_\gamma x_{TP}}.$$

Keeping $x_T$ in $Y$ while capping $x$ at $F_\gamma x_{TP}$ directly falsifies the text's own assertion *"so Y ≥ 0.667"*:
- With $F_\gamma = 1.30/1.40$, $x_T = 0.50$, and $x_{TP} = 0.70$, at choked flow $x = F_\gamma x_{TP}$ the written formula produces $Y = 1 - 0.70/(3 \times 0.50) = 0.5333 < 0.667$ (a **20% flow under-prediction** at choke; for $x_{TP} \ge 3 x_T$, $Y \le 0$).
- With $x_T = 0.50$ and $x_{TP} = 0.35$, at choked flow it produces $Y = 1 - 0.35/(3 \times 0.50) = 0.7667$ (a **15% flow over-prediction**).

Meanwhile, Appendix E.3 (L17990) still omits $x_{TP}$ entirely.

### Exact diff

```diff
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -3646,3 +3646,3 @@
 | Pressure regulator | Complementarity between three regimes: regulating (p_out = p_set, p_in ≥ p_set + Δp_min), wide-open (p_in − p_out = Δp_valve(ṁ, C_v,max)) and closed (ṁ = 0) | Solved as a smoothed selector, like a station. Outlet temperature is isenthalpic, T_out ≈ T_in − μ_JT·(p_in − p_out), with μ_JT from the EOS (§12.5). It feeds dew-point and hydrate margins (G-HYD-6). |
-| Control valve (gas) | Q = N₉·F_p·C_v·p₁·Y·√(x/(M·T₁·Z)) with molecular mass M, or the same with N₇ and specific gravity G_g in place of N₉ and M; x = Δp/p₁, capped at F_γ·x_T (F_γ·x_TP with attached fittings) in both Y and √x (choked flow); Y = 1 − x/(3·F_γ·x_T), so Y ≥ 0.667; F_γ = κ/1.40. In scfh, psia and °R (standard conditions 60 °F), N₇ = 1,360 and N₉ = 7,320 | IEC 60534-2-1 / ANSI/ISA-75.01 sizing form [FACT, V-S: Fisher *Control Valve Sizing*, Catalog 12 §2 (Emerson, Feb 2018), Table 2 on p. 2-3 and pp. 2-12–2-13; the standard's own edition not fetched]. C_v(opening) is a card, and it records which constant and units it uses. |
+| Control valve (gas) | Q = N₉·F_p·C_v·p₁·Y·√(x/(M·T₁·Z)) with molecular mass M, or the same with N₇ and specific gravity G_g in place of N₉ and M; letting x_T,eff = x_T without fittings and x_TP with attached fittings, x = min(Δp/p₁, F_γ·x_T,eff) in both Y and √x (choked flow); Y = 1 − x/(3·F_γ·x_T,eff), so Y ≥ 2/3 (≈ 0.667); F_γ = κ/1.40. In scfh, psia and °R (standard conditions 60 °F), N₇ = 1,360 and N₉ = 7,320 | IEC 60534-2-1 / ANSI/ISA-75.01 sizing form [FACT, V-S: Fisher *Control Valve Sizing*, Catalog 12 §2 (Emerson, Feb 2018), Table 2 on p. 2-3 and pp. 2-12–2-13; the standard's own edition not fetched]. C_v(opening) is a card, and it records which constant and units it uses. |
 | Block valve, MLV | Open (zero-length pipe) or closed (ṁ = 0). Moving: C_v(t) along the closure curve. | A fast closure on liquids routes to L2 (INV-HYD-08) |
```

```diff
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -17989,3 +17989,3 @@
 | Example: Z 0.88, 288.15 K, M 17.4 g/mol, n/(n − 1) = 4.0, r 1.34, η 0.82 → H_p 36.8 kJ/kg; at 386.8 kg/s (1.6 Bcf/d) P = 17.4 MW (23,300 hp), fuel 4,750 Dth/d (LHV) or about 5,260 Dth/d (0.32%, HHV at HHV/LHV 1.108 [HYP]); η_mech = 1 | §13.7 worked case | §13.7 |
-| Q = N₉F_pC_v p₁Y√(x/(MT₁Z)) (or N₇ with G_g in place of N₉ and M). Use x = min(Δp/p₁, F_γx_T) in Y = 1 − x/(3F_γx_T) and in √x | IEC 60534-2-1 gas sizing; C_v valve coefficient | §13.8 |
+| Q = N₉F_pC_v p₁Y√(x/(MT₁Z)) (or N₇ with G_g in place of N₉ and M). With x_T,eff = x_T (or x_TP with attached fittings), use x = min(Δp/p₁, F_γx_T,eff) in Y = 1 − x/(3F_γx_T,eff) and in √x | IEC 60534-2-1 gas sizing; C_v valve coefficient; Y ≥ 2/3 | §13.8 |
 | T_out ≈ T_in − μ_JT·Δp | Regulator, isenthalpic; μ_JT Joule–Thomson coefficient K/Pa | §13.8 |
```

---

## R3-agy1-03 — Fix §24.3's EPA Equation W-14A (`− V·C`, not `× C`) and `KA-BLOW-01` worked case (omitted `− p₂/Z₂`, off by 0.246 MMscf = 24× gate tolerance)

- **Sections affected:** §24.3 (L8166–L8175), §23.9 (L7995–L7997), Appendix E.9 (L18080)
- **Confidence:** `high`
- **Category:** `correctness`

### Analysis and rationale

Section 24.3 contains two coupled defects in its blowdown physics and Subpart W reporting equations:

1. **Reconstructed EPA Equation W-14A gives zero emissions when a blowdown is nitrogen-purged (L8167, Appendix E.9 L18080):**
   Under 40 CFR 98.233(i)(2)(i) [FACT, eCFR 40 CFR 98.233(i); EPA Subpart W Technical Support Document], the purge factor `C` is defined as **`1` if the unique physical volume is *not* purged** and **`0` if it *is* purged using non-GHG gases** (matching Equation W-14B's end pressure `P_{a,e,p} = 0` when purged with non-GHG gases vs atmospheric pressure when unpurged). The plan reconstructs W-14A as:
   $$E = N \cdot V \cdot C \cdot \frac{(459.67 + T_s) P_a}{(459.67 + T_a) P_s Z_a}.$$
   Multiplying the entire expression by `C` implies that blowing down a 900 psig pipeline and purging it with nitrogen (`C = 0`) emits **`0 scf`** of natural gas, while not purging (`C = 1`) overcounts by one atmospheric pipe volume `V`. In EPA's published Equation W-14A [FACT, 40 CFR 98.233(i)(2)(i) & EPA Subpart W TSD], `V·C` is **subtracted** (representing the 1 physical volume of gas retained at atmospheric pressure when unpurged, and `0` retained when purged with N₂):
   $$E_{s,n} = N \cdot \left( V \cdot \frac{(459.67 + T_s) P_a}{(459.67 + T_a) P_s Z_a} - V \cdot C \right).$$
   Check equivalence against W-14B at $T_a = T_s, Z_a = 1$: unpurged ($C = 1, P_{a,e} = P_s = 14.7\text{ psia}$) gives $V(P_a/P_s) - V = V(P_a - P_s)/P_s$; N₂-purged ($C = 0, P_{a,e} = 0$) gives $V(P_a/P_s)$.

2. **The §24.3 worked case (`KA-BLOW-01`, tolerance `Exact to 0.01 MMscf`) drops `− p₂/Z₂` (L8171–L8175, echoed at §23.9 L7996):**
   L8159 gives `V_std = V·(T_s/T)·[p₁/Z(p₁, T) − p₂/Z(p₂, T)]/p_s` with `p_s = 14.7 psia`. For 10 mi of 30 in × 0.375 in pipe (`D_i = 29.25 in`), `V = (π/4)(29.25/12)²(52,800) = 246,384.3 ft³` (0.2464 MMscf). Venting *"from 900 psig to atmosphere at 60 °F"* means `p₁ = 914.7 psia` and **`p₂ = 14.7 psia` (`Z(p₂) = 1.0`)**:
   - At `Z = 0.87`: `V_std = 246,384.3 × (914.7/0.87 − 14.7/1.0) / 14.7 =` **`17.38 MMscf`** (317 t CH₄ at 95% mole CH₄ and EPA's 0.0192 kg/ft³), **not** `17.62 MMscf` (321 t).
   - At `Z = 1.0`: `V_std = 246,384.3 × (914.7 − 14.7) / 14.7 =` **`15.08 MMscf`** (`13.2%` low), **not** `15.33 MMscf`.
   - Pulldown to 300 psig (`p₁ = 314.7 psia, Z = 0.95`) then vented to atmosphere (`p₂ = 14.7 psia`): `V_std = 246,384.3 × (314.7/0.95 − 14.7) / 14.7 =` **`5.31 MMscf`** (**`69.5%`** reduction), **not** `5.55 MMscf` (`68.5%`).

   The plan's `17.62 / 15.33 / 5.55 MMscf` were computed with `p₂ = 0` (vacuum / N₂ purge), omitting `V = 0.2464 MMscf` — **24× larger than `KA-BLOW-01`'s `0.01 MMscf` tolerance** — so any faithful implementation of L8159 fails `KA-BLOW-01` immediately.

### Exact diff

```diff
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -7994,4 +7994,4 @@
 law derives from the operator's observations, never the sealed release onset or the agent's bookkeeping (§22.9; MOR
 C035). In `Sim` each notice is a `SimAct`; elsewhere a draft for the human filer (`filing_claim` false). A rupture
-emptying the §24.3 section would lose about 17.6 MMscf, so ordinary section sizes cross the 3 MMcf line; a planned
+emptying the §24.3 section to atmosphere would lose about 17.4 MMscf, so ordinary section sizes cross the 3 MMcf line; a planned
 blowdown is intentional and is not.
```

```diff
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -8166,10 +8166,14 @@
 excluded; engineering estimates are allowed for emergency blowdowns [FACT, eCFR 98.233(i)]. The eCFR shows the
-equations as images. This draft reconstructs W-14A as E = N·V·C·(459.67 + T_s)·P_a /
-((459.67 + T_a)·P_s·Z_a) [DESIGN, reconstructed from the variable definitions; KA-BLOW-02 pins it to EPA's published
-form at M1, §24.8]. Both estimates are kept, and their difference is reported as `basis_gap` (INV-EMIS-02).
+equations as images. Consistent with EPA's Subpart W Technical Support Document and Equation W-14B's purge boundary
+(P_{a,e,p} = 0 when purged with non-GHG gas), W-14A subtracts retained atmospheric gas via the purge factor C (1 if
+not purged, 0 if purged with non-GHG gas): E = N·[V·(459.67 + T_s)·P_a / ((459.67 + T_a)·P_s·Z_a) − V·C] [DESIGN,
+pending KA-BLOW-02 pinning to EPA's published eCFR image at M1, §24.8]. Both estimates are kept, and their difference
+is reported as `basis_gap` (INV-EMIS-02).
 
 **Worked case [FACT, planning quickie, single run; inputs assumed].** 10 mi of 30 in × 0.375 in pipe (D_i = 29.25 in)
-gives V = 246,384 ft³. From 900 psig to atmosphere at 60 °F with Z = 0.87 the release is 17.62 MMscf, about 321 t
-CH₄ at 95% mole methane; the Z = 1 default gives 15.33 MMscf, 13% low. Pulling down to 300 psig (Z = 0.95) with a
-portable or in-line compressor before venting leaves 5.55 MMscf, a 68.5% reduction. Were the loss unintentional (a
-rupture), it would exceed the 3 MMcf criterion of 191.3(1)(iii), which §23.9's automaton evaluates.
+gives V = 246,384 ft³ (0.2464 MMscf). Venting from 900 psig (914.7 psia) to atmosphere (p₂ = 14.7 psia, Z₂ = 1.0,
+unpurged) at 60 °F with Z₁ = 0.87 releases 17.38 MMscf, about 317 t CH₄ at 95% mole methane (purging the residual
+atmospheric volume with N₂ to p₂ = 0 adds 0.25 MMscf, to 17.62 MMscf); the Z = 1 default gives 15.08 MMscf, 13.2%
+low. Pulling down to 300 psig (314.7 psia, Z₁ = 0.95) with a portable or in-line compressor before venting to
+atmosphere leaves 5.31 MMscf, a 69.5% reduction (5.55 MMscf if N₂-purged). Were the loss unintentional (a rupture),
+it would exceed the 3 MMcf criterion of 191.3(1)(iii), which §23.9's automaton evaluates.
```

```diff
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -18079,3 +18079,3 @@
 | V_std = V(T_s/T)[p₁/Z₁ − p₂/Z₂]/p_s | Blowdown volume at standard conditions | §24.3 |
-| E = N·V·C·(459.67 + T_s)P_a/((459.67 + T_a)P_sZ_a) | Subpart W W-14A form; °F, psia | §24.3 |
+| E = N·[V·(459.67 + T_s)P_a/((459.67 + T_a)P_sZ_a) − V·C] | Subpart W W-14A form; °F, psia; C = 1 unpurged, 0 N₂-purged | §24.3 |
 | ṁ₀ = C_dAp₀√(γM/(ZRT₀))·(2/(γ + 1))^((γ+1)/(2(γ−1))) | Choked vent flow | §24.3 |
```

---

## R3-agy1-04 — Remove the unconservative `1.05` mean-bias factor from §22.2's DNV-RP-F101 Part B allowable-stress card and `KA-HOOP-01` table

- **Sections affected:** §22.2 (L7203–L7215)
- **Confidence:** `high`
- **Category:** `correctness`

### Analysis and rationale

Section 22.2 (L7203–L7204) directly contradicts Appendix E.8 (L18058) and DNV-RP-F101 Part B itself:

- **§22.2 L7203–L7204:** *"DNV-RP-F101, single defect, allowable-stress form [UNV]. Q = √(1 + 0.31·(L/√(D·t))²) and P_f = **1.05**·(2t·UTS/(D − t))·(1 − d/t)/(1 − (d/t)/Q)."*
- **Appendix E.8 L18058:** *"DNV-RP-F101: Q = √(1 + 0.31(L/√(Dt))²); P_f = 2tσ_u(1 − d/t)/[(D − t)(1 − (d/t)/Q)]"* (no `1.05`!).

Under DNV-RP-F101 [FACT, DNV-RP-F101 Part B vs Part A], the Part B (Allowable Stress Design) characteristic failure pressure $P_f$ for a single longitudinal defect has **no `1.05` multiplier** (and safe working pressure applies explicit modelling and operational usage factors $F_1 \cdot F_2 \le 1$); `1.05` is solely the empirical **mean** burst-capacity model-bias calibration factor $P_{\text{cap}}$ used in structural reliability modeling (Part A, alongside partial safety factors $\gamma_m, \gamma_d$), never an allowable-stress / regulatory failure pressure.

Because §22.2's `KA-HOOP-01` table (L7211–L7215) baked `1.05` into all three DNV-RP-F101 entries, every value is inflated by +5% (unconservative):

| Feature (30" × 0.375" X52, UTS 66 ksi, MAOP 936 psig) | Plan table (with `1.05`) | DNV-RP-F101 Part B (unfactored `1.00`, matching E.8) |
|---|---|---|
| `d/t = 0.50, L = 6 in` | `1,358 (1.451)` | **`1,294 (1.382)`** (`1293.8`) |
| `d/t = 0.60, L = 12 in` | `960 (1.026)` | **`914 (0.977)`** (`914.5`, **below MAOP!**) |
| `d/t = 0.80, L = 2 in` | `1,457 (1.557)` | **`1,388 (1.483)`** (`1388.1`) |

Notice the safety-critical sign flip on row 2 (`d/t = 0.60, L = 12 in`): the bogus `1.05` flips predicted failure pressure from `914 psig (FPR = 0.977 < 1.0)` to `960 psig (FPR = 1.026 > 1.0)`. Any reliability mean bias belongs solely in the gym's sealed model-error law `ε_f` (§22.13), never in the burst card.

### Exact diff

```diff
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -7202,14 +7202,16 @@
 
-**DNV-RP-F101, single defect, allowable-stress form [UNV].** Q = √(1 + 0.31·(L/√(D·t))²) and
-P_f = 1.05·(2t·UTS/(D − t))·(1 − d/t)/(1 − (d/t)/Q). It is usually *less* conservative than B31G. In the
-`RegulatoryBasis` it is therefore admissible only when the operator has attested a 192.712(b)(1) notification record.
-Otherwise it runs as `BestEstimate` only (INV-SAFE-10).
+**DNV-RP-F101, single defect, Part B unfactored capacity form [UNV].** Q = √(1 + 0.31·(L/√(D·t))²) and
+P_f = (2t·UTS/(D − t))·(1 − d/t)/(1 − (d/t)/Q) (Appendix E.8; Part B safe working pressure multiplies P_f by usage
+factors F₁·F₂, whereas the empirical 1.05 mean burst-capacity bias belongs only in a reliability model-error law ε_f
+of §22.13, never in P_f). Because P_f uses UTS it is often *less* conservative than B31G. In the `RegulatoryBasis` it
+is therefore admissible only when the operator has attested a 192.712(b)(1) notification record. Otherwise it runs as
+`BestEstimate` only (INV-SAFE-10).
 
 **Worked known answers [FACT, planning quickie, single run; inputs assumed, reproducing B6 Q10].** 30 in × 0.375 in,
 X52 (S = 52 ksi, UTS 66 ksi), MAOP 936 psig (72% SMYS).
 
 | Feature | Original B31G | Modified B31G | DNV-RP-F101 | Modified B31G with the Grade A default (S = 30 ksi) |
 |---|---|---|---|---|
-| d/t = 0.50, L = 6 in | 1,158 psig (FPR 1.237) | 1,183 (1.264) | 1,358 (1.451) | 763 (0.815) |
-| d/t = 0.60, L = 12 in | 974 (1.041) | 921 (0.984) | 960 (1.026) | 594 (0.635) |
-| d/t = 0.80, L = 2 in | 1,261 (1.347) | 1,288 (1.376) | 1,457 (1.557) | 831 (0.888) |
+| d/t = 0.50, L = 6 in | 1,158 psig (FPR 1.237) | 1,183 (1.264) | 1,294 (1.382) | 763 (0.815) |
+| d/t = 0.60, L = 12 in | 974 (1.041) | 921 (0.984) | 914 (0.977) | 594 (0.635) |
+| d/t = 0.80, L = 2 in | 1,261 (1.347) | 1,288 (1.376) | 1,388 (1.483) | 831 (0.888) |
```

---

## R3-agy1-05 — Add the ASME B31.8 Appendix R outside-surface dent strain equation `ε_o` to §22.4 and Appendix E.8 (prevents >5× underprediction)

- **Sections affected:** §22.4 (L7307–L7311), Appendix E.8 (L18064)
- **Confidence:** `high`
- **Category:** `correctness`

### Analysis and rationale

Section 22.4 (L7309–L7310) and Appendix E.8 (L18064) give only a **single** combined-strain formula for *"the inside and outside surfaces"*:

> *"Circumferential bending is ε₁ = (t/2)(1/R₀ − 1/R₁), longitudinal bending ε₂ = −(t/2)/R₂ and extension ε₃ = ½(d/L)². The combined strain is ε = √(ε₁² − ε₁(ε₂ + ε₃) + (ε₂ + ε₃)²), on the inside and outside surfaces."*

Under ASME B31.8 Nonmandatory Appendix R [FACT, ASME B31.8 Appendix R], that formula is **only the inside-surface strain** $\varepsilon_i$. On the **outside surface**, the bending components $\varepsilon_1$ and $\varepsilon_2$ reverse sign while the extensional membrane strain $\varepsilon_3 \ge 0$ keeps its sign, giving a distinct expression:
$$\varepsilon_i = \sqrt{\varepsilon_1^2 - \varepsilon_1(\varepsilon_2 + \varepsilon_3) + (\varepsilon_2 + \varepsilon_3)^2}, \qquad \varepsilon_o = \sqrt{\varepsilon_1^2 + \varepsilon_1(-\varepsilon_2 + \varepsilon_3) + (-\varepsilon_2 + \varepsilon_3)^2},$$
and the governing strain is $\varepsilon = \max(\varepsilon_i, \varepsilon_o)$ (with the edition's plastic-strain prefactor—e.g. $2/\sqrt{3}$ where applicable—carried by the card's `edition` field and verified when `OPEN-SAFE-2` closes).

- **Numerical counterexample:** For a `30 in × 0.375 in` pipe (`R₀ = 15 in`) with a dent `d = 2.0 in` (6.7% OD), `L = 8.0 in`, `R₁ = 8.0 in`, `R₂ = 4.0 in`:
  - $\varepsilon_1 = -0.01094$, $\varepsilon_2 = -0.04688$, $\varepsilon_3 = +0.03125$.
  - Inside surface: $\varepsilon_i = \mathbf{1.39\%}$ (well below the 6% screen, because $\varepsilon_2$ and $\varepsilon_3$ cancel).
  - Outside surface: $\varepsilon_o = \mathbf{7.33\%}$ (**5.28× larger**, exceeding the 6% screen because $-\varepsilon_2$ and $+\varepsilon_3$ add!).

Evaluating only the inside-surface equation systematically misses outside-surface peak strain whenever longitudinal bending and membrane extension cancel on the inside wall.

### Exact diff

```diff
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -7307,4 +7307,6 @@
 **Geometric strain card [UNV, ASME B31.8 nonmandatory Appendix R form].** Let R₀ be the pipe radius, R₁ the dent's
 circumferential radius, R₂ its longitudinal radius, d its depth and L its length. Circumferential bending is
 ε₁ = (t/2)(1/R₀ − 1/R₁), longitudinal bending ε₂ = −(t/2)/R₂ and extension ε₃ = ½(d/L)². The combined strain is
-ε = √(ε₁² − ε₁(ε₂ + ε₃) + (ε₂ + ε₃)²), on the inside and outside surfaces.
+evaluated separately on the inside surface, ε_i = √(ε₁² − ε₁(ε₂ + ε₃) + (ε₂ + ε₃)²), and the outside surface (where
+bending strains reverse sign relative to ε₃), ε_o = √(ε₁² + ε₁(−ε₂ + ε₃) + (−ε₂ + ε₃)²), taking ε = max(ε_i, ε_o)
+(with any edition-specific 2/√3 equivalent-strain prefactor pinned by the card edition when OPEN-SAFE-2 closes).
```

```diff
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -18063,3 +18063,3 @@
 | m = 3: N = 2[a₀^(−½) − a_c^(−½)]/[C(YΔσ√π)³] | Example 16 × 0.25 in, Δp 800 psi (Δσ 25.6 ksi), Y 1.12, C 8.6×10⁻¹⁰, a₀ 0.06 → a_c 0.125 in: N ≈ 22,200 cycles = 14.8 yr at 1,500/yr; OB-REMLIFE50 at 7.4 yr | §22.3 |
-| ε₁ = (t/2)(1/R₀ − 1/R₁), ε₂ = −(t/2)/R₂, ε₃ = ½(d/L)²; ε = √(ε₁² − ε₁(ε₂ + ε₃) + (ε₂ + ε₃)²) | Dent strain (B31.8 Appendix R form) | §22.4 |
+| ε₁ = (t/2)(1/R₀ − 1/R₁), ε₂ = −(t/2)/R₂, ε₃ = ½(d/L)²; ε_i = √(ε₁² − ε₁(ε₂ + ε₃) + (ε₂ + ε₃)²), ε_o = √(ε₁² + ε₁(−ε₂ + ε₃) + (−ε₂ + ε₃)²), ε = max(ε_i, ε_o) | Dent strain (B31.8 Appendix R inside/outside surfaces) | §22.4 |
 | ε_b = Δκ·D/2; ε_c = 0.5t/D − 0.0025 + 3000(pD/(2tE))² | Bending strain from curvature change; CSA Z662 compressive limit | §22.5 |
```

---

## R3-agy1-06 — Cap `S/W ≤ 1` (and guard `W = 0`) in §25.4.2's FERC AFUDC formula and test `S > W` in `KA-FA-01`

- **Sections affected:** §25.4.2 (L8472–L8486), §25.14 `KA-FA-01` (L8891), §52.3 `KA-FA-01` (L15060)
- **Confidence:** `high`
- **Category:** `correctness`

### Analysis and rationale

Section 25.4.2 (L8474–L8475) states FERC's Gas Plant Instruction 3(17) AFUDC formula without bounding `S/W`:
$$A_i = s \cdot (S/W) + d \cdot \frac{D}{D + P + C} \cdot (1 - S/W), \qquad A_e = (1 - S/W) \cdot \left[p \frac{P}{D + P + C} + c \frac{C}{D + P + C}\right].$$

Whenever a pipeline's average short-term debt balance exceeds its average CWIP balance ($S > W$, routine for mature pipelines between major capital projects, or whenever CWIP winds down as a project enters service), the unbounded formula makes $1 - S/W < 0$, producing **negative equity AFUDC ($A_e < 0$, debiting Account 419.1)** and an overstated or distorted borrowed-funds rate $A_i$, and dividing by zero when $W = 0$.

Under 18 CFR Part 201 Gas Plant Instruction 3(17) and FERC/NARUC AFUDC implementation rules [FACT, 18 CFR Part 201 Gas Plant Instruction 3(17); NARUC/FERC AFUDC guidance], short-term debt is deemed to finance CWIP first up to $W$: when $S \ge W$, $S/W$ is capped at $1$ (so $1 - \min(S/W, 1) = 0$), yielding $A_i = s$ and $A_e = 0$, with the entire AFUDC accrual credited to Account 432 (borrowed funds). Adding an $S > W$ fixture to `KA-FA-01` enforces this boundary mechanically at M0.

### Exact diff

```diff
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -8472,14 +8472,19 @@
 the formula itself as an image; the formula below is R5 §E.1 row 11, consistent with those definitions:
 
-  Aᵢ = s·(S/W) + d·[D/(D+P+C)]·(1 − S/W)
-  Aₑ = (1 − S/W)·[p·P/(D+P+C) + c·C/(D+P+C)]
+  σ = min(S/W, 1)   for W > 0   (zero accrual when W = 0)
+  Aᵢ = s·σ + d·[D/(D+P+C)]·(1 − σ)
+  Aₑ = (1 − σ)·[p·P/(D+P+C) + c·C/(D+P+C)]
+
+When S ≥ W (short-term debt covers all average CWIP), σ = 1, so Aᵢ = s and Aₑ = 0 and the entire accrual credits 432
+(18 CFR Part 201, Gas Plant Instruction 3(17); never negative Aₑ).
 
 Postings [DESIGN]: Dr 107 (by `project`) / Cr 432 for the borrowed part and Cr 419.1 for the equity part. Accrual
 stops when the project is ready for service (Instruction 3(17)–(18)). The pack refuses AFUDC on any CWIP whose
 `ExpansionOption` is in a `Cancelled` regime state (§27.5), and on CWIP that has sat without a construction
 milestone for longer than the policy's cessation window (FPLINE-REF-517). Under GAAP without ASC 980, the layer
 reverses AFUDC equity and books ASC 835-20 capitalized interest.
 
 Example [ILLUS]: S = $20M, s = 5%, W = $100M, D = $600M, d = 5.5%, P = 0, C = $400M, c = 12%. Then S/W = 0.2,
 Aᵢ = 0.010 + 0.0264 = 3.64%, and Aₑ = 0.8 × 0.048 = 3.84%. On $100M of average CWIP the monthly accrual is
-$303,333.33 borrowed and $320,000.00 equity. This is fixture KA-FA-01.
+$303,333.33 borrowed and $320,000.00 equity; with S = $120M > W = $100M, Aᵢ = 5.00% ($416,666.67) and Aₑ = 0%. Both
+cases form fixture KA-FA-01.
```

```diff
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -8890,3 +8890,3 @@
 |---|---|---|---|
-| KA-FA-01 | AFUDC on the §25.4.2 fixture: Aᵢ = 3.64%, Aₑ = 3.84%, accruals $303,333.33 and $320,000.00 | Hand computation from Gas Plant Instruction 3(17) | M0 |
+| KA-FA-01 | AFUDC on the §25.4.2 fixtures: S < W (Aᵢ = 3.64%, Aₑ = 3.84%, accruals $303,333.33 and $320,000.00) and S > W (Aᵢ = 5.00%, Aₑ = 0%, accrual $416,666.67 borrowed) | Hand computation from Gas Plant Instruction 3(17) | M0 |
 | KA-FA-02 | Group depreciation over 3 years with a mid-life rate change, retirements and removal cost | Independent spreadsheet fixture, pinned | M0 |
```

```diff
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -15059,3 +15059,3 @@
 | GATE-BLOW-02 | §24 | K · emissions regime watch (an instance of GATE-REG-02) | FR documents touching the Title 40 parts in the derived `reg.ecfr` set (P6 §47.9) | Every touching NPRM or final rule opens a review within 7 days; a final rule re-versions the row | M1 (BD-166, on BD-165's watch); continuous | Rows `regime_pending` |
-| KA-FA-01 | §25 | K · AFUDC | Gas Plant Instruction 3(17) fixture | Aᵢ = 3.64%, Aₑ = 3.84%; $303,333.33 and $320,000.00 | M0 | Shadow AFUDC off |
+| KA-FA-01 | §25 | K · AFUDC | Gas Plant Instruction 3(17) fixtures (S < W and S > W) | S < W: Aᵢ = 3.64%, Aₑ = 3.84% ($303,333.33 and $320,000.00); S > W: Aᵢ = 5.00%, Aₑ = 0% ($416,666.67) | M0 | Shadow AFUDC off |
 | KA-FA-02 | §25 | K · group depreciation | Pinned independent spreadsheet | Exact | M0 | Depreciation off |
```

---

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

## R3-agy1-08 — Fix §22.6 (and Appendix E.9) add-only expected-loss dig threshold from `c_dig / (c_dig + c_fail)` to `c_dig / c_fail`

- **Sections affected:** §22.6 (L7344–L7347), Appendix E.9 (L18072)
- **Confidence:** `high`
- **Category:** `correctness`

### Analysis and rationale

Section 22.6 (L7344–L7345) and Appendix E.9 (L18072) define the expected-loss add-only dig threshold as:
$$P^* = \frac{c_{\text{dig}}}{c_{\text{dig}} + c_{\text{fail}}}.$$

That formula is the Bayes decision boundary for a **0–1 classification loss matrix** in which `L(dig, fail) = 0` — implicitly assuming a preventative dig is **free** whenever it prevents a failure! In reality:
- Action `dig` incurs `c_dig` unconditionally (`E[cost | dig] = c_dig`).
- Action `no-dig` incurs `c_fail` (total failure consequence `C_f`, as in §22.8's `R_s = Σ PoF_f · C_f`) with probability `PoF_f` (`E[cost | no-dig] = PoF_f · c_fail`).

Therefore digging lowers expected total cost if and only if:
$$c_{\text{dig}} < \text{PoF}_f \cdot c_{\text{fail}} \iff \text{PoF}_f > P^* = \frac{c_{\text{dig}}}{c_{\text{fail}}}$$
(equivalently, expected loss avoided per dollar $\text{PoF}_f \cdot c_{\text{fail}} / c_{\text{dig}} > 1$, which is **§22.8 L7399's exact ranking metric**!).

For the illustrative catastrophic HCA rupture (`c_dig = $150k, c_fail = $50M`), `150k / 50M = 0.0030` happens to round identically to `150k / 50.15M = 0.00299`, masking the error. For lower-consequence non-HCA leaks or expensive river-crossing/offshore digs (e.g., `c_dig = $1.0M, c_fail = $2.0M`), `c_dig / (c_dig + c_fail) = 0.333` adds digs at `PoF = 0.40` that spend `$1.0M` to avoid `$0.8M` of expected failure loss — a negative-EV rule contradicting §22.8. (Even if `c_fail` were defined as incremental consequence *plus* an avoided future repair `c_dig`, that convention would differ from §22.8's `C_f` and is nowhere stated.)

### Exact diff

```diff
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -7344,4 +7344,6 @@
-**The add-only rule [DESIGN, B6 H-B6-6 downgraded; R4 §2.10].** A dig is *added* when PoF_f > P* =
-c_dig/(c_dig + c_fail). With c_dig = $150k and c_fail = $50M [assumed], P* ≈ 0.0030 [FACT, planning quickie, single
-run]. A feature reported at 50% wt with FPR 1.26 triggers no floor action, yet has P(P_f < MAOP) = 0.0033 > P* under
-tool tolerance and growth, so the rule adds the dig (B6 Q10, illustrative). The rule never subtracts.
+**The add-only rule [DESIGN, B6 H-B6-6 downgraded; R4 §2.10].** Comparing E[cost | dig] = c_dig against E[cost | no dig]
+= PoF_f · c_fail (with c_fail the total failure consequence C_f of §22.8), a dig is *added* when PoF_f > P* =
+c_dig / c_fail (equivalently, expected loss avoided per dollar PoF_f · c_fail / c_dig > 1; never added if c_dig ≥ c_fail).
+With c_dig = $150k and c_fail = $50M [assumed], P* = 0.0030 [FACT, arithmetic]. A feature reported at 50% wt with FPR
+1.26 triggers no floor action, yet has P(P_f < MAOP) = 0.0033 > P* under tool tolerance and growth, so the rule adds the
+dig (B6 Q10, illustrative). The rule never subtracts.
```

```diff
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -18071,3 +18071,3 @@
 | PoF_f = P(P_f ≤ P_op); PoF_seg = 1 − Π_f(1 − PoF_f) | Per feature and segment | §22.6 |
-| Add a dig if PoF > P* = c_dig/(c_dig + c_fail) | 150k/(150k + 50M) ≈ 0.0030 | §22.6 |
+| Add a dig if PoF > P* = c_dig/c_fail | 150k/50M = 0.0030; matches §22.8's PoF·C_f/c_dig > 1 | §22.6 |
 | r = 0.69√(p·d²) | PIR ft; p MAOP psig; d in (192.903) | §22.7 |
```

---

## R3-agy1-09 — Restore hydrostatic elevation term `− ṁ·g·sin α` & burial guard in §13.11 steady gas thermal balance, require absolute `p_s` in §13.10 `NPSH_a`, and sync Appendix E.5

- **Sections affected:** §13.10 (L3705), §13.11 (L3757–L3766), Appendix E.5 (L18017–L18018)
- **Confidence:** `high`
- **Category:** `correctness`

### Analysis and rationale

Three physical/dimensional omissions in §13.10–§13.11 and Appendix E.5 will break verification on sloped terrain, shallow/exposed crossings, and pump suction checks:

1. **Missing elevation term `− ṁ·g·sin α` in steady gas `dT/dx` (§13.11 L3758 & Appendix E.5 L18017):**
   In steady 1-D pipe flow, $\frac{dh}{dx} + g \sin \alpha = -\frac{\pi D U (T - T_s)}{\dot{m}}$ (neglecting kinetic energy $u\,du/dx$).
   - For **incompressible liquids** (L3759), $dh = c_p dT + \frac{1}{\rho} dp$ and momentum gives $\frac{1}{\rho}\frac{dp}{dx} + g\sin\alpha = -\frac{1}{\rho}\left(-\frac{dp}{dx}\right)_{\text{friction}}$, so the elevation terms cancel identically and L3759 is exact.
   - For **compressible gas** (L3758), $dh = c_p dT - c_p \mu_{JT} dp$ has **no** cancellation with $+g\sin\alpha$, so the steady gas balance MUST include **`− ṁ·g·sin α`**:
     $$\dot{m} c_p \frac{dT}{dx} = -\pi D U (T - T_s) + \dot{m} c_p \mu_{JT} \frac{dp}{dx} - \dot{m} g \sin\alpha.$$
   Omitting `− ṁ·g·sin α` contradicts §13.4's transient energy equation (`H = h + u²/2 + gz`), creating a steady-vs-transient mismatch of $g \Delta z / c_p \approx 9.81 \times 1000 / 2200 \approx \mathbf{4.5\text{ K}}$ across a 1,000 m mountain crossing (e.g. Rockies, GTN, Mountain Valley), directly distorting HCDP/hydrate margins (`G-HYD-6`) and linepack density.

2. **Burial-depth domain guard and diameter consistency in §13.11 L3764 & Appendix E.5 L18018:**
   - The buried-cylinder shape factor $\operatorname{arccosh}(2H/D_o)$ is defined only for $H > D_o/2$ (buried pipe); exposed spans, aerial crossings, and station piping ($2H/D_o \le 1$) produce `NaN` unless guarded to switch to an above-ground convection resistance $1/(h_o \pi D_o)$.
   - L3764 uses one symbol `D` for both inner convection (`h_i·π·D_i`) and `U·π·D` (which must state its reference diameter, `D_i` or `D_o`), while Appendix E.5 L18017–L18018 drops both liquids friction heating and the inner convective resistance `1/h_i`.

3. **Absolute suction pressure in `NPSH_a` (§13.10 L3705):**
   `NPSH_a = (p_s − p_vap(T))/(ρg) + u²/(2g)` is valid only when `p_s` is **absolute** suction pressure (not gauge; under `INV-UNIT-04` / `FPLINE-REF-183`, feeding gauge `p_s` omits $p_{\text{atm}}/(\rho g) \approx 12\text{ m}$ of crude head and triggers spurious `REF-136` cavitation refusals).

### Exact diff

```diff
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -3704,3 +3704,3 @@
 | Pump (centrifugal) | H(Q, N) = (N/N₀)²·a₀ + (N/N₀)·a₁·Q + a₂·Q², and η(Q·N₀/N) | `PumpCurveCard`, with the viscosity correction as a card (HI practice [UNV]) |
-| Pump NPSH | NPSH_a = (p_s − p_vap(T))/(ρg) + u²/(2g) ≥ NPSH_r(Q) + margin | Violation refuses (REF-136) |
+| Pump NPSH | NPSH_a = (p_s − p_vap(T))/(ρg) + u²/(2g) ≥ NPSH_r(Q) + margin, with p_s **absolute** suction pressure (REF-183 on gauge ambiguity) | Violation refuses (REF-136) |
 | Slack line or column separation | At every high point, p ≥ p_vap(T) + margin | L1 cannot represent slack-line flow. It refuses with REF-136 and routes to L2 or a declared slack-line policy. |
```

```diff
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -3757,10 +3757,11 @@
 **Steady temperature (R2T)** [FACT, standard energy balance; B1 D-1]:
-- Gas: ṁ·c_p·dT/dx = −π·D·U·(T − T_s) + ṁ·c_p·μ_JT·dp/dx (Joule–Thomson cooling).
-- Liquids: ṁ·c_p·dT/dx = −π·D·U·(T − T_s) + (ṁ/ρ)·(−dp/dx)_friction (friction heating).
+- Gas: ṁ·c_p·dT/dx = −π·D_o·U_o·(T − T_s) + ṁ·c_p·μ_JT·dp/dx − ṁ·g·sin α (Joule–Thomson cooling and elevation work, consistent with §13.4's H = h + u²/2 + gz).
+- Liquids: ṁ·c_p·dT/dx = −π·D_o·U_o·(T − T_s) + (ṁ/ρ)·(−dp/dx)_friction (friction heating; elevation cancels between dh = c_p dT + dp/ρ and steady momentum).
 - Transient R2T carries T per element through the energy equation of §13.4, in the same Newton system.
 
 **Overall U for a buried pipe**, as series resistances per unit length [FACT, standard conduction]:
 
-  1/(U·π·D) = 1/(h_i·π·D) + Σ_layers ln(r_out/r_in)/(2π·k_layer) + arccosh(2H/D_o)/(2π·k_soil),
+  1/(U_o·π·D_o) = 1/(h_i·π·D_i) + Σ_layers ln(r_out/r_in)/(2π·k_layer) + arccosh(2H/D_o)/(2π·k_soil),
 
-where H is the burial depth to the centreline and the last term is the buried-cylinder shape factor. The soil
+where H is the burial depth to the centreline and the last term is the buried-cylinder shape factor, valid only for
+buried pipe with H > D_o/2 (exposed or shallow segments switch to an above-ground convection term 1/(h_o·π·D_o)). The soil
```

```diff
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -18016,4 +18016,4 @@
 | K_T = 10.1·r_p·u*, u* = u√(f/8); mixed length ≈ 6.6√(K_T t) | Taylor dispersion; r_p pipe radius m | §13.10, §18.3.3 |
-| dT/dx = −(πDU/(ṁc_p))(T − T_g) (+ μ_JT dp/dx for gas) | Thermal march; U W/(m²·K); T_g ground K | §13.11 |
-| 1/U = Σ_k D_o ln(r_{k+1}/r_k)/(2k_k) + D_o arccosh(2H/D_o)/(2k_s) | Series resistances; H burial depth m; k conductivities W/(m·K) | §13.11 |
+| dT/dx = −(πD_oU_o/(ṁc_p))(T − T_g) + μ_JT dp/dx − (g/c_p) sin α (gas); + (1/(ρc_p))(−dp/dx)_friction (liquids) | Thermal march; U_o W/(m²·K) on outer diameter D_o; T_g ground K | §13.11 |
+| 1/U_o = D_o/(h_i D_i) + Σ_k D_o ln(r_{k+1}/r_k)/(2k_k) + D_o arccosh(2H/D_o)/(2k_s) (H > D_o/2) | Series resistances; H burial depth m; k conductivities W/(m·K); exposed pipe uses 1/h_o | §13.11 |
 | T(z, t) = T_m − A_s e^(−z√(π/(365α))) cos[(2π/365)(t − t₀ − (z/2)√(365/(πα)))] | Kusuda soil wave; t days; α soil diffusivity m²/day | §13.11 |
```

---

## R3-agy1-10 — Fix Form 6-Q (`18 CFR 357.4`) and Form 3-Q (`18 CFR 260.300`) filer thresholds in §28.2's filing register

- **Sections affected:** §28.2 (L9650–L9652)
- **Confidence:** `high`
- **Category:** `correctness`

### Analysis and rationale

Section 28.2's filing register drives `FilingSpec` (`fsp_`), `fpline stamp calendar show`, and `OB-FILING` compliance verdicts in Gym and Shadow. Two `"Who files"` cells are overbroad against the primary FERC regulations and General Instructions:

1. **FERC Form 6-Q (`18 CFR 357.4`, L9652):** The table states `"Every oil pipeline company"`. Under `18 CFR 357.4(a)` incorporating FERC Form 6/6-Q General Instructions §II(a) [FACT, eCFR 18 CFR 357.4(a) & FERC Form 6/6-Q General Instructions §II(a)], **only oil pipeline carriers required to file FERC Form 6** (annual jurisdictional operating revenues $\ge \$500{,}000$ in each of the three previous calendar years, `18 CFR 357.2(a)(1)`) must file Form 6-Q. Smaller carriers exempt from full Form 6 under `357.2(a)(2)–(3)` (filing only pages 1, 301 and 700, or pages 1 and 700) are **exempt from Form 6-Q**.
2. **FERC Form 3-Q (`18 CFR 260.300`, L9650):** The table states `"Every natural gas company"`. Under `18 CFR 260.300(b)(1)–(3)` and FERC Form 2/2-A/3-Q General Instructions §II [FACT, eCFR 18 CFR 260.300 & FERC Form 2-A/3-Q General Instructions §II], Form 3-Q applies to **Major** ($> 50\text{ million Dth}$) and **Nonmajor** ($> 200{,}000\text{ Dth}$) natural gas companies required to file Form 2 or Form 2-A — not small entities below `200,000 Dth` exempt from both.

Leaving L9650 and L9652 unfixed causes Stamp's filing calendar to register spurious `OB-FILING` deadlines and false compliance failures for exempt small carriers and gas companies.

### Exact diff

```diff
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -9649,5 +9649,5 @@
 | FERC Form 2-A | 260.2 | Nonmajor: > 200,000 Dth in each of the three previous years | April 18 | As Form 2 |
-| FERC Form 3-Q (gas) | 260.300 | Every natural gas company | 60 days after quarter-end (major); 70 (nonmajor) | Ledger quarterly folds |
+| FERC Form 3-Q (gas) | 260.300 | Major (> 50M Dth) and Nonmajor (> 200,000 Dth) natural gas companies required to file Form 2 or 2-A (Form 2/2-A/3-Q General Instructions §II) | 60 days after quarter-end (major); 70 (nonmajor) | Ledger quarterly folds |
 | FERC Form 6 with Page 700 | 357.2 | Oil carriers with jurisdictional revenue ≥ $500,000 in each of the three previous years; smaller carriers file pages 301 and 700, or 700 alone | April 18 | Ledger; Batch (barrels, barrel-miles); Tariff `cos()` |
-| FERC Form 6-Q | 357.4 | Every oil pipeline company | 70 days after quarter-end | Ledger quarterly folds |
+| FERC Form 6-Q | 357.4 | Oil carriers required to file Form 6 (jurisdictional revenue ≥ $500,000 in each of the three previous years; carriers exempt under 357.2(a)(2)–(3) do not file 6-Q; Form 6/6-Q General Instructions §II(a)) | 70 days after quarter-end | Ledger quarterly folds |
 | PHMSA F 7100.2-1 | 49 CFR 191.17(a)(1) | Transmission, offshore and regulated onshore gathering | March 15 | Alignment; Pigtrap; Girth; Hoop |
```

---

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

## R3-agy1-15 — Restore the statutory `49 CFR 192.712(c)` ECA proviso to §22.9's gas immediate top-side dent row

- **Sections affected:** §22.9 (L7450)
- **Confidence:** `medium`
- **Category:** `correctness`

### Analysis and rationale

Section 22.9's response-class table (L7450) lists gas immediate dent conditions unconditionally as *"top-side dent with metal loss, cracking or a stress riser"*, omitting the statutory exception present in `49 CFR 192.933(d)(1)(ii)` [FACT, eCFR 49 CFR 192.933(d)(1)(ii): *"A dent located between the 8 o'clock and 4 o'clock positions (upper 2/3 of the pipe) that has metal loss, cracking, or a stress riser, **unless engineering analyses performed in accordance with § 192.712(c) demonstrate critical strain levels are not exceeded**"*] and already stated in §22.4 L7290.

Because §22.9 is the canonical floor table feeding `registries/regime/phmsa.toml` and `KILL-HOOP-1`, the two sections contradict each other on a federal floor predicate. Adding the `unless 192.712(c) ECA passes` proviso in L7450 (while keeping §22.4's rule that any missing ECA checklist step retains the unconditional immediate floor!) brings §22.9 and §22.4 into exact alignment with `49 CFR 192.933(d)(1)(ii)`.

### Exact diff

```diff
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -7449,3 +7449,3 @@
 |---|---|
-| **Immediate:** PFP ≤ 1.1×MAOP; metal loss >80% wall; seam-preferential metal loss on DC/LF-ERW or EFW seams, or a joint factor <1.0, with PFP <1.25×MAOP; crack depth plus metal loss >50% wall or beyond the tool's maximum measurable depth; top-side dent with metal loss, cracking or a stress riser; designated-person judgment | **Immediate:** metal loss >80% wall; predicted burst pressure < established MOP; top dent with metal loss, cracking or a stress riser; top dent >6%; designated-person judgment |
+| **Immediate:** PFP ≤ 1.1×MAOP; metal loss >80% wall; seam-preferential metal loss on DC/LF-ERW or EFW seams, or a joint factor <1.0, with PFP <1.25×MAOP; crack depth plus metal loss >50% wall or beyond the tool's maximum measurable depth; top-side dent (8 to 4 o'clock) with metal loss, cracking or a stress riser unless a complete 192.712(c) ECA shows critical strain is not exceeded (§22.4); designated-person judgment | **Immediate:** metal loss >80% wall; predicted burst pressure < established MOP; top dent with metal loss, cracking or a stress riser; top dent >6%; designated-person judgment |
 | **One-year:** PFP <1.39×MAOP (Class 2), <1.50×MAOP (Class 3/4); metal loss at a crossing, in widespread circumferential corrosion or affecting a girth weld below those ratios (1.39 for Class 1); seam and crack PFP below those ratios; the dent rows of §22.4 | **60-day:** top dent >3%; bottom dent with metal loss, cracking or a stress riser |
```

---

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
