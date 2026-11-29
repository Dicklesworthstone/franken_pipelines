# Batch B10 Enrichment Proposals (Graph, Decomposition & Enrichment-Time Design)

Batch B10 covers all 20 WP-31 epics (`BD-244` through `BD-263`: R5 program lane and post-M6 frontier lane, outside every `GATE-DLV` closure per §55.12). Per `ENRICH_BRIEF.md`, this enrichment pass modified ONLY `description`, `acceptance_criteria`, and `notes` on the 20 existing beads and left the dependency graph and bead count untouched. The 17 concrete proposals below are logged for the subsequent polishing rounds.

---

## Part A — Dependency Graph Proposals (8 proposals)

### P-B10-01 · Rule-9 detailed-logging edges to `BD-042` (`fpl-bd-042-c2s`)
- **Affected beads:** All 20 B10 epics (`BD-244`–`BD-263`).
- **Finding:** §57.7 rule 9 states that every test and detailed-logging bead depends on `BD-042` (`fpl-bd-042-c2s`, E2E harness and §57.2 NDJSON log contract). None of the 20 WP-31 epics declares a direct `blocks` edge on `BD-042` (and several — e.g., `BD-244`, `BD-251` — may not even reach `BD-042` transitively).
- **Proposal:** Either add explicit `BD-042 -> BD-nnn` edges on every B10 epic (or on each `[test]` gate child bead created under Part B below) so `dag_check.py` guarantees rule-9 logging compliance across WP-31.

### P-B10-02 · Missing declared edges cited verbatim in `BD-256` acceptance
- **Affected beads:** `BD-256` (`fpl-bd-256-vky5`).
- **Finding:** `BD-256`'s verbatim §57 acceptance says *"L1 reads the C-01, C-04, C-05, C-09 and C-21 records (BD-189, BD-140, BD-185, BD-222, BD-165)"*, yet its declared dependencies in `.beads/` list only `BD-218, BD-189, BD-140, BD-222` — omitting `BD-185` (`fpl-bd-185-ib1t`, C-05 collateral/cure), `BD-165` (`fpl-bd-165-21kj`, C-21 M1), and `BD-258` (`fpl-bd-258-yujq`, C-21 M4 full lineage).
- **Proposal:** Add explicit `blocks` edges `BD-185 -> BD-256`, `BD-165 -> BD-256`, and `BD-258 -> BD-256` (all M1/M2/M4 -> M6, preserving acyclicity).

### P-B10-03 · Missing `BD-242` (`GATE-CMP-RESP-01`) edge for X-02 M4/M5 compressor response
- **Affected beads:** `BD-263` (`fpl-bd-263-sgx6`), cross-referencing `BD-246` (`fpl-bd-246-ku2f`).
- **Finding:** §34.9 and §52.3 (`GATE-GYM-RESPONSE-01`) require M4 `GATE-CMP-RESP-01` (`BD-242` `fpl-bd-242-xpdl`) alongside `BD-246` before any ranked `TRK-SCHED-01` fuel-response claim, and `BD-263` (M5 planner) optimizes compressor perturbations. Currently `BD-263` depends on `BD-246, BD-247, BD-248` but omits `BD-242`.
- **Proposal:** Add `BD-242 -> BD-263` (M4 -> M5, keeping M3 `BD-246` unblocked by M4 `BD-242`).

### P-B10-04 · Missing M4 structural-family generator edges on `BD-254` (`WorldChallenge`)
- **Affected beads:** `BD-254` (`fpl-bd-254-qanl`, M5).
- **Finding:** `BD-254` currently depends only on `BD-247` and `BD-246`, yet §31.9 explicitly requires M5 `WorldChallenge` structural families spanning defect dependence (`BD-219`), reporting/LDS selection (`BD-222`), legal applicability (`BD-258`), and endogenous market response (`BD-249`).
- **Proposal:** Add `BD-219`, `BD-222`, `BD-249`, and `BD-258` as dependencies of `BD-254` (or of its M5 structural-family child tasks under `P-B10-10`).

