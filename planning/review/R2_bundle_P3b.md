# Round 2 items routed to P3b

<!-- from R2-cc1.md -->
## R2-cc1-01: The round-1 scheduling programme has no protection floors

**Sections affected:**
- §17.3.2: the scheduling step, Curtailment and cap_k (l. 5012–5052);
- the KA-SCHED-06 row in §17.8 (l. 5258) and its copy in §52.3 (l. 14655).

**What round 1 changed.** R1-cod2-01/02/13 replaced the per-nomination scheduler with a lexicographic programme (l. 5019–5024). At each class ℓ it maximises the class total subject to:
- cap_k;
- the grouped rights;
- q_n ≤ q_c,n;
- the higher classes, which are held fixed.

Nothing bounds a schedule that survives from an earlier cycle from below. Three rules elsewhere in the same subsection then cannot hold.

**What the programme does on the plan's own cases:**
1. **Same-class firm is pro-rated.** Take capability 100, a protected firm schedule A at 70 and a new firm nomination B of 31 in the same class. The stage objective cannot tell (70, 30) from (69, 31). The within-class rule (l. 5033, pro rata at a single cut) gives A 100·70/101 = 69.31 and B 30.69. That contradicts both of these:
   - l. 5038–5039: "Firm scheduled quantities are never reduced by a new nomination of the same or a lower class";
   - KA-SCHED-06's "a further 30 is admitted and 31 rejected".
2. **IT is bumped where the cycle table forbids it.** §17.3.1 marks ID3 "no". The PF stage runs before the IT stage, and no lower bound holds the IT schedules that survive, so the PF stage can take scheduled IT to zero in ID3. In Evening, ID1 and ID2, nothing holds IT at EPSQ: the automaton's `Scheduled(q′ ≥ EPSQ)` (l. 5005) never enters the programme. KA-SCHED-03's 25-cell matrix fails in those cells.
3. **Curtailment has no trigger.** "A genuine loss of capability below protected firm schedules" (l. 5041) cannot be computed, because the programme never states what is protected. A derate is silently pro-rated instead.
4. **Protected schedules can be counted twice.** N includes "the schedules that survive from earlier cycles" (l. 5013), while the scheduler also "reserves protected schedules ... once" in cap_k (l. 5049). If an implementer does both, protected flow is subtracted twice. That is the "posting of 30 beside 70" error the next sentence warns against.

**The fix.** Floors L_n(ℓ) carry the existing rules into the programme:
- **The bump.** A second solve after each firm stage makes it the smallest one needed, divided among IT survivors by the cited tariff rule.
- **Curtailment.** Floors that are jointly infeasible against cap_k become the curtailment trigger, so the programme never relaxes a floor by itself.
- **One representation.** Protected schedules appear only as members of N, never also as a reservation in cap_k.

KA-SCHED-06 gains the same-class case. Nothing here changes D-04, D-15 or D-36. The floors depend on class, cycle and EPSQ only, never on identity, so GATE-SCHED-01's identity swap is unaffected.

