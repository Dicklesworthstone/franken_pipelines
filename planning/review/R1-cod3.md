# Round 1 plan review · cod3

Reviewed Part III §§20–28 and Part VI §§46–50 against Part 0, PLAN_SPINE §D and B7 FINAL v8. Changes are ranked by expected value. Each diff applies to the assembled `COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md` at the assigned baseline. Statutory source links were checked on 2026-11-28 where cited. Worked counterexamples are synthetic.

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

## R1-cod3-03 — Reconcile ambiguous FA commits before retry or fallback

**Sections** §§25.5.1, 25.5.3–25.5.4, §25.10. **Confidence** high. **Category** robustness.

FA entry identity explicitly scopes by book and principal. Identical payload bytes and keys therefore cannot make an operator's fallback safe if the fallback resolves to another principal or book. A timeout also cannot distinguish failed commit, committed-with-lost-response, or commit still in flight. Query the original identity at an authoritative coordinate under the writer fence and verify its digest. Exercise the lost-response case after durable commit, which the current kill-between-dry-run-and-commit test can miss. [Plan §§25.2 row 12 and 25.5.3]

```diff
@@ -8006,3 +8006,4 @@
-2–8. If `fad` is unavailable, an operator or scheduled job feeds the same outbox files to `fa post --intent …
---dry-run` and `fa commit --plan …`; identical bytes and keys mean switching cannot double-post. Agents reach FA
-only through `fa-mcp` on drafts, never through the bridge on trunk. FA is pinned by FA revision, the BLAKE3 of the
+2–8. **[DESIGN]** Before dispatch pin the FA instance, book, principal scope, intent digest, idempotency key and
+expected entry identity in a durable bridge receipt. Fallback uses that same destination and principal scope
+under the writer lease. An unresolved original dispatch fences the slot across both paths. Agents reach FA
+only through `fa-mcp` on drafts, never through the bridge on trunk. FA is pinned by FA revision, the BLAKE3 of the
@@ -8021,1 +8022,1 @@
-            │ timeout     ─▶ Indeterminate ─reconcile by key─▶ Committed | Planned
+            │ lost outcome ─▶ Indeterminate ─writer-fenced reconciliation─▶ Committed | Planned | Indeterminate
@@ -8058,1 +8059,1 @@
-| FA-ACC-PL-17 | Differential: shadow folds against FA folds on the same outbox, over 50 sampled episodes | Every register equal to the cent |
+| FA-ACC-PL-17 | Differential: shadow folds against FA folds on the same outbox, over 50 sampled episodes. Inject lost replies after durable commit, concurrent recovery, a late commit after timeout and a fallback principal mismatch | Every register equal to the cent. Reconcile the exact identity and digest to the durable entry and certificate. Replan only after proving absence with the previous writer fenced. Other outcomes remain Indeterminate or conflict. Exactly one authorized commit across both paths |
@@ -8211,1 +8212,1 @@
-| INV-FA-04 | Outbox bytes are identical on the shadow, bridge and fallback paths; switching paths cannot double-post. |
+| INV-FA-04 | The shadow, bridge and fallback use identical outbox bytes. Every real dispatch and reconciliation binds the original FA instance, book, principal scope, key and digest. A distinct scope or unresolved in-flight commit cannot release a second posting. |
```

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

## R1-cod3-06 — Make capital recovery actions share the same information

**Sections** §§27.8, 27.10, 27.12–27.13. **Confidence** high. **Category** correctness.

“Recourse per scenario” can give the manager knowledge of which permit or cost shock is coming. In a symmetric two-demand-state fixture, early commitment to either of two projects yields zero expected value if the matched payoff is +10 and the other is −10. An unrestricted leaf solve prints +10 by choosing the matching project every time. That solve is a relaxation, not a program value. The current CVaR line also switches between value and loss without fixing the direction, and a discrete portfolio can move discontinuously when a KPI floor changes. Publish finite re-solves or explicitly labeled relaxation prices.

