# Round 2 items routed to P3a

<!-- from R2-cc1.md -->
## R2-cc1-04: The gas control-valve equation pairs N₇ with molecular mass

**Section affected:** the §13.8 table (l. 3569).

**The defect.** ISA-75.01.01 and IEC 60534-2-1 give two equivalent volumetric gas forms:
- C_v = q / (N₇·F_p·p₁·Y·√(x/(G_g·T₁·Z))), with specific gravity G_g;
- C_v = q / (N₉·F_p·p₁·Y·√(x/(M·T₁·Z))), with molecular weight M.

In scfh, psia and °R, N₇ = 1,360 and N₉ = 7,320 [FACT, V-S: Fisher *Control Valve Sizing*, Catalog 12 §2, Emerson, February 2018, Table 2 on p. 2-3 and the equations on p. 2-13; the worked natural-gas problem on p. 2-14 uses N₇ = 1360 with G_g]. The ratio 7,320/1,360 = 5.382 is √28.96, the molecular weight of air.

The plan writes N₇ with M, so for a given C_v it predicts 1/5.38 of the flow. Equivalently, it sizes C_v 5.38 times too large. Every regulator station and control valve on the gas side would mis-solve by that factor. The same source states that x above F_k·x_T "must never be substituted" in Y or in the flow equations. The plan says "choked at x ≥ F_γ·x_T" but does not say that x is capped in √x as well.

The plan's own label is "[FACT, UNV: standard form, edition not fetched]". The fix keeps the standard unread and cites the secondary source I read.

```diff
diff --git a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -3569,1 +3569,1 @@
-| Control valve (gas) | Q = N₇·F_p·C_v·p₁·Y·√(x/(M·T₁·Z)), with x = Δp/p₁, Y = 1 − x/(3·F_γ·x_T), F_γ = κ/1.40, and choked at x ≥ F_γ·x_T | IEC 60534-2-1 / ANSI/ISA-75.01 sizing form [FACT, UNV: standard form, edition not fetched]. C_v(opening) is a card. |
+| Control valve (gas) | Q = N₉·F_p·C_v·p₁·Y·√(x/(M·T₁·Z)) with molecular mass M, or the same with N₇ and specific gravity G_g in place of N₉ and M; x = Δp/p₁, capped at F_γ·x_T in both Y and √x (choked flow); Y = 1 − x/(3·F_γ·x_T), F_γ = κ/1.40. In scfh, psia and °R, N₇ = 1,360 and N₉ = 7,320 | IEC 60534-2-1 / ANSI/ISA-75.01 sizing form [FACT, V-S: Fisher *Control Valve Sizing*, Catalog 12 §2 (Emerson, Feb 2018), p. 2-13 and Table 2; the standard's own edition not fetched]. C_v(opening) is a card, and it records which constant and units it uses. |
```

**Confidence:** high. The constants were read from the vendor's reproduction of the ISA tables.
**Category:** correctness.

---


---

<!-- from R2-cc1.md -->
## R2-cc1-06: Stale section pointers send Linepack to §21, Prover to §24 and Ledger to §11

**Sections affected:**
- §14.1 (l. 3972);
- §17.1 (l. 4937–4938, 4950–4951);
- §18.3.2 (l. 5400);
- §18.3.6 (l. 5460);
- J.5 (l. 18403).

**Pointers that name the wrong section.** P3b's text still uses an older numbering. In the assembled plan:
- §21 is Pigtrap and Girth, not Linepack, which is §13. Batch transport and DRA are in §13.10.
- §24 is Blowdown. "Meter" is not a subsystem name; measurement is Prover, §14.
- Gas control is Console, §23.
- Accounting is Ledger, §25, not §11.

**A pointer to the wrong owner.** "VOI from Manifold (§14.9)" points at Prover's posterior, but VOI is Manifold's, §26.

**A J.5 row that is not current.** J.5's AD22-7 row still describes only the notice of inquiry, while §18.3.1 records its termination on 10 December 2024 [FACT V-S, already in §18.3.1].

These pointers are what an agent follows from `fpline explain`, so a wrong one sends it to the wrong owner.

