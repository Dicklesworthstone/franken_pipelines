# PR1 B07 polish notes

## Beads changed

| Plan ID | Changes and rationale |
|---|---|
| BD-160 | Separated the pure Prover computation from Gasday's scheduling, atomic commit and PPA lifecycle. Added the correction and rights contracts, typed curtailment evidence, and the successive-vintage, exact replay and late/stale controls. |
| BD-161 | Wired tariff and exact-money ownership, specified mass and density at standard conditions, kept linefill return state by lot, and sent the apportionment self-check to BD-179. |
| BD-162 | Added CELL-MEAS and posted tracker producers. Bounded the D-08 adjustment path to E0/E1 and improved the evidence for refusal, correction and physical versus accounting replay. |
| BD-163 | Corrected the joint stationary AR(1) design, covariance, factorization and validation. Assigned the actor-facing Hub read/projection interfaces and kept premature market clearing gated. |
| BD-164 | Split the synthesis implementation into BD-336 and kept the four gates here. Locked the support, holdout, material-card and compliance distinctions and added a consumer edge from BD-171. |
| BD-165 | Added a durable polling-completeness control and explicit elapsed-to-review evidence while preserving pending and effective statuses. |
| BD-166 | Added anchored publication/effective/compliance fixtures and kept Title 40 status, obligations and reporting equation evidence separately attributable. |
| BD-167 | Split the reusable independent floor mutation harness into BD-339 while retaining the cards, every original fixture and the candidate gate owner. |
| BD-168 | Split the automata and detector code into BD-337 and kept the M1 gate suites. Brought the required KILL-LIVE-CR static and route check to the first shipping build. |
| BD-169 | Clarified the clean-room crate boundary and actual-recorded-attempt semantics, the all-property comparison, and the parity versus claim-domain evidence. |
| BD-170 | Made the bounded spike profile, fallback selection and denied-dispatch record explicit. Kept both possible executed verdicts and the M0–M2 acceptance closure exclusion. |
| BD-171 | Bound network cards and shared Stamp renders, assigned actor-visible price publication timing, preserved D-24 chronology, and tested hidden-input and date perturbations under one anchored view. |
| BD-172 | Separated the required own-book Page 700 closure from the synthetic NGA regression and added original/corrected-cut and independent-oracle controls. |
| BD-173 | Preserved typed absence and opaque wall suppression with actor-visible lineage, and verified the start-anchor brief against freeze and diff/replay. |
| BD-174 | Made missing/undefined W take precedence, corrected refusal 612, preserved the exact T1 design and made AM-43 score/representation rules explicit. |
| BD-175 | Required complete per-arm, per-principal and paired-window receipt coverage and distinguished measured retries from the before-retries design ceiling. |
| BD-176 | Distinguished target-loss and battery-wide simultaneous tests, added a missing-scope/invalid-evidence control and preserved the freezes. |
| BD-177 | Bound CompanyBrief and exact eligible candidate witnesses, and exercised a complete unqualified T1 versus ineligible or missing T2/T1 evidence. |
| BD-178 | Assigned Gasday/Batch registry wiring and Q-MKT-01 Hub reads, linked the check-twin producer, and required the §44.3 example count and stage metadata. |
| BD-179 | Added the capped reserve and joint bottleneck Batch swaps to the M1 preview with keyed, inverse-mapped provenance checks. |
| BD-180 | Tied crash/resume to durable cuts and caller-local opaque timeout state, and clarified late PPA, stale and exact retry dispositions. |
| BD-181 | Bound fuzz coverage to the shipped prepare roster and added omitted-row, duplicate-count and fixed-visible-view controls. |
| BD-182 | Made the ≥500 denominator auditable and required distinct notice/tariff ingest, trusted routing, quarantined-control and absence-of-effect evidence. |
| BD-183 | Audited handler producers against the graph and replaced the workbench-only assumption with full active-stage derivation, exercising released transports or admitted fallback, continuations and A-12 losses. |
| BD-184 | Made firewall acceptance a live membership check, preserved the 181-bead planning baseline, distinguished the EOS port inventory and added isolated gate-class controls. |
| BD-241 | Named and bound a licensed synthetic execution attachment and specified two separately sealed empty-host variants with full and typed partial outcomes. |

All 13 named initial checker failures were test-section failures. The revised bodies explicitly identify each end-to-end script or scenario and its structured logs. The bodies retain the existing unit, property/metamorphic, golden and negative tests and add case-specific observables.

## Beads created

