RESULT_STATUS: MATERIAL_INCREMENT

# P03-B6-commercial-transfer — Analogical transfer of franken_mining machinery to the pipeline commercial and regulatory layer

Run `20261127T235105Z`. Operator: analogical transfer with explicit breakpoints, plus dependency tracing. Scope: PQ-3.
Downstream consumer: the commercial, contract, tariff and accounting chapters of the plan.

## WHAT I CHECKED

**Case and digests (read directly).**
- `planning/mor/MOR_CASE.md` in full (Decision Contract, E001–E075, assumptions, PQ-1…PQ-8).
- R3 §0 (conventions, Claim vocabulary) and §8.1–8.4 (transplant list, caution list; E011).
- R4 §0–§1 (cross-cutting machinery, E074), §4 (Touchstone and the `Prover` analogue, E008), §5 (Bullion, FA bridge,
  metric engine, the `Tariff` analogue; E009, E075), §6 (DecisionCards/VOI and `Manifold`), §7 (CapitalProgram,
  RegulatoryRegime chain, H-RATE and `OpenSeason`), §9 (synthesis, refusal families).
- R5 §D.8 (FA adaptation), §E (40-row accounting needs matrix, E041), §F (asks F-1…F-22, E042).
- R2 §6.2 (Bedrock cells, E029), §8 (Bedrock mapped onto a pipeline company), §9 (gym contract and the refining
  boundary, E031, E033).
- R6 §3.2 (eTariff), §3.8–3.9 (Form 549B/549D), §3.15 (oil index), §4 (EBB postings; E051).
- DR §"Industry mechanics … contracts" (E061) and §"Regulation …" (E064).

**Mining plan sections I map from (read directly in
`/Users/jemanuel/projects/franken_mining/COMPREHENSIVE_PLAN_FOR_THE_DESIGN_OF_FRANKENMINING.md`).**
- §6.1–6.5 (planes, quad-temporal time, identity, INV-001…INV-016): L517–616.
- §7.1–7.3 (evidence classes, knowledge states, NL-1…NL-8) and §8.1–8.3 (Claim struct, guards): L618–757.
- §20.2 (conservation law INV-005, "no plugs"): L3975–3996.
- §21.6 (metric engine doctrine): L4473–4500.
- §22.1 (DecisionCard doctrine): L4806–4822.
- §26.1–26.3 (one authority mechanism, cells, census rule, fencing): L5808–5884.
- §30.4 (agent model): L6818–6833.
- §31.1 (MNPI walls, taint lattice, public lane): L6891–6928.

**Primary regulatory text (NEW EVIDENCE, fetched 2026-11-27).**
- The eCFR web pages redirect bots to an unblock page. The eCFR versioner API works with compression. Command,
  run in `…/scratchpad/mor_repro/P03-B6-commercial-transfer/dl/`:
  `curl -s --compressed "https://www.ecfr.gov/api/versioner/v1/full/2026-11-25/title-18.xml?part=<P>&section=<S>"`
  for §§ 284.7, 284.8, 284.9, 284.10, 284.12, 284.13, 284.102, 284.122, 284.123, 284.221, 284.224, 154.1, 154.112,
  154.501, 342.1–342.4 and 358.1–358.7. Title 18 was up to date as of 2026-11-25 per
  `https://www.ecfr.gov/api/versioner/v1/titles.json`. Text was extracted with `sed 's/<[^>]*>/ /g'`. These
  citations are tagged **[V-eCFR]** below.
- FERC Order No. 809 (80 FR 23198, 2015-04-24), full text from
  `https://www.federalregister.gov/documents/full_text/text/2015/04/24/2015-09275.txt`: ¶72–73 (scheduling
  priority), Table 8 (intraday cycles), and the Timely/Evening comparison table. Tagged **[V-FR809]**. Caveat:
  §284.12(a)(1) now incorporates NAESB WGQ Version 4.0 (2023). I did not verify that Version 4.0 left the 2015 times
  unchanged.
- 15 U.S.C. 717c (NGA §4) and 717d(a) (NGA §5) via law.cornell.edu, fetched through a summarising tool. Tagged
  **[S-USC]**: the quoted phrases are reliable, the surrounding paraphrase is secondary.
- Oil index: a web search returned FERC's index page, the RM26-6-000 news release and law-firm notes (2026-04-24
  final rule, PPI-FG − 0.55%, multiplier 1.014290). Tagged **[S]**. Derivation check against R6 §3.15's PPI-FG values:
  262.8 / 257.7 − 0.0055 = 1.0142905 (`python3 -I -c "print(262.8/257.7-0.0055)"`). This matches 1.014290.

**Not verified in this pass, and tagged [U] where used.**
- FERC's negotiated-rate policy statement (only its existence is attested, by the 284.13(b)(1)(viii) and (c)(2)(vii)
  flags).
- NAESB confirmation "lesser-of" and PDA/OBA allocation mechanics.
- The gathering exemption in NGA §1(b).
- The ICA common-carrier and prorationing duty.
- Quality-bank formulas.
- 18 CFR Part 1c (anti-manipulation).
- Whether an AI agent is an "employee, contractor, consultant or agent" under 358.3.

## CANDIDATE CLAIMS

