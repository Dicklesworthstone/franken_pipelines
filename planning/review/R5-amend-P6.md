# Round 5 amendment fragments: P6 (§46–§50)

Integrator: G09 (round-5 P6). Under L5-02 a fragment is written only where a P6-primary item cannot be applied
without contradicting binding text. Binding text means `planning/PLAN_SPINE_D_B7_FINAL.md`,
`planning/PLAN_SPINE_D_R1_STATS.md`, `planning/PLAN_SPINE_D_R2_STATS.md`, an ADR or lead ruling, and
`planning/PLAN_SPINE.md` §D (§0.8).

**No P6 fragment is written.** None of the five P6-primary items conflicts with binding text. On 2026-11-28 I grepped
the three spine files and `planning/PLAN_SPINE.md` for `284.12`, `three years`, `three-year`, `Uri`, `Elliott`,
`copula`, `Kendall`, `Kaplan`, `renewal hazard`, `HHI`, `county mile`, `NPMS county`, `validation pack`,
`operator-hosted`, `EIA-191`, `p.220` and `GATE-STOR`. The only hits were FINAL lines 105 and 117 (three holdout and
headroom years), FINAL line 297 and R1-stats line 666 (GEN-02 "fixed policies"), R2-stats line 606 (headroom τ named
apart from integrity Kendall τ) and PLAN_SPINE line 193 (the §49 title). None of them governs these items.

| Item | Binding clause checked | Result |
|---|---|---|
| P-20 route reconstruction | PLAN_SPINE §D D-17, line 434 (linear-referenced routes; split, reorder and re-station metamorphic tests leave quantities of interest unchanged within 10⁻⁹). FINAL does not supersede D-17 | No conflict. Restationing leaves county lengths unchanged, as D-17 requires, and the fit changes only `ReconstructedGeometry` (P3a §11.3). GATE-NET-RECON-01's ±0.5 mi bound is a Part-level [TARGET] (P3a §11.15). |
| P-21 archive retention | FINAL D-12 and D-13 (`OPEN-EBB-HARVEST`: no collection, probes included, until the owner decides). The R1 ruling in `planning/draft/ASSEMBLY_NOTES.md` lines 76–78 ("buying a three-year archive is an owner OPEN") | No conflict. D-13 does not mention 284.12, and the R1 ruling stays: a purchase is still OPEN-DATA-10. The edit corrects only the unsupported inference that nothing older than three years can be bought. The rule text was re-read from the eCFR versioner XML for 2026-11-25. |
| P-22 copula | No binding clause on copulas, Kendall τ or synthesis dependence. D-33 GEN-01 fixes Part F and accident-pressure targets, not the copula | No conflict. |
| C-15 right histories | No binding clause on renewal estimation or concentration. FINAL D-38, line 302 ("contract expiries and ROFR … Model and score on the position-event calendar") is kept | No conflict. The `RightSpellPanel` feeds that calendar (P3b §16.4). |
| X-05 operator-hosted packs | FINAL D-12 M5 ("Any signed operator-data lane is partner-conditional, waits for `OPEN-OPERATOR-SHADOW` and is subject to D-01–D-04, D-33 and D-35. Under the default, no lane starts."). D-35 (one-way lane, no inbound path to OT, no credentials) | No conflict. §50.11 qualifies packs on synthetic data at M4. A real-data run is M5 at the earliest, under `cond:OPEN-OPERATOR-SHADOW`, after GATE-OT-01 and a signed partner. It uses the one-way file drop (INV-OT-01 to -03). M0–M2 are unchanged. |

**Placeholders P6 cites but does not write.**
- **AM-R5:E-06** (P4-primary). §49.8 cites it beside D-10 and D-14 for the split between `PredictionQualification`
  and `InterventionQualification`. P6's frozen p.508–509 panel and five-null battery are unchanged. Its `Copies` list
  should name P6 §49.8 (the paragraph "What the panel can qualify") and §50.5 (the Viking station-fuel row).
- **AM-R5:P-18** (P3c-primary, in `R5-amend-P3c.md`). §49.6 cites it for D-33 item 3's two-combination
  requirement. Its `Copies` list should name P6 §49.6 ("Policy-dependent summaries") and §50.5 (the
  integrity-marginals row).

The other secondary items need no placeholder. P-02 (P3a) amends no binding text that P6 restates. Neither does
P-19 (P3b): GATE-STOR-01 is a Part-level gate (P3b §20.5, P7 §52), not binding text. C-21 is P3b §19.6.1's registry.
