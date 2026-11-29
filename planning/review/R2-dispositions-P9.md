# Round 2 dispositions: P9 (Appendices A–K)

Part file: `planning/draft/P9_appendices.md`. Bundle: `planning/review/R2_bundle_P9.md` (7 items: R2-cc1-02, -06,
-07; R2-cc2-14; R2-cod1-05, -20, -21). Line numbers are in the integrated file. Binding sources applied: the §0.8
order, L2-04 (no statistics-rule change in E.12–E.13 or K.5–K.6; none was needed), L2-05 (H.1–H.6 untouched) and
L2-06 (no P7 or P8 edit). Before each item, P9 was grepped for every other statement of the same rule; the copies
changed are listed per row.

Primary sources read on 2026-11-28, with a generic client:
- **PL15-1.** Federal Register full text of 80 FR 22366: issued 2015-04-16, published 2015-04-22, effective
  2015-10-01. The five standards are listed in its contents. "Generally be limited to one-time capital costs" is at
  22371–22372. "At risk between rate cases for … (O&M) costs" is at 22372. Footnote 40 reads: "the Commission may
  consider pipeline proposals to include certain limited non-capital maintenance costs".
- **AD22-7-000.** Federal Register API and full text. The NOI is 87 FR 10355, published 2022-02-24 and issued
  2022-02-17. The termination is 89 FR 99249 (document 2024-28960), terminated as of 2024-12-10.
- **eCFR 284.10(c)(5) and 342.4.** Versioner XML, edition 2026-11-24.
- **FINAL D-11** (lines 43, 49). Read for the KA-RB-01 replay and the Page 700 signed identity.

| Item | Verdict | What changed (§, lines) | Reason |
|---|---|---|---|
| R2-cc1-02 | agree | **J.5 PL15-1 (l.1591):** citation, the five standards, eligible costs generally one-time capital, and O&M at risk between rate cases, as proposed. I added footnote 40's qualification, the FR page cite, and §19.7.3 as a consumer. **Copies found by grep:** **J.1 284.10 (l.1488)** adds (c)(5)(iii), the bar on recovering costs not recovered under earlier rates, and the §19.7.3 consumer. **J.1 342.4 (l.1497)** "cost of service, market-based, settlement" → (a) only on a substantial-divergence showing with Part 346 data; (b) market-based, under the ceiling until lack of significant market power is shown; (c) agreed in writing by every current shipper. **D.7 CaptureAttribution (l.681–686)** "base rates, a PL15-1 tracker, or at risk" → each path with its clause, at risk by default; an expensed dig between rate cases is unrecovered unless an `rga_` defers it. P3b's §19.7.3 and P7's GATE-TRF-05 hunks belong to other Parts. | Verified against the primary texts listed above. The old J.5 row and D.7 told an agent that integrity spend is recovered by default, which is the inflation the item describes. The bundle's field-2 hunk cites 342.4(b) for settlement rates, but 342.4(b) is market-based only. P3b has already applied the corrected form (P3b l.1571–1576), and J.1 now matches it. |
| R2-cc1-06 | agree | **J.5 AD22-7-000 (l.1594):** adds "terminated 2024-12-10 (89 FR 99249)". I also corrected the date paired with 87 FR 10355 to its publication date, 2022-02-24 (issued 2022-02-17), so the row follows J.5's convention of FR publication dates (compare 587-AA, 809, 899). The other hunks are P3b's. | Verified by the FR API and the full text. This matches P3b §18.3.1 (l.1034–1036) as now integrated. |
| R2-cc1-07 | LEAD | Not applied. The only P9 hunk is Appendix H.2 (l.1160, "WF-01 to -09"), which L2-05 reserves. | I agree with it in part. The gap is real, and P1 now has WF-10 (P1 l.741). Whether daily and monthly work should be one card is a judgment. For H.7: "WF-01 to -10". |
| R2-cc2-14 | LEAD | Not applied (L2-05; H.2 l.1173–1174). | I agree with it fully. §23.9 checked the 191.3 property-damage reporting thresholds ($149,700 and $153,600); no civil-penalty amount was checked or modelled (D-23). This is listed for H.7. |
| R2-cod1-05 | LEAD | Not applied (L2-05; H.5 l.1246). The GATE-GATE-01 and OPEN-DLV-12 hunks are P7's (L2-06). | I agree with the H.5 caveat: `dag_check.py` tests only the written dependency column, and gate-stage producers are GATE-GATE-01's job. This is listed for H.7. |
| R2-cod1-20 | agree | **K.4 Feature A (l.1722–1729):** the scalar "class_final = max(Immediate, model) = Immediate; KILL-HOOP-1 fails … if any code path returns less" → the floor as an action. It keeps the response's stable action ID, scope, deadline, pressure restriction and discharge evidence (§22.9). Immediate is only the displayed projection, which would survive a lost restriction or notice, so KILL-HOOP-1 compares required and scheduled action IDs (§22.10). **K.4 discovery clock (l.1742–1745):** `OB-DISCOVERY180` binds to the attested assessment-completion event, with the tool-run date as default and a report-date or disputed date flagged (§22.9). D-24 keeps the open obligation and its original deadline past the horizon. **Copy found by grep:** A.2 "Regulatory floor" (l.63) restated as the per-scope action set, with class_final and due_final as display projections (§22.9, §22.10). | The text mirrors P3c §22.9 (l.806, l.866–872) and §22.10 (l.876–881, l.922–926). The worked numbers are unchanged. The D-24 sentence is a restatement, not a rule change, so L2-04 does not apply. A grep of P1, P4, P5, P7 and P8 finds no other scalar-max floor or tool-run-date statement. |
| R2-cod1-21 | somewhat | **E.11 COS_oil (l.903):** I kept the equation and added FINAL D-11's residual r = (lines 1–4 + 7c + 8, each signed as filed) − filed line 9, with the line names. The duplicated status (B3's 38/44 and 43/44, GATE-TRF-COS ≥95%) is now pointers to KA-RB-05 and KA-RB-05/official (§19.8.6) and to GATE-TRF-COS (§52.3). The staging probe's 141/176, 135/171 and 145/169 [HYP] stay. **K.3 replay (l.1693–1698):** compute c_i for every eligible CID. The median is over all eligible CIDs (the full cohort). The two means are over the retained set, the CIDs within the inclusive, linearly interpolated P10–P90. Subtract "each workbook's PPI-FG" (D-11 wording). **Not applied:** the item's E.11 replacement, which drops the formula from a formula index, and its pointer-only K.3, which drops the concrete pass rule (1×10⁻⁹ pp; −1.42 and −0.55). The §51.6 and §55.5/§55.9 hunks are P7's and P8's. | The sequencing defect is real: K.3 computed c_i only for retained rows, then asked for the full-cohort median. The item itself says to retain "Appendix E's formula index" and "the concrete demonstration", and its diffs contradict that. The probe counts appear nowhere else in the Parts, so deleting them would lose them (delete nothing). D-11 (FINAL l.43) reads: "Sum the signed filed amounts for lines 1–4, total return (7c …) and income tax allowance (8), and subtract filed line 9". A numpy check confirms that an inclusive linear P10–P90 trim of 196 and 195 tie-free values keeps 156 and 155, the oracle's retained counts. E.12–E.13 are untouched (L2-04). |

