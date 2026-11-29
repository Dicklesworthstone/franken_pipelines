# Round 2 items routed to P3d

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
## R2-cc2-05 · §25.1 still has the withdrawn stop rule (missed by sync row 56)

**Sections:** §25.1.

**Analysis.**
- The lead's run-semantics ruling (Appendix H.3) is that `question run` and `workflow run` "stop at the first
  `prepare` or `record` step".
- Sync row 56 applied the fix to "P3a:54; P3c:26; P6:54" only, so P3d's §25.1 still says "a recipe of registered verbs
  that stops before any `prepare` step".
- Under that wording a recipe could run a `record` step (an authority-log append) before stopping. GATE-QST-01 (§52.3)
  has a fixture that fails exactly that case ("a `record` step before a `prepare`"). The Q-FA rows would be written
  against the wrong rule.
- §26, §27 and §28 state no stop rule of their own, and their recipes (Q-FILE-03 "stops at `stamp draft prepare`")
  comply.

```diff
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ §25.1 reader questions (l.8151–8152) @@
 Reader questions are rows of `registries/questions.toml` (IW-03), each with a recipe of registered verbs that stops
-before any `prepare` step, a golden envelope on `FIX-SIM-1` or `FIX-PUB-1`, and a milestone [DESIGN]:
+at the first `prepare` or `record` step and returns it as a typed `next_action` (§44.3; lead ruling, H.3), a golden
+envelope on `FIX-SIM-1` or `FIX-PUB-1`, and a milestone [DESIGN]:
```

**Confidence:** high. **Category:** correctness.

---


---

<!-- from R2-cc2.md -->
## R2-cc2-06 · §25.12 checks terminal value on two reset fixtures; AM-09 requires three and forbids the replay reading

**Sections:** §25.12. AM-09's "Landed" list names only P4 and P7.

**Analysis.**
- AM-09 replaced FINAL D-24's fixture sentence: the two accounting representations must agree "with a reset during
  `(T, U]`, a reset after `U`, and a reset that triggers a policy action". It added: "Gross-minus-reset is an
  accounting view of the same events, times, observed decisions and actual post-`U` state as net cash, never a replay
  with the reset suppressed".
- AM-09 landed in §30.8, §33.4, §33.11, §35.7 and §52.3. §25.12 is Ledger's statement of what the gym scores against
  the books, and it still checks the convention "on reset-during and reset-after fixtures (D-24, F53)".
- The third fixture matters most where Ledger sits. A reset that triggers a policy action (for example, a filed §4
  case after a §5 order) is where a books-based or replay-based gross convention diverges from net cash. An
  implementer reading §25.12 would build Ledger's check without it.

```diff
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ §25.12 scored (l.8710–8711) @@
   residual values only effects after U absent from booked cash, under one preregistered cash convention checked on
-  reset-during and reset-after fixtures (D-24, F53). A books-based score with no terminal value pays an agent to push
+  three fixtures: a reset during (T, U], a reset after U, and a reset that triggers a policy action (D-24 as amended
+  by R1 AM-09, F53). Gross-minus-reset is an accounting view of the same events, times, observed decisions and actual
+  post-U state as net cash, never a replay with the reset suppressed. A books-based score with no terminal value pays an agent to push
```

**Confidence:** high. **Category:** correctness.

---


---

<!-- from R2-cc2.md -->
## R2-cc2-16 · Cut §28.2's duplicate Subpart W status paragraph; point to §24.2 and J.7

**Sections:** §28.2. Read against §24.1, §24.2 and Appendix J.7.

**Analysis.**
- Subpart W's status appears three times:
  - §24.2's regime rows, with Federal Register cites (91 FR 9712, 91 FR 65112, 90 FR 44591), labelled [FACT, EPA];
  - J.7, with the same cites;
  - §28.2, labelled "[FACT V-S, EPA and Federal Register search summaries]".
- The §28.2 copy is the weakest-sourced of the three, and it is the one a renderer author reads.
- If the suspension is finalized, OB-REGWATCH re-versions §24.2's row, and the §28.2 prose then goes stale with
  nothing to detect it.
- Stamp needs only the rule that its renderer is gated by reporting year and reads §24.2's rows.

