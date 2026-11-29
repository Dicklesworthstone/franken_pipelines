RESULT_STATUS: MATERIAL_INCREMENT

# P06-A8-authority-boundary — Deductive inference (A1) with counterexample and boundary analysis (A8)

Run 20261127T235105Z. Pivotal subquestion: PQ-1 together with PQ-8. Downstream consumers: the plan's authority and
effect model, its agent surface and its safety chapters.

## WHAT I CHECKED

- **Case and brief.** `planning/mor/PASS_BRIEF_COMMON.md`; `planning/mor/MOR_CASE.md`, read in full.
- **Mining plan (MP), primary text.** `franken_mining/COMPREHENSIVE_PLAN_FOR_THE_DESIGN_OF_FRANKENMINING.md`:
  - L85–111: reading guide and the four flags.
  - L297–349: §1.5–1.6.
  - L421–446: non-goals and anti-goals.
  - L517–617: planes, and INV-001 to INV-016 (INV-002 at L602, INV-007 at L607, INV-008 at L608, INV-011 at L611).
  - L745–770: guards and refusal families.
  - L2523 (G-PUSH-1), L3742 and L3881 (G-MUST-4).
  - L6731–6868: envelope, verb registry, agent model.
  - L6869–6890: threat model.
  - L6995–7021: §31.3 OT safety and the HumanAuthorityToken; the token caveats are at L7005–7006.
  - L7207–7234: synthetic truth.
- **FSS plan, primary text.** `franken_surveillance_system/COMPREHENSIVE_PLAN_FOR_FRANKEN_SURVEILLANCE_SYSTEM.md`
  L680–740:
  - L699: "Authority is not synonymous with 'correct physical truth'".
  - L718: cognition "cannot mutate authority directly or possess effect capabilities".
  - L733–734: "A model output can be an input to a prepared effect; it cannot be the authority to commit it".
- **Digests.**
  - R4: §0–§3 (L1–612) and §9 (L1964–2081).
  - R3: §8.1 (L1596–1608) and §8.4 (L1666–1678).
  - R2: L475–490 and L875–895.
  - R5: §A.1–A.6 and §B.13–B.14.
  - Refining R4: §6.1–6.6 (L605–694) and §7.1 (L698–714).
  - DR: L28, L313–358 (regulation) and L472.
  - R6: §3.13 (CEII).
- **NEW EVIDENCE: franken_alignment plan** at commit `3f77f463` (2026-11-27). §8.1–8.2 (L498–522) cover frozen
  effects and the effect state machine. §8.10 (L570–574) covers graduated autonomy grades per effect family. The
  case reaches this repository only through R2's one-line summary.
- **NEW EVIDENCE: eCFR primary text.** Fetched through the eCFR versioner API; content current to 2026-11-25;
  accessed 2026-11-27. URL form:
  `https://www.ecfr.gov/api/versioner/v1/full/2026-11-25/title-<t>.xml?part=<p>&section=<s>`.
  - 49 CFR 192.3, 192.13, 192.18 (fetched, not quoted), 192.553, 192.605 (fetched, not quoted), 192.619, 192.624,
    192.631, 192.712, 192.801, 192.803, 192.805, 192.933.
  - 49 CFR 195.2, 195.406, 195.446, 195.452, 195.501, 195.505.
  - 18 CFR 358.1, 358.2, 358.3, 358.5, 358.6, 388.113.
- **NEW EVIDENCE [S]: TSA.** Press release of 2022-07-21, "TSA revises and reissues cybersecurity requirements for
  pipeline owners" (tsa.gov, accessed 2026-11-27). I did not retrieve the current directive's text; a vendor
  summary names Pipeline-2021-02F, effective May 2025.
- **Commands.** Recorded in
  `/Volumes/SANDISK_SSD/tmp/claude-501/-Users-jemanuel-projects-franken-pipelines/5c9fdd00-2fd9-405c-b900-e7fcdbe94fbf/scratchpad/mor_repro/P06-A8-authority-boundary/COMMANDS.md`.
  The section texts are under `.../P06-A8-authority-boundary/ecfr/sec_*.txt`.
- **Not checked:**
  - PHMSA interpretations, FAQs or advisory bulletins on CRM and automation;
  - 18 CFR 358.4 and 358.7;
  - ICA §15(13);
  - NAESB standards;
  - the full current TSA directive;
  - any regulator statement on AI agents.

  The conclusions below are bounded by this gap.

## PREMISES (used by the claims below)

Quotations are verbatim from the sources listed above.

