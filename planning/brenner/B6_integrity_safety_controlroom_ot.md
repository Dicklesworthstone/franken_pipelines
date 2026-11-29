# B6 — Integrity, safety, control room, emissions, workforce and OT security (PQ-8, with PQ-1)

- **Session** `RS-20261127-franken-pipelines-design` · **Pass** B6 · **Date** 2026-11-27 · Mode `fresh-question`,
  archetype A1 design review, tier T3. Single Claude-family pass acting as proposer, investigator, devil's advocate
  and adjudicator in turn.
- **Inputs read.**
  - `planning/brenner/BRENNER_BRIEF_COMMON.md`.
  - `planning/mor/MOR_CASE.md`: Decision Contract, Evidence Index E001–E075, assumptions, PQ-1–PQ-8. Any later
    "additions" section was ignored.
  - `planning/research/R4` §0 (tail) and §1–§3: Freeboard→Coupon/Setback/Blowdown, Muster→Console/Tailboard.
  - `R3` §3(10), §4(10) and §8.1–§8.4: the Girth, Hoop and Pigtrap proposals and the caution list.
  - `R1` §C.3 and §D (focused on D.5–D.7).
  - `R6` §6–§7: PHMSA and TSA.
  - DR lines 28, 182–188, 313–355 and 386: regulation, emissions and cyber.
  - Mining `planning/brenner/B5` §0–§3, `B6` §0 and `B7`, for format and rigour.
- **Primary sources.**
  - eCFR XML for 49 CFR 192.3, .5, .67, .605, .607, .611, .615, .619, .624, .631, .632, .634–.636, .712, .801, .805,
    .903, .917, .933, .935, .937, .939 and .941, and for 195.134, .444, .446, .452, .501 and .505. These were fetched on
    2026-11-27 by the interrupted earlier run of this pass. The text carries amendments through 91 FR 31980
    (2026-05-29).
  - Federal Register API listings of PHMSA rules and proposed rules from 2023-01-01 to 2026-11-27, plus five document
    records.
  - PHMSA raw files:
    - gas transmission and gathering incidents, 2,010 rows, 2010-01-05 to 2026-04-02;
    - hazardous-liquid accidents, 5,913 rows, to 2026-03-31;
    - the gas transmission annual-report zip for 2010–2025, Parts A–T, plus its F 7100.2-1 rev 8-2023 data-fields PDF.
  - Web checks, all accessed 2026-11-27 (§1).
- **Handling.** Downloads were treated as untrusted data and read only with `python3 -I` scripts kept in a separate
  `scripts/` folder. Scratch work is under
  `/Volumes/SANDISK_SSD/tmp/claude-501/-Users-jemanuel-projects-franken-pipelines/5c9fdd00-2fd9-405c-b900-e7fcdbe94fbf/scratchpad/brenner/B6/`.
  No other B-pass file, `.mor/` raw output or `idea_wizard/` file was read.
- **Nothing outside this output file was modified.**

**Labels.**
- [FACT]: sourced, with E id, CFR section, file or URL.
- [DESIGN]: a choice this pass recommends.
- [HYP]: a testable belief.
- [TARGET]: a number to hit.
- [OPEN]: undecided or unknown.

Web items carry V-P (primary read), V-S (secondary) or UNV. [ILLUS] marks a worked number on assumed inputs. Every
figure here is a public figure, a target or an illustration. None is a franken_pipelines result.

---

## 0. Verdict in brief

- **Survives (H-B6-2) [DESIGN].** Integrity, consequence, control-room, OQ and emissions capabilities belong in
  scope, but only as an **evidence-state ledger with a mechanically capped claim strength**:
  - statutory computations, such as PIR, Barlow and the B31G family, are rendered as *evidence for* a named human;
  - no build emits a determination;
  - federal law itself names the human who decides. 49 CFR 192.712(f) and (g)(18)–(19) require subject-matter-expert
    confirmation and approval by responsible operator management, and 192.933(d)(1)(vi) relies on "the person
    designated by the operator".
- **Refuted (H-B6-1).** Integrity determinations (PFP/PoF/dig lists for real segments) as the wedge.
  - No public ILI, dig, CP or unity data exists (E050).
  - 192.712(b)(1) requires advance notice to PHMSA for any less-conservative remaining-strength method.
  - In 2025 only 3,321 of 21,792 HCA miles (15%), at 43 of 489 operators, used probabilistic risk models (PHMSA
    Part T).
  - What survives from the integrity-wedge idea is the **public per-OPID integrity evidence profile**: PHMSA Parts F,
    Q, R, S and T plus incidents and enforcement. It needs no operator data and has content (§7 Q6–Q9).
- **Refuted (H-B6-3, forced third alternative).** "Exclude integrity physics; model only its economics." The two
  falsifiers below both fired. Its live-mode corollary survives inside H-B6-4: no real-segment engineering numbers
  through M6.
  - **Integrity state, not overpressure, drives failures.** Corrosion and material failures on gas line pipe occurred
    at a median of 0.833 × MOP. Only 0.75% occurred above MOP.
  - **Outcome-only scoring has no power.** At public rupture rates, a 1,400-mile system gives λ ≈ 0.72
    corrosion/material ruptures per 20-year episode. Detecting an agent that halves the rate needs about 65 episodes
    per arm.
- **Survives (H-B6-4).** Models (PoF, crack growth, leak detection, threat interaction) live in the **gym**, where
  sealed truth makes them scoreable. The generator must reproduce public PHMSA marginals. Gym scores stay
  Modelled-uncalibrated and carry no transfer claim.
- **Refuted (H-B6-5).** Controller-facing live advisory, such as LDS triage or fatigue scoring.
  - Under 192.631(c)(2), an agent display in the controller's HMI is a SCADA change requiring point-to-point
    verification.
  - It adds the controller workload that 192.631(e)(5) requires the operator to monitor.
  - 192.631(b)(5) has no role for a non-human directing controllers.
  - Fatigue labels do not exist in public data: 2 fatigue flags in 7,923 incident reports.
- **Downgraded (H-B6-6).** "Decide on the posterior, not on reported depth" survives only as **add-only**. A Gaussian
  population prior turns an 82%-wall call (an immediate condition) into P(>80%) = 0.0007. A mixture prior gives 0.29.
  The prior's tail cannot be validated from public data.
- **Downgraded (H-B6-7).** Methane reconciliation is not a near-term live wedge.
  - On the EPA side: GHGRP RY2023 is the latest public year; the RY2025 deadline is now 2027-03-10; the Subpart W
    suspension to RY2034 is proposed; the WEC is gone; Super Emitter rescission is proposed.
  - Blowdown lives in the gym and the evidence ledger with dated regime rows. EU import MRV is the one live demand
    driver, and its timing is [OPEN].
- **Survives (H-B6-8).** OT security is a set of **architecture invariants**, not a product: no write conduit, one-way
  ingest, ingested text treated as data and never as instructions, an SSI/CEII lane and a mosaic rule for real-system
  consequence maps. The gym adds cyber-event scenarios. The plan makes no TSA compliance claims.
- **Most consequential boundary [DESIGN].** The **regulatory-floor lattice**.
  - Any classification of a real anomaly, segment or alarm is computed only from the operator's procedure inputs.
  - Every model (posterior, expected loss, PoF) may *add* actions and may never remove or declassify one. A
    property test enforces this (KILL-HOOP-1).
- **Second.** **Silence is not completeness.**
  - The PHMSA form asks about incomplete MAOP records only for HCA, MCA and Class 3/4 miles: 54,093 miles, of which
    9,077 (16.8%) were incomplete in 2025.
  - It never asks about the other 244,580 Class 1/2 miles. Those must render `not_observable`, never "0 incomplete".
- **Third.** **Every threshold is dated policy data.**
  - The repair-criteria NPRM of 2026-07-08 is pending, so every repair classification carries `regime_pending`.
  - The class-location IM alternative has been final since 2026-03-16.
  - The gas LDAR NPRM of 2023 was never finalised.
- **Leak detection is gym-only for scoring [FACT→DESIGN].**
  - In 69% of liquid line-pipe reports the accident time equals the identification time, so public onset is
    unobservable.
  - The public anchors are CPM detection rates by size in hazardous-liquid accidents with functional CPM: 1% under
    5 bbl, 10% at 5–50, 33% at 50–500 and 59% at 500–5,000 and above 5,000.
- **Public PIRs fail parity half the time [FACT].** Only 500 of 921 gas incident rows (54%) report a PIR within 5% of
  0.69·√(p·d²). Consequence outputs need five-state parity, and HCA/MCA designation is NULL-never-inferred.
- **Workforce [FACT→DESIGN].** OQ covered-task gating is a compliance floor, not a risk model. In 384 of 426 (90%)
  liquid incorrect-operation accidents on covered tasks the individuals were qualified. Console and Tailboard are
  obligation calendars and hard feasibility checks, never predictive scores.

---

## 1. Web and source checks that sharpen or contradict MOR_CASE