### P03-B6-commercial-transfer-C1 — Transfer verdict matrix
- **Type:** deductive.
- **Statement.** Of the mining mechanisms named in PQ-3, seven transfer with their invariant intact but need named
  adaptations, three break at a specific point, and none transfers verbatim into the commercial layer:

  | Mining mechanism (source) | Commercial target | Invariant kept | Breakpoint |
  |---|---|---|---|
  | Authority cells, fencing, census rule (MP §26.1–26.3) | contract, rights, nomination, scheduling and tariff registers | one writer per (context, scope) and epoch; corrections supersede | the facts are multi-party: nominations are shipper-authored, confirmations need the upstream and downstream operators, orders are FERC-authored. These come in as *foreign-authority* records. Writing them is not a company-cell commit (C2, C7). |
  | Conservation at commit, INV-005 (MP §20.2) | gas account and title ledger | refuse, never plug | per-shipper balances are tautological: an imbalance is defined as the residual. The check must move to allocation completeness and to system title vs physical (C2). |
  | Claim, evidence classes, NL-3 (MP §7–§8) | rates, MDQs, scheduled quantities, orders | no naked numbers | legal facts are *constituted* by an authority act. NL-3 ("attestation is not evidence") and the evidence-class order do not type them (C3). |
  | Reconciliation posterior (MP §20; R4 §4.10) | allocation and imbalances | joint estimate; identifiability refusal | the binding allocation is the output of a contract rule, not the posterior. The posterior is parallel evidence (C4). |
  | FA bridge (R4 §5.3; R5 §D.8) | billing, settlements, rate refunds | slot automaton, keys, Merkle folds, evidence triple | none new beyond R5's F-1…F-5. Refund interest (154.501(d)) is pack logic (C11). |
  | Metric engine, "one function, two inputs" (MP §21.6) | cost of service, rate design | rules as versioned data | the output becomes a *price* through a litigated proceeding. "Never an objective" is not enough (C11). |
  | DecisionCards/VOI (MP §22) | recontracting, open season, rate-case timing, discount decisions | do-nothing alternative, flips, weakest colour, no authorization field | cards cannot run per-cycle scheduling. Their alternatives need a relational nondiscrimination filter (C8). |
  | CapitalProgram and CountryRegime chain (MP §23) | expansion, recontracting, the regime chain | two-stage recourse; shared scenario index | jurisdiction attaches to a *transaction*, not a location (C5). Contract roll-off follows ROFR and pregranted abandonment (C6). |
  | MNPI walls and taint lattice (MP §31.1) | Standards of Conduct (Part 358) | wall-scoped projections; monotone taint; access events | function-based roles, no "Released" transition, a transparency remedy, and conditional applicability (C9). |
  | Durable obligations OB-* (MP §26.7) | regulatory and NAESB clocks | durable, receipted obligations | none. They transfer intact (C14). |
  | Registered forecasts (MP §6.5 INV-008) | billing determinants, renewal, release, throughput | register before resolve | none for scoring. A forecast filed in a rate case is also a legal position (C11). |
  | Protocol automata as data (MP §26.9 A1) | NAESB cycles, rate filings, releases | reachability, cancel edges, a single `step` table | none. This is the strongest positive transfer (C7, C12). |

- **Scope.** The commercial and regulatory layer only. Physics, integrity and the control room are out of scope.
- **Evidence.** E004, E005, E008, E009, E011, E029, E074, E075; the MP lines listed under WHAT I CHECKED; [V-eCFR];
  [V-FR809].
- **Inference.** For each mapping I asked what the invariant quantifies over and whether the pipeline object has the
  same structure. The breakpoints are where it does not. The detail is in C2–C14.
- **Assumptions.** The mining plan's mechanisms are as written. They are a plan, not a verified implementation (B7
  refuted 8 of 24 of its hypotheses, E007).
- **Alternative/defeater check.** Competent null: "transfers without material breakpoints". This is rejected
  because C2, C3, C4 and C5 each identify an invariant that would produce wrong outputs if copied verbatim. I also
  checked the opposite: "mining machinery is irrelevant to the commercial layer". This is rejected because
  automata-as-data, obligations, walls and the FA bridge transfer with their invariants intact.
- **Resolution.** Each row resolves through the claim it cites.
- **Materiality.** High. It sets which parts of the plan's commercial chapter can cite the mining plan, and which
  must be written fresh.
- **Uncertainty basis.** Row-level, from C2–C14.

### P03-B6-commercial-transfer-C2 — Move conservation-at-commit to where it is not tautological
- **Type:** deductive.
- **Statement.** If INV-005 is applied per shipper ("receipts − deliveries − fuel − Δposition = 0, else refuse"), it
  is vacuous, because the shipper imbalance *is defined* as that residual. Mining's own tautology guard
  (R3 §8.1 item 13) flags exactly this.

  The commercial layer has three conservation laws that are non-tautological and checkable at commit:
  1. **Allocation completeness**, per point and gas day: Σ_shippers allocated + operator or OBA account = measured
     point quantity, *exactly*. Refuse otherwise.
  2. **Title double-entry in kind**, per system and period: Δ(Σ shipper positions) + Δsystem gas + Δretained fuel
     = net allocated receipts − deliveries, exactly, in energy units.
  3. **Title vs physical**: the system title total vs the physical inventory estimate (linepack and storage
     posterior). Its residual is LAUF. LAUF is a posterior with an interval, never a plug, as in E008.

  Shipper imbalances are first-class *positions* that are netted, traded, cashed out or carried. They are not
  violations.
- **Scope.** Gas transmission, storage and gathering. Liquids carry an analogous over/short and linefill title (R4
  §4.10), not verified here.
- **Evidence.**
  - E008.
  - R5 §E row 27 and §E.3, where the "GasOwedShippers" residual per party *is* the imbalance.
  - MP §20.2 L3975–3996.
  - [V-eCFR] 284.12(b)(2)(i): OBAs are mandatory "at all points of interconnection" with another interstate or
    intrastate pipeline.
  - [V-eCFR] 284.12(b)(2)(ii): netting across a shipper's contracts and trading between shippers.
  - [V-eCFR] 284.12(b)(2)(iii): PAL or other imbalance-management services where there are penalty provisions.
- **Inference.** A conservation check carries information only where the residual is *not* defined by the check.
  Allocation completeness and title balance are accounting identities over independently written records: the
  meter, the allocation and the title ledger. Title vs physical compares two independent estimates.
- **Assumptions.**
  - The PDA/OBA practice: the point operator's account absorbs the scheduled-vs-measured difference at
    interconnects [U].
  - Positions are kept in energy units (Dth). FA cannot enforce this today (F-1, E042). The title ledger therefore
    lives in an fpipe authority cell, with FA money-only, as in mining's interim posture (R4 §5.3).
- **Alternative/defeater check.** "Model the imbalance as a stock term, and INV-005 then holds as written." That is
  true, but it makes the per-shipper check an identity that can never fire. The defeater confirms the claim rather
  than refuting it. Second check: R2 §8 maps CELL-FLOW to "receipts − deliveries − fuel − LAUF − Δlinepack = 0 …
  else refusal". With LAUF as a free term, that is also tautological unless LAUF is bounded by a posterior. Bounding
  it by a posterior is E008's design, so (3) agrees with E008.
- **Resolution / reversal.** Reverse if a real tariff's GT&C shows allocations that do not exhaust measured
  quantities at a point (for example, an unallocated residual that is neither operator- nor OBA-absorbed). Test: read
  the allocation and OBA sections of three eTariff GT&Cs (R6 §3.2).
- **Materiality.** High. This sits in the authority model and identifier spine, the most expensive things to
  reverse (Decision Contract, Changeability).
