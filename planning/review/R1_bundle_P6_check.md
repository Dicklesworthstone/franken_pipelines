# Round 1 items routed to P6

<!-- from R1-cc2.md -->
## R1-cc2-09 — Remove stale harmonization notes and two leftovers

- **Sections:** §5.2, §11.12, §37.4, §54.3 and §57.8.
- **Category:** correctness, cut/merge. **Confidence:** high. **Lines saved:** about 19.

**Analysis.** Several notes describe defects that assembly has already fixed. Each one sends an implementer to look
for a problem that no longer exists, or contradicts the text it annotates.

**Stale notes:**
- **OPEN-THESIS-3** (1087 and 14477) says §0.4 "still awaits" the ten-flag and D-14 wording. §0.4 already lists ten
  flags (210–219) and the D-14 slots (253–258).
- **OPEN-THESIS-2** (14476) is resolved ("they now exist there").
- **OPEN-019** (14472) says B7's disagreement register "is not yet written". It exists
  (`~/brennerbot_sessions/fpipe-b7-20261127/distillations/disagreement_register.md`, 29 KB, 2026-11-27), and Appendix
  B.7 (16541) cites it as FACT.
- **§57.8 OPEN-DLV items.** Each has been harmonized:
  - DLV-4: §19.8.6 now states the exact oracles.
  - DLV-5: §34.5 uses η·H_hi and the both-run rule.
  - DLV-9: §13.14 and §52.3 state 219,150 sim-days/h.
  - DLV-11: §52.4 registers both INT ids, and §52.3 places GATE-TRF-02 at M2.
  - DLV-3: the GTN-first sites are rebound. One residue is left, GATE-SCHED-03's GTN replay (5021).

**Leftovers:**
- OPEN-015's rename was never applied to the §37.4 M2 row (10611), which still says "an over-earning policy".
- §11.12 has a duplicated table header (2708–2709) above the real five-column header.

The appendix preface and K.6's "replaces P4 §37.5" sentence are stale too. They are handled in R1-cc2-02 and
R1-cc2-03.

**How it could fail.** The GATE-SCHED-03 residue needs a lead ruling. The replacement line says so instead of
deciding it.

```diff
@@ §5.2 (line 1087) @@
-| OPEN-THESIS-3 | **Resolved** by P4 §37.9: §37.4–§37.5 now use unnamed or D-14 systems and interval G only. P0 §0.4's nine-flag and GTN-first wording still awaits the ten-flag decision and B7 FINAL D-14. | Lead | Re-harmonise P0 at assembly (DLV-3, DLV-4) |
@@ §54.3 (line 14472) @@
-| OPEN-019 | B7's disagreement register (`distillations/disagreement_register.md`) is not yet written | Lead | The written register | §52.5 and this register stand in; a disagreement found later reopens the gate it affects | M0 |
+| OPEN-019 | B7's disagreement register | Lead | The written register | Resolved: written 2026-11-27 (`~/brennerbot_sessions/fpipe-b7-20261127/distillations/disagreement_register.md`; B.7 cites it); §52.5 reconciles against it | M0 |
@@ §54.3 (lines 14476–14477) @@
-| OPEN-THESIS-2 | REGISTRIES.md lacked verb rows for `company`, `question`, `org`, `memo`, `open` and `anchor diff` | Lead (P1) | Registry rows before assembly | P5 §44 rows stand in (they now exist there) | Assembly |
-| OPEN-THESIS-3 | P0 §0.4 items 2 and 9 still say nine flags and GTN first; P4 §37.4–§37.5 use GTN-like worlds and point G | Lead (P1) | Re-harmonization (DLV-3, DLV-4) | Ten flags (lead decision 1); D-14 slots; interval G (D-21) govern | Assembly |
@@ §57.8, OPEN-DLV-3, -4 and -5 (lines 16132–16141) @@
-- **OPEN-DLV-3 (GTN still primary).** D-14 (B7) demotes GTN, but several Parts still use it as a first system: P0 §0.4
-  item 9; P3a §13 (T-6, GATE-NET-RECON-01, GATE-HYD-T6, the throughput floor "on GTN"); P3b (the GATE-SCHED-03 GTN
-  replay); P4 (the "GTN-like" RegCo, GATE-GYM-PARITY-01 on Kingsgate); P6 §50 (GATE-DATA-05, -06, KA-DATA-05, -09).
-  Rebind them to the D-14 slots: Alliance (SYS-GAS-1, boundary and rate), Viking (SYS-GAS-2, provisional, with
-  OPEN-SYS-GAS-2-FALLBACK), SYS-HYD-1, Keystone (SYS-LIQ-1) and the SFPP cohort (SYS-LIQ-2). GTN keeps only the XPress
-  natural experiment; NBPL keeps only 549B recontracting and position-event modelling.
-- **OPEN-DLV-4 (P3b's KA tolerances).** P3b §19.8.6 states KA tolerances that predate B7: −1.42 ± 0.05 pp,
-  1.014290 ± 0.0001, and KA-RB-06. B7's exact oracles govern, and KA-RB-06 is tombstoned (§52.2).
-- **OPEN-DLV-5 (P4's KILL-RLPIPE).** P4 §34.5 states KILL-RLPIPE with a point G ≥ 0.05 and ≥ 80% of members. D-21
-  (B7) replaces it with η·H_hi and the both-run cell-intersection rule (F66). §52.3 and BD-228 use B7's form.
+- **OPEN-DLV-3, -4, -5, -9 and -11 (harmonized at assembly).** One residue: GATE-SCHED-03 still replays GTN's EBB
+  history (§17.8). The lead either confirms it as an archival scheduling fixture, since GTN serves the deepest
+  history (§47.8) and D-14 governs first systems, not fixtures, or rebinds it to SYS-GAS-1.
@@ §57.8, OPEN-DLV-9 (lines 16152–16154) @@
-- **OPEN-DLV-9 (stale throughput text).** P3a §13 sets ≥ 10⁵ sim-days/h on GTN, and ASSEMBLY's OPEN-HYD-1 proposes
-  ≤ 150 s per episode. D-19 (B7) supersedes both: ≥ 219,150 sim-days/h on SYS-HYD-1 and a pinned scale fixture of
-  ≥ 100 nodes and ≥ 8 active clamped stations (BD-210), as §52.3 now states.
@@ §57.8, OPEN-DLV-11 (lines 16158–16161) @@
-- **OPEN-DLV-11 (gaps in §52.3).** Every GATE, KILL and KA id this Part cites is in §52.3 except two P5 admission
-  gates: INT-FSIM-PACK-01 (BD-207) and INT-FTUI-01 (BD-114). §52.3 also places GATE-TRF-02 at M1, where P3b §19 and
-  this Part place it at M2 (BD-189). SLO-RB-01 and SLO-SUB-09 are P5 SLOs, not gates. Proposed fix: P7 §52.4 registers
-  the two INT ids, and P3b and P7 agree GATE-TRF-02's milestone.
@@ §37.4, M2 row (line 10611) @@
-| **M2** | Gym world v1 "RegCo", on the fitted-physics lane with no hydraulics by design (§30.3): members seeded from perturbed SYS-GAS-1 and SYS-LIQ-1 records, contract, rate, settlement and recontracting actions, regulator and shipper personas, D-24 open balances, position-matched null arms; confirmation ensemble M ≥ 12; a fixture where a dated event changes the best cross-epoch action (D-12); a scored public forecast record whose counted outcomes have verified D-26 commitments strictly preceding both the target period's start and the earliest verifiable public disclosure of the target observation (nowcasts reported apart, never counted); reality-lane open rounds (§36.7) [TARGET]; SCN-TEXT-01; first ModelConditional orderings on `TRK-RATES-01`; at least one episode in which an over-earning policy is checked by the regulator persona through the same screen (B5 M2) | GATE-GYM-NULL-01; GATE-GYM-ENS-01; GATE-GYM-PROBE-01; GATE-GYM-AUDIT-01; GATE-GYM-TV-01; GATE-GYM-TEXT-01; GATE-CBR-02; GATE-RQ-01; GATE-DEBRIEF-01/-02 on RegCo |
+| **M2** | Gym world v1 "RegCo", on the fitted-physics lane with no hydraulics by design (§30.3): members seeded from perturbed SYS-GAS-1 and SYS-LIQ-1 records, contract, rate, settlement and recontracting actions, regulator and shipper personas, D-24 open balances, position-matched null arms; confirmation ensemble M ≥ 12; a fixture where a dated event changes the best cross-epoch action (D-12); a scored public forecast record whose counted outcomes have verified D-26 commitments strictly preceding both the target period's start and the earliest verifiable public disclosure of the target observation (nowcasts reported apart, never counted); reality-lane open rounds (§36.7) [TARGET]; SCN-TEXT-01; first ModelConditional orderings on `TRK-RATES-01`; at least one episode in which a policy whose earned return sits above the screen threshold is checked by the regulator persona through the same screen (B5 M2; INV-RB-02 wording, OPEN-015) | GATE-GYM-NULL-01; GATE-GYM-ENS-01; GATE-GYM-PROBE-01; GATE-GYM-AUDIT-01; GATE-GYM-TV-01; GATE-GYM-TEXT-01; GATE-CBR-02; GATE-RQ-01; GATE-DEBRIEF-01/-02 on RegCo |
@@ §11.12, the duplicated header (lines 2708–2709) @@
-| Verb | Inputs | Output | Typical refusals |
-|---|---|---|---|
 | Verb (`fpline alignment …`) | Class | Inputs | Output | Typical refusals |
 |---|---|---|---|---|
```

