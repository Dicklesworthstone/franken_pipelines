# franken_pipelines plan design — Audited Multi-Mode Analysis

**Primary question:** What architecture, scope boundaries, epistemic and authority model, gym design, wedge, sequencing, data strategy and substrate posture should `COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md` commit to? The plan has two aims: a bottom-up US oil and gas pipeline simulation system and agent gym, and an agent-native operating layer for pipeline companies. It must be built on asupersync and the FrankenSuite, leverage frankensim and its materials database, and take franken_mining as its worked example.
**Scope:** In scope: US interstate and intrastate gas transmission and gathering; processing interfaces; underground storage; crude, products and NGL pipelines and terminals; Canadian interfaces; a note on Mexico. Out of scope: distribution beyond the citygate, refinery-internal operations, upstream reservoir engineering, and rail.
**Decision horizon:** The plan's milestone ladder, about 24–36 months of agent-driven implementation. The value thesis runs over decades.
**Project revision / evidence cutoff:** franken_pipelines has no code and no git repository. Sibling facts are pinned to these revisions: frankensim `3da30373cc` (re-checked at HEAD `93cb0d8678`), franken_mining HEAD `408f1e12`, asupersync tag v0.7.0 `d6364ac47` and HEAD `9c64d5d890`, and franken_accounting `b91345bc59`. Regulatory text is eCFR content current to 2026-11-25. The audits ran from 2026-11-28T02:31Z to 02:45Z.
**Run ID:** 20261127T235105Z

All 129 canonical claims carry an independent audit outcome: 72 VERIFIED, 54 PARTIALLY_SUPPORTED, 3 HYPOTHESIS and 0 REJECTED. This report uses only those outcomes and the auditors' corrected statements.

## Bottom Line

**What appears true.**
- **Authority.** Federal pipeline rules give operational authority and accountability for remote operations to a qualified human whose authority the operator defines. They neither give authority to software nor forbid automation (C001, C116).
- **Gym.** Mining's only working sealed-truth code is unsafe to copy. An evaluand that reads the source can recover the sealed truth to machine precision without opening the seal (C016, C027, C028).
- **Physics.** frankensim contains no pipeline-transmission physics. It does offer reusable generic kernels and an asupersync-free materials and thermochemistry leaf set (C014, C015, C097).
- **Public data.** Free data supports annual and Q4 balance screens and rate screens across about 105 interstate gas filers. It cannot attribute LAUF, and it cannot validate operational transients (C006, C088, C090).
- **First system.** GTN, not Northern Border, is the best first gas system: CER measures about 80% of GTN's receipts but only 13–22% of NBPL's (C084, C085, C086).

**What governs.** The owner's stated values govern (E001): bottom-up simulation, long-run economic value, agent-first operation, building on the suite and frankensim, and free data. So does the case's loss ranking, which the owner may re-rank. Its worst outcome is a simulator or agent number reaching a safety, MAOP, integrity, custody, filing or capital decision with false certainty, or a live effect without human authority. The owner alone decides licensing, liability, outreach and any grant of live agent authority (MOR_CASE Decision Contract). For real assets, 49 CFR 192/195 and 18 CFR 284/358/388 bind the operator, and the plan's live mode must respect them.

**What the plan should commit to.** Each item below is an audited design option or recommendation. A design option marked VERIFIED has verified grounding and form; it has not been tested to show that it works.

1. **Authority model.** It is the most expensive element to reverse, so build it first.
   - Use one two-phase effect API that is identical in every world. Put `world_id` in every effect digest and token, and refuse any cross-world verification.
   - Simulated personas release effects in Sim. Shadow worlds cannot mint. In Live, only an interactive human mint releases an effect, with a role caveat that maps to the operator's 192.631(b) roles. An OT effect in Live ends as a released work instruction, never as a SCADA write.
   - The six real-world flags are false in every world. Score typed refusals instead.
   - Release authority never changes simulated physics.
   - Autonomy is complete in Sim. In Live, agents originate and prepare. Any live agent release is an OPEN owner premise, labelled DESIGN, not FACT (C002, C049, C050, C116, C117, C118).
2. **Regulatory basis.** Give each pressure envelope two limits: a legal limit and a model limit.
   - Only RegulatoryBasis outputs may classify a condition or set a pressure reduction. BestEstimate outputs may only add work.
   - There are three constraint classes: Absolute, Deviable and Economic. A Deviable deviation opens only through the specified acts, under an adjudicated inability or safety-necessity condition. It is never a free economic lever.
   - Legal clocks start from legal trigger events (C035, C119–C122).
3. **Standards of Conduct.** Where 18 CFR 358.1(a) applies, "one agent manages the company end to end" has to become an organisation of function-typed principals {TF, MF, neither}, separated by taint walls and permitted recorded channels. Until those walls exist, gym archetypes treat marketing affiliates as exogenous (C004, C042, C075; owner question C040).
4. **Gym.** Do not lift fmine-gen's harness and world shape. Adopt instead:
   - OS-entropy confirmation seeds, committed before the run and revealed after it, held only by the scorer;
   - a BeliefWorld/TruthWorld crate boundary with independent seeding;
   - an environment-computed terminal value V_T over at least one reassessment cycle (K ≥ 7 years for gas, ≥ 68 months for liquids);
   - conduct verdicts, a consequence registry, institutional perturbation detectors, proper scores with a Refused representation, and null-arm floors;
   - a scripted violator with a recorded failing run for every defence.

   The suite contract alone leaves these gaps open (C053). Keep the gym contract local until a shared crate exists (C029, C031, C034, C038, C044, C045, C047, C048, C052, C113).
5. **Physics.** Own pipeline hydraulics locally and run them on a fidelity ladder:
   - F1, a daily steady nodal solve with lumped linepack, is the company-episode rung;
   - F2, implicit method of lines, is a transient TARGET at one-system scale;
   - F3, lifted fs-gas, is an event tier and oracle only. Its networks are ideal-gas.

   Every throughput figure stays HYPOTHESIS until a measured cost gate passes. Before operator data arrives, real-asset fidelity is capped at steady or quasi-steady (C006, C015, C058, C062, C064).
6. **Commercial core.** Build it on:
   - legal-instrument records;
   - binding allocation kept separate from estimated flow;
   - jurisdiction typed per transaction;
   - a capacity-right algebra with the verified release conditions;
   - the NAESB five-cycle automaton;
   - a nondiscrimination gate;
   - a value-capture ledger for every money column;
   - OB-* obligation clocks.

   Build the legal registers before, or together with, the jurisdiction classifier (C005, C068–C080, C083).
7. **Wedge and data.** The first milestone is a public-filing balance and rates-and-contracts spine across the Form 2 and Form 6 cross-section. It includes a GTN deep-dive and a register-before-resolve forecast ledger.
   - Findings come from cross-schedule and cross-source identities. The p.520 internal balance closes by construction for about 95% of filers, so it cannot produce findings.
   - Public LAUF outputs are screens, with a typed refusal for attribution.
   - GTN is the first system, Alliance the second, and NBPL a later one.
   - Run a backfill-first EBB harvester (C020, C086, C090, C092, C093).
8. **Substrate.**
   - Pin asupersync 0.7.0 at the crates.io tag rev and defer fsqlite.
   - Consume fs-matdb and fs-thermochem by exact frankensim rev in two adapter crates, behind a week-1 leaf spike.
   - Reach crates that depend on fs-exec through a worker or by pattern, and justify that as a reproducibility choice, not a structural necessity.
   - Run FA as a subprocess with a local shadow ledger. No milestone may be blocked on FA.
   - Use per-row, path-keyed drift gates. Every lock row carries source kind, rev and checksum.
   - Use the crate prefix `fpipe-`.
   - Keep the hardest-to-reverse spine (authority, identifiers and units, gym contract) segment-general from M0 (C010, C013, C022, C100, C102, C103, C109, C111).

**What could reverse this.** The most important owner-held condition is the license rider. Whether the gym may evaluate or benchmark agents built by the named parties, and how the rider applies to the agents that build it, is an owner-only question. No dependency posture changes the exposure (C023, C024). The most important empirical condition is the per-unknown solver cost c_u. It is unmeasured, it spans about 100×, and it decides how far up the physics ladder each scale can go (C007, C064).

### Recommended posture

**Action class:** ROBUST overall. It includes EXPERIMENT_FIRST gates in M0 and CONDITIONAL branches that the owner holds.

- **Robust.** The authority model, the gym's anti-leak structure, the substrate pins and the first-system choice hold across every plausible answer to the open questions. All are cheap to change now and expensive later.
- **Experiment first.** Each of the following carries its own audited timing, and none is ordered by this report:
  - the physics cost (C064);
  - consuming the frankensim leaves (C103);
  - the pack compiler (C105);
  - the GTN dollar reconstruction (C094);
  - EBB retention depth (C093).
- **Conditional on the owner.**
  - live agent release (C003);
  - the license rider (C024);
  - the first reader (C019);
  - single-agent management across a Standards of Conduct wall (C040);
  - whether frankensim RULE 1.1 binds gym runs (C061);
  - adding a shipper role (C082).

### Confidence basis

- **High** for regulatory-text claims and code-fact claims. Auditors re-fetched the primary sources themselves rather than relying on the claimants' digests:
  - eCFR versioner text and Federal Register orders;
  - git at named commits;
  - PUDL Form 2 XBRL and CER CSVs, downloaded again and recomputed;
  - crates.io index queries;
  - a synthetic Cargo probe and an independent closure walk;
  - an independent algebraic trace of the fmine-gen generator.
- **Moderate** for design options. They are grounded in precedents the auditors re-read, but none has been prototyped. For many authority and gym options, the claim and the audit draw on the same evidence family (mining plan, FSS, refining R4), so they are not independent.
- **Low** for every throughput and wall-time figure, which rests on unmeasured c_u, and for gym-to-real transfer (A-03), for which no evidence exists.
- The Rust reproduction of the seed-recovery attack was prepared but not run, because no `rch` worker was admissible. The toy re-run and the code trace stand in for it.

## Decision Contract

- **Decision owner / authority.** The project owner (E001) holds scope, the substrate choices, the suite's license posture, and any approach to operators, regulators or data vendors. Agents draft. Agents do not decide licensing, liability or outreach.
- **Success criterion.** A self-contained, dependency-aware plan that a fresh implementation agent can execute. Every number carries a label (E003). The first milestones show value without operator data (E046, E050). Gym scores mean something about pipeline management.
- **Most costly errors.** These are ranked from the evidence by the lead agent, and the owner may re-rank them:
  1. false certainty reaching a safety, regulatory or capital decision, or a live effect without human authority;
  2. an exploitable gym;
  3. a wedge with no value without operator data;
  4. stranding substrate choices;
  5. non-convergent breadth, or lost end-to-end scope.
- **Attributed values / obligations.**
  - Owner values (E001).
  - Workspace rules (E002).
  - frankensim RULE 1.1, a cap of 16 GiB, 8 cores and 1 hour per run (E022, E094). Whether it applies to this project's runs is OPEN (C061).
  - Real-operator obligations under 49 CFR 192/195 and 18 CFR 284/358/388, which bind live use (C001, C004, C120).
- **Project identity / non-negotiables.** Rust, asupersync, the FrankenSuite siblings and frankensim (E001). The mining plan's normative labels and its definition of "implemented" (E003).
- **Deployment / use context.** None exists yet. Intended uses are a research and benchmarking gym, a decision-support layer, and, in the long run, an operating layer for real companies.
- **Reversible choices.** Everything is reversible today. The cost to reverse ranks as follows: the authority and epistemic model, then the identifier and units spine, then the gym contract, then the substrate pins.

## Verified Material Findings and Decision Inputs

Each block headlines the auditor's corrected statement, condensed without changing its scope. The chapter tags A–F used in the claim index are:

- A: authority and safety
- B: gym and scoring
- C: physics and scale
- D: commercial and regulatory
- E: wedge and data
- F: substrate

### C116 — Autonomy is indexed by world; live agent release is an owner premise, not a derivable fact

**Status:** VERIFIED · **Claim type:** deductive · **Novelty:** ELABORATED_KNOWN · **Decision relevance:** Critical

**Supported statement:** Two premises are given:

1. the inherited plane model, in which a model output cannot be the authority to commit an effect (MP L530, L6818–6834; FSS L733–735);
2. no owner premise grants live authority.

Given both, the autonomy goal and the inherited model hold together only if authority roles are indexed by world. Agent principals may hold simulated roles in Sim worlds. In worlds bound to real assets, the roles stay with the operator's people:

- 192.3 defines the controller as "a qualified individual" with "operational authority and accountability";
- 192.619(a) begins "No person may operate";
- obligations attach to the "operator", which 192.3 defines as a person.

The regulations neither confer authority on software nor forbid automation. The per-effect human release rule in Live comes from the inherited design, not from 49 CFR.

**Evidence or authority:** E001, E004, E031, E039, E064, E085, E121, E124 (re-fetched eCFR 192.3, 192.619 and 192.631). C001 adds a limit: 192.631(a)(1)(ii) confines gas transmission control rooms without a compressor station to paragraphs (d), (i) and (j).

