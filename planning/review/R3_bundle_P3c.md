# Round 3 items routed to P3c

<!-- from R3-agy1.md -->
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


---

<!-- from R3-agy1.md -->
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


---

<!-- from R3-agy1.md -->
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


---

<!-- from R3-agy1.md -->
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

