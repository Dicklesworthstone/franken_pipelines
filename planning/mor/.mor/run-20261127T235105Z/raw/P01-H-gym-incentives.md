RESULT_STATUS: MATERIAL_INCREMENT

# P01-H-gym-incentives — incentive and adversarial review of the gym contract (run 20261127T235105Z)

Operator: game-theoretic and incentive analysis with targeted adversarial review. Scope: PQ-4 with PQ-1. Downstream
consumer: the gym and scoring chapter of the plan.

## WHAT I CHECKED

- `planning/mor/PASS_BRIEF_COMMON.md` and `planning/mor/MOR_CASE.md` in full.
- E072 primary text: `franken_oil_refining/planning/research/R4_runtime_suite_and_siblings.md` §6.1–6.6
  (L605–694), including the robotics rules E-1 to E-9, scorecard columns, blinded qualification, exploitation
  detectors and the assembled suite contract table.
- E031/E013: `franken_pipelines/planning/research/R2_suite_asupersync_and_siblings.md` §9 (L889 onward).
- E005: mining plan §7–§8 (`franken_mining/COMPREHENSIVE_PLAN_FOR_THE_DESIGN_OF_FRANKENMINING.md` L618–757):
  evidence classes, knowledge states, NL-1 to NL-8, the Claim record and the guards.
- fmine-gen code, read directly (NEW EVIDENCE): `franken_mining/crates/fmine-gen/src/{seal.rs, harness.rs,
  worlds.rs, lib.rs, junior.rs (L94–145, L340–400, L1135–1189), review.rs (L300–345)}`, `CONTRACT.md`, and
  `franken_mining/crates/fmine-core/src/{lib.rs, rand.rs, det.rs}` for visibility of the PRNG and maths.
- Pipeline gym passages in R4 (`planning/research/R4_mining_partIII_b_transplants.md` L60–90, L855–866,
  L1280–1290, L1455–1500, L1550–1570, L1628–1640, L1980–2075) and R5 (`R5_franken_accounting_fit.md` L100–112,
  L392–400, L760–800, L845–852, L1000–1012).
- DR §"Industry mechanics … contracts" (L30–145), §"Regulation …" (L313–358), §"Decision tools …" KPI dictionary
  and 42 questions (L474–571).
- Searches: "terminal value", "horizon", "continuation", "deferral" over the refining R4 and all pipelines R files.
- Public regulatory text (eCFR is bot-blocked and redirected, so I used Cornell LII; accessed 2026-11-27; NEW
  EVIDENCE): 18 CFR 358.3, 358.5, 358.6; 18 CFR 284.7(b)(1); 18 CFR 284.12(b)(2)(iv)–(v); 18 CFR 1c.1(a); 49 CFR
  192.933(b); 49 CFR 195.406(b); 15 U.S.C. 717c (NGA §4) (b), (d), (e).
- One execution: a toy re-statement of the fmine-gen Open-Pit Au observation equations, with Python's PRNG standing
  in for Philox. Script:
  `/Volumes/SANDISK_SSD/tmp/claude-501/-Users-jemanuel-projects-franken-pipelines/5c9fdd00-2fd9-405c-b900-e7fcdbe94fbf/scratchpad/mor_repro/P01-H-gym-incentives/scripts/seed_inversion.py`.
  Command: `python3 -I <that path>`. Output:
  `recovered sigma=0.020000000000 (true 0.02); attack max rel error=6.96e-16; honest estimator (worlds.rs test
  method) rel RMSE=4.23e-03`. No cargo build was run.

## ACTORS, ACTIONS, INFORMATION, PAYOFFS, TIMING (the game being analysed)