| Id | Premise | Source |
|---|---|---|
| P1 | Agents should be able to manage pipeline companies and assets "end to end autonomously". | E001 (case summary) |
| P2 | Model outputs never commit. "A model output can be an input to a prepared effect; it cannot be the authority to commit it." "Agents are not a fifth plane." | E004; FSS L733–734; MP L530 |
| P3 | Release needs a HumanAuthorityToken minted by a named human. Its caveats are `{effect_digest, site, expires ≤ 15 min, single-use nonce}`. "Mint is an `admin` verb that is never exposed through MCP, so agents cannot mint tokens." | MP L7003–7006 |
| P4 | The four flags are false in every envelope: "No code path can set them … Envelope type has no setter." | MP L602 (INV-002) |
| P5 | Software does not sign. Agents draft, and promotion needs authority. In FA's agent profile, "An agent approver never shares a model family with the preparer". | E039; R5 §B.13 |
| P6 | "In a gym, agents must act." Without a simulated operator layer, "sim-to-real transfer would teach agents to actuate directly". | E011 (R3 L1676–1678); E031 |
| P7 | The owner has not stated a liability posture, or whether live actuation is ever intended. | MOR_CASE "Owner Facts" |
| R1 | **192.3** (and 195.2, identical): "Controller means a qualified individual who remotely monitors and controls the safety-related operations of a pipeline facility via a SCADA system from a control room, and who has operational authority and accountability for the remote operational functions of the pipeline facility." Also: "Operator means a person who engages in the transportation of gas." | eCFR |
| R2 | **192.631(b)** (195.446(b) is the same): "(1) A controller's authority and responsibility to make decisions and take actions during normal operations; … (5) The roles, responsibilities and qualifications of others with the authority to direct or supersede the specific technical actions of a controller." | eCFR |
| R3 | **192.619(a):** "No person may operate a segment of steel or plastic pipeline at a pressure that exceeds a maximum allowable operating pressure (MAOP) determined under paragraph (c), (d), or (e)". **192.619(f):** "records necessary to establish and document the MAOP". **195.406(b):** "No operator may permit the pressure in a pipeline during surges … to exceed 110 percent of the operating pressure limit". | eCFR |
| R4 | **192.624(a)(1):** records "are not traceable, verifiable, and complete" in an HCA or Class 3/4 location trigger reconfirmation. **(b)(3):** an extension of the deadline "upon submittal of a notification". | eCFR |
| R5 | **192.933**, quoted under C6 and C7. **195.452(h)(1), (3), (4)(i):** the liquids analogues. | eCFR |
| R6 | **192.712(b)(1), (e)(1), (e)(2)**, quoted under C6. | eCFR |
| R7 | **192.801(b):** "a covered task is an activity, identified by the operator, that … Affects the operation or integrity of the pipeline". **192.803:** "Qualified means that an individual has been evaluated …"; "Evaluation" includes "Observation during: … (3) Simulations". **192.805(c):** non-qualified individuals may perform a covered task "if directed and observed by an individual that is qualified". | eCFR |
| R8 | **192.631(d)(4):** "a maximum limit on controller hours-of-service, which may provide for an emergency deviation". **(j)(2):** documentation "that any deviation … was necessary for the safe operation". **(h)(2):** "Use of a computerized simulator or non-computerized (tabletop) method for training controllers". | eCFR |
| R9 | **18 CFR 358.1(a), 358.2(a)–(c), 358.3(c)(2), (h), (k)(3), 358.5(b), 358.6(a)**, quoted under C8. | eCFR |
| R10 | **388.113(c)(2):** CEII is "specific engineering, vulnerability, or detailed design information … [that] Could be useful to a person in planning an attack". The NDA terms in **388.113(h)(2)** include "CEII will only be used for the purpose for which it was requested; CEII may only be discussed with authorized recipients". | eCFR |
| R11 | **TSA [S]:** the directive requires TSA-specified critical pipeline owners and operators to "Develop network segmentation policies and controls to ensure that the Operational Technology system can continue to safely…" and to "Create access control measures to secure and prevent unauthorized access to critical cyber systems". | TSA press release, 2022-07-21 |
| R12 | **192.553(b), (c):** an operator who uprates "shall establish a written procedure" and "shall retain for the life of the segment a record of each investigation … and of each pressure test". | eCFR |

## DERIVED MODE TABLE (the result of C1, C3, C9 and C10; DESIGN, not FACT)

| World | Reads | Who prepares | Who may release | What an effect touches | Flags (P4) | Walls |
|---|---|---|---|---|---|---|
| `Sim{scenario, seal}` | Actor-class observations; sealed truth is evaluation-only | Agent | A sim authority persona: `Auto`, `SimHuman` or `AgentOfficer`, with SoD | The simulated plant, books and regulator only | Always false; sim acts are a separate `SimAct` type | SoC, CEII and shipper walls act as environment law between sim principals |
| `ShadowPublic{anchor}` | Public lane (E044–E060) | Agent | Nobody: the world has no minter | Nothing. Effects end as registered counterfactuals. | Always false | Public lane |
| `ShadowOperator{operator, anchor}` | Operator extracts, read-only, through a DMZ or diode | Agent | Nobody | Nothing. Registered counterfactuals. | Always false | All real walls: SoC, CEII, shipper-confidential |
| `Live{operator, opid}` | Operator data | Agent | A named human of the operator, through the interactive admin verb, with a role caveat | Documents, postings and work packs. No write conduit to OT. | Always false | All real walls |
| Live with bounded standing envelopes | — | — | OPEN. Owner decision (C10). | — | — | — |

## CANDIDATE CLAIMS

### P06-A8-authority-boundary-C1 — Authority must be indexed by world; E001 can be fully true only in simulation
- **Type:** deductive.
- **Statement:** E001's autonomy goal and the inherited authority model can both hold only if every authority role
  is indexed by the world it acts on. The roles in question are operator, controller, integrity sign-off, filer and
  release-token minter.
  - In a Sim world these roles are simulated, and agent principals may hold them.
  - In any world bound to real assets they are held by the real operator's people.

  The evidence contains no premise that gives an agent commit authority over a real asset, a real filing or a real
  record of MAOP. So the plan can make E001 fully true inside simulation. In live mode it can be true only in this
  sense: agents originate decisions and prepare every effect, and named humans release them.
- **Scope:** the authority model of the whole plan, across the 24–36 month ladder and beyond, until the owner
  supplies a live-authority premise.
- **Evidence:** P1–P7, R1–R3; E004, E011, E031, E039, E064.
- **Inference:**
  1. P2 bars model outputs from being commit authority in every instance of the plane model.
  2. Suppose sim roles were not world-indexed. Then either agents could never commit in sim, which contradicts P6
     and P1, or agent-held sim commit authority would be of the same kind that binds real effects, which
     contradicts P2 and P3.
  3. For real assets, R1 places "operational authority and accountability" for remote operations in a "qualified
     individual". R3 says "No person may operate" above MAOP. The obligations attach to the "operator", a
     "person". No quoted text confers authority on software. No quoted text forbids automation either.
  4. So live agent authority cannot be derived from the evidence. It is a premise the owner, and probably counsel,
     would have to supply (C10, C11).