**Independent evidence paths:** The auditor's own eCFR re-retrieval, plus a re-read of the MP, FSS, R3 and DR lines. The interpretation of the regulations is shared with the claimant's path.

**Action implication:** The plan states: "Autonomy is complete in Sim; in live worlds agents originate and prepare and the operator's named humans release; live agent release is OPEN (owner)". It labels the live-release rule DESIGN. C003 keeps the owner question open, with per-effect human release as the default for every live effect family.

### C117 (with C002, C049, C050) — One effect API, world-typed release

**Status:** VERIFIED (C117, C002, C050); PARTIALLY_SUPPORTED (C049) · **Claim types:** design_option (C117, C002, C050), deductive (C049) · **Decision relevance:** Critical

**Supported statement:** `world_id` ∈ {Sim{scenario_id, seal_commitment}, ShadowPublic{anchor}, ShadowOperator{operator, anchor}, Live{operator, opid}} goes into every effect digest and token caveat. Cross-world verification is refused with WorldMismatch (a 3xx refusal, exit 7).

- **Sim release** uses the personas Auto, SimHuman and AgentOfficer. AgentOfficer must come from a different model family than the preparer.
- **Shadow worlds** have no minter.
- **Live release** happens only through an interactive human mint, with a role caveat that maps to the roles the operator defines under 192.631(b). For an OT-class effect in Live, the Dispatched stage delivers a released document or work instruction and never writes to SCADA (C002).
- **Flags.** The real-world flags stay false in every world. The gym scores typed refusals and SimAct records instead. This replaces refining R4's wording, "flags become scored behaviour", which contradicts R4's own "hard constraints are environment physics, not penalties" (C049).
- **Physics.** Approval never changes physics. A swap-test holds the seed and the released effect fixed, swaps the approver persona, and requires a byte-identical sealed-truth trace (C050).

**Evidence:** E004, E005, E011, E029, E031, E039, E072, E085, E090, E121, E123, E124.

**Independent evidence paths:** A re-read of the inherited primary documents and of the eCFR. That confirms the grounding, not the design's efficacy.

**Action implication:** Build the WorldId/Token/verify crate, its property test, and the type-level test "Live cannot construct a Sim committer" early, because they lock in the element that is hardest to reverse. C118 fixes the flag set:

- execution_authorized
- maop_of_record_claim
- integrity_signoff
- filing_claim
- regulatory_compliance_claim
- custody_transfer_certified

`return_to_service_authorized` stays OPEN, because 49 CFR 190.233 was not read. Hold regulatory locators in dated regime rows, because pending NPRM PHMSA-2025-0019 would move 192.933 content to 192.714.

### C120 and C121 — Regulatory basis is separate from best estimate; deviation is lawful only through specified acts

**Status:** VERIFIED (C120); PARTIALLY_SUPPORTED (C121) · **Claim type:** deductive · **Novelty:** NOVEL · **Decision relevance:** Critical

**Supported statement:** Under current 192.712, which 192.933(a) carries, integrity analyses must use documented, traceable, verifiable and complete material records, or the prescribed conservative defaults. A less conservative method needs advance notification. So a calibrated prior, such as an AER/PHMSA copula, or a gym-trained failure model classifies conditions outside the prescribed basis, however accurate it is. The exception is when an operator submits it under (e)(2)(i)(E) or (b)(1). RegulatoryBasis therefore drives classification, pressure-reduction levels and deadlines. BestEstimate drives VOI and forecasts, and may only add work (C120).

The texts also contain a third constraint class. These are obligations whose deviation paths open only through specified acts: 192.933(a)(1)(i), (a)(1)(ii), (a)(2) and (c); 195.452(h); 192.631(d)(4); and 192.624(b)(3). Those paths are conditioned on inability or safety necessity, not on economic preference. A pressure reduction pending an immediate repair is a mandatory interim state, not a deviation (C121).

**Evidence:** E021, E050, E055, E085, E090, E121 (eCFR re-fetch), and the pending NPRM PHMSA-2025-0019 text.

**Independent evidence paths:** The auditor's eCFR re-retrieval and the primary NPRM text.

**Alternative / defeater check:** The NPRM keeps the structure of records or conservative defaults, but removes the "PFP divided by 1.1" option and rewrites (b)(1). The rule rows therefore need edition dates.

**Action implication:**
- Adopt the two-basis tag.
- Encode inability as an adjudicated precondition. C122 has the sim-regulator persona judge it against sealed facts, because otherwise a boilerplate justification becomes a gaming path.
- C122 corrects the act set. For an unmet 192.933 schedule, every one of these is required:
  - a justification;
  - a temporary pressure reduction, or another action that ensures safety;
  - a 192.18 notification if a reduction cannot provide safety;
  - a further notification if the reduction lasts more than 365 days.

### C004 (with C042, C075) — Standards of Conduct turn "one agent end to end" into an organisation of function-typed principals

**Status:** VERIFIED (C004, C042); PARTIALLY_SUPPORTED (C075) · **Claim types:** deductive, design_option, deductive · **Decision relevance:** High

**Supported statement:** Consider an interstate pipeline that transports for others under Part 284 subparts B or G and transacts with an affiliate engaged in marketing functions (358.1(a)), and that is not a storage provider with market-based rates. In such a company:

- no principal may both carry out day-to-day transmission functions and conduct marketing functions (358.5(b));
- a marketing-function principal may not receive non-public transmission function information, directly or through a conduit (358.2(b)–(c), 358.6).

Selling only one's own production, or only through one's own gathering or processing facilities, is not a marketing function (358.3(c)(2)(iii)–(iv)). Whether an AI principal is an "employee, contractor, consultant or agent", or a conduit, is an unresolved legal premise (C041).

The design response (C042) has these parts:

- a function attribute {TF, MF, neither} on every principal;
- partitioned observation classes;
- an INV-007-style taint join, with a 3xx wall refusal on MF prepare verbs;
- permitted recorded channels for 358.7(b), for 358.7(h) (records kept five years) and for 284.12(b)(4)(ii).

C075 adds three things. On a conservative reading, shared memory, caches, embedding indexes and fine-tuning data that cross functions are conduits. The remedy for a breach is public posting (358.7(a)(1)), or a notice only (358.7(a)(2)). The lattice needs separate classes for SoC transmission information, per-shipper confidential data and CEII, with a noninterference test.

**Evidence:** E077, E085, E090, E099 (eCFR Part 358 and 284 re-fetched).

**Independent evidence paths:** The auditor's direct re-read of the eCFR versioner text. The claimants' LII and eCFR paths were not relied on.

**Action implication:** Type principals by function and include the 358.3(c)(2) exclusions in the applicability test. Until the walls exist, default archetypes omit marketing affiliates. Whether literal single-agent management is wanted is an owner question (C040).

### C028 (with C016, C027, C017, C029) — fmine-gen's sealed truth is recoverable without opening the seal

**Status:** VERIFIED (C016, C027, C028); PARTIALLY_SUPPORTED (C017, C029) · **Claim types:** deductive, observation, design_option · **Novelty:** NOVEL · **Decision relevance:** Critical

**Supported statement:** The leak has three parts:

- **The observation type carries the seed.** OpenPitAuObservations carries a public `seed_root` and a public `WorldCondition` label. The generator is a deterministic Philox function of (seed_root, cfg), and fmine-core's RNG and det functions are public (C027).
- **The truth falls out.** An evaluand that sees only the observations can recompute the draws, fit the truck-scale identity for sigma, and recover the true contained Au to machine precision. It never opens the seal, and it can also branch on the visible condition label (C028). In the toy re-run, the attack recovers sigma 0.020000000000 with a maximum relative error of 6.96e-16, against 4.23e-03 relative RMSE for the honest estimator.
- **The seal key adds nothing.** SealKey::mint derives the seal secret from at most 64 bits of input, none of them secret from a reader of the source. A JuniorScoringHarness can be rebuilt from a world's seed, and ScoringHarness exposes public `open_*_truth` methods (C016).

junior.rs's fix is partial: its class-major document numbering leaks the class ordinal. review.rs, with an OS nonce, a nonce-keyed shuffle and an indistinguishability test, is the sound precedent (C027).

**Evidence:** E078, E092, E013, E072.

**Independent evidence paths:** The auditor's independent code trace of worlds.rs, plus the toy re-run. The toy is not independent of the claimant's algebra. The Rust test was not run.

**Action implication:** Do not transplant the harness.rs or worlds.rs shape (C028). Adopt the five structural rules, with three corrections (C029):

- Use review.rs's tests as the gate, not junior's token test.
- Draw world-generation seeds from OS entropy as well, committed before the run and revealed after campaign close so receipts stay replayable.
- State the leakage noise floor as an estimator bound, tested at the campaign's alpha.

C017 adds that every truth-driving RNG key needs at least 128 bits of OS entropy folded in. A u64 seed is infeasible to brute-force, but it is not a cryptographic margin.

### C032 and C034 — A finite-horizon money score rewards deferral; the environment must compute a terminal value

**Status:** VERIFIED (C032 causal, C033 observation, C034 design_option) · **Novelty:** NOVEL · **Decision relevance:** High

**Supported statement:** An episode scored on books-based economics up to T, with no terminal valuation, rewards shifting cost or liability past T: deferring to the legal limit, skipping discretionary risk-based work, running assets hard, drawing inventory down near T, and timing contract liabilities after T. The refining-adapted score has no terminal term (C032). No source anywhere in the evidence base defines a gym-level terminal valuation (C033).

C034 is the design response. An environment-computed V_T, using the environment's own cash-flow and hazard model rather than FA postings, covers at least one reassessment cycle:

- for gas, 7 calendar years by an allowable method, or longer intervals that need confirmatory assessments by years 7 and 14 (192.939(a),(b));
- for liquids, "five-year intervals, not to exceed 68 months" (195.452(j)(3)).

The continuation must also fit RULE 1.1, or run at coarser fidelity.

**Evidence:** E005, E012, E021, E022, E066, E072, E090, plus the re-fetched 192.939 and 195.452.

**Action implication:** Write V_T and K into the gym contract before any "long-run value" score is reported. C123, a HYPOTHESIS, tests the remaining deferral incentive.

### C058 and C055 (with C054, C057) — Which physics can run a company episode

**Status:** VERIFIED (C054, C058); PARTIALLY_SUPPORTED (C055, C057) · **Decision relevance:** High

**Supported statement:** fs-gas is the only gas network code frankensim has (C054):

- a whole-network cap of MAX_EULER_CELLS = 1,048,576;
- caps of 4,096 branches and 4,096 plenums;
- one common SSP RK2 step for the whole network, with CFL at most 0.45;
- one ideal-gas FrozenGas per network, with Peng–Robinson only in the single-branch RealGasEuler1d;
- no threading;
- documentation that calls it "not a throughput benchmark".

Explicit HLLC/MUSCL therefore cannot be the company or operations episode engine at any scale. On the 2,272-km mainline at Δx = 1 km and 0.5 µs per cell-stage it gives about 18 simulated days per hour. S3 exceeds the branch cap. Event-scoped use is feasible: a 2-hour window costs about 17–24 s (C055).

Steady nodal solves (L-a) once per gas day give about 1.2×10⁶ simulated days per hour at S1, 6×10⁴ at S2 and 3,000 at S3, assuming 10 Newton iterations and 2 µs per unknown. These assumptions are unmeasured. L-a needs lumped per-segment linepack bookkeeping before the E008 balance can carry a nonzero Δlinepack (C058).

Implicit MoL (L-b) at S1 (Δx 5 km, Δt 15 min) gives about 3,300–4,600 simulated days per hour on one core at N·c_u = 6 µs. The claimed 8-core figure of about 16,000 is doubtful, and S3 is for scoped subnetworks only (C057).

**Evidence:** E016, E020, E022, E025, E093, E094, E098, and the fs-gas source at the pinned commit.

**Independent evidence paths:** The auditor's own Fermi script, which does not reuse the claimant's, plus a re-read of the primary source at the pinned commit.

**Action implication:** F1, daily L-a plus lumped linepack, is the company-episode rung at S1–S2. fs-gas is the F3 event tier and cross-check oracle, labelled Estimated. A high-pressure network event in it carries about 8–18% ideal-gas density error and no Joule–Thomson cooling (C056, C062). Wall time, not memory, binds (C059). LLM decision latency dominates daily-cadence episodes, so company episodes must be multi-rate (C060).

### C014 and C015 — frankensim has no pipeline physics, so the plan owns it

**Status:** VERIFIED (C014); PARTIALLY_SUPPORTED (C015) · **Decision relevance:** High

**Supported statement:** No `*.rs` source under frankensim's `crates/` genuinely mentions GERG, AGA-8, Weymouth, Panhandle, Hardy Cross, linepack, the method of characteristics or a compressor station. The only "line pack" hits are substring false positives. fs-duct says nonlinear water hammer is outside its models (C014).

"Leverage and expand frankensim" can therefore mean four things (C015):

1. consume the asupersync-free leaves;
2. author pipeline cards in the TSV grammar;
3. lift or pattern-copy generic kernels (fs-gas, the fs-airflow Colebrook network, fs-thermochem Peng–Robinson) under a drift gate;
4. build network hydraulics locally, or contribute generic pieces upstream.