---


---

<!-- from R1-cod1.md -->
## R1-cod1-01 · Remove the frankensim dependency that survives the dependency firewall

**Sections affected** Part II crate table and §§7.4, 10.2, 10.6 · Part V §§39.4, 41.7, 41.10, 42.3, 43.4

The M0 forecast crate imports three frankensim leaves in Part II and zero in §42.3. The M0 hash and deterministic-math lifts also import covered source even when the build graph is clean. A Ratebase fixture can therefore pass an import check while still needing a rights decision which D-12 puts outside the milestone's dependencies. Give the early build an independently sourced foundation and test the exact locked distribution, including source and test fixtures. Keep frankensim consumers behind their D-28 admission track. Source for scope and defaults is B7 FINAL D-12 and D-28. Apply that scope to other covered siblings according to their recorded rights disposition.

```diff
diff --git a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -1112,1 +1112,1 @@
-| `fpline-forecast` | K | Forecast registrations, proper scores, calibration records, monitors, reference classes; shared with Hydrotest (§10). It consumes `fs-evidence`, `fs-eproc` and `fs-robust` by pinned rev (D-28). |
+| `fpline-forecast` | K | Forecast registrations, proper scores, calibration records, monitors and reference classes (§10), shared with Hydrotest. Its M0–M2 implementation uses the local Claim contract and independently sourced scoring and monitoring primitives [DESIGN; D-12]. |
@@ -1670,1 +1670,1 @@
-| NL-1 | A derived claim's colour is `fs_evidence::color::compose` over its inputs and never exceeds the weakest; headlines use `fs_robust::weakest_color` [FACT, frankensim `crates/fs-evidence/src/color.rs:848`, `crates/fs-robust/src/lib.rs:181` @ `93cb0d8678`, 2026-11-27] |
+| NL-1 | The local evidence algebra composes the input ceilings and cannot exceed any of them. Headlines use the same rule. A D-28-qualified adapter must demonstrate parity on the shared colour subset and preserve any stricter local ceiling [DESIGN]. |
@@ -2166,3 +2166,3 @@
-3. **A flip margin with probability `NotStated`**: the smallest perturbation that changes the decision, from
-   `fs_evidence::FlippingUnknown` [FACT, frankensim `crates/fs-evidence/src/uncertainty.rs:847` @ `93cb0d8678`]. It
-   is the honest default when no reference class is verified.
+3. **A flip margin with probability `NotStated` [DESIGN]**: the smallest registered perturbation that changes the
+   decision. Use this default without a verified reference class. A D-28-qualified `FlippingUnknown` adapter can
+   supply the same interface after parity on the local fixtures.
@@ -2288,2 +2288,2 @@
-| Coverage | Interval hit rate vs nominal | `fs_eproc::BernoulliMixtureCs` [FACT, frankensim `crates/fs-eproc/src/bernoulli.rs:68`]. Valid only on 1-step-ahead, non-overlapping forecasts. |
-| PairwiseRace | Model A vs model B on a shared loss | `fs_eproc::PairwiseRace` [FACT, `crates/fs-eproc/src/lib.rs:171`]; refuses losses outside its declared span |
+| Coverage | Interval hit rate vs nominal | Local Bernoulli mixture confidence sequence with its registered conditional-coverage assumptions and non-overlapping, one-step-ahead admission rule [DESIGN]. |
+| PairwiseRace | Model A vs model B on a shared loss | Local sequential comparison with a named loss-span and null contract. Refuse out-of-span losses and keep unqualified monitoring descriptive. Qualify any later D-28 adapter against the same fixtures [DESIGN]. |
@@ -11160,4 +11160,1 @@
-- **Hash implementation at M0 [DESIGN].** The D-12 firewall forbids an M0 build dependency on frankensim, so
-  `fpline-core::hash` lifts `fs-blake3/src/lib.rs` with a `lifts.toml` row, exactly as mining did
-  (`franken_mining/registries/lifts.toml:25-31` @ `1ea859e77`) [FACT for the precedent]. At M3 the lift retires in
-  favour of the leaf closure's `fs-blake3` if a 10⁴-input golden digest matches (§41.7).
+- **Hash implementation at M0 [DESIGN].** Select and pin an independently sourced BLAKE3 implementation with documented provenance and rights disposition. Verify official digest vectors and the canonical batch and CAS encodings. Keep the algorithm and durable bytes fixed across any qualified implementation replacement.
@@ -11679,5 +11676,3 @@
-| Planned lift | Why it is lifted, not consumed | Retires when |
-|---|---|---|
-| `fs-blake3/src/lib.rs` → `fpline-core::hash` | M0 needs BLAKE3 for the CAS before the D-12 firewall allows frankensim | M3, if the leaf's 10⁴-input golden digest matches |
-| `fs-math/src/det.rs` → `fpline-core::det` | M0 Ratebase and the M1 gym need deterministic transcendentals (§43.4) | Same |
-| `xtask/src/matdb_pack.rs` → `fpline-matdb-pack` (only if INT-FSIM-PACK-00 fails) | The compiler is not in a leaf | `fs-matdb-compile` lands (ask C7) |
+| Planned lift | When eligible | Retires when |
+|---|---|---|
+| `xtask/src/matdb_pack.rs` → `fpline-matdb-pack` | After a failed INT-FSIM-PACK-00 spike and an applicable recorded rights disposition (D-12, D-28) | `fs-matdb-compile` lands (ask C7) |
@@ -11730,3 +11725,1 @@
-- **Milestones.** M0: lifts of hash and det. M1: the `fpline-eos` port and the `fpline-integrity` cards. M3: FD-FSIM-00
-  leaves, GATE-EOS-NIST, card tranches T1 and T2, the pack spike (or lift), GATE-GYM-MEMO-01. M4: simworker. M5: the
-  integrity FEM cross-checks for the evidence map. M6: first donations merged [TARGET].
+- **Milestones [DESIGN].** M0: independently sourced hash and deterministic arithmetic. M1: clean-room `fpline-eos` and `fpline-integrity` cards. M3: admitted FD-FSIM-00 leaves, GATE-EOS-NIST, card tranches T1 and T2, the pack spike or eligible lift, and GATE-GYM-MEMO-01. M4: simworker. M5: qualified integrity FEM cross-checks. M6: first donations merged [TARGET].
@@ -11797,1 +11790,1 @@
-| `fpline-core` | S0 | Trench, Plumb | std; lifted hash and det (§41.7) | 8 | M0 |
+| `fpline-core` | S0 | Trench, Plumb | pinned independent hash and deterministic arithmetic providers (§39.4, §43.4) | 8 | M0 |
@@ -11998,4 +11991,1 @@
-- **Transcendentals.** K and E outputs use `fpline-core::det` (exp, ln, pow, sin, cos, atan2, cbrt), lifted from
-  `fs-math/src/det.rs` as mining did (`franken_mining/registries/lifts.toml:17-23`). `f64::exp` and the other libm calls
-  are `clippy::disallowed_methods` in K and E. `sqrt` is IEEE correctly rounded and allowed. `mul_add` is used only
-  inside `det`.
+- **Transcendentals [DESIGN].** K and E call a small project-owned `det` interface backed by independently sourced, pinned implementations for the functions each milestone needs. Admit functions individually with an independent numerical oracle and KA-SUB-12 replay vectors. Keep direct platform-libm calls outside certified paths and pin the provider and flags in the stack lock. As part of M0–M2 scope checks, verify the wedge and RegCo profiles from a checkout containing only declared inputs, with neither frankensim nor FA artifacts. Inspect the resolved build, test and tooling closures and the source/fixture manifest, including copied code. Record covered dependencies under D-12 before build, tool delivery or evaluation.
```