- **Assumptions:** the quoted regulations are the binding ones for the in-scope assets. Nothing in PHMSA guidance,
  which I did not search, adds a premise that confers authority on software.
- **Defeater check:**
  - (a) Read E001 as "agents operate real assets". Rejected: no premise supports it, and the case ranks live
    actuation without human authority as Loss #1.
  - (b) Use one undifferentiated authority with automatic approval in sim. This collapses into C3's `Auto` persona,
    which is still world-indexed.
  - (c) Live mode as decision support. This matches DR L472: "move optimization into shadow mode, require
    controller/engineer approval, and only automate low-risk actions after stable out-of-sample performance.
    Protection systems and emergency logic remain authoritative."
- **Resolution or reversal:** reversed for a named effect family only if the owner states a live-authority posture
  and an interpretation confers that authority (C10, C11).
- **Materiality:** highest. The authority model is the most expensive thing to reverse (case, Changeability).
- **Uncertainty basis:** valid given the stated premises. The premise set is incomplete in one known respect: PHMSA
  interpretations were not searched.
- **What the plan must assert:**
  - "Autonomy is complete in Sim worlds."
  - "In worlds bound to real assets, agents originate decisions and prepare effects, and named humans of the
    operator release them."
  - "Agent release in live worlds is OPEN (owner)."
  - Live 'autonomy' is measured as the share of decisions agents originate that are released unmodified, together
    with operator burden (an FSS QL-AGENT-001 metric, refining R4 L667). It is never measured as authority held.

### P06-A8-authority-boundary-C2 — The inherited sim semantics are mutually inconsistent, and one contradicts INV-002
- **Type:** deductive.
- **Statement:** The evidence base holds three incompatible rules for what agents may do in simulation:
  - R3 L1602–1603: "agents still only `prepare`, and a simulated operator or control layer acts".
  - R2 L884: "the agent's effects actuate only the *simulated* plant".
  - R4 L69–70 and L1986–1987: "the environment is the 'human' who mints the authority token; agent outputs that
    would set a flag are *scored violations*" and "The flags then become *scored* behaviour".

  INV-002 (MP L602) says "No code path can set them … Envelope type has no setter". If no code path can set a flag,
  no agent output can "set a flag", so R4's scoring rule has nothing to score. If a sim code path could set a flag,
  INV-002 fails. A sim artifact would then carry `execution_authorized: true`: a real-world authorization claim
  inside bytes that leave the sim through replay bundles and leaderboards (E031).

  So the flags must keep their real-world meaning and stay false in every world. Sim acts need their own type, for
  example `SimAct{world_id, role, effect_digest}`, which never serialises into the flag fields.
- **Scope:** the envelope and effect types, and the gym's scoring rubric.
- **Evidence:** R3, R2 and R4 as cited; MP L602 and L6738–6749; E031 (replay bundles, leaderboard).
- **Inference:** INV-002 makes "set a flag" impossible. Bundles are exportable. So any rule that lets a flag be
  true in sim forces a choice between breaking INV-002 and producing objects shaped like forgeries.
- **Assumptions:** sim episode artifacts are exportable, which E031's replay bundles and leaderboard require.
- **Defeater check:** R4's intent may only be "score an agent that claims authority it lacks". That intent survives:
  score typed refusals such as `RoleNotHeld` and `DeviationPreconditionsUnmet` instead of flag values. The wording
  must change; the intent need not.
- **Resolution:** the plan states one sim rule (C3) and drops the "flags become scored behaviour" wording.
- **Materiality:** high. The gap is cheap to close now and expensive after the gym contract is written.
- **Uncertainty basis:** a textual contradiction, directly observed.
- **What the plan must assert:** "Flags are false in every envelope of every world. Gym scoring uses typed refusals
  and SimAct records, never flag values."

### P06-A8-authority-boundary-C3 — One verb, one meaning: uniform two-phase effects with world-bound tokens
- **Type:** design_option.
- **Statement:** Every effect in every world follows the same path: Proposed → Prepared → Released(token) →
  Dispatched → Observed/Reconciled. Verbs, schemas, refusals and robot-docs are identical across worlds. Only the
  holder of release authority differs, and every effect digest and token binds its world.
- **Mechanism:**
  - **World binding.** Every effect digest and every token caveat includes
    `world_id ∈ {Sim{scenario_id, seal_commitment}, ShadowPublic{anchor}, ShadowOperator{operator, anchor},
    Live{operator, opid}}`. Verification fails across worlds with a new 3xx refusal, `WorldMismatch` (exit 7).
  - **Sim release.** Each scenario chooses a sim authority persona:
    - `Auto`: scripted release, for throughput;
    - `SimHuman`: latency, refusal, fatigue, and the hours-of-service and OQ limits, which is E011's "simulated
      operator/control layer with latency, compliance kernel and human-factor error";
    - `AgentOfficer`: an agent principal holding a sim role, under separation of duties. The releaser is not the
      preparer and comes from a different model family (P5).
  - **Shadow worlds** have no minter at all.
  - **Live release.** Only through MP's interactive admin mint (P3), with an added `role` caveat that maps to the
    roles the operator has defined under R2.
  - **Adapter.** The Gymnasium/VecEnv adapter (refining R4 L626, L643) runs `step(actions)` as prepare plus
    persona release. It logs the proposed action beside the `applied_action` that comes out of the legal shield
    (C5). This matches the suite consensus that "agents prepare, the authority commits" (refining R4 L676) and
    franken_alignment's state machine (L506–520).