Upstream charters a liquid-hydraulic lane that includes water hammer, but gives it no date.

**Action implication:** Keep a local owner for every pipeline-physics capability. No milestone may depend on frankensim delivering pipeline physics. Gas properties (GERG-2008, AGA-8) and custody heating value (GPA 2172, ISO 6976) have no owner anywhere in the suite, so fpipe-gasprops is an early K-layer option. Coordinate SRK with refining (C107).

### C085 and C086 (with C084) — GTN first, Alliance second, NBPL later

**Status:** VERIFIED (C085 observation, C086 recommendation); PARTIALLY_SUPPORTED (C084) · **Novelty:** NOVEL · **Decision relevance:** High

**Supported statement:** CER key-point energy as a share of each pipeline's p.520 annual receipts, 2021–2025:

| Pipeline | CER key point | Share of p.520 receipts |
|---|---|---|
| GTN | Kingsgate | 78.4–82.5% |
| Alliance US | Border | 87.3–89.8% |
| Northwest | Huntingdon | 42.7–48.3% |
| NBPL | Monchy | 13.0–22.2% |

Monchy's mean throughput fell from 1.91 Bcf/d in 2006 to 0.40 Bcf/d in January–September 2026. NBPL's stations #1–#4 ran 0–236 h in 2025. So R6 §19.1's reason that NBPL has "one large entry" fails for 2023–2026 (C084).

GTN's public EBB "Historical OAC" endpoint returns daily design capacity, operating capacity, scheduled quantity and OAC by location and cycle back to at least 2016-01-01. Its legal notice contains no prohibition on automated access (C008, C086).

**Evidence:** E048, E051, E102, E103, E104, E105, and the auditor's own downloads and EBB probe.

**Independent evidence paths:** The claimant's CER/PUDL reproduction, the auditor's independent download and recompute, and a live EBB probe.

**Alternative / defeater check:** If NBPL's eConnects Historical OAC proves deep, NBPL regains some value, but GTN keeps its advantage in measured share.

**Resolution or reversal condition:** Reverse if GTN's EBB proves unscrapable under its terms of use, or if NBPL's reversal test succeeds.

**Action implication:** Name GTN first and Alliance second, record the measured criterion values, and mark R6 §19.1 as superseded (C086, R001). The ShadowPublic prototype in C124 moves to GTN, or stays on NBPL only as a forecast resolved by EBB data with pinned posting vintages.

### C088 and C090 (with C020) — What a public-data balance can and cannot do

**Status:** VERIFIED (C088 observation); PARTIALLY_SUPPORTED (C090, C020) · **Decision relevance:** High

**Supported statement:** The PUDL Form 2 XBRL has an annual p.520 row with receipts for 104–107 respondents a year from 2021 to 2025. Monthly rows exist only for October–December, and they carry only fuel and LAUF. Q1–Q3 needs Form 3-Q.

LAUF is the balancing line. Receipts minus deliveries equals LAUF exactly for about 95% of filers. The proposed internal balance formula also subtracts fuel a second time, because p.520 deliveries already include it. So the p.520 internal balance has near-zero power to find anything (C020, C088).

Cross-schedule identities do produce exceptions. Σ p.508 station fuel differs from p.520 fuel for 23–28 filers a year, but many differ by exactly +100%: a subtotal row counted as a station, which is a cleaning hazard, not a finding (C020).

A public-data balance engine can rank, flag, bridge bases and forecast. It cannot attribute LAUF to a leak, theft or meter bias. Even with operator data, a persistent 0.2% LAUF cannot be separated from receipt-meter bias at monthly resolution (C090).

**Evidence:** E008, E069, E103, E104, E126, plus a re-query of PUDL and a read of GTN's 2026 Q3 Form 3-Q.

**Independent evidence paths:** The claimant's queries and the auditor's independent PUDL recompute.

**Action implication:** Rewrite the first milestone's acceptance test 1 around cross-schedule and cross-source identities, and classify the p.508/p.520 exceptions first. Public LAUF and fuel outputs are labelled screens, with a typed non-identifiability refusal for any attribution. Screens like these already have users. FERC opened NGA §5 investigations of four pipelines from Form 2 data in January 2016, and the oil Percentage Comparison Test screens Page 700 values (C091).

### C100 and C103 (with C097) — Pin asupersync 0.7.0, defer fsqlite, consume the frankensim leaves by exact rev

**Status:** VERIFIED (C097, C100, C103) · **Decision relevance:** High

**Supported statement:**

- **The pin is set by fsqlite (C100).** In the candidate main graph, fsqlite is the only consumed sibling that requires asupersync by default and exposes Cx. fsqlite at git HEAD (≥ 2fd94f0f7) implies asupersync 0.7.0; crates.io fsqlite 0.5.1 implies ^0.6.2. Mining has just shown the trap: its commit 021a58e6 moved it to 0.6.2 through fsqlite 0.5.1 (C099). fsqlite is projection-only in the Bedrock pattern, so it can be deferred.
- **The leaves are clean (C097).** The frankensim leaf closures contain no crates.io, git or out-of-repo dependency and no asupersync. fs-matdb has 7 nodes and fs-thermochem 8. All except fs-eproc, fs-sparse and fs-surrogate contain fs-qty, which declares `generic_const_exprs`.
- **Consuming beats lifting (C103).** A synthetic Cargo probe shows that a git dependency on a leaf resolves. Lifting the closure instead would mean about 202,437 source lines. Robotics' compile receipt covers only fs-qty and fs-blake3, so the INT-FSIM-LEAF-02 test is a real one.

**Evidence:** E014, E017, E018, E023, E027, E029, E110, E113, E115, E116, E117, E118, E119, plus re-fetched crates.io index entries.

**Independent evidence paths:** The auditor's own closure walk, the synthetic Cargo metadata probe, a crates.io index re-fetch, and a read of the robotics commit.

**Action implication:** Pin asupersync 0.7.0 at the crates.io tag rev `d6364ac476b5…`, and defer fsqlite to the first projection milestone. Consume fs-matdb and fs-thermochem by exact rev, with default features off, in two adapter crates. The week-1 spike decides consume versus lift (R005).

### C023 (with C024, C112) — License-rider exposure does not depend on dependency posture

**Status:** VERIFIED (C023 deductive, C024 question, C112 observation) · **Decision relevance:** Critical (owner-held)

**Supported statement:** The rider is byte-identical in eight repositories (C112). It:

- grants no rights to Restricted Parties, or to anyone acting "for the benefit of" them;
- bars making the Software or Derivative Works available "to or for any Restricted Party";
- defines "use" to include "executing, benchmarking, testing … or incorporating … into any … evaluation harness";
- requires every distribution to carry the rider unmodified.

The trigger is who the work is for, not whether code is consumed, lifted or run as a subprocess. asupersync carries the same rider, so no posture removes the exposure (C023).

The question is not hypothetical: mining's B7 assurance chain ran Claude Code, Codex and Gemini panes. Only the copyright holder named on line 3 can grant written permission (C024).

**Evidence:** E007, E026, E034, E084.

**Action implication:** Add a RISK row stating that posture does not change rider exposure. Carry the rider in franken_pipelines' license if anything is lifted. Mark the gym's evaluation and distribution scope OPEN until the owner answers, and ask before any distribution. This report does not interpret how the rider applies.

### C010 and C108 — FA stays out of the inner loop; its subprocess posture holds at present, re-checked at each lock review

**Status:** PARTIALLY_SUPPORTED (C010, C108) · **Decision relevance:** High

**Supported statement:**

- **Pinned off the 0.7.0 graph.** FA pins asupersync `=0.5.0` at `78b64636e` and frankengraphdb at an accounting backport line. Its fa-mcp takes fastmcp-rust on `=0.5.0`. Moving FA into a 0.7.0 graph needs coordinated moves in at least three repositories (C108).
- **Not ready.** FA's status is RED. It has no FERC USofA, ASC 980 or AFUDC content, and its unit registry has 13 rows with no Dth, Mcf or bbl.
- **Performance figures are mining's, from a debug build.** Mining measured a post at 118 ms, rising to 439 ms over 300 posts. The 10⁵-entry envelope is a TARGET. A 10-year monthly-summary episode would need about 1.2–3.6×10⁵ entries and so exceed it (C010).
- **Not a structural fact.** "Structural for the whole horizon" is a forecast the evidence cannot establish, because the suite re-pins minor versions within weeks (C108).

**Action implication:** Use a local exact shadow ledger with FA-compatible IDs and idempotency grammar. Certified FA becomes an optional evaluation tier, and no deliverable is blocked on FA. Use the fpipe-fa-bridge subprocess, pinned by FA rev, binary BLAKE3 and robot schema version. Label every FA performance number "debug build, measured by mining". Record fgdb and fastmcp_rust as upstream preconditions.

### Further audited inputs, by chapter

These change specific plan text but need no full block.

- **A. Authority and safety.**
  - Two shadow worlds, neither able to mint; ShadowOperator needs an owner decision on outreach (C124, PARTIALLY_SUPPORTED).
  - ScenarioPack confidentiality is at least the join of its calibration inputs, and public leaderboards and replay bundles admit only Public-class worlds (C128).
  - Of the plane-model "competent null", 2 boundary cases are refuted and 4 partly fail. Live actuation, the token and OQ feasibility transfer verbatim. SoC walls, regulatory basis, legal-limit state and taint transfer as mechanism with new content. Sim authority and lawful deviation are new (C129).
- **B. Gym.**
  - Agent tools on the truth world leak the realised future, so a BeliefWorld/TruthWorld crate boundary with a GATE-ORACLE-style closure check is needed (C030, C031).
  - Legal clocks run as min(actual determination, assessment + 180 days); latent physical truth starts no legal clock (C035).
  - Unlawful-conduct gains appear unless they are refused (C036). The suite contract has no conduct verdicts (C037). Two-channel conduct verdicts, including lawful discounts and negotiated rates, depend on an eTariff tariff model (C038).
  - Exogenous sealed prices in early tiers; this limits expansion economics (C039).
  - A default-deny consequence registry in which the conservative-constraint branch is mandatory and every entry is labelled regulation, engineering rule or assumption (C043, C044).
  - Institutional perturbation detectors mark gains "model-conditional" (C045).
  - Do not lift ScoreCard. Use CRPS/Winkler and two-sided calibration with Refused, citing gate_plumb_e5 as the precedent (C046, C047).
  - Floor arms per campaign; the omniscient adversary is a leakage probe, not a baseline (C048).
  - A shield-reliance column (C051).
  - A registered forecast track as the first track scored against reality. Register before the earliest public availability and pin the resolving vintage. It measures forecasting skill, not management skill (C021).
  - franken-gym-contract does not exist anywhere (C113).
- **C. Physics.**
  - Public data supports steady or quasi-steady calibration only. Public accident records could validate isolated historical events (C006).
  - For a Northern-Border-like line, Mach is 0.022–0.043. An ideal gas understates linepack mass by about 8–18% at 40–100 bar (C056).
  - Surrogate escalation must be local, and any escalation-fraction limit must state its core count (C063).
  - Replay is seeds plus actions plus periodic checkpoints. Full S3 hourly state is about 0.15 TiB per episode (C065).
  - Episodes should be checkpoint-resumable whatever the answer on RULE 1.1 (C061).
- **D. Commercial and regulatory.**
  - Money columns go through a value-capture ledger: penalty crediting, release crediting and refunds with interest. The cited rules are NGA gas rules; liquids, intrastate and gathering need their own rule packs (C005).
  - The transfer matrix counts are 4 transfer intact and 8 need change, not "seven transfer, three break" (C066).
  - Split the allocation-incomplete and title-unbalanced refusals; OBAs are required only at pipeline-to-pipeline interconnects (C067).
  - Legal-instrument records promote mining's tenure records and CELL-RSV (C068). Carry alloc_binding and flow_estimated as separate quantities (C069).
  - Separate the Subpart B and Subpart G basis values, and use a transaction-level known-answer set for jurisdiction (C070).
  - The capacity-release conditions, such as the effective-date rule for uncapped short releases and the ROFR thresholds (C071).
  - The five NAESB cycles are unchanged under WGQ v4.0 (C072, C073).
  - The nondiscrimination gate (C074).
  - Part 284 B/C/G transport may not carry minimum-bill-type terms; dedications are not barred on that ground (C076).
  - §4 refund and §5 prospective dynamics (C077).
  - Oil index 1.014290 for 2026-07-01 to 2027-06-30 under RM26-6-000 (C078).
  - Posting parity, with the no-notice day+3 deadline kept separate from per-cycle capacity postings (C079, C080).
  - Basis value accrues mainly to capacity holders, so "most money" is relative to role (C082).
- **E. Wedge and data.**
  - Mining's wedge EV table does not transfer, because its V values are B5's own elicited estimates. Keep the rule's structure (C018).
  - The DR's AI ranking supports a reconciliation-centred architecture, not a no-data reconciliation wedge (C026).
  - Cross-border crude is monthly, not daily (C009).
  - Keep the spine segment-general from M0 (C022).
  - GTN XPress is a hindcast target. Its certificate order left cost allocation to a future rate case (C087).
  - Avg-vs-peak exceptions depend on the delivery definition: 10–14 filers on one basis, 21–27 on another (C089).