```diff
diff --git a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -5023,2 +5023,19 @@
-    q_n ≤ q_c,n
-    q_n fixed for every class above ℓ
+    L_n(ℓ) ≤ q_n ≤ q_c,n   for every n ∈ N
+    q_n fixed for every class above ℓ
+
+**Protection floors** [DESIGN]. L_n(ℓ) carries the bump and protection rules below into the programme. A new
+nomination has L_n = 0. A schedule surviving with scheduled quantity q_s,n has:
+- firm (PF, SIP or SOP): q_s,n at every stage, except at the stage of a higher class that the cited tariff lets
+  reduce it in this cycle, where the floor is EPSQ_n (§17.3.3);
+- IT: q_s,n in a cycle marked "no" or "n/a" in §17.3.1; in a cycle marked "yes", EPSQ_n at each firm stage. After
+  each firm stage a second solve, with that class fixed, minimises the total IT reduction; the cited bump rule divides
+  it, and each bumped quantity is that schedule's floor at later stages. AOT follows the tariff's overrun rule, else
+  IT's;
+- after the shipper's own renomination: min(q_s,n, q_c,n), which validation keeps at or above EPSQ_n.
+
+An unchanged survivor has q_c,n = q_s,n. Variables of classes not yet staged stay free inside [L_n(ℓ), q_c,n], so a
+stage takes only what the floors leave, and the within-class rule below divides only the quantity above the floors.
+Floors that are jointly infeasible against cap_k at any stage are the curtailment trigger below; the programme never
+relaxes a floor itself. *Why:* without floors each stage maximises its class total, so a same-class firm nomination
+is pro-rated against a protected firm schedule (70 protected and 31 new under 100 give 69.31 and 30.69), and a firm
+stage can take scheduled IT to zero in ID3 or below EPSQ in a bump cycle.
@@ -5041,2 +5063,4 @@
-**Curtailment** [DESIGN]. A genuine loss of capability below protected firm schedules, such as a station outage
-after ID2, opens a curtailment event under the tariff's separately cited curtailment rule and operating floor; it is
+**Curtailment** [DESIGN]. A genuine loss of capability below protected firm schedules, such as a station outage
+after ID2, shows as firm floors L_n that are jointly infeasible against the derated cap_k. It opens a curtailment
+event under the tariff's separately cited curtailment rule and operating floor, which sets the reduced floors the
+stage then runs on; it is
@@ -5048,2 +5072,4 @@
-cap_k is an input to Gasday, built from Linepack's total capability Claims, derates and boundary conditions; the
-scheduler reserves protected schedules and other tariff obligations once. Where D-15 requires it, the committed
+cap_k is an input to Gasday, built from Linepack's total capability Claims, derates and boundary conditions.
+Protected schedules enter only as members of N with their floors, never also as a reservation in cap_k; the
+scheduler reserves, once, only tariff obligations that are not nominations (for example an operating reserve the
+tariff names). Where D-15 requires it, the committed
@@ -5258,1 +5284,1 @@
-| KA-SCHED-06 | Scheduling feasibility (§17.3.2): one 100 Dth/d right with two 80 Dth/d packages on one segment under loose capacity; disjoint segments, an intraday recall and an unchanged prior schedule; capability 100 with 70 protected; a three-path, two-cut network with one path on both cuts, its allocation checked by an independent implementation | ≤ 100 Dth/d clears on the shared right; a further 30 is admitted and 31 rejected; the cited rule's allocation is reproduced exactly [TARGET] |
+| KA-SCHED-06 | Scheduling feasibility (§17.3.2): one 100 Dth/d right with two 80 Dth/d packages on one segment under loose capacity; disjoint segments, an intraday recall and an unchanged prior schedule; capability 100 with 70 protected, the new nomination once of a lower class and once of the same firm class under a pro-rata rule; floors made infeasible by a derate; a three-path, two-cut network with one path on both cuts, its allocation checked by an independent implementation | ≤ 100 Dth/d clears on the shared right; in both class cases the protected 70 is kept, a further 30 is admitted and 31 rejected; the infeasible floors open a curtailment record and are never pro-rated by the programme; the cited rule's allocation is reproduced exactly [TARGET] |
@@ -14655,1 +14681,1 @@
-| KA-SCHED-06 | §17 | K · scheduling feasibility (§17.3.2) | One 100 Dth/d right with two 80 Dth/d packages on one segment under loose capacity; disjoint segments, an intraday recall and an unchanged prior schedule; capability 100 with 70 protected; a three-path, two-cut network with one path on both cuts, its allocation checked by an independent implementation | ≤ 100 Dth/d clears on the shared right; a further 30 is admitted and 31 rejected; the cited rule's allocation is reproduced exactly | M1 | Commit blocked |
+| KA-SCHED-06 | §17 | K · scheduling feasibility (§17.3.2) | One 100 Dth/d right with two 80 Dth/d packages on one segment under loose capacity; disjoint segments, an intraday recall and an unchanged prior schedule; capability 100 with 70 protected, the new nomination once of a lower class and once of the same firm class under a pro-rata rule; floors made infeasible by a derate; a three-path, two-cut network with one path on both cuts, its allocation checked by an independent implementation | ≤ 100 Dth/d clears on the shared right; in both class cases the protected 70 is kept, a further 30 is admitted and 31 rejected; the infeasible floors open a curtailment record and are never pro-rated by the programme; the cited rule's allocation is reproduced exactly | M1 | Commit blocked |
```

**Confidence:** high. The counterexamples use only the plan's own numbers and rules.
**Category:** correctness.

---


---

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
## R2-cc1-03: Billing and tracker true-ups have no record, verb or known-answer id

