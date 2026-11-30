# COMPREHENSIVE PLAN FOR FRANKEN_PIPELINES

> A bottom-up simulation system, agent gym and evidence-first operating layer for US oil and gas pipelines, with
> Canadian interfaces. It is built on asupersync and the FrankenSuite, and it grows frankensim's physics and
> materials database into the pipeline domain.

Status: design plan. No franken_pipelines code exists yet. Every number below is a FACT with a source, a DESIGN
choice, a HYPOTHESIS with its test, a TARGET, or an OPEN item. None is a measured franken_pipelines result.

# PART 0 — DOCUMENT CONTROL

## 0.1 Normative language and evidence labels

The words MUST, MUST NOT, SHOULD, SHOULD NOT and MAY follow RFC 2119. Every load-bearing statement carries one of
these labels.

| Label | Meaning | Who may change it |
|---|---|---|
| **FACT** | Verified in a cited file, commit, filing, dataset or publication. Code facts cite `repo/path:line @ commit`. Industry and regulatory facts cite the evidence row (`E###`), the Brenner pass section (`B<n> §x`), or the URL and access date. | Only new evidence |
| **DESIGN** | A decision this plan makes. Each non-obvious one states its reason and the alternative it beat. An ADR may revise it. | ADR |
| **HYPOTHESIS** (short form **HYP**) | A testable belief. Each names the test that confirms or kills it. | The named test |
| **TARGET** | A number to hit. It is not a measurement until a gate records the measured value. | Gate result |
| **OPEN** | Undecided or unknown, with an `OPEN-` id, an owner, and the decision rule in §54. | Owner decision |

Three plan-wide rules:

1. A number in this plan without one of these labels is a plan defect.
2. Figures computed during planning are FACTs about the computation, not about franken_pipelines. Examples: the
   oil-index reproduction in B5 §7.1 and the compute estimates in MOR P02. The plan cites them as "planning
   quickie, single run, not yet replicated" until a gate re-runs them.
3. Agent agreement is not evidence. Several passes reaching the same conclusion by the same method count once
   (§0.6).

## 0.2 What "implemented" means

A capability is *implemented* only when all seven of the following hold:

1. Code exists in the crate that the crate map (§42) assigns it to, within that crate's LOC budget.
2. Its `CONTRACT.md` has all ten sections filled:
   - purpose;
   - inputs;
   - outputs;
   - invariants;
   - refusals;
   - determinism class;
   - evidence class of outputs;
   - validity domain;
   - oracles;
   - known gaps.
3. Its known-answer tests pass against a **pinned oracle that was never regenerated from the candidate** (§51).
   Pipeline oracles include:
   - published regulator calculations, for example FERC's oil-index derivations;
   - standard reference cases: AGA-8 and GERG-2008 tables, B31G worked examples, GasLib networks;
   - closed-form hydraulics.

   For KA-DATA-04, BD-284 independently pins and reviews the original and resubmitted Northwest (C000640)
   Form 2 bytes, their publication evidence and the expected vintage cases before BD-051 replays them. BD-030 cites
   the admitted replay evidence. The candidate may consume the fixture but may never regenerate its expected answers [DESIGN].
4. Its outputs are `Claim`s or `LegalFact`s (§8), with evidence class, knowledge state, calibration flag and an
   unknown-unknowns term where applicable. No naked numbers cross a crate boundary.
5. It has a deterministic LabRuntime test for every protocol it takes part in: cancellation, crash, partition and
   replay.
6. It is reachable from the `fpline` robot CLI with a documented NDJSON schema and exit codes (§44).
7. Its gate (§52) has a recorded PASS with the measured values, not the targets.

Anything short of all seven is *partial*, and every status document MUST call it partial.

## 0.3 Stable identifier prefixes

IDs are never renumbered. Retired IDs are tombstoned.