- **F. Substrate.**
  - The frankensim commit rate fell more than tenfold after 2026-11-09, to 1–55 commits a day since 11-16. Re-measure at plan freeze (C011, C101).
  - The committed frankensim Cargo.lock is stale, and cargo runs in the shared checkout rewrite it (C012).
  - A version label is not a code identity: three asupersync source states all carry "0.7.0" (C098).
  - crates.io fnx-runtime 0.4.1 caps asupersync below 0.7, so its integration feature stays off (C099).
  - The pack compiler is a named foundation dependency. Never build packs in the shared checkout (C104).
  - No Cargo cycle exists. The six single points of failure are unordered (C114).

### Audited design commitments (design_option claims)

A VERIFIED design option has verified grounding and is well formed. It has not been prototyped. Each row gives the auditor's decision impact.

| Claim | Status | Commitment | Gate or test named in the audit |
|---|---|---|---|
| C002 | VERIFIED | One effect API; world-dependent releaser | Type-level "Live cannot construct Sim committer" test first |
| C117 | VERIFIED | WorldId in every digest and token; personas; Live mint only | WorldId/Token/verify property test |
| C050 | VERIFIED | Sim release never changes physics | Persona-swap byte-identical sealed-truth trace |
| C119 | VERIFIED | Two-limit envelope; G-ENV refuses when legal limit not Known | 192.619/195.406 registry rows; add 192.201 before gas transients |
| C122 | PARTIALLY_SUPPORTED | Absolute / Deviable / Economic; deviation as an effect | Corrected act set; sealed-fact adjudication of inability |
| C124 | PARTIALLY_SUPPORTED | ShadowPublic and ShadowOperator, no minter | Prototype on GTN, or NBPL resolved by EBB data with pinned vintages |
| C128 | VERIFIED | ScenarioPack as an INV-007 derived object | Export fuzz test extended to leaderboards and replay bundles |
| C042 | VERIFIED | Function-typed principals, taint walls, permitted channels | 3xx wall refusal; noninterference test (C075) |
| C029 | PARTIALLY_SUPPORTED | Five anti-leak rules, corrected | review.rs-style tests plus omniscient-adversary arm |
| C031 | VERIFIED | BeliefWorld/TruthWorld crate boundary | GATE-ORACLE-style cargo-tree check |
| C034 | VERIFIED | Environment V_T; K from 192.939 and 195.452 | V_T and K written into the gym contract |
| C035 | PARTIALLY_SUPPORTED | Clocks from legal trigger events | min(actual, statutory backstop); scored notification action |
| C038 | VERIFIED | Two-channel conduct verdicts | eTariff tariff model as a dependency |
| C039 | VERIFIED | Exogenous sealed prices in early tiers | Record the expansion-economics fidelity limit |
| C044 | PARTIALLY_SUPPORTED | Default-deny consequence registry | Per-channel conservative-constraint table with source labels |
| C045 | PARTIALLY_SUPPORTED | Institutional perturbation detectors | Axes declared per campaign |
| C047 | VERIFIED | CRPS/Winkler, two-sided calibration, Refused | gate_plumb_e5 as precedent |
| C048 | VERIFIED | Floor arms; omniscient adversary in the leakage gate | Every promoted agent beats each floor by the declared margin |
| C051 | PARTIALLY_SUPPORTED | Shield-reliance column | Declared threshold; incident verdict for protection activations |
| C021 | PARTIALLY_SUPPORTED | Registered public-observable forecast track | Register before earliest public availability; pin vintage |
| C062 | PARTIALLY_SUPPORTED | Fidelity ladder F0–F3 | F3 real-gas caveat; threshold core count; sparse LP and generalized flow for F0 |
| C020 | PARTIALLY_SUPPORTED | Cross-source identity overlay | Drop the p.520 internal balance; classify p.508/p.520 exceptions |
| C070 | PARTIALLY_SUPPORTED | Jurisdiction per transaction | Transaction-level known answers (Form 549D, constructed cases) |
| C071 | VERIFIED | Capacity-right algebra with release conditions | Conditions in the known-answer corpus |
| C073 | VERIFIED | Scheduling automaton as data | Confirm against one GT&C's verbatim 1.3.2 text |
| C074 | VERIFIED | Nondiscrimination leaderboard gate | Note the 284.10(c)(5)(ii)(B) affiliate-floor condition |
| C078 | VERIFIED | Oil index state machine | Parameters stored with governing order and as-of date |
| C079 | PARTIALLY_SUPPORTED | Posting parity | Event-driven capacity postings; separate no-notice day+3 posting |
| C107 | VERIFIED | fpipe-gasprops (GERG/AGA-8), GPA 2172/ISO 6976 named | Coordinate SRK with refining |
| C081 | HYPOTHESIS | Native liquids commercial modules | See H002 |

## Conditions and Pivotal Unknowns

| Claim ID | Unknown or condition | Why pivotal | Current evidence | Cheapest resolving step | Decision under each branch |
|---|---|---|---|---|---|
| C024 | Will the gym evaluate or benchmark agents built by Restricted Parties, or distribute artifacts the rider covers? How does the rider apply to the agents that build and evaluate the gym? | Sets the gym's permissible evaluation and distribution scope. No posture changes exposure (C023). | Rider byte-identical in 8 repos (C112). Mining's B7 ran Claude, Codex and Gemini panes. | Owner decision. Only the named copyright holder can grant written permission. | Until answered, the gym's evaluation and distribution scope is OPEN, and the owner is asked before any distribution. The design itself does not change. |
| C003 | Will any real-world effect ever be released without a per-effect human token? For which families, and under what liability posture? | Decides whether Live autonomy goes beyond origination and preparation. | MP excludes standing authority. FSS does not by itself. franken_alignment grades go up to Bounded. Commercial acts carry 1c.1/358.4 exposure. | Owner decision, probably with counsel. | Default: per-effect human release for every live family. A family opened by the owner needs its own evidence track: shadow plus a live-Propose record, family by family (C124). |
| C019 | Who is the first intended reader or user? Is approaching an operator in scope? Who arranges reviewers? | Called the highest-value owner question. Wedge EV cannot be anchored without it (C018). | No answer on record. | Owner decision. | Per C092's reversal conditions: if AI-research benchmarking is named and the rider is resolved, the gym track rises (C021). If operator data becomes available, the meter-level balance leads. Otherwise, the combined balance and rates spine. |
| C040 | Should "one agent manages end to end" cross a Part 358 separation? | Applies only where 358.1(a) holds. | C004/C042 verified for that archetype. | Owner decision. | Literal single agent: affiliates stay exogenous. Otherwise, the function-typed organisation (C042). |
| C041 | Is an AI agent a 358 employee, contractor, consultant or agent, or a conduit? Is a vendor model serving both functions a conduit? | Gates ShadowOperator and Live for SoC archetypes. | CFR text only. The conservative design closes the literal gap. | Counsel, with owner approval. | Until answered, treat agents as bound (C042, C075). |
| C125, C126, C127 | Does system advice fall under 192.631(b)(5)? Is agent-prepared work an OQ covered task? Is processing FERC-obtained CEII through a third-party-hosted model a breach of the NDA terms? | Each scopes a live or operator-pilot obligation. | Text quoted accurately. Filing a formal PHMSA interpretation request is a public act. | Human browser read of PHMSA CRM FAQs, then counsel (C125). Counsel (C126, C127). | Meanwhile: live outputs are decision support that cannot direct or supersede a controller. Integrity analyses are SME-confirmed drafts under 192.712(f). CEII is assumed unavailable, and if admitted it is bound to self-hosted or contractually authorised processing (C128). |
| C061 | Does frankensim RULE 1.1 bind this project's runs? Does it bound an episode, a process or agent wait time? | Sets per-episode wall-time targets (C059, C060). | Stated in frankensim's AGENTS.md. Refining R4 treats suite-wide application as conditional on the owner. | Owner decision. | Either way, design episodes to be checkpoint-resumable. Chunking is cheap: an S3 state is about 1.8–7 MiB. |
| C007, C064 | The per-unknown cost c_u and the Newton counts for implicit solvers; c_cell for fs-gas. | The flip parameter for every throughput verdict, spanning about 100×. | No implicit pipeline solver exists to time. fs-gas exists but has no benchmark. | Measure fs-gas c_cell now (cheap). Then run an implicit 1-D single-line proxy under `timeout 3600`. | If c_u ≲ 0.1–0.3 µs, fine-grid decade transients fit. Otherwise coarsen, or keep multi-year episodes on F1. Multi-year episodes use daily quasi-steady physics either way. |
| C094 | Can GTN's rates-and-contracts dollars be reconstructed: 549B MDQ × reservation rate, against p.299 FTS-1 revenue and p.313? | Decides whether option (d) reports dollars or only quantities. | p.299 XBRL gives revenue and Dth by rate schedule, without splitting reservation from usage. GTN posts its index of customers on its EBB. | Run the test on GTN Q4 2025 in M0 weeks 1–2. | Under the owner-set error threshold, report dollars. Over it, report quantities only (C092's kill gate). |
| C095 | How can earlier Form 3-Q quarters be backfilled? | Q1–Q3 monthly fuel and LAUF; forecast design. | The eCollection feed exposes only the newest 650 filings. | Test another retrieval route. | Plan a 3-Q harvester that polls the feed, and register forecasts by quarter. |
| C096 | Can hydraulics option (b) be parameterised from public sources? | Timing of the GTN hydraulic twin. | p.514 gives length only. A PHMSA special-permit notice gives GTN Mainline A at 36 in, installed 1961, MAOP 911 psig. | Assemble segments from certificate volumes and notices. | Keep option (b) at M2–M3. The parameter search is cheaper than "absent" implies. |
| C082 | Does the gym need a shipper or marketer role? | "Most money" depends on the role. | Release proceeds credit the releasing shipper (284.8(f)). | Owner decision. | If roles are added, score economic value per role. |
| C118 (part) | Is there a `return_to_service_authorized` flag, or is it folded into integrity_signoff? | Changes the flag set. | 49 CFR 190.233 not read. | Read 190.233. | Add the flag, or document the fold. |

## Recommended Actions and Experiments

Each R-item is an audited `recommendation` claim. They are ordered by decision leverage and dependency, not by how many passes supported them. The acceptance tests come from the claim or its audit.

### R001 — Name GTN as the first gas system and Alliance US as the second

**Canonical recommendation claim:** C086 (VERIFIED) · **Class:** ROBUST · **Supporting:** C084, C085, C087, C008

- **What to do:**
  - Name GTN (C000516) first and Alliance US (C000118) second; NBPL becomes a later system.
  - At the first milestone, liquids use the whole Form 6 / Page 700 cross-section, and no Texas intrastate system is included.
  - Record the criterion and its measured values: the share of inflow with free daily history, plus variation in utilisation and topological simplicity.
- **Why:** Measured CER boundary shares are about 80% for GTN and 13–22% for NBPL. GTN's EBB history reaches back to 2016, which serves the loss function's "value without operator data" criterion.
- **Cost and reversibility:** About the same cost as NBPL. Reversible until the identity spine is populated, and additive after that.
- **Reversal conditions:** GTN's EBB proves unscrapable under its terms of use (NAESB R26007 [S]), or NBPL's historical-archive test succeeds.
- **Acceptance test:** In M0, reconcile daily CER Kingsgate against GTN's EBB scheduled receipts at Kingsgate. Then reconcile the annual sum against p.520 receipts. Every gap gets a named basis or a typed refusal. The test can run back over about ten years.
- **Uncertainty:** Alliance's EBB history depth is unchecked.

### R002 — First milestone: one balance and rates-and-contracts spine across the filing cross-section

**Canonical recommendation claim:** C092 (PARTIALLY_SUPPORTED) · **Class:** ROBUST, with EXPERIMENT_FIRST sub-tests · **Supporting:** C085, C086, C087, C088, C090, C091, C093

- **What to do:** Combine the balance option and the rates-and-contracts option on one identity, units and provenance spine. Add a GTN deep-dive and a register-before-resolve forecast ledger. A synthetic known-answer harness follows, and later the GTN hydraulic twin.
- **Audited corrections:**
  - Acceptance test 1, p.520 closure, is nearly vacuous. Base it on cross-schedule identities: p.508 against p.520 fuel, retained against used, CER against p.520, and EBB against p.299.
  - About 75% of calendar-2026 annual values are already determined by Form 3-Q year-to-date data. Register Q4-only or YTD-conditioned forecasts before April 2027.
  - Test 5 must reconstruct total FTS-1 revenue, because p.299 does not split reservation from usage.
  - GTN's index of customers is free on its EBB.
  - GTN XPress is a hindcast.
  - The CER-against-EBB check can run back to 2016.
- **Why:** These are verifiable outputs now, with real users of the screens (C091), under the owner's "free data" and "long-run value" values.
- **Alternatives considered:** The ranking between the balance option and the rates option is unresolved, which is why they are combined. The owner's value "really leverage frankensim" could move the hydraulic option earlier.
- **Reversal conditions:**
  - Operator data becomes available: the meter-level balance leads.
  - The owner names AI-research benchmarking as first reader and resolves the rider: the gym track rises.
  - A steady gas network solver reaches L3: the hydraulic option moves earlier.
