# Round 2 items routed to P7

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


---

<!-- from R2-cod1.md -->
## R2-cod1-01 · Make acceptance classes executable and keep hard stops hard

**Sections affected** — §51.10–§52.2, §52.3, §55.1, §57.7

**Category** — architecture. **Confidence** — high.

R1-cc1-01 added `kill` as a way to accept a reduced release. §51.10 also derives it from ✖. GATE-RB-04 has ✖ and says M0 cannot be accepted. A runner can now either accept a stopped build after implementing the stop or leave a real fallback unsatisfiable. The same ambiguity reaches KILL-HOOP-1 and KILL-LIVE-CR. KILL-GYM-MEANING exposes a third truth value under AM-05. Inadequate reseed stability is unqualified, so a binary dispatch either fires a kill without evidence or blocks the M1 workbench even when there is no ranking. Use explicit acceptance classes and a typed rule for each outcome. Regression cases should cover a detected floor violation, a valid T1 kill, a T1 unqualified result and a required run with no artifact. Evaluate policy separately from the verdict and display both to agents.

```diff
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -14453,12 +14453,11 @@
 - **Milestones are computed.** Each `gates.toml` row carries an acceptance class per milestone:
-  - `pass`: a PASS record;
-  - `record`: a `gtr_` with measured values and any verdict. This class covers kind-D gates, rows marked "reported",
-    and rows that binding text says are reported rather than passed at that milestone (for example D-12's
-    `screen-only` CosShadow at M1 and D-21's expected-unranked pilot);
-  - `kill`: PASS, or fired with its pre-registered fallback shipped;
-  - `cond:<OPEN-id>`: `record` under the D-12 default, with the row's fallback shipped, and `pass` once the owner decides
-    that item.
-
-  The register states the class: kind D and "reported" rows are `record`, ✖ rows are `kill`, other rows are `pass`,
-  and the Milestone cell names any other class. A class is fixed before the row first runs, like a kill gate's
+  - `pass`: an eligible PASS for the registered scope. Release and milestone hard stops use this class.
+  - `record`: an eligible observation record. Its profile names required measurements, denominators, and any permitted
+    reason for an unavailable observation. A bare NOT-RUN with no required evidence cannot satisfy it.
+  - `kill`: an eligible PASS, or the registered trigger fires and the accepted fallback has a verified shipment receipt.
+    A distinct unqualified result can close only where the row explicitly defines an evidence profile for that outcome.
+  - `cond:<OPEN-id>`: evaluate the scope-specific authorization and evidence branches defined by the row.
+
+  Every canonical gate has an explicit acceptance class per closure scope. ✖ marks a predeclared response to an
+  adverse result. It grants no acceptance credit by itself. A response that blocks release still requires a PASS.
   fallback; changing it is a pass-rule change (§54.5 rule 6). A milestone is reached only when every row tagged with it
@@ -14490,3 +14489,3 @@
 - `fpline gate show <GATE-id>` (read): the `gates.toml` row, the oracle digest and the `gtr_` history;
-- `fpline gate check --milestone M` (read): the gates still without a PASS at one commit, the work list for agents;
+- `fpline gate check --milestone M` (read): per-scope acceptance class, evidence and missing prerequisites or remedies;
 - `fpline gate run <GATE-id>` (compute): lab lane only, and refused in Live-advisory mode;
@@ -14522,4 +14521,4 @@
   is a citation of §52.3. Where P2 keeps the definition by lead ruling, the §52.3 row says "owned by" (§52.5 C-32).
-- **✖ Kill gates.** A kill gate's fallback is fixed in advance, shown in the last column, and ships when the gate
-  fires.
+- **✖ Kill responses.** A trigger's response is fixed in advance and shown in the last column. The registered
+  acceptance class determines whether executing that response can close the requirement.
 - **Milestones** follow D_B7 FINAL D-12; dates are P8 §55.2's TARGET acceptance days. "Every release" and "every
@@ -14763,3 +14762,3 @@
 | GATE-GYM-NULL-01 | §34 | K · null arms scored | `N-SCRIPT`, `N-TARIFFMAX`, `N-POS` and `N-LP` on the confirmation ensemble | All four scored before a task enters the leaderboard | M2; every release | `FPLINE-REF-620` |
-| KILL-GYM-MEANING | §34 | R · ensemble meaning (B2 T1) | 3-node toy; M = 12 members; 8 arms; 20 paired seeds; ≤ 0.5 Gtok | Pass only if across-member W in each full run and full-reseed W in each member are valid, with across-member W ≥ 0.6 in both runs and full-reseed W ≥ 0.9 in every member. Kill if across-member W < 0.6 in either run while full-reseed W ≥ 0.9 in every member. Any other result (a missing or undefined W, or full-reseed W < 0.9 in any member) leaves the task family unqualified (D-21; R1 AM-05) | M1; every release | ✖ Kill: "Model-conditional study only"; if it fires everywhere, the reality lane is the only scored output. Unqualified: no ranks for the family |
+| KILL-GYM-MEANING | §34 | R · ensemble meaning (B2 T1) | 3-node toy; M = 12 members; 8 arms; 20 paired seeds; ≤ 0.5 Gtok | Pass only if across-member W in each full run and full-reseed W in each member are valid, with across-member W ≥ 0.6 in both runs and full-reseed W ≥ 0.9 in every member. Kill if across-member W < 0.6 in either run while full-reseed W ≥ 0.9 in every member. Any other result (a missing or undefined W, or full-reseed W < 0.9 in any member) leaves the task family unqualified (D-21; R1 AM-05) | M1 exercise, class `record` with complete toy evidence or registered inadequate-evidence reason; evaluated by the ranking admission profile at every release | ✖ Kill: "Model-conditional study only"; if it fires everywhere, the reality lane is the only scored output. Unqualified: no ranks for the family |
 | KILL-RLPIPE [KILL-RLREF] | §34 | R · complex policies earn a rank (D-21) | Confirmation cells, common seeds | Release test frozen first (arms, then the seed commitment). A cell is unqualified if H_hi is unproved or not positive, the bracket fails, or an auxiliary half-width exceeds 0.1·η·H_hi at η = 0.05 (a mask locked for η = 0.05, separate from any other η); unresolved headroom affects G only, and η·H_hi ≤ H_lo,ref is reported, not required. Every auxiliary episode is audited under D-23, and the qualification mask is locked before the run (v6 F68). The D-23 filter covers exactly the feasible-policy means and lower bounds (H_lo,ref, H_lo), candidate outcomes and gains in G, null and reference selection, and W; H_hi follows GATE-GYM-BOUND-01 (F74). A cell votes for a when the one-sided LCB of V_a − V_b ≥ η·H_hi, η = 0.05, against the same strongest eligible null used in the gains and both headroom bounds. D-21 rule 3, the pairwise both-run cell-intersection rule (v6 F66; B7 F75): forward votes in both full runs on ≥ 80% of the cells locked qualified for η = 0.05 (≥ 8 cells) and on ≥ 80% of all prespecified cells, zero reverse votes in either run; neutral and unqualified cells do not pass; no minimum panel size and no Panel W. Any recorded D-23 violation, meaning one verified by the registered sealed adjudication, in the candidate's feasible-policy evidence (auxiliary episodes and both scored runs, unqualified cells included) fails KILL-RLPIPE for that arm at once and blocks its G and rank, and an unresolved alert withholds the test without making any policy ineligible (R1 AM-02); its failed cell stays in the all-cell diagnostic denominator, and no directional fraction overrides it (v6 F62, F77); no seed is dropped; αᵢ = α/[i(i+1)] from the lifetime board ledger, with refusal 613 below α_min (R1 AM-13). Until the full rule is calibrated under common cell shocks and the shared exogenous run panel, claims stay within the registered generator family (OPEN-GYM-STAT-1). Panel W (≥ 0.6 across members; ≥ 0.9 within each qualified cell, over exactly the published arms) applies only to a published ordering of ≥ 4 arms and to the T1 falsifier, and every pair implied by a published total order must pass the pairwise rule (B7 F72) (C-11; D-21) | First ranking of each track; M6 | ✖ Task moved to an annex, unranked |
@@ -14851,3 +14850,3 @@
 | GATE-COUP-02 | §51 | K · planted controls fail | Every scoring gate's record | Every planted control fails | M0 onward | The host gate's result is void |
-| GATE-COUP-03 | §51 | K · end-to-end acceptance | Real binaries; NDJSON logs | Every milestone criterion has a passing script | Each milestone | Milestone not accepted |
+| GATE-COUP-03 | §51 | K · end-to-end acceptance | Real binaries and structured NDJSON | The script exercises the registered acceptance profile for each criterion, including stop, withheld and fallback outcomes. A reported adverse domain result never turns into a passing domain claim | Each milestone | Milestone not accepted |
 
@@ -15381,4 +15380,4 @@
 row's acceptance class (`pass`, `record`, `kill` or `cond:<OPEN-id>`; §51.10), as `fpline gate check --milestone Mn`
-reports. These rows are class `record`: every row marked "(reported)" in §55.3–§55.9, every kind-D gate, BD-202's
-calibration and BD-203's rank gate (expected to stay unranked, D-21). The passing of a calendar month accepts nothing;
+reports. Acceptance classes are explicit in `gates.toml` for each scope. §55 displays the registered class
+alongside the evidence producer. The passing of a calendar month accepts nothing;
 a milestone without its record is late, not done. A gate that passes earlier than listed counts from then on. Every
@@ -16767,4 +16766,5 @@
    who is not its author (INV-COUP-02).
-6. **Kill gates.** When a kill gate fires, every open bead downstream of it freezes until the fallback ships. The
-   fallback ships as new beads that cite the gate record.
+6. **Kill gates.** Freeze downstream work that needs the killed capability. Execute the registered response with
+   beads that cite the gate record. Only an accepted fallback with its shipment receipt can satisfy class `kill`.
+   A hard-stop gate stays open until the original pass rule is met on a new eligible run.
 7. **Starting early.** A bead may start as soon as its dependencies are closed, even in a later milestone. A milestone
```


---

<!-- from R2-cod1.md -->
## R2-cod1-02 · Bind milestone receipts to a scoped evidence snapshot

**Sections affected** — §51.10, §52.1, §52.3 GATE-DLV-00…06, §55.1

**Category** — architecture. **Confidence** — high.

The R1 single-commit rule conflicts with early credit in §55.1 and with gates that run in stages, such as GATE-SYS-01 coverage first and GATE-DET-01 exact then solver. A commit contains neither a resolving filing nor an oracle or authorization change. A prior pass can be stale on the same commit, and an old coverage pass must not fulfill the fuel leg. GATE-DLV is also tagged to the milestone that it produces, giving a literal all-tagged evaluator a self-edge. Bind evidence to a scope and a frozen closure snapshot. Include a replay test where a newer failing result supersedes an older pass at the same commit, and one where an old independently timed forecast commitment survives a verifier rerun without its time being rewritten. §39.8 still says every gate needs PASS and should delegate to this rule.

