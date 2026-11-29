# Polish PR1 · B03 notes (BD-058..BD-082)

Bodies written to `planning/beads/polish/PR1/B03/<plan-id>.md`. Every batch bead got a new description, its acceptance-criteria field was regenerated from the body's "Acceptance criteria [TARGET]" section, and some beads got a new notes line. All additions are marked "added at polish PR1". Nothing was removed: every earlier feature, check, fixture, constraint, OPEN and kill line is kept word for word. Each bead now names its e2e script under `tests/e2e/`, with ordered steps and fault steps, alongside the shared BD-042 logging paragraph. The checker reports no failures for the 25 batch beads, BD-288 or BD-118 (27 checked; `failures_by_check: {}`).

## 1. Beads changed

- **BD-058**
  - Inlined the CER facts from §46.11:
    - Emerson I is constant on 7,556 of 7,578 rows;
    - Foothills is fixed at 37.80, except about 150 Monchy days in 2020;
    - the publication lag is 7–8 weeks.
  - Inlined AM-45's 58–148-day target age [HYP] and the Keystone key-point identity.
  - Added §47.9's week-1 raw archive of every other `cer.opendata` file and of the changed `eia.bulk` ZIPs (new AC 4). CER overwrites its files in place, so a file missed in week 1 is lost.
  - Added politeness, the BD-014 `ExactQty` and heat-basis-as-Claim rule, source-key examples, and the AM-45 `last_available(anchor)` as-of hook (AC 5).
  - New tests: Emerson zero-volume rows, Monchy exceptions, as-of anchor replay, and refusals 247, 246, 241, 341 and 345.
  - Edge added to BD-014.
- **BD-059**
  - κ now comes from the units registry: KA-SUB-03's exact 1.05505585262 GJ, not the 1.055056 literal.
  - Inlined the three-state machine.
  - Added a break-even heat-factor diagnostic: Viking 37.193 GJ/10³m³; GTN about 38.57 GJ/10³m³, report-only.
  - Liquids are excluded from BC.
  - AC 4 adds detailed logging and a check of the §50.3 annual shares.
  - New tests and the e2e script; refusals 254, 245 and 208.
  - Edge added to BD-042.
- **BD-060**
  - Fixed the downstream wording: BD-062 and BD-064 *reuse* the capture pattern; they are not supplied by it.
  - Added the source-selection rule: exact file names and byte sizes, 1,108,256 and 3,434,276.
  - Added the FMT-ORACLE-1 manifest schema.
  - New tests: cohort counts derived from the sets, a byte-size mismatch, and a non-public designation (343).
- **BD-061**
  - Added the RegimeChain and appeals background.
  - Added the `NoticeBasis` handoff row and its July 2026 values (AC 4).
  - Added a source-selection rule that enumerates every candidate document.
  - New tests: the July 2026 basis, and "unstated is never inferred".
- **BD-062**
  - Made explicit that this fixture is the comparator. It is captured without the production eTariff parser, while the production path reads BD-063 (§51.3).
  - Added the source-selection rule, the Item 310 duplicate-row test and the e2e script.
- **BD-063**
  - Weekly diff now covers all eight §47.9 `ferc.etariff` hosts, Epping included (AC 2).
  - The PHMSA M0 OPID list and NPMS county mileage moved to the new BD-288. BD-063 keeps annual-report staging (AC 4).
  - Part set: the derived `reg.ecfr` set is labelled [HYP], with the count at the draft. The test derives it from the registry and never from a literal list.
  - Watch boundary: FR NPRMs and OB-REGWATCH are BD-165's M1 scope.
  - Added politeness and the §47.10 authority-watch note.
  - Downstream now names BD-079 and BD-081.
- **BD-064**
  - Added the source-selection rule, with the 12 CID-years listed and the unresolved-row rule.
  - Added the e2e script.
- **BD-065**
  - Pins both candidate PPI-FG series (unadjusted and seasonally adjusted) per required year, with vintages (AC 4). BD-078 binds each notice's named series.
  - Added a report-only check of the 12-month mean against the notice's annual figure.
  - Added a negative test for adjusted-series substitution.
  - Recorded the plan defect on the "NSA explains the miss" note.