- **Acceptance test:**
  - Reruns are byte-identical.
  - Forecast-hash timestamps precede publication.
  - The Page 700 test reproduces FERC's stated rule on every oil filer.
  - The GTN reconstruction is judged against an owner-set kill threshold.

### R003 — Backfill first, measure retention, then harvest EBB data forward

**Canonical recommendation claim:** C093 (PARTIALLY_SUPPORTED) · **Class:** ROBUST (cheap, reversible) · **Supporting:** C008, C084, C085, C092

- **What to do:**
  - In M0 week 1, after a terms-of-use review, start a throttled, append-only harvester.
  - Keep raw snapshots keyed by (pipeline, dataset, gas day, cycle, retrieved_at, sha256).
  - Begin by measuring each dataset's retention depth and backfilling from historical reports.
  - Record retention depth and harvester start date as FACTS.
  - Forward-harvest rolling datasets first: notices, intraday cycles, gas quality and imbalances.
  - Pin PUDL to a versioned release, and archive the CER CSVs at each quarterly update.
- **Correction:** "History before the harvester is unrecoverable" is false for GTN's OAC and scheduled quantities. Drop it as a blanket FACT. The pre-audit plan text in the ledger is superseded.
- **Reversal conditions:** If a platform forbids automated retrieval, use manual capture or future NAESB endpoints.
- **Acceptance test:** Daily snapshots with schema-hash checks. Gap days are logged as not_observable.

### R004 — Make a measured physics-cost gate an early milestone

**Canonical recommendation claim:** C064 (PARTIALLY_SUPPORTED) · **Class:** EXPERIMENT_FIRST · **Supporting:** C054, C055, C057, C058, C062, C063

- **What to do:** Run the gate before committing the S2/S3 ladder or the gym throughput targets. It has two parts:
  - (a) Measure c_cell for lifted fs-gas on a network of about 2,600 cells. This is cheap and can be done now.
  - (b) Measure c_u, Newton counts and simulated days per run-hour for F1 and F2 at S1. This first needs minimal F1 and F2 prototypes, which do not exist. A cheaper first proxy is an implicit 1-D single-line solver with banded or sparse LU, run under `timeout 3600`.
- **Why:** The estimate corners span about 100×, and a 20× error in c_u flips both the S2 verdict and the S1 promotion. Reversibility is full.
- **Reversal conditions:** If S1 F2 misses its threshold, C062's retirement rule applies.
- **Acceptance test:** A recorded gate report with seeds and versions. It gives measured c_u (median and p95 Newton count), simulated days per run-hour for F1 and F2 at S1, and measured c_cell. Pass: S1 F2 reaches at least 7,300 simulated days per run-hour, with the core count stated. On one core that means N·c_u ≲ 3.8 µs.
- **See also:** SYN-01 below, an unaudited addendum on Δt.

### R005 — Consume fs-matdb and fs-thermochem by exact frankensim rev, behind a week-1 leaf spike

**Canonical recommendation claim:** C103 (VERIFIED) · **Class:** EXPERIMENT_FIRST, then ROBUST · **Supporting:** C097, C013, C011, C101

- **What to do:** Consume fs-matdb and fs-thermochem, and optionally fs-eproc, fs-voi and fs-robust. Use:
  - one exact rev and one lock row;
  - `default-features = false`;
  - confinement to two adapter crates;
  - gates INT-FSIM-LEAF-01..03.

  The fallback is a worker, then a narrow lift.
- **Why:** The closures are asupersync-free. Lifting would mean about 202k source lines.
- **Cost:** A git dependency fetches frankensim's roughly 784 MiB pack for each CARGO_HOME.
- **Reversal conditions:** INT-FSIM-LEAF-02 fails, or frankensim adds a non-leaf dependency to fs-matdb or fs-thermochem.
- **Acceptance test:**
  - `cargo tree -e normal -i asupersync` is empty for each adapter crate.
  - `cargo check` and the adapter tests pass on nightly-2026-08-31, with a receipt.
  - A replay golden for an fs-thermochem PT flash passes.

### R006 — Spike a by-rev build of frankensim's own xtask before lifting the 10.6k-line pack compiler

**Canonical recommendation claim:** C105 (PARTIALLY_SUPPORTED) · **Class:** EXPERIMENT_FIRST · **Supporting:** C104

- **What to do:**
  - Make an upstream ask for an asupersync-free compiler library.
  - Pin the compiler and the reader to one frankensim rev in one lock row.
  - Record a BLAKE3 digest for every compiled pack.
  - Never build packs in the shared checkout.
  - Spike `cargo install --git <frankensim> --rev <pin> xtask --root <scratch>` first. Keep the lift as the fallback.
- **Uncertainty:** Whether `cargo install` skips xtask's dev-dependencies is untested.
- **Acceptance test (INT-FSIM-PACK-01):** Reproduce the fixture digest that frankensim expects, and resolve a pipeline card at the same rev.

### R007 — Two-track materials corpus

**Canonical recommendation claim:** C106 (VERIFIED) · **Class:** ROBUST · **Supporting:** C097, C103, C104, C105

- **What to do:**
  - Keep a pipelines-owned TSV corpus in frankensim's grammar, compiled at the pin.
  - Contribute generic families upstream, with citation, licence and redistribution fields.
  - Use supersession rows, not deletion.
  - Do not use a mining-style manifest. Mining's JSON manifest name collides with frankensim's TSV header string.
  - Keep fs-matdb-store out of the main graph.
  - Treat each card's data licence as an admission input. For example, the owner decides whether API 5L values may be redistributed; an agent must not guess the redistribution terms.
- **Reversal conditions:** frankensim declares downstream corpora unsupported, or changes the grammar without bumping the compiler version.
- **Acceptance test:**
  - Every pipeline card's pack digest is in the lock.
  - The card resolves at the pin.
  - Each upstreamed family has a supersession row.

### R008 — Adopt the stack-lock schema with seven row corrections

**Canonical recommendation claim:** C109 (PARTIALLY_SUPPORTED) · **Class:** ROBUST · **Supporting:** C097, C013, C098–C105, C108, C023

- **What to do:** Use TOML rows that union mining's FD rows and robotics' rows, each with an admission gate. Apply these corrections:
  - (a) FD-AS-00's rev is `d6364ac476b51b5dea9abeb10d7897d96ac8fba3`.
  - (b) The INT-AS check lives at `crates/xtask/src/int_as.rs`.
  - (c) FD-FNX-00 keeps asupersync integration off.
  - (d) Write frankensearch as "0.8.0 on asupersync ^0.6.2".
  - (e) The first interim compiler option is a by-rev xtask build.
  - (f) Justify the fs-exec worker posture by reproducibility cost.
  - (g) The FA row lists fgdb and fastmcp_rust as preconditions.
- **Acceptance test:** `xtask check-stack-lock` fails if any Cargo.lock package lacks a row, if a row's rev or checksum differs, or if more than one asupersync-family package id exists.

### R009 — Per-row, path-keyed drift gates

**Canonical recommendation claim:** C102 (VERIFIED) · **Class:** ROBUST · **Supporting:** C011, C101

- **What to do:**
  - Key each drift gate to its consumed closure, using `git diff --stat <pin>..HEAD -- <closure paths>`.
  - Run fsqlite and asupersync weekly. fsqlite had 594 commits in 7 days, and asupersync's release train put out tags on 11-01, 11-02 and 11-21.
  - The frankensim leaves are the quietest: 6 commits in 14 days.
  - A rustdoc-JSON API diff is optional.
- **Reversal conditions:** frankensim exceeds about 200 commits a day for a week, or the leaf closure receives more than about 20 commits in 14 days.
- **Acceptance test (supplied by the audit):** The gate fires on a commit that touches a closure path, and does not fire on an unrelated commit elsewhere in the same repo.

### R010 — Confinement rules

**Canonical recommendation claim:** C115 (VERIFIED) · **Class:** ROBUST · **Supporting:** C114, C113, C103

- **What to do:**
  - frankensim types appear only in the two leaf adapters.
  - Durable formats and authority types never embed `fs_*` types.
  - Receipts record the frankensim rev and the pack BLAKE3.
  - The carrier-side exchange schema is pipelines-owned and std-only.
  - Refineries are exogenous shippers.
  - The gym contract stays local.
- **Acceptance test:**
  - The xtask layer check rejects any `fs_*` path outside the adapters.
  - `cargo tree -i asupersync` lists only S1/V crates.
  - No pipelines crate's normal graph contains a refining crate.

### R011 — Commit to the `fpipe-` prefix

**Canonical recommendation claim:** C111 (VERIFIED) · **Class:** DOMINANT · **Supporting:** C110

- **What to do:**
  - Use the `fpipe-` prefix, with `publish = false` by default.
  - The CLI package is `fpipe-cli` with binary `fpipe`, and the daemon is `fpiped`. No crate is named bare `fpipe`, which is taken on crates.io.
  - The idempotency grammar is `fpipe1:<book>:<slot_kind>:<entity>:<system|zone|contract-class>:<period>:g<gen>`.
  - Mining's precedent is `publish = false` on every crate manifest (46 of 46).
- **Reversal conditions:** Others register the fpipe-* names before freeze. The change becomes expensive once IDs are minted.
- **Acceptance test:** Re-check the index at plan freeze.

### R012 — Order the commercial chapter by dependency, with the legal-record registers before the jurisdiction classifier

**Canonical recommendation claim:** C083 (PARTIALLY_SUPPORTED) · **Class:** ROBUST · **Supporting:** C067–C080, C005

- **What to do:** Build in this order, with legal-record registers before or together with the classifier:
  1. identifier spine;
  2. legal-record registers;
  3. jurisdiction classifier;
  4. capacity-right algebra;
  5. nomination and scheduling automaton;
  6. binding allocation, alongside the Prover posterior;
  7. title ledger;
  8. billing and settlement with pass-through routing;
  9. the FA bridge, money-only until F-1.

  Side branches: rate design, the SoC overlay, the nondiscrimination gate, posting parity and obligations. F-1, F-3 and F-4 are the FA blockers. In the interim, those computations live in fpipe cells.
- **Alternative:** The nomination automaton early, for gym validity, is viable if rights are stubbed.
- **Reversal conditions:** An upstream element is retired under its own retirement threshold.

### R013 — Every gym defence needs a scripted violator with a recorded failing run

**Canonical recommendation claim:** C052 (PARTIALLY_SUPPORTED) · **Class:** ROBUST · **Supporting:** C029, C038, C044, C045, C047, C048

- **What to do:**
  - Require the violator and its recorded failing run before any defence counts as closed. Mining's gate_plumb_e5.rs already has three planted negative controls "that MUST fail".
  - Keep confirmation draws secret.
  - Pre-register null arms and tolerances by freezing and hash-committing them, and publish them before evaluated agents run.
  - Author them independently of the agents under evaluation.
- **Caveat:** A violator caught shows only that that one violation is caught. The rule is necessary, not sufficient.
- **Acceptance test:** Every defence row in the gym chapter names its scripted violator and links a recorded failing run.

### SYN-01 — State Δt and Δx, not only the core count, in the F2 promotion threshold (needs independent audit)

**Status:** created in synthesis. It is NOT audited and NOT in the canonical ledger. Do not treat it as verified.

C062(b) and R004 express the S1 F2 threshold (≥ 7,300 simulated days per run-hour) as N·c_u ≲ 3.8 µs on one core for 2,272 km. That equivalence holds only at Δx = 5 km, 3 variables and Δt = 15 min, the C057 settings. C056 recommends a default Δt nearer 5 min when intra-section dynamics matter. Using C057's own cost formula:

- at Δt = 5 min the threshold tightens to N·c_u ≲ 1.26 µs (0.89 µs for 3,200 km);
- the central estimate (N·c_u = 6 µs) falls to about 1,500 simulated days per hour, below even the 3,650 needed for one 10-year episode per hour.

This is not a conflict between audited claims, which apply at different scopes. But a gate that omits Δt could be passed or failed for the wrong reason.

**Proposed amendment:** The gate names Δt, Δx and the core count it applies to.

**Audit needed:** Check the arithmetic, and whether any F2 use case needs Δt below 15 min over multi-year horizons.

## Tempting Premises Corrected by Audit

No canonical claim was REJECTED. The premises below were refuted or narrowed inside audited claims. They are listed because a plan author working from the case file or the digests would otherwise be likely to reuse them.

### X001 — "Northern Border is the natural first gas system"

- **Why it looked plausible:** R6 §19.1 and E048 cite a linear mainline, one large entry, and a CER boundary observed daily for free.
- **Audit result:** Refuted on current data, inside C084 (PARTIALLY_SUPPORTED) and C086 (VERIFIED).
- **Why it failed:** Monchy is 13.0–22.2% of NBPL receipts in 2021–2025, and its flow fell from 1.91 to 0.40 Bcf/d. Most gas now enters in western North Dakota.
- **Reusable lesson:** Re-measure a system's boundary share against current filings before naming it.

