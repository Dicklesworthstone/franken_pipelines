# Round 3 items routed to P9

<!-- from R3-agy1.md -->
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


---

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

<!-- from R3-cod3.md -->
## R3-cod3-16 · Use the schedule history in the gas-day formula and keep capability distinct from the posting

**Sections affected** — §9.3, §17.3.2–§17.3.3, Appendix E.10 and K.1

Appendix E’s single-schedule EPSQ restatement would silently re-prorate the revised daily amount after ID1. In K.1 that gives IT1 about 15,625 Dth at ID2, even though the Evening schedule already accrued about 17,361 by ID1. Applying §17.3.3’s recurrence gives about 22,478 Dth instead, which can change the permissible next reduction [FACT about the arithmetic, derived from K.1’s illustrative rows]. The same example calls total path capability 'OAC' and leaves the two surviving IT shippers off the ID3 output. Preserve the settlement illustration and pass it through the owning rules.

```diff
diff --git a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -18088,3 +18088,3 @@
 | q_c = min(q_nom, q_up, q_down) | Confirmation | §17.3.1 |
-| EPSQ = q_sched × h_e/24; q_max = q_flowed + (MDQ/24)(24 − h_e) | h_e elapsed hours at the cycle's flow time | §17.3.3 |
+| EPSQ and maximum day total | Use §17.3.3's effective-schedule recursion and the pinned tariff's proration and rounding. A constant rate over an unchanged schedule is a special case; actual metered flow enters settlement. | §17.3.3 |
 | I = Σ[alc_r(1 − f) − alc_d] | Shipper imbalance Dth | §17.3.5 |
@@ -18958,3 +18958,3 @@
 
-One path with OAC of 1,000,000 Dth/d. Firm shippers F1 (MDQ 600,000) and F2 (MDQ 300,000) hold primary firm; IT1,
+Illustrative one-path total capability is 1,000,000 Dth/d before the derate. The posting reports available capacity after clearing. The fixture uses a 24-hour gas day and a pro-rata IT derate rule. Firm shippers F1 (MDQ 600,000) and F2 (MDQ 300,000) hold primary firm; IT1,
 IT2 and IT3 are interruptible. Cycle times and bumping rights are those of §17.3.1 [FACT; NAESB WGQ v4.0 by
@@ -18966,5 +18966,5 @@
 | Evening (9:00 a.m., 0) | F2 rises to its MDQ of 300,000; IT2 nominates 40,000 | 900,000 | 100,000 | Pro rata 100,000/240,000: IT1 83,333, IT2 16,667 | Bumping allowed; nothing has flowed, so no EPSQ |
-| ID1 (2:00 p.m., 5) | A compressor outage cuts OAC to 950,000 | 900,000 | 50,000 | Pro rata: IT1 41,667, IT2 8,333 | EPSQ = q × 5/24: IT1 17,361, IT2 3,472; both kept |
-| ID2 (6:00 p.m., 9) | F1 renominates down to 560,000 | 860,000 | 90,000 | IT1 41,667, IT2 8,333 (40,000 free) | F1's elapsed quantity 600,000 × 9/24 = 225,000 ≤ 560,000, so the reduction is feasible |
-| ID3 (10:00 p.m., 13) | IT3 nominates 30,000 Dth/d; no bumping in ID3 | 860,000 | 90,000 | IT3 30,000 × 11/24 = 13,750 from the free 40,000 | q_max = (30,000/24)(24 − 13) |
+| ID1 (2:00 p.m., 5) | A compressor outage reduces total capability to 950,000 | 900,000 | 50,000 | Pro rata: IT1 41,667, IT2 8,333 | Both IT schedules retain their accrued Evening floors (about 17,361 and 3,472 Dth) through the derate |
+| ID2 (6:00 p.m., 9) | F1 renominates down to 560,000 | 860,000 | 90,000 | IT1 41,667, IT2 8,333 (40,000 free) | F1's unchanged earlier schedule accrued 225,000 Dth. The IT floors carry through the ID1 change: E_ID2 = E_ID1 + (S_ID1 − E_ID1) × 4/19, about 22,478 and 4,496 Dth |
+| ID3 (10:00 p.m., 13) | IT3 nominates 30,000 Dth/d; no bumping in ID3 | 860,000 | 90,000 | IT1 41,667 and IT2 8,333 survive; IT3 schedules 13,750 Dth from residual capability | For this fixture IT3's MDQ is 30,000 Dth/d and its accrued quantity is zero. The 11 remaining hours admit 13,750 Dth under §17.3.3 |
 
```

**Confidence** — high. **Category** — correctness.


---

<!-- from R3-cod3.md -->
## R3-cod3-17 · Keep the retained-minus-used diagnostic distinct from the true-up balance

