RESULT_STATUS: MATERIAL_INCREMENT

# P04-VOI-wedge-and-data — value of information on the first milestone and the first real system

Run 20261127T235105Z. Operator: decision-theoretic value-of-information analysis with a reference-class check (B10) and
sensitivity (C5). Scope: PQ-6 together with PQ-5. Every number below is either a FACT read from a named file or
dataset, a derived figure with its derivation, or a TARGET. I assign no utilities and no probabilities. Rankings are
ordinal, and each cell gives its basis.

## WHAT I CHECKED

**Case and brief.** I read `PASS_BRIEF_COMMON.md` and `MOR_CASE.md` in full.

**Direct sources.**
- `franken_mining/planning/brenner/B5_wedge_sequencing_premortem.md` L1–459 (E006): the wedge hypotheses, the
  refuters, the EV and minimax framing, the dependency firewall (§5.4) and the M0–M2 ladder.
- `franken_pipelines/planning/research/R6_public_data_catalog_us_canada.md`: §0–§2 (L1–116), §3.1–3.16
  (L119–375), §4 (L377–432), §14.1 (L1173–1195), §16.1–16.4 (L1282–1368), §18 (L1472–1493), §19 (L1497–1636),
  §20 (L1639–1693).
- `franken_pipelines/planning/research/R4_mining_partIII_b_transplants.md` §4.10, L763–862 (E008, E069).
- `franken_pipelines/deep-research-result-chatgpt.md` (DR): L1–30, L146–240 (E062), L359–472 (E065, including the
  AI opportunity ranking at L426–441 and the small-operator deployment at L470) and L474–586 (E066, E068).

**Datasets downloaded and queried (NEW EVIDENCE, accessed 2026-11-27).** Each was saved to its own new directory
under `/Volumes/SANDISK_SSD/tmp/claude-501/-Users-jemanuel-projects-franken-pipelines/5c9fdd00-2fd9-405c-b900-e7fcdbe94fbf/scratchpad/mor_repro/P04-VOI-wedge-and-data/`.
The scripts are in `scripts/`. They were run with `python3 -I` or `sqlite3 -readonly`.
- CER throughput and capacity CSVs (Open Government Licence):
  - files: `https://www.cer-rec.gc.ca/open/energy/throughput-capacity/{foothills,alliance,westcoast}-throughput-and-capacity.csv`,
    saved to `dl_cer/`;
  - header verified: `Date, Day, Month, Year, Company, Pipeline, Key Point, Latitude, Longitude, Direction Of Flow,
    Trade Type, Capacity (1000 m3/d), Throughput (1000 m3/d), Throughput (GJ/d)`;
  - span 2006-01-01 to 2026-09-30;
  - script: `scripts/cer_summary.py`.
- PUDL nightly `ferc2_xbrl.sqlite.zip`:
  - source: `https://s3.us-west-2.amazonaws.com/pudl.catalyst.coop/nightly/`, saved to `dl_pudl/`;
  - size: 37.5 MB zipped, 216 MB unzipped; S3 last-modified 2026-11-27; 292 tables;
  - tables queried: `identification_001_duration`, `gas_account_natural_gas_520_duration`,
    `compressor_stations_508_duration`, `transmission_system_peak_deliveries_single_day_peak_deliveries_518_duration`,
    `monthly_quantity_revenue_data_by_rate_schedule_transportation_299_duration`, `transmission_lines_514_*`;
  - scripts: `scripts/gas_account.sql`, `scripts/boundary_share.py`, `scripts/avg_vs_peak.sql`, plus inline
    `sqlite3` queries.
- TC eConnects informational-postings landing page `https://ebb.tceconnects.com/infopost/`, fetched once. It lists
  NBPL but shows no history or archive controls. It is a JavaScript application, so the result is inconclusive.

**Web searches (generic queries, 2026-11-27; results are [S], secondary or snippet).**
- FERC NGA §5 investigations opened from Form 2 cost and revenue screens: FERC news release of 21 Jan 2016, worldpipelines.com
  22 Jan 2016, pgjonline Mar 2016.
- The Form 6 Page 700 screens: the Fed. Reg. 2021-03120 notice and the 2022 policy statement (govinfo 2022-01544).
- Litigation over fuel and LAUF trackers: NGI items found in the same search.
- The GTN XPress certificate CP22-2-000 (Oct 2023): Penn State Agricultural Law copy of the order, TC Energy project
  page, OGJ.

