# Round 5 dispositions: P3b (§15–§20)

Integrator: G04. Part: `planning/draft/P3b_commercial_scheduling_tariff.md`.

**Family disclosure.** The reviewer is GPT-family and the integrator is Claude-family, so the review is
cross-family.

**Session state.** The coordinator's resume message said earlier edits were on disk. They were not. Before editing,
I checked four things:
- the Part was 2,233 lines and identical to `planning/draft/.assembly-pre-r5/`;
- no fragment file existed;
- no dispositions file existed;
- `R5-sims/P3b/` was empty.

All the work below was done in this session.

**Process notes.**
- Every Part change was made with Edit, with one exception: one batch of seven exact single-occurrence
  replacements in §18 was applied by an assert-guarded Python string replace, not the Edit tool. It covered
  INV-LIQ-03, INV-LIQ-05, the two `batch` verb rows, the §18.9 M1 row, the KA-LIQ-02 row and the new KA-LIQ-05
  row. The effect is the same as Edit, but it departs from the Edit-only instruction, so I disclose it.
- Nothing was deleted. `diff` against the pre-R5 copy shows 167 replaced lines. Each is a rewritten rule, a
  rewrapped line or a widened row; no paragraph was dropped.
- The preserve-list items are untouched:
  - §17.3.2 protected floors, bumping and curtailment;
  - §20.2's value paragraph, with its perfect-foresight bound and terminal settlement;
  - KA-SCHED-02's EPSQ cases (2,000; 2,500 → 4,500 → 7,300, re-verified in `c03_timebasis.py`);
  - CRN keyed to exogenous event identity, now cited in §15.3.5 as P4 §30.7 GYM-E13.
- Binding text was checked for every item (see `R5-amend-P3b.md`). Only C-01 conflicts, with PLAN_SPINE §D D-42
  bullet 4. D-09 was checked and does not conflict, because the minimum-bill bar stands.

**Verification.**
- **Sims.** Ten numpy-only scripts in `planning/review/R5-sims/P3b/` all run under `python3 -I`: `c02`, `c03`,
  `c04`, `c06`, `c07`, `c08`, `c09`, `c12`, `c22` and `p24`.
- **Regression.** The R1 and R2 stats-integration sims were rerun: `k5_rofr_post_u`, `k6_gym_campaign`,
  `s375_worked_campaign` and `probe_revisions`. All seven runs exit 0. No statistical text was changed.
- **Corrections while writing the sims.** Three of my own print lines were wrong and were fixed before any number
  entered the Part:
  - c07's closed-form check;
  - c22's overstatement formula, which printed −98.2% where 140/80 − 1 = 75.0%;
  - a c03 sentence.

**Primary sources** (all read 2026-11-28; tagged [V-R5] in the Part). Each download was kept in its own directory
and parsed with `python3 -I` or `pdftotext`.

| Source | URL |
|---|---|
| 114 FERC ¶61,042, PL02-6-001, issued 2006-01-19 (71 FR 4362–4364) | https://www.govinfo.gov/content/pkg/FR-2006-01-26/pdf/E6-941.pdf |
| Eastern Gas Transmission and Storage, CP25-528-000, 195 FERC ¶61,218 (n. 45–46) | https://www.ferc.gov/sites/default/files/2026-06/CP25-528-000.pdf |
| 18 CFR 284.7(e), official 2025 CFR | https://www.govinfo.gov/content/pkg/CFR-2025-title18-vol1/pdf/CFR-2025-title18-vol1-sec284-7.pdf |
| 18 CFR 284.7(e), eCFR edition 2026-11-24 | https://www.ecfr.gov/api/versioner/v1/full/2026-11-24/title-18.xml?part=284&section=284.7 |
| 11 U.S.C. 365(a), (b)(1), (e)(1), (f) | https://www.govinfo.gov/content/pkg/USCODE-2024-title11/html/USCODE-2024-title11-chap3-subchapIV-sec365.htm |
| EIA-191 instructions (OMB 1905-0175, exp. 07/31/2027) | https://www.eia.gov/survey/form/eia_191/instructions.pdf |
| EIA-191 instructions, reginfo copy (same disclosure text) | https://www.reginfo.gov/public/do/DownloadDocument?objectID=141988701 |
| FERC Form 2, p.220 | https://www.ferc.gov/sites/default/files/2021-04/form-2.pdf |
| EIA glossary, barrels per calendar day (paraphrased, not quoted) | https://www.eia.gov/tools/glossary/index.php?id=barrels_per_calendar_day |
| EIA, Basics of Underground Natural Gas Storage | https://www.eia.gov/naturalgas/storage/basics/ |
| Texas Eastern FT-1 with Consolidated Edison, Exhibit B | https://linkwc.enbridge.com/Regulatory/TETLP_2021_1101_NC_ConEd.pdf |
| Ruby Pipeline GT&C §10.3 (v5.0.0, eff. 2023-05-22) | https://pipeline.tallgrassenergylp.com/Content/RUBY/Archive/20240301105922_RUBY_tariff.pdf |
| Plains GP Holdings 2025 10-K, "Inventory, Linefill and Long-term Inventory" | https://www.sec.gov/Archives/edgar/data/1581990/000158199026000012/R16.htm |