**Sections affected:**
- §19.2 objects (l. 5592);
- §19.3 Billing (l. 5625);
- §19.4 (l. 5671);
- §19.9 gates (l. 6305);
- §19.10 verbs (l. 6317);
- §19.11 M1 (l. 6335);
- the §52.3 rows (l. 14680);
- BD-126 (l. 16532).

**The gap.** R1-cod2-05 made billing unit-safe, and R1-cod2-04 fixed the tracker sign. Both now exist only as prose. A search of the plan finds:
- **No record.** There is no bill record: no `bil_`-like prefix and no `Bill` row in §19.2. The tracker true-up for a period has no record either, since `trk_` is the standing tracker.
- **No verb.** No verb prepares a bill or a true-up. §19.10's six Tariff verbs are `cos run`, `band show`, `hazard run`, `capture show`, `ceiling run` and `ratecase prepare`.
- **No known-answer id.** The disposition says "Fixtures are written inline rather than given new ids" (R1-dispositions-P3b, R1-cod2-05).
- **No acceptance.** BD-126, "Trackers, true-ups and refunds", accepts only refund arithmetic.

Yet the plan depends on these at three points:
- §19.11 lists "the first playable synthetic company's billing" as an M1 deliverable;
- §19.4 calls true-ups gym physics, and FPLINE-REF-710 refuses a skipped true-up;
- WF-01 runs "monthly `books close` and cash-out".

What round 1 left out mattered. Without ids the fixtures have no gate row and no bead. Without a verb, an agent cannot bill, and the revenue line of every episode has no source record.

**The fix.**
- Add two records, `Bill` (`bil_`) and `TrackerTrueUp` (`tup_`).
- Add two prepare verbs.
- Add two known-answer rows, KA-TRF-01 and KA-TRF-02, which reuse the fixtures already written in §19.3 and §19.4.
- Extend BD-126's acceptance.

KA-TRF-01 uses hand-built determinant vintages, so BD-126 needs no new edge and its critical-path position (l. 16733) is unchanged. The two effect families need a releasing role in P2's RoleRegistry, like every other prepare family. The prefixes `bil_` and `tup_` are unused in the plan, checked by grep.