**Confidence** high  
**Category** architecture


---

<!-- from R1-cod2.md -->
## R1-cod2-07 Give allocation closure one owner and book the OBA leg explicitly

**Sections** §14.6 and §17.3.4

**Category** cut/merge · **Confidence** high

The plan currently specifies both confirmed-nomination and scheduled-quantity pro rata, and the Gasday sum excludes the operator entry that makes an OBA close. In a synthetic point-day with 95 Dth measured and 100 Dth scheduled, the balancing leg must be −5 Dth or the system either refuses a valid allocation or silently changes shipper title. D-08 requires exact closure. Preserve posted precision with integer minor units and reject undefined allocations with a typed reason. The OBA obligation applies at interconnections with another interstate or intrastate pipeline. [18 CFR §284.12(b)(2)(i), edition 2026-11-25](https://www.ecfr.gov/current/title-18/chapter-I/subchapter-I/part-284/subpart-A/section-284.12).

~~~diff
diff --git a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -3892,6 +3892,8 @@
-  Σ_parties alloc_binding(p, d, party)⁽ᵛ⁾ = M(p, d)⁽ᵛ⁾, exactly.
-
-**Integer arithmetic for ±0** [DESIGN]. Allocations are integer Dth (integer bbl for liquids). Every method computes
-rational shares, then assigns the integer residue by largest remainder, ties broken by the method's declared rank
-order. *Why:* D-08 requires ±0, which floating shares with a tolerance cannot meet. *Alternative beaten:* decimal
-allocations with a rounding line, which create an un-owned residue every day.
+  Σ_alloc_accounts alloc_binding(p, d, account)⁽ᵛ⁾ = M(p, d)⁽ᵛ⁾, exactly.
+
+**[DESIGN]** Allocate in signed integer counts of the authoritative settlement quantum for the point, quantity
+basis and vintage. Use exact rational shares. The PDA supplies the determinant, rounding order and lawful
+residue account. Apply largest remainder only where that rule permits it. Preserve direction, component and
+base in closure keys. Refuse an undefined sharing denominator with nonzero measurement unless the effective
+PDA supplies an eligible residual account. The OBA operator leg lives in a typed account alongside shipper
+allocations and is eligible for an opposite-signed correction.
@@ -3905,1 +3907,1 @@
-| Pro rata | By confirmed nominations | Largest remainder |
+| Pro rata | Use the effective PDA's cited weights, e.g. confirmed nominations or final scheduled quantities. | Apply its declared remainder rule. |
@@ -4828,23 +4830,6 @@
-D-08 requires that at commit, for each point p and gas day d:
-
-  Σ_{shipper, contract} alc(p, d) = M(p, d)   exactly (±0)
-
-where M is the measured quantity at its measurement vintage. The allocation methods are tariff or OBA parameters:
-
-| Method | Rule | Typical use |
-|---|---|---|
-| Pro rata to scheduled | alc_n = M · q_s,n / Σ q_s | default at multi-shipper points |
-| Ranked | fill in the order declared by the point operator | operator's predetermined allocation |
-| Operator-take-all (OBA) | shippers get their scheduled quantities; M − Σ q_s goes to the OBA balance | interconnects with OBAs (284.12(b)(2)(i) requires OBAs at all interconnects [V-eCFR]) |
-| Swing | one designated shipper absorbs the difference | single-supplier points |
-
-Measurement corrections stay open for 6 + 3 months (D-08). A correction re-allocates under the method in force on
-the original gas day and creates prior-period adjustments. It never silently restates a posted allocation, because
-records are bitemporal (D-07).
-
-System title balance closes at period end:
-
-  Σ receipts − Σ deliveries − fuel retained − ΔLinepack − Δstorage = LAUF
-
-LAUF is a residual, never attributed to a shipper except through the tariff's in-kind retention percentage
-(INV-SCHED-07; D-08). The LAUF posterior is §11's, not Gasday's.
+**[DESIGN]** Gasday passes immutable confirmed and scheduled inputs to Prover's single allocation and vintage
+contract (§14.6–§14.7) and consumes its binding shipper and OBA-account rows for settlement. Require exact
+closure by vintage before commit (D-08). A PPA replays the effective original PDA and books only the signed
+delta against the previous accepted vintage. Physical and title close use §14.7. [TARGET] Exercise a 95 Dth
+point with 100 Dth scheduled, a −5 Dth OBA leg and a later corrected meter vintage with an unchanged shipper
+schedule. In a separate point-day, show that confirmed and scheduled weights yield distinct, authorized results.
@@ -4921,1 +4906,1 @@
-| INV-SCHED-01 | Allocation completeness: Σ alc(p, d) = M(p, d) at commit, per point-day, at the stated measurement vintage (D-08) |
+| INV-SCHED-01 | Exact point-day allocation closure includes eligible shipper/contract and OBA operator accounts at the authoritative measurement vintage (§14.6, D-08). |
~~~


---

<!-- from R1-cod2.md -->
## R1-cod2-30 Keep one written contract for Viking promotion and the fuel null battery

**Sections** §11.14, §13.19 and §19.8.7

**Category** cut/merge · **Confidence** high

The plan repeats Viking's proviso, fallback and fuel panel across Alignment, Linepack, Prover, Hub and Ratebase. Assembled fragments can acquire conflicting gate interpretations. Give the binding D-14 slot/promotion contract one domain pointer, keep the graph and forecast consumers focused on their own evidence and retain the independent freeze and unfilled slot semantics. This replaces 25 lines in two peripheral repetitions and keeps the applicable null contract tied directly to FINAL.

~~~diff
diff --git a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -2784,13 +2784,3 @@
-**Viking is provisional** [FACT and DESIGN, D-14]. On the posted constant 37.500 GJ/10³ m³ basis, its 80.66%
-minimum quarter (2025 Q1) clears 80% by 0.66 pp. That margin fails at an adverse heat-basis error of only 0.82%
-(37.193 GJ/10³ m³ = 37.500 × 80/80.66), so energy parity waits for an independently bounded matched heat basis
-(OPEN-VIKING-HEAT). Viking's EBB moved to Trellis from gas day 2025-12-01, and `oneok.com/vgt` returns a 301 redirect
-[FACT, P6 §46]; earlier free EBB history is probably unavailable [HYP]. The fallback (OPEN-SYS-GAS-2-FALLBACK) has
-two triggers: a heat-margin failure under OPEN-VIKING-HEAT, or 12 consecutive months without forward free EBB
-harvest under D-13's approved posture. Before any fallback result is opened, the candidate roster is frozen and
-logged in ranked order, with its tie-break and exact data and test windows. On a trigger, only the first roster
-candidate passing the full D-14 boundary, forecast-headroom and station-fuel contracts (§13.19) is promoted. With no
-frozen ranking or no passing candidate, SYS-GAS-2 is recorded as unfilled. The gap does not block the manufactured
-M3 path on SYS-HYD-1. Every pilot result is re-run on the frozen series before it qualifies a system. Network
-reconstruction procedures (Survey §48) emit events and control points into this register. They never write a
-compiled graph.
+[DESIGN] Survey emits source facts, events and control points for the selected D-14 slots. Alignment consumes
+the logged SYS-GAS-2 status, heat-basis check and frozen fallback selection under B7 FINAL D-14 and §13.19.
+An unfilled slot leaves SYS-HYD-1 independently eligible. Authors and consumers use compiled topology through §11.6.
@@ -5826,12 +5816,5 @@
-**Daily throughput series** qualify only with headroom: 1-day persistence MAPE > 3% or 30-day > 10% (D-14). Viking
-qualifies at 8.81% and 60.40%, provisionally: its EBB moved to Trellis from gas day 2025-12-01 [FACT], earlier free
-EBB history is probably unavailable [HYP, P6], and its heat margin is 0.82% (failure point 37.193 GJ/10³ m³,
-`OPEN-VIKING-HEAT`). **Fallback** (D-14, B7 F73, F78). The trigger is either a heat-margin failure under
-`OPEN-VIKING-HEAT` or 12 consecutive months without forward free EBB harvest under D-13. Before any fallback result is
-opened, the candidate roster is frozen and logged in ranked order, with its tie-break and exact data and test windows.
-The slot passes only to the first roster candidate that passes the full D-14 boundary, forecast-headroom and
-station-fuel contracts. Station fuel requires each of the five nulls to fail in at least two of the three holdout
-years (the years may differ by null), the candidate to pass in at least two, and the candidate to beat the best null
-by the preregistered paired margin on a valid full panel. With no frozen ranking or no passing candidate, SYS-GAS-2 is
-recorded unfilled after the trigger; the gap does not block the manufactured M3 path (SYS-HYD-1). The owed roster is
-`OPEN-SYS-GAS-2-FALLBACK`. Alliance (SYS-GAS-1) is excluded from forecast qualification.
+**Daily throughput series** [DESIGN]. Read the selected-slot and persistence-headroom decision from the D-14
+qualification receipt (§13.19, OPEN-SYS-GAS-2-FALLBACK). Register a named series against its own admitted
+volumetric or energy target, retaining the selected slot, match uncertainty and provisional status. Apply
+D-26 first-disclosure and target-period tests to each registration. Withhold the named lane when the slot
+remains unfilled. Manufactured verification proceeds on SYS-HYD-1.
~~~


---

<!-- from R1-cod3.md -->
## R1-cod3-04 — Reconcile the rolling FERC feed to an enumerated filing inventory

**Sections** §46.3, §§47.7, 47.9–47.12. **Confidence** high. **Category** robustness.

A rolling feed that returns HTTP 200 can silently skip filings after an outage. The M0 feed parser fixture tests the shape of a single snapshot. FERC documents month-qualified RSS queries and a public submission history, so recovery can operate within the keyless route. Reconcile official filing identities and original/amended/migrated status before certifying a cohort. A partial harvest can keep useful rows while surfacing a missing census denominator. [FERC eForms Refresh, August 26 and May 6, 2022 notices](https://www.ferc.gov/filing-forms/eforms-refresh)

```diff
@@ -12859,1 +12859,1 @@
-| `ferc.ecollection` | eCollection RSS; Form 2/2-A/3-Q/6/6-Q XBRL instances, including the Jan–Sep 2026 3-Q YTD set | Daily; hourly in filing season (the feed holds only 650 items) | Week 1 | KA-RB-04 census (M0); the 3-Q information cutoffs of §50.7's remainder forms (M0); KA-RB-05/official as-filed Form 6 Page 700 for B3's FY2023–2025 scope, selection frozen before any residual opens (M1; D-11); B5 T-5 3-Q parse (M2); Survey's share of SLO-RB-01, ≤ 2 h from feed item to `ff_` facts [TARGET] | none |
+| `ferc.ecollection` | Current and month-qualified eCollection RSS, Public Submission History, and original Form 2/2-A/3-Q/6/6-Q instances [FACT, FERC eForms Refresh, 2022-08-26 and 2022-05-06] | Daily; hourly in filing season. If consecutive snapshots lack an overlap, open a gap and reconcile its affected months against the official submission inventory | Week 1 | KA-RB-04 (M0); §50.7 cutoff sets (M0); KA-RB-05/official as-filed scope frozen before residuals (M1); T-5 (M2). Keep SLO-RB-01 ≤ 2 h from feed item to facts [TARGET] separate from completeness | none |
@@ -12945,1 +12945,1 @@
-| KA-DATA-03 | eCollection feed parser on the pinned 2026-11-27 snapshot reproduces the form counts (3-Q gas 156, 3-Q electric 257, 6-Q 232, 1-F 2, 1 2, 2-A 1) | Exact | M0 |
+| KA-DATA-03 | Pinned feed form counts, plus a replay after rollover with a skipped month and overlapping archive results | Exact snapshot counts. Reconcile each in-scope submission ID and status to the official inventory before a complete-cohort claim. Preserve migrated records as their own source class. Report any unresolved range, source disagreement or missing original as a gap | M0 |
```


---

<!-- from R1-cod3.md -->
## R1-cod3-05 — Qualify rights for each use across the full provenance chain

**Sections** §§46.2, 47.2, 47.5, 47.12, 49.2. **Confidence** high. **Category** architecture.

Taking the maximum of L0–L4 loses obligations. A derivative containing an ODbL dependency and an attribution-licensed dependency still has to account for both. An owner ruling cannot supply permission that a rights holder has withheld. A regulator's site can also host third-party filings and prices alongside government-authored material. Make this one policy check at acquisition and export, with lineage through fitted cards and agent-visible results. [17 USC §105](https://www.govinfo.gov/content/pkg/USCODE-2024-title17/pdf/USCODE-2024-title17-chap1-sec105.pdf), [ODbL 1.0 §§2.4, 4.2–4.6](https://opendatacommons.org/licenses/odbl/1-0/), [AER Copyright and Disclaimer](https://www.aer.ca/copyright-and-disclaimer)

```diff
@@ -12431,1 +12431,1 @@
-| L0 | Public domain | US federal works ("Copyright protection under this title is not available for any work of the United States Government", 17 U.S.C. §105 [FACT V-P; law.cornell.edu/uscode/text/17/105]) | Free to publish with citation |
+| L0 | Documented public-domain material | Covered US government works under 17 U.S.C. §105 [FACT]. Verify authorship at the object or layer grain, including third-party material served by government hosts | Publish with citation after checking the operation and venue |
@@ -12434,1 +12434,1 @@
-| L3 | Proprietary site terms, or terms unclear | AER copyright terms; BCER ("All rights reserved" footer); EBB site terms; LSEG-sourced EIA prices; GEM commercial-use process | Internal use; publication needs a ruling per source |
+| L3 | Proprietary site terms, or terms unclear | AER copyright terms, EBB terms, LSEG-sourced EIA prices | Use only within the recorded operation grant. An L3 designation supplies no permission |
@@ -12707,1 +12707,1 @@
-| `AccessTerms` | licence class L0–L4, licence text hash, attribution string, robots result (fetched_at, sha256, disallow set for our agent string), terms-of-use URL and hash, `automated_access` {permitted, silent, prohibited, unknown}, key requirement, owner ruling ref, `valid` | Re-read every 90 days and on any hash change (INV-DATA-02) |
+| `AccessTerms` | licence class L0–L4, scoped artifact/layer and rights holder, licence/terms URL and hash, attribution, robots result, access method, `automated_access` status, key requirement, operation grants, conditions, expiry and approval/permission refs | Re-read every 90 days and on any hash change (INV-DATA-02) |
@@ -12765,8 +12765,8 @@
-Licence classes form a chain L0 < L1 < L2 < L3 < L4. A derived artifact A takes the join of its inputs:
-
-  lic(A) = max { class(i) : i ∈ inputs(A) }, with L4 inputs impossible by INV-DATA-05.
-
-Publishing A outside the project requires lic(A) ≤ L1, or a recorded owner ruling for each L2–L3 input
-(INV-DATA-10; FPLINE-REF-344); L1 attribution strings are collected into the artifact's notice. [DESIGN] *Reason:*
-Shadow priors and network artifacts mix L0 federal data with OGL, CC-BY, ODbL and AER inputs; one rule decides them
-all. *Alternative beaten:* per-artifact legal review, which does not scale to nightly builds.
+**[DESIGN]** Use L0–L4 for catalog triage. For each acquisition, internal fit, vendor/model disclosure or
+publication, check the applicable grants and combine all compatible conditions on transitive inputs.
+Carry the terms version, asset or layer, artifact form, permitted venue, attribution and any permission
+through normalized facts, joined tables, fitted cards and exports. Refuse an out-of-grant operation or
+incompatible obligations (FPLINE-REF-344). An owner ruling selects a supported disposition or records an
+obtained permission. L4 remains excluded. Keep an independent public-input rebuild available where feasible.
+Exercise a mixed ODbL/attribution case and a third-party layer on a public host, including a restricted input
+used only in fitting. Test that export preserves obligations inherited through the fit.
@@ -12917,2 +12917,2 @@
-  vintages. **INV-DATA-09** No as-of read returns a vintage published after its anchor. **INV-DATA-10** An
-  artifact's licence is the join of its inputs. **INV-DATA-11** EBB quantities are never `Measured`.
+  vintages. **INV-DATA-09** No as-of read returns a vintage published after its anchor. **INV-DATA-10** Each
+  artifact operation satisfies the transitive grants and compatible terms in §47.5. **INV-DATA-11** EBB quantities are never `Measured`.
@@ -13127,1 +13127,1 @@
-| `SynthesisCard` | target system, marginals, dependence model, constraints (§49.5), seed policy, validation results (§49.10), licence join (§47.5) | Read by `fpline-gym-shadow`; versioned and hashed |
+| `SynthesisCard` | target system, marginals, dependence model, constraints (§49.5), seed policy, validation results (§49.10), transitive rights/terms manifest (§47.5) | Read by `fpline-gym-shadow`; versioned and hashed |
```


---

<!-- from R1-cod3.md -->
## R1-cod3-12 — Use distinct source publication and project knowledge coordinates

**Sections** §§26.10, 47.2, 47.7, 50.8. **Confidence** high. **Category** robustness.

A corrected file fetched after an anchor can carry the original report period, and a parser corrected later can newly infer a fact from old bytes. Neither was available to an operational decision before its project record coordinate. Conversely, a reconstruction can use an old filing located today when independent evidence establishes historical publication. Preserve that distinction and the amendment's actual scope. A partial amended filing that changes one schedule must not either wipe every other schedule or silently inherit one it explicitly withdrew.

```diff
@@ -12792,7 +12792,8 @@
-A FilingFact series is a chain of vintages. The as-of read is
-
-  fact(x, t) = the vintage v of x with the greatest publication_time(v) ≤ t.
-
-No read returns a vintage published after its anchor (INV-DATA-09; Plumb's FPLINE-REF-208). A query across restated
-vintages without a vintage policy is refused with FPLINE-REF-221. Amendments and resubmissions are new vintages;
-nothing is overwritten (INV-DATA-08). [DESIGN; D-11]
+**[DESIGN, D-11, §9]** A FilingFact carries its reporting interval, evidenced source-publication interval,
+raw acquisition coordinate and parser/fact-admission coordinate. An operational as-known-at read pins the
+decision's admitted evidence cut and parser, and applies its source vintage rule. A historical public-as-of
+reconstruction may admit bytes recovered later only with independent evidence for the exact historical vintage
+and its publication cutoff. Label these reads as reconstructions. Unknown publication stays unknown.
+Record explicit amendment edges and their scope (full replacement, specified schedules, or ambiguous).
+Expose unaffected facts with their original vintages and refuse an ambiguous overlay. Preserve explicit
+withdrawals and nils. Apply REF-208 to lookahead and REF-221 to an unspecified vintage rule.
@@ -12946,1 +12947,1 @@
-| KA-DATA-04 | As-of reads on Northwest's Form 2 before and after 2026-08-20 return the pre- and post-resubmission vintages of p.521 and p.331, and the same p.520 (MOR C093) | Exact | M0 |
+| KA-DATA-04 | Northwest resubmission fixture plus a late ingest, a new parser, a partial amendment and an explicit withdrawal | Exact source bytes, schedule coverage and receipt for each historical and operational anchor. No inference from fetch time alone | M0 |
```


---

<!-- from R1-cod3.md -->
## R1-cod3-17 — Govern harvest attempts at execution and prove progress

**Sections** §§47.2–47.4, 47.10, 47.12. **Confidence** high. **Category** robustness.

A plan assembled before a terms change can be replayed after it. A redirect can switch hosts and terms. Independent workers can each stay under a host-local limit while their combined requests exceed the publisher's cap. Separately, HTTP success and 304 attest access, but neither makes an overdue dataset fresh. Keep one governor state across restart and connect freshness to data coverage against the expected publisher cadence.

```diff
@@ -12721,2 +12721,4 @@
-2. **Fetch (effectful, confined).** `fplined --role harvester`, Survey's only process with outbound HTTP, executes the
-   plan through the governor (§47.4) and writes `RawObject`s to CAS and a `HarvestRun`.
+2. **Fetch (effectful, confined).** `fplined --role harvester` revalidates current terms, URL/path, source scope,
+   access restrictions and shared host/publisher budget before each request or redirect. Fence active plans
+   against block notices and terms changes. Persist cooldown and budget across restart and honor Retry-After as
+   a minimum. Append the run receipt and admit only scope- and content-validated objects.
@@ -12884,3 +12886,5 @@
-A source is **stale** when now − last_success > latency + tolerance; a decision-facing claim reading it is refused
-(FPLINE-REF-241), a historical query is not. A `SchemaFingerprint` change quarantines new facts until the parser
-passes its golden fixtures (FPLINE-REF-242; F-B5-12). EIA's staff cuts (R6 §2) make this a standing need. [DESIGN]
+**[DESIGN]** Track transport health, last complete validated dataset vintage, expected publication window and
+coverage by dataset, together with the last valid object and any missing windows. A 304 or repeated stale
+payload updates transport health only. Verify expected keys, units, report period and file completeness before
+advancing the coverage watermark. A claim needing an overdue or quarantined slice refuses under 241 or 242.
+Historical reads bind an explicit complete vintage.
@@ -12944,1 +12948,1 @@
-| GATE-DATA-03 | Politeness: property test of the governor; replay of 30 days of `HarvestRun`s against host budgets and robots sets | Zero over-budget requests; zero disallowed fetches | M0 (governor); continuous |
+| GATE-DATA-03 | Governor property test and 30-day replay with concurrent workers, restart, long Retry-After, redirect, changed terms and stale 304 responses | Zero over-budget or disallowed fetches. No advance of data coverage from unchanged, invalid or partial payloads | M0 (governor); continuous |
```


---

<!-- from R1-cod3.md -->
## R1-cod3-18 — Bind a heat margin to evidence about heat content

**Sections** §§50.2–50.4, 50.9. **Confidence** high. **Category** correctness.

KA-DATA-09 proposes feeding a scheduled/CER receipt ratio into the heat bound. With a fixed posted heat factor, the ratio can also change because of scheduling versus flow, different metering support, clocks or flow corrections. An apparently perfect ratio cannot identify the heat basis. Keep Viking provisional until matched independent heat evidence bounds the relevant uncertainty. This enforces the existing D-14 test.

```diff
@@ -13455,1 +13455,1 @@
-| KA-DATA-09 | CER versus EBB final-cycle scheduled receipts over 90 days, at Kingsgate (from the backfill) and at Emerson I: ratio, spread, meter independence | Reported with an interval; feeds ε̄ in §50.2 | M3 |
+| KA-DATA-09 | CER versus EBB final-cycle scheduled receipts over 90 days, at Kingsgate and Emerson I where available, plus an independent matched heat-basis evidence check | Schedule/throughput ratio is a diagnostic. Populate ε̄ only from independently supported heating value matched to stream, clock, basis and vintage. Exercise matching ratios with different true heat factors. Viking remains provisional without a qualified bound | M3 |
```


---

<!-- from R1-cod3.md -->
## R1-cod3-19 — Match entity relations and mileage at the correct grain

**Sections** §§48.3–48.4, 48.6, 48.9. **Confidence** high. **Category** correctness.

One OPID can cover two lines in a county. A one-line reconstruction can be wrong by construction if forced to equal their total. A geometry fit can also make county mileage exact while assigning it to the wrong route. Similarly, two pipe companies can have several interconnects in one county, so mutual company IDs and similar names may not identify a physical point. Treat evidence for company relations, point identities, route hypotheses and counts as distinct surfaces, with abstention and coverage.

```diff
@@ -13016,2 +13016,4 @@
-`issuer_exact` when A lists B's CID at a, B lists A's CID at b, and names and counties agree (the mutual-listing
-rule); `estimated` when only one side lists the other; and absent when lines merely cross on a map.
+`issuer_exact` at the point grain only with reciprocal point identity, such as a documented meter or point-pair
+cross-reference at matched effective dates. Mutual CIDs establish a company relation and candidate links.
+Same-name or same-county alternatives remain unresolved without point evidence. A map crossing supplies only
+geometry evidence. Test two distinct points in the same county with identical normalized names.
@@ -13043,2 +13045,3 @@
-quarantined). The NPMS county-mileage file is the hard constraint: for OPID o and county c with published miles M_c,
-the reconstructed route r must satisfy
+quarantined). Match the NPMS county-mileage constraint to its published operator, commodity, vintage and network
+coverage. Apply it to the aggregate of matched in-scope routes only when the aggregate is complete and comparable.
+For partial coverage carry unallocated miles and unresolved scope explicitly. For complete matched scope require
@@ -13046,1 +13049,1 @@
-  |m_c(r) − M_c| ≤ 0.5 mi for every c, where m_c(r) is the geodesic length of r inside county c.
+  |Σ_r m_c(r) − M_c| ≤ 0.5 mi for every c [TARGET], with m_c the geodesic county length of each in-scope route.
@@ -13102,1 +13105,1 @@
-| GATE-NET-RECON-01 | Owned by §11.15; the Alliance US and Viking routes reproduce NPMS county miles | ±0.5 mi per county or `conflicted` | M3 |
+| GATE-NET-RECON-01 | Owned by §11.15. Reconcile Alliance US and Viking to comparable NPMS scopes. Include two routes under one OPID and rival geometries sharing county totals | ±0.5 mi where scopes match. Report unallocated miles and ambiguous geometries. Aggregate closure cannot promote an individual route to known | M3 |
```


---

<!-- from R1-cod3.md -->
## R1-cod3-20 — Validate the attributes that survive all synthesis constraints

**Sections** §§49.3–49.5, 49.9–49.10. **Confidence** high. **Category** correctness.

Rejection after raking changes the marginal distribution just as clipping does. For a synthetic table with two equally weighted cells, excluding one makes the other 100% of accepted draws. Current gates can pass a marginal fit before rejection and validate the constraints after rejection while the shipped ensemble fails the marginal fit. Fit on feasible support, then check the delivered distribution after rejection and any perturbation. Keep applicable design regimes explicit and record irreconcilable constraints rather than changing the cohort until it fits.

```diff
@@ -13172,3 +13172,4 @@
-*Reason:* a 30-inch, 0.250-inch X52 line in Class 4 has design pressure 2 · 52,000 · 0.250 / 30 × 0.40 ≈ 347 psig,
-so a draw at 1,440 psig is impossible and teaches nonsense. *Alternative beaten:* clipping after the draw, which
-distorts the marginals that raking matched.
+**[DESIGN]** Apply regime-specific feasibility to the support before raking. Distinguish structural zeros from
+unobserved cells. Re-estimate or reweight the accepted support when needed, and retain the rejection and
+weight diagnostics. If the declared marginals and constraints are infeasible together, identify the conflicting
+scopes or bins, report the residuals and mark the card unqualified. Validate after all simulation perturbations.
@@ -13244,1 +13245,1 @@
-| GATE-DATA-07 | Raking for 5 OPIDs: every published marginal reproduced; one marginal held out per OPID is predicted from the others | Fitted marginals within 0.1 mi; held-out marginal within ±10% per bin or the card is flagged | M1 (synthetic company v0) |
+| GATE-DATA-07 | Feasible-support raking for 5 OPIDs. Compare the final delivered distribution with each fitted and held-out marginal. Include incompatible scopes and a cell removed by a hard constraint | Fitted marginals within 0.1 mi on final support; held-out marginal within ±10% per bin or the card is flagged. Infeasible targets and weighted sample support are reported | M1 (synthetic company v0) |
```


---

<!-- from R1-cod3.md -->
## R1-cod3-24 — Prove EBB retention and preserve expiring approved snapshots

**Sections** §§47.2, 47.8–47.9, 47.12. **Confidence** high. **Category** robustness.

Bisection requires monotone availability. One silent holiday hole or migration can yield a much newer “first day,” and two successful endpoint requests don't establish dense history. Also, the plan's own daily-backfill illustration takes 70 days before forward capture. Expend approved capacity first on provenance and history, while reserving the small forward budget needed to prevent newly served vintages vanishing during backfill. Under the binding default, use existing receipts and replay for planning and keep collection off. The D-11 obtainable customer index has its own snapshot contract.

```diff
@@ -12710,1 +12710,1 @@
-| `RetentionProbe` | `source_key`, dataset, probe instants, the earliest and latest gas days served, hashes of the empty responses that bound the floor, verdict {`fixed_floor`, `rolling{window}`, `unknown`}, previous probe ref | One per pipeline × dataset; re-run monthly. The depth and the collector's start date are recorded as FACTs (MOR C093) |
+| `RetentionProbe` | source key, dataset, probe instants, positively served intervals, classified holes and pagination, earliest/latest served observations, floor hypothesis and confidence, raw receipt refs, previous probe | One per pipeline × dataset, versioned after approved runs |
@@ -12819,4 +12819,3 @@
-**Posture.** The archive-only collector starts in week one after the owner approves `OPEN-EBB-HARVEST`. Until then
-the D-12 default holds: no bulk collection, only a bounded forward probe per dataset (current postings, a few
-requests in §47.4's budget; ASSEMBLY_NOTES, P6 and P8 lead notes, OPEN-DLV-8). M0–M2 acceptance never depends on
-the archive (D-12, D-13). Posted terms, access and rate limits apply; an operator with unresolved terms stays out.
+**Posture [DESIGN].** Start archive requests, including live retention and forward probes, only within the
+approved D-13 collection scope. Under D-12's default plan and replay from existing receipts. The separately
+obtainable D-11 §284.13(c) customer snapshot follows its own terms. M0–M2 acceptance is independent of the archive.
@@ -12832,5 +12831,8 @@
-1. **Probe** each pipeline × dataset: bisect the earliest served gas day (about 16 requests, as in §46.4) into a
-   `RetentionProbe`. The depth and the collector's start date are FACTs; monthly re-probes detect `rolling{window}`.
-2. **Backfill** served history: Alliance and Viking (SYS-GAS-1/-2) by their probes, then GTN from 2015-06-01 (WP-06).
-3. **Forward-harvest**, putting first what rolls off: notices, intraday cycles, gas quality, imbalances, 90-day
-   transactional reports, and any dataset whose probe shows short retention.
+1. **Probe** approved datasets for positively served days, sampled holes, pagination, date/cycle coverage and
+   relaunch boundaries. Use bisection as a locator when observations support monotonicity. Report first observed
+   served day, unsupported intervals and the confidence in any retention floor separately.
+2. **Backfill** verified windows with checkpointed page/coverage receipts, prioritizing the earliest proven
+   expiry and the named system order where expiry is equal. Reserve a forward budget for short-lived vintages
+   from the first approved collection day. Reconcile gas-day/cycle/location identities idempotently.
+3. **Forward-harvest** within the approved cap, recording absent, unattempted, empty-supported and expired windows
+   separately. A failed or incomplete response does not close an expected window.
@@ -12866,1 +12868,1 @@
-| `ebb.archive` | Alliance US, Viking, GTN, NBPL postings (§47.8) | Under the default, one bounded forward probe per dataset; on approval, retention probes, then backfill, then 5 cycle polls a day; notices hourly | Bounded forward probes from M0 (terms read); bulk collection **week 1 after approval** | None before M3; GATE-GYM-PARITY-01 (M3); Alliance quality for GERG-2008 (M4) | `OPEN-EBB-HARVEST`; purchases OPEN-DATA-10 |
+| `ebb.archive` | Alliance US, Viking, GTN, NBPL postings (§47.8) | Off under the default. After approval, evidence-bounded probes and backfill with a reserved budget for expiring forward vintages | Week 1 after approval within scope | None before M3; GATE-GYM-PARITY-01 (M3); Alliance quality for GERG-2008 (M4) | `OPEN-EBB-HARVEST`; purchases OPEN-DATA-10 |
@@ -12947,1 +12949,1 @@
-| KA-DATA-10 | Retention probe on a pinned replay: the bisection over GTN's recorded responses returns 2015-06-01 as the first served gas day; a live re-probe records the same floor or a moved one | Exact on replay; live result recorded as a FACT | M0 (replay); first live probe after `OPEN-EBB-HARVEST` |
+| KA-DATA-10 | GTN pinned probe plus a nonmonotone hole and a silently truncated response | Exact observed days; report uncertainty about unserved gaps and incomplete pages. Record only supported live observations as FACT | M0 replay; live probe only after approval |
```


---

<!-- from R1-cod3.md -->
## R1-cod3-25 — Count independent forecast evidence at the release level

**Sections** §§50.8–50.9. **Confidence** high. **Category** correctness.

The lag-one formula assumes a particular dependence shape. In a synthetic series where weeks 1 and 53 have the same residual but adjacent weeks are independent, lag-one correlation can vanish while information still repeats. Multi-day overlapping targets and shared publication batches across points also create dependence beyond lag one. Preserve D-26's threshold but require dependence-aware counting for the specific forecast comparison, with the method frozen before outcomes open.

```diff
@@ -13420,2 +13420,5 @@
-Daily resolutions are autocorrelated, so a family counts n_eff = n · (1 − ρ₁) / (1 + ρ₁) independent resolutions
-(ρ₁ the lag-1 autocorrelation of errors) [DESIGN]; n_eff < 35 per year stays descriptive (B2 T7; D-26) [TARGET].
+**[DESIGN]** Record eligible raw counts, target overlap, shared releases and known shared shocks by question family.
+Preregister independence blocks or a validated dependence model for the paired skill differences, including
+cross-point and overlap dependence. Use the lag-one formula only as a sensitivity diagnostic. Families lacking
+evidence for at least 35 independent eligible resolutions per year stay descriptive [TARGET, D-26]. Exercise a
+fixture with zero lag-one dependence and dependence at a longer lag.
```


---

<!-- from R1-cod3.md -->
## R1-cod3-28 — Add Canadian project conditions to the dated diligence lane

**Sections** §§27.5, 27.9, 46.11. **Confidence** high. **Category** feature.

The Canada catalog has throughput, tolls, incidents and general REGDOCS, but no structured route from a condition to its controlling instrument or reported status. CER publishes that data and identifies the original instrument as authoritative. A small comparison on one in-scope project tests the permit-chain representation and improves diligence without extrapolating PHMSA findings to Canadian operators. [CER Compliance with conditions](https://cer-rec.gc.ca/en/safety-environment/compliance-enforcement/compliance-with-conditions/)

```diff
@@ -8912,1 +8912,3 @@
-**The diligence twin** [DESIGN, B5 §8.5 M4] is an outside-in twin of the target from public data only. Its gap list
+**The diligence twin** [DESIGN, B5 §8.5 M4] is an outside-in twin of the target from public data only. For an
+in-scope Canadian case, freeze a CER condition table and tie its status and scope to the instrument in REGDOCS.
+Report any conflict or missing authority before valuing the related approval. Its gap list
@@ -12630,1 +12632,2 @@
-| REGDOCS | CER | apps.cer-rec.gc.ca/REGDOCS | Filings; stable `/Item/View/{id}` URLs; no API | Document | Days | PDF | L1 for CER-authored; filer content per filing | manual | §27, §28 | V-P (200) |
+| REGDOCS | CER | apps.cer-rec.gc.ca/REGDOCS | Filings; stable `/Item/View/{id}` URLs; no API | Document | Days | PDF | L1 for CER-authored; filer content per filing | manual | §27, §28 | V-P (200) |
+| Project condition status | CER | cer-rec.gc.ca/en/safety-environment/compliance-enforcement/compliance-with-conditions/ | Condition text and issuer status, joined by instrument number to REGDOCS. Original document controls divergences [FACT, CER conditions page, read 2026-11-28] | Instrument × condition | Daily per CER | CSV | Verify dataset grant under §47.5 | bulk after source qualification | §27.5/.9 diligence and §28 calendar comparison | V-P (documentation); first CSV fixture pending |
```


---

<!-- from R1-cod3.md -->
## R1-cod3-29 — Admit tariff artifacts using document-level designation

**Sections** §§46.3, 47.3, 47.9. **Confidence** high. **Category** robustness.

The eTariff row simultaneously treats the whole source as L0 and mentions a CEII banner. The agency directs the public to this viewer, and the viewer guide describes its status display as best efforts. Distinguish the public page, the exact tariff document, and the Commission order that establishes the operative record. Retain only artifacts with a verified eligible document status. This avoids refusing every tariff or admitting a restricted attachment on the strength of its host. [FERC public tariff viewer](https://www.ferc.gov/view-individual-tariffs), [FERC eTariff Viewer Guide, pp. 3–5](https://www.ferc.gov/sites/default/files/2025-08/eTariff%20Viewer%20Guide.pdf)

```diff
@@ -12445,1 +12445,1 @@
-| eTariff | FERC | etariff.ferc.gov/TariffList.aspx | Full tariff per pipeline: rate schedules, statements of rates, fuel and L&U retention, GT&C (cycles, OFOs, penalties, curtailment priority, gas quality), non-conforming agreements | Tariff record | Per filing | XML wrapping RTF/text; PDF | L0; every page carries a "CUI//CEII" banner (R6 §3.2) | bulk per tariff | §16, §17, §19 | V-P (200) |
+| eTariff | FERC | etariff.ferc.gov/TariffList.aspx | Public tariff viewer and record status as a discovery source [FACT, FERC Viewer Guide, July 2025]. Bind the filed record to the applicable order and effective interval | Tariff record × version | Per filing | XML wrapping RTF/text; PDF | Record-level rights and designation review. A marked or ambiguous attachment stays out pending official public-copy evidence | Per tariff under recorded terms | §16, §17, §19 | V-P (public viewer); qualify each retained object |
```