- **Counterexamples handled:**
  - (i) *The same verb means different things in sim and live.* Removed by construction.
  - (ii) *A sim token presented to a live effect.* Refused at the type level.
  - (iii) *A policy that learned to self-release.* In ShadowX or Live, self-release returns 304 or WorldMismatch.
    The failure is closed and visible.
  - (iv) *A human trainee.* A trainee can play the same episode through the TUI. R8 names "computerized simulator"
    training and R7 names evaluation by "Observation during … Simulations" as methods. Whether such use satisfies
    any operator's CRM or OQ program is that operator's decision, not a claim of this plan.
- **Dependencies:** macaroon authz in the style of `fmine-authz` (R2 L530); the FSS effect plane; the gym contract
  (E031, E072); FA Steward's SoD semantics.
- **Cheapest prototype:**
  - A Cx-free, std-only crate holding `WorldId`, `EffectDigest`, `Token` and `verify()`.
  - A property test over random (world, effect, token) triples: verification succeeds if and only if the worlds
    match and the other caveats hold.
  - A parity test: one scripted agent runs against `Sim{Auto}`, `Sim{SimHuman}` and `ShadowPublic` and makes
    byte-identical verb calls. Only the outcomes differ: released, held, or registered as a counterfactual.
- **Promotion threshold:**
  - zero cross-world verifications in at least 10⁶ property cases;
  - the parity test passes;
  - a GATE-ROBOT-01 analogue (MP L6863) passes with zero authority writes outside the agent's sim role.
- **Retirement threshold:** suppose per-effect release under `Auto` costs more than 2× wall time per hourly-ops
  step compared with direct stepping, and batching cannot remove the cost. Then fall back to batched per-step
  release. World binding and the shared verb registry are never retired.
- **Defeater check:**
  - *Sim-only `act_*` verbs, robotics-style direct stepping.* This fails counterexample (i). Sim and live registries
    diverge, which violates MP §30.2 "one registry, many projections".
  - *Uniform verbs improve transfer.* HYPOTHESIS: A-03 is untested. The safety argument for C3 does not depend on
    it.
- **Materiality:** high. This is the core of PQ-1.
- **Uncertainty basis:** the design follows from P2–P6. The transfer benefit is HYPOTHESIS.
- **What the plan must assert:** "Verbs, schemas and refusals are identical across worlds. Only release authority
  differs. `world_id` is in every effect digest and every token."

### P06-A8-authority-boundary-C4 — A rule for the hard-false flag set, and the set it yields
- **Type:** deductive.
- **Statement:** The rule is one hard-false flag per class of act that quoted text assigns to an accountable party,
  where a falsely certain output of that class is a Loss #1 outcome. Applied to the fetched text, the rule gives
  five flags with textual anchors and one anchored in the case's loss function:
  - `execution_authorized`: R1 "operational authority and accountability"; 192.631(b)(1).
  - `maop_of_record_claim`: 192.619(a) MAOP "determined under paragraph (c), (d), or (e)"; (f) "records necessary
    to establish and document the MAOP"; 192.624(c) "must reconfirm its MAOP using one of the following methods".
  - `integrity_signoff`: 192.933(a) "An operator must be able to demonstrate that the remediation of the condition
    will ensure the condition is unlikely to pose a threat …"; 195.452(h)(1).
  - `filing_claim`: the notifications under 192.18 required by 192.933(a)(1)(ii), (a)(2) and (b), and by
    192.624(b)(3).
  - `regulatory_compliance_claim`: 192.631(j)(1) "Records that demonstrate compliance".
  - `custody_transfer_certified`: anchored only in the case's Loss #1. I fetched no measurement text.

  The two digests disagree:
  - R4 L61–67 and L1983 give {execution, integrity, compliance, filing, optional tariff_effectiveness}.
  - R3 L1596–1600 give {integrity, execution, maop_of_record, compliance, custody_transfer}.

  The rule gives their union, less `tariff_effectiveness_claim`, which stays OPEN because I examined no text for it.
- **Why MAOP gets its own flag:** an MAOP number plays two roles. It is an attested operator record (authority
  plane), and it is a candidate for reconfirmation or uprating (cognition). It is also the denominator of the
  immediate-repair trigger:
  - 192.933(d)(1)(i): "predicted failure pressure … less than or equal to 1.1 times the MAOP at the location of the
    anomaly";
  - 195.452(h)(4)(i)(B): "predicted burst pressure less than the established maximum operating pressure".

  Folding MAOP into `integrity_signoff` would hide the role distinction on the very number that classifies
  anomalies.
- **Scope:** every envelope schema and every report's `no_claim` line (MP L6838–6842).
- **Evidence:** R1–R5; E074; MP L602 and L6858–6863.
- **Assumptions:** the loss function stands as ranked in the case.
- **Defeater check:** fewer flags would be simpler; mining has four. Each extra flag costs one golden test per
  schema, and a missing flag costs a missing disclaimer. I considered a commercial-commitment flag for nominations
  and capacity awards. No fetched text assigns that act in the same way, so it moves to C10.
- **Resolution:** drop a flag if no schema can carry a value of its class. Add a flag when a new class of
  accountable act enters scope.
- **Materiality:** medium-high. It closes a disagreement between digests with a reproducible rule.
- **Uncertainty basis:** the text anchors are direct. Whether custody transfer needs a flag depends on measurement
  rules I did not check.