### P-B10-05 · Missing M3 gas-window and GERG edges on `BD-252` (`GATE-BLOW-03`)
- **Affected beads:** `BD-252` (`fpl-bd-252-vptx`, M4).
- **Finding:** §24.9 explicitly lists *"At M3: §13's event windows and GERG, with GATE-LIQ for liquids, and KA-BLOW-03/04"* as dependencies of `GATE-BLOW-03`, yet `BD-252` only declares `BD-222, BD-219, BD-212` (covering liquids `BD-212`, but omitting explicit edges to gas EOS `BD-206` and gas physics `BD-209`).
- **Proposal:** Verify transitive closure or add explicit edges `BD-206 -> BD-252` and `BD-209 -> BD-252` (M3 -> M4).

### P-B10-06 · Missing M3 `fpline-eos` / `StorageLink` edges on `BD-255` (`P-24` S2/R2)
- **Affected beads:** `BD-255` (`fpl-bd-255-5s0n`, M6).
- **Finding:** `BD-255` declares only `BD-222`, yet S2 depleted-field `p/Z` material balance depends on `fpline-eos` (`BD-206`) and Linepack's `StorageLink` (`BD-209`), and `GATE-STOR-03` may consume an operator-hosted dataset (`BD-262`).
- **Proposal:** Add explicit edges `BD-206 -> BD-255` and `BD-209 -> BD-255` (keeping `BD-262` optional since `GATE-STOR-03` triggers on any admitted dataset).

### P-B10-07 · Resolve Appendix J generation overlap between `BD-245` and `BD-258`
- **Affected beads:** `BD-245` (`fpl-bd-245-0b8p`, M4) and `BD-258` (`fpl-bd-258-yujq`, M4).
- **Finding:** Both M4 epics require generating Appendix J with zero drift from the legal proposition registry (`BD-245`: *"Appendix E and J as generated views"*; `BD-258`: *"the glossary, Appendix J and gate renders generated"*), yet there is **no dependency edge between them**. Parallel execution risks two forked Appendix J renderers (`RISK-62`).
- **Proposal:** Designate `BD-258` as owner of `registries/legal_propositions.toml` and the `xtask` legal renderer (`glossary` + `Appendix J` + legal gate text), and add edge `BD-258 -> BD-245` so `BD-245` invokes that single renderer inside the full `xtask spec render` bundle pipeline (zero forked code).

### P-B10-08 · Medium-pack infrastructure ordering (`BD-257 -> BD-259, BD-260`)
- **Affected beads:** `BD-257` (`fpl-bd-257-c8b1`, M5), `BD-259` (`fpl-bd-259-bs6y`, M6/frontier), `BD-260` (`fpl-bd-260-tz7j`, post-M6 frontier).
- **Finding:** `BD-257` builds the first `X-08` medium capability pack (`D-16a`) and `KILL-MEDIUM` withdrawal harness (`OPEN-THESIS-4`), while `BD-259` and `BD-260` declare edges only on `BD-206` and `BD-218`.
- **Proposal:** Add `BD-257 -> BD-259` and `BD-257 -> BD-260` (or extract a shared `D-16a` medium-pack loader/withdrawal task) so all three medium packs share one admission and `KILL-MEDIUM` withdrawal mechanism.

---

## Part B — Epic-to-Child-Task Decomposition Proposals (6 proposals)

All 20 WP-31 beads are typed `epic` in `.beads/` with **zero child tasks**. The six largest multi-gate / multi-crate epics below should be decomposed into leaf `task` and `test` children during the polishing pass (keeping the parent epic as the milestone/program umbrella):

