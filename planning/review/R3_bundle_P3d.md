# Round 3 items routed to P3d

<!-- from R3-agy1.md -->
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


---

<!-- from R3-agy1.md -->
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

<!-- from R3-cod3.md -->
## R3-cod3-19 · Give KA-FILE-01 a stable M1 closure class and keep renderer release on its own proof

**Sections affected** — §51.10, §52.3 KA-FILE-01, §28.10, §55.4

Round 2 made the M1 renderer a `record` to preserve D-12’s screen-only path. The register limits that class to while the row oracle has not passed. Thus a failed renderer can permit M1 on Monday with a pending oracle, but block the same base milestone on Tuesday when the oracle passes, even though §28.10 and §55.4 use a record and an assured renderer still needs its own test. Freeze the base class and require a typed reason if the test cannot run. Only assured renderer output needs the renderer PASS alongside the two CosShadow proofs.

```diff
diff --git a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -9842,3 +9842,3 @@
 |---|---|---|---|
-| KA-FILE-01 | Re-render Page 700 from FilingFacts for the applicable row oracle's frozen complete records: KA-RB-05's 44 if B3's export is recovered, else KA-RB-05/official's cohort (filing IDs pinned). The renderer test, a record separate from the row oracle it consumes (P7 C-31); P3b §19.8 points here | every filed line reproduced exactly; signed residuals and ≤$1 / ≤0.1% tolerance-set membership equal the oracle's, each exception listed; drafts stay `screen-only` until GATE-TRF-COS (≥95% within $1) also passes | M1, class `record`; receipt the result or oracle-blocked status |
+| KA-FILE-01 | Re-render Page 700 from FilingFacts for the applicable row oracle's frozen complete records: KA-RB-05's 44 if B3's export is recovered, else KA-RB-05/official's cohort (filing IDs pinned). The renderer test, a record separate from the row oracle it consumes (P7 C-31); P3b §19.8 points here | every filed line reproduced exactly; signed residuals and ≤$1 / ≤0.1% tolerance-set membership equal the oracle's, each exception listed; assured renderer output requires this renderer PASS, the applicable row oracle PASS and GATE-TRF-COS (≥95% within $1); exercise the `screen-only` guard while any is unpassed | M1, class `record`; receipt the result or oracle-blocked status |
 | GATE-FILE-01 | Independent fact census and the applicable published FERC validation rules, run offline, for the frozen 20 Form 2 and 20 Form 6 filings, including typed-axis, decimals, nil, duplicate and footnote fixtures; the round trip is replayed as a diagnostic | exact fact census; validator discrepancies reported; a mutation shared by ingest and render is detected | M1 |
@@ -15091,3 +15091,3 @@
 | GATE-FILE-05 | §28 | K · Stamp's flag-content wording | Stamp's flag-content rows in the GATE-WORD-01 corpus | 0 false negatives; ≤ 2% false positives | M0 (BD-091) | Stamp renders blocked |
-| KA-FILE-01 | §28 (definition owned by P3d §28.10) | K · Stamp's Page 700 renderer test, a record separate from the row oracle it consumes | FilingFacts for the applicable row oracle's frozen complete records (filing IDs pinned): KA-RB-05's 44 if B3's export is recovered, else KA-RB-05/official's cohort | Every filed line reproduced exactly; signed residuals and ≤ $1 / ≤ 0.1% tolerance-set membership equal the oracle's, each exception listed; drafts stay `screen-only` until GATE-TRF-01 (≥ 95% within $1) also passes (C-31) | M1, after the applicable row oracle is frozen; class `record` while that oracle has not passed: the renderer result, or an oracle-blocked record, plus a passing `screen-only` guard | Renderer not released; no assured renderer output until the row oracle and GATE-TRF-01 pass |
+| KA-FILE-01 | §28 (definition owned by P3d §28.10) | K · Stamp's Page 700 renderer test, a record separate from the row oracle it consumes | FilingFacts for the applicable row oracle's frozen complete records (filing IDs pinned): KA-RB-05's 44 if B3's export is recovered, else KA-RB-05/official's cohort | Every filed line reproduced exactly; signed residuals and ≤ $1 / ≤ 0.1% tolerance-set membership equal the oracle's, each exception listed; drafts stay `screen-only` until GATE-TRF-01 (≥ 95% within $1) also passes (C-31) | M1 base scope, class `record`: the renderer result or a typed oracle-blocked record, plus a passing `screen-only` guard whenever any assurance prerequisite is unpassed. Freeze the applicable row oracle before testing | Withhold assured renderer output until KA-FILE-01, the applicable row oracle and GATE-TRF-01 all pass |
 | GATE-GYM-STEP-01 | §30 | K · episode semantics | GYM-E1–E13, including the causality metamorphic test and the diverging-trace event-identity test | All rules pass; 0 causality violations in 10⁴ perturbations; 0 reassigned draws | M1 | No episode scored |
```

**Confidence** — high. **Category** — correctness.