```diff
diff --git a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -5592,1 +5592,3 @@
-| `Refund` (`rfd_`) | `RC-`; principal; interest method; due date; report date | LegalFact |
+| `Refund` (`rfd_`) | `RC-`; principal; interest method; due date; report date | LegalFact |
+| `Bill` (`bil_`) | shipper; `sa_`; billing month; money charge lines (each with its `rcm_`, determinant and determinant vintage, quantity, unit and amount); Dth title lines (fuel, LAUF); credits (284.8(f) release proceeds; reservation-charge credits citing their curtailment record); the bill it supersedes after a PPA | Claim while prepared; the issued bill a LegalFact |
+| `TrackerTrueUp` (`tup_`) | `trk_`; period; B_open; eligible recovery; eligible actual cost; separately settled credits; B_close; F_next; the clause and filing that make F_next effective | Claim until filed; the filed percentage a LegalFact |
@@ -5625,1 +5627,1 @@
-**Billing** [DESIGN; R4 §5.10]. A bill is a set of charge lines, each compiled from a rate record, the effective
+**Billing** [DESIGN; R4 §5.10]. A bill (`bil_`, per shipper, agreement and month) is a set of charge lines, each compiled from a rate record, the effective
@@ -5671,1 +5673,2 @@
-Tracker true-ups are physics (D-23). An owner-role action that skips a filed true-up, or keeps a deferred balance
+Each period's roll-forward is a `TrackerTrueUp` (`tup_`) prepared by `tariff tracker true-up prepare`. Tracker
+true-ups are physics (D-23). An owner-role action that skips a filed true-up, or keeps a deferred balance
@@ -6305,1 +6308,7 @@
-- **KILL-TRF-ORDER.** If position-event stakes are less than 3× operations capture for ≥ 30% of 10 gas and 5 crude
+- **KA-TRF-01 (billing).** The §19.3 fixtures, hand-worked to the cent and to the Dth: equivalent daily and monthly
+  rates, a mid-month entry, parallel in-kind and cash fuel, a service-credit outage fed by a curtailment record, and
+  a PPA committed after invoice close that supersedes the bill with a signed delta. M1; otherwise the M1 billing
+  deliverable is withheld.
+- **KA-TRF-02 (tracker true-up).** The §19.4 roll-forward: a 10 Dth opening credit and 100 Dth of eligible cost
+  recover 90 and close at zero; a late PPA; a capped rate that leaves a balance. Exact; M1.
+- **KILL-TRF-ORDER.** If position-event stakes are less than 3× operations capture for ≥ 30% of 10 gas and 5 crude
@@ -6317,1 +6326,3 @@
-| `fpline tariff ratecase prepare --type sec4 --test-period <dates>` | prepare → ratecase | a `red_` with alternatives (file, settle, stay); key `fpline1:sim.<scenario>.<seal8>:ratecase:SYS-A:RC-1:FY2027:g0`. Only `fpline auth mint <eff_>` by a human releases it |
+| `fpline tariff ratecase prepare --type sec4 --test-period <dates>` | prepare → ratecase | a `red_` with alternatives (file, settle, stay); key `fpline1:sim.<scenario>.<seal8>:ratecase:SYS-A:RC-1:FY2027:g0`. Only `fpline auth mint <eff_>` by a human releases it |
+| `fpline tariff bill prepare --system <s> --shipper <id> --month 2027-01` | prepare → bill (gym: commit; Shadow: replay; Live: prepared, unminted) | a `bil_` with money lines, Dth title lines and credits; a missing determinant vintage refuses; only money summaries reach `books` (D-30) |
+| `fpline tariff tracker true-up prepare --trk <trk_> --period <p>` | prepare → trueup | a `tup_` with the roll-forward and F_next under the cited clause; a period closed without one is FPLINE-REF-710 |
@@ -6335,1 +6346,1 @@
-| M1 | trackers; the retention ledger; the capture classes; the first playable synthetic company's billing; GATE-TRF-01 (with the row oracle) and 03 |
+| M1 | trackers and their true-ups (KA-TRF-02); the retention ledger; the capture classes; the first playable synthetic company's billing (KA-TRF-01); GATE-TRF-01 (with the row oracle) and 03 |
@@ -14680,1 +14691,3 @@
-| KILL-TRF-ORDER | §19 | R · build order (D-38) | A reconstructable public case book (BD-233): 10 gas and 5 crude pipelines, each ratio's numerator, denominator, scope and cohort frozen and receipted before any ratio is computed (D-38; B7 F58) | Ratio ≥ 3 for > 70% of pipelines | M1, class `kill` (BD-233 freezes the case book first) | ✖ Operational optimisers moved earlier |
+| KA-TRF-01 | §19 | K · billing | §19.3 fixtures: daily vs monthly rates, mid-month entry, in-kind and cash fuel, service-credit outage, PPA after invoice close | Money to the cent and Dth title quantities exact, each reconciled independently | M1 | Billing deliverable withheld |
+| KA-TRF-02 | §19 | K · tracker true-up | §19.4 roll-forward: 10 Dth credit and 100 Dth cost; late PPA; capped rate | 90 Dth recovered and B = 0; each case exact | M1 | True-up verb refuses |
+| KILL-TRF-ORDER | §19 | R · build order (D-38) | A reconstructable public case book (BD-233): 10 gas and 5 crude pipelines, each ratio's numerator, denominator, scope and cohort frozen and receipted before any ratio is computed (D-38; B7 F58) | Ratio ≥ 3 for > 70% of pipelines | M1, class `kill` (BD-233 freezes the case book first) | ✖ Operational optimisers moved earlier |
@@ -16532,1 +16545,1 @@
-| BD-126 | Trackers, true-ups and refunds under 154.501; KA-CORE-03 (GATE-CORE-07) | task | WP-16 | BD-089, BD-112 | Refund arithmetic exact to the cent on hand cases, including a quarter-boundary and a leap-year case | Tracker true-ups and refunds are gym physics, not fines (D-23). |
+| BD-126 | Trackers, true-ups, billing and refunds under 154.501; KA-CORE-03 (GATE-CORE-07); KA-TRF-01 and KA-TRF-02; the `bil_` and `tup_` records and their prepare verbs | task | WP-16 | BD-089, BD-112 | Refund arithmetic exact to the cent on hand cases, including a quarter-boundary and a leap-year case; KA-TRF-01 and KA-TRF-02 exact on hand-built determinant vintages | Tracker true-ups and refunds are gym physics, not fines (D-23). Billing is the revenue source record for every episode. |
```

