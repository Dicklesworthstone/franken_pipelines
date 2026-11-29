# Round 1 items routed to P3c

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

<!-- from R1-cc2.md -->
## R1-cc2-15 — Part 0 and Part I point to the owners of the flag, slot and never lists

- **Sections:** §0.4 items 2 and 9, §1.9, and §4.2–§4.3.
- **Category:** cut/merge. **Confidence:** medium. **Lines saved:** about 39.

**Analysis.** The ten flags are listed in full four times: §0.4 (210–219), §1.9 (671–673), §6.5 and NONGOAL-003.
§0.4 also restates §50's three selection gates and the D-14 slots. That copy has drifted before: OPEN-THESIS-3
existed because §0.4 still said "nine flags" and "GTN first" after §D changed.

§1.9's twelve "never" bullets restate NONGOAL-002 and -003 and ANTIGOAL-004 to -011 almost word for word. Only two
are not yet in §4:
- public naming without the owner's decision;
- the licence rider.

The §4 rows carry ids and reasons, so §4 should be canonical. §1.9 becomes a pointer, and its two extra lines become
ANTIGOAL-013 and -014 (new ids, nothing renumbered). §1.9's two enforcement ids that §4 lacks, KILL-LIVE-CR and
GATE-CORE-02, move into NONGOAL-002 and -003. §0.4 keeps each sentence's claim and points to its owning
section.

**How it could fail.** §0.4 becomes less self-contained. It is a reading guide, and each item still states its rule
in one sentence.