### P-B10-09 · Decompose `BD-244` (X-01 first slice) into 5 child beads
1. `BD-244.1` (task): `registries/contracts/` schema, `SemanticContract` IR, and `xtask spec` compiler + `fpline-registry::semantic` scaffold.
2. `BD-244.2` (task): `ClosePolicy` (§39.6) and `TimeBasis` (§38.2) contract families + minimal positive/negative/boundary fixtures.
3. `BD-244.3` (task): Negotiated-rate `LegalProposition` (§19.3, `AM-50`) and `DefenseContract` (§34.6, `AM-36`) families + `DependencyReceipt` for `fpline anchor diff`.
4. `BD-244.4` (test, depends on `BD-042`): `GATE-SPEC-01` 5-regression suite + independent-oracle verification (hand close fixtures, `xtask check-quotes`, EOS oracle).
5. `BD-244.5` (task): `KILL-SPEC` two-epoch upkeep-vs-drift accounting ledger (`OPEN-SUB-16`).

### P-B10-10 · Decompose `BD-254` (X-03 Stage 2 `WorldChallenge`) into 4 child beads
1. `BD-254.1` (task): Scorer-side `WorldChallenge` (`wcx_`) service, 5-constraint admissibility gate (`OPEN-CORE-17`), `FPLINE-REF-611` confirmation-panel barrier, and `G-GYM-WORD` (`618`) null-result guard.
2. `BD-254.2` (task): M4 discovery-lane pilot on §34.9 two-unit station family (explicitly non-certifying).
3. `BD-254.3` (task): M5 structural search families (defect dependence, reporting selection, legal applicability, market clearing, publication lag) + unnamed-ID confidentiality guard (`OPEN-GYM-16`).
4. `BD-254.4` (test, depends on `BD-042`): `GATE-GYM-CHALLENGE-01` & `GATE-CORE-21` battery + `dsc_`/`ivq_` revocation verification.