Line numbers below are in the final Part (2,947 lines).

| Item | Verdict | What changed (§, lines) | Reason |
|---|---|---|---|
| C-01 basis-linked negotiated rates (primary) | agree | §15.3.1 heading and body, with the 1996 → 2003 → 2006 lineage, the rule and the narrowed [HYP] H-B3-7 (56–124); Q-MKT-05 (36); INV-MKT-02 (224); §16.3.5 (580–585); §16.3.6 negotiated bullet, now a pointer (595–598); §19.2 `nra_` formula AST, beneficiary split and `lpr_`, plus `cat_` with a state-dependent share (1736–1742); §19.3 owning statement (1785–1810); §19.6.1 C-01 chain (2055–2066); §19.7.3 Contract-fixed row and note (2149–2158); 704 row (2597); GATE-TRF-04 (2618); KA-TRF-03 (2631); §19.11 M4 (2689); header line 26; §20 header (2707–2712); §20.2 `mba_` gate (2770); INV-STOR-03 (2860). Fragment AM-R5:C-01 | Verified. 114 FERC ¶61,042 ¶7 decides "to again permit the use of gas commodity basis differentials in negotiated rate transactions without regard to the existence of a revenue cap". The 2026 order's n. 46 cites the 2006 orders as current. The c22 fixture shows a formula share moves value between columns without creating surplus: α = 0.5 moves $350k/d, and the total stays $1,450k/d. |
| C-02 conditional reservation-charge rule (primary) | agree | §16.3.8 owning statement, quoting 284.7(e) ("may impose", the Subpart C exception, "unless the Commission permits …", no variable cost, "Except as provided in this paragraph"), and the distinction between a reservation charge and a minimum bill (651–676); §19.3 θ_z branches (1750–1775); INV-CAP-05 (819); 729 row (854); KA-TRF-03 (2631) | Verified against the 2025 CFR and the 2026-11-24 eCFR. The old text read "must recover" as unconditional. c02: revenue at projected units is $150M at θ = 0 and at θ = 0.25. |
| C-03 TimeBasis (primary) | agree | §16.2 `cr_` entitlement on a `TimeBasis` (369); §16.3.1, with TimeBasis, conversion as an operation, Texas Eastern Exhibit B, interval partition, X_r(s, τ) and recall from an instant (382–447); §16.3.2 issue and recall rows (490, 494); §17.3.3 pointer (1118–1121); INV-CAP-01 (815); refusals 103 and 186 (827–837); KA-CAP-03 (920); §16.10 M1 (934) | c03 reproduces 958.333, 1,000 and 1,041.667; 434.783, 416.667 and 400; the recall split of 1,800 and 600; and the EPSQ regressions. Exhibit B also has a nine-hour constraint across the gas-day boundary, added. Read literally, its 1/24 average gives 25/24 SDQ on a 25-hour day, above MDQ, so the profile is `undecidable` without a cited interpretation. |
| C-04 SegmentEntitlementScreen and DeliverabilityEnvelope (primary) | agree | §16.2 `dve_` row and intro (364–374); §16.3.1 screen and firm issuance, with four separate quantities, refusals 201 and 203, and the M1–M2 corridor envelope (448–479); `issue` row (490); INV-CAP-04 and new INV-CAP-09 (818, 823); G-CAP-ENVELOPE (827); §16.7 gym row (890); KA-CAP-04; §16.10 M1 and M3 | c04: 100 + 100 passes the screen and fails a 150 station limit. Each branch alone is feasible. An eighth (12.5%, exact) of the screen-feasible square lies outside the envelope. |
| C-05 distinct credit events (primary) | somewhat agree | §15.3.4 credit row conditional on `MarketDraw` (168); §16.2 `crd_` history and `cr_` legal status (369, 373); §16.3.2 `credit_event` and `remarket` rows (499–500); §16.3.7, with a nine-state table, 11 U.S.C. 365 [FACT], liability staying with the releasing shipper, and remarketing rules (615–646); §16.4 row (784); INV-CAP-09; 222 (827–837); §16.7 (890); KA-CAP-05; OPEN-CAP-6 (950) | The states, 365 and the conditional hazard are applied as proposed. One difference: remarketing is allowed before `TerminationEffective` where a cited tariff suspension right covers the interval, and otherwise refuses 222. A blanket bar would forbid a tariff-authorized sale of suspended capacity. I have not verified that any tariff grants such a right, so the branch fires only on a citation. |
| C-06 signed cash-out (primary) | agree | §17.2 `imb_` (991); §17.3.5 `CashOutRule` AST, signed general form, Ruby §10.3 [FACT], negative-index execution, `ordering_inversion` diagnostic, zero-denominator refusal (1155–1199); §17.3.6 signed net gains (1225); 745 row (1280); KA-SCHED-05 (1363) | c06 matches Ruby's own example: 100 Dth short on 1,000 Dth = $210 at $2.00. At −$2.00 it is −$210, a −$10 penalty. The prose ordering fails in exactly the negative-index draws with quantity beyond tier 1 (5,917 of 20,000), and never at a non-negative price. |
| C-07 blend weights versus settlement quantities (primary) | agree | §18.2 `qbe_` (1438); §18.3.5, physical blend from extensive totals, settlement on the billing basis, 182 for kg × $/bbl, the three zero-sum cases (1567–1596); INV-LIQ-03 (1616); `qbank show` (1641); KA-LIQ-02 (1673) | c07: the mass-correct blend is 1.1111% S. Barrel settlement then nets +$111.11. A volume blend nets 0 but is 0.11 pp wrong. A mass blend with mass settlement nets 0. API of the blend is 25.57, not the mean of the APIs, 27.53. Linearity alone does not give zero-sum. |
| C-08 linefill title lots (primary) | agree | §18.2 `lfl_` lots (1435); §18.3.4, ownership as fact, Plains [FACT], six-field lots, custody creating no title, 102 (1528–1558); INV-LIQ-05 (1618); `linefill show` (1642); KA-LIQ-05 (1676); §18.9 M1 (1683); OPEN-LIQ-4 (1695) | Verified. Plains records "Linefill in assets we own" at historical cost, 15,112 thousand bbl at $898M ($59.42/bbl). So "never carrier inventory" was false as a universal. c08 gives 2,772.6 bbl/mile and 277,262 bbl on 100 miles of 23.25-inch ID. |
| C-09 vintaged make-up credits (primary) | agree | §16.2 `ded_`/`mvc_` rules and new `mkc_` (377–378); §16.3.8 lots, ledgers, `MakeupCreditOverdrawn`, scalar recursion kept as an illustration (682–715); §16.4 expiry row; INV-CAP-09; KA-CAP-06; §16.10 M4 | c09: the same 40-unit bank is worth $0 or $80 depending on vintage; the scalar bank says $80 for both. An unpaid invoice gives 0 under credit-on-payment against 40 for the scalar bank. KA-CAP-06 sits at M4 with the G&P module (FINAL D-39 item 8), not at M2. |
| C-12 forecast uncontracted value (primary) | agree | §16.3.9 three components, stress case, coverage rule, 288 narrowed (724–747); INV-CAP-08 (822); INV-TRF-05 (2579); KA-CAP-07; §16.10 M2 | c12: PV $78.374M contracted and $7.600M forecast. A zero rule discards 8.84% of expected value. Calling the tranche contracted overstates coverage by $7.600M. |
| C-16 owner filings as controlled actions (primary) | agree | §19.7.2 processes without owner filing; owner filing as a `red_` action with timing guards; baseline filing policy; intervention marker; ordered competing events; one `RC-` lineage; calibration censoring (2107–2134); §19.7.4 ΔR_t and baselines (2216–2231); GATE-TRF-02 calibration leg (2614); KA-TRF-04 (2642); §19.11 M2; OPEN-TRF-4 (precedence) | An action the arm controls cannot also be a hazard it suffers without double counting. Consistent with FINAL's reset clause, which conditions on pending filings. |
| C-21 LegalProposition (primary) | agree | §19.2 `lpr_` (1737); new §19.6.1: 12 fields, authority types, four rules (every legal refusal resolves to a proposition, source-change review with four outcomes, unknown withholds, renders generated), the C-01 chain, and a [TARGET] program with milestones and kill criterion (2021–2077); `proposition show` verb (2665); GATE-TRF-06 (2647); GATE-TRF-04 (2618); §19.11 M1/M2/M4; OPEN-TRF-4 (2695) | The stale 2003 bar is the motivating case. The M1 leg only adds rows and does not weaken any M0–M2 gate. The registry home is requested from the lead. |
| C-22 endogenous market clearing (primary) | agree | Q-MKT-06 (37); `MarketDraw` price mode (49); new §15.3.5: modes, the two-node fixture, the program and kill criterion (174–217); INV-MKT-01 (223); §15.6 physics and audit (257–261); GATE-MKT-03 (295); §15.9 M4, M6 and post-M6 rows (316–318); OPEN-MKT-3 (326) | c22: K 500 → 600 cuts scarcity rent from $1.40 to $0.80. Fixed-basis rent overstates the new capacity's rent by 75%, and incumbents lose $300k/d. A rival 100 leaves $20k/d. Nonbinding expansion leaves prices unchanged. `PriceTaker` stays the only mode qualified through M3. |
| P-19 storage gates by observable scope, §20 side (primary) | agree | §20.1 `stf_` ids and new `sab_` bridge (2728–2729); §20.4 data line by scope (2881–2898); §20.5 GATE-STOR-01 pointer and split into 01, 02 and 03, plus KA-STOR-03 (2902–2926); §20.5 milestones; OPEN-STOR-3 (2940) | Verified. EIA-191 Parts 1 and 4 working gas and total gas are protected; Part 3 and base gas are public. Form 2 p.220 is annual, company-level and in Dth by account, for the respondent's own gas. So the old gate needed data neither source publishes. |
| P-24 storage and processing fidelity ladder (primary) | agree | §20.1 base-gas composition apart from ownership (2728); §20.2 S0–S3 table, refusals 230 and 203, EIA basics [FACT], two fixtures, kill criterion (2784–2814); §20.3 R0–R3 and kill criterion (2840–2853); §20.5 milestones and OPEN-CRYO-2 (2947) | p24: two ratchet-feasible requests of 0.25 each exceed the field's 0.244 Bcf/d. Equal working gas gives 2.65 Bcf (depleted) against 10.0 Bcf (salt) in a 10-day window, $13.25M against $50.0M at $5. No M0–M2 gate changes. |
| X-04 coupled market and physics (primary) | agree | §15.3.5: alternatives share exogenous draws but not cleared prices; compression and linepack enter through certified envelopes at M6; suite coupling to the post-M6 frontier with typed boundary exchange (174–217); S3 and R3 rungs (2784, 2840); §15.9 M6 and post-M6 rows | Applied on the P3b side only. Process and dependency boundaries are P5's and P7/P8's. |
| X-07 contract-design surface (secondary) | agree | new §16.3.10: an eight-dimension typed surface; legality, conservation and rights checks; growth only by a typed term with proposition, fixture and refusal (750–772) | P3b side only. The lab itself is P3d's (§27.14). |
| C-11 return metrics (secondary) | agree | §19.7.2 x_excess on `EarnedEquityReturn`, the ROR interval as `ReturnOnRateBase`, the swap mutation, P3d's 10%/15% identity (2122–2130); §19.8.5 (2353–2354); flag rule (2250–2251); KA-TRF-04 | The ids are P3d §25.7's (KA-FA-08). |
| C-15 RightSpellPanel and concentration basis (secondary) | agree | §15.3.4 renewal row (164); GATE-MKT-02 dedup rule (290–294); x_shipper on a declared exposure basis (2110); §16.10 M4 (937) | P6 §49.2 and §49.7 own the panel. P3b consumes it. |