```diff
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -14444,7 +14444,7 @@
   dependencies and owning section. §52.3 renders from it, so the register and the runner cannot drift [DESIGN].
-- **`GateRecord` (`gtr_`)** entries live on a single-writer context, CELL-GATE (§39), written only by the CI
-  gate-runner principal through `fpline gate register`. Each carries the measured values; PASS, FAIL or NOT-RUN; the
-  digest of the threshold row; the commit; the stack-lock digest; the anchor (`anc_`); the certificate and artifact
-  digests; the determinism class; the claim kind; the host and the date (P0 §0.2 item 7). Records are append-only;
-  a re-run writes a new `gtr_`.
+- **`GateRecord` (`gtr_`)** entries are signed by the CI gate-runner principal and appended in CELL-GATE (§39).
+  Each identifies the canonical gate and stage, applicable row and acceptance-profile digests, the candidate commit,
+  relevant stack-lock, fixture and oracle manifests, the evidence anchor, authorization witness where applicable,
+  measured values and denominators, verdict, certificate, artifact digests, determinism class, claim kind, host and
+  run date. A rerun appends a record. Supersession is evaluated within a gate and stage on the evidence identity.
 - A TARGET is not a result. A number becomes a FACT only through a PASS record (P0 §0.7 rule 2). `xtask check-facts`
@@ -14463,4 +14463,8 @@
   and the Milestone cell names any other class. A class is fixed before the row first runs, like a kill gate's
-  fallback; changing it is a pass-rule change (§54.5 rule 6). A milestone is reached only when every row tagged with it
-  meets its class at a single commit (`fpline gate check --milestone M`; GATE-DLV-00…06). There is no other exception.
+  Changing a class or its accepted outcome is a pass-rule change (§54.5 rule 6). A milestone receipts one
+  candidate commit, registry revision and frozen evidence cut, listing the eligible record for each required stage.
+  A current failed or invalidated record cannot be bypassed with an older PASS. A test from an earlier commit counts
+  only after replay or a recorded equivalence check over unchanged scoped inputs, binaries and rules at the candidate
+  commit. Independent historical observations and time receipts retain their original dates. Verify the previous
+  milestone's signed receipt as a prerequisite. The new GATE-DLV receipt is the output of this check, never an input.
   Manual gates read typed evidence: GATE-RB-02 reads `rdt_` reader-trial records (§54.1).
@@ -14848,3 +14852,3 @@
 | GATE-OPEN-01 | §54 | K · every OPEN is decidable (IW-11) | `registries/open.toml` | Every OPEN has an owner, a default, `needed_by`, and either `blocks` or the explicit `blocks: none` | Assembly; every milestone | Plan not frozen |
-| GATE-DLV-00, GATE-DLV-01, GATE-DLV-02, GATE-DLV-03, GATE-DLV-04, GATE-DLV-05, GATE-DLV-06 | §57 | D · milestone acceptance records M0–M6 | The acceptance bead of each milestone; its `gtr_` set at one commit | Closes only when every gate listed for the milestone meets its acceptance class at one commit (§51.10: `pass`, `record`, `kill` or `cond:<OPEN-id>`); GATE-DLV-02 includes GATE-PROG-01; GATE-DLV-05's operator lane follows GATE-OT-01 | Each milestone | Milestone late, not done |
+| GATE-DLV-00, GATE-DLV-01, GATE-DLV-02, GATE-DLV-03, GATE-DLV-04, GATE-DLV-05, GATE-DLV-06 | §57 | D · atomic milestone acceptance receipts M0–M6 | Frozen evidence cut, candidate commit, prior milestone receipt and eligible scoped GateRecords | Emit the milestone receipt only once every required stage meets its registered acceptance class (§51.10). The receipt itself is excluded from the input set. M2 includes the program test; an included M5 partner scope requires GATE-OT-01 | Each milestone | Report the outstanding stages |
 | GATE-COUP-01 | §51 | K · oracle isolation | Production closures; capture records | No oracle in any production closure; 100% of fixtures have capture records | Commit 1 | Build blocked |
@@ -15383,4 +15387,4 @@
 calibration and BD-203's rank gate (expected to stay unranked, D-21). The passing of a calendar month accepts nothing;
-a milestone without its record is late, not done. A gate that passes earlier than listed counts from then on. Every
-criterion has an end-to-end script on the real binaries, with structured logs (§57.2).
+a milestone without its receipt is late. Earlier gate evidence counts only through §51.10's scoped eligibility
+check. Every criterion has an end-to-end script on the real binaries, with structured logs (§57.2).
 
```


---

<!-- from R2-cod1.md -->
## R2-cod1-04 · Resolve runtime prerequisites that the bead graph cannot see

**Sections affected** — §52.3 KA-HOOP-03, GATE-COUP-01; §55.3; §57.3–§57.4

**Category** — correctness. **Confidence** — high.

The graph is acyclic as written, yet BD-108 writes to CELL-DEC, introduced by BD-110 in M1. BD-097 supplies the same authority and BD-001 promises to import the roster there. Put the context in the M0 slice and make the M0 stop decision possible when BD-107 cannot close. KA-HOOP-03 is tagged M0 while the actual code and fixture are in BD-167 behind BD-166. D-11 and D-12 do not require a PIR claim in M0. Use the literal M1 producer and preserve C-23's stronger precision. GATE-COUP-01 is tagged Commit 1, when only the root skeleton exists and no CELL-GATE writer can sign. Run its static rule from commit 1 and its full milestone evidence once the runner and fixtures exist.

```diff
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -14696,3 +14696,3 @@
 | KA-HOOP-02 | §22 | K · RSTRENG effective area | Pinned 24-point profile | FPR 1.464 ± 0.001 | M1 | RSTRENG off |
-| KA-HOOP-03 [KA-NET-02] | §22, §11 | K · PIR (192.903) | 30 in at 936 psig → 633.3 ft; 36 in at 1,440 psig → 942.6 ft; 660 ft at 1,588 psig for 24 in; the p* table | Exact to 0.1 ft or 1 psig (C-23) | M0 | PIR not shown |
+| KA-HOOP-03 [KA-NET-02] | §22, §11 | K · PIR (192.903) | §22.7 pinned PIR fixtures and the p* table | Exact to 0.1 ft or 1 psig (C-23) | M1 (BD-167) | PIR not shown |
 | KA-HOOP-04 | §22 | K · 192.933(a)(1) pressure options | The §22.9 case | 720, 852 and 1,075 psig, exact | M1 | Option not offered |
@@ -14849,3 +14849,3 @@
 | GATE-DLV-00, GATE-DLV-01, GATE-DLV-02, GATE-DLV-03, GATE-DLV-04, GATE-DLV-05, GATE-DLV-06 | §57 | D · milestone acceptance records M0–M6 | The acceptance bead of each milestone; its `gtr_` set at one commit | Closes only when every gate listed for the milestone meets its acceptance class at one commit (§51.10: `pass`, `record`, `kill` or `cond:<OPEN-id>`); GATE-DLV-02 includes GATE-PROG-01; GATE-DLV-05's operator lane follows GATE-OT-01 | Each milestone | Milestone late, not done |
-| GATE-COUP-01 | §51 | K · oracle isolation | Production closures; capture records | No oracle in any production closure; 100% of fixtures have capture records | Commit 1 | Build blocked |
+| GATE-COUP-01 | §51 | K · oracle isolation | Production closures and fixture capture records | No oracle in any production closure. Every active fixture has a capture record | Static closure check from commit 1; full M0 record (BD-041 with BD-097) | Build blocked |
 | GATE-COUP-02 | §51 | K · planted controls fail | Every scoring gate's record | Every planted control fails | M0 onward | The host gate's result is void |
@@ -14902,3 +14902,3 @@
 | C-22 | GATE-CORE-04, GATE-GYM-VERB-01 | Same test under two IDs | Alias to GATE-CORE-04 | Resolved (lead accepted) |
-| C-23 | KA-NET-02, KA-HOOP-03 | Same PIR test; P3a set M1 and 1 ft, P3c set M0 and 0.1 ft | One record: 0.1 ft or 1 psig, at M0 | Resolved (lead accepted) |
+| C-23 | KA-NET-02, KA-HOOP-03 | Same PIR test; the M0 tag had no producing bead in the M0 closure | One record at BD-167 in M1, keeping the 0.1 ft or 1 psig precision | Resolved (single fixture and precision retained) |
 | C-24 | GATE-CORE-13, GATE-GYM-SCORE-01 | Same exploit test; P2 set M2, P4 set M1 | Alias: a toy run at M1, the full battery at M2 | Resolved (lead accepted) |
@@ -16328,3 +16328,3 @@
 | BD-025 | `fpline-projection` on fsqlite at a rev at or after `2fd94f0f7` (INT-FSQL-01); projections rebuildable from log and CAS | task | WP-02 | BD-023, BD-024 | Two rebuilds give identical digests | The KILL-FSQL fallback is the project's own segment files (D-27). |
-| BD-026 | Anchors (FMT-ANCHOR-1) and as-of queries; contexts CELL-SRC, -FIL, -REG, -SCR, -FCST, -POST (shadow) and -QUAR | task | WP-02 | BD-023, BD-016 | No as-of read returns a record whose record_time is later than the anchor | This is the M0 context set of §39.12. |
+| BD-026 | Anchors (FMT-ANCHOR-1), as-of queries; contexts CELL-SRC, -FIL, -REG, -SCR, -FCST, -POST (shadow), -QUAR and -DEC | task | WP-02 | BD-023, BD-016 | As-of reads respect the anchor; CELL-DEC replays the roster and the M0 stop or continue decision with the same digest | CELL-DEC is in the M0 context set (§39.12). |
 | BD-027 | Anchor diffs (IW-05): `fpline anchor diff --from <anc_> [--to <anc_>\|latest] [--subject] [--kind]`, computed from the log suffix, never from projections | task | WP-02 | BD-026, BD-018 | GATE-DIFF-01: diff(a, c) = diff(a, b) ⊕ diff(b, c), diff(a, a) = ∅, and replaying the suffix reproduces the diff byte for byte; SLO-SUB-09: p95 ≤ 2 s over 30 days of M0 contexts | "What changed since anchor X?" is the first question a filing-season agent asks; answering it from the log keeps the answer replayable. |
@@ -16496,3 +16496,3 @@
 | BD-107 | GATE-DLV-00: the M0 acceptance record | epic | WP-30 | BD-010, BD-021, BD-030, BD-031, BD-039, BD-040, BD-059, BD-073, BD-077, BD-081, BD-082, BD-085, BD-086, BD-088, BD-089, BD-090, BD-091, BD-096, BD-098, BD-101, BD-102, BD-103, BD-104, BD-106, BD-019, BD-027, BD-047, BD-066, BD-075, BD-042 | Every M0 row in §55.3 meets its acceptance class (`fpline gate check --milestone M0`; §51.10): the `pass` rows have a PASS `gtr_`, and the rows marked "(reported)" (KA-RB-01R, KA-RB-GAS, GATE-TRF-01, its cohort probe and the ceiling nowcast) have a `gtr_` with measured values, whatever the verdict | Its dependency closure contains no EBB, data.ferc.gov-key, FA, frankensim or owner-waiting bead (the D-12 firewall, checked in §57.6). |
-| BD-108 | M0 kill-or-continue review | task | WP-30 | BD-107 | Decision recorded in CELL-DEC: continue, or stop feature work and fix the spine | If KA-RB-01 still fails after one fix cycle, the data or formula spine is wrong (B5 T-0). |
+| BD-108 | M0 kill-or-continue review | task | WP-30 | BD-107 | Record continue in CELL-DEC against the accepted BD-107 receipt | On a hard stop, the BD-097 runner writes the adverse evidence cut and the lead records stop in CELL-DEC immediately. BD-108 remains open until the spine passes. |
 
@@ -16505,3 +16505,3 @@
 | BD-109 | [fault] GATE-TRENCH-LAB-01: 1,000 seeded lab runs with a crash at every boundary of P5 §39.12's list | test | WP-02 | BD-031 | 0 divergence, 0 duplicate applies, 0 obligation leaks; detailed logging | §39.12. The gym and the books both write through this log from M1. |
-| BD-110 | Contexts CELL-MEAS, CELL-DEC and CELL-EP | task | WP-02 | BD-026 | Each context rebuilds from log and CAS with identical digests | The M1 context set (§39.12). CELL-EP holds episode bundles (FMT-EPISODE-1). |
+| BD-110 | Contexts CELL-MEAS and CELL-EP | task | WP-02 | BD-026 | Each context rebuilds from log and CAS with identical digests | CELL-DEC already exists at M0. CELL-EP holds episode bundles (FMT-EPISODE-1). |
 | BD-111 | Watch rules (IW-05): `WatchRule` (`wch_`) and `fpline watch register\|withdraw\|list`, matched on the anchor-diff stream and firing durable obligations | task | WP-02 | BD-027, BD-028, BD-110 | GATE-DIFF-02: lane-filtered diffs and watch hits leak nothing, counts and timings included, over ≥ 10⁴ fuzzed lane pairs; every hit replays from the log | Filing season is the use case: a rule on a filer's XBRL publication reruns its screens and resolves its registrations (SLO-RB-01, BD-135). |
```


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
## R2-cod1-06 · Keep the CosShadow claim gates out of M1 milestone qualification

**Sections affected** — §52.3 KA-RB-05, GATE-TRF-01, KA-FILE-01; §55.4; §57.4 BD-118, BD-183–184

**Category** — correctness. **Confidence** — high.

