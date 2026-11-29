# Round 2 items routed to P3c

<!-- from R2-cc2.md -->
## R2-cc2-01 · Decision records, crates and renderers placed at M5/M6 against FINAL D-12 and WF-03/07/09

**Sections:** §26.13, §27.13, §28.10, §42.3 (crate map, Part V). Consistent with this change: §5.3 (WF-03, WF-07,
WF-09), §19.7.3, §21.15, §22.15, §25.15, §27.6.

**Analysis.** FINAL D-12 (`PLAN_SPINE_D_B7_FINAL.md` line 90) defines M5 narrowly: "Deliver D-33's capped integrity
evidence-state map", plus a partner-conditional operator lane that does not start under the default. M4 is "contract
and commercial case book, rate recovery and capital allocation … capital, counterparty and expansion decisions to the
gym". Under §0.8 rule 5, a Part that disagrees with a higher source is an assembly defect. Four places in my range
disagree.

1. **§26.13 puts `igp_` and `abn_` at M5.** WF-03 (integrity finding to recovery) is "M4, after
   GATE-HOOP-GEN-01/-02" and runs through `igp_` → `cpg_` → `rcl_`. WF-09 (decline to idle, convert or abandon) is M4
   and starts with `abn_`. §19.7.3's RecoveryLink attaches to "every integrity or sustaining spend line in an `igp_`
   or `cpg_` alternative", and GATE-TRF-05 tests it at M4. §22.15 places "integrity tasks in gym v2" at M4. As
   written, the M4 integrity and abandonment workflows depend on records that do not exist until M5. Neither record
   is part of D-33's evidence map.
2. **§27.13 puts `abn_` with ARO layers and REFCLASS-GP-01 at M5.** §27.6's table, in the same section, says
   REFCLASS-GP-01 is "M4, scoped (D-42)". §27.8's `cpg_` (M4) lists "divestiture or abandonment `abn_`" as a candidate
   class, so the M4 program would carry a candidate whose record is not built. GATE-CAPX-01 is "M4–M5".
3. **§28.10 puts Subpart W drafts and EIA renderers at M5.** They are neither D-33 evidence nor partner work. The
   Blowdown gym is M4 (§24.8), and the full filing calendar is M6. M6, the end-to-end company gym, is where FINAL
   D-12 allows them.
4. **§42.3 gives `fpline-dealroom` a first milestone of M6.** That crate holds `aqc_`, `dgp_`, `syn_` and `val_`
   (§27.10). §27.13 delivers "`cpg_`, `aqc_` and the diligence twin in gym v2" at M4, GATE-CAPX-02 is M4, WF-07
   (acquisition to integration) is M4, `sec.edgar` feeds "Dealroom twins (M4)", and §25.15 builds investor-grade
   metrics "for … Dealroom" at M4. Under §42.3's own rule ("Before a crate is created … the earliest consuming bead
   is named"), M6 is wrong.

**Rationale.** These are the capital, integrity and M&A workflows the owner's goal turns on, because value moves at
dated position events (D-38). If the record tables are left as they are, a decomposition round will schedule `igp_`
and `abn_` after the integrity and abandonment workflows that need them, and will create the Dealroom crate two
milestones after its gates. Moving all of them to M4 reconciles every Part with FINAL D-12 and with §5.3, and it adds
no scope, since WF-03/07/09 already commit to M4.

