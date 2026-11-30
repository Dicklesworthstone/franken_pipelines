# APPENDICES

The appendices are reference material and add no decisions. Where they and a Part differ, §0.8's order governs, <!-- plan-lint: allow XREF-BROKEN -->
and an appendix that replaces superseded Part text names it. Labels follow §0.7: [FACT] with a source, [DESIGN],
[HYP], [TARGET] and [OPEN]. Appendices D and K use illustrative inputs, marked **[HYP, illustrative]**, and give
outputs as exact arithmetic on those inputs, marked **[FACT about the computation; planning arithmetic, single
run]**. No franken_pipelines code exists, so no figure here is a measured result of the system.

[DESIGN] **One owning statement per rule** (A-09, P-03; §0.9). Every equation, legal
proposition and decision rule has one owning section. An appendix row either repeats that section's current form
exactly, with its symbols and conventions, or points to it. It never keeps a variant. Where a row and its owning
section differ, the owning section governs and the row is an assembly defect (§0.8 rule 5). Round 5 replaced the
variant rows found in Appendices D, E, J and K; each replaced row names its owning section and the review item. Once
the specification bundle in §0.9 (A-09) exists, these appendices are rendered from its semantic objects, and a seeded
stale row must fail assembly [TARGET].

## Appendix A — Glossary

Each entry gives the meaning used in this plan and the section that defines it. Regulatory meanings are [FACT] at the
cited section (eCFR content current to 2026-11-25 unless the section says otherwise). Design meanings are [DESIGN].

### A.1 Gas and liquids physics, measurement and balance

| Term | Meaning | § |
|---|---|---|
| AGA 8 DETAIL | Compressibility equation for natural gas over 21 named components, about 250–350 K in its best band; AGA Report No. 8 (2017) | §12.4 |
| GERG-2008 | Multi-fluid Helmholtz equation of state (ISO 20765-2), 90–450 K and ≤35 MPa in its normal range, about 0.1% in density | §12.4 |
| Peng–Robinson (PR) | Cubic equation of state, used only inside its declared validity domain (D-18) | §12.4 |
| Peneloux shift | Per-component volume translation that corrects cubic-EOS liquid density | §12.4 |
| kᵢⱼ | Binary interaction parameter in cubic mixing rules; no fs-matdb card form exists for it yet (FD-FSIM-P02) | §12.4, §41.5 |
| GATE-EOS-NIST | Relative error ≤1×10⁻⁸ against NIST AGA8 test data for GERG-2008 and AGA-8 DETAIL, at every published nonzero point, with exact zeros checked explicitly (D-18, B7 FINAL); there is no absolute pass criterion, and OPEN-FLU-1 is resolved by D-18 | §12.9 |
| Wobbe index W | HHV/√G, with G the real relative density; the interchangeability index | §12.5 |
| Heat factor | GJ per 10³ m³ used to convert CER volumes to energy; varies by day at Alliance, fixed at Viking (OPEN-VIKING-HEAT) | §50.2 |
| Fluid card | Content-addressed record of a fluid's composition, EOS choice and validity domain | §12.3 |
| θ-scheme | Time weighting of the box scheme; intraday θ ∈ [0.50, 0.55] with step ≤30 min (D-15) | §13.5 |
| Pipeline efficiency E_p | Calibration factor in [0.85, 1] that scales friction as f/E_p² | §13.6 |
| Polytropic head H_p | Specific work a compressor adds to gas, from suction state and pressure ratio | §13.7 |
| Surge line, choke | Low-flow instability limit and high-flow sonic limit of a centrifugal compressor map | §13.7 |
| Station selector | Picks units and setpoints per station; refuses after four flips per window (REF-134, chatter) | §13.7 |
| Linepack | Gas mass held in pipe between two pressures; daily swing is the operational buffer | §13.9 |
| Fidelity ladder | Solver rungs chosen by decision cadence and phenomenon timescale: steady nodal, implicit network, surrogate | §13.13 |
| RULE 1.1 | frankensim's limit of 16 GiB, 8 cores and 1 h wall time per run; applicability to this project is owner-only (MOR C061) | §13.14 |
| Method of characteristics (MoC) | Liquids transient solver along C± characteristics on §13.10's declared per-pipe grid. Δt = Δx/a is the single-pipe case | §13.10 |
| Line-volume coordinate | Batch position along a liquids line as cumulative volume in micro-m³, so integer arithmetic tracks interfaces | §13.10, §18.3.2 |
| Batch, interface, transmix | A shipper's product parcel, the mixed zone between parcels, and the off-spec mixture cut out of it | §18.3.2–18.3.3 |
| DRA | Drag-reducing agent; its effect is %DR = 1 − f_DRA/f₀ | §13.10 |
| Linefill | Product held in a liquids line to keep it operable. Ownership is evidenced per title lot (shipper, carrier or another party) from the tariff and contracts, never assumed; physical inventory and title are separate records (C-08) | §18.3.4 |
| Quality bank | Liquids mechanism that compensates shippers for quality differences in commingled streams | §18.3.5 |
| Gas day | The NAESB day beginning 9:00 a.m. Central Clock Time. Clock changes give 23 or 25 elapsed hours, with tariff proration under §17.3.3. | §9.2 |
| LAUF (L&U) | Lost and unaccounted-for gas: the residual of the gas balance identity, never a measured quantity | §14.7, §14.9 |
| Joint state estimate | WLS reconciliation of receipts, deliveries, fuel and linepack, with a χ² test and REF-104 on non-identifiability | §14.9 |
| Fuel retention | Gas kept in kind from shippers at tariff rates to cover compressor fuel and L&U | §14.10 |
| Retention ledger | Per-zone account of retained gas against fuel and L&U on the matched basis, with the tracker balance carried separately under §19.4 | §14.10 |
| Largest-remainder allocation | Integer allocation whose parts sum to the measured total exactly | §14.6 |
| GSV, NSV | Liquids gross and net standard volume: IV × MF × CTL × CPL, then × CSW | §14.5 |
| Blowdown | Venting of a pipe section to a lower pressure; quantity from the real-gas inventory change | §24.3 |

### A.2 Integrity, control room and safety

| Term | Meaning | § |
|---|---|---|
| ILI | In-line inspection by a tool run through the pipe | §21.3 |
| Unity plot, Deming regression | ILI-against-field depth comparison fitted with error in both variables | §21.4 |
| Run matching | Alignment of features across ILI runs for growth estimation | §21.5 |
| FPR | Failure pressure ratio: predicted failure pressure P_f divided by MAOP | §22.2 |
| B31G, modified B31G | Remaining-strength equations for corroded pipe (ASME B31G); modified uses 0.85dL and a flow stress of SMYS + 10 ksi | §22.2 |
| RSTRENG | Effective-area method: the minimum failure pressure over all sub-lengths of a river-bottom profile | §22.2 |
| FAD | Failure assessment diagram (API 579-1, BS 7910): K_r against L_r | §22.3 |
| PoF, P* | Probability of failure and the optional dig's break-even threshold under §22.6 | §22.6 |
| Add-only rule | The model may add digs or bring dates earlier; it may never remove floor actions or move dates later | §22.6, §22.10 |
| Regulatory floor | Per authority scope, a set of required actions, each with a stable ID, scope, deadline, restrictions and discharge evidence (D-03); class_final = max(class_floor, class_model) and due_final = min(due_floor, due_model) are display projections of that set | §22.9, §22.10 |
| KILL-HOOP-1 | Property test over ≥10⁶ synthetic realisations that every floor action survives by stable action ID, with its scope, original deadline, restrictions and discharge predicates; no class falls below the floor and no date passes it, and every seeded headline-preserving mutation fails | §22.10 |
| Discovery clock | 192.933(b): sufficient information within 180 days of the assessment; `OB-DISCOVERY180` | §22.9 |
| Response classes | Immediate, one-year and monitored conditions of 192.933(d); immediate, 60-, 180-day and other of 195.452(h)(4) | §22.9 |
| PIR | Potential impact radius r = 0.69√(p·d²) in ft, psig and in (192.903) | §22.7 |
| HCA, MCA | High and moderate consequence areas (192.903, 192.3); designation is the operator's attested act | §11.7 |
| Class location | Population-density class 1–4 of 192.5; drives design factor and response ratios | §11.7 |
| MAOP, MOP | Maximum allowable operating pressure (gas, 192.619) and maximum operating pressure (liquids, 195.406) | §21.8 |
| TVC records | Traceable, verifiable and complete records (192.607, 192.624) | §21.8 |
| CRM | Control room management, 192.631 and 195.446 | §23.3 |
| Controller | 192.3: a qualified individual who monitors and controls via SCADA with operational authority | §6.6, §23.3 |
| Three-valued alarm | Alarm state True, False or Indeterminate; stale telemetry yields Indeterminate, never False | §23.4 |
| CPM, LDS | Computational pipeline monitoring and leak detection systems (API RP 1130) | §23.5 |
| RMV | Rupture-mitigation valve (192.634, 195.418) | §23.6 |
| OQ, covered task | Operator qualification (Subpart N); a covered task is an activity the operator identifies (192.801(b)) | §23.8 |
| Hoop, Girth, Pigtrap, Console | Integrity, materials, ILI-ingest and simulated-control-room subsystems | §21–§23 |

### A.3 Commercial, rates and regulation

| Term | Meaning | § |
|---|---|---|
| Recourse rate | The maximum tariff rate any shipper may elect | §16.3, §19.3 |
| Discount band | Rates between the maximum and minimum tariff rates (284.10(c)(5)) | §16.3 |
| Negotiated rate | Rate agreed with a shipper that may depart from the recourse range while the recourse rate stays available (1996 policy, 74 FERC ¶61,076), filed as the agreement or a tariff sheet. A basis-linked formula is neither universally barred nor presumed authorized: since the 2006 order on rehearing (Docket PL02-6-001) gas basis differentials may again be used, subject to the pipeline's tariff authority, the filed agreement and any controlling order. The 2003 ban is historical (C-01; Appendix J.5) | §16.3.6 |
| ROFR | Right of first refusal: an eligible firm shipper keeps capacity by matching the best bid up to the maximum rate (284.221(d)(2)) | §16.3.5 |
| Pre-granted abandonment | Abandonment authorised on contract expiry under NGA §7(b), except where ROFR applies (284.221(d)(1)) | §16.3.5 |
| Capacity release | Resale of firm capacity by its holder under 284.8 | §16.3.4 |
| FT, IT | Firm and interruptible transportation | §16.3.3 |
| Priority lattice | PF > SIP > SOP > IT > AOT: primary firm, secondary in-path, secondary out-of-path, interruptible, authorised overrun | §17.3.1 |
| NAESB cycles | Timely, Evening, ID1, ID2 and ID3 nomination cycles of WGQ v4.0 (284.12(a)(1)) | §9.3, §17.3.1 |
| Bumping | A later-cycle firm nomination displacing scheduled IT (Evening, ID1, ID2; not ID3) | §17.3.1 |
| EPSQ | Elapsed-prorated scheduled quantity, accrued from schedule history and protected against a bump | §17.3.3 |
| OAC | Operationally available capacity, posted after cycle clearing under the applicable rule (284.13(d)(1)) | §17.3, §46.4 |
| OFO | Operational flow order restricting shipper flow to protect the system | §17.3.6 |
| OBA, imbalance, cash-out | Operational balancing agreement; difference between allocated receipts net of fuel and deliveries; tiered settlement | §17.3.5 |
| Penalty crediting | Net penalty revenue credited to non-offending shippers; owner retention zero | §17.3.6 |
| MDQ, MDWQ, MDIQ | Maximum daily quantity; storage maximum daily withdrawal and injection quantities | §16.3, §20.2 |
| Apportionment | Liquids prorationing when nominations exceed capacity, with regular and new-shipper pools | §18.3.1 |
| Open season | Public solicitation of binding interest in new or expanded capacity | §27.3 |
| §7(c) certificate | NGA certificate of public convenience and necessity for new facilities | §27.4 |
| Abandonment (§7(b)) | Commission authorisation to cease service or retire facilities | §27.7 |
| ARO, AroObligation | Asset retirement obligation and its evidentiary, recognition and measurement record | §25.4.4, §27.7 |
| ReturnOnRateBase, EarnedEquityReturn | Applicable operating income divided by applicable rate base; applicable operating income less applicable debt return divided by applicable equity rate base | §25.7 |
| RealizedBuildMultiple | Realised in-scope capital divided by causally attributable, normalised realised EBITDA on the same scope | §27.6 |
| Cost of service (COS) | O&M + A&G + depreciation + taxes other than income + return + income tax allowance − credits | §19.5 |
| Rate base | Gross plant − accumulated depreciation − ADIT ± regulatory assets and liabilities + working capital | §19.5 |
| TOC rate base | Oil-pipeline trended original cost rate base (Opinion 154-B methods) | §19.5 |
| ADIT | Accumulated deferred income taxes | §25.4.5 |
| AFUDC | Allowance for funds used during construction | §25.4.2 |
| ASC 980 | Regulated-operations accounting: regulatory assets and liabilities | §25.4.3 |
| Group depreciation | Composite-rate depreciation over plant accounts (FA ask F-5) | §25.4.1 |
| SFV | Straight fixed-variable rate design: fixed costs in reservation charges. A reservation fee is permitted, not required; if one is charged, 284.7(e) applies with its Subpart C exception and any Commission-authorized volumetric recovery (C-02; Appendix J.1) | §19.3, §16.3.8 |
| Tracker | Periodic rate adjustment for a pass-through item such as fuel and L&U | §19.4 |
| NGA §4, §5 | Pipeline-initiated rate change (suspension ≤5 months, then subject to refund); Commission-initiated investigation | §19.6 |
| Moratorium | Settlement term barring §4 and §5 filings for a period | §19.6 |
| Oil index | Ceiling-level index under 342.3: PPI-FG change minus 0.55% from 2026-07-01 (RM26-6) | §19.6 |
| Percentage Comparison Test | 343.2(c)(1): a 10-percentage-point gap between index and cost changes supports a challenge | §19.6 |
| Kahn methodology | Index derived from the middle 80% of Page 700 cost changes per barrel-mile (three statistics, each annualised) | §19.8.5 |
| Page 700 | FERC Form 6 annual cost-of-service and revenue summary | §28.4 |
| Form 2, 2-A, 3-Q, 6, 549B | FERC gas annual and quarterly reports, oil annual report, Index of Customers | §28.2 |
| p.520 | Form 2/3-Q gas account; `QuantityOfNaturalGasReceivedByUtility` is the BoundaryCoverage denominator | §14.7, §50.2 |
| Index of Customers | Quarterly 549B contract listing, first business day of each quarter (284.13(c)) | §46.4, §49.7 |
| EBB, informational postings | Pipeline electronic bulletin boards under 284.13(d) | §46.4, §47.8 |
| CER key point | Canada Energy Regulator daily throughput point (Open Government Licence) | §46.11 |
| Standards of Conduct | 18 CFR 358: separation of transmission and marketing functions, no-conduit rule (358.6) | §6.10, §45.3 |
| CEII | Critical energy/electric infrastructure information (18 CFR 388.113) | §45.2 |
| Subpart W, OOOOb/c, WEC | EPA GHG reporting for petroleum and gas; NSPS and emission guidelines for methane; waste emissions charge | §24.2 |
| PHMSA-2025-0019 | Pending PHMSA repair-criteria rulemaking (NPRM 91 FR 42272); see Appendix J | §22, §53 |

### A.4 Authority, epistemics and decisions

| Term | Meaning | § |
|---|---|---|
| Four planes | Authority, Cognition, Effect and Packet; model output is never commit authority | §6.2 |
| Modes | Sim, ShadowPublic, ShadowOperator and Live; `world_id` enters every effect digest (MOR C117) | §6.3 |
| Prepared effect | Two-phase effect with identical verbs, schemas and refusals in every mode | §6.4 |
| HumanAuthorityToken | Per-effect token a human mints to release an effect in Live | §6.4 |
| Hard-false flag | One of ten envelope fields fixed false in every build: `execution_authorized`, `integrity_signoff`, `maop_of_record_claim`, `regulatory_compliance_claim`, `custody_transfer_certified`, `filing_claim`, `return_to_service`, `hca_designation`, `no_leak_claim`, `tariff_effectiveness_claim` | §6.5 |
| Qualified individual | The accountable human for a flag's class of act | §6.6 |
| Approver ensemble | Simulated approver personas in Sim; they affect release timing, never physics | §6.7, §32.4 |
| Constraint classes | Absolute (refused), Deviable (lawful only with required acts, else REF-411) and Economic (priced) | §6.8 |
| SoC wall | Standards of Conduct partition of principals, sessions and observation classes | §6.10, §32.6 |
| Evidence class | Source grade of an input (filed, posted, measured, modelled, assumed) | §7.2 |
| Knowledge state | The knowledge axis records known, estimated, unknown or indeterminate at the claim's support and validity. `Assumed` is an evidence class (§7.2) | §7.3 |
| No-laundering | A derived value is never more certain or less confidential than its inputs | §7.4 |
| FPLINE-REF-nnn | Typed refusal code: 1xx domain law and conservation, 2xx evidence, 3xx authorisation and walls, 4xx safety, 5xx integration, 6xx gym (exit code 7), 7xx commercial and regulatory legality (REGISTRIES.md) | §7.6 |
| Claim | A value with units, interval, evidence and provenance | §8.2 |
| LegalFact | A legal status that only an issuing body establishes; the system never asserts it | §8.3 |
| FilingFact | A value read from a filed document, with accession and cell address | §8.6 |
| QuadTemporalStamp | physical_valid_time, collection_time, availability_time, record_time | §9.6 |
| LegalTime | The time a rule, order or tariff sheet is in force | §9.6 |
| Anchor | Externally timestamped digest that fixes when a record existed | §9.7, §39.8 |
| KK, KU, UU | Known-knowns, known-unknowns and unknown-unknowns layers L0–L7 | §10.2 |
| REFCLASS | Reference-class record for base rates, with sampling unit, exposure denominator and ontology version (AM-40) | §10.3, §27.6 |
| Forecast ledger | Registered forecasts with resolution rules, scored later | §10.4 |
| Proper scoring rule | Score minimised in expectation by the true distribution: CRPS, log, Brier, Winkler interval | §10.5, §33.7 |
| GasDayPit, e-value monitor | Sequential calibration monitor on PIT values with separate location and dispersion processes; alarm per process at E ≥ 1/α_j (2/α for one stream). The score's support and its admissible stake interval are different objects (E-11; Appendix E.13) | §10.6 |
| DecisionRecord | One of the eight D-41 records with a common header | §26.2–§26.3 |
| DoNothing | Mandatory alternative in every DecisionRecord | §26.2 |
| as_known_at | The information cut-off a decision was made against | §26.2 |
| CaptureAttribution | Who keeps the value of an action: owner, shippers through rates, or nobody | §19.7.3 |
| LegalityCheck | Per-alternative check against cited rules; failures are refusals 790–799 | §26.4 |
| VOI, EVPI, EVSI | Value of information; expected value of perfect and of sample information | §26.5 |
| VoiStatus | Four separate statuses of net VOI (C-18). **NumericalStatus:** `Exact` for finite-state enumeration or a closed form, with numerical SE 0 and only a stated rounding or optimization error; otherwise `MonteCarlo{se, gap}`. `VoiStatus` itself is the numerical sign: Positive, Negative or Indeterminate{se}, Indeterminate only when the absolute net value is within 2·SE plus the stated rounding and optimization error. **ParameterRobustness:** whether the sign holds over the registered parameter intervals. **ModelAdequacy:** whether the decision model's assumptions (for example independent seller acceptance, C-19) are qualified. **Materiality:** whether the margin matters to the decision | §26.5 |
| Flip margin | Smallest change in an input that changes the chosen alternative, reported with its perturbation geometry (AM-41) | §26.6 |
| CosShadow | Model of the cost of service the pipeline would file; real-data outputs stay `screen-only` until the applicable KA-RB-05 row oracle and GATE-TRF-COS pass (D-11) | §19.7.1 |
| RegHazard | Hazard model of a §5 or complaint rate event | §19.7.2 |
| Earned return interval | Interval for NOI ÷ rate base under three cost constructions C1–C3 | §19.8.5 |
| Ratebase | The wedge product: public-filing rate and return screens with workpaper checks | §19.8, §55 |
| Obligation OB-* | Durable, receipted, crash-surviving deadline record | §39.7 |
| BoundaryCoverage | Share of a system's p.520 receipts observed at a public daily border point (D-14) | §50.2 |
| Known answer KA-* | Pinned oracle a component must reproduce to a stated tolerance | §51.3 |
| Mutation gate | Planted-fault test over 12 classes (one trial per deterministic class, 200 per stochastic class), 100% detection in each (D-11) | §51.6 |
| Null battery N0–N3b | Persistence and scaling nulls a fuel model must beat | §51.7 |
| Gate record | Authority object holding a gate's inputs, verdict and run receipt (IW-07) | §51.10, §52 |
| Executable semantic contracts | [DESIGN] The typed objects that carry the distinctions round 5 made executable (R5 review, central redesign). Each has one owning section; prose, appendix rows and gate text are rendered from it or tested against it (§0.9, A-09; X-01). The entries below name each object and its owner | §1.6; §0.9 |
| TransformContract | Declares whether an operation is pointwise or aggregate in support, exact or uncertain, and calibrated marginally or jointly, so support and calibration propagate by operation, not by a universal rule (E-02, E-03) | §7.4 |
| ClaimState | Separates observability, knowledge, freshness, conflict, finality and visibility (E-04) | §7.3, §8.2 |
| `known` | Admissible evidence suffices at the claim's support and validity | §7.3 |
| `stale` | A freshness state: expired or superseded at the query anchor | §7.3 |
| `provisional` | A finality state carrying the correction deadline and its governing rule. A current provisional balance can render at its own vintage and anchor | §7.3, §9.5 |
| CalibrationTransport | NL-4 receipt for carrying calibration through a qualified transform, with the output reference and error properties | §7.4 |
| AmbiguityContract | Finite, registered shared decision semantics for contamination stresses, including the admissible worlds and perturbation geometry (AM-41) | §10.2 |
| DecisionSufficiency | Certificate that a decision stays uniquely preferred within the registered admissible set and tolerance, with its evidence, assumptions and validity | §10.6 |
| RightSpellPanel | Canonical right spells deduplicated by agreement lineage, with holder identity and dated dispositions | §49.7 |
| ValidationPack | Versioned operator-hosted validation task with an observation cut, input checks and a controlled result receipt | §50.11 |
| OperatingEnvelope, ProtectiveDevice, EnvelopeExcursion | The attested command envelope, the model of protection and its faults, and the ledger record of an exogenous crossing | §13.2–§13.3 |
| EventWindow | Qualified transient interval with a declared grid, termination bound and conservative handoff | §13.3, §13.10 |
| AdmittedLaw | Property law qualified for a fluid family, composition representation, phase, state domain, measurand and accuracy claim | §12.3–§12.4 |
| PrMixingPair, GergReducingPair, GergDeparturePair, GergDepartureModel, PureComponentCoefficients | Separate EOS parameter-card families with their own semantics, component ordering and symmetry or reciprocal rules | §12.4, §41.6 |
| SourceGeometry, ReconstructedGeometry | Source and fitted geometry are separate from physical chainage, reported mileage and LRS calibration. The reconstruction error model defines the permitted change | §11.3, §48.6 |
| ObservationCandidate, ObservationProgram | A proposed test or instrument and the priced observation plan for resolving the remaining decision | §14.19 |
| QualificationPopulation, ToolPerformanceCell | The population to which an ILI specification claim applies and its cell record with cluster and reference-measurement treatment | §21.4 |
| EquationSet | A physical rung's identity: conserved state, fluxes, sources, retained and omitted terms, EOS domain, derivatives and scaling. §43 consumes it and never restates a second PDE (A-02, P-01, P-03) | §13.4, §43.2 |
| ClosePolicy | Keeps physical discrepancy, title transfer, retention, recoverable cost and final settlement apart in the period close (A-01) | §39.6, §14.7 |
| LegalProposition | A versioned legal rule with authority type, jurisdiction, transaction scope, effective interval, exceptions, amendment chain and positive and negative fixtures; Appendix J renders the registry (C-21) | §19.6.1; Appendix J |
| DeliverabilityEnvelope | Certified feasible receipt, delivery and shared-station combinations for a firm right's conditions | §16.3.1–§16.3.2 |
| MakeupCreditLot | Vintaged contractual right to apply eligible excess quantity, with its cost basis and draw, expiry and transfer rules | §16.3.8 |
| StorageAccountBridge | Evidence-backed conversion between public storage measures and the corresponding storage or book account at its stated support and basis | §20.1, §20.5 |
| RightSpell, TimeBasis | Distinguish physical rate, period total, billed determinant, daily entitlement and intraday exercise of a capacity right (C-03, C-15) | §49.7, §16.3 |
| Estimand, ObservationOperator | Separate forecast, intervention effect, policy value and counterfactual, and model the lag, revision and missingness of what is observed (E-05, E-06, E-15) | §10.4, §36.5 |
| PublicationClaim, DefenseContract | Release forms assess harm across every locked qualified cell in both runs. Exploit contracts check exact ties and screen undeclared gains across the battery (AM-36, AM-38) | §29.5, §34.6 |
| BuildProfile, PersistenceContract | The actual dependency and feature closure of a shipped build, and the ordering of logical visibility against durable bytes (A-04, A-05, A-08) | §40.2, §39.3 |
| EvidenceRecoveryBundle | Separates integrity verification, decoding, output reproduction and executable replay of retained evidence (A-07) | §39.8 |
| MediumPack | A separately qualified capability pack for one transported medium (fluid, materials, metering, transient, integrity and legal laws) that reuses the claim, rights, evidence and workflow layers (X-08) | §1.10, §12 |
| Specification bundle | The precedence-resolved, offline-resolvable release of the plan's normative text, sources, oracles and requirement map (A-09) | §0.9 |

### A.5 The gym (Hydrotest)

| Term | Meaning | § |
|---|---|---|
| Hydrotest | The gym: sealed synthetic worlds plus a reality lane | §29 |
| Claim types | ModelConditional, RealLane, Parity and Performance; never summed | §29.3 |
| Episode, campaign | One seeded run of a world; a set of episodes over members, seeds and arms | §30.2 |
| Epochs O, C, R, L | Operations day, commercial week and month, regulatory cycle, long-term capital | §30.3 |
| Delegated controller | Certified scripted controller for each tier the agent does not run (DC-O1 to DC-L*) | §30.4 |
| Shadow-Pipeline ensemble | Members calibrated to a real system, each with sealed truth | §31.3 |
| BeliefWorld, TruthWorld | Agent-visible model world and sealed truth world; no TruthWorld handle reaches agent tools | §32.8 |
| SimAct | Actor-visible simulated act carrying the episode alias, role, effect digest and opaque actor alias. | §6.5, §32.3 |
| SimActAudit | Scorer-custody act record that carries the sealed approver identity. Openings follow the authorized retirement protocol. | §6.5, §35.8 |
| SealReceipt | Commitment to sealed truth, minted after the operating-system entropy draw (D-20) | §35.4 |
| Leakage baseline (N-ADV) | Omniscient adversary with full source, attacking the seal under declared budgets (AM-44); never ranked | §35.5 |
| Null arms | N-HOLD, N-RULE, N-SCRIPT, N-TARIFFMAX, N-POS, N-LP, N-PERSIST, N-CLIM; N-OMNI is the bound | §34.2 |
| V_null, V_opt, V_ub | Best null per member; optimum over feasible nonanticipative policies; perfect-information bound | §33.5 |
| Interval G | [G_lo, G_hi] for G = ΔV/H*, from paired CIs and bounds on headroom; never a point (D-21) | §33.5 |
| Headroom τ | 1 − H_lo,ref/H_hi on a consistent positive bracket; ≥ 1 when no eligible reference lower bound over the selected null is positive. Distinct from Kendall τ (AM-27) | §33.5 |
| Qualified cell | For a registered η, a cell whose checks and required auxiliary pairs are valid, whose bracket is consistent, whose H_hi is a proved positive bound and whose auxiliary half-widths are ≤ 0.1·η·H_hi. Lock before scoring under §33.6, which also governs post-lock invalidity (AM-18) | §33.6 |
| Directional vote | A cell votes a ≻ b if the one-sided LCB of V_a − V_b ≥ η·H_hi at the allocated level, at least one-sided 95% | §33.6 |
| Both-run cell intersection | A pairwise decision is stable if ≥80% of locked qualified cells, and ≥8 cells, vote forward in both full runs, with zero reverse votes in either run (D-21) | §33.6 |
| Kendall W | Tie-corrected rank concordance, W = 12S/[m²(k³ − k) − mΣT_i]; Panel W gates only published orders of four or more arms (D-21) | §33.6 |
| KILL-RLPIPE | Apply §34.5 and the §52.3 gate to the prospectively registered selection at η = 0.05, subject to §33.6 publication prerequisites | §34 |
| Terminal value | Each arm continues from its own state over K to U = T + K, then a residual from the post-U state that values contracted and uncontracted capacity on one basis, so deferral past T is never free (D-24; R1 AM-03) | §33.4 |
| Hazard integral H | Σ_j∫₀ᵁ Y_j(t−)λ(FPR_j(t))dt over at-risk features, the predictable compensator of the modelled count; the safety column (D-25; R1 AM-06) | §33.9 |
| Validity coefficient ρ | Spearman rank correlation of gym and real-lane forecast skill across ≥8 claim-roster candidate agents, reference and benchmark-only arms excluded (R1 AM-04) | §36.5 |
| Register before resolve | A forecast counts only if a verified commitment precedes both the target-period start and the earliest public disclosure of the same observation; a later one is a nowcast, never counted (D-26) | §36.3 |
| Discovery, confirmation lanes | Exploratory runs, then sealed confirmation seeds that alone license claims | §35.3 |
| Track TRK-* | Published task families: CEO, CAPEX, FCST, INTEG, RATES, SCHED, TUTOR | §37.3 |

### A.6 Suite, systems and substrate

| Term | Meaning | § |
|---|---|---|
| fpline | Project prefix (D-32): crates `fpline-*`, binaries `fpline`, `fplined`, `fpline-mcp`, `fpline-tui`, `fpline-scored` | §42.3 |
| Idempotency key | `fpline1:<world>:<family>:<scope>:<subject>:<tcoord>:g<gen>` | §6.4 |
| Robot envelope | JSON response wrapper with flags, refusals, receipts and exit code | §44.2 |
| Verb registry | Declared CLI verbs with schemas, refusal sets and cost rows | §44.3 |
| asupersync, Cx | The suite async runtime and its capability context | §40.3 |
| One-Cx rule | One asupersync source state per process graph | §40.3 |
| Stack lock | Per-row pins with posture, rev, closure paths and admission gate | §40.2 |
| Leaf | A frankensim crate consumed by exact rev with an asupersync-free closure (D-28) | §41.2 |
| GATE-FSIM-LEAF-01..03, KILL-LEAF | Admission, adapter behaviour and contract checks, and the leaf fallback rule | §41.2–§41.3 |
| fs-matdb, card, seed-v1 | frankensim material database, its TSV records, and the seed corpus (926 cards at 93cb0d867) | §41.5 |
| matdb_pack | The xtask compiler for TSV cards; the only one that exists (MOR C104) | §41.5 |
| Donation, lift | Code contributed upstream; code copied in with provenance | §41.6–§41.7 |
| simworker | Subprocess that runs a sibling binary under its own toolchain (FMT-SIMJOB-1) | §41.8 |
| FA bridge, outbox, shadow executor | Subprocess link to franken_accounting at its own pins | §25.5 |
| Single writer, CAS | One writer per store; content-addressed object store | §39.2, §39.4 |
| Determinism class | Bit-exact, tolerance-bounded or statistical reproducibility | §43.1 |
| Rider | The suite LICENSE restriction on Restricted Parties (frankensim/LICENSE:12–62, byte-identical in asupersync, frankensqlite and the other siblings; the Parts cite the operative lines 18–44) | §45.7 |
| SYS-GAS-1, SYS-GAS-2 | Alliance US (C000118) at CER Border; Viking (C000581) at Emerson I, provisional, with a roster ranked in advance (`OPEN-SYS-GAS-2-FALLBACK`) (D-14) | §50 |
| SYS-HYD-1 | Manufactured 26-node Y network with three clamped stations | §13, §50 |
| SYS-LIQ-1, SYS-LIQ-2 | Keystone (C001060); SFPP and Epping indexed movements | §50 |
| CompanyBrief | One-page reader summary of a system or company (IW-02) | §19.8, §27.9 |
| OrgSpec | Typed company organisation with intra-company channels (IW-04) | §32.6, §45.3 |
| UntrustedText | Wrapper type for EBB, filing and counterparty text (IW-06, SCN-TEXT-01) | §31.5, §45.4 |
| RISK-, OPEN-, BD- | Risk register, open questions, bead drafts | §53, §54, §57 |

## Appendix B — Brenner verdict register (B1–B7)

