# PLAN_SPINE — the binding outline for COMPREHENSIVE_PLAN_FOR_FRANKEN_PIPELINES.md

This file is the lead agent's contract with every drafting agent. It fixes:

- the Part and section structure;
- the subsystem names;
- the ID prefixes and the ID ranges reserved for each section;
- the style rules;
- the decision register (§D), which each section must implement.

A drafting agent writes exactly the sections it is assigned, to the file it is told to use, and does not invent
architecture that contradicts §D. Anything it believes §D gets wrong goes into an `OPEN-` item in its section and into
its reply to the lead agent. It must never be silently "fixed".

## S1. Style rules (binding)

- **Voice.** Plain, direct English. Prefer short paragraphs, tables and lists. Use Unicode maths (∑, ≤, ±, ×, ρ), not
  LaTeX. Use no marketing language. Do not use "robust", "seamless", "cutting-edge", "leverage" (as a verb),
  "unlock", "empower" or "holistic".
- **Labels.** Every number and every load-bearing statement carries one label:
  - **[FACT]**: sourced; it cites E###, a B-pass section, a URL with access date, or file:line;
  - **[DESIGN]**: a choice this plan makes;
  - **[HYP]**: a testable belief, with its test named;
  - **[TARGET]**: a number to hit, not a result;
  - **[OPEN]**: undecided, with an OPEN- id.

  A number without a label is a plan defect. No franken_pipelines result exists yet, so no number may be presented as
  a measured result of this system.
- **Evidence citations.** Cite:
  - `E###` (the evidence index in `planning/mor/MOR_CASE.md`);
  - `B<n> §x` (Brenner pass files in `planning/brenner/`);
  - `MOR C###` (audited claims in `planning/mor/MOR_CLAIMS.jsonl`, once audited);
  - `R<n> §x` (research digests);
  - `MP §x` (the mining plan);
  - `DR §x` (the deep-research document).
- **Justification.** Every [DESIGN] choice that is not obvious gets at least one sentence of *why*, and names the
  alternative it beat.
- **Self-containment.** A fresh implementation agent must be able to act on a section without reading the mining
  plan. When a mechanism is transplanted from mining, restate it in full; do not just write "as in MP §20".
- **Pipeline realism.** Use correct industry terms and units:
  - Dth, MMBtu, Mcf, MMcf/d, Bcf/d, bbl, b/d;
  - psig, MAOP, MOP, SMYS;
  - NAESB Timely/Evening/ID1/ID2/ID3 cycles;
  - the gas day, 9:00–9:00 Central Clock Time;
  - OAC, MDQ, MDIQ, OFO, OBA, LAUF, PIR, HCA/MCA, class location;
  - ILI, CP, CIS/DCVG, B31G/RSTRENG;
  - RTTM, CPM;
  - FERC USofA, Form 2/2-A/3-Q/6/6-Q, Page 700, 549B;
  - NGA §4/§5/§7, NGPA §311, Hinshaw, ICA;
  - 49 CFR 191/192/195, 18 CFR 284/358/388.

  Verify any regulatory citation that is load-bearing.
- **No delivery log.** The plan describes design and acceptance. It never records "done" status (MP §0.7 hygiene).

## S2. Subsystem names (binding)

