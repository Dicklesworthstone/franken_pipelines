# PR7 B03 notes

Reviewed all 30 B03 work orders against the assembled round-10 plan, the applicable §0.8 binding clauses and the R6–R10 rulings. The four §0.8 binding-file digests match the plan.

## 1. Beads changed (7)

- **BD-059.** L10-04 assigns the candidate's BoundaryCoverage input and GATE-DATA-08 evidence to this producer. BD-087 binds them to the independently versioned slot and emits `GATE-SYS-01/M0/coverage` as class `pass`. The test swaps the GATE-DATA-08 witness independently of the slot receipt. Verified BDF10-12's annual GTN break-even of about 38.58 GJ/10³m³, 2.07% above 37.80. The minimum-quarter result remains separate.
- **BD-061.** Added the July 2025 notice and erratum as a concrete authority-selection test within the existing index-year case. The multiplier remains 1.019976 across both documents, so the test also checks the corrected prior-year base interval. [FERC notice, accession 20250516-3070](https://www.ferc.gov/sites/default/files/2025-06/2025%20Index%20Notice%20Published%20Final.PDF) · [FERC erratum, accession 20250523-3017](https://www.ferc.gov/sites/default/files/2025-06/Index%202025%20errata.PDF).
- **BD-072.** Applied BDF10-09 to the body and short criterion. Calibration applies to every supported decile, thin-decile intervals are report-only and empty deciles report unsupported.
- **BD-073.** Aligned the criterion and bin design with §54.3. Added a paired case in which known precision stays at 0.98 while the observed lower-decile gap changes from +0.10 to 0.00. The first case fails the recorded gate and the second passes both predicates.
- **BD-078.** Applied L10-03's `KA-RB-02/M0/multiplier`, class `pass`, over the 14 pinned versions at six decimals. The producer and acceptance tests bind the exact stage, source, log and candidate cut.
- **BD-079.** Applied L10-03's `KA-RB-02/M0/movement`, class `pass`, over the dated ceiling, spread and screen fixtures. The same-cut pair is required at composite evaluation. The Epping positive fixture identifies the operative July 2025 notice and the 2025-08-01 effective date, yielding 139.06¢ × 1.019976 = 141.83786256¢ before rounding to 141.84¢. [Epping rehearing order, ¶¶1 and 7](https://www.ferc.gov/sites/default/files/2025-12/IS25-634-001.pdf) · [FERC July 2025 erratum](https://www.ferc.gov/sites/default/files/2025-06/Index%202025%20errata.PDF).
- **BD-410.** Applied BDF10-10 by making the recorded KA-DATA-01 and KA-SUB-09 candidate handoff explicit. Added a negative replay where the tariff text and span hash agree but a substituted capture or later vintage invalidates the source binding.

Reviewed and retained **BD-058, BD-060, BD-062, BD-063, BD-064, BD-065, BD-066, BD-067, BD-068, BD-069, BD-070, BD-071, BD-074, BD-075, BD-076, BD-077, BD-080, BD-081, BD-082, BD-288, BD-408, BD-409 and BD-411**. All six R10 B03 actions agree with their cited plan rows. BD-063 and BD-058 supply the source material and BD-410 and BD-411 supply the recorded candidate witnesses. BD-066 retains both the §22.10 whitespace-normalized quotation check and the separate KA-DATA-01 exact-byte witness. The quoted §57.3 cohort-probe wording in BD-074 matches the plan.

**PR6 follow-through.** R10 resolved the crosswalk and capture-witness plan summaries. The PR6 lead's BD-069 title already reflects first-approved-day collection, and its body exercises that collection alongside queued backfill. BD-310 retains stop and later remediation decision recording, and BD-108 retains the final continue review. BD-408 retains the carry-forward parser census and reports its independent smoke as evidence under L9-06. The six enrichment proposals are represented by BD-288's three pins, BD-072/073's identity and audit contracts, BD-068/069's shared collector and forward reserve, BD-076/077's full-cohort median, BD-063/062's recurring capture and independent comparator, and BD-061/065/078's notice-specific reconstruction.

## 2. Beads created

None. BD-1008 through BD-1019 are unused. The existing producers own all the affected deliverables.

## 3. Edges added

None. BD-087 already depends on BD-059. BD-089 depends on BD-079 and reaches BD-078 through it. The BD-099 → BD-072 and BD-313 → BD-408 blocking edges are present. Both KA-RB-02 producers and both recorded capture witnesses are reachable in the platform and Ratebase release closures. BD-236 evaluates the receipt join at the candidate cut under its existing early-stop contract.

## 4. Proposals for the lead

Carry the two plan items below into the next plan review. The R10 actions for BD-087, BD-089, BD-097, BD-107, BD-236 and BD-240 remain with their assigned batches. No edge removal, split or priority change is proposed.

## 5. Designs proposed in PR7

None. The added cases exercise existing source-selection, calibration and candidate eligibility rules. The statistics and owner decisions retain their registered defaults.

## 6. Plan defects found

1. **Appendix K.7 Alliance energy display (§50.2, §38.11).** The example shows 161,764,050 GJ alongside its implied Dth. With the same displayed inputs and the exact registered factor, `0.8757 × 175,085,891 × 1.05505585262` gives 161,764,027.535 GJ, which rounds to 161,764,028 GJ. The displayed 161,764,050 GJ is consistent with a rounded 1.055056 factor. Label that historical approximation or recompute the affected display values with KA-SUB-03. BD-059 already calls the exact registry factor for product replay.
2. **Epping notice locator (§19.8.6, §52.3 KA-RB-02 and §55.3, carried from BDF9-14).** The movement oracle leaves the effective year and the operative notice implicit. Epping 2.16.0 took effect on 2025-08-01. RM93-11-000's 20250516-3070 notice as corrected by 20250523-3017 establishes the 1.019976 multiplier on the July 2024–June 2025 base ceiling. The erratum changes the base interval while preserving the numeric token. Add the locator and effective year to the owning fixture specification. Read the original notice and erratum for multiplier units. Paragraph 3 of the rehearing order appends a percent sign to the multiplier. [July 2025 erratum](https://www.ferc.gov/sites/default/files/2025-06/Index%202025%20errata.PDF) · [Epping rehearing order](https://www.ferc.gov/sites/default/files/2025-12/IS25-634-001.pdf).

**Arithmetic checked.** Recomputed the CER energy and token-substitution examples, GTN dates and request budgets, GTN and Viking heat examples, Alliance's Appendix K.7 unit arithmetic, the 100 Dth Q4 difference, the Fellegi–Sunter and Jaccard examples, Wilson 8/10 interval, paired decile case, signed COS residual and all three staging percentages. Checked both workpaper display roundings, the full and trimmed median example, both quantile conventions and counts, the July 2026 multiplier and B5 shortfall, the Epping multiplier window and actual ceiling, the PCT threshold rounding cases, Keystone's exact volume unit and product-month arithmetic, and the mutation counts and macro-average. Full workbook, historical multiplier, signed PCT and boundary-panel replays depend on their pinned row inputs and candidate runners.

**Verification.** `beads_check.py` reports 30/30 clean, with no failures. All seven saved descriptions match live `br` reads and the JSONL export. All 231 direct dependency endpoints have both plan and tracker IDs in their work orders, and all 30 work orders name a script and FMT-TESTLOG-1 JSONL. The export snapshot had 362 beads, 1,556 blocking or parent-child edges and zero cyclic nodes during concurrent PR7 work. `br dep cycles` reported zero. The delivery closures contain 124, 236, 285, 302, 312, 314 and 319 prerequisites respectively. The independent Ratebase release closure contains 93. All eight satisfy the applicable §§55.10 and 57.6 exclusions. The five requested BV robot views ran.

## 7. Verdict

`material`. The work orders gain the two registered M0 Ratebase witnesses and the named coverage handoff. The new regressions test same-value evidence substitutions and separate precision from calibration.
