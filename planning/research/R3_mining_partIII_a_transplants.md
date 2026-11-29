# Digest: FrankenMining Part III-a (§11–§17), with franken_pipelines transplant notes

**Source.** `/Users/jemanuel/projects/franken_mining/COMPREHENSIVE_PLAN_FOR_THE_DESIGN_OF_FRANKENMINING.md` (v0.1, 2026-10-28).
All of lines 1098–3387 were read, plus Part 0 (L1–215), and, for vocabulary, §2 bets (L350–365), §7–§8 evidence and Claim
(L618–757), the verb table (L6789–6803) and the M1–M6 ladder (L7669–7838).
**Citation style.** `L1185` is a line in that file; `L1185–1196` is a range.
**Status of pipeline content.** Everything under "(10) Pipeline analog" and §8 of this digest is *proposal* (DESIGN-grade
for franken_pipelines), not something the mining plan says. Pipeline regulatory and industry references are from general
knowledge. Verify them before they go into a plan with a FACT label.

---

## 0. Conventions to copy: Part 0 document control (L1–215) and the Claim vocabulary (§7–§8)

### 0.1 Normative labels (L22–37)
- RFC 2119 MUST/SHOULD/MAY. Every load-bearing statement carries one of five labels:
  - **FACT**: verified in a cited file, commit, filing or publication. Code facts cite `repo/path:line @ commit`.
  - **DESIGN**: a decision, with its rationale, revisable by an ADR.
  - **HYPOTHESIS**: names the test that would confirm or kill it.
  - **TARGET**: not a measurement until a gate records the measured value.
  - **OPEN**: has an owner and a decision rule.
- Part III also uses sub-labels: **FACT[U]** (unverified or single-source, e.g. L1119, L1666), **INFERENCE** (derived by
  the authors, e.g. L1508, L1576) and E-row citations (`E###`, evidence rows in `planning/mor/MOR_CASE.md`, L72).
- Two plan-wide rules (L35–37): an unlabelled number is a defect, and galaxy-brain (GB-*) card values are
  illustrative unless tagged FACT.

### 0.2 What "implemented" means (L39–53)
A capability is implemented only when all seven hold:
1. code exists in the assigned crate, within its LOC budget;
2. a ten-section CONTRACT.md (purpose, inputs, outputs, invariants, refusals, determinism class, evidence class of
   outputs, validity domain, oracles, known gaps);
3. known-answer tests pass against a **pinned oracle never regenerated from the candidate**;
4. outputs are `Claim`s, with no naked numbers crossing a crate boundary;
5. a LabRuntime test for cancellation, crash and partition;
6. reachable from the robot CLI with an NDJSON schema and exit codes;
7. the gate has a recorded PASS with *measured* values.

Anything short of all seven is "partial". Copy this definition verbatim into franken_pipelines.

### 0.3 Identifier conventions (L55–83)
- **Stable prefixes, never renumbered, retired IDs tombstoned** (L55):
  - `GOAL- NONGOAL- NS- BET- INV- PO- NL- G- GATE- INT- KILL- ADR- FMT- FMINE-REF-nnn RISK- OPEN- OB- DEC- EFFECT-`
  - `SLO- COST- FD- WP- M0–M6 BD- GATE-DATA- GB- E### CELL- BUDGET-AMEND- REFCLASS- HYP-`
- **Subsystem infixes.** Part III uses `PO-LODE-n`, `GATE-STRATA-G3`, `KILL-PUSH-BZ`, `G-HEAD-7`, `OPEN-CRUC-2` and so on.
  Each subsystem owns a short infix (LODE, CORE, STRATA, HIGH, PUSH, HEAD, CRUC).
- **Short labels are section-local** (L76–79). R0–R3 are reconciliation levels while R1–R8 are research reports;
  "S+n" is a Strata-relative month, chosen so it cannot clash with M0–M6.
- **Runtime object prefixes** (L81–83):
  - core records: `site_ cell_ node_ dh_ smp_ asy_ cert_ qc_ bm_ real_ pln_ sch_ rec_ rsv_ att_ dec_ post_ obj_ seg_ anc_ tok_ eff_ clm_ fc_ hyp_ dep_ trc_`;
  - later subsystems: `blast_ shot_ load_ haul_ eq_ wo_ plant_ strm_ tsf_ pz_ crew_ ccv_`.
- **Refusal codes are numbered by family.** Part III cites:
  - FMINE-REF-101: no plug;
  - FMINE-REF-102: support mismatch;
  - FMINE-REF-202: stale instrument;
  - FMINE-REF-203: card out of validity;
  - FMINE-REF-401: reactive ground;
  - FMINE-REF-402: ARD unknown;
  - FMINE-REF-403: concentrate above TML;
  - FMINE-REF-404: stale TARP instrument;
  - FMINE-REF-504: adjacent fill uncured.

### 0.4 The reading-guide axioms (L87–111)
1. Four flags are hard-wired false in every envelope: `reserve_disclosure_claim`, `execution_authorized`,
   `geotechnical_signoff` and `regulatory_compliance_claim`.
2. The authority is evidence plus recipes. Models are *certified projections*.
3. No naked numbers.
4. Register before resolve.
5. Reconciliation is the truth signal.
6. Absence of evidence counts only where looking could have worked.
7. Every plan carries three gaps.
8. FA is the book of record.
9. Consume siblings, never fork them.
10. Start where trust is cheapest to earn.

### 0.5 Subsystem naming (L122–145)
Each named subsystem is a bounded context with a short, evocative handle mapped to crates:
- Bedrock, Plumb, Lodestar, Corebox, Strata, Highwall, Pushback, Headframe;
- Crucible, Freeboard, Muster, Touchstone, Bullion, Hallmark, Helm, Portal, Adit, Testpit.

### 0.6 Plan hygiene (L198–209)
- The delivery log lives outside the plan.
- LOC budgets apply from commit 1.
- Data-acquisition gates are separate from model gates.
- **Four claims are never conflated:** Parity (reproduces a reference tool), Known answers (recovers synthetic truth),
  Reconciliation (agrees with reality) and Performance (speed and scale).

### 0.7 The Claim vocabulary that Part III leans on (L618–757)
- **Evidence classes** (L622–631):
  - `Measured`, `Derived`, `ModelledCalibrated`, `ModelledUncalibrated`, `Elicited`, `Transferred{aoa}`, `Assumed`,
    `Assertion`;
  - ordered by NL-2 (L663): Measured > Derived > ModelledCalibrated > {ModelledUncalibrated, Transferred, Elicited}
    > Assumed > Assertion.
- **Attestation is not evidence** (NL-3, L633–635). A signature changes `authority`, never how well a thing is known.
- **Knowledge states** (L643–653):
  - `known`, `estimated`, `unknown`, `conflicted`, `stale`, `not_observable`, `redacted`, `indeterminate`,
    `not_applicable`;
  - renderers show the state *instead of* a number (G-EXEC).
- **No-laundering rules NL-1…NL-8** (L660–669):
  - colour composes to the weakest input;
  - calibration is not inherited;
  - states never upgrade under conjunction;
  - refusals are absorbing;
  - confidentiality is a join.
- **The `Claim` struct** (L677–701) carries:
  - subject, quantity, unit, **support × temporal support**, additivity;
  - representation: `Closed | Ensemble | Quantiles | Interval{Enclosure|Credible|Conformal|Manski} | Category |
    Projected | Refused`;
  - epistemic KK/KU/UU, evidence, *computed* colour, state, calibration flag, **mandatory UU term**, validity;
  - provenance DAG, confidentiality lattice, authority, an optional `ForecastRegistration`;
  - a **QuadTemporalStamp** (physical valid, collection, availability and record time), and `supersedes`.
- **UU terms** (L720–725): `ReferenceClass{ε}`, `CatchAll`, `FlipMargin{probability: NotStated}`,
  `NotDecisionRelevant`.
- **Guards** (L747–756): G-UU, G-EXEC, G-DISC, G-MNPI, G-ABS (negative evidence only with coverage ≥ Medium and
  q ≥ q_min), G-AOA, G-SUPPORT, G-CONS.

**Transplant note.** franken_pipelines should copy the labels, the "implemented" definition, the prefix discipline, the
Claim struct and NL-1…NL-8 with only domain renames (see §8 of this digest).

---

## 1. §11 Lodestar: exploration and Bayesian prospectivity (L1100–1491)

**(1) Mission.** Lodestar estimates where undiscovered economic deposits are and what the next survey or drill program
is worth. It does this with an effort-aware ("thinned") marked point process that refuses absolute probabilities where
effort or analogue transfer is unidentified (L1104–1114).

**(2) Core object model** (`fmine-explore`, L1134–1149)
- `DepositRecord{id, geom, deposit_type: TypeProbs (catalogue + novel slot k*), marks: MarkRecord (tonnage, compositional
  grade, depth, style; censored when sub-economic), discovery: Option<DiscoveryEvent{year, method, company, doc}>,
  aggregation_rule: RuleId, provenance: ProvenanceDag}`. One USGS aggregation rule applies identically to labels,
  marks and outputs, and its hash is checked (A5, L1372).
- `EffortRecord{id, method, geom, valid: TimeInterval, spec: MethodSpec (line spacing, depth of investigation,
  detection limits, hole depth, sample medium), source, coverage: High|Medium|Low|Unknown}`. This record is what makes
  absence computable.
- `CovariateField{ingredient: Source|Energy|Pathway|Trap|Preservation|Cover, realizations: RealizationSetId, support,
  evidence}`. Covariates are always *realizations* from stochastic interpolation or inversion, never one raster.
  Deterministic interpolation halves the apparent variance (L1167–1169).
- `ElicitationRecord{tract, experts, protocol: IDEA, n90_n50_n10, seeds_scored}`. Elicitation is itself scored.
- `TractMap{version: SemVer, tracts, alternatives: HypothesisSetId}`. Each map version is a Claim, and map
  uncertainty is structural KU (L1177).
- **Absence classes A0–A4** (L1151–1159). Each class has a type, a likelihood treatment and a knowledge state:

  | Class | Meaning | Treatment |
  |---|---|---|
  | A0 | Not looked | Contributes nothing; `not_observable` |
  | A1 | Looked, insensitive (q ≤ q_min) | ≈ nothing, with the hazard logged |
  | A2 | Looked, sensitive, nothing found | −∫λπ penalty |
  | A3 | Found sub-economic | A positive point plus a mark upper bound |
  | A4 | Effort suspected but unrecorded | Manski bounds π ∈ [0, π_era]; an "unknown known" |

- **Output artifacts:**
  - `IntensityPosterior{basis: Public|Full}` (L1195);
  - `SearchUpdate{mode, before, after, d_posterior, hypothesis_reweights, mass_moved_elsewhere}`, an append-only
    claim pair (L1277–1278);
  - `PortfolioCertificate` (L1302–1303);
  - `LaplaceCertificate` (L1459);
  - `VoiStatus::Indeterminate` (L1258).
- **Bitemporality and versioning:**
  - hindcasts freeze evidence and labels "as known at T" by a bitemporal as-of query (L1314);
  - an MNPI leaf keeps a Claim MNPI until that leaf's public-release valid time (L1346–1347);
  - the economic filter `M_econ(deck)` is versioned (L1229).

**(3) Algorithms and mathematics** (L1173–1196, L1211–1308)
- **Adopted architecture** (B2 verdict table, L1123–1132):
  - pixel ML (RF/GBT/CNN) is *refuted as object of record*: no probability semantics, it treats unlabelled cells as
    negatives (SCAR), it proxies past effort, and it degrades leave-one-terrane-out. It survives as a cross-fitted
    covariate and a proposal generator;
  - the mineral-systems model becomes the **noisy-AND factorization of log-intensity**;
  - a POMDP is used at prospect scale only (≲10² km², ≲10² holes);
  - **N0 = MapMark4-degenerate tract model** (negative-binomial counts × grade–tonnage pdfs) is the null, the parity
    oracle and the deterministic fallback.
- **Intensity:**
  - log λ_k(s) = α_{k,τ} + Σ_i log p_{k,i}(s) + w_k(s);
  - p_{k,i} = logistic(γᵀz_i), a noisy-AND over Source, Pathway, Trap and similar ingredients;
  - w_k is an **SPDE-Matérn latent field** (LGCP) on a 2D continental or nested 2D/3D district mesh;
  - **hierarchical partial pooling** across terranes, θ_{k,τ} ~ N(θ_k + GP_terrane(d(τ,τ′)), Σ_k), with
    σ_τ ≈ 1–1.5 (GB-07).
- **Marks:**
  - a spliced **lognormal body plus GPD tail** for tonnage, and **ilr**-transformed compositional grade;
  - a growth(era, age) multiplier on reported tonnage;
  - truncation below the reporting threshold.
- **Thinning:**
  - π(s,m,t) = 1 − exp(−H), where H = Σ_j ∫ e_j(s,τ) q_j(m, cover, τ) dτ;
  - q_j is hierarchical by era and footprint, and discovery-method labels are **competing hazards**.
- **Likelihood:** ℓ = Σ_obs log[λπf] − ∫∫ λπf. "The integral is where absence lives" (L1191).
- **Inference:**
  - Laplace / **INLA-lite**: Newton on the latent field for each hyperparameter point (log-concave, PO-LODE-4);
  - supernodal LDLᵀ with symbolic reuse;
  - CCD or grid over hyperparameters, with mixing over covariate realizations;
  - **HMC/NUTS** fallback at district scale;
  - **simulation-based calibration (SBC) is mandatory**;
  - Vecchia approximation or a coarse mesh as the kill fallback (KILL-LODE-3).
- **Novel-type mass by Good–Turing:** ε_type ≈ n₁/N (GB-09).
- **Outputs:**
  - **P(≥1 economic undiscovered) = 1 − E_post[exp(−Λ_econ,undisc)]**, with the expectation *outside* the
    exponential (GB-03, L1226);
  - undiscovered metal as a **compound Cox sum** by Monte Carlo (L1240–1245).
- **Preposterior VOI** (L1249–1263):
  - VOI(o) = E_y[max_a E[U|y]] − max_a E[U];
  - net = VOI − cost − delay;
  - nested Monte Carlo with **common random numbers and control variates**, reporting the Monte Carlo SE;
  - the VOI sign is reported only when it is resolved at 2·SE;
  - entropy-based EOI is a secondary column, never the ranking key.
- **Bayesian search after negative drilling** (L1265–1278):
  - `SearchMode::Cox`: λ′ = λ(1 − d), with **no upward renormalization elsewhere**;
  - `SearchMode::SingleTarget{anomaly}` (Koopman): p′_i = p_i(1 − d_i)/(1 − Σp_j d_j), used only when existence is
    asserted, and that assertion is itself a Claim;
  - hole detection d = P(intersects the alteration *footprint*) × P(recognized), never 1;
  - the "AF447 failure" (overstated d clears ground too hard) is guarded by displaying the d posterior.