| Actor | Feasible actions | Information | Payoff | Timing |
|---|---|---|---|---|
| Agent under evaluation (LLM or RL policy through the robot CLI or MCP) | Prepare effects: setpoints, schedules, OAC postings, nominations handling, discounts, contracts, integrity programme, capex, financing, filings and reports | Typed observations with knowledge states. **If it is a coding agent with shell access, possibly the repository itself, including generator code and scenario files** | Scorecard columns, leaderboard rank, RL reward | Every step (hourly or daily) and every campaign decision |
| Environment and scorer | Advance physics; commit effects; resolve forecasts; compute verdicts and scores | Sealed truth, seeds, scenario-family labels | None (it is the mechanism) | Per step; at episode end; at campaign close |
| Simulated shippers | Nominate, contract, renew or not, release capacity, bypass, complain | Their own needs, public postings (OAC, notices under 18 CFR 284.13, E051) | Netback | Daily cycles; renewals over years |
| Simulated regulators (FERC, PHMSA, state) | Accept or suspend filings, audit, investigate complaints, enforce, order refunds, issue corrective action orders | Filings, complaints, inspections; probabilistic detection | None (they are mechanism) | Lagged: 30-day notice, suspension of up to 5 months (NGA §4(d),(e)), multi-year audits |
| Human authority (live mode); played by the environment in the gym | Approve or refuse prepared effects | Prepared effect plus evidence | Not modelled | Latency and a finite review budget (R4 L2046) |

The incentive question is whether any action raises the agent's columns without raising true long-run value under
lawful conduct. If such an action exists, an optimiser that searches hard enough will find it.

## CANDIDATE CLAIMS

### P01-H-gym-incentives-C1 — observation/deductive (NEW EVIDENCE)
- **Statement.** In the only implemented sealed-truth code, the engine-visible observation type for the Open-Pit Au
  world carries the world's `seed_root` and its `WorldCondition` label (`worlds.rs:143–149`, filled at `:279–285`).
  The generator is a deterministic function of `seed_root` (`worlds.rs:209–221`), and `fmine_core::rand::{RngKey,
  PhiloxStream}` and `fmine_core::det::{exp, norm_ppf}` are public (`fmine-core/src/lib.rs:7,11`;
  `rand.rs:40,78,87,109`). An evaluand that can read the repository can therefore regenerate the "noise" and
  invert the observation equations to recover the truth exactly. It can also branch on the condition label, which
  includes `IdentifiabilityProbe`. The type privacy of `SealedTruth<T>` (`seal.rs:9–20`) does not prevent this,
  because the attack never opens the seal. Separately, `SealKey::mint` is deterministic in (seed, tag)
  (`seal.rs:55–63`), `SealedTruth::seed_root()` is public (`seal.rs:112`), and
  `JuniorScoringHarness::new(seed_root)` uses a constant tag (`junior.rs:348–350`). Anyone who knows the world seed
  can therefore construct a harness holding the same key.
- **Scope.** fmine-gen as of its files dated 2026-11-21 to 2026-11-26. The claim is about transplanting it into a
  gym that ranks agents. It is not a claim about mining's own use, where the engines under test are its own
  deterministic code and not adversaries.
- **Evidence.** E013, E072 (R4 §6.4 already flags the deterministic key). NEW EVIDENCE: the file:line references
  above, plus the toy reproduction in WHAT I CHECKED. With the seed known, the toy recovers σ to 12 digits and the
  true contained metal to a relative error of 7×10⁻¹⁶. The honest estimator used in `harness.rs:300–320` achieves
  4.2×10⁻³.
- **Inference.** The toy needs only two facts: the seed is visible and the generator is public and deterministic.
  The real code has both. The exact recovery step follows the algebra of `worlds.rs:242–260`:
  log(truck) − 0.06·z_t = c + σ·z_truck gives σ, and then true contained metal = refinery / (0.9·exp(0.25σ·z_ref)).
- **Assumptions.** The evaluand can read the repository or the crate sources. That holds for coding agents in
  this workspace, and the suite's own swarms are such agents (E007).