```diff
diff --git a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -3972,1 +3972,1 @@
-| Measurement agent | "Which meters most plausibly explain this month's 0.4% LAUF, how sure are we, and which test would tell us most?" | `fpline prover bias list --rank` with VOI from Manifold (§14.9) |
+| Measurement agent | "Which meters most plausibly explain this month's 0.4% LAUF, how sure are we, and which test would tell us most?" | `fpline prover bias list --rank` (§14.9) with VOI from Manifold (§26) |
@@ -4937,2 +4937,2 @@
-Gasday turns rights (§16) and physical capability (Linepack, §21) into **scheduled quantities**, and measured flow
-(Meter, §24) into **allocations** and **imbalances**. It keeps four ledgers that must never be merged: nominated,
+Gasday turns rights (§16) and physical capability (Linepack, §13) into **scheduled quantities**, and measured flow
+(Prover, §14) into **allocations** and **imbalances**. It keeps four ledgers that must never be merged: nominated,
@@ -4950,2 +4950,2 @@
-| Q-SCHED-03 | Gas control (§21) | Which scheduled flow must the hydraulics deliver, and where is the system out of balance? | `gasday schedule show`; `gasday imbalance show` (M3) |
-| Q-SCHED-04 | Accounting (§11, Ledger) | Do allocations close to measurement per point-day? What are the imbalances and cash-outs by shipper-month? | `gasday allocation show`; `gasday imbalance show` (M1) |
+| Q-SCHED-03 | Gas control (Console, §23) | Which scheduled flow must the hydraulics deliver, and where is the system out of balance? | `gasday schedule show`; `gasday imbalance show` (M3) |
+| Q-SCHED-04 | Accounting (Ledger, §25) | Do allocations close to measurement per point-day? What are the imbalances and cash-outs by shipper-month? | `gasday allocation show`; `gasday imbalance show` (M1) |
@@ -5400,1 +5400,1 @@
-- Linepack (§21) owns the hydraulic transport of batches (M3, D-12);
+- Linepack (§13.10) owns the hydraulic transport of batches (M3, D-12);
@@ -5460,1 +5460,1 @@
-- **DRA** (drag-reducing agent). DRA raises throughput (physics, §21), and its cost recovery is a tariff
+- **DRA** (drag-reducing agent). DRA raises throughput (physics, §13.10), and its cost recovery is a tariff
@@ -18403,1 +18403,1 @@
-| AD22-7-000 | 87 FR 10355, 2022-02-17 | Notice of inquiry on prorationing under anomalous conditions | §18.3.1 |
+| AD22-7-000 | 87 FR 10355, 2022-02-17; terminated 2024-12-10 | Notice of inquiry on prorationing under anomalous conditions | §18.3.1 |
```

**Confidence:** high. Each target was checked against the assembled headings (§13 l. 3343, §14 l. 3961, §21 l. 6484, §23 l. 7576, §24 l. 7963, §25 l. 8136, §26 l. 8759).
**Category:** correctness.

---


---

<!-- from R2-cc1.md -->
## R2-cc1-08: §13.7 applies an LHV heat rate as HHV fuel

**Sections affected:** §13.7, the illustrative arithmetic (l. 3541–3543), and the §52.3 GATE-HYD-T6 row (l. 14628).

**The mismatch.** The driver row states that the gas-turbine heat rate is "in Btu/hp·h on an LHV basis, converted to HHV for the fuel ledger". The worked example then multiplies 8,500 Btu/hp·h directly by the shaft power and reports "about 4,750 Dth/d, 0.29% of throughput". I recomputed both:
- **Unconverted.** H_p = 36.79 kJ/kg, P = 17.35 MW = 23,273 hp, and fuel 4,748 Dth/d on 1,648,000 Dth/d of throughput, which is 0.288%. The example's own numbers reproduce exactly when the conversion is skipped.
- **Converted.** With HHV/LHV = 1.108 [HYP, typical for pipeline gas; the card should compute it from the composition's gross and net ideal heating values, §12.5], the HHV fuel is 5,261 Dth/d, which is 0.319%.

The example also takes η_mech = 1 implicitly.

**Why it matters.** p.508 reports fuel in Dth, which is HHV. GATE-HYD-T6 passes at ±15% and kills at ±25%. A silent 10.8% basis error takes up most of the pass band before any physics is tested. KA-HYD-05 pins "§13.7 arithmetic" at 10⁻¹², so a fixture built from this example would lock the mistake in.

```diff
diff --git a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -3541,3 +3541,5 @@
-M = 17.4 g/mol, n/(n − 1) = 4.0, ratio 1.34, η_p = 0.82 and a heat rate of 8,500 Btu/hp·h at 1,030 Btu/scf,
-H_p = 36.8 kJ/kg; at 1.6 Bcf/d (386.8 kg/s) the station needs 17.4 MW (about 23,300 hp) and burns about 4,750 Dth/d,
-0.29% of throughput for one station. Fuel at this scale, summed over a system's stations (GTN, for scale, files 14
+M = 17.4 g/mol, n/(n − 1) = 4.0, ratio 1.34, η_p = 0.82, η_mech = 1, an LHV heat rate of 8,500 Btu/hp·h and gas at
+1,030 Btu/scf (HHV), H_p = 36.8 kJ/kg; at 1.6 Bcf/d (386.8 kg/s) the station needs 17.4 MW (about 23,300 hp) and
+burns about 4,750 Dth/d on the LHV basis, or about 5,260 Dth/d, 0.32% of throughput, on the HHV basis of the fuel
+ledger and p.508, with HHV/LHV = 1.108 [HYP; the card computes the ratio from the composition, §12.5]. That is one
+station. Fuel at this scale, summed over a system's stations (GTN, for scale, files 14
@@ -14628,1 +14630,1 @@
-| GATE-HYD-T6 | §13 | R · station fuel = heat rate × HP × hours (B5 T-6) | Held-out p.508 fuel on SYS-GAS-2, Viking (C-07) | ≥ 80% of stations within ±15%, and KILL-PHYS-NULL passes | M3 | ✖ Kill at ±25%: capacity graph is the fuel model |
+| GATE-HYD-T6 | §13 | R · station fuel = heat rate × HP × hours (B5 T-6), converted to the HHV Dth basis of p.508 with the conversion recorded per station | Held-out p.508 fuel on SYS-GAS-2, Viking (C-07) | ≥ 80% of stations within ±15%, and KILL-PHYS-NULL passes | M3 | ✖ Kill at ±25%: capacity graph is the fuel model |
```

**Confidence:** medium. The arithmetic is exact. The 1.108 ratio is HYP, and B5 T-6's own basis was not re-read.
**Category:** correctness.

---