Counts: 18 agree, 1 somewhat agree (C-05), 0 disagree.

## Registry requests

All are for the lead; REGISTRIES.md was not edited.

**Changed codes:**
- **FPLINE-REF-704** (line 354).
  - New description: "A negotiated formula, basis-linked or not, whose authorizing LegalProposition is missing, or
    resolves inadmissible or unknown for the transaction's date and scope (AM-R5:C-01)".
  - Rename: P2 asked for `BasisLinkedWithoutAuthority`. P3b suggests `NegotiatedFormulaUnauthorized`, because
    §19.3 applies the authority check to every formula. The lead picks one; the Part's row is neutral.
- **FPLINE-REF-288.** Narrowed to "forecast uncontracted value presented as contracted, as backlog or as financing
  coverage". This matches P3d's and P2's requests.
- **FPLINE-REF-729.** Extend to "a minimum bill, minimum take or other revenue guarantee on Part 284 B/C/G service,
  a reservation fee recovering variable or unattributable cost, or a θ without a cited authorization".
- **FPLINE-REF-745.** Rename or extend to "PenaltyOrCashOutWithoutClause".

**New code:** `MakeupCreditOverdrawn`, from P3b's 1xx block, numbers 159–169 (owner §16.3.8).

**New ids:**

| Kind | Ids |
|---|---|
| Invariant | INV-CAP-09 |
| Guard | G-CAP-ENVELOPE |
| Known answers | KA-CAP-03, KA-CAP-04, KA-CAP-05, KA-CAP-06, KA-CAP-07; KA-LIQ-05; KA-TRF-03, KA-TRF-04; KA-STOR-03 |
| Gates | GATE-MKT-03; GATE-TRF-06; GATE-STOR-02, GATE-STOR-03 (GATE-STOR-01 redefined) |
| OPENs | OPEN-MKT-3; OPEN-CAP-6; OPEN-LIQ-4; OPEN-TRF-4; OPEN-STOR-3; OPEN-CRYO-2 |
| Question | Q-MKT-06 |