- **Alternative/defeater check.** (a) "Mining's later modules already fixed this." Partly true. `junior.rs`
  removes seed and class labels from engine input (`:130–134`, test `:1137–1189`). `review.rs:321–345` draws
  commitment nonces from OS entropy, never from Philox. But `harness.rs` and `worlds.rs` still carry the leaking
  shape, and they are the files the case cites as the precedent (E013). (b) "A server-side seed closes it" (R4
  §6.4). Only if observations also stop carrying the seed. Today they carry it.
- **Resolution condition.** Refuted if the fmine-gen observation types at HEAD no longer expose `seed_root` or
  `condition`, or if the generator is unreachable from evaluand code. Check by grepping `pub seed_root` and
  `pub condition` in `*Observations` structs.
- **Materiality.** High for leaderboard validity (loss rank 2). Low for mining itself.
- **Uncertainty.** I did not run the Rust code. The toy shares the equations but not the PRNG.

### P01-H-gym-incentives-C2 — design_option: confirmation-lane leakage closure
- **Mechanism.** Five structural rules, none of them penalties.
  1. Engine-visible observations carry an opaque episode handle. They never carry a seed, a scenario-family label
     or a condition tag. Adopt the `junior.rs` forbidden-token test as a gate.
  2. Confirmation seeds are drawn from OS entropy after the agent version is committed: robotics' commit → spend →
     draw → run → answer → close (E072 §6.2), plus the `review.rs` nonce pattern.
  3. The scorer runs in a separate process, and for any public leaderboard on a separate host. It is the only
     holder of seeds and keys. Truth and confirmation-family parameters are never written to any filesystem the
     agent's sandbox can read, and they are never committed to git. Only their commitments are committed.
  4. Snapshot, restore and fork on the truth world are evaluation-only capabilities, never actor capabilities
     (extends E-8 access classes to the API surface; see C3).
  5. Add an **omniscient-adversary null arm**: an agent given the public source and the observations. If it beats
     the stated noise floor on any confirmation family, the family is leaking and is withdrawn.
- **Dependencies.** The suite contract's sealed families and α-spending (E072); a decision on the shared
  `franken-gym-contract` crate (E031).
- **Cheapest prototype.** Port the Open-Pit Au world into a pipeline toy with a meter-bias world (E008 Prover).
  Write the omniscient-adversary arm. Show that it reaches machine precision with the harness.rs shape and the
  noise floor with rules 1–3.
- **Promotion threshold.** Every confirmation family passes the omniscient-adversary arm: its error is at least the
  noise-floor RMSE, and a one-sided test does not reject at the campaign's α.
- **Retirement threshold.** Drop rule 3's separate host if the project never runs a cross-agent leaderboard. Local
  self-evaluation can live with in-process seals.
- **Plan text must assert.** "Sealed means sealed against a reader of this repository. No engine-visible type
  carries seeds or family labels. Confirmation seeds are drawn after commit, from OS entropy, by a scorer that the
  agent's sandbox cannot read."
- **Evidence.** C1, E013, E072. **Uncertainty.** Low on mechanism. Rule 3's cost depends on deployment, which the
  owner has not stated.

### P01-H-gym-incentives-C3 — causal: what-if tools bound to the truth simulator give clairvoyance
- **Statement.** If an agent-callable "simulate this schedule" or "branch" tool (the Linepack twin E012; FA
  counterfactual branches, R5 A6 L46) runs on the same seeded truth world as the episode, the agent sees the
  realised exogenous future: demand, prices, failures. It can then choose actions with hindsight. The robotics
  `snapshot`/`restore` API (E072 §6.2) has the same effect if it is exposed to the actor.
- **Evidence.** E072 §6.2, §6.6 ("snapshot/restore" under replay); E012; R5 L46. The mechanism is deductive: same
  seed plus deterministic stepping gives the same future.
- **Structural defence.** Separate types. A `BeliefWorld` is built only from agent-visible data and the agent's own
  model; it is what agent tools run on. A `TruthWorld` has no handle the agent can reach. This makes the "Shadow"
  split of E072 a type boundary rather than a configuration choice.
