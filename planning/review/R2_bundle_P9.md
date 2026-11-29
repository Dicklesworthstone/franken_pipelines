# Round 2 items routed to P9

<!-- from R2-cc1.md -->
## R2-cc1-02: RecoveryLink's recovery paths contradict the plan's own retroactivity refusal, PL15-1 and 342.4(a)

**Sections affected:**
- §19.7.3, RecoveryLink field 2 (l. 5870–5875);
- the §52.3 GATE-TRF-05 row (l. 14679);
- the J.5 PL15-1 row (l. 18400).

**What round 1 added.** D-39 item 7's RecoveryLink lists "base rates at the next §4 filing (gas) or an oil cost-of-service filing (342.4(a))" as a path, and field 4 credits "the present value of the recovered revenue requirement". Three paths are wrong as written.

1. **Spend expensed between rate cases is not recovered at the next §4 filing.** The next §4 rate carries a test-period cost level (154.303). It does not carry spend incurred before that rate takes effect. The plan already says so:
   - §19.3 quotes 284.10(c)(5)(iii) as "the bar on retroactive ratemaking";
   - FPLINE-REF-705 refuses "recovery of past under-recovery (284.10(c)(5)(iii))" (l. 6277).

   The eCFR text, re-read for this review: "The pipeline may not file a revised or new rate designed to recover costs not recovered under rates previously in effect" [FACT, V-eCFR 18 CFR 284.10(c)(5)(iii), current to 2026-11-24, read 2026-11-28]. As written, an agent could book that spend as recovered and earn value that REF-705 would refuse in a filing.

   The plan already has the lawful route, a regulatory asset created by an order or tariff clause (`rga_`, §25.4.3, Account 182.3), but RecoveryLink never points to it.
2. **PL15-1 is capital-only and leaves O&M at risk.** The final policy statement says the costs eligible for a modernisation tracker "must generally be limited to one-time capital costs". It also says "pipelines will continue to be at risk between rate cases for recovery of their operating and maintenance (O&M) costs" [FACT, 80 FR 22366, 22371–22372 (22 April 2015), read 2026-11-28]. Its footnote 40 lets a pipeline propose "certain limited non-capital maintenance costs".

   An expensed integrity line therefore cannot take the tracker path by default. The same standards also require shipper support and a review of base rates, so a tracker is not available on demand. The gym models this by sealing "tracker approval", which is right. The legal eligibility rule is missing, though.
3. **Oil cost of service is not a path to choose.** 342.4(a) allows a cost-of-service rate only if the carrier "shows that there is a substantial divergence between the actual costs experienced by the carrier and the rate resulting from application of the index". The divergence must be such that the ceiling "would preclude the carrier from being able to charge a just and reasonable rate". Its costs are filed on Part 346 data. 342.4(c) adds settlement rates, which need written consent from every current shipper [FACT, V-eCFR 342.4(a), (c), current to 2026-11-24, read 2026-11-28].

   On an indexed carrier, the ceiling tracks industry-wide cost change and recovers nothing specific to the carrier. An oil spend line is therefore at risk unless the divergence showing, a settlement or a contract (Keystone-style committed tolls) covers it.

**Why it matters for the owner's goal.** Field 2 decides whether added integrity spend looks free. As written, the agent is told an expensed line is recovered later, or recovered under a tracker that the law does not allow for it, and the objective inflates in exactly the place D-03 and KILL-HOOP-1 guard. The fix routes every line to a cited path or to "at risk". This agrees with R2-cod2-12's WF-03 wording ("`rcl_` or explicit pending/unrecoverable status").