**Not checked.**
- 549B and Page 700 rows on data.ferc.gov (they need an API key).
- Form 3-Q instances.
- eTariff rate text.
- EBB history depth, beyond the one landing page.
- Pipe diameter and MAOP in certificate exhibits.

## CANDIDATE CLAIMS

### P04-VOI-wedge-and-data-C1 — observation (NEW EVIDENCE): Northern Border's free daily boundary now covers a small minority of its receipts, so R6's first-system rationale for NBPL is stale
- **Statement.** The CER Foothills key point **Monchy**, which feeds Northern Border at Port of Morgan, carried the
  following mean throughput: 1.91 Bcf/d in 2006, 1.39 in 2015, 0.59 in 2020, 0.44 in 2023, 0.45 in 2025 and 0.40 in
  2026 (Jan–Sep). Converted to energy, Monchy equals **20.4%, 22.2%, 13.9%, 13.0% and 13.8%** of NBPL's (CID
  C000626) Form 2 p.520 annual receipts for 2021–2025. NBPL's 2025 p.508 rows show the following run hours:
  - stations #1–#4 (Valley County MT, Roosevelt County MT ×2, McKenzie County ND): 0, 25, 236 and 100 h;
  - stations #5–#13: 7,685–8,676 h;
  - stations #14–#18 (electric drives): partial hours.

  Gas now enters NBPL mainly mid-line in North Dakota. R6 §19.1 (L1507–1508; E048) gives two reasons for choosing
  NBPL: "a mainline with one large entry", and "its upstream boundary is observed daily for free". Neither holds for
  2023–2026.
- **Scope.** NBPL, 2021–2026. Energy basis: CER GJ/d ÷ 1.055056 GJ/Dth against p.520
  `quantity_of_natural_gas_received_by_utility` (Dth).
- **Evidence.** E048, R6 L1501–1514; NEW EVIDENCE `dl_cer/foothills.csv`, `scripts/boundary_share.py` output; p.508
  2025 station rows for C000626.
- **Inference.** The non-CER share of NBPL inflow, about 78–87%, is observable only through EBB scheduled
  quantities. Those are scheduled, not measured (DR L372), and R6 L417 says they have no free archive. NBPL's
  distinctive calibration advantage has therefore gone.
- **Assumptions.**
  - Monchy deliveries go to NBPL.
  - CER's Foothills GJ column converts volume at a fixed factor. I verified that the daily ratio is 37.7996–37.8004 MJ
    per m³ over all 7,578 days. Using a fixed factor introduces a heating-value basis error of a few percent, which
    cannot move a 14% share to anything near the 80% seen at GTN.
- **Alternative/defeater check.** p.520 receipts may include non-physical quantities, such as displacement or backhaul
  contract quantities. C6 shows that NBPL's average daily delivery exceeds its single-day peak. That would lower the
  true physical total, which would raise Monchy's share. Suppose physical flow ran every day at the p.518 single-day
  peak (3.06–3.09 MMDth/d in 2024–2025). Monchy at 0.43–0.45 MMDth/d would still be only 14–15% of it. The defeater
  fails.
- **Reversal condition.** NBPL regains the advantage if TC eConnects keeps multi-year daily scheduled-quantity
  archives for the North Dakota receipt points. Cheapest test: one browser session on the NBPL OAC and
  scheduled-quantity reports with a date picker.
- **Materiality.** High. It changes the plan's named first system.
- **Uncertainty.** Low for the arithmetic. Medium for the physical interpretation.

### P04-VOI-wedge-and-data-C2 — observation (NEW EVIDENCE): GTN and Alliance US have most of their receipts observed daily in a free 20-year public series
- **Statement.** CER key-point energy as a share of each US pipeline's p.520 annual receipts, 2021–2025:

  | US pipeline | CER key point | Share of receipts |
  |---|---|---|
  | GTN (C000516) | Kingsgate | 81.5, 82.5, 80.3, 78.4, 79.3% |
  | Alliance US (C000118) | Border | 87.3, 89.8, 89.0, 88.8, 88.9% |
  | Northwest (C000640) | Westcoast Huntingdon Export | 42.7–48.3% |
  | NBPL (C000626) | Monchy | 13.0–22.2% |

  The CER series is daily from 2006. GTN's inflow varies: Kingsgate averaged 2.20 Bcf/d in 2026 (Jan–Sep) against
  2.55 in 2025, with capacity at 3.06. Alliance runs close to full: Border throughput averaged 1.60 Bcf/d against
  capacity 1.60 in 2025, a ratio of about 0.997. Alliance's derived heating value is 39.8–42.7 MJ/m³, mean 41.5 (about
  1,115 Btu/scf), which confirms the rich-gas description at R6 L1518. Foothills uses a fixed 37.8.