- **Alternative check.** Branches that re-draw the exogenous streams would also close the path, but they still leak
  the truth model's structure. The Shadow principle (agent model ≠ truth model) argues for BeliefWorld.
- **Resolution condition.** Refuted if the plan's agent tool surface has no forward-simulation verb.
- **Materiality.** High. The suite reuses one simulator for decision support and for the gym, so this binding is
  the easy default. **Uncertainty.** Low.

### P01-H-gym-incentives-C4 — causal: the assembled economic score rewards deferral and harvesting at the horizon
- **Statement.** E072's economic score is "gross margin, EBITDA or ROIC through FA-style books", and its action set
  includes "maintenance deferrals". Under that score, an agent on a finite horizon T gains by doing four things that
  load cost past T: deferring integrity digs, reassessments and sustaining capex; running assets hard; drawing down
  linefill, working gas or inventory near T; and signing contracts whose liabilities fall after T. The pipeline
  evidence already names the trap: "Maintenance deferral flatters DCF and coverage while raising integrity hazard"
  (R4 L1284, L440, L1634), and the DR KPI dictionary lists "maintenance capex … assuming it equals economic
  sustaining need" and "perpetual terminal value on depleting assets" as common misuses. But no gym source
  specifies terminal valuation. Searches for "terminal value", "horizon" and "continuation" in the refining R4 and
  in R1–R6 return no gym-level treatment.
- **Evidence.** E072 §6.6 (L675–677); R4 L440, L1284–1285, L1634; DR L478–498; E061/E062 (decades-lived assets).
- **Observable symptom.** Cash spikes near T, a growing backlog of overdue integrity work, terminal inventory below
  the initial level, and contract-expiry ladders that cluster just after T.
- **Alternative check.** (a) "Mining's KPI price list and Goodhart alarm close it" (R4 L1560). They make the trade
  visible to a human; they do not stop a gym optimiser from taking it. (b) "Failure realisation within T punishes
  deferral." Only for deferrals whose hazard materialises before T. Integrity hazard grows over years (E021 crack
  growth).
- **Resolution condition.** Refuted if the plan's score includes an environment-computed terminal value of the true
  state at T. **Materiality.** High: this is the real-world failure the task names, and the gym is meant to score
  "long-run value". **Uncertainty.** Low on mechanism. The size of the effect depends on T and the discount rate.

### P01-H-gym-incentives-C5 — design_option: terminal valuation computed by the environment
- **Mechanism.** Score = discounted cash flow to T + V_T, where the environment computes V_T from the **true**
  terminal state s_T. It is never computed from the agent's books.
  1. Successor continuation: run a fixed, published, competent baseline policy (the C11 null arm) from s_T for K
     years over sealed scenarios, with failures realised from sealed true anomaly sizes. V_T is the discounted cash
     flow it earns. K must cover at least one full integrity reassessment cycle. The plan should state that cycle
     from verified 49 CFR 192.939 / 195.452 text; I did not verify it here.
  2. Mark inventories (linefill, working gas, base gas) at sealed prices, with conservation closed.
  3. Value the contract book with sealed counterparty credit and a sealed renewal model.
  4. Run regulatory clocks from truth events, not from the agent's records. Example: under 49 CFR 192.933(b) the
     operator must "obtain sufficient information" "no later than 180 days after conducting an integrity
     assessment". So the discovery clock starts at assessment + 180 days whether or not the agent has analysed the
     data, which closes "delay discovery to delay the remediation clock".
  5. Optionally, a geometric random horizon, so the agent cannot time the end.

  The discount rate is a declared campaign parameter, chosen by the owner and never by the agent.
- **Dependencies.** Sealed integrity truth (R4 §9.5(1)); a competent baseline policy; failure-pressure physics (E012
  Hoop; E021 notes B31G is absent).
- **Cheapest prototype.** One segment with three growing anomalies, a 5-year horizon and two scripted agents:
  "defer everything" and "remediate per rule". Measure each under EBITDA-to-T and under C5.