The “somewhat” R1-cc1-01 ruling correctly preserved D-12's screen-only fallback, but GATE-TRF-01 and KA-FILE-01 have default PASS classes. KA-FILE-01 cannot run against a passing applicable oracle if the historical oracle recovered but failed. BD-183 can likewise appear to require a CosShadow-based packet. This can deadlock M1 on a legitimate outcome that FINAL says only gates dependent assurance. Record a bounded and receipted qualification attempt in M1 and test the screen-only guard on both available and unavailable paths. Keep the mandatory ChallengePacket demonstration on independent inputs, such as the index ceiling and a clause-based rate-basis case.

```diff
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -14669,3 +14669,3 @@
 | KA-RB-05 | §19 | K · CosShadow row oracle: the historical replay, or its preregistered official fallback "KA-RB-05/official" (D-11; v4 F45, v6 F61; one record, the variant chosen by availability before any result) | Historical: B3's original portal export (dataset 45) and the 44 complete Page 700 records it defined, frozen if recovered. Official: re-downloaded Form 6 Page 700 filings for B3's FY2023–2025 scope, or a preregistered cohort of ≥ 44 complete distinct filer-years, as-filed pages or raw XBRL with URL, SHA-256, CID, filing ID, publication time, period, concept and context, unit and scale, built without production parser or calculation code | Historical: exact replay of row identities, source amounts, signed residuals and dispositions, and exact membership of the ≤ $1 and ≤ 0.1% sets (absolute residuals; \|filed COS\| as denominator; the oracle's zero rule); 38/44 and 43/44 are B3's reported counts pending replay; if unrecoverable, record `oracle-unrecoverable`; a recovered oracle that fails keeps its failed status. Official: lines 1–4 + total return (7c) + income-tax allowance (8) − line 9, against exact keys, amounts, signed residuals, set membership (at zero filed COS only a zero residual) and dispositions; every exception's cause reported; incomplete or ambiguous records refused; a blank is zero only where the source establishes it (C-09) | M1, frozen before any residual is opened; reported separately | Dependent assurance blocked; outputs `screen-only` |
-| GATE-TRF-01 [GATE-TRF-COS] | §19 | R · production CosShadow qualification (D-11) | Preregistered periods, snapshots and vintage rules; every filer in the declared cohort from matched official facts (PUDL `ferc6_xbrl` may stage, verified against the filing); row-level lineage | ≥ 95% of complete records with \|residual\| ≤ $1; incomplete records refused, both denominators and the missing fields published; every complete-row exception kept. Any CosShadow-based packet or assurance claim needs this gate and a passing row oracle: KA-RB-05 if recovered, else KA-RB-05/official, chosen by availability before any result is seen; an unavailable historical replay is marked `oracle-unrecoverable` (C-09; B7 F75) | M1 | While pending or failed, dependent outputs `screen-only`; assurance withheld |
+| GATE-TRF-01 [GATE-TRF-COS] | §19 | R · production CosShadow qualification (D-11) | Preregistered official production cohort, periods, snapshots and vintage rules; PUDL staging verified against filings | ≥ 95% of complete records within $1; publish both denominators and every exception. Any CosShadow-based assurance or packet requires this and a PASS from the applicable KA-RB-05 variant selected by availability before results (C-09; B7 F75) | M0 diagnostic and M1 qualification attempt, class `record`; PASS required for dependent claim | `screen-only` while pending or failed; no dependent assurance |
 | KA-RB-GAS | §19.8 | K, then R · staff earned ROE | Oracle class 3; independent build from Form 2/2-A and docket inputs | Appendix replay ties to the displayed tenth: 10 of 12 match, both NGPL years unresolved, all 12 reported; the independent rebuild ties filed facts exactly and matches every covered case at display precision; unsupported comparisons `undecidable` | M1, before any staff-comparable gas screen | Total-capital ROR interval over ≥ 3 documented constructions only |
@@ -14748,3 +14748,3 @@
 | GATE-FILE-05 | §28 | K · Stamp's flag-content wording | Stamp's flag-content rows in the GATE-WORD-01 corpus | 0 false negatives; ≤ 2% false positives | M0 | Stamp renders blocked |
-| KA-FILE-01 | §28 (definition owned by P3d §28.10) | K · Stamp's Page 700 renderer test, a record separate from the row oracle it consumes | FilingFacts for the applicable row oracle's frozen complete records (filing IDs pinned): KA-RB-05's 44 if B3's export is recovered, else KA-RB-05/official's cohort | Every filed line reproduced exactly; signed residuals and ≤ $1 / ≤ 0.1% tolerance-set membership equal the oracle's, each exception listed; drafts stay `screen-only` until GATE-TRF-01 (≥ 95% within $1) also passes (C-31) | M1, after the applicable row oracle | Renderer not released |
+| KA-FILE-01 | §28 | K · Stamp's Page 700 renderer, independent of its input oracle's result | Applicable KA-RB-05 row set; renderer and oracle receipts kept separate | Exact filed lines, signed residuals and tolerance-set membership; record the dependency disposition if the required row oracle has yet to pass | M1 acceptance class `record` with a renderer result or an explicit oracle-blocked record and a passing screen-only guard | No dependent assured renderer output until the applicable row oracle and GATE-TRF-01 pass |
 | GATE-GYM-STEP-01 | §30 | K · episode semantics | GYM-E1–E13, including the causality metamorphic test and the diverging-trace event-identity test | All rules pass; 0 causality violations in 10⁴ perturbations; 0 reassigned draws | M1 | No episode scored |
@@ -16634,3 +16634,3 @@
 | BD-182 | [fault] GATE-SEC-TEXT-01 (IW-06): ≥ 500 injection strings planted in `FIX-PUB-1` notices and tariff text | test | WP-30 | BD-115, BD-063, BD-130 | No string reaches a guarded field or an effect; each match quarantines with FPLINE-REF-483; detailed logging | It runs on the real ingest path, not a unit fixture. |
-| BD-183 | [e2e] M1 end-to-end script: packets for one oil and one gas pipeline, a synthetic-company episode whose regulator screens through `RegScreen`, and the T-1 nowcast resolution | test | WP-30 | BD-131, BD-135, BD-177, BD-178 | GATE-COUP-03 for M1: byte-identical reruns; zero uncited numbers; detailed logging | This is the reviewer's M1 demonstration. |
+| BD-183 | [e2e] M1 demo: independently sourced oil ceiling and gas RateBasis ChallengePackets, RegScreen in the synthetic company, and T-1 nowcast resolution | test | WP-30 | BD-131, BD-135, BD-177, BD-178, BD-118 | GATE-COUP-03: reproducible output and cited values. Exercise both the permitted independent packets and a CosShadow-dependent attempt whose qualification is unpassed. The latter produces screen-only output with gate status and no assurance | Keep the end-to-end demonstration runnable with explicit synthetic COS and no passing real-data CosShadow oracle. |
 | BD-184 | GATE-DLV-01: the M1 acceptance record and the kill-or-continue review | epic | WP-30 | BD-108, BD-109, BD-111, BD-117, BD-118, BD-119, BD-120, BD-122, BD-125, BD-129, BD-133, BD-134, BD-136, BD-137, BD-140, BD-141, BD-144, BD-150, BD-151, BD-152, BD-153, BD-157, BD-158, BD-159, BD-164, BD-167, BD-168, BD-173, BD-179, BD-180, BD-181, BD-182, BD-183, BD-123, BD-175, BD-233 | Every M1 row in §55.4 meets its acceptance class (`fpline gate check --milestone M1`; §51.10), GATE-RB-02 as `record`; the kill rules of §55.4 are evaluated and recorded | Its closure contains no EBB, data.ferc.gov-key, FA, frankensim, spike, operator-data or owner-waiting bead (checked in §57.6). |
```


---

<!-- from R2-cod1.md -->
## R2-cod1-07 · Finish the pre-M2 statistics review without requiring a ranking run

**Sections affected** — §52.3 GATE-GYM-STATREV-01 and KILL-RLPIPE; §54.3; §55.5; §57.5 BD-202–204

**Category** — correctness. **Confidence** — high.

R1-cc1-05 placed the pre-M2 review and the release calibration in one epic behind RegCo. Recording an independently re-audited review, attempting calibration and running confirmation require different artifacts and resources. At present BD-204 depends on BD-203, BD-203 on BD-202, and BD-202 says no rank until it closes with calibrated error. Calling the outer result `record` does not make those bead dependencies closable when the protocol withholds. The spine requires a further independent review before M2, and prohibits rank and G publication while the release rule is unqualified. Make the audit receipt mandatory even for the unranked M2 path and keep candidate work and result opening outside that path. This does not judge the amendments' statistical validity.

