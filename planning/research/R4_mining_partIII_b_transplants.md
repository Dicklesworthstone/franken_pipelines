# Digest — FrankenMining plan, Part III (b): §18–§24, read for franken_pipelines

Source: `/Users/jemanuel/projects/franken_mining/COMPREHENSIVE_PLAN_FOR_THE_DESIGN_OF_FRANKENMINING.md`.
Read in full: L1–215 (document control, conventions) and L3387–5614 (§18 Freeboard … §24 Hallmark). I also skimmed
L6778–6833 (§30.2–30.4 verb registry, MCP, agent model) because §18–§24 name few verbs themselves. Citations
read `L####`.

Label discipline in this digest:
- Plan content is cited by line.
- Pipeline facts from my own domain knowledge carry **[FACT-U]** (believed true, not verified in this pass). They
  must go through a source pass before they enter the franken_pipelines plan.
- Pipeline numbers I computed are **[ILLUS]**.
- Names and structures I propose are **[PROPOSAL]**.

The mining plan's rule is that "a number in this plan without one of these labels is a defect" (L35–37). The
pipeline plan should keep that rule.

---

## 0. Conventions worth inheriting (L1–215)

**Evidence labels (L22–37).** Every load-bearing statement carries one of five labels:
- **FACT** (cited file/commit/filing);
- **DESIGN** (decision plus rationale; revised by an ADR);
- **HYPOTHESIS** (names its confirming or killing test);
- **TARGET** (a number to hit, not yet measured);
- **OPEN** (owner plus decision rule).

Galaxy-brain card values (`GB-*`) are illustrative unless tagged FACT.

**"Implemented" has seven conditions (L39–53).** All must hold:
1. The code sits in its assigned crate, within that crate's LOC budget.
2. Its CONTRACT.md has all 10 sections.
3. Its known-answer tests pass against a pinned oracle *never regenerated from the candidate*.
4. Its outputs are `Claim`s with evidence class, calibration flag and UU term ("no naked numbers cross a crate
   boundary").
5. It has a LabRuntime test for cancellation, crash and partition.
6. It is reachable from the robot CLI with an NDJSON schema and exit codes.
7. Its gate has a recorded PASS with measured values, not targets.

Anything less is "partial", and status documents must say so.

**Stable ID prefixes (L55–79).** The prefixes are never renumbered, and retired IDs are tombstoned:
`GOAL- NONGOAL- NS- BET- INV- PO- NL- G- GATE- INT- KILL- ADR- FMT- FMINE-REF-nnn RISK- OPEN- OB- DEC- EFFECT- SLO-
COST- FD- WP- M0–M6 BD- GATE-DATA- GB- E### CELL- BUDGET-AMEND- REFCLASS- HYP-`.

Short labels are local to the section that defines them. For example, R0–R3 are reconciliation levels in §20,
while R1–R8 are research reports. The pipeline plan will need the same rule: "F-factor" and "fuel factor" will
collide with other "F" labels.

**Runtime object prefixes (L81–83).** Core records include `site_ cell_ node_ … rec_ rsv_ att_ dec_ post_ … clm_
fc_ hyp_`. Later subsystems add `… tsf_ pz_ crew_ ccv_`.
- **[PROPOSAL] pipeline equivalents:** `seg_` (pipe segment), `stn_` (station), `mtr_` (meter), `gc_` (gas
  chromatograph; note the collision with mining "GC" = grade control), `ili_`, `anom_`, `dig_`, `valve_`, `tkt_`
  (one-call ticket), `ctr_` (contract), `nom_` (nomination), `alloc_`, `imb_`, `lp_` (linepack), `stor_`, `tank_`,
  `batch_`, `oq_`, `con_` (console), `alm_`, `aro_`, `em_` (emission source).

**Four hard-wired-false envelope flags (L89–92).** Every output envelope carries `reserve_disclosure_claim`,
`execution_authorized`, `geotechnical_signoff` and `regulatory_compliance_claim`, all always false. "Humans sign,
and the system supplies the evidence and the record of who signed what."
- **[PROPOSAL] pipeline set:**
  - `execution_authorized` (no SCADA setpoint or valve command; no nomination confirmation);
  - `integrity_signoff` (no MAOP determination, fitness-for-service call, or return-to-service after a Corrective
    Action Order);
  - `regulatory_compliance_claim`;
  - `filing_claim` (never files with FERC, PHMSA, EPA or SEC);
  - optionally `tariff_effectiveness_claim`.

In a gym the environment can play the human authority. The flags then become *scored* behaviour, not blocked
behaviour (§10 below).

**The ten key sentences (L87–111).** The ones that matter most for §18–§24:
- authority = evidence + recipes, and projections are regenerable (L93–94);
- no naked numbers (L95–96);
- register before resolve (L97–98);
- "reconciliation is the truth signal … a joint state estimate with uncertainty, not a ratio of two estimates"
  (L99–100);
- every plan carries three gaps: optimization, sampling and calibration (L103–104);
- "FA is the book of record; FrankenMining is the operational and estimation truth. Posting is monthly summaries
  with Merkle-folded detail, and a human reviews every Workpaper" (L105–106);
- consume, never fork (L107–108);
- start where trust is cheapest to earn: *Guidance & Reserve Assurance*, i.e. certified metric reproduction, a
  reconciliation posterior and a scored forecast ledger (L109–111).

**The subsystem-name pattern (L122–145).** Each short, memorable handle owns a bounded context and a crate set.
Part III (b)'s contexts:

| Name | Context | Crates |
|---|---|---|
| Freeboard | tailings, water, closure | `fmine-tailings` |
| Muster | workforce | `fmine-workforce` |
| Touchstone | reconciliation | `fmine-flow`, `fmine-recon` |
| Bullion | accounting and metrics | `fmine-metalacct`, `fmine-acctpack`, `fmine-metrics`, `fmine-fa-bridge` |
| Hallmark | reserves and disclosure | `fmine-reserves` |
| Helm | decisions and capital | `fmine-decide`, `fmine-capital`, `fmine-econ` |

**Plan hygiene (L198–209).**
- The delivery log never lives in the plan. FTX's §25 grew to 82% of its plan.
- Every crate has a LOC budget from commit 1 (FTX overran its plan 2.7×).
- Data acquisition has its own gates.
- Four claims are never conflated: **Parity**, **Known answers**, **Reconciliation** and **Performance**. This
  four-way split transplants directly. Parity means "reproduce the FERC Form 2/6 or PHMSA annual report numbers".
  Known answers come from a synthetic network. Reconciliation means agreeing with measured custody transfer.
  Performance is speed and scale.

---

## 1. Cross-cutting machinery that recurs through §18–§24

Read once and reuse. Each item recurs in several sections.

1. **Evidence state, never verdict.**
   - The output is a knowledge-state lattice: `current | stale | missing | conflicted | not_applicable{attested
     reason}` (L3451–3452).
   - Control states are `verified-current | verified-stale | failed | not_verified` (L3814–3816).
   - TARPs are three-valued, and `Indeterminate` escalates like `Triggered` (PO-FREE-1, L3638).
   - Missing data is never reassurance (L3412–3413).
2. **Registered forecasts.** Every outcome-relevant prediction is frozen and hashed before resolution, then scored
   with a proper scoring rule. This applies to water balance (L3548–3551), B̄ families (L3522–3523), fatigue
   interventions (L3788–3789), budgets (L3862), reconciliation (L4101–4103), DecisionCards (L4815–4817) and the
   FY2026 public record (L4588–4613).
3. **Refusals as typed outputs.** Refusals are `FMINE-REF-nnn` codes:
   - 101: period doesn't close;
   - 103: grade reconciled directly;
   - 104: non-identifiable attribution;
   - 301/302: MNPI or venture wall, embargo;
   - 402: ARD unknown → NAF;
   - 404: stale instrument.

   Guards (`G-XXX-n`) are deterministic pre-render or pre-export checks.
4. **Obligations, not dashboards.** `OB-TARP`, `OB-REVIEW` and `OB-COMMIT` are durable obligation kinds
   (L3423, L3474, L3777). Each close step is a durable obligation with inputs, evidence and a reviewer (L4682–4684).
5. **No laundering.**
   - A card's colour is the *weakest* material input (L4813–4814).
   - Option value is never merged into NPV (G-CAP-D, L5261).
   - A metric gap must decompose into named layers or it is refused (G-BULL-3, L4507).
   - A draft-document cell caps at `conflicted`/`stale` (L3475–3476).
   - A source's own "will safely store" is imported as an attributed `Assertion` in quotes (G-FREE-1, L3624).
6. **Hard constraints are never priced.** This covers safety, hours of work, statutory appointments and competency
   (G-PUSH-1, G-MUST-4, G-HELM-1; L3742–3744, L5202).
7. **Exact, order-independent decomposition (LMDI)** is the one bridge algebra. It is used for AISC (L4527–4553),
   labour variance (L3862–3870) and statement-to-statement reserves (L5542).
8. **FA as the only book.** FrankenMining computes every amount and posts monthly Merkle-folded summaries through
   one bridge crate, with a three-part evidence citation and a posting-slot automaton (§21.3).
9. **DecisionCards as the executive deliverable.** Each card has a do-nothing alternative, VOI, flips, a UU term,
   sign-offs and *no authorization field* (§22).
10. **Bitemporality.** `AS KNOWN AT` retrospective cards (L4897–4900), bitemporal `OwnershipRef` (L5413–5419),
    regime rows with as-of dates (L5096), and "both first-filed and later rows kept" (L4634–4635, L5468–5469).
11. **Public-lane discipline.**
    - Registered inputs with sha256.
    - Label-anchored import.
    - Every cell cites `<file-period>:<Sheet>!<Cell>` plus sha256.
    - A live-dependency proof: blanking any file refuses; perturbing any cited cell moves the value and the state
      root.
    - Byte-identical reruns.
    - Identity accounting in five states (L4570–4674).

---

## 2. §18 Freeboard — tailings, water and closure (L3387–3712)

### 2.1 Subsystem and mission
`fmine-tailings`. Freeboard presents the **evidence state** of each tailings facility and each failure mode,
never "safe", "stable" or "conformant" (L3400–3410). It also covers a stochastic site water balance, ARD
geochemistry, and the closure, rehabilitation and ARO inputs.

Brenner provenance (L3389–3398):
- **Adopted, H6.3b:** a generalized `RequirementSet` traceability engine; `EsCommitment` + `OB-COMMIT`; a
  three-valued `OB-TARP` where stale or missing sensors and open manual gates escalate to `Indeterminate`; and
  environmental certificate reconciliation.
- **Adopted, H6.3d:** a coupled physical-financial twin. It covers the undrained pore-pressure ratio B̄ = Δu/Δσ_v,
  storage shadow pricing for PAG co-disposal, and three-measurand closure/ARO completeness with `G-FREE-11`.
- **Rejected:** H6.3a, a compliance dashboard or green-light checklist (banned by INV-002 and G-FREE-1). Also H6.3c,
  an autonomous 3-D coupled Biot/liquefaction FEM as the sole authority (NONGOAL-007).

**Doctrinal punchline (L3419–3423).** The historical lesson is *workflow, not sensing*. Jagersfontein's toe
movement was visible in satellite imagery from 2019, three years before the failure. So the core artifacts are
obligations and escalation.

### 2.2 Object model
- **`GistmRequirement`** (L3443): registry data, versioned by standard edition and conformance protocol. GISTM has
  6 topics, 15 principles, 77 requirements and 219 criteria (L3428–3434).
- **Evidence dossier per (facility, requirement)** (L3444–3450):
  - documents (design reports, DSRs, EoR inspections, ITRB minutes, EPPs, consequence studies, engagement
    records);
  - monitoring evidence;
  - attestations of named role holders;
  - freshness rules.

  The state comes from the FSS lattice (L3451–3452). The output is a facility × requirement matrix with the
  actions due, rendered as a *draft* disclosure for the Accountable Executive. The signature is a `DisclosureAct`
  (L3453–3455).
- **Consequence class may be NULL** (L3458–3462). It is "stored as NULL and never inferred; it is a data gate".
  Design-flood criteria are per facility.
- **`RequirementSet`** (L3465–3469):
  - variants: `{GISTM, ESMP, PermitCondition, IFC_PS, EP4, LocalContentAgreement}`;
  - kind, edition, jurisdiction;
  - `DocLocator` (doc no, revision, page, table/row);
  - `DocApproval` (`Draft{rev}` | `Approved{stamp}`).

  Heap and valley-fill facilities use permit-derived sets.
- **`EsCommitment`** (L3470–3474): source locator, verbatim text, `firmness` (`Will`, `Hedged{phrase}`,
  `ToBeDefined`), mitigated impacts, stakeholder concerns it responds to, standard clauses, owner role, phase,
  monitoring spec (measurand with chemical basis, CRS location, frequency, limit, averaging time), trigger
  (`None` shown, never hidden), reporting and freshness.
  - `Impact` ratings keep a fixed identity *and sign*; a sign change is a new Impact.
  - A commitment due at a frequency is an `OB-COMMIT`.
- **Lifecycle state** `not_constructed{design_stage}` is separate from `venture_wall` and `embargo` (L3477–3478).
- **Standards are registry rows** `{instrument, clause, jurisdiction, edition, phase applicability, averaging
  time}`. Conservation status is a Claim keyed by (list, edition) (L3479–3481).
- **TSF twin of record (L3485–3493).** Each element has an evidence class:
  - Geometry by epoch (Survey/Measured).
  - Construction `TailingsDisposalMethod {Impoundment{raise: Upstream|Centreline|Downstream}, FilteredDryStack,
    InPit, PasteBackfill, CoDisposalWithWaste, Riverine, Submarine}`. For riverine disposal the twin is the
    downstream monitoring network, and GISTM's framing does not apply.
  - Materials via CPTu cards.
  - Instrumentation: VW piezometers with drift checks, inclinometers, prisms, InSAR, weirs, pond level, rainfall.
    These are packet-plane streams with calibration and staleness monitors.
  - Deposition.
  - Attested external studies.
  - **Gates and valves as attested observations with a freshness bound.** A stale position renders `position
    unknown`, never "contained". There is no write path (L3493).
- **Failure-mode evidence state** (L3502–3510) covers overtopping, slope instability, static and seismic
  liquefaction, internal erosion/piping, foundation failure, and decant/spillway failure. For each mode it shows
  the monitored indicators, detection capability (what change, how fast, which instrument), freshness, TARP state
  (an automaton shared with Highwall §14.4) and the last engineering assessment.
- **Three closure measurands** (L3607–3613): regulator's bond, operator estimate (IFRS/IAS 37 provision only where
  labelled) and stochastic estimate. They render side by side, undiscounted and discounted, **never reconciled as
  one quantity**.

### 2.3 Algorithms and mathematics
- **InSAR likelihood ratio per failure mode**, near 1 for modes it cannot see (L3414–3418).
- **Pore-pressure ratio** B̄_k(t) = Δu_k/Δσ_v,k, with Δσ_v = γΔH, at each piezometer (L3520–3525).
  - It is a registered, scored forecast family, linked to the FoS sensitivity J_u (§14.5).
  - B̄_crit (EoR-set) raises an `OB-TARP` rate-of-rise obligation.
  - B̄ is "an indicator, not a liquefaction criterion".
- **GB-42** (L3688–3703): σ′_v = σ′_v0 + (1 − B̄)Δσ_v; τ_f = σ′_v tan φ′; FoS = τ_f/τ.
  - Drained FoS is 1.73. At measured B̄ = 0.72 it is 1.43. With 40% of the surface liquefied at s_u = 0.08σ′_v0 it
    is 0.93.
  - Post-liquefaction ratio is 0.05–0.12 (Olson & Stark 2002).
- **Storage shadow price** (L3529–3531): the balance is V_tailings(t) + V_PAG(t) + V_water,min(t) ≤ V_permitted(t).
  Its dual per m³ feeds Pushback's pit and dump optimisation, with the sustaining-capital rates as cost prior.
- **Stochastic site water balance** (L3535–3551): Monte Carlo over climate sequences (GoldSim-class).
  - Conservation per node per period, or the period is refused (INV-005, FMINE-REF-101).
  - Climate non-stationarity is a known unknown: climate is a scenario-index dimension, and the UU term is a flip
    margin.
  - Outputs: P(pond > max operating level), P(discharge exceeds), make-up needs.
- **Limits typed by chemical basis and averaging time** (L3554–3556). NO3-as-N is not compared with NO3, and
  two-week samples are not compared with annual limits.
- **Certificate reconciliation** (L3557–3560). A lab certificate sample with no reported row, an aliased ID, an
  out-of-window date, or contradicting text becomes a discrepancy-register entry. Lab qualifiers travel with the
  value.
- **ARD static tests** (L3569–3577): MPA = 30.6·S% (kg H₂SO₄/t); NAPP = MPA − ANC; NPR = ANC/MPA; NAG pH.
  Thresholds are *policy data*.
- **Block P(PAG)** is a Strata projection over realizations of the S and ANC fields (L3579–3580).
- **Expected-loss classification, GB-22** (L3669–3686):
  - P(PAG) = Φ(E[NAPP]/sd[NAPP]); treat as PAG when P(PAG) > c_FP/(c_FP + c_FN).
  - With c_FP = $2/t and c_FN = $40/t, the threshold is P* = 0.048. A point-estimate-NAF block with P(PAG) = 0.13 is
    treated as PAG.
  - Sulphur precision dominates sd (×30.6), so repeat S assays have higher VOI than ANC tests.
- **GB-21 exceedance** (L3652–3667): p = 1 − Φ(ln((S + C)/m)/σ_ln); the n-year risk is 1 − (1 − p)ⁿ.
  - A 15% median shift triples the tail (0.37% → 1.13%/y).
  - 0.3 Mm³ of extra pump capacity buys it back.
  - "Sustaining capital spent on pumping is risk reduction, not an NPV project … priced against the CVaR of an
    exceedance, not against AISC, where deferral looks free."