**Confidence:** high that the gap is real (checked by grep). The record fields and verb shapes are DESIGN.
**Category:** feature.

---


---

<!-- from R2-cc1.md -->
## R2-cc1-05: RecoveryLink nets rate-base return against lag and takes its recovery date from the wrong object

**Section affected:** §19.7.3, RecoveryLink fields 1, 3 and 4 (l. 5869 and 5876–5879).

Three problems remain once R2-cc1-02 has fixed the paths.

1. **One number hides the rate-base incentive.** Field 4 is "the spend minus the present value of the recovered revenue requirement" at D-24's rate. Where the allowed return exceeds D-24's rate, a capitalized line earns a positive spread that the single number nets against its lag. Take 100 of plant, 20-year straight-line depreciation, a 10% allowed pre-tax return, D-24's rate at 7%, annual timing and no tax [FACT, arithmetic in this review; every input HYP]:
   - **Recovered at once.** Field 4 is −20.16: no lag, and a spread of 20.16.
   - **Recovered after two years.** Field 4 is +6.53. That is a lag of 25.62, partly offset by a spread of 19.09; the 10 of depreciation booked before the reset is never recovered.

   The single number says "small loss". The decomposition says "large lag, offset by return earned on rate base". That offset is AM-03's own named failure mode, "Rate base by the back door" (`PLAN_SPINE_D_R1_STATS.md`, AM-03, "How this amendment could itself fail"). Reporting the spread as its own COS-embedded `cat_` makes capital-for-expense substitution and gold-plating visible. The total value does not change.
2. **The wrong object supplies the recovery date.** Field 3 takes "the expected date of the reset that would recover it" from `RegHazard`. RegHazard is the hazard of *reductions* (§5 cases and complaints). Recovery of gas spend happens at the owner's own §4 filing, a `red_` decision under the arm's rate-case policy, no earlier than a settlement moratorium allows. `rhz_` carries that moratorium. As written, recovery is dated by the regulator's propensity to cut rates.
3. **The agent could choose the accounting class.** Field 1 records capitalized or expensed. If alternatives can differ only in that class, the agent picks whichever scores better. The class belongs to §25's plant-accounting rules for the work, not to RecoveryLink.

```diff
diff --git a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -5869,1 +5869,2 @@
-1. Its accounting class, capitalized or expensed (§25).
+1. Its accounting class, capitalized or expensed, set by §25's plant-accounting rules for the work and never chosen
+   for its RecoveryLink value; alternatives that differ only in class are one alternative.
@@ -5876,4 +5877,12 @@
-3. The expected date of the reset that would recover it, from `RegHazard` (`rhz_`, which carries the moratorium
-   state).
-4. The regulatory-lag present value: the spend minus the present value of the recovered revenue requirement, at
-   D-24's provisional rate with the three-rate sign check.
+3. The date its path starts recovering it. For gas base rates that is the effective date of the owner's own §4
+   filing under the arm's rate-case policy (`red_`), no earlier than the moratorium in `rhz_` allows; a §5 reduction
+   is `RegHazard`'s and is never a recovery date.
+4. The regulatory-lag present value at D-24's provisional rate with the three-rate sign check: the spend minus the
+   present value of the revenue requirement the path actually recovers, with unrecovered spend and depreciation
+   booked before the reset counted in full. For capitalized spend it is reported as lag minus return spread: the lag
+   is the spend minus that revenue requirement discounted at the allowed return (zero with no lag and full recovery),
+   and the return spread is that revenue requirement discounted at D-24's rate minus the same discounted at the
+   allowed return, carried as its own COS-embedded `cat_` term. [TARGET] For 100 of plant over 20 years at a 10%
+   allowed pre-tax return and a 7% rate, annual and untaxed, recovery at once gives −20.16 (lag 0, spread 20.16) and
+   recovery after two years gives +6.53 (lag 25.62, spread 19.09). *Why:* one netted number makes rate-base return
+   look like a smaller lag, the "rate base by the back door" failure that AM-03 names.
```

**Confidence:** medium. The arithmetic is exact. The decomposition is a reporting DESIGN, and field 3's source is a judgment about which object owns a §4 date.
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
## R2-cc1-09: Unbalanced "(§7.6." pointers, and "lead decision 6"

