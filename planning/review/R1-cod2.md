# Round 1 plan review · cod2

Part III §§11–19, assembled plan lines 2361–6022. Proposals are ranked by expected value. The review applies Part 0 and the binding §D register as superseded by B7 FINAL. Each diff is against the assembled plan. [DESIGN] examples and fixture inputs are synthetic unless a source is cited.

## R1-cod2-01 Enforce the right across all nominations in the cycle

**Sections** §16.3.1, §16.3.2 and §17.3.2

**Category** correctness · **Confidence** high

A synthetic 100 Dth/d right can submit two confirmed 80 Dth/d packages through the same segment. Each passes the current per-nomination inequality, and both clear if physical capacity is 160 or more. This allows the scheduler to create firm service and biases capacity-release and renewal value. Use the existing rights algebra to emit grouped constraints over the affected packages and earlier protected schedules. Keep tariff-specific aggregate MDQ and legitimate non-overlapping segmentation explicit. A single shared constraint catches the simplest counterexample without a second rights engine.

~~~diff
diff --git a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -4802,3 +4802,11 @@
-    q_n ≤ q_c,n
-    q_n ≤ X_r(n)(s, d)   (rights, §16.3.1)
-    q_n fixed for every class above ℓ
+    q_n ≤ q_c,n
+    Σ_n a_{g,n} q_n ≤ X_g for each applicable exercisable-right group g (Firm, §16.3)
+    q_n fixed for every class above ℓ
+
+**[DESIGN]** Firm emits the grouped inequalities from the anchored rights snapshot, at the applicable segment,
+direction, service, point-group and daily or elapsed/remaining interval grain. Include unchanged protected
+schedules, active release and recall slices and overlapping flex nominations in the same resource accounting.
+Use only the tariff-authorized stacking rules across disjoint segments or opposing directions. Apply the
+same checker to prepared and committed schedules. [TARGET] A 100 Dth/d shared right with two 80 Dth/d packages
+on the same segment cannot clear above 100 Dth/d even when physical capacity is loose. Exercise disjoint segments,
+an intraday recall and an unchanged prior schedule in the same acceptance suite.
~~~

## R1-cod2-02 Schedule against total capability and derive the available-capacity posting

**Sections** §17.3.2

**Category** architecture · **Confidence** high

