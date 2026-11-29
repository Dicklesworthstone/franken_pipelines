# Round 3 items routed to P3a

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