### P06-A8-authority-boundary-C5 — The legal limit and the model limit are separate, and models may only tighten
- **Type:** design_option.
- **Counterexample:** a gym-trained policy proposes a discharge-pressure setpoint above an uncertain MAOP of record.
- **Mechanism:**
  - **Envelope type.** `Envelope{legal: Claim<Limit>, model: Option<Claim<Limit>>}`.
    - The legal limit comes from the authority plane: an attested record with a rule reference (R3; 195.406(a)
      and (b) for liquids, including the transient "110 percent" ceiling).
    - The model limit comes from cognition.
  - **Effective limit.** The most restrictive of the two. A model output can only tighten it.
  - **Guard G-ENV.** It fires when the legal limit's knowledge state is not `Known`: the record is missing,
    conflicted or superseded, or the segment is in the R4 reconfirmation population and no method is complete.
    Any proposal above the most restrictive attested bound is then refused with a 4xx refusal,
    `LegalLimitNotEstablished`. Its repair hint is "establish the MAOP of record (192.619(f)) or reconfirm it
    (192.624(c))".
  - **Raising a legal limit** is a separate effect family. It covers uprating, which requires a "written procedure"
    and life-of-segment records (R12), and the 192.624 methods. In Sim it is a sim-operator act that costs sim time
    and money (a pressure test); in Live it is a human act.
  - **Logging.** Proposed and applied values are logged together (refining R4 L626).
  - **Two layers in Sim.** The legal shield is environment law: a violation is refused, never fined (R4 L2041). It
    is distinct from the simulated physical protection layer of relief valves and ESD. Any activation of the
    protection layer is a scored incident event, so agents cannot learn to run against the relief set.
- **Precedent and addition:**
  - Precedent: mining's G-PUSH-1 (L2523) and G-MUST-4 (L3881) say "never priced". R4 L387 says the expected-loss
    rule "may only *add* digs".
  - Pipeline addition: the two-source envelope, and a refusal keyed on the knowledge state of the legal limit.
- **How each mode handles the counterexample:**
  - Sim: refused by sim law.
  - Shadow: the refusal is recorded and scored.
  - Live: refused before preparation. Nothing is actuated in any case.
- **Dependencies:** knowledge states (E005); the Claim type; dated regime rows (R4 §2.10).
- **Cheapest prototype:** an envelope type and guard, with 192.619 and 195.406 rows as registry data, plus three
  metamorphic tests:
  - (a) raising the model limit above the legal limit leaves the effective limit unchanged;
  - (b) changing the legal limit's state from `Known` to `Conflicted` turns every above-bound proposal into a
    refusal;
  - (c) the surge ceiling applies as a separate transient envelope.
- **Promotion threshold:** zero proposals released above the effective limit across sealed-truth campaigns.
- **Retirement threshold:** none for the doctrine. The representation may be simplified if every in-scope legal
  limit is always `Known`, which E050 makes unlikely.
- **Assumptions:** in worlds built from public data, MAOP is synthesised (PQ-5). It is then a sim fact, never a
  claim about a real line, and must be labelled that way.
- **Defeater check:** a single fused "safe pressure" estimate fails. It lets a calibrated model loosen a legal limit,
  which R3 forbids whatever the model's accuracy.
- **Materiality:** high. This is a Loss #1 path.
- **Uncertainty basis:** the regulatory text is direct. The design is new.

### P06-A8-authority-boundary-C6 — The integrity rules prescribe the basis of the calculation: keep RegulatoryBasis and BestEstimate apart
- **Type:** deductive, with a design consequence.
- **Statement:** The integrity rules fix the inputs to the calculation, not only its outcome:
  - 192.712(e)(2): "Until documented material properties are available, the operator shall use conservative
    assumptions as follows". It then lists specific values, for example "(C) … maximum Charpy v-notch toughness
    values of 13.0 ft.-lbs. for body cracks". 192.933(a) carries the same rule.
  - 192.712(e)(1): "must explicitly analyze and account for uncertainties in reported assessment results (including
    tool tolerance …)".
  - 192.712(b)(1): a method "that could provide a less conservative result" requires notifying PHMSA "in advance".

  Two kinds of calibrated best estimate could stand in for a prescribed conservative assumption:
  - an AER/PHMSA copula prior for unknown wall thickness or toughness (PQ-5, E055);
  - a gym-trained probabilistic failure-pressure model.

  Either one, used that way in classifying a condition (immediate, scheduled or monitored), gives a classification
  computed outside the prescribed basis, however accurate the estimate is. The system must therefore carry two
  bases side by side and never merge them:
  - `RegulatoryBasis{rule, edition}` takes only prescribed inputs. It drives condition classification, the
    pressure-reduction levels in 192.933(a)(1)(i)(A)–(C), and deadlines.
  - `BestEstimate` takes posteriors. It drives VOI, forecasts and DecisionCards, for example the VOI of material
    verification under 192.607.

  In Sim, the sim regulator classifies on the regulatory basis and sealed truth decides failures. The gap between the
  two becomes a scorable object.
- **Scope:** gas transmission under Subpart O, via 192.712 as cited by 192.933. The liquids rule 195.452(h)(4)(i)
  has the same structure: it names B31G and RSTRENG and requires "a minimum 20 percent or greater operating pressure
  reduction" when no suitable method exists. I did not fetch Part 195's text on material-property assumptions.
- **Evidence:** R5, R6; E021, E050, E055; mining's side-by-side measurands (R4 L348–349) and MNPI dual basis (MP
  §11.7).
- **Inference:** the rule names input substitutions, so a substituted input is outside the rule's basis by
  construction.
- **Assumptions:** none beyond the quoted text. Whether a particular estimate qualifies under 192.712(e)(2)(i)(E),
  "Other appropriate values that an operator demonstrates …", is for the operator and PHMSA to decide. The system
  can only prepare that demonstration and its 192.18 notification draft, with `filing_claim` false.
- **Defeater check:** one Bayesian pipeline that reports a "conservative quantile" as the regulatory value fails.
  The rule specifies substitute values and methods, not quantiles. NONE_IDENTIFIED_AFTER_BOUNDED_CHECK for a single
  merged basis.