**New record prefixes**, each checked unused across all Parts and REGISTRIES on 2026-11-28:
- `dve_` DeliverabilityEnvelope (§16.2);
- `mkc_` MakeupCreditLot (§16.2);
- `lpr_` LegalProposition (§19.2, §19.6.1);
- `sab_` StorageAccountBridge (§20.1).

**New registry file.** A lead-owned `LegalProposition` registry whose rows generate the glossary, Appendix J and
gate text (§19.6.1; OPEN-TRF-4).

## Cross-Part notes

**P7** (gates, for the P7+P8 integrator). These rows need adding or rewording; the owner is in parentheses.
- **GATE-STOR-01.** Reword it to public parity, and add GATE-STOR-02 (M4) and GATE-STOR-03 (M6, admitted data
  only) (§20.5; P7 lines 545–549).
- **GATE-MKT-03** (M4; §15.3.5). GATE-MKT-02 needs a note that it runs on deduplicated rights.
- **GATE-TRF-06** (M1, M2 and M4 legs; §19.9). GATE-TRF-04 needs its LegalProposition citation and its
  admitted-formula exclusion.
- **New known answers:**
  - KA-CAP-03 and -04 (M1);
  - KA-CAP-05 and -07 (M2);
  - KA-CAP-06 (M4);
  - KA-LIQ-05 (M1);
  - KA-TRF-03 and -04 (M2);
  - KA-STOR-03 (M4).
