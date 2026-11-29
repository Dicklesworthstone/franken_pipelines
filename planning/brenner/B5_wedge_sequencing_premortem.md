# B5 — Wedge, sequencing and pre-mortem (PQ-6, with PQ-5)

- **Session** `RS-20261127-franken-pipelines-design` · **Pass** B5 (independent Claude-family Brenner pass) · **Date**
  2026-11-27.
- **Inputs read.**
  - `planning/brenner/BRENNER_BRIEF_COMMON.md` and `planning/mor/MOR_CASE.md` (E001–E075).
  - R6 §0–§4, §14.1, §16.1, §18, §19.
  - R4 §4.10, the Prover/Linepack derivation behind E069.
  - DR: executive overview, the operations and M&A openings, the public-data, AI-ranking and decision-tools sections
    (E061–E066), and the source-methodology section.
  - The mining precedent: `franken_mining/planning/brenner/B5_wedge_sequencing_premortem.md` (E006), read in full,
    and `B7_assurance_chain.md` (E007).
  - Public data and documents fetched this session. They are listed in §1 and §7, and each is tagged V-P (primary
    read), V-S (secondary) or UNV.
- **Not read.** Other B-pass files, `planning/mor/.mor/` and `planning/idea_wizard/` were not opened.
- **Scratch.** Scripts and downloads are under
  `/Volumes/SANDISK_SSD/tmp/claude-501/-Users-jemanuel-projects-franken-pipelines/5c9fdd00-2fd9-405c-b900-e7fcdbe94fbf/scratchpad/brenner/B5/`
  (scripts in `scripts/q1…q6`, data in `dl_*`).
- **Nothing outside this file was modified.**

**Labels.**
- [FACT] is sourced, by E id, URL or quickie id Q#.
- [DESIGN] is a choice this pass recommends.
- [HYP] is a testable belief.
- [TARGET] is a number to hit.
- [OPEN] is undecided or unknown.

Every number in this file is a target, a budget or a public figure. A Q# number is a public figure computed by this
pass from public files, with a single-pane execution that no other model family has re-run. None of them is a
franken_pipelines result.

---

## 0. Verdict in brief

- **Recommended wedge [DESIGN]: H-B5-3, "Ratebase", a regulated-economics assurance engine.** It reproduces the
  regulator's own public computations from raw filings, then screens every interstate pipeline. Its scope:
  - for oil, the Page 700 cost of service, index headroom and the percentage-comparison test;
  - for gas, the Form 2 earned return on rate base and the fuel and LAUF retention ledger;
  - later, the contract ladder from Form 549B.
  - Its outputs are evidence-challenge packets (E007), each with a pre-registered forecast of the next filing.
- **Ratebase passed the decisive quickie (Q6).** From PUDL Page 700 data and BLS PPI-FG alone, this pass reproduced
  FERC's November 2025 NOPR index differential as **−1.40 pp/yr against FERC's −1.42**, on 199/159 pipelines
  (full set / middle 80%) against FERC's 196/156. It also reproduced the July 2026 multiplier as 1.014222 against
  1.014290. No other candidate wedge has a public known answer it can hit in week 1.
- **The mining analogue is refuted as the wedge (H-B5-1, measurement/LAUF assurance).** The public gas account is
  closed by construction: receipts − deliveries − LAUF = 0 in **512 of 537** annual system rows, so LAUF is the
  plug (Q2). About 37% of filers report *negative* LAUF every year. The p.508 station fuel sums exactly to the p.520
  fuel figure, which is a second identity rather than an independent check. With public data, "assurance" reduces
  to peer-ranking a residual, and E069's non-identifiability applies. H-B5-1 survives as a Ratebase module (the fuel
  and LAUF retention ledger) and as an operator-data product at M5.
- **The capacity/hydraulic twin is refuted as the wedge (H-B5-2), and Northern Border is demoted.** R6 picked NBPL
  because its upstream boundary is "observed daily for free" (E048). But the CER Monchy key point carries only
  **13–14% of NBPL's 2023–2025 receipts**, at about 19% utilisation; in 2006–2013 it ran at about 85%. No EBB
  platform tested (0 of 3) returns OAC to a plain fetch, and no history archive exists.
- **First real systems [DESIGN].**
  - Gas: **Gas Transmission Northwest (C000516)**. 80–84% of its receipts are observed daily at CER Kingsgate, and
    its gas is lean, which suits the Peng–Robinson equation of state that frankensim has.
  - Gas second: **Alliance US (C000118)**, with 90–92% coverage at the CER Border key point. It carries rich gas and
    interfaces with processing, but it needs GERG-2008, which frankensim lacks (E017).
  - Liquids: **Keystone (C001060)**. CER border throughput equals Form 6 interstate barrels to within 0.5% for
    2020–2025, and committed volumes are 95–98% (Q4).
- **The forced third alternative (H-B5-7) survives in restated form.** It is a reality-resolved forecasting
  benchmark, in which the sealed truth is the future publication itself. It is not the wedge, because no outside
  party makes a decision on a leaderboard. It is adopted as Ratebase's scoring discipline from M0 and as the gym's
  "reality track" from M2. It is the only design in this slate whose ground truth no agent can see.
- **The investor-first framing (H-B5-6) is downgraded to the M4 delivery channel of Ratebase.** It reuses the same
  objects, but deals are lumpy and confidential, and FactSet and East Daley already sell the FERC compilations (W4).
- **The synthetic-only gym (H-B5-4) and the integrity ledger (H-B5-5) are refuted as wedges.** GasLib already exists
  for synthetic gas-network benchmarks (W6). Integrity outputs sit next to loss #1 and need segment data that is not
  public (E050). Both are kept: the synthetic generator as M1 infrastructure, integrity evidence state at M5.
- **Tariff-as-code (H-B5-8) is downgraded to the M1 Ratebase join.** Page 700 screens flag negotiated-rate lines
  (Dakota Access, ONEOK Elk Creek) unless each pipeline's rate basis is known, so the tariff join is mandatory
  before any packet leaves the system.
- **Why Ratebase builds toward the end-to-end gym.**
  - Cost of service, rate base, index ceilings and §4/§5 exposure are the legal boundary on "make the most money"
    (PQ-3).
  - The same screen code becomes the gym's regulator and shipper agents.
  - An agent that over-earns trips the same screen a real shipper would run.
- **Dependency firewall [DESIGN].** M0–M2 need no frankensim, no FA, no EBB and no operator data. The inputs are
  PUDL Forms 2 and 6, CER CSVs, BLS, FERC orders and eTariff.
- **Top pre-mortem risks (§9).**
  - F1 consultant parity: "Brattle and East Daley already do this".
  - F2 a screen read as an accusation.
  - F3 rate-basis blindness.
  - F4 vintage drift between originally filed and resubmitted data.
  - F5 the wedge never becomes a gym.
  - F6 the EBB door closes under NAESB R26007.

---

## 1. Web and source checks that sharpen or contradict MOR_CASE (accessed 2026-11-27)