| Name | Scope | Mining analogue |
|---|---|---|
| **Trench** | Substrate: authority cells, content-addressed objects, projections, obligations, sync, runtime regions | Bedrock |
| **Plumb** | Epistemic core, shared with mining by pattern: Claim, LegalFact, knowledge states, evidence classes, forecasts, UU | Plumb |
| **Alignment** | Network and asset register: linear referencing and stationing, segments, nodes, stations, meters, valves, ownership, jurisdiction, identifier crosswalk | Hallmark (register part) |
| **Assay** | Fluids and materials: GERG-2008/AGA-8 and PR fluid cards, crude/NGL/products assays, API 5L steels, coatings, soils, seals. The fs-matdb contribution lane | — |
| **Linepack** | Hydraulic twin: gas steady and transient networks, compressors, liquids hydraulics and batch tracking, pumps, DRA, thermal, storage hydraulics, surrogates | Headframe |
| **Prover** | Measurement, custody transfer, gas quality, system balance, linepack inventory, LAUF, meter-bias posteriors | Touchstone, Crucible |
| **Hub** | Markets and origination: supply/demand, basis, hubs, power burn, LNG, production forecasts, shipper population models | Lodestar (by role) |
| **Firm** | Capacity rights and contracts: firm/IT, primary/secondary points, release/recall, segmentation, ROFR, MVC/dedications for gathering, open-season precedent agreements | — |
| **Gasday** | Gas scheduling: nominations, the NAESB cycle and priority automaton, confirmation, allocation, imbalances, OBAs, OFOs, penalties | — |
| **Batch** | Liquids scheduling and quality: nomination month, prorationing/apportionment, batch sequencing, linefill, transmix, quality bank, tankage/terminals | — |
| **Tariff** | Tariffs and rate design: recourse/negotiated rates, SFV, fuel trackers, cost of service, rate cases, the oil index, Page 700, the legal-status lattice of rates | — |
| **Pigtrap** | Integrity evidence intake: ILI runs, CP surveys, digs/NDE, hydrotests, MTRs and TVC records, close-interval surveys, patrol and leak survey | Corebox |
| **Girth** | Integrity belief ledger over linear referencing: defect populations, threats, interacting threats, records confidence, MAOP-of-record support | Strata |
| **Hoop** | Failure, consequence and risk: FPR/PoF models, crack growth, geohazards, PIR/HCA/class location, consequence, risk ranking, assessment planning | Highwall |
| **Console** | Control room and operations: SCADA view model, alarms, leak detection (CPM/RTTM, three-valued alarms), abnormal operations, fatigue and CRM (192.631/195.446) | Muster (part) |
| **Tailboard** | Field workforce and operator qualification: covered tasks, OQ (192 Subpart N, 195 Subpart G), crews, work orders, maintenance | Muster (part) |
| **Blowdown** | Emissions and environment: methane (Subpart W versus measured), venting and blowdowns, compressor emissions, OOOOb/c status, spills | Freeboard (part) |
| **Cushion** | Underground storage: working and base gas, deliverability and injectivity curves, ratchets, park-and-loan, storage integrity | — |
| **Cryo** | The gas processing and NGL interface: plant inlet and residue, keep-whole/POP/fee economics, Y-grade, fractionation | Crucible (part) |
| **Ledger** | Accounting through franken_accounting: the FERC regulatory book, GAAP and tax layers, the bridge, metric engine, close | Bullion |
| **Manifold** | Decisions: DecisionCards, VOI, flip margins, evidence-challenge packets, what-would-change-our-mind | Helm I |
| **Openseason** | Capital: expansions, looping/compression adds, open seasons, abandonment and ARO, the capital program, regime chains | Helm II |
| **Dealroom** | M&A and diligence: acquisition twin, synergy and integration models, valuation | — |
| **Stamp** | Disclosure and filings: renderers for Form 2/6 and Page 700, PHMSA annual reports, EIA, EPA GHGRP and SEC, with hard-false certification flags | Hallmark (disclosure part) |
| **Survey** | Public-data lane: harvesters (EBB, data.ferc.gov, XBRL, CER, PHMSA, EIA, state), crosswalk, synthesis of unknown attributes, calibration and hindcast sets | — |
| **Hydrotest** | The gym: episodes, campaigns, the Shadow Pipeline ensemble, scenario generators, scorecard, seal custody, null arms, leaderboard, reality lane | fmine-gen + suite gym contract |
| **Faceplate** | Agent and human surfaces: verb registry, robot envelope, CLI `fpline`, MCP clusters, TUI, refusal UX | Adit |
| **Coupon** | Verification lab: known-answer oracles, conformance, LabRuntime protocol tests, metamorphic and fuzz tests, gates | Testpit |

## S3. ID prefixes (binding; never renumbered; retired IDs are tombstoned)

These are inherited from mining, with the meanings restated in plan §0.3:

`GOAL- NONGOAL- ANTIGOAL- NS- BET- INV- PO- NL- G- GATE- INT- KILL- ADR- FMT- REF- RISK- OPEN- OB- DEC- EFFECT- SLO-
COST- FD- WP- M0–M6 BD- GATE-DATA- E### CELL- REFCLASS- HYP- DEC- WF- Q- AM- KEY- KA- CLOSEPOL- EQSET- LAW-` (`CLOSEPOL-` close policies, §39.6;
`EQSET-` registered equation sets, §13; `LAW-` registered physical laws, §13, all review round 5; `KA-` known-answer checks, §52.3; `KEY-` named operation-key
families, §44.4, review round 3; `WF-` WorkflowCards §5.3, `Q-`
reader questions §3, `AM-` R1 statistics amendments in `planning/PLAN_SPINE_D_R1_STATS.md`)

Runtime object prefixes: `clm_` (claim), `lf_` (legal fact), `fc_` (forecast), `hyp_`, `eff_` (effect), `dec_`,
`anc_` (anchor), `tok_` (authority token), `ep_` (episode), `cmp_` (campaign), `sc_` (scenario), `rcpt_` (receipt),
`wfr_` (workflow run, §5.3), `rcl_` (RecoveryLink, §19.7.3), `bil_` (Bill) and `tup_` (TrackerTrueUp), both
§19, review round 2; `rdt_` (reader-trial record, §54.1, review round 3);
`drf_` (filing draft), `dsa_` (filing act) and `gtr_` (gate-test run), mirrored from P0 §0.3 in review round 4; `dsc_`, `amb_`, `dve_`, `mkc_`, `lpr_`, `sab_`, `dfc_`, `ivq_`, `obo_`, `wcx_`,
`avt_`, `erb_` and `vpk_`, added in review round 5 (R5-ext1). The full runtime prefix registry is P0 §0.3.

Pipeline-specific prefixes:
- `SEG-`, `NODE-`, `STA-`, `MTR-`, `PT-` (point/location);
- `CTR-` (contract);
- `NOM-`, `ALC-` (allocation);
- `TRF-` (tariff sheet);
- `RC-` (rate case);
- `ILI-`, `DIG-`, `ANOM-`;
- `ALM-` (alarm);
- `SCN-` (scenario family).

Refusal codes take the form `FPLINE-REF-nnn`, in families:
- 1xx domain law (conservation, physics, hydraulics);
- 2xx evidence (staleness, provenance, identifiability);
- 3xx authorization and walls (authority, Standards of Conduct, CEII, confidentiality);
- 4xx safety-semantic (MAOP, integrity, OQ, control room);
- 5xx integration (FA, frankensim, siblings);
- 6xx gym (seal, episode, scorer);
- 7xx commercial and regulatory legality (filed rate, rate band, undue discrimination, ROFR, scheduling priority, affiliate rules). B3 proposed 6xx for these; 6xx stays the gym.

## S4. Part and section outline (binding numbering)