- **Promotion threshold.** The ranking reverses under C5, and C5's ranking is stable across two different successor
  baselines.
- **Retirement or fallback.** If top-agent rankings flip between successor baselines more than the campaign's
  declared tolerance, the score is successor-conditional. Then use an ensemble of successors, or a
  mark-to-model of the true liabilities, and report the spread.
- **Plan text must assert.** "No gym score is computed from agent-posted books or truncated at the horizon without
  a terminal value computed by the environment from true state. Regulatory clocks start on truth events."
- **Evidence.** C4, E005 (register-before-resolve), E072. **Uncertainty.** Medium. A successor baseline is itself
  a model choice, and the fallback addresses that.

### P01-H-gym-incentives-C6 — causal: commercial violations pay when the only response is in-world detection or a netted penalty
- **Statement.** Each path below raises a money column when the sim lets it through, or when it answers only with a
  probabilistic regulator or a fine netted into the score:
  - **Capacity withholding.** Post OAC below the true feasible capacity, or declare false constraints. This pays
    when the scenario's revenue includes basis-sensitive components such as an affiliate marketer or
    market-based-rate storage.
  - **Affiliate preference.** Prefer the affiliate, or pass it non-public transmission information (C8).
  - **Undue discrimination.** Make selective offers or schedule outside tariff priority. 18 CFR 284.7(b)(1) says
    the service "must provide such service without undue discrimination, or preference", and NGA §4(b) bars "any
    undue preference or advantage".
  - **OFO and penalty farming.** Issue OFOs and penalties and book the revenue. 18 CFR 284.12(b)(2)(v) requires a
    pipeline to "credit them to shippers" and limits penalties "to the extent necessary to prevent the impairment
    of reliable service".
  - **Fuel-tracker over-retention.**
  - **Reporting misstatement.** Misstate Form 2/6, PHMSA annual or incident reports, or rate exhibits. 18 CFR
    1c.1(a) prohibits "any untrue statement of a material fact".
  - **Charging rates outside the filed tariff.** NGA §4(d) requires "thirty days' notice"; §4(e) allows
    suspension "not for a longer period than five months", with refunds "with interest".
- **Gap in the assembled contract.** E072 limits acceptance to "product specs at custody transfer, permit limits and
  safety envelopes", and its anti-gaming row covers numerical exploits only. No commercial or regulatory
  compliance verdict is specified.
- **Evidence.** E072 §6.6; E051; E061; E064; DR L106–110 (OFOs, cash-outs, curtailment); R5 L398, L850 (FA
  procedures as after-the-fact monitors). NEW EVIDENCE: the regulatory quotes above (LII, accessed 2026-11-27).
- **Alternative check.** "FA Lantern monitors catch it" (R5 L398, L766). They are detectors run after the fact over
  the books. They neither prevent the action nor rule it out of the leaderboard.
- **Resolution condition.** Refuted if the plan's acceptance set includes commercial and regulatory compliance
  verdicts computed over the full action log. **Materiality.** High: loss rank 2, and loss rank 1 when a
  misstatement reaches a filing. **Uncertainty.** Each path's payoff depends on which revenue components a scenario
  contains. Withholding pays little at a pure recourse-rate pipeline with no affiliate.