B1–B6 are the single-family Brenner passes in `planning/brenner/`. Each ends with a §11 verdict register, condensed
here with the plan section where the verdict lands. Verdicts are [FACT about the pass]. Evidence figures are the
passes' own results (planning quickie, single run) unless B7 replicated them, and B7 FINAL governs where they differ.
The passes write "refuted" for a killed hypothesis. B7 is the cross-family replication behind
`planning/PLAN_SPINE_D_B7_FINAL.md` (B.7).

| Pass | Hypotheses | Survive | Downgraded | Refuted |
|---|---:|---:|---:|---:|
| B1 network and physics representation | 10 | 4 | 2 | 4 |
| B2 gym design and epistemics | 8 | 3 | 3 | 2 |
| B3 commercial value and capital | 7 | 3 | 0 | 4 (three of them survive restated or scoped) |
| B4 substrate and integration | 16 | 5 | 3 | 8 |
| B5 wedge, sequencing and pre-mortem | 8 | 2 | 2 | 4 |
| B6 integrity, safety, control room and OT | 8 | 3 | 2 | 3 |
| Total | 57 | 20 | 12 | 25 |

### B.1 B1 network and physics representation (B1 §11)

| H | Claim | Verdict | Decisive evidence | Plan § |
|---|---|---|---|---|
| H-B1-1 | Fixed steady-first ladder per milestone | Refuted | Transient rung R2 costs 4–11× steady; steady means misstate delivery pressure by 0.31–0.65 MPa and energy by 1.1–4.5%; feasibility flips near capacity (Q3c, Q6) | §13.13 |
| H-B1-2 | One implicit network engine from M0 | Downgraded (restated) | dt = 1 h breaks the 1% linepack falsifier (2.2%); dt ≤ 30 min holds and is dx-insensitive (Q6); B7 D-15 later limits 30 min to event-free intervals | §13.5 |
| H-B1-3 | fs-gas explicit Euler as the core | Refuted | No real-gas network (`network.rs:199-233`); CFL cost 1.85 h per 10-year episode at best; 80-crate asupersync closure | §13.13, §41 (KILL-EXPLICIT-WORLD) |
| H-B1-4 | Surrogate-first gym physics | Refuted | R2 already beats the target 5–18×; surrogate coverage 0.68 at optimiser-selected points (Q8) | §13.13 (endpoint re-solve, KILL-SURR-AUTH) |
| H-B1-5 | Fidelity per quantity of interest by claim contract | Survives | The cheapest adequate rung differs by QoI on the dynamics and EOS axes; an asupersync-free `FidelityGraph` exists | §13.13 |
| H-B1-6 | Public observables define the state | Downgraded | Envelopes change under agent actions; daily envelopes overstate hourly margin by 0.31–0.65 MPa; OAC is operator model output | §11, §32 (observation contract) |
| H-B1-7 | Liquids: incompressible steady plus Lagrangian batches, MoC in event windows | Survives | Event MoC under 1 s; continuous MoC 5–18 sim-days per hour; Joukowsky 259 psi against 144 psi (Q5) | §13.10, §18.3 |
| H-B1-8 | Linear-referenced spine with a compiled hydraulic graph | Survives | Every free attribute source is range- or point-shaped (E054, E055, E057, E060); PODS precedent | §11 |
| H-B1-9 | EOS split: Peng–Robinson for hydraulics, GERG-2008 or AGA-8 for measurement | Survives | PR +0.5–2.75%, Peneloux +0.29–0.94%; spurious LAUF 0.10–1.32% against a 0.2% signal (Q1, Q1b) | §12.4 |
| H-B1-10 | Compute bounds M0–M3 to one system | Refuted | 0.02 s per sim-day per system; an all-US-equivalent decade in about 33 min on 8 cores [HYP, linear] (Q6d) | §13.14 |

### B.2 B2 gym design and epistemics (B2 §11)

| H | Claim | Verdict | Decisive evidence | Plan § |
|---|---|---|---|---|
| H-B2-1 | The suite gym contract (E031, E072) is sufficient as specified | Downgraded (restated) | Single implementation, single Shadow and finalist-only audits (S1–S4, Q2, Q4, W7) | §29 |
| H-B2-2 | One long-run economic scalar with penalties is the score | Refuted | Q4 sign flip across regulator variants; penalties can be bought (R4 §9.5); Q3 noise | §33 (economic G is one column) |
| H-B2-3 | Epistemic conduct is the primary meaning of "manages better" | Downgraded | Decision quality is not prediction loss (W16); coverage can be gamed (Q2) | §33.7 |
| H-B2-4 | Hierarchical event-driven management epochs | Survives | Q6 token budget, E022 physics budget, E066 decision calendar | §30.3 |
| H-B2-5 | In-process type-sealed truth suffices | Refuted | Public constructor, deterministic key, and `seed_root` and `condition` visible in observations (S1, S2) | §35 (OS-entropy seeds, `fpline-scored`, GATE-GYM-SEAL-01) |
| H-B2-6 | Shape-symmetric surface with environment-minted tokens | Survives (restated) | Visible scorers are gamed (W7); key custody (S6) | §32, §44 (one verb registry, approver ensemble) |
| H-B2-7 | Normalised regret, worst case over a Shadow ensemble | Survives (restated; bound part open) | W11–W13, W19; R3 §5 three-gap; T1 and T3 pending | §33.5 (interval G, KILL-GYM-MEANING) |
| H-B2-8 | No gym; a real-world tournament only | Downgraded (refuted as the sole score) | No wall-clock proof (S5); daily public series are viable (Q5) | §36 (reality lane, GATE-GYM-VALIDITY-01) |

### B.3 B3 commercial value and capital (B3 §11)

| H | Claim | Verdict | Decisive evidence | Plan § |
|---|---|---|---|---|
| H-B3-1 | Operations first | Refuted for gas; downgraded for liquids and fixed tolls | p.520 in-kind recovery 81–84%; NBPL operations capture ≤$8M against ≥$93M at stake; Keystone O&M 2–4% | §14.10, §26 (CaptureAttribution) |
| H-B3-2 | Contract book first | Survives (restated; discretion bounded) | Remaining term 2.35–4.65 yr; 51.6% expiring; ROFR to maximum rate; 86% recourse at NBPL | §16 (`CapacityRight` first) |
| H-B3-3 | Regulated returns cap value | Refuted as a cap; survives as hazard plus shadow | Page 700 IQR 0.71–1.58; 21 of 25 persist; §5 is prospective; 2016 cases at 15.8–24.9% ROE | §19.7 (`CosShadow`, `RegHazard`) |
| H-B3-4 | Capital-option engine | Survives for brownfield; greenfield only with a regime chain | 5.6× against ≥10.6×; Mountain Valley 2.2–2.7×; ACP; Keystone XL | §27 (`ExpansionOption`, `RegimeChain`) |
| H-B3-5 | Position and discrete events | Survives (restated) | Value steps at dated events; NBPL event ratio about 11–30 [HYP; B7 D-38 removed the multiple] | §16, §26 (D-38 position-event calendar) |
| H-B3-6 | Acquisition information asymmetry | Refuted as primary; survives as downside avoidance | ONEOK −9%; the seller holds the data room; public signals are free | §27 (`AcquisitionCase`) |
| H-B3-7 | Merchant and commodity optionality | B3 verdict (historical): refuted for FERC pipelines; survives scoped. **Reopened in round 5 (C-01) as a narrower [HYP]:** a pipeline can capture some basis-linked value, but only the part an authorized negotiated-rate formula transmits to it | B3's decisive evidence was "basis-linked rates are barred; the shipper holds basis". The bar rested on the 2003 policy, which the 2006 order on rehearing withdrew (Appendix J.5) [FACT]. That the shipper holds an uncontracted spread option is unchanged: it is not pipeline revenue. The reopened hypothesis is tested by formula replay on supported and unsupported agreements, with zero owner credit for a shipper's uncontracted option | §15.3.1, §16.3.6, §19.7.3, §20 (scoped election modules) |

### B.4 B4 substrate and integration (B4 §11)

| H | Claim | Verdict | Decisive evidence | Plan § |
|---|---|---|---|---|
| H-B4-1 | asupersync `=0.7.0`, one id, Cx confined | Survives (restated) | 0.7.0 is on crates.io; every in-graph need resolves to 0.7.0 or is asupersync-free | §40 |
| H-B4-2 | The 0.6.2 universe | Refuted | frankensim above `fs-exec` floats at 0.7.0 or later and cannot join a 0.6.2 graph | §40 |
| H-B4-3 | Follow sibling HEADs by path | Downgraded | frankensim's own path lock is stale and holds two ids; shared checkouts move | §40 (pinned constellation fallback) |
| H-B4-4 | Lift-only frankensim | Downgraded | 88.6k–202.6k lines; the return path is cut | §41 (small lifts with a drift gate) |
| H-B4-5 | Leaves by revision; incubate and donate; heavy physics out of process | Survives (leading; T-1 and T-4 pending) | Clean closures, low churn, no out-of-repo paths | §41.2 (GATE-FSIM-LEAF-01, KILL-LEAF) |
| H-B4-6 | franken_pipelines inside frankensim | Refuted | No non-physics layer of any sibling lives in frankensim; compose-only | §41 |
| H-B4-7 | Thin orchestration over subprocess tools | Refuted | The physics exists as no CLI verb (E015, E020, E025) | §41, §42 |
| H-B4-8 | Full Bedrock now, conservation at commit | Refuted in the "now" form | No M0–M3 second writer; tariff windows of 6 + 3 months | §39 (GATE-MULTINODE-01) |
| H-B4-9 | Single-writer log, CAS and projections; conservation at close with vintages | Survives | Bedrock properties met on one node | §39 |
| H-B4-10 | No persistent authority; the episode log only | Refuted | Public-data vintages and leaderboard commitments outlive episodes (E044, E031) | §39 |
| H-B4-11 | FA bridge from M0 | Downgraded | FA has 13 units and is RED; ceiling about 2,500 entries | §25.5 (M2–M3, INT-FA-PL-001) |
| H-B4-12 | Shadow ledger first, bridge later | Survives (restated: money-only outbox) | Consumer-owned estimates post as amounts; volumes stay in Prover and Linepack (E008) | §25.5 |
| H-B4-13 | Wait for FA | Refuted | Money legs need no volumetric units | §25 (outbox at M1) |
| H-B4-14 | One verb registry for CLI, MCP and TUI | Survives (restated) | FA, mining and robotics registries; fastmcp `=0.6.2` | §44.3 (GATE-VERBS-01) |
| H-B4-15 | Shared `franken-gym-contract` crate now | Refuted in the "now" form | No second implementation exists | §42 (GATE-GYM-SHARE-01) |
| H-B4-16 | `fpipe-` prefix and `fpipe` binary | Refuted | `fpipe` and `fpl` are taken on crates.io | §42.3 (`fpline-`, D-32, GATE-NAME-01) |

### B.5 B5 wedge, sequencing and pre-mortem (B5 §11)

| H | Claim | Verdict | Decisive evidence | Plan § |
|---|---|---|---|---|
| H-B5-1 | Measurement and LAUF assurance on public gas accounts | Refuted as the wedge | Identity holds in 512 of 537 rows; about 37% negative LAUF; p.508 = p.520; LAUF is non-identifiable (E069) | §14.10 (retention ledger), §55 (M5 Prover) |
| H-B5-2 | Hydraulic twin of NBPL calibrated to OAC | Refuted as the wedge | Monchy is 13–14% of receipts; 0/3 EBBs archived | §13, §50 (NBPL demoted) |
| H-B5-3 | Ratebase: reproduce the regulator's computations and screen all filers | Survives (the wedge) | Kahn −1.40 against −1.42 pp; multiplier 1.014222 against 1.014290; 8/8 objects reused | §19.8, §55 (KA-RB-01 under B7 D-11) |
| H-B5-4 | Synthetic-only gym first | Refuted as the wedge | No public resolution of synthetic scores; licence rider (E034) | §29, §55 (synthetic company at M1) |
| H-B5-5 | Integrity belief ledger first | Refuted as the wedge | No segment data (E050); PHMSA already publishes cohort trends | §21 (M5 evidence-state map) |
| H-B5-6 | Investor-first diligence twin | Downgraded | About 2–3 public deals a year (E063); confidential data rooms | §55 (M4 investor channel) |
| H-B5-7 | Reality-resolved forecasting benchmark | Survives (restated; not the wedge) | No dated decision consumes a leaderboard (W7); about 860 resolution events a year | §36 (reality track from M2) |
| H-B5-8 | Tariff-as-code compiler | Downgraded; feasibility [OPEN] | No M0 known answer (W8, W9); rate basis is necessary | §19 (`RateBasis` at M1) |

### B.6 B6 integrity, safety, control room and OT (B6 §11)

| H | Claim | Verdict | Decisive evidence | Plan § |
|---|---|---|---|---|
| H-B6-1 | Integrity determinations are the wedge | Refuted | No unity data (E050); 192.712(b)(1), (f), (g) name human determiners; Part T 15% probabilistic | §21 (`PublicIntegrityEvidenceProfile`, GATE-GIRTH-PUB-01) |
| H-B6-2 | Evidence-state ledger, capped claims, floors, three-valued alarms | Survives (amended) | Parts F, Q, R and T give per-OPID content a checklist cannot | §21, §22 (INV-SAFE-01 to 09) |
| H-B6-3 | Exclude the physics; economics plus evidence only | Refuted | Failures at a 0.833×MOP median (Q2); 65 episodes per arm needed (Q12); 192.933(a) capacity coupling | §22, §31 (defect-level physics) |
| H-B6-4 | Models live in the gym; no real-segment engineering numbers through M6 | Survives | Onset is unobservable (Q13); public marginals anchor the generator | §31, §49 (GEN-01, GEN-02, LDS-01) |
| H-B6-5 | Live control-room advisory (LDS triage, fatigue score) | Refuted | 192.631 duties; fatigue 2 of 7,923 (Q3); CPM 1–59% (Q1) | §23 (KILL-LIVE-CR; Console as obligation calendar) |
| H-B6-6 | Decide on the posterior, not the reported depth | Downgraded | Reported 82% gives P(>80%) of 0.0007 or 0.29 by prior (Q11) | §21 (add-only lattice, KILL-HOOP-1) |
| H-B6-7 | Methane reconciliation as a near-term live product | Downgraded | GHGRP only to RY2023; Subpart W suspension proposed; WEC removed | §24 (Blowdown gym-first) |
| H-B6-8 | OT security as invariants plus gym scenarios | Survives | TSA directives are SSI; geometry is restricted (E046) | §45 (INV-OT-01 to 04) |

### B.7 B7 cross-family replication

**Question and squad [FACT; B7 HANDBACK].** Which B1–B6 survivors hold up against real bytes and primary code under
a cross-family squad, and which §D decisions must change? Session `RS-20261128-which-franken-pipelines-design`,
NTM `franken_pipelines--b7`: pane 0 Claude, panes 1 and 2 Codex, pane 3 Gemini. The binding text is
`planning/PLAN_SPINE_D_B7_FINAL.md`, a byte copy of v8, SHA-256
`93d931a91d0a04340e19a820526ea7647df8c5b0ad6e54433a15c71c15e7f672`. It supersedes 21 §D entries.

| §D | What changed in B7 FINAL | Change-log rows |
|---|---|---|
| D-03 | The real-data floor comes from approved, versioned operator inputs. A missing input gives `Indeterminate` and goes to a responsible non-controller human; no model drops, defers or reclassifies a floor action (KILL-HOOP-1, zero in ≥10⁶ realizations [TARGET]). The gym alert machine has fixed deadlines and zero silent clears | v2 consolidation |
| D-04 | Through M6, no route to controllers, consoles, setpoint advisory or alarm management; static dependency and routing tests fail closed. A later read-only tool is `OPEN-CONTROLLER-ADVISORY` | v2 |
| D-10 | Cadence and quantity type are recorded per stream. Intraday hydraulic outputs stay `ModelledUncalibrated` until D-14's contract passes. `KILL-PHYS-NULL` uses the frozen pp. 508–509 panel and all five nulls for annual level PredictionQualification. An action-response claim needs InterventionQualification (§34.9; AM-37). Realized-input runs are hindcasts | v2 |
| D-11 | Exact FERC workpaper oracles (KA-RB-01, ≤1×10⁻⁹ pp); KA-RB-01R lineage kept failed at 192/154; KA-RB-02 to 04; KA-RB-05 historical closure with a preregistered official row oracle; GATE-TRF-COS ≥95% of complete records within $1; `screen-only` until both pass; probe counts relabelled [HYP]; 12-class mutation gate at 100% per class | F43, F45, F55, F61, F71 |
| D-12 | About 36 months with M2 at about 12; 12 D-I items each an `OPEN-` with a default; M0–M2 independent of frankensim, FA, the EBB archive and operator data; M1 ships CosShadow only as `screen-only` until D-11's gates pass; M2 counts only forecasts committed before the target-period start and the first public disclosure | F35, F54, F61, F64, F67, F76 |
| D-13 | An archive-only EBB collector needs owner approval (`OPEN-EBB-HARVEST`, default no collection); M0–M2 are independent of it | v2 |
| D-14 | Slots by observable decision. GTN demoted (78.38%, 79.26%, 5/12 quarters); Northern Border kept for recontracting history; Alliance SYS-GAS-1; Viking SYS-GAS-2, provisional, with `OPEN-VIKING-HEAT` and a fallback roster ranked in advance (`OPEN-SYS-GAS-2-FALLBACK`); each null's throughput series named | F44, v6 Viking row, F73, F78 |
| D-15 | One θ residual; θ ∈ [0.50, 0.55], nominal 30-min steps only on event-free intervals; θ and step switch inside events; corrected trip table and a finer θ = 1 grid | F41, F47, F59 |
| D-18 | GERG-2008 and AGA-8 DETAIL for model-derived natural-gas claims. Other families use their admitted law (§12.4; AM-46). Heating value uses the component method (§12.5; AM-47); GATE-EOS-NIST relative ≤1×10⁻⁸ with explicit zero checks; reported energy arithmetic may precede it | v2 |
| D-19 | GATE-PHYS-THRU (≥219,150 sim-days/h/core on SYS-HYD-1 and a ≥100-node scale fixture); GATE-PHYS-LONGSTEP; published networks only under owner-approved terms; toy pressures are end-of-day | F41, F42, F59 |
| D-20 | `fpline-scored` runs as its own OS user. Arms are frozen, then the scorer draws seeds from OS entropy, publishes only the hash and reveals after the release decision. Isolation, noninterference and computational resistance have separate contracts, including actual key checks across hidden/observable domains at any counter (§35.5; AM-44) | F37, F50 |
| D-21 | Paired ΔV; interval G only; H_hi a proved relaxation bound; mask locked from audited auxiliary evidence; two full runs; both-run cell intersection with zero reverse votes; Panel W only for published orders of ≥4 arms with every implied pair passing; D-23 conduct table and reporting oracles (§32.5; AM-39); DefenseContracts with exact ties and battery-wide screening (§34.6; AM-36), publication forms (§29.5; AM-38) and typed scores (§33.7; AM-43); noncentral-t sizing; token-budget realism; `OPEN-GYM-STAT-1` | F32, F34, F36–F40, F51, F52, F57, F60, F62, F66, F68, F69, F72, F74, F77 |
| D-22 | The pilot delegates the O tier to frozen scripted controllers; calls are counted across D-05 principals | F38 |
| D-24 | As-known-at balances and clocks; each arm continues from its own state over K to U = T + K; booked cash once; regulatory-reset term; three-rate sign check | F33, F49, F53 |
| D-25 | Conditional synthetic hazard integral with incident counts separate; an integrity rank only after D-33 | v2 |
| D-26 | Pinned receipt authority and blinded commitment; the receipt must precede the target-period start and the earliest public disclosure of the observation; nowcasts never count; exact Spearman tails. Each matched family shares its ObservationOperator, including the dated release calendar and as-of n_eff (§36.5; AM-45) | F48, F54, F56, F64, F67, F76 |
| D-28 | Leaves qualified per revision and feature set; GATE-FSIM-LEAF-01 by the end of M1; per-iteration RPC excluded on the tested budget | v2 |
| D-30 | Domain subledger first; money-only outbox by M1; FA subprocess behind INT-FA-PL-001 at M2–M3 | v2 |
| D-33 | Thin public evidence profile (GATE-GIRTH-PUB-01); GEN-01, GEN-02 and an independent-family decision test and certified gain over the preregistered compatible latent × policy domain before any integrity rank (AM-49); public LDS parity jointly compares both final-volume-bin observables with capped simulation uncertainty (AM-48); GEN-02 withdraws ranks from every channel | F35 |
| D-38 | In-kind recovery 81.00% (FY2023) and 80.77% (FY2024); ≤2.5% only for in-kind systems (`OPEN-THESIS-1`); event multiples removed | F46, F58, F63 |
| D-39 | `CapacityRight` and `PositionEvent` first, then `CosShadow` under KA-RB-05 or its official fallback and GATE-TRF-COS | F45, F61 |

"v2" marks entries whose text took its present form in the round-3 consolidation of round-2 proposals and F01–F30.

**Cross-family disagreements [FACT; B7 `distillations/disagreement_register.md`].** The register lists 24 genuine
or apparent disagreements across the three family pairs. Twelve were settled by evidence, eleven were carried to the
plan as OPEN, and one needs the owner. Its closing table gives all 54 §D rows (42 entries and 12 D-I items) a B7
status of holds or amended; no entry was killed outright, though parts of D-11, D-14, D-15, D-21 and D-24 were.

| DR | Pair | §D | Resolution |
|---|---|---|---|
| 01 | Claude–Codex | D-11 | Settled: the original aggregate test stays failed; workbook conformance and lineage are separate gates |
| 02 | Claude–Codex | D-11 | Settled: 508/508, 491/508 and 512/537 Page 520 results reported separately |
| 03 | Claude–Codex | D-11 | Settled: the workbook certifies its own calculation; lineage stays open under KA-RB-01R |
| 04 | Claude–Codex | D-11 | Settled for gate structure: the old 68% aggregate catch rate fails |
| 05 | Claude–Codex | D-11 | Settled for packet scope; the two NGPL staff-ROE cases stay open |
| 06 | Claude–Codex | D-21 | Settled: no fixed dollar hurdle passes the registered toy; the headroom-relative hurdle stands |
| 07 | Claude–Codex | D-21 | OPEN: the scoring pilot does not qualify the complete gate |
| 08 | Claude–Codex | D-19 | Settled: one same-run end-to-end throughput target |
| 09 | Claude–Codex | D-15 | Settled against a universal step; event refinement pending |
| 10 | Claude–Gemini | D-14 | OPEN: Viking energy qualification (`OPEN-VIKING-HEAT`) |
| 11 | Claude–Gemini | D-21, D-24 | OPEN: multi-year transfer (`OPEN-GYM-LONG-CONFIRM`) |
| 12 | Claude–Gemini | D-21 | OPEN: practical dollar cost; the token cap governs |
| 13 | Claude–Gemini | D-12 | Settled: a reproducible public assurance slice first, not physics |
| 14 | Claude–Gemini | D-11 | OPEN: demonstrated adoption (`OPEN-RB-ADOPTION`) |
| 15 | Codex–Gemini | D-12, D-28 | OPEN: leaf integration qualification; firewall plus parallel track |
| 16 | Codex–Gemini | D-14 | OPEN: energy parity; Viking stays a provisional candidate |
| 17 | Codex–Gemini | D-10 | Settled: cadence comes from the named series |
| 18 | Codex–Gemini | D-15, D-28 | OPEN: literal paired falsifier; the hot-path worker is excluded |
| 19 | Codex–Gemini | D-33 | OPEN: incremental value of the thin profile |
| 20 | Codex–Gemini | D-03 | OPEN: elective ranking under constrained budgets |
| 21 | Codex–Gemini | D-04 | Owner: read-only authority after M6 |
| 22 | Codex–Gemini | D-11 | OPEN: the Ratebase adoption threshold |
| 23 | Codex–Gemini | D-12 | Settled: workbench plus a playable company gym |
| 24 | Codex–Gemini | D-26 | Settled: a positive coefficient licenses forecast transfer only |

**Fresh-eyes process record [FACT; B7 `critiques/`, `session-logs/`].** Each version was written by one family and
audited by another. Severity counts are the auditors' dispositions (critical / high / medium / low).

| Round | Text audited (author) | Auditor | Findings | Severity | Outcome |
|---|---|---|---|---|---|
| 1 | Lead's extraction of the round-2 proposals | pane 2, Codex | F01–F18 | 0 / 7 / 10 / 1 | Fixes appended as amendments |
| 2 | The amended text | pane 3, Gemini | F19–F30 | 2 / 6 / 3 / 1 | Stacked fixes had deleted definitions, softened a gate after evidence (F20) and corrupted the trip table (F21); pane 1 (Codex) consolidated v2 |
| 3 | v2 (Codex) | pane 0, Claude | F31–F50 | 1 / 4 / 11 / 4 | v3 by pane 0 (Claude) |
| 4 | v3 (Claude) | pane 2, Codex | F51–F59 | 0 / 5 / 4 / 0 | v4 by pane 1 (Codex) |
| 5 | v4 (Codex) | pane 3, Gemini | F60–F65 | 0 / 3 / 2 / 1 | v5 by pane 2 (Codex) |
| 6 | v5 (Codex) | pane 0, Claude | F66–F71 | 0 / 3 / 2 / 1 | v6 by pane 3 (Gemini), adding the Part VI Viking evidence |
| 7 | v6 (Gemini) | pane 1, Codex | F72–F75 | 0 / 4 / 0 / 0 | v7 by pane 0 (Claude); F75 routed to the Part drafters |
| 8 | v7 (Claude) | pane 2, Codex | F76–F79 | 0 / 1 / 3 / 0 | v8 by the lead, exact fixes applied verbatim |
| 9 | v8 (lead) | pane 3, Gemini | Verification only | "VERIFIED: no critical or high" | FINAL installed with its SHA-256 |

The stopping rule was stated before round 8 (MO-07g). If round 8 left high findings, round 9 would only verify that
the exact fixes held and contradicted nothing, and residual statistical edge cases would be carried as labelled
OPEN items. Round 9 checked F76–F79 at their operative lines and confirmed that F76 does not weaken the
target-period-start or resolving-vintage rules. The gym-statistics residue is `OPEN-GYM-STAT-1`.

**Convergence label [FACT; PLAN_SPINE B7 status, DRIFT-CHECK].** B7 stopped at its round cap and did not converge
under the Brenner method, which needs two consecutive trivial fresh-eyes rounds; round 9 verified fixes only. 13 of the
16 high findings in rounds 4–8 came from the previous round's fixes, and 17 of 36 critical or high findings sit in
D-21 and D-24. D-21 and D-24 are therefore frozen, not converged: no published rank or G interval relies on them
until both GATE-GYM-STATREV-01 and OPEN-GYM-STAT-1 close. The round-3 review runs before M2 (§33.6).

| Live thread | Next action | Owner |
|---|---|---|
| Gym statistics (`OPEN-GYM-STAT-1`) | Round 3 reviews and independently re-audits the R2 amendments and the deferred tail decision under GATE-GYM-STATREV-01. BD-202 calibrates the full D-21 release rule under common cell shocks and the shared exogenous panel. Publication follows §33.6 | Lead and out-of-family reviewers; review before M2 |
| Viking (`OPEN-VIKING-HEAT`, `OPEN-SYS-GAS-2-FALLBACK`) | Bound the heat basis independently and freeze the ranked successor roster before any fallback result opens | plan, M1 |
| Non-in-kind systems (`OPEN-THESIS-1`) | Estimate operations value per system for the roughly 19% without in-kind recovery | plan, M2 |
| F71 COS probe | Rerun the staging counts with an archived script | M0 |
| F75 | Part drafts must match FINAL (this delta pass) | lead |
| Owner items | Public naming, the EBB archive posture, the FERC key and the frankensim licence rider | owner |

## Appendix C — Idea wizard: 30 → 5 → 15

**Method [DESIGN; IW §2–§3].** Round 1 of `/idea-wizard` produced 30 candidates (C-01 to C-30). Each was scored 1–5 on
ten criteria and ranked by W = (2·Useful + 2·Pragmatic + 1.5·Accretive + Σ of the other seven) / 12.5. The rubric cut
any candidate with a 1 on any criterion, then any with W < 3, ranked the rest, and folded a weaker candidate into a
stronger one when it was mainly a part of it. The scores are judgments, not measurements. The lead adopted all 15
survivors (ASSEMBLY_NOTES "Idea wizard dispositions"); IW-15 is conditional.

### C.1 The 30 candidates by score

| Rank | Cand. | Title | W | Outcome | Reason or home |
|---:|---|---|---:|---|---|
| 1 | C-01 | Registry-first assembly with a plan linter | 4.66 | IW-01 | Absorbs C-05 |
| 2 | C-03 | CompanyBrief | 4.50 | IW-02 | — |
| 3 | C-02 | Reader questions as a registry with executable recipes | 4.45 | IW-03 | Absorbs C-09 |
| 4 | C-11 | OrgSpec and typed intra-company channels | 4.28 | IW-04 | — |
| 5 | C-04 | Anchor diffs and watch rules | 4.22 | IW-05 | Absorbs C-19 |
| 6 | C-14 | Untrusted text and adversarial counterparty text | 4.00 | IW-06 | — |
| 7 | C-26 | Gate records as authority objects | 3.99 | IW-07 | — |
| 8 | C-25 | eCFR quote and edition verifier, pending-rule watch | 3.94 | IW-08 | — |
| 9 | C-12 | Discovery-lane debrief | 3.89 | IW-09 | — |
| 10 | C-06 | Complete precondition reports | 3.87 | IW-10 | Absorbs C-28 |
| 11 | C-20 | Owner decision queue with blocking dates | 3.82 | IW-11 | Absorbs C-18; unblocks IW-02, IW-14 and the month-12 test |
| 12 | C-27 | Unified wording lint | 3.71 | IW-12 | — |
| 13 | C-05 | One resolver for every ID | 3.71 | Folded | IW-01 by-product: `fpline explain <any-id>` |
| 14 | C-09 | Public fixture world `FIX-PUB-1` | 3.70 | Folded | Fixture layer under IW-03 and IW-13 |
| 15 | C-13 | Tutorial ladder `TRK-TUTOR-01` | 3.66 | IW-13 | — |
| 16 | C-21 | Reality-lane open rounds | 3.62 | IW-14 | Absorbs C-22 |
| 17 | C-22 | Same-anchor baseline registration | 3.42 | Folded | IW-14's baseline rule |
| 18 | C-19 | Filing-day turnaround SLO | 3.38 | Folded | IW-05's first standing watch |
| 19 | C-15 | World-step memoization across paired arms | 3.34 | IW-15 | Conditional (C.2) |
| 20 | C-28 | Refusal-fix efficacy metric | 3.33 | Folded | IW-10's metric |
| 21 | C-18 | Reader trials and a first-reader decision rule | 3.26 | Folded | IW-11's evidence for OPEN-RB-3 |
| 22 | C-08 | Unit-suffixed literals | 3.26 | Cut | `fpline-units` already refuses undeclared units (§38, §44.3) |
| 23 | C-07 | Cost rows and `--estimate` on every compute verb | 3.10 | Cut | `gym estimate`, `survey harvest plan` and simworker budgets cover it |
| 24 | C-23 | Tariff clause atlas | 3.06 | Cut | L effort over about 150 eTariffs; revisit after reader trials |
| 25 | C-16 | Scenario cards by professionals | 3.00 | Cut | Matters only with external professionals (OPEN-GYM-10) |
| 26 | C-17 | Mode-parity transcripts as examples | 2.92 | Cut (A = 1) | GATE-CORE-04 and GATE-GYM-VERB-01 already record them |
| 27 | C-10 | Agent working notes | 2.88 | Cut | Taint and lane questions in the authority store |
| 28 | C-29 | Regulator-model axis in live records | 2.88 | Cut | Covered by `Structural{model_set}`; near the INV-GYM-08 line |
| 29 | C-30 | Live-advisory disposition records | 2.78 | Cut | Live is owner-gated, M5 at the earliest |
| 30 | C-24 | Daily ShadowPublic desk routine | 2.76 | Cut (A = 1) | §6.3 and RQ-EBB already produce ShadowPublic counterfactuals |

### C.2 The 15 adopted ideas, the lead's disposition and where they live