**Sections affected:** §16.5 (l. 4828), §17.4 (l. 5169), §19.8.2 (l. 5945), §19.8.8 (l. 6167, 6175) and §19.9 (l. 6284).

**Unbalanced pointers.**
- Five pointers in my range lost their closing parenthesis: "Refusal codes (§7.6. P3b holds", "Refusal codes (§7.6. The 1xx", "(§0.3 |", "Verb (§44.3 |" and "The canonical crosswalk (§7.6:".
- The same pattern sits outside my range at l. 8680, 9402, 9651 and 13574.
- It is probably the work of a section-remap regex [HYP]; `planning/tools/plan_lint.py.pre-remapall` exists. In table rows the stray "(" sits in a cell, so a renderer or `plan_lint` parser can mis-split it.

**"Lead decision 6".** §19.8.8 still cites "lead decision 6", against §0.8: "The plan cites them by id, never as 'lead decision n'". Outside my range the same wording appears at l. 6872, 7900, 8142, 8684, 8696, 8789, 8956 and 12992, which belong to cc2's and agy1's ranges.

**The fix.** Repair the lines, and add a lint check for an unbalanced "(" after a `§` reference and for the "lead decision n" string. That makes the fix robust rather than cosmetic.

```diff
diff --git a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -4828,1 +4828,1 @@
-Refusal codes (§7.6. P3b holds the 1xx block 150–169 for §16–§18; rights over-subscription merges into P2's
+Refusal codes (§7.6). P3b holds the 1xx block 150–169 for §16–§18; rights over-subscription merges into P2's
@@ -5169,1 +5169,1 @@
-Refusal codes (§7.6. The 1xx conservation refusals merge into P2's 101 and 102; Gasday's 7xx is 740–759.
+Refusal codes (§7.6). The 1xx conservation refusals merge into P2's 101 and 102; Gasday's 7xx is 740–759.
@@ -5945,1 +5945,1 @@
-| `CostOfService` (`cos_`) | Opinion 154-B (oil) or NGA (gas) components under named constructions; `rules_version`. `CosShadow` is this object's D-39 role, not a second type (§0.3 | the gym company's revenue requirement |
+| `CostOfService` (`cos_`) | Opinion 154-B (oil) or NGA (gas) components under named constructions; `rules_version`. `CosShadow` is this object's D-39 role, not a second type (§0.3) | the gym company's revenue requirement |
@@ -6167,1 +6167,1 @@
-| Verb (§44.3 | Class; effect | Output |
+| Verb (§44.3) | Class; effect | Output |
@@ -6175,1 +6175,1 @@
-| `fpline packet prepare --kind ratebase --cid <cid> --screen <rsc_>` (one packet verb, no aliases; lead decision 6) | prepare; record → pkt | `pkt_` in one of five states, with wording-lint result and hard-false flags; key `fpline1:shp:pkt:SYS-LIQ-1:rsc_revcos:FY2025:g0` |
+| `fpline packet prepare --kind ratebase --cid <cid> --screen <rsc_>` (one packet verb, no aliases; ADR-LEAD-06) | prepare; record → pkt | `pkt_` in one of five states, with wording-lint result and hard-false flags; key `fpline1:shp:pkt:SYS-LIQ-1:rsc_revcos:FY2025:g0` |
@@ -6284,1 +6284,1 @@
-The canonical crosswalk (§7.6:
+The canonical crosswalk (§7.6):
```

**Confidence:** high.
**Category:** robustness.

---


---

<!-- from R2-cc1.md -->
## R2-cc1-10: The rights group may count a release slice twice

**Section affected:** §17.3.2, the rights-group paragraph (l. 5027–5028).

**The ambiguity.** §16.3.1 defines X_r(s, d) = E_r(s, d) − Σ E_c(s, d) over r's active children, so a holder's group limit is already net of what it has released. §17.3.2 then says that a group for r "counts every package, unchanged protected schedule, active release or recall slice ... drawing on the right".

A replacement shipper's nominations draw on the child c and its own group X_c. If an implementer also counts them in r's group, the released quantity is subtracted twice, and the holder is under-scheduled by q. The likely intent is that r's group counts r's own elapsed quantity before an intraday release takes effect, and its quantity after a recall. That intent should be stated, because KA-SCHED-06's "intraday recall" case depends on it.

