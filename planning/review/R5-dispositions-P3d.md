# Round 5 dispositions: P3d (§25–§28: Ledger, Manifold, Openseason and Dealroom, Stamp)

Integrator: G06, round-5 P3d.

**Inputs:**
- `R5_bundle_G06.md`;
- `R5_LEAD_DECISIONS.md` (L5-01 to L5-10);
- `R5_ROUTING.md`;
- `INTEGRATE_BRIEF.md`;
- `planning/PLAN_SPINE.md` §D;
- `planning/PLAN_SPINE_D_B7_FINAL.md` (D-11, D-12, D-30, D-37, D-40, D-41, D-42), plus the R1 and R2 stats amendments.

Line numbers are the Part file's after integration. Section numbers are the Part's own.

**Primary sources (L5-08), read 2026-11-28:**
- FASB Interpretation No. 47 (March 2005), https://storage.fasb.org/aop_FIN47.pdf, pp. 1–8: ¶¶3–7, footnotes 1 and 9, ¶A8, and Examples 2–3 (¶A9–A10).
- 18 CFR Part 201, General Instruction 24 A–B, govinfo CFR 2025 edition (revised 2025-04-01), https://www.govinfo.gov/content/pkg/CFR-2025-title18-vol1/xml/CFR-2025-title18-vol1-part201.xml. It was downloaded with a generic client and parsed with `python3 -I`, and the quotes were taken verbatim.
- ASC 410-20 was not re-read, because it is behind a paywall. That gap is OPEN-FA-8.

**Scripts** (numpy-only, `python3 -I`, all exit 0) are in `planning/review/R5-sims/P3d/`:
- `c11_return_metrics.py`
- `c13_build_multiple.py`
- `c14_cohort_selection.py`
- `c17_cohort_wealth.py`
- `c18_d5_exact_voi.py`
- `c19_seller_selection.py`

`planning/review/R1-stats-integration-sims/*.py` and `R2-stats-integration-sims/*.py` were re-run after the edits, and all seven exit 0. No number they check was moved.