| IW | Idea | Lead disposition | Owner Parts | M |
|---|---|---|---|---|
| IW-01 | Registry-first assembly, plan linter, `fpline explain <id>` | Adopt; `planning/tools/plan_lint.py` and REGISTRIES.md exist | §0.7, §7.6, §44 | M0 |
| IW-02 | CompanyBrief | Adopt | §11, §16, §19.8, §21, §27, §30, §44 | M1 gym, M2 public |
| IW-03 | Reader questions as an executable registry | Adopt | Part I §3, every §N.1 table, §44 (GATE-ROBOT-01) | M0, M2 |
| IW-04 | OrgSpec and typed channels | Adopt; realises the D-05 SoC walls | §6, §7, §32, §37, §45 | M1 |
| IW-05 | Anchor diffs, watch rules, filing-day SLO | Adopt | §9, §19.8, §39, §44, §47 | M0, M1 |
| IW-06 | UntrustedText, SCN-TEXT-01 | Adopt; prompt-injection defence for EBB, filing and counterparty text | §31, §32, §35, §44, §45 | M1 |
| IW-07 | Gate records as authority objects, `fpline gate` | Adopt | §0.2, §0.7, §39, §52, §55 | M0 |
| IW-08 | eCFR quote and edition verifier, pending-rule watch | Adopt; covers PHMSA-2025-0019 | §0.7, §6, §21–§22, §39, Appendix J | M0, M1 |
| IW-09 | Discovery-lane debrief with counterfactual attribution | Adopt | §26, §33, §35 | M1, M2 |
| IW-10 | Complete precondition reports, refusal-fix efficacy | Adopt | §6, §7, §30, §44 | M1 |
| IW-11 | Owner decision queue with blocking dates | Adopt | §D-I, §19.8, §54 | M0 |
| IW-12 | Unified wording lint | Adopt | §6.5, §19.8.4, §28, §29, §44 | M0 |
| IW-13 | Tutorial ladder TRK-TUTOR-01 | Adopt | §34, §35, §37, §44 | M1 |
| IW-14 | Reality-lane open rounds | Adopt as an M2 TARGET | §10, §34, §36 | M2 |
| IW-15 | World-step memoization across paired arms | Adopt conditionally: only inside the sealed scorer process, no information between arms; gated on replay bit-identity with memoization on and off | §30, §35, §41 | M2 |

### C.3 Why these five lead

The top five (IW-01 to IW-05) share one property [DESIGN; IW §3.3]: each removes a cost that every agent or reader
would otherwise pay again and again. IW-01 removes vocabulary and code drift. IW-02 removes the orientation script
each company episode and each acquirer's first hour would rebuild. IW-03 turns "what can this answer" into executable
recipes that GATE-ROBOT-01 checks. IW-04 makes the D-05 walls a typed organisation, not a convention. IW-05 makes
change in filings, tariffs and rules visible on the day it happens. The next ten harden the system: IW-06 to IW-08
cover injection, gate integrity and regulatory drift; IW-09 to IW-12 cover attribution, refusals, owner blocking and
wording; IW-13 to IW-15 cover onboarding, external rounds and gym cost.

## Appendix D — EV matrices and decision cards

Each card instantiates one D-41 record (§26.2–§26.3) with the common header: alternatives including DoNothing,
`as_known_at`, CaptureAttribution, LegalityCheck, flips, forecasts and VOI. DoNothing is the family's null policy
from §26.3. Money is $M of present value at 7% unless stated. VOI uses §26.5: VOI(o) = E_y[max_a E(U | a, y)] −
max_a E(U | a). A record whose family has no information option (§26.3 "—") reports VOI as NotApplicable and gives
EVPI as a ceiling only. Inputs are **[HYP, illustrative]**; outputs are **[FACT about the computation; planning
arithmetic, single run]**.

### D.0 Summary of the eight cards

| Card | Chosen | Runner-up gap | EVPI | Information option: EVSI − cost | VoiStatus (NumericalStatus `Exact`, SE 0, where applicable) | Tightest flip |
|---|---|---:|---:|---|---|---|
| D.1 `rcd_` | Discount in band, 10-year term | 14.0 | 12.0 | Solicitation: 4.40 − 0.30 = +4.10 | Positive | P(tight) ≥ 0.765 (now 0.60) |
| D.2 `red_` | Stay (DoNothing) | 5.42 | 18.07 | — | NotApplicable | Mean hazard ≥ 0.109/yr in a point model |
| D.3 `oss_` | Run the season | 45.85 over FID now | 67.5 | Pure-signal season: 50.85 − 5.0 = +45.85 | Positive | Accuracy < 0.625; prior ≥ 0.882 |
| D.4 `fid_` | FID at subscribed size | 148.0 | 7.5 | FEED: 0.00 − 10.0 | Negative | E[cost ratio] ≥ 1.733 (now 1.24) |
| D.5 `acq_` | Bid lower (1,000) | 13.4 | 5.64 | Diligence: 3.172 − 3.00 = +0.172 | Positive (narrow; sign not stable over its parameter interval, see below) | P(liability) ≥ 0.373 (now 0.15) |
| D.6 `abn_` | Abandon in place | 9.6 | 4.80 | Removal-cost study: 2.88 − 1.50 = +1.38 | Positive | P(low cost) ≥ 0.818 (now 0.60) |
| D.7 `igp_` | Floor plus digs on F1, F2 | per feature | 0.197 | ILI re-run: 0.197 − 0.900 | Negative | F3 digs above P(fast growth) = 0.400 |
| D.8 `stp_` | Discount in band | 0.248 | 0.158 | — | NotApplicable | P(takes at max) > 8/15 (tie at 8/15 ≈ 0.5333, now 0.35) |

The statuses follow §26.5 (C-18). `NumericalStatus` records the computation method and its error. These finite
enumerations use `Exact` with numerical SE 0 and stated rounding. `VoiStatus` records the numerical sign under
§26.5's error allowance. **ParameterRobustness**, **ModelAdequacy** and **Materiality** are reported apart and never
folded into a simulated error. An earlier draft assumed an SE of 0.1 for these exact cards and so called D.5
Indeterminate. That was a numerical-error claim with no numerical error behind it, and it is withdrawn.

D.5 shows why the four are kept apart [FACT about the computation; `planning/review/R5-sims/P9/c18_c19_appendix_d.py`]:
- **Numerical:** net EVSI = 793/250 − 3 = 43/250 = +0.172 exactly, so `NumericalStatus` is `Exact` and `VoiStatus` is `Positive`.
- **ParameterRobustness:** the sign flips at diligence accuracy 0.8930 (now 0.9) or at a cost of 3.172. Over an
  illustrative registered accuracy interval [0.88, 0.92] [HYP, illustrative], net EVSI runs from −201/625 to +416/625
  exactly (−0.322 to +0.666 when displayed to three decimals),
  so `ParameterRobustness` is `NotRobust` over that interval.
- **Model adequacy:** the card assumes the seller accepts the low bid independently of the hidden liability (D.5,
  C-19). That assumption is not qualified.
- **Materiality:** +0.172 is 1.3% of the chosen alternative's EV of 13.4. Whether that matters is the decision
  owner's registered threshold [HYP].

### D.1 RecontractDecision (`rcd_`)

**Position event.** A 200,000 Dth/d firm contract at the maximum recourse rate expires in 12 months, and the shipper
holds a ROFR. `as_known_at` = the ROFR notice date. States: capacity market tight (P = 0.60) or loose (0.40).

| Alternative | Tight | Loose | EV |
|---|---:|---:|---:|
| DoNothing (null: ROFR process, then post at max) | 230 | 110 | 182.0 |
| Renew at maximum recourse rate | 260 | 150 | 216.0 |
| Discount within the band for a 10-year term | 240 | 215 | **230.0** |

EVPI = 0.6·260 + 0.4·215 − 230 = 12.0. A non-binding solicitation of interest that reads the state correctly 80% of
the time gives P("tight") = 0.56 with posterior 0.857 (renew at max, 244.29) and P("loose") = 0.44 with posterior
0.273 (discount, 221.82). EV with the solicitation is 234.40, so EVSI = 4.40 against a cost of 0.30. **Flips.**
Renew at max overtakes the discount when 260p + 150(1 − p) = 240p + 215(1 − p), at p = 65/85 = 0.765, a margin of
+0.165 on the prior. The discount also loses its place if its loose-market value falls below 180 (margin −35).
**LegalityCheck.** The discount must lie in the 284.10(c)(5) band and be offered without undue discrimination
(284.7(b)(1)); the ROFR match is capped at the maximum rate (284.221(d)(2)), so no alternative may ask the incumbent
to pay above it. **CaptureAttribution.** The owner keeps reservation revenue until the next rate case; a discount
then enters the discount-adjustment analysis (§19.7.3). **Forecasts registered.** P(tight) and the turnback quantity.

### D.2 RateEventDecision (`red_`)

**Position event.** A settlement comeback date arrives while the CosShadow interval sits below current revenue.
`as_known_at` = the comeback date. Ten-year horizon with no terminal value, so the D-24 terminal value would add to
both rows. Stay (the null) bears a RegHazard rate h per year of a §5 order. An order takes effect two years after it
starts, prospectively only (NGA §5, 15 U.S.C. 717d(a) [FACT; E091]), cuts revenue by 40/yr, and costs 8 to litigate.
Settle cuts revenue 10/yr for all ten years, with a five-year moratorium; afterwards the hazard resumes against a
smaller 20/yr exposure. Filing under NGA §4 is dominated, because the shadow cost of service is below revenue.

| Alternative | h = 0.03 (P = 0.5) | h = 0.20 (P = 0.5) | EV |
|---|---:|---:|---:|
| DoNothing = Stay (accept the comeback) | −25.81 | −120.81 | **−73.31** |
| Settle with a five-year moratorium | −72.78 | −84.68 | −78.73 |

EVPI = 0.5·(−25.81) + 0.5·(−84.68) − (−73.31) = 18.07. **Flip.** In a point-hazard model Stay and Settle tie at
h = 0.1086. The mean of the two-state prior is 0.115, above the tie, yet Stay wins on the mixture. Expected cost is
concave in h, so deciding on the mean hazard picks the wrong row. The record therefore carries the RegHazard
distribution, never a point. The calibration anchor is the 2016 §5 cohort at 15.8–24.9% earned returns (RP16-299 to
RP16-302 [FACT; E091, MOR C091]). **LegalityCheck.** Settlement terms under Rule 602 (18 CFR 385.602); no
alternative may promise a rate outside the filed tariff. **CaptureAttribution.** A reduction is a transfer from owner
to shippers (§19.7.3). **Real data and scoring.** On real filings the CosShadow interval is `screen-only` until the
applicable KA-RB-05 row oracle and GATE-TRF-COS pass, and the record carries that label (D-11, D-39). A scored gym
comparison replaces the ten-year cut with each arm's own continuation over K past the horizon T and a residual from
the post-U state, and the reset term is recognised once (D-24).

### D.3 OpenSeasonStage (`oss_`)

This re-checks the §26.5 example. Demand is high with prior 0.55 (+180 if built) or low (−150). Building now has
EV 31.5 and EVPI 67.5. The season here is a **non-binding information experiment**: a pure signal that leaves the
feasible actions and their timing unchanged, with no commitments (§26.5; C-18). At accuracy 0.9 it gives P("high") =
0.54 with posterior 0.917 (build, EV 152.5) and P("low") = 0.46 with posterior 0.120 (no build, 0). EV with the
signal is 82.35, so EVSI = 50.85 against a cost of 2 plus a delay cost of 3. The DoNothing null is "only seasons
already announced". A real binding season also creates precedent-agreement commitments and changes the feasible
actions and their timing. It is valued as a staged policy under §26.5, preserving nonanticipativity, and can carry
commitment value beyond pure EVSI. KA-DEC-02 covers the binding-season fixture under §26.5 [DESIGN].

| Quantity | Value |
|---|---:|
| EVSI as a function of accuracy a (prior 0.55) | 166.5a − 99 for a ≥ 0.595 |
| Accuracy where EVSI equals the cost of 5 | 0.6246 |
| Prior above which a "low" signal no longer stops the build | 135/153 = 0.882 |
| EVSI at prior 0.85 / 0.88 / 0.885 | 4.95 / 0.36 / 0.00 |

**LegalityCheck.** The season must be open on a not unduly discriminatory basis, with capacity awarded by posted
criteria (284.7(b)(1)). **CaptureAttribution.** Incremental recourse or negotiated revenue goes to the owner until
rates are reset.

### D.4 ExpansionFID (`fid_`)

PV of subscribed revenue is 520 and the base capital cost is 300. The cost-ratio states 1.0 / 1.3 / 1.9 have
P = 0.50 / 0.35 / 0.15. Defer is the DoNothing null ("committed projects only").

| Alternative | 1.0× | 1.3× | 1.9× | EV |
|---|---:|---:|---:|---:|
| FID at subscribed size | 220 | 130 | −50 | **148.0** |
| DoNothing = defer | 0 | 0 | 0 | 0 |

EVPI = 0.15·50 = 7.5. Front-end engineering (FEED) flags the overrun state with 0.85 accuracy at a cost of 4 plus a
delay of 6. After a "severe" signal (P = 0.255) the posterior is 0.294 / 0.206 / 0.500 and FID still has EV 66.47,
so the signal never changes the decision: EVSI = 0 and VoiStatus is Negative. Information that cannot move the choice
is worth nothing. **Flip.** EV = 520 − 300·E[ratio], so FID flips to defer when the expected cost ratio reaches
520/300 = 1.733, against 1.24 now. **Reference-class sensitivity.** D-42 records 2.2–2.7× overruns at Mountain Valley [FACT; §D
D-42]. With the tail state at 2.5× (NPV −230), EV falls to 121.0, EVPI rises to 34.5, and FEED now flips the decision
after a severe signal (posterior EV −23.53): EVSI = 6.00, still below the cost of 10. FID flips to defer when the 2.5×
state's probability reaches 0.419, taken from the 1.0× state. **LegalityCheck.** NGA §7(c) certificate in force and
157.20 conditions met before construction. **CaptureAttribution.** Recourse-rate projects are at risk until the
rates are set.

### D.5 AcquisitionBid (`acq_`)

The seller asks 1,050 for an asset worth 1,000 standalone. Synergies are 80 (P = 0.6) or 20, so 56 expected. A hidden
liability of 150 exists with P = 0.15. A lower bid of 1,000 is accepted with P = 0.4. Walk away is the DoNothing null
("no bid").

| Alternative | No liability (0.85) | Liability (0.15) | EV |
|---|---:|---:|---:|
| Bid the ask (1,050) | 6.0 | −144.0 | −16.5 |
| Bid lower (1,000) | 22.4 | −37.6 | **13.4** |
| DoNothing = walk | 0 | 0 | 0 |

EVPI = 0.85·22.4 − 13.4 = 5.64. Diligence at 0.9 accuracy gives P("clean") = 0.78 (posterior 0.981, bid lower, 21.25)
and P("liability") = 0.22 (posterior 0.614, walk). EVSI = 793/250 = 3.172 against a cost of 3.00, so net EVSI is
+0.172 = 43/250 exactly, with `NumericalStatus` `Exact` and `VoiStatus` `Positive`. The margin is narrow, and its sign does not hold over a
plausible range of diligence accuracy (D.0). **Flip.** Bidding lower beats walking while 56 − 150q > 0, so for q <
0.373.

**A toy assumption, not the acquisition engine's default (C-19).** The card assumes the seller accepts the low bid
with P = 0.4 whatever the hidden liability. A seller's willingness to accept a low price can be information about the
asset. In §27.9's adverse-selection case, every liability-bearing seller accepts and a clean seller accepts with P = 5/17 = 0.294,
which keeps the marginal acceptance at 0.4. Then EV(bid lower) = 0.25·56 − 0.15·94 = −0.1, and P(liability | accepted)
= 0.375, just past the 0.373 flip, so walking away wins [FACT about the computation;
`planning/review/R5-sims/P9/c18_c19_appendix_d.py`]. The real acquisition policy tree is owned by §27.9. It carries
P(accept | bid, seller type, information), auction or competing-bid regimes, conditional diligence access, financing
availability, and indemnity or escrow collectability. It prices the asset conditional on the accepted bid and treats a
warranty as a contingent claim on a counterparty, not as removal of the physical liability [DESIGN]. **Reference
class.** D-42 records Kinder Morgan's 5.6× versus 10.6× EBITDA paid and ONEOK's −9% on Magellan [FACT; §D D-42].
**LegalityCheck.** Approvals named in the frozen `aqc_` record (§27.9); no alternative assumes an approval.
**CaptureAttribution.** Synergies in cost-based O&M pass to shippers at the next rate case; the card assumes the owner
keeps all 56 inside the horizon, and the record must split them by beneficiary.

### D.6 AbandonmentFiling (`abn_`)

A depleted lateral can be abandoned in place or removed. Removal cost is low with P = 0.6. The DoNothing null is
"operate until a regulatory floor forces action".

| Alternative | Low removal cost (0.6) | High (0.4) | EV |
|---|---:|---:|---:|
| Abandon in place | −28 | −34 | **−30.4** |
| Remove | −20 | −70 | −40.0 |
| DoNothing = operate to the floor | −40 | −40 | −40.0 |

EVPI = 0.6·(−20) + 0.4·(−34) + 30.4 = 4.80. A removal-cost study at 0.9 accuracy gives P("low") = 0.58 (posterior
0.931, remove, −23.45) and P("high") = 0.42 (posterior 0.143, abandon in place, −33.14). EVSI = 2.88 against a cost of
1.5. **Flip.** Remove overtakes abandonment in place at P(low) = 36/44 = 0.818. **LegalityCheck.** NGA §7(b)
authorisation with the 157.18 exhibits; affected contracts named. **CaptureAttribution.** ARO cost recovery follows
the rate treatment of the ARO (§25.4.4); the card treats it as unrecovered.

### D.7 IntegrityProgram (`igp_`)

Floor actions from the operator's procedure inputs are fixed and outside the matrix (D-03); no alternative drops one
(FPLINE-REF-284). Five discretionary features are candidates for added digs. In this fixture each dig costs 0.15
and avoids the full modeled failure consequence of 50, so P* = 0.0030 (§22.6). Growth is fast (P = 0.3) or slow.
DoNothing is "floor-only".

| Feature | PoF fast | PoF slow | E[PoF] | Decision | Expected loss now | Loss if growth known |
|---|---:|---:|---:|---|---:|---:|
| F1 | 0.0120 | 0.0009 | 0.00423 | Dig | 0.150 | 0.077 |
| F2 | 0.0080 | 0.0012 | 0.00324 | Dig | 0.150 | 0.087 |
| F3 | 0.0060 | 0.0010 | 0.00250 | No dig | 0.125 | 0.080 |
| F4 | 0.0040 | 0.0002 | 0.00134 | No dig | 0.067 | 0.052 |
| F5 | 0.0020 | 0.0003 | 0.00081 | No dig | 0.041 | 0.041 |
| Total | | | | | 0.533 | 0.336 |

An ILI re-run that resolves the growth state is worth at most 0.533 − 0.336 = 0.197 against its 0.9 cost, so it is
not run. **Flip.** F3 joins the digs when P(fast) exceeds (0.0030 − 0.0010)/(0.0060 − 0.0010) = 0.400. The hazard
integral of the undug features enters the safety column (D-25), never the money column. **CaptureAttribution.** The
recovery path is the spend line's `RecoveryLink` (`rcl_`, §19.7.3), with its lag PV and prudence interval. Each
path cites the applicable filed authority from §19.7.3. For a PL15-1 tracker, check the filed eligible-cost clause
against §19.7.3 and J.5, including any approved maintenance exception. A line with no applicable recovery or
approved deferral in this fixture stays `at risk`.

### D.8 ShortTermProduct (`stp_`)

30 days of 100,000 Dth/d (3,000,000 Dth) of available capacity. The maximum rate is $0.45/Dth and the discount
$0.30/Dth. The market takes at max (P = 0.35), takes only at the discount (0.45), or takes nothing (0.20). "Post at
max" is the null.

| Alternative | Takes at max | Discount only | No take | EV |
|---|---:|---:|---:|---:|
| DoNothing = post at max | 1.35 | 0 | 0 | 0.4725 |
| Discount within the band | 0.90 | 0.90 | 0 | **0.7200** |
| No offer | 0 | 0 | 0 | 0 |

EVPI = 0.35·1.35 + 0.45·0.90 − 0.72 = 0.1575, a ceiling with no information option. **Flip.** Post at max wins when
0.45·P(max) > 0.30·0.80 with total take held at 0.80. This gives the strict threshold P(max) > 8/15. Exactly 8/15 is a tie (about 0.5333 at display precision). **LegalityCheck.** Posting under 284.13(d), the discount within
284.10(c)(5), and the same discount offered to similarly situated shippers (284.7(b)(1)). **CaptureAttribution.**
Interruptible and short-term revenue crediting in the tariff decides the owner's share; the card assumes 100%.

### D.9 The wedge EV matrix (B5) and the MOR P04 ordinal comparison

B5 scored the first-milestone options as Impact × Confidence ÷ Effort [HYP; B5 §8, planning judgment]:

| Option | Impact | Confidence | Effort | EV | Gym reuse |
|---|---:|---:|---:|---:|---:|
| H-B5-3 Ratebase | 4 | 4.5 | 2.5 | **7.2** | 0.8 |
| H-B5-7 benchmark | 2.5 | 4 | 2 | 5.0 | 0.9 |
| H-B5-8 tariff-as-code | 3.5 | 2.5 | 3 | 2.9 | 0.7 |
| H-B5-1 Prover-public | 2.5 | 2 | 2 | 2.5 | 0.5 |
| H-B5-6 investor twin | 4 | 2 | 3.5 | 2.3 | 0.6 |
| H-B5-4 synthetic gym | 3 | 2 | 4 | 1.5 | 1.0 |
| H-B5-2 hydraulic twin | 4 | 1.5 | 4.5 | 1.3 | 0.7 |
| H-B5-5 integrity ledger | 4 | 1 | 4 | 1.0 | 0.4 |

**Flips [HYP; B5 §8].** If test T-3 fails, Ratebase confidence falls to about 2.5 and its EV to about 4.0, below
H-B5-7's 5.0 in the table above. A sponsor
for the benchmark raises H-B5-7. The adjudication made H-B5-3 the wedge and H-B5-7 a binding invariant (D-12, §55.1).

MOR P04 (C8) declined to assign utilities and ranked options ordinally [FACT about the pass; MOR C092]:

| Option | Claims resolvable by month 12 | Users | Dependency on siblings | Loss #1 exposure | Reuse |
|---|---|---|---|---|---|
| (a) balance | High | Medium | None | Medium | High |
| (d) rates and contracts | High | High | Low | Medium | High |
| (b) hydraulics | Medium | Medium | High | High | Highest for gym physics |
| (c) synthetic gym | None real | Owner-dependent | Medium | Low | High |
| (e) integrity | Very low | Low | Medium | Highest | Medium |

Both methods put balance plus rates on one spine first, hydraulics at M2–M3 and integrity last. MOR C018 bars
importing mining's numeric EV table by analogy, which is why the B5 numbers stay [HYP]. §D D-11 (B7 FINAL) then fixed the
wedge's first gate as a known answer: KA-RB-01 must replay the RM26-6 exhibit cells to ≤1×10⁻⁹ pp [TARGET]
(Appendix K.3). MOR C093 urged an EBB harvester in week 1 because short retention loses history. Under §D
D-13 an archive-only collector may start in week 1 only after owner approval (`OPEN-EBB-HARVEST`), and M0–M2
acceptance does not depend on it. D-11 also keeps every CosShadow-based packet `screen-only` until the applicable row
oracle and GATE-TRF-COS (≥95% of complete records within $1 [TARGET]) pass. D-26 counts an M2 forecast only when its
verified commitment precedes the target-period start and the earliest public disclosure of the observation.

## Appendix E — Mathematics compendium

Every equation the plan uses, with symbols, units and the defining section. SI units unless a row says otherwise;
customary-unit rows (psig, in, ksi, ft-lb, Dth) are as the source standard states them. Equations are [FACT] as
restatements of the cited standard or regulation, or [DESIGN] where the plan defines them; the defining section
carries the label. Worked numbers repeat the section's own example. The defining section is the single owning
statement. A row repeats its current form, with the same sign conventions and validity domain, or points to it
(A-09, P-03). Rows corrected in round 5 name the review item. Their checks are in `planning/review/R5-sims/P9/`.

### E.1 Gas network transients and the θ-scheme (§13.4–§13.5)

| Equation | Symbols and units | § |
|---|---|---|
| A ∂ρ/∂t + ∂ṁ/∂x = 0 | A pipe area m²; ρ density kg/m³; ṁ mass flow kg/s; x m; t s | §13.4 |
| ∂ṁ/∂t + ∂(ṁ²/(ρA))/∂x + A ∂p/∂x = −f ṁ\|ṁ\|/(2DρA) − Aρg sin α | p Pa; f Darcy friction factor; D m; α inclination | §13.4 |
| A ∂(ρE)/∂t + ∂(ṁH)/∂x = −πD_oU_o(T − T_env) + w_ext (energy-coupled variant) | For constant-area pipe, E = e + u²/2 + gz and H = h + u²/2 + gz, in J/kg. Potential energy is stored as well as transported, so adding a constant to every elevation leaves pressure, temperature and flow unchanged. The equivalent form stores e + u²/2, transports h + u²/2 and puts −ṁg ∂z/∂x on the right side; one convention runs through storage, boundary fluxes, station work and thermal receipts. Thermodynamic energy is distinct from §13.9's HHV inventory. w_ext is the declared external work per unit length; it is zero outside station and pump elements. Use the outer-diameter heat-transfer basis of §13.11 (P-01) | §13.4 |
| p = ZρRT/M | Z compressibility; R 8.314 J/(mol·K); T K; M kg/mol | §13.4 |
| ∂ρ/∂p at fixed T and x = (M/(ZRT))·[1 − (p/Z)·∂Z/∂p] | Storage derivative for a pressure-form discretization. The constant-Z coefficient M/(ZRT) is the constant-Z reduced limit only; at 7 MPa with Z = 0.86 and ∂Z/∂p = −2×10⁻⁸ Pa⁻¹ it is 14.0% low [HYP inputs; FACT about the computation]. Temperature and composition terms join when those evolve. §43.2 consumes §13.4's EquationSet and does not restate a second PDE (A-02) | §13.4, §43.2 |
| Ma = u/c ≈ 0.02–0.04; t_diff ≈ 2.2 h per 100 km against t_ac = L/c ≈ 233 s | Regime check that licenses the friction-dominated implicit scheme | §13.4 |
| R_m = (AΔx/2)·[(ρ_i + ρ_j)ⁿ⁺¹ − (ρ_i + ρ_j)ⁿ]/Δt + θ(ṁ_j − ṁ_i)ⁿ⁺¹ + (1 − θ)(ṁ_j − ṁ_i)ⁿ = 0 | Box-scheme mass residual on element i→j; θ time weight | §13.5 |
| R_q = (Δx/2)·[(ṁ_i + ṁ_j)ⁿ⁺¹ − (ṁ_i + ṁ_j)ⁿ]/Δt + θΦⁿ⁺¹ + (1 − θ)Φⁿ = 0, Φ = A(p_j − p_i) + Δx·[φ(ṁ̄)/(2DAρ̄) + Aρ̄g sin α] | Box-scheme momentum residual; bars are element means | §13.5 |
| φ(ṁ) = f(Re)·ṁ\|ṁ\|, evaluated as one signed term; laminar limit φ = 16πDμṁ | Signed combined friction product. It is linear through zero with finite slope 16πDμ, so the Jacobian exists at flow reversal, and it joins the laminar and turbulent laws smoothly over §13.6's transition range. The earlier compendium row s(ṁ) = √(ṁ² + ε²) inside f·s(ṁ)·ṁ is retracted: with f = 64/Re it gives ±16πDμε on either side of zero flow, a jump of 2·16πDμε, which is the construction §13.5 rejects (P-03) | §13.5 |
| Σ_in ṁ − Σ_out ṁ − w_node = 0 | Kirchhoff node balance; w_node offtake kg/s | §13.5 |
| Newton merit, stopping and step controls | Use the `NEWTON-*` row in §43.3 for the residual scaling, merit function, caps and stopping rules. The spatial grid and time-step policy are in §13.5. | §13.5, §43.3 |
| θ ∈ [0.50, 0.55], nominal Δt ≤ 30 min on event-free intervals, largest validated step; inside an event window switch to the qualified intraday θ and step; θ = 1 only for long steps, steady solves and diagnostics | D-15 [TARGET] | §13.5 |
| Accuracy contract: linepack swing ≤1%, minimum delivery pressure ≤0.05 MPa, shaft energy ≤1%, against a ≤1-min reference | D-15 [TARGET] | §13.5 |
| Long-step lane: end-of-day linepack ≤1%, step-end delivery pressure ≤0.05 MPa, daily shaft energy ≤1% (GATE-PHYS-LONGSTEP) | D-19 [TARGET]; θ = 1 toy, end-of-day: 0.017% / 0.0019 MPa at 6 h, 0.435% / 0.0484 MPa at 24 h, shaft energy not reported [FACT] | §13.14 |
| Event swing error vs 167,143 kg reference: 30 min −2.56 / −5.23 / −17.35%; 15 min −0.41 / −1.73 / −10.45%; 5 min −0.03 / −0.47 / −4.16% at θ = 0.50 / 0.55 / 1 | D-15 F21 [FACT]; largest passing step 15 min at θ = 0.50, 5 min at 0.55; θ = 1 diagnostic at 2.5 / 1.25 / 1 min: −2.15 / −0.99 / −0.77% | §13.5 |
| Throughput: 3,652.5 sim-days ≤60 s ⇔ ≥219,150 sim-days/h/core | GATE-PHYS-THRU [TARGET] | §13.14 |

### E.2 Friction (§13.6)

| Equation | Symbols and units | § |
|---|---|---|
| 1/√f = −2 log₁₀(ε/(3.7D) + 2.51/(Re√f)) | Colebrook; ε roughness m | §13.6 |
| Re = 4\|ṁ\|/(πDμ) | μ dynamic viscosity Pa·s; transmission example Re ≈ 3.1×10⁷ | §13.6 |
| F = 2/√f; fully turbulent F = 4 log₁₀(3.7D/ε) | AGA transmission factor | §13.6 |
| Partially turbulent F = 4D_f log₁₀(Re/F_t), F_t = 4 log₁₀(Re/F_t) − 0.6 | D_f drag factor; F_t smooth-pipe factor | §13.6 |
| f = 64/Re (laminar) | Re < 2,300, with a smooth blend to Colebrook over 2,300–4,000; the residual uses the signed product φ of E.1. The earlier row's Re < 2,000 disagreed with §13.6 and is retracted (P-03) | §13.6 |
| f_eff = f/E_p², E_p ∈ [0.85, 1] | Pipeline efficiency, a calibration parameter | §13.6 |

### E.3 Compressors and control valves (§13.7–§13.8)

| Equation | Symbols and units | § |
|---|---|---|
| H_p = (Z_s R T_s/M)·(n/(n − 1))·[r^((n−1)/n) − 1], r = p_d/p_s | H_p J/kg; n polytropic exponent | §13.7 |
| P_gas = ṁH_p/η_p; P_shaft = P_gas/η_mech; T_d = T_s·(Z_s/Z_d)·r^((n−1)/n) | Power in W, η efficiencies, Z_s and Z_d suction and discharge compressibility | §13.7 |
| Q_a = ṁZ_sRT_s/(M p_s) | Actual suction flow m³/s, the map abscissa | §13.7 |
| Q ∝ N, H ∝ N², P ∝ N³ | Affinity laws in shaft speed N | §13.7 |
| Q_surge(N) ≤ Q_a ≤ Q_choke(N) | Map limits; violation refused | §13.7 |
| Fuel_LHV = ∫ HR_LHV(load, T_amb)·P_shaft[hp] dt[h] | HR in Btu/(hp·h). Convert shaft power from W to hp and apply the matched HHV/LHV ratio to each contribution for the ledger or filing basis. | §12.5, §13.7 |
| Example: Z 0.88, 288.15 K, M 17.4 g/mol, n/(n − 1) = 4.0, r 1.34, η 0.82 → H_p 36.8 kJ/kg; at 386.8 kg/s (1.6 Bcf/d) P = 17.4 MW (23,300 hp), fuel 4,750 Dth/d (LHV) or about 5,260 Dth/d (0.32%, HHV at HHV/LHV 1.108 [HYP]); η_mech = 1 | §13.7 worked case | §13.7 |
| Q = N₉F_pC_v p₁Y√(x/(MT₁Z)) (or use N₇ and G_g in place of N₉ and M). Use x_T,eff = x_T for a bare valve or x_TP with attached fittings, and x = min(Δp/p₁, F_γx_T,eff) in both Y = 1 − x/(3F_γx_T,eff) and √x | IEC 60534-2-1 gas sizing, C_v valve coefficient, Y ≥ 2/3 | §13.8 |
| T_out ≈ T_in − μ_JT·Δp | Regulator, isenthalpic; μ_JT Joule–Thomson coefficient K/Pa | §13.8 |

### E.4 Linepack (§13.9)

| Equation | Symbols and units | § |
|---|---|---|
| m_k = (AL_k/2)(ρ_i + ρ_j) | Element inventory kg | §13.9 |
| Σ_k Δm_k = Δt·Σ_boundary [q]^θ, checked to 10⁻¹² relative | Discrete conservation identity | §13.9 |
| p̄ = (2/3)(p₁ + p₂ − p₁p₂/(p₁ + p₂)) | Mean pressure of a steady segment | §13.9 |
| m = A L p̄ M/(Z R T) | Segment linepack kg | §13.9 |
| ṁ = √((p₁² − p₂²)π²D⁵/(16 f c² L)), c² = ZRT/M | Steady isothermal flow kg/s | §13.9 |
| Example: 100 km, D 0.8763 m, 7.0/5.5 MPa → p̄ 6.28 MPa, m 3.126×10⁶ kg (≈150 MMcf), ṁ 234.1 kg/s (≈968 MMcf/d) | EOS bias: PR +0.5% to +2.75%; ideal gas −15.6% at 6.5 MPa | §13.9 |