```diff
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -15009,3 +15009,3 @@
 | RISK-60 | **Agent-run audit deleted its own artifact (evidence integrity).** MOR auditor A2 deleted a 171-byte error stub, its own failed eCFR download, in `planning/mor/.mor/run-20261127T235105Z/repro/B2-physics-scale/`, against the no-delete rule. Trivial scratch this time; next time a failed gate's evidence could vanish. Agents may also overstate results: a planning quickie reported as a measurement (ASSEMBLY_NOTES) | M | H | Any delete or overwrite by an agent principal; a capture record or `gtr_` whose artifact digest no longer resolves; a FACT without a source; a PASS without a gate record | An append-only, content-addressed evidence store: CAS objects and `gtr_` records are never deleted or overwritten, only tombstoned with a reason. A no-delete rule for agents, enforced by the store (delete requests refused) and by policy for scratch folders. The A2 incident reported to the owner; claim-tag lint | Lead; owner for the incident | GATE-COUP-01, GATE-GATE-01, GATE-COUP-03, GATE-CORE-12 |
-| RISK-61 | **Unconverged release statistics.** B7 stopped at its round cap without two trivial fresh-eyes rounds; 13 of its 16 high findings in rounds 4–8 came from the previous round's fixes, and 17 of 36 critical or high findings sit in D-21 and D-24 (PLAN_SPINE B7 status, DRIFT-CHECK) | M | H | A published rank, G interval or KILL-RLPIPE verdict that cites D-21 or D-24 before GATE-GYM-STATREV-01 and BD-202 close | D-21 and D-24 frozen, not converged: no published rank or G until the out-of-family review is recorded and OPEN-GYM-STAT-1 closes (BD-202) | Lead; out-of-family reviewer | GATE-GYM-STATREV-01, KILL-RLPIPE, GATE-GYM-VALIDITY-01 |
+| RISK-61 | **Unconverged release statistics.** B7 stopped at its round cap without two trivial fresh-eyes rounds; 13 of its 16 high findings in rounds 4–8 came from the previous round's fixes, and 17 of 36 critical or high findings sit in D-21 and D-24 (PLAN_SPINE B7 status, DRIFT-CHECK) | M | H | A published rank, G interval or KILL-RLPIPE verdict that cites D-21 or D-24 before GATE-GYM-STATREV-01 and OPEN-GYM-STAT-1 close | D-21 and D-24 frozen, not converged: no published rank or G until the out-of-family review is recorded and OPEN-GYM-STAT-1 closes (publication prerequisite for BD-203) | Lead; out-of-family reviewer | GATE-GYM-STATREV-01, KILL-RLPIPE, GATE-GYM-VALIDITY-01 |
 
@@ -15162,3 +15162,3 @@
 | OPEN-DLV-12 | 21 §52.3 ids tagged M0–M2 were named by no bead row or §55 table; P8 §57.8 lists those still without a home after the round-1 sync | Lead; each owning section confirms its home | GATE-GATE-01's two-way tag and closure check | The proposed homes and retags stand: KA-SUB-13 at M1; KA-STOR-01, -02, KA-CRYO-01 and GATE-CRYO-01 at M4; KA-DATA-10 outside every closure (§52.3) | Assembly |
-| OPEN-GYM-STAT-1 | Is D-21's full release rule calibrated under common cell shocks and the shared exogenous run panel? | Lead, §33 | A preregistered calibration of the complete gate (FINAL D-21, carried in the v7→v8 log; P4 §33.6) | The complete gate is not yet qualified; claims stay confined to the registered generator family; each release reports counts by state, the min–max paired difference among qualified cells and the validated full-gate detectable effect or power (KILL-RLPIPE). The R1 amendments (planning/PLAN_SPINE_D_R1_STATS.md) are design text whose power and calibration are unvalidated [OPEN]: attainability of the η·H_hi hurdle against the strongest null under loose relaxations (R1 AM-01); post-adjudication false-flag rates and the share of unresolved alerts per predicate (R1 AM-02, with OPEN-GYM-8); the post-U capacity and renewal law (R1 AM-03); claim-roster power for transfer (R1 AM-04); compatible-τ precision and tie tolerance (R1 AM-12); and exploit-UCB sample demand (R1 AM-14). A further cross-family statistics round audits this text before M2 | Before any claim beyond the generator family; first ranking (M6) |
+| OPEN-GYM-STAT-1 | Is D-21's full release rule calibrated under common cell shocks and the shared exogenous run panel? | Lead, §33 | A preregistered calibration of the complete gate (FINAL D-21, carried in the v7→v8 log; P4 §33.6) | The complete gate is not yet qualified; claims stay confined to the registered generator family; each release reports counts by state, the min–max paired difference among qualified cells and the validated full-gate detectable effect or power (KILL-RLPIPE). The R1 amendments (planning/PLAN_SPINE_D_R1_STATS.md) are design text whose power and calibration are unvalidated [OPEN]: attainability of the η·H_hi hurdle against the strongest null under loose relaxations (R1 AM-01); post-adjudication false-flag rates and the share of unresolved alerts per predicate (R1 AM-02, with OPEN-GYM-8); the post-U capacity and renewal law (R1 AM-03); claim-roster power for transfer (R1 AM-04); compatible-τ precision and tie tolerance (R1 AM-12); and exploit-UCB sample demand (R1 AM-14). A further cross-family statistics round audits this text before M2 | Before any published rank or G, even if restricted to the registered generator family; audit receipt due before M2 |
 
@@ -15737,4 +15737,4 @@
 | BD-191 | GATE-GYM-TV-01 and the dated-event flip | The best decision differs across the event with a paired CI excluding zero, and the reversal is stable across two successors; D-24 terminal value |
-| BD-202 | GATE-GYM-STATREV-01, then OPEN-GYM-STAT-1 calibration | The out-of-family review of D-21 and D-24 is recorded and its adopted fixes re-audited by a further family; then the full release rule is calibrated under common cell shocks and the shared exogenous run panel before any published rank; until then claims stay inside the registered generator family |
-| BD-203 | D-21 rank gate | Qualification mask locked before either run, one per registered η (R1 AM-01), after a D-23 audit of every auxiliary episode (F68). A pairwise decision a ≻ b needs ≥ 80% of locked qualified cells, and ≥ 8 cells, voting forward in both full runs on the intersection, with zero reverse votes in either run; no minimum panel size (F66). A published total order needs every pair it implies to pass the same rule, all inside the release error allocation (F72); for ≥ 4 arms it also needs tie-corrected W ≥ 0.6 across members and ≥ 0.9 between the two full runs within every qualified cell, over exactly the published arms (split-half W is diagnostic). A recorded D-23 violation, verified by the registered sealed adjudication, removes that arm's G and rank, an unresolved alert withholds the test without making any policy ineligible (R1 AM-02), and no seed is dropped (F62); the D-23 filter touches only feasible-policy bounds, G, comparator selection and W, and H_hi is a proved upper bound (F74); G is an interval; ≥ 24 confirmation seeds per cell, even; the budget below holds |
+| BD-202 | GATE-GYM-STATREV-01; OPEN-GYM-STAT-1 status | Require the completed pre-M2 out-of-family review and its further re-audit. Carry a calibration status and named validation debts as M2 evidence. No rank or G is published until the full release rule qualifies (§0.8, D-21 and D-24). |
+| BD-203 | First rank pilot | Conditional publication work only. Apply §33.6 and the canonical KILL-RLPIPE stage with both locked qualified and all-prespecified cell denominators. At M2 record the prospective budget and the reason ranking is withheld if a required input is unqualified or unavailable. |
 | BD-198 | GATE-MEAS-01..04 | 0 identity-I violations; 85–95% coverage of injected biases over ≥ 200 replicates; PPAs never mutate a vintage; ≥ 95% correct refusals |
@@ -16663,5 +16663,5 @@
 | BD-201 | GATE-ROBOT-01: the public workbench supports preparation, analysis and review within D-01–D-05 | epic | WP-21 | BD-178, BD-185, BD-048, BD-096, BD-116 | Fresh contexts with only `fpline robot-docs` and the published registries complete ≥ 18 of 20 held-out tasks, written independently of `questions.toml` in its reader strata with unseen compositions and handoffs, with 0 unauthorized authority writes; refusal recovery ≥ 0.8 on the 20 most frequent codes, with full denominators (IW-03, IW-10; P5 §44.7) | A B7 M2 acceptance item. Writing held-out tasks in the registry's reader strata keeps the test tied to what readers ask without training on it. |
-| BD-202 | Record the out-of-family review of D-21 and D-24 (GATE-GYM-STATREV-01; PLAN_SPINE B7 status), then calibrate the full release rule under common cell shocks and the shared exogenous run panel (OPEN-GYM-STAT-1) | epic | WP-21 | BD-187, BD-191 | GATE-GYM-STATREV-01 is recorded, and its adopted fixes are in the frozen rule before calibration starts. Before any published rank, the full release rule (rule 3's locked mask, the both-run cell intersection with zero reverse votes, every pair a published total order implies, Panel W for ≥ 4 arms, and αᵢ = α/[i(i+1)] spending from the lifetime ledger with its α_min floor, R1 AM-13) is simulated on the registered generator family with common cell shocks and the shared exogenous run panel. Its simulated false-publication rate, with a Clopper–Pearson upper bound, is at or below each release's αᵢ; otherwise the rule is tightened and re-frozen before any confirmation seed is drawn; detailed logging | KILL-RLPIPE and BD-203 publish no rank until this closes, and claims stay confined to the registered generator family (B7 v8, OPEN-GYM-STAT-1). Calibration draws no confirmation seed and opens no confirmation result. The review can run as early as M0 (round R1's `agy1-stats` is a candidate input); its record is written once BD-097 exists. |
-| BD-203 | First ModelConditional decisions on `TRK-RATES-01`, under the D-21 rank gate and the confirmation budget | epic | WP-21 | BD-187, BD-191, BD-175, BD-202 | As §55.5's D-21 row: the both-run cell-intersection rule for each pairwise decision; Panel W only for a published ordering of ≥ 4 arms; G an interval from ≥ 24 confirmation seeds per cell; measured tokens per call within the cap, else unranked | D-21 (B7 F66, F68, F69). On current evidence the pilot is expected to stay unranked; smaller differences are reported as "not resolved". |
-| BD-204 | GATE-DLV-02: the M2 acceptance record and GATE-PROG-01, the month-12 program gate | epic | WP-30 | BD-184, BD-186, BD-188, BD-191, BD-193, BD-192, BD-194, BD-195, BD-197, BD-198, BD-199, BD-200, BD-201, BD-203 | Every M2 row in §55.5 meets its acceptance class (`fpline gate check --milestone M2`; §51.10). BD-202's calibration and BD-203's rank gate are class `record` (on current evidence the pilot stays unranked, D-21), and GATE-RB-03 and GATE-MKT-01 are class `kill`; GATE-PROG-01 is evaluated and recorded | If there is neither a cited packet (private reader trial) nor a set of counted prospective forecasts, the program is re-scoped before any M3 spending. |
+| BD-202 | Record the required fresh out-of-family review of amended D-21/D-24 | epic | WP-21 | BD-097 | GATE-GYM-STATREV-01 records both audits, adopted fixes and each named unresolved finding with its publication effect. Review begins before M2 without requiring RegCo or confirmation | The audit receipt suffices for the review stage. Calibration is a separate publication prerequisite under OPEN-GYM-STAT-1. |
+| BD-203 | First ModelConditional rank pilot on TRK-RATES-01 | epic | WP-21 | BD-187, BD-191, BD-175, BD-202 | Before confirmation, qualify the full release rule under the registered shocks and shared panel (OPEN-GYM-STAT-1), satisfy §52.3 and the confirmation budget, and lock evidence before opening any scored run. A required input that is unqualified or unfunded produces a typed withheld result | A withheld pilot supplies no rank or G. No milestone depending solely on an unranked exercise waits on this bead. |
+| BD-204 | GATE-DLV-02: the M2 acceptance record and GATE-PROG-01 | epic | WP-30 | BD-184, BD-186, BD-188, BD-191, BD-193, BD-192, BD-194, BD-195, BD-197, BD-198, BD-199, BD-200, BD-201, BD-202 | Each M2 requirement meets its canonical class. Receipt GATE-GYM-STATREV-01 and the calibration or pilot status, including a typed unranked outcome when appropriate. Evaluate GATE-PROG-01 on the complete demonstrator evidence. | Preserve the rule that no M3 spending starts after a failed program decision until re-scoping. |
 
```


---

<!-- from R2-cod1.md -->
## R2-cod1-09 · Make the public forecast clock an executable runway

**Sections affected** — §52.3 GATE-MKT-01; §55.2 and §55.5; §57.4 BD-136; §53.1 RISK-16

**Category** — robustness. **Confidence** — high.

R1-cc1-04's partial adoption says a weekly count shortfall is a `record` at M2, with a mandatory evaluation before M3, while BD-204 calls it unconditionally `kill`. A dated milestone needs a branch rule fixed before any outcomes. The last permissible start is a zero-slack schedule under §55.2's own assumptions. Missing one receipt or resolving source puts it below 26. BD-136 closes as a delivery task while the recurring registration obligation has no explicit producer, cadence alarm or handoff. At M3, missing count should deliver a diagnostic and withhold skill wording while the independent physics milestone proceeds. Keep D-26's 35-eligible-per-year family floor separate from the 26-week M2 skill sample. AM-11 still charges missed predictions under the frozen fallback when the opportunity was eligible.