- **Evidence.** NEW EVIDENCE: the CER CSVs and the PUDL p.520 rows above. R6 L1290–1296, L1516–1519.
- **Inference.** One measure of calibration information per unit of effort is the fraction of system inflow that has
  a free, long, daily, independently published history. On that measure, GTN and Alliance US are 4–6 times NBPL.
  Utilisation that varies (GTN) carries more information for fitting capacity and fuel-versus-flow curves than
  saturated operation (Alliance). Saturated operation pins one operating point well.
- **Assumptions.** Kingsgate feeds only GTN, and Alliance Border feeds only Alliance US. Both are standard [U] and are
  not checked here. The CER figure and the US receipt figure probably come from the same custody meter, so they are a
  reporting-consistency pair, **not** an independent check meter (HYPOTHESIS).
- **Alternative/defeater check.** Rich Alliance gas needs a real-gas equation of state. fs-thermochem has
  Peng–Robinson but no GERG/AGA-8 (E017). That penalises Alliance for hydraulics, not for balance or commercial work.
  Northwest has the best-scripted EBB (R6 L1517), but its observed share is below 50% and it has storage and flows in
  both directions.
- **Reversal condition.** A free multi-year EBB archive for any candidate's non-CER receipts would reduce this
  criterion's weight.
- **Materiality.** High for the first-system choice.
- **Uncertainty.** Low for the arithmetic. Medium for the meter-independence question.

### P04-VOI-wedge-and-data-C3 — recommendation: name GTN as the first gas system and Alliance US as its paired second; demote NBPL; no liquids first system is needed before the hydraulics milestone
- **Statement.**
  1. The plan should name Gas Transmission Northwest (TC Energy, CID C000516) as the first real gas system.
  2. Alliance Pipeline US (C000118) is the paired second system. The two share a Canadian supply basin but differ in
     gas quality, in station design (7 × 31,206 HP mainline units against GTN's 12 mainline stations, in the 2025 p.508
     rows) and in utilisation regime.
  3. NBPL becomes a later system, valuable for Bakken supply forecasting.
  4. For liquids, the first milestone uses the whole Form 6 / Page 700 cross-section (C7). The choice of a single
     liquids twin (R6 suggests Keystone, with monthly CER data and batching absent in frankensim, E020) moves to the
     hydraulics milestone and is not decided here.
  5. A Texas intrastate system is not a first-milestone system. 18 CFR 284.13 posting duties apply to interstate
     pipelines (R6 L379–395); intrastate commercial data reduces to 549D proxies (R6 L309–316). Its RRC geometry (E060)
     matters for later geometry and integrity work.
- **Supporting claims.** C1, C2, C4.
- **Evidence.** As in C1, C2 and C4; R6 §3.9, §13.2.
- **Cost.** About the same as NBPL. The same source families apply (Form 2 through PUDL, 549B, eTariff, a TC EBB on
  tcplus.com rather than eConnects, and CER). The cost of switching the name in the plan is negligible now.
- **Reversibility.** High until the identity spine is populated. After that, adding a system is additive.
- **Acceptance test [TARGET].** In M0, reconcile daily CER Kingsgate against GTN's EBB scheduled receipts at Kingsgate
  for every overlapping day of the harvest. Then reconcile the annual sum against p.520 receipts. Report the
  residual's distribution and give every gap a named basis or a typed refusal.
- **Reversal condition.** C1's reversal test succeeds, or GTN's EBB (tcplus) proves unscrapable under its terms of use
  (R6 L418, the NAESB R26007 concern).
- **Plan text must assert.** The first system is chosen by a stated, measured criterion: the share of inflow with
  free daily history, together with variation in utilisation and topological simplicity. The measured values above are
  recorded, and R6 §19.1's NBPL rationale is recorded as superseded.
- **Materiality.** High.
- **Uncertainty.** Medium. GTN's EBB scrapability and history depth are unverified.