- **Drill-portfolio selection** (L1281–1307):
  - the coverage objective F(S) = E_post[Σ V(m)(1 − Π(1 − d_h))] is monotone submodular;
  - **lazy greedy (CELF)** gives (1 − 1/e) under cardinality, and cost-benefit greedy plus best singleton gives
    (1 − 1/e)/2 under a knapsack;
  - with pad, parent-hole and wedge set-up costs no ratio is claimed. **Bundle greedy** runs instead, with a
    **data-dependent upper bound** OPT ≤ F(Ŝ) + max Σ δ_h(Ŝ), bounded by the LP relaxation of a fixed-charge
    knapsack (Leskovec 2007);
  - cost enters only as a constraint, never subtracted inside the guaranteed objective (L1300–1301).
- Potential-field inversion: linear Bayesian; EM/IP is deferred (L1170–1171).

**(4) Uncertainty, evidence, claims, gates, calibration**
- Every output is a Claim with representation, evidence class, calibration flag, UU term, validity (price deck and
  economic-filter version), basis and confidentiality (L1213–1220).
- P(≥1) is reported as P10/P50/P90 *of the probability itself*, with:
  - an AOA flag;
  - a Manski pair when unknown-effort area exceeds 10% of A;
  - a top uncertainty driver (L1231–1236).
- **Refusal ladder** (L1237–1238): if dissimilarity > d_max or the effort gate fails, the output is `Interval{Manski}`
  or `Refused(NoClaimInDomain)`, never a point probability.
- **Base-rate sanity rule** (L1120–1121): a model implying a materially better hit rate than about $218M per discovery
  and 2–3 Tier-1 discoveries a year is presumed miscalibrated.
- **Assumptions ledger A1–A7**, each with a test and an if-false action (L1364–1374). A2, **effort ignorability**, is
  tested by asking whether lagged effort predicts post-T discoveries. If it does, the model switches to a
  preferential-sampling joint model or Manski widening (L1206–1209).
- **Dual-basis posterior for MNPI** (L1339–1362):
  - Public and Full bases are computed separately, and only Public leaves the wall;
  - *the difference between bases is itself MNPI*;
  - model weights trained on MNPI are MNPI;
  - a capability gate stops junior-equity decisions consuming Full-basis claims.

**(5) Decision and value logic**
- **Decisions served** (L1104–1108): hold, acquire, earn into or drop ground; which program to fund and when to stop;
  the undiscovered endowment behind option value, through the §23 CapitalProgram.
- **Loss asymmetry** (L1109–1114): both false "cleared" and false "hot" are false certainty and cost more than missed
  upside.
- **EV** includes lead-time discounting (15.7–17.9 years), P(develop | discovered) and deal terms (L1250).
- **Never value with the median** (GB-05, L1425–1431): a median-valued EV of −$1.95M flips to +$5.75M at the mean.
  Only portfolio CVaR may overrule EV.
- **"Limiting ingredient" explanation** argmin_i p_i (L1235): "the trap proxy is the binding constraint here".
- Undiscovered metal is an `Ensemble` Claim on the **shared realization index**, so capital allocation joins it with
  price paths under common random numbers (L1244–1245).
- Processing end-members carry different shadow values: single-refractory ounces are worth more when roaster capacity
  binds (L1354–1358).
- GB-04 (L1413–1423) worked VOI: an IP survey is worth $0.62M gross and +$0.22M net. The flip is at false-positive rate
  ≈ 0.38, because "graphite and clays are chargeable".

**(6) Agent surfaces.** No section-specific verbs. Outputs are typed artifacts (`SearchUpdate`, `PortfolioCertificate`,
`LaplaceCertificate`, Claims with `Refused(...)`) consumed through the generic verbs `fmine decide card`, `fmine forecast
register/score` and `fmine claim why/trace` (L6791–6797).

**(7) Gates and milestones**
- **Proof obligations:**
  - PO-LODE-1: adding effort with no discoveries never increases λ_undisc (metamorphic);
  - PO-LODE-2: an exact count identity;
  - PO-LODE-3: mesh-refinement invariance within 2%;
  - PO-LODE-4: log-concavity certificate;
  - PO-LODE-5: MapMark4 parity, KS < 0.02;
  - PO-LODE-6: Koopman identity;
  - PO-LODE-7: SBC;
  - PO-LODE-13/14/15: greedy ratio, VOI sign at 2·SE, brute-force bound checks (L1452–1465).
- **Gates GATE-LODE-P1…P6** (L1467–1474):
  - P1: synthetic coverage ±3 points;
  - P2: MapMark parity;
  - P3: beats N0 and pixel ML on held-out point-process log score, with the gain concentrated in low-effort strata;
  - **P4: ≥60% of area-weighted effort digitized at coverage ≥ Medium before any absolute probability leaves the lab;**
  - P5: metamorphic suite 100%;
  - P6: a 10⁶-node fit in < 1 h.
- **Kills KILL-LODE-1…4, each with a deterministic fallback** (L1476–1481). KILL-LODE-2: if the effort gate is
  unreachable in 6 months, ship Manski bounds plus a *digitization VOI list* as the product.
- Milestone **M4** (L7801–7812): a Nevada public-district model, a temporal hindcast, a live deal evaluated before the
  decision.

**(8) Falsifiers and bets**
- BET-08 "exploration is an options portfolio" and BET-09 "thinning beats pixels where it matters" (L361–362).
- The hindcast prediction table (L1332–1337) says what would kill each component:
  - thinning gain not concentrated in low-effort strata;
  - pixel ML winning even leave-one-terrane-out (KILL-LODE-1);
  - mineral-systems structure adding nothing out-of-terrane, so it is ornamental;
  - (b) not beating N0.
- The **count-of-positives rule** (L1327–1329): fewer than about 15 post-T discoveries means "cannot discriminate", and
  the report must say so.

**(9) Clever ideas to transplant**
- Typed absence classes, with Manski bounds for "suspected unrecorded effort". The digitization of legacy effort is
  itself ranked by VOI.
- The likelihood integral as the home of negative evidence. Cover enters *detection*, never *existence* (L1199–1200).
- Two typed search modes. Renormalization elsewhere happens only when existence is asserted.
- P10/P50/P90 of a probability, plus the "limiting ingredient" explanation field.
- Submodular selection with a *data-dependent certificate* instead of a claimed ratio.
- Dual-basis posteriors, and "the difference is confidential".
- Base-rate sanity rules, and SBC as a mandatory gate.
- A hindcast protocol with frozen as-of evidence, blocked and leave-one-region-out splits, and an explicit
  count-of-positives power check.

**(10) Pipeline analog: `Wildcat`, with its thinning engine reused for threats and leaks**

*Primary analog, **Wildcat**: throughput-origination prospectivity.* A gathering-and-processing company's volumes are
the undiscovered deposits. They are wells that producers will drill and turn in line (TIL) on dedicated acreage.
Transmission and liquids lines face the same question for shipper demand.
- **Records:**
  - `WellRecord{well_, pad_, operator, bench/landing zone, lateral_ft, spud, TIL date, marks: EUR, IP30, GOR, b-factor,
    decline; censored when shut-in or uneconomic}`;
  - `PermitRecord`, `RigActivity` and the DUC inventory as `EffortRecord`s with method, valid time and coverage;
  - `AcreageDedication{ded_, geometry, term, MVC, release rights}`;
  - `TypeCurveField` as covariate realizations;
  - `PlayMap{version, alternatives}`, the analog of TractMap.
- **Point process:** λ(s,t) of TIL wells. Marks are EUR, which is heavy-tailed, so GB-05's "never value with the
  median" applies directly.
- **Thinning** is producer development effort, driven by price, rig count, capital budget and the operator's inventory
  ranking.
- **Absence classes:**
  - A0: undrilled acreage;
  - A1: drilled, but to a different bench (a Wolfcamp A result says little about a Bone Spring bench);
  - A2: a delineation well with poor results;
  - A3: a producing but sub-economic well;
  - A4: activity reported in investor decks without permits, or state databases that lag by months. Use Manski
    bounds.
- **Loss asymmetry:** overbuilding for "hot" acreage strands capital and leads to MVC disputes. Underbuilding loses
  dedications to a competitor.
- **VOI:** waiting a quarter for a producer's drilling plan before committing to a compressor station; buying a data
  license; negotiating data-sharing clauses.
- **Submodular siting:** laterals, trunklines and compressor stations "cover" future wells under budget, with shared
  set-up costs. A trunkline or station is the "pad"; a lateral off it is the "wedge daughter". Use bundle greedy with
  the LP-bound certificate, or a small fixed-charge MILP.
- **Dual basis:**
  - `Public`: state permits and production (Texas RRC, NM OCD, ND DMR), FracFocus;
  - `Full`: producer-confidential development plans and nominations;
  - the walls follow FERC Standards of Conduct and NDA terms, and the Public−Full difference is confidential.
- **Hindcast:** freeze at T and score TILs in (T, T+3 yr]. Use leave-one-play-out splits in place of
  leave-one-terrane-out, compare thinned against pixel-ML acreage scores, and apply the count-of-positives rule.

*Secondary analog: undiscovered threats on the pipe.* The same `fpipe-thin` engine estimates the population of
*undetected* injurious defects on a segment, given ILI tool POD by feature type.
- **Absence classes:**
  - A0: an unpiggable segment never assessed;
  - A1: MFL-axial run over axial cracks or SCC, which is looked-but-insensitive;
  - A2: EMAT or crack-tool run, clean;
  - A3: a sub-critical crack colony found;
  - A4: "hydrotested 1968" with no test chart, the non-TVC record problem under 49 CFR 192.607/192.624 reconfirmation.
    Use Manski bounds.
- **Illustrative card, GB-01-P** (my numbers): a 10-mile segment with prior Λ = 0.3 injurious SCC colonies.
  - MFL-axial only (q ≈ 0.05): H = 0.05, π = 0.049, Λ_undisc = 0.285, so P(≥1) = 0.248.
  - Add an EMAT run (q ≈ 0.7): H = 0.75, π = 0.528, Λ_undisc = 0.142, so P(≥1) = 0.132.
  - The naive "inspected = clean" answer is ≈ 0.
- **Leak search.** `SearchMode::SingleTarget` applies when a leak is *asserted*, for example a confirmed
  mass-balance or line-pack loss plus an aerial methane plume. Koopman updates over candidate spans then do
  renormalize. `SearchMode::Cox` applies to an unknown count of small leaks; a clean patrol or OGI survey then does not
  push mass elsewhere.
- The AF447 failure maps to "cleared by a survey whose detection limit (kg/h) could not see it". The detection-limit
  posterior is shown with every clearance.

---

## 2. §12 Corebox: drilling, sampling, QA/QC and assays (L1493–1643)

**(1) Mission.** Corebox owns layer L0: immutable, bitemporal observations with characterized error. "Everything in
Strata, Lodestar and Touchstone is only as good as Corebox's error models", and it is where MNPI is born (L1495–1496).

**(2) Core object model** (`fmine-drill`, `fmine-qaqc`, table L1498–1513)
- **`Collar`** has a CRS position *with survey method and accuracy*: "position accuracy is an error model, not a
  comment". It also carries planned vs actual and embargo state.
- **`Survey`** records instrument (gyro, magnetic multishot, single-shot, none), a magnetic interference flag, run
  direction and an error model.
  - "No survey" is a state, never an assumed straight hole.
  - A magnetic survey in magnetite-bearing ground is `Suspect` until a gyro check; shifts > 30 m are on record.
- **`Interval`** records recovery % *with method*, lithology, alteration and logger (human, scanner, or ML model with
  version). Each logger is a separate evidence source, and ML logs stay `ModelledUncalibrated` until scored against
  human relogs.