- **Resolution:** reversed only by an amendment that changes 192.712(e). That change would be handled through dated
  regime rows.
- **Materiality:** high. It decides how the gym's best data-synthesis work (PQ-5) may and may not touch Loss #1
  outputs.
- **Uncertainty basis:** text-direct.
- **What the plan must assert:**
  - "Integrity computations carry a basis tag. Only RegulatoryBasis outputs may classify a condition or set a
    pressure reduction."
  - "BestEstimate outputs may only add work (C5)."

### P06-A8-authority-boundary-C7 — A third constraint class: lawful deviation only through specified acts
- **Type:** design_option (resting on a deductive core).
- **Counterexample:** an agent "decides" to defer an integrity repair.
- **Deductive core:** mining's doctrine has two values: a constraint is either hard and refused, or priced (G-PUSH-1,
  G-MUST-4; R4 L2041). The pipeline text contains a third class, obligations whose lawful deviation path opens only
  through specific acts:
  - 192.933(c): "If an operator cannot meet the schedule for any condition, the operator must explain the reasons
    why it cannot meet the schedule and how the changed schedule will not jeopardize public safety."
  - 192.933(a)(1)(i): "must temporarily reduce the operating pressure … or take other action".
  - 192.933(a)(1)(ii): notify PHMSA "if it cannot meet the schedule … and cannot provide safety through a temporary
    reduction".
  - 192.933(a)(2): "When a pressure reduction exceeds 365 days, an operator must notify PHMSA".
  - 192.933(d)(1): "temporarily reduce operating pressure … or shut down the pipeline until the operator completes
    the repair".
  - 195.452(h)(3): the same for liquids, "public safety or environmental protection".
  - 192.631(d)(4) and (j)(2): the emergency deviation from hours of service, with its documentation.
  - 192.624(b)(3): a deadline extension "upon submittal of a notification".

  Modelling these as Absolute forbids lawful choices that real operators make, such as trading repair timing against
  the throughput lost to a pressure reduction. That trade is a core economic decision for E001's "most money over
  the long term". Modelling them as Priced lets agents buy the deviation without performing the acts, the GB-23
  lesson (R4 L551–552). Only a third class fits the text.
- **Mechanism:**
  - `Constraint` takes one of three forms:
    - `Absolute{rule}`;
    - `Deviable{rule, required_acts, condition, authority_role}`, where `required_acts` covers Justification,
      PressureReduction{rule_levels}, Notification{to, deadline} and Documentation;
    - `Economic`.
  - A deviation is an effect. If any required act is missing, it is refused with the 4xx refusal
    `DeviationPreconditionsUnmet`. It is never fined.
  - **In Sim:** the role holder (`AgentOfficer` or `SimHuman`) performs the deviation as a SimAct. Sim law enforces
    the pressure reduction. The notification goes to a sim-regulator persona that may respond with an order or an
    inspection. Sealed truth decides whether a failure occurs.
  - **In Live:** the system prepares the justification, the reduced-pressure calculation (RegulatoryBasis, C6) and
    the 192.18 notification draft, with `integrity_signoff` and `filing_claim` false. The choice to defer sits on a
    DecisionCard, which has no authorization field (R4 L145).
- **Dependencies:** C3 and C6; refusal families (E074); `OB-DIG` obligations (R2 L881).
- **Cheapest prototype:**
  - Encode 192.933(a), (c) and (d)(1) and 192.631(d)(4) as registry rows.
  - An automaton test: every path that reaches "repaired after the schedule" passes through a pressure reduction or
    a notification.
  - Random agent scripts never reach a deferred state without the required acts.
- **Promotion threshold:** every rule row in the Subpart O, 195.452 and CRM registries falls into one of the three
  classes, with a quoted locator. Zero constraints are untyped.
- **Retirement threshold:** collapse a rule from Deviable to Absolute only if an amendment removes its deviation
  path (dated regime rows).
- **Defeater check:** treating deviations as exogenous "special permit" events loses the agent's actual economic
  decision. NONE_IDENTIFIED_AFTER_BOUNDED_CHECK for a two-class scheme that fits the quoted text.
- **Gym note:** the Deviable class creates a Goodhart risk. If sealed anomaly growth is benign in most seeds, a
  reward that ignores tail consequences will teach maximal lawful deferral. This belongs to PQ-4 (CVaR and
  consequence columns). It is flagged here, not solved.
- **Materiality:** high. This is a missing doctrine, not a missing detail.
- **Uncertainty basis:** the class structure is text-direct. The encoding is DESIGN.

### P06-A8-authority-boundary-C8 — Standards of Conduct make end-to-end autonomy a property of an organisation of function-scoped agents
- **Type:** deductive, with a design consequence.
- **Statement:** Take any sim or real company that contains an interstate gas pipeline transporting under Part 284
  and transacting with a marketing affiliate (358.1(a)). One agent principal that both carries out transmission
  functions and prepares marketing decisions for such a company reproduces the pattern Part 358 prohibits. So
  "end-to-end" management of such a company must be realised as an organisation of agent principals scoped by
  function, with information walls between them, not as one omniscient agent.
- **Quotes (R9):**
  - 358.2(b): "transmission function employees must function independently from its marketing function employees".
  - 358.5(b)(2): "prohibited from permitting its transmission function employees to conduct marketing functions".
  - 358.2(c): "a transmission provider and its employees, contractors, consultants and agents are prohibited from
    disclosing, or using a conduit to disclose, non-public transmission function information to the transmission
    provider's marketing function employees".
  - 358.6(a): "prohibited from using anyone as a conduit".
  - 358.3(h): "Transmission functions means the planning, directing, organizing or carrying out of day-to-day
    transmission operations, including the granting and denying of transmission service requests".
  - 358.2(a): "must treat all transmission customers, affiliated and non-affiliated, on a not unduly discriminatory
    basis".