- **Revised known answers:** KA-SCHED-05 (Ruby §10.3 cases) and KA-LIQ-02 (the mixed-measure residual).
- **Kill criteria:**
  - `MarketClearing` withheld (§15.3.5);
  - S2 or R2 withheld per storage type or plant (§20.2, §20.3);
  - the proposition program retired to a checked table (§19.6.1).

**P8** (beads, for the P7+P8 integrator; P8 assigns numbers, next free BD-238 by my snapshot). Each line gives the
items, the milestone and what it depends on.
- **TimeBasis and interval rights** (C-03; M1): the `fpline-firm` algebra bead.
- **DeliverabilityEnvelope** (C-04): the M1 corridor; Linepack feasible sets at M3; §27 expansion issuance at M4.
- **Credit automaton** (C-05; M2).
- **Value components** (C-12; M2): with P3d §27's bead.
- **Make-up lots** (C-09; M4): with BD-222's G&P scope.
- **CashOutRule** (C-06; M2): with the penalty and credit-pool bead.
- **Quality-bank basis and linefill lots** (C-07, C-08; M1).
- **Negotiated formula and LegalProposition C-01 chain** (C-01, C-21): M1 rows; M2 KA-TRF-03; M4 renders. This
  touches BD-218.
- **Owner filing as action** (C-16; M2): with the RegHazard bead.
- **MarketClearing fixture** (C-22, X-04; M4). Envelopes join at M6, and the suite at the frontier.
- **Storage gates and the `sab_` bridge** (P-19; M4): BD-222 must drop the old GATE-STOR-01 wording (P8 lines 622
  and 1405).
