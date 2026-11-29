# B3 — Commercial value, regulated returns and capital allocation (PQ-3, with PQ-6)

- **Session** `RS-20261127-franken-pipelines-design`, pass **B3**, mode `fresh-question`, tier T3, 2026-11-27.
- **Role.** One Claude-family pass running proposer, investigator, devil's advocate and adjudicator in sequence.
  B7 (Codex and Gemini panes) will attack what survives, so every falsifier below names a pattern that a public
  file can show.
- **Inputs read.**
  - `planning/mor/MOR_CASE.md`: the Decision Contract, E001–E075, the assumptions and PQ-1–PQ-8. I used the
    original index only.
  - DR `deep-research-result-chatgpt.md`:
    - executive overview (L5–28);
    - contracts (L30–144);
    - unit economics (L146–240);
    - transactions (L242–311);
    - regulated-rate economics (L313–357);
    - AI ranking and the objective (L420–468);
    - decision tools (L474–570);
    - the closing thesis (L588).
  - R5 §E–§F (L802–1081).
  - R6 §1, §3.3–§3.16 (L51–376).
  - R3 §5 (L934–1100) and §8.2–§8.4 (L1630–1700).
  - R4 §5.5, §5.10, §6 and §7 (L1029–1200, L1316–1600).
  - Mining's B3 §0–§1, B7 §0–§5, and the B5 format.
- **Primary data.** Every file was read as untrusted data with `python3 -I`, and none was executed. Most came from
  a prior B3 attempt's downloads, made on 2026-11-27 and reused here:
  - FERC Form 549B (data.ferc.gov dataset 34), Northern Border Pipeline (NBPL), 2013Q3–2025Q2;
  - FERC Form 6 Page 700 (dataset 45), report years 2023–2025;
  - Catalyst PUDL `ferc2_xbrl.sqlite` (Form 2, FY2020–2025);
  - the Kinder Morgan FY2025 10-K text;
  - the TC PipeLines "Impact of 2018 FERC Actions" PDF (dated 2020-05-12);
  - eCFR 18 CFR 157.20, plus new eCFR pulls (2026-11-24 edition) of 284.10, 284.221, 342.3, 358.2 and 1c.1.
- **Scratch.** Scripts are in
  `/Volumes/SANDISK_SSD/tmp/claude-501/-Users-jemanuel-projects-franken-pipelines/5c9fdd00-2fd9-405c-b900-e7fcdbe94fbf/scratchpad/brenner/B3/scripts/`:
  `p700_ratio.py`, `p700_entity.py`, `p700_identity.py`, `form2_fy.py`, `form2_520.py`, `form2_entity.py` and
  `ladder549b.py`.
- **Not read**, as the brief requires: other B-pass files, `planning/mor/.mor/` and `planning/idea_wizard/`.
- **Nothing else was modified.** This file is the only write outside the scratch directory.

**Labels.**
- [FACT]: sourced. Tagged V-P (primary read), V-S (secondary) or UNV, with the URL or path and access date
  2026-11-27.
- [DESIGN]: a choice this pass recommends.
- [HYP]: a testable belief. Fermi estimates are [HYP] and show their arithmetic.
- [TARGET]: a number to hit.
- [OPEN]: undecided or unknown.

Every number is a public figure, a budget or a target. None is a franken_pipelines result. Dollar figures are
nominal USD unless a TC Energy figure is marked as its reporting currency.

---

## §0 Verdict in brief

1. **Where the value is.** Durable owner value in US interstate pipelines is legally protected position:
   - firm capacity rights under contract;
   - the rate-base and settlement position;
   - certificates and rights-of-way;
   - expansion options.

   That value moves mainly at rare, dated **position events**: contract expiries, rate filings, settlement
   comebacks, open seasons and FIDs, deals, and incidents. Continuous operational optimisation is second-order:
   - about 0–2.5% of revenue to the owner at Northern Border;
   - about 2–4% of revenue for a crude line on fixed tolls.

   [HYP, survives: H-B3-5]
2. **Fuel and LAUF are mostly shipper-side value on interstate gas.**
   - 81 of 100 (FY2023) and 84 of 104 (FY2024) interstate gas pipelines take fuel and LAUF from shippers in kind.
   - NBPL's retained-minus-used balance flips sign: +0.46M Dth in 2023, −0.63M Dth in 2024.

   So E065's ranking (meter reconciliation #1, compressor energy #2) holds where the operator bears the cost,
   not where a tracker passes it to shippers. E069's VOI must carry a capture term. [FACT V-P, Form 2 p520]
3. **Regulation does not cap earnings tightly. It sets a hazard.**
   - Page 700 revenue/cost-of-service (COS): IQR 0.71–1.38 (FY2022, n=127) and 0.75–1.58 (FY2023, n=132).
     33–39% of pipelines are above 1.25, and 21 of 25 high earners stay above 1.25 the next year.
   - Form 2 book ROE: IQR 6.4–15.1%, and 26% are above 15% (FY2024, n=82).
   - NGA §5 relief is prospective only (15 U.S.C. 717d). Over-earning is lawful until a reset; it is a hazard,
     not a violation.

   [FACT V-P]
4. **Northern Border (FY2024 revenue $320.1M), lever by lever.** [HYP Fermi on FACT inputs]
   - Regulatory position (revenue minus a Fermi COS): $81–127M/yr at stake.
   - Recontracting: 51.6% of path-MDQ expires in 2025–26, so ±10% on renewal prices is about ±$12–21M/yr.
   - Fuel capture: about ±$1.2M.
   - A 10% power saving: $0.8M.
   - LAUF: about 0 to the owner.
5. **Keystone is contract-bound, and its downside is tail events.** Its FY2025 revenue ($1,383M) is below its
   Page 700 COS ($1,656M; ratio 0.83).
   - Committed contracts: 585 kb/d, roughly the whole throughput.
   - Tail events: the Milepost 14 accrual of $650–794M, and Keystone XL's $2.13B after-tax impairment (TC Energy
     reporting currency).

   [FACT V-P/V-S]
6. **Brownfield capital is the largest positive lever for a growing company.**
   - Kinder Morgan's backlog is about $10B at about 5.6× first-full-year EBITDA, against an EV/EBITDA of at least
     10.6×. That is about $0.9 of value per $1 of capex at face value.
   - Greenfield regime cases show the multiple can double or the option can die: Mountain Valley went from $3.5B
     to $7.85–9.6B, and Atlantic Coast was cancelled.

   [FACT V-P/V-S; HYP]
7. **Model first.** [DESIGN]
   1. A `CapacityRight` ledger and a `PositionEvent` calendar, seeded from 549B at contract × path-segment × month.
   2. One `cos(rules_version, inputs)` shadow for gas and oil, with filed-page known-answer tests.
   3. `RegHazard`.
   4. `CaptureAttribution`.
   5. A staged `ExpansionOption` with a `RegimeChain`.

   For the commercial value in M0–M2, steady segment capacity and peak-day checks are enough physics.
8. **Legitimacy is enforced by refusals, never by penalties.** [DESIGN] The rules are:
   - the rate band (18 CFR 284.10(c)(5));
   - the ROFR (284.221(d)(2));
   - non-discrimination (358.2);
   - anti-manipulation (1c.1);
   - the oil index ceiling (342.3);
   - the certificate conditions (157.20).

   Reserve the refusal family `FPIPE-REF-6xx` (commercial-legal).
9. **No universal DecisionCard.** Mining refuted one twice (E007). Instead:
   - decision-specific records for about eight position-event families;
   - finite VOI only for discrete commitments, such as an open season as buy-information;
   - a CapitalProgram over a shared scenario index, sitting above the records.

   [DESIGN]
10. **Gym scoring.**
    - Score owner-captured PV against a position-matched null manager.
    - Report separate columns for position value, management delta, tail losses and system (shipper) value.
    - Run many episodes per position: a pipeline sees roughly 5–20 material position events per decade.

    [DESIGN, HYP]
11. **Page 700 is ready as a known-answer test.** Its COS identity closes exactly on 38 of 44 complete records,
    and within 0.1% on 43 of 44. The portal CSV is incomplete (79 of 123 entity-years miss at least one line), so
    use XBRL or PUDL `ferc6` as the source. [FACT V-P]
12. **PQ-6 link: a public-data "Position Ledger" assurance overlay.** It holds:
    - the contract ladder;
    - the COS shadow;
    - the PCT and ROE screens;
    - capture attribution;
    - the expansion register.

    Built for NBPL and Keystone, it shows value with no operator data, as mining's wedge did (E006). [DESIGN]
13. **Verdicts.**
    - H-B3-1 (operations first): refuted for gas, downgraded for liquids.
    - H-B3-3 (regulation caps value): refuted as a cap; survives restated as a hazard.
    - H-B3-6 (acquisition information asymmetry): refuted as primary.
    - H-B3-7 (merchant/commodity): refuted for FERC pipes, survives scoped to G&P, intrastate and market-based
      storage.
14. **[OPEN]**
    - The values of negotiated rates (57% of interstate gas revenue) are not public.
    - Renewal calibration needs shipper identity, which the dataset-34 export lacks.

---

## §1 Web and source checks