```diff
diff --git a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -5870,6 +5870,16 @@
-2. Its recovery path:
-   - base rates at the next §4 filing (gas) or an oil cost-of-service filing (342.4(a));
-   - a tracker or surcharge, where a gas tariff has one, under FERC's PL15-1 modernisation cost-recovery policy
-     (J.5);
-   - a negotiated or market-based rate;
-   - or at risk.
+2. Its recovery path, each with its legal source [V-eCFR, current to 2026-11-24]:
+   - gas base rates: capitalized spend enters rate base through the first §4 rate whose test period (154.303) admits
+     it, and earns depreciation and return from that rate's effective date; expensed spend enters only as the
+     test-period cost level. Spend incurred before that effective date is not recovered (284.10(c)(5)(iii);
+     FPLINE-REF-705) unless an order or tariff clause defers it as a regulatory asset, recorded as an `rga_` citing
+     that order or clause (§25.4.3);
+   - a modernisation tracker or surcharge, where a gas tariff has one, under PL15-1 (J.5): eligible costs "must
+     generally be limited to one-time capital costs", and O&M stays at risk between rate cases unless the approved
+     tracker names it [FACT, 80 FR 22366, 22371–22372 and n. 40];
+   - oil: the index ceiling (342.3), which recovers nothing carrier-specific; a cost-of-service rate (342.4(a)) only
+     with a showing of "a substantial divergence between the actual costs experienced by the carrier and the rate
+     resulting from application of the index"; or a settlement rate every current shipper agrees to in writing
+     (342.4(c));
+   - a settlement, negotiated, committed or market-based rate (342.4(b)), as far as its terms or order allow;
+   - or at risk, the default for any line that no cited clause covers. A Canadian service resolves its path from its
+     `JurisdictionalBasis` (§11.8).
@@ -14679,1 +14693,1 @@
-| GATE-TRF-05 | §19 | K · integrity spend to rate recovery (D-39 item 7) | A fixture of ≥ 10 hand-computed spend lines across the base-rate, tracker, negotiated-rate and at-risk paths | Lag PV and refund interest exact to the cent; KILL-HOOP-1 passes on every `rcl_`-bearing `igp_` alternative | M4 | `rcl_` values shown as `screen-only` |
+| GATE-TRF-05 | §19 | K · integrity spend to rate recovery (D-39 item 7) | A fixture of ≥ 10 hand-computed spend lines across the base-rate, deferral, tracker, oil-index, negotiated-rate and at-risk paths, including an expensed line incurred before a §4 effective date (unrecovered unless an `rga_` defers it), an O&M line a PL15-1 tracker refuses, an oil line under the index alone, a 342.4(a) line refused without the divergence showing, and the two capitalized cases of §19.7.3 field 4 | Lag PV, return spread and refund interest exact to the cent; every line has a cited path or `at risk`; KILL-HOOP-1 passes on every `rcl_`-bearing `igp_` alternative | M4 | `rcl_` values shown as `screen-only` |
@@ -18400,1 +18414,1 @@
-| PL15-1 | 2015 | Cost-recovery mechanisms for modernisation (trackers) | §26.3 |
+| PL15-1 | 80 FR 22366, 2015-04-22 | Modernisation cost trackers: five standards (base-rate review, defined eligible costs, no cost shifting, periodic review, shipper support); eligible costs generally one-time capital; O&M at risk between rate cases | §19.7.3, §26.3 |
```

**Confidence:** high. The text of 284.10(c)(5)(iii), 342.4(a) and (c), and PL15-1 was read this round.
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
## R2-cc1-07: No WorkflowCard runs the daily and monthly operating cycle

**Sections affected:** §5.3, the WorkflowCards table (l. 1129), and Appendix H (l. 17969).

**The gap.** WF-01 to WF-09 cover a quarter, rate events, integrity, recontracting, expansion, cold snaps, M&A, filings and decline. The most frequent loop of a pipeline company has no card. That loop runs:
1. nominate and schedule each cycle (§17.3);
2. flow (§13, §23);
3. allocate at commit (§14.6) and close the period with vintages (§14.7);
4. cash out imbalances (§17.3.5);
5. true up the trackers (§19.4);
6. bill (§19.3);
7. close the books (§25);
8. re-enter at allocation when a PPA lands after close.

WF-01 compresses all of this into "monthly `books close` and cash-out". With no card, GATE-WF-01 never runs this chain, and TRK-CEO-01's company cannot show that its revenue line ties to its schedules.

The verbs mostly exist:
- `gasday nomination|schedule|allocation prepare`;
- `gasday imbalance show`;
- `prover balance-close prepare`;
- `books close status`.

