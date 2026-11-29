# R2-cc1: review round 2, reviewer cc1

**Scope read in full:**
- Part III §11–§19 (plan lines 2490–6343);
- Part 0 (99–395), including §0.8;
- Appendix H (17911–18448);
- `planning/PLAN_SPINE.md` §D, `planning/PLAN_SPINE_D_B7_FINAL.md` and `planning/PLAN_SPINE_D_R1_STATS.md`;
- `planning/review/R1-dispositions-P3a.md` and `-P3b.md`, and the reviews they cite.

Other Parts were grepped only to check pointers, gate rows and beads.

**Lens:**
- physics and commercial correctness against US and Canadian practice;
- the round-1 fixes in Linepack, Prover, Firm, Gasday and Tariff;
- what still stops an agent from running the commercial and hydraulic cycle of a pipeline company end to end.

**How the facts below were checked.**
- **Regulatory text.** Every regulatory statement that a change relies on was re-read in the eCFR, current to 2026-11-24, through the versioner API on 2026-11-28. That covers 18 CFR 284.8(h), 284.10(a) and (c), 284.12(b)(1)(ii) and (b)(3), 284.221(g)–(h), 154.303(a), 342.3(c)–(d) and 342.4(a)–(c).
- **PL15-1.** The final policy statement was read in the Federal Register, 80 FR 22366 (22 April 2015), with its standards at 22371–22372.
- **Control-valve form.** It was read in Emerson's Fisher *Control Valve Sizing*, Catalog 12 §2 (February 2018), pp. 2-3, 2-12, 2-13 and 2-14.
- **Arithmetic.** It was recomputed with `python3` (planning quickie, single run).
- **Quoted lines.** Every `-` line below was matched verbatim, as a whole line, against the plan by script before this file was finished.

**No §D or FINAL decision is re-opened.** Every change below makes existing D-04, D-15, D-24, D-36, D-39 or D-40 text work as written, or fixes a pointer or a formula.

## Ranked summary

| # | Title | Category | Confidence |
|---|---|---|---|
| 01 | The round-1 scheduling programme has no protection floors: same-class firm is pro-rated, ID3 IT is bumped, and curtailment has no trigger | correctness | high |
| 02 | RecoveryLink's recovery paths: past expensed spend is not recoverable at "the next §4 filing", PL15-1 covers capital only, and oil cost of service needs a divergence showing | correctness | high |
| 03 | Billing and tracker true-ups have semantics but no record, verb or known-answer id, so the M1 billing deliverable cannot run or be accepted | feature | high |
| 04 | The gas control-valve equation pairs N₇ with molecular mass; ISA/IEC pair N₇ with specific gravity and N₉ with M (a 5.38× flow error) | correctness | high |
| 05 | RecoveryLink nets rate-base return against lag and takes its recovery date from the wrong object | correctness | medium |
| 06 | Stale section pointers in §14, §17, §18 and J.5 send Linepack to §21, Prover to §24 and Ledger to §11 | correctness | high |
| 07 | No WorkflowCard runs the daily and monthly operating cycle; add WF-10 "Gas day to invoice" | feature | medium |
| 08 | §13.7 applies an LHV heat rate as HHV fuel, against its own driver rule; the 10.8% basis gap is most of GATE-HYD-T6's ±15% | correctness | medium |
| 09 | A regex remap left unbalanced "(§7.6." pointers, and §19.8.8 still says "lead decision 6" | robustness | high |
| 10 | The rights group may count a release slice twice, because X_r already nets out active children | correctness | low |
| — | Checked, no change: the other round-1 fixes in §11–§19, and seven citations I had doubted | — | high |

---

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

## R2-cc1-04: The gas control-valve equation pairs N₇ with molecular mass

**Section affected:** the §13.8 table (l. 3569).

**The defect.** ISA-75.01.01 and IEC 60534-2-1 give two equivalent volumetric gas forms:
- C_v = q / (N₇·F_p·p₁·Y·√(x/(G_g·T₁·Z))), with specific gravity G_g;
- C_v = q / (N₉·F_p·p₁·Y·√(x/(M·T₁·Z))), with molecular weight M.

In scfh, psia and °R, N₇ = 1,360 and N₉ = 7,320 [FACT, V-S: Fisher *Control Valve Sizing*, Catalog 12 §2, Emerson, February 2018, Table 2 on p. 2-3 and the equations on p. 2-13; the worked natural-gas problem on p. 2-14 uses N₇ = 1360 with G_g]. The ratio 7,320/1,360 = 5.382 is √28.96, the molecular weight of air.

The plan writes N₇ with M, so for a given C_v it predicts 1/5.38 of the flow. Equivalently, it sizes C_v 5.38 times too large. Every regulator station and control valve on the gas side would mis-solve by that factor. The same source states that x above F_k·x_T "must never be substituted" in Y or in the flow equations. The plan says "choked at x ≥ F_γ·x_T" but does not say that x is capped in √x as well.

The plan's own label is "[FACT, UNV: standard form, edition not fetched]". The fix keeps the standard unread and cites the secondary source I read.

```diff
diff --git a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -3569,1 +3569,1 @@
-| Control valve (gas) | Q = N₇·F_p·C_v·p₁·Y·√(x/(M·T₁·Z)), with x = Δp/p₁, Y = 1 − x/(3·F_γ·x_T), F_γ = κ/1.40, and choked at x ≥ F_γ·x_T | IEC 60534-2-1 / ANSI/ISA-75.01 sizing form [FACT, UNV: standard form, edition not fetched]. C_v(opening) is a card. |
+| Control valve (gas) | Q = N₉·F_p·C_v·p₁·Y·√(x/(M·T₁·Z)) with molecular mass M, or the same with N₇ and specific gravity G_g in place of N₉ and M; x = Δp/p₁, capped at F_γ·x_T in both Y and √x (choked flow); Y = 1 − x/(3·F_γ·x_T), F_γ = κ/1.40. In scfh, psia and °R, N₇ = 1,360 and N₉ = 7,320 | IEC 60534-2-1 / ANSI/ISA-75.01 sizing form [FACT, V-S: Fisher *Control Valve Sizing*, Catalog 12 §2 (Emerson, Feb 2018), p. 2-13 and Table 2; the standard's own edition not fetched]. C_v(opening) is a card, and it records which constant and units it uses. |
```

**Confidence:** high. The constants were read from the vendor's reproduction of the ISA tables.
**Category:** correctness.

---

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