| Prefix | Object | Prefix | Object |
|---|---|---|---|
| `GOAL-` | Goal | `NONGOAL-` / `ANTIGOAL-` | Non-goal / anti-goal |
| `NS-` | North-Star scenario | `BET-` | Thesis bet with falsifier |
| `INV-<AREA>-nn` | Invariant (area-coded, e.g. `INV-RB-03`, `INV-GYM-02`, `INV-SAFE-01`) | `PO-` | Proof obligation |
| `NL-` | No-laundering rule | `G-` | Guard (deterministic check before render or export) |
| `GATE-<AREA>-nn` | Convergence or acceptance gate | `INT-` | Integration or admission gate |
| `KILL-` | Kill gate with fallback | `ADR-` | Architecture decision record |
| `FMT-` | Durable format | `FPLINE-REF-nnn` | Refusal code (§7.6) |
| `RISK-` | Risk register row | `OPEN-` | Open question |
| `OB-` | Durable obligation kind | `DEC-` | Decision record |
| `EFFECT-` | Prepared effect | `SLO-` | Service-level objective |
| `KEY-` | Named operation key family (§44.4) | | |
| `COST-` | Operation-cost registry row | `FD-` | Pinned foundation dependency (§40) |
| `WP-` | Work package | `M0`–`M6` | Milestones |
| `BD-` | Plan bead (§57; maps one-to-one onto `br` issues) | `GATE-DATA-` | Data-acquisition gate |
| `KA-` | Known-answer test (e.g. `KA-RB-01`) | `SYS-` | First real system slot (e.g. `SYS-GAS-1`) |
| `E###` | Evidence row in `planning/mor/MOR_CASE.md` | `H-B<n>-k` / `H-P<p>-k` | Brenner hypotheses (Appendix B) |
| `CELL-` | Authority cell class | `REFCLASS-` | Reference-class record |
| `SCN-` | Scenario family (gym) | `TRK-` | Gym task track |
| `WF-` | Company workflow card (§5.3; `registries/workflows.toml`) | `Q-` | Reader question card (§3; `registries/questions.toml`) |
| `LAW-HYD-FRICTION` | Owning friction law (§13.6) | `CLOSEPOL-` / `EQSET-` | Close policy (§39.6) / equation set (§43.2) |
| `BUDGET-AMEND-` | LOC budget amendment | `C###` | Audited claim in `planning/mor/MOR_CLAIMS.jsonl` (Appendix I) |

Pipeline domain object prefixes (DESIGN):

| Group | Prefixes |
|---|---|
| Network | `SEG-` segment, `NODE-`, `STA-` station, `MTR-` meter, `PT-` point/location, `VLV-` |
| Commercial | `CTR-` contract, `NOM-` nomination, `ALC-` allocation, `TRF-` tariff sheet, `RC-` rate case |
| Integrity | `ILI-` inspection run, `ANOM-` anomaly, `DIG-` excavation |
| Operations | `ALM-` alarm |

Runtime object prefixes (DESIGN). This table is a selection. Each owning section defines its own prefixes, for example
`trk_`, `rfd_` and `rhz_` in §19.2, and `registries/ids.toml` registers every one for `fpline explain` (IW-01; P5
§44.2):

| Group | Prefixes |
|---|---|
| Epistemic records | `clm_` claim, `lf_` legal fact, `fc_` forecast, `hyp_` hypothesis set, `dec_` decision, `anc_` anchor, `dsc_` DecisionSufficiency (§10.6), `amb_` AmbiguityContract (§10.2) |
| System slots | `sys_` versioned designation record for a `SYS-` slot (D-14; §44.3) |
| Effects | `eff_` effect, `tok_` authority token, `rcpt_` receipt |
| Organization and crossings | `org_` OrgSpec, `dir_` Directive, `rpt_` Report, `esc_` Escalation, `pub_` PublicRelease (§6.10) |
| Gym | `ep_` episode, `cmp_` campaign, `sc_` scenario draw, `dfc_` DefenseContract (§34.6), `ivq_` InterventionQualification (§34.9; scoped lookup in §44.3), `obo_` ObservationOperator (§36.5), `wcx_` WorldChallenge result (§31.9), `avt_` AdvisoryTrial preregistration (§36.8; registered writer and readers in §44.3) |
| Filings and screens | `ff_` filing fact, `pkt_` challenge packet, `drf_` Draft and `dsa_` DisclosureAct (§28.9) |
| Commercial claims and authority | `dve_` DeliverabilityEnvelope (§16.2), `mkc_` MakeupCreditLot (§16.2), `lpr_` LegalProposition (§19.6.1), `sab_` StorageAccountBridge (§20.1) |
| Billing and trackers | `bil_` Bill, `tup_` TrackerTrueUp (§19.2) |
| Scheduling | `curt_` CurtailmentEvent (§17.3.2), cited by the schedule, allocation and any billing credit |
| Workflows and recovery | `wfr_` workflow run (§5.3), `rcl_` recovery link (§19.7.3), `erb_` EvidenceRecoveryBundle (§39.13) |
| Validation packs | `vpk_` ValidationPack, with `rcpt_` kind `pack_run` (§50.11) |
| Reader trials | `rdt_` ReaderTrial (§54.1), with typed `fid_` or `red_` targets for retrospective decision trials and a task class for workload trials |
| Verification | `gtr_` GateRecord (§51.10) |