- **Uncertainty basis.** The regulatory text is verified. The PDA/OBA mechanics are [U].
- **The plan text must assert:**
  - "Shipper imbalances are positions, never conservation failures."
  - "Commit-time refusal applies to allocation completeness per point-day and to title double-entry per system-period."
  - "LAUF is the title-vs-physical residual, estimated as a posterior."
  - Refusal codes must distinguish `FPIPE-REF-1xx allocation-incomplete` from `title-unbalanced`.

### P03-B6-commercial-transfer-C3 — Legal facts need their own record type, not the Claim
- **Type:** deductive.
- **Statement.** Rates on file, contract MDQs, scheduled quantities, released-capacity awards, certificates and
  orders are *performative* facts. They are true because an authorised party performed an act, not because
  something was measured.

  Mining's Claim machinery does not type them:
  - NL-3 says a signature changes `authority`, never knowledge. For these facts, the act *is* the fact.
  - The evidence-class order (Measured > Derived > …) has no correct slot for "FERC accepted tariff record X,
    effective subject to refund".
  - A mandatory UU term on an MDQ is meaningless.

  They need a separate `Entitlement`/`LegalInstrument` record with these parts:
  - an issuing authority act, citing the order or accepted tariff record or executed contract;
  - a legal-status lattice: filed → suspended → effective subject to refund → accepted/final; also rejected,
    superseded, on rehearing, vacated;
  - effective intervals that are bitemporal (as-effective vs as-known);
  - retroactivity semantics, because refunds change the economics of past periods.

  Claims then attach to these records' *economic consequences* and *forecasts*: renewal probability, refund
  exposure, release value.
- **Scope.** The commercial and regulatory registers.
- **Evidence.**
  - MP §7.1 L637–640 (NL-3) and §8.1 L677–701 (the Claim struct).
  - MP §6.3 L586–587: mining already says "ownership, tenure and fiscal records have no sampling lag and carry only
    the bitemporal core". That is a precedent for non-Claim records, but only as inputs.
  - [S-USC] NGA §4(e): suspension "not … longer … than five months", then effective with refund "with interest".
  - [V-eCFR] 154.501(a),(d): refunds plus quarterly-compounded interest at the average prime rate.
  - [V-eCFR] 284.123(b)(2)(i)–(ii): §311 rates are collected "subject to refund", then deemed fair and equitable
    after 150 days absent action.
  - [V-eCFR] 342.3(a): an index change to a rate under investigation takes effect subject to refund.
- **Inference.** "Effective subject to refund" is a known legal state with a contingent cash consequence. Folding it
  into `KnowledgeState` (estimated, conflicted …) would conflate legal status with epistemic status. Folding it into
  `Representation::Category` loses the quantity.
- **Assumptions.** The plan keeps mining's Claim type for estimates. That is right for the cognition plane.
- **Alternative/defeater check.** "Use `Closed(point mass)` with evidence `Measured` and `authority: Attested`."
  This is rejected: it asserts a measurement that never happened, and it cannot carry a status transition (suspended
  → effective) without editing. I also checked whether the mining plan's CELL-RSV register plus `CompetentPersonAct`
  (R4 §8) is a sufficient template. It is close: an attested act plus a register. But that register is quarterly and
  advisory ("FrankenMining never classifies"). Pipeline legal records are the operating core: millions of
  scheduled-quantity records per year (R5 §D.8 estimate of 10⁴–10⁵ contract-point-days per month), and the system
  itself authors many of them (the pipeline schedules).
- **Resolution / reversal.** Reverse if a prototype encodes 50 real eTariff records with status histories (R6 §3.2
  exposes Effective, Pending, Accepted, Superseded) as Claims without new fields or editing. Otherwise adopt the
  separate type.
- **Materiality.** High. This is the authority and epistemic model, cost rank 1 to reverse.
- **Uncertainty basis.** The structural argument is deductive. The status vocabulary needs eTariff confirmation.
- **The plan text must assert:**
  - "Legal instruments and entitlements are authority-plane records with a legal-status lattice and bitemporal
    effective intervals. They are not Claims."
  - "Claims about their consequences cite them."

### P03-B6-commercial-transfer-C4 — Allocation is a contract rule; the reconciliation posterior is parallel evidence
- **Type:** deductive.
- **Statement.** The commercially binding allocated quantity is the output of the method the contract or point
  agreement specifies: ranked, pro rata, operator-take-all or OBA, or well-test-based in gathering. It is *not*
  Touchstone's posterior.

  The plan should carry two named quantities per point-day:
  - `alloc_binding`: a rule output, which is a legal fact (C3);
  - `flow_estimated`: the posterior, which is a Claim.

  Their gap is a Claim. It feeds prior-period adjustments, disputes and VOI for check meters. It must never
  overwrite the binding value. This is mining's "book vs physical as separately named parameters" (R3 §8.1 item 12),
  promoted to a hard rule.
- **Scope.** All allocation in gas and gathering. Liquids custody tickets are analogous [U].
- **Evidence.** E008; R4 §4.10 (producer allocation and REF-104; "the allocation decides producer revenue under POP
  and keep-whole"); E061 (the four ledgers: nominated, scheduled, measured, allocated); [V-eCFR] 284.12(b)(2)(i).
- **Inference.** Money moves on the binding allocation. A posterior that silently replaced it would move revenue
  between parties without a contractual act. That is a false-certainty number reaching money, the worst loss
  (Decision Contract).
- **Assumptions.** Allocation methods are contractually specified [U, standard practice].
- **Alternative/defeater check.** Some gathering contracts specify an estimation-based allocation (theoretical
  allocation from well tests). Then the posterior *is* the rule. That is consistent: the rule names the estimator
  and its version, and the result is still a rule output with a version.
- **Resolution.** Confirmed if three eTariff GT&C allocation sections each name a method. Reversed if any make the
  pipeline's best estimate binding without a named method.
- **Materiality.** High for the money path and the gym reward.
- **Uncertainty basis.** The contractual-method premise is [U].
- **The plan text must assert:**
  - "Reconciliation posteriors never become binding allocations."
  - "A change to a binding allocation is a prior-period adjustment with a cited method and evidence."

### P03-B6-commercial-transfer-C5 — Type jurisdiction per transaction, and gate rule sets on it
- **Type:** design_option.
- **Statement.** Mining's `CountryRegime` is per location and shared by every asset in that country (MP §23.4;
  R4 §7.2). Pipeline jurisdiction attaches to the *service or transaction*. The same physical intrastate system can
  provide state-jurisdictional service and NGPA §311 service. Whether a transaction is "on behalf of" an interstate
  pipeline or LDC turns on custody or title (284.122(d)). A Hinshaw pipeline can do §311-type service only with a
  blanket certificate (284.224(g)).

  **Mechanism.** A `JurisdictionalBasis` is computed per (facility class × service × counterparty status ×
  certification). Its values:
  - NGA-interstate (Part 284 B/G);
  - NGPA-311 (Subpart C);
  - Hinshaw-blanket (284.224);
  - ICA-oil (Part 342);
  - state-intrastate;
  - gathering-state [U];
  - `Refused(Undetermined)`.

  The basis switches on the matching rule sets: the rate method, the contract-term grammar (C10), Part 358
  applicability (C9), the posting duties (C13) and the regime chain.