Billing and the true-up are added by R2-cc1-03, so this card depends on it. The row follows R2-cod2-01's card grammar.

```diff
diff --git a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -1129,1 +1129,2 @@
-| WF-09 | Decline to idle, convert or abandon | `SCN-DECLINE-01` draws, an uneconomic segment, or a conversion offer | `abn_` → §7(b) application draft → ARO in Ledger → depreciation and economic-life proposal in the next `red_` → affected contracts in `rcd_` [DESIGN] | Capital, TF rates, TF commercial | `abn_`; `red_`; ARO postings | M4 [TARGET] |
+| WF-09 | Decline to idle, convert or abandon | `SCN-DECLINE-01` draws, an uneconomic segment, or a conversion offer | `abn_` → §7(b) application draft → ARO in Ledger → depreciation and economic-life proposal in the next `red_` → affected contracts in `rcd_` [DESIGN] | Capital, TF rates, TF commercial | `abn_`; `red_`; ARO postings | M4 [TARGET] |
+| WF-10 | Gas day to invoice | Each gas day's cycle clock; month end; a PPA after close | `gasday nomination prepare` → `gasday schedule prepare` per cycle (§17.3.2) → flow under Console (§23) → `gasday allocation prepare` with Identity I at commit (§14.6) → `prover balance-close prepare` (§14.7) → `gasday imbalance show` and cash-out (§17.3.5) → `tariff tracker true-up prepare` (§19.4) → `tariff bill prepare` (§19.3) → `books close status` (§25); a PPA re-enters at allocation and supersedes the bill with a signed delta [DESIGN] | Scheduler, measurement, TF commercial, controller | binding `alc_`; `imb_`; `tup_`; `bil_`; a closed period | M2, RegCo; Timely-only on the synthetic company at M1 [TARGET] |
@@ -17969,1 +17970,1 @@
-- **Part I, §5.3.** WorkflowCards WF-01 to -09 give the company's recurring work end to end, together with
+- **Part I, §5.3.** WorkflowCards WF-01 to -10 give the company's recurring work end to end, together with
```

**Confidence:** medium. The gap is clear; whether the card should be one or split into daily and monthly cards is a judgment.
**Category:** feature.

---


---

<!-- from R2-cc2.md -->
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


---

<!-- from R2-cod1.md -->
## R2-cod1-05 · Check the closure map by phase, including missing and optional work

**Sections affected** — §51.10, §52.3 GATE-GATE-01, §54.3 OPEN-DLV-12, §57.5–§57.7, Appendix H.5

**Category** — architecture. **Confidence** — high.

Acyclicity only tests the written dependency column. The R1 sync leaves M2 gates such as GATE-AGENDA-01 and GATE-WF-01 without a producer, but mislists GATE-SCHED-03 as M2 even though §52.3 makes it M3. It also puts the three FA admission records in the M2 candidate queue even though BD-196 and D-12 place them outside the core closure. GATE-GATE-01 currently treats a milestone mention as an acceptance edge and checks the converse only for §55, so identifier mentions such as BD-167 for KA-HOOP-03 can conceal mismatches. Represent phase, scope, class and producer explicitly. Distinguish M2 placeholder ownership from a resolved child bead. Assert that the typed graph is acyclic and its eligible branches respect the firewall, including after decomposition. The earlier graph numbers still describe the current text, not these proposed changes.