An old posting showing 30 of available capacity alongside 70 already scheduled cannot serve as a total cap of 30. Treating it as both a physical input and a fresh posting also lets a low posting ratify itself. The same paragraph promises proportional rationing at every binding constraint while maximizing throughput. With two intersecting cuts and a nomination crossing both, those per-cut equalities can disagree and a sum objective can reward bypassing the published allocation rule. Make the rule and the final joint capability check independently replayable. The FERC posting provision distinguishes design, scheduled and operationally available quantities. [18 CFR §284.13(d)(1), edition 2026-11-25](https://www.ecfr.gov/current/title-18/chapter-I/subchapter-I/part-284/subpart-A/section-284.13).

~~~diff
diff --git a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -4794,4 +4794,5 @@
-**The scheduling step.** Scheduling in cycle c is a lexicographic programme over the priority lattice from §16.3.3,
-PF > SIP > SOP > IT > AOT. Let N be the nominations confirmed in cycle c, K the constraints (points and segments,
-with capacity cap_k taken from posted operationally available capacity), and A_kn = 1 if nomination n uses
-constraint k. Then for each class ℓ in order:
+**[DESIGN] The scheduling step.** Scheduling in cycle c uses the priority classes in §16.3.3 and the pinned
+tariff rule. Let N include confirmed changes and surviving schedules. K is the joint set of point, segment,
+direction and shared-facility constraints with total feasible capability cap_k at the anchored operating state.
+A_kn identifies how nomination n consumes k. Where the tariff specifies throughput maximization, process
+each class ℓ in order:
@@ -4806,2 +4807,4 @@
-Within a class at a binding constraint, quantities are cut pro rata, q_n = α_ℓ,k · q_c,n, unless the tariff ranks
-by rate or contract date. That rule is a cited tariff parameter.
+Within a class, apply the cited tariff rule to simultaneous bottlenecks, including residual reruns, caps and
+ties. When the rule prescribes pro rata, its result is a constraint of the allocator. Require a published-rule
+interpretation before using a throughput objective to break an underdetermined result. Exercise a three-path,
+two-cut fixture with one path using both cuts and verify the chosen allocation independently.
@@ -4812,3 +4815,7 @@
-cap_k is an input to Gasday. It comes from Linepack's capability estimate (a Claim). Capacity and scheduled
-quantities must be posted "whenever capacity is scheduled", so OB-OAC fires once per cycle (284.13(d)(1); MOR C079,
-C080). Gasday never edits physics (D-06).
+Build cap_k from the applicable total capability Claims, derates and boundary conditions. Convert daily schedules
+to elapsed and remaining-use slices under §17.3.3. Reserve protected schedules and other tariff obligations once.
+Check actual commitments against Linepack where D-15 requires it, with a final joint feasibility receipt. Match
+posted design capacity, schedules and operationally available capacity to their own quantity types. Derive the
+new available-capacity posting from the cleared state under the applicable posting rule. Keep the previous posting
+as comparison evidence. OB-OAC runs whenever capacity is scheduled (18 CFR §284.13(d)(1), edition 2026-11-25).
+[TARGET] A fixture with capability 100 and protected use 70 permits another 30 and rejects 31.
~~~

## R1-cod2-03 Make the ceiling screen useful before the next filing

**Sections** §19.8.5 and §19.8.10

**Category** feature · **Confidence** high

A prospective tariff user needs the dollar headroom and next dated action on an already indexed route. A screen built only from increases actually filed misses the stand-pat carrier and can miss a forced decrease entirely. Build the denominator from effective indexed movements at the preceding anchor, add entrants separately and keep price headroom distinct from captured revenue. This uses the D-11 binding and D-38 event model already selected. A shipper can compare two rated paths while a carrier can decide which movement deserves review.

~~~diff
diff --git a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -5686,3 +5686,10 @@
-effective or superseding order link to a dated `PositionEvent` (§16.4). The `ceiling` recipe compares the indexed
-increase with the applicable ceiling (§343.2(c)(1)), implements 342.3(d)(5), 342.3(e) and 342.4 by basis and
-effective date, and reports the PCT gap separately (§19.6). The July 2027 audit across all index filers is M2.
+effective or superseding order link to a dated `PositionEvent` (§16.4). The `ceiling` recipe compares the indexed
+increase with the applicable ceiling (§343.2(c)(1)), implements 342.3(d)(5), 342.3(e) and 342.4 by basis and
+effective date, and reports the PCT gap separately (§19.6). [DESIGN] For each July vintage freeze an inventory
+of indexed movements active immediately before rollover. Join filings in both directions and classify each as
+increase, decrease required, decrease filed, unchanged, changed basis, retired or undecidable. Track new entrants
+separately. Return per-movement upper and lower rate deltas versus the anchored filed rate, the applicable
+grandfathering and the next dated filing/disposition event. Offer a conditional dollar exposure only where a same-scope
+movement billing determinant is evidenced. Show its bounds and coverage. [TARGET] M2 audits all index filers,
+including an eligible unchanged movement, a decrease with no matching filing, an alternate-basis movement and an
+unresolved join in the fixture. Preserve the D-11 packet disposition and wording rules.
~~~

## R1-cod2-04 Fix the tracker sign and distinguish deferred cash from owner capture

**Sections** §14.10 and §19.4

**Category** correctness · **Confidence** high

Under the draft sign convention, collecting 110 Dth against 100 adds 10 to the opening credit balance. Adding that credit to the next requirement would collect another 110 when the next eligible cost is 100, doubling the credit before any settlement. This error rewards the opposite of the intended decision. Track the effective clause, settled amount and carriers' charging bases. Fuel credits may affect cash timing even when eventual principal passes through. Open vintages and unissued credits carry into the existing D-24 continuation.

~~~diff
diff --git a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -4001,7 +4001,8 @@
-For system s, month m and tariff path or zone z [DESIGN]: retained_m = Σ_z rate_z × receipts_{z,m}, where the
-rate_z are fuel-reimbursement percentages (LegalFacts from the Statement of Rates); actual_m = fuel_used_m + L&U_m;
-and tracker_{m+1} = tracker_m + retained_m − actual_m, trued up when the tariff's tracker mechanism fires.
-
-At M1 every term comes from FilingFacts (Form 2 p.520 fuel and LAUF in Dth; tracker filings) and tariff arithmetic,
-with no EOS-based or physics-based claim (the D-12 firewall). Every filed term is `Reported{ff_}`. For NBPL, GTN and
-Alliance, retained minus (fuel + LAUF) lies within ±0.65 MMDth [FACT, E104]. The ledger's findings come from
+**[DESIGN]** Key the fuel ledger by system, component, period, service and tariff basis. Compute retention
+only on the eligible receipt or delivery determinant and in the unit named by the cited effective clause.
+Store filed actuals, derived assessments and the posted true-up separately. Tariff owns the balance convention
+and true-up calculation (§19.4). At M1 use matched FilingFacts and tariff arithmetic under the D-12 firewall.
+If the public filings provide an annual actual and no matched monthly or zonal determinant, return the annual
+evidence and a missing-basis status for that slice, with no monthly imputation. Every filed term is `Reported{ff_}`.
+For NBPL, GTN and Alliance, retained minus (fuel + LAUF) lies within ±0.65 MMDth [FACT, E104].
+The ledger's findings come from
@@ -5378,12 +5379,15 @@
-**[DESIGN]** A tracker with true-up sets next period's retention percentage as
-
-  F_{t+1} = (F̂uel_{t+1} + L̂AUF_{t+1} + B_t) / R̂eceipts_{t+1}
-
-The deferred balance carries the over- or under-recovery forward:
-
-  B_{t+1} = B_t + (F_t · Receipts_t) − (Fuel_t + LAUF_t)
-
-The owner's capture from fuel savings under a tracker is therefore zero in expectation: savings flow to shippers
-through the next F. Under a **fixed** retention percentage, the owner keeps the in-kind difference (F · Receipts −
-Fuel − LAUF) until the next rate case. B3 puts NBPL's fuel at about ±$1.2M a year and its power at $0.8M per 10%
-change [HYP, B3 §5.5]. These are the small numbers D-38 describes.
+**[DESIGN]** Use positive B for cumulative over-recovery owed to shippers. For a tariff that liquidates all of
+the opening credit through the next in-kind percentage, the illustrative rule is
+
+  F_next = (forecast eligible cost_next − B_open) / forecast eligible determinant_next.
+
+Roll forward B_close = B_open + eligible recovery − eligible actual cost − separately settled credits. Each
+recovery, cost and separately settled credit enters once. Apply the actual tariff's scope, lag, smoothing,
+interest, floors and carry-forward rules when compiling its tracker. Keep energy and money ledgers separate.
+[TARGET] With a 10 Dth opening credit and 100 Dth of next-period eligible cost, the example recovers 90 Dth and
+returns B to zero. The reverse-sign case recovers 110 Dth. Replay a late PPA and a capped rate that leaves a balance.
+
+Trackers with full true-up return the saving in principal to shippers. Value any timing and interest under the
+cited clause, and carry outstanding amounts into D-24. Under a fixed retention mechanism, recognize the net
+economic position until the next applicable rate event, subject to the exact tariff and contract terms.
+B3's NBPL examples remain scenarios [HYP, B3 §5.5].
@@ -5394,4 +5398,5 @@
-GATE-TRF-03 (B3 GATE-TRF-CAPTURE) tests the mechanism against the data [TARGET]:
-- read eTariff fuel provisions for 20 pipelines and predict the p.520 retained-minus-used pattern: sign flips with a
-  3-year mean near zero for trackers, persistent positive for fixed retention;
-- pass at ≥ 70% correct; kill the mechanism-based capture model below 60%.
+GATE-TRF-03 (B3 GATE-TRF-CAPTURE) tests the mechanism against the data [TARGET]:
+- Freeze the 20-pipeline panel before replay. Keep the original p.520 pattern classifier and its ≥ 70%
+  pass and < 60% kill thresholds on the registered denominator. Report incomplete inputs.
+- Before a cash-capture claim, replay signed filed true-ups, eligible determinants, deferral-account
+  movements and settlement amounts where available. Report coverage and unresolved balances.
@@ -5564,1 +5569,1 @@
-| Tracker with true-up | 0 in expectation | none; the next F returns it | most fuel trackers |
+| Tracker with true-up | Return eligible principal to shippers and value timing and interest under the clause (§19.4). | Until authorized settlement, with open amounts carried under D-24. | fuel trackers |
~~~

## R1-cod2-05 Produce a unit-safe bill and price firm-service interruptions

**Sections** §19.3 and §16.4

**Category** changed-feature · **Confidence** high

The current invoice adds fuel Dth to dollars and the revenue identity multiplies monthly reservation rates by days without a conversion. An outage can also be more expensive than the lost usage revenue because the contract can require a reservation credit. This gives an operations agent a credible reason to coordinate maintenance with Firm while preserving safety floors. A pinned Transco tariff supplies an example of separate billing timing and adjustments for failure to deliver. [Transco Fifth Revised Volume 1, GT&C §§6 and 11](https://www.1line.williams.com/Transco/files/Tariff/SearchTariff/TranscoGTC.pdf).

~~~diff
diff --git a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -5356,14 +5356,13 @@
-**Billing** follows R4 §5.10:
-
-  invoice_c,m = R_res · MDQ_c · 1 + Σ_d R_use · q_c,d + fuel % · receipts (in kind) + surcharges − release credits_c,m
-
-Release credits are the net proceeds under 284.8(f). Bills are computed in exact decimal. The FA book receives
-summaries keyed like `fpline1:<world>:fa.extsub:BK-USD-FERC:SYS-TX01.fuel:PM2027-03:g0` (R4 §5.10; §44.4.
-The `extsub` slot kind is pending in P3d §25.6's list.
-
-**Revenue identity** (R4 §5.10, LMDI):
-
-  transport revenue = Σ_c MDQ_c · R_c · days · (1 − discount_c) + Σ throughput · R_use
-
-It is decomposed additively into capacity, rate, discount and utilisation effects for explanation, never for
-optimisation.
+**Billing** [DESIGN]. Compile charge lines from a rate record, an effective service agreement and a versioned
+billing determinant. Compute reservation charges using the filed daily or monthly basis and any proration clause.
+Compute usage, overrun and surcharges on their own quantities and dates. Record in-kind fuel and LAUF retention as
+title quantities with a separate valuation where authorized. Credit capacity-release proceeds under §284.8(f) and
+apply tariff-supported reservation charge reductions for curtailed or interrupted service. The curtailment record
+supplies quantity, service, start/end, cause, notice and supporting evidence for the applicable credit clause.
+A money summary alone reaches the FA bridge (D-30), with component, rule, determinant and vintage references.
+
+Compute billed transport revenue by summing authorized money charge lines and subtracting included money credits.
+Attribute the resulting change to capacity, rate, discount, utilization and credits with residuals visible.
+[TARGET] Test equivalent daily and monthly rates, mid-month entry, parallel in-kind and cash mechanisms, a
+service-credit outage, and a PPA committed after invoice close. Sum both credit and debit adjustments in a
+replayed invoice. Independently reconcile the money total and fuel quantity.
~~~

## R1-cod2-06 Compute elapsed proration from schedule history

**Sections** §17.3.1, §17.3.3 and §17.8

**Category** correctness · **Confidence** high

The variable q_flowed can cause implementers to read telemetry, or to prorate the latest daily total as if it had held since morning. Both change the floor. CGT's published worked procedure gives ID2's floor as 4,500 Dth after an ID1 schedule of 12,000 Dth with 2,500 already elapsed. It then gives ID3's floor as 7,300 after an ID2 schedule of 15,000. Separating the tariff proration clock from physical elapsed duration also lets the implementation handle Central Clock Time under the applicable tariff at clock changes. [CGT Pipe Ranger, EPSQ worked examples](https://www.pge.com/pipeline/en/reference-library/facts-and-faqs/facts/prorata.html), [Transco GT&C §28(e), v12.0.0](https://www.1line.williams.com/Transco/files/Tariff/SearchTariff/TranscoGTC.pdf).

~~~diff
diff --git a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -4818,7 +4818,10 @@
-With MDQ the contract's daily quantity and h_e the elapsed hours at the cycle's flow time:
-- the most a shipper can reach for the day is q_max = q_flowed(h_e) + (MDQ / 24) · (24 − h_e);
-- a reduction, whether by bump or by the shipper's own renomination, cannot take the day below the elapsed
-  quantity, EPSQ = q_flowed(h_e).
-
-Order 809 footnote 132 gives a known answer [FACT V-S]. A 2,400 Dth/d contract that has flowed 8 hours at
-50 Dth/h has q_flowed = 400, so q_max = 400 + 100 × 16 = 2,000 Dth/d. That is KA-SCHED-02.
+**[DESIGN]** EPSQ is the cumulative theoretically flowed quantity from the effective schedule history.
+For uniform service, if S_j is the last scheduled gas-day total, E_j was EPSQ at its effective instant and
+T_j is the remaining tariff-proration duration there, then E_next = E_j + (S_j − E_j) × elapsed_between / T_j.
+Take the new maximum as E_next plus the remaining exercisable service at the applicable rate. Apply the
+effective tariff's rounding, day-length and rate conventions. Persist the zoned cycle schedule, its UTC
+instants and the tariff proration factors. Use telemetry separately for measurement and settlements.
+
+[TARGET] Keep the Order 809 footnote 132 arithmetic fixture (400 elapsed + 1,600 remaining = 2,000 Dth).
+Also replay CGT Pipe Ranger's ID2 4,500 and ID3 7,300 Dth EPSQ fixtures, a spring and autumn clock-change gas
+day under the pinned tariff convention, and a cycle with physical flow differing from theoretical flow.
~~~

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

## R1-cod2-08 Keep EOS-induced inventory changes out of reconciled loss

**Sections** §13.9, §13.15 and §14.8

**Category** correctness · **Confidence** high

The box scheme conserves mass on the driving EOS. A post-process can change beginning and ending inventories by different amounts, so its delta does not inherit that conservation. In a synthetic zero-net-flow case, a +20 to +50 kg rebasing gap creates 30 kg of apparent negative loss. This can misdirect meter investigations and feed a fuel tracker. Keep the reporting-basis estimate available with its gap and uncertainty, and withhold a loss claim where the discrepancy can explain the residual. D-18 still governs the EOS admitted for model-derived claims.

~~~diff
diff --git a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -3446,7 +3446,10 @@
-**Energy and standard-volume inventory** [DESIGN]. E = Σ_k Σ_parcels∈k (moles_c × HHV_c), and V_b = m/ρ_b at the
-tariff base (INV-FLU-05). Wherever inventory enters a balance, a LAUF estimate or a custody claim, element densities
-are recomputed from the solved (p, T, x) field with GERG-2008 or DETAIL, once per reporting interval rather than
-inside Newton. *Why:* GERG per cell per iteration is too costly for the throughput budget (MOR P02 C4), whereas the
-post-process costs one EOS solve per element per hour. Both inventories are kept, and their difference is reported
-as `eos_model_gap`. *Alternative beaten:* booking PR inventory, biased by +0.5% to +2.75% in methane density (B1
-Q1); ideal gas is worse, undercounting linepack by 15.6% at 6.5 MPa [FACT, B1, planning quickie, single run].
+**Energy and standard-volume inventory** [DESIGN]. Compute energy from parcel component moles and cited HHVs.
+Compute standard volume per mixture at the stated base and sum compatible quantities. Preserve the solver's
+discrete mass inventory M_s and qualified reporting-basis inventory M_r separately. Record G(t) = M_r(t) − M_s(t)
+and ΔG = G(close) − G(open) on the same pinned state trajectories. Treat ΔG as a model-basis discrepancy,
+at the balance grain with its uncertainty, and carry it outside booked L&U or attributable loss. The payload
+identifies whether the reporting inventory is coupled or post-processed. For physical attribution, use a
+qualified coupled reporting-EOS trajectory or independently bound ΔG below the decision tolerance. Otherwise
+return the residual and uncertainty with attribution refused. [TARGET] A zero-loss fixture that changes the
+EOS gap between the opening and closing states must preserve the solver's mass closure and must not assign
+the gap change to a meter or physical loss.
@@ -3643,1 +3646,1 @@
-| INV-HYD-04 | Inventory used in balance, LAUF or custody claims is GERG or DETAIL post-processed, and an episode that scores a LAUF, energy or measurement quantity steps on GERG-based world truth (D-18; HYD-3; B1 I-4; INV-FLU-01) |
+| INV-HYD-04 | Apply the D-18 reporting EOS contract and record the inventory-basis gap and its change (§13.9). Episodes scoring LAUF, energy or measurement step on GERG-based world truth (HYD-3). |
@@ -3939,1 +3942,1 @@
-| Δlinepack | §13.9 GERG-post-processed inventory difference, with the posterior width of GATE-HYD-DLP | `ModelledCalibrated{calib_}` on operator SCADA, once OPEN-OPERATOR-SHADOW opens a lane. Otherwise `ModelledUncalibrated`, and monthly grain only if GATE-HYD-DLP fails daily. |
+| Δlinepack | §13.9 inventory difference with the recorded solver and reporting bases, endpoint gap change and GATE-HYD-DLP uncertainty | Model calibration requires the relevant D-14 holdout. Below-detection daily loss remains withheld. Test monthly observability separately. |
~~~

## R1-cod2-09 Model capacity-release eligibility, award and nomination as separate clocks

**Sections** §16.3.4, §16.5 and §17.4

**Category** correctness · **Confidence** high

An exempt release need not visit an auction state. The one-hour contract rule is conditional, and the auction disclosure that starts bidding is not the same event as acquisition/notice for contracting. The plan also treats all payments to asset managers as uncapped. Keep the pipeline's replacement rate and the independently scoped consideration apart. The short-term rollover prohibition applies specifically to reuse of the short-term exemption, with supported routes through a different exemption or bidding. These distinctions affect bankable release proceeds and alternative capacity at each nomination clock. [18 CFR §284.8(b), (f), (h), edition 2026-11-25](https://www.ecfr.gov/current/title-18/chapter-I/subchapter-I/part-284/subpart-A/section-284.8), [18 CFR §284.12(b)(1)(ii), edition 2026-11-25](https://www.ecfr.gov/current/title-18/chapter-I/subchapter-I/part-284/subpart-A/section-284.12).

~~~diff
diff --git a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -4456,3 +4456,4 @@
-- **Rate cap.** A replacement shipper may not be charged more than the maximum rate. There is no limit for a
-  release of one year or less that takes effect within one year of notice to the pipeline. Payments to an asset
-  manager are not subject to the maximum rate (284.8(b)(2)). This settles B3 §1 #13's unconfirmed threshold.
+- **Rate cap** [FACT, 18 CFR §284.8(b)(2), edition 2026-11-25]. The pipeline's replacement rate is capped at the
+  applicable maximum except for a release of at most one year effective on or before one year from notice.
+  Consideration exchanged between the releasing and replacement shippers has a distinct exception for a qualifying
+  asset-manager release. [DESIGN] Check §284.8(h)(3) and applicable tariff evidence before using that exception.
@@ -4469,7 +4470,7 @@
-- **The 28-day hiatus.** A release of 31 days or less may not be rolled over to the same replacement shipper under
-  that exemption until 28 days after the first release ends (284.8(h)(2)).
-- **Scheduling hooks.** The replacement contract is issued within one hour of the release notice. The replacement
-  shipper may nominate at the earliest opportunity. Recall and renomination are allowed at each nomination
-  opportunity, with notice (284.12(b)(1)(ii)(A)–(B)).
-- **Bid timelines.** These sit in NAESB WGQ Capacity Release standards v4.0, incorporated by 284.12(a)(1). They
-  are copyrighted, so Firm encodes each pipeline's GT&C restatement as data (OPEN-CAP-2).
+- **The 28-day hiatus** [FACT, 18 CFR §284.8(h)(2), edition 2026-11-25]. A continuation to the same replacement
+  shipper cannot reuse the 31-day exemption until 28 days after the first release period ends. [DESIGN] Assess
+  bidding and other exemptions on their own applicable terms.
+- **Scheduling hooks** [FACT, 18 CFR §284.12(b)(1)(ii), edition 2026-11-25]. The earliest available nomination
+  opportunity follows acquisition. If a replacement contract is required, issue it within one hour of notice
+  under the rule and preserve that nomination opportunity. Recall and renomination use their own notice gates.
+- **Bid timelines.** Encode the effective pipeline GT&C lanes under OPEN-CAP-2.
@@ -4477,3 +4478,6 @@
-`Release` is an automaton: `Draft → Noticed → Posted(bid window) → BidsClosed → Awarded | Withdrawn | NoBids →
-Contracted → Active → (Recalled(partial) | Expired)`. A cancel edge runs from every non-terminal state, and the
-automaton lint applies (MP §26.9 A1, restated in §17.3.1).
+**[DESIGN]** Branch the release automaton by proven bidding exemption. The bidding branch records offer posting,
+bid close and award. The exempt branch records designation, acquisition and required posting. Record offer notice,
+release notification, acquisition, contracting and first nomination as separate instants. Permit withdrawal or
+termination only on the applicable terms and preserve executed liability. [TARGET] Exercise the duration and
+notice boundaries, an ineligible asset-manager designation, a same-shipper rebid inside 28 days, a qualified
+exempt release, and a required contract whose deadline overlaps the first nomination window.
@@ -4620,1 +4624,1 @@
-| FPLINE-REF-723 (§7.6) | a ≤ 31-day rollover to the same replacement inside 28 days | 284.8(h)(2) |
+| FPLINE-REF-723 (§7.6) | a continuation to the same shipper within the hiatus that reuses the 31-day exemption | 284.8(h)(2) |
@@ -4951,1 +4955,1 @@
-| OB-RELEASE-CONTRACT | replacement contract within one hour of the release notice | 284.12(b)(1)(ii)(A) [V-eCFR] |
+| OB-RELEASE-CONTRACT | if a replacement contract is required, within one hour of the release notice under the rule, preserving the earliest available nomination | 284.12(b)(1)(ii)(A) [V-eCFR] |
~~~

## R1-cod2-10 Bind branch-level fuel and commercial feasibility to typed evidence

**Sections** §13.1, §13.13 and §13.15

**Category** robustness · **Confidence** high

A day-ahead steady answer can appear feasible for a system whose starting inventory or compressor transition makes the firm schedule undeliverable within the nomination windows. The binding D-15 already distinguishes such cases. Also, the station-fuel holdout measures fuel, so it cannot by itself qualify electric-power or shaft-energy savings. The current invariant applies the fuel panel to any compressor-energy claim. Add a decision-facing feasibility contract with an explicit refusal state and apply the like-for-like D-10 tests.

~~~diff
diff --git a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -3222,1 +3222,1 @@
-| Scheduler (Gasday) | "Can tomorrow's confirmed nominations be delivered within contract pressures?" | R1 (R2 with Δt→∞) feasibility, with an infeasibility certificate |
+| Scheduler (Gasday) | "Can tomorrow's confirmed nominations be delivered within contract pressures?" | R1 for a steady capability claim. Use a qualified transient whenever the start state, linepack or time-varying limits affect deliverability (D-15). Return binding margins, evidence and a typed refusal or validated infeasibility witness. |
@@ -3651,1 +3651,1 @@
-| INV-HYD-12 | Every fuel or compressor-energy claim carries its D-14 null battery (N0, N1, N2, N3a, N3b) on the frozen Form 2 pp.508–509 panel, and refuses unless it beats the best null (D-10, D-14) |
+| INV-HYD-12 | Qualify a station-fuel claim with the D-14 frozen annual fuel panel and five-null battery. Qualify analogous electric- or shaft-energy claims only with D-10 holdouts and prespecified comparators for the same measured quantity and units. Retain refusal when the applicable evidence is unavailable. |
~~~

## R1-cod2-11 Require observable bias contrasts before attributing a loss

**Sections** §14.9 and §14.12

**Category** robustness · **Confidence** high

An arbitrarily strong bias prior or a regularizer can produce low pairwise posterior correlation even when observations cannot identify a requested contrast. The observation-space counterexample is two receipt meters with a constant 50/50 split. Their two bias columns are identical, so the difference is invisible even with infinitely many such periods. A speed-of-sound mismatch may identify a property or acoustic problem without anchoring a flow scale. The negative-λ guard is also unreachable under λ ≥ 0. Apply a declared measurement design check before the existing D-08 refusal diagnostics.

~~~diff
diff --git a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -3959,7 +3959,8 @@
-where b̄_R and b̄_D are mean biases under fixed long-run weights, t_j,d are delivery shares and ρ_d = D_tot/R_tot ≈
-1. The loss rate λ and the *common* receipt and delivery bias enter only through λ + b̄_R − b̄_D, and no amount of
-data from the same meters separates them: the absolute LAUF level is not identifiable against a shared meter bias
-(D-08). Only *contrasts* among receipt meters (b_i − b̄_R) and among delivery meters are identifiable, and only as
-far as shares vary over time. An absolute level needs an anchor: a check meter, a witnessed calibration or proving, a
-USM speed-of-sound test against AGA 10, or a reference-gas GC check. This is why "find the bad meter" is often
-unanswerable from balances alone, and why the refusal below exists.
+where b̄_R and b̄_D are mean biases under fixed long-run weights, t_j,d are delivery shares and ρ_d = D_tot/R_tot.
+[DESIGN] Check identifiability on the actual weighted observation design and its declared nuisance subspace,
+including pressure and linepack basis, common GC/reference errors and unknown time-varying loss. A contrast
+requires estimable projection and sufficient resolution under the data covariance before prior information.
+Record the unsupported directions and the projected sensitivity of each proposed anchor. Witnessed
+calibration or a check meter can anchor the scale it actually observes. Speed of sound and reference gas
+update their diagnostic likelihoods and anchor a flow-bias term only with an evidenced observation map.
+[TARGET] Constant shares and an inert anchor must leave the corresponding attribution refused.
@@ -3976,5 +3977,5 @@
-**Refusal and ranking** [DESIGN; D-08]. D-08's identifiability rule: attributing LAUF, or a bias level, to a specific
-cause refuses with FPLINE-REF-104 (NonIdentifiable) when the posterior |corr| between that cause and another term
-exceeds 0.8, or when its posterior variance exceeds half its prior variance (prior-dominated). Otherwise each meter
-is ranked by P(|b_i − b̄| > τ), with τ from the card (for example 0.25%) [HYP], and by revenue at stake, and flagged
-for testing. The value of a test (proving, witness, check meter) is a VOI from Manifold (§26); revenue at stake is
+**Refusal and ranking** [DESIGN; D-08]. Refuse a specific LAUF or bias attribution with FPLINE-REF-104 if it
+fails the observation-design check, posterior |corr| with another term exceeds 0.8, or posterior variance exceeds
+half its prior variance. Below that threshold report the supported contrast, decision sensitivity and evidence.
+Rank eligible meters for testing by P(|b_i − b̄| > τ), with τ from the card (for example 0.25%) [HYP],
+and by revenue at stake. The value of a test (proving, witness, check meter) is a VOI from Manifold (§26). Revenue at stake is
@@ -4044,1 +4045,1 @@
-| G-PROV-1 | Negative posterior λ mass > 0.5 for a system-year | Flag "measurement-dominated". Raise bias-prior widths. Never report a "gain". |
+| G-PROV-1 | A materially negative signed residual after eligible corrections, or a failed predictive check under λ ≥ 0 | Open an unresolved measurement/basis reconciliation case. Check meter, inventory and scope hypotheses and expose prior sensitivity. Preserve the signed observation independently of the constrained loss posterior. |
~~~

## R1-cod2-12 Compile Canadian economic regimes per service at the border

**Sections** §11.8, §18.1, §18.4 and §18.8

**Category** architecture · **Confidence** high

The first Canadian apportionment gate currently reuses code described as ICA-only. A border observation is an excellent measurement input, yet it carries no authority to choose which toll, proration rule or access obligation governs a contract. A narrow Canadian adapter uses the same physical quantities and commercial interfaces, with the governing instruments keyed to the service. CER publishes original and accepted nominations and key-point apportionment for the Enbridge Canadian Mainline, making it a candidate for the existing M2 test. The published aggregates cannot certify customer allocations. [Canadian Energy Regulator Act §§225–239](https://laws.justice.gc.ca/eng/acts/c-15.1/FullText.html), [CER Enbridge Canadian Mainline profile](https://apps.cer-rec.gc.ca/PPS/en/pipeline-profiles/enbridge-canadian-mainline).

~~~diff
diff --git a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -2625,3 +2625,6 @@
-- **Canada and Mexico.** Canadian segments carry the CER or a provincial regulator (AER, BCER, Saskatchewan) and the
-  CSA Z662 class scheme as a separate attribute family [UNV, not fetched], never mapped onto 192.5. The Mexico note
-  (§46) records CNE and CENAGAS identifiers as crosswalk schemes only.
+- **Canada and Mexico.** Canadian segments carry the CER or provincial regulator and a separate class scheme under
+  OPEN-NET-2. For a Canadian service, `JurisdictionalBasis` resolves the applicable federal or provincial instrument
+  and effective tariff rather than borrowing the US regime at the cross-border interconnect. [DESIGN] Start with one
+  CER-regulated liquids service for §18.8. Give any unsupported province, service or toll rule `Undetermined`. Save
+  receipt and delivery jurisdictions, contract leg, commodity, effective tariff/order, CAD/GJ or CAD/volume basis
+  and any distinct border energy or volume provenance. Mexico identifiers remain crosswalk schemes (§46).
@@ -5058,5 +5061,5 @@
-An oil pipeline is a common carrier under the ICA, not an open-access contract carrier under the NGA. It must
-transport "upon reasonable request" and may not give undue preference. Capacity is allocated monthly by nomination
-and, when it is oversubscribed, by a filed **prorationing** (apportionment) rule rather than by firm rights. Batch
-also holds the liquids-only commercial records: batches and cycles, linefill, transmix, the quality bank and
-tankage.
+[DESIGN] Use an ICA rule for the covered US movement and the applicable CER tariff and orders for the covered
+Canadian movement. The Canadian Energy Regulator Act distinguishes oil carriage under §239(1) from
+Commission-ordered gas or other commodity carriage under §239(2) [FACT, Canada Justice Laws, Act §§225–239,
+accessed 2026-11-28]. Keep §18.3.6 scoped to the ICA lane. Share nomination, apportionment, position, linefill,
+transmix, quality-bank and tankage types across lanes. Source every rule at its transaction and effective-date grain.
@@ -5203,1 +5206,1 @@
-| INV-LIQ-06 | Contract terms for committed shippers are admissible only with `JurisdictionalBasis = ICA-oil`. The uncommitted reserve follows the filed tariff. |
+| INV-LIQ-06 | A committed service or an uncommitted reserve requires the authorizing agreement, tariff and applicable `JurisdictionalBasis`. An ICA-oil authorization cannot qualify a Canadian service. |
@@ -5256,1 +5259,1 @@
-| KA-LIQ-01 [GATE-LIQ-01] | Reproduce 12 consecutive months of CER-published apportionment for one CER-regulated line, from the filed rule and published nominations and capacity (MOR P03 C12). Keystone cannot serve, because its nominations column is empty and its US-segment proration rules are unread (MOR C081). The line chosen must publish nominations | each month's apportionment % within ±1 pp [TARGET] |
+| KA-LIQ-01 [GATE-LIQ-01] | Freeze 12 consecutive months of one CER-regulated system with matched public nominations, accepted volumes, binding capacity and effective tariff. Start with the CER Enbridge Mainline profile as a candidate. Match key point, class of oil, direction and calendar before comparing. A Keystone volume-only reconciliation stays KA-RB-03. | Each month's comparable apportionment % within ±1 pp [TARGET]. Internal allocations require a shipper-level oracle. |
~~~

## R1-cod2-13 Separate emergency curtailment from elective intraday bumping

**Sections** §17.3.2 and §17.4

**Category** feature · **Confidence** high

The gym needs a legal branch when a station outage reduces same-day capability below protected firm schedules. The current scheduler only models reductions by a new nomination. A refusal alone leaves no modeled duties, deficient deliveries, shipper notices or billing effects. Use a tariff-driven curtailment event, keep the prior schedule visible and pass evidence to the outage credit workpaper. For an actual tariff example, Transco GT&C §11 governs entitlement reductions following force majeure or operating conditions and distinguishes which side is unable to perform. [Transco GT&C §§11 and 59](https://www.1line.williams.com/Transco/files/Tariff/SearchTariff/TranscoGTC.pdf).

~~~diff
diff --git a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -4809,2 +4809,9 @@
-Bumping applies only to IT, and only in the cycles marked "yes" in §17.3.1. Firm scheduled quantities are never
-reduced by a new nomination of the same or a lower class.
+Bumping applies only to IT, and only in the cycles marked "yes" in §17.3.1. Firm scheduled quantities are never
+reduced by a new nomination of the same or a lower class.
+
+[DESIGN] A genuine capability loss opens a separate curtailment event under the applicable tariff and operating
+floor. Preserve the previous schedule and anchor, then record affected rights, elapsed quantities, the separately
+cited curtailment rule and cause, effective remaining-flow limits and notice receipts. Record firm shortfall and
+the bill-credit inputs even when the loss leaves no feasible remedial choice. Return the binding evidence to Firm
+and Tariff. [TARGET] A station loss after ID2 can cause a sourced firm curtailment at ID3. A competitive ID3
+nomination with identical priority cannot use that path. The authority boundary of D-04 applies.
@@ -4923,1 +4930,1 @@
-| INV-SCHED-03 | Bumps only of IT, only in Evening, ID1 and ID2; no reduction below EPSQ |
+| INV-SCHED-03 | Elective bumps only of IT, only in Evening, ID1 and ID2, with the EPSQ floor. A documented physical shortfall takes the separately cited curtailment path (§17.3.2), preserving the prior schedule. |
~~~

## R1-cod2-14 Prevent carrier averages from clearing mixed-rate movement exposure

**Sections** §19.8.2, §19.8.4 and §19.8.5

**Category** robustness · **Confidence** high

A carrier-year revenue/COS number joins to many movement rates. One negotiated movement can explain an indexed movement's result only if a further movement-scoped fact actually supports that conclusion. A mixed-basis carrier must not appear fully classified simply because one tariff record joined by CID. Tag the three grains and require dollars in the T-3 coverage numerator to be supported by filed determinants or an explicit bounded scope. The D-11 movements and five packet states already support this change.

~~~diff
diff --git a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -5639,1 +5639,1 @@
-| `RateBasis` (`rbs_`) | per tariff and rate schedule: index, cost-based, negotiated, market-based or settlement; eTariff record and clause citation | which rate actions the agent may take |
+| `RateBasis` (`rbs_`) | indexed, cost-based, negotiated, market-based or settlement, keyed by carrier, origin, destination, service/item, customer scope if applicable and effective interval, with vintage and exact tariff/agreement clause | which rate actions the agent may take |
@@ -5665,1 +5665,1 @@
-| INV-RB-05 | No packet is exported without a `RateBasis` join for the pipeline |
+| INV-RB-05 | Every exported packet binds the RateBasis at the screen's grain. A carrier-year screen carries a proven basis mix, coverage and unknown share. A movement screen requires the effective movement-level join. |
@@ -5707,5 +5707,8 @@
-**Revenue/COS (oil).** r_i = Rev_P700 / COS_P700. 115 of 230 filers are above 1.05 in both 2024 and 2025 ($22.08B of
-$33.10B), including negotiated-rate lines such as Dakota Access and Elk Creek. Keystone is at 0.84 and 0.835,
-Marketlink at 0.65 and 0.61 [FACT V-P, B5 Q3, planning quickie]. That is why INV-RB-05 joins `RateBasis` first. An
-index-screen result on a negotiated line is `explained`, not flagged. Keystone is the regression fixture for
-"negotiated, not flagged".
+**Revenue/COS (oil).** r_i = Rev_P700 / COS_P700, at filed carrier-year scope. Keep revenue/COS, movement
+headroom and shipper invoices as distinct outputs. [DESIGN] The RateBasis join reports confirmed, conflicted
+and unknown revenue shares from same-scope determinants. Never allocate carrier COS to an individual movement
+from total throughput alone. On mixed-basis carriers, a negotiated movement is excluded from the indexed
+recipe while any indexed movement is still evaluated on independent scoped inputs. Record its applicable
+disposition and evidence. [TARGET] Freeze a case where a negotiated and an indexed tariff item share endpoints,
+and an effective rate basis changes mid-year. Count only evidenced revenue in T-3's coverage numerator.
+B5 Q3's dated carrier-level results remain historical diagnostics.
@@ -5724,1 +5727,2 @@
-**PCT status** (§19.6). Computed per oil filer after each 1 July index filing, from Page 700 line 9.
+**PCT status** (§19.6). Evaluate each applicable filed indexed increase using the matched carrier's Page 700
+cost change and the movement's effective rate change. Preserve signed gaps, legal disposition and applicability.
~~~

## R1-cod2-15 Bind renewal alternatives to the rate and continuation instrument

**Sections** §16.3.5 and §16.5

**Category** correctness · **Confidence** high

The renewal formula conflates the price that matches an incumbent's ROFR, a discretionary discount and a separately approved negotiated rate. Comparing a term spread value with a monthly or daily rate also misstates turnback. Section 284.221(d) explicitly has both a contractual continuation and a noticed matching path. Their evidence and disposition need separate fields. The change preserves D-36 and uses the contract clock already delivered in M1. [18 CFR §§284.221(d), 284.10, edition 2026-11-25](https://www.ecfr.gov/current/title-18/chapter-I/subchapter-I/part-284/subpart-G/section-284.221), [FERC Order 637-A, 65 FR 35706](https://www.govinfo.gov/content/pkg/FR-2000-06-05/pdf/00-13216.pdf).

~~~diff
diff --git a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -4483,17 +4483,14 @@
-[V-eCFR, 284.221(d)] A contract qualifies if it runs twelve consecutive months or more at the applicable maximum
-rate, or more than one year for a service not offered for 12 consecutive months. The incumbent matches the longest
-term and highest rate offered during the tariff's window, **up to the applicable maximum rate under 284.10**.
-Without ROFR or a contractual extension, abandonment is pregranted at term end (284.221(d)(1)).
-
-**[DESIGN] Renewal economics.** Let R_max and R_min be the filed band (284.10(c)(5) [V-eCFR]), WTP the incumbent's
-willingness to pay (from Hub's spread value v_hk plus reliability value, §15.3.1), and b the best competing bid. The
-renewal rate is:
-
-  r_ren = min(R_max, max(R_min, b, ν · WTP))
-
-where ν ∈ (0, 1] is the pipeline's share of the surplus in a negotiated discount, a policy choice of the
-owner-role agent. Turnback occurs when WTP < R_min or the shipper exits.
-
-The owner's renewal upside is therefore capped at R_max, by the ROFR for incumbents and by the band for everyone.
-Its downside is floored at R_min = average variable cost (284.10(c)(4)(ii)), unless the right is turned back. That
-is B3's "discretion is bounded by the max rate, the ROFR and shipper alternatives" (§5.2), written as a formula.
+[DESIGN] Evaluate contractual continuation and the regulatory matching route separately under 18 CFR
+§284.221(d) (edition 2026-11-25), the applicable orders and the pinned tariff. Record eligible service and term,
+rate status, seasonality, notice time, qualifying offer, applicable maximum matching rate and executed terms.
+Resolve the longest/highest match as the applicable tariff and order require. A public IOC flag or term alone yields
+`unknown` when the controlling agreement or rate is unavailable.
+
+**Renewal economics** [DESIGN]. Compare the incumbent's incremental willingness to pay and outside option against
+the PV of all filed-basis charges for the exact candidate term, entitlement, quantity and rate period. Generate
+separate choices for a supported contractual rollover, a valid ROFR match, an in-band recourse/discount offer, a
+separately supported negotiated agreement with recourse available, and turnback or remarketing. Apply the
+recourse band to the recourse/discount leg and the applicable maximum to the regulatory match. An adopted
+negotiated-rate alternative uses its own terms under §16.3.6. Report the timing and incremental money of each
+feasible choice. [TARGET] Under a pinned tariff, test a contractual rollover, a valid capped match, an ineligible
+public flag and an evidenced negotiated case. Normalize all bids to their actual billing bases.
@@ -4603,1 +4600,1 @@
-| INV-CAP-06 | ROFR eligibility is computed only from term and rate (284.221(d)(2)). A match is capped at the max rate. |
+| INV-CAP-06 | Record the supported contractual continuation and regulatory ROFR outcomes separately. Apply the effective instruments and cap the regulatory match at its applicable maximum (§16.3.5). |
~~~

## R1-cod2-16 Carry line geometry, custody volume and transmix on compatible bases

**Sections** §13.10 and §18.4

**Category** correctness · **Confidence** high

Geometry is at in-pipe conditions while custody is at a contract base. As a synthetic illustration, a 1,000 m³ geometric section filled with a fluid that expands by 2% from standard to line conditions holds about 980.39 standard m³. It cannot simultaneously hold 1,000 standard m³ merely by sharing a coordinate. Transmix remains material. The current equation subtracts it even if the cut has already entered a tank or delivery. This produces a false loss and potentially an invoice adjustment. Keep exact parcel conservation on each declared basis and close a measured residual against corroborating tickets and uncertainty.

~~~diff
diff --git a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -3483,10 +3483,8 @@
-**Batch parcels with exact volume** [DESIGN; D-16]. Parcel boundaries live in a **line-volume coordinate**
-V(m) = ∫₀^m A(s)·ds, the cumulative fill from the origin, held as exact integers in micro-m³ (or micro-bbl, with the
-exact conversion of §38) and in GSV at the tariff base (§14.5). Each step advances every boundary by ΔV = Q·Δt
-between injection and delivery points, which add or remove exact volume at their V. Geometry enters only when a
-parcel's length is needed for hydraulics, through the inverse of V(m), and never feeds back into the volumes. *Why:*
-tracking in length would round at every diameter change, and exact volume is what Batch's linefill and prorationing
-ledgers need (§18; B1 T8). *Alternative beaten:* a volume-of-fluid scheme on the mesh, which smears interfaces and
-conserves only to tolerance. The hydraulics is quasi-steady: each step solves L1 with the current layout of ρ and ν,
-moving pump operating points as heavy and light batches pass. B1's quickie gives a 33-day batch transit on a
-Keystone-like line [FACT, planning quickie, single run].
+**Batch parcels with exact volume** [DESIGN; D-16]. Maintain geometric line occupancy V(m) = ∫₀^m A(s)·ds at the
+L1 reference state and a separate custody/title amount for each parcel on its contract base. Pin reporting and
+tracking quanta, correction cards and a per-transfer conversion/rounding receipt. Integrate directional Q·Δt at
+the hydraulic basis, carry fractional displacement across steps and apportion indivisible quanta conservatively
+at offtakes. One event transaction updates split parcels, mixing cuts, pumps and tank or delivery receivers.
+EOS or volume-correction uncertainty remains explicit. The L1 incompressible approximation does not model thermal
+expansion as title movement. [TARGET] A two-diameter line with two grades and unequal custody corrections conserves
+parcel amount across a reversal, meter cut and restart, independent of step partition at fixed inputs.
@@ -5198,1 +5196,1 @@
-| INV-LIQ-01 | Batch conservation per segment-month: Σ tendered − Σ delivered − ΔLinefill − ΔTank − V_tmx − loss allowance (if the tariff has one) = measurement residual, inside the meter uncertainty band |
+| INV-LIQ-01 | Close the compatible-basis segment period as boundary tenders less outward transfers and the change in owned or held line/tank amounts. Each transmix cut has one destination leg or stays in inventory. Apply a tariff loss allowance only in a separate settlement schedule. Report the physical residual and its meter uncertainty. |
~~~

## R1-cod2-17 Replay nomination verification and joint proration before earning history

**Sections** §18.3.1 and §18.8

**Category** changed-feature · **Confidence** high

The plan's family can describe a simple two-pool example but cannot reproduce a pro-rata tariff with origin verification, a receiving constraint or a shared line. For a synthetic route through two constrained segments, awarding 60 at origin and 40 downstream cannot produce two independent binding nominations. Also distinguish nomination inflation from actual history accrual. It can win allocations before it alters history, while some history clauses are based on shipments. FERC's inquiry explicitly describes pro rata and history-based families. The CER Mainline profile gives a primary example with upstream, downstream and shipper verification. [FERC AD22-7-000, ¶¶2–5](https://www.ferc.gov/sites/default/files/2022-02/AD22-7-000.pdf), [CER Mainline nomination and verification procedures](https://apps.cer-rec.gc.ca/PPS/en/pipeline-profiles/enbridge-canadian-mainline).

~~~diff
diff --git a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -5104,14 +5104,11 @@
-**[DESIGN]** Batch encodes the rule as a parameterised family that covers all three precedents:
-
-  regular pool R_m = (1 − φ) · C_m,   new pool N_m = φ · C_m
-  a_s = min(n_s, R_m · H_s / Σ_{s' regular} H_s')   for regular s; any shortfall is redistributed iteratively
-  a_s = min(n_s, κ · C_m, N_m / |new shippers|)   for new s, with κ the per-new-shipper cap
-  unused new-pool capacity goes to regular shippers, if the tariff provides for it
-
-Here H_s is history over the base period, φ the new-shipper share and κ the per-new-shipper cap; Enbridge North
-Dakota is φ = 0.10 with κ falling from 0.025 to 0.01. Status changes and the lottery are tariff-clause parameters.
-Every allocation cites the clause that produced it (INV-LIQ-02).
-
-History is a gameable state variable, because nominating more earns more history. Tariffs add anti-gaming rules,
-such as penalties for nominating without shipping and limits on transferring allocations. These are encoded as
-clauses where they exist [U per tariff].
+**[DESIGN]** Keep submitted, verified, accepted and shipped quantities as separate records. An effective tariff
+recipe defines tenders by class, qualifying history from the stated measurement/contract vintage, shared route
+constraints, reserve and new-shipper rules, unused awards, caps and tie/lottery evidence. Apply the rule on the
+joint path and terminal-capacity graph. Use a single atomic award per valid nomination with a limiting-resource
+receipt. Revalidate cargo and receiving capacity at scheduling, and use the cited reallocation process if capacity
+or tenders change. A key-point apportionment percentage is an aggregate outcome.
+
+[DESIGN] Start with scoped pro-rata and regular/new-history pool recipes. Enable a specific recipe after matching
+its effective tariff, period and evidence. Freeze the inputs and source for history accrual independently of
+the raw submission. [TARGET] An inflating nomination that fails verification must not acquire history where the
+tariff accrues from shipped volume. Exercise a cross-segment bottleneck, an empty new pool and transfer restrictions.
@@ -5260,1 +5257,1 @@
-| GATE-LIQ-01 (= KA-LIQ-01, P7) | KA-LIQ-01 on the reality lane | if > 3 of 12 months miss, the rule-family encoding is wrong; fix it before M3 |
+| GATE-LIQ-01 (= KA-LIQ-01, P7) | Score the frozen 12-month public fixture. Keep a separate three-miss diagnostic for triage. | Require all declared comparable months within KA-LIQ-01's tolerance for the aggregate claim, with withheld months counted and explained. |
~~~

## R1-cod2-18 Value transport and release against the best usable alternative

**Sections** §15.3.1 and §15.3.4

**Category** changed-feature · **Confidence** high

The sum of positive daily spreads is a path exercise benchmark conditional on being able to exercise. The policy treats an existing reservation charge as avoidable through a temporary release even if liability stays in force. A synthetic incumbent paying 8 in either branch should keep capacity worth 5 if the available release nets 2. Likewise a marketer without timely gas procurement cannot monetize an unanticipated realized spread. Align valuation to earlier nomination, firm obligations and available bids, with an evidence trail suitable for a RecontractDecision. Section 284.8(f) establishes the continuing-liability default and net proceeds credit. [18 CFR §284.8(f), edition 2026-11-25](https://www.ecfr.gov/current/title-18/chapter-I/subchapter-I/part-284/subpart-A/section-284.8).

~~~diff
diff --git a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -4191,7 +4191,6 @@
-**[DESIGN]** The daily value of one Dth/d of firm capacity on the path is the spread option
-
-  v_hk = Σ_d E[ max(m_hk,d, 0) ]
-
-where the sum runs over the contract term. When the path is unconstrained, competition between holders drives
-basis b_kh,d = P_k,d − P_h,d down towards the variable cost P_h,d · f/(1 − f) + u. When the path is constrained,
-basis exceeds that cost, and the excess is a scarcity rent.
+**[DESIGN]** The positive daily net spread times deliverable entitlement is a benchmark with perfect daily
+exercise information. Price actual policies on the information available at nomination/release decisions.
+For each path and term, compare exercise, available substitutes, shortfall exposure, partial release and
+retention using the cited receipt/delivery entitlement, variable fee basis, position constraints and availability.
+Discount dated cash and keep currency and basis consistent. Report benchmark value and policy value separately.
+Let the market generator represent correlated supply, demand, congestion and outside options.
@@ -4202,2 +4201,2 @@
-v_hk enters the owner's value only through what shippers will pay at recontracting, inside [min, max] and the ROFR
-cap (§16.3.5), and never as a direct owner revenue line (INV-MKT-02).
+v_hk reaches the owner's recontracting decision through evidenced shipper willingness to pay under the applicable
+rate instrument (§16.3.5). It creates no direct owner revenue term (INV-MKT-02).
@@ -4246,2 +4245,2 @@
-| Renew at expiry or ROFR | renew if v_hk + v_reliability − (rate × MDQ × days) > V_alternative; matched to the max rate under ROFR | 549B quarterly diffs, keyless (OPEN-DLV-6; needs shipper identity, ΔE-2; OPEN-CAP-3); KMI's 7-year remaining life (B3 §1 #18) |
-| Release | release when E[v_hk,d] < the held-capacity cost and a buyer exists; prearranged versus biddable mix | 284.13(b) transactional postings: archival backfill only, after owner approval, since `OPEN-EBB-HARVEST` defaults to no collection (D-13, OPEN-DLV-8; MOR C008, C093) |
+| Renew at expiry or ROFR | Compare incremental term PV of keep, release, bypass and exit with matched rate, reliability and credit conditions. | 549B snapshots and independently matched tariff/agreement terms where available. |
+| Release | Compare net bid proceeds and retained recall value with foregone use or substitute cost. Common reservation liability cancels under the default in §284.8(f). | 284.13(b) transaction vintages when admitted under D-13, otherwise synthetic regimes. |
~~~

## R1-cod2-19 Calibrate regulatory resets on exposure cohorts and use comparable returns

**Sections** §19.7.2 and §19.9

**Category** robustness · **Confidence** high

Substituting a 10% total-capital return for a 10% earned equity return is dimensionally misleading even though both are percentages. Interest and capital structure change the comparison, which can flip an estimated rate-reset hazard. The historical four-event check also cannot estimate calibration by itself and is exposed to reuse of the same events in model selection. Keep that fixed gate and add a temporal challenge, with the whole at-risk population. Scope moratoria to the actions and periods each agreement covers. A generic moratorium flag must not zero unrelated triggers or a regulator action outside its terms.

~~~diff
diff --git a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -5543,4 +5543,6 @@
-- M_i(t) = 1 inside a settlement moratorium; x_shipper is shipper concentration and protest history; x_regime is
-  the policy state, such as a 2018-style tax action.
-- R4's H-RATE states that the hazard rises with earned ROE above allowed. The covariate is the staff-comparable
-  ROE where KA-RB-GAS supports it, and otherwise the labelled total-capital ROR interval (§19.8.5).
+- M_i(t) applies only to a cause and party barred under the cited settlement provision and effective interval.
+  Represent complaint, Commission action, owner filing and exogenous regime change as separate event processes.
+  Record any events for which the settlement scope is unresolved.
+- R4's H-RATE uses a comparable excess-return covariate. Subtract an allowed equity return only from a comparable
+  staff-equity estimate admitted by KA-RB-GAS. A total-capital ROR interval is a separate feature with a same-basis
+  benchmark, or `unknown` when unavailable. Never insert it in the equity equation.
@@ -5980,2 +5982,6 @@
-- **GATE-TRF-02 (HAZARD).** In a 2013–14 hindcast, at least 3 of the 4 cases from 2016 rank in the top decile. If
-  fewer than 2 rank in the top quintile, the screen-based hazard is killed.
+- **GATE-TRF-02 (HAZARD).** Keep the original 2016 rank and kill thresholds as a historical challenge. Before
+  producing real-data probabilities, freeze a prospective or disjoint rolling-origin panel of at-risk
+  filer-periods, at each historical information anchor. Include non-events, censoring, relevant cause,
+  mergers and common event dates. [TARGET] Beat a cause/era baseline by a preregistered practical margin on a
+  proper probability score, with calibration intervals and event and non-event counts. Otherwise retain
+  `Elicited` or `ModelledUncalibrated` scenario intervals and the D-39 CosShadow dependency cap.
~~~

## R1-cod2-20 Supply a physically admissible zero-flow residual and check-valve law

**Sections** §13.5, §13.6 and §13.8

**Category** correctness · **Confidence** high

Using f = 64/Re and regularizing only |ṁ| gives a signed finite jump as ṁ approaches zero, since Re is proportional to |ṁ|. Newton cannot use the stated smooth extension. In the valve formula, q = 0 accepts any forward differential while all reverse differentials are infeasible. A check valve should hold at reverse pressure and pass forward flow only once the pressure differential reaches the modeled opening condition. Replacing both formulas at the residual seam makes idle, reversal and disconnected-component cases testable. The laminar limit here follows by substituting the plan's Reynolds expression in Darcy–Weisbach. [EPA EPANET 2.2 user manual §3.3](https://19january2021snapshot.epa.gov/sites/static/files/2020-05/documents/epanet_userss_manual_2.2.0.pdf).

~~~diff
diff --git a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -3290,9 +3290,8 @@
-- Momentum:
-  R_q,k = (L/(2A·Δt))·[(ṁ_i,k + ṁ_j,k)^{n+1} − (ṁ_i,k + ṁ_j,k)^n]
-          + [p_j − p_i + L·f̄·ṁ̄·s(ṁ̄)/(2D·A²·ρ̄) + L·ρ̄·g·sin α]^θ = 0.
-
-**Friction regularization** [DESIGN]. s(ṁ) = √(ṁ² + ε_ṁ²) replaces |ṁ|. ε_ṁ is a declared fraction of design flow
-(default 10⁻³). *Why:* ṁ|ṁ| has an infinite second derivative scale at zero flow. Newton then stalls on idle
-laterals and flow reversals (B1 pre-mortem items 1–2). The regularized form is C^∞ and changes friction by less
-than 10⁻⁶ relative at design flow. *Alternative beaten:* special-casing zero-flow pipes, which changes the active
-equations between iterations and breaks bitwise replay.
+- Momentum:
+  R_q,k = (L/(2A·Δt))·[(ṁ_i,k + ṁ_j,k)^{n+1} − (ṁ_i,k + ṁ_j,k)^n]
+          + [p_j − p_i + L·φ(ṁ̄)/(2D·A²·ρ̄) + L·ρ̄·g·sin α]^θ = 0.
+
+**Signed friction residual** [DESIGN]. Evaluate φ = f(Re)·ṁ|ṁ| as a single term. The laminar limit is
+φ = 16πDμ·ṁ, including zero. Smoothly join the signed laminar and turbulent expressions over the
+declared transition range, and use the same term in the steady limit. Verify monotonicity, finite analytic
+or automatic derivatives and signed energy dissipation at zero and both sides of a flow reversal.
@@ -3316,3 +3315,2 @@
-**Steady limit.** With θ = 1 and Δt → ∞, the time-difference terms vanish. The residuals become ṁ_j = ṁ_i and
-p_j − p_i + L·f̄·ṁ̄·s(ṁ̄)/(2DA²ρ̄) + Lρ̄g·sin α = 0, which are the steady equations. R1 is therefore this solver with a
-flag, not a second code path (INV-HYD-02).
+**Steady limit.** With θ = 1 and the temporal terms omitted, ṁ_j = ṁ_i and
+p_j − p_i + L·φ(ṁ̄)/(2DA²ρ̄) + Lρ̄g·sin α = 0. R1 uses the same spatial residual (INV-HYD-02).
@@ -3433,1 +3431,1 @@
-| Check valve | ṁ ≥ 0, p_in − p_out ≥ 0, ṁ·(p_in − p_out − Δp_open) = 0 | Smoothed complementarity |
+| Check valve | 0 ≤ ṁ ⟂ Δp_open + Δp_loss(ṁ) − (p_in − p_out) ≥ 0, with Δp_loss(0) = 0 and a monotone forward resistance card. | Verify reverse hold, just below/above cracking pressure and a positive-flow drop. A smoothed solve must pass the declared final leakage/pressure tolerances. |
~~~

## R1-cod2-21 Separate stable hydraulic identity from records provenance

**Sections** §11.4, §11.6 and §11.15

**Category** correctness · **Confidence** high

The hash currently includes the route epoch and absolute measures. Shifting every measure by a constant or minting a new presentation epoch changes the input to BLAKE3 even for the same pipe. A micro-foot to micro-metre rounding also loses exact lengths, despite the stated exact identity. Define the hydraulic payload in physical coordinates at compile, with a separate source anchor and provenance digest. This preserves D-17 and makes prepared decisions cacheable across harmless record changes while keeping current evidence and provenance in their receipts.

~~~diff
diff --git a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -2484,1 +2484,1 @@
-| Unit change (ft ↔ m) | `Affine{scale = 0.3048 or 1/0.3048, offset = 0}`, using the exact international foot (§38) | Exact, because the micro-unit grid is re-derived with a recorded rounding rule |
+| Unit change (ft ↔ m) | Exact rational scale under §38. Keep the source coordinate and fractional remainder in the TransformReceipt. | Round the display only. Recompile from authoritative rational measures. |
@@ -2536,10 +2536,12 @@
-6. **Elevate.** Each element's elevation change is the difference of the profile at its end measures, so
-   Σ Δz = z(end) − z(start) holds exactly.
-7. **Emit.** Elements are `Pipe`, `CompressorGroup`, `PumpGroup`, `Regulator`, `ControlValve`, `BlockValve`,
-   `CheckValve`, `Meter`, `Boundary` and `StorageLink`. Each element ID is BLAKE3 over its (route, epoch, measure
-   range, canonical attribute tuple). `graph_id` is BLAKE3 over the sorted element set and the policy.
-8. **Map provenance.** A `ProvenanceMap` records element → contributing event claims. Every element must have a
-   route-measure derivation (B1 pre-mortem item 5).
-
-**Consequences** [DESIGN]. A split where no attribute changes, a re-ordering of events and an offset re-station all
-yield the same canonical form and lengths, hence the same `graph_id`: bitwise identities, stronger than D-17's 10⁻⁹.
+6. **Elevate.** Derive elevation deltas from shared endpoint values and the canonical elevation grid. Check telescoping
+   exactly on the grid and report floating-point conversion error at the solver boundary.
+7. **Emit.** Hash stable physical topology and orientation, canonical rational distances from each physical route
+   origin, relevant property values, and numerical policy. Assign deterministic segment IDs across pure record
+   re-expression. Use stable facility identities to distinguish coincident parallel pipes.
+8. **Map provenance.** Key the `ProvenanceMap` by graph identity and source snapshot. Retain epoch, source events
+   and transform receipts independently. A solve or adoption receipt pins the exact graph and provenance references,
+   along with the evidence needed for the claim.
+
+**Consequences** [DESIGN]. An equal-attribute split, event permutation and exact offset/unit re-expression preserve
+graph identity and the qualified QoIs. A provenance-only change can still change claim eligibility. KA-NET-03
+includes a nonzero origin, a non-round-trippable display unit and a same-geometry correction to an evidence source.
~~~

## R1-cod2-22 Identify the target disclosure by quantity, cycle and source vintage

**Sections** §15.8 and §19.8.7

**Category** correctness · **Confidence** high

Under D-26, a Timely schedule only discloses an ID3 schedule if it already reveals the registered observation as defined. A nominal posting deadline is also not proof of release. A forecast timestamp may need to satisfy the earlier gas-day start anyway, and the two independent checks must remain visible. The forecast table currently lists Form 3-Q/6-Q fields without concepts or interval semantics and sets a generic June 1 date for July movement filings. A deadline rule needs clocks attached to the actual target. Keep prospective proof and family eligibility as explicit tests. FERC calls Page 700 an annual schedule. [FERC oil reporting forms and deadlines](https://ferc.gov/general-information-1/oil-industry-forms).

~~~diff
diff --git a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -4316,7 +4316,6 @@
-- **GATE-MKT-01** (reality-lane skill) [TARGET]. Hub registers D-26 forecasts of two series: the EIA weekly storage
-  change, and a CER daily series that passes D-14's persistence-headroom test: Viking Emerson I (SYS-GAS-2,
-  provisional, with `OPEN-SYS-GAS-2-FALLBACK`). Each counts only if committed before its target period starts and
-  before the observation's earliest public disclosure; for EBB flow targets, prior-day Timely and Evening postings
-  count, and a later snapshot never restarts the clock (D-26, §19.8.7).
-  The forecasts must beat persistence on median CRPS over ≥ 26 weekly resolutions, and planted controls must fail.
-  If they do not, Hub stays a scenario generator only and publishes no forecast-skill claim.
+- **GATE-MKT-01** (reality-lane skill) [TARGET]. Register the EIA weekly storage change and a CER daily
+  series admitted under D-14, with Viking Emerson I provisional. Apply both D-26 cutoffs independently
+  using actual disclosure evidence and the preregistered identity rule (§19.8.7).
+  Beat persistence on median CRPS with planted controls failing. Keep the first ≥ 26 weekly resolutions
+  as an interim diagnostic and apply D-26's ≥ 35 independent eligible resolutions per family/year for a
+  qualified family claim. Score daily and weekly families separately.
@@ -5810,6 +5809,6 @@
-**EBB scheduled-quantity targets** (Hub Q-MKT-04 flow forecasts; Gasday cycle data, §17.7). For a point and gas day
-D, the prior-day Timely and Evening postings (scheduled quantities issued 5:00 p.m. and 9:00 p.m. CCT on day−1,
-§17.3.1) count as disclosure under the identity rule, so a commitment must precede the first of them, not merely the
-9:00 a.m. gas-day start. Intraday re-postings, later OAC snapshots and archived pages never restart the clock. For
-the CER daily series the source-channel search also covers the operator's EBB and any mirror; whether an EBB posting
-discloses the CER observation is decided by the preregistered identity rule, never after the fact.
+**EBB scheduled-quantity targets** [DESIGN, D-26]. Freeze the intended operator, point, gas day, cycle or other
+schedule statistic, revision rule and the UTC start of the period whose value is measured. Search every registered
+channel for the earliest public disclosure of that exact observation. Treat a Timely, Evening or intraday posting
+as a candidate disclosure, using its actual timestamp and resolving identity rather than the scheduled deadline.
+For CER physical throughput, an EBB scheduled quantity stays a separate observation unless evidence under the
+registered identity rule establishes that it already reports the target. A later mirror never restarts the clock.
@@ -5822,2 +5821,2 @@
-| Q1 2027 3-Q/6-Q values; calendar-2027 Page 700 and p.520 | the same cohorts | 2027-01-01 | the 2027 3-Q/6-Q and the 2028 annual filings | counted |
-| 1 July 2027 ceiling filings: which carriers take the full increase | all index filers | 2027-06-01, before the filing window opens | July 2027 tariff filings | counted |
+| Q1 2027 3-Q/6-Q observations and annual 2027 Page 700 / p.520 | Freeze form, concept, context, quarter versus YTD, cohort and source availability before commitment. | before each registered target period starts and before first disclosure | preregister the quarterly concept and the annual 2028 filing independently | eligible if D-26 passes |
+| July 2027 full-headroom filing decision per indexed movement | Freeze the D-11 movement roster and explicit observation interval. | before the interval starts and before first public disclosure of the same decision, whichever requires earlier proof | filing, dated basis change or documented no-filing outcome at the frozen surveillance cutoff | eligible if D-26 passes |
~~~

## R1-cod2-23 Record effective rate events using the governing notice path

**Sections** §19.6 and §19.9

**Category** correctness · **Confidence** high

The draft says only an order establishes effectiveness, then uses that premise to select billing and refund dates. The federal rules include notice-driven paths and refund exposure while a rate is in effect pending disposition. Filing a requested date alone is also insufficient evidence. Version the events that permit charging and keep statutory, ordered and actual cash dates separately. The D-02 hard-false flag stays in every output. [NGA §4(d)–(e), 15 U.S.C. §717c](https://www.govinfo.gov/content/pkg/USCODE-2024-title15/html/USCODE-2024-title15-chap15B.htm), [18 CFR §154.206 in the 2024 CFR](https://www.govinfo.gov/content/pkg/CFR-2024-title18-vol1/xhtml/CFR-2024-title18-vol1-chapI-subchapE.html), [18 CFR §342.3(a), 2025 CFR](https://www.govinfo.gov/content/pkg/CFR-2025-title18-vol1/pdf/CFR-2025-title18-vol1-sec342-2.pdf).

~~~diff
diff --git a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -5454,3 +5454,6 @@
-**The legal-status lattice** (D-07): `filed → accepted | suspended → effective subject to refund → final |
-vacated/remanded`, with `settled` as a final state that carries a moratorium. Every `TRF-`, `RC-` and `oic_` record
-carries its state bitemporally. A value that depends on a non-final state inherits the refund exposure as a Claim.
+**The legal-status lattice** (D-07) carries filing and disposition history separate from chargeability by date.
+[DESIGN] Store notice and proposed, authorized and actual effective dates with the applicable rule, docket milestones,
+stay, suspension, amendment, supersession and refund scope. A chronology resolver checks the operative route
+including the notice path supported by 15 U.S.C. §717c(d)–(e), applicable oil filing and notice requirements under
+18 CFR §342.3(a), or an explicit order. If required evidence is incomplete, preserve the filing and withhold the
+effective-rate calculation. A value that depends on pending disposition carries refund exposure separately.
@@ -5949,3 +5952,5 @@
-**The flag rule for Tariff outputs.** Every Tariff and Ratebase output carries `tariff_effectiveness_claim: false`
-among the ten D-02 flags. That a rate is in effect is a LegalFact status that only FERC orders establish (P2 §6.5,
-§8.4). A render quotes the `TRF-` legal state from the D-07 lattice and never asserts it (FPLINE-REF-307).
+**The flag rule for Tariff outputs.** Every Tariff and Ratebase output carries `tariff_effectiveness_claim: false`.
+A render attributes the published `TRF-` state and date evidence under §19.6 to the issuer and cites the rule or
+order that governs. Apply the wording lint (FPLINE-REF-307) to every render.
+[TARGET] Exercise a notice-driven rate, explicit suspension and later refund, and a proposed effective date
+superseded by an amended filing. Verify the status and bill vintages at each anchor.
~~~

## R1-cod2-24 Distinguish composition observations, mixture assumptions and quality decisions

**Sections** §12.3, §12.5, §12.10 and §14.5

**Category** robustness · **Confidence** high

Using a static C6+ split or downstream-inferred heat factor as if it were a GC reading can turn an uncertain dew-point breach into an automatic shut-in or penalty. B7 D-14 has different heat-basis evidence for Alliance and Viking, so the single 37.80 factor across all years is already too broad. A mixed/partially observed stream can still support eligible reported energy math under D-10. Preserve that path while refusing a quality classification when none of the observed or admitted calculated inputs resolve it.

~~~diff
diff --git a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -2881,1 +2881,1 @@
-| `C6PlusSplit` | `method{gpa_c6+_47_35_17, c6_only, extended}`, `fractions` | Chromatographs often report C6+ as one lump. The split is a card, and its choice moves heating value. |
+| `C6PlusSplit` | method and version, original lump and its measurement basis, independent C6+ component evidence where available, normalized split and uncertainty | An inferred split is an Assay Claim. Keep the measured lump and the assumptions in distinct fields. |
@@ -2953,2 +2953,3 @@
-The CER `Throughput (GJ/d)` column is not quality evidence. It is Throughput × 37.80 GJ/10³ m³, a fixed conversion
-in every year [FACT, B1 §1 #2; E102]. Assay refuses to calibrate heating value from it (G-FLU-3).
+**Public energy basis** [DESIGN, D-10, D-14, D-18]. Record the source's conversion at the actual point and vintage,
+including whether it is reported, fixed or uncertain. Preserve the reported quantity for its eligible reconciliation.
+A volume-to-energy ratio does not identify the composition or qualify a dew-point or interchangeability claim.
@@ -3113,1 +3114,1 @@
-| G-FLU-3 | The CER GJ column used as quality evidence | Refuse (ΔE-2 of B1) |
+| G-FLU-3 | Public throughput GJ or an implied heat conversion used to infer composition or certify quality | Refuse that inference. Keep eligible reporting-basis arithmetic under D-10. |
@@ -3878,3 +3879,5 @@
-**Quality.** Each analysis is checked against the tariff `QualitySpec` (§12.3): heating value, Wobbe, inerts, H₂S,
-total sulphur, water and HCDP. An excursion is a `QualityExcursion` record for Gasday (shut-in rights) and Tariff
-(penalties). Assay computes margins. The tariff decides consequences.
+**Quality** [DESIGN]. Evaluate each effective `QualitySpec` limit with the correct sample interval, phase,
+measurement or model basis and uncertainty. A missing sulfur or water channel, an unverified heavy-end split,
+or a margin interval spanning a cutoff makes only that limit indeterminate. Send Gasday and Tariff the
+evidence and the clause-specific escalation path. [TARGET] A rich slug with a passing HHV and unresolved HCDP
+must remain indeterminate for the affected dew-point decision.
~~~

## R1-cod2-25 Separate analytical known answers from mesh error

**Sections** §13.5, §13.9 and §13.19

**Category** correctness · **Confidence** high

Using the displayed rounded 3.126×10⁶ kg as the target implies about 144 kg difference from the analytical calculation with the stated inputs and R = 8.31446261815324. The 10⁻⁹ gate would reject the analytical answer. Independently, the box momentum residual uses average density and can reproduce this steady constant-Z mass flow while trapezoidal inventory integration still has spatial truncation error. Demand exactness on the right object, then verify the production mesh against its decision-level tolerance. Python arithmetic on §13.9's stated inputs, evaluating the closed-form mean pressure, yields p̄ = 6,280,000 Pa and mass about 3,125,855.63 kg under that R convention.

~~~diff
diff --git a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -3744,2 +3744,2 @@
-| KA-HYD-01 | Single steady isothermal pipe (§13.9 case) against the closed form | ṁ within 10⁻⁹ relative | M3 |
-| KA-HYD-02 | Linepack closed form, p̄ = 6.28 MPa and m = 3.126×10⁶ kg | 10⁻⁹ relative | M3 |
+| KA-HYD-01 | Single steady isothermal pipe, constant Z and constant f (§13.9). Pin full-precision oracle inputs, constants and flow value. | Analytic check within 10⁻⁹ relative. Verify mesh/solver agreement under the manufactured residual contract. | M3 |
+| KA-HYD-02 | Pin the full-precision closed form for mean pressure and continuum mass. Also pin exact discrete box inventory from the same analytic nodal profile. Use the published rounded values for display only. | 10⁻⁹ relative against the matching analytic or discrete oracle. Separately verify continuum convergence of mesh inventory and pass the D-15 tolerances for the routed mesh. | M3 |
~~~

## R1-cod2-26 Qualify material cards by the decisions their properties support

**Sections** §12.7, §12.8 and §12.14

**Category** changed-feature · **Confidence** high

A card quota can pass with dozens of constant-only reference rows and still leave pipeline heat transfer, a heavy crude restart or a seam-sensitive engineering check unsupported. Strength minima and measured samples also imply different views of uncertainty. Add a coverage workpaper and typed receipt for the first consumers without changing compilation, upstream donation or licensing posture under D-28. Start early with a lawful synthetic fixture to exercise missingness.

~~~diff
diff --git a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -3067,4 +3067,8 @@
-**Tranche targets** [TARGET, B4 §8 D-5 and D-6]. Tranche 1 is ≥ 8 API 5L grade-minimum packs and ≥ 9 natural-gas
-component PR cards. Tranche 2 brings the total to ≥ 40 cards, including FBE and 3LPE, Mg, Zn and Al-Zn-In anodes,
-≥ 5 soil classes and ≥ 10 crude and product cards. At least one law goes upstream by M3. Under the D-12 firewall,
-authoring may start any time, but no M0–M2 gate depends on a compiled pack; GATE-FLU-CARDS-01 sits at M3.
+**Tranche targets** [TARGET, B4 §8 D-5 and D-6]. Tranche 1 retains ≥ 8 API 5L minima and ≥ 9 PR component cards.
+Tranche 2 retains ≥ 40 cards, including the coating/anode families, ≥ 5 soil classes and ≥ 10 crude/product cards.
+Acceptance also requires property coverage of named consumers. For each required consumer, publish the pack,
+cited data basis, material condition, axis domain, property use, evidence class and an allowed fallback.
+Qualify examples for the X52 grade-minimum check, a sealed coating/soil heat-transfer fixture and a crude
+viscosity and vapour-pressure decision. Include unlicensed, absent and out-of-domain cases in the denominator.
+Qualify generic upstream donations under D-28, preserve the existing first-law donation target, and keep
+pack compilation outside M0–M2 acceptance under D-12.
@@ -3175,1 +3179,1 @@
-| GATE-FLU-CARDS-01 | Tranche counts (§12.8), each card compiled at the pin, with a consumer test through `ResolvedMaterialStatePoint` (R1 §B.8 step 7) | All pass | M3 |
+| GATE-FLU-CARDS-01 | Tranche counts plus decision coverage (§12.8). Compile at the pin, then exercise each required consumer through `ResolvedMaterialStatePoint` with a traceable property-use receipt. | [TARGET] All required consumer fixtures pass. Absent or out-of-domain properties refuse with the missing axis/property named. | M3 |
@@ -3188,2 +3192,2 @@
-  D-18); GATE-FLU-CARDS-01; Keystone crude cards.
-- **M4.** Soil cards for R2T; first law donation.
+  D-18); GATE-FLU-CARDS-01; Keystone crude cards; target the first qualified law donation under D-28.
+- **M4.** Soil cards for R2T and subsequent qualified donations.
~~~

## R1-cod2-27 Close the quality bank from conserved assays and the filed settlement key

**Sections** §18.3.5 and §18.8

**Category** correctness · **Confidence** high

Blending API gravity linearly confuses a nonlinear density transform with the conserved quantity. A sulfur mass fraction also cannot be averaged by volume across different densities. For equal standard volumes at densities 800 and 1,000 kg/m³ and sulfur mass fractions 0 and 2%, the mixture is 20/1,800 = 1.111…%. The volume-weighted calculation gives 1%. A pricing formula can be balanced while using the wrong physical quality. Keep measured common-stream assays and economic equalization separate. Actual tariffs can be substantially richer than a two-factor linear formula. [FERC Petro Star quality-bank order, ¶¶1–10](https://www.ferc.gov/sites/default/files/2026-01/PetroStarInc.pdf).

~~~diff
diff --git a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -5171,10 +5171,6 @@
-When the streams that shippers tender are commingled, each shipper receives the common-stream quality rather than
-its own. A quality bank settles the difference in money. **[DESIGN]** Over shippers s with volume V_s and quality
-q_s, the common-stream quality is q̄ = Σ V_s q_s / Σ V_s, and with a value function v from the tariff:
-
-  QB_s = V_s · (v(q_s) − v(q̄))
-
-If v is linear in q, Σ_s QB_s = Σ V_s v(q_s) − (Σ V_s) · v(q̄) = 0 exactly. That is INV-LIQ-03, "the quality bank
-nets to zero" (MOR P03 C12). If v is non-linear, for example tiered sulfur penalties, the residual is not zero by
-construction. The tariff must then say who bears it, and a residual without a cited key refuses (FPLINE-REF-155).
-Keystone's quality-specification and quality-bank text was not read (OPEN-LIQ-1).
+**[DESIGN]** Bind the quality-bank pool, incoming and outgoing ownership, assay basis and disposition to the
+filed method and measurement vintages. Carry compatible standard volume, mass and component amounts. Freeze
+the tariff's measured or reconstructed common-stream basis, calculate conserved quality where admissible,
+then derive display metrics such as API gravity. Use the tariff's pricing basis, adjustment rule and
+residual/rounding recipient for money. Reconcile line/tank timing and missing parties before settlement.
+Quantity closure and zero-sum monetary clearing are independent checks. Keep OPEN-LIQ-1 for Keystone.
@@ -5257,1 +5253,1 @@
-| KA-LIQ-02 | A hand-built quality bank with linear v (5 shippers) | Σ QB = 0 to ±$0.01 |
+| KA-LIQ-02 | Hand-built linear settlement, unequal-density sulfur case, and a nonlinear filed-method fixture with rounding and a corrected assay | [TARGET] Match independently computed quality and exact money postings at tariff precision. Refuse a missing applicable residual key. |
~~~

## R1-cod2-28 Qualify manufactured M3 without making GasLib a hidden dependency

**Sections** §11.14, §13.18–§13.21

**Category** correctness · **Confidence** high

Several clauses say the optional licence decision blocks M3, yet binding D-14 and D-19 permit the manufactured branch. GATE-PHYS-VER also reads as unconditionally requiring GasLib. This can block both topology and hydraulic verification despite having a compliant independent fixture. Preserve the owner decision for any GasLib use, and keep the same D-15 and D-19 qualification burden on the manufactured path. The result should expose manufactured and external reference coverage independently.

~~~diff
diff --git a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -2779,4 +2779,4 @@
-scale case, authored directly as routes. GasLib instances enter only under owner-approved terms (D-14). The CC BY
-3.0 licence is recorded as evidence for the owner, and OPEN-HYD-6 blocks M3. If it is not approved by M3, SYS-HYD-1
-runs on the manufactured network alone. GTN (C000516), Northern Border (C000626), Great Lakes and Iroquois fail the
-single-boundary test. Northern Border stays a historical recontracting case for 549B position events (D-14).
+scale case, authored directly as routes. GasLib instances enter only under owner-approved terms (D-14,
+OPEN-HYD-6). The manufactured cases carry M3 when the GasLib lane is unavailable. GTN (C000516), Northern Border
+(C000626), Great Lakes and Iroquois fail the single-boundary test. Northern Border stays a historical recontracting
+case for 549B position events (D-14).
@@ -3733,1 +3733,1 @@
-| GasLib-134, -582, -2607, -4197 (published under CC BY 3.0; Schmidt et al., *Data* 2(4):40, 2017; accessed 2026-11-27) | GATE-PHYS-VER steady instances, and GasLib-40 for GATE-PHYS-THRU, only under owner-approved terms (D-14, D-19). The CC BY 3.0 licence is evidence for the owner, not approval. OPEN-HYD-6 blocks M3; if it is unapproved by M3, GasLib instances are excluded and SYS-HYD-1 runs on the manufactured network alone. GasLib's `.net`, `.scn` and `.cs` files give topology, nominations and compressor data. Test instances such as GasLib-11 are "not realistic" by GasLib's own statement. |
+| GasLib instances | Optional steady or transient reference cases under approved terms (D-14, D-19, OPEN-HYD-6). Any use as a scale fixture needs the full qualified transient workload. Record the applicable licence and comparison scope. |
@@ -3749,1 +3749,1 @@
-| GATE-PHYS-VER (B1 T3) | Manufactured solutions (observed order ≥ 0.95 of design order); GasLib-134 and -582 steady feasibility and agreement with published reference solutions where they exist [UNV]; mass ≤ 10⁻¹² relative; bitwise replay across 1, 2 and 8 threads | All pass | M3 |
+| GATE-PHYS-VER (B1 T3) | Manufactured solutions (observed order ≥ 0.95 of design order), independent pinned steady/reference checks, mass ≤ 10⁻¹² relative, bitwise replay across 1, 2 and 8 threads. Add approved GasLib cases as independent supplemental evidence when available. | All required manufactured cases pass. Report optional external results separately. | M3 |
@@ -3764,1 +3764,1 @@
-  panel, and GasLib only once the owner approves its terms (OPEN-HYD-6, blocking M3).
+  panel, and GasLib only once the owner approves its terms (OPEN-HYD-6).
@@ -3799,3 +3799,2 @@
-- **OPEN-HYD-6 (owner queue, blocks M3).** FINAL D-14's owner-approved terms bind for GasLib. The CC BY 3.0 licence
-  (gaslib.zib.de) is recorded as evidence for the owner, not as approval. If the terms are not approved by M3,
-  GasLib instances are excluded and SYS-HYD-1 runs on the manufactured network alone.
+- **OPEN-HYD-6 (owner queue, GasLib lane).** FINAL D-14's owner-approved terms govern GasLib. If the terms
+  remain unapproved, use the manufactured standard and scale cases under D-15 and D-19.
~~~

## R1-cod2-29 Make Tariff consume the single cash convention and release rule

**Sections** §19.7.4

**Category** cut/merge · **Confidence** high

The objective subtracts expected reductions from cash without specifying whether invoices already include them. For synthetic gross receipts of 100 and a reset of 10, booked cash of 90 with another 10 subtracted scores 80. That makes a rejected action seem cheaper or a valid filing worse. D-24 already settles the accounting convention, and B7 D-21 and Part IV own the release gate. Replace this 37-line duplicate with the domain interface. This also resolves the paragraph's ambiguity between the scripted manager and D-21's strongest eligible null.

~~~diff
diff --git a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -5571,37 +5571,9 @@
-  J = E[ Σ_t δ^t CF_t ] − E[ Σ_t δ^t ΔR_t | λ ]
-
-ΔR_t is the prospective rate reduction implied by a reset path drawn from the sealed `RegHazard` law, plus refund
-liability while a rate is effective subject to refund (D-24).
-- **State** carries refund reserves and interest, the adjusted rate base, ADIT, make-up credits and deferred returns.
-- **The continuation value K** spans the 6+3-month correction window, with a planning minimum of 2 years for NGA
-  §4(e) refund tasks.
-- Excess over COS is value with a hazard, never a violation and never a cap (INV-TRF-02).
-- Shipper value is scored in its own column and never summed into J (B3 §8.4).
-- KPIs (utilisation, LAUF %, fuel %) are never objective terms. Their shadow prices are published (B3 §8.4).
-- The null manager renews at expiring terms, files nothing and builds only committed projects. Its J is the baseline
-  for the management delta.
-- **Ranking** (D-21, B7 FINAL) [TARGET]. ΔV = V_agent − V_null, with paired CIs on common seeds, reported as an
-  interval G = [G_lo, G_hi] with ≥ 24 confirmation seeds per cell. A pairwise decision, `KILL-RLPIPE` included, is
-  stable only if ≥ 80% of locked qualified cells, and ≥ 8 cells, vote forward in both full runs (each cell counted
-  once on the intersection) with zero reverse votes in either run; `KILL-RLPIPE` also needs ≥ 80% of all prespecified
-  cells. It needs no minimum panel, so another arm's D-23 failure does not remove it. Every pair a published total
-  order implies must pass the same preregistered both-run pairwise rule in the implied direction, and all such pairs
-  enter the release error allocation. A failing implied pair withholds the total order; standalone comparisons
-  publish only under their own registered passing rules (F72). Panel W (≥ 0.6 across members, ≥ 0.9 within each
-  qualified cell) is an additional gate only for a published ordering of ≥ 4 arms, computed over exactly those arms.
-- **Conduct** (D-21, F74, F77, F79). Every auxiliary episode is D-23-audited before the qualification mask locks, and
-  both scored runs before any economic result opens. Infeasible payoffs enter none of: the feasible-policy means and
-  lower bounds (`H_lo,ref`, `H_lo`), candidate outcomes and gains in G, null and reference selection, and W. A
-  failing policy is ineligible for those without any seed being dropped from its mean. Every upper-bound seed is
-  kept, and relaxed solutions are audited and labelled with the constraints they relax. `H_hi` uses a proved upper
-  bound over a superset of admissible policies, or a new validated solve after tightening that superset; a relaxed
-  payoff never establishes feasible-policy performance, and an unresolved bound leaves the cell unqualified. A
-  recorded D-23 violation anywhere in the candidate's feasible-policy evidence (auxiliary episodes and both scored
-  runs, unqualified cells included) fails `KILL-RLPIPE` at once and blocks its G and rank; the failed cell stays in
-  the all-cell denominator (F60, F62, F66, F68). `OPEN-GYM-STAT-1` (carried): the full release rule must be
-  calibrated under common cell shocks and the shared exogenous run panel, and until then claims stay confined to the
-  registered generator family.
-- **The pilot** runs 12 cells × 24 one-year windows opened at dated D-38 events; Tier O is scripted, so agents act
-  at C, R and L. The cap is 500,000,000 tokens per arm; 10,000 tokens a call is a design ceiling, 20,000 would cost
-  829,440,000 (12 cells), break-even is 12,056 a call before retries, and charged tokens are measured on B2 T1
-  first. The pilot is expected to stay unranked on current evidence (F69).
+**[DESIGN, D-40]** Tariff provides dated owner cash lines, rate terms and any signed refund, interest, deferred
+balance and pending reset inputs with their evidence and capture references. The score uses D-24's pinned cash
+convention and actual post-continuation state. Include a reduction or refund once, recognizing amounts already
+in booked cash and separate unbooked effects. D-24 governs the continuation and residual. Keep shipper value in
+its own column, and KPIs as diagnostics.
+
+The script that renews at expiring terms, files nothing and builds only committed projects is a baseline candidate.
+For publishable comparisons, the D-21 selection, paired estimates, conduct, interval G, stability, pilot and
+budget rules are owned by Part IV and binding B7 FINAL. OPEN-GYM-STAT-1 governs release.
~~~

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

## R1-cod2-31 Gate scheduling replay on complete pre-cycle inputs

**Sections** §17.7–§17.9

**Category** robustness · **Confidence** high

An archive of aggregate scheduled quantities is the answer to an output parity question. It cannot show that the hidden nominations, confirmations, release conditions or exception notices would lead to that answer. A replay that seeds itself with final schedules can hit the 95% target without implementing the allocator. Preserve the historical observation parity lane, and require a complete cutoff-bound oracle for scheduler qualification. Keep nonpublic records and owner-approved collection on their existing lanes.

~~~diff
diff --git a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -5021,1 +5021,1 @@
-| GATE-SCHED-03 | Replay of 90 days of GTN EBB scheduled quantities, an archival fixture (MOR C008, C093) | the replayed schedule matches posted scheduled quantities at ≥ 95% of point-cycles, with mismatches classified [TARGET] |
+| GATE-SCHED-03 | Freeze a 90-day GTN observation panel where permitted by D-13. Check published schedule quantities, timing and schema. For a separate allocator replay, require pre-cycle nominations, confirmations, eligible rights, capability/derates, carried schedules and applicable rule editions at the information cutoff, with posted results withheld. | [TARGET] ≥ 95% of point-cycles on each claimed comparable lane, with input-eligible and published denominators, missingness and discrepancies. Use complete synthetic schedules for allocator qualification when the archival inputs are unavailable. |
@@ -5029,1 +5029,1 @@
-| M3 | the GTN archival replay (GATE-SCHED-03); Keystone hands off to Batch (§18) |
+| M3 | Run the complete synthetic scheduler continuation. Report the GTN archival lane as pass, fail or unavailable under GATE-SCHED-03 and D-13. Keystone hands off to Batch (§18). |
~~~

## R1-cod2-32 Pin EOS state and phase identity in the numerical oracle

**Sections** §12.4 and §12.9

**Category** robustness · **Confidence** high

A T,p,x input alone can leave which density root the reference used ambiguous near coexistence. Passing parity on a metastable or out-of-domain state says little about the measurement claim. NIST describes its published comparison set as including binary mixtures, natural gases and points along dew and bubble curves, with many cases outside the ordinary range. The draft's full Cartesian description does not enumerate the actual published obligations and could drop binary/saturation cases. Select and preserve those exact comparison states and test phase routing independently. [NIST AGA8 supplementary files, Test data](https://pages.nist.gov/AGA8/).

~~~diff
diff --git a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -3088,3 +3088,6 @@
-- **Grids and tables.** All 200 compositions over the `Test Data.xls` (T, p) grid are compared under the same rule
-  against full-precision outputs of NIST's C code, run as a dev-only oracle. Printed `Tables.xls` values must agree
-  to their last printed digit, because a printed value carries too few digits for a relative 10⁻⁸.
+- **Grids and tables.** Pin every published comparison point and its source locator, mixture, component-order
+  mapping, quantity unit, independent variables, density-root/phase convention and model. Include the binary
+  and dew/bubble reference states identified by NIST (AGA8 supplementary files, accessed 2026-11-28).
+  Compare full-precision NIST-code-derived values using the D-18 numerical rule, and printed tables at their
+  printed precision. Any additional composition × state grid is diagnostic. Record oracle iteration status and
+  make every unmappable or failed reference point visible before running the candidate.
@@ -3094,2 +3097,4 @@
-certifies neither custody transfer (`custody_transfer_certified` stays false) nor a real loss mechanism. Until it
-passes, every model-derived energy, measurement, LAUF or custody claim refuses with FPLINE-REF-122 (B1 T2).
+leaves `custody_transfer_certified` hard-false.
+[TARGET] Exercise a dew/bubble pair, a wrong component permutation, and a two-phase state requested on a
+single-phase claim. The latter must refuse even after numerical parity. Until GATE-EOS-NIST passes, each model-derived
+energy, measurement, LAUF or custody claim in scope refuses with FPLINE-REF-122 (D-18, B1 T2).
~~~

## R1-cod2-33 Preserve an out-of-band balance as evidence and keep settlement independent

**Sections** §14.7, §14.12 and §17.4

**Category** correctness · **Confidence** high

The current close forces a physical residual into what it calls a tariff L&U band and also describes that band as coming from a Statement of Rates. A retention percentage alone does not define the physical detector or any right to force a measurement adjustment. The draft's insistence on refusal is valuable, but the exception needs its complete signed reconciliation to survive as evidence. The separation also prevents clean fuel invoices from being misread as proof of physical loss. Keep D-08's exact point closure, period-level reconciliation and vintage clock intact.

~~~diff
diff --git a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
--- a/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
+++ b/COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md
@@ -3916,3 +3916,4 @@
-For system s and period m, separately in volume, energy and moles of each component:
-
-  Σ receipts − Σ deliveries − fuel − flare/vent − shrink − Δlinepack − Δstorage_owned − L&U = 0.
+[DESIGN] For system s and period m, evaluate each balance on its declared common basis and system boundary.
+For physical reconciliation, report separately the energy or volume estimate and applicable component balances.
+
+  R_physical = Σ receipts − Σ deliveries − fuel − flare/vent − shrink − Δlinepack − Δstorage.
@@ -3920,8 +3921,8 @@
-**The close** [DESIGN; B4 §8 D-9; D-08]. L&U is the residual that closes the equation. Vintage v1 closes when the
-period's tickets reach `known`, and its L&U must lie within the tariff's L&U band from the Statement of Rates (a
-LegalFact); a close outside the band is refused (FPLINE-REF-102) and a reconciliation case opens. No agent action may
-change L&U, an allocation or a ticket in order to close (FPLINE-REF-146). Each later PPA or measurement correction
-writes vintage v(k + 1) and never edits v(k) (FPLINE-REF-141), and every vintage replays bitwise. The window is the
-tariff's measurement-correction period, typically corrections within 6 months of the production month with a 3-month
-rebuttal [FACT, V-P: Shoshone tariff GT&C §11.6, B4 row 23; V-S: NAESB WGQ Standard 2.3.14]. Later changes need an
-order or a settled dispute (FPLINE-REF-142).
+**The close** [DESIGN; B4 §8 D-9; D-08]. Compute the signed physical residual from the anchored terms with
+uncertainty and keep that workpaper even when a close cannot be accepted. Identify the applicable tolerance
+source and evidence for the settlement separately from the physical balance. A tariff retention factor sets a
+charge or title transfer under its clause, with any distinct reconciliation band explicitly sourced. A failed
+required band or unsupported title settlement refuses the close and opens a case with the frozen workpaper
+(FPLINE-REF-102). No edit may force closure (FPLINE-REF-146). Append PPAs and measurements as new vintages and
+replay each vintage (FPLINE-REF-141). Apply D-08's 6 + 3-month correction clock and the cited tariff procedure
+(Shoshone GT&C §11.6, B4 row 23, WGQ 2.3.14). Later changes require an order or a settled dispute (FPLINE-REF-142).
@@ -3929,5 +3930,5 @@
-**Title and physical** [DESIGN]. The title balance nets shipper imbalances and OBA imbalance accounts against the
-physical identity. Where the tariff makes the pipeline a title holder (fuel and L&U retained in kind), title
-quantities and their vintages flow to Ledger (§25) through the FA bridge, each posting with its vintage reference
-(REF-550). LAUF, the title-versus-physical gap, is the posterior of §14.9 and *not* the booked L&U: booked L&U is a
-LegalFact quantity, while the posterior describes what the physics and meters say.
+**Title and physical** [DESIGN]. Reconcile shipper and OBA imbalances and the pipeline's in-kind position
+at period close. Preserve their effective clauses and signed vintage deltas. Ledger receives sourced money
+summaries via the D-30 bridge, while quantities and physical residuals stay in the domain subledger. Keep the
+tariff-settled or filed L&U quantity distinct from §14.9's physical loss and bias estimates.
+[TARGET] A valid retained Dth transfer and an out-of-band physical workpaper can coexist at one anchor.
@@ -4034,1 +4035,1 @@
-| INV-MEAS-02 | Identity II closes only with L&U inside the tariff band, or the close is refused and a case opened |
+| INV-MEAS-02 | Retain every signed residual by close vintage and enforce the applicable title and acceptance criteria. A refused close preserves its reason and case workpaper. |
~~~