Short labels are local to the section that defines them. For example, T-0…T-7 are B5's scheduled tests; tiers
O/C/R/L are B2's management epochs (§30).

## 0.4 Reading guide

The most important sentences in this document:

1. **One action surface, three modes.** The same verbs, effects and refusals run in the gym, in shadow mode against
   real public data, and in live advisory mode. The trusted world and deployment context, token minter, actuation and
   clock differ by mode (§6.3, GATE-CORE-04):
   - in the gym, a sealed approver ensemble the agent cannot inspect mints tokens, so agents really do run whole
     simulated companies end to end;
   - in live mode, only a qualified human can release an effect.

   franken_pipelines never actuates a real asset (§6).
2. **Hard-false flags.** Ten fields are wired false in every live output envelope, and no code path can set them
   (the list is §6.5's). Humans sign. Only a FERC order makes a tariff effective, and only a qualified human makes
   the other nine statements. The system supplies the evidence and the record of who signed what.
3. **The regulatory floor is the floor.** Any real-world classification is computed from the operator's own
   procedure inputs, and no model may lower it. Models may only *add* actions: a dig, a pressure reduction, an
   inspection (§21, §22).
4. **No naked numbers, and no laws dressed as facts.** A measured or modelled number is a `Claim`. A filed rate, a
   contract quantity, a scheduled quantity or a FERC order is a `LegalFact`, with a legal-status lattice that runs
   suspended → effective subject to refund → final → vacated (§8).
5. **Register before resolve.** Every resolvable forecast, by a model, person or agent, is frozen and hashed before
   its outcome exists, then scored with a proper scoring rule (§10, §36).
6. **Two kinds of score, never added.**
   - *Model-conditional* gym scores rank agents within a sealed Shadow-Pipeline ensemble, and only when the rank is
     stable across it.
   - *Reality-anchored* forecast scores come from real public outcomes. A measured validity coefficient between the
     two caps every sentence about transfer to real assets (§29, §36).
7. **Identities at commit, balances at close.**
   - Per point-day, allocations must sum to the measured quantity. That is checked at commit.
   - The physical system balance is reconciled at period close, with measurement vintages.
   - LAUF is a residual. The system never attributes it to a cause it cannot identify (§14).
8. **Start where trust is cheapest to earn.**
   - The wedge is **Ratebase**. It reproduces FERC's own oil-index workpapers exactly, to ≤1×10⁻⁹ pp, from the
     public eLibrary workbooks. It then reconstructs the same answers independently from the filings, with per-filer
     fault injection, and screens every FERC-regulated pipeline, starting from the annual 1 July ceiling.
   - Every output says "screen", carries its rate-basis join, and is paired with a forecast registered before the
     resolving filing exists (§55).
9. **Pick first systems you can observe, and only for the questions their data can settle.** Three gates select
   them: boundary coverage, no-physics nulls and two-sided hydraulic observations (§50). The slots are SYS-GAS-1
   (Alliance: boundary reconciliation and rate screening), SYS-GAS-2 (Viking: the provisional fuel and forecast
   pilot), SYS-HYD-1 (a manufactured network; GasLib cases only on owner-approved terms, `OPEN-HYD-6`), SYS-LIQ-1
   (Keystone: monthly volume parity) and SYS-LIQ-2 (the indexed oil cohort, from SFPP). Gas Transmission Northwest is
   demoted (D-14).
10. **Grow frankensim by donating, not forking.**
    - Pipeline materials and fluid cards go upstream in fs-matdb's TSV grammar.
    - New laws such as GERG-2008, B31G and the network solvers go upstream as asupersync-free leaf crates that both
      repositories consume.
    - franken_pipelines consumes frankensim's leaves by pinned git revision (§41).
11. **Seal custody is out of process.**
    - The gym's sealed truth and scorer live in a separate scoring process, `fpline-scored`, which runs as its own OS
      user.
    - The world-generation seeds of confirmation worlds come from OS entropy, at least 128 bits, drawn after the
      agent commits. A source-reading agent can recover truth from a known seed without ever opening a seal
      (MOR C017, C028), so protecting the seal alone is not enough.
    - Seeds are committed before the run and revealed after it, so every run stays replayable.
    - Observations carry no seed, world label or class label (§35).

How to read this document, by reader:

| Reader | Read |
|---|---|
| Implementation agent | §0, Part II, the part for your work package (§56), Part V, §51–§52, and your beads (§57) |
| Agent being evaluated in the gym | §6, §29–§37, §44 |
| Owner | §1–§5, §6.1, §29, §53–§55, Appendix F |
| Pipeline executive, investor or acquirer | §1–§5, §19, §25–§27, §55 |
| Integrity or control-room engineer | §6, §21–§23, §45 |
| Rates, regulatory or measurement staff | §8, §14, §16–§19, §28 |
| Reviewer or auditor | §0.6, §0.8, §8, §10, §51–§52, Appendices B, G, H, I |

## 0.5 Subsystem names

Named subsystems give each bounded context a short handle. Each maps to crates in §42.

| Subsystem | Bounded context | Plan § |
|---|---|---|
| **Trench** | Substrate: single-writer authority log, content-addressed object store, rebuildable projections, obligations, sync, runtime regions | §39 |
| **Plumb** | Epistemic core: Claim, LegalFact, evidence classes, knowledge states, forecast ledger, UU terms | §6–§10 |
| **Alignment** | Network and asset register: linear referencing and stationing, segments, nodes, stations, meters, valves, ownership, jurisdiction, identifier crosswalk | §11 |
| **Assay** | Fluids and materials: EOS cards, crude/NGL/product assays, API 5L steels, coatings, soils, seals; the fs-matdb contribution lane | §12 |
| **Linepack** | Hydraulic twin: gas steady and transient networks, compressors, liquids hydraulics and batch tracking, pumps, DRA, thermal, storage hydraulics, surrogates | §13 |
| **Prover** | Measurement, custody transfer, gas quality, balance identities, linepack inventory, LAUF, meter-bias posteriors | §14 |
| **Hub** | Markets and origination: supply and demand, basis, hubs, power burn, LNG, shipper population models | §15 |
| **Firm** | Capacity rights and contracts | §16 |
| **Gasday** | Gas nominations, the NAESB cycle and priority automaton, confirmation, allocation, imbalances, OBAs, OFOs | §17 |
| **Batch** | Liquids nomination month, prorationing, batch sequencing, linefill, transmix, quality bank, terminals | §18 |
| **Tariff** | Tariffs and rate design, cost of service, rate cases, the oil index, the rate-basis join | §19 |
| **Ratebase** | The wedge: regulated-economics assurance over all FERC filers (filing facts, cost-of-service constructions, screens, challenge packets, registered forecasts) | §19.8, §55 |
| **Cushion** / **Cryo** | Underground storage / the processing and NGL interface | §20 |
| **Pigtrap** / **Girth** | Integrity evidence intake / the integrity belief ledger over linear referencing | §21 |
| **Hoop** | Failure, consequence, risk and assessment planning | §22 |
| **Console** / **Tailboard** | Control room, leak detection and operations / field workforce and operator qualification | §23 |
| **Blowdown** | Emissions and environment | §24 |
| **Ledger** | Accounting through franken_accounting: FERC regulatory book, GAAP and tax layers, bridge, metric engine | §25 |
| **Manifold** | DecisionCards, VOI, flip margins, evidence-challenge packets | §26 |
| **Openseason** / **Dealroom** | Capital program, expansions, abandonment / M&A and diligence | §27 |
| **Stamp** | Registers, filings and disclosure renderers, with hard-false certification flags | §28 |
| **Hydrotest** | The gym: episodes, campaigns, the Shadow-Pipeline ensemble, scenario families, scorecard, seal custody, null arms, reality lane, leaderboard | Part IV |
| **Faceplate** | Agent and human surfaces: verb registry, robot envelope, `fpline` CLI, MCP clusters, TUI | §44 |
| **Survey** | The public-data lane: harvesters, provenance, crosswalk, synthesis of unknown attributes, calibration and hindcast sets | Part VI |
| **Coupon** | The verification lab: oracles, conformance, LabRuntime protocol tests, metamorphic and fuzz tests, gates | §51 |

## 0.6 How this plan was produced (compact provenance)

The plan was produced in the following steps. All artifacts are in the repository.

| Step | Artifact | What it contributed |
|---|---|---|
| 1. Study of the model projects | `planning/research/R1–R6` (with `parts/`) | Digests, with file:line citations, of: frankensim and fs-matdb (R1); asupersync and the suite (R2); the mining plan Part III, as two transplant digests (R3, R4); franken_accounting (R5); and a 20-section public-data catalog for the US and Canada (R6). Also read in full: the two deep-research documents in the project root. |
| 2. Modes-of-reasoning run `20261127T235105Z` | `planning/mor/MOR_CASE.md` (E001–E075 plus run additions), `MOR_CLAIMS.jsonl`, the report | A neutral case with 8 pivotal questions. Seven independent operator passes: baseline, incentive and adversarial gym review, Fermi physics scale, analogical commercial transfer, VOI wedge and data, systems substrate, deductive authority boundary. Then normalization, independent audit and synthesis. |
| 3. Brenner passes B1–B6 (Claude family, one pass per question) | `planning/brenner/B1–B6*.md` | Hypothesis slates with forced third alternatives, refuter-first evidence, quickie pilots on real public data, and verdict registers. Covered: physics representation (B1), gym (B2), commercial value and capital (B3), substrate (B4), wedge and pre-mortem (B5), safety and OT (B6). |
| 4. Brenner B7 (live NTM cross-family squad: Claude, 2 × Codex, Gemini) | `~/brennerbot_sessions/fpipe-b7-20261127/`, folded into Appendix B; its consolidated §D supersession is installed as `planning/PLAN_SPINE_D_B7_FINAL.md` (B7 v8, SHA-256 `93d931a9…f672`) | Independent replication and attack of B1–B6 survivors against real bytes and primary code. Two refutation rounds, three family distillations, a disagreement register, and eight fresh-eyes rounds (F01–F79), each by a different family from the version's author, then a verification-only round with no critical or high finding. B7's own drift check labels this a **round-cap freeze, not convergence**: 13 of the 16 high findings in rounds 4–8 were introduced by the previous round's fixes, concentrated in the gym release statistics (D-21, D-24). Those two entries are frozen but unconverged until OPEN-GYM-STAT-1 closes (PLAN_SPINE B7 status). |
| 5. Idea wizard (30 → 5 → 15) on the draft plan | `planning/idea_wizard/` and Appendix C | Improvements folded into the plan. |
| 6. Planning-workflow review rounds | Appendix H | Fresh-context reviewers using the standard review prompt; revisions integrated until changes were marginal. |
| 7. External deep review (round 5) | `planning/review/R5-ext1.md`; routing, lead decisions L5-01 to L5-10 and per-Part dispositions in `planning/review/`; binding amendments assembled by the lead and listed in §0.8 | 77 findings (E, P, C, A) and eight ambition programs (X-01 to X-08), each reflected in the plan. Its central theme, making the important semantic distinctions executable, is §1.6 item 9 and §0.9. Numeric claims were rechecked by script and legal facts by fetched primary sources before they were labelled [FACT]. |

Independence note [FACT]:
- The R-digests were written from one lead-agent briefing, so they are not independent of each other.
- MOR passes and Brenner passes B1–B6 were isolated from each other's outputs. All, however, are one model family
  (Claude).
- B7 adds the first cross-family evidence.
- Round 5 adds a second cross-family source. A GPT-family model wrote the external review, and Claude-family
  integrators applied it, so each integrator's verdict on an item is cross-family. The review is not independent of
  its own framing, so an item counts as confirmed only where an integrator's script or fetched source reproduced it.
  A third family (Gemini) audits the round's statistics amendments under GATE-GYM-STATREV-01.
- The plan counts convergence across these passes as independent only where the evidence paths differ.
- The choice of first gas system shows why this matters:
  - MOR P04 and B5 both picked GTN, but both read the same CER feed, so they share one evidence path.
  - B7 applied the literal rule (≥0.8 in each year and quarter) and added a no-physics null gate. GTN failed both.
  - The plan's Part VI survey drafter and the MOR auditor A4 each recomputed GTN's 2024–2025 coverage at about
    78–79% from fresh downloads. Those are the independent confirmations (MOR C085/C086 and Appendix I).

## 0.7 Plan hygiene rules

1. The delivery log lives in `docs/delivery/`, never in this plan. The plan states design and acceptance, not
   progress.
2. A number moves from TARGET to FACT only through a gate record (§52). The plan then cites the gate record and
   the commit.
3. Every LOC budget in §42 is a TARGET. Overrun needs a `BUDGET-AMEND-` record with a reason. Unbounded growth was
   the failure mode the suite saw in FTX (R2 §6; MP §0.7).
4. Four claims are never conflated:
   - **parity:** behaves like a reference implementation;
   - **known answer:** matches a pinned oracle;
   - **reconciliation:** agrees with an independent measurement;
   - **performance:** meets an SLO.

   Each has its own gate type.
5. Sibling facts carry a commit and a date. Siblings churn, so a sibling fact older than 30 days is `stale` until
   re-verified (B4 §1).
6. Anything this plan says about law or regulation cites the operative text (eCFR section, order number, or tariff
   sheet), with its edition or as-of date. Rules change: PHMSA-2025-0019 would rewrite 192.712, 192.714 and 192.933.
   A pending-rule watch flags every affected citation (Appendix J; IW-08). Where counsel's interpretation is needed,
   it is an `OPEN-` item for the owner, never a DESIGN. An edition date is not enough. A policy statement, an order on
   rehearing, a case-specific order, a filed tariff or agreement, or a court outcome can change the operative
   proposition while the CFR paragraph stays the same. Each legal rule is therefore cited with its authority type and
   lineage, as a versioned `LegalProposition` (C-21; Appendix J). The 2003 negotiated-rate ban, withdrawn in 2006 yet
   restated across an invariant, a refusal, a hypothesis and later beads, is the case this rule exists for (C-01).
7. Registries come first. Refusal codes, verbs, crates, flags, ids and idempotency grammar each live in one
   registry (§7.6, §42, §44). The plan linter `planning/tools/plan_lint.py` must report zero errors before any
   revision of this plan is accepted (IW-01). `fpline explain <id>` resolves any id in this plan to its definition.
   [DESIGN] Before baseline freeze, BD-009 owns the narrow `planning/tools/plan_render.py` registry-table renderer.
   From the versioned `registries/*.toml` inputs, its output manifest enumerates the generated flag list (§6.5),
   refusal list (§7.6), gate register (§52.3) and section gate views, and OPEN register (§54.4) and section OPEN views.
   It names each exact destination file, section and filter. Each output is bounded by
   `<!-- generated: <registry> <filter> -->` and `<!-- end generated -->`. BD-009 verifies deterministic rendering
   against pinned registry fixtures, which BD-385 exercises. BD-018 verifies the registries it authors before freeze.
   At the specification-bundle boundary (§0.9), BD-421 binds BD-047's authored OPEN digest and replays the full
   OPEN register and all filtered section views on one input manifest before freeze. CI fails on
   drift, missing outputs or a hand edit inside a marker (§52.5 C-32). Until the renderer is delivered, the working
   tables are hand-authored and checked by `plan_lint`. Every equation, legal proposition,
   decision rule and gate predicate has **one owning statement**. Any other place either repeats it exactly or points
   to it. Semantics can drift while every id and reference stays valid; round 5 found appendix equations that
   reinstated a bug the owning section had fixed (A-09, P-03). §0.9 makes this checkable.
8. Gate results are authority objects (IW-07). A gate PASS is a signed record in the Trench log, with measured
   values, commit and oracle hashes. The plan cites it; the plan never asserts it.

## 0.8 Binding sources and precedence

[DESIGN] This is the plan's one statement of what binds it. Parts cite "§0.8" and do not restate it.

1. `planning/PLAN_SPINE_D_B7_FINAL.md` governs the entries it supersedes: D-03, D-04, D-10–D-15, D-18–D-22,
   D-24–D-26, D-28, D-30, D-33, D-38 and D-39.
   - It is the byte copy of B7 v8, with SHA-256
     `93d931a91d0a04340e19a820526ea7647df8c5b0ad6e54433a15c71c15e7f672`, and it ends "END OF D_B7 v8" [FACT;
     recomputed 2026-11-28].
   - "B7", "B7 FINAL", "D_B7 FINAL" and "B7 v8" all mean this text, and "Fnn" names its change-log row.
   - The historical `planning/PLAN_SPINE_D_B7.md` and the v2–v7 drafts do not bind.
   - `planning/PLAN_SPINE_D_R1_STATS.md` amends only the FINAL clauses it names (R1 AM-01 to AM-14, in D-21 to
     D-26 and D-33). Its round-1 text has SHA-256 `0bb1c0751190e703d4ff528908083ca0e7d88b4b7f9be9d7de7dd54984338b3d` [FACT; 2026-11-28]. Each amendment was checked by three model families in review round 1. They are new claims:
     D-21 and D-24 stay frozen and **not converged** until GATE-GYM-STATREV-01 and OPEN-GYM-STAT-1 close.
   - `planning/PLAN_SPINE_D_R2_STATS.md` (AM-15 to AM-35) amends only the FINAL and R1 AM clauses it names and
     takes precedence over R1_STATS for those clauses. Its round-2 text has SHA-256
     `61df6e3acea054d6edbf6e40e09ad709a0e8ec97b9d4c601185490b26e6e6b91` [FACT; 2026-11-28].
     - Chain: Codex review, Gemini re-audit (parts A and B), Codex integration that verified each Gemini revision by
       script. The planned Claude third audit did not run because of a usage limit.
     - Round 3 is required before M2 under GATE-GYM-STATREV-01. The release prerequisites are in §33.6.
   - `planning/PLAN_SPINE_D_R5_EXT.md` (AM-36 to AM-51) records review round 5. Round 5 folded in the external deep
     review `planning/review/R5-ext1.md`; the owner supplied it on 2026-11-28 with the instruction to reflect all
     of it.
     - **Scope.** The file amends only the clauses it names. Those can be in FINAL, R1_STATS, R2_STATS, the ADRs,
       `planning/PLAN_SPINE.md` §D or the lead rulings. For those clauses it takes precedence over all of them.
     - **Hash.** The audited text has SHA-256 `9f10833e5973498859d9f013a9671b86a0dd2ccd4f1e3b7419a460273ededddf`
       [FACT; after the round-5 statistics integration]. The pre-audit SHA-256 was
       `3f62894646b2bf57d426159d478393b9f8be2cc640ece130e0c42d3497efe6cc`.
     - **Chain.** GPT-family external review, Claude integration, Gemini audit and Codex cross-family verification
       and integration. Gemini found defects in 8 of the 12 statistics amendments. Codex applied 1 replacement as
       written and 7 with minimal corrections it proved by script, applied nits in 3, and left none unresolved. The statistics disposition and simulation receipts are in
       `planning/review/R5-dispositions-stats.md`.
     - **Statistics.** Its statistics amendments (AM-36 to AM-45, AM-48 and AM-49) are new claims inside the scope
       of GATE-GYM-STATREV-01. D-21 and D-24 stay frozen and **not converged**.
2. Accepted ADRs in `docs/adr/` amend the §D entries that FINAL does not supersede. The lead's seven rulings on
   REGISTRIES and its round-9 format ruling (L9-03) are recorded at M0 (BD-008) as ADR-LEAD-01 to ADR-LEAD-08, in
   their harmonized form:
   - **ADR-LEAD-01** amends D-02 to ten hard-false flags. It adds `tariff_effectiveness_claim` and fixes the one
     spelling `return_to_service`.
   - **ADR-LEAD-02** puts survey calibration in `fpline-harvest::calib` (§42).
   - **ADR-LEAD-03** makes `books` the accounting noun.
   - **ADR-LEAD-04** gives 6xx refusals exit code 7.
   - **ADR-LEAD-05** makes a gym-only verb refuse outside the gym with FPLINE-REF-305.
   - **ADR-LEAD-06** keeps one `packet prepare --kind` verb.
   - **ADR-LEAD-07** makes `record` the fifth verb class.
   - **ADR-LEAD-08** makes anchor rendering lane-scoped: the served envelope renders FMT-ANCHOR-1's `(seq, digest)`
     heads only for the contexts the caller's lane may read (P5 §39.8). Storage, sequence numbering and INV-SUB-32
     are unchanged, and the served form is versioned with N and N−1 readers.

   The plan cites them by id, never as "lead decision n". The applicable round-1, round-2 and round-3 lead
   rulings and the lead's round-1 and round-2 confirmations in `ASSEMBLY_NOTES.md` govern the clauses they name,
   subject to the sources above.
3. `planning/PLAN_SPINE.md` §D governs everything else.
4. The Parts follow, and the registries this plan defines are the definitions: §7.6 refusals, §6.5 flags, §42 crates,
   §44.3 verbs, §52.3 gates and §54 OPEN items. The draft files are provenance after assembly, apart from the lead confirmations above: `REGISTRIES.md`, `ASSEMBLY_NOTES.md` and the P-drafts. The one exception is tooling: until
   `registries/*.toml` exist, `plan_lint` reads `planning/draft/REGISTRIES.md` as its working copy, which must match
   §7.6.
5. A Part that disagrees with a higher source is an assembly defect. The higher source governs at once. The defect
   is recorded in §52.5 if it concerns a gate, and in §54 otherwise.

[DESIGN; L6-01, L6-05, 2026-11-29] The six L-MEANING dispositions retain the distinct registry meanings.

| General refusal | Registered specialisations or sibling disposition |
|---|---|
| 230 `EvidenceCeilingExceeded` | 209 `IntradayCap` for the intraday evidence ceiling |
| 203 `OutsideValidity` | 407 `OutsideValidityCard`, 123 and 132 for their card or solver validity boundaries |
| 206 `Stale` | 241 `StaleSource` and 404 `StaleAsCurrent` for source freshness and presenting stale evidence as current, respectively |
| 207 `Conflicted` | 248 `ConflictedLinkJoin` for an unresolved link join |
| 601 `SealedTruthAccess` | 630 and 650 for their narrower sealed-truth boundaries |
| Mid-episode change | 138 `MidEpisodeWorldChange` is solver-side and 605 `MidEpisodeEngineChange` is episode-engine-side |

BD-009 verifies all six dated dispositions before closure. BD-036 mirrors the approved parent links and distinct
solver and episode-engine meanings in the refusal registry (§7.6).

Citations of law follow §0.7 rule 6, and the edition form is "eCFR current to <date>". §0.9 says how this order
is delivered: as a self-contained bundle in which a reader can resolve every reference without access to the
workspace.

## 0.9 The executable specification bundle (A-09)

[DESIGN] A content hash authenticates a governing file once someone has it; it does not deliver it. A reviewer who
holds only the assembled plan cannot reconstruct its governing state or rerun its historical fixtures, because §0.8
gives precedence to files outside it. The failures round 5 found were mostly of propagation, not reasoning. A
withdrawn legal rule was copied consistently into an invariant, a refusal, a hypothesis and beads. Appendix equations
reinstated a bug their owning section had fixed. Two sections cited the same conservation topic while encoding
different meanings. Matching ids and valid references catch none of these. This section is the remedy.

**1. The release bundle.** Each plan baseline that an implementation milestone builds against ships as one bundle:
- the precedence-resolved text, plus the immutable originals that govern it (every file §0.8 lists, by SHA-256);
- complete commit identities for every sibling the plan cites, with retrievable source snapshots or permitted
  archives;
- the golden inputs, independent oracle outputs, scripts and environment manifests behind every historical numerical
  claim, including the planning simulations under `planning/review/*-sims/`;
- a generated map from each normative requirement to its owning semantic object, the sections that consume it, the
  bead that implements it and its executable checks (Appendix G.1 seeds it);
- the §0.7 registry-table renderer's exact output manifest, input digests and regeneration receipt (BD-009),
  consumed by the bundle (BD-243) and the later generation phase (BD-245), plus BD-421's pre-freeze replay receipt
  for BD-047's authored OPEN digest and its full and filtered views on one input manifest (§0.7 rule 7);
- an explicit **historical report only** status for any result that cannot be reproduced from the bundle. This keeps
  the plan's oracle-unrecoverable posture: such a result is never relabelled as reproduced.

**2. Typed semantic objects.** The map points at typed objects, not prose. Each one carries the distinctions the
review showed to be load-bearing (Appendix A lists them with their owners):
- law applicability as a `LegalProposition`: jurisdiction, effective interval, applicability, exceptions and
  amendment lineage (C-21);
- physical equation sets as an `EquationSet`: conserved quantities, sources, retained and omitted terms, assumptions
  and dimensional types (A-02, P-01, P-03);
- quantity and time bases, period-close policies and estimator assumptions;
- gates as typed predicates over a named build or experiment profile, not sentences copied into three tables (A-10).

Explanatory prose is rendered from these objects where feasible. The remainder is tested against minimal
counterexamples. X-01's semantic specification compiler (§42.6) generates the map, the validators and the
rendered tables. Independent oracles are still needed, because one wrong expression shared everywhere is perfectly
consistent and still wrong.

**3. Acceptance [TARGET].**
- **Offline resolution.** A fresh reviewer or build runner resolves every normative reference in the plan from the
  bundle alone, with no network and no workspace.
- **Seeded regressions.** Reintroduce in one generated view, one at a time: the 2003 basis-rate ban (C-01); the
  retracted s(ṁ) regularization or the Re < 2,000 laminar bound (P-03); and an unconditional fnx-presence gate (A-04).
  Assembly must report each as a semantic mismatch with its owning object named, not merely as a text difference.
  The M3 slice resolves the friction and constant-storage PDE seeds to their pinned `EquationSet` IDs and the
  fnx-presence seed to its pinned `BuildProfile` ID via §42.6's read-only identity adapters. The bundle carries
  their registry versions and digests. Full generation for those families follows the §42.6 schedule.
- **Reproduction.** Every numerical claim labelled [FACT about the computation] either reruns from the bundle to its
  printed precision or carries the historical-report status.

**4. Placement.** The bundle format and the first seeded-regression check are due before the first implementation
baseline is frozen; Part VIII places the bead. The compiler-generated map follows X-01's milestones in Part V. Until
then, the lint of §0.7 rule 7 and the appendix rule of one owning statement (Appendix intro) are the interim control.
Gate and bead entries are owned by Parts VII and VIII.
