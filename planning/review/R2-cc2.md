# R2-cc2: review round 2, Part III §20–§28 and Part VI

Reviewer: `cc2` (Claude subagent). Scope: Part III §20–§28 (plan lines 6344–9693) and Part VI (12958–14167), read in
full. I also read Part 0, Appendix H, `PLAN_SPINE.md` §D, `PLAN_SPINE_D_B7_FINAL.md`, `PLAN_SPINE_D_R1_STATS.md`,
`R1-dispositions-P3b/P3c/P3d/P6.md` and `R1-sync-report.md`.

Line numbers refer to `COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md` as reassembled on 2026-11-28. In every diff, each
`-` line and each unchanged context line (leading space) was checked verbatim against that file with grep before this
file was written. No new FACT is introduced. Where a hunk restates a FACT, it is already verified in the plan
(§23.9's eCFR T49@2026-11-12 reading), and the hunk cites that.

**The key question was what still blocks agents from running integrity, capital and regulatory work end to end.**
Three mechanisms break the chain as written:
- The decision records that close the integrity-to-recovery and abandonment workflows (`igp_`, `abn_`) and the
  acquisition crate are placed in milestones that FINAL D-12 does not allow. WF-03, WF-07 and WF-09 then promise
  M4 work that the record and crate tables put at M5 or M6 (01).
- The capital program can "fund or defer" integrity capex, but it does not import the floor's action IDs. KILL-HOOP-1
  is not re-run when the capital, recovery or crew-scheduling code changes (02).
- The one fetcher allowed to read the eCFR pins 7 CFR parts. The plan cites more than 20, and round 1 added several
  of them (§28.2's NGA §4/§7 and tariff rows), so GATE-REG-01 and the pending-rule watch cannot cover them (03).

The rest of the list is mostly defects that round 1's integration left behind: stale pointers, a missed stop-rule
sweep, an amendment (AM-09) not carried into §25, and register retags not carried back to their owning sections.

| # | Title | Category | Confidence |
|---|---|---|---|
| 01 | Decision records, crates and renderers placed at M5/M6 against FINAL D-12 and WF-03/07/09 | correctness | high |
| 02 | Bind the capital program to the floor's action IDs and widen KILL-HOOP-1's CI trigger | robustness | high |
| 03 | Derive the eCFR pin set and the rule watch from `reg_citations.toml`; register the CER conditions feed | robustness | high |
| 04 | Make §23.9's reporting clocks durable obligations and put incident and accident reports on the §28 calendar | feature | high |
| 05 | §25.1 still has the withdrawn stop rule (missed by sync row 56) | correctness | high |
| 06 | §25.12 checks terminal value on two reset fixtures; AM-09 requires three and forbids the replay reading | correctness | high |
| 07 | Part VI integrity-calibration rows: wrong milestone (M3), wrong decision (D-25) and superseded pass (B6) | correctness | high |
| 08 | §20.5 still puts GATE-CRYO-01 at M1 after the OPEN-DLV-12 retag to M4 | correctness | high |
| 09 | §20.2 points storage physics and PAL backing at §21 (integrity), and storage safety at §22, which has no 192.12 rows | correctness | high |
| 10 | Home KA-HOOP-06, KA-CON-02 and KA-BLOW-02 in their owning sections' milestone text (OPEN-DLV-12) | robustness | medium |
| 11 | Continuation K: §22.9 adds a reassessment cycle that FINAL D-24 and §22.13 do not | correctness | medium |
| 12 | OPEN-SAFE-1's "Spine wording still to be amended" is a precedence hole; state what binds | correctness | medium |
| 13 | `ebb.ioc`: read every host's terms by M0, pin the fixture hosts, and stop calling NBPL's M1 data "history" | robustness | medium |
| 14 | Appendix H.2 calls the 191.3 property-damage thresholds "penalty amounts" | correctness | high |
| 15 | OPEN-SAFE-4 is resolved by §42.3 but still listed as open | cut/merge | high |
| 16 | Cut §28.2's duplicate Subpart W status paragraph; point to §24.2 and J.7 | cut/merge | medium |
| 17 | OPEN-DATA-1's resolution omits the owner-approval condition of FINAL D-13 | correctness | high |
| 18 | Five parentheses closed by a full stop (`(§7.6.`), the class sync row 115 fixed once | correctness | high |
| 19 | §26.3's `igp_` row lists four of RecoveryLink's five fields | correctness | high |

The checked nulls are after change 19.

---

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

## R2-cc2-03 · Derive the eCFR pin set and the rule watch from `reg_citations.toml`; register the CER conditions feed

**Sections:** §47.9 (`reg.ecfr`, `cer.opendata`), §57.4 BD-165 (Part VIII). §28.2, §24.2, §27.4 and §25.4 depend on
this change.

**Analysis.**
- D-27 and §46's crate rule allow network I/O only in `fplined --role harvester`, and the harvester register (§47.9)
  is what gets fetched. `reg.ecfr` pins "18 CFR 260, 284, 342, 388; 49 CFR 191, 192, 195". It is the only fetcher
  for GATE-REG-01's quote check, KA-DATA-01 and GATE-REG-02.
- The plan cites many other parts as load-bearing. A grep of the plan finds:
  - 18 CFR 1c.1, 154 (25 section cites), 157 (31), 201 and 352 (the chart files), 341, 343.2, 346, 357 (10), 358
    (74), 380.4 and 385;
  - 40 CFR 60, 98 and 121.6;
  - 17 CFR 244;
  - 49 CFR 190.233.
- Round 1 added §28.2's NGA §4 (Part 154), §7 (Part 157) and tariff (Parts 341, 342, 346) rows. Its text says "IW-08
  re-verifies editions" and "GATE-REG-01 re-verifies each cited edition before a renderer ships". No harvester fetches
  those parts.
- The pending-rule watch disagrees with the pin set. BD-165 polls 49 CFR 191/192/195/199, 18 CFR 284/342/343/358 and
  40 CFR 60/98: it adds four parts `reg.ecfr` does not pin and omits 260 and 388, which `reg.ecfr` does pin.
  GATE-BLOW-02 (40 CFR 60/98) is "an instance of GATE-REG-02", but `reg.ecfr` has no Title 40 at all.
- Round 1 also added CER's project-condition dataset (§46.11, read 2026-11-28) for §27.9's diligence twin. The
  `cer.opendata` row does not list it, so INV-DATA-03 ("the tables are rendered from" `sources.toml`) and the
  diligence twin have no registered feed.

**Rationale.**
- Three hand-kept lists of regulated parts (the `reg.ecfr` row, BD-165 and the citations themselves) will keep
  drifting.
- The fix is one derived set. `reg.ecfr` pins every part named in `registries/reg_citations.toml`, and the watch polls
  the same set.
- GATE-REG-01 then fails any citation whose part has no pinned edition. This also turns a future round's omission into
  a build failure instead of a silent gap.
- Regulatory work end to end (tariff filings, certificates, abandonment, SRC and emissions) needs the text it cites
  to be current.

```diff
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ §47.9 harvester register (l.13496) @@
-| `reg.ecfr` | eCFR XML via the versioner API, pinned editions: 18 CFR 260, 284, 342, 388; 49 CFR 191, 192, 195; Federal Register NPRMs on cited parts (PHMSA-2025-0019) | Weekly (OB-REGWATCH) | M0 | KA-DATA-01, GATE-REG-01 quote check (M0); GATE-REG-02 watch (M1) (IW-08) | none |
+| `reg.ecfr` | eCFR XML via the versioner API: a pinned edition of every CFR part named in `registries/reg_citations.toml`, derived from that registry, never listed by hand (at this draft 17 CFR 244; 18 CFR 1c, 154, 157, 201, 260, 284, 341, 342, 343, 346, 352, 357, 358, 380, 385, 388; 40 CFR 60, 98, 121; 49 CFR 190, 191, 192, 195, 199); Federal Register NPRMs on the same set (PHMSA-2025-0019) | Weekly (OB-REGWATCH) | M0 | KA-DATA-01, GATE-REG-01 quote check (M0), which fails any citation whose part has no pinned edition; GATE-REG-02 and GATE-BLOW-02 watch (M1) (IW-08) | none |
@@ §47.9 harvester register (l.13499) @@
-| `cer.opendata` | Throughput and capacity (all files), apportionment, incidents, tolls, financials, attributes | Daily check; every quarterly update archived (overwritten in place) | Week 1 | KA-RB-03 and BoundaryCoverage (M0); reality lane (M2) | OGL attribution |
+| `cer.opendata` | Throughput and capacity (all files), apportionment, incidents, tolls, financials, attributes; project condition status (`conditions.csv`, after source qualification and its first CSV fixture, §46.11) | Daily check; every quarterly update archived (overwritten in place); conditions daily | Week 1 | KA-RB-03 and BoundaryCoverage (M0); reality lane (M2); §27.9 diligence twin's condition table (M4) | OGL attribution |
@@ §57.4 BD-165 (l.16607), first cells only; the rest of the row is unchanged @@
-| BD-165 | Pending-rule watch OB-REGWATCH (IW-08): Federal Register API polling for 49 CFR 191/192/195/199, 18 CFR 284/342/343/358 and 40 CFR 60/98, and `fpline legal regtext list --pending` | task | WP-09 | BD-066, BD-028 | GATE-REG-02: a staged-effective amendment injected into a fixture edition of 192.933 and 192.714 turns every dependent `RegimeRow`, refusal hint and KA tolerance `stale` (flagged for review) within one watch cycle; publication, effective and compliance dates replay exactly; stored classes are never edited, and re-evaluations append receipts | PHMSA-2025-0019 (the 2025 ANPRM, 90 FR 21715, and the NPRM) is pending, so the floor must notice when its text moves. |
+| BD-165 | Pending-rule watch OB-REGWATCH (IW-08): Federal Register API polling for every CFR part in `registries/reg_citations.toml`, the same derived set `reg.ecfr` pins (§47.9), and `fpline legal regtext list --pending` | task | WP-09 | BD-066, BD-028 | GATE-REG-02: a staged-effective amendment injected into a fixture edition of 192.933 and 192.714 turns every dependent `RegimeRow`, refusal hint and KA tolerance `stale` (flagged for review) within one watch cycle; publication, effective and compliance dates replay exactly; stored classes are never edited, and re-evaluations append receipts; a citation added to a part outside the watched set fails GATE-REG-01 | PHMSA-2025-0019 (the 2025 ANPRM, 90 FR 21715, and the NPRM) is pending, so the floor must notice when its text moves. |
```

**Confidence:** high. **Category:** robustness.

---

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

## R2-cc2-07 · Part VI integrity-calibration rows: wrong milestone (M3), wrong decision (D-25) and superseded pass (B6)

**Sections:** §47.9 (`phmsa.files`), §49.6, §49.10, §50.5.

**Analysis.**
- The integrity generator's gates are M4 everywhere they are owned: §21.15 ("M4: the defect generator,
  GATE-HOOP-GEN-01"), §22.15 ("M4: … GEN-02"), §52.3 (both rows M4), WP-26 and BD-219. Part VI says M3 three times
  (§47.9 `phmsa.files`, §49.10, §50.5). A reader planning the M3 Survey deliverables would schedule calibration work
  for a gate that does not run until M4.
- §49.6 cites "(D-25 as amended, OPEN-SAFE-1)" and "(GATE-HOOP-GEN-01; D-25)". FINAL puts GEN-01 under **D-33**
  (`PLAN_SPINE_D_B7_FINAL.md` line 296, under "## D-33"). "D-25 as amended" is AM-06's hazard compensator, a
  different mechanism.
- §49.10 says the pass is "As B6 §7.2". B6's GEN-02 left 0.2 ≤ τ < 0.6 undefined and was superseded twice: by FINAL
  (C-16 in §52.5) and by R1 AM-12 (frozen claim roster, smallest compatible τ). §49.6 itself already cites AM-12, so
  the table contradicts its own section.
- §49.10 also says "Owned by §22", but GEN-01 is §21's (§21.14) and GEN-02 is §22's.

```diff
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ §47.9 harvester register (l.13500) @@
-| `phmsa.files` | OPID list, NPMS county mileage (M0); annual reports, incidents, flagged file (M1); enforcement TXT (M1) | Monthly | M0 / M1 | GATE-NET-XWALK-01 (M0); GATE-GIRTH-PUB-01 (M2); GATE-HOOP-GEN-01 (M3) | Manual download for the blocked host |
+| `phmsa.files` | OPID list, NPMS county mileage (M0); annual reports, incidents, flagged file (M1); enforcement TXT (M1) | Monthly | M0 / M1 | GATE-NET-XWALK-01 (M0); GATE-GIRTH-PUB-01 (M2); GATE-HOOP-GEN-01 (M4) | Manual download for the blocked host |
@@ §49.6 calibration (l.13842–13845) @@
-and λ₀, a, b and the dig rule of a scripted national-practice operator are solved jointly (D-25 as amended,
-OPEN-SAFE-1), so the generator and the policy together reproduce the 2025 Part F marginals of 0.247
+and λ₀, a, b and the dig rule of a scripted national-practice operator are solved jointly (D-33 GEN-01 with
+OPEN-SAFE-1's joint calibration), so the generator and the policy together reproduce the 2025 Part F marginals of 0.247
 excavations, 0.138 repairs and 0.0031 immediate conditions per tool-mile within ±30%, and the accident pressure /
-MOP p50 of 0.83 within ±0.05 (GATE-HOOP-GEN-01; D-25) [FACT for the targets; B6 Q2, Q9]. On a frozen claim roster of ≥ 5
+MOP p50 of 0.83 within ±0.05 (GATE-HOOP-GEN-01; D-33) [FACT for the targets; B6 Q2, Q9]. On a frozen claim roster of ≥ 5
@@ §49.10 tests (l.13899) @@
-| GATE-HOOP-GEN-01 / -02 | Owned by §22; Survey supplies the calibration targets | As B6 §7.2 | M3 |
+| GATE-HOOP-GEN-01 / -02 | Owned by §21.14 (GEN-01) and §22.15 (GEN-02); Survey supplies the calibration targets | As the owning rows (D-33; GEN-02 as amended by R1 AM-12) | M4 |
@@ §50.5 calibration targets (l.13998) @@
-| Integrity marginals | PHMSA Part F 2025 rates; accident/MOP p50 0.83 | ±30%; ±0.05 (GATE-HOOP-GEN-01) | Hoop | M3 |
+| Integrity marginals | PHMSA Part F 2025 rates; accident/MOP p50 0.83 | ±30%; ±0.05 (GATE-HOOP-GEN-01) | Girth and Hoop | M4 (targets frozen earlier; collection may precede use, D-12) |
```

**Confidence:** high. **Category:** correctness.

---

## R2-cc2-08 · §20.5 still puts GATE-CRYO-01 at M1 after the OPEN-DLV-12 retag to M4

**Sections:** §20.5. Read against §52.3 and OPEN-DLV-12 (§54).

**Analysis.**
- OPEN-DLV-12's resolution retagged "KA-STOR-01, -02, KA-CRYO-01 and GATE-CRYO-01 at M4". §52.3 now reads "M4,
  synthetic and Alliance (BD-222; no M1 bead builds Cryo)", and §42.3 starts `fpline-cryo` at M4.
- The owning section was not updated: §20.5 still says GATE-CRYO-01 "closes the plant balance on synthetic plants
  (M1)". That is the round-2 class "a pointer to a section that no longer says what is claimed".
- GATE-GATE-01's two-way tag check will flag the disagreement. Until then, a reader of §20 will expect an M1 Cryo
  deliverable that no bead builds.
- GATE-STOR-01 has no milestone in §20.5 at all, although BD-222 places it at M4.

```diff
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ §20.5 gates and milestones (l.6472–6477) @@
-day, exact. Gates [TARGET]: **GATE-STOR-01** closes Form 2 p.220 and EIA-191 inventory balances for 3 fields to
-reported precision; **GATE-CRYO-01** closes the plant balance on synthetic plants (M1) and on one Alliance/Aux Sable
-case for SYS-GAS-1 (M4).
+day, exact. Gates [TARGET]: **GATE-STOR-01** closes Form 2 p.220 and EIA-191 inventory balances for 3 fields to
+reported precision (M4); **GATE-CRYO-01** closes the plant balance on synthetic plants and on one Alliance/Aux Sable
+case for SYS-GAS-1 (M4; no M1 bead builds Cryo, OPEN-DLV-12). KA-STOR-01, -02 and KA-CRYO-01 are M4 (BD-222).
 
 Milestones: M1, a synthetic storage `cr_`; M4, scoped storage and PAL, G&P elections and Alliance processing (D-39
```

**Confidence:** high. **Category:** correctness.

---

## R2-cc2-09 · §20.2 points storage physics and PAL backing at §21 (integrity), and storage safety at §22, which has no 192.12 rows

**Sections:** §20.2. Read against §13.12 and §22.

**Analysis.**
- §21 is Pigtrap and Girth (integrity evidence).
- §13.12 is "The storage hydraulics hook". It says Linepack supplies the line-side pressure and that "Reservoir
  dynamics are Cushion's (a tank or p/Z material-balance model) … Linepack never models the reservoir".
- So "The physics is §21's" is wrong twice: the reservoir model is Cushion's own, and the line coupling is §13's.
  "Their physical backing is linepack or storage, a Claim from §21" is wrong the same way.
- "The safety content is §22's" points to a section that never mentions 192.12, API RP 1170 or RP 1171. The only
  192.12 references are in §20 and Appendix J.
- These pointers are what an agent follows. Following them leads to an integrity ledger and a risk chapter with no
  storage content.

```diff
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ §20.2 inventory and ratchets (l.6378) @@
-The physics is §21's. Cushion checks each schedule against its filed ratchets and the aggregate against the field's
+The reservoir model is Cushion's own, and the line-side coupling is Linepack's `StorageLink` (§13.12). Cushion checks each schedule against its filed ratchets and the aggregate against the field's
@@ §20.2 PAL (l.6393–6394) @@
 practicable (284.12(b)(2)(iii) [V-eCFR]). PAL balances are positions (§17.3.5). Their physical backing is linepack or
-storage, a Claim from §21.
+storage, a Claim from Linepack (§13) or Cushion's field model (§20.2).
```

The "safety content is §22's" sentence is replaced in R2-cc2-04's §20.2 hunk.

**Confidence:** high. **Category:** correctness.

---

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

## R2-cc2-13 · `ebb.ioc`: read every host's terms by M0, pin the fixture hosts, and stop calling NBPL's M1 data "history"

**Sections:** §47.9 (`ebb.ioc`), §50.4 (NBPL row). Read against §46.4, §47.5, §49.7, FINAL D-11 and D-13.

**Analysis.**
- FINAL D-13 makes the 284.13(c) customer index "a distinct snapshot source that can seed CapacityRight when
  obtainable under D-11", so `ebb.ioc` is lawful under the no-collection default. Its hosts, though, are EBBs with the
  same terms problems as the archive:
  - Viking's Trellis has "unread terms: `automated_access` is `unknown`, so no plan exists until a reading is
    recorded (FPLINE-REF-340)" (§47.5).
  - Alliance's informational postings render by script with "content not enumerated" (§46.4).
  - NBPL's eConnects downloads "did not render to a plain fetch".
- Only GTN (TC PLUS, terms `silent`, index fetched with 200) and Northern Natural (read by B7) are known to work
  without a key, and Northern Natural is not on the `ebb.ioc` list.
- The `ebb.archive` row reads terms "from M0", but `ebb.ioc` has no terms step, although it feeds the M1
  `CapacityRight` pilot (FINAL D-12 M1).
- §50.4 tags NBPL "M1 (`CapacityRight` history)". A posted index gives only the current quarter, and §49.7 says
  "history accrues from the M1 quarterly snapshots", so at M1 there is one snapshot, not a history.

**Rationale.** M1 is the first milestone that seeds the contract book from public data, and the gym's whole commercial
lane rests on it. Naming the hosts that work, reading terms at M0, and recording unavailable hosts as `refused` gaps
keeps the M1 pilot from silently waiting on an unread Trellis page.

```diff
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ §47.9 harvester register (l.13498) @@
-| `ebb.ioc` | Posted 284.13(c) indexes: Alliance, Viking, GTN, NBPL | Quarterly (first business day) | M1 | `CapacityRight` and `PositionEvent` starter (M1, D-11); §49.7; NBPL recontracting (D-38) | none (no key; OPEN-DLV-6 resolved) |
+| `ebb.ioc` | Posted 284.13(c) indexes: Alliance, Viking, GTN, NBPL; Northern Natural (read by B7) as a pinned fixture | Quarterly (first business day) | Terms read per host by M0 (INV-DATA-02); collection M1 | `CapacityRight` and `PositionEvent` starter (M1, D-11); §49.7; NBPL recontracting (D-38) | none (no key; OPEN-DLV-6 resolved). A host whose `automated_access` is `unknown` (Viking's Trellis, §47.5) or whose index renders only by script yields no plan and a recorded `refused` gap. The M1 pilot's acceptance runs on hosts already read (GTN, Northern Natural) and never waits on the others |
@@ §50.4 first systems (l.13978) @@
-| Demoted | NBPL (C000626) | Monchy 13.0–22.2%; 0/12 quarters | Historical recontracting and 549B position-event case (D-38); capacity conflict ΔE-B5-1 | `ebb.ioc`, `ebb.archive` (P04 C1 test) | M1 (`CapacityRight` history) |
+| Demoted | NBPL (C000626) | Monchy 13.0–22.2%; 0/12 quarters | Historical recontracting and 549B position-event case (D-38); capacity conflict ΔE-B5-1 | `ebb.ioc`, `ebb.archive` (P04 C1 test) | M1 (current `CapacityRight` snapshot, if its host's terms clear; quarterly history accrues from M1, §49.7) |
```

**Confidence:** medium. **Category:** robustness.

---

## R2-cc2-14 · Appendix H.2 calls the 191.3 property-damage thresholds "penalty amounts"

**Sections:** Appendix H.2. Read against §23.9.

**Analysis.**
- H.2's change list says "Reporting clocks and penalty amounts were checked against the eCFR and PHMSA's 2026 notice".
- The amounts checked in §23.9 ($149,700 and $153,600) are the inflation-adjusted **property-damage reporting
  thresholds** of 191.3's incident definition. They come from PHMSA's "2026 Property Damage Reporting Threshold
  Inflation Adjustment", as §23.9 and the P3c disposition both state.
- The plan checks and models no civil-penalty amount anywhere. There is no 49 CFR 190.223 citation, and D-23 rules
  out fines.
- H is the record later rounds trust for "what was verified". A reader would conclude that penalty exposure has been
  checked and is priced, and it is not.

```diff
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ Appendix H.2 (l.17982–17983) @@
-- **Part III-C, §23.9.** Reporting clocks and penalty amounts were checked against the eCFR and PHMSA's 2026
-  notice.
+- **Part III-C, §23.9.** Reporting clocks and the 191.3 property-damage reporting thresholds were checked against
+  the eCFR and PHMSA's 2026 notice. No civil-penalty amount was checked; the plan models none (D-23).
```

**Confidence:** high. **Category:** correctness.

---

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

## R2-cc2-17 · OPEN-DATA-1's resolution omits the owner-approval condition of FINAL D-13

**Sections:** §46.14. §46.4 and §47.8 are already correct.

**Analysis.**
- Round 1 withdrew the lead's "bounded forward probe" (H.3) and rewrote §46.4, §47.4 and §47.8 to "no collection,
  probes included" until `OPEN-EBB-HARVEST` is approved.
- §46.14 still records "OPEN-DATA-1 (resolved) by B7's D-13 and MOR C008/C093: backfill first, retention measured per
  dataset". Read alone, that sounds like a standing instruction to backfill.
- I grepped the plan for every other "probe", "backfill first" and "bounded" phrasing. This line is the last one
  without the approval condition.

```diff
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ §46.14 (l.13297) @@
-**OPEN-DATA-1 (resolved)** by B7's D-13 and MOR C008/C093: backfill first, retention measured per dataset (§47.8).
+**OPEN-DATA-1 (resolved)** by B7's D-13 and MOR C008/C093: once the owner approves `OPEN-EBB-HARVEST`, backfill
+first, with retention measured per dataset (§47.8); under the D-12 default nothing is collected, probes included.
```

**Confidence:** high. **Category:** correctness.

---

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