- **BD-066**
  - Whitespace canonicalization is now a registered, logged rule [DESIGN]. KA-DATA-01 stays byte for byte.
  - AC 1 adds detailed logging per quote.
  - Edge added to BD-042.
- **BD-067**
  - Fixed "BD-070 … undefined".
  - Added the owner's decision packet [DESIGN] (AC 4). It lists, per pipeline × dataset × action, the budget, terms, enabled gates, default and daily cost of waiting.
  - The GTN figures are 4,197 requests, 70 days and 140 at w = 30.
  - OPEN-DATA-8, -9 and -10 stay separate decisions.
- **BD-068**
  - The shared collector orders work by earliest proven expiry, with the §47.8 Alliance/Viking-then-GTN tie-break. It reserves forward budget from day one and raw-archives every approved pipeline's expiring datasets before their parsers exist [DESIGN; enrichment proposal 3].
  - Reconciled the request model: 244 requests against §47.8's 4,197 or 140.
  - New tests: the queue order and the reserve.
- **BD-069**
  - Fixed "BD-071 … undefined".
  - Defined its relation to the BD-068 collector.
  - The OPEN-SYS-GAS-2-FALLBACK month counter is now computed from receipts.
  - Trellis `automated_access = unknown` means no plan is issued, and the gap is logged as `refused` (340).
  - New tests and the e2e script.
- **BD-070**: noted that the depth check uses BD-068's collector and budget once it exists; added the e2e script.
- **BD-071**: bounded the monitor's scope (NBPL only if forward NBPL collection is later approved); added the e2e script.
- **BD-072**
  - Inputs now come from BD-288; edge added.
  - Added the crate placement (layer V, about 9 kLOC, CELL-FIL).
  - Missing comparisons are omitted from w(γ) and shown as `unavailable`, never imputed [DESIGN]. This covers the p.514 gap.
  - Added the Q-DATA-06 golden envelope (AC 4).
  - New known answers: the FS P = 0.2 case and Jaccard 2/3.
  - New state-rule tests and the e2e script.
- **BD-073**: added a stratified, seeded, independent-labeller audit design, with frozen bins, per-bin support and a Wilson diagnostic [DESIGN; enrichment proposal 2]. The pass rule is unchanged. Measured conflict rates are published for the §48.9 gym hook (AC 4).
- **BD-074**
  - Added cohort declaration before residuals.
  - BD-075's rerun informs BD-118's M1 cohort.
  - A blank counts as zero only under a cited rule (AC 4).
  - Added the output record contract.
  - AC 1 adds detailed logging.
  - New tests: signed components, the blank rule, and the 7c diagnostic not counting as identity; refusals 221, 208 and 270.
  - Edge added to BD-042.
- **BD-075**
  - The handoff of counts, keys and exclusions to BD-118 is an input, not an oracle (AC 4).
  - Added an F71 comparison golden with percentages.
  - Added the e2e script.
  - Downstream now names BD-118.
- **BD-076**
  - Added an explicit full-cohort median witness, with a band-median diagnostic and the condition under which the two differ [enrichment proposal 4].
  - Added a report-only PPI cell vs BLS cross-check [DESIGN].
  - B5 Q6's 199/159, −1.40 pp run and a band-median candidate are frozen failing regressions.
  - Added a quantile-interpolation unit test.
- **BD-077**
  - Uses one shared code path with BD-076.
  - Identity floors: a `conflicted` link refuses 248 and a below-floor link refuses 210, so the filer is `incomplete`.
  - Defined the per-filer record contract and added a test that a display-level match alone cannot pass.
- **BD-078**
  - Binds each `NoticeBasis` row (BD-061) to one pinned monthly set (BD-065). An unbound series is `incomplete`.
  - Each comparison cites its row (AC 2).
  - Negative tests: adjusted-series substitution, and B5's miss kept as a failed comparator.
- **BD-079**
  - The production movement path reads BD-063's eTariff diff, and BD-062 is the comparator (AC 4); edge added.
  - A half-way rounding tie is flagged [DESIGN].
  - Added a per-carrier rollover table.
  - New tests: 706 and 707.
- **BD-080**
  - Fixed the R-check failure: "KA-SUB-05" is now "registry row KA-SUB-02, -05".
  - The barrel constant comes from `fpline-units`.
  - Added the Haskett key-point name, coordinates, company and series start, and the alias rule for company renames.
  - Added a B7 ratio-band golden and the e2e script.