```diff
diff --git a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -5027,2 +5027,4 @@
-segment share 100, however loose the physical capacity. A group counts every package, unchanged protected schedule,
-active release or recall slice and flex nomination drawing on the right, on the daily or elapsed and remaining grain
+segment share 100, however loose the physical capacity. A group counts every package, unchanged protected schedule,
+the holder's own quantity before an intraday release takes effect or after a recall, and flex nomination drawing on
+the right; a replacement shipper's nominations draw on the child's group only, because X_r already nets out active
+children (§16.3.1). Each is counted on the daily or elapsed and remaining grain
```

**Confidence:** low. The text may already mean this; the change removes a double-count reading.
**Category:** correctness.

---

## Checked, no change needed

These round-1 fixes and citations were re-derived or re-read this round and hold as written.

**Physics (§11–§13):**
- §11.7 PIR crossings of 1,588, 1,017, 706 and 519 psig.
- §12.7 Barlow and E factors; KA-FLU-03's 1,170 and 812.5 psig.
- §12.9 and GATE-EOS-NIST follow D-18 exactly: relative 1×10⁻⁸ at nonzero points, explicit zeros, and NIST's absolute test reported only as a diagnostic.
- §13.5 signed friction φ = 16πDμṁ.
- §13.8 check-valve complementarity: holds reverse flow and opens only at the cracking differential.
- §13.9 closed form: m = 3,125,855.63 kg, ṁ = 234.1 kg/s, 968 MMcf/d, Re ≈ 3.1×10⁷. The M_s/M_r `eos_model_gap` paragraph is consistent with INV-HYD-04 and §14.8.
- §13.10 Joukowsky case: 1.785 MPa = 259 psi; the 195.406(b) 110% limit; the transmix 1%–99% width 6.58·√(Kt).
- §13.11 thermal and Kusuda.

**Measurement (§14):**
- §14.6 OBA case: 95, 100 and −5.
- §14.9 KA-MEAS-01: AΣAᵀ = 3.51×10⁹, χ² = 0.114, adjustments −14,236, +3,453, +2,278 and +33.
- §14.10 and §19.4 tracker sign. Positive B is over-recovery; F_next = (cost − B_open)/determinant, so 10 and 100 give 90. The two sections agree.

**Scheduling (§17):**
- §17.3.1 Order 809 cycle table.
- §17.3.3 EPSQ: footnote 132's 2,000 Dth/d and CGT's 2,500 → 4,500 → 7,300 chain.

**Tariff (§19):**
- §19.3 unit-safe billing semantics. The gap is runnability (R2-cc1-03), not arithmetic.
- §19.6 RM26-6: (262.8 − 257.7)/257.7 − 0.0055 = 0.014290.

**Citations I doubted, now confirmed against the eCFR (current to 2026-11-24, read 2026-11-28):**
- **154.303(a)(3)** "The test period may not extend more than 9 months beyond the filing date". §19.5 is right.
- **342.3(d)(2)** names the PPI-FG "seasonally adjusted". §19.6 and §19.8.5's note on B5's not-seasonally-adjusted miss are consistent.
- **284.10(c)(5)(ii)(B)** opens "If a pipeline does not hold a blanket certificate under Subpart G of this part". §16.3.6 is right.
- **284.10(c)(5)(iii)** is quoted correctly in §19.3 and REF-705.
- **284.12(b)(3)(v)** is the three-year archive "for a reasonable fee" (OPEN-MEAS-1, §17.7).
- **284.8(h)(1)(v)** is the first-nomination posting for exempt releases (§16.3.4, KA-CAP-01).
- **284.221(g)–(h)** are the flexible receipt-point and delivery-point authorities that §16.3.2's `flex` row cites.

**Cut/merge.** R1-cod2-30 already turned §19.8.7's D-14 restatement into a pointer. The remaining repeats of D-26 and D-14 in §13.18, §14.15, §15.8 and §19.8.7 are one or two lines each, scoped to their section, and not worth a change. §13.10 and §18.3.3 split the transmix model correctly: physics in §13, cut decisions in §18.

**Lint suppression.** The `<!-- plan-lint: allow XREF-BROKEN -->` at l. 2500 is unneeded in the assembled file, because `plan_lint`'s HEADING_RE resolves "## 0.8". The per-Part drafts that `assemble_plan.py` reads still need it, so no change is proposed.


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


---

<!-- from R2-cc2.md -->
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

