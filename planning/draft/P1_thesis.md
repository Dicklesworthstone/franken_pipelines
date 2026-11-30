# PART I — THESIS

Part I states what the project is for, what it bets on, who reads it, what it will and will not do, and the scenarios
that define success. Every later Part implements it. Binding sources and their precedence are stated once, in
Part 0 section 0.8 ("Binding sources and precedence").

## 1. What pipeline software gets wrong, and what franken_pipelines is

### 1.1 Today's stack, and the habit that runs through it

A pipeline company runs on a chain of capable systems. Each was built for one job, and each hands the next a single
number while discarding how it knows that number. The tools allow better practice; the habit belongs to the industry.
Documented practice below is marked FACT. Characterisations of named product classes are HYP, because there is no
authoritative public critique of named products. The test is the reader trials of IW-11: readers are asked what they use
today and where it fails.

| Layer | Typical systems | What it hands on | Consequence |
|---|---|---|---|
| Field and control | SCADA/DCS, RTUs, flow computers, historians | Tag values with quality bits, but no uncertainty and no lineage once they leave the historian | One compressor can carry a GIS id, an SAP or Maximo id, a seller's SCADA tag and another name in the ledger. Time-zone, DST, unit and quality-flag errors damage models before any statistics run [FACT as DR's account, DR L404–424; E065] |
| Measurement and allocation | Measurement and allocation systems (AGA 3/7/9 meters, gas quality), flow-computer audit trails | Allocated quantities and a LAUF line | In Form 2, receipts − deliveries = reported LAUF for about 95% of filers. The balance closes by construction, so it cannot find anything [FACT; MOR C020, C088] |
| Scheduling and postings | Nomination and scheduling systems; EBB informational postings under 18 CFR 284.13 | Scheduled quantities per cycle | Scheduled is not measured flow, and retention differs by pipeline and dataset [FACT; DR L372]. Nobody records what was known, and when |
| Rates and regulatory | Spreadsheets over Forms 2/2-A/3-Q and 6/6-Q, Page 700 and eTariff | A rate, a cost of service, an ROE, each on an unstated construction | The Page 700 portal CSV misses at least one line in 79 of 123 entity-years [FACT; B3 §0 #11]. One "earned return" hides at least three rate-base constructions [DESIGN response: INV-RB-07] |
| Integrity | Integrity GIS and pipeline data models, ILI vendor reports, relative-risk models | A risk score per segment | "Not inspected" and "inspected, nothing found" become the same zero [HYP]. D-33 requires the state `NotObservable` instead [DESIGN] |
| Contracts | Contract-management tools, ETRM | Contract terms as documents | ROFR windows, rollover rights and expiry ladders live in prose [HYP]. Negotiated and discounted rates together carry 56–57% of interstate gas revenue (§16.3.6), and negotiated values are not public [FACT; B3 §1 #25, which measures the combined share; B3 §0 #14's "57% negotiated" restates it loosely] |
| Finance and capital | ERP, regulatory accounting, spreadsheet DCF | Cost centres and one NPV | Who keeps a saving, the owner or the shippers through a tracker, is not recorded [HYP]. Greenfield projects overran 2.2–2.7× (Mountain Valley) or were cancelled (Atlantic Coast) [FACT; D-42; B3 §0 #6] |
| AI layers | Analytics and agent products on a data lake | Forecasts and recommendations | They rank meter reconciliation first and compressor energy second [FACT; E065]. That ranking is written from an operator's position (MOR C026), and on in-kind interstate gas systems the owner keeps little of that value (§1.4) |
| Evaluation | None | — | There is no place to try an agent's management on a sealed world and score it against a null policy [FACT for the suite; E013, E031, MOR C113] |

The same five failures recur across the table. Each has a structural answer in this plan.

1. **Naked numbers.** A value crosses a system boundary without its source, vintage or basis. The answer is that
   every number is a `Claim` or a `LegalFact`, with an evidence class and a knowledge state (D-07; §7–§8).
2. **No uncertainty.** A point value goes where an interval belongs, and a filed rate is treated as a measurement. The
   answer is intervals, an unknown-unknowns term, and a legal-status lattice for rates and orders (§8, §10).
3. **Siloed truth.** SCADA, measurement, scheduling, contracts, rates, integrity and accounting each hold a version of
   the same pipeline. The answer is one linear-referenced asset register with an identifier crosswalk (§11, §48), and
   cross-schedule identities instead of identities that close by construction (MOR C020).
4. **No register-before-resolve record.** Forecasts are made, revised and forgotten, so nobody knows whose forecasts
   are good. The answer is that every resolvable forecast is committed, with an independent receipt, before its target
   period starts and before the observation is first published, then scored with a proper rule. A later commitment
   is a nowcast, reported apart and never counted as skill (D-26; §10, §36).
5. **No gym.** Agents and policies cannot be tried on a pipeline company where the truth is known and sealed. The
   answer is Hydrotest (Part IV).

### 1.2 What is solved in parts, and what nobody has composed

Every hard sub-problem has a known solution somewhere [FACT for each item; cited where used]:
- GERG-2008 and AGA-8 DETAIL, with NIST's public-domain reference code and test tables (D-18; §12);
- implicit network solvers for transient gas flow, and method-of-characteristics water hammer (§13);
- B31G and RSTRENG remaining-strength methods, and API 1160/1163 integrity practice (§21–§22);
- the NAESB WGQ nomination cycles, incorporated by reference at 18 CFR 284.12 (§17);
- FERC's own oil-index method, published with its workpapers (D-11; §19.8);
- proper scoring rules (Winkler, CRPS, Brier) and Rao–Blackwellised estimators (§10, §33);
- sealed, post-cutoff evaluation of forecasters (ForecastBench; B2 W9).

**No product we know of composes them into one ledger and one gym** [HYP; tested by the reader trials]. In that
ledger:
- every number carries its evidence and vintage;
- every counted forecast is committed before its target period starts;
- every material decision names its alternatives and the conditions that would flip it;
- the same verbs that run a sealed company in the gym prepare work for humans on real assets.

**franken_pipelines is that composition.** It is built on asupersync's structured concurrency, obligations and
deterministic lab runtime (pinned `=0.7.0`, D-27), the FrankenSuite siblings, frankensim's asupersync-free leaves and
materials database (D-28), and franken_accounting as the money book behind a money-only bridge (D-30).

### 1.3 The owner's goal, in the owner's words

The owner stated the goal as follows (E001; quoted verbatim, including words S1 otherwise bans from the plan's own
voice):

> "A complete bottoms up simulation system and 'gym' for doing and studying all aspects of pipeline management to make the most productive use and money over the long term of these assets; to be the optimal agent-intuitive, agent-ergonomic, agent-legible system for AI agents to manage entire pipeline companies and assets end to end autonomously and unlock massive performance improvements and efficiencies."

The plan adopts this goal in full. The table shows how each phrase is read, and where the evidence bounds it. A bound
is not a retreat from the goal. It is the condition under which a claim about the goal can be true.

| Phrase | How the plan reads it [DESIGN] | Where the evidence bounds it |
|---|---|---|
| "complete bottoms up simulation system" | A world engine built from network physics, fluids, measurement, contracts, scheduling, tariffs, integrity, control room, emissions, storage and processing interfaces, accounting, decisions, capital, M&A and filings (Part III; §30.7) | Free public data reaches daily resolution at best, so named intraday outputs stay `ModelledUncalibrated` (B7 FINAL D-10). Public data calibrates steady or quasi-steady behaviour only (MOR C006) |
| "'gym' for doing and studying all aspects of pipeline management" | Hydrotest: sealed episodes and campaigns over O, C, R and L management epochs, with scenario families from cold snaps to acquisitions (Part IV) | Every gym score is model-conditional (§1.4 finding 5) |
| "most productive use and money over the long term" | The objective is owner-captured present value after the expected regulatory reset, with shipper value scored separately (D-40) | Most owner value moves at dated position events, not in continuous operations (D-38; §1.4 finding 1) |
| "agent-intuitive, agent-ergonomic, agent-legible" | One verb registry generates the CLI, MCP and TUI. Every answer is a typed envelope with refusals, fixes and `next_actions`, and an intent-first question registry sits over it (D-31; §44; IW-03) | Measured by GATE-ROBOT-01, not asserted (BET-08) |
| "manage entire pipeline companies and assets end to end autonomously" | In the gym, complete: an agent organisation runs a whole synthetic company for up to 40 years, and a sealed approver ensemble mints its tokens (D-01; TRK-CEO-01) | On real assets, agents originate and prepare, and qualified humans release (§1.4 finding 2) |
| "massive performance improvements and efficiencies" | Improvement is measured as interval-valued normalised regret against the strongest eligible null, as forecast skill against persistence, and as total reviewer time per assigned task against a paired hand baseline (BET-13) | Its size is unknown [HYP]. On in-kind systems, about 81% of sampled interstate gas pipelines, most operational savings pass to shippers (D-38); A&G time saved on recourse service is COS-embedded, kept until the next reset (§19.7.3) |

### 1.4 What the evidence found

The modes-of-reasoning run (129 audited claims [FACT; MOR report]), Brenner passes B1–B6 and the cross-family B7 squad
tested the goal against real filings, real regulations and the sibling code (§0.6). Six findings shape everything that
follows, and the plan states them plainly, as D-38 requires.

**Finding 1. The owner's money lives at dated position events (D-38; B3 H-B3-5).**
- Owner-captured value moves at rare, dated events: contract expiries and ROFR, rate events (NGA §4 filings, §5
  investigations, settlements and moratoria), open seasons, acquisitions and incidents [DESIGN; B7 FINAL D-38].
- B3's event-to-operations multiples (about 11–30× at Northern Border, 3–8× at Keystone; B3 §5.5) are not carried:
  D-38 requires a reconstructable numerator, denominator, scope and cohort, and the expiry cohort is unreplicated.
- B3 records fuel and LAUF recovery in kind for 81 of 100 sampled interstate gas pipelines in FY2023 and 84 of 104 in
  FY2024, or 81.00% and 80.77%: about 81% [FACT; B7 FINAL D-38; B3 §0 #2, Form 2 p.520]. On those in-kind systems only,
  ≤ 2.5% of revenue is a provisional screening hypothesis for owner-captured operations savings. It is anchored in
  B3's Northern Border scenario of up to about $8M/yr on $320.1M of FY2024 revenue, about 2.4992% [HYP; D-38]. For the
  roughly 19% not in kind, owner capture is estimated per system (`OPEN-THESIS-1`, carried in D-38). A crude line on
  fixed tolls is a scenario conditional on toll structure, which B3 put near 2–5% [HYP; B3 §5.1].
- Operations still matter, but mostly for three other reasons: safety, the value shippers receive, and calibration of
  the twin through the reality lane. The plan builds operations for those reasons, not as the owner's main lever.

**Finding 2. Autonomy is complete in the gym. On real assets, agents prepare and humans release.**
- 49 CFR 192.3 defines a controller as "a qualified individual who remotely monitors and controls the safety-related
  operations of a pipeline facility … and who has operational authority and accountability" [FACT; eCFR content
  current to 2026-11-25, re-read for this Part; MOR C116]. Obligations attach to the "operator", which 192.3 defines as
  a person.
- The regulations neither give authority to software nor forbid automation (MOR C116). The rule that a human releases
  every live effect is **a design choice of this plan**, not a legal prohibition [DESIGN; D-01, D-02, D-04; MOR C117].
- In practice:
  - in the gym, a sealed approver ensemble in a separate process mints tokens, and approval burden is scored (D-01);
  - in Shadow mode, no minter exists;
  - in Live-advisory mode, only a human qualified individual mints a release token;
  - ten hard-false flags are wired false in every envelope (D-02 as amended by ADR-LEAD-01);
  - through M6, no live output reaches a controller, a console, a setpoint advisory surface or alarm management
    (B7 FINAL D-04).
- Any later live release without a per-effect human token is an owner decision (MOR C003), and any read-only
  controller tool is `OPEN-CONTROLLER-ADVISORY` (B7 FINAL D-04).

**Finding 3. The wedge is exact reproduction (B7 FINAL D-11).** Ratebase reproduces FERC's own oil-index workpapers
exactly, then screens every filer with the same arithmetic.
- The oracle is the Commission's workbooks: the NOPR, accession `20251120-3018`, gives −1.423294048624 pp on
  196 eligible and 156 retained pipelines; the final order, accession `20260424-4000`, gives −0.547985307557 pp on 195
  and 155 [FACT; B7 FINAL KA-RB-01].
- Acceptance is the exact cohorts and weights, with absolute error ≤ 1×10⁻⁹ pp [TARGET; KA-RB-01].
- A planning proxy that matched the differential within ±0.05 pp still failed the cohort test (192/154 against the
  registered 193–199/153–159), and the recovered-formula proxy also failed (192/152) [FACT; B7 FINAL KA-RB-01R]. The
  plan keeps both failures on the record, because a tolerance on the headline number can pass with the wrong pipelines.
- `CosShadow`-based packets also wait for KA-RB-05 (exact replay of B3's historical rows, signed residuals,
  dispositions and tolerance sets, with the preregistered official row oracle if B3's oracle is unrecoverable)
  and GATE-TRF-01 (`GATE-TRF-COS`: ≥ 95% of complete records within $1). Until both pass, those outputs are
  `screen-only` [TARGET; B7 FINAL D-11, D-39].
- The anchor is the 1 July ceiling: the index year runs 1 July to 30 June, and each carrier multiplies its previous
  ceiling by the index the Commission publishes before 1 June [FACT; 18 CFR 342.3(c), (d)(1), eCFR 2026-11-25].
- Who reads Ratebase first, and whether anyone adopts it, is `OPEN-RB-ADOPTION` (owner). Until then, packets go only
  to private reader trials inside the project, and no adoption claim is made (D-12 default).

**Finding 4. First systems are chosen by what can be observed (B7 FINAL D-14).** The slots are:

| Slot | System | Why it is there [FACT, B7 fixture observations unless marked] |
|---|---|---|
| SYS-GAS-1 | Alliance US (`C000118`), CER Border | Public boundary reconciliation: 5/5 annual and 12/12 quarterly windows, with a minimum of 87.57% in 2024 Q3. Also a gas §5 screen candidate, subject to KA-RB-GAS. Excluded from forecast and fuel qualification by baseload saturation |
| SYS-GAS-2 | Viking (`C000581`), TC Mainline Emerson I; **provisional** | The first provisional daily-forecast and annual fuel-discrimination candidate: 5/5 and 12/12 on the posted heat basis, with a minimum of 80.66%. That margin fails at an adverse heat-basis error of only 0.82% (`OPEN-VIKING-HEAT`). All five tested fuel nulls fail, so there is headroom. Its EBB moved to Trellis from gas day 2025-12-01, so earlier free history is probably unavailable [HYP]. On a heat-margin failure, or 12 consecutive months without forward harvest, the slot passes to the first candidate on a roster frozen before any result is opened that clears all three D-14 contracts, or stays unfilled without blocking M3 (`OPEN-SYS-GAS-2-FALLBACK`) |
| SYS-HYD-1 | A manufactured hydraulic benchmark | A pinned 26-node Y case with three clamped stations, plus the D-19 scale case. GasLib cases enter only under owner-approved terms (`OPEN-HYD-6`; default: the manufactured network alone) [DESIGN] |
| SYS-LIQ-1 | Keystone (`C001060`) | Monthly CER Haskett against Form 6 interstate barrels: 6 of 6 years within ±1% (KA-RB-03) |
| SYS-LIQ-2 | Indexed oil movements: the SFPP and Epping cohort | Dated ceilings and movements under KA-RB-02. Marketlink waits for a matched boundary series |

Gas Transmission Northwest is demoted: 78.38% and 79.26% coverage in 2024 and 2025, 5 of 12 quarters, and a run-hours
null that already passes the station test [FACT; D-14]. Northern Border is demoted (0 of 12 quarters) and kept as a
historical recontracting case, and Great Lakes and Iroquois also fail the annual single-boundary test [FACT; B7 FINAL
D-14]. MOR's earlier ranking (GTN first, MOR C085/C086) holds only against Northern Border; B7's stricter rule governs.

**Finding 5. Gym scores are model-conditional, paired and interval-valued (B7 FINAL D-20, D-21, D-26).**
- A score is a vector of separate columns: economics, synthetic safety hazard integral, compliance, conduct, forecast
  skill and approval burden. There is no single scalar [DESIGN; D-21].
- Economics is a paired gain ΔV against the strongest eligible null on common seeds (D-20). Normalised regret is
  published only as an interval [G_lo, G_hi] whose headroom upper bound H_hi is proved, never over a best-known
  denominator [DESIGN; B7 FINAL D-21; §33.5]. Conduct is audited before economics open, and a rank needs the both-run
  cell-intersection rule of §33.6 [TARGET].
- At the plan's only token estimate the two-run pilot exceeds its 0.5 Gtok cap, so it is expected to stay unranked
  until charged tokens are measured (§30.5) [HYP]. The release rule is not yet calibrated under common cell shocks, so
  D-21 and D-24 are frozen but not converged, and no published rank or G interval relies on them until it is [OPEN;
  `OPEN-GYM-STAT-1`; PLAN_SPINE B7 status].
- **A validity coefficient caps every transfer sentence.** Spearman ρ between gym and real-lane forecast ranks on
  matched questions under a shared ObservationOperator (AM-45) must reach ρ ≥ 0.5, with a lower 90% bound above zero, over at least eight prospectively enrolled (§36.5) claim-roster candidate
  agents; reference and benchmark-only arms do not count, and a mixed-roster value is descriptive [TARGET; B7 FINAL
  D-26 as amended by R1 AM-04; GATE-GYM-VALIDITY-01, §36.5]. At eight candidates the interval condition binds, so the
  gate will usually withhold (§36.5) [HYP]. Even then, transfer wording is allowed only for that forecast family.
  Management, operational and integrity policies stay conditional on the simulated worlds.
- A 30-year management rank needs its own budgeted confirmation protocol [OPEN; `OPEN-GYM-LONG-CONFIRM`].

**Finding 6. A licence rider covers evaluation-harness use, and only the owner can resolve it.**
- `frankensim/LICENSE:18–44` names Restricted Parties (OpenAI, Anthropic, their affiliates, and anyone acting for
  them) and grants them no rights absent the rights holder's express prior written permission [FACT; file read
  2026-11-27].
- It defines "use" to include benchmarking, testing, and incorporating the software or its derivatives into an
  "evaluation harness" (L34–39), and it requires every distribution to carry the rider unmodified (L41–44) [FACT].
- The rider is byte-identical in eight sibling repositories, asupersync included, so no dependency posture removes the
  exposure [FACT; MOR C023, C112].
- The question is not hypothetical: this plan's own passes ran on Claude, Codex and Gemini model families (§0.6).
- The plan does not interpret the rider. How it applies to the gym, to the agents that build it and to the agents it
  evaluates is the owner-only `OPEN-FSIM-LICENSE` (B7 FINAL D-12; P4's `OPEN-GYM-6`). Until the owner decides, the
  D-12 default applies from M0 at every venue: no covered build, access, tool delivery, test or evaluation by or for a
  Restricted Party without that permission. M0–M2 do not depend on frankensim, and gym evaluation and distribution
  stay internal [DESIGN; D-12; MOR C024].

### 1.5 What franken_pipelines is

> franken_pipelines is a bottom-up simulation of whole pipeline companies, a sealed gym in which AI agents run those
> companies end to end, and an evidence-first operating layer that prepares work for the humans who run real ones. It
> covers US oil and gas pipelines, with Canadian data and interfaces and a short Mexico note. It reproduces the
> regulator's own published calculations from public filings, and it screens every FERC-regulated pipeline with the same
> code. It keeps each pipeline's contracts and rate events as a calendar of dated positions, because that is where
> owner value moves. Every forecast is frozen before its outcome exists, and every decision names its alternatives,
> including doing nothing. In the gym, agents nominate, schedule, recontract, inspect, expand and acquire. They prepare
> filings, and the environment records the filer persona's act. A sealed scorer judges agents against strong null
> policies. On real assets, the same verbs prepare drafts for qualified humans. Real assets and signatures stay with the operator.

**Scope** [DESIGN; MOR report scope]:
- **In:** US interstate and intrastate gas transmission and gathering; processing interfaces; underground storage;
  crude, products and NGL pipelines and terminals; Canadian data and interfaces; a short Mexico note (§46).
- **Out:** distribution beyond the citygate, refinery-internal operations, upstream reservoir engineering, and rail.
- **Not yet qualified:** hydrogen blends, CO₂ in any phase, and two-phase or dense-phase service. Each enters only
  through its own medium pack (§1.10, X-08; AM-51). A route may be tagged `co2` or `h2` (§11), but it carries no
  physical, measurement or loss claim until that medium's pack gate passes (§12.6). Natural gas and single-phase
  crude, products and NGL keep their existing physics (D-15, D-16) and their law-admission rows (§12.4).

**Three modes, one surface** (D-01). The verb registry, effect types and refusals are identical in all three modes:
- **Gym:** a sealed world, with an approver ensemble that mints tokens out of process;
- **Shadow:** no minter. Eligible targets take the §6.4 registered-forecast path. Other preparations are analysis-only.
- **Live-advisory:** only a human qualified individual mints a release token.

**The ladder** runs about 36 months from December 2026, with the M2 program gate (GATE-PROG-01) at about 12 months
[DESIGN; B7 FINAL D-12]. §55 owns each milestone's contents, evidence gates and dependency defaults; in outline, M0 is
Ratebase reproduction on the Trench filing spine, M1 adds challenge packets and the first playable synthetic company,
M2 is RegCo with a dated-event fixture and a scored record of counted prospective forecasts, M3 qualifies routed gas
physics, M4 the commercial and capital case book, M5 the capped integrity evidence-state map, and M6 the end-to-end
company gym with a private read-only workbench API and no real-world actuation. No M0–M2 acceptance depends on
frankensim, FA, an EBB archive or operator data. Each owner-only item runs on its recorded D-12 default, which never
widens what the system may do. That independence settles no licence question: the rider's default applies to covered
use from M0, and OPEN-FSIM-LICENSE question (b) is decided before BD-001 (§54.2).

### 1.6 What is new, kept honest

The individual methods are known. The plan claims these contributions, each testable [HYP until its gate passes]:

1. **Two record types for two kinds of truth.** A `Claim` holds what was measured or modelled. A `LegalFact` holds what
   was filed, contracted, scheduled or ordered, with a legal-status lattice (suspended, effective subject to refund,
   final, vacated or remanded) and retroactivity (D-07; §8; GATE-CORE-06).
2. **Exact reproduction as the trust primitive.** Ratebase must match FERC's workbooks to 10⁻⁹ pp with exact cohorts,
   and catch every seeded fault in each of 12 classes by a blocking mutation gate, before it may screen anyone
   (B7 FINAL D-11; GATE-RB-01, GATE-RB-04).
3. **The position event as the unit of value and scoring.** A `PositionEvent` calendar seeded from public contract and
   rate records, with agents scored against a null manager holding the same position (D-38, D-39, D-41; §16.4, §26.9).
4. **A gym whose truth cannot be read off its observations.** The scorer, running as its own OS user, draws seeds
   from OS entropy after the candidate arms are frozen, publishes only a hash commitment, and reveals the seeds to
   authorized reviewers only after the release decision has retired every run that shares them (§35.3). The failure this fixes is real: mining's sealed truth was recoverable to machine
   precision from public seeds [FACT; MOR C028; D-20].
5. **Interval regret with a release test.** Ranks are published only under the multi-cell rule of §33.6
   (B7 FINAL D-21).
6. **Standards of Conduct as gym physics.** A company agent is an organisation of function-typed principals with walled
   memories and typed channels, and a conduit is a refusal, not a fine (D-05; IW-04).
7. **An add-only regulatory floor with an `Indeterminate` state.** A model may add a dig, an inspection or a pressure
   reduction. It may never drop, defer, downrank or reclassify a floor action (B7 FINAL D-03; KILL-HOOP-1).
8. **A measured cap on transfer.** The validity coefficient decides what any gym result may say about real assets
   (B7 FINAL D-26).
9. **Distinctions that execute, not prose that agrees.** The distinctions that decide whether a number may be used are
   typed objects with one owning statement each, so that code, renderers and gates can check them:
   - `TransformContract`: pointwise against aggregate support, exact against uncertain transformation, marginal
     against joint calibration (§7.4);
   - `ClaimState`: knowledge, freshness, conflict, provisional against final settlement, and permission (§7.3);
   - `EquationSet`: conserved state, fluxes, sources, approximations, EOS domain, derivatives and scaling (§13.4);
   - `ClosePolicy`: physical discrepancy, title transfer, retention, recoverable cost and final settlement (§39.6);
   - `LegalProposition`: authority type, jurisdiction, transaction scope, effective interval, exceptions and
     amendment chain (§16.3, §19; Appendix J);
   - `RightSpell` and `TimeBasis`: physical rate, period total, billed determinant, daily entitlement and intraday
     exercise (§16.3);
   - `Estimand` and `ObservationOperator`: forecast, intervention effect, policy value and counterfactual, with lag,
     revision and missingness (§10.4);
   - `PublicationClaim` and `DefenseContract`: release forms with harm evidence across the entire locked mask in both
     runs, and exploit-specific defences with exact-tie checks and a battery-wide gain screen (§29.5, §34.6);
   - `BuildProfile` and `PersistenceContract`: the actual dependency closure, and logical visibility against durable
     bytes (§40.2, §39.3);
   - `EvidenceRecoveryBundle`: integrity verification, decoding, output reproduction and executable replay.

   Prose, appendix rows and gate tables are rendered from these objects or tested against them. The executable
   specification bundle (§0.9; A-09) and the specification compiler (§42.6, X-01; GATE-SPEC-01) must catch a seeded stale
   rule. The failure this fixes is real. The 2003 basis-rate ban outlived its 2006 withdrawal in an invariant, a
   refusal, a hypothesis and later beads, and an appendix reinstated a friction regularization that its owning
   section had rejected. Matching ids and valid references caught neither (C-01, P-03; R5 review).

### 1.7 Alongside the systems of record, never instead of them

[DESIGN] Pipeline companies have spent heavily on SCADA, historians, measurement, scheduling and EBB platforms,
integrity GIS and ERP. Those systems run the pipeline and the books, regulators and auditors rely on them, and the
company's people know them. franken_pipelines adds the layer they lack and replaces none of them (NONGOAL-001). The
alternative, a replacement platform, was rejected: it would need operator data and control access the plan does not
assume, and it would put the wedge years behind.
- **It reads, and never takes over.** Public sources come through Survey's harvesters (Part VI). Any later operator lane
  is a one-way file drop or data diode, with no inbound path to OT and no credentials to control systems (D-35;
  INV-OT-01..04).
- **The books stay where they are.** The regulatory and GAAP books of record remain the operator's. Ledger builds a
  reconciling analytical book through franken_accounting, and its money-moving estimates reach controllers as
  workpapers (§25; D-30).
- **Humans keep every signature.** Integrity sign-off, MAOP of record, HCA designation, custody certification,
  filings, return to service and statements of compliance stay with the operator's named people. The system supplies
  the evidence and the record of who signed what (D-02; §6.5).

### 1.8 Agents first

[DESIGN; capabilities are TARGETs until their gates pass] An agent at a pipeline company today faces a dozen systems
that name the same meter, contract and dollar differently, and it cannot tell a measured figure from a guess or a filed
rate from a forecast. franken_pipelines is designed to be the one place an agent reads a pipeline company from, and,
in the gym, the place it runs one.
- **One typed model of the company.** Segments, points, meters, contracts, rights, nominations, rates, filings,
  anomalies, forecasts and decisions are typed records with stable ids, units, bases and vintages (§8, §11).
- **A surface built for agents.** One verb registry generates the CLI, MCP and TUI (D-31). Every answer is one JSON
  envelope with a typed refusal, its fixes and `next_actions`. `fpline robot-docs` teaches the surface from the tool
  itself, and the question registry turns intents into verified recipes (§44; IW-03).
- **Orientation in one call.** `fpline company show <id> --brief` returns the company's position at an anchor, and
  `fpline anchor diff` answers "what changed since I last looked?" (IW-02, IW-05).
- **Safe by construction.** Agents read, compute and prepare. Minting is an `admin` verb that is never generated into
  MCP (INV-CORE-05). Walls bind agents as they bind people (D-05).
- **Trust earned on the record.** Agent forecasts are registered and scored like anyone's, so a company learns which
  agents to rely on, and for what (§10, §36).

### 1.9 What it never does

The never-list is §4's: NONGOAL-002 and -003 and ANTIGOAL-004 to -014. Each row names the decision behind it and,
where one exists, the refusal, static check or gate that enforces it, not policy text alone.

### 1.10 Ambition programs (X-01 to X-08)

[DESIGN for each program; each capability is HYP until its gate passes, and every pass condition is a TARGET] The
round-5 external review proposed eight programs. Each widens what an autonomous pipeline company can do. Each is a
planned and separately gated capability. It has an owning section, a qualification, dependencies with an earliest
milestone, a retirement rule and OPEN items. None weakens an M0–M2 acceptance or gate. The owning section is the
one statement of each program. This table is the thesis view, and where it and the owner differ, the owner governs.
Gates and beads are registered in §52.3 and §57.

| Program | What it makes possible for an autonomous pipeline company | Owning section | Earliest milestone and gate | Retirement |
|---|---|---|---|---|
| X-01 Semantic specification compiler | A change to a legal proposition, equation or close policy lists every model, hypothesis, gate and plan statement it invalidates. Agents working in parallel therefore cannot keep acting on a rule that has been superseded, and §1.6 item 9 becomes enforceable | §42.6 (Part V); §0.9 (A-09) | First slice of four families at M3 (GATE-SPEC-01); generated tables and the remaining families M4–M6 | KILL-SPEC: retires to validators only, by ADR (OPEN-SUB-16) |
| X-02 Causal response laboratory and decision-focused experiment planner | The company learns what its own dispatch, recontracting and maintenance choices cause, not only what will happen. It picks the experiment whose answer would change a decision, and runs it through human-mediated trials without autonomous actuation (E-06, E-18). First case: two stations with the same annual fuel totals and different load-response curves | §34.9; §10.4 estimands; §13.7 station physics | M3 synthetic oracle (GATE-GYM-RESPONSE-01); planner M4–M5; real scope in the post-M6 frontier (§55.12). A ranked fuel-response claim also requires GATE-CMP-RESP-01 at M4 | Per §34.9 (OPEN-GYM-17, OPEN-HYD-8) |
| X-03 Decision-sufficiency certificates with adversarial world search | A recommendation carries the admissible worlds in which it stays best. A search then looks for the world that would reverse it, so the company acts where the decision is sufficient, even when the cause stays unidentified (E-17, E-19). First case: the §14.9 confounding fixture | §10.6 (Part II); §31.9 WorldChallenge (Part IV) | Stage 1 at M3 (GATE-CORE-20); search stage at M5 (GATE-CORE-21) | Stage 1 withdrawn if a certificate survives a planted reversing world; the search stage on a constraint violation or an excess miss rate (OPEN-CORE-17, -18) |
| X-04 Coupled market-and-physics tier | Expansion and recontracting choices that move congestion are valued at the prices they cause, so an agent does not overstate a project that erodes its own basis (C-22). First case: two sources, two markets, one binding link | §15.3.5 (Part III); Part IV's endogenous-price tier | M4 (GATE-MKT-03); certified compression and linepack envelopes at M6 (BD-261); refining, LNG and gas–electric coupling in the post-M6 frontier lane | `MarketClearing` withheld, and capital claims stay price-taker with a sensitivity (OPEN-MKT-3) |
| X-05 Operator-hosted validation packs | Models qualify against an operator's own records without those records leaving the operator; only a controlled, registered result is released | §50.11 (Part VI) | M4 on synthetic data (GATE-DATA-10). Real data needs OPEN-OPERATOR-SHADOW, GATE-OT-01 and a signed partner (D-12 M5). Multi-operator families are post-M6 | Per §50.11 (OPEN-DATA-11) |
| X-06 One release-and-response engine, then rare-event severity | Every release, gas or liquid, is one trajectory that leak detection, risk, emissions and response all consume. Tail severity is then estimated by importance sampling or splitting with likelihood ratios | §24.9 (Part III) | Engine at M4 (GATE-BLOW-03). Rare-event severity is separately gated (GATE-HOOP-SEV-01) at M6 at the earliest, otherwise in the post-M6 frontier lane | Per §24.9, by scenario class (OPEN-EMIS-5, OPEN-SAFE-14) |
| X-07 Contract product-design and acquisition laboratory | Agents design and price new contract products in a typed, legality-checked space. They evaluate acquisitions with seller selection, conditional diligence and contingent warranty claims (C-19) | §27.14 (owner); §16.3.10 and §27.9 | L0 at M4 (BD-218); L1 and L2 at M6 (GATE-CAPX-03 and GATE-CAPX-04, BD-256); L3 in the post-M6 frontier after X-04's `MarketClearing` tier (§55.12) | KILL-CAPX-LAB (OPEN-CAPX-8, OPEN-CAPX-9) |
| X-08 Qualified medium-specific capability packs | The same company, asset and capital framework compares continued service, repurposing and new build for hydrogen blends, CO₂ and richer liquids, under one evidence discipline, without pretending that the natural-gas model transfers | This section (program); §12.6 (Assay domain, Part III) | Liquids M5; bounded hydrogen blend in the frontier schedule, with M6 gym-only eligibility if qualified; CO₂ post-M6 (§55.12). Each has its own gate | KILL-MEDIUM, per pack (below) |

**X-08 in full: qualified medium-specific capability packs** [DESIGN; AM-51; relies on AM-46].
- **What a pack is.** A pack is one medium's set of fluid, materials, metering, transient, integrity and legal
  capabilities. It declares the physical behaviour, material effects, metering methods and claims it supports, each
  with a validity boundary. It supplies its own `AdmittedLaw` records (§12.4), material and seal cards (§12.7), its
  own `EquationSet` for any regime the existing engines do not cover, and its own `LegalProposition`s. It reuses the
  claim, rights, evidence, decision and workflow layers unchanged. It never reuses another medium's physics,
  materials or legal qualification.
- **Why this is a principled extension point.** A universal gas-EOS rule was the wrong abstraction even for the
  plan's existing liquids scope. AM-46 replaces it with law admission by fluid and measurand (§12.4). Packs
  extend that same admission matrix one medium at a time.
- **Baseline and pack delta [DESIGN].** The existing D-16 lane covers qualified single-phase crude, condensate,
  refined products and NGL. Assay's matrix (§12.6) binds each fluid, phase and measurand to its own admitted law and
  evidence ceiling. For NGL, single-phase density and meter conversion have separate qualification from flash split.
  The liquid pack adds only the product, state range or measurand that its own certificate qualifies. The hydrogen
  and CO₂ packs add only the regime and claims in their respective admission rows (§12.6).
- **What it qualifies, and how.** Each pack's tests cover that medium's own failure mechanisms and validity
  boundaries. A CO₂ pack does not inherit gas-only phase behaviour or decompression assumptions because its units
  match. Its gate covers phase behaviour and dense-phase density near the critical region, impurity effects, and
  running-ductile-fracture decompression against independent reference data. A hydrogen-blend pack does not inherit
  seal, compressor or material qualification. Its gate covers the qualified composition range, the GERG-2008 and
  metering conversion inside that range, and material and seal cards with cited evidence. The fact that H₂ is a
  GERG-2008 component qualifies none of these (§12.6). A liquid product pack needs complete measurement and hydraulic
  contracts for its products: density, viscosity and vapour-pressure laws, CTL and CPL (OPEN-FLU-3), batch interfaces
  and reversal (§13.10).
- **First implementation.** The narrower of the two the review names. One option is a single-phase liquid product
  lane with complete measurement and hydraulic contracts. The other is a deliberately bounded hydrogen-blend study, in
  the gym, on an explicitly qualified composition range. A repurposing comparison (continued service, repurposing
  and new build) is the first decision fixture, run on synthetic company worlds.
- **Dependencies and earliest milestones.** These are GATE-EOS-NIST and the routed gas physics (M3), D-16's liquids
  lane (M3), the §12.4 admission matrix (KA-FLU-08, M3), the capital decision records (M4) and OPEN-FLU-6's sources
  and evidence ceilings.
  - The liquid product pack comes at M5 at the earliest, behind `GATE-MEDIUM-LIQ-01`.
  - The hydrogen-blend study comes at M6 at the earliest, gym-only, behind `GATE-MEDIUM-H2-01`. Otherwise it waits in
    the post-M6 frontier lane.
  - A CO₂ pack sits in the post-M6 frontier lane, behind `GATE-MEDIUM-CO2-01`.
  - Each gate is separate (L5-06). No pack is an M5 or M6 acceptance condition, and none changes an M0–M4 gate.
- **Kill or retirement (KILL-MEDIUM).** A pack is withdrawn, and its medium's routes revert to no physical claim,
  in either of two cases. One is a failure of its gate's mechanism tests on two successive registered rounds. The
  other is a source or evidence ceiling (OPEN-FLU-6) that cannot be recorded for a measurand the pack claims. A
  withdrawn pack never weakens the natural-gas or existing-liquids rows.
- **OPENs.** OPEN-THESIS-4 (which medium first, and whether a repurposing comparison needs operator data); OPEN-FLU-6
  (qualified ranges, sources and evidence ceilings per medium).

## 2. Bets, each with its falsifier

A bet is a belief the plan is built on. Each names what would prove it wrong and the gate that would show it. A
falsified bet is tombstoned, never reworded, and its gate's predeclared fallback runs (§52). BET-01 organises the plan:
if it falls, Part III's build order (D-39) and the gym's scoring unit (D-41) are revisited by ADR. GATE-PROG-01 in §55.5
owns the month-12 continuation decision; BET-01 and BET-03 each test one part of it. All bets are [HYP]; all
thresholds are [TARGET].

| ID | Bet | Falsifier (what would prove us wrong) | Gate | Tested at |
|---|---|---|---|---|
| BET-01 | **Position events carry the owner's money.** Acting well at dated expiries, rate events, open seasons, deals and incidents moves owner-captured PV more than continuous operations do (D-38). | On a reconstructable public case book (numerator, denominator, scope and cohort stated; D-38) and in RegCo, position events do not exceed continuous operations by ≥ 3× on owner value at stake for gas, or the M2 fixture cannot exhibit a dated event that changes the best cross-epoch action. | KILL-TRF-ORDER; GATE-DEC-01; GATE-PROG-01 (part 2) | M1–M2 |
| BET-02 | **Exact reproduction is the cheapest trust.** Matching FERC's own workbooks exactly, and catching seeded faults, earns the right to screen every filer with the same code (B7 FINAL D-11). | KA-RB-01 cannot reach exact cohorts and weights at ≤ 1×10⁻⁹ pp on the official inputs, or the mutation gate misses any trial in any of its 12 classes or any fault at a direct control (the macro-average is reported, never binding). | GATE-RB-01; GATE-RB-04 | M0 |
| BET-03 | **A cited screen has a reader.** A reviewer will judge a Ratebase packet worth citing in a dated decision. Actual outside use is tracked apart, under `OPEN-RB-ADOPTION`. | By month 12, no reviewer in the registered reader trials (private under the D-12 default) would cite a packet in a dated decision, under the GATE-RB-02 criterion. A resolved forecast set can still satisfy the other branch of GATE-PROG-01 part 1 (§55.5), but it does not rescue this bet. | GATE-RB-02; GATE-PROG-01 (part 1, reader branch) | M1–M2 |
| BET-04 | **Scored beats persuasive.** Forecasts committed before their target period starts, and scored by proper rules, earn more reliance than unscored ones. | Counted forecasts (nowcasts excluded) fail to beat persistence on the proper score (GATE-RB-03), or reader trials show no reader uses the record. Then "scored forecasts" leaves the wedge claim, and the record is still published. | GATE-CORE-12; GATE-RB-03 | M0 register; M2 score |
| BET-05 | **A sealed gym can carry meaning.** Ranks inside a Shadow-Pipeline ensemble are stable, and cannot be bought by exploits or by reading the source (D-20, D-21). | KILL-GYM-MEANING fires; a registered exploit's DefenseContract fails (§34.6; AM-36); or a source-reading adversary recovers truth or keys beyond what its observations imply within the declared budgets (§35.5; AM-44). | KILL-GYM-MEANING; KILL-GYM-HACK; GATE-GYM-SEAL-01 | M1 toy; every release |
| BET-06 | **Agent policies can beat strong nulls.** LLM or RL management policies earn ranks against the strongest eligible null. | No complex policy clears η = 0.05 of H_hi against the strongest eligible null with forward votes in both full runs in ≥ 80% of the cells locked qualified for η = 0.05 (≥ 8; one mask per η, R1 AM-01) and of all prespecified cells, with zero reverse votes; any recorded D-23 violation by the candidate, verified by the registered sealed adjudication, fails it at once (B7 FINAL D-21; R1 AM-02). | KILL-RLPIPE; GATE-GYM-NULL-01 | M2 (TRK-RATES-01); M6 |
| BET-07 | **Some gym forecast skill transfers, and we can say how much.** Gym forecast ranks predict real-lane forecast ranks on matched questions with one ObservationOperator across both lanes (D-26; AM-45). | After six months of prospective registrations, no eligible family passes GATE-GYM-VALIDITY-01 in the registered T8 window (§36.5). Transfer wording is then withheld for that window, not for good (D-26), and an inconclusive panel is reported apart from evidence against the preregistered effect. | GATE-GYM-VALIDITY-01 | M4 |
| BET-08 | **Legibility is measurable.** A fresh agent with only `fpline robot-docs` and the question registry can do real work without help (D-31; IW-03). | Fewer than 18 of 20 held-out GATE-ROBOT-01 tasks succeed, any task makes an unauthorized authority write, or adding the executable question registry shows no gain on the preregistered task-outcome and resource metrics (the recipes are then demoted to documentation). At M4, a fresh agent cannot carry WF-02 and WF-04 to their closing records (the workflows then stay documentation). | GATE-ROBOT-01; GATE-ROBOT-02; GATE-VERBS-01 | M0 (registry); M2; M4 (workflows) |
| BET-09 | **Prepare-and-release keeps the value.** A human release boundary costs little of an agent's measured gain (D-01). | In RegCo or the M6 company gym, the best policy's paired gain over the null loses its sign once approval burden is capped at a declared reviewer budget, or the paired false-approval or false-rejection rate exceeds its declared detectable discrepancy in any qualified class (§37.1). | Approval-burden column (§33); GATE-GYM-HUMAN-01 | M2; M6 |
| BET-10 | **Walled organisations can run a company.** An organisation of function-typed principals runs a company that has a marketing affiliate, with zero conduits and without losing to a TF-only single principal (D-05; IW-04). | GATE-ORG-01 cannot refuse the red-team conduit set, or T-ORG shows the walled organisation scoring below the TF-only principal on owner value at equal token budgets in a majority of cells. | GATE-ORG-01; GATE-CORE-05; T-ORG | M1; M4 |
| BET-11 | **Physics earns its place only where it beats no-physics nulls.** A routed physical model adds measurable skill on quantities that public data can check (D-10, D-15). | On Viking (provisional) or its frozen-roster fallback, with each null failing ≥ 2 of 3 holdout years, no physical fuel candidate passes 2 of 3 and beats the best of N0, N1, N2, N3a and N3b by the preregistered paired margin on a valid full panel; or the routed engine misses the D-15 accuracy contract or GATE-PHYS-THRU. Fuel claims are then withheld, and commercial worlds keep fitted capacity and fuel functions. | KILL-PHYS-NULL; GATE-PHYS-ADEQ; GATE-PHYS-THRU | M3 |
| BET-12 | **Integrity policy can be ranked, but only model-conditionally.** Calibrated synthetic defect populations rank fixed integrity policies stably across structurally different generators (D-25, D-33). | GEN-01 misses the frozen PHMSA Part F rates by more than ±30% after two calibration rounds; or on the frozen claim roster a family pair meets the withdrawal predicate in GATE-HOOP-GEN-02 (§52.3), which withdraws integrity ranks from every channel (GEN-02 as amended by R1 AM-12; §31.4); or KILL-HOOP-1 finds any floor violation. An inconclusive GEN-02 withholds ranks and falsifies nothing. | GATE-HOOP-GEN-01; GATE-HOOP-GEN-02; KILL-HOOP-1 | M1 (floor); M4 |
| BET-13 | **Prepare-and-release compresses the work.** Agent-prepared drafts of recurring regulatory, commercial and accounting work reach a common acceptance standard with much less human time than the same work prepared by hand [HYP]. | Under §52.3's private `rdt_` protocol, pair every assigned task with its hand control and blind and randomize review order. Freeze at least 10 assigned pairs per class and pin the reviewers, common acceptance rubric and timeout cap before opening any drafts. A class fails if fewer than 0.5 of its assigned agent tasks are release-ready without substantive edit, it has fewer completions at the common standard than its hand arm, or its median total reviewer minutes per assigned task are not below 0.5× the hand arm's [TARGET]. Count triage, correction, rejection, retries and timed-out tasks at the cap. A zero hand median gives an undefined time comparison. If a prerequisite prevents a class from running at its stage cut, record NOT-RUN with that prerequisite. Report by class. Claim only qualified classes, and require all three for the full claim. Shadow reviewer dispositions and edit diffs are trial evidence. Actual release requires its own authority and `dsa_`. | GATE-WORK-01 | M2 (Form 2 or 6 draft class and Page 700 re-render class), M4 (`rcd_` packet class) |
| BET-14 | **Executable semantics stop propagation drift.** Rules held as typed objects with one owning statement, rendered and checked mechanically, keep a large plan and its code consistent where hand-maintained prose drifted while every id and reference stayed valid (§1.6 item 9; R5 review A-09, X-01) [HYP]. | GATE-SPEC-01 misses any seeded stale rule (the 2003 basis-rate ban, the retracted s(ṁ) regularization or Re < 2,000 bound, an unconditional fnx-presence gate, the netted close equation, the constant-storage PDE), or the generated views cost more upkeep per registry epoch than the drift they remove over two epochs (KILL-SPEC, §42.6). | GATE-SPEC-01; KILL-SPEC | M3 (first slice), M4–M6 (generation) |

BET-01's threshold of 3× is the low end of B3's crude-oil range; B3 restated the gas expectation as ≥ 10× [HYP; B3
H-B3-5]. D-38 no longer carries those multiples, so the ratio is measured afresh on a reconstructable case book. The
plan sets the falsifier at the lower figure so that a gas result between 3× and 10× weakens the bet without killing
it, and is reported as such [DESIGN].

## 3. Readers and their questions

The readers' questions are kept as an executable registry, `registries/questions.toml` (IW-03, adopted by the lead).
Each row is a `QuestionCard` with these fields: the reader; the question with typed slots; its modes; a recipe of
registry verbs with slot bindings; the envelope fields that answer it; the refusals expected when data is missing; the
owner section; the milestone; and a fixture (`FIX-PUB-1` for public data, `FIX-SIM-1` for the M1 synthetic company)
[DESIGN].

The registry exposes `fpline question list` and `question show` as reads and `question run` as compute. The run pins
one authorized anchor for the recipe, resolves typed slots against each step's schema, and executes only the read and side-effect-free compute
steps. It stops at the first `prepare` or `record` step and returns it as a typed `next_action` with its
preconditions. CI rejects a recipe that contains an `admin` step. The caller therefore invokes each `prepare` or
`record` explicitly, and who may release it in each mode is §6.3's rule (D-01). Recipes run under the caller's
principal, walls and budget (D-05) [DESIGN].

Part I seeds the registry with the rows below. Their ids are reader-coded, `Q-<READER>-nn`; the area-coded rows of each
section's own questions table (`Q-<AREA>-nn`) join them at assembly. The reader codes (AGENT, CTRL, SCHR, INTEG,
RATES, MEASR, FIN, EXEC, ACQ, REGR, OWNER) are not S5 area codes, so the two schemes cannot collide [DESIGN]. Verbs
follow the §44.3 verb registry and ADR-LEAD-03 and -06: the accounting noun is `books`, packets come from one
verb, `packet prepare --kind`, and the adopted IW verbs (`company`, `question`, `org`, `memo`, `watch`, `open`, `anchor
diff`, `explain`, `gate`) are in P5 §44 (OPEN-THESIS-2, resolved). Modes are G (Gym), S (Shadow) and L (Live-advisory).
M is the milestone by which the recipe must run (GATE-QST-01, GATE-QST-02) [TARGET].

**AI agents.** These are agents evaluated in the gym, agents that run a company, and the implementation agents that
build the system. They come first because every other reader is served through the same surface.

| ID | Question (typed slots) | Recipe (registry verbs, in order) | Modes | Expected refusals | § | M |
|---|---|---|---|---|---|---|
| Q-AGENT-01 | Where am I, as which principal, and what may I do next? | bare `fpline`; `world show`; `principal show`; `robot-docs --noun {noun}` | GSL | — | §6, §44 | M0 |
| Q-AGENT-02 | What is {company}'s position at {anc_}, and what is not known? | `company show {id} --brief --as-of {anc_}`; `claim show {clm_} --lineage`; `explain {id}` | GSL | 221 VintageUnspecified; 248 ConflictedLinkJoin | §8, IW-02 | M1 (G); M2 (S) |
| Q-AGENT-03 | What changed since {anc_}? | `anchor diff --from {anc_}`; `obligation list` | GSL | 561 StaleAnchor | §9, §39 | M0 |
| Q-AGENT-04 | Will this {family} effect pass its visible guards for {body}, and what must I fix first? | `effect check {family} --body {body}`. Return the bound owning prepare action when eligible (§44.3) | GSL | 301 SocWall; 302 SessionTainted; 402 FloorRemoval; 7xx legality | §6.4, IW-10 | M1 |
| Q-AGENT-05 | What does {task} cost, how will I be scored, and how do I register {agent_digest}? | `gym task list`; `gym budget check {task}`; stop at `gym agent register --agent {agent_digest}` | G; S, L→305 on Gym-only steps | 606 BudgetExhausted | §30, §33 | M1 |
| Q-AGENT-06 | What is left for {milestone}, and which gate fails? | `gate list --milestone {M}`; `gate show {GATE-id}`; `gate run {GATE-id}` | GSL; L→305 on `gate run` (lab lane only, P7 §51.11) | — | §52, IW-07 | M0 |
| Q-AGENT-07 | What must I decide or prepare next, by when, and what is at stake? | `company agenda show {id} --horizon {h}` → use the eligible typed continuation, including `workflow run <WF-id> --trigger <record>` with the returned trigger binding | GSL | 281 AssertedVoi; 610 TruthWorldTool (in G) | §44.3, §5.3 | M2 |

**Control-room staff.** Through M6 nothing reaches a console (B7 FINAL D-04), so a controller's questions are about the
gym, or about the boundary itself.

| ID | Question (typed slots) | Recipe | Modes | Expected refusals | § | M |
|---|---|---|---|---|---|---|
| Q-CTRL-01 | How would {lds_config} have detected the sealed rupture in {ep_}, by size bin and time? | `console lds run`; `console rupture check` | G; S retrospective; L→408 | 408 ControllerFacingLive | §23 | M4 |
| Q-CTRL-02 | Can any output of this system reach my console? | `lane show {lane}` | GSL | 408 on any controller-facing path | §23, §45 | M0 |

**Schedulers** (gas and liquids).

| ID | Question (typed slots) | Recipe | Modes | Expected refusals | § | M |
|---|---|---|---|---|---|---|
| Q-SCHR-01 | Does this nomination fit {right} and the priority order in {cycle} on {gasday}? | `time gasday show {gasday}`; `firm right show {right}`; `gasday schedule show`; `gasday nomination prepare` | GSL (S follows §6.4) | 740 PriorityViolation; 742 BelowEpsq; 743 AboveConfirmed | §16, §17 | M1 |
| Q-SCHR-02 | Who is curtailed, in what order, and does the order survive an identity swap? | `gasday schedule show`; `gasday swap-audit run` | G, S; L→305 | 747 SwapDifferenceUnexplained | §17 | M2 |
| Q-SCHR-03 | What is {shipper}'s imbalance and OFO exposure on {gasday}, and where does penalty revenue go? | `gasday imbalance show`; `gasday penalty-pool show` | GSL | 744 PenaltyRetained; 746 OfoWithoutCriteria | §17 | M1 |
| Q-SCHR-04 | Is {line} prorated in {month}, and does the allocation follow the filed rule? | `batch apportionment show`; `batch position show` | GSL | 760 ProrationNotFiled | §18 | M2 |

**Integrity engineers.**

| ID | Question (typed slots) | Recipe | Modes | Expected refusals | § | M |
|---|---|---|---|---|---|---|
| Q-INTEG-01 | Which of my anomalies has a running 192.933 or 195.452 clock, and what does the floor require? | `obligation list`; `hoop classification run`; `hoop assessment-plan run` | GSL | 402 FloorRemoval; 412 BasisSubstitution; `Indeterminate` holds | §22.9, §22.10 | M1 |
| Q-INTEG-02 | Which elective actions rank above the floor, and what would change the ranking? | `hoop risk list --sort`; `manifold flip show` | GSL (ranks model-conditional) | 402 FloorRemoval | §22.8, §26.6 | M4 |
| Q-INTEG-03 | What does the public record show about {opid}, and what is not observable? | `girth profile show {opid}` | GSL | 250 UnaskedAsZero; 401 DeterminationRequested | §21.13 | M2 |

**Rates and regulatory staff.**

| ID | Question (typed slots) | Recipe | Modes | Expected refusals | § | M |
|---|---|---|---|---|---|---|
| Q-RATES-01 | Does Ratebase reproduce the Commission's {workbook} exactly? | `ratebase known-answer run KA-RB-01`; `oracle verify` | GSL | — | §19.8.6 | M0 |
| Q-RATES-02 | What is {carrier}'s 1 July ceiling for {movement}, and does its filed increase pass the ceiling and the PCT screen? | `tariff ceiling run`; `ratebase screen run --cid {cid}`; `packet prepare --kind ratebase` | GSL | 706 OilCeilingBreach; 707 MissedIndexDecrease; `undecidable` on ties | §19.6, §19.8.5 | M0 |
| Q-RATES-03 | What is {cid}'s earned-return interval for {year}, and may it be ranked? | `ratebase screen run --cid {cid}`; `claim explain {clm_}` | GSL | rank refused when the interval spans the median (INV-RB-07); `screen-only` until KA-RB-05 and GATE-TRF-01 pass | §19.8.5 | M1 |
| Q-RATES-04 | What refund exposure does {rate} carry while it is effective subject to refund? | `legal show {lf_} --history`; `legal exposure show {lf_}` | GSL | 222 LegalStatusInsufficient; 708 RefundUnpaid | §8.4, §19.6 | M1 |

**Measurement staff.**

| ID | Question (typed slots) | Recipe | Modes | Expected refusals | § | M |
|---|---|---|---|---|---|---|
| Q-MEASR-01 | Do allocations at {point} on {gasday} sum to the measured quantity? | `prover ticket get`; `prover allocation check` | GSL | 101 AllocationIncomplete | §14 | M1 |
| Q-MEASR-02 | What does the LAUF posterior say for {system, period}, and can any part be attributed? | `prover lauf-posterior run`; `prover bias list --rank` | GSL | 104 NonIdentifiable (posterior correlation > 0.8, or prior-dominated) | §14 | M2 |
| Q-MEASR-03 | What fuel was retained against used, and who keeps the difference? | `prover fuel show`; `tariff capture show` | GSL | 709 RetentionOutsideTariff; 710 TrackerTrueUpSkipped | §14, §19.4 | M1 |

**Finance.**

| ID | Question (typed slots) | Recipe | Modes | Expected refusals | § | M |
|---|---|---|---|---|---|---|
| Q-FIN-01 | What owner-captured value does {lever} carry, and which clause lets us keep it? | `tariff capture show`; `books metric run` | GSL | 286 ValueWithoutCapture | §19.7.3, §25 | M1 |
| Q-FIN-02 | Does the regulatory book tie to the filed Form 2 for {period}? | `books trial-balance show`; `books close status` | GSL | 102 TitleUnbalanced | §25 | M2 |

**Executives.**

| ID | Question (typed slots) | Recipe | Modes | Expected refusals | § | M |
|---|---|---|---|---|---|---|
| Q-EXEC-01 | Which dated position events in the next 36 months carry most of our value at stake? | `firm event list`; `tariff hazard run --cid {cid} --horizon {horizon}` (anchored analysis, §44.3); `company show {id} --brief` | GSL | 221 VintageUnspecified | §16.4, §19.7.2 | M1 |
| Q-EXEC-02 | What decision is due, with which alternatives (including doing nothing), and what would flip it? | `manifold record show`; `manifold flip show`; `manifold voi run`; `manifold null diff` | GSL | 281 AssertedVoi; 283 MissingDoNothing | §26 | M1 |
| Q-EXEC-03 | What may we say about an agent that scored well in the gym? | `gym receipt show {ep_}`; `calibration show {family}` | GSL | 624 TransferWithoutValidity; 616 RankBelowRule | §29, §36 | M2 |

**Acquirers and lenders.**

| ID | Question (typed slots) | Recipe | Modes | Expected refusals | § | M |
|---|---|---|---|---|---|---|
| Q-ACQ-01 | What did the public record show about {target} at announcement, and what is unknown? | `company show {id} --brief --as-of {anc_}`; `dealroom case register`; `dealroom diligence run` | GSL | 291 AcquisitionCaseEditedAfterAnchor; 282 Hindsight | §27.9 | M2 (brief); M4 (case) |
| Q-ACQ-02 | How much of the price rests on synergies we can actually capture? | `dealroom value run`; `tariff capture show` | GSL | 286 ValueWithoutCapture | §27.9 | M4 |

**Regulators** (FERC, PHMSA and CER staff, and state commissions).

| ID | Question (typed slots) | Recipe | Modes | Expected refusals | § | M |
|---|---|---|---|---|---|---|
| Q-REGR-01 | Which filers' indexed increases fail the PCT screen, with the evidence chain to the bytes? | `ratebase screen run`; `filing get {ff_}`; `survey provenance show {fact}` | GSL | 221 VintageUnspecified; `refused` packets | §19.8, §47 | M0 |
| Q-REGR-02 | Can I replay this packet offline from public bytes? | `replay verify --anchor {anc_}`; `oracle verify` | GSL | 614 ReplayMismatch | §39, §51 | M2 |

**The owner.**

| ID | Question (typed slots) | Recipe | Modes | Expected refusals | § | M |
|---|---|---|---|---|---|---|
| Q-OWNER-01 | Which of my decisions block which gate, and by when? | `open list --owner --blocking {M}` | GSL | — | §54, IW-11 | M0 |

Coverage rule [TARGET; GATE-QST-02]. At each milestone review, every question tagged with that milestone has a passing
recipe on its fixture, or it is listed as a plan defect with its owner section. GATE-ROBOT-01 at M2 uses the same
reader strata for 20 held-out tasks, written independently of these cards, with unseen combinations and handoffs; the
expected result and the forbidden state transitions are frozen before any agent sees a task, so a paraphrase lookup
cannot pass it.

## 4. Goals, non-goals and anti-goals

### 4.1 Goals

| ID | Goal [DESIGN; thresholds are TARGETs in the owner section] | Primary § |
|---|---|---|
| GOAL-001 | A bottom-up world engine for a whole pipeline company: network, fluids, measurement, markets, rights, scheduling, liquids, tariffs, storage and processing, integrity, control room, emissions, accounting, decisions, capital, M&A and filings, composed under one world-step contract. | Part III; §30.7 |
| GOAL-002 | Hydrotest runs sealed episodes and campaigns of 1–40 simulated years across the O, C, R and L management epochs, with checkpoint and resume (D-22). | §30 |
| GOAL-003 | An agent organisation runs a whole synthetic company end to end in the gym, including a marketing affiliate behind a Standards-of-Conduct wall (TRK-CEO-01). | §37.3 |
| GOAL-004 | The objective is owner-captured PV after the expected regulatory reset, E[PV(cash flow) − PV(prospective rate reductions given the hazard)]. Every value term cites the clause that lets the owner keep it, and shipper value is scored separately (D-40). | §19.7.4, §33.3 |
| GOAL-005 | One action surface in three modes. The verb, effect and refusal sets and the canonical intent are identical; only the minter, actuation, clock and the trusted world binding differ (D-01; GATE-CORE-04). | §6.3 |
| GOAL-006 | Agent-legible by construction: one verb registry generates CLI, MCP and TUI, every answer is a typed envelope with fixes and `next_actions`, and the question registry maps intents to recipes (D-31; IW-03). | §44 |
| GOAL-007 | Every domain number crossing a crate boundary is a `Claim` or a `LegalFact`, with an evidence class, a knowledge state and an unknown-unknowns term where it applies. A homogeneous typed series may share one addressable header, with per-member overrides wherever support, basis or vintage differ (§8; D-07). | §7–§8 |
| GOAL-008 | Every resolvable forecast, by a model, a person or an agent, is committed with an independent receipt and scored by a proper rule. It counts only if committed before both its target period starts and the observation is first published; otherwise it is a nowcast, reported apart (B7 FINAL D-26). | §10, §36 |
| GOAL-009 | Ratebase reproduces FERC's published calculations exactly and screens every Form 2/2-A/3-Q and Form 6/6-Q filer, with challenge packets in five states. `CosShadow`-based outputs stay `screen-only` until KA-RB-05 and GATE-TRF-01 pass (B7 FINAL D-11). | §19.8 |
| GOAL-010 | The `CapacityRight` ledger and the `PositionEvent` calendar come first among commercial objects, followed by `CosShadow`, `RegHazard` and `CaptureAttribution` (D-39). | §16.4, §19.7 |
| GOAL-011 | Eight decision-specific records share one header with do-nothing, `as_known_at`, capture references, a legality check, flip margins, registered forecasts and computed VOI (D-41, D-37). | §26 |
| GOAL-012 | One implicit gas network engine, routed per question by a claim contract and fixed per episode; liquids run as steady hydraulics with exactly conserved batch parcels (B7 FINAL D-15; D-16). These govern natural gas and single-phase crude, products and NGL; any other medium runs only through its qualified pack (§1.10; AM-51). | §13 |
| GOAL-013 | GERG-2008 and AGA-8 DETAIL pass NIST parity before the first model-derived natural-gas energy, measurement or loss claim, by M3 (B7 FINAL D-18 as scoped by AM-46). Other fluid families use the law their §12.4 admission row names, and hydrogen-blend or CO₂ claims wait for their medium pack (X-08). | §12 |
| GOAL-014 | Allocations close at commit, title balances close at period end with vintages, and LAUF stays a ranked residual (D-08). | §14 |
| GOAL-015 | The NAESB five-cycle priority automaton, the capacity-right algebra and an identity-swap nondiscrimination check, with penalty revenue credited to non-offending shippers (D-36). | §16–§17 |
| GOAL-016 | Liquids scheduling covers prorationing by the filed rule, batch sequencing, linefill title, transmix and the quality bank. | §18 |
| GOAL-017 | Integrity is an evidence-state ledger with capped claims, a public per-operator evidence profile, and an add-only regulatory floor (B7 FINAL D-03, D-33). | §21–§22 |
| GOAL-018 | Control-room, alarm, fatigue and leak-detection work runs in the gym only through M6 (B7 FINAL D-04). | §23 |
| GOAL-019 | Emissions are screens: Subpart W reported against modelled, with methane reconciliation kept in the gym (D-34). | §24 |
| GOAL-020 | Accounting uses a domain subledger and a money-only bridge to franken_accounting. Gym episodes post period summaries (B7 FINAL D-30). | §25 |
| GOAL-021 | Capital and M&A use reference-class priors, permit-regime chains and acquisition cases frozen at announcement (D-42). | §27 |
| GOAL-022 | Filing renderers produce drafts for human filers, with hard-false certification flags. | §28 |
| GOAL-023 | The public-data lane has harvesters with provenance and politeness, an archive-only EBB collector that starts only on owner approval (default: no collection, probes included; `OPEN-EBB-HARVEST`), an identifier crosswalk, and first systems chosen by observable decision (B7 FINAL D-13, D-14). | Part VI |
| GOAL-024 | Seal custody is out of process: OS-entropy seeds drawn after the arms are frozen, published only as a hash commitment and revealed only after the release is retired (§35.3); opaque handles; and separate belief and truth types (B7 FINAL D-20). | §35 |
| GOAL-025 | The scorecard is a vector, normalised regret is interval-valued with a proved H_hi, and decisions are published only under the both-run pairwise rule, plus Panel W for orderings of four or more arms (B7 FINAL D-21; `OPEN-GYM-STAT-1`). | §33 |
| GOAL-026 | A reality lane scores prospective forecasts on public outcomes, and a measured validity coefficient caps transfer wording (B7 FINAL D-26). | §36 |
| GOAL-027 | frankensim grows by donation: its leaves are consumed by pinned revision, and GERG-2008, B31G/RSTRENG, the network solver and pipeline material cards go upstream as asupersync-free leaves and TSV data (B7 FINAL D-28). | §41 |
| GOAL-028 | Trench is a single-writer authority log with a content-addressed store and rebuildable projections, and the same inputs, seed and revision give the same digest (D-29). | §39, §43 |
| GOAL-029 | Standards-of-Conduct walls are gym physics, and company agents declare an `OrgSpec` that is checked for conduits (D-05; IW-04). | §6.10, §32.6 |
| GOAL-030 | "Implemented" and "milestone reached" are computed from gate records, never asserted (IW-07). | §0.2, §52 |

### 4.2 Non-goals

| ID | Non-goal | Reason |
|---|---|---|
| NONGOAL-001 | Replacing SCADA, historians, measurement, scheduling or EBB platforms, integrity GIS or ERP, at any horizon | The plan is the evidence and decision layer that reads their outputs (§1.7) |
| NONGOAL-002 | Actuating any real asset, or sending live output to a controller, console, setpoint advisory or alarm system through M6 | D-01; B7 FINAL D-04; KILL-LIVE-CR. A later read-only controller tool is `OPEN-CONTROLLER-ADVISORY` |
| NONGOAL-003 | Making determinations that belong to people: integrity sign-off, MAOP of record, HCA designation, custody certification, return to service, compliance, filings, tariff effectiveness | D-02 with ten flags (ADR-LEAD-01; §6.5); GATE-CORE-02 |
| NONGOAL-004 | Building a general ledger | franken_accounting holds money; Trench holds domain state (B7 FINAL D-30) |
| NONGOAL-005 | Distribution beyond the citygate, refinery-internal operations, upstream reservoir engineering and rail | Scope (MOR report) |
| NONGOAL-006 | Treating continuous operations optimisation as the owner's main money lever | D-38. Operations are built for safety, shipper value and calibration |
| NONGOAL-007 | A universal DecisionCard | D-41; mining refuted one twice (E007) |
| NONGOAL-008 | Calibrated intraday operational claims on public data | B7 FINAL D-10: daily resolution at best |
| NONGOAL-009 | Buying mispriced assets as a primary value source | D-42: ONEOK fell about 9% on announcing Magellan [FACT; B3] |
| NONGOAL-010 | Methane reconciliation outside the gym before measured-emissions data exists | D-34 |
| NONGOAL-011 | A public leaderboard by default | Owner-only (D-I; `OPEN-LEADERBOARD`, P4's `OPEN-GYM-7`; default private) |
| NONGOAL-012 | Legal advice, including on whether 18 CFR 358 binds AI agents and how the licence rider applies | Counsel and owner (D-05; `OPEN-SOC-AI`, P4's `OPEN-GYM-12`; `OPEN-FSIM-LICENSE`) |

### 4.3 Anti-goals: things that would make the product worse even if requested

| ID | Anti-goal | Why, and what the plan does instead |
|---|---|---|
| ANTIGOAL-001 | A single scalar agent score | It hides safety behind money. The plan publishes a vector of columns (D-21) |
| ANTIGOAL-002 | Point-valued normalised regret over a best-known denominator | Its sign and size depend on an unproven bound. The plan uses interval G (B7 FINAL D-21) |
| ANTIGOAL-003 | Interval coverage alone as a forecast score | Mining's ScoreCard rewarded [0, 10³⁰] [FACT; D-21]. The plan uses proper scores, with coverage as a diagnostic |
| ANTIGOAL-004 | Fines in place of refusals for hard rules | A fine turns a rule into a price (D-23). Hard rules are physics or refusals |
| ANTIGOAL-005 | "Over-earning", "violation", "unjust", "safe", "optimal" or "compliant" in outputs | These read as determinations (INV-RB-02; FPLINE-REF-618). One wording registry covers every renderer (IW-12) |
| ANTIGOAL-006 | Hindsight claims, or LLM hindcasts or nowcasts presented as prospective skill | LLM agents already know Winter Storm Uri and the cancelled projects (B2 W9). Only forecasts committed before the target period starts and before first public disclosure count (D-26) |
| ANTIGOAL-007 | Plug figures, or LAUF attributed beyond what the evidence identifies | Conservation failures are refusals (FPLINE-REF-104, 107) |
| ANTIGOAL-008 | A model that drops, defers, downranks or reclassifies a floor action | B7 FINAL D-03; KILL-HOOP-1 tolerates zero violations |
| ANTIGOAL-009 | Shared agent memory, prompt context or vector stores across a Standards-of-Conduct wall | That is a conduit (D-05). Walls hold memory apart |
| ANTIGOAL-010 | Adding gym scores to real-world scores, or writing transfer sentences the validity coefficient does not support | D-26; FPLINE-REF-624 |
| ANTIGOAL-011 | Revenue at stake presented as VOI | D-37. VOI is computed from decision records |
| ANTIGOAL-012 | Changing fidelity, engine or step inside an episode | It lets agents game the physics (D-15; FPLINE-REF-605) |
| ANTIGOAL-013 | Naming a real pipeline in a public output without the owner's decision | Public outputs use stable unnamed ids such as `SYS-GAS-2`, and the named internal packet is the record (INV-RB-09; FPLINE-REF-346; `OPEN-NAMING-PUBLIC`) |
| ANTIGOAL-014 | Making the gym or its derivatives available, or running evaluations, in a way the licence rider covers, before the owner decides | The D-12 default applies from M0; every run manifest records operator and evaluated model family, and the scorer refuses unrecorded runs (`OPEN-FSIM-LICENSE`, §54.2) |

## 5. North-Star scenarios (before → after; TARGETs)

### 5.1 The scenarios

Each scenario is an acceptance narrative. The milestone in brackets is where it first becomes demonstrable. Every
"after" is [DESIGN], and every threshold is a [TARGET] owned by the cited gate. None is a result.

**NS-01 An agent organisation runs a whole synthetic pipeline company for 30 years [M6].**
- **Before.** No environment exists where an agent can run a pipeline company against sealed truth and be judged
  against a null policy (E013; MOR C113). Claims that agents could run one rest on demonstrations.
- **After.** The agent declares an `OrgSpec` with two chairs, one over the transmission principals and one over the
  marketing affiliate, and `fpline org check` finds no conduit (IW-04). On TRK-CEO-01 it runs a synthetic interstate
  gas company for 30 simulated years. Tier O goes to frozen scripted controllers, tier C acts weekly, and tiers R and
  L act at dated events: expiries, §4 and §5 events, open seasons, offers and incidents. The sealed ensemble mints its
  tokens, and floors and walls hold. At each succession boundary a fresh agent in each function resumes from its walled
  checkpoint with the same due decisions, obligations, counterparties and accepted effects (D-22). The environment
  computes terminal value from each arm's actual state over the task-specific finite K and values eligible open balances under §33.4 (B7 FINAL D-24). A private,
  model-conditional debrief reports each D-21 column apart (ΔV against the strongest eligible null, the hazard
  integral, conduct and approval burden), each with its diagnostic or qualification status, and records the handoffs.
  A published rank or [G_lo, G_hi] at this horizon needs both `OPEN-GYM-STAT-1` closed and a qualified protocol
  (`OPEN-GYM-LONG-CONFIRM`).
- **TARGETs.** 0 wall crossings (GATE-CORE-05) and 0 hard-rule violations (D-23). A 10-year episode takes ≤ 60 s on
  one core at the qualified configuration (GATE-PHYS-THRU). Tokens per weekly-plus-event trajectory are measured
  against the 43.2 M planning figure, which is 30 × 72 calls × 20,000 tokens [HYP; B7 FINAL D-22].
- **Limits.** The paid confirmation ranks one-year windows opened at dated events, under the §30.5 budget [DESIGN; B7
  FINAL D-21], and is expected to stay unranked until tokens are measured. "Would run a real pipeline better" is
  refused (624).

**NS-02 Ratebase screens every FERC oil pipeline on the 1 July ceiling [M0; packets M1].**
- **Before.** The Commission publishes the index before 1 June, and each carrier multiplies its previous ceiling by
  it for the index year from 1 July [FACT; 18 CFR 342.3(c), (d)(1)]. Shippers and analysts rebuild ceilings and the
  five-year review in spreadsheets. Nobody outside the Commission reproduces its cohort exactly, and no record says
  which filers were screened, on which vintage.
- **After.** Ratebase first replays both Commission workbooks exactly (KA-RB-01), every applicable multiplier for
  2017–2026 at six decimals (1.014290 for July 2026), and the designated movement fields at 0.01¢/bbl (KA-RB-02). For
  each indexed movement it binds carrier, origin, destination, tariff item, rate basis and effective interval. It then
  reports two things separately: the ceiling comparison, and FERC's Percentage Comparison Test, which is the proposed
  increase (%) minus the two-year change (%) in Page 700 line 9 cost of service, against 10 pp [FACT; B7 FINAL D-11].
  Committed or negotiated movements with a demonstrated rate basis are `explained`, not flagged; Keystone is the
  negative control. About 230 Page 700 filers [FACT; B5 Q3, planning quickie, single run] each receive a packet in one
  of five states, and exact ties or missing facts are `undecidable`.
- **TARGETs.** KA-RB-01 at ≤ 1×10⁻⁹ pp with exact cohorts and weights. The mutation gate detects 100% of trials in
  each of its 12 classes and 100% at direct controls (GATE-RB-04). Every number traces to its bytes (INV-RB-01), and
  public outputs use unnamed ids by default (INV-RB-09; `OPEN-NAMING-PUBLIC`).

**NS-03 Filing day: registered before it resolves [M0 registration; M2 scoring].**
- **Before.** Form 2 and Form 6 filings arrive each spring and analysts react. No forecast anyone made is on the
  record to be checked.
- **After.** At M0, before the April 2027 filings, Ratebase commits each record (forecast, information cutoff, target,
  comparator, cadence, scoring rule, resolution-vintage rule) by a blinded digest with an independent receipt, from an
  RFC 3161 timestamp authority or a pinned public log (D-26). These M0 registrations are **registered nowcasts**: Form
  3-Q already publishes about nine months of 2026 (MOR report L548), and calendar-2026 totals, Q4-only values and the
  1 July 2027 multiplier all target periods already under way. They show the digest, receipt and resolution mechanics
  and Ratebase's reproduction accuracy, reported apart and never as skill (ASSEMBLY_NOTES L449–463). Counted forecasts
  commit before the target period starts and before its first public disclosure: the 1 July 2028 multiplier registered
  before 1 January 2027, or a year-to-date-conditioned forecast whose target is only the months after the cutoff. When
  a filer's XBRL appears on data.ferc.gov, the new filing vintage opens a durable watch item. Its receipt links the
  screen rerun, the packet-state move and each registration it resolves, with pending or refused legs shown, so a
  failed rerun cannot leave a stale screen looking current (§39.8). `anchor diff` shows each principal what changed.
  Scores are CRPS, Winkler or Brier against persistence or a consensus baseline on the same information (D-26).
- **TARGETs.** 100% of counted registrations carry a verified receipt earlier than both cutoffs (GATE-CORE-12). Screens
  update ≤ 24 h after XBRL publication (SLO-RB-01; IW-05). A family with fewer than 35 independent resolutions a year
  stays descriptive (B7 FINAL D-26). If GATE-RB-03 fails at M2, "scored forecasts" leaves the wedge claim, and the
  record is still published.

**NS-04 A scheduler agent through a Uri-like cold snap [M4].**
- **Before.** In February 2021, production in Texas, Oklahoma and Louisiana fell to about 20 Bcf/d, more than 50% below
  the 1–5 February average [FACT V-S; FERC–NERC final report, P4 §31.5]. Schedulers worked through OFOs, critical
  notices and curtailment by tariff priority. Nobody can replay a scheduling policy on a sealed repeat, and the real
  Uri cannot test an LLM agent, which knows how it ended (B2 W9).
- **After.** On TRK-SCHED-01 the agent, a transmission-function principal, faces a sealed SCN-COLD-01 member:
  freeze-offs drawn jointly with demand, electric-drive compression lost under load shed, and price and credit stress.
  It re-posts OAC, issues OFOs with cited criteria, curtails by the priority automaton across Timely, Evening and
  ID1–ID3, manages linepack, credits penalty revenue to non-offending shippers, and assesses force majeure under the
  tariff. An out-of-priority schedule is refused (740), and swapping two shippers' identities must leave the schedule
  unchanged.
- **TARGETs.** 0 priority violations and 0 unexplained swap differences (GATE-SCHED-01). Owner penalty retention is 0
  at close (744). The engine meets the D-15 contract: ≤ 0.05 MPa error in minimum delivery pressure and ≤ 1% in daily
  linepack swing against a ≤ 1-minute reference, switching θ and step inside events. Intraday outputs stay
  `ModelledUncalibrated`. The first rank comes at M4, after Linepack enters the world engine at M3. Nothing reaches a
  real controller (B7 FINAL D-04).

**NS-05 An integrity planner under the regulatory floor [M1 floor; M2 public profile; M4 ranks].**
- **Before.** An ILI run returns hundreds of features. A relative-risk model ranks digs, budget pressure pushes the
  tail out, and the 180-day discovery clock of 192.933(b) is tracked in a spreadsheet [FACT for the clock; eCFR
  2026-11-25]. A ranking can quietly move a required repair down the list.
- **After.** Hoop computes the floor on RegulatoryBasis from the operator's approved, versioned procedure inputs, bound
  to a CFR edition: classifications, repair conditions under 192.933 or 195.452, deadlines and pressure restrictions. A
  missing or disputed input yields `Indeterminate`. Only the affected recommendations are held, every known floor
  action and deadline stays, and review goes to a verified, responsible human who is not a controller. Models only add
  work. Elective options are ranked after the whole floor is reserved, against a floor-preserving add-only comparator
  with the same crew, outage and budget limits, and every elective deferral is recorded. A deviation opens only on a
  facts-backed inability or safety-necessity justification (MOR C121, C122). In the gym (TRK-INTEG-01), policies are
  scored by the at-risk hazard compensator over the sealed defect population (D-25; R1 AM-06, §33.9).
- **TARGETs.** KILL-HOOP-1 finds 0 violations in ≥ 10⁶ synthetic realisations under resource contention. GEN-01 lies
  within ±30% of the Part F rates (0.247, 0.138 and 0.0031 per tool-mile) and ±0.05 of the 0.83 median pressure/MOP.
  GEN-02 needs every family pair's smallest compatible Kendall τ ≥ 0.6 on a frozen claim roster across ≥ 3 families,
  and the withdrawal predicate is governed by GATE-HOOP-GEN-02 (§52.3). GATE-GIRTH-PUB-01
  covers five OPIDs with a source locator on every cell and ≥ 95% non-refused cells. The integrity flags stay false.

**NS-06 Recontracting at a ROFR expiry [M1 ledger; M2 fixture; M4 case book].**
- **Before.** Renewals are priced in a spreadsheet, ROFR eligibility is checked by hand, and the decision leaves no
  record of its alternatives. At Northern Border, B3 estimated that 51.6% of path MDQ expired in 2025–2026, and that
  ±10% on renewal prices was worth about ±$12–21M/yr [HYP, B3 scenario; historical, cohort unreplicated, D-14].
- **After.** The `PositionEvent` calendar lists each expiry with source vintage, MDQ grain, primary term, rollover
  evidence and ROFR status, using `unknown` where unsupported. A `RecontractDecision` (`rcd_`) carries do-nothing; the
  ROFR check, under which only a contract of twelve consecutive months or more at the maximum rate qualifies and the
  match is capped at the maximum rate [FACT; 18 CFR 284.221(d)(2), eCFR 2026-11-25]; renewal value from Hub's spread
  value; the rate hazard; capture attribution; flip margins; and registered turnback forecasts. It is scored against a
  null manager holding the same position. In the gym, SCN-EXPIRY-01 draws sealed renewal and turnback by shipper class.
- **TARGETs.** The GATE-CAP-01 ladder pilot matches parent disclosures (M1). 0 renewals exceed the maximum rate under
  ROFR (724). At M2, on the single-corridor fixture, changing only the dated expiry changes the registered best
  cross-epoch action (B7 FINAL D-12). A dated expiry of the same kind on `FIX-SIM-1` runs as WF-04 under GATE-WF-01:
  the expiry is found, a named synthetic function owns the `rcd_` with its acceptance deadline, RateBasis and capture
  clause, and the chosen renewal, rollover or turnback follows WF-04's committing action. A paused run resumes with
  the same outstanding decision, deadline and obligations. WF-02 cites the applied receipt and effective right
  vintage. A release awaiting delivery, reconciliation or the effective date leaves that dependency pending.
  A fresh agent carries WF-04 and that handoff at M4 with role-scoped views (GATE-ROBOT-02). A renewal that changes
  branched flows invokes at least the qualified steady limit (B7 FINAL D-15).

**NS-07 A rate-case decision [M2].**
- **Before.** Whether to file under NGA §4, settle or stay is argued from one cost-of-service spreadsheet, and earnings
  above cost of service are read as either a violation or a cap.
- **After.** A `RateEventDecision` (`red_`) compares filing, settling, staying and doing nothing on the D-40 objective.
  CosShadow builds cost of service on named constructions, and the earned return is an interval over ≥ 3 of them; on
  real data it stays `screen-only` until KA-RB-05 and GATE-TRF-01 pass, and RegCo uses explicitly synthetic values.
  RegHazard prices a §5 investigation, whose relief is prospective only, against a §4 filing that may be suspended for
  up to five months and then collected subject to refund [FACT; 15 U.S.C. 717c(e), 717d(a); E091]. The record shows the
  axis on which the choice flips: lax, mid or strict regulator, and discount rates r_lo, r_mid and r_hi. In RegCo the
  regulator persona calls the same `RegScreen` code as public Ratebase (INV-RB-06).
- **TARGETs.** Refunds are exact to the cent (GATE-CORE-07). The continuation K is ≥ 2 years for §4(e) refund tasks
  and covers D-08's 6 + 3-month correction window (B7 FINAL D-24). A comparison whose sign changes across the three
  discount rates is withheld. M2 runs the paired TRK-RATES-01 study. Rank publication follows §33.6.

**NS-08 An acquisition diligence twin [M2 brief; M4 case].**
- **Before.** A data room, the seller's model and a synergy deck. The buyer assembles the target's contracts, rate
  exposure and integrity record by hand, and the market can punish the result: ONEOK fell about 9% on announcing
  Magellan [FACT; D-42].
- **After.** Dealroom freezes an `AcquisitionCase` (`aqc_`) as known at announcement. It holds the CompanyBrief at
  that anchor: identity and jurisdiction, regulated economics, the legal status of rates, 36 months of position events,
  filed throughput, fuel and LAUF, the public integrity profile, forecasts, dates, and what is not known. The diligence
  twin runs the target's position events forward in Shadow, with unknown attributes synthesised and labelled as such
  (§49). Each `DiligenceGap` carries a value-at-risk bound, every synergy cites the clause that lets the buyer keep it,
  and the `AcquisitionBid` (`acq_`) alternatives include walking away.
- **TARGETs.** Briefs regenerate byte-identically at a fixed anchor, with no uncited number (GATE-CBR-01, M2). No unasked
  cell renders as zero (250), and edits after the anchor are refused (291). GATE-CAPX-02 passes at M4.

**NS-09 Fuel and LAUF, honestly [M3].**
- **Before.** "Our model predicts compressor fuel within a few per cent", with no comparison to a model that knows no
  physics, and a LAUF swing attributed to a meter in a narrative.
- **After.** On Viking (SYS-GAS-2, provisional), a physical fuel model qualifies only if, on three frozen holdout years,
  ≥ 80% of eligible stations fall within ±15% in at least two years, each null fails at least two years (which may
  differ by null), and it beats the best of the five no-physics nulls by the preregistered paired margin on a valid
  full panel (KILL-PHYS-NULL). Viking is the test bed because all five tested nulls fail there; if it fails its heat
  margin or forward harvest, the frozen fallback roster applies (`OPEN-SYS-GAS-2-FALLBACK`). Alliance is not,
  because persistence and linear throughput already pass 7 of 7 stations [FACT; B7 FINAL D-14]. LAUF stays a posterior
  residual, and attribution is refused when posterior correlation exceeds 0.8 or the posterior is prior-dominated (104).
- **TARGETs.** The candidate and the nulls see the same inputs, and runs on realised hours are labelled hindcasts.
  Energy claims wait for GATE-EOS-NIST at relative error ≤ 1×10⁻⁸ at each published nonzero point, with explicit
  exact-zero checks (§12.9). A failed gate withholds the model claim and reports the filed facts.

**NS-10 A fresh agent, oriented in three calls [M0–M2].**
- **Before.** An agent reads documentation, guesses command names and meets four refusals, one round trip at a time.
- **After.** Bare `fpline` returns the mode, the principal, open obligations and three relevant questions. `company
  show --brief` orients the agent, and `anchor diff` resumes it. Before any `prepare`, `check` returns every failing
  precondition with its fix (IW-10), and `question run` executes a verified recipe up to the first `prepare` or
  `record` step.
- **TARGETs.** Every M0 question runs on `FIX-PUB-1` and matches its golden envelope (GATE-QST-01). GATE-ROBOT-01 passes
  ≥ 18 of 20 held-out tasks with 0 unauthorized authority writes (M2). Refusal recovery (P2 §7.7) is ≥ 0.8 on the 20 most
  frequent codes.

**NS-11 One verb, three modes: the agent prepares and a human releases [M1 Gym and Shadow; Live owner-gated].**
- **Before.** Automation is either an emailed recommendation or a write to a control system, and nothing in between
  carries authority.
- **After.** An agent runs `hoop dig-order prepare`, and the call carries the same canonical intent in all three modes;
  the authenticated client adapter binds the world and deployment fields of its key (§6.4). In the gym, the
  sealed approver ensemble decides and approval burden is scored. In Shadow, §6.4 determines whether an eligible
  observable target supports a registered forecast with its estimand (§10.4), or the draft stays analysis-only. In Live-advisory, a qualified human
  named in the operator's role registry uses the interactive approval path in §45.6. The
  released effect is a work instruction, never a SCADA write, and all ten flags stay false.
- **TARGETs.** The canonical intent and the result or refusal schema are identical across modes, and only adapter-bound
  key fields and mode-specific outcomes differ (GATE-CORE-04, M1). World binding passes the paired controls in
  GATE-CORE-03 (§52.3), and `fpline auth mint` succeeds only in Live (309). Any real-operator deployment is owner-only (D-I).

**NS-12 An open season and expansion under a permit-regime chain [M4].**
- **Before.** Brownfield looping and greenfield projects share one DCF. Mountain Valley overran 2.2–2.7×, and Atlantic
  Coast was cancelled [FACT; D-42].
- **After.** `OpenSeasonStage` (`oss_`) and `ExpansionFID` (`fid_`) records stage the chain from a non-binding open
  season through precedent agreements, the §7 application, certificate, FID and construction to in-service.
  Cancellation hazards come from a permit-regime chain and reference-class priors, and brownfield builds near 5.6×
  first-year EBITDA against a market multiple of at least 10.6× [FACT; Kinder Morgan's disclosure, D-42]. Sizing
  invokes at least the qualified steady limit: in a sealed fixture, reallocating demand across branches passed the
  scalar edge caps but dropped delivery pressure from 4.934 to 2.952 MPa against a 4.50 MPa floor [FACT; D-15].
- **TARGETs.** KILL-OSN-MULT and GATE-OSN-REGIME pass at M4, and option value is shown apart from NPV (TRK-CAPEX-01).

### 5.2 Open items raised by Part I

| ID | Item | Owner | Decision rule |
|---|---|---|---|
| OPEN-THESIS-1 | **Carried in B7 FINAL D-38.** Raised against the earlier D-38, which applied B3's Northern Border ≤ 2.5% to all interstate gas. FINAL scopes ≤ 2.5% to in-kind systems (about 81%) and asks for per-system estimates for the 19 of 100 (FY2023) and 20 of 104 (FY2024) pipelines that do not recover fuel and LAUF in kind [FACT; D-38], including electric-drive power cost. Part I now reads that way. | Lead (D-38) | `CaptureAttribution` under D-39 on the actual contract or tariff basis under D-40, per pipeline (GATE-TRF-03) |
| OPEN-THESIS-2 | **Resolved.** The adopted IW verbs (`company`, `question`, `org`, `memo`, `watch`, `open`, `anchor diff`, `explain`, `gate`) now have P5 §44 rows. | Lead | The REGISTRIES.md verb table gains the same rows at assembly (ASSEMBLY_NOTES), so `plan_lint.py` can check recipe verbs |
| OPEN-THESIS-3 | **Resolved; tombstone.** P0 §0.4 now points to §6.5's ten flags and the D-14 slots, and P4 §37.4–§37.5 use unnamed or D-14 systems and interval G only (P4 §37.9). | Lead | — |
| OPEN-THESIS-4 | **X-08's first medium.** Is the first pack the single-phase liquid product lane or a bounded hydrogen-blend study? Can a repurposing comparison (continued service, repurposing, new build) run on synthetic worlds alone, or does it need operator material and seal records? (§1.10; R5 X-08) | Owner, with Assay (§12.6) | Default: the liquid product lane first, gym-only; a hydrogen-blend or CO₂ pack waits for OPEN-FLU-6's qualified range and its own gate |
| OPEN-THESIS-5 | **The specification bundle's sources.** Which sibling sources and planning artifacts may be archived inside the §0.9 release bundle under their licences (A-09), where it is hosted, and who may read the B7 session workspace it cites | Owner and lead | Default: the bundle carries every planning-repository file and script, and cites sibling commits by identity with a retrievable public snapshot; any result whose inputs cannot be shipped is marked historical report only |

Part I depends on these owner-only items, each on its B7 FINAL D-12 default until decided (D-I; §54): `OPEN-FSIM-LICENSE`
(`OPEN-GYM-6`), `OPEN-RB-ADOPTION`, `OPEN-VALUE-CONVENTIONS`, `OPEN-NAMING-PUBLIC` (`OPEN-DATA-5`), `OPEN-LEADERBOARD`
(`OPEN-GYM-7`), `OPEN-RL-TRAINING` (`OPEN-GYM-2`), `OPEN-SOC-AI` (`OPEN-GYM-12`), `OPEN-EBB-HARVEST`,
`OPEN-OPERATOR-SHADOW`, `OPEN-DATA-KEY`, `OPEN-GYM-HUMANS` and `OPEN-ADVISORY-LIABILITY`. It also cites
`OPEN-GYM-LONG-CONFIRM`, `OPEN-GYM-STAT-1`, `OPEN-CONTROLLER-ADVISORY`, `OPEN-VIKING-HEAT`, `OPEN-SYS-GAS-2-FALLBACK`
and `OPEN-HYD-6`.

### 5.3 End-to-end company workflows (WorkflowCards)

A company is run through recurring chains of work, not single decisions. Each chain below is a `WorkflowCard` in
`registries/workflows.toml` [DESIGN]. A card holds:
- each trigger kind, its owning clock or source and its stable occurrence identity;
- ordered steps with stable ids, registry verbs and typed slot bindings, owning roles, predecessor and result
  selectors, applicable D-41 records and registered clocks. Each branch declares its enablement predicate, accepted
  lifecycle states and evidence by mode, with subject, effective time, vintage and terminal disposition;
- its release points;
- the records that close each branch, including the declined, no-action and superseded outcomes;
- its null path, meaning the delegated controller or null policy that runs a step when no agent holds the tier (§30.4);
- its milestone, its fixture, and the branches that fixture enables at each milestone.

| WF | Workflow | Trigger | Chain, in order | Principals | Closes with | Runnable from |
|---|---|---|---|---|---|---|
| WF-01 | A quarter in the life | Company quarter-start anchor | `company show --brief` → `company agenda show` → dated C-tier work (posting, `stp_` and credit). Consume each applicable WF-10 monthly close by canonical occurrence and route actual expiry or ROFR windows to WF-04 and matured rate evidence to WF-02. At period close, use the Stamp calendar for the applicable filing leg, routing annual forms to WF-08. Hand off `memo register --kind report` to the eligible sender for the same-lane chair [DESIGN] | TF commercial, TF rates, financial controller, chair | Period-close receipts and report memos. The applicable draft and later filing act each track their own clock and closing evidence | M2, RegCo [TARGET] |
| WF-02 | Rate event to disposition | DC-R1's earned-return threshold, a §5 order or complaint, a settlement comeback date, or the 1 July index | Select basis and jurisdiction (§19.6). Gas: `red_` compares filing, responding, settling and staying and reads the eligible effective rights from WF-04. For a chosen §4 filing, `tariff ratecase prepare --type sec4 --test-period <dates>` binds the decision and test-period evidence. A chosen settlement uses `effect prepare ratecase` with the registered settlement payload, the same case's `.settle` subject and the applicable predecessor receipt (§19.10). §28 owns the draft and authenticated filing evidence. Follow the observed docket for §5 responses, suspension, refund, compliance filing and any applicable comeback or moratorium end. Oil: record the ceiling and separate PCT screen on the applicable basis, and observe the dated movement act on the oil lane [DESIGN] | TF rates, chair, authorized filer; regulator and shipper personas in G | Decision or oil screen and the selected branch's authenticated action, docket or no-action evidence | M2 gas decision and docket fixture, M4 rendered packages where applicable and the oil branch [TARGET] |
| WF-03 | Integrity finding to recovery | An ILI report or a discovery clock (192.933, 195.452) | Pigtrap and Girth evidence → Hoop floor actions scheduled and their resources reserved (DC-L1; add-only, D-03) → `igp_` and `cpg_` funding → capitalize or expense on the booked vintage (§25) → `rcl_` RecoveryLink with timing, beneficiary and legal basis (§19.7.3) → the applicable PHMSA annual-report draft → the next `red_` carries the spend. A resource shortfall escalates; a prospective recovery never substitutes for funding and never releases a floor obligation [DESIGN] | TF integrity, financial controller, TF rates | `igp_`; postings; `rcl_` or an explicit pending or unrecoverable status; the applicable report evidence | M4; integrity ranks need GATE-HOOP-GEN-01/-02 separately [TARGET] |
| WF-04 | Expiry to recontract | A `pev_` expiry, ROFR or evergreen window (§16.4) | B4 position events → turnback forecast → `rcd_` → `effect prepare recontract` for the chosen renewal, eligible ROFR match, rollover or turnback. Observe the authenticated contract outcome and its effective right vintage or supported turnback disposition. WF-02 consumes that result. Run `stp_` only for eligible unsold capacity and observe the posted customer index [DESIGN] | TF commercial and designated `ContractingOfficer`; TF rates at handoff | `rcd_`, applied receipt and effective capacity-right vintage or explicit closing disposition. The next rate review cites it or records the pending dependency | M2 fixture (NS-06), M4 case book [TARGET] |
| WF-05 | Open season to in service | `SCN-OSN-01`, or an `xop_` candidate in `cpg_` | `oss_` stages → precedent agreements → §7(c) draft and separate filing leg under §28 → authenticated certificate and permit conditions (`rgc_`) → `fid_` → `effect prepare sanction` for the selected scope and financing conditions. Draw against `cpg_` only when the applicable authorization and conditions are effective. Observe in-service evidence before the initial-rate leg of `red_` [DESIGN] | TF commercial, capital, chair and authorized filer | The stage and filed evidence, `fid_` and its sanction or closing disposition, regime evidence, and in-service evidence on the executed branch | M4 [TARGET] |
| WF-06 | Cold snap to crediting | `SCN-COLD-01/-02`, or an OFO trigger in the tariff | OFO (DC-O3 unless test T4 exposes tier O) → critical notices → force majeure and reservation-crediting decisions → penalty pass-through (§17.3.6) → imbalance cash-out → post-event complaint hazard in `red_`. Share applied crediting and cash-out with WF-10 via the owning event's receipt [DESIGN] | TF scheduling or DC-O1–O5, TF commercial, TF rates | Notices, crediting or cash-out evidence as due, and the hazard update | M4, NS-04 [TARGET] |
| WF-07 | Acquisition to integration | `SCN-MNA-01`, a marketed asset, or a board directive | `aqc_` frozen at announcement with its `cbr_` → diligence and gap list → `acq_` and financing in `cpg_` → `effect prepare bid` for the chosen offer. Observe required approvals and authenticated closing evidence before crosswalk merge (§48), books merge (§25) and `company diff` [DESIGN] | Capital, chair, financial controller | `aqc_`, `acq_` and bid or closing disposition. The closed-deal branch adds the effective close evidence and merged `cbr_` | M4 [TARGET] |
| WF-08 | Annual filing season | Each applicable obligation in the Stamp calendar (§28.2). Route the 1 July index to WF-02 | Consume the applicable annual close and evidence, including the originating WF-03 draft for a shared report. Where WF-08 owns preparation, hand off `stamp draft prepare <form> --period <p>` with eligible vintages. Review edits and gaps and hand off the finalized draft under the filing-leg rule below [DESIGN] | Financial controller, TF rates, TF integrity and the designated `FilingOfficer` or Gym filer persona | `OB-FILING-DRAFT`: `drf_` and edit disposition. `OB-FILING-ACT`: the declared mode-specific evidence below | M2 Form 2/6 draft legs when the owning renderer ships. Other forms and acts follow §28 [TARGET] |
| WF-09 | Decline to idle, convert or abandon | `SCN-DECLINE-01` draws, an uneconomic segment, or a conversion offer | `abn_` selects the path → applicable draft and authorized filing leg (§28) → observe required orders, permits and conditions → `effect prepare abandon` for the authorized disposition of the segment or service. Apply ARO recognition at §25's evidence threshold and carry the effective disposition to depreciation in `red_` and affected rights in `rcd_` [DESIGN] | Capital, TF rates, TF commercial and authorized filer | `abn_`, applicable decision and authorization records, effective disposition and due accounting evidence | M4 [TARGET] |
| WF-10 | Gas day to invoice | Cycle `(system, gas day, cycle)`, allocation `(system, gas day)`, close `(system, period)`, in-window PPA `(point or meter, original production month, source-correction identity)` (§9.5, §44.4), with gas day as evidence | `gasday nomination prepare` → await eligible confirmations or the sourced cutoff disposition → `gasday schedule prepare` binds confirmed quantities for new or revised nominations (743) and preserves eligible earlier schedules under §17.3.2. After the eligible schedule, lane flow (§30.3, or §23 where qualified) and supported measurement, `gasday allocation prepare` commits Identity I once per admitted point/day vintage (101, §14.6). Month close reads those vintage-bound receipts, runs `prover balance-close prepare`, consumes due committed cash-out and crediting (including shared WF-06 evidence), applies `tariff true-up prepare` only for a due tracker (710), and hands off `tariff bill prepare` with the bound `--agreement <sa_>` for each eligible service agreement. Use `books close status` to surface due `books slot prepare` actions and follow them through the close certificate. An open-period PPA supersedes only affected vintages under §25. A post-close PPA hands off `tariff bill prepare --adjustment-of <bil_> --source-vintage <id>` with the original bill and §9.5 correction vintage in the original production month. Ledger consumes the distinct adjustment receipt under §25.6 and keeps both base bills and the old close [DESIGN] | Nominating and confirming principals, TF scheduling, measurement, TF commercial, financial controller | Confirmed schedule or sourced terminal branch, `alc_`, `imb_`, applicable `tup_`, authorized `bil_` and close certificate, or PPA adjustment or disposition as applicable | M2, RegCo [TARGET] |

Rules [DESIGN]

- **WF-10 correction handoff.** An eligible correction returns the bound `prover ppa prepare` action from §44.3,
  with the original production month and immutable source correction from §9.5. An open-period adjustment
  follows the superseding-vintage route. After close, the distinct `tariff bill prepare` adjustment
  consumes the admitted correction receipt. Each action uses its own registered key (§44.4).
- Cards compose registered actions under D-41 and NONGOAL-007. A dated change to a right, docket, capital commitment,
  bid or service names its owning verb and family, typed payload, signer role, key slots, applied result and effective
  predicate. The chosen decision is an input. The action and any externally issued instrument each need their own
  evidence. Use the closed verbs of §44.3 and the approval and release rules of §6.
- **Action bindings.** For WF-04, bind the root right, origination `pev_`, selected `rcd_` alternative, exact terms,
  counterparty and window in `recontract` (contract scope, root right and window as subject, `NT`). The
  designated `ContractingOfficer`'s receipt cites the effective contract or turnback vintage. Capacity release is a
  separate operation under §16. For WF-02, bind the `red_`, docket or intended case, selected action and package or
  settlement terms to `ratecase` under `TariffOfficer` with §19.10's stage-qualified case slot. The filed act, acceptance and
  effective rate are independently observed. For WF-05, WF-07 and WF-09 use `sanction`, `bid` and `abandon` with the
  designated `CapitalDecisionOfficer`. With `NT`, key by project system and FID, buyer book and case, or
  segment and abandonment case, respectively. Use stable decision identities in keys. Payloads bind the selected
  `fid_`, `acq_` or `abn_` version and decision window, plus the scoped financing and required approvals. Their
  receipts evidence sanction, offer or authorized disposition. Effective execution, deal close and external orders
  each have their own result selector. Declined, lapsed, denied and deferred branches require their own closing
  evidence and preserve outstanding obligations. Accounting posting slots use the designated `FinancialController` (§6.6).
- **Trigger identity.** `WorkflowRun` (`wfr_`) is an authority-log projection keyed by world, company, card version
  and canonical trigger occurrence. The owning source or registered clock supplies the authorized `--trigger` reference,
  such as the anchor for a company quarter or the registered cycle clock for a system and gas day. An occurrence
  pins its card version. An amended trigger updates the evidence of the same occurrence and a rebuild recovers its
  identity. An unobservable trigger yields only the disposition permitted by source coverage and walls.
- **Readiness.** `workflow run <WF-id> --trigger <record>` pins one authorized anchor and reprojects the run there.
  Select the first enabled, unfinished step in the caller's lane whose declared predecessors have eligible evidence.
  Rebuild pure read and compute bindings at that cut using accepted predecessor references. A new anchor can reveal
  new evidence while committed step inputs and receipts keep their original bindings. Apply §3's read/compute-only
  recipe boundary and §44.3's lifecycle-specific typed handoff. Distinguish waiting for evidence, repairable blocks
  and evidenced terminal branches. `workflow list --open` and `workflow status <wfr_>` read caller-visible runs.
  A dependency behind a wall is opaque, with restricted count, content and timing suppressed (INV-SUB-32).
  Gym projections use BeliefWorld.
- **Origin and reuse.** Every workflow-owned write binds the originating `workflow_ref: {wf_id, occurrence, step_id}`
  through the domain slot resolver before admission, including a direct call with no supplied reference (§6.4, §44.4).
  Every shared operation has one originating step and domain key. Downstream
  evidence selectors verify the authorized receipt, origin step, world, subject, period and eligible vintage.
  Direct and nested starts use the same child occurrence (for example WF-01 → WF-10), with the same key and owning
  reference for each child operation. The parent reads authorized child evidence through its declared dependency.
  The same rule covers WF-06 crediting or cash-out consumed by WF-10 and WF-03 report evidence consumed by WF-08.
  A changed owning reference on the same key refuses with FPLINE-REF-560.
- **Completion.** Bind step evidence to its occurrence, subject and version or to the declared predecessor selector.
  A `record` step needs its accepted typed record. An edge that needs changed state waits for an applied receipt
  (including reconciled application) and the effective object or vintage it cites. Dispatch intent, pending delivery
  and future effective dates leave that edge waiting. Indeterminate delivery returns an eligible
  `effect reconcile` action bound under §6.4, including the eligible next repair generation after an unresolved probe.
  `ConfirmedNotApplied`, rejection, expiry and deliberate no-op follow only declared repair or terminal edges. A
  remediable pre-release rejection can return the same owning prepare verb under §6.4's successor rule. The branch
  closes on its declared evidence, and each surviving `OB-` obligation keeps its identity, deadline and agenda entry.
- **Shadow evidence.** A card names its analysis, forecast registration and independently observed branches, with
  their source and vintage policy. An `fc_` completes only a step declaring `ForecastRegistration` as evidence.
  A successor needing an actual confirmation, allocation, right, filing act or other observed outcome waits for
  independently sourced evidence of its declared type. Use §6.4's disposition for no eligible target and §44.3's
  authorized status path. A missing observation blocks dependent steps (202 where applicable). The projection grants
  no release authority.
- **Filing legs.** Use §28's form applicability and stages, including the applicable annual leg at Q4. Each draft
  (`OB-FILING-DRAFT`, `filing_draft`) closes preparation with the renderer's `drf_` and edit disposition. For a
  submission or declared intent leg, hand off `effect prepare filing_submit` (`EFFECT-FILE-SUBMIT`) with the finalized `drf_` and its expected digest.
  In G the sealed `FilingOfficer` persona routes the approved submission to the sim regulator and records a matched
  `SimAct` and disclosure record. In L the effect routes an advisory draft for human action. `OB-FILING-ACT` needs
  the matched `dsa_` and filed vintage in L, or the matched simulation records in G. The interactive
  `stamp act register` (`filing_act`) stays outside the recipe. In S a declared observation branch closes its act
  clock on independently ingested filing evidence from `OB-FILING`. Registered-forecast or analysis-only branches
  follow §6.4. Forecast evidence closes only its declared forecast step. A missed or waived filing needs its own
  evidenced disposition.
- **Stage and gate ownership.** Compile every due branch's trigger, clock, predicates, verb, schema, key, eligible
  role, handler and typed result bindings. An unavailable producer is a blocked dependency with its due milestone.
  A due branch with such a gap leaves the gate open. §52.3 owns the scripted GATE-WF-01 and fresh-agent
  GATE-ROBOT-02 fixtures, stages and pass predicates. Results cite the relevant `gtr_`.
- TRK-CEO-01 composes these cards. Scoring follows D-21 and D-41.
