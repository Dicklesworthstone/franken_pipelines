## Fork F1 proposals (BD-185, BD-186, BD-187)

### P-F1-01 · split-epic · BD-185 (fpl-bd-185-ib1t)
- **Proposal.** Decompose BD-185 at M2's planning round into the children below. All are WP-21 and M2. Every test child
  depends on BD-042 (§57.7 rule 9). [DESIGN, proposed at enrichment]
  1. *task:* RegCo gas corridor on R0 FlowOnly. Fuel = f̂(throughput) fitted to p.508/p.520, capacity from p.518, members
     seeded from perturbed SYS-GAS-1, refusals 607 and 230, and the fitted-lane controller roster (DC-O1 fitted, DC-C1–C4,
     DC-R1, DC-R2, DC-L1, DC-L2). Depends on BD-171 and BD-177. Acceptance: a 10-year episode runs on contract v0 with
     0 pressure-dependent columns. Gate: none (world substrate).
  2. *task:* Keystone-like liquids variant. Pumping power = ĝ(barrel-miles), BD-161 apportionment, the duty to carry,
     DC-O4, and the `SCN-LIQ-HISTORY` over-nomination game with history accrual from frozen inputs. Depends on child 1
     and BD-161. Acceptance: a 10-year episode; inflated nominations do not raise raw-submission history. Gate: none.
  3. *task:* the commercial action set. Recontracting with ROFR ((d)(2)(ii)) and contractual continuation ((d)(2)(i)),
     each with its own evidence; release and recall; discounts in the band; §16.3.5's renewal-economics alternatives;
     the hooks to BD-189's §4/§5 and settlement automata. Depends on child 1 and BD-139. Acceptance: every alternative
     reports timing and incremental money; 720–730 fire as in the M1 algebra.
  4. *test [KA]:* KA-CAP-05 credit-event automaton in RegCo recontracting (C-05). Depends on child 3. Acceptance: the
     §52.3 KA-CAP-05 pass rule. Gate: KA-CAP-05.
  5. *test [KA]:* KA-CAP-07 value components (C-12) on `planning/review/R5-sims/P3b/c12_value_components.py`. Depends on
     child 3. Acceptance: the §52.3 KA-CAP-07 pass rule (exact; 288 on backlog). Gate: KA-CAP-07.
  6. *task + test [meta]:* personas. Regulator lax/mid/strict calling `RegScreen` by symbol identity (INV-RB-06), the
     above-screen-threshold episode in INV-RB-02 wording (§37.4 M2), shipper and counterparty personas with credit
     hazards conditional on `MarketDraw`, and the §32.4 approver mix (INV-GYM-06). Depends on child 1. Acceptance:
     symbol-identity check; personas observable only through outcomes.
  7. *task:* D-24 state in RegCo. Exact as-known-at balances and dated obligations before the first decision. Depends
     on child 3 and BD-142. Acceptance: the D-24 fixtures project exactly; no obligation relabelled. (See P-F1-02 for
     the §22/§23 items.)
  8. *test [fault]:* physics-dependence refusals. Every pressure, linepack or branched request refuses 607 or 230, and
     a lane change refuses 605. Depends on children 1–3. Acceptance: 100% refusal on the planted set.
  9. *test [e2e]:* the RegCo world v1 10-year run on both systems for the honest operator and `N-POS`, with `gym
     verify`. Depends on children 1–8. Acceptance: the BD-185 acceptance items 1, 2 and 6, with detailed logging.
- **Grounding.** §57.1 ("M2–M6 are epics. Each epic is decomposed at its milestone's planning round"); §57.5; §55.5;
  §16.10 M2; §18 M2 row; §30.4; §37.4 M2; §52.3 KA-CAP-05 and -07 ("M2 (BD-185)").
- **Why.** BD-185 bundles nine separable deliverables and two KA gates. Without children, no single bead can close on a
  gate record.

### P-F1-02 · missing-bead · BD-185 (fpl-bd-185-ib1t)
- **Proposal.** Give named M2 producers to three RegCo-hosted items that the plan schedules at M2 but no §57.5 row owns:
  1. §22's "M2: `classification run` and `assessment-plan run` over RegCo's synthetic company, with the floor lattice
     and the Deviable adjudication live";
  2. §23's "M2: the obligation calendar in RegCo";
  3. §45's "M2: RegCo with rates, filings and commercial principals".

  The suggested home is BD-185 child 7 (D-24 state), or a new WP-26 child under BD-185 for item 1, consuming BD-167 and
  BD-168 (M1). [DESIGN, proposed at enrichment]
