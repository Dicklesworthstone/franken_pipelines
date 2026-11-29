# Round 9 plan defects from PR4 bead polishing

**Part A receipt.** This register merges section 6 ("Plan defects") of B01–B10 in `planning/beads/polish/PR4/`.
PR4 was the first Claude cross-model round since PR1. The ten batches reported 95 items, and duplicates merge into 82
entries:

- B01–B08 and B10 reported 68 items, entered as BDF9-01 to BDF9-56.
- B09 reported 27. Its item 5 merges into BDF9-09, and the rest are BDF9-57 to BDF9-82.

| Class | Entries | Meaning |
|---|---:|---|
| M | 31 | Fixed in the drafts. The fixes are listed in the quoter audit below. |
| R | 21 | Open for a lead ruling, in eleven groups, A–K. |
| N | 30 | Not a defect, or already ruled. The earlier id is given. |

Two further fixes were found during verification and are recorded with their entries. One is a missing parenthesis in
§55.3 (BDF9-20). The other is GATE-COUP-03's absence from §55.7–55.9 (BDF9-72).

Every item was checked against the current drafts `planning/draft/P*.md` (rounds 6–8 applied), not against
`COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md`. The assembled file predates L8-07: it still says "all 268 codes" in §7.6.
The batches cite its line numbers, so this register locates text by section and content instead. Each item was also
checked against [the R6 register](R6-from-beads.md), [the R7 register](R7-from-beads.md),
[the R8 register](R8-from-beads.md) and the R6, R7 and R8 lead decisions. An item an earlier round already ruled on is
class N and carries that id. The evidence column quotes the pre-fix wording and the controlling text. Arithmetic was
recomputed for BDF9-11, -26, -27 and -69.

Standing rulings applied: L6-02 (statistics frozen), L6-03 (owner decisions owner-gated), L6-04 (M0–M2 additive
only, firewalls intact), L6-05 (reuse codes and verb words), L6-06 (§57's tables are the import record; the beads are
the live graph), L7-02, L8-05 and L8-07 (272 codes).

## Register: B01–B08 and B10