| Item | Verdict | What changed (§, lines) | Reason |
|---|---|---|---|
| C-10 ARO timing vs. estimability (primary) | agree | §25.4 row 4 (L147). §25.4.4 rewritten (L220–278): GI 24 FACT, FIN 47 FACT, then a seven-field record (`legal_obligation`, `scope`, `timing_method`, `fair_value_estimable`, `measurement`, `recognition`, `disclosure`) and five rules. §25.9 adds the `AroRecognition` policy kind and renames `AroLayer` to `AroObligation` (L599, L601). G-FA-7 (L632). KA-FA-07 (L701). §25.15 M4 (L721). OPEN-FA-8 (L728–731). §26.3 `abn_` reads the ARO record (L819). §27.7 has three abandonment cases (L1366–1375). §27.9 covers an acquired ARO (L1484–1486). | FIN 47 ¶3 makes the obligation unconditional despite uncertain timing. ¶¶4–5 make a range of dates with probabilities estimable, and footnote 9 says economic life alone does not fix the date. So the old wording, under which an ARO was `Indeterminate` until abandonment, was wrong. GI 24 has no estimability clause, so whether the FERC book follows FIN 47 is an open question (OPEN-FA-8, with a policy default). Long-lived transmission reaching `NotEstimable` is kept as [HYP], judged per obligation. All seven validation cases are in KA-FA-07. |
| C-11 return-metric name and denominator (primary) | agree | §25.7: the "Return on rate base" row is replaced by `ReturnOnRateBase` and `EarnedEquityReturn` (L498–499), and a definition paragraph is added with the same-basis rule and an example (L503–515). G-FA-8 (L633). KA-FA-08 (L702). §25.15 M1 (L714–716). §27.8 uses the new id (L1448). | `c11_return_metrics.py`: 10/100 = 10% and (10 − 2.5)/50 = 15%. The old row was the equity construction under a total-capital name. G-FA-8 and KA-FA-08's ID-swap mutation stop a mixed-basis figure before it reaches §19.7.2's `x_excess` or a capital comparison. |
| C-13 realized build multiple (primary) | agree | §27.1 doctrine 3 points to the §27.6 estimand (L1139–1141). §27.6 replaces (C·M)/(E·s) with the `RealizedBuildMultiple` record: reconciliation, causal attribution, an s_real/s_sanction contribution-margin sensitivity and a sourced bridge, with an example (L1321–1334). KILL-OSN-MULT now fires on the ratio of in-scope totals for a pre-registered completed brownfield cohort above 8×. Mean, median and quantiles are diagnostics, cancelled projects are reported separately with the all-in multiple, and Form 2 is a screen only (L1340–1352). G-CAPX-6 (L1543). KA-CAPX-04 (L1593). §27.12 marks Form 2 as a screen (L1578). | `c13_build_multiple.py` confirms the defect: 400/80 = 5×, but the old formula with an unchanged s = 0.8 gives 6.25×, because the subscription is applied twice. At s_real = 0.6 with fixed costs of 20: 7.27× (proportional cut 6.67×, old formula 8.33×). Portfolio [5, 25, 5]×: mean of ratios 11.67×, ratio of totals 6.25×, all-in with 50 cancelled 7.03×. The ratio of totals matches the reported backlog multiple the kill tests. A pipeline-level revenue proxy is not causal, so such projects are `undecidable`. |
| C-14 denominator-defined regime cohort (primary) | agree | §27.5: GATE-OSN-REGIME is rewritten as an inception cohort. The denominator is registered before outcomes are read; the cohort covers every outcome, with delayed entry and censoring; the pass rule needs inclusion-rule sensitivity and a time-split forecast; the seven cases become a challenge suite, with a scenario-generator label as fallback (L1287–1304). Mathematics: cumulative incidence beside cause-specific rates (L1280–1285). §27.6 REFCLASS-GREEN-01 evidence (L1314). §27.10 `RefClass` gets the registered denominator (L1520). KA-CAPX-07 (L1596). §27.13 M1 registers the denominator (L1598–1599). OPEN-CAPX-10 (L1666–1668). §27.12 source note (L1579). | `c14_cohort_selection.py`: on a synthetic cohort, the full-cohort MLE is 0.0676/yr against an exposure-weighted true 0.0655, with 2.4% censored. A disputed-only book fits 0.370/yr and a completed-only book 0.000/yr. So selecting on controversy or on outcome biases the hazard, and a wide interval does not repair it. I doubt a complete no-key cohort can be assembled, so OPEN-CAPX-10 records that, with the review's own fallback label as its default. |
| C-17 fixed shareholder cohort (primary) | agree | §27.8: the JV/buyback row becomes fixed-cohort wealth (L1390). A new "Whose value" paragraph covers ΔW_cohort, its reconciliation, transfers between holders, per-unit metrics as outputs only, and cash and JV rules, with an example (L1392–1408). The objective becomes E[ΔW_cohort] (L1410). §27.10 `cpg_` gets the cohort and anchor (L1521). INV-CAPX-08 (L1537). G-CAPX-7 (L1545–1546). KA-CAPX-05 (L1594). | `c17_cohort_wealth.py`: a fair-value buyback leaves cohort wealth at 1,000. A buyback at 8 gives continuing holders +20 and exiting holders −20. A debt-financed buyback shows enterprise PV per unit of 11.11 unless the new debt is netted, which gives 10. A debt-financed distribution shows a spurious 12.0. A fair-value issue is neutral. ΔW_cohort refines D-40's owner and keeps the after-reset basis, so there is no binding conflict. |
| C-18 exact VOI statuses (primary) | agree | §26.5 accepts an "exact-enumeration certificate" in place of seeds (L856–857). It now has four separate statuses: `NumericalStatus` (`Exact` / `MonteCarlo{se, gap}`, with the sign at 2·SE plus rounding and optimization error), `ParameterRobustness`, `ModelAdequacy` and `Materiality` (L870–885). The worked example gets `Exact` and a binding-season fixture beside it (L911–914). INV-DEC-04 (L1027). G-DEC-6 (L1040). §26.12 verb output (L1051). KA-DEC-02 (L1083). | `c18_d5_exact_voi.py`: D.5 gross EVSI is 793/250 = 3.172 and net is 43/250 = +0.172 exactly, so the result is Positive. The old D.0 rule's assumed SE of 0.1 made it Indeterminate, which is the defect. Net EVSI = 24.68a − 22.04 crosses zero at a = 0.893031, and in the prior at q = 0.145233. Over P9's [0.88, 0.92], net runs from −0.3216 to +0.6656 (matching P9's D.5 text), so the result is NotRobust while staying Exact. D.3's EVSI of 50.85 is re-checked. |
| C-19 seller selection and conditional diligence (primary) | agree | §26.3 `acq_` row: acceptance model, competition regime, collectability, and diligence valued only while it can change the bid (L818). §27.9 "The acquisition policy": the policy tree, pricing on the accepting distribution, indemnity as a contingent claim, late diligence worth zero, D.5 a toy and not a default, and an example (L1472–1496). §27.10 `aqc_` (L1523). §27.12 gym sellers' private types (L1568). INV-CAPX-09 (L1538). KA-CAPX-06 (L1595). OPEN-CAPX-9 (L1664–1665). | `c19_seller_selection.py`: independent acceptance reproduces D.5 at 13.4. Adverse selection at the same 0.4 acceptance gives P(liability \| accepted) = 0.375 and EV −0.1, so walking away wins. If only liability-bearing sellers accept, EV is −14.1. Diligence after an irrevocable bid has EVSI 0. An escrow of 100 collectible with probability 0.5 gives 16.4, against 19.4 if full collection is assumed. Acceptance evidence is rarely public, so it is a registered scenario range by default. |
| C-20 independent Ratebase receipt (primary) | agree | §25.1 doctrine 6: GATE-RB-05 product receipt, whose closure holds no Ledger, shadow-executor, FA or gym bead, while platform acceptance stays cumulative (L42–47). §25.14 KA-FA-01/02/04 become "M0 optional; M1 required" (L695–698). §25.15 M0 sits outside both GATE-RB-05 and BD-107's closure, and M1 requires the three (L710–716). §26.8 adds packet release receipts with the same separation for later public packets (L967–973). §28.10 M0 (L1931–1933). | The review offered two options: restore the optional work to the M1 requirement, or make it mandatory for platform M0. FINAL D-30 ("By M1 … An early adapter is optional behind the D-12 firewall") supports the first, so I chose it. Neither option lets a shadow-book defect withhold a Ratebase release. The review's validation (fail shadow AFUDC, mutate an index source or ceiling) is passed to P7 and P8 for GATE-RB-05. |
| X-07 contract-design and acquisition lab (primary) | somewhat | New §27.14 (L1607–1656): capability and dimensions; a stage table with L0 at M4, L1 rate-form menu at M6, L2 acquisition at M6 and L3 term search in the post-M6 frontier lane; GATE-CAPX-03 (conservation, M6) and GATE-CAPX-04 (acquisition lab plus winner's curse, M6); KILL-CAPX-LAB with a retirement rule; conduct and surface. §27.13 milestones (L1598–1605). §27.15 OPEN-CAPX-8 to -10 (L1658–1668). | Applied as a planned, gated program (L5-06), with existing verbs and crates only. What differs: the review calls the lab an "unusually useful origination and diligence product". I narrowed that claim. Until OPEN-CAPX-8 supplies shipper-participation and outside-option evidence, the lab runs on synthetic populations labelled `ModelConditional` and makes no real-system claim. KILL-CAPX-LAB retires it to valuation-only if the menu changes no ranking or split beyond the flip margin. L3 is unscheduled until X-04's tier qualifies. |
| E-04 provisional vs. stale, §25.8 side (secondary; P2 primary) | agree | §25.8 "Provisional, adjustment and final closes" (L567–577) points to §7.3's axes and §9.5's vintages. | Task (1) completes on a current provisional claim rendered with its anchor, vintage, uncertainty, deadline and finality. Only the in-window delta posts later, and an expired verification still blocks. P2 owns the axes. |
| C-01 basis-linked negotiated rates, §27 side (secondary; P3b primary) | agree | §27.1 doctrine 6 (L1151–1157) cites AM-R5:C-01. §27.14 includes the basis-linked rate form where authority exists (L1612). | Owner-held optionality keeps D-42's scope. Interstate basis enters only through an authorized negotiated-rate formula, and a shipper's spread option stays shipper value. H-B3-7 is narrowed (Appendix B). D-42's bullet is binding, so P3b writes the fragment. |
| C-04 deliverability envelope, §27 side (secondary; P3b primary) | agree | §27.2 "Firm issuance" (L1191–1196). §27.3: a `Conditional` right becomes `Firm` only inside the cited envelope (L1204–1206). | Per-segment MDQ is a `SegmentEntitlementScreen`. Firm issuance cites a `DeliverabilityEnvelope` on M3-qualified physics, and an out-of-envelope combination is restricted or refused. |
| C-12 forecast uncontracted value, §27 side (secondary; P3b primary) | agree | §27.1 doctrine 4 (L1142–1148). §27.5 Mathematics (L1283–1284). §27.8 brownfield row (L1387). INV-CAPX-01 (L1530). FPLINE-REF-288's meaning (L1548–1550). | Contracted, conditional and forecast components stay separate. Only supported executed rights enter backlog or financing coverage, and the all-zero merchant case is a required stress. This is consistent with R1-stats line 155, which values uncontracted capacity under the same law in every arm. |
| C-16 owner filings as actions, §26–27 side (secondary; P3b primary) | agree | §26.3 `red_` note (L831–836). §27.5 rate-regime row and permit `Cancelled{cause}` (L1247–1248). "Controlled transitions" (L1269–1278). G-CAPX-8 (L1546–1547). | An owner's filing, withdrawal or deferral is an action with intervention markers, so a counterfactual does not resample unrelated shocks. `rhz_` covers only complaints and Commission actions, responses are conditional on the filed action (§19.7.2), and each event has one lineage. |
| C-22 endogenous market clearing, §27 side (secondary; P3b primary) | agree | §27.8 "Market feedback" (L1431–1443). §27.10 `cpg_` market-feedback scope (L1521). §27.14 L3 depends on the tier (L1630). | Alternatives share exogenous draws but not cleared prices. Before the tier qualifies, a candidate that moves congestion carries a `PriceTaker` scope limitation and a sensitivity, and `cat_` keeps scarcity, tariff and owner cash apart. P3b owns §15.6's impact test. |
| X-04 coupled market-and-physics program, §27 side (secondary; P3b primary) | agree | Same paragraph as C-22 (L1431–1443). §27.14 L3 and KILL-CAPX-LAB (L1630, L1641–1644). | P3d consumes `MarketClearing` only after §15.6 and §31.5 qualify it, and nothing in an M0–M2 closure depends on it. |

**Counts:** 15 agree, 1 somewhat (X-07), 0 disagree. No item had a demonstrated factual or mathematical error.

## Registry requests

**New ids defined in P3d (L5-05).** All of these were checked as free in REGISTRIES.md and every other Part on 2026-11-28.

| Kind | Ids |
|---|---|
| KA tests | KA-FA-07 (M4), KA-FA-08 (M1), KA-DEC-02 (M1), KA-CAPX-04, -05, -06, -07 (M4) |
| Gates | GATE-CAPX-03 and GATE-CAPX-04 (M6). GATE-RB-05 is cited at §52.3 and is defined by P7. |
| Kill | KILL-CAPX-LAB |
| Invariants | INV-CAPX-08, INV-CAPX-09 |
| Guards | G-FA-7, G-FA-8, G-CAPX-6, G-CAPX-7, G-CAPX-8 |
| OPENs, for §54.4 | OPEN-FA-8, OPEN-CAPX-8, OPEN-CAPX-9, OPEN-CAPX-10 |

**Record and type names:**
- `AroLayer` (`aro_`) is renamed `AroObligation` (`aro_`). The prefix is unchanged and already registered.
- `PolicyObject` gains the kind `AroRecognition`.
- New metric ids: `ReturnOnRateBase`, `EarnedEquityReturn`, `RealizedBuildMultiple`.
- New status enums: `NumericalStatus{Exact, MonteCarlo{se, gap}}`, `ParameterRobustness{Robust, NotRobust{crossing}}`, `ModelAdequacy`, `Materiality`.

**Refusal code meanings:**
- **FPLINE-REF-288 (`UncontractedEbitda`).** The meaning narrows to "uncontracted value presented as contracted backlog, in the contracted subtotal or as firm financing coverage" (C-12). An optional rename is `UncontractedAsContracted`.
- **FPLINE-REF-281.** Its meaning extends to "or an exact enumeration that carries an assumed Monte Carlo SE" (G-DEC-6).

**Optional refusal codes.** The new guards are written without codes so that the lint stays clean (REF-UNKNOWN). If the registrar wants codes, these numbers are free:

| Code | Name | Guard |
|---|---|---|
| FPLINE-REF-522 | `AroNotEstimableWithoutReason` | G-FA-7 |
| FPLINE-REF-523 | `MixedBasisReturnComparison` | G-FA-8 |
| FPLINE-REF-292 | `BuildMultipleUnreconciled` | G-CAPX-6 |
| FPLINE-REF-293 | `CohortlessOrUnmatchedFinancing` | G-CAPX-7 |
| FPLINE-REF-294 | `OwnerActionSampledAsHazard` | G-CAPX-8 |

**Beads.** BD-238, for the GATE-RB-05 receipt; P8 assigns it.

## Cross-Part notes

### P7 (gate register, §52; OPENs, §54.4)

**GATE-RB-05: the Ratebase product-release receipt (C-20).** Add a new row.
- **Closure.** Ratebase's source and provenance, ceiling, census, D-11 mutation, question and output gates: the KA-RB-01 replays, KA-RB-02, -03 and -04, and the D-11 mutation gate, reusing BD-236. It holds no Ledger, shadow-executor (BD-090), FA or gym bead.
- **Validation.** Fail shadow AFUDC (KA-FA-01) and check that GATE-RB-05 still passes while platform M0 stays open. Mutate an index source or ceiling formula and check that both GATE-RB-05 and the platform release fail.
- **Scope.** The receipt lists exactly the capabilities it qualifies.
- **Packets.** Apply the same separation to public packet receipts (§26.8).

**KA-FA-01/02/04.** Change When to "M0 optional; M1 required".

**KILL-OSN-MULT (C-13).** Replace "Realised multiples average ≤ 8×" with the following.
- The kill fires when the ratio of in-scope totals (Σ realized in-scope capital / Σ normalized in-scope EBITDA) on a pre-registered cohort of completed brownfield projects exceeds 8×.
- Mean of ratios, median and quantiles are diagnostics only.
- Cancelled projects are reported separately, with the all-in multiple.
- The Form 2 pp. 204/216 proxy is a screen only.
- A project without causal EBITDA attribution is `undecidable`.

**GATE-OSN-REGIME (C-14).** Replace the seven-case list with the inception-cohort rule.
- The denominator is published before fitting.
- Every outcome is included, with delayed entry and censoring.
- Inclusion-rule sensitivity and a time-split forecast are reported.
- The seven cases form a challenge suite.
- If only they exist, the fit is labelled a scenario generator (OPEN-CAPX-10).

**New rows.**

| Row | When |
|---|---|
| KA-FA-07 | M4 |
| KA-FA-08 | M1 |
| KA-DEC-02 | M1 |
| KA-CAPX-04 to -07 | M4 |
| GATE-CAPX-03, GATE-CAPX-04 | M6 |
| KILL-CAPX-LAB | — |
| OPEN-FA-8, OPEN-CAPX-8, -9, -10 | §54.4 text as in §25.16 and §27.15 |

**Frontier lane.** The post-M6 frontier lane must list X-07 L3 (term search with `MarketClearing`).

### P8 (beads and milestones, §55)

**§55.3 (M0).**
- Move the KA-FA-01/02/04 acceptance row to §55.4 (M1).
- Remove BD-090 (the shadow executor) from BD-107's dependency closure.
- Add BD-238 for GATE-RB-05, with BD-236 and the KA-RB beads as its closure. It must contain no Ledger, FA or gym bead.

**§55.4 (M1).**
- BD-090 stays the D-30 M1 deliverable, with KA-FA-01/02/04 required.
- The metric-engine bead carries KA-FA-08 and the two return-metric ids.
- The local VOI estimator bead carries KA-DEC-02 and the four statuses.
- The reference-class collection bead registers the GATE-OSN-REGIME denominator.

**BD-218 (M4 capital).** Add the following:
- the ARO obligation record and KA-FA-07;
- `RealizedBuildMultiple` and KA-CAPX-04;
- ΔW_cohort and KA-CAPX-05;
- the acquisition policy and KA-CAPX-06;
- the cohort estimator and KA-CAPX-07;
- X-07 L0.

**M6 beads.**
- X-07 L1, depending on BD-218 and on the C-01, C-04, C-05, C-09 and C-21 beads, with GATE-CAPX-03.
- X-07 L2, depending on BD-218, with GATE-CAPX-04.
- Neither may enter any M0–M2 closure.

**Frontier lane.** X-07 L3 depends on X-04's `MarketClearing` tier.

### P9 (Appendix D, edited by P9)

- **D.5.** P9 has already relabelled D.5, with NumericalStatus Positive, the [0.88, 0.92] NotRobust interval and the model-adequacy note on independent acceptance. KA-DEC-02 uses the same interval and numbers.
- **D.3.** D.3 should be labelled a pure-signal (non-binding) card; the binding-season fixture is KA-DEC-02.
- **C-19 cross-reference.** D.5 may cite §27.9's adverse-selection example (−0.1).
- **Appendix B.** H-B3-7's narrowing (C-01) is P3b's and P9's to apply.

### P3b

- **AM-R5:C-01.** Its Copies should list P3d §27.1 doctrine 6 and §27.14's rate-form dimension.
- **`x_excess` (§19.7.2).** It must consume only same-basis return metrics (G-FA-8, §25.7).
- **Owner filings (§19.7.2).** P3d §26.3 and §27.5 rely on §19.7.2's rules: owner filings are actions (C-16), and the ordered event rule applies.
- **C-12.** P3d doctrine 4 and INV-CAPX-01 follow §16.3.9 and INV-TRF-05.
- **C-04.** P3d §27.2 and §27.3 cite the `DeliverabilityEnvelope` and `SegmentEntitlementScreen` of §16.3.1–§16.3.2.
- **C-22 and X-04.** P3d §27.8 and §27.14 rely on §15.6's `PriceTaker` / `MarketClearing` impact test.

### P2, P4 and P1

- **P2.** §25.8 points to §7.3's claim-state axes and §9.5's vintages (E-04).
- **P4.** §31.5's `MarketClearing` gym tier gates X-07 L3 and lifts the §27.8 scope label.
- **P1.** If P1 keeps a program list, X-07's entry should point to §27.14.

## Amendment fragments written

None. `planning/review/R5-amend-P3d.md` records the binding-text check for each P3d-primary item, and none conflicts. The secondary placeholder **AM-R5:C-01** is cited in §27.1 doctrine 6. P3b writes it, because C-01 is P3b-primary and it supersedes PLAN_SPINE §D D-42 bullet 4.

## Lines before → after

The Part grew from 1,619 to 1,947 lines (+328, +20.3%). L5-10 lifts the +8% cap for this round.

`python3 planning/tools/plan_lint.py planning/draft/P3d_ledger_decisions_capital_filings.md` reports 0 errors and 144 warnings (387 NUM-UNLABELLED, 143 XREF-NOT-IN-SET). Every XREF warning is a cross-Part reference. The baseline was 0 errors and 115 warnings.

## Family disclosure (L5-09)

The R5 reviewer is a GPT-family model, and this integrator is Claude (Opus), so the review is cross-family. There is no departure from L5-09.