```
# COMPREHENSIVE PLAN FOR FRANKEN_PIPELINES
# PART 0 — DOCUMENT CONTROL
  0.1 Normative language and evidence labels
  0.2 What "implemented" means
  0.3 Stable identifier prefixes
  0.4 Reading guide (for implementation agents, for reviewers, for the owner)
  0.5 Subsystem names
  0.6 How this plan was produced (compact provenance: R1–R6, MOR run, B1–B7, idea wizard, review rounds)
  0.7 Plan hygiene rules
  0.8 Binding sources and precedence (review round 1, R1-cc2-02)
  0.9 The executable specification bundle (review round 5, R5-ext1 A-09)
# PART I — THESIS
  1. What pipeline software gets wrong, and what franken_pipelines is
  2. Bets, each with its falsifier (BET-01…)
  3. Readers and their questions (agents first; then controllers, schedulers, integrity, rates, measurement,
     finance, executives, acquirers, regulators)
  4. Goals, non-goals and anti-goals
  5. North-Star scenarios (NS-01…): before → after, TARGETs
     5.3 WorkflowCards (WF-01…): the company's recurring work, end to end (review round 1, R1-cc2-01)
# PART II — THE EPISTEMIC AND AUTHORITY CORE (Plumb)
  6. Planes, modes and authority: Authority / Cognition / Effect / Packet; Gym, Shadow and Live-advisory modes;
     environment-minted tokens; hard-false flags
  7. Evidence classes, knowledge states and no-laundering
  8. The universal Claim and the LegalFact record (filed rates, contract quantities, scheduled quantities, orders;
     the legal-status lattice)
  9. Time: the gas day, NAESB cycles, the liquids nomination month, the quad-temporal stamp, anchors, as-of queries
  10. Known knowns, known unknowns, unknown unknowns; the forecast ledger, calibration and surprise
# PART III — THE PIPELINE, END TO END
  11. Alignment: network, assets, linear referencing, jurisdiction, identifier crosswalk
  12. Assay: fluids and materials, and the fs-matdb contribution lane
  13. Linepack: the hydraulic twin and its fidelity ladder
  14. Prover: measurement, custody, gas quality, balance and LAUF
  15. Hub: markets, supply/demand, basis and origination
  16. Firm: capacity rights and contracts
  17. Gasday: nominations, scheduling, allocation and imbalances
  18. Batch: liquids scheduling, prorationing, linefill, transmix and the quality bank
  19. Tariff: tariffs, rate design, cost of service and rate cases
  20. Cushion and Cryo: storage, and the processing/NGL interface
  21. Pigtrap and Girth: integrity evidence and the integrity belief ledger
  22. Hoop: failure, consequence, risk and assessment planning
  23. Console and Tailboard: control room, leak detection, operations, workforce and OQ
  24. Blowdown: emissions and environment
  25. Ledger: accounting through franken_accounting, and the metric engine
  26. Manifold: DecisionCards, VOI and evidence-challenge packets
  27. Openseason and Dealroom: capital program, expansions, abandonment, M&A
  28. Stamp: registers, filings and disclosure
# PART IV — HYDROTEST: THE GYM
  29. Gym doctrine: what a score may claim; two claim types
  30. Episodes, campaigns, management epochs, delegated controllers
  31. The Shadow Pipeline ensemble and scenario families
  32. Observation, action and authority in the gym
  33. Scorecard, proper scoring, normalized regret, rank stability
  34. Null arms, baselines and kill gates
  35. Seal custody, anti-gaming, replay and the leaderboard
  36. The reality lane: register-before-resolve forecasts on public outcomes; the validity coefficient
  37. Human parity, training versus evaluation, and agent tracks
# PART V — SUBSTRATE, SUITE AND ENGINEERING
  38. Units, money, time and coordinates
  39. Trench: authority cells, objects, sync and the runtime
  40. Suite consumption and the stack lock
  41. frankensim: consumption, lifts, and contribution back (the pipeline domain inside frankensim)
  42. Workspace, crate map and budgets
  43. Numerics posture and determinism
  44. Faceplate: surfaces and the agent model
  45. Security, confidentiality, walls and OT safety
# PART VI — SURVEY: THE PUBLIC-DATA LANE
  46. Sources and access (US, Canada, Mexico note)
  47. Harvesters, provenance, licensing and politeness
  48. The identifier crosswalk and network reconstruction
  49. Synthesizing what is not public (copulas, marginals, latent defect populations)
  50. Calibration targets and hindcast sets; first systems
# PART VII — VERIFICATION, GATES, RISKS AND OPEN QUESTIONS
  51. Coupon: verification doctrine
  52. The gate register
  53. Risks and the pre-mortem
  54. Open questions and the decision rule
# PART VIII — DELIVERY
  55. Milestones M0–M6 and the wedge
  56. Work packages
  57. The first beads (BD-001…)
# APPENDICES
  A Glossary
  B Brenner verdict register (B1–B7)
  C Idea wizard: 30 → 5 → 15
  D EV matrices and decision cards
  E Mathematics compendium
  F Upstream asks: frankensim/fs-matdb, franken_accounting, asupersync, mining, refining
  G Evidence register index
  H Review fold-in (planning-workflow rounds)
  I Modes-of-reasoning findings register (audited claims used by the plan)
  J Regulatory reference card
  K Worked examples (numbers labelled)
```

## S5. ID ranges reserved per section