| ID | Part and section | Reported defect | Evidence from the draft and binding text | Batches | Class | Disposition |
|---|---|---|---|---|:---:|---|
| BDF9-01 | P2 §7.6, P8 §57.3, REGISTRIES §1.3 (lead-owned) | §7.6 says "all 268 codes" and §57.3 makes 268 the acceptance count. REGISTRIES §1.3 lacks 125, 159, 542 and 543 and still names 344 `LicenceBlocksPublication`. | The drafts now read "refusal registry** [DESIGN, IW-01], all 272 codes" (§7.6) and "The canonical acceptance count is the 272 codes in §7.6, including the round-5 allocations 125, 159, 542 and 543" (§57.3). REGISTRIES §1.3 has rows 125 `ParameterFamilyMismatch`, 159 `MakeupCreditOverdrawn`, 542 `WriterDegraded`, 543 `AccessAuditUnavailable` and 344 `GrantConditionsExceeded`. `plan_lint` loads 272. The assembled plan still says "all 268 codes". | B01, B05, B06, B07, B10 | N | Already ruled: L8-07. The reports read the assembled plan, which lags the drafts. The lead's reassembly clears it. |
| BDF9-02 | P5 §38.2, P3b §16.3.1 | §38.2 gives 180 for mixed `TimeBasis`; §16.3.1 and KA-CAP-03 give 103. | §38.2: "Each `PerDay<K>` names its `TimeBasis`, and two bases never add … FPLINE-REF-180 for mixed bases or a profile with no rule; 186 for a boundary mismatch". §7.6: "103 … Aggregating or comparing across incompatible spatial or temporal supports". | B01 | N | Already ruled: BDF-098. The codes guard distinct operations: typed basis arithmetic (180) and temporal-support comparison (103). B01 aligned BD-021 (`fpl-bd-021-uvv`) and asks BD-139 (`fpl-bd-139-0b7`) and BD-244 (`fpl-bd-244-xu8x`) to follow. |
| BDF9-03 | P2 §6.5 item 6, P3b §§19.8.4, 19.8.8, P1 §2 ANTIGOAL-005 | No clause gives the code for a non-flag INV-RB-02 hit outside the gym. | Pre-fix §6.5: "A flag assertion hits 307; INV-RB-02 and G-GYM-WORD (618) share the registry." Pre-fix §19.8.4: "A flag-content hit is FPLINE-REF-307, and in gym reports the same table yields FPLINE-REF-618." Against those: ANTIGOAL-005 bans "Over-earning", "violation", "unjust" … "(INV-RB-02; FPLINE-REF-618)", and §19.8.8's Ratebase verbs list "FPLINE-REF-307 and FPLINE-REF-618 for wording". | B01, B05 | M | §6.5 item 6 and §19.8.4 now state the rule that ANTIGOAL-005 and §19.8.8 already use: 307 for flag content in every context; 618 `BannedWording` for any other banned phrase, the INV-RB-02 phrases included, in every context class. No code is new. **Lead request:** REGISTRIES §1.3 describes 618 as "Banned wording (G-GYM-WORD)" with owner Part IV. Widen the description to "the unified wording registry (G-GYM-WORD, INV-RB-02), any context class" and keep the owner. If the lead wants 618 kept gym-only, revert this fix and make the item class R. |
| BDF9-04 | P8 §57.8 OPEN-DLV-1, P5 §42.3 | OPEN-DLV-1 starts a `fpline-books` dependency for fa-bridge at M2–M3; §42.3 forbids it. | OPEN-DLV-1: "The `fpline-fa-bridge` dependency on `fpline-books` starts with the M2–M3 bridge proper (§42.3)." §42.3's row: "formats (neutral money-only intent, §25.15); no `fpline-books` edge". | B01 | N | Already ruled: BDF7-24, under BDF-101 and L6-07 group 7 (neutral intent, no V→K edge). **Lead note:** the OPEN-DLV-1 sentence still reads against L6-07 group 7. The lead may authorize a one-line fix: "The M2–M3 bridge proper keeps the neutral intent and adds no `fpline-books` edge (§42.3)." |
| BDF9-05 | P5 §42.3 (L-1, boundary contracts) | The boundary contracts forbid edges L-1 may allow, and the plan names no check that enforces them. | L-1: "Dependencies follow the table … No upward edge, and no same-layer edge except those the table lists." Rows with wildcards: `fpline-gym-world` "gym-contract, domain K/E"; `fpline-service` "R; V, E and K behind milestone-profile features". The contracts: "without a crate edge between the kernels", "There is no Prover-to-Manifold or Manifold-to-Prover crate edge". | B01 | R | Group A. BD-003 proposes a forbidden-edge denial step. |
| BDF9-06 | P5 §38 (GATE-UNITS-01 bullet), P7 §52.3 GATE-UNITS-01 | "No bare `f64` physical or money signature" has no decision procedure for classifying an `f64`. | §38: "`xtask check-claims` finds no public K/E signature taking a bare `f64` for a physical or monetary quantity." §52.3: "no bare `f64` physical or money signature". | B01 | R | Group A. BD-007 proposes deny-by-default classification with listed exemptions. |
| BDF9-07 | P2 §7.6, P5 §44.2, P3d §25 (510) | §7.6 carries parent codes "in `cause`", but no row or refusal object has that field. | §7.6: "Parents, carried in `cause`: 209 ⊂ 230; …". §44.2: each row has "`code`, `family`, `exit`, `title`, `why`, `disposition`, `fix` …, `retryable` and `docs`", and "A refusal object carries `{code, title, why, evidence[], fix[], retry_after?, also_failing[]}`". P3d: "510 an FA refusal passed through, with FA-REF-nnn preserved in `cause`". L8-06 keeps the parent relation outside the row. | B01, B02 | R | Group B. The plan uses `cause` both as a registry relation and as a runtime field, and §44.2 has neither. |
| BDF9-08 | P5 §39.3 (durable formats) | The N and N−1 reader rule does not state the v1 case. | "The live binary's readers accept versions N and N−1 … Every format has golden fixtures per version and a fuzz target." | B01 | N | At v1 the N−1 clause is vacuous: the reader accepts v1, and a v1 golden exists. How dispatch tests run before a v2 exists is test design, and B01 gave it to BD-013 (`fpl-bd-013-u8u`) as a test-only fixture kind. |
| BDF9-09 | P8 §57.4 BD-170, §57.3 BD-018 | The BD-170 row still says "outside every acceptance closure"; the BD-018 note cites 266. | BD-170 row: "outside every acceptance closure". §55.4: "in no M0–M2 acceptance closure". | B01, B07, B09 | N | Already ruled: BDF8-10 kept §57.4's row as import record (§57.1), and L8-05 retitled the bead. B01 confirms that §57.3's 266 is the historical bootstrap count. B09 item 5 is the same report. |
| BDF9-10 | P8 §57.3 BD-034, P5 §42.3 L-1, P2 §6.3 | The BD-034 row puts `WorldId` in the `fpline-authz` slice, and no bead owns the dotted-grammar parser. | BD-034 row: "`fpline-authz` M0 slice: `WorldId` (`sim.<scenario>.<seal8>`, …)". L-1: "The shared identity and digest value types (`WorldId`, `EffectDigest`) live in `fpline-core`, so `fpline-claim` never imports `fpline-authz`". | B02 | N | Already ruled: BDF-032 (the type is core's). The BD-034 row is import record (L6-06). **Part B:** the parser owner is a bead question. B02 prefers that BD-012 (`fpl-bd-012-odd`) own the dotted text form, which needs no edge. |
| BDF9-11 | P4 §33.7 (score table), binding R5_EXT | The interval-score values are seeded Monte Carlo means labelled as facts about the true interval's score. | Pre-fix: "the true [−1.6449, 1.6449] scores 4.127 against 4.971 for [−1.0, 2.2] and 6.016 for [−3, 3] [FACT about the computation; `planning/review/R5-sims/P4/e12_crps_types.py`]". The script averages 400,000 draws from `default_rng(20261128)` and prints 4.12663, 4.97050 and 6.01626. Recomputed in closed form, E[IS] = (u − l) + (2/α)(lΦ(l) + φ(l)) + (2/α)(φ(u) − u(1 − Φ(u))) gives 4.125426, 4.964050 and 6.015286. R5_EXT labels 4.12663 as the script output. | B02, B08 | M | The row now gives the closed-form expectations 4.125, 4.964 and 6.015, and names 4.127, 4.971 and 6.016 as the seeded Monte Carlo estimates. The ordering claim is unchanged. No statistics rule changed (L6-02), and R5_EXT is untouched. |
| BDF9-12 | P7 §52.3 GATE-REG-01, P3c §22.10, P5 §39.8 | The gate row drops the "after whitespace normalisation" that both mechanism sections specify. | Pre-fix row: "Every quoted span verbatim at its edition". §22.10: "verbatim after whitespace normalisation; a span it cannot find goes to hand review, never passes". §39.8: "verifies every span verbatim after whitespace normalisation". | B03 | M | The row now carries §22.10's wording and cites both sections. The normalisation's definition is BDF9-13. |
| BDF9-13 | P3c §22.10, P5 §39.8 | The plan never defines the whitespace normalisation. | Both sections say only "after whitespace normalisation". BD-066 proposes `ws-collapse-v1` [DESIGN, PR4]. | B03 | R | Group A. |
| BDF9-14 | P7 §52.3 KA-RB-02, P3b §19.8.6, P8 §57.3 BD-079, binding B7 D-11 | The plan never names the multiplier version that takes Epping from 139.06¢ to 141.84¢. ×1.014290 gives 141.05¢. | KA-RB-02: "ceilings to 0.01 ¢/bbl on SFPP's ten pairs (×1.014290) and Epping (32.00¢ prior rate, 139.06¢ previous ceiling, 141.84¢ new, 1 Aug effective)". B7 D-11 keys the multiplier oracle "by index year, publication vintage and effective period" over "all ten 2017–2026 applicable/reinstated cases". 141.84/139.06 = 1.01999. | B03 | N | The ×1.014290 is attached to SFPP's ten pairs only, and no plan text pairs Epping with it. Epping's tariff 2.16.0 is in docket IS25-634, so the applicable notice follows from the pinned tariff's effective period under D-11's keying, among the ten pinned 2017–2026 values. The plan states the oracle ceiling, and the fixture fixes the period. **Part B:** BD-062 (`fpl-bd-062-9v1`) and BD-079 (`fpl-bd-079-stz`) record the effective year and the applicable notice version from the pinned tariff. If no pinned notice reproduces 141.84¢, that is a KA-RB-02 failure to report, not a plan defect. |
| BDF9-15 | P3b §19.8.5, P8 §57.3 BD-076, binding B7 D-11 | "Inclusive 10th–90th band" names no quantile definition. Type 7 reproduces the frozen 156/155 retained counts, and type 6 gives 158/157. | B7 KA-RB-01: "take the mean and base-year barrel-mile-weighted mean over the inclusive 10th–90th percentile band" and "Freeze both public workbook hashes and exact eligible and included CID sets separately". BD-076 row: "Exact CID sets, weights and counts". | B03 | N | Acceptance is the frozen included CID set and count, so a wrong definition fails KA-RB-01. The band appears only in the two RM26-6 oracles, both frozen. The definition is implementation detail. BD-076's (`fpl-bd-076-ff8`) type-7 binding to the sealed workbook formula is a [DESIGN, PR4] item for Part B. |
| BDF9-16 | P7 §52.3 GATE-NET-XWALK-01, P6 §48 calibration | "Calibrated within ±0.05 per decile" on ≥ 100 links leaves about 10 links per decile. Empty and thin bins have no rule. | Row: "Precision ≥ 0.98 at `known`; confidence calibrated within ±0.05 per decile", with "CID↔OPID↔EIA-176↔CER links vs ≥ 100 hand-labelled links". At p = 0.8 and n = 10 the sampling SE is 0.126. | B03 | R | Group F (statistics). |
| BDF9-17 | P7 §52.3 GATE-SEC-01 | The parser list omits BD-288's M0 XLSX readers (OPID, NPMS, EIA-176). | "BD-011 inventories every deployed parser … For each M0 candidate BD-103 runs one smoke per target linked in the BD-238 shipped-profile census, including RSS, eCFR, BLS and EIA alongside XBRL, VFP DBF, eTariff and CER." | B03 | N | Already ruled: BDF-079 ("register every deployed parser"). The list says "including", and the governing rule is every target linked in the census. B03's BD-103 (`fpl-bd-103-x22`) → BD-288 (`fpl-bd-288-5ao4`) edge is a Part B proposal. |
| BDF9-18 | P8 §57.3 BD-063 | The historical BD-063 row names PHMSA annual reports at M0. | BD-063: "`phmsa.files` annual reports staged". §47.9: "M1 named owner: annual reports". | B03 | N | Already ruled: BDF-045, BDF7-12 and BDF8-08. |
| BDF9-19 | P7 §52.3 GATE-RB-01, P8 §§55.3, 57.3, P5 §44.3 | BD-108 "then records" the lead's diagnosis while M0 is open, but BD-108 depends on BD-107. | §52.3: "BD-108 records the lead's later B5 T-0 diagnosis and remediation decision. Only an eligible new PASS lets BD-107 close M0." §55.3: "BD-108 then records the lead's later B5 T-0 diagnosis and remediation decision". §57.3: BD-108 depends on "BD-107". §44.3: `gate decision register … --decision <stop\|resume\|continue> … --reason <text>`, "A hard stop uses its adverse receipt while BD-107 is open. Continue requires the accepted BD-107 receipt". | B04 | R | Group D. BDF-054 and L6-07 group 3 ruled the immediate stop, not where the diagnosis is written. |
| BDF9-20 | P2 §8.8, P5 §44.3, P8 §55.3 | §8.8's read verbs have no milestone, and M0 beads hedge on them. | Pre-fix §8.8: "`fpline legal exposure show <lf_>` (the refund-exposure Claim). All are read verbs." §44.3: "Part II owns the Plumb rows (… `claim`, `legal` and `filing` in §8.8". §55.3's M0 list names "`fpline filing get <ff_> --as-of <anc_>`" and no `claim` or `legal` verb. P1 §3: Q-AGENT-02 (`claim show`) "M1 (G); M2 (S)", Q-RATES-03 (`claim explain`) "M1", Q-RATES-04 (`legal show`, `legal exposure show`) "M1". | B04 | M | §8.8 now says that their CLI rows are M1, where their first recipes run, that §55.3's M0 list excludes them, and that `filing get` is M0. Found during verification and fixed: §55.3's "**Verbs (§44.3.**" lacked its closing parenthesis. |
| BDF9-21 | P3b §19.8.5, P9 App. E.11, P5 §44.3, P7 §51.11, §52.3 | Confirmations: the R8 sign rule, the `gate run` split, GATE-COUP-04, GATE-COUP-02's stage register and §40.3 (c)'s `smol`. | — | B04 | N | No defect. |
| BDF9-22 | P3a §14.10 | The E104 FACT covers Alliance in every year, and "retained" names both the derived tariff quantity and the filed p.520 element. | Pre-fix: "For NBPL, GTN and Alliance, retained minus (fuel + LAUF) lies within ±0.65 MMDth [FACT, E104]", which directly follows "retained = Σ_z rate_z × determinant_z". MOR C088 (VERIFIED): "within ±0.65 MMDth for NBPL and GTN in every year and for Alliance in 2022–2025; Alliance's 2021 retention is tagged under the retained-LAUF element (12.14 MMDth), which would give −0.73 MMDth". §19.4 and GATE-TRF-03 use "the p.520 retained-minus-used pattern". | B05 | M | The FACT now states C088's scope and the Alliance 2021 exception, and names the filed p.520 retained-for-fuel element, separate from the derived `retained`. The KA-MEAS-03 consequence is BDF9-23. |
| BDF9-23 | P3a §14.16 KA-MEAS-03, P7 §52.3 KA-MEAS-03, P8 §55.4 | KA-MEAS-03's E104 cohort includes Alliance 2021, whose residual of −0.73 MMDth is outside ±0.65 MMDth. | §52.3: "claimed reproduction requires complete comparable cases matching each pinned signed residual at filed arithmetic precision and within ±0.65 MMDth". §55.4: "NBPL, GTN and Alliance retention within ±0.65 MMDth on BD-122's pinned E104 cohort manifest". | B05 | R | Group C. |
| BDF9-24 | P8 §57.3 BD-055 | The BD-055 row lists p.520 lines 16, 30, 32 and 34 only, but §14.15, KA-MEAS-05 and §19.4 also need the fuel-used and retained lines. | BD-055: "Form 2 p.520 (lines 16, 30, 32, 34)". | B05 | N | §57.3 is import record (L6-06). **Part B:** BD-055 (`fpl-bd-055-v6n`) or the M1 ledger bead BD-121 (`fpl-bd-121-s6p`) names the extraction of the fuel-used and retained-in-kind lines that the M1 consumers need. |
| BDF9-25 | P9 App. D.9 | "Still first" is wrong at EV 4.0. | Pre-fix: "If test T-3 fails, Ratebase confidence falls to 2.5 and its EV to 4.0, still first." The same table: "H-B5-7 benchmark … 5.0". B5 (`planning/brenner/B5_wedge_sequencing_premortem.md`): "H-B5-3's confidence falls to about 2.5 and its EV to about 4.0", with no ranking claim. | B05 | M | It now reads "falls to about 2.5 and its EV to about 4.0, below H-B5-7's 5.0 in the table above", as in B5. |
| BDF9-26 | P3d §26 KA-DEC-02, P9 App. D.0 | −0.322 and +0.666 are display roundings in a KA whose pass rule is "exact rationals". | Pre-fix KA-DEC-02: "(net EVSI −0.322 to +0.666)" with pass "exact rationals". D.0: "net EVSI runs from −0.322 to +0.666". Recomputed by rational enumeration of D.5: accuracy 0.88 gives 1674/625 − 3 = −201/625 (−0.3216); 0.92 gives 2291/625 − 3 = 416/625 (0.6656); 0.9 gives 43/250. | B05 | M | Both places now give the exact ends −201/625 and +416/625, with the three-decimal display beside them. |
| BDF9-27 | P2 §8.4 | "The refund is the balance paid" does not say whether the payment-day accrual A is included. Example 8-A's $5,751,441 needs B + A. | Pre-fix: "at each quarter end B ← B + A and A ← 0. The refund is the balance paid in the fixture." Recomputed with daily accrual over /365 from 2027-08-01: B alone at 2028-09-29 is $5,654,103.12, and B + A, the payment day included, is $5,751,441.17. | B05 | M | The fixture convention is now explicit: the refund paid is B + A on the payment day, with that day's accrual included, as example 8-A uses. The production convention stays unavailable (BDF-106). |
| BDF9-28 | P7 §52.3 KA-RB-GAS, P8 §55.4 | "Match or `undecidable`" omits the covered-mismatch outcome that the pass rule and §55.3 imply. | Pre-fix milestone cell: "M1 rebuild (BD-119, class `record`: match or `undecidable`)". Pre-fix §55.4: "matches at display precision for every covered case, else `undecidable`". The pass rule: "matches every covered case at display precision; unsupported comparisons `undecidable`". §55.3: "If KA-RB-01R or KA-RB-GAS fails". | B05 | M | Both now separate a covered mismatch, which is recorded as a failure and never as `undecidable`, from an unsupported comparison, which is `undecidable`. The class is still `record`. §57.4's BD-119 row is import record. |
| BDF9-29 | P8 §55.4 (BD-233), §57.4 | §55.4 still states the pre-BDF-092 two-way kill rule. | Pre-fix §55.4: "position-event stakes ≥ 3× operations capture for > 70% of the 10 gas and 5 crude pipelines (D-38)". §52.3 KILL-TRF-ORDER: "pass only if the lower qualifying share (confirmed ≥ 3× divided by total) exceeds 70%. Trigger only if confirmed below-3× cases are at least 30% of total … Otherwise record unresolved". | B05 | M | BDF-092's ruled rule was applied to §52.3 and §19.9 but not to the §55.4 summary. §55.4 now restates §52.3. §57.4's row is import record (L6-06). |
| BDF9-30 | P3b §19.9 KA-TRF-01, P7 §52.3 KA-TRF-01, P2 §7.6 | "Refuse missing or mismatched agreement determinants" names no code. | §19.9 and §52.3: "Refuse missing or mismatched agreement determinants." The §19 block 700–711 has none. §44.3's refusals CI rule needs a registered code. | B05 | R | Group B. |
| BDF9-31 | P7 §§53.1, 54 (RISK-09, OPEN-008) | "549B and the Index of Customers need no key" is ambiguous. | RISK-09 and OPEN-008: "549B and the Index of Customers need no key (OPEN-DLV-6)". §46.3: "dataset 34 (key)". | B05 | N | Already ruled: BDF7-23 and BDF8-16. The exact source rows govern. |
| BDF9-32 | P5 §44.3 `tariff hazard run`, P1 §3 Q-EXEC-01 | The verb row lists no refusals while Q-EXEC-01 lists 221. | §44.3: "return the sourced `rhz_` interval, drivers and applicable caps/refusals". Q-EXEC-01: "221 VintageUnspecified" for a recipe of three verbs. | B05 | N | No contradiction. 221 is §8.6's general multi-vintage refusal, available to any read, and the row defers to §19.7.2 and §19.10. |
| BDF9-33 | P5 §44.5 | The reserved no-MCP record list omits `gate decision register`, `survey slot register` and `manifold trial register`. | Pre-fix: "Dispatch refuses admin calls and reserved record calls with 309, including `gate register`, `open resolve`, `survey source harvest`, `survey raw register` and `survey roster register`". §44.3 marks ten record rows "no MCP tool". | B05 | M | §44.5 now defines the reserved record calls as every §44.3 record row marked "no MCP tool", and lists all ten. Code 309 `MintSurface` is unchanged. |
| BDF9-34 | P4 §30.9, P5 §44.5 | "One MCP cluster of ≤ 7 tools" cannot hold the 16 session verbs in §30.9's table. | Pre-fix §30.9: "exposed as one MCP cluster of ≤ 7 tools". §44.5 (owner): "CI enforces the seven-tool maximum per cluster. Split oversized catalogs into stable registry groups by task or subcommand, including within a noun (Gym enrolment, play and audit)." | B05 | M | §30.9 now defers to §44.5's Gym clusters (enrolment, play and audit), each of at most seven tools. |
| BDF9-35 | P5 §40.3, P7 §52.4 INT-AS-001 | §40.3 has a clause (d) "`xtask check-cx` is clean" that §52.4's owning row lacks. | §40.3 (d): "`xtask check-cx` is clean." §52.4: clauses (a)–(c). | B05 | N | Already ruled: BDF-080 ("retain the existing check-cx condition"). |
| BDF9-36 | P4 §33.8, P2 §7.7, P7 §52.3 GATE-ROBOT-01, P9 App. C | IW-10 has two metric definitions. | §33.8: "refusal-fix efficacy, the share of refusals whose first `fix[]` succeeds on retry (IW-10)". §7.7 and GATE-ROBOT-01: "refusal recovery (an eligible fix reaching the intended outcome within three calls …) is below 0.8". App. C: "C-28 · Refusal-fix efficacy metric · Folded · IW-10's metric". | B05 | R | Group F. |
| BDF9-37 | P3b §19.8.8, P5 §44.3 `manifold trial register`, P7 §54.1, P0 §0.3 | §19.8.8 limits the `rdt_` artifact to `pkt_` or `cbr_`. The verb row binds only `fid_`/`red_`. The verb names no implementing bead. | Pre-fix §19.8.8: "artifact (`pkt_` or `cbr_`)". Pre-fix §44.3: "Bind the trial, assigned reader and class, and pinned `fid_` or `red_` retrospective." §54.1 (owner): "the typed artifact shown (`pkt_`, `cbr_` or the admitted retrospective `fid_`/`red_` pair under §26.13)" and "The designated private Shadow recorder uses `fpline manifold trial register <trial>` (§44.3) to persist the scoped `rdt_`". §0.3: "`rdt_` ReaderTrial (§54.1)". | B05 | M | §19.8.8 and the §44.3 row now follow §54.1: the verb binds `pkt_`, `cbr_` or the pinned `fid_`/`red_` retrospective, and a workload trial's task class. The implementing bead is a bead matter (L6-06), and B05 gave it to BD-132 (`fpl-bd-132-y3q`). |
| BDF9-38 | P7 §52.3 KA-MEAS-05, P8 §55.4 | The M1 retained-versus-used stage has no independent census owner and no acceptance class. | §52.3: "BD-300 freezes the independent case-by-case census before either replay (§51.3)" with "M0 classification (BD-084), class `pass`; M1 packet (BD-131), with retained vs used". BD-300 is M0, and its scope is the cross-schedule and CER roster. | B05 | R | Group C. BDF-058 and BDF-065 ruled the M0 census and class only. |
| BDF9-39 | P5 §44.4 | The key grammar has no scope for a packet on a filer without a `SYS-` slot, and the key-family register has no `pkt` row. | §44.4: "`scope` is a registered family scope, such as `CTR-…`, `SYS-…`, `SEG-…`, `STA-…`, `BK-…`, a source key, `ep_…` or the §28 respondent". The §44.2 example: `"key_spec":{"family":"pkt","scope":"SYS-LIQ-1","subject":"rsc_revcos",…}`. M0 screens cover about 105 filers, and most have no slot. | B05 | R | Group B. |
| BDF9-40 | P8 §57.4 BD-089 | The row still gives the `RateBasis` enumeration to BD-089. | WP-16 and BDF-071 give it to BD-409. | B05 | N | Already ruled: BDF-071 and BDF7-20. |
| BDF9-41 | P2 §§7.2, 10.8, P7 §54.4 | OPEN-CORE-12 has two defaults. | §10.8: "Between `Measured` and `ModelledCalibrated`; `Derived` is not a rung (§7.2)". Pre-fix §54.4: "Above `Derived`". §7.2: "Measured > Reported > ModelledCalibrated … `Derived` is not a rung". | B05 | M | §54.4's default now matches §7.2 and §10.8. "Above `Derived`" predates the rule that `Derived` is not a rung. The OPEN stays Lead-owned and partly resolved. |
| BDF9-42 | P5 §§39.2, 39.8, 45.3, INV-SUB-32 | FMT-ANCHOR-1's per-context `(seq, digest)` heads over contexts shared across lanes can signal counts and existence of walled records. | §39.8: "`{contexts: {context → (seq, digest)}, …}`" and "Every envelope (§44.2) names the anchor it was served at". CELL-QUAR: "fsqlite views per principal lane, with no index across a wall (INV-SUB-32)". CELL-AUD: "fsqlite per auditor lane". GATE-DIFF-02: "0 leaks of walled records, counts or absences … timing checked at M4 by GATE-WALL-01". | B05 | R | Group G. |
| BDF9-43 | P0 §0.3 | The runtime prefix table lacks `trk_`, `rfd_` and `rhz_`. | §19.2 defines "`Tracker` (`trk_`)", "`RegHazard` (`rhz_`)" and "`Refund` (`rfd_`)". A script finds 79 prefixes defined as "(`x_`)" in owning sections and absent from §0.3's table, among them `cbr_`, `odr_`, `wch_` and `pev_`. P5 §44.2: "`fpline explain <id>` dispatches on the binding prefixes in `registries/ids.toml`". | B05 | M | The table is a selection, and adding three rows would not make it complete. It is now labelled a selection: each owning section defines its prefixes (for example `trk_`, `rfd_` and `rhz_` in §19.2), and `registries/ids.toml` registers them. This settles the class of report, including the BDF-100 precedent. |
| BDF9-44 | P8 §57.4 BD-136, P3b §19.8.7 | No §57 row owns the daily Viking Emerson I registration. | §19.8.7: "daily Viking Emerson I (SYS-GAS-2, provisional) … BD-136". The BD-136 row lists the CER monthly forecasters only. | B06 | N | Import record (L6-06). B06 created BD-684 (`fpl-bd-684-2sak`). |
| BDF9-45 | P4 §§37.3, 37.4, P5 §42.3 | `TrackCard` lives in an M2 crate, but TRK-TUTOR-01 and GATE-TUTOR-01 are M1. | §37.3: "A `TrackCard` lives in `fpline-gym-shadow`", and TRK-TUTOR-01 is "Never ranked; no claims (L0); M1". §42.3: `fpline-gym-shadow` … "M2". GATE-TUTOR-01: "M1". | B06 | R | Group E. |
| BDF9-46 | P6 §50 (SYS-GAS-2 quarterly) | No §57 row owns the Q4-2027 `q4_only` registration. | §50: "Q4-2027 as `q4_only`". | B06 | N | Bead matter (L6-06). B06 added it to BD-325 (`fpl-bd-325-izo3`). |
| BDF9-47 | P2 §6.11 GATE-CORE-14, P5 §42.3 | "May not depend on `fpline-authz`" does not say direct or transitive. | §6.11: "`fpline-hydro`, `fpline-prover` and the Shadow generator may not depend on `fpline-authz` (GATE-CORE-14)". §42.3: `fpline-gym-shadow` "gym-world, synth"; `fpline-gym-world` "gym-contract, domain K/E". BD-149 puts token-bearing effect staging in `fpline-gym-world`. | B06 | R | Group E. |
| BDF9-48 | P6 §50.7, P8 §57.4 BD-135 | No plan contradiction for GTN XPress. | — | B06 | N | B06 confirms that the defect was in the bead only. |
| BDF9-49 | P8 §57.4 BD-169 | "GATE-EOS-NIST may pass here" reads as M1 qualification. | BD-169 row: "GATE-EOS-NIST may pass here; it must pass by M3 for both models (D-18)". §42.3: "isolated, unqualified clean-room attempt". | B07 | N | Already ruled: BDF-108 (record an unqualified attempt; the binding M3 claim gate is kept). The row is import record (§57.1). |
| BDF9-50 | P3c §§23.8, 23.14, P8 §57.4 | The M1 maintenance rows 192.745(a), 192.739(a) and 195.420(b) have no §57 producer. | §23.14 places them at M1, and 195.420(b) is GATE-CONSOLE-01's twice-yearly source. | B07 | N | Bead matter (L6-06). B07 put them in BD-166 (`fpl-bd-166-p62e`), consumed by BD-168 and BD-337. |
| BDF9-51 | P7 §52.3 KA-SCHED-02, KA-LIQ-03 | The fallbacks name an "EPSQ verb" and an "Arrival verb" that no section registers. | Pre-fix: "EPSQ verb refuses", "Arrival verb refuses". §17.5: "`fpline gasday nomination prepare` … → `nom_` draft with priority class and EPSQ". §18.5: "`fpline batch position show <btch_>` → head and tail position Claims and ETA". | B07 | M | The fallbacks now name the registered verbs: "The EPSQ that `gasday nomination prepare` returns (P3b §17.5) is refused" and "The ETA that `batch position show` returns (P3b §18.5) is refused". |
| BDF9-52 | P5 §39 FMT-CURTAIL-1, §42.3 | No bead authors the neutral `fpline-formats` allocation contract or FMT-CURTAIL-1. | §42.3: "`fpline-formats` holds the neutral, typed allocation contract." FMT-CURTAIL-1 is "Defined in §17.2–§17.3.2". | B07 | N | The plan need not name producers (L6-06; L7-05 group 6). **Part B ruling needed** (B07 proposal 5): BD-033, BD-160 and BD-338 each define part of it. |
| BDF9-53 | P8 §55.4, P7 §§51.10, 52.3 | §55.4 omits seven M1 §52.3 rows. GATE-CORE-13 has no M1 producer. GATE-CBR-01's M1 stage reads against "gate M2". | M1 milestone cells: GATE-GYM-RESUME-01 "M1"; GATE-CBR-01 "M1 gym company; M2 real companies"; KILL-MCP "M1"; KA-SUB-13 "M1 (BD-160; no M0 bead allocates)"; GATE-QST-02 "Every milestone"; GATE-OSN-REGIME "M1 collection, with the denominator registered"; GATE-CAP-01 "M1 pilot …"; GATE-CORE-13 "M1 toy; M2". None appears in §55.4. §51.10: "An explicit `required_by` membership maps a stage to a milestone". P3b §19.10: "GATE-CBR-01 to -03 gate M2". BD-141: "not gating until M4". GATE-CORE-13's only producer, BD-193, is M2. | B07 | R | Group H. |
| BDF9-54 | P4 §34.4 T1, P8 §57.4 BD-156, BD-187 | No §57.4 row owns T1's null and LP-planner arms at M1. | T1: "8 arms (a null, an LP planner, 3 scripted, 3 LLM)". BD-156: "N-SCRIPT, N-TARIFFMAX and N-POS". BD-187 (M2): "N-HOLD, … N-LP". | B07 | N | Bead matter (L6-06). B07 built T1-scoped arms in BD-174 (`fpl-bd-174-h55`). **Part B:** confirm that BD-187 adopts them only through its own registration (B07 proposal 4). |
| BDF9-55 | R8 register | The BDF8-10 quoter audit missed BD-184's "in no closure (D-28)". | — | B07 | N | Not a plan defect. B07 fixed BD-184. The R8 register stays as a dated receipt. |
| BDF9-56 | P7 §52.3 GATE-PROG-01, P8 §§55.5, 57.5 | The five M2 demonstrations appear in two orders, and §55.5 says each "exists" where §52.3 requires eligible evidence. | §52.3 order: RegCo, forecast record, packet, flip, workbench. §55.5 and BD-235 order: flip third, packet fourth. Pre-fix §55.5 item 2: "Every D-12 M2 demonstration exists". §52.3: "checks eligible evidence for all five on its PASS branch". | B08 | M | The order is N: the plan never uses ordinals, and every list names the demonstrations. §55.5 item 2 now says "has eligible evidence at the cut (§51.10; P7 §52.3 GATE-PROG-01)", which §55.5's own "Use §51.10 at the scheduled cut" already implies. |

## Register: B09

B09 reported 27 items. Item 5 is the BD-170 row report already entered as BDF9-09, so the other 26 are entered here.
The worker checked items 1–10, 13–15, 19–21, 25 and 27 at the cited lines. Items 11, 12, 16–18, 22–24 and 26 came
from reviewer subagents (`planning/beads/polish/PR4/B09-reviews/`) and are marked "(reported)". This register checked
every one against the drafts. None is false. Item 11's "§55.6 line 20790" citation is wrong, and items 12 and 16 state
true facts but are not defects. Item 27 is not a reported item, but its "contradiction" half is false: "(BD-242)" names
GATE-CMP-RESP-01's producer.

| ID | Part and section | Reported defect | Evidence from the draft and binding text | B09 item | Class | Disposition |
|---|---|---|---|---|:---:|---|
| BDF9-57 | P3a §§12.3, 12.5, P5 §42.3, P8 §56.4 (WP-22, WP-25) | `AdmittedLaw` lives in `fpline-assay`, which ships with WP-25 at M3, but its M3 consumers BD-362 and BD-206's KA-FLU-05 child sit upstream of BD-212. | §12.3: "Object (`fpline-assay`)" over `GasComposition`, `FluidCard`, `AdmittedLaw` and `EosReceipt`. §42.3: "`fpline-assay` \| K \| Assay (liquids) \| thermo, eos \| 7 \| M3". §56.4: WP-22 "Assay; `fpline-eos`"; WP-25 "Linepack (liquids), Assay". Live chain: BD-212 → BD-209 → BD-206 → BD-362. | 1 | R | Group I. |
| BDF9-58 | P8 §57.5 BD-206 row | The title says "the `fs-gerg` donation PR is opened" with no condition, against OPEN-SUB-6's local-incubation default. | §55.6: "Eligible `fs-gerg` … submissions under OPEN-SUB-6. Local incubation is the default (§56.5)". P5 §41.6: "Pending applicable approval, retain the qualified local implementation with no submission." | 2 | N | Import record (L6-06), and the plan-level text is consistent. The live BD-206 title already reads "subject to OPEN-SUB-6". **Part B:** BD-169 (`fpl-bd-169-38g`) still quotes "and the `fs-gerg` donation PR is opened". |
| BDF9-59 | P8 §55.6, P7 §52.3 | A "BD-205 watch child" owns standing stages, but a child of BD-205 sits inside the M3 closure. | §55.6: "not members of GATE-DLV-03 … the scheduled non-gating owner, a BD-205 watch child: GATE-FSIM-DRIFT (`standing/report` …) and GATE-FSIM-RECONV (`standing/trigger`, M4 earliest)". | 3 | N | Already ruled: BDF-127 ("a scheduled non-gating drift/reconvergence owner"; keep cadence-only stages outside the closures). The wiring belongs to M3 decomposition (L6-06, L7-03), and GATE-GATE-01 checks it there. The live tracker has no parent-child links, so nothing holds BD-205 today. |
| BDF9-60 | P8 §55.6 Deliverables | "`fpline-eos`, shipped at M1" overstates §42.3's "isolated, unqualified clean-room attempt". | §55.6: "`fpline-eos`, shipped at M1, qualifies at GATE-EOS-NIST." P5 §41: "the clean-room `fpline-eos` port ships at M1 with no frankensim edge [DESIGN]". | 4 | N | The same sentence places qualification later, and the owning Part says "ships at M1" too. Not changed. |
| BDF9-61 | P7 §52.3 GATE-CAP-01 ✖, P8 §55.7 | The ✖ fallback "posted indexes of customers required" predates C-27, which already makes the posted index the primary 549B route. §55.7 says "ladders need parent disclosures". | §52.3 ✖: "> 50% off by > 3 yr unexplained kills the 549B-only ladder; posted indexes of customers required". Milestone cell: "M1 pilot on a keyless posted 284.13(c) index of customers of Form 549B scope". §55.7: "That ladder is killed, and ladders need parent disclosures." B3 is the source: "(then EBB indices of customers are required)". | 6 | R | Group J. |
| BDF9-62 | P8 §57.5 BD-220 row | The row's dependencies lack BD-218, though §28.5 requires `aqc_` links. | Row: "WP-27 \| BD-216, BD-214, BD-157". The live edge `fpl-bd-220-ukce` → `fpl-bd-218-3ci8` exists. | 7 | N | Import record (L6-06). Both beads are WP-27, so no §56 map or firewall text changes. |
| BDF9-63 | P3a §12.10 (125) | The 125 description reads as if a wrong component order or reciprocal rule is refused only across families. INV-FLU-08 makes them binding errors within one family too. | Pre-fix: "A parameter card of one EOS family, or with a wrong component order or reciprocal rule, offered to another family's law (§12.4)." INV-FLU-08: "binds to exactly one EOS family and version, with its component ordering and its symmetry or reciprocal rule … Cards never cross families". The round-5 P-09 case, reusing β for the swapped order, is within one family. BD-207 already tests wrong order → 125. | 8 | M | It now reads: "A parameter card offered to another EOS family's law, or a card whose component ordering or symmetry/reciprocal rule does not match its own family's binding (§12.4; INV-FLU-08)." A correct swap under β_ji = 1/β_ij (KA-FLU-06) stays legal. **Lead request:** mirror the description into REGISTRIES §1.3's row 125. |
| BDF9-64 | P3a §12.8, §12.15 | "At least one law goes upstream by M3" and "the first law donation" read as unconditional, against the OPEN-SUB-6 local-incubation default. | Pre-fix §12.8: "At least one law goes upstream by M3, qualified under D-28." Pre-fix §12.15: "the first law donation, qualified under D-28 (§12.8)". OPEN-SUB-6: "Will the owner authorize each contribution lane …" with default "Incubate locally … With no authorized opening there is no expiry clock". GATE-UPSTREAM-01 is `cond:OPEN-SUB-6`. B4: "[TARGET] At least one law upstream by M3." | 9 | M | L6-03 says that an owner-gated item is never written as a decision already taken. §12.8 now reads: "Where OPEN-SUB-6 authorizes the lane, at least one law qualified under D-28 is offered upstream by M3 [TARGET, B4]; otherwise the qualified local implementation stays, with no submission and no clock (§41.6)." §12.15 adds "where OPEN-SUB-6 authorizes it … local incubation by default, §41.6". |
| BDF9-65 | P7 §52.3 GATE-NET-RECON-01, P3a §11.15 | The gate row drops the error-model qualifier that its owning row carries. | P3a §11.15: "Each county within ±0.5 mi where scopes match and the error model supports that bound, or flagged `conflicted`". Pre-fix §52.3: "Each county within ±0.5 mi where scopes match, or flagged `conflicted`". | 10 | M | The §52.3 row now carries the owner's qualifier. |
| BDF9-66 | P7 §52.3 GATE-GIRTH-KAT-01 stage, P8 §55.6 BD-211 children | "Outside hard M3 acceptance" is used for record-class acceptance rows and for non-members. (reported) | §55.6's acceptance table lists "GATE-HYD-T6, GATE-HYD-DLP, GATE-HYD-CAL (each `M3/viking`, class `record`)" and then said "These named-system records stay outside hard M3 acceptance where C-29 says so". §52.3 said "`cond:OPEN-SAFE-2`, outside hard M3 acceptance" for a stage that §55.6 lists among those "not members of GATE-DLV-03". C-29: "missing partner data does not block M3". | 11 | M | Membership was already settled (BDF-137). §52.3 now says "outside M3 acceptance", like its neighbouring rows. §55.6 now says: "The three `M3/viking` stages are class `record`: M3 needs each stage's typed record, not a pass (§51.10), and missing partner data does not block M3 (C-29)." P3a §13.20's "separately from hard M3 acceptance" names the named-system lanes and stands. |
| BDF9-67 | P7 §52.3 GATE-HYD-CAL | "M3 onward, per system" has no Alliance stage or producer. (reported) | Milestone cell: "M3 onward, per system", with fallback "Intraday and named hydraulic outputs `ModelledUncalibrated`". Only "Stage `GATE-HYD-CAL/M3/viking` \| BD-211 child \| `record`" exists. | 12 | N | A claim gate with a registered fallback. No §55.7 row or §13.20 M4 line requires an Alliance calibration, and §51.10 keys only the stages a milestone requires (BDF-125 assigned Viking's). **Part B:** BD-223 (`fpl-bd-223-5nd4`) lists "BD-217 (Alliance leg, M4)" as if registered. It should say that no Alliance stage exists and the fallback holds. |
| BDF9-68 | P3a §§13.3, 13.10, P5 §42.3 | `QualityParcel` and `MixingCard` live in `fpline-hydro`, but they serve liquids batches, and `fpline-liquids` has no hydro dependency. | §13.3: "`QualityParcel` (`fpline-hydro`) … One parcel engine serves gas quality and liquids batches" and "without a liquids-to-hydro crate edge". §13.10: "`fpline-hydro` carries a `MixingCard` … for Batch's cut decisions and transmix". §42.3: "`fpline-liquids` \| E \| Linepack (liquids) \| numerics, assay, formats". | 13 | R | Group I. BDF-154 moved only `BatchParcel` and `EventWindow`. |
| BDF9-69 | P3a §13.14 (prototype evidence) | 0.02–0.06 s per sim-day is 6.0×10⁴–1.8×10⁵ sim-days/h, not 5.5×10⁴. | Pre-fix: "R2 at 0.02–0.06 s per sim-day in Python on one core, that is 5.5×10⁴–1.8×10⁵ sim-days/h". 3,600/0.06 = 60,000 and 3,600/0.02 = 180,000. B1 line 397 prints the same pair. B1's headline (line 30) is "about 5.5×10⁴ simulated gas days per wall-hour at dt = 30 min", which is about 0.065 s per sim-day. | 14 | M | The row now gives 6.0×10⁴–1.8×10⁵ and names B1's 5.5×10⁴ measured headline separately. It is a non-binding prototype figure, and no gate or statistics rule reads it (GATE-PHYS-THRU's budget is derived separately). |
| BDF9-70 | P4 §30.10, P7 §52.3 GATE-GYM-THRU-01 | "Its stated target" points to per-tier targets that no section states. | P4: "Each tier meets its stated target with ≥ 2× audit headroom". §52.3: "Each tier meets its target with ≥ 2× audit headroom \| M3". §30.3 and §30.5 give only GATE-PHYS-THRU's budget. | 15 | R | Group K. BDF-137 set only the class. |
| BDF9-71 | P6 §50.10, P7 §52.3 KA-DATA-11 | §50.10 assigns BD-211 a KA-DATA-11 replay with no stage. (reported) | P6: "scoped replay verifying that designation follows the frozen roster order (`KA-DATA-11`, BD-211)". §52.3: "M1 … (BD-123; OPEN-024)". §55.4: "a separate `odr_` on the existing owner-decision rail … BD-123 and BD-211 keep the roster proof apart". | 16 | N | Already ruled: BDF-091. The replay is evidence inside the owner-gated `odr_` (L6-03), with no designation by default, and no milestone consumes it as a stage. |
| BDF9-72 | P8 §§55.7–55.9, P7 §52.3 GATE-WF-01, GATE-COUP-03 | §55.8 omits the M5 GATE-WF-01 producer children that §52.3 and §57.5 require. (reported) | GATE-WF-01: "Each milestone from M2 (… per-milestone producer child at M3–M6 decomposition), class `pass`". §57.5 BD-223: "apply the same decomposition stage mapping to GATE-WF-01 at M3, M5 and M6". §55.6 and §55.7 have producer-children rows, and §55.8 and §55.9 had none. **Found during verification:** GATE-COUP-03 reads "Each milestone (M0 BD-105, M1 BD-183, M2 BD-237; later producers at decomposition), class `pass`". §55.6 lists it (BDF-123), but §55.7–55.9 did not. | 17 | M | §55.8 gains "**M5 producer children (before BD-226).** GATE-WF-01 and GATE-COUP-03, both class `pass` …". §55.9 gains an "M6 producer children (before BD-231)" row for both gates. §55.7's M4 row adds GATE-COUP-03. This mirrors BDF-123's M3 fix. BD-216 already "feeds BD-223's M4 GATE-COUP-03 producer". |
| BDF9-73 | P8 §55.8 | The operator lane (BD-225) is listed under "Acceptance gates", but §55.10 keeps it out of every closure. (reported) | Pre-fix: "**Acceptance gates.** … - **The operator lane (BD-225).** GATE-OT-01 passes before any byte arrives." §55.10: "No WP-28 bead in any acceptance closure". §57.5 BD-226: "BD-225 stays outside the milestone closure in every approval state". | 18 | M | The lane is now a separate "**Outside acceptance (§55.10).**" paragraph: "The operator lane (BD-225, WP-28) is in no acceptance closure in any approval state; BD-226 records its disposition under `cond:OPEN-OPERATOR-SHADOW`." Its two existing sentences follow unchanged. |
| BDF9-74 | P8 §55.9 BD-230 row, §56.5 | "After 90 days" leaves the deadline instant unassigned, while §52.3 and §41.6 give the expiry to the fallback. | Pre-fix §55.9: "unmerged after 90 days follows KILL-DONATE". Pre-fix §56.5: "still unmerged after 90 days". §52.3: "At expiry … record `fallback-shipped`". §41.6: "If … the deadline expires unmerged, record the KILL-DONATE disposition". §55.9's own preceding clause is "still before its 90-day deadline records `pending`". | 19 | M | Both now say "at its 90-day deadline", which matches §52.3's "At expiry". BDF-142 settled pending against adverse, not the instant. |
| BDF9-75 | P7 §52.3 GATE-GYM-NULL-01, P4 §34.3 | The pass rule is narrower than its owner. | Pre-fix §52.3: "All four scored before a task enters the leaderboard;". §34.3: "A task enters the leaderboard, or any private ranked release, only after …". | 20 | M | Now "… enters the leaderboard or any private ranked release (§34.3);". No statistic changes (L6-02). BDF-113 ruled only the pilot and rank-admission split. |
| BDF9-76 | P8 §55.7 BD-222 row | The row omits KA-CON-03's M4 LDS-environment leg. | §52.3 KA-CON-03: "M1, the closed-form oracles (BD-168); the LDS environment that runs them is M4 (BD-222)". §57.5 BD-222: "KA-CON-03's oracles in the LDS environment". The pre-fix §55.7 gate cell lists GATE-CRYO-01, KA-CRYO-01, GATE-HOOP-LDS-01 and KA-CAP-06, without KA-CON-03. | 21 | M | KA-CON-03 now appears with "(M4 leg: its oracles in the LDS environment; the closed-form oracles stay BD-168's M1 stage)". This is the BDF-126 pattern. |
| BDF9-77 | P7 §52.3 GATE-MKT-03 | The row does not say that its M4 `cond:OPEN-MKT-3` stage is in the program lane, though its producer BD-249 is WP-31. (reported) | Pre-fix milestone cell: "M4, class `cond:OPEN-MKT-3`; M6 program stage … (BD-261), program lane (P8 §55.12; outside every GATE-DLV closure)". §57.5: BD-249 is "WP-31", listed under "M4 · Program lane (WP-31; outside every GATE-DLV closure)". §55.12 X-04: "BD-249, BD-261". | 22 | M | It now reads "M4, class `cond:OPEN-MKT-3` (BD-249); M6 … (BD-261); both stages program lane (…)". This keeps L6-04's rule that no WP-31 bead enters a GATE-DLV closure. |
| BDF9-78 | P7 §52.3 GATE-BLOW-01, P3c §24.8 | The row omits the owner's "gas rupture booked as `released`" fixture. (reported) | P3c §24.8: "… a split of recovered, flared and vented mass, a gas rupture booked as `released`, and a leak found outside the balance interval". The pre-fix §52.3 row lacks the rupture case. | 23 | M | The fixture is restored in the §52.3 input cell. BDF-130 and BDF-151 ruled ownership only. |
| BDF9-79 | P3a §13.19, P7 §52.3 GATE-CMP-RESP-01 | The two rows name different OPENs for real-system scope, while OPEN-HYD-8 splits it three ways. (reported) | Pre-fix P3a: "(OPEN-OPERATOR-SHADOW)". Pre-fix P7: "(OPEN-HYD-8)". OPEN-HYD-8: "OPEN-GYM-17 qualifies transport and OPEN-OPERATOR-SHADOW governs operator perturbations". GATE-GYM-RESPONSE-01: "OPEN-GYM-17 for transport, OPEN-HYD-8 for hydraulic station evidence and OPEN-OPERATOR-SHADOW for actual operator perturbations". | 24 | M | Both rows now carry GATE-GYM-RESPONSE-01's three-trigger wording. This applies BDF-167, adopted under L6-01: "list all three with distinct triggers". |
| BDF9-80 | P7 §52.3 KA-STOR-02, P3b §20.5 | The row lacks §20.5's terminal-inventory, pre-price commitment and competing-holder cases. | §20.5: "KA-STOR-02, a two-period intrinsic LP whose value is spread × min(capacity, ratchets), exact, with fixed terminal inventory, plus a two-branch commitment made before the price is seen and competing holders at a field limit [TARGET]". Pre-fix §52.3 input: "Two-period LP". | 25 | M | The input cell now lists the three cases (§20.5). The pass rule is unchanged. |
| BDF9-81 | P7 §52.3 KA-STOR-03, P3b §§20.2, 20.5 | The M4 class is ambiguous (the ✖ concerns M6 rungs), and "the aggregate request refuses" names no code. (reported) | Pass cell: "Exact; the aggregate request refuses; a question needing a higher rung … refuses (FPLINE-REF-230)". Milestone: "M4 (BD-222); S2 and R2 at M6 …". ✖: "S2 withheld for a storage type that cannot reproduce …". §20.2: two ratchet-feasible requests of 0.25 Bcf/d against 0.244 Bcf/d of S1 deliverability. REGISTRIES 775 `RatchetExceeded` means "above the ratchet". §51.10: M3 and M4 use `pass` for their mandatory synthetic scope. | 26 | R | Group J. |
| BDF9-82 | P7 §52.3 GATE-GYM-RESPONSE-01, P8 §55.12 X-02 | The M4 stage names no producer. B09 also reads "(BD-242)" as contradicting "outside every GATE-DLV closure". | Milestone cell: "M3 synthetic fixture, planned outside M3 acceptance (BD-246); M4 with GATE-CMP-RESP-01 (BD-242) before any `TRK-SCHED-01` fuel-response claim; the planner M4–M5; program lane (P8 §55.12; outside every GATE-DLV closure)". X-02's beads are BD-246 and BD-263. | 27 | R | The contradiction is not real: "(BD-242)" names the producer of GATE-CMP-RESP-01, a separate M4 acceptance gate. The real gap is the missing producer. Group K. |

## Class-M quoter audit

The audit read the exported titles, descriptions, acceptance criteria, notes and design fields in
`.beads/issues.jsonl` (358 issues, SHA-256 `070b1257326a24065218c9635799cf8de34660ba2c0d69aefcf4ba96a5b364b2` at audit
time; the export changed during this round because another integrator edits beads). This register changed no bead.
The next polishing round, or the lead's Part B pass, refreshes the beads listed here. A bead that already carries the
controlling wording is named separately.

| Fix | Beads carrying the old text or a copied old requirement |
|---|---|
| BDF9-03 | BD-019 (`fpl-bd-019-dn2`) copies "A flag-content hit is 307, and in gym reports the same table yields 618", and its fixture `accusation` gives "SYS-GAS-2 is over-earning." the code 307. That is a non-flag phrase, so the code is 618. BD-173 (`fpl-bd-173-wr0g`) says "hits are 307 (618 in gym reports)". BD-083 (`fpl-bd-083-rrh`), BD-084 (`fpl-bd-084-94j`) and BD-085 (`fpl-bd-085-7kg`) say "FPLINE-REF-307 for flag content, else the INV-RB-02 row" and name no code for the row: 618. BD-254 (`fpl-bd-254-qanl`) only shares the table and stays correct. |
| BDF9-11 | None needs a refresh. BD-039 (`fpl-bd-039-lrq`) already tests the exact 4.125426 and keeps 4.12663 as the seeded reproduction case. BD-193 (`fpl-bd-193-8giq`) already calls 4.127, 4.971 and 6.016 "the pinned Monte Carlo means" and should add the exact 4.125, 4.964 and 6.015 when next refreshed. |
| BDF9-12 | BD-224 (`fpl-bd-224-24ci`, M5) copies the old GATE-REG-01 row, "Every quoted span verbatim at its edition". BD-066 (`fpl-bd-066-x6l`) already applies the normalised match. |
| BDF9-20 | BD-088 (`fpl-bd-088-5fg`) and BD-098 (`fpl-bd-098-re3`) hedge "where `verbs.toml` registers that §8.8 read verb for M0". At M0 they read BD-033's typed results through the library, as their fallback already says. BD-033 (`fpl-bd-033-6sc`) says "all class `read`, all modes; §8.8" and should add the M1 CLI milestone. BD-112 (`fpl-bd-112-ouz`) is M1 and is consistent. |
| BDF9-22 | BD-122 (`fpl-bd-122-ez3`) repeats "retained minus (fuel + LAUF) lies within ±0.65 MMDth for Northern Border (NBPL, …), Gas Transmission Northwest … and Alliance" with no year scope. BD-162 (`fpl-bd-162-im07`) and BD-184 (`fpl-bd-184-v6sm`) copy "NBPL, GTN and Alliance … within ±0.65 MMDth". Their refresh waits for BDF9-23's ruling. |
| BDF9-25 | BD-129 (`fpl-bd-129-8ek`) already says "it is no longer first; Appendix D.9's 'still first' is flagged for lead review". Remove the flag. |
| BDF9-26 | BD-133 (`fpl-bd-133-zcd`) already treats −0.322, +0.666 and 0.893 as "display roundings only" and tests exact rationals. |
| BDF9-27 | BD-033 (`fpl-bd-033-6sc`) copies "the refund is the balance paid" and separately reproduces $5,751,441.17 "through the payment date". State the B + A convention. BD-126 (`fpl-bd-126-nsk`) already says that only B + A reproduces 8-A. |
| BDF9-28 | BD-184 (`fpl-bd-184-v6sm`) copies "rebuild at display precision, else `undecidable`". BD-119 (`fpl-bd-119-mix`) already has "`match`, a covered `mismatch` … (which fails the stage), or `undecidable`". BD-315 (`fpl-bd-315-mzc4`) is consistent. |
| BDF9-29 | BD-088 (`fpl-bd-088-5fg`) copies "position-event stakes are ≥ 3× operations capture for > 70% of 10 gas and 5 crude pipelines". BD-233 (`fpl-bd-233-fzuy`) still opens with "If position events carry at least 3× … for more than 70% of the pipelines, the build order stands", although its notes carry BDF-092. BD-184 and BD-433 (`fpl-bd-433-cdgx`) already use the bounds. |
| BDF9-33 | BD-113 (`fpl-bd-113-mbh`) already lists `gate decision register`, `manifold trial register` and `survey slot register`. Confirm that it also has `survey pack-state register` and `gym advisory register`. BD-102 (`fpl-bd-102-3rw`) says "admin and reserved record verbs off MCP" and stays correct. |
| BDF9-34 | None located. BD-147 (`fpl-bd-147-ckh`) holds the unowned §30.9 session verbs and should assign them to §44.5's enrolment, play and audit clusters. |
| BDF9-37 | None located for "(`pkt_` or `cbr_`)". BD-132 (`fpl-bd-132-y3q`) implements the verb and should bind `pkt_` and `cbr_` trials (for BD-134's GATE-RB-02 and GATE-CBR-03) as well as `fid_`/`red_`. |
| BDF9-41 | None. BD-032 (`fpl-bd-032-fqv`) already states "between `Measured` and …". |
| BDF9-43 | None. |
| BDF9-51 | BD-160 (`fpl-bd-160-fm1`) says "Fallback: the EPSQ verb refuses" and "the EPSQ verb refused". Name `gasday nomination prepare`'s EPSQ. |
| BDF9-56 | None located for "exists". BD-235 (`fpl-bd-235-4ik6`) already checks eligible evidence. |
| BDF9-63 | BD-206 (`fpl-bd-206-mrcx`) and BD-207 (`fpl-bd-207-9iv8`) say "a card of one family offered to another family's law refuses", and BD-362 (`fpl-bd-362-k277`) glosses 125 as "a card of one EOS family offered to another". Each should add the within-family ordering and reciprocal-rule case. BD-207 already tests wrong order → 125. |
| BDF9-64 | None located. |
| BDF9-65 | BD-208 (`fpl-bd-208-d7zw`) copies "where scopes match, or flagged `conflicted`" in its gate table. |
| BDF9-66 | BD-211 (`fpl-bd-211-xvb0`) quotes "These named-system records stay outside hard M3 acceptance where C-29 says so". BD-215 (`fpl-bd-215-24on`) and BD-164 (`fpl-bd-164-nxc6`) also use "outside hard M3 acceptance". |
| BDF9-69 | BD-210 (`fpl-bd-210-79bq`) copies "5.5×10⁴–1.8×10⁵ sim-days/h". |
| BDF9-72 | BD-226 (`fpl-bd-226-keq3`) says "§55.8 does not list the M5 GATE-WF-01 stage", which is now stale. BD-223 (`fpl-bd-223-5nd4`), BD-226 and BD-231 (`fpl-bd-231-3i9t`) name GATE-COUP-03 only for M2 (BD-237), and each should add its milestone's GATE-COUP-03 producer child. BD-216 (`fpl-bd-216-hdyq`) already feeds "BD-223's M4 GATE-COUP-03 producer". |
| BDF9-73 | None. |
| BDF9-74 | BD-169 (`fpl-bd-169-38g`), BD-206 (`fpl-bd-206-mrcx`), BD-207 (`fpl-bd-207-9iv8`, three places), BD-219 (`fpl-bd-219-514n`) and BD-230 (`fpl-bd-230-i1gm`, its owning-rows cell) say "after 90 days". |
| BDF9-75 | None. BD-187 (`fpl-bd-187-n2oa`) already has "or any private ranked release". |
| BDF9-76 | None located. BD-222's §57.5 row already names KA-CON-03's LDS oracles. |
| BDF9-77 | None. |
| BDF9-78 | None. |
| BDF9-79 | BD-242 (`fpl-bd-242-xpdl`) copies one of the two single-OPEN forms. |
| BDF9-80 | BD-223 (`fpl-bd-223-5nd4`) says "KA-STOR-02 (two-period LP exact spread × min(capacity, ratchets))", and BD-222's (`fpl-bd-222-0n26`) gate table copies the old input cell. BD-222's fixture list already has "with fixed terminal inve[ntory]". |

## Open rulings

Each group below collects closely related class-R items. Each recommendation follows the standing rulings:

- statistics stay frozen (L6-02);
- owner decisions stay owner-gated, with their defaults (L6-03);
- M0–M2 changes are additive, and the §55.10 and §57.6 firewalls hold (L6-04);
- refusal codes and verb words are reused, and no new verb word is proposed (L6-05);
- bead work goes to the bead-actions file (L6-06).

None of the recommendations below touches a BD-107, BD-184 or BD-204 closure exclusion or puts a WP-31 bead into a
GATE-DLV closure.

### Group A · Decision procedures for three M0 checks (BDF9-05, BDF9-06, BDF9-13)

The plan states each rule but gives no procedure that a static check can decide. B01 and B03 each propose one.

**Options.**

1. **Ratify the bead procedures as one [DESIGN] sentence each** in the owning section:
   - §42.3 L-1: the "Depends on" column is the allow-list for each resolved `BuildProfile` graph, wildcards included.
     Every boundary contract's "no crate edge" is a deny row that `xtask check-layers` also checks on the resolved
     graph (BD-003).
   - §38's GATE-UNITS-01 bullet: `xtask check-claims` rejects every bare `f64` in a public K/E signature unless the
     parameter is on a registered exemption list with a reason, such as a dimensionless ratio (BD-007).
   - §39.8 and §22.10: the normalisation is `ws-collapse-v1`. It works on XML text content, with entities decoded and
     markup removed. Each run of Unicode White_Space becomes one U+0020, the ends are trimmed, and nothing else is
     normalised (BD-066).
2. **Leave the procedures to the beads** as implementation design, with no plan text.
3. **State only that each check must be decidable** and carry a registered exemption list, without fixing the
   procedure.

**Recommendation: option 1.**

- Each sentence makes an M0 check decidable without relaxing it. Deny-by-default and whitespace-only normalisation are
  the strictest readings of the current text (L6-04).
- No code, verb or format changes.

**Bead consequences.** BD-003 (`fpl-bd-003-sws`), BD-007 (`fpl-bd-007-t7t`) and BD-066 (`fpl-bd-066-x6l`) cite the
plan sentence in place of their `[DESIGN, proposed at polish PR4]` labels.

### Group B · Registry and format gaps (BDF9-07, BDF9-30, BDF9-39)

**BDF9-07 · What `cause` is.**

1. **A registry relation only.** §7.6 reads "Parents, a registry relation that BD-036's validator checks (not a row
   column; L8-06)". P3d's 510 carries the FA-REF-nnn code in the refusal object's existing `evidence[]`.
2. **A runtime field.** Add an optional `cause` to §44.2's refusal object. That changes FMT-ENV-1, so it needs N and
   N−1 readers and an ADR.
3. **Both** the relation and the runtime field.

**Recommendation: option 1.** It changes no format (L6-05, L8-06) and reuses `evidence[]`. BD-214 (`fpl-bd-214-mbqa`,
M3) then says "preserved in `evidence[]`". BD-036 (`fpl-bd-036-013`) and BD-018 (`fpl-bd-018-5jv`) already keep the
relation outside the row.

**BDF9-30 · The code for a missing or mismatched agreement determinant.**

1. **Reuse codes.** A missing determinant is 201 `NoClaimInDomain`. A determinant from another agreement, scope or
   support is 103 `SupportMismatch`.
2. **A new §19 code** from the free range 712–719, mirrored into REGISTRIES by the lead.
3. **Reuse 700 `ChargeNotOnFile`** for both.

**Recommendation: option 1** (L6-05). Add one clause each to §19.9's and §52.3's KA-TRF-01 text. BD-126
(`fpl-bd-126-nsk`) tests both codes.

**BDF9-39 · The key scope for a packet on a filer with no `SYS-` slot.**

1. **Reuse the §28 respondent scope**, which §44.4 already lists. The subject is the `rsc_` screen. Add a `pkt` row to
   the key-family register: "Respondent or `SYS-` slot, with the `rsc_` screen; tcoord the filing period".
2. **Add a `CID-` scope family** to the grammar.
3. **Key only packets for slot filers**, and leave other screens unkeyed.

**Recommendation: option 1.** The grammar is unchanged, and the register row is additive. BD-044 (`fpl-bd-044-osi`)
registers the row. BD-092 (`fpl-bd-092-ypt`) uses it for the M0 internal drafts and BD-131 (`fpl-bd-131-j1c`) for the
M1 roster.

### Group C · M1 retention evidence (BDF9-23, BDF9-38)

**BDF9-23 · Alliance 2021 in KA-MEAS-03's cohort.** After BDF9-22, the FACT says that Alliance's 2021 retention is
filed under the retained-LAUF element and would give −0.73 MMDth.

1. **Report it as a non-comparable case.** The frozen E104 manifest records Alliance 2021 with its pinned residual
   and the cause "filed under the retained-LAUF element". It reports the case separately, outside the claimed
   reproduction. The ±0.65 MMDth bound applies unchanged to NBPL and GTN 2021–2025 and to Alliance 2022–2025, which
   C088 verifies.
2. **Keep Alliance 2021 in the claimed set.** KA-MEAS-03 then fails unless a re-tagging is independently qualified.
3. **Re-tag Alliance 2021** by combining the retained-LAUF and retained-for-fuel elements. The plan has no such
   reconstruction rule.

**Recommendation: option 1.**

- The manifest pins each case's "Form 2 p.520 vintage and row", and Alliance 2021's retention sits in a different
  element. So it is not a "complete comparable case" under the existing rule.
- Reporting it apart applies the rule and relaxes nothing (L6-04).
- §14.16, §52.3 and §55.4 gain a short scope clause. BD-122 (`fpl-bd-122-ez3`) pins the exception. BD-162
  (`fpl-bd-162-im07`) and BD-184 (`fpl-bd-184-v6sm`) copy the scope.

**BDF9-38 · The M1 retained-versus-used census and class.**

1. **A new M1 oracle bead.** An independent M1 census for retained versus used is frozen before the M1 replay by an
   oracle bead independent of BD-121 and BD-131. The stage `KA-MEAS-05/M1/retained-used` has class `pass` on
   classification, as at M0, with typed unsupported dispositions where a comparison is infeasible.
2. **An M1 increment of BD-300.** BD-300 is M0 and its scope is cross-schedule and CER, so this would mix milestones in
   one oracle.
3. **Class `record` with no independent census.** This contradicts §51.3: "never regenerated from the candidate".

**Recommendation: option 1.**

- It adds an oracle producer and a stage key at M1, which L6-04 permits.
- It matches BDF-058 and BDF-065's M0 pattern.
- PR5 creates the WP-12 oracle bead under L6-06 (an M1 child is allowed), and BD-131 depends on it.
- §52.3's KA-MEAS-05 row names the M1 census owner and class.

### Group D · Where the lead's M0 diagnosis is recorded (BDF9-19)

1. **Use the existing verb.** The lead records the B5 T-0 diagnosis and the remediation decision with
   `gate decision register --decision resume --cite <gtr_>… --reason <text>`. BD-310 implements it, and §44.3 already
   allows it while BD-107 is open. BD-108 keeps only the final `continue` review after BD-107 and cites those records.
   §52.3 and §55.3 say "the lead records … through `gate decision register` (BD-310) while M0 is open". They no
   longer say that BD-108 records it.
2. **Remove the BD-108 → BD-107 edge** so that BD-108 can act while M0 is open. §57.7 rule 2 needs proof that the
   edge is wrong, and the continue decision does need BD-107's receipt.
3. **Split BD-108** into a stop-and-diagnosis child and a continue child.

**Recommendation: option 1.**

- It reuses the verb and the decision word `resume` (L6-05).
- It changes no edge and keeps L6-07 group 3's immediate stop.
- BD-310 (`fpl-bd-310-orpr`) covers `resume` with a diagnosis reason, and BD-108 (`fpl-bd-108-k320`) cites it.

### Group E · Gym crate boundaries (BDF9-45, BDF9-47)

**BDF9-45 · Where `TrackCard` lives.**

1. **Move the schema to `fpline-gym-contract`** (M1, layer K), and let `fpline-gym-shadow` fill track cards from M2.
2. **Host it in `fpline-gym-world` at M1** as an interim (BD-159's proposal).
3. **Run TRK-TUTOR-01 at M1 without a card.** The task list reads registry rows, and the card arrives at M2.

**Recommendation: option 1.**

- The frozen gym contract v0 is the M1 schema home (D-12), and no crate is added.
- §37.3 then reads: "The `TrackCard` schema lives in `fpline-gym-contract`; `fpline-gym-shadow` fills track cards from
  M2."
- BD-146 (`fpl-bd-146-v18`) adds the schema. BD-159 (`fpl-bd-159-hc0`) drops its interim host.

**BDF9-47 · Direct or transitive dependency for GATE-CORE-14.**

1. **Transitive.** The resolved dependency closure of `fpline-hydro`, `fpline-prover` and the Shadow generator,
   `fpline-gym-world` included, excludes `fpline-authz`. Token-bearing staging in `fpline-gym-world` holds only opaque
   `tok_` references and core's `EffectDigest`. Verification stays in `fpline-authz`, behind the service.
2. **Direct only.** This is weaker, because `fpline-authz` stays reachable through `fpline-gym-world`.

**Recommendation: option 1.**

- D-06 says "W has no authority argument". L-1 already checks resolved graphs. The transitive reading is the stricter
  one (L6-04).
- BD-153 (`fpl-bd-153-rxk`) checks the closure, and BD-003 (`fpl-bd-003-sws`) adds the rule.
- BD-149 (`fpl-bd-149-e8u`) passes opaque references into `fpline-gym-world`.

### Group F · Frozen measurement definitions (BDF9-16, BDF9-36)

**BDF9-16 · GATE-NET-XWALK-01's thin and empty deciles.**

1. **Record only.** Open an OPEN in the GATE-GYM-STATREV-01 family (lead-numbered) on minimum bin support and empty-bin
   treatment, with the record-only default:
   - each decile reports its support and a report-only interval (BD-073's Wilson 95% interval);
   - the ±0.05 rule and the ≥ 100-link floor apply unchanged to every decile with support;
   - an empty decile is reported as unsupported and claims nothing.
2. **Set a minimum bin support or a pooled rule now.** This is a statistics change, frozen by L6-02.
3. **Raise the audit floor above 100 links.** This changes a pass-rule input, so it needs a lead decision.

**Recommendation: option 1.** No rule changes, and the interval has no acceptance authority. BD-073 (`fpl-bd-073-7rk`)
keeps its interval labelled report-only.

**BDF9-36 · IW-10's two metrics.**

1. **Keep both, under two names.** §7.7's refusal recovery (within three calls, 0.8 target) is IW-10's governed metric.
   §33.8's measure is renamed "first-fix success", a reported gym conduct count with its definition unchanged.
   App. C's fold row stays as history.
2. **Align §33.8 to the three-call definition.** This changes a §33 gym measure, frozen by L6-02.
3. **Align §7.7 to first-fix success.** This weakens a target.

**Recommendation: option 1.** It is a naming fix with no definition change. BD-201 (`fpl-bd-201-gr9q`) keeps refusal
recovery. The §33.8 conduct-count producer reports first-fix success under its new name.

### Group G · Anchor heads across lanes (BDF9-42)

1. **Lane-scoped rendering.** The served envelope carries FMT-ANCHOR-1's `(seq, digest)` heads only for contexts the
   caller may see in full.
   - For a context shared across lanes (CELL-QUAR, CELL-AUD), it carries an opaque per-lane commitment that binds the
     full head without revealing `seq`.
   - The full anchor stays in the authority log for authorized replay.
   - GATE-DIFF-02 adds a fixture comparing two lanes' served anchors across walled appends.
2. **Per-lane sequence numbering** inside the shared contexts. This is a §39.2 storage change.
3. **Accept the residual signal** and defer it to GATE-WALL-01 at M4. This weakens INV-SUB-32 at M1.

**Recommendation: option 1.**

- It is additive at M1 (L6-04) and keeps INV-SUB-32.
- It changes the served form of a durable format, so it needs a §39 FMT note with N and N−1 readers and an ADR
  (L6-05).
- BD-026 (`fpl-bd-026-r6j`) renders the scoped anchor, and BD-027 (`fpl-bd-027-vlm`) serves the same.
- BD-432 (`fpl-bd-432-fmmo`) tests it. Its current test detects the leak but cannot fix it.

### Group H · M1 acceptance membership (BDF9-53)

1. **Register explicit membership** (§51.10 `required_by`), with the class each row's own fallback implies, and list
   the rows in §55.4:
   - KA-SUB-13: `pass` ("Commit blocked"; BD-160);
   - KILL-MCP: `kill` (✖, stdio fallback; BD-113);
   - GATE-GYM-RESUME-01: `record` ("Uninterrupted campaigns only"; BD-328);
   - GATE-CBR-01's M1 gym-company stage: `record` ("Brief not published"; BD-173);
   - GATE-QST-02: `record` (every milestone);
   - GATE-OSN-REGIME's M1 collection: `record`, with the denominator registered (BD-132);
   - GATE-CORE-13's "M1 toy" stage: `record`, with an M1 producer named at decomposition, because BD-193 is M2;
   - GATE-CAP-01's M1 pilot: outside M1 acceptance (BD-141: "not gating until M4").
2. **Treat all of them as standing stages** outside M1 membership, and say so in §55.4.
3. **Make all of them `pass` members.**

**Recommendation: option 1.**

- It adds membership that the rows' own milestone and fallback cells already imply, and relaxes nothing.
- §19.10's "GATE-CBR-01 to -03 gate M2" refers to the public stage, so it stands.
- BD-184 (`fpl-bd-184-v6sm`) carries the stage map. B07 already added rows for GATE-GYM-RESUME-01 (BD-328), the
  GATE-CBR-01 M1 stage (BD-173) and GATE-CORE-13.
- PR5 names GATE-CORE-13's M1 producer.

### Group I · M3 crate placement for gas-assay objects and parcel behaviour (BDF9-57, BDF9-68)

**BDF9-57 · Where the gas slice of `fpline-assay` ships.**

1. **WP-22 ships it at M3.** WP-22 ships the gas slice of `fpline-assay`: the §12.3 objects, the §12.4 law-resolution
   check and the §12.5 heating-value law. WP-25 adds the liquid laws.
   - §42.3's cell "Assay (liquids)" becomes "Assay (gas objects and law resolution, WP-22; liquids, WP-25)".
   - §56.4's WP-22 cell "Assay; `fpline-eos`" becomes "Assay; `fpline-eos`, `-assay` (gas objects and law
     resolution, M3)".
2. **Move the gas objects into `fpline-eos` or `fpline-formats`.** This rewrites §12.3's object header and §42.3's
   budget.
3. **A BD-212 child ships the slice early.** This inverts WP-25's place downstream of WP-24.

**Recommendation: option 1.**

- It is additive and all M3. No crate is added, and no firewall changes.
- BD-362 (`fpl-bd-362-k277`) owns the slice and the check. Because the crate depends on `thermo`, BD-362 needs an edge
  to BD-205 (`fpl-bd-205-auk8`) or to its thermo child. The edge is acyclic, because BD-205 depends only on BD-170 and
  BD-204.
- BD-206's (`fpl-bd-206-mrcx`) KA-FLU-05 child consumes the slice.
- BD-212 (`fpl-bd-212-tma2`) keeps only the liquid laws.

**BDF9-68 · Where `MixingCard` and `QualityParcel` live.**

1. **Move `MixingCard` to `fpline-liquids`,** and keep `QualityParcel` as the gas-quality parcel in `fpline-hydro`.
   §13.3's "One parcel engine serves gas quality and liquids batches" becomes "one parcel scheme per lane". Liquids use
   the neutral `BatchParcel` in `fpline-formats` (BDF-154).
2. **Put a shared engine in `fpline-numerics`.** This changes a frankensim leaf's scope.
3. **Add a one-way liquids → hydro edge.** This contradicts BDF-154 and §13.3's "without a liquids-to-hydro crate
   edge".

**Recommendation: option 1.**

- It completes BDF-154's neutral-type split, and no edge is added.
- BD-212 (`fpl-bd-212-tma2`) owns `MixingCard` and drops "carrying the parcel engine's `QualityParcel` and `MixingCard`
  behaviours".
- BD-209 (`fpl-bd-209-1hqm`) removes `MixingCard` from its handoff list.

### Group J · M4 fallback and refusal wording (BDF9-61, BDF9-81)

**BDF9-61 · The GATE-CAP-01 kill fallback.**

1. **Adopt §55.7's wording in §52.3.** The ✖ becomes "kills the 549B-only ladder; a ladder claim then needs the
   parent's contract-life disclosure, and archived indexes enter only through `GATE-CAP-01/M4/archive`". That stage
   is already registered in §52.3 and §55.7.
2. **Keep the B3 wording and change §55.7 instead.** After C-27 this is circular, because the posted index already
   supplies the 549B scope. Read as archive history, it routes a kill through OPEN-EBB-HARVEST and WP-06, against
   §55.10.
3. **The kill withdraws the ladder** with a typed withheld claim and no replacement.

**Recommendation: option 1.**

- The 50%, 3 yr, 70% and ±1.5 yr thresholds are unchanged, and no WP-06 path opens.
- BD-216 (`fpl-bd-216-hdyq`) and BD-223 (`fpl-bd-223-5nd4`) quote the old ✖ text and take the new one.

**BDF9-81 · KA-STOR-03's M4 class and its aggregate refusal code.**

- **Class.** Register `pass` for the M4 stage under §51.10 ("M3 and M4 use `pass` for their mandatory synthetic
  scope"). The ✖ belongs to the M6 S2/R2 stage, BD-255 (`fpl-bd-255-5s0n`) and BD-379 (`fpl-bd-379-i6lf`), both
  WP-31. This is a structural part, so it applies under L6-02.
- **Code options:**
  1. **Reuse 131 `InfeasibleBoundary`** ("Infeasible boundary set; returns an infeasibility certificate", §13). The
     certificate names the S1 deliverability bound that the two ratchet-feasible requests jointly exceed. B09's
     verifier also said Gasday uses 131 for undeliverable nominations. This register could not confirm that. The
     drafts use 131 only in P3a's deliverability answer (D-15) and the §13 table.
  2. **Reuse 170 `StorageInventoryBreach`.** A poor fit, because the bound is a rate, not an inventory.
  3. **Keep 775 `RatchetExceeded`.** Wrong, because each request is within its own ratchet.

**Recommendation: class `pass` at M4, and code option 1** (L6-05).

- The pass cell reads "the aggregate request refuses (FPLINE-REF-131, certificate naming the S1 deliverability
  bound)".
- §20.5's "of S1 deliverability, which refuses" gains "(FPLINE-REF-131)".
- BD-222 (`fpl-bd-222-0n26`) changes 775 to 131. BD-223 (`fpl-bd-223-5nd4`) changes the class from `kill` to `pass`.
  BD-255 and BD-379 name the code.

### Group K · Stage targets and producers at M3–M4 (BDF9-70, BDF9-82)

**BDF9-70 · GATE-GYM-THRU-01's per-tier targets.** This is a performance threshold, not a frozen statistic.

1. **Freeze the targets before measuring.** Freeze each tier's sim-days-per-run-hour target in the stage scope before
   the first measurement, with its derivation from the campaign design and §30.5's preregistered core-hour cap.
   §30.10 and §52.3 then say "its frozen target".
2. **Set numeric targets now.** This invents numbers that no source supports.
3. **Demote `M3/tier` to `record`.** This weakens an M3 class that BDF-137 set.

**Recommendation: option 1.** BD-213 (`fpl-bd-213-i1xj`) promotes its C3 [DESIGN] item, which says "The plan states no
numeric per-tier target, so C3 freezes each tier's sim-days-per-run-hour target". BD-215 (`fpl-bd-215-24on`) checks
that the frozen record exists.

**BDF9-82 · GATE-GYM-RESPONSE-01's M4 producer.**

1. **A BD-246 child, in the program lane.** A BD-246 (`fpl-bd-246-ku2f`, WP-31) child, fixed at M4 decomposition
   (L7-03), produces the stage. BD-221 reads it only as a claim precondition for `TRK-SCHED-01`, with no edge.
   - The milestone cell reads "M4 stage (BD-246 child, fixed at M4 decomposition), read together with
     GATE-CMP-RESP-01 (BD-242, M4 acceptance) before any `TRK-SCHED-01` fuel-response claim".
2. **BD-263 produces it.** A poor fit, because BD-263 is the M5 planner.
3. **A BD-221 child produces it.** That puts a program-lane stage inside GATE-DLV-04's closure, against §55.12 and
   L6-04.

**Recommendation: option 1.** BD-246 gains the M4 child at decomposition. BD-221, BD-223 and BD-242 are unchanged.

## Lead requests

1. **REGISTRIES §1.3, row 618 (BDF9-03).** Widen the description to "the unified wording registry (G-GYM-WORD, INV-RB-02),
   any context class", and keep the owner, Part IV. If the lead wants 618 kept gym-only, revert BDF9-03 and make it
   class R.
2. **REGISTRIES §1.3, row 125 (BDF9-63).** Mirror P3a §12.10's new description: "A parameter card offered to another EOS
   family's law, or a card whose component ordering or symmetry/reciprocal rule does not match its own family's
   binding (§12.4; INV-FLU-08)".
3. **OPEN-DLV-1 (BDF9-04, already ruled as BDF7-24).** The sentence "The `fpline-fa-bridge` dependency on `fpline-books`
   starts with the M2–M3 bridge proper (§42.3)" still reads against §42.3's "no `fpline-books` edge" and L6-07 group 7.
   This register did not edit it. A one-line fix needs the lead's authorization.
4. **A STATREV-family OPEN number (Group F, BDF9-16)**, if the lead adopts the record-only default.
5. **An ADR (Group G, BDF9-42)**, if the lead adopts lane-scoped anchor rendering. It changes the served form of a
   durable format.
6. **Reassembly.** `COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md` (SHA-256
   `99683d9a0c57e69e3f66ce482631395fe2f4e90910ed96cd6a879aa5a6ad32cd`) predates L8-07 and these fixes. It still says
   "all 268 codes", the cause of BDF9-01's five reports. Reassemble it from the drafts.
7. **Part B notes.** BDF9-10 (BD-012 owns the dotted `WorldId` text form) and BDF9-52 (which bead authors the neutral
   `fpline-formats` allocation contract and FMT-CURTAIL-1) need Part B rulings. Other bead actions are in the
   Disposition column and the quoter audit.

No new refusal code, verb word or record prefix is requested. Every recommendation reuses an existing one.

## Verification

Edited Parts, all outside Appendix H:

| Part | Sections edited | Entries |
|---|---|---|
| P0 | §0.3 | BDF9-43 |
| P2 | §6.5, §8.4, §8.8 | BDF9-03, -27, -20 |
| P3a | §12.8, §12.10, §12.15, §13.14, §13.19, §14.10 | BDF9-64, -63, -69, -79, -22 |
| P3b | §19.8.4, §19.8.8 | BDF9-03, -37 |
| P3d | §26 KA-DEC-02 | BDF9-26 |
| P4 | §30.9, §33.7 | BDF9-34, -11 |
| P5 | §44.3, §44.5 | BDF9-37, -33 |
| P7 | §52.3 (GATE-REG-01, KA-RB-GAS, KA-SCHED-02, KA-LIQ-03, GATE-NET-RECON-01, GATE-GIRTH-KAT-01, GATE-GYM-NULL-01, GATE-MKT-03, GATE-BLOW-01, GATE-CMP-RESP-01, KA-STOR-02), §54.4 OPEN-CORE-12 | BDF9-12, -28, -51, -65, -66, -75, -77, -78, -79, -80, -41 |
| P8 | §55.3, §55.4 (BD-119 and BD-233 rows), §55.5, §55.6 (BD-211 children), §55.7 (M4 producer children and BD-222 rows), §55.8, §55.9 (M6 producer row and BD-230 row), §56.5 | BDF9-20, -28, -29, -56, -66, -72, -76, -73, -74 |
| P9 | App. D.0, D.9 | BDF9-26, -25 |

- **Untouched.** P1, P3c and P6 are unchanged. So are P9 Appendix H, `planning/PLAN_SPINE.md`, every
  `PLAN_SPINE_D_*.md` and `planning/draft/REGISTRIES.md`. No bead was edited.
- **Method.** Every edit was an exact-string replacement whose old text occurred exactly once, located by section and
  content and never by line number. Pre-edit copies of all 13 drafts were kept outside the project for the diff
  check.
- **plan_lint.** The final run of `python3 planning/tools/plan_lint.py planning/draft/P*.md --quiet` gives 0 errors and
  22 warnings, FPIPE 9 and 13 per-file NUM-UNLABELLED summaries (5,425 unlabelled numerals). It loads 272 canonical
  codes. This is the same as the baseline.
- **Bead export.** `.beads/issues.jsonl` holds 358 issues. Its SHA-256 at audit time was
  `070b1257326a24065218c9635799cf8de34660ba2c0d69aefcf4ba96a5b364b2`. It changed during the round because Part B
  edits beads, and this register did not write to it.
- **Assembled plan.** `COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md` is unchanged (SHA-256
  `99683d9a…ad32cd`), so it needs reassembly (lead request 6).
- **Stray files.** The project root holds stray numerically named files (for example `009`, `165` and `185`). Bare
  shell redirects in an earlier session created them. This round left them untouched, because AGENTS.md forbids
  deletion.