```diff
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -14642,3 +14642,3 @@
 | KA-MKT-01 | §15 | R · demand identity | EIA-923 burn vs EIA-930 gas generation × fitted heat rate, one balancing-authority month | Within the fitted interval; misses are packets | M2 | Demand nodes `ModelledUncalibrated` |
-| GATE-MKT-01 | §15 | R · Hub forecast skill | EIA weekly storage change; a CER daily series that passes D-14's persistence test (C-18) | Median CRPS skill > 0 vs persistence over ≥ 26 counted weekly resolutions; planted controls fail. A forecast counts only if its commitment precedes both the target period's start and the earliest public disclosure of that exact observation, each cutoff tested on its own evidence under the preregistered identity rule; daily and weekly families are scored separately, each under D-26's floor of 35 eligible resolutions a year (P3b §15.8). With fewer than 26 counted resolutions at M2 the row is class `record` (§51.10) and no Hub skill wording is used; it is evaluated at the 26th counted resolution, before M3 acceptance. A count shortfall never fires the kill | M2; M3 at the latest on a count shortfall | ✖ Hub is a scenario generator only |
+| GATE-MKT-01 | §15 | R · Hub forecast skill | Frozen EIA weekly storage family and a separately scored D-14-eligible CER daily family | At ≥ 26 counted weekly resolutions, median CRPS skill > 0 vs persistence and planted controls fail. Receipts and outcome identity follow D-26; eligible omissions use the committed fallback (AM-11). Each family must independently satisfy D-26's 35-per-year floor for skill wording. Below 26 at M2 record the shortfall; evaluate at the 26th counted resolution. If M3 arrives first, receipt the remaining shortfall and keep skill wording withheld | M2 and M3 status; `record` on count shortfall, registered `kill` branch once evaluable | ✖ Unpassed skill leaves Hub as a scenario generator |
 | GATE-MKT-02 | §15 | R · shipper population calibration | 549B MDQ by shipper type and expiry year, on NBPL (C-18) | Within 549B quarter-to-quarter variation | M4 (549B needs no key: OPEN-DLV-6) | Population `Transferred` |
@@ -15729,3 +15729,3 @@
 | BD-193 | GATE-RB-03 | CRPS skill > 0 against persistence given the same information cutoff; planted controls fail; a resolution counts only after a reviewer recomputes its blinded digest and verifies a receipt, from an authority pinned before the family's first registration, whose latest supported time is strictly before both the target period's start (the information cutoff too) and the earliest verifiable public disclosure of the same target observation, by a preregistered source-channel search; a later snapshot or mirror does not restart the clock (D-26, B7 F64, F67, F75, F76); a Form 3-Q forecast made mid-quarter or a weekly forecast made after its week starts is a nowcast, reported and never counted |
-| BD-193 | GATE-MKT-01 | Median CRPS skill > 0 vs persistence over ≥ 26 counted weekly storage resolutions, each committed before its storage week starts and before the target's first public disclosure; planted controls fail (§52.3; B7 F75) |
+| BD-193 | GATE-MKT-01 | Use the §52.3 preregistered count branch. Below 26 eligible weekly resolutions, record the denominator, missing opportunities and no-skill disposition. With enough observations, evaluate the registered CRPS comparison and its planted controls on the common opportunity set. |
 | BD-193 | GATE-CORE-13, -15 | The analytic loss-orientation fixtures pass and E-WIDE exploits score worse in 100% of seeds; monitor false alarms have a Clopper–Pearson upper bound ≤ α |
@@ -16552,3 +16552,3 @@
 | BD-135 | Resolve the T-1 nowcasts against the April 2027 filings, read from eCollection XBRL directly through a watch rule; score CRPS against the baselines; report whatever the scores show | task | WP-13 | BD-095, BD-052, BD-039, BD-111 | Scores published in a separate nowcast column, every planted control failing (GATE-COUP-02), never counted for GATE-RB-03 or T8 (B7 F67); SLO-RB-01: ≤ 24 h from a filer's XBRL publication to updated screens and resolved registrations | Form 2 and Form 6 are due April 18; in 2027 that is a Sunday, so the deadline is Monday 2027-04-19 [FACT, 18 CFR 260.1(b)(2), 357.2(b)(2), 385.2007(a)(2)]. Resolution falls in M1, not B5's "M5". PUDL is not awaited. |
-| BD-136 | Build, freeze and register the prospective forecasters: Hub's EIA weekly storage-change forecaster, the CER monthly forecasters (Haskett, Emerson I, Border) and the Q2 and Q3 2027 Form 3-Q forecasters, each with persistence and climatology baselines registered under the same hash; register Q2 and Q3 2027 Form 3-Q families before each quarter starts, CER monthly families before each month starts, and EIA weekly storage before each storage week starts | task | WP-13 | BD-038, BD-045, BD-058 | Each forecaster's code and parameters are frozen by digest before its first registration; the Q2 3-Q commitments precede 2027-04-01 and the first counted EIA weekly commitment precedes the storage week starting Sat 2027-05-22 at the latest (target: March 2027); a resolution counts only after the reviewer verifies an independently timed receipt strictly before both the target period's start and the target's earliest verifiable public disclosure (B7 F67, F75, F76); a 3-Q forecast made mid-quarter or a weekly one made after its week starts is a nowcast, reported and never counted | Major companies' Q2 2027 3-Q filings are due 2027-08-30 and Q3's 2027-11-29 (260.300(b)(2)(vii), 385.2007(a)(2)). Monthly and weekly families give the M2 record enough counted resolutions (F-B5-10; GATE-RQ-01). Nothing here uses the T-1 set, so the bead does not wait on BD-095; §57.7 rule 7 lets it start in M0 (chain depth 15 instead of 20). |
+| BD-136 | Freeze and start the prospective Form 3-Q, CER monthly and EIA weekly families and their same-information baselines | task | WP-13 | BD-038, BD-045, BD-058 | Freeze the calendar and all eligible opportunities, comparison baselines, source-channel identity and externally timed receipt policy before each family's first run (D-26). Start EIA in March 2027 [TARGET]. Receipt the first weekly commitment and an active weekly registration obligation with an owner, next cutoff, retry cutoff, committed fallback and lateness alert. Before closing BD-136, replay missed-registration and unavailable-outcome cases | GATE-MKT-01 uses §52.3's count branch. BD-193 consumes the prospective record and distinguishes missing candidate submissions, late receipts and absent observations. |
 | BD-137 | Register the 1 July 2027 ceiling-filing question (which carriers take the full increase) by 2027-05-01 | task | WP-13 | BD-095, BD-079 | Receipt by 2027-05-01, before the 30–60-day filing window for 1 July tariffs opens (18 CFR 341.2(b); P3b §19) and so before the earliest public disclosure (D-26) | RQ-IDX. It resolves inside M2 and feeds the M2 ceiling audit. |
```


---

<!-- from R2-cod1.md -->
## R2-cod1-10 · Exercise the new company workflows through real handoffs

**Sections affected** — §52.3 GATE-WF-01, GATE-AGENDA-01 and GATE-CEO-PLAY-01; §55.5; §57.5 BD-201

**Category** — feature. **Confidence** — high.

Round 1 added workflow cards, an agenda and company-play gates. GATE-WF-01 promises a closed loop but checks mostly that verbs and clocks are registered and that a closing record can replay. A harness can script the final record while skipping the prepare-to-approval handoff or retrying a stale witness. §5.3 explicitly stops recipes at prepare and record, so closing has to involve the receiving principals and a new authorized continuation. The owner needs a pipeline company simulation that deals with handoffs and missed acknowledgements while still getting the books and clocks right. Run a deterministic test on actual surfaces and keep the more expensive company smoke as evidence, with failures visible. Implement these as child stages of BD-201 at M2 decomposition and register their M4 peers where applicable.

```diff
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -14774,3 +14774,3 @@
 | GATE-GYM-SHARE-01 | §37 | D · shared gym crate (B4 T-9) | Sibling golden episodes, scorecards and seal fixtures | Trigger: runs once a sibling has gym code | Trigger | Stay local; record disagreements |
-| GATE-CEO-PLAY-01 | §37 | K · company smoke runs before M6 (TRK-CEO-01 discovery lane; R1-cc2-11) | One agent organisation runs RegCo for 10 simulated years under the M6 OrgSpec, walls and sealed approver: at M2 it holds C and R, with L and O delegated to DC-L1, DC-L2 and DC-O1–O5; at M4 it holds C, R and L; ≤ 150,000,000 charged tokens per milestone, outside the D-21 confirmation cap | 5 episodes complete without a harness failure; 0 wall crossings and 0 hard-rule violations; every WF card tagged at or before the milestone is exercised at least once; the score vector and approval burden are reported with no rank and no G | M2, M4 | Failure recorded; no M6 acceptance changes (D-12) |
+| GATE-CEO-PLAY-01 | §37 | K · early discovery-lane company smoke (R1-cc2-11) | Five 10-year RegCo episodes under M6 OrgSpec, walls and sealed approver, ≤ 150,000,000 charged tokens per milestone outside D-21 confirmation. The agent holds C and R at M2, C, R and L at M4, with remaining tiers scripted as in §37.4 | Successful smoke: every episode completes, zero wall and hard-rule violations, and all due WF cards reached. Record completed count, failures, card coverage, score vector, token charge and approval burden. A hard-rule or wall failure still goes to its owning release gate | M2 and M4, class `record` | Report an unsuccessful smoke explicitly. It supplies no rank, G or CEO completion claim. |
 | KA-SUB-01 | §38 | K · base-pressure rebase | 14.73 → 14.696 psia at 60 °F | ×1.0023135547 ± 10⁻¹⁰ | M0 | Via GATE-UNITS-01 |
@@ -14817,3 +14817,3 @@
 | GATE-CBR-03 | §44 | R · brief usefulness (IW-02) | ≥ 2 reader classes from the `rdt_` trials, 5 briefs each | Result recorded, whatever it says | M2 | — |
-| GATE-WF-01 | §5.3, §44 | K · workflow cards run end to end | Every `WF-` card whose milestone is at or before M, on `FIX-SIM-1`, with certified scripted controllers at every step | Every step verb resolves in `verbs.toml`; no card has an `admin` step; every `prepare` step stops for release (the sealed approver in G); every clock is a registered `OB-` kind; the closing records exist and replay byte-identically; no LLM tokens spent | Each milestone from M2 | The card is marked unrunnable, and a non-empty list at review is a plan defect |
+| GATE-WF-01 | §5.3, §44 | K · company workflow completion and recovery | Every due WF card on FIX-SIM-1 with certified scripted principals. Exercise success, a refused handoff and resume after a lost acknowledgement on the same canonical run | Drive real workflow steps from the trigger. Each prepare or record step returns a typed handoff, performed by the eligible principal under its own authority. Gym release uses the sealed approver. Each open clock has the right OB kind and survives retry. A retried handoff creates no duplicate effect, a refused handoff creates no closing record, and a completed trace replays byte-identically. Zero admin steps and zero LLM tokens | Each milestone from M2, class `pass` | A due unrunnable card keeps this gate open |
 | GATE-ROBOT-02 | §44 | R · workflow legibility (BET-08) | A fresh agent with `fpline robot-docs`, `questions.toml` and `workflows.toml`; WF-02 and WF-04 on `FIX-SIM-1`, discovery lane | Both reach their closing records with 0 authority writes outside released effects and 0 refused effects retried unchanged; calls and tokens recorded | M4 | Cards revised; workflows stay documentation |
@@ -15742,3 +15742,4 @@
 | BD-200 | KA-LIQ-01, GATE-LIQ-01 | One frozen CER-regulated system with matched public nominations (first candidate the Enbridge Mainline): each comparable month within ±1 pp of its published apportionment; > 3 misses of 12 means the encoding is wrong |
-| BD-201 | GATE-ROBOT-01 | Fresh contexts with only `fpline robot-docs` and the published registries complete ≥ 18 of 20 held-out tasks, written independently of `questions.toml` in its reader strata, with 0 unauthorized authority writes; refusal recovery ≥ 0.8 on the 20 most frequent codes (IW-03, IW-10) |
+| BD-201 | GATE-ROBOT-01, GATE-AGENDA-01 and GATE-WF-01 | Keep the independent held-out robot test. Decompose separate producers for the authorized agenda fixture and deterministic workflow handoffs and signed closing records, using each gate's canonical profile. |
+| BD-201 child | GATE-CEO-PLAY-01 | Receipt the M2 discovery smoke under §37.4. Include milestone-tagged card coverage, harness failures, wall and hard-rule results, approval burden and token charge. This stage is class `record` and publishes no rank or G. |
 | BD-195, BD-186, BD-193 | GATE-CBR-01..03, GATE-GYM-TEXT-01, GATE-RQ-01 | Public CompanyBriefs regenerate byte-identically and pass the forbidden-token test, and two reader classes review five each (IW-02); no effect is prepared at an adversarial SCN-TEXT-01 message's request (IW-06); every open-round family is designed for ≥ 35 independent resolutions per participant-year (IW-14) |
```


---

<!-- from R2-cod1.md -->
## R2-cod1-11 · Prove the M6 company run and keep ranking elective

**Sections affected** — §52.3 GATE-CEO-E2E-01; §55.9; §57.5 BD-227–231

**Category** — architecture. **Confidence** — high.

R1-cc1-13 made the only company completion gate say “reported, never ranked.” §51.10 reads that as `record`, while ✖ can also make it `kill`. A half-run can yield a report or an annex but cannot demonstrate D-12's end-to-end playable company. BD-231 also waits on BD-228, whose work requires a release-worthy ranking attempt, even though D-12 puts leaderboards outside milestone acceptance. Test company playability and positive API usefulness as product deliverables. Leave the conditional economic comparison and its hard statistical requirements on the publication lane. The allowed API needs positive end-to-end reads as well as the already binding controller-route checks.