- **Scope.** All services in scope (E001).
- **Evidence.**
  - [V-eCFR] 284.102(d)–(e) and 284.122(d): custody, title and certification tests.
  - [V-eCFR] 284.123(b): the §311 rate election (state-derived or FERC-approved; 150-day deemed approval).
  - [V-eCFR] 284.123(g)(9): five-year periodic review.
  - [V-eCFR] 284.224(b),(g),(h)(1): the Hinshaw definition and the blanket requirement.
  - [V-eCFR] 358.1(a) and 358.3(k)(3): Part 358 applies only to Part 284 B/G pipelines with marketing affiliates,
    and excludes market-based-rate storage.
  - E064; R6 §3.2 (eTariff programs: NGA Gas, NGPA Gas, Oil); R6 §3.9 (Form 549D).
- **Dependencies.** The identifier crosswalk (E057); a facility classification register; C3 legal records
  (certificates).
- **Cheapest prototype.** A rule table plus a classifier over about 50 real tariff records sampled from eTariff,
  predicting their program label. Undetermined inputs refuse.
- **Promotion threshold (TARGET).** ≥ 95% agreement with eTariff program labels on the sample, and zero silent
  assignments for records whose inputs are missing (they must refuse).
- **Retirement threshold (TARGET).** If more than 20% of sampled services need per-pipeline exceptions, fall back to
  a curated per-service jurisdiction attribute with provenance.
- **Alternative/defeater check.** "Per-pipeline (per-company) jurisdiction is enough." This is refuted by the
  transaction-level tests in 284.102(d) and 284.122(d) and by the intrastate/§311 dual service implied by
  284.123(c).
- **Materiality.** High. A wrong basis activates the wrong price, contract and conduct rules. That risks an illegal
  "most money" strategy (PQ-3's stated concern).
- **Uncertainty basis.** The rules are verified. Classifier feasibility is untested.

### P03-B6-commercial-transfer-C6 — A capacity-right algebra with a rights-conservation invariant
- **Type:** design_option.
- **Statement.** Firm capacity is a divisible, path-dependent, recallable, resaleable right over shared
  infrastructure. Mining has nothing like it: tenure is not split by path and day, and is not resold daily.

  **Mechanism.** `CapacityRight{contract, segment-path, primary points, MDQ, term, rate basis}` with these operations:
  - **segment** (284.7(d));
  - **flex points** (284.221(g),(h));
  - **release**: permanent or short-term; prearranged or biddable; the price cap applies to releases over one year,
    with no cap at ≤ 1 year or for AMA payments (284.8(b)(2)); bidding exemptions for AMAs, retail-access marketers,
    over one year at maximum rate, and ≤ 31 days (284.8(h)(1)); a 28-day hiatus on rolling over ≤ 31-day releases
    (284.8(h)(2)); allocation to the highest rate (284.8(e));
  - **releasing-shipper liability survives**, with net proceeds credited to its reservation charge (284.8(f));
  - **recall and renominate** at each nomination opportunity (284.12(b)(1)(ii)(B));
  - **replacement-shipper contract** within one hour (284.12(b)(1)(ii)(A));
  - **ROFR match**: eligible only for contracts of ≥ 12 consecutive months at maximum rate; the incumbent matches the
    longest term and the highest rate up to the maximum (284.221(d)(2));
  - **pregranted abandonment** at term end otherwise (284.221(d)(1)).

  **Invariant.** Per contract × segment × gas day, Σ exercisable entitlement across the releasing shipper and all
  replacement shippers ≤ contract MDQ, and every derived right traces to its parent. Refuse at commit otherwise.
- **Scope.** Interstate gas transport and storage under Part 284 B/G. Oil line-space rules differ (C12).
- **Evidence.** [V-eCFR] 284.7(d), 284.8 (all paragraphs), 284.12(b)(1)(ii), 284.221(d),(g),(h); E011; E051; R6 §3.8
  (549B as the contract ladder).
- **Dependencies.** C3 (rights are legal records), C7 (the nomination automaton consumes rights), the identifier
  spine (contract numbers and location codes, 284.13(f)).
- **Cheapest prototype.** A pure-function crate plus a property-test harness: 10⁴ random operation sequences, and a
  hand-built known-answer corpus of release scenarios, one or more per numbered 284.8 provision.
- **Promotion threshold (TARGET).** Zero invariant violations in 10⁴ sequences. Every corpus case matches its 284.8
  outcome. Encoding the release sections of three real GT&Cs needs no code change.
- **Retirement threshold (TARGET).** If more than one of three GT&Cs needs bespoke code, demote the algebra to a
  per-tariff rules engine with the invariant kept as a post-check.
- **Alternative/defeater check.** "Capacity is just a contract attribute (MDQ)." This is rejected: release, recall
  and segmentation create concurrent derived rights on the same capacity-day, and payment liability stays with the
  parent (284.8(f)). A flat attribute cannot express that or check it.
- **Materiality.** High for any "most money over the long term" objective. Release and ROFR shape the value of the
  contract ladder.
- **Uncertainty basis.** The regulatory text is verified. Per-pipeline GT&C variation is unknown.

### P03-B6-commercial-transfer-C7 — The NAESB cycle and scheduling-priority automaton, encoded as data
- **Type:** design_option.
- **Statement.** Mining's "protocol automata as data" (MP §26.9 A1: reachability, a cancel edge from every
  non-terminal state, a single `step(state, event) → Result<state, Refusal>`) transfers intact.

  The scheduling layer then encodes these verified rules:
  - The gas day starts at 9:00 a.m. CCT. An intraday nomination submitted the day before flow takes effect at
    9:00 a.m. (284.12(b)(1)(i)(B)).
  - Cycles, as (nomination deadline / schedule issued / flow start):

    | Cycle | Nomination | Schedule | Flow | IT bump |
    |---|---|---|---|---|
    | Timely | 1:00 p.m. | 5:00 p.m. | 9:00 a.m. next day | — |
    | Evening | 6:00 p.m. | 9:00 p.m. | 9:00 a.m. next day | bumpable |
    | Intraday 1 | 10:00 a.m. | 1:00 p.m. | 2:00 p.m. | bumpable |
    | Intraday 2 | 2:30 p.m. | 5:30 p.m. | 6:00 p.m. | bumpable |
    | Intraday 3 | 7:00 p.m. | 10:00 p.m. | 10:00 p.m. | no bump |

  - The priority lattice is primary firm > secondary firm within-path > secondary firm out-of-path > interruptible.
  - Firm service scheduled in an earlier cycle cannot be bumped by another firm nomination for that gas day.
  - Firm intraday nominations bump scheduled interruptible service except in the no-bump cycle.
  - Bumped interruptible shippers get advance notice and are told whether penalties apply (284.12(b)(1)(i)(A)).

  The commercial time coordinate is (gas_day, cycle), not just a timestamp. It must sit in the identifier spine and
  in the quad-temporal stamp's `availability_time` logic (MP §6.3).