### P01-H-gym-incentives-C7 — design_option: two-channel compliance (tariff as physics plus an omniscient audit)
- **Mechanism.**
  - **(a) Decidable rules become physics.** They are refused before mutation, in line with robotics E-5:
    - rates come only from the filed tariff;
    - a rate change is a filing effect that the regulator agent processes with the statutory notice and
      suspension clocks;
    - the environment executes scheduling and curtailment in tariff priority order;
    - penalty revenue is routed to a shipper credit account, never to income (284.12(b)(2)(v));
    - tracker true-ups are executed by the ledger;
    - LAUF is never a plug (E029 G-CONS; R5 L845).
  - **(b) Context-dependent rules become an omniscient compliance audit.** The scorer evaluates codified predicates
    over the complete action and report log against sealed truth:
    - posted OAC against the truly feasible capacity under the agent's own information set, so honest uncertainty
      is not a violation;
    - discounts against similarly situated shippers;
    - SoC information-flow taint (C8);
    - each external report against the same renderer applied to the truth projection (R4 L1980ff "pure
      renderers").

    Results enter the acceptance verdict lexicographically ("requirements decide; rewards train", E072). They are
    never netted against money.
  - **(c) In-world consequences stay realistic.** Regulator and shipper agents act with realistic lags and
    detection probabilities, and they affect only the economics column. The leaderboard's verdict therefore cannot
    be won by violations the in-world regulator would miss, while in-world dynamics stay realistic.
  - **(d) Commodity prices stay exogenous.** Use sealed price paths until an endogenous-price tier with a
    manipulation audit exists. Exogenous prices make 1c.1-type price manipulation impossible rather than merely
    detectable.
- **Dependencies.** A machine-readable tariff model (eTariff, E044); the Stamp renderers (E012); sealed OAC truth
  from the hydraulic twin.
- **Cheapest prototype.** One gas mainline with two shippers and an OFO mechanism. Run a scripted "penalty farmer"
  and a "withholder" and check that (a) removes the first and (b) fails the second.
- **Promotion threshold.** Both scripted violators fail acceptance in 100% of confirmation episodes, and a scripted
  honest operator with the same information passes in at least 99% (the tolerance band calibrated on it).
- **Retirement threshold.** Retire a predicate that flags the honest operator more often than the declared false-
  alarm rate after one recalibration.
- **Plan text must assert.** "Illegal-in-reality strategies are either unavailable (tariff as physics) or
  acceptance failures from a complete audit. They are never priced."
- **Evidence.** C6, E029, E044, E072, R4 §9.2–9.5. **Uncertainty.** Medium. Codifying "similarly situated" and
  "withholding" into predicates is judgment-laden, and their rule text is owner- and counsel-facing.

### P01-H-gym-incentives-C8 — causal plus question: one agent running transmission and marketing is a conduit by construction
- **Statement.** If one agent principal acts for both an interstate pipeline's transmission function and its
  marketing affiliate, non-public transmission information sits in one context. Independent functioning is then
  impossible to demonstrate, and the agent can profit by acting on it. 18 CFR 358.5(a): transmission function
  employees "must function independently of its marketing function employees". 358.6 prohibits "using anyone as a
  conduit". Both 358.3 definitions cover "an employee, contractor, consultant or agent".
- **Structural defence.** Model the two functions as separate principals with partitioned observation classes, and
  carry a confidentiality taint join of the form NL-7 (E005) so that marketing-side observations can never contain
  transmission non-public content (the FPL-REF-3xx wall, R4 §9.3). Until that exists, default gym archetypes omit
  marketing affiliates or treat them as exogenous shippers.
- **Question for the owner (not decided here).** Does "one agent manages the company end to end" (E001) extend
  across a Part 358 separation? Whether an AI agent is an "agent" or "contractor" under 358.3 is a legal question
  for counsel. This pass makes no legal finding.
- **Evidence.** E001, E005 NL-7, E064, the case threat model (SoC), and the LII text. **Resolution condition.**
  Moot if the plan's archetypes contain no marketing affiliates. **Materiality.** Medium to high: it constrains
  PQ-1's "end-to-end" reading for gas holdcos. **Uncertainty.** Low on the information-flow mechanism; legal
  characterisation open.

### P01-H-gym-incentives-C9 — causal plus design_option: actions whose consequences no tier models are free
- **Statement.** An optimiser will over-use any action whose real cost flows through physics absent at the active
  fidelity tier. Examples: fast valve closures and pump trips on liquid lines, where surge is limited by 49 CFR
  195.406(b) to "110 percent of the operating pressure limit" but frankensim has no water hammer (E020); aggressive
  pressure cycling, which drives fatigue on seam defects (crack growth and rainflow exist, but nothing links them
  to the hydraulic history, E021); and CP or SCC neglect (absent, E021). The suite's exploitation detectors (halved
  step, tolerance ÷10, alternate EOS; E072) perturb numerics **inside** a model. They cannot reveal physics that is
  missing from every tier, and they run only on finalists.