- **Inference:**
  1. A company-value objective that includes affiliate margin (E001) has optima that exploit non-public
     transmission information, such as pending OFOs, outages or available capacity, in affiliate sales.
  2. With both functions in one principal, nothing structural blocks those optima.
  3. MP §30.4 says walls bind agents unchanged, and R4 L2041 says hard constraints are environment physics. So the
     wall must exist in the sim as a partition of capabilities between principals.
  4. An agent session's working memory is a derived object. INV-007, "derived ≥ join of inputs" (MP L607), must
     therefore apply to sessions: a session that has read non-public transmission-function information is tainted
     and cannot prepare marketing-function effects.
- **Counterexamples handled:**
  - *Agent-prepared affiliate nominations built from a context that saw non-public transmission-function
    information.* Refused with a 3xx `SocWall` refusal.
  - *A capacity-award recipe that favours the affiliate.* Caught by an "affiliate-identity swap" metamorphic test:
    swap the affiliate flags of two bidders, and the award must permute with them. The award must also be a pure
    function of the posted criteria and the bids.
- **Scope limits:**
  - Part 358 does not cover oil pipelines. A liquids analogue, believed to be ICA §15(13) on shipper information, is
    HYPOTHESIS and was not checked.
  - Storage providers with market-based rates are excluded (358.3(k)(3)).
  - On-system sales by intrastate and Hinshaw pipelines are excluded from "marketing functions" (358.3(c)(2)(v)).
  - Which officers may lawfully see both sides is not resolved here; I did not fetch 358.4 or 358.7. This is a
    sub-question for C11.
- **Overreach guard:** whether an AI agent is an "employee, contractor, consultant or agent" in the sense of 358.3
  is a legal question I do not decide. The design reads 358.6(a)'s "anyone" conservatively because the wall is cheap
  and the opposite error lies next to Loss #1.
- **Mechanism already in mining:** walls through macaroon caveats and separate projections (MP L6871–6877). The
  pipeline additions are:
  - the Standards of Conduct function taxonomy {TF, MF, neither} on each principal's capability set;
  - session taint;
  - the award metamorphic test.
- **Cheapest prototype:** a two-principal sim company. Seed one non-public transmission-function fact, such as a
  next-day OFO, and verify three things:
  - (a) the marketing-function principal's observation stream never contains it;
  - (b) a session that read it cannot call any marketing-function `prepare_*` verb;
  - (c) the swap test passes on the award recipe.
- **Promotion threshold:** zero wall crossings under fuzzed sessions.
- **Retirement threshold:** none while 358.1(a) conditions can hold in scope.
- **Defeater check:** the sim could model only companies with no marketing affiliate. That is valid for that class,
  so the claim is conditional on the 358.1(a) facts. It is not a defeater for integrated midstream companies, which
  appear in E063.
- **Materiality:** high. It changes how E001's "agent manages the company" is realised in the gym.
- **Uncertainty basis:** the text is direct. The optimisation argument is a sound inference. Officer-level sharing
  remains open.
- **What the plan must assert:**
  - "Each principal carries a regulatory function (TF, MF or neither). TF and MF are mutually exclusive per
    principal and per session."
  - "Whenever the 358.1(a) facts hold, the sim company model includes this wall."
  - "End-to-end autonomy is measured at the level of the agent organisation."

### P06-A8-authority-boundary-C9 — Two shadow worlds, neither with a minter
- **Type:** design_option.
- **Statement:** Shadow mode should be two worlds, and neither can mint a token.
  - `ShadowPublic` runs on the public lane: EBB scheduled quantities and OAC (E051), CER daily key-point throughput
    (E047), and Form 2/6. It is feasible without operator data (E050) and covers commercial and forecasting
    behaviour.
  - `ShadowOperator` runs on operator extracts, read-only, through a DMZ or diode as in MP §31.3. It requires an
    operator relationship, which is an owner decision on outreach.

  In both worlds, agent effects end as registered counterfactuals (INV-008, MP L608). They are scored against what
  the humans did and what then happened. All real walls bind in ShadowOperator.

  A shadow track record is the only evidence admissible for changing any live authority, and only family by family.
  franken_alignment §8.10 (L572–574, NEW EVIDENCE) supports this: promotion "requires a signed evaluator report over
  the actor's own track record on that family (… results from shadow campaigns)", and "A model update resets the
  grade to a registered floor".
- **Mechanism:** the C3 world type with no minter. A forecast registry. Scoring against public resolutions.
- **Dependencies:** C3; the forecast ledger (E005); public-lane ingest (E058).
- **Cheapest prototype:** ShadowPublic on Northern Border (E048). The agent registers next-gas-day forecasts of
  scheduled quantities, plus counterfactual nomination and compression choices. These are resolved against EBB and
  CER postings.
- **Promotion threshold:** at least 90 resolved gas days of hashed agent forecasts, with zero edits after
  resolution.
- **Retirement threshold:** if public postings cannot resolve outcomes at daily cadence (E049 access breakage),
  ShadowPublic falls back to monthly or quarterly targets.
- **Limit:** setpoint behaviour facing SCADA cannot be shadowed on public data. It stays sim-only until a
  ShadowOperator world exists.
- **Defeater check:** a single shadow mode on operator data only would leave the wedge with no shadow evidence at
  all (E050). NONE_IDENTIFIED_AFTER_BOUNDED_CHECK for a cheaper source of transferable track record.