### P04-VOI-wedge-and-data-C4 — observation (NEW EVIDENCE): GTN has a documented compression step change that public data can observe before and after
- **Statement.** The GTN XPress certificate (CP22-2-000, 23 Oct 2023) [S] authorises the following ISO HP changes:
  - Athol 49,300 → 58,470;
  - Starbuck 54,000 → 86,640;
  - Kent 47,900 → 57,070.

  GTN's 2025 Form 2 p.508 still lists Athol at 49,300, Starbuck at 53,800 and Kent at 47,900 HP. The order also
  decided a cost-allocation question: HP from replacement compressors that was "not needed to replicate the prior
  service" should not be charged to existing customers [S].
- **Evidence.** NEW EVIDENCE: the PUDL p.508 rows for C000516 in 2025; search results for CP22-2-000 (aglaw.psu.edu
  copy of the order, TC Energy project page, OGJ, all accessed 2026-11-27).
- **Inference.** This is a public natural experiment. Its HP change is documented, and CER Kingsgate gives daily
  throughput before and after. Next April's p.508 will report the station HP, fuel and run hours. That makes it a
  pre-registerable forecast item resolving inside 6–12 months, and a calibration target for a later hydraulic twin.
  The physics (HP) meets the rates (cost allocation) in one docket.
- **Assumptions.** The in-service status of each phase is unknown [U]. The capacity step at Kingsgate (2.90 → 3.06
  Bcf/d between 2023 and 2024) is not attributed to this project.
- **Alternative/defeater check.** p.508 may lag in-service dates, or report derated HP. Either way the item resolves
  against a public filing.
- **Reversal condition.** If the project is cancelled or delayed past 2027, the natural experiment is lost for the
  6–12-month window.
- **Materiality.** Medium.
- **Uncertainty.** Medium (secondary sources).