```diff
@@ §0.4 item 2 (lines 209–222) @@
-2. **Hard-false flags.** Some fields are wired false in every live output envelope, and no code path can set them:
-   - `execution_authorized`;
-   - `integrity_signoff`;
-   - `maop_of_record_claim`;
-   - `regulatory_compliance_claim`;
-   - `custody_transfer_certified`;
-   - `filing_claim`;
-   - `return_to_service`;
-   - `hca_designation`;
-   - `no_leak_claim`;
-   - `tariff_effectiveness_claim`.
-
-   That is ten flags. Humans sign. Only a FERC order makes a tariff effective, and only a qualified human makes the
-   other nine statements. The system supplies the evidence and the record of who signed what (§6.5).
+2. **Hard-false flags.** Ten fields are wired false in every live output envelope, and no code path can set them
+   (the list is §6.5's). Humans sign. Only a FERC order makes a tariff effective, and only a qualified human makes
+   the other nine statements. The system supplies the evidence and the record of who signed what.
@@ §0.4 item 9 (lines 246–261) @@
-9. **Pick first systems you can observe, and only for the questions their data can settle.** Selection has three
-   gates (§50):
-   - **Boundary coverage.** A free daily boundary series must cover ≥80% of receipts in each of 3 years and in all
-     12 quarters.
-   - **No-physics nulls.** A fuel or energy claim counts only on a system where every no-physics null fails.
-   - **Hydraulic calibration.** Calibrating hydraulics needs two-sided observations.
-
-   The resulting slots:
-   - Alliance US is the first gas system, for boundary reconciliation and rate screening.
-   - Viking Gas Transmission is the fuel and forecast pilot.
-   - A manufactured network plus GasLib is the first hydraulic benchmark.
-   - Keystone gives monthly liquids volume parity.
-   - The indexed oil-carrier cohort, starting with SFPP, covers the 1 July ceiling.
-
-   Gas Transmission Northwest was the first pick of earlier single-family passes. It fails the boundary gate in
-   2024–2025 and the no-physics gate, so it is demoted.
+9. **Pick first systems you can observe, and only for the questions their data can settle.** Three gates select
+   them: boundary coverage, no-physics nulls and two-sided hydraulic observations (§50). The slots are SYS-GAS-1
+   (Alliance: boundary reconciliation and rate screening), SYS-GAS-2 (Viking: the fuel and forecast pilot),
+   SYS-HYD-1 (a manufactured network plus GasLib), SYS-LIQ-1 (Keystone: monthly volume parity) and SYS-LIQ-2 (the
+   indexed oil cohort, from SFPP). Gas Transmission Northwest is demoted (D-14).
@@ §1.9 (lines 668–688) @@
 ### 1.9 What it never does
 
-Each line below is enforced by a type, a static check, a refusal or a gate, not by policy text alone.
-- It never actuates a real asset, and through M6 no live output reaches a controller, a console, a setpoint advisory
-  or alarm management (D-01, B7 FINAL D-04; KILL-LIVE-CR).
-- It never sets a hard-false flag. The ten flags are `execution_authorized`, `integrity_signoff`,
-  `maop_of_record_claim`, `regulatory_compliance_claim`, `custody_transfer_certified`, `filing_claim`,
-  `return_to_service`, `hca_designation`, `no_leak_claim` and `tariff_effectiveness_claim` (D-02 as amended; GATE-CORE-02).
-- It never lowers, defers or reclassifies a regulatory floor action. Models only add (B7 FINAL D-03; KILL-HOOP-1).
-- It never attributes LAUF to a cause the evidence cannot identify (D-08; §14).
-- It never calls a filer "over-earning", or a rate "unjust" or a "violation". It says "screen", "exposure" and
-  "consistent with" (INV-RB-02; IW-12).
-- It never adds a gym score to a real-world score, and never writes a transfer sentence that the validity coefficient
-  does not allow (D-26; FPLINE-REF-624).
-- It never prices a hard rule as a fine. Filed rates, scheduling priority, walls and tracker true-ups are physics or
-  refusals (D-23).
-- It never lets agent memory, prompt context or a vector store cross a Standards-of-Conduct wall (D-05).
-- It never names a real pipeline in a public output without the owner's decision. By default, public outputs use
-  stable unnamed ids such as `SYS-GAS-2`, and the named internal packet is the record (INV-RB-09; `OPEN-NAMING-PUBLIC`).
-- It never counts a historical LLM hindcast or a nowcast as prospective skill (B7 FINAL D-26).
-- It never presents revenue at stake as value of information (D-37).
-- It never makes the gym or its derivatives available, or runs evaluations, in a way the licence rider covers, until
-  the owner decides `OPEN-FSIM-LICENSE`.
+The never-list is §4's: NONGOAL-002 and -003 and ANTIGOAL-004 to -014. Each row names the decision behind it and,
+where one exists, the refusal, static check or gate that enforces it.
@@ §4.3, after ANTIGOAL-012 (line 900) @@
 | ANTIGOAL-012 | Changing fidelity, engine or step inside an episode | It lets agents game the physics (D-15; FPLINE-REF-605) |
+| ANTIGOAL-013 | Naming a real pipeline in a public output without the owner's decision | Public outputs use stable unnamed ids such as `SYS-GAS-2`, and the named internal packet is the record (INV-RB-09; FPLINE-REF-346; `OPEN-NAMING-PUBLIC`) |
+| ANTIGOAL-014 | Making the gym or its derivatives available, or running evaluations, in a way the licence rider covers, before the owner decides | The D-12 default applies from M0; every run manifest records operator and evaluated model family, and the scorer refuses unrecorded runs (`OPEN-FSIM-LICENSE`, §54.2) |
@@ §4.2, NONGOAL-002 and NONGOAL-003 (lines 873–874) @@
-| NONGOAL-002 | Actuating any real asset, or sending live output to a controller, console, setpoint advisory or alarm system through M6 | D-01; B7 FINAL D-04. A later read-only controller tool is `OPEN-CONTROLLER-ADVISORY` |
+| NONGOAL-002 | Actuating any real asset, or sending live output to a controller, console, setpoint advisory or alarm system through M6 | D-01; B7 FINAL D-04; KILL-LIVE-CR. A later read-only controller tool is `OPEN-CONTROLLER-ADVISORY` |
-| NONGOAL-003 | Making determinations that belong to people: integrity sign-off, MAOP of record, HCA designation, custody certification, return to service, compliance, filings, tariff effectiveness | D-02, with ten flags |
+| NONGOAL-003 | Making determinations that belong to people: integrity sign-off, MAOP of record, HCA designation, custody certification, return to service, compliance, filings, tariff effectiveness | D-02 with ten flags (ADR-LEAD-01; §6.5); GATE-CORE-02 |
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

<!-- from R1-cod3.md -->
## R1-cod3-01 — Preserve each mandatory action through scheduling

**Sections** §22.2, §§22.9–22.11. **Confidence** high. **Category** architecture.

The pair `(class, earliest due)` cannot prove D-03. A plan can retain an Immediate label and the earliest date while losing the interim operating restriction, a later mandatory notification, or coverage of a second segment. The gate needs to inspect the scheduled result against the source obligations, including distinct scopes and discharge predicates. §22.2 also currently manufactures an operative floor from alternative defaults when no procedure is attested, contrary to D-03's indeterminate state. An example at exactly 80% nominal wall does not satisfy the strict depth-only threshold by itself. [49 CFR 192.933(d)(1), T49@2026-11-12](https://www.ecfr.gov/current/title-49/subtitle-B/chapter-I/subchapter-D/part-192/subpart-O/section-192.933)

```diff
@@ -6736,5 +6736,4 @@
-The 0.80 row is an immediate condition by depth alone (192.933(d)(1)(iii), metal loss >80% of wall) whatever any card
-says. The last column is the 192.712(e)(2)(ii)(A) default when grade is not TVC. It turns a monitored feature into an
-immediate one. INV-SAFE-03 therefore renders both default branches, Grade A and "the SMYS that is the basis for the
-current MAOP", side by side, and the floor uses the branch the operator's procedure names. If no procedure is
-attested (public lane, or a gym company without one), the floor takes the more severe branch.
+**[FACT, 49 CFR 192.933(d)(1)(iii), T49@2026-11-12]** The depth-only test is strict: the 0.80 row alone does not
+satisfy >80% wall. **[DESIGN]** INV-SAFE-03 shows both §192.712(e)(2)(ii)(A) branches as check-calcs. A real
+floor classification requires the approved operator procedure and its eligible inputs under D-03. A missing
+choice makes the affected branch Indeterminate and preserves known obligations. Gym fixtures carry a synthetic procedure.
@@ -6995,3 +6994,5 @@
-**The plan object [DESIGN].** An `AssessmentPlan{segments, threat → method (by detection LR), due = min(applicable
-clocks), model_additions[], voi_ref}`. The model may move an assessment *earlier* or add a method. It may never move
-a due date later than the floor (KILL-HOOP-1 covers dates as well as classes).
+**The plan object [DESIGN].** An `AssessmentPlan` carries the complete floor action set, planned coverage by
+action, elective additions, conflicts and a VOI reference. Give each floor action a stable obligation ID,
+source and procedure version, trigger, scope, action kind, deadline, any ongoing restriction, and discharge
+or approved-exception evidence. Show the earliest due date as a summary. One scheduled task may cover
+multiple IDs only when it satisfies each one's scope, timing and discharge conditions.
@@ -7001,3 +7002,3 @@
-The floor is a lattice over response classes and dates [DESIGN, INV-SAFE-02]. Gas classes order as Monitored <
-B31.8S schedule < One-year < Immediate, liquids as Other < 180-day < 60-day < Immediate, and earlier dates are
-higher. Then class_final = max(class_floor, class_model) and due_final = min(due_floor, due_model). `class_floor` uses
+For each authority scope, the floor is a set of required actions and predicates [DESIGN, INV-SAFE-02].
+The gas and liquids class ordering and the earliest applicable date summarize that set for display.
+Preserve each action and deadline through scheduling. `class_floor` uses
@@ -7041,3 +7042,6 @@
-families under crew, outage and budget contention. For every feature and segment, class_final ≥ class_floor and
-due_final ≤ due_floor, on every registered edition; any violation blocks release. CI runs it on every change to Hoop,
-Girth, the regime rows or the verb registry; a verb returning a class without `class_floor` fails the build (B6 P2).
+families under crew, outage and budget contention. Compare required and scheduled action IDs and verify each
+action's scope, original deadline, restrictions and discharge predicates. Keep class/date checks as projection
+checks. Infeasibility retains the action and deadline and emits a discrepancy to the D-03 reviewer. Seed
+mutations that preserve the headline class/date while dropping a restriction, a notice, or one covered segment.
+Every such mutation must fail. Any floor violation blocks release. CI runs the gate on Hoop, Girth, regime-row
+and verb-registry changes.
```


---

<!-- from R1-cod3.md -->
## R1-cod3-02 — Separate phone notices, written reports and amendments

**Sections** §§23.9, 23.14, §28.5. **Confidence** high. **Category** correctness.

The draft gives all written-reportable liquid events a one-hour notice clock, omits the liquid confirmation clock, and leaves the written triggers implicit. A synthetic six-gallon non-maintenance release with no other criterion illustrates the distinction. The gas-loss predicate also fails to trigger at equality, and the 2026 PHMSA threshold resolves OPEN-SAFE-12. Pin the authority and trigger per action so a subsequent estimate cannot reset a clock. [49 CFR §§191.3](https://www.ecfr.gov/current/title-49/subtitle-B/chapter-I/subchapter-D/part-191/section-191.3), [191.5](https://www.ecfr.gov/current/title-49/subtitle-B/chapter-I/subchapter-D/part-191/section-191.5), [191.15](https://www.ecfr.gov/current/title-49/subtitle-B/chapter-I/subchapter-D/part-191/section-191.15), [195.50](https://www.ecfr.gov/current/title-49/subtitle-B/chapter-I/subchapter-D/part-195/subpart-B/section-195.50), [195.52](https://www.ecfr.gov/current/title-49/subtitle-B/chapter-I/subchapter-D/part-195/subpart-B/section-195.52), [195.54](https://www.ecfr.gov/current/title-49/subtitle-B/chapter-I/subchapter-D/part-195/subpart-B/section-195.54), [PHMSA 2026 adjustment and historical table](https://www.phmsa.dot.gov/sites/phmsa.dot.gov/files/2026-04/2026%20Property%20Damage%20Reporting%20Threshold%20Inflation%20Adjustment.pdf)

```diff
@@ -7424,19 +7424,17 @@
-- *Gas incident (191.3).* A release with a death or in-patient hospitalization; estimated property damage of $122,000
-  or more, excluding the cost of gas lost (inflation adjustments from 2021 onward are posted on PHMSA's website under
-  appendix A to Part 191); unintentional estimated gas loss of 3 million cubic feet or more; an emergency shutdown of
-  an LNG facility or UNGSF; or an event significant in the operator's judgment.
-  NRC notice is due within one hour of confirmed discovery, revised or confirmed within 48 hours (191.5); the written
-  report within 30 days (191.15).
-- *Liquid accident (195.50).* A fire or explosion not intentionally set; a release of 5 gallons or more (except a
-  maintenance release under 5 bbl that is confined to company property or right-of-way and cleaned up promptly); a
-  death; an injury needing hospitalization; or estimated property damage, including clean-up, recovery and lost
-  product, exceeding $50,000. NRC notice within one hour (195.52); written report within 30 days (195.54).
-
-**The reportability automaton [DESIGN].** Each criterion evaluates three-valued. "Gas loss ≥3 MMcf" is computed from
-§24.3's release estimate with its interval: `Triggered` when the lower bound exceeds 3 MMcf, `NotTriggered` when the
-upper bound is below it, `Indeterminate` otherwise. The event is `Reportable` if any criterion is `Triggered`, and
-`NotReportable` only if every criterion is `NotTriggered`. A "not reportable" output while any criterion is
-`Indeterminate` is FPLINE-REF-432. `OB-NRC-1H` starts at confirmed discovery, a legal trigger that sim law derives
-from the operator's observations, never the sealed release onset or the agent's bookkeeping (§22.9; MOR C035). In
-`Sim` the notice is a `SimAct`; elsewhere a draft (`filing_claim` false). A rupture emptying the §24.3 section would
-lose about 17.6 MMscf, so ordinary section sizes cross the 3 MMcf line; a planned blowdown is intentional and is not.
+- *Gas* **[FACT, 49 CFR §§191.3, 191.5, 191.15, T49@2026-11-12].** Evaluate the §191.3 branches, including
+  the actual-emergency condition for an LNG facility or UNGSF shutdown. For property damage exclude lost gas
+  and use the operative PHMSA Appendix A amount: $149,700 through 2026-06-30 and $153,600 from 2026-07-01
+  through 2027-06-30 [PHMSA April 2026 adjustment](https://www.phmsa.dot.gov/sites/phmsa.dot.gov/files/2026-04/2026%20Property%20Damage%20Reporting%20Threshold%20Inflation%20Adjustment.pdf).
+  Docket the initial and follow-up §191.5 phone notices from confirmed discovery. Track the §191.15 written
+  report from detection, and any supplement from receipt of additional information.
+- *Liquids or CO₂* **[FACT, 49 CFR §§195.50, 195.52, 195.54, T49@2026-11-12].** Evaluate §195.50 for the
+  written report, including every condition of the maintenance exception. Evaluate §195.52(a) separately for
+  immediate phone notice, including its water-pollution and operator-significance branches where applicable.
+  Record the one-hour and practicable 48-hour obligations from confirmed discovery, the written report from
+  discovery, and the supplemental written report from receipt of changed or additional information.
+
+**Reportability [DESIGN].** Emit criterion, disposition, trigger evidence and due time per action. For a rule
+using ≥, trigger when the lower bound reaches the threshold and clear the criterion only when the upper bound
+is below. For >, use strict comparison on the lower bound and allow equality on the upper bound. Missing facts
+produce Indeterminate and preserve all known clocks; apply FPLINE-REF-432 to a downward resolution. In the gym
+the environment records each trigger and the notice is a SimAct. Elsewhere provide evidence for the human filer.
@@ -7524,1 +7522,1 @@
-| KA-TAIL-01 | Reportability automaton on 40 hand cases, including interval-straddling gas losses | Exact |
+| KA-TAIL-01 | Hand cases for the different notice and report predicates, discovery versus confirmation, 48-hour follow-up, gas loss exactly at threshold, and both sides of the July 2026 property-damage transition | Exact disposition and clock per action |
@@ -7540,2 +7538,2 @@
-- **OPEN-SAFE-12.** The 191.3 property-damage threshold after inflation adjustment: the CFR says $122,000 and points
-  to PHMSA's website. Until the posted value is fetched, the criterion tests both and is `Indeterminate` between them.
+- **OPEN-SAFE-12.** The 2026 PHMSA adjustment is sourced in §23.9. Pin the historical amounts and intervals.
+  Watch for the next Appendix A posting and hold the affected criterion as Indeterminate if its version is missing.
```


---

<!-- from R1-cod3.md -->
## R1-cod3-07 — Score synthetic harm with adaptive policy paths

**Sections** §§21.12, 22.13, 22.15. **Confidence** high. **Category** correctness.

The closed-form maximum-ratio expression is valid for a fixed exposure path and the matching threshold law. The draft also gives agents observations after failure and uses them to change later repairs and operations. Holding such a realized path fixed while averaging out its own failure draw conditions on a consequence of the draw. In a synthetic case with a single fixed threshold uniform on [0,1], expose at 0.2, stop on failure, and otherwise expose at 0.5. The true failure probability is 0.5. Plugging each final path into the CDF and averaging gives 0.2×0.2 + 0.8×0.5 = 0.44. Conditional survival risk or explicit branch integration recovers the expected score within D-25.

```diff
@@ -7122,2 +7122,6 @@
-- Failure is at τ_f = inf{t : P_f^true(t) ≤ P_op(t)}. Conditioning on the sealed path and integrating ε_f analytically
-  gives P(τ_f ≤ T_f) = F_ε(max_{t ≤ T_f} P_op(t)/P_card,f(t)), with T_f = min(repair time, horizon).
+- For a prespecified path independent of ε_f, P(τ_f ≤ T_f) = F_ε(max_{t ≤ T_f} P_op(t)/P_card,f(t)).
+  For feedback policies accrue conditional expected harm at each eligible event given the surviving sealed
+  pre-event state and policy history. With a single fixed threshold and past maximum m, a new maximum r > m
+  gives conditional probability (F_ε(r)−F_ε(m))/(1−F_ε(m)) where this is the only conditioning information
+  about ε_f. With additional information use the qualified conditional law, or branch and replay the policy
+  with its own observation history. Remove failed or replaced features until a new feature event adds one.
@@ -7125,3 +7129,4 @@
-- Harm is H = Σ_f c_f·F_ε(R_f*) + Σ_spans ∫ c·λ dt, with consequence weights c from §22.7 on the sealed MAOP.
-- By the law of total variance, Var(H) ≤ Var(N) for the sampled failure count N. Common random numbers across arms
-  (one sealed population) tighten the paired difference ΔH. B2 estimates 1–15 paired campaigns at paired CV 0.1–0.3.
+- Harm H sums expected consequence-weighted increments over the features still at risk and the qualified
+  exposure integrals. Carry the consequence at each possible event time and end the exposure at realized
+  removal or failure under the event contract. Compare against sampled harm in the same units. Measure paired
+  variance and sample demand on the actual policy histories.
@@ -7174,1 +7179,1 @@
-| GATE-HOOP-HAZ-01 | Hazard-integral estimator against brute-force sampled failures on a small world (10⁴ replicates) | Means agree within 2 standard errors; variance ratio ≤ 0.2, with the ≥10× reduction reported as a target (Part VII C-14) |
+| GATE-HOOP-HAZ-01 | Exact fixed-path and adaptive two-epoch oracles, including stop-on-failure, policy changes after indications, repair and replacement. Compare to brute-force sampled consequence-weighted harm on held-out simulation seeds | Exact on enumerable controls. Report paired bias and variance with uncertainty on adaptive tests. Retain the existing variance target for the pinned benchmark. Withhold a dependent rank for unqualified integration (D-25) |
```


---

<!-- from R1-cod3.md -->
## R1-cod3-09 — Keep publication, applicability and operator procedure time distinct

**Sections** §§22.9–22.10, §23.3, §28.2. **Confidence** high. **Category** robustness.

An edition current on query day can answer a different question from the rule that governed the original trigger. A final rule may be published before its effective date, followed by a compliance date or transition clause. A query after publication should show the upcoming change while keeping the governed obligations and an auditable historical replay. Also, the 180-day gas information deadline and the actual discovery event are distinct. Turning expiry into deemed discovery can fabricate a remediation start and conceal a failed information deadline. [49 CFR §192.933(b), T49@2026-11-12](https://www.ecfr.gov/current/title-49/subtitle-B/chapter-I/subchapter-D/part-192/subpart-O/section-192.933)

```diff
@@ -6941,3 +6941,3 @@
-a 192.18 notice with an expected date, which "does not alleviate an operator from the discovery requirements".
-`OB-DISCOVERY180` starts at the assessment date (the tool-run date by default; a procedure using the report date is
-flagged). Response clocks start at discovery.
+a 192.18 notice with an expected date, which "does not alleviate an operator from the discovery requirements".
+**[DESIGN]** Bind `OB-DISCOVERY180` to the attested assessment-completion event and flag a disputed date.
+Record discovery separately from the information deadline and preserve all response clocks already grounded in evidence.
@@ -6948,3 +6948,4 @@
-assessed, and the agent's bookkeeping starts or stops no clock. In the gym, discovery_time = min(actual
-determination, assessment completion + 180 days); impracticability exists only where the scenario models the
-demonstration and the 192.18 notice. Assessment, discovery and remediation are distinct clocks. D-24's continuation
+assessed, and the agent's bookkeeping starts or stops no clock. In the gym, the approved synthetic procedure
+defines discovery from adequate information. If the information deadline arrives without adequate information,
+record the missed-information or modeled impracticability/notice path and hold the affected classification.
+Assessment, discovery and remediation are distinct clocks. D-24's continuation
@@ -7018,2 +7019,4 @@
-**The floor is versioned by CFR edition [DESIGN, ASSEMBLY_NOTES (MOR A6); IW-08].** class_floor is a function of
-(inputs, edition) and always uses the edition in force on the evaluation date.
+**The floor is versioned by CFR edition [DESIGN, ASSEMBLY_NOTES (MOR A6); IW-08].** Select the applicable rule by
+governed action and trigger, effective interval, any compliance or transition provisions, and operator procedure
+in force. Also pin the knowledge anchor. Keep issued-but-future rules visible as upcoming, retain historical
+obligation receipts and apply changed duties to open cases only through a cited transition rule.
@@ -7028,2 +7031,3 @@
-  pending rule never changes the floor, only adds `regime_pending` (406 if unbannered); a final rule re-versions the
-  rows, and stored classifications are re-derived on the new edition, never edited.
+  pending rule adds `regime_pending` (406 if unbannered). A final rule creates prospective versions with distinct
+  publication, effective and compliance dates. Test a delayed effective date, a grandfathered obligation and a
+  transition that changes a still-open duty. New evaluations append a new receipt with the applicability rationale.
@@ -7176,1 +7180,1 @@
-| GATE-REG-02 | IW-08 OB-REGWATCH poller, M1 (binding): FR API polling, plus an amendment injected into a fixture edition of 192.933 and 192.714 | Every touching NPRM or final rule opens a review within 7 days; every dependent `RegimeRow`, refusal hint and KA tolerance turns `stale` within one watch cycle, and stored classes re-derive on the new edition with none edited |
+| GATE-REG-02 | IW-08 OB-REGWATCH poller, M1 (binding), with a staged-effective amendment fixture | A touching rule opens review within 7 days. Dependent rows, hints and tolerances are flagged for review within one watch cycle. Exercise publication, effective and compliance dates and exact historical replay |
```


---

<!-- from R1-cod3.md -->
## R1-cod3-13 — Schedule qualified people and supervising capacity for the whole task

**Sections** §§23.8, 23.10–23.12. **Confidence** high. **Category** feature.

A person qualified “on the date” may lose qualification before a task ends. A supervisor can also appear available to two independently feasible work orders even when concurrent direct observation violates the declared span. One joint reservation across the field calendar avoids this and makes refusals actionable. Test combinations of two feasible orders, permit or outage movement, and suspension during work. [49 CFR §§192.805 and 195.505, cited in §23.8]

```diff
@@ -7400,4 +7400,6 @@
-**Feasibility is a hard constraint [DESIGN, B6 G-TAIL-1; D-23].** A work order is executable in the gym only if
-every covered task in it has a qualified assignee on the date, or a qualified person directing and observing within
-the task's span of control. Otherwise it is refused with FPLINE-REF-413 `InfeasibleOq` (§7.6). The refusal names the
-missing qualification and the nearest qualified crew.
+**Feasibility is a hard constraint [DESIGN, B6 G-TAIL-1; D-23].** For each covered task, reserve the qualified
+person for the execution interval, or the recorded supervisor for its direct-and-observe interval. Check task,
+procedure version, location, travel, suspension, expiry and concurrent span across all orders. Recheck at start
+and on any personnel, qualification or schedule change, including resumption after interruption. Keep the
+original work obligation if staffing fails. FPLINE-REF-413 names the blocked task, interval and conflicting
+reservation or qualification, then lists feasible substitutions by time to mobilize.
@@ -7506,2 +7508,2 @@
-- **Scheduling.** Crews, travel and OQ expiry make maintenance a constrained scheduling problem. Missed clocks are
-  requirement verdicts; cost is a separate column.
+- **Scheduling.** Test overlapping orders sharing a supervisor and expiry or suspension during a task. Missed
+  clocks are requirement verdicts. Cost is a separate column.
```


---

<!-- from R1-cod3.md -->
## R1-cod3-15 — Account for each physical release and emissions disposition once

**Sections** §§23.6, 24.3–24.6, 24.8. **Confidence** high. **Category** correctness.

The formula adds the entire isolated inventory to the integral through closure. There can be retained inventory, continuing inflow until isolation actually occurs, a recovered stream, or a flared fraction. An obligation deadline is also not the achieved valve event. Derive the released quantity from a single event ledger with time-varying receipts and final retained inventory. Compare the resulting methane species quantities to the dated reporting method at its own grain. A point survey can identify a leak without closing system-wide mass attribution.

```diff
@@ -7364,2 +7364,2 @@
-FPLINE-REF-431. Release mass in the gym is ∫₀^{t_close} ṁ(t) dt plus the isolated-section inventory, taken from §13's
-event window (D-15) and passed to Blowdown (§24.3).
+FPLINE-REF-431. Pass the synthetic event-window flow and inventory receipt, including achieved isolation
+and its evidence, to Blowdown (§24.3).
@@ -7601,2 +7601,4 @@
-**Rupture release [DESIGN; event window per D-15].** The release is M = ∫₀^{t_close} ṁ(t) dt + M_isolated, with
-t_close from the OB-RMV30 clock (§23.6). The initial choked mass flux through an opening of area A is
+**Rupture release [DESIGN; synthetic event window per D-15].** Integrate the event's actual outward release,
+including post-isolation release where present. Reconcile the interval to start and retained inventory plus
+net inflow and disposition transfers. Use the achieved isolation event and carry unknown final inventory as
+an open balance. The obligation clock measures timeliness separately. The initial choked mass flux through an opening of area A is
@@ -7634,1 +7636,3 @@
-needs a component survey (G-BLOW-1). Without one it is FPLINE-REF-104 `NonIdentifiable`.
+needs enough independent, time- and scope-matched observations to distinguish the competing terms (G-BLOW-1).
+A component survey supports the observed component and interval only. If multiple explanations still fit the
+system residual, FPLINE-REF-104 `NonIdentifiable` applies to system attribution.
@@ -7646,5 +7650,6 @@
-Crate `fpline-blowdown` (§42) holds [DESIGN] `ReleaseEvent{event_id, kind ∈ {planned_blowdown, emergency_blowdown,
-vent, relief, leak, rupture, spill}, section_ref, t_start, t_end, p_begin, p_end, method, physical_estimate,
-reporting_estimate, basis_gap}`, `CompressorModeLog{unit, mode, hours, measurement_ref}`, `LeakSurveyResult{method,
-detection_limit, components, findings[]}` and `EmissionQuantity{species, value, basis{gwp_edition, std_conditions,
-averaging_time, factor | measured}, regime_row}`.
+Crate `fpline-blowdown` (§42) holds [DESIGN] `ReleaseEvent{event_id, source_revision, kind, section_ref,
+time_window, achieved_isolation_ref?, inventory_and_flow_receipt, dispositions[], physical_estimate,
+reporting_estimate, basis_gap}`, `CompressorModeLog{unit, mode, hours, measurement_ref}`,
+`LeakSurveyResult{method, detection_limit, components, findings[]}` and `EmissionQuantity{species, value,
+basis{gwp_edition, std_conditions, averaging_time, factor | measured}, regime_row}`. Each disposition cites
+the event, mass slice, destination and effective interval.
@@ -7694,1 +7699,1 @@
-| GATE-BLOW-01 | Gym balance cell on identifiable and non-identifiable twins | REF-104 precision and recall ≥0.95 |
+| GATE-BLOW-01 | Gym balance cell on identifiable and non-identifiable twins, with retained inventory, split recovered/flared/vented mass and a leak found outside the balance interval | Exact conservation and single disposition per physical mass slice. Report physical quantity and reportable species quantities under their own bases. REF-104 precision and recall ≥0.95 [TARGET] |
```


---

<!-- from R1-cod3.md -->
## R1-cod3-22 — Keep unread, unmatched and negative ILI evidence distinct

**Sections** §§21.2–21.5, 21.7, 21.14. **Confidence** high. **Category** correctness.

A listed feature below a threshold and an unlisted feature outside the usable run have different likelihoods. Treating all silence as left-censoring overstates actual coverage. Likewise, neither “opportunistic” nor “adjacent to repair” proves a sample's inclusion process is independent of threats. Propagate match ambiguity to growth uncertainty, especially near repeated weld spacings or replacements. Keep the qualified estimator synthetic under D-33.

```diff
@@ -6234,2 +6234,4 @@
-- **Censoring is modelled, not filled [DESIGN].** Features below the tool's reporting threshold are left-censored.
-  The likelihood term is P(d < d_rep), never a substituted value such as d_rep/2 (G-PIG-2).
+- **Observation process [DESIGN].** Represent censored reported measurements, reviewed runs with no call,
+  non-covered spans and degraded or missing channels separately. A no-call likelihood integrates the declared
+  coverage, detection, reporting and identification process. Preserve unobserved regions and refuse numeric
+  substitution for censored values (G-PIG-2).
@@ -6327,4 +6329,4 @@
-- **Selection bias in unity data [DESIGN].** Digs are chosen on ILI calls, so unity pairs over-sample called, deep
-  features. They identify sizing error for called features. They do not identify the probability of detection (POD)
-  for missed ones. POD is estimated only from digs not driven by the call (opportunistic, ECDA, repair-adjacent
-  joints). Otherwise it is refused as non-identifiable (FPLINE-REF-104 `NonIdentifiable`, §7.6).
+- **Selection bias in unity data [DESIGN].** Report sizing performance for the evaluated population and group
+  uncertainty by inspection/run or dig where observations share error. Estimate POD only with a sampling frame
+  that includes eligible no-calls, reference detection coverage and a supported inclusion mechanism. A
+  convenience dig label alone supplies none of those. Refuse POD outside the supported population (REF-104).
@@ -6355,1 +6357,4 @@
-**Growth.** For a matched pair, g = (d₂ − d₁)/Δt, with
+**Growth [DESIGN].** Bind the joint epoch and preserve plausible match alternatives and unmatched mass. A hard
+assignment is admissible for a qualified unique match. Ambiguity otherwise widens or withholds the growth
+interval. Test a replacement and two adjacent features with swapped match likelihoods. For a supported pair,
+g = (d₂ − d₁)/Δt, with
```


---

<!-- from R1-cod3.md -->
## R1-cod3-23 — Carry condition reporting before an incident exists

**Sections** §23.9, §§28.2, 28.5. **Confidence** high. **Category** feature.

The field-to-disclosure workflow covers release incidents and integrity notices. It needs a separate safety-related-condition path. These duties can arise from condition evidence even if no incident has happened. Their own discovery/determination times and documented exceptions matter. Reuse the existing obligation calendar, scoped three-valued predicates, evidence workpaper and human draft release. [49 CFR §§191.23](https://www.ecfr.gov/current/title-49/subtitle-B/chapter-I/subchapter-D/part-191/section-191.23), [191.25](https://www.ecfr.gov/current/title-49/subtitle-B/chapter-I/subchapter-D/part-191/section-191.25), [195.55](https://www.ecfr.gov/current/title-49/subtitle-B/chapter-I/subchapter-D/part-195/subpart-B/section-195.55) and [195.56](https://www.ecfr.gov/current/title-49/subtitle-B/chapter-I/subchapter-D/part-195/subpart-B/section-195.56), T49@2026-11-12.

```diff
@@ -7421,1 +7421,7 @@
-### 23.9 Reportable incidents and accidents
+### 23.9 Reportable incidents, accidents and safety-related conditions
+
+**Safety-related condition workflow [DESIGN].** Add dated regime rows for the distinct conditions and
+exceptions in §§191.23/.25 and §§195.55/.56, T49@2026-11-12. From attested field or operating observations,
+preserve discovery, determination, action and exception evidence as separate events. Route to the §28
+calendar and a draft packet for the responsible human. Exercise a reportable condition without a release
+and a later incident, verifying both clocks and any applicable exception without double-counting.
@@ -9064,1 +9070,2 @@
-| PHMSA F 7100.4-1 | 191.17(c) | Underground storage operators | March 15 | Cushion (§20) |
+| PHMSA F 7100.4-1 | 191.17(c) | Underground storage operators | March 15 | Cushion (§20) |
+| PHMSA safety-related condition report | 49 CFR 191.23/.25 and 195.55/.56, T49@2026-11-12 | Operator and condition scope from the dated rule | Separate discovery/determination calendar in §23.9 | Alignment, Girth, Hoop and Tailboard |
```


---

<!-- from R1-cod3.md -->
## R1-cod3-30 — Separate alarm acknowledgement from terminal disposition

**Sections** §§23.2, 23.4, 23.14. **Confidence** high. **Category** robustness.

The phrase “escalates exactly like Triggered” conflicts with D-03's explicit secondary verification interval for an unresolved transient. An acknowledgement is useful immediately but does not resolve the indication. A late clear also must not erase an already-due escalation. Add one state machine with the indication, verification and acknowledgement recorded independently, then test out-of-order input and concurrent resume. The machine remains in the gym under D-04.

```diff
@@ -7286,2 +7286,3 @@
-- `Indeterminate` escalates exactly like `Triggered`: it needs an acknowledgement and an obligation record, and it
-  can never be closed silently.
+- `Indeterminate` records an acknowledgement requirement and a verification obligation. Acknowledgement
+  changes the response record only. D-03 governs when this obligation escalates. Record a verified clear as
+  evidence tied to the same occurrence, and preserve any expiry already reached.
@@ -7519,1 +7520,1 @@
-| GATE-HOOP-TARP-01 | Exhaustive alarm-automaton and alert-state-machine transitions (expiry, retry, restart, data gap, resume after expiry) plus B6's 3-month synthetic shadow schedule with transients | Zero silent `Indeterminate` → `NotTriggered`; zero clock resets; zero routes to a real notification sink |
+| GATE-HOOP-TARP-01 | Exhaustive gym transitions plus the B6 3-month synthetic schedule. Include acknowledgement without evidence, an out-of-order stale clear, expiry across restart and concurrent resume | Zero silent clears or deadline resets, exactly one recorded escalation per overdue occurrence, zero routes to a real notification sink |
```