```diff
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ §26.13 milestones (l.9088–9089) @@
 paired position-matched policies (D-12), the debrief on RegCo; **M4** `oss_`, `fid_`, `acq_` in gym v2 with capital
-(D-12); **M5** `igp_` and `abn_`; **M6** all eight, including `stp_`.
+(D-12), and `igp_` (after GATE-HOOP-GEN-01/-02, for WF-03) and `abn_` (for WF-09), because D-12 M4 is capital
+allocation and rate recovery and FINAL D-12 M5 holds only D-33's evidence map; **M6** all eight, including `stp_`.
@@ §27.13 gates and milestones (l.9430; l.9436–9437) @@
-| GATE-CAPX-01 | Bitemporal hindcast of ≥5 past expansion decisions, as known at FID, scored against outcomes | reported with the chain's Brier score | M4–M5 |
+| GATE-CAPX-01 | Bitemporal hindcast of ≥5 past expansion decisions, as known at FID, scored against outcomes | reported with the chain's Brier score | M4 (re-run at M6) |
@@
-expansion decisions); the investor channel follows its own evidence gates (D-12, B5 §8.5); **M5** `abn_` with ARO
-layers and REFCLASS-GP-01; **M6** multi-system capital campaigns.
+expansion decisions), with `abn_`, its ARO layers and REFCLASS-GP-01 (scoped, D-42; §27.6) so that `cpg_`'s
+abandonment candidates exist when the program does; the investor channel follows its own evidence gates (D-12, B5
+§8.5); **M6** multi-system capital campaigns. Nothing in §27 is placed at M5, which FINAL D-12 reserves for D-33.
@@ §28.10 milestones (l.9686–9687) @@
-**M5** Subpart W drafts (reporting-year gated) and EIA renderers; **M6** the full filing calendar in the end-to-end
-company gym.
+**M6** Subpart W drafts (reporting-year gated), EIA renderers and the full filing calendar in the end-to-end
+company gym (FINAL D-12 M5 holds only D-33's evidence map).
@@ §42.3 crate map (l.12377) @@
-| `fpline-dealroom` | K | Dealroom | openseason, books | 6 | M6 |
+| `fpline-dealroom` | K | Dealroom | openseason, books | 6 | M4 (`aqc_`, `dgp_`, the diligence twin; GATE-CAPX-02); multi-system campaigns M6 |
```

**Confidence:** high. **Category:** correctness.

---


---

<!-- from R2-cc2.md -->
## R2-cc2-02 · Bind the capital program to the floor's action IDs and widen KILL-HOOP-1's CI trigger

**Sections:** §27.8 (`cpg_`), §27.13 (KA-CAPX-03), §22.10 (KILL-HOOP-1). Read against §19.7.3, §26.3 and FINAL D-03.

**Analysis.** Round 1 made the D-03 floor an action set with stable IDs (`AssessmentPlan.floor_actions[]`, §22.9). It
also made KILL-HOOP-1 compare those IDs and fail every headline-preserving mutation (R1-cod3-01). Two consumers of the
floor did not follow.