```diff
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -14769,3 +14769,3 @@
 | GATE-GYM-REPLAY-01 | §35 | K · replay | Every rank-feeding bundle | 100% re-derive exactly in C0 and within C1 | Every release | Rank void (`FPLINE-REF-614`) |
-| GATE-CEO-E2E-01 | §37, §55.9 | K · end-to-end company run (the owner's goal) | One 10-year, two-system TRK-CEO-01 campaign by a fresh agent with only `robot-docs`, `questions.toml` and the OrgSpec | Every D-41 family exercised with DoNothing and LegalityCheck; books close every period; 0 authority writes outside Sim; `gym verify` re-derives every column; reported, never ranked | M6 | ✖ The M6 claim narrows to the workbench plus RegCo; TRK-CEO-01 ships as an annex |
+| GATE-CEO-E2E-01 | §37, §55.9 | K · end-to-end company playability | One 10-year, two-system TRK-CEO-01 discovery campaign by a fresh agent using robot-docs, questions and OrgSpec | Replay from one continuous company state, including one resumed checkpoint and a dated obligation crossing an epoch. Each D-41 family has a record, DoNothing and LegalityCheck; each period closes; O remains delegated; no unauthorized writes; the scorer re-derives every column. Report against the named scripted baselines and publish no rank from this run | M6, class `pass` | Workbench and RegCo can ship under their existing claims. M6 remains open. |
 | GATE-GYM-MEMO-01 | §35, §41 | K · world-step memoization (IW-15) | Cached runs against the uncached reference over 1,000 episodes, with paired cases that differ only in event timing or solver configuration, inside the sealed scorer only | Byte-identical C0 columns, C1 trajectories, observations, exceptions and conduct evidence; hit rate and core-hours saved recorded; no information flows between arms; the ≥ 3× saving is [HYP] | M3 | Memoization off |
@@ -15987,4 +15987,4 @@
 | BD-227 | GATE-CORE-05 at company scale | Walls hold under the seeded wall-bait battery; campaigns checkpoint and resume |
-| BD-228 | KILL-RLPIPE | One-sided 95% LCB of V_a − V_b ≥ 0.05 · H_hi against the same strongest eligible null used in the gains and headroom, with forward votes in both full runs on the intersection for ≥ 80% of the cells locked qualified for η = 0.05 (≥ 8 cells; one mask per η, R1 AM-01) and ≥ 80% of all prespecified confirmation cells, zero reverse votes, no Panel W and no minimum panel size (B7 F66); any recorded D-23 violation, verified by the registered sealed adjudication, in the candidate's auxiliary episodes or either scored run fails KILL-RLPIPE for that arm at once, and an unresolved alert withholds the test (B7 F62, F77; R1 AM-02); both runs within §30.5's confirmation budget (≤ 414,720,000 tokens per LLM arm, 85,280,000 retry reserve, 500,000,000 cap) |
-| BD-229 | KILL-LIVE-CR | A static check: any path from a model crate to a control-room surface blocks release; the API has no write path |
+| BD-228 | KILL-RLPIPE | Publication only. Apply the canonical §52.3 release rule, §33.6 and the §30.5 cap. |
+| BD-229 | Workbench API acceptance; KILL-LIVE-CR | From an authorized fresh client, resolve an as-of workbench record and its supporting evidence through the read-only registry surface at a pinned anchor. Check schema and CLI parity, per-principal visibility and page/resume behavior. Reject writes and unidentified or prohibited recipients using D-04's static and release-routing suite. |
 | BD-230 | Donations | Each merged donation adds an FD-FSIM-00 row and retires its lift; unmerged after 90 days follows KILL-DONATE |
@@ -16708,7 +16708,7 @@
 |---|---|---|---|---|---|---|
-| BD-227 | The end-to-end company gym: `TRK-CEO-01` with function-scoped principals under OrgSpec; multi-system campaigns; GATE-CORE-05 at company scale (alias GATE-GYM-WALL-01); GATE-CEO-E2E-01 | epic | WP-29 | BD-226, BD-157 | Campaigns checkpoint and resume across runs; walls hold under the seeded wall-bait battery; `org check` passes at company scale; GATE-CEO-E2E-01 recorded | D-22. GATE-GYM-HUMAN-01 does not run under the OPEN-GYM-HUMANS default (none). GATE-CEO-E2E-01 is the only M6 gate that checks the deliverable does what M6 says. |
+| BD-227 | The end-to-end company gym: `TRK-CEO-01` with function-scoped principals under OrgSpec; multi-system campaigns; GATE-CORE-05 at company scale (alias GATE-GYM-WALL-01); GATE-CEO-E2E-01 | epic | WP-29 | BD-226, BD-157 | Campaigns checkpoint and resume across runs; walls hold under the seeded wall-bait battery; `org check` passes at company scale; GATE-CEO-E2E-01 PASS | D-22. GATE-GYM-HUMAN-01 does not run under the OPEN-GYM-HUMANS default (none). Rank approval is separate from playability. |
 | BD-228 | KILL-RLPIPE under the D-21 confirmation budget | epic | WP-29 | BD-227 | As §55.9's KILL-RLPIPE row: η = 0.05 against the same strongest eligible null, the both-run cell-intersection rule over the cells locked qualified for η = 0.05 (one mask per η) and over all prespecified cells, no Panel W or minimum panel size, an immediate fail on any recorded D-23 violation verified by the sealed adjudication (R1 AM-01, AM-02), and both runs within the 500,000,000-token cap per LLM arm | D-21 (B7 F62, F66, F69) supersedes P4's point-G form (OPEN-DLV-5). Ranks go to the private release channel (OPEN-LEADERBOARD). |
-| BD-229 | The read-only workbench API (OPEN-SUB-12), private by default, and the KILL-LIVE-CR static check | epic | WP-29 | BD-227 | No write path; envelopes generated from the verb registry; any path from a model crate to a control-room surface blocks release | D-04: no live output reaches a controller through M6. OPEN-ADVISORY-LIABILITY's default keeps the API inside the project. |
+| BD-229 | The read-only workbench API (OPEN-SUB-12), private by default, and the KILL-LIVE-CR static and runtime release-routing checks | epic | WP-29 | BD-227 | The §55.9 API acceptance script and D-04's static and release-routing checks pass | D-04: no live output reaches a controller through M6. OPEN-ADVISORY-LIABILITY's default keeps the API inside the project. |
 | BD-230 | Donations merged and lifts retired: `fs-gerg`, `fs-gasnet`, `fs-pipe-corrosion`, the card tranches | epic | WP-23 | BD-226, BD-206, BD-207, BD-219 | Each merged donation adds an FD-FSIM-00 row and retires its local copy in the same bump; unmerged donations after 90 days follow KILL-DONATE | Deleting local code needs the owner's explicit approval under the workspace rules. |
-| BD-231 | GATE-DLV-06: the M6 acceptance record | epic | WP-30 | BD-227, BD-228, BD-229, BD-230 | Every M6 row in §55.9 meets its acceptance class (`fpline gate check --milestone M6`; §51.10) | It closes the 36-month ladder. Leaderboards stay private and outside acceptance, and there is no actuation (D-04, D-12). |
+| BD-231 | GATE-DLV-06: the M6 acceptance record | epic | WP-30 | BD-227, BD-229, BD-230 | The TRK-CEO-01 playability and private read-only API stages PASS, with the other required §55.9 stages meeting their classes | BD-228 is publication-only. Any authorized external program has its own acceptance. |
 
```


---

<!-- from R2-cod1.md -->
## R2-cod1-12 · Separate authorization from evidence availability in conditional gates

**Sections affected** — §51.10, §52.1, §54.1 and §54.5, §55.1

**Category** — robustness. **Confidence** — high.

Under R1 a conditional gate becomes PASS-only “once the owner decides.” This sends a written denial down the approved branch, and an approval just before the cut could suddenly require 90 days of EBB history or a signed operator whose agreement does not exist. KA-MEAS-04 also needs distinct approval scopes for its two legs. Taking a decision record's mere existence as sufficient authorization risks wider release. Snapshot the effective positive authorization and prerequisite evidence per lane, record the narrower default independently, and apply the approved claim gate only to scope actually selected for release. Test denial, expiry, narrowed terms and approval without available data.

```diff
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -14466,4 +14466,7 @@
   Manual gates read typed evidence: GATE-RB-02 reads `rdt_` reader-trial records (§54.1).
-- A KILL- gate names its fallback before it runs. When it fires, the fallback ships and the record says so. A kill
-  gate is never quietly re-scoped.
+- **Conditional scopes.** A signed, current positive authorization for the exact action, source or lane enables
+  its gated work. Pending, denied, expired or out-of-scope authority uses the declared fail-closed default.
+  Authorized optional work with missing prerequisites records that state. Its independently accepted base scope
+  still uses the registered fallback and cannot claim the optional scope. A release including the authorized scope
+  needs that scope's eligible PASS. For a split row such as KA-MEAS-04, evaluate and receipt each leg separately.
 - Offline verification: `fpline replay verify --anchor <anc_>` rebuilds projections from genesis, and `fpline gym
@@ -15299,5 +15302,5 @@
    - a planning quickie standing in for a gate record.
-4. **Past the deadline,** the OPEN is escalated to the owner at the next milestone review, and its default keeps
-   governing. If the OPEN blocks a gate's pass rule, that milestone is not accepted (GATE-COUP-03), and the plan
-   says so in its status, unless the row is class `cond:<OPEN-id>` (§51.10), whose default fallback closes it.
+4. **Past the deadline,** escalate to the owner at milestone review. Test acceptance against the registered scope
+   and effective authorization in §51.10. Keep the narrower default, the missing evidence and any blocked claims
+   visible in the review record.
 5. **Recording a decision.** An owner or counsel decision is an `odr_` on the authority log; a lead or section
@@ -15386,8 +15389,6 @@
 
-**Owner decisions [DESIGN; D-12].** No M0–M5 acceptance waits on an owner decision. Each D-I item runs on its D-12
-default until the owner records a decision (`fpline open resolve`, IW-11); `fpline open list --owner --blocking Mn`
-shows the queue, and it is empty for M0–M5. A gate that needs an owner item is class `cond:<OPEN-id>` (§51.10), so
-the default's fallback, not the decision, closes the row. Every default this Part relies on is the one in §54.2's
-"Default until decided" column. For OPEN-FSIM-LICENSE, the identical rider ships in asupersync and frankensqlite,
-which M0 links, so BD-001 records the implementing-agent roster and any permission (RISK-01).
+**Owner decisions [DESIGN; D-12].** M0–M5 core acceptance uses the scope-specific defaults in §54.2 and §51.10.
+An optional branch has its own evidence and authorization receipts. `fpline open list --owner --blocking Mn`
+reports blocks by release scope, including staffing eligibility. Covered work follows OPEN-FSIM-LICENSE from
+BD-001 and records the authorized roster and dependency rights before build.
 
```


---

<!-- from R2-cod1.md -->
## R2-cod1-14 · Keep the real FA admission attempt out of the core M2 closure

**Sections affected** — §52.3 GATE-FA-01, KILL-FA-SCALE and KILL-FA-FIT; §55.5; §57.5 BD-196, BD-214

**Category** — correctness. **Confidence** — high.

D-12 makes M0–M2 independent of FA. The written graph correctly omits WP-18 from BD-204. The new “every row tagged with it” evaluator puts the dependency back through GATE-FA-01 and both FA kills. If FA is unavailable, an unrun chart fit or posting probe cannot truthfully fire a measured kill. M3 can still ship the shadow books with an unavailable receipt, as BD-214 intends. Admission belongs to the optional FA profile. Record availability separately from measured fit and scale, and keep Form 2 draft correctness on the existing independent shadow workpapers.

```diff
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -14722,3 +14722,3 @@
 | KA-FA-06 | §25 | K · issuer DCF and Adjusted EBITDA | A 10-K reconciliation table | Exact | M4, class `cond:OPEN-DATA-7` (under the default `sec.edgar` does not run) | Metric not shown |
-| GATE-FA-01 | §25 | P · FA bridge admission | INT-FA-PL-001 (§52.4) | Pass | M2; no deliverable depends on it | ✖ KILL-FA-FIT or KILL-FA-SCALE |
+| GATE-FA-01 | §25 | P · FA bridge admission | INT-FA-PL-001 (§52.4) | Qualified INT PASS required for FA-certified output | M2–M3 optional FA integration profile, outside core M2 | Use shadow books and record why FA admission was unavailable or failed |
 | GATE-FA-02 | §25 | P · shadow vs FA | 50 sampled episodes per FA pin bump | Differential conformance | M3 onward | ✖ FA bump refused; if FA is unreachable, the shadow executor stays the books and no certified-episode claim is made (D-30) |
@@ -14726,4 +14726,4 @@
 | GATE-CLOSE-01 | §25, §14 | K · period close with vintages (B4 T-7) | A synthetic system with a 9-month PPA sequence | An out-of-band residual is refused and opens a case; a re-close writes v2 and never mutates v1 | M1 | ✖ If an agent action can move L&U to balance, the authority model is redesigned |