- **Fidelity ladders** (P-24): S1 and R1 at M4; S2 and R2 at M6; S3 and R3 at the frontier.
- **Contract-design surface** (X-07; M2 for transport, M4 for the commitment dimension): depends on the C-01, C-04,
  C-05, C-09 and C-21 beads. This matches P3d's note.
- **MarketDraw.** P8 lines 255, 826 and 1306 (BD-163) need the price-mode field.

**P2 §7.6.**
- **704.** The index row, already applied by P2, should say the check covers every negotiated formula and that
  §19.3 owns the rule. The name is the lead's call (see above).
- **288.** The narrowed meaning matches P2's row. §27 owns it, and P3b §16.3.9 states the component rule.
- **Reused codes.** 103, 186, 182, 201, 203, 222, 230 and 102 get P3b uses with their owning statements in P3b. No
  P2 meaning changes.

**P9.**
- **Glossary and B.3.** "Negotiated rate" and B.3 H-B3-7 already match.
- **Requirement map.** The row "Negotiated-rate legality" names §16.3.6 as owner. P3b's owning statement is §19.3,
  and §16.3.6 is a pointer, so that column should read §19.3. The reservation-fee row's owner, §16.3.8, matches.
- **J.** The rows for 2003 (historical) and 2006 match. J should add rows for 11 U.S.C. 365 (C-05) and the EIA-191
  disclosure clause (P-19). J and the glossary become renders of the §19.6.1 registry once it exists.

**P5.** FPLINE-REF-186 GasDayBoundaryMismatch should cover any `TimeBasis` boundary (§16.3.1), and INV-SUB-05's
`PerGasDay` should carry its `TimeBasis`.

**P3d.**
- C-12's component rule is stated in §16.3.9 and cited from §27.1 doctrine 4.
- §27.1 doctrine 6 and §27.14 are in AM-R5:C-01's Copies.
- §27 expansion issuance should cite a `DeliverabilityEnvelope` at M4 (C-04).

**P4.** §31.5's "remove the withholding-for-basis payoff" stays correct, because withholding is refused under any
formula. Under `MarketClearing` (M4, gated), prices become endogenous, and the manipulation audit is the separate
tier §31.5 already requires.

**P6.** §49.7's `RightSpellPanel` and `ShipperPopulationCard` are consumed by §15.3.4, GATE-MKT-02 and x_shipper.

## Amendment fragments written

- **AM-R5:C-01** · Basis-linked negotiated rates restored; commodity optionality on interstate service only through
  an authorized formula. File: `planning/review/R5-amend-P3b.md`. It supersedes PLAN_SPINE §D D-42 bullet 4
  (line 596). The Part cites it at 11 places: lines 28, 97, 114, 224, 597, 1785, 2152, 2597, 2631, 2710 and 2772.

No other P3b item conflicts with binding text. The file lists each check.

## Unverified

- PUDL's EIA-191 page returned HTTP 403, so its field coverage is unknown (OPEN-STOR-3).
- Plains' note number: R16.htm shows the heading only.
- Whether any agreement under the 2003 version was grandfathered (OPEN-TRF-4).
- Whether any tariff lets a pipeline remarket suspended capacity before termination. C-05's branch fires only on a
  citation.
- How tariff termination interacts with NGA §7(b) and the automatic stay (OPEN-CAP-6).
- The EIA calendar-day definition is paraphrased from the fetch, not quoted.

## Lines before → after

P3b: 2,233 → 2,947 lines (+714, +32.0%).

Lint (`python3 planning/tools/plan_lint.py planning/draft/P3b_commercial_scheduling_tariff.md`) gives 0 errors and
169 warnings. The baseline was 148. All warnings are XREF-NOT-IN-SET (cross-Part, expected) or the NUM-UNLABELLED
heuristic. New lines over 120 characters: none; the five that remain predate round 5.