### P-B10-11 · Decompose `BD-256` (X-07 contract-design & acquisition lab) into 4 child beads
1. `BD-256.1` (task): L1 constrained 2–3 rate-form menu & `lgl_` legality-first pre-filter in `fpline-openseason` integrating C-01/C-04/C-05/C-09/C-21 + `cat_`.
2. `BD-256.2` (test, depends on `BD-042`): `GATE-CAPX-03` exact conservation suite (`0` unmatched terms) + `KILL-CAPX-LAB` flip-margin materiality check across fixtures and `GATE-CAPX-01` hindcasts.
3. `BD-256.3` (task): L2 acquisition-policy & competitive-auction solver in `fpline-dealroom` (`C-19`, `OPEN-CAPX-9`).
4. `BD-256.4` (test, depends on `BD-042`): `GATE-CAPX-04` (`KA-CAPX-06` internal re-run + auction winner's-curse suite).

### P-B10-12 · Decompose `BD-255` (P-24 upper storage & processing rungs) into 3 child beads
1. `BD-255.1` (task): Cushion S2 reservoir models (depleted `p/Z`, aquifer water-drive, salt cavern P-T + `StorageLink`) and 3-field/type public validation (`OPEN-STOR-3`).
2. `BD-255.2` (task): Cryo R2 calibrated recovery curves and public-plant NGL yield validation (`OPEN-CRYO-2`).
3. `BD-255.3` (test, depends on `BD-042`): `GATE-STOR-03` trigger-gated field-level dynamic closure (admitted dataset only + FOIA-protected EIA-191 refusal guard).

### P-B10-13 · Decompose `BD-252` (X-06 release-and-response engine) into 3 child beads
1. `BD-252.1` (task): Unified gym `ReleaseEvent` trajectory coupling HLLC/MoC bounded event windows, LDS cards, `SimHuman` latency, valve/pump coastdown, and `OPEN-EMIS-5` disposition ledger.
2. `BD-252.2` (task): Read-only consumer adapters (LDS, Hoop, Blowdown balance cell, Tailboard reportability) guaranteeing zero recomputation drift.
3. `BD-252.3` (test, depends on `BD-042`): `GATE-BLOW-03` gas/liquid pinhole/FBR/gravity ledger closure + detection-latency bin-shift suite.

### P-B10-14 · Decompose `BD-249` (X-04 M4 `MarketClearing`) into 3 child beads
1. `BD-249.1` (task): `fpline-hub::clearing` production convex solver, scarcity/tariff/owner `cat_` decomposition, equilibrium-set reporter, and `PriceTakerImpactTest`.
2. `BD-249.2` (test, depends on `BD-042`): `fpline-coupon` independent reference convex clearing solver + `GATE-MKT-03` 6-check qualification suite (`cond:OPEN-MKT-3`).
3. `BD-249.3` (task): Hydrotest gym `GYM-E13` exogenous-draw pairing + `AUD-MANIP` conduct-audit separation (`GATE-GYM-AUDIT-01`, `OPEN-GYM-8`).

---

## Part C — `[DESIGN, proposed at enrichment]` Decisions (3 proposals)

### P-B10-15 · Acyclic L-1 crate placement for `fpline-prover` + Manifold VOI in `BD-248`
- **Where flagged:** `BD-248` (§4 Design and interfaces).
- **Issue:** In §42.3's 75-crate map, `fpline-prover` depends on `claim, eos` and `fpline-decide` depends on `claim, forecast`, with neither depending on the other. `BD-248` (`P-23` experiment-design compiler in `fpline-prover`) must price `ObservationCandidate`s via Manifold's VOI engine (`fpline-decide`, §26.5) without creating a crate cycle or adding a 76th crate.
- **Proposal:** Place a minimal pure `VoiEvaluator` / `DecisionPartition` trait boundary in `fpline-claim` (already a common upstream of both `fpline-prover` and `fpline-decide`), OR host the cross-crate compiler orchestrator in `fpline-decide` (taking `fpline-prover`'s observation operators) / `fpline-gym-world` so `xtask check-layers` (L-1) stays strictly acyclic.

### P-B10-16 · Missing `§44.3` / `verbs.toml` rows for program-lane records `ivq_`, `wcx_`, and `avt_`
- **Where flagged:** `BD-246` (`ivq_`), `BD-254` (`wcx_`), and `BD-250` (`avt_`) (§4 Design and interfaces).
- **Issue:** Unlike `BD-247` (`fpline sufficiency run|show`), `BD-248` (`fpline prover design run`), `BD-251`/`262` (`fpline survey pack register|show|verify`), and `BD-258` (`fpline tariff proposition show`), `§44.3` does not yet define verb rows for `ivq_`, `wcx_`, or `avt_` records.
- **Proposal:** Register read/gym verb rows in `registries/verbs.toml` via lead ADR before M3–M5 implementation:
  - `fpline gym response show <ivq_>` (`read`, `none`, `G` — M3, `BD-246`)
  - `fpline gym challenge run|show <wcx_>` (`compute`/`read`, `none`, `G` — M5, `BD-254`)
  - `fpline gym advise register|show|analyze <avt_>` (`prepare`/`read`/`compute`, `record -> avt` / `none`, `G` — M4, `BD-250`)
  so `GATE-VERBS-01` and `GATE-ROBOT-01` cover all WP-31 program surfaces uniformly.

### P-B10-17 · Canonical schema registration for enrichment-named wrapper structs
- **Where flagged:** `BD-244` (`SemanticContract`, `SemanticMismatch`, `DependencyReceipt`), `BD-263` (`ExperimentPlan`, `ExperimentOutcomeReceipt`), `BD-249` (`ClearingResult`), `BD-262` (`ConsumingGateHandoff`), and `BD-253` (`RareEventSeverityClaim`).
- **Issue:** The plan specifies the exact required fields and invariants for these outputs in prose/tables (§42.6, §34.9, §15.3.5, §50.11, §24.9) without assigning final Rust struct names or `franken.*.v0` schema identifiers in `registries/ids.toml`.
- **Proposal:** Freeze canonical Rust struct names, prefixes (where authority-logged), and `franken.*.v0` schema IDs in `registries/ids.toml` and `fpline-formats` prior to implementing each program's M3–M6 slice.