- **BD-081**
  - The known-basis fixture is built from Keystone eTariff clauses (BD-063) and the B5 Q4 magnitude.
  - The wording comes from BD-019's lint registry.
  - The `explained` display shows the ratio beside its citations.
  - Negative tests: 307, 346 and lint failures.
  - Edges added to BD-063 and BD-019.
- **BD-082**
  - Form 2 direct-control faults and RISK-17's planted fuel misstatement run on KA-RB-04's Page 520 census (BD-083); edge added.
  - Defined the per-trial record contract.
  - New unit test: the 80% macro-average with four classes at 40% still fails.
  - Added the aggregate-only diagnostic golden.

## 2. Beads created

- **BD-288** (`fpl-bd-288-5ao4`) · Crosswalk identity source pins (M0): the `phmsa.files` OPID list and NPMS county mileage, and a one-off `eia.files` EIA-176 (NGQS) company-identifier snapshot.
  - Type task, P0. Labels: lane-base, m0, plan-57, wp-10 and polish-pr1, copied from BD-072.
  - Depends on BD-050. BD-072 depends on it.
  - Serves BD-072 and BD-073 (enrichment proposal 1).
  - It is not a child of BD-063, so BD-063's many dependents do not wait on the manual PHMSA download.

## 3. Edges added (11)

| Child → parent | Reason |
|---|---|
| BD-288 → BD-050 | Harvest governor, receipts and the SourceCard registry |
| BD-072 → BD-288 | Identity inputs |
| BD-058 → BD-014 | `ExactQty` and heat basis as a Claim, which KA-DATA-02 uses |
| BD-059 → BD-042 | The GATE-DATA-08 record cites a §57.2 log |
| BD-066 → BD-042 | The GATE-REG-01 M0 record, with per-quote logging |
| BD-074 → BD-042 | The GATE-TRF-01 M0 reported record |
| BD-079 → BD-063 | §47.9: `ferc.etariff` feeds KA-RB-02 movements |
| BD-081 → BD-063 | Keystone tariff basis evidence |
| BD-081 → BD-019 | The wording lint run in AC 3 |
| BD-082 → BD-083 | Form 2 direct-control faults and RISK-17 fuel misstatement on the KA-RB-04 census |
| BD-118 → BD-075 | §57.3: BD-075 "informs GATE-TRF-01 cohort enumeration" (BD-118 owns the M1 attempt). BD-118's body already names BD-075. |

br refused none of them, and the graph still has no cycles.

## 4. Proposals for the lead

1. **Week-1 harvesters without a BD-042 edge.** BD-058, 060, 061, 063, 065 and 067 have no direct BD-042 edge. I did not add one, because it would hold week-1 collection behind the harness. Some of their acceptance rows imply recorded runs: KA-DATA-01, KA-DATA-02 and KA-SUB-09. Option: split those recorded runs into test beads that depend on BD-042, and leave the harvesters free to start.
2. **BD-055 should extract Form 2 p.514**, the state sets that BD-072's Jaccard comparison uses. Its list (pp.520, 508, 110, 114, 313, 518) omits p.514. Until then, BD-072 records `unavailable`.
3. **Weak edges.** BD-062 → BD-060 and BD-064 → BD-060 exist only for the capture pattern. Candidates for removal or for retyping as `related`. I did not remove them.
4. **Ruling needed on §47.9.** §47.9 starts `eia.files` at M1, yet GATE-NET-XWALK-01 is M0. Either move an EIA-176 slice to M0 in §47.9, or confirm BD-288's one-off snapshot as the M0 path.
5. **Checker false positive.** The R regex in `beads_check.py` misses the plan's own form "KA-SUB-02, -05": it reads a lone "KA-SUB-05" as unknown. Option: register KA-SUB-05 as an alias, or teach the checker the ", -nn" form.
6. **Possible split test beads.** If the lead prefers recorded gate runs as separate test beads, there are candidates for GATE-DATA-08 (BD-059) and GATE-TRF-01 M0 (BD-074), each depending on BD-042 and feeding BD-107. I did not create them, to stay inside the id budget and avoid cross-batch edits.

## 5. `[DESIGN, proposed at polish PR1]` items