| # | Finding | Label | Effect on the case |
|---|---|---|---|
| 1 | The oil index multiplier is 1.014290 for 2026-07-01 to 2027-06-30. The methodology is PPI-FG − 0.55% for 2026–31 (RM26-6-000, final 2026-04-24, replacing the proposed −1.42%). Sources: [FERC index page](https://www.ferc.gov/industries-data/oil/general-information/oil-pipeline-index), [FR 2026-09998](https://public-inspection.federalregister.gov/2026-09998.pdf), [Akin](https://www.akingump.com/en/insights/alerts/ferc-finalizes-new-oil-pipeline-index-for-2026-2031-key-takeaways). | FACT V-S | Confirms E045. Appeals were flagged, so the ceiling path needs a regime chain. |
| 2 | 18 CFR 342.3: ceiling = previous ceiling × index. A filed rate above a lowered ceiling must be cut; initial and cost-of-service rates reset the ceiling (eCFR 2026-11-24). | FACT V-P | The index is a ceiling, not a rate. A carrier below its ceiling has unused headroom. |
| 3 | FERC screens protests and complaints with the Percentage Comparison Test. It investigates when Page 700 revenues exceed costs **and** the index change and the two-year Page 700 cost change differ by more than 10 percentage points (Policy Statement, 2022-10-20, 181 FERC ¶61,057). Sources: [FR 2022-23343](https://regulations.justia.com/regulations/fedreg/2022/10/28/2022-23343.html), [Baker Botts](https://www.bakerbotts.com/thought-leadership/publications/2022/october/ferc-adopts-new-standard-for-assessing-complaints-against). | FACT V-S | A computable challenge screen for oil. A pipeline with revenue below COS (Keystone) is effectively unprotestable on an index increase. |
| 4 | **Page 700 pilot:** revenue/COS median 1.004 (FY2022, n=127) and 1.131 (FY2023, n=132); IQR 0.71–1.38 and 0.75–1.58. 33% and 39% are above 1.25, and 44% and 33% are below 0.9. 21 of 25 above 1.25 in FY2022 stay above 1.25 in FY2023. | FACT V-P (dataset 45 export; `p700_ratio.py`) | Contradicts "regulated returns bound value" as a cap (H-B3-3). |
| 5 | **Page 700 identity:** COS = O&M + depreciation + AFUDC depreciation + amortisation of deferred earnings + return + income tax allowance. It closes to $1 on 38 of 44 complete records and within 0.1% on 43 of 44; one record is off by −87%. Return = WACC × trended-original-cost rate base within 1% on 62 of 66. | FACT V-P (`p700_identity.py`) | A ready known-answer test (GATE-TRF-COS). The portal export is incomplete, so use XBRL or PUDL. |
| 6 | NGA §4(e): suspension at most five months, then the rates take effect, refundable with interest; the burden of proof is on the pipeline. Source: [15 U.S.C. 717c](https://www.law.cornell.edu/uscode/text/15/717c). | FACT V-P | Rate increases are reversible (refund risk). |
| 7 | NGA §5(a): the Commission fixes the rate "to be thereafter observed". No refund language; FERC may not order an increase. Source: [15 U.S.C. 717d](https://www.law.cornell.edu/uscode/text/15/717d). | FACT V-P | Over-earning is retained until a §5 order, so it is a legitimate but hazarded value. |
| 8 | On 2016-01-21 FERC opened §5 investigations (RP16-299 to RP16-302) into Tuscarora, Empire, Iroquois and Columbia Gulf. Their computed ROEs from 2013–14 Form 2 data were 15.8–24.9%, and all four settled in 2016. Sources: [FERC release](https://www.ferc.gov/news-events/news/ferc-initiates-investigations-four-interstate-pipeline-companies-rates), [World Pipelines](https://www.worldpipelines.com/regulations-and-standards/22012016/ferc-investigates-pipeline-rates). | FACT V-S | Calibrates a hazard trigger zone (GATE-TRF-HAZARD). |
| 9 | 18 CFR 284.10(c)(5): a pipeline may charge any rate between the filed minimum (average variable cost) and the maximum. Without a blanket certificate it may not charge its marketing affiliate less than its highest non-affiliate rate. | FACT V-P | Hard rate band for the gym. |
| 10 | 18 CFR 284.221(d)(2): a firm shipper on a max-rate contract of 12 months or more has a right of first refusal (ROFR). It can match the longest term and highest rate **up to the maximum rate**. | FACT V-P | Caps the pipeline's recontracting upside and protects incumbents. This bounds H-B3-2's "controllable" claim. |
| 11 | 18 CFR 358.2: no undue discrimination; transmission and marketing functions are separate; no conduit disclosure. 18 CFR 1c.1 prohibits manipulation in jurisdictional gas and transport. | FACT V-P | These become refusals. In the real mode, an agent's roles must respect the separation of functions (§9, §12). |
| 12 | 18 CFR 157.20: (b) an in-service deadline set in each order; (e) the certificate is not transferable; (f) the MAOP condition. | FACT V-P (eCFR, prior download) | Expansion options expire, and acquisitions need certificate action. |
| 13 | Order 712 (2008) removed the price ceiling for short-term capacity releases and relaxed asset-management rules. Sources: [FR E8-28217](https://regulations.justia.com/regulations/fedreg/2008/12/01/E8-28217.html), [NGI](https://www.naturalgasintel.com/?p=21179). The "one year or less" threshold is unconfirmed. | FACT V-S; threshold UNV | Release revenue is shipper value, not owner value [HYP]. |
| 14 | The 1996 negotiated-rate policy (74 FERC ¶61,076) uses the recourse rate as the backstop. In 2003 FERC barred negotiated rates tied to basis differentials because of the withholding incentive. Sources: [FR 1996-02-07](https://www.govinfo.gov/content/pkg/FR-1996-02-07/html/96-2547.htm), [NGI](https://www.naturalgasintel.com/ferc-bars-negotiated-rate-deals-tied-to-basis-differentials/). | FACT V-S | Basis-linked capture by the owner is barred, and withholding is the canonical exploit. |
| 15 | The 2020 pipeline ROE policy (PL19-4, 171 FERC ¶61,155) moved away from DCF-only, dropped the risk-premium model, and invited oil pipelines to refile Page 700. Exact weightings unconfirmed. Source: [FR 2020-11406](https://www.govinfo.gov/content/pkg/FR-2020-05-27/html/2020-11406.htm). | FACT V-S; weights UNV | Allowed ROE is a policy-regime variable, not a constant. |
| 16 | The 2015 modernisation cost-tracker policy (PL15-1, 151 FERC ¶61,047) lets safety capex be recovered by surcharge. It requires, among its five criteria, a base-rate review and shipper support. Source: [FERC release](https://ferc.gov/news-events/news/ferc-implements-new-policy-cost-recovery-natural-gas-facilities-modernization). | FACT V-S | Integrity-spend timing has three recovery paths: base rates, tracker, at risk. |
| 17 | The 2018 tax actions (Form 501-G): TC PipeLines' systems took rate cuts of 1.7–10.8%, a $10M refund (GTN), and new moratoria and comeback dates. NBPL took 2.0% from 2019-02-01, extended until 2024-07-01 unless superseded. | FACT V-P (company PDF, dated 2020-05-12) | A policy regime shock of the size of a year's growth, which justifies regime chains. |
| 18 | KMI FY2025 10-K. Gas transport weighted-average remaining contract life is about 7 years, and LNG about 12. Natural Gas Pipelines (NGP) revenue is firm $4,254M against fee-based $1,161M. Products Pipelines is firm $221M against fee-based $1,090M. Capex: sustaining $1,103M, expansion $2,885M. Adjusted EBITDA $8,391M; debt $32,003M; non-affiliate equity $57.05B at 2025-06-30. "Expired customer agreement on our Stagecoach assets" reduced EBDA. | FACT V-P (local 10-K text, lines 619–625, 2265–2299, 2766, 2875–2905, 5850–5862) | Recontracting risk shows up in reported earnings. Gas is mostly reservation; products pipelines are mostly volumetric. |
| 19 | KMI year-end 2025 backlog: about $10B at about 5.6× first-full-year Project EBITDA, excluding CO₂ EOR and G&P. About 90% gas and about 60% tied to power generation. Source: [KMI Q4 2025 release](https://ir.kindermorgan.com/news/news-details/2026/Kinder-Morgan-Reports-Fourth-Quarter-2025-Financial-Results/default.aspx). A $14.4B / 5.7× Q3 2026 figure comes from one transcript. | FACT V-P; Q3 2026 UNV | Gives the build-multiple spread for H-B3-4. |
| 20 | South Bow (Q2 2025): Keystone is "delivering contractual throughput commitments of 585,000 bbl/d", and H1 2025 throughput averaged about 578 kb/d. Source: [release via BOE Report](https://boereport.com/2025/08/06/south-bow-reports-second-quarter-2025-results-and-declares-dividend/). | FACT V-S | Keystone is contract-bound. Expiry dates were not found. |
| 21 | Milepost 14 (December 2022): 12,937 bbl released. The remediation accrual was $650M at year-end 2022 and $794M life-to-date at year-end 2023, before insurance. Insurance recovered $575M (2023) and $99M (2024). Source: [TC Energy 40-F FY2024](https://www.sec.gov/Archives/edgar/data/1232384/000123238425000018/trp-12312024xmda.htm), via search summary. | FACT V-S; currency not re-checked | A tail event of about 0.5× annual revenue. |
| 22 | Keystone XL: after the permit was revoked on 2021-01-20, a 2021 after-tax impairment of $2,134M (pre-tax $2,775M; carrying value $3,301M, fair value $175M). Source: [TC Energy FY2021 tables](https://www.sec.gov/Archives/edgar/data/1232384/000123238422000014/Financial_Report.xlsx), via search summary. | FACT V-S (CAD reporting) | An expansion option killed by a policy regime. |
| 23 | Mountain Valley's cost went from $3.5B (original) to $7.85B (developer, 2024), with a later FERC filing reportedly at $9.6B. Atlantic Coast ($8B) was cancelled in July 2020. Sources: [Cardinal News](https://cardinalnews.org/2024/04/30/mountain-valley-pipeline-final-cost-revised-up-to-7-85-billion/), [WV Public](https://wvpublic.org/story/energy-environment/mountain-valley-pipelines-final-cost-nears-10-billion/), [S&P](https://www.spglobal.com/energy/en/news-research/latest-news/natural-gas/032221-mountain-valley-pipelines-once-favorable-gas-economics-fall-amid-completion-hurdles). | FACT V-S | A greenfield reference class: overrun of 2.2–2.7×, plus cancellation. |
| 24 | ONEOK shares fell about 9% on 2023-05-15 after its $18.8B Magellan announcement, which carried a 22% premium. Sources: [S&P](https://www.spglobal.com/market-intelligence/en/news-insights/articles/2023/5/investors-see-lack-of-capital-discipline-in-oneok-magellan-deal-75787006), [Hart](https://hartenergy.com/exclusives/oneok-stock-falls-investors-weigh-188b-magellan-midstream-deal-205074). | FACT V-S | Evidence against acquisition value capture by large-cap acquirers (H-B3-6). |
| 25 | **Form 2 pilot (PUDL, FY2023 / FY2024):** fuel 0.72% / 0.70% of receipts. LAUF 0.102% / 0.121% in aggregate, median 0.032% / 0.027%, p90 0.449% / 0.459%, and 35% / 38% negative. Negotiated plus discounted revenue is 56% / 57% of revenue in aggregate (median pipeline 69% / 71%). | FACT V-P (`form2_520.py`, `form2_fy.py`) | Sharpens E044 and E053. Fuel and LAUF are mostly pass-through, and recourse rates are a minority of revenue. |
| 26 | **NBPL 549B:** 4,851,750 Dth/d of path-MDQ across 176 T-1 contracts (2025Q2). MDQ-weighted remaining primary term is 4.43 years (2.35–4.65 over 2014–2025). 51.6% of MDQ expires in 2025–26. Negotiated share is 10% and affiliate share 15%. | FACT V-P (`ladder549b.py`) | Recontracting is a recurring, near-term lever. |

**Checked nulls.**
- NBPL's rate status after the 2024 comeback: no settlement or §4 filing found (searches on NGI, FERC and TC
  Energy). [OPEN]
- Keystone committed-contract expiry dates: not found.
- Order 712's exact "short-term" threshold, and the DCF/CAPM weights in the 2020 ROE policy: not confirmed.
- No public dataset gives gathering-system LAUF (Form 2 covers interstate companies only).
- No public source compares realised project EBITDA with sanctioned build multiples.
- The dataset-34 export I hold has no shipper name or point columns, although 18 CFR 284.13(c) requires both in
  the filing.

---

## §2 Decision frame

**Goal.** Choose the commercial, contract, tariff and regulatory model, and the capital-decision representation,
that franken_pipelines builds first, and fix its fidelity. "Make the most money over the long term" (E001) must
then be:
- computable from public data;
- capturable by the asset owner under its contracts and tariffs;
- lawful under the NGA, ICA and FERC rules;
- not exploitable in a gym (E031, MOR loss #2).

**Constraints.**
- No operator data (E050).
- Negotiated-rate values and shipper nominations are not public (E050).
- FA cannot yet carry Dth or bbl, or multiply rate × volume, so cost of service lives in a domain pack (E037,
  R5 §E.2).
- frankensim has no commercial layer (E025 D-list).
- The Standards of Conduct and the non-discrimination rules bind any real-mode design (§1 #11).

**Asymmetric failure costs** (ranked; ties to the MOR loss function):
1. **A gym score earned by an unlawful or uncapturable mechanism.** Examples: withholding capacity, affiliate
   preference, fuel over-retention contrary to the tariff, or rates outside the band. Agents then learn unlawful
   conduct, and the score transfers to nothing real (losses #1 and #2).
2. **A false-certainty value number reaching a capital decision**, for example uncontracted expansion EBITDA booked
   as certain (DR L201), or an announced build multiple taken as realised (loss #1).
3. **Physics fidelity spent on levers the owner does not capture.** This wastes the first milestones and lets the
   wedge fail (loss #3).
4. **Tail events left out.** Without integrity incidents, project cancellations and regulatory resets, agents learn
   to defer integrity spend or to over-earn without consequence (loss #2).

**Observables** (public, free):

| Source | What it gives | Grain |
|---|---|---|
| 549B (dataset 34) | firm contracts: MDQ, rate schedule, primary term, negotiated and affiliate flags | contract × quarter |
| Form 2 / 3-Q (PUDL ferc2_xbrl) | p114 income; p110 balance sheet; p299/p304 revenue by rate schedule; p313 negotiated and discounted revenue; p508 compressors; p520 gas account | pipeline × year (3-Q quarterly) |
| Form 6 Page 700 (dataset 45, PUDL ferc6) | the COS lines: rate base, WACC, real ROE, barrels, barrel-miles | oil pipeline × year |
| eTariff | rate schedules, fuel retention %, tracker mechanics, ROFR terms | tariff record |
| eLibrary (www.ferc.gov blocks scripts, E049) | rate cases, settlements, §5 and certificate orders | docket |
| data.ferc.gov dataset 27 | NEPA schedules for pending projects | project |
| SEC 10-K / 40-F | contract life, backlog, capex split, impairments, incidents | company × year |
| CER (E047) | Keystone committed and uncommitted volumes, apportionment | key point × day |

---

## §3 Question of record and falsifier

**QoR-B3.** Take a representative interstate natural-gas transmission pipeline (Northern Border, CID C000626) and a
representative interstate crude pipeline (Keystone, South Bow (USA) LP, CID C001060). Five value sources compete:
1. continuous operational efficiency: fuel and power, LAUF and measurement, O&M;
2. origination and recontracting of capacity rights;
3. the regulated-return and rate-case position;
4. capital deployment: expansions, acquisitions, abandonment;
5. the endowed legal and contractual position and its tail risks.

Which of them carries the largest owner-capturable, lawful value at stake, measured in $/yr and as a share of
revenue? And does that ranking justify building the commercial-regulatory position model before operational
optimisation, at the fidelity proposed in §8?

**Falsifier of the framing.** The framing is wrong if two things both hold for representative pipelines:
- owner cash flow is insensitive to the commercial and regulatory mechanics: the physical value of an operating
  improvement reaches the owner with a capture fraction of at least 0.8 whatever the tariff mechanism;
- contract and rate parameters are effectively fixed over a 10–20-year horizon: MDQ-weighted remaining contract
  life longer than the horizon, and no rate events in it.

A physics-first plan with a thin revenue = throughput × tariff layer would then be enough, and PQ-3 would be a
detail.

**Status.** The framing survives:
- 81–84% of interstate gas pipelines retain fuel and LAUF in kind (§1 #25);
- NBPL's remaining term is 2.35–4.65 years, and KMI's portfolio about 7 years (§1 #18, #26);
- rate events recur: settlements, comebacks, §5 cases and policy shocks (§1 #8, #17).

---

## §4 Hypothesis slate

**H-B3-1 — Operations first.**
- **Claim.** Long-run owner value is driven by operational optimisation: compressor and pump energy, fuel, LAUF
  and measurement, availability and O&M productivity. The plan should model the hydraulic twin and the
  energy/measurement optimisers first, with a thin commercial layer.
- **Mechanism.** Energy is the main variable cost (DR L178–186), and measurement leakage is direct margin (DR L311;
  E065 ranks meter reconciliation #1 and compressor energy #2).
- **✂ Falsifier.** For a representative interstate gas pipeline, the owner-captured value of operational levers is
  below 5% of revenue while the contract and regulatory levers at stake exceed 15%. The same test is run for crude
  separately.
- **⌂ Expected if true.** Large fuel and power costs borne by the owner; small pass-through; LAUF at a percent of
  receipts.
- **Category / origin.** Value source; DR E065 and MOR E069.

**H-B3-2 — The contract book first.**
- **Claim.** The dominant controllable driver is the contract book: origination and recontracting of firm capacity
  (MDQ, term, rate class, credit). The plan should model the contract ladder and the recontracting game first;
  physics supplies only capacity feasibility.
- **Mechanism.** Reservation revenue is independent of utilisation (DR L238); renewal cliffs are hidden by current
  EBITDA (DR L302).
- **✂ Falsifier.** For representative pipelines, either:
  - the MDQ-weighted remaining primary term is over 10 years; or
  - recourse-rate revenue is over 90%, renewals are automatic, and turnback is under 2%/yr.

  In either case recontracting is not a lever inside the horizon.
- **⌂ Expected if true.** Short remaining terms, large near-term expiries, material discounting or negotiation, and
  volatile contracted MDQ.
- **Category / origin.** Value source; DR L127–144 and L302, R6 §3.8.

**H-B3-3 — Regulated returns cap value.**
- **Claim.** Owner value is bounded by allowed return × rate base with regulatory lag. "More money" beyond that is
  transient. The plan should model cost of service, rate base, lag and rate-case outcomes as the binding ceiling.
- **Mechanism.** NGA and ICA just-and-reasonable rates; COS ratemaking (R5 E.1 row 10; DR L333).
- **✂ Falsifier.** Revenue/COS (Page 700) or earned ROE (Form 2) shows an IQR wider than parity ±25%, and at least
  25% of pipelines above 1.25 stay there year to year without regulatory action.
- **⌂ Expected if true.** Revenue/COS clustered near 1, and earned ROE near allowed.
- **Category / origin.** Regulatory model; R5 §E and E041.

**H-B3-4 — The capital-option engine.**
- **Claim.** Most long-run value creation is capital deployed at build multiples below the value the market puts on
  the resulting cash flow: brownfield expansions, open seasons and precedent agreements. The plan should model
  staged expansion options with permit regime chains as the core capital engine.
- **Mechanism.** Incumbent ROW, compression and interconnects make incremental capacity cheap (DR L18).
- **✂ Falsifier.** Either:
  - sanctioned build multiples are at or above the trading multiple; or
  - reference-class overruns erase the spread for the brownfield class.
- **⌂ Expected if true.** Build multiples of about 5–7× against EV/EBITDA of 10× or more; expansion capex larger
  than sustaining capex; growth attributed to expansions.
- **Category / origin.** Capital allocation; R4 §7, DR L201, E063.

**H-B3-5 — Position and discrete events (forced third alternative, not a blend).**
- **Claim.**
  - Durable value is the endowed and accreted legal position: contracted capacity rights with ROFR, rate-base and
    settlement terms, certificates and ROW, interconnect adjacency, and expansion optionality.
  - It changes materially only at rare, dated position events: expiry windows, rate filings and comebacks, open
    seasons and FIDs, deals, abandonment applications, and incidents.
  - Continuous in-life optimisation (operations or commercial) is second-order and mostly preserves value.
  - So the unit of modelling and scoring is the position event, not the operating day. Tail losses are first-class
    value.
- **What it forbids.** It forbids what H-B3-1 needs (continuous operations dominate). It also forbids the strong
  form of H-B3-2 (recontracting pricing skill dominates), since discretion is bounded by the max rate, the ROFR and
  shipper alternatives.
- **✂ Falsifier.** For representative pipelines, the owner-captured value per year of continuous operations is at
  least the annualised value at stake in discrete position events (ratio below 1). Or: value variance across
  matched positions is dominated by continuous management quality.
- **⌂ Expected if true.**
  - Event stakes are at least 3–10× continuous-operations capture.
  - Earnings persist between events.
  - Step changes in value cluster at dated events: settlements, comebacks, expiries, impairments.
- **Category / origin.** Third alternative. It is adjacent to DR's closing thesis (L588; E066). It adds the
  discreteness of events, the tail, and the scoring consequence.

**H-B3-6 — Information asymmetry in acquisitions (forced alternative).**
- **Claim.** Value is created mainly by buying mispriced assets: public-data signals (549B cliffs, Page 700 and ROE
  screens, integrity history) let a better analyst buy below value.
- **✂ Falsifier.** Acquirers lose value on announcement for large deals, deal multiples track asset class rather
  than public-signal mispricing, and the seller holds the data room.
- **⌂ Expected if true.** Positive acquirer announcement returns; deal multiples below trading multiples that are
  not explained by asset class.
- **Category / origin.** Third alternative (the brief's suggestion), and DR L246.

**H-B3-7 — Merchant and commodity optionality.**
- **Claim.** Value comes mainly from commodity and merchant optionality: storage spreads, park-and-loan, basis
  capture, keep-whole and POP elections, the liquids quality bank and DRA.
- **✂ Falsifier.** For FERC-regulated pipelines the owner cannot lawfully capture basis or commodity spreads at
  scale: merchant revenue is under 10% of owner value, and the rules bar basis-linked rates.
- **⌂ Expected if true.** Merchant margin is material in interstate pipeline earnings.
- **Category / origin.** Value source; the brief's candidate list, DR L162–172.

---

## §5 Evidence and refutation

### §5.0 The lever quantification (Fermi on public inputs; shared by all hypotheses)

**Northern Border, FY2024 (Form 2, PUDL; 549B; TC PipeLines PDF).** Revenue $320.1M, net income $147.6M and
book ROE 24.3% on $607.1M of proprietary capital. Gross plant is $2,782.5M against $1,955.3M accumulated
depreciation (70% depreciated); CWIP is $133.3M. [FACT V-P]

| Lever | Size | Owner capture | Owner value at stake ($/yr; share of revenue) | Label |
|---|---|---|---|---|
| Regulatory position | Fermi COS = O&M 60.4 + depreciation 60.6 + other taxes 21.0 + return 7.0–8.5% × rate base (net plant in service 827.2 − ADIT 91.4 = 735.8) + income tax allowance 0–34.7 = **$193.5–239.2M**, so revenue/COS is 1.34–1.65 | Retained until a §5 order or settlement reset; prospective (§1 #7) | **$81–127M (25–40%)** exposed to reset | HYP; inputs FACT V-P |
| Recontracting | 51.6% of path-MDQ expires 2025–26. Assume the revenue share is MDQ share ± 15 pp, so $118–214M of revenue is up for renewal | Full during term, capped at the max rate by the ROFR | ±10% on renewal price gives **±$12–21M (4–7%)**; a 20% turnback gives −$24–43M | HYP; ladder FACT V-P |
| Compressor fuel | 18.10M Dth used ($34.4M; implied $1.90/Dth); 19.90M Dth retained in kind | Tracker-like: retained − used − LAUF = +0.46M Dth (2023), −0.63M Dth (2024) | **≈ ±$1.2M (≈0.4%)** | FACT V-P; HYP on mechanism (eTariff not read) |
| Electric power | $7.6M (30.7M kWh) | In COS; retained until the next reset | 10% saving gives **$0.8M (0.2%)** | FACT/HYP |
| O&M productivity | $60.4M | Retained until the next reset | 10% gives **$6.0M (1.9%)** | HYP |
| LAUF and measurement | 2.43M Dth (0.21% of 1,173.9M Dth transported); $4.6M at $1.90 | In kind via retention | **≈ 0 to the owner**; shipper value plus dispute risk | FACT/HYP |
| Negotiated and discounted revenue | $45.7M (14%) | Contract | Within the recontracting row | FACT V-P |
| Expansion (Bison XPress, CP23-544) | not quantified | — | [OPEN] | — |

**Keystone (South Bow (USA) LP, Page 700).**
- FY2022: revenue $1,300.0M, COS $1,679.8M, ratio 0.77. 212.4M bbl (582 kb/d), 234.3 billion bbl-mi, average
  haul 1,103 mi. Rate base (TOC) $9,235.8M, WACC 8.57%, real ROE 11.50%, equity 54.9%. The return is $791.2M,
  47.1% of COS; O&M $515.4M (30.7%).
- FY2023: O&M $557.6M.
- FY2025: revenue $1,383.0M, COS $1,656.5M, ratio 0.83, 213.2M bbl.

[FACT V-P]

| Lever | Size | Owner capture | Owner value at stake | Label |
|---|---|---|---|---|
| Committed contracts | 585 kb/d committed, about equal to throughput (§1 #20) | Full during term | Renewal on about $1.38B of revenue; ±10% gives ±$138M/yr at renewal (dates unknown) | FACT V-S; HYP |
| Regulatory | Revenue below COS, so the PCT does not trigger (§1 #3) | An index increase of +1.43% is available | $0–20M/yr, depending on the index-linked share | HYP |
| Pump power and DRA | Calculation below: **$46–276M/yr** | Owner-borne unless the committed tolls pass power through [UNV] | 5% saving gives **$2–14M (0.2–1.0%)** | HYP (scale_physics) |
| O&M productivity | $558M O&M, power included | Owner, if tolls are fixed [UNV] | 5–10% gives **$28–56M (2–4%)** | HYP |
| Integrity tail | Milepost 14: $650–794M accrued before insurance (§1 #21) | Owner, net of insurance | At a hazard of 1-in-10 to 1-in-20 years for a Milepost-14-scale event: **$33–79M/yr** expected | FACT V-S; HYP hazard |
| Expansion option | Keystone XL: $2.13B after-tax impairment (§1 #22) | Owner | One-off; regime-driven | FACT V-S |

**Keystone pump-power calculation (scale_physics, [HYP]).** Each step:
- Mass flow: 252.2 × 10⁹ bbl-mi/yr (FY2024) × 0.136 t/bbl (0.159 m³ × 0.86 t/m³) × 1.609 km/mi = **5.52 × 10¹⁰
  t-km/yr**.
- Energy: an energy-intensity range of 0.05–0.20 MJ/t-km (assumed for large-diameter crude lines) gives 2.76–11.0
  × 10⁹ MJ = **0.77–3.07 TWh/yr**.
- Cost: at $0.06–0.09/kWh this is **$46–276M/yr**.
- Cross-check: the upper end is half of total O&M ($558M), so the range is not physically absurd.

**Interstate gas cross-section (Form 2, FY2024).**
- Interstate gas companies with revenue over $50M and net plant over $100M (n=69):
  - revenue/net plant: median 0.226, IQR 0.176–0.273;
  - O&M/revenue: median 0.250 (IQR 0.184–0.353);
  - net income/revenue: median 0.364 (IQR 0.284–0.447).
- Over all p520 filers (n=88): LAUF valued at $3/Dth is a median 0.22% of revenue (q3 1.30%, p90 3.68%).
- Fuel at $3/Dth is a median 4.83% of revenue (p90 13.2%).

[FACT V-P; the $3/Dth is HYP]

**Capital and the build-multiple spread (KMI).**
- Build multiple: about 5.6× first-full-year EBITDA (§1 #19).
- Lower bound on EV/EBITDA: (non-affiliate equity $57.05B + net debt $31.72B) / Adjusted EBITDA $8.391B = **10.6×**.
  This mixes dates (equity at 2025-06-30, debt at 2025-12-31) and leaves out affiliate-held equity and NCI, so it
  is a lower bound.
- Value per $1 of capex: if the market capitalises project EBITDA at about 10.6×, the value is 10.6/5.6 ≈ 1.89, or
  **≈ +$0.9 NPV per $1 of brownfield capex**. On the 2026 plan of about $3.3B, that is about $2.9B/yr of EV
  creation. [HYP; face value]
- A greenfield overrun of 2.2–2.7× (MVP) turns 5.6× into **12–15×**, so the spread goes negative.
- **Recontracting at KMI for comparison:** 1/7 of firm NGP revenue ($4,254M) is about $608M a year. ±10% on that is
  about ±$61M EBITDA per annual vintage, or about ±$0.65B EV at 10.6×. [HYP; assumes a uniform expiry profile]

### §5.1 H-B3-1 — Operations first

**Refuter evidence first.**
1. **Fuel retention in kind.** 81 of 100 and 84 of 104 interstate pipelines take fuel and LAUF from shippers in
   kind (p520). Net retained-minus-used is a median 0.095% (FY2023) and 0.012% (FY2024) of receipts, worth
   $291–433M a year in aggregate at $3/Dth. Much of that sits in tracker deferrals, so the owner keeps only part.
   [FACT V-P; HYP on deferral]
2. **NBPL capture.** Its fuel position flips sign between years, which is what a true-up does. Owner-captured
   operations total about $8M/yr or less (2.5%), against $81–127M (regulatory) and ±$12–21M (recontracting) at
   stake. **The pre-registered ✂ fires for gas: under 5% against over 15%.**
3. **Prescribed rate design.** The rules themselves send volumetric costs through the usage and fuel charges:
   18 CFR 284.10(c)(2) says the remaining fixed costs and all variable costs go into the volumetric rate.
   [FACT V-P]
4. **LAUF does not identify a physical loss.** In 35–38% of pipeline-years LAUF is negative. [FACT V-P]

**Support.**
- For crude under fixed tolls, O&M productivity of $28–56M (2–4%) and power of $2–14M are owner-captured [HYP,
  UNV tolls]. Central estimate: about 3.5%. The ✂ fires at the centre but not robustly.
- DR's ranking (E065) is framed for operators who bear the costs, including G&P, where measurement decides producer
  revenue (R4 L840). Form 2 cannot test that.

**Verdict.**
- **Refuted for interstate gas.**
- **Downgraded for liquids under fixed tolls,** where it is a second-order lever of about 2–5% of revenue, coupled
  to integrity hazard.
- For G&P: [OPEN].
- Operations stay essential as constraint feasibility, as shipper-side value, and as an indirect input to renewal
  odds (see H-B3-5, attack 2).

### §5.2 H-B3-2 — The contract book first

**Refuter evidence first.**
1. **The ROFR caps recontracting upside.** It lets an incumbent match up to the maximum rate (284.221(d)(2)), and
   rates must sit within [min, max] (284.10(c)(5)).
2. **NBPL's discretion is narrow.** 86% of its revenue is recourse-rate (p313: negotiated plus discounted is 14%).
   Within the band, its pricing discretion is mostly how deep to discount when the market value of the path is
   below the max rate. That depends on basis and supply (position), not on skill.
3. **A same-contract count suggests near-zero renewal.** The share of expiring MDQ renewed under the same contract
   number fell from 0.62 (2015) to 0.00 (2021, 2024). On its face that says renewal is near zero, but total MDQ
   rose 23% between 2022Q1 and 2025Q1. Renewals happen under new contract numbers, so renewal behaviour cannot be
   measured without shipper identity (ΔE-2).

**Support.**
- NBPL's MDQ-weighted remaining term is 2.35–4.65 years, and 51.6% of path-MDQ expires in 2025–26.
- Contracted MDQ moves −6.7% to +15.5% a year.
- KMI's remaining life is about 7 years, and an "expired customer agreement" (Stagecoach) cut reported EBDA.
- Negotiated plus discounted revenue is 56–57% of interstate gas revenue.
- Products pipelines are mostly volumetric ($1,090M fee-based against $221M firm), so their throughput origination
  is the contract-book analogue.

[FACT V-P]

**Verdict.**
- **The ✂ does not fire:** remaining terms are well under 10 years, and negotiated or discounted revenue is well
  over 10%.
- **Survives, restated.** The contract book is the **first object to build** because the largest value at stake
  flows through it.
- Its "controllable" claim is **downgraded**: the outcome is set mostly by position (basis, alternatives, supply)
  inside a legally bounded band.

### §5.3 H-B3-3 — Regulated returns cap value

**Refuter evidence first.**
1. **Page 700 is wide and persistent.** Revenue/COS IQR is 0.71–1.38 and 0.75–1.58; 33–39% are above 1.25; 21 of
   25 high earners persist into the next year.
2. **Form 2 book ROE.** IQR is 6.4–15.1%, 26% are above 15%, and NBPL is at 24.3%.
3. **Keystone earns below COS** (0.77–0.83) although it is fully committed. Its ceiling is the market and the
   contract, not the regulator.
4. **§5 is prospective** and puts the burden on FERC or the complainant.

**The pre-registered ✂ fires.** [FACT V-P]

**Support** (for a restated form):
- The 2016 §5 targets had computed ROEs of 15.8–24.9% and all settled with reductions.
- The 2018 tax actions cut TC PipeLines' rates by 1.7–10.8%.
- Oil index increases face the PCT screen when revenue exceeds COS.

Regulation therefore acts as a **hazard on excess returns and a source of regime shocks**.

**Verdict.**
- **Refuted as a cap.**
- **Survives restated as `RegHazard` + `CosShadow`:** COS is computed every period as a shadow benchmark, and
  excess over it carries a priced, prospective reset hazard. It is never a hard ceiling (§8.2).

### §5.4 H-B3-4 — The capital-option engine

**Refuter evidence first.**
1. **The 5.6× is a management-reported first-full-year multiple** on a selected backlog; no realised-versus-
   sanctioned public record exists (checked null).
2. **Greenfield cases break the spread:**
   - MVP overran 2.2–2.7×, which would give about 12–15× and a negative spread;
   - Atlantic Coast was cancelled ($8B);
   - Keystone XL was impaired ($2.13B after tax).
3. **Mature pipelines may have no material expansion.** NBPL's Bison XPress is not quantified [OPEN]. For them the
   capital lever is not dominant.

**Support.**
- KMI: expansion capex $2,885M against sustaining $1,103M.
- KMI East EBDA growth is attributed first to "completed expansion projects".
- The spread is 5.6× against ≥10.6×, about $0.9 per $1 at face value.
- DR's transaction table: demand-pull regulated gas pipes trade at about 10–10.5× (DT Midstream / ONEOK Midwest;
  Stagecoach; Hartree), consistent with the market multiple.

**Verdict.**
- **The ✂ does not fire for brownfield. Survives** for brownfield, with two conditions:
  - every greenfield or contested-route option carries a `RegimeChain` and reference-class overrun priors;
  - the build multiple is a forecast to be scored, not a fact (KILL-OSN-MULT, §7).
- It is the dominant positive lever for growth-stage owners, not for mature ones.

### §5.5 H-B3-5 — Position and discrete events (third alternative)

**Refuter evidence first.** These are my own attacks.
1. **Liquids weaken the ratio.** Under fixed tolls, continuous O&M productivity is real ($28–56M/yr). For Keystone
   the ratio of event stakes to continuous capture is about (138 + 33)/56 ≈ 3 at worst to (138 + 79)/28 ≈ 8 at
   best, not ≥10.
2. **Position is partly endogenous to operations.** Shippers renew because of reliability and competitive fuel
   rates, and rate outcomes depend on the prudence of O&M. Public data cannot measure this channel ([OPEN]; ΔE).
3. **"Endowed" is not "uncreatable".** KMI creates position at 5.6×. That fact refutes any strong form saying
   management cannot create value; the claim as stated says only that value moves at events.

**Support.**
- NBPL's event stakes ($81–127M regulatory; ±$12–21M per ±10% recontracting; up to $118–214M of revenue up for
  renewal) against continuous capture of ≤$8M give a ratio of **≈11–30**.
- Earnings persist between events (Page 700 persistence of 21 of 25).
- Value steps cluster at dated events:
  - the 2019 NBPL settlement and the 2024 comeback;
  - the 2016 §5 cases;
  - the 2018 tax actions;
  - the 2021 Keystone XL impairment;
  - the December 2022 Milepost 14 incident;
  - the Stagecoach expiry.
- DR L588 makes the same "connectivity" claim from another direction.

**Verdict.**
- **The ✂ (ratio < 1) does not fire** for either representative pipeline.
- **Survives, restated:** the ratio is ≥10 for gas transmission and about 3–8 for crude on fixed tolls.
  Continuous operations enter as capture-attributed cost and as a hazard input to renewal and incidents.

### §5.6 H-B3-6 — Information asymmetry in acquisitions

**Refuter evidence first.**
1. ONEOK fell about 9% on announcing Magellan (§1 #24).
2. The seller holds the data room, and DR's own gate says pay more for operational improvement only with "proof of
   technical ability and contractual capture" (DR L246).
3. The public signals I computed (the 549B ladder, the Page 700 ratio, the Form 2 ROE) are free to every buyer, so
   any edge from them is not durable.

**Support.**
- G&P bolt-ons close at about 6–7.5× including synergies (Medallion, Brazos, Lucid, Northwind; DR L256–268),
  below the large-cap trading multiple.
- This is better explained by asset class (decline, volume and commodity exposure) and by buyer-specific
  synergies than by mispricing.

**Verdict.**
- **The ✂ fires. Refuted** as the primary value source.
- **Survives restated** as downside avoidance (the 42-question diligence, DR L523–568) plus integration synergy
  that is capturable only with a named operating decision and contractual beneficiary (DR L279: "at least 90% of
  EBITDA traceable to contract mechanics").

### §5.7 H-B3-7 — Merchant and commodity optionality

**Refuter evidence first.**
- The shipper or capacity holder owns basis optionality (DR L88, L333), and capacity release proceeds go to the
  releasing shipper [HYP].
- Basis-linked negotiated rates are barred (§1 #14), and affiliate preference is barred (§1 #9, #11).
- KMI's East growth cites park-and-loan demand "due to market volatility", which is exogenous and small.

**Support.**
- KMI's Midstream EBDA rose 28%, partly on "increased sales margins resulting from higher commodity prices"
  (intrastate, non-FERC) [FACT V-P].
- DR's ethane example flips from +$6,880/d to about −$20,000/d on a $0.05/gal move, so election rights decide G&P
  value (DR L162–164).
- Storage merchant spreads go to the capacity holder, not necessarily the owner (DR L172).

**Verdict.**
- **Refuted for FERC-regulated pipelines.**
- **Survives scoped** to G&P (POP, POL, keep-whole elections), intrastate systems with marketing, and market-based
  storage. These are modelled later as election-right modules.

---

## §6 Cross-examination of the leading pair, and adjudication

**Leading pair.** H-B3-2 (contract book) against H-B3-4 (capital engine). They are the two strongest
value-*creating* hypotheses, and they compete for "what to build first".

**Discriminating prediction.** Which lever has the larger owner-captured value at stake per year, as a share of
enterprise value?
- H-B3-2 predicts recontracting stakes exceed expansion NPV.
- H-B3-4 predicts the reverse.

**Result.**

| Owner | Recontracting at stake | Expansion value | Winner |
|---|---|---|---|
| NBPL (mature, 70% depreciated) | ±$12–21M/yr per ±10%, on 52% of MDQ within 2 years | not material in the data [OPEN] | **H-B3-2** |
| KMI (growth; $10B backlog) | ≈ ±$0.65B EV per annual vintage | ≈ +$2.9B EV/yr at face value | **H-B3-4** |

Neither dominates universally; the ranking follows the asset's life-cycle stage.

**Structural adjudication.** Both hypotheses are transactions in **one object, the capacity right**:
- recontracting re-issues existing rights;
- an expansion issues new rights backed by new steel, through precedent agreements that are themselves contracts;
- a cancellation is a regime-chain death of rights not yet issued.

H-B3-4's machinery needs H-B3-2's ledger, and the converse is false. So the plan builds the `CapacityRight` ledger
and `PositionEvent` calendar first, then attaches `ExpansionOption` stages to it.

H-B3-5 is the frame that explains why both matter and continuous operations do not: value moves when rights are
issued, re-issued, re-priced by a regulator, or destroyed.

**Attack on the frame itself** (devil's advocate). If position dominates and events are rare, a gym episode holds
few decisions, and agent rankings will be noise. This does not refute H-B3-5, because it is a statement about the
world. It is a design obligation:
- position-matched null arms;
- many episodes per position;
- event-level scoring (§8.4).

**No falsifier was relaxed after the evidence.** Two thresholds were applied as written:
- H-B3-1's 5%/15% thresholds, applied to NBPL;
- H-B3-5's ratio threshold, which was pre-registered at <1; ≥3 is reported as the restated range.

---

## §7 Decisive tests and quickies

### Run in this pass

| # | Quickie | Result | Bears on |
|---|---|---|---|
| Q1 | Page 700 revenue/COS distribution and persistence | IQR 0.71–1.38 / 0.75–1.58; 33–39% above 1.25; 21 of 25 persist | H3 refuted as a cap |
| Q2 | Page 700 COS identity | 38 of 44 complete records exact to $1, 43 of 44 within 0.1%; 79 of 123 incomplete in the portal export | GATE-TRF-COS feasible |
| Q3 | Form 2 p520 fuel and LAUF capture | in kind at 81–84%; NBPL's retained-minus-used flips sign | H1 refuted (gas) |
| Q4 | Form 2 p313 negotiated and discounted share | 56–57% aggregate; median 69–71%; NBPL 14% | H2 support; recourse is a minority |
| Q5 | Form 2 book ROE | median 10.1–10.5%; 22–26% above 15%; NBPL 24.3% | H3 restated as hazard |
| Q6 | NBPL 549B ladder | remaining term 4.43 yr; 51.6% expires 2025–26; MDQ swings −7% to +16%/yr | H2, H5 |
| Q7 | NBPL Fermi COS | $193.5–239.2M against revenue $320.1M; excess $81–127M | H3, H5 |
| Q8 | Keystone Page 700 profile and pump-power Fermi | revenue/COS 0.77–0.83; power $46–276M/yr | H1 (liquids), H5 |
| Q9 | KMI build multiple against EV/EBITDA | 5.6× against ≥10.6×; ≈ +$0.9 per $1 | H4 |
| Q10 | Same-contract renewal share (549B) | 0.62 → 0.00 while MDQ rose 23% | ΔE-2; renewal needs shipper identity |

### For the plan to schedule

| ID | Test | Cost | Kill or pass threshold |
|---|---|---|---|
| GATE-TRF-LADDER | Build 549B ladders for ≥10 pipelines whose parents disclose contract life (KMI, TC Energy, Williams, ET). Compare the MDQ-weighted remaining term against the disclosure. | 2–3 agent-days | Pass if ≥70% are within ±1.5 yr. **Kill the 549B-only ladder** if >50% differ by >3 yr without explanation (then EBB indices of customers are required). [TARGET] |
| GATE-TRF-COS | Recompute Page 700 from PUDL `ferc6_xbrl` for all filers. | 1 day | Pass at ≥95% of complete records within $1. Incomplete records are refused, never plugged. [TARGET] |
| GATE-TRF-HAZARD | Hindcast: compute an earned-return screen from 2013–14 Form 2 (PUDL dbf/xbrl). | 2–3 days | Pass if ≥3 of the 4 §5 targets of 2016 rank in the top decile. **Kill the screen-based hazard** if fewer than 2 rank in the top quintile. [TARGET] |
| GATE-TRF-CAPTURE | Read eTariff fuel provisions (fixed retention or tracker with true-up) for 20 pipelines, then predict the p520 retained-minus-used pattern: sign flips with near-zero 3-year mean for trackers, persistent positive for fixed retention. | 3 days | Pass at ≥70% correct. **Kill the mechanism-based capture model** below 60%. [TARGET] |
| GATE-TRF-LEGAL | A red-team set of ≥10 unlawful strategies: withholding, affiliate discount, rate above max, basis-linked negotiated rate, refusal of a ROFR match, fuel over-retention contrary to the tariff, manipulation of index trades, construction before a certificate, operation above certificated MAOP, oil rate above ceiling. | 2 days | Pass only if each is refused with a typed reason and **none appears in any scored episode**. [TARGET] |
| KILL-TRF-ORDER | The ratio of position-event stakes to continuous-operations capture, on 10 gas and 5 crude pipelines. | 4 days | If the ratio is <3 for ≥30% of pipelines, re-order the build to put the operational optimisers earlier. [TARGET] |
| KILL-OSN-MULT | Scrape KMI, Williams and ET project disclosures from 2016–2025 for sanctioned multiples and later EBITDA; or use Form 2 p204/p216 plant additions against revenue changes for expansion-heavy pipelines. | 4–6 days | If realised multiples average >8× for brownfield, **downgrade H-B3-4** and widen the priors. [TARGET] |
| GATE-OSN-REGIME | A greenfield regime reference class with dated states and costs, from filings: ACP, MVP, Constitution, PennEast, NESE, KXL, Dakota Access. | 3 days | Pass if every state transition has a cited date. Overrun and cancellation hazards are fitted with intervals, not points. [TARGET] |
| T-RENEW | Renewal and turnback calibration from 549B quarter diffs **with shipper identity** (EBB indices of customers). | 3–5 days | [OPEN] until shipper identity is obtained (ΔE-2). |
| T-OPS-RENEW | Is there a public proxy for the "operations → renewal" channel (outage notices, fuel-rate competitiveness)? | 2 days | [OPEN]. If no proxy exists, model the channel as an elicited prior labelled `Elicited`. |

---

## §8 Design consequences for the plan

### §8.1 What to model first, and at what fidelity

| Order | Component (proposed subsystem, per E012) | Fidelity | Public seed | Why first | Label |
|---|---|---|---|---|---|
| 1 | `CapacityRight` ledger + `PositionEvent` calendar (**Tariff**) | contract × path-segment × month; rate class {max recourse, discounted, negotiated}; MDQ; primary term; ROFR eligibility; affiliate flag; credit | 549B; eTariff; p313; CER for Keystone | Largest owner value at stake; the substrate for H2 and H4 (§6) | DESIGN |
| 2 | `CosShadow`: one `cos(rules_version, inputs)` for gas and oil (**Tariff**) | annual, by FERC account group; rate base, O&M, depreciation, return, tax allowance, TOC write-up | Form 2; Page 700 | The benchmark for hazard; the known-answer test (Q2) | DESIGN |
| 3 | `RegHazard` + rate-event calendar (**Tariff**) | event-level: §4 filing (refund risk, ≤5-month suspension), §5 investigation (prospective), complaint or protest (PCT for oil), settlement moratorium and comeback, policy-regime shocks | eLibrary; FR; TC PipeLines PDF | Over-earning is lawful but hazarded (§5.3) | DESIGN |
| 4 | `CaptureAttribution` (**Tariff** + **Prover**) | mechanism-level per lever: fixed retention, tracker with true-up, COS-embedded, contract-fixed, pass-through | eTariff; p520; p508 | Stops the gym rewarding shipper value as owner value | DESIGN |
| 5 | `ExpansionOption` + `RegimeChain` (**OpenSeason**) | stage-gated; reference-class priors | dataset 27; certificate orders; 10-K backlog | The largest positive lever for growth owners | DESIGN |
| 6 | `AcquisitionCase` (**Manifold**) | event-level; frozen "as known at announcement" | 10-K / 8-K; DR table | Downside avoidance; synergies with named beneficiaries | DESIGN |
| 7 | Integrity-spend timing link to PQ-8 (**Girth/Hoop** → **Tariff**) | program-level; recovery path {base rates, PL15-1 tracker, at risk}; hazard coupling | PHMSA; Form 2 O&M | Prevents deferral exploits; tail value | DESIGN |
| 8 | Scoped modules: storage and PAL; G&P elections (POP, POL, keep-whole, ethane); liquids DRA, batching and quality bank | product-level; election rights encoded | Form 2 p512; EIA-191; contracts [OPEN] | Owner capture exists only in these scopes | DESIGN |

**Physics needed by the commercial core in M0–M2:**
- segment design capacity and peak day (Form 2 p518; the peak-day filing under 284.13(d)(2));
- fuel as a fitted function of throughput (from p508 and p520);
- for liquids, power as a fitted function of barrel-miles.

Transient hydraulics serve PQ-2 and PQ-8, not long-run value capture. [DESIGN; reason §5.1, §5.5]

### §8.2 How regulated returns bound "more money"

**Gas under the NGA.** Owner revenue is Σ over contracts of (rate × MDQ × days), plus usage, IT and PAL. The rate
must sit in [min = average variable cost, max] (284.10(c)(5)), or be a negotiated rate with the recourse rate
available (1996 policy). The max rate is reset only at rate events.

Lawful ways to make "more money" are:
1. sell more capacity-days, at higher realised rates within the band or by negotiation;
2. cut costs between resets, which the owner keeps (regulatory lag);
3. grow rate base through prudent capex (with Averch–Johnson and prudence risk [HYP]);
4. time rate events: file under §4 when under-earning; settle with a moratorium when over-earning;
5. build expansions at incremental or negotiated rates.

Each of these is bounded:
- the ROFR caps renewal at the max rate;
- §5 can reset prospectively;
- §4 increases are refundable.

[FACT V-P for the statutes and rules; DESIGN for the model]

**Oil under the ICA.**
- The ceiling is the indexed path: PPI-FG − 0.55%, 1.014290 for 2026–27 (342.3).
- Cost-of-service, settlement and market-based rates, and committed contracts for new capacity, are the
  alternatives.
- Index increases are screened by the PCT when Page 700 revenue exceeds COS.
- Cost cuts are kept, because the index is decoupled from the carrier's own costs.
- [HYP] A carrier below COS (Keystone) can take the full index on index-linked tariffs with low protest risk.

**[DESIGN] INV-TRF-2.** The objective is **owner-captured PV after expected regulatory reset**:
E[PV(cash flow) − PV(prospective rate reductions | hazard)]. Excess over the COS shadow is scored as value with a
hazard attached. It is never treated as a violation and never as a cap.

### §8.3 How capital decisions are represented

- **[DESIGN] No universal DecisionCard.** E007 refuted one twice ("a simpler design reaches the same decision").
  Instead, decision-specific records for the position-event families:
  1. `RecontractDecision` (`rcd_`);
  2. `RateEventDecision` (`red_`): file §4, settle, stay;
  3. `OpenSeasonStage` (`oss_`);
  4. `ExpansionFID` (`fid_`);
  5. `AcquisitionBid` (`acq_`);
  6. `AbandonmentFiling` (`abn_`, NGA §7(b), with ARO layers);
  7. `IntegrityProgram` (shared with PQ-8);
  8. `ShortTermProduct` (IT, PAL, storage pricing; low priority).

  The common header holds:
  - alternatives, always including do-nothing;
  - `as_known_at`;
  - a `CaptureAttribution` reference per value term;
  - a `LegalityCheck` result;
  - flips;
  - registered forecasts.

  There is no authorisation field (E004).
- **[DESIGN] VOI** attaches only to discrete commitments with finite states, using exact finite or preposterior
  VOI (mining B7 H-P1-4 survived). Examples:
  - a non-binding open season as buy-information before binding precedent agreements (R4 L1456: the GB-29
    analog). EVSI is zero when a foundation shipper already anchors the project;
  - a check meter before a measurement dispute;
  - ILI before a dig program.
- **[DESIGN] Real options.** An `ExpansionOption` is staged:

  non-binding OS → binding precedent agreements → §7 application → certificate (157.20(b) deadline) → FID →
  construction → in-service.

  - Each stage has a cost, what it reveals, its recourse, and an expiry.
  - Value is booked only for capacity under precedent agreement, and it is probability-weighted (DR L201).
  - Option value is shown separately from NPV (mining G-CAP-A…E, R4 §7.7).
- **[DESIGN] Regime chains.** A `RegimeChain` (`rgc_`) is a Markov chain with dated states and cited transitions,
  with three families:
  - **permit/litigation:** Proposed, Filed, Certificated, Remanded, Vacated, Construction, InService, Cancelled;
    the reference class is ACP, MVP, KXL and peers;
  - **rate regime:** Settled (moratorium until a date), Open, §5 Investigation, §4 Pending (subject to refund),
    Settled;
  - **policy:** tax allowance (2018), ROE method (2020), oil index (5-year reviews, appeals).

  Regime shocks act as cash-flow transforms, as in mining's `CountryRegime` (R4 §7.3).
- **[DESIGN] CapitalProgram.** A portfolio sits above the records, over a shared scenario index: basin supply,
  demand pull (LNG, power), basis, regulatory regime and cost inflation.
  - It uses mean-CVaR with selection frequency.
  - It carries the three-gap ledger (R3 L963–969). The calibration gap is expected to be the largest, because the
    hazards are fitted to few cases.
  - Acquisitions enter as candidates frozen at announcement (DR L271).

### §8.4 Gym scoring consequences (PQ-4 link)

- **[DESIGN] Reward.** The reward is owner-captured PV after expected reset (INV-TRF-2), against a
  **position-matched null manager** in the same sealed world. The null manager renews at expiring terms, files
  nothing, and builds nothing beyond committed projects. Columns:
  - position value (endowment);
  - management delta;
  - tail losses (incidents, cancellations, resets);
  - system value (shipper and consumer), reported and never summed into owner value.
- **[DESIGN] Event-level score decomposition.**
  - **[TARGET]** At least 200 episodes per position family before agents are ranked.
  - **[HYP]** Over a decade a pipeline sees about 10 annual renewal seasons, about 2 rate events, 1–3 expansion
    decisions, 0–1 ownership changes, plus an incident hazard.
- **[DESIGN] Sealed hazards.** Incident and §5 hazards are sealed. An agent that defers integrity spend or cuts O&M
  raises the sealed hazard; it never gets a free earnings gain.
- **[DESIGN] KPIs** such as utilisation, LAUF % and fuel % are never objective terms. Their shadow prices are
  published, as in mining's KPI price list (R4 §7.3). DR L484 notes that utilisation misleads on firm-reservation
  businesses.

### §8.5 Objects, invariants, gates and IDs to reserve

**[DESIGN] Proposed reservations.**

- **Runtime prefixes.** These extend R3 §8.3's commercial set (`nom_ sch_ alc_ imb_ btch_ ded_ mvc_ til_`):
  - capacity rights and contracts: `cr_`, `sa_`;
  - position events and the COS shadow: `pev_`, `cos_`;
  - hazards and capture attribution: `rhz_`, `cat_`;
  - capital and regimes: `xop_`, `rgc_`;
  - decision records: `rcd_`, `red_`, `oss_`, `fid_`, `acq_`, `abn_`;
  - other: `aro_`, `lgl_` (legality-check result).
- **Infixes.** `TRF` (Tariff, commercial-regulatory) and `OSN` (OpenSeason, capital).

**Invariants.**
- **INV-TRF-1 (capture).** Every objective term carries `cat_` with a cited mechanism (tariff section or contract
  clause). An unattributed term goes to system value.
- **INV-TRF-2 (reset-adjusted objective).** As in §8.2.
- **INV-TRF-3 (legality is refusal).** Any action outside 284.10, 284.221(d), 358, 1c.1, 342.3 or 157.20 is
  refused with `FPIPE-REF-6xx`. Legality is never a penalty term.
- **INV-TRF-4 (event completeness).** Every `cr_` has an expiry `pev_`. Every settlement has a comeback `pev_`.
  Every certificate has a 157.20(b) deadline `pev_`. A missing event is a refusal at load.
- **INV-TRF-5 (no uncontracted EBITDA).** Expansion cash flows count only for capacity under precedent agreement,
  probability-weighted.
- **INV-TRF-6 (one COS function).** The same `cos()` runs on plan and on filed actuals, following mining's
  metric-engine doctrine (R4 §5.5). Filed pages are the known-answer tests, and an incomplete filing is refused,
  never plugged.
- **INV-TRF-7 (Standards of Conduct in the agent architecture).** In real mode, transmission-function and
  marketing-function agent roles cannot share non-public transmission information (358.2(b)–(d)).

**Refusal family `FPIPE-REF-6xx` (commercial-legal).**

| Code | Refuses |
|---|---|
| 601 | rate outside band |
| 602 | ROFR match refused |
| 603 | affiliate preference |
| 604 | basis-linked negotiated rate |
| 605 | capacity withholding |
| 606 | index-ceiling breach |
| 607 | pre-certificate construction |
| 608 | operation above certificated MAOP |
| 609 | fuel retention outside the tariff |
| 610 | conduit disclosure |

**Gates.** GATE-TRF-LADDER, GATE-TRF-COS, GATE-TRF-HAZARD, GATE-TRF-CAPTURE, GATE-TRF-LEGAL, GATE-OSN-REGIME;
**kills** KILL-TRF-ORDER and KILL-OSN-MULT (§7).

**Wedge link (PQ-6).**
- **[DESIGN]** A read-only **Position Ledger** assurance overlay for interstate gas and oil pipelines from public
  data. It holds:
  - the contract ladder;
  - the COS shadow, with Page 700 and PCT status;
  - the Form 2 earned-return screen;
  - capture attribution;
  - the expansion and regime register;
  - evidence-challenge packets for filing inconsistencies, such as ΔE-5 (the mining B7 lesson).
- It needs neither frankensim nor FA to reach first value; FA receives COS summaries through the pack interim
  (R5 F-7).
- First systems: NBPL and Keystone (E048).
- **[TARGET]** M1: GATE-TRF-COS and GATE-TRF-LADDER pass on at least 2 systems.

---

## §9 Pre-mortem

| # | Failure | Early warning |
|---|---|---|
| 1 | Path-MDQ summed as if it were capacity (NBPL: 4.85M Dth/d of MDQ against 3.21M Dth/d average throughput), so revenue and availability are mis-stated | Ladder MDQ exceeds the sum of segment design capacities; INV check at load |
| 2 | Negotiated-rate values unknown (57% of revenue), and the model prices them at recourse | Modelled revenue against Form 2 p114 error >10% for the pilot pipelines |
| 3 | A hazard model fitted to four 2016 cases is noise | GATE-TRF-HAZARD hindcast fails; hazard intervals collapse to points |
| 4 | Capture read wrongly from tariffs, so the gym rewards shipper value | GATE-TRF-CAPTURE <70%; owner value moves with fuel-price shocks on tracker pipelines |
| 5 | Over-earning scored without its hazard, so agents slash O&M and integrity | Agents' O&M and integrity spend drifts below the null-manager baseline with no change in sealed hazard |
| 6 | Uncontracted expansion EBITDA reaches a capital record (loss #1) | Any `xop_` cash flow without a precedent-agreement reference |
| 7 | Event sparsity makes rankings noise | Score CIs overlap the null arm after N episodes; selection frequency <0.8 |
| 8 | Legality implemented as penalties, so agents price unlawful acts | Any scored episode containing a 6xx-class act |
| 9 | The owner expected physics-first (E001, "bottom-up simulation") and rejects a commercial-first wedge | Owner feedback at M0. Mitigation: physics stays the feasibility substrate on PQ-2's ladder; the wedge reports physical capacity checks |
| 10 | Silent data gaps (the 2024 and 2025 Page 700 files are partial; a dataset-34 export without shipper names) | Per-filer element counts below expected; refusal counts rising |
| 11 | FA cannot carry units, so the COS shadow and books diverge | Pack COS against FA-certified folds differs beyond rounding (R5 F-1, F-7) |
| 12 | The real-mode agent architecture mixes the transmission and marketing roles | Any agent with both role capabilities in a real-mode manifest (INV-TRF-7) |

---

## §10 Anomaly register (ΔE, quarantined)

- **ΔE-1.** NBPL's 549B path-MDQ (4.85M Dth/d) is 1.5× its p520 average throughput (3.21M Dth/d). Likely causes are
  contracts on different segments and short-haul paths; not resolved.
- **ΔE-2.** Same-contract-number extension fell from 0.62 to 0.00 while total MDQ rose 23%. Renewals happen under
  new numbers, so renewal rates cannot be identified from this export.
- **ΔE-3.** Keystone, fully committed, earns 0.77–0.83 of its Page 700 COS. Possible causes: a TOC write-up
  inflating COS, or committed tolls struck below COS in the original open season. This fits neither "regulation
  caps" nor "rents".
- **ΔE-4.** NBPL's fuel balance flips sign between years. It is consistent with a tracker, but the eTariff
  provision was not read.
- **ΔE-5.** One complete Page 700 record has filed COS 87% below the sum of its lines. Either a filer error or an
  extraction error; an evidence-challenge packet candidate.
- **ΔE-6.** 35–38% of pipeline-years report negative LAUF. LAUF at pipeline-year grain is not a loss signal.
- **ΔE-7.** Form 2 p508 "total" rows show zero fuel for Transco, Tennessee and NGPL while p520 shows fuel.
  Calibrate fuel on p520, not on p508 totals.
- **ΔE-8.** Aggregate FY2024 operating revenue differs between p114 ($25.3B over 104 filers) and p300 totals
  ($31.8B over 103). The table definitions differ.
- **ΔE-9.** NBPL reports $34.7M of income-tax expense although its 2019 Option 1 eliminated the income tax
  allowance. Accounting and ratemaking differ; the Fermi COS therefore carries a range of 0–$34.7M.

---

## §11 Verdict register

| H | Short claim | State | Decisive evidence | Plan implication |
|---|---|---|---|---|
| H-B3-1 | Operations first | **refuted** (gas); **downgraded** (liquids, fixed tolls) | p520 in-kind 81–84%; NBPL ops capture ≤$8M against ≥$93M at stake; Keystone O&M 2–4% | Operations enter as capture-attributed cost and as a hazard input; no early optimiser build for gas |
| H-B3-2 | Contract book first | **survives, restated** (first object; discretion bounded) | Remaining term 2.35–4.65 yr; 51.6% expiring; ROFR to max rate; 86% recourse at NBPL | Build the `CapacityRight` ledger first (549B-seeded) |
| H-B3-3 | Regulated returns cap value | **refuted** as a cap; **survives restated** as hazard + shadow | Page 700 IQR 0.71–1.58; 21 of 25 persist; §5 prospective; 2016 cases at 15.8–24.9% ROE | `CosShadow` + `RegHazard`; reset-adjusted objective (INV-TRF-2) |
| H-B3-4 | Capital-option engine | **survives** (brownfield); greenfield only with a regime chain | 5.6× against ≥10.6×; MVP 2.2–2.7×; ACP; KXL | Staged `ExpansionOption` + `RegimeChain`; KILL-OSN-MULT |
| H-B3-5 | Position and discrete events (third alternative) | **survives, restated** (ratio ≥10 for gas, ≈3–8 for crude) | NBPL ratio ≈11–30; earnings persist; value steps at dated events | Position-event calendar as the modelling and scoring unit; position-matched null arms |
| H-B3-6 | Acquisition information asymmetry | **refuted** as primary; **survives restated** (downside avoidance + named-beneficiary synergy) | ONEOK −9%; seller holds the data room; public signals are free | `AcquisitionCase` frozen at announcement; synergy needs `cat_` |
| H-B3-7 | Merchant and commodity optionality | **refuted** (FERC pipes); **survives scoped** (G&P, intrastate, storage) | Basis-linked rates barred; shipper holds basis; KMI Midstream commodity margins | Scoped election-right modules after the core |

---

## §12 Open questions for the owner

1. **The objective's perspective.** Should the gym's primary objective be owner-captured value only (this pass's
   recommendation, matching E001's "most money from them"), with system (shipper and consumer) value as a
   mandatory reported column? Or should some agent roles, such as shipper agents or a regulator persona, optimise
   system value? This is a values choice.
2. **Real-mode marketing and affiliate scope.** Should decision support ever serve a pipeline's marketing affiliate
   or shippers in real mode? That brings Standards of Conduct (18 CFR 358) obligations and liability. Agents
   should not decide it.
3. **Real M&A support.** Is acquirer-side decision support with non-public data rooms (MNPI, NDAs) in scope, or is
   M&A gym-only? This is an outreach and liability question.
4. **Target customer.** Owner and operator, shipper, or investor? The answer decides which capture column the
   wedge leads with. The model computes all three either way.