```diff
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -14790,3 +14790,3 @@
 | GATE-DIFF-02 | §39.8, §45 | K · lane-filtered diffs leak nothing (IW-05) | GATE-WALL fuzzing of lane-filtered diffs | 0 leaks, counts and timings included | M1 | Diffs unfiltered lanes only |
-| GATE-GATE-01 | §39.8, §52 | K · every id has a gate row (IW-07) | `registries/gates.toml` against every GATE-, KA- and KILL- id in the assembled plan, and against the §57 bead rows | Every id has a row with a command or a declared `manual{evidence_kind}`; 0 orphans; 0 duplicate definitions. Tags and closures agree both ways: every row tagged Mn names a bead in the closure of that milestone's GATE-DLV bead that writes its `gtr_`, and every gate in a §55 acceptance table is tagged with that milestone (epic milestones are checked at their decomposition round) | M0 | Milestone not computable; `xtask check-facts` blocks |
+| GATE-GATE-01 | §39.8, §52 | K · gate registry and delivery integrity (IW-07) | Canonical gates, aliases, stages and closure producers in `gates.toml`; §55 generated view; imported §57 dependency graph | Reject duplicate or missing definitions and scopes. Each required (milestone, canonical gate, stage) has one evidence producer in that milestone's closure and a registered evidence profile. Report cadence-only, parallel, permit-dependent and publication-only stages separately. Validate M0 and M1 at import. At later epic planning verify each required stage has an owner and parent, then validate its actual producer and dependency path before implementation starts. Reject a self-dependent GATE-DLV, a claim-only record used as a milestone PASS and forbidden data or sibling edges | M0; every epic decomposition and registry change | Milestone closure cannot be evaluated |
 | GATE-MULTINODE-01 | §39 | D · second-writer trigger | A deliverable that needs a second writer node | Trigger only | M5 earliest | Single-writer Trench (D-29) |
@@ -15161,3 +15161,3 @@
 | OPEN-DLV-11 | P8: §52.3 lacked INT-FSIM-PACK-01 and INT-FTUI-01, and put GATE-TRF-02 at M1 | Lead | ASSEMBLY_NOTES "After P8 harmonization" | Resolved: both INT records are in §52.4; GATE-TRF-02 is at M2 | Assembly |
-| OPEN-DLV-12 | 21 §52.3 ids tagged M0–M2 were named by no bead row or §55 table; P8 §57.8 lists those still without a home after the round-1 sync | Lead; each owning section confirms its home | GATE-GATE-01's two-way tag and closure check | The proposed homes and retags stand: KA-SUB-13 at M1; KA-STOR-01, -02, KA-CRYO-01 and GATE-CRYO-01 at M4; KA-DATA-10 outside every closure (§52.3) | Assembly |
+| OPEN-DLV-12 | Assign and verify the gate-stage producers in §57.8, including the seven early orphan gates | Lead and owning sections | GATE-GATE-01's typed producer and closure checks | Do not import an unresolved M0 or M1 closure. At M2 decomposition home KA-MKT-01, KA-SCHED-05, GATE-GIRTH-REPRO-01, GATE-GYM-AUDIT-01 and GATE-GYM-BOUND-01 with their owners. Put GATE-SCHED-03 at M3 (§52.3); track the FA qualification rows under BD-196 outside core M2. Track the workflow, agenda, company smoke and workload stages under their own producer assignments | Assembly for M0/M1; before each later milestone starts |
 | OPEN-GYM-STAT-1 | Is D-21's full release rule calibrated under common cell shocks and the shared exogenous run panel? | Lead, §33 | A preregistered calibration of the complete gate (FINAL D-21, carried in the v7→v8 log; P4 §33.6) | The complete gate is not yet qualified; claims stay confined to the registered generator family; each release reports counts by state, the min–max paired difference among qualified cells and the validated full-gate detectable effect or power (KILL-RLPIPE). The R1 amendments (planning/PLAN_SPINE_D_R1_STATS.md) are design text whose power and calibration are unvalidated [OPEN]: attainability of the η·H_hi hurdle against the strongest null under loose relaxations (R1 AM-01); post-adjudication false-flag rates and the share of unresolved alerts per predicate (R1 AM-02, with OPEN-GYM-8); the post-U capacity and renewal law (R1 AM-03); claim-roster power for transfer (R1 AM-04); compatible-τ precision and tie tolerance (R1 AM-12); and exploit-UCB sample demand (R1 AM-14). A further cross-family statistics round audits this text before M2 | Before any claim beyond the generator family; first ranking (M6) |
@@ -18054,3 +18054,4 @@
   from rule 9. BD-001 is the only root, and the longest chain is 44 beads [FACT, `R1-sync-sims/dag_check.py`].
-  Seven M0–M1 gates still have no bead; they are tracked as OPEN-DLV-12 (§57.8).
+  The graph check covers syntactic dependency edges. Gate-stage producers and eligible closure branches are
+  checked separately by GATE-GATE-01. The seven early omissions found at R1 are tracked by OPEN-DLV-12 (§57.8).
 - **Justification.** Every applied item carries its rationale in the reviewer's file, and the integrator's
```