- **Closure**: a stochastic activity-based estimate with `REFCLASS-` priors for cost growth, using the ICMM Feb
  2025 taxonomy (L3592–3595). Perpetual water treatment PV is a flip margin on discount rate and duration
  (L3596–3598).

### 2.4 Uncertainty, evidence, claims, gates and calibration
- Stale or offline instruments give *no* evidence (FMINE-REF-404).
- Climate inputs are `Transferred` until the on-site record passes a registered length (L3563).
- Draft-sourced ESMP cells cap at `conflicted`/`stale` (L3475–3476).
- **DATA-GATE for groundwater TARPs**: without piezometers and community-well baselines the state is
  `Indeterminate` and escalates (L3564–3565).
- Progressive rehabilitation reduces the obligation only through an *attested revision* (L3603–3604).
- Seep chemistry is a registered forecast family scored against the predicted dump evolution (L3585–3586).
- Stockpile oxidation is one latent shared with Crucible recovery and ARD (L3587–3588).

### 2.5 Decision and money linkage (FA)
- **ARO is done by FA** (L3599–3602). FrankenMining computes the PV inputs:
  - cash-flow profile and inflation;
  - discount-rate basis per IAS 37 or ASC 410-20 (book-specific);
  - revision drivers.

  It posts revisions as **`Adjusting` entries with reason `EstimateChange`, with the closure study as evidence**.
  FACT (R4 §5.7): "FA has no PV or accretion law, so FrankenMining computes and FA records."
- **Financial assurance** (bonds, trusts) is registry data, compared to the stochastic P90 (L3605–3606).
- **Domain pack part 6** (Closure and ARO): `Accrue`/`PostEntry`, revisions as `EstimateChange`, M5 (L4450).
- The **storage shadow price** feeds the mine plan (L3530–3531).
- **Tailings capacity runway** is a monitored constraint with permitting lead time (L3616–3618). Example:
  Goldstrike's storage runs "through 2028" while its new TSF is still in permitting.
- **Closure DecisionCard**: G-FREE-11 surfaces unmapped liabilities on it (L3634). The TSF raise, pumping and
  closure-option cards are listed in the Helm catalogue (L4857).

### 2.6 Agent surfaces
§18 names no verbs. By the §30 pattern these would be `prepare`/`read` verbs, and the gate states "No write path to
these devices (§31.3)" (L3493). **[PROPOSAL]** Pipeline equivalents:
- `fpl integrity state <segment|threat>`
- `fpl reqset matrix --set PHMSA-192O --cut <anchor>`
- `fpl commit list --overdue`
- `fpl aro estimate --site <id>`
- `fpl methane balance --period`

### 2.7 Guards, POs, gates
- **G-FREE-1 … G-FREE-11** (L3622–3634). Key ones:
  - 1: never "safe/stable/conformant";
  - 2: stale instrument or gate → REF-404;
  - 3: requirement shown as satisfied without current evidence → refuse;
  - 4: water period doesn't close → REF-101;
  - 7: stakeholder concern with no `responds_to`;
  - 8: reported rating doesn't recompute from its own matrix → `conflicted`;
  - 9: a limit with no trigger renders "no TARP registered";
  - 10: `ToBeDefined` past phase start → `missing`;
  - 11: hazardous inventory with no ARO line.
- **POs** (L3636–3641):
  - TARP three-valued, with Indeterminate escalating (exhaustive automaton test);
  - water conserves (property test);
  - GISTM matrix is a pure function of (registry edition, evidence cut, freshness policy) (replay test);
  - closure PV reproducible to $1.
- **Gates** (L3643–3648):
  - GATE-FREE-01: a company's full matrix with ≥ 95% of cells resolved, reviewed by its tailings function;
  - GATE-FREE-02: TARP live with **zero silent `Indeterminate → NotTriggered`** over a 3-month shadow run;
  - GATE-FREE-03: 12 months of registered pond-level forecasts with 80% interval coverage in [0.70, 0.90].

### 2.8 Falsifiers and bets
- **KILL-FREE-1**: the tailings function refuses to let software hold the dossier. Fallback: a read-only mirror
  that computes only freshness and TARP state (L3648).
- **Flips:**
  - GB-21: σ_ln > 0.45 or a raise delay → re-rank.
  - GB-22: sd[NAPP] ≤ 6.47 kg/t needed to classify NAF; ANC testing alone can't get there.
  - GB-42: B̄ ≤ 0.25 keeps FoS ≈ 1.63.
- **OPEN-FREE-1…4** (L3705–3712): acceptance as dossier system; instrument export and staleness semantics;
  jurisdiction packs (CDA, ANCOLD); how to represent "cannot disclose".

### 2.9 Clever, transplantable ideas
1. **Requirement-traceability matrix with a five-valued knowledge state per cell** (registry edition × evidence
   cut × freshness policy), rendered as a *draft* for a named accountable human whose signature is a
   `DisclosureAct`. Generalizes to any regulation.
2. **A three-valued TARP automaton** whose "no data" state escalates like "triggered". Gate it on *zero silent
   Indeterminate→NotTriggered mappings*.
3. **Device positions as attested observations with freshness bounds.** A stale position renders "position
   unknown", never "contained". The Veladero gate was "open at the time" (L3493).
4. **Detection-capability-aware likelihood ratios.** A sensor that cannot see a failure mode contributes LR ≈ 1 to
   it.
5. **A commitment object with `firmness`** (`Will | Hedged{phrase} | ToBeDefined`), a verbatim locator, an explicit
   `trigger: None`, and an `OB-COMMIT` obligation.
6. **Several financial measures of one liability rendered side by side and never forced to agree**, each with a
   named basis.
7. **Closure completeness**: every hazardous inventory must map to an ARO line.
8. **Expected-loss thresholds on asymmetric misclassification**, with the VOI of which measurement to improve.
9. **Physical constraint duals as shadow prices** passed into the optimizer (storage $/m³).
10. **Units typed by chemical basis and averaging time.**

### 2.10 Pipeline analog
Freeboard splits naturally into three pipeline contexts. **[PROPOSAL] names:**

**(a) `Coupon` — integrity evidence state.** A corrosion coupon is the physical witness that tells you what you
can't see. This is the TSF-twin analog:
- **Failure modes → ASME B31.8S threat categories** [FACT-U]: external corrosion, internal corrosion, SCC,
  manufacturing (seam/pipe), construction (girth weld, fabrication), equipment, third-party/mechanical damage,
  incorrect operations, weather/outside force. Liquids: API 1160 threats.
  - Per segment × threat the record shows the assessments (ILI tool type and run date, hydrotest, direct
    assessment), detection capability, freshness against reassessment intervals, open anomalies and their response
    clocks, and the last engineering assessment.
  - The **detection-capability LR** transplants directly. An MFL tool's "no anomaly" is weak evidence for axial
    cracks or SCC (LR ≈ 1), much as InSAR can't see most failure modes. EMAT or UT crack tools are needed for that
    threat.
- **TARP → anomaly response automaton** [FACT-U]:
  - 49 CFR 192.933 / 195.452(h) categories (immediate, scheduled), with pressure-reduction requirements;
  - leak-detection CPM alarms (API RP 1130/1175);
  - Abnormal Operating Conditions;
  - PHMSA Corrective Action / Safety Orders.

  Make it three-valued. A stale ILI dataset, an expired CP survey or a SCADA comms loss is `Indeterminate` and
  escalates.
- **B̄ / rate-of-rise → pressure-cycle fatigue and geohazard monitoring.** Track a registered forecast family per
  segment. One example is the pressure-cycling spectrum versus seam-weld fatigue-life consumption. Another is strain
  gauges or inclinometers on landslide-prone ROW, which is the direct analog of GB-42's drained-vs-undrained
  surprise. A threshold set by the integrity engineer raises an `OB-TARP` pressure-restriction obligation. The
  system never makes the fitness-for-service call (`integrity_signoff = false`).
- **GB-22 → ILI dig selection** [ILLUS]:
  - Dig when P(predicted failure pressure < k·MAOP) > c_dig/(c_dig + c_fail).
  - Example: c_dig = $150k and c_fail = $50M give P* ≈ 0.003. Take an ILI tolerance of ±10% wall thickness at 80%
    confidence (σ ≈ 7.8% wt) and a depth criterion of 80% wt. A reported 55% anomaly has P ≈ 0.0007 (no dig); a 60%
    anomaly has P ≈ 0.005 (dig).
  - **Doctrine: regulatory response criteria are hard floors. The expected-loss rule may only *add* digs or
    re-inspections, never remove a mandated one.**
  - As in GB-22, compute which measurement has VOI (tool tolerance vs. field NDE).
- **Valves → mainline and rupture-mitigation valve positions** [FACT-U: 2022 PHMSA valve/RMV rule, 192.634/195.258].
  These are attested observations with freshness. A SCADA-stale position renders `position unknown`, and there is
  no write path. Under TSA Pipeline Security Directives the OT write prohibition is also a cyber control.

**(b) `Setback` — environmental and permit commitments, ROW, and ARO/abandonment.** A setback is the distance a
condition imposes.
- **`RequirementSet` variants:** `{PHMSA_192, PHMSA_195, PHMSA_CAO, FERC_CertificateConditions,
  EIS_MitigationMeasures, CWA_404/401, ESA_BiOp, StatePSC, ROW_Easement, ConsentDecree, API_RP_1173_PSMS,
  OGMP2.0}`.
  - FERC 7(c) certificates carry numbered environmental conditions, which map onto `EsCommitment`s [FACT-U]. Each
    has a firmness, an owner role, a monitoring spec and a trigger.
  - Restoration and revegetation commitments on ROW are `OB-COMMIT` obligations with freshness, like progressive
    rehabilitation.
  - **Consequence class NULL-never-inferred → class location and HCA/MCA designations.** Software computes
    dwelling counts per sliding mile, identified sites and potential impact radius (PIR ≈ 0.69·√(p·d²) for gas,
    192.903 [FACT-U]) as *evidence*. The designation is an attested operator act. A missing designation is a data
    gate.
- **Three-measurand closure → four-measurand abandonment liability**, never reconciled as one:
  1. the ASC 410-20 ARO, which many midstream companies do not recognize because the settlement date is
     indeterminate [FACT-U];
  2. **cost of removal / negative net salvage collected in FERC depreciation rates**, a regulatory liability under
     ASC 980 [FACT-U];
  3. regulatory financial assurance (BOEM supplemental financial assurance for OCS pipelines; state plugging and
     abandonment bonds for gathering) [FACT-U];
  4. the stochastic decommissioning estimate (abandon-in-place vs removal, purge/cap/fill, river crossings).
- **Closure completeness (G-FREE-11) → legacy hazardous inventories** [FACT-U]: PCB-contaminated legacy gas lines
  and liquids, mercury manometers and regulators at older meter sites, asbestos coatings, NORM scale, and
  idled-but-not-abandoned segments. Each must map to an ARO, remediation or removal line.
- **Capacity runway → produced-water disposal capacity.** Examples are SWD permits and Texas RRC seismicity
  response areas [FACT-U] for gathering systems, or storage and permitting runway.

**(c) `Blowdown` — methane and GHG balance.**
- **The water balance becomes a methane mass balance** with conservation and refusal. The bottom-up inventory
  (Subpart W emission factors and engineering calcs [FACT-U]: 40 CFR 98 Subpart W, with the 2024 revisions) is
  reconciled against top-down measurement: OGI/LDAR surveys, continuous monitors, aerial and satellite plumes, and
  the OGMP 2.0 Level 5 reconciliation concept.