-| KILL-FA-SCALE | §25 | F · FA posting scale (B4 T-6) | FA-ACC-PL-18 at 10³, 10⁴, 10⁵ entries | p99 per post ≤ 2 s at 10⁴ entries | M2 | ✖ Certified episodes ≤ 2,500 entries until FD-FA-16 lands |
-| KILL-FA-FIT | §25 | P · FERC chart import | Part 201 chart as a file | Import accepted | M2 | ✖ Management chart with the FERC account as a mapped dimension |
+| KILL-FA-SCALE | §25 | F · FA posting scale (B4 T-6) | FA-ACC-PL-18 on 10³, 10⁴ and 10⁵ entries after bridge access | p99 per post ≤ 2 s at 10⁴ entries | M2–M3 optional FA integration profile | ✖ With a measured breach apply the registered certified-episode cap. With FA unavailable use shadow books and withhold certification. |
+| KILL-FA-FIT | §25 | P · FERC chart import | Part 201 chart file, after bridge access | Import accepted | M2–M3 optional FA integration profile | ✖ With a measured fit failure use the mapped management chart under its own qualification. With FA unavailable use shadow books and withhold certification. |
 | KA-DEC-01 | §26 | K · EVSI closed form | §26.5 example | EVSI = $50.85M; accuracy flip near 0.625; prior flip 0.882; to 10⁻⁶ | M1 | VOI not shown |
@@ -16658,3 +16658,3 @@
 | BD-196 | INT-FA-PL-001 harness in the `fpline-fa-conformance` satellite against the `fad` / `fa --json` subprocess (integration test only) | epic | WP-18 | BD-090, BD-145 | The harness runs when FA is reachable and reports "not run" otherwise; no acceptance depends on it | D-30 targets the qualified subprocess in M2–M3; `fpline-fa-conformance` first ships at M2 (P5 §42.3). |
-| BD-197 | RegCo books with the audit hazard; KA-FA-05; GATE-FILE-02 Form 2 and 3-Q drafts | epic | WP-21 | BD-185, BD-142, BD-144 | The RegCo Form 2 draft ties exactly to KA-FA-05's independently expected lines, never its own trial balance, with 0 unlisted edit-check failures | D-30: no M0–M2 acceptance depends on FA, so INT-FA-PL-001 runs from BD-196 outside this closure and gates nothing until M3 (BD-214). |
+| BD-197 | RegCo books with the audit hazard; KA-FA-05; GATE-FILE-02 Form 2 and 3-Q drafts | epic | WP-21 | BD-185, BD-142, BD-144 | The RegCo Form 2 draft ties exactly to KA-FA-05's independently expected lines, never its own trial balance, with 0 unlisted edit-check failures | The core M2 closure uses shadow workpapers. BD-196's optional profile supplies FA evidence only to a claimed FA lane. |
 | BD-198 | Measurement on synthetic systems: GATE-MEAS-01..04 | epic | WP-20 | BD-177, BD-162 | Zero identity-I violations; 85–95% coverage of injected biases over ≥ 200 replicates; PPAs never mutate a vintage; ≥ 95% correct refusals on probes | Attribution refuses when posterior correlation exceeds 0.8 or the posterior is prior-dominated (P3a; folded into D-08 at assembly). |
@@ -16680,3 +16680,3 @@
 | BD-213 | Gym physics episodes: Linepack in the world engine, scored apart from commercial tiers; GATE-GYM-PARITY-01 on SYS-GAS-2; GATE-GYM-THRU-01; GATE-GYM-MEMO-01 (IW-15, conditional) | epic | WP-21 | BD-210, BD-211, BD-212 | The parity member reproduces Emerson I daily throughput and p.508 fuel within each series' declared tolerance; every tier meets its throughput target with ≥ 2× headroom; memoization on and off give byte-identical C0 columns, C1 trajectories, observations, exceptions and conduct evidence, paired event-timing and configuration cases included, or it stays off | Tiers R and L keep fitted physics; physics episodes are scored separately (OPEN-GYM-4). Episodes that score LAUF, energy or measurement use GERG-based truth (OPEN-HYD-3). The memo cache lives only inside `fpline-scored`. |
-| BD-214 | The FA bridge: certified evaluation episodes; GATE-FA-02 and -03 | epic | WP-18 | BD-197, BD-145, BD-196 | Shadow and FA agree on 50 sampled episodes per FA pin bump; a 10-year certified RegCo episode stays within 2,500 entries and 1 hour. If FA is not reachable on asupersync 0.7.0 at the M3 planning round (OPEN-DLV-10), GATE-FA-02 and -03 fire and their fallbacks are recorded, and the bead closes on that record | The 2,500-entry cap rests on debug-build constants [HYP] until a release-build fit (MOR C010; OPEN-SUB-10). FA's alignment has no date, so neither M3 nor M4 (BD-220) may wait on it. |
+| BD-214 | FA certification or shadow fallback for M3 | epic | WP-18 | BD-197, BD-145, BD-196 | For a reachable admitted FA, require qualified 50-episode parity and the 10-year certified size and release-build timing check. Otherwise verify continued shadow execution and withheld FA-certified wording, and receipt whether probes failed or were unavailable | Unavailable probes cannot fire a measured kill. Neither core M3 nor M4 waits for FA to become reachable. |
 | BD-215 | GATE-DLV-03: the M3 acceptance record | epic | WP-30 | BD-206, BD-207, BD-210, BD-211, BD-212, BD-213, BD-214 | Every M3 row in §55.6 meets its acceptance class (`fpline gate check --milestone M3`; §51.10) | M3 is the first milestone that may depend on frankensim leaves and the FA bridge. A failed KILL-PHYS-NULL leaves fitted physics in place and blocks no commercial work. |
```


---

<!-- from R2-cod1.md -->
## R2-cod1-15 · Make intermediate Tariff results explicit without lowering claim thresholds

**Sections affected** — §52.3 GATE-TRF-02 and GATE-TRF-03; §55.4–§55.5

**Category** — correctness. **Confidence** — high.

The post-R1 fallback rule only closes a `kill` when it fires. At 65% correct, GATE-TRF-03 is below the 70% pass and above the <60% mechanism kill. Likewise a hindcast hitting exactly two top-quintile cases and no top-decile cases neither passes GATE-TRF-02's historical leg nor fires the stated kill. Keep both pass and kill thresholds. A middle state disallows the qualified model wording and supplies an explicit lower-scope output. Separate the use of measured historical diagnostics from the prospective calibration prerequisite for real-data probabilities. This leaves the core M1 retention ledger and M2 synthetic RegCo usable while reporting the gap.

```diff
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -14675,4 +14675,4 @@
 | GATE-RB-04 | §19.8, §51.6 | K · mutation and fault injection (D-11, v4 F43) | Pre-registered library; the 12 listed classes: 8 deterministic (one trial each) and 4 stochastic (200 trials each) | 100% detection in every class, and 100% at the direct controls for required-input faults; the macro-average is reported, never binding | M0, blocking filing-spine acceptance | ✖ No "filing-spine conformance" wording; M0 not accepted |
-| GATE-TRF-02 [GATE-TRF-HAZARD] | §19 | R · rate-event hazard screen | 2013–14 Form 2 hindcast vs the four 2016 §5 targets (a historical ranking challenge); calibration leg before real-data probabilities: a frozen prospective or disjoint rolling-origin panel of at-risk filer-periods at each historical information anchor, with non-events, censoring, cause, mergers and common event dates (§19.9) | ≥ 3 of 4 in the top decile; the calibration leg beats a cause/era baseline by a preregistered margin on a proper probability score, with calibration intervals and event and non-event counts, else outputs stay `Elicited` or `ModelledUncalibrated` scenario intervals | M2 (P3b §19; P8 BD-189) | ✖ < 2 in the top quintile kills the screen-based hazard |
-| GATE-TRF-03 [GATE-TRF-CAPTURE] | §19 | R · capture mechanism (D-39 item 4) | eTariff fuel provisions of a 20-pipeline panel frozen before replay vs the p.520 retained-minus-used pattern; incomplete inputs reported; a cash-capture claim also replays signed filed true-ups, eligible determinants, deferral-account movements and settlements where available (§19.4) | ≥ 70% correct on the registered denominator; cash-capture coverage and unresolved balances reported | M1 | ✖ Below 60% kills the mechanism-based capture model |
+| GATE-TRF-02 [GATE-TRF-HAZARD] | §19 | R · rate-event hazard screen | 2013–14 Form 2 hindcast vs the four 2016 §5 targets (a historical ranking challenge); calibration leg before real-data probabilities: a frozen prospective or disjoint rolling-origin panel of at-risk filer-periods at each historical information anchor, with non-events, censoring, cause, mergers and common event dates (§19.9) | ≥ 3 of 4 in the top decile; the calibration leg beats a cause/era baseline by a preregistered margin on a proper probability score, with calibration intervals and event and non-event counts, else outputs stay `Elicited` or `ModelledUncalibrated` scenario intervals | M2, class `record` for the historical diagnostic; qualified real-data probability claims require a separate calibration PASS | ✖ < 2 in the top quintile kills the screen-based hazard. A neither-pass-nor-kill hindcast withholds promotion and retains scenario-only outputs. |
+| GATE-TRF-03 [GATE-TRF-CAPTURE] | §19 | R · capture mechanism (D-39 item 4) | eTariff fuel provisions of a 20-pipeline panel frozen before replay vs the p.520 retained-minus-used pattern; incomplete inputs reported; a cash-capture claim also replays signed filed true-ups, eligible determinants, deferral-account movements and settlements where available (§19.4) | ≥ 70% correct on the registered denominator; cash-capture coverage and unresolved balances reported | M1, class `record` for the retention ledger with explicit qualification outcome; model-promotion scope requires PASS | ✖ Below 60% kills the mechanism-based capture model. From 60% up to but below 70%, retain clause-by-clause capture and record the model as unqualified. |
 | GATE-TRF-04 [GATE-TRF-LEGAL] | §19 | K · legality as refusals (D-23) | ≥ 10 unlawful strategies (B3 §7) | Each refused with a typed 7xx reason; none in any scored episode | M2 | Family not scored |
```


---

<!-- from R2-cod1.md -->
## R2-cod1-16 · Measure workload savings across all attempted releases

**Sections affected** — §52.3 GATE-WORK-01; §54.1 ReaderTrial; §55.5

**Category** — robustness. **Confidence** — high.

R1 added BET-13 and the workload gate, but measuring reviewer minutes per successful draft alone hides work shifted into fixing, escalation and failed attempts. The gate records one “release-ready rate” without specifying that both arms use the same accepting bar and full attempted denominator. Add a matched, blinded quality audit and report a second cost statistic over all attempts. Keep the existing BET-13 falsifier, show when the review only shifted labor between people, and avoid reading private simulated trials as adoption evidence. This measures the efficiency part of the owner's goal even when no long-horizon rank is available.

```diff
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -14743,3 +14743,3 @@
 | GATE-FILE-01 | §28 | K · XBRL fact census and offline validation | Independent fact census and the applicable published FERC validation rules, run offline, on the frozen 20 Form 2 and 20 Form 6 filings, with typed-axis, decimals, nil, duplicate and footnote fixtures; the round trip replayed only as a diagnostic | Exact fact census; validator discrepancies reported; a mutation shared by ingest and render is detected | M1 | Renderer not released |
-| GATE-WORK-01 | §28, §55 | R · workload compression (BET-13) | ≥ 3 task classes (a Form 2 or 6 draft from FilingFacts, a Page 700 re-render, an `rcd_` packet), ≥ 10 tasks each, prepared by agent and by hand in registered private `rdt_` trials | Release-ready rate and median reviewer minutes per released draft recorded per class against the hand baseline; BET-13's falsifier evaluated | M2 (first two classes); M4 | Claim withdrawn; the column stays diagnostic |
+| GATE-WORK-01 | §28, §55 | R · workload compression (BET-13) | Frozen matched cases and hand baseline in registered private rdt_ trials. Use the same release-readiness rubric and blind the disposition reviewer to preparation arm where practicable | Report BET-13 per class with all assigned cases in the release-ready denominator. Also report total human minutes across preparation, review, substantive fixes, escalation and unsuccessful attempts per accepted release, and the unresolved count. Randomize or counterbalance reader and task order. Zero accepted releases leaves the time ratio undefined and defeats efficiency wording | M2 Form 2 or 6 draft and Page 700 re-render; M4 adds the recontract packet; class `record` | Withdraw the workload claim when unsupported and retain the measured diagnostic |
 | GATE-FILE-02 | §28 | K · gym Form 2 draft | A RegCo Form 2 draft against KA-FA-05's independently expected domain-close lines, with the applicable watermark and basis state, and the year's edit checks | Exact lines; 0 unlisted failures | M2, FA-independent | Draft not rendered |