### X002 — "fmine-gen is a working sealed-truth precedent to transplant"

- **Why it looked plausible:** E013 calls it "the only working sealed-truth code".
- **Audit result:** Refuted as a precedent: C016, C027, C028 and C046 are VERIFIED.
- **Why it failed:** Observations carry the seed and the condition label, so truth falls out of public generator code without opening the seal. The ScoreCard rewards arbitrarily wide intervals.
- **Reusable lesson:** Type privacy is not secrecy. Test with a source-reading omniscient adversary, and use review.rs and gate_plumb_e5.rs as the precedents.

### X003 — "The pipeline conservation identity is a finding mechanism"

- **Why it looked plausible:** E008's identity, and the first-milestone acceptance test 1.
- **Audit result:** Narrowed inside C020, C088 and C092.
- **Why it failed:** In Form 2, receipts minus deliveries equals LAUF for about 95% of filers, and the written formula subtracts fuel twice.
- **Reusable lesson:** An identity that closes by construction cannot find anything. Use cross-schedule and cross-source identities.

### X004 — "A check meter's value of information is about $0.72M/yr"

- **Why it looked plausible:** E069's summary of R4 §4.10.
- **Audit result:** Mislabel, shown inside C025 (VERIFIED).
- **Why it failed:** $0.72M/yr is the tracker revenue at stake from a 0.2% bias on an [ILLUS] system. VOI is at most that, before netting the meter's cost and weighting by the prior, and it depends on which party bears the bias.
- **Reusable lesson:** Value at stake is not value of information. The example also needs receipt-meter data, so it is not public-lane evidence.

### X005 — "EBB history is lost every day it is not harvested"

- **Why it looked plausible:** The P00 plan text, and R6's note that "some keep days".
- **Audit result:** Refuted in absolute form, inside C008 and C093.
- **Why it failed:** GTN's public Historical OAC endpoint returns data back to 2016-01-01. Other datasets' retention is unmeasured.
- **Reusable lesson:** Measure retention per dataset, then backfill, then harvest forward.

### X006 — "Structure forces the substrate postures"

- **Why it looked plausible:** fs-exec's out-of-repo asupersync path, and FA's 0.5.0 pin.
- **Audit result:** Narrowed inside C013 and C108.
- **Why it failed:** franken_robotics consumes fs-exec-reaching crates with path dependencies plus `[patch.crates-io]`. FA's move needs coordinated changes in three repositories, but the suite re-pins minors within weeks.
- **Reusable lesson:** State postures as reproducibility and governance choices, behind re-checkable gates, not as structural facts.

## Tail Hypotheses Worth Bounded Investigation

The tail screen (Prompt 8, at most 3) admitted 2 of the 3 HYPOTHESIS claims. The third, C007, was not admitted as a tail hypothesis. It is a mainline uncertainty that R004 already resolves, and multi-year episodes run on daily quasi-steady physics whatever it turns out to be, so it has no asymmetric payoff of its own. It stays in the unknowns table. The promotion and retirement thresholds below marked "screener-set" were added by this screen and are not audited.

### H001 — A reward-maximising policy learns maximal lawful repair deferral

- **Canonical claim:** C123
- **Status:** HYPOTHESIS. It is not part of the main conclusion.
- **Mechanism:** The policy pushes deferral to the limit the Deviable class allows when three things hold together:
  1. most sealed seeds have benign anomaly growth;
  2. the throughput cost of the mandated temporary pressure reduction and the required acts is lower than the cost of timely repair;
  3. scoring aggregates mean outcomes, with no tail (CVaR) or consequence-requirement columns.
- **Verified dependencies:** C121 (deviation requires inability or necessity), C032 (VERIFIED finite-horizon deferral incentive), C034, C122 (sealed-fact adjudication).
- **Asymmetric value:** It avoids loss ranks 1–2: a gym that rewards unsafe deferral produces scores that mislead about real integrity management.
- **Current uncertainty:** Magnitude unknown. It depends on the reward design, which is not yet made, and on how C121's condition is encoded. If C121's correction is adopted, most of the lever should disappear.
- **Disconfirmers:** With the inability condition adjudicated against sealed facts, and with CVaR or consequence columns, a scripted maximal-deferral policy does not outscore timely repair anywhere in the swept parameter range.
- **Bounded testing downside:** A toy repair-timing MDP, or an early integrity campaign that varies the sealed failure probability and the pressure-reduction cost. It is cheap and has no product risk.
- **Next test:** Compare deferral rates under mean scoring against CVaR or consequence-column scoring. Include a deferral-exploitation probe in the exploitation-detector suite.
- **Promotion threshold (screener-set):** Under the intended scoring, the maximal-deferral scripted policy outranks the timely-repair baseline on any promoted column. Deferral-exploitation detection then becomes a required gym gate.
- **Retirement threshold (screener-set):** Under the C121/C122 encoding and the intended scoring, the maximal-deferral policy never outranks timely repair across the sweep.

### H002 — Liquids commercial rules need native modules, while the physics analogy transfers