- This is literally Touchstone's R1/R2 applied to emissions. Each source class has a bias term, and identifiability
  refusals apply ("you cannot attribute the aerial excess to compressor rod packing vs pneumatics without a
  component survey").
- Limits are typed by basis and averaging time: CH₄ vs CO₂e, the GWP-set edition, and hourly vs annual.
- OOOOb/c deadlines and Waste Emissions Charge status are **policy data with as-of dates**. Their status moved
  repeatedly in 2024–2025 [FACT-U], which is exactly the case the plan's dated regime rows handle.

**GB-21 analog → peak-day deliverability exceedance** [ILLUS]:
- A winter peak-day demand D on a system is lognormal with median m = 2.0 Bcf/d and σ_ln = 0.15. Firm capacity
  plus storage deliverability plus usable linepack is 2.6 Bcf/d.
- p = 1 − Φ(ln(2.6/2.0)/0.15) ≈ 4.0% per winter.
- A +5% demand shift (m = 2.1) gives ≈ 7.7%. Adding 0.1 Bcf/d of compression gives ≈ 4.7%.
- The card prices compression as CVaR reduction against curtailment and penalty exposure, not as a return-on-rate-
  base project alone.
- **Also note the deferral trap.** Deferring maintenance compression flatters DCF the way it flatters AISC.

---

## 3. §19 Muster — workforce, rosters, critical controls, productivity and budgets (L3714–3942)

### 3.1 Subsystem and mission
`fmine-workforce`. Muster asks three questions (L3724–3728):
- Is the plan executable with the crews, competencies and hours available?
- Are critical controls verified?
- What does labour cost and produce, measured honestly?

Brenner provenance (L3716–3724):
- **Adopted, H6.4b:** privacy-by-design pseudonymous crew-level analytics; hard hours, statutory and competency
  constraints (G-MUST-3/4); covariate-adjusted Bayesian partial pooling (G-MUST-2); and G-MUST-6, anti-Goodhart CCV
  quality monitoring.
- **Adopted, H6.4d:** causal DiD and staggered-rollout attribution, an exact LMDI labour-variance bridge, and
  denominator-typed local-content commitments.
- **Rejected:** H6.4a, an individual surveillance leaderboard with soft fatigue penalties. Also H6.4c, raw shift
  tonnage and raw CCV completion counts, which geological confounding and Goodhart suppression refute.

### 3.2 Object model (L3746–3756)
| Object | Fields |
|---|---|
| `Position` | seat type, site, department, coverage requirement (24/7, day only), statutory flag |
| `Person` | pseudonymous by default; employment type (employee, contractor, labour hire), home base, residency pattern (FIFO, DIDO, residential), competencies, agreements |
| `Roster` | swing pattern, shift length, rotation, panels, valid time |
| `Competency` | records, licences/tickets, statutory certificates, expiry, assessor |
| `StatutoryAppointment` | jurisdictional role, holder, deputy, valid time |
| `Agreement` | allowances, overtime, minimum rest, maximum consecutive shifts, notice. "Rule data, not code." |
| `Absence` | aggregated by default |

Critical-control objects (L3804–3835):
- **MUE → critical controls → performance requirements → verification questions**, all as registry data.
- **`ccv_` records** hold verifier, time, location, answers, photos, non-conformances and actions. They update the
  control state to `verified-current | verified-stale | failed | not_verified`, with freshness windows per control.
- **Incidents** are linked to failed controls, making a queryable **MUE → control → evidence → incident graph**.
- **Local content** is an `OB-REVIEW` commitment with a declared denominator scope, locality definition and
  target. Without a target it renders as "indicator without commitment" (L3760–3762).

### 3.3 Algorithms and mathematics
- **Deterministic feasibility checks** (L3766–3769): hours-of-work rules; statutory appointments covered at all
  times, including deputies; every seat on every shift held by a qualified, unexpired person.
- **Plan executability** (L3770–3773): equipment hours imply crew hours per competency, and a shortfall is surfaced
  *before* publication (G-MUST-3). Labour availability is a covariate of schedule compliance.
- **Biomathematical fatigue** (L3782–3794): the three-process model of alertness (Åkerstedt–Folkard) is the open
  reference. FAID/SAFTE-class vendor scores are `UntrustedCandidate`s. Scores have a validity domain (populations,
  not individuals).
  - Fatigue events from detection systems are a restricted lane, aggregated to roster × shift-hour patterns.
  - A roster change's effect on events is a *registered forecast*.
- **Hierarchical productivity models** (L3838–3849): drivers are t/operator-h, m/crew-shift, m/rig-h, t/plant-h
  and WOs/fitter-h by complexity. Covariates (geology, availability, haul distance, weather) separate system
  effects from crew effects. Crew estimates use partial pooling with intervals.
- **Causal attribution** (L3850–3854): DiD or staggered rollout, with the analysis plan registered *before* the
  change. Staggered autonomy rollouts at Cortez and Carlin form a natural experiment.
- **FTE per seat, GB-23** (L3900–3918): FTE = 8,760 / (12 × 365 × on-fraction) / (1 − absence).
  - Cost per seat = FTE × (salary + trips × flight + nights × camp).
  - 8/6 = 3.98 FTE at $845k per seat; 14/7 = 3.41 FTE at $707k per seat; $55M/y across 400 seats.
  - At equal *hourly* pay the saving is $53k per seat, ≈ $21M/y. The card shows both.
- **CCV suppression test, GB-43 and G-MUST-6** (L3920–3935):
  - The audit gives a Beta/Jeffreys posterior for the defect rate p.
  - With honest CCVs, P(X = 0) = (1 − p)ⁿ. With detection fraction q, X ~ Bin(n, qp), and the likelihood ratio for
    q₁ vs q = 1 is E = ((1 − q₁p)/(1 − p))ⁿ, evaluated at the audit's lower credible bound.
  - Example: n = 300, X = 0, audit 3/30. At p = 3.7%, P(X = 0) = 1.2×10⁻⁵ and E ≈ 2.7×10⁴ ≫ 20.
  - The rule also flags **checklist answer-entropy collapse**.
- **Labour variance bridge** (L3862–3870): volume, roster (FTE/seat), rate, absence and mix, computed with the same
  LMDI bridge as AISC and summing exactly (PO-MUST-3).

### 3.4 Uncertainty, evidence and calibration
- Vendor fatigue models are untrusted candidates.
- "Failed CCV rates predict HPIs" is *registered and tested, not presumed* (L3827–3828).
- Crew rankings without intervals and covariate adjustment are refused (G-MUST-2).
- "Zero non-conformances across 300 verifications is flagged for audit, not celebrated" (L3826).
- Budgets are registered forecasts (L3862).

### 3.5 Decision and money linkage (FA)
- **Driver-based labour budget** (L3859–3861): seats × FTE/seat × fully-loaded rates (allowances, overtime, FIFO
  travel, camp, payroll taxes).
- **Labour costs flow to FA** as monthly summaries per cost centre with Merkle-folded detail (§21.3). "Payroll is
  run by the payroll system of record, and FrankenMining never computes pay" (L3871–3872).
- Contract terms live as documents in the **FA Docket** (L3775–3776).
- **Roster changes go on DecisionCards** within the legal envelope (L3793–3794, L4858).
- **CCV is a pay metric.** It is 5% of Barrick's annual incentive, with a 75% threshold, 85% maximum and 2025
  actual of 84% (L3819–3822). Muster therefore measures *quality* beside completion, which is a Goodhart defence on
  a compensation-linked KPI.

### 3.6 Agent surfaces
None named in §19. Implied surfaces are read-only aggregated views. Person-level data is gated behind lawful
basis, attestation and consultation (G-MUST-1), and the fatigue/health lane is behind separate authorization
(G-MUST-5). Agents are bound by the same walls (L6829).

### 3.7 Guards, POs, gates
- **G-MUST-1 … G-MUST-6** (L3876–3883). G-MUST-6 emits `Conflicted(TickAndFlickSuppressionAlarm)` and opens an
  audit `InvestigationCase`; the control is never rendered `verified-current`.
- **POs** (L3885–3890):
  - roster checker matches an independent brute-force checker;
  - FTE known answers;
  - variance bridge sums exactly;
  - pseudonymization is stable and irreversible without the privacy officer's key.
- **Gates** (L3892–3896):
  - GATE-MUST-01: 12 months of rosters and training records, with every historical gap confirmed by the site;
  - GATE-MUST-02: CCV state live for ≥ 3 MUEs;
  - GATE-MUST-03: PIA and works-council review before any person-level ingest.

### 3.8 Falsifiers and bets
- **GB-23 flip**: a statutory cap on swings removes 14/7. A night-4 fatigue spike favours a mid-swing swap.
- **GB-43 flip**: if m = 50 audits also find zero defects and the entropy and photo-timestamp checks pass, the
  streak is corroborated.
- **OPEN-MUST-1…3**: HR/roster exports; whether CCV apps export quality fields; works-council jurisdictions.

### 3.9 Transplantable ideas
1. **Safety and legal constraints as hard feasibility checks, never cost terms.** The galaxy-brain card shows *why*:
   the optimizer would always push to longer swings.
2. **Plan executability checked against competency coverage before publication.**
3. **Measure verification *quality*, not completion**, with a quantitative suppression detector (binomial LR plus
   answer entropy plus random audit).
4. **Partial-pooling crew estimates with intervals.** Unadjusted leaderboards are refused.
5. **Pre-registered causal designs for interventions.**
6. **Pseudonymization with a privacy-officer key**, restricted lanes, and individual metrics off by default.
7. **Denominator-typed commitments** ("indicator without commitment").

### 3.10 Pipeline analog — **[PROPOSAL] `Console`** (control room) and **`Tailboard`** (field workforce)
A *tailboard* is the pre-job safety briefing held at the truck tailgate in pipeline and utility field work.

**Console: the PHMSA Control Room Management analog** [FACT-U: 49 CFR 192.631 / 195.446].
- **Objects:** `Console` (the Position analog: control-room seat with assigned segments, span of control and
  coverage 24/7); `Controller` (pseudonymous Person); `ShiftSchedule` (Roster); `HandoverRecord`;
  `AlarmDefinition`; `AlarmEvent`; `SCADAPoint` (with point-to-point verification status); `DeviationRecord` (an
  hours-of-service deviation approval).
- **Hard constraints (G-MUST-4 analog).** The CRM fatigue-mitigation requirements include hours-of-service limits,
  schedules that allow off-duty time sufficient for 8 hours of continuous sleep, and fatigue training [FACT-U].
  These are never priced. A schedule that violates them is refused, not "costed".
- **Fatigue:** the same three-process model, scored per rotating 12-hour pattern. Peaks at the end of night shift
  and on the first night after rotation are registered forecasts against alarm-response latency.
- **Alarm management** (API RP 1167, ANSI/ISA-18.2 [FACT-U]):
  - alarm rate per console-hour, standing and stale alarms, chattering, shelved and suppressed safety-related
    alarms;
  - periodic alarm-review obligations as `OB-REVIEW`.

  The G-MUST-6 analog is `AlarmFloodSuppressionAlarm`. "Zero safety-related alarms acknowledged late across 10,000"
  while alarm rate exceeds the manageable range is flagged, not celebrated.
- **"Adequate information" evidence state** per console: SCADA point-to-point verification freshness, and
  backup/failover test freshness.

**Tailboard: field workforce, Operator Qualification and critical controls.**
- **OQ: 49 CFR 192 Subpart N (192.801–.809) for gas, and 195 Subpart G (195.501–.509) for liquids** [FACT-U]. Note:
  Part 195's OQ is Subpart G, not N.
  - The `Competency` analog is a qualification on a *covered task*, with its evaluation method, re-evaluation
    interval, AOC recognition and reaction, and span-of-control rules for non-qualified individuals working under
    direction.
  - G-MUST-3 analog: a work order or maintenance plan needing a covered task with no qualified, unexpired person
    on shift is `infeasible-OQ`.
  - Drug and alcohol testing (49 CFR Part 199 [FACT-U]) is the restricted health lane.
- **Critical-control management → PSMS (API RP 1173) bow-ties** [FACT-U]:
  - **MUEs:** loss of containment or rupture, overpressure, third-party excavation damage, compressor-station
    fire/ESD failure, H₂S exposure, hot-tap and in-service welding, confined space, and inadvertent valve
    operation.
  - **Critical controls with verifications:** overpressure-protection/relief inspections, compressor-station ESD
    tests, CP surveys and rectifier checks, emergency-valve inspections, patrols and leak surveys, one-call locate
    and mark accuracy (192.614 damage prevention), and MOC sign-offs.
  - The Muster→Highwall/Freeboard linkage becomes Tailboard ← Coupon (anomaly TARP states) and Tailboard ← Console
    (alarm states).
  - **GB-43 transplants verbatim.** "0 deficiencies in 300 annual valve inspections" against a random re-inspection
    finding 3/30 flags pencil-whipping. The same holds for CP read routes and patrol logs.
- **Productivity:** locates per locator-hour adjusted for terrain and ticket type; miles patrolled; work orders per
  technician-hour by complexity class. Use partial pooling, with weather and geography as covariates.
- **Labour budget → FERC O&M accounts** [FACT-U: transmission O&M 850–867 for gas; A&G 920–935]. Capitalized-labour
  overheads go to CWIP. The bridge decomposes volume, roster, rate, absence and mix exactly, and flows to Tariff/FA
  as monthly cost-centre summaries.
- **Contractors** (construction spreads, ILI vendors, integrity dig crews, inspectors) are capacity blocks with
  OQ-qualified rosters. This matters because contractor OQ evidence is a known audit weak point [FACT-U].

---

## 4. §20 Touchstone — reconciliation, the truth signal (L3944–4258)

### 4.1 Subsystem and mission
`fmine-flow` holds the material-flow graph and conservation laws. `fmine-recon` is the estimator, built on
`fmine-infer` (NUTS, Kalman smoothing) and sparse linear algebra (L3950–3953).

"The one place where every model in a mine meets reality … a joint state estimate with uncertainty over the
material-flow graph, not … a ratio of two estimates. It is the wedge's engine" (L3946–3948).

### 4.2 Object model
- **Material-flow graph nodes** (L3957–3966):
  - in-situ volumes (model claims at their supports);
  - blasted/dug material;
  - transport (truck loads with *assigned polygon probabilities*);
  - ROM pads, stockpiles and heaps (**latent inventory**);
  - plant streams;
  - products and market (payable metal; draft surveys, assay exchange, outturn);
  - **cross-complex and third-party sources** (back-allocation only; source attribution is an identifiability
    question);
  - waste and tailings.
- **Edges** are typed transfers with valid time. The graph is a state-space over periods, not a static balance
  (L3968–3973).
- **`DiscrepancyRecord`** holds imported cells verbatim, with every ratio and t·g→oz identity recomputed. A residual
  row is stored as (Δt, Δoz) with grade `NOT_DEFINED` (L3991–3995).
- **F-factor definitions registry**, versioned, with keys like `F1.barrick_kibali.conversion` and
  `MCF_out.barrick_africa` (L4018–4040). Each key carries numerator, denominator, support and source.
- **`InvestigationCase`** (L3982–3983, L4044–4045, L4072–4073) is opened for gross errors, compensating errors and
  surprise alarms.
- **`StockpileVoxelTwin`** (L4113–4117): 2.5–5 m voxels with parcel provenance, and an oxidation-exposure integral
  θ_ox(v, t) = ∫ r_ox(T, O₂, S²⁻) dτ.
- **`ReconciliationCertificate`** (L4154–4165): inputs (evidence cut, measurement set and error-model versions,
  F-def versions); R0 parity diffs; pre/post residuals with χ² and dispositions; posteriors; refused identifiability
  pairs with the separating measurement and its VOI; forecast scores; attestation (`Reviewed{against}` by the site
  reconciler; never self-signed); and a determinism replay digest.

### 4.3 Algorithms and mathematics
- **Conservation (INV-005)** (L3977–3986): for each node, period and extensive quantity, Σin − Σout − Δinventory = 0
  within registered tolerance.
  - **Reconcile only extensive quantities (tonnes, metal per element). Grades are derived afterwards.** This keeps
    the constraints linear (G-TOUCH-1, REF-103).
  - **No plugs.** True-ups, stocktakes and outturn adjustments are *measurements with error models*. "Unaccounted
    metal" is a posterior with an interval, attributed only where identifiable.
  - Published balancing rows (NGM's "GC adjustment"; Kibali's −10,466 t at −31.15 g/t) are explicit latent terms
    (L3987–3990).
- **The four-level estimation ladder** (L3999–4004):
  - **R0 Parity**: reproduce the site's own pack first; every difference is explained.
  - **R1 linear data reconciliation (WLS)**: x̂ = x − ΣAᵀ(AΣAᵀ)⁻¹Ax, with posterior covariance
    Σ − ΣAᵀ(AΣAᵀ)⁻¹AΣ, plus a global χ² and per-measurement gross-error tests.
  - **R2 hierarchical Bayesian state-space**: latent inventories over periods (Kalman smoother in the
    linear-Gaussian case); bias terms per measurement node and per domain-period with hierarchical priors;
    Student-t likelihoods for robustness; the stockpile mixing model (well-mixed, layered/FIFO,
    campaign-separated) as a model choice with evidence; NUTS.
  - **R3 model-integrated**: geology realizations give prior-predictive distributions for in-situ nodes, and
    residuals become bias priors.
- **Why R2 beats ratio factors** (L4006–4013): F1/F2 errors compensate; the mill head grade is itself an estimate;
  stockpiles decouple time; multipliers creep.
- **Compensation detector** (L4043–4052): flags when F3 ≈ 1 but F1 and F2 deviate in opposite directions beyond
  their intervals. It also runs *within* one factor, tonnes vs grade (Goldstrike: tonnes 109%, grade 94%, metal
  102%).
- **Identifiability** (L4083–4090):
  - Compute posterior correlations of bias terms and the rank of the observation operator restricted to the bias
    parameters.
  - If |corr| > 0.8 and the split is prior-dominated, **refuse attribution** (REF-104). Report the determined
    combination and the separating measurement.
- **Detection power per node**: publish the bias detectable in one quarter at the stated power and false-alarm
  rate (L4096–4097).
- **Heap-leach dynamics** (L4135–4141): ṁ_PLS(t) = Σ_{ℓ,c} M_ℓc · R∞(domain, P80) · h_ℓc(t − t_irrig; Z_ℓ, q_ℓc(t),
  κ). PLS observations update (κ, R∞).
- **GB-24** (L4211–4233): trucks 1,000,000 t (σ 3%), mill 960,000 t (σ 1%), stockpile +25,000 t (σ 15,000).
  - r = 15,000; AΣAᵀ = 1.217×10⁹; trucks absorb −11,091 t; χ² = 0.185.
  - The *metal* gap of 9.5% is the real finding.
- **GB-25** (L4235–4251): y = b_gc − b_mill + ε = −9.6% (σ_ε 1.5%), with N(0, 5%) priors.
  - The difference is determined, but the individual biases have correlation 0.92, so attribution is refused.
  - A mill-sampler audit (b_mill = +1.0 ± 2.0%) yields b_gc = −7.1 ± 2.2%, which is attributable.

### 4.4 Uncertainty, evidence and calibration
- Registered resource, GC and plant forecasts are scored **against the reconciliation posterior, not a single
  measured number** (L4101–4103).
- **There is no published industry F-factor tolerance benchmark.** "±5–10% is practitioner lore", so the engine
  reports intervals, not band compliance. Bands are policy data (L4053–4055).
- **Bias posteriors flow upstream** (L4059–4068): resource and density models, truck payloads, samplers and
  weightometers, survey bulking, dilution, recovery cards, and source-specific signs (Porgera UG +36% vs OP −8%).
  - Every update is a logged event; a surprise alarm routes through an InvestigationCase; there is no silent
    retraining (L4071–4073).
  - "A factor multiplier says 'multiply next month's GC estimate by 0.93'; a bias posterior says 'the GC model in
    domain 12 has over-estimated metal by 7% ± 2% over 9 periods …' The latter can be audited, tested and retired"
    (L4074–4079). Factor-as-multiplier is refused (G-TOUCH-5).

### 4.5 Decision and money linkage (FA)
- **Inventory posteriors feed Bullion and FA** (L4142–4150): quantity and cost layers; NRV at a per-class policy
  price basis (degrading stockpiles valued at the recovery expected at their *scheduled reclaim date*); and the
  current vs non-current split.
- **True-ups** post as `Adjusting` entries with the survey or reconciliation `Workpaper` as evidence ("FA records,
  FrankenMining computes").
- **Close step 3 is the Touchstone certificate** (L4686).
- **Measurement VOI uses Helm's machinery** (L4088–4095): sampler audits, cross-belt analysers, resurveys, check
  assays, density programmes. Who-fixes-what is a DecisionCard (L4250–4251).
- **Disclosure**: Touchstone drafts the reconciliation section of a JORC-2026-style report for the CP (L4104–4107).

### 4.6 Agent surfaces
- `fmine recon run` / `close` (prepare): run the posterior, then prepare the period close for attestation
  (L6794).
- `fmine forecast register` / `score` (L6793).
- `fmine claim why/trace` (L6791).
- MCP cluster *reconciliation* (≤ 7 tools; L6811–6812).

### 4.7 Gates and POs (L4179–4207)
- **GATE-TOUCH-01**: R1 unbiased, with gross errors detected at stated power (M1, must pass).
- **✖ GATE-TOUCH-02**: over ≥ 200 synthetic replicates, 90% intervals on each injected bias **cover 85–95%**; the
  metal balance closes; non-identifiable pairs return REF-104; detection power for a 5% sampler bias is stated.
  **Kill** if coverage falls outside 80–97% after one fix cycle. Fallback: lead with metrics and capital.
- **GATE-TOUCH-03**: site parity, every F-factor difference explained.
- **✖ GATE-TOUCH-04**: ≥ 1 material finding (≥ 1% of contained metal or a $M/yr threshold), attested as new and
  plausible. Its fallback is a "checked null": a certified clean bill.
- **GATE-TOUCH-05**: 8–12 quarters rolling-origin hindcast.
- **GATE-TOUCH-06**: public known answers (Kibali 2016–2025 MCF, Pueblo Viejo 2025, Porgera 2007–11).
- **Synthetic truth generator** (L4169–4177): seeded biases in resource model, dilution, survey, sampler, density
  and payload.
- **Guards** G-TOUCH-1…6 plus CAVE (L4190–4198). **POs** (L4200–4207):
  - R1 constraints exact to 1e-9;
  - covariance matches Monte Carlo;
  - the Kalman smoother equals the batch posterior;
  - NUTS conjugate known answers with R̂ < 1.01 and ESS above threshold;
  - coverage;
  - replay-stable digest.

### 4.8 Falsifiers and bets
- KILL on GATE-TOUCH-02 coverage.
- GATE-TOUCH-04's material-finding test, with a pre-registered threshold and a checked-null fallback.
- GB-24 flip: χ² p < 0.01 → gross-error case before any F-factor is published.
- GB-25 flip: the audit could exonerate the GC model.
- **OPEN-TOUCH-1…4**: F-defs at the pilot; external GC model ingest; mixing-model evidence; CP acceptance.

### 4.9 Transplantable ideas (the richest section)
1. **Reconcile extensive quantities only; derive intensive ones.**
2. **R0 parity before any improvement**: "we get your numbers first."
3. **WLS data reconciliation** with exact constraint satisfaction, a posterior covariance and χ² gross-error
   detection.
4. **A hierarchical state-space with per-meter bias terms and latent inventories.** Its bias posteriors *flow back
   upstream* as priors and are never applied as multipliers.
5. **Identifiability refusal** plus the measurement whose VOI separates the explanations.
6. **Compensation detectors**, including within one factor.
7. **Published balancing rows as latent terms**; residual rows with undefined intensive quantities.
8. **A definitions registry** so that the same label at two companies never silently compares.
9. **A synthetic-truth generator with seeded biases and coverage gates.** For a *gym* this is the environment's
   ground truth.
10. **A period certificate with a replay digest and human attestation.**
11. **Detection power published per node.**

### 4.10 Pipeline analog — **[PROPOSAL] `Prover`** (measurement and reconciliation) with a **`Linepack`** latent-inventory engine
A meter prover is the field touchstone against which custody meters are calibrated.

**Flow graph nodes:**
- **Gas:**
  - wellhead or receipt meters (EFM; API MPMS Ch. 21) and gathering CDPs;
  - processing-plant inlet;
  - residue, NGL, fuel, flare and shrink;
  - compressor stations (fuel meters);
  - mainline segments (**latent linepack**);
  - storage fields (latent working and base gas inventory);
  - interconnects (bidirectional custody meters, check meters, OBA points);
  - delivery and city-gate meters.
- **Liquids:**
  - LACT units and truck tickets;
  - gathering tanks;
  - mainline meters with provers;
  - tank farms (gauged inventory; API MPMS Ch. 3);
  - **line fill** (latent);
  - batch interfaces and transmix;
  - terminals and racks;
  - marine docks (shore tank vs ship figures, the "draft survey" analog);
  - quality bank.

**The conservation law per gas day or month and per extensive quantity:**
- Σ receipts − Σ deliveries − fuel − flare/vent − shrink − Δlinepack − Δstorage − LAUF = 0.
- Extensive quantities are **volume at base conditions AND energy (Dth) AND component moles or mass** (C1, C2, C3,
  iC4, nC4, C5+, CO₂, N₂, H₂S).
- **Heating value, GPM and composition are derived after reconciliation, never reconciled directly.** This is the
  exact analog of "grades are derived". BTU-weighted ratios across a plant are the gas-processing version of the
  grade-reconciliation sin.
- For liquids: gross standard volume at 60°F per product, with API gravity and S&W derived afterwards. CTL/CPL per
  API MPMS Ch. 11 is part of the measurement error model [FACT-U].

**F-factor registry → allocation and loss factors**, each a posterior with a definition key:
- the gathering `alloc_factor` = CDP measured / Σ wellhead EFM;
- `LAUF%` (transmission), with variants by numerator and denominator;
- the plant `recovery_factor` per component (actual NGL / theoretical GPM gallons);
- the liquids `meter_factor` (prover volume / indicated volume, per API MPMS Ch. 4/5/12 [FACT-U]), tracked as a
  bias posterior with an e-process drift monitor instead of a control-chart pass/fail;
- the liquids `over/short` per segment and batch;
- the storage `shrink` and migration loss;
- the fuel-retention factor.

The G-TOUCH-4 analog renders the key (`LAUF.tariff_rule_v3` vs `LAUF.form2_p520`), never the bare label.

**Mapping the mining cases onto pipeline cases:**
- **Mixing model → products-pipeline batch-interface mixing.** Plug-flow vs axial-dispersion models give
  transmix-generation predictions. Crude quality-bank allocation is a mixing-model choice compared by predictive
  performance.
- **Third-party and back-allocation → producer allocation in gathering.** Wellhead meters are low-accuracy and the
  CDP is accurate. Allocation back to wells is a *non-identifiable* attribution unless well tests or check meters
  exist, so REF-104 applies when a producer disputes a well's allocation.
- **No plugs → prior-period adjustments (PPAs).** A late EFM edit or a chromatograph correction is a *measurement
  revision* with an error model and evidence, never a balancing figure. "Unaccounted gas" is a posterior with an
  interval.
- **Published balancing rows → FERC Form 2 gas account lines** (fuel, LAUF [FACT-U: Form 2 p. 520]), the
  imbalance-settlement line, and the liquids over/short line. Import them as latent terms.
- **Bias priors upstream:**
  - orifice-plate condition, which feeds AGA-3 uncertainty;
  - ultrasonic meter diagnostics (AGA-9);
  - chromatograph drift, which feeds heating-value bias;
  - AGA-8 Z-factor model error, which feeds linepack;
  - SCADA pressure/temperature transmitter drift;
  - tank strapping-table error;
  - prover volume (water-draw recertification).
- **Linepack as the stockpile.** Segment linepack is *model-derived* from P/T profiles and composition through
  the equation of state, not measured, so it is a latent state with an error model.
  - Storage inventory is estimated from pressure-content (p/Z vs cumulative) behaviour, a textbook latent-state
    estimation. Inventory verification and migration loss are bias terms.
  - Liquids line fill and tank heels are latent too.

**The money is unusually direct:**
- Fuel-and-LAUF retention percentages in gas tariffs are trued up through **fuel trackers** [FACT-U]. A biased
  receipt meter literally moves the retained in-kind revenue and the next tracker rate.
- Imbalance cash-outs and OBA settlements price the reconciliation residual.
- Liquids over/short is booked inventory gain or loss.
- In gathering, the allocation decides producer revenue under POP and keep-whole contracts.

A `ProverCertificate` per system-month (inputs, R0 parity with the gas-accounting system's balance, χ²,
posteriors, refused pairs, forecast scores, measurement-analyst attestation, replay digest) is close step 3.

**GB-24 analog** [ILLUS]:
- One month: receipts 10,000,000 Dth (σ 0.5%), deliveries 9,850,000 (σ 0.25%), measured fuel 120,000 (σ 2%),
  Δlinepack +10,000 (σ 20,000, model-derived).
- r = 20,000 Dth (0.2%); AΣAᵀ ≈ 3.51×10⁹; χ² ≈ 0.11 (no gross error).
- WLS moves receipts −14,237, deliveries +3,453, linepack +2,278 and fuel +33.
- The one-month σ of the balance is ≈ 59,000 Dth (0.59%). **A persistent 0.2% LAUF is invisible month by month, and
  because meter biases are persistent, time-averaging does not separate "LAUF" from "receipt-meter bias".**
- That is GB-25 again. The separating measurement is an ultrasonic check meter at the major receipt point, or a
  witnessed calibration, and its VOI is computed against the tracker revenue at stake. At $3/Dth, 20,000 Dth/mo is
  ≈ $0.72M/yr.

**Leak detection.** CPM (API RP 1130) is a real-time balance [FACT-U]. Prover's R1 engine can provide *evidence*
for leak-detection review, but alarm and shutdown remain controller acts (`execution_authorized = false`).

**Gym.** The synthetic network generator with seeded meter biases, chromatograph drift, linepack model error,
slow leaks, theft at gathering taps, and nomination/allocation errors *is* the gym's hidden state. GATE-TOUCH-02-style
coverage (85–95%) becomes an agent-evaluation metric.

---

## 5. §21 Bullion — accounting through franken_accounting, and the metric engine (L4260–4798)

### 5.1 Subsystem and mission
Four crates (L4262–4266):
- `fmine-metalacct`: metal and inventory subledger;
- `fmine-acctpack`: mining domain pack;
- `fmine-metrics`: metric engine;
- `fmine-fa-bridge`: **the only FA client**.

Doctrine (L4272–4289):
1. **FA is the only book of record.** Balances are FA folds, read through certified reads and cited by certificate.
   At an ERP company the ERP stays statutory, and **FA is a reconciling analytical book that must agree with the
   ERP's trial balance**. Every difference is a cited register item, and Workpapers support the entries controllers
   post in their own ERP.
2. **FrankenMining owns operational truth and estimates.** Every estimate that moves money (NRV, depletion rates,
   ARO PV, impairment, MTM, stream drawdown, royalties, survey true-ups) enters FA as a certified **`Workpaper`** on
   the entry it supports.
3. **No second posting universe.** Physical detail enters FA only as reviewed summaries (FA-INV-12 external-subledger
   form).
4. **Judgment stays with humans.** "FA will never decide GAAP treatment." Each policy choice (E&E, stripping, NRV
   reversal, CGU, sustaining vs growth) is a named, versioned policy object with an approver.
5. **Agents prepare; humans authorize.**

### 5.2 FA facts that shape the design (L4291–4303; at FA `53c6e953`)
- FA is ≈ 793K LOC with much of it PARTIAL or NOT_STARTED (CTA consolidation, CloseRun DAG). Pin the rev and run
  your own acceptance suite.
- **Single writer per book.** Per-post latency was 118→439 ms over 300 posts in a debug build, so post summaries.
- **No metal or mass units**: money-only legs.
- **Canon cannot multiply, divide or use tables, and outputs only Original or Adjusting.** Canon rules are therefore
  account determination only, and FrankenMining computes every amount.
- **Eight fixed dimension kinds plus `legal_entity` and `party`; no custom kinds.** Never repurpose `fund`/`grant`,
  because they drive fund-balance closing.
- **Eight REA event kinds, no `Custom(id)`.** Use `PostEntry`/`PostBatch`, with `RecordEvent` only for
  `Shipment`/`Sale`.
- FrankenMining-generated evidence grades `Generated` and is self-sourced, so it needs a third-party document plus
  a human review.
- SoD approvals are unsigned (V19), so SoD evidence is HYPOTHESIS-grade.
- FA has no plugin or domain-pack concept, so the pack lives in FrankenMining.

### 5.3 The bridge — exactly how FA is invoked (L4305–4407)
**Transport (L4307–4315):**
- Primary: `fad` hosts each book under a writer lease. The bridge shells out to **`fa --json` robot verbs** (NDJSON
  envelope, **exit codes 0 and 2–8**, refusal objects).
- Fallback: a **signed intent outbox**. A finance operator or job runs `fa post --intent … --dry-run` /
  `fa commit --plan …`. *Intent bytes and idempotency keys are identical on both paths*, so switching cannot
  double-post.
- Agents use `fa-mcp` on drafts only.
- Embedded `fa::Book` appears only in `tools/fa-conformance`, so FA's nightly toolchain and pins are never imposed.

**Book topology (L4317–4324):**
- one book per (functional-currency group × primary basis), with `legal_entity` balancing;
- secondary-basis and local-statutory books run as full books until `AdjustmentLayer` (V27);
- a **management book** carries AISC and cost-category tags;
- JV entities get their own books, and partners receive `.fab` bundles verifiable with `fa-verify`;
- as a non-operator, the operator's certified statements are imported as evidence;
- `registries/books.toml` maps (site, entity) → books.

**Granularity (L4326–4335):**
- One external-subledger summary per (site, flow family, month, book), with families `ore`, `wip`, `fg` and
  `cost`.
- Close entries are one per site-month-book; sales are per shipment or invoice.
- **Truck-, assay- and shift-level postings are prohibited (G-BULL-5).**

**Merkle-folded detail (L4337–4347):**
- Each (account, side, dimension tuple) is one detail row whose `source_digest` is the **MMR root** of the ledger
  slice that folds to it.
- Limits are ≤ 128 rows, ≤ 32 legs and ≤ 8 KiB per entry. Overflow splits deterministically by `cost_center`, then
  `product`.
- **Idempotency key grammar** is `fmine1:<book>:<slot_kind>:<site>:<family|step>:<period>:g<gen>`, e.g.
  `fmine1:BK-USD-IFRS:extsub:SITE-NV01:ore:2027-03:g0`. `gen` increments only through a supersession record.
- FA identity: vid(Entry) = H(book ‖ principal_scope ‖ idempotency_key).

**The posting-slot automaton** (L4348–4361). Its Petri invariant is one token per slot and at most one live
`Original`:

```text
Planned → Prepared{workpaper_digest,payload} → Imported{doc_oid} (ImportReceipt Connector{franken_mining/metalacct,v})
→ Reviewed{attestation_vid} (independent human; OB-REVIEW resolves) → Planned@FA{plan_digest} (fa post --intent --dry-run --plan-out)
→ Committed{EntryRef,cert}
  exit 3/7 → Refused{FA-REF-nnn} (human triage; never auto-modify)
  exit 6 → Replan | ALARM (IDEMPOTENCY_CONFLICT ⇒ our bug)
  timeout → Indeterminate → reconcile by key → Committed | Planned
Committed → recompute differs → Drift → Replace (open period: Reversal + Replacement, g+1) | Adjusting EstimateChange (closed period, new slot)
```

**The evidence grading triple (L4363–4370).** Every summary cites:
1. the `Workpaper` (grade `Generated`);
2. ≥ 1 *non-self-sourced* document (survey, lab certificates, weighbridge totals, invoice);
3. the independent human `Reviewed{against: workpaper_digest}`.

Service principals use the `Production`/`Preparer` profiles with caveats (`entities ⊆ site`, `accounts ⊆ subtree`,
`amount ≤`, `requires_dry_run`), **never the `Agent` profile on trunk**.

**Interim postures (L4372–4380).** Each is correct now and stays correct later:

| FA gap | Interim posture | Switch-over |
|---|---|---|
| Metal units | Money-only legs | From the first *open* period after FA ships balanced unit rows; no back-posting |
| Custom dimensions | Chart-leaf encoding | Prospectively |
| Custom REA | `PostEntry`/`PostBatch` | Canon rules after `Custom(id)` |
| Tiered NCI | The JV engine computes attributable figures citing FA certificates | When fa-76hy lands, FrankenMining's computation becomes an oracle cross-check |

**Acceptance suite** (INT-FA-001 = FA-ACC-01…13, L4382–4398):
- envelope and exit dictionary, with exit 1 never emitted;
- an identical `PostBatch` → `already_recorded`;
- same key, different members → exit 6;
- 128/129-row and non-folding Workpapers;
- Generated-only evidence under the Agent profile refused;
- an Original into a Closed period → exit 7 `FA-REF-010`, while an Adjusting with approval is accepted;
- `fa replay` byte-identical;
- `fa bundle produce` → `fa-verify`, with a one-byte tamper → exit 8;
- p99 ≤ 2 s/post at 10⁵ entries with slope ≤ 0.02 ms/entry;
- an unbalanced metal leg → `FA-REF-001`;
- a second `fad` → `FA-REF-018`, degrading to the outbox;
- kill `fad` between dry-run and commit over 1,000 LabRuntime seeds: no duplicate;
- `PostBatch` of external-subledger summaries.

**✖ KILL-1** (L4400–4405). (a) If FA-ACC-09 fails at month 9 (p99 > 10 s), post monthly only. (b) If FA still lacks
metal units at month 15, run a local certified ledger with FA as a draft adapter. **"Never fork FA, never build a
GL."**

### 5.4 Chart, dimensions and domain pack
**Chart (L4411–4426).** IFRS and US GAAP variants are applied by `OpenAccount` schema-control intents. Leaf
families: stockpiles, WIP, doré, concentrate, mineral properties, stripping assets, E&E, CIP split
sustaining/growth, ARO asset and provision, stream deferred revenue, provisional pricing, royalties and taxes,
hedges/CFH, NCI, and statistical production and reserve accounts.

**Dimension map (L4428–4437):**

| Dimension | Mining meaning |
|---|---|
| `legal_entity` | legal entity (balancing) |
| `party` | smelters, offtakers, JV partners, streamers, governments |
| `region` | country > complex > mine > pit |
| `segment` | IFRS 8/ASC 280 segment; CGU |
| `cost_center` | process stage |
| `project` | AFE, stripping component, exploration |
| `product` | metals and products |
| `department` | spare, or WGC category |

**The 17-part domain pack** (L4439–4461) names the FA intents explicitly. FrankenMining computes; FA records via:
- `Adjusting EstimateChange`: true-ups, ARO revisions, closed-period drift.
- `PostEntry`: NRV, impairment after scenario rehearsal, hedges.
- `Allocate`, `Reclass`: production cost absorption, stripping.
- `Adjusting` rule with amount input, later `Depreciate`: UoP DD&A from Hallmark reserves at the effective date.
- `Accrue`: ARO, royalties, mining taxes.
- `RecordEvent(Shipment/Sale)`, `RecordInvoice`, `ApplyReceipt`, plus explicit adjustment legs: concentrate and
  bullion sales with QP/MTM/provisional-final invoices.
- Native subledgers with `RecordInvoice`/`RecordBill`: JV operator billing.
- `project` dimension and CIP leaves: capital projects.
- Certified reads and `StatementDefinition`s: non-GAAP metrics and reconciliation schedules.
- `ImportDocument(kind Disclosure)` + QP `Attest`: the reserve register.
- Schema-control intents and **`PolicyControl` activation with dual control**: chart, dimensions, Canon rules,
  StatementDefinitions.
- Results filed as evidence over certified reads: close controls.

**NRV workflow (L4463–4471)** is the four-step pattern:
1. Touchstone posteriors give quantity distributions.
2. Bullion computes cost per recoverable oz, NRV at a policy `Rate` document per class, and **P(NRV < carrying
   value)**.
3. Above a policy threshold, or at period end, a Workpaper goes to the controller.
4. The controller reviews, and an `Adjusting` entry posts per book. IAS 2.33 reversal vs the ASC 330 new cost
   basis is a per-book policy object.

### 5.5 The metric engine (L4473–4678)
- **One authority per number.** FA owns actual costs. FrankenMining owns drivers, plans and *metric definitions*.
- **One function, two inputs (PO-PUSH-9).** `aisc(rules_version, inputs)` runs identically on plan
  (driver quantities × rates) and on FA-certified actuals.
- **Rules are versioned data.** WGC 2013/2018 includes and excludes specific items. The **sustaining vs
  non-sustaining test**: non-sustaining if it raises production, NPV or reserves by ≥ 10% *and* gives no net cash in
  12 months; pushbacks are sustaining unless ≥ 12 months *and* ore phase > 5 years.
- **Variants are named adjustment layers with reason codes**: by-product vs co-product, compensation-adjusted,
  attributable vs consolidated, and **aggregation layers** (company AISC = Σ sold-weighted site + L_corp + L_JV,
  with L_corp always +$23.57 to +$88.66/oz over 16 quarters). An undecomposable gap is a refusal (G-BULL-3).
- **Definition flags**: `byproduct_credit_location`, `includes_inventory_adjustments`, `per_oz_denominator`
  (Produced/Sold).
- **AISC is never an objective.** Its shadow price is published.
- **`CostDriverCard`** (L4516–4525): per site and cost pool, with driver, fixed/variable split, rate distribution,
  *the FA certificate IDs it was fitted on*, valid time and colour `Estimated`. Price-linked lines use the *same
  price draw* as revenue.
- **LMDI variance waterfall** (L4527–4553):
  - AISC = C/oz_sold, with oz_sold = T·g·R·B·S. B is the metal-balance/in-circuit factor; S is sold/produced.
  - Effect_f = L(AISC_a, AISC_p)·Δln f, with the log-mean L(x, y) = (x − y)/(ln x − ln y). It is exact and
    order-independent (PO-PUSH-10, to the cent).
  - Additive cost lines are split pro rata within the cost effect.
  - Residuals feed calibration.
  - On public data it is **descriptive, not causal**. Non-positive factors fall back to a signed additive split.
    Every bar carries a rounding interval, and an interval containing zero prints "*sign not determined*". The
    printed-vs-recomputed rate gap is listed, never absorbed.
- **Other metrics**: C1, cash cost, GEO (price-ratio basis named), CSC/GEO, reserve replacement under one
  registered definition (190% Au vs 504% GEO), and ROCE.
- **Public lane** `fmine assure public --issuer barrick` (L4570–4586):
  - a pinned source registry (URL, retrieval time, sha256);
  - label-anchored import;
  - a **live-dependency proof**: deleting a file refuses, and perturbing a cell by one ULP moves the value and the
    state root;
  - byte-identical reruns, with the state root committing to the input manifest;
  - zero uncited numbers;
  - every company figure must reproduce its filed page *and label* (period, basis, metal coverage, denominator,
    ownership);
  - synthetic fixtures print `synthetic`.
- **FY2026 forecast record** (L4588–4613):
  - information cut-off and input manifest;
  - basis rules, including re-segmentation rules;
  - the Q4-implied (FY − 9M) quantity, scored with the **interval score** against two pre-registered baselines
    (issuer guidance and run-rate persistence);
  - rules hashed and **externally time-proved** (RFC 3161 or OpenTimestamps) before any issuer contact;
  - a no-MNPI attestation, with `post-contact` flagged;
  - n_eff and Clopper–Pearson reported; "separating 80% from 60% coverage needs n ≈ 35".
- **GATE-BULL-01, three parts** (L4638–4674):
  1. **Extraction fidelity** of 100% against an independent reference read.
  2. **Identity accounting in five states**: (i) consistent; (ii) explained by a named layer (*stated* or
     *reconstructed*); (iii) issuer discrepancy, with an exact certificate in rationals and an *inclusion-minimal*
     cell set; (iv) undecidable from public data, naming the missing fact; (v) refused, naming the missing input.
     The rounding construction (rounded subtotal vs sum of rounded lines) is **declared per table family, never
     chosen per instance**. A mutation test shows that classification can't stand in for fidelity.
  3. **Issuer consistency** reported with no threshold (84/89).

### 5.6 Close orchestration and the human bottleneck (L4680–4719)
FA's CloseRun is NOT_STARTED, so FrankenMining orders 16 durable-obligation steps:
1. bank recs;
2. surveys;
3. **Touchstone certificate**;
4. NRV;
5. MTM;
6. DD&A and stripping;
7. ARO accretion;
8. royalties and taxes;
9. streams;
10. hedges;
11. JV billing;
12. intercompany;
13. `fa revalue`;
14. `fa consolidate --certify`;
15. statements and `IssueStatements`;
16. non-GAAP metrics.

These become `CloseTask` vertices with `DEPENDS_ON` edges once FA's CloseRun lands.

**GB-28 queueing** (L4703–4719):
- Writer time t(n) = a + b·n, with a = 0.118 s and b = 1.07 ms/entry.
- Per-truck posting gives ρ ≈ 5.6.
- Daily site-family posting fits the writer, but the review load is ρ_review = 7.5 (12 reviews/site/day × 30 ×
  10 min ÷ 480 min).
- Monthly posting gives ρ ≈ 0.25.
- "**The binding server is the human reviewer that FA-INV-12 requires, not FA's writer.**" Flip: an authenticated
  delegated reviewer (V19).

### 5.7 Guards, POs, gates
- **G-BULL-1…6** (L4723–4730):
  - 1: no authoritative balance;
  - 2: no review/document → hold in `Prepared`;
  - 3: undecomposable gap;
  - 4: "plan-only metric" watermark;
  - 5: no fine-grained posting;
  - 6: no `rules_version`.
- **POs**: PO-PUSH-9/10; PO-BULL-1 exactly-once; PO-BULL-2 outbox replay idempotent over 1,000 seeds; PO-BULL-3
  Merkle fold; PO-BULL-4 variants to $0.01/oz.
- **Gates**: INT-FA-001; ✖ GATE-BULL-01 (kill if blind-file fidelity < 80% or two reviewers say "nothing new");
  GATE-BULL-02 (synthetic book); GATE-BULL-03 (site waterfall in the site's reporting unit).

### 5.8 Falsifiers, cards, open items
- **GB-26** (L4750–4772): the LMDI example sums to +$144.98. The sequential method gives grade +$66.67 or +$69.80
  depending on order. **The sustaining deferral flatters AISC by $41/oz.** North Mara shows that the bridge doesn't
  close without S.
- **GB-27** (L4774–4785): GEO falls 220 koz with no physical change when gold moves from $3,000 to $4,500. Barrick
  uses fixed reserve prices for pay, which moves the effect into a "ratio basis" layer.
- **OPEN-BULL-1…4**: compensation-adjusted basis; FA's O(n) growth; delegated reviewer; reserve-replacement bases
  (resolved).

### 5.9 Transplantable ideas
1. **One bridge crate, two transports with byte-identical intents and keys.**
2. **A posting-slot automaton with a Petri invariant**, plus Drift → Replace vs `Adjusting EstimateChange` split by
   open/closed period.
3. **An idempotency-key grammar** that encodes book, slot kind, site, family, period and generation.
4. **Merkle-folded summaries.** An auditor can descend from an FA leg to every source by digest.
5. **The evidence triple** (generated + independent document + human review).
6. **Interim postures that stay correct after upstream fixes**, with no back-posting.
7. **An acceptance suite run against the pinned upstream rev**, with a two-trigger kill.
8. **One metric function for plan and actual**, with rules as versioned data and variants as named layers.
9. **LMDI bridges with rounding intervals and "sign not determined".**
10. **A public lane with a live-dependency proof and five-state identity accounting.**
11. **Externally time-stamped forecast records**, scored with interval scores against baselines.
12. **Queueing analysis showing that the human reviewer binds.**

### 5.10 Pipeline analog — **[PROPOSAL] `Tariff`**
`Tariff` covers FERC regulatory accounting, cost of service, contract billing and the midstream metric engine.

**Books.** The topology maps cleanly [FACT-U throughout]:
- Each FERC-jurisdictional pipeline is typically its own legal entity filing its own Form 2/2-A (gas) or Form 6
  (oil), so `legal_entity` balancing is natural.
- **One GAAP book per (entity group × functional currency).**
- **A FERC-regulatory book** under the Uniform System of Accounts: 18 CFR Part 201 for gas, Part 352 for oil.
  - It runs as a *full* book until FA's `AdjustmentLayer` exists.
  - Differences from GAAP are cited register items: acquisition adjustments (acct 114), AFUDC equity vs debt,
    regulatory assets and liabilities, and original-cost plant.
- **A tax book**, carrying the ADIT and excess-ADIT detail used in rate cases.
- **A management book** carrying EBITDA, DCF and maintenance-vs-growth tags.
- **JV pipelines** (very common) get their own books, with partner `.fab` bundles verifiable by `fa-verify`. A
  non-operated interest imports the operator's certified statements.

**ERP context.** Nearly every operator already runs an ERP plus gas-management and measurement systems, so
doctrine 1's "FA as reconciling analytical book that agrees with the ERP TB" is the default posture.

**Chart leaves (OpenAccount):**
- plant in service by FERC plant account (transmission mains, compressor station equipment, measuring and
  regulating station equipment), CWIP, AFUDC;
- accumulated depreciation, including **cost of removal / negative salvage**;
- regulatory assets and liabilities (tracker deferrals, rate refunds, excess ADIT);
- **gas stored underground (base and working), system gas, linepack**, line fill and tank inventory;
- imbalances receivable and payable (shipper and OBA);
- fuel retained in-kind;
- deferred revenue (contributions in aid of construction, negotiated-rate prepayments);
- ARO;
- equity-method investments.

**Dimensions:**

| Dimension | Pipeline meaning |
|---|---|
| `legal_entity` | the jurisdictional pipeline |
| `party` | shippers, producers, interconnect and OBA counterparties, marketing affiliates (Standards-of-Conduct walled), JV partners, landowners, taxing authorities |
| `region` | system > zone > segment > station |
| `segment` | ASC 280 segment (gathering & processing, transmission, storage, liquids, terminals) |
| `cost_center` | compression, measurement, gas control, integrity, ROW |
| `project` | FERC CP-docket project or AFE |
| `product` | service (FT, IT, NNS, PAL, firm storage, interruptible storage) or commodity stream (residue, ethane, propane, crude grades, refined products) |
| `department` | spare |

FERC account numbers use **chart-leaf encoding**, as in the interim posture.

**Units interim posture.** FA has no Dth, Mcf or bbl units. Use money-only legs, with quantities in Workpaper rows
and Prover's flow ledger. Switch only from the first open period after FA ships balanced `DTH`/`MCF`/`BBL`/`GAL`
units. This is the same as the XAU_OZ rule.

**Posting granularity.** Never post per meter per gas day. One external-subledger summary per (system, flow family,
month, book):
- `thru`: transport and storage revenue;
- `inv`: linepack, storage, line fill, tanks;
- `fuel`: retained vs consumed vs LAUF;
- `imb`: imbalances and cash-outs;
- `gp`: gathering and processing settlements;
- `cost`: O&M by FERC account;
- `cap`: CWIP/AFUDC.

Example key: `fpl1:BK-USD-FERC:extsub:SYS-TX01:fuel:2027-03:g0`. GB-28's arithmetic is *worse* for pipelines:
thousands of meters × 30 gas days × several books. Monthly summaries with a human reviewer remain the binding
design.

**Domain pack [PROPOSAL], with each part's FA intent:**
1. **Measurement and inventory subledger.** Linepack, storage, line fill and tank posteriors from Prover. PPAs post
   as `Adjusting EstimateChange` in closed periods. Inventory is valued at lower of cost or NRV/market per
   inventory class policy.
2. **Contract billing** under FERC tariffs and NAESB:
   - reservation (demand) × contract MDQ, plus usage/commodity, fuel retention, and surcharges (ACA, fuel tracker,
     electric-power cost tracker);
   - overrun and authorized/unauthorized penalties;
   - capacity-release credits;
   - negotiated and discounted rates.

   Posted via `RecordInvoice`/`ApplyReceipt`. Liquids batch deliveries go through `RecordEvent(Shipment)`.
3. **G&P contract settlement.**
   - Fee-based, POP, keep-whole, and **MVC deficiency payments** (an ASC 606 shortfall-revenue judgment).
   - Price-linked lines share the Open Season `market` draw, as royalties do in mining.
   - Posted via `RecordEvent(Sale)`/`PostEntry`.
4. **Cost-of-service and rate-base engine:**
   - rate base = gross plant − accumulated depreciation − ADIT ± regulatory assets/liabilities + working capital;
   - return = rate base × WACC (equity per the FERC DCF/CAPM methodology policy [FACT-U, policy in flux]);
   - plus O&M, depreciation, taxes;
   - giving the revenue requirement, then rate design (SFV).

   This is FrankenMining-computed, carried as Workpapers, and FA records only resulting entries (rate-refund
   provisions via `Accrue`).
5. **Depreciation.** Composite group rates set in rate cases (remaining life, negative salvage) go through
   `PolicyControl` activation with dual control, then `Depreciate`. Economic-life studies tied to supply-basin life
   read the Stamp register (the Hallmark UoP analog; §8.10).
6. **AFUDC** (debt and equity per the FERC formula), CWIP→plant `Reclass` at in-service.
7. **ASC 980 regulatory assets and liabilities.** Tracker deferrals, excess-ADIT amortization and rate refunds
   subject to refund are `Accrue`/`Adjusting` entries, each citing the order or settlement as an
   `ImportDocument(kind Disclosure)`.
8. **ARO and abandonment** (from Setback; often unrecognized under ASC 410-20 for indeterminate dates; the register
   carries the reason).
9. **Impairment.** ASC 360 asset groups per system and ASC 350 goodwill, run over the scenario index.
10. **JV and equity method.** ASC 323, operator billing, and drop-down accounting under common control.
11. **Ad valorem and property taxes** (large for pipelines), via `Accrue`.
12. **Capital project accounting.** Maintenance vs growth classification, with an attested decision per project
    (the WGC-rule analog; below).
13. **Non-GAAP metrics and reconciliation schedules** as `StatementDefinition`s.
14. **FERC form pages as `StatementDefinition`s.** Form 2 pages (gas account p. 520 [FACT-U]), Form 6 **page 700**
    (the per-pipeline cost-of-service summary used in oil index reviews [FACT-U]), and Form 3-Q/6-Q quarterly
    pages. All are rendered from certified reads.

**Midstream close (proposed order):**
1. bank recs;
2. measurement close (EFM validation, chromatograph analyses, PPAs);
3. **Prover certificate**;
4. allocations (PDA/OBA, shipper, producer);
5. imbalance valuation and cash-out;
6. billing (reservation, usage, surcharges, release credits);
7. G&P settlements;
8. inventory valuation;
9. depreciation, AFUDC, CWIP→plant;
10. ARO accretion;
11. regulatory-asset and liability roll-forwards;
12. ad valorem;
13. JV billing;
14. intercompany, Standards-of-Conduct-compliant;
15. `fa consolidate --certify`, with `fa revalue` for cross-border CAD/MXN entities;
16. statements and `IssueStatements`;
17. non-GAAP;
18. regulatory quarterly forms.

**Metric engine, the AISC analogs:**
- **Adjusted EBITDA, DCF, distribution or dividend coverage, and leverage per *credit-agreement* definition.**
  Leverage often includes "material project EBITDA adjustments", a named layer [FACT-U].
- **Maintenance vs growth capex is the WGC sustaining test's twin.** MLP partnership agreements define maintenance
  capex as spend to maintain operating capacity or income [FACT-U]; companies publish "estimated" vs actual
  maintenance capital. Store the rule as versioned data. Every project needs an attested classification, and
  G-BULL-3 refuses unexplained reclassification.
- **GB-26 transplants exactly.** *Maintenance deferral flatters DCF and coverage while raising integrity hazard*,
  so the Manifold card must show both.
- **One function, two inputs:** `dcf(rules_version, inputs)` runs on plan and on FA-certified actuals.
- **LMDI identities:**
  - transport revenue = Σ MDQ × reservation rate × days × (1 − discount) + throughput × usage rate;
  - unit O&M ($/Dth or $/Dth-mile) = C / (capacity × utilization × haul distance);
  - G&P margin = inlet volume × GPM × recovery × (NGL price − frac and T&F) + fees.

  Each factor's effect is exact and order-independent, with rounding intervals.
- **GB-27 analog:** "Bcfe/d" and "boe" throughput on a 6:1 energy basis vs a price-ratio basis. A comp-plan
  throughput KPI on a value basis moves with the gas/NGL price ratio. Name the basis.
- **Public lane.** `fpl assure public --pipeline <FERC-CID>` reproduces the following from public data:
  - FERC Form 2/6 values (eLibrary and XBRL; FERC moved Forms 1/2/6/60/714 to XBRL in 2021 [FACT-U]);
  - **Form 6 page 700** cost of service;
  - **Form 549B Index of Customers**: contract MDQ, rate schedule and term, a public contract register [FACT-U];
  - PHMSA annual-report mileage;
  - EIA-176/191/757 data;
  - EPA GHGRP Subpart W data;
  - 10-K segment tables.

  Use the five-state identity accounting, label-anchored import, live-dependency proof and sha256-registered
  inputs.

  The FY forecast record (time-stamped throughput, EBITDA and coverage per public pipeline, scored against guidance
  and persistence baselines) is a cheap, trust-building M0 like FrankenMining's. It also suits a gym leaderboard
  well.
- **Info walls.** **FERC Standards of Conduct** (Order 717 [FACT-U]) restrict transmission-function information
  flowing to marketing-function employees. This is the pipeline twin of the MNPI wall, and agent sessions must
  respect it. **CEII** (e.g., Form 567 flow diagrams [FACT-U]) is a further wall.

---

## 6. §22 Helm I — DecisionCards and the value of information (L4800–4947)

### 6.1 Subsystem and mission
`fmine-decide`, built over asupersync's **`franken_decision`** (`LossMatrix`, `Posterior`, `FallbackPolicy`,
`DecisionContract`, `DecisionAuditEntry`, `evaluate`), with lifted `fs-voi` and `fs-robust` patterns (L4802–4804).

"**The DecisionCard is the unit of delivery to executives**, not a dashboard" (L4808–4809).

### 6.2 Object model (L4826–4845)
- **`DecisionCard`**:
  - id, question, owner, `as_known_at: AnchorRef`;
  - alternatives (**always** including "do nothing" and, where relevant, "buy information first");
  - `loss: LossMatrixRef` (alternative × scenario, with units);
  - `flips: Vec<FlipCondition>` (break-evens and ranking-flip probabilities);
  - `kpi_prices: Vec<ShadowPrice>`;
  - `info_options: Vec<InformationOption>`;
  - `uu: UuTerm` (priced, bounded or flip margin, never absent);
  - `monitors`, `kill_gates`, `registered_forecasts`;
  - `color`;
  - `signoffs: Vec<SignoffRequirement>`;
  - `refusals`.

  It is emitted with a `DecisionAuditEntry`. **No authorization field exists** (L4810–4812).
- **`AltStats`**: mean, P10/P50/P90, `cvar: Option<(α, Money)>`, (mean, max) regret, `selection_freq`, evidence.
- **`FlipCondition`**: input ClaimRef, threshold, direction, `p_flip`, new choice.
- **`InformationOption`**: action, cost, delay, `evsi: Estimate<Money>`,
  `status: Positive | Negative | Indeterminate{se}`, `flips_if`.
- **Evidence-challenge packet** (BD-349, L4818–4822): when the supported action is to check or correct a source,
  the deliverable is a packet, not a card. It carries every operand's locator, the owner role, the uses blocked and
  the closing document. "A DecisionCard needs actions, states and utilities," and a card built from public
  exceptions refuses rather than invent an NPV.

### 6.3 Algorithms and mathematics
- **Preposterior VOI** (L4865–4869): VOI(o) = E_y[max_a E(U | a, y)] − max_a E(U | a).
  - Computed by **nested Monte Carlo with common random numbers and control variates**, reporting the MC SE.
  - `Indeterminate` when the sign of net VOI is unresolved at 2·SE.
- **Closed forms only on Gaussian sub-problems** (L4870–4871): `fs-voi`'s ranking-flip probability and top-two EVPI
  surrogate.
- **Narrow adoption** (L4872–4873): VOI attaches to *discrete commitments*. **"Whole-mine POMDPs are rejected for
  v1."**
- **The zero-VOI check comes first**: "no test result changes the choice" is the cheapest correct answer
  (L4874–4875).
- **Entropy-based information is a secondary column, never the ranking key** (L4876–4877).
- **Submodular batching** (L4878–4880) uses the coverage objective with an approximation certificate. No such
  certificate is claimed for VOI batches, since VOI isn't submodular (Krause & Guestrin).
- **Robustness views on every card** (L4882–4893):
  - regret against the *same* scenario set (PO-PUSH-11, regret ≥ 0);
  - **minimax regret and Wasserstein DRO** over contested scenario-family weights, via the exact Mohajerin
    Esfahani–Kuhn dual on discrete support (`fs-dfo::dro`);
  - **selection stability** over ≥ 200 bootstrap resamples, with < 0.8 flagged "fragile" and the runner-up and flip
    probability shown;
  - the UU term as a flip margin ("reverses if an unmodelled event costs more than $X before 2029").
- **GB-29** (L4929–4947): two-state recovery, P(high) = 0.6, +$300M vs −$200M, EV $100M, EVPI $80M. An 85%-accurate
  test costs $6M plus 6 months ($3.8M).
  - P(test says "high") = 0.57 → P(high) = 0.895, EV $247M.
  - P(test says "low") = 0.43 → P(high) = 0.209, EV −$95M, don't build.
  - **EVSI = $41.0M ≫ $9.8M**, so buy the testwork.
  - Flips: accuracy < ~73%, or prior ≥ 34/43 ≈ 0.79, makes EVSI = 0.

### 6.4 Uncertainty and evidence
- **The card's headline colour is the weakest colour among material inputs** (`fs-robust` `weakest_color`). A
  higher colour is refused (G-HELM-3).
- A top-3 sensitivity input that is `Assumed` gets a banner (G-HELM-5).
- VOI without its SE or status is refused (G-HELM-6).
- Cards are **audited on process** ("complete, built as known at the time, flips stated") as well as scored on
  outcomes. "A decision is never judged by its outcome alone" (L4815–4817).
- **The retrospective no-hindsight rule** (L4895–4901): retrospective cards are built bitemporally via `AS KNOWN AT`,
  and later evidence is refused (G-HELM-4). Two retrospective cards are M1's test of whether cards change executive
  conversations.

### 6.5 Decision and money linkage
The decision catalogue (L4847–4861) maps every subsystem to card sources:
- Lodestar: exploration;
- Strata: infill;
- Pushback: pushback, cut-off, stockpile, GC destinations batched per blast;
- Headframe: fleet, maintenance;
- Crucible: grind, blend;
- Freeboard: TSF raise, pumping, closure;
- Muster: roster;
- Touchstone: measurement and audit;
- Helm II: capital, juniors, M&A, buybacks, streams;
- Hallmark: reserve-statement support (the CP decides).

KPI shadow prices sit on cards (§23.6).

### 6.6 Agent surfaces
- `fmine decide card <decision>` (prepare): drafts the card with VOI and flips (L6797).
- Release requires a HumanAuthorityToken, which agents cannot mint (L6827).
- Agent forecasts are registered and scored per agent, so trust is earned (L6828).

### 6.7 Guards, POs, gates
- **G-HELM-1…7**, evaluated in order (L4905–4913):
  - 1: pricing a hard constraint or setting an INV-002 flag → no card;
  - 2: no do-nothing alternative;
  - 3: colour laundering;
  - 4: hindsight;
  - 5: assumption banner;
  - 6: VOI SE;
  - 7: regret on a mismatched scenario set.
- **POs**: VOI ≥ 0 and unbiased on conjugate toys; card digest a pure function of (anchor, inputs, seeds, code);
  every registered forecast resolves or declares non-resolution.
- **GATE-HELM-01**: two retrospective cards; at least one judged decision-changing by an executive panel.
- **GATE-HELM-02** (L4925): the MC VOI estimator recovers closed-form EVSI on K problems via **a χ² test of the K
  standardized deviations of 100-seed means at α = 0.01**. The per-seed 2·SE rule is rejected, because an unbiased
  estimator passes it with probability 0.0095, and the per-problem rule passes with 0.9545^K. This is a nice example
  of a gate designed by thinking about false-fail rates.

### 6.8 Falsifiers
- GATE-HELM-01 is the business falsifier: do cards change conversations at all?
- GB-29's flips.

### 6.9 Transplantable ideas
1. **The card schema with no authorization field**, mandatory do-nothing and buy-information alternatives, flip
   conditions with p_flip, and a UU term that can't be absent.
2. **Preposterior VOI with CRN and control variates**, a three-state sign, and the zero-VOI check first.
3. **Weakest-input colour.**
4. **Selection-frequency bootstrap and "fragile".**
5. **Bitemporal retrospective cards** as the go-to-market test.
6. **Evidence-challenge packets for findings that are not decisions.**
7. **Narrow VOI attached to discrete commitments; no whole-system POMDP in v1.** This bears directly on a gym: the
   *environment* can be a POMDP, but the agent-facing decision artefact is the discrete card.

### 6.10 Pipeline analog — **[PROPOSAL] `Manifold`**
Flows meet at a manifold and are routed down one of several paths. The decision catalogue becomes:

| Decision | Card source | Alternatives (always including do-nothing and buy-info) | Dominant uncertainty / VOI option |
|---|---|---|---|
| Compression add / re-wheel / electrification | Prover, Open Season | add HP, uprate, loop, curtail, defer | peak-day demand tail (GB-21 analog), power price; *info:* shipper demand survey, binding open season |
| ILI scheduling and tool selection | Coupon | MFL now, EMAT/UT crack tool, hydrotest, direct assessment, pressure restriction | threat state per segment; *info:* tool resolution (detection-capability LR) |
| Dig program | Coupon | dig set A/B, re-inspect, restrict pressure | anomaly growth rates; expected-loss threshold (GB-22 analog) |
| MAOP reconfirmation method | Coupon / Stamp | pressure test, replace, ECA, pressure reduction, alternative technology [FACT-U: 192.624 methods] | records TVC completeness, material properties; *info:* in-situ material verification |
| Expansion FID / open season | Open Season | build at subscribed size, upsize, phase, abandon | precedent-agreement subscription, permitting path |
| Contract renewal / recontracting | Tariff | renew at max rate, discount, negotiated rate, let roll off, ROFR terms | basis spreads, shipper alternatives |
| Rate case timing (NGA §4 vs settlement moratorium) | Tariff | file, settle, stay | allowed ROE methodology; Section 5 complaint hazard |
| RMV / leak-detection upgrade | Coupon / Setback | install set, defer, alternative mitigation | consequence in HCA; rule compliance dates are hard floors |
| Measurement audit / check meter | Prover | ultrasonic check meter, witness test, chromatograph replacement | identifiability (GB-25 analog) |
| Methane mitigation | Blowdown | pneumatic replacement, rod-packing program, LDAR frequency, flare vs vapor recovery | source-class bias posterior, regulation path |
| Controller schedule | Console | schedules within the fatigue envelope only | fatigue-risk profile; hours limits are hard |
| Abandonment / conversion of service | Setback / Tariff | abandon in place, remove, idle, sell | ARO measurands, NGA §7(b) approval path |

- **The GB-29 analog is the open season.** A non-binding open season, then a binding precedent-agreement process,
  is "buying information first" before FID. EVSI is large when a weak subscription would *flip* the build decision,
  and zero when the project is already anchored by a foundation shipper.
- **Retrospective card candidates** (built AS KNOWN AT the FID date): greenfield interstate projects later cancelled
  or delayed by permitting litigation. Atlantic Coast, Constitution, PennEast and Mountain Valley are the obvious US
  set [FACT-U; verify dates and cost histories before use]. GATE-HELM-01's two retrospective cards could come
  straight from them.
- **Gym implication.** Agents propose `prepare_card` effects. The environment resolves the registered forecasts.
  Agents are scored on both outcome (realized value) and process (card completeness, honest colour, stated flips,
  no hindsight), as §22.1 prescribes.

---

## 7. §23 Helm II — CapitalProgram, executive optimization and the scenario index (L4949–5354)

### 7.1 Subsystem and mission
Crates `fmine-capital` (candidates, programme, options, country regimes), `fmine-econ` (cash flows, fiscal terms,
scenario index) and `fmine-calib::refclass` (L4951–4954).

**Verdict (L4960–4965):**
- **H7a, NPV/IRR plus hurdle rate:** rejected as the rule, kept as a reporting column. It ignores overrun bias,
  concentrates price beta and makes exploration look NPV-negative. Tanami 2 grew roughly 1.8–2.1×; Pascua-Lama was
  written down $5.2B in Q2 2013.
- **H7b, mean-CVaR over shared scenarios:** the risk layer, always shown with selection frequency.
- **H7c, staged real options:** adopted. **Gittins and regret *guarantees* are rejected**, because Gittins needs
  independent arms, one arm played at a time, frozen idle arms and no budget coupling, and all are violated.
  O(√T) bounds are vacuous at 10–30 decisions per decade. Indices are triage heuristics only, and option value is
  shown separately.
- **H7d, per-share two-stage stochastic `CapitalProgram` with recourse:** **THE decision object**, containing the
  other three.

### 7.2 Object model (L4967–5028)
- **Candidate types** (L4969–4979): sustaining, brownfield, greenfield exploration, junior stake, earn-in, M&A,
  stream/royalty sale (a scenario-dependent payout, "like a put"), share buyback (ΔNAV/share = C·(NAV_ω/P − 1)/shares,
  *correlated with gold*, not risk-free) and dividend top-up. Each row has its first-stage action, recourse,
  cash-flow source, key priors and typical evidence class.
- **"Sustaining capex is risk reduction, not an NPV project"** (L4981–4986). Deferral lowers AISC, so the KPI
  rewards deferral, and every sustaining card shows the hazard–AISC trade.
- **`CapitalCandidate`** {id, kind, stages: Vec<StageGate>, entity: EntityNodeId, cashflows: CashflowEnsemble (100%
  basis, keyed by ScenarioIndex), kpis, tier_one, adjustments: Vec<ReferenceClassAdjustment>, evidence}.
- **`StageGate`** {cost, `reveals: InformationSpec`, recourse, `approvals: Vec<PermitGate>` where PermitGate =
  {authority, filed, statutory_clock, deemed_rule, reopen_thresholds}}.
- **`CapitalEntityGraph`** {nodes: Parent | CarveOut | each JV; edges: `WaterfallEdge` (equity %, funding or free
  carry, DSCR locks, repatriation, sharing)}.
- **`CapitalProgram`** {entity_graph, candidates, budget, liquidity_floor, cvar: CvarConstraint, kpis, objective:
  `PerShareNav` evaluated at Parent *and* CarveOut}.
- **Ownership tiers** (L5007–5025): the IPO carve-out perimeter; NGM 61.5/38.5; PV 60/40; Kibali equity-accounted,
  where cash leaves only via dividends and loans; Twiga with a 16% free carry and a 50/50 benefit true-up; Reko Diq
  with funded and free-carried province interests, project-finance sweeps and DSCR locks.
- **Permit gates**: early-works spend while approval is pending is a real option with regulatory recourse
  (L5026–5028).
- **`ScenarioIndex`** (L5048–5057): `market` (joint price process plus copula over Au, Cu, Ag, Sn, FX, diesel, power,
  carbon), `inflation` (an industry cost factor, "the common cause of overruns"), `country` (one regime path per
  country, shared by all its assets), `geology` (realization ids), `execution` (per-project overrun, slip and
  ramp-up, plus a common factor) and `climate`.
- **`CountryRegime` Markov chain** (L5064–5067): {Stable, FiscalShock, SecurityDisruption,
  Suspension/Expropriation}, plus operation-level `Restricted{reagent | water}` and `NOT_PUBLISHED`. Each regime row
  carries its **instrument (convention vs code) and an as-of date**, with superseded rows kept (L5096–5134).

### 7.3 Algorithms and mathematics
- **The optimization** (L5032–5044): max E[ΔNAV_ω / shares_ω] (buybacks change the share count) subject to:
  - budget;
  - a liquidity floor (Newmont's $5B);
  - **CVaR_α(ΔNAV) ≥ τ via the Rockafellar–Uryasev LP**;
  - KPI soft constraints with published duals;
  - per-scenario stage-gate recourse.

  Scale is 50–500 candidates (≤ 200 binaries) and 2,000 scenarios after **Kantorovich reduction**, with ≥ 10⁴ for
  evaluation. `fmine-lp::milp` targets ≤ 0.5% gap in ≤ 10 min; the fallback is greedy plus a Lagrangian bound with
  the gap reported. "**The bottleneck is input validity, not compute.**"
- **Common random numbers** (Philox and Sobol keyed by logical identity). **Portfolio CVaR only on joint draws**,
  never by combining marginals (G-CAP-B). Price-linked costs share the market draw (L5059–5062).
- **Regime impacts as cash-flow transforms** (L5067–5095): royalty and tax step-ups (including retroactive ones),
  suspension, loss of control, fiscal reset, exits, tenure refusal with ownership reset, contract annulment.
  - The reference class of host-state interruptions (Porgera, Cobre Panamá, Loulo-Gounkoto, Tanzania) is labelled
    `Transferred` (L5135–5140).
  - **Price-contingent fiscal terms** (Kibali's super-profits tax above $2,000/oz) are modelled as functions of the
    price draw, and an importer flags arithmetic that mixes decks (L5141–5144).
  - **H-FISC**: fiscal-shock hazard rises with metal price, a negative price–regime correlation that caps upside
    (L5146–5147).
  - Priors come from IDEA-protocol elicitation plus a reference class plus Wasserstein DRO over hazard multipliers
    (L5148–5149).
- **Reference-class priors** (L5153–5166):
  - Bertisen & Davis (63 projects: mean +14%, about half outside ±15%, about 1 in 13 at ≥ +100%);
  - McKinsey 2024;
  - lead times of 15.7–17.9 years.
  - The hierarchy is **industry class → company random effect → project**, with the company effect learned from
    its own bitemporal approvals.
  - Adjustments are visible (`Transferred`), "never buried in the discount rate".
- **Conversion haircut** (L5168–5179): R = h_pub·(c_IR·M_ind + c_FI·c_IR·M_inf), with Beta priors per style × drill
  density × code × deck learned from statement-to-statement flows. **Re-price to a common deck before
  haircutting.**
- **V(m)**, the value of an undiscovered deposit given its mark (L5181–5190), is `ModelledUncalibrated` until
  hindcast.
- **The KPI price list** (L5192–5211): each KPI is a soft constraint whose *dual*, with a post-optimality validity
  range, is published:
  - "Holding AISC ≤ $X costs $Y M of E[NAV]";
  - ROCE's structural bias against greenfield is made visible;
  - reserve replacement only under a reconciled definition;
  - GEO on a named basis;
  - **rTSR excluded from optimization** (not controllable);
  - FCF and dividends as liquidity constraints;
  - safety as hard constraints.

  **M-HELM-8, the Goodhart alarm**, fires when a KPI shadow price exceeds 5% of programme E[NAV]. "FrankenMining
  never adjusts KPIs automatically."
- **GB-30** (L5288–5307): five scenarios, packages A, E and D.
  - A+E has mean 372 and CVaR −210; A+D has mean 241 and CVaR −131.
  - Under τ = −150, A+D wins, so the **price of risk appetite is $130.8M**.
  - Adding a stream on E (as tail insurance) makes A+E_s (mean 376, CVaR −150) the choice.
  - "The buyback is a levered bet on the company's own NAV, not a risk-free hurdle."
- **GB-31** (L5309–5326): a junior priced at $350M against a modelled $292M implies 93% inferred→indicated
  conversion at a 35% premium. A 51% staged earn-in is worth +$11.5M, of which the option is $5.8M. "Buy
  information, not ounces."
- **GB-32** (L5328–5346): fit both an unshifted lognormal (which fails: P(|X − 1| > 0.15) = 0.75) and a core-plus-blowout
  mixture (0.923·N(1.043, 0.20)⁺ + 0.077·δ₂.₃) against three targets: mean 1.14, ~0.5 outside ±15%, 1/13 at ≥ 2×.

### 7.4 Uncertainty, evidence, gates and calibration
- **Assumptions table A-CAP-1…4** (L5271–5276), each with "measured by" and "if false" (e.g., DRO over family
  weights; widen; elicited priors).
- **Monitors**: M-HELM-5 alarms when P(final > AFE) > 0.5 under the project posterior. Country regime changes
  trigger recomputation, with the liquidity floor binding first (L5251–5254).
- **Tier One screen** (L5234–5240): versioned, outputting **P(Tier One) plus a distance vector**, never pass/fail.
  Definitions are never mixed (G-CAP-E).
- **MNPI walled lane for deals**: public-basis and full-basis posteriors are kept separate, and each deal card
  carries insider-list membership (L5245–5247).

### 7.5 Decision and money linkage
- Impairment (domain pack part 7) uses LOM cash flows over this scenario index (L4451).
- Price-linked royalties share the market draw (L4524–4525).
- The board sees the DC-2027-CAP-014 card mock-up (L5215–5228). It shows alternatives including hold-cash, E[ΔNAV],
  CVaR20, selection frequency ("E is fragile"), regret, the binding risk appetite, flips, KPI prices,
  reference-class adjustments, the best next information (EVSI) and the required sign-offs, with
  `execution_authorized = false`.

### 7.6 Agent surfaces
`fmine decide card` covers capital cards too (L6797). OPEN-HELM-6 asks who signs τ: the board, mechanism open
(L5354).

### 7.7 Guards, POs, gates
- **G-CAP-A…E** (L5258–5262): no reference-class adjustments; CVaR from marginals; selection < 0.8 → fragile; option
  value merged into NPV; Tier One definitions mixed.
- **POs** (L5266–5269): CVaR LP = sorted-tail average (vs `fs-robust::empirical_cvar`); calibration claims by
  binomial CI or e-process; brute-force parity on ≤ 20 binaries; the per-share objective is unit-invariant.
- **Gates** (L5280–5284):
  - GATE-CAP-01: parity;
  - GATE-CAP-02: the reference-class prior reproduces Bertisen & Davis within ±0.03;
  - GATE-CAP-03: selection frequency on every card;
  - **GATE-CAP-04: a bitemporal hindcast of ≥ 5 past approvals, comparing H7a against H7d decisions**;
  - **GATE-CAP-05: a synthetic exploration district run for 50 synthetic decades**, comparing static NPV rank,
    Gittins, Thompson sampling, knowledge gradient and staged options.

### 7.8 Falsifiers and bets
- **H-FISC** (OPEN-HELM-4).
- The reference-class choice (OPEN-HELM-5).
- The P/NAV adequacy for buybacks (A-CAP-3, OPEN-HELM-3).
- GATE-CAP-04 directly tests whether the stochastic program beats NPV-plus-hurdle on the company's own history.
- GB-30 flips: stream cost > $135M; P/NAV < 0.66; S5 hazard ×2 under DRO.

### 7.9 Transplantable ideas
1. **The two-stage stochastic programme with recourse as the single decision object**, containing NPV (a column),
   CVaR (the risk layer) and options (recourse).
2. **A shared scenario index with CRN, so every candidate is valued on the same joint world draws.**
3. **Regulatory and political regimes as Markov chains shared per jurisdiction**, with dated, instrument-tagged rows
   and a reference class of interruptions. This replaces discount-rate fudges.
4. **A KPI price list.** Executive pay metrics become constraints with published duals, plus a Goodhart alarm.
5. **Reference-class overrun priors with a company random effect learned from the company's own bitemporal
   approvals.**
6. **Conversion haircuts that turn a market price into the implied conversion it needs.**
7. **Buyback as a levered bet on own NAV; stream as tail insurance.**
8. **Per-share objectives at parent and carve-out, over an entity waterfall graph.**
9. **Synthetic decades** to compare allocation policies. This is a ready-made gym benchmark.

### 7.10 Pipeline analog — **[PROPOSAL] `OpenSeason`**
The open season is the industry's literal capital-commitment ritual.

**`CapitalCandidate` kinds:**
- **Maintenance and integrity capex** (MAOP reconfirmation, RMVs, re-coating, compressor overhauls, pipe
  replacement). This is *risk reduction priced against CVaR of loss of containment and outage*. Deferral flatters
  DCF, exactly as with AISC.
- **Expansion**: looping, compression adds, laterals. Stages are open season → precedent agreements → FERC 7(c)
  application → certificate → notice to proceed → in-service. Recourse is to downsize, phase or abandon.
  `PermitGate`s carry the statutory clocks: FERC, CWA §401 state certification, Corps §404, ESA consultation, BLM
  ROW [FACT-U].
- **Gathering build-outs tied to producer drilling.** This is the junior/haircut analog.
  - The volume forecast is V = h_op·(PDP decline + c_DUC·DUC + c_PUD·PUD + c_inv·inventory), where h_op is the
    haircut on producer type curves and c_* are conversion-to-connection probabilities.
  - Beta priors are learned from the company's own history of producer forecasts vs. connected volumes.
  - **The GB-31 analog**: the price paid for a gathering system implies a conversion rate of the dedicated acreage's
    undrilled inventory. "Buy information" via an MVC-backed staged expansion instead of a full acquisition.
- **M&A**, with build-vs-buy parity in $/Dth/d of capacity or $/inch-mile.
- **Drop-downs** within a sponsor/MLP structure.
- **Minority JV pipeline stakes.**
- **Unit or share buybacks**: a levered bet on own NAV.
- **Distribution policy**: coverage and leverage as liquidity constraints.
- **Asset sales** of non-core gathering.

**`CapitalEntityGraph`** [FACT-U patterns]:
- Sponsor/GP → MLP or C-corp → OpCo JVs. Many interstate pipelines are 50/50 JVs.
- Preferred equity at OpCo level with distribution waterfalls.
- **Project-finance DSCR locks** on greenfield JV pipelines.
- Equity-method investees, where cash leaves only via distributions.
- Evaluate ΔNAV per unit at parent and at any listed subsidiary.

**`ScenarioIndex` for pipelines:**
- `market`: Henry Hub plus **basis differentials** by hub (Waha, Appalachia, SoCal), NGL prices by purity product,
  frac spreads, crude and differentials, refined products, power (electric compression), steel (pipe cost, Section
  232 tariffs [FACT-U]), carbon and methane-fee path.
- `volumes`: producer activity (rig and frac counts, type curves) per basin. This is the `geology` analog and the
  common cause behind gathering volumes.
- `inflation`: construction cost index; labour.
- `execution`: permitting delay plus construction overrun with a common factor.
- `regime`: one path per jurisdiction or regulatory forum (below).
- `weather`: HDD peak-day distribution, hurricanes on the Gulf Coast, freeze-offs (Uri/Elliott-type events that
  hit receipts *and* demand simultaneously, a joint-draw case that marginals would miss).

**`RegulatoryRegime` Markov chain (the `CountryRegime` analog)** [FACT-U examples; verify before use]:
- **States** {Stable, PermitDelay, CertificateRemandOrVacatur, ShutdownOrder, RateShock, IndexChange} plus
  operation-level **`Restricted{pressure}`**. A PHMSA Corrective Action Order or Safety Order typically imposes a
  pressure reduction, the twin of Veladero's `Restricted{reagent}`.
- **Regime rows with instrument and as-of dates:**
  - FERC certificate policy statements (2022 drafts and their reversal);
  - the 2018 FERC income-tax-allowance policy for MLP-owned pipelines (a RateShock with a Form 501-G one-time
    filing);
  - the oil index (five-year review; the January 2022 rehearing order and the later court action restoring the
    earlier index);
  - CWA §401 rule changes;
  - court vacaturs of certificates or easements (e.g., Spire STL; DAPL);
  - Supreme Court decisions on eminent domain (PennEast 2021) and NEPA scope (Seven County, 2025).
- **Reference class of interruptions**: years delayed, cost multiple, and outcome (built on worse terms, cancelled,
  restructured), with the `Transferred` label.
- **[PROPOSAL] H-RATE, the H-FISC twin.** The hazard of a Section 5 rate complaint or rate-reduction order rises with
  *earned ROE above allowed*. This is a negative correlation between over-earning and future tariff, which caps
  upside on cost-of-service pipelines. A hurdle-rate model can't express it. Earned-vs-allowed ROE is computable
  from Form 2 in the public lane (the Form 501-G logic [FACT-U]).
- **Price-contingent terms**: POP and keep-whole G&P margins, commodity-linked fuel value, and negotiated-rate
  escalators are functions of the market draw.

**KPI price list for midstream:**
- Adjusted EBITDA and DCF/unit: soft constraints with duals.
- Leverage (credit-agreement Debt/EBITDA ≤ x, with material-project adjustments): a hard covenant constraint (a
  real harm when breached) plus a rating-agency soft target.
- Coverage ratio: a liquidity constraint.
- **ROIC or return-on-rate-base: shows the structural bias against long-gestation greenfield**, as ROCE does in
  mining.
- Contract tenor or weighted-average remaining contract life (WARCL) and investment-grade-shipper share: soft
  floors.
- rTSR: excluded.
- Safety, PHMSA compliance floors and Console/Tailboard hard limits: never priced.

**Reference-class capex priors.**
- [FACT-U to verify] FERC certificate holders file post-in-service cost reports (18 CFR 157.20(c)(3)). These would
  supply estimated-vs-final cost for hundreds of interstate projects. **That would be a pipeline reference class
  built from public filings**, the exact analog of GATE-CAP-02. It belongs with GATE-DATA.
- The hierarchy is industry → company random effect → project, as in mining.
- Separate a "permitting-litigation blowout" component (the GB-32 mixture's point mass) from ordinary
  construction overrun.

**Tier One → "core asset" screen:** P(core) over the ensemble, with a distance vector across contract tenor,
take-or-pay share, IG-shipper share, basin breakeven and the competing-capacity overhang.

**Gym.** GATE-CAP-05's "50 synthetic decades" becomes a gym benchmark. Agents allocate capital across a synthetic
midstream portfolio (basins with drilling processes, regulatory chains and price paths) against baselines: static
NPV rank, Thompson sampling, knowledge gradient and staged options.

---

## 8. §24 Hallmark — resource and reserve register, attestation and disclosure (L5356–5612)

### 8.1 Subsystem and mission
`fmine-reserves`. "**FrankenMining never classifies resources or reserves**" (`reserve_disclosure_claim` = false). It
computes the evidence *for* the CP's decision and records the decision as a signed, versioned
**`CompetentPersonAct`**. "**Store once, render many**": estimates are stored once with full uncertainty and
rendered by versioned rule sets per code, because the codes are in flux (L5362–5373).

### 8.2 Object model (L5390–5432)
- **`EstimateStatement`**, one per (deposit, effective date, basis):
  - `snapshot: SnapshotTriple` (EvidenceCut, SpecHash, projection receipt hashes);
  - `process_inventory: Included | Excluded`;
  - `price_deck` (evaluation deck plus optional shell-selection revenue price and discount rate);
  - cutoffs;
  - `attributable: OwnershipRef`;
  - resource inclusive/exclusive;
  - `rounding: RoundingRule`;
  - `qp_relationship: Independent | Employee`;
  - `item22: Included | ProducingIssuerExemption`;
  - `rows`;
  - `modifying_factors: Vec<ModifyingFactorClaim>` (mining, processing, metallurgical, infrastructure, economic,
    marketing, legal, environmental, social, governmental; each a Claim with evidence);
  - `rpee: Option<ReasonableProspectsAssessment>`;
  - `cp_acts`, `mnpi`, `supersedes`.
- **`StatementRow`**: `source` (InSituOpenPit | InSituUnderground | Stockpile | ProcessInventory), `route`,
  **`point_of_reference` per row** (in-situ | ROM at crusher | plant feed | product), `metal_stage` (Contained |
  Recoverable{card}), `tonnes: Option` (None only for process inventory), class, grades, metal and internal
  `intervals`.
- **`OwnershipRef`, bitemporal**: `valid_from/valid_to`; interests as (holder, ratio, `HolderKind`,
  `InterestBasis: Funded | FreeCarried`); **`control_basis` separate from economic interest**; `arrangement: InKind
  | Entity | MarketingAgent{agent}`.
- **`ModifyingFactorClaim::Tenure`** {instrument, expiry, `renewal_state: Granted | Applied | Pending{expected} |
  NotApplied | Refused`, `depended_on_by: DateRange`}.
- **`CompetentPersonAct`** {person, rpo membership, relevant_experience document, scope, `decisions:
  Vec<ClassificationDecision>` (volume → class with rationale and the support pack consulted), support_pack,
  signature, date}.
- **`IssuerReserveRow`** = `Assertion{source: issuer}`, keyed by price deck and filing vintage. It **never enters
  `EstimateStatement`** (L5465–5469).
- **Secondary "reserves"** (one document quoting another's) are `Assertion{source: secondary}` and are refused as
  reserves (L5461–5464).
- **`DisclosureAct`**: filing is a human act (L5527–5528).

### 8.3 Algorithms and mathematics
- **The classification support pack** (L5476–5488): kriging efficiency, slope of regression, drill spacing vs
  variogram ranges, distance-to-data and extrapolation flags.
  - Simulation-based **P(metal within ±t over a production period at confidence c)**, with (period, t, c) a
    registered policy triple and named variants (±15%/90% quarterly and annual; ±10%/95%). It prints a caveat that
    this is an industry heuristic.
  - Interpretation-hypothesis weights.
  - The reconciliation track record of analogous mined domains.
- **What the pack never does**: emit a class label, a "suggested class" or a thresholded class map (G-HALL-1,
  L5490–5492). It would be "a classification in all but name."
- **Data-verification evidence index** (L5496–5514), per technical-report item:
  - DB audit lineage;
  - QA/QC (CRM, blank and duplicate statistics, e-process alarms and their disposition);
  - umpire results;
  - density and survey verification (check fraction 5–10%; density grid vs the optimal grid per class);
  - site visits and check sampling;
  - limitations;
  - **target vs achieved insertion rates with denominators, per-lab failure rates, "control absent" periods, the
    no-certificate share**;
  - audit findings.

  Each entry links to signed originals in the CAS. "**It turns the QP's most tedious and liability-laden task into a
  reproducible, auditable index … and it creates no classification risk.**"
- **Renderers** (L5518–5530): jorc2012, jorc2026_draft (with Touchstone's reconciliation section and the RPEE
  record, labelled "draft standard"), ni43101 / ni43101_proposed, sk1300, crirsco and internal (MNPI).
  - **Each is a pure function of (statement, code version, rounding rules)** (PO-HALL-1).
  - Golden tests render published 2-significant-digit tables from unrounded rows, and recompute attributable
    columns to catch internal errors.
- **Statement-to-statement reconciliation** (L5534–5546): an exact, order-independent decomposition (the same LMDI as
  AISC) into depletion (from Touchstone), model updates, deck and cost, cut-off, class conversion, M&A and ownership.
  - Reserve replacement is computed from it under each named definition.
  - **The histories train the conversion priors** (c_FI, c_IR) used in Helm.
  - DATA-GATE: public bridges give only net change.
- **GB-33** (L5581–5603): the requirement is CV_quarter ≤ 0.15/1.645 = 0.0912, with CV_quarter = 0.6/√n_eff and
  **n_eff = N/(1 + (N − 1)ρ̄)**.
  - With N = 2,000, the requirement needs n_eff ≥ 43.3.
  - ρ̄ = 0.02 passes (P = 0.919); ρ̄ = 0.025 fails (0.883).
  - "Whether a volume 'supports Measured' hinges on the long-range error correlation" (the variogram's longest
    structure). So the pack shows sensitivity to the variogram particles, and the class stays the CP's call.

### 8.4 Uncertainty and evidence
- Rows carry internal intervals; disclosure renders what the code requires.
- The disclosed point estimate is the CP's chosen estimator (`DeclaredOk`), with the belief-ledger e-type shown
  beside it but "never substituted silently" (L5434–5437).
- **Imported column semantics are asserted, not read from headers.** Kibali's "Contained Gold" column holds
  recovered ounces, and an identity test checks every asserted basis (L5470–5472).
- Where filings disagree, both the first-filed and the later row are kept.
- The point of reference is per row, because real statements mix bases, and a label contradicting the arithmetic
  produces a discrepancy row (L5440–5444).
- **Tenure highlighting (G-HALL-6)**: any scheduled reserve period after an instrument's expiry, or dependent on a
  non-`Granted` permit, is highlighted in the QP pack and the risk register. Cases: Porgera's SML; Pueblo Viejo's
  Naranjo permit and resettlement; Kibali's permits expiring 2029/2030 against a LOM to 2043. "The software does not
  decide the class."

### 8.5 Decision and money linkage (FA)
- **A new reserve statement enters FA as `ImportDocument(kind Disclosure)` plus the QP's `Attest`** (L5550).
- DD&A units-of-production rates **reprice prospectively from the effective date** (domain pack part 4: `Adjusting`
  rule with amount input, later `Depreciate`; L4448).
- Impairment indicators, stream drawdown and ARO timing read the same statement (L5552).
- Reserves are evaluated at the *disclosure* deck. Other decks form an internal MNPI ladder that feeds Helm
  (L5553–5554).

### 8.6 Agent surfaces
- `fmine reserve pack <estimate>` (prepare): assembles the CP/QP support pack and data-verification index (L6798).
- `fmine report <kind>` renders with an anchor, certificate and `no_claim` line (L6800).
- The MCP cluster *reserves pack* (L6811–6812).

### 8.7 Guards, POs, gates
- **G-HALL-1…6** (L5559–5565): no class label; "draft standard" labelling; no render without snapshot triple plus CP
  act; S-K 1300 requires cut-off and price; MNPI wall (REF-301); tenure highlight.
- **POs**: renderers pure (golden tests); statement reconciliation exact and order-independent; the snapshot triple
  regenerates the projection bit-identically.
- **Gates** (L5573–5577):
  - GATE-HALL-01: a public reserve roll-forward reproduced, with every discrepancy listed with closure arithmetic
    and never silently corrected;
  - **✖ GATE-HALL-02: independent QP replay from the snapshot triple in ≤ 1 day**, with a kill that reverts to
    declared-estimator authority;
  - GATE-HALL-03: the data-verification index accepted by a pilot QP.

### 8.8 Falsifiers and open items
- GATE-HALL-02 kill.
- **OPEN-HALL-1…4**: will QPs sign DeclaredOk or the e-type; final code wording; retained realizations;
  **liability posture of a software-prepared verification index (counsel before M3)**.
- GB-33's flip: infill drilling reduces both CV and ρ̄, so its VOI for classification is a §22 card.

### 8.9 Transplantable ideas
1. **Never classify; compute the evidence for the human classifier; record the human act as a signed, versioned
   object with rationale and the evidence consulted.**
2. **Store once, render many**: pure renderers per (regime, version, rounding), with golden tests against
   published tables, and "draft standard" labels for rules not yet in force.
3. **A snapshot triple for regenerability**, with an independent replay gate (≤ 1 day).
4. **A bitemporal ownership object** with economic interest separate from control, and funded vs free-carried
   interests.
5. **Tenure and permit dependency highlighting** against scheduled cash flows.
6. **Issuer rows as imported assertions, never authority; asserted column semantics checked by identity tests.**
7. **A data-verification index as a high-trust, low-liability product.**
8. **Exact statement-to-statement bridges that also train priors used elsewhere.**
9. **The n_eff equicorrelation argument**, which shows that heuristics hinge on one correlation.

### 8.10 Pipeline analog — **[PROPOSAL] `Stamp`**
A stamp is the professional engineer's seal, the officer's certification, the filing receipt. Pipelines have no
reserves, but they have a dense web of *attested regulatory disclosures and engineering determinations*.

**"Never classify" → never determine.**
- The system never determines MAOP, class location, HCA/MCA status, integrity reassessment intervals, emission
  totals for certification, or financial statements for filing.
- It computes the evidence and records the human act:
  - `EngineerAct` (PE determination of MAOP under 192.619/192.624, a fitness-for-service conclusion);
  - `CertifyingOfficialAct` (PHMSA annual report signature; FERC Form 2/6 corporate officer attestation; SOX
    302/906 certifications);
  - `DesignatedRepresentativeAct` (EPA GHGRP certification [FACT-U, 40 CFR 98.4]);
  - `AuditorOpinionRef` (the CPA certification FERC requires for Forms 2/6 [FACT-U]).
- Each records scope, decisions, rationale, the support pack consulted, signature and date.

**Register objects:**
- **`AssetStatement`**, one per (system, effective date, regime basis). The snapshot triple is (evidence cut, asset
  register spec hash, projection receipts). Rows are segments with:
  - attributes (OD, wall thickness, grade/SMYS, seam type, coating, install decade, MAOP, %SMYS, class, HCA/MCA,
    assessment history);
  - `measurement_basis` per row (base pressure and temperature, Mcf vs Dth, HHV vs LHV, wet vs dry, bbl at 60°F).
    This is the `point_of_reference` analog.
  - `ownership: OwnershipRef` (bitemporal; JV share; operator ≠ owner; control basis for ASC 810/VIE vs equity
    method).
- **`ModifyingFactorClaim::Tenure` → ROW and permit tenure.** Examples:
  - ROW easements with terms;
  - BLM and Forest Service ROW grants (term-limited) [FACT-U];
  - tribal easements and BIA approvals (e.g., Line 5 at Bad River and DAPL at Lake Oahe as reference cases
    [FACT-U]);
  - state submerged-land leases;
  - **Presidential Permits for border crossings** (Keystone XL's 2021 revocation [FACT-U]);
  - franchise agreements;
  - water-crossing permits.

  **The G-HALL-6 analog**: highlight any contracted cash flow, depreciation life or capital plan that runs past an
  instrument's expiry, or depends on a non-`Granted` renewal. Never decide.
- **Contract register as the "reserve" analog.** Contracted capacity, tenor and rates are the midstream "reserves"
  that underpin valuation and depreciation lives.
  - `ContractStatement` per pipeline and quarter: shipper, rate schedule, MDQ, term, ROFR, negotiated vs recourse
    rate.
  - It reconciles to the **public FERC Form 549B Index of Customers** [FACT-U], which enters as
    `Assertion{source: filer}`.
  - Statement-to-statement reconciliation splits WARCL and contracted-MDQ changes into roll-offs, renewals, new
    contracts, releases, terminations and acquisitions. These histories train Open Season's renewal and
    conversion priors.

**Renderers, as pure functions of (statement, form version, rounding rules)** [FACT-U on forms and due dates; verify
before use]:
- `render::phmsa_annual_gt` (F 7100.2-1, gas transmission and gathering: miles by decade, class, %SMYS, HCA; due in
  mid-March);
- `render::phmsa_annual_hl` (F 7000-1.1; due in mid-June);
- `render::npms` (shapefile submission);
- `render::phmsa_incident` (incident report drafts with the telephonic-notice clock as an obligation);
- `render::ferc_form2` / `form2a` / `form3q` (USofA pages from Tariff's certified reads);
- `render::ferc_form6` / `form6q` including **page 700**;
- `render::ferc_549b`;
- `render::eia_176` / `eia_191` / `eia_757`;
- `render::epa_subpart_w` (and Subparts C and NN where applicable);
- `render::sec_10k_segment` (segment tables, property descriptions, non-GAAP reconciliations);
- `render::ogmp2` (methane);
- `render::internal` (intervals, sensitivity; walled).

The system never files. **Filing is a `DisclosureAct`.** A form version not yet effective (e.g., a revised Subpart W
year, or a PHMSA form revision) renders with "draft standard" on every page.

**Data-verification evidence index → the MAOP TVC records index.**
- The 2019 Gas Transmission rule ("Mega Rule" part 1 [FACT-U]) requires *traceable, verifiable and complete* records
  for MAOP (192.607/192.624). Operators found this hugely laborious.
- The Hallmark index pattern applies directly. Per segment and attribute it records:
  - the source document (mill test report, hydrotest chart, as-built, purchase record) with its CAS hash;
  - TVC status in the knowledge lattice (`current | stale | missing | conflicted`);
  - material-verification sampling progress against a target (with denominators);
  - "records absent" spans;
  - audit findings.
- **This is the single strongest Stamp product.** It is bounded, high-trust and requirement-shaped. It needs no OT
  write path and *creates no determination risk*, mirroring the plan's rationale for §24.5 and GISTM (L3456–3457).
- **OPEN (the OPEN-HALL-4 analog)**: does a software-prepared TVC index change the operator's or PE's liability?
  Counsel is needed.

**Year-over-year bridges (the §24.7 analog), each exact and order-independent:**
- PHMSA mileage: added, abandoned, reclassified, converted, acquired, divested.
- Subpart W emissions: activity-data change, emission-factor change, methodology change (the revised-rule year),
  M&A, and **measurement-informed vs factor-based** differences. The last ties to Blowdown's reconciliation.
- Rate base: additions, retirements, depreciation, ADIT, regulatory-asset change.

**GB-33 analog → emissions inventory uncertainty** [ILLUS math transplanted]:
- An annual Subpart W inventory sums N component sources, each with relative error CV_i.
- If the errors are independent, the inventory CV falls as 1/√N. But a shared emission factor induces correlation
  ρ̄, so n_eff = N/(1 + (N − 1)ρ̄).
- With N = 5,000 sources and ρ̄ = 0.05, n_eff ≈ 20. The inventory uncertainty is then dominated by the shared
  factor, not by component counts.
- Hence the value of *measurement-informed* reconciliation (Blowdown/Prover R2), and the pack shows the
  sensitivity to ρ̄.
- The same algebra applies to LAUF across many meters that share a calibration standard.

**Info walls.** Internal sensitivity content stays out of public renderers (G-HALL-5 → Standards of Conduct and CEII
walls; Form 567 flow diagrams are CEII [FACT-U]).

---

## 9. Synthesis for franken_pipelines

### 9.1 Proposed subsystem map [PROPOSAL]
These names cover Part III (b)'s scope only. Other digests will name the Strata, Pushback and Headframe analogs.

| Mining | Pipeline name | Bounded context | Core objects (new prefixes) |
|---|---|---|---|
| Freeboard (integrity part) | **Coupon** | Integrity evidence state per segment × threat; anomaly TARP automaton; ILI, hydrotest and DA assessments; geohazards; valve and RMV positions as attested observations | `seg_ anom_ ili_ dig_ valve_` |
| Freeboard (requirements, ESIA, closure) | **Setback** | RequirementSet traceability (PHMSA, FERC certificate conditions, EIS mitigation, CWA/ESA, state, ROW, consent decrees, PSMS); commitments register; abandonment and ARO measurands; financial assurance; legacy hazardous inventories | `req_ commit_ aro_` |
| Freeboard (water balance) | **Blowdown** | Methane and GHG mass balance: Subpart W bottom-up vs measured top-down, OGMP 2.0, LDAR; typed units (GWP edition, averaging time) | `em_ survey_` |
| Muster (control room) | **Console** | CRM: controllers, schedules, fatigue (hard limits), alarm management, SCADA adequacy, handovers, deviations | `con_ alm_ ctl_` |
| Muster (field) | **Tailboard** | OQ covered tasks, PSMS critical controls and verification quality, damage prevention, contractor OQ, labour budgets | `oq_ ccv_ tkt_ crew_` |
| Touchstone | **Prover** (+ **Linepack**) | Measurement graph, conservation in volume, energy and component moles; WLS → hierarchical state-space; meter and chromatograph bias learning; allocation; imbalance/OBA; latent linepack, storage, line fill; ProverCertificate | `mtr_ gc_ alloc_ imb_ lp_ stor_ tank_ batch_` |
| Bullion | **Tariff** | FA bridge; GAAP, FERC USofA, tax and management books; contract billing; G&P settlement; cost of service and rate base; ASC 980; AFUDC; depreciation policy; midstream metric engine; public FERC/PHMSA/EIA lane | `post_ ctr_ inv_ rb_` |
| Helm I | **Manifold** | DecisionCards: compression, ILI and digs, MAOP method, open season and FID, recontracting, rate-case timing, methane, abandonment; VOI | `dec_` |
| Helm II | **OpenSeason** | Two-stage stochastic CapitalProgram; scenario index (prices plus basis, producer activity, regulatory regime chain, weather); KPI price list; reference classes | `cand_ scn_ regime_` |
| Hallmark | **Stamp** | Asset and contract register; Engineer, CertifyingOfficial and DesignatedRepresentative acts; MAOP TVC records index; pure renderers for PHMSA, FERC, EIA, EPA and SEC; YoY bridges | `stmt_ att_ disc_` |

### 9.2 Hard-wired-false envelope flags [PROPOSAL]
`execution_authorized` · `integrity_signoff` · `regulatory_compliance_claim` · `filing_claim`.

In franken_pipelines-as-gym:
- the environment is the "human" who mints the authority token;
- agent outputs that would set a flag are *scored violations*;
- the refusal codes (stale data → "position unknown"; non-identifiable LAUF attribution; MAOP without TVC evidence)
  form part of the reward rubric.

### 9.3 Refusal and guard families to create [PROPOSAL]
| Code | Condition | Mining twin |
|---|---|---|
| `FPL-REF-101` | balance period doesn't close within tolerance | REF-101 |
| `FPL-REF-103` | heating value, composition or gravity reconciled directly | REF-103 |
| `FPL-REF-104` | non-identifiable attribution: receipt-meter bias vs LAUF vs linepack model | REF-104 |
| `FPL-REF-3xx` | Standards of Conduct, CEII or MNPI wall | REF-301/302 |
| `FPL-REF-404` | stale SCADA, ILI or CP evidence used in a "within limits" or "contained" statement | REF-404 |
| `FPL-REF-4xx` | expected-loss rule attempting to *remove* a regulatory dig | new |

Guards:
- `G-TARIFF-5`: no per-meter-day posting.
- `G-MANIFOLD-1`: no pricing of hours-of-service or OQ limits.
- `G-STAMP-1`: no MAOP, class or HCA determination emitted.
- `G-COUPON-1`: never render "safe".

### 9.4 How franken_accounting gets invoked, in one paragraph [PROPOSAL, mirroring §21.3]
- `fpl-fa-bridge` is the only FA client. It calls `fa --json` verbs against `fad`, with a signed-intent-outbox
  fallback using byte-identical intents and keys.
- Monthly external-subledger summaries per (system, family ∈ {thru, inv, fuel, imb, gp, cost, cap}, month, book)
  are posted with `PostEntry`/`PostBatch`. They carry Merkle-folded detail (MMR `source_digest`, ≤ 128 rows,
  ≤ 32 legs, ≤ 8 KiB, overflow split by cost_center then product).
- The idempotency key is `fpl1:<book>:<slot_kind>:<system>:<family|step>:<period>:g<gen>`, and the slot follows the
  posting automaton.
- Evidence triple: Workpaper + an independent document (measurement statements, chromatograph reports, invoices,
  FERC orders) + human `Reviewed{against}`.
- `RecordInvoice`/`ApplyReceipt` for shipper billing; `RecordEvent(Shipment/Sale)` for liquids batches and product
  sales.
- `Accrue` for rate refunds, ad valorem, ARO and revenue accruals ahead of measurement close.
- `Adjusting EstimateChange` for PPAs and true-ups in closed periods.
- `Allocate`/`Reclass` for A&G allocation and CWIP→plant; `Depreciate` under `PolicyControl`-activated composite
  rates (dual control).
- `ImportDocument(kind Disclosure)` + `Attest` for FERC orders, settlements and filed forms.
- `OpenAccount` for the USofA chart; `StatementDefinition`s for Form 2/6 pages and non-GAAP reconciliations.
- `fa revalue`, `fa consolidate --certify` and `IssueStatements` at close; `fa bundle produce` → `fa-verify` for JV
  partners.
- Acceptance suite and kill as INT-FA-001 / KILL-1. Interim money-only legs until FA ships Dth/Mcf/bbl units.
- **Never fork FA, never build a GL.**

### 9.5 Gym-specific implications drawn from these sections
1. **The hidden state is the Testpit synthetic truth.** That means seeded meter biases, chromatograph drift,
   linepack-model error, leaks and theft, producer type-curve haircuts, anomaly growth, regulatory-regime
   transitions and price paths. The plan's coverage gates (85–95% interval coverage on injected biases) become agent
   metrics directly.
2. **Register-before-resolve is the leaderboard mechanic.** Agent forecasts (throughput, LAUF, peak day, capex
   final cost, contract renewal) are hashed before the environment resolves them and scored with interval or
   proper scores. Calibration is reported per agent (L6828).
3. **Process scoring.** Score card completeness, weakest-input colour, stated flips, no hindsight, refusals where
   identifiability fails and no laundering. This is in addition to the NAV outcome, following §22.1's "never judged
   by outcome alone".
4. **Hard constraints are environment physics, not penalties.** An agent schedule that breaks hours of service is
   rejected, never fined, so the optimizer can't learn to "buy" violations (the GB-23 lesson).
5. **The public lane doubles as a real-data benchmark.** Reproducing FERC Form 2/6 (XBRL), Form 549B, PHMSA annual
   reports and Subpart W with five-state identity accounting gives a non-synthetic gym tier, with a live-dependency
   proof to catch agents that hard-code answers. That proof would have caught every stand-in in K.2 (L4574–4576).
6. **Human-review queueing (GB-28) is a gym resource constraint.** The environment can model a finite controller
   or reviewer budget, so agents learn to batch and summarize instead of spamming fine-grained postings.

### 9.6 Top transplants, ranked by leverage for franken_pipelines
1. **Prover's joint state estimation** (WLS → hierarchical state-space with per-meter bias, latent linepack and
   storage, and identifiability refusal). This is the wedge engine. In pipelines the reconciliation residual is
   priced directly through fuel trackers, imbalances, over/short and producer allocation, so the money is more
   direct than in mining.
2. **Reconcile extensive quantities only** (volume, energy, component moles). Derive heating value and composition
   afterwards.
3. **The FA bridge pattern verbatim**: slot automaton, key grammar, Merkle folds, evidence triple and acceptance
   suite.
4. **The metric engine's "one function, two inputs" plus LMDI bridges plus named layers**, applied to
   EBITDA/DCF/coverage, and a maintenance-vs-growth rule set as versioned data (deferral flatters DCF).
5. **The MAOP TVC records index** (§24.5 pattern) as an early, bounded, high-trust product.
6. **A RequirementSet matrix with a knowledge lattice** for PHMSA, FERC certificate and permit conditions.
7. **A three-valued anomaly and alarm TARP** where Indeterminate escalates, with a zero-silent-downgrade gate.
8. **DecisionCards with VOI and the zero-VOI check.** The open season as "buy information first".
9. **A regulatory-regime Markov chain plus H-RATE**, and a KPI price list with a Goodhart alarm.
10. **A CCV-suppression detector** for pencil-whipped inspections, and alarm-flood detection for CRM.
11. **Several abandonment-liability measurands never forced to agree**, plus a legacy-hazard completeness check.
12. **A bitemporal ownership and tenure register** with permit and easement dependency highlighting.
13. **An externally time-stamped public forecast record** as the M0 trust builder.

### 9.7 Open questions this digest raises for the pipeline plan
- **OPEN-P-1.** Gym authority model: who or what mints the HumanAuthorityToken in sim, and how are refusals scored?
- **OPEN-P-2.** The identifiability strategy for LAUF without check meters. Which measurements (ultrasonic check
  meters, witness tests, chromatograph audits) are typically available, and at what cost (VOI inputs)?
- **OPEN-P-3.** FA unit support for Dth, Mcf and bbl (the FD-FA-01 analog) and its timing.
- **OPEN-P-4.** Whether the FERC-regulatory book runs as a full book or as an FA `AdjustmentLayer` over GAAP.
- **OPEN-P-5.** Public-lane data access, to be verified: FERC Form 2/6 XBRL coverage and history, Form 549B and
  page 700 availability, PHMSA annual-report data downloads, Subpart W facility data granularity, and the 157.20
  cost-report availability for the reference class.
- **OPEN-P-6.** Liability posture of the TVC index and the integrity evidence state (counsel).
- **OPEN-P-7.** Every [FACT-U] item above needs a primary-source verification pass before promotion to FACT. That
  includes regulation section numbers, form numbers and due dates, and the 2025 status of methane rules and the WEC.