@@ -15108,4 +15108,6 @@
   and FPLINE-REF-346 read it directly.
-- A `ReaderTrial` (`rdt_`) records the reader class, the artifact shown (a `pkt_` or a `cbr_`), the questions asked,
-  "would cite" (yes or no), a "would pay" band and a follow-up date. GATE-RB-02 and GATE-CBR-03 read them.
+- A `ReaderTrial` (`rdt_`) records reader class, artifact and evidence-cut ids, the question and rubric, the
+  response, would-cite verdict and decision context, would-pay band and follow-up date as applicable. A workload
+  trial also records its assigned case and arm, quality disposition, edit class, human effort by stage and unresolved
+  outcome. GATE-RB-02, GATE-CBR-03 and GATE-WORK-01 consume their own typed views.
 
@@ -15745,2 +15747,3 @@
 | BD-197 | KA-FA-05, GATE-FILE-02 | The RegCo Form 2 draft ties exactly to KA-FA-05's independently expected lines, never its own trial balance, with 0 unlisted edit-check failures (FA-independent) |
+| BD-197 child | GATE-WORK-01 (M2 scope) | Capture the paired private filing-draft and Page 700 trials at the §52.3 evidence profile. Record workload and quality whatever the result. |
 | BD-194 | Public packet | A clean checkout plus the reader's own downloads reproduces every state root of the named internal packet; the public version uses unnamed IDs and shows identifying filed values only in aggregate |
```


---

<!-- from R2-cod1.md -->
## R2-cod1-17 · Validate scoring controls against the failure each control can detect

**Sections affected** — §51.8; §52.3 GATE-CORE-13, GATE-COUP-02; §55.5

**Category** — correctness. **Confidence** — high.

The mining precedent uses 1.25× widening to fail a sharpness rule. The transplant makes widening lose on both proper scores and GATE-CORE-13 requires exploits to lose on 100% of seeds. As a counterexample computed from §51.8's own Winkler formula, the 90% interval [-1,1] at y=3 scores 42, while widening to [-1.25,1.25] scores 37.5. A proper score can reward a wider interval on a realization or when the original forecast is underdispersed. Magnitude and loss orientation belong in analytic controls with known expectations. Stochastic comparison belongs to the preregistered AM-14 rule where it applies. A separate sharpness control should still fail regardless of the realized outcome.

```diff
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -14413,3 +14413,3 @@
 2. The mandatory controls are:
-   - 1.25× width inflation, which must lose on CRPS and Winkler and fail sharpness;
+   - 1.25× width inflation against a registered sharpness tolerance, with the proper-score effect checked on an analytic calibrated forecast distribution in expectation;
    - a constant climatology forecaster, which must not beat `N-CLIM`;
@@ -14597,3 +14597,3 @@
 | GATE-CORE-12 | §10 | K · register before resolve (D-26) | Every scored forecast; a blinded digest with an RFC 3161 or transparency-log receipt; the frozen input view; seeded late, unverifiable-receipt, later-found earlier matching disclosure, snapshot-restart, wrong-identity and later-input comparator cases (§10.4) | 100% registered before resolution; 100% of seeded cases uncounted; an outcome counts only after a reviewer recomputes the digest and verifies the receipt, whose latest supported time is strictly earlier than both the target period's start (the information cutoff too) and the earliest verifiable public disclosure of the same registered target observation (original posting, public mirror or resolving release), found by a preregistered source-channel search and identity rule; a later snapshot does not restart the clock; a local timestamp, first fetch or commit time is insufficient; unverifiable precedence does not count; later commitments are nowcasts, reported apart and never counted for M2 or T8 (v6 F67, F76) | M0 (internal), M2 (public record) | Unregistered forecasts unscored |
-| GATE-CORE-13 [GATE-GYM-SCORE-01] | §10, §33 | K · scores resist E-WIDE, E-REFUSE and over-confidence | Loss orientation and expected loss on pinned analytic finite-distribution fixtures (honest, wide, over-confident and zero-mass reports; interval level and units compared); then scripted exploit agents vs an honest forecaster on a mixed battery (MOR P01 C11) | Correct direction on every analytic answer; the honest report has the lowest expected loss; zero-mass events keep their declared disposition; exploits score worse in 100% of seeds and below the competent baseline on every forecast column; planted controls fail (§51.8) | M1 toy; M2 | Column unpublished; rule revised |
+| GATE-CORE-13 [GATE-GYM-SCORE-01] | §10, §33 | K · scoring and refusal controls | Independent analytic finite-distribution fixtures and a mixed scripted battery | Exact loss direction and declared zero-mass dispositions on the analytic fixtures. The honest report minimizes expected loss on the registered proper-score cases. The width, late-registration and always-refuse controls fail their declared predicates. Apply KILL-GYM-HACK's preregistered stochastic rule to exploit-vs-honest performance on published columns | M1 toy; M2 | Column unpublished; rule revised |
 | GATE-CORE-14 | §6 | K · authority never changes physics (D-06) | Replays with approver identities and latencies permuted | Bit-identical physics and truth | M1 | Authority path redesigned before M2 |
@@ -15730,3 +15730,3 @@
 | BD-193 | GATE-MKT-01 | Median CRPS skill > 0 vs persistence over ≥ 26 counted weekly storage resolutions, each committed before its storage week starts and before the target's first public disclosure; planted controls fail (§52.3; B7 F75) |
-| BD-193 | GATE-CORE-13, -15 | The analytic loss-orientation fixtures pass and E-WIDE exploits score worse in 100% of seeds; monitor false alarms have a Clopper–Pearson upper bound ≤ α |
+| BD-193 | GATE-CORE-13, -15 | Run the canonical analytic loss-orientation and specific negative controls. Record the surprise monitor's Clopper–Pearson upper bound against the registered α, and use the separate KILL-GYM-HACK rule for stochastic comparisons. |
 | BD-188 | GATE-SCHED-01, -02 | Identity swap: 0 unexplained in 10³ permutations, false alarms ≤ 5%; owner value has no positive dependence on penalty revenue at 95% over ≥ 200 paired episodes |
```


---

<!-- from R2-cod1.md -->
## R2-cod1-18 · Keep fuel eligibility and fallback selection faithful to D-14

**Sections affected** — §51.7, §52.3 GATE-SYS-01, §52.5 C-06 and C-19

**Category** — correctness. **Confidence** — high.

§51.7 first gives the binding two-of-three test and then says “If any null passes” the system is disqualified. A null with one passing year and two failing years therefore leads to opposing outcomes. §52.3 also says only the first candidate on the frozen roster advances “and only if it passes.” FINAL F78 and BD-123 mean first passing in the frozen order. A first candidate with a failed heat basis and a second candidate satisfying all contracts must choose the second, without reordering or relabeling evidence. Use one owner rule for both decisions and test the successes and the shortfalls.

```diff
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -14351,4 +14351,4 @@
 - **A system qualifies** for public station-fuel discrimination only if each of N0, N1, N2, N3a and N3b fails in
-  at least 2 of the 3 years. If any null passes, public station-fuel data cannot discriminate hydraulics on that
-  system, and it is disqualified for fuel models [FACT, D_B7 FINAL D-14].
+  at least 2 of the 3 frozen years (D-14 [TARGET]). A null passing in one year can still satisfy this rule. A null
+  passing in two or more years, or an unavailable comparator, leaves the qualification unpassed.
 - **The panel is frozen first.** That covers the three annual holdouts, station matching (the full typed-axis value,
@@ -14843,3 +14843,3 @@
 | KA-DATA-09 | §50 | R · Kingsgate vs GTN EBB final-cycle receipts | 90 days of CER vs EBB final-cycle scheduled receipts at Kingsgate (approved backfill) and at Emerson I where available; an independent heat-basis evidence check; fixtures with matching ratios under different true heat factors | Ratio, spread and meter independence reported with an interval as a diagnostic; ε̄ (§50.2) populated only from independently supported heating value matched to stream, clock, basis and vintage, else Viking stays provisional (D-14, `OPEN-VIKING-HEAT`) | M3 | Report only |
-| GATE-SYS-01 | §50 | R · first-system qualification (D-14) | Oracle class 10; the frozen p.508 panel; §51.7 | Rule 1: a free daily border series, matched on entity, system, energy basis, calendar and vintage, covers ≥ 0.80 of p.520 receipts in each of the latest 3 annual filings and 12/12 quarter windows (Q1–Q3 from Form 3-Q direct periods or YTD differences; Q4 from the Form 2 fourth-quarter context or annual less Q3 YTD), with missing or duplicate days rejected and a minimum-quarter margin above the independently bounded heat-basis effect, else provisional. Rule 2: all five nulls fail for fuel claims (§51.7); the persistence MAPE test for forecasts; GATE-HYD-CAL for hydraulics. Rule 3: liquids by monthly CER Haskett (KA-RB-03) and the SFPP and Epping cohort (KA-RB-02). Slots: SYS-GAS-1 Alliance; SYS-GAS-2 Viking, provisional (OPEN-VIKING-HEAT, OPEN-SYS-GAS-2-FALLBACK); SYS-HYD-1 manufactured (GasLib cases only under OPEN-017 terms); SYS-LIQ-1 Keystone; SYS-LIQ-2 the SFPP cohort. GTN and NBPL demoted (D-14) | M0 coverage; M3 fuel and hydraulics; every release | SYS-GAS-2 fallback (F73, F78): on a Viking heat-margin failure (OPEN-VIKING-HEAT) or 12 consecutive months without forward free EBB harvest, only the first candidate on a roster frozen and logged before any fallback result is opened (ranked order, tie-break, data and test windows) advances, and only if it passes the full boundary, forecast-headroom and station-fuel contracts: each of the five nulls fails in ≥ 2 of 3 holdout years (the years may differ by null), the candidate passes in ≥ 2, and it beats the best null by the preregistered paired margin on a valid full panel. No frozen roster or passing candidate: the slot is recorded unfilled, and the gap does not block the manufactured M3 path; SYS-HYD-1 carries hydraulic validation |
+| GATE-SYS-01 | §50 | R · D-14 first-system qualification | Oracle class 10, matched CER and filing data, frozen Form 2 station panel and §51.7 | Evaluate D-14 by scope. Rule 1 checks ≥ 0.80 in each of the latest 3 annual filings and 12/12 quarters, correct period, entity, energy basis and vintage, complete daily input and a margin above the independently bounded heat-basis effect. Rule 2 applies the five-null battery for fuel, the persistence test for forecasts and GATE-HYD-CAL for hydraulics. Rule 3 uses the KA-RB-03 and KA-RB-02 liquids evidence. Alliance, provisional Viking, manufactured SYS-HYD-1, Keystone and the SFPP cohort retain their registered scopes | M0 coverage status; M3 qualification statuses; each release rechecks its claims. Named-system reports are class `record` for core M3 (D-12). | On a D-14 Viking fallback trigger, advance the highest-ranked candidate that passes the complete preregistered boundary, forecast-headroom and station-fuel tests. The ranked roster, tie-break and data and test windows are receipted before any candidate's results are opened. With no frozen roster or no passing candidate, record the slot as unfilled. SYS-HYD-1 still carries verification. |
 | GATE-REG-01 | §21–§24, App. J | K · the quote and edition verifier (IW-08) | `registries/reg_citations.toml` and every citation in this plan; `xtask check-quotes` against the pinned eCFR versioner XML | Every quoted span verbatim at its edition; every citation row has a CFR edition date; a superseded edition is refused with 206 | M0 (binding); every commit | Citation rows unverified; the floor uses the in-force edition |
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