### P04-VOI-wedge-and-data-C5 — observation (NEW EVIDENCE): option (a)'s public substrate exists for the whole interstate cross-section and balances, but only at annual and Q4-month resolution in the PUDL Form 2 XBRL
- **Statement.**
  - **Coverage.** 104–107 respondents per year (2021–2025) file a populated annual p.520 gas account. In 2025, 99 have
    a populated LAUF field and 82 have p.508 station rows with certificated HP.
  - **Annual LAUF as a share of receipts, 2021–2025:**

    | Pipeline | LAUF % of receipts |
    |---|---|
    | NBPL | +0.39, +0.18, +0.24, +0.20, +0.34 |
    | Alliance US | +0.30, +0.19, +0.20, +0.19, +0.27 |
    | GTN | −0.04, +0.12, +0.03, −0.04, −0.03 |
    | Northwest | −0.12 to −0.02, and −0.23 in 2023 |

  - **Fuel.** Fuel runs at 1.5–1.9% of receipts on NBPL, GTN and Alliance, and about 1.0% on Northwest.
  - **Balance.** Gas retained from shippers for fuel, minus (fuel used + LAUF), lies within ±0.65 MMDth (at most
    about 0.1% of receipts) for NBPL, GTN and Alliance in every year that has data. Alliance's 2021 retention field
    is empty. Northwest is +2.5 to +2.9 MMDth in 2023 and 2025.
  - **Monthly resolution.** Monthly p.520 and p.299 rows in this database cover only October–December. Q1–Q3 data
    would have to come from Form 3-Q (R6 L254, [S]), which this database does not contain.
  - **Cleaning hazards seen:**
    - run hours are stored as ISO-8601 durations (`PT8685H`);
    - "total" rows are mixed in with schedule and station rows;
    - resubmissions occur (Northwest's 2023 and 2024 reports were republished on 2026-08-20);
    - `system_name_axis` values are inconsistent.
- **Evidence.** NEW EVIDENCE: `scripts/gas_account.sql` and `scripts/boundary_share.py` outputs. E044, E053, R6 L249,
  L1177–1195.
- **Inference.**
  - E069's illustrative "persistent 0.2% LAUF" sits inside the range real pipelines publish each year.
  - The fuel-retention true-up line (R4 L835–837, "the money is unusually direct") can be observed per pipeline-year
    from public data.
  - Option (a) can run on about 100 systems at almost no marginal acquisition cost. The cost driver is cleaning, not
    extraction.
- **Alternative/defeater check.** p.520 field semantics may differ between filers (see C6). I did not read the Form 2
  instructions for these lines.
- **Reversal condition.** If Form 2 instructions show the LAUF field is defined differently across filers, the
  cross-sectional comparison needs per-filer bases before it means anything.
- **Materiality.** High. It establishes that options (a) and (d) are feasible on day 1.
- **Uncertainty.** Low for the values as filed. Medium for their comparability.

### P04-VOI-wedge-and-data-C6 — deductive: the DR's top-ranked AI opportunity does not carry over to a wedge with no operator data; the public analogue is a rank-and-flag screen whose first findings may be definitional
- **Statement.**
  - **Ranking premise.** DR ranks "meter/billing reconciliation" first with data readiness "High" (DR L430; E065).
    Its deployment description reconciles "the top revenue meters daily" (DR L470), which presupposes operator meter
    data.
  - **Identifiability.** With public data only, the balance exists at system-year level (plus Q4 months). R4 §4.10
    (L850–852; E069) shows that a 0.2% LAUF cannot be separated from receipt-meter bias, even at monthly resolution
    and even with an operator's own figures. A public-data engine therefore cannot **attribute** LAUF. It can rank
    pipelines, flag them, bridge bases and forecast.
  - **Example.** p.520 annual deliveries ÷ 365 exceed the p.518 single-day peak for 10, 11, 14, 11 and 10 of the 96,
    99, 97, 100 and 95 matched filers (2021–2025). NBPL and GTN are among them in 2025, at about 1.05× and 1.07×;
    Alliance is at about 0.92×.
- **Evidence.** DR L426–441, L470; R4 L845–854; NEW EVIDENCE `scripts/avg_vs_peak.sql`.
- **Inference.** The first "findings" of a public balance engine are likely to be basis differences, such as contract
  quantities against physical quantities, or the categories counted in p.518. They are not errors. Mining B5 hit the
  same refuter: "the differences are probably deliberate" (R-b2, B5 L245–251). Such bridges are useful for analysts'
  data hygiene but do not decide anything.
- **Alternative/defeater check.** Some of the 10–14 cases could be real reporting errors. That cannot be told apart
  without reading the filers' footnotes, which PUDL's raw tables partly omit (R6 L216–217).
- **Reversal condition.** If the plan obtains operator meter data, DR's ranking applies directly and option (a)
  becomes the strongest wedge.
- **Plan text must assert.** Public-data LAUF and fuel outputs are labelled as screens. Any attribution of LAUF to
  leak, theft or meter bias returns a typed refusal: the non-identifiability refusal (the REF-104 analogue, R4 L1996).
- **Materiality.** High. It controls loss #1 for option (a) and corrects a ranking that would otherwise be borrowed
  as-is.
- **Uncertainty.** Low for the deduction. Medium for whether the 10–14 cases are definitional.

### P04-VOI-wedge-and-data-C7 — observation (reference class): regulators and shippers already make decisions on the screens that options (a) and (d) compute
- **Statement.**
  1. In January 2016 FERC opened NGA §5 rate investigations of four pipelines (Tuscarora, Empire, Iroquois, Columbia
     Gulf) after staff analysed Form 2 and 2-A cost and revenue data for 2013–2014. The calculated returns on equity
     were in the high teens: Columbia Gulf 17.3% and 18.2% [S]. Other FERC releases in the same result set describe
     investigations of three and of two pipelines [S, titles only].
  2. For oil, a 2022 policy statement screens protested index increases with the Percentage Comparison Test. FERC
     investigates when the index increase and the change in the prior two years' Page 700 total cost of service
     (line 9) differ by more than 10 percentage points [S]. A 2020 proposal for a 15% revenue-over-cost denial test
     was found; whether it was adopted was not established [S].
  3. Fuel and LAUF trackers are litigated. An ALJ ordered Rockies Express refunds on its fuel and L&U tracker. ANR was
     ordered to remove storm losses from LAUF [S, dates not confirmed].
- **Evidence.** NEW EVIDENCE: searches on 2026-11-27 (FERC news release of 21 Jan 2016 via search; worldpipelines.com
  22 Jan 2016; pgjonline Mar 2016; govinfo FR 2022-01544 and 2021-03120; NGI items). R6 L256–277 (Page 700 lines and
  dataset 45).
- **Inference.**
  - A Form 2 cost-of-service and ROE screen for all gas filers, and a Page 700 test for all oil filers, reproduce
    screens the regulator itself has used.
  - Shippers, rate counsel, investors and FERC staff are a reference class of users who act on these outputs without
    any operator data.
  - Oil index outcomes resolve each June–July. Form 2 and 6 for calendar 2026 arrive in April 2027 (R6 L209). Both
    fall inside the 6–12-month window.
- **Assumptions.** These are secondary-source summaries. I did not open the primary orders, and www.ferc.gov blocks
  scripts (E049).
- **Alternative/defeater check.** §5 investigations are rare events, with a handful of positives. A hindcast of "the
  screen flags the investigated pipelines" therefore has very little discriminating power. This is mining's H-a
  "too few positives" problem (B5 L102–105). The Page 700 test is mechanical, so reproducing it shows correctness,
  not insight.
- **Reversal condition.** Primary orders show the screens were not based on Form 2 or Page 700 data.
- **Materiality.** High. It is the evidence that the wedge would be used, which loss #3 needs.
- **Uncertainty.** Medium ([S] tags).

### P04-VOI-wedge-and-data-C8 — recommendation: the first milestone should be a public regulated-system ledger that combines options (a) and (d) on one spine across the whole Form 2 / Form 6 cross-section, with a GTN deep-dive and a register-before-resolve forecast ledger; (c) is the known-answer harness, (b) follows at M2–M3, and (e) is deferred
- **Statement.**
  - **M0, months 0–3.**
    - Ingest p.520, p.508, p.518, p.299, the balance sheet and income statement, and O&M accounts for every Form 2
      filer for 2021–2025 (PUDL XBRL; the DBF archive from 1996 later).
    - Ingest 549B and Page 700 from data.ferc.gov, and the CER key points.
    - Emit per pipeline-year:
      1. a conservation check (receipts − deliveries − fuel − LAUF − Δlinepack − Δstorage − imbalances), with typed
         refusals;
      2. a cross-schedule basis register (C6);
      3. a cost-of-service and earned-ROE screen in the form FERC staff used (C7);
      4. for every oil filer, the Page 700 Percentage Comparison Test;
      5. for GTN: 549B MDQ × tariff reservation rate against Q4 p.299 revenue by rate schedule, and the CER-against-EBB
         boundary reconciliation (C3).
    - **Register** hashed forecasts before 1 April 2027 for every filer's calendar-2026 LAUF %, fuel %, retained minus
      (fuel + LAUF), single-day peak, and Q4 revenue by schedule, and for each oil filer's 2027 test status.
  - **M1, months 3–8.**
    - Score the forecasts at release in April 2027, and score the index outcomes in June–July 2027. Report the scores
      whatever they show.
    - Run a synthetic generator with seeded meter biases, LAUF and contract discounts. It is the known-answer harness
      and the gym's first hidden state (R4 L859–861). It is not the wedge.
  - **M2–M3.** The steady-state hydraulic twin of GTN (option b), gated by C9's tests and calibrated against Kingsgate
    daily data, p.508 fuel and hours, p.518 and the GTN XPress step (C4).
  - **Deferred.** The integrity ledger (option e).
- **Ordinal comparison (basis in brackets).**

  | Option | Claims resolvable by month 12 with no operator data | Reference-class users | Dependency on unconverged siblings | Exposure to loss #1 | Reuse later |
  |---|---|---|---|---|---|
  | (a) balance | High [about 100 filers × several metrics, April 2027; C5] | Medium [tracker litigants; C7.3] | None | Medium [LAUF misread as a leak; controlled by C6] | High [Prover/Linepack spine; gym hidden state] |
  | (d) rates and contracts | High [Form 2 ROE for about 100 filers; Page 700 for oil filers; 549B quarterly] | High [the regulator's own screens; C7.1–2] | Low [a local exact ledger avoids FA; E037, B5 §5.4] | Medium [numbers headed for regulatory filings must carry evidence class] | High [the Tariff subsystem; gym economics] |
  | (b) hydraulics | Medium [CER daily for GTN; OAC only if scraped] | Medium [engineers, capacity traders] | High [no steady gas nodal solver, E020; PR only, E017; churn, E026] | High [capacity and MAOP claims] | Highest for gym physics |
  | (c) synthetic gym | None real [truth is synthetic] | Owner-dependent [rider, E034] | Medium | Low | High |
  | (e) integrity | Very low [rare incidents; no ILI, E050] | Low | Medium [no corrosion, CP or B31G, E021] | Highest | Medium |

- **Supporting claims.** C2, C3, C5, C6, C7, C9.
- **Cost drivers (ordinal).**
  - The extraction cost of M0 is already mostly met: PUDL raw tables exist (C5).
  - The main costs are:
    - cleaning (C5's hazards);
    - a Form 3-Q harvester, needed for Q1–Q3 monthly data;
    - a data.ferc.gov key;
    - parsing rate tables out of eTariff RTF text (R6 L159), which is the largest single cost for (d).
  - (b)'s cost is dominated by building or lifting a solver and by gathering parameters (diameter and MAOP from
    certificate PDFs; p.514 carries length only, which I verified from its column list).
- **Reversibility.** High. (a) and (d) share the identity, units and provenance spine that every later milestone needs
  (E058 phases 0, 2 and 4). Nothing here fixes the authority model or the gym contract.
- **Acceptance test [TARGET].**
  1. Every p.520 pipeline-year either closes within a stated tolerance or carries a named basis or typed refusal. No
     number is uncited.
  2. Reruns are byte-identical.
  3. The forecast-hash timestamp precedes each filing's publication time, as recorded in the PUDL
     `publication_time` field.
  4. The Page 700 test reproduces FERC's stated rule on every oil filer.
  5. GTN's 549B × tariff reconstruction explains Q4 p.299 reservation revenue, with the unexplained remainder reported
     as the discounted and negotiated share and cross-checked against p.313.
- **Kill gate [TARGET].** The owner sets a threshold for the GTN reconstruction error. Above it, (d) reports
  quantities only (the contract ladder), not dollar values. If outside reviewers judge both (a) and (d) to be "nothing
  new", the weight moves to (b) earlier. Arranging those reviewers is an owner decision.
- **Assumptions.**
  - The owner's "free data" and "long-run value" values (E001) favour outputs that are verifiable now.
  - This recommendation defers frankensim's role to M2. That is in tension with the owner value "really leverage and
    expand frankensim" (E001). The reason is E020 and E026, not mining precedent. The owner may re-weight.
- **Alternative/defeater check.** On available evidence, (a) and (d) cannot be ranked against each other. (d) leads
  narrowly on users (C7.1–2), and (a) leads on reuse by the physics. That is why they are combined on one spine rather
  than ranked. The choice does not come from analogy alone: the mining wedge's reasons (B5 L24–29) are re-derived here
  from pipeline observables (C5, C7, and the resolution calendar).
- **Reversal condition.**
  - Operator data becomes available: (a) at meter level leads (C6).
  - The owner names AI-research benchmarking as the first reader and resolves the rider: a gym track rises (C10, C11).
  - A steady gas network solver reaches L3 in frankensim: (b) moves earlier.
- **Materiality.** High.
- **Uncertainty.** Medium.

### P04-VOI-wedge-and-data-C9 — recommendation: start the EBB harvester and pinned data snapshots in M0 week 1, whatever the wedge; this action dominates in every world state examined
- **Statement.**
  - From day 1, run a throttled, append-only harvester of OAC, design capacity, scheduled quantities by cycle, notices
    and the location master list for GTN, Alliance, NBPL and Northwest.
  - Pin PUDL by a stable version rather than `nightly`.
  - Archive CER CSVs at each quarterly update.
  - Record source, URL, retrieved_at, sha256 and parser version for each item (R6 L1616).
- **Supporting claims.** C1, C2, C8.
- **Evidence.**
  - R6 L417: EBB history is "the scarcest resource" and "no free archive exists".
  - R6 L414–418 and L115: terms of use and NAESB R26007.
  - NEW EVIDENCE: the PUDL nightly file was modified on the day I accessed it, and Northwest's republished 2023–2024
    reports show that values change after the fact.
- **Inference.** Every day not harvested is history lost for good. The other options' costs can be deferred.
- **Cost.** Low ordinal cost: a harvester for each platform. The risk is terms of use.
- **Reversibility.** Fully reversible: stop it.
- **Acceptance test [TARGET].** Daily snapshots with schema-hash checks. Gap days are logged as `not_observable`
  (E005).
- **Reversal condition.** The platforms' terms forbid automated retrieval. Then use NAESB endpoints if they are
  created, or manual capture.
- **Materiality.** High.
- **Uncertainty.** Low.

### P04-VOI-wedge-and-data-C10 — design_option: a time-sealed public-truth league as the gym's first real-truth track
- **Mechanism.** Agents (and the system's own estimators) register forecasts of public quantities that are not yet
  published: next April's p.520, p.508 and p.518 values; 549B quarterly contract changes; CER daily throughput;
  Page 700 test status. The truth is sealed by time. No simulator exploit or leakage from a sealed key (loss #2,
  E013, E031) can reach it, because the truth does not exist until the regulator publishes it.
- **Dependencies.**
  - C8's spine and C9's harvester.
  - The register-before-resolve forecast ledger (E005).
  - The owner's ruling on the rider (E034).
- **Cheapest prototype.** Freeze one forecast file for all Form 2 filers' calendar-2026 LAUF % and fuel % before
  1 April 2027, alongside a persistence baseline and a cross-sectional-median baseline (null arms, E031). Score it at
  release.
- **Promotion threshold [TARGET].** The scores separate at least one non-trivial forecaster from both null arms with
  intervals that do not overlap. If they do, the league becomes a standing gym track.
- **Retirement threshold.** No forecaster beats persistence after two release cycles. Such quantities are then too
  predictable to rank agents.
- **Defeater.** It measures forecasting, not management (A-03). It is one track, not the gym.
- **Materiality.** Medium.
- **Uncertainty.** Medium.

### P04-VOI-wedge-and-data-C11 — question (owner-only): who reads the first milestone first, and does the rider permit the gym audience?
- **Statement.** The owner has not stated a target customer (MOR_CASE L225–230). Which first reader should the first
  milestone serve?
  - shippers and rate counsel;
  - investors and M&A teams;
  - regulators and their staff;
  - operators;
  - AI-research benchmarking.

  How does the rider (E034) apply to an evaluation-harness audience? This is the crux that changes the ranking most:
  - shippers, investors or regulators: (d) leads within C8;
  - operators: (a) leads, but only with their data (C6);
  - AI research, with the rider resolved: C10 and (c) rise.

  Who arranges outside reviewers, and when, is also an owner decision (B5's "would you take a meeting" test).
- **Resolution.** An owner statement.
- **Materiality.** High.

### P04-VOI-wedge-and-data-C12 — question: cheapest tests that resolve the remaining cruxes
Each test is listed with what it would change.

| Crux | Cheapest test | What a result would change |
|---|---|---|
| Can the EBBs supply the history for NBPL's mid-line receipts? (C1) | One browser session on the TC eConnects NBPL scheduled-quantity report, with a date range. | Archives older than 2 years restore NBPL as a candidate. |
| Is (d)'s dollar reconstruction feasible? | GTN Q4-2025: 549B MDQ × reservation rate in the statement of rates, against p.299 T-schedule revenue and p.313. Requires a data.ferc.gov key. About one dataset pull plus one tariff section. | A large unexplained share confines (d) to quantities. |
| Are the gaps real errors or definitional? (C6) | Read the Form 2 instructions for p.518 and p.520, then re-run `avg_vs_peak.sql` by category. | If the gaps are definitional, (a)'s "finding" role shrinks to data hygiene and (d) leads. |
| Is Q1–Q3 monthly data accessible? | Pull one GTN Form 3-Q XBRL instance from the eCollection RSS feed (R6 L193–214). | If not accessible, the forecast ledger runs annually and on Q4 only, with fewer resolution events. |
| Can (b) be parameterised from public data? | Find GTN mainline diameter and MAOP in the public volumes of CP22-2 or older certificates. | If they are absent, (b) runs on synthetic, constrained parameters and calibrating to OAC becomes curve-fitting. Defer (b). |
| Is CER independent of the US meter? (C2) | Compare daily CER Kingsgate against GTN EBB scheduled receipts at Kingsgate over the first harvested month. | Identical values to the unit mean one meter. A noisy difference means two measurement chains (a public check-meter pair). |

## NULL OR BLOCKED RESULT

Not null. One residual is undecided: (a) and (d) cannot be ranked apart on present evidence. C8 combines them on one
spine for that reason, and C12 names the two tests that would separate them: the GTN p.299 reconstruction and the
definitional check on p.518/p.520.