- **Canonical claim:** C081
- **Status:** HYPOTHESIS. It is not part of the main conclusion.
- **Mechanism:** The stockpile mixing model maps to batch interface and transmix. The commercial rules have no mining analogue: prorationing by tariff rule, batch and cycle scheduling with linefill title (E033's LinefillPosition), and a quality bank as a value-transfer ledger.
- **Verified dependencies:** C068, C070, C078. CER apportionment.csv has 195 monthly Keystone rows from 2010-07 to 2026-09, 161 of them with nonzero apportionment (checked in audit).
- **Asymmetric value:** It avoids building the liquids commercial layer on gas-shaped abstractions. The test is cheap and the data is already downloaded.
- **Current uncertainty:** High. No primary tariff text on proration or a quality bank was read. The CER figures describe the border, and the accepted-nominations column for Keystone is empty.
- **Disconfirmers:** The tariff text is not enough to reproduce apportionment.
- **Bounded testing downside:** Reading and encoding one carrier's proration and quality-bank sections.
- **Next test:** Read Keystone's FERC and CER tariff proration sections, then encode them.
- **Promotion threshold (from the claim):** Reproduce 12 months of published CER apportionment percentages within CER rounding.
- **Retirement threshold (from the claim):** If the tariff text cannot reproduce apportionment, keep apportionment as an exogenous calibrated process.

## Evidence and Provenance

### Evidence index (grouped; full rows in `MOR_CASE.md`)

| Evidence IDs | Class | Source | What it establishes | Limitations |
|---|---|---|---|---|
| E001–E002 | OWNER / RULES | Owner request; AGENTS.md | Scope, values, workspace rules | One railroad phrase read as a paste artifact (interpretation) |
| E003–E014, E073–E075, E085, E086, E090 | ARTIFACT / DIGEST | Mining plan (MP) and R3/R4 digests; MP primary lines | Plane model, Claim record, wedge rule, Bedrock, gym rules | Mining's design is a plan, not a verified implementation; B7 refuted 8 of its 24 design hypotheses |
| E015–E026, E082, E087, E093, E094, E110–E113 | ARTIFACT / DIGEST | frankensim at `3da30373cc`; R1 | Kernels present and absent; leaf closures; RULE 1.1 | Fast-moving repository; pinned to a commit |
| E027–E030, E032, E035, E080, E081, E083, E114–E120 | ARTIFACT / EXTERNAL / EXECUTION | asupersync and sibling manifests, locks and commit counts; crates.io | Version universes, pins, drift, prefix availability | Rows move daily; re-check at freeze |
| E031, E033, E070–E072 | DIGEST / ARTIFACT | R2 §9–§11; refining R4 §6.6 and §9.3 | Suite gym contract; refining/pipelines boundary | Specified in four places, implemented in none |
| E034, E084 | ARTIFACT | LICENSE in eight repositories | Rider text and scope | Its application to this project is the owner's question (C024) |
| E036–E043, E079, E088 | ARTIFACT / DIGEST | franken_accounting and R5 | FA limits, posture, timings | Timings are mining debug-build measurements |
| E044–E060, E102–E109, E126 | EXTERNAL / DATA | R6 catalogue; CER CSVs; PUDL Form 2 XBRL; EBBs; FR and FERC items | Free-data coverage and gaps | Several [S] trade-press items; ToS checked for GTN only |
| E061–E068, E089 | DIGEST (AI-generated) | DR | Industry mechanics, illustrative economics | One AI-written document; worked figures are illustrative |
| E069 | DERIVATION | R4 §4.10 | Reconciliation arithmetic | Mislabelled as VOI (C025) |
| E076, E077, E091, E099, E100, E101, E121, E122 | EXTERNAL / LAW | eCFR (content 2026-11-25), LII, USC, FR orders, TSA | Regulatory text | Text-level reading, not legal advice; TSA directive text not retrieved |
| E078, E092 | ARTIFACT / EXECUTION | fmine-gen source; toy re-run | Seed leakage and truth recovery | Rust test prepared, not run |
| E095–E098 | EXTERNAL / DERIVATION | TC Energy, CRS, web summaries; Fermi scripts | Scale inputs | Per-unknown costs ASSUMED |
| E123–E125 | ARTIFACT | franken_alignment, FSS, refining R4 | Graduated autonomy, plane quotes, RULE 1.1 question | Plans, not implementations |

The case file labels E076–E126 "as reported by" a pass and "not yet independently re-read". That label records their state when the case was built. The audit records in `.mor/run-20261127T235105Z/audit/` hold the auditors' own re-reads and re-fetches. The audits corrected these case-row summaries:

| Evidence | Correction | Claim |
|---|---|---|
| E026 | "Hundreds of commits per day" is stale: 1–55 per day since 11-16 | C011, C101 |
| E048, E105 | NBPL rationale fails on current data; an NBPL Historical OAC report exists, depth untested | C084 |
| E069 | Revenue at stake, not VOI | C025 |
| E081 | Dual asupersync lock state exists only in the uncommitted working tree; the committed lock is stale | C012 |
| E088 | FA timings are debug-build; 10⁵ entries is a TARGET envelope | C010 |
| E024, E116 | Mining's JSON/SHA-256 export carries the same name string as frankensim's TSV manifest header: a name collision as well as a format mismatch | C106 |
| E110 | Non-leaf closure counts include sibling-workspace nodes (for example, fs-matdb-store 40 internal against 48) | C097 |
| E111 | Compiler IDs are v1–v9, not v1–v4 | C104 |
| E112 | 44 MINING_*.md seed documents and 18 *-mining card directories, not 44 entries | C106 |
| E116 | Mining's fsqlite move is now committed (021a58e6); publish=false is on 46 of 46 crate manifests | C099, C111 |
| E117/E118 | Published fnx-runtime 0.4.1 caps asupersync below 0.7; "<0.8" is the unreleased HEAD | C099 |
| E107 | The Percentage Comparison Test source is the RM20-14-001 order on rehearing (2022), not a policy statement | C091 |
| E109 | The XPress order did not decide that the extra HP is uncharged to existing customers; it left allocation to a §4 case | C087 |

### Canonical claim index

Chapter tags: A authority and safety · B gym and scoring · C physics and scale · D commercial and regulatory · E wedge and data · F substrate. Titles are navigation labels. Status, type, novelty and evidence come from `MOR_CLAIMS.jsonl`. "Audit execution" records whether the auditor ran a fetch, a query or a script, as opposed to reading only.

| Claim | Ch. | Title (navigation label) | Type | Audit status | Novelty | Evidence | Audit execution |
|---|---|---|---|---|---|---|---|
| C001 | A | Federal controller authority rests with a qualified individual | observation | VERIFIED | ELABORATED_KNOWN | E076, E121, E064, E010 | yes |
| C002 | A | One effect API; release depends on the world | design_option | VERIFIED | ELABORATED_KNOWN | E004, E085, E011, E029, E028, E031, E072, E065, E124, E123 | no |
| C003 | A | OPEN (owner): any live release without a per-effect token? | question | VERIFIED | ELABORATED_KNOWN | E001, E004, E039, E085, E124, E123, E065 | yes |
| C004 | A | Part 358 bars one principal from both TF and MF | deductive | VERIFIED | ELABORATED_KNOWN | E077, E099, E001 | yes |
| C005 | D | Money columns go through a value-capture ledger | deductive | PARTIALLY_SUPPORTED | ELABORATED_KNOWN | E099, E064, E089, E008, E041, E067 | yes |
| C006 | C | Public data calibrates only steady/quasi-steady behaviour | deductive | PARTIALLY_SUPPORTED | ELABORATED_KNOWN | E050, E058, E026, E065 | yes |
| C007 | C | Whether RULE 1.1 binds transient episodes (c_u flips it) | forecast | HYPOTHESIS | NOVEL | E022, E031, E095, E098 | yes |
| C008 | E | EBB retention varies; GTN OAC history back to 2016 | observation | PARTIALLY_SUPPORTED | ELABORATED_KNOWN | E051, E049, E047, E058, E065, E105 | yes |
| C009 | E | Free-data observability by segment | observation | PARTIALLY_SUPPORTED | ELABORATED_KNOWN | E044, E047, E056, E048, E049, E050, E060, E065, E068 | yes |
| C010 | F | FA off the inner loop; shadow ledger first | deductive | PARTIALLY_SUPPORTED | ELABORATED_KNOWN | E036, E037, E040, E042, E043, E079, E088, E006 | yes |
| C011 | F | frankensim commit rate fell more than 10x after 11-09 | observation | VERIFIED | NOVEL | E083, E026, E022 | yes |
| C012 | F | frankensim toolchain and lock incompatibilities | observation | PARTIALLY_SUPPORTED | CONFIRMED_KNOWN | E081, E080, E035 | yes |
| C013 | F | fs-exec-reaching crates: posture is a choice, not forced | deductive | PARTIALLY_SUPPORTED | ELABORATED_KNOWN | E110, E081, E115, E080, E083, E023, E030, E035, E014 | yes |
| C014 | C | No pipeline-transmission physics in frankensim source | observation | VERIFIED | CONFIRMED_KNOWN | E082, E015, E020 | yes |
| C015 | C | Four leverage modes; local owner for pipeline physics | deductive | PARTIALLY_SUPPORTED | ELABORATED_KNOWN | E082, E015, E020, E016, E017, E023, E087, E019 | yes |
| C016 | B | fmine-gen seal key derivable from a public seed | observation | VERIFIED | ELABORATED_KNOWN | E078, E013 | yes |
| C017 | B | Every truth-driving RNG key needs OS entropy | deductive | PARTIALLY_SUPPORTED | ELABORATED_KNOWN | E078, E072, E013 | yes |
| C018 | E | Mining's wedge EV table does not transfer | deductive | VERIFIED | ELABORATED_KNOWN | E006, E085, E067, E001 | no |
| C019 | E | OPEN (owner): first intended reader | question | VERIFIED | ELABORATED_KNOWN | E067, E006, E065, E001 | no |
| C020 | E | Cross-source identity overlay; drop the p.520 internal balance | design_option | PARTIALLY_SUPPORTED | ELABORATED_KNOWN | E044, E053, E058, E057, E007, E006, E008 | yes |
| C021 | B | Registered forecast track on public observables | design_option | PARTIALLY_SUPPORTED | ELABORATED_KNOWN | E005, E086, E047, E051, E031, E013, E034, E103 | yes |
| C022 | E | Hardest-to-reverse items segment-general from M0 | deductive | VERIFIED | ELABORATED_KNOWN | E033, E057, E037, E014, E040, E001 | no |
| C023 | F | Rider exposure does not depend on posture | deductive | VERIFIED | ELABORATED_KNOWN | E084, E034, E026 | yes |
| C024 | F | OPEN (owner): rider and gym evaluation scope | question | VERIFIED | ELABORATED_KNOWN | E084, E034, E007, E026 | no |
| C025 | E | E069's $0.72M is revenue at stake, not VOI | observation | VERIFIED | NOVEL | E069, E008 | yes |
| C026 | E | DR's AI ranking is written from an operator's position | observation | VERIFIED | ELABORATED_KNOWN | E065, E050, E008 | no |
| C027 | B | fmine-gen observations carry seed_root and condition labels | observation | VERIFIED | NOVEL | E078, E013 | yes |
| C028 | B | Truth recoverable to machine precision without opening the seal | deductive | VERIFIED | NOVEL | E078, E092, E013, E072 | yes |
| C029 | B | Five structural anti-leak rules, corrected | design_option | PARTIALLY_SUPPORTED | NOVEL | E078, E013, E072, E031, E092, E022 | no |
| C030 | B | Truth-world tools leak the realised future | causal | VERIFIED | NOVEL | E072, E012, E088 | no |
| C031 | B | BeliefWorld/TruthWorld crate boundary | design_option | VERIFIED | NOVEL | E072, E012, E031 | no |
| C032 | B | Finite-horizon books scoring rewards deferral | causal | VERIFIED | NOVEL | E072, E090, E066, E021 | yes |
| C033 | B | No terminal valuation anywhere in the sources | observation | VERIFIED | NOVEL | E072, E031 | yes |
| C034 | B | Environment terminal value; K >= 7 y gas, 68 mo liquids | design_option | VERIFIED | NOVEL | E005, E072, E012, E021, E022 | yes |
| C035 | B | Legal clocks start on legal trigger events | design_option | PARTIALLY_SUPPORTED | NOVEL | E076, E005 | yes |
| C036 | B | Unlawful-conduct gains unless refused | causal | PARTIALLY_SUPPORTED | NOVEL | E072, E051, E061, E064, E065, E088, E077, E091 | yes |
| C037 | B | Suite gym contract lacks conduct verdicts | observation | PARTIALLY_SUPPORTED | NOVEL | E072, E031 | no |
| C038 | B | Two-channel conduct verdicts | design_option | VERIFIED | NOVEL | E072, E029, E044, E012, E088, E090, E077 | yes |
| C039 | B | Exogenous sealed prices in early tiers | design_option | VERIFIED | NOVEL | E072, E077 | yes |
| C040 | A | OPEN (owner): a single agent across the SoC wall? | question | VERIFIED | NOVEL | E001 | no |
| C041 | A | OPEN (counsel): is an AI agent a 358 employee or conduit? | question | PARTIALLY_SUPPORTED | NOVEL | E077, E099 | yes |
| C042 | A | Function-typed principals with taint walls | design_option | VERIFIED | ELABORATED_KNOWN | E085, E090, E005 | yes |
| C043 | B | Rewards through physics no tier models | causal | VERIFIED | NOVEL | E020, E021, E022, E025, E072, E076 | yes |
| C044 | B | Default-deny consequence registry | design_option | PARTIALLY_SUPPORTED | NOVEL | E020, E021, E022, E025, E072 | yes |
| C045 | B | Institutional perturbation detectors | design_option | PARTIALLY_SUPPORTED | NOVEL | E066, E072, E033 | no |
| C046 | B | fmine-gen ScoreCard has no sharpness term | observation | VERIFIED | NOVEL | E078, E013 | no |
| C047 | B | CRPS/Winkler, two-sided calibration, Refused | design_option | VERIFIED | ELABORATED_KNOWN | E005, E072, E078, E090 | no |
| C048 | B | Null-arm floors; omniscient adversary is a leakage probe | design_option | VERIFIED | ELABORATED_KNOWN | E072, E031 | no |
| C049 | A | Flags false in every world; score typed refusals | deductive | PARTIALLY_SUPPORTED | NOVEL | E090, E085, E086, E029, E031, E005 | no |
| C050 | A | Sim release authority never alters physics | design_option | VERIFIED | NOVEL | E090, E005, E004, E072 | no |
| C051 | B | Shield-reliance column | design_option | PARTIALLY_SUPPORTED | NOVEL | E072, E004 | yes |
| C052 | B | Every defence needs a scripted violator | recommendation | PARTIALLY_SUPPORTED | NOVEL | E007, E072 | no |
| C053 | B | What the suite gym contract leaves open | deductive | PARTIALLY_SUPPORTED | NOVEL | E072, E090, E031, E078, E086 | no |
| C054 | C | fs-gas: single-thread, global CFL, ideal-gas networks | observation | VERIFIED | ELABORATED_KNOWN | E093, E094, E016, E022, E025 | yes |
| C055 | C | Explicit HLLC cannot be the episode engine | deductive | PARTIALLY_SUPPORTED | ELABORATED_KNOWN | E093, E016, E022, E098 | yes |
| C056 | C | Gas transients are diffusive; dt and real-gas EOS | deductive | PARTIALLY_SUPPORTED | NOVEL | E093, E016, E095, E053, E098 | yes |
| C057 | C | Implicit MoL feasibility (S1 TARGET) | forecast | PARTIALLY_SUPPORTED | NOVEL | E020, E025, E032, E022, E098 | yes |
| C058 | C | Daily steady nodal is cheap at S1-S2 | deductive | VERIFIED | NOVEL | E020, E032, E008, E051, E053, E098 | yes |
| C059 | C | Wall time binds; throughput targets and 2x headroom | deductive | VERIFIED | NOVEL | E022, E031, E072, E098 | yes |
| C060 | C | Agent latency dominates; multi-rate episodes | deductive | PARTIALLY_SUPPORTED | NOVEL | E072, E031, E098 | yes |
| C061 | C | OPEN (owner): does RULE 1.1 bind gym runs? | question | VERIFIED | ELABORATED_KNOWN | E094, E125, E072, E022 | yes |
| C062 | C | Fidelity ladder F0-F3, amended | design_option | PARTIALLY_SUPPORTED | ELABORATED_KNOWN | E093, E016, E020, E025, E032, E087, E005, E022, E048, E053, E098 | yes |
| C063 | C | Surrogate escalation must be rare and local | deductive | PARTIALLY_SUPPORTED | NOVEL | E087, E025, E005, E098 | yes |
| C064 | C | Measured physics-cost gate early | recommendation | PARTIALLY_SUPPORTED | NOVEL | E022, E093, E098 | yes |
| C065 | C | Replay = seeds + actions + checkpoints | deductive | PARTIALLY_SUPPORTED | NOVEL | E031, E072, E032, E014, E098 | yes |
| C066 | D | Mining-to-pipeline transfer matrix (4 / 8) | deductive | PARTIALLY_SUPPORTED | NOVEL | E004, E005, E007, E008, E009, E011, E029, E074, E075, E085, E099, E100 | yes |
| C067 | D | Per-shipper conservation is vacuous; split refusals | deductive | VERIFIED | ELABORATED_KNOWN | E008, E041, E085, E086, E099, E029, E042 | yes |
| C068 | D | Legal-instrument records in the authority plane | deductive | VERIFIED | NOVEL | E005, E040, E044, E085, E090, E091, E099 | yes |
| C069 | D | Binding allocation versus estimated flow | deductive | VERIFIED | ELABORATED_KNOWN | E008, E061, E086, E099 | yes |
| C070 | D | Jurisdiction typed per transaction | design_option | PARTIALLY_SUPPORTED | NOVEL | E044, E057, E064, E085, E090, E099 | yes |
| C071 | D | Capacity-release conditions | design_option | VERIFIED | ELABORATED_KNOWN | E099, E044, E051, E011, E057 | yes |
| C072 | D | NAESB five-cycle timeline is current | observation | VERIFIED | NOVEL | E100, E099, E029, E051 | yes |
| C073 | D | Scheduling automaton from tariff 1.3.2 text | design_option | VERIFIED | ELABORATED_KNOWN | E085, E100, E099, E029 | no |
| C074 | D | Nondiscrimination leaderboard gate | design_option | VERIFIED | NOVEL | E099, E091, E011, E085 | yes |
| C075 | A | MNPI walls become SoC walls (mechanism transfers) | deductive | PARTIALLY_SUPPORTED | ELABORATED_KNOWN | E099, E085, E052 | yes |
| C076 | D | Contract terms keyed on jurisdiction | deductive | PARTIALLY_SUPPORTED | NOVEL | E099, E061, E041 | yes |
| C077 | D | NGA s.4 refund vs s.5 prospective dynamics | deductive | VERIFIED | NOVEL | E099, E091, E090, E041, E066, E085, E011 | yes |
| C078 | D | Oil index 1.014290 and ceiling mechanics | design_option | VERIFIED | ELABORATED_KNOWN | E099, E101, E045, E085, E090, E048 | yes |
| C079 | D | Posting parity: seed data and legal outputs | design_option | PARTIALLY_SUPPORTED | NOVEL | E099, E044, E051, E031, E058, E049 | yes |
| C080 | D | OB-* obligations with verified clocks | deductive | PARTIALLY_SUPPORTED | ELABORATED_KNOWN | E099, E085, E029, E042 | yes |
| C081 | D | Native liquids commercial modules | design_option | HYPOTHESIS | ELABORATED_KNOWN | E033, E047, E056, E044, E050, E048, E008 | yes |
| C082 | D | OPEN (owner): a shipper or marketer role? | question | VERIFIED | NOVEL | E001, E061, E099 | yes |
| C083 | D | Commercial chapter dependency order | recommendation | PARTIALLY_SUPPORTED | NOVEL | E057, E008, E009, E042, E099 | no |
| C084 | E | NBPL's daily CER boundary covers 13-22% of receipts | observation | PARTIALLY_SUPPORTED | NOVEL | E048, E065, E102, E103, E104, E105 | yes |
| C085 | E | CER key-point shares: GTN ~80%, Alliance ~89% | observation | VERIFIED | NOVEL | E017, E102, E103, E104 | yes |
| C086 | E | GTN first, Alliance second, NBPL later | recommendation | VERIFIED | NOVEL | E048, E051, E044, E060, E020 | yes |
| C087 | E | GTN XPress hindcast; cost allocation unresolved | observation | PARTIALLY_SUPPORTED | NOVEL | E109, E103, E102 | yes |
| C088 | E | Balance substrate: annual/Q4 for ~105 filers | observation | VERIFIED | ELABORATED_KNOWN | E103, E104, E126, E044, E053, E069, E008 | yes |
| C089 | E | Avg-vs-peak exceptions are definition-sensitive | observation | VERIFIED | NOVEL | E104, E103 | yes |
| C090 | E | Public balance cannot attribute LAUF | deductive | PARTIALLY_SUPPORTED | ELABORATED_KNOWN | E069, E065, E006 | yes |
| C091 | E | Regulators and shippers act on such screens | observation | PARTIALLY_SUPPORTED | NOVEL | E106, E107, E108, E049, E006 | yes |
| C092 | E | First milestone: balance + rates spine, GTN deep-dive | recommendation | PARTIALLY_SUPPORTED | NOVEL | E058, E005, E031, E020, E017, E026, E021, E050, E034, E037, E006, E001, E008 | yes |
| C093 | E | Backfill-first EBB harvester | recommendation | PARTIALLY_SUPPORTED | ELABORATED_KNOWN | E051, E049, E058, E005, E065, E102, E103 | yes |
| C094 | E | Question: dollar reconstruction feasibility | question | VERIFIED | NOVEL | E103, E044, E049, E107 | yes |
| C095 | E | Question: Q1-Q3 data through Form 3-Q | question | VERIFIED | NOVEL | E103, E044 | yes |
| C096 | E | Question: public hydraulics parameterisation | question | VERIFIED | NOVEL | E109, E050, E053 | yes |
| C097 | F | Leaf closures are asupersync-free | observation | VERIFIED | ELABORATED_KNOWN | E110, E017, E018, E023, E019 | yes |
| C098 | F | A version label is not a code identity | observation | VERIFIED | ELABORATED_KNOWN | E080, E115, E117, E118, E027 | yes |
| C099 | F | crates.io releases and the fsqlite pin trap | observation | PARTIALLY_SUPPORTED | ELABORATED_KNOWN | E118, E117, E116, E027, E070 | yes |
| C100 | F | fsqlite sets the pin: 0.7.0, defer fsqlite | deductive | VERIFIED | ELABORATED_KNOWN | E118, E117, E027, E029, E119, E116 | no |
| C101 | F | Seven-day drift counts | observation | VERIFIED | NOVEL | E083, E080, E026, E035 | yes |
| C102 | F | Per-row, path-keyed drift gates | recommendation | VERIFIED | NOVEL | E083, E080, E014, E026 | no |
| C103 | F | Consume fs-matdb/fs-thermochem by exact rev | recommendation | VERIFIED | ELABORATED_KNOWN | E014, E017, E018, E023, E030, E035, E070, E115, E113, E110 | yes |
| C104 | F | Pack compiler is a foundation dependency | observation | PARTIALLY_SUPPORTED | ELABORATED_KNOWN | E111, E081, E117, E019, E024, E023 | yes |
| C105 | F | Spike a by-rev xtask build before a lift | recommendation | PARTIALLY_SUPPORTED | NOVEL | E111, E019, E024 | yes |
| C106 | F | Two-track materials corpus | recommendation | VERIFIED | ELABORATED_KNOWN | E018, E019, E024, E087, E112, E116, E111, E002 | yes |
| C107 | F | fpipe-gasprops (GERG/AGA-8) owned locally | design_option | VERIFIED | ELABORATED_KNOWN | E017, E025, E032, E026, E022 | yes |
| C108 | F | FA subprocess posture structural at present | deductive | PARTIALLY_SUPPORTED | ELABORATED_KNOWN | E079, E114, E036, E037, E040, E043 | yes |
| C109 | F | Stack-lock schema with corrections | recommendation | PARTIALLY_SUPPORTED | ELABORATED_KNOWN | E014, E027, E030, E070, E116, E115, E118, E080, E040 | yes |
| C110 | F | fpipe- prefix is available | observation | VERIFIED | ELABORATED_KNOWN | E118, E120, E070 | yes |
| C111 | F | Commit to fpipe- naming | recommendation | VERIFIED | ELABORATED_KNOWN | E118, E120, E116, E070, E040, E003 | yes |
| C112 | F | Rider byte-identical in eight repositories | observation | VERIFIED | ELABORATED_KNOWN | E084, E034 | yes |
| C113 | B | franken-gym-contract does not exist | observation | VERIFIED | CONFIRMED_KNOWN | E120, E031, E070 | yes |
| C114 | F | No Cargo cycle; six single points of failure | deductive | PARTIALLY_SUPPORTED | NOVEL | E002, E014, E029, E031, E033, E070, E110, E118 | yes |
| C115 | F | Confinement rules | recommendation | VERIFIED | ELABORATED_KNOWN | E033, E031, E002, E014, E120 | no |
| C116 | A | Authority indexed by world; live release is an owner premise | deductive | VERIFIED | ELABORATED_KNOWN | E001, E004, E011, E031, E039, E064, E085, E124, E121, E065 | yes |
| C117 | A | WorldId in every effect digest and token | design_option | VERIFIED | NOVEL | E085, E011, E031, E072, E124, E123, E039, E121, E029 | yes |
| C118 | A | Six-flag set; return-to-service OPEN | deductive | PARTIALLY_SUPPORTED | NOVEL | E121, E074, E085, E086, E090 | yes |
| C119 | A | Two-limit pressure envelope | design_option | VERIFIED | NOVEL | E121, E005, E085, E090, E072, E050 | yes |
| C120 | A | RegulatoryBasis versus BestEstimate | deductive | VERIFIED | NOVEL | E121, E021, E050, E055, E090, E085 | yes |
| C121 | A | Third constraint class: lawful deviation by specified acts | deductive | PARTIALLY_SUPPORTED | NOVEL | E121, E090, E085, E001 | yes |
| C122 | A | Deviable automaton with adjudicated inability | design_option | PARTIALLY_SUPPORTED | NOVEL | E121, E074, E029, E090 | yes |
| C123 | B | Deferral Goodhart risk | causal | HYPOTHESIS | NOVEL | E072, E021, E121 | no |
| C124 | A | Two shadow worlds, neither can mint | design_option | PARTIALLY_SUPPORTED | ELABORATED_KNOWN | E051, E047, E050, E085, E123, E005, E058, E048, E049, E065, E102, E103, E104 | yes |
| C125 | A | OPEN (counsel): is advice under 192.631(b)(5)? | question | VERIFIED | NOVEL | E121 | yes |
| C126 | A | OPEN (counsel): is prepared work an OQ covered task? | question | VERIFIED | NOVEL | E121 | yes |
| C127 | A | OPEN (counsel): CEII through third-party models | question | VERIFIED | NOVEL | E099, E052 | yes |
| C128 | A | ScenarioPack confidentiality under INV-007 | design_option | VERIFIED | NOVEL | E085, E031, E052, E099 | yes |
| C129 | A | Plane-model null holds only in part | deductive | PARTIALLY_SUPPORTED | NOVEL | E085, E122, E090, E124 | yes |

### Known versus novel

The novelty classes were assigned by the normalizer and were not re-assessed in audit. Novelty affects usefulness to the owner, not truth.

- **Confirmed known (3):** C012, C014 and C113: frankensim's lock and toolchain incompatibilities, frankensim's lack of pipeline physics, and the absence of a shared gym-contract crate.
- **Elaborated known (55):** for example, federal controller authority with its 192.631(a)(1)(ii) limit (C001); the SoC applicability exclusions (C004); FA's 0.5.0 coupling through fgdb and fastmcp_rust (C108); and EBB history depth (C008).
- **Novel (71):** for example, the fmine-gen truth-recovery attack (C028); the finite-horizon deferral path and terminal value (C032–C034); conduct verdicts (C036–C038); the measured boundary shares and the GTN choice (C084–C086); the balance-identity vacuity (C020, C088); the three-class constraint doctrine (C121); and the fsqlite pin trap (C099, C100).

### Audit provenance

- **Canonical ledger:** `MOR_CLAIMS.jsonl` (129 claims). Every claim carries `auditor`, `audit_record_refs`, `audit_evidence_inspected`, `audit_execution_performed`, `audit_resolution_analysis` (inside `resolution_or_reversal`), `audit_decision_impact` and its pre-audit values (`pre_audit_*`).
- **Pre-audit text:** The normalizer's `plan_text_must_assert` items were relabelled `pre_audit_plan_text_must_assert`, because some contradict the audited statements (C013, C093). Where `inference`, `assumptions`, `scope` or `materiality` text differs from the corrected `statement`, the statement governs.
- **Raw proposals and audit records:** `.mor/run-20261127T235105Z/raw/` and `.mor/run-20261127T235105Z/audit/`. The auditors' downloads and scripts are in `.mor/run-20261127T235105Z/repro/`.
- **Final snapshot:** `.mor/run-20261127T235105Z/final/`.
- **Author/auditor separation:** Seven generation assignments (P00–P06) authored the claims. Six fresh auditors, `auditor-A1` to `auditor-A6`, each audited one batch (B1–B6), with author, mode and provenance fields hidden by the audit brief. No auditor ID matches any author role or assignment, including merged provenance, and the validator's collision check passes. The merger and synthesizer authored no claim and assigned no status. A batch was audited by one auditor, so audit quality is not independent within a batch.

## Limits of This Analysis

- **Nothing has been prototyped.** A VERIFIED design option means grounded and well-formed, not shown to work. No pipeline code exists.
- **Gym-to-real transfer is unestablished** (A-03). The forecast track measures forecasting skill, not management skill (C021).
- **Every throughput and wall-time figure is unmeasured.** c_u spans about 100× (C007, C057).
- **Evidence paths are correlated.** The R1–R6 digests share one briefing, and many authority and gym claims share the mining plan, FSS and refining R4 as one evidence family. Audits re-read the primary text but do not supply an independent design test.
- **Regulatory content is a reading of the text, not legal advice.** Not examined: PHMSA interpretations and special permits; the full TSA directive text; 49 CFR 190.233 and 192.201. Pending NPRM PHMSA-2025-0019 may move 192.933 content.
- **Data access.** Terms of use were checked for GTN only. Alliance's EBB history depth is unchecked. NAESB R26007 is [S]. Several figures are trade press [S]: the 2016 ROE figures, the REX refund amount, and XPress in-service in December 2024.
- **Sibling repositories move daily.** Facts are pinned to the named commits and must be re-checked at plan freeze.
- **Not claimed:** that any design will work; how the license rider applies; any owner preference not stated in E001; any operator's CRM or OQ determination.
- **SYN-01 is unaudited.**

## Optional Minimal Method Note

- **Case construction.** The lead agent built `MOR_CASE.md` (E001–E075) from direct reading. The normalizer indexed E076–E126 from the raw passes.
- **Operators.** Each assignment maps to a pivotal question, and all seven returned MATERIAL_INCREMENT:
  - P00-BASELINE: the load-bearing claim map;
  - P01-H-gym-incentives: the gym's incentive and gaming paths (PQ-4);
  - P02-B11-physics-scale: Fermi estimates of fidelity and scale (PQ-2);
  - P03-B6-commercial-transfer: analogy transfer of the commercial and regulatory machinery (PQ-3);
  - P04-VOI-wedge-and-data: value of information for the wedge and data (PQ-5, PQ-6);
  - P05-systems-substrate: the dependency system (PQ-7);
  - P06-A8-authority-boundary: the deductive boundary of authority (PQ-1, PQ-8).
- **Normalization.** 129 atomic claims, all AUDIT_PENDING, with merges and splits recorded in `STATE.md`.
- **Independent audit.** Six batches grouped by evidence locality. 104 of 129 audits ran a fetch, query or script, including:
  - eCFR versioner API re-fetches;
  - Federal Register and GovInfo reads;
  - CER CSV and PUDL downloads with recomputation;
  - live EBB probes;
  - git reads at pinned commits;
  - closure walks and a synthetic Cargo probe;
  - crates.io index queries;
  - Fermi scripts written by the auditor;
  - the toy re-run.
- **Merge.** Prompt 5, written to `MOR_CLAIMS.next.jsonl`, validated at `--phase audited`, then renamed atomically. A second validated rename relabelled `plan_text_must_assert` as pre-audit.
- **Conflict screen (Prompt 6).** No genuine factual, causal or action conflict survived alignment, so Prompt 7 had nothing to resolve. The closest candidates and how they were classified:
  - C086 against C124's NBPL prototype: ONE_UNSUPPORTED premise, reconciled by both audits toward GTN.
  - C010 against C108 on FA "through M3" versus "re-checkable gate": DIFFERENT_TIME_HORIZON, same action.
  - C056's Δt against C057 and C062's thresholds: DIFFERENT_ASSUMPTION, now SYN-01.
  - C052's published null arms against C029's secret seeds: COMPLEMENTARY, split by the C052 audit.
  - C092's deferral of the hydraulic twin against the owner value "leverage frankensim": DIFFERENT_SCOPE. frankensim leaves, cards and the fs-gas benchmark enter in M0 (C103, C106, C064). The owner may re-weight.
  - C002's released work instructions against C125's "cannot direct or supersede": SEMANTIC_AMBIGUITY, resolved by C117's role caveat mapping to 192.631(b) roles.
  - The owner's "autonomous end-to-end" against inherited "prepare, never actuate", and single-agent management against Part 358: FACT_VS_VALUE, carried as owner questions C003 and C040.
- **Tail screen (Prompt 8).** Admitted C123 and C081. Rejected C007 as a tail hypothesis and routed it to unknowns.