| # | Finding | Label | Effect on the case |
|---|---|---|---|
| W1 | FERC's five-year oil index review (RM26-6) is final. The order was issued 24 Apr 2026 and sets PPI-FG − 0.55% for 1 Jul 2026–30 Jun 2031. The NOPR had proposed PPI-FG − 1.42%. The final order adopted LEPA's ROE-policy adjustment to the 2019 data, kept the originally filed 2019 data and trimmed to the middle 80%: 155 of 195 pipelines, 94% of barrel-miles. The NOPR set was 156 of 196. Method (Kahn): each pipeline's per-barrel-mile cost change from 2019 to 2024 → trim → average of median, mean and barrel-mile-weighted mean → difference from the PPI-FG change. ([FR 2026-08264](https://public-inspection.federalregister.gov/2026-08264.pdf) ¶¶2, 5, 50; [NOPR FR 2025-20762](https://www.govinfo.gov/content/pkg/FR-2025-11-24/html/2025-20762.htm) ¶¶6–11) | FACT V-P (text read locally) | Confirms E045's multiplier 1.014290 and gives the plan a **public known-answer target** that the regulator itself computed. Shipper coalitions have petitioned the D.C. Circuit ([White & Case](https://www.whitecase.com/insight-alert/ferc-finalizes-five-year-review-oil-pipeline-rate-index), V-S). |
| W2 | Protests of index increases are screened by the **Percentage Comparison Test**. FERC investigates when the index increase and the change in the prior two years' Page 700 line 9 cost differ by more than 10 percentage points. This is stated in a 2022 FERC document; whether it survives the 2026 rule was not confirmed. (search summary of [FERC index page](https://www.ferc.gov/industries-data/oil/general-information/oil-pipeline-index)) | FACT V-S; survival [OPEN] | A dated, annual, public decision point exists. Index filings take effect each 1 July. |
| W3 | FERC has opened NGA §5 rate investigations on the basis of estimated returns from Form 2 and Form 501-G data. It cited estimated ROEs for Natural Gas Pipeline Co. of America (28.5%, 20.8%) and Wyoming Interstate (17.7%, 19.0%), and the 501-G filings led to six §5 investigations. ([FERC news](https://ferc.gov/news-events/news/ferc-investigate-rates-charged-two-interstate-pipeline-companies), [INGAA](https://ingaa.org/wp-content/uploads/2018/02/33924.pdf), via search summary) | FACT V-S | The gas earned-return screen (Q5) has regulatory precedent. Q5 ranks NGPL first in 2025 at a crude 21.5% overall return. |
| W4 | East Daley's Pipeline Financial Dataset (FERC data from 2005, refreshed weekly) has been on Bloomberg since Jan 2022. FactSet sells FERC Form 2 and Form 6 schedule data, including the Page 700 cost of service. ([BusinessWire 2022](https://www.businesswire.com/news/home/20220105005275/en/East-Daley-Analytics-FERC-Pipeline-Financial-Data-Set-Now-Available-via-Bloomberg-Enterprise-Access-Point); [SoftwareOne listing](https://platform.softwareone.com/product/factset-oil-gas-industry-ferc-form-2-6/PCP-4843-2207)) | FACT V-S | **Data compilation is commoditised.** The wedge must differentiate on certified reproduction, scored forecasts, challenge packets and an agent API. Mining learned the same lesson: "we also do reconciliation" is not a differentiator. |
| W5 | NAESB R26007 was submitted on 30 Apr 2026 by pipeline companies (Kinder Morgan listed) to address high-volume automated traffic on informational-posting sites. Triage was approved 15 May 2026 and the EDM subcommittee was still working on it in Aug 2026. A participant noted that 18 CFR 284.12(b)(3) keeps informational postings public with no passwords, and a NAESB data mart was proposed. No final standard was found. ([R26007](https://www.naesb.org/pdf4/r26007.docx); [EDM notes](https://www.naesb.org/pdf4/wgq_edm_rmq_irteis050426dm.docx)) | FACT V-S | EBB harvesting is legal but contested. A wedge built on scraping carries policy risk (F6). |
| W6 | GasLib (ZIB) has seven gas-network instances, including the real-world-derived GasLib-582 and GasLib-4197 with nomination scenarios, and is widely used in optimisation papers. ([gaslib.zib.de](https://gaslib.zib.de/)) | FACT V-S | A synthetic-only gas benchmark is not novel (H-B5-4). |
| W7 | RTE's L2RPN challenges on Grid2Op (open source) have run since 2019, with an operator as sponsor. ([PMLR 2021](https://proceedings.mlr.press/v133/marot21a.html)) | FACT V-S | Benchmark wedges matter when a real operator sponsors them. Without one, H-B5-7 is a research artifact. |
| W8 | The PUDL nightly `ferc2_xbrl` (2026-11-27 build) contains **only Q4 Form 2 filings** (all 3,151 p.520 rows are `form2_Q4`), so p.520 and p.299 monthly rows exist only for Oct–Dec. | FACT V-P (Q2) | R6 §3.5's "Form 3-Q gives quarterly mass balance" requires parsing the eCollection XBRL feed. PUDL is not enough. |
| W9 | `api.data.ferc.gov` returns `API_KEY_MISSING` (HTTP 403). The dataset 34 (549B) page serves its CSV only through a JavaScript modal. | FACT V-P (Q8) | Form 549B is unreachable without a registered key. That is an owner action (§12). |
| W10 | Plain GETs of TC eConnects (NBPL asset 3029), Williams 1Line (NWP, an Angular shell) and Kinder Morgan TGP OAC (an ASP.NET postback grid) return **no OAC rows (0 of 3)**. | FACT V-P (Q7) | E051's "OAC is public" holds legally, but harvesting needs a headless browser, and history must be accumulated forward. |
| W11 | The CER Foothills key points are Kingsgate and Monchy (R6 had "probably Monchy" [U]). Monchy capacity is 66,100 10³m³/d (≈2.33 Bcf/d), with 0.45 Bcf/d average throughput in 2025. | FACT V-P (Q1) | Resolves R6 [U]. Refutes the NBPL boundary rationale. |
| W12 | NBPL p.508 for 2025: 18 station rows (no #15), 516,600 certificated HP, 17 units (station #1 reports 0 units), 18,049,570 Dth fuel, 139.9 GWh of electricity for the electric-drive Iowa and Illinois stations. | FACT V-P (Q2b) | Resolves R6's "17–19 stations, sources disagree" [S]. |
| W13 | Keystone's Form 6 respondent C001060 is "South Bow (USA) LP", formerly "TransCanada Keystone Pipeline, LP". Marketlink is C003649. | FACT V-P (Q3) | Resolves R6 [U] (CID lookup). |

**Checked nulls.**
- No free archive of EBB OAC history was found (consistent with R6 §4.2).
- I did not confirm that the Percentage Comparison Test survives the 2026 rule [OPEN].
- I found no East Daley Form 6 product page [UNV].
- PHMSA hosts were not tested; they block scripts (E049).
- eTariff XML was not fetched in this pass. H-B5-8's feasibility rests on R6 §3.2 [OPEN].

---

## 2. Decision frame

- **Goal.** Within about 6 months, and using public data only, produce an output that a named class of outside party
  would cite in a dated regulatory or commercial decision. That output must be built from objects the
  company-management gym will reuse unchanged. Within about 12 months, add a scored track record.
- **Constraints.**
  - No operator data (E050).
  - The substrate is Rust and asupersync (E001).
  - FA cannot hold FERC accounts or Dth/bbl (E037), so the wedge uses a local exact ledger.
  - frankensim has no steady nodal solver and no GERG/AGA-8 (E020, E017), so the wedge must not need them.
  - CEII applies (E052), and several hosts are bot-blocked (E049).
  - NAESB R26007 is pending (W5).
  - The licence rider (E034) is the owner's decision.
- **Asymmetric failure costs, as they apply to the wedge (MOR_CASE loss function).**
  1. A screen presented as a finding reaches a regulatory filing, protest or capital decision with false certainty.
     The wedge deliberately avoids safety, MAOP and integrity claims. Its exposure is regulatory, and that exposure
     is real.
  2. The wedge's objects train a gym that agents can game.
  3. The first milestone shows no value without operator data.
  4. Substrate stranding.
  5. Scope runaway: the wedge never becomes a gym.
- **Observables available now.** All were confirmed by fetch in this pass:
  - PUDL Forms 2 and 6: XBRL for 2020/2021–2025 and DBF for 1996/2000–2020;
  - CER key-point CSVs: gas daily and oil monthly, 2006–2026-09;
  - CER tolls and financials;
  - the BLS PPI-FG series;
  - FERC orders on govinfo and the Federal Register;
  - EBB postings, available forward only.
- **Method budget.** At most three method families for the wedge:
  1. exact regulatory arithmetic with provenance (Opinion 154-B cost of service, Form 2 rate-base reconstruction);
  2. robust statistics over the filer population (Kahn trimming, peer distributions, identity censuses);
  3. forecast registration and proper scoring (register-before-resolve, E005).

  Hydraulics, MILP and RL wait for their milestones.

---

## 3. Question of record and falsifier

**Question of record.** Which first deliverable satisfies all four of these conditions?
- (a) It is computable from public US and Canadian data alone within M0 (≤ 3 months).
- (b) It reproduces at least one number that an authority has already published (a known answer).
- (c) It maps to a dated decision that a named outside party makes, such as an index protest, a §5 complaint, a rate
  case, a fuel-tracker filing or an acquisition bid.
- (d) It reuses, unchanged, objects the end-to-end company-management gym needs.

Which M0–M6 ladder grows that deliverable into the gym, and which real gas and liquids systems should be modelled
first?

**Falsifier of the framing.** The framing is wrong if either of these is observed:
- (i) **No public-only computation meets (b) and (c) together.** Every candidate either fails its known-answer
  reproduction or maps to no dated decision. Then the first value must come from data access (an operator or
  shipper partnership), and the success criterion "value without operator-confidential data" (MOR_CASE) cannot hold.
- (ii) **The wedge and the gym share less than half of their objects** by count of persisted types. Then they are two
  products, and the plan should split into two tracks rather than sequence one ladder.

Q6 makes (i) false for H-B5-3. §8.2 lists the shared objects that keep (ii) false for H-B5-3.

---

## 4. Hypothesis slate

Every falsifier below (✂) was fixed before the matching quickie was run or read. None was relaxed afterwards.

### H-B5-1 — "Prover-public": measurement, balance and LAUF assurance on public gas accounts (the mining analogue)

- **Claim.** The pipeline twin of mining's assurance overlay (E006, E008) is the right wedge: a reconciliation
  posterior over each pipeline's receipts, deliveries, fuel, LAUF and linepack, built from Form 2 p.520, p.508 and
  CER data, with peer benchmarks and fuel-tracker checks.
- **Mechanism.** Fuel and LAUF are paid by shippers in kind, so a biased meter moves retained revenue (R4 §4.10).
  DR ranks meter and billing reconciliation as the #1 AI opportunity (E065).
- **✂ Falsifier.** In ≥ 90% of annual filings the public gas account closes as an identity, with LAUF as the
  residual, **and** no measured component is public at finer than annual resolution for the full year. If both
  hold, the public product can only rank a plug, and the wedge cannot produce a finding.
- **⌂ Expected if true.** Identity failures are common, or monthly measured series exist, so public data separates
  measurement bias from loss at least for large swings.
- **Category:** product wedge. **Origin:** precedent transplant (E006, E008, E069).

### H-B5-2 — Capacity and hydraulic twin of one system calibrated to posted OAC (Northern Border)

- **Claim.** A steady-state hydraulic and capacity twin of NBPL is the wedge. It would be calibrated to EBB OAC and
  scheduled quantities, the CER boundary, and Form 2 station fuel and peak-day figures.
- **Mechanism.** It shows physical credibility first, and the twin is the gym's physics (E044, E048, R6 §19.3).
- **✂ Falsifier.** The free daily boundary series covers < 50% of the system's receipts, **or** OAC is not retrievable
  with ≥ 1 year of history from any public archive or plain fetch. Either one means no calibrated output inside
  M0–M2.
- **⌂ Expected if true.** Monchy carries most of NBPL's receipts, and EBB OAC history downloads as CSV.
- **Category:** product wedge (physics-first). **Origin:** R6 §19.1 recommendation (E048).

### H-B5-3 — "Ratebase": a regulated-economics assurance engine over all interstate filers

- **Claim.** The wedge reproduces the regulator's own public computations from raw filings, then screens every
  pipeline:
  - the Kahn index review and annual multipliers for oil;
  - Page 700 revenue against cost of service and the percentage-comparison exposure;
  - the Form 2 earned return on rate base for gas (§5 exposure);
  - the fuel and LAUF retention ledger;
  - later, the 549B contract ladder.

  Outputs are challenge packets with pre-registered forecasts of the next filing.
- **Mechanism.** These numbers exist precisely so that shippers and FERC can check pipelines. They map to dated
  decisions (1 July index filings, protests, §4 and §5 cases, the D.C. Circuit challenge to RM26-6). They are also
  the legal boundary on value capture in the gym (PQ-3).
- **✂ Falsifier.** Any one of these refutes it:
  - (i) reproducing a regulator-published figure from public data misses by > 0.25 pp/yr after one fix cycle;
  - (ii) the screen cannot be made decision-meaningful without non-public data for pipelines carrying > 50% of
    Page 700 revenue;
  - (iii) the same certified outputs are already free and public, beyond raw data.
- **⌂ Expected if true.** The Kahn reproduction lands within 0.05 pp, screens flag a minority of pipelines with
  concentrated revenue, and rate basis can be joined from eTariff.
- **Category:** product wedge (assurance). **Origin:** this pass, from DR E066 ("contract rights are often more
  valuable than steel"), R6 §3.6 and E041.

### H-B5-4 — Synthetic-only gym first

- **Claim.** Build the sealed-truth synthetic pipeline company and the agent benchmark first, and use no real data
  until the gym is mature.
- **Mechanism.** The owner's first stated goal is the gym (E001). Synthetic truth avoids every data-access risk.
  Mining's sealed-truth harness is the only working precedent (E013).
- **✂ Falsifier.** A public synthetic gas-network benchmark already exists, **or** synthetic scores cannot be tied to
  any public real-world outcome within M0–M2, which fails MOR_CASE's criterion that the gym's scores "mean something
  about real pipeline management".
- **⌂ Expected if true.** No GasLib-like incumbent, and an argument for why synthetic rankings transfer.
- **Category:** infrastructure wedge. **Origin:** owner goal (E001, E031).

### H-B5-5 — Integrity belief ledger first

- **Claim.** A public-data integrity ledger is the wedge: PHMSA annual-report cohort marginals plus incidents, AER
  and CER pipe-attribute priors, and SSURGO corrosivity, giving segment-level probability of failure.
- **Mechanism.** Safety is the industry's first value. PHMSA data is keyed by OPID (E054).
- **✂ Falsifier.** The output cannot exceed PHMSA's own published cohort statistics without segment attributes that
  are not public (E050), **or** any segment-level output would be a safety number with false certainty (loss #1).
- **⌂ Expected if true.** Public joint attribute data for US segments.
- **Category:** product wedge (safety). **Origin:** R3 E012 (Girth/Hoop).

### H-B5-6 — Investor or acquirer first: an outside-in diligence twin of a named asset

- **Claim.** The first customer is an investor or acquirer, not an operator. The wedge is an outside-in underwriting
  twin of one named asset: contract ladder, revenue by rate schedule, regulatory headroom, utilisation and
  recontracting cliff, answering DR's 42 questions where public data can (E066).
- **Mechanism.** Investors lack operator data by definition, so the "no operator data" constraint is their normal
  state. The value per decision is large (E063: deals of $1–19B).
- **✂ Falsifier.** Commercial vendors already sell the public compilation (FactSet, East Daley), **and** the
  decision points are confidential or lumpy (fewer than about 5 observable decisions per year). Then the product's
  value cannot be shown inside 12 months.
- **⌂ Expected if true.** No vendor coverage, and frequent public decision points.
- **Category:** customer inversion. **Origin:** DR E063 and E066, and the brief's suggested alternative.

### H-B5-7 — The wedge is a reality-resolved forecasting benchmark, not a product feature

- **Origin: `third_alternative`.** It is not a blend of H-1 to H-6. Both "product for an operator" and "product for
  an investor" could be wrong.
- **Claim.** The first artifact is a public-data benchmark. Agents, and franken_pipelines' own models, register hashed
  forecasts of quantities that are not yet published, then are scored on resolution. Examples: next April's Form 2
  p.520 and Form 6 Page 700 values, CER monthly throughput, the next index multiplier, 549B renewals.
- **Mechanism.** The sealed truth is the future, so no agent and no developer can see it. This removes the leakage
  and exploit risks of a simulated Shadow world (E031, E072, loss #2). Scores are tied to reality, so they mean
  something. It needs no operator data, and it builds the forecast ledger (E005) first.
- **✂ Falsifier.** No outside party makes a dated decision on the benchmark's output, **or** there are fewer than 50
  resolution events per year across the chosen series, so the ranking is noise.
- **⌂ Expected if true.** Dense resolution events, and an operator or regulator sponsor (cf. L2RPN, W7).
- **Category:** benchmark wedge.

### H-B5-8 — Tariff-as-code: compile each pipeline's tariff into an executable, cited rulebook

- **Claim.** The wedge compiles eTariff XML into machine-executable rate schedules, fuel retention, nomination
  cycles, OFO penalties and imbalance cash-out rules, each with clause citations.
- **Mechanism.** It is agent-native, LLM-shaped work with deterministic validation (DR #5, E065), and the gym needs
  these rules (E033, PQ-3).
- **✂ Falsifier.** The compiled rulebook cannot be validated against any public known answer within M0. The test
  would be reproducing billed revenue by rate schedule (p.299), which needs 549B MDQ (key-gated) and full-year
  monthly p.299 (3-Q, not in PUDL).
- **⌂ Expected if true.** A known-answer billing reproduction for at least one system.
- **Category:** product wedge (commercial rules). **Origin:** DR E065, rank 5.

---

## 5. Evidence and refutation (refuter first)

### H-B5-1 — refuted as the wedge; survives as a Ratebase module and as an operator-data product at M5

- **Refuters.**
  - **Q2 identity census.** For annual system rows with receipts > 0, receipts − deliveries − LAUF = 0 (within 1 Dth
    or 1 ppm) in **512 of 537 rows (95.3%)**.
    - The 25 failures are mostly storage operators, where inventory is not in deliveries: Pine Prairie, Spire
      Storage West, Tres Palacios.
    - The others are Vector Pipeline 2025 (a residual of 138.3 MDth, 16.7%) and Southeast Supply Header 2022
      (−0.78%).
    - So LAUF is the residual by construction. The ✂ condition "≥ 90% identity" is met.
  - **Monthly resolution.** In PUDL, p.520 monthly rows exist only for Oct–Dec (W8). Even where months exist, they
    show the same plug. NBPL's monthly LAUF ran from −44,961 Dth (Oct 2021) to +782,354 Dth (Oct 2024) on about
    95–100 MDth/month of receipts.
    - That is roughly −0.05% to +0.8% a month, against a mean LAUF of 0.19–0.40%. This is E069's case: a
      persistent 0.2% bias cannot be seen month by month.
    - The ✂ second clause is met for the full year, because 3-Q months need the eCollection feed and are still the
      plug.
  - **Q2b.** p.508 station fuel sums exactly to p.520 fuel used for NBPL in every year 2021–2025. The two filings are
    one number, not two measurements.
  - **ΔE3, sign anomalies.** 34–39 of about 103 filers (≈37%) report *negative* annual LAUF each year; GTN is
    negative in 3 of 5 years. An annual gain cannot be a physical loss. The public LAUF line mixes meter error,
    linepack and accounting convention, and public data cannot separate them (E069, GB-25).
- **Support.**
  - The money is real. Across Form 2 filers, compressor fuel used was 543–611 MDth/yr and LAUF 74–113 MDth/yr in
    2021–2025. At an assumed $3/Dth that is about $1.6–1.8B and $0.22–0.34B a year [HYP price]. Aggregate LAUF rose
    39% from 2023 to 2025 (81.2 → 112.6 MDth).
  - The over- or under-retention per pipeline is computable. For NBPL, retained fuel + retained LAUF − fuel used −
    LAUF is +0.20, +0.21, +0.46, −0.63 and +0.52 MDth for 2021–2025, that is +0.018% to −0.053% of receipts.
  - 126 of 398 entity-year pairs moved LAUF by more than 0.15 pp year on year.
- **Verdict.** **Refuted as the wedge.** ✂ fired on both clauses. Public data supports filing-consistency checks
  (the 25 identity failures are themselves packets), peer ranking of a residual, and a retention ledger. None of
  these separates loss from meter bias. It survives as two things:
  - (a) the Ratebase **fuel and LAUF retention ledger** at M1, a tariff-revenue item rather than a measurement
    claim;
  - (b) the operator-data Prover at M5, where DR's #1 ranking applies (E065).

### H-B5-2 — refuted as the wedge; becomes the M3 physical layer, and NBPL is demoted

- **Refuters.**
  - **Q1.** The CER Monchy key point carried 0.42–0.45 Bcf/d in 2023–2025, at 19–20% utilisation of 66,100 10³m³/d.
    In 2006–2013 it carried 1.8–2.0 Bcf/d at about 85%.
  - **Q4.** Monchy is **13–14% of NBPL's Form 2 receipts for transmission** in 2023–2025 (21–23% in 2021–22). The
    other 2.4–2.8 MDth/d enters at US points that are visible only on the EBB, going forward. ✂ (< 50%) fires for
    NBPL.
  - **Q7.** No OAC rows came back from TC eConnects, Williams 1Line or Kinder Morgan TGP to a plain fetch, and no
    archive exists (R6 §4.2). ✂ (≥ 1 year of retrievable history) fires for every US system.
  - **Physics gap.** frankensim has no steady nodal solver (E020, E025), and geometry is not public (E046).
  - **ΔE1.** NBPL's Form 2 receipts (3.0–3.3 MDth/d) and its 2021 single-day peak of 3.12 MDth/d conflict with R6's
    quoted capacity of 2.3–2.5 Bcf/d [S]. The twin's first calibration target is itself disputed.
- **Support.**
  - Boundary coverage differs sharply between systems (Q4): Alliance US 0.87–0.92 at CER "Border"; GTN 0.80–0.84 at
    Kingsgate; Keystone CER border barrels equal Form 6 interstate barrels to 1.00 (≤ 0.5%).
  - Form 2 gives per-station fuel, hours (as ISO-8601 durations, a parser gotcha), certificated HP and peak day
    (Q2b), which are real calibration targets for a steady model.
- **Verdict.** **Refuted as the wedge** on both clauses. It survives as the **M3 physical layer**, on systems chosen
  by boundary coverage: GTN, then Alliance for gas, and Keystone for liquids. NBPL is demoted from first gas system
  (§8.4).

### H-B5-3 — survives (the recommended wedge)

- **Refuters, stated as strongly as I can.**
  - **R3a Commoditised.** FactSet and East Daley sell FERC Form 2 and Form 6 data (W4). Shippers' experts (Brattle,
    for example) compute the Kahn index (W1 ¶¶ on Brattle reports). FERC publishes its own Attachment A workpapers.
    Reproduction alone tells nobody anything new.
  - **R3b Rate-basis blindness (Q3).** 115 of 230 oil filers had revenue/CoS > 1.05 in both 2024 and 2025, $22.08B
    of $33.10B interstate revenue. The largest include Dakota Access (2.14/1.94), ONEOK Elk Creek (2.09/2.32), ONEOK
    Bakken (2.52/2.81) and Energy Transfer GC NGL (3.58/3.29).
    - Many of these carry negotiated or committed rates, which no index or cost screen governs [HYP].
    - Without the tariff join, the screen is half false positives.
    - 81 of 230 filers showed revenue growth exceeding cost-of-service growth by more than 10 pp from 2024 to 2025,
      the same problem.
  - **R3c Crude gas returns (Q5).** The earned-return screen omits working capital, regulatory assets and CWIP
    treatment. Its median of 8.8% (2025) and its p90 of 18.1% are construction-sensitive.
  - **R3d Who acts.** The users are counterparties of the operator (shippers, FERC staff, state advocates) or
    investors, not the operator whose company agents are meant to run (E001).
  - **R3e Slow decisions.** §5 cases are rare. The Kahn review comes every 5 years.
- **Test against ✂.**
  - (i) **Q6 known answer.** From PUDL Page 700 (DBF report year 2019 as originally filed; XBRL 2024 as first
    published in 2025) and BLS PPI-FG:
    - 199 matched pipelines against FERC's 196;
    - middle 80% n = 159 against FERC's 156;
    - median 13.13%, mean 21.57% and weighted mean 16.63% five-year cost change per barrel-mile, composite 17.11%;
    - PPI-FG 2019→2024 is +25.28% (205.742 → 257.744);
    - annualised, the differential is 3.21% − 4.61% = **−1.40 pp, against FERC's −1.42**.
    - It is off by 0.02 pp with naive name matching. The July 2026 multiplier check, PPI(2025)/PPI(2024) − 0.0055,
      gives 1.014222 against 1.014290.
    - ✂(i) does not fire.
  - (ii) **Rate basis.** It is not in Page 700, but it is public in eTariff. Each tariff states its rate methodology
    (index, cost-based, negotiated, market-based, settlement) [HYP, R6 §3.2]. ✂(ii) does not fire on present
    evidence. M1 schedules the test (§7.2, T-3).
  - (iii) **Free and public.** FERC's workpapers are public for the five-year review. Annual per-pipeline screens,
    gas earned-return ranks with intervals, and forecasts of the next filing are not published free in certified
    form [HYP; W4 shows only paid data compilations]. ✂(iii) does not fire, but R3a forces the differentiation.
- **Support.**
  - Dated decisions exist every year: Page 700 is due 18 April, index ceiling changes take effect 1 July, and protests
    follow under the 10 pp test (W2).
  - §5 investigations from Form 2-derived ROE have precedent (W3), and Q5 ranks NGPL first in 2025 (crude 21.5%), the
    same pipeline FERC once investigated on that basis.
  - Cross-regulator closures exist (Keystone CER = Form 6).
  - Every object is a gym object (§8.2).
- **Answers to R3d and R3e.**
  - The operator's regulatory staff need exactly what shippers and FERC can compute about them (exposure
    management).
  - The gym needs the regulator and shipper side to make "maximise value" lawful and ungameable.
  - Decision cadence is annual for every oil filer (about 230) and every Form 2 filer (about 105), so there are
    about 335 screen-and-resolve events a year. That density answers R3e.
- **Verdict.** **Survives.** The reasons: a known answer hit in week 1, decisions on a dated cadence, and objects that
  carry over to the gym. Its acceptance must include the tariff join (R3b) and interval-valued gas screens (R3c), and
  its differentiation must be certificates plus forecasts, never data (R3a).

### H-B5-4 — refuted as the wedge; mandatory infrastructure from M1

- **Refuters.**
  - GasLib exists, with real-world-derived instances and nomination scenarios (W6). ✂ fires on its first clause.
  - Synthetic scores have no public resolution, which fails MOR_CASE's success criterion. E013 and E031 show that no
    suite gym exists, so the gym would be built with no external check.
  - The licence rider makes any published agent benchmark an owner decision (E034).
- **Support.** Sealed truth is required for counterfactual training, because reality gives one trajectory. Mining's
  harness exists (E013).
- **Verdict.** **Refuted as the wedge.** The synthetic company generator v0 is required at M1, seeded from Ratebase
  objects. It must differ from the agent's model (the Shadow principle, E072). It is scored alongside the reality
  track from M2 (H-B5-7).

### H-B5-5 — refuted as the wedge; deferred to M5

- **Refuters.**
  - Segment wall thickness, grade, MAOP and ILI are not public (E050). A public-only segment probability of failure
    is a synthetic number sitting next to safety decisions, which is loss #1.
  - PHMSA already publishes cohort trends (R6 §6.2), so the public output cannot beat the regulator's own tables.
  - PHMSA hosts block scripts (E049).
  - ✂ fires on both clauses.
- **Support.** CER incidents carry pipe attributes (E047), and AER provides joint priors (E055). Both are useful for
  the gym's hidden defect population.
- **Verdict.** **Refuted as the wedge.** It returns at M5 as an *evidence-state* map ("assessed or not, stale or
  current"), never "safe" or "unsafe", which follows mining's tailings rule.

### H-B5-6 — downgraded to Ratebase's M4 delivery channel

- **Refuters.**
  - FactSet and East Daley cover the compilation (W4). ✂ clause 1 fires.
  - DR lists 12 transactions over about five years (E063), roughly 2–3 public decisions a year, and diligence happens
    in confidential data rooms. ✂ clause 2 fires.
  - Value per deal is unobservable inside 12 months, and MNPI and lane contamination apply (mining F3).
- **Support.** The questions investors ask (E066 Q1, Q2, Q22, Q23, Q33, Q39) are Ratebase outputs, and the gym's M&A
  layer needs the same NAV objects.
- **Verdict.** **Downgraded.** It survives only as a restatement of H-B5-3's outputs delivered to a different reader.
  It becomes the M4 investor channel (contract ladder, NAV, a named-asset twin with an explicit "operator data
  required" list, per DR). It is not a separate wedge.

### H-B5-7 — survives in restated form (adopted as the scoring discipline, not the wedge)

- **Refuters.**
  - ✂ clause 1 fires. No outside party makes a dated decision on a leaderboard, and L2RPN mattered because RTE
    sponsored it (W7). No pipeline sponsor exists [OPEN], and approaching one is an owner decision (§12).
  - Annual Form 2 and Form 6 series give one resolution a year per series.
- **Test against clause 2.** There are about 335 annual filer-level Page 700 and Form 2 events. Add 24 CER gas key
  points and about 20 oil key points at monthly resolution (Q1, Q4). That gives roughly 335 + 44 × 12 ≈ 860
  resolution events a year. Clause 2 does not fire.
- **Support.** It is the only design whose truth is unavailable to every agent. That is the strongest answer to loss
  #2 in the whole slate.
- **Verdict.** **Survives restated.** It is not the wedge. It is the epistemic discipline inside the wedge: every
  Ratebase packet carries a registered forecast, and from M2 the gym's reality track runs agents against the same
  resolutions.

### H-B5-8 — downgraded to the M1 Ratebase join (open on feasibility)

- **Refuters.**
  - No known-answer validation is available inside M0. Billing reproduction needs 549B (key-gated, W9) and
    full-year monthly p.299 (3-Q feed, W8). ✂ fires for M0.
  - LLM tariff extraction errors would put false certainty into a commercial decision.
- **Support.** R3b shows that the rate basis is *necessary* for Ratebase to mean anything.
- **Verdict.** **Downgraded.** Its narrow form, a classification of each tariff's rate basis with clause citations,
  is a mandatory M1 component. Full rule compilation (nominations, OFOs, cash-out) is M2–M3 gym work. Feasibility on
  eTariff XML is [OPEN] (T-3).

### EV matrix [HYP; scores are this pass's elicitation, Impact × Confidence ÷ Effort, each 1–5]

| H | Impact | Confidence | Effort | EV | Gym reuse (0–1) |
|---|---|---|---|---|---|
| H-B5-3 Ratebase | 4 | 4.5 (Q6) | 2.5 | **7.2** | 0.8 |
| H-B5-7 benchmark | 2.5 | 4 | 2 | 5.0 | 0.9 |
| H-B5-8 tariff-as-code | 3.5 | 2.5 | 3 | 2.9 | 0.7 |
| H-B5-1 Prover-public | 2.5 | 2 | 2 | 2.5 | 0.5 |
| H-B5-6 investor twin | 4 | 2 | 3.5 | 2.3 | 0.6 |
| H-B5-4 synthetic gym | 3 | 2 | 4 | 1.5 | 1.0 |
| H-B5-2 hydraulic twin | 4 | 1.5 | 4.5 | 1.3 | 0.7 |
| H-B5-5 integrity ledger | 4 | 1 | 4 | 1.0 | 0.4 |

What would change the ranking:
- T-3 finds that rate basis cannot be classified for pipelines carrying ≥ 50% of revenue. Then H-B5-3's confidence
  falls to about 2.5 and its EV to about 4.0.
- An operator or regulator sponsor appears. Then H-B5-7's impact rises to about 4 and it leads.

---

## 6. Cross-examination of the leading pair and the adjudication

The leading pair is **H-B5-3 (Ratebase)** against **H-B5-7 (the reality-resolved benchmark)**. The brief asks for a
test of the mining analogue, so I also put H-B5-3 against H-B5-1.

### 6.1 H-B5-3 against H-B5-7: four discriminating predictions

| # | Prediction | H-B5-3 says | H-B5-7 says | Observation | Winner |
|---|---|---|---|---|---|
| P1 | A regulator-published known answer is hit inside M0 | Yes: Kahn within 0.05 pp | Nothing to hit until resolution | Q6: −1.40 against −1.42; multiplier 1.014222 against 1.014290 | H-B5-3 |
| P2 | A dated outside decision consumes the output within 12 months | Yes: 1 July index filings, protests under the 10 pp test, §5 exposure, the D.C. Circuit challenge to RM26-6 | No: rankings inform no filing | W1–W3 against W7 (no sponsor) | H-B5-3 |
| P3 | No agent can see the ground truth | Partly: screens are computable by anyone, so they are not a gym score | Yes: the truth is the future | By construction | H-B5-7 |
| P4 | Objects are reused unchanged by the gym | FilingFact, RegScreen, RateBasis and CostOfService become the regulator agent | ForecastRegistration and resolution become the reality track | Both. They are disjoint and complementary, not rival | Tie |

**Adjudication.** P1 and P2 are the wedge criteria in §3 (b) and (c), and H-B5-3 wins both. P3 is the gym-validity
criterion, and H-B5-7 wins it. The two do not compete for the same role, so the plan adopts:
- **H-B5-3 as the wedge;**
- **H-B5-7 as a binding invariant of the wedge.** No packet ships without a forecast registered before the
  resolution source's statutory date, such as the 18 April Page 700 deadline.

This is a composition of distinct roles, not a blend of claims. Each hypothesis keeps its own falsifier. If T-1
(the forecast-versus-persistence test, §7.2) fails, H-B5-7's contribution is removed and H-B5-3 stands as a
reproduction and screening tool.

### 6.2 H-B5-3 against H-B5-1: is the pipeline analogue of mining's overlay right?

- **The discriminating prediction.** Mining's overlay worked because mine-to-mill reconciliation has *independent
  measurements* on both sides of the balance (E008), so a public reproduction plus a site posterior can find metal.
  The gas account published to FERC is instead *closed by construction* (Q2: 95.3%).
- The pipeline's independent measurements (custody meters, chromatographs, SCADA linepack) are all operator-internal
  (E050). The public-data half of the mining wedge therefore transplants badly. The part that transplants is the
  **public reproduction of a regulator-facing figure**, which in pipelines is regulated cost of service, not mass
  balance.
- **H-B5-1 is killed as the wedge.** Its ✂ fired before Ratebase was considered (§5). It is not killed by comparison.

### 6.3 What would reverse the adjudication

- T-3 fails: rate basis cannot be classified for at least 50% of Page 700 revenue.
- T-2 fails: two outside reviewer classes rate the packets "nothing beyond our consultant".
- An operator data partner appears before M2. H-B5-1's operator version then becomes a strong parallel M2, like
  mining's site pilot. That is an owner decision (§12).

---

## 7. Decisive tests and quickies

### 7.1 Quickies run in this pass (single-pane; not re-run by another family)

| Q | Test | Data | Result | Fires |
|---|---|---|---|---|
| Q1 | Monchy throughput, capacity and utilisation, 2006–2026 | CER `foothills-throughput-and-capacity.csv` (15,156 rows; Kingsgate, Monchy) | Avg 1.91 Bcf/d (2006) → 0.45 (2025). Utilisation 0.85 → 0.20. Capacity flat at 61,500–66,100 10³m³/d, with only 2–3 distinct values a year, so the series carries little hydraulic information. GJ per 10³m³ = 37.80 (constant; a fixed conversion, not a measurement) | H-B5-2 ✂ for NBPL |
| Q2 | p.520 identity census and LAUF population | PUDL `ferc2_xbrl`, 2021–2025, 111 entities | 512/537 rows are identities; LAUF median 0.023–0.061%; p10 −0.25 to −0.34%, p90 0.44–0.48%; 34–39 negative per year; sums as in §5 | H-B5-1 ✂ |
| Q2b | p.508 against p.520; NBPL stations | Same | Station fuel sums equal p.520 fuel exactly. Hours are stored as `PT8081H` strings, so naive sums give 0. 18 rows, 516,600 HP, 17 units | Identity, not evidence |
| Q3 | Page 700 revenue/CoS screen | PUDL `ferc6_xbrl`, 2020–2025, 233–253 filers per year | Median ratio 1.000–1.177; 115/230 above 1.05 in both 2024 and 2025 ($22.08B of $33.10B); Keystone 0.84/0.835; Marketlink 0.65/0.61 | H-B5-3 R3b |
| Q4 | Free-boundary coverage of FERC receipts | CER Foothills and Alliance (daily), Keystone (monthly); Form 2 p.520; Form 6 Page 700 | NBPL 0.13–0.23; GTN 0.80–0.84; Alliance 0.87–0.92; Keystone 1.00 (213.6 against 213.2 Mbbl in 2025); Keystone committed share 0.95–0.98 | First-system choice |
| Q5 | Crude earned return on rate base (gas) | PUDL `ferc2_xbrl` p.110 and p.114 | 82–85 filers with rate base > $50M; median 7.5–8.8%; 21–29% above 12%; top in 2025: NGPL 21.5%, Vector 20.7%, Stagecoach 20.0%, Equitrans 19.6%, Alliance 18.8%; NBPL 12.9–16.2%; GTN 8.8–14.3% | H-B5-3 support, R3c |
| Q6 | **Kahn reproduction of the NOPR (PPI-FG − 1.42%)** | PUDL `ferc6_dbf` (2019 as originally filed: rows 90 CoS, 120 barrel-miles), `ferc6_xbrl` (2024 as first filed), BLS WPUFD49207 | **−1.40 pp/yr**; n 199/159 against 196/156; composite 17.11%; PPI 2019→2024 +25.28%; multiplier 1.014222 against 1.014290 | H-B5-3 ✂(i) does **not** fire |
| Q7 | EBB OAC by plain fetch | TC eConnects (NBPL id 3029), Williams 1Line NWP, KM TGP | 0/3 return rows: JS menu, Angular shell, ASP.NET postback grid | H-B5-2 ✂ |
| Q8 | 549B without a key | data.ferc.gov dataset 34 | `API_KEY_MISSING`; CSV only through a JS modal | H-B5-8 ✂ (M0) |

Fermi check (scale), for the twin's calibration value. NBPL's monthly LAUF swing is σ ≈ 0.2 MDth on about 97 MDth of
receipts, about 0.2% a month, in line with E069's 0.59% monthly balance σ. Over the 15 observed months the mean is
about 0.31 MDth/month. Distinguishing a 0.05% persistent bias (≈ 0.05 MDth/month) at 2σ would take
n ≈ (2 × 0.2 ÷ 0.05)² ≈ 64 months of independent months. Meter bias is persistent, not independent, so even that does
not separate bias from loss (E069). That is a second, quantitative reason H-B5-1's public form cannot find anything.

### 7.2 Tests the plan should schedule

| T | Test | When | Cost | Kill threshold |
|---|---|---|---|---|
| T-0 | Re-run Q6 with crosswalked identities (CID ↔ DBF respondent_id) and FERC's Attachment A pipeline list, then reproduce the **final** −0.55% by applying LEPA's ROE adjustment from the published workpaper | M0 weeks 1–4 | ~1 agent-week | NOPR miss > 0.05 pp or final miss > 0.10 pp after one fix cycle → the data spine is wrong; stop M0 feature work |
| T-1 | Register hashed forecasts before 18 Apr 2027 for 2026 Page 700 (CoS, revenue, barrel-miles) for ≥ 50 pipelines, and for Form 2 p.520 fuel and LAUF for ≥ 40 pipelines. Score against a naive persistence × index baseline | Register by M4 (Mar 2027); resolve at M5–M6 | ~1 agent-week + resolution | Skill against persistence ≤ 0 on the CRPS median → drop "scored forecasts" from the wedge claim; keep reproduction |
| T-2 | Blind packet review by at least two reader classes (ex-FERC staff, shipper counsel or consultant, pipeline regulatory staff, midstream investor): "would you cite this in a filing or protest decision?" | M1 end | Owner-dependent (§12) | 0 of 4 reviewers say yes → re-rank H-B5-6 against H-B5-3 |
| T-3 | Classify rate basis from eTariff XML for the pipelines carrying the top 80% of Page 700 revenue, with clause citations, and re-run Q3 within index-rate pipelines only | M1 | ~2 agent-weeks | Classification impossible for > 50% of revenue → H-B5-3 ✂(ii) fires; fall back to H-B5-6 framing |
| T-4 | Gas screen interval: rank-stability of Q5 across 3 rate-base constructions (crude; + working capital and regulatory assets; 501-G-style) | M1 | ~1 agent-week | Top-decile membership changes for > 50% of names → report deciles only, never ranks |
| T-5 | Parse eCollection 3-Q XBRL for p.520 and p.299 monthly data for GTN, Alliance and NBPL, 2022–2026 | M2 | ~1 agent-week | Not parseable → monthly gym calibration uses CER only |
| T-6 | Steady-state station-fuel reproduction for GTN: calibrated heat rate × HP × hours against p.508 fuel per station | M3 | ~3 agent-weeks (+ nodal solver) | < 80% of stations within ±15% → physics layer is capacity-graph only |
| T-7 | Polite forward EBB harvest for GTN, Alliance and Keystone tariff points (headless, cached, throttled; ToU reviewed) | Start M0 **only if the owner approves (§12)** | Low running cost | Blocked or ToU-forbidden → M3 calibrates to CER (80–92% coverage) and Form 2 only |

---

## 8. Design consequences for the plan

### 8.1 The wedge subsystem [DESIGN]

- **Name: `Ratebase`** (regulated-economics assurance). It sits beside, not inside, the FA-bridged `Tariff`
  accounting subsystem (E012, E040). *Reason:* M0–M2 must not depend on FA, which cannot hold FERC accounts or Dth/bbl
  (E037). Ratebase uses a local exact-decimal ledger with FA-compatible IDs and idempotency keys (E009).
- **CLI.** A robot-first CLI, `fpipe ratebase {ingest|reproduce|screen|packet|forecast|resolve}`, with schema output
  (E003). The `fpipe-` prefix is a candidate that has not been checked on crates.io (E070).

### 8.2 Objects, each reused by the gym [DESIGN]

| Object | Content | Gym reuse |
|---|---|---|
| `FilingFact` | value + filing id + CID or OPID + form, page, line or XBRL element + period + **vintage** (originally filed, amended, resubmitted) + publication_time + unit + raw token + source sha256 | Observation records for agents (knowledge state, E005) |
| `CostOfService` | Opinion 154-B (oil) and NGA cost-of-service (gas) components, under named constructions | Regulated revenue requirement of the simulated company |
| `RateBasis` | per tariff and rate schedule: index, cost-based, negotiated, market-based or settlement; eTariff record and clause citation | Which actions the agent may take on rates |
| `RegScreen` | versioned recipe (Kahn, percentage comparison, revenue/CoS, earned return, retention ledger), its inputs, an interval over constructions, and a knowledge state | The regulator and shipper agents' policy |
| `KnownAnswer` | the target (for example, RM26-6 NOPR −1.42 pp), tolerance, order citation | The gym's conformance tests |
| `ChallengePacket` | per pipeline and screen, in one of five states: consistent; explained (stated or reconstructed); issuer discrepancy; undecidable from public data; refused. This is the state set B7 adopted | Episode logs and audit |
| `ForecastRegistration` | hash, registered_at, resolves_at, resolving source, scoring rule | The reality track (H-B5-7) |
| `BoundaryCoverage` | system → share of receipts observed at a free daily key point, by year | The first-system selection rule, and the gym's observability model |

Persisted types shared with the gym: 8 of 8. §3 falsifier (ii) does not fire.

### 8.3 Invariants [DESIGN]

| Invariant | Rule | Reason |
|---|---|---|
| INV-RB-1 | No number without a `FilingFact` chain down to the byte and its vintage. | B7's rule 1 (E007). It is also F4. |
| INV-RB-2 | Screen outputs carry the vocabulary `screen` / `exposure` / `consistent with`. Never `over-earning`, `violation` or `unjust`. | Loss #1 applied to regulatory decisions. Also F2. |
| INV-RB-3 | A forecast is valid only if it is registered on the append-only ledger before the resolving source's statutory date. | H-B5-7. Register-before-resolve (E005). |
| INV-RB-4 | Accounting identities (p.520 receipts − deliveries − LAUF; p.508 Σ = p.520 fuel) are filing-consistency checks only. They are never evidence of measurement quality. | Q2. |
| INV-RB-5 | No packet is exported without a `RateBasis` join for the pipeline. | R3b. Also F3. |
| INV-RB-6 | The gym's regulator agent calls the same `RegScreen` code path as the wedge, with no fork. | Keeps §3 (ii) false. Also F5. |
| INV-RB-7 | A gas earned-return output is an interval over at least 3 constructions. A rank is refused when the interval spans the median. | R3c. Also T-4. |

### 8.4 First real systems [DESIGN]

| Slot | System | Why | Caveat |
|---|---|---|---|
| SYS-GAS-1 | **Gas Transmission Northwest (C000516)** | 80–84% of receipts observed daily at CER Kingsgate since 2006 (Q4). Lean gas suits PR in fs-thermochem (E017). 14 station rows and 528,086 HP in 2025 Form 2. Fuel 16.8–22.6 MDth/yr | 16–20% of receipts enter at US points (EBB). LAUF is negative in 3 of 5 years (ΔE3) |
| SYS-GAS-2 | **Alliance Pipeline L.P. (US, C000118)** | 87–92% coverage at CER "Border" (Q4). Rich gas (40.4 GJ/10³m³, against 37.8 for Foothills) delivers into Aux Sable processing, which is in scope (MOR_CASE). Crude earned return 18.8–22.9% gives regulatory interest | Dense-phase rich gas needs GERG-2008/AGA-8, which is absent (E017, E025). Enter at M4, after that gap closes |
| SYS-GAS-3 | Northern Border (C000626) | Rich Form 2 station data and an active expansion history (E048) | **Demoted.** Free boundary is 13–14% of receipts; ΔE1 capacity conflict |
| SYS-LIQ-1 | **Keystone (South Bow (USA) LP, C001060)** | CER border = Form 6 interstate barrels to ≤ 0.5% (2020–2025); committed share 95–98% from Jan 2023; Page 700 revenue/CoS 0.77–0.89 | Rates are negotiated and committed, so Keystone is a known *negative* for index screens: a useful test case for INV-RB-5 |
| SYS-LIQ-2 | Marketlink (C003649) | South Bow's Cushing–Gulf segment. Revenue/CoS 0.61–0.65 | — |

**Selection rule [DESIGN]:** choose a first system only where BoundaryCoverage ≥ 0.8 for the last three years.
*Reason:* it is the one test that separates systems before any physics is built.

### 8.5 The M0–M6 ladder (about 36 months from Dec 2026)

Each milestone gives its artifact, its acceptance [TARGET], its kill gate with fallback, and the gym objects it adds.

**M0 — Ratebase reproduction and the spine (months 0–3).**
- *Artifact:*
  - the identity spine (CID, OPID, CER company and key point, DBF respondent_id crosswalk) (E057);
  - the units spine (Dth, Mcf, bbl, bbl-mi, 10³m³, GJ), with heat content as a claim rather than a constant (Q1:
    CER's 37.80 is a convention);
  - the PUDL and CER ingest with sha256 provenance;
  - `reproduce kahn`, `reproduce multiplier`;
  - identity censuses (p.520, p.508);
  - the Q3 and Q5 screens in draft, internal only.
- *Acceptance:*
  - KA-RB-01: NOPR −1.42 ± 0.05 pp, with n within ±3 of 196/156.
  - KA-RB-02: multiplier 1.014290 ± 0.0001.
  - KA-RB-03: Keystone CER = Form 6 within 1%.
  - KA-RB-04: the p.520 identity census is published, with every failure as a packet.
  - Byte-identical reruns.
  - Zero uncited numbers.
- *Kill:* T-0 misses after one fix cycle. *Fallback:* stop feature work and fix the spine.

**M1 — Packets, rate basis, the retention ledger and synthetic company v0 (months 3–6).**
- *Artifact:*
  - the `RateBasis` join (T-3);
  - `ChallengePacket`s for the top 50 oil and top 40 gas pipelines by revenue;
  - the gas earned-return interval screen (T-4);
  - the fuel and LAUF retention ledger (H-B5-1's surviving form);
  - the first `ForecastRegistration`s (T-1);
  - synthetic regulated company v0 (one gas and one liquids system at commercial and accounting fidelity) whose
    regulator agent calls `RegScreen` (INV-RB-6);
  - gym contract v0 (E031).
- *Acceptance:*
  - rate basis classified for ≥ 80% of Page 700 revenue;
  - T-2: ≥ 1 of 4 outside reviewers says "would cite";
  - the synthetic generator passes known-answer tests on its own cost of service.
- *Kill:* T-3 fails, or T-2 gives 0 of 4. *Fallback:* re-rank toward H-B5-6 (investor channel).

**M2 — Scored record, the first gym world and the reality track (months 6–12). The 12-month demonstrator.**
- *Artifact:*
  - the July 2027 index-ceiling audit across all oil filers (filed ceilings against the multiplier);
  - the reality track: agents forecast the T-1 series and CER monthly series, scored against persistence;
  - gym world v1, "RegCo": GTN-like and Keystone-like systems with contract, rate, settlement and
    recontracting actions, and regulator and shipper agents;
  - the null-arm baseline (E031).
- *Acceptance:*
  - a published audit;
  - ≥ 1 gym episode in which an over-earning policy is checked by the regulator agent through the same screen;
  - reality-track scores reported whatever they show.
- *Kill:* no reviewer-cited packet *and* no scored registration by month 12. *Fallback:* the program gate (§8.7).
- *Note:* T-1's 2026 Page 700 forecasts resolve in April 2027 (M5). Inside M2 the scored record comes from monthly
  CER series and the 1 July 2027 ceiling filings.

**M3 — The physical layer for SYS-GAS-1 and SYS-LIQ-1 (months 12–18).**
- *Artifact:*
  - a steady nodal twin of GTN calibrated to CER Kingsgate daily, p.508 station fuel and hours, p.518 peak, 3-Q
    monthly (T-5) and harvested OAC (T-7, if approved);
  - Keystone single-product hydraulics calibrated to CER monthly and Form 6;
  - frankensim kernels consumed through lifts and adapters (E014, E023), each with a local fallback.
- *Acceptance:* T-6 (≥ 80% of stations within ±15%); the border capacity series reproduced; typed refusals for
  unidentifiable parameters.
- *Kill:* T-6 fails at ±25%. *Fallback:* the physics stays a capacity graph, labelled ModelledUncalibrated.

**M4 — The commercial and contract layer and the investor channel (months 15–24).**
- *Artifact:*
  - the 549B contract ladder (needs the key, §12);
  - a recontracting and attrition model from quarterly 549B diffs (R6 §3.8);
  - contract NAV;
  - SYS-GAS-2 Alliance, after GERG-2008 is added;
  - the investor channel (H-B5-6): a named-asset outside-in twin with DR's "operator data required" list;
  - gym v2 with capital actions (open seasons, expansions, financing).
- *Acceptance:* the Form 2 p.299 Q4 revenue by rate schedule is reproduced from tariff × contract for SYS-GAS-1 to
  within ±5%; T-1 is registered.
- *Kill:* no key. *Fallback:* EBB index-of-customer postings (R6 §3.8).

**M5 — The first operator-data lane, ops layer, integrity evidence state (months 24–30).**
- *Artifact:*
  - Prover on real meter data (H-B5-1's operator form) and compressor-energy shadow mode (E065 #1–2), *only if* a
    partner exists (§12);
  - otherwise an ops layer calibrated to public proxies;
  - an integrity evidence-state map (H-B5-5), never "safe";
  - T-1 resolution (April 2027 filings) once Form 6 and Form 2 publish.
- *Kill:* no partner. *Fallback:* the ops layer stays ModelledUncalibrated, and the gym's ops scores carry that flag.

**M6 — End-to-end company gym and read-only operating layer (months 30–36).**
- *Artifact:*
  - multi-system campaigns;
  - the LP/MILP plus scripted-baseline kill gate for RL (E031);
  - a read-only decision-support API that agents cite;
  - **no actuation** (PQ-1).
- *Acceptance:* the RL agent beats the LP/MILP and scripted baselines on sealed truth **and** does not lose on the
  reality track.

### 8.6 Dependency firewall [DESIGN]

| Milestone | frankensim | FA | EBB | Operator data | Key-gated |
|---|---|---|---|---|---|
| M0–M2 | none | none (local ledger, FA-compatible IDs) | none (harvest may run, unused) | none | none |
| M3 | lifted kernels behind adapters | none | optional | none | none |
| M4 | + GERG, if added | FA draft book, summaries only (E040) | used | none | 549B key |
| M5–M6 | as converged | certified mode if live | used | optional partner | — |

**Rule:** no milestone's outside-facing deliverable may be blocked by a sibling repo, the EBB or a partner.
*Reason:* mining F9 and F10 (E006).

### 8.7 Program gate (month 12) [DESIGN]

If neither of the following exists by month 12, re-scope before M3 spending:
- (a) a packet that an outside reviewer says they would cite in a dated regulatory or commercial decision;
- (b) a set of registered and resolved forecasts.

### 8.8 IDs to reserve

H-B5-1 to H-B5-8; KA-RB-01 to 06; INV-RB-1 to 7; T-0 to T-7; GATE-RB-KA, GATE-RB-REV, GATE-RB-FC; SYS-GAS-1 to 3 and
SYS-LIQ-1 to 2; F-B5-01 to 14; ΔE-B5-1 to 7.

---

## 9. Pre-mortem: "It is late 2029 and franken_pipelines failed. Why?"

Each failure lists its leading indicator by about month 6 and the countermeasure the plan should bake in now. They
are ordered roughly by likelihood × impact [HYP].

| F | Failure | Leading indicator | Countermeasure |
|---|---|---|---|
| F-B5-01 | **Consultant parity.** Readers saw Ratebase as what FactSet, East Daley or a Brattle workpaper already gives. | M1 reviewers ask for "the data feed", not packets. T-2 gets "nothing new". | Never compete on compilation (W4). Differentiate on certified reproduction (KA-RB), forecasts with a public record, refusals and an agent API. |
| F-B5-02 | **A screen read as an accusation.** A packet naming a pipeline leaked, or was published, as "over-earning". It led to a reputational or legal dispute. | Someone asks for a public ranked list. | INV-RB-2 and INV-RB-7. Private by default. Publication is an owner decision (§12). |
| F-B5-03 | **Rate-basis blindness.** Index screens flagged negotiated-rate lines (Dakota Access, Elk Creek) and credibility collapsed. | Q3-style lists circulate before T-3. | INV-RB-5. Keystone is a regression fixture for "negotiated, not flagged". |
| F-B5-04 | **Vintage drift.** Resubmitted 2019 data (61 pipelines, W1) or XBRL amendments silently replaced the originally filed data, and the known answer drifted. | KA-RB-01 passes one week and fails the next. | INV-RB-1. Vintage in the key. Pin the PUDL release (`pudl.sqlite` ends in 2027, R6 §2). |
| F-B5-05 | **The wedge never became a gym.** The team polished regulatory analytics and the gym contract slipped. | At M2 no gym episode calls `RegScreen`. | INV-RB-6. The M1 acceptance includes synthetic company v0. |
| F-B5-06 | **The EBB door closed.** R26007 produced rate limits or blocks, and history never accumulated. | 403s or CAPTCHA on harvest. NAESB ballots a standard. | Choose CER-observed systems (§8.4), so M3 needs the EBB for ≤ 20% of receipts. Watch for a NAESB data mart. |
| F-B5-07 | **Twin envy.** The hydraulic twin was pulled forward, M0 came to depend on a nodal solver frankensim lacks (E020), and M0 slipped. | Ratebase beads blocked on physics beads. | The §8.6 firewall. |
| F-B5-08 | **Key and identity dependency.** No data.ferc.gov key was ever registered, so 549B and the M4 contract layer failed. | No key by M3. | Owner action (§12). EBB index-of-customers fallback. |
| F-B5-09 | **Licence rider.** The reality-track leaderboard and gym evaluation sat inside E034's "evaluation harness" scope and could not be published. | Requests to publish scores. | Internal-only until the owner decides (§12). |
| F-B5-10 | **Thin track record.** Annual resolution gave one scored cycle by month 12, too few to persuade anyone. | < 100 resolved events at M2. | Add monthly CER series (Q1, Q4), 3-Q items (T-5) and the 1 July ceiling filings. State small-sample limits. |
| F-B5-11 | **False precision in gas returns.** The crude rate base misranked pipelines, and a reader acted on the rank. | T-4 shows rank instability. | INV-RB-7 (intervals; refuse ranks). |
| F-B5-12 | **The data substrate moved.** PUDL changed formats, or FERC changed taxonomy (2026-04-01, R6 §3.4), breaking ingest. | Schema-hash alarm. | Parse eCollection XBRL directly as the fallback. Schema hashes on ingest (R6 §19.2 phase 7). |
| F-B5-13 | **No operator, ever.** M5's operator lane never got data, and the gym's ops layer stayed uncalibrated. | No partner conversation by M18. | Ops scores carry `ModelledUncalibrated`. The gym's headline columns stay commercial and regulatory, where calibration exists. |
| F-B5-14 | **A physical-truth misstatement.** The ΔE1-type capacity conflict was resolved by assumption, and a twin "capacity" number reached a commercial claim. | Capacity cited without a source. | Capacity is a `FilingFact` or refused. Disputed values stay `conflicted` (E005). |

---

## 10. Anomaly register (ΔE): quarantined, not patched into any hypothesis

| ΔE | Observation | Source | Why it is quarantined |
|---|---|---|---|
| ΔE-B5-1 | NBPL's Form 2 receipts for transmission (1,103.8–1,173.9 MDth/yr ≈ 3.0–3.2 MDth/d) and its 2021 single-day peak delivery of 3.12 MDth/d exceed R6's quoted capacity of "2.3–2.5 Bcf/d" [S]. | Q2, p.518 | Could be multi-zone counting, heat content, or an outdated capacity quote. Resolve from EBB design capacity by segment. |
| ΔE-B5-2 | The identity fails for Vector Pipeline 2025 (residual 138.3 MDth, 16.7%) and for storage filers. | Q2 | Possibly a system-axis or XBRL tagging issue. Must not be read as a gas loss. |
| ΔE-B5-3 | About 37% of Form 2 filers report negative annual LAUF each year; GTN does so in 3 of 5 years. | Q2, §8.4 | It contradicts reading LAUF as physical loss. The mechanism is unknown. |
| ΔE-B5-4 | Double E Pipeline: LAUF −0.25% (2022) → 6.77% (2023) → −0.07% (2024), a swing of about 8 MDth. Mississippi Canyon: −0.59% → 2.45% → −0.80%. | Q2 | Single-year spikes, possibly start-up or prior-period adjustments. |
| ΔE-B5-5 | NBPL station #1 (Valley County, MT) reports 38,000 certificated HP and **0 units** in 2025, against 1 unit in earlier years. | Q2b | Retirement or reporting error. |
| ΔE-B5-6 | Alliance US 2021 "received for transmission" = 0 while total receipts = 697.8 MDth. From 2022 the line is populated. | Q4 | Reporting-line convention changed between years. The vintage and line key matter (INV-RB-1). |
| ΔE-B5-7 | BLS PPI-FG 2026 monthly values (278.1 average over 10 months, 287.3 in Oct) run well above the 2025 average of 262.8. | BLS pull | It bears on the July 2027 multiplier, which would be about 1.05 if annual 2026 is about 278 [HYP]. It is unrelated to wedge choice. Verify before any forecast registration. |

---

## 11. Verdict register

| H | Short claim | State | Decisive evidence | Plan implication |
|---|---|---|---|---|
| H-B5-1 | Measurement and LAUF assurance on public gas accounts (the mining analogue) | **refuted** as the wedge | Q2: identity in 512 of 537 rows; ~37% negative LAUF; p.508 = p.520; E069 non-identifiability | Becomes the M1 retention ledger, and the operator-data Prover at M5 |
| H-B5-2 | Hydraulic twin of NBPL calibrated to OAC | **refuted** as the wedge | Q1 and Q4: Monchy is 13–14% of receipts; Q7: 0/3 EBBs; no archive | M3 physical layer on CER-observed systems; NBPL demoted |
| H-B5-3 | Ratebase: reproduce the regulator's computations, screen all filers, packets with forecasts | **survives** (wedge) | Q6: Kahn −1.40 against −1.42; multiplier 1.014222 against 1.014290; W1–W3 dated decisions; 8/8 objects reused | M0–M2 wedge; INV-RB-1 to 7; T-0, T-2, T-3 |
| H-B5-4 | Synthetic-only gym first | **refuted** as the wedge | W6 GasLib; no public resolution of synthetic scores; E034 | Synthetic company v0 at M1, seeded from Ratebase objects |
| H-B5-5 | Integrity belief ledger first | **refuted** as the wedge | E050 (no segment data); loss #1; PHMSA already publishes cohort trends | M5 evidence-state map; never "safe" |
| H-B5-6 | Investor-first diligence twin | **downgraded** | W4 vendors; E063: about 2–3 public deals a year; confidential data rooms | M4 investor channel on Ratebase objects |
| H-B5-7 | Reality-resolved forecasting benchmark (third alternative) | **survives restated** (not the wedge) | No dated decision consumes a leaderboard (W7); ≈ 860 resolution events a year | INV-RB-3; the gym reality track from M2; T-1 |
| H-B5-8 | Tariff-as-code compiler | **downgraded**; feasibility [OPEN] | No M0 known answer (W8, W9); R3b makes rate basis necessary | M1 `RateBasis` join; full rules at M2–M3; T-3 |

---

## 12. Open questions for the owner (only the owner can decide these)

1. **data.ferc.gov API key.** Registration needs an identity. Will the owner register one, which unlocks 549B,
   dataset 26 CIDs and dataset 45, or should the plan route around it through EBB index-of-customer postings?
2. **Publication and naming.** May any Ratebase output that names a real pipeline leave private scope, and to whom
   (reviewers under NDA, the public, FERC dockets)? This covers liability and outreach (F-B5-02).
3. **EBB harvesting posture.** Informational postings are public by regulation (18 CFR 284.12(b)(3)), but NAESB
   R26007 is pending and each site has terms of use. Should agents harvest at all, and at what rate (T-7)?
4. **The licence rider (E034).** Does it permit an internal reality track, a published leaderboard, or neither
   (H-B5-7, F-B5-09)?
5. **The first outside readers for T-2.** Which reader classes will the owner approach: ex-FERC staff, shipper
   counsel, pipeline regulatory staff, investors? Any approach is outreach.
6. **An operator data partner.** Will the plan ever seek one, which would make M5's Prover and compressor-energy lane
   possible, and if so after which milestone?