```diff
@@ -8879,5 +8879,8 @@
-**Optimization.** Maximize E[ΔPV_owner,after-reset per unit] subject to budget, a liquidity floor, the leverage
-covenant (hard, because breaching it is a real harm), a coverage floor, stage-gate recourse per scenario, and
-CVaR_α(ΔPV) ≥ τ via Rockafellar–Uryasev: CVaR_α = min_η {η + (1/((1 − α)·S))·Σ_s max(0, L_s − η)} over S scenarios
-with losses L_s. The solver is a MILP to ≤0.5% gap, with a greedy-plus-Lagrangian fallback that reports its gap
-[TARGET, after MP §23.3]. The **scenario index** draws jointly Henry Hub and basis by hub, NGL and crude prices,
+**Optimization [DESIGN].** Maximize E[ΔPV_owner,after-reset per unit] under mandatory floor actions, dated cash
+and financing availability, liquidity and legal covenants. Index each stage decision by observable history and
+state available at that stage. Scenarios with the same information history share a decision until an observation
+distinguishes them. Put the upper-tail constraint on losses L_s = −ΔPV_s with normalized scenario weights w_s:
+η + Σ_s w_s·z_s/(1−α) ≤ loss_budget, z_s ≥ L_s−η, z_s ≥ 0. Test the sign and unequal-weight tail by enumeration.
+Target a certified ≤0.5% MILP gap. A time-limited or greedy fallback may show a feasible incumbent and a separately
+certified bound where available. An unrestricted leaf solve is labeled a perfect-information relaxation.
+The **scenario index** draws jointly Henry Hub and basis by hub, NGL and crude prices,
@@ -8888,2 +8891,3 @@
-published duals, so a board reads "holding coverage ≥ 1.2× costs $Y of E[PV]"; a Goodhart alarm fires when a KPI's
-shadow price exceeds 5% of program E[PV] [TARGET, after MP §23.6]. ROIC and return on rate base penalize
+published sensitivity re-solves at named KPI levels, so a board sees changes in feasible project selection,
+objective and gap. Any convex-relaxation dual carries its relaxation label. Trigger the KPI review on a measured
+finite objective loss above 5% of program E[PV] [TARGET, after MP §23.6]. ROIC and return on rate base penalize
@@ -8940,1 +8944,1 @@
-| `CapitalProgram` (`cpg_`) | candidates, budget, floors, covenants, CVaR constraint, KPI duals, selection frequency | `fpline-openseason` |
+| `CapitalProgram` (`cpg_`) | candidates, scenario information sets, dated budgets, floors, covenants, loss CVaR, KPI sensitivities, selection frequency | `fpline-openseason` |
@@ -8975,1 +8979,1 @@
-`openseason program run` (portfolio, KPI duals, selection frequency), `fpline dealroom case register` (prepare;
+`openseason program run` (portfolio, feasible incumbent, bound, KPI sensitivities, selection frequency), `fpline dealroom case register` (prepare;
@@ -8999,1 +9003,1 @@
-| KA-CAPX-03 | Brute-force parity of the program on ≤20 binaries | exact | M4 |
+| KA-CAPX-03 | Brute-force parity on ≤20 binaries, including two leaves sharing a pre-signal decision, mandatory spend, and a discrete KPI sensitivity jump | Exact feasible value and actions. Perfect-information substitution fails the fixture | M4 |
```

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

## R1-cod3-08 — Value information using executable, delayed follow-up

**Sections** §§26.5, 26.13. **Confidence** high. **Category** changed-feature.

The maximum of noisy inner averages inflates EVSI. Under a null signal and two equal actions with estimates independently ±1, their estimated maximum averages +0.5 even though the best decision under either signal is worth zero. Cross-fitting action selection and payoff removes that source of optimism for the selected policy, though a poorly learned policy can still understate the attainable benefit. A binding open season also changes commercial positions. The example remains a known answer if interpreted as a pure signal. A real staged policy needs to price the commitments it creates and the options lost during delay.