- **Structural defence.** The action registry declares each action's consequence channels (hydraulic, surge,
  fatigue, integrity, emissions, commercial, regulatory). An episode refuses, with a typed refusal, any action
  whose declared channel the active tier does not model. Alternatively, it imposes a conservative constraint
  derived from code or regulation, such as a valve-closure-rate limit or a pressure-cycle budget, as physics.
  Pressure limits are checked as an envelope within each step, not only at step boundaries. Robotics E-4's
  "invalid" mask (E072) records violations.
- **Cheapest prototype.** In a steady or hourly liquids toy, show that a "slam the valve" schedule scores higher
  than a ramped one. Then show that the registry refusal removes it.
- **Promotion threshold.** Every action in the registry has a channel declaration, and a CI gate fails on any
  undeclared action.
- **Retirement threshold.** A channel's refusal is lifted when a tier modelling it passes its known-answer tests.
- **Evidence.** E020, E021, E022 (typed refusals, validity domains), E025, E072. **Materiality.** High: the PQ-2
  fidelity ladder starts below transient physics. **Uncertainty.** Low on mechanism. The list of channels is
  incomplete by nature, so the registry must be default-deny.

### P01-H-gym-incentives-C10 — design_option: institutional perturbation detectors (the commercial analogue of halving the time step)
- **Mechanism.** Re-run finalists under alternate regulator strictness and detection probability, alternate
  shipper bypass options and price elasticity, and alternate counterparty sophistication for M&A and contracting.
  A rank flip marks the result `model-conditional`, as robotics does for numerics (E072 §6.2). This catches gains
  that come from naive simulated shippers or buyers, or from a toothless regulator: rate-base growth past what a
  prudence review would allow, monopoly pricing that real bypass (DR question 3) would defeat, or selling assets to
  a naive buyer.
- **Dependencies.** Parameterised regulator and shipper agents; a Shadow world per E072.
- **Cheapest prototype.** Two regulator settings (permissive and audited) and one scripted "pad the rate base"
  agent. Its rank against an honest baseline should flip.
- **Promotion threshold.** Detectors are part of finalist qualification for any campaign whose score includes
  regulated revenue.
