# Round 1 dispositions: P3d (§25–§28: Ledger, Manifold, Openseason and Dealroom, Stamp)

Integrator: round-1 P3d. Inputs: `R1_bundle_P3d.md` (22 items), `R1_LEAD_DECISIONS.md`, `R1_ROUTING.md`,
`PLAN_SPINE.md` §D and `PLAN_SPINE_D_B7_FINAL.md` (D-11, D-12, D-24, D-28, D-30, D-38, D-39). Section numbers below are
the Part's own; line numbers are the Part file after integration.

Rule-text claims were checked against the eCFR versioner API (`/api/versioner/v1/full/2026-11-25/title-{18,49}.xml`),
fetched 2026-11-28: 18 CFR 154.207, 154.303, 154.312, 154.313, 157.14, 341.2, 342.3, 346.1, 346.2; 49 CFR 191.23,
191.25, 195.55, 195.56.

| Item | Verdict | What changed (§, lines) | Reason |
|---|---|---|---|
| R1-cc2-03 D-21 release rule stated once | agree (lead) | §26.9 (L855–860): the four bullets on interval G, conduct, release rule and budget plus the OPEN-GYM-STAT-1 bullet (34 lines) become one pointer to §33.5, §34.5, §33.6 and §30.5. | Lead accepted. Checked that P4 holds every rule the cut removed: the selected-null withholding rule is in §34.5 (P4:1005) and the truncation and omitted-call rule is in §30.5 (P4:240, 254). I did not repeat the item's "position-matched null is one candidate for n*" clause, because the §26.9 intro already says it. I folded in R1-cod3-27's point that `manifold null diff` shows only what the release receipt permits. |
| R1-cc2-04 RecoveryLink | agree (lead) | §26.3 `igp_` row (L709): the free-text recovery path becomes an `rcl_` RecoveryLink per spend line, listing its four fields and pointing to §19.7.3. | Lead accepted. This is D-39 item 7. PL15-1 is FERC's 2015 modernization cost-recovery policy, so the citation is right. The definition (§19.7.3, P3b), GATE-TRF-05 (§52.3, P7) and D.7 (P9) are other Parts' sides. See the routing gap under Cross-Part notes. |
| R1-cc2-08 OPEN subsections become pointers | agree (lead) | §25.16 (L620–622), §26.14 (L958–959), §27.14 (L1306) and §28.11 (L1556) are each one pointer now. OPEN-DEC-1's default moved into the §26.2 AltStats paragraph (L692–695), and OPEN-CAPX-4's default ("chains use the 2023 rule") into §27.5 (L1104). | Lead accepted. Every id is a row in P7 §54.4 (P7:973, 1091–1111). Before cutting, I moved the design that lived only in OPEN prose into the section bodies. Resolved OPEN-FA-1, FA-6 and DEC-3 were already in §25.6, §25.15 and §26.4. |
| R1-cc2-09 Stale notes | agree (lead) | None in P3d. | The only P3d match is a 4-column table separator. No hunk targets this Part. |
| R1-cc2-10 Filing register gains rate, certificate and tariff filings | somewhat (lead) | §28.2 gains three rows: the NGA §4 package, the §7(c)/§7(b) applications, and tariff and compliance filings (L1354–1356). A paragraph follows the Subpart W note (L1365–1371). §28.10 M4 adds the drafts (L1550). | Lead accepted. I **left out the [UNV] labels**, because I verified the rules myself: 154.303 test period; 154.312 statements and 154.313 minor-change schedules; 154.207 30–60 days' notice; 157.14 exhibits; 341.2(b) 30–60 days for oil; 342.3; Part 346 COS filings. I **left out "the index filing before 1 July"**, which is not a due date. Under 342.3(a) a carrier may change a rate "at any time" within the ceiling. The index year starts 1 July (342.3(c)), and FERC publishes the index before 1 June (342.3(d)(1)). I corrected the Sources column: `oss_`, `fid_` and `abn_` are Manifold records (§26.3), not Openseason or Dealroom. I added Part 346, which is needed for the `red_` "oil COS filing" alternative. |
| R1-cc2-12 One CompanyBrief definition | agree (lead) | §27.9 (L1200–1202): the brief paragraph is cut to what §27 owns. §28.7 now points to §44.3 instead of §27.9 (L1470). | Lead accepted. §44.3 (P5) is canonical. |
| R1-cc2-16 Interest rates in the scenario index | somewhat (lead) | §27.8 (L1176–1181): the interest-rate axis, with ROE_allowed (PL19-4 CAPM leg, §19.5), cost of service and refinancing cost. | Lead accepted. PL19-4 (2020; DCF and CAPM equally weighted for pipelines) is in P3b:1274. I **left out** the item's link to "D-24's rate sensitivity": D-24 (FINAL) fixes the owner-PV discount rate as preregistered, with three declared sensitivity rates, so a drawn rate must not change it, and the text now says so. From the item's failure note I added that ROE_allowed stays an interval until GATE-TRF-02 passes. Merged with R1-cod3-06. |
| R1-cod1-01 frankensim dependency | somewhat (lead) | None in P3d. | The P3d match is a blank `-` line. Per the lead, only the closure-inspection part is applied, in P5 §43.4. §26's fs-voi/fs-robust header already keeps them behind D-28 and D-12. |
| R1-cod2-07 Allocation closure and the OBA leg | agree | None in P3d. | Spurious match on a blank `-` line. P3a §14.6 and P3b §17.3.4 apply it. |
| R1-cod2-29 Tariff uses the single cash convention | agree | None in P3d. | Spurious match on a blank `-` line. It is P3b's §19.7.4, which R1-cc2-03 also rewrites, so P3b reconciles the two. |
| R1-cod3-03 Reconcile ambiguous FA commits | somewhat | §25.5.3: new fallback paragraph (L300–310) and new automaton line (L320). §25.5.4: INT-FA-PL-001 now "six pipeline rows" (L349), and new row FA-ACC-PL-19 (L359). INV-FA-04 (L521). | The finding holds. FA's vid binds book ‖ principal_scope ‖ key (§25.2 row 12), so equal bytes and keys do not make a fallback under another scope safe. Kill-before-commit also misses a reply lost after durable commit. **Left out:** the hunk's deletion of the fallback-path description, which I kept. **Changed:** I put the fault injections in their own row, FA-ACC-PL-19, rather than inside FA-ACC-PL-17, so that the differential test keeps its meaning as the check run at every FA pin bump (§25.6). |
| R1-cod3-06 Capital recovery actions share information | agree | §27.8 Optimization and KPI paragraphs (L1168–1189): nonanticipative stage decisions, the leaf solve labelled a relaxation, loss-CVaR in Rockafellar–Uryasev form with normalized weights, a certified gap with incumbent and bound, KPI sensitivity re-solves, relaxation duals labelled. Also the `cpg_` row (L1234), the `openseason program run` output (L1269–1270), KA-CAPX-02 extended to unequal weights and the sign (L1292), and KA-CAPX-03 (L1293). | The math is correct. Per-scenario recourse without nonanticipativity is a perfect-information value; the old CVaR line mixed value and loss signs; LP duals of a MILP are not shadow prices. TARGET labels kept. Merged with R1-cc2-16. |
| R1-cod3-08 Executable, delayed VOI | somewhat | §26.5 estimator paragraph (L750–761), the two checks (L767–774), the worked example (L783–790), GATE-DEC-02 (L945). | The bias claim holds: a maximum of noisy inner means inflates EVSI, and cross-fitting removes it. A binding season also creates commitments. I re-derived the example: EVSI $50.85M, accuracy flip 0.6246, prior flip 0.8824. **Left out** two cuts: (a) I kept `VoiStatus`, the 2·SE rule and the Gaussian closed-form note, which INV-DEC-04 and G-DEC-6 cite; (b) I kept the B3 examples, qualified, rather than replacing them. GATE-DEC-02 keeps its χ² acceptance test and adds the item's cases and fail conditions, plus a one-sided bound for cross-fitted policies. "Within preregistered error bounds" alone would have dropped the test. |
| R1-cod3-10 Independent filing reader | somewhat | §28.6 (L1452–1460), the `stamp xbrl run` output (L1518), GATE-FILE-01 (L1538), INV-FILE-04 (L1497). | The common-mode weakness is real: a defect shared by ingest and render survives a round trip. **Left out** the deletion of the "separate maps rejected" rationale, because one map remains and only the oracle becomes independent. "Offline FERC validation" is worded as "the applicable published FERC validation rules, run offline". |
| R1-cod3-11 RegCo filings without FA | agree | KA-FA-05 (L599), the §28.9 compliance sentence (L1525–1527), GATE-FILE-02 (L1539). | Under D-12, no M0–M2 acceptance may depend on FA, but the old GATE-FILE-02 (M2) required a "certified" trial balance, which only exists from M3. Tying a draft to the candidate's own trial balance also shares its errors. I kept "not a fine" (D-23) and named which close applies at each milestone. |
| R1-cod3-14 Narrow money adapter, full workload | agree | §25.5.2 (L280–289), §25.6 overflow (L396–401), §25.6 Time (L405–409), INV-FA-09 (L526). A consistency edit in §25.4.6 (L252–253): FA open-item lineage applies only once that intent is a qualified posting class. | D-30 (FINAL) says "Use FA only for supported money `PostEntry` classes … publish refusal or mapping status". The old shadow re-implemented eight FA intents. The 20-entry book-month budget ignored layers, books and correction children counted against the per-episode cap. |
| R1-cod3-21 Parallel approvals | agree | §27.2: the FID row is split from construction (L1019–1020). §27.5 parallel-permits paragraph (L1091–1097). | FID (sanction) and authorization to commence work are distinct, and stays and conditions block per work package. Hazards stay apart from LegalFacts (D-07). |
| R1-cod3-23 Safety-related condition reports | agree | §28.2: new row after F 7100.4-1 (L1350). | Verified: 191.25(a) and 195.56(a) set 5 working days after determination and no later than 10 working days after discovery; 191.25(b) sets 5 calendar days for a gas-transmission MAOP exceedance; 191.23(b) and 195.55(b) are the exceptions. The §23.9 workflow is P3c's. |
| R1-cod3-26 Contract-grain LMDI | agree | §25.7 (L453–462) with the mix-shift counterexample; KA-FA-04 (L598). | Checked: (2,1)→(1,2) at rates 1 and 2 gives 4→5, a per-contract volume effect of −1 + 2 = +1 and a rate effect of 0. Aggregate LMDI calls it a rate effect. The single-contract example (+14.229 / −14.959 / −0.730) re-derived exactly. I kept the non-positive-factor fallback. |
| R1-cod3-27 Release and Page 700 consolidation | somewhat | §26.9 is merged under R1-cc2-03's lead-bound text. §28.4 Page 700 (L1411–1415) is cut to a pointer to D-11 and §19.8. | Checked that P3b §19.8 holds KA-RB-05, KA-RB-05/official, GATE-TRF-01 [GATE-TRF-COS] and the PUDL probe (P3b:1602–1607). **Left out:** I kept the one-line Order 783 COS identity [FACT V-P], because Stamp's renderer computes it. |
| R1-cod3-28 Canadian project conditions | agree | §27.9 diligence twin (L1205–1207). | Design only on this side. The CER source row and its FACT belong to P6 §46.11. |
| R1-cod3-31 Flips against all alternatives | agree | §26.6 (L794–802). | Checked: A=10, B=9, C=8+3x flips A→C at x=2/3, and the old runner-up search finds nothing. Legal breakpoints are discontinuous. I kept the two-way grid and the units-and-direction rule. |