```diff
@@ -8451,5 +8451,7 @@
-U is owner-captured PV after the expected reset, computed term by term from the `cat_` attributions. The estimator
-runs nested Monte Carlo with common random numbers and control variates, reports its Monte Carlo standard error, and
-reports `VoiStatus ∈ {Positive, Negative, Indeterminate{se}}`, where `Indeterminate` means the sign of net VOI (VOI
-− cost − delay value) is unresolved at 2·SE. Closed forms (local, or `fs-voi` once qualified under D-28) are used
-only on Gaussian sub-problems, labelled.
+U is owner-captured PV after the expected reset from `cat_` attributions. The displayed formula is for a pure
+signal with unchanged feasible actions and timing. For a staged option, model the signal likelihood, arrival
+time, fees, any contractual commitments and the lawful alternatives then still available. Compare deployable
+policies from the same anchor, using exact enumeration where feasible. In simulation choose follow-up actions
+on training draws and estimate paired payoffs on independent evaluation draws with common exogenous events.
+Report net value, paired SE, and a selection/optimization gap or upper bound when claiming optimal EVSI.
+Use Indeterminate when the qualified bounds straddle zero or a material transition is unsupported.
@@ -8461,5 +8463,4 @@
-**Two checks run first.** (1) *Zero-VOI:* if no test outcome can flip the decision, VOI = 0 and the engine says "no
-test result changes the choice"; an open season's EVSI is zero when a foundation shipper already anchors the project
-(B3 §8.3). (2) *Capture:* information that only moves shipper value has zero owner VOI. On a pipeline with a fuel and
-LAUF tracker a check meter's owner VOI is about zero, because the tracker passes the bias to shippers (B3 §1 #2,
-#25); its system VOI goes in the system column.
+**Two checks run first [DESIGN].** Establish zero gross information value only if a common action is optimal
+for all supported signals and its payoff, availability and timing convention are unchanged. For an anchored
+project, include sizing, term and phase choices before applying this test. Allocate owner and shipper effects
+using each tariff's actual retention, timing and true-up terms. Omit unsupported capture from owner value.
@@ -8474,1 +8475,1 @@
-0.45 × 150 = $31.5M, so the default is to build; EVPI = $67.5M. A binding season reveals demand with 90% accuracy
+0.45 × 150 = $31.5M, so the default is to build; EVPI = $67.5M. An illustrative pure signal reveals demand with 90% accuracy
@@ -8658,1 +8659,1 @@
-| GATE-DEC-02 | The MC VOI estimator recovers the closed-form EVSI of K discrete problems: χ² test of the K standardized deviations of 100-seed means at α = 0.01 (a per-seed 2·SE rule would pass an unbiased estimator with probability 0.0095, MP §22.7) | pass | M1 |
+| GATE-DEC-02 | Enumerable discrete cases include a null signal with near ties, asymmetric test error, and a response arriving after an alternative expires | Recover the oracle within preregistered error bounds. An optimistic in-sample maximum and an infeasible deferred action both fail | M1 |
```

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

## R1-cod3-10 — Test filing semantics with an independent reader

**Sections** §§28.3, 28.6, 28.9–28.10. **Confidence** high. **Category** robustness.

A shared concept map is good implementation reuse and a weak oracle. Suppose the map collapses two typed station members into the same display label or drops one nil fact. Ingest and render can agree on the damaged representation. Keep the round trip as a diagnostic and qualify against independently extracted facts plus the applicable FERC packages and validation rules. Make the agent's external artifact the watermarked review draft. Keep machine instances in local validation or simulation so an export cannot shed the draft context. [FERC eForms Refresh, Taxonomy History and local test tooling](https://www.ferc.gov/filing-forms/eforms-refresh)

```diff
@@ -9161,4 +9161,5 @@
-(form, page, line, column) to an XBRL element with its context dimensions. Survey's ingest uses it to turn filings
-into FilingFacts; Stamp uses it to turn drafts into XBRL instances. A round trip is then a test: filing →
-FilingFacts → render → XBRL must reproduce the filed facts exactly (GATE-FILE-01). Separate ingest and render maps
-were rejected because they would drift silently with each annual taxonomy change. A new taxonomy fails closed:
+(form, page, line, column) to an XBRL element with its context dimensions. Use it for Survey ingest and Stamp's
+local validation and gym instances. Pin applicable taxonomy, presentation, rendering and validation packages
+per form, period and submission. Reconcile each path to an independently extracted oracle with raw concept,
+entity, period, complete axis membership, unit, decimals, nil and footnote relations. Preserve source duplicates
+with their original locators and handle conflicts explicitly. A new taxonomy fails closed:
@@ -9222,1 +9223,1 @@
-FilingFacts), `stamp xbrl run` (a validated instance), `stamp act register` (a `dsa_`; admin, the human filer's verb
+FilingFacts), `stamp xbrl run` (local validation result or a gym-only instance), `stamp act register` (a `dsa_`; admin, the human filer's verb
@@ -9240,1 +9241,1 @@
-| GATE-FILE-01 | XBRL round trip for 20 Form 2 and 20 Form 6 filings | exact | M1 |
+| GATE-FILE-01 | Independent fact census and applicable offline FERC validation for the frozen 20 Form 2 and 20 Form 6 filings, including typed-axis, decimals, nil, duplicate and footnote fixtures | Exact fact census. Report validator discrepancies and require detection of mutations shared by ingest and render. Retain round-trip replay as a diagnostic | M1 |
```

## R1-cod3-11 — Qualify RegCo filings without a dependency on FA

**Sections** §§25.1, 25.14, 28.9–28.10. **Confidence** high. **Category** correctness.