| # | Finding | Label | Effect on the case |
|---|---|---|---|
| W1 | 192.712 requires every PFP analysis to: (b) use B31G, RSTRENG or an "equally conservative" method, and notify PHMSA in advance under 192.18 before using a less conservative one; (e)(1) "explicitly analyze and account for uncertainties" (tool tolerance, POD, POI, sizing); (e)(2) use TVC records, or else conservative defaults (CVN 13/4 ft-lb, or 5/1 with crack history; Grade A 30 ksi *or* the SMYS behind current MAOP); (f) be "reviewed and confirmed by a subject matter expert"; (g)(18)–(19) be confirmed by qualified SMEs and approved by "responsible operator management". [eCFR 192.712](https://www.ecfr.gov/current/title-49/section-192.712) | FACT V-P | Sharpens E064 and E074. The hard-false flags `integrity_signoff` and `maop_of_record_claim` have a primary legal basis, not only mining precedent. A new PFP model used live is a PHMSA notification event, not a feature flag. |
| W2 | 192.933(d) sets the repair thresholds. Immediate: PFP ≤ 1.1×MAOP; metal loss > 80% wall; crack depth plus metal loss > 50% wall or beyond the tool's maximum depth; seam conditions below 1.25×MAOP; or "the judgment of the person designated by the operator". One-year: PFP < 1.39×MAOP (Class 2) or < 1.50×MAOP (Class 3/4). Class 1 above 1.1×MAOP follows the B31.8S Fig. 7.2.1-1 schedule. [eCFR 192.933](https://www.ecfr.gov/current/title-49/section-192.933) | FACT V-P | The class of an anomaly depends on MAOP, class location and seam type. None of those is public (E050). |
| W3 | The **Repair Criteria NPRM** (FR 2026-13805, 2026-07-08; comments closed 2026-09-08) proposes to modernise the anomaly-response criteria for gas and liquids. It is not final. [FR](https://www.federalregister.gov/documents/2026/07/08/2026-13805/pipeline-safety-repair-criteria-for-hazardous-liquid-and-gas-transmission-pipelines) | FACT V-P | The thresholds in W2 are mid-change. Regime rows need a `pending` state (INV-SAFE-05). |
| W4 | The **Class Location Change** final rule (FR 2026-00566, 2026-01-14, effective 2026-03-16) adopts the IM-based alternative long granted by special permit. 192.611(a)(4) sets initial obligations due by 2028-03-16. A petition response (2026-04-01) and a correction (2026-05-29) followed. The HCA definition gained clause (1)(v) for eligible Class 3 segments. [FR](https://www.federalregister.gov/documents/2026/01/14/2026-00566/pipeline-safety-class-location-change-requirements) | FACT V-P | A new requirement-traceability use case for Setback (§8). Class-location logic must be version-aware. |
| W5 | **Gas Pipeline Leak Detection and Repair**: NPRM 2023-09918 (2023-05-18) and a 2023-06-30 notice. No final rule appears in the Federal Register listing through 2026-11-27. | FACT V-P (checked null) | No federal gas leak-detection performance standard exists. E064 holds. Gas LDS claims cannot be scored against a rule. |
| W6 | Other 2025–2026 PHMSA NPRMs. FR 2026-08067: remove the material-property verification step during MAOP reconfirmation. FR 2026-08076: RMV operational timeframe. FR 2026-08079: a new property-damage definition for reportable incidents. FR 2026-08068: remote rectifier monitoring. FR 2026-08080: remote sensing for ROW patrols. The 2026-04-24 final rules clarified incident and accident reporting. | FACT V-P | The property-damage change will **break continuity of the incident series** used for calibration. Every base rate must be vintage-stamped. |
| W7 | 192.631 control room management. (b)(5) the operator defines "roles, responsibilities and qualifications of others with the authority to direct or supersede" a controller. (c)(2) point-to-point verification when "changes that affect pipeline safety are made to … SCADA displays". (e)(2) a monthly review of off-scan, inhibited or forced points. (e)(3) set-points verified annually (≤ 15 months). (e)(5) controller workload monitored. (f) change management. (h)(2) "computerized simulator or … tabletop" AOC training. 195.446 is parallel. [eCFR 192.631](https://www.ecfr.gov/current/title-49/section-192.631) | FACT V-P | Sharpens E010. A controller-facing agent output is a regulated SCADA change, and the agent fits no defined role. The gym can serve AOC-recognition training only as a tabletop-class aid ([OPEN], §12). |
| W8 | 195.444(b)–(c) and 195.134: liquid lines must have "an effective system for detecting leaks". The operator must evaluate its capability on length, size, product, swiftness of detection and response location. CPM must follow API RP 1130. | FACT V-P | No numeric performance standard exists. LDS claims are operator self-evaluations, so the gym's scored environment is the only place a number means something. |
| W9 | 192.917(c)(2)–(3) requires analysing the likelihood "due to each individual threat and each unique combination of threats that interact", and to "account for, and compensate for, uncertainties". Methods must be validated against incident, leak and failure history. | FACT V-P | Threat interaction is mandated, not optional. The validation requirement maps onto registered, scored forecasts. |
| W10 | 192.903: PIR r = 0.69·√(p·d²), with p = MAOP in psig and d in inches. HCA clause (1)(iii) applies in Class 1/2 when PIR > 660 ft and there are ≥ 20 buildings; (1)(iv) applies to identified sites. The MCA is defined in 192.3. | FACT V-P | PIR is a Derived statutory number on a non-public input (MAOP). |
| W11 | 192.624 MAOP reconfirmation must cover 50% of mileage by 2028-07-03 and 100% by 2035-07-02. Under 192.607, expanded sampling needs ≥ 95% confidence. | FACT V-P | Fixed obligation clocks: OB-MAOP-RECONF. |
| W12 | 192.636(b): close RMVs "as soon as practicable but within 30 minutes of rupture identification". Under 192.635, a notification of potential rupture includes controller observation. | FACT V-P | A hard clock for gym rupture scenarios (OB-RMV30). |
| W13 | EPA. OOOOb/c deadlines were extended by an interim final rule (July 2025) and a final rule (November/December 2025). A narrow final followed in April 2026. A broader proposal in October/November 2026 includes rescinding the Super Emitter Program and is still only a proposal. GHGRP: the RY2025 deadline moved to 2026-10-30 and then to 2027-03-10 (IFR, October 2026). The Subpart W suspension to RY2034 is proposed (September 2025), not final. DR L339: the WEC was disapproved on 2025-03-14 and removed from the CFR. Sources: [H&K Nov 2026](https://www.hklaw.com/en/insights/publications/2026/11/epa-proposes-significant-revisions-to-oil-and-natural-gas); [FR 2025-21788](https://www.govinfo.gov/content/pkg/FR-2025-12-03/html/2025-21788.htm); [EPA GHGRP notices](https://www.epa.gov/ghgreporting/rulemaking-notices-ghg-reporting); [FR 2026-03995](https://www.govinfo.gov/content/pkg/FR-2026-02-27/pdf/2026-03995.pdf) | FACT V-S | Updates E059: RY2024 and RY2025 will be late or never published. The emissions regime is a stack of dated proposal rows. |
| W14 | TSA. Security Directive Pipeline-2021-02F took effect 2025-05-03 and superseded 02E ([Dragos summary](https://dragos.brightspotcdn.com/50/f3/be642e4149b087e54182ef6cf7ad/tsa-security-directive-pipeline-2021-02f-infographic-09-25.pdf)). No 2026 version (02G) was found. The surface cyber risk-management NPRM (2024-11-07) was still a proposal in a June 2026 CRS report ([CRS R49009](https://www.everycrsreport.com/reports/R49009.html)). | FACT V-S; the 2026 version is UNV | Sharpens E052 and E064. The directive's text is SSI, so the plan cannot encode its controls. OT invariants must stand on their own (IEC 62443, NIST 800-82). |
| W15 | NTSB PAR-12/01 (Marshall, MI, 2010-07-25). The rupture went undetected for more than 17 hours. Control-centre staff read the alarms as column separation and restarted twice. Recommendations target leak-detection coverage during transients, including shutdown, start-up and column separation ([NTSB PDF](https://data.ntsb.gov/investigations/AccidentReports/Reports/PAR1201.pdf); [ICN summary](https://insideclimatenews.org/news/30052012/enbridge-restarted-ruptured-oil-pipeline-twice-during-2010-michigan-oil-spill/)). The earlier run's download of the NTSB PDF was an HTML block page. | FACT V-S | Supports a three-valued alarm design in which a transient is `Indeterminate` and escalates. |
| W16 | The EU Methane Regulation 2024/1787 imposes MRV-equivalence obligations on importers, with OGMP 2.0 named as one route. The Commission issued guidance on 2026-07-20 and proposed a one-year delay in September 2026; adoption is unconfirmed ([HSF Kramer](https://www.hsfkramer.com/insights/2026-08/eu-methan-regulation-eu-commission-clarifies-compliance-options-and-recommends-three-year-penalty-grace-period); [S&P](https://www.spglobal.com/energy/en/news-research/latest-news/natural-gas/092926-ec-proposes-one-year-delay-to-methane-law-import-obligations)). | FACT V-S; timing UNV | The only live methane demand driver independent of EPA. [OPEN] |
| W17 | DR L355 says NIST SP 800-82 Rev. 3 is current and that a Rev. 4 draft opened for comment in September 2026. | UNV (DR only) | Cite Rev. 3 as the pin until Rev. 4 is verified. |

**Checked nulls.**
- No public ILI, dig or unity dataset was found. This is consistent with E050.
- No PHMSA field records leak onset separately from identification (Q13).
- No final gas LDAR rule exists.
- No final TSA surface-cyber rule exists.
- No 2026 TSA pipeline SD version was found.
- The NTSB PDF could not be retrieved by script.
- R4 §2.10 and R3 §3(10) give conflicting proposed names for one context: "Coupon" (R4) versus "Girth"/"Hoop"
  (R3). §8 resolves this.

---

## 2. Decision frame

- **Goal.** Fix the scope, mode and maximum claim strength of every safety-adjacent capability before beads are cut.
  The authority and epistemic model is the most expensive thing to reverse (MOR_CASE, Changeability).
- **Constraints.**
  - No operator data (E050).
  - No actuation of real assets (E004), and the owner's liability posture is unstated.
  - frankensim has Paris/Walker crack growth, rainflow and plasticity (E021). It lacks B31G, RSTRENG, API 579,
    corrosion, CP, SCC and soil springs (E021, E025 D22–D28), and has no API 5L, CVN or K_IC cards (E018).
  - CEII and SSI restrictions apply (E052, W14).
  - The regulatory text is moving (W3–W6, W13).
- **Asymmetric failure costs.**
  1. **Worst.** A franken_pipelines number reaches an MAOP, repair, return-to-service, HCA designation, leak/no-leak or
     compliance decision with false certainty. A false "no leak" or "not immediate" is the most dangerous single
     output. The illustrative expected-loss ratio is c_dig/c_fail ≈ $150k/$50M, so P* ≈ 0.003 (R4 §2.10, [ILLUS]).
  2. A gym that rewards deferring integrity spend (the "deferral trap", R4 §2.10) or exploiting the defect
     generator.
  3. Shipping nothing usable in this area until site data arrives.
  4. Building physics that cannot be validated: B31G cards are cheap, but SCC, CP and RTTM are L-sized gaps (E025).
- **Available observables now.**
  - eCFR primary text.
  - PHMSA incident, accident, annual, enforcement and NPMS county files (E054, R6 §6).
  - The Federal Register.
  - NTSB summaries.
  - AER and CER pipe-attribute priors (E055, E056).
  - USGS and FEMA hazard layers (R6 §11).
  - Synthetic truth, which the gym generates.

---

## 3. Question of record and falsifier

**Question of record.** Take twelve capability families:

1. records and the integrity belief ledger;
2. remaining strength;
3. crack, SCC and fatigue;
4. PoF and threat interaction;
5. geohazards;
6. consequence (PIR, HCA, MCA, class);
7. leak detection;
8. rupture response and RMVs;
9. control-room management;
10. OQ and field critical controls;
11. methane;
12. OT security.

For each family, what is the **maximum claim strength** franken_pipelines may emit through M6 in each of three
modes?

- **Gym**: synthetic assets, sealed truth.
- **Public lane**: real systems, public data only.
- **Site advisory**: a real system, operator data, read-only.

And which **mechanically enforced** boundaries guarantee that no emitted output reaches an MAOP, integrity, safety or
regulatory decision with more certainty than its weakest input?

**Falsifier of the framing.** The framing is wrong if any of these holds:

- **F1.** For some capability, public data alone validates a *real-segment determination*. The ceilings would then be
  over-cautious.
- **F2.** Deleting the whole area leaves the plan's value and gym signal unchanged. The question would then be
  exclusion, not strength. H-B6-3 tests this.
- **F3.** A regulation or standard makes a software output itself the determination of record, making "evidence for
  a named human" incoherent.

None fired:

- F1 fails on E050, the absence of unity data, the 54% PIR parity rate (Q4) and the unasked Class 1/2 miles (Q6).
- F2 fails on Q2 and Q12.
- F3 fails on W1, W2 and W7, which all name human determiners.

---

## 4. Hypothesis slate

**H-B6-1: Integrity determinations are the wedge.**
- **Claim.** Lead with calibrated PFP, PoF, remaining-life, dig-list and MAOP-reconfirmation outputs for real
  segments. Evidence quality matters most here, and the 2028/2035 reconfirmation clocks (W11) create demand.
- **Mechanism.** A Girth posterior combined with B31G/RSTRENG/FAD cards gives better dig selection than threshold
  practice.
- **✂ Falsifier.**
  - No real segment's outputs can be validated without operator ILI/dig unity pairs; or
  - live use of the model is itself a PHMSA notification event; or
  - the decision-maker by law is a human SME, so the output cannot be the deliverable.
- **⌂ Expected if true.**
  - Public unity or dig data exists for at least one system.
  - Operators already run probabilistic models widely and want a better one.
- **Category** wedge/scope. **Origin** owner prompt ("integrity should be the wedge"), E012.

**H-B6-2: An evidence-state ledger with capped claim strength.**
- **Claim.** Build Girth (belief ledger), Hoop (safety analytics and TARPs), Console, Tailboard, Setback and Blowdown
  as evidence-state systems.
  - Statutory formulas are Derived "evidence for" a named role.
  - Regulatory classifications are computed only from the operator's procedure inputs and act as floors.
  - Alarms are three-valued.
  - Hard-false flags are compiled into every build.
- **Mechanism.** Mining's Freeboard doctrine of workflow over sensing (E004, E074, R4 §2) transplants. Pipeline law
  names the human determiners (W1, W2, W7).
- **✂ Falsifier.**
  - A simpler design, such as a static checklist, reaches the same decision on the same evidence; or
  - the ledger has no content without operator data; or
  - a rule requires the software output to be the determination.
- **⌂ Expected if true.**
  - Public PHMSA parts give per-OPID evidence profiles that a checklist cannot compute.
  - Regulatory text names human SMEs.
- **Category** architecture. **Origin** transplant (E004, E074, R4 §2.10, R3 §3–§4).

**H-B6-3 (third alternative): Exclude integrity and safety engineering; model only its economics and evidence
state.**
- **Claim.** No B31G, PIR, LDS or crack models anywhere, including the gym. Integrity enters as an exogenous
  stochastic outage and capex process at PHMSA base rates, plus an evidence-state display.
- **Mechanism.** The worst loss is avoided structurally, and the L-sized physics gaps are avoided (E025).
- **✂ Falsifier.**
  - Failures depend on segment integrity state that an exogenous rate cannot represent, and integrity actions couple
    to throughput (pressure restriction under 192.933(a)); or
  - outcome-only scoring at real base rates cannot rank gym agents, so the gym rewards deferral.
- **⌂ Expected if true.** Failures cluster at overpressure, which a rate model captures, and rupture counts per
  episode are high enough to score on.
- **Category** scope. **Origin** `third_alternative`, not a blend: it removes the physics that H-B6-1, H-B6-2 and
  H-B6-4 all keep.

**H-B6-4: Safety models live in the gym; live modes carry no real-segment engineering numbers through M6.**
- **Claim.** PoF, crack growth, LDS and threat-interaction models run only on synthetic assets, against sealed defect
  populations, synthetic incidents and leak onsets. Real systems get evidence state and statutory check-calcs only.
- **Mechanism.** Sealed truth makes the model scoreable (E013, E031). Real truth is unobservable in public data
  (E050, Q13).
- **✂ Falsifier.**
  - The generator cannot reproduce public PHMSA marginals; or
  - agent rankings reverse across plausible generator families, so scores measure the generator rather than skill.
- **⌂ Expected if true.**
  - Public marginals exist to anchor the generator: Part F repair counts, CPM detection by size, accident/MOP
    ratios.
  - Onset and true depth are unobservable in public data.
- **Category** mode/sequencing. **Origin** R3 §8.1(15), E031.

**H-B6-5: Agents advise the control room live.**
- **Claim.** In live mode, agents triage CPM/RTTM alarms and score controller fatigue for the console. This meets the
  owner's autonomy value (E001).
- **Mechanism.** Marshall shows that humans rationalise alarms (W15), and an agent second opinion catches it.
- **✂ Falsifier.**
  - The CRM rule makes any controller-facing output a regulated SCADA change with no defined role for the agent; or
  - public data cannot validate detection or fatigue claims.
- **⌂ Expected if true.**
  - 192.631 is silent on decision-support displays.
  - Public data carries onset times and fatigue labels.
- **Category** scope/mode. **Origin** owner value.

**H-B6-6: Integrity decisions use the posterior, not reported depth against a threshold.**
- **Claim.** The posterior decides, as in R3 GB-11-P: "decisions should use the posterior, not reported depth vs
  threshold".
- **Mechanism.** Shrinkage corrects regression to the mean in tool calls.
- **✂ Falsifier.** For a plausible prior, the posterior declassifies a regulatory immediate condition, and the
  classification flips with the choice of an unvalidatable prior.
- **⌂ Expected if true.** Posterior classes are stable across priors and never below the reported class.
- **Category** method. **Origin** R3 §3(10).

**H-B6-7: Methane reconciliation (Blowdown) is a near-term live product.**
- **Claim.** Reconcile the Subpart W bottom-up inventory against measured data for real transmission systems.
  Shifting EPA rules create demand for an independent ledger.
- **Mechanism.** It is Touchstone applied to methane (R4 §2.10(c)).
- **✂ Falsifier.**
  - Facility-level public inventory stops at RY2023; or
  - the compliance pull is being withdrawn; or
  - measured data for transmission stations is too sparse to reconcile any real system.
- **⌂ Expected if true.**
  - Current public inventory exists.
  - EPA obligations are tightening.
- **Category** scope/wedge. **Origin** R4 §2.10(c), DR line 28.

**H-B6-8: OT security is a set of architecture invariants plus gym scenarios, not a product.**
- **Claim.** The invariants are:
  - no write conduit to OT Levels 0–2;
  - read-only, one-way ingest;
  - an injection guard on ingested text;
  - SSI/CEII lanes;
  - a mosaic restriction on real-system consequence products.

  The gym adds cyber-event outage scenarios. The plan makes no TSA or IEC 62443 compliance claims.
- **Mechanism.** TSA text is SSI (W14), so the plan cannot verify controls against it. A read-only analytics layer
  must not enlarge the attack surface (DR L355).
- **✂ Falsifier.**
  - Live value requires a write path; or
  - operators cannot provide one-way data paths; or
  - real-system consequence analysis is already public at equal resolution, which would make the mosaic rule moot.
- **⌂ Expected if true.**
  - Geometry is restricted precisely for security (NPMS PIMMA, E046).
  - DR's target architecture keeps cloud analytics non-authoritative.
- **Category** architecture. **Origin** E052, E064, mining H1-a kill (mining B6 §0).

---

## 5. Evidence and refutation (refuter first)

### H-B6-1: Integrity determinations as the wedge

**Refuters.**
- **R1. No validation substrate.** ILI, CP and dig results are absent from public data (E050). The PHMSA annual report
  gives counts, not feature data: 21,569 anomalies excavated and 12,048 repaired in 2025 (Q9). With no unity pairs,
  tool bias and growth cannot be calibrated, so any real-segment PoF is Modelled-uncalibrated by construction (E022:
  no laundering).
- **R2. The output cannot be the deliverable.** 192.712(f) and (g)(18)–(19) make SME confirmation and management
  approval the act of record (W1). A PFP method less conservative than B31G or RSTRENG needs advance PHMSA
  notification (W1).
- **R3. Thin market for probabilistic outputs.**
  - Probabilistic models covered 3,321 of 21,792 HCA miles in 2025, i.e. 15.2%, at 43 of 489 operators.
  - Relative-risk models covered 10,410 (47.8%) and quantitative models 7,274 (33.4%) (Q8).
  - The share tripled from 5.6% in 2022, so demand is rising. But a determination engine would be selling a new
    method to most operators *and* need their data on day one.
- **R4. Point outputs flip class under realistic uncertainty (Q10).** Take an anomaly reported at 50% depth and 6 in
  long on 30 in × 0.375 in X52 pipe at 936 psig MAOP.
  - Modified B31G gives an FPR of 1.26, so it is not immediate.
  - Under tool tolerance (σ = 7.8% wall), P(Pf ≤ 1.1·MAOP) = 3.8% now and 25% after 7 years of median 1%-wall/yr
    growth [ILLUS].
  - With undocumented grade, the 192.712(e)(2)(ii)(A) Grade A default gives FPR 0.82, below MAOP.
  - The record's evidence state is therefore a first-order input, not metadata.
- **R5. E006 lesson.** A wedge must show value without operator data. H-B6-1 cannot.

**Support.**
- Integrity dominates catastrophic failures. Corrosion and material failures cause 126 of 192 onshore transmission
  line-pipe ruptures from 2010 to 2026-04, i.e. 66% (Q12).
- Reconfirmation and class-location clocks are fixed (W4, W11).
- 16.8% of the asked mileage has incomplete MAOP records (Q6). The *records* problem is real and large.

**Verdict: refuted (†)** as the wedge for determinations. R1, R2 and R5 fire the falsifier. The record-gap evidence
moves to H-B6-2 as the public per-OPID evidence profile.

### H-B6-2: Evidence-state ledger with capped claims

**Refuters.**
- **"A checklist reaches the same decision".** The decision tested is "which acquisition target or OPID carries
  integrity-evidence debt". A checklist cannot compute, from public bytes:
  - per-OPID incomplete-record miles by class and consequence area (Part Q);
  - miles with no pressure test or a test below 1.1×MAOP that are also not ILI-able (Part R; 25,827 miles
    nationally, 8.6%);
  - the risk-model type (Part T);
  - repair intensity per tool-mile (Part F);
  - joins to incidents and enforcement (R6 §6.4).

  This is what DR asks of diligence: "Integrity | ILI, digs, CP, incidents, deferred maintenance | Quantified backlog"
  (DR L282). The falsifier does not fire.
- **Ceremony risk.** A matrix of states that changes no decision is mining's "yet another dashboard" (mining B5
  pre-mortem). This is a live risk and is carried into §9 P1. It does not refute H-B6-2.
- **Is "evidence for" legally coherent?** Yes. 192.933(d)(1)(vi), 192.712(f) and 192.631(b)(5) all route the act to a
  designated human (W1, W2, W7).

**Support.**
- Mining's Freeboard H6.3a refutation ("never safe/stable/conformant") and its three-valued TARP survive for pipelines
  word for word (R4 §2.7, §2.10).
- Regulatory churn (W3–W6) makes dated policy rows mandatory, not optional.
- PIR parity failures (Q4) show that even statutory numbers in regulator data need a five-state treatment, the B7
  identity ledger from E007.

**Amendments forced by this pass.** These are all [DESIGN], §8:
- the add-only floor, from H-B6-6;
- `not_observable` for unasked fields, from Q6;
- `regime_pending`, from W3;
- the no-controller-facing rule, from H-B6-5.

**Verdict: survives, amended.**

### H-B6-3 (third alternative): Exclude the physics, model only economics and evidence

**Refuters.** Tested against its own ✂; no relaxation.
- **State, not overpressure (Q2).** Take the 401 gas onshore line-pipe incidents caused by corrosion or material
  failure. Accident pressure / MOP has p10 0.556, p50 0.833, p90 0.971 and maximum 1.134. Only 0.75% occurred above
  MOP, and 66% at or below 0.9×MOP. Failures happen at normal pressure once the pipe's strength has fallen below it.
  An exogenous rate cannot represent the effect of a dig, re-inspection or pressure restriction on that state.
- **Coupling to revenue.** 192.933(a) requires a pressure reduction or shutdown for immediate conditions. A
  restriction cuts capacity, and the gym's commercial layer must see it (E061, E062).
- **No scoring power without state (Q12).** Transmission ruptures from corrosion or material failure run at 126 per
  16.25 yr over about 300,016 miles, i.e. 2.6×10⁻⁵ per mile-year.
  - A 1,400-mile system has λ ≈ 0.036 per year, about 0.72 per 20-year episode.
  - Distinguishing an agent that halves the rate needs N = (2.8·√(λ₁+λ₂)/(λ₁−λ₂))² ≈ 65 episodes per arm, which is
    1,300 system-years.
  - Without per-feature sealed truth, integrity skill is unscoreable and deferral is free: Loss 2 (R4 §2.10, the
    deferral trap).

**Support.** It removes the worst-loss path. It saves the L-sized physics gaps (E025 D22–D27). It matches DR's
ranking, where predictive maintenance is only third (E065).

**Verdict: refuted (†)** as stated. Both ✂ conditions fired. Its true residue is "no engineering numbers about real
segments in live mode through M6". That residue is not exclusion; it is absorbed into H-B6-4.

### H-B6-4: Models in the gym, evidence in live modes

**Refuters.**
- **Generator anchoring.** Public data does constrain a defect generator:
  - Part F 2025: 87,397 ILI tool-miles; 0.247 excavations, 0.138 repairs and 0.0031 immediate conditions
    (HCA + 192.710) per tool-mile;
  - Part R: test-pressure ranges and ILI-ability shares;
  - incident cause mix and accident/MOP ratios (Q2);
  - CPM detection by release size (Q1).

  Growth rates, POD/POI curves and tool bias are not public. They must be `Assumed` or `Transferred` and varied
  across generator families. The falsifier is live and becomes GATE-HOOP-GEN-02 (generator-family robustness),
  untested here.
- **Transfer claim.** Sim-to-real for this domain has no precedent (MOR_CASE, negative evidence). H-B6-4 makes no
  transfer claim, so this does not fire.

**Support.**
- Leak onset is unobservable in public data: in 1,247 of 1,817 liquid line-pipe rows (68.6%) LOCAL_DATETIME equals
  INCIDENT_IDENTIFIED_DATETIME (Q13). Only a sealed world can score detection time.
- True depth is unobservable without digs (E050).
- R3 §8.1(15): "the Testpit synthetic-truth pattern is the gym itself".

**Verdict: survives.** GATE-HOOP-GEN-02 is its live falsifier.

### H-B6-5: Live control-room advisory

**Refuters.**
- **The CRM rule (W7).**
  - Adding agent output to controller displays is a SCADA display change, triggering 192.631(c)(2) point-to-point
    verification and (f) change management.
  - It adds "content and volume of general activity directed to … each controller", which 192.631(e)(5) requires
    the operator to monitor.
  - An agent that "directs or supersedes" fits no role in 192.631(b)(5), which requires defined qualifications.
- **No validation data.**
  - Onset times are unobservable (Q13).
  - Fatigue is flagged as a contributing factor in 2 of 5,913 liquid reports and 0 of 2,010 gas reports (Q3).
    Controller incorrect action is flagged in 78 and 22. A fatigue-risk score would have no labels.
- **Base rates.** CPM with functional systems detects 1% of accidents under 5 bbl and 59% at or above 5,000 bbl (Q1).
  A second-opinion triage tool would face a mostly-silent ground truth and a very high false-alarm share. Its value
  is unmeasurable outside a sealed world.

**Support.** Marshall is real (W15). One gas narrative reads "three pressure indicators dropped from 656 psi to 5 psi
with no response from controller … until the call was received from the emergency responders" (GT
INVEST_OTHER_IND_DETAILS). The need is genuine.

**Verdict: refuted (†)** for live mode through M6. Its content survives in two places:
1. the gym, as a controller/AOC environment with sealed onset;
2. retrospective, non-controller-facing CRM evidence: the alarm-management obligations under 192.631(e)(1)–(6) as
   OB-REVIEW items for the CRM programme owner.

### H-B6-6: Decide on the posterior

**Refuters (Q11).** True depth is N(25, 10²)% wall, sizing σ_e = 7.8% wall, and the reported depth is 82% (immediate,
over 80% wall).
- The Gaussian posterior has mean 60.4% and P(true > 80%) = 0.0007.
- A mixture prior of 95% N(20, 8²) plus 5% N(55, 15²) gives a mean of 76.2% and P = 0.29.
- Reported plus one-sided 90% tolerance gives 92%.
- The prior's tail, which no public data can validate (E050), therefore decides whether a federal immediate condition
  exists. 192.712(e)(1) requires the operator to account for tool uncertainty "unless the defect dimensions have been
  verified using in situ direct measurements". Shrinkage below the reported value is the opposite of that
  conservative intent.

**Support.** The expected-loss rule *adds* actions the floor would not require. A reported 50% anomaly has
P(Pf < MAOP) = 0.0033 > P* ≈ 0.003, so it is dug, while its point FPR of 1.26 triggers nothing (Q10, [ILLUS]).

**Verdict: downgraded.** It survives only restated as add-only: posteriors and expected-loss rules may add digs,
re-runs and restrictions, and never remove, defer or declassify a floor-classified condition.

### H-B6-7: Methane reconciliation as a near-term live product

**Refuters.**
- GHGRP RY2023 is the latest public facility year (E059). The RY2025 deadline is now 2027-03-10.
- The Subpart W suspension to RY2034 is proposed. The WEC has been removed. Super Emitter rescission is proposed
  (W13).
- The compliance pull from EPA is being withdrawn, not tightened.
- Reconciling against measured data needs component surveys for attribution (R4 §2.10(c), identifiability refusals).
- Public measured data for transmission compressor stations is not in R6's catalogue at facility resolution [OPEN].

**Support.**
- EU import MRV equivalence is a demand driver independent of EPA, but its timing is unsettled (W16).
- DR ranks emissions reconciliation among the near-term AI opportunities (DR L28).
- Synthetic leak populations with LDAR survey policies make a clean gym task with sealed truth.

**Verdict: downgraded.** Blowdown is a gym environment plus an evidence ledger with dated regime rows. A live product
waits on the EU obligation [OPEN].

### H-B6-8: OT security as invariants

**Refuters.**
- Does live value need a write path? No. Every surviving live capability is read-only (H-B6-2, H-B6-4).
- Is real-system consequence analysis already public at equal resolution? No. NPMS geometry is restricted (PIMMA,
  CUI), the viewer is limited to 1:24,000 and one county at a time (E046), and CEII covers alignment sheets (E052).
- Can operators provide one-way paths? The plan cannot verify this [OPEN; a site-gate item].

**Support.**
- DR's target architecture isolates control zones behind an industrial DMZ and does not make cloud analytics
  authoritative over ESD, SIS or protective logic (DR L357).
- Mining killed real-time OT control outright (mining B6 H1-a).
- Agents ingesting work orders, EBB notices and narratives create a prompt-injection channel. "Rows are data, never
  instructions" must be an invariant.

**Verdict: survives.**

---

## 6. Cross-examination of the leading pairs

**Pair A: H-B6-2 (evidence ledger) against H-B6-1 (determinations).**
- **Discriminating prediction.** H-B6-1 predicts that at least one real segment's PFP/PoF output can be validated from
  public bytes. H-B6-2 predicts that none can, but that public bytes still yield decision-relevant evidence profiles
  per OPID.
- **Result.**
  - No feature-level public data exists (E050).
  - Statutory consequence numbers in regulator data agree with their own formula in only 54% of rows at 5% (Q4).
  - Record completeness is unasked for 244,580 Class 1/2 miles (Q6).
  - Yet Parts F, Q, R and T give per-OPID, per-state profiles at once (Q6–Q9).
- **H-B6-2 wins.** H-B6-1's surviving kernel (the records problem) becomes a public-lane deliverable of H-B6-2,
  `PublicIntegrityEvidenceProfile`. Its determination kernel is refuted.

**Pair B: H-B6-4 (gym-first models) against H-B6-3 (exclusion).**
- **Discriminating prediction.** H-B6-3 predicts that an exogenous-rate integrity process gives gym scores that rank
  agents on integrity management. H-B6-4 predicts that ranking needs dense per-feature sealed truth.
- **Result.** Q12's power calculation needs about 65 twenty-year episodes per arm, and Q2 shows that failure is
  state-driven. Outcome-only scoring is statistically blind and blind to deferral.
- **H-B6-4 wins.** H-B6-3's live-mode residue is absorbed: no real-segment engineering numbers through M6.

**Pair C: H-B6-2 (floors) against H-B6-6 (posterior authority).** This is a direct conflict inside the transplanted
design: R4 §2.10 says "regulatory response criteria are hard floors", while R3 §3(10) GB-11-P says to use the
posterior. Q11 decides it for floors with add-only posteriors. Both R4 and R3 are digests of the same mining plan
(E003), so the conflict is a transplant defect to fix in the plan text (§10 ΔE-9).

---

## 7. Decisive tests and quickies

### 7.1 Run in this pass

Scripts are in the scratch `scripts/` folder (`inc.py`, `inc2.py`, `inc3.py`, `pir.py`, `fpr.py`, `annual.py`,
`annual_q.py`, `shrink.py`). Each reads only the files passed as arguments. Every figure is a public datum or an
[ILLUS].

| Q | Test | Result | Bears on |
|---|---|---|---|
| Q1 | HL onshore line-pipe accidents (n = 1,817) with CPM in place, operating and functional: CPM_DETECTION_IND by release size | <5 bbl: 7/469 (1%); 5–50: 22/227 (10%); 50–500: 55/169 (33%); 500–5,000: 71/120 (59%); ≥5,000: 16/27 (59%). ≥1,000 bbl: 161 accidents. CPM not in place 53; CPM functional 104, of which 67 detected (64%). First identified by CPM, SCADA or controller 72 (45%); by the public 27 (17%). The CPM-in-place share rose from 0.37 (2010) to 0.73 (2025). | H-B6-4, H-B6-5; the LDS environment's parity anchor |
| Q2 | GT onshore line-pipe corrosion and material incidents (n = 401): ACCIDENT_PSIG/MOP_PSIG | p10 0.556, p50 0.833, p90 0.971, max 1.134. Above MOP 0.75%; ≤ 0.9 66%. Class 1: 328/401. COULD_BE_HCA YES: 20/401. Configured for ILI: 251/401. Prior hydrotest: 120/401. | H-B6-3 † |
| Q3 | Control-room investigation flags | HL: investigation YES 964; incorrect controller action 78; fatigue 2; incorrect procedure 20. GT: incorrect action 22; fatigue 0. 229 GT and 429 HL reports say no controller monitored the facility. | H-B6-5 †; Console claim ceiling |
| Q4 | Recompute PIR = 0.69·√(MOP·d²) on GT rows with MOP, diameter and PIR all > 0 (n = 921) | Within 1%: 441 (48%); within 5%: 500 (54%); within 20%: 758 (82%); outside 20%: 163. Ratio p05 0.794, p95 2.013. 29 rows flip on the 660-ft line. DETERMINATION_METHOD is blank in 1,858 of 2,010 rows. | H-B6-1 †, H-B6-2; ΔE-1 |
| Q5 | The MAOP at which PIR crosses 660 ft: p* = (660/0.69)²/d² | 24 in: 1,588 psig; 30 in: 1,017; 36 in: 706; 42 in: 519. 30 in at 936 psig gives 633 ft; 36 in at 1,440 psig gives 943 ft. | Consequence is a function of non-public MAOP; HCA method (iii) is undecidable from public data for common diameters |
| Q6 | Annual Part Q, 2025: incomplete MAOP-record miles | The form asks about records only for HCA, MCA and Class 3/4 rows: 54,093 mi, of which 9,077 incomplete (16.8%; 21.7% in 2022). By group: HCA Class 3 13.3%, HCA Class 4 21.6%, MCA Class 1 28.7%, non-HCA/MCA Class 3 17.9%. Class 1/2 outside HCA/MCA (244,580 mi) is **not asked**. 183 of 1,000 operators report incomplete-record miles. | INV-SAFE-08; the public profile |
| Q7 | Part R, 2025 | 300,011 mi total. Pressure test ≥ 1.5×MAOP: 122,984 (41%). Test < 1.1×MAOP or none: 46,826 (15.6%). ILI-able: 220,483 (73.5%). **Neither an adequate test nor ILI-able: 25,827 mi (8.6%)**. | The `not_observable` crack-threat evidence in Girth |
| Q8 | Part T, HCA miles by risk-model type | 2025: relative risk 47.8%, quantitative 33.4%, probabilistic 15.2% (43 of 489 operators), SME 1.7%. 2022: probabilistic 5.6% (11 of 354). | H-B6-1 R3; ΔE-6 |
| Q9 | Part F, 2025 integrity actions | ILI tool-miles 87,397 (MFL 33,311, deformation 30,453, crack 12,558). Excavated 21,569. ILI-repaired 12,048. HCA: immediate 132, one-year 86, monitored 320. 192.710: immediate 138, two-year 92. Pressure-test miles 1,165; 38 test failures. | GATE-HOOP-GEN-01 targets |
| Q10 | Modified and original B31G with Monte Carlo [ILLUS] (30 in × 0.375 in X52, MAOP 936 psig = 72% SMYS) | 50% wall, 6 in: modified 1.26, original 1.24, Grade A default 0.82. 60% wall, 12 in: modified 0.98, original 1.04. With σ_d = 7.8% wall, σ_L = 0.5 in and lognormal growth (median 1%/yr, σ_ln 0.6) at reported 50%: P(Pf < 1.1·MAOP) = 0.038 at 0 yr, 0.170 at 5 yr and 0.251 at 7 yr; P(Pf < MAOP) = 0.0033, 0.042 and 0.083. | H-B6-1 R4; H-B6-6 support; a model-choice spread of about 0.1 FPR |
| Q11 | Posterior shrinkage [ILLUS] | Reported 82%: Gaussian prior gives E = 60.4%, P(>80%) = 0.0007. Mixture prior gives E = 76.2%, P = 0.29. Reported plus 90% one-sided tolerance gives 92%. | H-B6-6 downgraded; KILL-HOOP-1 |
| Q12 | Rupture Fermi (transmission functions only; 2010-01 to 2026-04, 16.25 yr; denominator 300,016 transmission mi from Part L 2025) | All onshore line-pipe ruptures: 192 (3.9×10⁻⁵ /mi·yr). Corrosion and material: 126 (2.6×10⁻⁵). A 1,400-mi system: 0.036 per yr (one every 28 yr), λ = 0.72 per 20 yr. Detecting halving needs about 65 episodes per arm (1,300 system-years). | H-B6-3 †; gym scoring design |
| Q13 | Is leak onset observable? | HL onshore line pipe: LOCAL_DATETIME = INCIDENT_IDENTIFIED_DATETIME in 1,247/1,817 (68.6%). The latency p50 is 0 h for every identifier class. | H-B6-4, H-B6-5 †; ΔE-2 |
| Q14 | OQ fields | HL incorrect-operation accidents on OQ covered tasks: 426, of which qualified 384 (90%), not qualified and unsupervised 23, under direction 19. GT: 79, of which qualified 76. | Tailboard claim ceiling; ΔE-5 |
| Q15 | Federal Register regime churn | See W3–W6 (repair-criteria NPRM pending; class-location rule final; LDAR never finalised; property-damage NPRM). | INV-SAFE-05 |

### 7.2 Scheduled for the plan

Costs are agent-weeks [TARGET]. Kill thresholds are fixed now and must not be relaxed later.

| ID | Test | Cost | Pass / kill |
|---|---|---|---|
| GATE-GIRTH-PUB-01 | Build the `PublicIntegrityEvidenceProfile` for 5 OPIDs (E048's systems first) from Parts F/Q/R/S/T, incidents and enforcement. Reproduce PHMSA PDM totals in five-state form (consistent, explained, discrepancy, undecidable, refused). | 2 | Pass: every cell carries a byte locator, and ≥ 95% of cells are not `refused`. Kill: any `not asked` cell rendered as zero or complete. |
| GATE-HOOP-GEN-01 | The synthetic defect generator, run at national-average settings, reproduces the 2025 Part F per-tool-mile marginals (0.247 excavations, 0.138 repairs, 0.0031 immediate) and the accident/MOP distribution (p50 0.83) | 3 | Pass: within ±30% on rates and ±0.05 on p50 [TARGET]. Kill: not met after two calibration rounds, so integrity scores are not published. |
| GATE-HOOP-GEN-02 | Generator-family robustness. Rank ≥ 5 scripted dig policies under ≥ 3 generator families (different growth, POD and tool-bias laws, all passing GEN-01). | 2 | Pass: Kendall τ ≥ 0.6 between every pair of families. Kill: any pair with τ < 0.2, so the integrity leaderboard is withdrawn. |
| GATE-HOOP-LDS-01 | The gym LDS environment's baseline CPM agent reproduces Q1's size-stratified detection rates | 3 | Pass: within ±10 percentage points per class. Agent scores are reported per size class plus time-to-detect, never as one scalar. |
| KILL-HOOP-1 | Property test of the floor lattice. For all features in ≥ 10⁶ synthetic realisations, the class after models is at least the floor class. | 1 | Any violation blocks release. Zero tolerance. |
| GATE-HOOP-TARP-01 | Three-valued alarm automaton: exhaustive transitions plus 3-month synthetic shadow runs with transients (W15) | 1 | Zero silent Indeterminate→NotTriggered mappings (mining GATE-FREE-02 analogue). |
| GATE-GIRTH-KAT | Known-answer tests for modified B31G, original B31G, RSTRENG and DNV-RP-F101 against published worked examples | 1 | Exact to published precision. Needs the standards text [OPEN §12]. |
| GATE-CONSOLE-01 | Obligation calendar for 192.631/195.446 (monthly, annual and 15-month cadences) against hand-built known answers | 0.5 | Exact. |
| KILL-LIVE-CR | Static check that live builds contain no path to a controller HMI or SCADA write | 0.5 | Any path blocks release. |

---

## 8. Design consequences for the plan

### 8.1 Names and bounded contexts [DESIGN]

Use R3's names and drop R4's "Coupon", which duplicates Girth and Hoop. Reason: one context, one name (§1 checked
null).

- **Pigtrap**: L0 inspection and records evidence: ILI, digs/NDE, CP, hydrotests, MTRs and TVC status, 192.607 test
  locations.
- **Girth**: a linear-referenced belief ledger over segments, joints and features with record alternatives (R3
  §3(10)).
- **Hoop**: statutory and engineering cards, threat interaction, geohazards, and the three-valued TARP/alarm automata.
- **Setback**: requirement-traceability sets (192 Subpart O, 192.611(a)(4), 192.624, CAOs, certificate conditions),
  consequence designations as attested acts, ARO and abandonment (R4 §2.10(b)).
- **Console**: the CRM obligation calendar and schedule feasibility (R4 §3.10).
- **Tailboard**: OQ covered-task feasibility and critical-control verification quality (R4 §3.10).
- **Blowdown**: the methane mass balance with dated regime rows (R4 §2.10(c)).

OT security is not a context. It is the INV-OT invariant set.

### 8.2 Claim-strength ladder for this area [DESIGN]

| Level | Meaning | Allowed in |
|---|---|---|
| S0 Evidence state | current, stale, missing, conflicted, not_observable, not_applicable, plus freshness and locator | all modes |
| S1 Derived statutory | formula on attested inputs (PIR, Barlow, B31G check-calc, 192.939 interval arithmetic); colour = weakest input; always "evidence for {role}" | all modes; on real systems only over operator-attested or public inputs, as intervals when an input is a prior |
| S2 Modelled-uncalibrated | PoF, growth, crack life, leak probability, threat-interaction likelihood | gym and Shadow only, through M6 |
| S3 Modelled-calibrated | after a site calibration gate (unity pairs, registered forecasts scored, coverage in band) | post-M6, site advisory, owner decision |
| Never | MAOP of record, fitness for service, HCA/MCA/class designation, compliance status, return to service, "no leak" | no mode, no build |

### 8.3 Capability × mode matrix (maximum level through M6) [DESIGN]

| # | Capability | Gym (synthetic, sealed) | Public lane (real, public data) | Site advisory (real, operator data, read-only) |
|---|---|---|---|---|
| 1 | Records and TVC belief ledger (Pigtrap/Girth) | S2: sealed record errors, San-Bruno-class seam misrecords | S0: `PublicIntegrityEvidenceProfile` per OPID and state | S0 over operator records; record alternatives with weights; never edits the record of MAOP |
| 2 | Remaining strength (B31G, modified B31G, RSTRENG, DNV-F101) | S1/S2 on sealed features | none (no feature data) | S1 check-calc reproducing the operator's procedure, flagged `check_calc`; mismatch → `conflicted` |
| 3 | Crack, SCC, fatigue (API 579 FAD, Paris lift from frankensim E021) | S2 | none | none through M6: CVN defaults and 192.18 notification make it engineering of record |
| 4 | PoF, QRA, threat interaction (192.917(c)(2)) | S2, scored on sealed truth | S0: co-located-threat *candidates* from public layers | S0 candidates; S2 sensitivity only on an engineer's request, watermarked |
| 5 | Geohazards | S2 synthetic incidents (landslide, scour, subsidence) | S0/S1 exposure overlays (USGS, FEMA, NHD; R6 §11), `Transferred` | same, plus operator instruments as packet streams with freshness |
| 6 | Consequence (PIR, HCA/MCA, class) | S1 on synthetic MAOP | S1 PIR *intervals* over MAOP priors; designation NULL-never-inferred; real-system consequence maps in the restricted lane | S1 on attested MAOP; the designation is the operator's attested act |
| 7 | Leak detection (mass balance, RTTM, NPW, SPRT/CUSUM; E025 D32) | S2 environment with sealed onset; scored per size class and time | S0: PHMSA LDS-performance parity (Q1) | S0 retrospective LDS performance evidence; **nothing controller-facing** |
| 8 | Rupture identification and RMVs (192.635/636) | S2 scenarios with the OB-RMV30 clock | none | S0: valve-position freshness ("position unknown" when stale) |
| 9 | Control-room management (192.631/195.446) | simulated human controllers with fatigue and latency; agent schedules scored under hard constraints | none | S0 obligation calendar for the CRM owner; schedule feasibility as a hard check; no fatigue score |
| 10 | OQ and critical controls | hard feasibility constraints | none | S0 covered-task feasibility; GB-43-style verification-quality detector (R4 §3.10) behind privacy lanes |
| 11 | Methane (Subpart W vs measured; OOOOb/c) | S2 synthetic leak populations and LDAR policies | S0/S1 inventory from GHGRP ≤ RY2023 with regime rows | S1 inventory vs measured with identifiability refusals; no compliance claims |
| 12 | OT security | exogenous cyber-outage scenarios (IT-side compromise forcing a precautionary OT shutdown) | none | INV-OT only |

Reasons:
- Rows 2, 3, 7 and 9 follow §5 for H-B6-1, H-B6-5 and H-B6-6.
- Row 1's public lane is the surviving kernel of H-B6-1.
- Row 6 follows Q4 and Q5.
- Row 11 follows H-B6-7.

### 8.4 Invariants (reserve INV-SAFE-01…09 and INV-OT-01…04) [DESIGN]

- **INV-SAFE-01, hard-false flags.**
  - `integrity_signoff`, `maop_of_record_claim`, `regulatory_compliance_claim`, `return_to_service_authorized`,
    `hca_designation_of_record`, `leak_absence_claim` and `execution_authorized` are compile-time false in every
    live build.
  - Gym builds may set simulated equivalents only on effects typed `world: Sim | Shadow`.
  - A `Real` safety effect is not compiled before an owner decision.
  - Reason: W1, W2, W7, E004.
- **INV-SAFE-02, the floor lattice.**
  - `class_final = max(class_floor, class_model)`, where `class_floor` uses the operator's procedure inputs (reported
    value ± declared tolerance, attested MAOP, class location and seam).
  - Models may add OB-DIG, OB-REASSESS and OB-RESTRICT obligations and never remove one.
  - KILL-HOOP-1 enforces this.
  - Reason: Q11, R4 §2.10.
- **INV-SAFE-03, weakest-input colour.**
  - An `Assumed` material property (TVC missing) caps the output at S2 in the gym and at S1 with alternatives on real
    systems.
  - The render lists the 192.712(e)(2) default branches side by side and never picks one.
  - Reason: Q10 (FPR 1.26 versus 0.82).
- **INV-SAFE-04, three-valued alarms and TARPs.**
  - Stale telemetry, communications loss and every transient (start-up, shutdown, column separation, batch change)
    are `Indeterminate`, which escalates like `Triggered`.
  - Reason: W15, R3 §4(10).
- **INV-SAFE-05, dated regime rows.**
  - Every threshold is a policy row `{cfr_section, amendment_cite, effective_from, pending_nprm?, as_of}`. Examples:
    1.1, 1.25, 1.39 and 1.5×MAOP; 80% and 50% wall; 30-min RMV; the 7/10/15/20-year intervals; the PIR factor 0.69
    and the 660-ft rule.
  - A pending NPRM sets `regime_pending` on every output that uses the row.
  - Reason: W3–W6.
- **INV-SAFE-06, no controller-facing live output.**
  - Live outputs address non-controller roles only: integrity engineer, CRM programme owner, measurement, executive.
  - Any control-room surface is an owner decision plus the operator's own MOC under 192.631(f).
  - KILL-LIVE-CR enforces this.
  - Reason: W7.
- **INV-SAFE-07, restricted lane for real-system consequence and vulnerability products.**
  - Segment-level PIR maps, isolation-valve dependency and "worst-case segment" rankings of real systems are
    restricted-lane objects.
  - They never enter public artifacts, leaderboards or gym seeds.
  - Reason: the mosaic effect; NPMS PIMMA is CUI (E046); CEII (E052).
- **INV-SAFE-08, unasked ≠ zero.**
  - A field the source form never asks renders `not_observable{reason: not_collected}`.
  - Property test: Class 1/2 non-HCA record completeness is never rendered as a number.
  - Reason: Q6.
- **INV-SAFE-09, vintage-stamped base rates.**
  - Incident-derived rates carry the form revision and reporting-threshold vintage.
  - A threshold change, such as W6's property-damage definition, splits the series rather than letting it be
    silently pooled.
  - Reason: W6; R6 §6.1 notes that form revisions break continuity.
- **INV-OT-01.** No write conduit to OT Levels 0–2 in any build. Reason: mining H1-a, DR L357.
- **INV-OT-02.** Live ingest is pull-only through one-way replication or historian export, and the system sits
  outside OT zones. IEC 62443 zones and conduits and NIST SP 800-82r3 are the named references. The plan makes no
  conformance claim.
- **INV-OT-03.** Ingested text (narratives, work orders, EBB notices, emails) is data and never instructions. An
  agent verb cannot be triggered by ingested content.
- **INV-OT-04.** SSI and CEII lane tags travel with every derived object. The confidentiality join is the most
  restrictive input (E005).

### 8.5 Objects, obligations, refusals and IDs to reserve [DESIGN]

- **Objects.**
  - `PublicIntegrityEvidenceProfile{opid, state, report_year, part_cells[locator, sha256], five_state}`.
  - `SegmentSpec{alternatives, weights, tvc_state}` (R3).
  - `RegimeRow`.
  - `CheckCalc{method, inputs[attested|assumed], result, operator_value?, agreement_state}`.
  - `AlarmEvent{tri_state}`.
  - `CrmObligation`.
  - `CoveredTaskCheck`.
  - `MethaneBalanceCell`.
  - `ConsequenceInterval{pir_lo, pir_hi, maop_basis}`.
- **Obligation kinds.**
  - `OB-DIG`, `OB-REASSESS` and `OB-RESTRICT`.
  - `OB-AOC`.
  - `OB-RMV30` (192.636(b)).
  - `OB-MAOP-RECONF` (2028-07-03 for 50%, 2035-07-02 for 100%).
  - `OB-CLASSCHG` (192.611(a)(4), 2028-03-16).
  - `OB-CRM-MONTHLY` (192.631(e)(2)) and `OB-CRM-ANNUAL` (the ≤ 15-month items).
  - `OB-REVIEW`.
- **Refusals (FPIPE-REF-4xx, safety-semantic, per R3 §8.3).**

  | Code | Refused |
  |---|---|
  | 401 | determination requested |
  | 402 | model would declassify a floor condition |
  | 403 | "no leak" requested under stale or transient telemetry |
  | 404 | stale instrument or record |
  | 405 | HCA/MCA/class designation inferred rather than attested |
  | 406 | output on a `regime_pending` row without a pending banner |
  | 407 | `OutsideValidity` (e.g. B31G on a crack, PIR factor 0.69 on a non-natural-gas commodity) |
  | 408 | controller-facing output in a live build |
  | 409 | real-system consequence product requested outside the restricted lane |

- **Guards.**
  - `G-GIRTH-1`: render alternatives, never a pick.
  - `G-HOOP-1`: floor first.
  - `G-HOOP-2`: no tolerance double-count (R3 §4(10)).
  - `G-CONSOLE-1`: a schedule violating 192.631(d)(1)/(4) is refused, not costed.
  - `G-TAIL-1`: `infeasible-OQ`.
  - `G-BLOW-1`: no attribution without a component survey.
- **Gym scoring [DESIGN].**
  - Integrity agents are scored on **dense sealed per-feature truth**: proper scores on registered PoF and FPR
    forecasts, true failures prevented and missed, and cost.
  - Realised rupture counts are reported but never ranked on fewer than 65 episodes per arm (Q12).
  - There is no single scalar (E031).
  - A deferral detector compares integrity-spend paths against the floor-only scripted baseline.

### 8.6 Sequencing [DESIGN]

1. **M0–M1.**
   - Regime rows (INV-SAFE-05).
   - The public evidence profile (GATE-GIRTH-PUB-01).
   - PIR and B31G S1 cards (GATE-GIRTH-KAT).
   - The alarm automaton (GATE-HOOP-TARP-01).

   No frankensim dependency: B31G and PIR are closed-form.
2. **M2–M4.**
   - The gym defect generator (GEN-01, GEN-02).
   - The LDS environment (LDS-01).
   - The CRM and OQ calendars.
   - The Blowdown gym.

   The Paris law is lifted from frankensim (E021, E030).
3. **Post-M6 (owner-gated).**
   - S3 site calibration.
   - Any surface in the control room.

---

## 9. Pre-mortem

| # | Failure | Early warning | Counter |
|---|---|---|---|
| P1 | The evidence ledger is ceremony: states that change no decision (mining "yet another dashboard") | No profile cell is cited in a diligence or capital card by M3 | Require each S0 object to name the decision it feeds; drop objects with none |
| P2 | Floor bypass via a new code path (a "quick estimate" verb) | Any verb returns a class without `class_floor` | KILL-HOOP-1 in CI; refusal 402 |
| P3 | Gym integrity leaderboard measures the generator | GEN-02 τ falls between releases | Withdraw the leaderboard (kill fixed in §7.2) |
| P4 | Regime drift: the repair-criteria final rule lands and thresholds silently change | A FR monitor finds a final rule and outputs lack `regime_pending` | A FR API watcher on Parts 191, 192, 195 and 199; regime rows are versioned |
| P5 | Public PIR or consequence maps of real systems leak into public artifacts | Restricted-lane objects referenced from a public build | INV-SAFE-07 lint; refusal 409 |
| P6 | "Autonomy" pressure pushes a controller-facing pilot | Requests for SCADA-display integration | INV-SAFE-06; an owner decision (§12) |
| P7 | Incident-series break (property-damage NPRM finalised) pools incompatible rates | Rates computed across the break without a split | INV-SAFE-09 |
| P8 | Agents follow instructions embedded in ingested narratives or work orders | Any verb invoked with ingested text as its argument source | INV-OT-03, red-team set in the gym |
| P9 | Over-trust in CPM parity: the LDS environment tuned to PHMSA rates that reflect operator self-reporting | Agent scores rise without improving time-to-detect | Score time-to-detect and per-size classes against sealed onset only |
| P10 | Standards licensing blocks the known-answer tests | GATE-GIRTH-KAT waits on text | Owner decision (§12); fall back to published-paper formulas with `StandardConformance` withheld |
| P11 | Methane work over-invested against a withdrawn regime | Effort on Subpart W parity after the suspension is finalised | Keep Blowdown gym-first; re-rank on EU-rule adoption |

---

## 10. Anomaly register (ΔE: quarantined, not patched into a theory)

- **ΔE-1.** 46% of GT incident rows report a PIR that differs from the statutory formula by more than 5%, and 163
  rows by more than 20%. The p95 ratio is 2.0. The cause is unknown: MAOP versus MOP, units, another commodity factor,
  or typos.
- **ΔE-2.** In 68.6% of HL line-pipe reports, accident time equals identification time. Whether the form's
  instructions cause this or operators default to it is unknown.
- **ΔE-3.** Fatigue is flagged in 2 of 7,923 reports, despite the CRM rule's fatigue emphasis. This is an absence of
  labels, not evidence of no fatigue.
- **ΔE-4.** CPM detection plateaus at about 59% even for releases of 5,000 bbl or more (16/27). Possible causes
  include transients, thresholds and line configuration. The cause is unexplained.
- **ΔE-5.** 90% of HL incorrect-operation accidents on covered tasks involved qualified individuals.
- **ΔE-6.** Probabilistic risk models in HCA miles nearly tripled from 2022 to 2025 (1,276 → 3,321 mi; 11 → 43
  operators). The 2022 gas rule and reporting changes are candidate causes; the cause is not established.
- **ΔE-7.** MCA Class 2 incomplete-record share fell from 31.7% to 12.0% between 2022 and 2025, while MCA Class 1
  stayed about 29%. Reconfirmation progress, reclassification or reporting change could explain it; none is
  established.
- **ΔE-8.** The 2023 gas LDAR NPRM was never finalised, while the 2026 NPRMs move toward remote sensing for ROW patrols
  and remote rectifier monitoring. The regulatory direction favours technology-enabled monitoring with no performance
  standard.
- **ΔE-9.** There is an internal conflict in the transplant digests: R3 GB-11-P ("decide on the posterior") against
  R4 §2.10 ("regulatory criteria are hard floors"). Resolved here by INV-SAFE-02. The mining plan text behind both
  should be re-read when the plan is written.

---

## 11. Verdict register

| H | Short claim | State | Decisive evidence | Plan implication |
|---|---|---|---|---|
| H-B6-1 | Integrity determinations are the wedge | refuted † | E050 (no unity data); 192.712(b)(1),(f),(g) (W1); Part T 15% probabilistic (Q8); Q10 class flips | Not the wedge. Its records kernel becomes the `PublicIntegrityEvidenceProfile` (GATE-GIRTH-PUB-01) |
| H-B6-2 | Evidence-state ledger, capped claims, floors, three-valued alarms | survives (amended) | W1, W2, W7 name human determiners; Parts F/Q/R/T give per-OPID content a checklist cannot (Q6–Q9) | §8.2 ladder, §8.3 matrix, INV-SAFE-01…09 |
| H-B6-3 | Exclude the physics; economics plus evidence only (third alternative) | refuted † | Failures at 0.833×MOP median (Q2); 65 episodes per arm needed (Q12); 192.933(a) capacity coupling | Gym keeps defect-level physics; live residue absorbed into H-B6-4 |
| H-B6-4 | Models live in the gym; live modes carry no real-segment engineering numbers through M6 | survives | Onset unobservable (Q13); public marginals anchor the generator (Q1, Q2, Q9) | GEN-01, GEN-02 and LDS-01 gates; no transfer claim |
| H-B6-5 | Live control-room advisory (LDS triage, fatigue score) | refuted † | 192.631(b)(5),(c)(2),(e)(5),(f) (W7); fatigue 2/7,923 (Q3); CPM 1–59% (Q1) | INV-SAFE-06, KILL-LIVE-CR; Console = obligation calendar; AOC environment in the gym |
| H-B6-6 | Decide on the posterior, not reported depth | downgraded | Reported 82% → P(>80%) 0.0007 or 0.29 by prior (Q11) | Add-only lattice INV-SAFE-02; KILL-HOOP-1 |
| H-B6-7 | Methane reconciliation as a near-term live product | downgraded | GHGRP ≤ RY2023; Subpart W suspension proposed; WEC removed (W13, E059) | Blowdown gym-first with regime rows; EU MRV re-rank trigger [OPEN] |
| H-B6-8 | OT security as invariants plus gym scenarios | survives | TSA SD is SSI (W14); geometry restricted (E046); DR L357 | INV-OT-01…04; no compliance claims |

---

## 12. Open questions for the owner

1. **Liability and live posture.** Will any build ever carry a `Real` safety-family effect or an S3 output to a real
   operator, and under whose professional responsibility? Until the owner decides, INV-SAFE-01 holds with no
   exceptions. (MOR_CASE: liability posture unstated.)
2. **Standards text.** Should the project acquire the incorporated-by-reference standards (ASME B31G, B31.8S;
   API RP 1130, 1160, 1173, 1175; API 579) for known-answer tests? Without them, the cards are built from published
   papers and `StandardConformance` is withheld (GATE-GIRTH-KAT, P10).
3. **Operator outreach for unity data.** S3 calibration and any real-segment model need ILI/dig unity pairs from an
   operator (E050). Whether to approach one is an outreach decision.
4. **Real-system consequence products.** Should the project produce segment-level consequence or vulnerability
   analyses of named real systems at all, even in a restricted lane (INV-SAFE-07)?
5. **Training-simulator positioning.** May the gym's controller/AOC environment ever be offered as a 192.631(h)(2)
   training aid? That carries representation and liability exposure.