**Sections affected** — §14.10, §19.4, Appendix E.7

E.7 calls a single-period flow difference 'tracker true-up'. An implementer following that shortcut drops the opening credit, separate settlements and PPA corrections added to the Part in R2. On §19.4’s fixture, 90 Dth recovered against 100 Dth of cost is a −10 Dth period contribution, and the +10 Dth opening credit makes the closing balance zero. Keep the physical ledger diagnostic in E.7 and point to the canonical signed roll-forward and KA-TRF-02.

```diff
diff --git a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -18047,3 +18047,3 @@
 | Refuse (FPLINE-REF-250) if \|corr\| > 0.8 or posterior var > ½ prior var | Identifiability rule | §14.9 |
-| retained_z = Σ rate_z × receipts_z; tracker true-up = retained − (fuel + L&U) | Retention ledger | §14.10 |
+| retained_z = Σ rate_z × receipts_z; retained_z − (fuel_z + L&U_z) | Period fuel-retention diagnostic (§14.10), on a common quantity basis. Compute `TrackerTrueUp` from §19.4's signed opening balance, eligible recovery and cost, and separately settled credits (KA-TRF-02). | §14.10, §19.4 |
 
```

**Confidence** — high. **Category** — cut/merge.


---

<!-- from R3-cod3.md -->
## R3-cod3-18 · Give the compressor fuel formula a duration, a power unit and an energy basis

**Sections affected** — §13.7, Appendix E.3

R2 fixed the worked example and T-6 to compare HHV with HHV. The equation immediately above the example still multiplies shaft power, defined in watts in the prior row, by Btu/(hp·h), and calls this product Fuel. Used literally it is neither period energy nor on the filing basis. Integrate power after unit conversion and convert the interval's fuel to HHV using the matched gas composition. This retains the stated R2 example instead of adding a second formula with a conflicting basis.

```diff
diff --git a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -17987,3 +17987,3 @@
 | Q_surge(N) ≤ Q_a ≤ Q_choke(N) | Map limits; violation refused | §13.7 |
-| Fuel = P_shaft × HR | HR heat rate Btu/(hp·h) | §13.7 |
+| Fuel_LHV = ∫ HR_LHV(load, T_amb) · P_shaft[hp] dt[h]; Fuel_HHV is the same integral with the matched HHV/LHV ratio applied to each contribution | HR in Btu/(hp·h); power from the preceding row is first converted from W into hp. Convert the resulting energy into the cited ledger or filing units and record the basis conversion. | §12.5, §13.7 |
 | Example: Z 0.88, 288.15 K, M 17.4 g/mol, n/(n − 1) = 4.0, r 1.34, η 0.82 → H_p 36.8 kJ/kg; at 386.8 kg/s (1.6 Bcf/d) P = 17.4 MW (23,300 hp), fuel 4,750 Dth/d (LHV) or about 5,260 Dth/d (0.32%, HHV at HHV/LHV 1.108 [HYP]); η_mech = 1 | §13.7 worked case | §13.7 |
```

**Confidence** — high. **Category** — correctness.


---

<!-- from R3-cod3.md -->
## R3-cod3-20 · Use the clause catalogue for RecoveryLink’s tracker eligibility

**Sections affected** — §19.7.3, Appendix D.7 and J.5

Round 2’s PL15-1 check in J.5 explicitly retains the limited non-capital maintenance exception in footnote 40, but D.7 says eligible capital only. An agent using the example as a decision card will refuse a filed eligible-cost clause despite the owning `rcl_` design already requiring the actual path and evidence. Replace that duplicate eligibility claim with a pointer to §19.7.3’s compiled path and J.5. The example's at-risk outcome still follows the absence of a supporting clause.

```diff
diff --git a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -17881,6 +17881,5 @@
 recovery path is the spend line's `RecoveryLink` (`rcl_`, §19.7.3), with its lag PV and prudence interval. Each
-path cites its clause: gas base rates through a later §4 test period, an `rga_` deferral, a PL15-1 tracker (eligible
-capital only, J.5), an oil index, cost-of-service or settlement rate (342.3, 342.4), or a market-based, negotiated
-or committed rate. A line no clause covers is at risk: an expensed dig between rate cases is unrecovered unless an
-`rga_` defers it (284.10(c)(5)(iii)).
+path cites the applicable filed authority from §19.7.3. For a PL15-1 tracker, check the filed eligible-cost clause
+against §19.7.3 and J.5, including the scope of any approved maintenance exception. A line with no applicable
+recovery or approved deferral in this fixture stays `at risk`.
 
```

**Confidence** — high. **Category** — cut/merge.