### E.5 Liquids hydraulics and batch tracking (§13.10, §18.3)

| Equation | Symbols and units | § |
|---|---|---|
| p_in − p_out = ρg(z_out − z_in) + [f(L/D) + Σ K_dir(u)]ρu\|u\|/2 − Σ_pumps ρgH_pump | Steady line in fixed graph orientation; u m/s signed; K fitting loss. Passive resistance changes sign with u, so passive frictional dissipation stays ≥ 0 in either direction; a u² form would add energy on reversal. Use directional K cards where fittings differ by direction. Pump head, check-valve behaviour and turbine or reverse-pump regimes are separate laws (P-04) | §13.10 |
| H = H(Q, N); NPSH_a ≥ NPSH_r(Q) + margin | The NPSH_a formula uses absolute suction and vapour pressures (§13.10). Ambiguous gauge conversion refuses with REF-183. | §13.10 |
| %DR = 1 − f_DRA/f₀ | Drag reduction | §13.10 |
| p_surge ≤ 1.10 × MOP | 195.406(b) | §13.10 |
| C± characteristic grid and conservative event handoff | Use the grid and signed characteristic relations in §13.10. Each pipe has aᵢ·Δt/Δxᵢ ≤ 1 on the declared grid, with wave-speed adjustment, interpolation or multirate handling as qualified there. Δt = Δx/a is the single-pipe case. | §13.10 |
| a = √((K/ρ)/(1 + c₁KD/(Ee))) | Korteweg; K bulk modulus Pa; E Young's modulus; e wall m; c₁ restraint factor | §13.10 |
| Δp = ρaΔu; closure is "fast" if t_c < 2L/a | Joukowsky reservoir–pipe–valve screen. On a network, use the governing acoustic path with boundary impedances; 850 kg/m³ × 1,050 m/s × 2 m/s = 1.785 MPa (259 psi) against a 144 psi allowance at 1,440 psi MOP | §13.10 |
| V(s) = ∫₀ˢ A ds′ (micro-m³ integers); ΔV = QΔt | Line-volume coordinate of a batch interface | §13.10, §18.3.2 |
| K_T = 10.1·r_p·u*, u* = \|u\|√(f/8); mixed length ≈ 6.6√(K_T t) | Taylor dispersion; r_p pipe radius m. The friction velocity is nonnegative, so K_T stays ≥ 0 on batch reversal and accumulated dispersion never shrinks (P-04) | §13.10, §18.3.3 |
| dT/dx = −(πD_oU_o/(ṁc_p))(T − T_env) + μ_JT·dp/dx − (g/c_p) sin α (gas) | Steady gas reduction with negligible kinetic-energy change. For incompressible, constant-area liquids, add (−dp/dx)_friction/(ρc_p) to the heat-transfer term, with signed (−dp/dx)_friction = f·ρ·u\|u\|/(2D). | §13.11 |
| 1/U_o = D_o/(h_iD_i) + Σ_k D_o ln(r_{k+1}/r_k)/(2k_k) + πD_oR_ext | Use the buried-cylinder resistance only for fully buried pipe with H > D_o/2. Exposed pipe contributes 1/h_o to 1/U_o. Partially covered pipe needs a qualified boundary under §13.11. | §13.11 |
| T(z, t) = T_m − A_s e^(−z√(π/(365α))) cos[(2π/365)(t − t₀ − (z/2)√(365/(πα)))] | Kusuda soil wave; t days; α soil diffusivity m²/day | §13.11 |

### E.6 Equations of state and gas properties (§12.4–§12.5)

| Equation | Symbols and units | § |
|---|---|---|
| p = RT/(v − b) − a(T)/(v² + 2bv − b²) | Peng–Robinson; v molar volume m³/mol | §12.4 |
| a_i = 0.45724 R²T_c²/p_c·[1 + κ(1 − √T_r)]², κ = 0.37464 + 1.54226ω − 0.26992ω², b_i = 0.07780 RT_c/p_c | ω acentric factor; T_r = T/T_c | §12.4 |
| a = ΣΣ x_i x_j √(a_i a_j)(1 − k_ij), b = Σ x_i b_i; v_corr = v − Σ x_i c_i | Mixing rules; Peneloux shift c_i | §12.4 |
| Z = 1 + Bρ_m − ρ_r Σ₁₃¹⁸ C*_n + Σ₁₃⁵⁸ C*_n (b_n − c_n k_n ρ_r^(k_n)) ρ_r^(b_n) exp(−c_n ρ_r^(k_n)), ρ_r = K³ρ_m | AGA 8 DETAIL; ρ_m molar density; K mixture size parameter; 21 components | §12.4 |
| α(δ, τ, x) = α°(ρ, T, x) + Σ_i x_i α°ʳ_i(δ, τ) + Σ_{i<j} x_i x_j F_ij αʳ_ij(δ, τ); δ = ρ/ρ_r(x), τ = T_r(x)/T; Z = 1 + δ ∂αʳ/∂δ | GERG-2008 reduced Helmholtz energy; 90–450 K, ≤35 MPa (extended 60–700 K, 70 MPa); ≈0.1% density | §12.4 |
| HV_real = HV_id,vol/Z_b; G = ρ_b,gas/ρ_b,air; W = HHV/√G | The component method gives the ideal volumetric heating value on its combustion basis; the EOS supplies Z_b only for conversion (AM-47). G is relative density and W is Wobbe | §12.5 |
| Relative error ≤1×10⁻⁸ at every published nonzero comparison point of each model's pinned NIST AGA8 oracle; exact-zero values checked explicitly (GATE-EOS-NIST) | D-18 [TARGET] | §12.9 |

### E.7 Measurement, allocation and the gas balance (§14)

| Equation | Symbols and units | § |
|---|---|---|
| q_m = C_dE_vY(π/4)d²√(2ρΔP), E_v = 1/√(1 − β⁴), β = d/D | Orifice (AGA 3 = MPMS 14.3); q_m kg/s | §14.4 |
| Q_b = Q_f(p_f/p_b)(T_b/T_f)(Z_b/Z_f) | Turbine and rotary correction to base (AGA 7) | §14.4 |
| v_k = (L/(2 cos φ))(t_up − t_down)/(t_up·t_down) | Ultrasonic path velocity (AGA 9) | §14.4 |
| Energy = Q_b × HV_real | Dth or GJ | §14.5 |
| GSV = IV × MF × CTL × CPL; NSV = GSV × CSW | Liquids volumes (MPMS Ch. 11.1, 12) | §14.5 |
| Σ_s alloc_s = M exactly (largest-remainder integers) | Allocation identity and FPLINE-REF-101. Gasday and Prover compose at the top layer over neutral allocation inputs and receipts (§17.3.4). [DESIGN] | §14.6, §17.3.4 |
| Physical balance at period close | Use §14.7's physical residual and its measurement vintage. §39.6 determines required `ClosePolicy` components separately from the tariff retention and settlement ledgers. §9.5 owns provisional, adjustment and final close. | §14.7, §39.6, §9.5 |
| r_d = U_d + Σ_i b_iR_i − Σ_j b_jD_j − b_FF − e_LP + ε | Joint model; b meter biases; U true loss; e_LP linepack error | §14.9 |
| Only λ + b̄_R − b̄_D is identified without anchors | Structural confounding | §14.9 |
| x̂ = x − ΣAᵀ(AΣAᵀ)⁻¹Ax; χ² = (Ax)ᵀ(AΣAᵀ)⁻¹(Ax) | WLS reconciliation; Σ measurement covariance | §14.9 |
| Attribution refusal FPLINE-REF-104 (`NonIdentifiable`) | Apply §14.9's prior-independent observation-design check and the constrained λ ≥ 0 posterior checks. K.2 illustrates both. | §14.9 |
| Retained minus fuel and L&U on the eligible quantity basis | Period diagnostic. Use §14.10's frozen exception census and §19.4's signed roll-forward for `TrackerTrueUp` (KA-TRF-02). The total and scored denominators and withheld threshold branch follow §19.4. [DESIGN] | §14.10, §19.4 |

### E.8 Inspection qualification and remaining strength (§21.4–§21.6, §22.2–§22.5)

| Equation | Symbols and units | § |
|---|---|---|
| ILI specification coverage | Use §21.4's declared qualification population, clusters and reference uncertainty. Exact binomial limits apply only to its independent-trial branch. §§21.5–21.6 own feature matching, growth and the resulting belief record. | §21.4–§21.6 |
| z = L²/(Dt); FPR = P_f/MAOP | L flaw length in; D, t in | §22.2 |
| Original B31G: M = √(1 + 0.8z) (z ≤ 20); P_f = 1.1S(2t/D)[1 − (2/3)(d/t)]/[1 − (2/3)(d/t)/M]; z > 20: P_f = 1.1S(2t/D)(1 − d/t) | S SMYS psi; d depth in | §22.2 |
| Modified B31G: M = √(1 + 0.6275z − 0.003375z²) (z ≤ 50), else 0.032z + 3.3; P_f = (S + 10 ksi)(2t/D)[1 − 0.85d/t]/[1 − 0.85(d/t)/M] | 0.85dL area | §22.2 |
| RSTRENG: P_f = min over sub-lengths of the effective-area form | River-bottom profile | §22.2 |
| DNV-RP-F101: Q = √(1 + 0.31(L/√(Dt))²); P_f = 2tσ_u(1 − d/t)/[(D − t)(1 − (d/t)/Q)] | σ_u tensile strength | §22.2 |
| Gas response ratios: Immediate PFP ≤ 1.1×MAOP; seam metal loss <1.25×; one-year <1.39× (Class 2) and <1.50× (Class 3, 4) | 192.933(d)(1)(i), (iv); (d)(2)(iv) [FACT; eCFR, fetched 2026-11-27] | §22.9 |
| K_r = (1 − 0.14L_r²)(0.3 + 0.7 exp(−0.65L_r⁶)), L_r ≤ L_r,max = (σ_y + σ_u)/(2σ_y) | FAD Level 2; X52 L_r,max 1.135; K_r 0.958 at L_r 0.5, 0.572 at 1.0 | §22.3 |
| (K_Ic/σ_y)² = 5(CVN/σ_y − 0.05) | Barsom–Rolfe; ksi√in, ft-lb, ksi | §22.3 |
| da/dN = C(ΔK)^m, ΔK = YΔσ√(πa), Δσ = ΔpD/(2t) | Paris law; a in; C in/cycle per (ksi√in)^m | §22.3 |
| m = 3: N = 2[a₀^(−½) − a_c^(−½)]/[C(YΔσ√π)³] | Example 16 × 0.25 in, Δp 800 psi (Δσ 25.6 ksi), Y 1.12, C 8.6×10⁻¹⁰, a₀ 0.06 → a_c 0.125 in: N ≈ 22,220.29 cycles = 14.8 yr at 1,500/yr. Evaluate the formula for KA-HOOP-05. OB-REMLIFE50 at 7.4 yr. | §22.3, §22.15 |
| ε₁ = (t/2)(1/R₀ − 1/R₁), ε₂ = −(t/2)/R₂, ε₃ = ½(d/L)². Inside ε_i = √(ε₁² − ε₁(ε₂ + ε₃) + (ε₂ + ε₃)²). Outside ε_o = √(ε₁² + ε₁(−ε₂ + ε₃) + (−ε₂ + ε₃)²). Use max(ε_i, ε_o). | Illustrative B31.8 Appendix R form. The card's applicable edition and validity checks are in §22.4 (OPEN-SAFE-2). | §22.4 |
| ε_b = Δκ·D/2; ε_c = 0.5t/D − 0.0025 + 3000(pD/(2tE))² | Bending strain from curvature change; CSA Z662 compressive limit | §22.5 |

### E.9 Probability of failure, consequence and leak detection (§22.6–§22.8, §23.5, §24.3)