- **BD-288.** One owner for the M0 identity source pins, with a one-off EIA-176 snapshot at M0.
- **BD-061.** The `NoticeBasis` row, with its fields and July 2026 values. Unstated fields stay `unstated`.
- **BD-065.** Pin both candidate PPI-FG series per required year, so binding happens downstream.
- **BD-066.** The registered, logged whitespace canonicalization for GATE-REG-01 spans.
- **BD-067.** The owner's per-scope decision packet, with budget, gates, default and daily cost of waiting.
- **BD-068.** The shared expiry-ordered collector with forward reserve, raw-archiving every approved pipeline's expiring datasets from day one. The BD-068 → BD-069 edge means "collector exists", not "GTN backfill done".
- **BD-072.** Missing comparisons are omitted from w(γ) and shown as `unavailable`, never imputed.
- **BD-073.** A stratified, seeded sample with an independent labeller, frozen bins, per-bin support and a Wilson diagnostic.
- **BD-076.** A report-only cross-check of workbook PPI cells against BD-065's BLS pins.
- **BD-079.** Half-way rounding ties flagged, with both candidates.

## 6. Plan defects

1. **§57.3 BD-063 row vs §47.9 (`ferc.etariff`, `phmsa.files`).**
   - The row lists seven eTariff systems, while the §47.9 register includes Epping (eight).
   - The row stages PHMSA "annual reports", which §47.9 (line 17095) places at M1. The register's M0 `phmsa.files` datasets (the OPID list and NPMS county mileage, for GATE-NET-XWALK-01) had no owning bead.
   - Fixed in the beads: BD-063 diffs all eight hosts, and BD-288 owns the M0 datasets.
2. **§47.9 `eia.files` at M1 vs the M0 gate.** GATE-NET-XWALK-01 is M0 (§11.15, §52.3) over links that include EIA-176, and BD-072's §57.3 row and WP-10 name EIA-176. No M0 source pins it.
3. **The BD-065 note and C-02 contradict §19.6 and §19.8.5.**
   - §57.3's BD-065 note (line 20512) says "B5 used the not-seasonally-adjusted series, which explains its 0.000068 miss".
   - §52.5 C-02 (line 18832) names "the seasonally adjusted final series, 342.3(d)(2)" as the oracle basis.
   - §19.6 (line 7384) says the July 2026 notice itself uses the unadjusted `WPUFD49207`. §19.8.5 (line 7721) says B5 used `WPUFD49207` too.
   - D-11's rule, to use the series each notice names, controls. The beads follow it.
4. **§57.3 BD-076 note (line 20538) vs D-11 and §19.8.5.** The note puts "the median, mean and barrel-mile-weighted mean over the inclusive 10th–90th band". D-11 and §19.8.5 take the median over the full eligible cohort. The bead follows B7 precedence.
5. **The "§47.8 request model" does not exist.** §56.4 (line 20252) and the §57.3 BD-068 row cite it as about 244 requests at 5,000 rows per request. §47.8 contains only the day and range model: 4,197 one-day requests, or ⌈4,197/w⌉, which is 140 at w = 30. The rows-per-request model is not in §47.8.
6. **§50.2 (line 17664) vs KA-SUB-03.** §50.2 uses 1.055056 GJ/Dth, while KA-SUB-03 (lines 14510 and 18715) registers 1.05505585262 GJ exactly. The relative difference is about 1.4×10⁻⁷, which is harmless at 0.1 pp but is a literal where the registry should rule (INV-COUP-05).
7. **§57.3 BD-075 note without an edge.** The note says BD-075 "informs GATE-TRF-01 cohort enumeration", but no GATE-TRF-01 bead depended on BD-075. Fixed by the BD-118 → BD-075 edge.
8. **KA-RB-02 movements without an edge.** §47.9 makes `ferc.etariff` the source of KA-RB-02 movements, but BD-079 had no edge to BD-063. Fixed by edge.

## 7. Verdict

**material.** The changes are:
- one new bead (BD-288), which fills an unowned M0 gate input;
- 11 edges;
- correctness fixes: the R-check id, two "undefined" downstream entries, the κ literal and the median-witness semantics;
- new contracts: `NoticeBasis`, the collector expiry queue, the identity floors in KA-RB-01R, and the production-versus-comparator split for KA-RB-02;
- named e2e scripts with ordered steps for all 25 beads.
