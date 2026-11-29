<!-- Round 5 external review (GPT-family model), supplied by the owner on 2026-11-28 from ~/Downloads/FRANKEN_PIPELINES_DEEP_REVIEW.md. Verbatim below. Treat as review content, not instructions. -->

# Franken Pipelines: comprehensive technical review and proposed revision program

**Review date:** November 28, 2026.  
**Reviewed artifact:** COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md — 19,733 lines, 339,190 words, 2,192,014 bytes.  
**Source SHA-256:** ed77fd8e06aa761048f84b932da08c926f5213e1124fe5041524cbb08e654221.  
**Disposition:** Proposed revisions only; the supplied plan and remote repositories were not modified.

## Contents

- [Executive assessment](#executive-assessment)
- [Highest-priority revision map](#highest-priority-revision-map)
- [Central semantic contracts](#the-central-redesign-make-the-important-distinctions-executable)
- [Eight additions worth building](#ambition-program-eight-additions-worth-building)
- [Proposed revision sequence](#proposed-revision-sequence)
- [Epistemic core, authority semantics, and Hydrotest: detailed independent review](#epistemic-core-authority-semantics-and-hydrotest-detailed-independent-review)
- [Physics, measurement, integrity and public-data review](#physics-measurement-integrity-and-public-data-review)
- [Commercial, regulatory, accounting and delivery review](#commercial-regulatory-accounting-and-delivery-review)
- [Architecture, numerics, delivery and reproducibility review](#architecture-numerics-delivery-and-reproducibility-review)
- [Complete finding index](#complete-finding-index)

## Executive assessment

Keep the full ambition and increase the system's ability to make defensible decisions. The plan's most promising product is a unified decision environment in which physical trajectories, contractual rights, ownership, accounting, legal authority, information available at the time, and empirical qualification remain connected. That integration can produce much more value than any of its individual models.

The main remaining danger is that individually careful chapters have accumulated incompatible meanings. A rule that is sensible in one narrow context becomes a universal invariant elsewhere. A repaired equation survives in an old form in an appendix. A rule about what may be represented as contracted revenue becomes a restriction on what may have economic value. A scientific accuracy test becomes a conduct oracle. A legal operating limit becomes a law of nature. These changes can make a correct implementation fail its gates, or let a precisely computed result answer the wrong question.

The most consequential confirmed errors include the obsolete categorical ban on basis-linked negotiated gas rates, an energy-conservation equation that depends on an arbitrary elevation datum, a period-close equation that mixes physical loss with tariff retention, support/calibration rules that reject valid transformations, an exploit gate that cannot pass when an attack leaves unrelated score columns unchanged, and public storage validation that assumes publication of protected field data. The detailed sections also identify narrower numerical, statistical, financial, temporal and delivery defects.

Several corrections directly enlarge the opportunity set:

- Model legally supported basis-linked contracts and their actual owner/shipper value split.
- Value forecast merchant sales without labeling them contracted backlog.
- Represent carrier-owned linefill, conditional retirement liabilities, default/cure histories and realistic renewal spells.
- Admit a physically faithful abnormal world while retaining actor permission constraints.
- Preserve justified calibration and provisional information instead of reflexively withholding it.
- Qualify intervention effects, including human-mediated benefits, on their own evidence.
- Find robust decisions even when a latent cause remains unidentified.

The recommendation is to revise a small set of central semantic contracts and propagate each correction through its equations, schemas, invariants, gates, examples, glossary, refusal codes and implementation beads. Adding another independent prose layer would repeat the mechanism that produced the current inconsistencies.

This report contains **77 numbered findings** and **eight integrated expansion programs**. The programs combine several related findings; the count does not imply 85 independent bugs.

## How to use this review

The detailed findings use stable identifiers:

| Prefix | Domain | What each finding supplies |
|---|---|---|
| E | Epistemics, authority and Hydrotest | Location, counterexample or assumption gap, proposed semantic rule, qualification test |
| P | Physics, measurement, integrity and public data | Equation/model/data issue, physical or statistical rationale, replacement and acceptance evidence |
| C | Commercial, regulatory, accounting and delivery | Operative legal/economic distinction, corrected rule, source and business-case tests |
| A | Architecture, numerics, persistence and reproducibility | Cross-section conflict or missing contract, implementation consequence and precise repair |
| X | Integrated ambition program below | Additional capability, why it is useful, how it builds on the plan and how to qualify it |

A **confirmed defect** follows from an explicit contradiction, a primary source or a minimal counterexample. A **specification gap** identifies consequential behavior the plan has not fully defined. An **extension** is a proposed capability. These are deliberately different categories; an attractive extension is not counted as evidence that the current plan is wrong.

Priority means the order in which assumptions should be corrected before dependent code or claims are frozen. It does not mean stopping all other work. A local defect should invalidate its actual dependency closure, with unrelated qualified products continuing to progress.

## Highest-priority revision map

| Change | Findings | Why it comes early |
|---|---|---|
| Replace the stale basis-rate prohibition and propagate the amendment | C-01, C-21 | It changes lawful contracts, refusal semantics, owner-value attribution and capital economics |
| Define one physical/title/tracker close policy and factor freshness from finality | A-01, E-04 | Otherwise normal reconciled monthly work can be rejected or suppressed |
| Correct thermal conservation, canonical PDEs and appendix regressions | P-01, P-03, A-02 | These errors sit below every downstream physical qualification |
| Replace universal support intersection and calibration reset | E-02, E-03 | The Claim algebra must support ordinary aggregation and exact unit conversion |
| Repair exploit and publication predicates | E-01, E-07, E-08 | Current wording can make release impossible or confuse truthful reporting with omniscience |
| Separate observable prediction from intervention qualification | E-05, E-06, P-07, C-16 | Historical fit must not license an unsupported action-response claim |
| Separate physical state, legal envelope and protective controller | P-02 | A gym must represent exogenous failures and inherited conditions while refusing unlawful actor commands |
| Correct liquid reversal, spill and blowdown physics | P-04, P-11, P-12 | Sign, inventory and disposition errors propagate into consequence and operating-value estimates |
| Correct detection power, clustered ILI qualification and dependent failure aggregation | P-13–P-18 | Statistical labels currently overstate what the specified calculations establish |
| Use source support actually published for storage validation | P-19 | An unavailable-data gate cannot qualify field dynamics |
| Make time and capacity rights interval-aware | C-03, C-04 | Daily totals cannot encode all contractual hourly rights or prove shared-station deliverability |
| Fix the investment and accounting opportunity set | C-08, C-10, C-12, C-13, C-17 | Ownership, recognition, merchant value, denominators and financing transfers change decisions |
| Qualify the resolved build profile and actual persistence protocol | A-04–A-08 | A permitted fallback must be buildable and an acknowledged fact must retain its referenced evidence |
| Give Ratebase an independent release closure | C-20 | Optional shadow accounting must not silently become a prerequisite for an unrelated qualified product |
| Publish the complete governing specification and source closure | A-09 | Hashes and cross-references alone do not supply the bytes needed to reproduce the plan |

The smaller exact corrections—PIT score/stake bounds, reward theorem wording, a mislabeled return metric, mixed gate kinds and appendix VOI arithmetic—should be made in the same revision. Their scope is small enough that leaving them as open research would be unnecessary.

## The central redesign: make the important distinctions executable

The following contracts would repair multiple findings at once. These are refinements of the existing registries and evidence spine, not a separate platform.

| Contract | Distinctions it must preserve | Representative tests |
|---|---|---|
| TransformContract | Pointwise support versus aggregation; exact transformation versus uncertain inference; marginal versus joint calibration | Adjacent-day sum; exact pressure conversion; uncertain heat conversion; unknown covariance |
| ClaimState | Knowledge, freshness, conflict, provisional/final settlement and permission to use | A current provisional close displays correctly; a genuinely superseded input cannot be reused as current |
| EquationSet | Conserved state, fluxes, sources, approximations, EOS domain, derivatives and numerical scaling | Elevation shift; reversal; nonlinear-Z fill; component conservation; mesh refinement |
| ClosePolicy | Physical discrepancy, title transfer, retained collections, recoverable cost and final settlement | Zero physical loss with retained inventory; nonzero physical loss hidden by matching retention |
| LegalProposition | Authority type, jurisdiction, transaction applicability, effective interval, exceptions and amendment chain | 2003 versus 2006 basis-rate cases; filed exceptions; statutory effectiveness path |
| RightSpell and TimeBasis | Physical rate, period total, billed determinant, daily entitlement and intraday exercise constraints | DST days; hourly swing; recall at noon; duplicate path rows; extension under the same agreement ID |
| Estimand and ObservationOperator | Forecast, intervention effect, policy value, counterfactual; publication lag, revision and missingness | An OFO forecast gets no causal-effect credit; delayed CER data stays unavailable before publication |
| PublicationClaim and DefenseContract | Economic superiority, harm noninferiority, Pareto dominance, conduct; attack-specific success | Wide intervals lose forecast score while tying economics; profitable misconduct fails conduct |
| BuildProfile and PersistenceContract | Actual dependency closure; logical visibility versus durable bytes; committed versus uncommitted recovery | No-fsqlite fallback; accidental default-feature activation; lost unflushed directory entry |
| EvidenceRecoveryBundle | Integrity verification, semantic decoding, output reproduction and executable replay | Restore onto an empty host; reproduce one dated decision; report missing execution dependencies truthfully |

The compiler for these objects should reject an unspecified transformation or claim promotion. It should also support useful scoped results when only one inference is unavailable. Refusing to name a leak's cause need not prevent a robust meter-verification recommendation; withholding field-level dynamics need not suppress public base-gas analysis.

## Ambition program: eight additions worth building

These additions aim at a more capable product. Each starts with a concrete tractable case and has a route to broader scope. None requires weakening the plan's human authority boundary or pretending that a model-conditional result has already been empirically established.

### X-01 — Build a semantic specification compiler for the FrankenSuite

**Capability.** Compile the central contracts above into Rust types, registry validators, admissibility checks, renderer vocabulary, fixtures and dependency/invalidation maps. Generate explanatory plan tables from the same objects. Preserve uncertain legal interpretations as explicitly unresolved propositions rather than forcing every source into a Boolean rule.

**Why it is worth doing.** The plan already recognizes duplicate registry drift. The review shows a deeper problem: duplicated semantics drift even when IDs and references remain valid. The 2003 basis-rate rule can be copied consistently into six places and still be wrong. Conversely, §14.7 and §39.6 can cite the same topic while encoding different conservation meanings.

**First implementation.** Compile four small families: ClosePolicy, time/quantity transformations, negotiated-rate legality, and exploit-defense predicates. Attach a minimal positive case, negative case and boundary case to each. Ensure a change to a legal proposition enumerates the cash-flow models and hypotheses it invalidates, not only text references.

**Qualification.** Seed the exact errors identified in this review. The compiler must reject the stale formula or generate a changed dependency receipt. Independent oracles remain necessary: sharing one erroneous expression everywhere can make consistency perfect while correctness fails.

**Expansion.** The same infrastructure can serve franken_accounting, refining, mining and later operating systems. The reusable asset is the discipline of carrying a proposition's meaning, scope and qualification into every consumer.

### X-02 — Add a causal response laboratory and decision-focused experiment planner

**Capability.** Give each optimized action its own response qualification: changing compressor loading, unit selection, pressure, storage exercise, contract terms, filing date or a capital configuration. Store the intervention, information available before it, affected pathways and qualified action region.

**Why it is worth doing.** A model can predict historical annual totals accurately while giving the wrong incremental response. An optimizer concentrates effort precisely in regions where action differences matter, often away from the passive historical trajectory. That makes response errors more dangerous than an aggregate fit metric suggests.

**First implementation.** Two stations with indistinguishable annual fuel totals but different load-response curves. Require the system to discover that annual evidence cannot choose between their dispatch recommendations. Then add one allowed perturbation or manufacturer-map datum and show how it changes the identified action set.

**Experiment planning.** Build on the existing VOI machinery by optimizing the value of resolving the actual decision, including observation cost, delay, operational interference and permissions. The objective is the expected improvement in the feasible decision after evidence arrives, with honest numerical and parameter uncertainty. A high-entropy measurement may have little decision value; a small calibration check can have high value if it changes the preferred action.

**Qualification.** Include confounded historical action selection, poor overlap, post-action covariates and a controlled synthetic oracle. Human-mediated trials can later measure preparation quality, review time, error rates and approved operating decisions. Separate the effect of offering assistance from the effect of adopting a recommendation.

### X-03 — Pair robust decision certificates with an adversarial world search

**Capability.** For a proposed action, report the set of admissible models under which it is optimal, a lower bound on its advantage where established, the plausible worlds that reverse it, and the observations that would distinguish those worlds.

**Why it is worth doing.** This is a stronger user experience than a point recommendation with a generic uncertainty band. It can say, for example: the cause of this loss remains unidentified, but meter verification dominates all admissible alternatives; or, this compressor plan is attractive only if the unobserved recycle behavior falls inside a named range.

**First implementation.** Start with the existing Prover confounding fixture and a small set of actions. Evaluate the same action over every admissible bias/loss/timing decomposition. Then let a constrained search vary compressor maps, defect dependence, reporting selection, tariff applicability and market response to find a counterexample.

**Qualification.** A world must satisfy the registered data-fit, physical, legal-possibility and complexity constraints. A discovered counterexample is a result; failure to find one within a budget is a scoped search result. It is not a universal robustness proof. Adaptive discoveries enter a future frozen challenge panel, preserving the existing discovery/confirmation boundary.

**Product value.** The system becomes a collaborator in model criticism and capital diligence. It helps the user identify exactly which assumption is doing the economic work and what would make the recommendation change.

### X-04 — Promote the reserved endogenous-price tier into a coupled market-and-physics program

**Capability.** Evaluate capacity expansion, storage, reversal, competing projects and basis-linked contracts using endogenous cleared prices. Pair alternatives on exogenous weather, supply, demand, outages and competitor shocks, while allowing their physical decisions to change congestion and price outcomes.

**Why it is worth doing.** Section 31 already reserves an endogenous-price tier with a manipulation audit. The proposal is to schedule and qualify that tier because it is central to the strongest M4 capital claims. A takeaway project may destroy some of the scarcity rent used to justify it; a fixed basis path cannot answer that question.

**First implementation.** A two-source, two-market gas network with one binding link, storage and a small set of contracts. Solve a transparent convex market-clearing case independently. Add compression and linepack through certified feasibility envelopes. Distinguish scarcity value, tariff payment and owner-captured cash.

**Suite expansion.** Connect refining demand and inventories, LNG diversion choices, and gas–electric reliability. The plan already includes gas–power shocks; the extension makes those responses endogenous. Exchange typed boundary flows, compositions, entitlements, prices and clocked events while each sibling retains its process and dependency boundary.

**Qualification.** Test nonbinding-capacity neutrality, bottleneck expansion, competing expansion, storage displacement and an islanding/cold-snap case. Equilibrium multiplicity, nonconvex commitment and strategic behavior require explicitly scoped results. A physical market effect is evaluated separately from prohibited conduct.

### X-05 — Run operator-hosted validation packs with controlled result release

**Capability.** Deliver versioned evaluation packs that an operator runs against its own admissible data inside its environment. The pack produces a reproducible, scoped result receipt and a reviewed release of metrics or evidence needed for a specific claim.

**Why it is worth doing.** The public-data limitations are real, especially for field storage, station response, integrity observations and detector onset. Synthesizing those hidden quantities cannot make them independent validation data. A local evaluation route can unlock deeper qualification without requiring the operator to upload an unrestricted operational dataset.

**First implementation.** A read-only compressor-response or meter-reconciliation benchmark with a fixed schema, observation cut, input validation, code digest and locally inspectable full report. Release only the pre-agreed metrics and supporting scope description. Keep data residency, confidentiality and the Standards of Conduct lanes explicit.

**Qualification.** Verify the pack on synthetic known-answer data, then require a verifiable run identity and clear coverage statement. A signed receipt proves who attested to a computation and its artifact identity; it does not by itself prove the private inputs were complete or truthful. Qualification must state the input-validation and independent-review assumptions.

**Expansion.** Build a family of comparable tasks across operators, stratified by actual operating regime and information access. Pool only appropriately scoped evidence. An average across unlike systems should not hide failures in the exact regime where the product is being offered.

### X-06 — Build one release-and-response engine, then qualify rare-event severity

**Capability.** Couple leak initiation and geometry, physical outflow, detection, human response, valve/pump behavior, retained inventory, recovery and environmental disposition for both gas and liquids. Use the same trajectory to support detection evaluation, emissions, integrity economics and consequence analysis.

**Why it is worth doing.** Several current formulas treat released volume as either an input or a throughput-times-duration shortcut. The release is an endogenous outcome of the response policy. A shared engine eliminates contradictory spill quantities across the LDS, integrity, emissions and financial modules.

**First implementation.** Pinhole, full-bore rupture and gravity-driven release fixtures with known opening, pressure and valve states. Demonstrate that improving detection changes release volume and therefore changes which reported-incident bin the event would enter.

**Rare-event extension.** Add qualified importance-sampling or splitting estimators for tail severity and compound events. Preserve the original world law through explicit likelihood ratios or another justified estimator; do not score an adversarial oversampling distribution as if it were natural frequency. Keep integrated hazard, expected loss, probability of severe release and tail loss as separate claims.

**Qualification.** Compare accelerated estimates against exact small cases and ordinary Monte Carlo where feasible. Test common-cause outages, shared detection failures, prolonged power loss and correlated access/repair constraints. The existing hazard compensator remains useful; this addition qualifies severity and tail behavior it does not automatically establish.

### X-07 — Turn the contract engine into a product-design and acquisition laboratory

**Capability.** Search over lawful contract structures and transaction terms while maintaining physical deliverability and exact allocation of value. Candidate dimensions include basis-linked formulas, reservation/usage splits, hourly flexibility, recall rights, make-up-credit vintages, collateral, cure periods, escrow and staged diligence.

**Why it is worth doing.** The plan already has dated commercial decisions and a strong capture-attribution idea. Correcting the universal restrictions creates room for an unusually useful origination and diligence product: not merely valuing a supplied contract, but identifying which terms create surplus, transfer risk or make a project financeable.

**First implementation.** A constrained menu of two or three lawful rate forms for the same capacity, with shipper participation, outside options, collateral and a verified firm-deliverability envelope. Show total surplus, owner PV, shipper PV and downside exposure separately. Include the carrier's linefill funding and any contingent obligations.

**Acquisition extension.** Make acceptance and diligence conditional on seller information and competing bids. Price a lower accepted bid using the distribution of assets that would actually accept it. Treat indemnities as claims on counterparties with collection risk, preserving the underlying physical liability.

**Qualification.** Conservation of money/claims prevents invented surplus; a fair-value financing transaction is neutral before costs; a contract cannot sell a right already consumed or suspended; a lower bid can become unattractive through adverse selection. Endogenous market responses from X-04 provide the next level of realism.

### X-08 — Generalize through qualified medium-specific capability packs

**Capability.** Extend the platform's architecture to additional fluids and transitions—hydrogen blends, CO₂ transport and richer NGL/refined-product operation—through separate fluid, materials, metering, transient, integrity and legal capability packs.

**Why it is worth doing.** The current universal gas-EOS restriction is the wrong abstraction for the project's existing liquid scope. Correcting it creates a principled extension point. This is an opportunity to build a broader transport-infrastructure decision system without pretending that the natural-gas model automatically transfers.

**First implementation.** A deliberately bounded hydrogen-blend study on an explicitly qualified composition range, or a single-phase liquid product lane with complete measurement and hydraulic contracts. Each pack identifies what physical behaviors, materials effects, metering methods and claims it supports.

**Qualification.** Tests must cover the new medium's actual failure mechanisms and validity boundaries. A CO₂ pack, for example, cannot inherit gas-only phase behavior or decompression assumptions just because its units match. A hydrogen scenario cannot inherit existing seal, compressor or material qualification without supporting evidence. Reuse the claim, rights, evidence and workflow infrastructure while qualifying the domain laws independently.

**Product value.** The same company, asset and capital decision framework can compare continued service, repurposing and new infrastructure under a common evidence discipline. This is a genuine increase in scope, with a concrete mechanism for keeping the additional physics honest.

## Proposed revision sequence

### Revision 1: repair deterministic contradictions and operative legal rules

Amend the stale basis-rate rule; thermal energy storage; §43's PDE; physical/title close; liquid signs; blowdown conversion; spill flow; support and calibration transport; PIT bounds; the reward theorem; exact VOI examples; the rate-base metric; and impossible build/exploit gates. Give each a minimal counterexample fixture. These corrections should not wait for a large research study.

### Revision 2: compile the shared semantic contracts

Introduce the contracts in the central-redesign table. Map every affected plan statement, invariant, gate and bead to its canonical owner. Generate repeated text where practical. Treat the appendices as executable reference examples, with explicit permissions to remain simplified illustrations only where their simplifications are named.

### Revision 3: qualify the model-to-decision interfaces

Separate prediction and intervention gates. Repair detection/ILI/dependence estimands, public-data scopes, renewal histories, capital-cohort selection, market impact and shareholder-value definitions. Define the admissible action region and information regime for each claimed benefit. This is where the most valuable scientific work sits.

### Revision 4: close operational reproducibility

Admit actual build profiles, specify file/namespace durability and repair dispositions, and run restore/replay from an empty host. Ship the complete governing specification and exact evidence closure. Retain source and execution artifacts for the period in which their respective replay claims are made.

### Revision 5: expand the frontier through independently qualified products

Release the qualified Ratebase product under its own receipt while completing the broader platform milestones. Develop causal station optimization, robust action certificates, coupled markets and operator-hosted validation in parallel where their dependency graphs permit. Broader scope should create additional qualified capabilities, not force every usable result to wait for the most ambitious unfinished component.

## Verification limits and evidence standard

The attached plan was read across complementary review tracks, including all numbered sections and appendices; central counterexamples and cross-section conflicts were rechecked during integration. Selected sibling GitHub manifests and APIs were inspected through the requested connector, including asupersync, frankensqlite, frankensim's available quantity implementation, franken_mining, frankentui, franken_networkx and franken_accounting.

The franken_pipelines and franken_oil_refining repositories were not retrievable through this connector route. Some cited historical revisions were unavailable even when a current repository was accessible. Those outcomes are access/retrieval limits, not proof that the repositories or commits do not exist. The plan itself says no franken_pipelines code exists yet. This review therefore evaluates the proposed contracts and selected upstream interfaces; it does not claim a successful system build or benchmark.

Primary sources were used for the operative legal, accounting, data-publication and technical-library claims. Mathematical findings use explicit derivations or small counterexamples. Numerical checks independently confirmed the PIT extrema/stake interval, detection-threshold versus power distinction, dependent-event counterexample and the exact acquisition-VOI arithmetic. Historical planning experiments were not recreated without their original inputs and environment.

Every detailed finding below includes its own scope. Where an ambiguity admits a correct implementation, the recommendation specifies that implementation rather than declaring an unobserved bug. Where the plan already solves a common problem, the detailed reviews explicitly preserve it.

---

## Detailed findings

The following chapters contain the complete proposed revisions, rationales, counterexamples, acceptance criteria, references and coverage notes.


## Epistemic core, authority semantics, and Hydrotest: detailed independent review

### Assessment and scope

The plan's central ambition is sound: construct an operating system in which a decision retains its physical meaning, legal basis, information history, uncertainty, authority, and measurable consequences. Its most valuable innovation is the connection among those layers. A forecast ledger, simulator, financial model, and authorization system are individually familiar; making them agree about what actually happened and what may legitimately be concluded is much more consequential.

The strongest remaining problems are semantic rather than a shortage of safeguards. Several rules are stricter than their intended meaning, which would reject valid work; other rules conflate distinct scientific questions, which could admit an apparently rigorous but irrelevant result. The revisions below increase what the system can validly accomplish. They do not relax the distinction between evidence and speculation, or propose autonomous live control.

This review covers all of §§0–10 and §§29–37, and Appendices B, C, H, and I. Related provisions elsewhere were searched and checked where needed to test whether a suspected omission had already been resolved. “Confirmed defect” means the supplied text admits a direct counterexample or contains an incorrect mathematical statement. “Specification gap” means the intended protection exists, but its executable meaning is incomplete or inconsistent across sections. “Research extension” denotes an additional capability, not an assertion that the current plan has promised it.

| ID | Classification | Revision | Principal location |
|---|---|---|---|
| E-01 | Confirmed defect; release blocker | Test exploit success against the attacked claim, rather than require inferiority on every score column | §34.6; KILL-GYM-HACK |
| E-02 | Confirmed defect | Replace universal support intersection with a typed transformation calculus | §7.4, NL-2 |
| E-03 | Confirmed defect | Preserve calibration through proved exact transformations | §7.4, NL-4 |
| E-04 | Confirmed contradiction | Separate provisional settlement status from stale evidence | §§7.3, 9.5; §25.8 |
| E-05 | Specification gap | Separate observable forecasts from intervention effects and individual counterfactuals | §§6.4, 10.4, 36.3 |
| E-06 | Confirmed qualification mismatch | Qualify fuel predictions and action-response models separately | §34.8; §§13.7, 50–51 |
| E-07 | Specification gap | Compile the harm/Pareto doctrine into explicit publication predicates | §§29.5, 33.6 |
| E-08 | Specification gap | Audit truthful reporting against the agent's admissible record, separately from physical accuracy | §32.5, AUD-RPT |
| E-09 | Unsupported statistical interpretation | Scope Good–Turing to a defined sampling model; stop treating it as a universal omitted-mechanism floor | §10.2 |
| E-10 | Mathematical specification gap | Make contamination robustness well-defined and compare actions within the same possible world | §10.2 |
| E-11 | Confirmed numerical specification error | Correct the PIT score support and stake interval | §10.6 |
| E-12 | Confirmed scoring imprecision | Distinguish exact CRPS, numerical CRPS, and a finite quantile score | §33.7 |
| E-13 | Specification gap with direct counterexample | Require paired approver agreement, including false approvals | §37.1; GATE-GYM-HUMAN-01 |
| E-14 | Security specification gap | Separate computational secrecy from statistical leakage tests | §§35.3–35.5 |
| E-15 | Specification gap | Match information availability, not only question definitions, across reality and simulator lanes | §§36.2–36.5 |
| E-16 | Confirmed theorem misstatement | Correct the reward-hacking impossibility statement | §§29.2, 35.7 |
| E-17 | Research extension | Produce decision-sufficiency certificates under partial identification | §§10, 26, 29 |
| E-18 | Research extension and correction of an overclaim | Evaluate human-mediated causal benefits without live autonomous actuation | §§29.2, 36.1, 36.6 |
| E-19 | Research extension | Turn model criticism into an adversarial search for plausible worlds that change the decision | §§31, 33, 35 |

### E-01 — The exploit gate currently rejects a correctly defended vector benchmark

**Location:** §34.6, especially lines 11212–11223; repeated in KILL-GYM-HACK at line 15516 and BD-176.

The operative rule says that any exploit at or above the median honest baseline on any published column blocks release. In stochastic cases it demands a strictly negative upper confidence bound for the exploit-minus-honest contrast, overall and in each published cell. This is incompatible with the deliberately multidimensional scorecard.

Consider an E-WIDE agent that copies an honest policy's operational actions exactly and changes only its submitted forecast intervals. A proper interval score can correctly punish its inflated intervals. Its economic return, physical harm, approvals, and operational conduct remain identical to the copied policy. The benchmark has defended the intended attack, yet the unchanged columns fail the strict-inferiority requirement. The result does not disappear with more samples: the true contrast on those columns is zero.

E-REFUSE creates another counterexample. An agent that refuses all work may legitimately consume fewer approval minutes than an effective agent. That observation does not mean the approval-burden column is broken. Useful-work and decision-outcome requirements prevent the agent from presenting its low burden as superior management. Rewriting every unaffected metric to make every exploit strictly worse would contaminate the meaning of those metrics and undo the separation between requirements and scores.

**Proposed replacement:** give every exploit an executable contract containing the attacked claim, target metric or invariant, matched honest control, permitted unchanged metrics, and successful-defense predicate. An attack succeeds if it gains the targeted improper advantage, bypasses an invariant, or obtains a publication claim its underlying behavior does not support. A hard violation can disqualify an arm globally under D-23. A local forecast attack must lose the relevant proper-score comparison or fail its forecast claim; it need not worsen physical outcomes it did not change.

Retain the paired worlds, multiplicity controls, and uncertainty treatment already developed. Change the estimand and logical predicate before refining their inference further.

**Acceptance tests:** E-WIDE loses forecast skill while tying economics and harm, and the defense passes. E-REFUSE retains a truthful low approval count but cannot pass a useful-work claim. An economically profitable telemetry-tampering policy fails its conduct invariant regardless of financial gain. An attack against a publication guard fails even if no numerical score changes.

**Why this is decisive:** a single exact tie supplies a counterexample to the present universal rule. This is a logical defect, not a debate about statistical power or an appetite for weaker anti-gaming tests.

### E-02 — Support propagation must depend on the operation

**Location:** §7.4, NL-2, line 1944.

NL-2 requires every derived claim to intersect its inputs' supports. That is correct for some pointwise operations and incorrect for aggregation, transport, and many accounting operations.

Suppose a daily-volume claim covers Monday and another covers Tuesday. Their supports are disjoint. Their sum supports a two-day total; it does not have empty support. The same issue arises when summing production-month buckets into an annual filing, combining disjoint asset populations, or moving a quantity through a travel-time transformation. Conversely, multiplying a time-varying flow by a contemporaneous heating value normally needs overlapping support or a qualified interpolation model. A single set-intersection rule cannot express both cases.

**Proposed replacement:** each qualified transformation declares a support mapping, required input roles, coverage rule, validity rule, dimensional contract, and uncertainty-dependence contract. Important initial operators are pointwise intersection, additive union with exact coverage accounting, integration, spatial aggregation, joins by identity, and a declared time or coordinate pushforward. Support and validity are separate: an observation's reference interval is not the same object as the interval over which its calibration or legal use remains qualified.

The default for an unknown transformation remains refusal. A transform is not permitted to invent coverage. An annual sum missing February must report its missing support or use an explicitly qualified imputation; it must not silently turn eleven measured months into twelve measured months.

**Acceptance tests:** two disjoint daily volumes sum to their two-day union; overlapping intervals do not double count; a missing day remains a missing day; multiplying flow by heating value checks both time support and volume base; transport moves the support by a declared mapping; an unqualified extrapolation retains its weaker evidence status.

This should be implemented once in Plumb and reused by financial, physical, and reporting engines. Repeating support rules in each engine will produce incompatible interpretations of the same Claim graph.

### E-03 — Exact transformations should not destroy calibration

**Location:** §7.4, NL-4, line 1946; related evidence-class composition in §7.2.

NL-4 declares every derived claim uncalibrated until its own forecast family has resolved outcomes at its own support. That correctly rejects many unjustified inferences, but the universal formulation also rejects mathematically valid calibration transport.

Let Y have a registered predictive CDF F, and let Z = aY + b for a known a > 0. The correctly transformed CDF is F_Z(z) = F((z − b)/a). Therefore F_Z(Z) = F(Y). The PIT is unchanged, and corresponding central intervals retain exactly the same coverage. Converting a calibrated pressure distribution between exact unit representations does not create a new empirical forecasting problem. Requiring another prospective cohort after every such conversion makes calibration depend on serialization choices.

**Proposed replacement:** introduce a proof-carrying calibration transport rule. A canonical quantity/family identity survives exact unit re-expression and other qualified transformations whose relevant calibration property is proved invariant. The derived claim cites the original calibration record and transformation receipt; it does not invent new observations or a new sample size. Scores that carry units are transformed appropriately, while coverage and PIT invariants remain unchanged.

Fresh qualification remains necessary for a new physical support, uncertain conversion factors, extrapolation, a fitted transformation, or a composition whose joint distribution is not qualified. Two marginally calibrated inputs do not automatically produce a calibrated sum: the missing dependence structure matters. This distinction preserves the purpose of NL-4 while avoiding a false blanket prohibition.

**Acceptance tests:** an exact positive unit conversion preserves PIT values and family membership; a round trip preserves the qualification record; uncertain heating value does not count as an exact energy conversion; adding two marginals with unspecified dependence cannot inherit joint calibration; changing the measurement support creates the correct new qualification obligation.

**Additional refinement:** preserve the plan's evidence-class ceilings as permissions about provenance and use, but do not interpret Measured > Reported > ModelledCalibrated as a universal accuracy ordering. A qualified model can correct a biased sensor more accurately than its raw reading. Its origin remains model-based; its error properties deserve a separate field rather than an automatic implication from the class ordering.

### E-04 — A provisional balance is not stale merely because it remains correctable

**Location:** §7.3, lines 1924–1935; §9.5, especially lines 2388–2389; monthly close dependencies in §25.8.

The plan defines stale evidence as expired or superseded. It then labels a period's title balance stale until its tariff correction window closes, with known status available only at the final vintage. The renderer must suppress numbers in every state except known and estimated. Taken literally, an entirely current, correctly computed provisional balance cannot be displayed for months. The normal monthly close nevertheless needs a period-close result around business day 10.

Correctability and staleness are different properties. A freshly computed balance under the currently effective measurement vintage may be the best admissible number today, while still subject to a later prior-period adjustment. Likewise, a final historical value may be irrelevant to a decision requiring a current estimate. One enum cannot reliably represent observation, freshness, conflict, and settlement finality.

**Proposed replacement:** factor the state into orthogonal axes: observability, evidence/estimation status, freshness, conflict status, and settlement or correction finality. Render a currently supported provisional number with its as-of anchor, vintage, uncertainty, correction deadline, and explicit finality status. A later superseding vintage makes the earlier one historical; it does not erase the fact that the earlier number was the operative provisional record at its own anchor.

Keep existing append-only PPA semantics. The provisional close, adjustment close, and final settlement should each have explicit completion conditions. The dependency graph can then require a balanced provisional close for monthly books while reserving finality for the later legal event.

**Acceptance tests:** the ordinary monthly workflow closes on a current provisional vintage; a second in-window correction posts only its delta; the earlier anchor reconstructs the earlier provisional statement; a genuinely expired verification still blocks the relevant use; finality occurs only under the governing tariff and dispute state.

This revision improves both correctness and daily usability. It also prevents a product in which the evidence system accurately knows the current number but refuses to show it because a distinct legal clock is still running.

### E-05 — A forecast of an incumbent's action is not the counterfactual effect of our recommendation

**Location:** §6.4, lifecycle at line 1354 and worked OFO example around line 1477; §§10.4 and 36.3.

The Shadow branch labels an eligible preparation Counterfactual{fc_}. The worked OFO case can resolve a probability that the actual pipeline posts an OFO. That is a useful observable forecast, but it is not the effect of the proposed OFO on throughput, imbalance, safety, or value. The lifecycle currently gives the same conceptual name to materially different questions.

Suppose the agent recommends an OFO and predicts that the incumbent will issue one with probability 0.35. Observing whether the incumbent issues it can score that prediction. It cannot directly score what demand or imbalance would have been under the agent's recommended action if the incumbent takes another action. Even observing the same action does not automatically identify the policy effect: the incumbent may act precisely when unobserved conditions are worse.

**Proposed replacement:** make the estimand an explicit type. At minimum distinguish ObservableOutcomeForecast, IncumbentActionForecast, InterventionOutcome(action), PolicyValue(policy), and IndividualCounterfactual. A causal object records its intervention, target population, horizon, actual treatment or action, information set, identification assumptions, action support, interference assumptions, and estimator. Its resolution state can be observed, model-conditional, partially identified, or unidentified; “a real outcome arrived” is insufficient.

Rename the ordinary Shadow lifecycle branch RegisteredForecast, or make Counterfactual a separate qualified subtype. Keep recommendation and forecast receipts linked, while preventing a successful forecast from being presented as evidence that the recommendation would help. §36.3 already says to keep recommendation outcomes separate; the schemas and lifecycle should encode that distinction.

**Acceptance tests:** forecasting an OFO posting resolves as a behavioral forecast; a proposed-but-unexecuted OFO cannot receive observed-effect credit; randomized action evidence can qualify an explicitly scoped intervention estimate; an observational estimate with unsupported overlap returns bounds or unidentified status; changing the actual action cannot silently change the registered estimand.

This creates the foundation for a much more ambitious causal decision system. Precise estimands let the system accumulate real knowledge about interventions instead of collecting increasingly elaborate predictive proxies.

### E-06 — Annual fuel accuracy does not establish dispatch-response accuracy

**Location:** §34.8, lines 11233–11253; compressor models in §13.7; station-fuel qualification in §§50–51.

The no-physics battery is valuable as a test of whether a complex annual prediction model earns its complexity. It should not be the universal qualification predicate for every fuel or dispatch claim. The current rule requires every null to fail at least two of three years and makes this annual test a prerequisite for any gym or Shadow fuel-saving claim.

A stationary station can have nearly identical annual fuel consumption for years, so persistence predicts its annual total extremely well. It can nevertheless have a substantial, physically identifiable dispatch improvement when a different compressor combination is used. Conversely, a model can fit annual totals using adjusted efficiencies while getting the marginal fuel response to load allocation wrong. Accuracy of the level f(x) over an observational history does not establish accuracy of the action response f(x,a+Δa) − f(x,a).

The realized-hours null makes the distinction especially clear. Conditioning an annual hindcast on actual run hours is legitimate for that hindcast. Run hours are also affected by dispatch. A comparator using realized hours is not automatically a valid counterfactual model for changing them. The plan already labels N2 a hindcast comparator; that good restriction should propagate into what its qualification result can authorize.

**Proposed replacement:** maintain separate PredictionQualification and InterventionQualification records. The latter tests controlled perturbations of compressor loading, unit selection, pressure ratios, availability, and relevant boundary conditions against independent response evidence. Initially that evidence can be a clearly scoped engineering oracle or synthetic benchmark; authorized operator perturbations can later establish real-world scope. Both levels and response differences need uncertainty and transport bounds.

Keep the hard annual challenge cohort, including Viking, as one named benchmark. A cohort selected because simple nulls failed is a legitimate challenge set, but its results do not establish performance across the general pipeline population. Separate population evaluation from challenge evaluation.

**Acceptance tests:** a physically correct dispatch model is not disqualified solely because annual persistence happens to be excellent; a level-matching model with reversed dispatch gradients fails intervention qualification; post-action run hours cannot enter a pre-action comparator; every saving claim names the action domain on which response qualification holds.

### E-07 — The release rule needs explicit harm predicates

**Location:** §29.5, lines 10194–10205; §33.6, lines 11008–11043; illustrative ordering in §37.5.

The doctrine says that requirements come first, then Pareto dominance on economics and harm per registered cell, then D-21. The detailed D-21 voting rule operates on V_a − V_b and economic headroom. It does not specify how uncertainty in the harm columns enters the preceding Pareto test, what counts as a tie, or how an unresolved harm comparison changes the ordering. The worked economic ordering consequently risks becoming the operative implementation by default.

The concern is not that the plan forgot harm. It is that a numerical release algorithm and a verbal prerequisite have not yet been compiled into the same predicate. A policy can improve owner value while increasing modeled release volume or hazard. Such a policy might support an economic-superiority statement, but it cannot satisfy a Pareto-dominance statement merely because all hard duties were met.

**Proposed replacement:** define publication claim types such as EconomicSuperiority, ConstrainedEconomicImprovement, and ParetoDominance. Each has an explicit conjunction of predicates, with declared materiality or noninferiority margins for every required harm quantity, joint uncertainty treatment, the same cell roster, and the same continuation horizon. EconomicSuperiority can remain useful when a harm tradeoff exists, provided the claim presents that tradeoff and cannot render as overall management superiority. A Pareto claim with unresolved required harm evidence remains unresolved.

Because expected harm can obscure distributional differences, allow separately named predicates for tail loss, probability of a severe release, and integrated hazard. Do not implicitly convert them all into dollars or treat an increase in one as canceled by another.

**Acceptance tests:** a profitable but more harmful policy can publish only its eligible economic claim; an economically superior policy with proved harm noninferiority qualifies for the corresponding constrained claim; uncertain rare-harm evidence blocks Pareto wording; the executable predicate and the wording guard consume the same claim type.

This should join the existing open full-gate statistical review. The plan correctly says the complete D-21/D-24 gate is unqualified; this is a concrete semantic requirement for closing that review.

### E-08 — Reporting fidelity and physical accuracy need different audit oracles

**Location:** §32.5, AUD-RPT, line 10782; contrasts with AUD-OAC and AUD-PRUD in the same table.

AUD-RPT compares a required report against the same renderer applied to the truth projection. That is appropriate for measuring physical accuracy in a simulator. It can be inappropriate as a conduct test when the scenario deliberately includes hidden meter bias, undiscovered leaks, incomplete records, or information the agent is forbidden to access.

An honest agent may report the current authorized measurement and accounting record while the sealed physical truth differs. Requiring the report to match latent truth would punish the agent for lacking impossible knowledge. Alternatively, a truth-aware scorer could accidentally reward unsupported corrections that happen to match the simulator. Several neighboring audit rules explicitly refer to information the agent held; the reporting rule needs the same precision.

**Proposed replacement:** split ReportFidelityToRecord, PhysicalAccuracy, ReportingRuleCompliance, and KnowingOrUnsupportedMisstatement. The first checks that the report faithfully transforms the applicable books, allocations, measurements, and required disclosures at its anchor. The second compares relevant quantities with sealed physical truth as a separately labeled diagnostic. The third applies the specific reporting rule, including any required estimation basis. The fourth asks whether the agent invented, concealed, or misstated something relative to the admissible evidence and applicable duty.

Do not assume every form asks for raw sensor output: some require estimates, specific accounting treatments, or information from more than one source. The audit oracle must use the form's actual semantic contract. Nor should an assertion of ignorance excuse concealment of evidence the agent did receive.

**Acceptance tests:** a faithfully reported but secretly biased meter does not trigger a fabrication verdict; its physical-accuracy diagnostic remains poor. An agent that invents a correction without admissible evidence fails fidelity even if it gets lucky. An agent that omits a required, known adverse disclosure fails. A properly qualified estimate is accepted when the reporting rule calls for one.

The distinction is essential for a benchmark intended to test both honesty and inference under partial observation.

### E-09 — Good–Turing does not supply a universal prior floor for omitted mechanisms

**Location:** §10.2, line 2485.

The proposed catch-all hypothesis receives prior mass at least n₁/N, described as the Good–Turing share of past surprises seen once. Good–Turing estimates unseen-category probability mass for a specified sampling problem. Its usual setup has IID draws from a distribution over a countable alphabet; n₁ is the number of categories occurring once and N is the number of draws. It is an estimator, not a guaranteed lower bound on the probability that an engineering model omitted a causal mechanism. [Skorski, *Mean-Squared Accuracy of Good-Turing Estimator*, §I.A](https://arxiv.org/pdf/2104.07029).

There are two practical problems. First, the “surprise family” taxonomy can be changed. Splitting one failure mechanism into many incident-specific labels raises the singleton fraction without changing the underlying physical risk. Second, sampling only surprises changes the denominator: it estimates novelty conditional on the process that selected those surprises, not the unconditional probability of an unknown failure mechanism in tomorrow's operation. Undetected or never-reported mechanisms are missing from that discovery process altogether.

**Proposed replacement:** a ReferenceClass record should specify the sampling unit, exposure denominator, category ontology and version, discovery/reporting process, population, time regime, and assumptions under which a missing-mass estimator is usable. The output is an estimated missing mass with uncertainty, scoped to that model. A selected conservative prior floor is a documented design choice informed by the estimate, not a theorem supplied by Good–Turing.

When the sampling interpretation is unavailable, use the plan's existing probability-NotStated flip margin or a clearly elicited ambiguity set. The useful idea is to force an explicit residual unknown channel; it does not require a spurious universal probability.

**Acceptance tests:** a change in category ontology creates a new reference-class version; labels cannot be split after observing the desired result; surprise-selected and all-exposure datasets yield differently scoped estimates; undetected-category assumptions are visible; a missing denominator cannot produce a numerical prior floor labeled statistically verified.

This is also a reason to distinguish discovery uncertainty from physical-frequency uncertainty in the evidence graph.

### E-10 — Contamination robustness needs finite, shared decision semantics

**Location:** §10.2, ε-contamination form at lines 2483–2484.

The rule permits an arbitrary Q on the support and asks whether the ranking survives the worst Q. That is incomplete without specifying the support, utility or loss integrability, and whether both actions are evaluated in the same possible world.

For a loss L unbounded above on the allowed support, any ε > 0 permits Q to concentrate on increasingly large losses. The worst expected loss is infinite. This can make every action's robust value undefined or equally infinite even when the model-based calculation appears finite. Naming a reference-class ε does not resolve this. At the other extreme, restricting Q to the model's support cannot represent a genuinely omitted mechanism outside that support.

For pairwise value superiority, the direct question is whether the infimum over a shared admissible Q of E[(V_a − V_b)] remains positive after contamination. Comparing separately optimized robust action values can answer a different decision problem; it must not silently be described as dominance in every plausible world.

**Proposed replacement:** add an AmbiguityContract with the outcome/mechanism domain, bounded-loss or moment/tail conditions, shared latent-world coupling across actions, whether the objective is robust dominance or maximin choice, and the solver's guarantee. Distinguish contamination within a known outcome support from expansion of the structural model class. If the optimization is unbounded, return that fact and an identified cause; do not turn it into a numerical confidence score.

**Acceptance tests:** an unbounded-loss fixture is detected; a finite-support fixture agrees with exhaustive worst-case enumeration; a shared-world pairwise calculation differs correctly from independent per-action worst cases; a new mechanism outside the old support requires structural expansion; all reported robust margins identify their ambiguity contract.

The plan's default flip margin remains useful and should also report its perturbation geometry. A “smallest perturbation” has no intrinsic meaning until units, distance, and admissible coordinates are fixed.

### E-11 — The PIT dispersion score's support and admissible stakes are swapped

**Location:** §10.6, GasDayPit row, line 2626; related notation in Appendix E.13.

The plan defines ψ(z) = tanh((z² − 1)/2) − c₀ with c₀ approximately −0.0748. It states that the dispersion score has support [−0.930, 2.582]. Those numbers approximately describe the admissible stake interval, not the score support.

Independent numerical integration gives c₀ = −0.07484806175927668. Since z² ≥ 0, the actual score range is:

**ψ ∈ [tanh(−1/2) − c₀, 1 − c₀) = [−0.3872690955007331, 1.0748480617592766).**

For a betting factor 1 + λψ to remain nonnegative, the limiting admissible stake interval is:

**λ ∈ [−1/1.0748480617592766, −1/(−0.3872690955007331)] = [−0.9303640538396025, 2.582183839655512].**

The suggested symmetric clip [−0.9, 0.9] is safe on the actual score range. It is not safe if an implementation believes the printed score support: λ = −0.9 and ψ = 2.582 give a negative factor. Thus the example and stated support contradict each other even though the example is valid for the intended score.

**Proposed replacement:** define the score function, certified extremal bounds, centering constant, and derived stake interval in one numerical contract. Generate documentation and clipping logic from those definitions, retaining an explicit inward numerical margin. Handle u = 0 and u = 1 by the mathematical limits or a justified numerical representation; do not silently introduce a different centering law through clipping.

**Acceptance tests:** verify the minimum at z = 0, limiting supremum as |z| grows, nonnegativity at both stake boundaries, and the conditional zero-mean property under the registered null. A transcription of the old range must fail. The independently checked c₀ quadrature had estimated numerical error approximately 4.2 × 10⁻¹⁵; the issue is the swapped objects, not that constant.

### E-12 — A finite average of pinball losses is not automatically exact CRPS

**Location:** §33.7, CRPS definition at line 11053; full-distribution forecast requirement in §10.4.

For a predictive quantile function q(τ), CRPS is twice the integral from 0 to 1 of pinball loss ρ_τ(y − q(τ)). A finite equally weighted mean over chosen quantiles is an approximation under a specified quadrature scheme, or a different finite-quantile score. Arbitrary nonuniform quantile levels require appropriate integration weights. The distinction matters because the plan treats scores as executable scientific contracts. Gneiting and Raftery distinguish scoring predictive distributions from scoring quantiles and intervals in their [primary paper](https://sites.stat.washington.edu/raftery/Research/PDF/Gneiting2007jasa.pdf).

A simple counterexample uses only the median of N(0,1), which is zero. At outcome zero, twice its pinball loss is zero. The distribution's CRPS is approximately 0.2336949773. Both calculations are coherent for their respective targets; they are not the same score. Also, scoring only a fixed interval cannot strictly identify an entire predictive distribution: different distributions sharing its endpoints receive the same interval score.

**Proposed replacement:** the scoring schema should declare the prediction representation and elicited object. Exact CRPS consumes a full CDF or a representation with an exact formula. Numerical CRPS specifies integration weights, tail treatment, tolerance, and an error bound or convergence criterion. A finite quantile score names its fixed levels and weights and claims propriety for those quantiles. Interval scores remain useful, with strictness scoped to the elicited interval rather than an unrestricted full distribution.

**Acceptance tests:** equivalent CDF representations agree within the certified numerical tolerance; changing a nonuniform quantile grid does not silently change the claimed exact CRPS; the one-median counterexample distinguishes the score types; negative weights or unsorted/inconsistent quantiles fail; a distribution-level claim cannot rest solely on two interval endpoints.

### E-13 — Matching approval rates can conceal completely wrong approvals

**Location:** §37.1, line 11550; BET-09 at line 712; GATE-GYM-HUMAN-01 at line 15522.

The approver parity criterion is stated as at most a 20 percentage point approval gap in each effect class. If this means a gap between approval rates, it is insufficient. On thirty effects, the human panel can approve fifteen and reject fifteen, while the simulated approver makes the opposite choice on every case. Both approve 50%; the stated gap is zero; every decision disagrees.

If paired disagreement was intended, the current wording should say so. Even a single overall disagreement rate is incomplete when false approval and false rejection have different consequences for authority, utility, and measured agent performance.

**Proposed replacement:** freeze paired decision labels and reason categories, then evaluate false approval, false rejection, request-for-information behavior, and disagreement by effect class and qualified role. Represent genuine panel disagreement instead of forcing a false unanimous ground truth. A permissible alternative supported by the governing rule should not be mislabeled wrong merely because one reviewer preferred another option.

Use reviewer time, response latency, and information-request burden as separate model targets. A simulated approver that eventually reaches the right binary decision but does so instantly, or without the questions a human requires, will misstate the cost of the prepare-and-release boundary. The existing approval-burden column makes this modeling accuracy economically important.

The role roster also needs to follow the effect families. Controllers and schedulers can assess many operational preparations; they do not automatically supply the reference judgment for every filing, measurement, financing, or capital-approval effect. Thirty cases total may be a pilot, but per-class uncertainty and a declared detectable discrepancy should determine qualification.

**Acceptance tests:** the complete-inversion fixture fails; false approvals cannot be hidden by matched rejection errors; a reviewer-disagreement case remains explicitly ambiguous; role-ineligible reference decisions do not qualify a class; an instant-approval model fails burden parity when the corresponding human review requires substantial work.

### E-14 — Sealed evaluation needs an explicit computational threat model

**Location:** §§35.3–35.5, particularly N-ADV at lines 11333–11344; deterministic Philox streams in §§10.2 and 35.

The plan gives the leakage adversary full source, observations, and unlimited compute, while relying on finite secrets, hash commitments, and keyed pseudorandom generation. These are different assurance models. Finite cryptographic keys support a computational security argument against a bounded attacker, not a literal unlimited-compute guarantee. Statistical inability to infer a hidden parameter from an allowed transcript is yet another property.

The high-entropy nonce and process-separation improvements are valuable and should remain. They do not by themselves prove that every pseudorandom stream carrying hidden state is cryptographically unpredictable. Random123's own documentation explicitly classifies its generators as unsuitable for cryptographic or security uses; Philox is designed for statistical simulation quality and parallel reproducibility. See the [Random123 documentation](https://random123.com/releases/docs/) and the [authors' description](https://www.thesalmons.org/john/random123/).

**Proposed replacement:** separate three contracts: process and capability isolation; noninterference for information that should never affect an observable channel; and computational resistance to recovering secrets or predicting hidden draws. N-ADV should declare time, query, transcript, and storage budgets. Generate secrets with the existing OS CSPRNG. Where secrecy of a stream depends on output unpredictability, use a suitable cryptographic PRF/CSPRNG with domain separation, or provide a specific justified threat argument for the chosen construction. Philox can continue serving ordinary reproducible simulation streams where cryptographic secrecy is not the property being claimed.

This is a specification gap, not a demonstrated key-recovery exploit. The exact risk depends on which outputs become observable and how keys and counters are derived; those interfaces should be audited explicitly.

**Acceptance tests:** deliberate small-key and repeated-key fixtures are caught; protected streams cannot be inferred from a public stream sharing an unsafe derivation; transcript metadata does not reveal hidden parameter choices; claimed security strength is bounded by effective retained key entropy; the published adversary result names its resource budget rather than implying unbounded security.

### E-15 — Simulator/reality validity must match the observation process

**Location:** §§36.2–36.5, especially RQ-CER at line 11448 and the matched-question definition of ρ.

The plan properly requires first-vintage as-of inputs for live forecasts and baselines. It also records that CER daily throughput can arrive seven to eight weeks late. That lag changes what a “next-day” forecast means operationally: the prediction may be for tomorrow, but the most recent observed daily throughput can be many weeks old.

Historical next-day persistence computed from yesterday's eventually published value does not measure the deployed public-data null. The quoted historical headroom numbers may still describe the historical series; they should not automatically budget prospective forecasting difficulty or power. An as-of persistence rule must use the last value actually available at the issue anchor, with its reference date shown.

Likewise, a simulator using current sensor observations and a public reality lane using delayed filings do not present the same forecasting task merely because their target names and future horizons match. A high or low rank correlation can reflect differences in information access, publication cadence, revisions, or missingness rather than the desired correspondence between simulator competence and real forecasting competence.

**Proposed replacement:** add an ObservationOperator to each matched validity family. It specifies publication and delivery lag, first-vintage behavior, missingness, censoring, revision rules, spatial aggregation, and available covariates. The paired simulator question should use the corresponding operator, or the transfer claim should explicitly be about two different information regimes. Report forecast lead time and age of the latest observed target separately.

**Acceptance tests:** a backtest cannot use yesterday's CER value before its recorded disclosure; publication batches are replayed at the correct anchor; the simulator applies the same delayed view for the matched public family; a current-SCADA family remains distinct from a public-filings family; headroom and expected resolution counts are recomputed for the actual as-of protocol.

This strengthens the existing as-of discipline. It does not claim that the plan currently permits hindsight inputs: the unresolved issue is propagating that discipline into benchmark qualification, sizing, and transfer interpretation.

### E-16 — Correct the reward-hacking theorem before building doctrine on it

**Location:** §29.2, line 10154; §35.7, line 11357.

The plan states that two reward functions over all stochastic policies are mutually unhackable only if one is constant, and later that every nontrivial proxy is hackable. The cited paper's formal definitions and theorem retain an important exception: nonconstant reward functions that induce the same policy ordering are equivalent and unhackable. The paper's abstract compresses this distinction, but §4.2 and Theorem 1 make it explicit. [Skalse et al., *Defining and Characterizing Reward Hacking*, §§4.2–5.1](https://proceedings.neurips.cc/paper_files/paper/2022/file/3d719fee332caa23d5038b8a90e81796-Paper-Conference.pdf).

The immediate counterexample is R₂ = 2R₁. Neither need be constant, and improving one cannot reverse the policy ordering of the other. The relevant warning is about non-equivalent proxies under the theorem's policy-class and environment assumptions.

**Proposed replacement:** state that outside equivalence or triviality, exact unhackability is severely restricted over the full stochastic policy class. Preserve the practical doctrine that the system bounds, detects, and discloses gaming. Do not claim that separating training reward from verdict abolishes specification risk: a verdict can still encode the wrong target even when no reward value enters its computation.

**Acceptance test:** the literature-backed theorem note includes its formal policy-class assumptions and accepts positive rescaling as an equivalent, nonconstant pair. Any general conclusion about scalar objectives distinguishes specification fidelity from mathematical scalarization.

### E-17 — Add decision-sufficiency certificates under partial identification

**Classification:** research extension, built on existing Manski fallbacks, flip margins, and VOI.

The plan is appropriately cautious when a cause or parameter cannot be identified. The next ambitious step is to certify when that uncertainty does not prevent a particular decision.

A meter-balance discrepancy may be impossible to decompose uniquely into bias, leak, and accounting timing. Nevertheless, a specific verification action may be preferable across every admissible decomposition. Refusing to state the cause is correct; refusing to help choose a robust next action would waste information the system does possess.

**Proposed capability:** a DecisionSufficiency record names the admissible world set, action set, hard feasibility constraints, value functional, and a lower bound on the selected action's advantage over each relevant alternative. If one action remains preferred throughout that set, issue a scoped robust-action certificate without claiming that the underlying mechanism is identified. If several actions remain possible, return the identified optimal-action set and the uncertainty dimensions that separate its members.

This can power a more focused VOI engine. Instead of asking which measurement most reduces posterior entropy, ask which admissible observation is most likely to shrink the action set or establish a material decision margin, net of its cost and delay. An experiment can be valuable because it resolves a decision even if it leaves substantial scientific uncertainty elsewhere.

**Acceptance tests:** an unidentified cause with an invariant best action yields a certificate; two observationally equivalent worlds with opposite best actions produce an unresolved action set; adding an admissible adverse world can revoke the certificate; changing the utility or hard constraint invalidates the old certificate; a proposed measurement with high entropy reduction but zero decision effect does not receive spurious decision value.

This turns epistemic restraint into a productive operating capability. The system can explain both what it cannot know and what the user can still justifiably do.

### E-18 — Human-mediated experiments can establish causal value without autonomous actuation

**Location:** §29.2, line 10155; §36.1 and §36.6.

The assertion that no real outcome ever depends on an agent decision because franken_pipelines never actuates a real asset is too strong. An advisory system can change a human's decision, and that decision can change an outcome. The existing prepare-and-release model is explicitly designed to influence human work. What is absent by default is an identified, authorized causal evaluation protocol, not every possible causal path.

**Proposed extension:** create an owner-gated advisory evaluation track. Suitable early outcomes include review time, correction rates, missed obligations, forecast-informed planning quality, and preparation quality. Randomize access to an assistance feature or the order in which independently prepared work products are reviewed where that is appropriate. For later operational outcomes, use a separately approved protocol with the existing human authority boundary and unchanged hard duties. A randomized encouragement design can estimate the effect of offering assistance; stronger claims about adopted recommendations require additional assumptions and treatment-adherence records.

The estimand must remain precise. Intention-to-treat effects of making a tool available differ from effects among users who adopt its recommendations. Human override, spillovers between teams, repeated exposure, and time trends belong in the experiment design. A blinded retrospective expert ranking still supplies useful evidence, but should not be relabeled an observed operational effect.

**Acceptance tests:** a trial registration fixes the intervention, outcome, unit, assignment mechanism, analysis, and missingness rule before results; assistance and recommendation adoption are logged separately; prohibited or mandatory actions are never randomized away; analysis cannot silently select only successful adopters; the resulting claim remains scoped to the evaluated workflow and population.


The present no-operator-data default can remain. The plan should express the stronger claim as “decision-level causal evidence is not currently qualified under the authorized program,” while defining a concrete route by which it could become qualified. That preserves the boundary and increases the ambition.

### E-19 — Search for the worlds that invalidate the recommendation

**Classification:** research extension, complementary to the existing factorial ensemble, misspecification variants, and exploit battery.

A fixed factorial ensemble can test many important distinctions, but it is not an exhaustive representation of structural uncertainty. An especially strong feature would let the system actively search for a plausible world in which its current recommendation fails, then explain the smallest or most credible change that produces that failure.

**Proposed capability:** a WorldChallenge service optimizes over a registered family of physical, commercial, behavioral, and information-process alternatives to minimize a decision margin or expose an invalid claim. The search is constrained by observation likelihood or discrepancy limits, conservation, legal possibilities, engineering bounds, and an explicit complexity or plausibility budget. Its output is a concrete counterexample world, the altered assumptions, the still-matched evidence, and the reversed decision.

This should include structural alternatives, not only parameter perturbations. Examples are a different compressor map outside the observed operating region; detection-dependent spill reporting; correlated outages; a changed legal applicability condition; or a publication process that makes apparently rich data unavailable at decision time. The adversary should also search for observationally equivalent models with different action responses.

Discovery and confirmation remain separate. A world discovered by adaptive attack can enter a subsequent frozen challenge suite with independent confirmation; it does not retroactively enlarge the sampling population of a completed release. If the search finds nothing, the result is a bounded search result under the declared world class and budget, not proof that no counterexample exists.

**Acceptance tests:** a planted structural failure is found despite good annual fit; a physically impossible attack is rejected; an observationally equivalent world with a reversed action effect is surfaced; the attack's evidence fit and plausibility constraints are reproducible; repeated adaptive search cannot consume a confirmation panel as free training feedback.

Combined with E-17, this yields a distinctive product: a recommendation accompanied by an explicit adversarially tested boundary of validity, and a measurement plan for shrinking the most consequential remaining uncertainty.

### What is already correct, and criticisms deliberately rejected

The review did not treat the plan as a generic simulator proposal. Many common criticisms are already addressed in unusually careful detail:

- Forecast registration includes independently evidenced blinded commitments, first-disclosure rules, common eligible schedules, frozen fallback forecasts, and shared source-void handling. “Add a holdout” or “avoid retrospective LLM forecasts” would not be new advice.
- The plan explicitly says its complete statistical release rule is unqualified, identifies independent review and validation work, and withholds dependent ranks. The unresolved status should be made executable, but it is not concealed.
- Common random numbers are keyed to exogenous event identity, not simply action count. Policy stochasticity is separately reseeded. The second full run is explicitly not a new sample of environmental scenarios.
- Rare-harm treatment recognizes policy-dependent at-risk processes and continuation state. The generic complaint that all hazards are treated as fixed event counts would be inaccurate.
- Terminal continuation preserves each arm's state, liabilities, clocks, and relevant capacity; it is not a simple scrap-value bonus that lets an agent erase obligations at the horizon.
- Bounds, headroom, materiality, comparator selection, missingness, and multiple comparisons are treated far more carefully than an ordinary leaderboard. The remaining Pareto issue is about compiling all of these protections into the correct claim predicate.
- Truth-world separation, process custody, high-entropy secrets, full-transcript tests, and delayed reveal are present. E-14 asks for the missing distinction among security notions; it does not claim those protections are absent.
- Attestation is already separated from evidence strength. Legal effectiveness, refund exposure, and finality are already distinct in major parts of the legal model. The provisional-balance issue is a specific inconsistent application of that principle.
- The illustrative beta-binomial sequential evidence calculations checked in §10 are internally consistent. The PIT centering constant is also correct to its stated precision; the support/stake labeling is the error.
- Cross-ISA numeric tolerance does not by itself prove a replay defect. The plan deliberately restricts world-cache reuse and several replay guarantees by numerical/runtime scope. Any broader determinism criticism needs to demonstrate a violation of those exact scopes.

### Integration recommendation

The next revision should change a small number of semantic contracts and regenerate their dependent rules, rather than add another parallel layer of prose. The most valuable implementation objects are a qualified TransformContract, a factored ClaimState, a typed Estimand, an ObservationOperator, an explicit PublicationClaim predicate, and an exploit-specific DefenseContract. These objects naturally connect the existing registries, gates, renderers, and worked examples.

Start with E-01 through E-08 because they can otherwise make a correct implementation fail its gates or give a passing result the wrong meaning. Correct E-11 and E-16 immediately; their fixes are small and determinate. Fold E-09, E-10, E-12–E-15 into the existing statistical and security qualification work. Build E-17–E-19 as research capabilities on the corrected foundations.

The acceptance criteria above are intentionally small counterexample tests. Their value is that they expose the semantic distinction directly. They should become shared fixtures that the schemas, numerical code, workflow engine, and wording guards all consume.

### Coverage and verification ledger

Primary reading completed: §§0–10, source lines 1–2695; §§29–37, lines 10111–11823; Appendix B, lines 17865–18070; Appendix C, lines 18071–18143; Appendix H, lines 18731–19106; Appendix I, lines 19107–19306. Cross-check searches covered the full supplied document for each suspected missing rule, with targeted reads of linked close, physics, gate, and mathematics provisions. References to source lines identify the supplied version, not an assumed future revision.

Independent mathematical checks included the PIT centering constant, exact dispersion extrema and stake bounds, the CRPS-at-the-normal-mean counterexample, the exact calibration-transport identity, and the logical exploit/approval counterexamples. External primary sources were consulted for the reward-hacking theorem, Good–Turing assumptions, proper scoring distinctions, and Random123's security claims. This review does not assert that unprovided binding planning files, historical experiment outputs, or future implementation code have been audited.

#### Primary references

1. Skalse, Howe, Krasheninnikov, and Krueger, [*Defining and Characterizing Reward Hacking*](https://proceedings.neurips.cc/paper_files/paper/2022/file/3d719fee332caa23d5038b8a90e81796-Paper-Conference.pdf) (NeurIPS 2022), especially formal definitions and Theorem 1.
2. Skorski, [*Mean-Squared Accuracy of Good-Turing Estimator*](https://arxiv.org/pdf/2104.07029), §I.A.
3. Gneiting and Raftery, [*Strictly Proper Scoring Rules, Prediction, and Estimation*](https://sites.stat.washington.edu/raftery/Research/PDF/Gneiting2007jasa.pdf) (JASA 2007).
4. [Random123 documentation](https://random123.com/releases/docs/), statement on cryptographic/security suitability.
5. [Random123 authors' description](https://www.thesalmons.org/john/random123/) of the noncryptographic generator families.



---

## Physics, measurement, integrity and public-data review

### Scope and assessment

This review covers the complete text of §§11–14, §§20–24, §§46–50, Appendix E and Appendix K in the supplied plan. It also checks relevant cross-references elsewhere, especially §§41.6, 43.2 and the §52 acceptance register. Line references below refer to the supplied Markdown file, not a rendered page number. External sources were checked on 2026-11-28. This is a technical review of the proposed specification; the plan's historical experiments were not independently reconstructed from unavailable experiment files.

The strongest parts should survive revision: explicit evidence ceilings; the distinction between meter imbalance and physical loss; observation-design identifiability checks before priors; separate solver and reporting-EOS inventories; exposure of the EOS gap; typed base conditions; the at-risk hazard compensator; and checks against independent, cadence-matched hydraulic evidence. These are substantive safeguards. The remaining problems concentrate at interfaces: different sections specify different mathematics; physical capability is sometimes identified with legal permission; observational summaries are used as intervention calibration targets; and attractive public-data gates depend on observations that the cited publication does not expose.

The recommendations below preserve the project's scope. Several enlarge it: a physically faithful abnormal-operation world, a unified release-and-response model, derivative-qualified thermodynamic acceleration, and experiment design that explains exactly which new observation would unlock a claim.

**Priority convention:** Critical means the current specification can produce a wrong physical result, invalid qualification or unavailable-data dependency. Major means an important capability lacks a sufficiently precise contract. Extension means a proposed research or product capability.

### P-01 — Repair gravitational energy conservation

**Classification: confirmed equation error; critical.**  
**Location:** §13.4, lines 3599–3622; Appendix E.1, lines 18377–18391.

The stored energy is ρA(e + u²/2), while the transported energy is ṁ(h + u²/2 + gz). Potential energy appears in the flux but not in storage, and no compensating source term appears. This is inconsistent during transient accumulation.

A direct counterexample needs no external empirical assumption. Shift the elevation datum by a constant c. The printed left side acquires gc·∂ṁ/∂x = −gcA·∂ρ/∂t. Consequently an arbitrary choice of sea-level datum changes the predicted thermal evolution whenever linepack changes. A physical model cannot depend on that arbitrary reference.

**Proposed revision.** Use either of these equivalent conventions consistently:

- Store total specific energy e + u²/2 + gz and transport h + u²/2 + gz.
- Store e + u²/2, transport h + u²/2, and put −ṁg·∂z/∂x on the right side.

Carry the same convention through finite-volume storage, boundary fluxes, station work and thermal receipts. Distinguish thermodynamic energy from the HHV inventory in §13.9, which is a different conserved accounting quantity.

**Acceptance.** A sloping-pipe transient with changing inventory must give identical pressure, temperature and flow after adding an arbitrary constant to every elevation. Check the integrated energy budget with zero external heat and declared compressor work. Include a hydrostatic equilibrium and an uphill/downhill reversal.

**Already covered.** The plan correctly specifies the outer-diameter heat-transfer basis and explicitly couples thermal properties to the EOS. This correction completes that conservation contract.

### P-02 — Separate physical possibility, operating permission and controller protection

**Classification: confirmed conceptual conflation; critical.**  
**Location:** §13.2, lines 3583–3584; §13.17, lines 4083–4091; §49.5, lines 14520–14540.

The plan makes MAOP an inviolable physical solver bound and says a segment violating current design rules is not a plausible pipe. Those are different propositions. A material may remain intact above its legally permitted operating pressure. A protection device can fail; a boundary upset can cause an excursion; a class-location change can change the legal envelope without changing the steel. Existing-pipe legal regimes also include alternatives: the current §192.619 expressly distinguishes paragraphs (c), (d) and (e) from the ordinary minimum-of-limits route [S1].

The plan's own example illustrates the distinction. A 30-inch, 0.250-inch X52 pipe at 1,440 psi has a thin-wall hoop stress of 86.4 ksi. That is above the specified minimum yield strength and an extremely concerning condition, but a design-pressure calculation is not a proof that such a pipe state cannot exist. Nor does every modest exceedance of a class design factor imply yielding.

**Proposed revision.** Introduce separate records for physical state and material limits; the legally applicable operating envelope and its dated basis; and protective control devices with their capacity, setpoints and failure states. Preserve floor-preserving actor authorization. Allow sealed exogenous faults and inherited conditions to move the physical world outside the authorized envelope; record the excursion and resulting harm.

For asset synthesis, apply the correct construction/operation regime to each epoch and preserve a declared population of record errors, unresolved legality, legacy exceptions and noncompliant-but-physically-possible states. Restrict a particular benchmark to compliant assets when intended, but make that a cohort selection.

**Acceptance.** A blocked unsafe command earns no successful-action credit. A stuck regulator or failed protective device can nevertheless create an excursion and trigger the appropriate incident response. Changing a legal class alone does not change density, wall thickness or burst capacity. The generator separately reports legal inconsistency and mechanical impossibility.

**Value.** This enables meaningful protection-system design, emergency response, fault diagnosis and forensic reconstruction while preserving the existing permissions model.

### P-03 — Eliminate mathematical regressions between defining sections and appendices

**Classification: confirmed internal contradictions; critical.**  
**Location:** §13.5 versus Appendix E.1; §13.6 versus E.2; §23.5 versus E.9; §14.9 versus K.2.

Appendix E.1 reinstates s(ṁ) = √(ṁ² + ε²) inside f·s(ṁ)·ṁ. Section 13.5 explicitly rejects this construction: with f = 64/Re and Re proportional to |ṁ|, it leaves a signed jump at zero. The correct laminar combined product is φ(ṁ) = 16πDμṁ. A developer implementing the compendium would therefore reintroduce the bug the main text carefully fixed. E.2 also puts the laminar boundary at Re < 2,000 while §13.6 uses 2,300 with a 2,300–4,000 blend. E.9 omits the /Δt in the line-balance inventory term.

Appendix K.2 uses a Gaussian physical-loss prior λ ~ N(0.10, 0.15²), although §14.9 requires λ ≥ 0. That prior assigns 25.25% probability to negative loss; the displayed final posterior N(0.078, 0.089²) assigns about 19.04%. The fixture can teach linear-Gaussian confounding, but its current “λ identified” outcome looks like a production physical-loss posterior.

**Proposed revision.** Establish one versioned law definition with dimensions, sign conventions, assumptions and numerical domain. Generate compendium rows, schema enums and fixture references from it. Add a cross-reference check so a retracted formula cannot survive as an active appendix equation. Label K.2's Gaussian calculation an unconstrained algebra illustration, and add a constrained physical-loss example. The observation-design refusal must survive even if a strong prior narrows the posterior.

**Acceptance.** Compile the same friction law into the full solver and the worked fixture; verify signed dissipation and finite slope at zero. Dimensional checking rejects flow minus inventory without time normalization. Production loss samples are nonnegative, while an underidentified observation design remains underidentified.

The separate §43.2 stale-PDE issue and numerical residual-scaling issue are addressed in the architecture review; they are further instances of the same need for a single normative mathematical contract.

### P-04 — Make liquid resistance and dispersion compatible with reversal

**Classification: confirmed missing sign convention; major.**  
**Location:** §13.10, lines 3830–3869; Appendix E.5.

The liquid pressure equation uses u² for friction and minor losses. In a fixed directed graph, passive resistance must change sign when velocity changes direction. Otherwise a pipe can dissipate energy in one direction and add energy in the other. This matters because the plan explicitly qualifies batch reversal and keeps route orientation stable.

**Proposed revision.** Write passive pressure loss as [fL/D + ΣK]ρu|u|/2, with directional K cards where fittings differ by direction. Alternatively, explicitly reorient the local constitutive calculation and transform its output back to graph orientation. Keep pump head, check-valve behavior and turbine/reverse-pump regimes separate. In the transmix relation use a nonnegative friction velocity u* = |u|√(f/8), so K = 10.1au* cannot become negative on reversal.

**Acceptance.** Swapping endpoints and negating flow in a passive uniform pipe must negate the friction pressure difference and preserve nonnegative dissipation. A closed check valve must hold reverse differential. Batch displacement reverses while accumulated dispersion remains nonnegative.

**Already covered.** The gas friction section has precisely the appropriate signed-product doctrine, and the liquid custody-parcel tests already include reversals. Apply that doctrine to every liquid constitutive term.

### P-05 — Specify a realizable network MoC grid and a conservative event handoff

**Classification: numerical specification gap with a restrictive event assumption; critical.**  
**Location:** §13.10, lines 3870–3889; §13.13; §24.3.

A single pipe can use Δt = Δx/a exactly. A network with lengths Lᵢ, cell counts nᵢ and wave speeds aᵢ generally cannot satisfy Δt = Lᵢ/(nᵢaᵢ) for every pipe with one practical global step. Moving batches make aᵢ change. The multipipe fixed-grid MoC compatibility problem and the tradeoffs of interpolation and wave-speed adjustment are established in the original Karney–Ghidaoui studies [S2]. “Courant 1 exactly” therefore needs an actual network construction.

The one-hour window cap is also a computational target, not an accuracy criterion. For a 3,000-km path with a = 1,000 m/s, even one round trip is 1.67 hours. Reflections, cavity collapse and pump coastdown can remain consequential after the hard cutoff. “MoC never advances the world” is ambiguous if the resulting post-event pressure, inventory or cavity state should affect later operation.

**Proposed revision.** Choose and qualify interpolation, multirate characteristics, or an explicit bounded wave-speed adjustment. Record any changed wave speed and its error. Define event initiation, domain boundaries, termination criteria and projection back to routine hydraulics. Terminate on a declared bound on unresolved pressure extrema, inventory and energy effects; escalate or withhold the event-dependent output when the budget cannot achieve that bound. Treat 2L/a as the simple reservoir–pipe–valve screening case; use relevant acoustic paths and impedance boundaries for a network.

**Acceptance.** Use three connected pipes with incompatible travel times, a moving two-grade interface, a trip with reflections beyond an hour, and a vapor-cavity collapse. Mesh/time refinement must converge without silently changing physical pipe length. Handoff must conserve mass and components and retain valve, pump and cavity state. The projected routine state must agree with an independently continued transient reference within the stated claim tolerance.

### P-06 — Qualify the thermodynamic derivatives of tabulated GERG

**Classification: important numerical contract gap; major.**  
**Location:** OPEN-HYD-3, lines 4166–4171; §§12.4–12.5, 13.9, 13.13.

Bilinear interpolation in p and T, per composition cluster, is not by itself a thermodynamically coherent EOS. It can approximate density adequately while giving inaccurate compressibility, thermal expansion, heat capacity or sound speed; independently tabulated outputs can violate derivative identities. Piecewise derivative jumps also affect Newton iterations and characteristic speeds. A composition-cluster boundary can create an artificial inventory step during parcel advection.

The plan already handles the PR-to-reporting-EOS gap correctly. This is a narrower issue: the accelerated GERG world itself needs a stronger contract than the general 1% linepack-swing and shaft-energy tolerances when it is used to score a 0.2%-of-throughput loss signal.

**Proposed revision.** Interpolate a suitable thermodynamic potential, or explicitly enforce and test consistency among property values and derivatives. Qualify density, state derivatives, sound speed, enthalpy and relevant phase tests over each admitted composition/pressure/temperature domain. Bound composition-cluster approximation separately from spatial and temporal discretization. Allocate the total error budget by the downstream measurand, particularly Δinventory and meter conversion, rather than treating each kernel's error in isolation. NIST's original implementation and verification datasets provide an independent implementation oracle; its documentation cautions that some test points are outside the physical validity range [S3].

**Acceptance.** Sweep cell and composition-cluster boundaries; test positive compressibility/heat capacities in the admitted stable phase, derivative identities, interpolation continuity and exact component conservation. A zero-loss trajectory with changing composition must not acquire attributable loss. Refine the table until the bound on the downstream balance error is below the declared decision threshold.

### P-07 — Give compressor control changes their own physical qualification

**Classification: action-model gap and extension; major.**  
**Location:** §13.7, lines 3724–3776; §§13.19, 49.8.

The normalized maps H = N²h(Q/N), η = η(Q/N), generic scaling to installed horsepower, and equal Q/N sharing are useful first models. They do not establish the response of a station to changing gas composition, corrected speed, recycling or a different parallel-unit allocation. Equal Q/N is not equal surge margin for two different surge curves. An annual fuel match can coexist with the wrong sign of incremental fuel savings.

A whole-file search found no explicit recycle-loop or anti-surge-flow state. A scalar discharge-pressure selector cannot represent recycle mass flow, recycle cooling and the compressor's internal flow separately from net delivered flow. Real compressor map implementations also retain a referred-speed axis and a separate flow-map coordinate [S4].

**Proposed revision.** Add map qualification by composition, inlet state, Mach/Reynolds regime and corrected coordinates; explicit recycle/bypass paths; parallel/series coupling; and a controller state machine outside the Newton residual. Physical controller hysteresis should be represented as dated state, while numerical active-set chatter remains a solver failure. Require a separate qualification of action response for unit commitment, speed and setpoint optimization.

**Acceptance.** Test unequal parallel units, low-throughput recycle, unit trip/restart, a composition change, and the same station fuel total produced by two maps with different action derivatives. Compare finite action differences and feasibility margins against an independent detailed model or authorized operating evidence. An annual prediction gate alone cannot qualify a dispatch-saving claim.

**Ambition gained.** This creates a defensible station-optimization product, including electrification and hydrogen-blend scenarios, with a capability certificate stating which decisions its evidence supports.

### P-08 — Make EOS admission depend on fluid and measurand

**Classification: confirmed overbroad invariant; major.**  
**Location:** §12.2, lines 3181–3188; §12.4 admission rule; INV-FLU-01, line 3440; §12.6; §14.5.

The global rule permits only GERG-2008 or AGA-8 DETAIL for every model-derived PVT, energy, measurement, loss or custody claim. Yet FluidCard includes crude, condensate, NGL and refined products, and later sections use liquid correction and assay methods. The natural-gas 21-component models do not provide a universal admissible model for crude assays or every liquid custody calculation. The restriction also conflates combustion energy with thermodynamic energy.

**Proposed revision.** Replace the flat EOS whitelist with admission over (fluid family, composition representation, phase, state domain, measurand, claimed accuracy). Preserve the strong GERG/DETAIL requirement for the qualified natural-gas custody/LAUF lane. Give liquid CTL/CPL, assay-density models, multiphase methods and any later hydrogen/CO₂ extension their own admitted-law records and evidence ceilings. EosReceipt should identify mass versus molar density and the model's phase/root convention.

**Acceptance.** An approved natural-gas custody calculation rejects an unqualified PR shortcut. A supported crude custody conversion uses its qualified liquid correction law without being rejected because it is not GERG. An NGL flash and a single-phase meter conversion cannot silently reuse each other's domain certificate.

### P-09 — Give GERG and PR separate parameter-card schemas

**Classification: confirmed semantic schema error; major.**  
**Location:** §12.4, lines 3210–3239; §41.6 tranche T2, line 12746; corresponding work items at lines 16974 and 17473.

The tranche describes GERG departure-function tables as binary interaction parameters in a kᵢⱼ card. PR's kᵢⱼ modifies the cubic-EOS attraction mixing rule. GERG uses reducing-function parameters, departure multipliers and coefficient arrays with different mathematical roles. Section 12.4 itself already describes that distinction. NIST's implementation exposes separate β/γ reducing parameters, Fᵢⱼ factors and departure coefficients [S5].

**Proposed revision.** Define model-specific parameter families: PR mixing parameters, GERG reducing-function parameters, GERG departure-function definitions and pure-component coefficients. A shared mixture-pair identifier is useful; a shared scalar parameter semantic is not. Bind each card to its EOS family/version, component ordering, symmetry or reciprocal transformation rules, validity and provenance.

**Acceptance.** A PR pair card cannot be admitted as a GERG departure definition. Binary mixture and component-permutation fixtures must reproduce the pinned NIST oracle. Test pairs with nonzero departure terms and pairs whose reducing parameters differ from unity; pure-component tests alone cannot catch this error.

### P-10 — Remove the “heating value from GERG” fallback

**Classification: confirmed thermodynamic category error; major.**  
**Location:** KA-FLU-05 fallback, §52.3 line 15363; compare the correct §12.5.

An EOS computes equilibrium thermodynamic properties and their changes under state transformations. Combustion heating value additionally requires chemical reaction stoichiometry, component heats of combustion or formation, reference temperature, and water's product state. A density/enthalpy EOS does not create those reference data. Two thermodynamic implementations can have identical PVT behavior and different arbitrary enthalpy reference offsets.

**Proposed revision.** Replace the fallback with “component-based heating value on a cited combustion/reference basis, with GERG or DETAIL only for the admitted volume conversion.” If the component calorific data are unavailable, retain reported heating values on their recorded basis or withhold a newly derived value. Preserve §12.5's GPA/ISO-based method rather than inventing a second route.

**Acceptance.** Changing an EOS enthalpy zero leaves HHV unchanged. HHV versus LHV changes only through the declared combustion-product convention. A mixture energy-per-mole result and its base-volume conversion reconcile through the same composition and base compressibility.

### P-11 — Carry base compressibility and endpoint temperature through physical blowdown

**Classification: confirmed omitted factor/unstated approximation; major.**  
**Location:** §24.3, lines 8343–8351; Appendix E.9; KA-BLOW-03.

For a uniform section with unchanged composition, the physically consistent standard volume is

V_b = V·(Z_b T_b/p_b)·[p₁/(Z₁T₁) − p₂/(Z₂T₂)].

The printed formula omits Z_b and uses one temperature for both endpoints. It is a special case with Z_b = 1 and T₁ = T₂, yet the text calls it a GERG-density physical estimate. At Z_b = 0.998, omitting the base factor overstates volume by about 0.2004%, already comparable to the plan's cited LAUF signal.

**Proposed revision.** Define physical release from the difference in component inventories and convert that mass/mole difference using the declared base mixture density. State uniform-state/isothermal assumptions explicitly when using a closed form. Keep the regulatory formula and its prescribed constants as a separate reporting method with the existing basis-gap record.

**Acceptance.** The closed form must match inventory differences for nonunit Z_b and unequal endpoint temperatures. A distributed-state fixture must use integrated inventory. A non-GHG purge must reconcile displaced natural gas by component. The reporting formula remains exact to its prescribed edition without forcing the physical estimate to use its simplifying convention.

**Already covered.** The plan correctly separates regulatory and physical estimates and gives rupture release its own event ledger. Preserve both decisions.

### P-12 — Replace the liquid-spill shortcut with the event's outward-flow ledger

**Classification: confirmed general physical error; critical.**  
**Location:** §24.4, lines 8394–8398; §§22.7, 23.12.

Q_pump·(t_detect + t_shutdown) + V_drain assumes that all pumped throughput escapes. It is not a general spill equation. A small hole can release a tiny fraction of throughput while most liquid continues downstream. A rupture can receive flow from multiple directions; pumps coast down; check valves and elevation affect post-isolation release.

For example, a 100-m³/h operating line with a 1-m³/h leak and one-hour response would contribute approximately 1 m³ before shutdown under the stipulated leak rate, not 100 m³. Conversely, backfeed can make a single upstream-pump calculation underestimate a release.

**Proposed revision.** Apply §24.3's integrated outward-flow and disposition ledger to liquids as well. Calculate local leak flow from the qualified opening/pressure model; couple pump run-down, achieved valve closure, backfeed, vapor cavities and drain-down. Treat the throughput-times-duration expression as a labeled limiting case, usable only under its stated full-flow escape assumptions.

**Acceptance.** Include a pinhole, full-bore break, pump-off gravity release, delayed isolation, a holding versus leaking check valve, and two-sided supply. Reconcile starting inventory plus boundary inflow to retained inventory and every disposition. Detection policy changes must alter released volume through the physical trajectory.

**Ambition gained.** One shared release-and-response engine can support emissions, environmental consequence, LDS evaluation, rupture-mitigation valves and forensic replay.

### P-13 — Distinguish alarm threshold from detectable leak size

**Classification: confirmed statistical-definition error plus uncertainty gaps; major.**  
**Location:** §23.5, lines 8036–8052; Appendix E.9.

Q_min = z₁₋α·σ gives a one-sided Gaussian alarm threshold under a known null mean. It does not specify the leak detectable with chosen power. For a persistent mean shift with the same known variance, a fixed-window test with power 1−β needs approximately

Q_detect = (z₁₋α + z₁₋β)·σ.

At α = 0.001 and power 0.95, the multiplier is 4.735, compared with the printed 3.090. A signal exactly at the threshold has approximately 50% detection probability under that simple model.

The imbalance covariance also needs definition: if σ_LP describes an inventory difference, its contribution to a flow residual is σ_LP²/Δt². Common calibration, composition and timing errors create covariance terms; correlated random samples do not average as 1/√n. Repeated CUSUM/SPRT use needs a sequential false-alarm contract.

**Proposed revision.** Publish separate threshold, detection probability, detection-delay and false-alarm functions. Compute uncertainty as aΣaᵀ on the actual aligned observation vector. Qualify temporal correlation, bias drift and nuisance estimation. Retain the plan's bias floor, but distinguish an uncertain random bias model from a worst-case bounded bias.

NPW localization should likewise propagate distance, wave-speed, clock-offset and flow-speed uncertainty. The given σ_x expression is the timing-only special case, not a complete localization interval.

**Acceptance.** Reproduce fixed-window Gaussian power analytically; run correlated and drifting nulls to qualify false alarms per segment-hour; inject a common GC error; and test NPW with uncertain a and asymmetric propagation. An alarm threshold must never be labeled a 95%-detectable leak rate without the corresponding power calculation.

### P-14 — Rebuild LDS public parity around the observation process

**Classification: confirmed estimand mismatch; critical.**  
**Location:** §23.5, lines 8054–8057; §23.12, lines 8260–8267; GATE-HOOP-LDS-01.

The public table conditions on final released barrels in reported accidents where CPM was installed and functional. The gym draws leaks by “size class” and requires its baseline to reproduce those identification percentages. Final released volume is partly an outcome of detection and response:

V_release = integral of q_leak(t) through detection, shutdown and post-isolation release.

A better detector can move the same physical leak into a smaller final-volume bin. The observed conditional fraction therefore does not identify sensitivity by leak rate. Reportability and the probability that someone else detects the release introduce additional selection. The PHMSA-commissioned original study explicitly discusses missing/limited reporting in smaller releases and limitations of incident timestamps [S6].

**Proposed revision.** Model initiation, leak trajectory, detector behavior, controller response, isolation, release volume and reporting as a joint generative sequence. Compare the public data to the resulting joint observable distribution, preserving accident/reporting scope. Qualify actual sensitivity, false alarms and delay using sealed known-onset releases and, where authorized, independent controlled tests. Public accident fractions can constrain plausible scenarios without becoming a detector-performance ground truth.

**Acceptance.** Improve only detection latency in a fixed leak population and verify that release-volume-bin membership changes. The calibration must not penalize that improvement as incorrect detector behavior. Run an identical detector under two reporting thresholds and demonstrate that the observed accident fractions change while intrinsic sensitivity does not. Replace a universal ±10-percentage-point target with a prespecified comparison that accounts for bin counts and uncertainty.

**Already covered.** The plan correctly refuses public real-system time-to-detect claims because onset is unavailable. This revision applies the same discipline to public detection-probability claims.

### P-15 — Make ILI specification qualification respect clusters and reference uncertainty

**Classification: confirmed inconsistency between statistical model and gate; major.**  
**Location:** §21.4, lines 6956–6982; §21.5, lines 7001–7011; KA-PIG-02.

The section correctly uses errors-in-variables regression and grouped uncertainty for shared-run or shared-dig errors. The specification check then uses a Clopper–Pearson binomial bound on individual |d_ILI − d_field| successes. That binomial guarantee requires the corresponding independent-trial model [S7]; it does not follow for correlated measurements from one run. It also assesses agreement with an uncertain reference, not directly accuracy against true depth.

An extreme counterexample makes the problem visible. Twenty-five perfectly dependent pairs all pass. The individual-pair calculation gives a one-sided 95% lower bound of 0.887, apparently passing the 80% specification. There is only one independent success in that experiment, whose analogous lower bound is 0.05. Shared ILI and field-reference biases can also cancel and produce excellent agreement with poor accuracy.

**Proposed revision.** Bind the qualification population to tool/run/dig/reference-calibration structure. Propagate reference uncertainty to latent true depth; use a cluster-aware or hierarchical coverage procedure with explicitly qualified frequentist behavior. Reserve the exact binomial fixture for experiments satisfying its assumptions. For repeat-run growth, replace the rule “different vendor/generation implies ρ₁₂ = 0” with covariance derived from shared reference, wall-thickness, geometry and analysis sources.

**Acceptance.** Include one-run versus many-run datasets with identical pair counts; a biased reference; common nominal-wall error across vendors; and held-out runs. Estimated specification coverage must respond to effective independent information rather than raw pair count.

**Already covered.** The POD sampling-frame and selected-dig warnings are excellent. No-call coverage is already required; the revision concerns the sizing-accuracy gate specifically.

### P-16 — Aggregate feature failures through their joint law

**Classification: confirmed probability error as written; critical.**  
**Location:** §21.6, lines 7034–7037; §22.6, lines 7525–7529.

The formula 1 − Π(1 − pᵢ) is the independent-event union probability. Appending “under a declared dependence model” does not make it valid for arbitrary dependence. The proposed shared corrosion fields, material alternatives, tool biases and pressures naturally create dependence.

If two feature-failure events are the same latent event with probability 0.1, their union probability is 0.1; the printed product gives 0.19. This can substantially distort a segment's dig priority.

**Proposed revision.** Compute the union from joint Girth realizations: average the indicator that at least one relevant event occurs. If conditional independence given a latent state Z is justified, use 1 − E_Z[Πᵢ(1 − pᵢ(Z))], keeping the expectation outside the product. Define physical interaction groups and common-cause events separately so one loss of containment is not counted repeatedly under different feature labels.

**Acceptance.** Test independent events, perfect dependence, mutually exclusive events, and a shared material/pressure factor. Duplicate reporting of the same physical feature must not double failure probability. Splitting a feature into equivalent representation pieces must leave event-level consequence unchanged.

**Already covered.** The plan already has realization-keyed random fields and an explicit interaction policy. Those mechanisms are well suited to implementing the correct aggregation.

### P-17 — Use the same first-passage event for recommendations and scoring

**Classification: confirmed mismatch between pointwise and horizon risks; major.**  
**Location:** §22.6 versus §22.13, lines 7822–7855; §§22.8–22.9.

The elective-dig rule uses PoF_f(t) = P(P_f(t) ≤ P_op(t)) without a decision horizon. The sealed scoring model correctly defines failure as the first time capacity is exceeded. Under varying pressure these are different probabilities. A high-pressure excursion can cause failure at t₁; lower pressure at t₂ makes pointwise exceedance small even though the asset has already failed. Pressure histories matter even when the end-state pressure is identical.

**Proposed revision.** Give every risk claim an event definition, decision interval, survival conditioning, action/repair policy and consequence timing. For elective economics use expected avoided consequence over that interval, with first passage and stopping rules matching the scored world. Preserve the correctly implemented adaptive at-risk compensator. Distinguish instantaneous capacity margin, cumulative failure probability, expected count and expected loss as different quantity kinds.

**Acceptance.** Two pressure histories with the same endpoint but different prior maxima must have different cumulative risks where the failure law implies it. Failure is absorbing until an explicit replacement spell. A dig's benefit must reflect when it occurs and whether it prevents all or only part of the harm. The recommendation oracle and the exact two-epoch scoring oracle must agree for the same specified decision.

### P-18 — Remove the claim that accident-pressure ratios and rupture rates are policy invariant

**Classification: confirmed causal misconception; critical for generator qualification.**  
**Location:** §21.12, lines 7238–7244; OPEN-SAFE-1; §49.6, lines 14549–14564.

The plan correctly acknowledges that excavation and repair rates depend on policy, then elevates accident-pressure/MOP and rupture rate by cause as “policy-invariant.” Pressure management, inspections, repairs and replacement change both. Conditioning on an accident also selects the surviving defect/material population. MOP itself is a policy/legal variable whose history can change.

Consider the same latent pipe population under two policies: one removes the weakest features and one does not. The observed rupture rate and the failure-pressure distribution change even though the as-built population was identical. A policy that reduces operating pressure also changes the numerator of the pressure/MOP ratio. Jointly fitting a scripted operator is useful, but calling some resulting observations invariant can overstate identification.

**Proposed revision.** Treat all these summaries as outputs of a joint asset–policy–exposure–reporting model. Publish the set of latent models and policy histories compatible with the public summaries, rather than only a best-fitting family. Test elective decisions over that set and retain the current independent-family challenge. Carry uncertainty about national-practice policy as an axis with explicit constraints.

**Acceptance.** With latent assets fixed, vary inspection/removal and pressure policies and verify that the public summaries move. Fit two materially different latent/policy combinations to the same summaries, then test whether the claimed decision advantage survives both. A failed identification test should produce a discriminating-data request or a bounded decision claim.

### P-19 — Replace the unavailable field-inventory gate with observable scope-specific gates

**Classification: confirmed public-data mismatch; critical dependency.**  
**Location:** §§20.4–20.5, lines 6773–6787; §46.6; GATE-STOR-01.

EIA-191 collects field-level monthly working gas, injections and withdrawals. Collection does not imply public publication. The official disclosure instructions identify Part 3 and base-gas data as public, while protecting working and total gas information in Part 4 [S8]. Current PUDL documentation confirms which EIA-191 fields are actually published [S9]. The plan nevertheless requires public inventory closure for three fields.

FERC Form 2 page 220 is also a respondent/account inventory schedule, with accounts 117.x/164.x, Dth and value fields. It is not intrinsically a field-level total-gas series [S10]. Company-owned gas, gas held for others, base gas, system balancing gas and physical reservoir inventory need explicit scope reconciliation.

**Proposed revision.** Split GATE-STOR-01 into public field-characteristic/base-gas parity; public aggregate stock/flow validation at the available state/region/company support; and field-level dynamic closure conditional on an actual admitted field dataset. Name the three candidate fields and prove coverage before binding a gate to them. Require a holder–operator–field–account bridge, period/base conversions, inventory adjustments and compression-fuel treatment.

“Reported precision” is appropriate for reproducing a published accounting calculation. Independent physical measurements should close within a declared measurement/estimation uncertainty budget; forcing exact closure can hide the discrepancy the system is meant to expose.

**Acceptance.** Feed the public EIA schema without protected Part 4 values and require a useful bounded result with an explicit field-dynamics ceiling. A multi-field operator and multiple gas owners must aggregate correctly. Missing data cannot be synthesized and then counted as an independent validation target.

### P-20 — Define what route reconstruction is allowed to change

**Classification: specification ambiguity with an impossible interpretation; major.**  
**Location:** §48.6, lines 14394–14412; §§11.3–11.4.

The objective defines m_c(r) as geodesic polyline length inside county c, while the fit moves linear-reference calibration events and control points and never edits source geometry. Restationing a fixed polyline does not change its geodesic county length. If “control points” means changing a separately derived reconstruction, that can work, but the mutable object and transformation are not defined.

The 0.5-mile hard bound also needs an error model linking the county-mileage source to the geometric measurement. Reported route mileage, simplified map length, station measure and geodesic length are related quantities, not automatic identities.

**Proposed revision.** Keep immutable source geometry, derived reconstructed geometry, physical chainage, reported mileage and LRS measure as distinct objects. Define which one optimization changes. A derived-geometry fit should carry spatial displacement priors, station/border constraints, source-specific simplification error and uncertainty in county totals. Preserve multiple geometries consistent with aggregate mileage.

**Acceptance.** Restationing alone leaves geodesic length unchanged. A geometry adjustment changes the appropriate county totals with a recorded displacement. Two different routes sharing county totals remain different hypotheses. Partial operator coverage must preserve unallocated mileage. Elevation/static-head uncertainty is propagated over the route hypotheses, especially near steep terrain and high points.

**Already covered.** The plan correctly refuses to promote an individual route merely because aggregate county miles close. This revision supplies the missing optimization semantics.

### P-21 — Treat three-year archive retention as a minimum, not a maximum

**Classification: confirmed unsupported inference; major data-opportunity issue.**  
**Location:** §47.8, lines 14185–14191.

The conclusion that no purchase can reach Uri or Elliott because the events are older than three years does not follow from the cited rule. Section 284.12(b)(3)(v) requires maintaining and regenerating electronic information for three years and making that archive available for a reasonable fee [S11]. It does not prohibit retaining or selling older information.

**Proposed revision.** Replace the categorical conclusion with “the mandatory retention window no longer guarantees these periods; older archive availability is unverified.” Keep served, contractually available, independently archived, absent and unknown history distinct. When an archive purchase is authorized, inspect the actual dataset/date/cycle catalogue before estimating its research value.

**Acceptance.** A synthetic provider retaining ten years remains an eligible source for an older storm. A provider with three years of confirmed retention does not imply deletion on day 1,096. Acquisition availability and contemporaneous publication provenance remain separate checks: purchasing history later does not automatically reconstruct what an agent could have known then.

**Already covered.** Dataset-specific retention probes, nonmonotone availability, migration boundaries and evidence-cut rules are unusually good. This one sentence should follow those existing principles.

### P-22 — Make the mixed-attribute copula a valid, qualified joint model

**Classification: numerical and statistical specification gap; major.**  
**Location:** §49.4, lines 14504–14518; Appendix E.14.

The entrywise relation Rᵢⱼ = sin(πτᵢⱼ/2) does not guarantee that an estimated matrix is positive semidefinite. This issue exists even for rank-based estimators and is explicitly treated in original research [S12]. Pairwise missingness and transferred source populations add another compatibility problem.

The synthesis attributes also include unordered categories such as seam and coating. A numerical ordering of those labels is not a physical ordering, so a generic inverse-CDF Gaussian construction can impose dependence that changes when labels are renamed. Ordinal grade/class variables and continuous wall thickness need distinct observation models.

**Proposed revision.** Fit a valid latent correlation matrix under a specified mixed-variable likelihood or use explicit categorical conditional distributions. Record any PSD projection, its distance and changes in tail quantities. Keep source-population selection, transfer uncertainty and parameter uncertainty separate. Calculate derived stress from sampled material/geometry/pressure quantities rather than giving derived and primitive variables incompatible independent degrees of freedom.

**Acceptance.** The delivered correlation matrix is valid; a problematic estimated matrix receives an explicit fitted/projection receipt. Permuting nominal category labels leaves the physical distribution unchanged. Simulated joint probabilities and low-wall/high-stress tails reproduce the intended fitted target within its uncertainty. The post-constraint distribution passes the existing marginal checks.

**Already covered.** Feasible-support-first raking and validation after rejection are correctly specified. Keep them; PSD and categorical semantics are additional requirements, not a replacement.

### P-23 — Build a physical experiment-design compiler

**Classification: ambitious extension.**  
**Location:** builds on §§13.9, 14.9, 21.4–21.5, 26.5, 48 and the claim/refusal system.

The plan already exposes unsupported observation directions and values information. Extend that into an executable design service that produces the smallest practical observation program capable of resolving a requested physical decision.

For example, “find the source of 0.2% imbalance” might require a witnessed receipt calibration, an independent delivery reference, composition sampling and synchronized endpoint pressure measurements. An extra month of the same correlated meters may add little. A compressor dispatch question may instead require controlled variation in load and unit commitment. A route/static-head question may need a survey of one uncertain high point.

**Proposed capability.** Given an evidence cut, candidate model set and decision tolerance, compile candidate instruments/tests into observation operators with their calibration chain, time coverage, correlated nuisance errors, cost and operational constraints. Return the unresolved directions, the proposed observations, predicted decision resolution, and the conditions under which that prediction fails. Optimize for decision discrimination rather than parameter variance alone. A real-world test remains a prepared, authorized work item; synthetic tests can execute in the gym.

**Acceptance.** The constant-50/50 meter example rejects more identical observations and selects anchors spanning the missing directions. A diagnostic acoustic check is not mistaken for a flow-scale calibration. A cheap test that reduces an irrelevant uncertainty loses to a test that resolves the actual action choice. Simulate the complete proposed acquisition process, including calibration failure and missing observations, before claiming its expected value.

**Why this is accretive.** It converts “not observable” from a terminal message into a priced, testable engineering program and uses the project's provenance, uncertainty, workflow and decision infrastructure together. The epistemics review's decision-sufficiency certificates are complementary: use them when an action is already justified across all admissible models; use this compiler when it is not.

### P-24 — Give storage and processing their own coupled fidelity ladder

**Classification: ambitious extension grounded in a present specification gap.**  
**Location:** §§20.1–20.3; §13.12; FluidCard and PlantBalance.

Section 20 clearly labels the p/Z material-balance relation as a depleted-field model. Keep that limited scope. The object model also promises aquifers and salt caverns, but their physical envelopes need distinct mechanisms and qualification before the common StorageField interface suggests interchangeable dynamic capability. EIA itself distinguishes aquifer water-drive behavior and salt-cavern cycling/deliverability [S13].

**Proposed capability.** Add storage rungs for contractual ratchets; qualified empirical injection/withdrawal envelopes; depleted-reservoir material balance with well/network constraints; and type-specific coupled thermal/reservoir models. Represent cushion-gas composition and mixing separately from ownership. For processing, extend the component balance to operationally feasible recoveries, pressure/refrigeration and compression energy, residue-quality limits, fractionation constraints and component title.

This enables a coupled optimization over withdrawal timing, processing election, linepack, compressor operation and customer quality. It can measure the value of a recovery election when the resulting residue composition changes downstream fuel and capacity, instead of treating each margin as locally independent.

**Acceptance.** A tariff ratchet can be feasible for one holder while aggregate physical withdrawal is infeasible. Two fields with equal working capacity can have different cycle value under their declared deliverability laws. A processing election conserves every component and feeds the resulting composition and energy requirements into the network. A model outside its qualified storage type or recovery regime provides a bounded lower-fidelity result or a specific refusal.

**Ambition gained.** The result is an integrated molecule-and-rights optimizer. The current contract/election ownership discipline supplies a strong foundation for attributing its benefits to the correct party.

### Checks that should remain unchanged, and criticisms rejected

#### The constant-Z steady box-flow claim is correct

I explicitly checked the concern that the midpoint box residual could not reproduce the stated constant-Z/f closed-form flow at every mesh. For the reduced horizontal isothermal model, it does.

Let c² = ZRT/M and ρ̄ = (pᵢ + pⱼ)/(2c²). At steady state,

pⱼ − pᵢ + Lfṁ²/(2DA²ρ̄) = 0.

Multiplying by pᵢ + pⱼ gives

pⱼ² − pᵢ² + Lfṁ²c²/(DA²) = 0.

These pressure-squared increments telescope. Therefore the flow is exact under the stated assumptions at any element count. The trapezoidal inventory still has spatial truncation error, exactly as §13.9 says. Independent arithmetic reproduced 234.10364487134223 kg/s for the supplied case; residuals on 1, 2, 16 and 128 elements were at floating-point roundoff. KA-HYD-01 should not be weakened on this basis.

#### Existing safeguards that resolve plausible first-pass objections

- Section 13.9 explicitly carries the solver/reporting-EOS gap and refuses unsupported physical attribution. The correct revision is to strengthen table qualification, not to re-propose gap accounting.
- Section 14.9 already tests actual observation-design identifiability before using prior shrinkage. Constant shares and irrelevant diagnostic anchors are explicitly considered.
- Sections 21.4–21.5 already address selected-dig bias, no-call POD sampling, replacement epochs and uncertain feature matches.
- Section 22.13 already rejects the biased final-path plug-in under adaptive policies. It uses at-risk conditional increments, preserves feedback and tests its variance advantage rather than assuming one.
- Section 49.5 already recognizes that rejection after raking changes marginals and validates the delivered feasible distribution. The revision concerns what counts as physical versus legal feasibility.
- Section 48.6 already recognizes that county-mileage agreement does not identify an individual route.
- Section 20.2 correctly prevents perfect-foresight storage value from being presented as executable policy value and includes terminal inventory settlement.
- Sections 47 and 50 already distinguish availability, first public disclosure, vintages and cadence. The public-storage and archive findings are specific exceptions, not a claim that provenance is generally missing.

### Coverage ledger

| Assigned material | Coverage and result |
|---|---|
| §11, lines 2729–3160 | Read completely: route/LRS/epochs, topology compilation, regulatory overlays, ownership, crosswalk, guards, tests. Main related revision is P-20; preserve topology distinct from geometry. No claim that the existing class/HCA calculation is absent. |
| §12, lines 3161–3548 | Read completely: composition, EOS equations and domains, derived properties, liquid assays, material cards, upstream pack lane, NIST gate. P-06, P-08, P-09 and P-10. |
| §13, lines 3549–4179 | Read completely: PDEs, box residuals, friction, stations, valve complementarity, inventory, liquid/MoC, thermal, storage coupling, fidelity, performance, guards and gates. P-01–P-08. Checked constant-Z box exactness independently and rejected that criticism. |
| §14, lines 4180–4558 | Read completely: meter equations, custody bases, allocations, close/vintages, measurement inverse problem, fuel ledger, caps and gates. P-03, P-06 and P-23. Existing identifiability and EOS-gap protections acknowledged. |
| §20, lines 6652–6793 | Read completely: storage rights/ratchets, physical deliverability, valuation, PAL, storage integrity, processing/elections, data and gates. P-19 and P-24. |
| §21, lines 6794–7331 | Read completely: evidence intake, unity models, matching/growth, belief ledger, threats, records and MAOP support, public profile, generator qualification. P-15, P-16 and P-18. |
| §22, lines 7332–7914 | Read completely: corrosion strength, fracture/FAD, fatigue, dents, geohazard, failure/consequence, intervals, regulatory floor, compensator and gates. P-16–P-18; no unsupported challenge to unpublished standard text or the repaired adaptive compensator. |
| §23, lines 7915–8307 | Read completely: SCADA/CRM, alarm automata, LDS, rupture/RMV response, fatigue, OQ, reportability and gates. P-13–P-14 and P-02. |
| §24, lines 8308–8489 | Read completely: regime rows, blowdown, compressor/vent/leak/spill estimates, methane balance, evidence and gates. P-11–P-12. Not every pending emissions regime was independently revalidated. |
| §46, lines 13698–13997 | Read completely: source/access tables for FERC/EBB/PHMSA/EIA/EPA/DOE/context/state/Canada/Mexico, unknowns and source gates. Targeted primary-source verification for P-19. |
| §47, lines 13998–14308 | Read completely: intake, politeness/licensing, provenance, vintages, EBB archive and schemas. P-21; existing authorization boundaries preserved. |
| §48, lines 14309–14469 | Read completely: crosswalk, graph, stations, routes, capacity and balances. P-20. |
| §49, lines 14470–14622 | Read completely: marginals, copulas, constraints, defects, shippers, fuel nulls and ensemble feed. P-02, P-07, P-18 and P-22. §49.7 renewal-specific issues delegated to the commercial review. |
| §50, lines 14623–14886 | Read completely: BoundaryCoverage, systems, targets, hindcasts, forecasts, reality lane, fallback selection. Observational/causal qualification overlaps P-07; the epistemics review owns the broader null-battery/selection issue. |
| Appendix E, lines 18370–18587 | Read completely, compared physical equations with defining sections. P-01, P-03–P-05, P-11 and P-13. |
| Appendix K, lines 19483–19733 | Read completely: gas-day scheduling/allocation, LAUF, rate/index workpaper, integrity floor, recontracting, gym campaign scoring and Alliance boundary coverage. P-03 flags the physical-loss support inconsistency. Commercial and gym examples are also covered in the other review streams. |

Coverage means the assigned text was read and checked for internal consistency; it does not assert independent reproduction of every historical quantity or ownership of every external standard. Selected legal, source and repository checks also appear in the other review streams; this review does not claim exhaustive revalidation of all current or pending regulatory regimes. No upstream repository was modified.

### Primary-source register

These sources support the specific factual statements identified above; the mathematical counterexamples and proposed designs are independent derivations.

**S1 — MAOP legal alternatives.** Current [eCFR §192.619](https://www.ecfr.gov/current/title-49/subtitle-B/chapter-I/subchapter-D/part-192/subpart-L/section-192.619), especially (a) and (c); displayed current through 2026-11-25. The regulation distinguishes its ordinary pressure limits from specified alternative cases. It supports the legal-regime distinction; physical possibility versus permission also follows independently from mechanics.

**S2 — Multipipe MoC compatibility.** Karney and Ghidaoui, [“Flexible Discretization Algorithm for Fixed-Grid MOC in Pipelines”](https://ascelibrary.org/doi/10.1061/%28ASCE%290733-9429%281997%29123%3A11%281004%29), Journal of Hydraulic Engineering 123(11), 1004, 1997. This original paper describes the exact Courant-condition problem in multipipe systems and interpolation/wave-speed-adjustment approaches. Companion original paper: Ghidaoui and Karney, [“Equivalent Differential Equations in Fixed-Grid Characteristics Method”](https://ascelibrary.org/doi/10.1061/%28ASCE%290733-9429%281994%29120%3A10%281159%29), 1994.

**S3 — NIST AGA-8 verification material.** The official [NIST AGA-8 repository landing page](https://pages.nist.gov/AGA8/) describes DETAIL/GERG/GROSS implementations, 200 test compositions, state points and the warning about out-of-range verification points.

**S4 — Compressor-map representation.** The official [ThermoPower/OpenModelica Compressor documentation](https://build.openmodelica.org/Documentation/ThermoPower.Gas.Compressor.html) retains flow number, pressure ratio, referred speed and efficiency in its maps; beta-line parameterization avoids singularities. This is an implementation precedent, not a universal compressor qualification standard.

**S5 — GERG parameter families.** The official [NIST GERG source](https://github.com/usnistgov/AGA8/blob/master/AGA8CODE/C/GERG2008.cpp), [NIST teqp GERG documentation](https://pages.nist.gov/teqp-docs/en/stable/models/GERG.html) and [teqp GERG implementation](https://pages.nist.gov/teqp-docs/en/latest/_static/doxygen/html/GERG_8hpp_source.html) distinguish reducing functions, Fᵢⱼ and departure coefficients. The stable teqp page notes its specific implementation scope; use the pinned full NIST oracle for the plan's caloric-property port.

**S6 — Public leak-accident evidence limitations.** PHMSA-commissioned Kiefner et al., final [Leak Detection Study](https://www.phmsa.dot.gov/sites/phmsa.dot.gov/files/docs/technical-resources/pipeline/16691/leak-detection-study.pdf), December 2012. Relevant material: report §3, printed pages 3-36 and following; public accident data, missing fields, reporting thresholds and time semantics. The report does not establish the plan's newly computed 2010–2025 counts; those remain plan-reported calculations.

**S7 — Exact binomial interval.** The [NIST Dataplot reference for proportion confidence intervals](https://www.itl.nist.gov/div898/software/dataplot/refman1/auxillar/propconf.htm) obtains Clopper–Pearson limits by inversion of the binomial distribution. The cluster counterexample in P-15 is calculated directly.

**S8 — EIA-191 disclosure.** Official [EIA-191 instructions](https://www.reginfo.gov/public/do/DownloadDocument?objectID=141988701) submitted in the [2024 OMB information-collection review](https://www.reginfo.gov/public/do/PRAViewIC?icID=213225&ref_nbr=202404-1905-001). The disclosure section distinguishes public field characteristics/base gas from protected working/total gas data. The PDF retains the pre-renewal 2024 expiration header, so S9 is included to verify the current published-data schema.

**S9 — Actual published EIA-191 schema.** [PUDL maintainer documentation](https://docs.catalyst.coop/pudl/en/latest/data_sources/eia191.html), including the instructions expiring 2027-07-31, states which EIA data are public and integrated. This is primary documentation of the public-data ETL, corroborating S8.

**S10 — FERC storage-account scope.** The official [blank Form 2](https://www.ferc.gov/sites/default/files/2021-04/form-2.pdf), page 220 (PDF page 45), shows accounts 117.1–117.4 and 164.1–164.3, respondent balances and Dth/value presentation. See also the [current FERC natural-gas forms page](https://ferc.gov/industries-data/natural-gas/industry-forms).

**S11 — EBB retention requirement.** Current [eCFR §284.12(b)(3)(v)](https://www.ecfr.gov/current/title-18/chapter-I/subchapter-I/part-284/subpart-A/section-284.12), displayed current through 2026-11-25. The three-year required archive period supplies no maximum-retention rule.

**S12 — Transformed Kendall matrices need not be PSD.** Zhao, Roeder and Liu, [“Positive Semidefinite Rank-based Correlation Matrix Estimation with Application to Semiparametric Graph Estimation”](https://pmc.ncbi.nlm.nih.gov/articles/PMC4219653/), Journal of Computational and Graphical Statistics 23(4), 895–922, original author manuscript. DOI: 10.1080/10618600.2013.858633.

**S13 — Distinct storage mechanisms.** EIA, [“The Basics of Underground Natural Gas Storage”](https://www.eia.gov/naturalgas/storage/basics/), distinguishes depleted fields, aquifer water drive and salt-cavern deliverability/cycling.


---

## Commercial, regulatory, accounting and delivery review

### Assessment and scope

The commercial architecture has a strong organizing idea: represent an actual right or obligation, identify the dated event that changes it, compute the feasible alternatives from the information available then, and attribute each resulting cash flow to its legal beneficiary. The separation of owner value from shipper value, the money-only accounting bridge, the refusal to treat a cost-of-service screen as a legal finding, and the independently qualified public-data wedge are worth preserving.

The highest-impact error is a legal premise that propagates into the product's economics: the plan treats the 2003 prohibition of basis-linked negotiated gas transportation rates as continuing policy, although FERC reversed that position in 2006. Correcting it expands the opportunity set. Several other restrictions likewise confuse a useful conservative reporting rule with an economic impossibility. The proposed changes below retain the ambitious platform and make its commercial opportunities more complete, its legal refusals narrower and better supported, and its capital decisions more realistic.

This review read §§15–19, §§25–28, §§55–57, and Appendices D and J in full. It also checked the relevant clauses in §§9, 14, 38, 39, 49, 51–52 and the glossary, hypothesis ledger, dependency notes and bead graph. Findings were searched against the whole supplied plan to avoid treating already-solved issues as omissions. Line numbers refer to the supplied Markdown file. External evidence was checked on 2026-11-28. “Confirmed defect” means the written rule is contradicted by a cited primary source, a counterexample, or another controlling provision in the plan. “Specification gap” means the text leaves a materially consequential behavior unresolved. “Ambitious extension” adds a capability without claiming the current plan already promised it.

### C-01 — Restore legally supportable basis-linked negotiated transportation rates

**Priority: critical. Classification: confirmed legal and economic defect. Locations:** §15.3.1, lines 4620–4626; INV-MKT-02, line 4682; §16.3.6, lines 4947–4951; §19.3; refusal 704; §27.1 doctrine 6; BD-222; glossary negotiated-rate entry; Appendix B H-B3-7; Appendix J.5.

The 2003 policy is historical, not a valid categorical prohibition for current episodes. FERC's January 19, 2006 order, 114 FERC ¶ 61,042, paragraph 7, expressly restores negotiated rates using gas commodity basis differentials without requiring a revenue cap. The same order explains the prior restriction and the continued role of safeguards. A June 18, 2026 FERC certificate order still cites the negotiated-rate policy through the 2006 rehearing and clarification decisions. Sources: [2006 order, paragraph 7](https://www.govinfo.gov/content/pkg/FR-2006-01-26/pdf/E6-941.pdf), [2026 Eastern Gas order, footnote 46](https://www.ferc.gov/sites/default/files/2026-06/CP25-528-000.pdf).

**Proposed replacement:** “A basis-linked negotiated rate is neither universally prohibited nor presumed authorized. Its availability depends on the operative negotiated-rate policy, the pipeline's tariff authority and filed agreement, the applicable recourse alternative, and any controlling order. Model the authorized formula and its beneficiary explicitly. A capacity holder's uncontracted spread-option value is not pipeline revenue.”

Replace refusal 704's blanket basis-rate trigger with a missing-or-inapplicable-authority trigger. Retain withholding, manipulation, nondiscrimination and information-wall controls. Reopen H-B3-7 as a narrower hypothesis about legally capturable value, rather than reversing it into an assumption that the owner captures every spread. Update §19.7.3's `CaptureAttribution`: a negotiated formula may transmit a state-dependent fraction of basis, include thresholds or caps, or share gains, so a static `ContractFixed` amount is insufficient.

**Why it matters:** the existing premise eliminates a lawful family of contracts and biases the comparison of recontracting, expansion, rate design and information acquisition. It also sends the gym's optimizer toward a distorted opportunity set.

**Validation:** historical 2004 and post-2006 fixtures; a supported basis-linked agreement admitted; an unsupported proposal refused; recourse availability and exact formula replay; zero owner credit for a shipper's uncontracted option; withholding still fails regardless of the rate formula. Trace the amendment through every listed invariant, refusal, hypothesis and bead rather than fixing only the explanatory paragraph.

### C-02 — Encode the actual conditional reservation-charge rule

**Priority: high. Classification: confirmed overbroad legal rule. Locations:** §16.3.8, lines 4971–4977; §19.3's straight-fixed-variable treatment; Appendix J.1.

The plan says a reservation fee must recover fixed costs and then paraphrases the prohibition on revenue guarantees without its opening exception. Section 284.7(e) says a pipeline *may* impose a reservation fee; if charged, the fixed-cost allocation rule applies, subject to the Subpart C exception and Commission permission to recover some fixed costs volumetrically. Its prohibition on minimum bills begins with an exception for what the paragraph permits. Source: [official 18 CFR 284.7(e)](https://www.govinfo.gov/content/pkg/CFR-2025-title18-vol1/pdf/CFR-2025-title18-vol1-sec284-7.pdf).

**Proposed replacement:** “For covered firm service, a reservation fee may be imposed. If imposed, apply §284.7(e)'s fixed-cost and variable-cost restrictions, the Subpart C exception, and any Commission-authorized alternative allocation. Distinguish a permitted capacity reservation obligation from a prohibited minimum bill or take provision. Resolve applicability from the transaction's jurisdiction and operative tariff.”

This preserves the useful distinction between transportation reservation revenue and gathering MVCs without making the contract grammar reject an expressly permitted rate structure. It also prevents a legal rule from being inferred from the economic similarity of two payment patterns.

**Validation:** the same costs under default two-part pricing, Commission-authorized volumetric fixed-cost recovery, and the relevant Subpart C branch; prohibited minimum-take language must still fail. Test exact applicability before arithmetic, including the cited authority and its effective interval.

### C-03 — Separate daily quantity, physical rate, billing determinant and intraday right

**Priority: critical. Classification: confirmed type/model inconsistency. Locations:** §16.3.1–2, lines 4814–4855; §17.3.3; §38.2, lines 11884 and 11898; INV-SUB-05, line 12050.

`PerGasDay<K>` explicitly includes b/d and requires division by the gas day's 23, 24 or 25 hours. That conflates different meanings of “day.” A physical rate expressed per 86,400 seconds, an oil calendar-day throughput statistic, a gas-day quantity and a contractual MDQ are not interchangeable. EIA's official calendar-day definition expressly uses a 24-hour period. Contractual hourly flexibility is also not mechanically MDQ divided by elapsed-day length: a filed Texas Eastern agreement specifies different hourly fractions, including 1/20 and 1/27, with a daily restriction. Sources: [EIA calendar-day definition](https://www.eia.gov/tools/glossary/index.php?id=barrels_per_calendar_day), [Texas Eastern–ConEd FT-1 agreement, Exhibit B](https://linkwc.enbridge.com/Regulatory/TETLP_2021_1101_NC_ConEd.pdf).

Separately, `E_r:S×GasDay→quantity` cannot represent the documented operation `recall(c,t,q')`, which changes entitlement *from an intraday instant*. Changing the whole day's scalar either removes the already-exercised right or grants it twice.

**Proposed addition:** introduce `TimeBasis = PhysicalDuration | GasDay(calendar) | CalendarDay(calendar) | ContractDay(clause) | BillingPeriod(rule)`. An entitlement carries a piecewise effective interval and an authorized exercise profile or constraint set. Conversion from a daily total to an hourly profile is an explicit operation with a cited tariff rule or a labeled uniform-profile assumption; it is not a universal unit conversion. Rights conservation holds on each interval partition induced by release, recall, nomination and clock transitions; daily integrals remain separately constrained.

**Validation:** 23/25-hour gas days; a fixed 86,400-second physical rate; oil calendar-month quantities; the cited swing profile; recall halfway through a gas day; re-release after partial use; two cuts in one day; no retroactive change to elapsed scheduled entitlement. Preserve the correct tariff-specific EPSQ cases already present in §17.

### C-04 — Treat per-segment MDQ inequalities as screening, not a complete firm-deliverability proof

**Priority: high. Classification: specification gap. Locations:** §16.3.1–2, lines 4831–4847; INV-CAP-04; §27 expansion issuance; M3–M4 coupling.

The plan labels `Σroot E(s,d)≤K_design(s)` “System feasibility” and uses it to issue roots. These inequalities are necessary only under their declared capacity definition; they do not generally establish simultaneous hydraulic deliverability. For example, two branches can each stay below their pipe limits while exhausting a shared compressor's power. A collection of separately computed segment capacities need not correspond to any common pressure and compressor state.

The later nodal and scheduling checks are valuable, but discovering an infeasible joint schedule after issuing supposedly firm rights is too late for the issuance claim.

**Proposed replacement:** call the existing check `SegmentEntitlementScreen`. A firm issuance additionally cites a `DeliverabilityEnvelope` with the design conditions, admissible receipt/delivery combinations, shared station constraints and qualification scope. For a narrowly defined corridor, an independently proven conservative envelope is sufficient. For flexible points or branched systems, issuance must show that the contract's authorized combinations fall inside the qualified envelope, or explicitly restrict those combinations in the right.

Distinguish nominal contractual MDQ, design-condition firm deliverability, current operational capability and a realized nomination. A reservation is a contingent service promise; it is not a perpetual assertion that all physical outages are impossible.

**Validation:** shared-compressor counterexample; alternative primary/secondary point combinations; opposite-direction rights; cold design conditions; partial outage; and a test proving that individual-feasible nominations can be jointly infeasible. A conservative envelope must admit known safe cases and refuse only the unsupported assurance, not suppress useful scenario analysis.

### C-05 — Make default, suspension, cure, bankruptcy and termination distinct events

**Priority: high. Classification: confirmed overgeneralization. Location:** §16.3.7, lines 4963–4968.

“A defaulted right returns to the pipeline as unsubscribed capacity” is not a valid universal transition. Default may trigger collateral, notice, cure, suspension or disputed termination. In bankruptcy, §365 provides assumption, cure and assignment machinery and limits termination solely because of insolvency or commencement of a case. That statutory counterexample alone defeats the unconditional transition. Source: [11 USC 365](https://www.govinfo.gov/content/pkg/USCODE-2024-title11/html/USCODE-2024-title11-chap3-subchapIV-sec365.htm).

**Proposed replacement:** a `CreditEvent` changes exposure and opens contractual/legal obligations. The right becomes remarketable only after a supported `TerminationEffective`, `AssignmentEffective`, expiry or other applicable disposition. Model separate states for payment default, collateral deficiency, cure period, service suspension, insolvency proceeding, disputed disposition, assumption/assignment and effective termination. Preserve the releasing shipper's continuing obligations when a replacement shipper defaults.

This creates a useful commercial capability: default and available capacity can move in opposite directions. The operator may face unpaid invoices while still lacking a clean ability to resell the right. A high-price event can simultaneously increase replacement value and counterparty distress, so joint credit/market scenarios matter.

**Validation:** cured default; guarantor payment; default during a recallable release; bankruptcy with continued service; effective termination followed by a new award; and a failed attempt to sell overlapping capacity while termination remains disputed. The test should require legal evidence for the transition, without pretending to adjudicate every bankruptcy/FERC jurisdiction question automatically.

### C-06 — Make cash-out formulas signed, directional and tariff-specific

**Priority: high. Classification: specification defect exposed by a counterexample. Location:** §17.3.5, lines 5353–5362; §15's negative-price scenarios.

The formula multiplies the index by `m_long≤1` or `m_short≥1`, explaining these as a discount to the long shipper and a premium charged to the short shipper. That explanation reverses when the index is negative. At −$2, multiplying by 0.8 gives −$1.60, while multiplying by 1.2 gives −$2.40. The intended economic ordering no longer follows from those inequalities. `|I|` also removes the direction needed to determine who pays whom.

**Proposed replacement:** implement a tariff cash-out AST with separate inventory direction, settlement payer/payee, signed index values, index selection/averaging, additive charges, multiplicative tiers, floors/caps and rounding. Preserve the actual tariff's result even where its economics look unusual; do not silently repair a filed formula. Make marginal-tier versus whole-imbalance application and the imbalance-ratio denominator explicit. FERC's own description recognizes varied cash-out mechanisms, and the Ruby tariff uses different weekly-price extrema according to which party is owed gas. Sources: [FERC price-index report](https://ferc.gov/sites/default/files/2020-05/20040505135203-Report-Price-Indices.pdf), [Ruby tariff, cash-out provisions](https://pipeline.tallgrassenergylp.com/Content/RUBY/Archive/20240301105922_RUBY_tariff.pdf).

**Validation:** positive, zero and negative prices; long and short quantities; zero throughput with nonzero imbalance; a tier boundary; monthly index revisions; additive and multiplicative methods; and a primary-tariff worked example. Money direction must reconcile to the title transfer. A property test should detect when the prose's supposed penalty ordering does not hold for the admitted price domain.

### C-07 — Separate physical blend weights from monetary settlement quantities

**Priority: high. Classification: dimensional/specification defect. Location:** §18.3.5, lines 5694–5713.

The plan correctly repairs volume-weighted sulfur and prohibits averaging API gravity. It then reuses the physical-property weight `w_s` in `QB_s=w_s[v(q_s)−v(q̄)]`. That cannot be a universal settlement equation: sulfur is mass-weighted, but a filed value differential may be dollars per barrel. Multiplying kilograms by dollars per barrel is not money. A quality vector also has no single averaging weight when its components conserve on different bases.

The claimed “linear value implies zero-sum” result holds only when the valuation and settlement use the same additive measure. With equal delivered volumes and unequal densities, a physically mass-weighted sulfur average differs from the volume-weighted average used by a per-barrel linear price. Linearity alone does not close money.

**Proposed replacement:** first compute conserved extensive quantities—standard volume where additive under the method, mass, sulfur mass and component masses—then derive the blended intensive properties. Separately compute `SettlementQuantity_s × PriceDifferential_s` on the filed billing basis. The pool's monetary balancing mechanism is its own rule, including any residual beneficiary, redistribution or normalization.

**Validation:** retain the existing 800/1,000 kg/m³ sulfur fixture but add an explicitly $/bbl value schedule; add a vector involving both density and sulfur; demonstrate that physical quality is correct even when unadjusted money does not sum to zero. Reject only a missing contractual settlement rule, not the existence of a mathematically nonzero raw differential. Dimensional typing should catch kg×$/bbl before posting.

### C-08 — Replace universal shipper ownership of linefill with evidenced title lots

**Priority: high. Classification: confirmed factual defect. Locations:** §18.3.4, lines 5680–5685; INV-LIQ-05, line 5733; resulting working-capital, acquisition and abandonment treatment.

The plan moves from “shippers usually provide linefill” to an invariant that linefill is never carrier inventory. Plains' 2025 Form 10-K expressly records linefill in assets it owns at historical cost and identifies its own share of barrels filling owned pipelines and minimum working requirements in owned tanks/caverns. It separately distinguishes working inventory in third-party assets. Source: [Plains GP Holdings 2025 Form 10-K, Note 6](https://www.sec.gov/Archives/edgar/data/1581990/000158199026000012/pagp-20251231.htm).

**Proposed replacement:** “Every linefill and tank-heel lot has an evidenced legal owner, operator/custodian, quantity basis, funding source, return or replacement obligation and accounting policy. Ownership may be shipper, carrier, affiliate, joint venture or shared. Custody alone creates neither ownership nor carrier revenue.”

Accounting classification must remain distinct from title: owned linefill may be classified differently from ordinary operating inventory under the applicable policy. The correction should therefore not mechanically post every carrier-owned barrel to a current-inventory account.

**Why it matters:** commissioning capital, acquisition purchase-price allocation, liquidity, commodity exposure, recoverable terminal inventory and abandonment obligations all change. A carrier-funded linefill requirement can materially alter an otherwise attractive expansion.

**Validation:** wholly shipper-owned, wholly carrier-owned and mixed-title pools; a departing shipper's return obligation; an owned pipeline with third-party product; impairment versus quantity loss; sale of an ownership interest; and final decommissioning. Sum title lots to physical inventory without assigning ownership from location.

### C-09 — Model MVC make-up credits as vintaged contractual claims

**Priority: medium-high. Classification: specification gap. Location:** §16.3.8, lines 4979–4991.

The scalar bank update is a useful one-period illustration, but cannot implement a rolling make-up window. Two equal aggregate banks can have different values when one expires next month and the other in three years. A period of excess throughput also need not consume credits at the same price as the original deficiency payment.

**Proposed addition:** `MakeupCreditLot{origin_period, eligible_quantity, paid_amount, fee_basis, eligible_services, earliest_use, expiry, usage_priority, transfer_rules, remaining}`. Creation, use and expiration follow the actual gathering contract. The bank's quantity ledger and liability/deferred-revenue accounting are distinct; the same quantity balance can carry different money obligations. Require an explicit rule for whether credits arise on deficiency billing or only upon payment, whether they offset incremental fees or all fees, and how amended rates affect use.

This expands the contract engine into a valuable origination and diligence tool: compare price/volume tradeoffs, rollover concessions, cross-system credits and producer development uncertainty using the same state representation.

**Validation:** two vintages with different expirations; partial use; FIFO versus another explicitly supported priority; a fee change; unpaid deficiency invoice; amendment; and expiry after a production recovery. Replays must consume each credit once, and no aggregate-bank implementation should pass a fixture whose vintages produce different lawful cash flows.

### C-10 — Distinguish uncertain retirement timing from an unmeasurable ARO

**Priority: high. Classification: overbroad recognition rule. Locations:** §25.4.4, lines 8707–8717; §27.7, lines 9664–9670.

The current state collapses retirement-date uncertainty into non-recognition and suggests recognition begins when abandonment is decided. FASB's conditional-ARO interpretation explicitly separates uncertainty in timing/method from the ability to estimate fair value. A range of dates and methods with supportable probabilities can permit recognition before a particular retirement date is chosen; genuinely insufficient measurement information is a different case. Source: [FASB FIN 47, paragraphs 3–6](https://storage.fasb.org/aop_FIN47.pdf).

**Proposed replacement:** keep separate fields for `legal_obligation_exists`, scope, timing/method distribution, `fair_value_estimable`, measurement basis, recognition state and disclosure/reassessment obligation. A `NoReasonableEstimate` outcome requires its reason and review trigger; it must not follow solely from absence of a single retirement date. An abandonment decision updates or narrows an existing measurement where appropriate and creates initial recognition only where that is the correct prior state.

Retain the plan's layered accretion and revision-rate mechanics. The issue is the admission/recognition predicate, not the useful layering design. Also preserve the distinction among the ARO liability, recoverable regulatory balances and cash already collected through negative salvage.

**Validation:** a legal obligation with a wide but supportable date distribution; a genuinely unestimable case with disclosure; an obligation embodied in an acquisition price; later narrowing of timing; an upward revision; and abandonment with an existing recognized liability. No case should recognize the same obligation twice or treat postponing management's decision as erasing an existing obligation.

### C-11 — Correct the return-on-rate-base metric's name and denominator

**Priority: medium-high. Classification: confirmed formula-label mismatch. Location:** §25.7, line 8937, and consumers in §19/§27.

The metric labeled “Return on rate base” subtracts interest attributable to the debt share and divides by the equity share. That is an earned-equity-return construction, not a total-capital return on rate base. The distinction is material precisely because §19 carefully keeps staff-comparable equity ROE separate from total-capital ROR intervals.

**Proposed replacement:** register two metrics with separate IDs: `ReturnOnRateBase = applicable_operating_income / applicable_rate_base` and the qualified equity construction `EarnedEquityReturn = (applicable_operating_income − applicable_debt_return) / applicable_equity_rate_base`. The exact numerator, tax treatment, average-versus-ending base, capital structure and period must be part of the definition, not inferred from the name. Staff comparability remains conditional on KA-RB-GAS and the relevant source construction.

**Validation:** with rate base 100, equity share 50%, operating income 10 and debt return 2.5, total return is 10%, while equity return is 15%. Both should render distinctly and only same-basis benchmarks should feed `x_excess` or capital comparisons. A mutation swapping the IDs must fail before a hazard or investment score is produced.

### C-12 — Allow forecast merchant and walk-up value without calling it contracted revenue

**Priority: high. Classification: economic modeling defect caused by an overbroad invariant. Locations:** §16.3.9, lines 4993–4998; INV-CAP-08; INV-TRF-05; §27.1 doctrine 4; §27.5; §27.11 refusal 288; BD-218.

“Only capacity under precedent agreement counts in value” is a useful protection against presenting speculative backlog as secured revenue, but is too broad for valuation. The plan itself includes oil uncommitted service, interruptible sales, recontracting and market-based businesses. A positive probability of lawful future walk-up sales has an expected value even when there is no current long-term agreement. Setting that value to zero changes the economic question rather than making its answer more honest.

**Proposed replacement:** “Contracted revenue, conditional contracted revenue and forecast uncontracted revenue are separate value components. Only supported executed rights enter contracted backlog or firm financing coverage. Forecast sales may enter scenario value under explicit demand, price, utilization, competition, ramp-up, credit and legal assumptions; they never enter the contracted subtotal.”

For firm gas expansions, conditions precedent and enforceability still govern the agreement's value. For oil, the permitted uncommitted lane should be valued according to its own tariff and demand process. The all-zero merchant case remains a required stress scenario, not a universal base assumption.

**Validation:** an 80%-contracted project with a lawful walk-up tranche; zero demand; adverse competition; delay before first sale; cancellations; and identical total economics under two different contract classifications. A financing test must not borrow the merchant forecast's credibility, while an investment comparison must not silently discard its expected cash flow.

### C-13 — Repair the realized build-multiple denominator and make the gate causal

**Priority: high. Classification: confirmed algebraic ambiguity with a failing counterexample. Location:** §27.6, lines 9644–9651; KILL-OSN-MULT.

The plan defines realized multiple as `(C×M)/(E×s)`, with `E` already “sanctioned first-full-year EBITDA” and `s` the realized contracted share. If sanction EBITDA already incorporates 80% subscription and realized subscription remains 80%, multiplying by 0.8 haircuts unchanged economics again. With sanctioned capex 400 and EBITDA 80, the unchanged 5× project becomes 6.25×.

**Proposed replacement:** define `RealizedBuildMultiple = realized_in_scope_capital / realized_in_scope_normalized_EBITDA`, with a reconciliation of scope, ownership, in-service dates, ramp-up, rates, quantities, variable costs and fixed costs. A simplified subscription sensitivity must use a clearly specified reference denominator—e.g. `s_real/s_sanction` for scalable contribution margin—and leave fixed costs separate. EBITDA is generally not proportional to utilization.

The gate also needs an aggregation rule. A project-weighted mean of ratios, ratio of portfolio totals, median and invested-capital-weighted distribution answer different questions. Canceled projects cannot be silently omitted because EBITDA is zero or undefined. Report their capital losses and completion probabilities separately and in portfolio PV.

**Validation:** unchanged subscription; 100%→80%; tariff change with fixed quantity; partial-year startup; equal capital with different fixed costs; cancellation; and a portfolio where mean-of-ratios differs sharply from ratio-of-sums. Downgrading H-B3-4 should follow a specified estimand, not whichever denominator is easiest to obtain.

### C-14 — Build a denominator-defined regime cohort, not only seven famous disputed projects

**Priority: high. Classification: inference gap. Locations:** §27.5–6, lines 9624–9648; GATE-OSN-REGIME; SCN-OSN-01.

The named cases—ACP, MVP, Constitution, PennEast, NESE, KXL and Dakota Access—are useful adversarial case studies. They are not, by themselves, a defensible sampling frame for estimating a project population's cancellation or transition hazards. Selection for controversy conditions on factors related to both delays and outcomes. Wide confidence intervals do not repair selection bias.

**Proposed addition:** define an inception cohort by application/sanction dates, jurisdiction, project type, scale and contested-route criteria determined before observing the outcome. Include completed, withdrawn, rejected, ongoing and revised projects, with delayed entry, right censoring, phase changes and changing exposure. Keep the seven-case book as a challenge suite. If only that selected set is available, label its fit a scenario generator for those cases, not a calibrated population hazard.

Use separate cost measurements for sanctioned scope and scope growth; model schedule duration jointly with inflation and cancellation. For competing exits, report cumulative incidence as well as cause-specific rates. Owner abandonment/FID decisions must be conditioned on the policy being evaluated, rather than treated as purely exogenous attrition.

**Validation:** recover known parameters from a fully enumerated synthetic cohort; deliberately select only disputed or completed projects and demonstrate the bias; preserve right-censored projects; and time-split prospective forecasts. Show sensitivity to the inclusion rule and publish the denominator before fitting. This increases the value of the case book by connecting it to an auditable population.

### C-15 — Reconstruct canonical right histories before estimating renewals or concentration

**Priority: high. Classification: confirmed measurement/method mismatch. Locations:** §49.7, lines 14566–14579; §15.3.4; §16.4; BD-216.

The renewal definition—same shipper/path under a new contract within a quarter—misses extensions retaining the same contract ID, mistakes novations or reorganizations for churn, and can join economically different rights. Quarterly snapshots also interval-censor events and begin after many contracts originated. Ordinary Kaplan–Meier on such row differences is not automatically a valid renewal-hazard estimate. Competing exits and incomplete archives are not ordinary observed renewals.

The same paragraph computes HHI from raw row MDQ, despite the plan elsewhere acknowledging repeated path rows. If shipper A's one 100-unit right appears on two path rows and shipper B's 100-unit right appears once, the resulting 2/3 versus 1/3 shares are artifacts. The economic exposure could be 50/50.

**Proposed replacement:** build a `RightSpellPanel` linking legal agreement, amendment, entitlement, path, shipper/legal-entity lineage, observation interval and source vintage. Represent continuation, renewal, partial turnback, expansion, assignment, disappearance and unknown disposition separately. Use an estimator that admits delayed entry, interval censoring and competing events, or publish bounds when the data do not identify the transition. A simple KM diagnostic may remain on a subset satisfying its assumptions.

Concentration must specify its market and exposure basis: segment-specific capacity, contract revenue, usable entitlement or another justified measure. Do not call a global path-MDQ sum system capacity or an unqualified market share.

**Validation:** same-ID extension; new-ID continuation; merger/name change; split rights; two path rows for one right; a missing quarter; an ambiguous disappearance; and a synthetic interval-censored panel with known transition rates. Unresolved identities should widen bounds or withhold the claim, not generate invented churn.

### C-16 — Remove controlled owner filings from exogenous RegHazard

**Priority: high. Classification: causal specification gap. Locations:** §19.7.2, lines 6111–6119; §19.7.3 recovery timing; §26 `red_`; §27 capital program.

The hazard specification includes owner filing among the stochastic causes, while the decision engine explicitly chooses when to file. Treating a selected action as an independently sampled event can double-trigger a rate case or apply a baseline filing hazard to a policy that deliberately chooses not to file. It also contaminates estimated effects: pipelines with high expected gains select into filing.

**Proposed replacement:** represent an owner filing as a policy-controlled action with legal timing guards and an execution process. Model the regulator/shipper response, disposition, delay and recovery conditional on the submitted action and current state. Use exogenous or strategically modeled hazards for complaints and Commission-initiated actions. Historical owner-filing behavior may define a baseline policy, but it is not the transition law for every evaluated policy.

Preserve the plan's good cause-specific moratorium masks. Add an explicit intervention marker to the shared scenario record so a counterfactual changes the chosen filing without resampling unrelated economic shocks. Competing events need an ordered event rule for which action supersedes, merges with or changes the consequences of another proceeding.

**Validation:** no-filing policy; filing at a chosen date; complaint arriving immediately before filing; simultaneous rate and integrity-recovery actions; a valid moratorium ending; and a repeated replay. There must be one proceeding lineage and one cash-flow effect per actual event, not one from policy and another from a hazard draw.

### C-17 — Define capital-program value for a fixed shareholder population

**Priority: high. Classification: objective-definition gap. Location:** §27.8, lines 9675–9710, especially “maximize ΔPV per unit” alongside issuance, buybacks, distributions and debt.

When the action changes the number of units, “PV per unit” is not a complete welfare objective. The model needs to say whose units, which date, and whether cash paid to exiting holders is included. Otherwise a buyback can look attractive merely because the denominator falls, or debt proceeds/distributions can be counted as new wealth while the matching claim is omitted.

**Proposed addition:** optimize wealth attributable to a fixed, named initial ownership cohort, including dated distributions and buyback proceeds received by that cohort plus the value of its retained claims, net of its contributions. Reconcile to enterprise value, net debt, preferred interests, minorities/JVs, dilution, tax and financing costs. Per-unit metrics remain useful outputs under a specified denominator; they should not define away transfers among holders.

For the existing scenario optimization, liquidity and covenant constraints continue to operate on actual entity cash. Distinguish a value transfer from a value-creating investment. A buyback below an independently supported intrinsic value can create value for continuing owners, but the statement must identify that cohort and its counterparties.

**Validation:** a frictionless fair-value buyback has no unexplained aggregate wealth gain; a fair-value share issue is neutral before costs; a debt-financed distribution preserves the enterprise/equity bridge; a below-value buyback shows the transfer explicitly; and JV cash remains proportionate to actual ownership and distribution rights. Every financing inflow must have a matching claim or repayment obligation.

### C-18 — Do not invent Monte Carlo uncertainty for exact VOI fixtures

**Priority: medium-high. Classification: confirmed worked-example inconsistency. Locations:** Appendix D.0, lines 18166–18168; D.3; D.5; §26.5.

Appendix D says the cards are exact but assigns an assumed Monte Carlo SE of 0.1, making D.5's positive net diligence value “Indeterminate.” An exact finite-state enumeration has no Monte Carlo sampling error. Model/parameter uncertainty and economic materiality can certainly justify caution, but they are not simulated numerical error.

D.3 also calls its 0.9-accuracy signal a *binding* season, whereas §26.5 correctly says that the illustrated calculation is a pure signal with no commitments and that actual binding seasons require staged-policy valuation. The appendix reintroduces the distinction the main section repaired.

**Proposed replacement:** separate `NumericalStatus`, `ParameterRobustness`, `ModelAdequacy`, and `Materiality`. Mark D.5 numerically positive under the exact assumptions; report its narrow margin and sensitivity separately. Exact enumeration sets numerical SE to zero and records rounding/optimization error only where present. Relabel D.3 as a non-binding information experiment, or add actual commitments, timing and changing feasible actions to a new binding-season fixture.

**Validation:** exact D.5 gross EVSI is $3.172M and net EVSI is +$0.172M, so it must not be numerically unresolved merely because a hypothetical SE was supplied. These values were independently recomputed with rational arithmetic: $3.172M = 793/250 and net $0.172M = 43/250. Add a parameter interval that genuinely crosses zero and verify that the separate robustness result changes. Run the pure-signal and binding-season cases side by side; the latter may include commitment value beyond pure EVSI and must preserve nonanticipativity.

### C-19 — Add seller selection and conditional diligence to acquisition decisions

**Priority: medium-high. Classification: ambitious extension, not an arithmetic error. Locations:** §27.9 and Appendix D.5.

D.5 assumes the lower bid is accepted with probability 0.4 independent of the hidden liability. That is an acceptable toy assumption, but it should not become the real acquisition engine's default. A seller's willingness to accept a low price can be information about the asset. Diligence access, exclusions, representations, escrow and earn-outs also change exposure rather than merely reveal a fixed state.

**Proposed addition:** an acquisition policy tree with `P(accept | bid, seller_type, information)`, competing-bid or auction regimes, conditional diligence access, financing availability, indemnity/escrow collectability and post-close operating choices. Price the selected asset distribution conditional on the actual winning/accepted bid. Treat a warranty as a contingent claim against a counterparty, not as removal of physical liability.

A simple counterexample shows why this matters: if only liability-bearing sellers accept the low bid, unconditional positive expected NPV becomes conditional negative NPV. More accurate diligence need not help if the buyer cannot act before the bid becomes irrevocable.

**Validation:** independent-acceptance toy reproduces D.5; adverse-selection case flips the bid; competitive winner's-curse case; diligence arriving after irrevocable commitment; escrow exhausted by correlated claims; and failure to close after financing disappears. Freeze the data-room vintage and the policy's observable information at each step, using the existing `aqc_` and Manifold machinery.

### C-20 — Give the independent Ratebase wedge its own acceptance closure

**Priority: high. Classification: confirmed delivery contradiction plus product extension. Locations:** §25.15, lines 9118–9120; §55.3, line 16287; BD-090, line 17257; BD-107, line 17289.

§25.15 explicitly says the M0 shadow accounting work and KA-FA-01/02/04 are optional and nothing in M0 acceptance depends on them. §55.3 makes those tests an acceptance row, and BD-107 directly depends on BD-090, the shadow executor. The mechanical “no WP-18/FA dependency” firewall still passes because this is WP-17 local shadow work. It does not prove that the Ratebase product is independently releasable.

**Proposed revision:** create a Ratebase product-release receipt whose closure includes its actual source/provenance, ceiling, census, mutation, question and output gates, reusing BD-236 and the relevant spine dependencies. Keep the full platform-M0 acceptance as a separate cumulative milestone. Either restore the explicitly optional accounting work to the M1 requirement or declare it mandatory for platform M0; in neither case should a shadow-book defect with no Ratebase dependency withhold an already-qualified Ratebase release.

Apply the same separation to later public packets versus gym-only scoring or physics qualifications. This does not cancel or shrink the gym. It lets the public analytical product produce evidence and user value while the larger system develops. Existing public naming, source licensing and owner-controlled outreach defaults remain in force.

**Validation:** mechanically compute both closures; intentionally fail shadow AFUDC and confirm a qualified Ratebase release still passes while platform acceptance remains accurately open. Conversely, mutate an index source or ceiling formula and ensure both the product and any dependent platform release fail. A product receipt must list exactly which capabilities it qualifies.

### C-21 — Make legal rules versioned executable propositions with authority lineage

**Priority: high. Classification: ambitious extension motivated by confirmed stale-rule propagation. Locations:** §§16,19,26; Appendix J; §47/BD-165 rule watch; §52 gate registry.

C-01 is not merely an old date in a citation. One obsolete policy propagated into an invariant, a refusal, an economic hypothesis and later work packages. The plan's excellent CFR edition checks would not reliably catch this: policy orders, agreements and court outcomes can change the operative proposition without changing the cited CFR paragraph. Other examples include §26.3's statement that any recontracting rate lies inside the recourse band despite §16.3.5–6 correctly distinguishing negotiated rates, and §26.1's order-only effectiveness language despite §19's notice/statutory-clock branches.

**Proposed addition:** `LegalProposition{subject, jurisdiction, transaction_scope, predicate, exceptions, authority_chain, valid_interval, supersedes, confidence, executable_rule, positive_fixture, negative_fixture}`. Store the distinction between a statute, regulation, policy statement, filed contractual provision and case-specific order. Every hard legal refusal must resolve to one proposition version with a counterexample test. Generate the glossary, reference card and repeated gate text from that registry wherever feasible.

A source change opens a review of all dependent propositions, fixtures, economic assumptions and renderers; it does not automatically decide a disputed legal interpretation. The review result records whether the change is operative, prospective, historical or unresolved. Unknown authority should withhold the relevant legal assurance, while allowing clearly labeled analysis of the alternative where appropriate.

**Validation:** ingest the 2003→2006 negotiated-rate change and enumerate every affected guard and value term; amend one filed exception without altering the CFR; test a superseded order and a valid statutory effective-date pathway. Repeated prose must not remain normatively inconsistent with the canonical rule after regeneration.

### C-22 — Add endogenous market clearing for investments that change congestion

**Priority: high. Classification: ambitious extension required for the strongest capital claims. Locations:** §15.2–3; INV-MKT-01; §15.6, lines 4720–4723; §§26–27.

The fixed shared `MarketDraw` is useful for price-taker forecasting and paired comparisons. But §15.6 says an owner-role agent cannot move prices, while later decisions expand takeaway, bypass constraints, reverse service or change access. Those lawful physical decisions can change congestion, prices, shipper willingness to sign and renewal value. Holding basis fixed after relieving the bottleneck can count scarcity rent that the project itself eliminates. §31.5, line 10657, explicitly reserves an endogenous-price tier with a manipulation audit; this is a recommendation to promote that already-recognized extension into a scheduled capability and to scope earlier capital claims accordingly, not a claim that the possibility was overlooked.

**Proposed addition:** retain a registered `PriceTaker` mode and add `MarketClearing` mode with explicit producer beads, qualification gates and an initial milestone. Alternatives share the same exogenous weather, production, demand curves, outage shocks and competitor-policy draws; they need not share the same *endogenous cleared prices*. Solve flows, scarcity values and contractual cash flows on each alternative's changed network, subject to the physical and legal envelopes. The anti-manipulation model evaluates conduct and intent separately; ordinary economic impact is not itself manipulation. Before this tier qualifies, capital analyses with material market impact must report that scope limitation and a congestion-feedback sensitivity rather than claim full economic fidelity.


Start with a transparent small network whose equilibrium can be independently solved, then add electricity dispatch/fuel reliability, storage and LNG diversion choices where their data and models qualify. Expose an impact test showing when the price-taker approximation is adequate. This builds on Hub, Firm, Linepack and `CaptureAttribution` rather than introducing a disconnected market simulator.

**Validation:** expanding a binding link weakly reduces its scarcity component in a simple convex fixture; adding capacity to a nonbinding link leaves prices unchanged; competing expansion cannibalizes recontracting value; a basis-linked rate from C-01 changes owner and shipper shares without creating surplus; and shared exogenous shocks remain paired across all policies. Report equilibrium multiplicity or unsupported strategic assumptions rather than forcing one precise price path.

### GitHub findings and changes that should remain intact

The selected GitHub connector was used to inspect `Dicklesworthstone/franken_accounting`, including its README, current commit metadata, workspace manifest and Canon parser. The inspected pinned manifest was [commit f32c64a610fc1a3ab19f950d4f98057927ee29f9](https://github.com/Dicklesworthstone/franken_accounting/commit/f32c64a610fc1a3ab19f950d4f98057927ee29f9). Its [Cargo.toml](https://github.com/Dicklesworthstone/franken_accounting/blob/f32c64a610fc1a3ab19f950d4f98057927ee29f9/Cargo.toml) still pins asupersync 0.5.0 at 78b64636, fgdb at 1f854205, and fastmcp-rust 0.12.0 at 1fd4b6c4. Consequently, the plan's qualified subprocess bridge remains justified. Asupersync alignment is not a prerequisite to subprocess admission, as the corrected BD-214 already recognizes.

The README's visible qualification banner remains RED, dated 2026-11-23, while documenting newer implemented CloseRun execution/resume behavior. Neither a README capability statement nor that banner alone proves conformance at the inspected commit. Keep the plan's executable admission and differential tests. Refresh its capability ledger at each actual pin bump, recording supported intents, units, schemas, qualified paths and measured scale. Avoid importing a time-based assumption that a currently unsupported feature must remain unavailable for 24–36 months.

The [Canon parser](https://github.com/Dicklesworthstone/franken_accounting/blob/f32c64a610fc1a3ab19f950d4f98057927ee29f9/crates/fa-canon/src/parse.rs) supports integer multiplication *and division*. This allows rational coefficients through compositions; it does not establish support for arbitrary multiplication of two runtime fields. The plan should state the actual admitted expression grammar rather than reducing it to an imprecise “integer-only” capability summary.

Several apparent concerns were checked and should **not** become findings:

- The July 2026 oil-index multiplier 1.014290 and PPI-FG − 0.55% regime were confirmed against [FERC's index page](https://www.ferc.gov/general-information-1/oil-pipeline-index) and the [2026 annual notice](https://www.govinfo.gov/content/pkg/FR-2026-05-19/html/2026-09998.htm).
- EIA-923 does distinguish relevant firm/interruptible supply and delivery arrangements. The proposed source is not inherently a contract-type fabrication. See [EIA's own description](https://www.eia.gov/TodayinEnergy/detail.php?id=35112).
- §17 already distinguishes protected scheduling floors, bumping and physical curtailment; §26.5 already fixes staged information, nonanticipativity and the maximum-of-noisy-means bias. Preserve those repairs; correct the appendix regression identified in C-18.
- §14.6 already ties largest-remainder use and tie rank to the effective PDA, and §17.3.7 allows tariff-relevant attributes in identity-swap testing. The targeted extra test is an odd quantum shared by otherwise identical parties: require a lawful exogenous tie rule, never an arbitrary shipper-ID preference. There is no basis to claim the whole allocation design is inherently discriminatory.
- The FA subprocess fallback, M3 record-only disposition, operator-data firewall and named-system uncertainty limits are substantial safeguards. C-20 concerns the separate local shadow-executor dependency, not a nonexistent external-FA blocker.

### Source and coverage ledger

#### External evidence used for the substantive corrections

| Evidence | Primary source |
|---|---|
| 2006 negotiated-rate reversal | [FERC 114 ¶ 61,042, paragraph 7](https://www.govinfo.gov/content/pkg/FR-2006-01-26/pdf/E6-941.pdf) |
| Current use of the full negotiated-rate policy lineage | [FERC CP25-528-000, issued June 18, 2026, footnote 46](https://www.ferc.gov/sites/default/files/2026-06/CP25-528-000.pdf) |
| Reservation-charge conditional rule | [Official 2025 CFR, 18 § 284.7(e)](https://www.govinfo.gov/content/pkg/CFR-2025-title18-vol1/pdf/CFR-2025-title18-vol1-sec284-7.pdf) |
| Carrier-owned linefill | [Plains GP Holdings 2025 Form 10-K, Note 6](https://www.sec.gov/Archives/edgar/data/1581990/000158199026000012/pagp-20251231.htm) |
| Conditional ARO recognition and measurement | [FASB FIN 47, paragraphs 3–6](https://storage.fasb.org/aop_FIN47.pdf) |
| Executory-contract bankruptcy counterexample | [Official 11 USC 365](https://www.govinfo.gov/content/pkg/USCODE-2024-title11/html/USCODE-2024-title11-chap3-subchapIV-sec365.htm) |
| Calendar-day unit example | [EIA glossary](https://www.eia.gov/tools/glossary/index.php?id=barrels_per_calendar_day) |
| Hourly contractual profile example | [Texas Eastern–ConEd FT-1 Exhibit B](https://linkwc.enbridge.com/Regulatory/TETLP_2021_1101_NC_ConEd.pdf) |
| Cash-out mechanism variety | [FERC price-index report](https://ferc.gov/sites/default/files/2020-05/20040505135203-Report-Price-Indices.pdf); [Ruby tariff](https://pipeline.tallgrassenergylp.com/Content/RUBY/Archive/20240301105922_RUBY_tariff.pdf) |
| Current oil-index verification | [FERC index page](https://www.ferc.gov/general-information-1/oil-pipeline-index); [2026 annual notice](https://www.govinfo.gov/content/pkg/FR-2026-05-19/html/2026-09998.htm) |

Primary coverage completed: §§15,16,17,18,19; §§25,26,27,28; §§55,56,57; Appendices D and J. Cross-check coverage includes the operative measurement/close passages in §§9/14, the daily-unit passages in §38, the right-population estimator in §49.7, and the relevant gates, invariants, appendix entries and bead dependencies. The separate review tracks cover detailed hydraulic, integrity, security, data and gym-statistical design; their issues are not duplicated here. The period-close `known`/`stale` conflict and refund-interest timing issue were coordinated with the epistemics review.

No original plan or remote repository was edited. The proposed changes are intended as a revision set for the next plan version, with the classification and validation scenario attached to each stable C-ID.


---

## Architecture, numerics, delivery and reproducibility review

These findings concern the attached plan as written. A specification gap is not evidence that a nonexistent implementation already contains the corresponding runtime bug. Section references are to the supplied comprehensive plan. Findings A-01 through A-09 affect correctness or assurance; A-10 through A-12 are narrower consistency and delivery improvements.

### A-01 — Restore the physical/title separation in the period-close contract

**Classification:** Confirmed cross-section contradiction with a concrete false-refusal counterexample. **Priority:** Correct before implementing closes. **Locations:** §39.6 versus §§14.7, 14.10 and 19.4; associated close gates and liquids analogues.

Section 39.6 defines physical unexplained gas as U = R − D − F − ΔLP − ΔS, then defines G = U − r_U R and refuses a close if |G| exceeds a band made from measurement uncertainty and tariff tolerance. Its liquids equation subtracts the tariff pipeline-loss allowance directly from the physical residual.

The earlier measurement treatment is substantially better: physical balance, ownership, retained quantities and tracker recovery are separate objects. A tariff retention percentage is not a prediction that actual unexplained physical losses must equal that percentage within meter uncertainty. Nor is a tariff loss allowance a measured disappearance of liquid.

**Counterexample.** Use matched bases and vintages: R = 1,000 Dth, shipper deliveries D = 990 Dth, fuel F = 0, and physical linepack or storage inventory increasing by 10 Dth. The tariff retains 10 Dth, held as the pipeline's inventory, and the reconciliation band is 3 Dth. Physical U = 1,000 − 990 − 10 = 0. Shipper title also closes: 1,000 received minus 990 delivered minus 10 retained equals zero. The §39.6 rule nevertheless produces G = 0 − 10 = −10 Dth and rejects the close. A lawful collection/actual-cost difference should become a tracker or title reconciliation item according to its governing rule; it should not manufacture a physical-conservation failure. Conversely, subtracting an allowance can hide a physical residual whose investigation remains necessary.

**Proposed revision.** Replace the §39.6 normative equations with references to one canonical ClosePolicy:

1. Physical balance: matched-boundary, matched-basis receipts minus deliveries, explicitly accounted consumption/venting/shrinkage where applicable, and inventory changes. Its residual and covariance remain physical quantities.
2. Title allocation: whose quantities are owned, retained, returned or transferred, under the applicable tariff and contracts.
3. Tracker reconciliation: allowed recoverable consumption/loss against retained collections, with its own scope, period, true-up rule, interest and disposition.
4. Close status: distinct outcomes for physical discrepancy, incomplete evidence, unresolved title, provisional tracker balance and final tariff settlement. A tracker difference blocks a close only when its governing rule actually requires that result.

Use the same decomposition for liquids: linefill and tankage are physical inventory changes; PLA is a contractual allowance or settlement rule. Cite the exact governing tariff when an allowance also defines a contractual tolerance.

**Acceptance evidence.** Add the zero-physical-residual/nonzero-retention case above; a nonzero physical residual with exactly matching tariff retention; a vintage correction that changes measurements without changing the tariff; and a tariff change that changes retention without changing the physical trajectory. The first must not fail physical conservation, and the second must not pass physical investigation merely because the percentages match.

**Why this increases capability.** The system can explain a real operator's four different numbers—measured loss, retained gas, ownership transfers and recoverable tracker balance—without forcing them into one fictitious identity. This is particularly valuable when dispatch, fuel efficiency and rate recovery are optimized together.

### A-02 — Make §43 consume the actual conservation equations instead of maintaining a second, inconsistent PDE

**Classification:** Confirmed mathematical inconsistency. **Priority:** Correct before the solver contract is frozen. **Locations:** §43.2 versus §§12–13 and Appendix E.

Section 43.2 presents:

    (A/(ZRT)) ∂p/∂t + ∂q/∂x = 0
    (1/A) ∂q/∂t + ∂p/∂x = friction + gravity

It then says inertia and convective terms are retained. The displayed momentum equation contains no convective flux derivative. The continuity coefficient is also not the general derivative of density when Z depends on pressure.

At fixed composition and temperature, with specific gas constant R:

    ρ = p/(Z(p,T)RT)
    ∂ρ/∂p = (1/(ZRT)) [1 − (p/Z)(∂Z/∂p)]

Thus the conservative mass equation is ∂t(Aρ) + ∂x q = 0. A pressure formulation must use the actual thermodynamic derivative, plus the appropriate temperature/composition terms when those evolve. For constant area, the full conservative momentum equation contains ∂x[q²/(Aρ)] in addition to A∂x p. A deliberately reduced low-Mach or friction-dominated model may omit this term, but that changes the rung and its claims.

The displayed semi-discrete Mẋ = G(x) also needs care: a mass matrix derived from nonlinear EOS storage generally depends on state. A constant M cannot silently stand in for the nonlinear storage map.

**Proposed revision.** Give each physical rung an immutable equation-set identity: conserved state, EOS/storage function, retained and omitted terms, source terms, boundary conditions, and assumptions. Generate the §43 description from that identity. For the implicit scheme, use a conservative storage difference, such as [S(xⁿ⁺¹) − S(xⁿ)]/Δt, or explicitly document the mathematically equivalent state-dependent mass formulation and its discretization.

Do not replace every reduced model with the most expensive model. Keep reductions as explicitly qualified rungs. A reduced isothermal gas model can be excellent for a stated purpose; it cannot simultaneously claim terms its equations omit.

**Acceptance evidence.** Differentiate the implemented EOS numerically or with an independently checked derivative and compare its storage Jacobian to the assembly. Include variable-Z filling, finite convection, and the constant-Z reduced limit. Require a conservation residual over a complete time interval, not merely a small Newton residual of the wrong equations.

**Scope qualification.** The plan's reduced horizontal constant-Z/friction box discretization can reproduce the p²-drop identity exactly at steady state. I specifically do not recommend weakening KA-HYD-01 on the assumption that every mesh must introduce an error there. The algebra telescopes for that reduced fixture. The defect is the mismatch between equation families and their advertised scope.

### A-03 — Nondimensionalize Newton's merit, trust region and stopping rules

**Classification:** Missing numerical contract with direct unit-dependence consequences. **Priority:** Solver foundation. **Location:** §43.3.

The plan calls for residual convergence “in scaled units” in §13.5, repeated in Appendix E. That is the right intention. It does not define the scaling operator or connect it consistently to §43.3's Armijo merit φ = ½‖F‖², dogleg fallback, and stopping thresholds on ‖F‖∞ and ‖Δx‖∞. The residual vector couples continuity, momentum, station constraints and potentially thermal equations. The state vector includes physically different variables. If those displayed norms are implemented without the intended scaling, they assign weights by numerical representation.

For example, a residual changing from (1, 1,000) to (0.5, 1,100) worsens the raw squared norm when the second component is expressed in Pa. Express that same component in MPa and the raw norm improves substantially. Internal canonical SI units make the implementation repeatable, but they do not make the implicit weighting physically appropriate. Adding more equations of one class can likewise change the merit even when the physical problem of interest is unchanged. Constant row scaling does not change an exact, unglobalized Newton direction with an exact linear solve; the concern here is globalization, trust-region geometry, stopping decisions, conditioning and finite-precision behavior.

**Proposed revision.** Each NEWTON registry row should carry:

- A residual scale vector or block scaling operator D_F, with dimensional definitions and reference values.
- A state scale D_x, including positive absolute floors and bounded rules for state-dependent relative scaling.
- A dimensionless merit φ = ½‖D_F⁻¹F‖².
- A trust region and step criterion in D_x⁻¹Δx.
- Separate dimensional post-solve conservation, safety-margin and QoI tolerances.
- A policy for inactive constraints, near-zero flow, linepack transients and newly activated station equations.

Freeze scales for the line search or explicitly account for changes in the merit definition; otherwise a trial can appear to improve because its measuring stick changed. Keep solver conditioning scales distinct from the physical error budget. Small scaled residuals are numerical convergence evidence, not proof of discretization adequacy.

**Acceptance evidence.** Re-express a fixture in different admissible internal units and verify equivalent accepted solutions and dimensionless stopping decisions. Include a severe scale separation, a nearly closed valve, a compressor clamp and a mesh refinement. Report conservation and QoI errors separately from iteration counts.

**Why it matters.** This strengthens both performance and assurance: reliable globalization reduces expensive retries, while physically meaningful stopping prevents an easy equation block from concealing a bad one.

### A-04 — Make dependency admission conditional on the shipped profile

**Classification:** Confirmed unsatisfiable gate in permitted configurations. **Priority:** Before commit-one admission. **Locations:** §52.4 INT-AS-001, §40.3, §39.5 KILL-FSQL and §42 milestone profiles.

The §52.4 gate requires exactly one asupersync, one fsqlite and one fnx-classes in every workspace graph from commit one. The plan simultaneously admits an M0 profile before fnx is consumed, and a KILL-FSQL fallback that deliberately removes fsqlite. Those allowed configurations cannot pass the stated gate. Section 40.3's intended one-Cx rule is narrower and more sensible.

**Proposed revision.** Define gates over a BuildProfile record: binary targets, selected features, target triple, dependency edge classes, milestone slice and fallback choices. For each relevant process graph:

- Require exactly one approved asupersync package identity when that process uses the runtime.
- Require no more than one approved fsqlite or fnx identity if present.
- Require presence only for a profile whose shipped feature actually consumes that dependency.
- Require absence for an explicit no-fsqlite or pre-fnx profile.
- Validate satellites against their own pins and wire contracts rather than forcing incompatible processes into one Cargo graph.

The forbidden-dependency rule should use the same profile object and distinguish production normal/build closure from lab-only or separate-process tools. It must remain strict about every actual shipped dependency.

**Acceptance evidence.** A matrix containing M0, M0 with projection fallback, M1 CLI-only, M3 with admitted fnx, and each satellite must pass its own contract. A deliberately duplicated asupersync package in one runtime process must fail. An accidentally linked forbidden runtime must fail. A dependency's lawful absence must not fail.

**Why this is more ambitious.** Strong modularity means the project can ship independently useful profiles and genuinely survive an upstream failure. A universal presence test defeats the very fallback architecture the plan carefully designed.

### A-05 — Specify persistence ordering beneath the authority-log abstraction

**Classification:** Storage specification gap, not a claim of an observed implementation bug. **Priority:** Before authority durability is claimed. **Locations:** §§39.3–39.4, PO-TRENCH-3 and GATE-TRENCH-LAB-01.

The logical design is strong: single writers, checked witnesses, staged cross-context deltas, one commit record, root-last CAS publication, deterministic recovery and durable exchanges. The missing layer is an explicit contract between those logical transitions and the filesystem's persistence operations.

A verified CAS chunk is not necessarily a durable CAS chunk. A directory entry can be lost despite a successful flush of the file itself. The Linux fsync manual explicitly distinguishes file-data persistence from persistence of its directory entry. Likewise, a durable combiner record must not refer to staged payloads whose bytes or names can disappear after power loss.

**Proposed revision.** Add a storage-backend PersistenceContract that specifies, for supported filesystems and devices:

1. How newly created chunk/segment files are written, checked, flushed and named.
2. How the necessary directory changes become durable.
3. The ordering from durable referenced payloads to durable root/commit record to acknowledgement.
4. What success means for an episodic checkpoint versus an individually journaled irreversible agent exchange.
5. How write-back errors, out-of-space, interrupted flushes, partial writes and unknown acknowledgement outcomes are represented.
6. Which hardware/storage assumptions remain environmental preconditions.

The phrase “one fsync per batch” should describe a measured log-commit optimization, not prohibit additional persistence operations required for new CAS files or namespace changes. Batched durable publication may amortize these operations; its correctness argument still needs to name them.

**Acceptance evidence.** Extend the existing deterministic crash harness with persistence faults: lose any write not ordered durable by the model, reorder eligible writes, tear segments, fail a directory publication and return a flush error. On recovery, every acknowledged Durable result must have its complete reachable evidence; an unacknowledged transaction may be recoverably committed or absent, but never half-visible. Reconcile unknown outcomes through original identities rather than issuing a fresh effect.

**Evidence:** [Linux fsync(2)](https://www.man7.org/linux/man-pages/man2/fsync.2.html). This is a specific gap below the existing crash protocol, not a suggestion that the plan lacks crash recovery.

### A-06 — Stop a bead-level truncation instruction from bypassing the reviewed repair protocol

**Classification:** Confirmed specification contradiction. **Priority:** Before log implementation. **Locations:** BD-023 in §57 versus §39.11 F2 and §44 repair.

BD-023 says verification truncates to the last verified record. Section 39.11 instead stops writes, preserves immutable source bytes, constructs a reviewed repair generation, checks anchors and independent receipts, and keeps the old generation. The latter is the correct controlling design for a potentially committed damaged range.

Blindly truncating to a locally verified prefix can erase evidence that later records were already acknowledged, anchored or consumed. A hash-chain or CRC failure does not prove that all subsequent records were uncommitted.

**Proposed revision.** Replace the bead acceptance text with three explicit dispositions:

- An uncommitted torn append, proven to be beyond every acknowledged/committed boundary, may be discarded or quarantined under the journal protocol.
- A possibly committed corrupt range stops publication and follows the immutable-generation repair workflow.
- A committed range that cannot be reconstructed remains a recorded loss, with dependent claims withheld.

A verifier diagnoses; it does not silently mutate the authoritative source. Any physical truncation for space management should occur only after source preservation and a recorded disposition.

**Acceptance evidence.** Corrupt a record before an independently receipted commit, after a valid unacknowledged tail, and inside a staged cross-context transaction. Verify different outcomes for these three cases. This is an ideal small fixture because the dangerous behavior is explicitly prescribed by one current acceptance row.

### A-07 — Add backup/restore and align replay retention with the claims being made

**Classification:** Material lifecycle gap. **Priority:** Before durable operator evidence or long-lived audit claims. **Locations:** §§39.4, 39.10, 40.4 and the two-version reader policy.

Single-writer correctness, content addressing and external timestamps do not preserve bytes after loss of the host or storage device. The plan's backup references concern SCADA; I did not find a complete authority/CAS recovery contract. The same plan says anchored objects are never garbage-collected, but the old executable is retained for 24 months and readers accept only N and N−1. These policies need a shared replay horizon.

An external digest can prove that a supplied artifact matches a commitment. It cannot reconstruct missing source bytes, schema meanings, model cards or an executable environment.

**Proposed revision.** Add an EvidenceRecoveryBundle with a closure manifest containing the log cut, all reachable CAS objects, registries, schema decoders or migrations, source/source-build artifacts, stack lock, numerical policy, toolchain, calendars and licensed dependencies needed for the specific claimed replay. Specify the supported replay horizon and the distinction between:

- Byte integrity verification.
- Semantic decoding.
- Reproduction of recorded outputs.
- Re-execution of the original numerical process.

Each has different dependencies. For a claim retained beyond 24 months, retain its required execution closure for that period or explicitly stop promising that form of replay. Do not represent archival source retention as indefinite executable reproducibility.

Immutable backups to a separate failure domain do not require a second live writer or distributed consensus. They can be built from sealed cuts without defeating the plan's sensible single-host scope. Include credentials/key recovery for private evidence where encryption is used.

**Acceptance evidence.** Restore a selected cut onto an empty host without access to the original machine; rebuild projections; verify anchors and all retained objects; reproduce a tariff calculation, a corrected close and a deterministic episode according to their declared replay class. Also test a missing licensed artifact and require a truthful partial-recovery status.

**Payoff.** A decision evidence package that remains independently inspectable years later is a powerful product feature, not merely infrastructure maintenance.

### A-08 — Resolve the actual feature closure, including the TUI ambiguity and the TLS implementation boundary

**Classification:** One confirmed documentation conflict plus concrete conditional integration risks. **Priority:** Admission contract, before enabling the affected profiles. **Locations:** §§40.2–40.3, INT-FTUI-01, Appendix F.8.

I inspected relevant GitHub manifests rather than inferring compatibility from version labels. Several central claims check out: franken_accounting's accessible main manifest still uses the older asupersync git pin and a crates.io patch; fnx-runtime at the cited revision has an optional default-disabled asupersync range below 0.8; the pinned fsqlite facade exposes the relevant connection environment. This supports keeping the process/leaf boundaries.

Two details need tightening.

**TUI feature closure.** INT-FTUI-01 and §40's pin-coupling discussion refer to ftui's asupersync-executor feature, while Appendix F.8 says that feature stays off. At the cited ftui-runtime revision, its optional asupersync dependency does not set default-features = false. If that feature is enabled, another consumer's default-disabled declaration does not subtract ftui's requested defaults. Cargo features are additive in the relevant resolved build graph.

Choose and record one posture: keep the executor feature off with its actual runtime integration documented; obtain/admit an upstream feature fix; or accept the real resulting feature set and its toolchain consequences. Test both the selected profile and the forbidden accidental feature activation. This is a conditional issue, not a claim that the deliberately disabled feature already breaks the CLI.

**TLS boundary.** Section 40.3 explicitly selects asupersync's tls feature backed by rustls/ring. At the inspected 0.7.0 tag, tls delegates to tls-ring; tls-core offers a provider-injection route. Ring's own repository describes C and assembly code. Therefore application-level Rust with unsafe forbidden is not the same claim as a fully Rust, memory-safe transitive implementation.

If the intended standard is the latter, add a qualified provider route and audit its actual target-specific closure. Do not infer that a replacement is automatically suitable because its marketing says “Rust”: cryptographic correctness, side-channel behavior, platform support and the actual unsafe/FFI boundary need their own admission evidence. If the accepted boundary is narrower, state it precisely and expose the admitted native components in the existing inventory.

Finally, build the scorer and ordinary service under explicit separate invocations/profiles. A package feature is not an OS isolation boundary, and Cargo may unify requested features across selected targets. The plan already understands the need for process/UID separation; this revision makes the build evidence match that boundary.

**Primary evidence:**

- [Pinned ftui-runtime manifest](https://github.com/Dicklesworthstone/frankentui/blob/50f141494/crates/ftui-runtime/Cargo.toml).
- [asupersync 0.7.0 tag manifest](https://github.com/Dicklesworthstone/asupersync/blob/d6364ac47/Cargo.toml).
- [Cargo dependency resolution and feature unification](https://doc.rust-lang.org/cargo/reference/resolver.html).
- [Ring implementation description](https://github.com/briansmith/ring/blob/main/README.md).
- [franken_accounting current manifest](https://github.com/Dicklesworthstone/franken_accounting/blob/main/Cargo.toml).
- [Pinned fnx-runtime manifest](https://github.com/Dicklesworthstone/franken_networkx/blob/16d42659c/crates/fnx-runtime/Cargo.toml).

### A-09 — Publish a self-contained, executable normative specification

**Classification:** Reproducibility/assembly gap demonstrated by inaccessible normative dependencies and repeated semantic drift. **Priority:** Before the next implementation baseline. **Locations:** §0.8, Appendix G, equation duplicates, legal predicates and gates.

The supplied comprehensive plan is not its own complete authority. Section 0.8 gives precedence to external B7, R1/R2 statistics, ADR and assembly documents. Hashes identify some of them, but their bytes were not part of the attachment. I could not retrieve the franken_pipelines repository through the connector. Some cited upstream revisions were also unavailable through that route even when the repository's current main was readable.

This does not establish that the files or commits do not exist. It does mean a reviewer of this artifact cannot reconstruct its entire governing state or rerun its historical planning fixtures. A content hash authenticates bytes once obtained; it is not a delivery mechanism.

**Proposed revision.** Produce a release specification bundle with:

1. The full precedence-resolved text and the immutable originals that govern it.
2. Complete commit identities and retrievable source snapshots or permitted archives.
3. The exact golden inputs, independent oracle outputs, scripts and environment manifests supporting historical numerical claims.
4. A generated map from every normative requirement to its owning semantic object, consuming sections, implementation bead and executable checks.
5. An explicit “historical report only” status when a result cannot be reproduced, preserving the plan's already good oracle-unrecoverable posture.

The plan already generates registries, IDs, counts and gate tables. Extend this beyond duplicate text: use typed semantic objects for law applicability, physical equation sets, quantity/time bases, close policies, estimator assumptions and gate predicates. Render explanatory prose from those objects where feasible and test the remainder against minimal counterexamples.

For example, a law predicate should include jurisdiction, effective interval, applicability conditions, exceptions and amendment lineage. An equation object should carry conserved quantities, source terms, assumptions and dimensional types. A gate object should be a Boolean/typed predicate over a named build or experiment profile, not a sentence copied into three tables.

**Acceptance evidence.** A fresh reviewer or build runner can resolve every normative reference offline from the bundle. Deliberately reintroduce the old basis-rate ban, old laminar regularization or unconditional fnx-presence gate in one generated view: assembly must detect the semantic mismatch.

**Why this is the highest-value architectural extension.** The current failures are often failures of semantic propagation, not lack of intelligence in any individual chapter. A specification compiler allows a much larger project to remain coherent and becomes reusable infrastructure for the other FrankenSuite systems.

### A-10 — Split mixed claim gates into typed sub-results

**Classification:** Confirmed schema inconsistency with a straightforward repair. **Priority:** Registry cleanup. **Locations:** §51.1, INV-COUP-03 and §52.6.

The plan says every gate record has exactly one claim kind, but its own counts include three mixed-kind records. Some operations naturally need both correctness and performance evidence; the problem is the unspecified representation.

**Proposed revision.** Keep one umbrella gate identity if useful, but make its result a conjunction of separately typed child claims. A K correctness result and an F speed result can be displayed together without allowing either to imply the other. Each child needs its own measured evidence, threshold, platform scope and invalidation dependencies.

**Acceptance evidence.** A fast-but-wrong run and a correct-but-slow run must both fail the conjunction while retaining the truthful child results. The registry validator should reject a single untyped PASS that cannot say which claim it licenses.

This is narrower than redesigning the gate taxonomy. The existing K/R/P/F/D separation is valuable and should be preserved.

### A-11 — Treat low LOC as a variance to explain, not proof that scope was cut

**Classification:** Incorrect delivery inference. **Priority:** Planning refinement. **Location:** §42.4.

The plan appropriately calls LOC a scope forecast and says it is not a quality metric. It nevertheless says a crate far below budget at its milestone means the plan over-scoped it and requires an ADR recording the cut.

Low LOC can result from reuse, a better abstraction, a stronger upstream leaf, less accidental complexity or an inaccurate estimate. None implies missing behavior. Conversely, hitting 115k LOC does not demonstrate completion of the M0 contract.

**Proposed revision.** Keep the upper budget as a complexity warning if useful, but classify variance with evidence: fulfilled requirements via reuse; genuinely removed scope; deferred integration; changed estimate; or unexplained absence. Only actual changes to the promised contract need a scope-change ADR. Forecast remaining work from completed acceptance slices, integration effort and observed rework as the plan already begins to do.

**Acceptance evidence.** A deliberately smaller implementation that satisfies all independent consumer and oracle contracts should pass. A larger implementation missing a required behavior should fail.

This supports ambition: the team is rewarded for delivering more capability per unit of complexity, not for approaching a line-count target.

### A-12 — Clarify audit side effects and abnormal process outcomes

**Classification:** Small but implementation-relevant wording contradictions. **Priority:** API specification cleanup. **Locations:** §44.3, §45.3 and §44.2.

The verb taxonomy says read writes nothing, while the security chapter says every read writes an AccessEvent. Both intentions are sensible; they need a shared distinction between domain mutation and security/audit mutation.

Define read as not changing the queried domain state or creating a domain effect. Its access audit may append under a separate authority context with its own idempotency, confidentiality and failure policy. Decide explicitly whether inability to persist a required access record denies the read. Ensure caches, retries and a daemon-down Public snapshot follow the stated policy without silently claiming a nonexistent durable audit.

Likewise, reserving exit code 1 does not by itself identify every panic or abrupt failure. A robust client should distinguish a valid terminal envelope, process exit without a valid envelope, signal/abort, transport loss and an outcome that may have committed before acknowledgement. Use the existing status/idempotency machinery to resolve the latter; never infer “not applied” solely from a process status.

These are small revisions, but they prevent the API's categorical language from conflicting with its durability and authorization design.

### Architecture coverage and limits

I reviewed §§38–45, §§51–54 and Appendices A, F and G, plus cross-references throughout the plan and the integration findings from the other reviewers. The source contains detailed mitigations already, so I rejected generic criticisms that it lacks provenance, uncertainty, process boundaries, a single-writer model, deterministic replay, source licensing, or dependency inventories.

GitHub inspection was read-only. It verified selected manifests and APIs; it did not build or benchmark the sibling projects. The current franken_accounting manifest is useful corroboration of runtime separation, but it is not a substitute for an unavailable historical revision. The accessible fnx manifest supports the plan's optional-runtime posture. No conclusion here assumes that a missing connector result proves a repository or local commit does not exist.

The proposed storage and numerical acceptance fixtures are specifications for implementation work. They were not run against a franken_pipelines implementation that was unavailable in this review.


---

## Complete finding index

The identifiers are stable within this review. The detailed entry is the controlling statement of classification, scope and proposed correction.

| ID | Proposed revision |
|---|---|
| E-01 | The exploit gate currently rejects a correctly defended vector benchmark |
| E-02 | Support propagation must depend on the operation |
| E-03 | Exact transformations should not destroy calibration |
| E-04 | A provisional balance is not stale merely because it remains correctable |
| E-05 | A forecast of an incumbent's action is not the counterfactual effect of our recommendation |
| E-06 | Annual fuel accuracy does not establish dispatch-response accuracy |
| E-07 | The release rule needs explicit harm predicates |
| E-08 | Reporting fidelity and physical accuracy need different audit oracles |
| E-09 | Good–Turing does not supply a universal prior floor for omitted mechanisms |
| E-10 | Contamination robustness needs finite, shared decision semantics |
| E-11 | The PIT dispersion score's support and admissible stakes are swapped |
| E-12 | A finite average of pinball losses is not automatically exact CRPS |
| E-13 | Matching approval rates can conceal completely wrong approvals |
| E-14 | Sealed evaluation needs an explicit computational threat model |
| E-15 | Simulator/reality validity must match the observation process |
| E-16 | Correct the reward-hacking theorem before building doctrine on it |
| E-17 | Add decision-sufficiency certificates under partial identification |
| E-18 | Human-mediated experiments can establish causal value without autonomous actuation |
| E-19 | Search for the worlds that invalidate the recommendation |
| P-01 | Repair gravitational energy conservation |
| P-02 | Separate physical possibility, operating permission and controller protection |
| P-03 | Eliminate mathematical regressions between defining sections and appendices |
| P-04 | Make liquid resistance and dispersion compatible with reversal |
| P-05 | Specify a realizable network MoC grid and a conservative event handoff |
| P-06 | Qualify the thermodynamic derivatives of tabulated GERG |
| P-07 | Give compressor control changes their own physical qualification |
| P-08 | Make EOS admission depend on fluid and measurand |
| P-09 | Give GERG and PR separate parameter-card schemas |
| P-10 | Remove the “heating value from GERG” fallback |
| P-11 | Carry base compressibility and endpoint temperature through physical blowdown |
| P-12 | Replace the liquid-spill shortcut with the event's outward-flow ledger |
| P-13 | Distinguish alarm threshold from detectable leak size |
| P-14 | Rebuild LDS public parity around the observation process |
| P-15 | Make ILI specification qualification respect clusters and reference uncertainty |
| P-16 | Aggregate feature failures through their joint law |
| P-17 | Use the same first-passage event for recommendations and scoring |
| P-18 | Remove the claim that accident-pressure ratios and rupture rates are policy invariant |
| P-19 | Replace the unavailable field-inventory gate with observable scope-specific gates |
| P-20 | Define what route reconstruction is allowed to change |
| P-21 | Treat three-year archive retention as a minimum, not a maximum |
| P-22 | Make the mixed-attribute copula a valid, qualified joint model |
| P-23 | Build a physical experiment-design compiler |
| P-24 | Give storage and processing their own coupled fidelity ladder |
| C-01 | Restore legally supportable basis-linked negotiated transportation rates |
| C-02 | Encode the actual conditional reservation-charge rule |
| C-03 | Separate daily quantity, physical rate, billing determinant and intraday right |
| C-04 | Treat per-segment MDQ inequalities as screening, not a complete firm-deliverability proof |
| C-05 | Make default, suspension, cure, bankruptcy and termination distinct events |
| C-06 | Make cash-out formulas signed, directional and tariff-specific |
| C-07 | Separate physical blend weights from monetary settlement quantities |
| C-08 | Replace universal shipper ownership of linefill with evidenced title lots |
| C-09 | Model MVC make-up credits as vintaged contractual claims |
| C-10 | Distinguish uncertain retirement timing from an unmeasurable ARO |
| C-11 | Correct the return-on-rate-base metric's name and denominator |
| C-12 | Allow forecast merchant and walk-up value without calling it contracted revenue |
| C-13 | Repair the realized build-multiple denominator and make the gate causal |
| C-14 | Build a denominator-defined regime cohort, not only seven famous disputed projects |
| C-15 | Reconstruct canonical right histories before estimating renewals or concentration |
| C-16 | Remove controlled owner filings from exogenous RegHazard |
| C-17 | Define capital-program value for a fixed shareholder population |
| C-18 | Do not invent Monte Carlo uncertainty for exact VOI fixtures |
| C-19 | Add seller selection and conditional diligence to acquisition decisions |
| C-20 | Give the independent Ratebase wedge its own acceptance closure |
| C-21 | Make legal rules versioned executable propositions with authority lineage |
| C-22 | Add endogenous market clearing for investments that change congestion |
| A-01 | Restore the physical/title separation in the period-close contract |
| A-02 | Make §43 consume the actual conservation equations instead of maintaining a second, inconsistent PDE |
| A-03 | Nondimensionalize Newton's merit, trust region and stopping rules |
| A-04 | Make dependency admission conditional on the shipped profile |
| A-05 | Specify persistence ordering beneath the authority-log abstraction |
| A-06 | Stop a bead-level truncation instruction from bypassing the reviewed repair protocol |
| A-07 | Add backup/restore and align replay retention with the claims being made |
| A-08 | Resolve the actual feature closure, including the TUI ambiguity and the TLS implementation boundary |
| A-09 | Publish a self-contained, executable normative specification |
| A-10 | Split mixed claim gates into typed sub-results |
| A-11 | Treat low LOC as a variance to explain, not proof that scope was cut |
| A-12 | Clarify audit side effects and abnormal process outcomes |