## Registry requests

None.

## Cross-Part notes

- **Lead, for H.7 (L2-05):**
  - **H.2, l.1173–1174.** "Reporting clocks and penalty amounts were checked" is factually wrong. Write: "Reporting
    clocks and the 191.3 property-damage reporting thresholds were checked against the eCFR and PHMSA's 2026 notice.
    No civil-penalty amount was checked; the plan models none (D-23)" (R2-cc2-14).
  - **H.2, l.1160.** "WF-01 to -09" is stale now that P1 has WF-10 (R2-cc1-07).
  - **H.5, l.1246.** Add R2-cod1-05's caveat: the graph check covers syntactic dependency edges only; gate-stage
    producers and eligible closure branches are GATE-GATE-01's, and the seven early omissions are OPEN-DLV-12's.
- **P7 (P7+P8 integrator, L2-06):**
  - **R2-cod1-05.** Its GATE-GATE-01 and OPEN-DLV-12 hunks are for P7.
  - **R2-cod1-21.** Its §51.6 hunk is for P7. It replaces the D-11 mutation restatement with a pointer, and E.11
    and K.3 now point to §52.3 and §19.8.6 for status.
  - **R2-cc1-02.** GATE-TRF-05 is already applied (P7 l.525).
  - **R2-cod1-20.** No §51.9 scalar-floor text remains in P7.
- **P8:** R2-cod1-21's §55.5 and §55.9 hunks.
- **P3b:** cc1-02 and cc1-06 are applied there and match J.1 and J.5. §19.8.6 now carries the KA-RB-05 status that
  E.11 points to; keep B3's 38/44 and 43/44 there.

## Lines before → after

1860 → 1869 (+9, +0.5%; cap +8% ≈ +148). Lint (`python3 planning/tools/plan_lint.py planning/draft/P9_appendices.md`):
0 errors; 1,000 warnings (992 `XREF-NOT-IN-SET`, 7 pre-existing `FPIPE` in Appendix I, 1 `NUM-UNLABELLED`
heuristic entry), against 988 before.