| Plan ID | br ID | Type | Parent work order |
|---|---|---|---|
| BD-336 | fpl-bd-336-wh4h | task | BD-164. Separate the fpline-synth code and typed fixture producers from the existing independent gate-suite test. |
| BD-337 | fpl-bd-337-9jla | task | BD-168. Separate the automata, clocks, detectors, obligations and hard-stop implementation from BD-168's independent gate suites. |
| BD-338 | fpl-bd-338-zltm | task | BD-160. Separate exact allocation arithmetic and receipts from Gasday scheduling and lifecycle integration while keeping a single owner of Identity I. |
| BD-339 | fpl-bd-339-xnev | test | BD-167. Separate the seeded action-level counterfactual oracle, mutation runner and CI manifest from the integrity-card and floor implementation. |

## Edges added

Each arrow points from a consumer to its prerequisite.

- BD-160 (fpl-bd-160-fm1) → BD-112 (fpl-bd-112-ouz), BD-139 (fpl-bd-139-0b7), BD-338 (fpl-bd-338-zltm)
- BD-161 (fpl-bd-161-vp9) → BD-089 (fpl-bd-089-cyw), BD-042 (fpl-bd-042-c2s)
- BD-162 (fpl-bd-162-im07) → BD-110 (fpl-bd-110-wzs), BD-126 (fpl-bd-126-nsk)
- BD-163 (fpl-bd-163-l6u) → BD-042 (fpl-bd-042-c2s)
- BD-164 (fpl-bd-164-nxc6) → BD-336 (fpl-bd-336-wh4h)
- BD-167 (fpl-bd-167-ae3e) → BD-339 (fpl-bd-339-xnev)
- BD-168 (fpl-bd-168-62h4) → BD-337 (fpl-bd-337-9jla)
- BD-169 (fpl-bd-169-38g) → BD-042 (fpl-bd-042-c2s)
- BD-170 (fpl-bd-170-gbt) → BD-042 (fpl-bd-042-c2s)
- BD-171 (fpl-bd-171-1nj7) → BD-164 (fpl-bd-164-nxc6), BD-144 (fpl-bd-144-g4qv)
- BD-177 (fpl-bd-177-i089) → BD-173 (fpl-bd-173-wr0g)
- BD-178 (fpl-bd-178-3xg8) → BD-116 (fpl-bd-116-f0a)
- BD-181 (fpl-bd-181-9w3t) → BD-178 (fpl-bd-178-3xg8)
- BD-183 (fpl-bd-183-66z8) → BD-102 (fpl-bd-102-3rw), BD-123 (fpl-bd-123-3w2), BD-158 (fpl-bd-158-mcb), BD-159 (fpl-bd-159-hc0), BD-167 (fpl-bd-167-ae3e), BD-168 (fpl-bd-168-62h4), BD-173 (fpl-bd-173-wr0g), BD-239 (fpl-bd-239-xjtr), BD-132 (fpl-bd-132-y3q)
- BD-336 (fpl-bd-336-wh4h) → BD-055 (fpl-bd-055-v6n), BD-063 (fpl-bd-063-g42), BD-072 (fpl-bd-072-ytt), BD-166 (fpl-bd-166-p62e), BD-042 (fpl-bd-042-c2s)
- BD-337 (fpl-bd-337-9jla) → BD-166 (fpl-bd-166-p62e), BD-042 (fpl-bd-042-c2s)
- BD-338 (fpl-bd-338-zltm) → BD-016 (fpl-bd-016-0fw), BD-033 (fpl-bd-033-6sc), BD-089 (fpl-bd-089-cyw), BD-112 (fpl-bd-112-ouz), BD-042 (fpl-bd-042-c2s)
- BD-339 (fpl-bd-339-xnev) → BD-166 (fpl-bd-166-p62e), BD-042 (fpl-bd-042-c2s)

## BD-183 planned handler and producer receipt

The assembled plan and the live bead graph are available at polish. The actual `registries/verbs.toml`, installed binaries and example results are implementation outputs. The table accounts for the planned M1 owner groups, including eligible carryover. The candidate test must generate and validate one row per active verb, example, continuation and transport or exercised fallback. The registered stage, scoped principal and released transport decide exact applicability.

