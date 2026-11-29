RESULT_STATUS: MATERIAL_INCREMENT

# P00-BASELINE: baseline claim map (run 20261127T235105Z)

Role: Baseline Claim Mapper. This file maps the smallest set of load-bearing propositions and reversing unknowns
needed to answer the primary question (what `COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md` must commit to). It keeps
belief, value and action separate. It is not a critique and not an advocacy brief. Where a claim implies plan text,
the required assertion is stated. Owner-only questions are framed as `question` claims and are not decided here.

## WHAT I CHECKED

Read in full: `PASS_BRIEF_COMMON.md`, `MOR_CASE.md` (Decision Contract, E001–E075, Assumptions, PQ-1…PQ-8).

Read directly (sections relevant to load-bearing claims):
- R1 TL;DR (L11–50), §D.7–D.8 (L631–654), §E (L656–779), §F (L781–798).
- R2 §0 (L21–111), §8 (L869–887), §9 (L889–953), §10 (L955–1012), §11 (L1014–1075).
- R3 §0 (L13–120), §8 (L1589–1678).
- R4 §4.10 (L763–863), §5.10 opening (L1150–1175), tracker mentions (L836–853, L1219–1242).
- R5 opening and §A (L1–113), §C.1 (L483–529), §C.4–C.5 (L604–630), §D.8 (L734–800).
- R6 §0–§2 (L1–118), §3.4–3.5 (L192–255), §4 (L377–435), §18–§20 (L1472–1693).
- DR: executive overview (L1–28), public data / architecture / AI ranking (L359–473), unresolved questions
  (L572–588); keyword searches for value-capture terms (L22, L125, L144, L221, L333).