```diff
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ §28.2 (l.9493–9498) @@
-rules. **Subpart W status** [FACT V-S, EPA and Federal Register search summaries, accessed 2026-11-27]: a February
-2026 final rule moved the reporting-year 2025 deadline to 2026-10-30, and an interim final rule then moved it to
-2027-03-10; EPA's September 2025 proposal to remove most GHGRP categories and suspend the remaining Subpart W
-segments until reporting year 2034 was not found final. [DESIGN] The renderer is version-gated by reporting year,
-the proposal sits on the IW-08 pending-rule watch, and methane reconciliation stays in the gym (D-34).
+rules. Subpart W's status (the RY2025 deadline and the proposed suspension to RY2034) is §24.2's regime rows, cited
+there and in J.7. [DESIGN] The renderer is version-gated by reporting year and reads those rows, the proposal sits on
+the IW-08 pending-rule watch (GATE-BLOW-02), and methane reconciliation stays in the gym (D-34).
```

**Confidence:** medium. **Category:** cut/merge.

---


---

<!-- from R2-cc2.md -->
## R2-cc2-18 · Five parentheses closed by a full stop (`(§7.6.`), the class sync row 115 fixed once

**Sections:** §25.10, §47.11, §47.12; also §16.x and §17.x in P3b (l.4828, l.5169), which are cc1's range.

**Analysis.** Sync row 115 fixed one "(§7.6. A superseded…" in P3c. The same assembly defect, a closing parenthesis
replaced by a full stop, is still present in five places. Two are in §25.10, where a refusal-family sentence runs
into the next one and the second parenthesis never closes. A regex over the plan (`\((§|D-)[0-9.]+(; ?§[0-9.]+)?\.(
[A-Z]|$)`) finds exactly these five. Each one breaks a cross-reference that the lint and readers rely on. The fix is
mechanical.

```diff
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ §25.10 (l.8680) @@
-franken_pipelines bug (§7.6. Ledger keeps its 5xx codes under collisions C5–C7 (§7.6.
+franken_pipelines bug (§7.6). Ledger keeps its 5xx codes under collisions C5–C7 (§7.6).
@@ §47.11 (l.13530) @@
-Verbs are generated from the one registry (D-31; §44.3. Modes: G Gym, S Shadow, L Live.
+Verbs are generated from the one registry (D-31; §44.3). Modes: G Gym, S Shadow, L Live.
@@ §47.12 (l.13574) @@
-221 VintageUnspecified and 208 AvailabilityLookahead (§7.6. Gym hook: harvesting never runs in Gym
+221 VintageUnspecified and 208 AvailabilityLookahead (§7.6). Gym hook: harvesting never runs in Gym
@@ P3b, cc1's range (l.4828) @@
-Refusal codes (§7.6. P3b holds the 1xx block 150–169 for §16–§18; rights over-subscription merges into P2's
+Refusal codes (§7.6). P3b holds the 1xx block 150–169 for §16–§18; rights over-subscription merges into P2's
@@ P3b, cc1's range (l.5169) @@
-Refusal codes (§7.6. The 1xx conservation refusals merge into P2's 101 and 102; Gasday's 7xx is 740–759.
+Refusal codes (§7.6). The 1xx conservation refusals merge into P2's 101 and 102; Gasday's 7xx is 740–759.
```

**Confidence:** high. **Category:** correctness.

---


---

<!-- from R2-cc2.md -->
## R2-cc2-19 · §26.3's `igp_` row lists four of RecoveryLink's five fields

**Sections:** §26.3. Read against §19.7.3.

**Analysis.**
- §19.7.3 defines `rcl_` with five fields:
  1. accounting class;
  2. recovery path;
  3. the expected reset date from `RegHazard` (`rhz_`, with moratorium state);
  4. lag PV;
  5. prudence interval.
- §26.3's `igp_` row lists four and drops the reset date.
- The reset date drives the lag PV and is how a moratorium changes integrity spend economics. An implementer building
  `igp_` from §26.3 would omit the one field that ties integrity spend to the rate calendar.

```diff
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ §26.3 (l.8844) @@
-| `IntegrityProgram` (`igp_`) | Assessment cycle; ILI results; regulatory clock | Floor plus added digs, inspections or pressure reductions; accelerated replacement | floor actions from the operator's procedure inputs (D-03); `rcl_` RecoveryLink per spend line (accounting class, recovery path, lag PV, prudence interval; §19.7.3) | ILI before a dig program | Floor-only |
+| `IntegrityProgram` (`igp_`) | Assessment cycle; ILI results; regulatory clock | Floor plus added digs, inspections or pressure reductions; accelerated replacement | floor actions from the operator's procedure inputs (D-03), by action ID; `rcl_` RecoveryLink per spend line (accounting class, recovery path, expected reset date from `rhz_`, lag PV, prudence interval; §19.7.3's five fields) | ILI before a dig program | Floor-only |
```