---

<!-- from R2-cod1.md -->
## R2-cod1-20 · Keep the integrity worked example on the action-set model

**Sections affected** — §51.9, Appendix K.4; cross-check §22.9–§22.10 and D-03

**Category** — correctness. **Confidence** — high.

§22.10 switched to preserving actions by stable ID after R1 caught classes that hide incompatible duties. Appendix K.4 still instructs the reader to take a scalar maximum. That test passes for an output that keeps Immediate while silently losing an independent restriction or notification. The same example hard-codes the tool-run date even though §22.9 uses the attested assessment-completion event and only defaults to the tool-run date. Use the example to exercise the R1 fix. The change relies on plan definitions and adds no current legal interpretation.

```diff
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -18531,4 +18531,5 @@
 eCFR, fetched 2026-11-27]. The model disagrees: under a Gaussian population prior N(25%, 10²) the posterior mean is
-60.4% and P(true > 80%) = 0.0007, while under the mixture prior it is 76.2% and 0.29 (§22.6). The floor holds either
-way: class_final = max(Immediate, model) = Immediate. KILL-HOOP-1 fails the build if any code path returns less.
+60.4% and P(true > 80%) = 0.0007, while under the mixture prior it is 76.2% and 0.29 (§22.6). Preserve each
+procedure-derived floor action by action ID, scope, deadline and discharge evidence. The displayed Immediate class
+can stay the same even when a required action is lost. KILL-HOOP-1 rejects that loss.
 
@@ -18547,3 +18548,4 @@
 refused (FPLINE-REF-411). Hoop hands the restricted pressure to Linepack and Firm as an OAC change. The discovery
-clock `OB-DISCOVERY180` runs from the tool-run date, and D-24 keeps it running past the episode horizon.
+clock `OB-DISCOVERY180` binds to the attested assessment-completion event as defined in §22.9, including the
+procedure's time-origin evidence. D-24 preserves the open obligation past the episode horizon.
 
```


---

<!-- from R2-cod1.md -->
## R2-cod1-21 · Replace duplicated verification rules with canonical references

**Sections affected** — §51.6, §55.5, §55.9, Appendix E.11 and K.3

**Category** — cut/merge. **Confidence** — high.

R1 left full copies of mutation and ranking logic where the delivery tables only need scope and evidence producers. One drift is already observable. K.3 instructs computing changes only for retained pipelines, then asks for the full-cohort median. An implementation following that sequence cannot derive the median. Appendix E.11 also describes the Page 700 identity without the filed line-9 adjustment that FINAL D-11 and §19.5 bind. Retain the concrete demonstration, historical denominators and Appendix E's formula index. Give every rule one owner and drop the prose copies where this review touches them. R1 deferred a wholesale Appendix E cut because AM-10 and AM-11 address its rows. Keep E.12 and E.13 available for that audit.

