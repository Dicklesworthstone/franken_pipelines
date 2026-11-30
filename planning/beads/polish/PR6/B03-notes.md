# PR6 B03 notes

Reviewed all 30 B03 beads: BD-058 to BD-082, BD-288 and BD-408 to BD-411. Compared the live work orders with the assembled plan, applicable §0.8 binding clauses, R6–R9 rulings, the six enrichment proposals and PR1–PR5 dispositions.

## 1. Beads changed (13)

- **BD-058.** Scoped the fixed-factor round-trip invariant to the registered gas comparison rows, with other dataset source quantities preserved.
- **BD-059.** Made the stale-slot regression change the classification using an explicit synthetic bound, and scoped the break-even output to a valid fixed-factor quarterly comparison.
- **BD-060.** Separated sealed comparator access from independent filing lineage, and aligned the stop, diagnosis and continue ownership with L9-07.
- **BD-062.** Pinned the Epping effective-date locator, derived the index year from that date and kept the filing's cited notice or not_stated.
- **BD-069.** Made forward collection start from the first approved day and tested it against a still-queued historical window.
- **BD-072.** Resolved the stale p.514 handoff, made the 2-nat conflict check use the specified match weight and named the applied BD-099 downstream edge.
- **BD-073.** Made undefined precision on a zero known denominator insufficient evidence, with a 100-labelled-link regression and the supported-decile rule intact.
- **BD-074.** Corrected the exact §57.3 cohort-probe quote and distinguished the shared RateBasis kind producer from the tariff ceiling consumer.
- **BD-076.** Made the median regression use an explicit ten-growth cohort with different full and trimmed medians, and aligned diagnosis and continue ownership with L9-07.
- **BD-079.** Resolved multiple notice versions by availability and authority at the candidate cut. Tested reinstatement replay and PCT threshold checks before display rounding.
- **BD-082.** Aligned the mutation witness dispatch with BD-310, including duplicate, missing and ineligible receipt cases, and kept BD-108 on the final continue review.
- **BD-408.** Named the existing BD-313 parser handoff and kept the R9 M1 parser-census disposition.
- **BD-411.** Separated exact published-token verification from the tolerant energy comparison, with a fault that a tolerance-only check would miss.

**Reviewed and retained (17).** BD-061, BD-063, BD-064, BD-065, BD-066, BD-067, BD-068, BD-070, BD-071, BD-075, BD-077, BD-078, BD-080, BD-081, BD-288, BD-409 and BD-410.

**PR5 applied dispositions.** BD-066 retains the §22.10 `ws-collapse-v1` comparison, its separate raw-exact diagnostic and the raw byte equality for KA-DATA-01. BD-073 retains OPEN-GYM-STAT-7's support report, report-only Wilson intervals and unsupported empty bins, with the existing ±0.05 rule on supported bins. BD-408 retains BD-103's registry check for the M1 parsers and reports its M1 smoke as evidence. The direct BD-099 → BD-072 edge and the derived-link input are present. No PR5 decline was reversed.

**Enrichment proposal disposition.** BD-288 owns the three identity pins, BD-072 takes BD-055's reported p.514 state sets, and BD-073 carries the frozen audit procedure. BD-068 owns the shared expiry queue and BD-069 now exercises the forward reserve alongside eligible backfill. BD-076 and BD-077 share the full-cohort median. BD-063 owns the recurring eight-system eTariff diff, and BD-062 owns the independent Epping comparator. BD-061, BD-065 and BD-078 retain published notice, pinned release and reconstruction responsibilities respectively.

## 2. Beads created

None. BD-888 through BD-899 are unused. The affected deliverables already had owners, including the recorded checks in BD-410 and BD-411. B03-created.jsonl is empty.

## 3. Edges added

None. The applied BD-099 → BD-072 edge and the BD-313 → BD-408 edge were verified in the live graph. Runtime dispatch in BD-310 consumes BD-082's eligible adverse record. BD-082's producer check and BD-310's integration check cover that handoff without making the stop dispatcher wait for mutation qualification.

## 4. Proposals for the lead

- **BD-107 crosswalk acceptance.** Its GATE-NET-XWALK-01 roster copies the same truncated §55.3 summary. Require BD-073's eligible PASS on the complete §52.3 predicate and depict precision and calibration together in the roster. See §6.1.
- **BD-107 later diagnosis.** Its “Delivery cut joins” paragraph assigns diagnosis to BD-108. Move that phrase to BD-310 under L9-07 and §55.3. Keep BD-108 on the final continue review.
- **BD-069 tracker title.** Replace “then forward polling” with wording that reflects the first-approved-day reserve alongside backfill. The body and its tests already specify this.
- **M0 witness identities.** At the acceptance registry boundary, name BD-410 and BD-411 as the recorded witnesses alongside the corresponding input producers when reconciling §52.3 and §55.3. They are already reachable in the platform and Ratebase closures. See §6.2.

