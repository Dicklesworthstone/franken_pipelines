## 25. Ledger: accounting through franken_accounting, and the metric engine

Crates [DESIGN; all Cx-free under D-27; §42]: `fpline-books` (layer K: the regulated-utility domain pack
and the metric engine) and `fpline-fa-bridge` (layer V: the outbox key grammar, the money-only shadow executor, the
FA envelope codec and the slot automaton, B4 D-10). The outbox intent itself is the neutral money-only FMT-OUTBOX-1
record in S0, so neither crate imports the other (§25.9; L6-07). The subprocess transport runs in
`fpline-service`, one of the 8 Cx crates. The satellite workspace `fpline-fa-conformance` embeds FA only for
FA-ACC-style tests (B4 D-3). The CLI noun is `books` (ADR-LEAD-03). `fpline-ledger` and the noun `log` are
Trench's authority log (D-27, D-29), never the accounting books.

### 25.1 Purpose and the questions Ledger answers

Ledger turns the operating and commercial record of a pipeline company into books: a FERC regulatory book, a GAAP
layer, a tax layer and a management book. It then computes the metrics that owners, lenders, regulators and
investors read. It does this through franken_accounting (FA) and never by keeping its own authoritative balances.

Reader questions are rows of `registries/questions.toml` (IW-03), each with a recipe of registered verbs that stops
at the first `prepare` or `record` step and returns it as a typed `next_action` (§44.3), a golden envelope on
`FIX-SIM-1` or `FIX-PUB-1`, and a milestone [DESIGN]:

| Q-id | Reader | Question | Recipe | M |
|---|---|---|---|---|
| Q-FA-01 | Gym agent | "What did {month} cost, on which basis, and which certificate do I cite?" | `books trial-balance show` → `books trial-balance explain` | M1 |
| Q-FA-02 | Rate filer | "What are plant, depreciation reserve, ADIT and regulatory assets as known at {cutoff}?" | take an `anc_` first (FPLINE-REF-208 otherwise) → `books trial-balance show --as-of <anc_>` | M2 |
| Q-FA-03 | Controller | "Which close tasks and slots for {period} are open or refused?" | `books close status` → `books slot show` | M1 |
| Q-FA-04 | Investor, lender | "What are EBITDA, DCF, coverage and leverage under {definition}, reconciled?" | `books metric run` → `books metric-bridge run` | M1 |
| Q-FA-05 | Gym scorer | "Which numbers may enter a score?" | `books book list` (basis_state) → §25.12 rule | M2 |

**Doctrine** [DESIGN unless marked], restated from mining's Bullion (MP §21.1):
1. **FA is the only book of record for money; Trench and D-24 own domain state.** Commercial, quantity and
   regulatory state, with deterministic close and correction replay, live in Trench and the D-24 projection (D-30).
   Until the bridge is certified (M2–M3, D-30), shadow folds are labelled `ShadowUncertified`.
2. **franken_pipelines owns estimates; FA owns the mechanical record.** Each money-moving estimate (cost of service,
   AFUDC, group depreciation, ADIT, ARO, imbalance valuation, fuel trackers, refund provisions; R5 §D.1) enters FA
   as a certified computation document (`Workpaper`) on the entry it supports.
3. **No second posting universe.** Volumes stay in Prover (§14) and Linepack (§13); FA is money-only until it ships
   energy and liquid units (R5 F-1). Physical detail reaches FA only as Merkle-folded summaries (§25.6).
4. **Judgment stays with humans.** [FACT] FA "never silently applies a judgment" (R5 §A.3). So ASC 980
   applicability, AFUDC inputs, depreciation rates, capitalize-versus-expense, lease identification and each
   regulatory asset's probability of recovery are versioned policy objects with named approvers.
5. **Agents prepare; humans or sealed approver personas authorize.** Agents use FA's Agent profile on drafts only;
   trunk promotion is by a Preparer or Production principal, or by the sealed approver ensemble in Gym mode (D-01).