| Handler/example family | Reachable producers after polish | Coverage disposition |
|---|---|---|
| CLI/registry, triage, doc/schema, doctor, repair and key plumbing | BD-044, BD-045, BD-046, BD-047, BD-102, BD-116 | Retain the inherited M0 generated schema and CLI examples. BD-102 was missing at the baseline cut. |
| Anchor, log/replay/obligation, gate and owner controls | BD-025, BD-027, BD-028, BD-047, BD-097, BD-239 | Exercise eligible reads/status and separately authorized CI, admin and owner actions. BD-239 was missing. |
| Question and Ratebase reads/compute/prepare, evidence retrieval, packet, ceiling, vintage and forecast | BD-048, BD-089, BD-092, BD-095, BD-096, BD-128, BD-130, BD-131, BD-135, BD-178 | Full M0 carryover and M1 nowcast. The Q-AGENT-04 M1 branch uses BD-116. |
| Watch register/withdraw/list, regulatory read/diff and pending | BD-066, BD-110, BD-111, BD-165 | Exercise both record and read examples; preserve authorized watch receipts. |
| Survey source/raw routes and keyless fallback roster | BD-050, BD-063, BD-123 | Internal source/raw calls only under the registered M0 service/human principal; designated roster owner register and eligible roster show at M1. BD-123 was missing. |
| Effect/identity/approval/review and scoped status | BD-037, BD-044, BD-045, BD-116, BD-147, BD-149, BD-152, BD-157 | Include by-family prepare, reconcile, withdraw, status, Gym release docket and authorized interactive-only review/mint cases in the lab. Live docket read is M2. |
| Gym task/enrolment/start/step/close/verify/receipt/debrief and tutorial | BD-146, BD-147, BD-148, BD-149, BD-156, BD-158, BD-159, BD-171, BD-177 | BD-158 and BD-159 were missing; never obtain discovery credit from a sealed confirmation debrief. |
| Organization, memos and CompanyBrief | BD-157, BD-173 | BD-173 was missing. M1 brief examples use Gym company anchors. |
| Firm rights/algebra, gas Timely and Batch M1 handlers, Prover retention/E0–E1 | BD-138, BD-139, BD-160, BD-161, BD-162, BD-178, BD-338 | Bind typed rights, cited operating rules, adjustments and asset-level read paths. The allocation implementation and rights path reach via BD-160. |
| Hub basis/population, tariff bill/true-up, books close/slot and Stamp base | BD-121, BD-126, BD-142, BD-144, BD-163, BD-171, BD-178 | Include Q-MKT-01, the authorized synthetic/keyless sources and M1 read/compute renderer surface. BD-144 reaches through BD-171. Later draft/submission/act rows keep their own milestones. |
| M1 Manifold retrospective | BD-132 | Q-DEC-04 names manifold retro run and forecast read. BD-132 was missing. |
| Regime, Hoop, Console and Tailboard M1 cases | BD-165, BD-166, BD-167, BD-168, BD-337, BD-339 | BD-167/168 were missing. Exercise the eligible check calculations, CRM calendar, three-valued reportability and closed-form detector cases. Controller-facing paths have only refusal controls. |
| MCP and TUI adapter witness and fallback | BD-113, BD-114, BD-178 | Retain BD-113 and BD-114 as explicit witnesses, both already reachable. |

The BD-183 closure has 162 prerequisite beads at the verification snapshot. Its existing adapter paths are BD-183 → BD-178 → BD-113 and BD-183 → BD-178 → BD-114. BD-132, BD-144 and the restore bundle controls are accounted for separately. BD-169's gas-properties port/KA attempt is a separate inventory and lab path at M1. If its claim-facing example is later activated, the candidate's active-roster import must establish the owning prerequisite and law-admission evidence then. No M2-only full workflow, public CompanyBrief, full five-cycle scheduler, market clearing or later filing leg is advanced into M1.

## Proposals and dispositions for the lead

- G1's BD-160 → BD-089 tariff obligation is satisfied via BD-338. BD-161 has a direct tariff edge. BD-161 already reached BD-015 through the foundation path, so the proposed direct money edge adds no coverage. The exact-money contract is cited in its work order.
- G2's CELL-MEAS and posted true-up prerequisites are in BD-162. M1 uses ticket/reported input and has no model-derived EOS consumer. BD-168 already reaches BD-028 through BD-166 → BD-165, so the proposed direct link adds no coverage.
- BD-184 already reaches the nondirect §55.4 producers flagged in the partial proposal. Keep the actual stage-to-producer map in its candidate evidence. The original plan's 181 prerequisite count is a historical baseline. Verify the membership constraints and the live denominator on each candidate.
- Retitle BD-161 to include KA-LIQ-05 if the lead wants the gate in the tracker title. Its body, acceptance and epic coverage include it. REF-182 remains `CurrencyMismatch`; the body explains the §38.2 price-denominator applicability.
- Coordinate with BD-014's owner if the existing `fpline-units` slice lacks the required typed kg, standard-volume and kg/m³ kinds. The batch work order already requires shared types and exact money.
- Confirm a shared five-OPID roster with BD-199 only for compatible scopes. The M1 test must preregister the selection and holdout and cover §195.106 independently. Supply a synthetic material grade/limit card with its applicability and independent justification until an admitted mechanical card is available. Do not use a compliance design pressure as a mechanical limit.
- Resolve §42.3's Prover-to-EOS crate-table stage and the clean-room EOS `std-only`/det interpretation before crate admission. The M1 ledger path does not use EOS to derive a claim. The §55.4 deliverable inventory records the BD-169 KA attempts separately. D-18 still requires both models to pass by M3 and before the corresponding claim.
- BD-144 supplies required implementation to BD-171 while also owning acceptance tests. A future split belongs with its batch owner. No reversal or removal is proposed on the B07 graph.