**Confidence:** high. **Category:** correctness.

---

## Checked nulls (verified; no change proposed)

- **§22.15 GEN-02 and HAZ-01 rows.** They carry AM-12's frozen claim roster and smallest compatible τ and AM-06's
  at-risk compensator. AM-06 and AM-12 had listed PLAN:7173/7174 as outside the lead's scope; both landed.
- **§22.9–§22.10 floor (R1-cod3-01, -09).**
  - `floor_actions[]` with stable IDs; `indeterminate` on a missing D-03 input.
  - KILL-HOOP-1 compares by action ID and fails headline-preserving mutations.
  - No deemed discovery at day 180.
  - What these lack is consumers outside Hoop, which change 02 adds.
- **§23.9 FACTs.** The criteria and clocks match the P3c disposition's eCFR reading, including:
  - ≥ versus > interval rules;
  - the 6-gallon example;
  - the 191.25 (a)(11) clock held `Indeterminate`.

  I did not re-fetch the eCFR and introduce no new FACT.
- **§25 and D-30.** §25.15 matches FINAL D-30: the money-only outbox and shadow at M1, the FA subprocess at M2–M3
  behind INT-FA-PL-001, and the cap of about 2,500 entries as an operational [HYP] cap. KA-FA-05 and GATE-FILE-02 are
  FA-independent (P3d cross-Part notes landed). No M0–M2 item depends on FA.
- **§26.5 VOI worked example.** Recomputed:
  - EV(FID now) = 31.5; EVPI = 67.5;
  - P("high") = 0.54, P(high | "high") = 0.9167, EV = 152.5;
  - P(high | "low") = 0.1196, EV = −110.5;
  - EVSI = 82.35 − 31.5 = 50.85;
  - the accuracy flip is at 104/166.5 = 0.6246; the prior flip is at p = 0.8824.

  All match the plan.
- **§26.7 and §47.8 EBB posture.** Both state the no-collection default with probes included. §47.8's GTN arithmetic
  checks: 4,197 days, ⌈4,197/30⌉ = 140 requests, about 3.5 MB per 30-day response, 0.36–0.49 GB. So does §47.4's
  0.35% (5/1,440).
- **§28.2 NGA §4/§7, tariff and SRC rows.** These were added in round 1. They are consistent with 154.207, 341.2(b),
  342.3, 157.14/157.18 and 191.23/191.25/195.55/195.56 as the plan quotes them. Their fetch coverage is the defect
  in change 03, not their content.
- **§50.3 heat arithmetic.**
  - Viking's margin: 1 − 0.80/0.8066 = 0.82%, giving 37.19 GJ/10³m³.
  - GTN's needed heat content: 0.80/0.784 × 37.80 = 38.57.
  - T1: 0.8066 × 0.9918 = 0.79999.

  All check.
- **§48.7.** 79,400 × 37.80 / 1.055056 = 2,844,702 MMBtu/d against the plan's 2,844,688, a 5 ppm difference that is
  probably rounding in the CER figure. The "within 0.2%" claim holds (0.197%). No change.
- **§44.3 `tailboard reportability check` registry request (P3c disposition).** §44.3 lists only cross-cutting verbs
  and defers domain verbs to their sections. §23.11 carries the "event or condition" wording, so no registry row is
  owed.
- **§22.13 terminal-value paragraph.** I considered cutting it as a restatement of D-24 and §33.4. I kept it: its
  integrity-specific content (open 180-day, response-class, `OB-REMLIFE50` and alternate-schedule clocks keep their
  deadlines) is not stated elsewhere.
- **§27.9 diligence twin.** It already joins the target's PHMSA public integrity profile, incidents and open dockets,
  and forbids modelled numbers as diligence. No gap within my lens beyond change 03's conditions feed.

## Cross-Part notes

- **cod1 (P7, P8):**
  - Change 10's bead homes: KA-HOOP-06 → BD-167, KA-CON-02 → BD-168, KA-BLOW-02 → BD-166, GATE-BLOW-02 → BD-165.
  - Change 03 edits BD-165's scope cell.
  - §52.3 row GATE-HOOP-GEN-01 also cites "(D-25)" for the generator. It should cite D-33, as in change 07.
- **agy1 (Part V):**
  - Change 01 edits §42.3's `fpline-dealroom` row.
  - The verb registry needs no change for change 04: the new OB ids are `obligations.toml` rows read by
    `company agenda show`.
- **cc1 (P3b):** change 18's last two hunks are in §16–§17.