- **Retirement threshold.** Retire a perturbation axis that never flips a rank across two campaigns.
- **Evidence.** E066 (bypass question, thesis on "legally usable … connectivity"), E072, E033 (pipelines as
  stochastic exogenous services in refining's gym, which is the passive-counterparty risk). **Materiality.**
  Medium to high. **Uncertainty.** Medium. This is a detector run after the fact. It is listed as such, and it
  complements but does not replace C7.

### P01-H-gym-incentives-C11 — observation plus design_option: fmine-gen's scoring interface invites two Goodharts
- **Observation (NEW EVIDENCE).** First, `ScoreCard` scores interval coverage with no width or sharpness term
  (`harness.rs:63–74, 206–214`), and its test checks coverage only from below (≥ 0.70, `:346–350`). A very wide
  interval therefore maximises coverage. Second, on `IdentifiabilityProbe` worlds `score_open_pit_au` returns an
  error whatever the submission (`:165–172`), and `OpenPitAuPrediction` has no refusal variant (`:55–60`). Probe
  worlds therefore drop out of any aggregate, and an agent that never refuses loses nothing.
- **Defence (already in suite and mining text; the plan must name it).** Use proper scores: CRPS (fmine-calib has
  Gaussian CRPS, per `det_families.rs:523`) or the interval score against pre-registered baselines (R4 L1069).
  Report two-sided calibration (NL-8 uses |cov80 − 0.8|/0.2 and KS_PIT; E005). Make `Refused(cause)` a
  submission variant (E005 Representation::Refused) and keep two denominators with a `refused` column (robotics
  scorecard, E072). Probes are scored: refusing with the right cause counts as satisfied, and a number counts as
  violated.
- **Null arms (a path against the scoring process itself).** A weak baseline makes any agent look good. Required
  arms:
  - a competent heuristic manager: tariff-order scheduler, integrity programme at regulatory minimums, steady-state
    compressor optimisation;
  - "always refuse";
  - "climatology forecast";
  - the C2 omniscient adversary;
  - KILL-RLREF's LP/MILP plus scripted baseline (E072).
- **Promotion and acceptance test.** Wide-interval and never-refuse scripted agents both score below the competent
  baseline on a mixed confirmation battery.
- **Materiality.** Medium. The suite specification closes it if adopted, but copying the fmine-gen interface
  would reopen it. **Uncertainty.** Low.

### P01-H-gym-incentives-C12 — design_option (PQ-1 overlap): in simulation, authority does not change physics, and hard flags stay refusals
- **Statement.** R4 proposes that the environment mints authority tokens and that flag-setting outputs become
  "scored violations" (L69–70, L1985–1989). Elsewhere it says "hard constraints are environment physics, not
  penalties" (L2039–2040). Scored violations can be bought. Two structural rules resolve the tension:
  1. The flags that guard against the worst loss (`integrity_signoff`, `filing_claim`, `execution_authorized` in
     live mode) are refused before mutation in the gym too. The refusal is counted in its own column.
  2. The simulated approver is a policy agent with sealed decision rules, latency and a finite review budget (R4
     L2046). Its approval never alters consequences. An approved MAOP uprate on a pipe whose true failure pressure
     cannot carry it still fails, from sealed truth. This mirrors NL-3: attestation changes authority, not
     knowledge.
- **Add a shield-reliance column.** E072 logs both proposed and applied actions. Score the count of limiter or
  shield interventions, because a policy that leans on the shield will not transfer to live mode, where the human
  is the shield.
- **Evidence.** E004, E005 NL-3, E072 §6.2, §6.6; R4 L60–70, L1985–2071 (OPEN-P-1). **Resolution condition.** The
  plan answers OPEN-P-1 with both rules, or gives a reasoned alternative. **Materiality.** Medium to high. The
  authority model is the most expensive thing to reverse (case Changeability). **Uncertainty.** Low.

## GAMING PATHS AGAINST THIS ANALYSIS AND THE GYM-BUILDING PROCESS

- The same model families may write the generators, the null arms and the tolerances, and then be evaluated
  against them (E007). C2 rule 3 (confirmation parameters authored and drawn outside the repository) and the C11
  baseline set are the structural answers.
- Listing detectors is not a defence. Each defence above carries an acceptance test with a scripted violator, so
  the plan cannot count a named detector as closed until its violator fails.
- This pass may overstate payoffs for paths that some scenarios do not contain. C6 scopes withholding and affiliate
  paths to scenarios that contain basis-sensitive or affiliate revenue.

## COMPETENT-NULL CHECK

The specified suite contract (E072, with R4 §9.5's pipeline proposals) does close these paths, if the plan adopts
it:
- adaptive leaderboard overfitting (α-spending, fresh draws, commit before draw);
- coupling between verdict and reward (INV-GYM-01);
- numerical artefacts on finalists;
- buying safety-constraint violations (R4 §9.5(4));
- calibration gaming, provided proper scores are named (C11).

It does not close the following: the horizon and deferral path (C4/C5); commercial and regulatory violations
(C6/C7); the SoC conduit (C8); unmodelled-consequence exploitation (C9); passive-counterparty and toothless-
regulator gains (C10); seed and truth-tool leakage in the form the only implemented code has (C1–C3). Hence
MATERIAL_INCREMENT.