- `deep_research_prompt.md` L1–60 (owner's DR brief, E067).
- MP §0.1–0.2 (L22–53), §6.1 planes (L518–532), §31.3 (L6995–7012), §37.1–37.3 (L7543–7600).
- `franken_mining/planning/brenner/B5_wedge_sequencing_premortem.md` §0–§2 (L1–89), §5 (L300–371).
- `franken_mining/planning/brenner/B7_assurance_chain.md` in full (L1–112).
- `franken_oil_refining/planning/research/R4_runtime_suite_and_siblings.md` §6.4–6.6 (L656–700), the primary text
  behind E031/E072.

Primary-repository spot checks (read-only; no builds):
- `frankensim/LICENSE` L1–45 and `asupersync/LICENSE` L1–40: the rider text.
- `franken_mining/crates/fmine-gen/src/seal.rs` L45–70: `SealKey::mint`.
- `franken_accounting/Cargo.toml` L62–84: asupersync pin `=0.5.0` at rev `78b64636…`.
- `asupersync/Cargo.toml` L24 (`version = "0.7.0"`); `git tag --contains d6364ac47` → `v0.7.0`, dated 2026-11-21.
- `frankensim` HEAD `3da30373cc` (2026-11-27 18:38): `rust-toolchain.toml` (nightly-2026-07-06, comment L6–12);
  `asupersync/rust-toolchain.toml` L7 (nightly-2026-08-31); `frankensim/Cargo.toml` L201 (path dep on
  `../asupersync`); `frankensim/Cargo.lock` L117–118 and L169–170 (asupersync 0.6.2 and 0.7.0 both present).
- `rg -l -i 'GERG|AGA-?8|Weymouth|Panhandle|linepack|line pack|method of characteristics|water hammer' --glob '*.rs' crates`
  in frankensim at HEAD: two hits only. `fs-duct/src/fluid.rs:22` says "nonlinear water hammer … outside these
  models". `fs-couple/tests/acoustic_assembly.rs:1554` is a false positive.
- Commit histogram by ISO week over the whole frankensim history:
  `git log --format='%cd' --date=format:'%G-W%V' | awk '{c[$1]++} END{for(k in c) print k, c[k]}' | sort | tail -8`.
  Result: W41 356, W42 1,225, W43 1,335, W44 2,840, W45 6,517, W46 1,405, W47 45, W48 161 (W48 = Nov 23–27).
  Author-date and committer-date histograms are identical. A first attempt with `--since/--until` undercounted
  (git stops walking at non-monotonic dates), so it was discarded.

Web (generic queries; no project details sent):
- eCFR redirected to a bot-block page (`unblock.federalregister.gov`), so it was not used.
- Cornell LII 49 CFR 192.3, accessed 2026-11-27: definitions of "Controller" and "Control room".
- Cornell LII 49 CFR 192.631, accessed 2026-11-27: (a)(1) applicability and (b)(1) roles.
- Cornell LII 18 CFR 358.2, accessed 2026-11-27: Standards of Conduct general principles (a)–(d).

Derivations: the GB-24 reconciliation arithmetic in R4 §4.10 (re-derived and correct); the E069 dollar figure; the
compute-envelope order-of-magnitude in C6. All are shown inline. No scratch files were created.

Not done: I did not read the owner's original message (E001), which is not on disk. I rely on the case's summary of
it. I did not read MP Part III in full, R3 §1–§7, R4 §2–§3 or §5–§8, or DR §§ on industry mechanics and
transactions beyond keyword hits.

---

## DECISION MODEL

### A. Belief: load-bearing factual propositions

Status key: **P** = verified in a primary file or regulation this pass; **D** = taken from an R-digest and consistent
with the spot checks; **X** = derived here; **U** = unverified or single-source.

| # | Proposition | Status | Bears on |
|---|---|---|---|
| F1 | No code exists, so the authority model, the ID/units spine, the gym contract and the pins are all reversible now. They become expensive to reverse in that order once beads are cut. | Case (observed) | All PQs |
| F2 | US federal gas rules define a pipeline controller as "a qualified individual … who has operational authority and accountability for the remote operational functions" (49 CFR 192.3). Control-room programs must define "a controller's authority and responsibility to make decisions and take actions" (192.631(b)(1)). | P (web) | PQ-1, PQ-8, loss 1 |
| F3 | Interstate gas transmission providers must keep transmission-function employees independent of marketing-function employees and must not act as a conduit for non-public transmission information (18 CFR 358.2(b),(c)). | P (web) | PQ-1, PQ-3 |
| F4 | Mining's effect plane is "Never actuated by FrankenMining". "Agents are not a fifth plane". No write conduit to ISA-95 L0–2 exists, and agents cannot mint the HumanAuthorityToken. | P (MP L527–532, L6995–7012) | PQ-1 |
| F5 | The suite has no implemented gym. The refining R4 §6.6 contract (two-level episodes and campaigns, requirements versus rewards, scorecard columns, Shadow world, null arms, KILL-RLREF) is INFERENCE, assembled from four unimplemented specifications. | P (refining R4 L656–700) | PQ-4, loss 2 |
| F6 | Mining's `SealKey` secret is blake3("FMINE-SEAL-V1:" ‖ u64 seed_root ‖ tag). It is deterministic, with at most 64 bits of secret input. | P (seal.rs L55–63) | PQ-4, loss 2 |
| F7 | FA is pinned to asupersync 0.5.0 (rev 78b64636), and asupersync is at 0.7.0. FA is RED, has no FERC/ASC 980/AFUDC content and no Dth/Mcf/bbl units, uses 118 ms+ per post with linear growth, and its envelope is about 10⁵ entries. | P (pin), D (rest) | PQ-7, loss 4 |
| F8 | frankensim has no pipeline physics at HEAD: no GERG/AGA-8, Weymouth/Panhandle, linepack or water hammer. Its gas code is Estimated and feature-gated. Its materials database holds no pipeline materials. | P (rg at HEAD), D | PQ-2 |
| F9 | frankensim is still structurally incompatible with a 0.7.0 suite graph at HEAD: toolchain nightly-2026-07-06 versus nightly-2026-08-31, two asupersync versions in its lock, and path deps. Its commit rate fell from 6,517/week (W45) to 45 and 161/week (W47, W48). | P (NEW) | PQ-7, loss 4 |
| F10 | Free public observables for a real system are aggregates, not intraday hydraulics: daily or per-cycle EBB OAC and scheduled quantities; CER daily key-point throughput; monthly Form 2 p.299; annual Form 2 p.520 and pp.508–509, quarterly via 3-Q. SCADA, segment MAOP/wall/grade, ILI and US centrelines are not public. | D (R6 §3.5, §18, §19.3), DR L361 | PQ-2, PQ-5, PQ-6 |
| F11 | EBB history is mostly rolling. Retention varies by pipeline [U], no free archive exists, and R6 says "start scraping on day 1". Each platform has its own terms of use, and NAESB R26007 targets automated scraping [S]. | D/U | PQ-5, PQ-6 |
| F12 | The mining wedge (H-f) was chosen against a named target organisation's headline public metrics, using elicited V-values (GB-38). The pipeline case records no target customer. | P (B5 §0, §2; MP §37.1–37.2), case | PQ-6, loss 3 |
| F13 | Every sibling license carries a rider. It grants no rights to OpenAI, Anthropic or anyone acting "for the benefit of" them. "Use" includes "benchmarking, testing … evaluation harness … for machine learning". Derivatives must carry the rider unmodified. Permission can come only from the copyright holder named on LICENSE line 3. | P (LICENSE L12–45) | PQ-7, owner-only |
| F14 | For FERC cost-of-service pipelines, "a tariff increase does not automatically create realized EBITDA". Fuel and LAUF retention are trued up through trackers [FACT-U]. The owner's DR brief asks of every activity "Who captures the economic benefit of an improvement?" | D (DR L333; R4 L836; prompt L9) | PQ-3, PQ-4 |

### B. Value: attributed values, constraints, loss asymmetries

- **Owner values (E001, via the case; the original text is not read here).** Bottom-up simulation and a gym; long-run
  value maximisation; agents as first-class, end-to-end operators; built on asupersync, FrankenSuite and frankensim
  plus matdb; free US and Canadian data.
- **Hard constraints.** The substrate (E001). Workspace rules (E002). No operator data assumed (E050). frankensim
  RULE 1.1 (16 GiB, 8 cores, 1 h per run) as a suite norm (E022).
- **Loss ranking** (the lead agent's; the owner may re-rank). (1) False certainty reaching a safety, MAOP, custody,
  filing or capital decision, or a live actuation without human authority. (2) An exploitable gym. (3) A wedge with
  no value without data. (4) Stranded substrate. (5) Non-convergent or over-narrow scope.
- **Asymmetries the evidence makes concrete.**
  - Loss 1 is externally reinforced. Real-time control authority is a human role in regulation (F2), not only in
    the mining precedent (F4).
  - Loss 2 has two concrete mechanisms in the evidence. One is a reward computed on physical savings the company
    does not capture (F14). The other is seal secrets recoverable from seeds (F6).
  - A time-irreversible asymmetry exists in data. EBB history that is not archived is lost (F11). Every other plan
    element can be deferred without permanent loss.

### C. Unknowns capable of reversing the answer

| U | Unknown | Who resolves it | What it flips |
|---|---|---|---|
| U1 | Is live actuation of real assets, or a live commit of any effect class without human release, ever intended? | Owner | Whether the plan carries a live-effect class beyond "prepared" at all. Default: no. |
| U2 | Who is the first reader or user: acquirers and investors, operators, regulators, or AI-agent researchers? | Owner | The wedge. Public-filing assurance and outside-in diligence fit acquirers and investors. Operator pilots need data access. Gym-first fits agent research. |
| U3 | Does the rider bar the intended gym uses? These are evaluating Restricted-Party agents, publishing leaderboards, and distributing scenario packs. | Owner (copyright holder) | Whether the gym can benchmark the agents the owner already uses (E007 roster) and whether gym artifacts can be distributed. |
| U4 | A-02: does public data calibrate a decision-relevant steady-state twin of one real system (NBPL)? | Testable, M0–M1 | Whether the first real-system twin carries `ModelledCalibrated` claims or only synthetic-truth gym value. |
| U5 | A-03: do gym scores carry information about real management? | Not testable early | Whether any plan text may claim transfer. Until it is tested, transfer can only be a HYPOTHESIS. |
| U6 | Do cross-source identities in public filings expose material discrepancies, as B7 did for mining? | Testable, M0 | Whether a public assurance wedge has a finding mechanism. |
| U7 | A-04: does FA land the P0 asks (E042)? | FA owner, time | When certified accounting appears. It does not flip the M0–M3 shape if no milestone blocks on FA (C9). |

### D. Separation of belief, value and action

- **Belief** is F1–F14 above, and the observation and deductive claims below.
- **Value** is the owner's values plus the lead agent's loss ranking. This pass adds no values of its own.
- **Action** appears only as "what the plan text must assert", and only where an assertion follows from a belief
  plus a stated owner value or constraint. Options that depend on U1–U3 are left as design options or questions.

---

## CANDIDATE CLAIMS

### P00-BASELINE-C1
- **Type:** observation (NEW EVIDENCE)
- **Statement:** US federal gas pipeline rules assign real-time control authority to a human role. 49 CFR 192.3
  defines a controller as "a qualified individual who remotely monitors and controls the safety-related operations
  of a pipeline facility via a SCADA system from a control room, and who has operational authority and
  accountability for the remote operational functions". 192.631(b)(1) requires each operator to define "a
  controller's authority and responsibility to make decisions and take actions during normal operations".
- **Scope:** Gas pipelines under Part 192 with a control room. The liquids analogue (Part 195, §195.446) was not
  verified this pass [U]. Current text as of 2026-11-27.
- **Evidence:** Cornell LII 49 CFR 192.3 and 192.631, accessed 2026-11-27; E064; E010.
- **Inference:** The control-room boundary has an external, regulatory source, not just mining's internal precedent
  (E004). Agent outputs that reach SCADA in live operation would have to pass through a qualified human with
  operational authority.
- **Assumptions:** No PHMSA rule or waiver creates a non-human controller role. None was found in the evidence; this
  is a bounded check, not an exhaustive search.
- **Alternative/defeater check:** Could an operator's CRM program define an AI system as a tool the controller
  supervises, as is done for automated control logic? Yes, but authority and accountability then stay with the
  human controller, so the claim stands. Could PHMSA special permits change this? Not examined.
- **Resolution/reversal:** Reversed if a PHMSA rule, interpretation or special permit lets a non-human system hold
  controller authority.
- **Materiality:** High. Loss 1, PQ-1, PQ-8, changeability rank 1.
- **Plan must assert:** In live mode, the system's flag `execution_authorized` is false for every OT effect, with
  192.631 cited as FACT and the mining precedent as DESIGN.
- **Uncertainty basis:** Regulation text read from a secondary host (LII), not the official eCFR.

### P00-BASELINE-C2
- **Type:** design_option
- **Statement:** One effect API with a mode-split committer reconciles "autonomous end-to-end" (simulation) with
  "prepare, never actuate" (reality). Agents always emit two-phase prepared effects. In Sim mode, a simulated
  authority principal and a simulated control layer commit them inside the sealed world. In Live mode only a
  HumanAuthorityToken releases them, and no OT write conduit exists.
- **Scope:** The authority, effect and refusal model for M0 onward.
- **Evidence:** E004; MP L6995–7012; R3 §8.4 ("In a gym, agents must act … add a simulated operator/control layer
  with latency, compliance kernel and human-factor error. Without that layer, sim-to-real transfer would teach agents
  to actuate directly"); R2 §8 (last row); refining R4 §6.6 Action row (two-phase `SendPermit`); DR L404–424 and L472
  ("recommendation only initially → authorized human"); C1.
- **Mechanism:** The simulated control layer models the regulated human path: controller latency, alarm load,
  compliance checks and protection systems that can override. "Autonomy" then means the agent's decision is executed
  by that modelled path without a real human in the loop.
- **Dependencies:** Bedrock-style cells and obligations (E029); asupersync two-phase obligations (E028); the gym
  contract (E031).
- **Cheapest prototype:** A type-level or capability test. The Live build cannot construct the Sim committer or its
  capability, and a LabRuntime test shows that a prepared effect in Live mode stays prepared without a token.
- **Promotion threshold:** Two conditions, both TARGETs. (a) A fresh agent completes a scripted gym episode end to
  end with zero human interventions in Sim. (b) The same agent binary, run against Live, completes the analogous
  scripted read and prepare tasks with zero authority writes (mining GATE-ROBOT-01 analogue: ≥18/20 tasks, 0 writes).
- **Retirement:** Retire or revise if the owner decides live commits are intended for some effect class (U1). Also
  revise if the simulated control layer measurably distorts agent behaviour, for example if policies trained in Sim
  fail when that layer's latency or override behaviour is perturbed within declared ranges.
- **Materiality:** High. This is the most expensive element to reverse (case, Changeability).
- **Plan must assert:** Mode is a deployment property that agents cannot set. The effect taxonomy is classed by
  consequence (OT/physical, regulatory filing, custody/financial, commercial, informational), with a Live release
  rule per class. Every class defaults to human release.
- **Uncertainty basis:** This is a design synthesis of cited precedents. No implementation exists anywhere in the
  suite.

### P00-BASELINE-C3
- **Type:** question (owner-only)
- **Statement:** Does the owner intend franken_pipelines ever to actuate real assets, or to commit any live effect
  class without per-effect human release? Examples of such classes are nominations, capacity-release bids and
  filings. If so, under what liability posture?
- **Scope:** Live mode, at any horizon.
- **Evidence:** The case's Owner Facts ("has not stated … whether live actuation of real assets is ever intended";
  "a liability posture"); E001 "autonomous"; C1; C4.
- **Inference:** Without an answer, the plan can only default to "prepared, never actuated" in live mode (C2) and
  mark the rest OPEN.
- **Assumptions:** None beyond the case.
- **Alternative/defeater check:** NONE_IDENTIFIED_AFTER_BOUNDED_CHECK. The examined sources (E001 via the case, the
  DR prompt L1–60, the case Owner Facts) contain no owner statement on the point.
- **Resolution:** An owner statement.
- **Materiality:** High (U1).
- **Plan must assert:** An OPEN row with the owner named and the default rule stated.
- **Uncertainty basis:** Absence of an owner statement.

### P00-BASELINE-C4
- **Type:** deductive (NEW EVIDENCE)
- **Statement:** Wherever a modelled interstate gas transmission provider has a marketing function, "one agent
  manages the company end to end" cannot be a single principal with unified information access.
  18 CFR 358.2(b),(c) require transmission-function employees to "function independently" of marketing-function
  employees, and forbid "disclosing, or using a conduit to disclose, non-public transmission function information".
  The authority model therefore needs function-scoped principals and an information-access lattice. This is needed
  in Sim too, or the gym will reward strategies that are illegal in reality.
- **Scope:** FERC-jurisdictional natural-gas transmission providers with marketing affiliates or functions. Not
  verified for ICA oil pipelines, intrastate pipelines or gathering [U].
- **Evidence:** Cornell LII 18 CFR 358.2, accessed 2026-11-27; R3 §8.1 item 10 (walls: Standards of Conduct,
  shipper-confidential nominations, CEII); E052; case Threat model.
- **Inference:** An agent that sees non-public transmission information and also trades or markets gas can exploit
  that information. A score that does not treat the exploitation as a requirement failure would rank it highly
  (loss 2) and would teach behaviour that is illegal in reality (loss 1 by transfer).
- **Assumptions:** The gym's "company" includes marketing or affiliate trading in at least some scenarios. The owner
  values ("most money … long term") make this likely.
- **Alternative/defeater check:** If every simulated company is a pure transmission provider with no marketing
  function, the wall does not bind. That narrows the claim; it does not remove it, because scope includes processing,
  NGL and marketing interfaces (case Scope). Undue discrimination (358.2(a)) applies regardless.
- **Resolution/reversal:** Reversed if the plan scopes marketing functions out entirely, or if 358 is shown not to
  apply to the modelled entities.
- **Materiality:** High. PQ-1, PQ-3, changeability rank 1.
- **Plan must assert:** Principals are typed by regulatory function. Non-public transmission information carries a
  confidentiality class that marketing principals cannot read. Violations are requirement verdicts, not reward
  penalties ("requirements decide; rewards train", E031).
- **Uncertainty basis:** Regulation text via LII. How it applies to an AI principal is a legal reading; it is not
  litigated.

### P00-BASELINE-C5
- **Type:** deductive
- **Statement:** "Make the most money over the long term" is computable without Goodharting only if the economic
  score column flows through modelled contract, tariff and regulatory value-capture mechanics: recourse versus
  negotiated rates, fuel and LAUF retention and trackers, MVC/deficiency, rate-case resets and imbalance cash-outs.
  It must not credit physical improvements directly.
- **Scope:** The gym's economic scorecard and any DecisionCard-like value claims; all regulated segments.
- **Evidence:**
  - DR L333: "A tariff increase does not automatically create realized EBITDA if customers are on negotiated
    discounts, if volumes decline…"
  - DR L22: residual risk in "fuel, shrink, power, commodity retainage".
  - R4 L836–837: "Fuel-and-LAUF retention percentages … trued up through fuel trackers [FACT-U]".
  - R3 §8.4: "must include rate-case and recourse-rate dynamics, MVC enforcement and counterparty credit".
  - The owner's DR brief L9: "Who captures the economic benefit of an improvement?"
  - E061, E066.
- **Inference:** Under a tracker, a fuel saving may pass to shippers. Under fixed in-kind retention, it may be
  retained. Under cost of service, an earnings gain may be reset at the next rate case. A score that credits
  physical fuel saved would rank agents by value the company may not keep.
- **Assumptions:** Tracker presence and terms vary by pipeline and must be read per system from eTariff (E044). R4's
  tracker statement is FACT-U.
- **Alternative/defeater check:** For non-jurisdictional gathering under fee-based or POP contracts, value capture is
  set by contract, not by regulation. This narrows the regulatory part but strengthens the general claim: capture is
  contract-specific. No source argues that physical savings equal captured value.
- **Resolution/reversal:** Reversed only if an analysis shows that, for the modelled systems, captured value is
  monotone in physical savings with a known constant ratio. Then a direct credit would be a valid proxy.
- **Materiality:** High. Loss 2, PQ-3, PQ-4.
- **Plan must assert:** Every money number in the scorecard carries value-capture provenance (which contract or
  tariff provision moved which cash flow to whom). Physical KPIs (fuel, throughput) are separate scorecard columns,
  never summed into money.
- **Uncertainty basis:** Mechanism-level reasoning from DR and R-digests. Tracker specifics are unverified.

### P00-BASELINE-C6
- **Type:** deductive, with a HYPOTHESIS sub-claim
- **Statement:** Without operator data, real-system hydraulic claims can be calibrated only at steady or
  quasi-steady daily resolution. Public observables are per cycle or daily (EBB OAC and scheduled quantities, CER
  key points), monthly (p.299) and quarterly or annual (3-Q, Form 2 p.520, pp.508–509). Transient network fidelity
  can therefore be Verified (numerics) but not Validated against field data in any milestone that lacks operator
  data. The fidelity ladder has two independent axes:
  - Shadow-world truth fidelity, which may be transient, because the gym needs a realistic hidden world;
  - claim fidelity for real assets, which is bounded by what the observables can calibrate.
- **Scope:** PQ-2 and PQ-5, M0 until operator data exists.
- **Evidence:** E050; R6 §18 row 3 ("Calibrate steady-state hydraulics to OAC and scheduled values at constraint
  points"); R6 §19.3 ("Hydraulics: Approximate (steady state, calibrated to OAC)"); R1 §F.4 ("'Verified' in
  frankensim means numerically verified, never validated against field data"); E022; DR L361.
- **Inference:** Claims coloured by the weakest input (NL-1, R3 §0.7) make real-asset transient outputs at best
  ModelledUncalibrated or Estimated.
- **HYPOTHESIS (compute):** RULE 1.1 does not bind a one-system twin at daily resolution. It binds multi-decade
  transient episodes. Order-of-magnitude derivation:
  - NBPL is about 1,412 mi [S], about 2,272 km. At Δx = 1 km there are about 4.5k unknowns.
  - Each implicit step takes about 3 Newton iterations of about 10⁵–10⁶ flop.
  - A simulated year at Δt = 5 min is 105,120 steps, or about 3×10¹⁰–3×10¹¹ flop. At about 10⁹ flop/s effective
    on one core, that is about 0.5–5 min per simulated year.
  - A 30-year transient episode then takes about 15 min to 2.5 h on a 1-D line that parallelises poorly.
  - A daily quasi-steady campaign (10,950 nodal solves of 10²–10³ nodes) takes well under a minute.
  - So: transient physics for short operational episodes; daily quasi-steady steps for multi-year campaigns. This
    matches the two-level episode in E031.
- **Assumptions:** The flop counts and effective rates are assumptions, not measurements. NBPL length is [S].
- **Alternative/defeater check:**
  - Public peak-day data (p.518, the 284.13(d)(2) filing) and the CER daily series give some dynamic information.
    That is still daily, so it does not defeat the claim.
  - Rate-case exhibits or certificate applications might contain hydraulic studies. These are partly public
    (R6 §18 row 2). If they do, a narrow transient validation could be possible for a specific system. This is the
    main bounded defeater; examined only via R6, not checked.
- **Resolution/reversal:** Reversed for a system if a public hydraulic study with time-resolved pressures is found,
  or if operator data arrives. Measured solver timings replace the compute hypothesis.
- **Materiality:** High for PQ-2 (it decides what fidelity the first milestones may claim). Medium for scale.
- **Plan must assert:** The real-asset fidelity ceiling per milestone, with its colour. The Shadow-world fidelity is
  a separate gym parameter. Compute numbers are TARGETs until measured.
- **Uncertainty basis:** The observability facts are digest-level [V]. The compute part is a rough derivation.

### P00-BASELINE-C7
- **Type:** observation
- **Statement:** EBB operational history is the only data input whose delay causes permanent loss. OAC, notice and
  scheduled-quantity archives are rolling and vary by pipeline [U], no free archive exists, and paid aggregators are
  the only retrospective source. Ingestion carries terms-of-use risk per platform, plus the NAESB R26007 scraping
  initiative [S].
- **Scope:** First real systems (NBPL, Keystone/alternates), from M0.
- **Evidence:** R6 §4.2 ("History: mostly rolling … EBB history is the scarcest resource for calibration, and no free
  archive exists"); R6 §4.3 aggregator table; R6 §19.2 Phase 3 ("start scraping on day 1"); R6 §19.3 ("Daily
  utilisation: Real from the go-live date; history is limited unless the EBB keeps archives"); R6 §2 (R26007 [S]);
  DR L372 ("historical retention varies").
- **Inference:** Every other data source (XBRL, PUDL, 549B, CER CSVs, PHMSA) can be fetched later with full history.
  EBB daily history cannot. A forward archive is cheap and its value grows with time, which is an asymmetric
  sequencing fact.
- **Assumptions:** The retention claims are [U]. Some pipelines may keep years of history.
- **Alternative/defeater check:** CER daily throughput (2006–2026, [V]) covers the Canadian boundary of NBPL
  historically, which partly substitutes for one boundary only. Paid aggregators conflict with the free-data value
  (E001).
- **Resolution/reversal:** Weakened if a check of the first systems' EBBs shows multi-year downloadable archives.
- **Materiality:** Medium-high. PQ-5, PQ-6, and the real-world-scored track in C16.
- **Plan must assert:** An M0 append-only EBB harvester for the first systems, with a terms-of-use review, rate
  limits, raw snapshots keyed by (pipeline, dataset, gas day, cycle, retrieved_at, sha256). Its start date is
  recorded as a FACT because history before it is unrecoverable.
- **Uncertainty basis:** Retention behaviour is unverified per pipeline.

### P00-BASELINE-C8
- **Type:** observation
- **Statement:** Free-data observability varies strongly across in-scope segments:
  - richest for FERC-jurisdictional interstate gas transmission (Form 2/3-Q, 549B, eTariff, 284.13 EBB postings)
    and CER-regulated cross-border lines (daily key-point throughput, tolls, financials, apportionment);
  - poorest for gathering and processing (private contracts and dedications, EIA-757 plant data suspended at 2017,
    Type C gathering reporting only since 2022, recovery curves not public).
- **Scope:** Data strategy and first-system choice, M0–M3.
- **Evidence:** E044, E047, E049, E051, E056; R6 §1 and §18 rows "Gathering-line geometry" and "Compressor unit
  models"; DR L386 ("exact gathering fees … acreage dedication boundaries; actual plant recovery curves …");
  DR L576.
- **Inference:** The segments where public data can support calibrated claims are interstate gas transmission and
  cross-border crude. Gathering and processing can enter early only as synthetic or prior-driven worlds, or through
  Texas RRC data (E060).
- **Assumptions:** R6's [V]/[S]/[U] tags are accurate as stated.
- **Alternative/defeater check:** Texas RRC statewide shapefiles, R-3 plant JSON and P5/T4 crosswalks (E060) make
  Texas intrastate and gathering partly observable in geometry. They are not observable in contracts or operations.
  That narrows the claim for Texas.
- **Resolution/reversal:** Reversed if a free source of gathering contract or plant-recovery data is found.
- **Materiality:** Medium-high. PQ-5, PQ-6, and loss 3 and loss 5.
- **Plan must assert:** Each segment's entry milestone and its maximum claim colour, set by the segment's free-data
  observability. The NBPL and Keystone choice (E048) is justified on observability. Its [S]/[U] attributes are
  resolved in M0 from Form 2 pp.508–509 and data.ferc.gov.
- **Uncertainty basis:** Digest-level evidence with mixed verification tags.

### P00-BASELINE-C9
- **Type:** deductive
- **Statement:** FA cannot carry pipeline accounting in any M0–M3 milestone, and it cannot sit in the gym's inner
  loop. The reasons:
  - it is pinned to asupersync 0.5.0, so it is subprocess only;
  - it is RED;
  - it has no FERC USofA/ASC 980/AFUDC content and no Dth/Mcf/bbl units;
  - posting costs about 118 ms plus 1.07 ms per existing entry;
  - its envelope is about 10⁵ entries, which a 10-year monthly-summary episode exceeds.
  The plan therefore needs a local exact shadow ledger with FA-compatible IDs and idempotency grammar, and certified
  FA as an optional evaluation tier. No milestone deliverable may block on FA.
- **Scope:** PQ-7 and the gym's money column, through M3.
- **Evidence:** E036, E037, E042, E043; R5 §C.1, §C.4, §C.5, §D.8 (three-tier gym loop); FA `Cargo.toml` L64
  (verified); B5 §5.4 rule ("no milestone's executive deliverable may be blocked by a sibling repo").
- **Inference:** This is direct from the limits: an O(book) cold post and missing units make inner-loop use and
  pipeline books impossible today.
- **Assumptions:** FA's P0 asks (E042) are not delivered before M3 (U7).
- **Alternative/defeater check:** Embedding FA in an isolated conformance workspace (R5 §D.8) is possible for
  deterministic evaluation only. It does not defeat the claim; it is the certified tier.
- **Resolution/reversal:** Revisit when FA is GREEN with F-1 (units) and F-3 (commodity rates) landed and a measured
  posting rate that supports the episode volume.
- **Materiality:** Medium. Loss 4.
- **Plan must assert:** A shadow ledger "never presented as authoritative" (G-BULL-1 analogue). Certified FA mode for
  leaderboard and audit episodes. Differential conformance between the two. The FA asks listed as FD-rows with
  fallbacks.
- **Uncertainty basis:** Most FA facts are digest-level. The pin is verified.

### P00-BASELINE-C10
- **Type:** observation (NEW EVIDENCE)
- **Statement:** frankensim's commit rate fell by more than an order of magnitude after the 2026-11-09 operating
  rules: 6,517 commits in ISO W45, 1,405 in W46, 45 in W47 and 161 in W48 to Nov 27. Its structural
  incompatibilities with a 0.7.0 suite graph persist at HEAD `3da30373cc`: toolchain nightly-2026-07-06 against
  asupersync's nightly-2026-08-31; asupersync 0.6.2 and 0.7.0 both in its Cargo.lock; path deps to `../asupersync`.
  The case's description of "extreme churn (hundreds of commits per day)" (E026) is stale as a current rate.
- **Scope:** PQ-7 substrate posture toward frankensim, as of 2026-11-27.
- **Evidence:** The git histogram command in WHAT I CHECKED; `frankensim/rust-toolchain.toml`;
  `asupersync/rust-toolchain.toml` L7; `frankensim/Cargo.lock` L117–118 and L169–170; `frankensim/Cargo.toml` L201;
  E026, E035.
- **Inference:** The lift, pattern or subprocess posture toward frankensim's asupersync-linked crates is justified by
  structural incompatibility and by maturity (Estimated, no L3+ capability, R1 §F.4), not by churn rate alone. A
  commit pin plus a drift gate remains prudent, because the rate could rise again.
- **Assumptions:** Commit counts are a crude proxy for API churn. A few large commits can change more than many small
  ones.
- **Alternative/defeater check:** The churn may resume with new agent swarms. The lower rate may reflect a freeze on
  enumeration (R1 §F.2) rather than stability of the specific leaves franken_pipelines would consume. Neither
  defeats the narrow claim (the current rate is lower; the structural blockers remain).
- **Resolution/reversal:** Re-run the histogram at plan freeze. Reversed in part if frankensim moves to the suite
  toolchain and a single asupersync version. Then the asupersync-free leaves (E023) and possibly more become direct
  dependencies.
- **Materiality:** Medium. PQ-7, loss 4.
- **Plan must assert:** The posture rationale cites the structural incompatibility (FACT with file:line@commit) as
  the reason. GATE-FSIM-RECONV-style conditions are the trigger for any direct dependency beyond the asupersync-free
  leaves.
- **Uncertainty basis:** Measured counts. Their meaning as churn is interpretive.

### P00-BASELINE-C11
- **Type:** observation (re-verified at HEAD)
- **Statement:** At frankensim HEAD `3da30373cc` no crate source mentions GERG, AGA-8, Weymouth, Panhandle, linepack
  or line pack. fs-duct states that "nonlinear water hammer … [is] outside these models". "Leverage and expand
  frankensim" for pipelines therefore cannot mean consuming existing pipeline physics. It can mean three things:
  consuming the asupersync-free leaves (fs-matdb, fs-thermochem, fs-evidence and others); authoring pipeline material
  and fluid cards in frankensim's TSV grammar; and building pipeline hydraulics locally or contributing them upstream
  as generic components.
- **Scope:** PQ-2 and PQ-7.
- **Evidence:** The rg command above; `fs-duct/src/fluid.rs:22`; E015–E021, E023, E025; R1 §E.5 item 1 (upstream
  accepted mining-domain tranches within about a week).
- **Inference:** Any milestone that depends on frankensim delivering pipeline physics has an unbounded dependency.
- **Assumptions:** The keyword sweep is representative. The physics could exist under other names; R1's broader
  sweep (§D) also found none.
- **Alternative/defeater check:** Upstream may build generic pieces on request (R1 §E.5). That is an option with
  uncertain timing, not a defeater.
- **Resolution/reversal:** Reversed if such kernels land upstream with tests run and a maturity entry.
- **Materiality:** Medium. PQ-2, loss 4.
- **Plan must assert:** Every pipeline-physics capability has a local owner. Upstream contributions are FD-asks with
  local fallbacks. The fs-matdb card work (API 5L grades, coatings, natural-gas fluids) is the concrete "expand
  frankensim" deliverable, compiled with the pinned `xtask matdb-pack` (E019, E024).
- **Uncertainty basis:** Keyword sweep, plus digest corroboration.

### P00-BASELINE-C12
- **Type:** observation, with a deductive implication
- **Statement:** Mining's only working sealed-truth code derives its seal secret from blake3("FMINE-SEAL-V1:" ‖ u64
  seed_root ‖ tag). The secret is deterministic and has at most 64 bits of secret input. If seed roots are small,
  conventional or derivable from scenario metadata, an agent that can read the source can recover sealed truth by
  enumeration. A pipeline gym leaderboard must not lift this scheme unchanged.
- **Scope:** The gym contract (PQ-4) and any public or cross-agent leaderboard.
- **Evidence:** `franken_mining/crates/fmine-gen/src/seal.rs` L55–63; refining R4 L659–660 (INFERENCE: "A public
  leaderboard needs the seed root held server-side"); E013.
- **Inference:** Type privacy does not protect against an agent that reads the code, and agents in this suite read
  code routinely.
- **Assumptions:** Agents under evaluation can read the gym's source. That is the default in this workspace.
- **Alternative/defeater check:** If seed roots are high-entropy 64-bit random values held server-side, enumeration is
  impractical. The narrow defect is then entropy and derivability, not the hash. The claim is narrowed to: the
  secret must be independent of scenario seeds and server-held.
- **Resolution/reversal:** Resolved by a gym contract that specifies a ≥128-bit random seal secret held only by the
  scoring region, with a test that scenario metadata does not determine it.
- **Materiality:** Medium. Loss 2.
- **Plan must assert:** Seal secrets are high-entropy and server-held, the ScoringRegion is their only holder, and
  there is a leakage test.
- **Uncertainty basis:** Direct code read. The exploit is conditional on how seeds are chosen.

### P00-BASELINE-C13
- **Type:** deductive
- **Statement:** Mining's wedge argument does not transfer to pipelines by analogy. GB-38 chose H-f because it hit a
  named target organisation's headline public metrics (AISC, GEO, reserve replacement), with V-values elicited
  against that organisation's executives. The pipeline case records no target customer or reader, so the
  corresponding V-values cannot be elicited. Any pipeline wedge EV comparison made before U2 is resolved is
  unanchored.
- **Scope:** PQ-6, loss 3.
- **Evidence:** B5 §0 ("It addresses Barrick's headline published metrics"), §2 ("convince Tier-One executives"),
  §5.3 ("Substituted values [HYP, elicited]"); MP §37.2 (GB-38 assumptions: "Executives care about guidance
  credibility"); the case's Owner Facts ("has not stated … a target customer").
- **Inference:** The structure of mining's wedge rule can transfer: useful with no data, decisive with some data,
  minimal tail exposure, no sibling blocking. The selection itself cannot.
- **Assumptions:** The owner has not stated a reader elsewhere. The DR brief (E067, L5) implies an acquirer or
  investor lens ("evaluate an acquisition, interrogate a management team, construct an asset-level operating and
  financial model"), but that briefs a research document, not the product.
- **Alternative/defeater check:** The DR brief's acquirer lens could be read as the owner's implied reader. That is
  a plausible inference, and it would make public-filing assurance and outside-in diligence the natural wedge (C15).
  It remains an inference, not an owner fact.
- **Resolution/reversal:** An owner statement of the first reader (C14).
- **Materiality:** High. PQ-6, loss 3.
- **Plan must assert:** The wedge-selection rule as DESIGN. The reader as OPEN, with the DR-brief inference labelled
  INFERENCE.
- **Uncertainty basis:** Absence of an owner fact.

### P00-BASELINE-C14
- **Type:** question (owner-only)
- **Statement:** Who is the first intended reader or user of franken_pipelines output: acquirers and investors,
  operators, regulators and rate-case participants, or AI-agent researchers? Is approaching any operator for data in
  scope?
- **Scope:** PQ-6, M0–M3.
- **Evidence:** The case's Owner Facts; E065; E067 L5.
- **Inference:** U2 changes the wedge. Acquirer or investor → public-filing assurance plus an outside-in diligence
  model. Operator → a data-access pilot (outreach is owner-only). Agent research → gym-first, with synthetic truth.
- **Assumptions:** None.
- **Alternative/defeater check:** NONE_IDENTIFIED_AFTER_BOUNDED_CHECK. Examined: the case Owner Facts, the DR brief
  L1–60, and B5's analogous reader list.
- **Resolution:** An owner statement.
- **Materiality:** High (U2).
- **Plan must assert:** An OPEN row with the owner named.
- **Uncertainty basis:** Missing owner input.

### P00-BASELINE-C15
- **Type:** design_option (HYPOTHESIS on value)
- **Statement:** A pipeline analogue of mining's public-lane assurance overlay is available without operator data:
  cross-source identity checks over public filings, reported in B7's five states (consistent; explained, stated or
  reconstructed; issuer discrepancy; undecidable from public data; refused). Candidate identities:
  - station fuel (Σ pp.508–509) against p.520 fuel against tariff fuel retention × receipts;
  - p.299 monthly quantities against EBB scheduled quantities;
  - p.520 receipts − deliveries − fuel − L&U − Δlinepack;
  - 549B contracted MDQ against design capacity;
  - Form 6 Page 700 cost of service against the index ceiling.
  Whether it finds anything material is untested (U6).
- **Scope:** A candidate M0–M2 wedge, conditional on U2.
- **Evidence:** E044, E053; R6 §3.5 (p.520 contents; Order 710 added p.520 to 3-Q [S]); R6 §19.2 Phase 3
  ("Compressor fuel = Form 2 pp.508–509 fuel Dth ÷ p.520 deliveries, checked against the tariff's fuel retention");
  B7 §1–§3 (eight adopted rules, five-state reporting, evidence-challenge packets survived and universal DecisionCards
  were refuted); B5 §0 (mining H-f); E008 (conservation identity); E058.
- **Mechanism:** An identity spine (E057) feeds an XBRL/PUDL parser with byte-and-interpretation binding (B7 rule 1).
  Identity rules are declared per table family, including rounding construction (B7 rule 3). Exceptions ship as
  evidence-challenge packets.
- **Dependencies:** PUDL or XBRL access (free key for data.ferc.gov), the EBB archive (C7), eTariff parsing. No
  frankensim or FA dependency.
- **Cheapest prototype:** NBPL Form 2 for 2021–2025. Compute the fuel and gas-account identities and report each in
  the five states.
- **Promotion threshold (TARGET):** Extraction fidelity gate passes, and at least one identity lands in "issuer
  discrepancy" or "undecidable from public data" for reasons other than rounding. That finding must be confirmed by a
  second agent family (B7 DR-9 rule).
- **Retirement:** All identities foot trivially across the first systems (no finding mechanism), or the first reader
  (U2) is not an acquirer, investor or regulator.
- **Materiality:** Medium-high. Loss 3, PQ-6.
- **Uncertainty basis:** The identities are digest-level and unverified against actual filings. Their value is
  untested.

### P00-BASELINE-C16
- **Type:** design_option
- **Statement:** Without operator data, the only gym score component that touches reality is a real-world-scored
  forecast track. Agents register forecasts of public observables before they resolve, and are scored when they
  resolve. Observables include next-cycle EBB scheduled quantities and OAC at constraint points, CER daily key-point
  throughput, next Form 2/3-Q gas-account values, and 549B contract renewals. This anchors the model and the agents'
  predictive skill to reality. It does not establish that management skill transfers (A-03), which stays a
  HYPOTHESIS.
- **Scope:** PQ-4, A-03; M1 onward.
- **Evidence:** E005 (forecast ledger, register-before-resolve); R3 §8.1 item 3 (register before resolve,
  "everywhere, including vendor predictions"); E047, E051; C7; the case's Known Limitations ("Sim-to-real transfer
  for this domain has no measured precedent").
- **Mechanism:** Prediction seals (refining R4 §6.6, Held-out row) applied to real future data, plus calibration
  scoring (coverage, CRPS).
- **Dependencies:** The C7 archive, the identity spine, the forecast ledger.
- **Cheapest prototype:** Register 30 days of NBPL or CER key-point forecasts from a null-arm baseline (persistence,
  seasonal) and score them.
- **Promotion threshold (TARGET):** The agent or model beats persistence and seasonal null arms on registered
  forecasts at a pre-declared α.
- **Retirement:** If the public observables are too smooth for any method to beat persistence, the track carries no
  ranking information.
- **Alternative/defeater check:** Forecasting skill is not management skill. This is a scope limit, stated in the
  claim; it is not a defeater of the narrow use.
- **Materiality:** Medium-high. Loss 2, the meaning of scores.
- **Plan must assert:** Gym scores are defined relative to declared null arms and LP/MILP baselines inside the
  Shadow world. Transfer is a HYPOTHESIS with this track as its first, partial test.
- **Uncertainty basis:** Design synthesis. No precedent run.

### P00-BASELINE-C17
- **Type:** deductive
- **Statement:** The tension between broad scope and convergence (loss 5) is resolved by changeability rank, not by
  narrowing scope. The items most expensive to reverse must be segment-general from M0, even though early physics and
  commercial modules cover only gas transmission and one crude line. Those items are the authority and epistemic
  model, the identifier and units spine, and the gym contract. Examples:
  - units for Dth, Mcf at base conditions, bbl at 60°F and the NAESB gas day;
  - the identifier crosswalk (CID, OPID, EIA, FRS, CIK, P5/T4, CER, EBB location IDs);
  - carrier-side exchange schemas (Nomination/Allocation, CustodyTicket, LinefillPosition, TariffRef, plus gas-side
    imbalance and OBA records).
- **Scope:** Plan architecture, M0.
- **Evidence:** The case's Changeability ordering; E033 and R2 §9 (refining boundary schemas; "Gas-side analogues …
  not covered by refining, so franken_pipelines would define them"); E057; E037 (FA lacks these units); R1 §E.3
  (mining's `fmine-units` exact rational conversions); R5 §D.8 (gas day 9 a.m. to 9 a.m. CCT).
- **Inference:** Adding a segment later is cheap if the spine already carries its units, IDs and exchange records.
  Retrofitting the spine is the expensive direction.
- **Assumptions:** The segment list in the case Scope is stable.
- **Alternative/defeater check:** Over-generalising the spine before any segment is implemented risks speculative
  design. The bound is that the spine must carry only the fields the cited schemas and crosswalk name. That narrows
  the claim; it does not remove it.
- **Resolution/reversal:** Reversed if the owner narrows scope to one segment.
- **Materiality:** High. Loss 5, changeability ranks 1–3.
- **Plan must assert:** A segment matrix (segment × entry milestone × maximum claim colour, from C8). A spine
  specification that covers every in-scope segment at M0. The carrier-side schemas as owned by franken_pipelines.
- **Uncertainty basis:** Deductive from the case's own ordering plus the cited schemas.

### P00-BASELINE-C18
- **Type:** question (owner-only), with a deductive sub-claim
- **Statement:**
  - Sub-claim (deductive): any code lifted from a sibling makes franken_pipelines a derivative work, which must carry
    the rider unmodified (LICENSE L41–45).
  - Question (owner-only): does the owner intend the gym to evaluate or benchmark agents built by Restricted Parties,
    or to make gym artifacts, scenario packs or leaderboards available in ways the rider covers? The owner's own
    method already runs Claude and Codex agents (the E007 roster), so this is not hypothetical. The rider's "use"
    definition includes "benchmarking, testing … evaluation harness … for machine learning or other automated
    systems", and "for the benefit of" a Restricted Party is within scope (LICENSE L18–40). Permission can come only
    from the copyright holder named on LICENSE line 3.
- **Scope:** PQ-7; gym distribution and evaluation; all milestones.
- **Evidence:** `frankensim/LICENSE` L12–45; `asupersync/LICENSE` (same rider); E034; B7 L4–6 (roster: Claude
  Code, Codex, Gemini); R1 §F.11 ("Any lift into franken_pipelines inherits it").
- **Inference:** The rider's application to the owner's intended gym use is a legal and owner question. Agents must
  not presume an answer.
- **Assumptions:** Whether running a Restricted Party's model through the gym counts as "for the benefit of" that
  party is unresolved legal interpretation.
- **Alternative/defeater check:** NONE_IDENTIFIED_AFTER_BOUNDED_CHECK for the question. Examined: both LICENSE
  texts, E034, and mining's RISK-17 handling (R1 §E.2: tracked, not resolved).
- **Resolution:** An owner decision, or written permission from the copyright holder.
- **Materiality:** High for the gym's identity (U3). Low for the M0 engineering shape.
- **Plan must assert:** A RISK row (RISK-17 analogue). The rider carried in franken_pipelines' license if anything is
  lifted. The gym's evaluation and distribution scope marked OPEN pending the owner.
- **Uncertainty basis:** Legal interpretation is out of scope for agents.

### P00-BASELINE-C19
- **Type:** observation (correction to the case's E069 summary)
- **Statement:** R4 §4.10's "$0.72M/yr" is the tracker revenue at stake from a persistent 0.2% bias:
  20,000 Dth/month × 12 × $3/Dth = $720,000. It was computed for an [ILLUS] system with 10,000,000 Dth/month of
  receipts. R4 says the check meter's VOI "is computed against" this figure; it is not the VOI. VOI is at most the
  value at stake and depends on which party bears the bias under the tariff (C5). The underlying reconciliation
  arithmetic is correct: r = 20,000 Dth; AΣAᵀ ≈ 3.51×10⁹; σ ≈ 59,000 Dth; χ² ≈ 0.11; WLS moves −14,237 / +3,453 /
  +2,278 / +33.
- **Scope:** E069, any wedge argument that uses it.
- **Evidence:** R4 L842–853 (re-derived); the case's E069 row ("a check meter's value of information is about
  $0.72M/yr").
- **Inference:** E069 should not be cited as a VOI. It also needs receipt-meter data, which is operator data. It is
  not public-lane evidence for a no-data wedge.
- **Assumptions:** None.
- **Alternative/defeater check:** The case row does add "depends on the throughput assumed there". The overstatement
  is the word "VOI", not the number.
- **Resolution:** The plan cites the figure as value at stake [ILLUS].
- **Materiality:** Low-medium. PQ-6 justification hygiene.
- **Plan must assert:** If the figure is cited, label it [ILLUS] "revenue at stake", not VOI.
- **Uncertainty basis:** Arithmetic re-derived.

### P00-BASELINE-C20
- **Type:** observation
- **Statement:** The DR's top-ranked AI opportunity, "Meter/billing reconciliation … Data readiness: High … Priority
  1", is rated from an operator's position with its own meter, SCADA and contract data. The DR also states that
  public data "cannot recreate an operator's hydraulic state or contractual rights", and its first-deployment advice
  is operator-internal ("reconcile the top revenue meters daily"). Without operator data, the reconciliation that
  franken_pipelines can perform is limited to public-filing level (C15) and synthetic truth.
- **Scope:** PQ-6. How E065 should be used.
- **Evidence:** DR L361, L426–441 (AI ranking table), L470 (small-operator first deployment); E050.
- **Inference:** E065's ranking supports a reconciliation-centred architecture (Prover, E008). It does not by itself
  support a reconciliation wedge that requires no data.
- **Assumptions:** None.
- **Alternative/defeater check:** Synthetic-truth reconciliation (the Testpit pattern, R3 §8.1 item 15) shows the
  engine works without data, but that demonstrates an engine, not industry value. The claim stands.
- **Resolution/reversal:** Reversed if an operator data-access path is decided (owner-only outreach).
- **Materiality:** Medium. Loss 3.
- **Plan must assert:** The wedge's data dependency stated per state of the world: no data, synthetic truth, one
  operator.
- **Uncertainty basis:** Direct reading of DR text. DR is a single AI-generated document (case, Known Limitations).

---

## NULL OR BLOCKED RESULT

Not blocked. Three reversing unknowns are owner-only: U1 (live actuation and liability posture), U2 (first reader
and outreach) and U3 (the rider). The plan can commit to the authority model (C1, C2, C4), the value-capture scoring
rule (C5), the fidelity labelling (C6), the FA firewall (C9) and the segment-general spine (C17) without them. It
cannot select a wedge on evidence until U2 is resolved (C13, C14). C15 and C16 are conditional options, not
selections.