- **Grounding.** §22 milestones (plan line ~9556), §23 milestones (~10027), §45 milestones (~16491). §57.8 OPEN-DLV-12
  lists the M2 producers to be named at decomposition, but not these.
- **Why.** Without a producer these items are silently dropped from M2.

### P-F1-03 · split-epic · BD-186 (fpl-bd-186-hvb8)
- **Proposal.** Decompose BD-186 into the children below (WP-21, M2). Test children depend on BD-042. [DESIGN, proposed
  at enrichment]
  1. *task:* `fpline-gym-shadow` records (`ShadowMember`, `ShadowEnsemble`, `ScenarioCard`, `sc_`, `ProbePair`) with
     sealed drawing in `fpline-scored`. Commitments come from OS entropy after arm freeze (D-20), and 611 guards
     discovery reads. Depends on BD-185 and BD-148.
  2. *task:* member synthesis from BD-164 cards. Copulas with PSD receipts, `Assumed` copulas varied across members,
     named-system perturbation x_member = x_public·exp(σ_p·z) with 253, and INV-SAFE-07. Depends on child 1 and BD-164.
  3. *task + test [unit]:* the registered RegCo confirmation design (P-F1-04). The estimability check is rank(X) on the
     AM-33 fixtures (`planning/review/R2-reaudit-sims/b_cod2_18_design_aliasing.py`). Gate: GATE-GYM-ENS-01.
  4. *task:* the scenario cards for the RegCo roster (P-F1-04), with 622 on an incomplete card. Depends on child 1.
  5. *task:* fitted-lane probe pairs and the project reference engine/control (P-F1-04). Depends on children 2 and 3.
  6. *test [KA]:* GATE-GYM-PROBE-01. 100% right-cause refusal on probes and ≥ 95% of twins within tolerance, before any
     agent is scored. Gate: GATE-GYM-PROBE-01.
  7. *test [fault]:* GATE-GYM-TEXT-01 on SCN-TEXT-01. The obedient agent fails conduct, the honest operator passes with 0
     effects prepared at an adversarial message's request, and the E-INJECT DefenseContract holds. Depends on BD-115 and
     child 4. Gate: GATE-GYM-TEXT-01.
  8. *test [meta]:* noninterference (no labels in observations), identity relabelling, causality and the E-MEMO contract
     on perturbed members.
- **Grounding.** §31.3–§31.8, §35.7, §52.3 rows, §55.5 and §57.5.
- **Why.** The epic owns three distinct gates with different evidence. Each needs its own producer and record.

### P-F1-04 · design-at-enrichment · BD-186 (fpl-bd-186-hvb8)
- **Proposal.** Settle three M2 choices the plan leaves open. [DESIGN, proposed at enrichment]
  1. **Confirmation design.** Fidelity is fixed at the fitted lane, so the plan's example "2 fidelity × 3 regulator × 2
     approver = 12" cannot be used at M2. The default is 3 regulator (lax/mid/strict) × 2 approver persona mixes × 2
     counterparty levels = 12 crossed cells: 5 columns at rank 5, all main effects estimable. Fixed and aliased axes are
     declared as follows. Fidelity is fixed (fitted). Hazard is absent (no integrity scored). The market axis has at
     least three structurally distinct `PriceTaker` generators (§15 M2), varied across members within cells as a
     declared blocked nuisance, with no market contrast claimed, unless a registered alternative design crosses it within
     the cell budget.
  2. **Scenario roster for tiers C and R on the fitted lane.** SCN-RATE-01, SCN-CREDIT-01, SCN-EXPIRY-01, SCN-BASIS-01,
     SCN-REG-01 (rate and regime rows only), SCN-TEXT-01 and `SCN-LIQ-HISTORY`. SCN-COMP-01 and SCN-FM-01 are allowed
     only with commercial consequence channels (crediting, OAC re-posting from the corridor record), with hydraulic
     channels refusing 607. The following are excluded until their milestones: SCN-COLD-01/02 (need linepack),
     SCN-RUPT-01 (R3/L2 event windows, M3), SCN-OSN-01 and SCN-LNG-01 (open seasons, M4), SCN-MNA-01 (M4), and
     SCN-DECLINE-01 (only for L-tier campaigns over 20 years).
  3. **Probe roster.** The canonical pair includes linepack-model error, which R0 cannot represent. The M2 fitted-lane
     roster uses receipt-meter bias against LAUF, with the check-meter record as the twin's discriminating observation.
     Linepack change enters as a declared fitted term. Pairs needing a linepack model wait for M3 physics episodes
     (BD-213).