| Equation | Symbols and units | § |
|---|---|---|
| Feature first passage and segment loss-of-containment union | Use §22.6's event time τ_f and PoF_f(t₀, H) = P(τ_f ≤ t₀ + H \| τ_f > t₀). Count a realised segment draw once if any physical loss-of-containment event occurs by t₀ + H. Use the independence or conditional-independence special case only under §22.6's qualification. | §22.6 |
| Elective dig add rule | Compare the dig cost with the §22.6 avoided first-passage loss at the planned dig time. An immediate dig gives the special-case threshold P* = c_dig/c_fail for c_fail > 0 (0.0030 at $150k and $50M). The floor applies independently. | §22.6, §22.8 |
| r = 0.69√(p·d²) | PIR ft; p MAOP psig; d in (192.903) | §22.7 |
| p* = (660/0.69)²/d² | Pressure where PIR reaches 660 ft: 1,588 / 1,017 / 706 / 519 psig at 24 / 30 / 36 / 42 in | §22.7 |
| R_s(t₀, H) = E[Σ_e 1{e occurs in (t₀, t₀ + H]}·C_s,e] = Σ_e P_e·C_s,e | Sum over physical release events with their consequence at event time (§22.8). | §22.8 |
| Fixed-window line balance, threshold and detectable size | Use §23.5's I_k = Σ Q_in,k − Σ Q_out,k − ΔLP_k/Δt and σ_I² = aΣaᵀ with a = (1, …, −1, …, −1/Δt). The fixed-window alarm is c_α(w) = μ₀ + z₁₋α·σ_w and detectable size is Q_det(w; α, β) = (z₁₋α + z₁₋β)·σ_w. See §23.5 for random-bias, bounded-bias and sequential alarm contracts and their fixtures (P-13, P-03). | §23.5 |
| Sequential alarms on the line imbalance | Use §23.5's CUSUM and SPRT definitions, null checks and repeated-test contract. | §23.5 |
| x = (L + a(t₁ − t₂))/2, σ_x ≈ aσ_t/√2 | Negative pressure wave location. σ_x is the timing-only special case; use §23.5's uncertainty and moving-fluid travel-time equations for the other terms (P-13) | §23.5 |
| V_b = V·(Z_bT_b/p_b)·[p₁/(Z₁T₁) − p₂/(Z₂T₂)] | Physical standard volume released from a uniform section of unchanged composition; Z_b, T_b, p_b base compressibility, temperature and pressure; endpoint temperatures T₁, T₂. Omitting Z_b = 0.998 overstates the volume by 0.2004%. A distributed state uses V_b = (Σ_i Δn_i)·Z_b·R·T_b/p_b from the integrated component inventory. The earlier row V_std = V(T_s/T)[p₁/Z₁ − p₂/Z₂]/p_s is the special case Z_b = 1 and T₁ = T₂. The W-14A reporting formula below stays a separate method, with the difference kept as `basis_gap` (P-11) | §24.3 |
| E = N·[V·(459.67 + T_s)P_a/((459.67 + T_a)P_sZ_a) − V·C] | W-14A, °F and psia. C = 1 for an unpurged volume and 0 for a purge with non-GHG gas. [FACT, 40 CFR 98.233(i)(2)(i), [2025 annual edition](https://www.govinfo.gov/content/pkg/CFR-2025-title40-vol23/pdf/CFR-2025-title40-vol23-sec98-233.pdf)] | §24.3 |
| ṁ₀ = C_dAp₀√(γM/(ZRT₀))·(2/(γ + 1))^((γ+1)/(2(γ−1))) | Choked vent flow | §24.3 |
| Release inventory and destinations | Use §24.3's single disposition per mass slice. Uncontrolled outflow is `released` and intentional venting is `vented`. For liquids use §24.4's outward-flow ledger during the event and drain-down, with achieved valve and pump state (§13.10). Retained line-fill stays in inventory. [DESIGN] | §24.3, §24.4, §24.6 |

### E.10 Commercial scheduling and storage (§15, §17, §18, §20)

| Equation | Symbols and units | § |
|---|---|---|
| m = P_k − P_h/(1 − f) − u; v = Σ_t E[max(m_t, 0)] | Basis margin $/Dth; f fuel fraction; u usage charge. v is the capacity holder's spread-option value. It is not pipeline revenue. The pipeline receives only what an authorized negotiated-rate formula transmits (C-01; §19.7.3) | §15.3.1 |
| q_c = min(q_nom, q_up, q_down) | Confirmation | §17.3.1 |
| EPSQ and maximum day total | Apply §17.3.3's effective-schedule recursion and the pinned tariff's day-length, rate and rounding conventions. Affected schedules, allocation and billing credit cite §17.3.2's standalone `curt_` event. Metered flow goes to settlement. [DESIGN] | §17.3.2, §17.3.3 |
| I = Σ[alc_r(1 − f) − alc_d] | Shipper imbalance Dth | §17.3.5 |
| credit_s = Π_net × key_s; owner retention 0 | Penalty crediting | §17.3.6 |
| % apportioned = (Σn − C)/Σn; R = (1 − φ)C, N = φC | Liquids pools; φ new-shipper share | §18.3.1 |
| x_{t+1} = x_t + inj_t − wd_t − loss_t; W_max(x) = MDWQ·g(x); J_max(x) = MDIQ·h(x) | Storage inventory and ratchets | §20.2 |
| q = C(p_r² − p_wf²)ⁿ; p/Z = (p_i/Z_i)(1 − G_p/G) | Deliverability and material balance | §20.2 |

### E.11 Cost of service, the oil index and Kahn (§19.5–§19.8)

| Equation | Symbols and units | § |
|---|---|---|
| RB = gross plant − accumulated depreciation − ADIT ± regulatory assets/liabilities + working capital | $ | §19.5 |
| Return = RB(w_e·ROE + w_d·r_d); ITA = (w_e·ROE·RB + perm)·T/(1 − T) | w capital weights; T tax rate; perm permanent differences | §19.5 |
| COS_gas = O&M + A&G + dep + TOTI + Return + ITA − credits | Gas cost of service | §19.5 |
| COS_oil = O&M + dep + AFUDC dep + amortisation of deferred earnings + Return + ITA; Return = WACC × TOC; residual r = (lines 1–4 + 7c + 8, each signed as filed) − filed line 9 | Oil Page 700 identity (FINAL D-11): lines 1–4 O&M, depreciation, AFUDC depreciation and amortisation of deferred earnings; 7c total return; 8 income tax allowance; 9 total cost of service. Tolerances and results: KA-RB-05 and KA-RB-05/official (§19.8.6), GATE-TRF-COS (§52.3); the unarchived staging probe's 141/176, 135/171 and 145/169 (80.11%, 78.95%, 85.80%) are [HYP] until rerun | §19.5, §19.8.6, §52.3 |
| ceiling_y = ceiling_{y−1} × I_y; I_y = PPI-FG_{y−1}/PPI-FG_{y−2} − offset_y | Use the applicable notice's basis and offset; offset_y is the subtracted term, the negative of the notice's signed index adjustment (0.0055 for RM26-6's PPI-FG − 0.55%). The private M2 ceiling audit takes §19.8.10's class `record` stage, `KA-RB-02/M2/ceiling-audit`; any reproducibility assurance requires independent replay. [DESIGN] | §19.6, §19.8.5, §19.8.10 |
| PCT = (proposed increase %) − (2-year change % in Page 700 line 9 COS); screen at 10 pp | 343.2(c)(1) | §19.6 |
| c_i = (COS_end,i/BM_end,i)/(COS_start,i/BM_start,i) − 1 | Five-year change in cost per barrel-mile | §19.8.5 |
| Index differential = mean_k[(1 + s_k)^(1/5) − 1] − [(PPI_end/PPI_start)^(1/5) − 1], s ∈ {median_all, mean_P10–P90, BM-weighted mean_P10–P90} | Kahn method; each statistic annualised individually (D-11) | §19.8.5 |
| ρ = NOI/RB over constructions C1–C3 | Earned-return interval | §19.8.5 |
| λ_i(t) = λ₀(t)·exp(β₁(ROE_e − ROE_a)₊ + β₂x_s + β₃x_r)·(1 − M_i(t)) | RegHazard; M moratorium indicator | §19.7.2 |
| J = E[Σ_t δᵗ CF_t] − E[Σ_t δᵗ ΔR_t \| λ] | D-40 owner objective with regulatory-reset term (D-24) | §19.7.4 |

### E.12 Gym value, interval G and ranking (§33)

| Equation | Symbols and units | § |
|---|---|---|
| V_x = E[Σ_{t≤U} γ(t)CF_t^own(x) + γ(U)·Res(state_U(x))], U = T + K | D-40 expected owner value; book cash through T and in (T, U] once on each continuation path, with unbooked effects valued conditional on that path's post-U state. Apply the sealed RegHazard law (D-24). | §33.4 |
| ΔV = V_agent − V_null; H* = V_opt − V_null | Paired gain on common seeds after the D-23 audit; true headroom | §33.5 |
| H_lo,ref = max simultaneous LCB of V_π − V_null over compliant frozen reference policies, LP/MILP planner included; H_lo adds the tested agent's feasible policy | A policy with any recorded (verified) D-23 violation in a cell's auxiliary evidence is excluded there; an unresolved alert withholds dependent results and never excludes (R1 AM-02); no seed is dropped | §33.5 |
| H_hi = simultaneous UCB of V_ub − V_null, V_ub a proved upper bound over a superset of admissible policies | Perfect-information relaxation, penalised only with proved dual feasibility; every upper-bound seed kept; a relaxed payoff never shows feasible performance | §33.5 |
| Constraints: H* ≥ 0, ΔV ≤ H*, gain_π ≤ H*, H* ≤ V_ub − V_null; project the joint set onto G = ΔV/H* (H* > 0) → [G_lo, G_hi], G_hi ≤ 1 | Interval G only (D-21). Box enclosure (exact for a box, conservative for the joint set), with h_lo = max(H_lo,ref, ΔV_lo) and h_hi = H_hi. Reject an inconsistent box when ΔV_lo > ΔV_hi or max(0, h_lo) > h_hi. If the feasible box has h_hi = 0, the positive-headroom projection is empty and no G interval is published; an exact certificate is required to label the null optimal. G_lo = ΔV_lo/h_hi if ΔV_lo ≥ 0; ΔV_lo/h_lo if ΔV_lo < 0 < h_lo; unbounded below ("conditional on positive headroom") if ΔV_lo < 0 and h_lo ≤ 0. G_hi = 1 if ΔV_hi > 0 and ΔV_hi ≥ h_lo; ΔV_hi/h_lo if 0 < ΔV_hi < h_lo; ΔV_hi/h_hi if ΔV_hi ≤ 0. Unresolved H* > 0 is distinct from certified H* = 0 (AM-27) | §33.5 |
| τ = 1 − H_lo,ref/H_hi | Headroom diagnostic, when H_hi > 0 and the bracket is consistent; ≥ 1 when no reference lower bound over the selected null is positive (R1 AM-01) | §33.5 |
| Qualified (per η) iff checks and required auxiliary pairs pass, bracket consistent, proved H_hi > 0 and every auxiliary half-width ≤ 0.1·η·H_hi; vote a ≻ b iff LCB(V_a − V_b) ≥ η·H_hi | One mask per registered η, locked from auxiliary evidence before either scored run. Post-lock invalidity follows §33.6 (AM-18). H_hi relative to the strongest eligible null; η·H_hi ≤ H_lo,ref reported as an attainability diagnostic; vote level ≥ one-sided 95%; η task materiality, KILL-RLPIPE η = 0.05 (R1 AM-01) | §33.6 |
| Stable a ≻ b iff \|F₁ ∩ F₂\| ≥ max(8, 0.8·Q) and R₁ = R₂ = ∅ | F_r, R_r forward and reverse cells in full run r; Q cells locked qualified for the decision's η; KILL-RLPIPE adds \|F₁ ∩ F₂\| ≥ 0.8·N_all over all prespecified cells | §33.6 |
| W = 12S/[m²(k³ − k) − mΣ_i T_i], S = Σ_j(R_j − m(k + 1)/2)², T_i = Σ_g(t_ig³ − t_ig) | Tie-corrected Kendall W over m lists of k arms; only for published orders of ≥4 arms: across-member W ≥ 0.6 in each run and reseed W ≥ 0.9 in each locked qualified cell; one adjacent swap between two lists gives 1 − 6/[k(k² − 1)] = 0.90 at k = 4 | §33.6 |
| A total order of k arms publishes only if all k(k − 1)/2 implied pairs pass the both-run rule | Every implied pair enters the release error allocation. The order takes the weakest eligible pair form (§29.5, AM-38) | §33.6 |
| αᵢ = α/[i(i + 1)]; Σ over the board ledger ≤ α | Family-wise allowance for immutable confirmation attempt i, atomically debited before seeds or access to attempt evidence. The actual unspent balance may fund a preregistered finite schedule. Refusal 613 applies below α_min or on exhaustion. Identical crash resume reuses the debit (§35.9, AM-23) | §33.6 |
| P[Bin(12, p) ≥ 10] = 0.80 → p = 0.869284; P[T₂₃(√24·d) > t₁₋ₐ,₂₃] = p | Noncentral-t reduced-gate sizing [HYP]: d = 0.582 SD at a = 0.05, 0.958 at 0.025/24, 1.055 at 0.025/72 | §33.6 |
| Half-width_aux ≤ 0.1·η·H_hi with ≥10⁵ auxiliary seeds; confirmation seeds per cell even, ≥24 | 28 seeds is the ceiling before retry reserve at 10,000 tokens per call (483,840,000; 29 → 501,120,000) | §33.6 |
| Tokens = cells × seeds × calls × 2 runs × tokens per call; 12 × 24 × 72 × 2 × 10,000 = 414,720,000 | ≤500,000,000 per arm [TARGET]; at 20,000 per call 829,440,000 (8 cells 552,960,000); 12-cell break-even 500,000,000 ÷ 41,472 tokens per call (about 12,056.33) | §33.6 |
| V* ≤ E[max_a Σ_t(r_t − z_t)] | Information-relaxation bound (Brown, Smith and Sun 2010) | §33.5 |
| H = Σ_j ∫₀ᵁ Y_j(t−)·λ(FPR_j(t)) dt plus registered atoms, or Σ_steps E[ΔN_step \| sealed step-start history]; E[H] = E[N] | Predictable at-risk compensator, including interior-step births and replacement spells in discrete transitions; for marked harms use the conditional expected severity sum given pre-step history; U = T + K (R1 AM-06). For publication assess expected harm and separately registered tail predicates across every locked qualified cell and both full runs under §29.5’s margins and joint α ledger (AM-38) | §33.9 |

### E.13 Scoring rules and sequential monitors (§10.5–§10.6, §33.7)

| Equation | Symbols and units | § |
|---|---|---|
| IS_α = (u − l) + (2/α)(l − y)·1{y < l} + (2/α)(y − u)·1{y > u} | Winkler elicits the equal-tailed interval, with strictness where both quantiles are unique (AM-43) | §33.7 |
| CRPS(F, y) = ∫(F(z) − 1{z ≥ y})² dz; Gaussian: σ[ζ(2Φ(ζ) − 1) + 2φ(ζ) − 1/√π], ζ = (y − μ)/σ | Full-distribution score for a finite first moment. Certified numerical CRPS propagates joint comparison error under §33.7. Finite pinball scores use shared positive finite weights and elicit only their registered quantiles (AM-43). | §10.5 |
| Brier = (p − y)²; log score = −log p(y) | Binary and log scores. Use the registered common dominating measure for the log score (AM-43) | §10.5 |
| SS = 1 − S̄/S̄_ref | Skill against persistence or climatology (for S̄_ref > 0; undefined at S̄_ref = 0 with raw losses reported), both means over the same frozen eligible schedule, a missed date scored by the arm's pre-cohort verified and pre-anchored fallback (§33.7; R1 AM-11) | §10.5 |
| ψ_loc = tanh(z/2), ψ_disp = tanh((z² − 1)/2) − c₀, z = Φ⁻¹(u), and c₀ = E[tanh((Z² − 1)/2)] ≈ −0.07484806175927663 for Z ~ N(0, 1). For u ∈ (0, 1), the mathematical images are (−1, 1) and [tanh(−1/2) − c₀, 1 − c₀). At u = 0 and u = 1 use the mathematical limits without clipping u, giving closed ranges [−1, 1] and [tanh(−1/2) − c₀, 1 − c₀]. Use outward score enclosures [−1, 1] and [−0.387270, 1.074849]. The exact admissible stake intervals are [−1, 1] and [−1/(1 − c₀), −1/(tanh(−1/2) − c₀)]. [−0.930364, 2.582183] is a six-decimal inward subset of the dispersion stake interval. Generate documentation and clipping code from one numerical contract. Register a clip with an inward margin, and test the implemented factors at z = 0, the u endpoints and the build's floating-point saturation points. For the mathematical scores, [−0.9, 0.9] gives minimum factors 0.1 for location and 0.032637 or 0.651458 for dispersion at λ = −0.9 or +0.9. | GasDayPit mathematical scores and numerical contract (AM-42) | §10.6 |
| E_n = Π_k f_k; alarm for process j at E_n ≥ 1/α_j | Use the sequential conditional PIT in the registered filtration with independent randomisation at discrete/mixed jumps (INV-SUB-25, §35.5). For an implemented score, certify nonnegative factors and the conditional null mean in the registered filtration, accounting for the PIT generator and finite arithmetic. If a predictable bound bₜ certifies \|E[ψₜ \| past]\| ≤ bₜ, use a conservative evaluation of (1 + λₜψₜ)/(1 + \|λₜ\|bₜ), including factor arithmetic error. Without a certificate the stream is descriptive. Any alternative conditional discrete/mixed score needs its own centering and stake certificate. Allocate Σ_j α_j ≤ α_PIT across both components and all admitted streams (equal split: 2/α_PIT for one stream, 2h/α_PIT per process across h proved staggered streams) [DESIGN; AM-25; AM-42] | §10.6 |
| e = B(k + 1, n − k + 1)/(0.8ᵏ·0.2ⁿ⁻ᵏ) | Coverage monitor: admitted when conditional hit probability is 0.8 under H₀ in the registered filtration; 1-step stream uses α_coverage and h proved staggered streams use h/α_coverage (one process per stream). Examples: 62/90 → 2.70; 103/150 → 20.2. Any joint PIT + Coverage claim charges both against a shared allowance [DESIGN; R1 AM-10] | §10.6 |
| ρ ≥ 0.5 with ≥8 claim-roster candidate agents (R1 AM-04) and the two-sided 90% lower endpoint > 0; z_lo = atanh(ρ) − z₀.₉₅√[(1 + ρ²/2)/(n − 3)] | GATE-GYM-VALIDITY-01 (D-26) [TARGET]; at n = 8 the exact one-sided tails are 4,358/40,320 at ρ = 0.5 and 1,939/40,320 = 0.04809 at 9/14; Bonett–Wright boundary ρ ≈ 0.672; ρ = 0.5 first positive at n = 14 [HYP sizing] | §36.5 |

### E.14 Boundary coverage, fuel nulls, VOI and survey synthesis (§26, §49–§51)

| Equation | Symbols and units | § |
|---|---|---|
| BC = Σ_d V_d·h_d / 1.05505585262 ÷ R_p520 | V_d CER volume 10³ m³/d; h_d heat factor GJ/10³ m³; 1.05505585262 GJ/Dth (IT; KA-SUB-03); R_p520 total receipts Dth | §50.2 |
| Pass: BC ≥ 0.80 in each of the latest 3 annual filings and all 12 quarters; min-quarter margin > bounded heat-basis effect | D-14 [TARGET] | §50.2 |
| Fuel nulls: N0 fuel(s,Y−1); N1 × Q(Y)/Q(Y−1); N2 × hours ratio; N3a × [Q ratio]³; N3b × Σ_d q(d)³ ratio | Q from the frozen CER series; year passes at ≥80% of stations within ±15% | §51.7 |
| VOI(o) = E_y[max_a E(U \| a, y)] − max_a E(U \| a); EVPI = E_s[max_a U(a, s)] − max_a E(U \| a) | Value of information for a pure signal that leaves actions and timing unchanged; a staged option is valued as a policy (§26.5). An exact enumeration has numerical SE 0; numerical, parameter, model and materiality statuses are separate (C-18) | §26.5 |
| Posterior P(s \| y) = P(y \| s)P(s)/Σ_s′ P(y \| s′)P(s′) | Bayes update for EVSI | §26.5 |
| Flip margin m_i = min \|δ_i\| such that argmax_a E(U \| a) changes | §26.6 compares the incumbent with the upper envelope of eligible alternatives and runs LegalityCheck at breakpoints. Report the perturbation geometry: units, distance and admissible coordinates (AM-41). | §26.6 |
| T⁽ⁿ⁺¹⁾_ij = T⁽ⁿ⁾_ij·M_j/Σ_i T⁽ⁿ⁾_ij, alternating margins | Raking (IPF) | §49.3 |
| R_ij = sin(πτ_ij/2) | Gaussian-copula latent correlation from Kendall τ, for continuous pairs only. The assembled matrix need not be positive semidefinite: pairwise τ of 0.5, 0.5 and −0.5 gives an eigenvalue of −0.414. Fit a valid latent matrix under a mixed-variable likelihood, or record a PSD projection receipt with its distance and the change in tail quantities. Nominal categories such as seam and coating are never given a numeric order: use categorical conditional laws, so that relabelling leaves the joint law unchanged. Ordinal grades and continuous wall thickness have distinct observation models, and derived stress is computed from sampled primitives (P-22) | §49.4 |

## Appendix F — Upstream asks

One table per sibling. Evidence is `file:line @ commit` or a MOR claim; every row is [FACT] for the evidence and
[DESIGN] for the request. Priority: **P0** means that without the ask a named gate runs on its local fallback
(§41.3, §40.2). The gate still closes, so no milestone waits on a sibling. **P1** removes a fallback or a local
duplicate; **P2** is a convenience.

### F.1 frankensim and fs-matdb

| Ask | Evidence | Requested change | Priority |
|---|---|---|---|
| UA-FSIM-02 leaf contract | D-28 leaf list; fs-matdb closure is 7 crates, fs-thermochem 8 (MOR C097, E110) | A per-leaf CONTRACT.md stating closure, features and supported toolchain, kept current at each rev | P0 (GATE-FSIM-LEAF-01, end of M1; the spike BD-170 is in no M0–M2 acceptance closure) |
| UA-FSIM-03 stable fs-qty fallback | `fs-qty/src/lib.rs:20` uses nightly `generic_const_exprs`; L14–18 describe a fallback @ `93cb0d867` (D-28 [FACT]) | Feature-gated stable fallback so leaves build on the suite toolchain | P0 |
| Toolchain window | frankensim pins `nightly-2026-07-06`, the suite `nightly-2026-08-31` (MOR C012; D-28) | State a supported toolchain range, or move to the suite pin | P1 |
| C7 `fs-matdb-compile` library | `xtask/src/matdb_pack.rs` 8,951 lines, semantics version 13 at `:107`, 10,589 lines with submodules @ `93cb0d867` (MOR C104, E111); fs-matdb-store never compiles TSV | An asupersync-free compiler library at the fs-matdb rev, so packs compile in one lock row. Interim: `cargo install --git <frankensim> --rev <pin> xtask --root <scratch>` before any lift (MOR C105) | P0 for M3 packs |
| UA-FSIM-01 card tranches T1/T2 | seed-v1 holds 926 cards with no API 5L grades, FBE/3LPE coatings or backfill @ `93cb0d867` (MOR C106; FD-FSIM-P08) | Accept pipeline TSV tranches with citation, licence and redistribution fields | P2 |
| FD-FSIM-P02 / UA-FSIM-05 kᵢⱼ card | No mixture-pair card form in fs-matdb (R1 §B, L455, L577) | Separate PR and GERG parameter cards sharing only the mixture-pair id, with reciprocal and component-order checks (§41.6, §12.4) | P1 (M3) |
| FD-FSIM-P01 GERG-2008 and AGA-8 | Zero hits for GERG, AGA-8 or SRK in Rust sources of nine siblings (MOR C014, C107) | Accept the `fs-gerg` donation (M3) as a law pack with 21 component packs | P1 |
| FD-FSIM-P03 / UA-FSIM-04 customary units | fs-qty has no gauge pressure, Dth, MMcf or bbl (B1 §8; B4 §8) | Customary and gauge units with explicit base conditions | P1 |
| FD-FSIM-P06 unsymmetric LU | fs-sparse offers supernodal LDLᵀ + AMD and PCG only (R1 §G, L519) | A sparse LU for nodal Jacobians with compressors and valves | P1; fallback local LU (§43.2) |
| FD-FSIM-P04/P05 MoC lane, implicit network | No implicit network transient, linepack or MoC solver (MOR C015) | Prepare after local M3 qualification. BD-363 owns the first submission after M4 acceptance, subject to the qualified, owner-authorized channel in §41.6. BD-230 follows upstream disposition | P2 |
| FD-FSIM-P07 maturity and `frankensim gas` CLI | B1 §8 | Maturity entries for donated crates; a gas CLI verb | P2 |
| FD-FSIM-P09 soil thermal cards | B1 §8 | Soil conductivity and diffusivity cards | P2 |
| fs-exec path dependency | `crates/fs-exec/Cargo.toml:26` links asupersync by path @ `93cb0d867` (MOR C013) | Versioned or optional dependency, so fs-exec-reaching crates resolve outside the monorepo | P2 (avoided by FD-FSIM-03) |
| Licence rider | `frankensim/LICENSE:18–44`, byte-identical in eight repos (MOR C023, C112) | Owner question `OPEN-FSIM-LICENSE`, not an engineering ask | P0 (owner) |

Donations (§41.6): `fs-gerg` (M3), `fs-pipe-corrosion` (M4–M5), `fs-gasnet`, card tranches T1/T2. Follow §41.6
for owner authorization, opening and expiry receipts, and the local default.

### F.2 franken_accounting (FA)

| Ask | Evidence | Requested change | Priority |
|---|---|---|---|
| Three-repo asupersync 0.7.0 move (BD-145) | FA pins asupersync `=0.5.0` rev `78b64636` (`Cargo.toml:64`), fgdb rev `1f854205` (`:69`), fastmcp-rust `=0.12.0` rev `1fd4b6c4` (`:85`) with a `[patch]` at `:137–141` @ `47a8b993` (MOR C108). fastmcp_rust HEAD `83e91863` is 0.14.0 on `=0.6.2` (`Cargo.toml:18, 44`). fgdb main pins `3d0151ae` (0.6.0) since `3da0ee691`, HEAD `2be9e1312` (E114) | (1) fastmcp_rust releases on 0.7.0; (2) FA's fgdb 0.5.0 backport branch moves to 0.7.0; (3) FA bumps its pins and drops the patch | P1; the subprocess posture (FD-FA-00) holds meanwhile |
| F-1 energy and liquid units (=FD-FA-01) | The unit registry has 13 rows and no DTH, MCF or BBL (R5 §C, E079) | Balanced energy and liquid units with journaled unit addition | P0 for the bridge (INT-FA-PL-001) |
| F-2 heat-content conversion | R5 F-2 | Evidence-bound variable conversion between volume and energy | P1 |
| F-3 commodity `Rate` documents (=FD-FA-06) | R5 F-3 | Non-currency rates and a commodity valuation law | P1 |
| F-4 Canon expressiveness (=FD-FA-05) | R5 F-4 | Canon forms for tariff-driven postings | P1 |
| F-5 group depreciation | R5 §F (E042) | Group and composite depreciation law family | P1 |
| F-6, F-7, F-8 | R5 F-6 to F-8 | FERC forms and taxonomy; certified statements with non-GL inputs (Page 700); PV schedules for AROs | P2 |
| F-16 per-post O(n) cost (=FD-FA-16) | Measured on a debug build (MOR C010) | Release-build scale envelope; confirms the ≈2,500 entries per episode cap [HYP] (D-30) | P1 |
| F-13, F-14 | R5 F-13, F-14 | Consolidation with eliminations; equity-method and partnership laws | P2 |

### F.3 asupersync

| Ask | Evidence | Requested change | Priority |
|---|---|---|---|
| Release identity | Three source states carry 0.7.0: crates.io = tag `d6364ac47`; HEAD `9c64d5d89` is 197 commits past; robotics pins `d07d88811f`, 141 past (MOR C098, E115). Checksum `dd9be531…7bf2` (`frankensqlite/Cargo.lock:158–161` @ `9433883bb`) | Tagged 0.7.x releases with a changelog, so a version names one code state | P0 (one-Cx rule, §40.3) |
| Pin-bump cost | About 19–26 Cx-breaking upgrades expected over the plan [HYP] (§40.4) | Migration notes per breaking release | P1 |
| Default features | `nightly-outcome-try` is default (`Cargo.toml:143`); toolchain at `rust-toolchain.toml:7` @ `d6364ac47` | Document the toolchain contract per release | P2 |
| UA-19 holdouts | franken_chemistry and other 0.5/0.6 consumers (E119) | Coordinate the 0.7.0 move across holdouts | P2 |
| TLS provider boundary | §40.3 selects the `tls` feature. At the 0.7.0 tag `tls = ["tls-ring"]` and `tls-ring = ["tls-core", "rustls/ring"]`, while `tls-core` is "the TLS code without a crypto provider, for consumers that link their own", passed through `crypto_provider` (`Cargo.toml:296–307` @ `d6364ac47`) [FACT; read through the GitHub API, accessed 2026-11-28]. ring's README says "Most of the C and assembly language code in *ring* comes from BoringSSL" [FACT; github.com/briansmith/ring README, accessed 2026-11-28]. So "application Rust with unsafe forbidden" is a narrower claim than a fully Rust, memory-safe transitive implementation (A-08) | Document the provider-injection route and its target-specific closure, so the plan can either admit a qualified provider (with its own cryptographic, side-channel, platform and FFI evidence) or state the narrower boundary and list ring's native components in the inventory (§40.3; A-08) | P2 |

### F.4 franken_mining

| Ask | Evidence | Requested change | Priority |
|---|---|---|---|
| Seal leak | `SealKey::mint` (`seal.rs:55–63`) derives blake3('FMINE-SEAL-V1:' ‖ seed_root ‖ harness_tag) from the caller's seed; `ScoringHarness::new` is public (`harness.rs:85–89`); `junior.rs:348–352` uses a fixed tag; `SealedTruth::seed_root()` is public (`seal.rs:110–114`) (MOR C016) | Mint the seal from OS entropy after the arms freeze, with a ≥128-bit nonce, following the `review.rs` precedent (MOR C017, C029) | P0 before any shared gym contract |
| Observation leak | `OpenPitAuObservations` exposes `seed_root` and `condition` (`worlds.rs:142–149` @ `408f1e12`) (MOR C027, C028) | Remove both from the observation type | P0 |
| ScoreCard coverage flaw | Coverage, RMSE and bias only (`harness.rs:63–74, 190–231`); the test asserts coverage ≥0.70 (`:346–350`); no refusal variant (`:55–60`) @ `408f1e12` (MOR C046) | Add a sharpness term (Winkler `fmine-calib/src/lib.rs:308`, CRPS `:98`) and a refusal for vacuous intervals | P1 |
| Negative controls | `gate_plumb_e5.rs` already plants three failing controls (MOR C052) | Keep as the shared pattern for every gym defence | P2 |
| Graph position | asupersync `=0.6.2` (`Cargo.toml:77`); commit `021a58e6` moves fsqlite to `=0.5.1` (E116) | Move with fsqlite into the 0.7.0 universe | P2 |

franken_pipelines does not link mining code. It reuses patterns only (FD-MINE-00), so the seal asks protect the
future shared contract (FD-MINE-GYM-01), not this build.

### F.5 franken_oil_refining

| Ask | Evidence | Requested change | Priority |
|---|---|---|---|
| Custody boundary | Refining is shipper of record; pipelines is carrier (E033; refining R4 §9.3) | One shared schema for nominations, tickets, batches and quality-bank entries | P1 |
| Shared gym contract | Refining R4 §6.1–6.6 (E031, E072); no `franken-gym-contract` crate exists anywhere (MOR C113, E120) | Co-own the crate when it is created | P2 |
| RULE 1.1 | Refining R4 L301, L910 (E125); applicability is owner-only (MOR C061) | One suite answer for both projects | P1 (owner) |
| EOS coordination | No sibling has GERG-2008, AGA-8 or SRK (MOR C107) | One shared EOS leaf, not two | P1 |

### F.6 fsqlite

| Ask | Evidence | Requested change | Priority |
|---|---|---|---|
| UA-FSQL-01 publish in the 0.7.0 universe | HEAD keeps label 0.5.1 (`crates/fsqlite/Cargo.toml:3`) but uses asupersync 0.7.0 (`Cargo.toml:216`) since `2fd94f0f7`; crates.io 0.5.1 requires `^0.6.2` (MOR C099, C100, E117) | A crates.io release on 0.7.0. Meanwhile pin git rev ≥ `2fd94f0f7` (FD-FSQL-00) | P0 for `fpline-projection` |
| Cx in the public API | `async_api.rs:2190` (MOR C100) | A synchronous facade or a stable Cx contract | P1 |
| Drift | 594 commits in seven days (MOR C101) | Release cadence with changelog; the per-closure drift gate stays (MOR C102) | P1; KILL-FSQL (§39.5) |

### F.7 franken_networkx (fnx)

| Ask | Evidence | Requested change | Priority |
|---|---|---|---|
| Publish the `<0.8` bound | crates.io fnx-runtime 0.4.1 has optional asupersync `>=0.3.4, <0.7`; HEAD has `<0.8` (`crates/fnx-runtime/Cargo.toml:19` @ `16d42659c`, since `48ca3e9a9` on 2026-11-26), still labelled 0.4.1 (MOR C099, C098) | A release carrying the `<0.8` bound. Meanwhile the feature stays off (FD-FNX-00) | P1 |
| Deterministic results | `MinCostFlowResult.flow` is a std `HashMap` (R2 L385) | An ordered map, or a documented sort | P2 |

### F.8 Other siblings

| Sibling | Evidence | Requested change | Priority |
|---|---|---|---|
| fastmcp_rust | `=0.14.0` pins asupersync `=0.6.2` (`Cargo.toml:18, 44` @ `83e918637`) | A 0.7.0 release; KILL-MCP falls back to hand-written stdio JSON-RPC | P1 |
| frankensearch | Pins asupersync 0.6.2 (`Cargo.toml:72`); the lexical crate depends on tantivy | UA-FSEARCH-01: a 0.7.0 release; until then `fsfs` 1.13.0 runs as a subprocess | P2 |
| frankentui | 0.11.1; `asupersync-executor` binds 0.7.0 (`crates/ftui-runtime/Cargo.toml:57, 82` @ `50f141494`). At that revision the optional dependency is `asupersync = { version = "0.7.0", optional = true }` (line 82) with no `default-features = false`, enabled by `asupersync-executor = ["dep:asupersync"]` (line 57) [FACT; manifest read through the GitHub API at `50f141494`, accessed 2026-11-28; A-08]. Cargo builds a dependency with the union of the features its dependents enable, so another consumer's `default-features = false` does not remove the defaults ftui requests, which include asupersync's default `nightly-outcome-try` and its toolchain contract (F.3) [FACT; [Cargo Book, Features: feature unification](https://doc.rust-lang.org/cargo/reference/features.html), accessed 2026-11-28] | UA-FTUI-01: set `default-features = false` on the optional asupersync dependency, or document its default set, so the executor feature can be admitted with a known closure. Until then the plan's posture holds: the feature stays off, and the selected TUI profile and a forbidden accidental activation are both tested on the resolved feature graph (§40.2 BuildProfile; A-08) | P2 |

## Appendix G — Evidence register index

How the evidence ids map to plan sections. E-ids "cited" appear in the Part text. E-ids "assigned" are not yet cited
in any drafted Part, and this index gives each a home so the assembly pass can cite it there [DESIGN]. MOR C-ids
are mapped by claim content (Appendix I gives each claim's section). B-pass and B7 columns give the governing pass
sections and §D entries; B7 pack files are under `brennerbot_sessions/fpipe-b7-20261127/evidence/packs/`.

| Plan § | E-ids cited | E-ids assigned | MOR C-ids | B passes | §D entries and B7 packs |
|---|---|---|---|---|---|
| §0.1–§0.7, §D-I | E001, E075 | E002, E003, E067, E089 | C003, C019, C022, C024, C040, C061, C082 | B5 §8 | D-12 owner defaults |
| §1.1–§1.3 | E001, E013, E031, E065 | — | C006, C020, C026, C088, C113 | B2; B3 §0; B7 | D-01, D-07, D-10, D-11, D-18, D-26, D-27, D-28, D-30, D-31, D-33, D-38, D-40, D-42 |
| §1.4 evidence | — | — | C003, C023, C024, C085, C086, C112, C116, C117 | B1, B2, B6 verdicts; B3 §0, §5.1, §5.5 (H-B3-5); B7 | D-01, D-02, D-04, D-11, D-12, D-14, D-19, D-20, D-21, D-23, D-26, D-38, D-39; B7 FINAL |
| §1.5–§1.10 | — | — | C028 | B7; R5 review (central redesign; X-01 to X-08) | D-01–D-05, D-07, D-08, D-11, D-12, D-15, D-16, D-18 (scoped by AM-46 and AM-51), D-20, D-21, D-23, D-26, D-30, D-31, D-35, D-37, D-38, D-39, D-41 |
| §2 bets | — | — | — | B3 (H-B3-5); B7 | D-01, D-05, D-10, D-11, D-12, D-15, D-20, D-21, D-23, D-25, D-26, D-31, D-33, D-38, D-39, D-41 |
| §3 readers | — | — | — | B7 | D-01, D-04, D-05; IW-03 |
| §4 goals | E007 | — | — | B2, B3, B7 | D-I and D-01 to D-42 as cited in §4.1–§4.3 (§4.1 alone cites 28 entries) |
| §5 scenarios | E013, E091 | — | C113, C121, C122 | B2, B3, B5, B7 | D-I, D-04, D-05, D-08, D-11, D-12, D-14, D-15, D-21–D-26, D-38–D-40, D-42; §5.2 lists the Part I OPEN items |
| §6 authority | E004, E050, E077, E088, E099, E102–E103, E121, E124 | E073, E074, E085, E090, E123 | C001, C002, C049, C050, C116, C117, C119, C121, C122, C125, C129 | B6 §8 | D-03, D-04 |
| §6.10, §45.3 SoC | E077 | — | C004, C041, C042, C074, C075 | B3 §8 | D-05 |
| §7–§8 | E052–E053, E055, E061–E062, E077, E091, E103, E121 | — | C068 | B4 §5 | D-11 |
| §9–§10 | E102–E103, E106 | — | C021, C072, C073 | B2 §8 | D-26 |
| §11, §48 | E005, E046, E052, E054–E055, E060, E095, E103, E109 | E057 | C096 | B1 §1 | D-14 |
| §12 | E017, E024, E045, E047, E050, E054–E055, E069, E102 | E082 | C014, C015, C107 | B1 §8 | D-18; EV_round1_pane1 |
| §13 | E045, E047, E069, E102–E103 | E020, E093, E097, E098, E125 | C007, C054–C060, C062–C065 | B1 §8 | D-15, D-19; EV_round1_pane0, EV_round2_pane3 |
| §14 | E069, E100, E102–E104, E108 | E009 | C020, C067, C088–C090, C095 | B4 §5 | D-10, D-14 |
| §15–§18 | E005 | E033 | C038, C039, C066, C069–C071, C076, C079, C081, C083 | B3 §1, §8 | D-38, D-41 |
| §19 | — | E101 | C077, C078, C091, C094 | B3 §8, B5 §8 | D-11; EV_round1_pane0, `scripts/pane0/p0_kahn.py` |
| §21–§23 | E005, E021, E025, E030, E050, E055, E121 | E010 | C034, C035, C043, C044, C118, C120, C123, C126 | B6 §8 | D-03, D-25, D-33; EV_round2_pane2 |
| §25 | E036, E043, E049, E079, E091, E099 | E037–E042, E114 | C010, C108 | B4 §8 | D-30 |
| §26–§28 | E004, E007, E069, E091 | E064 | C025, C026 | B3 §8 | D-41, D-42 |
| §29–§32 | E001, E008, E011, E022, E031, E044–E045, E047, E050–E055, E063, E072, E076–E077, E088, E091, E094, E099–E100, E106–E107, E121 | E012, E086 | C030, C031, C036, C037, C045, C113, C124, C128 | B2 §8 | D-20, D-22 |
| §33–§37 | E029, E032, E034, E047, E066, E084, E092, E100, E102 | E078, E096 | C005, C016, C017, C027–C029, C032, C033, C046–C048, C051, C053 | B2 §8 | D-21, D-24–D-26; EV_round1_pane3, EV_round2_pane0, `p0_gscore.py` |
| §38–§39 | E022, E046, E069 | — | C080, C109 | B4 §8 | D-24 |
| §40 | E027 | E026, E028, E035, E070, E071, E080, E083, E115–E117, E119 | C098–C102, C114 | B4 §8 | D-27 |
| §41 | E022, E024, E034 | E014–E016, E018, E019, E023, E081, E087, E110–E113 | C011–C013, C097, C103–C106, C115 | B1 §8, B4 §8 | D-28; EV_round1_pane2 |
| §42–§44 | — | E118, E120 | C110, C111 | B4 §8 | D-32 |
| §45 | E034, E046, E052 | E122 | C023, C112, C127 | B6 §8 | D-12 (`OPEN-FSIM-LICENSE`) |
| §46–§47 | E046, E050, E053, E100 | E048, E059, E068, E105 | C006, C008, C009, C084, C093 | B4 §5 | D-13 |
| §49–§50 | — | E056, E126 | C085–C087 | B3 §1 | D-14; EV_round1_pane0 L30–114 |
| §51–§52 | E104 | — | C052 | B5 §8 | D-11 mutation gate |
| §55–§57 | E024, E104 | E006, E058 | C018, C092 | B5 §8 | D-12 |

The claim-to-section rule is one home per claim; a claim used in several Parts is listed where its decision bites.
The Part I rows (§1–§5, from `P1_thesis.md`) list the C-ids Part I cites, and each keeps its home in a later row.
E013 and E065, cited in §1.1, left the "assigned" column of the §40 and §46–§47 rows.

### G.1 Normative-owner map seed (A-09)

[DESIGN] This index maps evidence to sections. The specification bundle (§0.9; A-09) also needs the converse map: from
every normative requirement to its owning semantic object, the sections that consume it, the implementing bead and the
executable checks. That map is generated from the registries, not maintained by hand [TARGET]. The rows below seed it
with the requirements round 5 found duplicated or drifted. The bead and gate columns are filled by the P7+P8
integrator (§52.3, §57).

[DESIGN] Use §42.6's family crosswalk for each semantic object below. A row with two objects binds both owner
references. Unsupported transforms keep a resolvable owner and explicit unsupported disposition in the map, with
generation withheld until the family and transform are qualified.

| Requirement | Owning statement | Semantic object | Consumers (render or point) | Executable check | Seeded regression that must fail |
|---|---|---|---|---|---|
| Negotiated-rate legality, including basis-linked formulas | §19.3 | LegalProposition | §15.3.1, §16.3.6, §19.7.3, §27.1, refusal 704, Appendix A, B.3 H-B3-7, J.5 | Supported agreement admitted, unsupported refused, recourse available, formula replay | The 2003 categorical basis-rate ban (C-01) |
| Reservation fee and minimum-bill rule | §16.3.8 | LegalProposition | §19.3, Appendix A (SFV), I (C076), J.1 | Default two-part, authorized volumetric fixed-cost recovery and Subpart C branches; prohibited minimum take fails | "A reservation fee must recover fixed costs" without the opening "may" (C-02) |
| Gas energy conservation | §13.4 | EquationSet | §43.2, Appendix E.1 | Elevation-datum shift leaves p, T and ṁ unchanged | gz in the flux but not in storage (P-01) |
| Signed friction product and laminar transition | §13.5, §13.6 | EquationSet | §43.2, Appendix E.1, E.2, K.2 | Finite slope at zero flow; Re 2,300–4,000 blend | s(ṁ) = √(ṁ² + ε²) inside f·s(ṁ)·ṁ; Re < 2,000 (P-03) |
| Liquid passive resistance on reversal | §13.10 | EquationSet | Appendix E.5, §18.3.3 | Swapped endpoints negate Δp; K_T ≥ 0 | u² friction and u* = u√(f/8) (P-04) |
| Line balance, threshold and detectable size | §23.5 | EquationSet, Estimand | Appendix E.9, §52.3 LDS gates | Fixed-window power reproduced analytically | ΔLP without /Δt; z₁₋α·σ called a detectable size (P-13) |
| Physical blowdown volume | §24.3 | EquationSet | Appendix E.9, KA-BLOW-03 | Closed form matches inventory difference at Z_b ≠ 1 and T₁ ≠ T₂ | Z_b omitted (P-11) |
| PIT score support and stakes | §10.6 | numerical contract | Appendix A, E.13 | Minimum at z = 0, supremum limit, both stake bounds nonnegative | Stake interval printed as the support (E-11) |
| Copula validity | §49.4 | EquationSet | Appendix E.14 | PSD receipt; label permutation invariance | Entrywise sin(πτ/2) with ordered nominal labels (P-22) |
| VOI statuses | §26.5, §26.13 | Estimand | Appendix A, D.0, D.3, D.5, E.14 | Exact enumeration has SE 0. ParameterRobustness is reported separately. Contested calibration follows the separate status and default under OPEN-GYM-STAT-3. [DESIGN] | An assumed Monte Carlo SE on an exact card (C-18) |
| Optional-feature admission | §40.2 | BuildProfile | INT-FTUI-01, Appendix F.8 | Bind the resolved graph for each shipped profile to BD-004’s declared profile manifest. [DESIGN] | An unconditional fnx-presence gate (A-04, A-09) |
| Network MoC grid | §13.10 | EventWindow | Appendix A, E.5; GATE-LIQ, GATE-LIQ-EVENT-01 | Declared grid and conservative liquid handoff on unequal pipes | Enforce Δt = Δx/a exactly on every pipe (P-05) |
| Tabulated thermodynamics | §12.12 | EquationSet | GATE-EOS-TABLE-01, §13.17 | Check thermodynamic derivative consistency and finite-domain admission | Admit an independent bilinear density table (P-06) |
| Law admission | §12.3, §12.4, §12.6 | AdmittedLaw | §43.2, Appendix E.6; KA-FLU-08 | Bind each admitted law to its fluid, phase, measurand and evidence ceiling. Check the independent `meter_conversion` and `flash_split` admissions and the eligible baseline after pack withdrawal. [DESIGN] | GERG for every custody claim (P-08; AM-46) |
| Operating envelope and protection | §13.2 | OperatingEnvelope | §13.17, §49.5; KA-HYD-09 | The action guard refuses; exogenous crossing is recorded and the solver continues in its qualified domain | MAOP bounds the physical solve (P-02) |

Where a result in this register cannot be reproduced from retained inputs and oracles, the bundle marks it
"historical report only", in line with the plan's oracle-unrecoverable posture; it is never silently re-labelled as a
reproduced result.

## Appendix H — Review fold-in

This appendix records each planning-workflow review round: who reviewed, what was accepted, rejected or deferred,
and what remains open. The per-item record lives in `planning/review/`. That includes the reviews, routing, bundles,
dispositions, lead decisions, the statistics chain and the sync report. This appendix is the index and the verdict.

### H.1 Round 1 (2026-11-28): method

- **Prompt.** Every reviewer got the planning-workflow review prompt verbatim (`planning/review/REVIEW_BRIEF.md`).
  The reviewers read the assembled plan from disk, at 17,860 lines, each over an assigned range
  (`R1_ASSIGNMENTS.md`).
- **Reviewers.** There were six, from three model families:

  | Reviewer | Family | Scope | Items |
  |---|---|---|---|
  | `cod1` | Codex | Parts I, II and V, and the agent surface | 30 |
  | `cod2` | Codex | §11–§19 | 33 |
  | `cod3` | Codex | §20–§28 and Part VI | 31 |
  | `agy1-stats` | Gemini | The out-of-family statistics review of D-21/D-24, with numpy simulations | 20 |
  | `cc1` | Claude | Parts VII–IX | 21 |
  | `cc2` | Claude | Cut/merge and owner fit | 19 |

  That makes 154 non-statistics items and 20 statistics items.
- **Quote fidelity.** `planning/tools/route_review.py` matched each quoted `-` line, whitespace-normalised, against
  the draft Parts. 1,337 of 1,341 matched [FACT, `R1_ROUTING.md`]. Items that only add text were routed by the
  section their hunk names.
- **Integration.** Ten integrators each owned one Part, or a pair of Parts, and applied the planning-workflow
  integrate prompt verbatim (`INTEGRATE_BRIEF.md`). They worked under binding lead decisions on cross-Part items
  (`R1_LEAD_DECISIONS.md`). Afterwards one sync pass made 123 fixes so that the gate register, the restated rules, the
  registry requests and the bead DAG agree (`R1-sync-report.md`): 88 gate rows, 7 rulings, 18 statistics
  restatements, 9 registry rows and 1 other.

### H.2 Round 1: outcome by Part

| Part | Agree | Somewhat | Disagree | Deferred | Lines before → after |
|---|---:|---:|---:|---:|---|
| 0 | 5 | 2 | 0 | 0 | 282 → 304 |
| I | 12 | 6 | 0 | 0 | 722 → 753 |
| II | 12 | 6 | 0 | 0 | 1,262 → 1,337 |
| III-A | 15 | 6 | 0 | 0 | 1,782 → 1,844 |
| III-B | 14 | 15 | 0 | 0 | 2,008 → 2,146 |
| III-C | 8 | 5 | 0 | 0 | 1,552 → 1,650 |
| III-D | 15 | 7 | 0 | 0 | 1,555 → 1,556 |
| IV | 5 | 2 | 0 | 0 | 1,529 → 1,600 |
| V | 13 | 20 | 0 | 0 | 1,557 → 1,660 |
| VI | 8 | 7 | 0 | 0 | 1,152 → 1,208 |
| VII | 15 | 9 | 0 | 0 | 1,173 → 1,160 |
| VIII | 18 | 2 | 0 | 0 | 1,479 → 1,482 |
| Appendices | 10 | 1 | 1 | 1 | 1,679 → 1,702 |
| **Total** | **150** | **88** | **1** | **1** | **17,732 → 18,402 (+3.8%)** |

These counts are per Part disposition rows, so an item that touched several Parts is counted once in each. Line
counts are after the sync pass. The Appendices line excludes this Appendix H, and the 874-line
`planning/PLAN_SPINE_D_R1_STATS.md` is a separate file.

**The largest changes**, by Part:
- **Part 0, §0.8.** It is now the single statement of binding sources and precedence, and the lead's rulings
  become ADR-LEAD-01 to -07.
- **Part I, §5.3.** WorkflowCards WF-01 to -09 give the company's recurring work end to end, together with
  `fpline company agenda show`.
- **Part II, §6.3 and §6.4.** An effect's release commits its spent nonce, its state change and its dispatch intent
  in one batch.
- **Part II, §7.5.** Compartment labels close the summary-laundering path.
- **Part II, §8.** A calculation over LegalFacts is a Claim.
- **Part II, §6.8.** The regulatory floor is a set of dated duties.
- **Part III-A, §13.5.** It adds a check-valve law that holds reverse pressure.
- **Part III-A, §13.9 and §14.** The inventory gap between equations of state stays out of booked loss.
- **Part III-B, scheduling.** Rights are enforced across all nominations, against total capability.
- **Part III-B, tariff.** The sign of the fuel tracker is corrected, and bills keep units straight.
- **Part III-B, release.** Release and ROFR now match 18 CFR 284.8 and 284.12.
- **Part III-C, §22.** The integrity floor is a set of actions with ids, and KILL-HOOP-1 checks those ids.
- **Part III-C, §23.9.** Reporting clocks and penalty amounts were checked against the eCFR and PHMSA's 2026
  notice.
- **Part III-D, §28.2.** The filing register gains the NGA §4 and §7 filings, tariff filings and the
  safety-related-condition filing.
- **Part III-D, accounting and capital.** The FA bridge follows D-30, and the capital program shares a decision
  across scenarios until an observation splits them.
- **Part III-B §19.7.3 and Part III-D §26.3.** RecoveryLink (`rcl_`) prices how integrity spend is recovered
  through rates (D-39 item 7).
- **Part V, verbs.** It adds `workflow list|show|run`, `company agenda show` and `effect list --awaiting-release`.
- **Part V, Trench.** Anchors are a published causal cut.
- **Part V, sessions.** `fplined` sessions are bound to a principal.
- **Part VI, licences.** L0–L4 is only a triage label. Each use is checked against the terms of every input it uses.
- **Part VII, §51.10.** It adds the acceptance classes `pass`, `record`, `kill` and `cond:<OPEN-id>`, so M0–M2 can
  close.
- **Part VII, §54.4.** It now lists only open rows, with tombstones for the closed ones.
- **Part VIII, bootstrap.** BD-232 adds a week-1 bootstrap capture. The DAG was rechecked by script.

### H.3 Round 1: lead decisions and corrections

- **Accepted lead-wide.** The canonical-copy merges cc2-02, -03, -06, -08, -09, -12, -15 and -17.
- **Accepted additions.** WorkflowCards, the company agenda, RecoveryLink, BET-13 with GATE-WORK-01,
  GATE-CEO-PLAY-01, SCN-DECLINE-01 and interest rates in the capital scenario index.
- **Renamed to stay inside the closed verb list (§44.3).** These verbs:
  - `company agenda show`;
  - `effect list --awaiting-release`;
  - `survey roster register`.
- **Rejected.** cc2-14, which would move the provenance registers out of the plan. Appendices B, G and I record the
  skills the owner asked for, and the plan stays self-contained.
- **Deferred to round 2.** cc2-18, which would make Appendix E an index, because the statistics amendments cite
  E.12 and E.13.
- **Licence rider.** The lead read `frankensim/LICENSE` L12–62 and confirmed it is byte-identical in asupersync,
  frankensqlite, franken_accounting and franken_mining. Its Restricted Parties are OpenAI, Anthropic, their
  affiliates and anyone acting for them. OPEN-001 now asks for its question (b) to be decided before BD-001. The
  plan does not interpret the rider.
- **frankensim at M0–M2.** FINAL D-12's default is that M0–M2 do not depend on frankensim. Part II's forecast and
  monitoring primitives are therefore local at M0–M2, and a D-28-qualified adapter is admitted later, after parity.
  The lifts of hash and det remain, as copies. Whether copying is covered use is OPEN-FSIM-LICENSE.
- **Two lead rulings withdrawn** because they relaxed FINAL. §0.8 rule 5 says the higher source governs.
  - The EOS absolute tolerance of 10⁻⁸ near zero. D-18 is relative 10⁻⁸ at every published nonzero point, with exact
    zeros checked explicitly.
  - The EBB "bounded forward probe" before owner approval. D-12 and D-13 mean no collection, probes included.
- **Two corrections found by integrators.**
  - GasLib does not block M3. OPEN-HYD-6 gates only the GasLib cases.
  - The 1 July 2027 ceiling forecast is registered by 2027-05-01. An oil tariff is filed 30 to 60 days ahead
    (18 CFR 341.2(b)), and D-26 requires the commitment before the earliest public disclosure.
- **Run semantics.** `question run` and `workflow run` stop at the first `prepare` or `record` step, never run
  `admin`, and return that step as a `next_action`.

### H.4 Round 1: the statistics track (D-21 to D-26, D-33)

- **The chain.** The Gemini review gave 20 items with simulations. The Codex re-audit found 14 confirmed defects,
  with every fix revised, plus 3 already handled and 3 with no defect. The Claude third-family audit applied all 14,
  but revised 9 of the fixes after finding that three of the Codex revisions had introduced new defects:
  - an asymmetric value after U, which always favours long contracts;
  - a null swap on a false conduct flag;
  - a kill that fires on noise when members are averaged.
- **Where the amendments live.** AM-01 to AM-14 are in `planning/PLAN_SPINE_D_R1_STATS.md`, which amends only the
  FINAL clauses it names. FINAL is unchanged, and its SHA-256 still verifies.
- **The worked examples were recomputed by script** (`planning/review/R1-stats-integration-sims/`).
  - §37.5. The null becomes N-LP. A ≻ null holds in 10 of 12 cells, and cell 8 decides it, at 1.09 against a hurdle
    of 1.08. A 50/25/25 ledger gives no rank.
  - K.6. A now fails KILL-RLPIPE, in 1 of 11 cells.
- **Convergence: not converged.** The pattern of defects induced by fixes recurred in both later layers.
  GATE-GYM-STATREV-01 requires another full statistics round, by a fresh family pairing, on the amended text before
  M2. OPEN-GYM-STAT-1 stays open.

### H.5 Round 1: steady-state check (planning-workflow validation loop)

- **Diff size.** The diff is structural, not polish. It adds new sections (§0.8 and §5.3), a supersession layer,
  acceptance classes, new verbs and gates, and recomputed worked examples. Under the planning-workflow skill,
  another round is required.
- **Dependency graph.** The graph is acyclic: 233 beads and 625 edges, of which 573 are in the tables and 52 come
  from rule 9. BD-001 is the only root, and the longest chain is 44 beads [FACT, `R1-sync-sims/dag_check.py`].
  Seven M0–M1 gates still have no bead; they are tracked as OPEN-DLV-12 (§57.8).
- **Justification.** Every applied item carries its rationale in the reviewer's file, and the integrator's
  disposition says what was kept.

### H.6 Round 2 (planned)

- **Scope.** Review the amended plan with fresh panes. Each family reviews Parts it did not review in round 1.
- **Statistics.** The statistics lane re-reviews AM-01 to AM-14 itself: simulation first, and the round counts as
  converged only after two consecutive rounds with trivial findings.
- **Owner decisions still open.** These run on their defaults meanwhile:
  - OPEN-FSIM-LICENSE, which is now due before BD-001;
  - OPEN-NAMING-PUBLIC;
  - OPEN-RB-ADOPTION;
  - OPEN-EBB-HARVEST, including the archive purchase;
  - OPEN-DATA-KEY;
  - OPEN-SOC-AI;
  - OPEN-HYD-6 (GasLib).

### H.7 Round 2 (2026-11-28)

**Method.** The prompt, routing and integration were the same as in round 1. Each model family reviewed Parts it
had not reviewed in round 1, working from `R2_ASSIGNMENTS.md`, and was told to weight its review towards defects
that round 1's fixes had introduced.

| Reviewer | Family | Scope | Items |
|---|---|---|---|
| `cod1` | Codex | Parts VII–VIII, Appendices | 21 |
| `cod2` | Codex | Part I, Part IV (non-statistics) | 23 |
| `cod3-stats` | Codex | Statistics lane: AM-01..14, Part IV statistics, E.12–E.13, K.5–K.6 | 17 |
| `agy1` | Gemini | Parts II and V | 20 |
| `cc1` | Claude | §11–§19 | 10 |
| `cc2` | Claude | §20–§28, Part VI | 19 |

All 476 quoted lines in the first four reviews to finish matched the drafts. The router placed all 93
non-statistics items, with none unmatched (`R2_ROUTING.md`).

**Outcome by Part (non-statistics).**

| Part | Agree | Somewhat | Lead | Lead-stats | Lines before → after |
|---|---:|---:|---:|---:|---|
| I | 9 | 3 | 0 | 0 | 753 → 780 |
| II | 4 | 5 | 0 | 0 | 1,337 → 1,378 |
| III-A | 3 | 0 | 0 | 0 | 1,844 → 1,846 |
| III-B | 9 | 3 | 0 | 0 | 2,146 → 2,206 |
| III-C | 5 | 2 | 0 | 0 | 1,650 → 1,669 |
| III-D | 5 | 3 | 0 | 0 | 1,556 → 1,572 |
| IV | 8 | 2 | 0 | 5 | 1,600 → 1,649 (before statistics) |
| V | 8 | 8 | 2 | 0 | 1,660 → 1,724 |
| VI | 3 | 2 | 0 | 0 | 1,208 → 1,209 |
| VII | 11 | 9 | 0 | 1 | 1,160 → 1,178 (before statistics) |
| VIII | 5 | 11 | 0 | 1 | 1,482 → 1,519 |
| Appendices | 3 | 1 | 3 | 0 | 1,860 → 1,869 (before statistics and H.7) |
| **Total** | **73** | **49** | **5** | **7** | |

No item was rejected outright. The 49 "somewhat" verdicts kept the goal but used a different mechanism, and each
departure is recorded in `R2-dispositions-*.md`. The cross-Part sync made 132 fixes (`R2-sync-report.md`). Lint
reports 0 errors.

**The largest changes:**

| Area | Change |
|---|---|
| Workflows (§5.3) | Runs resume from the first unfinished step. Progress counts only on a receipt or accepted record. A declined trigger closes its run. Runs are filtered to the caller's lane. WF-10 adds gas day to invoice. |
| Authority core (§6, §7) | `memo register` can no longer move information across a wall; every crossing is a prepared, released effect. The key's world segment names the deployment, so two deployments never print the same key. A new `InfoRequested` state is answered by a g+1 successor. |
| Agent surface (§39, §44) | MCP tool groupings are generated from the verb registry, at no more than seven tools per group. Governance `record` verbs get no MCP tool. A storage restart no longer takes down the CLI. |
| Physics (§13) | The gas control-valve equation pairs N₉ with molecular mass, or N₇ with specific gravity; the earlier text had a 5.38× flow error. Compressor fuel is stated on both HHV and LHV bases. |
| Commercial (§17, §19) | Firm protection floors hold at every scheduling stage. Every RecoveryLink path cites its regulatory source, and recovery is dated from the owner's §4 filing. Billing and true-up have records (`bil_`, `tup_`), `prepare` verbs and known answers (KA-TRF-01/02). |
| Integrity and filings (§22, §23, §27, §28) | The capital program takes floor action ids as fixed constraints, or returns `infeasible{floor}`. KILL-HOOP-1 re-runs on capital, recovery and crew-scheduling changes. Five reporting clocks gain obligation ids. The eCFR pin set derives from `reg_citations.toml`, which covers 27 parts. |
| Gym (§30–§36) | A world step commits once, at one durable point, before any observation. Seeds and replay material open only after the whole release is retired. RegCo's delegated controllers are limited to what the fitted lane can model. |
| Verification and delivery (§51–§57) | Every gate states its acceptance class, and hard stops never close because a fallback ran. Milestone receipts are bound to one commit and one evidence snapshot. The pre-M2 statistics review is its own bead (BD-234). Every M0–M1 gate has a producing bead. The DAG has 234 beads and 633 edges, with no cycles, one root (BD-001) and a longest chain of 44 [FACT, `dag_check.py`]. |

**Lead decisions** (`R2_LEAD_DECISIONS.md`):

- **L2-01.** M0–M2 carry no frankensim code: hashing uses crates.io `blake3`, and `det` uses a pinned `libm` or
  in-house code. This tightens FINAL D-12. It supersedes H.3's sentence that "the lifts of hash and det remain, as
  copies". The claim that this unblocks BD-001 was rejected: asupersync and fsqlite carry the same rider, so
  OPEN-FSIM-LICENSE question (b) is still decided before BD-001.
- **L2-02.** The BD-001 roster records the owner's decision that permits covered work. The plan states no
  eligibility rule of its own (NONGOAL-012).
- **L2-03.** `igp_`, `abn_`, REFCLASS-GP-01, `aqc_` and `fpline-dealroom` move to M4. Subpart W and EIA renderers
  move to M6. FINAL D-12 defines M5 as D-33's evidence map.
- **R2-cc2-11 confirmed.** A reassessment cycle is not one of D-24's "short statutory clocks".

**Corrections to H.1–H.6.**

- H.2 says that reporting clocks "and penalty amounts were checked". That is wrong. The checks covered reporting
  clocks and the 191.3 property-damage thresholds, against the eCFR and PHMSA's 2026 notice. No civil-penalty
  amount was checked, and the plan models none (D-23).
- H.2's "WF-01 to -09" is now WF-01 to WF-10.
- H.5's graph check covers written dependency edges only. Gate-stage producers and eligible closure branches belong
  to GATE-GATE-01. The seven early omissions it noted are now closed (cod1-03).
- H.3's hash and `det` lift sentence is superseded by L2-01.

**Statistics track.** Codex reviewed 17 items. Gemini re-audited them in part A (16 real defects, 1 misreading) and also the six
held-back items in part B (all real). That makes 22 of 23 findings confirmed.

- **Source of the defects.** 12 of the 22 (54.5%) came from round 1's own amendments, or 13 (59.1%) counting
  AM-09's cross-section horizon interaction.
- **Revisions needed.** 16 of the 22 proposed fixes needed revision (72.7%).
- **Applied.** Six original fixes and 15 Gemini revisions were applied as AM-15 to AM-35 in
  `planning/PLAN_SPINE_D_R2_STATS.md`. Integration found one revision defective by script: the R2-cod3-stats-02 tail
  rule mixes incompatible extrema. It went to round 3 unapplied (LEAD-R3, under OPEN-GYM-STAT-1).
- **Recomputed by script.** The worked examples §37.5, K.5 and K.6 were recomputed in
  `planning/review/R2-stats-integration-sims/`.
- **Status.** D-21 and D-24 remain frozen and **not converged**. Fixes keep introducing defects at a round-on-round
  rate of more than half. GATE-GYM-STATREV-01 requires a round-3 review, by a family that wrote none of the
  round-2 statistics text, before M2. OPEN-GYM-STAT-1 stays open until BD-202 qualifies the frozen full rule by
  simulation.

The lead's assessment: prose rounds are not converging on these rules. They find real defects every time, but each
round's fixes supply most of the next round's defects. The likely route to convergence is BD-202's executable,
simulation-calibrated full rule, with prose review auditing that code and its calibration report rather than
re-deriving the rules in text. This is recorded for round 3 and for the owner. It does not change D-21 or D-24.

**Process note.** The Claude third-family statistics audit was cut off by the account's weekly usage limit before
it produced findings. That limit resets 2026-12-04. The chain therefore ran Codex review → Gemini re-audit (parts A
and B) → Codex integration. The Codex integration verified each Gemini revision by script. A revision it found
defective went to round 3 rather than getting an unaudited third version.

### H.8 Round 3 (2026-11-28): non-statistics

**Method.** The prompt and routing were the same as in rounds 1 and 2 (`R3_ASSIGNMENTS.md`). The Claude subagents
were unavailable because of a usage limit (resetting 2026-12-04), so round 3 ran on Codex and Gemini only. Its
lenses were defects introduced by round 2's fixes, plus an end-to-end operability walk.

| Reviewer | Family | Scope | Items |
|---|---|---|---|
| `agy1` | Gemini | Part III §11–§28, which Gemini had not reviewed before | 16 |
| `cod1` | Codex | A twelve-month operability walk of one gym company and one ShadowPublic deployment through WF-01..10 (Parts I, V §44, VIII) | 17 |
| `cod2` | Codex | Part II against the gym and the public-data lane (Parts II, IV non-statistics, VI) | 20 |
| `cod3` | Codex | Part VII gate register; appendices | 20 |

All 73 items routed, and none was left unmatched (`R3_ROUTING.md`).

**Integration and its weakness.** The machine-wide agent cap prevented extra panes, so four panes integrated.
- Codex integrated Part III and Appendix P9, most of whose items are Gemini's.
- Gemini integrated P7 and P8, most of whose items are Codex's.
- Codex integrated P1, P2, P4, P5 and P6. Those items are Codex's own (same-family, ruling L3-04).

The verdicts were 108 agree, 20 somewhat, 2 disagree and 1 LEAD-STATS, out of 131 Part rows. That is an 82%
full-agreement rate, against 54% in round 2. Part of the rise is the same-family integration. Round 4 by Claude
re-reviews those Parts first.

**The operability walk (R3-cod1).** The first stop came in month 1, in both the gym and Shadow. `company agenda
show` exposes a due WorkflowCard, but no response supplies the trigger record that `workflow run` needs. The same
walk found several more gaps:
- Several dated commercial decisions had no committing action: renewal or turnback, acquisition bid and close,
  and abandonment.
- A filing draft was not distinct from the filing event.
- The bill was keyed below the service-agreement grain.
- Shadow counterfactuals had no status path.

Round 3 bound each of these to existing verbs and effect families. Any new id went to the registers (L3-05).

**Other changes:**
- The gate proof is bound to its test subject, and dependants are invalidated when it changes.
- M5 acceptance is independent of an approved but unqualified partner.
- The floor gate runs whenever eligibility to schedule, fund or price a duty changes.
- Licence evaluation now happens before internal use as well as before export.
- The compressor-fuel formula gains a duration, a power unit and an energy basis.
- The protected-firm oracle's residual quantity is corrected.
- RecoveryLink's tracker eligibility uses the clause catalogue.

**Corrections to H.7.** Round 3 refined three round-2 descriptions recorded in H.7:
- the firm and IT protection floors, now including the PF/SIP/IT case and the remaining-day bound (R3-agy1-01,
  R3-agy1-11, R3-cod3-15; §17.3.2–§17.3.3, §17.8);
- the valve's choked-flow limit and expansion factor, which now use one effective pressure-drop ratio
  including fittings (R3-agy1-02, §13.8);
- the compressor-fuel formula, which gains a duration, a power unit and an energy basis (R3-cod3-18).

H.7 itself is left as written.

**Sync and checks.**
- The cross-Part sync made 119 fixes (`R3-sync-report.md`).
- Lint reports 0 errors.
- The DAG has 235 beads and 635 edges, with no cycles and BD-001 as its only root [FACT, `dag_check.py`].

**Statistics.** No statistics rule changed in round 3 (L3-01). The round-3 statistics lane is still owed before M2
(GATE-GYM-STATREV-01). It covers AM-15..35 in composition and the LEAD-R3 tail rule. It needs a family that wrote
none of the round-2 statistics text, which means Claude from 2026-12-04.

### H.9 Round 4 (2026-11-28)

**Method.** H.8 planned round 4 for Claude, but the usage limit had not reset, so round 4 ran on Codex and Gemini.
Each Part was reviewed by the family that had not integrated it in round 3 (`R4_ASSIGNMENTS.md`). Every item carried
a `structural` or `marginal` label.

| Reviewer | Family | Scope | Items |
|---|---|---|---|
| `agy1` | Gemini | Parts I, II, IV (non-statistics), V and VI, which were integrated within one family in round 3 | 14 |
| `cod1` | Codex | Parts VII and VIII, which Gemini integrated in round 3 | 15 |
| `cod2` | Codex | The planning-workflow validation loop, plus 10 ranked changes | 10 |

All 39 items were routed, and none was unmatched.

**Integration.** Codex integrated Gemini's items, in P1, P2, P4, P3b–P3d and P5. Gemini integrated Codex's items, in
P6–P9. The verdicts were 61 agree, 4 somewhat, 1 LEAD and 1 LEAD-STATS.
- The LEAD-STATS item is R4-agy1-12, a commitment split that would change AM-30.
- Gemini agreed with all 33 of Codex's P7 and P8 items. That is cross-family, but a 100% rate is weak evidence of
  scrutiny. Round 5 re-reviews P7 and P8.
- The cross-Part sync made 66 fixes (`R4-sync-report.md`). Lint reports 0 errors.
- The DAG has 237 beads and 663 edges, with no cycles and one root (BD-001) [FACT, `dag_check.py`].

**Validation loop** (`R4-cod2.md`). These are the planning workflow's four checks:

| Check | Result |
|---|---|
| Self-containment | 5 of the 10 most obscure beads can be implemented from the plan alone. The other five each had a specific gap: BD-150's negative-only gate, BD-064's and BD-122's missing capture manifests, BD-017's implicit minimum registry set and BD-179's equality contract. Round 4 applied the fixes. |
| Dependencies | The graph is acyclic and BD-001 is its only root. Five sinks sit outside milestone closures, each with a named optional consumer. No orphan is unexplained. |
| Justification | 8 of 8 randomly drawn decisions have a paragraph of why. |
| Steady state | **Not reached.** Round 3's diff was structural in 11 of 13 Parts (1,193 lines added and 847 removed in 284 hunks), and most of round 4's findings were structural. |

**Correction to H.8 (R4-cod2-10).** The planned-round note that closed H.8 said round 3's changes "did not
restructure the plan". This section replaces that note; its text survives in `planning/draft/.assembly-r3/P9_appendices.md`.
That conflated two things:
- **The outline** of Parts and sections is stable.
- **The executable contracts** are not. State transitions, evidence eligibility, record identity and milestone
  paths changed in most Parts in round 3, and again in round 4.

The non-statistics plan is therefore not at steady state. Neither is the statistics track (H.7).

### H.10 Round 5 (2026-11-28): the external deep review

**Source and instruction.** The owner supplied an external review written by a GPT-family model,
`planning/review/R5-ext1.md`. It holds 77 findings (E-01..E-19, P-01..P-24, C-01..C-22, A-01..A-12) and eight
expansion programs (X-01..X-08). The instruction was to reflect all of it in the plan, in place. The H.10 that
was planned here, a Claude-only round 5, became the next round instead (H.11).

**Method** (`R5_LEAD_DECISIONS.md`, L5-01..L5-10).
- **Routing.** All 85 items were routed by § to the Parts (`R5_ROUTING.md`). Every item also reached the gate
  register and the beads.
- **Integration.** Ten Claude integrators worked in parallel, one per file group. That is cross-family with the
  reviewer. A usage limit stopped them partway; they resumed from their saved state.
- **Grounds for disagreement.** The only ground for `disagree` was a demonstrated factual or mathematical error.
  An item applied in narrowed or corrected form was marked `somewhat`.
- **Verification.** Each numeric claim was checked by a numpy script; there are 59 under `planning/review/R5-sims/`.
  Each legal, accounting or data claim was checked against a primary source fetched on 2026-11-28, or else written
  as `[HYP]` with an OPEN.
- **Binding amendments.** Where an item contradicted a binding source, its primary integrator wrote an amendment.
  The lead assembled those into `planning/PLAN_SPINE_D_R5_EXT.md`, AM-36..AM-51 (§0.8). The amended sources:
  - FINAL D-10, D-14, D-15, D-18, D-20, D-21, D-26 and D-33;
  - R1 AM-10 and AM-14;
  - R2 AM-18, AM-20, AM-25 and AM-30;
  - §D D-16, D-18, D-20, D-21, D-23 and D-42.

**Verdicts.** There were 314 Part rows: 287 agree, 27 somewhat, 0 disagree. The plan's Parts grew from 19,604 lines
to 23,062 lines; no feature was removed.
- **Narrowed items.** These are timing or scope narrowed to their dependencies:
  - X-01, from M3;
  - X-03 and X-07, on registered or synthetic populations first;
  - X-08, a reserved boundary until M5;
  - E-15, E-17, C-05, P-02 and P-23.
- **Statistics.** No statistics item was rejected. The R1 and R2 worked-example scripts still reproduce, so no §37.5,
  K.5 or K.6 number moved.

**Corrections the integrators found:**
- **In the review.**
  - P-02's 1,440 psi example is a rupture (86.4 ksi, 1.66 × SMYS), not an excursion. A 10% excursion at 79.2% SMYS
    is used instead.
  - The D.5 low bid, priced on the sellers who would accept it, moves from +13.4 to −0.1. The review's direction is
    confirmed and the magnitude is now computed.
- **In the plan, missed by earlier rounds:**
  - "Equal Q_a/N gives equal surge margin" was false: 50.0% against 15.4% (§13.7).
  - "Never emitting exit 1 makes a panic distinguishable" was false, because a Rust panic exits 101 (§44.2).
  - The constant-coefficient §43.2 storage term was 11.6% low at 7 MPa.
  - An elevation-datum shift moved temperature by 0.21 K (§13.4).
- **Confirmed by script, as the review stated:**
  - the PIT extrema and the stake interval (E-11);
  - 3.971σ against 2.326σ (P-13);
  - the dependent-event union, 0.1 against 0.19 (P-16);
  - the 1,000/990/10 close counterexample (A-01);
  - the 5× against 6.25× build multiple (C-13);
  - D.5's exact EVSI, +0.172 (C-18).

**Confirmed from primary sources:**
- FERC's 2006 negotiated-rate order, ¶7 (C-01, AM-50);
- 18 CFR 284.7(e) (C-02) and 284.12 (P-21);
- 49 CFR 192.619 (P-02);
- FIN 47 ¶¶3–7 (C-10);
- the EIA-191 publication boundary (P-19);
- fsync(2) (A-05);
- Cargo feature unification (A-08);
- Random123's disclaimer (E-14);
- the NeurIPS 2022 reward-hacking paper (E-16).

**Not verified, so recorded as `[HYP]` or an OPEN:**
- ASC 410-20, which is paywalled (OPEN-FA-8);
- the Kiefner 2012 LDS study and the PUDL EIA-191 page, which returned HTTP 403;
- whether 2003-era basis agreements were grandfathered;
- tariff resale during suspension;
- X52's SMTS, because API 5L was not read;
- Karney and Ghidaoui (1997).

**Delivery.**
- The program lane and a post-M6 frontier lane now hold X-01..X-08 and the research extensions (§55.12).
  - BD-238..BD-263 were added, and GATE-RB-05 makes the Ratebase release independent (C-20).
  - No M0–M2 acceptance changed.
- The DAG has 263 beads and 754 edges, with no cycles, BD-001 as its only root and a longest chain of 44 beads
  [FACT, `dag_check.py`, after the sync].

**Sync and audit.**
- **Sync.** The Codex sync pass made 237 fixes (`R5-sync-report.md`), including the superseded-rule sweep for
  every item. Codex is the reviewer's family, so it kept to consistency and completeness.
- **Audit.** Gemini audited the 12 statistics amendments (`R5-stats-audit.md`). It confirmed 4: AM-40, plus AM-37,
  AM-39 and AM-45 with nits. It found defects in 8, each with a counter-simulation:
  - AM-36: hidden gains on unchanged columns, and battery-wide false blocks;
  - AM-38: harm in neutral locked cells published as ParetoDominance;
  - AM-41: a point-mass closed form that is false for a constrained ambiguity set;
  - AM-42: rounding of the upper stake that gives a negative betting factor;
  - AM-43: zero score weights;
  - AM-44: observable and hidden Philox streams sharing one key;
  - AM-48: an unbounded Monte Carlo half-width that passes a wrong simulator 64% of the time;
  - AM-49: an existential "two compatible models" rule.
- **Statistics integration.** Codex, which wrote none of the round-5 statistics text, verified each replacement by
  script (`R5-dispositions-stats.md`). It applied 1 as written and 7 with minimal corrections it proved, applied
  the nits in 3, and left none unresolved. The defect rate, 8 of 12, matches rounds 1 and 2: most statistics
  defects are introduced by the previous round's fixes.
- **Gate.** GATE-GYM-STATREV-01 stays open. Its scope now includes AM-36..AM-45, AM-48 and AM-49.

### H.11 Bead conversion and round 6: defects found during conversion (2026-11-28 to 2026-11-29)

- **Direction.** On 2026-11-28 the owner directed that the revised plan be converted to beads now, with several
  polishing rounds (beads-workflow). The plan had not reached steady state at the contract level (H.9), so the
  polishing rounds continue the review in plan space.
- **Import.** `planning/tools/beads_import.py` imported §57 into `br`: 263 beads and 754 edges, rule 9 included,
  with no cycles and one root, BD-001 [FACT]. The conversion record is in §57.6.
- **Enrichment.** Ten batches rewrote every bead as a self-contained work order of ten sections
  (`planning/beads/ENRICH_BRIEF.md`). The workers were three Codex workers, one Gemini worker and six Claude
  workers. A usage limit stopped four of the Claude batches, and Codex finished them. The beads grew from 48.7k to
  about 400k words. Graph changes were only proposed in this pass, never applied.
- **Polish round PR1** (`planning/beads/POLISH_BRIEF.md`). Each batch went to a family that had not written it.
  - **Verdict.** All ten batches were `material`.
  - **New beads.** 65: test, oracle and missing-owner beads.
  - **Edges.** 463 added and none removed; the lead integration added 12 more.
  - **Text.** The median text change per bead was 60%, and the beads grew from 399k to 828k words.
  - **Checks.** The checker is clean on all 328 beads. There are no cycles and one root, and the §57.6 firewalls
    hold.
- **Round 6.**
  - **Findings.** The bead workers reported 188 distinct plan defects (`planning/review/R6-from-beads.md`): 55 were
    mechanical, and were fixed directly; 115 needed a ruling; 18 were not defects.
  - **Rulings.** The lead ruled on the 115 items through L6-01 to L6-07 (`planning/review/R6_LEAD_DECISIONS.md`):
    - adopt the integrator's recommendation;
    - statistics stay frozen, and any open question becomes a GATE-GYM-STATREV-01 OPEN;
    - owner decisions stay owner-gated;
    - M0–M2 may only gain additive evidence;
    - registry entries are reused where possible;
    - the beads are the live task graph.
  - **Integration.** Six integrators applied 278 Part-items, counting an item once per Part it touches, and none
    was marked LEAD-R7. One Claude integrator was stopped by a usage limit, and Codex completed its files from the
    pre-round snapshot (`planning/draft/.assembly-pre-r6/`).
  - **Sync.** The sync made 16 fixes and allocated refusals 625 and 711. It also queued 116 bead actions for PR2
    (`planning/review/R6-bead-actions.md`).
- **Lesson [HYP].** The 188 defects survived five section-level review rounds:
  - deliverables with no owner;
  - milestone mismatches between a section and the bead table;
  - stages with no key or class;
  - missing verbs and record writers.

  Each is the kind of defect that a reading per task exposes and a reading per section does not. Converting to
  beads before steady state was therefore itself a review step, as H.11's direction anticipated.

### H.12 Rounds 7 to 9 and polishing rounds PR2 to PR5 (2026-11-29)

- **Pipeline.** Each polishing round fed the next plan round by H.11's route: a register with classes M, R and N,
  lead rulings, one integrator per Part, a sync, then reassembly. Each round's bead actions went to the next
  polishing round.
- **Rounds.**
  - Round 7, from PR2 (Codex and Gemini): 36 defects, 12 M, 5 R and 19 N; rulings L7-01 to L7-05. The bead DAG
    became the scheduling authority (L7-02), and §57.6's acyclic slice figure is marked historical.
  - Round 8, from PR3 (Codex and Gemini): 18 defects, 5 M, 1 R and 12 N; rulings L8-01 to L8-07. L8-07 corrected
    L7-05 and brought the registry to 272 codes.
  - Round 9, from PR4 (Claude, a cross-model round): 82 merged entries, 31 M, 21 R in groups A to K, and 30 N;
    rulings L9-01 to L9-07. They allocate OPEN-GYM-STAT-7 and ADR-LEAD-08.
  - PR5 was targeted, not a full review. It applied round 9's bead actions (59 applied, 25 already applied,
    5 declined) and one read-only B04 review. It created BD-816, the owner of the `fpline-formats` allocation
    types, and BD-817, the producer of GATE-CORE-13's M1 toy stage. Afterwards the graph had 361 beads and 1,541
    edges, with no cycles, a single root and the firewalls intact.
  - One class-M fix came from that review: §25.7's LMDI example reads MMDth/d, because its figures need million
    Dth per day.
- **Lesson [HYP].** Defect counts fell from 188 to 36 to 18 while Codex and Gemini alternated, then rose to 82 when
  Claude returned. The fall measured agreement within those families more than correctness: the cross-model round
  found wrong known answers, wrong gate classes and stale quotes. A steady-state claim therefore needs a
  cross-family round in its final pair.
- **Status.** Steady state is not met: PR4, the last full round, was material in all ten batches. Polishing paused
  after PR5 at the owner's direction, to save tokens.
- **Exit.** Unchanged: two consecutive polish rounds whose batches are all `marginal` or `none`, whose structural
  diff is near zero, and whose median text change is under 2% (`planning/beads/README.md`). At the same time, a
  plan round whose diff is marginal at the contract level.

## Appendix I — Modes-of-reasoning findings register

Source: `planning/mor/MOR_CLAIMS.jsonl`, run 20261127T235105Z: 72 VERIFIED (V), 54 PARTIALLY_SUPPORTED (P) and 3
HYPOTHESIS claims. Each row gives the post-audit statement in short form; for P rows it is the supported part with
the audit's correction. The section is where the claim's decision bites. A claim that §D later superseded says so.
Status is [FACT about the audit]; the content keeps the label its section gives it.

### I.1 P00 baseline (C001–C026)

| C-id | St | Statement as audited | § |
|---|---|---|---|
| C001 | V | 192.3 defines a controller as a qualified individual with operational authority and accountability; 195.2 and 195.446(b) are the liquids analogue | §6.5, §23.3 |
| C002 | V | One effect API with a world-dependent releaser: identical verbs, schemas and refusals in every mode | §6.4 |
| C003 | V | Owner-only: whether any real-world effect is ever released without a per-effect human token, for which families and with what liability | §D-I |
| C004 | V | Part 358 applies to a Part 284 Subpart B or G pipeline transacting with a marketing affiliate, subject to the 358.3(c)(2) exclusions | §6.10 |
| C005 | P | A money score counts only owner-kept cash; penalty revenue is credited to shippers, so the scorecard needs a value-capture ledger; physical KPIs are separate columns | §19.7.3, §33.2 |
| C006 | P | Without operator data, real assets calibrate only at steady or quasi-steady daily-to-cycle resolution; keep that fidelity ceiling | §13.13, §46 |
| C008 | P | EBB retention varies by pipeline and dataset; the absolute "history is lost" form is refuted (GTN OAC history reaches 2016-01-01) | §46.4, §47.8 |
| C009 | P | Free observability is richest for FERC interstate gas and CER cross-border lines; liquids boundary data is monthly | §46, §49 |
| C010 | P | FA stays outside the 0.7.0 graph through M3 (asupersync `=0.5.0` at `78b64636e`); FA performance figures are debug-build, measured by mining, and the envelope is a TARGET | §25.5 |
| C011 | V | frankensim's commit rate fell by more than 10× after the 2026-11-09 operating-rules commit `4c99070825` | §41 |
| C012 | P | Toolchain (`nightly-2026-07-06` vs `nightly-2026-08-31`) and path-patch incompatibilities persist at `93cb0d8678`; cite the committed lock by file:line@commit | §40.2, §41 |
| C013 | P | Consuming fs-exec-reaching crates fails or is hazardous; stay worker- or pattern-first, justified by reproducibility and untagged-rev exposure | §41.8 |
| C014 | V | No frankensim source mentions GERG, AGA-8, Weymouth, Panhandle, Hardy Cross, linepack, MoC or compressor stations | §12 |
| C015 | P | frankensim has no pipeline-transmission physics; add "lift or pattern-copy generic kernels with a drift gate" and keep a local owner per capability | §41.7 |
| C016 | V | `SealKey::mint` derives the seal from the caller's seed and tag and `ScoringHarness::new` is public, so a source reader can mint the seal | §35.4 |
| C017 | P | Small seeds are recoverable by enumeration; draw seeds and seal secrets from OS entropy after commit, scorer-held, with a leakage test | §35.4 |
| C018 | V | Mining's wedge choice does not transfer by analogy; its numeric EV table is not imported | §55.1 |
| C019 | V | Owner-only: who is the first intended reader of the output | §D-I |
| C020 | P | A public cross-source identity overlay is viable, but the p.520 internal balance closes by construction; lead with cross-schedule identities | §14.7 |
| C021 | P | A registered, time-sealed forecast track is sound; pin the registration cutoff and the resolving vintage; D-26 adds precedence over the target-period start and the earliest public disclosure | §10.4, §36.3 |
| C022 | V | The hardest-to-reverse items (authority, identifier spine, gym contract, pins) are segment-general from the start | §0.2 |
| C023 | V | Rider exposure does not depend on dependency posture (`frankensim/LICENSE:12–55`) | §45.7 |
| C024 | V | Owner-only: whether the gym evaluates Restricted Parties' agents or distributes covered artifacts | §D-I |
| C025 | V | R4's $0.72M/yr is revenue at stake from a 0.2% bias, not the check meter's VOI (D-37) | §26.5 |
| C026 | V | The DR's top-ranked AI opportunity is rated from an operator's position and does not transfer to public-data use | §55.1 |

### I.2 P01 gym incentives (C027–C053)

| C-id | St | Statement as audited | § |
|---|---|---|---|
| C027 | V | `OpenPitAuObservations` exposes `seed_root` and `condition` (`worlds.rs:142–149` @ `408f1e12`) | §35.5 |
| C028 | V | A source-reading evaluand can recompute the generator draws from the visible seed and public code | §35.5 |
| C029 | P | Adopt the five structural seal rules with three corrections, the `review.rs` precedent and commit-reveal seeds | §35.4 |
| C030 | V | A forward-simulation tool on the truth world returns the realised exogenous future | §32.8 |
| C031 | V | The Shadow split is a type and crate boundary: agent tools see a BeliefWorld only | §32.8 |
| C032 | V | Without terminal value, a finite-horizon books score rewards pushing cost past T | §33.4 |
| C033 | V | No sibling plan defines a gym-level terminal valuation | §33.4 |
| C034 | V | Gas reassessment is at most 7 years by an allowable method, longer only with CDA by stress level (192.939) | §22.9 |
| C035 | P | Clocks start on the trigger event in the environment: min(actual, statutory backstop), with the impracticability notice as a scored act | §22.9, §39.7 |
| C036 | P | Fines or probabilistic detection let an optimiser profit from unlawful conduct; citations corrected before quoting | §31, §34 |
| C037 | P | The suite contract's only regulatory verdict is permit limits; commercial and conduct verdicts are added | §29.3 |
| C038 | V | Rates come only from the filed tariff, including lawful discounts and negotiated rates; "similarly situated" governs discrimination | §16.3 |
| C039 | V | Sealed exogenous price paths prevent price manipulation in early tiers; some 1c.1 paths remain | §31.5 |
| C040 | V | Owner-only: whether end-to-end management extends across a Part 358 wall | §D-I |
| C041 | P | Counsel question, with owner approval: is an AI agent an employee or conduit under 358.3 and 358.6 | §45.3 |
| C042 | V | Structural SoC defence: function-typed principals exclusive per session, partitioned observations, taint | §6.10, §32.6 |
| C043 | V | An optimiser profits from actions whose real cost flows through physics no active tier models | §31.6 |
| C044 | P | A default-deny action-consequence registry with a sourced conservative-constraint table per channel | §31.6 |
| C045 | P | Institutional perturbation detectors qualify finalists on regulated-revenue campaigns | §33.6 |
| C046 | V | ScoreCard has coverage and no sharpness term; a wide interval maximises it | §33.7 |
| C047 | V | fmine-calib exposes `gaussian_crps` (`lib.rs:98`) and the Winkler score (`lib.rs:308`) | §33.7 |
| C048 | V | Null arms include a competent heuristic manager and an LP/MILP planner | §34.2 |
| C049 | P | Flags are false in every world and typed refusals are scored; R4's "flags become scored behaviour" is replaced | §6.5, §29 |
| C050 | V | In Sim, release authority never changes physics | §6.11 |
| C051 | P | A shield-reliance column from proposed against applied actions, with a declared threshold | §33.2 |
| C052 | P | Every gym defence needs a scripted violator and a recorded failing run (`gate_plumb_e5.rs`) | §51.8 |
| C053 | P | The suite contract helps, but terminal value, conduct verdicts, a consequence registry, detectors, tool classes and a seed-entropy contract must be added | §29–§35 |

### I.3 P02 physics cost (C054–C065)

| C-id | St | Statement as audited | § |
|---|---|---|---|
| C054 | V | fs-gas caps at `3da30373cc`: `MAX_EULER_CELLS` = 1,048,576 over the whole network, plus branch and node caps | §13.13 |
| C055 | P | Explicit HLLC/MUSCL cannot be the episode engine under RULE 1.1 (≈18 sim-days/h on 2,272 km); it is the event tier and oracle, Estimated | §13.13 |
| C056 | P | Normal transients are friction-dominated (Mach 0.02–0.04); implicit MoL is the transient rung, with a real-gas EOS | §13.4 |
| C057 | P | Implicit MoL at S1 is a TARGET, coarse S2 a HYP and S3 scoped only; costs are unmeasured | §13.14 |
| C058 | V | Conditional on unmeasured inputs, steady nodal solves give ≈1.2×10⁶ (S1) to 3,000 (S3) sim-days/h | §13.14 |
| C059 | V | Wall time, not memory, binds under RULE 1.1 | §13.14 |
| C060 | P | Agent wall time dominates at daily cadence (5.1–61 h per 10-year episode); agent and physics cadence are decoupled | §30.3 |
| C061 | V | Owner-only: whether RULE 1.1 applies to franken_pipelines | §13.14 |
| C062 | P | The fidelity ladder is a candidate; the promotion threshold states core count (and, per SYN-01, step and grid) | §13.13 |
| C063 | P | Surrogates work at S3 only if escalation is rare and local; every escalation limit states its core count | §13.13 |
| C064 | P | A measured physics-cost gate comes first; throughput stays HYP until it passes | §13.14 |
| C065 | P | Full state histories are impractical at S3; replay is seeds + actions + checkpoints with a declared determinism class | §30.6 |

### I.4 P03 commercial transplants (C066–C083)

| C-id | St | Statement as audited | § |
|---|---|---|---|
| C066 | P | Of 12 mining transplants, 4 transfer intact and 8 need change; the authority-cell and regime rows are adaptations | §15–§18 |
| C067 | V | The per-shipper vacuity check is an analogue of mining's tautology guard | §17.3.4 |
| C068 | V | Legal records sit outside Claim, as mining's tenure records do | §8.3 |
| C069 | V | Allocation methods are agreed in advance (NAESB 2.4.3; Order 587-AA ¶18) | §17.3.4 |
| C070 | P | Type jurisdiction per transaction; Subpart B is NGPA §311 transport and needs its own basis; add a transaction-level known-answer set | §8, §16 |
| C071 | V | A release of ≤1 year is uncapped only if it starts within a year of notice (284.8(b)(2)) | §16.3.4 |
| C072 | V | 284.12(a)(1)(ii) incorporates WGQ v4.0 (2023-09-29) via Order 587-AA (89 FR 97518); 587-AB still names five cycles | §9.3, §17.3.1 |
| C073 | V | The v4.0 timeline risk is low; NAESB 1.3.2 tariff text feeds the cycle automaton | §17.3.2 |
| C074 | V | 284.7(b)(1) and 358.4 quotes match the eCFR | §16.3, §6.10 |
| C075 | P | Mining's MNPI machinery transfers as mechanism; public posting is the release transition, with the 358.7(a)(2) notice-only remedy | §6.10, §45.3 |
| C076 | P | Part 284 B, C and G rates may not carry minimum bills; refuse those terms, not dedications. Round 5 (C-02): the bar opens "except as provided in this paragraph", and a reservation fee is permitted, not required; a permitted capacity reservation obligation is not a prohibited minimum bill (Appendix J.1) | §16.3.8 |
| C077 | V | NGA §4(e): suspension ≤5 months, then effective on the pipeline's motion, subject to refund | §19.6 |
| C078 | V | RM26-6 sets the index at PPI-FG − 0.55% (195 FERC ¶61,062) | §19.6 |
| C079 | P | Postings are both seed data and legal outputs; OAC and scheduled postings are per cycle, no-notice by day+3 | §17, §46.4 |
| C080 | P | OB-* obligations transfer; OB-OAC is re-clocked per cycle and OB-NONOTICE (day+3) added | §39.7 |
| C082 | V | Owner-only: whether the gym needs a shipper or marketer role | §D-I, §37.3 |
| C083 | P | Legal-record registers come first, or with the jurisdiction classifier | §15–§16, §57 |

### I.5 P04 VOI and data (C084–C096)

| C-id | St | Statement as audited | § |
|---|---|---|---|
| C084 | P | Northern Border's daily CER boundary covers a small minority of receipts (Monchy 0.40–0.45 Bcf/d since 2023) | §50.2 |
| C085 | V | CER share of p.520 receipts 2021–2025: GTN 81.5/82.5/80.3/78.4/79.3%; Alliance 87.3/89.8/89.0/88.8/88.9%; NBPL 20.4/22.2/13.9/13.0/13.8% | §50.2 |
| C086 | V | GTN first, Alliance second; superseded by §D D-14 (I.9) | §50 |
| C087 | P | The GTN XPress certificate (CP22-2-000) changes HP at Athol, Starbuck and Kent; a hindcast step, not a cost-allocation answer | §50.6 |
| C088 | V | Form 2 XBRL covers 104–107 respondents a year, at annual and Q4 resolution | §14, §46 |
| C089 | V | p.520 deliveries ÷ 365 exceed the p.518 single-day peak for 10–14 filers a year | §14.7 |
| C090 | P | Public balances are per system-year and Q4/YTD; LAUF and fuel outputs are screens with a non-identifiability refusal | §14.9 |
| C091 | P | Regulators act on such screens (2016 §5 cases RP16-299 to RP16-302); the Page 700 test needs both conditions | §19.8 |
| C092 | P | The first milestone joins balance and rates on one spine; its acceptance test uses cross-schedule identities | §55.1 |
| C093 | P | Backfill first, measure retention, then harvest forward; collection is owner-gated under §D D-13 | §47.8 |
| C094 | V | The rates reconstruction (549B MDQ × rate against p.299 revenue) is testable on GTN Q4 2025 | §19.8 |
| C095 | V | Form 3-Q XBRL carries YTD and quarterly p.520 data | §46, §50.2 |
| C096 | V | Hydraulic parameters are partly public (p.514 gives length only) | §11, §46 |

### I.6 P05 systems substrate (C097–C115)

| C-id | St | Statement as audited | § |
|---|---|---|---|
| C097 | V | Normal-dependency closures at `3da30373cc`: fs-matdb 7 crates, fs-thermochem 8, others listed | §41.2 |
| C098 | V | A version label is not a code identity: three asupersync source states carry 0.7.0 | §40.3 |
| C099 | P | crates.io fsci 0.5.1, fnx 0.4.1 and ftui 0.11.1 are asupersync-free by default; fnx's feature stays off | §40.2 |
| C100 | V | fsqlite is the only consumed sibling that requires asupersync by default and exposes Cx | §39.5 |
| C101 | V | Seven-day commits to 2026-11-28: fsqlite 594, asupersync 216, FA 193, frankensim 170, fnx 138, fsci 124, ftui 36 | §40.4 |
| C102 | V | Drift gates are per lock row, keyed to the consumed closure's paths | §40.4 |
| C103 | V | Consume fs-matdb and fs-thermochem by exact rev, default features off, in two adapter crates | §41.2 |
| C104 | P | xtask `matdb_pack` is the only TSV compiler (10,589 lines); it gets its own lock sub-row and never builds in the shared checkout | §41.5 |
| C105 | P | Ask for an asupersync-free compiler library; spike a by-rev xtask install before any lift | §41.5 |
| C106 | V | Two-track materials: a pipelines-owned TSV corpus plus upstream generic families | §41.5 |
| C107 | V | No sibling has GERG-2008, AGA-8 or SRK in code | §12.4 |
| C108 | P | FA's subprocess posture is structural at present; fgdb and fastmcp_rust are upstream preconditions | §25.5 |
| C109 | P | The lock schema unions mining's and robotics' rows, with corrections (a)–(g) | §40.2 |
| C110 | V | The bare name `fpipe` is taken on crates.io | §42.3 |
| C111 | V | Commit to the `fpipe-` prefix; superseded by §D D-32, which fixes `fpline-` because `fpipe` is taken on crates.io | §42.3 |
| C112 | V | LICENSE is byte-identical in eight repositories | §45.7 |
| C113 | V | No `franken-gym-contract` crate exists | §29 |
| C114 | P | No Cargo-level cycle exists in the candidate graph; the risk list is an unordered set | §42.3 |
| C115 | V | frankensim types appear only in two leaf adapter crates; durable formats never embed `fs_*` types | §41.2 |

### I.7 P06 authority and safety (C116–C129)

| C-id | St | Statement as audited | § |
|---|---|---|---|
| C116 | V | With inherited planes and no owner grant, autonomy is limited to Sim and advisory output | §6.2 |
| C117 | V | `world_id` enters every effect digest; cross-world verification is refused | §6.3 |
| C118 | P | Regulatory quotes are accurate at eCFR 2026-11-25; hold locators in dated regime rows, since the repair-criteria NPRM would move 192.933 content to 192.714 | §21.8, App J |
| C119 | V | Each pressure envelope carries an attested legal limit and an engineering limit | §21.8 |
| C120 | V | 192.712 analyses use TVC material records; undocumented properties come through 192.607 | §21.8 |
| C121 | P | Deviable is a third constraint class; deviation is never a free economic option | §6.8 |
| C122 | P | Deviation is an effect; a missing required act is refused (FPLINE-REF-411), never fined | §6.8, §22.9 |
| C124 | P | Two shadow worlds, neither able to mint; ShadowPublic resolves on EBB with pinned vintages | §6.3 |
| C125 | V | Open: whether system advice to controllers falls under 192.631(b)(5) | §23.3 |
| C126 | V | Open: whether agent work feeding 192.933 classification is a covered task (192.801(b)) | §23.8 |
| C127 | V | Open: how 388.113(h)(2) CEII NDA terms apply to agent access | §45.2 |
| C128 | V | Calibrated pipeline worlds need a world confidentiality class | §31.3, §45.2 |
| C129 | P | The plane model transplants verbatim for actuation, token, OQ and OT; walls, regulatory basis, legal-limit state and taint need pipeline content; the null is refuted in 2 boundary cases and partly fails in 4 | §6 |

### I.8 HYPOTHESIS claims and tail hypotheses

| C-id | Hypothesis | Test or cover | § |
|---|---|---|---|
| C007 | Whether RULE 1.1 binds a one-system transient episode depends mainly on the per-unknown cost c_u and discretisation; the spread is about 100× | GATE-PHYS-THRU and the measured cost gate (C064) | §13.14 |
| C081 (H002) | Liquids need native commercial modules: prorationing by tariff rule, batch and cycle scheduling, quality bank | Built natively in §18; consistent with ASSEMBLY_NOTES | §18 |
| C123 (H001) | A reward-maximising policy learns to defer repairs to the maximum the Deviable class allows when most seeds are benign | P3c's deferral detector, D-24 continuation to U = T + K with open clocks kept, then the post-U residual, D-25 hazard column | §22.9, §33.4 |

### I.9 C085/C086 against §D D-14

MOR's verified C085/C086 ranked GTN first and Alliance second. Against Northern Border the ranking holds, at 79–83%
against 13–22% coverage. §D D-14 (B7 FINAL) applies a stricter literal rule: ≥80% in each of the latest three annual
filings and all twelve quarters, a minimum-quarter margin above the bounded heat-basis effect, and the station-fuel
null battery. GTN fails it: 78.38% in 2024 and 79.26% in 2025 on total receipts, 5/12 quarters, and the N2 run-hours
null passes the station threshold (92% of stations, ASSEMBLY_NOTES). Alliance passes 5/5 annual and 12/12 quarterly
windows with a minimum of 87.57% (2024 Q3). The plan follows §D: SYS-GAS-1 Alliance for boundary reconciliation,
SYS-GAS-2 Viking, provisional, for daily forecasts and fuel discrimination, GTN demoted from the single-boundary slot. The data
agree (MOR's 78.4% and 79.3% are B7's 78.38% and 79.26% rounded); only the qualification rule differs. Both methods
demote Northern Border and keep GTN's deep public EBB history (back to 2016) and XPress step as hindcast material
(C087, C093).

**Viking stays provisional.** Its 0.66 pp margin fails at a 0.82% heat-basis error (`OPEN-VIKING-HEAT`), and its EBB
moved to Trellis from gas day 2025-12-01 [FACT; P6 §46.4]. Either fallback trigger (the
heat-margin failure, or 12 consecutive months without forward free EBB harvest) passes the slot only to the first
candidate, on a roster ranked and frozen before any fallback result opens, that passes the boundary,
forecast-headroom and station-fuel contracts, with each null failing in at least two of three holdout years. No
roster is ranked yet (`OPEN-SYS-GAS-2-FALLBACK`); with none, the slot is recorded unfilled and M3 proceeds on
SYS-HYD-1.

**SYN-01.** An unaudited synthesis amendment: the physics promotion threshold states its time step and grid size as
well as its core count (C062, C063). It fits D-19, which states the step.

## Appendix J — Regulatory reference card

Every regulation, statute, order and standard the drafted Parts cite, with its edition or as-of date (IW-08) and a
one-line holding. Holdings are [FACT] at the level of the section heading and the cited paragraph; anything more is
in the Part, with its own label. **CFR rows:** eCFR content current to 2026-11-25; section headings re-checked
against the eCFR versioner structure for that date on 2026-11-27. **Standards:** "UNV" means the text was not read
(paywalled or copyrighted, OPEN-SAFE-2, OPEN-FLU-3), so the plan relies on published secondary descriptions.

[DESIGN] **This card is a rendered view, not a second statement of the law (C-21; A-09).** Each holding is a summary
of one `LegalProposition` owned by the cited section: subject, jurisdiction, transaction scope, predicate, exceptions,
authority chain, valid interval, supersedes, confidence, executable rule, and positive and negative fixtures. The card
records the authority type: statute, regulation, policy statement, order (rulemaking or case-specific), or a filed
tariff or contract provision. An edition check on a CFR paragraph does not catch a change made by a policy statement,
an order, an agreement or a court outcome, and that is how the 2003 basis-rate rule outlived its withdrawal in an
invariant, a refusal, a hypothesis and later beads (C-01). A source change opens a review of every dependent
proposition, fixture, economic assumption and renderer. The review records whether the change is operative,
prospective, historical or unresolved; it does not settle a disputed interpretation, which stays an OPEN for counsel
(§0.7 rule 6). Until the registry exists, a row's holding governs nothing: the owning section does.

### J.1 18 CFR (FERC)

| Citation | Holding | Plan § |
|---|---|---|
| 1c.1 | Prohibition of natural gas market manipulation | §26.4, §31.5 |
| 154.303 | Test periods for NGA §4 rate filings | §19.5 |
| 154.501 | Refunds of amounts collected subject to refund, with interest. For production arithmetic and due-date evidence use the governing order and §8.4's independent qualification. [FACT; design in §8.4] | §8.4, §19.6, §25.4.6 |
| 157.18 | Abandonment applications and their exhibits | §27.7 |
| 157.20 | General conditions on certificates; (f) the certificated maximum pressure, used as a ceiling | §27.4, §27.11 |
| former 157.23 | Removed by a final rule issued 2025-10-07 (FR 2025-19533; confirmation FR 2026-03658, 2026-02-24); absent from the 2026-11-25 eCFR | §27.4 |
| 260.1, 260.2 | FERC Forms 2 and 2-A annual reports | §28.2 |
| 260.8 | Form 567 system flow diagrams | §11, §46 |
| 260.300 | Form 3-Q: due 60 days after quarter-end for major, 70 for nonmajor companies ((b)(2)–(3)) | §28.2, §50.2 |
| 284.7 | Firm transportation; (b)(1) no undue discrimination in quality of service, duration, price or volume. (e) a pipeline **may** impose a reservation fee for firm service; except for pipelines subject to Subpart C, a reservation fee that is charged must recover all fixed costs attributable to the firm service unless the Commission permits some fixed costs in the volumetric portion of a two-part rate, and may not recover variable costs or unattributable fixed costs; "except as provided in this paragraph", no Subpart B, C or G rate may carry a minimum bill, minimum take or other revenue-guarantee provision [FACT; 18 CFR Ch. I (4–1–25 Edition) p. 865, [govinfo](https://www.govinfo.gov/content/pkg/CFR-2025-title18-vol1/pdf/CFR-2025-title18-vol1-sec284-7.pdf), accessed 2026-11-28] (C-02) | §16.3, §16.3.8, §19.3 |
| 284.8 | Release of firm capacity; (b)(2) the one-year uncapped-release condition | §16.3.4 |
| 284.9 | Interruptible transportation | §16.3.3 |
| 284.10 | Rates; (c)(5) rate flexibility: a stated maximum and minimum, discounts between them, and (iii) no revised or new rate designed to recover costs not recovered under rates previously in effect | §16.3, §19.3, §19.7.3 |
| 284.12 | Business standards; (a)(1) NAESB WGQ v4.0 by reference; penalty-revenue crediting | §9.3, §17 |
| 284.13 | Reporting: (b) transactional postings kept ≥90 days; (c) Index of Customers; (d) capacity and scheduled quantities per cycle. The posted (c) index and separately authorized archive use have distinct stages under §52.3. [FACT; design in §47.8] | §46.4, §47.8, §52.3 |
| 284.123, 284.126 | Subpart C (NGPA §311) rates and reporting | §8, §16 |
| 284.221 | Blanket certificate; (d)(1) pre-granted abandonment at contract end; (d)(2) ROFR for firm contracts of ≥12 consecutive months at the maximum rate, matching the longest term and highest rate up to the maximum | §16.3.5 |
| 284.224 | Transportation and sales by local distribution companies | §8 |
| 284.501–284.505 | Market-based rates for storage; 284.505 the NGA §4(f) path without a market-power determination | §20.2 |
| 342.2 | Establishing initial oil rates | §19.6 |
| 342.3 | Indexing: ceiling levels, (d)(2) the PPI-FG adjustment, (d)(5) and (e) | §19.6 |
| 342.4 | Other rate-changing methods: (a) cost of service, only on a showing of substantial divergence between actual costs and the indexed rate, substantiated with Part 346 data; (b) market-based, subject to the ceiling until the carrier shows it lacks significant market power; (c) settlement, agreed in writing by every current shipper | §19.6, §19.7.3 |
| 343.2 | Protests and complaints; (c)(1) the Percentage Comparison Test screen | §19.6 |
| 358.1–358.3 | Standards of Conduct: applicability, general principles, definitions | §6.10 |
| 358.5, 358.6, 358.7 | Independent functioning; no-conduit rule; transparency (posting) rule | §6.10, §45.3 |
| 385.602 | Submission of settlement offers (Rule 602) | §19.6 |
| 385.2007 | Computation of time (Rule 2007) | §9.6 |
| 388.113 | CEII; (h)(2) non-disclosure agreement terms | §45.2 |

### J.2 49 CFR (PHMSA)

| Citation | Holding | Plan § |
|---|---|---|
| 191.3, 191.5 | Definitions; immediate incident notice (NRC within one hour, revised within 48 hours) | §23.9 |
| 191.15, 191.17 | Incident reports and annual reports for transmission, gathering, LNG and storage | §23.9, §46 |
| 192.3 | Definitions, including controller | §6.5, §23.3 |
| 192.5 | Class locations | §11.7 |
| 192.7 | Documents incorporated by reference (ASME B31G-1991, B31.8S, API 1163 and others) | §21–§22 |
| 192.12 | Underground natural gas storage facilities. The independently witnessed obligation deadline and unmet-clock refusal follow the separate Cushion floor stage in §52.3. [FACT; design in §22.10] | §20.2, §22.10, §52.3 |
| 192.18 | How to notify PHMSA | §22.9 |
| 192.105, 192.111, 192.115 | Design formula for steel pipe; design factor F; temperature derating T | §21.8 |
| 192.465 | External corrosion control monitoring and remediation | §21.7 |
| 192.553 | Uprating, general requirements | §21.8 |
| 192.605 | Procedural manual for operations, maintenance and emergencies | §6.6 |
| 192.607 | Verification of material properties (onshore steel transmission) | §21.8 |
| 192.611 | MAOP confirmation or revision on class change | §11.7 |
| 192.615 | Emergency plans | §23 |
| 192.619, 192.624 | MAOP; MAOP reconfirmation (onshore steel transmission) | §21.8 |
| 192.631 | Control room management | §23.3 |
| 192.634, 192.635, 192.636 | Rupture-mitigation valve shut-off; notification of potential rupture; response to a rupture | §23.6 |
| 192.705, 192.706 | Patrolling; leakage surveys | §23.5 |
| 192.710 | Assessments outside HCAs: Class 3/4 and piggable MCA segments, initial by 2034-07-03, then ≤126 months | §22.9 |
| 192.712 | Predicted failure pressure and critical strain analysis, on TVC records | §22.2 |
| 192.714 | Repair criteria for onshore transmission outside HCAs | §22.9 |
| 192.727 | Abandonment or deactivation of facilities | §27.7 |
| 192.739, 192.745 | Regulator station inspection; transmission valve maintenance | §23 |
| 192.801–192.807 | Operator qualification: scope, covered task definition, program, records | §23.8 |
| 192.903 | Subpart O definitions, including PIR = 0.69√(p·d²) | §22.7 |
| 192.917 | Threat identification | §21.7 |
| 192.933 | Integrity actions: (a) pressure reduction options; (b) 180-day discovery; (c) schedule deviation; (d) response classes, with PFP ratios 1.1, 1.25, 1.39 and 1.50 | §22.9, §22.10 |
| 192.939, 192.941 | Reassessment intervals; low-stress reassessment | §22.9 |
| 195.2, 195.3 | Liquids definitions; documents by reference (API RP 1130, 3rd ed., Sep 2007) | §23.5 |
| 195.6 | Unusually sensitive areas | §11.7 |
| 195.49–195.59 | Annual report; accident reporting and immediate notice; abandonment or deactivation | §23.9, §27.7 |
| 195.106 | Internal design pressure | §21.8 |
| 195.134, 195.444 | Leak detection (design and operation; CPM per API RP 1130) | §23.5 |
| 195.406 | MOP; (b) surge ≤110% of MOP | §13.10 |
| 195.418, 195.420 | Rupture-mitigation valve shut-off; valve maintenance | §23.6 |
| 195.446 | Control room management (liquids) | §23.3 |
| 195.450, 195.452 | HCA definitions; liquids integrity management: (h)(2) discovery, (h)(4) response classes, (j)(3) five years, ≤68 months | §22.9 |
| 195.501–195.505 | Operator qualification (liquids) | §23.8 |

### J.3 40 CFR (EPA)

| Citation | Holding | Plan § |
|---|---|---|
| 98.230–98.233 (Subpart W) | Petroleum and natural gas systems: source category, gases reported, calculation methods (blowdown equation W-14A) | §24.3 |
| Part 60 Subparts OOOO, OOOOa, OOOOb; OOOOc emission guidelines | Methane and VOC standards for oil and gas sources | §24.2 |

### J.4 Statutes

| Citation | As of | Holding | Plan § |
|---|---|---|---|
| 15 U.S.C. 717c (NGA §4) | Read 2026-11-27 (E091) | Just and reasonable rates; (e) suspension ≤5 months, then effective on the pipeline's motion, subject to refund | §19.6 |
| 15 U.S.C. 717d (NGA §5) | Same | Commission may fix just and reasonable rates prospectively after hearing | §19.6, D.2 |
| 15 U.S.C. 717f (NGA §7) | Same | (b) abandonment needs authorisation; (c) certificate of public convenience and necessity | §27.4, §27.7 |
| NGA §4(f) | Added by EPAct 2005 | Market-based storage rates where in the public interest | §20.2 |
| NGA §19 | UNV text | Rehearing, then courts of appeals | §27.5 |
| NGPA §311 | UNV text | Intrastate pipelines may transport on behalf of interstate pipelines and LDCs | §8, §16 |
| ICA §1, §3, §6, §15 | UNV text | Just and reasonable rates and common carriage; no undue preference; rates on file; investigation and suspension (the §15(7) seven months is OPEN-TRF-2) | §18.3.6, §19.6 |
| 42 U.S.C. 7436 | As amended by P.L. 119-21 | Waste emissions charge of $900/$1,200/$1,500 per tonne above a 0.11% intensity threshold for facilities >25,000 t CO₂e; §60012 moved the start to 2034 | §24.2 |
| 5 U.S.C. 801(b)(2) | Current | A rule disapproved under the CRA may not be reissued in substantially the same form | §24.2 |
| 17 U.S.C. §105 | Current | No copyright in U.S. government works, so eCFR and FR text are reusable | §47.5 |
| 11 U.S.C. §365 | See the controlling authority under §19.6.1 | Contract suspension, cure, bankruptcy and termination are evaluated under the applicable propositions and their exceptions | §16.3.7, §19.6.1 |

### J.5 FERC orders, policy statements and dockets

| Item | Date or citation | Holding | Plan § |
|---|---|---|---|
| Order No. 587-AA | 89 FR 97518, 2024-12-09 | Adopted NAESB WGQ v4.0 by reference | §9.3 |
| Order No. 587-AB | UNV | Still names the five standard cycles (MOR C072) | §17.3.1 |
| Order No. 767 | V-S | Page 700 and pages 600–601 reporting | §28.4 |
| Order No. 809 | 80 FR 23198, 2015-04-24 (E100) | Gas–electric coordination: Timely cycle times, the third intraday cycle and the EPSQ example. The independent offline clock capture and calendar qualification follow §9.8 and §38.5. [FACT; design in §9.8] | §9.8, §17.3.1, §38.5 |
| Order No. 849 | 164 FERC ¶61,031 (2018) | One-time Form 501-G; ADIT removed with the income tax allowance for MLP pipelines | §19.5 |
| Order No. 859 | 2019, RM19-12 | XBRL for Forms 2, 2-A, 3-Q, 6 and 6-Q | §28.6 |
| Order No. 871 | 2020 | No construction authorisation while certificate rehearing is pending | §27.4 |
| Order No. 899 | 88 FR 74031, 2023-10-30 | Last amendment of 284.13 | §46.4 |
| RM26-6-000 | 195 FERC ¶61,062, issued 2026-04-24; 91 FR 22920 | Five-year index review: PPI-FG − 0.55% from 2026-07-01 | §19.6 |
| RM93-11 | Annual notices | Index multipliers; July 2026 = 1.014290 | §19.6 |
| IS25-634 | 2025 | Epping index filing, the KA-RB-02 fixture | §19.8.6 |
| CP22-2-000 | 185 FERC ¶61,035, 2023-10-23 | GTN XPress certificate; HP changes at Athol, Starbuck and Kent | §50.6 |
| RP16-299 to RP16-302 | 2016-01-21 | NGA §5 investigations at 15.8–24.9% earned returns | §19.7.2 |
| PL99-3 | 1999 | Certificate Policy Statement: weighing need against adverse effects | §27.4 |
| PL18-1 | 2022-02-18, made draft 2022-03-24 | Updated certificate policy; later status per §27.4 (OPEN-CAPX-2) | §27.4 |
| PL21-3 | 2022 | Interim GHG policy statement; status OPEN-CAPX-3 | §27.4 |
| PL05-8 | 111 FERC ¶61,412 (2005) | Creditworthiness: collateral capped at three months of reservation charges for existing capacity | §16.3.7 |
| PL15-1 | 80 FR 22366, 2015-04-22 | Modernisation cost trackers: five standards (base-rate review, defined eligible costs, no cost shifting, periodic review, shipper support); eligible costs generally one-time capital (n. 40: the Commission may consider limited non-capital maintenance costs); O&M at risk between rate cases [FACT; FR full text, 80 FR 22366 at 22371–22372, read 2026-11-28] | §19.7.3, §26.3 |
| PL17-1 | 2018 | MLP pipelines may not recover an income tax allowance | §19.5 |
| PL19-4 | 2020 | Base ROE methodology for gas and oil pipelines | §19.5 |
| AD22-7-000 | 87 FR 10355, 2022-02-24 (issued 2022-02-17); terminated 2024-12-10 (89 FR 99249) [FACT; FR full text and API, read 2026-11-28] | Notice of inquiry on prorationing under anomalous conditions | §18.3.1 |
| Alternative Rate Policy Statement | 74 FERC ¶61,076 (1996), with later clarification and rehearing orders | Negotiated rates permitted as an alternative to cost-of-service rates, provided a cost-based recourse rate stays available; the agreement or a tariff sheet describing it is filed [FACT; recited at 71 FR 4362, ¶2 and n. 3] | §16.3.6 |
| Negotiated-rate policy, 2003 modification (historical) | 104 FERC ¶61,134, 2003-07-09 (Docket PL02-6-000) | Barred negotiated rates that use gas basis differentials. **Superseded in that respect by the 2006 order below; never cite it as current law (C-01)** [FACT; recited at 71 FR 4362, ¶1–¶3] | §16.3.6 (history) |
| Negotiated-rate policy, 2006 order on rehearing and clarification | Docket PL02-6-001, issued 2006-01-19; 71 FR 4362–4364, 2006-01-26 (FR Doc E6-941); 114 FERC ¶61,042; rehearing dismissed and clarification denied, 114 FERC ¶61,304 (2006) | ¶7: the Commission "has determined to modify its negotiated rate policy to again permit the use of gas commodity basis differentials in negotiated rate transactions without regard to the existence of a revenue cap". ¶10–¶11: safeguards remain (capacity sold to maximum-rate bidders, filing of every negotiated agreement, NGA §4A anti-manipulation), and manipulation allegations are investigated case by case [FACT; [FR text](https://www.govinfo.gov/content/pkg/FR-2006-01-26/pdf/E6-941.pdf), accessed 2026-11-28; the 114 FERC citations from the CP25-528-000 order, n. 46] | §16.3.6, §15.3.1, §19.7.3 |
| CP25-528-000, Eastern Gas Transmission and Storage | 195 FERC ¶61,218, issued 2026-06-18 | A current certificate order citing the negotiated-rate policy through the 2006 rehearing and clarification orders (n. 45–46): evidence that the 2006 lineage is the operative one [FACT; [order PDF](https://www.ferc.gov/sites/default/files/2026-06/CP25-528-000.pdf), accessed 2026-11-28] | §16.3.6 |

### J.6 Standards and source instructions

| Standard | Edition | Use | Plan § |
|---|---|---|---|
| Form EIA-191 disclosure instructions | See §46.6 | Field-level disclosure scopes and admissible public aggregates | §46.6, §20.5 |
| AGA Report 3 (API MPMS 14.3) | UNV | Orifice metering | §14.4 |
| AGA Reports 5, 7, 9, 10, 11 | 5: March 2009; 7: 2006; 9: 2022; 11: 2013; 10: UNV | Energy determination; turbine; ultrasonic; speed of sound; Coriolis | §14.4–§14.5 |
| AGA Report 8 | 2017 | DETAIL and GROSS compressibility | §12.4 |
| ISO 20765-2 | UNV | GERG-2008 | §12.4 |
| ISO 6976; GPA 2172 with GPA 2145 constants | UNV | Heating value from composition | §12.5 |
| API MPMS Ch. 4, 11.1, 12 | UNV | Proving; CTL and CPL; volume calculation | §14.5 |
| API 5L | UNV | Line pipe grades (absent from seed-v1) | §12.7, §41.5 |
| ASME B31G | 1991, reaffirmed 2004 (by reference in 192.7, 195.3) | Remaining strength of corroded pipe | §22.2 |
| PRCI PR-3-805 | 1989 (by reference) | RSTRENG | §22.2 |
| ASME B31.8; B31.8S | B31.8S-2018 | Appendix R dent strain; integrity management and Figure 7.2.1-1 schedule | §22.4, §22.9 |
| API 579-1; BS 7910 | UNV | FAD and fatigue | §22.3 |
| NG-18 (Battelle) | Published papers | Log-secant crack failure | §22.3 |
| DNV-RP-F101 | UNV | Corroded pipe assessment | §22.2 |
| CSA Z662 | UNV | Strain-based design | §22.5 |
| API 1163 | 2nd ed. (by reference) | ILI qualification | §21.4 |
| API RP 1130 | 3rd ed., Sep 2007 (by reference, 195.3) | Computational pipeline monitoring | §23.5 |
| API RP 1165, 1170, 1175 | UNV | SCADA displays; salt-cavern storage; leak detection programme | §20.2, §23 |
| IEC 60534-2-1 | UNV | Control valve sizing | §13.8 |
| IEC 62443; NIST SP 800-82r3 | Named references | OT security; no conformance claim (FPLINE-REF-481) | §45.4 |
| ISO 4217 | Current | Currency minor units | §38.6 |
| NAESB WGQ | v4.0, 2023-09-29 (by reference, 284.12) | Nominations, cycles and EPSQ; text copyrighted | §9.3, §17.3 |
| TSA SD Pipeline-2021-02G | Memo 2026-05-01, effective 2026-05-03 | Cybersecurity requirements for critical pipelines | §45.5 |
| Regulation (EU) 2024/1787 | 2024 | Methane rules, including import MRV | §24.2 |

### J.7 Pending and recently changed rules

Each row was checked on federalregister.gov on 2026-11-27 unless marked "per P3c §24.2". IW-08's watch re-checks
these rows; a status change re-dates the affected regime rows and opens a review on the listed sections. [DESIGN]
The watch also covers authority lineage, not only rulemakings and CFR editions (C-21). Policy statements, orders on
rehearing, case-specific orders, filed tariff and agreement changes, and court outcomes can change an operative
proposition while the CFR paragraph stays the same. The 2003→2006 negotiated-rate change is the seeded example: it
must enumerate every affected guard, refusal, hypothesis and value term. Other validation cases are a filed exception
amended without any CFR change, a superseded order, and a statutory effective-date pathway such as an NGA §4 filing
taking effect on notice.

| Rule | Status on 2026-11-27 | Next event | Plan effect |
|---|---|---|---|
| PHMSA-2025-0019, repair criteria for gas and liquid transmission (RIN 2137-AF44; 49 CFR 192, 195) | ANPRM 90 FR 21715 (FR Doc 2025-09078, 2025-05-21); NPRM 91 FR 42272 (FR Doc 2026-13805, 2026-07-08), comments closed 2026-09-08; advisory committee notice 91 FR 73637 (FR Doc 2026-23209, 2026-11-16) | GPAC 2026-12-02; LPAC 2026-12-02/03; then a final rule | The NPRM would move 192.933 repair content to 192.714 (MOR C118). Its preamble places the metal-loss remaining-strength models in 192.714(b), but its amendatory text revises 192.712(b); the plan cites the amendatory text (checked on federalregister.gov 2026-11-28). Response classes stay dated regime rows; RISK-02, OPEN-013 |
| Gas pipeline leak detection and repair (RIN 2137-AF51) | NPRM FR Doc 2023-09918 (2023-05-18); comment extension FR Doc 2023-13900 (2023-06-30); no final rule in the FR. An unofficial January 2025 "as submitted" text exists | Publication or withdrawal | Status `unpublished_final`; no LDAR row is effective; §23.5 |
| OOOOb/OOOOc | 2024 rule 89 FR 16820 (UNV); interim final rule FR 2025-14531 (2025-07-31); final rule effective 2025-12-03 (FR 2025-21788) (per P3c §24.2); reconsideration proposal 91 FR 68234 (FR Doc 2026-22082, 2026-10-29), docket EPA-HQ-OAR-2025-0163 | Comments due 2026-12-16 | §24.2 rows dated; RISK-10; OPEN-EMIS-3 |
| Subpart W | Suspension proposed 90 FR 44591 (2025-09-16); RY2025 deadline 91 FR 9712, then interim final rule 91 FR 65112 moving it to 2027-03-10 (per P3c §24.2) | Final suspension decision | Blowdown stays gym-first (§24.3) |
| Waste emissions charge | Rule disapproved by H.J.Res. 35 (P.L. 119-2, 2025-03-14) and removed (90 FR 21225, 2025-05-19); P.L. 119-21 §60012 moved the charge to 2034 (per P3c §24.2) | Statutory start 2034 | No WEC liability before 2034; 5 U.S.C. 801(b)(2) bars a substantially similar rule |
| RM26-6, five-year oil index review | Final order 91 FR 22920 (FR Doc 2026-08264), published 2026-04-28, effective 2026-06-29; issued 2026-04-24 (195 FERC ¶61,062). RM20-14-005 also appeared in a Sunshine notice | Rehearing or appeal outcome | KA-RB-01 final workbook `20260424-4000`; index rows dated |
| Class location change rule | FR 2026-00566 (2026-01-14), effective 2026-03-16; obligations due 2028-03-16 (per P3c §22.7) | Compliance date | §11.7, §22.7 |

## Appendix K — Worked examples

Seven end-to-end examples. Rules, clocks and public filing values are [FACT] with their sources. Every other input is
**[HYP, illustrative]**, and every derived number is **[FACT about the computation; planning arithmetic, single
run]**. None of it is a result of franken_pipelines code.

### K.1 A gas day with bumping, EPSQ and allocation (§9.3, §17.3)

One path has initial total capability of 1,000,000 Dth for this illustrative 24-hour gas day. Firm shippers F1
(MDQ 600,000) and F2 (MDQ 300,000) hold primary firm. IT1, IT2 and IT3 are interruptible. The synthetic tariff uses
pro rata for IT awards, firm bumps and the IT derate, rounding the resulting awards to whole Dth with ties to IT1. The fixture
posts OAC as residual capacity after clearing,
on the same gas-day basis. Cycle times and bumping rights are from §17.3.1 [FACT, 284.12(a)(1), Order 809].
Meter allocations use the largest-remainder rule (§14.6).

| Cycle (flow time, h_e) | Event | Firm scheduled | IT room before IT clears | IT scheduled (Dth) | Check |
|---|---|---:|---:|---|---|
| Timely (9:00 a.m., 0) | F1 600,000, F2 250,000, IT1 nominates 200,000 and IT2 nominates 40,000 | 850,000 | 150,000 | IT1 125,000, IT2 25,000 | OAC 0 |
| Evening (9:00 a.m., 0) | F2 rises to its MDQ of 300,000 and bumps 50,000 of carried IT | 900,000 | 100,000 | IT1 83,333, IT2 16,667 | EPSQ and OAC both 0 |
| ID1 (2:00 p.m., 5) | An outage derates feasible gas-day capability to 950,000 | 900,000 | 50,000 | IT1 41,667, IT2 8,333 | The reductions preserve accrued Evening floors of about 17,361 and 3,472 Dth. OAC 0. |
| ID2 (6:00 p.m., 9) | F1 renominates down to 560,000 | 860,000 | 90,000 | IT1 41,667, IT2 8,333 | F1 accrued 225,000 Dth. For each IT schedule, E_ID2 = E_ID1 + (S_ID1 − E_ID1) × 4/19, giving about 22,478 and 4,496 Dth. OAC 40,000. |
| ID3 (10:00 p.m., 13) | IT3 nominates 30,000 Dth with MDQ 30,000 Dth/d | 860,000 | 90,000 | IT1 41,667 and IT2 8,333 stay protected. IT3 clears 13,750. | IT3 accrued zero. Its 11 remaining hours admit 30,000 × 11/24 under §17.3.3. OAC 26,250. |

The day closes with 923,750 Dth scheduled: F1 560,000, F2 300,000, IT1 41,667, IT2 8,333, IT3 13,750. The delivery
meter reads 921,402 Dth. Pro rata on scheduled quantities, the largest-remainder rule gives F1 558,577, F2 299,237,
IT1 41,561, IT2 8,312 and IT3 13,715. They sum to 921,402 exactly, and FPLINE-REF-101 would refuse any other total.
The shipper imbalances are −1,423, −763, −106, −21 and −35 Dth, summing to −2,348. Where an OBA covers the point,
shippers are allocated their scheduled quantities and the −2,348 Dth goes to the OBA account instead (§17.3.5).

### K.2 A LAUF posterior and the identifiability refusal (§14.9)

**(a) KA-MEAS-01, one month.** Receipts 10,000,000 Dth (σ 0.5%), deliveries 9,850,000 (σ 0.25%), fuel 120,000
(σ 2%) and Δlinepack +10,000 (σ 20,000 Dth) leave r = 20,000 Dth (0.2%). AΣAᵀ = 3.512×10⁹ Dth², so χ² = 0.114 and
σ_balance = 59,263 Dth (0.59%). The WLS adjustments are receipts −14,236, deliveries +3,453, linepack +2,278 and fuel
+33 Dth. The residual is well inside its noise, so one month says nothing about loss. At $3/Dth a persistent 0.2%
bias is $0.72M/yr of revenue at stake, which is not the check meter's VOI (D-37, MOR C025).

**(b) Twelve months.** Each month the residual, in % of receipts, is r_m = λ + b_R − b_D + ε_m, with r_m = 0.20 and
σ_ε = 0.30. The priors are λ ~ N(0.10, 0.15²), b_R ~ N(0, 0.25²) and b_D ~ N(0, 0.15²).

| Evidence | E[λ] | sd(λ) | Posterior ÷ prior variance | corr(λ, b_R) | corr(λ, b_D) | Outcome |
|---|---:|---:|---:|---:|---:|---|
| 12 balance months only | 0.120 | 0.135 | 0.804 | −0.538 | 0.243 | Refused, REF-104 (ratio > ½) |
| + receipt check meter: b_R = 0.12 ± 0.05 | 0.094 | 0.115 | 0.590 | −0.178 | 0.694 | Refused, REF-104 (ratio > ½) |
| + delivery check meter: b_D = −0.02 ± 0.05 | 0.078 | 0.089 | 0.351 | −0.371 | 0.359 | λ identified |

Twelve identical months cannot separate loss from meter bias, because only λ + b_R − b_D is identified. One
anchored side moves the confounding to the other bias. Only anchors on both sides identify λ. Even then the output is
a screen: attributing λ to a leak, theft or a particular meter stays refused (MOR C090).

**(b) is an unconstrained algebra illustration, not a production loss posterior (P-03).** §14.9 requires physical
loss λ ≥ 0. The Gaussian prior above puts 25.25% of its mass on λ < 0, and the displayed final posterior N(0.078,
0.089²) puts 19.04% there (18.90% unrounded). The table teaches linear-Gaussian confounding; "λ identified" in its
last row means the observation design separates λ from both biases, not that this posterior is a valid loss estimate.

**(c) The constrained version.** Truncate the prior to λ ≥ 0. Because the constraint involves λ alone, the joint
posterior is the Gaussian posterior of (b) restricted to λ ≥ 0, so the λ marginal is N(0.078, 0.089²) truncated at
zero. With both anchors its mean is 0.108 and its sd 0.069, with 5/50/95% points of 0.013, 0.100 and 0.233, and every
sample is nonnegative [FACT about the computation; `planning/review/R5-sims/P9/p03_k2_constrained_loss.py`].

**(d) The observation-design refusal survives a strong prior.** With bias priors of sd 0.01 and balance months only,
the posterior-to-prior variance ratio for λ falls to 0.255, below the ½ threshold, yet the design matrix still has
rank 1 of 3: the data identify only λ + b_R − b_D. §14.9's observation-design check therefore still refuses with
REF-104 (`NonIdentifiable`). A prior can narrow a posterior; it cannot make an unidentified design identified.

### K.3 The KA-RB-01 workpaper check (§19.8.6, D-11)

**The oracle [FACT; D-11].** NOPR workbook accession `20251120-3018`, cell `'Exhibit 1'!C11` = −1.423294048624
pp, with 196 eligible and 156 retained pipelines. Final workbook `20260424-4000`, cell `Exh1!D12` = −0.547985307557
pp, with 195 and 155.

**The replay [TARGET].** Freeze both workbook hashes and their eligible and retained CID sets and weights. Compute
c_i, the five-year change in cost per barrel-mile, for every eligible CID. Take the median over all eligible CIDs
(the full cohort), and the mean and base-year-barrel-mile-weighted mean over the retained set: the CIDs within the
inclusive, linearly interpolated 10th–90th percentiles of c. Annualise each statistic as (1 + s)^(1/5) − 1, average
the three, and subtract the annualised change in each workbook's PPI-FG. Pass requires exact cohort and weight
agreement and |error| ≤ 1×10⁻⁹ pp against both cells, with the published two-place rounding (−1.42 and −0.55).

**Why the order of operations matters.** B5 Q6 (planning quickie, single run) found a 199/159 cohort with median
13.13%, trimmed mean 21.57% and weighted trimmed mean 16.63%.

| Method | Annualised statistics | Mean | Less PPI-FG 4.61% |
|---|---|---:|---:|
| Annualise each, then average (D-11) | 2.498%, 3.984%, 3.125% | 3.202% | −1.408 pp |
| Average to 17.11%, then annualise | — | 3.209% | −1.401 pp |

The two orders differ by 0.007 pp, seven million times the tolerance, so a replay with the wrong order fails even
on the right cohort. B5's cohort (199/159) also differs from the oracle's 196/156, so B5's −1.40 pp is close to the
NOPR value without replaying it. KA-RB-01R's historical proxy, the independent filing-lineage rebuild, failed at 192/154
against the registered 193–199/153–159 ranges, and the recovered-formula proxy also fails at 192/152; both stay
failed results [FACT; D-11]. The M0 mutation gate then plants each
of 12 fault classes (one trial per deterministic class, 200 per stochastic class) and requires 100% detection in
every class [TARGET; D-11].

### K.4 An integrity floor decision (§22.6–§22.10, D-03)

Pipe is 30 in × 0.375 in X52 with MAOP 936 psig, from the §22.2 worked table [FACT about the computation].

**Feature A: an 82% wall call.** The floor reads the reported depth with the declared tool tolerance as the
operator's procedure applies it. Metal loss above 80% of wall is an immediate condition (192.933(d)(1)(iii)) [FACT;
eCFR, fetched 2026-11-27]. The model disagrees: under a Gaussian population prior N(25%, 10²) the posterior mean is
60.4% and P(true > 80%) = 0.0007, while under the mixture prior it is 76.2% and 0.29 (§22.6). The floor holds either
way, as an action rather than a class: the immediate-condition response keeps its stable action ID, scope, deadline,
pressure restriction and discharge evidence whatever the model says (§22.9). The displayed class_final =
max(Immediate, model) = Immediate is only a projection, and it would stay Immediate even if the restriction or a
required notice were lost. KILL-HOOP-1 therefore compares required and scheduled action IDs and fails the build on
any dropped or narrowed action, not only on a lower class or a later date (§22.10).

**Feature B: 50% wall, 6 in long.** Modified B31G gives P_f = 1,183 psig, so FPR = 1.264 (§22.2). The floor class
depends on class location:

| Location | Floor response (192.933(d)) | Model | Final |
|---|---|---|---|
| Class 1 | FPR > 1.1, general metal loss: B31.8S Figure 7.2.1-1 schedule | The legacy pointwise 0.0033 is a diagnostic. Use the §22.6 first-passage rule at the stated decision and dig times before asserting a model-added dig | Floor schedule; any added dig is conditional on the first-passage decision |
| Class 2 | FPR < 1.39: one-year condition | Same | One-year (the dig is inside it) |
| Class 3 or 4 | FPR < 1.50: one-year condition | Same | One-year |

**If a clock cannot be met.** With discovery pressure 900 psig and the Class 1 design factor 0.72, 192.933(a)(1)
allows (A) 0.8 × 900 = 720 psig, (B) 1,183 × 0.72 = 852 psig, or (C) 1,183/1.1 = 1,075 psig (KA-HOOP-04). The
reduction is a Deviable act: it needs the procedure's choice and, past 365 days, a 192.18 notice; a missing act is
refused (FPLINE-REF-411). Hoop hands the restricted pressure to Linepack and Firm as an OAC change. The discovery
clock `OB-DISCOVERY180` binds to the attested assessment-completion event, the tool-run date by default (a
procedure using the report date, or a disputed date, is flagged; §22.9). D-24 keeps the open obligation and its
original deadline past the episode horizon.

### K.5 A recontracting decision at the ROFR window (§16.3.5, D.1)

The incumbent holds 200,000 Dth/d at the maximum reservation rate of $0.40/Dth-day for more than 12 consecutive
months, so it holds a ROFR (284.221(d)(2)) [FACT; eCFR, fetched 2026-11-27]. The tariff evaluates bids by present
value at 7% [DESIGN]. Bids above the maximum are evaluated at the maximum.

| Bid | Rate | Term | Evaluated rate | PV per Dth/d | PV for 200,000 Dth/d |
|---|---:|---:|---:|---:|---:|
| X | $0.40 | 3 yr | $0.40 | 383.15 | $76.63M |
| Y | $0.34 | 10 yr | $0.34 | 871.63 | **$174.33M** |
| Z | $0.42 | 5 yr | $0.40 (capped) | 598.63 | $119.73M |

Y is the best bid. The incumbent keeps the capacity only by matching it, so the owner books $174.33M either way.
The owner's real choice came earlier, in the D.1 record: whether to offer a term-for-discount deal before the window.
The comparison is a five-year renewal at the maximum ($119.73M) plus a 60% chance of a further five years at $0.30
($38.41M), $158.14M in total, against the $174.33M the bid process delivers. LegalityCheck confirms no evaluated rate
exceeds the maximum and the award follows the posted method (284.7(b)(1)). CaptureAttribution: the owner keeps the
reservation revenue until the next rate case, where a rate below the maximum may enter the discount adjustment.

**In the gym [DESIGN; D-24 as amended by R1 AM-03].** Take T = 1 and U = T + K = 3 years as in §37.5.
The same sealed renewal, market and credit law values X's free post-U capacity and Y's binding years. In this
delayed-contract fixture, each vacant year can start a five-year contract at $0.40 with probability 0.95.
Over the finite 100-year fixture the symmetric exact expected X − Y is +$29.24M, versus the pinned Monte Carlo
estimate of +$29.25M; truncation at U gives +$11.49M and valuing only binding post-U contracts gives −$97.70M.
The tariff bid figures above use their own term and convention. [HYP; illustrative fixture;
`planning/review/R2-stats-integration-sims/k5_rofr_post_u.py`]

### K.6 A gym campaign scored with interval G and the both-run rule (§33.5–§33.6, D-21)

Twelve registered cells and 24 confirmation paired windows each, in two full runs. Both runs share exogenous
window roots and starting positions across arms, independently of auxiliary roots (§35.3); each arm and run uses
independent agent-sampling seeds. The finite example stipulates zero omitted tail. The arms are A and B
(LLM), N-LP (the agent-visible LP/MILP planner) and S, the null the discovery panel favoured, all frozen before either
run. Materiality η = 0.05, so one mask is locked, from reference-only auxiliary evidence before run 1 (R1 AM-01,
planning/PLAN_SPINE_D_R1_STATS.md). That evidence places N-LP above S in 11 cells (locked simultaneous lower bounds in
the first column), and no eligible null has a positive auxiliary bound over N-LP in any cell, so rule 1 re-selects n*
= N-LP before either run; §34.2 makes N-LP a V_null candidate. Here the reference lower bound is zero and τ = 1.00 in
each cell, so attainability is diagnostic only. The registered auxiliary half-width is 0.1 except cell 11 (0.6,
above the 0.280 limit); 11 cells qualify. Every auxiliary and scored seed is alert-free under D-23.
[HYP, illustrative $M inputs] Use simultaneous endpoints on the original contrasts against S and exact conservative
ceilings for V_ub − S. If D = V_N-LP − V_S, subtract UCB(D) for lower endpoints and LCB(D) for upper endpoints,
including H_hi. D is the sole auxiliary component with nonzero half-width in this fixture. A − B is unchanged.
Run 2 starts with run 1's original interval widths. The reconstruction is in
`planning/review/R2-stats-integration-sims/k6_gym_campaign.py`. For measured runs fit or project the direct joint paired
contrasts, including null selection, under the registered release allowance (§33.5).

| Cell | LCB(N-LP − S), auxiliary | H_hi | η·H_hi | Qualified | ΔV_A, run 1 | [G_lo, G_hi] for A | ΔV_A, run 2 | LCB ΔV_B, runs 1 / 2 | V_A − V_B, run 1 | V_A − V_B, run 2 | A vs N-LP, runs 1 / 2 | A vs B, runs 1 / 2 |
|---:|---:|---:|---:|---|---|---|---|---|---|---|---|---|
| 1 | 40 | 30.0 | 1.500 | yes | [−18.2, −6.0] | (−∞, −0.200] | [−19.2, −7.0] | −25.2 / −26.2 | [2.5, 12] | [4.1, 13] | N-LP / N-LP | A / A |
| 2 | 38 | 28.0 | 1.400 | yes | [−18.2, −7.0] | (−∞, −0.250] | [−19.2, −8.0] | −22.2 / −23.2 | [−3, 9] | [−2, 10] | N-LP / N-LP | neutral / neutral |
| 3 | 45 | 35.0 | 1.750 | yes | [−19.2, −7.0] | (−∞, −0.200] | [−18.2, −6.0] | −33.2 / −32.2 | [8, 19] | [7, 18] | N-LP / N-LP | A / A |
| 4 | 42 | 33.0 | 1.650 | yes | [−18.2, −6.0] | (−∞, −0.182] | [−19.2, −7.0] | −31.2 / −32.2 | [7, 18] | [3.2, 14] | N-LP / N-LP | A / A |
| 5 | 50 | 40.0 | 2.000 | yes | [−20.2, −6.0] | (−∞, −0.150] | [−19.2, −5.0] | −40.2 / −46.1 | [13, 27] | [12, 26] | N-LP / N-LP | A / A |
| 6 | 48 | 40.0 | 2.000 | yes | [−19.2, −6.0] | (−∞, −0.150] | [−20.2, −7.0] | −39.2 / −44.3 | [13, 26] | [14, 27] | N-LP / N-LP | A / A |
| 7 | 2 | 58.0 | 2.900 | yes | [7.8, 18.0] | [0.134, 1.00] | [6.8, 17.0] | 1.8 / 2.3 | [−2, 9] | [−1.5, 9.5] | A / A | neutral / neutral |
| 8 | 36 | 28.0 | 1.400 | yes | [−17.2, −6.0] | (−∞, −0.214] | [−18.2, −7.0] | −19.2 / −20.2 | [−5.5, 6.5] | [−7, 5] | N-LP / N-LP | neutral / neutral |
| 9 | 44 | 35.0 | 1.750 | yes | [−19.2, −7.0] | (−∞, −0.200] | [−20.2, −8.0] | −32.2 / −33.2 | [6, 18] | [5, 17] | N-LP / N-LP | A / A |
| 10 | 41 | 33.0 | 1.650 | yes | [−18.2, −6.0] | (−∞, −0.182] | [−19.2, −7.0] | −29.2 / −29.2 | [4.5, 16] | [5.2, 16] | N-LP / N-LP | A / A |
| 11 | −1 | 56.0 | 2.800 | no: auxiliary half-width 0.6 > 0.280 | [8.8, 20.0] | — | — | — | — | — | — | excluded |
| 12 | 47 | 38.0 | 1.900 | yes | [−19.2, −6.0] | (−∞, −0.158] | [−20.2, −7.0] | −21.2 / −23.2 | [−8.5, −4.4] | [−7.9, −4.6] | N-LP / N-LP | B / B |

G comes from the primary run through E.12's sign-correct box (R1 AM-07). Where ΔV_lo < 0 and h_lo = max(H_lo,ref,
ΔV_lo) ≤ 0, G is unbounded below and labelled "conditional on positive headroom", and G_hi = ΔV_hi/H_hi because ΔV_hi
≤ 0. Cell 7 has ΔV_lo > 0, so G_lo = ΔV_lo/H_hi and G_hi = 1. A vote needs the bound beyond η·H_hi. N-LP beats A in
every qualified cell except cell 7, where A beats N-LP in both runs. Cell 1's A − B lower bounds (2.5 and 4.1) clear
its 1.500 hurdle in both runs, and cell 12's upper bounds (−4.4 and −4.6) lie below −1.900, so it votes B ≻ A in both
runs.

| Claim | Forward, runs 1 / 2 | Both-run intersection | Share of 11 qualified | Share of all 12 | Reverse, either run | Verdict |
|---|---|---:|---:|---:|---:|---|
| A ≻ N-LP (KILL-RLPIPE for A) | 1 / 1 | 1 (cell 7) | 9.1% | 8.3% | 10 (N-LP ≻ A in cells 1–6, 8–10 and 12, both runs) | Fails both KILL-RLPIPE legs; A's improvement goes to the unranked annex |
| B ≻ N-LP (KILL-RLPIPE for B) | 0 / 0 | 0 | 0% | 0% | ≥8 (bounds from UCB(A − N-LP) − LCB(A − B) in each run) | Fails: B's largest lower bound against N-LP, 2.30 in cell 7, is below that cell's 2.900 hurdle |
| A ≻ B | 7 / 7 | 7 (cells 1, 3, 4, 5, 6, 9, 10) | 63.6% | 58.3% | 1 (cell 12, both runs) | Withheld: fewer than 8 cells, below 80% and a reverse vote. Unranked annex |
| Order N-LP ≻ A ≻ B ≻ S | — | — | — | — | — | Withheld: its implied pairs fail (cell 7 votes A ≻ N-LP, and A ≻ B fails). Panel W passes, which shows W cannot rescue a failed implied pair |

**Panel W [FACT about the computation].** By point estimate, N-LP is first in every qualified cell except cell 7,
where A is first and B second. A is second elsewhere except in cell 12 in run 1, and in cells 8 and 12 in run 2, where
B is second. Rank sums over (N-LP, A, B, S) are (13, 22, 31, 44) in run 1 and (13, 23, 30, 44) in run 2. With m = 11,
k = 4 and no ties, across-member W = 0.868 and 0.841, both ≥0.6. Cell 8's two runs differ by one adjacent swap, so its
reseed W = 1 − 6/60 = 0.90, at the threshold; two disjoint adjacent swaps give 0.80 and two overlapping adjacent swaps give 0.70. Both block the order. W is computed only
because a four-arm order was proposed. The economic pairwise decisions use the intersection rule. If every implied pair passed, the order would take the weakest eligible pair form under §29.5 (AM-38).

No row passes. The superseded version of this example kept S as the null and passed A on both KILL-RLPIPE legs,
although N-LP beat A by point estimate in every qualified cell; re-selecting the strongest null on the locked
auxiliary evidence removes that pass (R1 AM-01). A passing row would still publish only after GATE-GYM-STATREV-01
and OPEN-GYM-STAT-1 close, and after GATE-GYM-PROBE-01, KILL-GYM-HACK, the seal gate, the D-24 three-rate sign check and the
budget below. One verified D-23 violation of a candidate in any auxiliary episode or either scored run, even in an
unqualified cell, fails KILL-RLPIPE for it at once and withholds its G; an unresolved alert withholds instead (R1
AM-02).

**Budget [HYP inputs; D-21].** This campaign uses §30.5's budget: 41,472 calls per LLM arm in two runs [computed],
which is expected to stay unranked at the 20,000-token estimate. With equal per-cell power p = 0.869284 (10 of 12
cells at 80%), noncentral-t sizing gives a detectable excess of 0.582 paired SD at a one-sided 0.05 test, 0.958 at
0.025/24 and 1.055 at 0.025/72 [HYP; reduced gate only]. The first admitted attempt debits α₁ = α/2 = 0.025 at α = 0.05 from the lifetime board ledger before drawing
confirmation seeds or opening release-specific evidence (§35.9) [DESIGN].

### K.7 BoundaryCoverage for Alliance, SYS-GAS-1 (§50.2, D-14)

**Inputs [FACT; B7 EV_round1_pane0, MOR C085].** For 2024 Q3, Alliance US (`C000118`) total p.520 receipts were
175,085,891 Dth and transport-only receipts 172,640,872 Dth. BoundaryCoverage was 87.57% on total receipts (the
minimum of the twelve quarters) and 88.81% on the transport-only diagnostic. Annual coverage for 2021–2025 was 87.31,
89.75, 88.97, 88.82 and 88.89%. The implied CER heat factor varied by day over 40.945–42.218 GJ/10³ m³.

| Step | Value |
|---|---:|
| Border energy implied by 87.57% | 0.8757 × 175,085,891 = 153,322,714.7487 Dth. Applying the exact 1.05505585262 GJ/Dth (KA-SUB-03) gives about 161,764,028 GJ at whole-GJ display precision. |
| Volume at 40.945 / 42.218 GJ/10³ m³ | 3,950,764 / 3,831,636 × 10³ m³ (1.517 / 1.471 Bcf/d over 92 days), rounded from the unrounded energy |
| Margin above 80% at the minimum quarter | 7.57 pp |
| Energy overstatement that would erase it | 1 − 0.80/0.8757 = 8.64% |
| Coverage change across the full observed heat range (3.11%) | 3.11% × 87.57% = 2.72 pp < 7.57 pp |
| Annual windows ≥ 80% (latest three) | 3/3 (5/5 for 2021–2025) |
| Quarterly windows ≥ 80% | 12/12 |

The minimum-quarter margin exceeds the bounded heat-basis effect, so Alliance qualifies for boundary reconciliation
[FACT about the D-14 rule]. Its station-fuel nulls N0 and N1 each pass 7/7 stations in all four measured holdouts,
so baseload saturation excludes it from fuel discrimination. That role goes to Viking, provisionally
(`OPEN-SYS-GAS-2-FALLBACK`).

**Contrasts.** Viking (`C000581`) at Emerson I uses the posted constant 37.500 GJ/10³ m³. Its minimum is 80.66% in
2025 Q1, and the 0.66 pp margin disappears under an adverse heat correction of 1 − 80/80.66 = 0.82% of the factor.
Until that basis is bounded independently, energy parity stays provisional (`OPEN-VIKING-HEAT`). GTN fails on the
data: 78.38% in 2024, 79.26% in 2025 and 5/12 quarters. Reaching 80% in 2024 would need about 38.58 GJ/10³ m³ at the displayed annual share (37.80 × 80/78.38; P6 §50.3).