KA-FA-05 and GATE-FILE-02 pair the M2 filing exercise with a certified trial balance, although D-12 and D-30 separate RegCo from FA integration. Moreover, a renderer can faithfully reproduce an erroneous trial balance derived by the same candidate. A frozen D-24 event fixture with independently expected lines tests the actual work at M2, including amendments. A paired FA check remains appropriate at the optional integration boundary.

```diff
@@ -8289,1 +8289,1 @@
-| KA-FA-05 | A synthetic company's Form 2 balance sheet and income pages tie to its trial balance | The trial balance itself | M2 |
+| KA-FA-05 | RegCo Form 2 balance sheet and income pages reconcile to the frozen approved domain close and money-only workpapers | Independent expected lines and balances on a synthetic event fixture with a correction | M2, FA-independent |
@@ -9229,1 +9229,2 @@
-and approval burden. A filing that contradicts the certified books is a compliance failure, not a fine (D-23).
+and approval burden. A filing that contradicts the approved simulated close is a compliance failure (D-23).
+FA posting and certification are tested separately when INT-FA-PL-001 qualifies.
@@ -9241,1 +9242,1 @@
-| GATE-FILE-02 | A gym company's Form 2 draft ties to its certified trial balance (KA-FA-05) and passes the year's edit checks | 0 unlisted failures | M2 |
+| GATE-FILE-02 | A RegCo Form 2 draft ties to KA-FA-05's independently expected domain-close lines and passes the year's edit checks. Carry the applicable draft watermark and basis state | Exact lines and 0 unlisted failures | M2 |
```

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

## R1-cod3-14 — Compile a narrow money adapter and admit the full posting workload

**Sections** §§25.4–25.6, 25.10. **Confidence** high. **Category** architecture.

D-30 limits the production bridge to supported money `PostEntry` classes. Reimplementing invoice, accrual, replace, reclass and period state upstream expands the parity surface before FA is required. The count model also assumes a single book and exactly one posting per slot. Overflow, multiple entities, corrections, and reversals break that assumption. Compile deterministic supported money summaries once from the domain close and admit the complete, counted workload. Keep lifecycle verbs in domain history and use the bridge only for qualified journal effects.

```diff
@@ -7987,8 +7987,6 @@
-[DESIGN] The shadow executor implements exactly the subset of FA intents the outbox uses: `PostEntry`, `PostBatch`,
-`Accrue` with an amount input, `Reverse`, `Replace`, `Reclass`, `RecordInvoice`, `RecordBill`, the period controls
-(open, soft-close, close) and trial-balance and register folds. It enforces FA's laws: balance per unit (USD only)
-and per legal entity; leaf-only posting and required dimensions; the period-law matrix (Original refused into
-Closed; Adjusting into Closed needs one approval; R5 §B.6); and derived identity (a duplicate key is a no-op, a
-reused key with different bytes is refused). It is the fast-mode book behind agent observations and the M1–M2 book
-of every synthetic company, and never authoritative: every fold carries `basis_state = ShadowUncertified`. It is
-never a score source (INV-FA-10).
+[DESIGN, D-30] The shadow folds the same supported money `PostEntry` subset compiled by the real bridge.
+Keep open items, estimate changes, reversals, replacement and close policy in Trench's dated domain workpapers.
+The §25.4 intent names describe upstream workflow candidates. Compile their supported journal consequences to
+the qualified posting subset and emit a mapping/refusal record for unsupported operations. Validate balance per
+unit and entity, account/dimension rules, approval and period predicates, and exact idempotency. Agent-visible
+fast folds carry `basis_state = ShadowUncertified`. Owner value comes from sealed domain state (INV-FA-10).
@@ -8096,2 +8094,5 @@
-review readable. Overflow splits deterministically by `cost_center`, then by `product`. A batch whose detail does not
-fold to its summary is refused (FA-INV-12; FPLINE-REF-513).
+review readable. Precompute the stable split manifest and count all child entries, cumulative periods, books, entities,
+bases and correction/reversal reserves against the per-episode cap. Reserve whole posting groups before dispatch.
+Report any partial group as incomplete until its original children reconcile, and withhold the close certificate.
+A batch whose detail does not fold to its summary is refused (FA-INV-12; FPLINE-REF-513). Exercise a multi-book
+episode whose nominal slots fit but whose split and correction workload exceeds the cap.
@@ -8101,4 +8102,4 @@
-Measurement stays open for 6 + 3 months (D-08), so a prior-period adjustment posts as `Replace` in an open period or
-as `Adjusting` with reason `EstimateChange` into a closed one (one approval under FA's period law), never mutating a
-closed month. F-12 is absent, so certified episodes use no TimeEvidence-driven features; the pack mints each
-reversal as its own slot.
+Measurement stays open for 6 + 3 months (D-08). Each approved correction creates a new domain workpaper and
+dedicated slot. Compile reversal and replacement legs for an open period or a supported Adjusting delta for a
+closed period under its approval and effective-date rule. Preserve prior receipts. Keep unsupported corrections
+in the domain ledger with a mapping status. No certified episode uses TimeEvidence-driven features.
@@ -8216,1 +8217,1 @@
-| INV-FA-09 | Closed periods are never mutated; corrections post as `Replace` (open) or `Adjusting EstimateChange` (closed). |
+| INV-FA-09 | An original receipt remains immutable. Each correction compiles a new supported money intent under the applicable period and approval rule, or records the unsupported mapping |
```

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