6. **Ledger sits beside Ratebase, not under it** (D-11, B5 §8.1). Ratebase reads *real* filings with its own exact
   local ledger; Ledger books a *simulated* company (or, from M5, a partner's). Both call the same `cos()` (§19) and
   metric definitions (§25.7). Ratebase never depends on FA (the D-12 firewall). Each Ratebase release has its own
   product receipt, GATE-RB-05 (§52.3), whose dependency closure holds no Ledger, shadow-executor, FA or gym bead.
   A shadow-book defect therefore never withholds a qualified Ratebase release. Platform acceptance (GATE-DLV-00…06,
   §55.1) stays a separate, cumulative record (§52.5 C-39; §25.15).
7. **Books never change cash or physics** (the D-06 analogue). An accounting choice changes what is reported and,
   through rate filings, what is recoverable; never the cash, hydraulics or sealed hazards the gym scores.

### 25.2 FA facts that shape this design

| # | Fact | Source | Consequence |
|---|---|---|---|
| 1 | FA's unit registry has 13 rows: USD, EUR, GBP, JPY, CHF, CAD, AUD, KWD, BTC, ETH, SHARE, HOUR, EACH. No Dth, Mcf or bbl. | [FACT] E079; R5 §B.5 | Money-only legs; volumes in Prover (doctrine 3) |
| 2 | Rate documents are FX-only (`fa-cli/src/fx.rs:26`). | [FACT] R5 §C.4 | Commodity valuation is a pack Workpaper |
| 3 | Canon multiplies only by integer literals (`fa-canon/src/parse.rs:4–16`). | [FACT] R5 §B.9 | Canon does account determination only; the pack computes amounts |
| 4 | Depreciation schedules are per-asset straight-line (`fa-cli/src/asset.rs:23`). | [FACT] R5 §C.3 | FERC group depreciation is a pack computation (§25.4.1) |
| 5 | `RegulatoryForm` is a closed enum of FFIEC 041 and FR Y-9C; there are no FERC forms or FERC XBRL taxonomy. | [FACT] R5 §B.10 | Stamp renders FERC forms (§28); FA holds custom StatementDefinitions |
| 6 | `AdjustmentLayer` books and `recon book-to-book` exist at the CLI; cross-book basis layers are still listed as remaining. | [FACT] R5 §B.10 | GAAP and tax are layers over the FERC book, treated as partial (§25.3) |
| 7 | Consolidation is single-book and posts nothing; cross-book consolidation is `fa-76hy`. | [FACT] R5 §B.10 | Holdco and MLP roll-ups are pack computations citing certificates |
| 8 | Per-post cost measured by mining **in a debug build**: t(n) = 0.118 s + 1.07 ms × n, n the entries already in the book (118 ms rising to 439 ms over 300 posts). FA-ACC-09's 10⁵ entries at p99 ≤ 2 s is a target envelope, not a measured capacity. | [FACT] R5 §C.5 (M:4296); MOR C010 | The certified-episode budget of §25.6 is [HYP] until a release-build measurement |
| 9 | FA's README qualification status is RED (verified at `46e48c36102d`); 0 of 20 SLOs are active. | [FACT] E036; R5 §C.1; MOR C010 | No M0–M2 deliverable depends on FA (D-12) |
| 10 | FA pins asupersync `=0.5.0` at `78b64636e` and fgdb at an accounting backport line still on 0.5.0; fa-mcp takes fastmcp_rust `=0.5.0`. Reaching 0.7.0 needs three repos to move: fgdb, fastmcp_rust (or dropping it from FA's graph), then FA. | [FACT] E043, E079; MOR C099, C108 | Subprocess and outbox only; embedding only in the satellite workspace. "Structural for 24–36 months" is a forecast [HYP], re-checked at every FA pin bump |
| 11 | The repository contains no "FERC", "ASC 980", "regulatory asset" or "AFUDC". | [FACT] R5 §A.6; MOR C010 | Every regulated-utility rule lives in `fpline-books` |
| 12 | Entry identity is derived: vid(Entry) = H("fa:vid:entry:v1" ‖ book ‖ principal_scope ‖ idempotency_key). | [FACT] R5 §B.3 | A duplicate key is a point conflict; the outbox is idempotent by construction |

These are sibling facts read on 2026-11-27 (R5 at FA `86f817fa`; E079 at `b91345bc59`). Under the plan's hygiene
rule they become `stale` after 30 days and must be re-read before any gate relies on them (§0.7 rule 5).

### 25.3 The books: FERC regulatory book, GAAP and tax layers, and the bridge between them

**Topology** [DESIGN, after R5 §D.8]. One FA book per regulated legal entity per basis. Each interstate pipeline
company is normally its own FERC respondent, so the respondent is the natural book boundary.

| Book (`bk_`) | FA mode | Chart | Holds | Why this shape |
|---|---|---|---|---|
| FERC regulatory | Full book, `gaap = Statutory` | 18 CFR Part 201 (gas) or Part 352 (oil), imported as a file | The jurisdictional book of record. Rate base, Form 2/6 and Page 700 derive from it. | FERC books are what rates are set on; GAAP is the derived view |
| GAAP | `AdjustmentLayer(of: FERC)` | Same leaves plus layer accounts | Only reason-coded differences from the FERC book | Holding a full second GAAP book would double the entries (§25.6 budget) and hide the bridge |
| Tax | `AdjustmentLayer(of: FERC)` | Tax-basis plant and deferrals | MACRS and bonus depreciation, Schedule M-3 reason codes, the inputs to ADIT | The M-1/M-3 bridge is FA's `recon book-to-book` |
| Management | Full book | FERC leaves plus segment and project tags | DCF definitions, segment views, maintenance versus growth tags | Non-GAAP definitions must not touch the statutory books |
| Consolidation group | Computed in the pack, citing member certificates | — | Holdco or MLP roll-up, NCI, eliminations | FA cannot consolidate across books yet (§25.2 row 7) |

A gas pipeline and its affiliated storage or gathering companies are separate legal entities. When they share USD
and one calendar, they MAY share one multi-entity FERC book with `legal_entity` as the balancing dimension. FA then
enforces the balance law per (unit, entity) (R5 §B.2). `registries/books.toml` maps (respondent CID, legal entity,
basis) to a book [DESIGN].

**The regulatory chart** [FACT, eCFR Title 18 versioner, current to 2026-11-25, parts 201 and 352, accessed
2026-11-27]. Part 201 is the "Uniform System of Accounts Prescribed for Natural Gas Companies Subject to the
Provisions of the Natural Gas Act"; Part 352 is the "Uniform Systems of Accounts Prescribed for Oil Pipeline
Companies Subject to the Provisions of the Interstate Commerce Act". Accounts relied on, each checked in that text:

| Group | Part 201 (gas) accounts | Part 352 (oil) accounts |
|---|---|---|
| Plant | 101 Gas plant in service; 106 Completed construction not classified; 107 CWIP; 108 Accumulated provision for depreciation; 114/115 Gas plant acquisition adjustments and their amortization; transmission plant 365.1 Land and land rights, 365.2 Rights-of-way, 366 Structures, 367 Mains, 368 Compressor station equipment, 369 Measuring and regulating station equipment | 30 Carrier property; 31 Accrued depreciation—carrier property; 34 Noncarrier property |
| Gas or oil inventory | 117.1 Base gas; 117.2 System balancing gas; 117.3 Gas stored in reservoirs and pipelines—noncurrent; 117.4 Gas owed to system gas | 33 Operating oil supply |
| Regulatory | 182.3 Other regulatory assets; 254 Other regulatory liabilities; 407.3 Regulatory debits; 407.4 Regulatory credits; 186 Miscellaneous deferred debits | (verify per carrier) |
| Taxes | 190 ADIT (asset); 281, 282, 283 ADIT (liabilities); 410.1, 411.1 deferred-tax provisions | 64 Accumulated deferred income tax liabilities; 671 Provision for deferred taxes |
| ARO | 230 Asset retirement obligations; 403.1 Depreciation expense for asset retirement costs; 411.10 Accretion expense; General Instruction 24 | ARO costs excluded from cost of removal (Definitions) |
| Refunds | 229 Accumulated provision for rate refunds; 496 Provision for rate refunds | (verify) |
| AFUDC | 419.1 Allowance for other funds used during construction; 432 Allowance for borrowed funds used during construction—Credit | (verify) |
| Revenue and O&M | 495 Other gas revenues; transmission O&M 850–867, including 854 Gas for compressor station fuel and 858 Transmission and compression of gas by others; A&G from 920 | 600 Operating revenues; 610 Operating expenses |
| Investments | 123.1 Investment in subsidiary companies; 418.1 Equity in earnings of subsidiary companies | — |

Rows marked "(verify)" are not load-bearing until a fixture uses them, and a fixture that uses one MUST first cite
the eCFR paragraph (G-FA-6).

FA account codes are free text of ≤64 characters, so "117.1" is legal; contra accounts such as 108 are created
with their intended normal balance; the partition lint stops an unmapped account vanishing from a statement [FACT,
R5 §E.2]. **Dimensions** [DESIGN, R5 §E.2]. `region` = system > zone > segment; `cost_center` = function (transmission,
storage, gathering, A&G); `project` = AFE or work order (CWIP and AFUDC); `product` = service (FT, IT, PAL,
storage); `segment` = ASC 280 segment; `department` = compressor station or district; `party` = shippers, OBA
counterparties, co-owners and affiliates. FA's `fund` and `grant` dimensions are never used, because they drive
fund-balance closing (R5 §E.2). Points (`PT-`) and contracts (`CTR-`) are high-cardinality keys: they live in the
Merkle-folded detail (§25.6), never as FA dimensions.

**The bridge between bases.** [DESIGN] For every GAAP line g, the layer identity is exact:

  GAAP(g, t) = Σ_{a ∈ map(g)} FERC(a, t) + Σ_{k} Δ_k(g, t)

where each Δ_k is a layer entry carrying one reason code from `registries/basis_reasons.toml`:

| Reason code | Difference | Typical sign in GAAP |
|---|---|---|
| `ASC980-NotApplied` | A regulatory asset or liability that GAAP does not recognize because ASC 980 does not apply to the entity | Removes 182.3/254 balances |
| `AFUDC-EquityVsCapInt` | AFUDC equity (419.1) is kept under ASC 980; without ASC 980 GAAP reverses it and books ASC 835-20 capitalized interest | Lowers plant and income |
| `CostOfRemovalReclass` | Accumulated non-legal removal costs held in 108 are a regulatory liability under GAAP | Moves 108 to a liability |
| `AcqAdjVsPushdown` | FERC original cost with 114/115 against GAAP ASC 805 push-down | Raises GAAP plant and goodwill |
| `LeaseClassification` | ASC 842 right-of-use asset and lease liability presentation | Gross-up |
| `TaxBasis` (tax layer) | MACRS and bonus depreciation against book depreciation | Drives ADIT |

A FERC-to-GAAP difference without a reason code is refused (INV-FA-03, FPLINE-REF-514). The alternative, letting a
residual line absorb unexplained differences, was rejected: that residual would be a plug, which FA's balance law
already forbids for single books (R5 §B.4).

### 25.4 The regulated-utility domain pack (`fpline-books`)

Each part computes an amount, cites its policy and evidence documents, and posts through an existing FA intent.
FA records; it does not compute (R5 §E.0 class EXT-PACK). Before `fpline-books` ships at M1, parts 1–2 run only in
the M0 neutral KA harness of §25.15.

| # | Part | Pack computes | FA intent | Policy object (`pol_`) and evidence |
|---|---|---|---|---|
| 1 | Group depreciation | provision per FERC plant account and month | `PostEntry` (Adjusting), one multi-leg entry per book-month | depreciation-study rates, effective from each rate case |
| 2 | AFUDC | borrowed and equity rates per year; accrual per project and month | `PostEntry`, legs on 107 / 432 / 419.1 | rate inputs; the last allowed ROE document |
| 3 | Regulatory assets and liabilities | deferrals, amortization schedules, probability-of-recovery flags | `PostEntry`, `Reclass` | `Asc980Applicability`; the order or tariff clause that creates each item |
| 4 | ARO | per obligation: estimability and recognition state; layers, accretion, revisions (§25.4.4) | `PostEntry` with `EstimateChange` | legal-obligation register; `AroRecognition` policy; credit-adjusted risk-free rate document |
| 5 | ADIT and excess ADIT | temporary differences × enacted rate; excess-ADIT regulatory liability; amortization | `PostEntry` in the FERC book and the tax layer | tax-rate documents; normalization method |
| 6 | Rate refunds | provision on revenue collected subject to refund; interest | `Accrue` with `EstimateChange` true-ups; party open items on 229 | the §4 suspension order; refund-interest rate (18 CFR 154.501, E099) |
| 7 | Fuel and LAUF trackers | over- or under-retained Dth from Prover, valued at a cited index price | `PostEntry` to 182.3 or 254 | tariff tracker clause; index price document |
| 8 | Imbalance cashout | cashout amounts by tier | `RecordInvoice` / `RecordBill`; `Tiered` allocation | tariff cashout section |
| 9 | ASC 606 revenue | reservation (ratable), usage, IT, PAL; MVC deficiency and make-up rights | `RecordInvoice`; contract-liability open items with party | contract documents; the breakage estimate |
| 10 | ASC 842 leases | lease identification; ROU and liability schedules | `PostEntry` | lease-identification memo |
| 11 | Integrity spend | capitalize-versus-expense split | `PostEntry`, monitored by FA Lantern `expense.capitalization` | FERC's 2005 guidance on pipeline assessment costs (docket AI05-1, R5 "verify") |
| 12 | Equity method and undivided interests | investee pickup; co-owner allocation | `PostEntry`; `Allocate` with ownership weights | `OWNS{pct}` valid time; investee certificates |
| 13 | MLP partner capital | net income allocation by class; IDR splits | `Allocate` with the `Tiered` law | partnership agreement |
| 14 | Holdco consolidation | eliminations, NCI | pack computation citing member certificates | ownership graph |

#### 25.4.1 Group depreciation

FERC regulated plant is depreciated by group or composite rates, not per asset [FACT, R5 §E.2]. The pack computes,
for plant account a, rate version v(t) and month m:

  Dep(a, m) = ρ(a, v(m)) / 12 × B̄(a, m),   B̄(a, m) = ½ [B(a, start of m) + B(a, end of m)]

where ρ is the annual rate from the depreciation-study document in force, and B is the plant balance folded from
certified FA rows. [DESIGN] A retirement credits plant and debits 108 at original cost with no gain or loss;
removal cost and salvage flow through 108 (negative net salvage is part of ρ); a rate change is prospective from the
rate-case effective date; the GAAP layer reclassifies accumulated non-legal removal cost to a regulatory liability.

Example [ILLUS]: account 367 Mains with an average balance of $500,000,000 and ρ = 2.5%/yr gives a monthly
provision of $1,041,666.67 under the HalfEven law at cents. A $2,000,000 retirement posts Dr 108 / Cr 367 for
$2,000,000, and its $300,000 removal cost posts Dr 108 / Cr cash.

#### 25.4.2 AFUDC

[FACT, 18 CFR Part 201, Gas Plant Instruction 3(17), eCFR current to 2026-11-25.] AFUDC "includes the net cost for the
period of construction of borrowed funds used for construction purposes and a reasonable rate on other funds". The
instruction defines the elements: S average short-term debt, s its rate, D long-term debt, d its rate, P preferred
stock, p its rate, C common equity, c its rate, and W the average CWIP balance less asset retirement costs. "The rates
shall be determined annually." The common-equity rate is "the rate granted common equity in the last rate proceeding",
or else the average earned over the preceding three years. No AFUDC accrues on abandoned projects. FERC allocates
short-term debt to CWIP first and applies the long-term debt and equity weights only to the remaining CWIP
[FACT, Dominion Energy Transmission, Inc., 173 FERC ¶ 61,248 (2020), ¶77].

For W > 0, use σ = min(S/W, 1) in the rate calculation [DESIGN].

  Aᵢ = s·σ + (1 − σ)·d·D/(D+P+C)
  Aₑ = (1 − σ)·[p·P/(D+P+C) + c·C/(D+P+C)]

If S ≥ W > 0, return Aᵢ = s and Aₑ = 0 without evaluating the remaining-capital fractions. When W = 0, return zero
accrual on both legs without computing a rate.

Postings [DESIGN] debit 107 by `project` and credit 432 for borrowed funds and 419.1 for other funds. Accrual
stops for any portion ready for service (Instruction 3(17), note). The pack refuses AFUDC on any CWIP whose
`ExpansionOption` is in a `Cancelled` regime state (§27.5), and on CWIP that has sat without a construction
milestone for longer than the policy's cessation window (FPLINE-REF-517). Under GAAP without ASC 980, the layer
reverses AFUDC equity and books ASC 835-20 capitalized interest.

Example [ILLUS]: S = $20M, s = 5%, W = $100M, D = $600M, d = 5.5%, P = 0, C = $400M, c = 12%. Then S/W = 0.2,
Aᵢ = 0.010 + 0.0264 = 3.64%, and Aₑ = 0.8 × 0.048 = 3.84%. On $100M of average CWIP the monthly accrual is
$303,333.33 borrowed and $320,000.00 equity. With S = $120M and W still $100M, Aᵢ = 5.00% and Aₑ = 0%, so the accrual
is $416,666.67 to 432 and zero to 419.1. With W = 0 there is no accrual. KA-FA-01 covers these cases.

#### 25.4.3 Regulatory assets and liabilities (ASC 980)

[FACT, Part 201 Definition 31.] Regulatory assets and liabilities "result from rate actions of regulatory agencies"
and arise from items that would have entered net income in one period "but for it being probable" that they will
be included in rates in a different period. Account 182.3 holds "regulatory-created assets, not includible in other
accounts, resulting from the ratemaking actions of regulatory agencies".

[DESIGN] Each regulatory item is a record `rga_` with fields: `{account (182.3|254|other), origin_lf (the LegalFact
for the order, settlement or tariff clause), amount_basis, amortization (method, start, periods), recovery_state
(Probable | Uncertain | Disallowed), policy_ref, evidence}`. The `recovery_state` is a human judgment recorded by a
named principal; the pack never infers "probable" (doctrine 4). A disallowance (ASC 980-360) moves the item to
expense in the order's period as an Adjusting entry with reason `RegulatoryDirective`. Discontinuing ASC 980 (ASC
980-20) is an FA restatement-style case under dual control, whose rehearsal diff shows the write-off before anything
posts (R5 §B.7). In a non-980 entity's GAAP layer, every `rga_` is reversed by `ASC980-NotApplied`.

#### 25.4.4 ARO

[FACT, Part 201 General Instruction 24.] An ARO is "a liability for the legal obligation associated with the
retirement of a tangible long-lived asset". It is recorded at fair value in account 230, with the asset retirement
cost capitalized to plant and depreciated (403.1), and period changes recognized for "the passage of time" as
accretion (411.10). The obligation arises from "an existing or enacted law, statute, ordinance, or written or oral
contract or by legal construction of a contract under the doctrine of promissory estoppel", and the liability "shall
be stated at the fair value of the asset retirement obligation in the period in which the obligation is incurred".
The instruction has no separate estimability clause [FACT, GI 24 A–B, 18 CFR Part 201 as revised 2025-04-01,
govinfo XML, read 2026-11-28].

[FACT, FASB Interpretation No. 47 (issued March 2005) ¶¶3–7 and Appendix A Examples 2–3,
https://storage.fasb.org/aop_FIN47.pdf, read 2026-11-28.] A *conditional* ARO is a legal obligation whose timing
or method of settlement depends on a future event that may or may not be within the entity's control. "The
obligation to perform the asset retirement activity is unconditional even though uncertainty exists about the timing
and (or) method of settlement" (¶3). The liability is recognized when incurred if its fair value can be reasonably
estimated (¶3). Fair value is reasonably estimable when it is embodied in an acquisition price, when an active
transfer market exists, or when there is enough information to apply an expected present value technique (¶4). That
information exists when others (law, regulation or contract) specify the settlement date and method, or when the
settlement date or a range of potential dates, the potential methods and their probabilities can be reasonably
estimated (¶5). The asset's estimated economic life does not by itself fix the settlement date (¶5, footnote 9).
Without that information, the liability is recognized in the first period in which the information becomes
available, and "that fact and the reasons shall be disclosed" (¶6, citing Statement 143 ¶22). The ability to defer
settlement "does not relieve the entity of the obligation" (¶A8). The codified locus, ASC 410-20, was not re-read
(OPEN-FA-8).

[DESIGN, C-10] The pack keeps one obligation record `aro_` per legal obligation, with its layers. Its fields are
orthogonal, and no field is inferred from another:

| Field | Values |
|---|---|
| `legal_obligation` | `Exists{lf_}` (an easement, permit, order, statute or contract) · `None` · `Unresolved{question, review_by}`. Without a legal obligation there is no ARO, whatever management intends |
| `scope` | `SEG-`/`STA-` ranges and the obligated activities (purge and seal, removal, restoration) |
| `timing_method` | a specified date and method · a range of settlement dates and methods with supportable probabilities · `NoSupportableRange{reason}` |
| `fair_value_estimable` | `Estimable{AcquisitionPrice │ ActiveMarket │ ExpectedPresentValue │ SpecifiedByOthers}` · `NotEstimable{reason, review_trigger}` |
| `measurement` | expected present value over `timing_method`; undiscounted estimate; credit-adjusted risk-free rate per layer; `pv`; accretion schedule |
| `recognition` | `NotIncurred` · `Recognized{layers}` · `UnrecognizedNotEstimable` · `Settled` |
| `disclosure` | for `UnrecognizedNotEstimable`: a description of the obligation, the fact that no liability is recognized because fair value cannot be reasonably estimated, the reasons (FIN 47 ¶6, ¶A10) and the reassessment date or event |

Rules [DESIGN]:
- **Uncertain timing is measured, not a reason to skip recognition.** A wide but supportable distribution of dates
  and methods gives `Estimable{ExpectedPresentValue}`. `NotEstimable` needs a reason and a review trigger, such as a
  depletion forecast, a renewal or conversion plan, a depreciation study, an abandonment application or a rate case.
  It never follows only from the absence of a single chosen retirement date (G-FA-7). A long-lived transmission
  system may reach `NotEstimable` when no supportable range of settlement dates exists [HYP; judged per obligation].
  That state records its evidence and disclosure and posts nothing.
- **Recognize once.** An estimable obligation is recognized in the period it is incurred. Otherwise it is recognized
  in the first period the information arrives, at that period's credit-adjusted risk-free rate. An obligation
  embodied in an acquisition price is estimable at acquisition and is recognized as of the acquisition date (FIN 47
  ¶4, footnote 1). Dealroom carries it in the case's valuation (§27.9).
- **Revisions.** Upward revisions, including a narrowing of timing that raises PV, open a new layer at the current
  credit-adjusted risk-free rate. Downward revisions reduce existing layers at their historical rates (R5 F-8).
  Postponing management's decision never derecognizes a recognized obligation.
- **Three balances stay separate:** the ARO liability (230); any regulatory asset or liability for its recovery
  difference (§25.4.3); and removal cost already collected through negative net salvage (108, `CostOfRemovalReclass`).
- **One predicate per basis.** Each book applies the respondent's `AroRecognition` policy object (§25.9). A difference
  between the FERC book and the GAAP layer is a reason-coded layer entry (INV-FA-03; FPLINE-REF-514 otherwise).

Openseason's abandonment records consume the whole record (§27.7). KA-FA-07 tests it (§25.14).

#### 25.4.5 ADIT and excess ADIT

[DESIGN] For each temporary difference k between the FERC book and the tax layer, ADIT_k = τ × (book basis −
tax basis), where τ is the enacted rate document in force. ADIT assets post to 190 and liabilities to 281–283.

When an enacted rate falls (the 2017 TCJA cut the federal rate from 35% to 21%), the remeasured ADIT is lower, and
for a rate-regulated entity the difference becomes a regulatory liability (254) owed to customers rather than
income. Example [ILLUS]: a $400M temporary difference carries $140M of ADIT at 35% and $84M at 21%, so $56M of excess
ADIT moves to 254 before any revenue-requirement gross-up. "Protected" excess ADIT (normalization-rule property)
amortizes under ARAM over the remaining book life. "Unprotected" excess ADIT amortizes as a settlement or order
directs. Both are policy objects.

[FACT V-S] FERC's 2018 Revised Policy Statement (docket PL17-1) stopped MLP-owned pipelines from recovering an income
tax allowance, and the rehearing order and Order No. 849 (164 FERC ¶61,031, 2018; Form 501-G) eliminated ADIT from
their cost of service (search summaries of King & Spalding and Orrick notes, accessed 2026-11-27). [DESIGN] The
pack therefore carries `TaxAllowanceRegime ∈ {Corporate, PassThroughNoAllowance, PassThroughWithAddendum}` per
entity and date. It is a regime state (§27.5), not a constant, because B3 §1 #17 shows the 2018 actions changed rates
by 1.7–10.8% at one sponsor's pipelines [FACT V-P].

#### 25.4.6 Refunds, trackers, cashouts and revenue

- **Rates collected subject to refund** (NGA §4(e): suspension of at most five months, then effective subject to
  refund with interest; [FACT] E091). The pack accrues a refund provision (Dr 496 / Cr 229) per shipper as party
  open items. The final order settles them. Interest follows 18 CFR 154.501 (E099). [DESIGN; BDF-106] Synthetic
  companies use §8.4's synthetic fixture convention only. A production day count and payment boundary stay
  unavailable until independently sourced cases qualify the governing order's convention, due-date trigger and
  applicable calendar (§8.4). Until then the unresolved amount or timing is an exposure Claim carrying its
  uncertainty, and the fixture convention is never promoted to production by default.
- **Fuel and LAUF trackers.** Prover (§14) owns the Dth. The pack values the over- or under-retained balance at a
  cited index price document and defers it to 182.3 or 254 under the tariff's true-up clause. LAUF is never a plug:
  it is an explicit, evidenced item (R5 §E.1 row 30; D-08).
- **ASC 606.** Firm reservation revenue is a stand-ready obligation recognized ratably; usage, IT and PAL are
  recognized as delivered. An MVC deficiency invoice opens a credit open item on a contract-liability leaf (party =
  shipper). Each make-up use settles part of it, and expiry or breakage settles the remainder under a pack estimate.
  The roll-forward is a domain workpaper. FA's open-item lineage [FACT, R5 §E.2] carries it only once that intent
  is a qualified posting class (D-30; §25.5.2).

### 25.5 The FA integration: the outbox and shadow by M1, the bridge at M2–M3

D-30 (`planning/PLAN_SPINE_D_B7_FINAL.md`) fixes the sequence: by M1, an internal money-only outbox and adapter
compiled from approved domain workpapers, with an earlier adapter optional behind the D-12 firewall; then a separately
qualified FA subprocess (`fad`, `fa --json`) in M2–M3 behind INT-FA-PL-001. No M0–M2 acceptance depends on the
subprocess or on FA equivalence. B4 H-B4-11 (bridge from M0) was downgraded and H-B4-12 (shadow first) survived,
restated as "money-only, a subset of FA's intents, executing the outbox" [FACT, B4 §5 verdict table]. A correction is
a new source and workpaper vintage with its own traceable intent (D-30).

#### 25.5.1 The outbox (FMT-OUTBOX-1)

[DESIGN] An outbox document `obx_` is the canonical FA intent, byte for byte what the bridge will later send: the
intent payload in FA's request schema with amounts as strings (`"303333.33 USD"`; FA refuses JSON numbers, R5 §B.9);
evidence references; `effective_date` as a civil date (FA refuses instants, FA-REF-100); a BLAKE3 digest and the
preparer's signature; and the idempotency key in P2 §6.4's world-first grammar (§44.4; family
`fa.<slot_kind>`, with the book in the scope):
`fpline1:<world>:fa.<slot_kind>:<book>:<entity>.<system|zone|contract-class>:PM<yyyy-mm>:g<gen>`. A gym example is
`fpline1:sim.w7kq2ma.3e81c0d9:fa.close-afudc:BK-RC1-FERC:ENT-RC1.SYS-A:PM2027-03:g0`; Shadow uses `shp.<dep>` or
`sho.<dep>.<opid>`. `gen` increments only through a withdrawal or supersession record, so two live Originals for one slot
are impossible. The same key with the same body digest returns the original receipt with `already_prepared`; with
a different body digest it is FPLINE-REF-560 KeyConflict (exit 6), raised as an ALARM. FA's own entry identity stays
H(book ‖ principal_scope ‖ idempotency_key).

#### 25.5.2 The shadow executor (in `fpline-fa-bridge`)

[DESIGN, D-30] The shadow executor folds exactly the supported money `PostEntry` subset that the real bridge
compiles, plus trial-balance and register folds. The §25.4 intent names (`Accrue`, `Reclass`, `RecordInvoice`,
`RecordBill`, `Allocate`) describe upstream workflow candidates: the bridge compiles their supported journal
consequences into that subset and emits a mapping or refusal record for any unsupported operation. Open items,
estimate changes, reversals, replacements and close policy stay in Trench's dated domain workpapers. The shadow
validates balance per unit (USD only) and per legal entity; leaf-only posting and required dimensions; approval and
period predicates (Original refused into Closed; Adjusting into Closed needs one approval; R5 §B.6); and exact
idempotency (a duplicate key is a no-op, a reused key with different bytes is refused). It is the fast-mode book
behind agent observations and the M1–M2 book of every synthetic company, and never authoritative: every fold carries
`basis_state = ShadowUncertified`. Owner value comes from sealed domain state, never from a fold (INV-FA-10).

At M3, BD-214 records the admitted INT-FA-PL-001 subprocess pin and differential or size result, or NOT-RUN
with the unmet prerequisite and the shadow-books disposition (§52.3). Admission of the isolated subprocess uses
its own pin and does not wait for the host's asupersync alignment. Certified episodes still need separate passing
GATE-FA-02 and GATE-FA-03 evidence.

The falsifier of H-B4-12 is that the shadow needs a posting feature FA lacks, which would make it a second GL. That
falsifier becomes INV-FA-02. Any outbox intent outside FA's implemented intent catalog is refused at write time
(FPLINE-REF-511). The alternative, a richer local ledger "until FA catches up", was rejected because it is exactly
the second posting universe that doctrine 3 forbids.

#### 25.5.3 The bridge (`fpline-fa-bridge`)

[DESIGN, restating MP §21.3 and R5 §D.2 for pipelines]
`fad` hosts each book and owns its writer lease; `fpline-service` spawns `fa --json` robot verbs and parses FA's NDJSON
envelope `{v, event, book, coordinate, data, certificate, authority, warnings, next_actions}` and exit codes 0 and 2–8.
If `fad` is unavailable, an operator or scheduled job feeds the same outbox files to `fa post --intent … --dry-run` and
`fa commit --plan …`. [DESIGN] Identical bytes and keys alone do not make that switch safe, because FA's entry identity
also binds book and principal scope (§25.2 row 12). Before dispatch on either path, a durable bridge receipt pins the FA
instance, book, principal scope, intent digest, idempotency key and expected entry identity. The fallback uses that same
destination and principal scope under the writer lease, and an unresolved original dispatch fences the slot on both
paths. Agents reach FA only through `fa-mcp` on drafts, never through the bridge on trunk. FA is pinned by FA revision,
the BLAKE3 of the `fa` and `fad` binaries and the robot schema version, and built in its own workspace on its own pins
(MOR C108).

**The posting-slot automaton** (one token per slot; at most one live Original per slot):

```text
Planned ─prepare─▶ Prepared{workpaper_digest, payload}
  ─import─▶ Imported{doc_oid}               (ImportReceipt; connector franken_pipelines/acctpack, version)
  ─review─▶ Reviewed{attestation_vid}       (independent principal; in Gym, a sealed approver persona)
  ─dry-run─▶ Planned@FA{plan_digest}        (fa post --intent --dry-run --plan-out)
  ─commit─▶ Committed{EntryRef, certificate}  terminal-live
            │ exit 3 or 7 ─▶ Refused{FA-REF-nnn}  (human triage; never auto-modified)
            │ exit 6      ─▶ Replan, or ALARM on KeyConflict 560 (a franken_pipelines bug)
            │ lost outcome ─▶ Indeterminate ─writer-fenced reconciliation─▶ Committed | Planned | Indeterminate
Committed ─recompute differs─▶ Drift ─▶ Replace (open period: Reversal + Replacement at g+1)
                                     └▶ Adjusting EstimateChange (closed period, new slot)
```

**The evidence triple** [DESIGN, R5 §D.3]. Every summary entry cites the pack's `Workpaper` (FA grade
`Generated`), at least one non-self-sourced document (a measurement or shipper-confirmed allocation statement, a
tariff sheet, an order or an invoice), and an independent `Reviewed{against: workpaper_digest}` attestation. In a
gym every document is `Generated`, so until FA ships a simulated-third-party grade (R5 F-9) every certified gym
entry needs a reviewer-persona attestation; FA's rule that an agent approver never shares a model family with the
preparer (R5 §B.13) is enforced by the approver ensemble's roster (§32). Service principals use FA's `Production`
or `Preparer` profiles with caveats (`entities ⊆ respondent`, `accounts ⊆ subtree`, `amount ≤ cap`,
`requires_dry_run`), never `Agent` on trunk.

**Interim postures** (each correct today and still correct after the upstream ask lands):

| Gap (R5 §F) | Interim posture | Switch-over rule |
|---|---|---|
| F-1 balanced Dth/Mcf/bbl units | Money-only legs; volumes authoritative in Prover; quantities in Workpaper rows | From the first open period after FA ships the units; no back-posting |
| F-3 commodity Rate documents | The pack values in-kind gas and cashouts; the index price is a cited document | When FA rates exist, the pack's valuation becomes an oracle cross-check |
| F-4 Canon expressiveness | Canon does account determination only | Rules that reproduce the pack's billing over a golden corpus may replace it |
| F-5 group depreciation | §25.4.1 in the pack; one Adjusting entry per book-month | FA's law becomes primary only after a 3-year fixture matches to the cent |
| F-6, F-7 FERC forms and non-GL inputs | Stamp renders (§28); FA holds dual-approved custom StatementDefinitions | — |
| F-12 simulation clock | No TimeEvidence-driven features in certified episodes; the pack mints reversals explicitly | When a `SimulationClock` grade exists |
| F-13 cross-book consolidation | Pack computation citing member certificates | FA's result becomes primary; the pack's becomes the oracle |

#### 25.5.4 Acceptance: INT-FA-PL-001

INT-FA-PL-001 passes when all of FA-ACC-01 to 13 pass against the pinned FA revision with money-only legs (B4 T-6),
plus six pipeline rows [TARGET]:

| ID | Test | Pass |
|---|---|---|
| FA-ACC-01…13 | As restated in MP §21.3.7: envelope and exits; duplicate batch; same key with different members (exit 6); 128/129/non-folding detail rows; Generated-only evidence refused on trunk; Original into Closed refused (FA-REF-010) and Adjusting accepted; byte-identical replay; bundle → `fa-verify` with a one-byte tamper giving exit 8; scale; unit balance (deferred until F-1); second `fad` refused (FA-REF-018); `fad` killed between dry-run and commit over 1,000 LabRuntime seeds; PostBatch of external summaries | As in MP §21.3.7 |
| FA-ACC-PL-14 | Import the Part 201 chart as a file; then the Part 352 chart | Accepted, or the kill tier below |
| FA-ACC-PL-15 | Every GAAP-layer reason code round-trips through `recon book-to-book` | Exact to the cent |
| FA-ACC-PL-16 | A Page 700 Workpaper attaches to an `IssueStatements` record and replays | Byte-identical |
| FA-ACC-PL-17 | Differential: shadow folds against FA folds on the same outbox, over 50 sampled episodes | Every register equal to the cent |
| FA-ACC-PL-18 | Scale probe at 10³, 10⁴ and 10⁵ entries | p99 ≤ 2 s per post at 10⁴ entries [TARGET, B4 T-6] |
| FA-ACC-PL-19 | Ambiguous commits: a lost reply after durable commit, concurrent recovery, a late commit after timeout, and a fallback with a mismatched principal scope | The exact identity and digest reconcile to the durable entry and certificate. A slot replans only after absence is proved with the previous writer fenced; any other outcome stays Indeterminate or a conflict. Exactly one authorized commit across both paths |

✖ **KILL-FA-SCALE** (B4 D-15): if FA-ACC-PL-18 fails, certified episodes stay at ≤2,500 entries (§25.6) until FA's
FD-FA-16 lands. ✖ **KILL-FA-FIT**: if the chart import is refused, use a management chart with the FERC account as a
mapped dimension (B4 T-6). Never fork FA, and never build a general ledger.

### 25.6 Period-summary posting from the gym, with Merkle-folded detail

**Granularity** [DESIGN]. Daily nominations, scheduled quantities, allocations and meter reads are never posted to
FA. They fail on writer throughput and on the human review that FA-INV-12 requires (R5 §D.2). The gym posts **period
summaries**: per book-month, one entry per slot kind.

**The certified-episode budget.** With t(n) = 0.118 s + 0.00107 s·n (§25.2 row 8), the wall time for N posts is
T(N) ≈ 0.118·N + 0.000535·N² s. Setting T = 3,600 s gives N ≈ 2,486 [FACT about the computation, B4 Q-6; a
planning quickie on debug-build constants]. D-30 keeps a cap of about 2,500 supported FA entries **per certified
episode** as an operational cap pending measured conformance and performance. Because the constants are debug-build
measurements, the cap is [HYP] until FA-ACC-PL-18 measures a release build (MOR C010). A 10-year monthly episode has
120 book-months, so the budget is ≤20 entries per book-month [DESIGN]:

| Slot kinds (one entry each per book-month; each entry ≤32 legs) | Entries |
|---|---|
| Revenue: `rev-firm` (by service and shipper class), `rev-usage` (usage, IT, PAL, surcharges), `cashout` (by tier) | 3 |
| Costs: `om-transmission` (850–867), `om-ag` (A&G), `payroll-accrual` | 3 |
| Close: `close-depr`, `close-afudc`, `close-adit`, `close-advalorem`, `close-tracker`, `close-refund`, `close-regamort`, `close-aro` | 8 |
| Capital and financing: `capex` (into 107), `inservice` (107 → 101/106), `financing` (interest, debt, distributions) | 3 |
| Reserve for corrections (`Replace`, `EstimateChange`) and `extsub` (an external subledger summary posted for another subsystem, such as P3b's fuel summary; §44.4) | ≤3 |
| **Total** | **≤20** |

At 20 entries per month for 120 months, T(2,400) ≈ 3,365 s [FACT about the computation, B4 Q-6]. Shorter episodes
MAY post more finely within the same 2,500-entry ceiling.

**Merkle-folded detail** [DESIGN, after MP §21.3.4]. For each (account, side, dimension tuple) of a summary entry,
the outbox carries one external detail row. The row's `source_digest` is the root of a Merkle Mountain Range over
the Trench content-addressed slice that folds to it: for revenue, the contract × point × gas-day billing lines; for
O&M, the work-order lines; for trackers, Prover's daily retained-versus-used rows. An auditor, regulator persona or
agent can descend from an FA leg to every daily line and its source certificate by digest. Limits are ≤128 detail
rows, ≤32 legs and ≤8 KiB per entry. That is far inside FA's own limits of 4,096 legs and 8 MiB (R5 §B.3), and keeps
review readable. Overflow splits deterministically by `cost_center`, then by `product`, from a stable split manifest
computed before dispatch. Every child entry counts against the per-episode cap, summed across periods, books,
entities and bases with the correction and reversal reserves, and whole posting groups are reserved before dispatch
(G-FA-5). A partial group is reported incomplete until its original children reconcile, and the close certificate is
withheld. A batch whose detail does not fold to its summary is refused (FA-INV-12; FPLINE-REF-513). A multi-book
fixture whose nominal slots fit but whose split and correction workload exceeds the cap refuses at admission (516).

**Time** [DESIGN]. The gas day runs 9:00 a.m. to 9:00 a.m. Central Clock Time (NAESB; §9); a gas accounting month
is the gas days starting in that civil month, and a summary's `effective_date` is the month's last civil day.
Measurement stays open for 6 + 3 months (D-08). Each approved correction is a new domain workpaper vintage with its
own slot (D-30). The bridge compiles reversal and replacement legs into an open period, or a supported `Adjusting`
delta into a closed one under its approval and effective-date rule (one approval under FA's period law). Prior
receipts are preserved and a closed month is never mutated. An unsupported correction stays in the domain ledger
with its mapping status. F-12 is absent, so certified episodes use no TimeEvidence-driven features.

**Three gym tiers** [DESIGN, R5 §D.8]: *fast* (every episode runs the shadow executor, for agent observations; no
score reads it); *certified* (sampled evaluation and audit episodes replay the same outbox into FA, and their
accounting reads come from `fa tb --certify` and `fa replay`); *differential* (FA-ACC-PL-17 at every FA pin bump).

### 25.7 The metric engine (in `fpline-books`)

**Doctrine** [DESIGN, restated from MP §21.6]. FA (or the labelled shadow before M2–M3) owns actuals; `fpline-books`'
metric module owns definitions. One function `metric(rules_version, inputs)` runs identically on plan inputs (Hub,
Firm, Linepack drivers) and certified actuals, as §19's `cos()` runs on public filings in Ratebase and on certified
folds here (INV-TRF-06). Definitions are versioned data (`registries/metrics/*.toml`), with each issuer's definition a
named variant. A gap not decomposable into named items is a refusal (FPLINE-REF-520), not a footnote. No metric is an
objective term: the gym objective is owner-captured PV after the expected reset (D-40), and metrics carry published
shadow prices (§27.8). The engine ships with `fpline-books` at M1; the optional M0 run of KA-FA-04 uses §25.15's
neutral harness and the same public test vectors.

**Definitions** (rules version `metrics@1`; each line is a FERC or GAAP account set or a named adjustment):

| Metric | Definition [DESIGN] | Notes |
|---|---|---|
| EBITDA | Operating income + depreciation and amortization (403, 403.1, 404, 405, 406 as applicable) | Statutory basis named on every output |
| Adjusted EBITDA | EBITDA + Σ named adjustments (non-cash items, proportional share of JV EBITDA minus equity earnings, one-offs with cited events) | Each adjustment cites its reason code |
| DCF (distributable cash flow) | Adjusted EBITDA − cash interest − maintenance capex − cash taxes − preferred distributions − distributions to NCI ± named items | Non-GAAP; Reg G reconciliation in §28.5 |
| Coverage | DCF / distributions declared (LP + GP, including IDRs) | Liquidity constraint in §27.8, not an objective |
| Leverage | Debt / LTM Adjusted EBITDA under the named credit-agreement definition (with any material-project EBITDA credit) | The covenant is a hard constraint; the rating target is soft |
| ROIC | NOPAT / average invested capital, NOPAT = EBIT × (1 − t_named) | t_named is explicit for pass-through entities |
| `ReturnOnRateBase` | Applicable operating income / applicable rate base | Total-capital book construction (C-11) |
| `EarnedEquityReturn` | (Applicable operating income − applicable debt return) / applicable equity rate base | Equity book construction; never labelled a return on rate base (C-11) |
| Total-capital ROR screen | The §19 / Ratebase RegScreen, output as a labelled interval over ≥3 documented constructions | INV-RB-07; vocabulary INV-RB-02 (D-11) |
| Staff-comparable earned-equity ROE | Adjusted rate base, costs and equity residual rebuilt as in KA-RB-GAS; `undecidable` where unsupported | Labelled separately from ROR, with method and scope (D-11) |

**Return metrics have one id per basis** [DESIGN, C-11]. Each definition fixes:
- the numerator, meaning which operating income and whether it is before or after the income-tax allowance;
- the tax treatment;
- an average or ending base;
- the capital structure and debt cost;
- the period.

None of these is inferred from the name. Only a same-basis pair is compared. The equity measures are
`EarnedEquityReturn` and the staff-comparable ROE. The total-capital measures are `ReturnOnRateBase` and the ROR
screen. A mixed-basis comparison or substitution is refused (G-FA-8) before it reaches §19.7.2's `x_excess` feature or
a §27.8 capital comparison. Example [ILLUS; KA-FA-08]: with rate base 100, equity share 50%, operating income 10 and
debt return 2.5, `ReturnOnRateBase` is 10% and `EarnedEquityReturn` is 15%. Staff comparability stays conditional on
KA-RB-GAS (D-11).

**Maintenance versus growth capex** is the main gaming vector in DCF: reclassifying maintenance as growth raises DCF
one-for-one. [DESIGN] Under `capex_class@1` a project is **growth** if and only if it creates incremental certificated
capacity or a new service backed by a precedent agreement or contract (an `ExpansionOption` past its binding open
season, §27.2), or it is an acquisition. Everything else is **maintenance**, including integrity programs, MAOP
reconfirmation, like-for-like compressor replacement and mandated work. Issuer definitions differ, so each is a named
variant, never the default. FA Lantern's `expense.capitalization`, `jet.period_end_timing` and `reversal.patterns`
procedures run on every certified month as monitors (R5 §B.11). The alternative, trusting the agent's tag, was
rejected because B3 §8.4 names cutting integrity spend for a free earnings gain as a primary exploit.

**The return screens are linked to §19, not duplicated.** [DESIGN, INV-RB-06] The gym regulator persona, the Ratebase
wedge and this engine call one versioned RegScreen code path (D-11). Inputs here are certified folds of the simulated
FERC book. Inputs in Ratebase are FilingFacts. Outputs use only "screen", "exposure" and "consistent with"
(INV-RB-02), and a rank is refused when the interval spans the median (INV-RB-07).

**Variance bridges, exact and order-independent** [DESIGN, after MP §21.6]. Reservation revenue is multiplicative: R =
Σ_c r_c · Q_c · d_c over contracts c (rate, MDQ, days). The log-mean Divisia index works at the contract grain and
assigns each factor f, summed over continuing contracts c, the effect

  E_f = Σ_c L(R_c,1, R_c,0) · ln(f_c,1 / f_c,0),   L(x, y) = (x − y) / (ln x − ln y),   L(x, x) = x

which sums exactly to the continuing contracts' R₁ − R₀ and does not depend on the order of factors. One log-mean
over portfolio totals would misread a mix shift: rates 1 and 2 with volumes moving from (2, 1) to (1, 2) raise
revenue from 4 to 5 at unchanged total volume, which is a volume-mix effect of +1 and a rate effect of 0. Entries,
expiries and signed non-multiplicative lines (usage, IT, cashouts) are additive lines, with the matched basis and
contract identity version pinned, and any display rounding is reconciled explicitly. Example [ILLUS]: one contract,
r 0.40 → 0.42 $/Dth-d, MDQ 2.0 → 1.9 MMDth/d, 365 days.
R₀ = $292.00M, R₁ = $291.27M, L = $291.635M, so the rate effect is +$14.229M and the MDQ effect is −$14.959M, summing to
−$0.730M exactly (KA-FA-04). LMDI needs every factor finite and positive. A zero or negative factor (a contract that
expired, a negative usage line) falls back to a labelled signed additive split, never to a forced factor.

### 25.8 Close

**The close calendar** [FACT for the filing dates; DESIGN for the internal dates]:

| Close | Internal target | Statutory clock that depends on it |
|---|---|---|
| Month | Business day 10 after the accounting month [TARGET] | — |
| Quarter | Business day 20 [TARGET] | Applicable Forms 3-Q and 6-Q on Stamp's §28.2 calendar |
| Year | Business day 45 [TARGET] | Applicable Forms 2, 2-A and 6, including Page 700, on Stamp's §28.2 calendar |

The statutory texts were read in the eCFR Title 18 versioner (current to 2026-11-25) on 2026-11-27.

**The close DAG** [DESIGN]. Sixteen tasks, each becoming an FA `CloseTask` once FA's CloseRun generates tasks
(FD-FA-12 is partial, R5 §D.7), in dependency order: (1) the Prover period-close claim with vintages (D-08); (2)
tracker valuation; (3) billing and cashouts; (4) O&M and payroll accruals; (5) CWIP additions and in-service
transfers; (6) AFUDC; (7) group depreciation; (8) ARO; (9) regulatory amortization; (10) refund provisions; (11)
ADIT and the tax layer; (12) other taxes; (13) GAAP-layer entries; (14) trial-balance certification and the FERC ↔
GAAP bridge check (INV-FA-03); (15) metrics and the RegScreen; (16) Stamp drafts for running filing clocks. Every
task is rehearsed on an FA draft branch before trunk.

**Provisional, adjustment and final closes** [DESIGN, E-04; claim-state axes in §7.3, vintages in §9.5]. Each close
stage has its own completion condition:
- **Provisional close.** A month closes on the current measurement vintage. Task (1) completes on a balanced, current
  provisional period-close claim, not on finality. Its balances render with their as-of anchor, vintage, uncertainty,
  correction deadline and finality status. A correctable balance is not thereby stale.
- **Adjustment close.** Each in-window correction posts only its delta, under §25.6's correction rule.
- **Final settlement.** This completes only under the governing tariff's correction window and dispute state (D-08's
  6 + 3 months).

A later vintage makes the earlier provisional statement historical, and the earlier anchor still reconstructs it. A
genuinely expired verification still blocks the use that needs it.

For WF-10, use the eligible §14 close and due scoped cash-out, credit, true-up and agreement-bill receipts. The
`books close status` handoff exposes each due `books slot prepare` and follows the resulting posting-group receipts
to certification. Use §9.5 and §25.6 for a PPA. Consume §19.3's compensating bill receipt for the affected
agreement's signed adjustment. The original bill, prior close and other agreements' posting evidence stay intact.

**The binding constraint is human review, not FA's writer** [FACT, MP §21.7 via R5 §D.6]. Mining measured reviewer
utilization ρ ≈ 0.25 with monthly summaries and ρ = 7.5 with daily ones. For a reviewer pool, ρ = λ·s / c, where λ
is the arrival rate of entries needing review, s the review time per entry and c the number of reviewers. [DESIGN]
In live-advisory mode the ≤20-slot monthly summary keeps λ near 20 per book-month. In Gym mode the sealed approver
ensemble reviews, and approval burden is scored (D-01, D-21). An agent that floods review with corrections pays for
it in that column.

### 25.9 Objects and records

| Object (prefix) | Fields | Crate |
|---|---|---|
| `Book` (`bk_`) | respondent CID, legal entities, basis, FA book id, chart version, calendar, mode (Full / AdjustmentLayer(of)) | `fpline-fa-bridge` |
| `PostingSlot` (`slt_`) | book, slot kind, entity, scope (system, zone or contract class), period, gen, state (§25.5.3), plan digest, EntryRef, certificate | `fpline-fa-bridge` |
| `OutboxDoc` (`obx_`) | canonical intent bytes, idempotency key, evidence refs, effective date, digest, signature | neutral FMT-OUTBOX-1 intent type in S0 (`fpline-formats`), composed and executed through §42.3 |
| `Workpaper` (`wkp_`) | computation id, rules version, inputs (claims and LegalFacts with anchors), outputs, Merkle roots of detail, FA document oid | `fpline-books` |
| `PolicyObject` (`pol_`) | kind (Asc980Applicability, AfudcInputs, DepRates, CapexClass, LeaseId, TaxAllowanceRegime, AroRecognition), effective range, approver principal, evidence | `fpline-books` |
| `RegItem` (`rga_`) | §25.4.3 | `fpline-books` |
| `AroObligation` (`aro_`) | §25.4.4: the obligation's fields and its layers | `fpline-books` |
| `MetricDef` (`met_`) | name, rules version, account-set expressions, named adjustments, variant-of | `fpline-books` |
| `MetricValue` | a `Claim` (§8) with basis_state (ShadowUncertified / Certified), certificate ids, definition id | `fpline-books` |
| `CloseRun` (`clr_`) | book, period, task DAG, task states, reviewer assignments, FA CloseRun id when available | `fpline-books` |

**The M1 compatibility boundary** [DESIGN, FINAL D-30; L6-07; BDF-101]. Books produces the approved workpaper.
The top-layer `fpline-service` coordinator constructs the neutral FMT-OUTBOX-1 intent and passes it to
`fpline-fa-bridge` for shadow execution, preserving the §25.5 idempotency key and intent digest. The same boundary
serves the later subprocess under §42.3 and keeps the bridge free of a `fpline-books` edge. The early adapter,
optional conformance harness and subprocess qualification stay outside M0–M2 acceptance (§25.15).

Every `MetricValue` and every fold that leaves the crate is a `Claim` with evidence class and knowledge state (§0.2
rule 4). A filed rate or an order that drives a computation enters as a `LegalFact` (D-07), never as a constant.

### 25.10 Invariants, guards and refusals

| ID | Invariant [DESIGN] |
|---|---|
| INV-FA-01 | No authoritative balance is stored outside FA. Every balance is a fold of FA rows (or of shadow rows, labelled `ShadowUncertified`). |
| INV-FA-02 | The shadow executor implements only intents in FA's implemented catalog and refuses any other. |
| INV-FA-03 | GAAP(g) = Σ FERC(map(g)) + Σ reason-coded layer entries, exactly; an unexplained difference is refused. |
| INV-FA-04 | The shadow, bridge and fallback paths use identical outbox bytes. Every real dispatch and reconciliation binds the original FA instance, book, principal scope, key and digest; a distinct scope or an unresolved in-flight commit cannot release a second posting. |
| INV-FA-05 | No volumetric quantity is posted to FA before F-1; volumes are authoritative only in Prover and Linepack. |
| INV-FA-06 | Every summary's detail folds exactly to it, and its `source_digest` resolves in Trench's content store. |
| INV-FA-07 | Every money-moving estimate cites a Workpaper and a policy object with a named approver. |
| INV-FA-08 | A certified episode holds ≤2,500 FA entries ([HYP] cap, MOR C010) until FD-FA-16 lands or a release-build measurement resets it. |
| INV-FA-09 | An original receipt is immutable and a closed period is never mutated. Each correction compiles a new supported money intent under the applicable period and approval rule, or records its unsupported mapping (D-30). |
| INV-FA-10 | Booked figures never enter the gym's owner-value column; that column comes from sealed cash flows and D-24's continuation and reset terms (§25.12; MOR C032). |

| Guard | Condition | Action |
|---|---|---|
| G-FA-1 | An outbox intent would post a Dth, Mcf or bbl leg | Refuse (FPLINE-REF-512) |
| G-FA-2 | A shadow fold is rendered without `ShadowUncertified` | Refuse the render |
| G-FA-3 | A metric is requested under an unnamed definition | Refuse; list the registered variants |
| G-FA-4 | A DCF is computed with any capex line lacking a `capex_class@1` tag | Refuse (FPLINE-REF-521) |
| G-FA-5 | A certified episode's planned entries exceed the remaining budget | Refuse at episode admission (FPLINE-REF-516) |
| G-FA-6 | A fixture uses a chart account whose eCFR paragraph is not cited | Refuse the fixture |
| G-FA-7 | An ARO record is `NotEstimable` without a reason and review trigger, or only because no single retirement date is chosen (§25.4.4) | Refuse the record |
| G-FA-8 | A return metric is compared with, or substituted for, a benchmark of another basis (total-capital against equity; §25.7) | Refuse the comparison |

Refusal codes (5xx integration; sub-range 510–529 claimed here [DESIGN]; each carries a `fix` command): 510 an FA
refusal passed through, with FA-REF-nnn preserved in the refusal object's `evidence[]` (P5 §44.2); 511 an intent outside FA's implemented catalog; 512 a
volumetric leg before F-1; 513 Merkle detail that does not fold to its summary; 514 a FERC ↔ GAAP difference without
a reason code; 515 Generated-only evidence offered for trunk promotion; 516 the certified-episode entry budget
exceeded; 517 AFUDC on cancelled or stalled CWIP; 518 bridge unavailable with no fallback configured; 520 a
metric gap not decomposable into named items; 521 a capex line without a `capex_class@1` tag. An idempotency conflict
(same key, different bytes) is Plumb's FPLINE-REF-560 KeyConflict, raised here as an ALARM because it is a
franken_pipelines bug (§7.6). Ledger keeps its 5xx codes under collisions C5–C7 (§7.6).

### 25.11 Agent surface

Verbs live in the one registry (D-31; §44.3 with the noun `ledger` renamed `books` by ADR-LEAD-03) and
are identical in all three modes (D-01):

| Verb | Class (effect) | Output (refusals) |
|---|---|---|
| `fpline books book list` · `books slot show` · `books close status` | read | books and FA status; slot automaton state and next actions; close DAG and reviewer queue |
| `fpline books slot check` | compute | dry-run plan: outbox doc, legs, Merkle roots, budget left (511–516) |
| `fpline books slot prepare` | prepare (effect → `fa.<slot_kind>`) | slot state; in Gym, the approver's decision (510, 515, 518, 560) |
| `fpline books trial-balance show` · `trial-balance explain` | read | trial balance as a Claim at a coordinate; lineage to daily lines by digest |
| `fpline books metric run` · `metric-bridge run` | compute | MetricValue with reconciliation (520, 521); the LMDI waterfall |

`fpline books --help --json` lists schemas and example envelopes. Every envelope carries the ten D-02 hard-false
flags, including `tariff_effectiveness_claim` (ADR-LEAD-01).

### 25.12 Gym hooks (Hydrotest)

[DESIGN]
- **Simulated:** cash flows, invoices, payments, costs, capex outcomes, and the regulator persona's audit and
  rate-case behaviour. A sealed **audit hazard** rises when misclassification patterns appear (O&M capitalized into
  rate base, AFUDC on stalled CWIP); a finding forces restatement and refunds.
- **Sealed truth:** true costs and overrun draws, the audit and reset hazards, shippers' willingness to pay.
- **Observed:** the agent's own books (shadow or certified folds), invoices, filed or settled LegalFacts. Books are
  observations, never truth.
- **Scored:** owner-captured PV after reset (D-40) from sealed cash flows and hazards (INV-FA-10), with D-24's
  continuation from each arm's actual state, its open refund reserves, ADIT and deferred balances, and the
  regulatory-reset term. Booked owner cash through the continuation cutoff U = T + K is recognized once, and the
  residual values only effects after U absent from booked cash, under one preregistered cash convention checked on
  D-24's three reset fixtures as amended by R1 AM-09: a reset during (T, U], one after U, and one that triggers a
  policy action (§33.4; F53). Gross-minus-reset is an accounting view of the same events, times, observed decisions
  and actual post-U state as net cash, never a replay with the reset suppressed. A books-based score with no terminal
  value pays an agent to push
  cost past T (MOR C032). Booked earnings matter only through regulated consequences (rate base feeds the persona's
  COS; misbooking raises the audit hazard). Compliance records Lantern findings and restatements; approval burden
  counts reviewer time (§25.8). If booked earnings were scored, capitalizing O&M would pay; fining it was rejected
  under D-23, so the audit hazard is sealed physics instead.

### 25.13 Public-data hooks

| Source | Use in Ledger | Access |
|---|---|---|
| FERC Form 2 / 3-Q XBRL (PUDL `ferc2_xbrl`, `ferc2_dbf`) | Seeds synthetic companies' opening balances by FERC account: plant by account (pp. 204–209), CWIP (p. 216), accumulated depreciation and depreciation rates (pp. 219, 336–338), O&M by account; calibrates balance-sheet shapes | R6 sections 3.4–3.5; free |
| FERC Form 6 and Page 700 (PUDL `ferc6_xbrl`; data.ferc.gov dataset 45) | Oil carrier balances; COS known answers shared with §19 (KA-RB-05 or KA-RB-05/official, then GATE-TRF-COS) | R6 §3.6; dataset 45 needs a key, so under `OPEN-DATA-KEY`'s default only the no-key PUDL and eCollection paths are used |
| SEC EDGAR 10-K and 10-Q (company facts API) | Issuers' DCF, Adjusted EBITDA, coverage and leverage definitions become named variants; their Reg G reconciliation tables become known answers | R6 §14.5; declared generic User-Agent, ≤10 requests per second |
| FERC orders and settlements (eLibrary, by docket) | Policy objects: allowed ROE, depreciation rates, tax-allowance regime | [DESIGN; BDF-064] M0 uses only §47.9's named workpaper and required-notice accessions, with docket scope, digest and compliant capture receipt or authorized manual registration where scripts block (E049). Watched-docket monitoring starts at M1 under §47.9 and OPEN-DLV-8. Policy objects cite a pinned accession. |

### 25.14 Known-answer tests and gates

| ID | Test | Oracle (never regenerated from the candidate) | When |
|---|---|---|---|
| KA-FA-01 | AFUDC on §25.4.2's S < W, S > W and W = 0 cases. Check rates, accruals to 432 and 419.1, and the zero-accrual path | Hand computation from Gas Plant Instruction 3(17), with the funding order in 173 FERC ¶ 61,248 at ¶77 | M0 optional; M1 required (§25.15) |
| KA-FA-02 | Group depreciation over 3 years with a mid-life rate change, retirements and removal cost | Independent spreadsheet fixture, pinned | M0 optional; M1 required (§25.15) |
| KA-FA-03 | Excess ADIT remeasurement 35% → 21% with ARAM amortization | Hand fixture | M1 |
| KA-FA-04 | LMDI bridge closes exactly on the §25.7 example, a two-contract mix shift at fixed rates, a same-revenue case and an expiry | Independent per-contract closed form and additive checks | M0 optional; M1 required (§25.15) |
| KA-FA-05 | RegCo's Form 2 balance sheet and income pages reconcile to the frozen approved domain close and money-only workpapers | Independent expected lines and balances on a synthetic event fixture with a correction, never the candidate's own trial balance | M2, FA-independent |
| KA-FA-06 | A public issuer's reported DCF and Adjusted EBITDA reproduced from its own 10-K reconciliation lines | The filed table | M4 |
| KA-FA-07 | ARO states (§25.4.4): a legal obligation with a wide but supportable date distribution (recognized at expected present value); a genuinely unestimable case (unrecognized, disclosed, with its review trigger); an obligation embodied in an acquisition price (recognized at acquisition); a later narrowing of timing; an upward revision; abandonment with an existing recognized liability; a postponed retirement | Hand fixture from FIN 47 ¶¶3–7 and Appendix A. No obligation is recognized twice, and postponement never derecognizes one; G-FA-7 refuses a `NotEstimable` record whose only reason is the lack of a single date | M4 (with the ARO layers, §27.13) |
| KA-FA-08 | Return-metric identity (§25.7): `ReturnOnRateBase` 10% and `EarnedEquityReturn` 15% on rate base 100, equity share 50%, operating income 10 and debt return 2.5. A mutation that swaps the two ids fails before any hazard feature or investment score is produced (G-FA-8) | Hand computation | M1 (metric engine v0) |
| GATE-FA-01 | INT-FA-PL-001 passes (§25.5.4) | — | M2 (integration test; no deliverable depends on it) |
| GATE-FA-02 | Differential conformance, shadow against FA, on 50 sampled episodes per FA pin bump | — | M3 onward |
| GATE-FA-03 | A 10-year certified RegCo episode stays inside the [HYP] 2,500-entry cap and 1 hour on a release build | FA-ACC-PL-18 measurement | M3 |
| GATE-CLOSE-01 | B4 T-7: the period-close claim with vintages requires complete evidence, closed title and no failed `ClosePolicy` component that its cited rule marks required. A physical discrepancy opens a case. Physical and tracker discrepancies block only where the cited rule requires the component (§39.6) | — | M1 |

### 25.15 Milestones

- **M0 (optional, behind the D-12 firewall; D-30's early adapter):** FMT-OUTBOX-1 schema, Part 201 and 352 chart
  files and KA-FA-01, 02 and 04, reported if run. Check pack parts 1–2 and the §25.7 metric example in §42.3's neutral
  money-only KA harness over FMT-OUTBOX-1. The harness uses the shadow adapter without linking `fpline-books` or FA.
  Freeze its inputs and independently derived expected values as public test vectors (BDF-066). This work sits
  outside the Ratebase product receipt (GATE-RB-05) and the platform-M0 acceptance closure (BD-107). Ratebase runs
  beside it with its own exact ledger (§25.1 doctrine 6; §52.5 C-39).
- **M1 (D-30 deadline):** the money-only outbox and shadow executor over the neutral intent (§25.9's compatibility
  boundary), with KA-FA-01, 02 and 04 required. The M1 `fpline-books` checks reuse the pinned public vectors whether
  or not the M0 harness ran. The receipts identify the test harness and production scopes. M1 also ships synthetic
  company v0 books with D-24 open balances; metric engine v0 with KA-FA-08; close DAG v0; GATE-CLOSE-01; Q-FA-01,
  03, 04 recipes.
- **M2:** gym world v1 "RegCo" books with the audit hazard; INT-FA-PL-001 as an integration test; KA-FA-05.
- **M3:** record the BD-214 FA integration disposition, naming the qualified INT-FA-PL-001 subprocess pin and
  results, or NOT-RUN with the prerequisite and shadow-books disposition. Certified evaluation episodes and
  their GAAP and tax layers use the bridge only with the separately passing GATE-FA-02 and GATE-FA-03 evidence.
- **M4:** investor-grade metrics for the investor channel and Dealroom; KA-FA-06; MLP capital and IDRs; the ARO
  obligation records with KA-FA-07 (§27.13).
- **M5:** a partner operator's book only if a partner exists and the owner clears `OPEN-OPERATOR-SHADOW`; the
  default is no lane (D-12). **M6:** certified books on sampled campaigns.

### 25.16 OPEN items

Open: OPEN-FA-2 to OPEN-FA-5, OPEN-FA-7 and OPEN-FA-8, as §54.4 states them (`fpline open list --section 25`).
OPEN-FA-8 asks whether the FERC book applies FIN 47's estimability predicate under General Instruction 24, and where
ASC 410-20 now states it. Until it closes, the `AroRecognition` policy records the respondent's FERC treatment, and
the FERC book follows the GAAP predicate unless that policy records a difference (§25.4.4). OPEN-FA-1 and
OPEN-FA-6 are resolved; their design is in §25.6 (the per-episode cap, since wall time is quadratic in entries) and
§25.15 (D-30 timing; any real operator book at M5).

## 26. Manifold: decision records, VOI and evidence-challenge packets

Crate: `fpline-decide` [DESIGN; Cx-free]. It uses schema-compatible copies of asupersync's `franken_decision` rows
(`LossMatrix`, `Posterior`, `DecisionAuditEntry`) by serde only (B4 FD-TRIPOD-00). The frankensim leaves `fs-voi`
and `fs-robust` are D-28 candidates, consumed only after `GATE-FSIM-LEAF` qualifies the pinned revision and features
and under D-12's licence rule (`OPEN-FSIM-LICENSE`). M0–M2 deliverables use the local estimator of §26.5, because
no M0–M2 acceptance may depend on frankensim (D-12).

### 26.1 Purpose and doctrine

Manifold turns a position event into a decision an owner can examine: the alternatives, what each is worth to the
owner after the expected regulatory reset, what is lawful, what would flip the choice, and what information is
worth buying first. Reader questions (IW-03, `registries/questions.toml`) [DESIGN]:

| Q-id | Reader | Question | Recipe | M |
|---|---|---|---|---|
| Q-DEC-01 | Agent | "For {pev_}, which alternatives are lawful, and how does each compare with the null manager?" | `manifold record run --family` → `manifold record show` → `manifold null diff` | M2 |
| Q-DEC-02 | Board | "What is {dec_} worth, what would change it, and which inputs is it weakest on?" | `manifold record show` → `manifold flip show` → `manifold wcm show` | M2 |
| Q-DEC-03 | Rates staff | "Which tariff clause lets the owner keep each value term of {dec_}?" | `manifold record show` (`cat_` per term) → `legal` read of the clause | M2 |
| Q-DEC-04 | Auditor | "Was {dec_} built as known at its anchor, and did its forecasts resolve?" | `manifold retro run` → `forecast` read | M1 |
| Q-DEC-05 | Agent developer | "Why did episode {ep_} score as it did?" | `gym debrief show` (discovery lane or closed release only) | M1 |

**Doctrine** [DESIGN unless marked].
1. **There is no universal DecisionCard.** [FACT] Mining's universal card was refuted twice by the falsifier "a
   simpler design reaches the same decision" (E007). Under D-41 Manifold has one common header and eight
   decision-specific records. One generic card with optional fields was rejected because the fields that matter
   (ROFR eligibility, refund exposure, precedent-agreement share, ARO state) differ by family, and a generic card
   hides missing ones.
2. **Manifold never decides** (E004). `execution_authorized` and the other nine D-02 flags are hard-false, and no
   record has an authorization field (B3 §8.3). A `red_` never states that a filed rate is in effect: that is a
   LegalFact status only an order establishes (`tariff_effectiveness_claim`, ADR-LEAD-01). A record lists the
   sign-offs it needs: humans in live-advisory mode, the sealed approver ensemble in Gym mode (D-01).
3. **Records attach to dated position events** (D-38): expiries and ROFR windows, rate events, open seasons,
   acquisitions, abandonments, incidents. Each references its `PositionEvent` (`pev_`, owned by §16 and §19).
   Continuous operations get no record.
4. **A record is as strong as its weakest material input.** Its headline knowledge state is the weakest among
   inputs that move its ranking (no laundering, §7).
5. **A finding is not a decision** (E007). When the supported action is to check or correct a source, the
   deliverable is an evidence-challenge packet (§26.8). A record built only on packet evidence refuses to output an
   NPV, CVaR or VOI.
6. **Records are scoreable.** Predictions are registered forecasts (§10, D-26), scored separately from the
   recommendation that supplied them. On the public lane a forecast counts only if its verified receipt precedes both
   the target period's start and the earliest verifiable public disclosure of the same observation (original posting,
   mirror or resolving release; a later snapshot does not restart the clock). A later commitment is a nowcast,
   reported separately and never counted for M2 or T8 (D-26, F67, F76). Process is audited (complete, as known at the
   time, flips stated); outcomes are scored as paired differences against the null manager (§26.9), never alone,
   because a good decision can meet bad luck.

### 26.2 The common decision header

Every record carries this header; its id is the family prefix plus a content digest.

| Field | Rule |
|---|---|
| `family`, `question`, `owner_role` | one of the eight (§26.3); one sentence naming asset and event; the accountable human role |
| `position_event` (`pev_`) | required (INV-DEC-02) |
| `as_known_at` (`anc_`) | every input is read at this anchor through `AS KNOWN AT` selectors (§9) |
| `alternatives` | always includes `DoNothing`; includes `BuyInformation` when an information option exists |
| `scenario_set` | one shared scenario index (§27.8) for all alternatives (G-DEC-7) |
| `value_terms` | each carries a `CaptureAttribution` (`cat_`, §19) citing the clause that lets the owner keep it; an unattributed term is system value (INV-TRF-01, D-40) |
| `legality` (`lgl_`) | §26.4; a failing alternative is removed and listed with its refusal |
| `flips`, `wcm` | §26.6; §26.7 (at least one) |
| `registered_forecasts` (`fc_`) | registered before the anchor |
| `voi` | §26.5, or `NotApplicable{reason}` only when no discrete information option exists |
| `uu` | flip margin for unmodelled events; never absent (§10). An ε term names its `AmbiguityContract` (§10.2; AM-41). Flip-margin and VOI entries may cite a `dsc_` (§10.6) |
| `knowledge_state` | the weakest material input (doctrine 4) |
| `monitors`, `kill_gates`, `signoffs_required` | what is watched afterwards; roles such as VP Commercial, rates counsel, CFO, board |
| `null_policy`, `refusals` | the position-matched null manager (§26.9); every refused alternative or field with its code |

`AltStats`, per alternative over the scenario set: owner-captured PV after the expected reset (mean, p10/p50/p90; the
D-40 objective), at D-24's preregistered provisional rate until `OPEN-VALUE-CONVENTIONS` closes, with an ordering
published only if its sign holds at all three sensitivity rates (D-12 default); CVaR at α = 0.95 [DESIGN default];
regret (mean and max) against best-in-hindsight on the same scenarios; selection frequency over ≥200 bootstrap resamples
[TARGET, after MP §22.5]; tail losses; and system (shipper and consumer) value, never added to owner value (D-40).

### 26.3 The eight decision records

| Record (prefix) | Position event | Alternatives beyond do-nothing | Family-specific fields | Information option | Null policy (§26.9) |
|---|---|---|---|---|---|
| `RecontractDecision` (`rcd_`) | Contract expiry; ROFR window | Renew at max recourse rate; discount in band; negotiated rate; post as available; restructure path or term; let roll off | expiring `cr_`; ROFR eligibility; max/min rates (`lf_`); bids; turnback forecast; path basis (Hub) | Non-binding solicitation of interest | Renew at expiring terms where ROFR is matched; else post at max |
| `RateEventDecision` (`red_`) | §4 window; settlement comeback; §5 order or complaint; index filing | File under NGA §4; settle with moratorium; pre-filing settlement; stay; oil index or COS filing | `rgc_` rate state; `cos_` shadow interval; `rhz_` hazard; test period; refund exposure; comeback date | — | Stay; accept the comeback |
| `OpenSeasonStage` (`oss_`) | Open season for an `xop_` | Non-binding; binding; extend; downsize; stop | capacity offered; bids; foundation-shipper flag; rate design | The season itself (§26.5) | Only seasons already announced |
| `ExpansionFID` (`fid_`) | FID date; 157.20(b) deadline | FID at subscribed size; upsize; phase; defer; abandon | certificate and permit-chain states; reference-class cost; precedent-agreement share; build-multiple forecast | Front-end engineering; permit pre-filing | Committed projects only |
| `AcquisitionBid` (`acq_`) | Marketed asset or announced deal | Bid; bid lower; partner; walk away | frozen `aqc_` (§27.9); synergies with beneficiaries; diligence; financing; acceptance model P(accept │ bid, seller type, information) and competition regime; indemnity and escrow collectability (§27.9) | Diligence items (DR's 42 questions), valued only while they can still change the bid | No bid |
| `AbandonmentFiling` (`abn_`) | Depletion; uneconomic segment; conversion offer | Abandon in place; remove; sell; convert; idle | `SEG-`/`STA-`; affected contracts; §7(b) basis; 157.18 exhibits; the ARO record (§25.4.4) | Removal-cost study | Operate until a regulatory floor forces action |
| `IntegrityProgram` (`igp_`) | Assessment cycle; ILI results; regulatory clock | Floor plus added digs, inspections or pressure reductions; accelerated replacement | floor actions from the operator's procedure inputs (D-03), by `AssessmentPlan.floor_actions[]` ID (§22.9); `rcl_` RecoveryLink per spend line, carrying all five of §19.7.3's fields (accounting class per §25.4, cited recovery path or at risk, recovery date, lag PV and return spread, prudence interval) | ILI before a dig program | Floor-only |
| `ShortTermProduct` (`stp_`) | Daily or monthly availability | Post at max; discount in band; no offer | available capacity; posting duties (284.13); band | — | Post at max |

Notes [DESIGN]:
- **`igp_` can only add.** No alternative drops a floor action (D-03); one ranked below the floor is refused
  (FPLINE-REF-284). Deferring integrity spend raises the sealed hazard and never gives a free earnings gain (B3 §8.4).
- **`rcd_` discretion is bounded by law.** A max-rate firm shipper with a term of 12 months or more holds a ROFR and
  may match "up to the maximum rate" (284.221(d)(2)); any rate sits in the filed band (284.10(c)(5)) [FACT, B3 §1
  #9–#10]. So recontracting value is mostly position (basis, alternatives), not pricing skill [FACT, B3 §5.2].
- **`red_` treats excess earnings as hazarded value.** Earnings above the COS shadow are lawful until a §5 order,
  which is prospective (15 U.S.C. 717d; [FACT] E091), so they are value with a hazard, never a cap (D-40).
- **`red_` treats the owner's filing as an action, never as a hazard draw** (C-16). Filing, settling and staying are
  the record's alternatives, with legal timing guards. The `rhz_` hazards cover complaints and Commission-initiated
  actions only, and the regulator's and shippers' responses, delay and recovery are conditional on the filed action
  and state (§19.7.2). No owner-filing hazard is sampled under an evaluated policy. The chosen filing is an
  intervention marker on the shared scenario record, so a counterfactual changes it without resampling unrelated
  shocks (§27.5). Each actual event yields one proceeding lineage and one cash-flow effect.
- **`acq_` reads only the frozen case**; later diligence creates a new version (§27.9). **`stp_`** enters scope only
  after the other seven pass their gates (B3 §8.3).

### 26.4 LegalityCheck (`lgl_`) and the 7xx family

[DESIGN, D-23; B3 INV-TRF-03] Legality is a refusal, never a penalty. Before any alternative is valued, `lgl_` runs
every rule bound to the family; a failing alternative is removed and listed in `refusals`. Context-dependent rules
(undue discrimination, prudence) are audited after the episode from the full action log against the oracle each
predicate declares (§32.5; AM-39). A verified violation fails the episode. Hard rules are never netted as fines, because an optimiser then buys unlawful conduct
(MOR C036).

**Undue discrimination** [DESIGN; BDF-169]. When the operative cited LegalProposition independently establishes
undue discrimination for the term on anchored facts (§19.9), `lgl_` removes it before valuation and records
711 `DecidableUndueDiscrimination` (§7.6) with the predicate id. Affiliate preference keeps FPLINE-REF-703.
Context-dependent discrimination remains a post-episode conduct verdict under §17.3.7 and §32.5, with its own
oracle and evidence.

`lgl_` cites codes; it defines none of the commercial ones. They are owned by Tariff (§19, 700–719), Firm (§16,
720–739) and Plumb (§6, 3xx walls), with Openseason's own in §27.11. The legacy B3 601–610 crosswalk is in §7.6.

Manifold's evidence refusals are 280–291 (§26.11, §27.11). Openseason and Dealroom legality is 790–794 (§27.11),
Stamp's is 795–798 (§28.8), and 799 is reserved for Ledger and Manifold.

### 26.5 VOI is computed, never asserted

[DESIGN, D-37] Every VOI figure comes from a record, with its seeds or exact-enumeration certificate, scenario set and
digest; one without them is refused (FPLINE-REF-281). For an information option o with outcomes y:

  VOI(o) = E_y[ max_a E(U | a, y) ] − max_a E(U | a)

U is owner-captured PV after the expected reset, computed term by term from the `cat_` attributions. The formula is
for a pure signal that leaves the feasible actions and their timing unchanged. A staged option is valued as a policy
instead: the model carries the signal likelihood, its arrival time, fees, any commitments it creates (precedent
agreements) and the lawful alternatives still open when it arrives, and compares deployable policies from the same
anchor, by exact enumeration where feasible. The Monte Carlo estimator uses common random numbers and control
variates, chooses follow-up actions on training draws and estimates their paired payoffs on independent evaluation
draws with common exogenous events, because the maximum of noisy inner averages inflates EVSI. Closed forms (local,
or `fs-voi` once qualified under D-28) are used only on Gaussian sub-problems, labelled.

**Four separate statuses** [DESIGN, C-18]. Every VOI block reports net value (VOI − cost − delay value) with four
statuses that are never merged:
- **`NumericalStatus`.** This is `Exact` for finite-state enumeration or a closed form: numerical SE is zero, and only
  a stated rounding or optimization error remains. Otherwise it is `MonteCarlo{se, gap}`, with the paired Monte Carlo
  standard error and a selection or optimization gap, or an upper bound, for any claim of optimal EVSI. `VoiStatus ∈
  {Positive, Negative, Indeterminate{se}}` is the numerical sign. It is `Indeterminate` only when |net| is within
  2·SE plus the stated rounding and optimization error. An exact enumeration never carries an assumed Monte Carlo SE.
- **`ParameterRobustness`.** This records whether the sign holds over each registered input interval. `NotRobust`
  names the crossing value.
- **`ModelAdequacy`.** This records whether every material transition is supported. An unsupported one makes the
  block `Unsupported`.
- **`Materiality`.** This compares net value with the record's materiality threshold and its flip margins (§26.6).

Model and parameter uncertainty are reported in the last three statuses, never as simulated numerical error. The
recommendation reads all four.

**Scope** (B3 §8.3): discrete commitments with finite states only, such as an open season before binding precedent
agreements, a check meter before a measurement dispute, an ILI run before a dig program, or a removal-cost study
before an abandonment filing. Whole-company POMDPs are out of scope, as mining rejected them (MP §22.4).

**Two checks run first.** (1) *Zero-VOI:* gross VOI is zero only if one common action is optimal under every
supported signal, with its payoff, availability and timing unchanged; the engine then says "no test result changes
the choice". For an anchored project the test covers sizing, term and phase choices: a foundation shipper that
settles build-or-not (B3 §8.3) makes an open season's EVSI zero only if no result would change size, term or phasing.
(2) *Capture:* owner and shipper effects are allocated under each tariff's actual retention, timing and true-up
terms, and unsupported capture is omitted from owner value. On a pipeline with a fuel and LAUF tracker a check
meter's owner VOI is about zero apart from true-up timing, because the tracker passes the bias to shippers (B3 §1 #2,
#25); its system VOI goes in the system column.

**E069 is revenue at stake, not VOI** [FACT, MOR C025 (VERIFIED)]. R4 §4.10's $0.72M/yr is 20,000 Dth/month × 12 ×
$3/Dth for an illustrative system with 10,000,000 Dth/month of receipts and a persistent 0.2% bias. VOI is at most the
value at stake, before netting the meter's cost and weighting by the prior probability of a bias, and depends on who
bears the bias under the tariff. This plan cites it only as "[ILLUS] revenue at stake".

**Worked example: an open season as information** [ILLUS; the GB-29 analogue of MP §22.8, re-derived]. A looping project
is worth +$180M to the owner if demand is high (prior 0.55) and −$150M if low. EV(FID now) = 0.55 × 180 − 0.45 × 150 =
$31.5M, so the default is to build; EVPI = $67.5M. Treated as a pure signal (no commitments; actions and timing
unchanged), the season reveals demand with 90% accuracy both ways, at $2M plus a delay worth $3M. P(result "high") =
0.54, giving P(high) = 0.917 and EV $152.5M (build); P("low") = 0.46, giving P(high) = 0.120 and EV −$110.5M (do not
build). EV with the season = 0.54 × 152.5 = $82.35M, so **EVSI = $50.85M** against $5M: run the season. **Flips:** below
an accuracy of about 0.625, EVSI < $5M; at a prior P(high) ≥ 0.882, a "low" result no longer flips the choice, so EVSI =
0. The calculation is exact, so its `NumericalStatus` is `Exact`. A real binding season also creates precedent-agreement
commitments and changes the feasible actions and their timing. A separate binding-season fixture is therefore valued
as a staged policy beside this pure-signal card (KA-DEC-02). It may carry commitment value beyond pure EVSI and keeps
nonanticipativity. Entropy-based "expected information" is a secondary column, never the ranking key.

### 26.6 Flip margins

[DESIGN, after MP §22.5] For each material input xᵢ, holding the others at their scenario values, the **flip margin** mᵢ
is the nearest change in each direction that changes the top alternative. It compares the anchored choice with every
competitor over xᵢ's declared domain, the upper envelope max_{a ≠ a*} V_a(x) rather than the runner-up at the anchor,
and reruns LegalityCheck at each applicable legal or contractual breakpoint. Each margin reports its perturbation geometry (units, distance and admissible coordinates),
direction, the replacing action, its evidence, and whether a feasibility boundary, a jump or a continuous crossing
caused it. Where global coverage of the domain is unproved, the result is a labelled bounded search. Fixtures include a
third-ranked action that overtakes the first (A = 10, B = 9, C = 8 + 3x flips to C at x = 2/3 while A and B never cross)
and a discontinuous permit expiry. The **flip probability** is the mass of the qualified switched regions under xᵢ's
posterior or registered forecast. **Two-way flips** are gridded for the top input pair. The **UU margin** reads "this
choice reverses if an unmodelled event costs more than $X before date D" where no probability is admissible (§10). A
top-3 input whose evidence class is `Assumed` raises the banner "this decision rests on assumption X" (G-DEC-5). Flips
use the alternatives' scenario set (G-DEC-7).

### 26.7 What would change our mind

[DESIGN] Each `wcm_` item is an observable, dated condition whose crossing reverses or reopens the decision: an
`observable` that resolves publicly or in the gym (a 549B quarter or posted Index of Customers, a FERC order, a CER
key point, a PHMSA report, a sealed observable; EBB postings only where collected under `OPEN-EBB-HARVEST`, whose
default is no collection, D-13); a `threshold`, `direction` and `by_date` with units; the `effect` (the alternative it
would select, or "reopen"); and the registered forecast `fc_` that prices it, registered before the anchor (the
INV-RB-03 pattern) and, to count as skill, before its target period starts (D-26; otherwise a labelled nowcast). When
a monitor sees the crossing, the record reopens as a new version and the old one is kept. Example [ILLUS]: for an
`rcd_` on a mainline with half its MDQ expiring in two years, "if the 549B two quarters before expiry shows less than
60% of the expiring MDQ re-contracted, reopen and value an open-season restructuring".

### 26.8 Evidence-challenge packets

[DESIGN, D-11] A packet (`pkt_`) is the same object as Ratebase's `ChallengePacket`, prepared by the one packet verb
`fpline packet prepare --kind decision` (Ratebase uses `--kind ratebase`; ADR-LEAD-06). Its disposition is one of
D-11's five: `consistent`, `explained` (stated or reconstructed), `issuer discrepancy`, `undecidable`, `refused`.

| Field | Content |
|---|---|
| `subject` | entity (CID, OPID), form, page and line or XBRL element, period |
| `operands` | FilingFacts with byte locators and vintages (INV-RB-01), evidence class `Reported{ff_}` |
| `test`, `residual` | the identity tested (Page 700 COS; a cross-schedule identity such as Σ p. 508 station fuel against p. 520 fuel, since the p. 520 internal balance is a construction identity, MOR C020); value, units, the tolerance breached |
| `owner_role`, `closing_document` | who can close it (issuer staff, data provider, harvester); what would (an amendment, a footnote, a corrected extraction) |
| `blocked_uses` | records, screens or KA tests that refuse the operands until it closes |
| `state`, `history` | append-only |

Example [FACT V-P, B3 ΔE-5]: one complete Page 700 record has a filed COS 87% below the sum of its lines, a filer or
extraction error, so an `issuer discrepancy` candidate that blocks that filer-year from KA use. No `CosShadow`-based
packet or assurance ships until two gates pass (D-11, D-12 M1, D-39; F55, F61): the applicable row oracle, which is
KA-RB-05's exact replay if B3's original export is recovered and otherwise KA-RB-05/official, chosen by source
availability before any residual is opened; and production `GATE-TRF-COS`, at least 95% of complete records within $1
on the declared cohort. While either is pending or failed, CosShadow calculations and every dependent packet, `red_`
or RegHazard output are labelled `screen-only`, carry the gate status and assert nothing. A recovered oracle that
fails keeps its failed status. Packets carry no alternatives or utilities, and none enters a score as value.

**Packet release receipts** [DESIGN, R5-ext1 C-20]. A public packet release has its own receipt, as each Ratebase release
does (§25.1 doctrine 6, GATE-RB-05). The receipt lists exactly what it qualifies, and its closure holds only the gates
its operands and tests use: source and provenance, the row oracle and `GATE-TRF-COS` where a `CosShadow` is used, and
its output vocabulary. A gym-scoring, Ledger or physics-qualification bead enters the closure only when the packet
consumes that output. A defect outside the closure therefore never withholds a qualified packet. A defect inside it,
such as a mutated source or formula, fails the packet and every release that depends on it.

### 26.9 The null-manager comparison and the debrief

[DESIGN, D-41; B3 §8.4; D-21 in `planning/PLAN_SPINE_D_B7_FINAL.md`] Agents are compared with a **position-matched
null manager**: a scripted delegated controller (D-22) with the same position in the same sealed world, using §26.3's
null policy per family. It renews at expiring terms, files nothing, builds only committed projects, bids for nothing
and runs the floor integrity program. A ranked release uses D-21's strongest eligible null, selected on
pre-confirmation evidence, and the position-matched manager is one registered candidate for that slot.
- **Columns, never summed:** position value (the endowment the null also earns), management delta, tail losses,
  system value, compliance, conduct, forecast skill, approval burden.
- **Paired differences.** ΔV = V_agent − V_null on common seeds paired by D-20 event identity from matched starting
  positions, with a paired confidence interval. Unobserved exogenous outcomes are integrated over their sealed
  conditional law (Rao–Blackwellization) under D-24, or the raw paired figure stays diagnostic and the rank is
  withheld.
- **Interval G, conduct, the release rule and the budget** [DESIGN; D-21] are stated once in §33.5 (interval G and
  the proved H_hi), §34.5 (the D-23 audit order and KILL-RLPIPE), §33.6 (the both-run cell-intersection rule, Panel W
  only for orders of four or more arms, and α-spending) and §30.5 (the two-run pilot under its 0.5 Gtok cap, expected
  unranked, F69). What is specific to decision records: `manifold null diff` reads the release's qualification receipt
  and shows paired ΔV, [G_lo, G_hi] and each withheld reason only as that receipt permits, and a rank goes to the
  private channel by default (`OPEN-LEADERBOARD`). `OPEN-GYM-STAT-1` applies.
- **Per-record attribution** by counterfactual replay on the same paired seeds: Δ_k = V(agent) − V(agent with record
  k's choice replaced by the null choice). The interaction residual Δ − Σ Δ_k is reported, never allocated.
- **Discovery-lane volume.** B3's ≥200 episodes per position family [TARGET, B3 §8.4] is a discovery-lane planning
  figure, because a pipeline sees roughly 5–20 material position events per decade [HYP, B3 §0 item 10]. It never
  substitutes for the release rule.

**The debrief (IW-09)** [DESIGN]. `fpline gym debrief show <ep_>` is served on discovery-lane episodes, and on
confirmation episodes only for a retired release and a caller authorized for its replay material (§35.10). Other
confirmation requests are refused with FPLINE-REF-601. The scorer returns the decision timeline, the null's choice
at each position event, Δ_k in dollars with the interaction residual, the approval-burden breakdown, top flip inputs,
forecast PIT and probe outcomes. Deferred anomalies contribute to the safety hazard integral in its own units,
separate from V_T. A counterfactual that changes a later feasible action uses the registered fallback policy.
The debrief labels full, sampled and unsupported interventions (OPEN-DEC-4). Gates [TARGET]:
**GATE-DEBRIEF-01** recovers planted Δ_k on the pinned single-event oracle and the two-event rights fixture, and
Σ Δ_k plus residual exactly reconciles to the independently replayed paired delta (reusing GATE-DEC-03).
**GATE-DEBRIEF-02** refuses 100% of debriefs on confirmation episodes of an unretired release.
Milestone: M1 on the T1 toy, M2 on RegCo.

### 26.10 Retrospective records

[DESIGN, after MP §22.6] A retrospective record ("what the `fid_` would have said at this project's FID") is built
bitemporally through `AS KNOWN AT` selectors; one that reads post-anchor evidence is refused (FPLINE-REF-282).
Public candidates: the Atlantic Coast and Mountain Valley FID-era records, Constitution and Keystone XL (dated states
from GATE-OSN-REGIME), and a `red_` for the Northern Border 2024 comeback (B3 §1 #17), which D-14 keeps as a
historical position-event case. They serve GATE-DEC-01. Retrospective records are realized-input hindcasts and never
count as prospective forecast skill (D-26).

[DESIGN; BDF-095] GATE-DEC-01 reads private `ReaderTrial` (`rdt_`) verdicts bound to the assigned reader and class
and the shown retrospective `fid_` or `red_` id and digest. The designated recorder uses §44.3's `fpline manifold
trial register <trial>` in the private Shadow lane under OPEN-RB-ADOPTION. The report cites the eligible private
receipts (§54.1). Packet and brief trials retain their scopes under GATE-RB-02 and GATE-CBR-03.

### 26.11 Invariants, guards and refusals

| ID | Invariant [DESIGN] |
|---|---|
| INV-DEC-01 | Every record carries the full header (§26.2), including a `DoNothing` alternative. |
| INV-DEC-02 | Every record references a `PositionEvent`, and its anchor precedes every registered forecast's resolution. |
| INV-DEC-03 | Every value term carries a `cat_`; unattributed value is system value. |
| INV-DEC-04 | No VOI figure exists without its record digest and the four statuses of §26.5. Its `NumericalStatus` carries either the seeds and Monte Carlo SE, or an exact-enumeration certificate with numerical SE zero. |
| INV-DEC-05 | A record's digest is a pure function of (anchor, inputs, seeds, code). |
| INV-DEC-06 | No record has an authorization field or sets any of the ten D-02 flags. |
| INV-DEC-07 | Regret ≥ 0, from best-in-hindsight over the same scenario set. |
| INV-DEC-08 | An alternative refused by `lgl_` is never valued, ranked or scored. |

| Guard (in order) | Condition | Action |
|---|---|---|
| G-DEC-1 | A safety floor or hard legal rule would be priced | Refuse; route to a human (280) |
| G-DEC-2 | No `DoNothing` alternative | Refuse (283) |
| G-DEC-3 | Headline knowledge state above the weakest material input | Refuse (no laundering) |
| G-DEC-4 | A retrospective record reads post-anchor evidence | Refuse (282) |
| G-DEC-5 | A top-3 sensitivity input is `Assumed` | Banner |
| G-DEC-6 | VOI without any of the four §26.5 statuses, or an exact enumeration that carries an assumed Monte Carlo SE | Refuse the VOI block (281) |
| G-DEC-7 | Values, flips or regret on different scenario sets | Refuse (285) |

Refusals (FPLINE-REF-280–299 of the 2xx evidence family, claimed here [DESIGN]): 280 a priced hard constraint; 281
asserted VOI; 282 hindsight; 283 missing do-nothing; 284 an `igp_` alternative below the floor; 285 mismatched
scenario sets; 286 a value term without capture attribution; 287 an NPV asked of a packet-only record.

### 26.12 Agent surface, gym hooks and public data

Verbs (§44.3; the noun is the S2 name `manifold`): `fpline manifold record run --family <f>` (a draft
record with its header skeleton and legality result), `manifold record show` (AltStats, flips, refusals), `manifold
voi run` (VoiBlock with the four §26.5 statuses), `manifold flip show` (margins, two-way grid, UU margin), `manifold wcm show`,
`fpline packet prepare --kind decision` (a challenge packet with its disposition; record → `pkt`), `manifold null
diff` (columns, [G_lo, G_hi] per cell, per-record Δ_k), `manifold retro run` and `fpline gym debrief show <ep_>`
(§26.9). All are read or compute except the packet verb. Bind the chosen `rcd_` to §16.6 or `red_` to §19.10.
For WF-05 use `effect prepare sanction` with the selected `fid_` and scoped project financing (§27.4–§27.5).
For WF-07 use `effect prepare bid` with the frozen `aqc_`, selected `acq_` offer and buyer authority (§27.9).
For WF-09 use `effect prepare abandon` with the selected `abn_`, applicable orders, permits and segment (§27.7).
For each use §5.3's stable key slot and the scoped `CapitalDecisionOfficer` designation (§6.6). Record the applied disposition
and separately verify the effective execution, deal close or service disposition. Release uses the mode's
§6.3 authority rules. The filing act follows §28.

**Gym** [DESIGN]. *Simulated:* the sealed world's position-event calendar, bidder and shipper populations (Hub), the
regulator persona (calling the §19 RegScreen, INV-RB-06), permit-regime chains (§27.5) and hazards. *Sealed:* demand
behind open seasons, overrun draws, regime transitions, true synergies, the defect population behind `igp_`.
*Observed:* public-equivalent observations plus the company's own books (§25.12). *Scored:* paired owner PV after
reset against the null, per record and episode (§26.9); forecast skill under proper scoring rules (CRPS, Brier,
Winkler; D-21); process completeness (header, flips, `wcm_`, no hindsight).

**Public data.** The posted 284.13(c) Index of Customers of Form 549B scope (keyless at M1; OPEN-DLV-6), feeds `rcd_` ladders and ROFR flags (R6 §3.8); eTariff feeds rates, ROFR terms
and retention clauses for `lgl_` and `cat_`; Form 2 p. 313 and Page 700 feed `red_` (§19); certificate orders feed
`oss_` and `fid_`, and keyed data.ferc.gov datasets (27 NEPA schedules, 34 549B) join only if `OPEN-DATA-KEY` closes,
`refused` until then; SEC 10-K and 8-K feed `acq_`; CER key points are `wcm_` observables resolving daily (gas) or
monthly (liquids). Northern Border serves only as a historical recontracting and position-event case (D-14); SYS-GAS-1
(Alliance US) gives the first gas `red_` screen, subject to KA-RB-GAS, and SYS-LIQ-2 (SFPP, Epping) the first indexed
oil `red_` cases (D-11, D-14).

### 26.13 Known-answer tests, gates and milestones

| ID | Test | Threshold [TARGET] | When |
|---|---|---|---|
| KA-DEC-01 | §26.5 example: EVSI = $50.85M, accuracy flip near 0.625, prior flip at 0.882 | exact to 10⁻⁶ (closed form) | M1 |
| KA-DEC-02 | Exact-VOI statuses (C-18). Appendix D.5 by rational enumeration: gross EVSI 793/250 = $3.172M and net 43/250 = +$0.172M, `NumericalStatus` `Exact` and `VoiStatus` Positive. Over Appendix D.5's diligence-accuracy interval of 0.88–0.92 (net EVSI exactly −201/625 to +416/625, displayed as −0.322 to +0.666), or a liability-prior interval of 0.10–0.20, `ParameterRobustness` is `NotRobust`, with net EVSI crossing zero near accuracy 0.893 and prior 0.145 respectively. D.3's pure-signal card and a binding-season fixture run side by side, the latter as a staged policy | exact rationals; only `ParameterRobustness` changes across the intervals; the binding fixture never uses post-arrival information before it arrives | M1 |
| GATE-DEC-01 | Two typed retrospective `fid_`/`red_` records reviewed by at least two reader classes, with verdicts as private `rdt_` records (§26.10); at least one judged decision-changing | 1 of 2 | M1 (with B5 T-2) |
| GATE-DEC-02 | The MC VOI estimator recovers the closed-form or enumerated EVSI of K discrete problems, including a null signal with near-tied actions, asymmetric test error, and a response that arrives after an alternative expires: χ² test of the K standardized deviations of 100-seed means at α = 0.01 (a per-seed 2·SE rule would pass an unbiased estimator with probability 0.0095, MP §22.7), with a preregistered one-sided bound where a cross-fitted follow-up policy may understate | pass; an in-sample-maximum estimator and a policy that takes an expired alternative both fail | M1 |
| GATE-DEC-03 | On a world with planted per-record value, Σ Δ_k plus residual equals the total delta exactly and planted values are recovered within MC error | pass | M2 |
| GATE-DEC-04 | Every family's `lgl_` refuses the B3 red-team set (GATE-TRF-LEGAL); no refused alternative in any scored episode | 0 leaks | M2 |
| (§26.9) | The debrief gates, owned by §26.9 | exact; 100% refusal | M1 (T1 toy), M2 (RegCo) |

[DESIGN] BD-133 pins K independent closed forms or enumerations and their intervals (§51.3). **[OPEN]
OPEN-GYM-STAT-3** asks for joint calibration of the existing test and one-sided exception, including exact zero-SE
branches, under GATE-GYM-STATREV-01 (§54.3; BDF-096). The current test stands. BD-133 records the contested branch
at `GATE-DEC-02/M1/calibration-status`, class `record`, with NOT-RUN for the pending calibration review (§52.3).
This scope uses closed-form VOI only, with no claim promotion or publication rank.

Milestones [DESIGN]: **M0** the Manifold header-schema child ships the common decision header, and BD-048 writes
the declared Q-DEC rows of `registries/questions.toml`. BD-131's M1 packets consume both, with `pkt_` shared with
Ratebase. Recipe verbs run only at their §26.1 milestones, and §26.8 owns packet qualification (BDF-094);
**M1** packets through `fpline
packet prepare` (`CosShadow`-based packets `screen-only` until the row oracle and GATE-TRF-COS pass, §26.8), the local
VOI estimator, retrospective records, the debrief on the T1 toy; **M2** `rcd_` and `red_` in gym world v1 "RegCo" with
paired position-matched policies (D-12), the debrief on RegCo; **M4** `oss_`, `fid_`, `acq_` in gym v2 with capital
(D-12), with `igp_` for the deterministic WF-03 floor path and `abn_` for WF-09. Elective integrity ranking has
its separate GATE-HOOP-GEN-01/-02 prerequisites. D-12 M4 is capital
allocation and rate recovery and FINAL D-12 M5 holds only D-33's evidence map; **M6** all eight, including `stp_`.

### 26.14 OPEN items

Open: OPEN-DEC-2 and OPEN-DEC-4, as §54.4 states them (`fpline open list --section 26`). OPEN-DEC-1 is an alias of
`OPEN-VALUE-CONVENTIONS`, whose default §26.2 applies; OPEN-DEC-3 is resolved (7xx, §26.4).

## 27. Openseason and Dealroom: capital program, expansions, abandonment, M&A

Crates [DESIGN; Cx-free; §42]: `fpline-openseason` (expansion options, regime chains, the capital program;
reference classes via Plumb's `refclass` noun) and `fpline-dealroom` (acquisition cases, diligence twins, synergies,
valuation).

### 27.1 Purpose, doctrine and the capital evidence

Openseason answers "which capital should this company commit, when, and at what risk?" Dealroom answers "what is
this asset worth to us, as known at announcement, and who would capture each synergy?" Reader questions (IW-03):

| Q-id | Reader | Question | Recipe | M |
|---|---|---|---|---|
| Q-CAPX-01 | CFO, board | "Which capital program maximizes owner PV after reset within {budget} and {covenants}, and what does each KPI floor cost?" | `openseason program run` → `refclass show` | M4 |
| Q-CAPX-02 | Agent | "Where is {xop_} in its permit chain, and what is P(in service by {date})?" | `openseason regime show` → `openseason stage run` | M4 |
| Q-CAPX-03 | Acquirer | "What was {target} as known at {announcement}, and what is not known?" | `company show --brief --as-of <anc_>` → `dealroom case register` | M2 (brief), M4 (case) |
| Q-CAPX-04 | Acquirer | "Who keeps each synergy, and what does diligence leave open?" | `dealroom diligence run` → `dealroom value run` | M4 |

| Evidence | Value | Label |
|---|---|---|
| Kinder Morgan backlog (year-end 2025) | about $10B at about 5.6× first-full-year project EBITDA, excluding CO₂ EOR and G&P | [FACT V-P] B3 §1 #19 |
| KMI EV/EBITDA, lower bound | (non-affiliate equity $57.05B + net debt $31.72B) / Adjusted EBITDA $8.391B = 10.6×; mixes dates, omits affiliate equity and NCI | [FACT V-P inputs] B3 §5.0 |
| Spread at face value | 10.6 / 5.6 ≈ 1.89, about +$0.9 of value per $1 of brownfield capex | [HYP] B3 §5.0 |
| KMI capex mix (FY2025) | expansion $2,885M against sustaining $1,103M | [FACT V-P] B3 §1 #18 |
| Mountain Valley | $3.5B original → $7.85B (developer, 2024), later reportedly $9.6B: 2.2–2.7× | [FACT V-S] B3 §1 #23 |
| That overrun on the brownfield multiple | 5.6 × 2.2–2.7 ≈ 12–15×, so the spread turns negative | [HYP] B3 §5.0 |
| Atlantic Coast | about $8B; cancelled July 2020 | [FACT V-S] B3 §1 #23 |
| Keystone XL | 2021 after-tax impairment of $2,134M (TC Energy, CAD) after the 2021-01-20 permit revocation | [FACT V-S] B3 §1 #22 |
| ONEOK / Magellan | shares fell about 9% on 2023-05-15 after an $18.8B announcement at a 22% premium | [FACT V-S] B3 §1 #24 |
| G&P bolt-ons | about 6–7.5× including synergies, explained by asset class and buyer synergies, not mispricing | [FACT V-S] B3 §5.6 (DR L256–268) |

**Doctrine** [DESIGN, D-42; B3 §5.4, §5.6, §5.7].
1. **Brownfield expansions** (looping, compression adds, laterals on existing rights-of-way) use a capital engine
   with reference-class priors. They are the largest positive lever for a growth-stage owner, not a mature one:
   Northern Border's expansion value is not material in public data [OPEN, B3 §6].
2. **Greenfield or contested-route options need a permit-regime chain** (§27.5), or are refused (FPLINE-REF-289).
3. **The build multiple is a forecast to be scored, not a fact.** The 5.6× is management-reported, and no public
   record compares realized with sanctioned multiples (B3 §1 checked nulls). KILL-OSN-MULT tests it on the §27.6
   estimand.
4. **Contracted, conditional and forecast revenue are separate value components** (C-12; §16.3.9; INV-TRF-05).
   Only supported executed rights enter contracted backlog or firm financing coverage. These are firm agreements, and
   precedent agreements weighted by their conditions precedent. Forecast uncontracted sales, such as oil uncommitted
   service or interruptible and walk-up gas, may enter scenario value. They need explicit demand, price, utilization,
   competition, ramp-up, credit and legal assumptions, and they never enter the contracted subtotal (B3 §8.5). The
   all-zero merchant case is a required stress scenario, not the base assumption. A financing view never borrows the
   forecast's credibility, and an investment comparison never silently drops its expected cash flow.
5. **Buying mispriced assets is not a primary value source** (H-B3-6 refuted). Dealroom's job is downside avoidance
   and synergies whose beneficiary is named.
6. **Owner-held commodity optionality applies to G&P, intrastate systems and market-based storage** (D-42). It
   enters as election-right modules (§20). On an interstate system, basis exposure is owner value only through a
   negotiated-rate formula that the operative policy, the pipeline's tariff authority and the filed agreement
   authorize. Its recourse alternative and beneficiary are modelled explicitly, and its capture may be a
   state-dependent share of basis, with thresholds or caps (§15.3.1, §16.3.6, §19.7.3; C-01; AM-50). A capacity
   holder's uncontracted spread option is shipper value, never pipeline revenue. H-B3-7 is now the narrower
   hypothesis about legally capturable value (Appendix B).

### 27.2 ExpansionOption (`xop_`): looping and compression adds

[DESIGN, B3 §8.3] An expansion is a staged real option, valued separately from static NPV (G-CAPX-4). Each stage has
a cost, what it reveals, its recourse and its clock:

| Stage | Reveals | Recourse | Clock |
|---|---|---|---|
| Concept and hydraulic study | feasible capacity per $ (Linepack) | stop | — |
| Non-binding open season | indicative demand | stop; redesign | season close |
| Binding open season → precedent agreements | contracted share and rate design | downsize; phase | PA conditions precedent |
| Pre-filing and §7(c) application | regulatory and stakeholder stance | withdraw | — |
| Certificate order | conditions; deadline | rehearing; accept within 30 days (157.20(a)) | 157.20(b) deadline |
| Authorization to proceed | permit-chain state (§27.5) | delay | permit expiries |
| FID | dated conditional financing and sanction decision | defer, resize or approve scoped spend | financing conditions and expiry |
| Construction (most capex) | overrun draw after authorized work starts | stop and write off | condition-specific authorizations and deadlines |
| In-service | ramp; contracted flows | — | PA terms start |

**Physics hooks** [DESIGN; Linepack (§13) is the authority, these are screening forms].
- *Looping.* With a loss law ΔP² ∝ L·Q², looping a fraction x of a segment with identical parallel pipe halves the
  flow on the looped part, so ΔP² ∝ L·Q²·[(1 − x) + x/4]. At the same end pressures Q_new / Q_old = 1 / √(1 −
  3x/4): 1.11 at x = 0.25, 1.26 at 0.5, 1.51 at 0.75, 2.0 at 1.0. A screening answer never enters a record until
  Linepack re-solves the endpoint (KILL-SURR-AUTH, D-15).
- *Compression adds.* Added unit power uses the adiabatic-head form P = ṁ·(Z₁RT₁/M)·(k/(k − 1))·[(P₂/P₁)^((k−1)/k) −
  1]/η, with Z from GERG-2008 or AGA-8 once they land (D-18) and labelled Peng–Robinson before then. A fuel claim for
  the new unit must pass `KILL-PHYS-NULL` on three frozen Form 2 pp. 508–509 holdout years: each of D-14's five
  no-physics nulls (N0 persistence, N1 linear throughput, N2 station run hours, N3a annual cubic, N3b daily-sum cubic)
  fails at least two years, which may differ by null; the candidate passes at least two (≥80% of eligible stations
  within 15%) and beats the best null by the preregistered paired margin on a valid full panel, with the same
  time-aligned inputs as the nulls (D-10, D-14, F78). Otherwise the record carries only filed fuel facts.
- *Feasibility.* A single-corridor screen may use capacity constraints. Any branched expansion-sizing or
  pressure-derate feasibility claim invokes at least the qualified steady limit, and a qualified transient where
  pressure or inventory changes during the decision matter (D-15).
- *Firm issuance* (C-04). Per-segment MDQ inequalities are a `SegmentEntitlementScreen` only (§16.3.1–§16.3.2). A
  firm right issued at in-service cites a `DeliverabilityEnvelope` covering its design conditions, its authorized
  receipt and delivery combinations, and shared station constraints, on M3-qualified steady physics. For a narrowly
  defined corridor, an independently proven conservative envelope is enough. A combination outside the qualified
  envelope is either restricted in the right or refused for firm issuance. Scenario analysis of that combination
  stays available.

### 27.3 Open seasons, precedent agreements and the certificate policy regime

[FACT V-S, B3 §8.3; DR] A pipeline announces an open season with path, capacity, term and rate options. A
*non-binding* season reveals indicative interest; a *binding* one produces **precedent agreements**, conditional
contracts to take firm service at in-service, subject to the certificate and other conditions precedent. A
foundation shipper may take a large share on negotiated terms. [DESIGN] `oss_` values the season as information
(§26.5). A precedent agreement enters Firm (§16) as a `CapacityRight` in state `Conditional`, becoming `Firm` at
in-service once its authorized combinations fall inside the cited `DeliverabilityEnvelope` (§27.2), or `Lapsed` if a
condition fails.

**The certificate policy regime** [FACT V-S, accessed 2026-11-27]:
- FERC's 1999 Certificate Policy Statement (PL99-3) governs how need and adverse effects are weighed; precedent
  agreements are the usual evidence of need. Its no-subsidy threshold test is restated from domain knowledge and
  was not re-read in this pass (OPEN-CAPX-2).
- The **2022 Updated Certificate Policy Statement** (PL18-1), issued 2022-02-18, was made a draft on 2022-03-24.
  After the Secretary of Energy proposed termination under DOE Organization Act §403 (August 2025), FERC terminated
  the proceeding on 2025-09-12 and withdrew the draft, finding that the 1999 statement "continues to provide the
  appropriate framework" (FR 2025-17044; Morgan Lewis and Akin notes). The 2022 interim GHG statement's status
  (PL21-3) was not confirmed (OPEN-CAPX-3).
- **Order No. 871** (2020) barred authorizations to proceed with construction while rehearing of a certificate order
  was pending or possible (former 18 CFR 157.23). FERC waived it in June 2025 and removed it by a final rule issued
  2025-10-07 (FR 2025-19533; confirmation FR 2026-03658, 2026-02-24). §157.23 is absent from the eCFR current to
  2026-11-25 [FACT V-P; the versioner returned "No matching content"].

[DESIGN] The regime chain therefore has the state `AuthorizedPendingRehearing`: construction may start before
rehearing and review end, so a later vacatur strands spent capital. The chain prices that tail rather than assuming
it away.

### 27.4 NGA §7(c) certificates and their conditions

[FACT V-P, 15 U.S.C. 717f via law.cornell.edu, accessed 2026-11-27] A natural-gas company may not build or operate
jurisdictional facilities "unless there is in force … a certificate of public convenience and necessity" (§7(c)),
issued only on a finding that the service "is or will be required by the present or future public convenience and
necessity" (§7(e)). [FACT V-P, 18 CFR 157.20, eCFR current to 2026-11-25] General conditions: (a) void unless
accepted in writing within 30 days of the order (later where rehearing or review is pending); (b) construction
completed and in service within the period the order specifies; (e) "not transferable in any manner"; (f) not
"operated at pressures exceeding the maximum operating pressure set forth in Exhibit G-II".

[DESIGN] A certificate is a `LegalFact` (D-07) with order, docket, conditions, deadline and legal-status lattice
(rehearing pending, remanded without vacatur, vacated). Its 157.20(b) deadline is a `pev_` (INV-TRF-04). Its
157.20(f) pressure is a ceiling consumed by Hoop (§22) and Console (§23), never raised by a model (D-03).

### 27.5 The permit-regime chain (`rgc_`)

[DESIGN, B3 §8.3; after mining's `CountryRegime`, MP §23] A `RegimeChain` is a Markov chain over dated states with
cited transitions; regime shocks act as cash-flow transforms. Three families share one engine:

| Family | States |
|---|---|
| Permit and litigation | Concept → PreFiling → Filed → EnvironmentalReview(EA or EIS) → Certificated → RehearingPending → AuthorizedToProceed or AuthorizedPendingRehearing → UnderConstruction → InService; exits Remanded, Vacated, Cancelled{cause: owner withdrawal (an action) or external denial} |
| Rate regime (shared with §19) | Settled(moratorium to a date) → Open → §5Investigation → §4Pending(subject to refund) → Settled. Open → §4Pending is the owner's filing, an action of the evaluated policy, never a sampled transition (C-16) |
| Policy | Tax allowance (2018), ROE method (2020), oil index (five-year reviews), certificate policy (1999 / 2022 draft / 2025 termination), construction pending rehearing (2020 / 2025 removal) |

**Parallel permits** [DESIGN] gate `AuthorizedToProceed`. Certificate status and acceptance, work-package
authorization, permit conditions and expiry, litigation and stay status, financing approval and actual service start
are stored separately (D-07), and action eligibility is derived from their effective intersection by source order and
scope. A stay or an outstanding condition can block a work package after sanction, and shared calendar or litigation
shocks can correlate permit paths. Hazard fits stay separate from these legal facts, and unresolved states stay
visible to the sponsor. Fixtures test a partial authorization, a later stay, and independent progress of an
unaffected phase. Each sub-chain has its own clock:
- **NEPA.** [FACT V-S] *Seven County Infrastructure Coalition v. Eagle County* (2025-05-29) held that NEPA imposes
  no substantive environmental obligations and that courts owe substantial deference to agency scoping choices;
  FERC then revised its NEPA staff procedures (June 2025). [DESIGN] The `EnvironmentalReview → Remanded` hazard is
  fitted with a 2025 change-point, never a constant.
- **Clean Water Act §401.** [FACT V-P, 40 CFR 121.6] The certifying state's "reasonable period of time" may not exceed
  one year from receipt of the request. [FACT V-S] EPA proposed revisions on 2026-01-15 (91 FR 1732); no final rule was
  found as of 2026-11-27 (OPEN-CAPX-4), so chains use the 2023 rule. States: Requested, Granted, GrantedWithConditions,
  Denied, Waived.
- **Army Corps §404 and §10, ESA §7 consultation, state permits** (coastal zone, water, siting), and **litigation**
  (NGA §19 rehearing, then the courts of appeals; rights-of-way): sub-chains Requested, Issued, Challenged, Vacated.

**Controlled transitions** [DESIGN, C-16]. Some transitions are the owner's choice, such as a §4 filing, a
withdrawal or abandonment, or an FID deferral. These are actions of the evaluated policy, with legal timing guards.
They are carried on the shared scenario record as intervention markers, so a counterfactual changes the chosen action
without resampling unrelated shocks. Hazards cover only exogenous or strategically modelled events:
- complaints and Commission-initiated §5 actions;
- permit denials, vacaturs and litigation outcomes.

Responses, delay and recovery are conditional on the submitted action and the current state (§19.7.2). Historical
owner behaviour defines the null policy (§26.9) and never the transition law for an evaluated policy. Competing events
follow §19.7.2's ordered event rule, so each actual event has one proceeding lineage and one cash-flow effect.

**Mathematics.** Transition intensities λ_ij(t) are fitted with intervals on the GATE-OSN-REGIME cohort (below and
§27.6), with delayed entry and right censoring. The chain gives P(InService by T), the in-service date distribution
and the cost multiple along the state path. Competing exits are reported as cumulative incidence beside the
cause-specific rates. The option value is V(xop) = E[Σ_t δ^t·CF_owner(t)·1{InService ≤ t}] − E[Σ_t δ^t·Capex(t)].
Every CF term sits under a `cat_`, and contracted, conditional and forecast uncontracted revenue are separate
components (§27.1 doctrine 4). Static NPV is a separate column (G-CAPX-4).

**GATE-OSN-REGIME** [TARGET; B3 §7, C-14] fits the greenfield hazards on an inception cohort. Its denominator is
registered before any outcome is read: every interstate gas or liquids pipeline project whose application or
sanction date falls in a declared window, filtered by jurisdiction, project type, scale band and a contested-route
criterion, all fixed in advance.
- **Coverage.** The cohort includes completed, withdrawn, rejected, ongoing and revised projects, with delayed entry,
  right censoring, phase changes and changing exposure.
- **Cost and schedule.** Sanctioned-scope cost and scope growth are measured separately. Schedule duration is
  modelled jointly with inflation and cancellation.
- **Owner choices.** Owner withdrawal and FID deferral enter as policy actions (above), never as exogenous attrition.
- **Pass rule.** The gate passes only if all of the following hold: the denominator was published before fitting;
  every transition has a cited date; the overrun and cancellation hazards are fitted as intervals; the fit is shown
  with its sensitivity to the inclusion rule; and a time-split forecast on later entrants is scored.

Seven contested cases remain a challenge suite: Atlantic Coast, Mountain Valley, Constitution, PennEast, NESE,
Keystone XL and Dakota Access. Selection for controversy conditions on factors tied to both delay and outcome, and a
wide interval does not repair that bias. If only those cases can be assembled, the fit is labelled a scenario
generator for them, never a calibrated population hazard (OPEN-CAPX-10). KA-CAPX-07 checks the estimator first on a
synthetic cohort.

### 27.6 Reference-class priors

[DESIGN, after MP §23.5] Each prior is a `REFCLASS-` record with sources, sample, fit and label `Transferred`;
adjustments are shown on every record, never buried in the discount rate (G-CAPX-1).

| Class | Prior | Evidence | Test |
|---|---|---|---|
| REFCLASS-BROWN-01 (interstate looping and compression) | build multiple centred on the reported 5.6×, widened because realization is unobserved | B3 §1 #19 | KILL-OSN-MULT |
| REFCLASS-GREEN-01 (contested-route greenfield) | cost multiple with a blowout mode; cancellation hazard by regime state | the GATE-OSN-REGIME inception cohort (§27.5); MVP 2.2–2.7×, ACP and KXL as challenge cases | GATE-OSN-REGIME |
| REFCLASS-GP-01 (gathering build-outs) | V = h·(PDP decline + c_DUC·DUC + c_PUD·PUD), h a haircut on producer type curves | R4 §7.10 | M4, scoped (D-42) |

The cost multiple is M ~ (1 − π_b)·LogNormal(μ_c, σ_c) + π_b·LogNormal(μ_b, σ_b), a core and a blowout mode,
compared against a single lognormal on held-out projects; the hierarchy runs class → company effect → project, and
the company effect updates only from the company's own bitemporal approvals [DESIGN].

**The realized build multiple** [DESIGN, C-13] is `RealizedBuildMultiple = realized in-scope capital / realized
in-scope normalized EBITDA`.
- **Reconciliation.** Its record reconciles scope, ownership share, in-service dates, ramp-up, rates, quantities,
  variable costs and fixed costs against the sanctioned case. Normalized EBITDA is the first full year at run rate.
- **Attribution.** In-scope EBITDA is built from the project's own agreements and its incremental costs. A
  pipeline-level revenue or EBITDA change is not the project's effect, because rate cases, roll-offs and unrelated
  contracts also move it. A project without that attribution is `undecidable` for the kill.
- **Subscription sensitivity.** Sanctioned EBITDA already embeds the sanctioned subscription. A subscription
  sensitivity therefore scales only the scalable contribution margin, by s_real/s_sanction, and keeps fixed costs
  separate, because EBITDA is not proportional to utilization.
- **Bridge.** The record carries the bridge from the sanctioned to the realized multiple, with each factor sourced.
  The capital factors are scope growth, overrun and timing. The EBITDA factors are subscription, rate, fixed cost
  and ramp-up. A downgrade therefore names its driver.

Example [ILLUS; KA-CAPX-04]: sanctioned capex 400 and EBITDA 80 at 80% subscription is 5×. Dividing again by an
unchanged 0.8 would report 6.25×, which the pre-R5 form (C·M)/(E·s) did. With contribution margin 100 and fixed costs
20, a realized subscription of 60% gives EBITDA 100 × 0.6/0.8 − 20 = 55, which is 7.27×, not the 6.67× of a
proportional cut.

✖ **KILL-OSN-MULT** (B3 §7) [TARGET]. The cohort is the completed brownfield projects, registered before outcomes are
read. If the cohort's ratio of in-scope totals (Σ capital / Σ normalized EBITDA) exceeds 8×, H-B3-4 is downgraded and
REFCLASS-BROWN-01 widened. That estimand has the same form as the reported backlog multiple it tests.
- **Diagnostics.** The record also reports the median, capital-weighted quantiles and the mean of ratios. These answer
  other questions and never fire the kill. Example [ILLUS]: projects of 100/20, 100/4 and 200/40 give a mean of ratios
  of 11.67× but a ratio of totals of 6.25×.
- **Cancelled projects.** Projects cancelled before service are reported separately: their capital lost, the
  completion share, and an all-in multiple that adds their capital to the numerator. In the example, 50 of sunk
  capital gives 7.03×. They also enter portfolio PV.
- **Data.** The data are project-level disclosures for 2016–2025, together with the projects' agreements. Form 2
  pp. 204/216 additions against revenue changes are a screen only and never fire the kill.

### 27.7 Abandonment: NGA §7(b) and ARO

[FACT V-P, 15 U.S.C. 717f(b)] Abandoning jurisdictional facilities or service needs the Commission's permission
after due hearing, on a finding that supply is depleted or that "present or future public convenience or necessity
permit such abandonment". [FACT V-P, 18 CFR 157.18] The application states its reasons and carries exhibits
including T (related proceedings), U (contracts bearing on the abandonment) and V (a flow diagram of daily design
capacity after abandonment), plus an environmental report unless categorically excluded (§380.4(a)(28)–(29)).
[FACT V-P, 49 CFR 192.727, 195.59] A gas pipeline abandoned in place "must be disconnected from all sources and
supplies of gas; purged of gas; … and sealed at the ends"; for liquids, the last operator reports abandoned offshore
facilities and onshore facilities crossing a commercially navigable waterway.

[DESIGN] `abn_` (§26.3) links three things. *The regulatory path:* a §7(b) application, or for ICA oil carriers no
FERC certificate step, with abandonment under PHMSA and state rules (per carrier, OPEN-CAPX-5).

*The ARO* (C-10). The abandonment decision is new information for the segment's §25.4.4 record:
- A recognized obligation is revised. Narrower timing or a changed method adjusts its measurement through layers,
  never through a second recognition.
- An `UnrecognizedNotEstimable` obligation is recognized initially when the decision supplies a supportable
  settlement range, at the current credit-adjusted risk-free rate.
- A removal or restoration condition first imposed by the §7(b) order or a permit is a new obligation incurred then.
- Deferring the decision never removes an existing obligation.

Any gap between the recognized cost and negative net salvage already collected becomes a regulatory asset or
liability (§25.4.3), and the three balances stay separate (§25.4.4). *The capacity rights:* affected `cr_` are
re-pointed, released or
terminated per Firm (§16), so no contract quantity is left without a path. Conversion of service (gas to liquids or
CO₂) is an alternative with its own certificate or permit chain.

### 27.8 The capital program (`cpg_`)

[DESIGN, after MP §23.2–23.3; B3 §8.3] Every capital alternative is a candidate over one shared scenario index:

| Candidate | First stage | Recourse | Value basis |
|---|---|---|---|
| Sustaining and integrity capex | fund or defer elective lines; floor lines are fixed by action ID (below) | catch up later at higher cost | Δexpected loss and ΔCVaR of loss of containment and outage; deferral flatters DCF and raises the sealed hazard |
| Brownfield `xop_` | stage k | downsize, phase, stop | contracted, conditional and forecast uncontracted components, kept separate (§27.1 doctrine 4), under the reference-class prior |
| Greenfield `xop_` + `rgc_` | stage k | as above, plus regime exits | the §27.5 option value |
| Acquisition `aqc_`; divestiture or abandonment `abn_` | bid; file or sell | integrate, divest; withdraw | §27.9; §27.7 |
| JV stake, unit buyback, distribution policy, debt | buy, repurchase, set, issue | — | fixed-cohort wealth (below) under liquidity constraints |

**Whose value** [DESIGN, C-17; D-40]. The objective is the owner-captured value after reset that is attributable to a
fixed, named initial ownership cohort at the program anchor, ΔW_cohort. It counts the dated distributions and
buyback proceeds that cohort receives, plus the value of its retained claims, net of its contributions.
- **Reconciliation.** ΔW_cohort reconciles to enterprise value, net debt, preferred interests, minorities and JV
  interests, dilution, tax and financing costs. Every financing inflow carries its matching claim or repayment
  obligation.
- **Transfers.** A buyback or issue at a price different from independently supported intrinsic value is shown as a
  transfer between named continuing and exiting holders, never as created value.
- **Per-unit metrics.** DCF per unit and value per unit are outputs with a stated denominator and date, never the
  objective.
- **Cash.** Liquidity and covenant constraints still bind on the entity's actual cash, and JV cash follows actual
  ownership and distribution rights.

Example [ILLUS; KA-CAPX-05]: take an entity worth 1,000 with 100 units and no debt. Buying back 10 units at 10 leaves
cohort wealth at 1,000. Buying them at 8 gives the 90 continuing units +20 and the 10 exiting units −20. A 100
debt-financed buyback at 10 shows enterprise PV per unit of 11.11 unless the new debt claim is netted, which gives
10.

**Optimization** [DESIGN]. Maximize E[ΔW_cohort] with every `AssessmentPlan.floor_actions[]` ID
(§22.9) fixed at its scope and original deadline as a constraint, never a decision variable (D-03). If the floor
actions do not fit within the liquidity floor or a covenant, the program returns `infeasible{floor}` with the
shortfall by date and the financing candidates that would close it, keeps every floor action and emits the D-03
discrepancy (§22.10). It never drops or defers a floor action to restore feasibility; a candidate that does is refused
with FPLINE-REF-402, as in §19.7.3. Subject to that, the program respects dated cash and financing availability, a
liquidity floor, the leverage covenant (hard, because breaching it is a real harm), legal covenants and a coverage
floor. Each stage decision is indexed by the observable history and state available at that stage, so scenarios
with the same information history share a decision until an observation distinguishes them; an unrestricted
per-scenario leaf solve is labelled a perfect-information relaxation, never a program value. The tail
constraint is on losses L_s = −ΔPV_s with normalized scenario weights w_s, by Rockafellar–Uryasev: η + Σ_s w_s·z_s/(1 −
α) ≤ loss_budget, z_s ≥ L_s − η, z_s ≥ 0. The solver targets a certified ≤0.5% MILP gap; a time-limited or
greedy-plus-Lagrangian fallback, which never relaxes or prices a floor constraint (FPLINE-REF-280), reports its
feasible incumbent and, where available, a separately certified bound
[TARGET, after MP §23.3]. The **scenario index** draws jointly Henry Hub and basis by hub, NGL and crude prices,
producer activity by basin, demand pull (LNG and power), steel and labour inflation, interest rates, execution, regime
chains and weather, because a freeze-off hits receipts and demand together, which marginals miss (R4 §7.10). Interest
rates (the risk-free rate and credit spreads) move ROE_allowed through PL19-4's CAPM leg (§19.5), the cost of service
and refinancing cost against the leverage covenant. They never change the owner-PV discount rate, which stays D-24's
preregistered rate with its three-rate sign check, and ROE_allowed stays an interval until GATE-TRF-02 passes.

**Market feedback** [DESIGN, C-22, X-04]. The scenario index's prices are exogenous `PriceTaker` draws (§15.3.5).
Alternatives share the exogenous weather, supply, demand, outage and competitor-policy draws; they need not share
endogenous cleared prices.
- **Before qualification.** Until the `MarketClearing` tier qualifies (§15.3.5, §15.8, §31.5; X-04), some candidates can move
  congestion or basis materially, as the §15.3.5 impact test decides: an expansion, a bypass, a reversal or competing
  capacity. Such a candidate carries a `PriceTaker` scope limitation and a congestion-feedback sensitivity in its
  record, and claims no full economic fidelity.
- **Value terms.** Its value terms separate scarcity value, tariff payment and owner-captured cash through `cat_`
  (§19.7.3), so relieving a bottleneck never credits the scarcity rent the project removes.
- **After qualification.** Once the tier qualifies, such candidates are valued on cleared prices for each
  alternative's own network, under the physical and legal envelopes.

**Stability under resampling:** selection frequency over ≥200 bootstrap resamples; below 0.8 the program is flagged
"fragile" with its runner-up (G-CAPX-3). **KPI price list:** DCF per unit, leverage targets, coverage and ROIC are soft
constraints priced by sensitivity re-solves at named KPI levels, so a board sees how feasible project selection,
objective and gap change ("holding coverage ≥ 1.2× costs $Y of E[PV]"). A MILP's relaxation duals are not valid shadow
prices, so any convex-relaxation dual carries its relaxation label. A KPI review triggers when a measured finite
objective loss exceeds 5% of program E[PV] [TARGET, after MP §23.6]. ROIC and `ReturnOnRateBase` (§25.7) penalize
long-gestation projects because capital rises years before EBIT; the price list makes that bias visible.

### 27.9 Dealroom: acquisition cases, diligence twins, synergies and valuation

**The AcquisitionCase (`aqc_`) is a CompanyBrief frozen at announcement, plus a deal** [DESIGN, B3 §8.1 row 6;
IW-02]: anchor; consideration, premium and implied EV/EBITDA; the target's `CompanyBrief` (`cbr_`) at that anchor,
which already joins its public objects (FilingFacts with evidence class `Reported{ff_}`, the 549B ladder, Page 700
and Form 2 screens, the PHMSA public integrity evidence profile, incidents, open dockets); financing; required
approvals (a certificate "is not transferable in any manner", 157.20(e), so a change of holder needs Commission
action; also HSR); and the market's reaction as a registered resolving observable. Later facts create new versions;
retrospective records (§26.10) read only the frozen one.

**The CompanyBrief** (`cbr_`, IW-02) is defined once in §44.3. §27 owns the copy frozen inside `aqc_` at announcement
and its diligence use. The digest is a pure function of (anchor, subject, principal, registry epoch), so the frozen
copy regenerates byte-identically. B2 feeds `red_`, B4 feeds `rcd_`, and B6 feeds `igp_` and diligence.

**The diligence twin** [DESIGN, B5 §8.5 M4] is an outside-in twin of the target from public data only. For an
in-scope Canadian case it freezes a CER condition table and ties each condition's status and scope to its instrument
in REGDOCS, reporting any conflict or missing authority before the related approval is valued (§46.11). Its gap list
starts from the brief's B9 section, and DR's "operator data required" list (its 42 questions) adds `DiligenceGap`
items, each holding the value-at-risk bound it leaves open. A gap is never filled with a modelled number presented
as diligence.

**The acquisition policy** [DESIGN, C-19]. `acq_` values a bid as a policy, not as a price against a fixed asset. Its
tree carries:
- P(accept │ bid, seller type, information);
- the competition regime: bilateral, competing bids or an auction;
- conditional diligence access, with the data-room vintage at each step;
- financing availability and failure to close;
- indemnity and escrow collectability;
- post-close operating choices.

Rules:
- **Accepting distribution.** The asset is priced on the distribution of targets that would actually accept the
  winning or accepted bid. A lower bid that only liability-bearing sellers accept is valued on those sellers.
- **Contingent claims.** A representation, warranty, indemnity or escrow is a contingent claim on a counterparty,
  with collection risk. It never removes the physical liability, which stays in the target's records, including its
  §25.4.4 retirement obligations. An ARO embodied in the price is recognized at acquisition (§25.4.4).
- **Late diligence.** Diligence that arrives after the bid is irrevocable has zero value for the bid. It is valued
  only for later choices.
- **No default.** Appendix D.5's independent acceptance (P = 0.4 regardless of the liability) is a toy assumption,
  never the engine's default. The acceptance model shows its evidence class. Without deal-level evidence it is a
  registered scenario range (OPEN-CAPX-9).

Example [ILLUS; KA-CAPX-06]: on D.5's numbers, suppose every liability-bearing seller accepts the 1,000 bid while the
overall acceptance rate stays 0.4. Then P(liability │ accepted) is 0.375, and the bid's EV falls from +13.4 to −0.1,
so walking away wins. Each step freezes its observable information in a new `aqc_` version (INV-CAPX-04) and in its
`acq_` record (§26.3).

**Synergies with named beneficiaries** [DESIGN, H-B3-6 restated]. Each synergy is a value term with a `cat_`: cost
synergies on a cost-of-service pipeline are owner value only until the next reset (so they carry `rhz_`); fuel and
LAUF synergies on a tracker pipeline accrue to shippers; commercial synergies need the contract that captures them.
[FACT, D-38] B3 records fuel and LAUF recovery in kind for 81 of 100 sampled interstate gas pipelines in FY2023 and 84
of 104 in FY2024 (about 81%), so a fuel or LAUF synergy defaults to shipper value unless the target's tariff basis
shows otherwise. For the roughly 19% that do not recover in kind, owner capture is estimated per system
(`OPEN-THESIS-1`); the ≤2.5%-of-revenue owner-savings screen is [HYP] and applies to in-kind systems only. A case
passes only if at least 90% of target EBITDA traces to contract mechanics (DR L279) [TARGET].

**Valuation, in columns, never blended silently:** DCF (unlevered FCF = EBITDA − cash taxes − capex − ΔNWC at a
named WACC, terminal value by Gordon growth and by exit multiple, both shown); trading multiples of named comparables
at a dated anchor; precedent transactions by asset class (DR's table), never across classes; EV / rate base, since
under the original-cost rule a premium over net original cost is booked in 114/115 and is not recovered in
cost-of-service rates without Commission action [DESIGN reading of Part 201; OPEN-CAPX-6]; and build-versus-buy
parity ($ per Dth/d, or per inch-mile) against REFCLASS-BROWN-01.

### 27.10 Objects

| Object (prefix) | Key fields | Crate |
|---|---|---|
| `ExpansionOption` (`xop_`) | stages (§27.2), capacity, precedent-agreement `cr_`, cost prior, `rgc_`, AFUDC project id | `fpline-openseason` |
| `RegimeChain` (`rgc_`) | family, states, dated cited transitions, fitted intensities with intervals | `fpline-openseason` |
| `RefClass` (`REFCLASS-`) | members, registered cohort denominator and inclusion rule (§27.5), fit, adjustments, label; any row used for a UU ε or floor carries the §10.3 ReferenceClass fields (AM-40) | `fpline-openseason` |
| `CapitalProgram` (`cpg_`) | candidates, initial ownership cohort and anchor (§27.8), scenario information sets, dated budgets, floors, covenants, loss CVaR, KPI sensitivities, selection frequency, market-feedback scope | `fpline-openseason` |
| `IntegrityProgram` (`igp_`), `AbandonmentFiling` (`abn_`) | §26.3 record schemas. M4 includes both in BD-218, with WF-03's deterministic floor and funding path available independently of elective integrity ranking qualification (§26.13). | `fpline-decide` |
| `AcquisitionCase` (`aqc_`); `DiligenceGap` (`dgp_`) | §27.9, including the acceptance model and competition regime; question, data required, value-at-risk bound, state | `fpline-dealroom` |
| `Synergy` (`syn_`); `Valuation` (`val_`) | mechanism, `cat_`, beneficiary, hazard; method, inputs, anchor, outputs as Claims | `fpline-dealroom` |

### 27.11 Invariants, guards and refusals

| ID | Invariant [DESIGN] |
|---|---|
| INV-CAPX-01 | Contracted, conditional and forecast uncontracted value are separate lines. Only supported executed rights (a precedent-agreement `cr_`, probability-weighted by its conditions precedent, or a firm agreement) enter contracted backlog or firm financing coverage (§27.1 doctrine 4). |
| INV-CAPX-02 | Every greenfield or contested-route `xop_` carries an `rgc_` and a REFCLASS adjustment. |
| INV-CAPX-03 | Option value and static NPV are separate lines. |
| INV-CAPX-04 | An `aqc_` is immutable after its anchor; corrections are new versions. |
| INV-CAPX-05 | Every synergy names a mechanism and a beneficiary; unattributed synergy is system value. |
| INV-CAPX-06 | Sustaining and integrity capex is valued as risk reduction against the sealed hazards the gym scores. |
| INV-CAPX-07 | Every certificate's 157.20(b) deadline and every permit clock is a `pev_`. |
| INV-CAPX-08 | Capital-program value is fixed-cohort wealth. Every financing inflow, buyback and distribution carries its matching claim or obligation, and a transfer between holders is never shown as created value (§27.8). |
| INV-CAPX-09 | An acquisition bid is valued on the distribution of targets that would accept it. An indemnity or escrow is a claim with collection risk and never removes the physical liability (§27.9). |

Guards: **G-CAPX-1** a capital record without its reference-class adjustment shown → refuse; **G-CAPX-2** portfolio
CVaR from marginals → refuse; **G-CAPX-3** selection frequency < 0.8 → flag "fragile", show the runner-up;
**G-CAPX-4** option value merged into NPV → refuse; **G-CAPX-5** a valuation that blends methods without showing
each → refuse; **G-CAPX-6** a realized build multiple without its scope reconciliation, or with a subscription factor
applied to an EBITDA that already embeds it (§27.6) → refuse; **G-CAPX-7** a capital objective stated per unit
without its cohort, or a financing inflow without its matching claim (§27.8) → refuse; **G-CAPX-8** an owner-chosen
transition (a filing, withdrawal or deferral) drawn from a hazard under an evaluated policy (§27.5) → refuse.

Refusals [DESIGN; §7.6, collision C9]. Evidence (2xx, Manifold's 280–299 block): FPLINE-REF-288
UncontractedEbitda, uncontracted value presented as contracted backlog, in the contracted subtotal or as firm
financing coverage (C-12); FPLINE-REF-289 GreenfieldWithoutRegimeChain; FPLINE-REF-290
PassThroughCreditedToOwner, a synergy credited to the owner that the tariff passes to shippers; FPLINE-REF-291
AcquisitionCaseEditedAfterAnchor. Legality (7xx, Openseason and Dealroom's 790–794): FPLINE-REF-790
AboveCertificatedMaop, operation above the certificated maximum pressure (157.20(f)); FPLINE-REF-791
InServiceAfterDeadline, in-service after the 157.20(b) deadline without an extension order; FPLINE-REF-792
CertificateTransferUnapproved; FPLINE-REF-793 AbandonmentUnauthorized, abandonment of jurisdictional facilities or
service without §7(b) authorization; FPLINE-REF-794 AbandonmentStrandsRight, abandonment that strands a `cr_`.
Construction or service before the certificate is Firm's FPLINE-REF-730 (§16, cited here).

### 27.12 Agent surface, gym hooks and public data

Verbs (§44.3): `fpline openseason option run` and `openseason stage run` (an `xop_` and its next-stage `oss_` or `fid_`),
`openseason regime show` (state, hazards, P(InService by T)), `fpline refclass show <id>`, `openseason program run`
(portfolio, feasible incumbent, bound, KPI sensitivities, selection frequency), `fpline dealroom case register`
(prepare; record → `aqc`), `dealroom diligence run` (gaps with value-at-risk bounds) and `dealroom value run` (the
columns). `fpline company show --brief` is the read that every Dealroom recipe starts from.

**Gym** [DESIGN]. *Simulated:* demand behind open seasons, overrun draws, regime transitions (drawn per ensemble
member from REFCLASS intervals), bidders and sellers whose private types drive acceptance (§27.9), abandonment
approvals. *Sealed:* each project's true cost
multiple and regime path, the target's hidden integrity and contract liabilities, true synergies. *Observed:* posted
season results, orders, public cost filings, the target's public objects. *Scored:* owner PV after reset against the
null manager as paired differences, interval G and the D-21 release rule (§26.9); tail losses (cancellations,
stranded capex under `AuthorizedPendingRehearing`); forecast skill on registered build multiples and in-service
dates. Capital actions enter gym v2 at M4 (D-12).

**Public data** (R6 §3.14, §17): data.ferc.gov dataset 27 and FERC's major-projects lists give stage dates;
certificate applications (Exhibit K cost estimates) and orders give sanctioned costs, conditions and deadlines;
Form 2 pp. 204–209 and 216 give additions and CWIP as `Reported{ff_}` facts, a screen only for KILL-OSN-MULT (§27.6);
the inception cohort of GATE-OSN-REGIME is enumerated from these no-key sources (§27.5); SEC 10-K, 8-K and
40-F give backlog multiples, impairments and deal terms; EIA's pipeline projects tracker gives a docket crosswalk.
Keyed dataset 27 is `refused` under `OPEN-DATA-KEY`'s default, so only no-key sources feed the reference classes.

### 27.13 Known-answer tests, gates and milestones

| ID | Test | Threshold [TARGET] | When |
|---|---|---|---|
| KA-CAPX-01 | §27.2 looping ratios against Linepack's steady solve on a single-segment fixture | ≤1% | M3 |
| KA-CAPX-02 | The loss-CVaR constraint equals the weighted sorted-tail average of scenario losses L_s = −ΔPV_s, with unequal weights | exact | M4 |
| KA-CAPX-03 | Brute-force parity of the program on ≤20 binaries, including two leaves sharing a pre-signal decision, mandatory spend, a floor action that the liquidity floor makes infeasible, and a discrete KPI sensitivity jump | exact feasible value and actions; a perfect-information substitution fails; the infeasible case returns `infeasible{floor}` with every floor action ID kept | M4 |
| (§27.5, §27.6) | GATE-OSN-REGIME and KILL-OSN-MULT, owned by §27.5 and §27.6 | as defined there | M1 collection to M4 |
| GATE-CAPX-01 | Bitemporal hindcast of ≥5 past expansion decisions, as known at FID, scored against outcomes | reported with the chain's Brier score | M4 |
| GATE-CAPX-02 | Five `aqc_` frozen from public announcements reproduce each deal's announced EV and multiple, and their embedded briefs regenerate byte-identically at the anchor | exact to filed figures | M4 |
| KA-CAPX-04 | Realized build multiple (§27.6, C-13): unchanged subscription (400/80 = 5×, never 6.25×); 100% → 80%; a tariff change at fixed quantity; partial-year startup; equal capital with different fixed costs; a cancellation; a portfolio whose mean of ratios (11.67×) differs from its ratio of totals (6.25×) | exact; G-CAPX-6 refuses the double-applied subscription | M4 |
| KA-CAPX-05 | Fixed-cohort wealth (§27.8, C-17): a frictionless fair-value buyback and a fair-value issue are neutral before costs; a debt-financed distribution preserves the enterprise/equity bridge; a below-value buyback shows the transfer between named holders; JV cash follows actual ownership and distribution rights | exact; every financing inflow matched | M4 |
| KA-CAPX-06 | Acquisition policy (§27.9, C-19): independent acceptance reproduces D.5 (EV 13.4); adverse selection flips the low bid (−0.1); a competitive winner's-curse case; diligence after an irrevocable bid has zero bid value; escrow exhausted by correlated claims; failure to close after financing disappears | exact signs and values | M4 |
| KA-CAPX-07 | Regime-cohort estimator (§27.5, C-14) on a fully enumerated synthetic cohort with delayed entry and right censoring: it recovers the known hazards, and deliberately selecting only disputed or only completed projects shows the bias | recovery within the preregistered tolerance; both selected books flagged biased; censored projects kept | M4 |

Milestones: **M1** reference-class collection begins (collection may precede use, D-12), including the registered
GATE-OSN-REGIME denominator; **M2** the rate-regime family
of `rgc_`, shared with §19, and Q-CAPX-03 on the real-company brief; **M4** `xop_`, the permit family,
REFCLASS-BROWN-01 and GREEN-01, `cpg_`, `aqc_` and the diligence twin in gym v2 (D-12 M4: capital, counterparty and
expansion decisions), with `abn_`, its ARO layers and REFCLASS-GP-01 (scoped, D-42; §27.6), so that `cpg_`'s
abandonment candidates exist when the program does; KA-CAPX-04 to -07 and the lab's stage L0 (§27.14); the investor
channel follows its own evidence gates (D-12, B5 §8.5); **M6** multi-system capital campaigns and the lab's stages L1
and L2 (§27.14). Nothing in §27 is placed at M5, which FINAL D-12 reserves for D-33.

### 27.14 The contract-design and acquisition laboratory (X-07)

**Capability** [DESIGN; a planned, gated program; X-07]. The lab searches lawful contract structures and transaction
terms for one capacity or one target, keeping physical deliverability and an exact allocation of value. Its
dimensions are:
- the rate form: recourse, discounted, negotiated fixed, and basis-linked negotiated where authority exists (§16.3.6;
  AM-50);
- the reservation and usage split;
- hourly flexibility and intraday rights (§16; C-03);
- recall rights;
- make-up-credit vintages (§16.3.8; C-09);
- collateral and cure periods (§16.3.7; C-05);
- linefill funding and title (§18; C-08);
- escrow and staged diligence (§27.9).

It reports which terms create surplus, which only transfer it, and which make a project financeable. Valuing a
supplied contract is a special case.

| Stage | Content | Depends on | Earliest |
|---|---|---|---|
| L0 | The identities the lab relies on, which the M4 capital engine needs anyway: the realized-multiple record (KA-CAPX-04), fixed-cohort wealth (KA-CAPX-05) and the acquisition policy (KA-CAPX-06) | BD-218, gym v2 with capital | M4 |
| L1 | A constrained menu of two or three lawful rate forms for the same capacity on one corridor. It includes shipper participation and outside options, collateral, the carrier's linefill funding and contingent obligations, and a verified firm-deliverability envelope. It reports total surplus, owner PV, shipper PV and downside exposure, each separately | L0; authority propositions for each rate form (§15.3.1, §16.3.6; C-01, C-21); the `DeliverabilityEnvelope` (§16.3.1, §27.2; C-04) on M3-qualified steady physics; credit lots (C-09); default and cure events (C-05); `CaptureAttribution` (§19.7.3) | M6 |
| L2 | The acquisition extension: acceptance and diligence conditional on seller information and competing bids; a lower bid priced on the targets that would accept it; indemnities as claims with collection risk | L0; `aqc_` and `acq_` (M4) | M6 |
| L3 | Term search beyond a fixed menu, with endogenous market responses from the `MarketClearing` tier | L1; the X-04 tier qualified (§15.3.5, §15.8, §31.5) | the post-M6 frontier lane (§55.12) |

M5 is reserved for D-33 (FINAL D-12), so no stage sits there, and no stage enters an M0–M2 acceptance closure.

**Qualification** [TARGET]:

| ID | Test | Pass | When |
|---|---|---|---|
| GATE-CAPX-03 | Conservation on every L1 menu candidate. Owner, shipper, lender and counterparty cash and claims sum to total surplus, with no unmatched term. A fair-value financing transaction is neutral before costs. A right already consumed, released or suspended cannot be sold again. A basis-linked rate changes owner and shipper shares without creating surplus. Withholding fails whatever the rate formula | exact; 0 unmatched terms | M6 (L1) |
| GATE-CAPX-04 | The L2 lab re-runs KA-CAPX-06 inside its search and adds an auction fixture whose winner's curse it recovers | each fixture's sign and ordering exact | M6 (L2) |

✖ **KILL-CAPX-LAB** [TARGET]. Any invented surplus, meaning a GATE-CAPX-03 failure, withdraws the lab's outputs until
fixed. If the L1 menu changes no ranking among its rate forms, and no owner/shipper split by more than the record's
flip margin, on every registered fixture and GATE-CAPX-01 hindcast case, the lab retires to a valuation-only tool.
Without a qualified `MarketClearing` tier, L3 stays unscheduled, and L1–L2 outputs carry the `PriceTaker` scope
limitation (§27.8).

**Conduct and surface** [DESIGN]:
- **Advisory only.** The lab's outputs are decision records under D-01 and D-02, with all ten flags false. The system
  never offers a term to a shipper or seller.
- **Legality first.** `lgl_` removes known illegal terms before valuation under §26.4, including independently
  decidable undue discrimination (711, §7.6), capacity withholding (727) and information-wall breaches (3xx).
  Context-dependent conduct goes through §26.4's post-episode audit (BDF-169).
- **Runs in the gym.** The lab runs in gym v2 and later and in Shadow analysis, never against real counterparties.
- **No new verbs or crates.** It uses existing verbs: `openseason option run` with a registered term menu,
  `dealroom value run`, and `manifold record run`. It lives in `fpline-openseason` and `fpline-dealroom`.
- **Opens.** OPEN-CAPX-8 covers shipper participation and outside-option evidence. OPEN-CAPX-9 covers acceptance
  evidence, shared with §27.9.

### 27.15 OPEN items

Open: OPEN-CAPX-1 to OPEN-CAPX-10, as §54.4 states them (`fpline open list --section 27`).
- **OPEN-CAPX-8.** What evidence supports shipper participation, outside options and willingness to pay for
  alternative rate forms? The default is synthetic populations labelled `ModelConditional`. It blocks any real-system
  claim from the lab (§27.14).
- **OPEN-CAPX-9.** What evidence supports seller acceptance as a function of bid and seller type? Rejected bids are
  rarely public. The default is a registered scenario range. It blocks a calibrated acceptance claim (§27.9).
- **OPEN-CAPX-10.** Can a complete inception cohort be enumerated from no-key sources? The default is that, if it
  cannot, REFCLASS-GREEN-01 is labelled a scenario generator for the challenge cases. It blocks a population-hazard
  claim (§27.5).

## 28. Stamp: registers, filings and disclosure

Crates [DESIGN; Cx-free; §42]: `fpline-stamp` (renderers, drafts, disclosure acts); its XBRL concept map in
`registries/ferc_xbrl_concepts/` loads through the layer-V `fpline-filing`, shared with Survey's ingest (Part VI).

### 28.1 Purpose and doctrine

Stamp turns the books, measurement balances, asset register and integrity evidence into drafts of what pipelines
file with FERC, PHMSA, EIA, EPA and the SEC, and delivers the investor channel at M4. Reader questions (IW-03):

| Q-id | Reader | Question | Recipe | M |
|---|---|---|---|---|
| Q-FILE-01 | Controller | "Which filings fall due for {entity} in the next 90 days, and which drafts have gaps?" | `stamp calendar show` → `stamp draft diff` | M2 |
| Q-FILE-02 | Rates analyst | "Does {cid}'s filed Page 700 for {year} re-render from its FilingFacts, and where does it differ?" | `filing get` → `stamp draft diff` | M1 |
| Q-FILE-03 | Gym agent | "Draft Form 2 for {period}, with every gap and failed edit check listed." | `stamp calendar show` → stops at `stamp draft prepare` | M2 |

1. **Stamp never files** [DESIGN, D-02]. All ten D-02 flags, including `filing_claim`, `regulatory_compliance_claim`
   and `tariff_effectiveness_claim`, are wired false on every output, enforced by a static check, and every page
   carries the watermark "DRAFT — prepared by franken_pipelines for a human filer; not filed; not a certification".
   Every rendered sentence passes the unified wording lint (§28.3), so no draft *asserts* a flag's content either.
2. **Filing evidence [DESIGN].** A human's external filing is evidenced by a `DisclosureAct` (`dsa_`) binding the
   filer, accession, filed time and vintage, draft and digest, and every difference between draft and filing.
   In Gym, the sealed `FilingOfficer` persona acts on the §28.9 submission and the environment records a matched
   `SimAct` and disclosure record (D-01, §6.5).
3. **Store once, render many** [after MP §24.1]. Sources are stored once with full uncertainty; renderers are
   versioned per form and form year, because forms and taxonomies change every year.
4. **A missing input is a gap, never a plug.** A draft lists each missing line with the evidence that would fill
   it, and an unknown or unasked integrity value prints `NotObservable`, never zero or complete (D-33). A refund
   amount, refund interest or payment date that needs a production day count or payment boundary is such a gap,
   carrying §25.4.6's exposure, until §8.4's sourced cases qualify it (BDF-106).
5. **Shadow evidence [DESIGN].** Stamp may re-render independently ingested FilingFacts as a round-trip test
   (§28.6). An owner-approved ShadowOperator may register corroborated evidence of the operator's own prior act
   under §28.9. Shadow has no minter or dispatch (D-01, §6.4).

### 28.2 The filing register

| Filing | Rule and edition (eCFR current to 2026-11-25 unless marked; IW-08 re-verifies editions) | Who files | Due | Sources |
|---|---|---|---|---|
| FERC Form 2 | 18 CFR 260.1 | Major gas companies: > 50 million Dth transported or stored for a fee in each of the three previous years | April 18 | Ledger FERC book; Prover (p. 520); Linepack, Alignment (pp. 508–509, 518); Firm (pp. 299, 313) |
| FERC Form 2-A | 260.2 and Form 2/2-A/3-Q filing instructions §II | Nonmajor gas companies below the Form 2 filing threshold with > 200,000 Dth of total gas sales or volume transactions in each of the three previous calendar years | April 18 | As Form 2 |
| FERC Form 3-Q (gas) | 260.300(b)(1)–(3) and Form 2/2-A/3-Q filing instructions §II | Major and Nonmajor gas companies required to submit Form 2 or Form 2-A under the preceding tests | 60 days after quarter-end (major), 70 (nonmajor) | Ledger quarterly folds |
| FERC Form 6 with Page 700 | 357.2(a) | Full form for ICA §20 carriers with annual jurisdictional operating revenues ≥ $500,000 in each of the three previous calendar years, with projected data for newly established entities. The §357.2(a)(2) tier files pages 1, 301 and 700, and the (a)(3) tier files pages 1 and 700 | April 18 | Ledger; Batch (barrels, barrel-miles); Tariff `cos()` |
| FERC Form 6-Q | 357.4(b)(1), (b)(2)(vii) | Oil pipeline companies subject to ICA §20. Form 6/6-Q filing instructions §II(a) expressly includes full Form 6 filers. See the applicability rule below | 70 days after quarter-end | Ledger quarterly folds |
| PHMSA F 7100.2-1 | 49 CFR 191.17(a)(1) | Transmission, offshore and regulated onshore gathering | March 15 | Alignment; Pigtrap; Girth; Hoop |
| PHMSA F 7000-1.1 | 49 CFR 195.49 | Hazardous liquid operators; separate reports for crude, HVL, products, CO₂, fuel-grade ethanol, with state sections | June 15 | As above |
| PHMSA F 7100.4-1 | 191.17(c) | Underground storage operators | March 15 | Cushion (§20) |
| PHMSA safety-related condition report | 49 CFR 191.23 and 191.25 (gas); 195.55 and 195.56 (liquids) | Operators, for a listed condition on facilities in service, with the exceptions of 191.23(b) and 195.55(b) | Event-driven: received within 5 working days after an operator's representative first determines the condition exists, and no later than 10 working days after discovery (191.25(a), 195.56(a)); a gas-transmission MAOP exceedance within 5 calendar days (191.25(b)) (`OB-SRC-5WD`, `OB-SRC-MAOP-5CD`) | Alignment, Girth, Hoop and Tailboard, through the §23.9 condition workflow |
| PHMSA telephonic notice and 48-hour follow-up | 49 CFR 191.5 (gas); 195.52 (liquids) [FACT, eCFR T49@2026-11-12, re-read 2026-11-28] | Operators, for a 191.3 incident or a 195.52(a) accident | Event-driven: no later than one hour after confirmed discovery; revised or confirmed within 48 hours after confirmed discovery, to the extent practicable (191.5(a), (c); 195.52(a), (d)) (`OB-NRC-1H`, `OB-NRC-48H`) | Tailboard's reportability automaton (§23.9); Blowdown's release estimate (§24.3) |
| PHMSA incident report (gas, F 7100.2) or accident report (liquids, F 7000-1), with supplements | 49 CFR 191.15 (gas); 195.50 and 195.54 (liquids) [FACT, same reading] | Operators, for a 191.3 incident or a 195.50 accident | Event-driven: gas as soon as practicable but not more than 30 days after detection, and a supplement as soon as practicable after additional related information (191.15(a), (d)); liquids not later than 30 days after discovery, and a supplement within 30 days of changed or added information (195.54(a), (b)) (`OB-INCIDENT-RPT`, `OB-INCIDENT-SUPP`) | Tailboard (§23.9); Blowdown (§24.3); Hoop; Ledger (cost and property-damage estimates) |
| EIA-176; EIA-191 | EIA surveys [FACT V-S, R6 §5.3–5.4] | Gas companies incl. interstate pipelines; storage operators | annual; monthly | Prover deliveries by state and sector; Cushion |
| EPA GHGRP Subpart W | 40 CFR 98 Subpart W; segments include onshore transmission compression and transmission pipelines (98.230(a)(4), (10)) | Facilities over the threshold | per reporting year (§24.2) | Blowdown (§24) |
| SEC 10-K, 10-Q, 8-K | Exchange Act; non-GAAP under 17 CFR 244.100 (Regulation G) | Listed parents | per SEC rules | Ledger metrics; Dealroom |
| NGA §4 rate-filing package | 18 CFR Part 154: the 154.303 test period; the statements of 154.312, or 154.313's schedules for a minor rate change | The pipeline, for a general or minor rate change (§19.5) | Filed and posted 30–60 days before the proposed effective date, unless waived (154.207) | Tariff `cos()` and rate design; Ledger; Firm billing determinants; Prover |
| NGA §7(c) and §7(b) applications | 18 CFR Part 157, Subpart A: the 157.14 exhibits for a certificate; the 157.18 exhibits for abandonment | The pipeline, for new facilities or service (§27.3–§27.4), or for abandonment (§27.7) | When filed; no periodic date | Openseason `xop_`; Manifold `oss_`, `fid_`, `abn_`; Alignment; Linepack capacity runs; Ledger (cost estimates, ARO) |
| Tariff and compliance filings (eTariff) | Part 154 (gas); Part 341 (oil), with index changes under 342.3 and cost-of-service filings under Part 346 | The pipeline or carrier, for tariff changes, compliance with an order and index changes | 30–60 days' notice unless waived or otherwise authorized (154.207, 341.2(b)); an index change may be filed at any time within the ceiling of the index year that starts 1 July, whose index FERC publishes before 1 June (342.3(a), (c)–(d)) | Tariff (§19); Ratebase (§19.8) |

Newly established gas companies use projected data for the Form 2, 2-A and 3-Q filing tests [FACT, 18 CFR 260.1(b)(3),
260.2(b)(3) and Form 2/2-A/3-Q filing instructions §II].

**Form 6-Q applicability [FACT, 18 CFR 357.2(a), 357.4(b)(1), FERC Form 6/6-Q filing instructions §II and FERC's
90 FR 13742–13744 notice].** The revenue bands in §357.2(a) determine the annual pages due. The quarterly rule uses
ICA §20 coverage. [DESIGN] Use the quarterly rule in `FilingSpec`. A quarterly waiver or other exception needs
separate authority for that carrier and quarter. If applicability is unresolved, show the evidence gap and withhold
the affected filing verdict.

The Form 549B Index of Customers (284.13(c)) belongs to Firm (§16); Stamp renders it on Firm's behalf under the same
rules. Subpart W's status (the reporting-year 2025 deadline and the proposed suspension to reporting year 2034) is
§24.2's regime rows, cited there and in J.7. [DESIGN] The renderer is version-gated by reporting year and reads those
rows, OB-REGWATCH carries the proposal (GATE-BLOW-02), and methane reconciliation stays in the gym (D-34).

**Rate, certificate and tariff filings** [FACT for the rule text: eCFR versioner, Titles 18 and 49 at 2026-11-25,
read 2026-11-28; DESIGN for the rest]. The three NGA and tariff rows are drafted for WF-02, WF-05 and WF-09 (§5.3)
from M4 (D-12: rate recovery and capital allocation). `fpline tariff ratecase prepare` (§19.10) prepares the `red_`
decision. The Stamp draft records the proposed package. The applicable §28.9 filing evidence accounts for any
differences between the draft and the submitted filing (BET-13).
The M4 scope is the statements that CosShadow and rate design already compute. Every other statement is a listed gap,
never a plug (§28.1 rule 4), and `filing_claim` and `tariff_effectiveness_claim` stay false. GATE-REG-01 re-verifies
each cited edition before a renderer ships.

### 28.3 Renderer architecture

[DESIGN] A renderer is a pure function `render::<form>@<form_year>(snapshot, rounding_rules) → Draft`. The
**snapshot** pins every source at one anchor with its content digest: Ledger certified folds (or shadow folds, which
force the watermark "uncertified books"), Prover period-close claims with vintages (D-08), the Alignment register,
Girth's evidence state and Blowdown's emissions claims, so a draft is reproducible bit for bit. A **Draft** (`drf_`)
holds form, form year, respondent (CID, OPID, CIK), period, pages, each line's value as a Claim with its source
pointer, the gap list, edit-check results, the hard-false flags and the watermark.

**Edit checks** come from each form year's published validation rules (the formula linkbase shipped with FERC's
taxonomies, such as the 2025-04-01 Page 520 calculation linkbase KA-RB-04 uses; PHMSA's data-field rules), plus
cross-schedule checks, because the p. 520 balance is a construction identity with near-zero finding power (receipts −
deliveries equals the LAUF line for about 95% of filers; MOR C020): Σ p. 508 station fuel against the p. 520 fuel line
(INV-RB-04), which [FACT, MOR C020] differs for 23–28 of 78–82 matched filers a year, many by exactly +100% from a
subtotal row counted with the stations, a cleaning hazard rather than a finding (B3 ΔE-7 shows filers whose p. 508
total row is zero); Page 700 interstate barrels and barrel-miles against pages 600–601 (Order 767; R6 §3.6), and line
11 against CER monthly throughput for SYS-LIQ-1 Keystone (KA-RB-03, ±1% annual); and the trial balance against pp.
110–121. A failed check is listed, never corrected automatically. KA-RB-04 is a census of reporting convention, not
evidence that LAUF is a plug.

**Wording lint (IW-12)** [DESIGN]. Every Stamp renderer, and any agent-authored text that reaches a draft, calls the
one lint over `registries/wording.toml` in the context class "filing drafts". Stamp contributes the flag-content rows
for its outputs: "filed with FERC" or "submitted" as our act → `filing_claim`; "complies with" or "in compliance" →
`regulatory_compliance_claim`; "the rate is in effect" → `tariff_effectiveness_claim`; "is not in an HCA" →
`hca_designation`; "certified volume" → `custody_transfer_certified`. A hit is FPLINE-REF-307 FlagAssertion with the
row's replacement guidance; quoted `RegulationText` spans (IW-08) are exempt by type, not by pattern; Stamp's rows
join GATE-WORD-01's golden corpus (M0).

### 28.4 FERC forms and Page 700

**Gas pages rendered** (page numbers from the 2021-05 Form 2 PDF, R6 §3.5 [V-wb]): 110–121 financial statements
(Ledger FERC book); 204–209 plant by account; 216–217 CWIP and non-traditional rate treatment (Ledger, `xop_`); 219
and 336–338 depreciation (§25.4.1); 299 revenue and quantity by rate schedule and 313 negotiated and discounted
revenue (Firm, Gasday, Tariff); 508–509 compressor stations (Linepack, Prover); 518 single-day peak; 520 gas account
(Prover's period-close claim). The p. 520 identity is a **filing-consistency check only**, never evidence of
measurement quality (INV-RB-04); fuel and LAUF come from Prover's posterior, with LAUF a residual (D-08).

**Page 700** [FACT V-P, B3 §1 #5]. COS = O&M + depreciation + AFUDC depreciation + amortization of deferred earnings +
return + income tax allowance (Order 783 App. B: lines 1–4, total return 7c, tax allowance 8, COS 9). [DESIGN] The
signed identity's row oracle (KA-RB-05, else KA-RB-05/official), its production qualification (GATE-TRF-COS), B3's
historical counts and the PUDL staging probe are D-11's, stated once in §19.8. Stamp consumes those receipts and
applies its own renderer test, KA-FILE-01. Each CosShadow-based Page 700 figure carries the three statuses and
uses the `screen-only` guard in §28.10 until all assurance prerequisites pass.
[DESIGN] The renderer computes Page 700 from the same `cos(rules_version, inputs)` Ratebase uses on public filings
(INV-TRF-06; INV-RB-06), with return = WACC × trended-original-cost rate base (Opinion 154-B, §19). It prints the
revenue/COS ratio and, for an index increase, the inputs to FERC's preliminary Percentage Comparison Test: the
proposed increase minus the change in the prior two calendar years' filed Page 700 line 9 cost of service, against the
10 pp screen threshold, kept separate from the comparison with the 1 July ceiling under §343.2(c)(1) [FACT, D-11]. It
uses "screen" vocabulary only (INV-RB-02), and an exact tie or missing fact is `undecidable`.

### 28.5 PHMSA, EIA, EPA and SEC renderers

- **PHMSA** [FACT V-P, 49 CFR 191.17, 195.49; field lists from PHMSA data dictionaries, R6 §6]. F 7100.2-1 and F
  7000-1.1 report miles by class location and HCA, by material and coating, by size and state, and by decade of
  installation, plus integrity assessments, repairs and %SMYS (exact part letters [U]). [DESIGN] Class-location and
  HCA mileage come from the operator's procedure inputs (D-03) and print as *inputs to the operator's determination*;
  `hca_designation` stays false. Assessment and repair counts come from Pigtrap and Girth's evidence ledger, and an
  unevidenced or unasked value prints `NotObservable` (D-33). A designation printed as made is FPLINE-REF-405
  DesignationInferred. Liquids reports split by commodity and state, with Alignment supplying state crossings.
- **EIA-176** from Prover's deliveries by state and sector, including deliveries to pipelines and LDCs and
  company-use fuel; **EIA-191** from Cushion's field-level inventory [DESIGN].
- **EPA Subpart W** from Blowdown's source-level calculations for transmission compression and pipelines, under the
  reporting year's methods. The measured-versus-reported comparison is a gym-only screen (D-34).
- **SEC.** [FACT V-P, 17 CFR 244.100(a)] A registrant disclosing a non-GAAP measure must present the most directly
  comparable GAAP measure and a quantitative reconciliation. [DESIGN] Every DCF, Adjusted EBITDA, coverage or
  leverage figure is rendered with reconciliation lines generated from its named definition (§25.7); one without
  them is refused (FPLINE-REF-796). Segment tables and 8-K acquisition items link to `aqc_` (§27.9). Internal
  forecasts, ladders and record outputs never reach a public renderer (a 3xx wall owned by §45).

### 28.6 XBRL taxonomy alignment with data.ferc.gov

[FACT V-S] FERC Order No. 859 (2019, RM19-12) adopted XBRL for Forms 1, 1-F, 2, 2-A, 3-Q, 6, 6-Q, 60 and 714;
XBRL filing began with the third-quarter 2021 3-Q and 6-Q and the annual forms due in 2022 (FERC eForms notices,
search summary, 2026-11-27). Taxonomies are versioned; the 2026 filing year uses 2026-04-01 [FACT V-S, R6 §3.4].
data.ferc.gov serves datasets 45 (Page 700), 34 (549B), 27 (NEPA schedules) and 26 (CIDs) with a free API key
[FACT V, R6 §3.3]. Under `OPEN-DATA-KEY`'s default, keyed datasets are `refused` and Stamp's fixtures come from the
no-key eCollection feed and PUDL; the 549B Index of Customers is readable without a key (OPEN-DLV-6).

[DESIGN] **One concept map, two directions.** `registries/ferc_xbrl_concepts/<taxonomy_version>.toml` maps each
(form, page, line, column) to an XBRL element with its context dimensions. Survey's ingest uses it to turn filings
into FilingFacts; Stamp uses it for local validation and gym-only instances, and the agent's external artifact is the
watermarked review draft, so an export cannot shed the draft context. Separate ingest and render maps were rejected
because they would drift silently with each annual taxonomy change. A shared map is also a weak oracle, since a
defect common to ingest and render survives a round trip, so the round trip is a diagnostic only. Qualification pins
the applicable taxonomy, presentation, rendering and validation packages per form, period and submission, and
reconciles each path to an independently extracted fact census: raw concept, entity, period, complete axis
membership, unit, decimals, nil and footnote relations, with source duplicates kept at their original locators and
conflicts handled explicitly (GATE-FILE-01). A new taxonomy fails closed:
ingest of an unknown schema hash raises an alarm (B5 F-B5-12), and rendering to an unmapped version is refused
(FPLINE-REF-797). Footnotes such as station ownership shares are text facts linked to their line (R6 §3.4), and a
typed-axis context binds stations by its full `typedMember` value (D-14). Any data.ferc.gov key is registered under
the owner's identity (`OPEN-DATA-KEY`, §D-I).

### 28.7 Disclosure and the investor channel (M4)

[FACT, B5 H-B5-6 verdict] The investor-first framing was downgraded to Ratebase's M4 delivery channel, reusing the
same objects for another reader. [DESIGN, B3 §8.5] Its product is a read-only **Position Ledger** overlay per
pipeline, built on the CompanyBrief (§44.3): the contract ladder (Firm); the COS shadow with Page 700 and PCT status
(§19); the total-capital ROR screen as a labelled interval and, separately, any staff-comparable earned-equity ROE
that KA-RB-GAS supports (INV-RB-07, D-11); capture attribution per value lever (§19); the expansion and regime
register (§27); open challenge packets (§26.8); and registered forecasts (B5 §7). A forecast counts only if its
verified receipt precedes both its target period's start and the earliest public disclosure of the same observation
(D-26, F67, F76). Calendar-2026 totals for the April 2027 Forms 2 and 6, registered at the end of M0, are therefore
registered nowcasts: they show the register-before-resolve mechanics but are reported separately and never counted,
and 3-Q filings already publish nine months of the year (MOR C095). Counted forecasts use remainder targets that start
after the registration cutoff, or later periods such as the 1 July Y+2 multiplier registered before 1 January Y+1
(ASSEMBLY_NOTES, after P3b). Rules: "screen", "exposure" and "consistent with" vocabulary (INV-RB-02), enforced by the
wording lint; no packet without its RateBasis join (INV-RB-05); private by default (B5 F-B5-02). Under the D-12
defaults public outputs use stable unnamed IDs such as `SYS-GAS-2` (`OPEN-NAMING-PUBLIC`), and no advisory output
leaves the project before the owner decides (`OPEN-ADVISORY-LIABILITY`), so at M4 the channel serves private reader
trials (`OPEN-RB-ADOPTION`). Public data only, no MNPI until OPEN-CAPX-7 closes; all ten D-02 flags false on every
page.

### 28.8 Objects, invariants, guards and refusals

Objects [DESIGN]: `FilingSpec` (`fsp_`: form, form year, rule citation, filer test, due-date rule, renderer and
concept-map versions); `Draft` (`drf_`, §28.3); `DisclosureAct` (`dsa_`, §28.1); `EditCheck` (`edc_`: rule source,
result, lines); `ConceptMap` (taxonomy version, entries, schema hash).

| ID | Invariant [DESIGN] |
|---|---|
| INV-FILE-01 | All ten D-02 flags, including `filing_claim`, `regulatory_compliance_claim` and `tariff_effectiveness_claim`, are false on every Stamp output (static check). |
| INV-FILE-02 | A renderer is a pure function of (snapshot, form year, rounding rules). |
| INV-FILE-03 | No line is plugged; every missing value is a listed gap. |
| INV-FILE-04 | Ingest and render share one concept map per taxonomy version, and neither path is the other's oracle (GATE-FILE-01). |
| INV-FILE-05 | Every non-GAAP figure carries its Regulation G reconciliation. |
| INV-FILE-06 | A draft built on shadow folds carries the "uncertified books" watermark. |
| INV-FILE-07 | No integrity zero or "complete" is printed where the evidence state is `NotObservable` (D-33). |
| INV-FILE-08 | Every rendered sentence passes the wording lint in the "filing drafts" class (IW-12). |

Guards: **G-FILE-1** an output would set or assert a D-02 flag → refuse (307); **G-FILE-2** internal or MNPI content
reaches a public renderer → refuse (3xx wall, §45); **G-FILE-3** a form year without a verified, edition-dated rule
citation → refuse the renderer.

Refusals [DESIGN; §7.6, collision C10]. Stamp legality (7xx, 795–798): FPLINE-REF-795 DraftAsFiled, a
draft presented as filed without a `dsa_`; FPLINE-REF-796 NonGaapUnreconciled, a non-GAAP measure without its
reconciliation; FPLINE-REF-797 TaxonomyUnmapped, rendering to an unmapped taxonomy version; FPLINE-REF-798
Page700IdentityUnexplained, a Page 700 whose identity fails without a listed edit-check failure. Merged into existing
codes and cited here: setting or asserting `filing_claim` is Plumb's 307 FlagAssertion; a plugged line is 107
PlugAttempt; an HCA or class-location designation printed as made is 405 DesignationInferred.

### 28.9 Agent surface, gym hooks and public data

**Filing workflow [DESIGN, §44.3–§44.4].** `stamp calendar show` returns due dates and §39.7 clocks. WF-01,
WF-03 and WF-08 select forms from §28.2, using the applicable annual form at Q4. Each declared draft or filing-act
leg has its own producer, due date and evidence. A shared WF-03 report draft has one originating step under §5.3.

| Leg | Callable action and evidence |
|---|---|
| Preparation (`OB-FILING-DRAFT`) | `stamp draft prepare <form> --period <p>` records the `drf_`, gaps and edit checks under `filing_draft`. Completion requires the draft and edit-check disposition. |
| Submission handoff (`OB-FILING-ACT`) | `effect prepare filing_submit --body <json>` binds a finalized `drf_` and its digest for `FilingOfficer` review (`EFFECT-FILE-SUBMIT`). In Gym, release routes to the simulated regulator and closure needs the matched persona `SimAct` and disclosure record. In Live, the released artifact is advisory and the clock stays open pending filing evidence. Shadow uses §6.4's registered-forecast or analysis-only branch. A registered simulation of intent supplies evidence only for its own intent leg. |
| External filing evidence | `stamp act register --draft <drf_> --expect-digest <digest> --accession <id> --filed-at <ts> --key <k>` records `dsa_` under `filing_act`. The interactive Live `FilingOfficer` binds the reviewed draft to corroborated filed evidence. An authorized ShadowOperator may register corroborated historical evidence of its own operator's act. Gym, ShadowPublic and agent or MCP calls refuse with 309. Shadow observation credit comes from the independently ingested filing (`OB-FILING`). The admin call stays outside recipes. |

Read and compute verbs include `stamp draft diff` (draft against filed FilingFacts), `stamp xbrl run` (local validation,
or a gym-only instance) and `stamp investor show <entity>` (M4).

**Gym** [DESIGN]. *Simulated:* §28.2's clocks in the sealed world; a regulator persona that reads the gym company's
filed forms and runs the §19 RegScreen on them (INV-RB-06); deficiency letters for failed checks. *Sealed:* true
values behind every filed line; the audit hazard (§25.12). *Observed:* drafts, check results, letters, orders.
*Scored:* the compliance column (timeliness, check failures, filings that disagree with the books, restatements)
and approval burden. A filing that contradicts the company's approved close (the shadow fold through M2, the certified
fold from M3) is a compliance failure, not a fine (D-23). FA posting and certification are tested separately, once
INT-FA-PL-001 qualifies.

**Public data:** the FERC eCollection XBRL feed and PUDL `ferc2_xbrl` and `ferc6_xbrl` (round-trip fixtures,
R6 §3.4); FERC taxonomies and validation rules (concept maps, edit checks); PHMSA annual-report ZIPs with data
dictionaries (R6 §6); EIA NGQS bulk CSVs (R6 §5.3); SEC EDGAR company facts (Regulation G fixtures, R6 §14.5).

### 28.10 Known-answer tests, gates and milestones

| ID | Test | Threshold [TARGET] | When |
|---|---|---|---|
| KA-FILE-01 | Re-render Page 700 from FilingFacts for the applicable row oracle's frozen complete records: KA-RB-05's 44 if B3's export is recovered, else KA-RB-05/official's cohort (filing IDs pinned). The renderer test is separate from the row oracle it consumes (P7 C-31, §19.8) | Every filed line reproduced exactly, signed residuals and ≤$1 / ≤0.1% tolerance-set membership equal to the oracle's, and each exception listed | M1 base scope, class `record` regardless of oracle status. Receipt the renderer result or a typed `oracle-blocked` reason, with a passing `screen-only` guard whenever any assurance prerequisite is unpassed |
| GATE-FILE-01 | Independent fact census and the applicable published FERC validation rules, run offline, for the frozen 20 Form 2 and 20 Form 6 filings, including typed-axis, decimals, nil, duplicate and footnote fixtures; the round trip is replayed as a diagnostic | exact fact census; validator discrepancies reported; a mutation shared by ingest and render is detected | M1 |
| GATE-FILE-02 | A RegCo Form 2 draft ties to KA-FA-05's independently expected domain-close lines, carries the applicable watermark and basis state, and passes the year's edit checks | exact lines; 0 unlisted failures | M2, FA-independent |
| GATE-FILE-03 | Stamp's PHMSA renderer child checks the synthetic operator's F 7100.2-1 draft against the independently pinned form dictionary. Every unevidenced field prints `NotObservable` under GATE-GIRTH-PUB-01 | 0 zeros without evidence | `GATE-FILE-03/M3/stamp`, class `pass` for renderer release and outside GATE-DLV-03 (§52.3, §55.6). NOT-RUN under OPEN-FILE-2 until the form dictionary is pinned (BDF-148) |
| GATE-FILE-04 | Static check: no code path sets any of the ten flags | pass at every commit | M0 |
| GATE-FILE-05 | Stamp's flag-content rows in the GATE-WORD-01 corpus | 0 false negatives; ≤2% false positives | M0 |

Assured Page 700 renderer output requires PASS from KA-FILE-01, the applicable row oracle and GATE-TRF-01
(GATE-TRF-COS, ≥95% within $1). While any is unpassed, the guard keeps dependent drafts `screen-only` and includes
each test's status. Exercise the guard when each prerequisite is separately pending or failed, including a failed
renderer after the row oracle passes.

Milestones: **M0** concept map v0, GATE-FILE-04 and 05 (none is in M0 filing-spine acceptance or in the Ratebase
product receipt, GATE-RB-05, whose core is D-12 M0's KA-RB-01 replays, KA-RB-02, -03, -04 and the blocking D-11
mutation gate, with 100% detection in each of its 12 classes; §25.1 doctrine 6); **M1** KA-FILE-01 under the base `record` rule above, GATE-FILE-01 and p. 520 and p. 508 renderers from synthetic
Prover output. **M2** Form 2 and 3-Q drafts for gym world v1 "RegCo", and the GATE-WORK-01 filing-draft and Page 700
trial record. **M3** Form 6 and 6-Q drafts for the gym's liquids system and Shadow re-renders for SYS-LIQ-1 (Keystone)
and the SYS-LIQ-2 cohort (SFPP, Epping), plus PHMSA drafts. **M4** the investor channel, SEC renderers with Regulation G,
Form 549B for Firm, the NGA §4, §7 and tariff filing drafts (§28.2), and the GATE-WORK-01 decision-packet trial record.
GATE-WORK-01 is class `record` at both stages (§52.3). Use §54.1's `rdt_` task class and the §52.3 rubric.
Freeze at least ten assigned pairs per class, report an undefined time comparison for a zero hand median and
record NOT-RUN with the failed or unavailable prerequisite. Each claim names its qualified classes, and a full
claim needs all three.
**M6** Subpart W drafts (reporting-year gated), EIA-176 and EIA-191 renderers and the full filing calendar in the
end-to-end company gym (FINAL D-12 M5 holds only D-33's evidence map). Stamp's WP-29 children own the Subpart W and EIA
renderers by reporting year and supported scope. BD-231 consumes only explicitly registered acceptance stages
(§52.3). Missing fields remain listed gaps or `NotObservable` (§28.1 rule 4; BDF-144).

### 28.11 OPEN items

Open: OPEN-FILE-1 to OPEN-FILE-4, as §54.4 states them (`fpline open list --section 28`).