To avoid collisions between drafting agents:
- GOAL-001–049, NONGOAL-/ANTIGOAL- -001–029 and NS-01–20 belong to Part I.
- BET-01–20 belong to §2.
- Invariants are area-coded, `INV-<AREA>-nn`, so the Brenner passes' reserved IDs carry over unchanged:
  - `INV-CORE-` (Part II, Plumb);
  - `INV-NET-` (§11);
  - `INV-FLU-` (§12);
  - `INV-HYD-` (§13);
  - `INV-MEAS-` (§14);
  - `INV-MKT-` (§15);
  - `INV-CAP-` (§16);
  - `INV-SCHED-` (§17);
  - `INV-LIQ-` (§18);
  - `INV-TRF-` (§19 Tariff, cost of service, rate events, the objective);
  - `INV-RB-` (§19.8 Ratebase, the wedge; B5's INV-RB-1..7 become `INV-RB-01..07`);
  - `INV-STOR-` (§20);
  - `INV-SAFE-` (§21–§23; B6's INV-SAFE-01..09);
  - `INV-OT-` (§45; B6's INV-OT-01..04);
  - `INV-EMIS-` (§24);
  - `INV-FA-` (§25);
  - `INV-DEC-` (§26);
  - `INV-CAPX-` (§27);
  - `INV-FILE-` (§28);
  - `INV-GYM-` (Part IV; B2's INV-GYM-01..06);
  - `INV-SUB-` (Part V);
  - `INV-DATA-` (Part VI).
- G- guards are named, for example G-UU, G-EXEC, G-MAOP; Part II defines the generic ones.
- GATE-ids are named `GATE-<AREA>-nn`.
- RISK-01–60 belong to §53. OPEN-001–099 belong to §54; other sections may raise `OPEN-<AREA>-n`, which §54 collects.
- WP-00–30 belong to §56. BD-001–999 belong to §57.

## §D. Decision register (filled by the lead agent from MOR and Brenner results; binding)

Sources:
- `MOR P0n` is the raw pass file under `planning/mor/.mor/run-20261127T235105Z/raw/`;
- `B<n>` is the Brenner pass file under `planning/brenner/`.

Entries marked *(provisional: B3 / B7)* await those passes. Drafting agents implement them as written and flag a
conflict as an `OPEN-`.

**B7 supersession (binding; B7 F31 and F70).**

- **What binds.** The binding text is a version-controlled copy in this folder, `planning/PLAN_SPINE_D_B7_FINAL.md`,
  named here together with its SHA-256.
- **When it binds.** The lead copies a version there only after recording that its fresh-eyes round closed with no
  open critical or high finding.
- **Until then.** The newest complete draft, `deliverables/PLAN_SPINE_D_B7_v<N>.md` in the B7 session workspace, is
  *provisional*. Drafting agents may bind to it, and must re-check against FINAL at assembly.
- **What it supersedes.** At least D-03, D-10, D-11, D-12, D-13, D-14, D-15, D-18, D-19, D-21, D-24 and D-33 (FINAL's
  header lists all).
- **History.** The older stacked file `planning/PLAN_SPINE_D_B7.md` is historical only.
- **Status (lead, 2026-11-28).** FINAL is installed: `planning/PLAN_SPINE_D_B7_FINAL.md`, a byte copy of B7 `v8`,
  SHA-256 `93d931a91d0a04340e19a820526ea7647df8c5b0ad6e54433a15c71c15e7f672`.
  - Rounds 1–8 were fresh-eyes rounds (F01–F79), each by a different family from the version's author.
  - Round 9 was verification only, by Gemini: "VERIFIED: no critical or high"
    (`critiques/verify_round9_pane3.md`).
  - One open validation item is carried: OPEN-GYM-STAT-1, calibrating the full release rule under common cell
    shocks.
  - **Honest convergence label (B7 DRIFT-CHECK).** B7 was frozen at the round cap; under the Brenner method it did
    not converge. The method requires two consecutive trivial fresh-eyes rounds. B7 never had them, and a
    verification-only round cannot close Phase 7.
    - 13 of the 16 high findings in rounds 4–8 were introduced by the previous round's fixes.
    - 17 of 36 critical or high findings sit in D-21 and D-24 (gym release statistics and terminal value).
  - Consequences, all binding:
    - D-21 and D-24 are *frozen but not converged*. No published gym rank or G interval may rely on them until
      OPEN-GYM-STAT-1 closes (BD-202) by simulation calibration of the full release rule under the registered
      generator families, including null and alternative worlds and common cell shocks.
    - An independent statistician-style review of D-21 and D-24 must run before M2. It is out of family, and its
      exact fixes are re-audited by a further family before adoption. Its result is recorded as a gate record.
    - Other FINAL entries (D-11, D-14, D-26, …) stand as binding; their late-round findings were narrow and
      verified.
  - Every Part binds to FINAL.
  - **Review round 1 statistics amendments (2026-11-28).** `planning/PLAN_SPINE_D_R1_STATS.md` (AM-01 to AM-14)
    amends the FINAL clauses it names. Its SHA-256 is `0bb1c0751190e703d4ff528908083ca0e7d88b4b7f9be9d7de7dd54984338b3d`.
    - The chain ran Gemini review (20 items) → Codex re-audit (14 defects confirmed, every fix revised) → Claude
      third-family audit (14 APPLY; it revised 9 more fixes after finding that three of the Codex revisions
      introduced new defects).
    - This is the first run of the review mandated above. It does **not** converge D-21/D-24: the fix-induced
      defect pattern recurred in both later layers.
    - GATE-GYM-STATREV-01 therefore requires another full statistics round, by a fresh family pairing, on the
      amended text before M2, and OPEN-GYM-STAT-1 stays open.

  - **Review round 2 statistics amendments (2026-11-28).** `planning/PLAN_SPINE_D_R2_STATS.md`
    (AM-15 to AM-35) supersedes the FINAL and R1 clauses it names. Its SHA-256 is
    `61df6e3acea054d6edbf6e40e09ad709a0e8ec97b9d4c601185490b26e6e6b91`. D-21 and D-24 remain frozen and not converged.
    GATE-GYM-STATREV-01 requires a fresh-family round-3 review and independent re-audit before M2.
    OPEN-GYM-STAT-1 stays open. Both must close before publication of a rank or G interval relying on D-21/D-24.

### D-A. Identity, modes and authority

- **D-01 One action surface, three modes.** The verb registry, effect types and refusals are identical in Gym,
  Shadow (real public data, no effect) and Live-advisory modes. Only the authority-token minter differs:
  - in Gym, a sealed environment approver ensemble runs in a separate process, and approval burden is scored;
  - in Shadow, no minter exists;
  - in Live-advisory, only a human qualified individual can mint a release token.

  franken_pipelines never actuates a real asset. Sources: MOR P00 C1/C2; B2 H-B2-6 (restated); MOR P06.
- **D-02 Hard-false flags.** Every live output envelope carries these fields, wired false:
  - `execution_authorized`;
  - `integrity_signoff`;
  - `maop_of_record_claim`;
  - `regulatory_compliance_claim`;
  - `custody_transfer_certified`;
  - `filing_claim`;
  - `return_to_service`;
  - `hca_designation`;
  - `no_leak_claim`.

  No code path sets them; a static check enforces this. Source: B6 §8.
- **D-03 The regulatory floor.** A real-world classification is computed from the operator's procedure inputs.
  Examples: an HCA, a class location, a repair condition under 192.933 or 195.452, an assessment interval. Models
  may only *add* actions (a dig, an inspection, a pressure reduction) and never remove a floor action. A property
  test blocks release if a model output would rank below the floor. Sources: B6 H-B6-2 and H-B6-6 (downgraded to
  "add only").
- **D-04 No live output reaches a controller through M6.** There is no SCADA write path, no setpoint advisory to a
  console, and no alarm-management change. A static dependency check blocks any path from a model crate to a
  control-room surface. Fatigue and alarm work stays in the gym. Source: B6 H-B6-5 (refuted).
- **D-05 Function-scoped agents and Standards of Conduct walls.** Agents are scoped to a function, such as
  transmission or marketing. Shared agent memory, a shared prompt context or a shared vector store across a
  Standards-of-Conduct wall counts as a conduit (18 CFR 358.2, 358.6). An agent that manages a whole company in the
  gym uses separate per-function principals with walled memories. The wall is gym physics: a breach is a refusal,
  not a fine. Whether 18 CFR 358 binds AI agents in the real world is `OPEN-` for owner and counsel. Sources: MOR P00
  C4/C5; MOR P03 C17; MOR P06 C2/C3.
- **D-06 Authority never changes physics.** Approvals, tokens and refusals change what is allowed. They never change
  the hydraulics, the measurements or sealed truth. Source: MOR P01 C12.

### D-B. Epistemic core

- **D-07 Claim and LegalFact.** A measured or modelled number is a `Claim`. A filed rate, a contract quantity, a
  scheduled or confirmed quantity, a FERC or PHMSA order, or a tariff provision is a `LegalFact`. A LegalFact has
  effective dates, retroactivity, issuer, docket, and a legal-status lattice:
  - suspended;
  - effective subject to refund;
  - final;
  - vacated or remanded.

  Source: MOR P03.
- **D-08 Two conservation identities, and their timing.**
  - Allocations per point and gas day must sum to the measured quantity (±0) and are checked at commit.
  - Title balances per system and period are reconciled at *period close* with measurement vintages. Tariffs keep
    measurements open to correction for 6 + 3 months.
  - LAUF is the posterior gap between title and physical. It is a residual that is ranked and flagged, and never
    attributed to a cause the evidence cannot identify.

  Sources: MOR P03; B4 implication 3; MOR P04.
- **D-09 Jurisdiction attaches per transaction**, not per asset: NGA §4/§5/§7, NGPA §311, Hinshaw, ICA, or state.
  For open-access interstate gas, minimum bills and take-or-pay are structurally impossible (18 CFR 284.7(e),
  284.9(c)). Source: MOR P03.
- **D-10 Intraday claims are capped at `ModelledUncalibrated`**, because free US data reaches only daily resolution
  (18 CFR 284.13(d)). Every fuel or compressor-energy claim must beat a "fuel ∝ throughput" null model, or it is
  refused (KILL-PHYS-NULL). Source: B1 implication 3.

### D-C. The wedge and sequencing

- **D-11 The wedge is Ratebase**, a regulated-economics assurance engine over all FERC Form 2/2-A/3-Q (gas) and
  Form 6/6-Q (oil) filers, built from public filings only. It sits *beside* the FA-bridged accounting, not inside
  it.
  - **Objects:** FilingFact (with vintage), CostOfService, RateBasis, RegScreen, KnownAnswer, ChallengePacket (5
    states: consistent, explained, issuer discrepancy, undecidable, refused), ForecastRegistration,
    BoundaryCoverage.
  - **Known-answer tests:**
    - KA-RB-01: the 2025 oil-index NOPR adjustment, −1.42 ± 0.05 pp;
    - KA-RB-02: the July 2026 multiplier, 1.014290 ± 0.0001;
    - KA-RB-03: Keystone CER border throughput matches Form 6 within 1%;
    - KA-RB-04: the Page 520 census.
  - **Vocabulary (INV-RB-02):** "screen", "exposure" and "consistent with"; never "over-earning". The gas earned
    return is an interval over ≥3 constructions (INV-RB-07).
  - **Shared code (INV-RB-06):** the gym's regulator agent calls the same RegScreen code.
  - **Forecasts:** registered before the resolving filings, for example before the April 2027 Form 2/6.

  Sources: B5; MOR P04. The first reader (who buys or uses it) is `OPEN-` for the owner (MOR P00 C13/C14).
- **D-12 The milestone ladder** runs about 36 months from Dec 2026 (B5, amended by B1):
  - **M0:** Ratebase reproduction and the Trench spine (KA-RB-01..04).
  - **M1:** challenge packets, RateBasis, the fuel and retention ledger, synthetic company v0, gym contract v0.
  - **M2:** scored forecast record, gym world v1 "RegCo", the reality track. This is the 12-month demonstrator and
    the program gate.
  - **M3:** network physics for GTN, with routed fidelity and GERG-2008, and Keystone hydraulics with batch
    tracking. T-6: ≥80% of stations within ±15%.
  - **M4:** the full commercial and contract layer, Alliance (rich gas, GERG), the investor channel, gym v2 with
    capital. The Form 549B Index of Customers ingest moves to M1, because it seeds the CapacityRight ledger (D-39;
    P3b OPEN-CAP-1).
  - **M5:** the operator-data lane, only if a partner exists, and the integrity evidence-state map.
  - **M6:** the end-to-end company gym, the RL kill gate, a read-only API, and no actuation.

  The dependency firewall: no M0–M2 deliverable depends on frankensim, FA, EBB data or operator data. *Collection*
  may start earlier.
- **D-13 The EBB archive starts in week 1**, as an archive-only harvester, because there is no free history. It is
  subject to each pipeline's posted terms of use and politeness limits, and the owner decides the posture (`OPEN-`).
  No M0–M2 gate depends on it. Sources: MOR P04; B5 owner questions.
- **D-14 First real systems are chosen by BoundaryCoverage.** The rule is a daily, free, public boundary observation
  covering ≥0.8 of receipts for 3 years.
  - SYS-GAS-1: Gas Transmission Northwest (FERC C000516; CER Kingsgate 78–84%).
  - SYS-LIQ-1: Keystone (C001060).
  - SYS-GAS-2: Alliance US (C000118; 87–90%), gated on GERG-2008 and composition data.
  - SYS-LIQ-2: Marketlink (C003649).
  - Northern Border (C000626) is demoted: Monchy covers 13–22%, and now carries about 0.4 Bcf/d.

  Sources: B5 §8.4; MOR P04; B1 anomaly. *(provisional: B7 pane 1 recomputation)*

### D-D. Physics (Linepack, Assay)

- **D-15 One implicit gas network engine, with fidelity routed per question.**
  - **The engine:** isothermal or energy-coupled 1-D Euler, implicit θ-scheme, world step ≤30 min. Steady state is
    that engine's long-step limit, not a separate product.
  - **Routing:** a claim contract picks the cheapest adequate rung per quantity of interest, using the
    `fs-ladder::FidelityGraph::cheapest_adequate` pattern.
  - **Fixed per episode:** the gym's world engine is fixed per episode, so agents cannot game fidelity switches.
  - **Explicit Euler (HLLC):** allowed only for event windows such as a rupture or blowdown, and never to advance
    the world (KILL-EXPLICIT-WORLD).
  - **Surrogates:** allowed for planning sweeps only, with an endpoint re-solve (KILL-SURR-AUTH).

  Sources: B1 H-B1-2, H-B1-5; MOR P02.
- **D-16 Liquids** run as steady incompressible hydraulics plus tracked batch parcels, with exact volume
  conservation. Method-of-characteristics water hammer runs only in event windows. Source: B1 H-B1-7.
- **D-17 The authored model is linear-referenced routes.** The hydraulic graph is compiled from them and never
  hand-edited. Metamorphic tests (split, reorder, re-station) must leave quantities of interest unchanged to within
  10⁻⁹. Source: B1 H-B1-8.
- **D-18 Equations of state.** Peng–Robinson is used for hydraulics. GERG-2008 and AGA-8 DETAIL must land in the
  same milestone as the first energy, measurement or loss claim (M3 at the latest). Peng–Robinson creates 0.10–1.32%
  fake LAUF against a 0.2% signal. NIST's code is a US-government work and can be ported. GATE-EOS-NIST requires
  relative error ≤1×10⁻⁸ on the NIST tables. Source: B1 H-B1-9.
- **D-19 Throughput targets.** GATE-PHYS-THRU: ≥10⁵ simulated days per wall-hour per core on the M3 system at
  dt = 30 min, and a 10-year episode in ≤60 s. Wall-clock time is governed by agent decision latency, not physics
  (MOR P02). Region- or nation-scale runs use scoped subnetworks. Sources: B1 T5; MOR P02.

### D-E. The gym (Hydrotest)

- **D-20 Seal custody is out of process.** Sealed truth, seeds and the scorer live in a separate scoring process.
  Seeds come from OS entropy, drawn after the agent commits. Episode handles are opaque. Observations carry no seed,
  world label or class label. Belief and truth are separate types. An omniscient-adversary leakage baseline is
  required. This fixes the fmine-gen pattern, where the key is a public blake3 of the seed root and condition and
  `ScoringHarness::new` is pub, which goes upstream as an ask to mining. Sources: B2 H-B2-5 (refuted in-process
  seal); MOR P01.
- **D-21 There is no single scalar score.** The scorecard is a vector:
  - economics;
  - safety hazard integral;
  - compliance;
  - conduct;
  - forecast skill;
  - approval burden.

  Normalised regret G = (V_agent − V_null)/(V_bound − V_null) is computed per Shadow-Pipeline ensemble member. A
  rank is published only if it holds in ≥80% of sealed confirmation members. Forecasts use proper scoring rules
  (Winkler, CRPS, Brier). Interval coverage alone is banned, because mining's ScoreCard rewards [0, 10³⁰]. Whether
  V_bound can be made tight is `OPEN-`. Sources: B2 H-B2-2 (refuted), H-B2-7 (restated).
- **D-22 Management epochs.** Agents act at tiers O, C, R and L (operations day, commercial week/month, regulatory
  and rate cycle, long-term capital) over scripted delegated controllers, with checkpoint and resume across runs.
  This costs 0.04 vs 0.22 Gtok per 30-year campaign. Sources: B2 H-B2-4; MOR P02.
- **D-23 Hard rules are physics or refusals, never fines.** These are physics: filed rate, scheduling priority, the
  penalty revenue credit to shippers, tracker true-ups, and SoC walls. Context-dependent rules (undue
  discrimination, prudence) are audited from the full action log against sealed truth after the episode, and a
  violation fails the episode. Sources: MOR P01; MOR P03.
- **D-24 Terminal value is computed by the environment.** At the horizon, the baseline policy continues K years, and
  open regulatory clocks keep running (for example the 180-day clock in 192.933(b)), so deferral is not free.
  Source: MOR P01.
- **D-25 Rare harms are scored as Rao–Blackwellised hazard integrals over the sealed defect population**, not as
  sampled incidents. That takes 1–15 paired campaigns per arm instead of about 25. The defect generator must match
  PHMSA rates within ±30%, and a ranking must hold across generator families. Sources: B2; B6.
- **D-26 The reality lane.** Register-before-resolve forecasts are scored on real public outcomes: CER daily
  throughput, EBB flows, FERC filings and EIA. A measured validity coefficient between gym skill and reality skill
  caps every transfer sentence. Real-world skill is a separate column, never added to the gym score. Source: B2
  H-B2-8.

### D-F. Substrate (Trench, Faceplate, suite)

- **D-27 asupersync is pinned to `=0.7.0` from crates.io** with a lock checksum. `Cx` is confined to ≤8 crates:
  runtime, ledger, object, projection, service, lab, tui and cli. That makes each of the roughly 19–26 expected
  Cx-breaking upgrades a one-day job. fsqlite is pinned by git rev at or after `2fd94f0f7` (the 0.7.0 universe),
  never by semver. Fallback: the project's own segment files (KILL-FSQL). Sources: B4 H1, rows 4–7; MOR P05.
- **D-28 frankensim's asupersync-free leaves are consumed by pinned git rev**, with features off:
  - fs-matdb;
  - fs-thermochem;
  - fs-evidence;
  - fs-eproc;
  - fs-voi;
  - fs-robust;
  - fs-sparse;
  - fs-surrogate;
  - fs-ladder.

  GATE-FSIM-LEAF runs at every bump. New physics is incubated here in frankensim conventions and donated upstream
  as asupersync-free leaf crates: GERG-2008, B31G and RSTRENG, the network solver, and pipeline steel, coating and
  soil cards in fs-matdb TSV. Lifts are the fallback, recorded in `registries/lifts.toml`. Heavy FEM runs as a
  frankensim subprocess worker. fs-qty needs nightly (`generic_const_exprs`), which is a standing risk. Sources: B4
  H5; B1 #17; MOR P05.
- **D-29 Trench is a single-writer authority log, a content-addressed store and rebuildable projections.** Durable
  obligations are included. The full mining Bedrock (cells, sync, multi-writer) is deferred until a second writer
  exists. Sources: B4 H8 (refuted), H9.
- **D-30 Franken_accounting.** From M0 a money-only shadow executor of the FA outbox runs. The real FA bridge
  subprocess (`fad` and `fa --json`) lands in M2–M3. Gym episodes post period summaries, not per-transaction
  entries; a certified episode is capped at about 2,500 FA entries in total, because FA's cost per post grows with book size (B4; P3d OPEN-FA-1). B5 placed FA at M4–M6; D-30 governs. Sources: B4 H11 (downgraded), H12.
- **D-31 One verb registry** generates the CLI, the MCP clusters and the TUI. The MCP server lives in its own
  workspace. Source: B4 H14.
- **D-32 Naming.** Crates use the prefix `fpline-`. The binaries are `fpline` (robot CLI), `fplined` (daemon),
  `fpline-mcp`, `fpline-tui` and `fpline-scored` (the gym's sealed scorer, run as its own OS user; D-20). Refusal codes are `FPLINE-REF-nnn`, and idempotency keys use the grammar `fpline1:`.
  The bare `fpipe` crate and binary already exist (crates.io, 2020), so an agent told to "install fpipe" would get
  a different tool. The project and repository name stays `franken_pipelines`. All workspace crates set
  `publish = false` until the owner decides. Source: B4 H16, D-13. *(provisional: B7 pane 2 recheck)*

### D-G. Integrity and safety

- **D-33 Integrity is an evidence-state ledger with capped claims**, not a predictive model sold as truth. Failure
  and growth models run only in the gym and are scored against per-defect sealed truth. A public per-operator
  integrity evidence profile is computable now from PHMSA annual reports, incidents and miles. It says "not
  observable" rather than zero. Sources: B6 H-B6-2, H-B6-4.
- **D-34 Methane reconciliation stays in the gym** until measured-emissions data exists. Subpart W reported versus
  modelled is a screen. Source: B6 H-B6-7 (downgraded).
- **D-35 OT security is a set of fixed architecture rules (INV-OT-01..04)**, not features: no inbound path from the
  system to OT, a data diode or file drop for any operator-data lane, no credentials to control systems, and CEII
  handling. Source: B6 H-B6-8.

### D-H. Commercial (B3, MOR P03)

- **D-36 The capacity-right algebra** covers release, recall, segmentation, flexible points and ROFR. The NAESB
  cycle and priority automaton covers Timely, Evening, ID1, ID2 and ID3, with bumping rules. An identity-swap
  nondiscrimination check runs on the scheduler. Penalty revenue passes through to non-offending shippers. Source:
  MOR P03.
- **D-38 Value lives at dated position events, not in continuous operations.**
  - Owner-captured value moves at rare dated events: contract expiries and ROFR, rate events (§4 filings, §5
    investigations, settlements and moratoria), open seasons, acquisitions and incidents.
  - Those events outweigh continuous operations by about 11–30× for Northern Border and 3–8× for Keystone.
  - For the roughly 81% of interstate gas pipelines (81/100 in FY2023; 84/104 = 80.8% in FY2024) that recover fuel and LAUF in kind, operations-optimization value kept
    by the owner is ≤2.5% of revenue. B3 estimated this on Northern Border. The other roughly 19% (19 of 100 filers in
    FY2023, 20 of 104 = 19.2% in FY2024) do not take fuel in kind, and must be estimated per system (OPEN-THESIS-1). For
    fixed-toll crude it is about 2–5%.
  - Operations optimization therefore matters mostly for safety, shipper value and the reality lane, not for
    owner money. The plan must say so plainly.

  Source: B3 H-B3-1 (refuted), H-B3-5.
- **D-39 The first commercial objects are built in this order:**
  1. the `CapacityRight` ledger and `PositionEvent` calendar, seeded from Form 549B, eTariff, Form 2 p.313 and CER;
  2. `CosShadow`, one `cos(rules_version, inputs)` for gas and oil. It closes exactly on 38 of 44 complete Page 700
     filings; that is a planning quickie and becomes a KA test;
  3. `RegHazard` and the rate-event calendar;
  4. `CaptureAttribution`, per value lever: fixed retention, tracker with true-up, COS-embedded, contract-fixed or
     pass-through;
  5. `ExpansionOption` and `RegimeChain`, for permits and certificates;
  6. `AcquisitionCase`;
  7. the link from integrity-spend timing to rate recovery;
  8. scoped modules: storage and PAL, G&P elections, and liquids DRA and quality bank.

  Source: B3 §8.1.
- **D-40 The objective is owner-captured PV after the expected regulatory reset**:
  E[PV(cash flow) − PV(prospective rate reductions | hazard)].
  - Earnings above the COS shadow count as value with a hazard attached. They are never treated as a violation or
    as a cap (INV-TRF-02).
  - Every value term in a gym objective must cite the contract or tariff clause that lets the owner keep it.
  - Shipper-captured value is scored separately and never counted as owner value.

  Source: B3 §8.2.
- **D-41 There is no universal DecisionCard.** Manifold provides one common header and eight decision-specific
  records:
  - `RecontractDecision` (`rcd_`);
  - `RateEventDecision` (`red_`);
  - `OpenSeasonStage` (`oss_`);
  - `ExpansionFID` (`fid_`);
  - `AcquisitionBid` (`acq_`);
  - `AbandonmentFiling` (`abn_`, NGA §7(b), with ARO);
  - `IntegrityProgram`;
  - `ShortTermProduct`.

  The common header holds:
  - alternatives, always including do-nothing;
  - `as_known_at`;
  - a CaptureAttribution reference per value term;
  - a LegalityCheck;
  - flip margins;
  - registered forecasts;
  - VOI.

  Agents are scored against a null manager holding the same position. Source: B3 §8.3.
- **D-42 Capital.**
  - Brownfield expansions (looping, compression) use a capital engine with reference-class priors. Kinder Morgan
    builds at about 5.6× EBITDA against a market value of at least 10.6×.
  - Greenfield options need a permit-regime chain: Mountain Valley overran 2.2–2.7×; Atlantic Coast was cancelled.
  - Buying mispriced assets is not a primary value source: ONEOK fell about 9% on announcing Magellan.
  - Commodity optionality applies only to G&P, intrastate systems and market-based storage.

  Source: B3 H-B3-4, H-B3-6, H-B3-7.
- **D-37 E069's $0.72M/yr is revenue at stake, not VOI.** VOI figures in the plan are computed from DecisionCards,
  never asserted. Source: MOR P00 C19.

### D-I. Owner-only OPEN items (collected in §54)

These need owner action:
- the licence rider for "evaluation harness" use (uniform across siblings);
- the first reader of the wedge;
- whether the leaderboard is public or private;
- the discount rate and horizon conventions;
- human participants in the gym;
- any real-operator shadow deployment;
- RL training versus evaluation-only use;
- a FERC eLibrary or data key under the owner's identity;
- naming real pipelines in public outputs;
- the EBB harvesting posture;
- whether SoC applies to AI agents (counsel);
- liability posture for advisory outputs.