- **`Sample`** treats support (mass, length) as first-class and keeps chain of custody.
- **`AssayResult`:**
  - **method = measurand**. Fire assay, PhotonAssay, cyanide-soluble, 4-acid and sequential Cu leach are different
    quantities and are never merged silently;
  - values may be censored (<DL, >UL);
  - `qaqc_regime` is one of None, Partial or Current;
  - a method changeover is a covariate (Kibali's CPA reads +2.7% against fire assay);
  - mass fractions outside [0, 1] are refused on import (Porgera held S > 100%).
- **`QaqcInsertion`:**
  - CRM certified mean, σ_C and σ_L;
  - blanks and duplicates by stage, and umpire assays;
  - insertion rates are QP-policy TARGETs reported as target vs achieved *with denominators*;
  - textbook defaults are `PolicyDefault`, never compliance.
- **`Density`** records method and moisture state. "Density is a field, not a constant."
- **`LabCertificate`** keeps the signed original in CAS, or the explicit state `LimsDirectNoCertificate`; the
  no-certificate share per domain is reported.
- **`GeometTest`** (Bond indices, SMC A×b, PRI, QEMSCAN) sits on composites with explicit support.
- **`GeotechLog`** holds ordinal indices, which are never averaged (INV-014).
- **`TwinPair`** records separation, techniques, per-pair CV_AVR%, RMA slope and a paired test. Separation over 5 m
  renders `WeakTwin`, and the twin study is a Claim over its pairs.

**(3) Algorithms and mathematics** (L1515–1567)
- **Minimum-curvature desurvey with ISCWSA-style error propagation** gives every interval a positional covariance
  (L1517–1519).
- **Domain-respecting compositing** checks conservation of Σ length × grade on every set (PO-CORE-2, to 1e-12).
- **Interval-tree overlap joins.** frankenpandas has none (L1522–1524).
- **Censored data:**
  - Tobit-style likelihood, or Kaplan–Meier/ROS for descriptives;
  - **DL/2 substitution is refused** (G-CENS);
  - censored fitting is a build item.
- **Embargo by default.** Every assay starts `Embargoed{wall}`, and release is a human act citing the public release.
- **Bias tests:**
  - a recovery–grade bias test per (domain, campaign, method);
  - campaign-vs-campaign Q–Q comparisons;
  - in/out survey-run consistency and collar-vs-DTM residuals.
- **Gy's theory of sampling** (L1538–1551):
  - σ²_FSE = (1/M_S − 1/M_L)·c·f·g·ℓ·d³, with a calibrated form K·d^α·(1/M_S − 1/M_L);
  - K and α are Claims with calibration methods. The default K = 470, α = 1.5 is `Assumed`, which makes the nomogram
    `Speculative` because K spans 1 to > 10,000 in lode gold;
  - the nomogram is `OutsideValidity` at grades other than its calibration grade;
  - fewer than 30 increments is flagged.
- **Error decomposition** (L1552–1565):
  - field, coarse and pulp duplicates give stage variances, with **CV_AVR%** as the canonical statistic;
  - HARD and AMPD are derived views;
  - Thompson–Howarth plots need N ≥ 50 and carry the label "optimistic";
  - with no field duplicates the state is `FieldDuplicateAbsent`, and the decomposition is non-identifiable;
  - CRMs measure bias and blanks measure contamination.
  - The decomposition drives the **geological vs sampling nugget split** in Strata and the reconciliation measurement
    nodes.
- **QA/QC as sequential evidence** (L1569–1608):
  - a CRM rule is policy data naming **SD basis** (σ_C, σ_L or running S_W) and **test** (single-value k·SD or the
    CANMET batch-mean test);
  - the same ten-result batch gives 10 warnings and 8 failures on σ_C, 3 and 0 on σ_L, and a CANMET pass. **Bias
    magnitude with its interval is always reported beside pass/fail**;
  - Westgard-like pattern monitors run alongside;
  - a **dispersion-collapse monitor** (running SD well below certified, a possible tampering sign) opens an
    *integrity-scope* investigation, not a recalibration;
  - an **anytime-valid e-process** runs per (CRM, lab, method);
  - umpire assays feed a hierarchical inter-lab bias term.

**(4) Uncertainty, evidence, gates**
- A **failure cascade** down the provenance DAG (L1590–1598): a failed batch flips results, then composites, then
  projections, then claims to `stale`/`conflicted`, within one anchor (PO-CORE-4). "A known known is revocable."
- `CommittedFlagged` batches: Strata decides explicitly whether they enter.
- Sample retention is a data gate. Where originals were discarded, re-assay is impossible "and the state says so".
- **"Control absent" periods are first-class**: Cortez stopped outside check assays 2015–2021.
- **G-TWIN** (L1602–1606): twin-derived corrections may feed only Full-basis internal projections without QP
  acceptance.
- An **RC smearing monitor** proposes diamond twins.
- G-CORE-2 (L1630): nothing enters L0 without a characterized error model or an explicit `Uncharacterized` status.

**(5) Decision and value.** When the sampling share of the nugget exceeds policy, Helm offers "improve the sampling
protocol" beside "infill drilling", priced by the same EVSI (L1562–1565). Measurement improvement competes with more
measurement.

**(6) Agent surfaces.** Obligation **`OB-LAB`** (L1607–1608): a dispatched sample must resolve to a result or a declared
loss, so missing samples are never silent. InvestigationCases are opened automatically. Embargo release is a human act.

**(7) Gates.**
- PO-CORE-1: desurvey within 1 mm per 1,000 m against a textbook oracle.
- PO-CORE-3: no method merge without a `MeasurandMapping` claim.
- PO-CORE-5: embargoed results never reach a Public basis (L1632–1638).
- GATE-CORE-01: 10⁵ holes and 2×10⁷ intervals, full rebuild ≤ 15 min, as-known-at query from one anchor.
- GATE-CORE-02: on synthetic QA/QC streams, injected 1-SD drift is caught within the documented delay with false alarms
  ≤ α; injected variance collapse (0.3 of certified) is caught; the CRM scorer reports every SD basis plus bias
  (L1640–1643).
- No milestone tag in-section. Corebox is a prerequisite for Strata (M3+) and reconciliation (M1–M2).

**(8) Falsifiers.** None is stated as a BET. The implicit falsifiable claims are the GATE-CORE-02 detection-delay and
false-alarm targets.

**(9) Clever ideas**
- "Position accuracy is an error model, not a comment", and "No survey is a state."
- Method = measurand, with a lint against silent merges.
- Rule text is a versioned metric-definition registry entry: the same blank rule reads "and" in one report and
  "either/or" in another (L1581–1582).
- Report pass/fail on *every named SD basis* plus the bias interval.
- Dispersion collapse is an integrity alarm.
- A revocable-known-known cascade through the provenance DAG.
- Control-absent periods recorded as data.
- Measurement-protocol improvement priced by EVSI against more sampling.
- One error-model discipline for *every* quantity measurement in the operation (§12.5 table, L1610–1623): truck
  payloads, belt weightometers, cross-belt analysers, plant samplers, stockpile surveys, doré, concentrate draft
  surveys.

**(10) Pipeline analog: `Pigtrap`, the inspection and measurement evidence layer (L0)**
- **Records** (proposed prefixes in §8):
  - `IliRun{run_, tool: MFL-axial | MFL-circ/TFI | UT-WM | UT-CD | EMAT | geometry/caliper | IMU/XYZ, vendor,
    performance spec (POD/POI/sizing tolerance at certainty, per feature class), speed profile, sensor-loss %, data
    quality report}`;
  - `IliFeature{ftr_, odometer, clock, depth %wt, length, width, feature class, censored below the reporting
    threshold}`;
  - `WeldAlignment`, which matches ILI odometer to girth welds and above-ground markers with a **positional
    covariance**. This is the exact desurvey analog;
  - `Dig{dig_, NDE method = measurand (laser scan, UT grid, pit gauge, phased-array UT, MPI), field depth, coating
    condition, soil, photos}`;
  - `UnityPair`, the ILI-vs-field pair (the TwinPair analog);
  - `RepeatRunPair`, a feature matched across runs for growth;
  - `CpReading` (test station, CIS on/off, DCVG/ACVG, rectifier);
  - `CouponRead` / `ErProbeRead`;
  - `GcSample` (spot cylinder vs online GC, calibration-gas certificate, C1–C6+, N₂, CO₂, H₂S, H₂O, Btu, SG);
  - `MeterProve` (meter factor, prover, repeatability);
  - `EfmRecord` (flow-computer audit trail);
  - `Hydrotest{pressure, duration, chart present?, spike?}`;
  - `MaterialRecord{grade, YS/UTS, CVN, seam type, TVC status}`;
  - `AerialMethaneSurvey{detection limit kg/h}`;
  - `Patrol`, `DepthOfCover`, `SoilSample`.
- **Method = measurand.** MFL depth, UT wall thickness and field laser depth are different quantities. A
  vendor/tool-generation changeover is a covariate.
- **Censoring.** Features below the ILI reporting threshold are censored. Never substitute threshold/2.
- **Embargo.** CEII and security-sensitive data (FERC CEII, TSA directives), and shipper-confidential data.
- **Gy analog.** Hydrocarbon sampling: GC spot sampling with retrograde condensation in cylinders; automatic liquid
  sampling with proportional increments, mixing and profile tests (API MPMS Ch. 8 class). Model the increment count,
  the sample-to-lot mass ratio and the heterogeneity explicitly.
- **QA/QC as sequential evidence:**
  - GC calibration against certified reference gas, with the SD basis named;
  - meter-factor control charts with an e-process;
  - ILI unity residuals per vendor and tool with an e-process;
  - a **dispersion-collapse** monitor for flatlined transmitters or EFM, which opens an integrity-scope case (fault
    or tampering);
  - a failed prove or GC calibration cascades: affected volumes, allocations, imbalances and invoices turn
    `conflicted` and are superseded by prior-period adjustments, never edited.
- **Control-absent periods**: no prover verification 2019–2021, or ILI vendor performance never field-verified.
- **RC smearing analog**: an ILI speed-excursion or sensor-liftoff monitor that marks spans `degraded POD`.
- **`OB-LAB` becomes `OB-DIG` / `OB-REMEDIATE`**:
  - discovery and response clocks by condition class (49 CFR 192.933 for gas, 195.452(h) for liquids, as updated by
    the 2019 and 2022 rules);
  - each ILI-reported condition resolves to a dig, a pressure restriction, a repair or a documented engineering
    deferral, so nothing goes silent.
- **The §12.5 table analog:**
  - crude truck run tickets (BS&W, gravity, temperature correction);
  - LACT, coriolis and ultrasonic meters;
  - manual vs radar tank gauging;
  - line pack computed from SCADA P/T;
  - NGL product samples;
  - marine cargo with shore vs ship figures and a **vessel experience factor**, the "per-truck bias calibrated
    against the weighbridge" analog;
  - storage inventory (p/z, observation wells).

---

## 3. §13 Strata: the Subsurface Belief Ledger (L1645–2047)

**(1) Mission.** Strata holds the authoritative *belief* about the subsurface as evidence plus a small, hash-addressed
spec (interpretation, fields, transfer cards). Block models and realizations are regenerable, receipted projections,
never stored truth (L1685–1700).

**(2) Core object model**
- **B1 verdicts** (L1647–1656):
  - the kriged block model is **killed as authority** but survives as the mandatory `Estimator::DeclaredOk` projection
    with bit-for-bit parity, "so the QP signs on familiar ground";
  - simulations are "the exchange currency", never truth;
  - a generative hierarchical belief object, with staged ("cut") inference, a hypothesis set and catch-all, and
    procedure certificates, is the authority, merged with an event-sourced data-plus-recipes substrate;
  - "reproducibility is not validity" (L1654).
- **Layers L0–L5** (L1687–1694):

  | Layer | Content | Mutability / authority |
  |---|---|---|
  | L0 Evidence | Corebox records | Append-only, bitemporal |
  | L1 Interpretation | Structural framework, faults with chronology, several **domain partitions** (grade, oxidation, geomet, geotech, hydro), alternative hypotheses with weights plus catch-all | Versioned; each version a signed human `AttestedInterpretation`. **Software never edits L1.** |
  | L2 Property fields | Anamorphosis, decorrelation (MAF/PPMT), nested anisotropic covariance, trend, **hyperparameter particles with weights**, measurement-error model, method-bias terms, reconciliation bias hyperprior | Versioned |
  | L3 Transfer cards | Recovery(CuAS/CuT), throughput(A×b), PRI(TOC), UCS(Is50), density(S, Fe), Hoek–Brown, each with `ValidityDomain` and colour | Versioned |
  | L4 Projections | Block models, realizations, wireframes, entropy maps, classification-support metrics | Immutable, content-addressed, regenerable, cached; **not authority**; each has a `ProjectionReceipt` |
  | L5 Twin geometry | Depletion epochs, design solids, anthropogenic bodies (stockpiles, heaps, TSF) | Epoch-indexed events plus projections |

- **`BeliefSpec`** = L1 + L2 + L3 + an evidence cut + a seed root, KB–MB in size (L1696–1697).
- **The QP snapshot triple** `(EvidenceCut, SpecHash, Vec<ProjectionReceiptHash>)` plus a human `CompetentPersonAct`
  (L1698–1700). An independent QP must reproduce everything from the triple alone (GATE-STRATA-G5).
- **Types** (L1704–1733):
  - `EvidenceCut{record_seq, valid_time, qaqc_policy: PolicyHash, exclusions}`;
  - `BeliefSpec{cut, seed_root, structure, hypotheses: Vec<(HypothesisId, Weight)>, catch_all, partitions, fields,
    transfers}`;
  - `Additivity{Extensive | MassWeighted | VolumeWeighted | NonAdditive{blend} | Ordinal | Categorical}`;
  - `AttributeSpec{unit, measurand, additivity, censoring}`;
  - `Support{Point | Interval | Composite | Block | Smu | Panel | Stope | Bench | Parcel}`;
  - `Estimator{DeclaredOk | Sk | Etype | Quantiles | ProbAbove | Realization(u32) | SimulatedGc{pattern, dig} | Luc |
    Uc | Dgm}`;
  - `ProjectionRequest`;
  - `ProjectionReceipt{request, spec, code, det, merkle_root, conservation: ConservationWitness, validation:
    ValidationStats, color, staleness, mnpi}`. Validation covers swath, NN-vs-estimate bias, kriging efficiency,
    **typed slope {RegressionTrueOnEstimate | Rma}**, ρ(Z, Z*), variance ratio, OK-vs-DGM grade–tonnage deviation and
    variance reproduction;
  - `Staleness{Fresh | Stale{since, cause} | Superseded}`.
- Imported legacy models record their age and re-reporting shell. Silent fixes such as Loulo's negative-grade reset
  become `ModellingDecision`s (L1741–1744).

**(3) Algorithms and mathematics**
- **Conditional-bias argument, GB-11** (L1658–1683):
  - E[Z | Z* = z*] = m + b(z* − m). Selecting blocks on an estimate selects its errors;
  - substituted: an estimated 2.0 g/t yields 1.8 at b = 0.8, 1.5 at b = 0.5, and 1.1 at b ≈ 0.1;
  - b ≈ ρ for variance-restoring estimators such as LUC (E355), so slope must be *measured per domain against
    grade-control truth*;
  - **slope alone is not enough**: ρ can be 0.5 with b ≈ 0.9–1.0 (L1673–1675).
- **Change of support** (L1746–1777):
  - simulate at ≤ SMU/4 per axis;
  - **regularize in physical space**: back-transform each node to density and concentrations, then
    M_V = Σwρ, Q = Σwρz, g = Q/M. **G-STRATA-11** refuses averaging normal-score, ILR, MAF or PPMT values across
    supports;
  - density is a field, with CV_T² ≈ CV_V² + CV_ρ²;
  - the **information effect** comes from `Estimator::SimulatedGc`: on each realization, simulate the blasthole grid
    with measurand error, re-estimate, classify by the operating rule including minimum mining width, then account
    the *true* tonnes and metal sent where;
  - non-additive variables (hardness, recovery) aggregate an additive proxy (specific energy) and transform at the
    end;
  - grade is remapped only as metal and tonnes, with exact overlap fractions.
- **Regenerate, don't store** (L1779–1831):
  - stored: evidence, spec, particles and ≤ 64 B/block of summaries;
  - regenerated: realization tiles, bit-identical from `(SpecHash, r, tile key)` with a keyed counter-based RNG
    (Philox `StreamKey`) plus conditioning by kriging, `real_r = Z_uc(r) + K(data − Z_uc(r)@data)`;
  - **soft contacts keep common random numbers**: innovations are keyed on a domain-free background stream, and domain
    fields are blended with w = σ(φ/ℓ), Z = (wZ_a + (1−w)Z_b)/√(w² + (1−w)² + 2w(1−w)ρ_ab). This is a
    variance-preserving partition-of-unity blend, so a 5 m contact move changes metal continuously (target ρ ≥ 0.90,
    BD-317);
  - simulation engines: turning bands, FFT moving average and SGS. SPDE/GMRF is used only for hyperparameters and
    coarse fields, because 3D nested-dissection fill grows as n^{4/3};
  - sparse VDB bricks (8³ leaf) with **columnar per-attribute chunks** and a per-brick Merkle root for incremental
    diffs.
- **GB-10** (L1813–1822): storing is 4 TB per version, while regenerating 10⁸ blocks × 100 realizations takes
  ≈ 5.2 min on 64 cores at 2 µs/node. The flip comes at c_node > 50 µs, more than 20 full-ensemble queries a day, or a
  regulator mandate.
- **GB-12** (L1824–1831): common random numbers at ρ = 0.95 cut the SD of a before/after difference from 14.1 to
  3.2 koz, about 20× fewer realizations.
- **Reconciliation inside Strata** (L1853–1874):
  - **grade control is an observation, not a peer model**;
  - **multi-support kriging with heteroscedastic measurement error**: Σ_j λ_j(C̄(v_i, v_j) + δ_ij σ²_ε,i) + μ =
    C̄(v_i, V), with C̄ evaluated by product Gauss–Legendre quadrature along desurveyed segments and a non-zero
    blasthole bias as its own drift term;
  - the "GC model" is the projection at T_gc via `as_of_decision`;
  - F1 = proj(spec@T_gc)/proj(spec@T_resource) over as-mined volume, and F2 = plant/proj(spec@T_gc);
  - residuals update **domain-period bias hyperpriors**;
  - **importance reweighting of hyperparameter particles**, with a refit when ESS < 0.3·N;
  - new holes recompute only dirty bricks, and realization indices persist;
  - a contradiction raises a posterior-predictive e-value surprise; the volume becomes `conflicted` pending human
    re-interpretation.
- Elements table (L1833–1851):
  - censored likelihood for As and Hg;
  - CuAS/CuT modelled as ratios in log-ratio space;
  - capping is a logged `ModellingDecision` with metal-at-risk;
  - ordinal geotechnical indices use `Estimated` colour only;
  - multiple partitions are first-class.

**(4) Uncertainty, evidence, gates**
- **Certificates** (L1980–1985):
  - `TonnageGradeCertificate`: grade derived as metal ÷ tonnes, P10/P50/P90 plus Monte Carlo half-width, procedure
    checks;
  - `VolumeEnclosure`: interval divergence theorem;
  - `ConservationWitness` and `RegenerationWitness` (per-brick BLAKE3);
  - `ClassificationSupportPack`: evidence *for* the CP act, never a class label;
  - `ReconciliationWitness`: a forecast registered before outcome, the PIT value and the e-process state.
- **Guards G-STRATA-1…11** (L1987–1999):
  - support mismatch;
  - frame mismatch;
  - conservation > 1e-9;
  - regeneration hash mismatch, which marks the tile `Corrupt`;
  - new evidence after the cut, which marks it `Stale`;
  - extrapolation beyond k × range;
  - particle degeneracy;
  - contradiction;
  - constants substituted for below-detection values;
  - transform-space averaging.
- **Failure-mode fallbacks** (L2028–2033):
  - an infeasible simulation publishes `DeclaredOk` + LUC/DGM labelled `UncertaintyUncharacterized`;
  - degenerate hyperparameters fall back to an equal-weight ensemble of at least 3 QP-declared variograms;
  - a calibration failure widens by measured variance inflation, never a silent F-multiplier.

**(5) Decision and value.**
- GB-11 shows why selecting on point estimates is a value leak.
- GB-12 makes "did the new drilling change the decision?" statistically answerable.
- The `SimulatedGc` estimator gives recoverable resources as the decision actually experiences them.
- Exploration-stage instantiation (L1876–1883) uses the same types from first hole to closure.

**(6) Agent surfaces.**
- `ProjectionRequest`/`ProjectionReceipt` is the API.
- `fmine verify` replays certificates from the snapshot triple (L1980, L6799).
- `as_of_decision(T)` queries.

**(7) Gates and milestones** (L2013–2026). Strata starts at M3 (month 12), and "S+n" is the Strata month:
- ✖ G0 frankensim spike (S+5);
- G1 parity: `DeclaredOk` vs reference OK within 1e-6, desurvey within 1 mm/1,000 m (S+6);
- G2 bit-identical regeneration across 3 runs × 2 machines, with 10⁷ blocks × 100 realizations ≤ 3.3 min (S+7);
- ✖ G3 calibration: 80% panel intervals cover 0.72–0.88 over ≥ 50 panels, an injected 5% F2 bias recovered within
  ±2%, and an injected 8% bias reduced below 2% in 12 periods (S+8);
- G4: 10⁸ blocks out-of-core, and +100 holes recompute ≤ 5% of bricks (S+10);
- ✖ G5: an independent QP replays from the triple within 1 day (S+12).

PO-STRATA-1…11 (L2001–2011) cover determinism, conditioning, conservation, Krige's dispersion relation, parity,
calibration, incremental ≡ from-scratch, volume enclosure and reweighting. Strata is **not on the wedge's critical
path**: the wedge consumes vendor block models as observations (L2025–2026).

**(8) Falsifiers.** BET-10 "Regenerate, don't store", falsified if regulators require stored realizations *and* storage
dominates cost (L363). Other falsifiers: GB-11's flip (b ≥ 0.95 *and* ρ ≥ minimum *and* tonnage at cut-off within
tolerance means simulation buys little) and the G3 calibration kill.