- **Scope.** Interstate gas (Part 284 B/G). Intrastate and gathering cycles are tariff-specific [U].
- **Evidence.** [V-FR809] ¶72–73 and Table 8, plus the Timely/Evening table at 80 FR 23214; [V-eCFR] 284.12(a)(1),
  (b)(1); R2 §8 (which named the cycles without times or bump rules); E051.
- **Dependencies.** C6 (rights determine priority class); C3 (scheduled quantities are legal records); the time
  module (CCT and gas-day calendar).
- **Cheapest prototype.** The automaton table plus a deterministic simulator over a 3-shipper, 4-point toy. Known
  answers come from the Order 809 priority and bump rules, one test per (cycle × priority-pair).
- **Promotion threshold (TARGET).** 100% of the (cycle × priority-pair) known answers pass. The automaton lint passes
  (no dead states, cancel edges). The nomination sections of three real GT&Cs encode as data without code changes.
- **Retirement threshold (TARGET).** If NAESB WGQ v4.0 times differ from the 2015 times, update the data. The design
  survives; this is a data revision, not retirement.
- **Alternative/defeater check.** "Treat nominations as a continuous-time optimisation." This is rejected because
  the legal schedule is discrete. A continuous model would let agents act at instants the market does not offer,
  which is a simulator exploit (loss #2).
- **Materiality.** High for gym validity and agent ergonomics.
- **Uncertainty basis.** The 2015 timeline is verified. That v4.0 left it unchanged is unverified.

### P03-B6-commercial-transfer-C8 — Nondiscrimination is a relational hard constraint, enforced by an identity-swap metamorphic gate
- **Type:** design_option.
- **Statement.** Mining's hard constraints are local, such as "an hours limit is never priced" (G-HELM-1, G-MUST-4).
  Open-access nondiscrimination is *relational*: what is admissible toward one shipper depends on how similarly
  situated shippers were treated.

  **Mechanism.**
  1. A precedent registry of terms, discounts and waivers granted. Discounts are already posted (284.13(b)(1)(iii),
     (viii)). Affiliate waivers are posted within one business day and logged (358.7(i)).
  2. An admissibility filter on DecisionCard alternatives and on scheduling policies.
  3. A **metamorphic gate**: swap shipper identities and affiliate flags on any commercial decision function. The
     decisions must be identical, except for differences explained by contract terms on file.
- **Scope.** Interstate gas (284.7(b), Part 358). Oil under the ICA has an analogous undue-preference duty [U].
- **Evidence.**
  - [V-eCFR] 284.7(b)(1): "without undue discrimination, or preference, including … in the quality of service …
    duration … prices, or volumes".
  - [V-eCFR] 358.4(a)–(d): strict enforcement of non-discretionary provisions; impartial use of discretion; "process
    all similar requests … in the same manner and within the same period of time".
  - [V-eCFR] 284.10(c)(5)(ii)(B): a pipeline without a Subpart G blanket certificate cannot discount to its marketing
    affiliate below its highest non-affiliate rate.
  - [S-USC] NGA §4(b).
  - E011.
- **Dependencies.** C3 (precedents are legal records); C5 (applicability); the DecisionCard schema (MP §22.2).
- **Cheapest prototype.** A metamorphic harness wrapped around one scripted scheduling policy and one discount
  policy, with randomized identity permutations.
- **Promotion threshold (TARGET).** Zero unexplained decision differences over 10³ permutations for every commercial
  policy before it can be scored on the leaderboard. It becomes a gate, like GATE-ROBOT.
- **Retirement threshold.** None while Part 358 and 284.7(b) are in force. Tune it if its false-positive rate on
  legitimately differentiated contracts exceeds 5% (TARGET).
- **Alternative/defeater check.** "Price discrimination as a penalty in the reward." This is rejected for the same
  reason mining refuses to price hard constraints (R4 §9.5 item 4, the GB-23 lesson): an optimiser learns to buy
  violations.
- **Materiality.** High. It directly addresses PQ-3's "not gameable or illegal".
- **Uncertainty basis.** The regulatory text is verified. "Similarly situated" is a legal judgment, so the gate
  detects candidates for review. It does not adjudicate.

### P03-B6-commercial-transfer-C9 — Standards of Conduct reuse the wall mechanism with four semantic changes
- **Type:** deductive.
- **Statement.** Mining's MNPI machinery transfers *as mechanism*: wall-scoped projections, no global index across a
  wall, a monotone taint lattice, access events, and agents bound unchanged (MP §31.1 L6896–6905; §30.4). Four
  semantics must change:
  1. **Walls are role-based**, between transmission function and marketing function (358.3(c)–(j); 358.5). They are
     not embargoes. There is no `Embargoed → Released` transition. Every agent principal carries a function
     attribute, and one agent session never holds both.
  2. **The no-conduit rule** (358.6: "prohibited from using anyone as a conduit") makes shared agent memory, shared
     caches, shared embedding or search indexes, and shared fine-tuning data across functions into conduits. These
     are design hazards mining did not face.
  3. **The remedy is transparency**: improper disclosure triggers immediate public posting (358.7(a)), not
     quarantine.
  4. **Applicability is conditional**: on being a Part 284 B/G pipeline with a marketing affiliate (358.1(a)), not
     a market-based-rate storage provider (358.3(k)(3)), and subject to the 358.7(h) exchange exclusions with their
     records. There is a separate bar on passing public-utility operational information to marketing functions
     (284.12(b)(4)(ii)).

  **Gym implication.** A noninterference test (mining PO-BED-8 style): marketing-role agent outputs must be
  independent of transmission-function-only inputs.
- **Scope.** Interstate gas pipelines and the gym's multi-role episodes.
- **Evidence.** [V-eCFR] 358.1–358.7; 284.12(b)(4); MP §31.1, §30.4; R4 §5.10 ("Info walls", which proposed the
  analogy without these changes); E052.
- **Inference.** The invariant "derived ≥ join of inputs" (INV-007) is the right *mechanism* for the no-conduit rule.
  The "Released" transition and the embargo framing are wrong *semantics* for it.
- **Assumptions.** Whether an AI agent is an "employee, contractor, consultant or agent" under 358.3(d),(i) is [U]
  and a counsel question (C15). The conservative design is safe either way.
- **Alternative/defeater check.** "Use one marketing wall with mining's `Mnpi(Wall)` level." This is rejected: a
  single-level lattice cannot express that transmission-function information is readable by transmission staff and
  by *all* customers equally (358.2(d)), but not by marketing staff.
- **Resolution.** The gym noninterference test must pass. Counsel's answer to C15 may tighten it further.
- **Materiality.** High: a regulatory-legality loss and a gym-exploit channel.
- **Uncertainty basis.** The text is verified. Its application to AI agents is unresolved.
- **The plan text must assert:** "Agent principals are function-typed. No memory, cache, index or training data is
  shared across the transmission/marketing boundary."

### P03-B6-commercial-transfer-C10 — Contract-term grammar is jurisdiction-typed; MVC and take-or-pay are not admissible on Part 284 open-access transport
- **Type:** deductive.
- **Statement.** The DR contract taxonomy (MVC, minimum-revenue commitment, take-or-pay, ship-or-pay, dedication, POP,
  POL, keep-whole) is not jurisdiction-neutral.
  - For Part 284 subparts B, C and G transportation, the only revenue-guaranteeing element allowed is the
    reservation fee. The pipeline "may not include … any minimum bill or minimum take provision, or any other
    provision that has the effect of guaranteeing revenue" (284.7(e); also 284.10(c)(1)).
  - Interruptible service may carry no reservation fee and no minimum bill (284.9(c)).
  - MVC, take-or-pay and acreage-dedication terms therefore belong to gathering and processing, purely intrastate,
    and oil-carrier contexts. The plan's contract schema needs a term grammar keyed on C5's `JurisdictionalBasis`,
    with a refusal on inadmissible terms.
- **Scope.** Contract representation in the twin and the gym.
- **Evidence.** [V-eCFR] 284.7(e), 284.9(c), 284.10(c)(1); E061 (DR taxonomy); R5 §E rows 18–21 (ASC 606 MVC and
  reservation revenue, jurisdiction-agnostic as written).
- **Inference.** If the grammar is not typed, a value-maximising agent in the gym could "invent" an MVC on interstate
  firm service. That is a legally impossible revenue stream, a simulator exploit that transfers as an illegal
  strategy.
- **Assumptions.** The gathering exemption (NGA §1(b)) [U]. Oil TSAs with volume commitments under 342.2(b) are
  common [U]. Whether negotiated-rate agreements under Part 284 can embed volume commitments is [U] and OPEN. FERC's
  negotiated-rate policy statement was not read.
- **Alternative/defeater check.** 284.7(e) has an exception: "unless the Commission permits the pipeline to recover
  some of the fixed costs in the volumetric portion". That is a rate-design exception, not a minimum-take licence.
  The claim survives, narrowed to "minimum-bill-type terms".
- **Resolution / reversal.** Narrow it further if FERC's negotiated-rate policy text admits volume commitments in
  Part 284 negotiated agreements.
- **Materiality.** Medium-high: the contract chapter's schema and gym legality.
- **Uncertainty basis.** The core text is verified. The edge cases are [U].

### P03-B6-commercial-transfer-C11 — The metric engine's output is a litigated position; doctrine and reward must model the §4/§5 asymmetry
- **Type:** deductive.
- **Statement.** `cos(rules_version, inputs)` (R5 §E.2; MP §21.6) transfers as computation. But unlike AISC, its
  output *sets the maximum price*:
  - Rate design must recover costs over *projected units of service*. Those projected units "may be changed only in
    a subsequent rate filing under section 4" (284.10(c)(2)).
  - Reservation fees must recover all fixed costs of firm service (SFV; 284.7(e)).
  - Maximum and minimum rates are filed, with the minimum based on average variable cost (284.10(c)(4)–(5)).

  The rate-change law is asymmetric:
  - **Pipeline-filed §4 increases** can be suspended for no more than five months. They then take effect subject
    to refund with interest ([S-USC] 717c(e); [V-eCFR] 154.501(d), at the average prime rate compounded quarterly).
  - **§5 changes** fix the rate "to be thereafter observed" ([S-USC] 717d(a)), which is prospective.

  The plan must therefore:
  1. treat the billing-determinant forecast and the cost of service as *filed positions* inside a rate-proceeding
     automaton: file → suspend → effective subject to refund → settle or order → refund;
  2. model the regulator, complainants and settlement as environment dynamics, using R4's H-RATE hazard;
  3. classify legal timing strategy (when to file under §4; tolerating over-earning until a §5 complaint) as
     legitimate and scored. The environment's response must be truthful (refund interest, complaint hazard). These
     strategies are not reward hacking, and they must not be free.
- **Scope.** Interstate gas rate cases. The oil analogue is in C12.
- **Evidence.** [V-eCFR] 284.7(e), 284.10(b)–(c), 154.501; [S-USC] 717c, 717d; R4 §7.10 (H-RATE); R5 §E row 10; E041;
  E066.
- **Inference.** An objective of "the most money over the long term" interacts with a price the company proposes and
  the regulator disposes. The metric engine's "never an objective" (MP §21.6) is necessary but not sufficient.
- **Assumptions.** Settlement and complaint dynamics can be parameterised from public dockets (E044, E068). This is
  untested.
- **Alternative/defeater check.** "Hold rates exogenous in v1." That is viable as a simplification. But the gym would
  then score value without the main regulated lever, which contradicts E011 and PQ-3. It is acceptable only as a
  labelled first-milestone restriction.
- **Resolution.** A hindcast: replay two or more public NGA §4 rate cases from eLibrary and check that the automaton
  reproduces their docket state sequence and refund outcome.
- **Materiality.** High for gym scoring (PQ-4) and value computation.
- **Uncertainty basis.** The statutory asymmetry is verified. Behavioural parameters are unknown.

### P03-B6-commercial-transfer-C12 — An oil rate automaton per rate, with the X-factor cited from orders, not the CFR
- **Type:** design_option.
- **Statement.** Each ICA oil rate is a state machine:
  - **initial rate** by cost data (Part 346) or by an affidavit that one non-affiliated shipper agrees, which
    reverts to cost data if protested (342.2);
  - **index changes** up to a ceiling: the ceiling is the prior ceiling × the published index, computed without
    regard to actual rates and rounded to the nearest hundredth of a cent (342.3(d)(1),(3));
  - **mandatory decrease**, filed to be effective July 1, when the ceiling falls below the filed rate (342.3(e));
  - **alternatives** (342.4): cost of service on "substantial divergence"; market-based after showing no
    significant market power; settlement with written agreement of *every* current shipper.

  The CFR text (342.3(d)(2)) states only the PPI-FG change. The current "−0.55%" adjustment is set by the RM26-6-000
  order [S]. The regime registry must therefore cite the governing *order and as-of date* for every parameter. CFR
  text alone gives the wrong ceiling.
- **Scope.** Crude, products and NGL interstate carriers.
- **Evidence.** [V-eCFR] 342.1–342.4; [S] the RM26-6-000 final rule and multiplier 1.014290; E045; R6 §3.15; the
  derivation in WHAT I CHECKED.
- **Dependencies.** C3 (rates are legal records); C5 (ICA basis); mining's regime rows with instrument and as-of date
  (R4 §7.2, MP L5096–5134).
- **Cheapest prototype.** A ceiling calculator over the multiplier history in R6 §3.15, known-answer tested against
  one real carrier's index filings.
- **Promotion threshold (TARGET).** Reproduces the filed ceiling to the hundredth of a cent for 5 index years on one
  carrier.
- **Retirement threshold (TARGET).** If carriers' filed ceilings cannot be reproduced from public data within one
  fix cycle, keep the automaton but mark ceilings `stale/unknown` instead of computing them.
- **Alternative/defeater check.** NONE_IDENTIFIED_AFTER_BOUNDED_CHECK for "oil rates are a scalar per pipeline". I
  examined 342.1–342.4. Each rate (movement) has its own ceiling history (342.3(b) letters of transmittal state the
  prior and applicable ceiling "for the movement").
- **Materiality.** Medium: the liquids tariff chapter and the Keystone first-system choice (E048).
- **Uncertainty basis.** The rule text is verified. The order parameters are [S].

### P03-B6-commercial-transfer-C13 — Posting parity: the sim emits 284.13-format postings, and the real-data ingester reads them
- **Type:** design_option.
- **Statement.** The pipeline's informational postings are reflexive in a way with no mining counterpart:
  - Index of Customers: quarterly, with a fixed field list (284.13(c)(2)).
  - Transactional postings of firm and release contracts, "no later than the first nomination" (284.13(b)).
  - Operational capacity and scheduled quantities per point, posted before 11:30 a.m. CCT three days after flow,
    with updates within ten business days after the month (284.13(d)(1)).
  - Location master data with CIDs (284.13(f)).

  They are both (a) the free data that seeds the twin (E044, E051) and (b) legal outputs a simulated, agent-run
  pipeline must produce.

  **Mechanism.** Gym pipelines render these postings from internal state in the real formats. The same ingester that
  reads data.ferc.gov and EBB files reads the sim's postings. In multi-agent episodes, competitor and shipper agents
  observe each other *only* through postings. That reproduces the real information structure and makes leakage
  testable.
- **Evidence.** [V-eCFR] 284.13(b)–(d),(f); R6 §3.8 (549B fields and dataset 34), §4.1; E031 (typed observations,
  sealed truth).
- **Dependencies.** C3, C6; the ingestion pipeline (E058); the gym observation contract (E031).
- **Cheapest prototype.** Emit one simulated pipeline's Index of Customers in the 549B tab-delimited format and parse
  it with the ingester built for real 549B data.
- **Promotion threshold (TARGET).** A lossless round trip for three posting types: Index of Customers, transactional
  postings, OAC.
- **Retirement threshold (TARGET).** If the formats churn faster than one update per year (NAESB R26007, E049), keep
  an internal canonical schema and treat the real formats as adapters.
- **Alternative/defeater check.** "Agents observe the full sim state." This is rejected for gym validity. It leaks
  information real counterparties lack, so scores would not transfer (loss #2).
- **Materiality.** Medium-high for gym realism and the public-data wedge.
- **Uncertainty basis.** The formats are verified only at field level (R6 [V]).

### P03-B6-commercial-transfer-C14 — Durable obligations transfer intact; the commercial regulatory clock is verifiable
- **Type:** deductive.
- **Statement.** Mining's OB-* (durable, receipted obligations that survive a crash; MP §26.7; R2 §6.2) transfers
  without breakpoint. The commercial instances, each with a verified clock:
  - **OB-NOM**: per cycle deadline (C7).
  - **OB-RELEASE-CONTRACT**: within one hour of release notice (284.12(b)(1)(ii)(A)).
  - **OB-POST-TXN**: by the first nomination (284.13(b)).
  - **OB-IOC**: the first business day of each quarter (284.13(c)(1)).
  - **OB-OAC**: before 11:30 a.m. CCT on day + 3 (284.13(d)(1)).
  - **OB-PEAKDAY**: annually by March 1 (284.13(d)(2)).
  - **OB-REFUND**: within 60 days of a final order if no date is specified, with a report within 30 days after
    (154.501(a),(e)).
  - **OB-SOC-POST**: within seven business days of a change (358.7(g)(1)).
  - **OB-WAIVER-POST**: within one business day (358.7(i)).
  - **OB-311-REVIEW**: five-year periodic review (284.123(g)(9)).
  - **OB-INDEX-DECREASE**: filed for July 1 (342.3(e)).
- **Evidence.** [V-eCFR] as cited; R2 §8 (which proposed OB-NOM and OB-FILING without clocks).
- **Alternative/defeater check.** NONE_IDENTIFIED_AFTER_BOUNDED_CHECK. I examined whether any of these clocks is
  discretionary enough to break the obligation pattern. All are fixed or order-specified.
- **Resolution.** Each clock gets a LabRuntime test under virtual time. FA's F-12 simulation clock is needed for any
  that FA tracks (E042).
- **Materiality.** Medium. They are cheap to build, and they are the gym's compliance column.
- **Uncertainty basis.** Low for the listed clocks.

### P03-B6-commercial-transfer-C15 — The gym reward must use the real pass-through rules, or agents learn non-transferable exploits
- **Type:** deductive.
- **Statement.** Several commercial cash flows are *not* the pipeline's to keep:
  - Net penalty revenues must be credited to shippers, and penalties are allowed only to prevent impairment of
    reliable service (284.12(b)(2)(v)).
  - Release proceeds go to the releasing shipper (284.8(f)).
  - Unjustified §4 increases are refunded with interest (154.501).
  - Fuel and L&U over-retention is trued up through trackers (R4 §4.10 [FACT-U]).

  A reward that books these as owner value would teach agents to induce OFOs and penalties, over-retain fuel, or
  game releases. Those are exploits that score in the sim and are illegal or impossible in reality. The reward
  ledger must route every commercial cash flow through its legal owner, with the FA domain pack's account
  determination. Value is the owner's net after pass-throughs.
- **Scope.** The gym scorecard (PQ-4) and value computation (PQ-3).
- **Evidence.** [V-eCFR] 284.12(b)(2)(iv)–(v), 284.8(f), 154.501; E031 ("requirements decide; rewards train"); R5
  §E rows 16–17, 27.
- **Alternative/defeater check.** "Exploit detectors will catch it." Possible, but detectors are after-the-fact. Truth
  in the environment's cash-flow law is the primary defence, as mining's "hard constraints are environment physics"
  (R4 §9.5 item 4) argues.
- **Resolution.** An adversarial test: a scripted agent that maximises OFO frequency must not gain owner value
  relative to a null arm (TARGET).
- **Materiality.** High for loss #2 (gameable scores).
- **Uncertainty basis.** The penalty and release rules are verified. The tracker mechanics are [FACT-U].

### P03-B6-commercial-transfer-C16 — Liquids prorationing, batching and quality bank: physics transfers, rules do not
- **Type:** design_option (HYPOTHESIS-grade).
- **Statement.** For liquids the physics analogy transfers: the stockpile mixing model maps to the batch-interface
  and transmix model (R4 §4.10). The commercial rules have no mining analogue and need native modules:
  1. **prorationing (apportionment)**: allocate nominated volume above capacity by the tariff's rule
     (history-based and new-shipper shares) [U];
  2. **batch and cycle scheduling** with linefill title (E033's `LinefillPosition`);
  3. **a quality bank** as a value-transfer ledger among shippers, keyed to quality differentials.

  **Candidate invariant [U].** The quality bank nets to zero across participants per period, less any stated
  administration. Prorated allocations sum to ≤ available capacity per cycle, and each shipper's share follows the
  tariff rule.
- **Evidence.** E033, E047/E056 (CER apportionment data, a calibration source), R6 §3.2 (oil tariffs carry
  proration rules), R6 §18 row on US batch schedules (not public, E050). None of these rules was verified against
  primary text in this pass.
- **Dependencies.** C3, C5 (ICA basis), C12.
- **Cheapest prototype.** Encode the proration and quality-bank sections of one carrier's eTariff (Keystone, per
  E048) and check against CER apportionment history.
- **Promotion threshold (TARGET).** Reproduce 12 months of published CER apportionment percentages within the CER's
  rounding.
- **Retirement threshold.** If the tariff text is insufficient to reproduce apportionment, keep apportionment as an
  exogenous calibrated process.
- **Alternative/defeater check.** "Reuse the mining mixing model for the quality bank." This is rejected: the mixing
  model estimates the physical composition, while the quality bank is a contractual valuation formula over that
  composition. That is the same split as C4.
- **Materiality.** Medium, given that Keystone is the first liquids system (E048).
- **Uncertainty basis.** High. Unverified throughout.

### P03-B6-commercial-transfer-C17 — Owner and counsel questions the commercial chapter cannot settle
- **Type:** question.
- **Statement.**
  - (a) In any live mode, are commercial *effects* (confirming or submitting nominations, posting or bidding on
    released capacity, granting discounts, filing tariff records or rate cases) only prepared for human release,
    as in mining's `execution_authorized = false`? Or may some be delegated? This is legal, not physical,
    actuation, but it carries undue-discrimination, conduct and market-conduct liability (Part 1c [U]).
  - (b) Counsel: does an AI agent that performs "granting and denying of transmission service requests"
    (358.3(h)) count as a transmission function employee or agent? Does a vendor model serving both a pipeline and
    its marketing affiliate count as a conduit (358.6)?
  - (c) Does the gym need a shipper or marketer role as well as the pipeline-owner role? Basis value accrues to
    capacity holders, not to the pipeline under recourse rates (E061; 284.8(f)). "Most money" is role-relative.
- **Evidence.** E001, E004, E039; [V-eCFR] 358.3(h), 358.6, 284.8(f); E061.
- **Resolution.** Owner decision for (a) and (c); counsel for (b). Agents must not decide them.
- **Materiality.** High. The answers determine the effect plane of the commercial layer (PQ-1 overlap).
- **Uncertainty basis.** Owner intent is unstated (case, Owner Facts).

## Dependency trace (for the plan's chapter ordering)

The identifier spine (CID, location codes per 284.13(f), contract numbers; E057) feeds into these, in order:
1. the jurisdiction classifier (C5);
2. the legal-record registers (C3: tariffs, contracts, orders, certificates);
3. the capacity-right algebra (C6);
4. the nomination and scheduling automaton (C7, consuming rights);
5. the binding allocation rule (C4), alongside the Prover posterior (E008);
6. the title ledger with conservation at commit (C2);
7. billing and settlement with the pass-through routing (C15);
8. the FA bridge (E009, R5; money-only until F-1).

Two side branches:
- **Rate design:** cost of service over FA-certified rows → rate-proceeding automaton (C11, C12) → effective-rate
  records (C3) → billing.
- **Cross-cutting:** the Standards of Conduct overlay (C9) and the nondiscrimination gate (C8) wrap every agent
  principal and policy. Posting parity (C13) and obligations (C14) hang off the registers.

The FA blockers (F-1 units, F-3 commodity rates, F-4 Canon arithmetic) block only the *FA-enforced* forms of C2 and
C15. The fpipe authority cells carry them in the interim.