## 5. Designs proposed in PR6

None. The new examples exercise existing gates and source rules. The BD-059 0.5% heat bound is synthetic test data. BD-073 adds an undefined-denominator case and leaves OPEN-GYM-STAT-7's statistical decisions with its named owners. The workbook's sealed formula still governs the KA-RB-01 trim.

## 6. Plan defects found

1. **Crosswalk acceptance summary (§55.3, compared with §§11.15, 48.3 and 52.3).** The BD-073 row says “Precision ≥ 0.98 at `known` on ≥ 100 audited links” and omits the binding ±0.05 calibration criterion on supported deciles. A 98/100 known precision result can coexist with a calibration miss in another supported bin. The detailed row and OPEN-GYM-STAT-7 govern, and the generated milestone view should show both predicates or point directly to the complete row.
2. **Recorded capture witness names (§§52.3, 55.3).** The §55.3 rows attribute KA-DATA-01 and KA-SUB-09 to BD-063 and KA-DATA-02 to BD-058, and the KA-SUB-09 row in §52.3 names BD-063. The live split from PR2 assigns the eligible candidate-cut witness to BD-410 and BD-411, respectively. Retain the same stage classes, cut and pass rules. The acceptance registry needs an explicit way to distinguish the two input producers from the two recorded witnesses. L6-06 leaves historical §57 import rows intact.
3. **EBB ordering (§47.8 and the historical BD-069 row of §57.3).** The latter says “then forward polling”; §47.8 reserves a forward budget “from the first approved day” and prioritizes short-lived vintages. Reading the job sequence as a dispatch barrier can lose a notice while history is still queued. BD-068's shared queue and the revised BD-069 body follow the first-day rule within approved scope.
4. **Carried verification items.** §50.3 and Appendix K.7 still give the GTN break-even as 38.57 GJ/10³m³. From the displayed 78.38%, the result is 38.5812707 GJ/10³m³, 2.07% above 37.80. §50.3 uses a lower bound, while K.7 treats 38.57 as the break-even and points to §50.2 instead of §50.3. BD-059 already reports the recomputation beside the plan value. The M1 GATE-SEC-01 runner stays unnamed under L9-06. The carried-forward census rule and BD-408's independently reported smoke are in place.

**Checks.** Recomputed the 4,197-day GTN count and request budgets (70 days at 60/day, 140 requests at a supported 30-day width and four days at 40/day), the 290-row cycle fixture, both CER conversion examples, the Viking heat margin and synthetic slot transition (80.2567% to 79.9582%), Fellegi–Sunter P(match) 0.2 and Jaccard 2/3, the Wilson 8/10 interval (0.490–0.943), the published two-decimal workpaper rounding, synthetic full and trimmed medians (0.035 and 0.030), type-7 156/155 and type-6 158/157 counts on distinct inputs, the July 2026 multiplier and B5 difference, the 72-value Epping multiplier window, the three PCT display ties, the signed COS residual and the staging percentages, the exact barrel conversion, and 808 required mutations with the macro-average diagnostic. Checked the remaining source-dependent answers against their registered fixtures. Actual workbook, PCT, annual volume and historical notice replays require the pinned raw inputs and candidate runners.

**Tracker evidence.** `beads_check.py` passed 30/30 both before and after the edits. The final export check saw 361 beads and 1,544 blocking or parent-child edges, with zero cyclic nodes. `br dep cycles` reported zero. The 13 saved bodies match live readback and export. Both plan ids and br ids were present for all 231 B03 dependency endpoints. All 30 describe named end-to-end scripts under the registered JSONL contract. Seven delivery closure sizes were 124, 236, 284, 301, 311, 313 and 318, and the separate Ratebase closure had 93 prerequisites. All eight respected their applicable §55.10/§57.6 exclusions. BD-408 was outside both M0 closures. WP-06 and WP-31 were outside the delivery closures. The robot suggest view returned no B03 suggestion.

**Process receipt.** The initial tool batch ran a read-only `git status --short --branch` before the brief's no-git instruction was read. All subsequent tracker work used `br` with the 60-second lock timeout and preserved statuses, labels, priorities and titles.

## 7. Verdict

`material`. The changes correct operative notice selection, hard-stop ownership, archive dispatch timing and verification cases that could otherwise accept stale or substituted evidence.