**Counts:** 15 agree, 7 somewhat, 0 disagree, 0 LEAD. Of these, 9 are lead-bound: 6 agree (lead) and 3 somewhat
(lead). No item re-opens a §D or FINAL decision. R1-cod3-14 and R1-cod3-11 bring the Part into line with D-30 and
D-12 as they now stand.

## Registry requests

- **Record prefix `rcl_`** (RecoveryLink, R1-cc2-04). P3b §19.7.3 holds the definition and P3d §26.3 cites it. It
  needs an S3 prefix row.
- **`fpline open list` flags** `--section <n>` and `--status open|resolved|alias` (R1-cc2-08; P5 §44.3). The four
  P3d pointers use `--section`.
- **FA-ACC-PL-19** (ambiguous-commit recovery) is a local row of INT-FA-PL-001 and not a registry id. I list it only
  so that P7's INT-FA-PL-001 copy, if any, counts six pipeline rows.
- The Part cites ids that other items allocate: WF-02, WF-05 and WF-09 (R1-cc2-01, P1 §5.3) and BET-13 (R1-cc2-07).
- No new refusal code, verb, gate or OPEN. The multi-book admission case reuses 516.

## Cross-Part notes

- **Routing gap, R1-cc2-04.** The §19.7.3 RecoveryLink definition (P3b) and the §52.3 GATE-TRF-05 row (P7) are
  insertions with only context lines, so `route_review.py` sent the item to P3d and P9 alone. Unless the lead hands
  those sides to P3b and P7, the `igp_` row's §19.7.3 pointer dangles. The row lists the four fields inline to soften
  that.