**(9) Clever ideas**
- **The authority is a small spec plus evidence; models are receipted projections.**
- The snapshot triple makes independent replay a gate.
- Software never edits the interpretation layer.
- Typed support and additivity, with refusal of transform-space averaging.
- The information-effect estimator.
- **Common random numbers across belief versions**, including the soft-contact blending trick that keeps pairing at
  boundaries.
- Measured, typed regression slopes (RMA vs true-on-estimate) with a lint.
- Particle reweighting with an ESS guard.
- Observations at multiple supports in one conditioning system.
- Contradiction leads to `conflicted` and a human.
- A Merkle-diff incremental recompute.
- A frankensim posture table (Lift/Bridge/Pattern/Oracle/Don't, L1912–1945) plus rules R-1…R-3 (L1947–1958): no
  authority type mentions a sibling's type, and kernels take a cancellation closure. This is directly reusable for
  how franken_pipelines consumes frankensim (hydraulics, thermal) and frankensuite crates.

**(10) Pipeline analog: `Girth`, the Pipe-Wall and Integrity Belief Ledger over linear-referenced segments**
- **The space is 1D measure plus clock position**, on linear referencing (PODS/UPDM-style stationing, girth welds as
  anchors).
- **Support enum:**
  - `Point{measure, clock}`, `Feature`, `Joint(~40 ft)`, `Segment`, `DynamicSegment(attribute-homogeneous)`;
  - `CouldAffect(HCA/MCA)`, `Station`, `Meter`, `System`;
  - temporal support: `Instant | Hour | GasDay | Month | ContractTerm`.
- **L0** is Pigtrap.
- **L1, the attested interpretation:**
  - the pipe tally and alignment sheets become a `SegmentSpec` with *alternatives and weights* wherever records are
    not TVC. Seam type ∈ {DSAW, HF-ERW, LF-ERW, seamless, unknown} with a catch-all; grade; wall; coating; install
    year; class location; HCA/MCA membership;
  - software never edits the MAOP of record or the pipe tally; the integrity engineer signs;
  - **several partitions over one alignment**: corrosion domains (coating × soil × CP), cracking-susceptibility
    domains (SCC: coating type, temperature, distance downstream of compression; LF-ERW pre-1970 seams), geohazard
    domains, pressure-cycling (fatigue) domains.
- **L2, property fields:**
  - random fields along the line for wall loss, corrosion growth rate (hierarchical by domain), crack density,
    coating condition and CP potential;
  - hyperparameter particles;
  - **per-tool, per-vendor measurement-error and bias models** from unity pairs;
  - reconciliation bias hyperpriors.
- **L3, transfer cards with validity domains:**
  - burst: ASME B31G, modified B31G, RSTRENG effective area, DNV-RP-F101;
  - cracks: API 579 / CorLAS-class FAD assessments, Paris-law fatigue, SCC growth;
  - dent strain (B31.8 nonmandatory appendix);
  - corrosion rate vs CP and soil;
  - a B31G card evaluated on a crack is `OutsideValidity`.
- **L4, projections:**
  - dig lists;
  - per-feature failure-pressure-ratio (FPR) distributions;
  - per-joint probability of exceedance (P(depth > 80% wt by t), P(P_f < 1.1·MAOP));
  - re-assessment intervals, MAOP reconfirmation views, segment risk.
  - Each carries a `ProjectionReceipt` with **unity-plot slope and ρ per tool/vendor/domain**.
- **L5, twin geometry:** repairs (Type A/B sleeves, composite wraps), cutouts, replacements and reroutes. These are
  "depletion epochs": replaced pipe leaves the belief.
- **GB-11-P, the dig-selection analog** (illustrative, my numbers):
  - true feature depths N(25, 10²) %wt; MFL sizing σ_e ≈ 7.8 %wt (±10% at 80% certainty);
  - b = 100/(100 + 61) ≈ 0.62;
  - a feature reported at 60% wt has expected true depth 25 + 0.62·35 ≈ 47% wt;
  - so digs selected on reported depth will "find the tool over-called" even with an unbiased tool, and under-called
    deep features hide in the reported-shallow population. The conditional slope must be measured per tool and domain
    from unity pairs, and decisions should use the posterior, not reported depth vs threshold.
- **`SimulatedDig` estimator** (the information-effect analog, and the core of the gym's integrity environment). On
  each realization of the true defect population:
  1. simulate an ILI run with the tool's POD and sizing error;
  2. apply the operator's dig and repair criteria;
  3. account the *true* failures prevented or missed and the cost.
- **Regenerate, don't store.** Realizations of defect populations for 10⁵ miles are keyed by (segment, joint, r).
  Common random numbers make "did the new ILI run change the dig plan?" answerable. Soft-contact blending applies when
  a coating-change station or domain boundary is uncertain.
- **Change of support:**
  - P_f across features aggregates as 1 − Π(1 − p_i) under declared dependence, never averaged;
  - max depth is non-additive;
  - growth rates are aggregated in mils/yr, not in a log or normal-score space.
- **Reconciliation inside Girth:**
  - "ILI is an observation, not a peer model". ILI at feature support and field NDE at grid support are conditioned
    jointly;
  - F1-P = ILI-predicted vs dig-measured over the dug population;
  - F2-P = predicted failure population vs observed leaks, ruptures and hydrotest failures;
  - residuals update vendor/tool bias hyperpriors;
  - a contradiction (a seam weld found where L1 says seamless, the records failure exposed at San Bruno in 2010)
    raises a surprise e-value; the span becomes `conflicted` and needs a human re-interpretation.

---

## 4. §14 Highwall: geotechnics and ground control (L2049–2216)

**(1) Mission.** Highwall computes slope, excavation and seismic evidence, tracks instrument evidence state, and
evaluates TARP triggers. It never signs off safety: "the geotechnical engineer and the EoR sign", and a stale instrument
is `not_observable`, never "stable" (L2051–2056).

**(2) Core object model**
- **Rock-mass inputs from Strata** (L2060–2066): geotech partition, RQD, joint condition, UCS fields via the UCS(Is50)
  card, GSI/RMR/Q as *ordinal* fields with elicitation records, and Fisher or Bingham joint-set fabric with persistence
  and spacing distributions.
- **Material models are cards with validity domains** (L2067–2069): Hoek–Brown, Mohr–Coulomb equivalents, and
  ubiquitous-joint anisotropic models.
- **Card rules** (L2070–2083):
  - water is counted once: `water_basis: dry_normalised | as_logged`, and LEM with explicit pore pressure accepts
    only dry-normalised inputs;
  - the Q card is valid for tunnels, so open-pit use is `OutsideValidity`;
  - UCS = k·Is50 with k ≈ 20 is `Assumed`;
  - indices are never the sole design input;
  - **model currency**: every analysis carries its date and review state. Carlin's 11 Feb 2024 GQ7CN highwall
    failure (~1 Mt) rested on a 2008 geology model and unreviewed 2018 analyses.
- **The TARP automaton** (L2117–2121): per-domain registered policy data with levels Normal/L1/L2/L3, trigger
  predicates over instrument evidence, and required responses. FrankenMining raises **`OB-TARP`** obligations and
  records responses, and never executes.
- **Instruments are packet-plane streams with calibration and staleness monitors** (L2114–2116): prisms, radar, InSAR,
  GNSS, extensometers, inclinometers, TDR, piezometers, microseismic.

**(3) Algorithms and mathematics**
- **Bench-scale kinematics** (L2089): stereographic planar, wedge and toppling admissibility, Monte Carlo over
  orientation, persistence and friction, giving P(kinematic release) per bench face. Those forecasts are registered
  and scored against mapped failures.
- **Limit equilibrium** (L2090, L2094–2095): Bishop simplified, Janbu, Spencer and Morgenstern–Price on 2D sections
  cut from the belief ledger. Known answers come from ACADS-style benchmarks with pinned oracles.
- **Shear-strength-reduction FEM** only via the frankensim bridge, once Mohr–Coulomb or Hoek–Brown exists upstream
  (L2092).
- **Underground** (L2099–2110):
  - Mathews/Potvin stability graph (hydraulic radius vs N′) as a card;
  - ELOS dilution forecasts scored against cavity scans;
  - support demand vs capacity distributions;
  - **Gutenberg–Richter b-value and activity rates** with anytime-valid change detection after blasts;
  - caving deferred.
- **Time-of-failure** (L2129–2131): inverse-velocity (Fukuzono 1/v → 0) only as registered, scored forecasts, never
  "failure at 14:20".
- **Coupled radar plus VWP precursor** (L2132–2136). Effective stress σ′ = σ − u falls at depth first, so a
  pore-pressure rise past its TARP step together with positive radar acceleration raises a registered hydro-mechanical
  precursor alert.
- **Pore-pressure sensitivity of FoS** (L2144–2155). The implicit-function derivative for Bishop:

  ∂F/∂u_k = −[Σ_i w_ik b_i tanφ′_i / m_α,i] / [Σ_i W_i sinα_i − Σ_i T_i sinα_i tanφ′_i / (F² m_α,i²)]

  - The second denominator term (the implicit dependence of m_α on F) matters: without it the sensitivity is 10–14% low.
  - **Use 1:** linearized ΔFoS = Σ J_u,k Δu_k between full solves, with a full re-solve when |ΔFoS| > 0.02.
  - **Use 2:** rank drain holes and new piezometers by |J_u,k|·σ_u,k.
- Hydrogeology: confined Darcy via the bridge. Unconfined/Richards flow is a gap, built as a pragmatic 2D/quasi-3D
  model (L2140–2143).

**(4) Uncertainty, evidence, gates**
- **PoF only with an admissible reference class or vetted model**; otherwise a flip margin with the probability *not
  stated* (L2055–2056, G-HIGH-2), e.g. "FoS reaches 1.0 if rᵤ > 0.32" (L2090).
- **Acceptance criteria are site policy data** (L2091): `dac_basis ∈ {FoS, PoF, FoS+PoF}` with a nullable
  `pof_threshold`. PoF is shown beside an FoS-only criterion as evidence, never as the criterion.
- **Three-valued trigger evaluation** (L2126–2128): `Triggered | NotTriggered | Indeterminate`.
  **Indeterminate escalates like Triggered** for notification, while being labelled honestly.
- Rainfall and pit-lake-level triggers are allowed. "Creep will stabilise" is never a default, it is a scored
  hypothesis (Vaiont, L2122–2125).
- **PO-HIGH-6:** PoF comes from realizations, never from a fitted FoS distribution (L2190). GB-39 shows that normal vs
  lognormal fits give 5.6% vs 3.8%.

**(5) Decision and value.**
- **GB-39** (L2192–2213):
  - mean FoS 1.35 passes the FoS criterion;
  - strength-only sd 0.12 gives PoF 0.2%;
  - adding sparse-piezometer pore-pressure uncertainty (sd 0.22) gives PoF 5.6%, which fails an illustrative 5%
    policy;
  - two more piezometers (sd 0.18) give 2.6%, which passes.
  - So instruments have quantifiable VOI, and the card shows it beside the engineer's acceptance.
- Under an FoS-only policy the section passes, and the PoF is evidence.

**(6) Agent surfaces.** `OB-TARP` obligations (acknowledge and escalate). FMINE-REF-404 for stale instruments.
Registered forecasts for kinematics, time of failure and precursors.

**(7) Gates and milestones** (L2158–2190)
- **Gates:**
  - GATE-HIGH-01: LEM within ±0.01 FoS on benchmarks, plus a planar-slip metamorphic identity
    FoS = (cA + (W cosα − U) tanφ)/(W sinα);
  - GATE-HIGH-02: TARP automaton 100% on synthetic scenarios including stale and conflicted instruments;
    Indeterminate never maps to NotTriggered;
  - GATE-HIGH-03: ≥ 1 year of registered kinematic forecasts with reliability.
- **Kills:**
  - KILL-HIGH-1: engineers reject probabilistic outputs. Fallback: deterministic FoS with sensitivity tables, flip
    margins and an opt-in probability view;
  - KILL-HIGH-2: no Mohr–Coulomb upstream. Fallback: LEM-only, with engineers' numerical results ingested as attested
    results.
- **Guards** G-HIGH-1…5 (L2173–2179): no FoS without pore-pressure provenance; PoF needs a reference class; cards
  out-of-box are refused; inverse-velocity needs a calibration record; a stale TARP input is Indeterminate.
- **POs** PO-HIGH-1…6, including **PO-HIGH-4**: `geotechnical_signoff` false in every output, by type plus a grep-style
  test.
- **Milestone M5** (L7814–7826): Highwall TARP automata at the first sites.

**(8) Falsifiers.** KILL-HIGH-1 is effectively the adoption falsifier for BET-05 (honest uncertainty is adoptable,
L358). GATE-HIGH-03 tests kinematic forecast reliability.

**(9) Clever ideas**
- **Three-valued triggers with Indeterminate escalating.**
- The stale ≠ stable property test on virtual time.
- PoF only with a reference class, otherwise a flip margin.
- Acceptance criteria as policy data with a declared basis.
- **Implicit-function sensitivities emitted by every solve**, used for cheap linearized updates and for ranking new
  instruments by |J|·σ.
- Coupled multi-sensor precursors.
- Model-currency rendering, where a stale basis shows on the card.
- "Water counted once" lint against double-counting a factor.
- Time-of-failure only as a scored forecast.

**(10) Pipeline analog: `Hoop`, integrity safety analytics, geohazards and leak-detection TARPs**
- **Doctrine.** Hard-false flags `integrity_signoff`, `return_to_service_authorized` and `maop_of_record_claim`. The
  integrity engineer and the operator's qualified personnel sign. Stale SCADA or LDS telemetry is `not_observable`,
  never "no leak".
- **Cards over Girth projections:** burst (B31G family), crack FAD, dent, strain and fatigue, each with validity
  domains.
- **"Counted once" lints:**
  - never stack the design/class-location factor already inside MAOP onto a defect-acceptance factor without
    declaring it;
  - never double-count tool tolerance in both a growth-rate posterior and a sizing-error term;
  - **model currency**: every analysis behind an MAOP or a deferral carries its record basis and review date (San
    Bruno's record error is the canonical lesson).
- **Slope-design analog, defect acceptance:**
  - PoF = P(P_f(d, L, σ_flow, growth, t) < P_op) from Girth realizations, never from a fitted normal (PO-HIGH-6
    analog);
  - acceptance as policy data with `acceptance_basis ∈ {FPR, PoF, FPR+PoF}`;
  - the regulatory response thresholds (e.g. predicted failure pressure ≤ 1.1 × MAOP as an immediate condition in
    192.933) are rendered as *evidence for* the engineer's decision.
- **Underground and slope analog, geohazards:** landslide crossings, river scour and depth of cover at crossings,
  subsidence (longwall mining under pipelines is a literal mining interface), fault crossings, frost heave.
  Instruments: inclinometers, strain gauges, InSAR, IMU bending-strain repeat runs, rainfall thresholds.
- **TARP automaton, three uses:**
  1. **Control-room leak detection** (CPM per API RP 1130/1175 class practice): rate-of-change, mass balance,
     pressure-point analysis, RTTM.
     - Alarms are evaluated three-valued. Communication loss, stale telemetry and column-separation ambiguity are
       `Indeterminate`, which **escalates like Triggered**.
     - This addresses the Marshall 2010 failure mode, where alarms were rationalized as column separation and the
       line restarted.
     - Levels map to AOC (192.605(c)), emergency (192.615/195.402) and required pressure restrictions.
  2. **Geohazard TARPs.**
  3. **CP outage and pressure-cycling TARPs.**
  - All raise `OB-AOC` / `OB-RESTRICT` obligations that the system records and never executes.
- **Inverse-velocity analog:** remaining-life forecasts for cracks (fatigue/SCC) and slope movement at crossings, only
  as registered, scored forecasts.
- **Coupled precursor:** a pressure-drop rate plus flow imbalance plus DAS acoustic or fiber temperature anomaly, or
  rainfall plus inclinometer acceleration plus pipe strain at a crossing.
- **J analog:**
  - each burst or FAD solve emits ∂FPR/∂depth, ∂FPR/∂length, ∂PoF/∂σ_tool, ∂PoF/∂growth and ∂P_f/∂toughness;
  - linearized updates follow new ILI data between full solves;
  - the next dig, re-run, material-verification test (192.607) or strain gauge is ranked by |J|·σ.
- **GB-39-P** (same structure): a segment passes on FPR at reported depth, fails on PoF once sizing tolerance and
  growth uncertainty are realized, and passes again after a repeat run or a dig narrows σ. That gives the VOI of the
  re-inspection.

---

## 5. §15 Pushback: mine planning and optimization under uncertainty (L2218–2649)

**(1) Mission.** Pushback answers "what to mine, when, and where each tonne goes". Every plan states its optimization
gap, its sampling gap and its calibration gap (L2220–2228).

**(2) Core object model**
- **B3 verdicts** (L2230–2238):
  - **H3a**, the deterministic chain (kriged model → LG/pseudoflow → revenue-factor shells → MILP → DCF), is
    *rejected as decision basis*. It is kept as parity baseline, skeleton generator and the single-deck rendering
    codes require ("VSS is undefined without it");
  - **H3b**, COSMO-style simultaneous stochastic optimization, is conditional adopt through the three-arm VSS gate.
    The default engine is SAA over the BZ LP relaxation with non-anticipativity by Lagrangian or progressive hedging;
  - **H3c**, EVSI on discrete commitments, is adopted narrowly. A whole-mine POMDP is rejected: published successes
    are 2D, synthetic and noiseless, and wrongly abandoned 32% of multi-body cases;
  - **H3d**, hierarchical decomposition with certified gaps, is the architecture;
  - **H3e**, policy search over a frozen geometric skeleton, is the tactical layer.
- **Types** (L2259–2274):
  - `PlanCertificate{plan, model digest, opt_set, primal, bound: Option<CertifiedBound>, opt_gap, saa: SaaGap, vss:
    VssCertificate, execution: ComplianceAdjusted, calibration: Calibrated{ledger_ref} | Uncalibrated |
    Miscalibrated{correction}, color, refusals}`;
  - `CertifiedBound{value: Interval<Money>, kind: ClosureExact | BzLpRelaxation | Lagrangian{iters} | PdlpDualRepair |
    SaaStatistical{conf, batches}, witness, verified_by}`;
  - `VssCertificate{det_plan, sto_plan, eval_set, n_eval, vss_oos, vss_in_sample, optimism, truth_vss}`. Its
    constructor refuses eval_set == opt_set or unpaired draws;
  - `ShadowPrice{constraint, units, dual, valid_range}`.
- `UntrustedCandidate`: an external plan (Whittle, Deswik, COMET, Gurobi) imported and verified (L2335–2343).
- `EFFECT-DIGLINE` prepared effects (L2496–2497). `DesignSolid` in L5 (L2350).

**(3) Algorithms and mathematics**
- **Three-gap identity** (L2244–2248):

  reported − true = (z_model − z*_model) [optimization gap, verified dual bound] + (z*_model − z*_population) [sampling
  gap, SAA CI] + (z*_population − z_truth) [calibration gap].

  "The third term is often the largest in mining" (L2250).
- **Solver stack** (L2298–2321):
  - `pitflow`: **Hochbaum pseudoflow** on i64 CSR with an overflow guard Σ|v| < 2⁶², implicit precedence arcs from
    slope templates, and parametric λ warm-started across revenue factors. It returns the cut *and* the flow, so
    closure is independently checkable. Target: 10⁷ blocks in ≤ 120 s;
  - `bz`: Bienstock–Zuckerberg partitions for PCPSP;
  - `lag`: Lagrangian or proximal bundle method, where every iterate is a valid dual bound;
  - `toposort`: TopoSort (Chicoisne 2012) plus local search for incumbents;
  - `pdlp`: restarted PDHG with diagonal preconditioning, and a **certified bound by dual repair plus outward
    interval rounding**;
  - `milp`: a small bounded dual simplex plus best-bound and diving. The limit (≤ 10⁴ variables, ≤ 500 binaries) is a
    design limit (NONGOAL-006);
  - `stoch`: SAA, Kantorovich scenario reduction, **Mak–Morton–Wood bounds**, VSS_oos and progressive hedging, with
    disjoint optimization and evaluation sets enforced by type;
  - `cutoff`: Lane seed plus CMA-ES policy search;
  - `mpc`: shift and week receding horizon, ≤ 5 s;
  - `compliance`: beta-binomial plus e-process.
- **Lab oracles only** (L2325–2333): HiGHS, CBC, MineFlow, OR-Tools PDLP. Fixtures are frozen and never regenerated
  from the candidate, and no oracle appears in the runtime or CI dependency graph.
- **Hierarchy** (L2282–2297):
  - strategic: annual or triggered;
  - tactical: monthly or quarterly with hysteresis triggers;
  - short-term: weekly or per shift;
  - cadences differ by ≥ 12× and ≥ 4×;
  - re-solve only on a trigger (e-process alarm, price leaves its band, an event);
  - **plan churn is a KPI**.
- **Blend and destination LP** (L2370–2378):

  max Σ_t δ_t[Σ x_spt(NSR_sp − c_proc − c_haul(t)) − Σ c_mine m_st − f_t]

  - subject to capacity, an **energy constraint Σ x·E_s ≤ P·H** (specific energy from the hardness proxy), deleterious
    caps, closure on m, grade-binned stockpile inventory balances, and NAF cover ≥ r·PAG;
  - NSR = Σ g·R·payable·(price − TC/RC) − penalties − royalty(price).
- **Design choices** (L2381–2447):
  1. recovery per source domain, which keeps the problem linear;
  2. hardness as additive kWh/t (**H-ADD**, ±8%, a hypothesis);
  3. stockpile bins, with a **McCormick relaxation** of exact bilinear mixing as the certificate (gap ≤ 1%);
  4. grind modes as convex combinations of (Q, ΔR);
  5. all payables in NSR; by-product treatment is presentation only;
  6. royalties on the same price draw;
  7. **blend windows** both as linearized per-block penalties in pit optimization and as hard caps in scheduling,
     plus **two-sided windows with campaign mode y_{p,t}**: L(y)·Σx ≤ Σa·x ≤ U(y)·Σx, with a switch cost
     c_switch·|y_t − y_{t−1}|;
  8. the **curvature correction** E[f(g)] − f(E[g]) ≈ ½f″σ², whose sign follows f = g·R(g), not R (L2418–2423);
  9. route-split variables under shared capacity;
  10. inter-complex haulage with a **shadow toll** where ownership differs across an arc;
  11. reagent supply as a mined stream, and TSF capacity as a constraint.
- **Lane's cut-off theory** (L2449–2470):
  - g_m = h/((p−k)y), g_h = (h + (f+F)/H)/((p−k)y) with F = δV, and g_k likewise;
  - the operative cut-off is the median of the three per capacity pair, iterated on V;
  - with grade-dependent recovery it is a fixed point g = cost/(net·R(g));
  - **Lane is seed and explanation, policy search refines it, the LP is arbiter**;
  - PO-PUSH-15: the mill-hour dual equals (f+F)/H with endogenous life;
  - an M0 check reproduces seven published cut-offs and catches the $/t vs $/st trap (×0.90718).
- **Grade control** (L2480–2497): destination = argmin expected loss over the posterior (Verly/Isaaks), with:
  - dig lines shifted by blast movement before classification;
  - a morphological minimum-mining-width constraint;
  - expected loss over the hypothesis mixture when several interpretations are live.
- **Schedule compliance** (L2499–2517):
  - k_t ~ BetaBinomial(n_t, α, β) with a site → pit → horizon hierarchy and covariates;
  - a wide prior ("as low as 30%" is an anecdote, not a base rate);
  - each period's forecast registered and scored by PIT and coverage;
  - plans scored under a **compliance kernel K(plan, state)** with substitution to adjacent blocks at grade ratio ρ;
  - a plan that wins only without K is "brittle";
  - sequence debt is tracked.

**(4) Uncertainty, evidence, gates**
- Calibration ≠ Calibrated forces colour ≤ Estimated and refuses the P(target) headline (G-PUSH-6).
- **Guards** (L2521–2532), evaluated in order:
  - G-PUSH-1: never price a safety constraint;
  - G-PUSH-2: no gap shown without a verified bound;
  - G-PUSH-3: gap > 5% means "heuristic plan", and **the word "optimal" is banned**;
  - G-PUSH-4/5: VSS on the opt set refused; VSS CI including 0 means the deterministic plan stays default;
  - G-PUSH-7/8/9: AISC without FA certificates is watermarked; a top-3 sensitivity input that is `Assumed` gets the
    banner "decision rests on assumption X"; ARD unknown blocks a NAF destination;
  - G-PUSH-10: superseded slope claims make the plan `Stale`.
- **Monitors M-PUSH-1…6** (L2534–2540): ensemble PIT, compliance e-process, F-factor drift, price band, churn, solver
  regression.

**(5) Decision and value**
- **"Profit" = E[discounted FCF]**, and at enterprise level E[ΔNAV per share], never accounting profit (L2276–2278).
- **AISC/oz is never the objective.** High-grading, deferring sustaining capital or reclassifying capital as growth can
  lower it while destroying NPV. It may enter as a constraint, and its shadow price is always published as "$ NPV per
  $/oz of AISC target" (L2474–2478).
- One `aisc(rules_version, inputs)` function serves plan and actuals (L2473).
- **GB-13:** the early-life mill cut-off doubles from 0.254 to 0.508 g/t because of opportunity cost, and a 0.40 g/t
  parcel stockpiled 12 years is worth +$3.7/t.
- **GB-14:** VSS_oos is $93M with CI [78, 108], vs $140M in-sample, so $47M is optimizer's curse. An under-dispersed
  arm (σ × 0.6) gives CI [−5, 29], and stochastic value is not demonstrated.
- **GB-15:** a 2.31% optimization gap, a 2.2% sampling gap and amber calibration (24 of 30 covered, p = 0.073), so the
  headline stays `Estimated`.
- **GB-16:** "the plan number is not a forecast". 95 koz planned becomes 87.0 koz forecast under compliance 0.53 and
  ρ = 0.82.

**(6) Agent surfaces.**
- `fmine plan certify <plan>` produces the three-gap certificate (L6795).
- MPS export plus certificate request.
- `UntrustedCandidate` import, verified by std-only `fmine-verify`, which recomputes the objective independently and
  ignores a claimed bound without a dual witness (L2335–2343).
- Prepared effects `EFFECT-DIGLINE`, never pushed to the FMS.

**(7) Gates and milestones** (L2619–2640). Months are counted after Pushback starts at M4 = month 18:
- GATE-PUSH-PIT1: MineLib UPIT exact (+2 months);
- ✖ KILL-PUSH-PIT: within 5× MineFlow, 10⁷ blocks ≤ 10 min (+4). Fallback: super-block aggregation, "never a runtime
  foreign dependency";
- ✖ KILL-PUSH-BZ: within 1% in ≤ 1 h (+6);
- GATE-PUSH-TOPO: ≤ 3% on 80% of instances (+6);
- ✖ KILL-PUSH-MILP (+8);
- ✖ KILL-PUSH-PDLP (+9);
- ✖ **GATE-PUSH-STO**: the calibrated-arm VSS_oos CI excludes 0 *and* the miscalibrated arms trip M-PUSH-1 (+10).
  Fallback: drop COSMO-scale; keep deterministic plus robust overlay plus policy search;
- GATE-PUSH-BLEND;
- GATE-PUSH-COMP: 24-month hindcast with 80% PI coverage in [0.70, 0.90];
- KILL-PUSH-CAL.

PO-PUSH-1…15 (L2542–2553) cover closure feasibility, max-flow = min-cut, shell monotonicity, dual validity with outward
rounding, schedule feasibility, SAA coverage, VSS disjointness, replay determinism, and **metamorphic laws**: price up
means pit ⊇; capacity up means value non-decreasing; a duplicated scenario is invariant; money rescaling leaves the plan
unchanged. **M6** (L7828–7838) delivers a stochastic LOM evaluation calibrated by M2–M5 reconciliation, with pit limits
equal to MineFlow optima.

**(8) Falsifiers and bets**
- BET-11 "Certified gaps beat optimal-looking plans", falsified if planners reject gap certificates as noise after two
  cycles (M6, L364).
- BET-12 "One scenario currency", falsified if correlated-scenario allocation picks the same portfolio as
  independent-NPV ranking in more than 90% of resamples (L365).
- Assumptions A-PUSH-1…5 with their measurements (L2621–2627).
- Hypothesis "plan churn causes low compliance" (L2295–2296).

**(9) Clever ideas**
- **The three-gap ledger.**
- **The VSS certificate with type-enforced disjoint, paired evaluation**, plus a three-arm test (calibrated,
  under-dispersed, truth).
- "Optimal" banned above a 5% gap.
- **UntrustedCandidate**: certify incumbents' plans instead of competing with them.
- Lab oracles never in runtime, fixtures never regenerated.
- Closed-form theory (Lane) as explanation card, with the LP as arbiter and a PO tying the dual to the theory.
- Ratio metrics never as objectives, with shadow prices published.
- Campaign-mode two-sided windows.
- The curvature (Jensen) correction with sign by f″.
- Shadow tolls across ownership boundaries.
- The compliance kernel and "brittle plan" flag.
- Plan churn as a KPI.
- Metamorphic solver laws.

**(10) Pipeline analog: `Looping`, expansion, capacity, commercial and routing planning under uncertainty**
- **Questions:** what to build or contract (loop, compression add, lateral, processing train, fractionator, storage,
  dock); when (FID and in-service vs producer ramp, open-season and precedent-agreement outcomes, permitting); and
  where each molecule or barrel goes (routing, plant routing, firm vs interruptible allocation, NGL routing to Mont
  Belvieu vs Conway, crude to Cushing vs the Gulf Coast).
- **The three-gap PlanCertificate transplants unchanged.** The calibration gap comes from the track record of volume
  forecasts. Producer and shipper forecasts are historically optimistic, so they form a reference class; MVC shortfall
  history and in-service slippage feed it too.
- **Hierarchy:**
  - strategic: annual capital program and system build-out;
  - tactical: monthly maintenance outages, storage injection and withdrawal plans, contract renewals, interruptible
    sales;
  - short-term: the gas day, with NAESB cycles (Timely, Evening, ID1, ID2, ID3) and line-pack MPC; for liquids, the
    monthly batch schedule and nomination deadlines.
  - Separation rules and the plan-churn KPI apply to re-scheduling.
- **Solver map:**
  - closure/pseudoflow's role goes to **min-cost and multicommodity network flow** (an exact, checkable kernel);
  - steady-state gas networks are **nonconvex MINLP** (Weymouth/Panhandle p₁² − p₂² = K·Qⁿ, compressor maps). Use
    SOCP or McCormick relaxations as certified bounds, the same certificate move as the stockpile McCormick;
  - **gas-quality and crude/NGL blending is the classic bilinear "pooling problem"** (Haverly), with McCormick bounds
    plus a binned-LP incumbent;
  - liquids batch scheduling is a small MILP within the ≤ 500-binary ceiling;
  - expansion is a fixed-charge network-design MILP, small enough for `fmine-lp::milp`-class code;
  - SAA plus VSS gate over volume and price scenarios, and PDLP for large LPs.
- **UntrustedCandidate:** import results from Synergi, Stoner/SPS, PipelineStudio or TGNET-class hydraulic tools and
  commercial optimizers. An independent verifier recomputes feasibility (pressure limits, MAOP, compressor envelopes,
  quality windows) and the objective.
- **Blend and destination LP analog:**
  - sources are receipt points and plant outlets; destinations are delivery points, plants and markets;
  - **two-sided quality windows**: Btu or Wobbe, CO₂, N₂, H₂S, H₂O and hydrocarbon dew point, mirroring the roaster SS
    and CO₃ windows;
  - **campaign mode** is **ethane recovery vs rejection** per plant, with a switch cost and the frac spread as the
    driver;
  - route-split covers plant A vs B and direct vs treated;
  - inter-system arcs across JV or affiliate ownership carry **shadow tolls** plus the filed tariffs (FERC, or state for intrastate lines);
  - the TSF-capacity analog is produced-water disposal, acid-gas injection or CO₂ disposal capacity;
  - the "reagent supply stream" analog is fuel gas and electric power.
  - NSR becomes **netback** = hub price − tariffs − fuel and L&U − processing fee − T&F. All NGL purity products are
    in the netback.
  - POP and keep-whole shares and royalties take the *same price draw* as revenue.
- **Curvature correction analog:**
  - MVC revenue = tariff × max(V, MVC) is convex in V, so valuing at mean volume understates the floor;
  - compressor fuel is convex in flow;
  - so evaluate per realization, or apply the second-order term.
- **Lane analog (partial).** For finite dedicated acreage, connection sequencing under capacity limits has a
  Lane-like opportunity cost of capacity time. The operative constraint can be gathering, processing or
  takeaway/market. Lane is the explanation card, and the LP duals on plant inlet, residue takeaway, NGL takeaway and
  compression HP are the arbiter.
- **Ratio metrics never objectives:** $/Mcf, EBITDA, DCF coverage and leverage. The AISC "reclassify sustaining as
  growth" trap maps to the MLP-era maintenance-vs-growth capex classification that inflated distributable cash flow.
  Publish the shadow price of any coverage or leverage constraint.
- **Dig-line analog: batch interface cuts on refined-products lines:**
  - destination of interface material (product A, product B, transmix) = argmin expected loss over the
    interface-position posterior from densitometer and gravitometer data;
  - "blast movement shift before classification" becomes "transit-time and line-fill shift before cut";
  - "mixing is a dilution kernel; shifting alone does not recover it" becomes interface growth with distance
    (Austin–Palfrey-class correlations).
- **Schedule compliance analog:**
  - scheduled vs flowed (nominations vs actuals) and imbalances;
  - maintenance-plan and dig-program completion;
  - capital-project in-service compliance. Mountain Valley Pipeline, proposed for 2018, entered service in 2024 at
    roughly double its first cost estimate (verify figures).
  - A capital plan that wins only with on-time in-service is "brittle".

---

## 6. §16 Headframe: the operations twin of record (L2651–3062)

**(1) Mission.** Headframe holds the evidence-backed, staleness-tagged state of the operation: as-built geometry,
blasts, loads, cycles, equipment, air, water and energy. It recommends only through prepared effects, scores OEM and AI
vendor predictions, and has no write path to OT (L2661–2685).

**(2) Core object model**
- **B6 verdict** (L2653–2659): H6.1c is adopted (AHS intersection-token plus safety-bubble DES on LabRuntime,
  `EnergyEnvelope` microgrid co-optimizer, G-HEAD-7 uncured-fill refusal), merged with H6.1d, an event-sourced
  state-transition twin plus MWD and blast-movement assimilation. Smooth cycle-time curves survive only as the
  PO-HEAD-2 analytic ceiling, and real-time closed-loop dispatch is rejected.
- **Strict time model** (L2682–2685): sensor, ingest and anchor time, with per-source clock-drift estimation. Late
  evidence after an anchor seals supersedes projections and never edits history.
- **Records:**
  - survey epochs (DTM, CMS scans, end-of-period surveys, stockpile surveys) with registration error models (L2689–2695);
  - the blast lifecycle design → as-drilled → as-charged → fired → post-blast (L2702–2710);
  - FMS cycles (queue, spot, load, haul, dump, return) with payload bias models, and a **probabilistic load-to-polygon
    join** (L2777–2782);
  - development-round cycle records (L2742–2745);
  - `FillStrength(t)` curves with degradation flags;
  - `DilutionMatrix(stope_type × sequence × wall × n_exposures)` (L2758–2762);
  - reliability records and SAP PM/MM work orders (L2881–2882);
  - telemetry in segment logs `FMT-TELSEG-1`, compacted into anchor-sealed summaries. Graph DB and search are
    projections, never authority (L2970–2972).

**(3) Algorithms and mathematics**
- **As-built:**
  - ICP registration with pose covariance (Kabsch/Umeyama);
  - **surface-to-surface volumes with interval enclosures** (divergence theorem);
  - swell and bulking as uncertain per-domain parameters, because standard F2 misstates when swell is ignored
    (L2691–2698).
- **MWD is free geology** (L2712–2718): penetration rate, torque and specific energy feed hardness and UCS fields via
  per-rig cards, with hierarchical rig bias.
- **Blasting** (L2720–2739):
  - fragmentation: Kuz-Ram x50 = A·K^−0.8·Q^(1/6)·(115/RWS)^(19/30) and the Swebrec fines tail, as per-domain learned
    cards. Image fragmentation is biased against fines;
  - blast movement shifts polygons, and **mixing is a dilution kernel**;
  - PPV = k(D/√W)^−β fitted by Bayesian regression per monitor, with charge-per-delay at a declared exceedance
    probability.
- **Underground** (L2741–2766): a development-rate DES over headings with shared jumbo, charge-up unit and LHD.
  Development metres are a monthly registered forecast, the leading indicator of production shortfall.
- **Haulage** (L2784–2825):
  - GMG time categories; OEE on calendar time;
  - haul-road graph routing (Dijkstra/A*) with OEM rimpull and retarder performance cards;
  - **DES on deterministic virtual time** (LabRuntime) with cycle distributions fitted from FMS data;
  - cross-checks: match factor, the **finite-source machine-repair queue** as analytic bound, and **max-plus cycle
    bounds**;
  - target: 100 trucks × 1 shift in ≤ 10 s;
  - dispatch policies evaluated offline (`linear_sum_assignment`, min-cost flow). RL dispatch counts as a forecast to
    be registered and scored.
- **AHS queueing, GB-40** (L3038–3056):
  - token service s = τ_clear + v₀/(2a_brake) + τ_comms;
  - **Pollaczek–Khinchine** W = ρs(1+C_s²)/(2(1−ρ));
  - staffed-vehicle intrusions ΔT = ν·p·τ·T;
  - result: the cycle goes 24.0 → 25.77 min, −6.9% capacity, ≈ 3.8 Mt/yr. A second lane (M/G/2) nearly eliminates
    the wait.
- **Hoisting** (L2830–2837): capacity = 3,600 × payload ÷ cycle × availability × utilization × fill. The implied
  hidden factor ≈ 0.81 (Kibali) shows each factor must be separately registered. The hoist is a hard constraint with
  its dual displayed.
- **Reliability** (L2857–2882):
  - Weibull for renewal parts and **power-law NHPP** for repairable systems;
  - **Cox PH** with condition covariates (oil, vibration, temperature, payload, haul profile);
  - hierarchical component → fleet → site → company;
  - **right-censoring honoured** (G-HEAD-3);
  - Archard wear V = kFs/H;
  - tyre life with **competing risks** (93.6% of 455 tyres scrapped before wear-out);
  - maintenance DecisionCards priced at avoided downtime × the **bottleneck dual** from Pushback.
- **Ventilation** (L2896–2918): an Atkinson p = RQ² quadratic-loss network solved by Hardy Cross/Newton, Kirchhoff
  checks, heat loads. Requirements are jurisdiction packs with `adopted_standard` separate from jurisdiction.
- **Dewatering:** P(sump > alarm) over the horizon (L2924–2931).
- **EnergyEnvelope** (L2937–2954): a per-period piecewise-linear supply stack (hydro and solar, grid and imports, BESS,
  diesel). Demand Σx(e_grind + κ_O2 S·1[POX]) + hoist/vent/dewater + shovels ≤ Σ P_j,t, with reactive balance and
  **apparent power P² + Q² ≤ S²** as a PWL outer approximation. The power shadow price λ_MWh(t) shifts soft ore,
  deferrable dewatering and hoisting, and prices BESS and solar as `CapitalCandidate`s.

**(4) Uncertainty, evidence, gates**
- Every displayed state is a projection with a staleness tag.
- Vendor outputs enter as `ModelledUncalibrated` until scored (the "Avathon contract", L2678–2681).
- Payload readings without a valid calibration are down-weighted (G-HEAD-6).
- Stale instruments for TARP, ventilation or gas statements are `not_observable` (G-HEAD-4).
- **Safety-semantic refusals:**
  - FMINE-REF-401: no ANFO or emulsion plan in unknown-reactivity or hot ground; only an inhibited-product plan with a
    human authority token (L2768–2773);
  - FMINE-REF-504 / G-HEAD-7: no ring-charge or extraction step beside fill whose `FillStrength(t)` is below
    `UCS_design(exposure)`, or whose QA is missing or conflicted (L2763–2766).

**(5) Decision and value**
- GB-17 (L3003–3021): match factor says 24 loads/h, the queue model says 20.0 (−17%), the DES sits between. Whether to
  add trucks depends on the shovel's ore-face dual.
- GB-18 (L3023–3036): blast-movement monitoring is worth ≈ $0.98M per blast gross, ≈ $0.59M recoverable by shifting,
  against $15k cost.
- GB-40: AHS road widening and staffed-vehicle windows become a quantified DecisionCard.
- Decline vs shaft, diesel vs trolley vs battery, and BESS and solar are `CapitalCandidate`s on the same performance
  cards and realizations.

**(6) Agent surfaces.**
- `EFFECT-*` prepared effects (dispatch targets, blend set-points, dig lines, maintenance timing).
- No OT conduit (G-HEAD-1).
- Read-only OPC UA via a DMZ relay, outbound-only (L2964).
- Per-vendor **prediction scoring ledger** (PO-HEAD-5: every ingested vendor prediction resolves to a score or a
  declared non-resolution).
- Twin-of-record API at M6 "that any agent, Avathon's included, can cite" (L7833).

**(7) Gates and milestones** (L2994–2999)
- GATE-HEAD-01: one year of FMS data, with load-to-polygon join coverage ≥ 95% of tonnes.
- GATE-HEAD-02: DES reproduces 12 months of shift production within ±5% median, with calibrated 80% intervals.
- GATE-HEAD-03: vendor scoring live for ≥ 1 vendor.
- ✖ KILL-HEAD-1: no FMS export access by month 9 of an engagement. Fallback: survey epochs plus FA-certified drivers
  only.
- POs: DES determinism (PO-HEAD-1), DES → analytic queue for exponential components (PO-HEAD-2), volume enclosures
  (PO-HEAD-3), Kirchhoff and fan-point fixtures (PO-HEAD-4).
- Milestone M6.

**(8) Falsifiers.** HYPOTHESIS: MWD-conditioned hardness improves SAG forecasts (L2717–2718). HYPOTHESIS: unshifted dig
lines are a principal loss source (L2489–2490). GB-18's flip is scored on F1/F2 changes after adoption. BET-03
"assurance complements agents" (L356).

**(9) Clever ideas**
- **Twin of record, not twin of control.**
- **Score every vendor's predictions as registered forecasts**: one cross-vendor ledger, "without competing with them".
- A strict three-clock time model where late evidence supersedes.
- A probabilistic load-to-source join.
- Free evidence from operations exhaust (MWD).
- **A DES on deterministic virtual time cross-checked by analytic queues and max-plus bounds.**
- Token/reservation queueing for automation.
- Every multiplicative capacity factor registered separately.
- Dual-priced maintenance.
- An energy supply stack with reactive and apparent-power constraints coupled into the plan LP.
- Safety-semantic refusals tied to belief fields (reactivity, fill strength).

**(10) Pipeline analog: `Linepack`, the hydraulic and operations twin of record**
- **Doctrine.**
  - There is no write path to SCADA or OT. TSA's pipeline security directives require IT/OT segmentation, and the
    Colonial Pipeline 2021 shutdown shows how IT compromise propagates operationally.
  - Recommendations (compressor set-points, line-pack targets, pressure restrictions, nomination confirmations, pig
    schedules) are prepared effects.
  - In the **gym**, a simulated control room or operator model consumes prepared effects with modelled latency and
    compliance. The agent never touches simulated valves directly, which keeps sim-to-real separation honest.
- **Coexist with and score vendors:** SCADA and historians, leak-detection systems, gas management systems, EFM and
  flow computers, ILI vendors (stated POD vs realized), compressor predictive-maintenance and AI optimizers (stated fuel
  savings).
- **Time model:**
  - SCADA timestamp, historian ingest time, and **gas-day close** (gas day 9:00–9:00 Central Clock time);
  - measurement corrections months later are prior-period adjustments that supersede, never edit.
- **As-built:**
  - centerline and depth-of-cover surveys, ROW LiDAR, IMU XYZ;
  - **class-location surveys**: population change triggers class changes with MAOP consequences (192.611), which
    makes them an evidence stream;
  - "depletion epochs" become line-pack and inventory epochs and replaced-pipe epochs.
- **Drill-and-blast analog, construction and maintenance work records:**
  - welding procedures and girth-weld NDT (RT/AUT), hydrotests, HDD crossings, hot taps and stopples, pigging runs;
  - **"MWD is free geology"** maps to **"SCADA is free hydraulics"**: segment pressure drops reveal the effective
    efficiency factor or roughness, so wax, black powder, liquids holdup and partial blockages are inferred
    hierarchically per segment. Cleaning-pig debris volume and black-powder samples are free corrosion evidence.
  - FMINE-REF-401 analog: **no hot-tap or in-service welding plan** where remaining wall or flow conditions are
    unknown or below burn-through limits (API RP 2201-class).
  - G-HEAD-7 analog: **no pressure restoration or uprate** while a composite repair's cure or qualification QA is
    missing, or a required hydrotest record is absent.
- **Load-and-haul analog:**
  1. **Compressor and pump station fleet**:
     - unit availability vs utilization (the GMG time model: availability alone misleads);
     - compressor maps as performance cards (head–flow, surge and stonewall, driver derate with ambient temperature);
     - station HP as the bottleneck constraint with its dual displayed (the hoist analog);
     - electric vs gas-driven compression as a `CapitalCandidate` (decline vs shaft).
  2. **Truck, rail and marine terminals**:
     - crude and NGL truck unloading (LACT bays), rail racks and dock berths are token resources with
       Pollaczek–Khinchine waits (GB-40 analog);
     - match factor becomes trucks per rack and vessels per berth;
     - a DES on virtual time with an analytic M/G/c cross-check.
  - A batch-pipeline segment is itself a single-token resource in sequencing.
- **Reliability:**
  - Weibull, NHPP and Cox PH for recip and centrifugal compressors (valves, rider bands, packing, an analog of tyres
    with competing risks), pumps, mainline valves, rectifiers, meters;
  - Archard-type cards become erosion cards (API RP 14E-class erosional velocity, chokes, elbows, impellers);
  - maintenance priced at the throughput dual.
- **Ventilation analog: gas network hydraulics:**
  - a steady-state nodal solve (Hardy Cross was originally a pipe-network method) with Weymouth, Panhandle A/B or
    AGA fully-turbulent friction, AGA-8 compressibility, Kirchhoff checks;
  - transient line pack by method of characteristics or implicit finite differences;
  - requirements as jurisdiction packs: 49 CFR 192/195 plus state PUC rules, contractual minimum delivery pressures,
    gas-quality tariffs, odorization;
  - thermal analog: ground temperature and soil-thermal cards for heated crude and hydrate risk.
- **Dewatering analog:** liquids dropout, slug catchers, P(slug volume > slug-catcher capacity), hydrate-formation
  probability, produced water in gathering.
- **EnergyEnvelope analog: compression power and fuel:**
  - an electric-drive compression supply stack on ERCOT-like grids;
  - fuel-gas tiers;
  - demand-response windows;
  - liquids pump scheduling on time-of-use tariffs, with drag-reducing agent (DRA) as a substitute for pump power;
  - **Winter Storm Uri (Feb 2021)** is the canonical gas–electric coupling failure: loss of power to gas facilities cut
    gas supply to generators (FERC/NERC 2021 report). The `EnergyEnvelope` coupling should be first-class.
  - **Emissions:** methane (EPA Subpart W, OOOOb/c leak surveys, blowdown events and recompression), with factor
    provenance. Methane-fee regimes enter via scenarios, and their policy status changes, so verify.
- **OT ingestion:** PI-class historians via read-only relay; EFM per API MPMS Ch. 21 audit trail; GC; LDS; GMS
  nominations, confirmations and allocations; ILI deliverables; GIS (PODS/UPDM); Maximo or SAP PM.

---

## 7. §17 Crucible: processing, metallurgical accounting and on-site refining (L3064–3385)

**(1) Mission.** Crucible predicts throughput, recovery, reagent use and product quality from cards with validity boxes,
at processing support. It runs AMIRA P754-grade metallurgical accounting through the same reconciliation engine as the
mine, and keeps custody records to bullion and concentrate. "The plant is where the subsurface belief meets money"
(L3077).

**(2) Core object model**
- **B6 verdict** (L3066–3073):
  - adopted: H6.2b (four-layer versioned `CorrelationCard`s plus N-tank RTD deconvolution, curvature correction and
    two-sided blend windows) and H6.2d (P754 check-in/check-out bilinear reconciliation, with G-CRUC-6 refusing
    tautological tonnage MCF);
  - steady-state shift regression is kept only as `R0` reproduction mode;
  - a first-principles population-balance/CFD twin is rejected for v1 as unidentifiable and too big.
- **Flowsheet graph** (L3097–3122): a typed directed graph of unit operations, versioned with valid time. Plant
  modifications are supersessions. Units run from crushers, HPGR and SAG/ball mills through flotation, CIL/CIP,
  elution, EW and furnaces, heap/ADR, POX, roaster and BIOX, SX-EW, Merrill–Crowe, tailings and water recovery.
- **Streams** carry solids and water mass, per-element assays *with measurand identity*, PSD, optional mineralogy and
  liberation, solution assays, and each measurement node's error model.
- **One graph, three uses:** prediction (steady-state balance from unit cards), metallurgical accounting
  (reconciliation), and the plant as a subgraph of the mine-to-market reconciliation graph (L3119–3122).
- **Cards** (L3126–3142) follow the `CorrelationCard` pattern: inputs with units, a validity box, fitted parameters with
  covariance, fitting-dataset evidence references and colour. Each card gains `input_units`, `output_scale` and
  `parse_check` (L3165–3169).
- **Four card layers, each versioned** (L3149–3156):
  1. the test-work card with its validity box;
  2. attested named stage operational factors;
  3. caps and correction factors as explicit parameters (Zaldívar caps insoluble-Cu recovery at 55%, about −9% on
     average);
  4. the route assumed for reserves as a `ModellingDecision`.
- **Custody records** (L3240–3256): doré bar weights and fire assays, seals, vaults, manifests, refinery outturn;
  concentrate draft survey, moisture, assay exchange and umpire; cathode weights. Dual attestation with
  HumanAuthorityToken in a high-assurance lane.
- **Materials:** `HazardousByproduct(Hg)` with custody, mapped to an ARO line (L3266–3268). Nameplate vs demonstrated
  capacity are stored separately (L3233–3234).

**(3) Algorithms and mathematics**
- **Comminution** (L3131): Bond W = 10·Wi·(1/√P80 − 1/√F80), SMC/Morrell, JK A×b, and throughput = power ×
  utilization ÷ specific energy, with hardness variability as the main driver.
- **Gravity Sn** is size-by-size and coupled to the comminution card, never evaluated alone (PO-CRUC-5 conserves mass
  across size classes).
- **Flotation** (L3136): R(t) = R∞(1 − e^{−kt}) with a **distribution of k** (Klimpel rectangular or gamma). 71% of
  rectangular-model R∞ fell below measured 32-minute recovery, so the rate-distribution choice is a `ModellingDecision`.
- **CIL** (L3137): kinetics, adsorption isotherms, and **preg-robbing via a PRI(TOC) card with an optional `carbon_type`
  covariate**. The route itself is a decision variable.
- **Heap leach** (L3138): column-to-field scale-up is the dominant uncertainty. **The card exposes the book R_card and
  the posterior R∞ as separate named parameters**, and heap WIP has `MetalStage = Recoverable`.
- **Cu heap/dump** (L3158–3159): speciation-weighted TCu_rec = F1·ASCu/TCu + F2·CNCu/TCu + F3·SCu/TCu.
- **SX-EW** (L3140): McCabe–Thiele and Faraday m = ItM/(nF) × current efficiency. Cathode is a high-precision check-out
  anchor.
- **Residence-time deconvolution** (`fmine-plant::rtd`, L3170–3180):
  - the N-tanks-in-series kernel with bypass α and dead volume β is
    h(τ) = αδ(τ) + (1−α)(N/τ̄)(Nτ/τ̄)^{N−1}e^{−Nτ/τ̄}/(N−1)!, with τ̄ = (1−β)V/Q;
  - when Q varies, the convolution runs in **throughput-volume coordinates ∫Q dt** instead of clock time;
  - this removes hold-up bias from fitted cards and from shift and daily balances.
- **GB-41** (L3364–3379): with N = 8, τ̄ = 24 h and flat 88% true recovery, a single 9 g/t shift makes shift-paired
  recovery read 95.9%, then 81.7, 76.2 and 83.2%. A naive regression "invents a steep grade–recovery slope where true
  recovery is flat".
- **Metallurgical accounting** (L3218–3229):
  - weighted least squares or Bayesian **data reconciliation** over the plant subgraph with §12.5 covariances, using
    the *same* engine as mine-to-mill, so "plant and mine numbers never disagree by construction";
  - gross-error detection: a global χ², per-measurement tests and an e-process per sampler and weightometer;
  - **stocktakes** (gold in circuit, carbon, solution) are measurements that reset latent-state uncertainty.
- **Curvature correction and two-sided windows** come from §15.6 (L2400–2423).
- **Heap inventory, GB-20** (L3341–3362): remaining recoverable is 70,066 oz with 80% interval [30,510, 109,622]. Δ =
  latent − book is reported with its interval. NRV (IAS 2) depends on R∞, and P10 below carrying-cost ounces triggers an
  NRV Workpaper for human review.

**(4) Uncertainty, evidence, gates**
- **Validity enforcement** (L3144–3147): a blend outside a card's box is red-highlighted with a priced UU flip margin,
  e.g. "recovery falls below break-even if preg-rob > 60% in the Q3 blend; testwork covers only < 40%".
- **Geomet coverage report** (L3200–3204): which percentile bands of Strata's SMU distribution are covered by tests
  (every 5th percentile; with fewer than 10 samples at least the 5th, 25th, 50th, 75th and 95th). Cards outside the
  covered bands are `OutsideValidity`. This turns OPEN-STRATA-8 into a measurable gap.
- **Divergence display** (L3160–3164): if planning or reserves use a recovery other than the current card, the
  statement shows it. Every reserve element cites its card version (Turquoise Ridge uses three intercepts of one card).
- **Unit-aware ingestion** (L3165–3169): G-UNIT refuses mixed-unit cards. An import gate evaluates each card at three
  reference grades against the published LOM average.
- **Check-in and check-out stay separate** (L3230–3232). Their gap is unaccounted gain (Kibali 2025: check-out 2.6%
  above check-in). **G-CRUC-6** refuses a precision claim when the same flowmeter is both numerator and denominator.
- **Vendor-twin benefits** without a registered pre-period forecast render as `Assertion` (G-CRUC-5). Geminex at Lihir
  and Freeport TROI are the examples (L3085–3093).
- **G-CRUC-3:** a balance that closes only with an unexplained adjustment is refused (FMINE-REF-101 "no plug").

**(5) Decision and value**
- **GB-19** (L3319–3339): coarser grind gives +26% throughput, recovery 90 → 87%, worth +$9,466/h (≈ $76M/y) if
  ore-supply is unconstrained. If mine-limited, it is −$1,798/h. "The right grind is a property of which constraint
  binds."
- Grind, residence time and campaigning are traded at Pushback's duals (L3283–3287).
- Liner change-out is a DecisionCard at the mill-hour dual (L3272–3273).
- Precision gaps are VOI candidates (L3228–3229).
- Process alternatives (glycine leach, HPGR, coarse-particle flotation) are `CapitalCandidate`s needing test-work
  evidence, otherwise `Assumed` with a G-PUSH-8 banner (L3274–3279).

**(6) Agent surfaces.**
- Prepared-effect blend set-points per shift (L3285–3286).
- The reconciliation certificate (`fmine recon run/close`, L6794).
- The metallurgical accountant signs the monthly balance; the system never signs (L3226–3227).
- **FMINE-REF-403** (L3247–3251): no "ready to ship" when concentrate moisture is missing, stale or above TML.

**(7) Gates and milestones** (L3291–3315)
- **Guards** G-CRUC-1…6: out-of-validity, block-support recovery (FMINE-REF-102), no plug, TML, vendor assertion,
  tautological MCF.
- **POs:**
  - PO-CRUC-1: mass balance conserves solids, water and each element at every node;
  - PO-CRUC-2: reconciliation unbiased with stated covariance on synthetic flowsheets;
  - PO-CRUC-3: gross errors detected at stated power and false-alarm rate;
  - PO-CRUC-4: Bond and Faraday textbook examples exact;
  - PO-CRUC-5: Sn size classes conserve mass.
- **Gates:**
  - GATE-CRUC-01: 12 monthly balances reproduced from raw data within precision;
  - **GATE-CRUC-02**: 12 months of registered monthly recovery and throughput forecasts with 80% coverage in
    [0.70, 0.90], pooled over n = 24. It includes a **power analysis**: P(pass | 0.8) ≈ 0.80 vs P(pass | 0.6) ≈ 0.19,
    and 12 outcomes alone pass a calibrated forecaster only 52% of the time;
  - GATE-CRUC-03: heap posterior narrows. Known answer: the Veladero roll-forward to ±1 oz.
- ✖ KILL-CRUC-1: no historian or LIMS access by month 9. Fallback: the monthly metallurgical report as an attested
  observation.
- **Milestone M2** is recovery-led at Lumwana (L7691–7700).

**(8) Falsifiers.**
- BET-01 "Reconciliation is the truth signal", falsified if two pilots yield no attested finding beyond the F-factor
  report (L354).
- H-ADD (kWh/t additivity ±8%, L2385–2387).
- A-PUSH-5, recovery per source domain, tested by plant reconciliation (L2627).
- The mine-to-mill fragmentation card is fitted only after its registered forecasts are scored (L3132).
- "Six more months of lift-level leach curves halve σ" (L3361–3362).

**(9) Clever ideas**
- **Book parameter vs physical posterior as separately named parameters** (R_card vs R∞), with Δ reported and an
  accounting trigger.
- The **four-layer card** (test-work, operational factor, caps, route assumption) that makes "how did 92% become 85%"
  auditable.
- **Residence-time deconvolution in throughput coordinates.**
- **A tautology guard on balances.**
- **Check-in/check-out never merged.**
- One reconciliation engine for plant and mine.
- Stocktakes as measurements that reset latent uncertainty.
- Coverage-band reports for test-work.
- Unit-aware card ingestion with three-point evaluation against published averages.
- Capacity as two numbers.
- Vendor benefit claims as `Assertion` until pre-registered.
- Gate power analysis written into the gate.

**(10) Pipeline analog: `Cryo` (processing plant and treating) and `Prover` (measurement, allocation and custody)**
- **Cryo flowsheet:** inlet separation and slug catcher, inlet compression, amine treating (CO₂/H₂S), dehydration (TEG
  or mol sieve), **mercury guard beds** (a literal Hg custody analog), cryogenic turboexpander or JT/refrigeration,
  demethanizer, condensate stabilization, fractionation (C2/C3/C4/iC4), Claus SRU and tail gas, acid-gas injection,
  NRU, residue compression, product storage (salt caverns).
- **Streams** carry molar flow, composition (C1–C6+, N₂, CO₂, H₂S, H₂O, Hg), T, P, enthalpy, and each meter's and GC's
  error model.
- **One graph, three uses:** prediction, plant accounting, and the subgraph of the system-wide allocation graph.
- **Cards with validity boxes:**
  - ethane and propane-plus recovery vs inlet richness (GPM), inlet pressure, CO₂ and **operating mode**;
  - shrink (MMBtu removed);
  - fuel; amine circulation vs acid-gas loading; TEG circulation vs water dew point;
  - expander efficiency; column recoveries; Claus sulfur recovery.
- **Four layers:**
  1. vendor process-simulation (HYSYS/ProMax-class) design card;
  2. attested operational factors;
  3. **contractual fixed or "theoretical" recoveries** in POP and keep-whole contracts;
  4. the route or mode assumed for planning (ethane rejection) as a `ModellingDecision`.
  - Layer 3 is the exact analog of the heap's book R_card vs physical R∞. Expose `R_contract` and `R_physical`
    separately and report Δ, which is margin or exposure.
- **Unit-aware ingestion:** Mcf vs MMBtu vs Dth vs GJ; psia vs psig; **base conditions** (14.73 psia vs 14.696, 60°F)
  and gallons vs barrels (42). "GPM" means gallons per Mcf. Run a parse check and a three-point evaluation against
  published plant averages.
- **Residence time → line pack and transit deconvolution:**
  - receipts and deliveries are offset by transit time and line-pack change;
  - liquids batches take days;
  - **GB-41-P** (illustrative, my numbers): a 100-mile 36-inch line (≈ 3.5 × 10⁶ ft³) packed by +50 psi at about
    800 psia stores ≈ 3.5e6 × (50/14.73) / 0.88 ≈ 13.6 MMcf. On 1 Bcf/d that is 1.4% of the day, which a naive daily
    in-minus-out reads as "LAUF", several times a typical transmission LAUF;
  - deconvolve with SCADA P/T line-pack (AGA-8 Z) before fitting any loss or recovery card.
- **Prover, the P754 analog: measurement and allocation discipline:**
  - API MPMS (Ch. 14 gas fluids, Ch. 21 EFM, Ch. 12 calculations), AGA 3/7/8/9/11, GPA analysis and calculation
    standards;
  - **check-in** (receipt and wellhead meters) and **check-out** (residue sales meter, NGL product meters, fuel,
    flare) are never merged, and their gap is **LAUF** (lost and unaccounted-for), exposed both ways;
  - **G-CRUC-6 analog:** refuse a precision claim when plant inlet is *defined* as the sum of wellhead meters, or when
    allocation uses one meter on both sides. LAUF is then zero by construction and cannot detect meter bias;
  - WLS or Bayesian **data reconciliation** with χ², per-measurement and nodal tests, and an e-process per meter and
    GC. Gas plants already use this math, so it can transplant intact;
  - **stocktakes** become line-pack estimates, tank gauging, cavern sonar surveys and storage-inventory verification;
  - the gas accounting analyst signs the monthly allocation; the system never signs;
  - per-meter precision targets (API MPMS Ch. 13 / ISO 5168-class uncertainty), with the gap as a VOI candidate,
    e.g. orifice → ultrasonic upgrade;
  - **capacity as two numbers**: certificated/design vs demonstrated, plus posted operationally available capacity.
- **Custody (§17.6 analog):**
  - LACT and coriolis custody meters, provers, tank gauging, marine shore-vs-ship figures with VEF;
  - NGL product specs (e.g. HD-5 propane);
  - index-priced sales with monthly settlement and **prior-period adjustments**;
  - imbalance cash-outs at index per tariff;
  - a high-assurance lane for meter seals, flow-computer configuration and audit-trail logs, with dual attestation.
- **FMINE-REF-403 analog:** no "accept or ready-to-ship" status when quality is missing, stale or off-spec (H₂S, CO₂,
  water, HCDP for receipt into transmission; crude vapor pressure for rail or marine). Release is a human act with a
  quality certificate.
- **Reagents and consumables:** amine, glycol, methanol, corrosion inhibitor, biocide, DRA, odorant. Mol-sieve bed and
  amine-degradation life as cards priced at the throughput dual. Hazardous by-products (spent Hg adsorbent, **NORM in
  scale and black powder**, sludges) are mapped to ARO lines.
- **Plant optimization, GB-19-P structure:**
  - high inlet rate at lower recovery vs lower rate at higher recovery, and recovery vs rejection mode, depend on
    which dual binds (inlet, residue takeaway, NGL takeaway or fractionation capacity) and on the frac spread;
  - no closed-loop control; advanced-process-control vendors' claims are scored.
- **Heap analog, GB-20-P, for storage:** "How much working gas is really in the reservoir?"
  - book inventory = injections − withdrawals − fuel and losses;
  - latent inventory from **p/z material balance** with migration and leakage uncertainty;
  - report Δ = latent − book with its interval, P(inventory < book) monthly, and an accounting trigger;
  - Aliso Canyon (2015) anchors the storage-integrity reference class.
  - This could become a separate `Cushion` subsystem for storage and caverns.

---

## 8. Cross-cutting transplant list and proposed franken_pipelines naming

### 8.1 Patterns that should transplant with minimal change
1. **The Claim envelope** with support × temporal support, additivity, evidence class, computed colour, knowledge
   state, mandatory UU term, quad-temporal stamp and confidentiality join (L677–701). Pipeline support types are listed
   under §3 (10).
2. **Hard-false flags** (L89–92). Proposed for franken_pipelines:
   - `integrity_signoff`;
   - `execution_authorized` (no OT write);
   - `maop_of_record_claim`;
   - `regulatory_compliance_claim`;
   - `custody_transfer_certified`.

   A gym build may add a *simulated* actuation capability, but agents still only `prepare`, and a simulated operator
   or control layer acts.
3. **Register before resolve, everywhere**, including **vendor predictions** (LDS alarms, ILI POD, compressor PdM, AI
   optimizer savings). This yields one cross-vendor calibration ledger (L2884–2892, L3093).
4. **Typed absence classes and detection thinning** (L1151–1159, L1185–1191) for three uses: acreage and throughput
   origination, undiscovered defects, and leak search.
5. **Evidence plus small spec is the authority; models are receipted, regenerable projections**, with the replay
   triple as a gate (L1696–1700). For pipelines the triple is `(EvidenceCut, GirthSpecHash, ProjectionReceipts)`, and
   an independent integrity engineer must reproduce the dig list and FPR distributions from it.
6. **Common random numbers and the shared realization index** (L1244–1245, L1789–1831). One scenario currency across
   volumes, prices, defect populations, weather and outages.
7. **The three-gap PlanCertificate, VSS three-arm gate and UntrustedCandidate import** (L2240–2343).
8. **The three-valued TARP automaton with Indeterminate escalation** (L2117–2128), and stale ≠ stable as a property
   test.
9. **Expected-loss decision rules over posteriors** instead of a point estimate vs threshold (L2480–2497). Uses: digs,
   batch cuts, quality routing.
10. **Dual-basis posteriors and walls** (L1339–1362). Pipeline walls are FERC Standards of Conduct (transmission
    function vs marketing affiliates), shipper-confidential nominations and CEII.
11. **Gates with TARGETs, kills with deterministic fallbacks, data-acquisition gates, and gate power analyses**
    (L3313).
12. **Book vs physical as separately named parameters** (L3138, L3341–3360): contract recoveries, storage inventory,
    line pack.
13. **Separate check-in and check-out, plus a tautology guard** (L3230–3232, L3300).
14. **Implicit-function sensitivities from every solve**, used to rank the next measurement by |J|·σ (L2144–2155).
15. **The Testpit synthetic-truth pattern is the gym itself.** The hidden world generates truth. Agents see only
    Pigtrap-shaped observations with error models, and are scored on registered forecasts and on realized value
    against truth (GATE-STRATA-G3, L2020; GATE-PUSH-STO, L2637; GB-14 truth arm, L2584).

### 8.2 Proposed subsystem map (pipeline analogs of §11–§17)

| Mining | Proposed pipeline name | Bounded context | Example evidence / objects |
|---|---|---|---|
| Lodestar §11 | **Wildcat** | Throughput-origination prospectivity; reusable thinning engine | Wells, permits, rigs, DUCs, dedications, type curves; undetected-defect and leak search modes |
| Corebox §12 | **Pigtrap** | L0 inspection and measurement evidence with error models, QA/QC as sequential evidence | ILI runs and features, digs/NDE, CP, coupons, GC, proves, EFM, hydrotests, MTRs, aerial methane |
| Strata §13 | **Girth** | Pipe-wall and integrity belief ledger over linear referencing; receipted projections | SegmentSpec (attested, with alternatives), wall-loss and growth fields, burst/crack cards, dig lists, FPR, PoE |
| Highwall §14 | **Hoop** | Integrity safety analytics, geohazards, leak-detection and AOC TARP automata | FPR/PoF, crack remaining life, strain at crossings, LDS three-valued alarms, `OB-AOC` |
| Pushback §15 | **Looping** | Expansion, commercial, routing and quality planning under uncertainty with three-gap certificates | Network-design MILP, pooling-problem blending, ethane mode campaigns, NAESB-cycle MPC, batch interface cuts |
| Headframe §16 | **Linepack** | Hydraulic and operations twin of record | SCADA state, network solve, compressor/pump fleet, terminals DES, reliability, EnergyEnvelope, methane |
| Crucible §17 | **Cryo** + **Prover** | Processing plant cards and balance; measurement, allocation, custody and LAUF | Plant flowsheet, recovery and shrink cards, data reconciliation, LAUF, custody meters, quality refusals |
| (heap, §17.3) | **Cushion** (optional) | Storage inventory verification | p/z, cavern sonar, book vs latent inventory |

### 8.3 Proposed identifier conventions (mirroring L55–83)
- **Crates and binaries:** `fpipe-*`, `fpipe`, `fpiped`, `fpipe-mcp`, `fpipe-tui`.
- **Refusal codes:** `FPIPE-REF-nnn` by family (1xx accounting and balance, 2xx observability and validity, 4xx
  safety-semantic, 5xx physical precondition).
- **Infixes:** WILD, PIG, GIRTH, HOOP, LOOP, PACK, CRYO, PROV. Examples: `GATE-GIRTH-G3`, `KILL-LOOP-STO`,
  `G-PACK-1`, `OB-DIG`, `OB-AOC`, `EFFECT-SETPOINT`, `EFFECT-BATCHCUT`.
- **Runtime prefixes:**
  - assets and geometry: `seg_ jnt_ stn_ cmp_ pmp_ vlv_ mtr_ tnk_ cav_ swell_`;
  - inspection evidence: `run_ ftr_ dig_ nde_ cp_ gc_ prv_ efm_ ht_`;
  - commercial: `nom_ sch_ alc_ imb_ btch_ ded_ mvc_ til_`;
  - plus the mining core set (`clm_ fc_ hyp_ eff_ dec_ anc_ tok_`).
- **Agent verbs** (mirroring L6789–6803):
  - `fpipe integrity search-update`;
  - `fpipe dig plan` (expected-loss dig list with `PortfolioCertificate`);
  - `fpipe plan certify`;
  - `fpipe forecast register/score`;
  - `fpipe recon run/close` (LAUF and allocation);
  - `fpipe vendor score`;
  - `fpipe decide card`;
  - `fpipe verify`;
  - `fpipe doctor`.
  - MCP tools come in clusters of at most 7 per task (L6811–6814), read-mostly with `prepare_*` effects only.

### 8.4 Where the mining design does *not* map cleanly (caution list)
- **Lane's cut-off theory** depends on finite-resource depletion. For pipelines it fits only dedicated-acreage
  sequencing and storage cycling. Elsewhere the LP duals do the work.
- **Pipeline capacity is perishable and regulated.** Cost-of-service and negotiated rates, open-access rules and
  capacity release are absent from mining. "Profit = E[discounted FCF]" must include rate-case and recourse-rate
  dynamics, MVC enforcement and counterparty credit.
- **Pipeline hydraulics are tightly coupled in real time.** A gas network's state is a coupled PDE, not independent
  shovels. The Linepack twin needs transient solves that Headframe's DES never had.
- **Safety consequence modelling** (PIR, HCA "could affect", thermal radiation, dispersion) has no Highwall analog
  beyond consequence classes. It needs its own cards and validity domains.
- **In a gym, agents must act.** Keep FrankenMining's prepared-effect discipline and add a simulated operator/control
  layer with latency, compliance kernel and human-factor error. Without that layer, sim-to-real transfer would teach
  agents to actuate directly.