## R1-cod3-16 — Price a feasible storage policy with inventory continuity

**Sections** §§20.1–20.2, 20.4–20.5. **Confidence** high. **Category** changed-feature.

Re-optimization along fully revealed prices gives a perfect-information upper bound. With a seller choosing today to pay a fixed injection cost and tomorrow's price equally likely to be high or low, the hindsight optimizer injects only in the high state. An agent must decide before seeing tomorrow. An unconstrained ending inventory also lets both policy and LP sell inherited gas as apparent profit. Finally, held rights sum across holders while deliverability is a shared field constraint.

```diff
@@ -6059,4 +6059,6 @@
-**Value.** Intrinsic value is an LP on the forward curve: maximise Σ_d (P_d · (wd_d − inj_d)) − variable costs,
-subject to the ratchets and inventory bounds. Extrinsic value comes from re-optimising along Hub's `MarketDraw` paths
-(INV-MKT-01). Both values go to the capacity holder's column unless the owner holds the capacity or has
-market-based authority with a cited clause (INV-STOR-03).
+**Value [DESIGN].** Optimize intrinsic dispatch on the anchored forward curve with beginning inventory, fuel,
+dated availability, contract and shared field constraints, and an ending inventory return or settlement term.
+Use an LP for compatible ratchets and a piecewise formulation where the tariff requires discrete bands.
+Estimate extrinsic value as the paired gain of an executable policy that re-optimizes only on newly observed
+prices. Retain full-path optimization as a labeled upper bound. Settle park-and-loan returns and inventory
+title at the same horizon. Attribute holder and owner cash to the governing deal terms (INV-STOR-03).
@@ -6113,1 +6115,1 @@
-| INV-STOR-02 | Filed ratchets ≤ the physical deliverability Claim, and scheduled withdrawal ≤ W_max(x) |
+| INV-STOR-02 | Each schedule respects its filed ratchets and aggregate injections and withdrawals respect the field's qualified coupled envelope. Keep a discrepancy if filed rights exceed current physical availability |
@@ -6142,1 +6144,2 @@
-value is spread × min(capacity, ratchets), exact; **KA-CRYO-01**, the DR ethane arithmetic, $6,880 and −$20,120 a
+value is spread × min(capacity, ratchets), exact, with fixed terminal inventory. Add a two-branch pre-price
+commitment case and competing holders at a field limit [TARGET]; **KA-CRYO-01**, the DR ethane arithmetic, $6,880 and −$20,120 a
```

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

## R1-cod3-18 — Bind a heat margin to evidence about heat content

**Sections** §§50.2–50.4, 50.9. **Confidence** high. **Category** correctness.

KA-DATA-09 proposes feeding a scheduled/CER receipt ratio into the heat bound. With a fixed posted heat factor, the ratio can also change because of scheduling versus flow, different metering support, clocks or flow corrections. An apparently perfect ratio cannot identify the heat basis. Keep Viking provisional until matched independent heat evidence bounds the relevant uncertainty. This enforces the existing D-14 test.

```diff
@@ -13455,1 +13455,1 @@
-| KA-DATA-09 | CER versus EBB final-cycle scheduled receipts over 90 days, at Kingsgate (from the backfill) and at Emerson I: ratio, spread, meter independence | Reported with an interval; feeds ε̄ in §50.2 | M3 |
+| KA-DATA-09 | CER versus EBB final-cycle scheduled receipts over 90 days, at Kingsgate and Emerson I where available, plus an independent matched heat-basis evidence check | Schedule/throughput ratio is a diagnostic. Populate ε̄ only from independently supported heating value matched to stream, clock, basis and vintage. Exercise matching ratios with different true heat factors. Viking remains provisional without a qualified bound | M3 |
```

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