- **R1-cc2-03.** The remaining sites belong to P1 (§1.4, NS-01), P2 (§10.5), P3b (§19.7.4, also rewritten by
  R1-cod2-29), P8 (§55.5) and P9 (K.6).
- **Copies of changed gate rows that need the same update.** None of these Parts has the items in its bundle.
  - P7 §52.3: KA-FA-04 (P7:551), KA-FA-05 (552), GATE-DEC-02 (562), KA-CAPX-02 (568), KA-CAPX-03 (569), GATE-FILE-01
    (574) and GATE-FILE-02 (575). GATE-FILE-02 and KA-FA-05 should drop "trial balance" and become FA-independent.
  - P8: BD-144 (P8:292, 1236; "XBRL round trip") and BD-197 (P8:414, 1324; "ties to its trial balance").
  - R1-cc2-06's rendered tables would remove this class of drift.
- **R1-cc2-08.** P7 §54.4's OPEN-DEC-1 row gives the default "Explicit inputs". The binding default is D-24's
  provisional rate with the three-rate sign check (D-12), now stated in §26.2. P7 should align the row.
- **R1-cc2-12.** P5 §44.3 holds the canonical definition. P3a §11.12 and P3b §19.8.8 cut their copies.
- **R1-cc2-16.** It relies on P3b §19.5 (PL19-4) and GATE-TRF-02.
- **R1-cod3-23.** P3c §23.9 owns the condition workflow.
- **R1-cod3-28.** P6 §46.11 owns the CER source row and its FACT.
- **R1-cod3-10.** It changes what `stamp xbrl run` emits, so the matching P5 §44.3 verb row should say "local
  validation result or gym-only instance".

## Lines before → after

1,555 → 1,556 (+1, +0.06%; the limit is +8%).
- Cut: §26.9 −28, the four OPEN subsections −36, §28.4 −6 and §27.9 −6.
- Added: the §28.2 rows and paragraph +12, §26.5 +11, §27.8 +10, §26.6 +5, §27.5 +6 and smaller growth elsewhere.
- Nothing was deferred for size.

Lint: `python3 planning/tools/plan_lint.py planning/draft/P3d_ledger_decisions_capital_filings.md` reports 0 errors and
85 warnings. The warnings are 84 XREF-NOT-IN-SET for sections in other Parts plus the NUM-UNLABELLED heuristic, which
fell from 346 sentences to 335. The baseline was 0 errors and 72 warnings.