```diff
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -14292,25 +14292,7 @@
 
-D_B7 FINAL D-11 (amendment F43) states the acceptance text. Restated in full [TARGET unless marked]:
-
-1. **Pre-register** fixtures, applicability and the direct control expected to catch each class before running.
-2. **Classes.** At least these 12 (the Kahn classes of H-P0-2's replay). Deterministic, one registered trial each:
-   per-barrel for per-barrel-mile; 2024 revenue for service cost; base year shifted to 2018; end year shifted to
-   2023; latest rather than first 2024 vintage; the 2019 filing's current column for the 2020 filing's prior-year
-   column; the TAPS exclusion dropped; the completeness filter dropped. Stochastic, 200 seeded trials each: 5%
-   cross-entity mismatch; 1,000× 2024 barrel-mile scale on five rows; 10% silent omission; five duplicated rows.
-   The historical proxy mismatch injection is reproduced, and real CID-payload swaps are tested at the direct
-   identity control.
-3. **Pass, part (a).** d_c/n_c = 100% in every one of the 12 classes, where d_c of n_c applicable trials in class c
-   are detected.
-4. **Pass, part (b).** 100% detection, by the responsible direct control, of every seeded identity, period/vintage,
-   scale, duplicate or silent-drop fault on a required Form 6, Form 2, tariff or BLS input.
-5. **Record** denominators, misses and seeds by class, and certify per filer [ASSEMBLY_NOTES]. For exploratory
-   classes, report the catch rate and the macro-average D̄ = (1/|C|)·Σ_c d_c/n_c. D̄ never binds: with the eight
-   identity, vintage, scale, duplicate and drop classes at 100%, a 0.80 threshold would pass whenever the other four
-   averaged (0.8 × 12 − 8)/4 = 40% [FACT, arithmetic in D_B7 FINAL D-11].
-6. **Reassess** the gate whenever the fixture suite or its applicability changes (INV-COUP-06).
-
-The register calls this gate GATE-RB-04. It blocks M0 filing-spine acceptance (v4 F20) and must pass before any
-claim of filing-spine conformance. Under aggregate-only control, three of the eight deterministic classes were
-missed; the observed catch rate of about 68% is a failed diagnostic [FACT, D_B7 FINAL D-11].
+The registered D-11 mutation suite is GATE-RB-04 [TARGET]. The authoritative class roster, trials, direct
+controls, tolerance and historical failed results are in FINAL D-11. Coupon verifies the registered inputs and
+applicability, requires per-class denominators and misses, and links each direct-control receipt in the gate record.
+Rerun when fixtures or applicability change (INV-COUP-06).
+The gate blocks M0 filing-spine acceptance and any filing-spine conformance claim until it passes.
 
@@ -17711,3 +17693,3 @@
 | COS_gas = O&M + A&G + dep + TOTI + Return + ITA − credits | Gas cost of service | §19.5 |
-| COS_oil = O&M + dep + AFUDC dep + amortisation of deferred earnings + Return + ITA; Return = WACC × TOC | Oil Page 700 identity; B3 reported 38/44 within $1 and 43/44 within 0.1%, pending exact replay (KA-RB-05, or KA-RB-05/official if unrecoverable); production GATE-TRF-COS needs ≥95% of complete records within $1 [TARGET]; the unarchived staging probe's 141/176, 135/171 and 145/169 (80.11%, 78.95%, 85.80%) are [HYP] until rerun | §19.5 |
+| Oil Page 700 cost of service | Use §19.5 and FINAL D-11's signed filed-line identity, both row-oracle variants and the distinct GATE-TRF-COS production qualification | §19.5, §52.3 |
 | ceiling_y = ceiling_{y−1} × I_y; I_y = PPI-FG_{y−1}/PPI-FG_{y−2} − 0.0055 | 342.3(d)(2) as set by RM26-6; July 2026 I = 1.014290 | §19.6 |
@@ -18501,8 +18483,6 @@
 
-**The replay [TARGET].** Freeze both workbook hashes and their eligible and retained CID sets and weights. For each
-retained pipeline compute c_i, the five-year change in cost per barrel-mile. Take the full-cohort median, and the
-mean and base-year-barrel-mile-weighted mean within the inclusive, linearly interpolated 10th–90th percentiles.
-Annualise each statistic as (1 + s)^(1/5) − 1, average the three, and subtract the annualised PPI-FG change. Pass
-requires exact cohort and weight agreement and |error| ≤ 1×10⁻⁹ pp against both cells, with the published
-two-place rounding (−1.42 and −0.55).
+**The replay [TARGET].** Freeze the two workbook hashes, eligible and retained CID sets and base-year weights.
+Compute c_i for every eligible CID. Use all eligible changes for the median and the inclusive percentile trim
+specified in FINAL D-11 to select the rows for both trimmed means. Use the annualisation order in E.11.
+KA-RB-01's precision, rounding and cohort checks are defined by FINAL D-11 and indexed in §52.3.
 
```