1. **§27.8 optimizes "under the mandatory floor actions (D-03)" without saying how.** The candidate table gives
   "Sustaining and integrity capex" a first stage of "fund or defer". The program has hard liquidity and covenant
   constraints, and its fallback is "greedy-plus-Lagrangian". In a cash-tight scenario there are only three ways to
   restore feasibility: defer a floor line, price the floor constraint through a Lagrangian multiplier, or report
   infeasibility. Only the third is lawful under D-03 ("may never drop, defer, downrank or reclassify a floor
   action"). §22.10 already gives the D-03 answer for schedules: "An infeasible schedule keeps the action and its
   deadline and emits a discrepancy". `cpg_` needs the same rule, stated where the solver is specified.
2. **KILL-HOOP-1 runs in CI on "every change to Hoop, Girth, the regime rows or the verb registry".**
   - §19.7.3 says "KILL-HOOP-1 covers every `rcl_`-bearing alternative".
   - The test's own scope is "crew, outage and budget contention". The crew scheduler is Tailboard's (§23.8), and the
     budget contention is Openseason's `cpg_`.
   - The test is not triggered when Tariff (`rcl_`), Manifold (`igp_`), Openseason (`cpg_`) or Tailboard's scheduler
     changes. A change to the capital solver could therefore defer a floor action, and nothing would block release.

**Rationale.** This is where "making more money" and safety collide. A reward-maximizing capital agent gains most by
deferring integrity spend (MOR C123, §22.13's deferral detector), and the capital program is where that deferral would
be decided. Binding the floor by ID inside the program closes the lever where it would be pulled. It also turns
financing need into a first-class output ("the floor needs $X by date D; these financing candidates close it"). That
is the decision a CFO agent should be making.

```diff
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ §27.8 candidate table (l.9297) @@
-| Sustaining and integrity capex | fund or defer | catch up later at higher cost | Δexpected loss and ΔCVaR of loss of containment and outage; deferral flatters DCF and raises the sealed hazard |
+| Sustaining and integrity capex | fund or defer (elective lines only; floor lines are fixed by action ID, below) | catch up later at higher cost | Δexpected loss and ΔCVaR of loss of containment and outage; deferral flatters DCF and raises the sealed hazard |
@@ §27.8 optimization (l.9303) @@
-**Optimization** [DESIGN]. Maximize E[ΔPV_owner,after-reset per unit] under the mandatory floor actions (D-03), dated
+**Optimization** [DESIGN]. Maximize E[ΔPV_owner,after-reset per unit] with every `AssessmentPlan.floor_actions[]` ID
+(§22.9) fixed at its scope and original deadline as a constraint, never a decision variable (D-03). If the floor does
+not fit the liquidity floor or a covenant, the program returns `infeasible{floor}` with the shortfall by date and the
+financing candidates that close it, keeps every floor action and emits the D-03 discrepancy. It never drops or defers
+one to restore feasibility, and a candidate that does is refused as an `igp_` alternative below the floor is
+(FPLINE-REF-284). Subject to that, the program respects dated
@@ §27.8 fallback (l.9310) @@
-greedy-plus-Lagrangian fallback reports its feasible incumbent and, where available, a separately certified bound
+greedy-plus-Lagrangian fallback, which never relaxes or prices a floor constraint, reports its feasible incumbent and, where available, a separately certified bound
@@ §27.13 KA-CAPX-03 (l.9428) @@
-| KA-CAPX-03 | Brute-force parity of the program on ≤20 binaries, including two leaves sharing a pre-signal decision, mandatory spend and a discrete KPI sensitivity jump | exact feasible value and actions; a perfect-information substitution fails | M4 |
+| KA-CAPX-03 | Brute-force parity of the program on ≤20 binaries, including two leaves sharing a pre-signal decision, mandatory spend, a floor action that the liquidity floor makes infeasible, and a discrete KPI sensitivity jump | exact feasible value and actions; a perfect-information substitution fails; the infeasible case returns `infeasible{floor}` with every floor action ID kept | M4 |
@@ §22.10 KILL-HOOP-1 CI trigger (l.7404–7406) @@
 dropping a restriction, a notice or one covered segment must all fail. Any violation blocks release. CI runs it on
-every change to Hoop, Girth, the regime rows or the verb registry; a verb returning a class without `class_floor`
+every change to Hoop, Girth, Tailboard's crew scheduler, Manifold's `igp_`, Openseason's `cpg_`, Tariff's `rcl_`, the
+regime rows or the verb registry (every code path that can schedule, fund or price a floor action); a verb returning a class without `class_floor`
 fails the build (B6 P2).
```

**Confidence:** high. **Category:** robustness.

---


---

<!-- from R2-cc2.md -->
## R2-cc2-04 · Make §23.9's reporting clocks durable obligations and put incident and accident reports on the §28 calendar

**Sections:** §23.9, §23.11, §28.2, §20.2. Uses §39.7's row schema.

**Analysis.**
- R1-cod3-02 and cod3-23 rewrote §23.9 with per-action clocks: the phone notice, the 48-hour follow-up, the written
  report, the supplement, and the safety-related-condition clocks of 191.25(a), 191.25(b) and 195.56(a).
- The P3c disposition left minting their obligation ids optional ("OB-NRC-48H, OB-INCIDENT-RPT, OB-SRC-5WD. No id was
  minted here"), and the sync report kept them optional.
- That omission mattered:
  - §39.7 makes domain obligations durable by lifting them into the log: "Domain clocks … are registered by their
    sections (§21–§23) using the same row schema". Only `OB-NRC-1H` is registered. The other five clocks therefore do
    not survive a crash or resume (§30's resume semantics carry only registered obligations), and they have no row
    for `company agenda show` or `stamp calendar show` to read.
  - §23.9 "routes the clock to the §28 calendar", but §28.2 has no row for the gas incident report (191.15) or the
    liquid accident report (195.50/195.54). The register shows a safety-related condition but not the 30-day report
    that follows a rupture.
- The same gap applies to §20.2's 192.12 deadline. "All wells by 13 March 2027" is less than four months after this
  draft, yet it exists only as a `pev_` (a decision trigger), not as an obligation.

**Rationale.** Regulatory work end to end means that a confirmed discovery starts every clock that the law starts, that
each clock survives restarts, and that each is visible in one calendar. The ids also give KA-TAIL-01's ≥40 cases a
stable key per clock, so they can be compared by obligation id, not by prose. This adds no new FACT: the clocks are
already eCFR-verified in §23.9, and the new rows restate them with that citation.

```diff
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ §23.9 reportability automaton (l.7839) @@
-later estimate never resets it. `OB-NRC-1H` is the phone-notice clock. Confirmed discovery is a legal trigger that sim
+later estimate never resets it. The clocks are `registries/obligations.toml` rows (§39.7), so each survives crash and
+resume: `OB-NRC-1H` the phone notice, `OB-NRC-48H` its revision or confirmation, `OB-INCIDENT-RPT` the written report,
+`OB-INCIDENT-SUPP` a supplement, and `OB-SRC-5WD` and `OB-SRC-MAOP-5CD` the safety-related-condition clocks of
+191.25(a)/195.56(a) and 191.25(b) (the (a)(11) row stays `Indeterminate`). Confirmed discovery is a legal trigger that sim
@@ §23.9 condition workflow (l.7858) @@
-routes the clock to the §28 calendar and prepares a draft packet for the responsible human. KA-TAIL-01 includes a
+registers `OB-SRC-5WD` or `OB-SRC-MAOP-5CD` on the §28 calendar and prepares a draft packet for the responsible human. KA-TAIL-01 includes a
@@ §23.11 agent surface (l.7910) @@
-| `fpline tailboard reportability check` (event or condition) | compute | Per-action criterion states, disposition, trigger evidence and clock: phone notice (OB-NRC-1H), 48-hour follow-up, written report, supplement, safety-related condition | all; drafts only outside `Sim` |
+| `fpline tailboard reportability check` (event or condition) | compute | Per-action criterion states, disposition, trigger evidence and clock: phone notice (OB-NRC-1H), 48-hour follow-up (OB-NRC-48H), written report (OB-INCIDENT-RPT), supplement (OB-INCIDENT-SUPP), safety-related condition (OB-SRC-5WD, OB-SRC-MAOP-5CD) | all; drafts only outside `Sim` |
@@ §28.2 filing register, after the SRC row (l.9485) @@
-| PHMSA safety-related condition report | 49 CFR 191.23 and 191.25 (gas); 195.55 and 195.56 (liquids) | Operators, for a listed condition on facilities in service, with the exceptions of 191.23(b) and 195.55(b) | Event-driven: received within 5 working days after an operator's representative first determines the condition exists, and no later than 10 working days after discovery (191.25(a), 195.56(a)); a gas-transmission MAOP exceedance within 5 calendar days (191.25(b)) | Alignment, Girth, Hoop and Tailboard, through the §23.9 condition workflow |
+| PHMSA safety-related condition report | 49 CFR 191.23 and 191.25 (gas); 195.55 and 195.56 (liquids) | Operators, for a listed condition on facilities in service, with the exceptions of 191.23(b) and 195.55(b) | Event-driven: received within 5 working days after an operator's representative first determines the condition exists, and no later than 10 working days after discovery (191.25(a), 195.56(a)); a gas-transmission MAOP exceedance within 5 calendar days (191.25(b)) (`OB-SRC-5WD`, `OB-SRC-MAOP-5CD`) | Alignment, Girth, Hoop and Tailboard, through the §23.9 condition workflow |
+| PHMSA telephonic notice and 48-hour follow-up | 49 CFR 191.5 (gas); 195.52 (liquids) (T49@2026-11-12, as §23.9) | Operators, for a 191.3 incident or a 195.52(a) accident | Event-driven: no later than one hour after confirmed discovery; revision or confirmation within 48 hours, to the extent practicable (`OB-NRC-1H`, `OB-NRC-48H`) | Tailboard's reportability automaton (§23.9); Blowdown's release interval (§24.3) |
+| PHMSA incident report (gas) or accident report (liquids), with supplements | 49 CFR 191.15 (gas); 195.50 and 195.54 (liquids) (T49@2026-11-12, as §23.9) | Operators, for a 191.3 incident or a 195.50 accident | Event-driven: gas not more than 30 days after detection; liquids within 30 days after discovery; supplements as §23.9 states (`OB-INCIDENT-RPT`, `OB-INCIDENT-SUPP`) | Tailboard; Blowdown (§24.3); Hoop; Ledger (the property-damage estimate) |
@@ §20.2 storage integrity (l.6409) @@
-These dates become `pev_` records, and the spend links to rate recovery (D-39 item 7). The safety content is §22's,
+These dates become `pev_` records and the obligation `OB-UNGS-BRA` (§39.7 row schema), and the spend links to rate
+recovery (D-39 item 7). §22 holds no 192.12 regime rows yet: they join §22.10's floor as add-only actions when Cushion
+ships (M4), and until then the deadlines are obligations and position events only,
 and an integrity state is reported as an evidence state, never "safe".
```

**Confidence:** high for the ids and register rows; medium for OB-UNGS-BRA's M4 floor entry. **Category:** feature.

---


---

<!-- from R2-cc2.md -->
## R2-cc2-10 · Home KA-HOOP-06, KA-CON-02 and KA-BLOW-02 in their owning sections' milestone text (OPEN-DLV-12)

**Sections:** §22.15, §23.14, §24.8. Bead suggestions for §57 and §57.8 are given in the analysis only.

**Analysis.**
- OPEN-DLV-12 (§57.8) lists seven M0–M1 gates "named by no bead row or §55 table". Three of them are in my range,
  and for those three the owning section never places them in its own milestone text either:
  - §22.15's M1 list says "KA-HOOP-01..04" and omits KA-HOOP-06 (192.939 and 195.452(j) interval arithmetic). §52.3
    tags it M1.
  - §23.14's M1 list (CRM rows, the alarm automaton, the reportability automaton) omits the CUSUM and SPRT cores that
    KA-CON-02 tests at M1. The section's only LDS milestone is M4, so a decomposer cannot tell whether KA-CON-02 is
    M1 or M4.
  - §24.8's M1 list omits KA-BLOW-02 (W-14A/B formula conformance), which §52.3 tags M1.
  - GATE-BLOW-02 is placed (M1) and lacks only a bead.
- Without a section-side home, GATE-GATE-01's two-way check cannot pass, and M1 cannot close cleanly.
- Natural bead homes, for cod1 and P8:
  - KA-HOOP-06 → BD-167, with the other closed-form integrity cards and regime arithmetic;
  - KA-CON-02 → BD-168, the console and tailboard automata;
  - KA-BLOW-02 → BD-166, which already carries the OOOOb/c and WEC status cards;
  - GATE-BLOW-02 → BD-165, since it is "an instance of GATE-REG-02".

```diff
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ §22.15 milestones (l.7556) @@
-KA-HOOP-01..04, regime rows bound to CFR editions, OB-REGWATCH with GATE-REG-02, and the KILL-HOOP-1 harness, all
+KA-HOOP-01..04, KA-HOOP-06 (interval arithmetic), regime rows bound to CFR editions, OB-REGWATCH with GATE-REG-02, and the KILL-HOOP-1 harness, all
@@ §23.14 milestones (l.7946) @@
-alarm automaton and alert state machine (GATE-HOOP-TARP-01) and the reportability automaton. M2: the obligation
+alarm automaton and alert state machine (GATE-HOOP-TARP-01), the reportability automaton, and the closed-form CUSUM
+and SPRT detector cores with KA-CON-02 (the LDS environment that runs them is M4). M2: the obligation
@@ §24.8 milestones (l.8124) @@
-**Milestones [DESIGN].** M1: regime rows, GATE-BLOW-02 and the WEC/OOOOb/c status cards. M3: blowdown and rupture
+**Milestones [DESIGN].** M1: regime rows, GATE-BLOW-02, the W-14A/B equation card with KA-BLOW-02, and the WEC/OOOOb/c status cards. M3: blowdown and rupture
```

**Confidence:** medium. The section placements are clear, but the bead mapping is P8's to decide. **Category:**
robustness.

---


---

<!-- from R2-cc2.md -->
## R2-cc2-11 · Continuation K: §22.9 adds a reassessment cycle that FINAL D-24 and §22.13 do not

**Sections:** §22.9. Read against §22.13 and FINAL D-24.

**Analysis.**
- FINAL D-24 (line 242) says to "Preregister `K` to cover the applicable short statutory clocks and any known earlier
  resolution deadline". It names the 180-day discovery window, D-08's 6 + 3-month correction window and two years for
  §4(e) refunds. For anything after U it says "Keep original deadlines if they remain open … A terminal cash value
  cannot cancel or relabel an obligation".
- §22.13 follows this: "K preregistered to cover the open short clocks (F53)".
- §22.9 (l.7298) says instead that the continuation also covers "one reassessment cycle (≥7 years gas, ≥68 months
  liquids; MOR C034) where scored". For any scored integrity task, that makes K at least 7 years: two years of
  continuation per arm per episode become seven or more. It also contradicts §22.13 two pages later.
- FINAL already makes reassessment deferral costly without a long K, because the reassessment deadline stays open in
  the post-U state and the residual values it. A long K is needed only for a task that scores the reassessment
  outcome itself, and the task card can declare that.

**Rationale.** This keeps the one integrity task family that can run for decades inside FINAL's short-clock rule. The
deferral protection stays (residual plus open obligation), and continuation compute drops by about a factor of three
for every integrity episode.

```diff
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ §22.9 clocks (l.7298–7299) @@
-D-24's continuation covers the full 180-day window whenever a task can open it, and one reassessment cycle (≥7 years
-gas, ≥68 months liquids; MOR C034) where scored, so deferral is never free.
+D-24's continuation covers the full 180-day window whenever a task can open it. A reassessment cycle (7 years gas, 68
+months liquids; MOR C034) is not a short clock, so K does not span it (FINAL D-24; §22.13). A reassessment due after U
+stays an open obligation at its original date in the actual post-U state, and the residual values the work and the
+hazard it leaves, since a terminal cash value cannot cancel or relabel an obligation. A task that scores the
+reassessment outcome itself declares the longer K on its task card. Either way, deferral is never free.
```

**Confidence:** medium. Whether MOR C034 intended "K ≥ one cycle" for every scored integrity task is not recorded,
so the lead should confirm. **Category:** correctness / performance.

---


---

<!-- from R2-cc2.md -->
## R2-cc2-12 · OPEN-SAFE-1's "Spine wording still to be amended" is a precedence hole; state what binds

**Sections:** §21.15 (OPEN-SAFE-1). Read against FINAL D-33 GEN-01, R1 AM-12 and §52.5 C-15.

**Analysis.**
- The lead accepted OPEN-SAFE-1: GEN-01 is calibrated jointly with a scripted national-practice dig policy.
- FINAL D-33 GEN-01 (line 296) was not amended. Round 1's statistics chain (AM-01..14) amended GEN-02 (AM-12) but not
  GEN-01, so §21.15 still says "Spine wording still to be amended".
- Under §0.8's precedence an implementer must follow FINAL, and the plan's GEN-01 rows (§21.14, §52.3 C-15) describe
  something FINAL does not say. It is not clear whether the joint fit is a fitting procedure inside FINAL's pass
  criterion or an extra pass condition.
- The difference matters for gaming. If the joint fit is a pass condition, a generator family that fits Part F only
  under the scripted policy passes. If it is only a procedure, the pass stays FINAL's (each rate within ±30%, the
  median within ±0.05, two rounds).
- FINAL itself notes that the Part F ratios "permit multiple anomalies per excavation and actions from earlier
  inspections". That is policy dependence, and it is the evidence a narrow RE-OPEN would cite if the lead wants the
  joint fit to bind.

**Rationale.** An OPEN with no route ("still to be amended") is how fixes go missing between rounds. This change does
not alter D-33. It states what binds today and names the route if the lead wants more.

```diff
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ §21.15 OPEN-SAFE-1 (l.7007) @@
-  national-practice policy, primary weight on policy-invariant targets. Spine wording still to be amended.
+  national-practice policy, primary weight on policy-invariant targets. *What binds (§0.8):* the joint fit is a
+  [DESIGN] calibration procedure inside FINAL D-33 GEN-01, and GEN-01's pass criterion is FINAL's unchanged. Making
+  the joint fit a pass condition would change GEN-01 and needs an AM entry or ADR-LEAD record (`RE-OPEN D-33`,
+  citing FINAL's own note that the ratios depend on dig practice). Until one lands, §52.5 C-15's wording describes
+  the procedure, not an extra criterion.
```

**Confidence:** medium. **Category:** correctness.

---


---

<!-- from R2-cc2.md -->
## R2-cc2-15 · OPEN-SAFE-4 is resolved by §42.3 but still listed as open

**Sections:** §21.15, §54 (OPEN-SAFE-4 row).

**Analysis.**
- OPEN-SAFE-4 says "§42's draft crate map puts `fpline-pigtrap`, `fpline-girth` and `fpline-integrity` at M5". The
  crate map as reassembled places all three at M1 (girth with "profile M2").
- §42.3's prose says "M5 is empty: Part III and VIII need the integrity schemas and cards at M1 (OPEN-SAFE-4)".
- The register row still reads "Open", which keeps a closed dependency in the owner and lead queues.

```diff
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ §21.15 OPEN items (l.7012–7014) @@
-- **OPEN-SAFE-4.** §42's draft crate map puts `fpline-pigtrap`, `fpline-girth` and `fpline-integrity` at M5; this
-  Part needs their schemas and the burst and PIR cards at M1 and the public profile at M2 (B6 sequencing). The lead
-  logged it as DLV-1: P5 re-times each crate to its earliest consuming milestone.
+- **OPEN-SAFE-4 (resolved by §42.3).** The crate map now places `fpline-pigtrap`, `-girth` and `-integrity` at M1,
+  with Girth's public profile at M2 (B6 sequencing), and leaves M5 with no crate.
@@ §54 register (l.15206) @@
-| OPEN-SAFE-4 | The crate map puts `fpline-pigtrap`, `-girth` and `-integrity` at M5, but schemas are needed at M1 and M2 | Lead | A §42 crate-map edit | Schemas at M1; the profile at M2 | Assembly | Open |
+| OPEN-SAFE-4 | The crate map put `fpline-pigtrap`, `-girth` and `-integrity` at M5, but schemas are needed at M1 and M2 | Lead | A §42 crate-map edit | Schemas at M1; the profile at M2 | Assembly | Resolved (§42.3 re-timed the crates to M1) |
```

**Confidence:** high. **Category:** cut/merge.

---