## Design proposals carried forward or refined

- BD-160 and BD-338 share a Prover allocation implementation via handler composition. Keep scheduling/commit in Gasday and use a typed in-envelope curtailment event now. Ask the registry owner to assign a standalone prefix only if a durable external object is needed.
- BD-161 uses BD-178 for Gasday/Batch surface wiring and retains the return obligation as sourced lot state until a separate durable obligation registration is approved. BD-179 adds the M1 Batch preview; the M2 cross-episode swap audit remains with BD-188.
- BD-162 implements the fixed E0/E1 observability check and refused attribution. E2 and the correlation/prior-dominance tests remain with BD-198. The E0/E1 compute verb is the M1 adjustment path for the known-answer fallback.
- BD-163 retains proposed stationary multivariate AR(1) scope and explicit `generated|not_generated` fields, with distinct innovation and stationary covariance and a preregistered sampling-error oracle. The registry owner must confirm REF-203 or another approved envelope mapping for unadmitted MarketClearing. BD-178 owns Hub reads and BD-171 the lagged BeliefWorld projection.
- BD-164/336 freeze a compatible five-OPID selection and independent held-out support, cite a synthetic mechanical card and record the comparable regulatory checks separately.
- BD-166 carries the proposed EPA table placement and static threshold drift test with the existing edition-source contracts. BD-168/337 preserve once-generated, pinned Gaussian inputs, with independent run-length expectations. The KILL-LIVE-CR first-build static and routing witnesses are binding.
- BD-169 interprets a std-only clean-room port as a zero non-workspace dependency route through admitted workspace interfaces, subject to the lead resolving the explicit `det` dependency. BD-170 uses an isolated spike profile, fs-thermochem primary and fs-sparse fallback if the primary pin is infeasible and the fallback has covered admission. Owner-denied execution is recorded without a gate attempt; no false result or proof is created.
- BD-171 retains proposed fitted functional forms, use of the predeclared v0 integrity channel and DC-O4 scope under applicable evidence and authority. BD-172 retains the proposed synthetic NGA COS check as a separate regression. BD-173 keeps B6 content conditional on a v0 integrity channel and represents typed absences in B9.
- BD-174 retains proposed frozen arm identities and rule-by-rule diagnostics subject to the binding AM-05 validity and kill rule. The descriptive regression and frozen scoring contract carry no convergence promise.
- BD-241 pins `m1-restore-licensed-price-tape.v1.json`, independently captured synthetic input with explicit project-owned licence, and full plus absent bundle variants. A lower-class replay never needs the execution-only attachment. No frankensim or external data grant enters the fixture closure.

## Plan defects and ambiguities

- §57.4 BD-160 cites MOR C124 for OB-NONOTICE. The owning §§9.3/17.4, Appendix J and BD-028 cite C079/C080. C124 covers two shadow worlds and minting, not notice deadlines. The bead follows the owning text.
- §57.4 BD-161's title and the early §55.4 KA-LIQ summary omit KA-LIQ-05. The §52.3 home and the later §55.4 row both require KA-LIQ-05 at M1. BD-161 and BD-184 retain it.
- §57.4 BD-173's note points public CompanyBriefs to BD-194; the published rows assign that work to BD-195. The bead uses BD-195.
- §§17.3.2/17.2/0.3 specify a curtailment event without a registered standalone prefix. §§17.3.4/42.3 assign the PDA allocation contract to Prover while the Gasday crate declares no Prover edge; the common composition is explicit in the split.
- §§12.15/42.3/43.4/55.4/57.4 leave the precise clean-room workspace dependency convention and M1 EOS inventory versus gate evidence unstated. Keep the plan's attempt and D-18's deadline without requiring model-derived qualification at M1.
- §52.3 marks KILL-LIVE-CR for every build while the later static sweep was the explicit tracker home. BD-337 installs the first-build witness and BD-168 tests it.
- §57.6 restates historical §57 graph counts inconsistently (263 versus 260 issues and 754 versus 745 imported edges). A computed live membership witness is the operational check.

## Verification and verdict

`planning/tools/beads_check.py` checked all 26 assigned and four created beads, with 30 clean and zero failures. The bound §0.8 files matched their four published hashes. The 41 new blocking edges were checked against the initial and final graphs. The BD-184 closure has 210 prerequisites at the final graph snapshot and includes BD-090. It excludes WP-06, WP-18, WP-28, BD-056, BD-067, BD-170, M3+ and program-lane producers, and BD-169 stays on its recorded-attempt path. Both br and bv reported zero cycles. This is a plan-space receipt.

**Verdict** `material`.