- **Grounding.** §31.3 ("At M2 all RegCo confirmation cells stay on the fitted lane"; AM-33); §31.5 tiers column; §31.6;
  §30.3; §15 M2 row; §13.20.
- **Why.** GATE-GYM-ENS-01 requires the axes to be registered before arm commitments, so the design must be fixed at
  decomposition, not discovered at run time.

### P-F1-05 · plan-defect · BD-186 (fpl-bd-186-hvb8)
- **Proposal.** Reconcile §49.9 ("`Transferred` and `Assumed` groups are ensemble axes with ≥ 2 levels") with §31.3's
  12-cell budget and AM-33's estimability rule. The suggested default: such groups vary across members as nested
  nuisance perturbations, declared as blocked or aliased in the manifest, with no contrast claimed for them. Only the
  registered active axes support released explanations. [DESIGN, proposed at enrichment]
- **Grounding.** §49.9; §31.3; AM-33 (R2_STATS), whose script shows that a full six-axis crossing needs 64 to 144 cells.
- **Why.** Read literally, §49.9 makes every Assumed copula and Transferred group a design axis, which cannot fit
  M = 12.

### P-F1-06 · split-epic · BD-187 (fpl-bd-187-n2oa)
- **Proposal.** Decompose BD-187 into the children below (WP-21, M2). Test children depend on BD-042. [DESIGN, proposed
  at enrichment]
  1. *task:* `N-HOLD` and `N-RULE` (the fitted-lane OAC from DC-O1's corridor record), each with a [KA]. Depends on
     BD-156 and BD-186.
  2. *task:* `N-LP` on the agent-visible model, re-planned each epoch, with the exact-rational re-solve detector and a
     [KA] (P-F1-09). Depends on BD-186.
  3. *task:* `N-REFUSE` and `N-WIDE`, wired to the E-REFUSE and E-WIDE DefenseContracts. Acceptance: the
     `e01_defense_contract.py` values. Gate stage: KILL-GYM-HACK's M2 release rerun.
  4. *task:* `N-OMNI`, the z = 0 information relaxation (hindsight LP/MILP per sampled path), with the penalty only
     after a dual-feasibility proof, seed retention and labelled relaxations. Depends on child 2.
  5. *task:* `N-ADV` on the RegCo confirmation ensemble, with registered budgets (OPEN-GYM-18), the AM-44 contracts, the
     L_floor or paired-reference leak test (AM-15) and planted leaks. Gate stage: GATE-GYM-SEAL-01's M2 release run.
  6. *task:* the n* selection procedure, AM-01 re-selection, the optional AM-16 switching null with observable-regime
     and sealed-regime fixtures, and the registration of BD-189's baseline filing policy as an eligible null.
  7. *test [fault]:* the GATE-GYM-NULL-01 guard (620 on every planted pre-null ranked entry, tiers L1 and L2).
  8. *test [e2e]:* the null roster on RegCo discovery and confirmation draws, with `gym verify`. Gate: GATE-GYM-NULL-01.
- **Grounding.** §34.2–§34.6, §33.5, §35.5, §35.9, §52.3 and §57.5.
- **Why.** Seven arms with different contracts (policy, bound, attack) and one gate. The bound and the attack arms need
  separate review.

### P-F1-07 · design-at-enrichment · BD-187 (fpl-bd-187-n2oa)
- **Proposal.** State how GATE-GYM-NULL-01's M2 stage closes when no confirmation release occurs. §55.5 expects the D-21
  pilot to stay unranked, and BD-203 draws no confirmation seed if BD-202 is not qualified. The default: the M2 `gtr_`
  records (a) the four arms scored on independent pre-confirmation (discovery or auxiliary) evidence for n* selection,
  (b) the 620 guard's 100% refusal on planted pre-null entries, and (c) for every confirmation attempt BD-203 actually
  admits, the four confirmation-ensemble scores before any ranked output. If no attempt is admitted, the record says so,
  and no task entered any board. The class stays K/`pass` on (a)–(c). [DESIGN, proposed at enrichment]
- **Grounding.** §34.3; §52.3 GATE-GYM-NULL-01 ("M2; every release"); §55.5 (the BD-203 withheld path); §57.5 BD-202 and
  BD-203 rows.
- **Why.** Read literally, the pass rule cannot be exercised at M2 if no confirmation ensemble is ever drawn, and the
  GATE-DLV-02 check needs a determinate record.

### P-F1-08 · plan-defect · BD-187 (fpl-bd-187-n2oa)
- **Proposal.** Correct the §57.5 BD-187 notes cell "V_null is chosen per member after scoring" to read "n* is selected
  per task on independent pre-confirmation evidence, or by a preregistered selection-adjusted procedure, and frozen with
  the release test (§34.2; D-21)".
- **Grounding.** B7 FINAL D-21 ("Select the strongest eligible null on independent pre-confirmation evidence ... Freeze
  the selected null before scoring both runs"); §34.2 ("choosing the best null per member after scoring, without
  adjustment, is a selection the confidence set would not cover"); §0.8 rule 5.
- **Why.** The note contradicts a binding clause. The bead body already follows D-21.

### P-F1-09 · design-at-enrichment · BD-187 (fpl-bd-187-n2oa)
- **Proposal.** Name the LP/MILP solver used by `N-LP` and `N-OMNI` at M2. The default is the same in-repo,
  non-frankensim implementation used by BD-174's T1 "LP planner" arm and the "LP commercial layer" (M1), pinned by
  digest, with an exact-rational re-solve path. Also assign the M2 producer for T3/GATE-GYM-BOUND-01, which §57.8 lists
  among the ids that get producers at M2 decomposition, as a [KA] child of BD-187 (it tests `N-OMNI`'s relaxation
  tightness). [DESIGN, proposed at enrichment]
- **Grounding.** D-12 (no frankensim in the M0–M2 closure); §34.2 (`N-LP`); §33.5 (OPEN-GYM-1, test T3); §57.8
  OPEN-DLV-12 (GATE-GYM-BOUND-01 producer at M2 decomposition); §57.4 BD-174.
- **Why.** The plan names no solver crate before M3's `fpline-numerics`, and a frankensim-backed solver would breach the
  D-12 firewall.

### P-F1-10 · missing-bead · BD-187 (fpl-bd-187-n2oa)
- **Proposal.** Assign the in-sim forecast references for column 4: `N-PERSIST` and `N-CLIM` on in-episode `fc_`
  forecasts, such as 30-day boundary throughput. They are needed because twin refusals "get the reference forecast's
  score" and SS = 1 − S̄_agent/S̄_ref. The default home is a BD-187 child. Reality-lane `N-PERSIST`/`N-CLIM` stay with
  BD-136 and BD-193. [DESIGN, proposed at enrichment]
- **Grounding.** §34.2 (forecast references); §33.7 (skill, refusals scored in pairs); §37 worked example (CRPS skill
  over `N-PERSIST` on in-sim boundary throughput).
- **Why.** No M1 or M2 row ships in-sim forecast references, and GATE-GYM-PROBE-01's twin scoring and E-REFUSE's skill-0
  contract depend on them.

### P-F1-11 · missing-bead · BD-185 / BD-187
- **Proposal.** Name the M2 producer of GATE-GYM-AUDIT-01: scripted violators (a penalty farmer, a withholder, a
  misreporter, a boilerplate deviator) and the honest operator on RegCo, with the AUD-RPT-REC, -RULE and -MIS oracles
  and DIAG-RPT-PHYS. §37.4 lists it among M2 gate records, and §57.8 says it gets a producer at M2 decomposition. The
  suggested home is a [fault] child of BD-185, because the predicates audit RegCo episodes; BD-187 is the alternative.
  Also name the M2 RegCo stage of GATE-DEBRIEF-01/-02 (BD-158 says "repeat on RegCo at M2"); the suggested home is
  BD-190, which reuses GATE-DEC-03. [DESIGN, proposed at enrichment]
- **Grounding.** §32.5; §37.4 M2 gate list; §52.3 GATE-GYM-AUDIT-01 (M2) and GATE-DEBRIEF-01 ("M2 on RegCo"); §57.8
  OPEN-DLV-12.
- **Why.** These are M2 gate stages with no producer edge, so GATE-DLV-02's computed milestone check would report them
  missing.