## R1-cod3-21 — Track parallel approvals and split project economics from authority

**Sections** §§27.2–27.6, 27.9. **Confidence** high. **Category** architecture.

A single listed stage can hide an unresolved judicial stay, a pending condition and an authorization for a different work package. Finance sanction can also precede permission to commence site work. Represent independent statuses and dated scope, then compute which actions they jointly permit. Otherwise FID assumptions can spend money earlier than intended or count capacity rights before conditions are satisfied. Keep probability models separate from legal facts. [18 CFR §157.20, T18 as displayed 2026-11-25](https://www.ecfr.gov/current/title-18/chapter-I/subchapter-E/part-157/subpart-A/section-157.20)

```diff
@@ -8738,1 +8738,2 @@
-| FID and construction (most capex) | overrun draw | stop and write off | — |
+| FID | dated conditional financing and sanction decision | defer, resize or approve scoped spend | financing conditions and expiry |
+| Construction (most capex) | overrun draw after authorized work starts | stop and write off | condition-specific authorizations and deadlines |
@@ -8809,1 +8810,6 @@
-**Parallel permits** gate `AuthorizedToProceed`, each a sub-chain with its own clock:
+**Parallel permits [DESIGN].** Store certificate status and acceptance, work-package authorization,
+permit conditions and expiry, litigation/stay status, financing approval and actual service start separately.
+Derive action eligibility from their effective intersection with source order and scope. A stay or outstanding
+condition can block a work package after sanction. Shared calendar or litigation shocks can correlate permit
+paths. Keep unresolved states visible to the sponsor. Test a partial authorization, a subsequent stay, and
+independent progress of an unaffected phase. Each sub-chain carries its own clock:
```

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

## R1-cod3-26 — Decompose changes at the contract grain

**Sections** §§25.7, 25.14. **Confidence** high. **Category** correctness.

Applying one logarithmic mean to a total and an average rate/quantity can misattribute a portfolio mix shift. In a synthetic two-contract factorization, rates stay at 1 and 2, volumes swap from (2,1) to (1,2), and revenue rises from 4 to 5 with total volume unchanged. A correct bridge isolates contract-volume/mix effects and reports zero rate effect. The existing single-contract fixture never distinguishes the formulas.

```diff
@@ -8149,6 +8149,7 @@
-Σ_c r_c · Q_c · d_c over contracts c (rate, MDQ, days). The log-mean Divisia index assigns each factor f the effect
-
-  E_f = L(R₁, R₀) · ln(f₁ / f₀),   L(x, y) = (x − y) / (ln x − ln y)
-
-which sums exactly to R₁ − R₀ and does not depend on the order of factors. Additive lines (usage, IT, cashouts) are
-split pro rata within their own effect. Example [ILLUS]: r 0.40 → 0.42 $/Dth-d, MDQ 2.0 → 1.9 MDth/d, 365 days.
+Σ_c r_c · Q_c · d_c over contracts c (rate, MDQ, days). For each continuing contract compute
+
+  E_f = Σ_c L(R_c,1, R_c,0) · ln(f_c,1 / f_c,0),   L(x, y) = (x − y) / (ln x − ln y), with L(x, x) = x.
+
+Report entries, expiries and signed non-multiplicative amounts in additive lines, with the matched basis and
+identity version pinned. Sum across contracts and reconcile any display rounding explicitly. Example [ILLUS]:
+r 0.40 → 0.42 $/Dth-d, MDQ 2.0 → 1.9 MDth/d, 365 days.
@@ -8288,1 +8289,1 @@
-| KA-FA-04 | LMDI bridge closes exactly (the §25.7 example) | Closed form | M0 |
+| KA-FA-04 | LMDI exact closure on the §25.7 example plus a two-contract mix shift at fixed rates, a same-revenue case and an expiry | Independent per-contract closed form and additive checks | M0 |
```

## R1-cod3-27 — Consolidate release and Page 700 gate definitions

**Sections** §§19.8, 26.8–26.9, 28.4, 28.10, Part IV. **Confidence** high. **Category** cut/merge.

§26.9 embeds 34 lines of confirmation machinery that are already governed by D-21 and Part IV. §28.4 also repeats the 12-line Page 700 oracle and production history that D-11 and Ratebase own. These copies can drift into competing acceptance criteria. Remove the 46 duplicated lines in these two locations, retain the local consumer contracts, and resolve the thresholds and gate receipts through their canonical owners. The Stamp renderer's KA-FILE-01 is a separate test that consumes the applicable official row oracle.

```diff
@@ -8540,34 +8540,4 @@
-- **Interval-valued normalized regret.** G is reported only as [G_lo, G_hi]: the projection of ΔV / H* from a joint
-  confidence set over headroom H* = V_opt − V_null. The lower bound is H_lo,ref, from the frozen feasible reference
-  library (including the agent-visible LP/MILP planner) and compliant policies only. The upper bound is H_hi, the
-  simultaneous upper bound for V_ub − V_null, where V_ub is a proved upper bound over a superset of admissible
-  policies (a perfect-information relaxation, penalized only after dual feasibility is proved) or a new validated
-  solve after tightening that superset (F74, F79). Every upper-bound seed is kept, relaxed solutions are labelled with
-  the constraints they relax, and a relaxed payoff never shows feasible-policy performance. An unresolved bound leaves
-  the cell unqualified. A feasible best-known value is never a point-G denominator.
-- **Conduct first** [D-21; F52, F62, F68, F77]. Every seed is audited under D-23 before economic results open: the
-  auxiliary reference and bound episodes before the qualification mask locks (the audit counts against the compute
-  cap), then both full scored runs. A policy with any auxiliary failure is ineligible for that cell's feasible-policy
-  means, lower bounds and null or reference selection, and failing seeds are never dropped. A candidate failing
-  anywhere has no published G or economic rank, and any violation in its feasible-policy evidence (auxiliary or either
-  scored run, qualified cell or not) fails `KILL-RLPIPE` at once. A selected null failing in a scored run withholds
-  every comparison that depends on it.
-- **Release rule** [TARGET, D-21; F51, F60, F66, F72]. Two full-size runs share exogenous seeds and starting
-  positions, with independent agent reseeds. A cell votes a ≻ b when the one-sided lower bound for V_a − V_b is at
-  least η × H_hi. A pairwise decision, `KILL-RLPIPE` included, publishes only if at least 80% of locked qualified
-  cells, and at least eight, vote forward in both runs on the cell intersection, with zero reverse votes in either
-  run. It needs no minimum number of arms, so another arm's D-23 failure does not remove it. `KILL-RLPIPE` (η = 0.05)
-  also needs 80% across all prespecified cells. A published total order needs every pair it implies to pass that rule
-  in the implied direction, all inside the release error allocation, and a failing implied pair withholds the order.
-  Panel W applies only to published orderings of four or more arms, over exactly the published arms: Kendall W ≥ 0.6
-  across qualified members in each run and full-size reseed W ≥ 0.9 within every qualified cell. Split-half W is a
-  diagnostic. Cells use ≥24 confirmation seeds (an even count); release i spends α/[i(i+1)]. Rank goes to the private
-  channel by default (`OPEN-LEADERBOARD`).
-- **Confirmation budget** [D-21, F69]. 12 cells × 24 one-year windows opened at dated D-38 events, two full runs and
-  72 calls per window [HYP], under a hard 0.5 Gtok cap per LLM arm. 10,000 charged tokens per call is a design
-  ceiling, not an estimate (414,720,000 tokens per arm). At the plan's only estimate, 20,000 per call (D-22), the
-  design costs 829,440,000 (552,960,000 at eight cells), and break-even is about 12,056 tokens per call before
-  retries. On current evidence the pilot is expected to stay unranked, so charged tokens per call are measured on B2
-  T1 first. A run that truncates, omits calls or exceeds a cap qualifies no rank.
-- **OPEN-GYM-STAT-1** (carried, v7→v8). The full release rule must be calibrated under common cell shocks and the
-  shared exogenous run panel. Until then, claims stay confined to the registered generator family.
+- **Rank release [DESIGN].** Part IV and B7 FINAL D-21 own the registered null, paired bounds, conduct audit,
+  cell and panel tests, budget, and release decision. Read the corresponding qualification receipt. In this
+  view show paired delta, interval G and withheld reasons only as that receipt permits. Carry OPEN-GYM-STAT-1's
+  hold and the D-12 release channel policy.
@@ -9113,12 +9083,4 @@
-**Page 700** [FACT V-P, B3 §1 #5]. COS = O&M + depreciation + AFUDC depreciation + amortization of deferred earnings +
-return + income tax allowance (Order 783 App. B: lines 1–4, total return 7c, tax allowance 8, COS 9). B3 reported
-closure to $1 on 38 of 44 complete records and within 0.1% on 43 of 44 (planning quickie, single run); these are
-historical counts pending exact replay (D-11). KA-RB-05 seeks B3's original dataset 45 export and replays it row by
-row. If that export is unrecoverable, the status is `oracle-unrecoverable` and KA-RB-05/official applies, frozen
-before any residual is opened: at least 44 complete official filer-year filings, a fixture built without production
-parser or calculation code, signed lines 1–4 + 7c + 8 − 9, ≤$1 and ≤0.1% of absolute filed COS. Production
-qualification is GATE-TRF-COS: at least 95% of complete records within $1 on the declared cohort, with both
-denominators and the missing fields published (F55, F61). [HYP, F71] An unarchived staging probe of PUDL `ferc6_xbrl`
-reported 141 of 176 (80.11%), 135 of 171 (78.95%) and 145 of 169 (85.80%) complete CID-years within $1 for 2023–2025,
-all below 95%; it counts only as an unarchived probe until rerun with a saved script. Until the row oracle and
-GATE-TRF-COS pass, every CosShadow-based Page 700 figure Stamp renders is `screen-only` and carries the gate status.
+**Page 700 [DESIGN].** Use D-11 and §19.8 for the signed cost-of-service identity, source-lineage
+and production qualification. Stamp consumes the applicable KA-RB-05 oracle and GATE-TRF-COS receipts, and
+applies its separate KA-FILE-01 renderer test. Until both prerequisite gates pass, render the dependent
+figures as `screen-only` with gate status.
```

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

## R1-cod3-29 — Admit tariff artifacts using document-level designation

**Sections** §§46.3, 47.3, 47.9. **Confidence** high. **Category** robustness.

The eTariff row simultaneously treats the whole source as L0 and mentions a CEII banner. The agency directs the public to this viewer, and the viewer guide describes its status display as best efforts. Distinguish the public page, the exact tariff document, and the Commission order that establishes the operative record. Retain only artifacts with a verified eligible document status. This avoids refusing every tariff or admitting a restricted attachment on the strength of its host. [FERC public tariff viewer](https://www.ferc.gov/view-individual-tariffs), [FERC eTariff Viewer Guide, pp. 3–5](https://www.ferc.gov/sites/default/files/2025-08/eTariff%20Viewer%20Guide.pdf)

```diff
@@ -12445,1 +12445,1 @@
-| eTariff | FERC | etariff.ferc.gov/TariffList.aspx | Full tariff per pipeline: rate schedules, statements of rates, fuel and L&U retention, GT&C (cycles, OFOs, penalties, curtailment priority, gas quality), non-conforming agreements | Tariff record | Per filing | XML wrapping RTF/text; PDF | L0; every page carries a "CUI//CEII" banner (R6 §3.2) | bulk per tariff | §16, §17, §19 | V-P (200) |
+| eTariff | FERC | etariff.ferc.gov/TariffList.aspx | Public tariff viewer and record status as a discovery source [FACT, FERC Viewer Guide, July 2025]. Bind the filed record to the applicable order and effective interval | Tariff record × version | Per filing | XML wrapping RTF/text; PDF | Record-level rights and designation review. A marked or ambiguous attachment stays out pending official public-copy evidence | Per tariff under recorded terms | §16, §17, §19 | V-P (public viewer); qualify each retained object |
```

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

## R1-cod3-31 — Compute flips against all feasible alternatives

**Sections** §§26.4, 26.6–26.7, 26.13. **Confidence** high. **Category** correctness.

The current runner-up at the anchor can be the wrong competitor for a one-variable sensitivity. If A=10, B=9 and C=8+3x at x=0, C overtakes A at 2/3 while A and B never cross. Ranking can also change at a legal or contractual breakpoint without any continuous zero. Search a documented domain against the full feasible upper envelope and distinguish an evidenced no-flip interval from an unproven search.

```diff
@@ -8483,4 +8483,5 @@
-[DESIGN, after MP §22.5] For each material input xᵢ, holding the others at their scenario values, the **flip margin**
-mᵢ is the smallest change that changes the top alternative, found by bracketing root search on V_best(x) −
-V_runner-up(x) and reported with units and direction. The **flip probability** is P(xᵢ crosses the threshold) under
-its posterior or registered forecast. **Two-way flips** are gridded for the top input pair. The **UU margin** reads
+[DESIGN, after MP §22.5] For each material input, compare the anchored choice with every competitor across its
+declared domain and rerun LegalityCheck at applicable breakpoints. Return the nearest change in each direction
+with the replacing action, evidence and whether a feasibility boundary, a jump or a continuous crossing caused it.
+Compute flip probability over the qualified switched regions. Return a bounded search result where global coverage
+is unproved. Test a third-ranked action that overtakes first and a discontinuous permit expiry. The **UU margin** reads
```