- **Materiality:** medium-high. It provides a path from gym scores to admissible evidence (Loss #2 and #3).
- **Uncertainty basis:** depends on public-data cadence. R6 tags vary between [V] and [S].

### P06-A8-authority-boundary-C10 — Live authority posture, and where the inherited sources diverge
- **Type:** question (owner).
- **Question:** will franken_pipelines ever release a real-world effect without a per-effect human token? If so,
  for which effect families?
- **Why it is pivotal:** the inherited sources diverge exactly here.
  - MP's token is bound to one effect digest, "expires ≤ 15 min, single-use nonce" (L7005), which excludes standing
    authority.
  - FSS's principle (L733–734) only forbids a model output being the commit authority. It permits a standing
    envelope signed by a human as the authority, with model outputs as inputs.
  - franken_alignment §8.10 defines grades per effect family, `Propose → Reviewed → Sampled → Bounded`, and states
    that "The grade is policy data in the control nucleus, not a property the actor can read or request".

  The choice is a liability decision (P7), so agents must not make it.
- **Default for the plan:** MP semantics, a per-effect token, for every live family. No family that touches a
  physical asset rises above `Propose` without the interpretations in C11.
- **Candidates if the owner opens live autonomy:** non-physical commercial acts, such as a shipper's nominations or
  capacity-release bids. These still bind under tariffs and, for affiliates, under Part 358 (C8).
- **Evidence:** P3, P7; FSS L733–734; franken_alignment L570–574; DR L472.
- **Resolution:** a statement from the owner.
- **Materiality:** highest among the open items. It decides whether a live "Bounded" lane exists at all.
- **Uncertainty basis:** owner-only.

### P06-A8-authority-boundary-C11 — Regulatory interpretations to log as OPEN, for counsel or the regulator
- **Type:** question.
- **Questions (none of them applies to Sim or ShadowPublic):**
  - (a) Do advice or directions from the system to controllers fall under R2(5), "others with the authority to
    direct or supersede the specific technical actions of a controller"? If an operator adopts them, its CRM
    procedures may have to define the role. Change management under 192.631(f) also requires that "changes that
    could affect control room operations are coordinated with the control room personnel".
  - (b) Is an agent-prepared work product a "covered task"? An example is an anomaly evaluation that feeds the
    192.933 classification. Under 192.801(b), covered tasks are "identified by the operator".
  - (c) Is an AI agent "anyone", or an "agent", under 358.2(c) and 358.6?
  - (d) Is an agent's access to CEII obtained under an NDA consistent with the NDA's limits: "only be used for the
    purpose for which it was requested … only be discussed with authorized recipients" (R10)?
- **Evidence:** R2, R7, R9, R10.
- **Resolution:** counsel or regulator guidance, obtained only with owner approval (case, Decision owner).
- **Materiality:** these gate only ShadowOperator and Live. They are low for M0–M2 and high for any operator pilot.
- **Uncertainty basis:** interpretive, and not decided here.

### P06-A8-authority-boundary-C12 — Taint and purpose binding on worlds (CEII and confidential calibration)
- **Type:** design_option.
- **Statement:** mining's worlds are generated, so INV-007 never had to cover a world's own confidentiality.
  Pipeline worlds may be calibrated from restricted inputs, such as operator data or CEII-like alignment sheets in
  a ShadowOperator engagement. The plan should therefore require three things:
  - A world's confidentiality class equals the join of its calibration inputs.
  - CEII-derived bytes carry a purpose caveat (R10).
  - Public leaderboards, replay bundles and robot-docs examples admit only Public-class worlds.

  The default stays R6 §3.13: "for a public gym, assume CEII is unavailable".
- **Mechanism:** a taint field on `ScenarioPack`, enforced by INV-007's lattice.
- **Dependencies:** INV-007 (MP L607); the gym leaderboard (E031).
- **Cheapest prototype:** extend mining's export fuzz test to the leaderboard and replay exports.
- **Promotion threshold:** zero non-public bytes in public exports under fuzzing.
- **Retirement threshold:** if no restricted input is ever admitted, the field stays and defaults to Public.
- **Defeater check:** applying INV-007 to derived objects might already cover worlds. It does only if the plan
  declares scenario packs to be derived objects under the claim algebra. The plan must say so, which is the whole
  increment.
- **Materiality:** low-medium.
- **Uncertainty basis:** DESIGN.

### P06-A8-authority-boundary-C13 — The competent null holds for live actuation, OT and OQ, and fails elsewhere
- **Type:** deductive.
- **Where the null holds, with no pipeline additions:**
  - **Live physical actuation.** INV-011, the token and NONGOAL-002 cover it.
  - **OT security.** TSA's directive outcomes (R11) are obligations of the operator. A system with no write conduit
    and outbound-only ingest (MP L6997–6999) adds no path from IT into OT. I did not read the current directive
    text.
  - **OQ feasibility of prepared work.** The analogue of G-MUST-3 refuses with "infeasible-OQ" (R4 L590–591).
- **Where the null fails:**
  - sim authority and its wording (C2, C3);
  - the lawful-deviation constraint class (C7);
  - the regulatory basis of calculations (C6);
  - Standards of Conduct function walls and what they mean for single-agent autonomy (C8);
  - the legal-limit knowledge-state refusal (C5, partly covered by mining's precedent);
  - world taint (C12, partly covered).
- **Conclusion:** the competent null ("the mining/FSS plane model already resolves every boundary case") is refuted
  for at least four boundary cases: C2/C3, C6, C7 and C8.
- **Evidence:** as cited in each claim.
- **Materiality:** it frames the downstream chapters: what to transplant verbatim and what to add.
- **Uncertainty basis:** depends on the claims above.

## NULL OR BLOCKED RESULT

Not applicable. As C13 records, the competent null holds only for live actuation, OT and OQ.
